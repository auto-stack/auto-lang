use auto_generation_core::shared_generation::{
    transpile_back_module_to_rs_with_proofs, transpile_handler_body_source_with_proofs, try_full_parse,
};
use auto_stdlib_assembly::host::{verify_rust_reference, RustRuntime};
use auto_stdlib_assembly::model::VerificationLevel;

#[test]
fn json_as_bool_emission_proves_the_numeric_abi_and_preserves_predicates() {
    let source = r#"
use auto.json

pub fn numeric(text str) int {
    return json.as_bool(json.parse(text))
}

pub fn method(text str) int {
    let value = json.parse(text)
    return value.as_bool()
}

pub fn predicate(text str) bool {
    return json.as_bool(json.parse(text))
}
"#;
    let (rust, proofs) = transpile_back_module_to_rs_with_proofs("bool_probe", source, None)
        .expect("emit and verify the real Web Rust module");
    assert_eq!(rust.matches("a2r_std::json::as_bool").count(), 3, "{rust}");
    assert_eq!(rust.matches("{ 1_i64 } else { 0_i64 }").count(), 3, "{rust}");
    assert_eq!(rust.matches("!= 0").count(), 1, "{rust}");
    let proofs: Vec<_> = proofs
        .iter()
        .filter(|proof| proof.symbol == "JsonValue.as_bool")
        .collect();
    assert_eq!(proofs.len(), 2);
    for proof in proofs {
        assert_eq!(proof.verification, VerificationLevel::SignatureChecked);
        assert_eq!(proof.callee, "a2r_std::json::as_bool");
    }
}

#[test]
fn json_as_bool_keeps_strict_return_and_shape_checks() {
    for runtime in [RustRuntime::Embedded, RustRuntime::Standalone] {
        let check = |emitted| verify_rust_reference("json", "JsonValue.as_bool", emitted, runtime);
        let proof = check("if a2r_std::json::as_bool(&value) { 1_i64 } else { 0_i64 }")
            .expect("allow the proved return projection")
            .expect("a public reference has an assembly proof");
        assert_eq!(proof.verification, VerificationLevel::SignatureChecked);
        let drift = check("a2r_std::json::as_bool(&value)").unwrap_err();
        assert!(drift.to_string().contains("SIGNATURE_DRIFT"), "{drift}");
        let wrong = check("if a2r_std::json::as_bool(&value) { 2 } else { 0 }").unwrap_err();
        assert!(wrong.to_string().contains("SIGNATURE_UNVERIFIED"), "{wrong}");
    }
}

#[test]
fn inline_api_boolean_return_uses_the_checked_numeric_projection() {
    let module = try_full_parse(
        r#"
#[api(method = "POST", path = "/api/probe")]
pub fn probe(text str) bool {
    return json.as_bool(json.parse(text))
}
"#,
    )
    .expect("extract the public API endpoint");
    let (rust, proofs) = transpile_handler_body_source_with_proofs(
        "return json.as_bool(json.parse(text))",
        &module.endpoints[0],
        &module,
    )
    .expect("emit and verify the actual inline handler");
    let rust = rust.join("\n");
    assert!(rust.contains("{ 1_i64 } else { 0_i64 }"), "{rust}");
    assert!(rust.contains("!= 0"), "{rust}");
    assert!(proofs.iter().any(|proof| proof.symbol == "JsonValue.as_bool"
        && proof.verification == VerificationLevel::SignatureChecked));
}

#[test]
fn json_web_lookups_and_encoding_prove_the_borrowed_producer() {
    let source = r#"
use auto.json

pub fn lookup(text str, index int) str {
    let value = json.parse(text)
    let items = json.get(value, "items")
    let item = json.get_at(items, index)
    let number = json.as_int(item)
    let count = json.len(items)
    let label = json.as_string(json.get(value, "label"))
    return json.encode(number + count) + json.encode(label)
}
"#;
    let (rust, proofs) = transpile_back_module_to_rs_with_proofs("json_probe", source, None)
        .expect("emit and prove the checked JSON calls");
    for symbol in ["encode", "JsonValue.get", "JsonValue.get_at", "JsonValue.as_int", "JsonValue.as_string", "JsonValue.len"] {
        assert!(proofs.iter().any(|p| p.symbol == symbol
            && p.verification == VerificationLevel::SignatureChecked), "{symbol}: {rust}");
    }
    assert!(rust.contains("get(&(value), &(\"items\"))"), "{rust}");
    assert!(rust.contains(".clone()"), "{rust}");
    assert!(rust.contains("usize::try_from(index).unwrap_or(usize::MAX)"), "{rust}");
    assert!(rust.contains("encode(&("), "{rust}");
}
