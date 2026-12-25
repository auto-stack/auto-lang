//! Compatibility dispatcher: IPC stays here; HTTP generation is owned by Web.
pub use auto_generation_core::shared_generation::*;
pub use auto_generation_core::source_owner::fnv1a;
use auto_val::AutoResult;
// PLAN-906: auto-web 依赖退役——原 `pub use auto_web::api_gen::{backend_
// generation_is_fresh, current_generated_api_assembly, generate_initial_data_
// pub, install_project_api_glue}` 四符号四仓零消费者（UI 经 auto_web 直连）。
use std::path::Path;
pub fn generate_api(root_dir: &Path, backend: &str) -> AutoResult<()> {
    if backend != "tauri" {
        // PLAN-906: 非 tauri 生成归 Web owner——调用方直连 auto_web::generate_api
        // （UI vue 腿已如此）。具名错误，不静默降级。
        return Err(format!(
            "generate_api: backend '{backend}' is Web-owned; call auto_web::generate_api directly (PLAN-906 language/web boundary)"
        )
        .into());
    }

    // Plan 061:统一契约定位 —— 本地 src/back/ | back/,或 pac.at
    // `back: { project }` 指向的外部后端项目(前端可无本地 back/)。
    let api_file = match auto_ace_config::config::resolve_back_api(root_dir) {
        Some(f) => f,
        // No backend contract found anywhere, skip generation
        None => return Ok(()),
    };
    let back_dir = api_file
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| root_dir.to_path_buf());

    // Read API file
    let api_content = std::fs::read_to_string(&api_file)
        .map_err(|e| format!("Failed to read {}: {}", api_file.display(), e))?;

    // PLAN-734 T-04（D4）：strict 解析门——full-parse 失败 = Err（解析错误
    // 不再静默落 lenient/空提取；AC-04）。lenient 退役为显式
    // `AUTO_API_LENIENT=1`（产物按 scaffold 语义——不含业务体）。
    let strict_parse = std::env::var("AUTO_API_LENIENT")
        .map(|v| v != "1")
        .unwrap_or(true);
    let api_module = match try_full_parse(&api_content) {
        Some(module) => module,
        None if strict_parse => {
            return Err(format!(
                "api.at parse failed ({}); fix the parse error or set AUTO_API_LENIENT=1 for scaffold-only extraction",
                api_file.display()
            )
            .into());
        }
        None => {
            // Lenient extraction for files with module references like `use db`
            match extract_api_lenient(&api_content) {
                Some(m) => {
                    println!("  ℹ Using lenient API extraction (scaffold: no bodies)");
                    m
                }
                None => {
                    println!("  ⚠ Could not extract API definitions");
                    // PLAN-906: vue 腿的 glue 兜底归 auto_web::generate_api
                    // （本函数仅 tauri，非 tauri 已在入口具名拒绝）。
                    return Ok(());
                }
            }
        }
    };

    // Check if any endpoints or types were extracted
    if api_module.endpoints.is_empty() && api_module.types.is_empty() {
        println!("  ⚠ No API endpoints or types found");
        // Plan 559 W2 的 vue TS-twin glue 兜底随 vue 腿归 auto_web::
        // generate_api（PLAN-906；本函数仅 tauri，此处不再有 vue 分支）。
        return Ok(());
    }

    // PLAN-734 T-04：契约预检——HTTP 专属种类（File/Upload）在非 HTTP 消费
    // 面（tauri 命令生成）按矩阵拒绝；显式 Response/Stream 保持各自形态。
    // （rust/vue 后端经 HTTP 承载，无此限制。）
    if backend == "tauri" {
        for ep in &api_module.endpoints {
            // PLAN-776 T-06：读提取期冻结的来源身份分类。
            let kind = ep.response;
            if kind.is_http_exclusive() {
                return Err(format!(
                    "api endpoint `{}.{}` returns an HTTP-exclusive kind ({:?}); Tauri IPC cannot carry it — call the HTTP URL instead",
                    api_file.display(),
                    ep.fn_name,
                    kind
                )
                .into());
            }
        }
    }

    // Generate code based on backend
    match backend {
        "tauri" => {
            generate_tauri_api(&api_module, root_dir)?;
        }
        _ => {
            // No API generation for other backends
        }
    }

    Ok(())
}

