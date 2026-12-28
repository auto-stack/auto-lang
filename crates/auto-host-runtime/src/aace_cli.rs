//! PLAN-1510 (M8 A4): neutral AACE candidate SDK manifest contract, strict
//! fail-closed validation, CLI command taxonomy, and cross-track cache
//! namespace isolation (`auto-host-runtime`).
//!
//! Architectural boundaries:
//! - Lives in the neutral host runtime crate (`auto-host-runtime`, L04).
//! - ZERO Cargo or source dependency on RACE host, compiler, VM, transpiler,
//!   or transition frontend crates.
//! - Never probes disk to guess an implementation; default product execution
//!   remains RACE when `--ace-impl` is omitted (see [`crate::ace_impl`]).

use std::collections::BTreeSet;
use std::fmt;
use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::ace_impl::AceImplChoice;

/// Frozen schema identifier for the M8 relocatable offline AACE SDK manifest.
pub const AACE_SDK_MANIFEST_SCHEMA: &str = "m8.aace-sdk/1";

/// Required Spark Linux ARM64 target triple for M8 candidate SDKs.
pub const AACE_TARGET_TRIPLE_SPARK_ARM64: &str = "aarch64-unknown-linux-gnu";
pub const AACE_TARGET_TRIPLE_WINDOWS_X64: &str = "x86_64-pc-windows-msvc";

/// Native consumption is selected by the binary's host, never by package claims.
pub const AACE_HOST_TARGET: &str =
    if cfg!(all(windows, target_arch = "x86_64", target_env = "msvc")) {
        AACE_TARGET_TRIPLE_WINDOWS_X64
    } else if cfg!(all(
        target_os = "linux",
        target_arch = "aarch64",
        target_env = "gnu"
    )) {
        AACE_TARGET_TRIPLE_SPARK_ARM64
    } else {
        ""
    };

/// Required generated frontend mode for M8 clean-closure AACE SDKs.
pub const AACE_FRONTEND_MODE_GENERATED: &str = "generated-auto-av";

/// Required product default policy recorded inside every M8 SDK manifest.
pub const AACE_DEFAULT_PRODUCT_IMPL: &str = "RACE";

/// ELF `e_machine` constant for AArch64 (`EM_AARCH64`).
pub const ELF_MACHINE_AARCH64: u16 = 183;

/// ELF `e_machine` constant for x86-64 (`EM_X86_64`), rejected on Spark ARM64.
pub const ELF_MACHINE_X86_64: u16 = 62;

/// Canonical manifest filename at the root of an offline AACE SDK directory.
pub const AACE_SDK_MANIFEST_FILENAME: &str = "sdk-manifest.json";

/// Named fail-closed error emitted during AACE SDK manifest or cache validation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AaceCliError {
    pub code: String,
    pub message: String,
}

impl AaceCliError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        AaceCliError {
            code: code.into(),
            message: message.into(),
        }
    }
}

impl fmt::Display for AaceCliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for AaceCliError {}

/// Explicit product subcommands exposed by the M8 clean-closure AACE CLI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AaceCliCommand {
    /// Multi-module project verification (`aac` project check, zero Rust project host).
    Check,
    /// Multi-module project compile (`aac`) + pure-Auto bytecode execution (`aav`).
    Run,
    /// Multi-module project compile (`aac`) + native static ARM64 ELF64 link (`ace-aac-bridge` + `ld.lld`).
    Build,
    /// Multi-module project verification (`aac`) + pure-Auto Rust emission (`aa2r`).
    EmitRust,
    /// Offline grammar/dialect 5-module frontend regeneration (`auto-parser-auto`).
    GenFrontend,
}

impl AaceCliCommand {
    pub const fn as_str(self) -> &'static str {
        match self {
            AaceCliCommand::Check => "check",
            AaceCliCommand::Run => "run",
            AaceCliCommand::Build => "build",
            AaceCliCommand::EmitRust => "emit-rust",
            AaceCliCommand::GenFrontend => "gen-frontend",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, AaceCliError> {
        match raw {
            "check" => Ok(AaceCliCommand::Check),
            "run" => Ok(AaceCliCommand::Run),
            "build" => Ok(AaceCliCommand::Build),
            "emit-rust" => Ok(AaceCliCommand::EmitRust),
            "gen-frontend" => Ok(AaceCliCommand::GenFrontend),
            other => Err(AaceCliError::new(
                "aace.cli/unknown-command",
                format!(
                    "unknown command `{other}`; expected `check`, `run`, `build`, `emit-rust`, or `gen-frontend`"
                ),
            )),
        }
    }
}

impl fmt::Display for AaceCliCommand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Integrity-pinned relative file descriptor inside an offline AACE SDK.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AaceSdkFileEntry {
    pub rel_path: String,
    pub sha256: String,
    pub size_bytes: u64,
    #[serde(default)]
    pub executable: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub elf_machine: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub static_elf: Option<bool>,
}

/// Required core tool executables shipped inside an `m8.aace-sdk/1` package.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AaceSdkTools {
    pub aac: AaceSdkFileEntry,
    pub ace_aac_bridge: AaceSdkFileEntry,
    pub aav: AaceSdkFileEntry,
    pub aa2r: AaceSdkFileEntry,
    pub auto_parser_auto: AaceSdkFileEntry,
}

/// Cross-track cache isolation policy embedded in `sdk-manifest.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AaceSdkCachePolicy {
    pub ace_impl: String,
    pub shared_with_race: bool,
    pub aace_cache_namespace_prefix: String,
    pub race_cache_namespace: String,
}

/// Complete `m8.aace-sdk/1` relocatable offline AACE SDK manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AaceSdkManifest {
    pub schema: String,
    pub sdk_version: String,
    pub sdk_digest: String,
    pub target_triple: String,
    pub frontend_mode: String,
    pub frontend_profile: String,
    pub frontend_digest: String,
    pub stdlib_digest: String,
    pub handwritten_syntax_files: u64,
    pub race_crates_count: u64,
    pub default_product_impl: String,
    pub tools: AaceSdkTools,
    pub frontend_files: Vec<AaceSdkFileEntry>,
    pub stdlib_files: Vec<AaceSdkFileEntry>,
    pub runtime_archives: Vec<AaceSdkFileEntry>,
    #[serde(default)]
    pub grammar_files: Vec<AaceSdkFileEntry>,
    pub cache_isolation: AaceSdkCachePolicy,
}

/// Validated handle to a verified offline AACE SDK directory on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedAaceSdk {
    pub sdk_root: PathBuf,
    pub manifest: AaceSdkManifest,
    pub aac_path: PathBuf,
    pub bridge_path: PathBuf,
    pub aav_path: PathBuf,
    pub aa2r_path: PathBuf,
    pub auto_parser_auto_path: PathBuf,
    pub collections_runtime_path: PathBuf,
}

/// Deterministic, RACE-disjoint cache namespace bound to AACE execution identity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AaceCacheNamespace {
    pub ace_impl: AceImplChoice,
    pub sdk_digest: String,
    pub frontend_digest: String,
    pub target_triple: String,
    pub cache_key: String,
    pub cache_dir: PathBuf,
}

/// Neutral BLAKE3 digest helper (backed by workspace `blake3`).
pub fn blake3_hash_bytes(data: &[u8]) -> [u8; 32] {
    *blake3::hash(data).as_bytes()
}

/// Compute lowercase 64-hex SHA-256 of an in-memory byte slice.
pub fn sha256_bytes_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

/// Compute lowercase 64-hex SHA-256 and byte length of a file on disk.
pub fn sha256_file_hex(path: &Path) -> Result<(String, u64), AaceCliError> {
    let mut file = fs::File::open(path).map_err(|e| {
        AaceCliError::new(
            "aace.sdk/missing-file",
            format!("cannot open SDK file {}: {e}", path.display()),
        )
    })?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 65536];
    let mut total: u64 = 0;
    loop {
        let n = file.read(&mut buf).map_err(|e| {
            AaceCliError::new(
                "aace.sdk/io-error",
                format!("cannot read SDK file {}: {e}", path.display()),
            )
        })?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        total += n as u64;
    }
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut hex, "{b:02x}");
    }
    Ok((hex, total))
}

