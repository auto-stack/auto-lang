//! Tauri Command Generator
//!
//! Plan 102 Phase 5.2: Generate Tauri commands from API definitions

use super::TargetGenerator;
use crate::{ApiEndpoint, ApiModule};

/// Tauri command generator
pub struct TauriGenerator {
    /// Indentation string
    indent: String,
}

impl TauriGenerator {
    pub fn new() -> Self {
        Self::default()
    }
}

impl Default for TauriGenerator {
    fn default() -> Self {
        Self {
            indent: "    ".to_string(),
        }
    }
}

impl TauriGenerator {
    /// Convert Auto type to Rust type
    fn to_rust_type(&self, auto_type: &str) -> String {
        let trimmed = auto_type.trim();

        // Plan 329: ~Iter<T> / ~Stream<T> → extract inner element type T
        // (SSE handlers use Channel, not the stream type directly)
        if trimmed.starts_with("~Iter<") || trimmed.starts_with("~Stream<") {
            let inner = &trimmed[6..trimmed.len() - 1];
            return self.to_rust_type(inner);
        }

        // Handle optional types: Auto prefix `?T` (the form the examples use)
        // and suffix `T?`. PLAN-1073: the prefix form used to fall through
        // verbatim (`-> ?Todo` — not Rust).
        let (base_type, is_optional) = if let Some(inner) = trimmed.strip_prefix('?') {
            (inner, true)
        } else if let Some(inner) = trimmed.strip_suffix('?') {
            (inner, true)
        } else {
            (trimmed, false)
        };

        // Handle slice types []T
        let rust_type = if let Some(inner) = base_type.strip_prefix("[]") {
            if inner.is_empty() {
                "Vec<()>".to_string()
            } else {
                format!("Vec<{}>", self.to_rust_type(inner))
            }
        } else if base_type.starts_with('[') {
            // Handle fixed array types [N]T -> Vec<T>
            if let Some(close_idx) = base_type.find(']') {
                let rest = &base_type[close_idx + 1..];
                if !rest.is_empty() {
                    format!("Vec<{}>", self.to_rust_type(rest))
                } else {
                    base_type.to_string()
                }
            } else {
                base_type.to_string()
            }
        } else {
            // Basic type mappings
            match base_type {
                "int" | "i32" => "i32".to_string(),
                "i64" | "long" => "i64".to_string(),
                "u32" | "uint" => "u32".to_string(),
                "u64" | "ulong" => "u64".to_string(),
                "i8" | "byte" => "i8".to_string(),
                "u8" | "ubyte" => "u8".to_string(),
                "float" | "f32" => "f32".to_string(),
                "double" | "f64" => "f64".to_string(),
                "bool" | "boolean" => "bool".to_string(),
                "str" | "string" | "String" => "String".to_string(),
                "void" => "()".to_string(),
                _ => base_type.to_string(), // Use as-is for custom types
            }
        };

        if is_optional {
            format!("Option<{}>", rust_type)
        } else {
            rust_type
        }
    }

    /// PLAN-1348：声明类型里的定长维度（`[2][3]int` → `[2, 3]`）。动态 `[]`
    /// 维度截断到它为止（其后的长度由运行期决定，不再是定长约束）。
    fn fixed_dims(ty: &str) -> Vec<u32> {
        let mut dims = Vec::new();
        let mut rest = ty.trim();
        while let Some(inner) = rest.strip_prefix('[') {
            let Some((head, tail)) = inner.split_once(']') else {
                break;
            };
            let Ok(len) = head.parse::<u32>() else {
                break;
            };
            dims.push(len);
            rest = tail.trim_start();
        }
        dims
    }

