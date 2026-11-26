//! PLAN-1054 T-05 / T-09 independent AAC parent certification gate tests
//! (V-02, V-04, V-05, T-04, T-09) + live readiness probe.

use std::time::Instant;

use ace_aac_gen1_conformance::certification::{
    evaluate_bundle, probe_live_preparation, CertificationBundle, CertificationOutcome,
    CorpusReceipt, GenerationId, GenerationReceipt, ReviewSignoff, SUPPORTED_TARGET,
};
use ace_aac_gen1_conformance::pe::{
    imported_dlls, normalize_pe_for_determinism, verify_declared_runtime_imports,
};

/// Build a valid minimal PE32+ (x64) image with:
/// - COFF TimeDateStamp (`0x80..0x84`)
/// - OptionalHeader CheckSum
/// - `.text` section (`RVA 0x1000`)
/// - `.rdata` section (`RVA 0x2000`) containing Import Directory (`KERNEL32.dll`),
///   Debug Directory (`IMAGE_DEBUG_TYPE_CODEVIEW`), and `RSDS` record (GUID + Age + `aac1054.pdb\0`).
fn build_minimal_pe32_plus(
    coff_timestamp: u32,
    checksum: u32,
    debug_timestamp: u32,
    rsds_guid: [u8; 16],
    rsds_age: u32,
    text_byte: u8,
    const_byte: u8,
    import_dll: &[u8],
    pdb_name: &[u8],
) -> Vec<u8> {
    let mut img = vec![0u8; 0x600];

    // DOS header + e_lfanew = 0x78 (so COFF TimeDateStamp is at 0x78 + 8 = 0x80).
    img[0..2].copy_from_slice(b"MZ");
    img[0x3C..0x40].copy_from_slice(&0x78u32.to_le_bytes());

    let pe_off = 0x78usize;
    img[pe_off..pe_off + 4].copy_from_slice(b"PE\0\0");
    // Machine = AMD64 (0x8664), NumberOfSections = 2, TimeDateStamp, SizeOfOptionalHeader = 240.
    img[pe_off + 4..pe_off + 6].copy_from_slice(&0x8664u16.to_le_bytes());
    img[pe_off + 6..pe_off + 8].copy_from_slice(&2u16.to_le_bytes());
    img[pe_off + 8..pe_off + 12].copy_from_slice(&coff_timestamp.to_le_bytes());
    img[pe_off + 20..pe_off + 22].copy_from_slice(&240u16.to_le_bytes());

    let opt_off = pe_off + 24;
    img[opt_off..opt_off + 2].copy_from_slice(&0x20Bu16.to_le_bytes()); // PE32+
    img[opt_off + 64..opt_off + 68].copy_from_slice(&checksum.to_le_bytes());
    img[opt_off + 108..opt_off + 112].copy_from_slice(&16u32.to_le_bytes()); // NumberOfRvaAndSizes

    // DataDirectory[1] = IMPORT (RVA 0x2000, size 40).
    let dd_off = opt_off + 112;
    img[dd_off + 8..dd_off + 12].copy_from_slice(&0x2000u32.to_le_bytes());
    img[dd_off + 12..dd_off + 16].copy_from_slice(&40u32.to_le_bytes());
    // DataDirectory[6] = DEBUG (RVA 0x2060, size 28).
    img[dd_off + 6 * 8..dd_off + 6 * 8 + 4].copy_from_slice(&0x2060u32.to_le_bytes());
    img[dd_off + 6 * 8 + 4..dd_off + 6 * 8 + 8].copy_from_slice(&28u32.to_le_bytes());

    // Section headers start at opt_off + 240 = 0x180.
    let sec_off = opt_off + 240;
    // Section 0: .text (RVA 0x1000, RawPtr 0x300, Size 0x100).
    img[sec_off..sec_off + 5].copy_from_slice(b".text");
    img[sec_off + 8..sec_off + 12].copy_from_slice(&0x100u32.to_le_bytes());
    img[sec_off + 12..sec_off + 16].copy_from_slice(&0x1000u32.to_le_bytes());
    img[sec_off + 16..sec_off + 20].copy_from_slice(&0x100u32.to_le_bytes());
    img[sec_off + 20..sec_off + 24].copy_from_slice(&0x300u32.to_le_bytes());

    // Section 1: .rdata (RVA 0x2000, RawPtr 0x400, Size 0x200).
    let s1 = sec_off + 40;
    img[s1..s1 + 6].copy_from_slice(b".rdata");
    img[s1 + 8..s1 + 12].copy_from_slice(&0x200u32.to_le_bytes());
    img[s1 + 12..s1 + 16].copy_from_slice(&0x2000u32.to_le_bytes());
    img[s1 + 16..s1 + 20].copy_from_slice(&0x200u32.to_le_bytes());
    img[s1 + 20..s1 + 24].copy_from_slice(&0x400u32.to_le_bytes());

    // .text payload at 0x300.
    img[0x300] = text_byte;
    img[0x301] = 0xC3; // ret

    // .rdata payload at 0x400:
    // +0x00 (RVA 0x2000): Import descriptor 0 -> Name RVA 0x2030; descriptor 1 = zeros.
    img[0x400 + 12..0x400 + 16].copy_from_slice(&0x2030u32.to_le_bytes());
    // +0x30 (RVA 0x2030): NUL-terminated DLL name.
    let dll_len = import_dll.len().min(31);
    img[0x430..0x430 + dll_len].copy_from_slice(&import_dll[..dll_len]);
    img[0x430 + dll_len] = 0;
    // +0x50 (RVA 0x2050): read-only constant byte.
    img[0x450] = const_byte;

    // +0x60 (RVA 0x2060): IMAGE_DEBUG_DIRECTORY (28 bytes):
    // TimeDateStamp at +4, Type=2 at +12, SizeOfData at +16, AddressOfRawData at +20, PointerToRawData=0x4A0 at +24.
    let rsds_raw = 0x4A0usize;
    let rsds_len = 24 + pdb_name.len() + 1;
    img[0x460 + 4..0x460 + 8].copy_from_slice(&debug_timestamp.to_le_bytes());
    img[0x460 + 12..0x460 + 16].copy_from_slice(&2u32.to_le_bytes());
    img[0x460 + 16..0x460 + 20].copy_from_slice(&(rsds_len as u32).to_le_bytes());
    img[0x460 + 20..0x460 + 24].copy_from_slice(&(0x2000u32 + (rsds_raw - 0x400) as u32).to_le_bytes());
    img[0x460 + 24..0x460 + 28].copy_from_slice(&(rsds_raw as u32).to_le_bytes());

    // RSDS CodeView record at 0x4A0.
    img[rsds_raw..rsds_raw + 4].copy_from_slice(b"RSDS");
    img[rsds_raw + 4..rsds_raw + 20].copy_from_slice(&rsds_guid);
    img[rsds_raw + 20..rsds_raw + 24].copy_from_slice(&rsds_age.to_le_bytes());
    let pdb_len = pdb_name.len().min(63);
    img[rsds_raw + 24..rsds_raw + 24 + pdb_len].copy_from_slice(&pdb_name[..pdb_len]);
    img[rsds_raw + 24 + pdb_len] = 0;

    img
}