fn is_hex64(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Compute canonical aggregate SHA-256 over a sorted list of `(rel_path, sha256)` pairs.
pub fn aggregate_entries_sha256(entries: &[AaceSdkFileEntry]) -> String {
    let mut pairs: Vec<(&str, &str)> = entries
        .iter()
        .map(|e| (e.rel_path.as_str(), e.sha256.as_str()))
        .collect();
    pairs.sort_unstable();
    let mut hasher = Sha256::new();
    for (rel, sha) in pairs {
        hasher.update(rel.as_bytes());
        hasher.update(b"\t");
        hasher.update(sha.as_bytes());
        hasher.update(b"\n");
    }
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut hex, "{b:02x}");
    }
    hex
}

/// Compute canonical `sdk_digest` over all identity-bearing manifest fields and files.
pub fn compute_sdk_digest(manifest: &AaceSdkManifest) -> String {
    let mut hasher = Sha256::new();
    for (k, v) in [
        ("schema", manifest.schema.as_str()),
        ("sdk_version", manifest.sdk_version.as_str()),
        ("target_triple", manifest.target_triple.as_str()),
        ("frontend_mode", manifest.frontend_mode.as_str()),
        ("frontend_profile", manifest.frontend_profile.as_str()),
        ("frontend_digest", manifest.frontend_digest.as_str()),
        ("stdlib_digest", manifest.stdlib_digest.as_str()),
        (
            "default_product_impl",
            manifest.default_product_impl.as_str(),
        ),
    ] {
        hasher.update(k.as_bytes());
        hasher.update(b"=");
        hasher.update(v.as_bytes());
        hasher.update(b"\n");
    }
    for (label, entry) in [
        ("tool.aac", &manifest.tools.aac),
        ("tool.ace_aac_bridge", &manifest.tools.ace_aac_bridge),
        ("tool.aav", &manifest.tools.aav),
        ("tool.aa2r", &manifest.tools.aa2r),
        ("tool.auto_parser_auto", &manifest.tools.auto_parser_auto),
    ] {
        hasher.update(label.as_bytes());
        hasher.update(b"\t");
        hasher.update(entry.rel_path.as_bytes());
        hasher.update(b"\t");
        hasher.update(entry.sha256.as_bytes());
        hasher.update(b"\n");
    }
    for (group, entries) in [
        ("frontend", manifest.frontend_files.as_slice()),
        ("stdlib", manifest.stdlib_files.as_slice()),
        ("runtime", manifest.runtime_archives.as_slice()),
        ("grammar", manifest.grammar_files.as_slice()),
    ] {
        hasher.update(group.as_bytes());
        hasher.update(b"=");
        hasher.update(aggregate_entries_sha256(entries).as_bytes());
        hasher.update(b"\n");
    }
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut hex, "{b:02x}");
    }
    hex
}

/// Reject absolute paths, backslashes, drive prefixes, `.` and `..` segments, and NUL bytes.
pub fn validate_relative_clean_path(rel: &str, field: &str) -> Result<(), AaceCliError> {
    if rel.is_empty() {
        return Err(AaceCliError::new(
            "aace.sdk/invalid-path",
            format!("SDK path `{field}` must be non-empty"),
        ));
    }
    if rel.bytes().any(|b| b == 0) {
        return Err(AaceCliError::new(
            "aace.sdk/invalid-path",
            format!("SDK path `{field}` contains NUL byte"),
        ));
    }
    if rel.starts_with('/') || rel.starts_with('\\') {
        return Err(AaceCliError::new(
            "aace.sdk/absolute-path-forbidden",
            format!("SDK path `{field}` (`{rel}`) must be relative, not absolute"),
        ));
    }
    if rel.len() >= 2 && rel.as_bytes()[1] == b':' {
        return Err(AaceCliError::new(
            "aace.sdk/absolute-path-forbidden",
            format!("SDK path `{field}` (`{rel}`) must not carry a drive prefix"),
        ));
    }
    if rel.contains('\\') {
        return Err(AaceCliError::new(
            "aace.sdk/invalid-path",
            format!("SDK path `{field}` (`{rel}`) must use POSIX `/` separators"),
        ));
    }
    if rel.contains(':') || rel.split('/').any(|s| s.is_empty() || s == ".") {
        return Err(AaceCliError::new(
            "aace.sdk/invalid-path",
            format!("SDK path {field} contains an ambiguous segment"),
        ));
    }
    let path = Path::new(rel);
    if path.is_absolute() {
        return Err(AaceCliError::new(
            "aace.sdk/absolute-path-forbidden",
            format!("SDK path `{field}` (`{rel}`) must be relative"),
        ));
    }
    for comp in path.components() {
        match comp {
            Component::Normal(_) => {}
            Component::ParentDir => {
                return Err(AaceCliError::new(
                    "aace.sdk/path-traversal-forbidden",
                    format!("SDK path `{field}` (`{rel}`) must not contain `..` traversal"),
                ));
            }
            Component::CurDir | Component::RootDir | Component::Prefix(_) => {
                return Err(AaceCliError::new(
                    "aace.sdk/invalid-path",
                    format!("SDK path `{field}` (`{rel}`) contains disallowed path component"),
                ));
            }
        }
    }
    Ok(())
}

fn is_link(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // FILE_ATTRIBUTE_REPARSE_POINT includes directory junctions.
        meta.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    meta.file_type().is_symlink()
}

fn scan_sdk(root: &Path, dir: &Path, files: &mut BTreeSet<PathBuf>) -> Result<(), AaceCliError> {
    let entries = fs::read_dir(dir).map_err(|e| {
        AaceCliError::new(
            "aace.sdk/io-error",
            format!("cannot list SDK directory {}: {e}", dir.display()),
        )
    })?;
    for item in entries {
        let item = item.map_err(|e| {
            AaceCliError::new(
                "aace.sdk/io-error",
                format!("cannot read SDK directory entry in {}: {e}", dir.display()),
            )
        })?;
        let path = item.path();
        let meta = fs::symlink_metadata(&path).map_err(|e| {
            AaceCliError::new(
                "aace.sdk/io-error",
                format!("cannot lstat {}: {e}", path.display()),
            )
        })?;
        if is_link(&meta) {
            let rel = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .display()
                .to_string();
            return Err(AaceCliError::new(
                "aace.sdk/symlink-forbidden",
                format!("symlink forbidden inside offline SDK: `{rel}`"),
            ));
        }
        if meta.is_dir() {
            scan_sdk(root, &path, files)?;
        } else {
            files.insert(path.strip_prefix(root).unwrap_or(&path).to_owned());
        }
    }
    Ok(())
}

