//! PLAN-1469 (M6): Spark Gen1 explicit compile-only foreign declaration admission
//! and checked ABC verification.
//!
//! Responsibilities & boundaries:
//!   * `prepare --root <providers_dir> --out <approved.json>`: freezes an
//!     out-of-package host approval manifest binding tool/lock/target/ABI,
//!     descriptors, shared objects (`.so`, ELF64 AArch64), static archives
//!     (`.a`, `ar` with ELF64 AArch64 object members), sources/shims/stamps,
//!     exports, and exact `source_declarations_ref()` BLAKE3 authority.
//!   * Daily tests NEVER compile providers or compilers: missing tools,
//!     missing env vars (`M6_PROVIDER_ROOT`, `M6_PROVIDER_APPROVAL`,
//!     `AAC1053_GEN1_DIR`, `ACE_GEN1_MODE`), or missing fresh ABC fail immediately.
//!   * Compile-only: invokes the admitted Gen1 compiler with restricted env
//!     (`AAC1047_FOREIGN_PATH`, `AAC1047_FOREIGN_AUTHORITY`, `AAC1147_CAPS`,
//!     `AAC1147_CAPS_STATED=1`), re-verifies the fresh ABC via
//!     `decode_abc` + `verify_abc_native_foreign`, and checks the MIR oracle.
//!   * NEVER executes user foreign code, NEVER issues an execution permit,
//!     and preserves existing Worker (`gen1.foreign`), Bridge
//!     (`bridge.foreign-domain`), and CT refusals untouched.

#![cfg(all(target_os = "linux", target_arch = "aarch64", target_env = "gnu"))]

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
#[cfg(test)]
use std::process::Command;
use std::process::ExitCode;
#[cfg(test)]
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[cfg(test)]
use ace_aac_gen1_conformance as gen1;
use ace_av::foreign_source::{load_provider_for_native, ForeignSpec, NativeProviderArtifacts};
#[cfg(test)]
use ace_av_core::abc::decode_abc;
#[cfg(test)]
use ace_av_core::abc_verify::{verify_abc, verify_abc_native_foreign};
#[cfg(test)]
use ace_av_core::mir::{MirConst, MirInstr, MirModule, MirType, OwnerScope, SlotId};
#[cfg(test)]
use auto_tool_execution::{run_command_capture, ExitKind, TreeScope};
use serde_json::{json, Value as Json};
use sha2::{Digest, Sha256};

const APPROVAL_SCHEMA: &str = "m6.foreign-approval/1";
const EXPECTED_TARGET: &str = "aarch64-unknown-linux-gnu";
const EXPECTED_ABI: &str = "aapcs64-linux-gnu";
const EXPECTED_CONFIG: &str = "plan1093-spark-gnu";
const FOREIGN_PAGE_LIMIT: usize = 60_000;
const EM_AARCH64: u16 = 183;
const ET_REL: u16 = 1;
const ET_DYN: u16 = 3;

const PROVIDERS: &[(&str, &str)] = &[("rust", "f0_text"), ("c", "parity1093_c")];

fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    format!("{:x}", h.finalize())
}

