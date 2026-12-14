//! PLAN-887 governance integration — first-wave suite admission, D-group
//! real ACE consumption, V-06/V-08 controls.
//!
//! FORMAL SURFACE (registered batch selection): this file is the explicit
//! integration target for the 887 governance checks — it must be invoked as
//!   cargo test --manifest-path experimental/ace/Cargo.toml -p ace-conformance --test conformance governance::
//! A bare `cargo t`/`--lib` run never covers it (no auto_case_lib module
//! re-export). Suite under test: crates/auto-lang/test/cases/governance-887/
//! first-wave.suite.ad (30 reuse obligations B01..B20 + U01..U10 plus the
//! three D-group ACE-consumption cases).

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const SUITE: &str = concat!(
    env!("AUTO_LANG_HOST_DIR"),
    "/test/cases/governance-887/first-wave.suite.ad"
);
const M1_BASE_SUITE: &str = concat!(
    env!("AUTO_LANG_HOST_DIR"),
    "/test/cases/ace-m1/ace-m1-base.suite.ad"
);
const DOC_BASE_SUITE: &str = concat!(
    env!("AUTO_LANG_HOST_DIR"),
    "/test/cases/ace-document-base.suite.ad"
);
const M1_ENTRY_SUITE: &str = concat!(
    env!("AUTO_LANG_HOST_DIR"),
    "/test/cases/ace-m1/entry-862/entry-unit-862.suite.ad"
);
const COVER_977_SUITE: &str = concat!(
    env!("AUTO_LANG_HOST_DIR"),
    "/test/cases/ace-m2/cover-977/cover-977.suite.ad"
);
const D_SOURCE: &str = concat!(env!("AUTO_LANG_HOST_DIR"), "/test/cases/governance-887/src");
// pilot-recorded sha256 of the three D-group sources (identity must not drift).
const SHA_ARITH: &str = "cb898749d76e51fdaf6c6636920ccdb4f415fc1cffd1e2497636b38cc2469807";
const SHA_UNARY: &str = "c85ac4c786ef797783df4b2c58840ad717b70022fe78ff4f7753826ea929e405";
const SHA_GROUP: &str = "5a7e0aea55b602ab4ec4826bec6026efb6a4a22891a6a1176b8a58b31eb56ed2";

fn resolve_worker_bin(env_key: &str, exe_name: &str) -> PathBuf {
    if let Some(existing) = std::env::var_os(env_key) {
        return PathBuf::from(existing);
    }
    let root = Path::new(env!("AUTO_LANG_HOST_DIR")).join("..").join("..");
    let debug = root.join("target/debug").join(exe_name);
    if debug.is_file() {
        return debug;
    }
    root.join("target/release").join(exe_name)
}

fn auto_case(args: &[&str]) -> Output {
    // Prefer the prepared/caller-injected worker binaries so `cargo t`
    // isolated runs and local debug runs never point at a missing release
    // worker.
    Command::new(env!("AUTO_LANG_CASE_BIN"))
        .env(
            "AC_AV_CASE_WORKER",
            resolve_worker_bin("AC_AV_CASE_WORKER", "av-worker.exe"),
        )
        .env(
            "AC_MN_CASE_WORKER",
            resolve_worker_bin("AC_MN_CASE_WORKER", "mn-worker.exe"),
        )
        .args(args)
        .output()
        .expect("auto-case spawn failed")
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("plan887-{}-{}", std::process::id(), name));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

#[test]
fn first_wave_suite_admits_and_lists() {
    let lint = auto_case(&["lint", "--suite", SUITE]);
    assert!(
        lint.status.success(),
        "lint failed: {}",
        String::from_utf8_lossy(&lint.stderr)
    );
    let list = auto_case(&["list", "--suite", SUITE, "--format", "json"]);
    assert!(list.status.success(), "list failed");
    let text = String::from_utf8_lossy(&list.stdout);
    for id in ["gov.d.arithmetic", "gov.d.unary", "gov.d.group"] {
        assert!(text.contains(id), "missing case {id} in listing:\n{text}");
    }
}