/// Inspect an ELF64 binary for AArch64 (`EM_AARCH64`) and optional static-linking
/// (`PT_INTERP == 0` & `PT_DYNAMIC == 0`) invariants.
pub fn verify_elf64_aarch64_bytes(
    bytes: &[u8],
    require_static: bool,
    field: &str,
) -> Result<(), AaceCliError> {
    if bytes.len() < 64 || &bytes[0..4] != b"\x7fELF" {
        return Err(AaceCliError::new(
            "aace.sdk/invalid-elf",
            format!("SDK binary `{field}` is not an ELF64 executable"),
        ));
    }
    if bytes[4] != 2 || bytes[5] != 1 {
        return Err(AaceCliError::new(
            "aace.sdk/wrong-target",
            format!(
                "SDK binary `{field}` must be ELF64 little-endian (class=2, data=1), got ({}, {})",
                bytes[4], bytes[5]
            ),
        ));
    }
    let e_machine = u16::from_le_bytes([bytes[18], bytes[19]]);
    if e_machine != ELF_MACHINE_AARCH64 {
        let label = match e_machine {
            ELF_MACHINE_X86_64 => "EM_X86_64 (62)".to_string(),
            other => format!("e_machine={other}"),
        };
        return Err(AaceCliError::new(
            "aace.sdk/wrong-target",
            format!("SDK binary `{field}` targets `{label}`, expected EM_AARCH64 (183)"),
        ));
    }
    if require_static {
        let e_phoff = u64::from_le_bytes(bytes[32..40].try_into().unwrap()) as usize;
        let e_phentsize = u16::from_le_bytes([bytes[54], bytes[55]]) as usize;
        let e_phnum = u16::from_le_bytes([bytes[56], bytes[57]]) as usize;
        if e_phentsize < 56
            || e_phoff.saturating_add(e_phentsize.saturating_mul(e_phnum)) > bytes.len()
        {
            return Err(AaceCliError::new(
                "aace.sdk/invalid-elf",
                format!("SDK binary `{field}` has invalid ELF program header table"),
            ));
        }
        for idx in 0..e_phnum {
            let off = e_phoff + idx * e_phentsize;
            let p_type = u32::from_le_bytes(bytes[off..off + 4].try_into().unwrap());
            if p_type == 3 {
                return Err(AaceCliError::new(
                    "aace.sdk/non-static-elf",
                    format!("SDK static binary `{field}` must have 0 PT_INTERP segments"),
                ));
            }
            if p_type == 2 {
                return Err(AaceCliError::new(
                    "aace.sdk/non-static-elf",
                    format!("SDK static binary `{field}` must have 0 PT_DYNAMIC segments"),
                ));
            }
        }
    }
    Ok(())
}

/// Inspect a static `.a` archive (or single ELF object) and verify that every ELF
/// object member targets `EM_AARCH64` (183), rejecting `EM_X86_64` or foreign arches.
pub fn verify_archive_aarch64_bytes(bytes: &[u8], field: &str) -> Result<(), AaceCliError> {
    if bytes.starts_with(b"\x7fELF") {
        return verify_elf64_aarch64_bytes(bytes, false, field);
    }
    if bytes.len() < 8 || &bytes[0..8] != b"!<arch>\n" {
        return Err(AaceCliError::new(
            "aace.sdk/invalid-archive",
            format!(
                "SDK runtime archive `{field}` is neither a Unix `ar` archive nor an ELF object"
            ),
        ));
    }
    let mut pos = 8usize;
    let mut elf_members = 0usize;
    while pos + 60 <= bytes.len() {
        let hdr = &bytes[pos..pos + 60];
        if &hdr[58..60] != b"`\n" {
            return Err(AaceCliError::new(
                "aace.sdk/invalid-archive",
                format!("corrupt ar member header at offset {pos} in `{field}`"),
            ));
        }
        let size_str = std::str::from_utf8(&hdr[48..58])
            .map_err(|_| {
                AaceCliError::new(
                    "aace.sdk/invalid-archive",
                    format!("non-utf8 ar member size at offset {pos} in `{field}`"),
                )
            })?
            .trim();
        let member_size: usize = size_str.parse().map_err(|_| {
            AaceCliError::new(
                "aace.sdk/invalid-archive",
                format!("invalid ar member size `{size_str}` in `{field}`"),
            )
        })?;
        let data_start = pos + 60;
        let data_end = data_start.checked_add(member_size).ok_or_else(|| {
            AaceCliError::new(
                "aace.sdk/invalid-archive",
                format!("ar member size overflow in `{field}`"),
            )
        })?;
        if data_end > bytes.len() {
            return Err(AaceCliError::new(
                "aace.sdk/invalid-archive",
                format!("truncated ar member in `{field}`"),
            ));
        }
        let member = &bytes[data_start..data_end];
        if member.len() >= 64 && &member[0..4] == b"\x7fELF" {
            elf_members += 1;
            verify_elf64_aarch64_bytes(member, false, field)?;
        }
        pos = data_end + (member_size & 1);
    }
    if elf_members == 0 {
        return Err(AaceCliError::new(
            "aace.sdk/invalid-archive",
            format!("SDK runtime archive `{field}` contains 0 ELF object members"),
        ));
    }
    Ok(())
}

/// Require an AMD64 PE32+ executable with a file-backed executable entry point.
pub fn verify_pe_x64_bytes(bytes: &[u8], field: &str) -> Result<(), AaceCliError> {
    let invalid = || {
        AaceCliError::new(
            "aace.sdk/invalid-pe",
            format!("{field}: malformed PE32+ executable"),
        )
    };
    if bytes.starts_with(b"\x7fELF") {
        return Err(AaceCliError::new(
            "aace.sdk/wrong-target",
            format!("{field}: expected PE, found ELF"),
        ));
    }
    if bytes.len() < 64 || !bytes.starts_with(b"MZ") {
        return Err(invalid());
    }
    let u16_at = |i: usize| u16::from_le_bytes(bytes[i..i + 2].try_into().unwrap());
    let u32_at = |i: usize| u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap()) as usize;
    let pe = u32_at(60);
    if pe < 64 || pe + 24 > bytes.len() || &bytes[pe..pe + 4] != b"PE\0\0" {
        return Err(invalid());
    }
    if u16_at(pe + 4) != 0x8664 {
        return Err(AaceCliError::new(
            "aace.sdk/wrong-target",
            format!("{field}: expected IMAGE_FILE_MACHINE_AMD64"),
        ));
    }
    let count = u16_at(pe + 6) as usize;
    let opt_len = u16_at(pe + 20) as usize;
    let opt = pe + 24;
    let sections = opt + opt_len;
    if !(1..=96).contains(&count)
        || opt_len < 112
        || sections + 40 * count > bytes.len()
        || u16_at(pe + 22) & 0x2002 != 2
        || u16_at(opt) != 0x20b
    {
        return Err(invalid());
    }
    let entry = u32_at(opt + 16);
    let mut found = false;
    for i in 0..count {
        let section = sections + i * 40;
        let start = u32_at(section + 12);
        let size = u32_at(section + 16);
        let offset = u32_at(section + 20);
        if size > 0 && (offset < sections + count * 40 || offset + size > bytes.len()) {
            return Err(invalid());
        }
        if (start..start + size).contains(&entry) && u32_at(section + 36) & 0x2000_0000 != 0 {
            found = true;
        }
    }
    if entry == 0 || !found {
        return Err(invalid());
    }
    Ok(())
}

/// MSVC .lib files contain COFF objects, optionally short import or bigobj records.
/// Both linker index members and the long-name table are metadata, never objects.
pub fn verify_archive_coff_x64_bytes(bytes: &[u8], field: &str) -> Result<(), AaceCliError> {
    let invalid = || {
        AaceCliError::new(
            "aace.sdk/invalid-archive",
            format!("{field}: malformed COFF archive"),
        )
    };
    let mut rest = bytes.strip_prefix(b"!<arch>\n").ok_or_else(invalid)?;
    let mut objects = 0;
    while !rest.is_empty() {
        let header = rest.get(..60).ok_or_else(invalid)?;
        let size = std::str::from_utf8(&header[48..58])
            .ok()
            .and_then(|x| x.trim().parse::<usize>().ok())
            .ok_or_else(invalid)?;
        if &header[58..] != b"\x60\n" || size > rest.len() - 60 {
            return Err(invalid());
        }
        let name = std::str::from_utf8(&header[..16])
            .map_err(|_| invalid())?
            .trim_end();
        let member = &rest[60..60 + size];
        rest = rest.get(60 + size + size % 2..).ok_or_else(invalid)?;
        if matches!(name, "/" | "//" | "/SYM64/") {
            continue;
        }
        if member.len() < 20 {
            return Err(invalid());
        }
        let extended = member.starts_with(b"\0\0\xff\xff");
        let machine = if extended {
            &member[6..8]
        } else {
            &member[..2]
        };
        if machine != b"\x64\x86" {
            return Err(AaceCliError::new(
                "aace.sdk/wrong-target",
                format!("{field}: {name} is not AMD64 COFF"),
            ));
        }
        let sections = u16::from_le_bytes([member[2], member[3]]) as usize;
        if !extended && (sections == 0 || 20 + sections * 40 > member.len()) {
            return Err(invalid());
        }
        if extended
            && u32::from_le_bytes(member[12..16].try_into().unwrap()) as usize > member.len() - 20
            && u16::from_le_bytes([member[4], member[5]]) < 2
        {
            return Err(invalid());
        }
        objects += 1;
    }
    if objects == 0 {
        return Err(invalid());
    }
    Ok(())
}

