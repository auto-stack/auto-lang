//! PLAN-1466 (Design 84): A2R (native Rust) compilation and execution parity
//! for language-level arbitrary-precision `Decimal` (`BigDecimal`).

use ace_a2x_core::SemanticView;
use ace_a2x_rust::{
    assemble_language_file_set, canonical_execution_config, lower_language_program,
};
use ace_core::source::compile_language_source;
use std::process::Command;

const LANG_CAP: &str = "ac.source.language.av/v1";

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
fn p1466_a2r_decimal_compiles_and_runs_with_av_parity() {
    let compiled = compile_language_source(
        DECIMAL_PARITY_SRC,
        "p1466_a2r.at",
        &[LANG_CAP.to_string()],
    )
    .unwrap_or_else(|ds| panic!("compile failed: {ds:?}"));
    let checked = Box::leak(Box::new(compiled.checked));
    let view = SemanticView::from_checked(checked).expect("semantic view");
    let prog = lower_language_program(&view, "main").expect("a2r lower");
    let cfg = canonical_execution_config("p1466_decimal", 0, None, false, false);
    let fs = assemble_language_file_set(&view, &prog, "p1466", "sha", &cfg, "main");

    let dir = std::env::temp_dir().join(format!("p1466_a2r_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (name, content) in &fs.files {
        std::fs::write(dir.join(name), content).unwrap();
    }
    let exe = dir.join(if cfg!(windows) { "prog.exe" } else { "prog" });
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".to_string());
    let mut compiler = Command::new(&rustc);
    compiler
        .args(["--edition", "2021", "-A", "warnings", "-o"])
        .arg(&exe)
        .arg(dir.join("main.rs"));
    let build = ace_core::link::run_contained_output(&mut compiler).expect("invoke rustc");
    assert!(
        build.status.success(),
        "rustc failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&build.stdout),
        String::from_utf8_lossy(&build.stderr)
    );

    let run = Command::new(&exe).output().expect("run a2r binary");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        run.status.success(),
        "a2r binary failed: status={:?} stdout={} stderr={}",
        run.status,
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    let stdout = String::from_utf8_lossy(&run.stdout);
    assert!(
        stdout.trim().ends_with("0") || stdout.trim().is_empty(),
        "unexpected a2r stdout: {stdout:?}"
    );
}
