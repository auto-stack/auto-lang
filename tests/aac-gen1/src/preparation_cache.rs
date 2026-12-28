//! PLAN-1447: preparation cache and publishing for the Gen1 compile entry.
//!
//! Three independent lifecycles are kept apart:
//! * the Gen0 preparer/identity inputs are bound into the final compiler key;
//! * the rustc incremental directory is isolated by tool, target, codegen
//!   options and dedicated tree, so compatible source edits may reuse it
//!   while the key still changes and forces re-emission/recompilation;
//! * the final compiler is matched by the complete input key, and tools
//!   (worker/bridge) are validated and republished independently per round.
//!
//! Every round writes a fresh consumer directory (atomic rename from a
//! sibling staging directory). Cache entries are immutable once published;
//! a forced cold rebuild replaces an entry only after the replacement is
//! complete, while holding the per-key coordination lock.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const CACHE_FORMAT: &str = "gen1-prep-cache/2";
pub const LEGACY_CACHE_FORMAT: &str = "gen1-prep-cache/1";
pub const COMPILE_MANIFEST_FORMAT: &str = "gen1-compile-manifest/3";
pub const LEGACY_COMPILE_MANIFEST_FORMAT: &str = "gen1-compile-manifest/2";
pub const PURPOSE_GEN1_COMPILE_ENTRY: &str = "gen1-compile-entry";
pub const PURPOSE_BASELINE_A2R: &str = "baseline-a2r-comparison";
/// PLAN-1447 historical purpose retained for legacy manifest tests.
pub const PURPOSE_A2R_COMPILE_ENTRY: &str = "a2r-compile-entry";
pub const BACKEND_A2R: &str = "a2r";
pub const BACKEND_DIRECT_AC: &str = "direct-ac";
pub const MODE_DEBUG: &str = "debug";
pub const MODE_RELEASE: &str = "release";
pub const MODE_BASELINE_A2R: &str = "baseline-a2r";
pub const COMPILE_PATH_A2R: &str = "a2r";
pub const COMPILE_PATH_DIRECT_AC: &str = "direct-ac";
pub const CODEGEN_BACKEND_RUSTC_LLVM: &str = "rustc-llvm";
pub const CODEGEN_BACKEND_CRANELIFT: &str = "cranelift";
pub const FRONTEND_SEMANTIC_DRIVER: &str = "semantic-driver/1";
pub const FRONTEND_MODE_GENERATED: &str = "generated-auto-av";
pub const IMPLEMENTATION_AACE: &str = "aace";
pub const PRODUCT_IMPLEMENTATION_AXIS: &str = "independent-m5-ace-impl";
pub const BRIDGE_KIND: &str = "ace-aac-bridge";
pub const WORKER_KIND: &str = "gen1-worker";
pub const BRIDGE_PROTOCOL: &str = "aq01/ar01";
pub const WORKER_PROTOCOL: &str = "gen1worker/1";
pub const RECEIPT_FILE: &str = "preparation.receipt.json";
pub const CACHE_COMPILER_FILE: &str = "compiler.exe";
pub const CACHE_MANIFEST_FILE: &str = "compile.manifest";
pub const CACHE_RECEIPT_FILE: &str = "receipt.json";
const LOCK_WAIT_LIMIT: Duration = Duration::from_secs(600);
const STALE_LOCK_AGE: Duration = Duration::from_secs(1800);

static UNIQUE: AtomicU64 = AtomicU64::new(0);

fn unique_tag() -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!(
        "{}-{}-{}",
        std::process::id(),
        now,
        UNIQUE.fetch_add(1, Ordering::Relaxed)
    )
}

fn unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

// ---------------------------------------------------------------------------
// Identity key
// ---------------------------------------------------------------------------

fn key_field(hasher: &mut blake3::Hasher, label: &str, value: &[u8]) {
    hasher.update(&(label.len() as u64).to_le_bytes());
    hasher.update(label.as_bytes());
    hasher.update(&(value.len() as u64).to_le_bytes());
    hasher.update(value);
}

/// Complete identity of the Gen1 compile entry build. Deliberately excludes
/// per-round output locations (preparation directory, generated/store paths,
/// incremental directory path, cache root) which do not affect semantics.
#[derive(Clone, Debug)]
pub struct KeyInputs {
    pub native_config: Option<serde_json::Value>,
    pub purpose: String,
    pub backend: String,
    pub mode: String,
    pub compile_path: String,
    pub codegen_backend: String,
    pub target: String,
    pub abi: String,
    pub frontend: String,
    pub frontend_mode: String,
    pub handwritten_syntax_files: usize,
    pub implementation: String,
    pub execution_target: String,
    pub provider: String,
    pub owner: String,
    pub budget: String,
    pub quota: u64,
    pub modules: Vec<(String, String)>,
    pub driver: String,
    pub stdlib: Vec<(String, String)>,
    pub lockfile: String,
    pub preparer_digest: String,
    pub compiler_fingerprint: String,
    pub a2r_schema: String,
    pub rust_provider: String,
    pub rust_print_version: String,
    pub rustc_identity: String,
    pub rustc_digest: String,
    pub rustc_args: Vec<String>,
    pub linker_identity: String,
    pub runtime_identity: String,
    pub format_version: String,
}

impl KeyInputs {
    pub fn key(&self) -> String {
        let mut h = blake3::Hasher::new();
        let mut prefix = "";
        if let Some(native) = &self.native_config {
            prefix = if native["experiment"] == true {
                "exp1-"
            } else {
                "ac1-"
            };
            key_field(&mut h, "domain", prefix.as_bytes());
            key_field(
                &mut h,
                "native_config",
                crate::native_identity::digest(native).as_bytes(),
            );
        }
        key_field(&mut h, "domain", b"aac-gen1-compiler-key/2");
        key_field(&mut h, "format_version", self.format_version.as_bytes());
        key_field(&mut h, "purpose", self.purpose.as_bytes());
        key_field(&mut h, "backend", self.backend.as_bytes());
        key_field(&mut h, "mode", self.mode.as_bytes());
        key_field(&mut h, "compile_path", self.compile_path.as_bytes());
        key_field(&mut h, "codegen_backend", self.codegen_backend.as_bytes());
        key_field(&mut h, "target", self.target.as_bytes());
        key_field(&mut h, "abi", self.abi.as_bytes());
        key_field(&mut h, "frontend", self.frontend.as_bytes());
        key_field(&mut h, "frontend_mode", self.frontend_mode.as_bytes());
        key_field(
            &mut h,
            "handwritten_syntax_files",
            &(self.handwritten_syntax_files as u64).to_le_bytes(),
        );
        key_field(&mut h, "implementation", self.implementation.as_bytes());
        key_field(&mut h, "execution_target", self.execution_target.as_bytes());
        key_field(&mut h, "provider", self.provider.as_bytes());
        key_field(&mut h, "owner", self.owner.as_bytes());
        key_field(&mut h, "budget", self.budget.as_bytes());
        key_field(&mut h, "quota", self.quota.to_le_bytes().as_slice());
        key_field(
            &mut h,
            "module_count",
            &(self.modules.len() as u64).to_le_bytes(),
        );
        for (name, source) in &self.modules {
            key_field(&mut h, "module_name", name.as_bytes());
            key_field(&mut h, "module_source", source.as_bytes());
        }
        key_field(&mut h, "driver", self.driver.as_bytes());
        key_field(
            &mut h,
            "stdlib_count",
            &(self.stdlib.len() as u64).to_le_bytes(),
        );
        for (name, source) in &self.stdlib {
            key_field(&mut h, "stdlib_name", name.as_bytes());
            key_field(&mut h, "stdlib_source", source.as_bytes());
        }
        key_field(&mut h, "lockfile", self.lockfile.as_bytes());
        key_field(&mut h, "preparer_digest", self.preparer_digest.as_bytes());
        key_field(
            &mut h,
            "compiler_fingerprint",
            self.compiler_fingerprint.as_bytes(),
        );
        key_field(&mut h, "a2r_schema", self.a2r_schema.as_bytes());
        key_field(&mut h, "rust_provider", self.rust_provider.as_bytes());
        key_field(
            &mut h,
            "rust_print_version",
            self.rust_print_version.as_bytes(),
        );
        key_field(&mut h, "rustc_identity", self.rustc_identity.as_bytes());
        key_field(&mut h, "rustc_digest", self.rustc_digest.as_bytes());
        let normalized = normalize_rustc_args(&self.rustc_args);
        key_field(
            &mut h,
            "rustc_args_count",
            &(normalized.len() as u64).to_le_bytes(),
        );
        for arg in &normalized {
            key_field(&mut h, "rustc_arg", arg.as_bytes());
        }
        key_field(&mut h, "linker_identity", self.linker_identity.as_bytes());
        key_field(&mut h, "runtime_identity", self.runtime_identity.as_bytes());
        format!("{prefix}{}", h.finalize().to_hex())
    }
}

/// Strip output-location-only arguments before hashing/matching effective
/// code generation options. An isolated incremental directory belongs to one
/// tree/tool and is represented by its own isolation key, not by its path.
pub fn normalize_rustc_args(args: &[String]) -> Vec<String> {
    let mut out = Vec::with_capacity(args.len());
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        if arg == "-C" && i + 1 < args.len() && args[i + 1].starts_with("incremental=") {
            i += 2;
            continue;
        }
        if let Some(rest) = arg.strip_prefix("-C") {
            if rest.starts_with("incremental=") {
                i += 1;
                continue;
            }
        }
        if arg.starts_with("--incremental=") {
            i += 1;
            continue;
        }
        out.push(arg.clone());
        i += 1;
    }
    out
}

/// Isolation key for a rustc incremental directory: tool identity, ABI/target,
/// effective codegen options and the dedicated source tree. Source edits do
/// not change this key, so a compatible edit keeps using the same directory.
pub fn incremental_key(
    tool_identity: &str,
    target: &str,
    codegen_args: &[String],
    tree_identity: &str,
) -> String {
    let mut h = blake3::Hasher::new();
    key_field(&mut h, "domain", b"aac-gen1-incremental-key/1");
    key_field(&mut h, "tool_identity", tool_identity.as_bytes());
    key_field(&mut h, "target", target.as_bytes());
    let normalized = normalize_rustc_args(codegen_args);
    key_field(
        &mut h,
        "codegen_count",
        &(normalized.len() as u64).to_le_bytes(),
    );
    for arg in &normalized {
        key_field(&mut h, "codegen_arg", arg.as_bytes());
    }
    key_field(&mut h, "tree_identity", tree_identity.as_bytes());
    h.finalize().to_hex().to_string()
}

// ---------------------------------------------------------------------------
// Host image validation
// ---------------------------------------------------------------------------

fn read_u16(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([bytes[at], bytes[at + 1]])
}

