//! PLAN-1141: the AAC CL replay receipt (`aac-cl-receipt/1`).
//!
//! The receipt freezes the per-row language-corpus denominator and binds
//! every row to its source/oracle identity, its first production phase and
//! its owner. It is the durable handoff PLAN-1143 consumes for the
//! Gen1/Gen2/Gen3 certification: the three generations must each present a
//! receipt with the SAME denominator, unique rows, a closed status
//! vocabulary, and no PASS without a bound observation identity.
//!
//! `validate` is deliberately fail-closed and covers the three falsifications
//! the certification parent gate must reject (PLAN-1143 V-04): an under-
//! reported denominator, duplicate rows, and a forged all-green receipt
//! without source/oracle/observation identity.

use std::collections::{BTreeMap, BTreeSet};

pub const CL_RECEIPT_SCHEMA: &str = "aac-cl-receipt/1";

pub const CL_MANIFEST_SCHEMA: &str = "aac-cl-manifest/1";

/// The closed row-status vocabulary. `named_gap` is a first-class result: a
/// required row the Gen1 lane cannot yet produce, with a named code and
/// owner. `declared_skip` / `no_paired_av_check` are the corpus's own
/// applicability exclusions and never count toward the required denominator.
pub const ROW_STATUSES: &[&str] = &[
    "PASS",
    "FAIL",
    "named_gap",
    "declared_skip",
    "no_paired_av_check",
];

pub const EXCLUDED_STATUSES: &[&str] = &["declared_skip", "no_paired_av_check"];

fn is_sha256(text: &str) -> bool {
    text.len() == 64
        && text.bytes().all(|b| b.is_ascii_hexdigit())
        && !text.contains(|c: char| c.is_ascii_uppercase())
}

/// The prepared tool identity the rows were produced with (the BLAKE3
/// digests of the three preparation manifests plus the preparation
/// directory). The field names carry the algorithm because a consumer must
/// compare with the same hash — never assume SHA-256.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ToolIdentity {
    pub gen1_dir: String,
    pub tools_manifest_blake3: String,
    pub compile_manifest_blake3: String,
    pub driver_manifest_blake3: String,
}

/// One row of the frozen corpus manifest (PLAN-1143): the corpus's own
/// identity of a language-corpus row, fixed before any generation runs.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ManifestRow {
    pub case: String,
    pub check: String,
    /// A required row; `false` only for the corpus's own declared
    /// applicability exclusions.
    pub required: bool,
    /// SHA-256 of the resolved source (empty when resolution itself fails).
    #[serde(default)]
    pub source_sha256: String,
    /// SHA-256 of the independent oracle (empty when it cannot be resolved).
    #[serde(default)]
    pub oracle_sha256: String,
    /// The corpus's own exclusion reason (empty on required rows).
    #[serde(default)]
    pub reason: String,
}

/// The frozen required CL list (`aac-cl-manifest/1`): a pure function of the
/// corpus suite, written once and reconciled by the certification parent gate
/// against every generation's `aac-cl-receipt/1`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CorpusManifest {
    pub schema: String,
    pub suite_path: String,
    pub suite_sha256: String,
    pub rows_total: usize,
    /// The REQUIRED denominator: the count of required rows.
    pub denominator: usize,
    pub rows: Vec<ManifestRow>,
}

impl CorpusManifest {
    pub fn recompute(&mut self) {
        self.rows_total = self.rows.len();
        self.denominator = self.rows.iter().filter(|row| row.required).count();
    }

    pub fn to_json_pretty(&self) -> String {
        serde_json::to_string_pretty(self).expect("the corpus manifest is serializable")
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        serde_json::from_str(text).map_err(|error| format!("parse the corpus manifest: {error}"))
    }

