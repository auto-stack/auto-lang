//! PLAN-738：全库 inventory 装载器。扫描 stdlib 根下全部 `.at` 文件（公共
//! + 目标层），用**实际语言 parser**（`Parser::new_with_type_store`，生产
//! 装载同款构造）提取公开符号；解析失败逐项记 diagnostic，不删分母。
//!
//! 便携源 ID = stdlib 根相对路径（正斜杠）；模块身份 = 剥层后缀的相对路径
//! 点分（`encoding/base64.rs.at` → `encoding.base64`）。仅扫描 `.at`——
//! 生成 C 产物（.c/.h）属构建输出，不进符号分母。

use std::path::{Path, PathBuf};

use auto_diagnostics::error::{AutoError, AutoResult};

use super::model::{
    fnv1a64, AssemblyDiagnostic, LayerInventory, LayerKind, ModuleInventory, ParseStatus,
    StdlibInventory, INVENTORY_SCHEMA_VERSION,
};

/// 便携惯例根值（manifest 的 stdlib 来源身份字段）。
pub const PORTABLE_ROOT: &str = "stdlib/auto";

/// 定位仓库 stdlib 根（测试/工具进程确定性：CARGO_MANIFEST_DIR 上两级到
/// 仓根）。**不用 `find_std_lib()`**——实勘其项目根分支拼出
/// `<root>/stdlib/stdlib/auto` 恒不命中，cargo 构建下会静默解析到
/// `~/.auto/libs/stdlib/auto`（见 738-stdlib-decision §1/E3 来源身份裂缝）。
pub fn repo_stdlib_root() -> AutoResult<std::path::PathBuf> {
    if let Ok(root) = std::env::var("AUTO_STDLIB_ROOT") {
        let root = PathBuf::from(root);
        return root
            .canonicalize()
            .and_then(|p| {
                if p.is_dir() {
                    Ok(p)
                } else {
                    Err(std::io::Error::new(
                        std::io::ErrorKind::NotADirectory,
                        "not a directory",
                    ))
                }
            })
            .map_err(|e| AutoError::Msg(format!("invalid AUTO_STDLIB_ROOT: {e}")));
    }
    // An explicitly selected SDK and an adjacent managed install are
    // authoritative after relocation. Never borrow a compiled-in checkout or
    // per-user standard library when that selected SDK is missing its inputs.
    let selected = std::env::var_os("AUTO_DELIVERY_SOURCE_ROOT")
        .or_else(|| std::env::var_os("AUTO_LANG_ROOT"))
        .map(PathBuf::from)
        .or_else(|| {
            let package = PathBuf::from(std::env::var_os("AUTO_LANG_CRATE")?);
            package.parent()?.parent().map(Path::to_path_buf)
        })
        .or_else(|| {
            let exe = std::env::current_exe().ok()?;
            let parent = exe.parent()?;
            let sdk = parent.join("sdk");
            (sdk.exists() || parent.join("install-manifest.json").exists()).then_some(sdk)
        });
    if let Some(selected) = selected {
        let root = selected.join("stdlib/auto");
        if root.is_dir() {
            return Ok(root.canonicalize()?);
        }
        return Err(AutoError::Msg(format!(
            "selected SDK stdlib missing: {}",
            root.display()
        )));
    }
    if let Ok(manifest_dir) = std::env::var("CARGO_MANIFEST_DIR") {
        let root = PathBuf::from(manifest_dir).join("../../stdlib/auto");
        if root.is_dir() {
            return Ok(root.canonicalize().unwrap_or(root));
        }
    }
    let cwd_rel = PathBuf::from("stdlib/auto");
    if cwd_rel.is_dir() {
        return Ok(cwd_rel.canonicalize().unwrap_or(cwd_rel));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            let exe_rel = parent.join("stdlib/auto");
            if exe_rel.is_dir() {
                return Ok(exe_rel.canonicalize().unwrap_or(exe_rel));
            }
        }
    }
    if std::env::var_os("AUTO_STDLIB_NO_DEV_FALLBACK").is_none() {
        let bundled = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../stdlib/auto");
        if bundled.is_dir() {
            return Ok(bundled.canonicalize().unwrap_or(bundled));
        }
    }
    let installed = dirs::home_dir()
        .into_iter()
        .map(|home| home.join(".auto/libs/stdlib/auto"))
        .chain([
            PathBuf::from("/usr/local/lib/auto/stdlib/auto"),
            PathBuf::from("/usr/lib/auto/stdlib/auto"),
        ]);
    for root in installed {
        if root.is_dir() {
            return Ok(root.canonicalize()?);
        }
    }
    Err(AutoError::Msg(
        "stdlib/auto not found (CARGO_MANIFEST_DIR or CWD)".to_string(),
    ))
}

