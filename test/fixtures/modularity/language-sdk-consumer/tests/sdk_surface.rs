//! PLAN-814 V-01, migrated to the public ACE SDK. No UI dialect or CLI linkage.
use ace_av::console_host::{compile, ConsoleCapture};
use ace_av_core::{
    av::{CancelFlag, ExecLimits},
    contract::ExecOutcome,
};
use ace_core::source::parser::parse_program;
use auto_lang_ace_host::rust_transpile::{merge_fileset, transpile_scalar_source};

#[test]
fn core_program_runs_on_vm_with_output() {
    let program = compile(
        "fn add(a int, b int) int { return a + b }\nfn main() void { print(add(2, 40)) }",
        "d_main",
    )
    .unwrap();
    let mut cap = ConsoleCapture::default();
    let (out, _) = program
        .run(
            &["console.stdout".into()],
            &ExecLimits::default(),
            &CancelFlag::new(false),
            &mut cap,
        )
        .unwrap();
    assert!(matches!(out, ExecOutcome::Success { .. }), "{out:?}");
    assert_eq!(cap.stdout, b"42\n");
}

#[test]
fn manual_vm_bytecode_pipeline_is_public() {
    let checked = ace_core::source::compile_host_console_source(
        "fn main() void { print(6 * 7) }",
        "probe.at",
        &[],
    )
    .unwrap();
    let mir = ace_lowering::lower_checked_owned(&checked.checked, "d_main", 1).unwrap();
    let bytes = ace_av_core::encode_abc(&mir).unwrap().to_flat();
    let loaded = ace_av_core::verify_abc_bytes(&bytes, &mir.owner).unwrap();
    let mut cap = ConsoleCapture::default();
    let (out, _) = ace_av_core::av::execute_console(
        &loaded,
        &ExecLimits::default(),
        &CancelFlag::new(false),
        &["console.stdout".into()],
        &mut cap,
    )
    .unwrap();
    assert!(matches!(out, ExecOutcome::Success { .. }), "{out:?}");
    assert_eq!(cap.stdout, b"42\n");
}

#[test]
fn trans_rust_exit_produces_source() {
    let dir = tempfile::tempdir().unwrap();
    let at = dir.path().join("probe.at");
    std::fs::write(&at, "fn main() { print(\"sdk-trans\") }\n").unwrap();
    let files =
        transpile_scalar_source(&std::fs::read_to_string(&at).unwrap(), "probe", "main").unwrap();
    let generated = merge_fileset(&files).unwrap();
    assert!(generated.contains("fn main") && generated.contains("sdk-trans"));
}

#[test]
fn ui_grammar_explicitly_refused() {
    let err = parse_program("msg M { A }").expect_err("pure SDK must refuse UI grammar");
    assert!(!err.message.is_empty());
}

#[test]
fn core_session_parses_plain_program() {
    let ast = parse_program("fn main() int { var x int = 1; return x }\n").unwrap();
    assert!(!ast.items.is_empty());
}