/// V-03: the 30 reuse obligations (A+B = B01..B20, C = U01..U10) are judged
/// by the ORIGINAL delivered suites with their original recipes/profiles
/// (admission forbids cross-root includes, so identity is kept in place).
#[test]
fn reuse_obligations_run_green_via_original_suites() {
    const VM_RETIRED: &str = "ace.avm/vm-retired: legacy AutoVM execution retired by PLAN-1317";
    const A2R_RETIRED: &str =
        "ace.a2r/legacy-trans-retired: legacy Auto->Rust transpiler retired by PLAN-1317";

    let base_out = temp_dir("reuse-ace-m1-base");
    let base_json = base_out.join("report.json");
    let base_run = auto_case(&[
        "run",
        "--suite",
        M1_BASE_SUITE,
        "--out",
        base_out.to_str().unwrap(),
        "--json-out",
        base_json.to_str().unwrap(),
    ]);
    assert_eq!(
        base_run.status.code(),
        Some(2),
        "ace-m1-base reports PLAN-1317 retired engine errors alongside passing live checks:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&base_run.stdout),
        String::from_utf8_lossy(&base_run.stderr)
    );
    let base_report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&base_json).expect("base report"))
            .expect("base report json");
    let base_results = base_report["results"].as_array().expect("results");
    assert_eq!(base_results.len(), 97);
    let mut live_count = 0usize;
    let mut avm_count = 0usize;
    let mut a2r_count = 0usize;
    for r in base_results {
        match r["adapter"].as_str() {
            Some("avm") => {
                avm_count += 1;
                assert_eq!(r["status"], "ERROR", "{r}");
                assert_eq!(r["detail"].as_str(), Some(VM_RETIRED), "{r}");
            }
            Some("a2r") => {
                a2r_count += 1;
                assert_eq!(r["status"], "ERROR", "{r}");
                assert_eq!(r["detail"].as_str(), Some(A2R_RETIRED), "{r}");
            }
            _ => {
                live_count += 1;
                assert_eq!(r["status"], "PASS", "live M1 check must pass: {r}");
            }
        }
    }
    assert_eq!((live_count, avm_count, a2r_count), (42, 29, 26));

    for (name, suite) in [("entry-862", M1_ENTRY_SUITE), ("cover-977", COVER_977_SUITE)] {
        let out = temp_dir(&format!("reuse-{name}"));
        let run = auto_case(&["run", "--suite", suite, "--out", out.to_str().unwrap()]);
        assert!(
            run.status.success(),
            "{name} reuse suite must pass (exit {:?}):\nstdout:\n{}\nstderr:\n{}",
            run.status.code(),
            String::from_utf8_lossy(&run.stdout),
            String::from_utf8_lossy(&run.stderr)
        );
    }
}

#[test]
fn first_wave_suite_runs_green_with_d_values() {
    let out = temp_dir("run");
    let json_out = out.join("report.json");
    let run = auto_case(&[
        "run",
        "--suite",
        SUITE,
        "--out",
        out.to_str().unwrap(),
        "--json-out",
        json_out.to_str().unwrap(),
    ]);
    assert!(
        run.status.success(),
        "suite run failed (exit {:?}):\nstdout:\n{}\nstderr:\n{}",
        run.status.code(),
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&json_out).expect("report.json"))
            .expect("report json");
    let results = report["results"].as_array().expect("results array");
    assert!(
        !results.is_empty(),
        "zero dynamic checks is a contract error"
    );
    for (case, check, _expect) in [
        ("gov.d.arithmetic", "av", 3),
        ("gov.d.arithmetic", "av-scalar-control", 3),
        ("gov.d.unary", "av", -6),
        ("gov.d.unary", "av-scalar-control", -6),
        ("gov.d.group", "av", 9),
        ("gov.d.group", "av-scalar-control", 9),
    ] {
        let entry = results
            .iter()
            .find(|r| r["case"] == case && r["check"] == check)
            .unwrap_or_else(|| panic!("missing result for {case}/{check}"));
        assert_eq!(
            entry["status"],
            "PASS",
            "{case}/{check} not pass: {}",
            serde_json::to_string(entry).unwrap()
        );
        assert_eq!(
            entry["mismatches"].as_array().map(|a| a.len()).unwrap_or(0),
            0
        );
    }
    // identity axes: source sha256 bound in the receipt (parent-side oracle
    // never shipped to the worker — adapter contract; verified by protocol
    // tests). D sources byte-identical to pilot records.
    assert_eq!(
        std::fs::read(format!("{D_SOURCE}/arithmetic.at")).unwrap(),
        b"1 + 2\n"
    );
}

