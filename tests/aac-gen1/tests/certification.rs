//! PLAN-1054 T-05 / T-09 independent AAC parent certification gate tests
//! (V-02, V-04, V-05, T-04, T-09) + live readiness probe.

use std::time::Instant;

use ace_aac_gen1_conformance::certification::{
    evaluate_bundle, evaluate_corpus_ledger, probe_live_preparation, CertificationBundle,
    CertificationOutcome, CorpusLedger, CorpusReceipt, GenerationId, GenerationReceipt, LedgerRow,
    ManifestRow, RequiredCorpus, ReviewSignoff, SUPPORTED_TARGET,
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
    img[0x460 + 20..0x460 + 24]
        .copy_from_slice(&(0x2000u32 + (rsds_raw - 0x400) as u32).to_le_bytes());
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

// ---------------------------------------------------------------------
// PLAN-1143 T-04: the frozen corpus manifest and the row ledgers.
// ---------------------------------------------------------------------

fn hex64(seed: u8) -> String {
    format!("{seed:02x}").repeat(32)
}

/// The frozen CL corpus: four required rows and one corpus exclusion.
fn frozen_corpus() -> RequiredCorpus {
    let rows = [
        ("a", "av"),
        ("b", "av"),
        ("c", "av"),
        ("d", "av"),
        ("e", "av"),
    ];
    let corpus = RequiredCorpus {
        suite_sha256: hex64(0xc),
        rows: rows
            .iter()
            .enumerate()
            .map(|(index, (case, check))| ManifestRow {
                case: (*case).into(),
                check: (*check).into(),
                required: index < 4,
                source_sha256: hex64(0xa0 + index as u8),
                oracle_sha256: hex64(0xb0 + index as u8),
            })
            .collect(),
    };
    corpus
}

fn ledger_row(case: &str, status: &str, compiler: &str) -> LedgerRow {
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
        channel: if pass {
            "value".to_string()
        } else {
            String::new()
        },
        source_sha256: hex64(0xa0 + (case.as_bytes()[0] - b'a')),
        oracle_sha256: hex64(0xb0 + (case.as_bytes()[0] - b'a')),
        compiler_blake3: if pass { compiler } else { "" }.into(),
        executable_blake3: if pass { hex64(0xe) } else { String::new() },
        scalar_trap_native_reason: String::new(),
    }
}

/// An all-green ledger for `generation`, every PASS produced by `compiler`.
fn green_ledger(generation: &str, compiler: &str, compile_manifest: &str) -> CorpusLedger {
    let mut rows: Vec<LedgerRow> = ["a", "b", "c", "d"]
        .into_iter()
        .map(|case| ledger_row(case, "PASS", compiler))
        .collect();
    rows.push(ledger_row("e", "declared_skip", ""));
    CorpusLedger {
        generation: generation.into(),
        suite_sha256: hex64(0xc),
        compile_manifest_blake3: compile_manifest.into(),
        rows_total: rows.len(),
        rows,
    }
}

fn manifest_json(rows: &[(&str, &str, bool, &str, &str)], denominator: usize) -> String {
    serde_json::json!({
        "schema": "aac-cl-manifest/1",
        "suite_sha256": hex64(0xc),
        "rows_total": rows.len(),
        "denominator": denominator,
        "rows": rows.iter().map(|(case, check, required, source, oracle)| serde_json::json!({
            "case": case, "check": check, "required": required,
            "source_sha256": source, "oracle_sha256": oracle,
        })).collect::<Vec<_>>(),
    })
    .to_string()
}

fn receipt_json(
    generation: &str,
    suite: &str,
    compile_manifest: &str,
    rows: &[serde_json::Value],
) -> String {
    serde_json::json!({
        "schema": "aac-cl-receipt/1",
        "generation": generation,
        "suite_path": "D:/corpus/language.suite.ad",
        "suite_sha256": suite,
        "tool_identity": {
            "gen1_dir": "D:/prep/gen",
            "tools_manifest_blake3": hex64(0x1),
            "compile_manifest_blake3": compile_manifest,
            "driver_manifest_blake3": hex64(0x2),
        },
        "rows_total": rows.len(),
        "denominator": rows.len(),
        "status_counts": {},
        "rows": rows,
    })
    .to_string()
}

