//! PLAN-1137: the A2PY lane of reflected Python arithmetic.
//!
//! Each case reads the SAME author source the AV lane reads
//! (`ace-abi` `py_binop_1137.rs`), pinned by SHA-256. The shared front door
//! admits a Python object on either side of `+ - * /` and records ONE binary
//! fact whose `Receiver` is the left operand and `Positional(0)` the right
//! one; this target lowers that record to the native infix expression
//! `lhs op rhs` — never swapped, never rewritten as a reflected call — so
//! CPython's own numeric protocol picks the method.
//!
//! The dispatch cases import the deterministic module `pyops_1137`. The
//! generated program runs with `-I -B`, so the module is copied beside the
//! generated entry (whose directory the runtime puts on `sys.path`).
//! Every run is compared with the lane-neutral corpus oracle and with the
//! independent native-Python reference (`reflected_ref.py`, `torch_ref.py`).
#![cfg(windows)]

use std::path::{Path, PathBuf};
use std::process::Command;

use ace_a2x_core::{A2xReject, Family, FilesetRequest, FragmentText, SemanticView, TargetProvider};
use ace_a2x_python::py_contract::py_declaration_contract;
use ace_a2x_python::PythonTargetProvider;
use ace_core::py_ops::{PyOpKind, PyValClass};
use ace_core::runtime_contract::sha256_hex;
use ace_foreign_contract::manual::SOURCE_CAP;
use ace_foreign_contract::resource::RESOURCE_CAP;

const CORPUS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../../crates/auto-lang/test/cases/language/20_script/python-reflected-arithmetic.case.ad"
));
const FIXTURES: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../../crates/auto-lang/test/cases/ace-m2/python-1137"
);
const MODULE: &str = "pyops_1137.py";

/// The author source of every case, by SHA-256 — the identity the AV lane
/// runs and the reference mirrors.
const SOURCE_SHA256: [(&str, &str); 19] = [
    (
        "520-torch-both-sides",
        "996990571b976a56ce3ce54851fa7bbac157e48dffbebe71b0c2b17bcf5bf97d",
    ),
    (
        "530-torch-runtime-left-values",
        "453888a5ed982c8598593ee10fe484e5fe7681f56a822512689fe470b225e452",
    ),
    (
        "540-unrelated-forward",
        "112d98feb855fe11f23acf57cb0945f1a19e7afd8bd019da82c2bc517c22ffb0",
    ),
    (
        "550-reflect-after-refusal",
        "2c6d3bf6d6a8548099d9770f9cc4177aa64197e28cd6ef5cfcc46b4e3b83f3d7",
    ),
    (
        "560-subclass-reflected",
        "8ab77c3098d9d5fbbb27b3e29d12451580c02e04979797aee707675da7f882dd",
    ),
    (
        "570-subclass-reflected-refuses",
        "b34f726bab2f1b2934bb0830db69b8115bc8d45f8c9b72513feb66bef85624ee",
    ),
    (
        "580-same-type-refuses",
        "7e895f7c4eb2a2ace44e033da3cb3721815cc6dd5b324889e86f1bf6ac375ba7",
    ),
    (
        "590-both-refuse",
        "074a66baf778cee2072f3a38f59ffa4196a9d3e73bf9dc63eb0856452650a1ce",
    ),
    (
        "600-method-raises",
        "aaa29415bd75361254b3060ffc7819564d83afa3373b4a67798f76e8ed5bc50d",
    ),
    (
        "610-uncaught-type-error",
        "5fc432039a0c3af486b25500afce7359841bb36fc5ddb4a4abaf1e6020598e4b",
    ),
    (
        "620-uncaught-method-raise",
        "533c6fc350226d0938367395a3717cf336fd6f5b6ff0b89dfea17694d6586422",
    ),
    (
        "630-nested-left-fails-first",
        "b0e44e6f5dce758061355416f2de0efefbe93e69ad64c7281987bb6ea678ce21",
    ),
    (
        "640-left-failure-skips-right",
        "5fbdcaa131bab2ae667b52c28a0f438be90c51928f947719404cb12d8b659f28",
    ),
    (
        "650-evaluation-order-sub",
        "97146f87adb8de50c748a0ff8c2fb3788a461266edc01bccf404437233c7045b",
    ),
    (
        "660-evaluation-order-div",
        "db8175e259f91446986d037c30aa5c5915ca2edd636a727e6c23ae8789ab4a34",
    ),
    (
        "670-runtime-left-values",
        "45f4a07ee50db3227c6552fcc8e789037e1aff55963fe1677defececf77eb5c9",
    ),
    (
        "680-shifted-positions",
        "1ec86c1592634e32ea8edefcf9fa28cd1f2856592071cebdbf59ea7183ef8143",
    ),
    (
        "690-method-raises-with-reflected",
        "07f96f41a9053fed7084c1fad2e6aecc2fd3eafc5b2ab590103f7b0b75b1b5b8",
    ),
    (
        "700-text-left-operand",
        "0355fc7fa05b0f91041937fb59bea73b76a97433f32892fc7563edcea377a3c6",
    ),
];

