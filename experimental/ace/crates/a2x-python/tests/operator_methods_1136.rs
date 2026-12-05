//! PLAN-1136: the A2PY lane of the shared arithmetic binding.
//!
//! Each case reads the same author source the AV lane reads. A record that
//! declares operator methods lowers to ordinary Python methods called by the
//! shared binding; a Python object on the left of an operator is Python's own
//! infix expression, so PyTorch computes the gradient; a Python object on the
//! right only was refused before lowering by this plan and is admitted since
//! PLAN-1137 (the same input runs). Every run is compared with the
//! corpus oracle and with the independent native-Python reference.
//!
//! The A2PY target does not admit a `float` field in a record type yet: the
//! float `Tensor` of the corpus is refused there by name, before any program
//! exists — asserted below, not worked around.
#![cfg(windows)]

use std::path::{Path, PathBuf};
use std::process::Command;

use ace_a2x_core::{A2xReject, Family, FilesetRequest, FragmentText, SemanticView, TargetProvider};
use ace_a2x_python::py_contract::py_declaration_contract;
use ace_a2x_python::PythonTargetProvider;
use ace_core::runtime_contract::sha256_hex;
use ace_foreign_contract::manual::SOURCE_CAP;
use ace_foreign_contract::resource::RESOURCE_CAP;

const OPERATORS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../../crates/auto-lang/test/cases/language/08_types/operator-methods.case.ad"
));
const PYTHON: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../../crates/auto-lang/test/cases/language/20_script/python-operators.case.ad"
));
const FIXTURES: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../../crates/auto-lang/test/cases/ace-m2/python-1136"
);

fn fence<'a>(section: &'a str, language: &str) -> &'a str {
    let marker = format!("```{language}\n");
    let (_, body) = section.split_once(&marker).expect("opening fence");
    body.split_once("```").expect("closing fence").0
}

/// One case's author source and its A2PY probe section (empty for a case
/// that no A2PY program reaches).
fn case_of(corpus: &'static str, name: &str) -> (&'static str, &'static str) {
    let heading = format!("\n## Case: {name}\n");
    let (_, tail) = corpus.split_once(&heading).expect("named case");
    let case = tail.split("\n## Case: ").next().expect("case body");
    let source = fence(case, "auto");
    let a2py = case
        .split_once("### Probe a2py\n")
        .map(|(_, a2py)| a2py)
        .unwrap_or("");
    (source, a2py)
}

fn declared_python() -> std::ffi::OsString {
    std::env::var_os("A2PY_PYTHON").unwrap_or_else(|| "python".into())
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec())
        .expect("utf-8")
        .replace("\r\n", "\n")
}

/// The reference's stdout, run by the declared interpreter with no compiler
/// output in sight. The PyTorch reference reads the library from the user
/// site, so it runs with `-P -B` (no script-directory imports, no bytecode)
/// instead of the full isolation of `-I`.
fn reference(script: &str, case: Option<&str>) -> String {
    let mut command = Command::new(declared_python());
    let flags: [&str; 2] = if script == "gradient_ref.py" || script == "right_ref.py" {
        ["-P", "-B"]
    } else {
        ["-I", "-B"]
    };
    command.args(flags).arg(Path::new(FIXTURES).join(script));
    if let Some(case) = case {
        command.arg(case);
    }
    let output = command.output().expect("run the declared A2PY interpreter");
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    text(&output.stdout)
}

