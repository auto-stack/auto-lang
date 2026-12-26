//! Explicit Gen1 -> ABC -> Spark service -> freestanding ELF integration.
#![cfg(all(target_os = "linux", target_arch = "aarch64", target_env = "gnu"))]

use ace_aac_gen1_conformance as gen1;
use ace_av_core::contract::{ExecOutcome, Value as AvValue};
use ace_av_core::mir::OwnerScope;
use auto_tool_execution::{
    run_bounded, BoundedPolicy, ExecutionSpec, ExitKind, StdioPolicy, TreeScope,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::{fs, path::Path, time::Duration};

fn run_abc_i32(bytes: &[u8]) -> i32 {
    let decoded = ace_av_core::decode_abc(bytes).expect("decode ABC");
    let schema = match decoded.module.profile.as_str() {
        ace_av_core::contract::AV_DATA_PROFILE => ace_av_core::contract::MIR_DATA_SCHEMA,
        ace_av_core::contract::AV_OWNED_PROFILE => ace_av_core::contract::MIR_OWNED_SCHEMA,
        ace_av_core::contract::AV_COLLECTIONS_PROFILE => {
            ace_av_core::contract::MIR_COLLECTIONS_SCHEMA
        }
        ace_av_core::contract::AV_CLOSURES_PROFILE => ace_av_core::contract::MIR_CLOSURES_SCHEMA,
        other => panic!("unexpected ABC profile: {other}"),
    };
    let loaded = ace_av_core::verify_abc(
        decoded,
        &OwnerScope {
            schema: schema.into(),
            module: "app.main".into(),
        },
    )
    .expect("verify_abc");
    let (outcome, _trace) = ace_av_core::execute(&loaded, &Default::default(), &Default::default());
    match outcome {
        ExecOutcome::Success {
            value: AvValue::I32(v),
            ..
        } => v,
        other => panic!("expected I32 success, got {other:?}"),
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    format!("{:x}", h.finalize())
}

fn current_prep_root() -> std::path::PathBuf {
    let root = std::path::PathBuf::from(
        std::env::var_os("AAC1053_GEN1_DIR")
            .expect("AAC1053_GEN1_DIR must point to a prepared Gen1"),
    );
    assert!(root.is_absolute(), "AAC1053_GEN1_DIR must be absolute");
    root
}

fn manifest_mode(root: &Path) -> gen1::Gen1Mode {
    let text = fs::read_to_string(root.join(gen1::COMPILE_MANIFEST)).expect("read manifest");
    let parsed = gen1::preparation_cache::parse_compile_manifest(&text).expect("parse manifest");
    gen1::Gen1Mode::parse(parsed.mode.as_deref().expect("manifest mode")).expect("public mode")
}

fn compile_observation(
    exe: &Path,
    tag: &str,
    program: &str,
    non_semantic: BTreeMap<String, String>,
) -> gen1::mode_diff::CompileObservation {
    let root = gen1::scratch(&format!("mode-diff-{tag}"));
    let input = root.join("main.at");
    let output = root.join("report.txt");
    let abc_path = root.join("out.abc");
    fs::write(&input, program).unwrap();
    let (report, abc) = gen1::run_compile_case(exe, &input, &output, "mir", Some(&abc_path))
        .unwrap_or_else(|err| panic!("compile {tag}: {err}"));
    let executed = abc
        .as_ref()
        .map(|bytes| gen1::mode_diff::ExecutedOutcome::Value(run_abc_i32(bytes) as i64));
    let exit_channel = match &executed {
        Some(gen1::mode_diff::ExecutedOutcome::Value(v)) => Some(*v as i32),
        _ => None,
    };
    let observation = gen1::mode_diff::CompileObservation {
        positions: gen1::mode_diff::extract_positions(&report),
        report,
        abc,
        executed,
        exit_channel,
        non_semantic,
    };
    let _ = fs::remove_dir_all(root);
    observation
}

#[test]
fn same_source_cross_mode_diff_and_43_limits() {
    let current_root = current_prep_root();
    let current_mode = manifest_mode(&current_root);
    let sibling_mode = match current_mode {
        gen1::Gen1Mode::Debug => gen1::Gen1Mode::Release,
        gen1::Gen1Mode::Release => gen1::Gen1Mode::Debug,
    };
    let sibling_root = current_root
        .parent()
        .expect("prepared root parent")
        .join(sibling_mode.as_str());
    assert!(
        sibling_root.join(gen1::COMPILE_MANIFEST).is_file(),
        "missing sibling preparation {} for cross-mode comparison (not skipped)",
        sibling_root.display()
    );
    assert_eq!(manifest_mode(&sibling_root), sibling_mode);
    let current_exe = gen1::admit_compile_from_with_mode(&current_root, Some(current_mode))
        .expect("admit current compiler");
    let sibling_exe = gen1::admit_compile_from_with_mode(&sibling_root, Some(sibling_mode))
        .expect("admit sibling compiler");

    let cases = [
        (
            "14",
            "fn main() int { return 2 + 3 * 4 }\n",
            Some(14i32),
            "862944cb1d884015e40603b4a0263e493196c6ccdfc3218e054942a623be0e57",
        ),
        (
            "257",
            "fn main() int { return 257 }\n",
            Some(257i32),
            "1f922985464257d6397dfcce5c6f441c302e6b1471b70e2cf1877a07117f4a14",
        ),
        (
            "43",
            "fn main() int { return 81 - 38 }\n",
            Some(43i32),
            "a299d41821d638911846d958d801b81dcd5947ad86ba89e5b3a4b89309926532",
        ),
        (
            "missing",
            "fn main() int { return missing_name }\n",
            None,
            "",
        ),
    ];
    let mut first_failure: Option<String> = None;
    for (tag, program, expected_value, expected_sha) in cases {
        let mut left_meta = BTreeMap::new();
        left_meta.insert("host_path".to_owned(), current_exe.display().to_string());
        left_meta.insert(
            "preparation_key".to_owned(),
            current_mode.as_str().to_owned(),
        );
        let left = compile_observation(&current_exe, tag, program, left_meta);
        let mut right_meta = BTreeMap::new();
        right_meta.insert("host_path".to_owned(), sibling_exe.display().to_string());
        right_meta.insert(
            "preparation_key".to_owned(),
            sibling_mode.as_str().to_owned(),
        );
        let right =
            compile_observation(&sibling_exe, &format!("{tag}-sibling"), program, right_meta);
        if let Err(findings) = gen1::mode_diff::compare_compile_observations(&left, &right) {
            first_failure.get_or_insert_with(|| format!("{tag}: {findings:?}"));
            continue;
        }
        match expected_value {
            Some(value) => {
                assert!(
                    left.report.starts_with("MIR aac.base-mir/1 "),
                    "{tag}: {}",
                    left.report
                );
                let abc = left.abc.as_ref().expect("ABC for accepted program");
                assert_eq!(
                    left.report.trim_end(),
                    format!("{}{}", "MIR aac.base-mir/1 ", abc.len()),
                    "{tag}: report length must match ABC"
                );
                assert_eq!(
                    sha256_hex(abc),
                    expected_sha,
                    "{tag}: fixed-input ABC digest"
                );
                assert_eq!(
                    left.executed,
                    Some(gen1::mode_diff::ExecutedOutcome::Value(value as i64))
                );
                assert_eq!(left.exit_channel, Some(value));
                assert_eq!(run_abc_i32(abc), value, "{tag}: independent AV execution");
            }
            None => {
                assert_eq!(left.report.trim_end(), "ERROR bind.unresolved 0 23..35");
                assert!(left.abc.is_none(), "refused input must produce no ABC");
                assert_eq!(left.positions, vec![(23, 35)]);
            }
        }
    }
    assert!(
        first_failure.is_none(),
        "same-source semantic difference detected: {first_failure:?}"
    );

    // Mutation controls on the comparator using the real 14 observation:
    // one shifted position, wrong ABC and wrong result must each be reported.
    let mut meta = BTreeMap::new();
    meta.insert("host_path".to_owned(), "x".to_owned());
    let base = compile_observation(
        &current_exe,
        "mutation-base",
        "fn main() int { return 14 }\n",
        meta,
    );
    let mut shifted = base.clone();
    shifted.positions = vec![(1, 2)];
    assert!(
        gen1::mode_diff::compare_compile_observations(&base, &shifted)
            .unwrap_err()
            .iter()
            .any(|f| f.field == "positions")
    );
    let mut wrong_abc = base.clone();
    let mut bytes = base.abc.clone().unwrap();
    let last = bytes.len() - 1;
    bytes[last] ^= 0x40;
    wrong_abc.abc = Some(bytes);
    assert!(
        gen1::mode_diff::compare_compile_observations(&base, &wrong_abc)
            .unwrap_err()
            .iter()
            .any(|f| f.field == "abc")
    );
    let mut wrong_result = base.clone();
    wrong_result.executed = Some(gen1::mode_diff::ExecutedOutcome::Value(15));
    assert!(
        gen1::mode_diff::compare_compile_observations(&base, &wrong_result)
            .unwrap_err()
            .iter()
            .any(|f| f.field == "executed")
    );
}

fn worker_request_with_prep(
    worker: &Path,
    prep: &Path,
    root: &Path,
    program: &str,
    mode: Option<&str>,
) -> Value {
    let source = root.join("源.at");
    fs::write(&source, program).unwrap();
    let mut input = json!({"schema":"gen1worker/1","nonce":"d4","prep_dir":prep,
        "source_path":source,"budget_ms":5000,"observe":["channel"]});
    if let Some(mode) = mode {
        input["mode"] = json!(mode);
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
    response
}

#[test]
fn wrong_artifacts_are_rejected_at_consumer_and_worker_boundaries_with_recovery() {
    let original = current_prep_root();
    let mode = manifest_mode(&original);
    let other = match mode {
        gen1::Gen1Mode::Debug => gen1::Gen1Mode::Release,
        gen1::Gen1Mode::Release => gen1::Gen1Mode::Debug,
    };
    let scratch = gen1::scratch("wrong-artifact");
    let tampered = scratch.join("prepared");
    fs::create_dir_all(&tampered).unwrap();
    for name in [
        gen1::COMPILE_EXE,
        gen1::COMPILE_MANIFEST,
        gen1::RECEIPT_FILE,
        gen1::TOOLS_MANIFEST,
        gen1::BRIDGE_EXE,
        gen1::WORKER_EXE,
    ] {
        fs::copy(original.join(name), tampered.join(name)).expect("copy prepared file");
    }
    let original_manifest = fs::read_to_string(tampered.join(gen1::COMPILE_MANIFEST)).unwrap();
    let original_receipt = fs::read_to_string(tampered.join(gen1::RECEIPT_FILE)).unwrap();
    let original_tools = fs::read_to_string(tampered.join(gen1::TOOLS_MANIFEST)).unwrap();
    let replace_field = |text: &str, field: &str, value: &str| -> String {
        let mut out = Vec::new();
        let mut changed = false;
        for line in text.lines() {
            if line.starts_with(field) && line.contains('=') {
                out.push(format!("{field}={value}"));
                changed = true;
            } else {
                out.push(line.to_owned());
            }
        }
        assert!(changed, "field {field} not found");
        out.join("\n") + "\n"
    };
    let mut first_failures = Vec::new();
    let mut expect_refusal = |label: &str, needle: &str| {
        let err = gen1::admit_compile_from_with_mode(&tampered, None)
            .expect_err(&format!("{label} must be refused"));
        assert!(
            err.contains(needle),
            "{label}: expected `{needle}` in {err}"
        );
        first_failures.push(format!("{label}: {err}"));
    };
    // 1. Mode swapped on the manifest only.
    fs::write(
        tampered.join(gen1::COMPILE_MANIFEST),
        replace_field(&original_manifest, "mode", other.as_str()),
    )
    .unwrap();
    expect_refusal("single mode swap", "does not match");
    // A worker started against the wrong-mode preparation must refuse before
    // compiling (no ABC/executable published, workspace cleaned).
    let worker_root = gen1::scratch("wrong-mode-worker");
    let worker_response = worker_request_with_prep(
        gen1::prepared_worker().expect("prepared worker"),
        &tampered,
        &worker_root,
        "fn main() int { return 99 }\n",
        Some(mode.as_str()),
    );
    assert_eq!(
        worker_response["outcome"]["kind"], "failure",
        "{worker_response}"
    );
    assert_eq!(
        worker_response["outcome"]["code"], "gen1.preparation",
        "{worker_response}"
    );
    assert!(
        worker_response["outcome"]["detail"]
            .as_str()
            .unwrap()
            .contains("does not match expected")
            || worker_response["outcome"]["detail"]
                .as_str()
                .unwrap()
                .contains("compile_path"),
        "{worker_response}"
    );
    assert_eq!(
        fs::read_dir(&worker_root).unwrap().count(),
        1,
        "worker leaked a workspace on refusal"
    );
    fs::write(tampered.join(gen1::COMPILE_MANIFEST), &original_manifest).unwrap();
    let _ = fs::remove_dir_all(&worker_root);
    // 2. Compiler digest tampered on the manifest only.
    let mut lines: Vec<String> = original_manifest.lines().map(str::to_owned).collect();
    lines[1] = "0".repeat(64);
    fs::write(
        tampered.join(gen1::COMPILE_MANIFEST),
        lines.join("\n") + "\n",
    )
    .unwrap();
    expect_refusal("manifest digest tamper", "digest differs");
    // 3. Runtime identity tampered while every other field is valid.
    let mut runtime_lines: Vec<String> = original_manifest.lines().map(str::to_owned).collect();
    runtime_lines[2] = "runtime-other".to_owned();
    fs::write(
        tampered.join(gen1::COMPILE_MANIFEST),
        runtime_lines.join("\n") + "\n",
    )
    .unwrap();
    expect_refusal("runtime identity tamper", "runtime_identity");
    // 4. Old two-line manifest cannot stand in for a mode.
    fs::write(
        tampered.join(gen1::COMPILE_MANIFEST),
        format!(
            "{}\n{}\n",
            lines[0],
            original_manifest.lines().nth(1).unwrap()
        ),
    )
    .unwrap();
    expect_refusal("old manifest", "unsupported Gen1 manifest format");
    fs::write(tampered.join(gen1::COMPILE_MANIFEST), &original_manifest).unwrap();
    // 5. Receipt mode mixup.
    let mut receipt: Value = serde_json::from_str(&original_receipt).unwrap();
    receipt["mode"] = json!(other.as_str());
    fs::write(
        tampered.join(gen1::RECEIPT_FILE),
        serde_json::to_vec_pretty(&receipt).unwrap(),
    )
    .unwrap();
    expect_refusal("receipt mode mixup", "receipt mode");
    fs::write(tampered.join(gen1::RECEIPT_FILE), &original_receipt).unwrap();
    // 6. Worker digest tampered while other summaries stay valid.
    let mut tools: Vec<String> = original_tools.lines().map(str::to_owned).collect();
    tools[4] = "f".repeat(64);
    fs::write(tampered.join(gen1::TOOLS_MANIFEST), tools.join("\n") + "\n").unwrap();
    expect_refusal("worker digest tamper", "worker executable digest");
    fs::write(tampered.join(gen1::TOOLS_MANIFEST), &original_tools).unwrap();
    // 7. Explicit selection of the previous good combination succeeds and is
    // not overwritten by any fallback result; the original failures stay
    // recorded above.
    assert!(!first_failures.is_empty());
    eprintln!("first rejected artifact: {}", first_failures[0]);
    gen1::admit_compile_from_with_mode(&original, Some(mode))
        .expect("previous good still admitted");
    let good_root = gen1::scratch("recovery-good");
    let recovered = request(&good_root, "fn main() int { return 42 }\n", None);
    assert_eq!(recovered["code"], 42, "{recovered}");
    assert_eq!(recovered["evidence"]["preparation_mode"], mode.as_str());
    let _ = fs::remove_dir_all(&good_root);
    let _ = fs::remove_dir_all(&scratch);
}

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
        assert!(
            matches!(e["runtime"].as_str(), Some("none" | "text" | "collections")),
            "unexpected runtime in evidence: {e}"
        );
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
    assert_eq!(trap["kind"], "exit", "{trap}");
    assert_eq!(trap["code"], 70, "{trap}");
    assert_eq!(
        trap["evidence"]["scalar_trap"]["native_reason"], "mn.trap.div-zero",
        "{trap}"
    );
    let coll = request(
        &dir,
        "fn main() int { let xs = List<int>.new(); xs.push(2); return xs.get(0) }\n",
        None,
    );
    if std::env::var_os("ACE_AAC_COLLECTIONS_LIB").is_some() {
        assert_eq!(coll["kind"], "exit", "{coll}");
        assert_eq!(coll["code"], 2, "{coll}");
        assert_eq!(coll["evidence"]["runtime"], "collections", "{coll}");
    } else {
        assert_eq!(coll["kind"], "failure", "{coll}");
        assert_eq!(coll["code"], "gen1.link", "{coll}");
        assert!(
            coll["detail"]
                .as_str()
                .unwrap()
                .contains("ACE_AAC_COLLECTIONS_LIB"),
            "{coll}"
        );
    }
    let accepted = request(&dir, "fn main() int { return 21 * 2 }\n", None);
    assert_eq!(accepted["code"], 42);
    assert_eq!(accepted["evidence"]["runtime"], "none");
    fs::remove_dir_all(dir).unwrap();
}