/// PLAN-738 T-06（AC-07，SD-01/05）：stdlib 装配内容指纹——生成 API 收据
/// （734 generation.json）与复用新鲜度门（736）消费的 stdlib 来源身份。
///
/// 链式 FNV-1a 64 吸收：inventory schema 版本 + provider 目录 schema 版本
/// + 装配目标 + 全部层（模块名, 层内容指纹）按扫描序。内容级身份——改任一
/// 层或目录声明（bump schema）即变；parse 失败层同样按内容入链（分母不删）。
/// 目标入链：target 变化即身份变化（§5.4：target/features 改变指纹；
/// profile/运行配置不在此——那是 736 的 config_hash）。
pub fn stdlib_assembly_fingerprint(
    root: &Path,
    target: super::model::AssemblyTarget,
) -> AutoResult<u64> {
    if !root.is_dir() {
        return Err(AutoError::Msg(format!(
            "stdlib root not found: {}",
            root.display()
        )));
    }
    let inv = scan_inventory(root);
    if inv
        .diagnostics
        .iter()
        .any(|d| d.code == super::validate::code::READ_FAIL)
    {
        return Err(AutoError::Msg(
            "stdlib inventory incomplete; refusing assembly fingerprint".into(),
        ));
    }
    let mut acc: u64 = 0xcbf29ce484222325;
    let mut mix = |v: u64| {
        acc ^= v;
        acc = acc.wrapping_mul(0x100000001b3);
    };
    mix(INVENTORY_SCHEMA_VERSION as u64);
    mix(fnv1a64(super::contracts::OPERATIONS));
    mix(fnv1a64(super::contracts::COMPATIBILITY));
    mix(inv.contracts.operations_hash);
    mix(inv.contracts.compatibility_hash);
    if inv
        .diagnostics
        .iter()
        .any(|d| d.code == super::contracts::INVALID)
    {
        return Err(AutoError::Msg(
            "invalid semantic contracts; refusing assembly fingerprint".into(),
        ));
    }
    mix(super::providers::catalog_schema_version() as u64);
    mix(fnv1a64(include_str!(
        "../../../stdlib/assembly-providers.json"
    )));
    if let Some(catalog) = root
        .parent()
        .map(|p| p.join("assembly-providers.json"))
        .filter(|p| p.exists())
    {
        mix(fnv1a64(&std::fs::read_to_string(catalog)?));
    }
    mix(fnv1a64(&format!(
        // PLAN-814 T-02 迁移勘误：指纹只含 SDK 自有 feature——ui-iced 是
        // 上层 renderer feature，不改变 SDK stdlib 装配面（旧键在受支持档
        // 中恒为 true，常量不区分变体）；code-editor 改变 a2r_std::diff
        // 行为（真 diff vs panic），是 SDK 侧真实装配输入。
        "code-editor={};streaming-http={};python={}",
        cfg!(feature = "code-editor"),
        cfg!(feature = "streaming-http"),
        cfg!(feature = "python")
    )));
    // Host implementations are build inputs, independently of the .at API.
    mix(fnv1a64(include_str!("../../auto-host-runtime/src/a2r_std.rs")));
    mix(fnv1a64(include_str!("../../auto-host-runtime/src/host_runtime/storage.rs")));
    mix(fnv1a64(include_str!("../../auto-host-runtime/src/host_runtime/exit_audit.rs")));
    mix(match target {
        super::model::AssemblyTarget::Vm => 1,
        super::model::AssemblyTarget::Rust => 2,
        super::model::AssemblyTarget::C => 3,
    });
    for m in &inv.modules {
        for l in &m.layers {
            mix(fnv1a64(&m.module));
            mix(fnv1a64(&l.file));
            mix(l.kind as u64);
            mix(l.content_hash);
        }
    }
    Ok(acc)
}