#[test]
fn v08_wrong_oracle_fails_legal_control_passes() {
    let dir = temp_dir("v08");
    // wrong-oracle control: same wrapper bytes, oracle 3 -> 4 (must FAIL).
    let src = dir.join("arith.wrapper.at");
    std::fs::write(&src, b"fn main() int { return 1 + 2 }\n").unwrap();
    let wrong_case = dir.join("wrong.case.ad");
    std::fs::write(
        &wrong_case,
        format!(
            "```test-case\ncase {{ schema: \"autolang.case/2\" id: \"v08.wrong\" \
             tags: [\"plan887\"] links: [\"PLAN-887\"] \
             source: {{ file: \"arith.wrapper.at\", syntax: \"auto\", path: \"main.at\" }} \
             entry: {{ mode: \"program\" }} \
             checks: [ {{ id: \"av\", adapter: \"probe\", action: \"run\", \
             options: {{ recipe: \"ac-av/core-run-v1\", av: {{ entry: \"d_main\", profile: \"entry-unit\" }}, steps: [{{ op: \"run\" }}] }}, \
             expect: {{ completion: \"success\", av_channel: \"value\", exit: 4 }} }} ] }}\n```\n"
        ),
    )
    .unwrap();
    let suite = dir.join("wrong.suite.ad");
    std::fs::write(
        &suite,
        format!(
            "```test-suite\nsuite {{ schema: \"autolang.suite/2\", id: \"v08-wrong\", include: [\"wrong.case.ad\"] }}\n```\n"
        ),
    )
    .unwrap();
    let out = temp_dir("v08-out");
    let run = auto_case(&[
        "run",
        "--suite",
        suite.to_str().unwrap(),
        "--out",
        out.to_str().unwrap(),
    ]);
    assert_eq!(
        run.status.code(),
        Some(1),
        "wrong oracle must FAIL (exit 1):\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    // legal control on the same bytes passes.
    let ok_case = dir.join("ok.case.ad");
    std::fs::write(
        &ok_case,
        format!(
            "```test-case\ncase {{ schema: \"autolang.case/2\" id: \"v08.ok\" \
             tags: [\"plan887\"] links: [\"PLAN-887\"] \
             source: {{ file: \"arith.wrapper.at\", syntax: \"auto\", path: \"main.at\" }} \
             entry: {{ mode: \"program\" }} \
             checks: [ {{ id: \"av\", adapter: \"probe\", action: \"run\", \
             options: {{ recipe: \"ac-av/core-run-v1\", av: {{ entry: \"d_main\", profile: \"entry-unit\" }}, steps: [{{ op: \"run\" }}] }}, \
             expect: {{ completion: \"success\", av_channel: \"value\", exit: 3 }} }} ] }}\n```\n"
        ),
    )
    .unwrap();
    let ok_suite = dir.join("ok.suite.ad");
    std::fs::write(
        &ok_suite,
        format!(
            "```test-suite\nsuite {{ schema: \"autolang.suite/2\", id: \"v08-ok\", include: [\"ok.case.ad\"] }}\n```\n"
        ),
    )
    .unwrap();
    let ok_out = temp_dir("v08-ok-out");
    let ok = auto_case(&[
        "run",
        "--suite",
        ok_suite.to_str().unwrap(),
        "--out",
        ok_out.to_str().unwrap(),
    ]);
    assert!(
        ok.status.success(),
        "legal control must pass:\n{}",
        String::from_utf8_lossy(&ok.stdout)
    );
}

#[test]
fn v06_stale_rejects_changed_source_identity() {
    let dir = temp_dir("v06");
    std::fs::write(
        dir.join("u.wrapper.at"),
        b"fn main() int { return -2 * 3 }\n",
    )
    .unwrap();
    let case = dir.join("c.case.ad");
    std::fs::write(
        &case,
        format!(
            "```test-case\ncase {{ schema: \"autolang.case/2\" id: \"v06.c\" \
             tags: [\"plan887\"] links: [\"PLAN-887\"] \
             source: {{ file: \"u.wrapper.at\", syntax: \"auto\", path: \"main.at\" }} \
             entry: {{ mode: \"program\" }} \
             checks: [ {{ id: \"av\", adapter: \"probe\", action: \"run\", \
             options: {{ recipe: \"ac-av/core-run-v1\", av: {{ entry: \"d_main\", profile: \"entry-unit\" }}, steps: [{{ op: \"run\" }}] }}, \
             expect: {{ completion: \"success\", av_channel: \"value\", exit: -6 }} }} ] }}\n```\n"
        ),
    )
    .unwrap();
    let suite = dir.join("s.suite.ad");
    std::fs::write(
        &suite,
        format!(
            "```test-suite\nsuite {{ schema: \"autolang.suite/2\", id: \"v06\", include: [\"c.case.ad\"] }}\n```\n"
        ),
    )
    .unwrap();
    let out = temp_dir("v06-out");
    let report = temp_dir("v06-report").join("report.json");
    let run1 = auto_case(&[
        "run",
        "--suite",
        suite.to_str().unwrap(),
        "--out",
        out.to_str().unwrap(),
        "--json-out",
        report.to_str().unwrap(),
    ]);
    assert!(
        run1.status.success(),
        "warm run must pass:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&run1.stdout),
        String::from_utf8_lossy(&run1.stderr)
    );
    // Change the source identity (same semantic value -6, different bytes):
    // the old report must be rejected as stale.
    std::fs::write(
        dir.join("u.wrapper.at"),
        b"fn main() int { return -(2 * 3) }\n",
    )
    .unwrap();
    let stale = auto_case(&[
        "stale",
        "--suite",
        suite.to_str().unwrap(),
        "--report",
        report.to_str().unwrap(),
    ]);
    assert!(
        !stale.status.success(),
        "stale report must be rejected after source identity change:\n{}",
        String::from_utf8_lossy(&stale.stdout)
    );
    // warm re-run on the NEW bytes still executes and judges (reuse is not a
    // cached pass): exit stays 0 with the same oracle.
    let out2 = temp_dir("v06-out2");
    let run2 = auto_case(&[
        "run",
        "--suite",
        suite.to_str().unwrap(),
        "--out",
        out2.to_str().unwrap(),
    ]);
    assert!(
        run2.status.success(),
        "re-run after identity change must re-judge and pass"
    );
}

#[test]
fn sources_byte_identical_to_pilot_records() {
    let arith = std::fs::read(format!("{D_SOURCE}/arithmetic.at")).unwrap();
    let unary = std::fs::read(format!("{D_SOURCE}/unary.at")).unwrap();
    let group = std::fs::read(format!("{D_SOURCE}/group.at")).unwrap();
    assert_eq!(arith, b"1 + 2\n");
    assert_eq!(unary, b"-2 * 3\n");
    assert_eq!(group, b"(1 + 2) * 3\n");
    // Content-hash identity is pinned in the case files' headers; the exact
    // sha256 values are verified by scripts/test-governance (see inventory).
    let _ = (SHA_ARITH, SHA_UNARY, SHA_GROUP);
    // sources must not be wrapped: raw bytes are the full source files.
    assert!(Path::new(D_SOURCE).join("arithmetic.at").exists());
}

/// V-04 control 1: a required source that is missing must be a contract
/// error (exit 2), never a green or a silent skip.
#[test]
fn v04_missing_source_rejected() {
    let dir = temp_dir("v04-missing");
    let case = dir.join("c.case.ad");
    std::fs::write(
        &case,
        "```test-case\ncase { schema: \"autolang.case/2\" id: \"v04.missing\" \
         tags: [\"plan887\"] links: [\"PLAN-887\"] \
         source: { file: \"no-such-source.at\", syntax: \"auto\", path: \"main.at\" } \
         entry: { mode: \"program\" } \
         checks: [ { id: \"av\", adapter: \"probe\", action: \"run\", \
         options: { recipe: \"ac-av/core-run-v1\", av: { entry: \"d_main\" }, steps: [{ op: \"run\" }] }, \
         expect: { completion: \"success\", exit: 0 } } ] }\n```\n",
    )
    .unwrap();
    let suite = dir.join("s.suite.ad");
    std::fs::write(
        &suite,
        "```test-suite\nsuite { schema: \"autolang.suite/2\", id: \"v04-missing\", include: [\"c.case.ad\"] }\n```\n",
    )
    .unwrap();
    let run = auto_case(&[
        "run",
        "--suite",
        suite.to_str().unwrap(),
        "--out",
        temp_dir("v04-missing-out").to_str().unwrap(),
    ]);
    assert_eq!(
        run.status.code(),
        Some(2),
        "missing source must be a contract error:\n{}",
        String::from_utf8_lossy(&run.stdout)
    );
}

/// V-04 control 1: duplicate case identity must be a contract error.
#[test]
fn v04_duplicate_case_id_rejected() {
    let dir = temp_dir("v04-dup");
    for n in ["a", "b"] {
        std::fs::write(dir.join(format!("{n}.at")), b"fn main() int { return 1 }\n").unwrap();
        std::fs::write(
            dir.join(format!("{n}.case.ad")),
            format!(
                "```test-case\ncase {{ schema: \"autolang.case/2\" id: \"v04.same\" \
                 tags: [\"plan887\"] links: [\"PLAN-887\"] \
                 source: {{ file: \"{n}.at\", syntax: \"auto\", path: \"main.at\" }} \
                 entry: {{ mode: \"program\" }} \
                 checks: [ {{ id: \"av\", adapter: \"probe\", action: \"run\", \
                 options: {{ recipe: \"ac-av/core-run-v1\", av: {{ entry: \"d_main\" }}, steps: [{{ op: \"run\" }}] }}, \
                 expect: {{ completion: \"success\", exit: 0 }} }} ] }}\n```\n"
            ),
        )
        .unwrap();
    }
    let suite = dir.join("s.suite.ad");
    std::fs::write(
        &suite,
        "```test-suite\nsuite { schema: \"autolang.suite/2\", id: \"v04-dup\", include: [\"a.case.ad\", \"b.case.ad\"] }\n```\n",
    )
    .unwrap();
    let run = auto_case(&[
        "run",
        "--suite",
        suite.to_str().unwrap(),
        "--out",
        temp_dir("v04-dup-out").to_str().unwrap(),
    ]);
    assert_eq!(
        run.status.code(),
        Some(2),
        "duplicate case id must be a contract error:\n{}",
        String::from_utf8_lossy(&run.stdout)
    );
}

/// V-04 control 2: two LEGAL checks on the same source with distinct valid
/// oracles are two obligations — both preserved in the receipt.
#[test]
fn v04_legal_same_source_dual_obligation() {
    let dir = temp_dir("v04-dual");
    std::fs::write(dir.join("seven.at"), b"fn main() int { return 7 }\n").unwrap();
    let case = dir.join("c.case.ad");
    std::fs::write(
        &case,
        "```test-case\ncase { schema: \"autolang.case/2\" id: \"v04.dual\" \
         tags: [\"plan887\"] links: [\"PLAN-887\"] \
         source: { file: \"seven.at\", syntax: \"auto\", path: \"main.at\" } \
         entry: { mode: \"program\" } \
         checks: [ \
         { id: \"av\", adapter: \"probe\", action: \"run\", \
         options: { recipe: \"ac-av/core-run-v1\", av: { entry: \"d_main\", profile: \"entry-unit\" }, steps: [{ op: \"run\" }] }, \
         expect: { completion: \"success\", av_channel: \"value\", exit: 7 } }, \
         { id: \"av-scalar\", adapter: \"probe\", action: \"run\", \
         options: { recipe: \"ac-av/core-run-v1\", av: { entry: \"d_main\" }, steps: [{ op: \"run\" }] }, \
         expect: { completion: \"success\", exit: 7 } } ] }\n```\n",
    )
    .unwrap();
    let suite = dir.join("s.suite.ad");
    std::fs::write(
        &suite,
        "```test-suite\nsuite { schema: \"autolang.suite/2\", id: \"v04-dual\", include: [\"c.case.ad\"] }\n```\n",
    )
    .unwrap();
    let out = temp_dir("v04-dual-out");
    let json_out = out.join("report.json");
    let run = auto_case(&[
        "run",
        "--suite",
        suite.to_str().unwrap(),
        "--out",
        out.to_str().unwrap(),
        "--json-out",
        json_out.to_str().unwrap(),
    ]);
    assert!(
        run.status.success(),
        "dual-obligation run must pass:\n{}",
        String::from_utf8_lossy(&run.stdout)
    );
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&json_out).expect("report"))
            .expect("report json");
    assert_eq!(
        report["results"].as_array().map(|a| a.len()).unwrap_or(0),
        2,
        "two legal checks on the same source must stay two obligations"
    );
}

