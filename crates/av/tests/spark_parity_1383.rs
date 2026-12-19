//! PLAN-1383: Spark ARM64 Linux native AV same-source parity & refusal controls.
#![cfg(all(target_os = "linux", target_arch = "aarch64"))]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

static SEQ: AtomicU64 = AtomicU64::new(0);

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn temp_case_dir(tag: &str) -> PathBuf {
    let id = SEQ.fetch_add(1, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "spark1383_av_{tag}_{}_{}_{}",
        std::process::id(),
        nanos,
        id
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn assert_elf64_aarch64(path: &Path) {
    let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    assert!(bytes.len() >= 20, "ELF too short: {}", path.display());
    assert_eq!(
        &bytes[0..7],
        b"\x7fELF\x02\x01\x01",
        "not LE ELF64: {}",
        path.display()
    );
    let machine = u16::from_le_bytes([bytes[18], bytes[19]]);
    assert_eq!(
        machine,
        183,
        "expected AArch64 e_machine=183 for {}",
        path.display()
    );
}

fn auto_case_bin() -> PathBuf {
    let p = std::env::var_os("AUTO_FIXED_CASE_PARENT")
        .map(PathBuf::from)
        .unwrap_or_else(|| workspace_root().join("target/debug/auto-case"));
    assert!(p.is_file(), "auto-case binary missing: {}", p.display());
    assert_elf64_aarch64(&p);
    p
}

fn av_worker_bin() -> PathBuf {
    let p = std::env::var_os("AC_AV_CASE_WORKER")
        .map(PathBuf::from)
        .unwrap_or_else(|| workspace_root().join("target/debug/av-worker"));
    assert!(p.is_file(), "av-worker binary missing: {}", p.display());
    assert_elf64_aarch64(&p);
    p
}

fn write_mini_suite(dir: &Path, name: &str, case_body: &str) -> PathBuf {
    let suite_dir = dir.join("suite");
    std::fs::create_dir_all(&suite_dir).unwrap();
    std::fs::write(suite_dir.join("case.case.ad"), case_body).unwrap();
    let suite_path = suite_dir.join("mini.suite.ad");
    std::fs::write(
        &suite_path,
        format!(
            "```test-suite\nsuite {{ schema: \"autolang.suite/2\", id: \"{name}\", include: [\"case.case.ad\"] }}\n```\n"
        ),
    )
    .unwrap();
    suite_path
}

fn run_auto_case(
    suite: &Path,
    case_id: &str,
    out_dir: &Path,
    worker_override: Option<&Path>,
) -> Output {
    let worker = worker_override
        .map(PathBuf::from)
        .unwrap_or_else(av_worker_bin);
    Command::new(auto_case_bin())
        .current_dir(workspace_root())
        .env("AC_AV_CASE_WORKER", &worker)
        .args(["run", "--suite"])
        .arg(suite)
        .args(["--case", case_id, "--target", "av", "--out"])
        .arg(out_dir)
        .output()
        .expect("spawn auto-case")
}

fn find_named_file(root: &Path, name: &str) -> Option<PathBuf> {
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.file_name().and_then(|n| n.to_str()) == Some(name) {
                return Some(path);
            }
        }
    }
    None
}

