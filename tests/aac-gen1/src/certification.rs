//! PLAN-1054 T-05 / T-09 Independent AAC Certification Parent Gate.
//!
//! Enforces V-01..V-05 without falling back to preview certificates,
//! legacy AAVM/AA2R evidence, stale prior-generation reports, missing
//! generations, or masked non-metadata machine code differences.
//! Work stage produces only an `UnsignedCandidate`; publication of a signed
//! certificate belongs to T-07 (review) + T-08 (merge).

use std::collections::BTreeMap;
use std::path::Path;

use sha2::{Digest, Sha256};

use crate::elf::{
    first_diff_offset as elf_first_diff_offset, normalize_elf_for_determinism,
    verify_declared_elf_runtime, verify_declared_gen0_host_elf_runtime,
};
use crate::pe::{first_diff_offset, normalize_pe_for_determinism, verify_declared_runtime_imports};

pub const SUPPORTED_TARGET: &str = "windows-x64-msvc";
pub const SPARK_LINUX_ARM64_TARGET: &str = "aarch64-unknown-linux-gnu";

/// Native binary target format admitted by the independent certification gate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetFormat {
    /// Windows x64 MSVC PE32+ (`windows-x64-msvc`, PLAN-1054/1143 baseline).
    PeX64,
    /// Spark Linux ARM64 static ELF64 (`aarch64-unknown-linux-gnu`, PLAN-1497).
    ElfAarch64,
}

impl TargetFormat {
    pub fn target_platform(self) -> &'static str {
        match self {
            TargetFormat::PeX64 => SUPPORTED_TARGET,
            TargetFormat::ElfAarch64 => SPARK_LINUX_ARM64_TARGET,
        }
    }

    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "windows-x64-msvc" | "windows-x64" | "pe-x64" => Ok(TargetFormat::PeX64),
            "aarch64-unknown-linux-gnu" | "linux-arm64" | "spark-arm64" | "elf-aarch64" => {
                Ok(TargetFormat::ElfAarch64)
            }
            other => Err(format!(
                "unsupported target `{other}` (expected `windows-x64-msvc` or `linux-arm64` / `aarch64-unknown-linux-gnu`)"
            )),
        }
    }

    pub fn from_bundle_platform(platform: &str) -> Option<Self> {
        match platform {
            SUPPORTED_TARGET => Some(TargetFormat::PeX64),
            SPARK_LINUX_ARM64_TARGET => Some(TargetFormat::ElfAarch64),
            _ => None,
        }
    }

    pub fn host_default() -> Self {
        if cfg!(target_os = "linux") {
            TargetFormat::ElfAarch64
        } else {
            TargetFormat::PeX64
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GenerationId {
    Gen1,
    Gen2,
    Gen3,
}

impl GenerationId {
    pub fn label(self) -> &'static str {
        match self {
            GenerationId::Gen1 => "Gen1",
            GenerationId::Gen2 => "Gen2",
            GenerationId::Gen3 => "Gen3",
        }
    }
}

/// PLAN-1143 T-04: one row of a generation's `aac-cl-receipt/1` ledger, reduced
/// to the identity-bearing fields the parent gate binds. A summary count is
/// never admitted on its own: the gate recomputes every count from rows and
/// reconciles each row against the frozen corpus manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LedgerRow {
    pub case: String,
    pub check: String,
    pub status: String,
    pub phase: String,
    pub channel: String,
    pub source_sha256: String,
    pub oracle_sha256: String,
    pub compiler_blake3: String,
    pub executable_blake3: String,
    pub scalar_trap_native_reason: String,
}

/// A generation's whole CL ledger (`aac-cl-receipt/1`) plus the tool identity
/// it claims to have been produced with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CorpusLedger {
    pub generation: String,
    pub suite_sha256: String,
    pub compile_manifest_blake3: String,
    pub rows_total: usize,
    pub rows: Vec<LedgerRow>,
}

/// The closed row-status vocabulary of `aac-cl-receipt/1` (owner:
/// `auto-lang-core::test_cases::ac_gen1_receipt`). `declared_skip` and
/// `no_paired_av_check` are the corpus's own applicability exclusions.
const LEDGER_ROW_STATUSES: &[&str] = &[
    "PASS",
    "FAIL",
    "named_gap",
    "declared_skip",
    "no_paired_av_check",
];
const LEDGER_EXCLUDED_STATUSES: &[&str] = &["declared_skip", "no_paired_av_check"];

fn field(value: &serde_json::Value, key: &str) -> Result<String, String> {
    value
        .get(key)
        .and_then(|value| value.as_str())
        .map(str::to_owned)
        .ok_or_else(|| format!("field {key:?} is missing or not a string"))
}

fn evidence_field(row: &serde_json::Value, key: &str) -> String {
    row["evidence"]
        .get(key)
        .and_then(|value| value.as_str())
        .unwrap_or("")
        .to_owned()
}