fn blake3_hex(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

fn canonical_path(path: &Path) -> Result<PathBuf, String> {
    fs::canonicalize(path).map_err(|e| format!("canonicalize {}: {e}", path.display()))
}

fn ensure_outside_root(out: &Path, root: &Path) -> Result<(), String> {
    let root_canon = canonical_path(root)?;
    let out_parent = out
        .parent()
        .ok_or_else(|| format!("approval path has no parent: {}", out.display()))?;
    let out_parent_canon = if out_parent.exists() {
        canonical_path(out_parent)?
    } else {
        out_parent.to_path_buf()
    };
    let candidate = out_parent_canon.join(
        out.file_name()
            .ok_or_else(|| format!("approval path has no filename: {}", out.display()))?,
    );
    if candidate.starts_with(&root_canon) {
        return Err(format!(
            "approval.self-certifying: approval manifest {} must live outside provider root {}",
            candidate.display(),
            root_canon.display()
        ));
    }
    Ok(())
}

fn verify_elf64_aarch64(bytes: &[u8], expected_type: u16, label: &str) -> Result<(), String> {
    if bytes.len() < 24 || &bytes[0..4] != b"\x7fELF" {
        return Err(format!("elf.format: {label} is not an ELF file"));
    }
    if bytes[4] != 2 || bytes[5] != 1 {
        return Err(format!(
            "elf.class: {label} must be ELF64 little-endian (class={}, data={})",
            bytes[4], bytes[5]
        ));
    }
    let e_type = u16::from_le_bytes([bytes[16], bytes[17]]);
    let e_machine = u16::from_le_bytes([bytes[18], bytes[19]]);
    if e_type != expected_type {
        return Err(format!(
            "elf.type: {label} expected e_type={expected_type}, got {e_type}"
        ));
    }
    if e_machine != EM_AARCH64 {
        return Err(format!(
            "elf.machine: {label} expected EM_AARCH64 ({EM_AARCH64}), got {e_machine}"
        ));
    }
    Ok(())
}

/// Inspect a GNU `ar` static archive and verify every ELF object member is
/// ELF64 AArch64 (`ET_REL`, `EM_AARCH64`).
fn verify_aarch64_archive(bytes: &[u8], label: &str) -> Result<usize, String> {
    if bytes.len() < 8 || &bytes[0..8] != b"!<arch>\n" {
        return Err(format!("archive.format: {label} missing !<arch>\\n header"));
    }
    let mut offset = 8usize;
    let mut obj_members = 0usize;
    while offset < bytes.len() {
        if offset + 60 > bytes.len() {
            return Err(format!(
                "archive.truncated: {label} truncated member header at {offset}"
            ));
        }
        let header = &bytes[offset..offset + 60];
        if &header[58..60] != b"`\n" {
            return Err(format!(
                "archive.magic: {label} bad member terminator at {offset}"
            ));
        }
        let name = std::str::from_utf8(&header[0..16])
            .map_err(|_| format!("archive.name: {label} non-utf8 member name at {offset}"))?
            .trim();
        let size_str = std::str::from_utf8(&header[48..58])
            .map_err(|_| format!("archive.size: {label} non-utf8 size at {offset}"))?
            .trim();
        let size: usize = size_str
            .parse()
            .map_err(|e| format!("archive.size: {label} invalid size `{size_str}`: {e}"))?;
        let data_start = offset + 60;
        let data_end = data_start
            .checked_add(size)
            .ok_or_else(|| format!("archive.overflow: {label} member size overflow"))?;
        if data_end > bytes.len() {
            return Err(format!(
                "archive.truncated: {label} member `{name}` extends past EOF"
            ));
        }
        let member = &bytes[data_start..data_end];
        let is_special = name == "/" || name == "//" || name == "/SYM64/";
        if !is_special && member.len() >= 4 && &member[0..4] == b"\x7fELF" {
            verify_elf64_aarch64(member, ET_REL, &format!("{label}({name})"))?;
            obj_members += 1;
        }
        offset = data_end + (size % 2);
    }
    if obj_members == 0 {
        return Err(format!(
            "archive.empty: {label} contains zero ELF object members"
        ));
    }
    Ok(obj_members)
}

fn relative_to(root: &Path, path: &Path) -> Result<String, String> {
    let r = canonical_path(root)?;
    let p = canonical_path(path)?;
    p.strip_prefix(&r)
        .map(|rel| rel.to_string_lossy().replace('\\', "/"))
        .map_err(|_| {
            format!(
                "path.escape: {} is outside provider root {}",
                p.display(),
                r.display()
            )
        })
}

fn find_workspace_lock_sha256() -> String {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let lock = manifest_dir.join("../../Cargo.lock");
    match fs::read(&lock) {
        Ok(bytes) => sha256_hex(&bytes),
        Err(_) => "unavailable".to_string(),
    }
}

fn extract_exports_json(art: &NativeProviderArtifacts) -> Result<Vec<Json>, String> {
    let decls_val = serde_json::to_value(art.admitted.source_declarations_ref())
        .map_err(|e| format!("serialize source declarations: {e}"))?;
    let arr = decls_val
        .as_array()
        .ok_or_else(|| "source declarations must be a JSON array".to_string())?;
    let mut exports = Vec::with_capacity(arr.len());
    for item in arr {
        exports.push(json!({
            "provider": item.get("provider").and_then(|v| v.as_str()).unwrap_or(""),
            "name": item.get("name").and_then(|v| v.as_str()).unwrap_or(""),
            "logical": item.get("logical").and_then(|v| v.as_str()).unwrap_or(""),
            "symbol": item.pointer("/function/symbol").and_then(|v| v.as_str()).unwrap_or(""),
        }));
    }
    if exports.is_empty() {
        return Err("provider exports are empty".into());
    }
    Ok(exports)
}

fn inspect_provider(
    providers_root: &Path,
    kind: &str,
    provider: &str,
) -> Result<(NativeProviderArtifacts, Json), String> {
    let prov_dir = providers_root.join(provider);
    let descriptor_path = prov_dir.join(format!("{provider}.descriptor.json"));
    let descriptor_bytes = fs::read(&descriptor_path).map_err(|e| {
        format!(
            "provider.missing-descriptor: {}: {e}",
            descriptor_path.display()
        )
    })?;
    let descriptor_json: Json = serde_json::from_slice(&descriptor_bytes).map_err(|e| {
        format!(
            "provider.bad-descriptor: {}: {e}",
            descriptor_path.display()
        )
    })?;
    let spec = ForeignSpec {
        kind: kind.to_string(),
        provider: provider.to_string(),
        artifact_root: prov_dir.to_string_lossy().into_owned(),
    };
    let art = load_provider_for_native(&spec).map_err(|diag| {
        format!(
            "provider.native-load: {} ({}): {diag}",
            provider,
            prov_dir.display()
        )
    })?;

    let so_bytes = fs::read(&art.runtime_dll)
        .map_err(|e| format!("provider.missing-so: {}: {e}", art.runtime_dll.display()))?;
    verify_elf64_aarch64(&so_bytes, ET_DYN, &art.runtime_dll.display().to_string())?;

    let a_bytes = fs::read(&art.import_lib).map_err(|e| {
        format!(
            "provider.missing-archive: {}: {e}",
            art.import_lib.display()
        )
    })?;
    let a_members = verify_aarch64_archive(&a_bytes, &art.import_lib.display().to_string())?;

    let decls_bytes = serde_json::to_vec(art.admitted.source_declarations_ref())
        .map_err(|e| format!("provider.decls-serialize: {e}"))?;
    if decls_bytes.len() > FOREIGN_PAGE_LIMIT {
        return Err(format!(
            "provider.decls-oversize: {} bytes exceeds {FOREIGN_PAGE_LIMIT}",
            decls_bytes.len()
        ));
    }

    let source_b64 = descriptor_json
        .get("source_b64")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let source_sha256 = sha256_hex(source_b64.as_bytes());

    let mut shim_or_manifest = BTreeMap::new();
    if let Some(m) = descriptor_json.get("manifest_b64").and_then(|v| v.as_str()) {
        shim_or_manifest.insert("manifest_b64_sha256".to_string(), sha256_hex(m.as_bytes()));
    }
    if let Some(d) = descriptor_json
        .get("provider_digest")
        .and_then(|v| v.as_str())
    {
        shim_or_manifest.insert("provider_digest".to_string(), d.to_string());
    }
    if let Some(r) = descriptor_json
        .get("rustc_identity")
        .and_then(|v| v.as_str())
    {
        shim_or_manifest.insert(
            "rustc_identity_sha256".to_string(),
            sha256_hex(r.as_bytes()),
        );
    }
    if let Some(stamp_name) = descriptor_json.get("stamp").and_then(|v| v.as_str()) {
        let stamp_path = prov_dir.join("out").join(stamp_name);
        if let Ok(sb) = fs::read(&stamp_path) {
            shim_or_manifest.insert("stamp_sha256".to_string(), sha256_hex(&sb));
        }
    }
    let exports = extract_exports_json(&art)?;
    let entry = json!({
        "kind": kind,
        "provider": provider,
        "target": EXPECTED_TARGET,
        "abi": EXPECTED_ABI,
        "descriptor_rel": relative_to(providers_root, &descriptor_path)?,
        "descriptor_sha256": sha256_hex(&descriptor_bytes),
        "shared_object_rel": relative_to(providers_root, &art.runtime_dll)?,
        "shared_object_sha256": sha256_hex(&so_bytes),
        "static_archive_rel": relative_to(providers_root, &art.import_lib)?,
        "static_archive_sha256": sha256_hex(&a_bytes),
        "static_archive_obj_members": a_members,
        "source_b64_sha256": source_sha256,
        "shim_or_manifest": shim_or_manifest,
        "exports": exports,
        "decls_json_sha256": sha256_hex(&decls_bytes),
        "decls_blake3": blake3_hex(&decls_bytes),
        "decls_len": decls_bytes.len(),
    });
    Ok((art, entry))
}

fn cmd_prepare(root: &Path, out: &Path) -> Result<(), String> {
    if !root.is_dir() {
        return Err(format!(
            "prepare.missing-root: provider root does not exist: {}",
            root.display()
        ));
    }
    ensure_outside_root(out, root)?;
    let mut providers_map = serde_json::Map::new();
    for &(kind, provider) in PROVIDERS {
        let (_art, entry) = inspect_provider(root, kind, provider)?;
        providers_map.insert(provider.to_string(), entry);
    }
    let manifest = json!({
        "schema": APPROVAL_SCHEMA,
        "tool": "m6-foreign-admission",
        "mode": "compile-only-approval",
        "config": EXPECTED_CONFIG,
        "target": EXPECTED_TARGET,
        "abi": EXPECTED_ABI,
        "lock_sha256": find_workspace_lock_sha256(),
        "providers": providers_map,
    });
    if let Some(parent) = out.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("prepare.mkdir {}: {e}", parent.display()))?;
    }
    let bytes =
        serde_json::to_vec_pretty(&manifest).map_err(|e| format!("prepare.serialize: {e}"))?;
    let tmp = out.with_extension("json.tmp");
    fs::write(&tmp, &bytes).map_err(|e| format!("prepare.write {}: {e}", tmp.display()))?;
    fs::rename(&tmp, out)
        .map_err(|e| format!("prepare.rename {} -> {}: {e}", tmp.display(), out.display()))?;
    println!(
        "PREPARED {} providers={} sha256={}",
        out.display(),
        PROVIDERS.len(),
        sha256_hex(&bytes)
    );
    Ok(())
}

