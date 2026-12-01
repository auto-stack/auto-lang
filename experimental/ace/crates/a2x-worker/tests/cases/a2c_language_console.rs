use std::{fs, path::Path, process::Command};

fn emit(
    source: &str,
    grants: &[&str],
    root: &Path,
) -> (std::process::ExitStatus, serde_json::Value) {
    let path = root.join("probe.at");
    fs::write(&path, source).unwrap();
    let mut caps = vec!["ac.source.language.av/v1"];
    caps.extend_from_slice(grants);
    let request = serde_json::json!({
        "op": "daily-emit-c",
        "profile": "language",
        "entry": "main",
        "caps": caps,
        "source_path": path,
        "out_dir": root.join("generated"),
    });
    let output = Command::new(env!("CARGO_BIN_EXE_a2x-worker"))
        .arg(request.to_string())
        .output()
        .unwrap();
    assert!(output.stderr.is_empty(), "{:?}", output.stderr);
    (
        output.status,
        serde_json::from_slice(&output.stdout).unwrap(),
    )
}

#[test]
fn emits_console_calls_from_checked_language_and_binds_the_fileset() {
    let root = tempfile::tempdir().unwrap();
    let source = r#"fn write_message(message str) void {
    print(message)
}
fn main() void {
    write_message("你好\0!")
    eprint(false)
}
"#;
    let (status, receipt) = emit(source, &["console.stdout", "console.stderr"], root.path());
    assert!(status.success(), "{receipt}");
    assert_eq!(receipt["recipe"], "ac-a2c/hir-language-console-emit-v1");
    assert_eq!(receipt["spawned_cl"], 0);
    let generated = root.path().join("generated");
    let manifest = fs::read(generated.join("manifest.json")).unwrap();
    let identity: serde_json::Value = serde_json::from_slice(&manifest).unwrap();
    assert_eq!(identity["schema"], "auto.a2x.c.language-console.fileset/1");
    assert_eq!(
        identity["source_sha256"],
        ace_a2x_core::sha256::sha256_hex(source.as_bytes())
    );
    assert_eq!(
        receipt["manifest_sha256"],
        ace_a2x_core::sha256::sha256_hex(&manifest)
    );
    let program = fs::read_to_string(generated.join("generated.c")).unwrap();
    assert!(program.contains("a2x_console_text(stdout, "), "{program}");
    assert!(program.contains("a2x_console_bool(stderr, "), "{program}");
    assert!(
        program.contains(r"\344\275\240\345\245\275\000!"),
        "{program}"
    );
    let main = fs::read_to_string(generated.join("main.c")).unwrap();
    assert!(main.contains("#ifdef _WIN32\n#include <fcntl.h>\n#include <io.h>\n#endif"));
    assert!(main.contains("return outcome.value;"));
}

#[test]
fn missing_console_grant_rejects_checked_calls_before_writing() {
    let root = tempfile::tempdir().unwrap();
    let (status, receipt) = emit(
        "fn main() void { eprint(\"needs stderr\") }",
        &["console.stdout"],
        root.path(),
    );
    assert!(!status.success(), "{receipt}");
    assert_eq!(receipt["stage"], "lowering");
    let detail = receipt["detail"].as_str().unwrap();
    assert!(detail.contains("host.unauthorized"), "{receipt}");
    assert!(detail.contains("console.stderr"), "{receipt}");
    assert!(!root.path().join("generated").exists());
}
