//! PLAN-852 T-02: the ace-m1 BASE corpus — evidence-green subset of the M1
//! conformance denominator — executes end to end through the unified runner
//! (real mn/av worker processes, real legacy VM runs, typed trap/diagnostic
//! channels), plus the negative oracle: a wrong exit expectation must be RED.
//!
//! Difference rows (legacy engines that disagree with the frozen oracle, e.g.
//! B08/B11 shadowing/named-arg binding) are deliberately NOT green checks —
//! they live in `binding.tsv` until their owners resolve them; this suite
//! never silently absorbs a gap. a2r emit-snapshot checks for value cases
//! join in T-03 with their reviewed goldens (T-07/K04 parse rejections are
//! already here: error completions need no oracle sidecar).

use crate::test_cases::run_suite;
use auto_test_case::admission::Limits;
use auto_test_case::report::Status;
use std::path::{Path, PathBuf};

/// Serialize worker-spawning suites (worker identity caches are
/// process-global; mirrors the ac-mn/ac-av discipline).
static ACE_M1_CASE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn temp_root(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("atc-ace-m1-{}-{}", tag, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn stage_doc_base_corpus(cases_root: &Path, dst: &Path) {
    let doc_dir = dst.join("ace-m2/documents");
    std::fs::create_dir_all(&doc_dir).unwrap();
    std::fs::copy(
        cases_root.join("ace-document-base.suite.ad"),
        dst.join("ace-document-base.suite.ad"),
    )
    .unwrap();
    std::fs::copy(
        cases_root.join("ace-m2/documents/scalar.case.ad"),
        doc_dir.join("scalar.case.ad"),
    )
    .unwrap();
    std::fs::copy(
        cases_root.join("ace-m2/documents/composite.case.ad"),
        doc_dir.join("composite.case.ad"),
    )
    .unwrap();
    copy_tree(&cases_root.join("ace-m1"), &dst.join("ace-m1"));
}

const RETIRED_AVM_DETAIL: &str =
    "ace.avm/vm-retired: legacy AutoVM execution retired by PLAN-1317";
const RETIRED_A2R_DETAIL: &str =
    "ace.a2r/legacy-trans-retired: legacy Auto->Rust transpiler retired by PLAN-1317";

fn expected_retired_detail(adapter: &str, action: &str) -> Option<&'static str> {
    match (adapter, action) {
        ("avm", "run") => Some(RETIRED_AVM_DETAIL),
        ("a2r", "emit") => Some(RETIRED_A2R_DETAIL),
        _ => None,
    }
}

fn assert_retired_or_pass(r: &auto_test_case::report::CheckOutcome) -> Result<(), String> {
    if let Some(expected) = expected_retired_detail(&r.adapter, &r.action) {
        if r.status == Status::Error && r.detail.as_deref() == Some(expected) {
            return Ok(());
        }
    } else if r.status == Status::Pass {
        return Ok(());
    }
    Err(format!(
        "{}:{} ({}/{}) = {:?} | {:?} | mismatches: {:?}",
        r.case_id, r.check_id, r.adapter, r.action, r.status, r.detail, r.mismatches
    ))
}

/// The committed base corpus runs END TO END green for all live ACE engines:
/// 36 cases / 97 checks — 24 inline AutoDown document cases (10 scalar four-path
/// cases / 40 checks + 14 legacy composite cases / 28 checks, PLAN-1059) plus
/// 29 shared legacy M1 BASE checks via `fixture_root: "ace-m1"`. Retired
/// `avm` (29) and `a2r-snapshot` (26) checks must preserve their exact PLAN-1317
/// retirement errors while all 42 live ACE checks pass.
#[test]
fn ace_m1_base_suite_green() {
    let cases_dir = PathBuf::from(env!("AUTO_LANG_HOST_DIR")).join("test/cases");
    let root = temp_root("base");
    let out = root.join("out");
    let report = run_suite(
        &cases_dir.join("ace-document-base.suite.ad"),
        &out,
        &Limits::defaults(),
    )
    .expect("ace-document base suite runs");
    let failing: Vec<String> = report
        .results
        .iter()
        .filter_map(|r| assert_retired_or_pass(r).err())
        .collect();
    assert!(
        failing.is_empty(),
        "ace-document base suite has unexpected verdicts:\n{}",
        failing.join("\n")
    );
    assert_eq!(
        report
            .results
            .iter()
            .filter(|r| expected_retired_detail(&r.adapter, &r.action).is_none()
                && r.status == Status::Pass)
            .count(),
        42,
        "all 42 live ACE checks must pass"
    );
    assert_eq!(
        report
            .results
            .iter()
            .filter(|r| r.adapter == "avm" && r.status == Status::Error)
            .count(),
        29,
        "all 29 retired avm checks must report PLAN-1317 retirement"
    );
    assert_eq!(
        report
            .results
            .iter()
            .filter(|r| r.adapter == "a2r" && r.status == Status::Error)
            .count(),
        26,
        "all 26 retired a2r-snapshot checks must report PLAN-1317 retirement"
    );
    assert_eq!(
        report.results.len(),
        97,
        "base suite check count (incl. T-05 lifecycle)"
    );
    assert!(report.coverage_gaps.is_empty(), "no coverage gaps");
    // PLAN-1059 source/member gate: the composite wave's 28 checks and the
    // first wave's 40 scalar checks are executed from inline documents.
    let composite_ids = [
        "ace.m1.k01",
        "ace.m1.k03",
        "ace.m1.k06",
        "ace.m1.r02",
        "ace.m1.r05",
        "ace.m1.r06",
        "ace.m1.r08",
        "ace.m1.t05",
        "ace.m1.v01",
        "ace.m1.v02",
        "ace.m1.v04",
        "ace.m1.v05",
        "ace.m1.v06",
        "ace.m1.v07",
    ];
    for cid in composite_ids {
        for chk in ["autovm", "a2r-snapshot"] {
            assert!(
                report
                    .results
                    .iter()
                    .any(|r| r.case_id == cid && r.check_id == chk),
                "composite document check missing from BASE run: {cid}:{chk}"
            );
        }
    }
    for stem in [
        "b01", "b02", "b03", "b04", "b05", "b06", "b07", "b09", "b10", "b12",
    ] {
        let cid = format!("ace.m1.{stem}");
        for chk in ["ac-native", "av", "autovm", "a2r-snapshot"] {
            assert!(
                report
                    .results
                    .iter()
                    .any(|r| r.case_id == cid && r.check_id == chk),
                "scalar document check missing from BASE run: {cid}:{chk}"
            );
        }
    }
}

/// Negative oracle: mutating one frozen exit expectation (B01 14 -> 15) in the
/// inline scalar document must turn the gate RED — the suite is a real judge.
#[test]
fn ace_m1_base_negative_oracle_fails() {
    let cases_dir = PathBuf::from(env!("AUTO_LANG_HOST_DIR")).join("test/cases");
    let root = temp_root("neg");
    let corpus = root.join("corpus");
    stage_doc_base_corpus(&cases_dir, &corpus);
    let scalar = corpus.join("ace-m2/documents/scalar.case.ad");
    let text = std::fs::read_to_string(&scalar).unwrap();
    let needle =
        "### Probe ac-native\nrecipe: \"ac/mir-native-scalar-v1\"\nentry: \"d_main\"\nexit: 14";
    let replacement =
        "### Probe ac-native\nrecipe: \"ac/mir-native-scalar-v1\"\nentry: \"d_main\"\nexit: 15";
    let mutated = text.replacen(needle, replacement, 1);
    assert_ne!(mutated, text, "mutation must hit the B01 ac-native oracle");
    std::fs::write(&scalar, mutated).unwrap();
    let report = run_suite(
        &corpus.join("ace-document-base.suite.ad"),
        &root.join("out"),
        &Limits::defaults(),
    )
    .expect("mutated suite still runs");
    let b01_ac = report
        .results
        .iter()
        .find(|r| r.case_id == "ace.m1.b01" && r.check_id == "ac-native")
        .expect("B01 ac-native check present");
    assert_eq!(b01_ac.status, Status::Fail, "wrong exit must be RED");
    assert!(
        b01_ac.mismatches.iter().any(|m| m.observation == "exit"),
        "the failure must name the exit axis: {:?}",
        b01_ac.mismatches
    );
    // Every other live check stays green and retired legs keep exact PLAN-1317
    // retirement errors — the mutation is localized.
    let other_reds: Vec<String> = report
        .results
        .iter()
        .filter(|r| !(r.case_id == "ace.m1.b01" && r.check_id == "ac-native"))
        .filter_map(|r| assert_retired_or_pass(r).err())
        .collect();
    assert!(
        other_reds.is_empty(),
        "unexpected extra reds: {:?}",
        other_reds
    );
}

/// Golden-drift control (PLAN-852 G04 + PLAN-1057 + PLAN-1317): legacy
/// `a2r-snapshot` preserves its PLAN-1317 retirement verdict, while mutating one
/// byte of the active `cover-977` A2R golden (`golden-a2r/generated.rs`) turns
/// `a2r-emit` RED without disturbing sibling live legs.
#[test]
fn ace_m1_golden_drift_is_red() {
    let cases_dir = PathBuf::from(env!("AUTO_LANG_HOST_DIR")).join("test/cases");
    let legacy_root = temp_root("drift-legacy");
    let legacy_corpus = legacy_root.join("corpus");
    stage_doc_base_corpus(&cases_dir, &legacy_corpus);
    let legacy_report = run_suite(
        &legacy_corpus.join("ace-document-base.suite.ad"),
        &legacy_root.join("out"),
        &Limits::defaults(),
    )
    .expect("legacy suite runs");
    let snap = legacy_report
        .results
        .iter()
        .find(|r| r.case_id == "ace.m1.b01" && r.check_id == "a2r-snapshot")
        .expect("B01 a2r-snapshot check present");
    assert_eq!(snap.status, Status::Error);
    assert_eq!(snap.detail.as_deref(), Some(RETIRED_A2R_DETAIL));

    let root = temp_root("drift");
    let corpus = root.join("corpus");
    copy_tree(&cases_dir.join("ace-m2/cover-977"), &corpus);
    let golden = corpus.join("golden-a2r/generated.rs");
    let text = std::fs::read_to_string(&golden).unwrap();
    let mutated = text.replacen("a2x_mul(3, 4)", "a2x_mul(3, 5)", 1);
    assert_ne!(mutated, text, "mutation must change cover-977 A2R golden");
    std::fs::write(&golden, mutated).unwrap();
    let report = run_suite(
        &corpus.join("cover-977.suite.ad"),
        &root.join("out"),
        &Limits::defaults(),
    )
    .expect("mutated cover-977 suite runs");
    let a2r = report
        .results
        .iter()
        .find(|r| r.check_id == "a2r-emit")
        .expect("a2r-emit check present");
    assert_eq!(a2r.status, Status::Fail, "golden drift must be RED");
    assert!(
        a2r.mismatches
            .iter()
            .any(|m| m.observation.contains("generated.rs")),
        "the failure must name the drifted artifact: {:?}",
        a2r.mismatches
    );
    assert!(
        report
            .results
            .iter()
            .any(|r| r.check_id == "av-native" && r.status == Status::Pass),
        "av-native stays green under A2R golden drift"
    );
    assert!(
        report
            .results
            .iter()
            .any(|r| r.check_id == "ac-native" && r.status == Status::Pass),
        "ac-native stays green under A2R golden drift"
    );
}

/// PLAN-870 T-05: the T*/R* record/text rows REALLY bound on the ac-native
/// (mn) path — every live check green against the frozen oracle (the ac column
/// of binding.tsv flips from `gap:mn-scalar-only` to graded results), while
/// `ace.m1.t08:autovm` preserves its PLAN-1317 retirement error.
#[test]
fn ace_m1_tr_native_suite_green() {
    let suite_dir = PathBuf::from(env!("AUTO_LANG_HOST_DIR")).join("test/cases/ace-m1");
    let root = temp_root("tr-native");
    let out = root.join("out");
    let report = run_suite(
        &suite_dir.join("ace-m1-tr-native.suite.ad"),
        &out,
        &Limits::defaults(),
    )
    .expect("ace-m1 tr-native suite runs");
    let failing: Vec<String> = report
        .results
        .iter()
        .filter_map(|r| assert_retired_or_pass(r).err())
        .collect();
    assert!(
        failing.is_empty(),
        "ace-m1 tr-native suite has unexpected verdicts:\n{}",
        failing.join("\n")
    );
    assert_eq!(
        report
            .results
            .iter()
            .filter(|r| r.check_id != "autovm" && r.status == Status::Pass)
            .count(),
        33,
        "all 33 live tr-native checks must pass"
    );
    assert_eq!(
        report.results.len(),
        34,
        "tr-native suite check count (16 two-leg + 1 mn-only + t08:autovm); got: {:?}",
        report
            .results
            .iter()
            .map(|r| format!("{}:{}", r.case_id, r.check_id))
            .collect::<Vec<_>>()
    );
    assert!(report.coverage_gaps.is_empty(), "no coverage gaps");
}

/// PLAN-881 T-05: the record/text-record METHOD suite — every method row
/// runs the real mn + av worker legs against the hand-audited oracles
/// (42/0/57/75/135/42/52/84 + R08 42), diagnostics carry the mn leg.
#[test]
fn ace_m1_method_suite_green() {
    let suite_dir = PathBuf::from(env!("AUTO_LANG_HOST_DIR")).join("test/cases/ace-m1");
    let root = temp_root("method-881");
    let out = root.join("out");
    let report = run_suite(
        &suite_dir.join("method-881.suite.ad"),
        &out,
        &Limits::defaults(),
    )
    .expect("ace-m1 method-881 suite runs");
    let failing: Vec<String> = report
        .results
        .iter()
        .filter(|r| r.status != Status::Pass)
        .map(|r| {
            format!(
                "{}:{} = {:?} | {:?} | mismatches: {:?}",
                r.case_id, r.check_id, r.status, r.detail, r.mismatches
            )
        })
        .collect();
    assert!(
        failing.is_empty(),
        "ace-m1 method-881 suite has non-PASS checks:
{}",
        failing.join(
            "
"
        )
    );
    assert_eq!(
        report.results.len(),
        22,
        "method-881 check count (9 two-leg value rows + 4 diagnostic rows)"
    );
    assert!(report.coverage_gaps.is_empty(), "no coverage gaps");
}

/// PLAN-865 T-05: the six original K sources bind to the closures source
/// recipe. K01/K02/K03/K05 execute; K04/K06 must fail at the declared source
/// diagnostics, with the source parent judge checking release accounting.
#[test]
fn ace_m1_closures_source_suite_green() {
    let suite_dir = PathBuf::from(env!("AUTO_LANG_HOST_DIR")).join("test/cases/ace-m1");
    let root = temp_root("closures-865-source");
    let corpus = root.join("corpus");
    copy_tree(&suite_dir, &corpus);
    let session_id = format!(
        "av_closures_865_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    );
    let case_path = corpus.join("closures-source-865.document.case.ad");
    let case_text = std::fs::read_to_string(&case_path).unwrap();
    let case_text = case_text.replace("av_closures_865_k01", &session_id);
    assert!(
        case_text.contains(&session_id),
        "session id substitution applies"
    );
    std::fs::write(&case_path, case_text).unwrap();
    let report = run_suite(
        &corpus.join("closures-source-865.suite.ad"),
        &root.join("out"),
        &Limits::defaults(),
    )
    .expect("ace-m1 closures source suite runs");
    let failing: Vec<String> = report
        .results
        .iter()
        .filter(|result| result.status != Status::Pass)
        .map(|result| {
            format!(
                "{}:{} = {:?} | {:?} | mismatches: {:?}",
                result.case_id, result.check_id, result.status, result.detail, result.mismatches
            )
        })
        .collect();
    assert!(
        failing.is_empty(),
        "ace-m1 closures source suite has non-PASS checks:\n{}",
        failing.join("\n")
    );
    assert_eq!(
        report.results.len(),
        8,
        "K01-K06 plus restart/edit rows all ran"
    );
    assert!(
        report.coverage_gaps.is_empty(),
        "all six source cases are bound"
    );

    let receipt_for =
        |check: &auto_test_case::report::CheckOutcome, out_root: &Path| -> serde_json::Value {
            let path = std::fs::read_dir(out_root)
                .unwrap_or_else(|error| panic!("read {}: {error}", out_root.display()))
                .filter_map(Result::ok)
                .map(|run| {
                    run.path()
                        .join(&check.case_id)
                        .join(&check.check_id)
                        .join("probe-receipt.json")
                })
                .find(|path| path.is_file())
                .unwrap_or_else(|| {
                    panic!(
                        "{}:{} has no probe receipt under {}",
                        check.case_id,
                        check.check_id,
                        out_root.display()
                    )
                });
            serde_json::from_slice(
                &std::fs::read(&path)
                    .unwrap_or_else(|error| panic!("read {}: {error}", path.display())),
            )
            .unwrap_or_else(|error| panic!("decode {}: {error}", path.display()))
        };
    let result_for = |case_id: &str, check_id: &str| {
        report
            .results
            .iter()
            .find(|result| result.case_id == case_id && result.check_id == check_id)
            .unwrap_or_else(|| panic!("missing result {case_id}:{check_id}"))
    };

    let fresh = receipt_for(
        result_for("ace.m1.k01-av865", "av-k01-closures-source-fresh"),
        &root.join("out"),
    );
    assert_eq!(fresh["step"]["closures_source"]["cache_hits"], 0);
    assert_eq!(fresh["step"]["closures_source"]["cache_misses"], 2);
    assert_eq!(fresh["step"]["closures_source"]["store_writes"], 2);

    let restarted = receipt_for(
        result_for("ace.m1.k01-av865", "av-k01-closures-source-restart"),
        &root.join("out"),
    );
    assert_eq!(restarted["step"]["closures_source"]["cache_hits"], 2);
    assert_eq!(restarted["step"]["closures_source"]["cache_misses"], 0);
    assert_eq!(restarted["step"]["closures_source"]["store_writes"], 0);

    let body_edit = receipt_for(
        result_for(
            "ace.m1.k01-body-edit-av865",
            "av-k01-closures-source-body-edit",
        ),
        &root.join("out"),
    );
    assert_eq!(body_edit["step"]["closures_source"]["submitted_units"], 1);
    assert_eq!(body_edit["step"]["closures_source"]["verified"], 1);
    assert_eq!(body_edit["step"]["closures_source"]["encoded"], 1);
    assert_eq!(body_edit["step"]["closures_source"]["admitted"], 1);

    // Re-run the real TestCase source through fresh worker processes sharing
    // the same file-backed session. This supplies a bounded P90 sample of the
    // source+cache path, not an in-process microbenchmark.
    let sample_case_a = corpus.join("closures-source-cache-sample.case.ad");
    let sample_case_b = corpus.join("closures-source-cache-sample-2.case.ad");
    let sample_suite = corpus.join("closures-source-cache-sample.suite.ad");
    let session_id_b = format!("{session_id}_b");
    let mut checks_a = vec![format!(
        r#"{{ id: "av-k01-cache-fresh", adapter: "probe", action: "run",
    options: {{ recipe: "ac-av/closures-source-run-v1", av: {{ entry: "source:K01:fresh", session: "{session_id}" }}, steps: [{{ op: "run" }}] }},
    expect: {{ completion: "success", exit: 42 }} }}"#
    )];
    let mut checks_b = vec![format!(
        r#"{{ id: "av-k01-cache-fresh-2", adapter: "probe", action: "run",
    options: {{ recipe: "ac-av/closures-source-run-v1", av: {{ entry: "source:K01:fresh", session: "{session_id_b}" }}, steps: [{{ op: "run" }}] }},
    expect: {{ completion: "success", exit: 42 }} }}"#
    )];
    for sample in 0..20 {
        let sess = if sample < 10 { &session_id } else { &session_id_b };
        let check = format!(
            r#"{{ id: "av-k01-cache-restart-{sample}", adapter: "probe", action: "run",
    options: {{ recipe: "ac-av/closures-source-run-v1", av: {{ entry: "source:K01:restart", session: "{sess}" }}, steps: [{{ op: "run" }}] }},
    expect: {{ completion: "success", exit: 42 }} }}"#
        );
        if sample < 10 {
            checks_a.push(check);
        } else {
            checks_b.push(check);
        }
    }
    std::fs::write(
        &sample_case_a,
        format!(
            r#"```test-case
case {{ schema: "autolang.case/2", id: "ace.m1.k01-cache-sample",
  tags: ["ace-m1", "closures", "plan-865"], links: ["PLAN-865"],
  source: {{ file: "src/K01.at", syntax: "auto", path: "K01.at" }}, entry: {{ mode: "program" }},
  checks: [{}]
}}
```"#,
            checks_a.join(",\n  ")
        ),
    )
    .unwrap();
    std::fs::write(
        &sample_case_b,
        format!(
            r#"```test-case
case {{ schema: "autolang.case/2", id: "ace.m1.k01-cache-sample-2",
  tags: ["ace-m1", "closures", "plan-865"], links: ["PLAN-865"],
  source: {{ file: "src/K01.at", syntax: "auto", path: "K01.at" }}, entry: {{ mode: "program" }},
  checks: [{}]
}}
```"#,
            checks_b.join(",\n  ")
        ),
    )
    .unwrap();
    std::fs::write(
        &sample_suite,
        "```test-suite\nsuite { schema: \"autolang.suite/2\", id: \"ace-m1-closures-865-cache-sample\", include: [\"closures-source-cache-sample.case.ad\", \"closures-source-cache-sample-2.case.ad\"] }\n```\n",
    )
    .unwrap();
    let sample_out = root.join("cache-samples");
    let sample_report = run_suite(&sample_suite, &sample_out, &Limits::defaults())
        .expect("cache restart sample runs");
    assert_eq!(sample_report.results.len(), 22);
    let mut latencies_ms = Vec::new();
    let mut peak_bytes = 0u64;
    let mut hot_bytes = 0u64;
    for (sample, result) in sample_report.results.iter().enumerate() {
        assert_eq!(
            result.status,
            Status::Pass,
            "sample {sample} ({}) failed: {:?}",
            result.check_id,
            result.detail
        );
        if result.check_id.starts_with("av-k01-cache-fresh") {
            continue;
        }
        let receipt = receipt_for(result, &sample_out);
        let face = &receipt["step"]["closures_source"];
        assert_eq!(face["cache_hits"], 2, "restart sample {}", sample - 1);
        assert_eq!(face["cache_misses"], 0, "restart sample {}", sample - 1);
        latencies_ms.push(
            receipt["request_wall_ms"]
                .as_f64()
                .expect("request_wall_ms recorded"),
        );
        peak_bytes = peak_bytes.max(
            face["process_peak_bytes"]
                .as_u64()
                .expect("process peak recorded"),
        );
        hot_bytes = hot_bytes.max(
            face["current_hot_bytes"]
                .as_u64()
                .expect("current hot bytes recorded")
                + face["history_hot_bytes"]
                    .as_u64()
                    .expect("history hot bytes recorded"),
        );
    }
    latencies_ms.sort_by(f64::total_cmp);
    let p90_index = ((latencies_ms.len() as f64 * 0.90).ceil() as usize).saturating_sub(1);
    let p90_ms = latencies_ms[p90_index];
    assert!(
        p90_ms <= 2000.0,
        "source cache P90 {p90_ms:.2}ms exceeds 2000ms"
    );
    let evidence_root =
        PathBuf::from(env!("AUTO_LANG_HOST_DIR")).join("../../docs/plans/attachments/865/work");
    std::fs::create_dir_all(&evidence_root).unwrap();
    std::fs::write(
        evidence_root.join("source-cache-metrics.json"),
        serde_json::to_vec_pretty(&serde_json::json!({
            "samples": latencies_ms.len(),
            "p90_request_wall_ms": p90_ms,
            "max_process_peak_bytes": peak_bytes,
            "max_current_plus_history_hot_bytes": hot_bytes,
            "request_wall_ms": latencies_ms,
        }))
        .unwrap(),
    )
    .unwrap();
}

/// PLAN-881 V-08 counter-control: mutating one frozen oracle (M03 75 ->
/// 76) must turn the parent gate RED — the file suite is a real judge,
/// never a green stamp.
#[test]
fn ace_m1_method_negative_oracle_fails() {
    let suite_dir = PathBuf::from(env!("AUTO_LANG_HOST_DIR")).join("test/cases/ace-m1");
    let root = temp_root("method-881-neg");
    let corpus = root.join("corpus");
    copy_tree(&suite_dir, &corpus);
    let cases = corpus.join("method-881.document.case.ad");
    let text = std::fs::read_to_string(&cases).unwrap();
    // Flip BOTH legs' expected exits for the m03 case (75 -> 76), keeping
    // the fence delimiters intact.
    let mut rebuilt = String::new();
    for (i, sec) in text.split("```test-case").enumerate() {
        if i > 0 {
            rebuilt.push_str("```test-case");
        }
        if sec.contains("ace.m1.m03") {
            rebuilt.push_str(&sec.replace("exit: 75", "exit: 76"));
        } else {
            rebuilt.push_str(sec);
        }
    }
    std::fs::write(&cases, rebuilt).unwrap();
    let out = root.join("out");
    let report = run_suite(
        &corpus.join("method-881.suite.ad"),
        &out,
        &Limits::defaults(),
    )
    .expect("mutated suite still runs");
    let red: Vec<&str> = report
        .results
        .iter()
        .filter(|r| r.status != Status::Pass)
        .map(|r| r.case_id.as_str())
        .collect();
    assert!(
        red.contains(&"ace.m1.m03"),
        "the mutated oracle must redden m03 exactly: {red:?}"
    );
}

/// PLAN-870 V-06 counter-control: mutating one frozen exit expectation
/// (T01 38 -> 39) must turn the gate RED — the wiring is a real judge.
#[test]
fn ace_m1_tr_native_negative_oracle_fails() {
    let suite_dir = PathBuf::from(env!("AUTO_LANG_HOST_DIR")).join("test/cases/ace-m1");
    let root = temp_root("tr-native-neg");
    let corpus = root.join("corpus");
    copy_tree(&suite_dir, &corpus);
    let case = corpus.join("t-r-native.document.case.ad");
    let text = std::fs::read_to_string(&case).unwrap();
    let mutated = text.replace("exit: 38", "exit: 39");
    assert_ne!(&mutated, &text, "mutation must change the expectation");
    std::fs::write(&case, mutated).unwrap();
    let report = run_suite(
        &corpus.join("ace-m1-tr-native.suite.ad"),
        &root.join("out"),
        &Limits::defaults(),
    )
    .expect("mutated suite still runs");
    let t01 = report
        .results
        .iter()
        .find(|r| r.case_id == "ace.m1.t01" && r.check_id == "ac-native")
        .expect("T01 ac-native check present");
    assert_eq!(t01.status, Status::Fail, "mutated oracle must be RED");
}

/// PLAN-852 T-04: the explicit certification entry, driven directly. A fresh
/// run into a temp certs dir certifies every ok-emit row (actual==golden,
/// wrapper AND hand-written reference each print the fixed oracle through a
/// REAL rustc compile+run under containment); a tampered golden must FAIL
/// certification (drift is never re-certified silently — G04/G07), and a
/// structurally INVALID receipt is REJECTED — never reused, never silently
/// overwritten (F-852-R1-01, the reviewer's tamper variants replayed).
///
/// EXPLICIT-ONLY (F-852-R1-02): certification compiles and runs real Rust;
/// normal daily test selection must not trigger it. Invoke with
/// `cargo test ... ace_m1_certify -- --ignored`.
#[test]
#[ignore = "PLAN-852 F-852-R1-02: compiles+runs real Rust — certification is an explicit operation"]
fn ace_m1_certify_fresh_and_tamper() {
    let suite_dir = PathBuf::from(env!("AUTO_LANG_HOST_DIR")).join("test/cases/ace-m1");
    let root = temp_root("cert");
    let corpus = root.join("corpus");
    copy_tree(&suite_dir, &corpus);
    // binding.tsv drives the certifiable set (the 10 scalar ok-emit rows).
    let certs = root.join("certs");
    let args = crate::test_cases::ace_certify::CertifyArgs {
        corpus: corpus.clone(),
        certs_dir: certs.clone(),
        only: vec![],
        force: true,
        rustc: None,
        scratch: None,
    };
    let summaries =
        crate::test_cases::ace_certify::certify(&args).expect("certification pass runs");
    assert_eq!(summaries.len(), 10, "certifiable set size");
    for s in &summaries {
        assert_eq!(s.outcome, "certified", "{}: {}", s.case, s.detail);
    }
    assert_eq!(std::fs::read_dir(&certs).unwrap().count(), 10);

    // Tamper one golden byte: that case must FAIL and never rewrite the cert.
    let golden = corpus.join("oracle/m1_b01.rs");
    let bytes = std::fs::read(&golden).unwrap();
    let tampered: Vec<u8> = bytes
        .iter()
        .map(|&b| if b == b'+' { b'*' } else { b })
        .collect();
    std::fs::write(&golden, tampered).unwrap();
    let before = std::fs::read(&certs.join("m1_b01.cert.json")).unwrap();
    let summaries =
        crate::test_cases::ace_certify::certify(&args).expect("tampered pass still runs");
    let b01 = summaries
        .iter()
        .find(|s| s.case == "B01")
        .expect("B01 present");
    assert_eq!(b01.outcome, "fail", "golden drift must fail certification");
    assert!(b01.detail.contains("actual != golden"), "{}", b01.detail);
    let after = std::fs::read(&certs.join("m1_b01.cert.json")).unwrap();
    assert_eq!(
        before, after,
        "a failed certification never touches the cert"
    );

    // F-852-R1-01 replay: restore the golden, then TAMPER THE RECEIPT
    // (schema/flags/deps/observed — the reviewer's exact variants). Each
    // variant must be REJECTED as structurally invalid: never reused, never
    // silently overwritten — even --force refuses, demanding manual repair.
    std::fs::write(&golden, bytes).unwrap();
    let good_cert: serde_json::Value =
        serde_json::from_str(&String::from_utf8_lossy(&before)).unwrap();
    for (path_in_cert, value) in [
        (vec!["schema"], serde_json::json!("invalid/999")),
        (
            vec!["toolchain", "flags"],
            serde_json::json!(["--wrong-flag"]),
        ),
        (
            vec!["deps", "closure"],
            serde_json::json!("changed-dependency"),
        ),
        (
            vec!["observed", "actual_run", "stdout"],
            serde_json::json!("i32:999"),
        ),
    ] {
        let mut tampered_cert = good_cert.clone();
        let mut cur = &mut tampered_cert;
        for key in &path_in_cert[..path_in_cert.len() - 1] {
            cur = cur.get_mut(key).expect("cert path exists");
        }
        cur[path_in_cert.last().unwrap()] = value;
        std::fs::write(
            &certs.join("m1_b01.cert.json"),
            serde_json::to_string_pretty(&tampered_cert).unwrap(),
        )
        .unwrap();
        for force in [false, true] {
            let args = crate::test_cases::ace_certify::CertifyArgs {
                corpus: corpus.clone(),
                certs_dir: certs.clone(),
                only: vec!["b01".to_string()],
                force,
                rustc: None,
                scratch: None,
            };
            let summaries = crate::test_cases::ace_certify::certify(&args).unwrap_or_else(|e| {
                panic!(
                    "certify errored for {:?} (force={force}): {e}",
                    path_in_cert
                )
            });
            let b01 = summaries.iter().find(|s| s.case == "B01").expect("B01");
            assert_eq!(
                b01.outcome, "fail",
                "tampered receipt ({:?}, force={force}) must be REJECTED: {}",
                path_in_cert, b01.detail
            );
            assert!(
                b01.detail.contains("REJECTED receipt"),
                "rejection detail: {}",
                b01.detail
            );
            let still_there = std::fs::read(&certs.join("m1_b01.cert.json")).unwrap();
            assert_ne!(
                before, still_there,
                "tampered receipt must NOT be silently overwritten"
            );
        }
    }
}

/// Minimal recursive copy for the mutation fixture (the corpus is small;
/// symlinks never appear — the tree is plain files).
fn copy_tree(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).unwrap();
    for entry in std::fs::read_dir(src).unwrap() {
        let entry = entry.unwrap();
        let to = dst.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_tree(&entry.path(), &to);
        } else {
            std::fs::copy(entry.path(), &to).unwrap();
        }
    }
}

