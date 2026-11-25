//! PLAN-1136: Python-object arithmetic on the AV lane, through the ordinary
//! language entry of the real Python session.
//!
//! Each case reads its author source from the shared corpus. A Python object
//! on the left of `+ - * /` keeps its delivered path: the left operand's
//! dunder is called and PyTorch computes the gradient. A Python object on the
//! right only stays the named v1 rejection.
#![cfg(windows)]

use ace_av_core::av::ExecLimits;

use super::py_prepared::py_session;

const PYTHON: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../../crates/auto-lang/test/cases/language/script/python-operators.case.ad"
));

fn fence<'a>(section: &'a str, language: &str) -> &'a str {
    let marker = format!("```{language}\n");
    let (_, body) = section.split_once(&marker).expect("opening fence");
    body.split_once("```").expect("closing fence").0
}

/// One case's author source and its whole AV probe section.
fn corpus_case(name: &str) -> (&'static str, &'static str) {
    let heading = format!("\n## Case: {name}\n");
    let (_, tail) = PYTHON.split_once(&heading).expect("named case");
    let case = tail.split("\n## Case: ").next().expect("case body");
    let source = fence(case, "auto");
    let (_, av) = case.split_once("### Probe av\n").expect("AV probe");
    (source, av)
}

fn field<'a>(probe: &'a str, key: &str) -> Option<&'a str> {
    probe
        .lines()
        .find_map(|line| line.strip_prefix(key).map(|rest| rest.trim()))
        .map(|value| value.trim_matches('"'))
}

fn run_language(source: &str) -> Result<ace_abi::py_session::PyRun, String> {
    let mut session = py_session();
    let limits = ExecLimits {
        max_steps: 200_000_000,
        wall: std::time::Duration::from_secs(120),
        ..Default::default()
    };
    session.run_language_with(source, &limits)
}

const PYTHON_CASES: [&str; 2] = ["gradient", "python-object-on-the-right"];

/// A corpus cannot grow a case that this file does not run.
#[test]
fn p1136_corpus_lists_every_case_in_file_order() {
    let headings: Vec<&str> = PYTHON
        .lines()
        .filter_map(|line| line.strip_prefix("## Case: "))
        .collect();
    assert_eq!(headings, PYTHON_CASES);
    assert_eq!(PYTHON.matches("### Probe av\n").count(), PYTHON_CASES.len());
}

/// V-04: `relu(x1 * x2 + 1.0)` with `backward()` prints the forward value
/// and both gradients — PyTorch's own numbers, through the shared binding.
#[test]
fn p1136_av_python_gradient() {
    let (source, av) = corpus_case("gradient");
    let run = run_language(source).unwrap_or_else(|e| panic!("{e}"));
    assert!(run.success_i32().is_some(), "{:?}", run.outcome);
    assert_eq!(
        run.stdout_text().lines().collect::<Vec<&str>>(),
        fence(av, "text").lines().collect::<Vec<&str>>()
    );
}

/// V-04: the native overloads change nothing for a Python object on the
/// right — the named v1 refusal stays, with no output.
#[test]
fn p1136_av_python_object_on_the_right() {
    let (source, av) = corpus_case("python-object-on-the-right");
    let code = field(av, "code:").expect("the refusal names its code");
    let message = field(av, "message-contains:").expect("the refusal names its text");
    let Err(error) = run_language(source) else {
        panic!("a Python object on the right must be refused");
    };
    assert!(error.contains(code), "{code}: {error}");
    assert!(error.contains(message), "{message:?}: {error}");
    assert!(
        !error.contains("source.operator"),
        "the native binding stays out of it: {error}"
    );
}