    /// Fail-closed manifest validation: the denominator cannot shrink, rows
    /// are unique, and an exclusion carries the corpus's own reason.
    pub fn validate(&self) -> Result<(), Vec<String>> {
        let mut errors = Vec::new();
        if self.schema != CL_MANIFEST_SCHEMA {
            errors.push(format!(
                "manifest schema is {:?}, expected {CL_MANIFEST_SCHEMA}",
                self.schema
            ));
        }
        if self.suite_sha256.len() != 64
            || !self.suite_sha256.bytes().all(|b| b.is_ascii_hexdigit())
        {
            errors.push("manifest suite_sha256 is not a 64-hex identity".into());
        }
        if self.rows_total != self.rows.len() {
            errors.push(format!(
                "manifest rows_total {} disagrees with its {} rows",
                self.rows_total,
                self.rows.len()
            ));
        }
        let actual_denominator = self.rows.iter().filter(|row| row.required).count();
        if self.denominator != actual_denominator {
            errors.push(format!(
                "manifest denominator {} under-reports the {actual_denominator} required rows",
                self.denominator
            ));
        }
        if actual_denominator == 0 {
            errors.push("manifest carries no required rows".into());
        }
        let mut seen = BTreeSet::new();
        for row in &self.rows {
            if row.case.trim().is_empty() || row.check.trim().is_empty() {
                errors.push("manifest row names no case/check".into());
            }
            if !seen.insert((row.case.clone(), row.check.clone())) {
                errors.push(format!(
                    "duplicate manifest row {} :: {}",
                    row.case, row.check
                ));
            }
            if !row.required && row.reason.trim().is_empty() {
                errors.push(format!(
                    "excluded manifest row {} :: {} records no applicability reason",
                    row.case, row.check
                ));
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}

/// One language-corpus row of one generation's replay.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ClRow {
    pub case: String,
    pub case_file: String,
    pub case_file_sha256: String,
    pub check: String,
    /// The row's independent expectation, in canonical text: `success`,
    /// `error:<stage>:<code>` (the corpus oracle this row is judged against).
    #[serde(default)]
    pub expect: String,
    pub status: String,
    /// Who must act on a non-PASS row (empty on PASS / declared exclusions).
    #[serde(default)]
    pub owner: String,
    /// The first production phase that decided the row (parse/resolve/.../
    /// run/observe/skip).
    #[serde(default)]
    pub phase: String,
    /// The diagnostic or chain code observed at that phase (empty if none).
    #[serde(default)]
    pub code: String,
    #[serde(default)]
    pub gap_family: String,
    #[serde(default)]
    pub gap_code: String,
    /// The observed entry channel kind (`unit` / `value` / `text` /
    /// `object`), when the oracle declared a channel.
    #[serde(default)]
    pub channel: String,
    pub source_sha256: String,
    pub oracle_sha256: String,
    /// Tool/input/product identities of the real observation (abc, object
    /// bundle, executable, compiler, bridge, ...).
    #[serde(default)]
    pub evidence: BTreeMap<String, String>,
    /// The human-readable detail (mismatch summary / gap boundary / skip
    /// reason).
    #[serde(default)]
    pub detail: String,
}

/// One generation's frozen CL receipt.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ClReceipt {
    pub schema: String,
    pub generation: String,
    pub suite_path: String,
    pub suite_sha256: String,
    pub tool_identity: ToolIdentity,
    pub rows_total: usize,
    /// The REQUIRED denominator: rows_total minus the corpus's declared
    /// applicability exclusions.
    pub denominator: usize,
    pub status_counts: BTreeMap<String, usize>,
    pub rows: Vec<ClRow>,
}

impl ClReceipt {
    /// The required rows (everything except the corpus's declared
    /// applicability exclusions).
    pub fn required_rows(&self) -> impl Iterator<Item = &ClRow> {
        self.rows
            .iter()
            .filter(|row| !EXCLUDED_STATUSES.contains(&row.status.as_str()))
    }

    pub fn count_status(&self, status: &str) -> usize {
        self.rows.iter().filter(|row| row.status == status).count()
    }

    /// Recompute `rows_total`, `denominator` and `status_counts` from the
    /// rows (the caller then validates the whole receipt).
    pub fn recompute(&mut self) {
        self.rows_total = self.rows.len();
        self.denominator = self.required_rows().count();
        let mut counts = BTreeMap::new();
        for row in &self.rows {
            *counts.entry(row.status.clone()).or_insert(0) += 1;
        }
        self.status_counts = counts;
    }

    pub fn to_json_pretty(&self) -> String {
        serde_json::to_string_pretty(self).expect("the CL receipt is serializable")
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        serde_json::from_str(text).map_err(|error| format!("parse the CL receipt: {error}"))
    }