fn validate_file_entry(
    sdk_root: &Path,
    entry: &AaceSdkFileEntry,
    field: &str,
    windows: bool,
    check_tool: bool,
    check_archive: bool,
) -> Result<PathBuf, AaceCliError> {
    validate_relative_clean_path(&entry.rel_path, field)?;
    if !is_hex64(&entry.sha256) {
        return Err(AaceCliError::new(
            "aace.sdk/bad-manifest",
            format!(
                "SDK entry `{field}` has invalid 64-hex sha256 `{}`",
                entry.sha256
            ),
        ));
    }
    let full = sdk_root.join(&entry.rel_path);
    let meta = fs::symlink_metadata(&full).map_err(|_| {
        AaceCliError::new(
            "aace.sdk/missing-file",
            format!(
                "required SDK artifact `{field}` missing at `{}`",
                entry.rel_path
            ),
        )
    })?;
    if is_link(&meta) {
        return Err(AaceCliError::new(
            "aace.sdk/symlink-forbidden",
            format!(
                "SDK artifact `{field}` (`{}`) must not be a symlink",
                entry.rel_path
            ),
        ));
    }
    if !meta.is_file() {
        return Err(AaceCliError::new(
            "aace.sdk/missing-file",
            format!(
                "SDK artifact `{field}` (`{}`) is not a regular file",
                entry.rel_path
            ),
        ));
    }
    let (actual_sha, actual_size) = sha256_file_hex(&full)?;
    if actual_size != entry.size_bytes {
        return Err(AaceCliError::new(
            "aace.sdk/digest-mismatch",
            format!(
                "SDK artifact `{field}` (`{}`) size mismatch: manifest={}B actual={}B",
                entry.rel_path, entry.size_bytes, actual_size
            ),
        ));
    }
    if actual_sha != entry.sha256 {
        return Err(AaceCliError::new(
            "aace.sdk/digest-mismatch",
            format!(
                "SDK artifact `{field}` (`{}`) SHA-256 mismatch: expected `{}`, found `{actual_sha}`",
                entry.rel_path, entry.sha256
            ),
        ));
    }
    if check_tool {
        let raw = fs::read(&full).map_err(|e| {
            AaceCliError::new(
                "aace.sdk/io-error",
                format!("cannot read SDK tool `{field}`: {e}"),
            )
        })?;
        if windows {
            verify_pe_x64_bytes(&raw, field)?;
            if !entry.executable
                || !entry.rel_path.ends_with(".exe")
                || entry.static_elf.is_some()
                || entry.elf_machine.is_some()
            {
                return Err(AaceCliError::new(
                    "aace.sdk/bad-manifest",
                    format!("invalid PE descriptor {field}"),
                ));
            }
        } else {
            verify_elf64_aarch64_bytes(
                &raw,
                field != "tools.ace_aac_bridge" || entry.static_elf.unwrap_or(false),
                field,
            )?;
        }
    }
    if check_archive {
        let raw = fs::read(&full).map_err(|e| {
            AaceCliError::new(
                "aace.sdk/io-error",
                format!("cannot read SDK runtime archive `{field}`: {e}"),
            )
        })?;
        if windows {
            verify_archive_coff_x64_bytes(&raw, field)?;
            if !entry.rel_path.ends_with(".lib")
                || entry.static_elf.is_some()
                || entry.elf_machine.is_some()
            {
                return Err(AaceCliError::new(
                    "aace.sdk/bad-manifest",
                    format!("invalid COFF descriptor {field}"),
                ));
            }
        } else {
            verify_archive_aarch64_bytes(&raw, field)?;
        }
    }
    Ok(full)
}

/// Strictly validate an offline AACE SDK directory (`m8.aace-sdk/1`) before
/// launching any tool subprocess. Fail-closed on every integrity, isolation,
/// path hygiene, symlink, or target mismatch defect.
pub fn validate_sdk_manifest(sdk_root: &Path) -> Result<ValidatedAaceSdk, AaceCliError> {
    validate_sdk_for_target(sdk_root, AACE_HOST_TARGET)
}

