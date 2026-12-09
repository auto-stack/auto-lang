//! PLAN-738：装配校验。T-02 固化诊断码表与纯结构检查；T-04 增加核心
//! 符号/native 绑定校验、ID 别名冲突检测与 Browser 环境能力分类。

use serde::Serialize;

use super::model::{
    AssemblyDiagnostic, Environment, LayerKind, ModuleInventory, StdlibInventory, SymbolEntry,
    SymbolKind, VerificationLevel,
};

/// 诊断码表（machine-readable，CLI `--check` 输出消费）。
pub mod code {
    pub const PARSE_FAIL: &str = "STDINV.PARSE_FAIL";
    pub const READ_FAIL: &str = "STDINV.READ_FAIL";
    pub const NO_PUBLIC_LAYER: &str = "STDINV.NO_PUBLIC_LAYER";
    pub const PROVIDER_UNSUPPORTED: &str = "STDASSEMBLY.PROVIDER_UNSUPPORTED";
    pub const PROVIDER_CLAIM_NO_CALLEE: &str = "STDASSEMBLY.PROVIDER_CLAIM_NO_CALLEE";
    pub const SIGNATURE_DRIFT: &str = "STDASSEMBLY.SIGNATURE_DRIFT";
    pub const NATIVE_ID_CONFLICT: &str = "STDASSEMBLY.NATIVE_ID_CONFLICT";
    pub const TARGET_MISMATCH: &str = "STDASSEMBLY.TARGET_MISMATCH";
}

/// 结构覆盖检查：有目标层却无公共层的模块（§5.1 缺口——目标层可以是
/// candidate，但公共声明缺失使缝合无锚）。
pub fn coverage_checks(modules: &[ModuleInventory]) -> Vec<AssemblyDiagnostic> {
    let mut out = Vec::new();
    for m in modules {
        let has_public = m.layers.iter().any(|l| l.kind == LayerKind::Public);
        if !has_public {
            let files: Vec<String> = m.layers.iter().map(|l| l.file.clone()).collect();
            out.push(AssemblyDiagnostic {
                code: code::NO_PUBLIC_LAYER.to_string(),
                module: m.module.clone(),
                file: None,
                message: format!("target layer(s) without a public .at: {}", files.join(", ")),
            });
        }
    }
    out
}

// ============================================================================
// T-04：核心符号/native 绑定校验（AC-03/05）
// ============================================================================

/// strict 首期六核心模块（Design 33 §6.9）。
pub const CORE_MODULES: &[&str] = &["io", "net", "async", "http", "json", "sse"];

/// 核心符号状态（§5.3）。`Unsupported` 与 `DeclaredStub` 是诚实覆盖结果，
/// 不是失败；失败面 = 被引用闭包内的 Missing/Conflict/Unverified（T-06 CLI
/// --check 按 requested-closure 出非零）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CoreSymbolStatus {
    /// 名面解析 + shim 实际绑定（签名等级见 verification）
    Supported,
    /// 声明存在（含 #[vm]）但无任何 native 注册——现存占位（如 sse.parse_sse）
    DeclaredStub,
    /// 名面解析但无绑定 shim——"name 存在即绿"正是本门禁消灭的类别
    Unverified,
    /// 环境/目标不适配（Browser 监听/本地 FS/native socket 三族），reason 必填
    Unsupported,
}

/// 六核心单个 #[vm] 符号的绑定校验结果。
#[derive(Debug, Clone, Serialize)]
pub struct CoreSymbolValidation {
    pub module: String,
    pub source_file: String,
    pub public_symbol: bool,
    /// 归一符号身份（Type.name / fn）
    pub symbol: String,
    /// canonical native 名（auto.<stem>[.<target>].<fn>，与注册扫描同形状）
    pub native_name: String,
    pub resolved: bool,
    pub bound: bool,
    pub arity: usize,
    /// resolved+bound 且返回类别已知 → SignatureChecked；类别未知 → Bound
    ///（§5.3：变参/self/async 深 ABI 差异不得以 Unknown 假称 signature_checked）
    pub verification: VerificationLevel,
    pub status: CoreSymbolStatus,
    pub reason: Option<String>,
}

/// canonical native 名（与 register_vm_declarations / persistent 对齐：
/// 顶层 = auto.<stem>.<fn>；方法/并入型 = auto.<stem>.<owner_lower>.<fn>）。
pub fn canonical_native_name(module: &str, sym: &SymbolEntry) -> String {
    let stem = module.rsplit('.').next().unwrap_or(module);
    match sym.kind {
        SymbolKind::Method => {
            let (owner, fname) = sym.name.split_once('.').unwrap_or(("", &sym.name));
            format!("auto.{}.{}.{}", stem, owner.to_lowercase(), fname)
        }
        _ => format!("auto.{}.{}", stem, sym.name),
    }
}