    /// PLAN-1348：逐维长度校验语句。传输布局保持 `Vec<T>`（JSON 数组不变），
    /// 但每一维在调用适配层**之前**按声明长度校验；失败即拒绝，适配层无副作用。
    fn fixed_length_guards(param: &str, dims: &[u32]) -> Vec<String> {
        let pad = "    ";
        let mut out = Vec::new();
        let mut subject = param.to_string();
        for depth in 0..dims.len() {
            let len = dims[depth];
            out.push(format!("{pad}if {subject}.len() != {len} {{"));
            out.push(format!(
                "{pad}{pad}return Err(format!(\"fixed-length array `{param}` dimension {depth} needs exactly {len} element(s); got {{}}\", {subject}.len()));",
            ));
            out.push(format!("{pad}}}"));
            if depth + 1 < dims.len() {
                let row = format!("__fixed_row_{depth}");
                out.push(format!("{pad}for {row} in &{subject} {{"));
                subject = row;
            }
        }
        for _ in 0..dims.len().saturating_sub(1) {
            out.push(format!("{pad}}}"));
        }
        out
    }
    /// Generate Tauri command function
    fn generate_command(&self, endpoint: &ApiEndpoint) -> String {
        let mut lines = Vec::new();

        // Add documentation
        if let Some(ref doc) = endpoint.doc {
            lines.push(format!("/// {}", doc));
        }

        // Add Tauri command attribute
        lines.push("#[tauri::command]".to_string());

        // Plan 329: SSE handler → Channel command (async, streaming via emit)
        // PLAN-734 T-05：契约分类（身份判定）。
        let is_sse = endpoint.response == crate::contract::ResponseKind::Stream;

        // Build function signature
        let mut params: Vec<String> = endpoint
            .params
            .iter()
            .map(|p| {
                let rust_type = self.to_rust_type(&p.ty);
                let final_type = if p.optional {
                    format!("Option<{}>", rust_type)
                } else {
                    rust_type
                };
                format!("{}: {}", p.name, final_type)
            })
            .collect();

        // SSE: add on_event: tauri::ipc::Channel parameter
        if is_sse {
            // Tauri 2.13: the item type is a type parameter (`Channel` alone
            // defaults to `InvokeResponseBody`, which a JSON value is not).
            params.push("on_event: tauri::ipc::Channel<serde_json::Value>".to_string());
        }

        let call_args: Vec<String> = endpoint.params.iter().map(|p| p.name.to_string()).collect();

        // PLAN-1348：带定长数组参数的命令在调用前逐维校验，因而可失败——
        // 返回类型包成 `Result<T, String>`（成功载荷不变，长度不符为拒绝）。
        let guards: Vec<String> = endpoint
            .params
            .iter()
            .filter(|p| !p.optional)
            .flat_map(|p| Self::fixed_length_guards(&p.name, &Self::fixed_dims(&p.ty)))
            .collect();
        let checked = !guards.is_empty();

        let signature = if is_sse {
            format!(
                "pub async fn {}({}) {{",
                endpoint.fn_name,
                params.join(", ")
            )
        } else {
            let return_type = self.to_rust_type(&endpoint.return_type);
            let return_sig = if return_type == "()" {
                "".to_string()
            } else {
                format!("-> {}", return_type)
            };
            if checked {
                format!(
                    "pub fn {}({}) -> Result<{}, String> {{",
                    endpoint.fn_name,
                    params.join(", "),
                    return_type
                )
            } else if return_sig.is_empty() {
                format!("pub fn {}({}) {{", endpoint.fn_name, params.join(", "))
            } else {
                format!(
                    "pub fn {}({}) {} {{",
                    endpoint.fn_name,
                    params.join(", "),
                    return_sig
                )
            }
        };
        lines.push(signature);

        // PLAN-730 T-06: 上传端点不经 Tauri IPC——UploadRequest 是宿主注入
        // 能力（不可序列化句柄；明确 Unsupported 诊断 + HTTP URL 指引）。
        let is_upload_endpoint = endpoint
            .params
            .iter()
            .any(|p| crate::contract::is_upload_param(&p.ty))
            || endpoint.response == crate::contract::ResponseKind::Upload;
        if is_upload_endpoint {
            lines.clear();
            lines.push(format!(
                "// PLAN-730: upload endpoint `{}` — Tauri IPC is unsupported for uploads;",
                endpoint.fn_name
            ));
            lines.push("// call the HTTP URL directly instead.".to_string());
            lines.push("#[tauri::command]".to_string());
            lines.push(format!(
                "pub fn {}() -> Result<String, String> {{",
                endpoint.fn_name
            ));
            lines.push(format!(
                "{}Err(\"PLAN-730: upload endpoint `{}` requires HTTP transport; call the HTTP URL directly instead of the Tauri IPC bridge\".to_string())",
                self.indent, endpoint.fn_name
            ));
            lines.push("}".to_string());
            return lines.join("\n");
        }

        // PLAN-729 T-05: 文件端点不经 Tauri IPC——描述符不是可序列化数据
        // （明确 Unsupported 诊断 + 改走 HTTP URL 指引，不 opaque 当成功数据）。
        if endpoint.response == crate::contract::ResponseKind::File {
            lines.clear();
            lines.push(format!(
                "// PLAN-729: file endpoint `{}` — Tauri IPC is unsupported for file responses;",
                endpoint.fn_name
            ));
            lines.push("// call the HTTP URL directly instead.".to_string());
            lines.push("#[tauri::command]".to_string());
            lines.push(format!(
                "pub fn {}() -> Result<String, String> {{",
                endpoint.fn_name
            ));
            lines.push(format!(
                "{}Err(\"PLAN-729: file endpoint `{}` requires HTTP transport; call the HTTP URL directly instead of the Tauri IPC bridge\".to_string())",
                self.indent, endpoint.fn_name
            ));
            lines.push("}".to_string());
            return lines.join(
                "
",
            );
        }

        // Plan 329: SSE handler → for loop + channel.emit (streaming).
        // Non-SSE → call api::fn and return result.
        if is_sse {
            // SSE: the backend adapter yields a `futures::Stream` of items;
            // each is emitted to the command's Channel as it arrives.
            // PLAN-1073: this used to be a synchronous `for` loop over the
            // adapter — the transpiled stream is `impl futures::Stream`, so
            // that body did not compile.
            lines.push(format!("{}use futures::StreamExt;", self.indent));
            lines.push(format!(
                "{}let mut items = std::pin::pin!(api::{}({}));",
                self.indent,
                endpoint.fn_name,
                call_args.join(", ")
            ));
            lines.push(format!(
                "{}while let Some(item) = items.next().await {{",
                self.indent
            ));
            lines.push(format!(
                "{}{}let _ = on_event.send(serde_json::json!(item));",
                self.indent, self.indent
            ));
            lines.push(format!("{}}}", self.indent));
        } else {
            if checked {
                lines.extend(guards);
                lines.push(format!(
                    "{}Ok(api::{}({}))",
                    self.indent,
                    endpoint.fn_name,
                    call_args.join(", ")
                ));
                lines.push("}".to_string());
                return lines.join("\n");
            }
            // The adapter returns exactly the command's declared type (unit
            // included), so the call is the whole body.
            lines.push(format!(
                "{}api::{}({})",
                self.indent,
                endpoint.fn_name,
                call_args.join(", ")
            ));
        }

        lines.push("}".to_string());
        lines.join("\n")
    }

