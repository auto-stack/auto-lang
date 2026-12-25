//! PLAN-1466 (Design 84): Frontend, literal decoding, extended operator method
//! binding, negative controls, and zero-regression grafting tests for `Decimal`.

use ace_core::atom_text::Stage;
use ace_core::source::compile_language_source;

const CAPS: [&str; 1] = ["ac.source.language.av/v1"];

fn compile_ok(src: &str) -> ace_core::source::CompiledSource {
    let caps: Vec<String> = CAPS.iter().map(|c| c.to_string()).collect();
    compile_language_source(src, "p1466_core.at", &caps)
        .unwrap_or_else(|ds| panic!("expected compile ok, got: {ds:?}"))
}

fn compile_err(src: &str) -> Vec<ace_core::atom_text::Diagnostic> {
    let caps: Vec<String> = CAPS.iter().map(|c| c.to_string()).collect();
    compile_language_source(src, "p1466_core.at", &caps)
        .expect_err("expected compile failure")
}

#[test]
fn p1466_no_graft_when_decimal_unreferenced() {
    let compiled = compile_ok("fn main() int {\n    let x = 1 + 2\n    return x\n}\n");
    assert!(
        !compiled.atom_text.contains("__dec_"),
        "programs that do not reference Decimal must not graft Decimal helpers"
    );
}

#[test]
fn p1466_decimal_literal_triggers_graft_and_binds_operators() {
    let compiled = compile_ok(
        "fn main() int {\n    let a = 0.1m\n    let b = -0.2m\n    let c = (a + b) % 1m\n    if c < 0m { return 1 }\n    return 0\n}\n",
    );
    assert!(compiled.atom_text.contains("Decimal"));
    assert!(compiled.atom_text.contains("__operator_add_Decimal"));
    assert!(compiled.atom_text.contains("__operator_rem_Decimal"));
    assert!(compiled.atom_text.contains("__operator_lt_Decimal"));
}

#[test]
fn p1466_invalid_decimal_literals_rejected() {
    for bad in [
        "fn main() int { let x = 0x10m\n return 0 }\n",
        "fn main() int { let x = 1.2.3m\n return 0 }\n",
        "fn main() int { let x = 1.m\n return 0 }\n",
        "fn main() int { let x = 1em\n return 0 }\n",
    ] {
        let diags = compile_err(bad);
        assert!(
            diags.iter().any(|d| d.stage == Stage::Text && d.code == "source.literal-range"),
            "expected source.literal-range for `{bad}`, got {diags:?}"
        );
    }
}

#[test]
fn p1466_unary_neg_operator_cannot_be_called_by_name() {
    let diags = compile_err(
        "type Boxed { v int }\next Boxed {\n    fn `-`() Boxed { return Boxed { v: -.v } }\n}\nfn main() int {\n    let b = Boxed { v: 1 }\n    let c = b.__operator_neg()\n    return c.v\n}\n",
    );
    assert!(
        diags.iter().any(|d| d.code == "source.operator-method"),
        "expected source.operator-method, got {diags:?}"
    );
}

#[test]
fn p1466_user_defined_decimal_type_shadows_stdlib_cleanly() {
    let compiled = compile_ok(
        "type Decimal { raw int }\nfn main() int {\n    let d = Decimal { raw: 42 }\n    return d.raw\n}\n",
    );
    assert!(
        !compiled.atom_text.contains("__dec_add_val"),
        "user-declared Decimal type must not graft stdlib Decimal"
    );
}