fn validate_sdk_for_target(
    sdk_root: &Path,
    target: &str,
) -> Result<ValidatedAaceSdk, AaceCliError> {
    let windows = target == AACE_TARGET_TRIPLE_WINDOWS_X64;
    let root_meta = fs::symlink_metadata(sdk_root).map_err(|_| {
        AaceCliError::new(
            "aace.sdk/missing-root",
            format!("AACE SDK root does not exist: {}", sdk_root.display()),
        )
    })?;
    if is_link(&root_meta) {
        return Err(AaceCliError::new(
            "aace.sdk/symlink-forbidden",
            format!(
                "AACE SDK root must not be a symlink: {}",
                sdk_root.display()
            ),
        ));
    }
    if !root_meta.is_dir() {
        return Err(AaceCliError::new(
            "aace.sdk/missing-root",
            format!("AACE SDK root is not a directory: {}", sdk_root.display()),
        ));
    }

    // Hygiene check: zero symlinks anywhere inside the offline SDK root.
    let mut files = BTreeSet::new();
    scan_sdk(sdk_root, sdk_root, &mut files)?;

    let manifest_path = sdk_root.join(AACE_SDK_MANIFEST_FILENAME);
    let raw = fs::read_to_string(&manifest_path).map_err(|_| {
        AaceCliError::new(
            "aace.sdk/missing-manifest",
            format!(
                "missing `{AACE_SDK_MANIFEST_FILENAME}` in {}",
                sdk_root.display()
            ),
        )
    })?;
    let manifest: AaceSdkManifest = serde_json::from_str(&raw).map_err(|e| {
        AaceCliError::new(
            "aace.sdk/bad-manifest",
            format!("malformed `{AACE_SDK_MANIFEST_FILENAME}`: {e}"),
        )
    })?;

    if manifest.schema != AACE_SDK_MANIFEST_SCHEMA {
        return Err(AaceCliError::new(
            "aace.sdk/bad-schema",
            format!(
                "unsupported SDK manifest schema `{}`; expected `{AACE_SDK_MANIFEST_SCHEMA}`",
                manifest.schema
            ),
        ));
    }
    if manifest.sdk_version.trim().is_empty() {
        return Err(AaceCliError::new(
            "aace.sdk/bad-manifest",
            "SDK manifest `sdk_version` must be non-empty",
        ));
    }
    if target.is_empty() || manifest.target_triple != target {
        return Err(AaceCliError::new(
            "aace.sdk/wrong-target",
            format!(
                "unsupported SDK target `{}`; M8 requires `{target}`",
                manifest.target_triple
            ),
        ));
    }
    if manifest.frontend_mode != AACE_FRONTEND_MODE_GENERATED {
        return Err(AaceCliError::new(
            "aace.sdk/bad-frontend-mode",
            format!(
                "unsupported frontend_mode `{}`; expected `{AACE_FRONTEND_MODE_GENERATED}`",
                manifest.frontend_mode
            ),
        ));
    }
    if manifest.handwritten_syntax_files != 0 {
        return Err(AaceCliError::new(
            "aace.sdk/handwritten-syntax-forbidden",
            format!(
                "clean AACE SDK requires handwritten_syntax_files == 0, found {}",
                manifest.handwritten_syntax_files
            ),
        ));
    }
    if manifest.race_crates_count != 0 {
        return Err(AaceCliError::new(
            "aace.sdk/race-forbidden",
            format!(
                "clean AACE SDK requires race_crates_count == 0, found {}",
                manifest.race_crates_count
            ),
        ));
    }
    if manifest.default_product_impl != AACE_DEFAULT_PRODUCT_IMPL {
        return Err(AaceCliError::new(
            "aace.sdk/policy-violation",
            format!(
                "M8 policy requires default_product_impl == `{AACE_DEFAULT_PRODUCT_IMPL}`, found `{}`",
                manifest.default_product_impl
            ),
        ));
    }
    if !is_hex64(&manifest.frontend_digest)
        || !is_hex64(&manifest.stdlib_digest)
        || !is_hex64(&manifest.sdk_digest)
    {
        return Err(AaceCliError::new(
            "aace.sdk/bad-manifest",
            "frontend_digest, stdlib_digest, and sdk_digest must be 64-hex SHA-256 values",
        ));
    }
    if manifest.cache_isolation.ace_impl != "auto" || manifest.cache_isolation.shared_with_race {
        return Err(AaceCliError::new(
            "aace.cache/race-collision",
            "SDK cache_isolation must set ace_impl == `auto` and shared_with_race == false",
        ));
    }
    validate_cache_namespaces_disjoint(
        &manifest.cache_isolation.aace_cache_namespace_prefix,
        &manifest.cache_isolation.race_cache_namespace,
    )?;

    if manifest.frontend_files.is_empty() {
        return Err(AaceCliError::new(
            "aace.sdk/missing-file",
            "SDK manifest lists 0 generated frontend files",
        ));
    }
    if manifest.stdlib_files.is_empty() {
        return Err(AaceCliError::new(
            "aace.sdk/missing-file",
            "SDK manifest lists 0 stdlib files",
        ));
    }
    if manifest.runtime_archives.is_empty() {
        return Err(AaceCliError::new(
            "aace.sdk/missing-file",
            "SDK manifest lists 0 runtime archives",
        ));
    }

    let aac_path = validate_file_entry(
        sdk_root,
        &manifest.tools.aac,
        "tools.aac",
        windows,
        true,
        false,
    )?;
    let bridge_path = validate_file_entry(
        sdk_root,
        &manifest.tools.ace_aac_bridge,
        "tools.ace_aac_bridge",
        windows,
        true,
        false,
    )?;
    let aav_path = validate_file_entry(
        sdk_root,
        &manifest.tools.aav,
        "tools.aav",
        windows,
        true,
        false,
    )?;
    let aa2r_path = validate_file_entry(
        sdk_root,
        &manifest.tools.aa2r,
        "tools.aa2r",
        windows,
        true,
        false,
    )?;
    let auto_parser_auto_path = validate_file_entry(
        sdk_root,
        &manifest.tools.auto_parser_auto,
        "tools.auto_parser_auto",
        windows,
        true,
        false,
    )?;

    for (idx, entry) in manifest.frontend_files.iter().enumerate() {
        validate_file_entry(
            sdk_root,
            entry,
            &format!("frontend_files[{idx}]"),
            windows,
            false,
            false,
        )?;
    }
    for (idx, entry) in manifest.stdlib_files.iter().enumerate() {
        validate_file_entry(
            sdk_root,
            entry,
            &format!("stdlib_files[{idx}]"),
            windows,
            false,
            false,
        )?;
    }
    let collections_name = if windows {
        "ace_collections_runtime.lib"
    } else {
        "libace_collections_runtime.a"
    };
    let mut collections_runtime_path: Option<PathBuf> = None;
    for (idx, entry) in manifest.runtime_archives.iter().enumerate() {
        let p = validate_file_entry(
            sdk_root,
            entry,
            &format!("runtime_archives[{idx}]"),
            windows,
            false,
            true,
        )?;
        if entry.rel_path.rsplit('/').next() == Some(collections_name) {
            collections_runtime_path = Some(p);
        }
    }
    for (idx, entry) in manifest.grammar_files.iter().enumerate() {
        validate_file_entry(
            sdk_root,
            entry,
            &format!("grammar_files[{idx}]"),
            windows,
            false,
            false,
        )?;
    }

    let collections_runtime_path = collections_runtime_path.ok_or_else(|| {
        AaceCliError::new(
            "aace.sdk/missing-file",
            format!("SDK runtime_archives must include {collections_name}"),
        )
    })?;

    let expected_frontend = aggregate_entries_sha256(&manifest.frontend_files);
    if expected_frontend != manifest.frontend_digest {
        return Err(AaceCliError::new(
            "aace.sdk/digest-mismatch",
            format!(
                "frontend_digest mismatch: manifest=`{}`, computed=`{expected_frontend}`",
                manifest.frontend_digest
            ),
        ));
    }
    let expected_stdlib = aggregate_entries_sha256(&manifest.stdlib_files);
    if expected_stdlib != manifest.stdlib_digest {
        return Err(AaceCliError::new(
            "aace.sdk/digest-mismatch",
            format!(
                "stdlib_digest mismatch: manifest=`{}`, computed=`{expected_stdlib}`",
                manifest.stdlib_digest
            ),
        ));
    }
    let expected_sdk = compute_sdk_digest(&manifest);
    if expected_sdk != manifest.sdk_digest {
        return Err(AaceCliError::new(
            "aace.sdk/digest-mismatch",
            format!(
                "sdk_digest mismatch: manifest=`{}`, computed=`{expected_sdk}`",
                manifest.sdk_digest
            ),
        ));
    }

    if windows {
        validate_windows_inventory(sdk_root, &manifest, files)?;
    }

    Ok(ValidatedAaceSdk {
        sdk_root: sdk_root.to_path_buf(),
        manifest,
        aac_path,
        bridge_path,
        aav_path,
        aa2r_path,
        auto_parser_auto_path,
        collections_runtime_path,
    })
}