#[cfg(test)]
#[derive(Debug)]
struct AdmittedHostProvider {
    artifacts: NativeProviderArtifacts,
    decls_bytes: Vec<u8>,
    authority_blake3: String,
    #[allow(dead_code)]
    approval_entry: Json,
}

#[cfg(test)]
fn admit_approved_provider(
    providers_root: &Path,
    approval_path: &Path,
    kind: &str,
    provider: &str,
) -> Result<AdmittedHostProvider, String> {
    if !providers_root.is_dir() {
        return Err(format!(
            "PREPARATION MISSING: provider root {}",
            providers_root.display()
        ));
    }
    if !approval_path.is_file() {
        return Err(format!(
            "PREPARATION MISSING: approval manifest {}",
            approval_path.display()
        ));
    }
    ensure_outside_root(approval_path, providers_root)?;
    let approval_bytes = fs::read(approval_path)
        .map_err(|e| format!("approval.read {}: {e}", approval_path.display()))?;
    let approval: Json = serde_json::from_slice(&approval_bytes)
        .map_err(|e| format!("approval.parse {}: {e}", approval_path.display()))?;
    if approval.get("schema").and_then(|v| v.as_str()) != Some(APPROVAL_SCHEMA) {
        return Err(format!("approval.schema: expected {APPROVAL_SCHEMA}"));
    }
    if approval.get("target").and_then(|v| v.as_str()) != Some(EXPECTED_TARGET) {
        return Err(format!("approval.target: expected {EXPECTED_TARGET}"));
    }
    if approval.get("abi").and_then(|v| v.as_str()) != Some(EXPECTED_ABI) {
        return Err(format!("approval.abi: expected {EXPECTED_ABI}"));
    }
    if approval.get("config").and_then(|v| v.as_str()) != Some(EXPECTED_CONFIG) {
        return Err(format!("approval.config: expected {EXPECTED_CONFIG}"));
    }
    let expected = approval
        .pointer(&format!("/providers/{provider}"))
        .ok_or_else(|| format!("approval.missing-provider: `{provider}` not in manifest"))?;
    if expected.get("kind").and_then(|v| v.as_str()) != Some(kind) {
        return Err(format!(
            "approval.kind-mismatch: `{provider}` expected kind `{kind}`"
        ));
    }

    let (artifacts, actual) = inspect_provider(providers_root, kind, provider)?;

    for field in [
        "kind",
        "provider",
        "target",
        "abi",
        "descriptor_rel",
        "descriptor_sha256",
        "shared_object_rel",
        "shared_object_sha256",
        "static_archive_rel",
        "static_archive_sha256",
        "source_b64_sha256",
        "shim_or_manifest",
        "exports",
        "decls_json_sha256",
        "decls_blake3",
        "decls_len",
    ] {
        if actual.get(field) != expected.get(field) {
            return Err(format!(
                "approval.mismatch.{field}: provider `{provider}` actual={} expected={}",
                actual.get(field).unwrap_or(&Json::Null),
                expected.get(field).unwrap_or(&Json::Null)
            ));
        }
    }

    let decls_bytes = serde_json::to_vec(artifacts.admitted.source_declarations_ref())
        .map_err(|e| format!("provider.decls-serialize: {e}"))?;
    let authority_blake3 = blake3_hex(&decls_bytes);
    if expected.get("decls_blake3").and_then(|v| v.as_str()) != Some(authority_blake3.as_str()) {
        return Err("approval.mismatch.authority: recomputed authority differs".into());
    }
    Ok(AdmittedHostProvider {
        artifacts,
        decls_bytes,
        authority_blake3,
        approval_entry: expected.clone(),
    })
}

#[cfg(test)]
#[derive(Debug)]
struct CompileOutcome {
    report: String,
    abc_bytes: Option<Vec<u8>>,
}

#[cfg(test)]
fn fresh_scratch_dir(tag: &str) -> Result<PathBuf, String> {
    let base = env::var_os("AUTO_PLAN_ARTIFACTS")
        .map(PathBuf::from)
        .unwrap_or_else(|| env::temp_dir().join("m6-foreign-admission"));
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let dir = base
        .join("tmp")
        .join(format!("m6fa-{tag}-{}-{nonce}", std::process::id()));
    fs::create_dir_all(&dir).map_err(|e| format!("scratch.mkdir {}: {e}", dir.display()))?;
    Ok(dir)
}

