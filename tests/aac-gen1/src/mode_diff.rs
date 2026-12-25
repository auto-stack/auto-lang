//! PLAN-1449 same-source differential comparator and mutation controls.
//!
//! Different modes never have to produce byte-identical host executables
//! (paths, debug sections, timings and provenance differ). The comparator
//! pre-lists those non-semantic observation fields as ignorable and compares
//! only the semantic contract: report text, source positions, ABC bytes,
//! execution outcome and exit channel. Any difference outside the ignore
//! list is reported as a named finding, and the unit tests inject one
//! semantic mutation at a time (position shift, wrong ABC, wrong result) to
//! prove the comparator detects it.

use std::collections::BTreeMap;

/// Non-semantic observation fields deliberately excluded from comparison.
pub const IGNORABLE_NON_SEMANTIC_FIELDS: &[&str] = &[
    "host_path",
    "preparation_key",
    "receipt_path",
    "wall_ms",
    "timestamp",
    "source_commit",
    "elf_sha256",
    "host_elf_sha256",
    "worker_path",
    "staging_path",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExecutedOutcome {
    Value(i64),
    Text(String),
    Unit,
    Trap(String),
    Refused { kind: String, detail: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompileObservation {
    /// Semantic report text (headers, ERROR lines, stage diagnostics).
    pub report: String,
    /// Source positions extracted from the report (raw start/end pairs).
    pub positions: Vec<(usize, usize)>,
    /// ABC bytes for fixed input (None when the path refused without ABC).
    pub abc: Option<Vec<u8>>,
    /// Observed execution result through the independent consumer.
    pub executed: Option<ExecutedOutcome>,
    /// OS exit channel / reported channel value.
    pub exit_channel: Option<i32>,
    /// Non-semantic metadata that is explicitly ignored by the comparator.
    pub non_semantic: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffFinding {
    pub field: String,
    pub left: String,
    pub right: String,
}

fn short_bytes(bytes: Option<&[u8]>) -> String {
    match bytes {
        None => "none".into(),
        Some(bytes) => format!(
            "{} bytes blake3={}",
            bytes.len(),
            blake3::hash(bytes).to_hex()
        ),
    }
}

/// Extract `start..end` numeric spans from a report. Used as structured
/// observation so a one-position mutation is distinguishable from prose.
pub fn extract_positions(report: &str) -> Vec<(usize, usize)> {
    let bytes = report.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            let first: Option<usize> = report[start..i].parse().ok();
            if i + 1 < bytes.len() && bytes[i] == b'.' && bytes[i + 1] == b'.' {
                let second_start = i + 2;
                let mut j = second_start;
                while j < bytes.len() && bytes[j].is_ascii_digit() {
                    j += 1;
                }
                if j > second_start {
                    if let (Some(a), Ok(b)) = (first, report[second_start..j].parse()) {
                        out.push((a, b));
                    }
                    i = j;
                    continue;
                }
            }
        } else {
            i += 1;
        }
    }
    out
}

/// Compare two semantic observations. Non-semantic fields are ignored by
/// construction (they are not read here).
pub fn compare_compile_observations(
    left: &CompileObservation,
    right: &CompileObservation,
) -> Result<(), Vec<DiffFinding>> {
    let mut findings = Vec::new();
    for (side, observation) in [("left", left), ("right", right)] {
        if let Some(key) = observation
            .non_semantic
            .keys()
            .find(|k| !IGNORABLE_NON_SEMANTIC_FIELDS.contains(&k.as_str()))
        {
            findings.push(DiffFinding {
                field: "non_semantic".into(),
                left: format!("{side}:{key}"),
                right: "listed ignore set required".into(),
            });
        }
    }
    if left.report != right.report {
        findings.push(DiffFinding {
            field: "report".into(),
            left: left.report.clone(),
            right: right.report.clone(),
        });
    }
    if left.positions != right.positions {
        findings.push(DiffFinding {
            field: "positions".into(),
            left: format!("{:?}", left.positions),
            right: format!("{:?}", right.positions),
        });
    }
    if left.abc != right.abc {
        findings.push(DiffFinding {
            field: "abc".into(),
            left: short_bytes(left.abc.as_deref()),
            right: short_bytes(right.abc.as_deref()),
        });
    }
    if left.executed != right.executed {
        findings.push(DiffFinding {
            field: "executed".into(),
            left: format!("{:?}", left.executed),
            right: format!("{:?}", right.executed),
        });
    }
    if left.exit_channel != right.exit_channel {
        findings.push(DiffFinding {
            field: "exit_channel".into(),
            left: format!("{:?}", left.exit_channel),
            right: format!("{:?}", right.exit_channel),
        });
    }
    if findings.is_empty() {
        Ok(())
    } else {
        Err(findings)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_observation() -> CompileObservation {
        let report = "MIR aac.base-mir/1 280\n".to_owned();
        CompileObservation {
            positions: extract_positions("ERROR bind.unresolved 0 23..35"),
            report,
            abc: Some(b"ABC-FIXED".to_vec()),
            executed: Some(ExecutedOutcome::Value(14)),
            exit_channel: Some(14),
            non_semantic: BTreeMap::from([
                ("host_path".into(), "/left/path".into()),
                ("wall_ms".into(), "10".into()),
            ]),
        }
    }

    #[test]
    fn mode_diff_accepts_equivalent_semantics_with_different_provenance() {
        let mut right = base_observation();
        right
            .non_semantic
            .insert("host_path".into(), "/right/path".into());
        right.non_semantic.insert("wall_ms".into(), "999".into());
        assert_eq!(
            extract_positions("ERROR bind.unresolved 0 23..35"),
            vec![(23, 35)]
        );
        compare_compile_observations(&base_observation(), &right).unwrap();
    }

    #[test]
    fn mode_diff_detects_one_position_shift() {
        let left = base_observation();
        let mut right = base_observation();
        right.positions = vec![(24, 35)];
        let findings = compare_compile_observations(&left, &right).unwrap_err();
        assert!(
            findings.iter().any(|f| f.field == "positions"),
            "{findings:?}"
        );
        // Scanning the report itself also yields the shifted pair.
        assert_eq!(
            extract_positions("ERROR bind.unresolved 0 24..35"),
            vec![(24, 35)]
        );
    }

    #[test]
    fn mode_diff_detects_wrong_abc_bytes() {
        let left = base_observation();
        let mut right = base_observation();
        right.abc = Some(b"ABC-FIXED!".to_vec());
        let findings = compare_compile_observations(&left, &right).unwrap_err();
        assert!(findings.iter().any(|f| f.field == "abc"), "{findings:?}");
        right.abc = None;
        let findings = compare_compile_observations(&left, &right).unwrap_err();
        assert!(findings.iter().any(|f| f.field == "abc"), "{findings:?}");
    }

    #[test]
    fn mode_diff_detects_wrong_execution_result_and_report() {
        let left = base_observation();
        let mut right = base_observation();
        right.executed = Some(ExecutedOutcome::Value(15));
        right.exit_channel = Some(15);
        let findings = compare_compile_observations(&left, &right).unwrap_err();
        assert!(
            findings.iter().any(|f| f.field == "executed"),
            "{findings:?}"
        );
        assert!(
            findings.iter().any(|f| f.field == "exit_channel"),
            "{findings:?}"
        );
        right.executed = left.executed.clone();
        right.exit_channel = left.exit_channel;
        right.report.push_str("extra");
        let findings = compare_compile_observations(&left, &right).unwrap_err();
        assert!(findings.iter().any(|f| f.field == "report"), "{findings:?}");
    }

    #[test]
    fn mode_diff_rejects_unlisted_non_semantic_field() {
        let left = base_observation();
        let mut right = base_observation();
        right
            .non_semantic
            .insert("secret_semantic_marker".into(), "x".into());
        assert!(compare_compile_observations(&left, &right).is_err());
    }
}