fn validate_windows_inventory(
    root: &Path,
    manifest: &AaceSdkManifest,
    mut files: BTreeSet<PathBuf>,
) -> Result<(), AaceCliError> {
    let bad = |detail: &str| AaceCliError::new("aace.sdk/bad-manifest", detail);
    let tools = &manifest.tools;
    for (entry, expected) in [
        (&tools.aac, "bin/aac1053-compile.exe"),
        (&tools.ace_aac_bridge, "bin/ace-aac-bridge.exe"),
        (&tools.aav, "bin/aav.exe"),
        (&tools.aa2r, "bin/aa2r.exe"),
        (&tools.auto_parser_auto, "bin/auto-parser-auto.exe"),
    ] {
        if entry.rel_path != expected || !files.remove(Path::new(expected)) {
            return Err(bad("unexpected Windows SDK tool path"));
        }
    }
    let frontend = [
        "frontend/aac/aace_frontend_rt.at",
        "frontend/aac/aace_gen_kinds.at",
        "frontend/aac/aace_gen_lexer.at",
        "frontend/aac/aace_gen_parser.at",
        "frontend/aac/aace_gen_ast.at",
    ];
    if manifest.frontend_profile != "aac"
        || manifest.frontend_files.len() != frontend.len()
        || manifest
            .frontend_files
            .iter()
            .any(|e| !frontend.contains(&e.rel_path.as_str()))
        || manifest.grammar_files.len() != 1
        || manifest.grammar_files[0].rel_path != "grammars/auto-source.at"
    {
        return Err(AaceCliError::new(
            "aace.sdk/missing-file",
            "expected generated AAC frontend and grammar",
        ));
    }
    for entry in manifest
        .frontend_files
        .iter()
        .chain(&manifest.grammar_files)
        .chain(&manifest.stdlib_files)
    {
        if entry.executable
            || !entry.rel_path.ends_with(".at")
            || !files.remove(Path::new(&entry.rel_path))
        {
            return Err(bad("invalid or duplicate SDK source"));
        }
    }
    let expected_libs = [
        "lib/runtime-dev/ace_collections_runtime.lib",
        "lib/runtime-dev/ac_text_runtime.lib",
    ];
    if manifest.runtime_archives.len() != expected_libs.len()
        || !manifest.runtime_archives.iter().all(|lib| {
            !lib.executable
                && expected_libs.contains(&lib.rel_path.as_str())
                && files.remove(Path::new(&lib.rel_path))
        })
    {
        return Err(AaceCliError::new(
            "aace.sdk/missing-file",
            "expected both Windows runtime libraries",
        ));
    }
    files.remove(Path::new(AACE_SDK_MANIFEST_FILENAME));
    files.remove(Path::new("cache-key.json"));
    if !files.is_empty() {
        return Err(AaceCliError::new(
            "aace.sdk/unlisted-file",
            "undeclared files in SDK",
        ));
    }

    let key: serde_json::Value = fs::read(root.join("cache-key.json"))
        .ok()
        .and_then(|raw| serde_json::from_slice(&raw).ok())
        .ok_or_else(|| bad("missing or malformed cache-key.json"))?;
    let policy = &manifest.cache_isolation;
    let ns = format!("cache/aace/{}", manifest.target_triple);
    let race_ns = format!("cache/race/{}", manifest.target_triple);
    if policy.aace_cache_namespace_prefix != ns
        || policy.race_cache_namespace != race_ns
        || key["ace_impl"] != "auto"
        || key["shared_with_race"] != false
        || key["target_triple"] != manifest.target_triple
        || key["frontend_identity"]
            != format!(
                "{}@{}",
                manifest.frontend_mode,
                &manifest.frontend_digest[..12]
            )
        || !key["cache_namespace"].as_str().is_some_and(|value| {
            value.starts_with(&format!("{ns}/"))
                && value.ends_with(&manifest.sdk_digest[..12])
                && validate_relative_clean_path(value, "cache_namespace").is_ok()
        })
        || key["race_cache_namespace"] != format!("{race_ns}/race-default")
        || !key["cache_key"].as_str().is_some_and(|value| {
            value.starts_with(&format!("aace:{}:", manifest.target_triple))
                && value.ends_with(&manifest.sdk_digest[..16])
        })
        || key["race_cache_key"] != format!("race:{}:race-default", manifest.target_triple)
    {
        return Err(AaceCliError::new(
            "aace.cache/invalid-namespace",
            "cache metadata not bound to this SDK",
        ));
    }
    Ok(())
}

fn normalize_lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn paths_overlap(a: &Path, b: &Path) -> bool {
    let na = normalize_lexical(a);
    let nb = normalize_lexical(b);
    #[cfg(windows)]
    let (na, nb) = (
        PathBuf::from(na.to_string_lossy().to_lowercase()),
        PathBuf::from(nb.to_string_lossy().to_lowercase()),
    );
    na == nb || na.starts_with(&nb) || nb.starts_with(&na)
}

fn validate_cache_namespaces_disjoint(aace_ns: &str, race_ns: &str) -> Result<(), AaceCliError> {
    let a = aace_ns.trim().trim_end_matches('/');
    let r = race_ns.trim().trim_end_matches('/');
    if a.is_empty() || r.is_empty() {
        return Err(AaceCliError::new(
            "aace.cache/invalid-namespace",
            "cache namespace prefixes must be non-empty",
        ));
    }
    if paths_overlap(Path::new(a), Path::new(r)) {
        return Err(AaceCliError::new(
            "aace.cache/race-collision",
            format!("AACE cache namespace `{a}` overlaps with RACE cache namespace `{r}`"),
        ));
    }
    Ok(())
}

impl AaceCacheNamespace {
    /// Derive a deterministic, RACE-disjoint cache directory binding
    /// `ace_impl = "auto"`, `sdk_digest`, `frontend_digest`, and `target_triple`.
    ///
    /// Fails closed with `aace.cache/race-collision` if `cache_root` equals, is
    /// nested inside, or encloses `race_cache_root`, or carries a `race` segment.
    pub fn derive(
        cache_root: &Path,
        race_cache_root: Option<&Path>,
        manifest: &AaceSdkManifest,
    ) -> Result<Self, AaceCliError> {
        if cache_root.as_os_str().is_empty() {
            return Err(AaceCliError::new(
                "aace.cache/invalid-namespace",
                "cache root path must be non-empty",
            ));
        }
        if !is_hex64(&manifest.sdk_digest) || !is_hex64(&manifest.frontend_digest) {
            return Err(AaceCliError::new(
                "aace.cache/invalid-namespace",
                "manifest sdk_digest and frontend_digest must be valid 64-hex SHA-256",
            ));
        }
        if !matches!(
            manifest.target_triple.as_str(),
            AACE_TARGET_TRIPLE_SPARK_ARM64 | AACE_TARGET_TRIPLE_WINDOWS_X64
        ) {
            return Err(AaceCliError::new(
                "aace.sdk/wrong-target",
                format!(
                    "unsupported cache target_triple `{}`",
                    manifest.target_triple
                ),
            ));
        }

        // Reject any caller attempting to point AACE directly at a RACE cache directory.
        for comp in cache_root.components() {
            if let Component::Normal(seg) = comp {
                let s = seg.to_string_lossy();
                if s.eq_ignore_ascii_case("race")
                    || s.to_ascii_lowercase().starts_with("race-")
                    || s.to_ascii_lowercase().ends_with("-race")
                {
                    return Err(AaceCliError::new(
                        "aace.cache/race-collision",
                        format!(
                            "AACE cache root `{}` contains RACE namespace segment `{s}`",
                            cache_root.display()
                        ),
                    ));
                }
            }
        }
        if let Some(race_root) = race_cache_root {
            if paths_overlap(cache_root, race_root) {
                return Err(AaceCliError::new(
                    "aace.cache/race-collision",
                    format!(
                        "AACE cache root `{}` collides or overlaps with RACE cache root `{}`",
                        cache_root.display(),
                        race_root.display()
                    ),
                ));
            }
        }

        let mut hasher = Sha256::new();
        for (k, v) in [
            ("schema", "m8.aace-cache-key/1"),
            ("ace_impl", AceImplChoice::Auto.as_str()),
            ("sdk_digest", manifest.sdk_digest.as_str()),
            ("frontend_digest", manifest.frontend_digest.as_str()),
            ("target_triple", manifest.target_triple.as_str()),
        ] {
            hasher.update(k.as_bytes());
            hasher.update(b"=");
            hasher.update(v.as_bytes());
            hasher.update(b"\n");
        }
        let digest = hasher.finalize();
        let mut cache_key = String::with_capacity(64);
        for b in digest {
            use std::fmt::Write as _;
            let _ = write!(&mut cache_key, "{b:02x}");
        }

        let leaf = format!(
            "{}-{}-{}",
            &manifest.sdk_digest[..12],
            &manifest.frontend_digest[..12],
            &cache_key[..12]
        );
        let cache_dir = normalize_lexical(cache_root)
            .join("aace")
            .join(&manifest.target_triple)
            .join(leaf);

        if let Some(race_root) = race_cache_root {
            if paths_overlap(&cache_dir, race_root) {
                return Err(AaceCliError::new(
                    "aace.cache/race-collision",
                    format!(
                        "derived AACE cache dir `{}` overlaps RACE cache root `{}`",
                        cache_dir.display(),
                        race_root.display()
                    ),
                ));
            }
        }

        Ok(AaceCacheNamespace {
            ace_impl: AceImplChoice::Auto,
            sdk_digest: manifest.sdk_digest.clone(),
            frontend_digest: manifest.frontend_digest.clone(),
            target_triple: manifest.target_triple.clone(),
            cache_key,
            cache_dir,
        })
    }