fn receipt_row_json(case: &str, status: &str, compiler: Option<&str>) -> serde_json::Value {
    let pass = status == "PASS";
    serde_json::json!({
        "case": case, "case_file": "language/x.case.ad", "case_file_sha256": hex64(0xf),
        "check": "av", "expect": "success", "status": status, "owner": "",
        "phase": if pass { "run" } else { "resolve" }, "code": "", "gap_family": "",
        "gap_code": "", "channel": if pass { "value" } else { "" },
        "source_sha256": hex64(0xa0 + (case.as_bytes()[0] - b'a')),
        "oracle_sha256": hex64(0xb0 + (case.as_bytes()[0] - b'a')),
        "evidence": {
            "compiler_blake3": compiler.unwrap_or(""),
            "executable_blake3": if pass { hex64(0xe) } else { String::new() },
        },
        "detail": "",
    })
}

fn valid_bundle() -> CertificationBundle {
    let subject = h(b"frozen-subject-S-v1");
    let stdlib = h(b"frozen-stdlib-v1");
    let grammar = h(b"frozen-grammar-v1");
    let bridge = h(b"frozen-bridge-v1");
    let runtime = h(b"frozen-runtime-v1");
    let gen0 = h(b"gen0-compiler");
    let corpus = frozen_corpus();
    let compile_manifest = hex64(0x7a);

    let g1_boot = build_minimal_pe32_plus(
        100,
        1,
        100,
        [1; 16],
        1,
        0x48,
        0x2A,
        b"KERNEL32.dll",
        b"aac1053-gen1.pdb",
    );
    let g1_comp = build_minimal_pe32_plus(
        101,
        2,
        101,
        [2; 16],
        1,
        0x55,
        0x2A,
        b"KERNEL32.dll",
        b"aac1053-compile.pdb",
    );

    // Gen2 and Gen3 differ ONLY in COFF TimeDateStamp, Optional CheckSum, Debug TimeDateStamp, and RSDS GUID/Age.
    let g2_boot = build_minimal_pe32_plus(
        200,
        10,
        200,
        [3; 16],
        1,
        0x48,
        0x2A,
        b"KERNEL32.dll",
        b"aac1054-gen2.pdb",
    );
    let g3_boot = build_minimal_pe32_plus(
        300,
        20,
        300,
        [4; 16],
        7,
        0x48,
        0x2A,
        b"KERNEL32.dll",
        b"aac1054-gen2.pdb",
    );

    let g2_comp = build_minimal_pe32_plus(
        201,
        11,
        201,
        [5; 16],
        1,
        0x90,
        0x42,
        b"KERNEL32.dll",
        b"aac1053-compile.pdb",
    );
    let g3_comp = build_minimal_pe32_plus(
        301,
        21,
        301,
        [6; 16],
        9,
        0x90,
        0x42,
        b"KERNEL32.dll",
        b"aac1053-compile.pdb",
    );

    let make_gen =
        |generation: GenerationId, parent: blake3::Hash, boot: Vec<u8>, comp: Vec<u8>| {
            let comp_hash = blake3::hash(&comp);
            let label = generation.label().to_lowercase();
            // Every generation's CL receipt is DERIVED from its row ledger, the
            // same way the real `aac-cert` entry derives it.
            let mut cl_receipt = evaluate_corpus_ledger(
                generation,
                "CL",
                &green_ledger(&label, &comp_hash.to_hex().to_string(), &compile_manifest),
                comp_hash,
                Some(&compile_manifest),
                &corpus,
            )
            .expect("the all-green ledger reconciles with the frozen corpus");
            cl_receipt.ledger = Some(green_ledger(
                &label,
                &comp_hash.to_hex().to_string(),
                &compile_manifest,
            ));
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
                compile_manifest_blake3: compile_manifest.clone(),
                cl_receipt,
                cs_receipt: CorpusReceipt {
                    compiler_digest: comp_hash,
                    corpus_digest: subject,
                    ledger: None,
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
        target_platform: SUPPORTED_TARGET.to_string(),
        expected_subject_digest: subject,
        expected_boot_exit: 1957214666,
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

/// A thorough forger rebinds every PASS row of a generation's ledger to the
/// compiler digest it now claims.
fn rebind_ledger_compiler(receipt: &mut GenerationReceipt, compiler: &str) {
    for row in receipt
        .cl_receipt
        .ledger
        .as_mut()
        .expect("the receipt carries a ledger")
        .rows
        .iter_mut()
    {
        if row.status == "PASS" {
            row.compiler_blake3 = compiler.to_owned();
        }
    }
}

/// Put `ledger` in Gen2's CL receipt with whatever counts it honestly yields
/// (an incomplete ledger is a countable result; a structurally broken one is
/// installed as-is so the gate must refuse it by name).
fn gen2_with_cl(bundle: &mut CertificationBundle, ledger: CorpusLedger) {
    let gen2 = bundle.gen2.as_mut().unwrap();
    let comp_hash = gen2.compile_exe_digest;
    let manifest = gen2.compile_manifest_blake3.clone();
    let receipt = evaluate_corpus_ledger(
        GenerationId::Gen2,
        "CL",
        &ledger,
        comp_hash,
        Some(&manifest),
        &bundle.required_corpus,
    )
    .unwrap_or_else(|_| CorpusReceipt {
        compiler_digest: comp_hash,
        corpus_digest: h(b"broken"),
        ledger: None,
        required_rows: bundle.required_corpus.denominator(),
        passed_rows: 0,
        failed_rows: 0,
        pending_rows: 0,
        ignored_rows: 0,
        error_rows: 0,
        legacy_aavm_claimed: false,
        preview_only: false,
    });
    gen2.cl_receipt = CorpusReceipt {
        ledger: Some(ledger),
        ..receipt
    };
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

    #[cfg(windows)]
    {
        // Also prove bounded normalization succeeds on the REAL host PE32+ test executable
        // when COFF TimeDateStamp is mutated in memory.
        let self_pe =
            std::fs::read(std::env::current_exe().expect("current_exe")).expect("read self PE");
        let pe_off = u32::from_le_bytes(self_pe[0x3C..0x40].try_into().unwrap()) as usize;
        let mut mutated_ts = self_pe.clone();
        mutated_ts[pe_off + 8..pe_off + 12].copy_from_slice(&0x12345678u32.to_le_bytes());
        let n1 = normalize_pe_for_determinism(&self_pe).expect("normalize real PE");
        let n2 = normalize_pe_for_determinism(&mutated_ts)
            .expect("normalize real PE with mutated timestamp");
        assert_eq!(n1.normalized_blake3, n2.normalized_blake3);
        assert!(n1.fields.coff_timestamp);
        assert!(n1.fields.debug_timestamps >= 1);
    }
    #[cfg(target_os = "linux")]
    {
        let elf = std::fs::read(std::env::current_exe().unwrap()).unwrap();
        assert_eq!(&elf[..4], b"\x7fELF");
        assert_eq!(
            normalize_pe_for_determinism(&elf).unwrap_err(),
            "not an MZ executable"
        );
    }
    assert!(started.elapsed().as_secs_f64() <= 10.0);
}

#[test]
fn cert_v04_rejects_tampered_gen2_source_hash_and_missing_gen3() {
    let started = Instant::now();

    // Control 1: tamper Gen2 subject source hash h -> h', keep everything else green.
    let mut tampered_source = valid_bundle();
    tampered_source.gen2.as_mut().unwrap().subject_source_digest = h(b"different-source-S-prime");
    let err1 =
        evaluate_bundle(&tampered_source).expect_err("tampered Gen2 source hash must reject");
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

    // Missing CL row (a required row absent from the ledger, so passed_rows <
    // required_rows).
    let mut missing_cl = valid_bundle();
    let comp = missing_cl
        .gen2
        .as_ref()
        .unwrap()
        .compile_exe_digest
        .to_hex()
        .to_string();
    let manifest = missing_cl
        .gen2
        .as_ref()
        .unwrap()
        .compile_manifest_blake3
        .clone();
    let mut ledger = green_ledger("gen2", &comp, &manifest);
    ledger.rows.remove(3);
    ledger.rows_total = ledger.rows.len();
    gen2_with_cl(&mut missing_cl, ledger);
    let err = evaluate_bundle(&missing_cl).expect_err("an absent required row must reject");
    assert_eq!(err.code, "cert.cl-incomplete");
    assert!(
        err.detail.contains("under-reports the denominator"),
        "{err:?}"
    );
    // A required row re-labelled as a corpus exclusion.
    let mut excluded_cl = valid_bundle();
    let mut ledger = green_ledger("gen2", &comp, &manifest);
    ledger.rows[2].status = "declared_skip".into();
    ledger.rows[2].phase = "skip".into();
    gen2_with_cl(&mut excluded_cl, ledger);
    let err = evaluate_bundle(&excluded_cl).expect_err("a re-labelled required row must reject");
    assert_eq!(err.code, "cert.cl-incomplete");
    assert!(err.detail.contains("re-labelled"), "{err:?}");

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
    // A forger who also rebinds the ledger to the mutated compiler (every
    // PASS row now names it) still runs into the machine-code comparison.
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
        rebind_ledger_compiler(g3, &mutated_hash.to_hex().to_string());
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
        rebind_ledger_compiler(g3, &code_hash.to_hex().to_string());
    }
    assert_eq!(
        evaluate_bundle(&code_diff).unwrap_err().code,
        "cert.determinism-code-diff"
    );

    // Control 4: preview-only certificate rejected, and stdlib drift rejected.
    let mut preview = valid_bundle();
    preview.gen1.as_mut().unwrap().cs_receipt.preview_only = true;
    assert_eq!(
        evaluate_bundle(&preview).unwrap_err().code,
        "cert.preview-only"
    );

    let mut drift = valid_bundle();
    drift.gen3.as_mut().unwrap().stdlib_digest = h(b"drifted-stdlib");
    assert_eq!(
        evaluate_bundle(&drift).unwrap_err().code,
        "cert.identity-drift"
    );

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

/// PLAN-1143 V-04: the three falsifications a summary count cannot see, plus
/// a forged all-green ledger.
#[test]
fn cert_v04_ledger_rejects_under_reported_denominator_duplicates_and_forged_green() {
    let started = Instant::now();
    let base = valid_bundle();
    let comp = base
        .gen2
        .as_ref()
        .unwrap()
        .compile_exe_digest
        .to_hex()
        .to_string();
    let manifest = base.gen2.as_ref().unwrap().compile_manifest_blake3.clone();

    // Control: the untouched bundle is a candidate.
    evaluate_bundle(&base).expect("control bundle must pass");

    // Summary counts without any ledger never pass, however green they look.
    let mut no_ledger = valid_bundle();
    no_ledger.gen2.as_mut().unwrap().cl_receipt.ledger = None;
    let err = evaluate_bundle(&no_ledger).expect_err("counts without rows must reject");
    assert_eq!(err.code, "cert.ledger-missing");

    // A row total that disagrees with the rows carried.
    let mut ledger = green_ledger("gen2", &comp, &manifest);
    ledger.rows_total = 999;
    let mut bundle = valid_bundle();
    gen2_with_cl(&mut bundle, ledger);
    assert_eq!(
        evaluate_bundle(&bundle).unwrap_err().code,
        "cert.ledger-inconsistent"
    );

    // A duplicate row cannot pad the denominator.
    let mut ledger = green_ledger("gen2", &comp, &manifest);
    let duplicate = ledger.rows[0].clone();
    ledger.rows.push(duplicate);
    ledger.rows_total = ledger.rows.len();
    let mut bundle = valid_bundle();
    gen2_with_cl(&mut bundle, ledger);
    assert_eq!(
        evaluate_bundle(&bundle).unwrap_err().code,
        "cert.duplicate-row"
    );

    // A row outside the frozen manifest cannot stand in for an absent one.
    let mut ledger = green_ledger("gen2", &comp, &manifest);
    ledger.rows[3] = ledger_row("z", "PASS", &comp);
    let mut bundle = valid_bundle();
    gen2_with_cl(&mut bundle, ledger);
    assert_eq!(
        evaluate_bundle(&bundle).unwrap_err().code,
        "cert.unexpected-row"
    );

    // Forged green: a PASS judged against another oracle.
    let mut ledger = green_ledger("gen2", &comp, &manifest);
    ledger.rows[1].oracle_sha256 = hex64(0xee);
    let mut bundle = valid_bundle();
    gen2_with_cl(&mut bundle, ledger);
    let err = evaluate_bundle(&bundle).expect_err("another oracle must reject");
    assert_eq!(err.code, "cert.oracle-mismatch");

    // Forged green: a PASS judged on another source.
    let mut ledger = green_ledger("gen2", &comp, &manifest);
    ledger.rows[1].source_sha256 = hex64(0xdd);
    let mut bundle = valid_bundle();
    gen2_with_cl(&mut bundle, ledger);
    assert_eq!(
        evaluate_bundle(&bundle).unwrap_err().code,
        "cert.source-mismatch"
    );

    // Forged green: an executed PASS with no compiler identity, or with no
    // native product identity.
    let mut ledger = green_ledger("gen2", &comp, &manifest);
    ledger.rows[1].compiler_blake3.clear();
    let mut bundle = valid_bundle();
    gen2_with_cl(&mut bundle, ledger);
    assert_eq!(
        evaluate_bundle(&bundle).unwrap_err().code,
        "cert.stale-generation-report"
    );
    let mut ledger = green_ledger("gen2", &comp, &manifest);
    ledger.rows[1].executable_blake3.clear();
    let mut bundle = valid_bundle();
    gen2_with_cl(&mut bundle, ledger);
    assert_eq!(
        evaluate_bundle(&bundle).unwrap_err().code,
        "cert.identity-drift"
    );

    // Counts that disagree with the rows they claim to summarise.
    let mut bundle = valid_bundle();
    bundle.gen2.as_mut().unwrap().cl_receipt.passed_rows += 1;
    assert_eq!(
        evaluate_bundle(&bundle).unwrap_err().code,
        "cert.ledger-count-mismatch"
    );

    // An unowned adapter error hidden behind the closed vocabulary.
    let mut ledger = green_ledger("gen2", &comp, &manifest);
    ledger.rows[1].status = "adapter_error".into();
    let mut bundle = valid_bundle();
    gen2_with_cl(&mut bundle, ledger);
    assert_eq!(
        evaluate_bundle(&bundle).unwrap_err().code,
        "cert.adapter-error"
    );

    // A non-PASS row is an honest incomplete result, not a structural lie.
    let mut ledger = green_ledger("gen2", &comp, &manifest);
    ledger.rows[1].status = "named_gap".into();
    let mut bundle = valid_bundle();
    gen2_with_cl(&mut bundle, ledger);
    let err = evaluate_bundle(&bundle).expect_err("a named gap is still incomplete");
    assert_eq!(err.code, "cert.cl-incomplete");
    assert!(err.detail.contains("pending=1"), "{err:?}");

    assert!(started.elapsed().as_secs_f64() <= 10.0);
}

/// PLAN-1143 V-04: a ledger is bound to its suite, its generation, its
/// compiler and its tool preparation.
#[test]
fn cert_v04_ledger_rejects_wrong_generation_wrong_compiler_and_drifted_tool_identity() {
    let started = Instant::now();
    let base = valid_bundle();
    let manifest = base.gen2.as_ref().unwrap().compile_manifest_blake3.clone();

    // Gen1's green ledger presented as Gen3's.
    let mut bundle = valid_bundle();
    let gen1_comp = bundle
        .gen1
        .as_ref()
        .unwrap()
        .compile_exe_digest
        .to_hex()
        .to_string();
    bundle.gen3.as_mut().unwrap().cl_receipt.ledger =
        Some(green_ledger("gen1", &gen1_comp, &manifest));
    assert_eq!(
        evaluate_bundle(&bundle).unwrap_err().code,
        "cert.stale-generation-report"
    );

    // A Gen3 ledger that keeps Gen1's generation label.
    let mut bundle = valid_bundle();
    let gen3_comp = bundle
        .gen3
        .as_ref()
        .unwrap()
        .compile_exe_digest
        .to_hex()
        .to_string();
    bundle.gen3.as_mut().unwrap().cl_receipt.ledger =
        Some(green_ledger("gen1", &gen3_comp, &manifest));
    assert_eq!(
        evaluate_bundle(&bundle).unwrap_err().code,
        "cert.stale-generation-report"
    );

    // One PASS row produced by another generation's compiler.
    let mut bundle = valid_bundle();
    let mut ledger = green_ledger("gen3", &gen3_comp, &manifest);
    ledger.rows[0].compiler_blake3 = gen1_comp.clone();
    bundle.gen3.as_mut().unwrap().cl_receipt.ledger = Some(ledger);
    let err = evaluate_bundle(&bundle).expect_err("another generation's compiler must reject");
    assert_eq!(err.code, "cert.stale-generation-report");
    assert!(err.detail.contains("a :: av"), "{err:?}");

    // The ledger was produced with another compile preparation.
    let mut bundle = valid_bundle();
    let mut ledger = green_ledger("gen3", &gen3_comp, &manifest);
    ledger.compile_manifest_blake3 = hex64(0x22);
    bundle.gen3.as_mut().unwrap().cl_receipt.ledger = Some(ledger);
    assert_eq!(
        evaluate_bundle(&bundle).unwrap_err().code,
        "cert.identity-drift"
    );

    // The ledger is for another suite than the frozen corpus.
    let mut ledger = green_ledger("gen3", &gen3_comp, &manifest);
    ledger.suite_sha256 = hex64(0x33);
    let err = evaluate_corpus_ledger(
        GenerationId::Gen3,
        "CL",
        &ledger,
        blake3::hash(b"compiler"),
        Some(&manifest),
        &frozen_corpus(),
    )
    .expect_err("another suite must reject");
    assert_eq!(err.code, "cert.corpus-mismatch");

    // The candidate digest is bound to the ledger rows: a re-judged row is a
    // different candidate.
    let candidate = |bundle: &CertificationBundle| match evaluate_bundle(bundle).unwrap() {
        CertificationOutcome::UnsignedCandidate {
            candidate_digest, ..
        } => candidate_digest,
        other => panic!("expected an unsigned candidate, got {other:?}"),
    };
    let first = candidate(&valid_bundle());
    let mut rejudged = valid_bundle();
    rejudged
        .gen2
        .as_mut()
        .unwrap()
        .cl_receipt
        .ledger
        .as_mut()
        .unwrap()
        .rows[0]
        .executable_blake3 = hex64(0x99);
    let second = candidate(&rejudged);
    assert_ne!(first, second, "the candidate must bind the ledger rows");

    assert!(started.elapsed().as_secs_f64() <= 10.0);
}

/// PLAN-1143: the gate reads the real `aac-cl-receipt/1` and
/// `aac-cl-manifest/1` file schemas and refuses malformed manifests.
#[test]
fn cert_manifest_and_ledger_parse_the_file_schemas_fail_closed() {
    let started = Instant::now();
    let suite = hex64(0xc);
    let manifest = RequiredCorpus::parse_json(&manifest_json(
        &[
            ("a", "av", true, &hex64(0xa0), &hex64(0xb0)),
            ("b", "av", true, &hex64(0xa1), &hex64(0xb1)),
            ("e", "av", false, &hex64(0xa4), ""),
        ],
        2,
    ))
    .expect("a well-formed manifest parses");
    assert_eq!(manifest.denominator(), 2);

    // The declared denominator under-reports the required rows.
    let err = RequiredCorpus::parse_json(&manifest_json(
        &[
            ("a", "av", true, &hex64(0xa0), &hex64(0xb0)),
            ("b", "av", true, &hex64(0xa1), &hex64(0xb1)),
        ],
        1,
    ))
    .expect_err("an under-reported manifest denominator is refused");
    assert!(err.contains("disagrees"), "{err}");
    // A duplicate row.
    let err = RequiredCorpus::parse_json(&manifest_json(
        &[
            ("a", "av", true, &hex64(0xa0), &hex64(0xb0)),
            ("a", "av", true, &hex64(0xa0), &hex64(0xb0)),
        ],
        2,
    ))
    .expect_err("a duplicated manifest row is refused");
    assert!(err.contains("duplicates"), "{err}");
    // No required row at all.
    let err = RequiredCorpus::parse_json(&manifest_json(&[("e", "av", false, "", "")], 0))
        .expect_err("an empty denominator is refused");
    assert!(err.contains("no required rows"), "{err}");

    // The receipt schema carries the tool identity and the per-row evidence.
    let compiler = hex64(0x50);
    let compile_manifest = hex64(0x60);
    let text = receipt_json(
        "gen2",
        &suite,
        &compile_manifest,
        &[
            receipt_row_json("a", "PASS", Some(&compiler)),
            receipt_row_json("b", "PASS", Some(&compiler)),
        ],
    );
    let ledger = CorpusLedger::parse_json(&text).expect("a well-formed receipt parses");
    assert_eq!(ledger.generation, "gen2");
    assert_eq!(ledger.compile_manifest_blake3, compile_manifest);
    assert_eq!(ledger.rows[0].compiler_blake3, compiler);
    let receipt = evaluate_corpus_ledger(
        GenerationId::Gen2,
        "CL",
        &ledger,
        blake3::Hash::from_hex(&compiler).unwrap(),
        Some(&compile_manifest),
        &manifest,
    )
    .expect("the parsed ledger reconciles with the parsed manifest");
    assert_eq!((receipt.passed_rows, receipt.required_rows), (2, 2));

    // The same rows named for another generation are refused.
    let other = CorpusLedger::parse_json(&receipt_json(
        "gen1",
        &suite,
        &compile_manifest,
        &[receipt_row_json("a", "PASS", Some(&compiler))],
    ))
    .unwrap();
    assert_eq!(
        evaluate_corpus_ledger(
            GenerationId::Gen2,
            "CL",
            &other,
            blake3::Hash::from_hex(&compiler).unwrap(),
            Some(&compile_manifest),
            &manifest,
        )
        .unwrap_err()
        .code,
        "cert.stale-generation-report"
    );
    // An unknown receipt schema is refused at the door.
    let wrong_schema = serde_json::json!({
        "schema": "aac-cl-receipt/2",
        "generation": "gen2",
        "suite_sha256": suite,
        "tool_identity": {"compile_manifest_blake3": compile_manifest},
        "rows_total": 0,
        "rows": [],
    });
    assert!(CorpusLedger::parse_json(&wrong_schema.to_string()).is_err());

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

#[test]
fn cert_t07_cs_per_module_ledger_and_controls() {
    use ace_aac_gen1_conformance::certification::{LedgerRow, ManifestRow};
    let started = Instant::now();
    let mut bundle = valid_bundle();
    let sha_a = "a".repeat(64);
    let sha_b = "b".repeat(64);
    let cs_required = RequiredCorpus {
        suite_sha256: "cs-suite-sha256".into(),
        rows: vec![
            ManifestRow {
                case: "boot/core_hir.at".into(),
                check: "cs.module".into(),
                required: true,
                source_sha256: sha_a.clone(),
                oracle_sha256: sha_a.clone(),
            },
            ManifestRow {
                case: "compile/core_hir.at".into(),
                check: "cs.module".into(),
                required: true,
                source_sha256: sha_b.clone(),
                oracle_sha256: sha_b.clone(),
            },
        ],
    };

    let make_cs_receipt = |gen: GenerationId, receipt: &GenerationReceipt| {
        let comp_hex = receipt.compile_exe_digest.to_hex().to_string();
        let ledger = CorpusLedger {
            generation: gen.label().to_lowercase(),
            suite_sha256: cs_required.suite_sha256.clone(),
            compile_manifest_blake3: receipt.compile_manifest_blake3.clone(),
            rows_total: 2,
            rows: vec![
                LedgerRow {
                    case: "boot/core_hir.at".into(),
                    check: "cs.module".into(),
                    status: "PASS".into(),
                    phase: "compile".into(),
                    channel: "cs-module".into(),
                    source_sha256: sha_a.clone(),
                    oracle_sha256: sha_a.clone(),
                    compiler_blake3: comp_hex.clone(),
                    executable_blake3: "abc".into(),
                    scalar_trap_native_reason: String::new(),
                },
                LedgerRow {
                    case: "compile/core_hir.at".into(),
                    check: "cs.module".into(),
                    status: "PASS".into(),
                    phase: "compile".into(),
                    channel: "cs-module".into(),
                    source_sha256: sha_b.clone(),
                    oracle_sha256: sha_b.clone(),
                    compiler_blake3: comp_hex.clone(),
                    executable_blake3: "abc".into(),
                    scalar_trap_native_reason: String::new(),
                },
            ],
        };
        CorpusReceipt {
            compiler_digest: receipt.compile_exe_digest,
            corpus_digest: blake3::hash(cs_required.suite_sha256.as_bytes()),
            ledger: Some(ledger),
            required_rows: 2,
            passed_rows: 2,
            failed_rows: 0,
            pending_rows: 0,
            ignored_rows: 0,
            error_rows: 0,
            legacy_aavm_claimed: false,
            preview_only: false,
        }
    };

    bundle.required_cs_corpus = Some(cs_required.clone());
    if let Some(g1) = bundle.gen1.as_mut() {
        g1.cs_receipt = make_cs_receipt(GenerationId::Gen1, g1);
    }
    if let Some(g2) = bundle.gen2.as_mut() {
        g2.cs_receipt = make_cs_receipt(GenerationId::Gen2, g2);
    }
    if let Some(g3) = bundle.gen3.as_mut() {
        g3.cs_receipt = make_cs_receipt(GenerationId::Gen3, g3);
    }

    // 1. Valid 3-generation per-module CS ledgers pass.
    assert!(matches!(
        evaluate_bundle(&bundle).expect("valid 3-gen CS ledgers must pass"),
        CertificationOutcome::UnsignedCandidate { .. }
    ));

    // 2. Missing CS ledger is refused as cert.ledger-missing.
    let mut missing = bundle.clone();
    missing.gen2.as_mut().unwrap().cs_receipt.ledger = None;
    assert_eq!(
        evaluate_bundle(&missing).unwrap_err().code,
        "cert.ledger-missing"
    );

    // 3. Dropped CS module is refused as cert.cs-incomplete.
    let mut dropped = bundle.clone();
    let g2 = dropped.gen2.as_mut().unwrap();
    let ledger = g2.cs_receipt.ledger.as_mut().unwrap();
    ledger.rows.pop();
    ledger.rows_total = 1;
    g2.cs_receipt.passed_rows = 1;
    assert_eq!(
        evaluate_bundle(&dropped).unwrap_err().code,
        "cert.cs-incomplete"
    );

    // 4. Duplicate CS module row is refused as cert.duplicate-row.
    let mut dup = bundle.clone();
    let g2 = dup.gen2.as_mut().unwrap();
    let ledger = g2.cs_receipt.ledger.as_mut().unwrap();
    ledger.rows[1] = ledger.rows[0].clone();
    assert_eq!(
        evaluate_bundle(&dup).unwrap_err().code,
        "cert.duplicate-row"
    );

    // 5. Drifted source_sha256 is refused as cert.source-mismatch.
    let mut drifted = bundle.clone();
    let g2 = drifted.gen2.as_mut().unwrap();
    g2.cs_receipt.ledger.as_mut().unwrap().rows[0].source_sha256 = "wrong-src".into();
    assert_eq!(
        evaluate_bundle(&drifted).unwrap_err().code,
        "cert.source-mismatch"
    );

    // 6. Wrong generation in CS ledger is refused as cert.stale-generation-report.
    let mut stale = bundle.clone();
    let g2 = stale.gen2.as_mut().unwrap();
    g2.cs_receipt.ledger.as_mut().unwrap().generation = "gen1".into();
    assert_eq!(
        evaluate_bundle(&stale).unwrap_err().code,
        "cert.stale-generation-report"
    );

    assert!(started.elapsed().as_secs_f64() <= 10.0);
}
