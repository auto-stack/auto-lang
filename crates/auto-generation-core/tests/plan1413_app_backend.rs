use auto_generation_core::shared_generation::{
    qualify_a2r_std, transpile_back_module_to_rs_with_proofs,
};
use auto_stdlib_assembly::model::VerificationLevel;

#[test]
fn v01_explorer_fs_calls_emit_typed_a2r_std_and_borrow_args() {
    let source = r#"
use auto.json

pub fn list_probe(path str) str {
    let can str = fs.canonical(path)
    if can == "" || !fs.is_dir(can) {
        return ""
    }
    let raw str = fs.read_dir(can)
    let names = json.parse(raw)
    var out str = ""
    for nm in names {
        let p str = fs.join(can, "" + nm)
        let sz int = fs.metadata(p)
        let mt int = fs.mtime(p)
        out = out + sz.to_str() + ":" + mt.to_str()
    }
    return out
}

pub fn op_probe(src str, dst str) bool {
    let parent str = fs.parent(src)
    if parent == "" {
        return false
    }
    let _c int = fs.create_dir(dst)
    let _w bool = fs.write(dst, "ok")
    let _r bool = fs.rename(src, dst)
    let _cp bool = fs.copy_recursive(src, dst)
    let _rd bool = fs.remove_dir(dst)
    let _ra bool = fs.remove_dir_all(dst)
    let _d int = fs.delete(dst)
    let head str = File.read_text_range(src, 0, 8192)
    return File.exists(src) && head != ""
}
"#;
    let (rust, _proofs) = transpile_back_module_to_rs_with_proofs("explorer_probe", source, None)
        .expect("transpile explorer backend probe");
    let qualified = qualify_a2r_std(rust.clone());
    for expected in [
        "a2r_std::fs::canonical(",
        "a2r_std::fs::is_dir(",
        "a2r_std::fs::read_dir(",
        "a2r_std::fs::join(",
        "a2r_std::fs::metadata(",
        "a2r_std::fs::mtime(",
        "a2r_std::fs::parent(",
        "a2r_std::fs::create_dir(",
        "a2r_std::fs::write(",
        "a2r_std::fs::rename(",
        "a2r_std::fs::copy_recursive(",
        "a2r_std::fs::remove_dir(",
        "a2r_std::fs::remove_dir_all(",
        "a2r_std::fs::delete(",
        "a2r_std::fs::read_text_range(",
        "a2r_std::fs::exists(",
        ".to_string()",
    ] {
        assert!(rust.contains(expected), "missing `{expected}` in:\n{rust}");
    }
    assert!(
        qualified.contains("auto_host_runtime::a2r_std::fs::read_dir"),
        "qualify_a2r_std did not qualify fs::read_dir:\n{qualified}"
    );
}

#[test]
fn v01_config_file_env_json_str_and_http_emit_correctly() {
    let source = r#"
use auto.json
use auto.http

pub fn state_probe() bool {
    let base str = Env.local_data_dir()
    let ov str = Env.get("AUTOOS_UI_STATE_PATH")
    let path str = if ov != "" { ov } else { base + "/autoos-ui.json" }
    if !File.exists(path) {
        let _w int = File.write_text(path, "{\"mode\":\"dark\"}")
    }
    let text str = File.read_text(path)
    let ty str = json.type_of(text)
    let val str = json.get(text, "mode")
    let ks = json.keys(text)
    let n int = json.len(text)
    return ty == "object" && val != "" && ks.len() == n
}

pub fn http_probe(url str, body str) bool {
    let r1 = http.get(url)
    let r2 = http.post(url, body)
    let r3 = http.post_json_reply(url, body)
    let r4 = http.put(url, body)
    let r5 = http.delete(url)
    return r1.status() == 200 && r2.body() != "" && r3.status() == 200 && r4.status() == 200 && r5.status() == 200
}

pub fn has_key_probe(raw str) bool {
    let v = json.parse(raw)
    return json.has_key(v, "error")
}
"#;
    let (rust, proofs) = transpile_back_module_to_rs_with_proofs("config_probe", source, None)
        .expect("transpile config backend probe");
    for expected in [
        "a2r_std::env::local_data_dir()",
        "a2r_std::env::get(",
        "a2r_std::fs::exists(",
        "a2r_std::fs::write_text(",
        "a2r_std::fs::read_text(",
        "a2r_std::json::type_of_str(",
        "a2r_std::json::get_frag_str(",
        "a2r_std::json::keys_str(",
        "a2r_std::json::len_str(",
        "a2r_std::http::get(",
        "a2r_std::http::post_response(",
        "a2r_std::http::post_json_reply(",
        "a2r_std::http::put(",
        "a2r_std::http::delete(",
        "if a2r_std::json::has_key(",
        "{ 1_i64 } else { 0_i64 }",
    ] {
        assert!(rust.contains(expected), "missing `{expected}` in:\n{rust}");
    }
    assert!(
        proofs
            .iter()
            .any(|p| p.symbol == "JsonValue.has_key"
                && p.verification == VerificationLevel::SignatureChecked),
        "expected SignatureChecked proof for JsonValue.has_key: {proofs:?}"
    );
}

#[test]
fn v01_shadowed_file_and_json_locals_do_not_lower_to_stdlib() {
    let source = r#"
pub fn shadowed(File str) int {
    return File.len()
}
"#;
    let (rust, _proofs) = transpile_back_module_to_rs_with_proofs("shadow_probe", source, None)
        .expect("transpile shadowed local");
    assert!(
        !rust.contains("a2r_std::fs::"),
        "shadowed local `File` must not lower to a2r_std::fs::\n{rust}"
    );
}

#[test]
fn v01_wrong_arity_rejected_and_single_eval_argument_preserved() {
    let bad_as_bool = r#"
use auto.json
pub fn bad() int {
    return json.as_bool()
}
"#;
    assert!(
        transpile_back_module_to_rs_with_proofs("bad_as_bool", bad_as_bool, None).is_err(),
        "json.as_bool() with 0 args must fail"
    );

    let bad_has_key = r#"
use auto.json
pub fn bad(raw str) bool {
    let v = json.parse(raw)
    return json.has_key(v)
}
"#;
    assert!(
        transpile_back_module_to_rs_with_proofs("bad_has_key", bad_has_key, None).is_err(),
        "json.has_key(v) with 1 arg must fail"
    );

    let single_eval = r#"
fn next_name() str {
    return "item.txt"
}

pub fn probe(base str) bool {
    return File.exists(fs.join(base, next_name()))
}
"#;
    let (rust, _proofs) = transpile_back_module_to_rs_with_proofs("single_eval", single_eval, None)
        .expect("transpile single-eval probe");
    let probe_fn = rust.split("pub fn probe").nth(1).unwrap_or("");
    assert_eq!(
        probe_fn.matches("next_name()").count(),
        1,
        "argument `next_name()` must be evaluated exactly once in probe():\n{probe_fn}"
    );
}

#[test]
fn v01_reading_list_after_stdlib_call_preserves_ownership() {
    let source = r#"
pub fn probe(path str) int {
    var xs []str = ["a", "b"]
    let joined str = fs.join(path, xs.get(0))
    if joined == "" {
        return 0
    }
    return xs.len()
}
"#;
    let (rust, _proofs) = transpile_back_module_to_rs_with_proofs("list_reuse", source, None)
        .expect("transpile list reuse probe");
    assert!(rust.contains("a2r_std::fs::join("), "{rust}");
    assert!(rust.contains("xs"), "{rust}");
}