    /// Generate command registration code
    fn generate_registration(&self, endpoints: &[ApiEndpoint]) -> String {
        let mut lines = vec![
            "use tauri::Manager;".to_string(),
            "".to_string(),
            "/// Register all API commands with the Tauri app".to_string(),
            "pub fn register_commands(builder: tauri::Builder<tauri::Wry>) -> tauri::Builder<tauri::Wry> {".to_string(),
        ];
        let handlers = endpoints
            .iter()
            .map(|endpoint| format!("{},", endpoint.fn_name))
            .collect::<Vec<_>>()
            .join(" ");
        lines.push(format!(
            "{}builder.invoke_handler(tauri::generate_handler![{}])",
            self.indent, handlers
        ));
        lines.push("}".to_string());

        lines.join("\n")
    }

    /// Plan 328 IPC: Generate the complete commands.rs file (types + commands + registration).
    pub fn generate_full(&self, module: &ApiModule) -> String {
        let mut output = Vec::new();

        // Use declarations
        output.push("// Plan 328 IPC: Auto-generated Tauri commands (a2r)".to_string());
        output.push("use serde::{Serialize, Deserialize};".to_string());
        output.push("use serde_json; // Plan 329: for SSE channel emit".to_string());
        output.push("".to_string());

        // Type definitions
        let types = self.generate_types(module, None);
        if !types.is_empty() {
            output.push(types);
            output.push("".to_string());
        }

        // Commands (call real api::fn business logic)
        output.push("// Tauri Commands (IPC)".to_string());
        output.push("".to_string());
        for endpoint in &module.endpoints {
            output.push(self.generate_command(endpoint));
            output.push("".to_string());
        }

        // Registration
        output.push("// Command Registration".to_string());
        output.push(self.generate_registration(&module.endpoints));

        output.join("\n")
    }