#[cfg(test)]
#[allow(clippy::too_many_arguments)]
fn invoke_gen1_compile_only(
    compiler_exe: &Path,
    work: &Path,
    source_text: &str,
    caps: Option<&[&str]>,
    decls_bytes: &[u8],
    authority_hex: &str,
    preseed_stale_abc: Option<&[u8]>,
) -> Result<CompileOutcome, String> {
    let input_path = work.join("main.at");
    let decls_path = work.join("foreign-decls.json");
    let output_path = work.join("report.txt");
    let abc_path = work.join("closure.abc");
    let globals_path = work.join("globals.txt");

    fs::write(&input_path, source_text)
        .map_err(|e| format!("compile.write-src {}: {e}", input_path.display()))?;
    fs::write(&decls_path, decls_bytes)
        .map_err(|e| format!("compile.write-decls {}: {e}", decls_path.display()))?;

    let stale_marker_digest = if let Some(stale) = preseed_stale_abc {
        fs::write(&abc_path, stale)
            .map_err(|e| format!("compile.preseed-abc {}: {e}", abc_path.display()))?;
        Some(blake3_hex(stale))
    } else {
        let _ = fs::remove_file(&abc_path);
        None
    };
    let _ = fs::remove_file(&output_path);
    let _ = fs::remove_file(&globals_path);

    const COMPILE_WORK_FLOOR: u64 = 1 << 27;
    const COMPILE_WORK_PER_BYTE: u64 = 1 << 17;
    const COMPILE_STEP_FLOOR: u64 = 8_000_000;
    const COMPILE_STEPS_PER_BYTE: u64 = 512;
    let admitted_bytes = source_text.len() as u64;
    let compile_work = COMPILE_WORK_FLOOR.max(admitted_bytes.saturating_mul(COMPILE_WORK_PER_BYTE));
    let compile_steps =
        COMPILE_STEP_FLOOR.max(admitted_bytes.saturating_mul(COMPILE_STEPS_PER_BYTE));

    let mut cmd = Command::new(compiler_exe);
    cmd.env_clear()
        .current_dir(work)
        .env("A2X_RT_BUDGET", compile_work.to_string())
        .env("AAC1047_STEPS", compile_steps.to_string())
        .env("AAC1047_OUTPUT", &output_path)
        .env("AAC1047_TYPED", "1")
        .env("AAC1047_HIR", "mir")
        .env("AAC1055_ABC", &abc_path)
        .env("AAC1055_GLOBALS", &globals_path)
        .env("AAC1047_INPUT", &input_path)
        .env("AAC1047_FOREIGN_PATH", &decls_path)
        .env("AAC1047_FOREIGN_AUTHORITY", authority_hex);
    if let Some(cap_list) = caps {
        cmd.env("AAC1147_CAPS", cap_list.join("\n"))
            .env("AAC1147_CAPS_STATED", "1");
    }

    let run = run_command_capture(
        cmd,
        TreeScope::ProcessTree,
        Some(Duration::from_millis(8000)),
    )
    .map_err(|e| format!("gen1.compile.spawn: {e}"))?;
    if !matches!(run.kind, ExitKind::Success) {
        return Err(format!(
            "gen1.compile.exit: {:?}: {}",
            run.kind,
            String::from_utf8_lossy(run.stderr.as_deref().unwrap_or_default())
        ));
    }

    let report = fs::read_to_string(&output_path)
        .map_err(|e| format!("gen1.compile.no-report {}: {e}", output_path.display()))?;
    let report_is_error = report.trim_start().starts_with("ERROR ");
    let abc_bytes = if abc_path.is_file() {
        let bytes = fs::read(&abc_path)
            .map_err(|e| format!("gen1.compile.read-abc {}: {e}", abc_path.display()))?;
        if report_is_error {
            // A refused compilation must never yield a usable ABC (including a pre-existing stale one).
            if let Some(ref stale) = stale_marker_digest {
                if blake3_hex(&bytes) == *stale {
                    return Ok(CompileOutcome {
                        report,
                        abc_bytes: None,
                    });
                }
            }
            return Err(format!(
                "gen1.compile.unexpected-abc-on-error: report=`{}` wrote {} bytes of ABC",
                report.lines().next().unwrap_or(""),
                bytes.len()
            ));
        }
        if let Some(ref stale) = stale_marker_digest {
            if blake3_hex(&bytes) == *stale {
                return Err("gen1.compile.stale-abc: compiler did not write a fresh ABC".into());
            }
        }
        Some(bytes)
    } else {
        None
    };
    Ok(CompileOutcome { report, abc_bytes })
}

#[cfg(test)]
fn schema_for_profile(profile: &str) -> Result<&'static str, String> {
    match profile {
        ace_av_core::contract::AV_PROFILE => Ok(ace_av_core::contract::MIR_SCHEMA),
        ace_av_core::contract::AV_DATA_PROFILE => Ok(ace_av_core::contract::MIR_DATA_SCHEMA),
        ace_av_core::contract::AV_OWNED_PROFILE => Ok(ace_av_core::contract::MIR_OWNED_SCHEMA),
        ace_av_core::contract::AV_COLLECTIONS_PROFILE => {
            Ok(ace_av_core::contract::MIR_COLLECTIONS_SCHEMA)
        }
        ace_av_core::contract::AV_CLOSURES_PROFILE => {
            Ok(ace_av_core::contract::MIR_CLOSURES_SCHEMA)
        }
        other => Err(format!("abc.unknown-profile: {other}")),
    }
}

#[cfg(test)]
fn verify_abc_with_host_authority(
    abc_bytes: &[u8],
    artifacts: &NativeProviderArtifacts,
    expected_module: &str,
    schema_override: Option<&str>,
) -> Result<ace_av_core::CheckedMir, String> {
    let decoded = decode_abc(abc_bytes).map_err(|e| format!("abc.decode: {e:?}"))?;
    let schema = match schema_override {
        Some(s) => s.to_string(),
        None => schema_for_profile(&decoded.module.profile)?.to_string(),
    };
    let owner = OwnerScope {
        schema,
        module: expected_module.to_string(),
    };
    verify_abc_native_foreign(decoded, &owner, &artifacts.admitted)
        .map_err(|e| format!("abc.verify-native-foreign: {e:?}"))
}

#[cfg(test)]
#[derive(Debug, PartialEq, Eq)]
struct ForeignCallOracle {
    call_count: usize,
    provider: String,
    name: String,
    symbol: String,
    arg_str_bytes: Vec<Vec<u8>>,
    main_params_empty: bool,
    main_ret_is_i32: bool,
    capabilities: Vec<String>,
}

/// Trace a SlotId back through Const / Copy / View / Move instructions to
/// extract literal string bytes passed into the ForeignCall.
#[cfg(test)]
fn trace_str_const(module: &MirModule, instrs: &[MirInstr], slot: SlotId) -> Option<Vec<u8>> {
    let mut cur = slot;
    for instr in instrs.iter().rev() {
        match instr {
            MirInstr::Const { dst, value } if *dst == cur => {
                if let Some(MirConst::Str(bytes)) = module.consts.get(*value as usize) {
                    return Some(bytes.to_vec());
                }
                return None;
            }
            MirInstr::Copy { dst, src }
            | MirInstr::Move { dst, src }
            | MirInstr::View { dst, src }
            | MirInstr::Clone { dst, src }
                if *dst == cur =>
            {
                cur = *src;
            }
            _ => {}
        }
    }
    None
}

#[cfg(test)]
fn inspect_checked_foreign_mir(module: &MirModule) -> Result<ForeignCallOracle, String> {
    let main_fn = module
        .funcs
        .get(module.entry as usize)
        .ok_or_else(|| "mir.missing-entry".to_string())?;
    let (main_params_empty, main_ret_is_i32) = match module.sig_of(main_fn.sig) {
        Some(sig) => (
            sig.params.is_empty(),
            matches!(module.types.get(sig.result as usize), Some(MirType::I32)),
        ),
        None => (false, false),
    };

    let mut calls = Vec::new();
    for block in &main_fn.blocks {
        for (idx, instr) in block.instrs.iter().enumerate() {
            if let MirInstr::ForeignCall {
                declaration, args, ..
            } = instr
            {
                let mut arg_bytes = Vec::new();
                for &arg_slot in args {
                    if let Some(b) = trace_str_const(module, &block.instrs[..idx], arg_slot) {
                        arg_bytes.push(b);
                    }
                }
                calls.push((
                    declaration.provider.clone(),
                    declaration.name.clone(),
                    declaration.function.symbol.clone(),
                    arg_bytes,
                ));
            }
        }
    }
    if calls.is_empty() {
        return Err("mir.no-foreign-call: verified MIR contains 0 ForeignCall instructions".into());
    }
    let (provider, name, symbol, arg_str_bytes) = calls[0].clone();
    Ok(ForeignCallOracle {
        call_count: calls.len(),
        provider,
        name,
        symbol,
        arg_str_bytes,
        main_params_empty,
        main_ret_is_i32,
        capabilities: module.capabilities.clone(),
    })
}