/// The dispatch cases whose program completes.
const DISPATCH_OK: [&str; 13] = [
    "540-unrelated-forward",
    "550-reflect-after-refusal",
    "560-subclass-reflected",
    "570-subclass-reflected-refuses",
    "580-same-type-refuses",
    "590-both-refuse",
    "600-method-raises",
    "640-left-failure-skips-right",
    "650-evaluation-order-sub",
    "660-evaluation-order-div",
    "670-runtime-left-values",
    "690-method-raises-with-reflected",
    "700-text-left-operand",
];
/// The dispatch cases whose program ends in an uncaught Python error.
const DISPATCH_UNCAUGHT: [(&str, &str, u8); 4] = [
    ("610-uncaught-type-error", "TypeError", 3),
    ("620-uncaught-method-raise", "ValueError", 5),
    ("630-nested-left-fails-first", "TypeError", 3),
    ("680-shifted-positions", "TypeError", 3),
];

fn fence<'a>(section: &'a str, language: &str) -> &'a str {
    let marker = format!("```{language}\n");
    let (_, body) = section.split_once(&marker).expect("opening fence");
    body.split_once("```").expect("closing fence").0
}

/// One case's author source and its probe oracle (the `### Probe av`
/// section, which for the dispatch cases is lane-neutral).
fn case_of(name: &str) -> (&'static str, &'static str) {
    let heading = format!("\n## Case: {name}\n");
    let (_, tail) = CORPUS.split_once(&heading).expect("named case");
    let case = tail.split("\n## Case: ").next().expect("case body");
    let source = fence(case, "auto");
    let (_, probe) = case.split_once("### Probe av\n").expect("the probe oracle");
    (
        source,
        probe.split_once("\n### ").map(|(p, _)| p).unwrap_or(probe),
    )
}

fn field<'a>(probe: &'a str, key: &str) -> Option<&'a str> {
    probe
        .lines()
        .find_map(|line| line.strip_prefix(key).map(|rest| rest.trim()))
        .map(|value| value.trim_matches('"'))
}

fn oracle_lines(probe: &str) -> Vec<&str> {
    fence(probe, "text").lines().collect()
}

fn declared_python() -> std::ffi::OsString {
    std::env::var_os("A2PY_PYTHON").unwrap_or_else(|| "python".into())
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec())
        .expect("utf-8")
        .replace("\r\n", "\n")
}