/// PLAN-891 formal SDK: the native typed-entry suite — five frozen W-row
/// bit patterns plus value/trap/identity/selection/record/call/branch
/// cases, every (kind, bits) oracle held parent-side.
#[test]
fn ace_m1_native_typed_891_sdk() {
    let suite = PathBuf::from(env!("AUTO_LANG_HOST_DIR"))
        .join("test/cases/ace-m1/typed-native-891/typed-native-891.suite.ad");
    let root = temp_root("typed-native-891");
    let report = run_suite(&suite, &root.join("out"), &Limits::defaults()).expect("891 typed SDK");
    let failures: Vec<_> = report
        .results
        .iter()
        .filter(|r| r.status != Status::Pass)
        .map(|r| {
            format!(
                "{}:{} {:?} {:?} {:?}",
                r.case_id, r.check_id, r.status, r.detail, r.mismatches
            )
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert_eq!(report.results.len(), 12, "12 typed checks");
    assert!(report.coverage_gaps.is_empty());
}

/// PLAN-891 red controls: a wrong expected BIT turns exactly its row red
/// (the parent's independent oracle is the judge), and a wrong declared
/// KIND turns it red on the kind axis — never a silent pass.
#[test]
fn ace_m1_native_typed_891_wrong_oracle_and_wrong_kind_turn_red() {
    let suite =
        PathBuf::from(env!("AUTO_LANG_HOST_DIR")).join("test/cases/ace-m1/typed-native-891");
    let root = temp_root("typed-native-891-negative");
    let corpus = root.join("corpus");
    copy_tree(&suite, &corpus);
    let file = corpus.join("typed-native-891.document.case.ad");
    let original = std::fs::read_to_string(&file).unwrap();
    // Wrong bits on W01 (i64-min bit flipped in the low nibble).
    let wrong_bits = original.replacen(
        "typed: {kind: \"i64\", bits: \"8000000000000000\"}",
        "typed: {kind: \"i64\", bits: \"8000000000000001\"}",
        1,
    );
    assert_ne!(wrong_bits, original);
    std::fs::write(&file, wrong_bits).unwrap();
    let report = crate::test_cases::run_suite_selected(
        &corpus.join("typed-native-891.suite.ad"),
        &root.join("oracle-out"),
        &Limits::defaults(),
        &crate::test_cases::Selection {
            case: Some("ace.m1.w01-mn891".into()),
            ..Default::default()
        },
    )
    .unwrap();
    let wrongs: Vec<_> = report
        .results
        .iter()
        .filter(|r| r.status != Status::Pass && r.status != Status::NotRun)
        .collect();
    assert_eq!(wrongs.len(), 1, "{:?}", wrongs);
    assert_eq!(wrongs[0].case_id, "ace.m1.w01-mn891");
    assert_eq!(wrongs[0].status, Status::Fail);
    assert!(
        wrongs[0]
            .mismatches
            .iter()
            .any(|m| m.kind.contains("typed-bits")),
        "the wrong-bits axis must be the named mismatch"
    );
    // Wrong declared KIND (i64 expected where the machine returns u64).
    std::fs::write(&file, original.clone()).unwrap();
    let wrong_kind = original.replacen(
        "typed: {kind: \"u64\", bits: \"ffffffffffffffff\"}",
        "typed: {kind: \"i64\", bits: \"ffffffffffffffff\"}",
        1,
    );
    assert_ne!(wrong_kind, original);
    std::fs::write(&file, wrong_kind).unwrap();
    let report = crate::test_cases::run_suite_selected(
        &corpus.join("typed-native-891.suite.ad"),
        &root.join("kind-out"),
        &Limits::defaults(),
        &crate::test_cases::Selection {
            case: Some("ace.m1.w02-mn891".into()),
            ..Default::default()
        },
    )
    .unwrap();
    let wrongs: Vec<_> = report
        .results
        .iter()
        .filter(|r| r.status != Status::Pass && r.status != Status::NotRun)
        .collect();
    assert_eq!(wrongs.len(), 1, "{:?}", wrongs);
    assert!(
        wrongs[0]
            .mismatches
            .iter()
            .any(|m| m.kind.contains("typed-tag")),
        "the wrong-kind axis must be the named mismatch"
    );
}

/// PLAN-889 formal SDK: original 17 sources on both engines plus three owned
/// List<Variant> combinations on both, each judged against its own oracle.
#[test]
fn ace_m1_native_collections_source_sdk() {
    let suite = PathBuf::from(env!("AUTO_LANG_HOST_DIR"))
        .join("test/cases/ace-m1/native-collections-889.suite.ad");
    let root = temp_root("native-collections-889");
    let report =
        run_suite(&suite, &root.join("out"), &Limits::defaults()).expect("889 formal source SDK");
    let failures: Vec<_> = report
        .results
        .iter()
        .filter(|r| r.status != Status::Pass)
        .map(|r| {
            format!(
                "{}:{} {:?} {:?} {:?}",
                r.case_id, r.check_id, r.status, r.detail, r.mismatches
            )
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert_eq!(
        report.results.len(),
        40,
        "17 original native +17 original AV+3 combinations x2"
    );
    assert!(report.coverage_gaps.is_empty());
}

#[test]
fn ace_m1_native_collections_wrong_oracle_and_wrong_type_turn_red() {
    let suite = PathBuf::from(env!("AUTO_LANG_HOST_DIR")).join("test/cases/ace-m1");
    let root = temp_root("native-collections-889-negative");
    let corpus = root.join("corpus");
    copy_tree(&suite, &corpus);
    let file = corpus.join("native-collections-889.document.case.ad");
    let original = std::fs::read_to_string(&file).unwrap();
    let wrong = original.replacen("exit: 42", "exit: 43", 1);
    assert_ne!(wrong, original);
    std::fs::write(&file, wrong).unwrap();
    let report = crate::test_cases::run_suite_selected(
        &corpus.join("native-collections-889.suite.ad"),
        &root.join("oracle-out"),
        &Limits::defaults(),
        &crate::test_cases::Selection {
            case: Some("ace.m1.l01-mn889".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(
        report
            .results
            .iter()
            .filter(|row| row.status != Status::NotRun)
            .count(),
        1
    );
    let wrongs: Vec<_> = report
        .results
        .iter()
        .filter(|r| r.status != Status::Pass && r.status != Status::NotRun)
        .collect();
    assert_eq!(wrongs.len(), 1, "{:?}", wrongs);
    assert_eq!(wrongs[0].case_id, "ace.m1.l01-mn889");
    assert_eq!(wrongs[0].status, Status::Fail);
    // Reuse the entire accepted suite but mutate the real original sources in this
    // private fixture; both the native and AV judges must reject the wrong type.
    std::fs::write(&file, original.clone()).unwrap();
    let wrong_type = original.replacen("List<int>", "List<Str>", 1);
    assert_ne!(wrong_type, original);
    std::fs::write(&file, wrong_type).unwrap();
    let av_file = corpus.join("collections-source-864.document.case.ad");
    let av_original = std::fs::read_to_string(&av_file).unwrap();
    let av_wrong_type = av_original.replacen("List<int>", "List<Str>", 1);
    assert_ne!(av_wrong_type, av_original);
    std::fs::write(&av_file, av_wrong_type).unwrap();
    for id in ["ace.m1.l01-mn889", "ace.m1.l01-av864"] {
        let report = crate::test_cases::run_suite_selected(
            &corpus.join("native-collections-889.suite.ad"),
            &root.join(format!("type-{id}")),
            &Limits::defaults(),
            &crate::test_cases::Selection {
                case: Some(id.into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            report
                .results
                .iter()
                .filter(|row| row.status != Status::NotRun)
                .count(),
            1
        );
        assert_ne!(
            report
                .results
                .iter()
                .find(|row| row.status != Status::NotRun)
                .unwrap()
                .status,
            Status::Pass
        );
    }
    std::fs::write(&av_file, av_original).unwrap();
    // A normal return70 has no trap marker and cannot satisfy original L06.
    let normal70 = original.replacen(
        "fn main() int {\n    var xs = List<int>.new()\n    xs.push(42)\n    return xs.get(1)\n}",
        "fn main() int { return 70 }",
        1,
    );
    assert_ne!(normal70, original);
    std::fs::write(&file, normal70).unwrap();
    let report = crate::test_cases::run_suite_selected(
        &corpus.join("native-collections-889.suite.ad"),
        &root.join("normal70"),
        &Limits::defaults(),
        &crate::test_cases::Selection {
            case: Some("ace.m1.l06-mn889".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(
        report
            .results
            .iter()
            .filter(|row| row.status != Status::NotRun)
            .count(),
        1
    );
    assert_eq!(
        report
            .results
            .iter()
            .find(|row| row.status != Status::NotRun)
            .unwrap()
            .status,
        Status::Fail
    );
}

#[test]
fn ace_m1_native_collections_incremental_rounds_and_restore_sdk() {
    let _guard = ACE_M1_CASE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let root = temp_root("mn889-rounds");
    let corpus = root.join("corpus");
    std::fs::create_dir_all(&corpus).unwrap();
    std::fs::write(corpus.join("main.at"),"fn helper() int { var xs=List<Str>.new()\n xs.push(\"hello\")\n return xs.get(0).len() + 37 }\nfn main() int { return helper() }").unwrap();
    std::fs::write(corpus.join("rounds.case.ad"),r#"```test-case
case { schema:"autolang.case/2",id:"mn889-rounds",source:{file:"main.at",syntax:"auto",path:"main.at"},entry:{mode:"program"},checks:[
 {id:"mn",adapter:"probe",action:"run",options:{recipe:"ac/mir-native-collections-v1",mn:{entry:"d_main"},steps:[{op:"edit-source",from:"+ 37",to:"+ 38"},{op:"edit-source",from:"+ 38",to:"+ 37"},{op:"run"}]},expect:{completion:"success",exit:42}}
] }
```"#).unwrap();
    std::fs::write(
        corpus.join("rounds.suite.ad"),
        r#"```test-suite
suite {schema:"autolang.suite/2",id:"mn889-rounds",include:["rounds.case.ad"]}
```"#,
    )
    .unwrap();
    std::env::set_var("AC_MN_INCREMENTAL_EXPECT_EXITS", "43,42");
    let result = run_suite(
        &corpus.join("rounds.suite.ad"),
        &root.join("rounds-out"),
        &Limits::defaults(),
    );
    std::env::remove_var("AC_MN_INCREMENTAL_EXPECT_EXITS");
    let report = result.unwrap();
    assert_eq!(
        report
            .results
            .iter()
            .filter(|row| row.status != Status::NotRun)
            .count(),
        1
    );
    assert_eq!(
        report.results[0].status,
        Status::Pass,
        "{:?}",
        report.results[0]
    );
    // Restart is a real second worker and consumes the exact persisted closure.
    let text = std::fs::read_to_string(corpus.join("rounds.case.ad")).unwrap();
    let start = text.find("steps:[").unwrap();
    let end = text[start..].find("]},expect").unwrap() + start;
    let text = format!(
        "{}steps:[{{op:\"run\"}},{{op:\"restart\"}},{{op:\"run\"}}]{}",
        &text[..start],
        &text[end + 1..]
    );
    std::fs::write(corpus.join("rounds.case.ad"), text).unwrap();
    let report = run_suite(
        &corpus.join("rounds.suite.ad"),
        &root.join("restart-out"),
        &Limits::defaults(),
    )
    .unwrap();
    assert_eq!(
        report
            .results
            .iter()
            .filter(|row| row.status != Status::NotRun)
            .count(),
        1
    );
    assert_eq!(
        report.results[0].status,
        Status::Pass,
        "{:?}",
        report.results[0]
    );
    fn receipts(root: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(root).unwrap() {
            let entry = entry.unwrap();
            if entry.file_type().unwrap().is_dir() {
                receipts(&entry.path(), out);
            } else if entry.file_name() == "mn-probe-receipt.json" {
                out.push(entry.path());
            }
        }
    }
    let mut files = vec![];
    receipts(&root.join("restart-out"), &mut files);
    assert_eq!(files.len(), 1);
    let receipt: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&files[0]).unwrap()).unwrap();
    let sessions = receipt["sessions"].as_array().unwrap();
    assert_eq!(sessions.len(), 2);
    let counters = sessions[1]["counters"].as_array().unwrap();
    assert!(counters
        .iter()
        .any(|pair| pair[0] == "restored_mir_units_readmitted" && pair[1] == 2));
    assert!(!counters.iter().any(|pair| pair[0] == "codegen_emit_units"));
}

#[test]
fn ace_m1_native_collections_actual_missing_free_turns_parent_red() {
    let _guard = ACE_M1_CASE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let suite = PathBuf::from(env!("AUTO_LANG_HOST_DIR"))
        .join("test/cases/ace-m1/native-collections-889.suite.ad");
    let root = temp_root("mn889-missing-free");
    std::env::set_var("AC_MN_COLLECTIONS_FAULT", "omit-frame-free");
    let result = crate::test_cases::run_suite_selected(
        &suite,
        &root.join("out"),
        &Limits::defaults(),
        &crate::test_cases::Selection {
            case: Some("ace.m1.l04-mn889".into()),
            ..Default::default()
        },
    );
    std::env::remove_var("AC_MN_COLLECTIONS_FAULT");
    let report = result.unwrap();
    assert_eq!(
        report
            .results
            .iter()
            .filter(|row| row.status != Status::NotRun)
            .count(),
        1
    );
    let row = report
        .results
        .iter()
        .find(|row| row.status != Status::NotRun)
        .unwrap();
    assert_eq!(row.status, Status::Error, "{row:?}");
    assert!(
        row.mismatches.iter().any(|m| m
            .actual
            .contains("native owned resource leak/invalid release")),
        "{row:?}"
    );
    fn evidence(root: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(root).unwrap() {
            let entry = entry.unwrap();
            if entry.file_type().unwrap().is_dir() {
                evidence(&entry.path(), out);
            } else if entry.file_name() == ".mn889-omitted-free.json" {
                out.push(entry.path());
            }
        }
    }
    let mut files = vec![];
    evidence(&root, &mut files);
    assert_eq!(files.len(), 1);
    let fact: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&files[0]).unwrap()).unwrap();
    assert!(fact["omitted_native_returns"].as_u64().unwrap() > 0);
    assert_eq!(fact["codegen_units"], 1);
    assert_eq!(fact["exit_code"], 42);
    let raw =
        std::fs::read_to_string(files[0].with_file_name(".mn889-omitted-free.stderr")).unwrap();
    assert!(raw.lines().any(|line| line
        .strip_prefix("MN-COLL registered_bytes=")
        .and_then(|n| n.parse::<u64>().ok())
        .is_some_and(|n| n > 0)));
    println!(
        "real omitted native free evidence: {} {fact}",
        files[0].display()
    );
}

#[test]
fn ace_m1_native_collections_report_runtime_content_identity_is_current() {
    let _guard = ACE_M1_CASE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let suite = PathBuf::from(env!("AUTO_LANG_HOST_DIR"))
        .join("test/cases/ace-m1/native-collections-889.suite.ad");
    let root = temp_root("mn889-stale");
    // Each nextest case is a separate process. The in-process case mutex
    // cannot protect a shared product library against sibling processes.
    // Mirror only the runtime inputs/configuration and its attested output;
    // the real worker still prepares/hashes/adopts this private library.
    // The build identity includes each ancestor Cargo configuration.
    // A lexical crates/native/../.. visits the same .cargo twice, whereas
    // the mirror has one root. Prepare against the actual checkout once.
    let repo = Path::new(env!("AUTO_LANG_HOST_DIR"))
        .ancestors()
        .nth(2)
        .expect("host is crates/auto-lang");
    struct RestoreRoot(Option<std::ffi::OsString>);
    impl Drop for RestoreRoot {
        fn drop(&mut self) {
            if let Some(old) = self.0.take() {
                std::env::set_var("AUTO_LANG_ROOT", old);
            } else {
                std::env::remove_var("AUTO_LANG_ROOT");
            }
        }
    }
    let _restore_root = RestoreRoot(std::env::var_os("AUTO_LANG_ROOT"));
    std::env::set_var("AUTO_LANG_ROOT", repo);
    let runtime_rel = Path::new("crates/collections-runtime");
    let text_rel = Path::new("crates/text-runtime");
    let lib_rel =
        Path::new("target/x86_64-pc-windows-msvc/runtime-release/ace_collections_runtime.lib").to_path_buf();
    let shared_library = repo.join(&lib_rel);
    // This case must prepare its own attested input: nextest can run it
    // before every other collections test on a clean worktree.
    let prepared = crate::test_cases::ac_mn::current_collections_toolchain_identity();
    assert!(
        prepared.contains_key("collections-runtime-content"),
        "collections runtime preparation failed: {prepared:?}"
    );
    let shared_bytes = std::fs::read(&shared_library).unwrap();
    let mirror = root.join("runtime-mirror");
    for relative in [runtime_rel, text_rel] {
        std::fs::create_dir_all(mirror.join(relative)).unwrap();
        copy_tree(
            &repo.join(relative).join("src"),
            &mirror.join(relative).join("src"),
        );
        for name in ["Cargo.toml", "Cargo.lock"] {
            let from = repo.join(relative).join(name);
            if from.is_file() {
                std::fs::copy(from, mirror.join(relative).join(name)).unwrap();
            }
        }
    }
    std::fs::create_dir_all(mirror.join(".cargo")).unwrap();
    std::fs::copy(
        repo.join(".cargo/config.toml"),
        mirror.join(".cargo/config.toml"),
    )
    .unwrap();
    for name in ["Cargo.toml", "Cargo.lock"] {
        std::fs::copy(
            repo.join(name),
            mirror.join(name),
        )
        .unwrap();
    }
    let library = mirror.join(&lib_rel);
    std::fs::create_dir_all(library.parent().unwrap()).unwrap();
    std::fs::copy(&shared_library, &library).unwrap();
    std::fs::copy(
        shared_library.with_extension("identity.json"),
        library.with_extension("identity.json"),
    )
    .unwrap();
    std::env::set_var("AUTO_LANG_ROOT", &mirror);
    let report = crate::test_cases::run_suite_selected(
        &suite,
        &root.join("out"),
        &Limits::defaults(),
        &crate::test_cases::Selection {
            case: Some("ace.m1.l04-mn889".into()),
            ..Default::default()
        },
    )
    .unwrap();
    let row = report
        .results
        .iter()
        .find(|row| row.case_id == "ace.m1.l04-mn889")
        .unwrap();
    assert_eq!(row.status, Status::Pass, "{row:?}");
    assert_eq!(row.native.as_ref().unwrap().toolchain.len(), 9);
    let value: serde_json::Value = serde_json::from_str(&report.to_json()).unwrap();
    let check = || {
        crate::test_cases::stale::check(&suite, &value)
            .unwrap()
            .into_iter()
            .find(|row| match row {
                crate::test_cases::stale::RowVerdict::Fresh { case, .. }
                | crate::test_cases::stale::RowVerdict::Stale { case, .. } => {
                    case == "ace.m1.l04-mn889"
                }
            })
            .unwrap()
    };
    assert!(matches!(
        check(),
        crate::test_cases::stale::RowVerdict::Fresh { .. }
    ));

    struct RestoreFile {
        path: PathBuf,
        bytes: Vec<u8>,
    }
    impl Drop for RestoreFile {
        fn drop(&mut self) {
            std::fs::write(&self.path, &self.bytes).expect("restore owned runtime content");
        }
    }
    let saved = RestoreFile {
        bytes: std::fs::read(&library).unwrap(),
        path: library.clone(),
    };
    let mut wrong = saved.bytes.clone();
    let middle = wrong.len() / 2;
    wrong[middle] ^= 1;
    std::fs::write(&library, &wrong).unwrap();
    assert_eq!(
        std::fs::metadata(&library).unwrap().len(),
        saved.bytes.len() as u64
    );
    let stale = check();
    assert!(
        matches!(&stale,crate::test_cases::stale::RowVerdict::Stale{drifted_axes,..} if drifted_axes.iter().any(|axis|axis.contains("collections-runtime-content"))),
        "{stale:?}"
    );
    drop(saved);
    assert!(matches!(
        check(),
        crate::test_cases::stale::RowVerdict::Fresh { .. }
    ));
    assert!(
        std::fs::read(&shared_library).unwrap() == shared_bytes,
        "identity control modified the shared product library"
    );
}

#[test]
fn ace_m1_native_collections_real_whole_work_and_code_copy_turn_sdk_red() {
    let _guard = ACE_M1_CASE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let root = temp_root("mn889-real-degeneration");
    let corpus = root.join("corpus");
    std::fs::create_dir_all(&corpus).unwrap();
    std::fs::write(corpus.join("main.at"),"fn helper() int { var xs=List<Str>.new()\n xs.push(\"hello\")\n return xs.get(0).len() + 37 }\nfn main() int { return helper() }").unwrap();
    std::fs::write(corpus.join("case.ad"),r#"```test-case
case { schema:"autolang.case/2",id:"mn889-degeneration",source:{file:"main.at",syntax:"auto",path:"main.at"},entry:{mode:"program"},checks:[
 {id:"mn",adapter:"probe",action:"run",options:{recipe:"ac/mir-native-collections-v1",mn:{entry:"d_main"},steps:[{op:"edit-source",from:"+ 37",to:"+ 38"},{op:"run"}]},expect:{completion:"success",exit:43}}
] }
```"#).unwrap();
    std::fs::write(
        corpus.join("suite.ad"),
        r#"```test-suite
suite {schema:"autolang.suite/2",id:"mn889-degeneration",include:["case.ad"]}
```"#,
    )
    .unwrap();
    for (fault, actual) in [
        ("whole-front", "actual parsed"),
        ("whole-lower", "negative_control_lower:main"),
        ("copy-unchanged", "negative_control_same_content_copy"),
    ] {
        std::env::set_var("AC_MN_COLLECTIONS_FAULT", fault);
        let result = run_suite(
            &corpus.join("suite.ad"),
            &root.join(fault),
            &Limits::defaults(),
        );
        std::env::remove_var("AC_MN_COLLECTIONS_FAULT");
        let report = result.unwrap();
        assert_eq!(report.results.len(), 1);
        let row = &report.results[0];
        assert_eq!(row.status, Status::Error, "{row:?}");
        assert!(
            row.mismatches.iter().any(|m| m.actual.contains(actual)),
            "actual degeneration was not observed for {fault}: {row:?}"
        );
    }
}

// Formal campaigns run only through the explicit performance namespace.
mod performance {
    use super::*;

    /// Dedicated serial measurement window. Never substitute this for source SDK
    /// conformance; it writes every attempt before evaluating the five path gates.
    #[test]
    #[ignore = "PLAN-889 formal release-worker timing and512-revision retained campaign; run explicitly in a serial measurement window"]
    fn ace_m1_native_collections_formal_performance_and_churn() {
        let source =
            include_str!("../../../../crates/auto-lang/test/cases/ace-m1/src/N889Load.at");
        let root = PathBuf::from(env!("AUTO_LANG_HOST_DIR"))
            .join("../../docs/plans/attachments/889/baseline")
            .join(format!(
                "formal-campaign-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
        println!("889 formal campaign evidence {}", root.display());
        let result = crate::test_cases::ac_mn::run_collections_campaign(source, &root)
            .unwrap_or_else(|error| panic!("{error}; retained attempts: {}", root.display()));
        println!("889 formal result {result}");
        assert_eq!(result["complete"], true);
        assert_eq!(result["passed"], true, "{result}");
    }

    /// Dedicated serial measurement window. Never substitute this for source SDK
    /// conformance; repair scope preserves full matrix evidence separately.
    #[test]
    #[ignore = "PLAN-889 affected fresh/restart timing repair; needs full-matrix reuse receipt"]
    fn ace_m1_native_collections_formal_cold_verifier_repair() {
        let source =
            include_str!("../../../../crates/auto-lang/test/cases/ace-m1/src/N889Load.at");
        let root = PathBuf::from(env!("AUTO_LANG_HOST_DIR"))
            .join("../../docs/plans/attachments/889/baseline")
            .join(format!(
                "formal-cold-repair-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
        println!("889 formal campaign evidence {}", root.display());
        let result = crate::test_cases::ac_mn::run_collections_cold_repair_campaign(source, &root)
            .unwrap_or_else(|error| panic!("{error}; retained attempts: {}", root.display()));
        println!("889 formal result {result}");
        assert_eq!(result["scope"], "cold-verifier-repair");
        assert_eq!(result["churn"], 0);
        assert_eq!(result["complete"], true);
        assert_eq!(result["passed"], true, "{result}");
    }
}

// ---------------------------------------------------------------------------
// PLAN-985 T-A02 — the M2-cover tracked corpus (`m2-cover-985`): green
// gate for the two frozen recipe families (plain-source run + owned-
// resource run) with PARENT-SIDE judging, plus the wrong-oracle RED
// control on this registration. The four admission families bind to the
// named controls of this suite and av_protocol:
// - stale binary / stale identity: `ac_av_probe_mixed_recipe_stale_identity_is_order_independent`
//   (av_protocol; verified green 2026-11-16);
// - emit masquerading as run: `ace_m1_golden_drift_is_red` (emit-byte
//   drift is RED) + kind confusion `ace_m1_native_typed_891_wrong_oracle_and_wrong_kind_turn_red`
//   (a known baseline red of the group — its control role stands, status noted);
// - fake worker PASS (self-reported success without real execution):
//   `ace_m1_base_negative_oracle_fails` + `ac_av_probe_negative_oracle_fails`
//   + `ace_m2_p985_cover_wrong_oracle_is_red` below (on THIS corpus);
// - timeout masquerading as a language negative:
//   `ac_av_probe_prep_executor_contained_failure_shapes` (AV798_BUILD_WALL_MS
//   seam) + `ac_av_worker_contract_faults_are_infra` (faults are infra,
//   never a language pass/negative).
// ---------------------------------------------------------------------------

/// The M2-cover corpus runs END TO END green through the unified runner
/// (real av worker processes; the parent judges independently).
#[test]
fn ace_m2_p985_cover_suite_green() {
    let _guard = ACE_M1_CASE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let cases_dir = PathBuf::from(env!("AUTO_LANG_HOST_DIR")).join("test/cases");
    let root = temp_root("m2-cover-985");
    let report = run_suite(
        &cases_dir.join("ace-m2/m2-cover-985/m2-cover-985.suite.ad"),
        &root.join("out"),
        &Limits::defaults(),
    )
    .expect("m2-cover-985 suite runs");
    let failing: Vec<String> = report
        .results
        .iter()
        .filter(|r| r.status != Status::Pass)
        .map(|r| {
            format!(
                "{}:{} = {:?} | {:?} | mismatches: {:?}",
                r.case_id, r.check_id, r.status, r.detail, r.mismatches
            )
        })
        .collect();
    assert!(
        failing.is_empty(),
        "m2-cover-985 has non-PASS checks:\n{}",
        failing.join("\n")
    );
    assert_eq!(report.results.len(), 2, "two recipe checks");
    for (case_id, check_id) in [
        ("ace.m2.p985.cover.plain-run", "av-plain"),
        ("ace.m2.p985.cover.owned-relay", "av-owned"),
    ] {
        assert!(
            report
                .results
                .iter()
                .any(|r| r.case_id == case_id && r.check_id == check_id),
            "missing {case_id}:{check_id}"
        );
    }
}

/// Wrong-oracle RED control on the M2-cover registration: mutating the
/// frozen owned-relay exit (405 -> 406) must turn the gate RED — the
/// corpus is a real parent-side judge, not a worker self-report.
#[test]
fn ace_m2_p985_cover_wrong_oracle_is_red() {
    let _guard = ACE_M1_CASE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let cases_dir = PathBuf::from(env!("AUTO_LANG_HOST_DIR")).join("test/cases");
    let root = temp_root("m2-cover-985-neg");
    let corpus = root.join("corpus");
    copy_tree(&cases_dir.join("ace-m2/m2-cover-985"), &corpus);
    let doc = corpus.join("m2-cover-985.case.ad");
    let text = std::fs::read_to_string(&doc).unwrap();
    let mutated = text.replacen("exit: 405", "exit: 406", 1);
    assert_ne!(&mutated, &text, "mutation must hit the owned-relay oracle");
    std::fs::write(&doc, mutated).unwrap();
    let report = run_suite(
        &corpus.join("m2-cover-985.suite.ad"),
        &root.join("out"),
        &Limits::defaults(),
    )
    .expect("mutated m2-cover suite still runs");
    let owned = report
        .results
        .iter()
        .find(|r| r.case_id == "ace.m2.p985.cover.owned-relay" && r.check_id == "av-owned")
        .expect("owned-relay check present");
    assert_eq!(owned.status, Status::Fail, "wrong exit must be RED");
    assert!(
        owned.mismatches.iter().any(|m| m.observation == "exit"),
        "the failure must name the exit axis: {:?}",
        owned.mismatches
    );
    // The untouched plain-run check stays green — the mutation is localized.
    assert!(
        report
            .results
            .iter()
            .any(|r| r.case_id == "ace.m2.p985.cover.plain-run"
                && r.check_id == "av-plain"
                && r.status == Status::Pass),
        "plain-run stays green under the localized mutation"
    );
}

// ---------------------------------------------------------------------------
// PLAN-977 B-PY-V — the py-977 tracked corpus through the CASE line:
// `ac-a2py/hir-stdlib-run-v1` checks (adapter -> prebuilt a2x-worker
// run-py -> REAL OS Python 3.14, parent-side judged). The five V axes:
// value returns, stdout observation, short-circuit trace marks (stderr),
// trap faces (overflow / div-zero) and the record-text lane value face.
// The wrong-oracle RED control below proves parent-side judging on this
// registration; bad-input admission negatives (emit impersonating run,
// legacy PythonTrans, AutoVM fallback, expected injection, missing
// Python) are owned by `ac_av_probe_decode_negatives`-style 1042
// admission controls (see ac_a2py_hir.rs admission rules + pyready_04).
// ---------------------------------------------------------------------------

/// The py-977 corpus runs END TO END green through the case line with
/// real Python execution.
#[test]
fn ace_m2_p977_py_case_line_green() {
    let _guard = ACE_M1_CASE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let cases_dir = PathBuf::from(env!("AUTO_LANG_HOST_DIR")).join("test/cases");
    let root = temp_root("py-977");
    let report = run_suite(
        &cases_dir.join("ace-m2/py-977/py-977.suite.ad"),
        &root.join("out"),
        &Limits::defaults(),
    )
    .expect("py-977 suite runs");
    let failing: Vec<String> = report
        .results
        .iter()
        .filter(|r| r.status != Status::Pass)
        .map(|r| {
            format!(
                "{}:{} = {:?} | {:?} | mismatches: {:?}",
                r.case_id, r.check_id, r.status, r.detail, r.mismatches
            )
        })
        .collect();
    assert!(
        failing.is_empty(),
        "py-977 case line has non-PASS checks:\n{}",
        failing.join("\n")
    );
    assert_eq!(report.results.len(), 8, "eight corpus checks");
}

/// Wrong-oracle RED control on the py-977 registration: mutating the
/// frozen stdout oracle (value:14 -> value:15) must turn the gate RED
/// naming the stdout axis — parent-side judging, never a worker verdict.
#[test]
fn ace_m2_p977_py_wrong_oracle_is_red() {
    let _guard = ACE_M1_CASE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let cases_dir = PathBuf::from(env!("AUTO_LANG_HOST_DIR")).join("test/cases");
    let root = temp_root("py-977-neg");
    let corpus = root.join("corpus");
    copy_tree(&cases_dir.join("ace-m2/py-977"), &corpus);
    let doc = corpus.join("py-977.case.ad");
    let text = std::fs::read_to_string(&doc).unwrap();
    // the corpus document carries the oracle with a LITERAL backslash-n
    // escape (`value:14\n` in the .case.ad text) — match those two bytes
    let mutated = text.replacen("value:14\\n", "value:15\\n", 1);
    assert_ne!(&mutated, &text, "mutation must hit the value oracle");
    std::fs::write(&doc, mutated).unwrap();
    let report = run_suite(
        &corpus.join("py-977.suite.ad"),
        &root.join("out"),
        &Limits::defaults(),
    )
    .expect("mutated py-977 suite still runs");
    let value = report
        .results
        .iter()
        .find(|r| r.case_id == "ace.m2.p977.py.value" && r.check_id == "py-run")
        .expect("value check present");
    assert_eq!(value.status, Status::Fail, "wrong stdout must be RED");
    assert!(
        value.mismatches.iter().any(|m| m.observation == "stdout"),
        "the failure must name the stdout axis: {:?}",
        value.mismatches
    );
    // Localized: a sibling trap case stays green.
    assert!(
        report
            .results
            .iter()
            .any(|r| r.case_id == "ace.m2.p977.py.overflow"
                && r.check_id == "py-run"
                && r.status == Status::Pass),
        "overflow trap stays green under the localized mutation"
    );
}

// ---------------------------------------------------------------------------
// PLAN-977 B-REVERSE-V / AC-COVERAGE — the cover-977 six-path corpus
// (V-COVERAGE, Plan §6): ONE public Auto source (`fn main() int { return
// 2 + 3 * 4 }`, hand-computed expected 14) through the source-consuming
// paths: av-native (run), ac-native (run), a2py-run (real Python, parent
// judged), a2r-emit and a2c-emit (EMISSION locks: worker identity + byte
// goldens; the real rustc/cl compile+run of those lanes is the explicit
// certify axis recorded in the Plan receipt, never claimed by these
// checks). Two controls below prove the reading can't be faked: a wrong
// exit oracle must go RED on the exit axis, and the emit leg REFUSES an
// exit expectation (emit cannot masquerade as run).
// ---------------------------------------------------------------------------

/// The cover-977 corpus runs END TO END green: five checks, real producers.
#[test]
fn ace_m2_p977_cover_suite_green() {
    let _guard = ACE_M1_CASE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let cases_dir = PathBuf::from(env!("AUTO_LANG_HOST_DIR")).join("test/cases");
    let root = temp_root("cover-977");
    let report = run_suite(
        &cases_dir.join("ace-m2/cover-977/cover-977.suite.ad"),
        &root.join("out"),
        &Limits::defaults(),
    )
    .expect("cover-977 suite runs");
    let failing: Vec<String> = report
        .results
        .iter()
        .filter(|r| r.status != Status::Pass)
        .map(|r| {
            format!(
                "{}:{} = {:?} | {:?} | mismatches: {:?}",
                r.case_id, r.check_id, r.status, r.detail, r.mismatches
            )
        })
        .collect();
    assert!(
        failing.is_empty(),
        "cover-977 six-path corpus has non-PASS checks:\n{}",
        failing.join("\n")
    );
    assert_eq!(report.results.len(), 5, "five coverage checks");
    for (check, _axis) in [
        ("av-native", "run"),
        ("ac-native", "run"),
        ("a2py-run", "run"),
        ("a2r-emit", "emit"),
        ("a2c-emit", "emit"),
    ] {
        assert!(
            report
                .results
                .iter()
                .any(|r| r.check_id == check && r.status == Status::Pass),
            "coverage leg `{check}` must be present and green"
        );
    }
}

/// Wrong-oracle RED control on the cover-977 registration: mutating the
/// frozen exit oracle (14 -> 15) must turn the av-native leg RED naming
/// the exit axis, while the sibling ac-native leg stays green.
#[test]
fn ace_m2_p977_cover_wrong_oracle_is_red() {
    let _guard = ACE_M1_CASE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let cases_dir = PathBuf::from(env!("AUTO_LANG_HOST_DIR")).join("test/cases");
    let root = temp_root("cover-977-neg");
    let corpus = root.join("corpus");
    copy_tree(&cases_dir.join("ace-m2/cover-977"), &corpus);
    let doc = corpus.join("cover-977.case.ad");
    let text = std::fs::read_to_string(&doc).unwrap();
    let mutated = text.replacen("exit: 14", "exit: 15", 1);
    assert_ne!(&mutated, &text, "mutation must hit the av-native oracle");
    std::fs::write(&doc, mutated).unwrap();
    let report = run_suite(
        &corpus.join("cover-977.suite.ad"),
        &root.join("out"),
        &Limits::defaults(),
    )
    .expect("mutated cover-977 suite still runs");
    let av = report
        .results
        .iter()
        .find(|r| r.check_id == "av-native")
        .expect("av-native check present");
    assert_eq!(av.status, Status::Fail, "wrong exit must be RED");
    assert!(
        av.mismatches.iter().any(|m| m.observation == "exit"),
        "the failure must name the exit axis: {:?}",
        av.mismatches
    );
    assert!(
        report
            .results
            .iter()
            .any(|r| r.check_id == "ac-native" && r.status == Status::Pass),
        "ac-native stays green under the localized mutation"
    );
}

/// EMIT-AS-RUN control: giving the A2R emission leg an exit expectation
/// must be refused (named error), never silently accepted as a run
/// observation.
#[test]
fn ace_m2_p977_cover_emit_cannot_masquerade_as_run() {
    let _guard = ACE_M1_CASE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let cases_dir = PathBuf::from(env!("AUTO_LANG_HOST_DIR")).join("test/cases");
    let root = temp_root("cover-977-emit-run");
    let corpus = root.join("corpus");
    copy_tree(&cases_dir.join("ace-m2/cover-977"), &corpus);
    let doc = corpus.join("cover-977.case.ad");
    let text = std::fs::read_to_string(&doc).unwrap();
    let mutated = text.replacen(
        "expect: { completion: \"success\", artifacts: [\n        { path: \"main.rs\"",
        "expect: { completion: \"success\", exit: 14, artifacts: [\n        { path: \"main.rs\"",
        1,
    );
    assert_ne!(
        &mutated, &text,
        "mutation must add an exit expectation to the a2r emit leg"
    );
    std::fs::write(&doc, mutated).unwrap();
    let report = run_suite(
        &corpus.join("cover-977.suite.ad"),
        &root.join("out"),
        &Limits::defaults(),
    )
    .expect("mutated cover-977 suite still runs");
    let emit = report
        .results
        .iter()
        .find(|r| r.check_id == "a2r-emit")
        .expect("a2r-emit check present");
    assert_ne!(
        emit.status,
        Status::Pass,
        "an emit leg given an exit expectation must NOT pass (emit cannot masquerade as run); detail: {:?}",
        emit.detail
    );
    let detail = emit.detail.clone().unwrap_or_default();
    assert!(
        detail.contains("success completions only") || detail.contains("emit"),
        "the refusal must be named, got: {detail:?}"
    );
}
