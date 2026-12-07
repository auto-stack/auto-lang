//! PLAN-738：全库 inventory 装载器。扫描 stdlib 根下全部 `.at` 文件（公共
//! + 目标层），用**实际语言 parser**（`Parser::new_with_type_store`，生产
//! 装载同款构造）提取公开符号；解析失败逐项记 diagnostic，不删分母。
//!
//! 便携源 ID = stdlib 根相对路径（正斜杠）；模块身份 = 剥层后缀的相对路径
//! 点分（`encoding/base64.rs.at` → `encoding.base64`）。仅扫描 `.at`——
//! 生成 C 产物（.c/.h）属构建输出，不进符号分母。

use std::path::{Path, PathBuf};

use crate::error::AutoResult;

use super::model::{
    fnv1a64, AssemblyDiagnostic, LayerInventory, LayerKind, ModuleInventory, ParseStatus,
    StdlibInventory, SymbolEntry, SymbolKind, VerificationLevel, INVENTORY_SCHEMA_VERSION,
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
            .map_err(|e| crate::error::AutoError::Msg(format!("invalid AUTO_STDLIB_ROOT: {e}")));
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
        return Err(crate::error::AutoError::Msg(format!(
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
    Err(crate::error::AutoError::Msg(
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
        return Err(crate::error::AutoError::Msg(format!(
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
        return Err(crate::error::AutoError::Msg(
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
        return Err(crate::error::AutoError::Msg(
            "invalid semantic contracts; refusing assembly fingerprint".into(),
        ));
    }
    mix(super::providers::catalog_schema_version() as u64);
    mix(fnv1a64(include_str!(
        "../../../../stdlib/assembly-providers.json"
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
    mix(fnv1a64(include_str!("../a2r_std.rs")));
    mix(fnv1a64(include_str!("../vm/ffi/stdlib.rs")));
    mix(fnv1a64(include_str!("../vm/ffi/stdlib/crash_trace.rs")));
    mix(fnv1a64(include_str!("../vm/ffi/stdlib/file_io.rs")));
    mix(fnv1a64(include_str!("../vm/ffi/stdlib/http_client.rs")));
    mix(fnv1a64(include_str!("../vm/ffi/stdlib/image.rs")));
    mix(fnv1a64(include_str!("../vm/ffi/stdlib/math.rs")));
    mix(fnv1a64(include_str!("../vm/ffi/stdlib/sqlite.rs")));
    mix(fnv1a64(include_str!("../vm/ffi/stdlib/strings_json.rs")));
    mix(fnv1a64(include_str!("../vm/ffi/stdlib/sys_env.rs")));
    // PLAN-884 T-04：基础设施域文件入指纹闭包（迁移源不得静默缺列）。
    mix(fnv1a64(include_str!("../vm/ffi/stdlib/request_root.rs")));
    mix(fnv1a64(include_str!("../vm/ffi/stdlib/storage.rs")));
    mix(fnv1a64(include_str!("../vm/ffi/stdlib/exit_audit.rs")));
    mix(fnv1a64(include_str!("../vm/ffi/stdlib/http_async.rs")));
    mix(fnv1a64(include_str!(
        "../vm/ffi/stdlib/rust_stdlib_dispatch.rs"
    )));
    mix(fnv1a64(include_str!("../vm/native_catalog.rs")));
    // PLAN-884 T-05：call_inner 主题拆分文件入指纹闭包。
    mix(fnv1a64(include_str!(
        "../trans/rust/call_emit/call_bare_builtins.rs"
    )));
    mix(fnv1a64(include_str!(
        "../trans/rust/call_emit/call_bina_methods.rs"
    )));
    mix(fnv1a64(include_str!(
        "../trans/rust/call_emit/call_dot_methods.rs"
    )));
    mix(fnv1a64(include_str!(
        "../trans/rust/call_emit/call_generic_fallback.rs"
    )));
    mix(fnv1a64(include_str!(
        "../trans/rust/call_emit/call_macro_shapes.rs"
    )));
    mix(fnv1a64(include_str!(
        "../trans/rust/call_emit/call_module_methods.rs"
    )));
    mix(fnv1a64(include_str!(
        "../trans/rust/call_emit/call_tag_ctor.rs"
    )));
    mix(fnv1a64(include_str!(
        "../trans/rust/call_emit/call_task.rs"
    )));
    mix(fnv1a64(include_str!(
        "../trans/rust/call_emit/call_value_ctors.rs"
    )));
    // PLAN-884 T-06：主题算法模块入指纹闭包。
    mix(fnv1a64(include_str!("../trans/rust/semantics.rs")));
    mix(fnv1a64(include_str!("../trans/rust/semantics/walk.rs")));
    mix(fnv1a64(include_str!("../trans/rust/ast_scans.rs")));
    mix(fnv1a64(include_str!("../trans/rust/merged_fixes.rs")));
    mix(fnv1a64(include_str!("../trans/rust/post_fixes.rs")));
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

    let mut inv = StdlibInventory {
        schema_version: INVENTORY_SCHEMA_VERSION,
        root: PORTABLE_ROOT.to_string(),
        files_total,
        modules,
        diagnostics,
        contracts,
    };
    if !inv.contracts.operations.is_empty() {
        super::contracts::audit_providers(
            &mut inv,
            &crate::vm::native::NativeInterface::production(),
        );
        inv.diagnostics
            .sort_by(|a, b| diag_sort(a).cmp(&diag_sort(b)));
    }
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

/// 解析单层并提取公开符号（生产装载同款构造）。
pub fn parse_layer(content: &str, kind: LayerKind, file: String) -> LayerInventory {
    let shared: std::sync::Arc<std::sync::RwLock<crate::types::TypeStore>> =
        std::sync::Arc::new(std::sync::RwLock::new(crate::types::TypeStore::new()));
    parse_layer_with_store(content, kind, file, shared)
}

pub fn parse_layer_with_store(
    content: &str,
    kind: LayerKind,
    file: String,
    shared: std::sync::Arc<std::sync::RwLock<crate::types::TypeStore>>,
) -> LayerInventory {
    let content_hash = fnv1a64(content);
    let mut parser = crate::parser::Parser::new_with_type_store(content, shared);
    let ast = match parser.parse() {
        Ok(ast) => ast,
        Err(e) => {
            return LayerInventory {
                kind,
                file,
                content_hash,
                parse: ParseStatus::Failed {
                    error: format!("{e:?}"),
                },
                symbols: Vec::new(),
            };
        }
    };

    let mut symbols: Vec<SymbolEntry> = Vec::new();
    for stmt in &ast.stmts {
        match stmt {
            crate::ast::Stmt::Fn(f) => push_fn(&mut symbols, f, None, content),
            crate::ast::Stmt::TypeDecl(t) => {
                symbols.push(SymbolEntry {
                    name: t.name.to_string(),
                    kind: SymbolKind::Type,
                    is_pub: t.is_pub,
                    is_vm_decl: false,
                    arity: 0,
                    signature: None,
                    has_body: false,
                    source_span: None,
                    verification: VerificationLevel::Declared,
                });
                for member in &t.members {
                    symbols.push(SymbolEntry {
                        name: format!("{}.{}", t.name, member.name),
                        kind: SymbolKind::Field,
                        is_pub: t.is_pub,
                        is_vm_decl: false,
                        arity: 0,
                        signature: Some(super::model::LogicalSignature {
                            parameters: Vec::new(),
                            parameter_modes: Vec::new(),
                            returns: member.ty.unique_name().to_string(),
                            is_static: false,
                            has_self: false,
                            generics: Vec::new(),
                            attributes: member.attrs.iter().map(ToString::to_string).collect(),
                        }),
                        has_body: member.value.is_some(),
                        source_span: None,
                        verification: VerificationLevel::Declared,
                    });
                }
                for m in &t.methods {
                    push_fn(&mut symbols, m, Some(t.name.as_str()), content);
                }
            }
            crate::ast::Stmt::EnumDecl(decl) => {
                push_declaration(
                    &mut symbols,
                    decl.name.as_str(),
                    SymbolKind::Type,
                    decl.is_pub,
                    None,
                );
                if let crate::ast::EnumKind::Heterogeneous { methods, .. } = &decl.kind {
                    for method in methods {
                        push_fn(&mut symbols, method, Some(decl.name.as_str()), content);
                    }
                }
            }
            crate::ast::Stmt::Ext(e) => {
                for m in &e.methods {
                    push_fn(&mut symbols, m, Some(e.target.as_str()), content);
                }
            }
            crate::ast::Stmt::SpecDecl(spec) => {
                push_declaration(
                    &mut symbols,
                    spec.name.as_str(),
                    SymbolKind::Spec,
                    spec.is_pub,
                    None,
                );
                for method in &spec.methods {
                    symbols.push(SymbolEntry {
                        name: format!("{}.{}", spec.name, method.name),
                        kind: SymbolKind::Method,
                        is_pub: spec.is_pub,
                        is_vm_decl: false,
                        arity: method.params.len(),
                        signature: Some(super::model::LogicalSignature {
                            parameters: method
                                .params
                                .iter()
                                .map(|p| p.ty.unique_name().to_string())
                                .collect(),
                            parameter_modes: method
                                .params
                                .iter()
                                .map(|p| format!("{:?}", p.mode))
                                .collect(),
                            returns: method.ret.unique_name().to_string(),
                            is_static: false,
                            has_self: true,
                            generics: Vec::new(),
                            attributes: Vec::new(),
                        }),
                        has_body: method.body.is_some(),
                        source_span: None,
                        verification: VerificationLevel::Declared,
                    });
                }
            }
            crate::ast::Stmt::Alias(alias) => push_declaration(
                &mut symbols,
                alias.alias.as_str(),
                SymbolKind::Alias,
                false,
                Some(alias.target.to_string()),
            ),
            crate::ast::Stmt::TypeAlias(alias) => push_declaration(
                &mut symbols,
                alias.name.as_str(),
                SymbolKind::Alias,
                false,
                Some(alias.target.unique_name().to_string()),
            ),
            _ => {}
        }
    }
    let symbol_count = symbols.len();
    symbols.sort_by(|a, b| a.name.cmp(&b.name));
    LayerInventory {
        kind,
        file,
        content_hash,
        parse: ParseStatus::Parsed { symbol_count },
        symbols,
    }
}

fn push_declaration(
    symbols: &mut Vec<SymbolEntry>,
    name: &str,
    kind: SymbolKind,
    is_pub: bool,
    target: Option<String>,
) {
    symbols.push(SymbolEntry {
        name: name.into(),
        kind,
        is_pub,
        is_vm_decl: false,
        arity: 0,
        signature: target.map(|returns| super::model::LogicalSignature {
            parameters: Vec::new(),
            parameter_modes: Vec::new(),
            returns,
            is_static: false,
            has_self: false,
            generics: Vec::new(),
            attributes: Vec::new(),
        }),
        has_body: false,
        source_span: None,
        verification: VerificationLevel::Declared,
    });
}

fn push_fn(symbols: &mut Vec<SymbolEntry>, f: &crate::ast::Fn, owner: Option<&str>, content: &str) {
    // 归一身份：限定方法 `Owner.name`（parser 的 parent 或 ext/type owner）；
    // 顶层裸名 fn 保持裸名（net.at 的 `pub fn TcpListener.accept` 由 parent
    // 归一为 `TcpListener.accept`）。
    let name = match (&f.parent, owner) {
        (Some(p), _) => format!("{p}.{}", f.name),
        (None, Some(o)) => format!("{o}.{}", f.name),
        (None, None) => f.name.to_string(),
    };
    symbols.push(SymbolEntry {
        name,
        kind: if f.parent.is_some() || owner.is_some() {
            SymbolKind::Method
        } else {
            SymbolKind::Fn
        },
        is_pub: f.is_pub,
        is_vm_decl: matches!(f.kind, crate::ast::FnKind::VmFunction),
        arity: f.params.len(),
        signature: Some(super::model::LogicalSignature {
            parameters: f
                .params
                .iter()
                .map(|p| p.ty.unique_name().to_string())
                .collect(),
            parameter_modes: f.params.iter().map(|p| format!("{:?}", p.mode)).collect(),
            returns: if matches!(f.ret, crate::ast::Type::Unknown) {
                f.ret_name
                    .as_ref()
                    .map(ToString::to_string)
                    .unwrap_or_else(|| f.ret.unique_name().to_string())
            } else {
                f.ret.unique_name().to_string()
            },
            is_static: f.is_static,
            has_self: (owner.is_some() || f.parent.is_some()) && !f.is_static,
            generics: f.type_params.iter().map(|p| p.name.to_string()).collect(),
            attributes: f.attrs.iter().map(ToString::to_string).collect(),
        }),
        has_body: !f.body.stmts.is_empty() || source_has_body(content, f.span),
        source_span: f.span,
        verification: VerificationLevel::Declared,
    });
}

pub(crate) fn source_has_body(content: &str, span: Option<(usize, usize)>) -> bool {
    let Some((offset, length)) = span else {
        return false;
    };
    let Some(source) = content.get(offset..offset.saturating_add(length)) else {
        return false;
    };
    let mut lexer = crate::lexer::Lexer::new(source);
    let mut parentheses = 0usize;
    while let Ok(token) = lexer.next() {
        use crate::token::TokenKind;
        match token.kind {
            TokenKind::LParen => parentheses += 1,
            TokenKind::RParen => parentheses = parentheses.saturating_sub(1),
            TokenKind::LBrace if parentheses == 0 => return true,
            TokenKind::EOF => break,
            _ => {}
        }
    }
    false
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
        use crate::stdlib_assembly::model::LayerKind;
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
            command.args(["--exact", "stdlib_assembly::loader::selection_tests::selected_sdk_stdlib_is_authoritative", "--nocapture"])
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
