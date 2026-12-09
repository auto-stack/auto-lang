//! Phase 3 (`SP3-A`, `PLAN-1312`) conformance tests for checked single-function
//! Ordinary Auto and AGE lowering (`lower_function_auto_unit_checked` /
//! `lower_function_age_unit_checked`).

use ace_av_core::abc::encode_abc;
use ace_av_core::contract::{AV_DYNAMIC_PROFILE, MIR_DYNAMIC_SCHEMA};
use ace_av_core::mir_verify::verify_mir;
use ace_core::hir;
use ace_core::source::compile_language_source;
use ace_core::verify::{
    verify_auto_language_age_function, verify_auto_language_function, ClosuresVerifyContext,
};
use ace_lowering::{
    lower_def_closures_unit, lower_function_age_unit_checked, lower_function_auto_unit_checked,
};

fn spanless_abc(unit: &ace_av_core::mir::MirModule) -> Vec<u8> {
    let mut copy = unit.clone();
    for f in &mut copy.funcs {
        f.spans.clear();
    }
    encode_abc(&copy).expect("encode_abc").to_flat()
}

const MULTI_FEATURE_AUTO: &str = r#"
enum Maybe {
    None
    Some(int)
}

type Counter {
    val int
}

ext Counter {
    fn bump(delta int) int {
        return .val + delta
    }
}

fn helper(c Counter, xs List<int>) int {
    let m = Maybe.Some(c.bump(xs.get(0)))
    is m {
        Maybe.Some(v) -> return v + 1
        Maybe.None -> return 0
    }
}

fn main() int {
    let xs = List<int>.new()
    xs.push(5)
    let c = Counter(10)
    let base = helper(c, xs)
    var add = (n int) => { return n + base }
    return add(26)
}
"#;

#[test]
fn sp3a_auto_unit_checked_verifies_and_matches_def_unit_bytes() {
    let caps = ["ac.source.language.av/v1".to_string()];
    let compiled = compile_language_source(MULTI_FEATURE_AUTO, "multi.at", &caps)
        .expect("compile multi-feature auto");
    let bundle = compiled.checked.bundle();
    let module = &bundle.modules[0];
    let ctx = ClosuresVerifyContext::from_checked(&compiled.checked).expect("closures ctx");

    let mut verified_units = 0usize;
    for (di, def) in module.defs.iter().enumerate() {
        let has_closure = match &def.kind {
            hir::DefKind::Function { body, .. } | hir::DefKind::Method { body, .. } => {
                let b = &module.bodies[body.0 as usize];
                b.exprs
                    .iter()
                    .any(|e| matches!(e.kind, hir::ExprKind::CreateClosure { .. }))
                    || b.locals.iter().any(|l| l.role == hir::LocalRole::Capture)
            }
            _ => continue,
        };

        let cred = if has_closure {
            verify_auto_language_function(bundle, di, Some(&ctx))
                .expect("closure unit verify with ctx")
        } else {
            verify_auto_language_function(bundle, di, None)
                .expect("non-closure unit verify with None ctx")
        };

        let checked_mir = lower_function_auto_unit_checked(bundle, &cred, &[], 7)
            .expect("lower_function_auto_unit_checked");
        verify_mir(&checked_mir).expect("verify_mir on auto checked unit");

        let ref_mir = lower_def_closures_unit(bundle, &def.id_text, &[], 7)
            .expect("lower_def_closures_unit")
            .expect("some mir");
        assert_eq!(
            spanless_abc(&checked_mir),
            spanless_abc(&ref_mir),
            "spanless ABC mismatch for unit `{}`",
            def.id_text
        );
        verified_units += 1;
    }
    assert!(verified_units >= 4, "expected helper, method, main, lambda");
}

#[test]
fn sp3a_auto_unit_checked_rejects_tampered_method_body() {
    let src_a = r#"
type BoxVal { v int }
ext BoxVal {
    fn read() int { return .v }
}
fn main() int {
    let b = BoxVal(42)
    return b.read()
}
"#;
    let src_b = r#"
type BoxVal { v int }
ext BoxVal {
    fn read() int { return .v + 1 }
}
fn main() int {
    let b = BoxVal(42)
    return b.read()
}
"#;
    let caps = ["ac.source.language.av/v1".to_string()];
    let ca = compile_language_source(src_a, "m.at", &caps).expect("compile a");
    let cb = compile_language_source(src_b, "m.at", &caps).expect("compile b");
    let ba = ca.checked.bundle();
    let bb = cb.checked.bundle();
    let method_idx = ba.modules[0]
        .defs
        .iter()
        .position(|d| matches!(d.kind, hir::DefKind::Method { .. }))
        .expect("method index");
    let cred_a = verify_auto_language_function(ba, method_idx, None).expect("verify method a");

    let err = lower_function_auto_unit_checked(bb, &cred_a, &[], 1)
        .expect_err("tampered method body must reject");
    assert_eq!(err.code(), "lower.closure-facts");
}

#[test]
fn sp3a_age_unit_checked_sets_dynamic_envelope_and_verifies_mir() {
    let src = r#"
fn greet(flag bool) int {
    if flag {
        return 11
    }
    return 22
}
fn main() int {
    return greet(true)
}
"#;
    let caps = ["ac.source.language.av/v1".to_string()];
    let compiled = compile_language_source(src, "age_unit.at", &caps).expect("compile");
    let bundle = compiled.checked.bundle();
    let greet_idx = bundle.modules[0]
        .defs
        .iter()
        .position(|d| d.id_text == "d_greet")
        .expect("d_greet");
    let cred = verify_auto_language_age_function(bundle, greet_idx, None, true)
        .expect("verify age unit");
    let mir = lower_function_age_unit_checked(bundle, &cred, &[], 5)
        .expect("lower_function_age_unit_checked");
    assert_eq!(mir.owner.schema, MIR_DYNAMIC_SCHEMA);
    assert_eq!(mir.profile, AV_DYNAMIC_PROFILE);
    assert_eq!(mir.funcs[0].owner.schema, MIR_DYNAMIC_SCHEMA);
    verify_mir(&mir).expect("verify_mir on age unit");
}
