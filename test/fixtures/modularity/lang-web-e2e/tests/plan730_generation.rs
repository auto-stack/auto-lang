//! PLAN-730: typed upload contracts, direct ACE lowering and checked backend diagnostics.
use ace_a2x_rust::web_lib::{emit_web_module, WebLibOptions};
use auto_api_contract::{ApiContract, ApiExtractor, ParamSource};

fn emit(source: &str) -> Result<String, String> {
    emit_web_module(
        source,
        &WebLibOptions {
            module_name: "upload_contract".to_string(),
            ..Default::default()
        },
    )
    .map(|result| result.rust_code)
    .map_err(|error| format!("{error:?}"))
}

#[test]
fn plan730_route_classification_by_param_type() {
    let module = ApiExtractor::new()
        .extract_from_source(
            "contracts",
            r#"
#[api(method = "POST", path = "/upload")]
pub fn upload_doc(req UploadRequest, meta str) ~UploadReceipt {return http.upload_error(401,"none")}
#[api(method = "POST", path = "/json")]
pub fn plain_json(data str) str {return data}
#[api(method = "POST", path = "/req")]
pub fn req_named_str(req str) str {return req}
"#,
        )
        .unwrap();
    let routes = ApiContract::build(&module).endpoints;
    assert_eq!(routes.len(), 3);
    let upload = |name: &str| {
        routes.iter().any(|route| {
            route.fn_name == name && route.params.iter().any(|p| p.source == ParamSource::Upload)
        })
    };
    assert!(upload("upload_doc"));
    for name in ["plain_json", "req_named_str", "no_such_fn"] {
        assert!(!upload(name))
    }
}

#[test]
fn plan730_codegen_upload_contract_diagnostics() {
    for (method, params, message) in [
        ("GET", "req UploadRequest", "POST/PUT"),
        (
            "POST",
            "req UploadRequest, note str",
            "upload endpoints allow only path params",
        ),
        ("POST", "", "no UploadRequest param"),
    ] {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        std::fs::create_dir_all(root.join("src/back")).unwrap();
        std::fs::write(root.join("pac.at"), "name: \"upload-contract\"\n").unwrap();
        std::fs::write(
            root.join("src/back/api.at"),
            format!(
                r#"
#[api(method = "{method}", path = "/up")]
pub fn up({params}) UploadReceipt {{
    return http.upload_error(500, "x")
}}
"#
            ),
        )
        .unwrap();
        let error = auto_web::api_gen::prepare_merged_backend(root)
            .err()
            .expect("invalid upload declaration accepted");
        assert!(
            error.to_string().contains(message),
            "{method} {params}: {error}"
        );
    }
}

#[test]
fn plan730_upload_error_and_metadata_probe() {
    let receipt = a2r_std::http::upload_error(401, "missing token");
    assert_eq!(receipt.status, 401);
    assert!(receipt.json.contains("missing token"));
    assert_eq!(auto_web::http_upload_service::upload_session_count(), 0);
}

#[test]
fn plan730_golden_upload_lowering_matrix() {
    let code=emit(r#"
pub fn upload_async(req UploadRequest, root str, staging str) ~UploadReceipt {
    let session = http.upload_receive(req, root, staging, "{\"mode\":\"multipart\",\"text_fields\":[\"note\"]}")
    let meta = http.upload_metadata(session)
    if meta.contains("\"state\":\"failed\"") {
        return http.upload_reject(session, 0, "receive failed")
    }
    return http.upload_commit(session, "uploads/blob.bin")
}
pub fn early_reject(req UploadRequest) ~UploadReceipt {
    return http.upload_error(401, "missing token")
}
"#).unwrap();
    for needle in [
        "async fn upload_async",
        r#"upload_receive(req, root, staging, "{\"mode\":\"multipart\",\"text_fields\":[\"note\"]}").await"#,
        "upload_metadata(&session)",
        r#"upload_reject(session, 0, "receive failed").await"#,
        r#"upload_commit(session, "uploads/blob.bin").await"#,
        r#"upload_error(401, "missing token")"#,
    ] {
        assert!(code.contains(needle), "missing {needle}: {code}");
    }
    assert!(!code.contains("upload_metadata(&session).await"));
}

#[test]
fn plan730_probe_sync_ctx_upload_receive_diagnosed() {
    let error = emit(
        r#"
pub fn sync_caller(req UploadRequest) UploadReceipt {
    let session = http.upload_receive(req, "C:/r", "C:/s", "{\"mode\":\"raw\"}")
    return http.upload_error(500, "unreachable")
}
"#,
    )
    .unwrap_err();
    assert!(error.contains("requires an async context"), "{error}");
}

#[test]
fn plan730_probe_upload_type_mapping() {
    let code = emit(
        r#"
pub fn upload_typed(req UploadRequest) ~UploadReceipt {
    let session = http.upload_receive(req, "r", "s", "{\"mode\":\"raw\"}")
    return http.upload_commit(session, "x.bin")
}
"#,
    )
    .unwrap();
    for needle in [
        "-> a2r_std::http::UploadReceipt",
        "req: a2r_std::http::UploadRequest",
        r#"a2r_std::http::upload_receive(req, "r", "s""#,
        r#"a2r_std::http::upload_commit(session, "x.bin").await"#,
    ] {
        assert!(code.contains(needle), "missing {needle}: {code}");
    }
    assert!(!code.contains("impl Upload"));
}