fn read_u32(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

fn read_u64(bytes: &[u8], at: usize) -> u64 {
    u64::from_le_bytes([
        bytes[at],
        bytes[at + 1],
        bytes[at + 2],
        bytes[at + 3],
        bytes[at + 4],
        bytes[at + 5],
        bytes[at + 6],
        bytes[at + 7],
    ])
}

/// Validate a complete ARM64 Linux ELF64 executable image: identity, ELF
/// header, program headers, load segments and section table bounds. Rejects
/// wrong architecture, empty/truncated files and headers whose tables extend
/// past the file.
pub fn validate_arm64_linux_elf(bytes: &[u8]) -> Result<(), String> {
    if bytes.len() < 64 {
        return Err("truncated ELF header".into());
    }
    if &bytes[..7] != b"\x7fELF\x02\x01\x01" {
        return Err("not an ELF64 little-endian image".into());
    }
    let e_type = read_u16(bytes, 16);
    if !matches!(e_type, 2 | 3) {
        return Err(format!("unexpected ELF type {e_type}"));
    }
    let e_machine = read_u16(bytes, 18);
    if e_machine != 183 {
        return Err(format!("expected ARM64 (e_machine=183), found {e_machine}"));
    }
    if read_u32(bytes, 20) != 1 {
        return Err("unexpected ELF version".into());
    }
    let e_ehsize = read_u16(bytes, 52) as usize;
    if e_ehsize < 64 || e_ehsize > bytes.len() {
        return Err("invalid ELF header size".into());
    }
    let e_phentsize = read_u16(bytes, 54) as usize;
    let e_phnum = read_u16(bytes, 56) as usize;
    let e_phoff = read_u64(bytes, 32) as usize;
    if e_phnum == 0 {
        return Err("ELF has no program headers".into());
    }
    if e_phentsize < 56 {
        return Err("invalid program header entry size".into());
    }
    let ph_end = e_phoff
        .checked_add(e_phentsize.saturating_mul(e_phnum))
        .ok_or("program header table overflow")?;
    if e_phoff < 64 || ph_end > bytes.len() {
        return Err("program header table extends past file".into());
    }
    let mut load_seen = false;
    for i in 0..e_phnum {
        let off = e_phoff + i * e_phentsize;
        let p_type = read_u32(bytes, off);
        if p_type == 1 {
            let p_offset = read_u64(bytes, off + 8);
            let p_filesz = read_u64(bytes, off + 32);
            let end = p_offset
                .checked_add(p_filesz)
                .ok_or("program segment overflow")?;
            if end > bytes.len() as u64 {
                return Err("load segment extends past file".into());
            }
            if p_filesz > 0 {
                load_seen = true;
            }
        }
    }
    if !load_seen {
        return Err("ELF has no non-empty load segment".into());
    }
    let e_shoff = read_u64(bytes, 40) as usize;
    let e_shentsize = read_u16(bytes, 58) as usize;
    let e_shnum = read_u16(bytes, 60) as usize;
    if e_shnum > 0 {
        if e_shentsize < 64 {
            return Err("invalid section header entry size".into());
        }
        let sh_end = e_shoff
            .checked_add(e_shentsize.saturating_mul(e_shnum))
            .ok_or("section header table overflow")?;
        if e_shoff == 0 || sh_end > bytes.len() {
            return Err("section header table extends past file".into());
        }
        for i in 0..e_shnum {
            let off = e_shoff + i * e_shentsize;
            let sh_type = read_u32(bytes, off + 4);
            if sh_type == 8 {
                continue; // SHT_NOBITS occupies no file bytes
            }
            let sh_offset = read_u64(bytes, off + 24);
            let sh_size = read_u64(bytes, off + 32);
            let end = sh_offset.checked_add(sh_size).ok_or("section overflow")?;
            if end > bytes.len() as u64 {
                return Err("section extends past file".into());
            }
        }
    }
    Ok(())
}

/// Host image check: Spark requires a complete ARM64 Linux ELF host tool;
/// other hosts retain the prior digest-only behavior.
pub fn validate_host_image(bytes: &[u8]) -> Result<(), String> {
    if crate::SPARK {
        validate_arm64_linux_elf(bytes)
            .map_err(|err| format!("expected an ARM64 Linux ELF host executable: {err}"))
    } else if crate::WINDOWS_MSVC {
        crate::pe::verify_amd64_executable(bytes)
    } else {
        Ok(())
    }
}

pub fn host_tool_digest(bytes: &[u8]) -> Result<blake3::Hash, String> {
    validate_host_image(bytes)?;
    Ok(blake3::hash(bytes))
}

// ---------------------------------------------------------------------------
// Manifest parsing and rendering
// ---------------------------------------------------------------------------

/// Contract for a preparation mode: `(compile_path, codegen_backend, backend)`.
pub fn mode_contract(mode: &str) -> Option<(&'static str, &'static str, &'static str)> {
    match mode {
        MODE_DEBUG => Some((
            COMPILE_PATH_DIRECT_AC,
            CODEGEN_BACKEND_CRANELIFT,
            BACKEND_DIRECT_AC,
        )),
        MODE_RELEASE => Some((COMPILE_PATH_A2R, CODEGEN_BACKEND_RUSTC_LLVM, BACKEND_A2R)),
        MODE_BASELINE_A2R => Some((COMPILE_PATH_A2R, CODEGEN_BACKEND_RUSTC_LLVM, BACKEND_A2R)),
        _ => None,
    }
}

pub fn is_public_mode(mode: &str) -> bool {
    matches!(mode, MODE_DEBUG | MODE_RELEASE)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompileManifest {
    pub native_id: Option<String>,
    pub native_proof: Option<String>,
    pub fingerprint: String,
    pub digest: String,
    pub runtime_identity: String,
    pub tool_identity: String,
    pub rustc_args: Vec<String>,
    pub key: Option<String>,
    pub purpose: Option<String>,
    pub backend: Option<String>,
    pub mode: Option<String>,
    pub compile_path: Option<String>,
    pub codegen_backend: Option<String>,
    pub target: Option<String>,
    pub abi: Option<String>,
    pub frontend: Option<String>,
    pub frontend_mode: Option<String>,
    pub handwritten_syntax_files: Option<usize>,
    pub implementation: Option<String>,
    pub execution_target: Option<String>,
    pub format: Option<String>,
    pub linker_identity: Option<String>,
    pub rustc_identity_digest: Option<String>,
}

#[derive(Clone, Debug)]
pub struct CompileManifestFields<'a> {
    pub fingerprint: &'a str,
    pub digest: &'a str,
    pub runtime_identity: &'a str,
    pub tool_identity: &'a str,
    pub actual_rustc_args: &'a [String],
    pub key: &'a str,
    pub purpose: &'a str,
    pub backend: &'a str,
    pub mode: &'a str,
    pub compile_path: &'a str,
    pub codegen_backend: &'a str,
    pub target: &'a str,
    pub abi: &'a str,
    pub frontend: &'a str,
    pub frontend_mode: &'a str,
    pub handwritten_syntax_files: usize,
    pub implementation: &'a str,
    pub execution_target: &'a str,
    pub format: &'a str,
    pub linker_identity: &'a str,
    pub rustc_identity_digest: &'a str,
}

pub fn render_compile_manifest(f: &CompileManifestFields<'_>) -> String {
    let args_json = serde_json::to_string(f.actual_rustc_args).unwrap_or_else(|_| "[]".into());
    format!(
        "{fingerprint}\n{digest}\n{runtime_identity}\n{tool_identity}\nrustc_args={args_joined}\nkey={key}\npurpose={purpose}\nbackend={backend}\nmode={mode}\ncompile_path={compile_path}\ncodegen_backend={codegen_backend}\ntarget={target}\nabi={abi}\nfrontend={frontend}\nfrontend_mode={frontend_mode}\nhandwritten_syntax_files={handwritten_syntax_files}\nimplementation={implementation}\nexecution_target={execution_target}\nformat={format}\nlinker_identity={linker_identity}\nrustc_identity_digest={rustc_identity_digest}\nrustc_args_json={args_json}\n",
        fingerprint = f.fingerprint,
        digest = f.digest,
        runtime_identity = f.runtime_identity,
        tool_identity = f.tool_identity.trim_end(),
        args_joined = f.actual_rustc_args.join(" "),
        key = f.key,
        purpose = f.purpose,
        backend = f.backend,
        mode = f.mode,
        compile_path = f.compile_path,
        codegen_backend = f.codegen_backend,
        target = f.target,
        abi = f.abi,
        frontend = f.frontend,
        frontend_mode = f.frontend_mode,
        handwritten_syntax_files = f.handwritten_syntax_files,
        implementation = f.implementation,
        execution_target = f.execution_target,
        format = f.format,
        linker_identity = f.linker_identity,
        rustc_identity_digest = f.rustc_identity_digest,
        args_json = args_json,
    )
}

pub fn parse_compile_manifest(text: &str) -> Result<CompileManifest, String> {
    let lines: Vec<&str> = text.lines().collect();
    if lines.len() < 2 {
        return Err("compile manifest has fewer than two lines".into());
    }
    // Historical readers consumed only the fingerprint and executable digest
    // lines; keep accepting that two-line prefix. Cache entries and mode-aware
    // consumers additionally require the v3 fields.
    if lines.len() < 4 {
        return Ok(CompileManifest {
            native_id: None,
            native_proof: None,
            fingerprint: lines[0].to_owned(),
            digest: lines[1].to_owned(),
            runtime_identity: lines.get(2).copied().unwrap_or("").to_owned(),
            tool_identity: String::new(),
            rustc_args: Vec::new(),
            key: None,
            purpose: None,
            backend: None,
            mode: None,
            compile_path: None,
            codegen_backend: None,
            target: None,
            abi: None,
            frontend: None,
            frontend_mode: None,
            handwritten_syntax_files: None,
            implementation: None,
            execution_target: None,
            format: None,
            linker_identity: None,
            rustc_identity_digest: None,
        });
    }
    let args_idx = lines[3..]
        .iter()
        .position(|line| line.starts_with("rustc_args="))
        .map(|i| i + 3)
        .ok_or("compile manifest is missing rustc_args")?;
    let tool_identity = lines[3..args_idx].join("\n");
    let mut manifest = CompileManifest {
        native_id: None,
        native_proof: None,
        fingerprint: lines[0].to_owned(),
        digest: lines[1].to_owned(),
        runtime_identity: lines[2].to_owned(),
        tool_identity,
        rustc_args: lines[args_idx]
            .strip_prefix("rustc_args=")
            .unwrap_or("")
            .split_whitespace()
            .map(str::to_owned)
            .collect(),
        key: None,
        purpose: None,
        backend: None,
        mode: None,
        compile_path: None,
        codegen_backend: None,
        target: None,
        abi: None,
        frontend: None,
        frontend_mode: None,
        handwritten_syntax_files: None,
        implementation: None,
        execution_target: None,
        format: None,
        linker_identity: None,
        rustc_identity_digest: None,
    };
    let mut seen = std::collections::HashSet::new();
    for line in &lines[args_idx + 1..] {
        let (field, value) = line
            .split_once('=')
            .ok_or("malformed compile manifest field")?;
        if !seen.insert(field) {
            return Err(format!("duplicate compile manifest field {field}"));
        }
        match field {
            "native_id" => manifest.native_id = Some(value.to_owned()),
            "native_proof" => manifest.native_proof = Some(value.to_owned()),
            "key" => manifest.key = Some(value.to_owned()),
            "purpose" => manifest.purpose = Some(value.to_owned()),
            "backend" => manifest.backend = Some(value.to_owned()),
            "mode" => manifest.mode = Some(value.to_owned()),
            "compile_path" => manifest.compile_path = Some(value.to_owned()),
            "codegen_backend" => manifest.codegen_backend = Some(value.to_owned()),
            "target" => manifest.target = Some(value.to_owned()),
            "abi" => manifest.abi = Some(value.to_owned()),
            "frontend" => manifest.frontend = Some(value.to_owned()),
            "frontend_mode" => manifest.frontend_mode = Some(value.to_owned()),
            "handwritten_syntax_files" => {
                let parsed: usize = value
                    .parse()
                    .map_err(|err| format!("compile manifest handwritten_syntax_files: {err}"))?;
                manifest.handwritten_syntax_files = Some(parsed);
            }
            "implementation" => manifest.implementation = Some(value.to_owned()),
            "execution_target" => manifest.execution_target = Some(value.to_owned()),
            "format" => manifest.format = Some(value.to_owned()),
            "linker_identity" => manifest.linker_identity = Some(value.to_owned()),
            "rustc_identity_digest" => manifest.rustc_identity_digest = Some(value.to_owned()),
            "rustc_args_json" => {
                let parsed: Vec<String> = serde_json::from_str(value)
                    .map_err(|err| format!("compile manifest rustc_args_json: {err}"))?;
                manifest.rustc_args = parsed;
            }
            _ => return Err(format!("unknown compile manifest field {field}")),
        }
    }
    if seen.contains("rustc_args_json")
        && lines[args_idx].strip_prefix("rustc_args=")
            != Some(manifest.rustc_args.join(" ").as_str())
    {
        return Err("rustc_args does not match rustc_args_json".into());
    }
    let experiment = manifest.format.as_deref() == Some(crate::native_identity::EXP_FORMAT);
    let key = manifest.key.as_deref().unwrap_or_default();
    let native = key.starts_with("ac1-") || key.starts_with("exp1-");
    if experiment != key.starts_with("exp1-")
        || experiment != manifest.fingerprint.starts_with("exp1:")
    {
        return Err("wrong experimental key or fingerprint domain".into());
    }
    if experiment {
        manifest.fingerprint = manifest.fingerprint[5..].to_owned();
    }
    if native {
        let valid = |field: Option<&str>| {
            field.is_some_and(|s| s.len() == 64 && blake3::Hash::from_hex(s).is_ok())
        };
        if !valid(manifest.native_id.as_deref())
            || !valid(manifest.native_proof.as_deref())
            || !valid(key.split_once('-').map(|(_, s)| s))
            || args_idx != 4
            || !valid(Some(&manifest.fingerprint))
            || !valid(Some(&manifest.digest))
            || lines[args_idx] != "rustc_args="
            || !seen.contains("rustc_args_json")
            || !manifest.rustc_args.is_empty()
        {
            return Err("invalid direct AC manifest identity".into());
        }
        if manifest.mode.as_deref() != Some(MODE_DEBUG) {
            return Err("direct AC mode does not match expected debug".into());
        }
    } else if manifest.native_id.is_some() || manifest.native_proof.is_some() {
        return Err("unexpected native identity for legacy key".into());
    }
    if manifest.fingerprint.is_empty() || manifest.digest.is_empty() {
        return Err("compile manifest is missing identity lines".into());
    }
    Ok(manifest)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolRecord {
    pub kind: String,
    pub digest: String,
    pub source: String,
    pub protocol: Option<String>,
    pub bytes_len: u64,
}

fn contains_bytes(mut bytes: &[u8], needle: &[u8]) -> bool {
    use std::io::BufRead;
    let Some((&first, rest)) = needle.split_first() else {
        return false;
    };
    // Search the whole binary, including non-UTF-8 sections. skip_until also
    // returns the trailing byte count when the delimiter is absent at EOF.
    while bytes.len() >= needle.len() {
        let before = bytes;
        let Ok(n) = bytes.skip_until(first) else {
            return false;
        };
        if n == 0 || before[n - 1] != first {
            return false;
        }
        if bytes.starts_with(rest) {
            return true;
        }
    }
    false
}

/// Read a tool source, validate its ELF/arch/header completeness and its
/// protocol marker, then bind its content digest and required protocol.
pub fn inspect_tool(kind: &str, path: &Path) -> Result<(ToolRecord, Vec<u8>), String> {
    let bytes =
        fs::read(path).map_err(|err| format!("read {kind} source {}: {err}", path.display()))?;
    validate_host_image(&bytes).map_err(|err| format!("{kind} at {}: {err}", path.display()))?;
    let expected_protocol = match kind {
        BRIDGE_KIND => {
            if !contains_bytes(&bytes, b"AQ01") || !contains_bytes(&bytes, b"AR01") {
                return Err(format!(
                    "{kind} at {} does not declare the AQ01/AR01 frame protocol",
                    path.display()
                ));
            }
            BRIDGE_PROTOCOL
        }
        WORKER_KIND => {
            if !contains_bytes(&bytes, b"gen1worker/1") {
                return Err(format!(
                    "{kind} at {} does not declare the gen1worker/1 protocol",
                    path.display()
                ));
            }
            WORKER_PROTOCOL
        }
        other => return Err(format!("unknown preparation tool kind `{other}`")),
    };
    let digest = host_tool_digest(&bytes)?.to_hex().to_string();
    Ok((
        ToolRecord {
            kind: kind.to_owned(),
            digest,
            source: path.display().to_string(),
            protocol: Some(expected_protocol.to_owned()),
            bytes_len: bytes.len() as u64,
        },
        bytes,
    ))
}

/// Render the historical six-line tools manifest first (existing readers read
/// only these prefix lines), then append the independent per-component
/// protocol, mode contract and compiler-key bindings.
pub fn render_tools_manifest(
    bridge: &ToolRecord,
    worker: &ToolRecord,
    compiler_key: &str,
    mode: &str,
    compile_path: &str,
    codegen_backend: &str,
) -> String {
    format!(
        "{BRIDGE_KIND}\n{}\n{}\n{WORKER_KIND}\n{}\n{}\nprotocol {BRIDGE_KIND} {BRIDGE_PROTOCOL}\nprotocol {WORKER_KIND} {WORKER_PROTOCOL}\nmode {mode}\ncompile_path {compile_path}\ncodegen_backend {codegen_backend}\ncompiler_key {compiler_key}\n",
        bridge.digest, bridge.source, worker.digest, worker.source
    )
}

#[derive(Clone, Debug)]
pub struct ToolsManifest {
    pub bridge: ToolRecord,
    pub worker: ToolRecord,
    pub compiler_key: Option<String>,
    pub mode: Option<String>,
    pub compile_path: Option<String>,
    pub codegen_backend: Option<String>,
}

pub fn parse_tools_manifest(text: &str) -> Result<ToolsManifest, String> {
    let lines: Vec<&str> = text.lines().collect();
    if lines.len() < 6 {
        return Err("tools manifest has fewer than six lines".into());
    }
    if lines[0] != BRIDGE_KIND {
        return Err("tools manifest does not declare ace-aac-bridge".into());
    }
    if lines[3] != WORKER_KIND {
        return Err("tools manifest does not declare gen1-worker".into());
    }
    let mut bridge = ToolRecord {
        kind: BRIDGE_KIND.to_owned(),
        digest: lines[1].to_owned(),
        source: lines[2].to_owned(),
        protocol: None,
        bytes_len: 0,
    };
    let mut worker = ToolRecord {
        kind: WORKER_KIND.to_owned(),
        digest: lines[4].to_owned(),
        source: lines[5].to_owned(),
        protocol: None,
        bytes_len: 0,
    };
    let mut compiler_key = None;
    let mut mode = None;
    let mut compile_path = None;
    let mut codegen_backend = None;
    let mut fields = std::collections::HashSet::new();
    for line in &lines[6..] {
        let tag = line
            .split_whitespace()
            .take(if line.starts_with("protocol ") { 2 } else { 1 })
            .collect::<Vec<_>>();
        if !fields.insert(tag) {
            return Err("duplicate tools manifest field".into());
        }

        if let Some(rest) = line.strip_prefix("protocol ") {
            let mut parts = rest.split_whitespace();
            let kind = parts.next().unwrap_or("");
            let protocol = parts.next().unwrap_or("");
            if parts.next().is_some() {
                return Err("invalid tools protocol".into());
            }
            match kind {
                BRIDGE_KIND => {
                    if protocol != BRIDGE_PROTOCOL {
                        return Err(format!(
                            "bridge protocol {protocol} does not match required {BRIDGE_PROTOCOL}"
                        ));
                    }
                    bridge.protocol = Some(protocol.to_owned());
                }
                WORKER_KIND => {
                    if protocol != WORKER_PROTOCOL {
                        return Err(format!(
                            "worker protocol {protocol} does not match required {WORKER_PROTOCOL}"
                        ));
                    }
                    worker.protocol = Some(protocol.to_owned());
                }
                _ => return Err(format!("unknown protocol component `{kind}`")),
            }
        } else if let Some(rest) = line.strip_prefix("compiler_key ") {
            compiler_key = Some(rest.trim().to_owned());
        } else if let Some(rest) = line.strip_prefix("mode ") {
            mode = Some(rest.trim().to_owned());
        } else if let Some(rest) = line.strip_prefix("compile_path ") {
            compile_path = Some(rest.trim().to_owned());
        } else if let Some(rest) = line.strip_prefix("codegen_backend ") {
            codegen_backend = Some(rest.trim().to_owned());
        } else {
            return Err("unknown tools manifest field".into());
        }
    }
    Ok(ToolsManifest {
        bridge,
        worker,
        compiler_key,
        mode,
        compile_path,
        codegen_backend,
    })
}

/// Validate a tools directory's manifest and component bytes/digests before
/// any round consumes it. The mode contract, protocol markers, compiler key
/// and actual tool digests are all verified from the files on disk.
pub fn validate_tools_dir(
    root: &Path,
    expected_key: Option<&str>,
    expected_mode: Option<&str>,
) -> Result<(), String> {
    verified_tools(root, expected_key, expected_mode).map(|_| ())
}

pub(crate) fn verified_tools(
    root: &Path,
    expected_key: Option<&str>,
    expected_mode: Option<&str>,
) -> Result<ToolsManifest, String> {
    let text = fs::read_to_string(root.join(crate::TOOLS_MANIFEST))
        .map_err(|err| format!("read tools manifest: {err}"))?;
    let mut manifest = parse_tools_manifest(&text)?;
    let mode = manifest
        .mode
        .as_deref()
        .ok_or("tools manifest is missing mode")?;
    let (expected_path, expected_backend, expected_tool_backend) = mode_contract(mode)
        .ok_or_else(|| format!("tools manifest declares unknown mode `{mode}`"))?;
    if manifest.compile_path.as_deref() != Some(expected_path) {
        return Err("tools manifest compile_path does not match its mode".into());
    }
    if manifest.codegen_backend.as_deref() != Some(expected_backend) {
        return Err("tools manifest codegen_backend does not match its mode".into());
    }
    let _ = expected_tool_backend;
    if let Some(expected) = expected_mode {
        if mode != expected {
            return Err(format!(
                "tools manifest mode `{mode}` does not match expected `{expected}`"
            ));
        }
    }
    if let Some(expected) = expected_key {
        if manifest.compiler_key.as_deref() != Some(expected) {
            return Err("tools manifest compiler_key does not match this round".into());
        }
    }
    let bridge = &mut manifest.bridge;
    let worker = &mut manifest.worker;
    if let Some(protocol) = &bridge.protocol {
        if protocol != BRIDGE_PROTOCOL {
            return Err("bridge protocol mismatch".into());
        }
    }
    if let Some(protocol) = &worker.protocol {
        if protocol != WORKER_PROTOCOL {
            return Err("worker protocol mismatch".into());
        }
    }
    let bridge_bytes = fs::read(root.join(crate::BRIDGE_EXE))
        .map_err(|err| format!("read bridge executable: {err}"))?;
    validate_host_image(&bridge_bytes)?;
    if !contains_bytes(&bridge_bytes, b"AQ01") || !contains_bytes(&bridge_bytes, b"AR01") {
        return Err("bridge executable lacks the AQ01/AR01 protocol markers".into());
    }
    let bridge_digest = host_tool_digest(&bridge_bytes)?.to_hex().to_string();
    if bridge_digest != bridge.digest {
        return Err("bridge executable digest differs from preparation".into());
    }
    let worker_bytes = fs::read(root.join(crate::WORKER_EXE))
        .map_err(|err| format!("read worker executable: {err}"))?;
    validate_host_image(&worker_bytes)?;
    if !contains_bytes(&worker_bytes, b"gen1worker/1") {
        return Err("worker executable lacks the gen1worker/1 protocol marker".into());
    }
    let worker_digest = host_tool_digest(&worker_bytes)?.to_hex().to_string();
    if worker_digest != worker.digest {
        return Err("worker executable digest differs from preparation".into());
    }
    bridge.bytes_len = bridge_bytes.len() as u64;
    worker.bytes_len = worker_bytes.len() as u64;
    Ok(manifest)
}

// ---------------------------------------------------------------------------
// Preparation request, timing, cache orchestration
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default)]
pub struct StageTimings {
    pub identity_ms: u128,
    pub tool_validation_ms: u128,
    pub lock_wait_ms: u128,
    pub cache_lookup_ms: u128,
    pub gen0_check_ms: u128,
    pub a2r_emit_ms: u128,
    pub rustc_link_ms: u128,
    pub publish_ms: u128,
    pub total_ms: u128,
}

