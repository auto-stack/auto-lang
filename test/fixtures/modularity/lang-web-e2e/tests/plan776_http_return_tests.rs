//! PLAN-776: preserve response identity, alias and shadowing from actual Auto sources.

#[test]
fn plan776_t06_extract_source_identity_shadowing() {
    let code = r#"
type Response {
    code int
}

type FileResponse {
    name str
}

enum Iter {
    A,
    B,
}

#[api(method = "GET", path = "/api/user-response")]
fn user_response() Response {
    return Response { code: 1 }
}

#[api(method = "GET", path = "/api/user-file")]
fn user_file() FileResponse {
    return FileResponse { name: "x" }
}

#[api(method = "GET", path = "/api/user-iter")]
fn user_iter() Iter {
    return Iter::A
}

#[api(method = "GET", path = "/api/real-upload")]
fn real_upload() UploadReceipt {
    return upload_error(400, "no")
}
"#;
    let module = auto_api_contract::ApiExtractor::new()
        .extract_from_source("test", code)
        .unwrap();
    let kind_of = |name: &str| {
        module
            .endpoints
            .iter()
            .find(|e| e.fn_name == name)
            .map(|e| e.response)
            .unwrap_or_else(|| panic!("endpoint {name} 缺失"))
    };
    use auto_api_contract::contract::ResponseKind;
    // 用户同名声明（struct×2 + enum）→ Json（不冒领专属身份）。
    assert_eq!(kind_of("user_response"), ResponseKind::Json);
    assert_eq!(kind_of("user_file"), ResponseKind::Json);
    assert_eq!(kind_of("user_iter"), ResponseKind::Json);
    // 未遮蔽的裸名 → stdlib 内建身份保持。
    assert_eq!(kind_of("real_upload"), ResponseKind::Upload);
}

#[test]
fn plan776_r1_alias_and_empty_decl_shadow_identity() {
    let alias_code = r#"
type Response = int;

#[api(method = "GET", path = "/api/r")]
fn r() Response {
    return 1
}
"#;
    let module = auto_api_contract::ApiExtractor::new()
        .extract_from_source("t", alias_code)
        .unwrap();
    assert!(
        module.types.iter().any(|t| t.name == "Response"),
        "type alias 进名集"
    );
    assert_eq!(
        module.endpoints[0].response,
        auto_api_contract::contract::ResponseKind::Json,
        "用户 alias 遮蔽 → Json"
    );

    let empty_code = r#"
type Response {}

#[api(method = "GET", path = "/api/r")]
fn r2() Response {
    return 1
}
"#;
    let module2 = auto_api_contract::ApiExtractor::new()
        .extract_from_source("t2", empty_code)
        .unwrap();
    assert!(
        module2.types.iter().any(|t| t.name == "Response"),
        "空成员声明进名集"
    );
    assert_eq!(
        module2.endpoints[0].response,
        auto_api_contract::contract::ResponseKind::Json,
        "空声明遮蔽 → Json"
    );
}

#[test]
fn plan776_r2_alias_target_and_qualified_name_identity() {
    use auto_api_contract::contract::ResponseKind;
    let alias_code = r#"
type Download = FileResponse;

#[api(method = "GET", path = "/api/dl")]
fn dl() Download {
    return http.file_response("root", "a.bin", "{}")
}
"#;
    let module = auto_api_contract::ApiExtractor::new()
        .extract_from_source("t", alias_code)
        .unwrap();
    assert_eq!(
        module.endpoints[0].response,
        ResponseKind::File,
        "alias→stdlib target 按真实来源分类"
    );

    let alias_user = r#"
type Resp = MyResp;
type MyResp = { x int }

#[api(method = "GET", path = "/api/r")]
fn r() Resp {
    return MyResp { x: 1 }
}
"#;
    let m2 = auto_api_contract::ApiExtractor::new()
        .extract_from_source("t2", alias_user)
        .unwrap();
    assert_eq!(m2.endpoints[0].response, ResponseKind::Json, "alias→用户名");

    assert_eq!(
        ResponseKind::from_return_identity("http.FileResponse", &[]),
        ResponseKind::File,
        "stdlib 限定名"
    );
    assert_eq!(
        ResponseKind::from_return_identity("Future<http.UploadReceipt>", &[]),
        ResponseKind::Upload
    );
}

