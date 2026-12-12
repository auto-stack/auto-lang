//! Compile the actual A2R service loop and reply glue as part of the external
//! consumer. Do not maintain a second shutdown or file transfer implementation.
use std::{env, fs, path::PathBuf};

fn main() {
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