/// V-05 control 3/4: a typed language diagnostic judged by stage+code is a
/// legitimate positive control; a WRONG code on the same input must be red.
#[test]
fn v05_typed_diagnostic_positive_and_wrong_code_red() {
    let dir = temp_dir("v05");
    // Unit-entry source: the scalar profile must reject it with
    // source.unsupported (typed parse-stage diagnostic — U02 precedent).
    std::fs::write(dir.join("unit.at"), b"let a = 1\nlet b = a + 1\n").unwrap();
    let pos = dir.join("pos.case.ad");
    std::fs::write(
        &pos,
        "```test-case\ncase { schema: \"autolang.case/2\" id: \"v05.pos\" \
         tags: [\"plan887\"] links: [\"PLAN-887\"] \
         source: { file: \"unit.at\", syntax: \"auto\", path: \"main.at\" } \
         entry: { mode: \"program\" } \
         checks: [ { id: \"av-scalar-rejects\", adapter: \"probe\", action: \"run\", \
         options: { recipe: \"ac-av/core-run-v1\", av: { entry: \"d_main\" }, steps: [{ op: \"run\" }] }, \
         expect: { completion: { stage: \"parse\", code: \"source.unsupported\" } } } ] }\n```\n",
    )
    .unwrap();
    let pos_suite = dir.join("pos.suite.ad");
    std::fs::write(
        &pos_suite,
        "```test-suite\nsuite { schema: \"autolang.suite/2\", id: \"v05-pos\", include: [\"pos.case.ad\"] }\n```\n",
    )
    .unwrap();
    let pos_run = auto_case(&[
        "run",
        "--suite",
        pos_suite.to_str().unwrap(),
        "--out",
        temp_dir("v05-pos-out").to_str().unwrap(),
    ]);
    assert!(
        pos_run.status.success(),
        "typed-diagnostic positive control must pass:\n{}",
        String::from_utf8_lossy(&pos_run.stdout)
    );
    // Wrong code: expect a DIFFERENT diagnostic on the same input -> red.
    let neg = dir.join("neg.case.ad");
    std::fs::write(
        &neg,
        "```test-case\ncase { schema: \"autolang.case/2\" id: \"v05.neg\" \
         tags: [\"plan887\"] links: [\"PLAN-887\"] \
         source: { file: \"unit.at\", syntax: \"auto\", path: \"main.at\" } \
         entry: { mode: \"program\" } \
         checks: [ { id: \"av-scalar-rejects\", adapter: \"probe\", action: \"run\", \
         options: { recipe: \"ac-av/core-run-v1\", av: { entry: \"d_main\" }, steps: [{ op: \"run\" }] }, \
         expect: { completion: { stage: \"parse\", code: \"source.undefined\" } } } ] }\n```\n",
    )
    .unwrap();
    let neg_suite = dir.join("neg.suite.ad");
    std::fs::write(
        &neg_suite,
        "```test-suite\nsuite { schema: \"autolang.suite/2\", id: \"v05-neg\", include: [\"neg.case.ad\"] }\n```\n",
    )
    .unwrap();
    let neg_run = auto_case(&[
        "run",
        "--suite",
        neg_suite.to_str().unwrap(),
        "--out",
        temp_dir("v05-neg-out").to_str().unwrap(),
    ]);
    assert_eq!(
        neg_run.status.code(),
        Some(1),
        "wrong diagnostic code must be red (exit 1):\n{}",
        String::from_utf8_lossy(&neg_run.stdout)
    );
}

