//! PLAN-1136: the A2R (native Rust) lane of the shared arithmetic binding.
//!
//! A record that declares operator methods lowers through the ordinary
//! language channel as the same instance calls every other target consumes.
//! The native run of the corpus case is the `case-a2r-language-parity` view
//! (`ac-a2r/hir-language-run-v1`); this file pins the lowered program. The
//! float `Tensor` is not lowered here: the A2R lane has no `float` console
//! print yet (`a2x.unsupported-expr`), independent of the operator binding.

use ace_a2x_core::SemanticView;
use ace_core::source::compile_language_source;

const LANG_CAP: &str = "ac.source.language.av/v1";
const OPERATORS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../../crates/auto-lang/test/cases/language/08_types/operator-methods.case.ad"
));

fn fence<'a>(section: &'a str, language: &str) -> &'a str {
    let marker = format!("```{language}\n");
    let (_, body) = section.split_once(&marker).expect("opening fence");
    body.split_once("```").expect("closing fence").0
}

fn case(name: &str) -> &'static str {
    let heading = format!("## Case: {name}\n");
    let (_, tail) = OPERATORS.split_once(&heading).expect("named case");
    let case = tail.split("\n## Case: ").next().expect("case body");
    fence(case, "auto")
}

fn lower(name: &str) -> ace_a2x_rust::RustProgram {
    let compiled = compile_language_source(case(name), "main.at", &[LANG_CAP.to_string()])
        .unwrap_or_else(|ds| panic!("{name}: {ds:?}"));
    let checked = Box::leak(Box::new(compiled.checked));
    let view = SemanticView::from_checked(checked).unwrap_or_else(|e| panic!("{name}: {e:?}"));
    ace_a2x_rust::lower_language_program(&view, "main").unwrap_or_else(|e| panic!("{name}: {e:?}"))
}

/// The operator slots the lowered program defines, in definition order.
fn definitions(program: &ace_a2x_rust::RustProgram) -> Vec<String> {
    program
        .functions
        .iter()
        .map(|f| f.name.as_str())
        .filter(|name| name.contains("__operator_"))
        .map(str::to_string)
        .collect()
}

/// The operator slots the entry calls, in call order, read off the lowered
/// body (each with the prefix the body spells).
fn calls(program: &ace_a2x_rust::RustProgram) -> Vec<String> {
    let entry = program
        .functions
        .iter()
        .find(|f| f.name == program.entry)
        .expect("the entry function");
    let body = format!("{:?}", entry.body);
    let mut out = Vec::new();
    let mut rest = body.as_str();
    while let Some(at) = rest.find("__operator_") {
        let tail = &rest[at..];
        let end = tail
            .char_indices()
            .find(|(_, c)| !(c.is_ascii_alphanumeric() || *c == '_'))
            .map(|(i, _)| i)
            .unwrap_or(tail.len());
        out.push(tail[..end].to_string());
        rest = &tail[end..];
    }
    out
}

/// The integer `Tensor`: one definition per operator slot, and `main` calls
/// the slot of each operand's type — `x1 * x2`, `a + 1`, then
/// `(x1 + x2) * (x2 - x1) / x1`.
#[test]
fn p1136_a2r_int_tensor_lowers_to_the_slot_of_each_operand_type() {
    let program = lower("330-int-tensor-forward");
    assert_eq!(
        definitions(&program),
        [
            "fn_Tensor___operator_add_Tensor",
            "fn_Tensor___operator_sub_Tensor",
            "fn_Tensor___operator_mul_Tensor",
            "fn_Tensor___operator_div_Tensor",
            "fn_Tensor___operator_add_int",
        ]
    );
    let expected = [
        "fn_Tensor___operator_mul_Tensor",
        "fn_Tensor___operator_add_int",
        "fn_Tensor___operator_add_Tensor",
        "fn_Tensor___operator_sub_Tensor",
        "fn_Tensor___operator_mul_Tensor",
        "fn_Tensor___operator_div_Tensor",
    ];
    let called = calls(&program);
    assert_eq!(called.len(), expected.len(), "{called:?}");
    for (called, expected) in called.iter().zip(expected) {
        assert!(
            expected.ends_with(called.as_str()),
            "{called:?} is not a call of {expected}"
        );
    }
}

/// A refusal of the shared binding stops the native lane before any
/// lowering: the corpus case that has no slot for its operand type.
#[test]
fn p1136_a2r_unbound_operator_stops_at_the_shared_front_door() {
    let diags = compile_language_source(
        case("370-operand-without-a-slot"),
        "main.at",
        &[LANG_CAP.to_string()],
    )
    .expect_err("no slot for an int operand");
    assert!(
        diags.iter().any(|d| d.code == "source.operator-unbound"),
        "{diags:?}"
    );
}

/// `340-int-tensor-native` (`.at`, the A2R run) and `330-int-tensor-forward` (`.as`,
/// the A2PY run) are one author source: the native lane and the Python lane
/// execute the same bytes.
#[test]
fn p1136_a2r_native_and_python_cases_are_one_source() {
    assert_eq!(case("340-int-tensor-native"), case("330-int-tensor-forward"));
}
