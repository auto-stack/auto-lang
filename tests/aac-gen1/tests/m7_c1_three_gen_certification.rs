//! PLAN-1504 (M7 C1): Fast, Zero-Implicit-Build Daily Certification Tests.
//!
//! Discipline:
//! - ZERO `rustc` or `cargo` invocations anywhere in this file.
//! - Consumes explicitly prepared artifacts from `$M7_C1_DIR` (or `$AUTO_PLAN_ARTIFACTS/m7-c1`).
//! - Fails closed immediately if the preparation directory, `m7-c1-receipt.json`, or any live
//!   source anchor (AAC fingerprints, `Cargo.lock`, `grammars/auto-source.at`, locked `aac`
//!   fixtures, or 10 pure Auto `auto-parser-auto` sources) is missing or stale.
//! - Every `--exact` test completes in `<= 10.000s`.

#[path = "../support/cl.rs"]
mod cl;
#[path = "../support/generator.rs"]
mod generator;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use ace_aac_gen1_conformance::certification::{
    canonical_map_sha256, evaluate_corpus_ledger, verify_three_gen_frontend_receipts, CorpusLedger,
    FrontendGenReceipt, GenerationId, RequiredCorpus, DIRECT_AAC_GENERATOR_BUILD_PATH,
    FRONTEND_FIVE_MODULES, PURE_AUTO_GENERATOR_FILES,
};
use ace_aac_gen1_conformance::elf::{
    verify_declared_elf_runtime, verify_declared_gen0_host_elf_runtime,
};
use ace_aac_gen1_conformance::{
    compile_fingerprint, expected_boot_reduction, gen1_fingerprint, run_gen1_boot, scratch,
    COMPILE_EXE, COMPILE_MANIFEST, GEN1_EXE,
};
use ace_aac_syntax_conformance::m4_profiles::{
    assert_strict_handwritten_isolation, fixture_profile_files, AUTO_PARSER_COMMIT,
};
use ace_av_core::contract::{ExecOutcome, Value as AvValue, MIR_DATA_SCHEMA};
use ace_av_core::mir::OwnerScope;
use serde_json::Value;
use sha2::{Digest, Sha256};

const PREP_HINT: &str = "cargo run --offline --locked -p ace-aac-gen1-conformance --example prepare_m7_c1_three_gen -- --out \"${AUTO_PLAN_ARTIFACTS}/m7-c1\"";

fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    format!("{:x}", h.finalize())
}

fn sha256_file(path: &Path) -> String {
    let bytes = fs::read(path)
        .unwrap_or_else(|e| panic!("FAIL-CLOSED: read {} failed: {e}", path.display()));
    sha256_hex(&bytes)
}

fn auto_lang_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("tests/")
        .parent()
        .expect("auto-lang root")
        .to_path_buf()
}

fn auto_parser_root() -> PathBuf {
    if let Some(p) = std::env::var_os("AUTO_PARSER_DIR") {
        let pb = PathBuf::from(p);
        if pb.is_dir() {
            return pb;
        }
    }
    let repo = auto_lang_root();
    if let Some(parent) = repo.parent() {
        let sibling = parent.join("auto-parser");
        if sibling.is_dir() {
            return sibling;
        }
        if let Some(gp) = parent.parent() {
            let main_ap = gp.join("auto-parser");
            if main_ap.is_dir() {
                return main_ap;
            }
            if let Some(ggp) = gp.parent() {
                let top_ap = ggp.join("auto-parser");
                if top_ap.is_dir() {
                    return top_ap;
                }
            }
        }
    }
    PathBuf::from("/home/zpm/autostack/auto-parser")
}

/// Resolve `$M7_C1_DIR` or `$AUTO_PLAN_ARTIFACTS/m7-c1` and fail closed immediately if missing
/// or stale vs live source anchors. Never triggers any build.
fn prepared_m7_c1_root() -> (PathBuf, Value) {
    let root = if let Some(p) = std::env::var_os("M7_C1_DIR").filter(|v| !v.is_empty()) {
        PathBuf::from(p)
    } else if let Some(p) = std::env::var_os("AUTO_PLAN_ARTIFACTS").filter(|v| !v.is_empty()) {
        PathBuf::from(p).join("m7-c1")
    } else {
        panic!(
            "FAIL-CLOSED: neither M7_C1_DIR nor AUTO_PLAN_ARTIFACTS is set.\nRun explicit preparation first:\n  {PREP_HINT}"
        );
    };
    assert!(
        root.is_dir(),
        "FAIL-CLOSED: M7-C1 preparation dir missing at {}.\nRun explicit preparation first:\n  {PREP_HINT}",
        root.display()
    );
    let receipt_path = root.join("m7-c1-receipt.json");
    assert!(
        receipt_path.is_file(),
        "FAIL-CLOSED: {} missing.\nRun explicit preparation first:\n  {PREP_HINT}",
        receipt_path.display()
    );
    generator::check_inventory(&root).expect("FAIL-CLOSED: incomplete or modified preparation");
    let raw = fs::read_to_string(&receipt_path)
        .unwrap_or_else(|e| panic!("FAIL-CLOSED: read {}: {e}", receipt_path.display()));
    let receipt: Value = serde_json::from_str(&raw)
        .unwrap_or_else(|e| panic!("FAIL-CLOSED: parse {}: {e}", receipt_path.display()));
    assert_eq!(
        receipt["schema"].as_str(),
        Some("m7.c1.three-gen-receipt/1"),
        "FAIL-CLOSED: unexpected m7-c1-receipt schema"
    );

    // Validate every live source anchor so stale preparations are rejected immediately.
    let repo = auto_lang_root();
    let inputs = &receipt["inputs"];
    assert_eq!(
        inputs["compile_fingerprint"].as_str(),
        Some(compile_fingerprint().to_hex().as_str()),
        "FAIL-CLOSED: stale compile_fingerprint; re-run preparation"
    );
    assert_eq!(
        inputs["boot_fingerprint"].as_str(),
        Some(gen1_fingerprint().to_hex().as_str()),
        "FAIL-CLOSED: stale boot_fingerprint; re-run preparation"
    );
    assert_eq!(
        inputs["cargo_lock_sha256"].as_str(),
        Some(sha256_file(&repo.join("Cargo.lock")).as_str()),
        "FAIL-CLOSED: stale Cargo.lock digest; re-run preparation"
    );
    assert_eq!(
        inputs["grammar_source_sha256"].as_str(),
        Some(sha256_file(&repo.join("grammars/auto-source.at")).as_str()),
        "FAIL-CLOSED: stale grammars/auto-source.at digest; re-run preparation"
    );
    let locked_aac = fixture_profile_files("aac").expect("locked aac fixtures");
    let locked_map: BTreeMap<String, String> = locked_aac
        .iter()
        .map(|(n, s)| (n.clone(), sha256_hex(s.as_bytes())))
        .collect();
    assert_eq!(
        inputs["locked_aac_combined_sha256"].as_str(),
        Some(canonical_map_sha256(&locked_map).as_str()),
        "FAIL-CLOSED: stale locked aac fixture digest; re-run preparation"
    );
    let ap_src = auto_parser_root().join("bootstrap/auto-parser-auto");
    let mut gen_src_map = BTreeMap::new();
    for file in PURE_AUTO_GENERATOR_FILES {
        gen_src_map.insert(file.to_owned(), sha256_file(&ap_src.join(file)));
    }
    assert_eq!(
        inputs["generator_source_sha256"].as_str(),
        Some(canonical_map_sha256(&gen_src_map).as_str()),
        "FAIL-CLOSED: stale auto-parser-auto 10-module source digest; re-run preparation"
    );
    assert_eq!(
        inputs["auto_parser_commit"].as_str(),
        Some(AUTO_PARSER_COMMIT),
        "FAIL-CLOSED: auto_parser_commit mismatch"
    );
    (root, receipt)
}

