//! PLAN-729. Generate with the supported AutoWeb API front door. The old
//! transpiler's standalone main() golden was retired with its compiler.
use auto_web::rust_workspace::{
    generated_build::{member_dir_name, MemberRole},
    try_ensure_workspace_for, WorkspaceRequirements,
};

struct Generated {
    implementation: String,
    http: String,
    main: String,
}
fn generate(source: &str) -> Generated {
    let temp = tempfile::tempdir().unwrap();
    let project = temp.path();
    let back = project.join("src/back");
    std::fs::create_dir_all(&back).unwrap();
    std::fs::write(project.join("pac.at"), "name: \"file-contract\"\n").unwrap();
    std::fs::write(back.join("api.at"), source).unwrap();
    auto_web::generate_api(project, "rust").unwrap();
    let workspace = try_ensure_workspace_for(project, WorkspaceRequirements::Service).unwrap();
    let src = workspace
        .join(member_dir_name(project, MemberRole::Back))
        .join("src");
    let read = |name: &str| std::fs::read_to_string(src.join(name)).unwrap();
    Generated {
        implementation: if src.join("__auto_api_scope.rs").exists() {
            read("__auto_api_scope.rs")
        } else {
            read("api_impl.rs")
        },
        http: read("api.rs"),
        main: read("main.rs"),
    }
}

const FILE_API: &str = r#"
fn helper(name str) FileResponse {
    return http.file_response("files", name, "{}")
}

#[api(method = "GET", path = "/api/files/:name")]
pub fn download(name str) FileResponse {
    return http.file_response("root", name, "{\"etag\":\"\\\"e\\\"\"}")
}

#[api(method = "GET", path = "/api/async/:name")]
pub fn download_async(name str) ~FileResponse {
    return http.file_response("files", name, "{}")
}

#[api(method = "GET", path = "/api/plain")]
pub fn plain() int {
    return 729729
}
"#;