fn read_report_json(out_dir: &Path) -> String {
    let path = out_dir.join("report.json");
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

fn read_probe_receipt(out_dir: &Path) -> String {
    let path = find_named_file(out_dir, "probe-receipt.json")
        .unwrap_or_else(|| panic!("probe-receipt.json missing under {}", out_dir.display()));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

#[test]
fn spark_1383_av_1078_aba_distinguishes_values() {
    let dir = temp_case_dir("1078_aba");
    let make_case = |expr: &str, expected: i32| {
        format!(
            "## Case: baseline\nid: \"av.parity.1078.baseline-value\"\nentry-mode: \"program\"\n\n### Auto\npath: \"main.at\"\n\n```auto\nfn main() int {{ return {expr} }}\n```\n\n### Probe av\nrecipe: \"ac-av/language-source-run-v1\"\nentry: \"d_main\"\ncaps: [\"ac.source.language.av/v1\", \"console.stdout\", \"console.stderr\"]\nexit: {expected}\n"
        )
    };
    let s_a = write_mini_suite(&dir.join("a"), "s1078a", &make_case("2 + 3 * 4", 14));
    let out_a_dir = dir.join("out_a");
    let out_a = run_auto_case(&s_a, "av.parity.1078.baseline-value", &out_a_dir, None);
    assert!(
        out_a.status.success(),
        "A pass failed: {}",
        String::from_utf8_lossy(&out_a.stderr)
    );
    let rep_a = read_report_json(&out_a_dir);
    assert!(rep_a.contains("\"PASS\": 1"), "expected PASS=1 in {rep_a}");
    assert!(
        rep_a.contains("\"exit_code\": 14"),
        "expected exit_code 14 in {rep_a}"
    );

    let s_bad = write_mini_suite(&dir.join("bad"), "s1078bad", &make_case("2 + 3 * 5", 14));
    let out_bad_dir = dir.join("out_bad");
    let out_bad = run_auto_case(&s_bad, "av.parity.1078.baseline-value", &out_bad_dir, None);
    assert!(
        !out_bad.status.success(),
        "mutated source with stale oracle 14 must fail"
    );
    let rep_bad = read_report_json(&out_bad_dir);
    assert!(
        rep_bad.contains("\"FAIL\": 1"),
        "expected FAIL=1 in {rep_bad}"
    );
    assert!(
        rep_bad.contains("\"exit_code\": 17")
            && rep_bad.contains("expected \\\"14\\\"")
            && rep_bad.contains("Some(17)"),
        "stale oracle failure must report 17 vs 14: {rep_bad}"
    );

    let s_good = write_mini_suite(&dir.join("good"), "s1078good", &make_case("2 + 3 * 5", 17));
    let out_good_dir = dir.join("out_good");
    let out_good = run_auto_case(
        &s_good,
        "av.parity.1078.baseline-value",
        &out_good_dir,
        None,
    );
    assert!(
        out_good.status.success(),
        "B pass failed: {}",
        String::from_utf8_lossy(&out_good.stderr)
    );
    let rep_good = read_report_json(&out_good_dir);
    assert!(
        rep_good.contains("\"PASS\": 1"),
        "expected PASS=1 in {rep_good}"
    );
    assert!(
        rep_good.contains("\"exit_code\": 17"),
        "expected exit_code 17 in {rep_good}"
    );

    let out_a2_dir = dir.join("out_a2");
    let out_a2 = run_auto_case(&s_a, "av.parity.1078.baseline-value", &out_a2_dir, None);
    assert!(out_a2.status.success(), "A restore failed");
    let rep_a2 = read_report_json(&out_a2_dir);
    assert!(
        rep_a2.contains("\"PASS\": 1"),
        "expected PASS=1 in {rep_a2}"
    );
    assert!(
        rep_a2.contains("\"exit_code\": 14"),
        "expected restored exit_code 14 in {rep_a2}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn spark_1383_av_1085_multifile_sibling_and_missing_module() {
    let dir = temp_case_dir("1085_multi");
    let make_case = |lib_block: &str, expected: i32| {
        format!(
            "## Case: multi\nid: \"av.parity.1085.multifile-call\"\nentry-mode: \"program\"\n\n### Auto\npath: \"main.at\"\n\n```auto\nuse lib.answer\nfn main() int {{ return answer() }}\n```\n\n{lib_block}### Probe av\nrecipe: \"ac-av/language-source-run-v1\"\nentry: \"d_main\"\ncaps: [\"ac.source.language.av/v1\", \"console.stdout\", \"console.stderr\"]\nexit: {expected}\n"
        )
    };
    let lib42 = "#### lib.at\n```auto\npub fn answer() int { return 42 }\n```\n\n";
    let lib43 = "#### lib.at\n```auto\npub fn answer() int { return 43 }\n```\n\n";

    let s42 = write_mini_suite(&dir.join("orig"), "s1085_42", &make_case(lib42, 42));
    let out42_dir = dir.join("out42");
    assert!(
        run_auto_case(&s42, "av.parity.1085.multifile-call", &out42_dir, None)
            .status
            .success()
    );
    let rec42 = read_probe_receipt(&out42_dir);
    assert!(
        rec42.contains("\"value\": 42"),
        "expected value 42 in {rec42}"
    );
    assert!(
        rec42.contains("\"outcome\": \"success\""),
        "expected success in {rec42}"
    );
    assert!(
        rec42.contains("\"store_writes\": 2"),
        "expected 2 module store_writes in {rec42}"
    );

    let s43_bad = write_mini_suite(&dir.join("bad"), "s1085_43b", &make_case(lib43, 42));
    let out43b_dir = dir.join("out43b");
    assert!(
        !run_auto_case(&s43_bad, "av.parity.1085.multifile-call", &out43b_dir, None)
            .status
            .success()
    );
    let rep43b = read_report_json(&out43b_dir);
    assert!(
        rep43b.contains("\"FAIL\": 1")
            && rep43b.contains("\"exit_code\": 43")
            && rep43b.contains("Some(43)"),
        "expected sibling edit mismatch 43 vs 42: {rep43b}"
    );

    let s43_good = write_mini_suite(&dir.join("good"), "s1085_43g", &make_case(lib43, 43));
    let out43g_dir = dir.join("out43g");
    assert!(run_auto_case(
        &s43_good,
        "av.parity.1085.multifile-call",
        &out43g_dir,
        None
    )
    .status
    .success());
    let rec43g = read_probe_receipt(&out43g_dir);
    assert!(
        rec43g.contains("\"value\": 43"),
        "expected value 43 in {rec43g}"
    );
    assert!(
        rec43g.contains("\"store_writes\": 2"),
        "expected 2 module store_writes in {rec43g}"
    );

    let s_miss = write_mini_suite(&dir.join("miss"), "s1085_miss", &make_case("", 42));
    let out_miss_dir = dir.join("out_miss");
    let out_miss = run_auto_case(
        &s_miss,
        "av.parity.1085.multifile-call",
        &out_miss_dir,
        None,
    );
    assert!(
        !out_miss.status.success(),
        "missing sibling module must fail"
    );
    let rep_miss = read_report_json(&out_miss_dir);
    let rec_miss = read_probe_receipt(&out_miss_dir);
    assert!(
        rep_miss.contains("\"FAIL\": 1") && rep_miss.contains("source.unsupported"),
        "expected frontend rejection source.unsupported in {rep_miss}"
    );
    assert!(
        rec_miss.contains("\"outcome\": \"diag\"")
            && rec_miss.contains("\"stage\": \"text\"")
            && rec_miss.contains("\"code\": \"source.unsupported\""),
        "expected diag text/source.unsupported receipt in {rec_miss}"
    );

    // Restore original multi-file suite after missing-sibling rejection.
    let out42_restore_dir = dir.join("out42_restore");
    let out42_restore = run_auto_case(
        &s42,
        "av.parity.1085.multifile-call",
        &out42_restore_dir,
        None,
    );
    assert!(
        out42_restore.status.success(),
        "restore 42 after missing-sibling failure failed: {}",
        String::from_utf8_lossy(&out42_restore.stderr)
    );
    let rec42_r = read_probe_receipt(&out42_restore_dir);
    assert!(
        rec42_r.contains("\"value\": 42"),
        "expected restored value 42 in {rec42_r}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn spark_1383_av_1365_ct_denial_and_1090_capture() {
    let dir = temp_case_dir("1365_1090");
    let suite = workspace_root().join("crates/auto-lang/test/cases/language.suite.ad");
    for case_id in [
        "av.parity.1365.real-cte-call-changed-input",
        "av.parity.1365.branch-selected-ct-io-denied",
        "av.parity.1090.owned-capture",
        "av.parity.1090.wait-chain-interleave",
    ] {
        let out = run_auto_case(&suite, case_id, &dir.join(case_id), None);
        assert!(
            out.status.success(),
            "AV canonical case {case_id} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn spark_1383_av_missing_and_wrong_elf_worker_rejected() {
    let dir = temp_case_dir("neg_worker");
    let suite = write_mini_suite(
        &dir.join("s"),
        "s_neg",
        "## Case: base\nid: \"av.parity.1078.baseline-value\"\nentry-mode: \"program\"\n\n### Auto\npath: \"main.at\"\n\n```auto\nfn main() int { return 2 + 3 * 4 }\n```\n\n### Probe av\nrecipe: \"ac-av/language-source-run-v1\"\nentry: \"d_main\"\ncaps: [\"ac.source.language.av/v1\", \"console.stdout\", \"console.stderr\"]\nexit: 14\n",
    );
    let missing = dir.join("missing-av-worker");
    let out_miss = run_auto_case(
        &suite,
        "av.parity.1078.baseline-value",
        &dir.join("out_miss"),
        Some(&missing),
    );
    assert!(!out_miss.status.success());

    let bad_elf = dir.join("bad-elf-av-worker");
    let mut bytes = std::fs::read(av_worker_bin()).unwrap();
    bytes[18] = 62;
    bytes[19] = 0;
    std::fs::write(&bad_elf, &bytes).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&bad_elf, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let out_elf = run_auto_case(
        &suite,
        "av.parity.1078.baseline-value",
        &dir.join("out_elf"),
        Some(&bad_elf),
    );
    assert!(!out_elf.status.success());
    let _ = std::fs::remove_dir_all(&dir);
}