/// Generate Tauri API code
fn generate_tauri_api(
    api_module: &auto_api_contract::ApiModule,
    root_dir: &Path,
) -> AutoResult<()> {
    let vue_dir = root_dir.join("gen").join("front").join("vue");
    let tauri_src_dir = vue_dir.join("src-tauri").join("src");

    // Ensure directories exist
    std::fs::create_dir_all(&tauri_src_dir)
        .map_err(|e| format!("Failed to create directory: {}", e))?;

    // Generate Tauri commands. PLAN-1073: the contract types come from the
    // generated backend crate (one definition serves the command signatures
    // and the backend bodies — no same-name/different-type halves).
    let tauri_code = auto_api_contract::TauriGenerator::new()
        .generate_with_types(api_module, Some(&tauri_backend_lib_ident(root_dir)));
    std::fs::write(tauri_src_dir.join("commands.rs"), &tauri_code)
        .map_err(|e| format!("Failed to write commands.rs: {}", e))?;

    // Generate TypeScript IPC client for Tauri (uses invoke instead of fetch)
    let ts_ipc_code = generate_tauri_ts_client(api_module);

    // Write to src/lib/api.ts so Vue imports resolve correctly
    let lib_dir = vue_dir.join("src").join("lib");
    std::fs::create_dir_all(&lib_dir)
        .map_err(|e| format!("Failed to create lib directory: {}", e))?;
    std::fs::write(lib_dir.join("api.ts"), &ts_ipc_code)
        .map_err(|e| format!("Failed to write src/lib/api.ts: {}", e))?;

    // Also write to src/api/client.ts for backward compatibility
    let api_dir = vue_dir.join("src").join("api");
    std::fs::create_dir_all(&api_dir)
        .map_err(|e| format!("Failed to create api directory: {}", e))?;
    std::fs::write(api_dir.join("client.ts"), &ts_ipc_code)
        .map_err(|e| format!("Failed to write client.ts: {}", e))?;

    println!("  ✓ Generated Tauri commands: src-tauri/src/commands.rs");
    println!("  ✓ Generated TypeScript IPC client: src/lib/api.ts");

    Ok(())
}

/// Cargo package name of the generated Tauri backend crate for `root_dir`.
///
/// PLAN-1073: single source for both halves of the wire — the backend
/// generator names the crate, and the Tauri shell's `src-tauri/Cargo.toml`
/// depends on it by this exact name.
pub fn tauri_backend_package_name(root_dir: &Path) -> String {
    let base: String = root_dir
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("myapp")
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    let base = if base.is_empty() {
        "app".to_string()
    } else if base.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        // Plan 328: Cargo rejects package names starting with a digit.
        format!("app-{base}")
    } else {
        base
    };
    format!("{base}-back")
}

/// Rust identifier of the generated backend crate (`-` -> `_`), as used by
/// `use <ident> as api;` in the Tauri shell and the type re-export.
pub fn tauri_backend_lib_ident(root_dir: &Path) -> String {
    tauri_backend_package_name(root_dir).replace('-', "_")
}

/// `user_id` -> `userId`. Tauri 2 resolves IPC argument keys in camelCase
/// against snake_case Rust parameters, so the client must send the camelCase
/// spelling of each contract parameter (PLAN-1073; single-word names are
/// unchanged).
fn to_camel_case(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut upper_next = false;
    for ch in name.chars() {
        if ch == '_' {
            upper_next = true;
            continue;
        }
        if upper_next {
            out.extend(ch.to_uppercase());
            upper_next = false;
        } else {
            out.push(ch);
        }
    }
    out
}

/// Element type of a stream return (`~Stream<Note>` -> `Note`); `None` when
/// the return type is not a stream.
fn stream_element_type(return_type: &str) -> Option<&str> {
    // The extractor records `~Stream<Note>` as `Future<Stream<Note>>` or `Stream<Note>`; accept all.
    let mut t = return_type.trim().trim_start_matches('~');
    if let Some(inner) = t.strip_prefix("Future<").and_then(|s| s.strip_suffix('>')) {
        t = inner.trim();
    }
    for prefix in ["Stream<", "Iter<"] {
        if let Some(inner) = t.strip_prefix(prefix) {
            return Some(inner.strip_suffix('>').unwrap_or(inner).trim());
        }
    }
    None
}

