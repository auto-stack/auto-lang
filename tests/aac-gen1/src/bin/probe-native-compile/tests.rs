//! PLAN-1448 regression/controls for the Spark direct AC probe.
//!
//! These are the fast, hermetic controls (closure comparison, capability
//! narrowing, ELF gate and refusal publication). The compiled Gen1 cases
//! (V-02..V-05) consume the ELF produced by `--spark-compile` in the
//! plan-artifacts staging scope and are recorded in §9.

use std::path::PathBuf;

use super::spark;

static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn temp_root(tag: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "aac1448-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let _ = std::fs::remove_dir_all(&root);
    root
}

#[test]
fn closure_comparison_uses_the_same_source_modules_for_a2r_and_direct_ac() {
    let closure = spark::closure_compare();
    assert_eq!(closure["ok"], true, "{closure}");
    assert_eq!(closure["entry"], "app::main");
    let expected_inputs = ace_aac_gen1_conformance::gen1_compile_modules().len() + 1;
    assert_eq!(closure["input_module_count"], expected_inputs);
    assert_eq!(
        closure["a2r"]["module_count"],
        closure["direct_ac"]["module_count"]
    );
    assert!(
        closure["a2r"]["module_count"].as_u64().unwrap_or(0) >= expected_inputs as u64,
        "{closure}"
    );
    assert_eq!(closure["a2r"]["digest"], closure["direct_ac"]["digest"]);
    assert_ne!(closure["a2r"]["digest"], closure["input_module_digest"]);
    assert!(closure["only_a2r"].as_array().unwrap().is_empty());
    assert!(closure["only_direct_ac"].as_array().unwrap().is_empty());
    assert!(closure["content_diff_modules"]
        .as_array()
        .unwrap()
        .is_empty());
    assert!(closure["provider_diff_modules"]
        .as_array()
        .unwrap()
        .is_empty());
    assert!(closure["provider_selection_diff_modules"]
        .as_array()
        .unwrap()
        .is_empty());
}

#[test]
fn requested_caps_defaults_flagged_vector_and_only_narrows() {
    let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    std::env::remove_var("AAC1448_REQUEST_CAPS");
    let default = spark::requested_caps().expect("default caps");
    assert_eq!(default.len(), 12);
    assert!(default.iter().any(|c| c == "platform.file"));
    std::env::set_var(
        "AAC1448_REQUEST_CAPS",
        "platform.mem, platform.file,platform.mem",
    );
    let narrowed = spark::requested_caps().expect("narrowed subset");
    assert_eq!(
        narrowed,
        vec!["platform.mem".to_owned(), "platform.file".to_owned()]
    );
    std::env::set_var("AAC1448_REQUEST_CAPS", "platform.mem,av.aggregates/1");
    let err = spark::requested_caps().expect_err("extra capability must be refused");
    assert!(err.contains("av.aggregates/1"), "{err}");
    std::env::remove_var("AAC1448_REQUEST_CAPS");
}

#[test]
fn elf_gate_requires_little_endian_elf64_aarch64() {
    let mut good = vec![0u8; 64];
    good[..4].copy_from_slice(b"\x7fELF");
    good[4] = 2;
    good[5] = 1;
    good[18..20].copy_from_slice(&183u16.to_le_bytes());
    assert!(spark::is_elf64_aarch64_le(&good));
    let mut x86 = good.clone();
    x86[18..20].copy_from_slice(&62u16.to_le_bytes());
    assert!(!spark::is_elf64_aarch64_le(&x86));
    let mut big = good.clone();
    big[5] = 2;
    assert!(!spark::is_elf64_aarch64_le(&big));
    assert!(!spark::is_elf64_aarch64_le(&good[..63]));
}

#[test]
fn compile_directory_must_be_absolute_and_new_or_empty() {
    let root = temp_root("dir-gate");
    assert!(spark::is_new_or_empty_dir(std::path::Path::new("relative")).is_err());
    assert!(spark::is_new_or_empty_dir(&root).is_ok());
    assert!(root.is_dir());
    std::fs::write(root.join("occupied"), b"x").unwrap();
    let err = spark::is_new_or_empty_dir(&root).expect_err("non-empty must be refused");
    assert!(err.contains("new or empty"), "{err}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn missing_runtime_is_refused_without_a_success_record() {
    let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let saved = std::env::var_os("ACE_AAC_COLLECTIONS_LIB");
    std::env::remove_var("ACE_AAC_COLLECTIONS_LIB");
    let root = temp_root("missing-runtime");
    let code = std::panic::catch_unwind(|| spark::run(root.clone()));
    match saved {
        Some(value) => std::env::set_var("ACE_AAC_COLLECTIONS_LIB", value),
        None => std::env::remove_var("ACE_AAC_COLLECTIONS_LIB"),
    }
    let code = code.expect("probe must not panic on missing runtime");
    assert_eq!(code, 1);
    assert!(!root.join("direct-ac-record.json").exists());
    assert!(!root.join("aac-gen1-direct.elf").exists());
    let failure: serde_json::Value = serde_json::from_slice(
        &std::fs::read(root.join("direct-ac-failure.json")).expect("failure record"),
    )
    .expect("failure json");
    assert_eq!(failure["status"], "refused");
    assert_eq!(failure["failure_stage"], "runtime");
    assert_eq!(failure["code"], "runtime.env");
    let _ = std::fs::remove_dir_all(&root);
}