fn eval_abc_i32(bytes: &[u8]) -> i32 {
    let decoded = ace_av_core::decode_abc(bytes).expect("decode ABC");
    let loaded = ace_av_core::verify_abc(
        decoded,
        &OwnerScope {
            schema: MIR_DATA_SCHEMA.into(),
            module: "app.main".into(),
        },
    )
    .expect("verify ABC");
    let (outcome, _) = ace_av_core::execute(&loaded, &Default::default(), &Default::default());
    match outcome {
        ExecOutcome::Success {
            value: AvValue::I32(v),
            ..
        } => v,
        other => panic!("expected I32 success, got {other:?}"),
    }
}

#[test]
fn v01_three_gen_compiler_and_boot_elf64_zero_byte_diff_and_relocated_exec() {
    let (root, receipt) = prepared_m7_c1_root();
    let g1_comp = fs::read(root.join("gen1/release").join(COMPILE_EXE)).expect("read gen1 compile");
    let g1_boot = fs::read(root.join("gen1/release").join(GEN1_EXE)).expect("read gen1 boot");
    let g2_comp = fs::read(root.join("gen2/compile").join(COMPILE_EXE)).expect("read gen2 compile");
    let g3_comp = fs::read(root.join("gen3/compile").join(COMPILE_EXE)).expect("read gen3 compile");
    let g2_boot = fs::read(root.join("gen2/boot/aac1054-gen2.exe")).expect("read gen2 boot");
    let g3_boot = fs::read(root.join("gen3/boot/aac1054-gen3.exe")).expect("read gen3 boot");
    let g2_comp_abc = fs::read(root.join("gen2/compile/s.abc")).expect("read gen2 compile s.abc");
    let g3_comp_abc = fs::read(root.join("gen3/compile/s.abc")).expect("read gen3 compile s.abc");
    let g2_boot_abc = fs::read(root.join("gen2/boot/s.abc")).expect("read gen2 boot s.abc");
    let g3_boot_abc = fs::read(root.join("gen3/boot/s.abc")).expect("read gen3 boot s.abc");

    // 0-byte raw ELF64 and s.abc identity between Gen2 and Gen3.
    assert_eq!(
        g2_comp, g3_comp,
        "Gen2 vs Gen3 Compiler ELF64 must have 0-byte diff"
    );
    assert_eq!(
        g2_boot, g3_boot,
        "Gen2 vs Gen3 Boot ELF64 must have 0-byte diff"
    );
    assert_eq!(
        g2_comp_abc, g3_comp_abc,
        "Gen2 vs Gen3 Compiler s.abc must have 0-byte diff"
    );
    assert_eq!(
        g2_boot_abc, g3_boot_abc,
        "Gen2 vs Gen3 Boot s.abc must have 0-byte diff"
    );
    assert_eq!(
        sha256_hex(&g3_comp),
        receipt["outputs"]["gen3_compile_sha256"].as_str().unwrap()
    );
    assert_eq!(
        sha256_hex(&g3_boot),
        receipt["outputs"]["gen3_boot_sha256"].as_str().unwrap()
    );

    // Distinct generational lineage: Gen1 -> Gen2 -> Gen3.
    let g1_b3 = blake3::hash(&g1_comp).to_hex().to_string();
    let g2_b3 = blake3::hash(&g2_comp).to_hex().to_string();
    let g2_meta: Value = serde_json::from_str(
        &fs::read_to_string(root.join("gen2/compile/generation.manifest")).unwrap(),
    )
    .unwrap();
    let g3_meta: Value = serde_json::from_str(
        &fs::read_to_string(root.join("gen3/compile/generation.manifest")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        g2_meta["parent_compiler_digest"].as_str(),
        Some(g1_b3.as_str())
    );
    assert_eq!(
        g3_meta["parent_compiler_digest"].as_str(),
        Some(g2_b3.as_str())
    );
    assert_ne!(
        g2_meta["parent_compiler_digest"], g3_meta["parent_compiler_digest"],
        "Gen2 and Gen3 must have distinct parent compilers"
    );

    // Strict ELF64 runtime audit: 0 PT_INTERP, 0 PT_DYNAMIC, 0 forbidden symbols.
    verify_declared_gen0_host_elf_runtime(&g1_comp).expect("Gen1 compile host ELF64 audit");
    verify_declared_elf_runtime(&g1_boot).expect("Gen1 boot static ELF64 audit");
    verify_declared_elf_runtime(&g2_boot).expect("Gen2 boot static ELF64 audit");
    verify_declared_elf_runtime(&g2_comp).expect("Gen2 compile static ELF64 audit");
    verify_declared_elf_runtime(&g3_boot).expect("Gen3 boot static ELF64 audit");
    verify_declared_elf_runtime(&g3_comp).expect("Gen3 compile static ELF64 audit");

    // Relocated standalone Boot execution (live, < 0.2s) & 4-probe ABC verification.
    let expected = expected_boot_reduction();
    for label in ["boot-gen1", "boot-gen2", "boot-gen3"] {
        let exe = root.join("relocated").join(label);
        assert!(exe.is_file(), "missing relocated {label}");
        assert_eq!(
            run_gen1_boot(&exe).expect("run relocated boot"),
            expected,
            "relocated {label} exit mismatch"
        );
    }
    for (tag, want) in [("p14", 14), ("p257", 257), ("p43", 43), ("p17", 17)] {
        let a1 = fs::read(root.join(format!("relocated/probes-gen1/{tag}/out.abc"))).unwrap();
        let a2 = fs::read(root.join(format!("relocated/probes-gen2/{tag}/out.abc"))).unwrap();
        let a3 = fs::read(root.join(format!("relocated/probes-gen3/{tag}/out.abc"))).unwrap();
        assert_eq!(a1, a2, "probe {tag}: Gen1 vs Gen2 ABC mismatch");
        assert_eq!(a2, a3, "probe {tag}: Gen2 vs Gen3 ABC mismatch");
        assert_eq!(eval_abc_i32(&a3), want, "probe {tag}: AV eval mismatch");
    }
}

#[test]
fn v02_three_gen_pure_auto_generator_5_module_parity_and_1b_tamper() {
    let (root, receipt) = prepared_m7_c1_root();
    let repo = auto_lang_root();
    let fe_path = root.join("frontend-gen-receipt.json");
    let fe_raw = fs::read_to_string(&fe_path).expect("read frontend-gen-receipt.json");
    let fe = FrontendGenReceipt::parse_json(&fe_raw).expect("parse frontend-gen-receipt.json");

    let c1 = sha256_file(&root.join("gen1/release").join(COMPILE_EXE));
    let c2 = sha256_file(&root.join("gen2/compile").join(COMPILE_EXE));
    let c3 = sha256_file(&root.join("gen3/compile").join(COMPILE_EXE));
    let grammar_path = repo.join("grammars/auto-source.at");
    let grammar_src = fs::read_to_string(&grammar_path).expect("read grammars/auto-source.at");
    let grammar_sha = sha256_hex(grammar_src.as_bytes());
    let locked_aac = fixture_profile_files("aac").expect("locked aac fixtures");
    let locked_map: BTreeMap<String, String> = locked_aac
        .iter()
        .map(|(n, s)| (n.clone(), sha256_hex(s.as_bytes())))
        .collect();

    verify_three_gen_frontend_receipts(
        &fe,
        Some([c1.as_str(), c2.as_str(), c3.as_str()]),
        Some(grammar_sha.as_str()),
        Some(&locked_map),
    )
    .expect("verify_three_gen_frontend_receipts must pass");
    assert_eq!(
        receipt["outputs"]["frontend_gen_receipt_sha256"],
        sha256_file(&fe_path)
    );
    let source = receipt["inputs"]["generator_source_sha256"]
        .as_str()
        .unwrap();
    for (label, parent, entry) in [
        ("gen1", "gen1/release", &fe.gen1),
        ("gen2", "gen2/compile", &fe.gen2),
        ("gen3", "gen3/compile", &fe.gen3),
    ] {
        let digest = generator::verify(
            label,
            &root.join(parent),
            &root.join("generator").join(label),
            source,
        )
        .unwrap_or_else(|e| panic!("invalid {label} direct AAC generator: {e}"));
        assert_eq!(entry.generator_exe_sha256, digest);
    }

    // Read all 15 emitted files on disk (Gen1, Gen2, Gen3 x 5 modules) and verify byte-for-byte
    // equality against each other, locked fixtures, and switched default `semantic_modules()`.
    let sem_modules = ace_aac_syntax_conformance::semantic_modules();
    assert_strict_handwritten_isolation(&sem_modules).expect("strict handwritten isolation");
    let sem_map: BTreeMap<String, String> = sem_modules.into_iter().collect();
    assert!(
        sem_map["semantic_frontend.at"].contains("generated-auto-av"),
        "default semantic_modules() must use generated-auto-av"
    );
    let locked_body_map: BTreeMap<String, String> = locked_aac.into_iter().collect();
    for file in FRONTEND_FIVE_MODULES {
        let b1 = fs::read_to_string(root.join(format!("generator/gen1/emitted/aac/{file}")))
            .expect("read gen1 emitted");
        let b2 = fs::read_to_string(root.join(format!("generator/gen2/emitted/aac/{file}")))
            .expect("read gen2 emitted");
        let b3 = fs::read_to_string(root.join(format!("generator/gen3/emitted/aac/{file}")))
            .expect("read gen3 emitted");
        assert_eq!(b1, b2, "{file}: Gen1 vs Gen2 emitted mismatch");
        assert_eq!(b2, b3, "{file}: Gen2 vs Gen3 emitted mismatch");
        assert_eq!(b3, locked_body_map[file], "{file}: Gen3 vs locked mismatch");
        assert_eq!(
            b3, sem_map[file],
            "{file}: Gen3 vs default semantic_modules() mismatch"
        );
    }
    assert_eq!(
        fe.multi_profile_summary.len(),
        8,
        "all 8 locked profiles must be verified in multi_profile_summary"
    );

    // Verify all 3 direct-AAC auto-parser-auto static ELF64 binaries (0 PT_INTERP, 0 PT_DYNAMIC,
    // 0 forbidden symbols, build_path == aac-direct-native-elf64, Gen2 == Gen3 0-byte diff).
    assert_eq!(
        fe.gen1.generator_build_path,
        DIRECT_AAC_GENERATOR_BUILD_PATH
    );
    assert_eq!(
        fe.gen2.generator_build_path,
        DIRECT_AAC_GENERATOR_BUILD_PATH
    );
    assert_eq!(
        fe.gen3.generator_build_path,
        DIRECT_AAC_GENERATOR_BUILD_PATH
    );
    let gen1_bin = root.join("generator/gen1/auto-parser-auto.elf");
    let gen2_bin = root.join("generator/gen2/auto-parser-auto.elf");
    let gen3_bin = root.join("generator/gen3/auto-parser-auto.elf");
    let gen1_bin_bytes = fs::read(&gen1_bin).expect("read gen1 auto-parser-auto.elf");
    let gen2_bin_bytes = fs::read(&gen2_bin).expect("read gen2 auto-parser-auto.elf");
    let gen3_bin_bytes = fs::read(&gen3_bin).expect("read gen3 auto-parser-auto.elf");
    verify_declared_elf_runtime(&gen1_bin_bytes).expect("gen1 auto-parser-auto ELF64 audit");
    verify_declared_elf_runtime(&gen2_bin_bytes).expect("gen2 auto-parser-auto ELF64 audit");
    verify_declared_elf_runtime(&gen3_bin_bytes).expect("gen3 auto-parser-auto ELF64 audit");
    assert_eq!(
        gen2_bin_bytes, gen3_bin_bytes,
        "Gen2 vs Gen3 direct-AAC auto-parser-auto.elf must have 0-byte diff"
    );
    assert_eq!(
        sha256_hex(&gen3_bin_bytes),
        fe.gen3.generator_exe_sha256,
        "gen3 generator binary SHA-256 drift"
    );

    // Live 1-byte grammar tamper test using prebuilt Gen3 direct-AAC generator binary (< 2s).
    let tmp = scratch("m7-c1-tamper");
    let offset = fe.tamper_control.mutated_offset as usize;
    let mut mutated = grammar_src.as_bytes().to_vec();
    mutated[offset] = if mutated[offset] == b'z' {
        b'a'
    } else {
        mutated[offset] + 1
    };
    let mutated_str = String::from_utf8(mutated).expect("valid UTF-8");
    let req_path = tmp.join("tampered-req.txt");
    let out_path = tmp.join("tampered-out.txt");
    fs::write(
        &req_path,
        format!("PROFILE:aac\n---GRAMMAR---\n{mutated_str}"),
    )
    .unwrap();
    let out = Command::new(&gen3_bin)
        .env_clear()
        .env("A2X_RT_BUDGET", "1073741824")
        .env("APA_MODE", "emit")
        .env("APA_INPUT", &req_path)
        .env("APA_OUTPUT", &out_path)
        .output()
        .expect("run prebuilt gen3 generator on tampered grammar");
    assert!(out.status.success(), "gen3 generator exited non-zero");
    let stdout = fs::read_to_string(&out_path).expect("read tampered generator output");
    let live_tamper_digest = if stdout.starts_with("ERR ") {
        format!("ERR:{}", stdout.trim())
    } else {
        let mut mods = BTreeMap::new();
        let mut cur: Option<String> = None;
        let mut body = String::new();
        for line in stdout.split_inclusive('\n') {
            if let Some(rest) = line.strip_prefix("=== MODULE ") {
                cur = Some(
                    rest.trim_end_matches('\n')
                        .strip_suffix(" ===")
                        .unwrap()
                        .to_owned(),
                );
                body.clear();
            } else if let Some(rest) = line.strip_prefix("=== END MODULE ") {
                let name = rest.trim_end_matches('\n').strip_suffix(" ===").unwrap();
                assert_eq!(cur.take().as_deref(), Some(name));
                mods.insert(name.to_owned(), sha256_hex(body.as_bytes()));
                body.clear();
            } else if cur.is_some() {
                body.push_str(line);
            }
        }
        canonical_map_sha256(&mods)
    };
    assert_ne!(
        live_tamper_digest, fe.gen3.combined_emitted_sha256,
        "1-byte grammar mutation MUST alter emitted digest or fail closed"
    );
    assert_eq!(
        live_tamper_digest, fe.tamper_control.tamper_digest,
        "live 1-byte tamper digest must match receipt"
    );
    let _ = fs::remove_dir_all(tmp);
}

#[test]
fn v03_three_gen_cl_752_row_by_row_zero_diff_and_amp_1338_receipts() {
    let (root, receipt) = prepared_m7_c1_root();
    let parity_path = root.join("three-gen-cl-parity.json");
    assert_eq!(
        receipt["outputs"]["three_gen_cl_parity_sha256"],
        sha256_file(&parity_path)
    );
    let parity: Value = serde_json::from_slice(&fs::read(parity_path).unwrap()).unwrap();
    assert_eq!(parity["row_diffs"], 0);
    let cl_dir = root.join("cl");
    let manifest_raw =
        fs::read_to_string(cl_dir.join("cl-corpus-manifest.json")).expect("read cl manifest");
    let required = RequiredCorpus::parse_json(&manifest_raw).expect("parse cl manifest");
    assert_eq!(
        required.denominator(),
        752,
        "frozen CL denominator must be 752"
    );

    // Match the current full Boot + compiler subject used by aac-cert.
    let mut expected_cs = BTreeMap::new();
    for (kind, modules) in [
        ("boot", ace_aac_gen1_conformance::gen1_modules()),
        ("compile", ace_aac_gen1_conformance::gen1_compile_modules()),
    ] {
        for (name, src) in modules {
            assert!(expected_cs
                .insert(format!("{kind}/{name}"), sha256_hex(src.as_bytes()))
                .is_none());
        }
    }
    assert!(!expected_cs.is_empty());
    let mut per_gen_rows: Vec<Vec<Value>> = Vec::new();
    for (gen_label, gen_id, comp_dir) in [
        ("gen1", GenerationId::Gen1, root.join("gen1/release")),
        ("gen2", GenerationId::Gen2, root.join("gen2/compile")),
        ("gen3", GenerationId::Gen3, root.join("gen3/compile")),
    ] {
        let receipt_raw = fs::read_to_string(cl_dir.join(format!("{gen_label}-cl-receipt.json")))
            .expect("read cl receipt");
        let ledger = CorpusLedger::parse_json(&receipt_raw).expect("parse cl ledger");
        let comp_bytes = fs::read(comp_dir.join(COMPILE_EXE)).expect("read compiler");
        let comp_b3 = blake3::hash(&comp_bytes);
        let manifest_b3 = blake3::hash(&fs::read(comp_dir.join(COMPILE_MANIFEST)).unwrap())
            .to_hex()
            .to_string();
        let evaluated = evaluate_corpus_ledger(
            gen_id,
            "CL",
            &ledger,
            comp_b3,
            Some(&manifest_b3),
            &required,
        )
        .unwrap_or_else(|e| panic!("{gen_label} CL ledger invalid: {} {}", e.code, e.detail));
        assert_eq!(evaluated.required_rows, 752);
        assert_eq!(
            evaluated.passed_rows, 647,
            "{gen_label} PASS count mismatch"
        );
        assert_eq!(evaluated.failed_rows, 4, "{gen_label} FAIL count mismatch");
        assert_eq!(
            evaluated.pending_rows, 101,
            "{gen_label} named_gap count mismatch"
        );
        assert_eq!(
            evaluated.error_rows, 0,
            "{gen_label} adapter_error count must be 0"
        );
        assert_eq!(
            evaluated.ignored_rows, 69,
            "{gen_label} no_paired_av_check count mismatch"
        );

        for (kind, suffix) in [("receipt", "receipt.json"), ("rows", "rows.jsonl")] {
            assert_eq!(
                parity[format!("{gen_label}_{kind}_sha256")],
                sha256_file(&cl_dir.join(format!("{gen_label}-cl-{suffix}")))
            );
        }
        let rows = cl::read(&cl_dir, gen_label).unwrap_or_else(|e| panic!("invalid CL: {e}"));
        if gen_label == "gen1" {
            // Alter both representations, preserving all totals and the run phase.
            let mut swapped = rows.clone();
            let pass = rows
                .iter()
                .position(|r| r["status"] == "PASS" && r["phase"] == "run")
                .unwrap();
            let gap = rows
                .iter()
                .position(|r| r["status"] == "named_gap" && r["phase"] == "run")
                .unwrap();
            swapped[pass]["status"] = Value::from("named_gap");
            swapped[gap]["status"] = Value::from("PASS");
            let mut tampered: Value = serde_json::from_str(&receipt_raw).unwrap();
            tampered["rows"] = Value::Array(swapped.clone());
            let err = cl::verify(&tampered, &swapped).unwrap_err();
            assert!(err.contains("ordered CL oracle mismatch"), "{err}");
        }
        per_gen_rows.push(rows);
        let cs_raw = fs::read_to_string(root.join(format!("cert/{gen_label}-cs.json")))
            .expect("read cs receipt");
        let cs_val: Value = serde_json::from_str(&cs_raw).expect("parse cs receipt");
        let cs_rows = cs_val["rows"].as_array().expect("cs rows");
        assert_eq!(cs_val["generation"], gen_label);
        assert_eq!(cs_rows.len(), expected_cs.len());
        let mut missing = expected_cs.clone();
        for row in cs_rows {
            let digest = missing
                .remove(row["case"].as_str().unwrap())
                .expect("duplicate or foreign CS module");
            assert_eq!(row["source_sha256"], digest);
            assert_eq!(row["oracle_sha256"], digest);
            assert_eq!(row["check"], "cs.module");
        }
        assert!(missing.is_empty());
        assert!(
            cs_rows.iter().all(|r| r["status"].as_str() == Some("PASS")),
            "{gen_label} CS must be 100% PASS"
        );
    }

    // Strict 821/821 row-by-row 0-diff parity across Gen1 == Gen2 == Gen3.
    let mut python_gaps = 0usize;
    let mut eval_macros_pass = 0usize;
    for i in 0..821 {
        let (r1, r2, r3) = (
            &per_gen_rows[0][i],
            &per_gen_rows[1][i],
            &per_gen_rows[2][i],
        );
        for field in [
            "case",
            "check",
            "case_file",
            "case_file_sha256",
            "expect",
            "status",
            "phase",
            "code",
            "gap_family",
            "gap_code",
            "owner",
            "channel",
            "source_sha256",
            "oracle_sha256",
        ] {
            assert_eq!(r1[field], r2[field], "row {i} {field}: Gen1 != Gen2");
            assert_eq!(r2[field], r3[field], "row {i} {field}: Gen2 != Gen3");
        }
        if r1["status"].as_str() == Some("named_gap")
            && (r1["gap_code"].as_str() == Some("AC-SCOPE-PYTHON")
                || r1["case_file"]
                    .as_str()
                    .unwrap_or("")
                    .starts_with("python-"))
        {
            python_gaps += 1;
        }
        if r1["case_file"].as_str() == Some("evaluation-macros.case.ad")
            && r1["status"].as_str() == Some("PASS")
        {
            eval_macros_pass += 1;
        }
    }
    assert_eq!(
        python_gaps, 67,
        "expected 67 AC-SCOPE-PYTHON named_gap rows"
    );
    assert_eq!(
        eval_macros_pass, 26,
        "expected 26/26 evaluation-macros AMP PASS rows"
    );

    // Verify AMP (`ace-source-cte` 57/57) and 1338 Memory Safety (21/21).
    assert_eq!(
        receipt["outputs"]["amp_1338_receipt_sha256"],
        sha256_file(&root.join("amp-1338-receipt.json"))
    );
    let amp_raw =
        fs::read_to_string(root.join("amp-1338-receipt.json")).expect("read amp-1338-receipt.json");
    let amp: Value = serde_json::from_str(&amp_raw).expect("parse amp-1338-receipt.json");
    assert_eq!(amp["amp"]["ace_source_cte_passed"].as_u64(), Some(57));
    assert_eq!(amp["amp"]["evaluation_macros_cl_passed"].as_u64(), Some(26));
    assert_eq!(amp["memory_safety_1338"]["ace_av_passed"].as_u64(), Some(8));
    assert_eq!(
        amp["memory_safety_1338"]["ace_native_passed"].as_u64(),
        Some(7)
    );
    assert_eq!(
        amp["memory_safety_1338"]["auto_lang_ace_host_passed"].as_u64(),
        Some(6)
    );
    assert_eq!(amp["memory_safety_1338"]["total_passed"].as_u64(), Some(21));
    for (name, want) in [
        ("spark_requests", 142),
        ("spark_source_rejects", 8),
        ("spark_elf_returns", 133),
        ("spark_observation_rejects", 1),
        ("spark_wide_exits", 1),
    ] {
        assert_eq!(amp["memory_safety_1338"][name], want, "{name}");
    }
}

#[test]
fn v04_aac_cert_parent_gate_and_frontend_generator_tamper_refusals() {
    let (root, _receipt) = prepared_m7_c1_root();
    let aac_cert = root.join("tools/aac-cert");
    assert!(
        aac_cert.is_file(),
        "missing prebuilt {}",
        aac_cert.display()
    );

    let tmp = scratch("m7-c1-cert-controls");
    let run_eval = |manifest: &Path,
                    g1_cl: &Path,
                    g2_cl: &Path,
                    g3_cl: &Path,
                    g3_compile_dir: &Path,
                    fe_receipt: &Path|
     -> (i32, Value) {
        let out = Command::new(&aac_cert)
            .args([
                "evaluate",
                "--target",
                "linux-arm64",
                "--manifest",
                manifest.to_str().unwrap(),
                "--gen1",
                root.join("gen1/release").to_str().unwrap(),
                "--gen1-cl",
                g1_cl.to_str().unwrap(),
                "--gen1-cs",
                root.join("cert/gen1-cs.json").to_str().unwrap(),
                "--gen2-boot",
                root.join("gen2/boot").to_str().unwrap(),
                "--gen2-compile",
                root.join("gen2/compile").to_str().unwrap(),
                "--gen2-cl",
                g2_cl.to_str().unwrap(),
                "--gen2-cs",
                root.join("cert/gen2-cs.json").to_str().unwrap(),
                "--gen3-boot",
                root.join("gen3/boot").to_str().unwrap(),
                "--gen3-compile",
                g3_compile_dir.to_str().unwrap(),
                "--gen3-cl",
                g3_cl.to_str().unwrap(),
                "--gen3-cs",
                root.join("cert/gen3-cs.json").to_str().unwrap(),
                "--frontend-gen-receipt",
                fe_receipt.to_str().unwrap(),
            ])
            .output()
            .expect("spawn prebuilt aac-cert");
        let code = out.status.code().unwrap_or(-1);
        let stdout = String::from_utf8_lossy(&out.stdout);
        let stderr = String::from_utf8_lossy(&out.stderr);
        let val: Value = serde_json::from_str(stdout.trim()).unwrap_or_else(|e| {
            panic!("aac-cert exit={code} non-JSON stdout={stdout:?} stderr={stderr:?}: {e}")
        });
        (code, val)
    };

    let probe_manifest = root.join("cert/probe-manifest.json");
    let p1 = root.join("cert/probe-gen1-cl.json");
    let p2 = root.join("cert/probe-gen2-cl.json");
    let p3 = root.join("cert/probe-gen3-cl.json");
    let g3_dir = root.join("gen3/compile");
    let fe_path = root.join("frontend-gen-receipt.json");

    // 1. Positive control: all-green 3-gen probe CL + CS + ELFs + frontend-gen-receipt => exit 0.
    let (rc, val) = run_eval(&probe_manifest, &p1, &p2, &p3, &g3_dir, &fe_path);
    assert_eq!(rc, 0, "positive control failed: {val}");
    assert_eq!(val["outcome"].as_str(), Some("candidate"));

    // 2. Honest real 752-row CL (647/752) with valid frontend-gen-receipt => exit 3 cert.cl-incomplete.
    let (rc, val) = run_eval(
        &root.join("cl/cl-corpus-manifest.json"),
        &root.join("cl/gen1-cl-receipt.json"),
        &root.join("cl/gen2-cl-receipt.json"),
        &root.join("cl/gen3-cl-receipt.json"),
        &g3_dir,
        &fe_path,
    );
    assert_eq!(rc, 3, "honest 647/752 CL must exit 3: {val}");
    assert_eq!(val["code"].as_str(), Some("cert.cl-incomplete"));
    assert!(
        val["detail"]
            .as_str()
            .unwrap_or("")
            .contains("passed=647/752"),
        "expected passed=647/752 in {val}"
    );

    // 3. Negative control: cross-gen 5-module frontend mismatch => exit 3 cert.frontend-gen-mismatch.
    let fe_base: Value = serde_json::from_str(&fs::read_to_string(&fe_path).unwrap()).unwrap();
    let mut fe_mismatch = fe_base.clone();
    fe_mismatch["gen3"]["emitted_modules"]["aace_gen_parser.at"] = Value::String("ff".repeat(32));
    let fe_mismatch_path = tmp.join("fe-mismatch.json");
    fs::write(&fe_mismatch_path, serde_json::to_vec(&fe_mismatch).unwrap()).unwrap();
    let (rc, val) = run_eval(&probe_manifest, &p1, &p2, &p3, &g3_dir, &fe_mismatch_path);
    assert_eq!(rc, 3);
    assert_eq!(val["code"].as_str(), Some("cert.frontend-gen-mismatch"));

    // 4. Negative control: broken 1-byte tamper control => exit 3 cert.generator-tamper.
    let mut fe_tamper = fe_base.clone();
    fe_tamper["tamper_control"]["tamper_detected"] = Value::Bool(false);
    let fe_tamper_path = tmp.join("fe-tamper.json");
    fs::write(&fe_tamper_path, serde_json::to_vec(&fe_tamper).unwrap()).unwrap();
    let (rc, val) = run_eval(&probe_manifest, &p1, &p2, &p3, &g3_dir, &fe_tamper_path);
    assert_eq!(rc, 3);
    assert_eq!(val["code"].as_str(), Some("cert.generator-tamper"));

    // 5. Negative control: deleted required CL row => exit 3 cert.cl-incomplete.
    let p2_base: Value = serde_json::from_str(&fs::read_to_string(&p2).unwrap()).unwrap();
    let mut p2_del = p2_base.clone();
    p2_del["rows"].as_array_mut().unwrap().pop();
    p2_del["rows_total"] = Value::from(3u64);
    let p2_del_path = tmp.join("p2-del.json");
    fs::write(&p2_del_path, serde_json::to_vec(&p2_del).unwrap()).unwrap();
    let (rc, val) = run_eval(&probe_manifest, &p1, &p2_del_path, &p3, &g3_dir, &fe_path);
    assert_eq!(rc, 3);
    assert_eq!(val["code"].as_str(), Some("cert.cl-incomplete"));

    // 6. Negative control: duplicate CL row => exit 3 cert.duplicate-row.
    let mut p2_dup = p2_base.clone();
    let row0 = p2_dup["rows"][0].clone();
    p2_dup["rows"].as_array_mut().unwrap().push(row0);
    p2_dup["rows_total"] = Value::from(5u64);
    let p2_dup_path = tmp.join("p2-dup.json");
    fs::write(&p2_dup_path, serde_json::to_vec(&p2_dup).unwrap()).unwrap();
    let (rc, val) = run_eval(&probe_manifest, &p1, &p2_dup_path, &p3, &g3_dir, &fe_path);
    assert_eq!(rc, 3);
    assert_eq!(val["code"].as_str(), Some("cert.duplicate-row"));

    // 7. Negative control: tampered oracle_sha256 => exit 3 cert.oracle-mismatch.
    let mut p2_oracle = p2_base.clone();
    p2_oracle["rows"][0]["oracle_sha256"] = Value::String("ee".repeat(32));
    let p2_oracle_path = tmp.join("p2-oracle.json");
    fs::write(&p2_oracle_path, serde_json::to_vec(&p2_oracle).unwrap()).unwrap();
    let (rc, val) = run_eval(
        &probe_manifest,
        &p1,
        &p2_oracle_path,
        &p3,
        &g3_dir,
        &fe_path,
    );
    assert_eq!(rc, 3);
    assert_eq!(val["code"].as_str(), Some("cert.oracle-mismatch"));

    // 8. Negative control: stale cross-gen report (Gen2 CL presented as Gen3) => exit 3 cert.stale-generation-report.
    let (rc, val) = run_eval(&probe_manifest, &p1, &p2, &p2, &g3_dir, &fe_path);
    assert_eq!(rc, 3);
    assert_eq!(val["code"].as_str(), Some("cert.stale-generation-report"));

    // 9. Negative control: 1-byte executable PT_LOAD (.text) tamper on real Gen3 ELF64 compiler => exit 3 cert.determinism-code-diff.
    let g3_tamper_dir = tmp.join("g3-text-tamper");
    fs::create_dir_all(&g3_tamper_dir).unwrap();
    let mut g3_bytes = fs::read(g3_dir.join(COMPILE_EXE)).unwrap();
    let e_phoff = u64::from_le_bytes(g3_bytes[32..40].try_into().unwrap()) as usize;
    let e_phentsize = u16::from_le_bytes(g3_bytes[54..56].try_into().unwrap()) as usize;
    let e_phnum = u16::from_le_bytes(g3_bytes[56..58].try_into().unwrap()) as usize;
    let mut flip_off = None;
    for idx in 0..e_phnum {
        let ph = e_phoff + idx * e_phentsize;
        let p_type = u32::from_le_bytes(g3_bytes[ph..ph + 4].try_into().unwrap());
        let p_flags = u32::from_le_bytes(g3_bytes[ph + 4..ph + 8].try_into().unwrap());
        let p_offset = u64::from_le_bytes(g3_bytes[ph + 8..ph + 16].try_into().unwrap()) as usize;
        let p_filesz = u64::from_le_bytes(g3_bytes[ph + 32..ph + 40].try_into().unwrap()) as usize;
        // PT_LOAD (1) with PF_X (1)
        if p_type == 1 && (p_flags & 1) != 0 && p_filesz > 16 {
            flip_off = Some(p_offset + 8);
            break;
        }
    }
    let flip_off = flip_off.expect("executable PT_LOAD segment");
    g3_bytes[flip_off] ^= 0x01;
    let new_g3_b3 = blake3::hash(&g3_bytes).to_hex().to_string();
    let new_g3_sha = sha256_hex(&g3_bytes);
    fs::write(g3_tamper_dir.join(COMPILE_EXE), &g3_bytes).unwrap();
    fs::copy(
        g3_dir.join(ace_aac_gen1_conformance::BRIDGE_EXE),
        g3_tamper_dir.join(ace_aac_gen1_conformance::BRIDGE_EXE),
    )
    .unwrap();
    fs::copy(
        g3_dir.join(ace_aac_gen1_conformance::TOOLS_MANIFEST),
        g3_tamper_dir.join(ace_aac_gen1_conformance::TOOLS_MANIFEST),
    )
    .unwrap();
    let orig_manifest = fs::read_to_string(g3_dir.join(COMPILE_MANIFEST)).unwrap();
    let mut mlines: Vec<String> = orig_manifest.lines().map(str::to_owned).collect();
    mlines[1] = new_g3_b3.clone();
    let new_manifest = mlines.join("\n");
    fs::write(g3_tamper_dir.join(COMPILE_MANIFEST), &new_manifest).unwrap();
    let new_manifest_b3 = blake3::hash(new_manifest.as_bytes()).to_hex().to_string();
    let mut p3_rebound: Value = serde_json::from_str(&fs::read_to_string(&p3).unwrap()).unwrap();
    p3_rebound["tool_identity"]["compile_manifest_blake3"] = Value::String(new_manifest_b3.clone());
    for row in p3_rebound["rows"].as_array_mut().unwrap() {
        row["evidence"]["compiler_blake3"] = Value::String(new_g3_b3.clone());
    }
    let p3_rebound_path = tmp.join("p3-rebound.json");
    fs::write(&p3_rebound_path, serde_json::to_vec(&p3_rebound).unwrap()).unwrap();
    let mut cs3_rebound: Value =
        serde_json::from_str(&fs::read_to_string(root.join("cert/gen3-cs.json")).unwrap()).unwrap();
    cs3_rebound["tool_identity"]["compile_manifest_blake3"] = Value::String(new_manifest_b3);
    for row in cs3_rebound["rows"].as_array_mut().unwrap() {
        row["evidence"]["compiler_blake3"] = Value::String(new_g3_b3.clone());
    }
    let cs3_rebound_path = tmp.join("cs3-rebound.json");
    fs::write(&cs3_rebound_path, serde_json::to_vec(&cs3_rebound).unwrap()).unwrap();
    let mut fe_rebound = fe_base.clone();
    fe_rebound["gen3"]["compiler_exe_sha256"] = Value::String(new_g3_sha);
    let fe_rebound_path = tmp.join("fe-rebound.json");
    fs::write(&fe_rebound_path, serde_json::to_vec(&fe_rebound).unwrap()).unwrap();
    let out_text = Command::new(&aac_cert)
        .args([
            "evaluate",
            "--target",
            "linux-arm64",
            "--manifest",
            probe_manifest.to_str().unwrap(),
            "--gen1",
            root.join("gen1/release").to_str().unwrap(),
            "--gen1-cl",
            p1.to_str().unwrap(),
            "--gen1-cs",
            root.join("cert/gen1-cs.json").to_str().unwrap(),
            "--gen2-boot",
            root.join("gen2/boot").to_str().unwrap(),
            "--gen2-compile",
            root.join("gen2/compile").to_str().unwrap(),
            "--gen2-cl",
            p2.to_str().unwrap(),
            "--gen2-cs",
            root.join("cert/gen2-cs.json").to_str().unwrap(),
            "--gen3-boot",
            root.join("gen3/boot").to_str().unwrap(),
            "--gen3-compile",
            g3_tamper_dir.to_str().unwrap(),
            "--gen3-cl",
            p3_rebound_path.to_str().unwrap(),
            "--gen3-cs",
            cs3_rebound_path.to_str().unwrap(),
            "--frontend-gen-receipt",
            fe_rebound_path.to_str().unwrap(),
        ])
        .output()
        .expect("run aac-cert on 1B .text tamper");
    assert_eq!(out_text.status.code(), Some(3));
    let val_text: Value = serde_json::from_slice(&out_text.stdout).unwrap();
    assert_eq!(
        val_text["code"].as_str(),
        Some("cert.determinism-code-diff")
    );

    // 10. PLAN-1508 negative control: non-direct-AAC generator impersonation => exit 3 cert.generator-tamper.
    let mut fe_impersonate = fe_base.clone();
    fe_impersonate["gen2"]["generator_build_path"] =
        Value::String("ace-core+a2x-rust+rustc-isolated-per-gen".to_owned());
    let fe_impersonate_path = tmp.join("fe-impersonate.json");
    fs::write(
        &fe_impersonate_path,
        serde_json::to_vec(&fe_impersonate).unwrap(),
    )
    .unwrap();
    let (rc, val) = run_eval(
        &probe_manifest,
        &p1,
        &p2,
        &p3,
        &g3_dir,
        &fe_impersonate_path,
    );
    assert_eq!(rc, 3);
    assert_eq!(val["code"].as_str(), Some("cert.generator-tamper"));

    // 11. PLAN-1508 negative control: smuggled handwritten syntax file in s-project => exit 3 cert.handwritten-syntax-smuggled.
    let g3_smuggle_dir = tmp.join("g3-handwritten-smuggle");
    fs::create_dir_all(g3_smuggle_dir.join("s-project")).unwrap();
    for file in [
        COMPILE_EXE,
        COMPILE_MANIFEST,
        ace_aac_gen1_conformance::BRIDGE_EXE,
        ace_aac_gen1_conformance::TOOLS_MANIFEST,
    ] {
        fs::copy(g3_dir.join(file), g3_smuggle_dir.join(file)).unwrap();
    }
    fs::write(
        g3_smuggle_dir.join("s-project/syntax_parse.at"),
        "pub fn smuggled() int { return 0 }\n",
    )
    .unwrap();
    let (rc, val) = run_eval(&probe_manifest, &p1, &p2, &p3, &g3_smuggle_dir, &fe_path);
    assert_eq!(rc, 3);
    assert_eq!(
        val["code"].as_str(),
        Some("cert.handwritten-syntax-smuggled")
    );

    let _ = fs::remove_dir_all(tmp);
}