    /// Plan 328 IPC: Generate the Tauri main.rs entry point.
    /// Unlike Axum's server (TcpListener + serve), Tauri uses Builder +
    /// invoke_handler to register IPC commands.
    pub fn generate_server_main(&self, endpoints: &[ApiEndpoint]) -> String {
        let mut lines = Vec::new();
        lines.push("#[tokio::main]".to_string());
        lines.push("async fn main() {".to_string());
        lines.push("    tauri::Builder::default()".to_string());
        lines.push("        .invoke_handler(tauri::generate_handler![".to_string());
        for endpoint in endpoints {
            lines.push(format!("            {},", endpoint.fn_name));
        }
        lines.push("        ])".to_string());
        lines.push("        .run(tauri::generate_context!())".to_string());
        lines.push("        .expect(\"error while running tauri application\");".to_string());
        lines.push("}".to_string());
        lines.join("\n")
    }

    /// Generate type definitions.
    ///
    /// PLAN-1073: `types_crate = Some(ident)` emits a re-export of the
    /// contract types from the generated backend crate instead of inline
    /// structs — one definition of each record serves the command signatures
    /// (`-> Todo`) and the backend bodies (`api::Todo`), so the two cannot
    /// drift into same-name/different-type halves. `None` keeps the inline
    /// emission (default; byte-identical to the pre-1073 output).
    fn generate_types(&self, module: &ApiModule, types_crate: Option<&str>) -> String {
        if module.types.is_empty() {
            return String::new();
        }

        if let Some(ident) = types_crate {
            let names = module
                .types
                .iter()
                .map(|t| t.name.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            return format!("pub use {ident}::types::{names};\n");
        }

        let mut lines = vec![
            "use serde::{Deserialize, Serialize};".to_string(),
            "".to_string(),
        ];

        for api_type in &module.types {
            // Add documentation
            if let Some(ref doc) = api_type.doc {
                lines.push(format!("/// {}", doc));
            }

            lines.push("#[derive(Debug, Clone, Default, Serialize, Deserialize)]".to_string());
            lines.push(format!("pub struct {} {{", api_type.name));

            for field in &api_type.fields {
                let rust_type = self.to_rust_type(&field.ty);
                let serde_skip = if field.optional {
                    format!(
                        "#[serde(skip_serializing_if = \"Option::is_none\")]\n{}",
                        self.indent
                    )
                } else {
                    "".to_string()
                };
                lines.push(format!(
                    "{}{}pub {}: {},",
                    self.indent, serde_skip, field.name, rust_type
                ));
            }

            lines.push("}".to_string());
            lines.push("".to_string());
        }

        lines.join("\n")
    }
}

/// PLAN-1073: the IPC-facing Rust type for an Auto type — exactly what the
/// generated command signature uses (`int` → `i32`, `str` → `String`, …).
/// The backend adapter is generated against this same mapping so a command's
/// parameter types and the adapter's always agree.
pub fn tauri_ipc_type(auto_type: &str) -> String {
    TauriGenerator::new().to_rust_type(auto_type)
}

impl TargetGenerator for TauriGenerator {
    fn generate(&self, module: &ApiModule) -> String {
        self.generate_with_types(module, None)
    }

    fn extension(&self) -> &str {
        ".rs"
    }