pub fn requested_diagnostics(
    inventory: &StdlibInventory,
    target: super::model::AssemblyTarget,
    environment: Environment,
    modules: &[&str],
    validations: &[CoreSymbolValidation],
) -> Vec<AssemblyDiagnostic> {
    use super::model::AssemblyTarget;
    let mut out = Vec::new();
    let catalog = super::providers::load_catalog().ok();
    for module in modules {
        let Some(mi) = inventory.module(module) else {
            out.push(AssemblyDiagnostic {
                code: code::NO_PUBLIC_LAYER.into(),
                module: (*module).into(),
                file: None,
                message: "requested module is absent from the inventory".into(),
            });
            continue;
        };
        let selected_kind = match target {
            AssemblyTarget::Vm => LayerKind::Vm,
            AssemblyTarget::Rust => LayerKind::Rust,
            AssemblyTarget::C => LayerKind::C,
        };
        for layer in mi
            .layers
            .iter()
            .filter(|l| l.kind == LayerKind::Public || l.kind == selected_kind)
        {
            if let super::model::ParseStatus::Failed { error } = &layer.parse {
                out.push(AssemblyDiagnostic {
                    code: code::PARSE_FAIL.into(),
                    module: (*module).into(),
                    file: Some(layer.file.clone()),
                    message: error.clone(),
                });
            }
        }
        if !CORE_MODULES.contains(module) {
            continue;
        }
        if target == AssemblyTarget::Vm {
            out.extend(core_status_diagnostics(validations, Some(&[*module])));
        } else {
            let target_name = match target {
                AssemblyTarget::Rust => "rust",
                AssemblyTarget::C => "c",
                _ => unreachable!(),
            };
            let claim = catalog.as_ref().and_then(|c| {
                c.providers
                    .iter()
                    .find(|p| p.module == *module && p.target == target_name)
            });
            let (code, reason) = if environment == Environment::Browser {
                (
                    code::PROVIDER_UNSUPPORTED,
                    "no browser host adapter is registered".to_string(),
                )
            } else if let Some(claim) = claim {
                (
                    if claim.status == "unsupported" {
                        code::PROVIDER_UNSUPPORTED
                    } else {
                        code::PROVIDER_CLAIM_NO_CALLEE
                    },
                    claim.reason.clone().unwrap_or_else(|| {
                        "host claim lacks independent per-symbol producer verification".into()
                    }),
                )
            } else {
                (
                    code::PROVIDER_CLAIM_NO_CALLEE,
                    "no provider for requested target".into(),
                )
            };
            out.push(AssemblyDiagnostic {
                code: code.into(),
                module: (*module).into(),
                file: None,
                message: reason,
            });
        }
    }
    out
}

/// The name table is the same public dispatch identity used by VM codegen.
/// Layer helper spelling must not create a second, unbound public API.
pub fn public_native_name(module: &str, sym: &SymbolEntry) -> String {
    if module == "http" && sym.kind == SymbolKind::Method {
        if let Some((owner, method)) = sym.name.split_once('.') {
            let prefix = match owner {
                "Server" => "server",
                "Request" => "request",
                "Response" => "response",
                "RequestBuilder" => "request_builder",
                "HTTPStream" => "stream",
                _ => return canonical_native_name(module, sym),
            };
            let module = if owner == "HTTPStream" {
                "http_stream"
            } else {
                "http"
            };
            return format!("auto.{module}.{prefix}_{method}");
        }
    }
    if module == "io" && sym.kind == SymbolKind::Method {
        return canonical_native_name(module, sym);
    }
    if module == "net" && sym.kind == SymbolKind::Method {
        let (owner, method) = sym.name.split_once('.').unwrap_or(("", &sym.name));
        let owner = match owner {
            "TcpListener" => "tcp_listener",
            "TcpStream" => "tcp_stream",
            _ => owner,
        };
        return format!("auto.net.{owner}_{method}");
    }
    if module == "json" {
        let name = sym.name.strip_prefix("JsonValue.").unwrap_or(&sym.name);
        let name = match name {
            "json_get" => "get",
            "json_get_at" => "get_at",
            "json_has_key" => "has_key",
            "json_len" => "len",
            "json_keys" => "keys",
            "json_as_int" => "as_int",
            "json_as_bool" => "as_bool",
            "json_as_string" => "as_string",
            "json_as_number" => "as_number",
            "json_as_array" => "as_array",
            "json_is_null" => "is_null",
            "json_value_type" | "type" => "type",
            _ => name,
        };
        return format!("auto.json.{name}");
    }
    if sym.kind == SymbolKind::Method {
        if let Some((owner, method)) = sym.name.split_once('.') {
            let prefix = match owner {
                "Str" => Some("auto.str"),
                "CStr" => Some("auto.cstr"),
                "List" | "ListData" => Some("auto.list"),
                "Obj" | "Object" => Some("auto.obj"),
                "May" | "Option" | "Result" => Some("auto.may"),
                _ => None,
            };
            if let Some(prefix) = prefix {
                return format!("{prefix}.{method}");
            }
        }
    }
    canonical_native_name(module, sym)
}

