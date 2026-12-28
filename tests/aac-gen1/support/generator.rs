//! Check what gen-next actually published, on first use and on every reopen.
//! No build command lives here: the daily consumer only reads these files.
use ace_aac_gen1_conformance::{
    certification::{
        canonical_map_sha256, DIRECT_AAC_GENERATOR_BUILD_PATH, PURE_AUTO_GENERATOR_FILES,
        SPARK_LINUX_ARM64_TARGET,
    },
    elf::verify_declared_elf_runtime,
    BRIDGE_EXE, COMPILE_EXE, COMPILE_MANIFEST, TOOLS_MANIFEST,
};
use ace_aac_syntax_conformance::m4_profiles::AUTO_PARSER_COMMIT;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{fs, path::Path};

pub const BINDING: &str = "generator-inputs.json";

fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    let meta = fs::symlink_metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if !meta.is_file() {
        return Err(format!("not a regular file: {}", path.display()));
    }
    fs::read(path).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn metadata(label: &str, parent: &Path, dir: &Path, source: &str) -> Result<Value, String> {
    let file = read(&dir.join("generator-build.json"))?;
    let raw: Value =
        serde_json::from_slice(&file).map_err(|e| format!("generator-build.json: {e}"))?;
    let image = read(&dir.join("auto-parser-auto.elf"))?;
    verify_declared_elf_runtime(&image).map_err(|e| format!("{label} generator ELF audit: {e}"))?;
    let abc = read(&dir.join("s.abc"))?;
    if abc.is_empty() {
        return Err("empty generator ABC".into());
    }
    let compiler = read(&parent.join(COMPILE_EXE))?;
    let manifest = read(&parent.join(COMPILE_MANIFEST))?;
    let bridge = read(&parent.join(BRIDGE_EXE))?;
    let tools = read(&parent.join(TOOLS_MANIFEST))?;
    let compiler_b3 = blake3::hash(&compiler).to_hex();
    let bridge_b3 = blake3::hash(&bridge).to_hex();
    let fingerprint = ace_aac_gen1_conformance::compile_fingerprint().to_hex();
    let compile_text = std::str::from_utf8(&manifest).map_err(|e| e.to_string())?;
    let tool_text = std::str::from_utf8(&tools).map_err(|e| e.to_string())?;
    if !compile_text
        .lines()
        .take(2)
        .eq([fingerprint.as_str(), compiler_b3.as_str()])
        || !tool_text
            .lines()
            .take(2)
            .eq(["ace-aac-bridge", bridge_b3.as_str()])
    {
        return Err(format!("{label}: compiler or bridge manifest mismatch"));
    }
    let mut copies = std::collections::BTreeMap::new();
    for name in PURE_AUTO_GENERATOR_FILES {
        copies.insert(
            name.to_owned(),
            sha(&read(&dir.join("apa-project").join(name))?),
        );
    }
    if canonical_map_sha256(&copies) != source {
        return Err(format!(
            "{label}: generator input copies differ from locked sources"
        ));
    }
    let expected = json!({
        "schema":"m8.a2.generator-direct-aac-build/1",
        "build_path":DIRECT_AAC_GENERATOR_BUILD_PATH,
        "target":SPARK_LINUX_ARM64_TARGET,
        "compiler_exe_sha256":sha(&compiler),
        "compiler_exe_blake3":compiler_b3.as_str(),
        "bridge_digest":bridge_b3.as_str(),
        "generator_source_sha256":source,
        "abc_bytes":abc.len(),"abc_sha256":sha(&abc),
        "elf_bytes":image.len(),"elf_sha256":sha(&image),
        "elf_blake3":blake3::hash(&image).to_hex().as_str(),
        "static_elf_audit":true,"rustc_invoked":false,"a2r_invoked":false,"ace_core_invoked":false,
    });
    for (key, value) in expected.as_object().unwrap() {
        if raw.get(key) != Some(value) {
            return Err(format!("{label}: generator-build.json {key} mismatch"));
        }
    }
    // The parent manifest distinguishes Gen2 and Gen3 even at the fixed
    // point. Keep this provenance outside the producer's immutable receipt.
    Ok(json!({
        "schema":"m7.c1.generator-inputs/1", "generation":label,
        "auto_parser_commit":AUTO_PARSER_COMMIT, "generator_source_sha256":source,
        "compile_manifest_sha256":sha(&manifest), "tools_manifest_sha256":sha(&tools),
        "generator_build_sha256":sha(&file), "elf_sha256":expected["elf_sha256"],
    }))
}

pub fn verify(label: &str, parent: &Path, dir: &Path, source: &str) -> Result<String, String> {
    let actual = metadata(label, parent, dir, source)?;
    let saved: Value =
        serde_json::from_slice(&read(&dir.join(BINDING))?).map_err(|e| e.to_string())?;
    if actual != saved {
        return Err(format!("{label}: stale or foreign generator binding"));
    }
    Ok(actual["elf_sha256"].as_str().unwrap().to_owned())
}