/// 扫描并清点 stdlib 全部 `.at` 层。
pub fn scan_inventory(root: &Path) -> StdlibInventory {
    let mut at_files: Vec<PathBuf> = Vec::new();
    let mut diagnostics: Vec<AssemblyDiagnostic> = Vec::new();
    for entry in walkdir::WalkDir::new(root) {
        match entry {
            Ok(e)
                if e.file_type().is_file()
                    && e.path().extension().and_then(|x| x.to_str()) == Some("at") =>
            {
                at_files.push(e.into_path())
            }
            Ok(_) => {}
            Err(e) => diagnostics.push(AssemblyDiagnostic {
                code: super::validate::code::READ_FAIL.into(),
                module: String::new(),
                file: e
                    .path()
                    .and_then(|p| p.strip_prefix(root).ok())
                    .map(|p| portable_file(&p.to_string_lossy().replace('\\', "/"))),
                message: format!(
                    "inventory traversal incomplete: {}",
                    e.io_error()
                        .map(|e| e.to_string())
                        .unwrap_or_else(|| "directory cycle".into())
                ),
            }),
        }
    }
    at_files.sort();

    let files_total = at_files.len();
    let mut modules: Vec<ModuleInventory> = Vec::new();

    for path in &at_files {
        let rel = path
            .strip_prefix(root)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/");
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        let Some((kind, base)) = LayerKind::from_file_name(file_name) else {
            continue;
        };
        // 模块身份：基名所在目录 + 基名（目录模块 mod.at → 目录名）
        let dir_rel = Path::new(&rel)
            .parent()
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .unwrap_or_default();
        let module_path = if base == "mod" {
            dir_rel.clone()
        } else if dir_rel.is_empty() {
            base.clone()
        } else {
            format!("{dir_rel}.{base}")
        };

        let content = match std::fs::read_to_string(path) {
            Ok(c) => c,
            Err(e) => {
                diagnostics.push(AssemblyDiagnostic {
                    code: super::validate::code::READ_FAIL.to_string(),
                    module: module_path.clone(),
                    file: Some(portable_file(&rel)),
                    message: format!("read failed: {e}"),
                });
                let bytes = std::fs::read(path).unwrap_or_default();
                push_layer(
                    &mut modules,
                    module_path,
                    LayerInventory {
                        kind,
                        file: portable_file(&rel),
                        content_hash: bytes.iter().fold(0xcbf29ce484222325u64, |h, b| {
                            (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)
                        }),
                        parse: ParseStatus::Failed {
                            error: format!("read failed: {e}"),
                        },
                        symbols: Vec::new(),
                    },
                );
                continue;
            }
        };

        let layer = parse_layer(&content, kind, portable_file(&rel));
        if let super::model::ParseStatus::Failed { error } = &layer.parse {
            diagnostics.push(AssemblyDiagnostic {
                code: super::validate::code::PARSE_FAIL.to_string(),
                module: module_path.clone(),
                file: Some(portable_file(&rel)),
                message: error.clone(),
            });
        }
        push_layer(&mut modules, module_path, layer);
    }

    // 覆盖诊断：有目标层却无公共层的模块（§5.1 缺口记录）
    for d in super::validate::coverage_checks(&modules) {
        diagnostics.push(d);
    }
    // 输出顺序与扫描顺序解耦：模块按身份排序（stable JSON 契约）
    modules.sort_by(|a, b| a.module.cmp(&b.module));
    let (contracts, contract_diagnostics) = super::contracts::scan(root, &modules);
    diagnostics.extend(contract_diagnostics);
    diagnostics.sort_by(|a, b| diag_sort(a).cmp(&diag_sort(b)));

    let inv = StdlibInventory {
        schema_version: INVENTORY_SCHEMA_VERSION,
        root: PORTABLE_ROOT.to_string(),
        files_total,
        modules,
        diagnostics,
        contracts,
    };
    inv.assert_sorted();
    inv
}

fn diag_sort(d: &AssemblyDiagnostic) -> String {
    format!(
        "{}|{}|{}",
        d.code,
        d.module,
        d.file.as_deref().unwrap_or("")
    )
}

fn portable_file(rel: &str) -> String {
    format!("{PORTABLE_ROOT}/{rel}")
}

fn push_layer(modules: &mut Vec<ModuleInventory>, module_path: String, layer: LayerInventory) {
    if let Some(m) = modules.iter_mut().find(|m| m.module == module_path) {
        m.layers.push(layer);
        m.layers.sort_by_key(|l| l.kind);
    } else {
        modules.push(ModuleInventory {
            module: module_path,
            layers: vec![layer],
        });
    }
}

/// 解析单层并提取公开符号（基于 surface 扫描，零旧 AST/Parser 依赖）。
pub fn parse_layer(content: &str, kind: LayerKind, file: String) -> LayerInventory {
    super::surface::parse_stdlib_layer(content, kind, file)
}

pub(crate) fn source_has_body(content: &str, span: Option<(usize, usize)>) -> bool {
    super::surface::source_has_body(content, span)
}

