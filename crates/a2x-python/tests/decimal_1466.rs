//! PLAN-1466 (Design 84): A2PY (native Python) codegen and execution parity
//! for language-level arbitrary-precision `Decimal` (`BigDecimal`).

use ace_a2x_core::{Family, FilesetRequest, FragmentText, SemanticView, TargetProvider};
use ace_a2x_python::PythonTargetProvider;
use std::process::Command;

const DECIMAL_PARITY_SRC: &str = r#"
fn main() int {
    let a = 0.1m
    let b = 0.2m
    if a + b != 0.3m { return 1 }
    let big = 1234567890123456789012345678901234567890m + 1m
    if big.to_str() != "1234567890123456789012345678901234567891" { return 2 }
    let neg = -0.25m
    if (-neg) != 0.25m { return 3 }
    if (10.5m % 3m) != 1.5m { return 4 }
    let over_half = 2000001m.div_scale(4000000m, 0, DEC_ROUND_HALF_EVEN())
    if over_half != 1m { return 5 }
    let s2 = 2m.sqrt(25)
    if s2.to_fixed(15) != "1.414213562373095" { return 6 }
    let pi = Decimal.pi(25)
    if pi.to_fixed(15) != "3.141592653589793" { return 7 }
    return 0
}
"#;

#[test]
fn p1466_a2py_decimal_generates_and_runs_with_av_parity() {
    let checked = ace_core::source::compile_language_source(DECIMAL_PARITY_SRC, "p1466_a2py.as", &[])
        .unwrap_or_else(|ds| panic!("compile failed: {ds:?}"))
        .checked;
    let view = SemanticView::from_checked(&checked).expect("semantic view");
    let provider = PythonTargetProvider;
    provider.validate_view(&view).expect("validate_view");
    let runtime = provider.runtime_source(&view, Family::Collections).expect("runtime");
    let fns: Vec<&ace_a2x_core::FnFacts> = view
        .functions()
        .iter()
        .filter(|f| !ace_a2x_python::provider::is_py_lane_helper(f.name))
        .collect();
    let texts = provider
        .produce_fragments(&view, &fns, Family::Collections)
        .expect("produce_fragments");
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
    let fileset = provider
        .assemble_fileset(FilesetRequest {
            entry: "main",
            input_hash: "p1466",
            family: Family::Collections,
            fragments: &defs,
            view: Some(&view),
            runtime: &runtime,
            prelude_seed: None,
            origins: None,
            source_sha256: None,
        })
        .expect("assemble_fileset");

    let dir = std::env::temp_dir().join(format!("p1466_a2py_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (name, content) in &fileset.files {
        std::fs::write(dir.join(name), content).unwrap();
    }

    let python = std::env::var_os("A2PY_PYTHON").unwrap_or_else(|| "python3".into());
    let run = Command::new(python)
        .args(["-I", "-B", "a2x_main.py"])
        .current_dir(&dir)
        .output()
        .expect("invoke python3");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        run.status.success(),
        "python3 failed: status={:?} stdout={} stderr={}",
        run.status,
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    let stdout = String::from_utf8_lossy(&run.stdout);
    assert!(
        stdout.trim().ends_with("0") || stdout.trim().is_empty(),
        "unexpected a2py stdout: {stdout:?}"
    );
}
