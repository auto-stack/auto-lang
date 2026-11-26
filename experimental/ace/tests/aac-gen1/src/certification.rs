//! PLAN-1054 T-05 / T-09 Independent AAC Certification Parent Gate.
//!
//! Enforces V-01..V-05 without falling back to preview certificates,
//! legacy AAVM/AA2R evidence, stale prior-generation reports, missing
//! generations, or masked non-metadata machine code differences.
//! Work stage produces only an `UnsignedCandidate`; publication of a signed
//! certificate belongs to T-07 (review) + T-08 (merge).

use std::path::Path;

use crate::pe::{first_diff_offset, normalize_pe_for_determinism, verify_declared_runtime_imports};

pub const SUPPORTED_TARGET: &str = "windows-x64-msvc";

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CorpusReceipt {
    pub compiler_digest: blake3::Hash,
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

#[derive(Debug, Clone)]
pub struct CertificationBundle {
    pub target_platform: String,
    pub expected_subject_digest: blake3::Hash,
    pub expected_boot_exit: i32,
    pub gen0_compiler_digest: blake3::Hash,
    pub gen1: Option<GenerationReceipt>,
    pub gen2: Option<GenerationReceipt>,
    pub gen3: Option<GenerationReceipt>,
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

fn verify_corpus_receipt(
    generation: GenerationId,
    kind: &str,
    receipt: &CorpusReceipt,
    expected_compiler: blake3::Hash,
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
    let incomplete = receipt.required_rows == 0
        || receipt.passed_rows != receipt.required_rows
        || receipt.failed_rows > 0
        || receipt.pending_rows > 0
        || receipt.ignored_rows > 0
        || receipt.error_rows > 0;
    if incomplete {
        let code = if kind == "CL" {
            "cert.cl-incomplete"
        } else {
            "cert.cs-incomplete"
        };
        return Err(GateRefusal::new(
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
        ));
    }
    Ok(())
}

fn verify_generation(
    receipt: &GenerationReceipt,
    expected_id: GenerationId,
    expected_parent: blake3::Hash,
    expected_subject: blake3::Hash,
    expected_boot_exit: i32,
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
            format!("{} reports synthetic/fake Checked flag", expected_id.label()),
        ));
    }
    if !receipt.host_verified {
        return Err(GateRefusal::new(
            "cert.unverified-host",
            format!("{} real host execution was not verified", expected_id.label()),
        ));
    }
    if blake3::hash(&receipt.boot_pe_bytes) != receipt.boot_exe_digest {
        return Err(GateRefusal::new(
            "cert.identity-drift",
            format!("{} boot PE bytes do not match boot_exe_digest", expected_id.label()),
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
    verify_corpus_receipt(expected_id, "CL", &receipt.cl_receipt, receipt.compile_exe_digest)?;
    verify_corpus_receipt(expected_id, "CS", &receipt.cs_receipt, receipt.compile_exe_digest)?;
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

fn compare_bounded_pe(
    label: &str,
    gen2_bytes: &[u8],
    gen3_bytes: &[u8],
) -> Result<blake3::Hash, GateRefusal> {
    let n2 = normalize_pe_for_determinism(gen2_bytes).map_err(|e| {
        GateRefusal::new("cert.determinism-code-diff", format!("Gen2 {label} PE: {e}"))
    })?;
    let n3 = normalize_pe_for_determinism(gen3_bytes).map_err(|e| {
        GateRefusal::new("cert.determinism-code-diff", format!("Gen3 {label} PE: {e}"))
    })?;
    if n2.normalized_blake3 != n3.normalized_blake3 {
        let diff_at = first_diff_offset(&n2.normalized_bytes, &n3.normalized_bytes)
            .map_or_else(|| "length mismatch".into(), |off| format!("offset {off:#x}"));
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
    if bundle.target_platform != SUPPORTED_TARGET {
        return Err(GateRefusal::new(
            "cert.target-unsupported",
            format!(
                "target {:?} is outside this baseline ({SUPPORTED_TARGET}); pending future platform plans",
                bundle.target_platform
            ),
        ));
    }
    let gen1 = bundle.gen1.as_ref().ok_or_else(|| {
        GateRefusal::new("cert.missing-generation", "Gen1 generation receipt missing")
    })?;
    let gen2 = bundle.gen2.as_ref().ok_or_else(|| {
        GateRefusal::new("cert.missing-generation", "Gen2 generation receipt missing")
    })?;
    let gen3 = bundle.gen3.as_ref().ok_or_else(|| {
        GateRefusal::new("cert.missing-generation", "Gen3 generation receipt missing")
    })?;

    verify_generation(
        gen1,
        GenerationId::Gen1,
        bundle.gen0_compiler_digest,
        bundle.expected_subject_digest,
        bundle.expected_boot_exit,
    )?;
    verify_generation(
        gen2,
        GenerationId::Gen2,
        gen1.compile_exe_digest,
        bundle.expected_subject_digest,
        bundle.expected_boot_exit,
    )?;
    verify_generation(
        gen3,
        GenerationId::Gen3,
        gen2.compile_exe_digest,
        bundle.expected_subject_digest,
        bundle.expected_boot_exit,
    )?;

    check_shared_env(gen1, gen2)?;
    check_shared_env(gen1, gen3)?;

    let boot_normalized_blake3 =
        compare_bounded_pe("boot", &gen2.boot_pe_bytes, &gen3.boot_pe_bytes)?;
    let compile_normalized_blake3 =
        compare_bounded_pe("compile", &gen2.compile_pe_bytes, &gen3.compile_pe_bytes)?;

    let mut hasher = blake3::Hasher::new_derive_key("aac1054-certification-candidate/1");
    hasher.update(bundle.target_platform.as_bytes());
    hasher.update(bundle.expected_subject_digest.as_bytes());
    hasher.update(gen1.compile_exe_digest.as_bytes());
    hasher.update(gen2.compile_exe_digest.as_bytes());
    hasher.update(gen3.compile_exe_digest.as_bytes());
    hasher.update(boot_normalized_blake3.as_bytes());
    hasher.update(compile_normalized_blake3.as_bytes());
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