#[test]
fn plan776_r5_qualified_name_and_alias_chain_identity() {
    let code = r#"
type FileResponse {
    name str
}

type Download = http.FileResponse;

#[api(method = "GET", path = "/api/t1")]
fn t1() http.FileResponse {
    return http.file_response(".", "x", "{}")
}

#[api(method = "GET", path = "/api/t1b")]
fn t1b() FileResponse {
    return FileResponse { name: "x" }
}

#[api(method = "GET", path = "/api/t2")]
fn t2() Download {
    return http.file_response(".", "x", "{}")
}
"#;
    let module = auto_api_contract::ApiExtractor::new()
        .extract_from_source("test", code)
        .unwrap();
    let kind_of = |name: &str| {
        module
            .endpoints
            .iter()
            .find(|e| e.fn_name == name)
            .map(|e| e.response)
            .unwrap_or_else(|| panic!("endpoint {name} 缺失"))
    };
    use auto_api_contract::contract::ResponseKind;
    // V5-T1：限定名是 stdlib 绑定——用户 `type FileResponse {}` 不遮蔽。
    assert_eq!(kind_of("t1"), ResponseKind::File);
    // 正控制：同名裸声明仍是用户来源 → Json。
    assert_eq!(kind_of("t1b"), ResponseKind::Json);
    // V5-T2：alias 目标为限定名——规范化后按 stdlib 解析。
    assert_eq!(kind_of("t2"), ResponseKind::File);
}

#[test]
fn plan776_r5_alias_chain_and_cycle_rejected() {
    let code = r#"
type First = FileResponse;
type Second = First;

type MyThing {
    v int
}
type AliasToUser = MyThing;

type CycA = CycB;
type CycB = CycA;

#[api(method = "GET", path = "/api/t3")]
fn t3() Second {
    return http.file_response(".", "x", "{}")
}

#[api(method = "GET", path = "/api/t4")]
fn t4() AliasToUser {
    return MyThing { v: 1 }
}

#[api(method = "GET", path = "/api/t5")]
fn t5() CycA {
    return 1
}
"#;
    let module = auto_api_contract::ApiExtractor::new()
        .extract_from_source("test", code)
        .unwrap();
    let kind_of = |name: &str| {
        module
            .endpoints
            .iter()
            .find(|e| e.fn_name == name)
            .map(|e| e.response)
            .unwrap_or_else(|| panic!("endpoint {name} 缺失"))
    };
    use auto_api_contract::contract::ResponseKind;
    // V5-T3：alias 链（Second→First→FileResponse）按链尾 stdlib 解析。
    assert_eq!(kind_of("t3"), ResponseKind::File);
    // 链尾用户声明 → Json。
    assert_eq!(kind_of("t4"), ResponseKind::Json);
    // 循环 alias（A→B→A）——深度护栏保守 Json。
    assert_eq!(kind_of("t5"), ResponseKind::Json);
}

#[test]
fn plan776_r6_future_wrapped_and_deep_alias_chains() {
    let mut chain = String::new();
    chain.push_str(
        "type A0 = FileResponse;
",
    );
    for i in 1..=8 {
        chain.push_str(&format!(
            "type A{i} = A{};
",
            i - 1
        ));
    }
    let code = format!(
        r#"
{chain}
type Download = Future<FileResponse>;

#[api(method = "GET", path = "/t4")]
fn t4() Download {{
    return http.file_response(".", "x", "{{}}")
}}

#[api(method = "GET", path = "/t5")]
fn t5() A8 {{
    return http.file_response(".", "x", "{{}}")
}}

#[api(method = "GET", path = "/t4d")]
fn t4d() Future<FileResponse> {{
    return http.file_response(".", "x", "{{}}")
}}

#[api(method = "GET", path = "/t5x")]
fn t5x() A3 {{
    return http.file_response(".", "x", "{{}}")
}}
"#
    );
    let module = auto_api_contract::ApiExtractor::new()
        .extract_from_source("test", &code)
        .unwrap();
    let kind_of = |name: &str| {
        module
            .endpoints
            .iter()
            .find(|e| e.fn_name == name)
            .map(|e| e.response)
            .unwrap_or_else(|| panic!("endpoint {name} 缺失"))
    };
    use auto_api_contract::contract::ResponseKind;
    // V6-T4：alias 目标带 Future 包装 → 与直接 Future<FileResponse> 同 File。
    assert_eq!(kind_of("t4"), ResponseKind::File);
    assert_eq!(kind_of("t4d"), ResponseKind::File);
    // V6-T5：九层合法链（A8→…→A0→FileResponse）→ File（visited 集只拒真环）。
    assert_eq!(kind_of("t5"), ResponseKind::File);
    assert_eq!(kind_of("t5x"), ResponseKind::File);
}

