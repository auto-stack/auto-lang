//! PLAN-1317 retired both legacy engines. Their original results remain errors.
//! These controls verify the unchanged PLAN-768 inputs and exact refusals.
//! The separate case-pilot-av and case-pilot-a2r groups execute ACE.
use auto_test_case::{admission::Limits, report::Status};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, path::Path};

#[test]
fn frozen_pilot_rejects_only_the_two_retired_engines() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../auto-lang/test/cases/pilot");
    let tmp = tempfile::tempdir().unwrap();
    let report = auto_test_cases::run_suite(
        &root.join("pilot.suite.ad"),
        tmp.path(),
        &Limits::defaults(),
    )
    .expect("original suite must remain readable");
    assert!(report.load_errors.is_empty() && report.coverage_gaps.is_empty());
    assert_eq!(report.exit_code(), 2);
    assert_eq!(report.results.len(), 24);

    // Cross-check the historical ledger independently of the runner's discovery.
    let mut pending = BTreeSet::new();
    for line in include_str!("../../auto-lang/test/cases/pilot/legacy-map.tsv")
        .lines()
        .skip(1)
    {
        let fields: Vec<_> = line.split('\t').collect();
        for pair in fields[9].split(';') {
            let (check, adapter) = pair.trim().split_once(':').unwrap();
            assert!(pending.insert((fields[8], check, adapter)));
        }
    }
    let mut identities = Vec::new();
    for row in &report.results {
        assert!(
            pending.remove(&(
                row.case_id.as_str(),
                row.check_id.as_str(),
                row.adapter.as_str()
            )),
            "{}",
            row.execution_key
        );
        let expected = match (row.adapter.as_str(), row.action.as_str()) {
            ("avm", "run") => "ace.avm/vm-retired: legacy AutoVM execution retired by PLAN-1317",
            ("a2r", "emit") => {
                "ace.a2r/legacy-trans-retired: legacy Auto->Rust transpiler retired by PLAN-1317"
            }
            other => panic!("unexpected pilot adapter {other:?}"),
        };
        assert_eq!(row.status, Status::Error, "{}", row.execution_key);
        assert_eq!(
            row.detail.as_deref(),
            Some(expected),
            "{}",
            row.execution_key
        );
        let id = &row.identity;
        identities.push(format!(
            "{}\t{}\t{}\t{}\t{}\n",
            row.execution_key, id.case_file, id.source, id.oracle, id.contract
        ));
    }
    assert!(pending.is_empty(), "{pending:?}");
    identities.sort();
    // Pinned from the original, pre-migration Windows discovery and execution.
    assert_eq!(
        format!("{:x}", Sha256::digest(identities.concat())),
        "d86f9134bb29b1c7d4f42fb058795064e4cd0267b998deb752bd444ca876c694"
    );
}

// No historical check may disappear just because its old adapter was removed.
#[test]
fn every_original_check_has_an_active_successor() {
    use auto_test_case::discovery::load_suite;
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../auto-lang/test/cases/pilot");
    let load = |name: &str| load_suite(&root.join(name), &Limits::defaults()).unwrap();
    let mut required = BTreeSet::new();
    for spec in load("pilot.suite.ad")
        .cases
        .iter()
        .flat_map(|file| &file.specs)
    {
        for check in &spec.checks {
            let target = match check.id.as_str() {
                "vm" => "av",
                "emit" | "rust" => "a2r",
                _ => panic!("unmapped check {}", check.id),
            };
            assert!(required.insert((spec.id.clone(), target)));
        }
    }
    assert_eq!(required.len(), 24);
    // The original static and dynamic faces have a separate Windows link/run gate.
    for id in ["trans.cabi.static", "trans.cabi.dynamic"] {
        assert!(required.remove(&(id.to_owned(), "a2r")));
    }
    for spec in load("checked.suite.ad")
        .cases
        .iter()
        .flat_map(|file| &file.specs)
    {
        assert!(spec.status_skip.is_none(), "{}", spec.id);
        for check in &spec.checks {
            let (lane, recipe) = match check.id.as_str() {
                "av" => ("av", "ac-av/language-source-run-v1"),
                "a2r" => ("a2r", "ac-a2r/hir-language-run-v1"),
                _ => panic!("unknown lane {}", check.id),
            };
            assert!(check.skip.is_none(), "{}", spec.id);
            assert_eq!(check.options.probe_recipe.as_deref(), Some(recipe));
            assert!(
                required.remove(&(spec.id.clone(), lane)),
                "duplicate or extra {} {lane}",
                spec.id
            );
        }
    }
    assert!(required.is_empty(), "missing {required:?}");
}