#[test]
fn plan729_probe_file_response_emission() {
    let generated = generate(FILE_API);
    let rs = generated.implementation;
    assert!(rs.contains("a2r_std::http::file_response("), "{rs}");
    assert!(rs.contains(r#"{\"etag\":\"\\\"e\\\"\"}"#), "{rs}");
}

#[test]
fn plan729_probe_async_file_handler_emission() {
    let generated = generate(FILE_API);
    let rs = generated.implementation;
    assert!(
        rs.contains("async fn download_async") && rs.contains("a2r_std::http::file_response("),
        "{rs}"
    );
    assert!(
        generated
            .http
            .contains("__file_reply(crate::__auto_api_scope::download_async(&name).await"),
        "{}",
        generated.http
    );
    assert!(generated.main.contains(".head(api::download_async)"));
}

#[test]
fn plan729_probe_file_response_type_mapping() {
    let rs = generate(FILE_API).implementation;
    assert!(
        rs.contains("-> auto_host_runtime::a2r_std::http::FileResponse")
            && !rs.contains("impl FileResponse"),
        "{rs}"
    );
}

#[test]
fn plan729_native_construct_registers_descriptor() {
    let descriptor =
        a2r_std::http::file_response("C:/definitely/not/a/real/root", "missing.bin", "{}");
    assert!(descriptor.init_error().is_none());
    assert_eq!(descriptor.relative(), "missing.bin");
    assert_ne!(
        descriptor.id(),
        a2r_std::http::file_response("root", "other", "{}").id()
    );
}

#[test]
fn plan729_bad_options_descriptor_has_init_error() {
    let descriptor = a2r_std::http::file_response("root", "a", r#"{"bogus":1}"#);
    assert!(descriptor.init_error().is_some());
}

#[test]
fn plan729_plain_int_not_file_return() {
    let rs = generate(FILE_API).http;
    assert!(rs.contains("crate::__auto_api_scope::plain()"), "{rs}");
    assert!(!rs.contains("__file_reply(crate::__auto_api_scope::plain()"));
}

#[test]
fn plan729_golden_file_response_matrix() {
    let rs=generate(r#"
#[api(method = "GET", path = "/api/golden")]
pub fn golden() FileResponse {
    let root = env.get("PLAN729_ROOT")
    let fr = http.file_response(root, "docs/report.pdf", "{}")
    let dl = http.file_response(root, "a.bin", "{\"download_name\":\"a.bin\",\"disposition\":\"inline\"}")
    let r = file_endpoint("name.txt")
    return http.file_response(root, "v.bin", "{\"etag\":\"\\\"v1\\\"\"}")
}

fn file_endpoint(name str) FileResponse {
    return http.file_response("files", name, "{}")
}
"#).implementation;
    assert_eq!(
        rs.matches("auto_host_runtime::a2r_std::http::file_response(")
            .count(),
        4,
        "{rs}"
    );
    for literal in [
        "PLAN729_ROOT",
        "docs/report.pdf",
        r#"{\"download_name\":\"a.bin\",\"disposition\":\"inline\"}"#,
        r#"{\"etag\":\"\\\"v1\\\"\"}"#,
        "name.txt",
        "v.bin",
        "a.bin",
        "files",
    ] {
        assert!(rs.contains(literal), "{literal} missing: {rs}");
    }
    assert!(
        rs.contains("fn file_endpoint(name: &str)")
            && rs.contains("-> auto_host_runtime::a2r_std::http::FileResponse"),
        "{rs}"
    );
}

#[test]
fn plan729_match_route_explicit_head_precedence() {
    let get = r#"
#[api(method = "GET", path = "/api/f/:name")]
pub fn get_file(name str) FileResponse {
    return http.file_response("files",name,"{}")
}
"#;
    let head = get.replace("GET", "HEAD").replace("get_file", "head_file");
    for source in [format!("{get}{head}"), format!("{head}{get}")] {
        let main = generate(&source).main;
        assert!(
            main.contains("get(api::get_file)") && main.contains("head(api::head_file)"),
            "{main}"
        );
        assert!(
            !main.contains("head(api::get_file)") && !main.contains("post(api::get_file)"),
            "{main}"
        );
    }
    let main = generate(get).main;
    assert!(
        main.contains("get(api::get_file).head(api::get_file)")
            && !main.contains("post(api::get_file)"),
        "{main}"
    );
}

#[test]
fn plan729_method_and_int_guard() {
    let generated = generate(
        r#"
#[api(method = "POST", path = "/api/upload")]
pub fn upload_file(name str) FileResponse {
    return http.file_response("files", name, "{}")
}
#[api(method = "GET", path = "/api/wrong")]
pub fn wrong_file() FileResponse {
    return 4242
}
#[api(method = "GET", path = "/api/plain")]
pub fn plain_int() int {
    return 729729
}
"#,
    );
    let rs = generated.http;
    assert!(
        rs.contains("METHOD_NOT_ALLOWED") && rs.contains("\"GET, HEAD\""),
        "{rs}"
    );
    assert!(
        rs.contains("JsonResponse(crate::api_impl::plain_int())")
            && !rs.contains("__file_reply(crate::__auto_api_scope::plain_int()"),
        "{rs}"
    );
    assert!(
        rs.contains("let descriptor = crate::api_impl::wrong_file();")
            && rs.contains("__file_reply(descriptor, &method, &headers)"),
        "{rs}"
    );
    assert!(
        generated.implementation.contains("fn wrong_file()")
            && generated.implementation.contains("FileResponse")
            && generated.implementation.contains("4242"),
        "{}",
        generated.implementation
    );

    // On A2R this mismatch is a compile error before any server can
    // start. Compile the actual emitted function with the real resource
    // type and require a positive build with the same compiler inputs.
    let start = generated.implementation.find("fn wrong_file()").unwrap();
    let function = generated.implementation[start..]
        .split_once("\n}")
        .unwrap()
        .0;
    let src = format!("{function}\n}}\n");
    let dir = tempfile::tempdir().unwrap();
    let dep = std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .to_owned();
    let mut candidates: Vec<_> = std::fs::read_dir(&dep)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("libauto_host_runtime-")
                && p.extension().is_some_and(|v| v == "rlib")
        })
        .collect();
    candidates.sort_by_key(|f| std::fs::metadata(f).unwrap().modified().unwrap());
    let lib = candidates.last().expect("host runtime rlib");
    let compile = |code: &str| {
        std::fs::write(dir.path().join("file_guard.rs"), code).unwrap();
        std::process::Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()))
            .current_dir(dir.path())
            .args([
                "--edition=2021",
                "--crate-type=lib",
                "--emit=metadata",
                "file_guard.rs",
                "--extern",
            ])
            .arg(format!("auto_host_runtime={}", lib.display()))
            .arg("-L")
            .arg(format!("dependency={}", dep.display()))
            .output()
            .unwrap()
    };
    let good = compile(&src.replace(
        "4242",
        r#"auto_host_runtime::a2r_std::http::file_response(".","a","{}")"#,
    ));
    assert!(
        good.status.success(),
        "{src}\n{}",
        String::from_utf8_lossy(&good.stderr)
    );
    let bad = compile(&src);
    let err = String::from_utf8_lossy(&bad.stderr);
    assert!(
        !bad.status.success()
            && err.contains("E0308")
            && err.contains("FileResponse")
            && err.contains("4242"),
        "{err}"
    );
}