fn usage() {
    eprintln!(
        "usage:\n  m6-foreign-admission prepare --root <providers_dir> --out <approved.json>"
    );
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        usage();
        return ExitCode::from(2);
    }
    match args[0].as_str() {
        "prepare" => {
            let mut root: Option<PathBuf> = None;
            let mut out: Option<PathBuf> = None;
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--root" if i + 1 < args.len() => {
                        root = Some(PathBuf::from(&args[i + 1]));
                        i += 2;
                    }
                    "--out" if i + 1 < args.len() => {
                        out = Some(PathBuf::from(&args[i + 1]));
                        i += 2;
                    }
                    other => {
                        eprintln!("unknown argument: {other}");
                        usage();
                        return ExitCode::from(2);
                    }
                }
            }
            let (Some(root), Some(out)) = (root, out) else {
                usage();
                return ExitCode::from(2);
            };
            match cmd_prepare(&root, &out) {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("ERROR {e}");
                    ExitCode::from(1)
                }
            }
        }
        other => {
            eprintln!("unknown subcommand: {other}");
            usage();
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestEnv {
        provider_root: PathBuf,
        approval_path: PathBuf,
        gen1_dir: PathBuf,
        gen1_mode: gen1::Gen1Mode,
        compiler_exe: PathBuf,
    }

    fn require_test_env() -> TestEnv {
        let provider_root = PathBuf::from(
            env::var_os("M6_PROVIDER_ROOT")
                .expect("PREPARATION MISSING: set M6_PROVIDER_ROOT to prepared providers dir"),
        );
        let approval_path = PathBuf::from(
            env::var_os("M6_PROVIDER_APPROVAL")
                .expect("PREPARATION MISSING: set M6_PROVIDER_APPROVAL to approved.json"),
        );
        let gen1_dir = PathBuf::from(
            env::var_os("AAC1053_GEN1_DIR")
                .expect("PREPARATION MISSING: set AAC1053_GEN1_DIR to prepared Gen1 dir"),
        );
        let mode_str = env::var("ACE_GEN1_MODE")
            .expect("PREPARATION MISSING: set ACE_GEN1_MODE=debug|release");
        let gen1_mode = gen1::Gen1Mode::parse(mode_str.trim()).expect("invalid ACE_GEN1_MODE");
        let compiler_exe = gen1::admit_compile_from_with_mode(&gen1_dir, Some(gen1_mode))
            .expect("admit Gen1 compiler for current mode");
        TestEnv {
            provider_root,
            approval_path,
            gen1_dir,
            gen1_mode,
            compiler_exe,
        }
    }

    fn copy_dir_recursive(src: &Path, dst: &Path) {
        fs::create_dir_all(dst).unwrap();
        for entry in fs::read_dir(src).unwrap() {
            let entry = entry.unwrap();
            let ty = entry.file_type().unwrap();
            let target = dst.join(entry.file_name());
            if ty.is_dir() {
                copy_dir_recursive(&entry.path(), &target);
            } else if ty.is_file() {
                fs::copy(entry.path(), target).unwrap();
            }
        }
    }

    fn sibling_compiler(env: &TestEnv) -> Option<(gen1::Gen1Mode, PathBuf)> {
        let sibling_mode = match env.gen1_mode {
            gen1::Gen1Mode::Debug => gen1::Gen1Mode::Release,
            gen1::Gen1Mode::Release => gen1::Gen1Mode::Debug,
        };
        let sibling_dir = env.gen1_dir.parent()?.join(sibling_mode.as_str());
        if !sibling_dir.join(gen1::COMPILE_MANIFEST).is_file() {
            return None;
        }
        let exe = gen1::admit_compile_from_with_mode(&sibling_dir, Some(sibling_mode))
            .expect("admit sibling Gen1 compiler");
        Some((sibling_mode, exe))
    }

    /// Build a minimal syntactically valid `ar` archive containing an ELF64
    /// relocatable object with the wrong `e_machine` (x86-64 = 62).
    fn wrong_machine_archive() -> Vec<u8> {
        let mut elf = vec![0u8; 64];
        elf[0..4].copy_from_slice(b"\x7fELF");
        elf[4] = 2; // ELF64
        elf[5] = 1; // little-endian
        elf[6] = 1; // EV_CURRENT
        elf[16..18].copy_from_slice(&ET_REL.to_le_bytes());
        elf[18..20].copy_from_slice(&62u16.to_le_bytes()); // EM_X86_64
        let mut ar = b"!<arch>\n".to_vec();
        let hdr = format!(
            "{:<16}{:<12}{:<6}{:<6}{:<8}{:<10}`\n",
            "wrong.o/",
            "0",
            "0",
            "0",
            "100644",
            elf.len()
        );
        assert_eq!(hdr.len(), 60);
        ar.extend_from_slice(hdr.as_bytes());
        ar.extend_from_slice(&elf);
        ar
    }

    #[test]
    fn v01_approval_reopen_and_tamper_refusals() {
        let tenv = require_test_env();
        // 1. Clean reopen succeeds for both Rust and C providers.
        let rust_p =
            admit_approved_provider(&tenv.provider_root, &tenv.approval_path, "rust", "f0_text")
                .expect("reopen approved f0_text");
        assert!(rust_p.decls_bytes.len() <= FOREIGN_PAGE_LIMIT);
        let c_p = admit_approved_provider(
            &tenv.provider_root,
            &tenv.approval_path,
            "c",
            "parity1093_c",
        )
        .expect("reopen approved parity1093_c");
        assert!(c_p.decls_bytes.len() <= FOREIGN_PAGE_LIMIT);

        // 2. Wrong Gen1 mode against current prepared dir is rejected.
        let other_mode = match tenv.gen1_mode {
            gen1::Gen1Mode::Debug => gen1::Gen1Mode::Release,
            gen1::Gen1Mode::Release => gen1::Gen1Mode::Debug,
        };
        let mode_err = gen1::admit_compile_from_with_mode(&tenv.gen1_dir, Some(other_mode))
            .expect_err("wrong Gen1 mode must be rejected");
        assert!(
            mode_err.contains("mode") || mode_err.contains(other_mode.as_str()),
            "unexpected mode error: {mode_err}"
        );

        let scratch = fresh_scratch_dir("v01-tamper").unwrap();
        let copy_root = scratch.join("providers");
        copy_dir_recursive(&tenv.provider_root, &copy_root);

        // 3. Self-certifying approval manifest inside provider root is refused.
        let inside_approval = copy_root.join("self-approved.json");
        fs::copy(&tenv.approval_path, &inside_approval).unwrap();
        let err = admit_approved_provider(&copy_root, &inside_approval, "rust", "f0_text")
            .expect_err("self-certifying approval inside root must fail");
        assert!(err.contains("approval.self-certifying"), "{err}");
        fs::remove_file(&inside_approval).unwrap();

        // 4. Tamper static archive `.a` with wrong ELF machine (x86-64).
        let c_archive = copy_root.join("parity1093_c/libparity1093_c.a");
        let orig_c_archive = fs::read(&c_archive).unwrap();
        fs::write(&c_archive, wrong_machine_archive()).unwrap();
        let err = admit_approved_provider(&copy_root, &tenv.approval_path, "c", "parity1093_c")
            .expect_err("wrong-machine static archive must be rejected");
        assert!(err.contains("elf.machine"), "{err}");
        // Also tamper with valid AArch64 archive bytes (appending padding) -> caught by approval SHA-256.
        let mut padded_ar = orig_c_archive.clone();
        padded_ar.extend_from_slice(b"  ");
        fs::write(&c_archive, &padded_ar).unwrap();
        let err = admit_approved_provider(&copy_root, &tenv.approval_path, "c", "parity1093_c")
            .expect_err("modified static archive must be rejected");
        assert!(
            err.contains("static_archive_sha256") || err.contains("archive.truncated"),
            "{err}"
        );
        fs::write(&c_archive, &orig_c_archive).unwrap();

        // 5. Replace `.so` AND update local descriptor `artifact_sha256` together:
        //    even though local descriptor now matches the tampered `.so`, the
        //    external approval manifest MUST still intercept it!
        let c_so = copy_root.join("parity1093_c/libparity1093_c.so");
        let c_desc = copy_root.join("parity1093_c/parity1093_c.descriptor.json");
        let orig_so = fs::read(&c_so).unwrap();
        let orig_desc = fs::read(&c_desc).unwrap();
        let mut tampered_so = orig_so.clone();
        tampered_so.extend_from_slice(b"\0tampered");
        fs::write(&c_so, &tampered_so).unwrap();
        let mut desc_json: Json = serde_json::from_slice(&orig_desc).unwrap();
        desc_json["artifact_sha256"] = json!(sha256_hex(&tampered_so));
        fs::write(&c_desc, serde_json::to_vec_pretty(&desc_json).unwrap()).unwrap();
        let err = admit_approved_provider(&copy_root, &tenv.approval_path, "c", "parity1093_c")
            .expect_err(
                "same-name .so + rewritten local descriptor must be caught by external approval",
            );
        assert!(
            err.contains("approval.mismatch.descriptor_sha256")
                || err.contains("approval.mismatch.shared_object_sha256"),
            "{err}"
        );
        fs::write(&c_so, &orig_so).unwrap();
        fs::write(&c_desc, &orig_desc).unwrap();

        // 6. Wrong target in approval manifest is rejected.
        let bad_approval = scratch.join("bad-target-approved.json");
        let mut bad_json: Json =
            serde_json::from_slice(&fs::read(&tenv.approval_path).unwrap()).unwrap();
        bad_json["target"] = json!("x86_64-unknown-linux-gnu");
        fs::write(&bad_approval, serde_json::to_vec_pretty(&bad_json).unwrap()).unwrap();
        let err = admit_approved_provider(&copy_root, &bad_approval, "rust", "f0_text")
            .expect_err("wrong target in approval manifest must fail");
        assert!(err.contains("approval.target"), "{err}");

        // 7. Reopen restored copy succeeds.
        admit_approved_provider(&copy_root, &tenv.approval_path, "c", "parity1093_c")
            .expect("restored copy must succeed");
        let _ = fs::remove_dir_all(&scratch);
    }

    #[test]
    fn v02_gen1_rust_text_byte_len_and_empty_abc_oracle() {
        let tenv = require_test_env();
        let provider =
            admit_approved_provider(&tenv.provider_root, &tenv.approval_path, "rust", "f0_text")
                .expect("admit f0_text");
        let caps = &["foreign.scalar", "foreign.resource"];
        let sibling = sibling_compiler(&tenv);

        let cases: &[(&str, &str, &[u8])] = &[
            (
                "rust-length-not-strlen",
                "use.rs f0_text\nfn main() int { return text_byte_len(\"A中😀\\0\") }\n",
                b"A\xe4\xb8\xad\xf0\x9f\x98\x80\x00", // 9 bytes including trailing NUL
            ),
            (
                "rust-empty-value",
                "use.rs f0_text\nfn main() int { return text_byte_len(\"\") }\n",
                b"", // 0 bytes
            ),
        ];

        for &(tag, src, expected_arg_bytes) in cases {
            let work = fresh_scratch_dir(tag).unwrap();
            let out = invoke_gen1_compile_only(
                &tenv.compiler_exe,
                &work,
                src,
                Some(caps),
                &provider.decls_bytes,
                &provider.authority_blake3,
                None,
            )
            .unwrap_or_else(|e| panic!("{tag}: {e}"));
            assert!(
                !out.report.trim_start().starts_with("ERROR "),
                "{tag} unexpectedly diagnosed: {}",
                out.report
            );
            let abc = out
                .abc_bytes
                .as_ref()
                .unwrap_or_else(|| panic!("{tag}: Gen1 produced no ABC"));
            let checked =
                verify_abc_with_host_authority(abc, &provider.artifacts, "app.main", None)
                    .unwrap_or_else(|e| panic!("{tag} native verify failed: {e}"));
            let oracle = inspect_checked_foreign_mir(checked.module())
                .unwrap_or_else(|e| panic!("{tag} MIR oracle failed: {e}"));
            assert_eq!(oracle.call_count, 1, "{tag}: expected 1 foreign call");
            assert_eq!(oracle.provider, "f0_text", "{tag}: provider mismatch");
            assert_eq!(oracle.name, "text_byte_len", "{tag}: fn name mismatch");
            assert_eq!(
                oracle.arg_str_bytes,
                vec![expected_arg_bytes.to_vec()],
                "{tag}: literal bytes must match exact UTF-8 + NUL"
            );
            assert!(oracle.main_params_empty, "{tag}: main must take 0 params");
            assert!(oracle.main_ret_is_i32, "{tag}: main ret must be i32");
            assert!(
                oracle.capabilities.iter().any(|c| c == "foreign.scalar"),
                "{tag}: missing foreign.scalar in ABC capabilities: {:?}",
                oracle.capabilities
            );

            // Cross-mode parity: debug and release Gen1 produce byte-identical checked ABC.
            if let Some((sib_mode, ref sib_exe)) = sibling {
                let sib_work = fresh_scratch_dir(&format!("{tag}-sib")).unwrap();
                let sib_out = invoke_gen1_compile_only(
                    sib_exe,
                    &sib_work,
                    src,
                    Some(caps),
                    &provider.decls_bytes,
                    &provider.authority_blake3,
                    None,
                )
                .unwrap_or_else(|e| panic!("{tag} sibling {sib_mode:?}: {e}"));
                let sib_abc = sib_out
                    .abc_bytes
                    .as_ref()
                    .expect("sibling Gen1 produced no ABC");
                assert_eq!(
                    sha256_hex(abc),
                    sha256_hex(sib_abc),
                    "{tag}: debug vs release ABC SHA-256 diverged"
                );
                let _ = fs::remove_dir_all(&sib_work);
            }
            let _ = fs::remove_dir_all(&work);
        }
    }

    #[test]
    fn v02_gen1_explicit_c_library_abc_oracle() {
        let tenv = require_test_env();
        let provider = admit_approved_provider(
            &tenv.provider_root,
            &tenv.approval_path,
            "c",
            "parity1093_c",
        )
        .expect("admit parity1093_c");
        let caps = &["foreign.scalar", "foreign.resource"];
        let src = "use.c parity1093_c\nfn main() int { return c_strlen(\"hello\") }\n";

        let work = fresh_scratch_dir("c-explicit").unwrap();
        let out = invoke_gen1_compile_only(
            &tenv.compiler_exe,
            &work,
            src,
            Some(caps),
            &provider.decls_bytes,
            &provider.authority_blake3,
            None,
        )
        .expect("compile explicit C library case");
        assert!(
            !out.report.trim_start().starts_with("ERROR "),
            "unexpected C report: {}",
            out.report
        );
        let abc = out.abc_bytes.as_ref().expect("C case produced no ABC");
        let checked = verify_abc_with_host_authority(abc, &provider.artifacts, "app.main", None)
            .expect("verify C ABC against host authority");
        let oracle = inspect_checked_foreign_mir(checked.module()).expect("C MIR oracle");
        assert_eq!(oracle.call_count, 1);
        assert_eq!(oracle.provider, "parity1093_c");
        assert_eq!(oracle.name, "c_strlen");
        assert_eq!(oracle.arg_str_bytes, vec![b"hello".to_vec()]);
        assert!(oracle.main_params_empty);
        assert!(oracle.main_ret_is_i32);
        assert!(oracle.capabilities.iter().any(|c| c == "foreign.scalar"));

        if let Some((sib_mode, ref sib_exe)) = sibling_compiler(&tenv) {
            let sib_work = fresh_scratch_dir("c-explicit-sib").unwrap();
            let sib_out = invoke_gen1_compile_only(
                sib_exe,
                &sib_work,
                src,
                Some(caps),
                &provider.decls_bytes,
                &provider.authority_blake3,
                None,
            )
            .unwrap_or_else(|e| panic!("C sibling {sib_mode:?}: {e}"));
            let sib_abc = sib_out.abc_bytes.as_ref().expect("sibling C ABC");
            assert_eq!(
                sha256_hex(abc),
                sha256_hex(sib_abc),
                "C case: debug vs release ABC SHA-256 diverged"
            );
            let _ = fs::remove_dir_all(&sib_work);
        }
        let _ = fs::remove_dir_all(&work);
    }

    #[test]
    fn v03_missing_capability_and_bare_c_header_refusals() {
        let tenv = require_test_env();
        let rust_p =
            admit_approved_provider(&tenv.provider_root, &tenv.approval_path, "rust", "f0_text")
                .expect("admit f0_text");
        let c_p = admit_approved_provider(
            &tenv.provider_root,
            &tenv.approval_path,
            "c",
            "parity1093_c",
        )
        .expect("admit parity1093_c");

        // 1. av.parity.1093.rust-missing-capability
        let work1 = fresh_scratch_dir("v03-nocap").unwrap();
        let stale = b"STALE_ABC_SENTINEL_1469";
        let out1 = invoke_gen1_compile_only(
            &tenv.compiler_exe,
            &work1,
            "use.rs f0_text\nfn main() int { return text_byte_len(\"hi\") }\n",
            Some(&["console.stdout", "console.stderr"]), // omits foreign.scalar
            &rust_p.decls_bytes,
            &rust_p.authority_blake3,
            Some(stale),
        )
        .expect("missing-cap compile invocation");
        assert!(
            out1.report.starts_with("ERROR source.foreign-capability "),
            "expected source.foreign-capability, got: {}",
            out1.report
        );
        assert!(
            out1.abc_bytes.is_none(),
            "stale ABC must never be returned on capability refusal"
        );
        let _ = fs::remove_dir_all(&work1);

        // 2. av.parity.1093.c-header-spelling-rejected
        let work2 = fresh_scratch_dir("v03-bare-header").unwrap();
        let out2 = invoke_gen1_compile_only(
            &tenv.compiler_exe,
            &work2,
            "use.c <string.h>\nfn main() int { return c_strlen(\"hello\") }\n",
            Some(&["foreign.scalar", "foreign.resource"]),
            &c_p.decls_bytes,
            &c_p.authority_blake3,
            Some(stale),
        )
        .expect("bare-header compile invocation");
        assert!(
            out2.report.starts_with("ERROR source.use-rs.provider "),
            "expected source.use-rs.provider, got: {}",
            out2.report
        );
        assert!(
            out2.abc_bytes.is_none(),
            "stale ABC must never be returned on provider refusal"
        );
        let _ = fs::remove_dir_all(&work2);
    }

    #[test]
    fn v03_authority_tamper_page_limit_native_reverify_and_recovery() {
        let tenv = require_test_env();
        let rust_p =
            admit_approved_provider(&tenv.provider_root, &tenv.approval_path, "rust", "f0_text")
                .expect("admit f0_text");
        let c_p = admit_approved_provider(
            &tenv.provider_root,
            &tenv.approval_path,
            "c",
            "parity1093_c",
        )
        .expect("admit parity1093_c");
        let caps = &["foreign.scalar", "foreign.resource"];
        let rust_src = "use.rs f0_text\nfn main() int { return text_byte_len(\"A中😀\\0\") }\n";

        // 1. Bad authority digest -> Gen1 refuses at foreign.authority, 0 ABC.
        let w_bad_auth = fresh_scratch_dir("v03-bad-auth").unwrap();
        let bad_auth = "0".repeat(64);
        let r_bad_auth = invoke_gen1_compile_only(
            &tenv.compiler_exe,
            &w_bad_auth,
            rust_src,
            Some(caps),
            &rust_p.decls_bytes,
            &bad_auth,
            None,
        )
        .expect("bad-authority invocation");
        assert!(
            r_bad_auth.report.starts_with("ERROR foreign.authority"),
            "expected foreign.authority, got: {}",
            r_bad_auth.report
        );
        assert!(r_bad_auth.abc_bytes.is_none());
        let _ = fs::remove_dir_all(&w_bad_auth);

        // 2. Oversized declaration page (> 60,000 bytes) with matching BLAKE3 -> refused.
        let w_big = fresh_scratch_dir("v03-oversize").unwrap();
        let mut big_page = rust_p.decls_bytes.clone();
        big_page.resize(FOREIGN_PAGE_LIMIT + 128, b' ');
        let big_auth = blake3_hex(&big_page);
        let r_big = invoke_gen1_compile_only(
            &tenv.compiler_exe,
            &w_big,
            rust_src,
            Some(caps),
            &big_page,
            &big_auth,
            None,
        )
        .expect("oversize page invocation");
        assert!(
            r_big.report.starts_with("ERROR foreign.authority"),
            "expected foreign.authority for >60000B page, got: {}",
            r_big.report
        );
        assert!(r_big.abc_bytes.is_none());
        let _ = fs::remove_dir_all(&w_big);

        // 3. Recovery: valid input after refusals compiles cleanly and produces fresh ABC.
        let w_ok = fresh_scratch_dir("v03-recover").unwrap();
        let r_ok = invoke_gen1_compile_only(
            &tenv.compiler_exe,
            &w_ok,
            rust_src,
            Some(caps),
            &rust_p.decls_bytes,
            &rust_p.authority_blake3,
            Some(b"STALE_BEFORE_RECOVERY"),
        )
        .expect("recovery compile");
        assert!(
            !r_ok.report.trim_start().starts_with("ERROR "),
            "{}",
            r_ok.report
        );
        let fresh_abc = r_ok
            .abc_bytes
            .as_ref()
            .expect("recovery must produce fresh ABC");
        assert_ne!(fresh_abc.as_slice(), b"STALE_BEFORE_RECOVERY");

        // 4. Native re-verification rejects:
        //    (a) wrong provider authority (parity1093_c for f0_text ABC),
        //    (b) same-shape declaration swap (forged symbol with valid BLAKE3 compiled -> refused at native verify),
        //    (c) wrong owner scope (empty module or wrong schema),
        //    (d) unpermitted verify_abc (no ForeignAdmission).
        let wrong_provider =
            verify_abc_with_host_authority(fresh_abc, &c_p.artifacts, "app.main", None)
                .expect_err("f0_text ABC must be rejected against parity1093_c authority");
        assert!(
            wrong_provider.contains("foreign.unauthorized"),
            "{wrong_provider}"
        );

        let wrong_owner_schema = verify_abc_with_host_authority(
            fresh_abc,
            &rust_p.artifacts,
            "app.main",
            Some("auto.mir.wrong-owner/99"),
        )
        .expect_err("mismatched OwnerScope.schema must be rejected");
        assert!(
            wrong_owner_schema.contains("abc.verify-native-foreign"),
            "{wrong_owner_schema}"
        );

        // Mutating the foreign declaration owner (`provider`) in a decoded ABC
        // must be rejected by verify_abc_native_foreign.
        let mut wrong_decl_owner = decode_abc(fresh_abc).expect("decode fresh ABC");
        for f in &mut wrong_decl_owner.module.funcs {
            for b in &mut f.blocks {
                for i in &mut b.instrs {
                    if let MirInstr::ForeignCall { declaration, .. } = i {
                        declaration.provider = "impostor_owner".to_string();
                    }
                }
            }
        }
        let wrong_decl_schema = schema_for_profile(&wrong_decl_owner.module.profile).unwrap();
        let wrong_decl_res = verify_abc_native_foreign(
            wrong_decl_owner,
            &OwnerScope {
                schema: wrong_decl_schema.to_string(),
                module: "app.main".to_string(),
            },
            &rust_p.artifacts.admitted,
        )
        .expect_err("mutated foreign declaration owner must be rejected");
        assert!(
            format!("{wrong_decl_res:?}").contains("foreign.unauthorized"),
            "{wrong_decl_res:?}"
        );

        let decoded_unpermitted = decode_abc(fresh_abc).expect("decode fresh ABC");
        let unpermitted_schema = schema_for_profile(&decoded_unpermitted.module.profile).unwrap();
        let unpermitted = verify_abc(
            decoded_unpermitted,
            &OwnerScope {
                schema: unpermitted_schema.to_string(),
                module: "app.main".to_string(),
            },
        )
        .expect_err("foreign ABC without native foreign admission must be rejected");
        assert!(
            format!("{unpermitted:?}").contains("foreign.unsupported"),
            "{unpermitted:?}"
        );

        // Same-shape forged declaration: swap exported symbol name (with matching
        // logical/pure effect) and valid BLAKE3 so Gen1 compiles a well-formed ABC,
        // then real host authority MUST reject it at verify_abc_native_foreign!
        let mut forged_decls: Json = serde_json::from_slice(&rust_p.decls_bytes).unwrap();
        for item in forged_decls.as_array_mut().unwrap() {
            if item.get("name").and_then(|v| v.as_str()) == Some("text_byte_len") {
                item["logical"] = json!("rust/f0_text/f0_text_byte_len_swapped_v1");
                item["function"]["symbol"] = json!("f0_text_byte_len_swapped_v1");
                item["effects"] = json!(["checked", "pure:f0_text_byte_len_swapped_v1"]);
            }
        }
        let forged_bytes = serde_json::to_vec(&forged_decls).unwrap();
        let forged_auth = blake3_hex(&forged_bytes);
        let w_forged = fresh_scratch_dir("v03-same-shape-swap").unwrap();
        let r_forged = invoke_gen1_compile_only(
            &tenv.compiler_exe,
            &w_forged,
            rust_src,
            Some(caps),
            &forged_bytes,
            &forged_auth,
            None,
        )
        .expect("compile same-shape forged decl");
        if let Some(forged_abc) = r_forged.abc_bytes.as_ref() {
            let err =
                verify_abc_with_host_authority(forged_abc, &rust_p.artifacts, "app.main", None)
                    .expect_err(
                        "same-shape swapped declaration ABC must be rejected by host authority",
                    );
            assert!(err.contains("foreign.unauthorized"), "{err}");
        }
        let _ = fs::remove_dir_all(&w_forged);

        // Verified with matching authority succeeds.
        let checked =
            verify_abc_with_host_authority(fresh_abc, &rust_p.artifacts, "app.main", None)
                .expect("matching authority must succeed");
        let oracle = inspect_checked_foreign_mir(checked.module()).expect("recovered MIR oracle");
        assert_eq!(oracle.call_count, 1);
        assert_eq!(oracle.name, "text_byte_len");
        let _ = fs::remove_dir_all(&w_ok);
    }
}