/// The shared front door. A program with a Python declaration compiles
/// against the declaration contract; a pure Auto program needs no foreign.
fn compile(source: &str) -> ace_core::verify::CheckedModule {
    let compiled = if source.contains("use.py") {
        let contract = py_declaration_contract().expect("declaration contract");
        let caps = vec![SOURCE_CAP.to_string(), RESOURCE_CAP.to_string()];
        ace_core::source::compile_language_source_with_foreign(source, "main.as", &caps, &contract)
    } else {
        ace_core::source::compile_language_source(source, "main.as", &[SOURCE_CAP.to_string()])
    };
    compiled
        .unwrap_or_else(|d| panic!("compile: {d:?}"))
        .checked
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("p1136_a2py_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Lower one source to a native Python fileset in `dir`; a target refusal is
/// returned, never worked around.
fn emit(dir: &Path, source: &str) -> Result<(), A2xReject> {
    let checked = compile(source);
    let view = SemanticView::from_checked(&checked).expect("view");
    let provider = PythonTargetProvider;
    provider.validate_view(&view)?;
    let runtime = provider.runtime_source(&view, Family::Collections)?;
    let fns: Vec<&ace_a2x_core::FnFacts> = view
        .functions()
        .iter()
        .filter(|f| !ace_a2x_python::provider::is_py_lane_helper(f.name))
        .collect();
    let texts = provider.produce_fragments(&view, &fns, Family::Collections)?;
    let defs: Vec<FragmentText> = fns
        .iter()
        .zip(texts.iter())
        .map(|(f, t)| FragmentText {
            def_index: f.def_index,
            source_name: f.source_name,
            sem_fp: "",
            text: t.as_str(),
        })
        .collect();
    let fileset = provider.assemble_fileset(FilesetRequest {
        entry: "main",
        input_hash: "p1136",
        family: Family::Collections,
        fragments: &defs,
        view: Some(&view),
        runtime: &runtime,
        prelude_seed: None,
        origins: None,
        source_sha256: None,
    })?;
    for (name, content) in &fileset.files {
        std::fs::write(dir.join(name), content).unwrap();
    }
    Ok(())
}

/// Every Python text of a lowered fileset, joined.
fn generated_text(dir: &Path) -> String {
    let mut texts: Vec<(String, String)> = std::fs::read_dir(dir)
        .expect("the fileset")
        .map(|entry| {
            let path = entry.expect("file").path();
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            (
                path.file_name().unwrap().to_string_lossy().into_owned(),
                text,
            )
        })
        .collect();
    texts.sort();
    texts
        .into_iter()
        .map(|(name, text)| format!("# ---- {name}\n{text}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Lower, write and run one source; return its stdout.
fn run_source(name: &str, source: &str) -> String {
    let dir = scratch(name);
    emit(&dir, source).unwrap_or_else(|e| panic!("{name}: {e:?}"));
    let output = Command::new(declared_python())
        .args(["-I", "-B"])
        .arg(dir.join("a2x_main.py"))
        .output()
        .expect("run the generated program");
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{name}: the generated program failed: {}",
        text(&output.stderr)
    );
    text(&output.stdout)
}

/// A run case: the author source is pinned, the generated program's stdout
/// equals the corpus oracle, and every value the independent reference prints
/// is the program's own line.
fn check_run(
    corpus: &'static str,
    name: &str,
    hash: &str,
    reference_script: &str,
    reference_case: Option<&str>,
) -> String {
    let (source, a2py) = case_of(corpus, name);
    assert_eq!(
        sha256_hex(source.as_bytes()),
        hash,
        "{name}: author source changed"
    );
    assert!(a2py.contains("exit: 0"), "{name}");
    let stdout = run_source(name, source);
    assert_eq!(
        stdout.trim_end_matches('\n'),
        fence(a2py, "text").trim_end_matches('\n'),
        "{name}: A2PY oracle"
    );
    let expected: Vec<f64> = reference(reference_script, reference_case)
        .lines()
        .map(|line| line.trim().parse().expect("the reference prints numbers"))
        .collect();
    let printed: Vec<f64> = stdout
        .lines()
        .filter(|line| *line != "value:0")
        .map(|line| line.trim().parse().expect("the program prints numbers"))
        .collect();
    assert_eq!(printed, expected, "{name}: the independent reference");
    stdout
}

/// The integer `Tensor` of V-02 — the same source the AV lane runs: the four
/// operators and the two `+` slots (`Tensor` and a scalar).
#[test]
fn native_python_int_tensor_forward() {
    check_run(
        OPERATORS,
        "330-int-tensor-forward",
        "069249ead673fb4aae8e790642eb7aaf1e86780223caa5af038c0bcf32a660b7",
        "tensor_ref.py",
        Some("330-int-tensor-forward"),
    );
}

/// V-03: each operand and each method runs exactly once, in source order.
#[test]
fn native_python_order_and_once() {
    let (source, _) = case_of(OPERATORS, "350-order-and-once");
    let stdout = run_source("order", source);
    let mut lines: Vec<String> = stdout
        .lines()
        .filter(|line| *line != "value:0")
        .map(str::to_string)
        .collect();
    let last = lines.pop().expect("the result");
    assert_eq!(
        lines,
        ["left", "right", "mul", "left", "add", "right", "add"]
    );
    assert_eq!(last.parse::<f64>().ok(), Some(11.0), "{last}");
}

/// The float `Tensor` (the one that mirrors the PyTorch inputs). PLAN-1169:
/// the record seed's named `float`-field refusal is lifted at the root —
/// a `float` field rides the language channel as its exact widening — so
/// the case is an ordinary run row observing the AV oracle's three lines.
#[test]
fn the_float_tensor_runs_with_the_av_oracle() {
    let (source, a2py) = case_of(OPERATORS, "360-tensor-forward");
    assert!(
        a2py.contains("exit: 0"),
        "the float field is no longer refused"
    );
    let stdout = run_source("float", source);
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines, ["6", "7", "2.5", "value:0"], "{stdout}");
}

/// V-04: A2PY and the independent PyTorch reference agree with the AV lane on
/// the forward value and both gradients.
#[test]
fn native_python_torch_gradient() {
    check_run(
        PYTHON,
        "390-gradient",
        "57989914f9a2f7d96b9598086c4932332b40657d2d9623e24ce1b70147a6111a",
        "gradient_ref.py",
        None,
    );
}

/// V-04: the native overloads change nothing for a Python object on the
/// V-04: the right-object case was the named v1 refusal of this plan on the
/// A2PY lane too. PLAN-1137 admitted it: the SAME author source lowers and
/// the generated program prints `3` (`1.0 + x1` through the reflected
/// `__radd__`), equal to the corpus oracle. One torch import.
#[test]
fn a_python_object_on_the_right_is_the_reflected_success_witness() {
    let (source, a2py) = case_of(PYTHON, "400-python-object-on-the-right");
    assert!(a2py.contains("exit: 0"), "{a2py}");
    assert!(
        source.contains("var r = 1.0 + x1"),
        "the PLAN-1136 rejection input is kept verbatim"
    );
    let stdout = run_source("right", source);
    assert_eq!(
        stdout.trim_end_matches('\n'),
        fence(a2py, "text").trim_end_matches('\n'),
        "A2PY oracle"
    );
    let printed: Vec<f64> = stdout
        .lines()
        .filter(|line| *line != "value:0")
        .map(|line| line.trim().parse().expect("the program prints numbers"))
        .collect();
    assert_eq!(printed, vec![3.0], "the corpus oracle's number");
}

/// The independent PyTorch reference for the same input (`right_ref.py`,
/// one torch import) prints the corpus oracle's number, so the program above
/// and the reference meet on `3` through the oracle.
#[test]
fn right_object_reference_agrees_with_the_corpus_oracle() {
    let (_, a2py) = case_of(PYTHON, "400-python-object-on-the-right");
    let expected: Vec<f64> = reference("right_ref.py", None)
        .lines()
        .map(|line| line.trim().parse().expect("the reference prints numbers"))
        .collect();
    let oracle: Vec<f64> = fence(a2py, "text")
        .lines()
        .filter(|line| *line != "value:0")
        .map(|line| line.trim().parse().expect("the oracle holds numbers"))
        .collect();
    assert_eq!(expected, oracle, "the reference equals the corpus oracle");
}

/// The shared binding reaches Python as ordinary methods: one definition per
/// operator slot, and `main` calls the slot of each operand's type with the
/// left operand first — `x1 * x2`, `a + 1`, then
/// `(x1 + x2) * (x2 - x1) / x1`.
#[test]
fn generated_python_names_each_operator_slot_once() {
    let (source, _) = case_of(OPERATORS, "330-int-tensor-forward");
    let dir = scratch("names");
    emit(&dir, source).expect("the integer Tensor lowers");
    let generated = generated_text(&dir);
    let _ = std::fs::remove_dir_all(&dir);
    let operator_lines = || {
        generated
            .lines()
            .filter(|line| line.contains("a2x_m_Tensor___operator"))
            .map(|line| [line, "\n"].concat())
            .collect::<String>()
    };
    for slot in [
        "__operator_add_Tensor",
        "__operator_sub_Tensor",
        "__operator_mul_Tensor",
        "__operator_div_Tensor",
        "__operator_add_int",
    ] {
        assert_eq!(
            generated
                .lines()
                .filter(|line| line.starts_with(&format!("def a2x_m_Tensor_{slot}(")))
                .count(),
            1,
            "{slot}: one definition\n{}",
            operator_lines()
        );
    }
    let calls: Vec<&str> = generated
        .lines()
        .filter(|line| line.trim_start().contains(" = a2x_m_Tensor___operator"))
        .map(|line| line.trim_start().split(" = ").nth(1).expect("the call"))
        .collect();
    assert_eq!(
        calls,
        [
            "a2x_m_Tensor___operator_mul_Tensor(l0_x1, l1_x2)",
            "a2x_m_Tensor___operator_add_int(l2_a, 1)",
            "a2x_m_Tensor___operator_add_Tensor(l0_x1, l1_x2)",
            "a2x_m_Tensor___operator_sub_Tensor(l1_x2, l0_x1)",
            "a2x_m_Tensor___operator_mul_Tensor(t4, t5)",
            "a2x_m_Tensor___operator_div_Tensor(t6, l0_x1)",
        ],
        "{}",
        operator_lines()
    );
}