    /// Fail-closed receipt validation. Returns every violation (not just the
    /// first) so a reviewer sees the whole mismatch surface.
    pub fn validate(&self) -> Result<(), Vec<String>> {
        let mut errors = Vec::new();
        if self.schema != CL_RECEIPT_SCHEMA {
            errors.push(format!(
                "receipt schema is {:?}, expected {CL_RECEIPT_SCHEMA}",
                self.schema
            ));
        }
        if self.generation.trim().is_empty() {
            errors.push("receipt names no generation".into());
        }
        if self.suite_sha256.len() != 64
            || !self.suite_sha256.bytes().all(|b| b.is_ascii_hexdigit())
        {
            errors.push("receipt suite_sha256 is not a 64-hex identity".into());
        }
        if self.tool_identity.gen1_dir.trim().is_empty() {
            errors.push("receipt tool identity names no preparation directory".into());
        }
        for (name, digest) in [
            ("tools", &self.tool_identity.tools_manifest_blake3),
            ("compile", &self.tool_identity.compile_manifest_blake3),
        ] {
            if !is_sha256(digest) {
                errors.push(format!(
                    "receipt {name} manifest digest is not a 64-hex identity"
                ));
            }
        }
        if (self.generation == "gen1" || !self.tool_identity.driver_manifest_blake3.is_empty())
            && !is_sha256(&self.tool_identity.driver_manifest_blake3)
        {
            errors.push("receipt driver manifest digest is not a 64-hex identity".into());
        }
        if self.rows_total != self.rows.len() {
            errors.push(format!(
                "receipt rows_total {} disagrees with its {} rows",
                self.rows_total,
                self.rows.len()
            ));
        }
        if self.rows.is_empty() {
            errors.push("receipt carries no rows".into());
        }
        let actual_denominator = self.required_rows().count();
        if self.denominator != actual_denominator {
            errors.push(format!(
                "receipt denominator {} under-reports the {} required rows",
                self.denominator, actual_denominator
            ));
        }
        let mut seen = BTreeSet::new();
        for row in &self.rows {
            if row.case.trim().is_empty() || row.check.trim().is_empty() {
                errors.push("receipt row names no case/check".into());
            }
            if !EXCLUDED_STATUSES.contains(&row.status.as_str()) && row.expect.trim().is_empty() {
                errors.push(format!(
                    "required row {} :: {} records no independent expectation",
                    row.case, row.check
                ));
            }
            if !seen.insert((row.case.clone(), row.check.clone())) {
                errors.push(format!(
                    "duplicate receipt row {} :: {}",
                    row.case, row.check
                ));
            }
            if !ROW_STATUSES.contains(&row.status.as_str()) {
                errors.push(format!(
                    "row {} :: {} has status {:?} outside the closed vocabulary",
                    row.case, row.check, row.status
                ));
                continue;
            }
            if row.status == "PASS" {
                if !is_sha256(&row.source_sha256) || !is_sha256(&row.oracle_sha256) {
                    errors.push(format!(
                        "PASS row {} :: {} is not bound to a source and oracle identity",
                        row.case, row.check
                    ));
                }
                let binds_observation = row.code.trim().len() > 0
                    || row.evidence.keys().any(|key| {
                        matches!(
                            key.as_str(),
                            "abc_blake3"
                                | "executable_blake3"
                                | "object_bundle_blake3"
                                | "scalar_trap_native_reason"
                        )
                    });
                if !binds_observation {
                    errors.push(format!(
                        "PASS row {} :: {} binds no real observation",
                        row.case, row.check
                    ));
                }
                if row.phase == "run" {
                    // A run-stage PASS must prove it executed the declared
                    // entry channel and bound the native product identity.
                    if row.channel.trim().is_empty() {
                        errors.push(format!(
                            "PASS run row {} :: {} records no entry channel",
                            row.case, row.check
                        ));
                    }
                    if !row.evidence.contains_key("executable_blake3")
                        && !row.evidence.contains_key("scalar_trap_native_reason")
                    {
                        errors.push(format!(
                            "PASS run row {} :: {} binds no native product identity",
                            row.case, row.check
                        ));
                    }
                }
            }
            if row.status == "named_gap" {
                if row.gap_code.trim().is_empty() || row.owner.trim().is_empty() {
                    errors.push(format!(
                        "named_gap row {} :: {} has no gap code/owner",
                        row.case, row.check
                    ));
                }
            }
            if row.status == "FAIL" && row.detail.trim().is_empty() && row.code.trim().is_empty() {
                errors.push(format!(
                    "FAIL row {} :: {} records neither a mismatch nor a code",
                    row.case, row.check
                ));
            }
            if EXCLUDED_STATUSES.contains(&row.status.as_str()) && row.detail.trim().is_empty() {
                errors.push(format!(
                    "excluded row {} :: {} records no applicability reason",
                    row.case, row.check
                ));
            }
        }
        for status in ROW_STATUSES {
            let actual = self.count_status(status);
            let declared = self.status_counts.get(*status).copied().unwrap_or(0);
            if actual != declared {
                errors.push(format!(
                    "receipt status_counts[{status}] = {declared}, rows carry {actual}"
                ));
            }
        }
        for status in self.status_counts.keys() {
            if !ROW_STATUSES.contains(&status.as_str()) {
                errors.push(format!(
                    "receipt status_counts carries the unknown status {status:?}"
                ));
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sha(seed: char) -> String {
        seed.to_string().repeat(64)
    }

    fn row(case: &str, check: &str, status: &str) -> ClRow {
        let mut evidence = BTreeMap::new();
        if status == "PASS" {
            evidence.insert("executable_blake3".to_string(), sha('e'));
        }
        ClRow {
            case: case.to_string(),
            case_file: "language/x.case.ad".into(),
            case_file_sha256: sha('f'),
            check: check.to_string(),
            expect: "success".into(),
            status: status.to_string(),
            owner: if status == "named_gap" {
                "PLAN-1142".into()
            } else {
                String::new()
            },
            phase: if status == "declared_skip" || status == "no_paired_av_check" {
                "skip".into()
            } else {
                "run".into()
            },
            code: if status == "named_gap" {
                "bind.unresolved".into()
            } else {
                String::new()
            },
            gap_family: if status == "named_gap" {
                "resolve".into()
            } else {
                String::new()
            },
            gap_code: if status == "named_gap" {
                "bind.unresolved".into()
            } else {
                String::new()
            },
            channel: if status == "PASS" {
                "value".into()
            } else {
                String::new()
            },
            source_sha256: sha('a'),
            oracle_sha256: sha('b'),
            evidence,
            detail: match status {
                "FAIL" => "exit 1 != 2".into(),
                "named_gap" => "ERROR bind.unresolved 0 1..5".into(),
                "declared_skip" | "no_paired_av_check" => "declared reason".into(),
                _ => String::new(),
            },
        }
    }

    fn sample_receipt(rows: Vec<ClRow>) -> ClReceipt {
        let mut receipt = ClReceipt {
            schema: CL_RECEIPT_SCHEMA.into(),
            generation: "gen1".into(),
            suite_path: "D:/suite/language.suite.ad".into(),
            suite_sha256: sha('c'),
            tool_identity: ToolIdentity {
                gen1_dir: "D:/prep/gen1".into(),
                tools_manifest_blake3: sha('d'),
                compile_manifest_blake3: sha('e'),
                driver_manifest_blake3: sha('f'),
            },
            rows_total: 0,
            denominator: 0,
            status_counts: BTreeMap::new(),
            rows,
        };
        receipt.recompute();
        receipt
    }

    fn sample_manifest(rows: Vec<ManifestRow>) -> CorpusManifest {
        let mut manifest = CorpusManifest {
            schema: CL_MANIFEST_SCHEMA.into(),
            suite_path: "D:/suite/language.suite.ad".into(),
            suite_sha256: sha('c'),
            rows_total: 0,
            denominator: 0,
            rows,
        };
        manifest.recompute();
        manifest
    }

    fn mrow(case: &str, check: &str, required: bool) -> ManifestRow {
        ManifestRow {
            case: case.into(),
            check: check.into(),
            required,
            source_sha256: sha('a'),
            oracle_sha256: sha('b'),
            reason: if required {
                String::new()
            } else {
                "declared reason".into()
            },
        }
    }

    #[test]
    fn manifest_freezes_the_required_denominator() {
        let manifest = sample_manifest(vec![
            mrow("a", "av", true),
            mrow("b", "av", true),
            mrow("c", "none", false),
        ]);
        assert_eq!(manifest.denominator, 2);
        manifest.validate().expect("a complete manifest is valid");
        let parsed = CorpusManifest::parse(&manifest.to_json_pretty()).expect("round trip");
        assert_eq!(parsed, manifest);
    }

    #[test]
    fn manifest_refuses_an_under_reported_denominator_and_duplicates() {
        let mut manifest = sample_manifest(vec![mrow("a", "av", true), mrow("b", "av", true)]);
        manifest.denominator = 1;
        let errors = manifest.validate().expect_err("under-reporting is refused");
        assert!(
            errors.iter().any(|e| e.contains("under-reports")),
            "{errors:?}"
        );

        let manifest = sample_manifest(vec![mrow("a", "av", true), mrow("a", "av", false)]);
        let errors = manifest.validate().expect_err("duplicates are refused");
        assert!(errors.iter().any(|e| e.contains("duplicate")), "{errors:?}");
    }

    #[test]
    fn manifest_refuses_an_empty_denominator_and_an_unexplained_exclusion() {
        let errors = sample_manifest(vec![mrow("a", "av", false)])
            .validate()
            .expect_err("a corpus with no required row is not a manifest");
        assert!(
            errors.iter().any(|e| e.contains("no required rows")),
            "{errors:?}"
        );

        let mut unexplained = mrow("a", "av", false);
        unexplained.reason.clear();
        let errors = sample_manifest(vec![mrow("b", "av", true), unexplained])
            .validate()
            .expect_err("an exclusion must carry the corpus's own reason");
        assert!(
            errors.iter().any(|e| e.contains("applicability reason")),
            "{errors:?}"
        );
    }

    #[test]
    fn accepts_a_complete_receipt() {
        let receipt = sample_receipt(vec![
            row("a", "av", "PASS"),
            row("b", "av", "FAIL"),
            row("c", "av", "named_gap"),
            row("d", "av", "declared_skip"),
            row("e", "av", "no_paired_av_check"),
        ]);
        assert_eq!(receipt.denominator, 3);
        receipt.validate().expect("a complete receipt is valid");
        let parsed = ClReceipt::parse(&receipt.to_json_pretty()).expect("round trip");
        assert_eq!(parsed, receipt);
    }

    #[test]
    fn rejects_an_under_reported_denominator() {
        let mut receipt = sample_receipt(vec![row("a", "av", "PASS"), row("b", "av", "FAIL")]);
        receipt.denominator = 1;
        let errors = receipt.validate().expect_err("under-reporting is refused");
        assert!(
            errors.iter().any(|e| e.contains("under-reports")),
            "{errors:?}"
        );
    }

    #[test]
    fn rejects_duplicate_rows() {
        let receipt = sample_receipt(vec![row("a", "av", "PASS"), row("a", "av", "FAIL")]);
        let errors = receipt.validate().expect_err("duplicates are refused");
        assert!(errors.iter().any(|e| e.contains("duplicate")), "{errors:?}");
    }

    #[test]
    fn rejects_a_forged_all_green_receipt() {
        let mut forged = row("a", "av", "PASS");
        forged.evidence.clear();
        forged.oracle_sha256 = String::new();
        let receipt = sample_receipt(vec![forged]);
        let errors = receipt.validate().expect_err("an unbound PASS is refused");
        assert!(
            errors.iter().any(|e| e.contains("oracle identity")),
            "{errors:?}"
        );
        assert!(
            errors.iter().any(|e| e.contains("real observation")),
            "{errors:?}"
        );

        let mut unbound = row("b", "av", "PASS");
        unbound.evidence.clear();
        unbound.code.clear();
        let receipt = sample_receipt(vec![unbound]);
        let errors = receipt
            .validate()
            .expect_err("a PASS without observation is refused");
        assert!(
            errors.iter().any(|e| e.contains("real observation")),
            "{errors:?}"
        );
    }

    #[test]
    fn rejects_a_gap_without_owner_and_an_unknown_status() {
        let mut gap = row("a", "av", "named_gap");
        gap.owner.clear();
        let mut unknown = row("b", "av", "PASS");
        unknown.status = "green".into();
        let receipt = sample_receipt(vec![gap, unknown]);
        let errors = receipt.validate().expect_err("the receipt is invalid");
        assert!(
            errors.iter().any(|e| e.contains("gap code/owner")),
            "{errors:?}"
        );
        assert!(
            errors.iter().any(|e| e.contains("closed vocabulary")),
            "{errors:?}"
        );
    }

    #[test]
    fn rejects_an_unowned_adapter_error_row() {
        // A row the harness could not even execute is not a product result:
        // the receipt's closed vocabulary has no `adapter_error`, so a run
        // that produced one is not trustworthy.
        let mut broken = row("a", "av", "PASS");
        broken.status = "adapter_error".into();
        let receipt = sample_receipt(vec![broken]);
        let errors = receipt.validate().expect_err("an adapter error is refused");
        assert!(
            errors.iter().any(|e| e.contains("closed vocabulary")),
            "{errors:?}"
        );
    }

    #[test]
    fn rejects_a_required_row_without_an_expectation() {
        let mut unbound = row("a", "av", "named_gap");
        unbound.expect.clear();
        let receipt = sample_receipt(vec![unbound]);
        let errors = receipt.validate().expect_err("an expectation is required");
        assert!(
            errors.iter().any(|e| e.contains("independent expectation")),
            "{errors:?}"
        );
    }

    #[test]
    fn rejects_a_miscounted_status_table() {
        let mut receipt = sample_receipt(vec![row("a", "av", "PASS"), row("b", "av", "FAIL")]);
        receipt.status_counts.insert("PASS".into(), 2);
        let errors = receipt.validate().expect_err("counts must match rows");
        assert!(
            errors.iter().any(|e| e.contains("status_counts")),
            "{errors:?}"
        );
    }
}
