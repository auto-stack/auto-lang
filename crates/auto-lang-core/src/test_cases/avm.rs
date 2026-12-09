//! AVM adapter (`avm/run`): executes the materialized entry through the
//! staged twin of `run_with_capture_and_path` — same production
//! path-carrying pipeline the legacy runner uses, plus the typed trap code
//! (Plan 773 F-08) — and judges observations independently.
//!
//! Stage classification is type-derived: parse/type come from the AutoError
//! variant, the run-stage code from the engine's `VMError` variant relayed
//! by the staged API. Infrastructure failures (I/O, panics, synthetic
//! deadlines, unclassified messages) are ERRORs and can NEVER satisfy a
//! language negative. Panics escaping the VM thread are infrastructure
//! ERRORs too.
//!
//! The result/stdout observations are persisted as real artifacts, so a
//! passing (or FAILing-but-executed) run registers usable products for
//! downstream consumers (Plan 773 F-03).

use std::path::Path;

use auto_test_case::compare::Mismatch;
use auto_test_case::contract::{CheckSpec, EntryMode};
use auto_test_case::ir::{ResolvedCase, ResolvedOracle};
use auto_test_case::report::{ArtifactRef, Status};

#[cfg(test)]
use super::{classify_staged, StageOutcome};

/// Adapter verdict: judgement only — the orchestrator binds identity.
pub struct Verdict {
    pub status: Status,
    pub mismatches: Vec<Mismatch>,
    pub detail: Option<String>,
    pub artifacts: Vec<ArtifactRef>,
    /// PLAN-788 v2 native observation record (None for avm/a2r checks).
    pub native: Option<auto_test_case::report::NativeRecord>,
}

impl Verdict {
    pub fn pass() -> Verdict {
        Verdict {
            status: Status::Pass,
            mismatches: vec![],
            detail: None,
            artifacts: vec![],
            native: None,
        }
    }
    pub fn fail(mismatches: Vec<Mismatch>) -> Verdict {
        Verdict {
            status: Status::Fail,
            mismatches,
            detail: None,
            artifacts: vec![],
            native: None,
        }
    }
    pub fn error(detail: impl Into<String>) -> Verdict {
        Verdict {
            status: Status::Error,
            mismatches: vec![],
            detail: Some(detail.into()),
            artifacts: vec![],
            native: None,
        }
    }
}

/// Run one `avm/run` check; `Err` means infrastructure failure before the
/// backend ran (scratch problems, unsupported entry, non-UTF-8 source).
pub fn run_check(
    case: &ResolvedCase,
    _check: &CheckSpec,
    _oracle: &ResolvedOracle,
    _project_dir: &Path,
    _artifact_dir: &Path,
) -> Result<Verdict, String> {
    if case.spec.entry == EntryMode::Module {
        return Err("avm/run does not support module entry (declare script/expression/program, or use a2r/emit)".to_string());
    }
    Err("ace.avm/vm-retired: legacy AutoVM execution retired by PLAN-1317".to_string())
}

/// Extract a display message from a panic payload (shared by the adapter
/// boundary and its controls).
pub fn panic_message(payload: &Box<dyn std::any::Any + Send>) -> String {
    payload
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| payload.downcast_ref::<&str>().map(|s| s.to_string()))
        .unwrap_or_else(|| "<non-string panic payload>".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::AutoError;
    use auto_test_case::contract::Stage;

    #[test]
    fn classify_io_is_infrastructure_not_run() {
        // A REAL io::Error from the OS, wrapped the way the pipeline wraps it.
        let io_err =
            std::fs::read("Z:/definitely/not/here/atc-probe.bin").expect_err("read must fail");
        let e = AutoError::Io(io_err.to_string());
        match classify_staged(&e, None) {
            StageOutcome::Infrastructure(_) => {}
            StageOutcome::Language(f) => panic!("I/O must be infrastructure, got {:?}", f),
        }
    }

    #[test]
    fn classify_recurses_nested_multiple_errors() {
        // Two-layer container: the inner leaf must still decide.
        let inner = AutoError::MultipleErrors {
            count: 1,
            plural: "error".into(),
            errors: vec![AutoError::Syntax(
                crate::error::SyntaxError::UnexpectedToken {
                    expected: "expression".into(),
                    found: "}".into(),
                    span: miette::SourceSpan::new(0usize.into(), 1usize.into()),
                },
            )],
        };
        let outer = AutoError::MultipleErrors {
            count: 1,
            plural: "error".into(),
            errors: vec![inner],
        };
        match classify_staged(&outer, None) {
            StageOutcome::Language(f) => assert_eq!(f.stage, Stage::Parse),
            StageOutcome::Infrastructure(m) => panic!("nested syntax must classify, got {}", m),
        }
    }

    #[test]
    fn classify_nested_io_is_infrastructure() {
        let inner = AutoError::MultipleErrors {
            count: 1,
            plural: "error".into(),
            errors: vec![AutoError::Io("os error 2".into())],
        };
        let outer = AutoError::MultipleErrors {
            count: 1,
            plural: "error".into(),
            errors: vec![inner],
        };
        assert!(matches!(
            classify_staged(&outer, None),
            StageOutcome::Infrastructure(_)
        ));
    }

    #[test]
    fn classify_typed_trap_code_wins_for_run_stage() {
        // A trap relayed by the staged API: message text is irrelevant, the
        // typed code is the oracle channel.
        let e = AutoError::Msg("DivisionByZero at line 3 (ip=0x002d)".into());
        match classify_staged(&e, Some("DivisionByZero")) {
            StageOutcome::Language(f) => {
                assert_eq!(f.stage, Stage::Run);
                assert_eq!(f.code.as_deref(), Some("DivisionByZero"));
            }
            StageOutcome::Infrastructure(m) => panic!("trap must classify, got {}", m),
        }
        // The SAME message without a typed trap code is infrastructure —
        // message-text matching is no longer a language channel.
        assert!(matches!(
            classify_staged(&e, None),
            StageOutcome::Infrastructure(_)
        ));
    }

    #[test]
    fn panic_message_extracts_strings() {
        let s: Box<dyn std::any::Any + Send> = Box::new("boom".to_string());
        assert_eq!(panic_message(&s), "boom");
        let n: Box<dyn std::any::Any + Send> = Box::new(42u8);
        assert_eq!(panic_message(&n), "<non-string panic payload>");
    }
}
