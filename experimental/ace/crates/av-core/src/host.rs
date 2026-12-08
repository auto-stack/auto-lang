//! PLAN-863: portable host declarations and per-run authority.
//! Trusted native providers have no guest reentry API. This is not memory isolation.
use crate::av::CancelFlag;
use crate::mir::{MirHostImport, MirModule, MirType};
pub const CATEGORY: &str = "console/1";
pub const STDOUT: &str = "console.stdout";
pub const STDERR: &str = "console.stderr";
pub const MAX_CALL_BYTES: usize = 65_536;
pub const MAX_RUN_BYTES: usize = 1_048_576;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stream {
    Stdout,
    Stderr,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdmissionError {
    pub code: &'static str,
    pub message: String,
}
impl std::fmt::Display for AdmissionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}
impl std::error::Error for AdmissionError {}
fn err(code: &'static str, message: &str) -> AdmissionError {
    AdmissionError {
        code,
        message: message.into(),
    }
}
/// Stable symbol -> exact readonly input type and stream. No dynamic resolver.
pub fn signature(symbol: &str) -> Option<(MirType, Stream)> {
    let (rest, stream) = if let Some(s) = symbol.strip_prefix("auto.console.print.") {
        (s, Stream::Stdout)
    } else if let Some(s) = symbol.strip_prefix("auto.console.eprint.") {
        (s, Stream::Stderr)
    } else {
        return None;
    };
    Some((
        match rest {
            "i32.v1" => MirType::I32,
            "bool.v1" => MirType::Bool,
            "f64.v1" => MirType::F64,
            "f32.v1" => MirType::F32,
            "str.v1" => MirType::StrView,
            "char.v1" => MirType::Char,
            _ => return None,
        },
        stream,
    ))
}
pub fn capability(stream: Stream) -> &'static str {
    match stream {
        Stream::Stdout => STDOUT,
        Stream::Stderr => STDERR,
    }
}
pub fn declaration(symbol: &str, sig: u32) -> Result<MirHostImport, AdmissionError> {
    let (_, stream) =
        signature(symbol).ok_or_else(|| err("host.unknown-symbol", "unknown console symbol"))?;
    Ok(MirHostImport {
        category: CATEGORY.into(),
        symbol: symbol.into(),
        sig,
        capability: capability(stream).into(),
        max_call_bytes: MAX_CALL_BYTES as u32,
    })
}
/// Structural validation covers every declaration, even without a reachable call.
pub fn validate(module: &MirModule) -> Result<(), AdmissionError> {
    // PLAN-968: scheduler-surface modules (closures profile carrying
    // SCHED operations) admit console host imports for task-handler
    // stdout observation.
    let sched_module = module.funcs.iter().any(|f| {
        f.blocks.iter().any(|b| {
            b.instrs.iter().any(|i| {
                matches!(
                    i,
                    crate::mir::MirInstr::SchedSpawn { .. }
                        | crate::mir::MirInstr::SchedSend { .. }
                        | crate::mir::MirInstr::SchedAsk { .. }
                        | crate::mir::MirInstr::SchedReply { .. }
                        | crate::mir::MirInstr::SchedStop { .. }
                        | crate::mir::MirInstr::SchedSleep { .. }
                        | crate::mir::MirInstr::SchedAwait { .. }
                        | crate::mir::MirInstr::SchedGo { .. }
                        | crate::mir::MirInstr::SchedFuture { .. }
                        | crate::mir::MirInstr::SchedDetach { .. }
                        | crate::mir::MirInstr::SchedRecv { .. }
                        | crate::mir::MirInstr::SchedPort { .. }
                        | crate::mir::MirInstr::SchedStopping { .. }
                )
            })
        })
    });
    // PLAN-973: packages-lane system-library modules carry PLATFORM
    // imports (auto.platform.*) on the closures family — the same
    // admission seam, granted at run time by the ledger.
    let platform_module = module
        .host_imports
        .iter()
        .all(|h| h.symbol.starts_with("auto.platform."))
        && !module.host_imports.is_empty();
    // PLAN-1026: the py training lane — console print imports on the
    // closures family in a module that also carries foreign calls.
    let py_lane_module = module
        .host_imports
        .iter()
        .all(|h| h.symbol.starts_with("auto.console."))
        && !module.host_imports.is_empty()
        && module.funcs.iter().any(|f| {
            f.blocks.iter().any(|b| {
                b.instrs
                    .iter()
                    .any(|i| matches!(i, crate::mir::MirInstr::ForeignCall { .. }))
            })
        });
    // PLAN-982 (Q-982-2 step 2): the sys script lane — an aggregates app
    // module carries console print imports alongside its platform ones
    // (argv reading + mem); the run-time grant ledger stays the authority.
    let sys_lane_module =
        module.host_imports.iter().all(|h| {
            h.symbol.starts_with("auto.platform.") || h.symbol.starts_with("auto.console.")
        }) && !module.host_imports.is_empty();
    // PLAN-108（T-03b M1）：组件事件程序模块携带 Http 效应 host import
    // （全部=http 族符号）——与 platform/py/sys 车道同纪律：结构准入在此，
    // per-run grant 由执行侧核。
    let http_module = module
        .host_imports
        .iter()
        .all(|h| crate::http_client::is_http_symbol(&h.symbol))
        && !module.host_imports.is_empty();
    // PLAN-117（B-05 S1b）：json 值原语族——与 http 车道同纪律（结构准入在
    // 此，per-run 能力由 validate 的 capabilities 臂核）。
    let json_module = module
        .host_imports
        .iter()
        .all(|h| crate::json_value::is_json_symbol(&h.symbol))
        && !module.host_imports.is_empty();
    // PLAN-117（round-35 ②）：组件事件程序的 http ∪ json 混合族——与
    // abc 线族门同一并集口径（029 真形同一模块两族并用）。
    let event_mixed_module = module
        .host_imports
        .iter()
        .all(|h| {
            crate::http_client::is_http_symbol(&h.symbol)
                || crate::json_value::is_json_symbol(&h.symbol)
                || h.symbol == crate::widget_identity::SYMBOL
                || h.symbol == crate::math_value::SYMBOL
                || crate::widget_host::is_widget_host_symbol(&h.symbol)
                || h.symbol.starts_with("auto.console.")
        })
        && !module.host_imports.is_empty();
    // PLAN-1150：Shell 宿主内建与 console 打印同模块并用——宿主回调与
    // 输出在同一次执行里可用；准入在此，per-run 能力由 authorize 核。
    let shell_module = module
        .host_imports
        .iter()
        .all(|h| {
            h.symbol.starts_with("auto.console.") || crate::shell_host::is_shell_symbol(&h.symbol)
        })
        && !module.host_imports.is_empty();
    if !module.is_host_console_profile()
        && !sched_module
        && !platform_module
        && !py_lane_module
        && !sys_lane_module
        && !http_module
        && !json_module
        && !event_mixed_module
        && !shell_module
        && !module.host_imports.is_empty()
    {
        return Err(err(
            "host.profile",
            "host imports require the host-console profile",
        ));
    }
    if module.host_imports.len() > crate::platform_io::MAX_TOTAL_HOST_IMPORTS {
        return Err(err(
            "host.duplicate",
            "too many host declarations in one module",
        ));
    }
    if module
        .imports
        .iter()
        .any(|i| i.symbol.starts_with("auto.console.") || i.symbol.starts_with("auto.platform."))
    {
        return Err(err(
            "host.category",
            "a host symbol cannot be a guest import",
        ));
    }
    let mut seen = std::collections::BTreeSet::new();
    let mut console_count = 0usize;
    let mut platform_count = 0usize;
    let mut config_count = 0usize;
    for h in &module.host_imports {
        if !seen.insert(&h.symbol) {
            return Err(err("host.duplicate", "duplicate host declaration"));
        }
        if crate::platform_io::is_platform_symbol(&h.symbol) {
            platform_count += 1;
            if platform_count > crate::platform_io::MAX_PLATFORM_IMPORTS {
                return Err(err(
                    "host.duplicate",
                    "at most sixteen platform operations can be declared",
                ));
            }
            let spec = crate::platform_io::lookup_symbol(&h.symbol)
                .ok_or_else(|| err("host.unknown-symbol", "unknown platform operation symbol"))?;
            crate::platform_io::validate_import(module, h, spec)?;
            continue;
        }
        // PLAN-982：配置文档原语是宿主车道上的第二条声明类别（类别/签名/
        // 预算/能力逐项核；准入 key 是 `config.document/1`）。
        if crate::config_document::is_config_symbol(&h.symbol) {
            config_count += 1;
            if config_count > crate::config_document::MAX_CONFIG_IMPORTS {
                return Err(err(
                    "host.limit",
                    "at most twenty-four configuration primitives can be declared",
                ));
            }
            crate::config_document::validate_import(module, h)?;
            if !module
                .capabilities
                .iter()
                .any(|c| c == crate::config_document::CAPABILITY)
            {
                return Err(err(
                    "host.unauthorized",
                    "configuration capability requirement is missing",
                ));
            }
            continue;
        }
        // PLAN-108（T-03b M1）：Http 效应族第三条声明类别——类别/能力/预算
        // 由 http_client 目录核（签名结构已由 mir_verify 的 HttpCall 臂核）。
        // PLAN-117（B-05 S1b）：json 值原语族第四条声明类别——类别/能力/
        // 预算由 json_value 目录核（调用点走 PlatformCall，与 config 同通道）。
        if h.symbol == crate::widget_identity::SYMBOL {
            crate::widget_identity::validate_import(module, h)?;
            continue;
        }
        if h.symbol == crate::math_value::SYMBOL {
            crate::math_value::validate_import(module, h)?;
            continue;
        }
        if crate::widget_host::is_widget_host_symbol(&h.symbol) {
            crate::widget_host::validate_import(module, h)?;
            continue;
        }
        if crate::json_value::is_json_symbol(&h.symbol) {
            if h.category != crate::json_value::CATEGORY
                || h.capability != crate::json_value::CAPABILITY
                || h.max_call_bytes != crate::json_value::MAX_CALL_BYTES as u32
            {
                return Err(err(
                    "host.signature",
                    "json category/symbol/capability/budget tuple mismatch".into(),
                ));
            }
            if !module.capabilities.iter().any(|c| c == crate::json_value::CATEGORY) {
                return Err(err(
                    "host.unauthorized",
                    "json capability requirement is missing",
                ));
            }
            continue;
        }
        // PLAN-1150：Shell 宿主内建是宿主车道上的又一声明类别——类别/签名/
        // 预算/能力由目录逐项核（准入 key 是 `shell.host/1`）。
        if crate::shell_host::is_shell_symbol(&h.symbol) {
            crate::shell_host::validate_import(module, h)?;
            continue;
        }
        if crate::http_client::is_http_symbol(&h.symbol) {
            if h.category != crate::http_client::CATEGORY_HTTP
                || h.capability != crate::http_client::CAP_HTTP
                || h.max_call_bytes != crate::http_client::MAX_CALL_BYTES as u32
            {
                return Err(err(
                    "host.signature",
                    "http category/symbol/capability/budget tuple mismatch".into(),
                ));
            }
            if !module.capabilities.iter().any(|c| c == crate::http_client::CATEGORY_HTTP) {
                return Err(err(
                    "host.unauthorized",
                    "http capability requirement is missing",
                ));
            }
            continue;
        }
        console_count += 1;
        if console_count > 8 {
            return Err(err(
                "host.duplicate",
                "at most eight console overloads can be declared",
            ));
        }
        let (input, stream) = signature(&h.symbol)
            .ok_or_else(|| err("host.unknown-symbol", "unknown console symbol"))?;
        let sig = module
            .sig_of(h.sig)
            .ok_or_else(|| err("host.signature", "host signature is not a function type"))?;
        if h.category != CATEGORY
            || h.capability != capability(stream)
            || h.max_call_bytes != MAX_CALL_BYTES as u32
            || sig.params.len() != 1
            || module.types.get(sig.params[0] as usize) != Some(&input)
            || module.types.get(sig.result as usize) != Some(&MirType::Unit)
        {
            return Err(err(
                "host.signature",
                "host category/symbol/signature/capability/budget tuple mismatch",
            ));
        }
        if !module.capabilities.contains(&h.capability) {
            return Err(err(
                "host.unauthorized",
                "host capability requirement is missing",
            ));
        }
    }
    Ok(())
}
/// A loaded structural credential never preserves grants; check current authority for every run.
pub fn authorize(module: &MirModule, grants: &[String]) -> Result<(), AdmissionError> {
    // PLAN-1026: the py training lane — console imports on the closures
    // family in a foreign-carrying module (mir_verify's validate covers
    // the structural side; grants still gate every import here).
    let py_lane_console = module.host_imports.iter().all(|h| {
        h.symbol.starts_with("auto.console.") || h.symbol.starts_with("auto.platform.view.")
    }) && !module.host_imports.is_empty()
        && module.funcs.iter().any(|f| {
            f.blocks.iter().any(|b| {
                b.instrs
                    .iter()
                    .any(|i| matches!(i, crate::mir::MirInstr::ForeignCall { .. }))
            })
        });
    if !module.is_host_console_profile() && !py_lane_console {
        return Err(err(
            "host.profile",
            "console execution requires the host-console profile",
        ));
    }
    validate(module)?;
    for h in &module.host_imports {
        if !grants.contains(&h.capability) {
            return Err(err(
                "host.unauthorized",
                "host capability is not currently granted",
            ));
        }
    }
    Ok(())
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostError {
    Resource,
    Cancelled,
    Io(String),
}
/// One already-budgeted LF-terminated call. Providers poll cancel immediately before commit.
/// Successful writes are atomic for the in-memory console provider. No guest callback is exposed.
pub trait ConsoleHost {
    /// Already retained capture bytes are charged if a provider is reused.
    fn retained_bytes(&self) -> usize;
    fn write(&mut self, stream: Stream, bytes: &[u8], cancel: &CancelFlag)
        -> Result<(), HostError>;

    /// 读一行标准输入（PLAN-982 EXEC：`console.stdin` 的宿主面）。
    ///
    /// 默认实现**具名拒绝**：没有输入面的宿主不会假装读到空行，也不会把
    /// `ACE` 的"无 stdin"变成静默的空字符串。提供者按需覆盖。
    fn read_line(&mut self, _cancel: &CancelFlag) -> Result<Vec<u8>, HostError> {
        Err(HostError::Io(
            "console.stdin/unsupported: this host has no stdin provider".into(),
        ))
    }
}

// This is an execution-scope guard, not a provider registry or a portable grant.
// Providers receive no guest callback; public guest entries also refuse synchronous reentry.
std::thread_local! {
    static IN_PROVIDER: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub(crate) fn inside_provider() -> bool {
    IN_PROVIDER.with(|flag| flag.get())
}

pub(crate) struct ProviderScope;
impl ProviderScope {
    pub(crate) fn enter() -> Option<Self> {
        IN_PROVIDER.with(|flag| {
            if flag.get() {
                None
            } else {
                flag.set(true);
                Some(Self)
            }
        })
    }
}
impl Drop for ProviderScope {
    fn drop(&mut self) {
        IN_PROVIDER.with(|flag| flag.set(false));
    }
}