#[test]
fn plan776_r6_alias_cycle_visited_reject() {
    let code = r#"
type CycA = CycB;
type CycB = CycA;

#[api(method = "GET", path = "/c")]
fn c() CycA {
    return 1
}
"#;
    let module = auto_api_contract::ApiExtractor::new()
        .extract_from_source("test", code)
        .unwrap();
    let kind = module
        .endpoints
        .iter()
        .find(|e| e.fn_name == "c")
        .map(|e| e.response)
        .unwrap();
    assert_eq!(kind, auto_api_contract::contract::ResponseKind::Json);
}

#[test]
fn plan776_t02_file_response_shim_pushes_resource() {
    use std::sync::Arc;
    let root = tempfile::tempdir().unwrap();
    let file = Arc::new(a2r_std::http::file_response(
        root.path().to_str().unwrap(),
        "a.bin",
        "{}",
    ));
    let observed = Arc::downgrade(&file);
    assert!(file.init_error().is_none());
    let id = file.id();
    let other = a2r_std::http::file_response(root.path().to_str().unwrap(), "b.bin", "{}");
    assert_ne!(other.id(), id);
    let mut carriers = vec![Some(file.clone())];
    drop(file);
    let returned = carriers.pop().unwrap().unwrap();
    assert_eq!(returned.id(), id);
    assert_eq!(returned.root(), root.path());
    assert_eq!(returned.relative(), "a.bin");
    assert_eq!(serde_json::to_string(&id).unwrap(), id.to_string());
    assert_eq!(Arc::strong_count(&returned), 1);
    drop(returned);
    assert!(observed.upgrade().is_none());
}

#[tokio::test(flavor = "current_thread")]
async fn http_e2e_plan776_async_failed_is_500_not_null() {
    use auto_web::{
        av_text_service::AvTextServiceEngine,
        http_server::{serve_av_text, HttpRoute},
        http_transport::TransportConfig,
    };
    use tokio::time::{sleep, timeout, Duration};
    let code = r#"
fn main(query str, body str) int {
    var divisor = 1
    if query == "fail" { divisor = 0 }
    return 42 / divisor
}
"#;
    let routes = vec![HttpRoute {
        method: "GET".into(),
        path: "/fail".into(),
        fn_name: "main".into(),
    }];
    let av = AvTextServiceEngine::new(code, "d_main", routes).unwrap();
    let receipt = av.receipt();
    let addr = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .to_string();
    let (tx, rx) = tokio::sync::watch::channel(false);
    let service = serve_av_text(av, &addr, TransportConfig::from_env(), rx);
    let client = async {
        while tokio::net::TcpStream::connect(&addr).await.is_err() {
            sleep(Duration::from_millis(10)).await;
        }
        for _ in 0..11 {
            let res = a2r_std::http::get_async(&format!("http://{addr}/fail?fail")).await;
            assert_eq!(res.status_code(), 500, "{:?}", res.body_bytes());
            let body: serde_json::Value = serde_json::from_slice(&res.body_bytes()).unwrap();
            assert!(body["error"].is_string());
            assert!(!body.is_null());
        }
        let res = a2r_std::http::get_async(&format!("http://{addr}/fail?ok")).await;
        assert_eq!(res.status_code(), 200);
        assert_eq!(res.body_bytes(), b"42");
        tx.send(true).unwrap();
    };
    timeout(Duration::from_secs(15), async {
        let (result, ()) = tokio::join!(service, client);
        result.unwrap()
    })
    .await
    .unwrap();
    assert_eq!(receipt.av_dispatches(), 12);
    assert_eq!(receipt.legacy_dispatches(), 0);
}