impl StageTimings {
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "identity_ms": self.identity_ms,
            "tool_validation_ms": self.tool_validation_ms,
            "lock_wait_ms": self.lock_wait_ms,
            "cache_lookup_ms": self.cache_lookup_ms,
            "gen0_check_ms": self.gen0_check_ms,
            "a2r_emit_ms": self.a2r_emit_ms,
            "rustc_link_ms": self.rustc_link_ms,
            "publish_ms": self.publish_ms,
            "total_ms": self.total_ms,
        })
    }
}

#[derive(Clone, Debug)]
pub enum IncrementalPolicy {
    /// No incremental directory: disabled legacy run or forced cold build.
    Disabled,
    /// Historical `ACE_PREPARE_GEN1_RUSTC_INCR` behavior without cache.
    LegacyDirect(PathBuf),
    /// Explicit per-tree cache root; effective directory is
    /// `<root>/<isolation-key>` (tool, target, codegen options, tree).
    CacheIsolated {
        root: PathBuf,
        isolation_key: String,
    },
}

impl IncrementalPolicy {
    pub fn effective_dir(&self) -> Option<PathBuf> {
        match self {
            IncrementalPolicy::Disabled => None,
            IncrementalPolicy::LegacyDirect(dir) => Some(dir.clone()),
            IncrementalPolicy::CacheIsolated {
                root,
                isolation_key,
            } => Some(root.join(isolation_key)),
        }
    }
    pub fn policy_name(&self) -> &'static str {
        match self {
            IncrementalPolicy::Disabled => "disabled",
            IncrementalPolicy::LegacyDirect(_) => "legacy-direct",
            IncrementalPolicy::CacheIsolated { .. } => "cache-isolated",
        }
    }
}

#[derive(Clone, Debug)]
pub struct PrepareRequest {
    pub output_dir: PathBuf,
    pub cache_root: Option<PathBuf>,
    pub force_cold: bool,
    pub key_inputs: KeyInputs,
    pub fingerprint: String,
    pub runtime_identity: String,
    pub tool_identity: String,
    pub rustc_identity_digest: String,
    pub linker_identity: String,
    pub codegen_args: Vec<String>,
    pub incremental: IncrementalPolicy,
    pub bridge_source: PathBuf,
    pub worker_source: PathBuf,
    pub compile_exe_name: String,
    pub compile_manifest_name: String,
    pub tools_manifest_name: String,
    pub bridge_exe_name: String,
    pub worker_exe_name: String,
    pub identity_ms: u128,
    pub notes: Vec<String>,
    pub identity_children: Vec<serde_json::Value>,
}

#[derive(Clone, Debug)]
pub struct PrepareReport {
    pub exe: PathBuf,
    pub key: String,
    pub cache_hit: bool,
    pub timings: StageTimings,
    pub receipt: serde_json::Value,
}

pub struct BuildContext<'a> {
    pub staging_dir: &'a Path,
    pub compiler_path: PathBuf,
    pub generated_dir: PathBuf,
    pub store_dir: PathBuf,
    pub incremental_dir: Option<PathBuf>,
    pub actual_rustc_args: Vec<String>,
    pub timings: &'a mut StageTimings,
    pub children: &'a mut Vec<serde_json::Value>,
    pub details: &'a mut serde_json::Map<String, serde_json::Value>,
}

struct DirLock {
    path: PathBuf,
    token: String,
}

impl Drop for DirLock {
    fn drop(&mut self) {
        if let Ok(text) = fs::read_to_string(&self.path) {
            if text == self.token {
                let _ = fs::remove_file(&self.path);
            }
        }
    }
}

fn process_alive(pid: u32) -> Option<bool> {
    if pid == std::process::id() {
        return Some(true);
    }
    #[cfg(target_os = "linux")]
    {
        Some(Path::new("/proc").join(pid.to_string()).exists())
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = pid;
        None
    }
}

fn try_lock(lock_path: &Path, timeout: Duration) -> Result<DirLock, String> {
    if let Some(parent) = lock_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| format!("create lock directory {}: {err}", parent.display()))?;
    }
    let token = format!(
        "pid={}\ntime={}\ntoken={}\n",
        std::process::id(),
        unix_secs(),
        unique_tag()
    );
    let started = Instant::now();
    loop {
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(lock_path)
        {
            Ok(mut file) => {
                file.write_all(token.as_bytes())
                    .map_err(|err| format!("write lock {}: {err}", lock_path.display()))?;
                let _ = file.sync_all();
                return Ok(DirLock {
                    path: lock_path.to_path_buf(),
                    token,
                });
            }
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {
                let text = fs::read_to_string(lock_path).unwrap_or_default();
                let pid = text
                    .lines()
                    .find_map(|l| l.strip_prefix("pid="))
                    .and_then(|v| v.trim().parse::<u32>().ok());
                let time = text
                    .lines()
                    .find_map(|l| l.strip_prefix("time="))
                    .and_then(|v| v.trim().parse::<u64>().ok());
                let age = match time {
                    Some(t) => unix_secs().saturating_sub(t),
                    // A freshly created lock may not have its token written
                    // yet; use the file mtime instead of treating it as stale.
                    None => fs::metadata(lock_path)
                        .and_then(|m| m.modified())
                        .ok()
                        .and_then(|t| SystemTime::now().duration_since(t).ok())
                        .map(|d| d.as_secs())
                        .unwrap_or(0),
                };
                let dead = pid
                    .map(|p| process_alive(p) == Some(false))
                    .unwrap_or(false);
                if dead || age >= STALE_LOCK_AGE.as_secs() {
                    let _ = fs::remove_file(lock_path);
                    continue;
                }
                if started.elapsed() >= timeout {
                    return Err(format!(
                        "timed out waiting for preparation lock {}",
                        lock_path.display()
                    ));
                }
                std::thread::sleep(Duration::from_millis(30));
            }
            Err(err) => {
                return Err(format!("create lock {}: {err}", lock_path.display()));
            }
        }
    }
}

fn stage_dir_name(prefix: &str) -> String {
    format!(".{prefix}.staging-{}-{}", std::process::id(), unique_tag())
}

fn remove_dir_if_exists(path: &Path) {
    let _ = fs::remove_dir_all(path);
}

fn write_file_atomic(dir: &Path, name: &str, bytes: &[u8]) -> Result<(), String> {
    write_file_atomic_mode(dir, name, bytes, false)
}

fn write_file_atomic_mode(
    dir: &Path,
    name: &str,
    bytes: &[u8],
    executable: bool,
) -> Result<(), String> {
    let tmp = dir.join(format!(".{name}.tmp-{}", unique_tag()));
    {
        let mut file =
            fs::File::create(&tmp).map_err(|err| format!("create {}: {err}", tmp.display()))?;
        file.write_all(bytes)
            .map_err(|err| format!("write {}: {err}", tmp.display()))?;
    }
    if executable {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&tmp, fs::Permissions::from_mode(0o755))
                .map_err(|err| format!("chmod {}: {err}", tmp.display()))?;
        }
    }
    fs::rename(&tmp, dir.join(name))
        .map_err(|err| format!("publish {}: {err}", dir.join(name).display()))
}

#[derive(Clone)]
struct ExpectedEntry {
    native_config: Option<serde_json::Value>,
    key: String,
    fingerprint: String,
    runtime_identity: String,
    tool_identity: String,
    normalized_args: Vec<String>,
    linker_identity: String,
    rustc_identity_digest: String,
    purpose: String,
    backend: String,
    mode: String,
    compile_path: String,
    codegen_backend: String,
    target: String,
    abi: String,
    frontend: String,
    frontend_mode: String,
    handwritten_syntax_files: usize,
    implementation: String,
    execution_target: String,
}

impl ExpectedEntry {
    fn from_request(req: &PrepareRequest) -> Self {
        ExpectedEntry {
            key: req.key_inputs.key(),
            native_config: req.key_inputs.native_config.clone(),
            fingerprint: req.fingerprint.clone(),
            runtime_identity: req.runtime_identity.clone(),
            tool_identity: req.tool_identity.trim_end().to_owned(),
            normalized_args: normalize_rustc_args(&req.codegen_args),
            linker_identity: req.linker_identity.clone(),
            rustc_identity_digest: req.rustc_identity_digest.clone(),
            purpose: req.key_inputs.purpose.clone(),
            backend: req.key_inputs.backend.clone(),
            mode: req.key_inputs.mode.clone(),
            compile_path: req.key_inputs.compile_path.clone(),
            codegen_backend: req.key_inputs.codegen_backend.clone(),
            target: req.key_inputs.execution_target.clone(),
            abi: req.key_inputs.abi.clone(),
            frontend: req.key_inputs.frontend.clone(),
            frontend_mode: req.key_inputs.frontend_mode.clone(),
            handwritten_syntax_files: req.key_inputs.handwritten_syntax_files,
            implementation: req.key_inputs.implementation.clone(),
            execution_target: req.key_inputs.execution_target.clone(),
        }
    }
}

struct CachedEntry {
    compiler: Vec<u8>,
    manifest: CompileManifest,
    manifest_text: String,
    receipt: Option<serde_json::Value>,
}