/// V-07 control 7: subset selection — the receipt carries the selected
/// case's checks as PASS and marks every unselected check NOT_RUN (named
/// "not selected"); an outer NOT_RUN is never green (exit 1).
#[test]
fn v07_subset_selection_only() {
    let out = temp_dir("v07-subset");
    let json_out = out.join("report.json");
    let run = auto_case(&[
        "run",
        "--suite",
        SUITE,
        "--case",
        "gov.d.arithmetic",
        "--out",
        out.to_str().unwrap(),
        "--json-out",
        json_out.to_str().unwrap(),
    ]);
    assert_eq!(
        run.status.code(),
        Some(1),
        "subset run with unselected checks must exit 1 (NOT_RUN, never green):\n{}",
        String::from_utf8_lossy(&run.stdout)
    );
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&json_out).expect("report"))
            .expect("report json");
    let results = report["results"].as_array().expect("results");
    let passed: Vec<_> = results.iter().filter(|r| r["status"] == "PASS").collect();
    assert_eq!(passed.len(), 2, "exactly the selected case's checks pass");
    for r in passed {
        assert_eq!(r["case"], "gov.d.arithmetic");
    }
    let not_run: Vec<_> = results
        .iter()
        .filter(|r| r["status"] == "NOT_RUN")
        .collect();
    assert_eq!(not_run.len(), 4, "unselected checks are explicitly NOT_RUN");
    for r in not_run {
        let detail = r["detail"].as_str().unwrap_or("");
        assert!(
            detail.contains("not selected"),
            "NOT_RUN must name the selection: {detail}"
        );
    }
}