#[cfg(test)]
mod selection_tests {
    /// PLAN-1043（T-10/ASM-06）：新合同平铺后缀在旧 inventory 侧的最长
    /// 保留语义——`io.at.at`/`io.py.at` 归模块 `io` 的 Other 层，绝不冒充
    /// 独立公共模块 `io.at`；旧目标层语义（.vm.at/.rs.at/.c.at）不变。
    #[test]
    fn plan1043_provider_suffixes_map_into_the_module_not_new_public_modules() {
        use std::fs;
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("auto");
        fs::create_dir_all(&root).unwrap();
        fs::write(
            root.join("io.at"),
            "type File { pub static fn open(path str) File; pub fn read_text() str }",
        )
        .unwrap();
        fs::write(root.join("io.at.at"), "fn io_impl_probe() int { return 1 }").unwrap();
        fs::write(root.join("io.py.at"), "fn py_impl_probe() int { return 4 }").unwrap();
        fs::write(root.join("io.c.at"), "ext File { }").unwrap();
        let inventory = super::scan_inventory(&root);
        inventory.assert_sorted();
        let io = inventory.module("io").expect("module io");
        let kinds: Vec<_> = io.layers.iter().map(|l| l.kind).collect();
        use crate::model::LayerKind;
        assert!(kinds.contains(&LayerKind::Public), "{kinds:?}");
        assert!(
            kinds.contains(&LayerKind::C),
            "old target layer unchanged: {kinds:?}"
        );
        assert!(
            kinds.contains(&LayerKind::Other),
            "at/py provider layers land as Other: {kinds:?}"
        );
        assert!(
            inventory.module("io.at").is_none(),
            "`io.at.at` must never be listed as an independent public module"
        );
        assert_eq!(inventory.files_total, 4);
    }

    #[test]
    fn selected_sdk_stdlib_is_authoritative() {
        use std::{fs, path::PathBuf, process::Command};
        const CHILD: &str = "PLAN890_STDLIB_OWNER_PROBE";
        if let Ok(mode) = std::env::var(CHILD) {
            let result = super::repo_stdlib_root();
            if mode.starts_with("missing") {
                assert!(
                    result.is_err(),
                    "selected SDK must not borrow ambient stdlib"
                );
            } else {
                let expected = PathBuf::from(std::env::var_os("PLAN890_EXPECT_STDLIB").unwrap());
                assert_eq!(result.unwrap(), expected.canonicalize().unwrap());
            }
            return;
        }
        let temporary = tempfile::tempdir().unwrap();
        let selected = temporary.path().join("selected");
        let install = temporary.path().join("installed");
        let ambient = temporary.path().join("ambient");
        for root in [&selected, &install.join("sdk"), &ambient] {
            fs::create_dir_all(root.join("stdlib/auto")).unwrap();
        }
        fs::create_dir_all(ambient.join("crates/ambient")).unwrap();
        let original = std::env::current_exe().unwrap();
        let installed_exe = install.join(format!("probe{}", std::env::consts::EXE_SUFFIX));
        fs::copy(&original, &installed_exe).unwrap();
        for mode in [
            "explicit",
            "explicit-crate",
            "explicit-delivery",
            "missing-explicit",
            "adjacent",
            "missing-adjacent",
        ] {
            if mode == "missing-adjacent" {
                fs::remove_dir(install.join("sdk/stdlib/auto")).unwrap();
            }
            let adjacent = mode.ends_with("adjacent");
            let mut command = Command::new(if adjacent { &installed_exe } else { &original });
            command.args(["--exact", "loader::selection_tests::selected_sdk_stdlib_is_authoritative", "--nocapture"])
                .env(CHILD, mode)
                .env("CARGO_MANIFEST_DIR", ambient.join("crates/ambient"))
                .env_remove("AUTO_STDLIB_ROOT")
                .env_remove("AUTO_LANG_ROOT")
                .env_remove("AUTO_LANG_CRATE")
                .env_remove("AUTO_DELIVERY_SOURCE_ROOT")
                .env_remove("AUTO_STDLIB_NO_DEV_FALLBACK")
                .env("PLAN890_EXPECT_STDLIB", if adjacent { install.join("sdk/stdlib/auto") } else { selected.join("stdlib/auto") });
            if !adjacent {
                let key = match mode {
                    "explicit-crate" => "AUTO_LANG_CRATE",
                    "explicit-delivery" => "AUTO_DELIVERY_SOURCE_ROOT",
                    _ => "AUTO_LANG_ROOT",
                };
                command.env(
                    key,
                    if mode.starts_with("missing") {
                        temporary.path().join("absent-sdk")
                    } else if mode == "explicit-crate" {
                        selected.join("crates/auto-lang")
                    } else {
                        selected.clone()
                    },
                );
            }
            let output = command.output().unwrap();
            assert!(
                output.status.success()
                    && String::from_utf8_lossy(&output.stdout).contains("1 passed"),
                "{mode}: stdout={} stderr={}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
        }
    }
}