impl CorpusLedger {
    /// Read an `aac-cl-receipt/1` document. Only structural errors are
    /// reported here; every trust check is the gate's job.
    pub fn parse_json(text: &str) -> Result<Self, String> {
        let value: serde_json::Value =
            serde_json::from_str(text).map_err(|error| format!("parse the CL receipt: {error}"))?;
        let schema = field(&value, "schema")?;
        if schema != "aac-cl-receipt/1" {
            return Err(format!(
                "receipt schema is {schema:?}, expected \"aac-cl-receipt/1\""
            ));
        }
        let rows = value
            .get("rows")
            .and_then(|rows| rows.as_array())
            .ok_or("field \"rows\" is missing or not an array")?
            .iter()
            .map(|row| {
                Ok(LedgerRow {
                    case: field(row, "case")?,
                    check: field(row, "check")?,
                    status: field(row, "status")?,
                    phase: field(row, "phase").unwrap_or_default(),
                    channel: field(row, "channel").unwrap_or_default(),
                    source_sha256: field(row, "source_sha256").unwrap_or_default(),
                    oracle_sha256: field(row, "oracle_sha256").unwrap_or_default(),
                    compiler_blake3: evidence_field(row, "compiler_blake3"),
                    executable_blake3: evidence_field(row, "executable_blake3"),
                    scalar_trap_native_reason: evidence_field(row, "scalar_trap_native_reason"),
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        Ok(Self {
            generation: field(&value, "generation")?,
            suite_sha256: field(&value, "suite_sha256")?,
            compile_manifest_blake3: field(&value["tool_identity"], "compile_manifest_blake3")?,
            rows_total: value
                .get("rows_total")
                .and_then(|count| count.as_u64())
                .ok_or("field \"rows_total\" is missing or not a counter")?
                as usize,
            rows,
        })
    }
}

/// One row of the frozen corpus manifest (`aac-cl-manifest/1`): the
/// pre-fixed required list, independent of any generation's result. It is a
/// pure function of the corpus suite (case/check identity, independent
/// expectation, source and oracle digests, and the corpus's own
/// applicability exclusions).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestRow {
    pub case: String,
    pub check: String,
    pub required: bool,
    pub source_sha256: String,
    pub oracle_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequiredCorpus {
    pub suite_sha256: String,
    pub rows: Vec<ManifestRow>,
}

impl RequiredCorpus {
    pub const SCHEMA: &'static str = "aac-cl-manifest/1";

    pub fn required_rows(&self) -> impl Iterator<Item = &ManifestRow> {
        self.rows.iter().filter(|row| row.required)
    }

    pub fn denominator(&self) -> usize {
        self.required_rows().count()
    }

    /// Read and structurally validate an `aac-cl-manifest/1` document.
    pub fn parse_json(text: &str) -> Result<Self, String> {
        let value: serde_json::Value = serde_json::from_str(text)
            .map_err(|error| format!("parse the corpus manifest: {error}"))?;
        let schema = field(&value, "schema")?;
        if schema != Self::SCHEMA {
            return Err(format!(
                "manifest schema is {schema:?}, expected {:?}",
                Self::SCHEMA
            ));
        }
        let corpus = Self {
            suite_sha256: field(&value, "suite_sha256")?,
            rows: value
                .get("rows")
                .and_then(|rows| rows.as_array())
                .ok_or("field \"rows\" is missing or not an array")?
                .iter()
                .map(|row| {
                    Ok(ManifestRow {
                        case: field(row, "case")?,
                        check: field(row, "check")?,
                        required: row
                            .get("required")
                            .and_then(|required| required.as_bool())
                            .ok_or("field \"required\" is missing or not a boolean")?,
                        source_sha256: field(row, "source_sha256").unwrap_or_default(),
                        oracle_sha256: field(row, "oracle_sha256").unwrap_or_default(),
                    })
                })
                .collect::<Result<Vec<_>, String>>()?,
        };
        let declared = value
            .get("denominator")
            .and_then(|count| count.as_u64())
            .ok_or("field \"denominator\" is missing or not a counter")?;
        if declared as usize != corpus.denominator() {
            return Err(format!(
                "manifest denominator {declared} disagrees with its {} required rows",
                corpus.denominator()
            ));
        }
        let mut keys = std::collections::BTreeSet::new();
        if corpus.rows.is_empty() || corpus.denominator() == 0 {
            return Err("the frozen corpus manifest carries no required rows".into());
        }
        for row in &corpus.rows {
            if row.case.trim().is_empty() || row.check.trim().is_empty() {
                return Err("the frozen corpus manifest has a row without case/check".into());
            }
            if !keys.insert((&row.case, &row.check)) {
                return Err(format!(
                    "the frozen corpus manifest duplicates row {} :: {}",
                    row.case, row.check
                ));
            }
        }
        Ok(corpus)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CorpusReceipt {
    pub compiler_digest: blake3::Hash,
    /// The row-level ledger the counts were derived from (PLAN-1143). A CL
    /// receipt without a ledger is refused: summary counts alone never pass.
    pub ledger: Option<CorpusLedger>,
    pub corpus_digest: blake3::Hash,
    pub required_rows: usize,
    pub passed_rows: usize,
    pub failed_rows: usize,
    pub pending_rows: usize,
    pub ignored_rows: usize,
    pub error_rows: usize,
    pub legacy_aavm_claimed: bool,
    pub preview_only: bool,
}

#[derive(Debug, Clone)]
pub struct GenerationReceipt {
    pub generation: GenerationId,
    pub parent_compiler_digest: blake3::Hash,
    pub subject_source_digest: blake3::Hash,
    pub stdlib_digest: blake3::Hash,
    pub grammar_digest: blake3::Hash,
    pub bridge_digest: blake3::Hash,
    pub runtime_digest: blake3::Hash,
    pub target_spec: String,
    pub boot_exe_digest: blake3::Hash,
    pub boot_pe_bytes: Vec<u8>,
    pub boot_exit: i32,
    pub compile_exe_digest: blake3::Hash,
    pub compile_pe_bytes: Vec<u8>,
    /// BLAKE3 of the generation's `compile.manifest` bytes: the tool
    /// preparation identity its CL ledger must be bound to.
    pub compile_manifest_blake3: String,
    pub cl_receipt: CorpusReceipt,
    pub cs_receipt: CorpusReceipt,
    pub host_verified: bool,
    pub rust_semantics_fallback: bool,
    pub fake_checked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewSignoff {
    pub reviewer: String,
    pub plan_revision: u32,
    pub reviewed_commit: String,
    pub candidate_digest: blake3::Hash,
}

/// The 10 pure Auto generator modules under `auto-parser/bootstrap/auto-parser-auto/`.
pub const PURE_AUTO_GENERATOR_FILES: [&str; 10] = [
    "gx_tpl_rt.at",
    "gx_tpl_lex.at",
    "gx_tpl_par.at",
    "gx_tpl_ast.at",
    "gx_crypto.at",
    "gx_atom.at",
    "gx_emit_tables.at",
    "gx_emit_modules.at",
    "gx_compile.at",
    "grammar_frontend_gen.at",
];

/// The 5 generated AACE frontend modules emitted per generation.
pub const FRONTEND_FIVE_MODULES: [&str; 5] = [
    "aace_frontend_rt.at",
    "aace_gen_kinds.at",
    "aace_gen_lexer.at",
    "aace_gen_parser.at",
    "aace_gen_ast.at",
];

/// PLAN-1508 (M8 A2): required direct-AAC static ELF64 build path for the
/// 3-generation pure Auto generator (zero `ace-core`, zero `a2x-rust`, zero `rustc`).
pub const DIRECT_AAC_GENERATOR_BUILD_PATH: &str = "aac-direct-native-elf64";

/// Check whether a module path/case names one of the five retired handwritten
/// syntax files (`syntax_{program,lexer,parse,grammar_data,frontend}.at`).
pub fn is_handwritten_syntax_module_name(name: &str) -> bool {
    let base = name.rsplit('/').next().unwrap_or(name);
    let with_ext = if base.ends_with(".at") {
        base.to_owned()
    } else {
        format!("{base}.at")
    };
    crate::HANDWRITTEN_SYNTAX_FILES.contains(&with_ext.as_str())
}

/// Fail-closed gate verifying a module closure contains zero handwritten syntax
/// files and zero handwritten syntax imports.
pub fn verify_closure_no_handwritten_syntax(
    modules: &[(String, String)],
) -> Result<(), GateRefusal> {
    crate::verify_generated_frontend_closure(modules)
        .map_err(|detail| GateRefusal::new("cert.handwritten-syntax-smuggled", detail))
}

/// Canonical SHA-256 over a sorted `(file -> sha256)` map: `"{file}:{sha256}\n"`.
pub fn canonical_map_sha256(entries: &BTreeMap<String, String>) -> String {
    let mut hasher = Sha256::new();
    for (file, digest) in entries {
        hasher.update(file.as_bytes());
        hasher.update(b":");
        hasher.update(digest.as_bytes());
        hasher.update(b"\n");
    }
    format!("{:x}", hasher.finalize())
}

/// Per-generation pure Auto generator rebuild & 5-module emission evidence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrontendGenEntry {
    pub generation: String,
    pub compiler_exe_sha256: String,
    pub generator_exe_sha256: String,
    pub generator_build_path: String,
    pub profile: String,
    pub emitted_modules: BTreeMap<String, String>,
    pub combined_emitted_sha256: String,
    pub locked_match: bool,
}

/// 1-byte grammar tamper negative-control evidence recorded during 3-gen preparation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrammarTamperControl {
    pub mutated_offset: u64,
    pub clean_grammar_sha256: String,
    pub tampered_grammar_sha256: String,
    pub clean_digest: String,
    pub tamper_digest: String,
    pub tamper_detected: bool,
}

/// PLAN-1504 (M7 C1): 3-generation pure Auto generator + 5-module frontend receipt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrontendGenReceipt {
    pub schema: String,
    pub auto_parser_commit: String,
    pub generator_source_files: BTreeMap<String, String>,
    pub generator_source_sha256: String,
    pub grammar_source_sha256: String,
    pub locked_modules_sha256: BTreeMap<String, String>,
    pub locked_combined_sha256: String,
    pub gen1: FrontendGenEntry,
    pub gen2: FrontendGenEntry,
    pub gen3: FrontendGenEntry,
    pub multi_profile_summary: BTreeMap<String, String>,
    pub tamper_control: GrammarTamperControl,
}

fn parse_string_map(
    value: &serde_json::Value,
    key: &str,
) -> Result<BTreeMap<String, String>, String> {
    let obj = value
        .get(key)
        .and_then(|v| v.as_object())
        .ok_or_else(|| format!("field {key:?} is missing or not an object"))?;
    let mut out = BTreeMap::new();
    for (k, v) in obj {
        let s = v
            .as_str()
            .ok_or_else(|| format!("field {key}.{k} is not a string"))?;
        out.insert(k.clone(), s.to_owned());
    }
    Ok(out)
}

fn parse_frontend_gen_entry(
    value: &serde_json::Value,
    key: &str,
) -> Result<FrontendGenEntry, String> {
    let obj = value
        .get(key)
        .ok_or_else(|| format!("field {key:?} is missing"))?;
    let locked_match = obj
        .get("locked_match")
        .and_then(|v| v.as_bool())
        .ok_or_else(|| format!("field {key}.locked_match is missing or not a bool"))?;
    Ok(FrontendGenEntry {
        generation: field(obj, "generation")?,
        compiler_exe_sha256: field(obj, "compiler_exe_sha256")?,
        generator_exe_sha256: field(obj, "generator_exe_sha256")?,
        generator_build_path: field(obj, "generator_build_path")?,
        profile: field(obj, "profile")?,
        emitted_modules: parse_string_map(obj, "emitted_modules")?,
        combined_emitted_sha256: field(obj, "combined_emitted_sha256")?,
        locked_match,
    })
}

impl FrontendGenReceipt {
    pub const SCHEMA: &'static str = "m7.c1.frontend-gen/1";

    pub fn parse_json(text: &str) -> Result<Self, String> {
        let value: serde_json::Value = serde_json::from_str(text)
            .map_err(|error| format!("parse frontend-gen receipt: {error}"))?;
        let tamper_obj = value
            .get("tamper_control")
            .ok_or("field \"tamper_control\" is missing")?;
        let mutated_offset = tamper_obj
            .get("mutated_offset")
            .and_then(|v| v.as_u64())
            .ok_or("field \"tamper_control.mutated_offset\" is missing or not a u64")?;
        let tamper_detected = tamper_obj
            .get("tamper_detected")
            .and_then(|v| v.as_bool())
            .ok_or("field \"tamper_control.tamper_detected\" is missing or not a bool")?;
        let multi_profile_summary = match value.get("multi_profile_summary") {
            Some(_) => parse_string_map(&value, "multi_profile_summary")?,
            None => BTreeMap::new(),
        };
        Ok(Self {
            schema: field(&value, "schema")?,
            auto_parser_commit: field(&value, "auto_parser_commit")?,
            generator_source_files: parse_string_map(&value, "generator_source_files")?,
            generator_source_sha256: field(&value, "generator_source_sha256")?,
            grammar_source_sha256: field(&value, "grammar_source_sha256")?,
            locked_modules_sha256: parse_string_map(&value, "locked_modules_sha256")?,
            locked_combined_sha256: field(&value, "locked_combined_sha256")?,
            gen1: parse_frontend_gen_entry(&value, "gen1")?,
            gen2: parse_frontend_gen_entry(&value, "gen2")?,
            gen3: parse_frontend_gen_entry(&value, "gen3")?,
            multi_profile_summary,
            tamper_control: GrammarTamperControl {
                mutated_offset,
                clean_grammar_sha256: field(tamper_obj, "clean_grammar_sha256")?,
                tampered_grammar_sha256: field(tamper_obj, "tampered_grammar_sha256")?,
                clean_digest: field(tamper_obj, "clean_digest")?,
                tamper_digest: field(tamper_obj, "tamper_digest")?,
                tamper_detected,
            },
        })
    }
}

fn is_hex_of_len(text: &str, len: usize) -> bool {
    text.len() == len && text.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Independent verification of a 3-generation pure Auto generator & 5-module frontend receipt.
///
/// Enforces fail-closed:
/// - `cert.generator-tamper`: invalid schema/commit, missing/mismatched 10 generator `.at` source
///   digests, missing/mismatched generator or compiler SHA-256 bindings, grammar source drift, or
///   broken/missing 1-byte grammar tamper negative control.
/// - `cert.frontend-gen-mismatch`: missing/invalid 5-module SHA-256 map, cross-generation
///   (`gen1 != gen2` or `gen2 != gen3`) divergence in any emitted module or combined digest, or
///   drift against locked `tests/aac-syntax/fixtures/aace-frontend/aac/*.at` fixtures.
pub fn verify_three_gen_frontend_receipts(
    receipt: &FrontendGenReceipt,
    expected_gen_compilers: Option<[&str; 3]>,
    expected_grammar_sha256: Option<&str>,
    expected_locked_modules: Option<&BTreeMap<String, String>>,
) -> Result<blake3::Hash, GateRefusal> {
    if receipt.schema != FrontendGenReceipt::SCHEMA {
        return Err(GateRefusal::new(
            "cert.generator-tamper",
            format!(
                "frontend-gen receipt schema {:?} != {:?}",
                receipt.schema,
                FrontendGenReceipt::SCHEMA
            ),
        ));
    }
    if !is_hex_of_len(&receipt.auto_parser_commit, 40) {
        return Err(GateRefusal::new(
            "cert.generator-tamper",
            format!(
                "auto_parser_commit {:?} is not a 40-hex commit SHA",
                receipt.auto_parser_commit
            ),
        ));
    }
    if receipt.generator_source_files.len() != PURE_AUTO_GENERATOR_FILES.len() {
        return Err(GateRefusal::new(
            "cert.generator-tamper",
            format!(
                "generator_source_files carries {} entries, expected {}",
                receipt.generator_source_files.len(),
                PURE_AUTO_GENERATOR_FILES.len()
            ),
        ));
    }
    for file in PURE_AUTO_GENERATOR_FILES {
        let Some(digest) = receipt.generator_source_files.get(file) else {
            return Err(GateRefusal::new(
                "cert.generator-tamper",
                format!("generator_source_files is missing required pure Auto module {file}"),
            ));
        };
        if !is_sha256_hex(digest) {
            return Err(GateRefusal::new(
                "cert.generator-tamper",
                format!("generator_source_files[{file}] is not a valid SHA-256 digest"),
            ));
        }
    }
    let recomputed_gen_src = canonical_map_sha256(&receipt.generator_source_files);
    if !is_sha256_hex(&receipt.generator_source_sha256)
        || receipt.generator_source_sha256 != recomputed_gen_src
    {
        return Err(GateRefusal::new(
            "cert.generator-tamper",
            format!(
                "generator_source_sha256 {} disagrees with canonical 10-module digest {}",
                receipt.generator_source_sha256, recomputed_gen_src
            ),
        ));
    }
    if !is_sha256_hex(&receipt.grammar_source_sha256) {
        return Err(GateRefusal::new(
            "cert.generator-tamper",
            format!(
                "grammar_source_sha256 {:?} is not a valid SHA-256 digest",
                receipt.grammar_source_sha256
            ),
        ));
    }
    if let Some(expected_grammar) = expected_grammar_sha256 {
        if receipt.grammar_source_sha256 != expected_grammar {
            return Err(GateRefusal::new(
                "cert.generator-tamper",
                format!(
                    "grammar_source_sha256 {} disagrees with frozen grammars/auto-source.at {}",
                    receipt.grammar_source_sha256, expected_grammar
                ),
            ));
        }
    }

    // Validate locked 5-module reference map.
    if receipt.locked_modules_sha256.len() != FRONTEND_FIVE_MODULES.len() {
        return Err(GateRefusal::new(
            "cert.frontend-gen-mismatch",
            format!(
                "locked_modules_sha256 carries {} entries, expected {}",
                receipt.locked_modules_sha256.len(),
                FRONTEND_FIVE_MODULES.len()
            ),
        ));
    }
    for file in FRONTEND_FIVE_MODULES {
        let Some(digest) = receipt.locked_modules_sha256.get(file) else {
            return Err(GateRefusal::new(
                "cert.frontend-gen-mismatch",
                format!("locked_modules_sha256 is missing {file}"),
            ));
        };
        if !is_sha256_hex(digest) {
            return Err(GateRefusal::new(
                "cert.frontend-gen-mismatch",
                format!("locked_modules_sha256[{file}] is not a valid SHA-256 digest"),
            ));
        }
    }
    let recomputed_locked = canonical_map_sha256(&receipt.locked_modules_sha256);
    if !is_sha256_hex(&receipt.locked_combined_sha256)
        || receipt.locked_combined_sha256 != recomputed_locked
    {
        return Err(GateRefusal::new(
            "cert.frontend-gen-mismatch",
            format!(
                "locked_combined_sha256 {} disagrees with canonical 5-module digest {}",
                receipt.locked_combined_sha256, recomputed_locked
            ),
        ));
    }
    if let Some(expected_locked) = expected_locked_modules {
        if &receipt.locked_modules_sha256 != expected_locked {
            return Err(GateRefusal::new(
                "cert.frontend-gen-mismatch",
                "locked_modules_sha256 disagrees with frozen tests/aac-syntax/fixtures/aace-frontend/aac/*.at",
            ));
        }
    }

    let entries = [
        ("gen1", &receipt.gen1, expected_gen_compilers.map(|c| c[0])),
        ("gen2", &receipt.gen2, expected_gen_compilers.map(|c| c[1])),
        ("gen3", &receipt.gen3, expected_gen_compilers.map(|c| c[2])),
    ];
    for (expected_gen, entry, expected_compiler) in entries {
        if !entry.generation.eq_ignore_ascii_case(expected_gen) {
            return Err(GateRefusal::new(
                "cert.frontend-gen-mismatch",
                format!(
                    "expected generation {:?} entry, found {:?}",
                    expected_gen, entry.generation
                ),
            ));
        }
        if !is_sha256_hex(&entry.generator_exe_sha256) {
            return Err(GateRefusal::new(
                "cert.generator-tamper",
                format!(
                    "{expected_gen} generator_exe_sha256 {:?} is not a valid SHA-256 digest",
                    entry.generator_exe_sha256
                ),
            ));
        }
        if !is_sha256_hex(&entry.compiler_exe_sha256) {
            return Err(GateRefusal::new(
                "cert.generator-tamper",
                format!(
                    "{expected_gen} compiler_exe_sha256 {:?} is not a valid SHA-256 digest",
                    entry.compiler_exe_sha256
                ),
            ));
        }
        if entry.generator_build_path.trim().is_empty() {
            return Err(GateRefusal::new(
                "cert.generator-tamper",
                format!("{expected_gen} generator_build_path is empty"),
            ));
        }
        if entry.generator_build_path != DIRECT_AAC_GENERATOR_BUILD_PATH {
            return Err(GateRefusal::new(
                "cert.generator-tamper",
                format!(
                    "{expected_gen} generator_build_path {:?} is not direct AAC native static ELF64 ({:?}); non-direct-AAC generator impersonation refused",
                    entry.generator_build_path, DIRECT_AAC_GENERATOR_BUILD_PATH
                ),
            ));
        }
        if let Some(expected_comp) = expected_compiler {
            if entry.compiler_exe_sha256 != expected_comp {
                return Err(GateRefusal::new(
                    "cert.generator-tamper",
                    format!(
                        "{expected_gen} generator receipt binds compiler {} instead of admitted generation compiler {}",
                        entry.compiler_exe_sha256, expected_comp
                    ),
                ));
            }
        }
        if entry.emitted_modules.len() != FRONTEND_FIVE_MODULES.len() {
            return Err(GateRefusal::new(
                "cert.frontend-gen-mismatch",
                format!(
                    "{expected_gen} emitted_modules carries {} files, expected {}",
                    entry.emitted_modules.len(),
                    FRONTEND_FIVE_MODULES.len()
                ),
            ));
        }
        for file in FRONTEND_FIVE_MODULES {
            let Some(digest) = entry.emitted_modules.get(file) else {
                return Err(GateRefusal::new(
                    "cert.frontend-gen-mismatch",
                    format!("{expected_gen} emitted_modules is missing {file}"),
                ));
            };
            if !is_sha256_hex(digest) {
                return Err(GateRefusal::new(
                    "cert.frontend-gen-mismatch",
                    format!("{expected_gen} emitted_modules[{file}] is not a valid SHA-256 digest"),
                ));
            }
        }
        let recomputed = canonical_map_sha256(&entry.emitted_modules);
        if !is_sha256_hex(&entry.combined_emitted_sha256)
            || entry.combined_emitted_sha256 != recomputed
        {
            return Err(GateRefusal::new(
                "cert.frontend-gen-mismatch",
                format!(
                    "{expected_gen} combined_emitted_sha256 {} disagrees with canonical 5-module digest {}",
                    entry.combined_emitted_sha256, recomputed
                ),
            ));
        }
        if !entry.locked_match || entry.emitted_modules != receipt.locked_modules_sha256 {
            return Err(GateRefusal::new(
                "cert.frontend-gen-mismatch",
                format!(
                    "{expected_gen} emitted 5-module frontend disagrees with locked aac fixtures (locked_match={})",
                    entry.locked_match
                ),
            ));
        }
    }

    // Gen2 and Gen3 pure-AAC-compiled generator ELFs must also converge to 0-byte fixed point.
    if receipt.gen2.generator_exe_sha256 != receipt.gen3.generator_exe_sha256 {
        return Err(GateRefusal::new(
            "cert.generator-tamper",
            format!(
                "gen2 vs gen3 direct-AAC generator ELF64 SHA-256 diverged: gen2={} gen3={}",
                receipt.gen2.generator_exe_sha256, receipt.gen3.generator_exe_sha256
            ),
        ));
    }

    // Strict cross-generation 5-module byte-for-byte identity: Gen1 == Gen2 == Gen3.
    for file in FRONTEND_FIVE_MODULES {
        let d1 = &receipt.gen1.emitted_modules[file];
        let d2 = &receipt.gen2.emitted_modules[file];
        let d3 = &receipt.gen3.emitted_modules[file];
        if d1 != d2 || d2 != d3 {
            return Err(GateRefusal::new(
                "cert.frontend-gen-mismatch",
                format!(
                    "cross-generation 5-module mismatch on {file}: gen1={d1} gen2={d2} gen3={d3}"
                ),
            ));
        }
    }
    if receipt.gen1.combined_emitted_sha256 != receipt.gen2.combined_emitted_sha256
        || receipt.gen2.combined_emitted_sha256 != receipt.gen3.combined_emitted_sha256
    {
        return Err(GateRefusal::new(
            "cert.frontend-gen-mismatch",
            format!(
                "cross-generation combined digest mismatch: gen1={} gen2={} gen3={}",
                receipt.gen1.combined_emitted_sha256,
                receipt.gen2.combined_emitted_sha256,
                receipt.gen3.combined_emitted_sha256
            ),
        ));
    }

    // Validate 1-byte grammar tamper negative control.
    let tc = &receipt.tamper_control;
    if !tc.tamper_detected {
        return Err(GateRefusal::new(
            "cert.generator-tamper",
            "1-byte grammar tamper control reported tamper_detected=false",
        ));
    }
    if tc.clean_grammar_sha256 != receipt.grammar_source_sha256 {
        return Err(GateRefusal::new(
            "cert.generator-tamper",
            format!(
                "tamper_control.clean_grammar_sha256 {} != grammar_source_sha256 {}",
                tc.clean_grammar_sha256, receipt.grammar_source_sha256
            ),
        ));
    }
    if !is_sha256_hex(&tc.tampered_grammar_sha256)
        || tc.tampered_grammar_sha256 == tc.clean_grammar_sha256
    {
        return Err(GateRefusal::new(
            "cert.generator-tamper",
            "tamper_control.tampered_grammar_sha256 is invalid or identical to clean grammar",
        ));
    }
    if tc.clean_digest != receipt.gen1.combined_emitted_sha256 {
        return Err(GateRefusal::new(
            "cert.generator-tamper",
            format!(
                "tamper_control.clean_digest {} != gen1.combined_emitted_sha256 {}",
                tc.clean_digest, receipt.gen1.combined_emitted_sha256
            ),
        ));
    }
    if tc.tamper_digest.trim().is_empty() || tc.tamper_digest == tc.clean_digest {
        return Err(GateRefusal::new(
            "cert.generator-tamper",
            "1-byte grammar tamper control failed to produce a distinct tamper_digest",
        ));
    }

    let mut hasher = blake3::Hasher::new_derive_key("m7-c1-frontend-gen-binding/1");
    for part in [
        receipt.auto_parser_commit.as_str(),
        receipt.generator_source_sha256.as_str(),
        receipt.grammar_source_sha256.as_str(),
        receipt.gen1.generator_exe_sha256.as_str(),
        receipt.gen2.generator_exe_sha256.as_str(),
        receipt.gen3.generator_exe_sha256.as_str(),
        receipt.gen1.combined_emitted_sha256.as_str(),
        tc.tampered_grammar_sha256.as_str(),
        tc.tamper_digest.as_str(),
    ] {
        hasher.update(&(part.len() as u64).to_le_bytes());
        hasher.update(part.as_bytes());
    }
    Ok(hasher.finalize())
}

#[derive(Debug, Clone)]
pub struct CertificationBundle {
    pub target_platform: String,
    pub expected_subject_digest: blake3::Hash,
    pub expected_boot_exit: i32,
    pub gen0_compiler_digest: blake3::Hash,
    /// The frozen required CL list every generation's ledger is reconciled
    /// against (PLAN-1143). Fixed from the corpus before any result exists.
    pub required_corpus: RequiredCorpus,
    /// Optional per-module CS required list (PLAN-1143 T-07). When `Some`,
    /// every generation must supply a ledger-backed `cs_receipt` reconciled
    /// against this frozen module list.
    pub required_cs_corpus: Option<RequiredCorpus>,
    pub gen1: Option<GenerationReceipt>,
    pub gen2: Option<GenerationReceipt>,
    pub gen3: Option<GenerationReceipt>,
    /// Optional M7 C1 3-generation pure Auto generator & 5-module frontend receipt.
    pub frontend_gen_receipt: Option<FrontendGenReceipt>,
    pub review_signoff: Option<ReviewSignoff>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateRefusal {
    pub code: &'static str,
    pub detail: String,
}

impl GateRefusal {
    fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeterminismCheck {
    pub boot_normalized_blake3: blake3::Hash,
    pub compile_normalized_blake3: blake3::Hash,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CertificationOutcome {
    UnsignedCandidate {
        target_platform: String,
        subject_source_digest: blake3::Hash,
        candidate_digest: blake3::Hash,
        determinism: DeterminismCheck,
    },
    ReviewedCandidate {
        target_platform: String,
        subject_source_digest: blake3::Hash,
        candidate_digest: blake3::Hash,
        determinism: DeterminismCheck,
        review_signoff: ReviewSignoff,
    },
}

fn is_sha256_hex(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Derive the counted receipt from one generation's row ledger, reconciling
/// every row against the frozen corpus manifest (PLAN-1143 T-04 / V-04).
///
/// Refuses, fail-closed and by name: a ledger for another suite or another
/// generation, an identity not bound to the generation's compiler
/// preparation, a row total that disagrees with the rows, duplicate rows,
/// rows outside the frozen manifest, a required row re-labelled as a corpus
/// exclusion, a status outside the closed vocabulary, a PASS that is not bound
/// to the manifest's source/oracle identity or to this generation's compiler
/// and native product, and any absent required row.
pub fn evaluate_corpus_ledger(
    generation: GenerationId,
    kind: &str,
    ledger: &CorpusLedger,
    expected_compiler: blake3::Hash,
    expected_compile_manifest_blake3: Option<&str>,
    required: &RequiredCorpus,
) -> Result<CorpusReceipt, GateRefusal> {
    let label = generation.label();
    if ledger.suite_sha256 != required.suite_sha256 {
        return Err(GateRefusal::new(
            "cert.corpus-mismatch",
            format!(
                "{label} {kind} ledger is for suite {} instead of the frozen corpus {}",
                ledger.suite_sha256, required.suite_sha256
            ),
        ));
    }
    if !ledger.generation.eq_ignore_ascii_case(label) {
        return Err(GateRefusal::new(
            "cert.stale-generation-report",
            format!(
                "{label} {kind} ledger names generation {:?}; a report of another generation cannot stand in for {label}",
                ledger.generation
            ),
        ));
    }
    if let Some(expected) = expected_compile_manifest_blake3 {
        if ledger.compile_manifest_blake3 != expected {
            return Err(GateRefusal::new(
                "cert.identity-drift",
                format!(
                    "{label} {kind} ledger binds compile manifest {} instead of the generation's {}",
                    ledger.compile_manifest_blake3, expected
                ),
            ));
        }
    }
    if ledger.rows_total != ledger.rows.len() {
        return Err(GateRefusal::new(
            "cert.ledger-inconsistent",
            format!(
                "{label} {kind} ledger declares {} rows but carries {}",
                ledger.rows_total,
                ledger.rows.len()
            ),
        ));
    }
    let expected_compiler_hex = expected_compiler.to_hex().to_string();
    let manifest: std::collections::BTreeMap<(&str, &str), &ManifestRow> = required
        .rows
        .iter()
        .map(|row| ((row.case.as_str(), row.check.as_str()), row))
        .collect();
    let incomplete_code = if kind == "CL" {
        "cert.cl-incomplete"
    } else {
        "cert.cs-incomplete"
    };
    let mut seen: std::collections::BTreeSet<(&str, &str)> = std::collections::BTreeSet::new();
    let mut receipt = CorpusReceipt {
        compiler_digest: expected_compiler,
        corpus_digest: blake3::hash(required.suite_sha256.as_bytes()),
        ledger: None,
        required_rows: required.denominator(),
        passed_rows: 0,
        failed_rows: 0,
        pending_rows: 0,
        ignored_rows: 0,
        error_rows: 0,
        legacy_aavm_claimed: false,
        preview_only: false,
    };
    for row in &ledger.rows {
        if kind == "CS" && is_handwritten_syntax_module_name(&row.case) {
            return Err(GateRefusal::new(
                "cert.handwritten-syntax-smuggled",
                format!(
                    "{label} {kind} ledger contains retired handwritten syntax file {}",
                    row.case
                ),
            ));
        }
        let key = (row.case.as_str(), row.check.as_str());
        if !seen.insert(key) {
            return Err(GateRefusal::new(
                "cert.duplicate-row",
                format!(
                    "{label} {kind} ledger duplicates row {} :: {}",
                    row.case, row.check
                ),
            ));
        }
        let Some(frozen) = manifest.get(&key) else {
            return Err(GateRefusal::new(
                "cert.unexpected-row",
                format!(
                    "{label} {kind} ledger row {} :: {} is outside the frozen corpus manifest",
                    row.case, row.check
                ),
            ));
        };
        let excluded = LEDGER_EXCLUDED_STATUSES.contains(&row.status.as_str());
        if !LEDGER_ROW_STATUSES.contains(&row.status.as_str()) {
            receipt.error_rows += 1;
            continue;
        }
        if excluded {
            if frozen.required {
                return Err(GateRefusal::new(
                    incomplete_code,
                    format!(
                        "{label} {kind} required row {} :: {} is re-labelled {:?} (a required row cannot become a corpus exclusion)",
                        row.case, row.check, row.status
                    ),
                ));
            }
            receipt.ignored_rows += 1;
            continue;
        }
        if !frozen.required {
            return Err(GateRefusal::new(
                "cert.unexpected-row",
                format!(
                    "{label} {kind} ledger reports corpus exclusion {} :: {} as {:?}",
                    row.case, row.check, row.status
                ),
            ));
        }
        match row.status.as_str() {
            "FAIL" => receipt.failed_rows += 1,
            "named_gap" => receipt.pending_rows += 1,
            "PASS" => {
                if !row.source_sha256.is_empty()
                    && !frozen.source_sha256.is_empty()
                    && row.source_sha256 != frozen.source_sha256
                {
                    return Err(GateRefusal::new(
                        "cert.source-mismatch",
                        format!(
                            "{label} {kind} PASS row {} :: {} was judged on source {} instead of the corpus source {}",
                            row.case, row.check, row.source_sha256, frozen.source_sha256
                        ),
                    ));
                }
                if row.oracle_sha256 != frozen.oracle_sha256 || !is_sha256_hex(&row.oracle_sha256) {
                    return Err(GateRefusal::new(
                        "cert.oracle-mismatch",
                        format!(
                            "{label} {kind} PASS row {} :: {} cites oracle {} instead of the corpus oracle {}",
                            row.case, row.check, row.oracle_sha256, frozen.oracle_sha256
                        ),
                    ));
                }
                if !row.compiler_blake3.is_empty() && row.compiler_blake3 != expected_compiler_hex {
                    return Err(GateRefusal::new(
                        "cert.stale-generation-report",
                        format!(
                            "{label} {kind} PASS row {} :: {} was produced by compiler {} instead of this generation's {}",
                            row.case, row.check, row.compiler_blake3, expected_compiler_hex
                        ),
                    ));
                }
                if row.phase == "run" {
                    // An executed PASS must bind this generation's compiler
                    // and the native product it really ran.
                    if row.compiler_blake3.is_empty() {
                        return Err(GateRefusal::new(
                            "cert.stale-generation-report",
                            format!(
                                "{label} {kind} PASS run row {} :: {} binds no compiler identity",
                                row.case, row.check
                            ),
                        ));
                    }
                    if row.channel.is_empty() {
                        return Err(GateRefusal::new(
                            "cert.identity-drift",
                            format!(
                                "{label} {kind} PASS run row {} :: {} records no entry channel",
                                row.case, row.check
                            ),
                        ));
                    }
                    if row.executable_blake3.is_empty() && row.scalar_trap_native_reason.is_empty()
                    {
                        return Err(GateRefusal::new(
                            "cert.identity-drift",
                            format!(
                                "{label} {kind} PASS run row {} :: {} binds no native product identity",
                                row.case, row.check
                            ),
                        ));
                    }
                }
                receipt.passed_rows += 1;
            }
            // The closed-vocabulary check above admits only PASS / FAIL /
            // named_gap here.
            _ => receipt.error_rows += 1,
        }
    }
    let present_required = seen
        .iter()
        .filter(|key| manifest.get(key).is_some_and(|row| row.required))
        .count();
    if present_required != receipt.required_rows {
        let absent: Vec<String> = required
            .required_rows()
            .filter(|row| !seen.contains(&(row.case.as_str(), row.check.as_str())))
            .take(8)
            .map(|row| format!("{} :: {}", row.case, row.check))
            .collect();
        return Err(GateRefusal::new(
            incomplete_code,
            format!(
                "{label} {kind} ledger under-reports the denominator: {present_required}/{} required rows present, {} absent (e.g. {})",
                receipt.required_rows,
                receipt.required_rows - present_required,
                absent.join(", ")
            ),
        ));
    }
    if receipt.error_rows > 0 {
        return Err(GateRefusal::new(
            "cert.adapter-error",
            format!(
                "{label} {kind} ledger carries {} row(s) outside the closed status vocabulary",
                receipt.error_rows
            ),
        ));
    }
    Ok(receipt)
}

fn verify_corpus_receipt(
    generation: GenerationId,
    kind: &str,
    receipt: &CorpusReceipt,
    expected_compiler: blake3::Hash,
    expected_compile_manifest_blake3: Option<&str>,
    required: &RequiredCorpus,
    expected_ledger_required: Option<&RequiredCorpus>,
) -> Result<(), GateRefusal> {
    if receipt.legacy_aavm_claimed {
        return Err(GateRefusal::new(
            "cert.legacy-aavm-evidence",
            format!(
                "{} {} claims legacy AAVM/AA2R evidence (V-02 refusal)",
                generation.label(),
                kind
            ),
        ));
    }
    if receipt.preview_only {
        return Err(GateRefusal::new(
            "cert.preview-only",
            format!(
                "{} {} is marked preview-only (T-09 refusal)",
                generation.label(),
                kind
            ),
        ));
    }
    if receipt.compiler_digest != expected_compiler {
        return Err(GateRefusal::new(
            "cert.stale-generation-report",
            format!(
                "{} {} receipt binds compiler {} instead of current generation compiler {} (V-05/T-09)",
                generation.label(),
                kind,
                receipt.compiler_digest,
                expected_compiler
            ),
        ));
    }
    if kind == "CL" || expected_ledger_required.is_some() || receipt.ledger.is_some() {
        let ledger_required = expected_ledger_required.unwrap_or(required);
        // PLAN-1143: a ledger-backed CL/CS receipt is only as trustworthy as its row ledger.
        let ledger = receipt.ledger.as_ref().ok_or_else(|| {
            GateRefusal::new(
                "cert.ledger-missing",
                format!(
                    "{} {kind} receipt carries summary counts without a row ledger",
                    generation.label()
                ),
            )
        })?;
        let derived = evaluate_corpus_ledger(
            generation,
            kind,
            ledger,
            expected_compiler,
            expected_compile_manifest_blake3,
            ledger_required,
        )?;
        if derived.passed_rows != receipt.passed_rows
            || derived.failed_rows != receipt.failed_rows
            || derived.pending_rows != receipt.pending_rows
            || derived.ignored_rows != receipt.ignored_rows
            || derived.required_rows != receipt.required_rows
            || receipt.error_rows > 0
        {
            return Err(GateRefusal::new(
                "cert.ledger-count-mismatch",
                format!(
                "{} {kind} receipt counts (passed={} failed={} pending={} ignored={} errors={}) disagree with its ledger (passed={} failed={} pending={} ignored={})",
                generation.label(),
                receipt.passed_rows,
                    receipt.failed_rows,
                    receipt.pending_rows,
                    receipt.ignored_rows,
                    receipt.error_rows,
                    derived.passed_rows,
                    derived.failed_rows,
                    derived.pending_rows,
                    derived.ignored_rows
                ),
            ));
        }
    }
    // A ledger-backed CL receipt already proved that every excluded row is
    // a corpus-declared exclusion of the frozen manifest (a required row
    // re-labelled as excluded was refused above), so its excluded rows are
    // the corpus's own applicability and not an ignored obligation. A CS
    // receipt without a ledger keeps the strict rule: any ignored row is
    // incomplete.
    let ignored_is_incomplete = kind != "CL" || receipt.ledger.is_none();
    if let Some(refusal) = corpus_incomplete(generation, kind, receipt, ignored_is_incomplete) {
        return Err(refusal);
    }
    Ok(())
}

/// The completeness rule of a corpus receipt: every required row passed, and
/// nothing failed, is pending, ignored or errored. `ignored_is_incomplete`
/// is whether excluded rows count against it (see `verify_corpus_receipt`).
pub fn corpus_incomplete(
    generation: GenerationId,
    kind: &str,
    receipt: &CorpusReceipt,
    ignored_is_incomplete: bool,
) -> Option<GateRefusal> {
    let incomplete = receipt.required_rows == 0
        || receipt.passed_rows != receipt.required_rows
        || receipt.failed_rows > 0
        || receipt.pending_rows > 0
        || (ignored_is_incomplete && receipt.ignored_rows > 0)
        || receipt.error_rows > 0;
    if !incomplete {
        return None;
    }
    let code = if kind == "CL" {
        "cert.cl-incomplete"
    } else {
        "cert.cs-incomplete"
    };
    Some(GateRefusal::new(
        code,
        format!(
            "{} {} incomplete: passed={}/{} failed={} pending={} ignored={} errors={}",
            generation.label(),
            kind,
            receipt.passed_rows,
            receipt.required_rows,
            receipt.failed_rows,
            receipt.pending_rows,
            receipt.ignored_rows,
            receipt.error_rows
        ),
    ))
}

fn verify_generation(
    target: TargetFormat,
    receipt: &GenerationReceipt,
    expected_id: GenerationId,
    expected_parent: blake3::Hash,
    expected_subject: blake3::Hash,
    expected_boot_exit: i32,
    required: &RequiredCorpus,
    required_cs: Option<&RequiredCorpus>,
) -> Result<(), GateRefusal> {
    if receipt.generation != expected_id {
        return Err(GateRefusal::new(
            "cert.missing-generation",
            format!(
                "expected {} receipt, found {}",
                expected_id.label(),
                receipt.generation.label()
            ),
        ));
    }
    if receipt.subject_source_digest != expected_subject {
        return Err(GateRefusal::new(
            "cert.source-mismatch",
            format!(
                "{} subject source digest {} differs from frozen S digest {} (V-04)",
                expected_id.label(),
                receipt.subject_source_digest,
                expected_subject
            ),
        ));
    }
    if receipt.parent_compiler_digest != expected_parent {
        return Err(GateRefusal::new(
            "cert.chain-broken",
            format!(
                "{} parent compiler digest {} differs from expected parent {}",
                expected_id.label(),
                receipt.parent_compiler_digest,
                expected_parent
            ),
        ));
    }
    if expected_boot_exit == 0 || receipt.boot_exit != expected_boot_exit {
        return Err(GateRefusal::new(
            "cert.boot-oracle-mismatch",
            format!(
                "{} boot exit {} != expected {}",
                expected_id.label(),
                receipt.boot_exit,
                expected_boot_exit
            ),
        ));
    }
    if receipt.rust_semantics_fallback {
        return Err(GateRefusal::new(
            "cert.hidden-rust-fallback",
            format!("{} reports Rust semantics fallback", expected_id.label()),
        ));
    }
    if receipt.fake_checked {
        return Err(GateRefusal::new(
            "cert.fake-checked",
            format!(
                "{} reports synthetic/fake Checked flag",
                expected_id.label()
            ),
        ));
    }
    if !receipt.host_verified {
        return Err(GateRefusal::new(
            "cert.unverified-host",
            format!(
                "{} real host execution was not verified",
                expected_id.label()
            ),
        ));
    }
    if blake3::hash(&receipt.boot_pe_bytes) != receipt.boot_exe_digest {
        return Err(GateRefusal::new(
            "cert.identity-drift",
            format!(
                "{} boot PE bytes do not match boot_exe_digest",
                expected_id.label()
            ),
        ));
    }
    if blake3::hash(&receipt.compile_pe_bytes) != receipt.compile_exe_digest {
        return Err(GateRefusal::new(
            "cert.identity-drift",
            format!(
                "{} compile PE bytes do not match compile_exe_digest",
                expected_id.label()
            ),
        ));
    }
    match target {
        TargetFormat::PeX64 => {
            verify_declared_runtime_imports(&receipt.boot_pe_bytes).map_err(|detail| {
                GateRefusal::new(
                    "cert.hidden-rust-fallback",
                    format!("{} boot PE imports: {detail}", expected_id.label()),
                )
            })?;
            verify_declared_runtime_imports(&receipt.compile_pe_bytes).map_err(|detail| {
                GateRefusal::new(
                    "cert.hidden-rust-fallback",
                    format!("{} compile PE imports: {detail}", expected_id.label()),
                )
            })?;
        }
        TargetFormat::ElfAarch64 => {
            verify_declared_elf_runtime(&receipt.boot_pe_bytes).map_err(|detail| {
                GateRefusal::new(
                    "cert.hidden-rust-fallback",
                    format!("{} boot ELF64 runtime audit: {detail}", expected_id.label()),
                )
            })?;
            let compile_audit = if expected_id == GenerationId::Gen1 {
                verify_declared_gen0_host_elf_runtime(&receipt.compile_pe_bytes)
            } else {
                verify_declared_elf_runtime(&receipt.compile_pe_bytes)
            };
            compile_audit.map_err(|detail| {
                GateRefusal::new(
                    "cert.hidden-rust-fallback",
                    format!(
                        "{} compile ELF64 runtime audit: {detail}",
                        expected_id.label()
                    ),
                )
            })?;
        }
    }
    let compile_manifest = receipt.compile_manifest_blake3.as_str();
    verify_corpus_receipt(
        expected_id,
        "CL",
        &receipt.cl_receipt,
        receipt.compile_exe_digest,
        Some(compile_manifest),
        required,
        Some(required),
    )?;
    verify_corpus_receipt(
        expected_id,
        "CS",
        &receipt.cs_receipt,
        receipt.compile_exe_digest,
        Some(compile_manifest),
        required,
        required_cs,
    )?;
    Ok(())
}

fn check_shared_env(g1: &GenerationReceipt, other: &GenerationReceipt) -> Result<(), GateRefusal> {
    if g1.stdlib_digest != other.stdlib_digest
        || g1.grammar_digest != other.grammar_digest
        || g1.bridge_digest != other.bridge_digest
        || g1.runtime_digest != other.runtime_digest
        || g1.target_spec != other.target_spec
    {
        return Err(GateRefusal::new(
            "cert.identity-drift",
            format!(
                "{} toolchain/stdlib/grammar/bridge/runtime/target differs from Gen1 (T-09)",
                other.generation.label()
            ),
        ));
    }
    Ok(())
}

fn compare_bounded_image(
    target: TargetFormat,
    label: &str,
    gen2_bytes: &[u8],
    gen3_bytes: &[u8],
) -> Result<blake3::Hash, GateRefusal> {
    match target {
        TargetFormat::PeX64 => compare_bounded_pe(label, gen2_bytes, gen3_bytes),
        TargetFormat::ElfAarch64 => compare_bounded_elf(label, gen2_bytes, gen3_bytes),
    }
}

fn compare_bounded_elf(
    label: &str,
    gen2_bytes: &[u8],
    gen3_bytes: &[u8],
) -> Result<blake3::Hash, GateRefusal> {
    let n2 = normalize_elf_for_determinism(gen2_bytes).map_err(|e| {
        GateRefusal::new(
            "cert.determinism-code-diff",
            format!("Gen2 {label} ELF64: {e}"),
        )
    })?;
    let n3 = normalize_elf_for_determinism(gen3_bytes).map_err(|e| {
        GateRefusal::new(
            "cert.determinism-code-diff",
            format!("Gen3 {label} ELF64: {e}"),
        )
    })?;
    if n2.normalized_blake3 != n3.normalized_blake3 {
        let diff_at = elf_first_diff_offset(&n2.normalized_bytes, &n3.normalized_bytes)
            .map_or_else(
                || "length mismatch".into(),
                |off| format!("offset {off:#x}"),
            );
        return Err(GateRefusal::new(
            "cert.determinism-code-diff",
            format!(
                "Gen2 vs Gen3 {label} ELF64 differs outside named .note.gnu.build-id metadata ({diff_at}: {} != {})",
                n2.normalized_blake3, n3.normalized_blake3
            ),
        ));
    }
    Ok(n2.normalized_blake3)
}

fn compare_bounded_pe(
    label: &str,
    gen2_bytes: &[u8],
    gen3_bytes: &[u8],
) -> Result<blake3::Hash, GateRefusal> {
    let n2 = normalize_pe_for_determinism(gen2_bytes).map_err(|e| {
        GateRefusal::new(
            "cert.determinism-code-diff",
            format!("Gen2 {label} PE: {e}"),
        )
    })?;
    let n3 = normalize_pe_for_determinism(gen3_bytes).map_err(|e| {
        GateRefusal::new(
            "cert.determinism-code-diff",
            format!("Gen3 {label} PE: {e}"),
        )
    })?;
    if n2.normalized_blake3 != n3.normalized_blake3 {
        let diff_at = first_diff_offset(&n2.normalized_bytes, &n3.normalized_bytes).map_or_else(
            || "length mismatch".into(),
            |off| format!("offset {off:#x}"),
        );
        return Err(GateRefusal::new(
            "cert.determinism-code-diff",
            format!(
                "Gen2 vs Gen3 {label} PE differs outside named COFF/Debug/RSDS metadata ({diff_at}: {} != {})",
                n2.normalized_blake3, n3.normalized_blake3
            ),
        ));
    }
    Ok(n2.normalized_blake3)
}

/// Evaluate a complete generational certification bundle.
pub fn evaluate_bundle(bundle: &CertificationBundle) -> Result<CertificationOutcome, GateRefusal> {
    let Some(target) = TargetFormat::from_bundle_platform(&bundle.target_platform) else {
        return Err(GateRefusal::new(
            "cert.target-unsupported",
            format!(
                "target {:?} is outside this baseline ({SUPPORTED_TARGET}, {SPARK_LINUX_ARM64_TARGET}); pending future platform plans",
                bundle.target_platform
            ),
        ));
    };
    let gen1 = bundle.gen1.as_ref().ok_or_else(|| {
        GateRefusal::new("cert.missing-generation", "Gen1 generation receipt missing")
    })?;
    let gen2 = bundle.gen2.as_ref().ok_or_else(|| {
        GateRefusal::new("cert.missing-generation", "Gen2 generation receipt missing")
    })?;
    let gen3 = bundle.gen3.as_ref().ok_or_else(|| {
        GateRefusal::new("cert.missing-generation", "Gen3 generation receipt missing")
    })?;

    if bundle.required_corpus.denominator() == 0 {
        return Err(GateRefusal::new(
            "cert.corpus-mismatch",
            "the bundle freezes no required CL rows",
        ));
    }
    verify_generation(
        target,
        gen1,
        GenerationId::Gen1,
        bundle.gen0_compiler_digest,
        bundle.expected_subject_digest,
        bundle.expected_boot_exit,
        &bundle.required_corpus,
        bundle.required_cs_corpus.as_ref(),
    )?;
    verify_generation(
        target,
        gen2,
        GenerationId::Gen2,
        gen1.compile_exe_digest,
        bundle.expected_subject_digest,
        bundle.expected_boot_exit,
        &bundle.required_corpus,
        bundle.required_cs_corpus.as_ref(),
    )?;
    verify_generation(
        target,
        gen3,
        GenerationId::Gen3,
        gen2.compile_exe_digest,
        bundle.expected_subject_digest,
        bundle.expected_boot_exit,
        &bundle.required_corpus,
        bundle.required_cs_corpus.as_ref(),
    )?;

    check_shared_env(gen1, gen2)?;
    check_shared_env(gen1, gen3)?;

    let boot_normalized_blake3 =
        compare_bounded_image(target, "boot", &gen2.boot_pe_bytes, &gen3.boot_pe_bytes)?;
    let compile_normalized_blake3 = compare_bounded_image(
        target,
        "compile",
        &gen2.compile_pe_bytes,
        &gen3.compile_pe_bytes,
    )?;

    let frontend_gen_binding = if let Some(frontend_receipt) = bundle.frontend_gen_receipt.as_ref()
    {
        let sha256_bytes = |bytes: &[u8]| {
            let mut h = Sha256::new();
            h.update(bytes);
            format!("{:x}", h.finalize())
        };
        let c1 = sha256_bytes(&gen1.compile_pe_bytes);
        let c2 = sha256_bytes(&gen2.compile_pe_bytes);
        let c3 = sha256_bytes(&gen3.compile_pe_bytes);
        Some(verify_three_gen_frontend_receipts(
            frontend_receipt,
            Some([c1.as_str(), c2.as_str(), c3.as_str()]),
            None,
            None,
        )?)
    } else {
        None
    };

    let mut hasher = blake3::Hasher::new_derive_key("aac1054-certification-candidate/1");
    hasher.update(bundle.target_platform.as_bytes());
    hasher.update(bundle.expected_subject_digest.as_bytes());
    // PLAN-1143: the candidate is bound to the frozen corpus and to each
    // generation's ledger, so a different required list or a re-judged row
    // is a different candidate.
    hasher.update(bundle.required_corpus.suite_sha256.as_bytes());
    for row in &bundle.required_corpus.rows {
        for part in [
            row.case.as_str(),
            row.check.as_str(),
            row.source_sha256.as_str(),
            row.oracle_sha256.as_str(),
            if row.required { "1" } else { "0" },
        ] {
            hasher.update(&(part.len() as u64).to_le_bytes());
            hasher.update(part.as_bytes());
        }
    }
    for ledger in [&bundle.gen1, &bundle.gen2, &bundle.gen3]
        .into_iter()
        .filter_map(|receipt| receipt.as_ref()?.cl_receipt.ledger.as_ref())
        .chain(
            [&bundle.gen1, &bundle.gen2, &bundle.gen3]
                .into_iter()
                .filter_map(|receipt| receipt.as_ref()?.cs_receipt.ledger.as_ref()),
        )
    {
        for row in &ledger.rows {
            for part in [
                row.case.as_str(),
                row.check.as_str(),
                row.status.as_str(),
                row.phase.as_str(),
                row.source_sha256.as_str(),
                row.oracle_sha256.as_str(),
                row.compiler_blake3.as_str(),
                row.executable_blake3.as_str(),
            ] {
                hasher.update(&(part.len() as u64).to_le_bytes());
                hasher.update(part.as_bytes());
            }
        }
    }
    hasher.update(bundle.target_platform.as_bytes());
    hasher.update(bundle.expected_subject_digest.as_bytes());
    hasher.update(gen1.compile_exe_digest.as_bytes());
    hasher.update(gen2.compile_exe_digest.as_bytes());
    hasher.update(gen3.compile_exe_digest.as_bytes());
    hasher.update(boot_normalized_blake3.as_bytes());
    hasher.update(compile_normalized_blake3.as_bytes());
    if let Some(binding) = frontend_gen_binding {
        hasher.update(binding.as_bytes());
    }
    let candidate_digest = hasher.finalize();

    let determinism = DeterminismCheck {
        boot_normalized_blake3,
        compile_normalized_blake3,
    };

    if let Some(signoff) = &bundle.review_signoff {
        if signoff.candidate_digest != candidate_digest {
            return Err(GateRefusal::new(
                "cert.identity-drift",
                "review signoff candidate_digest differs from evaluated candidate",
            ));
        }
        Ok(CertificationOutcome::ReviewedCandidate {
            target_platform: bundle.target_platform.clone(),
            subject_source_digest: bundle.expected_subject_digest,
            candidate_digest,
            determinism,
            review_signoff: signoff.clone(),
        })
    } else {
        Ok(CertificationOutcome::UnsignedCandidate {
            target_platform: bundle.target_platform.clone(),
            subject_source_digest: bundle.expected_subject_digest,
            candidate_digest,
            determinism,
        })
    }
}

/// Probe an on-disk preparation root against the parent gate's generational
/// chain requirements, returning the exact missing prerequisites without
/// fabricating Gen2/Gen3 passes.
pub fn probe_live_preparation(prep_dir: Option<&Path>) -> GateRefusal {
    let Some(dir) = prep_dir else {
        return GateRefusal::new(
            "cert.missing-generation",
            "no prepared Gen1 directory supplied (AAC1053_GEN1_DIR unset); Gen1/Gen2/Gen3 chain absent",
        );
    };
    let has_gen1_driver = dir.join(crate::DRIVER_MANIFEST).is_file();
    let has_gen1_compile = dir.join(crate::COMPILE_MANIFEST).is_file();
    let has_gen2 = dir.join("gen2.manifest").is_file();
    let has_gen3 = dir.join("gen3.manifest").is_file();
    if !has_gen1_driver || !has_gen1_compile {
        return GateRefusal::new(
            "cert.missing-generation",
            format!(
                "preparation dir {} lacks complete Gen1 manifests (driver={}, compile={})",
                dir.display(),
                has_gen1_driver,
                has_gen1_compile
            ),
        );
    }
    if !has_gen2 || !has_gen3 {
        return GateRefusal::new(
            "cert.missing-generation",
            format!(
                "Gen1 present at {}, but Gen2={} and Gen3={} compiler generations are absent (blocked by G2 VerifyMemory 16MiB + 1051 bridge.capability host_imports + incomplete 1068 CL)",
                dir.display(),
                has_gen2,
                has_gen3
            ),
        );
    }
    GateRefusal::new(
        "cert.cl-incomplete",
        "Gen1/Gen2/Gen3 manifests exist on disk, but full CL/CS/determinism verification bundle is not assembled",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elf::test_support::{build_synthetic_elf64, SyntheticElfSpec};
    use crate::elf::{DECLARED_LINUX_OS_INTERP, ET_DYN};

    fn hex64(seed: u8) -> String {
        format!("{seed:02x}").repeat(32)
    }

    fn frozen_corpus() -> RequiredCorpus {
        RequiredCorpus {
            suite_sha256: hex64(0xc1),
            rows: [
                ("case_a", "av", true, 0xa0),
                ("case_b", "av", true, 0xa1),
                ("case_c", "av", true, 0xa2),
                ("case_skip", "av", false, 0xa3),
            ]
            .into_iter()
            .map(|(case, check, required, seed)| ManifestRow {
                case: case.into(),
                check: check.into(),
                required,
                source_sha256: hex64(seed),
                oracle_sha256: hex64(seed + 0x10),
            })
            .collect(),
        }
    }

    fn make_row(case: &str, seed: u8, status: &str, compiler: &str) -> LedgerRow {
        let pass = status == "PASS";
        LedgerRow {
            case: case.into(),
            check: "av".into(),
            status: status.into(),
            phase: if pass || status == "FAIL" {
                "run"
            } else {
                "resolve"
            }
            .into(),
            channel: if pass { "value".into() } else { String::new() },
            source_sha256: hex64(seed),
            oracle_sha256: hex64(seed + 0x10),
            compiler_blake3: if pass { compiler.into() } else { String::new() },
            executable_blake3: if pass { hex64(0xe1) } else { String::new() },
            scalar_trap_native_reason: String::new(),
        }
    }

    fn green_ledger(generation: &str, compiler: &str, compile_manifest: &str) -> CorpusLedger {
        let rows = vec![
            make_row("case_a", 0xa0, "PASS", compiler),
            make_row("case_b", 0xa1, "PASS", compiler),
            make_row("case_c", 0xa2, "PASS", compiler),
            make_row("case_skip", 0xa3, "declared_skip", ""),
        ];
        CorpusLedger {
            generation: generation.into(),
            suite_sha256: hex64(0xc1),
            compile_manifest_blake3: compile_manifest.into(),
            rows_total: rows.len(),
            rows,
        }
    }

    fn valid_elf_bundle() -> CertificationBundle {
        let subject = blake3::hash(b"spark-subject-S-v1");
        let stdlib = blake3::hash(b"spark-stdlib-v1");
        let grammar = blake3::hash(b"spark-grammar-v1");
        let bridge = blake3::hash(b"spark-bridge-v1");
        let runtime = blake3::hash(b"spark-runtime-v1");
        let gen0 = blake3::hash(b"spark-gen0-toolchain");
        let corpus = frozen_corpus();
        let compile_manifest = hex64(0x7b);

        // Gen1 boot is static ELF64 AArch64; Gen1 compile may be host glibc ELF64 (prepare-gen1 --mode release).
        let g1_boot = build_synthetic_elf64(&SyntheticElfSpec::default());
        let g1_comp = build_synthetic_elf64(&SyntheticElfSpec {
            e_type: ET_DYN,
            interp: Some(DECLARED_LINUX_OS_INTERP),
            needed_libs: &["libc.so.6", "libgcc_s.so.1"],
            ..Default::default()
        });
        // Gen2 and Gen3 are strict static ELF64 AArch64; differ ONLY in .note.gnu.build-id.
        let id2 = [0x22u8; 20];
        let id3 = [0x33u8; 20];
        let g2_boot = build_synthetic_elf64(&SyntheticElfSpec {
            build_id: Some(&id2),
            ..Default::default()
        });
        let g3_boot = build_synthetic_elf64(&SyntheticElfSpec {
            build_id: Some(&id3),
            ..Default::default()
        });
        let g2_comp = build_synthetic_elf64(&SyntheticElfSpec {
            text_bytes: &[0x1f, 0x20, 0x03, 0xd5, 0xc0, 0x03, 0x5f, 0xd6],
            rodata_bytes: &[0xaa, 0xbb, 0xcc, 0xdd],
            build_id: Some(&id2),
            ..Default::default()
        });
        let g3_comp = build_synthetic_elf64(&SyntheticElfSpec {
            text_bytes: &[0x1f, 0x20, 0x03, 0xd5, 0xc0, 0x03, 0x5f, 0xd6],
            rodata_bytes: &[0xaa, 0xbb, 0xcc, 0xdd],
            build_id: Some(&id3),
            ..Default::default()
        });

        let make_gen =
            |generation: GenerationId, parent: blake3::Hash, boot: Vec<u8>, comp: Vec<u8>| {
                let comp_hash = blake3::hash(&comp);
                let comp_hex = comp_hash.to_hex().to_string();
                let ledger = green_ledger(
                    &generation.label().to_lowercase(),
                    &comp_hex,
                    &compile_manifest,
                );
                let mut cl_receipt = evaluate_corpus_ledger(
                    generation,
                    "CL",
                    &ledger,
                    comp_hash,
                    Some(&compile_manifest),
                    &corpus,
                )
                .expect("green ledger valid");
                cl_receipt.ledger = Some(ledger);
                GenerationReceipt {
                    generation,
                    parent_compiler_digest: parent,
                    subject_source_digest: subject,
                    stdlib_digest: stdlib,
                    grammar_digest: grammar,
                    bridge_digest: bridge,
                    runtime_digest: runtime,
                    target_spec: SPARK_LINUX_ARM64_TARGET.to_string(),
                    boot_exe_digest: blake3::hash(&boot),
                    boot_pe_bytes: boot,
                    boot_exit: 177196742,
                    compile_exe_digest: comp_hash,
                    compile_pe_bytes: comp,
                    compile_manifest_blake3: compile_manifest.clone(),
                    cl_receipt,
                    cs_receipt: CorpusReceipt {
                        compiler_digest: comp_hash,
                        corpus_digest: subject,
                        ledger: None,
                        required_rows: 138,
                        passed_rows: 138,
                        failed_rows: 0,
                        pending_rows: 0,
                        ignored_rows: 0,
                        error_rows: 0,
                        legacy_aavm_claimed: false,
                        preview_only: false,
                    },
                    host_verified: true,
                    rust_semantics_fallback: false,
                    fake_checked: false,
                }
            };

        let gen1 = make_gen(GenerationId::Gen1, gen0, g1_boot, g1_comp);
        let gen2 = make_gen(
            GenerationId::Gen2,
            gen1.compile_exe_digest,
            g2_boot,
            g2_comp,
        );
        let gen3 = make_gen(
            GenerationId::Gen3,
            gen2.compile_exe_digest,
            g3_boot,
            g3_comp,
        );
        CertificationBundle {
            target_platform: SPARK_LINUX_ARM64_TARGET.to_string(),
            expected_subject_digest: subject,
            expected_boot_exit: 177196742,
            gen0_compiler_digest: gen0,
            required_corpus: corpus,
            required_cs_corpus: None,
            gen1: Some(gen1),
            gen2: Some(gen2),
            gen3: Some(gen3),
            frontend_gen_receipt: None,
            review_signoff: None,
        }
    }

    fn rebind_gen(receipt: &mut GenerationReceipt, new_comp: Vec<u8>) {
        let hash = blake3::hash(&new_comp);
        let hex = hash.to_hex().to_string();
        receipt.compile_pe_bytes = new_comp;
        receipt.compile_exe_digest = hash;
        receipt.cl_receipt.compiler_digest = hash;
        receipt.cs_receipt.compiler_digest = hash;
        if let Some(ledger) = receipt.cl_receipt.ledger.as_mut() {
            for row in &mut ledger.rows {
                if row.status == "PASS" {
                    row.compiler_blake3 = hex.clone();
                }
            }
        }
    }

    #[test]
    fn elf_aarch64_valid_three_gen_chain_produces_unsigned_candidate() {
        let bundle = valid_elf_bundle();
        let outcome = evaluate_bundle(&bundle).expect("valid Spark ELF64 chain must pass");
        match outcome {
            CertificationOutcome::UnsignedCandidate {
                target_platform, ..
            } => assert_eq!(target_platform, SPARK_LINUX_ARM64_TARGET),
            other => panic!("expected UnsignedCandidate, got {other:?}"),
        }
    }

    #[test]
    fn elf_aarch64_one_byte_text_tamper_rejected_as_determinism_code_diff() {
        let mut bundle = valid_elf_bundle();
        let mut tampered = bundle.gen3.as_ref().unwrap().compile_pe_bytes.clone();
        // .text starts at offset 0x200; flip 1 byte in .text.
        tampered[0x201] ^= 0x01;
        rebind_gen(bundle.gen3.as_mut().unwrap(), tampered);
        let err = evaluate_bundle(&bundle).expect_err("1-byte .text tamper must reject");
        assert_eq!(err.code, "cert.determinism-code-diff");
        assert!(err.detail.contains("offset 0x201"), "{err:?}");
    }

    #[test]
    fn elf_aarch64_pt_interp_and_pt_dynamic_rejected_as_hidden_rust_fallback() {
        // Inject PT_INTERP into Gen2 compiler.
        let mut with_interp = valid_elf_bundle();
        let bad_interp = build_synthetic_elf64(&SyntheticElfSpec {
            interp: Some(DECLARED_LINUX_OS_INTERP),
            ..Default::default()
        });
        let bad_hash = blake3::hash(&bad_interp);
        rebind_gen(with_interp.gen2.as_mut().unwrap(), bad_interp);
        with_interp.gen3.as_mut().unwrap().parent_compiler_digest = bad_hash;
        let err = evaluate_bundle(&with_interp).expect_err("PT_INTERP in Gen2 must reject");
        assert_eq!(err.code, "cert.hidden-rust-fallback");
        assert!(err.detail.contains("PT_INTERP"), "{err:?}");

        // Inject PT_DYNAMIC into Gen3 boot.
        let mut with_dyn = valid_elf_bundle();
        let bad_dyn = build_synthetic_elf64(&SyntheticElfSpec {
            needed_libs: &["libc.so.6"],
            ..Default::default()
        });
        let dyn_hash = blake3::hash(&bad_dyn);
        with_dyn.gen3.as_mut().unwrap().boot_pe_bytes = bad_dyn;
        with_dyn.gen3.as_mut().unwrap().boot_exe_digest = dyn_hash;
        let err = evaluate_bundle(&with_dyn).expect_err("PT_DYNAMIC in Gen3 boot must reject");
        assert_eq!(err.code, "cert.hidden-rust-fallback");
        assert!(err.detail.contains("PT_DYNAMIC"), "{err:?}");
    }

    #[test]
    fn elf_aarch64_four_tamper_negative_controls_rejected() {
        // 1. Forged all-green by deleting a required row.
        let mut forged = valid_elf_bundle();
        let g2 = forged.gen2.as_mut().unwrap();
        let ledger = g2.cl_receipt.ledger.as_mut().unwrap();
        ledger.rows.remove(2);
        ledger.rows_total = ledger.rows.len();
        g2.cl_receipt.passed_rows = 2;
        assert_eq!(
            evaluate_bundle(&forged).unwrap_err().code,
            "cert.cl-incomplete"
        );

        // 2. Duplicate row.
        let mut dup = valid_elf_bundle();
        let g2 = dup.gen2.as_mut().unwrap();
        let ledger = g2.cl_receipt.ledger.as_mut().unwrap();
        let row0 = ledger.rows[0].clone();
        ledger.rows.push(row0);
        ledger.rows_total = ledger.rows.len();
        assert_eq!(
            evaluate_bundle(&dup).unwrap_err().code,
            "cert.duplicate-row"
        );

        // 3. Tampered oracle_sha256.
        let mut oracle = valid_elf_bundle();
        oracle
            .gen2
            .as_mut()
            .unwrap()
            .cl_receipt
            .ledger
            .as_mut()
            .unwrap()
            .rows[0]
            .oracle_sha256 = hex64(0xee);
        assert_eq!(
            evaluate_bundle(&oracle).unwrap_err().code,
            "cert.oracle-mismatch"
        );

        // 4. Stale cross-gen report (Gen2 ledger presented as Gen3).
        let mut stale = valid_elf_bundle();
        let g2_cl = stale.gen2.as_ref().unwrap().cl_receipt.clone();
        stale.gen3.as_mut().unwrap().cl_receipt = g2_cl;
        assert_eq!(
            evaluate_bundle(&stale).unwrap_err().code,
            "cert.stale-generation-report"
        );
    }

    #[test]
    fn elf_aarch64_incomplete_cl_honestly_refuses_fail_closed() {
        let mut incomplete = valid_elf_bundle();
        let g2 = incomplete.gen2.as_mut().unwrap();
        let ledger = g2.cl_receipt.ledger.as_mut().unwrap();
        ledger.rows[1].status = "named_gap".into();
        ledger.rows[1].phase = "resolve".into();
        g2.cl_receipt.passed_rows = 2;
        g2.cl_receipt.pending_rows = 1;
        let err = evaluate_bundle(&incomplete).expect_err("incomplete CL must refuse fail-closed");
        assert_eq!(err.code, "cert.cl-incomplete");
        assert!(err.detail.contains("passed=2/3"), "{err:?}");
    }

    fn valid_frontend_gen_receipt(bundle: &CertificationBundle) -> FrontendGenReceipt {
        let sha256_bytes = |bytes: &[u8]| {
            let mut h = Sha256::new();
            h.update(bytes);
            format!("{:x}", h.finalize())
        };
        let mut gen_src = BTreeMap::new();
        for (i, file) in PURE_AUTO_GENERATOR_FILES.iter().enumerate() {
            gen_src.insert((*file).to_owned(), hex64(0x10 + i as u8));
        }
        let generator_source_sha256 = canonical_map_sha256(&gen_src);
        let mut emitted = BTreeMap::new();
        for (i, file) in FRONTEND_FIVE_MODULES.iter().enumerate() {
            emitted.insert((*file).to_owned(), hex64(0x40 + i as u8));
        }
        let combined = canonical_map_sha256(&emitted);
        let grammar_sha = hex64(0x88);
        let make_entry = |gen: &str, comp: &[u8], exe_seed: u8| FrontendGenEntry {
            generation: gen.to_owned(),
            compiler_exe_sha256: sha256_bytes(comp),
            generator_exe_sha256: hex64(exe_seed),
            generator_build_path: DIRECT_AAC_GENERATOR_BUILD_PATH.to_owned(),
            profile: "aac".to_owned(),
            emitted_modules: emitted.clone(),
            combined_emitted_sha256: combined.clone(),
            locked_match: true,
        };
        FrontendGenReceipt {
            schema: FrontendGenReceipt::SCHEMA.to_owned(),
            auto_parser_commit: "ff72b3c7535c8af1a329e06fcd7d10a488792e84".to_owned(),
            generator_source_files: gen_src,
            generator_source_sha256,
            grammar_source_sha256: grammar_sha.clone(),
            locked_modules_sha256: emitted.clone(),
            locked_combined_sha256: combined.clone(),
            gen1: make_entry(
                "gen1",
                &bundle.gen1.as_ref().unwrap().compile_pe_bytes,
                0x91,
            ),
            gen2: make_entry(
                "gen2",
                &bundle.gen2.as_ref().unwrap().compile_pe_bytes,
                0x92,
            ),
            gen3: make_entry(
                "gen3",
                &bundle.gen3.as_ref().unwrap().compile_pe_bytes,
                0x92,
            ),
            multi_profile_summary: BTreeMap::from([("aac".to_owned(), combined.clone())]),
            tamper_control: GrammarTamperControl {
                mutated_offset: 64,
                clean_grammar_sha256: grammar_sha,
                tampered_grammar_sha256: hex64(0x89),
                clean_digest: combined,
                tamper_digest: hex64(0xfe),
                tamper_detected: true,
            },
        }
    }

    #[test]
    fn elf_aarch64_valid_three_gen_frontend_receipt_passes_and_binds_candidate() {
        let base_bundle = valid_elf_bundle();
        let base_digest = match evaluate_bundle(&base_bundle).unwrap() {
            CertificationOutcome::UnsignedCandidate {
                candidate_digest, ..
            } => candidate_digest,
            other => panic!("unexpected outcome: {other:?}"),
        };
        let mut with_fe = valid_elf_bundle();
        with_fe.frontend_gen_receipt = Some(valid_frontend_gen_receipt(&with_fe));
        let bound_digest = match evaluate_bundle(&with_fe).expect("valid frontend receipt passes") {
            CertificationOutcome::UnsignedCandidate {
                candidate_digest, ..
            } => candidate_digest,
            other => panic!("unexpected outcome: {other:?}"),
        };
        assert_ne!(
            base_digest, bound_digest,
            "frontend-gen receipt must bind into candidate_digest"
        );
    }

    #[test]
    fn elf_aarch64_frontend_gen_mismatch_refused_fail_closed() {
        // 1. Cross-gen 5-module mismatch (Gen3 parser hash altered).
        let mut cross = valid_elf_bundle();
        let mut receipt = valid_frontend_gen_receipt(&cross);
        receipt
            .gen3
            .emitted_modules
            .insert("aace_gen_parser.at".to_owned(), hex64(0xdd));
        receipt.gen3.combined_emitted_sha256 = canonical_map_sha256(&receipt.gen3.emitted_modules);
        cross.frontend_gen_receipt = Some(receipt);
        let err = evaluate_bundle(&cross).expect_err("cross-gen mismatch must refuse");
        assert_eq!(err.code, "cert.frontend-gen-mismatch");

        // 2. Locked fixture parity false.
        let mut unlocked = valid_elf_bundle();
        let mut receipt2 = valid_frontend_gen_receipt(&unlocked);
        receipt2.gen2.locked_match = false;
        unlocked.frontend_gen_receipt = Some(receipt2);
        let err2 = evaluate_bundle(&unlocked).expect_err("locked_match=false must refuse");
        assert_eq!(err2.code, "cert.frontend-gen-mismatch");
    }

    #[test]
    fn elf_aarch64_generator_tamper_controls_refused_fail_closed() {
        // 1. Tamper control did not detect mutation (tamper_detected=false).
        let mut no_detect = valid_elf_bundle();
        let mut r1 = valid_frontend_gen_receipt(&no_detect);
        r1.tamper_control.tamper_detected = false;
        no_detect.frontend_gen_receipt = Some(r1);
        assert_eq!(
            evaluate_bundle(&no_detect).unwrap_err().code,
            "cert.generator-tamper"
        );

        // 2. Tamper digest equals clean digest.
        let mut same_digest = valid_elf_bundle();
        let mut r2 = valid_frontend_gen_receipt(&same_digest);
        r2.tamper_control.tamper_digest = r2.tamper_control.clean_digest.clone();
        same_digest.frontend_gen_receipt = Some(r2);
        assert_eq!(
            evaluate_bundle(&same_digest).unwrap_err().code,
            "cert.generator-tamper"
        );

        // 3. Generator source SHA-256 mismatch.
        let mut bad_src = valid_elf_bundle();
        let mut r3 = valid_frontend_gen_receipt(&bad_src);
        r3.generator_source_sha256 = hex64(0x00);
        bad_src.frontend_gen_receipt = Some(r3);
        assert_eq!(
            evaluate_bundle(&bad_src).unwrap_err().code,
            "cert.generator-tamper"
        );

        // 4. Compiler binding mismatch (Gen2 compiler SHA-256 swapped).
        let mut bad_comp = valid_elf_bundle();
        let mut r4 = valid_frontend_gen_receipt(&bad_comp);
        r4.gen2.compiler_exe_sha256 = hex64(0xab);
        bad_comp.frontend_gen_receipt = Some(r4);
        assert_eq!(
            evaluate_bundle(&bad_comp).unwrap_err().code,
            "cert.generator-tamper"
        );

        // 5. PLAN-1508 negative control: non-direct-AAC generator impersonation (ace-core+a2x-rust+rustc).
        let mut fake_path = valid_elf_bundle();
        let mut r5 = valid_frontend_gen_receipt(&fake_path);
        r5.gen2.generator_build_path = "ace-core+a2x-rust+rustc-isolated-per-gen".to_owned();
        fake_path.frontend_gen_receipt = Some(r5);
        let err5 = evaluate_bundle(&fake_path)
            .expect_err("non-direct-AAC generator build_path must refuse");
        assert_eq!(err5.code, "cert.generator-tamper");
        assert!(err5.detail.contains("impersonation"), "{err5:?}");

        // 6. PLAN-1508 negative control: smuggled handwritten syntax file in closure & CS ledger.
        let mut smuggled_closure = crate::gen1_compile_modules();
        smuggled_closure.push((
            "syntax_parse.at".to_owned(),
            "pub fn dummy() int { return 0 }\n".to_owned(),
        ));
        let err6 = verify_closure_no_handwritten_syntax(&smuggled_closure)
            .expect_err("smuggled handwritten syntax file must refuse");
        assert_eq!(err6.code, "cert.handwritten-syntax-smuggled");

        let mut smuggled_cs_bundle = valid_elf_bundle();
        let g1_hex = smuggled_cs_bundle
            .gen1
            .as_ref()
            .unwrap()
            .compile_exe_digest
            .to_hex()
            .to_string();
        let cs_req = RequiredCorpus {
            suite_sha256: hex64(0xd1),
            rows: vec![ManifestRow {
                case: "compile/syntax_parse.at".to_owned(),
                check: "cs.module".to_owned(),
                required: true,
                source_sha256: hex64(0xd2),
                oracle_sha256: hex64(0xd2),
            }],
        };
        let g1_manifest_b3 = smuggled_cs_bundle
            .gen1
            .as_ref()
            .unwrap()
            .compile_manifest_blake3
            .clone();
        let cs_ledger = CorpusLedger {
            generation: "gen1".to_owned(),
            suite_sha256: hex64(0xd1),
            compile_manifest_blake3: g1_manifest_b3,
            rows_total: 1,
            rows: vec![LedgerRow {
                case: "compile/syntax_parse.at".to_owned(),
                check: "cs.module".to_owned(),
                status: "PASS".to_owned(),
                phase: "compile".to_owned(),
                channel: "cs-module".to_owned(),
                source_sha256: hex64(0xd2),
                oracle_sha256: hex64(0xd2),
                compiler_blake3: g1_hex,
                executable_blake3: hex64(0xd3),
                scalar_trap_native_reason: String::new(),
            }],
        };
        smuggled_cs_bundle.required_cs_corpus = Some(cs_req);
        smuggled_cs_bundle.gen1.as_mut().unwrap().cs_receipt.ledger = Some(cs_ledger);
        let err7 = evaluate_bundle(&smuggled_cs_bundle)
            .expect_err("smuggled handwritten syntax file in CS ledger must refuse");
        assert_eq!(err7.code, "cert.handwritten-syntax-smuggled");
    }
}
