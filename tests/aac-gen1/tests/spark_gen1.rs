//! Explicit Gen1 -> ABC -> Spark service -> freestanding ELF integration.
#![cfg(all(target_os = "linux", target_arch = "aarch64", target_env = "gnu"))]

use ace_aac_gen1_conformance as gen1;
use auto_tool_execution::{
    run_bounded, BoundedPolicy, ExecutionSpec, ExitKind, StdioPolicy, TreeScope,
};
use serde_json::{json, Value};
use std::{fs, path::Path, time::Duration};

fn request(root: &Path, program: &str, provider: Option<&str>) -> Value {
    let worker = gen1::prepared_worker().unwrap();
    let prep = worker.parent().unwrap();
    let source = root.join("源.at");
    fs::write(&source, program).unwrap();
    let mut input = json!({"schema":"gen1worker/1","nonce":"d4","prep_dir":prep,
        "source_path":source,"budget_ms":5000,"observe":["channel"]});
    if let Some(kind) = provider {
        input["foreign"] = json!({"kind":kind,"provider":"missing","artifact_root":root});
    }
    let mut spec = ExecutionSpec::new([worker.as_os_str()]);
    spec.tree_scope = TreeScope::ProcessTree;
    spec.env.push(("TMPDIR".into(), root.as_os_str().into()));
    spec.stdin = StdioPolicy::Piped;
    spec.stdin_data = Some(format!("{input}\n").into_bytes());
    let output = run_bounded(
        &spec,
        &BoundedPolicy {
            exec_deadline: Duration::from_secs(6),
            cleanup_deadline: Duration::from_secs(1),
            stdout_cap: Some(65536),
            stderr_cap: Some(65536),
        },
    )
    .unwrap();
    assert_eq!(output.kind, ExitKind::Success);
    let response: Value = serde_json::from_slice(&output.stdout.unwrap()).unwrap();
    assert_eq!(response["nonce"], "d4");
    assert_eq!(response["schema"], "gen1worker/1");
    assert_eq!(
        fs::read_dir(root).unwrap().count(),
        1,
        "worker leaked a workspace"
    );
    let outcome = response["outcome"].clone();
    if outcome["kind"] == "exit" {
        let e = &outcome["evidence"];
        for (field, path) in [
            ("source_blake3", source),
            ("compiler_blake3", gen1::prepared_compile().unwrap().into()),
            ("bridge_blake3", gen1::prepared_bridge().unwrap().into()),
        ] {
            assert_eq!(
                e[field],
                blake3::hash(&fs::read(path).unwrap()).to_hex().as_str()
            );
        }
        assert_eq!(e["target"], "aarch64-unknown-linux-gnu");
        assert_eq!(e["runtime"], "none");
        assert_eq!(outcome["channel"]["payload"], outcome["code"]);
        assert_eq!(outcome["stdout"], json!([]));
        assert_eq!(outcome["stderr"], json!([]));
        for field in [
            "abc_blake3",
            "object_bundle_blake3",
            "executable_blake3",
            "link_receipt_blake3",
        ] {
            blake3::Hash::from_hex(e[field].as_str().unwrap()).unwrap();
        }
    }
    outcome
}

#[test]
fn compiler_output_changes_and_survives_refusal() {
    let dir = gen1::scratch("spark-scalar");
    let good = "fn main() int { return 2 + 3 * 4 }\n";
    let first = request(&dir, good, None);
    assert_eq!(first["code"], 14, "{first}");
    let bad = request(&dir, "fn main() int { return missing_name }\n", None);
    assert_eq!(bad["kind"], "refused", "{bad}");
    assert!(bad["report_head"]
        .as_str()
        .unwrap()
        .starts_with("ERROR bind.unresolved"));
    let wide = request(&dir, "fn main() int { return 257 }\n", None);
    assert_eq!(wide["code"], 257, "{wide}");
    for field in ["abc_blake3", "object_bundle_blake3", "executable_blake3"] {
        assert_ne!(first["evidence"][field], wide["evidence"][field]);
    }
    let again = request(&dir, good, None);
    assert_eq!(again["code"], 14, "{again}");
    assert_eq!(
        again["evidence"]["abc_blake3"],
        first["evidence"]["abc_blake3"]
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn provider_refusals_do_not_poison_a_plain_request() {
    let dir = gen1::scratch("spark-provider");
    let src = "fn main() int { return 70 }\n";
    for (kind, expected) in [
        ("c", "gen1.foreign"),
        ("python", "gen1.scope.foreign-python"),
    ] {
        let refused = request(&dir, src, Some(kind));
        assert_eq!(refused["code"], expected, "{refused}");
    }
    let accepted = request(&dir, src, None);
    assert_eq!(accepted["code"], 70, "{accepted}");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn trap_and_unsupported_service_recover_without_fallback() {
    let dir = gen1::scratch("spark-refusal");
    let trap = request(&dir, "fn main() int { return 42 / 0 }\n", None);
    assert_eq!(trap["code"], "gen1.trap");
    assert_eq!(trap["detail"], "mn.trap.div-zero");
    let denied = request(
        &dir,
        "fn main() int { let xs = List<int>.new(); xs.push(2); return xs.get(0) }\n",
        None,
    );
    assert_eq!(denied["code"], "gen1.bridge");
    assert!(denied["detail"]
        .as_str()
        .unwrap()
        .contains("NativeCollections"));
    let accepted = request(&dir, "fn main() int { return 21 * 2 }\n", None);
    assert_eq!(accepted["code"], 42);
    fs::remove_dir_all(dir).unwrap();
}