fn compile(source: &str) -> ace_core::verify::CheckedModule {
    let contract = py_declaration_contract().expect("declaration contract");
    let caps = vec![SOURCE_CAP.to_string(), RESOURCE_CAP.to_string()];
    ace_core::source::compile_language_source_with_foreign(source, "main.as", &caps, &contract)
        .unwrap_or_else(|d| panic!("compile: {d:?}"))
        .checked
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("p1137_a2py_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Lower one source to a native Python fileset in `dir`, with the fixture
/// module beside the entry; a target refusal is returned, never worked around.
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
        input_hash: "p1137",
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
    if source.contains("use.py pyops_1137:") {
        std::fs::copy(Path::new(FIXTURES).join(MODULE), dir.join(MODULE)).unwrap();
    }
    Ok(())
}

/// Every Python text the target GENERATED, joined (the copied fixture module
/// is not the target's output and is skipped).
fn generated_text(dir: &Path) -> String {
    let mut texts: Vec<(String, String)> = std::fs::read_dir(dir)
        .expect("the fileset")
        .map(|entry| {
            let path = entry.expect("file").path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            (name, text)
        })
        .filter(|(name, _)| name != MODULE)
        .collect();
    texts.sort();
    texts
        .into_iter()
        .map(|(name, text)| format!("# ---- {name}\n{text}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// One run of the generated program under the declared interpreter.
struct Run {
    code: Option<i32>,
    stdout: String,
    stderr: String,
    /// The error observation the runtime wrote (`ACE_A2PY_ERROR_OBSERVATION`).
    observation: Option<serde_json::Value>,
}

fn run_source(name: &str, source: &str) -> Run {
    let dir = scratch(name);
    emit(&dir, source).unwrap_or_else(|e| panic!("{name}: {e:?}"));
    let trace = dir.join("error.json");
    let output = Command::new(declared_python())
        .args(["-I", "-B", "a2x_main.py"])
        .current_dir(&dir)
        .env("ACE_A2PY_ERROR_OBSERVATION", &trace)
        .output()
        .expect("run the generated program");
    let observation = std::fs::read(&trace)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok());
    let _ = std::fs::remove_dir_all(&dir);
    Run {
        code: output.status.code(),
        stdout: text(&output.stdout),
        stderr: text(&output.stderr),
        observation,
    }
}

/// The reference's stdout, run by the declared interpreter with no compiler
/// output in sight. The torch reference reads the library from the user
/// site, so it runs with `-P -B` instead of the full isolation of `-I`.
fn reference(script: &str, case: Option<&str>) -> String {
    let mut command = Command::new(declared_python());
    let flags: [&str; 2] = if script == "torch_ref.py" {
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

/// Two stdout blocks agree when every line is equal, or is the same number
/// in the two spellings (`105` / `105.0`).
fn agree(got: &[&str], want: &[&str]) -> bool {
    got.len() == want.len()
        && got.iter().zip(want).all(|(g, w)| {
            g == w || matches!((g.parse::<f64>(), w.parse::<f64>()), (Ok(a), Ok(b)) if a == b)
        })
}

/// The line that lowers the operation `member`.
fn line_of<'a>(lines: &[&'a str], member: &str) -> usize {
    lines
        .iter()
        .position(|line| line.contains("a2x_py_binop") && line.contains(&format!("\"{member}\"")))
        .unwrap_or_else(|| panic!("the `{member}` operation"))
}

fn source_of(name: &str) -> &'static str {
    let (source, _) = case_of(name);
    let (_, want) = SOURCE_SHA256
        .iter()
        .find(|(n, _)| *n == name)
        .expect("a pinned case");
    assert_eq!(
        sha256_hex(source.as_bytes()),
        *want,
        "{name}: author source changed"
    );
    source
}

/// The numbers one torch case's generated program prints: it returns 0 and
/// prints one number per line before the trailing `value:0`.
fn torch_numbers(name: &str) -> Vec<f64> {
    source_of(name);
    let (_, probe) = case_of(name);
    let run = run_source(name, source_of(name));
    assert_eq!(run.code, Some(0), "{name}: {}", run.stderr);
    let lines: Vec<&str> = run.stdout.lines().collect();
    assert_eq!(
        lines.last(),
        Some(&"value:0"),
        "{name}: the entry returns 0"
    );
    let numbers: Vec<f64> = lines[..lines.len() - 1]
        .iter()
        .map(|line| line.trim().parse().expect("the program prints numbers"))
        .collect();
    // the corpus oracle (the same lines the AV lane runs)
    let oracle: Vec<f64> = oracle_lines(probe)
        .iter()
        .map(|line| line.trim().parse().expect("the oracle holds numbers"))
        .collect();
    assert_eq!(numbers, oracle, "{name}: the corpus oracle");
    numbers
}

/// The independent PyTorch reference — one torch import — equals the two
/// corpus oracles, so each program below is compared with it through the
/// same numbers.
#[test]
fn torch_reference_agrees_with_the_corpus_oracles() {
    let want: Vec<f64> = reference("torch_ref.py", None)
        .lines()
        .map(|line| line.trim().parse().expect("the reference prints numbers"))
        .collect();
    let mut oracle: Vec<f64> = Vec::new();
    for name in ["520-torch-both-sides", "530-torch-runtime-left-values"] {
        let (_, probe) = case_of(name);
        let numbers: Vec<f64> = oracle_lines(probe)
            .iter()
            .map(|line| line.trim().parse().expect("the oracle holds numbers"))
            .collect();
        oracle.extend(numbers);
    }
    assert_eq!(want, oracle, "the reference equals the corpus oracles");
}

/// V-01 (torch, A2PY): the same tensor on the right, then on the left, of
/// each of the four operators.
#[test]
fn native_python_torch_both_sides() {
    assert_eq!(
        torch_numbers("520-torch-both-sides"),
        vec![6.0, -6.0, 4.0, 0.25, 10.0, 16.0]
    );
}

/// V-01 (torch, A2PY): a runtime `int`, `f32` and `f64` on the left of a
/// tensor.
#[test]
fn native_python_torch_runtime_left_values() {
    assert_eq!(
        torch_numbers("530-torch-runtime-left-values"),
        vec![6.0, 4.0, 16.0]
    );
}

/// V-01/V-02/V-04 (dispatch, A2PY): every completed program equals the
/// corpus oracle AND the independent reference — the directed results and
/// the recorded method events.
#[test]
fn native_python_dispatch_cases_match_the_oracle_and_the_reference() {
    for name in DISPATCH_OK {
        let (source, probe) = case_of(name);
        source_of(name);
        let run = run_source(name, source);
        assert_eq!(run.code, Some(0), "{name}: {}", run.stderr);
        let lines: Vec<&str> = run.stdout.lines().collect();
        assert_eq!(lines.last(), Some(&"value:0"), "{name}");
        let lines = &lines[..lines.len() - 1];
        assert!(
            agree(lines, &oracle_lines(probe)),
            "{name}: corpus oracle\n{lines:?}"
        );
        let reference_text = reference("reflected_ref.py", Some(name));
        let reference: Vec<&str> = reference_text.lines().collect();
        assert!(
            agree(lines, &reference),
            "{name}: the independent reference\n{lines:?}\n{reference:?}"
        );
    }
}

/// V-03 (caught, A2PY): the handler runs once, the program completes, and the
/// runtime's observation names the original Python class at the failing
/// operation — the inner one when a nested left operand fails first.
#[test]
fn native_python_caught_errors_are_handled_once() {
    for (name, class, kind) in [
        ("580-same-type-refuses", "TypeError", 3u8),
        ("590-both-refuse", "TypeError", 3),
        ("600-method-raises", "ValueError", 5),
        ("640-left-failure-skips-right", "TypeError", 3),
    ] {
        let (source, probe) = case_of(name);
        let run = run_source(name, source);
        assert_eq!(run.code, Some(0), "{name}: {}", run.stderr);
        let lines: Vec<&str> = run.stdout.lines().collect();
        assert!(
            agree(&lines[..lines.len() - 1], &oracle_lines(probe)),
            "{name}"
        );
        let observation = run
            .observation
            .unwrap_or_else(|| panic!("{name}: no observation"));
        assert_eq!(observation["name"], class, "{name}");
        assert_eq!(observation["kind"], format!("python.{kind}"), "{name}");
        assert_eq!(observation["escaped"], false, "{name}");
        assert_eq!(observation["handled"], 1, "{name}: handled once");
    }
}

/// V-03 (uncaught, A2PY): a non-zero exit, the real Python class in the
/// observation, and the SAME half-open UTF-8 range the AV lane reports —
/// the expression that actually failed.
#[test]
fn native_python_uncaught_errors_name_class_and_span() {
    for (name, class, kind) in DISPATCH_UNCAUGHT {
        let (source, probe) = case_of(name);
        let run = run_source(name, source);
        assert_ne!(run.code, Some(0), "{name} must not succeed");
        assert!(
            run.stdout.is_empty(),
            "{name}: no output is published: {}",
            run.stdout
        );
        assert!(
            run.stderr.contains(&format!("PyException {class}")),
            "{name}: {}",
            run.stderr
        );
        let observation = run
            .observation
            .unwrap_or_else(|| panic!("{name}: no observation"));
        assert_eq!(observation["name"], class, "{name}");
        assert_eq!(observation["kind"], format!("python.{kind}"), "{name}");
        assert_eq!(observation["escaped"], true, "{name}");
        assert_eq!(observation["handled"], 0, "{name}");
        let (start, end) = field(probe, "error-span:")
            .expect("error-span")
            .split_once("..")
            .expect("a half-open range");
        assert_eq!(
            observation["start"].as_u64(),
            Some(start.parse().expect("u64")),
            "{name}: the oracle span start"
        );
        assert_eq!(
            observation["end"].as_u64(),
            Some(end.parse().expect("u64")),
            "{name}: the oracle span end"
        );
        // the reference agrees on the class and on which methods ran
        let reference_text = reference("reflected_ref.py", Some(name));
        let reference: Vec<&str> = reference_text.lines().collect();
        assert_eq!(reference[0], class, "{name}: the independent reference");
    }
}

/// The shared fact names the left and the right slot explicitly — whatever
/// their value classes — and the lowering is the native infix expression in
/// that order: no swapped operands, no rewritten operator, no dunder name.
#[test]
fn the_fact_names_both_slots_and_the_lowering_is_the_native_infix() {
    // a runtime f64 on the left, a Python object on the right: subtraction
    // and true division are the operators a swap would silently "fix".
    let source = format!(
        "use.py pyops_1137: Right\n\nfn left() f64 {{\n    return 8.0d\n}}\n\nfn main() int {{\n    var b = Right(2)\n    var d = left() - b\n    var q = left() / b\n    print(d.to(float))\n    print(q.to(float))\n    return 0\n}}\n"
    );
    let checked = compile(&source);
    let plan = checked.py_ops().expect("the py lane records its plan");
    let bins: Vec<_> = plan.of_kind(PyOpKind::BinOp).collect();
    assert_eq!(bins.len(), 2, "one binary fact per operation");
    for fact in &bins {
        let member = fact.member.as_str();
        let lhs = fact.receiver().expect("the LEFT slot is the receiver role");
        let rhs = &fact.positionals()[0];
        assert_eq!(lhs.class, PyValClass::Float, "{member}: the left operand");
        assert_eq!(rhs.class, PyValClass::Object, "{member}: the right operand");
        assert!(
            lhs.span.0 < rhs.span.0,
            "{member}: left before right in source order"
        );
    }
    let dir = scratch("infix");
    emit(&dir, &source).expect("the source lowers");
    let generated = generated_text(&dir);
    let _ = std::fs::remove_dir_all(&dir);
    let lines: Vec<&str> = generated.lines().collect();
    for (member, expression) in [("sub", "left() - b"), ("truediv", "left() / b")] {
        let at = line_of(&lines, member);
        let line = lines[at];
        // the operation carries ITS OWN source range and the op word
        let start = source
            .as_bytes()
            .windows(expression.len())
            .position(|window| window == expression.as_bytes())
            .expect("the expression is in the source");
        let end = start + expression.len();
        assert!(
            line.contains(&format!(
                "a2x_py_op({start}, {end}, a2x_py_binop, \"{member}\", "
            )),
            "the operation names its own range and operator: {line}"
        );
        // the operands stand in source order: the Python object is the LAST
        // argument (the right slot) and the left one is the `left()` result
        let arguments: Vec<&str> = line.rsplit(", ").collect();
        assert_eq!(
            arguments[0].trim_end_matches(')'),
            "l1_b",
            "{member}: the right operand is the Python object"
        );
        let left = arguments[1];
        assert_ne!(left, "l1_b", "{member}: the operands are not swapped");
        let producer = lines[..at]
            .iter()
            .rev()
            .find(|line| line.trim_start().starts_with(&format!("{left} = ")))
            .unwrap_or_else(|| panic!("the left operand's producer:\n{generated}"));
        assert!(producer.contains("left"), "{member}: {producer}");
    }
    assert!(
        !generated.contains("__rsub") && !generated.contains("__sub"),
        "no dunder call is emitted:\n{generated}"
    );
    assert!(
        !generated.contains("__py_chunk_") && !generated.contains("p967.frame"),
        "the AV wire is never lowered:\n{generated}"
    );
}
