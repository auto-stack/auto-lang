//! Legacy `a2r/emit` adapter — retired in PLAN-1317 alongside `crate::trans::rust`.

use std::path::Path;

use auto_test_case::contract::CheckSpec;
use auto_test_case::ir::{ResolvedCase, ResolvedOracle};

use super::avm::Verdict;

pub fn run_check(
    _case: &ResolvedCase,
    _check: &CheckSpec,
    _oracle: &ResolvedOracle,
    _project_dir: &Path,
    _artifact_dir: &Path,
) -> Result<Verdict, String> {
    Err("ace.a2r/legacy-trans-retired: legacy Auto->Rust transpiler retired by PLAN-1317".to_string())
}