    fn subdirectory(&self) -> &str {
        "tauri"
    }
}

impl TauriGenerator {
    /// PLAN-1073: the `TargetGenerator::generate` emission with the contract
    /// types sourced from `types_crate` (see [`Self::generate_types`]).
    pub fn generate_with_types(&self, module: &ApiModule, types_crate: Option<&str>) -> String {
        let mut output = Vec::new();
        // The wired form calls `api::<fn>`: bind the backend crate the shell
        // named. An expression path resolves in this module, not in the
        // parent, so the shell-root alias alone does not reach `commands`.
        if types_crate.is_some() {
            output.push("use crate::api;".to_string());
        }

        // Generate type definitions
        let types = self.generate_types(module, types_crate);
        if !types.is_empty() {
            output.push(types);
        }

        // Generate commands
        output.push("// Tauri Commands".to_string());
        output.push("".to_string());

        for endpoint in &module.endpoints {
            output.push(self.generate_command(endpoint));
            output.push("".to_string());
        }

        // Generate registration
        output.push("// Command Registration".to_string());
        output.push(self.generate_registration(&module.endpoints));

        output.join("\n")
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn registration_preserves_empty_and_multiple_handler_order() {
        let generator = super::TauriGenerator::new();
        assert!(generator
            .generate_registration(&[])
            .contains("generate_handler![]"));
        let endpoint = |name: &str| crate::ApiEndpoint {
            fn_name: name.into(),
            params: vec![],
            return_type: "void".into(),
            attrs: crate::ApiAttrs::new(),
            body_source: None,
            doc: None,
            response: Default::default(),
        };
        let source = generator.generate_registration(&[endpoint("first"), endpoint("second")]);
        assert!(
            source.contains("generate_handler![first, second,]"),
            "{source}"
        );
    }
    /// PLAN-729 R1 [G-02]：文件端点 → Tauri IPC 明确 Unsupported 诊断
    /// （Err + 改走 HTTP URL 指引；不 opaque 当成功数据）。
    #[test]
    fn test_plan729_file_endpoint_unsupported_diagnostic() {
        use crate::{ApiAttrs, ApiEndpoint};
        let mut attrs = ApiAttrs::new();
        attrs.method = Some("GET".to_string());
        attrs.path = Some("/api/files/:name".to_string());
        let endpoint = ApiEndpoint {
            fn_name: "download".to_string(),
            params: Vec::new(),
            return_type: "FileResponse".to_string(),
            attrs,
            body_source: None,
            doc: None,
            response: crate::contract::ResponseKind::File,
        };
        let gen = super::TauriGenerator::default();
        let cmd = gen.generate_command(&endpoint);
        assert!(cmd.contains("#[tauri::command]"), "{cmd}");
        assert!(cmd.contains("Result<String, String>"), "{cmd}");
        assert!(
            cmd.contains("requires HTTP transport"),
            "改走 HTTP URL 指引: {cmd}"
        );
        assert!(
            cmd.contains("call the HTTP URL directly"),
            "指引文案: {cmd}"
        );
        assert!(
            !cmd.contains("a2r_std::http::FileResponse"),
            "不得回 opaque 数据: {cmd}"
        );
    }

    use super::*;
    use crate::{ApiAttrs, ApiParam};

    #[test]
    fn test_to_rust_type() {
        let gen = TauriGenerator::new();

        assert_eq!(gen.to_rust_type("int"), "i32");
        assert_eq!(gen.to_rust_type("str"), "String");
        assert_eq!(gen.to_rust_type("bool"), "bool");
        assert_eq!(gen.to_rust_type("void"), "()");
        assert_eq!(gen.to_rust_type("User"), "User");
        assert_eq!(gen.to_rust_type("User?"), "Option<User>");
        assert_eq!(gen.to_rust_type("[]int"), "Vec<i32>");
    }

    #[test]
    fn test_generate_command() {
        let gen = TauriGenerator::new();

        let endpoint = ApiEndpoint {
            fn_name: "get_user".to_string(),
            attrs: ApiAttrs::new(),
            params: vec![ApiParam::new("id".to_string(), "int".to_string())],
            return_type: "User".to_string(),
            doc: Some("Get user by ID".to_string()),
            body_source: None,
            response: Default::default(),
        };

        let result = gen.generate_command(&endpoint);
        assert!(result.contains("#[tauri::command]"));
        assert!(result.contains("pub fn get_user(id: i32) -> User"));
    }

    /// PLAN-1073: contract types have one definition — the backend crate's.
    /// `generate_with_types(Some)` re-exports them and emits no inline
    /// struct; `None` is byte-identical to the default `generate` (fixture
    /// lock unchanged).
    #[test]
    fn plan1073_types_reexport_from_backend_crate_or_inline_default() {
        let module = crate::ApiModule {
            name: "api".into(),
            endpoints: vec![],
            types: vec![crate::ApiType {
                name: "Todo".into(),
                fields: vec![],
                doc: None,
                alias_of: None,
            }],
        };
        let gen = TauriGenerator::new();
        use crate::TargetGenerator as _;

        let wired = gen.generate_with_types(&module, Some("todo_back"));
        assert!(wired.starts_with("use crate::api;\n"), "{wired}");
        assert!(
            wired.contains("pub use todo_back::types::Todo;\n"),
            "{wired}"
        );
        assert!(!wired.contains("pub struct Todo {"), "{wired}");

        assert_eq!(
            gen.generate(&module),
            gen.generate_with_types(&module, None)
        );
        assert!(gen.generate(&module).contains("pub struct Todo {"));
    }

    /// PLAN-1073: the backend adapter is generated against the same mapping
    /// the command signatures use.
    #[test]
    fn plan1073_ipc_type_matches_command_signature_mapping() {
        assert_eq!(super::tauri_ipc_type("int"), "i32");
        assert_eq!(super::tauri_ipc_type("[]Todo"), "Vec<Todo>");
        assert_eq!(super::tauri_ipc_type("?Todo"), "Option<Todo>");
        assert_eq!(super::tauri_ipc_type("Todo?"), "Option<Todo>");
    }

    /// PLAN-1348：定长数组参数跨 IPC 传输为 `Vec<T>`，命令在调用适配层之前
    /// 逐维校验声明长度；因此命令可失败，返回类型包成 `Result<T, String>`。
    /// 无定长维度的命令输出不变。
    #[test]
    fn plan1348_fixed_length_params_are_guarded_before_the_adapter_call() {
        let endpoint = |name: &str, params: Vec<ApiParam>, ret: &str| crate::ApiEndpoint {
            fn_name: name.into(),
            params,
            return_type: ret.into(),
            attrs: ApiAttrs::new(),
            body_source: None,
            doc: None,
            response: Default::default(),
        };
        let gen = TauriGenerator::new();
        let plain = gen.generate_command(&endpoint(
            "sum",
            vec![ApiParam::new("xs".into(), "[]int".into())],
            "int",
        ));
        assert!(plain.contains("pub fn sum(xs: Vec<i32>) -> i32 {"), "{plain}");
        assert!(!plain.contains("Result<"), "{plain}");

        let grid = gen.generate_command(&endpoint(
            "sum",
            vec![
                ApiParam::new("g".into(), "[2][3]int".into()),
                ApiParam::new("tag".into(), "str".into()),
            ],
            "int",
        ));
        assert!(grid.contains("pub fn sum(g: Vec<Vec<i32>>, tag: String) -> Result<i32, String> {"), "{grid}");
        let expect = [
            "if g.len() != 2 {",
            "return Err(format!(\"fixed-length array `g` dimension 0 needs exactly 2 element(s); got {}\", g.len()));",
            "for __fixed_row_0 in &g {",
            "if __fixed_row_0.len() != 3 {",
            "return Err(format!(\"fixed-length array `g` dimension 1 needs exactly 3 element(s); got {}\", __fixed_row_0.len()));",
            "Ok(api::sum(g, tag))",
        ];
        for line in expect {
            assert!(grid.contains(line), "missing {line:?} in:
{grid}");
        }
        assert!(grid.find("if g.len() != 2").unwrap() < grid.find("Ok(api::sum").unwrap());

        // A dynamic dimension ends the fixed prefix; nothing after it is fixed.
        let mixed = gen.generate_command(&endpoint(
            "take",
            vec![ApiParam::new("rows".into(), "[][3]int".into())],
            "void",
        ));
        assert!(mixed.starts_with("#[tauri::command]
pub fn take(rows: Vec<Vec<i32>>) {"), "{mixed}");
    }
}