pub(crate) fn normalize_host_type(ty: &str) -> String {
    let ty = ty.replace(' ', "");
    match ty.as_str() {
        "String" | "&str" | "str" | "Str" => "str".into(),
        "()" | "void" => "void".into(),
        "i32" | "i64" | "u32" | "u64" | "usize" | "int" => "int".into(),
        "f32" | "f64" | "float" => "float".into(),
        _ => {
            if let Some(inner) = ty.strip_prefix("Option<").and_then(|x| x.strip_suffix('>')) {
                return format!("?{}", normalize_host_type(inner));
            }
            if let Some(inner) = ty.strip_prefix("Vec<").and_then(|x| x.strip_suffix('>')) {
                return format!("[]{}", normalize_host_type(inner));
            }
            if let Some(inner) = ty.strip_suffix('?') {
                return format!("?{inner}");
            }
            ty
        }
    }
}

pub fn signature_matches(
    module: &str,
    sym: &SymbolEntry,
    contract: &super::model::NativeContract,
    kind: LayerKind,
) -> Result<(), String> {
    let signature = sym
        .signature
        .as_ref()
        .ok_or("source logical signature missing")?;
    if signature.generics != contract.generics
        || signature.parameter_modes != contract.parameter_modes
        || signature.attributes.iter().any(|attr| attr != "vm")
    {
        return Err(
            "producer metadata does not prove generic, ownership or attribute constraints".into(),
        );
    }
    if sym.kind == SymbolKind::Method {
        let owner = sym.name.split('.').next().unwrap_or("");
        if signature.is_static != contract.is_static
            || (!signature.is_static && contract.receiver.as_deref() != Some(owner))
        {
            return Err("independent receiver/static contract unavailable".into());
        }
    }
    if sym.arity != contract.parameters.len() {
        return Err(format!(
            "arity drift: declaration {} / producer {} ({})",
            sym.arity,
            contract.parameters.len(),
            contract.producer
        ));
    }
    for (index, (source, host)) in signature
        .parameters
        .iter()
        .zip(&contract.parameters)
        .enumerate()
    {
        let source = normalize_host_type(source);
        let host = normalize_host_type(host);
        // Net opaque handles cross the host stack as i32. This explicit
        // adapter is independently documented by the TCP shim producer.
        let opaque_adapter = module == "net"
            && index == 0
            && host == "int"
            && matches!(source.as_str(), "TcpListener" | "TcpStream");
        if source != host && !opaque_adapter {
            return Err(format!(
                "parameter {index} drift: {source} / {host} ({})",
                contract.producer
            ));
        }
    }
    let source_ret = normalize_host_type(&signature.returns);
    let host_ret = normalize_host_type(&contract.returns);
    // Legacy VM helpers expose the nullable handle's raw payload. Public
    // declarations retain the option; do not erase option from public checks.
    let layer_adapter = kind == LayerKind::Vm
        && module == "net"
        && host_ret.strip_prefix('?') == Some(source_ret.as_str());
    if source_ret != host_ret && !layer_adapter {
        return Err(format!(
            "return drift: {source_ret} / {host_ret} ({})",
            contract.producer
        ));
    }
    Ok(())
}

/// 六核心符号状态 → 诊断视图（供 CLI --check / manifest 消费；Supported
/// 不出诊断，Unsupported/DeclaredStub/Unverified 各自带原因）。
pub fn core_status_diagnostics(
    validations: &[CoreSymbolValidation],
    only_modules: Option<&[&str]>,
) -> Vec<AssemblyDiagnostic> {
    let mut out = Vec::new();
    for v in validations {
        if let Some(mods) = only_modules {
            if !mods.contains(&v.module.as_str()) {
                continue;
            }
        }
        let code_str = match v.status {
            CoreSymbolStatus::Supported => continue,
            CoreSymbolStatus::Unsupported => code::PROVIDER_UNSUPPORTED,
            CoreSymbolStatus::DeclaredStub => code::PROVIDER_CLAIM_NO_CALLEE,
            CoreSymbolStatus::Unverified => code::SIGNATURE_DRIFT,
        };
        out.push(AssemblyDiagnostic {
            code: code_str.to_string(),
            module: v.module.clone(),
            file: None,
            message: format!(
                "{} ({}): {}",
                v.native_name,
                v.symbol,
                v.reason.as_deref().unwrap_or("")
            ),
        });
    }
    out
}