/// Validate a cached entry completely before it may be consumed.
fn read_cached_entry(entry: &Path, expected: &ExpectedEntry) -> Result<CachedEntry, String> {
    let manifest_text = fs::read_to_string(entry.join(CACHE_MANIFEST_FILE))
        .map_err(|err| format!("read compile.manifest: {err}"))?;
    let manifest = parse_compile_manifest(&manifest_text)?;
    if manifest.key.as_deref() != Some(expected.key.as_str()) {
        return Err("compile.manifest key does not match this round".into());
    }
    if manifest.purpose.as_deref() != Some(expected.purpose.as_str()) {
        return Err("compile.manifest purpose mismatch".into());
    }
    if manifest.backend.as_deref() != Some(expected.backend.as_str()) {
        return Err("compile.manifest backend mismatch".into());
    }
    if manifest.mode.as_deref() != Some(expected.mode.as_str()) {
        return Err("compile.manifest mode mismatch".into());
    }
    if manifest.compile_path.as_deref() != Some(expected.compile_path.as_str()) {
        return Err("compile.manifest compile_path mismatch".into());
    }
    if manifest.codegen_backend.as_deref() != Some(expected.codegen_backend.as_str()) {
        return Err("compile.manifest codegen_backend mismatch".into());
    }
    if manifest.target.as_deref() != Some(expected.target.as_str()) {
        return Err("compile.manifest target mismatch".into());
    }
    if manifest.abi.as_deref() != Some(expected.abi.as_str()) {
        return Err("compile.manifest abi mismatch".into());
    }
    if manifest.frontend.as_deref() != Some(expected.frontend.as_str()) {
        return Err("compile.manifest frontend mismatch".into());
    }
    if manifest.frontend_mode.as_deref() != Some(expected.frontend_mode.as_str()) {
        return Err("compile.manifest frontend_mode mismatch".into());
    }
    if manifest.handwritten_syntax_files != Some(expected.handwritten_syntax_files) {
        return Err("compile.manifest handwritten_syntax_files mismatch".into());
    }
    if manifest.implementation.as_deref() != Some(expected.implementation.as_str()) {
        return Err("compile.manifest implementation mismatch".into());
    }
    if manifest.execution_target.as_deref() != Some(expected.execution_target.as_str()) {
        return Err("compile.manifest execution_target mismatch".into());
    }
    if manifest.format.as_deref()
        != Some(crate::native_identity::format_of(
            expected.native_config.as_ref(),
        ))
    {
        return Err("compile.manifest format version mismatch".into());
    }
    if manifest.fingerprint != expected.fingerprint {
        return Err("compile.manifest source fingerprint mismatch".into());
    }
    if manifest.runtime_identity != expected.runtime_identity {
        return Err("compile.manifest runtime identity mismatch".into());
    }
    if manifest.tool_identity != expected.tool_identity {
        return Err("compile.manifest tool identity mismatch".into());
    }
    if manifest.linker_identity.as_deref() != Some(expected.linker_identity.as_str()) {
        return Err("compile.manifest linker identity mismatch".into());
    }
    if manifest.rustc_identity_digest.as_deref() != Some(expected.rustc_identity_digest.as_str()) {
        return Err("compile.manifest rustc identity mismatch".into());
    }
    if normalize_rustc_args(&manifest.rustc_args) != expected.normalized_args {
        return Err("compile.manifest effective rustc arguments mismatch".into());
    }
    let compiler = fs::read(entry.join(CACHE_COMPILER_FILE))
        .map_err(|err| format!("read cached compiler: {err}"))?;
    validate_host_image(&compiler)?;
    let digest = blake3::hash(&compiler).to_hex().to_string();
    if digest != manifest.digest {
        return Err("cached compiler digest differs from compile.manifest".into());
    }
    let receipt_path = entry.join(CACHE_RECEIPT_FILE);
    let receipt = if receipt_path.is_file() {
        let text = fs::read_to_string(&receipt_path)
            .map_err(|err| format!("read entry receipt: {err}"))?;
        let value: serde_json::Value =
            serde_json::from_str(&text).map_err(|err| format!("parse entry receipt: {err}"))?;
        if value.get("key").and_then(|v| v.as_str()) != Some(expected.key.as_str()) {
            return Err("entry receipt key mismatch".into());
        }
        for (field, expected_value) in [
            ("mode", expected.mode.as_str()),
            ("backend", expected.backend.as_str()),
            ("purpose", expected.purpose.as_str()),
            ("compile_path", expected.compile_path.as_str()),
            ("codegen_backend", expected.codegen_backend.as_str()),
            ("target", expected.target.as_str()),
            ("abi", expected.abi.as_str()),
            ("frontend", expected.frontend.as_str()),
            ("frontend_mode", expected.frontend_mode.as_str()),
            ("implementation", expected.implementation.as_str()),
            ("execution_target", expected.execution_target.as_str()),
            ("cache_scope", "gen1-compile-entry"),
            ("fingerprint", expected.fingerprint.as_str()),
            ("compiler_digest", manifest.digest.as_str()),
            ("runtime_identity", expected.runtime_identity.as_str()),
            ("tool_identity", expected.tool_identity.as_str()),
            ("linker_identity", expected.linker_identity.as_str()),
            (
                "rustc_identity_digest",
                expected.rustc_identity_digest.as_str(),
            ),
        ] {
            if value.get(field).and_then(|v| v.as_str()) != Some(expected_value) {
                return Err(format!("entry receipt {field} mismatch"));
            }
        }
        if value
            .get("handwritten_syntax_files")
            .and_then(|v| v.as_u64())
            != Some(expected.handwritten_syntax_files as u64)
        {
            return Err("entry receipt handwritten_syntax_files mismatch".into());
        }
        let expected_comparison_only = expected.mode == MODE_BASELINE_A2R;
        if value.get("comparison_only").and_then(|v| v.as_bool()) != Some(expected_comparison_only)
        {
            return Err("entry receipt comparison_only mismatch".into());
        }
        let effective = value
            .get("effective_rustc_args")
            .and_then(|v| v.as_array())
            .ok_or("entry receipt is missing effective_rustc_args")?;
        let effective: Vec<String> = effective
            .iter()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect();
        if normalize_rustc_args(&effective) != normalize_rustc_args(&manifest.rustc_args) {
            return Err("entry receipt effective_rustc_args mismatch".into());
        }
        if expected.native_config.is_some() {
            if value["schema"] != "aac-gen1-preparation/1"
                || value["format"] != CACHE_FORMAT
                || value["compiler_bytes"] != compiler.len()
            {
                return Err("wrong cached native receipt header".into());
            }
            crate::native_identity::check_encoding(&text, &value)?;
        }
        crate::native_identity::check_receipt(
            &manifest,
            &value,
            expected.native_config.as_ref(),
            true,
        )?;
        Some(value)
    } else {
        return Err("cache entry is missing receipt.json".into());
    };
    Ok(CachedEntry {
        compiler,
        manifest,
        manifest_text,
        receipt,
    })
}

fn quarantine_entry(cache_root: &Path, key: &str, entry: &Path, reason: &str) -> Option<String> {
    let qdir = cache_root.join("quarantine");
    if fs::create_dir_all(&qdir).is_err() {
        let _ = fs::remove_dir_all(entry);
        return None;
    }
    let target = qdir.join(format!("{key}-{}", unique_tag()));
    match fs::rename(entry, &target) {
        Ok(()) => Some(format!("{} (reason: {})", target.display(), reason)),
        Err(_) => {
            let _ = fs::remove_dir_all(entry);
            Some(format!("removed in place (reason: {reason})"))
        }
    }
}

/// Publish an immutable cache entry from a completed round staging directory.
/// If an older entry exists, it is moved aside and returned so a later round
/// publication failure can restore it; the caller removes the backup after
/// the whole preparation succeeds.
fn publish_entry(
    cache_root: &Path,
    key: &str,
    compiler: &[u8],
    manifest_text: &str,
    receipt: &serde_json::Value,
) -> Result<Option<PathBuf>, String> {
    let entries = cache_root.join("entries");
    fs::create_dir_all(&entries)
        .map_err(|err| format!("create cache entries {}: {err}", entries.display()))?;
    let staging = entries.join(stage_dir_name("entry"));
    fs::create_dir(&staging)
        .map_err(|err| format!("create entry staging {}: {err}", staging.display()))?;
    let result = (|| -> Result<(), String> {
        write_file_atomic_mode(&staging, CACHE_COMPILER_FILE, compiler, true)?;
        write_file_atomic(&staging, CACHE_MANIFEST_FILE, manifest_text.as_bytes())?;
        let receipt_bytes = serde_json::to_vec_pretty(receipt)
            .map_err(|err| format!("serialize entry receipt: {err}"))?;
        write_file_atomic(&staging, CACHE_RECEIPT_FILE, &receipt_bytes)?;
        // Read back and validate before the atomic rename publishes the entry.
        let read_back = fs::read(staging.join(CACHE_COMPILER_FILE))
            .map_err(|err| format!("read back staged compiler: {err}"))?;
        if read_back != compiler {
            return Err("staged compiler bytes differ from validated bytes".into());
        }
        validate_host_image(&read_back)?;
        Ok(())
    })();
    if let Err(err) = result {
        remove_dir_if_exists(&staging);
        return Err(err);
    }
    let dest = entries.join(key);
    let mut backup = None;
    if dest.exists() {
        let old = entries.join(format!(".old-{key}-{}", unique_tag()));
        fs::rename(&dest, &old)
            .map_err(|err| format!("move previous cache entry {}: {err}", dest.display()))?;
        backup = Some(old);
    }
    if let Err(err) = fs::rename(&staging, &dest) {
        remove_dir_if_exists(&staging);
        if let Some(old) = &backup {
            let _ = fs::rename(old, &dest);
        }
        return Err(format!("publish cache entry {}: {err}", dest.display()));
    }
    Ok(backup)
}

fn restore_entry(cache_root: &Path, key: &str, backup: Option<&Path>) {
    let dest = cache_root.join("entries").join(key);
    if let Some(old) = backup {
        let _ = fs::remove_dir_all(&dest);
        let _ = fs::rename(old, &dest);
    } else if dest.exists() {
        // A round publication failed after a fresh entry was published:
        // restore the pre-run state (no entry) rather than leaving an
        // unreported artifact from a failed preparation.
        let _ = fs::remove_dir_all(&dest);
    }
}

fn publish_round_from_entry(
    req: &PrepareRequest,
    expected: &ExpectedEntry,
    entry: &CachedEntry,
    bridge_rec: &ToolRecord,
    bridge_bytes: &[u8],
    worker_rec: &ToolRecord,
    worker_bytes: &[u8],
    mut timings: StageTimings,
    round_staging: &Path,
    receipt_extra: serde_json::Map<String, serde_json::Value>,
    started: Instant,
) -> Result<PrepareReport, String> {
    let staging = round_staging;
    let publish_started = Instant::now();
    fs::create_dir(staging)
        .map_err(|err| format!("create round staging {}: {err}", staging.display()))?;
    let result = (|| -> Result<serde_json::Value, String> {
        write_file_atomic_mode(staging, &req.compile_exe_name, &entry.compiler, true)?;
        write_file_atomic(
            staging,
            &req.compile_manifest_name,
            entry.manifest_text.as_bytes(),
        )?;
        write_file_atomic_mode(staging, &req.bridge_exe_name, bridge_bytes, true)?;
        write_file_atomic_mode(staging, &req.worker_exe_name, worker_bytes, true)?;
        let tools_text = render_tools_manifest(
            bridge_rec,
            worker_rec,
            &expected.key,
            &expected.mode,
            &expected.compile_path,
            &expected.codegen_backend,
        );
        write_file_atomic(staging, &req.tools_manifest_name, tools_text.as_bytes())?;
        let skipped: Vec<&str> = if expected.mode == MODE_DEBUG {
            vec![
                "gen0-assemble-check",
                "direct-ac-lower-emit",
                "direct-ac-link",
            ]
        } else {
            vec!["gen0-check", "a2r-emit", "rustc-link"]
        };
        let mut receipt = serde_json::json!({
            "schema": "aac-gen1-preparation/1",
            "format": CACHE_FORMAT,
            "key": expected.key.clone(),
            "cache_hit": true,
            "forced_cold": req.force_cold,
            "mode": expected.mode.clone(),
            "compile_path": expected.compile_path.clone(),
            "codegen_backend": expected.codegen_backend.clone(),
            "target": expected.target.clone(),
            "abi": expected.abi.clone(),
            "frontend": expected.frontend.clone(),
            "frontend_mode": expected.frontend_mode.clone(),
            "handwritten_syntax_files": expected.handwritten_syntax_files,
            "implementation": expected.implementation.clone(),
            "execution_target": expected.execution_target.clone(),
            "comparison_only": expected.mode == MODE_BASELINE_A2R,
            "backend": req.key_inputs.backend.clone(),
            "purpose": req.key_inputs.purpose.clone(),
            "cache_scope": "gen1-compile-entry",
            "fingerprint": req.fingerprint.clone(),
            "compiler_digest": entry.manifest.digest.clone(),
            "compiler_bytes": entry.compiler.len(),
            "runtime_identity": req.runtime_identity.clone(),
            "tool_identity": req.tool_identity.trim_end().to_owned(),
            "rustc_identity_digest": req.rustc_identity_digest.clone(),
            "linker_identity": req.linker_identity.clone(),
            "rustc_args": entry.manifest.rustc_args.clone(),
            "effective_rustc_args": normalize_rustc_args(&entry.manifest.rustc_args),
            "incremental_dir": null,
            "incremental_policy": req.incremental.policy_name(),
            "effective_incremental_dir": null,
            "configured_incremental_dir": req.incremental.effective_dir().map(|p| p.display().to_string()),
            "skipped_stages": skipped,
            "notes": req.notes,
            "identity_children": req.identity_children,
            "produced_by": entry.receipt,
            "tools": {
                "bridge": {"kind": bridge_rec.kind.clone(), "digest": bridge_rec.digest.clone(), "source": bridge_rec.source.clone(), "protocol": bridge_rec.protocol.clone(), "bytes": bridge_rec.bytes_len},
                "worker": {"kind": worker_rec.kind.clone(), "digest": worker_rec.digest.clone(), "source": worker_rec.source.clone(), "protocol": worker_rec.protocol.clone(), "bytes": worker_rec.bytes_len},
            },
            "children": [],
        });
        if let Some(desc) = &expected.native_config {
            receipt["native_config"] = desc.clone();
        }
        if let Some(obj) = receipt.as_object_mut() {
            for (k, v) in receipt_extra {
                obj.insert(k, v);
            }
        }
        let receipt_bytes = serde_json::to_vec_pretty(&receipt)
            .map_err(|err| format!("serialize receipt: {err}"))?;
        write_file_atomic(staging, RECEIPT_FILE, &receipt_bytes)?;
        Ok(receipt)
    })();
    let mut receipt = match result {
        Ok(r) => r,
        Err(err) => {
            remove_dir_if_exists(staging);
            return Err(err);
        }
    };
    timings.publish_ms += publish_started.elapsed().as_millis();
    let output = &req.output_dir;
    if output.exists() {
        remove_dir_if_exists(staging);
        return Err(format!(
            "output directory {} already exists; each round requires a new directory",
            output.display()
        ));
    }
    timings.total_ms = timings.identity_ms + started.elapsed().as_millis();
    if let Some(obj) = receipt.as_object_mut() {
        obj.insert("timings".into(), timings.to_json());
    }
    let receipt_bytes = match serde_json::to_vec_pretty(&receipt) {
        Ok(bytes) => bytes,
        Err(err) => {
            remove_dir_if_exists(staging);
            return Err(format!("serialize receipt: {err}"));
        }
    };
    if let Err(err) = write_file_atomic(staging, RECEIPT_FILE, &receipt_bytes) {
        remove_dir_if_exists(staging);
        return Err(err);
    }
    fs::rename(staging, output).map_err(|err| {
        remove_dir_if_exists(staging);
        format!("publish preparation round {}: {err}", output.display())
    })?;
    let exe = output.join(&req.compile_exe_name);
    Ok(PrepareReport {
        exe,
        key: expected.key.clone(),
        cache_hit: true,
        timings,
        receipt,
    })
}