fn h(label: &[u8]) -> blake3::Hash {
    blake3::hash(label)
}

fn valid_bundle() -> CertificationBundle {
    let subject = h(b"frozen-subject-S-v1");
    let stdlib = h(b"frozen-stdlib-v1");
    let grammar = h(b"frozen-grammar-v1");
    let bridge = h(b"frozen-bridge-v1");
    let runtime = h(b"frozen-runtime-v1");
    let corpus = h(b"canonical-cl-corpus-v1");
    let gen0 = h(b"gen0-compiler");

    let g1_boot = build_minimal_pe32_plus(100, 1, 100, [1; 16], 1, 0x48, 0x2A, b"KERNEL32.dll", b"aac1053-gen1.pdb");
    let g1_comp = build_minimal_pe32_plus(101, 2, 101, [2; 16], 1, 0x55, 0x2A, b"KERNEL32.dll", b"aac1053-compile.pdb");

    // Gen2 and Gen3 differ ONLY in COFF TimeDateStamp, Optional CheckSum, Debug TimeDateStamp, and RSDS GUID/Age.
    let g2_boot = build_minimal_pe32_plus(200, 10, 200, [3; 16], 1, 0x48, 0x2A, b"KERNEL32.dll", b"aac1054-gen2.pdb");
    let g3_boot = build_minimal_pe32_plus(300, 20, 300, [4; 16], 7, 0x48, 0x2A, b"KERNEL32.dll", b"aac1054-gen2.pdb");

    let g2_comp = build_minimal_pe32_plus(201, 11, 201, [5; 16], 1, 0x90, 0x42, b"KERNEL32.dll", b"aac1053-compile.pdb");
    let g3_comp = build_minimal_pe32_plus(301, 21, 301, [6; 16], 9, 0x90, 0x42, b"KERNEL32.dll", b"aac1053-compile.pdb");

    let make_gen = |generation: GenerationId,
                    parent: blake3::Hash,
                    boot: Vec<u8>,
                    comp: Vec<u8>| {
        let comp_hash = blake3::hash(&comp);
        GenerationReceipt {
            generation,
            parent_compiler_digest: parent,
            subject_source_digest: subject,
            stdlib_digest: stdlib,
            grammar_digest: grammar,
            bridge_digest: bridge,
            runtime_digest: runtime,
            target_spec: SUPPORTED_TARGET.to_string(),
            boot_exe_digest: blake3::hash(&boot),
            boot_pe_bytes: boot,
            boot_exit: 1957214666,
            compile_exe_digest: comp_hash,
            compile_pe_bytes: comp,
            cl_receipt: CorpusReceipt {
                compiler_digest: comp_hash,
                corpus_digest: corpus,
                required_rows: 585,
                passed_rows: 585,
                failed_rows: 0,
                pending_rows: 0,
                ignored_rows: 0,
                error_rows: 0,
                legacy_aavm_claimed: false,
                preview_only: false,
            },
            cs_receipt: CorpusReceipt {
                compiler_digest: comp_hash,
                corpus_digest: subject,
                required_rows: 86,
                passed_rows: 86,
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
    let gen2 = make_gen(GenerationId::Gen2, gen1.compile_exe_digest, g2_boot, g2_comp);
    let gen3 = make_gen(GenerationId::Gen3, gen2.compile_exe_digest, g3_boot, g3_comp);

    CertificationBundle {
        target_platform: SUPPORTED_TARGET.to_string(),
        expected_subject_digest: subject,
        expected_boot_exit: 1957214666,
        gen0_compiler_digest: gen0,
        gen1: Some(gen1),
        gen2: Some(gen2),
        gen3: Some(gen3),
        review_signoff: None,
    }
}

#[test]
fn cert_valid_chain_with_metadata_only_differences_yields_unsigned_candidate() {
    let started = Instant::now();
    let bundle = valid_bundle();
    let outcome = evaluate_bundle(&bundle).expect("valid Gen1->Gen2->Gen3 chain must pass");
    assert!(
        matches!(outcome, CertificationOutcome::UnsignedCandidate { .. }),
        "work-stage gate must produce UnsignedCandidate, got {outcome:?}"
    );

    // Also prove bounded normalization succeeds on the REAL host PE32+ test executable
    // when COFF TimeDateStamp is mutated in memory.
    let self_pe = std::fs::read(std::env::current_exe().expect("current_exe")).expect("read self PE");
    let pe_off = u32::from_le_bytes(self_pe[0x3C..0x40].try_into().unwrap()) as usize;
    let mut mutated_ts = self_pe.clone();
    mutated_ts[pe_off + 8..pe_off + 12].copy_from_slice(&0x12345678u32.to_le_bytes());
    let n1 = normalize_pe_for_determinism(&self_pe).expect("normalize real PE");
    let n2 = normalize_pe_for_determinism(&mutated_ts).expect("normalize real PE with mutated timestamp");
    assert_eq!(n1.normalized_blake3, n2.normalized_blake3);
    assert!(n1.fields.coff_timestamp);
    assert!(n1.fields.debug_timestamps >= 1);

    assert!(started.elapsed().as_secs_f64() <= 10.0);
}

#[test]
fn cert_v04_rejects_tampered_gen2_source_hash_and_missing_gen3() {
    let started = Instant::now();

    // Control 1: tamper Gen2 subject source hash h -> h', keep everything else green.
    let mut tampered_source = valid_bundle();
    tampered_source.gen2.as_mut().unwrap().subject_source_digest = h(b"different-source-S-prime");
    let err1 = evaluate_bundle(&tampered_source).expect_err("tampered Gen2 source hash must reject");
    assert_eq!(err1.code, "cert.source-mismatch");

    // Control 2: omit Gen3 chain completely.
    let mut missing_gen3 = valid_bundle();
    missing_gen3.gen3 = None;
    let err2 = evaluate_bundle(&missing_gen3).expect_err("missing Gen3 must reject");
    assert_eq!(err2.code, "cert.missing-generation");

    assert!(started.elapsed().as_secs_f64() <= 10.0);
}

#[test]
fn cert_v02_rejects_legacy_aavm_missing_cl_row_fake_checked_and_unverified_host() {
    let started = Instant::now();

    // Legacy AAVM evidence claimed.
    let mut legacy = valid_bundle();
    legacy.gen2.as_mut().unwrap().cl_receipt.legacy_aavm_claimed = true;
    assert_eq!(
        evaluate_bundle(&legacy).unwrap_err().code,
        "cert.legacy-aavm-evidence"
    );

    // Missing CL row (passed_rows < required_rows) or ignored row.
    let mut missing_cl = valid_bundle();
    missing_cl.gen2.as_mut().unwrap().cl_receipt.passed_rows = 584;
    assert_eq!(
        evaluate_bundle(&missing_cl).unwrap_err().code,
        "cert.cl-incomplete"
    );
    let mut ignored_cl = valid_bundle();
    ignored_cl.gen3.as_mut().unwrap().cl_receipt.ignored_rows = 1;
    assert_eq!(
        evaluate_bundle(&ignored_cl).unwrap_err().code,
        "cert.cl-incomplete"
    );

    // Fake Checked flag.
    let mut fake_checked = valid_bundle();
    fake_checked.gen3.as_mut().unwrap().fake_checked = true;
    assert_eq!(
        evaluate_bundle(&fake_checked).unwrap_err().code,
        "cert.fake-checked"
    );

    // Unverified host execution.
    let mut unverified_host = valid_bundle();
    unverified_host.gen2.as_mut().unwrap().host_verified = false;
    assert_eq!(
        evaluate_bundle(&unverified_host).unwrap_err().code,
        "cert.unverified-host"
    );

    assert!(started.elapsed().as_secs_f64() <= 10.0);
}

#[test]
fn cert_v05_rejects_reused_gen2_report_and_masked_code_or_constant_diff() {
    let started = Instant::now();

    // Control 1: Gen2 green CL report reused as Gen3 CL report.
    let mut reused_report = valid_bundle();
    let gen2_cl = reused_report.gen2.as_ref().unwrap().cl_receipt.clone();
    reused_report.gen3.as_mut().unwrap().cl_receipt = gen2_cl;
    assert_eq!(
        evaluate_bundle(&reused_report).unwrap_err().code,
        "cert.stale-generation-report"
    );

    // Control 2: mutate a constant in .rdata on Gen3 compile PE -> MUST NOT be masked as metadata.
    let mut const_diff = valid_bundle();
    let mutated_const_pe = build_minimal_pe32_plus(
        301,
        21,
        301,
        [6; 16],
        9,
        0x90,
        0x43, // changed constant 0x42 -> 0x43
        b"KERNEL32.dll",
        b"aac1053-compile.pdb",
    );
    let mutated_hash = blake3::hash(&mutated_const_pe);
    {
        let g3 = const_diff.gen3.as_mut().unwrap();
        g3.compile_pe_bytes = mutated_const_pe;
        g3.compile_exe_digest = mutated_hash;
        g3.cl_receipt.compiler_digest = mutated_hash;
        g3.cs_receipt.compiler_digest = mutated_hash;
    }
    assert_eq!(
        evaluate_bundle(&const_diff).unwrap_err().code,
        "cert.determinism-code-diff"
    );

    // Control 3: mutate an instruction byte in .text on Gen3 compile PE -> MUST reject.
    let mut code_diff = valid_bundle();
    let mutated_code_pe = build_minimal_pe32_plus(
        301,
        21,
        301,
        [6; 16],
        9,
        0xCC, // changed .text byte 0x90 -> 0xCC
        0x42,
        b"KERNEL32.dll",
        b"aac1053-compile.pdb",
    );
    let code_hash = blake3::hash(&mutated_code_pe);
    {
        let g3 = code_diff.gen3.as_mut().unwrap();
        g3.compile_pe_bytes = mutated_code_pe;
        g3.compile_exe_digest = code_hash;
        g3.cl_receipt.compiler_digest = code_hash;
        g3.cs_receipt.compiler_digest = code_hash;
    }
    assert_eq!(
        evaluate_bundle(&code_diff).unwrap_err().code,
        "cert.determinism-code-diff"
    );

    // Control 4: preview-only certificate rejected, and stdlib drift rejected.
    let mut preview = valid_bundle();
    preview.gen1.as_mut().unwrap().cs_receipt.preview_only = true;
    assert_eq!(evaluate_bundle(&preview).unwrap_err().code, "cert.preview-only");

    let mut drift = valid_bundle();
    drift.gen3.as_mut().unwrap().stdlib_digest = h(b"drifted-stdlib");
    assert_eq!(evaluate_bundle(&drift).unwrap_err().code, "cert.identity-drift");

    assert!(started.elapsed().as_secs_f64() <= 10.0);
}

#[test]
fn cert_t09_rejects_hidden_rust_fallback_and_non_declared_pe_import() {
    let started = Instant::now();

    let mut flag_fallback = valid_bundle();
    flag_fallback.gen2.as_mut().unwrap().rust_semantics_fallback = true;
    assert_eq!(
        evaluate_bundle(&flag_fallback).unwrap_err().code,
        "cert.hidden-rust-fallback"
    );

    // Inject a non-declared compiler-service DLL into the PE import directory.
    let bad_pe = build_minimal_pe32_plus(
        201,
        11,
        201,
        [5; 16],
        1,
        0x90,
        0x42,
        b"ace_core.dll",
        b"aac1053-compile.pdb",
    );
    assert_eq!(imported_dlls(&bad_pe).unwrap(), vec!["ACE_CORE.DLL"]);
    assert!(verify_declared_runtime_imports(&bad_pe).is_err());

    let mut pe_fallback = valid_bundle();
    let bad_hash = blake3::hash(&bad_pe);
    {
        let g2 = pe_fallback.gen2.as_mut().unwrap();
        g2.compile_pe_bytes = bad_pe;
        g2.compile_exe_digest = bad_hash;
        g2.cl_receipt.compiler_digest = bad_hash;
        g2.cs_receipt.compiler_digest = bad_hash;
        pe_fallback.gen3.as_mut().unwrap().parent_compiler_digest = bad_hash;
    }
    assert_eq!(
        evaluate_bundle(&pe_fallback).unwrap_err().code,
        "cert.hidden-rust-fallback"
    );

    // Review signoff digest mismatch is also refused (cannot rubber-stamp a different candidate).
    let mut bad_review = valid_bundle();
    bad_review.review_signoff = Some(ReviewSignoff {
        reviewer: "independent-reviewer".into(),
        plan_revision: 9,
        reviewed_commit: "deadbeef".into(),
        candidate_digest: h(b"wrong-candidate"),
    });
    assert_eq!(
        evaluate_bundle(&bad_review).unwrap_err().code,
        "cert.identity-drift"
    );

    assert!(started.elapsed().as_secs_f64() <= 10.0);
}

#[test]
fn cert_live_gen1_state_refuses_incomplete_generational_chain() {
    let started = Instant::now();
    let prep = std::env::var_os("AAC1053_GEN1_DIR").map(std::path::PathBuf::from);
    let refusal = probe_live_preparation(prep.as_deref());
    assert_eq!(refusal.code, "cert.missing-generation");
    assert!(started.elapsed().as_secs_f64() <= 10.0);
}