    /// Verify an explicit caller-supplied cache directory against a RACE cache root.
    pub fn ensure_disjoint_from_race(&self, race_cache_root: &Path) -> Result<(), AaceCliError> {
        if paths_overlap(&self.cache_dir, race_cache_root) {
            return Err(AaceCliError::new(
                "aace.cache/race-collision",
                format!(
                    "AACE cache dir `{}` collides with RACE cache root `{}`",
                    self.cache_dir.display(),
                    race_cache_root.display()
                ),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn make_minimal_elf64(machine: u16, with_interp: bool) -> Vec<u8> {
        let ph_count: u16 = if with_interp { 2 } else { 1 };
        let ph_size: usize = 56;
        let total = 64 + usize::from(ph_count) * ph_size;
        let mut buf = vec![0u8; total];
        buf[0..4].copy_from_slice(b"\x7fELF");
        buf[4] = 2; // ELF64
        buf[5] = 1; // little-endian
        buf[6] = 1; // EV_CURRENT
        buf[16..18].copy_from_slice(&2u16.to_le_bytes()); // ET_EXEC
        buf[18..20].copy_from_slice(&machine.to_le_bytes());
        buf[32..40].copy_from_slice(&64u64.to_le_bytes()); // e_phoff
        buf[52..54].copy_from_slice(&64u16.to_le_bytes()); // e_ehsize
        buf[54..56].copy_from_slice(&(ph_size as u16).to_le_bytes()); // e_phentsize
        buf[56..58].copy_from_slice(&ph_count.to_le_bytes()); // e_phnum
                                                              // PT_LOAD = 1
        buf[64..68].copy_from_slice(&1u32.to_le_bytes());
        if with_interp {
            // PT_INTERP = 3
            let off = 64 + ph_size;
            buf[off..off + 4].copy_from_slice(&3u32.to_le_bytes());
        }
        buf
    }

    fn make_minimal_ar(member_name: &str, elf_body: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"!<arch>\n");
        let hdr = format!(
            "{:<16}{:<12}{:<6}{:<6}{:<8}{:<10}`\n",
            member_name,
            0,
            0,
            0,
            100644,
            elf_body.len()
        );
        assert_eq!(hdr.len(), 60);
        out.extend_from_slice(hdr.as_bytes());
        out.extend_from_slice(elf_body);
        if elf_body.len() % 2 == 1 {
            out.push(b'\n');
        }
        out
    }

    fn write_entry(
        root: &Path,
        rel: &str,
        bytes: &[u8],
        executable: bool,
        elf_machine: Option<&str>,
        static_elf: Option<bool>,
    ) -> AaceSdkFileEntry {
        let full = root.join(rel);
        if let Some(parent) = full.parent() {
            fs::create_dir_all(parent).expect("mkdir");
        }
        fs::write(&full, bytes).expect("write");
        AaceSdkFileEntry {
            rel_path: rel.to_string(),
            sha256: sha256_bytes_hex(bytes),
            size_bytes: bytes.len() as u64,
            executable,
            elf_machine: elf_machine.map(str::to_string),
            static_elf,
        }
    }

    fn build_valid_fixture_sdk() -> (TempDir, AaceSdkManifest) {
        let tmp = TempDir::new().expect("tempdir");
        let root = tmp.path();
        let aarch64_static = make_minimal_elf64(ELF_MACHINE_AARCH64, false);
        let aarch64_dyn = make_minimal_elf64(ELF_MACHINE_AARCH64, true);
        let aarch64_ar = make_minimal_ar("coll.o", &aarch64_static);

        let tools = AaceSdkTools {
            aac: write_entry(
                root,
                "bin/aac1053-compile.exe",
                &aarch64_static,
                true,
                Some("EM_AARCH64"),
                Some(true),
            ),
            ace_aac_bridge: write_entry(
                root,
                "bin/ace-aac-bridge.exe",
                &aarch64_dyn,
                true,
                Some("EM_AARCH64"),
                Some(false),
            ),
            aav: write_entry(
                root,
                "bin/aav",
                &aarch64_static,
                true,
                Some("EM_AARCH64"),
                Some(true),
            ),
            aa2r: write_entry(
                root,
                "bin/aa2r",
                &aarch64_static,
                true,
                Some("EM_AARCH64"),
                Some(true),
            ),
            auto_parser_auto: write_entry(
                root,
                "bin/auto-parser-auto.elf",
                &aarch64_static,
                true,
                Some("EM_AARCH64"),
                Some(true),
            ),
        };
        let frontend_files = vec![write_entry(
            root,
            "frontend/aac/aace_frontend_rt.at",
            b"// generated runtime\npub fn page_elems() int { return 256 }\n",
            false,
            None,
            None,
        )];
        let stdlib_files = vec![write_entry(
            root,
            "stdlib/std/conv.at",
            b"pub fn from_int(x int) Str { return \"0\" }\n",
            false,
            None,
            None,
        )];
        let runtime_archives = vec![write_entry(
            root,
            "lib/runtime-dev/libace_collections_runtime.a",
            &aarch64_ar,
            false,
            Some("EM_AARCH64"),
            None,
        )];
        let grammar_files = vec![write_entry(
            root,
            "grammars/auto-source.at",
            b"grammar(name: \"auto-source\") {}\n",
            false,
            None,
            None,
        )];

        let frontend_digest = aggregate_entries_sha256(&frontend_files);
        let stdlib_digest = aggregate_entries_sha256(&stdlib_files);

        let mut manifest = AaceSdkManifest {
            schema: AACE_SDK_MANIFEST_SCHEMA.to_string(),
            sdk_version: "0.6.0-m8.1".to_string(),
            sdk_digest: String::new(),
            target_triple: AACE_TARGET_TRIPLE_SPARK_ARM64.to_string(),
            frontend_mode: AACE_FRONTEND_MODE_GENERATED.to_string(),
            frontend_profile: "aac".to_string(),
            frontend_digest,
            stdlib_digest,
            handwritten_syntax_files: 0,
            race_crates_count: 0,
            default_product_impl: AACE_DEFAULT_PRODUCT_IMPL.to_string(),
            tools,
            frontend_files,
            stdlib_files,
            runtime_archives,
            grammar_files,
            cache_isolation: AaceSdkCachePolicy {
                ace_impl: "auto".to_string(),
                shared_with_race: false,
                aace_cache_namespace_prefix: "cache/aace/aarch64-unknown-linux-gnu".to_string(),
                race_cache_namespace: "cache/race/aarch64-unknown-linux-gnu".to_string(),
            },
        };
        manifest.sdk_digest = compute_sdk_digest(&manifest);
        let json = serde_json::to_string_pretty(&manifest).expect("serialize");
        fs::write(root.join(AACE_SDK_MANIFEST_FILENAME), json).expect("write manifest");
        (tmp, manifest)
    }

    #[test]
    fn p1526_pe_and_coff_reject_foreign_and_truncated_members() {
        let mut pe = vec![0u8; 1024];
        pe[..2].copy_from_slice(b"MZ");
        pe[60] = 128;
        pe[128..132].copy_from_slice(b"PE\0\0");
        pe[132..134].copy_from_slice(&0x8664u16.to_le_bytes());
        pe[134] = 1;
        pe[148] = 240;
        pe[150] = 2;
        pe[152..154].copy_from_slice(&0x20bu16.to_le_bytes());
        for (offset, value) in [
            (168, 4096u32),
            (404, 4096),
            (408, 512),
            (412, 512),
            (428, 0x60000020),
        ] {
            pe[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        }
        verify_pe_x64_bytes(&pe, "fixture").unwrap();
        assert!(verify_pe_x64_bytes(&pe[..1023], "fixture").is_err());
        pe[132..134].copy_from_slice(&0xaa64u16.to_le_bytes());
        assert_eq!(
            verify_pe_x64_bytes(&pe, "fixture").unwrap_err().code,
            "aace.sdk/wrong-target"
        );
        let mut coff = [0u8; 60];
        coff[..4].copy_from_slice(&[0x64, 0x86, 1, 0]);
        let mut archive = make_minimal_ar("one.obj", &coff);
        verify_archive_coff_x64_bytes(&archive, "fixture").unwrap();
        assert!(verify_archive_coff_x64_bytes(&archive[..archive.len() - 1], "fixture").is_err());
        coff[1] = 0xaa;
        archive.extend_from_slice(&make_minimal_ar("two.obj", &coff)[8..]);
        assert_eq!(
            verify_archive_coff_x64_bytes(&archive, "fixture")
                .unwrap_err()
                .code,
            "aace.sdk/wrong-target"
        );
    }

    #[test]
    fn p1526_static_fixtures_cannot_override_the_native_target() {
        let (tmp, _) = build_valid_fixture_sdk();
        if AACE_HOST_TARGET == AACE_TARGET_TRIPLE_SPARK_ARM64 {
            assert!(validate_sdk_manifest(tmp.path()).is_ok());
        } else {
            assert_eq!(
                validate_sdk_manifest(tmp.path()).unwrap_err().code,
                "aace.sdk/wrong-target"
            );
        }
        #[cfg(windows)]
        assert!(paths_overlap(
            Path::new("D:/CACHE"),
            Path::new("d:/cache/sub")
        ));
    }

    #[test]
    fn p1510_valid_sdk_and_cache_namespace_pass() {
        let (tmp, manifest) = build_valid_fixture_sdk();
        let validated =
            validate_sdk_for_target(tmp.path(), AACE_TARGET_TRIPLE_SPARK_ARM64).expect("valid sdk");
        assert_eq!(validated.manifest.sdk_digest, manifest.sdk_digest);
        assert!(validated.aac_path.is_file());
        assert!(validated.collections_runtime_path.is_file());

        let cache_base = tmp.path().join("work-cache");
        let race_base = tmp.path().join("race-cache");
        let ns1 = AaceCacheNamespace::derive(&cache_base, Some(&race_base), &validated.manifest)
            .expect("derive cache");
        let ns2 = AaceCacheNamespace::derive(&cache_base, Some(&race_base), &validated.manifest)
            .expect("deterministic derive");
        assert_eq!(ns1, ns2);
        assert_eq!(ns1.ace_impl, AceImplChoice::Auto);
        assert!(ns1.ensure_disjoint_from_race(&race_base).is_ok());

        assert_eq!(AaceCliCommand::parse("check"), Ok(AaceCliCommand::Check));
        assert_eq!(AaceCliCommand::parse("run"), Ok(AaceCliCommand::Run));
        assert_eq!(AaceCliCommand::parse("build"), Ok(AaceCliCommand::Build));
        assert_eq!(
            AaceCliCommand::parse("emit-rust"),
            Ok(AaceCliCommand::EmitRust)
        );
        assert_eq!(
            AaceCliCommand::parse("gen-frontend"),
            Ok(AaceCliCommand::GenFrontend)
        );
        assert_eq!(
            AaceCliCommand::parse("legacy").unwrap_err().code,
            "aace.cli/unknown-command"
        );
    }

    #[test]
    fn p1510_rejects_tampered_file_and_missing_tool() {
        let (tmp, _) = build_valid_fixture_sdk();
        // Tamper 1 byte in aav binary (keep size identical to prove SHA-256 catches it).
        let aav = tmp.path().join("bin/aav");
        let mut raw = fs::read(&aav).expect("read aav");
        let last = raw.len() - 1;
        raw[last] ^= 0xff;
        fs::write(&aav, &raw).expect("tamper aav");
        let err = validate_sdk_for_target(tmp.path(), AACE_TARGET_TRIPLE_SPARK_ARM64).unwrap_err();
        assert_eq!(err.code, "aace.sdk/digest-mismatch");

        // Missing tool fails closed.
        let (tmp2, _) = build_valid_fixture_sdk();
        fs::remove_file(tmp2.path().join("bin/aa2r")).expect("rm aa2r");
        let err2 =
            validate_sdk_for_target(tmp2.path(), AACE_TARGET_TRIPLE_SPARK_ARM64).unwrap_err();
        assert_eq!(err2.code, "aace.sdk/missing-file");
    }

    #[test]
    fn p1510_rejects_wrong_target_manifest_and_x86_64_archive() {
        // 1. Manifest declares x86_64 target triple.
        let (tmp, mut manifest) = build_valid_fixture_sdk();
        manifest.target_triple = "x86_64-unknown-linux-gnu".to_string();
        manifest.sdk_digest = compute_sdk_digest(&manifest);
        fs::write(
            tmp.path().join(AACE_SDK_MANIFEST_FILENAME),
            serde_json::to_string_pretty(&manifest).unwrap(),
        )
        .unwrap();
        let err = validate_sdk_for_target(tmp.path(), AACE_TARGET_TRIPLE_SPARK_ARM64).unwrap_err();
        assert_eq!(err.code, "aace.sdk/wrong-target");

        // 2. Runtime archive carries an EM_X86_64 ELF object even though SHA matches!
        let (tmp2, mut manifest2) = build_valid_fixture_sdk();
        let x64_obj = make_minimal_elf64(ELF_MACHINE_X86_64, false);
        let x64_ar = make_minimal_ar("bad_x64.o", &x64_obj);
        let entry = write_entry(
            tmp2.path(),
            "lib/runtime-dev/libace_collections_runtime.a",
            &x64_ar,
            false,
            Some("EM_X86_64"),
            None,
        );
        manifest2.runtime_archives = vec![entry];
        manifest2.sdk_digest = compute_sdk_digest(&manifest2);
        fs::write(
            tmp2.path().join(AACE_SDK_MANIFEST_FILENAME),
            serde_json::to_string_pretty(&manifest2).unwrap(),
        )
        .unwrap();
        let err2 =
            validate_sdk_for_target(tmp2.path(), AACE_TARGET_TRIPLE_SPARK_ARM64).unwrap_err();
        assert_eq!(err2.code, "aace.sdk/wrong-target");
        assert!(err2.message.contains("EM_X86_64"));
    }

    #[test]
    fn p1510_rejects_path_traversal_absolute_path_and_symlink() {
        assert_eq!(
            validate_relative_clean_path("/etc/passwd", "x")
                .unwrap_err()
                .code,
            "aace.sdk/absolute-path-forbidden"
        );
        assert_eq!(
            validate_relative_clean_path("../escape", "x")
                .unwrap_err()
                .code,
            "aace.sdk/path-traversal-forbidden"
        );
        assert_eq!(
            validate_relative_clean_path("bin/../aac", "x")
                .unwrap_err()
                .code,
            "aace.sdk/path-traversal-forbidden"
        );

        #[cfg(unix)]
        {
            let (tmp, _) = build_valid_fixture_sdk();
            std::os::unix::fs::symlink(tmp.path().join("bin/aav"), tmp.path().join("bin/aav-link"))
                .expect("create symlink");
            let err =
                validate_sdk_for_target(tmp.path(), AACE_TARGET_TRIPLE_SPARK_ARM64).unwrap_err();
            assert_eq!(err.code, "aace.sdk/symlink-forbidden");
        }
    }

    #[test]
    fn p1510_rejects_race_cache_collisions() {
        let (tmp, manifest) = build_valid_fixture_sdk();
        let race_root = tmp.path().join("shared-cache");

        // Exact collision
        let err_same =
            AaceCacheNamespace::derive(&race_root, Some(&race_root), &manifest).unwrap_err();
        assert_eq!(err_same.code, "aace.cache/race-collision");

        // AACE nested inside RACE root
        let nested = race_root.join("sub-aace");
        let err_nested =
            AaceCacheNamespace::derive(&nested, Some(&race_root), &manifest).unwrap_err();
        assert_eq!(err_nested.code, "aace.cache/race-collision");

        // RACE nested inside AACE root
        let parent = tmp.path();
        let err_enclose =
            AaceCacheNamespace::derive(parent, Some(&race_root), &manifest).unwrap_err();
        assert_eq!(err_enclose.code, "aace.cache/race-collision");

        // Path segment literally named `race`
        let race_seg = tmp.path().join("cache/race/aace");
        let err_seg = AaceCacheNamespace::derive(&race_seg, None, &manifest).unwrap_err();
        assert_eq!(err_seg.code, "aace.cache/race-collision");
    }
}