fn prepare_inner<F>(
    req: &PrepareRequest,
    build: F,
    fault: Option<&str>,
) -> Result<PrepareReport, String>
where
    F: FnMut(&mut BuildContext<'_>) -> Result<(), String>,
{
    let mut build = build;
    let started = Instant::now();
    let output = &req.output_dir;
    if !output.is_absolute() {
        return Err("preparation output directory must be absolute".into());
    }
    if output.exists() {
        return Err(format!(
            "output directory {} already exists; each round requires a new directory",
            output.display()
        ));
    }
    let parent = output
        .parent()
        .ok_or("preparation output directory has no parent")?;
    if !parent.is_dir() {
        return Err(format!(
            "preparation output parent {} does not exist",
            parent.display()
        ));
    }
    if let Some(cache) = &req.cache_root {
        if !cache.is_absolute() {
            return Err("--cache-dir must be absolute".into());
        }
        if output == cache || output.starts_with(cache) {
            return Err("preparation output directory must be outside the cache root".into());
        }
    }
    let expected = ExpectedEntry::from_request(req);
    let actual_hw = crate::handwritten_syntax_file_count(&req.key_inputs.modules);
    if actual_hw != 0 || expected.handwritten_syntax_files != 0 {
        return Err(format!(
            "ERR_HANDWRITTEN_ISOLATION: Gen1 closure contains handwritten syntax files (actual={actual_hw}, declared={})",
            expected.handwritten_syntax_files
        ));
    }
    if expected.frontend_mode != FRONTEND_MODE_GENERATED {
        return Err(format!(
            "unsupported Gen1 frontend_mode `{}` (expected `{FRONTEND_MODE_GENERATED}`)",
            expected.frontend_mode
        ));
    }
    let mut timings = StageTimings {
        identity_ms: req.identity_ms,
        ..StageTimings::default()
    };

    // Validate Worker and Bridge every round before any cache lookup, build or
    // publication. A bad component never yields a partial round.
    let tool_started = Instant::now();
    let (bridge_join, worker_join) = std::thread::scope(|scope| {
        let bridge_handle = scope.spawn(|| inspect_tool(BRIDGE_KIND, &req.bridge_source));
        let worker_handle = scope.spawn(|| inspect_tool(WORKER_KIND, &req.worker_source));
        (bridge_handle.join(), worker_handle.join())
    });
    let (bridge_rec, bridge_bytes) =
        bridge_join.map_err(|_| "bridge validation thread panicked".to_owned())??;
    let (worker_rec, worker_bytes) =
        worker_join.map_err(|_| "worker validation thread panicked".to_owned())??;
    timings.tool_validation_ms = tool_started.elapsed().as_millis();

    let round_staging = parent.join(stage_dir_name("round"));
    let mut refusals: Vec<String> = Vec::new();
    let mut quarantined: Vec<String> = Vec::new();
    let waited_for_peer = false;

    let cache_root = req.cache_root.clone();
    let mut cache_lock: Option<DirLock> = None;
    if let Some(cache) = &cache_root {
        let lock_started = Instant::now();
        let lock = try_lock(
            &cache.join("locks").join(format!("{}.lock", expected.key)),
            LOCK_WAIT_LIMIT,
        )?;
        timings.lock_wait_ms = lock_started.elapsed().as_millis();
        cache_lock = Some(lock);
        let entry = cache.join("entries").join(&expected.key);
        if !req.force_cold {
            let lookup_started = Instant::now();
            match read_cached_entry(&entry, &expected) {
                Ok(cached) => {
                    timings.cache_lookup_ms = lookup_started.elapsed().as_millis();
                    let mut extra = serde_json::Map::new();
                    if !refusals.is_empty() {
                        extra.insert("cache_refusals".into(), serde_json::json!(refusals));
                    }
                    return publish_round_from_entry(
                        req,
                        &expected,
                        &cached,
                        &bridge_rec,
                        &bridge_bytes,
                        &worker_rec,
                        &worker_bytes,
                        timings,
                        &round_staging,
                        extra,
                        started,
                    );
                }
                Err(err) if entry.exists() => {
                    refusals.push(err.clone());
                    quarantined.push(
                        quarantine_entry(cache, &expected.key, &entry, &err).unwrap_or_default(),
                    );
                }
                Err(_) => {}
            }
            timings.cache_lookup_ms = lookup_started.elapsed().as_millis();
        }
    }

    // Cache miss or forced cold: build into a fresh round staging directory.
    let incremental_dir = req.incremental.effective_dir();
    let mut actual_rustc_args = req.codegen_args.clone();
    if let Some(dir) = &incremental_dir {
        fs::create_dir_all(dir)
            .map_err(|err| format!("create incremental directory {}: {err}", dir.display()))?;
        actual_rustc_args.push("-C".into());
        actual_rustc_args.push(format!("incremental={}", dir.display()));
    }

    // A stable generated workspace is required for rustc incremental reuse
    // across compatible edits. Hold its own lock while emitting/compiling.
    let incr_lock = if let IncrementalPolicy::CacheIsolated {
        root,
        isolation_key,
    } = &req.incremental
    {
        let lock = try_lock(
            &cache_root
                .as_ref()
                .map(|c| c.join("locks").join(format!("incr-{isolation_key}.lock")))
                .unwrap_or_else(|| root.join(format!("incr-{isolation_key}.lock"))),
            LOCK_WAIT_LIMIT,
        )?;
        Some(lock)
    } else {
        None
    };

    let generated_dir = match &req.incremental {
        IncrementalPolicy::CacheIsolated {
            root,
            isolation_key,
        } if !req.force_cold => root
            .parent()
            .map(|p| p.join("work").join(isolation_key).join("generated-compile"))
            .unwrap_or_else(|| root.join(isolation_key).join("generated-compile")),
        _ => round_staging.join("generated-compile"),
    };
    let store_dir = round_staging.join("store-compile");

    fs::create_dir(&round_staging)
        .map_err(|err| format!("create round staging {}: {err}", round_staging.display()))?;
    let mut cleanup_staging = true;
    let compiled: Result<PrepareReport, String> = (|| {
        let compiler_path = round_staging.join(&req.compile_exe_name);
        if generated_dir != round_staging.join("generated-compile") {
            // Stable incremental workspace: start from a clean emitted tree at
            // the same path so rustc sees identical source paths across edits.
            remove_dir_if_exists(&generated_dir);
            fs::create_dir_all(&generated_dir).map_err(|err| {
                format!("create generated dir {}: {err}", generated_dir.display())
            })?;
        }
        let mut children: Vec<serde_json::Value> = Vec::new();
        let mut details = serde_json::Map::new();
        {
            let mut ctx = BuildContext {
                staging_dir: &round_staging,
                compiler_path: compiler_path.clone(),
                generated_dir: generated_dir.clone(),
                store_dir: store_dir.clone(),
                incremental_dir: incremental_dir.clone(),
                actual_rustc_args: actual_rustc_args.clone(),
                timings: &mut timings,
                children: &mut children,
                details: &mut details,
            };
            build(&mut ctx)?;
        }
        if !compiler_path.is_file() {
            return Err(format!(
                "preparation did not produce compiler {}",
                compiler_path.display()
            ));
        }
        let validation_started = Instant::now();
        let compiler =
            fs::read(&compiler_path).map_err(|err| format!("read built compiler: {err}"))?;
        validate_host_image(&compiler)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&compiler_path, fs::Permissions::from_mode(0o755))
                .map_err(|err| format!("chmod compiler {}: {err}", compiler_path.display()))?;
        }
        let digest = blake3::hash(&compiler).to_hex().to_string();
        let mut manifest_text = render_compile_manifest(&CompileManifestFields {
            fingerprint: &req.fingerprint,
            digest: &digest,
            runtime_identity: &req.runtime_identity,
            tool_identity: &req.tool_identity,
            actual_rustc_args: &actual_rustc_args,
            key: &expected.key,
            purpose: &expected.purpose,
            backend: &expected.backend,
            mode: &expected.mode,
            compile_path: &expected.compile_path,
            codegen_backend: &expected.codegen_backend,
            target: &expected.target,
            abi: &expected.abi,
            frontend: &expected.frontend,
            frontend_mode: &expected.frontend_mode,
            handwritten_syntax_files: expected.handwritten_syntax_files,
            implementation: &expected.implementation,
            execution_target: &expected.execution_target,
            format: crate::native_identity::format_of(expected.native_config.as_ref()),
            linker_identity: &req.linker_identity,
            rustc_identity_digest: &req.rustc_identity_digest,
        });
        if let Some(desc) = &expected.native_config {
            let proof = crate::native_identity::proof(
                desc,
                details
                    .get("direct_ac")
                    .ok_or("missing direct AC evidence")?,
                &expected.key,
                &digest,
                &expected.runtime_identity,
                compiler.len(),
            )?;
            let id = crate::native_identity::digest(desc);
            if desc["experiment"] == true {
                manifest_text.insert_str(0, "exp1:");
            }
            manifest_text.push_str(&format!("native_id={id}\nnative_proof={proof}\n"));
            parse_compile_manifest(&manifest_text)?;
        }
        write_file_atomic(
            &round_staging,
            &req.compile_manifest_name,
            manifest_text.as_bytes(),
        )?;
        write_file_atomic_mode(&round_staging, &req.bridge_exe_name, &bridge_bytes, true)?;
        write_file_atomic_mode(&round_staging, &req.worker_exe_name, &worker_bytes, true)?;
        let tools_text = render_tools_manifest(
            &bridge_rec,
            &worker_rec,
            &expected.key,
            &expected.mode,
            &expected.compile_path,
            &expected.codegen_backend,
        );
        write_file_atomic(
            &round_staging,
            &req.tools_manifest_name,
            tools_text.as_bytes(),
        )?;
        timings.publish_ms += validation_started.elapsed().as_millis();

        let mut receipt = serde_json::json!({
            "schema": "aac-gen1-preparation/1",
            "format": CACHE_FORMAT,
            "key": expected.key.clone(),
            "cache_hit": false,
            "forced_cold": req.force_cold,
            "mode": expected.mode.clone(),
            "compile_path": expected.compile_path.clone(),
            "codegen_backend": expected.codegen_backend.clone(),
            "target": expected.target.clone(),
            "abi": expected.abi.clone(),
            "frontend": expected.frontend.clone(),
            "frontend_mode": expected.frontend_mode.clone(),
            "handwritten_syntax_files": expected.handwritten_syntax_files,
            "implementation": expected.implementation.clone(),
            "execution_target": expected.execution_target.clone(),
            "comparison_only": expected.mode == MODE_BASELINE_A2R,
            "backend": req.key_inputs.backend.clone(),
            "purpose": req.key_inputs.purpose.clone(),
            "cache_scope": "gen1-compile-entry",
            "fingerprint": req.fingerprint.clone(),
            "compiler_digest": digest.clone(),
            "compiler_bytes": compiler.len(),
            "runtime_identity": req.runtime_identity.clone(),
            "tool_identity": req.tool_identity.trim_end().to_owned(),
            "rustc_identity_digest": req.rustc_identity_digest.clone(),
            "linker_identity": req.linker_identity.clone(),
            "rustc_args": actual_rustc_args.clone(),
            "effective_rustc_args": normalize_rustc_args(&actual_rustc_args),
            "incremental_dir": incremental_dir.as_ref().map(|p| p.display().to_string()),
            "incremental_policy": req.incremental.policy_name(),
            "effective_incremental_dir": incremental_dir.as_ref().map(|p| p.display().to_string()),
            "skipped_stages": [],
            "notes": req.notes,
            "identity_children": req.identity_children,
            "tools": {
                "bridge": {"kind": bridge_rec.kind.clone(), "digest": bridge_rec.digest.clone(), "source": bridge_rec.source.clone(), "protocol": bridge_rec.protocol.clone(), "bytes": bridge_rec.bytes_len},
                "worker": {"kind": worker_rec.kind.clone(), "digest": worker_rec.digest.clone(), "source": worker_rec.source.clone(), "protocol": worker_rec.protocol.clone(), "bytes": worker_rec.bytes_len},
            },
            "children": children,
            "generation_details": serde_json::Value::Object(details),
        });
        if let Some(desc) = &expected.native_config {
            receipt["native_config"] = desc.clone();
        }
        if let Some(obj) = receipt.as_object_mut() {
            obj.insert("timings".into(), timings.to_json());
            if !refusals.is_empty() {
                obj.insert("cache_refusals".into(), serde_json::json!(refusals));
            }
            if !quarantined.is_empty() {
                obj.insert("quarantined_entries".into(), serde_json::json!(quarantined));
            }
            if waited_for_peer {
                obj.insert("waited_for_peer".into(), serde_json::json!(true));
            }
        }

        let mut entry_backup: Option<PathBuf> = None;
        if let Some(cache) = &cache_root {
            if fault == Some("entry-write") {
                return Err("injected fault: entry write".into());
            }
            let entry_receipt = receipt.clone();
            let publish_started = Instant::now();
            entry_backup = publish_entry(
                cache,
                &expected.key,
                &compiler,
                &manifest_text,
                &entry_receipt,
            )?;
            timings.publish_ms += publish_started.elapsed().as_millis();
        }
        timings.total_ms = timings.identity_ms + started.elapsed().as_millis();
        if let Some(obj) = receipt.as_object_mut() {
            obj.insert("timings".into(), timings.to_json());
        }
        let receipt_bytes = match serde_json::to_vec_pretty(&receipt) {
            Ok(bytes) => bytes,
            Err(err) => {
                if let Some(cache) = &cache_root {
                    restore_entry(cache, &expected.key, entry_backup.as_deref());
                }
                return Err(format!("serialize receipt: {err}"));
            }
        };
        if let Some(cache) = &cache_root {
            // The entry receipt records the same completed stage timing as
            // the published round, including the entry-publication interval.
            let entry_dir = cache.join("entries").join(&expected.key);
            if let Err(err) = write_file_atomic(&entry_dir, CACHE_RECEIPT_FILE, &receipt_bytes) {
                restore_entry(cache, &expected.key, entry_backup.as_deref());
                return Err(format!("update entry receipt: {err}"));
            }
        }
        if let Err(err) = write_file_atomic(&round_staging, RECEIPT_FILE, &receipt_bytes) {
            if let Some(cache) = &cache_root {
                restore_entry(cache, &expected.key, entry_backup.as_deref());
            }
            return Err(err);
        }
        if fault == Some("round-publish") {
            if let Some(cache) = &cache_root {
                restore_entry(cache, &expected.key, entry_backup.as_deref());
            }
            return Err("injected fault: round publish".into());
        }
        if output.exists() {
            if let Some(cache) = &cache_root {
                restore_entry(cache, &expected.key, entry_backup.as_deref());
            }
            return Err(format!(
                "output directory {} appeared during preparation",
                output.display()
            ));
        }
        if let Err(err) = fs::rename(&round_staging, output) {
            if let Some(cache) = &cache_root {
                restore_entry(cache, &expected.key, entry_backup.as_deref());
            }
            return Err(format!(
                "publish preparation round {}: {err}",
                output.display()
            ));
        }
        if let Some(old) = entry_backup {
            let _ = fs::remove_dir_all(old);
        }
        cleanup_staging = false;
        Ok(PrepareReport {
            exe: output.join(&req.compile_exe_name),
            key: expected.key.clone(),
            cache_hit: false,
            timings,
            receipt,
        })
    })();
    if cleanup_staging {
        remove_dir_if_exists(&round_staging);
    }
    drop(incr_lock);
    drop(cache_lock);
    compiled
}

