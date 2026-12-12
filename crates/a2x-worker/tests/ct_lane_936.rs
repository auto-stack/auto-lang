//! PLAN-936 T-13（F-936-R1-01 修复闭包证据）：Rust 端产品车道接 CT——
//! `#{sum(20,22)}` 经 a2x 冷装配编译过，发射产物携带冻结常量 42；
//! 同源体编辑（调用点不改）→43。修复前该车道以 source.syntax 拒。

use ace_a2x_c::CTargetProvider;
use ace_a2x_rust::RustTargetProvider;
use ace_a2x_store::A2xSession;
use ace_core::source::SourceProfile;

const V1: &str = "fn sum(a int, b int) int {\n    return a+b\n}\nfn main() int {\n    let n = #{ sum(20, 22) }\n    return n\n}\n";
const V2: &str = "fn sum(a int, b int) int {\n    return a+b+1\n}\nfn main() int {\n    let n = #{ sum(20, 22) }\n    return n\n}\n";

fn assemble(src: &str) -> ace_a2x_store::Assembly {
    let dir = std::env::temp_dir().join(format!(
        "a2x-ct936-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let mut session = A2xSession::open(&dir, "ct936", "ct936", 8 << 20, RustTargetProvider::v1())
        .expect("session");
    let caps = vec!["ac.source.cte.scalar/v1".to_string()];
    let out = session.cold_assemble_profile(src, SourceProfile::Scalar, &caps, "main", false);
    std::fs::remove_dir_all(&dir).ok();
    out.expect("the a2x lane compiles a CT source")
}

// Read only the assignment returned by the generated entry point. Runtime
// helpers, source spans and unrelated constants cannot witness a frozen call.
fn emitted_constant(body: &str, rust: bool) -> Option<i32> {
    let (signature, binding, result) = if rust {
        (
            "pub fn fn_main() -> A2xResult<i32> {",
            "let l0_n: i32 = ",
            "return Ok(l0_n);",
        )
    } else {
        (
            "a2x_result fn_main(void) {",
            "l0_n = (int32_t)",
            "return a2x_value(l0_n);",
        )
    };
    let mut lines = body
        .lines()
        .map(str::trim)
        .skip_while(|line| *line != signature);
    lines.next()?;
    if !rust && lines.next()? != "int32_t l0_n;" {
        return None;
    }
    let value = lines
        .next()?
        .strip_prefix(binding)?
        .strip_suffix(';')?
        .parse()
        .ok()?;
    (lines.next()? == result && lines.next()? == "}").then_some(value)
}

fn check_entry(a: &ace_a2x_store::Assembly, rust: bool, expected: i32) {
    let name = if rust { "generated.rs" } else { "generated.c" };
    let (_, body) = a
        .files
        .iter()
        .find(|(path, _)| path == name)
        .expect("generated unit");
    assert_eq!(emitted_constant(body, rust), Some(expected));
    assert_eq!(
        emitted_constant("// 42 43 and unrelated digits 4, 2", rust),
        None
    );
    let wrong = body.replace("l0_n);", "0);");
    assert_eq!(emitted_constant(&wrong, rust), None);
}

#[test]
fn plain_scalar_assembly_baseline() {
    // 探针自校准：无 CT 的普通源走同一装配口必须成功（否则探针设置错）。
    let plain = "fn sum(a int, b int) int {
    return a+b
}
fn main() int {
    let n = sum(20, 22)
    return n
}
";
    let dir = std::env::temp_dir().join(format!("a2x-plain936-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut session = A2xSession::open(&dir, "ct936", "ct936", 8 << 20, RustTargetProvider::v1())
        .expect("session");
    let out = session.cold_assemble_profile(plain, SourceProfile::Scalar, &[], "main", false);
    std::fs::remove_dir_all(&dir).ok();
    let _a = out.expect("plain scalar assembly works");
}

#[test]
fn rust_end_compiles_ct_source_and_carries_the_frozen_constant() {
    check_entry(&assemble(V1), true, 42);
    check_entry(&assemble(V2), true, 43);
}

#[test]
fn c_end_compiles_ct_source_and_carries_the_frozen_constant() {
    for (source, expected) in [(V1, 42), (V2, 43)] {
        let dir =
            std::env::temp_dir().join(format!("a2x-c-ct936-{}-{expected}", std::process::id()));
        let mut session = A2xSession::open(&dir, "ct936", "ct936", 8 << 20, CTargetProvider::v1())
            .expect("session");
        let caps = vec!["ac.source.cte.scalar/v1".to_string()];
        let out =
            session.cold_assemble_profile(source, SourceProfile::Scalar, &caps, "main", false);
        drop(session);
        std::fs::remove_dir_all(&dir).unwrap();
        check_entry(
            &out.expect("the C lane assembles the CT source"),
            false,
            expected,
        );
    }
}
