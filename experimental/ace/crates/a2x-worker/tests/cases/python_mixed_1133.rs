use std::process::Command;

use ace_a2x_core::sha256::sha256_hex;
use serde_json::{json, Value};

const CORPUS: &str = include_str!(
    "../../../../../../crates/auto-lang/test/cases/language/20_script/python-mixed.case.ad"
);

#[test]
fn rejects_the_shared_negative_cases_before_python_emission() {
    let corpus = CORPUS.replace("\r\n", "\n");
    let scratch = tempfile::tempdir().unwrap();
    let out_dir = scratch.path().join("generated");
    for (name, code, expression) in [
        ("450-object-local", "source.py-domain", "-o"),
        ("460-object-attribute", "source.py-domain", "-o.real"),
        ("470-object-call", "source.py-domain", "-sqrt(0.25d)"),
        ("480-object-chain", "source.py-domain", "-sqrt(0.25d)"),
        ("490-object-keyword", "source.py-domain", "-o.real"),
        (
            "500-list-wrong-pure",
            "source.type-mismatch",
            "(s Str) => s.len()",
        ),
        (
            "510-list-wrong-mixed",
            "source.type-mismatch",
            "(s Str) => s.len()",
        ),
    ] {
        let (_, section) = corpus
            .split_once(&format!("## Case: {name}\n"))
            .expect("shared case");
        let (_, source) = section.split_once("```auto\n").expect("Auto source fence");
        let (source, _) = source.split_once("```\n").expect("end of Auto source");
        let source_sha = sha256_hex(source.as_bytes());
        let request = json!({
            "op": "run-py",
            "recipe": "ac-a2py/hir-stdlib-run-v1",
            "profile": "python-script",
            "source_text": source,
            "logical_path": "main.as",
            "entry": "main",
            "caps": ["ac.source.language.av/v1", "foreign.scalar", "foreign.resource"],
            "out_dir": out_dir,
            "nonce": "python-mixed-1133",
        });
        let output = Command::new(env!("CARGO_BIN_EXE_a2x-worker"))
            .arg(request.to_string())
            .output()
            .expect("start prepared A2PY worker");
        assert_eq!(output.status.code(), Some(2), "{name}: {output:?}");
        assert!(!out_dir.exists(), "{name}: a rejected source emitted files");

        let response: Value = serde_json::from_slice(&output.stdout).expect("worker response");
        assert_eq!(response["status"], "error", "{name}: {response}");
        let diag = &response["diagnostics"];
        assert_eq!(diag["schema"], "a2x.source-diagnostic/1", "{name}");
        assert_eq!(diag["source_sha256"], source_sha, "{name}");
        assert_eq!(diag["source_len"], source.len(), "{name}");
        let primary = diag["primary"].as_u64().expect("primary cause") as usize;
        let cause = &diag["causes"][primary];
        assert_eq!(cause["stage"], "bind", "{name}: {cause}");
        assert_eq!(cause["code"], code, "{name}: {cause}");
        let start = source
            .find(expression)
            .expect("expected unary or callback span");
        assert_eq!(cause["span"]["start"], start, "{name}: {cause}");
        assert_eq!(
            cause["span"]["end"],
            start + expression.len(),
            "{name}: {cause}"
        );
    }
}