/// Public entry used by the preparer: validates tools, consults the explicit
/// cache (unless forced cold), builds on a miss, publishes the immutable cache
/// entry, then atomically publishes the fresh consumer round directory.
pub fn prepare_with_cache<F>(req: &PrepareRequest, build: F) -> Result<PrepareReport, String>
where
    F: FnMut(&mut BuildContext<'_>) -> Result<(), String>,
{
    prepare_inner(req, build, None)
}

#[cfg(test)]
mod fault_tests {
    use super::*;
    #[allow(dead_code)]
    pub(super) fn prepare_with_fault<F>(
        req: &PrepareRequest,
        build: F,
        fault: &str,
    ) -> Result<PrepareReport, String>
    where
        F: FnMut(&mut BuildContext<'_>) -> Result<(), String>,
    {
        prepare_inner(req, build, Some(fault))
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;
    use std::sync::Arc;

    #[test]
    fn tool_marker_search_matches_binary_windows_including_overlaps_and_eof() {
        for marker in [b"AQ01".as_slice(), b"AR01", b"gen1worker/1", b"aab", b"x"] {
            let mut data = vec![0xff, 0x00, marker[0], marker[0]];
            data.extend_from_slice(marker);
            data.push(0x80);
            for start in 0..=data.len() {
                for end in start..=data.len() {
                    let bytes = &data[start..end];
                    assert_eq!(
                        contains_bytes(bytes, marker),
                        bytes.windows(marker.len()).any(|w| w == marker),
                        "{bytes:?}, {marker:?}"
                    );
                }
            }
        }
        assert!(!contains_bytes(b"protocol", b""));
        assert!(!contains_bytes(b"", b""));
    }

    fn synthetic_elf(extra: &[u8]) -> Vec<u8> {
        // ELF64 LE ARM64 ET_DYN with one PT_LOAD covering the whole image.
        let total = 64 + 56 + extra.len();
        let mut bytes = vec![0u8; total];
        bytes[0..7].copy_from_slice(b"\x7fELF\x02\x01\x01");
        bytes[16..18].copy_from_slice(&3u16.to_le_bytes()); // ET_DYN
        bytes[18..20].copy_from_slice(&183u16.to_le_bytes()); // AArch64
        bytes[20..24].copy_from_slice(&1u32.to_le_bytes());
        bytes[32..40].copy_from_slice(&64u64.to_le_bytes()); // e_phoff
        bytes[40..48].copy_from_slice(&0u64.to_le_bytes()); // e_shoff
        bytes[52..54].copy_from_slice(&64u16.to_le_bytes()); // e_ehsize
        bytes[54..56].copy_from_slice(&56u16.to_le_bytes()); // e_phentsize
        bytes[56..58].copy_from_slice(&1u16.to_le_bytes()); // e_phnum
        bytes[58..60].copy_from_slice(&64u16.to_le_bytes()); // e_shentsize
        bytes[60..62].copy_from_slice(&0u16.to_le_bytes()); // e_shnum
                                                            // Program header at 64: PT_LOAD offset=0 filesz=total.
        bytes[64..68].copy_from_slice(&1u32.to_le_bytes());
        bytes[72..80].copy_from_slice(&0u64.to_le_bytes());
        bytes[96..104].copy_from_slice(&(total as u64).to_le_bytes());
        bytes[104..112].copy_from_slice(&(total as u64).to_le_bytes());
        if !extra.is_empty() {
            bytes[64 + 56..].copy_from_slice(extra);
        }
        bytes
    }

    fn base_key_inputs() -> KeyInputs {
        KeyInputs {
            native_config: None,
            purpose: PURPOSE_GEN1_COMPILE_ENTRY.into(),
            backend: BACKEND_A2R.into(),
            mode: MODE_RELEASE.into(),
            compile_path: COMPILE_PATH_A2R.into(),
            codegen_backend: CODEGEN_BACKEND_RUSTC_LLVM.into(),
            target: "linux/aarch64/aarch64-unknown-linux-gnu".into(),
            abi: "aapcs64-linux-gnu".into(),
            frontend: FRONTEND_SEMANTIC_DRIVER.into(),
            frontend_mode: FRONTEND_MODE_GENERATED.into(),
            handwritten_syntax_files: 0,
            implementation: PRODUCT_IMPLEMENTATION_AXIS.into(),
            execution_target: "aarch64-unknown-linux-gnu".into(),
            provider: "auto".into(),
            owner: "app::main".into(),
            budget: "WORK_OWNED_64MIB".into(),
            quota: 64 << 20,
            modules: vec![("a.at".into(), "fn a() int { return 1 }".into())],
            driver: "fn main() int { return 1 }".into(),
            stdlib: vec![("std.at".into(), "fn s() int { return 2 }".into())],
            lockfile: "lock-v1".into(),
            preparer_digest: "prep-v1".into(),
            compiler_fingerprint: "fp-v1".into(),
            a2r_schema: "a2x-source-packages/1".into(),
            rust_provider: "auto-a2x-rust/0.1.0".into(),
            rust_print_version: "a2x-print/3".into(),
            rustc_identity: "rustc 1.100.1".into(),
            rustc_digest: "rustc-bin-v1".into(),
            rustc_args: vec![
                "--edition".into(),
                "2021".into(),
                "-C".into(),
                "debug-assertions=yes".into(),
                "-C".into(),
                "overflow-checks=yes".into(),
            ],
            linker_identity: "cc 13.3.0 digest".into(),
            runtime_identity: "runtime-v1".into(),
            format_version: CACHE_FORMAT.into(),
        }
    }

    fn test_req(
        cache: Option<PathBuf>,
        output: PathBuf,
        cold: bool,
        bridge: PathBuf,
        worker: PathBuf,
        runtime_identity: &str,
        modules: Vec<(String, String)>,
        policy: IncrementalPolicy,
    ) -> PrepareRequest {
        let mut inputs = base_key_inputs();
        inputs.runtime_identity = runtime_identity.into();
        inputs.modules = modules;
        PrepareRequest {
            output_dir: output,
            cache_root: cache,
            force_cold: cold,
            fingerprint: inputs.compiler_fingerprint.clone(),
            runtime_identity: inputs.runtime_identity.clone(),
            tool_identity: inputs.rustc_identity.clone(),
            rustc_identity_digest: inputs.rustc_digest.clone(),
            linker_identity: inputs.linker_identity.clone(),
            codegen_args: inputs.rustc_args.clone(),
            key_inputs: inputs,
            incremental: policy,
            bridge_source: bridge,
            worker_source: worker,
            compile_exe_name: crate::COMPILE_EXE.into(),
            compile_manifest_name: crate::COMPILE_MANIFEST.into(),
            tools_manifest_name: crate::TOOLS_MANIFEST.into(),
            bridge_exe_name: crate::BRIDGE_EXE.into(),
            worker_exe_name: crate::WORKER_EXE.into(),
            identity_ms: 1,
            notes: Vec::new(),
            identity_children: Vec::new(),
        }
    }

    fn synthetic_host(extra: &[u8]) -> Vec<u8> {
        if crate::WINDOWS_MSVC {
            crate::pe_fixture::synthetic_pe(extra)
        } else {
            synthetic_elf(extra)
        }
    }

    fn write_fixture_dir(tag: &str) -> (PathBuf, PathBuf, PathBuf) {
        let root = crate::scratch(tag);
        let bridge = root.join("bridge-src.exe");
        let worker = root.join("worker-src.exe");
        fs::write(&bridge, synthetic_host(b"AQ01AR01")).unwrap();
        fs::write(&worker, synthetic_host(b"gen1worker/1")).unwrap();
        (root, bridge, worker)
    }

    fn fake_builder(marker: u8) -> impl FnMut(&mut BuildContext<'_>) -> Result<(), String> {
        move |ctx: &mut BuildContext<'_>| {
            let t0 = Instant::now();
            std::thread::sleep(Duration::from_millis(2));
            ctx.timings.gen0_check_ms += t0.elapsed().as_millis().max(1);
            let t1 = Instant::now();
            std::thread::sleep(Duration::from_millis(1));
            fs::create_dir_all(&ctx.generated_dir).unwrap();
            fs::write(ctx.generated_dir.join("main.rs"), b"fn main() {}\n").unwrap();
            ctx.timings.a2r_emit_ms += t1.elapsed().as_millis().max(1);
            let t2 = Instant::now();
            std::thread::sleep(Duration::from_millis(1));
            let bytes = synthetic_host(&[marker, b'C', b'O', b'M', b'P']);
            fs::write(&ctx.compiler_path, bytes).unwrap();
            ctx.timings.rustc_link_ms += t2.elapsed().as_millis().max(1);
            ctx.children.push(serde_json::json!({
                "stage": "rustc",
                "args": ctx.actual_rustc_args,
                "status": "success"
            }));
            Ok(())
        }
    }

    #[test]
    fn native_request_key_binds_cpu_passes_allocator_grants_and_domain() {
        let mut input = base_key_inputs();
        input.native_config = Some(serde_json::json!({
            "experiment":true, "isa":{"features":{"has_lse":"false"},"regalloc_algorithm":"backtracking"},
            "middle_end":{"rules":"off","version":1,"parameters":{}},"requested_caps":["platform.mem"]
        }));
        let key = input.key();
        for (pointer, new) in [
            ("/experiment", serde_json::json!(false)),
            ("/isa/features/has_lse", serde_json::json!("true")),
            ("/isa/regalloc_algorithm", serde_json::json!("single_pass")),
            ("/middle_end/version", serde_json::json!(2)),
            ("/middle_end/parameters", serde_json::json!({"n":1})),
            ("/middle_end/rules", serde_json::Value::Null),
            ("/requested_caps", serde_json::json!([])),
        ] {
            let mut other = input.clone();
            *other
                .native_config
                .as_mut()
                .unwrap()
                .pointer_mut(pointer)
                .unwrap() = new;
            assert_ne!(key, other.key(), "{pointer}");
        }
        let mut sorted = input.clone();
        sorted.native_config.as_mut().unwrap().sort_all_objects();
        assert_eq!(key, sorted.key());
    }

    #[test]
    fn preparation_cache_key_covers_identity_and_ignores_output_locations() {
        let base = base_key_inputs();
        let _key = base.key();
        let mutations: Vec<(&str, KeyInputs)> = vec![
            ("module content", {
                let mut x = base.clone();
                x.modules[0].1.push(' ');
                x
            }),
            ("module order", {
                let mut x = base.clone();
                x.modules = vec![("b.at".into(), "b".into()), ("a.at".into(), "a".into())];
                x
            }),
            ("driver", {
                let mut x = base.clone();
                x.driver.push_str(" ");
                x
            }),
            ("stdlib", {
                let mut x = base.clone();
                x.stdlib[0].1.push('!');
                x
            }),
            ("lock", {
                let mut x = base.clone();
                x.lockfile = "lock-v2".into();
                x
            }),
            ("preparer", {
                let mut x = base.clone();
                x.preparer_digest = "prep-v2".into();
                x
            }),
            ("fingerprint", {
                let mut x = base.clone();
                x.compiler_fingerprint = "fp-v2".into();
                x
            }),
            ("backend", {
                let mut x = base.clone();
                x.backend = "direct-ac".into();
                x
            }),
            ("purpose", {
                let mut x = base.clone();
                x.purpose = "release".into();
                x
            }),
            ("rustc args", {
                let mut x = base.clone();
                x.rustc_args.push("-C".into());
                x.rustc_args.push("opt-level=1".into());
                x
            }),
            ("linker", {
                let mut x = base.clone();
                x.linker_identity = "cc 14".into();
                x
            }),
            ("runtime", {
                let mut x = base.clone();
                x.runtime_identity = "runtime-v2".into();
                x
            }),
            ("format", {
                let mut x = base.clone();
                x.format_version = "gen1-prep-cache/3".into();
                x
            }),
            ("mode", {
                let mut x = base.clone();
                x.mode = MODE_DEBUG.into();
                x
            }),
            ("compile path", {
                let mut x = base.clone();
                x.compile_path = COMPILE_PATH_DIRECT_AC.into();
                x
            }),
            ("codegen backend", {
                let mut x = base.clone();
                x.codegen_backend = CODEGEN_BACKEND_CRANELIFT.into();
                x
            }),
            ("abi", {
                let mut x = base.clone();
                x.abi = "aapcs64/priv-i32-bool-v1".into();
                x
            }),
            ("frontend", {
                let mut x = base.clone();
                x.frontend = "other-frontend".into();
                x
            }),
            ("implementation", {
                let mut x = base.clone();
                x.implementation = "race".into();
                x
            }),
            ("execution target", {
                let mut x = base.clone();
                x.execution_target = "aarch64-unknown-linux-musl".into();
                x
            }),
            ("target", {
                let mut x = base.clone();
                x.target = "windows/x64/x86_64-pc-windows-msvc".into();
                x
            }),
            ("assembly owner", {
                let mut x = base.clone();
                x.owner = "app::other".into();
                x
            }),
            ("budget", {
                let mut x = base.clone();
                x.budget.push('!');
                x
            }),
        ];
        for (label, mutated) in mutations {
            assert_ne!(base.key(), mutated.key(), "key must bind {label}");
        }
        // Incremental path is stripped from effective arguments.
        let mut with_incr = base.clone();
        with_incr.rustc_args.push("-C".into());
        with_incr
            .rustc_args
            .push(format!("incremental={}", "/tmp/round-a/incr"));
        assert_eq!(base.key(), with_incr.key());
    }

    #[test]
    fn preparation_cache_incremental_key_isolates_tool_abi_options_tree_not_edits() {
        let args = vec![
            "--edition".to_string(),
            "2021".to_string(),
            "-C".to_string(),
            "debug-assertions=yes".to_string(),
        ];
        let base = incremental_key("rustc-v1", "linux/aarch64", &args, "/tree/a");
        assert_eq!(
            base,
            incremental_key("rustc-v1", "linux/aarch64", &args, "/tree/a")
        );
        assert_ne!(
            base,
            incremental_key("rustc-v2", "linux/aarch64", &args, "/tree/a")
        );
        assert_ne!(
            base,
            incremental_key("rustc-v1", "linux/amd64", &args, "/tree/a")
        );
        assert_ne!(
            base,
            incremental_key("rustc-v1", "linux/aarch64", &args, "/tree/b")
        );
        let mut opt = args.clone();
        opt.push("-C".into());
        opt.push("opt-level=1".into());
        assert_ne!(
            base,
            incremental_key("rustc-v1", "linux/aarch64", &opt, "/tree/a")
        );
        let mut with_incr = args.clone();
        with_incr.push("-C".into());
        with_incr.push("incremental=/tree/a/incr".into());
        assert_eq!(
            base,
            incremental_key("rustc-v1", "linux/aarch64", &with_incr, "/tree/a")
        );
    }

    #[test]
    fn preparation_cache_rejects_wrong_arch_truncated_and_corrupt_elf() {
        let good = synthetic_elf(b"");
        validate_arm64_linux_elf(&good).unwrap();
        let mut wrong_arch = good.clone();
        wrong_arch[18..20].copy_from_slice(&62u16.to_le_bytes());
        assert!(validate_arm64_linux_elf(&wrong_arch).is_err());
        let truncated = good[..good.len() - 4].to_vec();
        assert!(validate_arm64_linux_elf(&truncated).is_err());
        let short = good[..20].to_vec();
        assert!(validate_arm64_linux_elf(&short).is_err());
        let mut bad_ph = good.clone();
        bad_ph[56..58].copy_from_slice(&5u16.to_le_bytes());
        assert!(validate_arm64_linux_elf(&bad_ph).is_err());
        let mut empty_seg = synthetic_elf(b"");
        empty_seg[96..104].copy_from_slice(&0u64.to_le_bytes());
        assert!(validate_arm64_linux_elf(&empty_seg).is_err());
        let mut wrong_type = good.clone();
        wrong_type[16..18].copy_from_slice(&1u16.to_le_bytes());
        assert!(validate_arm64_linux_elf(&wrong_type).is_err());
    }

    #[test]
    fn preparation_cache_manifest_roundtrip_and_legacy_compat() {
        let legacy = format!(
            "fp\ndig\nruntime\ntool line 1\ntool line 2\nrustc_args=--edition 2021 -C debug-assertions=yes\n"
        );
        let parsed = parse_compile_manifest(&legacy).unwrap();
        assert_eq!(parsed.fingerprint, "fp");
        assert_eq!(parsed.digest, "dig");
        assert_eq!(parsed.runtime_identity, "runtime");
        assert_eq!(parsed.tool_identity, "tool line 1\ntool line 2");
        assert_eq!(
            parsed.rustc_args,
            vec!["--edition", "2021", "-C", "debug-assertions=yes"]
        );
        assert!(parsed.key.is_none());

        let args = vec![
            "--edition".to_string(),
            "2021".to_string(),
            "-C".to_string(),
            "incremental=/x/y".to_string(),
        ];
        let rendered = render_compile_manifest(&CompileManifestFields {
            fingerprint: "fp",
            digest: "dig",
            runtime_identity: "runtime",
            tool_identity: "tool line 1\ntool line 2\n",
            actual_rustc_args: &args,
            key: "key123",
            purpose: PURPOSE_GEN1_COMPILE_ENTRY,
            backend: BACKEND_A2R,
            mode: MODE_RELEASE,
            compile_path: COMPILE_PATH_A2R,
            codegen_backend: CODEGEN_BACKEND_RUSTC_LLVM,
            target: "aarch64-unknown-linux-gnu",
            abi: "aapcs64-linux-gnu",
            frontend: FRONTEND_SEMANTIC_DRIVER,
            frontend_mode: FRONTEND_MODE_GENERATED,
            handwritten_syntax_files: 0,
            implementation: PRODUCT_IMPLEMENTATION_AXIS,
            execution_target: "aarch64-unknown-linux-gnu",
            format: COMPILE_MANIFEST_FORMAT,
            linker_identity: "linker-id",
            rustc_identity_digest: "rustc-id",
        });
        let parsed = parse_compile_manifest(&rendered).unwrap();
        assert_eq!(parsed.key.as_deref(), Some("key123"));
        assert_eq!(parsed.rustc_args, args);
        assert_eq!(parsed.format.as_deref(), Some(COMPILE_MANIFEST_FORMAT));
        assert_eq!(parsed.linker_identity.as_deref(), Some("linker-id"));
        assert_eq!(parsed.mode.as_deref(), Some(MODE_RELEASE));
        assert_eq!(parsed.compile_path.as_deref(), Some(COMPILE_PATH_A2R));
        assert_eq!(
            parsed.codegen_backend.as_deref(),
            Some(CODEGEN_BACKEND_RUSTC_LLVM)
        );
        assert_eq!(parsed.target.as_deref(), Some("aarch64-unknown-linux-gnu"));
        assert_eq!(parsed.abi.as_deref(), Some("aapcs64-linux-gnu"));

        let legacy_tools = format!("ace-aac-bridge\nbdig\n/bsrc\ngen1-worker\nwdig\n/wsrc");
        let parsed_tools = parse_tools_manifest(&legacy_tools).unwrap();
        assert_eq!(parsed_tools.bridge.digest, "bdig");
        assert_eq!(parsed_tools.worker.digest, "wdig");
        assert!(parsed_tools.compiler_key.is_none());
        assert!(parsed_tools.mode.is_none());
        let bad = format!("{legacy_tools}\nprotocol ace-aac-bridge wrong-proto\n");
        assert!(parse_tools_manifest(&bad).is_err());
    }

    #[test]
    fn preparation_cache_hit_reuses_compiler_skips_stages_and_rewrites_tools() {
        let (root, bridge, worker) = write_fixture_dir("prep-cache-hit");
        let cache = root.join("cache");
        let out1 = root.join("r1");
        let out2 = root.join("r2");
        let build_count = Arc::new(AtomicUsize::new(0));
        let req1 = test_req(
            Some(cache.clone()),
            out1.clone(),
            false,
            bridge.clone(),
            worker.clone(),
            "runtime-v1",
            base_key_inputs().modules,
            IncrementalPolicy::Disabled,
        );
        let counter = build_count.clone();
        let r1 = prepare_with_cache(&req1, move |ctx| {
            counter.fetch_add(1, Ordering::SeqCst);
            fake_builder(1)(ctx)
        })
        .unwrap();
        assert!(!r1.cache_hit);
        assert_eq!(build_count.load(Ordering::SeqCst), 1);
        assert!(r1.timings.gen0_check_ms > 0);
        assert!(out1.join(crate::COMPILE_EXE).is_file());
        validate_tools_dir(&out1, Some(&r1.key), Some(MODE_RELEASE)).unwrap();

        // Replace the worker with a different but protocol-compatible image.
        let alt_worker = root.join("worker-alt.exe");
        fs::write(&alt_worker, synthetic_host(b"gen1worker/1-alt")).unwrap();
        let alt_digest = blake3::hash(&fs::read(&alt_worker).unwrap())
            .to_hex()
            .to_string();
        let req2 = test_req(
            Some(cache.clone()),
            out2.clone(),
            false,
            bridge,
            alt_worker,
            "runtime-v1",
            base_key_inputs().modules,
            IncrementalPolicy::Disabled,
        );
        let counter = build_count.clone();
        let r2 = prepare_with_cache(&req2, move |ctx| {
            counter.fetch_add(1, Ordering::SeqCst);
            fake_builder(2)(ctx)
        })
        .unwrap();
        assert!(r2.cache_hit, "compiler must be reused");
        assert_eq!(build_count.load(Ordering::SeqCst), 1);
        assert_eq!(r2.timings.gen0_check_ms, 0);
        assert_eq!(r2.timings.a2r_emit_ms, 0);
        assert_eq!(r2.timings.rustc_link_ms, 0);
        assert_eq!(r2.key, r1.key);
        assert_eq!(
            fs::read(out2.join(crate::COMPILE_EXE)).unwrap(),
            fs::read(out1.join(crate::COMPILE_EXE)).unwrap()
        );
        assert_eq!(r2.receipt["skipped_stages"].as_array().unwrap().len(), 3);
        let producing_total = r1.receipt["timings"]["total_ms"].as_u64().unwrap();
        assert!(producing_total > 0, "producing total_ms must be recorded");
        let entry_receipt: serde_json::Value = serde_json::from_str(
            &fs::read_to_string(cache.join("entries").join(&r1.key).join(CACHE_RECEIPT_FILE))
                .unwrap(),
        )
        .unwrap();
        assert_eq!(
            entry_receipt["timings"]["total_ms"].as_u64(),
            Some(producing_total)
        );
        assert_eq!(
            r2.receipt["produced_by"]["timings"]["total_ms"].as_u64(),
            Some(producing_total),
            "hit receipt must carry the producing entry's complete timing"
        );
        assert_eq!(
            r2.receipt["produced_by"]["timings"]["publish_ms"],
            entry_receipt["timings"]["publish_ms"]
        );
        assert_eq!(
            r2.receipt["produced_by"]["timings"]["publish_ms"],
            r1.receipt["timings"]["publish_ms"]
        );
        let tools = fs::read_to_string(out2.join(crate::TOOLS_MANIFEST)).unwrap();
        let parsed_tools = parse_tools_manifest(&tools).unwrap();
        assert_eq!(parsed_tools.worker.digest, alt_digest);
        assert_eq!(parsed_tools.compiler_key.as_deref(), Some(r2.key.as_str()));
        assert_eq!(parsed_tools.mode.as_deref(), Some(MODE_RELEASE));
        validate_tools_dir(&out2, Some(&r2.key), Some(MODE_RELEASE)).unwrap();
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn preparation_cache_edit_invalidates_and_cold_rebuilds_same_path() {
        let (root, bridge, worker) = write_fixture_dir("prep-cache-edit");
        let cache = root.join("cache");
        let mut modules = base_key_inputs().modules;
        let first = test_req(
            Some(cache.clone()),
            root.join("r1"),
            false,
            bridge.clone(),
            worker.clone(),
            "runtime-v1",
            modules.clone(),
            IncrementalPolicy::Disabled,
        );
        let r1 = prepare_with_cache(&first, fake_builder(1)).unwrap();

        modules[0].1.push_str("// edited");
        let edited = test_req(
            Some(cache.clone()),
            root.join("r2"),
            false,
            bridge.clone(),
            worker.clone(),
            "runtime-v1",
            modules,
            IncrementalPolicy::Disabled,
        );
        let r2 = prepare_with_cache(&edited, fake_builder(2)).unwrap();
        assert!(!r2.cache_hit);
        assert_ne!(r1.key, r2.key);
        assert_ne!(
            fs::read(root.join("r1").join(crate::COMPILE_EXE)).unwrap(),
            fs::read(root.join("r2").join(crate::COMPILE_EXE)).unwrap()
        );
        let reedited = test_req(
            Some(cache.clone()),
            root.join("r3"),
            false,
            bridge.clone(),
            worker.clone(),
            "runtime-v1",
            base_key_inputs().modules,
            IncrementalPolicy::Disabled,
        );
        let r3 = prepare_with_cache(&reedited, fake_builder(3)).unwrap();
        assert!(r3.cache_hit, "restored input must hit the original entry");
        assert_eq!(r3.key, r1.key);

        // Forced cold build restores all stages and replaces the entry.
        let cold = test_req(
            Some(cache.clone()),
            root.join("r4"),
            true,
            bridge,
            worker,
            "runtime-v1",
            base_key_inputs().modules,
            IncrementalPolicy::Disabled,
        );
        let r4 = prepare_with_cache(&cold, fake_builder(4)).unwrap();
        assert!(!r4.cache_hit);
        assert!(r4.timings.gen0_check_ms > 0);
        assert!(r4.timings.a2r_emit_ms > 0);
        assert!(r4.timings.rustc_link_ms > 0);
        assert!(r4.receipt["skipped_stages"].as_array().unwrap().is_empty());
        let after = test_req(
            Some(cache.clone()),
            root.join("r5"),
            false,
            root.join("missing-bridge"),
            root.join("missing-worker"),
            "runtime-v1",
            base_key_inputs().modules,
            IncrementalPolicy::Disabled,
        );
        // Missing tools must refuse before touching the cache.
        assert!(prepare_with_cache(&after, fake_builder(5)).is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn preparation_cache_corrupt_entry_is_refused_rebuilds_and_records_evidence() {
        let (root, bridge, worker) = write_fixture_dir("prep-cache-corrupt");
        let cache = root.join("cache");
        let req = |out: &str| {
            test_req(
                Some(cache.clone()),
                root.join(out),
                false,
                bridge.clone(),
                worker.clone(),
                "runtime-v1",
                base_key_inputs().modules,
                IncrementalPolicy::Disabled,
            )
        };
        let r1 = prepare_with_cache(&req("r1"), fake_builder(1)).unwrap();
        let entry = cache.join("entries").join(&r1.key);
        // Corrupt the cached compiler bytes while keeping the manifest.
        let mut bytes = fs::read(entry.join(CACHE_COMPILER_FILE)).unwrap();
        bytes.push(0);
        fs::write(entry.join(CACHE_COMPILER_FILE), bytes).unwrap();
        let r2 = prepare_with_cache(&req("r2"), fake_builder(2)).unwrap();
        assert!(!r2.cache_hit);
        assert!(!r2.receipt["cache_refusals"].as_array().unwrap().is_empty());
        assert!(r2.receipt["quarantined_entries"].as_array().unwrap()[0]
            .as_str()
            .unwrap()
            .contains("reason:"));
        validate_tools_dir(&root.join("r2"), Some(&r2.key), Some(MODE_RELEASE)).unwrap();
        let r3 = prepare_with_cache(&req("r3"), fake_builder(3)).unwrap();
        assert!(r3.cache_hit, "rebuilt entry must be reusable");
        let valid = read_cached_entry(&entry, &ExpectedEntry::from_request(&req("r4"))).unwrap();
        assert_eq!(
            valid.compiler,
            fs::read(root.join("r3").join(crate::COMPILE_EXE)).unwrap()
        );

        // A forged manifest digest must also be refused before consumption.
        let text = fs::read_to_string(entry.join(CACHE_MANIFEST_FILE)).unwrap();
        fs::write(entry.join(CACHE_MANIFEST_FILE), format!("{text}\n")).unwrap();
        // Only trailing newline: still valid. Now replace the digest line.
        let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
        lines[1] = "0".repeat(64);
        fs::write(entry.join(CACHE_MANIFEST_FILE), lines.join("\n")).unwrap();
        let r5 = prepare_with_cache(&req("r5"), fake_builder(5)).unwrap();
        assert!(!r5.cache_hit);
        assert!(!r5.receipt["cache_refusals"].as_array().unwrap().is_empty());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn preparation_cache_failed_publish_preserves_previous_good_and_no_partial_round() {
        let (root, bridge, worker) = write_fixture_dir("prep-cache-fault");
        let cache = root.join("cache");
        let req = |out: &str, cold: bool| {
            test_req(
                Some(cache.clone()),
                root.join(out),
                cold,
                bridge.clone(),
                worker.clone(),
                "runtime-v1",
                base_key_inputs().modules,
                IncrementalPolicy::Disabled,
            )
        };
        let r1 = prepare_with_cache(&req("r1", false), fake_builder(1)).unwrap();
        for fault in ["entry-write", "round-publish"] {
            let failed = super::fault_tests::prepare_with_fault(
                &req("failed", true),
                fake_builder(9),
                fault,
            );
            assert!(failed.is_err(), "fault {fault} must fail");
            assert!(
                !root.join("failed").exists(),
                "fault {fault} must not publish a partial round"
            );
            let hit =
                prepare_with_cache(&req(&format!("hit-{fault}"), false), fake_builder(8)).unwrap();
            assert!(hit.cache_hit, "previous good entry must survive {fault}");
            assert_eq!(hit.key, r1.key);
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn preparation_cache_concurrent_same_key_builds_once_and_both_get_complete_rounds() {
        let (root, bridge, worker) = write_fixture_dir("prep-cache-concurrent");
        let cache = root.join("cache");
        let counter = Arc::new(AtomicUsize::new(0));
        let mut handles = Vec::new();
        for i in 0..2 {
            let root = root.clone();
            let cache = cache.clone();
            let bridge = bridge.clone();
            let worker = worker.clone();
            let counter = counter.clone();
            handles.push(std::thread::spawn(move || {
                let req = test_req(
                    Some(cache),
                    root.join(format!("out-{i}")),
                    false,
                    bridge,
                    worker,
                    "runtime-v1",
                    base_key_inputs().modules,
                    IncrementalPolicy::Disabled,
                );
                let c = counter.clone();
                prepare_with_cache(&req, move |ctx| {
                    c.fetch_add(1, Ordering::SeqCst);
                    std::thread::sleep(Duration::from_millis(60));
                    fake_builder(7)(ctx)
                })
            }));
        }
        let results: Vec<PrepareReport> = handles
            .into_iter()
            .map(|h| h.join().unwrap().unwrap())
            .collect();
        assert_eq!(
            counter.load(Ordering::SeqCst),
            1,
            "only one process/thread may build the missing key"
        );
        let hits = results.iter().filter(|r| r.cache_hit).count();
        assert_eq!(hits, 1, "the waiter must reuse the published entry");
        for (i, r) in results.iter().enumerate() {
            let out = root.join(format!("out-{i}"));
            validate_tools_dir(&out, Some(&r.key), Some(MODE_RELEASE)).unwrap();
            assert_eq!(r.key, results[0].key);
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn preparation_cache_bad_tools_refuse_before_consumption_and_recover() {
        let (root, bridge, worker) = write_fixture_dir("prep-cache-tools");
        let cache = root.join("cache");
        let req = |bridge: PathBuf, worker: PathBuf, out: &str| {
            test_req(
                Some(cache.clone()),
                root.join(out),
                false,
                bridge,
                worker,
                "runtime-v1",
                base_key_inputs().modules,
                IncrementalPolicy::Disabled,
            )
        };
        // Reject foreign machines and truncated host images before publishing.
        if crate::SPARK || crate::WINDOWS_MSVC {
            let wrong_arch = root.join("bridge-wrong-arch.exe");
            let mut bytes = synthetic_host(b"AQ01AR01");
            if crate::WINDOWS_MSVC {
                bytes[0x44..0x46].copy_from_slice(&0xaa64u16.to_le_bytes());
            } else {
                bytes[18..20].copy_from_slice(&62u16.to_le_bytes());
            }
            fs::write(&wrong_arch, bytes).unwrap();
            assert!(prepare_with_cache(
                &req(wrong_arch, worker.clone(), "r-badarch"),
                fake_builder(1)
            )
            .is_err());
            assert!(!root.join("r-badarch").exists());
            let truncated = root.join("worker-truncated.exe");
            let b = synthetic_host(b"gen1worker/1");
            fs::write(&truncated, &b[..b.len() - 5]).unwrap();
            assert!(prepare_with_cache(
                &req(bridge.clone(), truncated, "r-trunc"),
                fake_builder(1)
            )
            .is_err());
            assert!(!root.join("r-trunc").exists());
        }
        // Same protocol but wrong marker (not compatible).
        let bad_proto = root.join("worker-bad-proto.exe");
        fs::write(&bad_proto, synthetic_host(b"other/1")).unwrap();
        assert!(prepare_with_cache(
            &req(bridge.clone(), bad_proto, "r-badproto"),
            fake_builder(1)
        )
        .is_err());
        assert!(!root.join("r-badproto").exists());
        // Valid tools recover and build.
        let r = prepare_with_cache(
            &req(bridge.clone(), worker.clone(), "r-good"),
            fake_builder(1),
        )
        .unwrap();
        assert!(!r.cache_hit);
        // Forged digest in the published tools manifest must be refused by the
        // consumer-side validator (and by prepared_worker/prepared_bridge).
        let manifest = fs::read_to_string(root.join("r-good").join(crate::TOOLS_MANIFEST)).unwrap();
        let lines: Vec<String> = manifest.lines().map(str::to_owned).collect();
        let mut wrong = lines.clone();
        wrong[1] = "f".repeat(64);
        fs::write(
            root.join("r-good").join(crate::TOOLS_MANIFEST),
            wrong.join("\n"),
        )
        .unwrap();
        assert!(
            validate_tools_dir(&root.join("r-good"), Some(&r.key), Some(MODE_RELEASE)).is_err()
        );
        fs::write(root.join("r-good").join(crate::TOOLS_MANIFEST), manifest).unwrap();
        validate_tools_dir(&root.join("r-good"), Some(&r.key), Some(MODE_RELEASE)).unwrap();
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn preparation_cache_receipt_records_stage_timing_and_incremental_policy() {
        let (root, bridge, worker) = write_fixture_dir("prep-cache-receipt");
        let cache = root.join("cache");
        let policy = IncrementalPolicy::CacheIsolated {
            root: cache.join("incr"),
            isolation_key: "iso-test".into(),
        };
        let req = test_req(
            Some(cache.clone()),
            root.join("r1"),
            false,
            bridge.clone(),
            worker.clone(),
            "runtime-v1",
            base_key_inputs().modules,
            policy,
        );
        let r1 = prepare_with_cache(&req, fake_builder(1)).unwrap();
        assert!(r1.receipt["timings"]["gen0_check_ms"].is_number());
        assert!(r1.receipt["timings"]["a2r_emit_ms"].is_number());
        assert!(r1.receipt["timings"]["rustc_link_ms"].is_number());
        assert_eq!(r1.receipt["backend"], "a2r");
        assert_eq!(r1.receipt["purpose"], PURPOSE_GEN1_COMPILE_ENTRY);
        assert_eq!(r1.receipt["mode"], MODE_RELEASE);
        assert_eq!(r1.receipt["compile_path"], COMPILE_PATH_A2R);
        assert_eq!(r1.receipt["codegen_backend"], CODEGEN_BACKEND_RUSTC_LLVM);
        assert_eq!(r1.receipt["comparison_only"], false);
        let dir = r1.receipt["incremental_dir"].as_str().unwrap().to_owned();
        assert!(dir.ends_with("iso-test"));
        assert!(Path::new(&dir).is_dir());
        // Hit receipt records skipped stages and no incremental invocation.
        let hit_req = test_req(
            Some(cache.clone()),
            root.join("r2"),
            false,
            bridge,
            worker,
            "runtime-v1",
            base_key_inputs().modules,
            IncrementalPolicy::Disabled,
        );
        let r2 = prepare_with_cache(&hit_req, fake_builder(2)).unwrap();
        assert!(r2.cache_hit);
        assert_eq!(r2.receipt["incremental_dir"], serde_json::Value::Null);
        assert_eq!(r2.receipt["skipped_stages"].as_array().unwrap().len(), 3);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn preparation_cache_other_codegen_args_do_not_reuse_final_artifact() {
        let (root, bridge, worker) = write_fixture_dir("prep-cache-args");
        let cache = root.join("cache");
        let fine_req = |out: &str| {
            test_req(
                Some(cache.clone()),
                root.join(out),
                false,
                bridge.clone(),
                worker.clone(),
                "runtime-v1",
                base_key_inputs().modules,
                IncrementalPolicy::Disabled,
            )
        };
        let r1 = prepare_with_cache(&fine_req("r1"), fake_builder(1)).unwrap();
        let mut opt_req = fine_req("opt");
        opt_req.codegen_args.push("-C".into());
        opt_req.codegen_args.push("opt-level=1".into());
        opt_req.key_inputs.rustc_args = opt_req.codegen_args.clone();
        assert_ne!(
            opt_req.key_inputs.key(),
            r1.key,
            "explicit LLVM optimization arguments must isolate the final key"
        );
        // Simulate an entry under the original key carrying different
        // effective LLVM arguments (for example a mislabelled release build).
        let entry = cache.join("entries").join(&r1.key);
        let manifest = fs::read_to_string(entry.join(CACHE_MANIFEST_FILE)).unwrap();
        let parsed_fields = parse_compile_manifest(&manifest).unwrap();
        let mut parsed = parsed_fields.clone();
        parsed.rustc_args.push("-C".into());
        parsed.rustc_args.push("opt-level=1".into());
        let abi = parsed.abi.clone().unwrap_or_default();
        let path = parsed.compile_path.clone().unwrap_or_default();
        let backend_name = parsed.codegen_backend.clone().unwrap_or_default();
        let mode = parsed.mode.clone().unwrap_or_default();
        let target = parsed.target.clone().unwrap_or_default();
        let frontend = parsed.frontend.clone().unwrap_or_default();
        let frontend_mode = parsed
            .frontend_mode
            .clone()
            .unwrap_or_else(|| FRONTEND_MODE_GENERATED.to_owned());
        let handwritten_syntax_files = parsed.handwritten_syntax_files.unwrap_or(0);
        let implementation = parsed.implementation.clone().unwrap_or_default();
        let execution_target = parsed.execution_target.clone().unwrap_or_default();
        let purpose = parsed.purpose.clone().unwrap_or_default();
        let manifest_backend = parsed.backend.clone().unwrap_or_default();
        let linker_identity = parsed.linker_identity.clone().unwrap_or_default();
        let rustc_identity_digest = parsed.rustc_identity_digest.clone().unwrap_or_default();
        let rendered = render_compile_manifest(&CompileManifestFields {
            fingerprint: &parsed.fingerprint,
            digest: &parsed.digest,
            runtime_identity: &parsed.runtime_identity,
            tool_identity: &parsed.tool_identity,
            actual_rustc_args: &parsed.rustc_args,
            key: &r1.key,
            purpose: &purpose,
            backend: &manifest_backend,
            mode: &mode,
            compile_path: &path,
            codegen_backend: &backend_name,
            target: &target,
            abi: &abi,
            frontend: &frontend,
            frontend_mode: &frontend_mode,
            handwritten_syntax_files,
            implementation: &implementation,
            execution_target: &execution_target,
            format: COMPILE_MANIFEST_FORMAT,
            linker_identity: &linker_identity,
            rustc_identity_digest: &rustc_identity_digest,
        });
        fs::write(entry.join(CACHE_MANIFEST_FILE), rendered).unwrap();
        let r2 = prepare_with_cache(&fine_req("r2"), fake_builder(2)).unwrap();
        assert!(
            !r2.cache_hit,
            "mismatched effective args must not be consumed"
        );
        assert!(r2.receipt["cache_refusals"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v.as_str().unwrap().contains("rustc arguments mismatch")));
        fs::remove_dir_all(root).unwrap();
    }

    fn debug_request(
        cache: PathBuf,
        out: PathBuf,
        bridge: PathBuf,
        worker: PathBuf,
        linker_identity: &str,
    ) -> PrepareRequest {
        let mut req = test_req(
            Some(cache),
            out,
            false,
            bridge,
            worker,
            "runtime-v1",
            base_key_inputs().modules,
            IncrementalPolicy::Disabled,
        );
        req.key_inputs.purpose = PURPOSE_GEN1_COMPILE_ENTRY.into();
        req.key_inputs.backend = BACKEND_DIRECT_AC.into();
        req.key_inputs.mode = MODE_DEBUG.into();
        req.key_inputs.compile_path = COMPILE_PATH_DIRECT_AC.into();
        req.key_inputs.codegen_backend = CODEGEN_BACKEND_CRANELIFT.into();
        req.key_inputs.abi = "aapcs64/priv-i32-bool-v1".into();
        req.key_inputs.rustc_args = Vec::new();
        req.key_inputs.rustc_identity = "not-used".into();
        req.key_inputs.rustc_digest = "none".into();
        req.key_inputs.a2r_schema = "not-used".into();
        req.key_inputs.rust_provider = "not-used".into();
        req.key_inputs.rust_print_version = "not-used".into();
        req.key_inputs.linker_identity = linker_identity.into();
        req.linker_identity = linker_identity.into();
        req.tool_identity = format!("direct-ac-cranelift|linker={linker_identity}");
        req.rustc_identity_digest = "none".into();
        req.codegen_args = Vec::new();
        req
    }

    #[test]
    fn preparation_cache_modes_are_isolated_and_default_debug_reuses_explicit_debug() {
        let (root, bridge, worker) = write_fixture_dir("prep-cache-modes");
        let cache = root.join("cache");
        let dbg1 = debug_request(
            cache.clone(),
            root.join("d1"),
            bridge.clone(),
            worker.clone(),
            "ld.lld-v1",
        );
        let r1 = prepare_with_cache(&dbg1, fake_builder(1)).unwrap();
        assert!(!r1.cache_hit);
        // Omitted mode and explicit debug resolve to the same request/key.
        let dbg2 = debug_request(
            cache.clone(),
            root.join("d2"),
            bridge.clone(),
            worker.clone(),
            "ld.lld-v1",
        );
        assert_eq!(dbg1.key_inputs.key(), dbg2.key_inputs.key());
        let r2 = prepare_with_cache(&dbg2, fake_builder(2)).unwrap();
        assert!(
            r2.cache_hit,
            "explicit debug must reuse the default-debug entry"
        );
        assert_eq!(r2.key, r1.key);
        let rel1 = test_req(
            Some(cache.clone()),
            root.join("rel1"),
            false,
            bridge.clone(),
            worker.clone(),
            "runtime-v1",
            base_key_inputs().modules,
            IncrementalPolicy::Disabled,
        );
        let r3 = prepare_with_cache(&rel1, fake_builder(3)).unwrap();
        assert!(!r3.cache_hit, "release must not hit the debug entry");
        assert_ne!(r3.key, r1.key);
        let rel2 = test_req(
            Some(cache.clone()),
            root.join("rel2"),
            false,
            bridge.clone(),
            worker.clone(),
            "runtime-v1",
            base_key_inputs().modules,
            IncrementalPolicy::Disabled,
        );
        let r4 = prepare_with_cache(&rel2, fake_builder(4)).unwrap();
        assert!(r4.cache_hit, "release reuses its own entry");
        assert_eq!(r4.key, r3.key);
        // Same debug mode but a changed backend/linker identity must miss.
        let dbg_changed = debug_request(
            cache.clone(),
            root.join("d3"),
            bridge.clone(),
            worker.clone(),
            "ld.lld-v2",
        );
        assert_ne!(dbg1.key_inputs.key(), dbg_changed.key_inputs.key());
        let r5 = prepare_with_cache(&dbg_changed, fake_builder(5)).unwrap();
        assert!(!r5.cache_hit);
        assert_ne!(r5.key, r1.key);
        // Same release mode but a changed optimization argument must miss.
        let mut rel_opt = test_req(
            Some(cache.clone()),
            root.join("rel3"),
            false,
            bridge,
            worker,
            "runtime-v1",
            base_key_inputs().modules,
            IncrementalPolicy::Disabled,
        );
        rel_opt.codegen_args.push("-C".into());
        rel_opt.codegen_args.push("opt-level=1".into());
        rel_opt.key_inputs.rustc_args = rel_opt.codegen_args.clone();
        assert_ne!(rel_opt.key_inputs.key(), rel1.key_inputs.key());
        let r6 = prepare_with_cache(&rel_opt, fake_builder(6)).unwrap();
        assert!(!r6.cache_hit);
        assert!(cache.join("entries").join(&r1.key).is_dir());
        assert!(cache.join("entries").join(&r3.key).is_dir());
        fs::remove_dir_all(root).unwrap();
    }
}