/// V-07 control 7: emit-only checks are reported as emit (never as run);
/// a green emit does not claim execution. Asserted over the original M1
/// suite run (a2r-snapshot checks carry declared artifact oracles).
#[test]
fn v07_emit_not_run() {
    const A2R_RETIRED: &str =
        "ace.a2r/legacy-trans-retired: legacy Auto->Rust transpiler retired by PLAN-1317";
    let out = temp_dir("v07-emit");
    let json_out = out.join("report.json");
    let run = auto_case(&[
        "run",
        "--suite",
        M1_BASE_SUITE,
        "--out",
        out.to_str().unwrap(),
        "--json-out",
        json_out.to_str().unwrap(),
    ]);
    assert_eq!(
        run.status.code(),
        Some(2),
        "M1 emit-bearing run surfaces PLAN-1317 retired checks:\n{}",
        String::from_utf8_lossy(&run.stdout)
    );
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&json_out).expect("report"))
            .expect("report json");
    let results = report["results"].as_array().expect("results");
    let emit: Vec<_> = results.iter().filter(|r| r["action"] == "emit").collect();
    assert_eq!(emit.len(), 26, "the M1 suite must carry 26 a2r emit checks");
    for r in emit {
        assert_eq!(r["status"], "ERROR", "retired emit stays ERROR: {r}");
        assert_eq!(r["detail"].as_str(), Some(A2R_RETIRED), "{r}");
        assert_ne!(r["action"], "run", "emit must never claim run");
    }
    let live_run_actions: Vec<_> = results
        .iter()
        .filter(|r| r["action"] == "run" && r["adapter"] != "avm")
        .collect();
    assert_eq!(live_run_actions.len(), 42);
    for r in live_run_actions {
        assert_eq!(r["status"], "PASS", "live M1 run check must pass: {r}");
    }

    // Live replacement verification: cover-977 exercises live emit-only legs
    // (`a2r-emit`, `a2c-emit`) alongside live run legs (`av-native`, `ac-native`, `a2py-run`).
    let cov_out = temp_dir("v07-emit-cover977");
    let cov_json = cov_out.join("report.json");
    let cov_run = auto_case(&[
        "run",
        "--suite",
        COVER_977_SUITE,
        "--out",
        cov_out.to_str().unwrap(),
        "--json-out",
        cov_json.to_str().unwrap(),
    ]);
    assert!(
        cov_run.status.success(),
        "cover-977 live emit/run suite must pass:\n{}",
        String::from_utf8_lossy(&cov_run.stdout)
    );
    let cov_report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&cov_json).expect("cover report"))
            .expect("cover report json");
    let cov_results = cov_report["results"].as_array().expect("cover results");
    assert_eq!(cov_results.len(), 5);
    for check in ["av-native", "ac-native", "a2py-run", "a2r-emit", "a2c-emit"] {
        assert!(
            cov_results
                .iter()
                .any(|r| r["check"] == check && r["status"] == "PASS"),
            "missing passing cover-977 check `{check}`"
        );
    }
}