/// Generate a Tauri IPC TypeScript client using `invoke`
fn generate_tauri_ts_client(api_module: &auto_api_contract::ApiModule) -> String {
    let mut lines = vec![
        "import { invoke, Channel } from '@tauri-apps/api/core';".to_string(),
        "".to_string(),
    ];

    // Type definitions
    for api_type in &api_module.types {
        lines.push(format!("export interface {} {{", api_type.name));
        for field in &api_type.fields {
            let ts_type = auto_type_to_ts(&field.ty);
            let optional = if field.optional { "?" } else { "" };
            lines.push(format!("    {}{}: {};", field.name, optional, ts_type));
        }
        lines.push("}".to_string());
        lines.push("".to_string());
    }

    // IPC functions
    for endpoint in &api_module.endpoints {
        let params_ts: Vec<String> = endpoint
            .params
            .iter()
            .map(|p| {
                let ts_type = auto_type_to_ts(&p.ty);
                format!("{}: {}", p.name, ts_type)
            })
            .collect();

        // Stream endpoints: the Rust command takes `on_event: Channel` and
        // pushes one message per item — the caller owns the Channel.
        // PLAN-1073: previously the client ignored the stream and sent a bare
        // `invoke`, which the command rejects (missing required key `onEvent`).
        if endpoint.response == auto_api_contract::contract::ResponseKind::Stream {
            let item = stream_element_type(&endpoint.return_type).unwrap_or("unknown");
            let item_ts = auto_type_to_ts(item);
            let args = if params_ts.is_empty() {
                format!("onEvent: Channel<{item_ts}>")
            } else {
                format!("{}, onEvent: Channel<{item_ts}>", params_ts.join(", "))
            };
            lines.push(format!(
                "export function {}({}): Promise<void> {{",
                endpoint.fn_name, args
            ));
            let mut keys: Vec<String> = endpoint
                .params
                .iter()
                .map(|p| to_camel_case(&p.name))
                .collect();
            keys.push("onEvent".to_string());
            lines.push(format!(
                "    return invoke('{}', {{ {} }});",
                endpoint.fn_name,
                keys.join(", ")
            ));
            lines.push("}".to_string());
            lines.push("".to_string());
            continue;
        }

        let return_ts = auto_type_to_ts(&endpoint.return_type);
        let args_str = if params_ts.is_empty() {
            "".to_string()
        } else {
            params_ts.join(", ")
        };

        if params_ts.is_empty() {
            lines.push(format!(
                "export async function {}(): Promise<{}> {{",
                endpoint.fn_name, return_ts
            ));
            lines.push(format!("    return invoke('{}');", endpoint.fn_name));
        } else {
            lines.push(format!(
                "export async function {}({}): Promise<{}> {{",
                endpoint.fn_name, args_str, return_ts
            ));
            lines.push(format!(
                "    return invoke('{}', {{ {} }});",
                endpoint.fn_name,
                endpoint
                    .params
                    .iter()
                    .map(|p| format!("{}: {}", to_camel_case(&p.name), p.name))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        lines.push("}".to_string());
        lines.push("".to_string());
    }

    lines.join("\n")
}

/// Convert Auto type to TypeScript type
fn auto_type_to_ts(auto_type: &str) -> String {
    let auto_type = auto_type.trim();
    // Handle prefix ?T (Auto Option syntax: ?Note, ?int)
    if let Some(inner) = auto_type.strip_prefix('?') {
        return format!("{} | null", auto_type_to_ts(inner));
    }
    // Handle suffix T? (alternative Option syntax)
    if auto_type.ends_with('?') {
        let inner = &auto_type[..auto_type.len() - 1];
        return format!("{} | null", auto_type_to_ts(inner));
    }
    if auto_type.starts_with("[]") || auto_type.starts_with("List<") {
        let inner = if auto_type.starts_with("[]") {
            &auto_type[2..]
        } else if let Some(close) = auto_type.find('>') {
            &auto_type[5..close]
        } else {
            auto_type
        };
        return format!("{}[]", auto_type_to_ts(inner));
    }
    match auto_type {
        "int" | "i32" | "i64" | "long" | "uint" | "u32" | "u64" | "ulong" => "number".to_string(),
        "float" | "f32" | "double" | "f64" => "number".to_string(),
        "bool" | "boolean" => "boolean".to_string(),
        "str" | "string" | "String" => "string".to_string(),
        "void" | "()" => "void".to_string(),
        _ => auto_type.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plan734_tauri_mock_dispatcher_invokes_generated_command() {
        // 最小 api 实现（生成命令引用 crate::api::echo——本测试以局部模块
        // 提供同形实现，command 体本身来自生成器 fixture）。
        mod api {
            use serde::{Deserialize, Serialize};

            #[derive(Debug, Clone, Serialize, serde::Deserialize)]
            pub struct Echo {
                pub ok: bool,
                pub n: i32,
                pub tag: String,
            }

            pub fn echo(n: i32, tag: String) -> Echo {
                Echo { ok: true, n, tag }
            }
        }
        // 生成的命令体（与 fixture 逐字一致由上面的锁测试保证——此处仅
        // 保留 dispatcher 所需的 command 定义）。
        #[tauri::command]
        fn echo(n: i32, tag: String) -> api::Echo {
            api::echo(n, tag)
        }

        let app = tauri::test::mock_builder()
            .invoke_handler(tauri::generate_handler![echo])
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .expect("mock app builds");
        let webview = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .expect("mock webview builds");

        let body = serde_json::json!({ "n": 42, "tag": "hi" });
        let resp = tauri::test::get_ipc_response(
            &webview,
            tauri::webview::InvokeRequest {
                cmd: "echo".into(),
                callback: tauri::ipc::CallbackFn(0),
                error: tauri::ipc::CallbackFn(1),
                url: if cfg!(any(windows, target_os = "android")) {
                    "http://tauri.localhost"
                } else {
                    "tauri://localhost"
                }
                .parse()
                .unwrap(),
                body: tauri::ipc::InvokeBody::Json(body),
                headers: Default::default(),
                invoke_key: tauri::test::INVOKE_KEY.to_string(),
            },
        )
        .expect("dispatcher resolves");

        let echo: api::Echo = resp.deserialize().expect("body deserializes to Echo");
        assert!(echo.ok);
        assert_eq!(echo.n, 42);
        assert_eq!(echo.tag, "hi");
    }
    #[test]
    fn test_plan734_tauri_fixture_matches_generator() {
        let api = r#"
pub type Echo = { ok: bool, n: int, tag: str }

#[api(method = "POST", path = "/api/echo")]
pub fn echo(n int, tag str) Echo {
    return Echo { ok: true, n: n, tag: tag }
}
"#;
        let module = try_full_parse(api).expect("parse");
        use auto_api_contract::TargetGenerator as _;
        let generated = auto_api_contract::TauriGenerator::new().generate(&module);
        let root = std::env::var_os("AUTO_MAN_ROOT")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| {
                let sibling =
                    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../auto-man");
                if sibling.is_dir() {
                    sibling
                } else {
                    std::path::PathBuf::from("D:/autostack/auto-man")
                }
            });
        let path = root.join("crates/auto-man/tests/fixtures/plan734_commands_fixture.rs.txt");
        let fixture = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("required Tauri fixture {}: {e}", path.display()));
        assert_eq!(
            generated.trim(),
            fixture.trim(),
            "generator drift vs fixture"
        );
    }
    /// PLAN-1073: IPC argument keys are camelCase (Tauri 2 resolves them
    /// against snake_case Rust parameters); stream endpoints hand the caller's
    /// Channel to the command.
    #[test]
    fn plan1073_tauri_client_camel_case_keys_and_channel_streams() {
        let module = try_full_parse(
            r#"
pub type Note = { id: int }

#[api(method = "POST", path = "/api/notes")]
pub fn update_note(note_id int, note_title str) Note {
    return Note { id: note_id }
}

#[api(method = "GET", path = "/api/ticks")]
pub fn ticks() ~Stream<Note> {
    return db.ticks()
}
"#,
        )
        .expect("parse");
        let ts = generate_tauri_ts_client(&module);
        // TS parameter names are unchanged; only the IPC argument keys
        // Tauri resolves are camelCase.
        assert!(
            ts.contains("update_note(note_id: number, note_title: string): Promise<Note> {"),
            "{ts}"
        );
        assert!(
            ts.contains("invoke('update_note', { noteId: note_id, noteTitle: note_title })"),
            "{ts}"
        );
        assert!(
            ts.contains("import { invoke, Channel } from '@tauri-apps/api/core';"),
            "{ts}"
        );
        assert!(
            ts.contains("export function ticks(onEvent: Channel<Note>): Promise<void> {"),
            "{ts}"
        );
        assert!(ts.contains("invoke('ticks', { onEvent })"), "{ts}");
        assert_eq!(to_camel_case("id"), "id");
        assert_eq!(to_camel_case("user_id"), "userId");
    }

    #[test]
    fn plan1073_tauri_backend_package_name_is_cargo_valid() {
        let p = |name: &str| {
            let base = std::env::temp_dir().join(name);
            (
                tauri_backend_package_name(&base),
                tauri_backend_lib_ident(&base),
            )
        };
        assert_eq!(
            p("todo"),
            ("todo-back".to_string(), "todo_back".to_string())
        );
        assert_eq!(p("013-todo").0, "app-013-todo-back");
        assert_eq!(p("app-013-todo-back").1, "app_013_todo_back_back");
        let (odd, ident) = p("my app");
        assert_eq!(odd, "myapp-back");
        assert_eq!(ident, "myapp_back");
    }

    #[test]
    fn test_plan730_tauri_upload_unsupported() {
        use auto_api_contract::TauriGenerator;
        let api = r#"
pub type UploadMeta = { name: str }

#[api(method = "POST", path = "/api/uploads")]
pub fn upload(req UploadRequest) ~UploadReceipt {
    return http.upload_error(201, "x")
}
"#;
        let module = try_full_parse(api).expect("full parse");
        let gen = TauriGenerator::new();
        use auto_api_contract::TargetGenerator as _;
        let cmds = gen.generate(&module);
        assert!(
            cmds.contains("PLAN-730: upload endpoint `upload` requires HTTP transport"),
            "unsupported diagnostic: {cmds}"
        );
        assert!(!cmds.contains("invoke_upload"), "{cmds}");
    }
}
