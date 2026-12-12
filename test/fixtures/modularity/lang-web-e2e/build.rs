//! Compile the actual A2R service loop and reply glue as part of the external
//! consumer. Do not maintain a second shutdown or file transfer implementation.
use std::{env, fs, path::PathBuf};

fn main() {
    build_http_contract();
    let generator = "../../../../../auto-web/crates/auto-web/src/api_gen.rs";
    println!("cargo:rerun-if-changed={generator}");
    let source = fs::read_to_string(generator).unwrap();
    let template = |name: &str| {
        let start = format!("const {name}: &str = r#\"");
        assert_eq!(
            source.matches(&start).count(),
            1,
            "missing or ambiguous {name}"
        );
        source
            .split_once(&start)
            .unwrap()
            .1
            .split_once("\"#;")
            .unwrap()
            .0
    };
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("file_response.rs"),
        format!(
            "{}\nasync fn reject_file_method() -> axum::response::Response {{{}}}",
            template("FILE_RESPONSE_GLUE"),
            template("FILE_METHOD_REJECTION")
        ),
    )
    .unwrap();
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("upload.rs"),
        format!(
            "{}\n{}",
            template("UPLOAD_GLUE"),
            template("FILE_RESPONSE_GLUE")
        ),
    )
    .unwrap();
    let run = format!(
        r#"
{}
{}
async fn serve(listener: tokio::net::TcpListener, app: axum::Router, c: std::sync::Arc<auto_web::http_service_config::HttpServiceConfig>) {{
    let bound = listener.local_addr().unwrap().to_string();
    {}
}}
"#,
        template("SERVICE_MAIN_MACHINERY"),
        template("FILE_RESPONSE_GLUE"),
        template("SERVICE_RUN_LOOP")
    );
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("service.rs"),
        run,
    )
    .unwrap();
}

// Build the same typed handlers and route table as the generated server.
// Only the listener is supplied by the test, so cases can use ephemeral ports.
fn build_http_contract() {
    use auto_web::rust_workspace::{
        generated_build::{member_dir_name, MemberRole},
        try_ensure_workspace_for, WorkspaceRequirements,
    };
    println!("cargo:rerun-if-changed=tests/api734.at");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let project = out.join("api734");
    let back = project.join("src/back");
    fs::create_dir_all(&back).unwrap();
    fs::write(project.join("pac.at"), "name: \"api734\"\n").unwrap();
    fs::copy("tests/api734.at", back.join("api.at")).unwrap();
    auto_web::generate_api(&project, "rust").unwrap();
    let ws = try_ensure_workspace_for(&project, WorkspaceRequirements::Service).unwrap();
    let member = ws.join(member_dir_name(&project, MemberRole::Back));
    let src = member.join("src");
    let main = fs::read_to_string(src.join("main.rs")).unwrap();
    let mut rs = String::new();
    for line in main.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix("mod ").and_then(|v| v.strip_suffix(';')) {
            let path = src.join(format!("{name}.rs"));
            rs.push_str(&format!("#[path={path:?}] mod {name};\n"));
        }
    }
    let routes = main
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with(".route(") && line.contains("(api::"))
        .collect::<Vec<_>>();
    assert_eq!(routes.len(), 10, "{main}");
    rs.push_str(&format!(
        "fn router()->axum::Router {{axum::Router::new(){} }}",
        routes.join("\n")
    ));
    fs::write(out.join("api734.rs"), rs).unwrap();
}