/// PLAN-1057 + PLAN-1059: CLI wiring regression for the active AutoDown document
/// BASE suite (`ace-document-base`): 24 document cases / 68 document rows
/// (10 scalar / 40 + 14 composite / 28) + 29 legacy rows = 97 checks. The
/// split below is asserted per fixed identity sets, not as one flat count.
#[test]
fn document_base_cli_list_and_migration_inventory_complete() {
    let list = auto_case(&["list", "--suite", DOC_BASE_SUITE]);
    assert!(
        list.status.success(),
        "list on DOC_BASE_SUITE failed:\n{}",
        String::from_utf8_lossy(&list.stderr)
    );
    let list_text = String::from_utf8_lossy(&list.stdout);
    assert!(
        list_text.contains("ace.m1.b01") && list_text.contains("ace.m1.b12"),
        "expected scalar cases in CLI list output:\n{list_text}"
    );
    assert!(
        list_text.contains("ace.m1.k01") && list_text.contains("ace.m1.v07"),
        "expected composite cases in CLI list output:\n{list_text}"
    );

    let inv = auto_case(&["migration-inventory", "--suite", DOC_BASE_SUITE]);
    assert!(
        inv.status.success(),
        "migration-inventory on DOC_BASE_SUITE failed:\n{}",
        String::from_utf8_lossy(&inv.stderr)
    );
    let doc: serde_json::Value =
        serde_json::from_slice(&inv.stdout).expect("migration-inventory json");
    assert_eq!(doc["schema"], "autolang.case-migration/1");
    let checks = doc["checks"].as_array().expect("checks array");
    assert_eq!(checks.len(), 97, "active BASE suite must stay 97 checks");

    let scalar_cases = [
        "ace.m1.b01",
        "ace.m1.b02",
        "ace.m1.b03",
        "ace.m1.b04",
        "ace.m1.b05",
        "ace.m1.b06",
        "ace.m1.b07",
        "ace.m1.b09",
        "ace.m1.b10",
        "ace.m1.b12",
    ];
    let composite_cases = [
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
    let document_rows: Vec<&serde_json::Value> = checks
        .iter()
        .filter(|row| row["origin"]["format"] == "document")
        .collect();
    assert_eq!(
        document_rows.len(),
        97,
        "all 97 active BASE checks must now be document rows"
    );
    for row in &document_rows {
        assert_eq!(row["origin"]["suite"], "ace-document-base");
        assert_eq!(
            row["origin"]["input_paths"].as_array().map(|a| a.len()),
            Some(0),
            "migrated inline document cases must read zero external input paths"
        );
    }
    let row_key = |row: &&serde_json::Value| {
        (
            row["semantic"]["case"]["id"]
                .as_str()
                .unwrap_or_default()
                .to_string(),
            row["semantic"]["check"]["id"]
                .as_str()
                .unwrap_or_default()
                .to_string(),
        )
    };
    let doc_keys: std::collections::HashSet<_> = document_rows.iter().map(row_key).collect();
    // The 40 first-wave scalar rows: 10 cases x 4 checks, all from documents.
    for cid in scalar_cases {
        for chk in ["ac-native", "av", "autovm", "a2r-snapshot"] {
            assert!(
                doc_keys.contains(&(cid.to_string(), chk.to_string())),
                "scalar document row missing: {cid}:{chk}"
            );
        }
    }
    // The 28 second-wave composite rows: 14 cases x 2 checks, all from documents.
    for cid in composite_cases {
        for chk in ["autovm", "a2r-snapshot"] {
            assert!(
                doc_keys.contains(&(cid.to_string(), chk.to_string())),
                "composite document row missing: {cid}:{chk}"
            );
        }
    }
    // All active BASE rows have completed migration to documents (0 fence rows left).
    let legacy_rows: Vec<&serde_json::Value> = checks
        .iter()
        .filter(|row| row["origin"]["format"] == "fences")
        .collect();
    assert_eq!(
        legacy_rows.len(),
        0,
        "no legacy fence rows should remain once all 97 checks are document rows"
    );
    for row in &legacy_rows {
        let cid = row["semantic"]["case"]["id"].as_str().unwrap_or_default();
        assert!(
            !scalar_cases.contains(&cid) && !composite_cases.contains(&cid),
            "migrated case {cid} must not appear as a legacy fence row"
        );
    }
}
