//! PLAN-1442: M5 generated AACE frontend minimal offline SDK tool/package.
//!
//! One native binary has four roles:
//!   * `package` validates one locked generated bundle, atomically publishes
//!     the ten-file assembled closure (PLAN-1438), and copies this tool plus
//!     the std-only consumer template and run instructions into a versioned
//!     delivery directory. It writes the outer trusted manifest to a path
//!     OUTSIDE the delivery directory so the receiver never trusts only the
//!     package's self-declared identity.
//!   * `verify` checks an installed SDK against that external trusted manifest:
//!     host/target, declared runtime libraries, tool version/SHA-256, package
//!     manifest equality, closure reopen against the internal PLAN-1438 lock,
//!     template tree, and recorded loaded paths.
//!   * `parse` performs `verify` before use, reads a runtime source file supplied
//!     by the consumer, assembles the real generated Auto frontend on AV, and
//!     prints canonical CST/AST and raw diagnostics for independent checking.
//!   * `reference` prints the independent Rust syntax-runtime view for the same
//!     grammar/profile/overlays and source.
//!
//! The closure is never edited; the original ten files and the generator bundle
//! remain unchanged. Expensive work is spawned on a 32 MiB stack, matching the
//! existing generated-profile driver, and all scratch directories are private
//! temporary directories cleaned up afterwards.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use ace_artifacts::codec::ChunkKind;
use ace_artifacts::identity::QueryKey;
use ace_artifacts::store::{ManagedStore, PutRequest, StoreError};
use ace_av::cache::split_units;
use ace_av_core::function_code::FunctionCode;
use ace_av_core::mir::OwnerScope;
#[cfg(not(windows))]
use ace_av_core::platform_io::LinuxPlatformIo;
#[cfg(windows)]
use ace_av_core::platform_io::Win32PlatformIo;
use ace_av_core::program_snapshot::ProgramSnapshot;
use ace_av_core::{decode_abc, encode_abc, verify_abc, verify_mir};
use ace_core::source::packages::{
    AssemblyBackend, PackageAssemblyContext, ProviderChoice, TargetOs,
};
use ace_lowering::lower_checked_ac_auto_package_with_init;

use ace_aac_syntax_conformance::m4_profiles::{
    locked_profile, publish_assembled_profile, reopen_assembled_profile, ValidatedBundle,
    AUTO_PARSER_COMMIT, GRAMMAR_PATH, GRAMMAR_SOURCE_SHA256,
};
use ace_aac_syntax_conformance::BUDGET;
use ace_av_core::contract::{ExecOutcome, Value};
use ace_av_core::ExecLimits;
use ace_core::runtime_contract::sha256_hex;
use ace_core::source::adapter::RUNTIME_TEXT_CAPABILITY;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};
use ace_syntax_grammar::compile_profile_overlay;
use ace_syntax_runtime::cst::{CstTree, FLAG_TRIVIA, NO_FIELD};
use ace_syntax_runtime::lexer::CompiledScanner;
use ace_syntax_runtime::parse::{parse_snapshot_with_ctx, CtxTokenText, ParseOutput};
use ace_syntax_runtime::program::{
    GrammarProgram, KIND_CALL, KIND_ERROR, KIND_MISSING, KIND_POSTFIX, RULE_KIND_BASE,
    TOKEN_KIND_BASE,
};
use ace_syntax_runtime::snapshot::{PageStore, Snapshot};

const TOOL_VERSION: &str = "m5-sdk-tool/1";
const SDK_SCHEMA: &str = "m5-aace-frontend-sdk/1";
const SDK_VERSION: &str = "m5-sdk/1";
const MANIFEST_HEADER: &str = "M5SDK-MANIFEST 1";
const MANIFEST_FILE: &str = "manifest.m5sdk";
#[path = "m5-platform/mod.rs"]
mod platform;
use platform::{current_target, is_link, TOOL_REL};
#[cfg(windows)]
#[path = "m5-platform/sdk_pe.rs"]
mod sdk_pe;

const CLOSURE_REL: &str = "closure";
const TEMPLATE_REL: &str = "template";
const README_FILE: &str = "README.md";

const TOOL_LOCK_SOURCE: &str = include_str!("../../../Cargo.lock");
const GENERATOR_LOCK_SOURCE: &str = include_str!("../fixtures/aace-frontend/profiles.locked.json");

const AUTO_SOURCE_GRAMMAR: &str = include_str!("../../../grammars/auto-source.at");
const OVERLAY_AGE: &str = include_str!("../../../grammars/overlays/auto-age.at");
const OVERLAY_CONFIG: &str = include_str!("../../../grammars/overlays/auto-config.at");
const OVERLAY_FILE_MODE: &str = include_str!("../../../grammars/overlays/auto-file-mode.at");
const OVERLAY_UI_COMPONENT: &str = include_str!("../../../grammars/overlays/auto-ui-component.at");

// PLAN-1459: the delivered tool calls the real PLAN-1444 cache entry. The
// Auto record/admission module, its support modules and the standalone driver
// are embedded read-only (never edited here); the tool digest in the trusted
// manifest binds them. The store layer is a new namespace so an SDK cache can
// never be confused with a development cache.
const CACHE_DRIVER_SOURCE: &str = include_str!("m5-frontend-cache-driver.at");
const FRONTEND_CACHE_SOURCE: &str = include_str!("../../../aac/store/frontend_cache.at");
const STORE_SOURCE: &str = include_str!("../../../aac/store/store.at");
const QUERY_SOURCE: &str = include_str!("../../../aac/driver/query.at");
const DIGEST_SOURCE: &str = include_str!("../../../aac/support/digest.at");
const CACHE_LAYER: &str = "ac1459-sdk-cst/v1";
const CACHE_ROOT_KIND: &str = "cst-record";
const CACHE_PROFILE_ID: &str = "ace-impl/gen0-av/1";
const CACHE_BUILD_SCHEMA: &str = "aac-build/1";
const CACHE_BRIDGE: &str = "aace-bridge/packages-av/1";
const CACHE_QUERY_KIND: &str = "parse-cst";
const CACHE_PROTOCOL: &str = "M5FC-AUTO/1";
/// Published records stay valid for 30 days of real wall-clock time.
const CACHE_VALID_SECONDS: u64 = 30 * 24 * 60 * 60;
const CACHE_PLATFORM_CAPS: &[&str] = &[
    "platform.clock",
    "platform.mem",
    "platform.io.write",
    "platform.io.stdout",
    "platform.io.stderr",
    "platform.io.stdin",
    "platform.file",
    "platform.file.path",
    "platform.env",
    "platform.entropy",
    "platform.process",
    "platform.process.argv",
];

static PACKAGE_SEQ: AtomicU64 = AtomicU64::new(0);
static SCRATCH_SEQ: AtomicU64 = AtomicU64::new(0);

struct TemplateFile {
    rel: &'static str,
    body: &'static str,
    mode: u32,
}

const TEMPLATE_FILES: &[TemplateFile] = &[
    TemplateFile {
        rel: "Cargo.toml",
        body: include_str!("../fixtures/m5-sdk-consumer/Cargo.toml"),
        mode: 0o644,
    },
    TemplateFile {
        rel: "Cargo.lock",
        body: include_str!("../fixtures/m5-sdk-consumer/Cargo.lock"),
        mode: 0o644,
    },
    TemplateFile {
        rel: "src/main.rs",
        body: include_str!("../fixtures/m5-sdk-consumer/src/main.rs"),
        mode: 0o644,
    },
    TemplateFile {
        rel: "verify.sh",
        body: include_str!("../fixtures/m5-sdk-consumer/verify.sh"),
        mode: 0o755,
    },
    TemplateFile {
        rel: "README.md",
        body: include_str!("../fixtures/m5-sdk-consumer/README.md"),
        mode: 0o644,
    },
    TemplateFile {
        rel: "samples/legal.at",
        body: include_str!("../fixtures/m5-sdk-consumer/samples/legal.at"),
        mode: 0o644,
    },
    TemplateFile {
        rel: "samples/script.at",
        body: include_str!("../fixtures/m5-sdk-consumer/samples/script.at"),
        mode: 0o644,
    },
    TemplateFile {
        rel: "samples/bad.at",
        body: include_str!("../fixtures/m5-sdk-consumer/samples/bad.at"),
        mode: 0o644,
    },
    TemplateFile {
        rel: "expected/scalar__legal.nodes",
        body: include_str!("../fixtures/m5-sdk-consumer/expected/scalar__legal.nodes"),
        mode: 0o644,
    },
    TemplateFile {
        rel: "expected/scalar__script.nodes",
        body: include_str!("../fixtures/m5-sdk-consumer/expected/scalar__script.nodes"),
        mode: 0o644,
    },
    TemplateFile {
        rel: "expected/auto__legal.nodes",
        body: include_str!("../fixtures/m5-sdk-consumer/expected/auto__legal.nodes"),
        mode: 0o644,
    },
    TemplateFile {
        rel: "expected/auto__script.nodes",
        body: include_str!("../fixtures/m5-sdk-consumer/expected/auto__script.nodes"),
        mode: 0o644,
    },
    TemplateFile {
        rel: "expected/auto-plain__legal.nodes",
        body: include_str!("../fixtures/m5-sdk-consumer/expected/auto-plain__legal.nodes"),
        mode: 0o644,
    },
    TemplateFile {
        rel: "expected/auto-plain__script.nodes",
        body: include_str!("../fixtures/m5-sdk-consumer/expected/auto-plain__script.nodes"),
        mode: 0o644,
    },
    TemplateFile {
        rel: "expected/scalar__legal.txt",
        body: include_str!("../fixtures/m5-sdk-consumer/expected/scalar__legal.txt"),
        mode: 0o644,
    },
    TemplateFile {
        rel: "expected/scalar__bad.txt",
        body: include_str!("../fixtures/m5-sdk-consumer/expected/scalar__bad.txt"),
        mode: 0o644,
    },
    TemplateFile {
        rel: "expected/auto__legal.txt",
        body: include_str!("../fixtures/m5-sdk-consumer/expected/auto__legal.txt"),
        mode: 0o644,
    },
    TemplateFile {
        rel: "expected/auto__script.txt",
        body: include_str!("../fixtures/m5-sdk-consumer/expected/auto__script.txt"),
        mode: 0o644,
    },
    TemplateFile {
        rel: "expected/auto__bad.txt",
        body: include_str!("../fixtures/m5-sdk-consumer/expected/auto__bad.txt"),
        mode: 0o644,
    },
    TemplateFile {
        rel: "expected/auto-plain__legal.txt",
        body: include_str!("../fixtures/m5-sdk-consumer/expected/auto-plain__legal.txt"),
        mode: 0o644,
    },
    TemplateFile {
        rel: "expected/auto-plain__script.txt",
        body: include_str!("../fixtures/m5-sdk-consumer/expected/auto-plain__script.txt"),
        mode: 0o644,
    },
    TemplateFile {
        rel: "expected/auto-plain__bad.txt",
        body: include_str!("../fixtures/m5-sdk-consumer/expected/auto-plain__bad.txt"),
        mode: 0o644,
    },
];

#[derive(Clone, Debug, PartialEq, Eq)]
struct FileEntry {
    name: String,
    mode: u32,
    bytes: u64,
    sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Manifest {
    schema: String,
    sdk_version: String,
    config: String,
    profile: String,
    overlays: String,
    grammar_name: String,
    grammar_id: String,
    source_hash: String,
    domain_map_hash: String,
    modules_digest: String,
    generator: String,
    generator_commit: String,
    generator_lock_sha256: String,
    grammar_path: String,
    grammar_source_sha256: String,
    contract_version: u32,
    codec_version: u32,
    tool_version: String,
    tool_path: String,
    tool_bytes: u64,
    tool_sha256: String,
    build_host: String,
    build_rustc: String,
    tool_source_commit: String,
    tool_lock_sha256: String,
    runtime_host: String,
    target: String,
    runtime_libraries: Vec<String>,
    closure_path: String,
    closure_tree_sha256: String,
    closure_files: Vec<FileEntry>,
    template_path: String,
    template_tree_sha256: String,
    template_files: Vec<FileEntry>,
    delivery_readme_sha256: String,
    delivery_readme_bytes: u64,
}

// ---------------------------------------------------------------------------
// Manifest parse/serialize (strict line format shared with the std-only consumer)
// ---------------------------------------------------------------------------

fn put_unique(map: &mut BTreeMap<String, String>, key: &str, val: &str) -> Result<(), String> {
    if val.is_empty() {
        return Err(format!("manifest: empty value for `{key}`"));
    }
    if map.insert(key.to_string(), val.to_string()).is_some() {
        return Err(format!("manifest: duplicate key `{key}`"));
    }
    Ok(())
}

fn parse_u64(val: &str, what: &str) -> Result<u64, String> {
    if val.is_empty() || !val.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!(
            "manifest: invalid unsigned integer for {what}: `{val}`"
        ));
    }
    val.parse::<u64>()
        .map_err(|_| format!("manifest: invalid unsigned integer for {what}: `{val}`"))
}

fn is_hex64(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn check_sha(val: &str, what: &str) -> Result<(), String> {
    if !is_hex64(val) {
        return Err(format!("manifest: invalid SHA-256 for {what}: `{val}`"));
    }
    Ok(())
}

fn parse_manifest(text: &str) -> Result<Manifest, String> {
    let mut lines = text.lines();
    if lines.next() != Some(MANIFEST_HEADER) {
        return Err("manifest: missing `M5SDK-MANIFEST 1` header".into());
    }
    let mut keys: BTreeMap<String, String> = BTreeMap::new();
    let mut libraries: Vec<String> = Vec::new();
    let mut closure_files: Vec<FileEntry> = Vec::new();
    let mut template_files: Vec<FileEntry> = Vec::new();
    for (index, line) in lines.enumerate() {
        let line_no = index + 2;
        if line.is_empty() {
            continue;
        }
        let (key, value) = line
            .split_once(' ')
            .ok_or_else(|| format!("manifest line {line_no}: missing value separator"))?;
        if value.is_empty() || value.starts_with(' ') || value.ends_with(' ') {
            return Err(format!(
                "manifest line {line_no}: malformed value for `{key}`"
            ));
        }
        match key {
            "runtime_library" => {
                if value.split_whitespace().count() != 1 {
                    return Err(format!(
                        "manifest line {line_no}: malformed runtime_library"
                    ));
                }
                libraries.push(value.to_string());
            }
            "closure_file" => {
                let cols: Vec<&str> = value.split_whitespace().collect();
                if cols.len() != 3 {
                    return Err(format!("manifest line {line_no}: malformed closure_file"));
                }
                check_sha(cols[2], "closure_file")?;
                if closure_files.iter().any(|e| e.name == cols[0]) {
                    return Err(format!(
                        "manifest line {line_no}: duplicate closure_file `{}`",
                        cols[0]
                    ));
                }
                closure_files.push(FileEntry {
                    name: cols[0].to_string(),
                    mode: 0o644,
                    bytes: parse_u64(cols[1], "closure_file bytes")?,
                    sha256: cols[2].to_string(),
                });
            }
            "template_file" => {
                let cols: Vec<&str> = value.split_whitespace().collect();
                if cols.len() != 4 {
                    return Err(format!("manifest line {line_no}: malformed template_file"));
                }
                let mode = u32::from_str_radix(cols[1], 8)
                    .map_err(|_| format!("manifest line {line_no}: malformed template mode"))?;
                check_sha(cols[3], "template_file")?;
                let bytes = parse_u64(cols[2], "template_file bytes")?;
                if template_files.iter().any(|e| e.name == cols[0]) {
                    return Err(format!(
                        "manifest line {line_no}: duplicate template_file `{}`",
                        cols[0]
                    ));
                }
                template_files.push(FileEntry {
                    name: cols[0].to_string(),
                    mode,
                    bytes,
                    sha256: cols[3].to_string(),
                });
            }
            "schema"
            | "sdk_version"
            | "config"
            | "profile"
            | "overlays"
            | "grammar_name"
            | "grammar_id"
            | "source_hash"
            | "domain_map_hash"
            | "modules_digest"
            | "generator"
            | "generator_commit"
            | "generator_lock_sha256"
            | "grammar_path"
            | "grammar_source_sha256"
            | "contract_version"
            | "codec_version"
            | "tool_version"
            | "tool_path"
            | "tool_bytes"
            | "tool_sha256"
            | "build_host"
            | "build_rustc"
            | "tool_source_commit"
            | "tool_lock_sha256"
            | "runtime_host"
            | "target"
            | "closure_path"
            | "closure_tree_sha256"
            | "template_path"
            | "template_tree_sha256"
            | "delivery_readme_sha256"
            | "delivery_readme_bytes" => {
                put_unique(&mut keys, key, value)?;
            }
            other => return Err(format!("manifest line {line_no}: unknown key `{other}`")),
        }
    }
    let required = [
        "schema",
        "sdk_version",
        "config",
        "profile",
        "overlays",
        "grammar_name",
        "grammar_id",
        "source_hash",
        "domain_map_hash",
        "modules_digest",
        "generator",
        "generator_commit",
        "generator_lock_sha256",
        "grammar_path",
        "grammar_source_sha256",
        "contract_version",
        "codec_version",
        "tool_version",
        "tool_path",
        "tool_bytes",
        "tool_sha256",
        "build_host",
        "build_rustc",
        "tool_source_commit",
        "tool_lock_sha256",
        "runtime_host",
        "target",
        "closure_path",
        "closure_tree_sha256",
        "template_path",
        "template_tree_sha256",
        "delivery_readme_sha256",
        "delivery_readme_bytes",
    ];
    for key in required {
        if !keys.contains_key(key) {
            return Err(format!("manifest: missing required key `{key}`"));
        }
    }
    if closure_files.is_empty() {
        return Err("manifest: no closure_file entries".into());
    }
    if template_files.is_empty() {
        return Err("manifest: no template_file entries".into());
    }
    for key in [
        "generator_lock_sha256",
        "grammar_source_sha256",
        "tool_lock_sha256",
        "tool_sha256",
        "closure_tree_sha256",
        "template_tree_sha256",
        "delivery_readme_sha256",
        "grammar_id",
        "source_hash",
        "domain_map_hash",
        "modules_digest",
    ] {
        check_sha(keys.get(key).map(String::as_str).unwrap_or(""), key)?;
    }
    let contract_version =
        parse_u64(keys.get("contract_version").unwrap(), "contract_version")? as u32;
    let codec_version = parse_u64(keys.get("codec_version").unwrap(), "codec_version")? as u32;
    let tool_bytes = parse_u64(keys.get("tool_bytes").unwrap(), "tool_bytes")?;
    let delivery_readme_bytes = parse_u64(
        keys.get("delivery_readme_bytes").unwrap(),
        "delivery_readme_bytes",
    )?;

    Ok(Manifest {
        schema: keys.remove("schema").unwrap(),
        sdk_version: keys.remove("sdk_version").unwrap(),
        config: keys.remove("config").unwrap(),
        profile: keys.remove("profile").unwrap(),
        overlays: keys.remove("overlays").unwrap(),
        grammar_name: keys.remove("grammar_name").unwrap(),
        grammar_id: keys.remove("grammar_id").unwrap(),
        source_hash: keys.remove("source_hash").unwrap(),
        domain_map_hash: keys.remove("domain_map_hash").unwrap(),
        modules_digest: keys.remove("modules_digest").unwrap(),
        generator: keys.remove("generator").unwrap(),
        generator_commit: keys.remove("generator_commit").unwrap(),
        generator_lock_sha256: keys.remove("generator_lock_sha256").unwrap(),
        grammar_path: keys.remove("grammar_path").unwrap(),
        grammar_source_sha256: keys.remove("grammar_source_sha256").unwrap(),
        contract_version,
        codec_version,
        tool_version: keys.remove("tool_version").unwrap(),
        tool_path: keys.remove("tool_path").unwrap(),
        tool_bytes,
        tool_sha256: keys.remove("tool_sha256").unwrap(),
        build_host: keys.remove("build_host").unwrap(),
        build_rustc: keys.remove("build_rustc").unwrap(),
        tool_source_commit: keys.remove("tool_source_commit").unwrap(),
        tool_lock_sha256: keys.remove("tool_lock_sha256").unwrap(),
        runtime_host: keys.remove("runtime_host").unwrap(),
        target: keys.remove("target").unwrap(),
        runtime_libraries: libraries,
        closure_path: keys.remove("closure_path").unwrap(),
        closure_tree_sha256: keys.remove("closure_tree_sha256").unwrap(),
        closure_files,
        template_path: keys.remove("template_path").unwrap(),
        template_tree_sha256: keys.remove("template_tree_sha256").unwrap(),
        template_files,
        delivery_readme_sha256: keys.remove("delivery_readme_sha256").unwrap(),
        delivery_readme_bytes,
    })
}

fn render_manifest(m: &Manifest) -> String {
    let mut out = String::new();
    out.push_str(MANIFEST_HEADER);
    out.push('\n');
    let scalar_fields = [
        ("schema", &m.schema),
        ("sdk_version", &m.sdk_version),
        ("config", &m.config),
        ("profile", &m.profile),
        ("overlays", &m.overlays),
        ("grammar_name", &m.grammar_name),
        ("grammar_id", &m.grammar_id),
        ("source_hash", &m.source_hash),
        ("domain_map_hash", &m.domain_map_hash),
        ("modules_digest", &m.modules_digest),
        ("generator", &m.generator),
        ("generator_commit", &m.generator_commit),
        ("generator_lock_sha256", &m.generator_lock_sha256),
        ("grammar_path", &m.grammar_path),
        ("grammar_source_sha256", &m.grammar_source_sha256),
    ];
    for (k, v) in scalar_fields {
        out.push_str(&format!("{k} {v}\n"));
    }
    out.push_str(&format!("contract_version {}\n", m.contract_version));
    out.push_str(&format!("codec_version {}\n", m.codec_version));
    let scalar_fields2 = [
        ("tool_version", &m.tool_version),
        ("tool_path", &m.tool_path),
    ];
    for (k, v) in scalar_fields2 {
        out.push_str(&format!("{k} {v}\n"));
    }
    out.push_str(&format!("tool_bytes {}\n", m.tool_bytes));
    out.push_str(&format!("tool_sha256 {}\n", m.tool_sha256));
    out.push_str(&format!("build_host {}\n", m.build_host));
    out.push_str(&format!("build_rustc {}\n", m.build_rustc));
    out.push_str(&format!("tool_source_commit {}\n", m.tool_source_commit));
    out.push_str(&format!("tool_lock_sha256 {}\n", m.tool_lock_sha256));
    out.push_str(&format!("runtime_host {}\n", m.runtime_host));
    out.push_str(&format!("target {}\n", m.target));
    for lib in &m.runtime_libraries {
        out.push_str(&format!("runtime_library {lib}\n"));
    }
    out.push_str(&format!("closure_path {}\n", m.closure_path));
    out.push_str(&format!("closure_tree_sha256 {}\n", m.closure_tree_sha256));
    for entry in &m.closure_files {
        out.push_str(&format!(
            "closure_file {} {} {}\n",
            entry.name, entry.bytes, entry.sha256
        ));
    }
    out.push_str(&format!("template_path {}\n", m.template_path));
    out.push_str(&format!(
        "template_tree_sha256 {}\n",
        m.template_tree_sha256
    ));
    for entry in &m.template_files {
        out.push_str(&format!(
            "template_file {} {:o} {} {}\n",
            entry.name, entry.mode, entry.bytes, entry.sha256
        ));
    }
    out.push_str(&format!(
        "delivery_readme_sha256 {}\n",
        m.delivery_readme_sha256
    ));
    out.push_str(&format!(
        "delivery_readme_bytes {}\n",
        m.delivery_readme_bytes
    ));
    out
}

// ---------------------------------------------------------------------------
// File/tree helpers
// ---------------------------------------------------------------------------

#[cfg(unix)]
fn set_mode(path: &Path, mode: u32) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))
        .map_err(|e| format!("chmod {:o} {}: {e}", mode, path.display()))
}

#[cfg(not(unix))]
fn set_mode(_path: &Path, _mode: u32) -> Result<(), String> {
    Ok(())
}

#[cfg(unix)]
fn file_mode(meta: &std::fs::Metadata) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode() & 0o777
}

#[cfg(not(unix))]
fn file_mode(_meta: &std::fs::Metadata) -> u32 {
    0o644
}

fn write_new_synced(path: &Path, bytes: &[u8], mode: u32) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("create parent {}: {e}", parent.display()))?;
    }
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| format!("create {}: {e}", path.display()))?;
    f.write_all(bytes)
        .map_err(|e| format!("write {}: {e}", path.display()))?;
    f.sync_all()
        .map_err(|e| format!("sync {}: {e}", path.display()))?;
    drop(f);
    set_mode(path, mode)
}

fn ensure_absent(path: &Path, label: &str) -> Result<(), String> {
    match std::fs::symlink_metadata(path) {
        Ok(_) => Err(format!("{label} already exists: {}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("stat {label} {}: {e}", path.display())),
    }
}

fn read_regular(path: &Path, label: &str) -> Result<Vec<u8>, String> {
    let meta = std::fs::symlink_metadata(path)
        .map_err(|e| format!("{label} missing/unreadable {}: {e}", path.display()))?;
    if is_link(&meta) {
        return Err(format!("{label} must not be a symlink: {}", path.display()));
    }
    if !meta.file_type().is_file() {
        return Err(format!("{label} is not a regular file: {}", path.display()));
    }
    std::fs::read(path).map_err(|e| format!("read {label} {}: {e}", path.display()))
}

fn walk_tree(root: &Path, dir: &Path, out: &mut Vec<FileEntry>) -> Result<(), String> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| format!("read tree dir {}: {e}", dir.display()))?
        .map(|r| r.map(|e| e.path()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("enumerate tree dir {}: {e}", dir.display()))?;
    paths.sort();
    for path in paths {
        let meta = std::fs::symlink_metadata(&path)
            .map_err(|e| format!("stat tree entry {}: {e}", path.display()))?;
        if is_link(&meta) {
            return Err(format!("tree must not contain symlink: {}", path.display()));
        }
        if meta.file_type().is_dir() {
            walk_tree(root, &path, out)?;
        } else if meta.file_type().is_file() {
            let rel = path
                .strip_prefix(root)
                .map_err(|e| format!("relpath {}: {e}", path.display()))?
                .to_string_lossy()
                .replace('\\', "/");
            let raw = std::fs::read(&path)
                .map_err(|e| format!("read tree file {}: {e}", path.display()))?;
            out.push(FileEntry {
                name: rel,
                mode: file_mode(&meta),
                bytes: raw.len() as u64,
                sha256: sha256_hex(&raw),
            });
        } else {
            return Err(format!(
                "tree entry is not a regular file or directory: {}",
                path.display()
            ));
        }
    }
    Ok(())
}

fn tree_snapshot(root: &Path) -> Result<Vec<FileEntry>, String> {
    let meta = std::fs::symlink_metadata(root)
        .map_err(|e| format!("tree root missing {}: {e}", root.display()))?;
    if is_link(&meta) || !meta.file_type().is_dir() {
        return Err(format!(
            "tree root must be a real directory: {}",
            root.display()
        ));
    }
    let mut out = Vec::new();
    walk_tree(root, root, &mut out)?;
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

fn tree_digest(files: &[FileEntry]) -> String {
    let mut sorted = files.to_vec();
    sorted.sort_by(|a, b| a.name.cmp(&b.name));
    let mut buf = Vec::new();
    for f in &sorted {
        buf.extend_from_slice(f.name.as_bytes());
        buf.push(b'\t');
        buf.extend_from_slice(format!("{:o}", f.mode).as_bytes());
        buf.push(b'\t');
        buf.extend_from_slice(f.bytes.to_string().as_bytes());
        buf.push(b'\t');
        buf.extend_from_slice(f.sha256.as_bytes());
        buf.push(b'\n');
    }
    sha256_hex(&buf)
}

#[cfg(windows)]
fn runtime_libraries_self() -> Result<Vec<String>, String> {
    use std::ffi::{c_void, OsString};
    use std::os::windows::ffi::OsStringExt;
    type Handle = *mut c_void;
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcess() -> Handle;
        fn K32EnumProcessModules(
            proc: Handle,
            modules: *mut Handle,
            len: u32,
            needed: *mut u32,
        ) -> i32;
        fn GetModuleFileNameW(module: Handle, name: *mut u16, len: u32) -> u32;
        fn GetSystemDirectoryW(dir: *mut u16, len: u32) -> u32;
    }

    // Query the current image, matching the Linux /proc/self/maps contract.
    let mut modules = [std::ptr::null_mut(); 1024];
    let mut needed = 0;
    let capacity = std::mem::size_of_val(&modules) as u32;
    // SAFETY: valid current-process pseudo-handle, writable array of HMODULEs
    // with its exact byte size, and a writable DWORD receive the snapshot.
    let ok = unsafe {
        K32EnumProcessModules(
            GetCurrentProcess(),
            modules.as_mut_ptr(),
            capacity,
            &mut needed,
        )
    };
    let width = std::mem::size_of::<Handle>() as u32;
    if ok == 0 || needed == 0 || needed > capacity || needed % width != 0 {
        return Err(format!(
            "K32EnumProcessModules: invalid snapshot ({ok}, {needed})"
        ));
    }
    let mut buf = vec![0u16; 32768];
    // SAFETY: buf is writable for the supplied length in UTF-16 code units.
    let n = unsafe { GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
    if n == 0 || n >= buf.len() {
        return Err("GetSystemDirectoryW failed".into());
    }
    let system = PathBuf::from(OsString::from_wide(&buf[..n]));
    let mut paths = Vec::new();
    for &module in &modules[..(needed / width) as usize] {
        // SAFETY: module belongs to this process and the output slice is live.
        let n = unsafe { GetModuleFileNameW(module, buf.as_mut_ptr(), buf.len() as u32) } as usize;
        if n == 0 || n >= buf.len() {
            return Err("GetModuleFileNameW failed".into());
        }
        paths.push(PathBuf::from(OsString::from_wide(&buf[..n])));
    }
    let exe = std::env::current_exe().map_err(|e| format!("current SDK path: {e}"))?;
    let image = std::fs::read(exe).map_err(|e| format!("read SDK executable: {e}"))?;
    sdk_pe::runtime_libraries(&system, &paths, &sdk_pe::imports(&image)?)
}

#[cfg(not(windows))]
fn runtime_libraries_self() -> Result<Vec<String>, String> {
    let maps = std::fs::read_to_string("/proc/self/maps")
        .map_err(|e| format!("read /proc/self/maps: {e}"))?;
    let mut libs = BTreeSet::new();
    for line in maps.lines() {
        let Some(path) = line.split_whitespace().last() else {
            continue;
        };
        if !path.starts_with('/') {
            continue;
        }
        let Some(name) = Path::new(path).file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let relevant =
            (name.starts_with("lib") && name.contains(".so")) || name.starts_with("ld-linux");
        if relevant {
            libs.insert(name.to_string());
        }
    }
    Ok(libs.into_iter().collect())
}

fn runtime_libraries_for_tool(tool: &Path) -> Result<Vec<String>, String> {
    let out = Command::new(tool)
        .arg("deps")
        .output()
        .map_err(|e| format!("run {} deps: {e}", tool.display()))?;
    if !out.status.success() {
        return Err(format!(
            "{} deps failed (exit {:?}): {}",
            tool.display(),
            out.status.code(),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let text = String::from_utf8(out.stdout)
        .map_err(|_| format!("{} deps output is not UTF-8", tool.display()))?;
    let mut libs = BTreeSet::new();
    for line in text.lines() {
        if let Some(name) = line.strip_prefix("LIB ") {
            if !name.trim().is_empty() {
                libs.insert(name.trim().to_string());
            }
        } else if line == "M5SDK|deps|status=ok" {
            continue;
        } else if !line.is_empty() {
            return Err(format!("{} deps unexpected line: {line}", tool.display()));
        }
    }
    if libs.is_empty() {
        return Err(format!("{} deps reported no libraries", tool.display()));
    }
    Ok(libs.into_iter().collect())
}

fn build_rustc_version() -> String {
    Command::new("rustc")
        .arg("--version")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown".to_string())
}

fn source_commit() -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root_s = root.to_string_lossy().into_owned();
    let head = Command::new("git")
        .args(["-C", root_s.as_str(), "rev-parse", "HEAD"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown".to_string());
    let dirty = Command::new("git")
        .args(["-C", root_s.as_str(), "status", "--porcelain"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| !o.stdout.is_empty())
        .unwrap_or(true);
    if dirty && head != "unknown" {
        format!("{head}-dirty")
    } else {
        head
    }
}

fn overlays_field(overlays: &[String]) -> String {
    if overlays.is_empty() {
        "none".to_string()
    } else {
        overlays.join(",")
    }
}

fn closure_entries_from_tree(files: &[FileEntry]) -> Vec<FileEntry> {
    files
        .iter()
        .map(|f| FileEntry {
            name: f.name.clone(),
            mode: 0o644,
            bytes: f.bytes,
            sha256: f.sha256.clone(),
        })
        .collect()
}

struct StagingGuard {
    path: PathBuf,
    armed: bool,
}

impl Drop for StagingGuard {
    fn drop(&mut self) {
        if self.armed {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }
}

fn create_package_staging(parent: &Path, file_name: &str) -> Result<PathBuf, String> {
    let pid = std::process::id();
    for _ in 0..1024 {
        let seq = PACKAGE_SEQ.fetch_add(1, Ordering::Relaxed);
        let candidate = parent.join(format!(".m5-sdk-staging-{file_name}-{pid}-{seq}"));
        match std::fs::create_dir(&candidate) {
            Ok(()) => return Ok(candidate),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("create staging dir {}: {e}", candidate.display())),
        }
    }
    Err(format!(
        "exhausted staging attempts under {}",
        parent.display()
    ))
}

fn delivery_readme(m: &Manifest, closure_bytes: u64, template_bytes: u64) -> String {
    let libs = if m.runtime_libraries.is_empty() {
        "none".to_string()
    } else {
        m.runtime_libraries.join(", ")
    };
    format!(
        "# M5 generated AACE frontend offline SDK\n\n\
PLAN-1442 · schema `{schema}` · SDK `{sdk}` · config `{config}` · profile `{profile}`\n\n\
## Scope\n\n\
The package is specific to the declared runtime host and target.\n\n\
## Contents\n\n\
- `{TOOL_REL}` — native tool, {tool_bytes} bytes, SHA-256 `{tool_sha}`,\n\
  tool version `{tool_version}`.\n\
- `closure/` — the original ten-file assembled closure ({closure_bytes} bytes), never edited.\n\
- `template/` — std-only consumer Cargo project + `verify.sh` ({template_bytes} bytes).\n\
- `manifest.m5sdk` — outer declaration of tool, closure, template and runtime deps.\n\n\
Component bytes: {excl} (tool {tool_bytes} + closure {closure_bytes} + template\n\
{template_bytes}); `manifest.m5sdk` and this README add about 4 KB each. The independently\n\
delivered trusted manifest must be kept outside this directory and passed with `--trusted`.\n\
## Tool/generator provenance (separately recorded)\n\n\
- Generator: `{generator}` from `auto-parser` commit `{generator_commit}`;\n\
  grammar `{grammar_path}` SHA-256 `{grammar_source_sha256}`;\n\
  generator lock (`profiles.locked.json`) SHA-256 `{generator_lock}`.\n\
- Tool: `{tool_version}` built with repository `Cargo.lock` SHA-256 `{tool_lock}`,\n\
  source commit `{tool_source_commit}`, rustc `{build_rustc}`.\n\
- Build host: `{build_host}`; runtime host: `{runtime_host}`; target: `{target}`.\n\
- Required system libraries: {libs}.\n\n\
## Minimal offline recipe\n\n\
1. Producer: from the locked checkout run `m5-frontend-sdk package --config <config>\n\
   --out <delivery>/<cfg>/package --trusted-out <delivery>/<cfg>/trusted.m5sdk`; then\n\
   deliver `package/` and `trusted.m5sdk` independently (trusted outside package).\n\
2. Copy `package/template/` to a blank consumer directory; build there with empty\n\
   `CARGO_HOME`, isolated `HOME`/`CARGO_TARGET_DIR`, and `cargo build --offline --locked`.\n\
3. Install package under `<install-root>/<version>/`, write `<version>` to\n\
   `<install-root>/active`, and run the consumer with `--trusted <external-file>\n\
   --source <runtime-source-file>` from a fresh process.\n\
4. For update/rollback, preflight a sibling `<version>/` while the old `active` stays\n\
   selected: `--version <candidate> --verify-only`. Switch `active` only after preflight\n\
   passes; restore the old selector to roll back.\n\
5. PLAN-1459 offline parse cache: pass `--cache <absolute-dir>` (consumer) / `--cache`\n\
   (this tool's `parse`) to consult the real PLAN-1444 entry embedded in this tool\n\
   before the producer runs. One slot per source input; a record of another\n\
   generation is refused by the admission (`admit_code=8`), a corrupt store is never\n\
   read, and a rebuild after either goes to a new isolated `genN` whose `visible`\n\
   pointer is switched atomically only after the publish. Diagnostic inputs are never\n\
   cached (`action=direct`). `reference-nodes` prints the independent Rust reference\n\
   rows the cached nodes are compared with. Recovery and the PLAN-1461 handoff are in\n\
   the template README.\n\
The package binds the delivered executable bytes. Unix staging strips symbols.\n\
MSVC packaging preserves the PE image and omits the separate PDB.\n\
The repository lock, generator lock and generator source are recorded separately\n\
above; the delivered tool and generator closure remain independent inputs.\n\n\
## Failure classes (rejected before use)\n\n\
Consumer rejections: `manifest-mismatch`, `host-mismatch`, `unsupported-tool-version`,\n\
`missing-runtime-dependency`, `tool-missing`, `tool-sha-mismatch`, `closure-missing`,\n\
`closure-entry-mismatch`, `closure-module-missing`, `closure-sha-mismatch`,\n\
`trusted-not-absolute`, `trusted-inside-sdk`, `trusted-missing`, `active-missing`,\n\
`active-invalid`, `sdk-root-missing`, `sdk-root-invalid`, `closure-invalid`,\n\
`closure-module-invalid`, `tool-failed`, `tool-output-invalid`, `usage`. The tool\n\
rejects configuration/profile/overlay/template/README/generated-module drift before\n\
parse via its inner PLAN-1438 lock and identity checks (reported by the consumer as\n\
`tool-failed` with the named detail).\n\
## M8.5 handoff (Windows / Aunix)\n\n\
This package targets only the declared native host. Other hosts require a native\n\
toolchain, loader, system library inventory, installation checks, and a rebuilt\n\
generated closure from the equivalent generator lock. Rebuild steps: build\n\
`m5-frontend-sdk` there with `--offline --locked`, regenerate/verify the five generated\n\
modules with the locked generator, package on that host, and run the same consumer\n\
build/preflight/update/rollback acceptance on that host. The existing ten-file closure\n\
and repository grammar are untouched; no product-line acceptance is implied.\n",
        schema = m.schema,
        sdk = m.sdk_version,
        config = m.config,
        profile = m.profile,
        tool_bytes = m.tool_bytes,
        tool_sha = m.tool_sha256,
        tool_version = m.tool_version,
        closure_bytes = closure_bytes,
        template_bytes = template_bytes,
        excl = m.tool_bytes + closure_bytes + template_bytes,
        generator = m.generator,
        generator_commit = m.generator_commit,
        grammar_path = m.grammar_path,
        grammar_source_sha256 = m.grammar_source_sha256,
        generator_lock = m.generator_lock_sha256,
        tool_lock = m.tool_lock_sha256,
        tool_source_commit = m.tool_source_commit,
        build_rustc = m.build_rustc,
        build_host = m.build_host,
        runtime_host = m.runtime_host,
        target = m.target,
        libs = libs,
    )
}

/// Package one verified generated profile into an SDK delivery directory.
/// `tool_bin` is the native `m5-frontend-sdk` executable to deliver; the
/// production CLI passes its own path, tests pass the independently built
/// example binary.
fn package_sdk(
    config: &str,
    bundle_dir: Option<&Path>,
    out_dir: &Path,
    trusted_out: &Path,
    tool_bin: &Path,
) -> Result<Manifest, String> {
    if !out_dir.is_absolute() {
        return Err(format!(
            "SDK output dir must be absolute: {}",
            out_dir.display()
        ));
    }
    if !trusted_out.is_absolute() {
        return Err(format!(
            "trusted manifest output must be absolute: {}",
            trusted_out.display()
        ));
    }
    if trusted_out.starts_with(out_dir) {
        return Err(format!(
            "trusted manifest must be delivered outside the SDK package: {} is inside {}",
            trusted_out.display(),
            out_dir.display()
        ));
    }
    let parent = out_dir
        .parent()
        .ok_or_else(|| format!("SDK output dir has no parent: {}", out_dir.display()))?;
    let file_name = out_dir
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or_else(|| {
            format!(
                "SDK output dir has invalid final name: {}",
                out_dir.display()
            )
        })?;
    ensure_absent(out_dir, "SDK output directory")?;
    ensure_absent(trusted_out, "trusted manifest")?;
    std::fs::create_dir_all(parent)
        .map_err(|e| format!("create SDK output parent {}: {e}", parent.display()))?;

    let staging = create_package_staging(parent, file_name)?;
    let mut guard = StagingGuard {
        path: staging.clone(),
        armed: true,
    };

    let closure_dir = staging.join(CLOSURE_REL);
    let published = publish_assembled_profile(config, bundle_dir, &closure_dir)?;
    let bundle: ValidatedBundle = published.bundle;
    let locked =
        locked_profile(config).ok_or_else(|| format!("unknown locked profile `{config}`"))?;
    if bundle.contract_version != 2 || bundle.codec_version != 6 {
        return Err(format!(
            "unexpected contract/codec {} / {}",
            bundle.contract_version, bundle.codec_version
        ));
    }
    if bundle.overlays
        != locked
            .overlays
            .iter()
            .map(|s| s.to_string())
            .collect::<Vec<_>>()
    {
        return Err(format!(
            "bundle overlays {:?} differ from lock {:?}",
            bundle.overlays, locked.overlays
        ));
    }

    let raw_tool_bytes = read_regular(tool_bin, "tool binary to package")?;
    let tool_path_stage = staging.join(TOOL_REL);
    write_new_synced(&tool_path_stage, &raw_tool_bytes, 0o755)?;
    // MSVC debug symbols live in a separate PDB. Preserve the exact PE image.
    #[cfg(windows)]
    auto_host_runtime::aace_cli::verify_pe_x64_bytes(&raw_tool_bytes, TOOL_REL)
        .map_err(|e| format!("native SDK tool: {e:?}"))?;
    #[cfg(not(windows))]
    {
        // Minimal delivery: strip debug/symbol tables from the staged copy. The
        // manifest digests bind the exact stripped bytes the receiver executes.
        let strip = Command::new(std::env::var_os("STRIP").unwrap_or_else(|| "strip".into()))
            .arg(&tool_path_stage)
            .output()
            .map_err(|e| {
                format!(
                    "run strip on staged tool {}: {e}",
                    tool_path_stage.display()
                )
            })?;
        if !strip.status.success() {
            return Err(format!(
                "strip staged tool {} failed: {}",
                tool_path_stage.display(),
                String::from_utf8_lossy(&strip.stderr).trim()
            ));
        }
    }
    let tool_bytes = read_regular(&tool_path_stage, "staged native tool")?;
    if tool_bytes.is_empty() {
        return Err("staged native tool is empty".into());
    }

    for tf in TEMPLATE_FILES {
        let path = staging.join(TEMPLATE_REL).join(tf.rel);
        write_new_synced(&path, tf.body.as_bytes(), tf.mode)?;
    }

    let closure_tree = tree_snapshot(&closure_dir)?;
    if closure_tree.len() != 10 {
        return Err(format!(
            "published closure must contain exactly 10 files, got {}",
            closure_tree.len()
        ));
    }
    let closure_bytes: u64 = closure_tree.iter().map(|f| f.bytes).sum();
    let closure_entries = closure_entries_from_tree(&closure_tree);
    let closure_digest = tree_digest(&closure_tree);

    let template_dir = staging.join(TEMPLATE_REL);
    let template_tree = tree_snapshot(&template_dir)?;
    let template_bytes: u64 = template_tree.iter().map(|f| f.bytes).sum();
    let template_digest = tree_digest(&template_tree);

    let runtime_libraries = runtime_libraries_for_tool(&tool_path_stage)?;
    let overlays = overlays_field(&bundle.overlays);
    let mut manifest = Manifest {
        schema: SDK_SCHEMA.to_string(),
        sdk_version: SDK_VERSION.to_string(),
        config: bundle.config.clone(),
        profile: bundle.profile.clone(),
        overlays,
        grammar_name: bundle.grammar_name.clone(),
        grammar_id: bundle.grammar_id.clone(),
        source_hash: bundle.source_hash.clone(),
        domain_map_hash: bundle.domain_map_hash.clone(),
        modules_digest: bundle.modules_digest.clone(),
        generator: bundle.generator.clone(),
        generator_commit: AUTO_PARSER_COMMIT.to_string(),
        generator_lock_sha256: sha256_hex(GENERATOR_LOCK_SOURCE.as_bytes()),
        grammar_path: GRAMMAR_PATH.to_string(),
        grammar_source_sha256: GRAMMAR_SOURCE_SHA256.to_string(),
        contract_version: bundle.contract_version,
        codec_version: bundle.codec_version,
        tool_version: TOOL_VERSION.to_string(),
        tool_path: TOOL_REL.to_string(),
        tool_bytes: tool_bytes.len() as u64,
        tool_sha256: sha256_hex(&tool_bytes),
        build_host: format!("{}/{}", std::env::consts::OS, std::env::consts::ARCH),
        build_rustc: build_rustc_version(),
        tool_source_commit: source_commit(),
        tool_lock_sha256: sha256_hex(TOOL_LOCK_SOURCE.as_bytes()),
        runtime_host: format!("{}/{}", std::env::consts::OS, std::env::consts::ARCH),
        target: current_target(),
        runtime_libraries,
        closure_path: CLOSURE_REL.to_string(),
        closure_tree_sha256: closure_digest,
        closure_files: closure_entries,
        template_path: TEMPLATE_REL.to_string(),
        template_tree_sha256: template_digest,
        template_files: template_tree,
        delivery_readme_sha256: String::new(),
        delivery_readme_bytes: 0,
    };
    let readme = delivery_readme(&manifest, closure_bytes, template_bytes);
    let readme_path = staging.join(README_FILE);
    write_new_synced(&readme_path, readme.as_bytes(), 0o644)?;
    manifest.delivery_readme_sha256 = sha256_hex(readme.as_bytes());
    manifest.delivery_readme_bytes = readme.len() as u64;
    let manifest_text = render_manifest(&manifest);

    write_new_synced(
        &staging.join(MANIFEST_FILE),
        manifest_text.as_bytes(),
        0o644,
    )?;
    ensure_absent(out_dir, "SDK output directory")?;
    std::fs::rename(&staging, out_dir).map_err(|e| {
        format!(
            "publish SDK {} -> {}: {e}",
            staging.display(),
            out_dir.display()
        )
    })?;
    guard.armed = false;

    if let Some(parent) = trusted_out.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("create trusted manifest parent {}: {e}", parent.display()))?;
    }
    write_new_synced(trusted_out, manifest_text.as_bytes(), 0o644)?;
    Ok(manifest)
}

// ---------------------------------------------------------------------------
// Verification
// ---------------------------------------------------------------------------

#[derive(Debug)]
struct VerifiedSdk {
    manifest: Manifest,
    sdk_root: PathBuf,
    tool_path: PathBuf,
    trusted_path: PathBuf,
    closure_dir: PathBuf,
    closure_files: Vec<(String, String)>,
}

fn verify_manifest_shape(m: &Manifest) -> Result<(), String> {
    if m.schema != SDK_SCHEMA {
        return Err(format!("unsupported manifest schema `{}`", m.schema));
    }
    if m.sdk_version != SDK_VERSION {
        return Err(format!("unsupported SDK version `{}`", m.sdk_version));
    }
    if m.tool_version != TOOL_VERSION {
        return Err(format!("unsupported tool version `{}`", m.tool_version));
    }
    if m.tool_path != TOOL_REL {
        return Err(format!("unexpected tool path `{}`", m.tool_path));
    }
    if m.closure_path != CLOSURE_REL {
        return Err(format!("unexpected closure path `{}`", m.closure_path));
    }
    if m.template_path != TEMPLATE_REL {
        return Err(format!("unexpected template path `{}`", m.template_path));
    }
    if locked_profile(&m.config).is_none() {
        return Err(format!("config `{}` has no independent lock", m.config));
    }
    let locked = locked_profile(&m.config).unwrap();
    let expected_overlays = if locked.overlays.is_empty() {
        "none".to_string()
    } else {
        locked.overlays.join(",")
    };
    if m.overlays != expected_overlays {
        return Err(format!(
            "manifest overlays `{}` != lock `{expected_overlays}`",
            m.overlays
        ));
    }
    if m.profile != locked.profile {
        return Err(format!(
            "manifest profile `{}` != lock `{}`",
            m.profile, locked.profile
        ));
    }
    if m.contract_version != 2 || m.codec_version != 6 {
        return Err(format!(
            "unsupported contract/codec {}/{}",
            m.contract_version, m.codec_version
        ));
    }
    Ok(())
}

fn verify_sdk(sdk_dir: &Path, trusted_path: &Path) -> Result<VerifiedSdk, String> {
    if !sdk_dir.is_absolute() {
        return Err(format!("SDK dir must be absolute: {}", sdk_dir.display()));
    }
    if !trusted_path.is_absolute() {
        return Err(format!(
            "trusted manifest path must be absolute: {}",
            trusted_path.display()
        ));
    }
    let sdk_meta = std::fs::symlink_metadata(sdk_dir)
        .map_err(|e| format!("SDK dir missing/unreadable {}: {e}", sdk_dir.display()))?;
    if is_link(&sdk_meta) || !sdk_meta.file_type().is_dir() {
        return Err(format!(
            "SDK root must be a real directory: {}",
            sdk_dir.display()
        ));
    }
    let sdk_root = std::fs::canonicalize(sdk_dir)
        .map_err(|e| format!("canonicalize SDK dir {}: {e}", sdk_dir.display()))?;
    let trusted_bytes = read_regular(trusted_path, "trusted manifest")?;
    let trusted_canon = std::fs::canonicalize(trusted_path).map_err(|e| {
        format!(
            "canonicalize trusted manifest {}: {e}",
            trusted_path.display()
        )
    })?;
    if trusted_canon.starts_with(&sdk_root) {
        return Err(format!(
            "trusted manifest must be outside SDK package: {} inside {}",
            trusted_path.display(),
            sdk_root.display()
        ));
    }
    let package_bytes = read_regular(&sdk_root.join(MANIFEST_FILE), "package manifest")?;
    if package_bytes != trusted_bytes {
        return Err("package manifest bytes differ from independently trusted manifest".into());
    }
    let trusted_text = std::str::from_utf8(&trusted_bytes)
        .map_err(|_| "trusted manifest is not UTF-8".to_string())?;
    let manifest = parse_manifest(trusted_text)?;
    verify_manifest_shape(&manifest)?;

    let actual_host = format!("{}/{}", std::env::consts::OS, std::env::consts::ARCH);
    if manifest.runtime_host != actual_host {
        return Err(format!(
            "host mismatch: manifest runtime_host `{}` != actual `{actual_host}`",
            manifest.runtime_host
        ));
    }
    let actual_target = current_target();
    if manifest.target != actual_target {
        return Err(format!(
            "target mismatch: manifest target `{}` != actual `{actual_target}`",
            manifest.target
        ));
    }

    let tool_path = sdk_root.join(TOOL_REL);
    let tool_bytes = read_regular(&tool_path, "installed tool")?;
    let actual_tool_sha = sha256_hex(&tool_bytes);
    if tool_bytes.len() as u64 != manifest.tool_bytes || actual_tool_sha != manifest.tool_sha256 {
        return Err(format!(
            "tool mismatch: expected {} bytes ({}) got {} bytes ({})",
            manifest.tool_bytes,
            manifest.tool_sha256,
            tool_bytes.len(),
            actual_tool_sha
        ));
    }

    // Inspect the delivered process only after its independently trusted
    // length and digest have been checked. Test harness DLLs are unrelated.
    #[cfg(windows)]
    let actual_libs = {
        let dir = sdk_root.join("tool");
        if !std::fs::symlink_metadata(&dir).is_ok_and(|m| m.is_dir() && !is_link(&m))
            || !std::fs::read_dir(&dir).is_ok_and(|mut entries| {
                entries
                    .next()
                    .is_some_and(|entry| entry.is_ok_and(|e| e.path() == tool_path))
                    && entries.next().is_none()
            })
        {
            return Err("expected an isolated native tool directory".into());
        }
        runtime_libraries_for_tool(&tool_path)?
    };
    #[cfg(not(windows))]
    let actual_libs = runtime_libraries_self()?;
    let expected_libs: Vec<String> = manifest.runtime_libraries.clone();
    if actual_libs != expected_libs {
        let missing: Vec<&String> = expected_libs
            .iter()
            .filter(|l| !actual_libs.iter().any(|a| a == *l))
            .collect();
        let unexpected: Vec<&String> = actual_libs
            .iter()
            .filter(|l| !expected_libs.iter().any(|e| e == *l))
            .collect();
        return Err(format!(
            "runtime dependency mismatch: missing [{}] unexpected [{}]",
            missing
                .iter()
                .map(|s| s.as_str())
                .collect::<Vec<_>>()
                .join(", "),
            unexpected
                .iter()
                .map(|s| s.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }

    let closure_dir = sdk_root.join(CLOSURE_REL);
    let (bundle, closure_files) = reopen_assembled_profile(&manifest.config, &closure_dir)
        .map_err(|e| format!("closure validation failed: {e}"))?;
    let expected_overlays = if bundle.overlays.is_empty() {
        "none".to_string()
    } else {
        bundle.overlays.join(",")
    };
    if bundle.config != manifest.config
        || bundle.profile != manifest.profile
        || expected_overlays != manifest.overlays
        || bundle.generator != manifest.generator
        || bundle.grammar_name != manifest.grammar_name
        || bundle.grammar_id != manifest.grammar_id
        || bundle.source_hash != manifest.source_hash
        || bundle.domain_map_hash != manifest.domain_map_hash
        || bundle.modules_digest != manifest.modules_digest
    {
        return Err(format!(
            "manifest identity mismatch: closure config/profile/overlays/generator/grammar/source/domain/modules do not match trusted manifest"
        ));
    }
    if manifest.generator_commit != AUTO_PARSER_COMMIT
        || manifest.grammar_path != GRAMMAR_PATH
        || manifest.grammar_source_sha256 != GRAMMAR_SOURCE_SHA256
    {
        return Err("manifest generator path/commit/grammar digest mismatch".into());
    }
    if manifest.tool_lock_sha256 != sha256_hex(TOOL_LOCK_SOURCE.as_bytes())
        || manifest.generator_lock_sha256 != sha256_hex(GENERATOR_LOCK_SOURCE.as_bytes())
    {
        return Err("manifest recorded tool/generator lock digest mismatch".into());
    }

    let closure_tree = tree_snapshot(&closure_dir)?;
    if closure_tree.len() != manifest.closure_files.len() {
        return Err(format!(
            "closure file count mismatch: expected {}, got {}",
            manifest.closure_files.len(),
            closure_tree.len()
        ));
    }
    let normalized_actual: Vec<FileEntry> = closure_tree
        .iter()
        .map(|f| FileEntry {
            name: f.name.clone(),
            mode: 0o644,
            bytes: f.bytes,
            sha256: f.sha256.clone(),
        })
        .collect();
    if normalized_actual != manifest.closure_files {
        return Err("closure file list/bytes/SHA-256 mismatch against trusted manifest".into());
    }
    if tree_digest(&closure_tree) != manifest.closure_tree_sha256 {
        return Err("closure tree digest mismatch against trusted manifest".into());
    }

    let template_dir = sdk_root.join(TEMPLATE_REL);
    let template_tree = tree_snapshot(&template_dir)?;
    if template_tree != manifest.template_files
        || tree_digest(&template_tree) != manifest.template_tree_sha256
    {
        return Err("template tree mismatch against trusted manifest".into());
    }

    let readme_bytes = read_regular(&sdk_root.join(README_FILE), "delivery README")?;
    if readme_bytes.len() as u64 != manifest.delivery_readme_bytes
        || sha256_hex(&readme_bytes) != manifest.delivery_readme_sha256
    {
        return Err("delivery README mismatch against trusted manifest".into());
    }

    Ok(VerifiedSdk {
        manifest,
        sdk_root,
        tool_path,
        trusted_path: trusted_canon,
        closure_dir,
        closure_files,
    })
}

// ---------------------------------------------------------------------------
// Independent Rust reference
// ---------------------------------------------------------------------------

fn reference_grammar(config: &str) -> Result<GrammarProgram, String> {
    let locked = locked_profile(config).ok_or_else(|| format!("unknown config `{config}`"))?;
    let mut overlay_refs: Vec<&str> = Vec::with_capacity(locked.overlays.len());
    for name in locked.overlays {
        let src = match *name {
            "auto-age" => OVERLAY_AGE,
            "auto-config" => OVERLAY_CONFIG,
            "auto-file-mode" => OVERLAY_FILE_MODE,
            "auto-ui-component" => OVERLAY_UI_COMPONENT,
            other => return Err(format!("unknown overlay `{other}`")),
        };
        overlay_refs.push(src);
    }
    if overlay_refs.is_empty() {
        compile_profile_overlay(AUTO_SOURCE_GRAMMAR, Some(locked.profile), &[])
            .map_err(|e| format!("reference grammar: {e:?}"))
    } else {
        compile_profile_overlay(AUTO_SOURCE_GRAMMAR, Some(locked.profile), &overlay_refs)
            .map_err(|e| format!("reference grammar+overlay: {e:?}"))
    }
}

struct SliceText<'a>(&'a [u8]);

impl CtxTokenText for SliceText<'_> {
    fn token_equals(&self, start: u64, end: u64, want: &str) -> bool {
        self.0
            .get(start as usize..end as usize)
            .is_some_and(|b| b == want.as_bytes())
    }
}

fn reference_parse(config: &str, src: &str) -> Result<(GrammarProgram, ParseOutput), String> {
    let grammar = reference_grammar(config)?;
    let scanner =
        CompiledScanner::compile(&grammar).map_err(|e| format!("reference scanner: {e:?}"))?;
    let snap = Snapshot::from_text(&Rc::new(PageStore::new()), src);
    let ctx = SliceText(src.as_bytes());
    let out = parse_snapshot_with_ctx(
        &grammar,
        &scanner,
        &snap,
        &ace_syntax_runtime::program::Budget::default(),
        Some(&ctx),
    )
    .map_err(|e| format!("reference parse: {e:?}"))?;
    Ok((grammar, out))
}

fn normalize_cst(canon: &str) -> String {
    canon
        .replace("4294967295", "-1")
        .replace("n4294967294", "n-1")
        .replace("n4294967293", "n-2")
        .replace("n4294967292", "n-3")
        .replace("n4294967291", "n-4")
}

fn reference_ast_rows(tree: &CstTree, grammar: &GrammarProgram, _src: &str) -> Vec<String> {
    let mut rows = Vec::new();
    let mut stack: Vec<(u32, i64, u32)> = vec![(tree.root, -1, NO_FIELD)];
    let mut next = 0i64;
    while let Some((node_id, parent, field)) = stack.pop() {
        let node = tree.node(node_id);
        if node.flags & FLAG_TRIVIA != 0 {
            continue;
        }
        let kind = match node.kind {
            KIND_ERROR => "error".to_string(),
            KIND_MISSING => "missing".to_string(),
            KIND_CALL => "call".to_string(),
            KIND_POSTFIX => "postfix".to_string(),
            k if k >= RULE_KIND_BASE => grammar.rule_name(k - RULE_KIND_BASE).to_string(),
            k => grammar.token_name(k - TOKEN_KIND_BASE).to_string(),
        };
        let role = if field == NO_FIELD {
            "_".to_string()
        } else {
            grammar.field_names[field as usize].clone()
        };
        let (start, end) = tree.abs_range(node_id);
        rows.push(format!(
            "{parent} {role} {kind} {start}..{end} 0 0 {}",
            node.flags
        ));
        let children = tree.children(node_id);
        let fields = tree.child_fields(node_id);
        let idx = next;
        next += 1;
        for (child, f) in children.into_iter().zip(fields).rev() {
            stack.push((child, idx, f));
        }
    }
    rows
}

fn format_sections(cst: &str, diags: &str, ast: &str) -> String {
    let mut s = String::new();
    s.push_str("CST\n");
    s.push_str(cst);
    s.push('\n');
    s.push_str("DIAGS\n");
    if !diags.is_empty() {
        s.push_str(diags);
        s.push('\n');
    }
    s.push_str("AST\n");
    s.push_str(ast);
    s.push('\n');
    s
}

fn reference_sections(config: &str, src: &str) -> Result<String, String> {
    let (grammar, parsed) = reference_parse(config, src)?;
    let cst = normalize_cst(&parsed.tree.canonical());
    let cst = cst.trim_end_matches('\n');
    let mut diags = String::new();
    for (i, d) in parsed.tree.diags.iter().enumerate() {
        if i > 0 {
            diags.push('\n');
        }
        diags.push_str(&format!("{}..{} {}", d.start, d.end, d.message));
    }
    let rows = reference_ast_rows(&parsed.tree, &grammar, src);
    let ast = rows.join("\n");
    Ok(format_sections(cst, &diags, &ast))
}

// ---------------------------------------------------------------------------
// AV execution of the real generated closure
// ---------------------------------------------------------------------------

fn retain_reachable_std_inputs(
    std_inputs: Vec<PackageModuleInput>,
    app_files: &[(String, String)],
) -> Vec<PackageModuleInput> {
    let mut by_id: BTreeMap<String, PackageModuleInput> = BTreeMap::new();
    for inp in std_inputs {
        by_id.insert(inp.id.clone(), inp);
    }
    let collect_std_refs = |src: &str, out: &mut Vec<String>| {
        for line in src.lines() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("use std.") {
                if let Some(id) = rest.split('.').next() {
                    let clean = id.trim();
                    if !clean.is_empty() {
                        out.push(clean.to_string());
                    }
                }
            }
        }
    };
    let mut queue = Vec::new();
    for (_, src) in app_files {
        collect_std_refs(src, &mut queue);
    }
    let mut keep = BTreeSet::new();
    while let Some(id) = queue.pop() {
        if !keep.insert(id.clone()) {
            continue;
        }
        if let Some(inp) = by_id.get(&id) {
            collect_std_refs(&inp.source, &mut queue);
        }
    }
    by_id
        .into_iter()
        .filter(|(id, _)| keep.contains(id))
        .map(|(_, inp)| inp)
        .collect()
}

fn auto_str_lit(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn profile_driver_main(src: &str) -> String {
    let src_lit = auto_str_lit(src);
    format!(
        r#"use app.paged.paged_new
use app.paged.paged_get
use app.paged.paged_len
use app.profile_identity.config_name
use app.profile_identity.profile_name
use app.profile_identity.generator_commit
use app.profile_identity.grammar_source_sha256
use app.profile_identity.grammar_name as locked_grammar_name
use app.profile_identity.grammar_id as locked_grammar_id
use app.profile_identity.source_hash as locked_source_hash
use app.profile_identity.domain_map_hash as locked_domain_hash
use app.profile_identity.overlay_list as locked_overlays
use app.profile_identity.modules_digest as locked_modules
use app.profile_identity.contract_version as locked_contract
use app.profile_identity.codec_version as locked_codec
use app.profile_identity.internal_page_elems as locked_internal_page
use app.profile_identity.host_page_elems as locked_host_page
use app.profile_identity.max_source_bytes as locked_max_source
use app.aace_frontend_rt.rt_str_to_paged_bytes
use app.aace_frontend_rt.paged_to_host_checked
use app.aace_frontend_rt.rt_int_to_str
use app.semantic_tree.active_frontend_contract
use app.semantic_frontend.frontend_grammar_name
use app.semantic_frontend.frontend_domain_map_hash
use app.semantic_frontend.frontend_codec_version
use app.semantic_frontend.frontend_overlay_count
use app.semantic_frontend.frontend_n_domain_roles
use app.semantic_frontend.frontend_parse_semantic_source
use app.semantic_frontend.frontend_observe_semantic_source
use app.semantic_frontend.frontend_cst_canonical
use app.semantic_frontend.frontend_ast_canonical
use app.semantic_frontend.frontend_render_diagnostics
use app.semantic_frontend.frontend_ast_stride
use app.semantic_frontend.frontend_rule_name
use app.semantic_frontend.frontend_n_rules
use app.semantic_frontend.frontend_n_tokens
use app.semantic_frontend.frontend_n_fields
use app.semantic_frontend.frontend_find_rule_kind
use app.semantic_frontend.frontend_extract_domain_role_rows
use app.semantic_frontend.frontend_domain_roles_canonical

fn host_src(s Str) List<List<int>> {{
    let internal = rt_str_to_paged_bytes(s)
    var host = paged_new()
    let _n = paged_to_host_checked(internal, host)
    return host
}}

fn main() Str {{
    var pg = List<int>.new()
    var firsts = paged_new()
    var nullable = paged_new()
    var meta = List<int>.new()
    meta.push(0)
    var trees = paged_new()
    var edges = paged_new()
    var decls = paged_new()
    var rows = paged_new()
    var diags = paged_new()
    var caps = paged_new()
    let wrapped = host_src({src_lit})
    var rws = paged_new()
    var rds = paged_new()
    let strict_rc = frontend_parse_semantic_source(pg, 0, wrapped, 0, 0, rws, rds, firsts, nullable)
    let strict_rows = paged_len(rws) / frontend_ast_stride()
    let strict_diags = paged_len(rds) / 4
    let obs_rc = frontend_observe_semantic_source(pg, 0, wrapped, 0, 0, meta, trees, edges, decls, rows, diags, caps)
    var out = "IDENTITY|id=generated-auto-av grammar_name=" + frontend_grammar_name() + " grammar_id=" + locked_grammar_id() + " source_hash=" + locked_source_hash() + " domain_hash=" + frontend_domain_map_hash() + " contract=" + rt_int_to_str(active_frontend_contract()) + " codec=" + rt_int_to_str(frontend_codec_version()) + " internal_page=" + rt_int_to_str(locked_internal_page()) + " host_page=" + rt_int_to_str(locked_host_page()) + " max_source=" + rt_int_to_str(locked_max_source()) + " rules=" + rt_int_to_str(frontend_n_rules(pg)) + " tokens=" + rt_int_to_str(frontend_n_tokens(pg)) + " fields=" + rt_int_to_str(frontend_n_fields(pg)) + " domain_roles=" + rt_int_to_str(frontend_n_domain_roles()) + " overlays_n=" + rt_int_to_str(frontend_overlay_count()) + "\n"
    out = out + "LOCKED|config=" + config_name() + " profile=" + profile_name() + " generator=" + generator_commit()
    out = out + " grammar_sha=" + grammar_source_sha256() + " grammar_name=" + locked_grammar_name()
    out = out + " grammar_id=" + locked_grammar_id() + " source_hash=" + locked_source_hash()
    out = out + " domain_hash=" + locked_domain_hash() + " overlays=" + locked_overlays()
    out = out + " modules=" + locked_modules() + " contract=" + rt_int_to_str(locked_contract()) + " codec=" + rt_int_to_str(locked_codec())
    out = out + " internal_page=" + rt_int_to_str(locked_internal_page()) + " host_page=" + rt_int_to_str(locked_host_page())
    out = out + " max_source=" + rt_int_to_str(locked_max_source()) + "\n"
    out = out + "STRICT|rc=" + rt_int_to_str(strict_rc) + " rows=" + rt_int_to_str(strict_rows) + " diags=" + rt_int_to_str(strict_diags) + "\n"
    out = out + "OBSERVE|rc=" + rt_int_to_str(obs_rc) + " root=" + rt_int_to_str(meta.get(0))
    out = out + " cst_nodes=" + rt_int_to_str(paged_len(trees) / 8) + " edges=" + rt_int_to_str(paged_len(edges) / 2)
    out = out + " rows=" + rt_int_to_str(obs_rc) + " diags=" + rt_int_to_str(paged_len(diags) / 4) + "\n"
    let strict_ast_text = frontend_ast_canonical(rws)
    let obs_ast_text = frontend_ast_canonical(rows)
    var same_rows = 0
    if (strict_ast_text == obs_ast_text) {{ same_rows = 1 }}
    out = out + "SAME_ROWS|" + rt_int_to_str(same_rows) + "\n"
    out = out + "CST\n" + frontend_cst_canonical(trees, edges, decls, meta.get(0)) + "DIAGS\n" + frontend_render_diagnostics(diags)
    out = out + frontend_ast_canonical(rows)
    var rrows = paged_new()
    let nrr = frontend_extract_domain_role_rows(rows, rrows)
    out = out + "ROLES|n=" + rt_int_to_str(nrr) + "\n"
    out = out + "QUERY|n_rules=" + rt_int_to_str(frontend_n_rules(pg))
    out = out + " first_rule=" + frontend_rule_name(pg, 0)
    out = out + " find_fn=" + rt_int_to_str(frontend_find_rule_kind(pg, "fn-item"))
    out = out + " n_domain_roles=" + rt_int_to_str(frontend_n_domain_roles()) + "\n"
    return out
}}
"#
    )
}

fn normalize_auto_output(raw: &str) -> Result<String, String> {
    let mut out = String::new();
    for prefix in ["IDENTITY|", "LOCKED|", "STRICT|", "OBSERVE|", "SAME_ROWS|"] {
        let line = raw
            .lines()
            .find(|l| l.starts_with(prefix))
            .ok_or_else(|| format!("generated driver output missing `{prefix}`"))?;
        out.push_str(line);
        out.push('\n');
    }
    let lines: Vec<&str> = raw.lines().collect();
    let cst_start = lines.iter().position(|l| *l == "CST");
    let diags_start = lines.iter().position(|l| *l == "DIAGS");
    let ast_start = lines.iter().position(|l| *l == "AST");
    let roles_start = lines.iter().position(|l| l.starts_with("ROLES|"));
    let (Some(cst_start), Some(diags_start), Some(ast_start), Some(roles_start)) =
        (cst_start, diags_start, ast_start, roles_start)
    else {
        return Err("generated driver output missing CST/DIAGS/AST/ROLES layout".into());
    };
    if !(cst_start < diags_start && diags_start < ast_start && ast_start < roles_start) {
        return Err("generated driver output sections out of order".into());
    }
    let cst = lines[cst_start + 1..diags_start].join("\n");
    let diags = lines[diags_start + 1..ast_start].join("\n");
    let ast = lines[ast_start + 1..roles_start].join("\n");
    out.push_str(&format_sections(&cst, &diags, &ast));
    out.push_str(lines[roles_start]);
    out.push('\n');
    if let Some(query) = lines.iter().find(|l| l.starts_with("QUERY|")) {
        out.push_str(query);
        out.push('\n');
    }
    Ok(out)
}

fn run_av_auto(tag: &str, files: &[(String, String)]) -> Result<String, String> {
    let (raw_std_inputs, needs_in) =
        ace_source_query::modules::packages::assemble_auto_package_stdlib_inputs(files);
    let mut inputs = retain_reachable_std_inputs(raw_std_inputs, files);
    for (name, source) in files {
        inputs.push(PackageModuleInput {
            package: "app".to_string(),
            version: "0.1.0".to_string(),
            id: name.strip_suffix(".at").unwrap_or(name).to_string(),
            source: source.clone(),
            provider: None,
        });
    }
    let mut caps = vec![
        PACKAGES_CAPABILITY.to_string(),
        RUNTIME_TEXT_CAPABILITY.to_string(),
    ];
    if needs_in {
        caps.push(ace_core::source::packages::IN_CAPABILITY.to_string());
    }
    let product = ace_source_query::modules::packages::compile_package_product_auto(
        &inputs,
        "app::main",
        &caps,
        BUDGET,
    )
    .map_err(|ds| {
        format!(
            "{tag} compile: {} {} {} @{}..{}",
            ds[0].module,
            ds[0].diagnostic.code,
            ds[0].diagnostic.message,
            ds[0].diagnostic.span.start,
            ds[0].diagnostic.span.end
        )
    })?;
    let dir = std::env::temp_dir().join(format!(
        "m5-sdk-av-{tag}-{}-{}",
        std::process::id(),
        SCRATCH_SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("create AV scratch {}: {e}", dir.display()))?;
    let result = (|| -> Result<String, String> {
        let av = ace_av::modules::packages::PackageAvTarget::cold(&dir, &product)
            .map_err(|e| format!("av cold {tag}: {e}"))?;
        let limits = ExecLimits {
            max_steps: 2_000_000_000,
            wall: std::time::Duration::from_secs(60),
            ..ExecLimits::default()
        };
        let (out, _trace) =
            ace_av_core::execute_program(&av.current, &limits, &ace_av_core::CancelFlag::default());
        drop(av);
        match out {
            ExecOutcome::Success {
                value: Value::Str(h),
                ..
            } => String::from_utf8(h.bytes().to_vec()).map_err(|e| format!("utf8 {tag}: {e}")),
            other => Err(format!("av run {tag}: {other:?}")),
        }
    })();
    let _ = std::fs::remove_dir_all(&dir);
    result
}

fn run_on_big_stack<T: Send + 'static, F: FnOnce() -> Result<T, String> + Send + 'static>(
    f: F,
) -> Result<T, String> {
    let handle = std::thread::Builder::new()
        .name("m5-sdk-parse".into())
        .stack_size(32 * 1024 * 1024)
        .spawn(f)
        .map_err(|e| format!("spawn parse thread: {e}"))?;
    handle
        .join()
        .map_err(|_| "parse thread panicked".to_string())?
}

fn parse_with_closure(closure: &[(String, String)], src: &str) -> Result<String, String> {
    let mut mods = closure.to_vec();
    mods.push(("main.at".to_string(), profile_driver_main(src)));
    let src_tag = sha256_hex(src.as_bytes());
    let tag = format!("{}", &src_tag[..12]);
    let raw = run_on_big_stack(move || run_av_auto(&tag, &mods))?;
    normalize_auto_output(&raw)
}

fn loaded_record(
    sdk_root: &Path,
    tool_path: &Path,
    trusted_path: &Path,
    closure_dir: &Path,
    closure_files: &[(String, String)],
) -> Result<String, String> {
    let mut out = String::new();
    out.push_str(&format!(
        "M5SDK|loaded|tool={}|manifest={}|trusted={}|closure={}|files={}\n",
        tool_path.display(),
        sdk_root.join(MANIFEST_FILE).display(),
        trusted_path.display(),
        closure_dir.display(),
        closure_files.len()
    ));
    let tool_bytes = read_regular(tool_path, "loaded tool")?;
    out.push_str(&format!(
        "LOADED|tool={}|bytes={}|sha256={}\n",
        tool_path.display(),
        tool_bytes.len(),
        sha256_hex(&tool_bytes)
    ));
    let manifest_bytes = read_regular(&sdk_root.join(MANIFEST_FILE), "loaded manifest")?;
    out.push_str(&format!(
        "LOADED|manifest={}|bytes={}|sha256={}\n",
        sdk_root.join(MANIFEST_FILE).display(),
        manifest_bytes.len(),
        sha256_hex(&manifest_bytes)
    ));
    let mut sorted: Vec<&(String, String)> = closure_files.iter().collect();
    sorted.sort_by(|a, b| a.0.cmp(&b.0));
    for (name, src) in sorted {
        let path = closure_dir.join(name);
        out.push_str(&format!(
            "LOADED|closure-file={}|path={}|bytes={}|sha256={}\n",
            name,
            path.display(),
            src.len(),
            sha256_hex(src.as_bytes())
        ));
    }
    Ok(out)
}

fn verify_summary(v: &VerifiedSdk) -> String {
    format!(
        "M5SDK|verify|status=ok|sdk={}|tool={}|manifest={}|trusted={}|tool_version={}|config={}|profile={}|overlays={}|grammar_name={}|grammar_id={}|source_hash={}|domain_map_hash={}|modules={}|contract={}|codec={}|host={}|target={}|libs={}|closure_tree={}|template_tree={}",
        v.sdk_root.display(),
        v.tool_path.display(),
        v.sdk_root.join(MANIFEST_FILE).display(),
        v.trusted_path.display(),
        v.manifest.tool_version,
        v.manifest.config,
        v.manifest.profile,
        v.manifest.overlays,
        v.manifest.grammar_name,
        v.manifest.grammar_id,
        v.manifest.source_hash,
        v.manifest.domain_map_hash,
        v.manifest.modules_digest,
        v.manifest.contract_version,
        v.manifest.codec_version,
        v.manifest.runtime_host,
        v.manifest.target,
        v.manifest.runtime_libraries.join(","),
        v.manifest.closure_tree_sha256,
        v.manifest.template_tree_sha256
    )
}

fn verify_running_tool(v: &VerifiedSdk) -> Result<(), String> {
    let exe =
        std::env::current_exe().map_err(|e| format!("resolve running tool executable: {e}"))?;
    let bytes = read_regular(&exe, "running tool executable")?;
    let actual = sha256_hex(&bytes);
    if bytes.len() as u64 != v.manifest.tool_bytes || actual != v.manifest.tool_sha256 {
        return Err(format!(
            "running tool executable {} does not match trusted tool identity (expected {} bytes {}, got {} bytes {})",
            exe.display(),
            v.manifest.tool_bytes,
            v.manifest.tool_sha256,
            bytes.len(),
            actual
        ));
    }
    Ok(())
}

fn cmd_verify(sdk: &Path, trusted: &Path) -> Result<(), String> {
    let v = verify_sdk(sdk, trusted)?;
    verify_running_tool(&v)?;
    println!("{}", verify_summary(&v));
    Ok(())
}

fn cmd_parse(
    sdk: &Path,
    trusted: &Path,
    source: &Path,
    cache: Option<&Path>,
) -> Result<(), String> {
    let v = verify_sdk(sdk, trusted)?;
    verify_running_tool(&v)?;
    if !source.is_absolute() {
        return Err(format!(
            "source path must be absolute: {}",
            source.display()
        ));
    }
    let source_meta = std::fs::symlink_metadata(source)
        .map_err(|e| format!("source missing/unreadable {}: {e}", source.display()))?;
    if is_link(&source_meta) || !source_meta.file_type().is_file() {
        return Err(format!(
            "source must be a regular non-symlink file: {}",
            source.display()
        ));
    }
    let raw =
        std::fs::read(source).map_err(|e| format!("read source {}: {e}", source.display()))?;
    if raw.len() > ace_aac_syntax_conformance::m4_profiles::MAX_SOURCE_BYTES as usize {
        return Err(format!(
            "source exceeds max_source_bytes {}: {} bytes",
            ace_aac_syntax_conformance::m4_profiles::MAX_SOURCE_BYTES,
            raw.len()
        ));
    }
    let src = String::from_utf8(raw).map_err(|e| format!("source is not UTF-8: {e}"))?;
    println!("{}", verify_summary(&v));
    println!(
        "M5SDK|source|path={}|bytes={}|sha256={}",
        source.display(),
        src.len(),
        sha256_hex(src.as_bytes())
    );
    print!(
        "{}",
        loaded_record(
            &v.sdk_root,
            &v.tool_path,
            &v.trusted_path,
            &v.closure_dir,
            &v.closure_files
        )?
    );
    // PLAN-1459: with a cache directory the real PLAN-1444 entry is consulted
    // first; only a diagnostic input falls through to the direct parse.
    let mut cache_tag = String::new();
    if let Some(cache_dir) = cache {
        let outcome = cache_aware_parse(&v, &src, cache_dir)?;
        println!("{}", outcome.line);
        let label = match outcome.use_kind {
            CacheUse::Hit => "hit",
            CacheUse::Cold => "cold",
            CacheUse::Direct => "direct",
        };
        if outcome.use_kind != CacheUse::Direct {
            println!("NODES");
            for row in &outcome.nodes {
                println!("{row}");
            }
            println!("ENDNODES");
        }
        cache_tag = format!("|cache={label}|cache_dir={}", cache_dir.display());
    }
    if cache.is_none() || cache_tag.contains("|cache=direct|") {
        let normalized = parse_with_closure(&v.closure_files, &src)?;
        print!("{normalized}");
    }
    println!(
        "M5SDK|parse|status=ok|config={}|profile={}|overlays={}|tool={}|source={}{cache_tag}",
        v.manifest.config,
        v.manifest.profile,
        v.manifest.overlays,
        v.tool_path.display(),
        source.display()
    );
    Ok(())
}

/// Independent Rust syntax-runtime node rows in the cached record layout.
fn cmd_reference_nodes(config: &str, source: &Path) -> Result<(), String> {
    if locked_profile(config).is_none() {
        return Err(format!("unknown config `{config}`"));
    }
    if !source.is_absolute() {
        return Err(format!(
            "source path must be absolute: {}",
            source.display()
        ));
    }
    let raw = read_regular(source, "source file")?;
    let src = String::from_utf8(raw).map_err(|e| format!("source is not UTF-8: {e}"))?;
    let cfg = config.to_string();
    let rows =
        run_on_big_stack(move || reference_node_rows(&cfg, &src).map(|rows| rows.join("\n")))?;
    println!("NODES");
    println!("{rows}");
    println!("ENDNODES");
    println!(
        "M5SDK|reference-nodes|n={}|config={}",
        rows.lines().count(),
        config
    );
    Ok(())
}

fn cmd_reference(config: &str, source: &Path) -> Result<(), String> {
    if locked_profile(config).is_none() {
        return Err(format!("unknown config `{config}`"));
    }
    if !source.is_absolute() {
        return Err(format!(
            "source path must be absolute: {}",
            source.display()
        ));
    }
    let raw = read_regular(source, "source file")?;
    let src = String::from_utf8(raw).map_err(|e| format!("source is not UTF-8: {e}"))?;
    let cfg = config.to_string();
    let sections = run_on_big_stack(move || reference_sections(&cfg, &src))?;
    print!("{sections}");
    Ok(())
}

// ---------------------------------------------------------------------------
// PLAN-1459: offline parse cache through the real PLAN-1444 entry
// ---------------------------------------------------------------------------

fn blake3_hex(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

fn app_refs(src: &str, out: &mut Vec<String>) {
    for line in src.lines() {
        if let Some(rest) = line.trim().strip_prefix("use app.") {
            if let Some(id) = rest.split('.').next() {
                let id = id.trim();
                if !id.is_empty() {
                    out.push(id.to_string());
                }
            }
        }
    }
}

fn retain_reachable_app_files(files: Vec<(String, String)>) -> Vec<(String, String)> {
    let by_id: BTreeMap<String, (String, String)> = files
        .into_iter()
        .map(|(name, src)| {
            let id = name.strip_suffix(".at").unwrap_or(&name).to_string();
            (id, (name, src))
        })
        .collect();
    let mut queue = vec!["main".to_string()];
    let mut keep = BTreeSet::new();
    while let Some(id) = queue.pop() {
        if !keep.insert(id.clone()) {
            continue;
        }
        if let Some((_, src)) = by_id.get(&id) {
            let mut refs = Vec::new();
            app_refs(src, &mut refs);
            queue.extend(refs);
        }
    }
    by_id
        .into_values()
        .filter(|(name, _)| keep.contains(name.strip_suffix(".at").unwrap_or(name)))
        .collect()
}

/// Same frame as the PLAN-1444 host so the `build_stdlib` axis is comparable.
fn sources_identity(mods: &[(String, String)]) -> String {
    let mut sorted = mods.to_vec();
    sorted.sort_by(|a, b| a.0.cmp(&b.0));
    let mut frame = String::from("m5fc/sources/1|");
    for (name, src) in &sorted {
        frame.push_str(&format!(
            "{name}:{}:{}|",
            src.len(),
            blake3_hex(src.as_bytes())
        ));
    }
    blake3_hex(frame.as_bytes())
}

/// One cache slot per runtime source input. The record key inside the slot is
/// bound to the full frontend identity, so a record published by another
/// generation is refused by the real admission instead of being used.
fn cache_project(input_digest: &str) -> String {
    format!("m5sdk/1459/{input_digest}")
}

fn cache_query_key(record_key: &str) -> QueryKey {
    QueryKey {
        layer: CACHE_LAYER,
        components: vec![("record_key".to_string(), record_key.to_string())],
    }
}

fn cache_roots(store: &ManagedStore, project: &str) -> Result<Vec<String>, String> {
    let mut roots = store
        .root_artifacts(project, CACHE_ROOT_KIND)
        .map_err(|e| e.to_string())?;
    roots.sort();
    Ok(roots)
}

/// Identity values derived from the verified reopened bundle (never from a
/// label or a package self-declaration alone), mirroring the PLAN-1444 host.
/// The tool axis additionally binds the delivered SDK tool digest.
fn cache_identity_env(v: &VerifiedSdk) -> Result<BTreeMap<String, String>, String> {
    let (bundle, closure) = reopen_assembled_profile(&v.manifest.config, &v.closure_dir)
        .map_err(|e| format!("closure validation failed: {e}"))?;
    let mut stdlib_names = Vec::new();
    for (name, src) in &closure {
        if name == "paged.at" || name == "semantic_frontend.at" || name == "semantic_tree.at" {
            stdlib_names.push((name.clone(), src.clone()));
        }
    }
    let stdlib_digest = sources_identity(&stdlib_names);
    let target = format!("{}-{}/av", std::env::consts::ARCH, std::env::consts::OS);
    let mut map = BTreeMap::new();
    map.insert(
        "M5FC_SCHEMA".into(),
        format!("aace-frontend/v{}", bundle.contract_version),
    );
    map.insert("M5FC_PROFILE".into(), bundle.profile.clone());
    map.insert("M5FC_OVERLAYS".into(), bundle.overlays.join("\n"));
    map.insert("M5FC_DIALECT_MAP".into(), bundle.domain_map_hash.clone());
    map.insert("M5FC_GENERATOR".into(), bundle.generator.clone());
    map.insert("M5FC_ARTIFACT_DIGEST".into(), bundle.modules_digest.clone());
    map.insert("M5FC_BUILD_SCHEMA".into(), CACHE_BUILD_SCHEMA.to_string());
    map.insert("M5FC_TARGET".into(), target);
    map.insert("M5FC_BUILD_STDLIB".into(), stdlib_digest);
    map.insert("M5FC_BUILD_GRAMMAR".into(), bundle.grammar_id.clone());
    map.insert("M5FC_IMPL".into(), CACHE_PROFILE_ID.to_string());
    map.insert("M5FC_BUILD_BRIDGE".into(), CACHE_BRIDGE.to_string());
    map.insert(
        "M5FC_TOOL".into(),
        format!(
            "{}@{}#sdk-tool-sha256={}",
            bundle.generator, AUTO_PARSER_COMMIT, v.manifest.tool_sha256
        ),
    );
    map.insert("M5FC_QUERY_KIND".into(), CACHE_QUERY_KIND.to_string());
    Ok(map)
}

/// Compile the verified closure plus the embedded cache modules and driver
/// into an in-memory AV snapshot (same pipeline as the PLAN-1444 prepared
/// frontend; nothing is read from or written to a development cache).
/// Encoded, verified AV units of the compiled cache frontend (plain data, so
/// the compile can run on the 32 MiB stack thread and hand the result back).
#[derive(Clone, Debug, PartialEq, Eq)]
struct CacheUnits {
    sources: String,
    bin: Vec<u8>,
    units: Vec<(usize, usize, String, String)>,
}

/// Encoded units compiled in this process, keyed by the exact closure
/// content. One compile per verified closure and process; the units are
/// re-verified and linked on every use.
fn cache_units_for(closure: &[(String, String)]) -> Result<Arc<CacheUnits>, String> {
    static UNITS: std::sync::OnceLock<std::sync::Mutex<BTreeMap<String, Arc<CacheUnits>>>> =
        std::sync::OnceLock::new();
    let key = {
        let mut sorted = closure.to_vec();
        sorted.sort_by(|a, b| a.0.cmp(&b.0));
        let mut frame = String::from("m5sdk/cache-closure/1|");
        for (name, src) in &sorted {
            frame.push_str(&format!(
                "{name}:{}:{}|",
                src.len(),
                sha256_hex(src.as_bytes())
            ));
        }
        sha256_hex(frame.as_bytes())
    };
    let cells = UNITS.get_or_init(|| std::sync::Mutex::new(BTreeMap::new()));
    let mut guard = cells.lock().map_err(|_| "cache units lock")?;
    if let Some(units) = guard.get(&key) {
        return Ok(units.clone());
    }
    let units = run_on_big_stack({
        let closure = closure.to_vec();
        move || compile_cache_units(&closure).map(Arc::new)
    })?;
    guard.insert(key, units.clone());
    Ok(units)
}

fn compile_cache_frontend(
    closure: &[(String, String)],
) -> Result<(Arc<ProgramSnapshot>, String), String> {
    let units = cache_units_for(closure)?;
    let snapshot = link_cache_frontend(&units)?;
    Ok((Arc::new(snapshot), units.sources.clone()))
}

fn compile_cache_units(closure: &[(String, String)]) -> Result<CacheUnits, String> {
    let mut mods = closure.to_vec();
    mods.push(("store.at".to_string(), STORE_SOURCE.to_string()));
    mods.push(("query.at".to_string(), QUERY_SOURCE.to_string()));
    mods.push(("digest.at".to_string(), DIGEST_SOURCE.to_string()));
    mods.push((
        "frontend_cache.at".to_string(),
        FRONTEND_CACHE_SOURCE.to_string(),
    ));
    mods.push(("main.at".to_string(), CACHE_DRIVER_SOURCE.to_string()));
    let kept = retain_reachable_app_files(mods);
    let cache_sources = sources_identity(&kept);
    let (raw_std, needs_in) =
        ace_source_query::modules::packages::assemble_auto_package_stdlib_inputs(&kept);
    let mut inputs = retain_reachable_std_inputs(raw_std, &kept);
    for (name, source) in &kept {
        inputs.push(PackageModuleInput {
            package: "app".to_string(),
            version: "0.1.0".to_string(),
            id: name.strip_suffix(".at").unwrap_or(name).to_string(),
            source: source.clone(),
            provider: None,
        });
    }
    let mut caps = vec![
        PACKAGES_CAPABILITY.to_string(),
        RUNTIME_TEXT_CAPABILITY.to_string(),
    ];
    if needs_in {
        caps.push(ace_core::source::packages::IN_CAPABILITY.to_string());
    }
    let ctx = PackageAssemblyContext::new(
        AssemblyBackend::Av,
        ProviderChoice::Auto,
        if cfg!(windows) {
            TargetOs::Windows
        } else {
            TargetOs::Linux
        },
    );
    let product =
        ace_source_query::modules::packages::compile_package_product_auto_prepared_with_context(
            &inputs,
            "app::main",
            &caps,
            BUDGET,
            Some(&ctx),
            |_| Ok(()),
        )
        .map_err(|ds| {
            format!(
                "cache frontend compile: {} {} {} @{}..{}",
                ds[0].module,
                ds[0].diagnostic.code,
                ds[0].diagnostic.message,
                ds[0].diagnostic.span.start,
                ds[0].diagnostic.span.end
            )
        })?;
    let init_names: Vec<String> = product
        .bound
        .module_init_order
        .iter()
        .filter_map(|k| product.bound.module_init_fns.get(k).cloned())
        .collect();
    let mut mir = lower_checked_ac_auto_package_with_init(
        &product.compiled.checked,
        "d_main",
        1,
        &init_names,
    )
    .map_err(|e| format!("cache frontend lower: {e:?}"))?;
    if !mir
        .capabilities
        .iter()
        .any(|c| c == RUNTIME_TEXT_CAPABILITY)
    {
        mir.capabilities.push(RUNTIME_TEXT_CAPABILITY.to_string());
    }
    let units = split_units(&mir).map_err(|e| format!("cache frontend split: {e}"))?;
    let mut bin = Vec::new();
    let mut table = Vec::with_capacity(units.len());
    for unit in units.iter() {
        let verified = verify_mir(unit).map_err(|e| format!("verify_mir: {e:?}"))?;
        let abc = encode_abc(verified.module()).map_err(|e| format!("encode_abc: {e:?}"))?;
        let bytes = abc.to_flat();
        let owner = &verified.module().owner;
        table.push((
            bin.len(),
            bytes.len(),
            owner.schema.clone(),
            owner.module.clone(),
        ));
        bin.extend_from_slice(&bytes);
    }
    Ok(CacheUnits {
        sources: cache_sources,
        bin,
        units: table,
    })
}

/// Re-verify every encoded unit and link the in-memory AV snapshot.
fn link_cache_frontend(units: &CacheUnits) -> Result<ProgramSnapshot, String> {
    if units.units.is_empty() {
        return Err("cache frontend has no units".into());
    }
    let mut codes = Vec::with_capacity(units.units.len());
    for (offset, len, schema, module) in &units.units {
        let bytes = units
            .bin
            .get(*offset..*offset + *len)
            .ok_or("cache frontend unit range")?;
        let loaded = decode_abc(bytes).map_err(|_| "decode_abc".to_string())?;
        let owner = OwnerScope {
            schema: schema.clone(),
            module: module.clone(),
        };
        let loaded = verify_abc(loaded, &owner).map_err(|_| "verify_abc".to_string())?;
        let code = FunctionCode::admit_unit(loaded, 1).map_err(|_| "admit_unit".to_string())?;
        codes.push(Arc::new(code));
    }
    ProgramSnapshot::link(codes, "d_main", 1).map_err(|_| "cache frontend link".to_string())
}

fn run_cache_driver(
    snapshot: &ProgramSnapshot,
    env: &BTreeMap<String, String>,
) -> Result<String, String> {
    let grants: Vec<String> = CACHE_PLATFORM_CAPS
        .iter()
        .map(|s| (*s).to_string())
        .collect();
    let limits = ace_av_core::ExecLimits {
        max_steps: 2_000_000_000,
        wall: std::time::Duration::from_secs(30),
        max_slot_bytes: 512 * 1024 * 1024,
        ..ace_av_core::ExecLimits::default()
    };
    #[cfg(windows)]
    let _env = ace_aac_syntax_conformance::windows_driver_env::scoped_environment(env)?;
    #[cfg(windows)]
    let mut backend = Win32PlatformIo::default();
    #[cfg(not(windows))]
    let mut backend = LinuxPlatformIo::default();
    #[cfg(not(windows))]
    for (key, value) in env {
        backend
            .env_overrides
            .insert(key.as_bytes().to_vec(), Some(value.as_bytes().to_vec()));
    }
    let (outcome, _trace, _summary) = ace_av_core::av::execute_program_platform(
        snapshot,
        &limits,
        &ace_av_core::CancelFlag::default(),
        &grants,
        None,
        &mut backend,
    )
    .map_err(|e| format!("av-admission {}", e.code))?;
    let code = match outcome {
        ExecOutcome::Success {
            value: Value::I32(v),
            ..
        } => v,
        ExecOutcome::Exit { code } => code,
        ExecOutcome::Trap { kind, .. } => return Err(format!("av-trap {kind:?}")),
        ExecOutcome::Resource { kind, .. } => return Err(format!("av-resource {kind:?}")),
        ExecOutcome::Cancelled => return Err("av-cancelled".into()),
        ExecOutcome::Error { .. } => return Err("av-error".into()),
        ExecOutcome::Infra(m) => return Err(format!("av-infra {m}")),
        other => return Err(format!("av-outcome {other:?}")),
    };
    if code != 0 {
        return Err(format!("driver-exit {code}"));
    }
    let out_path = env
        .get("M5FC_OUT")
        .ok_or_else(|| "driver missing M5FC_OUT".to_string())?;
    std::fs::read_to_string(out_path).map_err(|_| "driver-output-missing".into())
}

#[derive(Default, Clone)]
struct CacheReport {
    fields: BTreeMap<String, String>,
    nodes: Vec<String>,
}

impl CacheReport {
    fn parse(text: &str) -> CacheReport {
        let mut rep = CacheReport::default();
        let mut in_nodes = false;
        for line in text.lines() {
            if line == "nodes_begin" {
                in_nodes = true;
                continue;
            }
            if line == "nodes_end" {
                in_nodes = false;
                continue;
            }
            if in_nodes {
                if !line.is_empty() {
                    rep.nodes.push(line.to_string());
                }
                continue;
            }
            if line == CACHE_PROTOCOL || line.trim().is_empty() {
                continue;
            }
            if let Some((k, v)) = line.split_once('\t') {
                rep.fields.insert(k.to_string(), v.to_string());
            }
        }
        rep
    }

    fn get(&self, key: &str) -> &str {
        self.fields.get(key).map(String::as_str).unwrap_or("")
    }
}

/// The visible cache generation as the tool compares it: trimmed pointer
/// target, or `<absent>` when there is no readable pointer.
fn cache_pointer_target(cache_dir: &Path) -> String {
    std::fs::read_to_string(cache_dir.join("visible"))
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| "<absent>".into())
}

fn cache_write_pointer(cache_dir: &Path, store_dir: &Path) -> Result<(), String> {
    let tmp = cache_dir.join(format!(
        ".visible-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::write(&tmp, format!("{}\n", store_dir.display()))
        .map_err(|e| format!("write cache pointer {}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, cache_dir.join("visible"))
        .map_err(|e| format!("switch cache pointer: {e}"))
}

/// First free generation directory name (`gen0`, `gen1`, ...). An interrupted
/// directory is never reused, so a torn generation stays isolated.
fn cache_next_generation(cache_dir: &Path) -> Result<String, String> {
    let mut next = 0u64;
    for entry in std::fs::read_dir(cache_dir).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name().to_string_lossy().to_string();
        if let Some(n) = name.strip_prefix("gen").and_then(|t| t.parse::<u64>().ok()) {
            next = next.max(n + 1);
        }
    }
    Ok(format!("gen{next}"))
}

/// Verification hook (same style as the PLAN-1444/1453 worker): stop this
/// process at a named point of the publish sequence as a power loss would.
fn cache_interrupt(stage: &str) {
    if std::env::var("M5SDK_INTERRUPT").unwrap_or_default() == stage {
        eprintln!("M5SDK|interrupt|stage={stage}");
        std::process::exit(70);
    }
}

struct CacheScratch {
    dir: PathBuf,
}

impl Drop for CacheScratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl CacheScratch {
    fn new() -> Result<CacheScratch, String> {
        let dir = std::env::temp_dir().join(format!(
            "m5-sdk-cache-{}-{}",
            std::process::id(),
            SCRATCH_SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir)
            .map_err(|e| format!("create cache scratch {}: {e}", dir.display()))?;
        Ok(CacheScratch { dir })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CacheUse {
    /// An admitted record of the visible generation; the producer was not called.
    Hit,
    /// The real producer built a record that was published.
    Cold,
    /// The input has diagnostics: nothing is cached and the direct parse runs.
    Direct,
}

struct CacheOutcome {
    use_kind: CacheUse,
    line: String,
    nodes: Vec<String>,
}

fn cache_driver_env(
    identity: &BTreeMap<String, String>,
    mode: &str,
    source: &Path,
    out: &Path,
    record_in: &str,
    record_out: &str,
    input_digest: &str,
    now: u64,
) -> BTreeMap<String, String> {
    let mut env = identity.clone();
    env.insert("M5FC_MODE".into(), mode.to_string());
    env.insert("M5FC_SOURCE".into(), source.display().to_string());
    env.insert("M5FC_OUT".into(), out.display().to_string());
    env.insert("M5FC_RECORD_IN".into(), record_in.to_string());
    env.insert("M5FC_RECORD_OUT".into(), record_out.to_string());
    env.insert("M5FC_INPUT_DIGEST".into(), input_digest.to_string());
    env.insert(
        "M5FC_VALID_UNTIL".into(),
        (now + CACHE_VALID_SECONDS).to_string(),
    );
    env.insert("M5FC_NOW".into(), now.to_string());
    env.insert("M5FC_CANCEL".into(), "0".into());
    env.insert("M5FC_STALE_VERSION".into(), "0".into());
    env.insert("M5FC_RESTORE_OK".into(), "1".into());
    env.insert("M5FC_COMMIT_OK".into(), "1".into());
    env.insert("M5FC_NATIVE_OK".into(), "1".into());
    env.insert("M5FC_NODES".into(), "1".into());
    env
}

/// One cache-aware parse in one process.
///
/// 1. Restore from the visible generation. A found record is handed to the
///    real admission; only `admit_code=0` is a hit (the producer stays at 0).
/// 2. Otherwise the real producer builds a record. It is published into the
///    same store only when that store opened and simply had no record; after
///    a corrupt store or a refused record it goes to a NEW isolated
///    generation, and the visibility pointer is switched atomically only
///    after the publish and only if it still names the generation this
///    process read at start.
/// 3. An input with diagnostics is never cached; the caller runs the direct
///    parse.
fn cache_aware_parse(v: &VerifiedSdk, src: &str, cache_dir: &Path) -> Result<CacheOutcome, String> {
    let (frontend, cache_sources) = compile_cache_frontend(&v.closure_files)?;
    cache_aware_parse_with(v, &frontend, &cache_sources, src, cache_dir)
}

/// `cache_aware_parse` with an already compiled cache frontend (one compile
/// per verified closure and process).
fn cache_aware_parse_with(
    v: &VerifiedSdk,
    frontend: &ProgramSnapshot,
    cache_sources: &str,
    src: &str,
    cache_dir: &Path,
) -> Result<CacheOutcome, String> {
    if !cache_dir.is_absolute() {
        return Err(format!(
            "cache dir must be absolute: {}",
            cache_dir.display()
        ));
    }
    if let Ok(m) = std::fs::symlink_metadata(cache_dir) {
        if is_link(&m) || !m.file_type().is_dir() {
            return Err(format!(
                "cache dir must be a real directory: {}",
                cache_dir.display()
            ));
        }
    }
    std::fs::create_dir_all(cache_dir).map_err(|e| format!("create cache dir: {e}"))?;
    let pointer_before = cache_pointer_target(cache_dir);
    let input_digest = blake3_hex(src.as_bytes());
    let project = cache_project(&input_digest);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let scratch = CacheScratch::new()?;
    let source_path = scratch.dir.join("source.at");
    std::fs::write(&source_path, src).map_err(|e| format!("write source copy: {e}"))?;
    let identity = cache_identity_env(v)?;

    // 1. Restore attempt against the visible generation.
    let mut restore_state = "no-store".to_string();
    let mut healthy_store: Option<PathBuf> = None;
    let mut roots_before: Vec<String> = Vec::new();
    let mut record_bytes: Option<Vec<u8>> = None;
    if pointer_before != "<absent>" {
        let store_dir = PathBuf::from(&pointer_before);
        match ManagedStore::open_existing(&store_dir) {
            Ok(store) => match cache_roots(&store, &project) {
                Ok(roots) if roots.is_empty() => {
                    healthy_store = Some(store_dir);
                    restore_state = "miss".into();
                }
                Ok(roots) if roots.len() > 1 => restore_state = "store-error".into(),
                Ok(roots) => {
                    roots_before = roots;
                    match store.get_artifact_by_id(&roots_before[0]) {
                        Ok(Some(a)) => {
                            record_bytes = Some(a.payload);
                            restore_state = "found".into();
                        }
                        Ok(None) => restore_state = "store-corrupt".into(),
                        Err(e) => {
                            restore_state = if matches!(e, StoreError::ChunkAddressMismatch { .. })
                            {
                                "store-corrupt".into()
                            } else {
                                "store-error".into()
                            };
                        }
                    }
                }
                Err(_) => restore_state = "store-error".into(),
            },
            Err(_) => restore_state = "store-corrupt-open".into(),
        }
    }

    // 2. Real admission of the found record (producer stays at zero).
    let mut admit_code = String::new();
    let mut mismatch_axis = String::new();
    let mut restore_report: Option<CacheReport> = None;
    if let Some(record) = &record_bytes {
        let record_in = scratch.dir.join("record-in.txt");
        std::fs::write(&record_in, record).map_err(|e| format!("write record copy: {e}"))?;
        let out = scratch.dir.join("auto-restore.txt");
        let env = cache_driver_env(
            &identity,
            "restore",
            &source_path,
            &out,
            &record_in.display().to_string(),
            "",
            &input_digest,
            now,
        );
        let text = run_cache_driver(frontend, &env)?;
        let rep = CacheReport::parse(&text);
        admit_code = rep.get("admit_code").to_string();
        mismatch_axis = rep.get("mismatch_axis").to_string();
        restore_report = Some(rep);
    }

    let hit = restore_report
        .as_ref()
        .is_some_and(|r| r.get("status") == "ok" && r.get("admit_code") == "0");
    if hit {
        let rep = restore_report.unwrap();
        let record = record_bytes.unwrap();
        let (record_sha, payload_sha, payload_len) = cache_record_metrics(&record);
        let node_count = rep.nodes.len();
        let line = format!(
            "CACHE|status=ok|hit=1|admit_code={admit_code}|axis={mismatch_axis}|producer_calls=0|action=hit|node_count={}|restore={}|gen={}|visible={}|project={}|cache_sources={cache_sources}|input_digest={input_digest}|{}record_sha={record_sha}|payload_sha={payload_sha}|payload_len={payload_len}",
            node_count,
            restore_state,
            cache_generation_name(&pointer_before),
            pointer_before,
            project,
            cache_key_fields(&rep),
        );
        return Ok(CacheOutcome {
            use_kind: CacheUse::Hit,
            line,
            nodes: rep.nodes.clone(),
        });
    }

    // 3. Real producer build.
    let record_out = scratch.dir.join("record-out.txt");
    let cold_out = scratch.dir.join("auto-cold.txt");
    let env = cache_driver_env(
        &identity,
        "cold",
        &source_path,
        &cold_out,
        "",
        &record_out.display().to_string(),
        &input_digest,
        now,
    );
    let text = run_cache_driver(frontend, &env)?;
    let cold = CacheReport::parse(&text);
    if cold.get("status") != "ok" {
        return Ok(CacheOutcome {
            use_kind: CacheUse::Direct,
            line: format!(
                "CACHE|status=ok|hit=0|admit_code={admit_code}|axis={mismatch_axis}|producer_calls=1|action=direct|outcome={}|restore={}|visible={pointer_before}|project={project}|cache_sources={cache_sources}|input_digest={input_digest}",
                cold.get("outcome"),
                restore_state
            ),
            nodes: Vec::new(),
        });
    }
    if cold.get("publish_code") != "0" {
        return Err(format!(
            "cache publish refused by guarded publish: code {}",
            cold.get("publish_code")
        ));
    }
    let record = std::fs::read(&record_out).map_err(|e| format!("read built record: {e}"))?;
    let (record_sha, payload_sha, payload_len) = cache_record_metrics(&record);
    let record_key = cold.get("record_key").to_string();

    let mut pointer_status = "unchanged".to_string();
    let (store_dir, action) = if let Some(dir) = healthy_store {
        (dir, "cold-publish")
    } else {
        let gen = cache_next_generation(cache_dir)?;
        let dir = cache_dir.join(&gen).join("store");
        if dir.exists() {
            return Err(format!(
                "isolated generation already exists: {}",
                dir.display()
            ));
        }
        std::fs::create_dir_all(&dir).map_err(|e| format!("create isolated generation: {e}"))?;
        pointer_status = format!("pending({gen})");
        (dir, "cold-isolated")
    };
    let store = ManagedStore::open(&store_dir).map_err(|e| format!("open cache store: {e}"))?;
    // A compare-and-swap root only inside the healthy store this process read;
    // an isolated generation starts from an empty root set.
    let expected: Option<&str> = match (action, roots_before.as_slice()) {
        ("cold-publish", [only]) => Some(only.as_str()),
        ("cold-publish", []) => None,
        ("cold-publish", _) => return Err("multiple current roots in cache store".into()),
        _ => None,
    };
    let id = store
        .put_artifact(PutRequest {
            layer: CACHE_LAYER,
            key: cache_query_key(&record_key),
            kind: ChunkKind::CstPage,
            payload: record,
            edges: Vec::new(),
            project: None,
        })
        .map_err(|e| format!("cache put-artifact: {e}"))?;
    // Deterministic interruption points of the publish sequence.
    cache_interrupt("after-record");
    store
        .replace_current_root(&project, CACHE_ROOT_KIND, expected, &id)
        .map_err(|e| format!("cache root-replace: {e}"))?;
    cache_interrupt("after-root");
    if pointer_status.starts_with("pending(") || pointer_before == "<absent>" {
        if cache_pointer_target(cache_dir) != pointer_before {
            pointer_status = "stale-kept".into();
        } else {
            cache_write_pointer(cache_dir, &store_dir)?;
            pointer_status = format!(
                "switched:{}",
                cache_generation_name(&store_dir.display().to_string())
            );
        }
    }
    let line = format!(
        "CACHE|status=ok|hit=0|admit_code={admit_code}|axis={mismatch_axis}|producer_calls=1|action={action}|node_count={}|restore={}|root_before={}|root_after={id}|pointer={pointer_status}|gen={}|visible={}|project={}|cache_sources={cache_sources}|input_digest={input_digest}|{}record_sha={record_sha}|payload_sha={payload_sha}|payload_len={payload_len}",
        cold.nodes.len(),
        restore_state,
        roots_before.join(","),
        cache_generation_name(&store_dir.display().to_string()),
        cache_pointer_target(cache_dir),
        project,
        cache_key_fields(&cold),
    );
    Ok(CacheOutcome {
        use_kind: CacheUse::Cold,
        line,
        nodes: cold.nodes.clone(),
    })
}

fn cache_generation_name(path: &str) -> String {
    let p = Path::new(path);
    if p.file_name().is_some_and(|s| s == "store") {
        if let Some(name) = p.parent().and_then(Path::file_name) {
            return name.to_string_lossy().into_owned();
        }
    }
    path.to_string()
}

fn cache_record_metrics(record: &[u8]) -> (String, String, usize) {
    let text = std::str::from_utf8(record).unwrap_or("");
    let payload = text
        .split_once("\n--payload--\n")
        .and_then(|(_, tail)| tail.split_once("\n--end--"))
        .map(|(p, _)| p)
        .unwrap_or("");
    (
        blake3_hex(record),
        blake3_hex(payload.as_bytes()),
        payload.len(),
    )
}

fn cache_key_fields(rep: &CacheReport) -> String {
    format!(
        "record_key={}|frontend_key={}|build_key={}|bound_key={}|fact_key={}|",
        rep.get("record_key"),
        rep.get("frontend_key"),
        rep.get("build_key"),
        rep.get("bound_key"),
        rep.get("fact_key")
    )
}

/// Independent Rust syntax-runtime view of the cached node rows
/// (`parent|kind|start|end|flags|field`), for fixed expected files.
fn reference_node_rows(config: &str, src: &str) -> Result<Vec<String>, String> {
    let (_grammar, parsed) = reference_parse(config, src)?;
    let tree = &parsed.tree;
    let mut rows = Vec::new();
    let mut stack: Vec<(u32, i64, i64)> = vec![(tree.root, -1, -1)];
    let mut next = 0i64;
    while let Some((node_id, parent, field)) = stack.pop() {
        let node = tree.node(node_id);
        let kind = node.kind as i32 as i64;
        let (start, end) = tree.abs_range(node_id);
        rows.push(format!(
            "{parent}|{kind}|{}|{}|{}|{field}",
            start, end, node.flags as i64
        ));
        let idx = next;
        next += 1;
        let mut children: Vec<(u32, i64)> = Vec::new();
        tree.for_each_child(node_id, |child, f| {
            let field = if f == u32::MAX { -1 } else { f as i32 as i64 };
            children.push((child, field));
        });
        for (child, f) in children.into_iter().rev() {
            stack.push((child, idx, f));
        }
    }
    Ok(rows)
}

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

const USAGE: &str = "\
usage:
  m5-frontend-sdk package --config <config> --out <new-absolute-dir> --trusted-out <new-absolute-file> [--bundle <absolute-bundle-dir>]
  m5-frontend-sdk verify --sdk <absolute-dir> --trusted <absolute-file>
  m5-frontend-sdk parse --sdk <absolute-dir> --trusted <absolute-file> --source <absolute-file> [--cache <absolute-dir>]
  m5-frontend-sdk reference --config <config> --source <absolute-file>
  m5-frontend-sdk reference-nodes --config <config> --source <absolute-file>
  m5-frontend-sdk deps
  m5-frontend-sdk version";

fn take_value(
    args: &mut impl Iterator<Item = std::ffi::OsString>,
    flag: &str,
) -> Result<String, String> {
    let raw = args
        .next()
        .ok_or_else(|| format!("missing value after `{flag}`; {USAGE}"))?;
    let s = raw
        .into_string()
        .map_err(|_| format!("non-UTF-8 value after `{flag}`; {USAGE}"))?;
    if s.starts_with('-') {
        return Err(format!(
            "expected value after `{flag}`, got flag `{s}`; {USAGE}"
        ));
    }
    Ok(s)
}

fn parse_named_args(
    raw: Vec<std::ffi::OsString>,
    allowed: &[&str],
) -> Result<BTreeMap<String, String>, String> {
    let mut args = raw.into_iter();
    let mut map = BTreeMap::new();
    while let Some(raw) = args.next() {
        let s = raw
            .into_string()
            .map_err(|_| format!("non-UTF-8 argument; {USAGE}"))?;
        if !allowed.contains(&s.as_str()) {
            return Err(format!("unknown or misplaced argument `{s}`; {USAGE}"));
        }
        if map.contains_key(&s) {
            return Err(format!("duplicate `{s}`; {USAGE}"));
        }
        let val = take_value(&mut args, &s)?;
        map.insert(s, val);
    }
    Ok(map)
}

fn require_arg(map: &mut BTreeMap<String, String>, key: &str) -> Result<String, String> {
    map.remove(key)
        .ok_or_else(|| format!("missing required `{key}`; {USAGE}"))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let cmd = args
        .next()
        .ok_or_else(|| format!("missing command; {USAGE}"))?
        .into_string()
        .map_err(|_| format!("non-UTF-8 command; {USAGE}"))?;
    let rest: Vec<std::ffi::OsString> = args.collect();
    match cmd.as_str() {
        "package" => {
            let mut map =
                parse_named_args(rest, &["--config", "--out", "--trusted-out", "--bundle"])?;
            let config = require_arg(&mut map, "--config")?;
            let out = PathBuf::from(require_arg(&mut map, "--out")?);
            let trusted_out = PathBuf::from(require_arg(&mut map, "--trusted-out")?);
            let bundle = map.remove("--bundle").map(PathBuf::from);
            if !map.is_empty() {
                return Err(format!("unexpected arguments: {map:?}; {USAGE}").into());
            }
            let tool_bin = std::env::current_exe().map_err(|e| format!("current exe: {e}"))?;
            let manifest = package_sdk(&config, bundle.as_deref(), &out, &trusted_out, &tool_bin)?;
            println!(
                "PACKAGED|config={}|profile={}|out={}|trusted_out={}|tool_bytes={}|tool_sha256={}|closure_tree={}|template_tree={}",
                manifest.config,
                manifest.profile,
                out.display(),
                trusted_out.display(),
                manifest.tool_bytes,
                manifest.tool_sha256,
                manifest.closure_tree_sha256,
                manifest.template_tree_sha256
            );
        }
        "verify" => {
            let mut map = parse_named_args(rest, &["--sdk", "--trusted"])?;
            let sdk = PathBuf::from(require_arg(&mut map, "--sdk")?);
            let trusted = PathBuf::from(require_arg(&mut map, "--trusted")?);
            if !map.is_empty() {
                return Err(format!("unexpected arguments: {map:?}; {USAGE}").into());
            }
            cmd_verify(&sdk, &trusted)?;
        }
        "parse" => {
            let mut map = parse_named_args(rest, &["--sdk", "--trusted", "--source", "--cache"])?;
            let sdk = PathBuf::from(require_arg(&mut map, "--sdk")?);
            let trusted = PathBuf::from(require_arg(&mut map, "--trusted")?);
            let source = PathBuf::from(require_arg(&mut map, "--source")?);
            let cache = map.remove("--cache").map(PathBuf::from);
            if !map.is_empty() {
                return Err(format!("unexpected arguments: {map:?}; {USAGE}").into());
            }
            cmd_parse(&sdk, &trusted, &source, cache.as_deref())?;
        }
        "reference" => {
            let mut map = parse_named_args(rest, &["--config", "--source"])?;
            let config = require_arg(&mut map, "--config")?;
            let source = PathBuf::from(require_arg(&mut map, "--source")?);
            if !map.is_empty() {
                return Err(format!("unexpected arguments: {map:?}; {USAGE}").into());
            }
            cmd_reference(&config, &source)?;
        }
        "reference-nodes" => {
            let mut map = parse_named_args(rest, &["--config", "--source"])?;
            let config = require_arg(&mut map, "--config")?;
            let source = PathBuf::from(require_arg(&mut map, "--source")?);
            if !map.is_empty() {
                return Err(format!("unexpected arguments: {map:?}; {USAGE}").into());
            }
            cmd_reference_nodes(&config, &source)?;
        }
        "deps" => {
            if !rest.is_empty() {
                return Err(format!("`deps` takes no arguments; {USAGE}").into());
            }
            for lib in runtime_libraries_self()? {
                println!("LIB {lib}");
            }
            println!("M5SDK|deps|status=ok");
        }
        "version" => {
            if !rest.is_empty() {
                return Err(format!("`version` takes no arguments; {USAGE}").into());
            }
            println!("{TOOL_VERSION}");
        }
        other => return Err(format!("unknown command `{other}`; {USAGE}").into()),
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Tests (cargo test --example m5-frontend-sdk)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    static TEST_SEQ: AtomicU64 = AtomicU64::new(0);

    struct TestDir {
        path: PathBuf,
    }

    impl TestDir {
        fn new(tag: &str) -> Self {
            let base = ace_aac_syntax_conformance::scratch_root();
            let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
            let path = base.join(format!("plan1442-test-{tag}-{}-{seq}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).expect("create test dir");
            Self { path }
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }

    /// Prepared prerequisite: the Plan's build stage builds the SDK tool.
    /// Tests never launch Cargo or compile a host tool; a missing or stale
    /// prerequisite is a named preparation failure routed to the build stage.
    fn tool_binary_for_tests() -> PathBuf {
        if let Some(p) = std::env::var_os("M5_SDK_TOOL_BIN") {
            let p = PathBuf::from(p);
            if p.is_file() {
                return p;
            }
            panic!(
                "M5SDK-PREPARE-MISSING: M5_SDK_TOOL_BIN not a file: {}",
                p.display()
            );
        }
        let exe = std::env::current_exe().expect("current exe");
        let mut dirs: Vec<PathBuf> = Vec::new();
        if let Some(parent) = exe.parent() {
            dirs.push(parent.to_path_buf());
            if let Some(debug_dir) = exe.ancestors().find(|p| {
                p.file_name()
                    .is_some_and(|n| n == "debug" || n == "release")
            }) {
                dirs.push(debug_dir.join("examples"));
            }
        }
        for dir in &dirs {
            for name in ["m5-frontend-sdk", "m5_frontend_sdk"] {
                let cand = dir.join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
                if cand.is_file() {
                    return cand;
                }
            }
        }
        panic!(
            "M5SDK-PREPARE-MISSING: prepared example tool not found in {:?}; run `cargo build --offline --locked --profile test -p ace-aac-syntax-conformance --example m5-frontend-sdk` before `cargo test --example`",
            dirs
        );
    }

    fn package_for_test(td: &TestDir, config: &str) -> (PathBuf, PathBuf) {
        let out = td.path.join(format!("package-{config}"));
        let trusted = td.path.join(format!("trusted-{config}.m5sdk"));
        let tool = tool_binary_for_tests();
        package_sdk(config, None, &out, &trusted, &tool).expect("package sdk");
        (out, trusted)
    }

    fn template_path(rel: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("fixtures/m5-sdk-consumer")
            .join(rel)
    }

    fn parse_internal(sdk: &Path, trusted: &Path, src: &str) -> String {
        let v = verify_sdk(sdk, trusted).expect("verify packaged SDK");
        parse_with_closure(&v.closure_files, src).expect("real generated AV parse")
    }

    fn parse_and_check(
        sdk: &Path,
        trusted: &Path,
        config: &str,
        sample_rel: &str,
        expected_rel: &str,
        extra_needle: &str,
    ) -> String {
        let src = std::fs::read_to_string(template_path(sample_rel)).expect("read sample");
        let out = parse_internal(sdk, trusted, &src);
        let locked = locked_profile(config).expect("locked profile");
        assert!(
            out.contains(&format!(
                "LOCKED|config={config} profile={} ",
                locked.profile
            )),
            "{config} {sample_rel}: missing planted identity:\n{out}"
        );
        assert!(out.contains("IDENTITY|id=generated-auto-av"), "{out}");
        let expected_ref = reference_sections(config, &src).expect("reference");
        let expected_static =
            std::fs::read_to_string(template_path(expected_rel)).expect("read static expected");
        assert_eq!(
            expected_ref, expected_static,
            "{config} {expected_rel}: static expected drifted"
        );
        let lines: Vec<&str> = out.lines().collect();
        let cs = lines.iter().position(|l| *l == "CST").expect("CST");
        let ds = lines.iter().position(|l| *l == "DIAGS").expect("DIAGS");
        let as_ = lines.iter().position(|l| *l == "AST").expect("AST");
        let rs = lines
            .iter()
            .position(|l| l.starts_with("ROLES|"))
            .expect("ROLES");
        let got = format_sections(
            &lines[cs + 1..ds].join("\n"),
            &lines[ds + 1..as_].join("\n"),
            &lines[as_ + 1..rs].join("\n"),
        );
        assert_eq!(
            got, expected_ref,
            "{config} {sample_rel}: generated output differs from Rust reference"
        );
        if !extra_needle.is_empty() {
            assert!(
                out.contains(extra_needle),
                "{config} {sample_rel}: missing `{extra_needle}`:\n{out}"
            );
        }
        if sample_rel.ends_with("bad.at") {
            let diags = lines[ds + 1..as_].join("\n");
            assert!(
                !diags.is_empty(),
                "{config}: bad source produced no diagnostics"
            );
            assert!(
                diags.contains(".."),
                "{config}: diagnostics lack positions: {diags}"
            );
            assert!(
                out.contains("STRICT|rc=-"),
                "{config}: strict path did not reject: {out}"
            );
        }
        out
    }

    #[test]
    fn v01_scalar_legal_and_bad() {
        let td = TestDir::new("v01-scalar");
        let (pkg, trusted) = package_for_test(&td, "scalar");
        let legal = parse_and_check(
            &pkg,
            &trusted,
            "scalar",
            "samples/legal.at",
            "expected/scalar__legal.txt",
            "overlays= modules=",
        );
        assert!(!legal.contains("file-mode-item"));
        parse_and_check(
            &pkg,
            &trusted,
            "scalar",
            "samples/bad.at",
            "expected/scalar__bad.txt",
            "STRICT|rc=-",
        );
    }

    #[test]
    fn v01_auto_legal_and_script() {
        let td = TestDir::new("v01-auto");
        let (pkg, trusted) = package_for_test(&td, "auto");
        parse_and_check(
            &pkg,
            &trusted,
            "auto",
            "samples/legal.at",
            "expected/auto__legal.txt",
            "overlays=auto-file-mode modules=",
        );
        parse_and_check(
            &pkg,
            &trusted,
            "auto",
            "samples/script.at",
            "expected/auto__script.txt",
            "file-mode-item",
        );
    }

    #[test]
    fn v01_auto_bad() {
        let td = TestDir::new("v01-auto-bad");
        let (pkg, trusted) = package_for_test(&td, "auto");
        parse_and_check(
            &pkg,
            &trusted,
            "auto",
            "samples/bad.at",
            "expected/auto__bad.txt",
            "STRICT|rc=-",
        );
    }

    #[test]
    fn v01_auto_plain_legal_and_script() {
        let td = TestDir::new("v01-auto-plain");
        let (pkg, trusted) = package_for_test(&td, "auto-plain");
        parse_and_check(
            &pkg,
            &trusted,
            "auto-plain",
            "samples/legal.at",
            "expected/auto-plain__legal.txt",
            "overlays= modules=",
        );
        parse_and_check(
            &pkg,
            &trusted,
            "auto-plain",
            "samples/script.at",
            "expected/auto-plain__script.txt",
            "QUERY|n_rules=263",
        );
    }

    #[test]
    fn v01_auto_plain_bad() {
        let td = TestDir::new("v01-auto-plain-bad");
        let (pkg, trusted) = package_for_test(&td, "auto-plain");
        parse_and_check(
            &pkg,
            &trusted,
            "auto-plain",
            "samples/bad.at",
            "expected/auto-plain__bad.txt",
            "STRICT|rc=-",
        );
    }

    #[test]
    fn v01_script_file_distinguishes_auto_from_auto_plain() {
        let td = TestDir::new("v01-script");
        let (pkg_auto, trusted_auto) = package_for_test(&td, "auto");
        let (pkg_plain, trusted_plain) = package_for_test(&td, "auto-plain");
        let src = std::fs::read_to_string(template_path("samples/script.at")).unwrap();
        let auto_out = parse_internal(&pkg_auto, &trusted_auto, &src);
        let plain_out = parse_internal(&pkg_plain, &trusted_plain, &src);
        assert!(auto_out.contains("file-mode-item"), "{auto_out}");
        assert!(!plain_out.contains("file-mode-item"), "{plain_out}");
        assert_ne!(auto_out, plain_out);
    }

    #[test]
    fn v02_receiver_rejections_and_inner_checks() {
        let td = TestDir::new("v02");
        let (out, trusted) = package_for_test(&td, "scalar");

        // 1. Missing closure module.
        let bad = td.path.join("bad-missing");
        copy_dir_all(&out, &bad).unwrap();
        std::fs::remove_file(bad.join("closure/aace_gen_ast.at")).unwrap();
        let err = verify_sdk(&bad, &trusted).unwrap_err();
        assert!(
            err.contains("incomplete") || err.contains("closure"),
            "{err}"
        );

        // 2. Replaced tool.
        let bad = td.path.join("bad-tool");
        copy_dir_all(&out, &bad).unwrap();
        #[cfg(windows)]
        let replacement = std::env::current_exe().expect("test harness executable");
        #[cfg(not(windows))]
        let replacement = Path::new("/bin/true");
        std::fs::copy(replacement, bad.join(TOOL_REL)).unwrap();
        set_mode(&bad.join(TOOL_REL), 0o755).unwrap();
        let err = verify_sdk(&bad, &trusted).unwrap_err();
        assert!(err.contains("tool mismatch"), "{err}");

        // 3. Tampered generated closure module + rewritten inner manifest:
        // bypassing the outer trusted digest must still be exposed by the
        // inner PLAN-1438 lock. This exercises the exact tool-side check.
        let bad = td.path.join("bad-inner");
        copy_dir_all(&out, &bad).unwrap();
        let ast_path = bad.join("closure/aace_gen_ast.at");
        let mut tampered = std::fs::read(&ast_path).unwrap();
        tampered.extend_from_slice(b"\n// tampered generated module\n");
        std::fs::write(&ast_path, &tampered).unwrap();
        let tampered_len = tampered.len();
        let tampered_sha = sha256_hex(&tampered);
        let inner = bad.join("closure/manifest.json");
        let inner_text = std::fs::read_to_string(&inner).unwrap();
        let mut rewritten = String::new();
        let mut replaced = false;
        for line in inner_text.lines() {
            if line.contains("\"name\": \"aace_gen_ast.at\"") {
                rewritten.push_str(&format!(
                    "    {{\"name\": \"aace_gen_ast.at\", \"bytes\": {tampered_len}, \"sha256\": \"{tampered_sha}\"}}\n"
                ));
                replaced = true;
            } else {
                rewritten.push_str(line);
                rewritten.push('\n');
            }
        }
        assert!(replaced, "inner manifest ast entry not found");
        std::fs::write(&inner, rewritten).unwrap();
        let err = reopen_assembled_profile("scalar", &bad.join("closure")).unwrap_err();
        assert!(
            err.contains("drift") || err.contains("generated") || err.contains("manifest"),
            "{err}"
        );
        // Re-sign BOTH outer manifests to the tampered closure (bypassing the
        // outer digest): the tool's inner lock must still refuse before parse.
        let trusted_outer = td.path.join("trusted-outer-bypass.m5sdk");
        resign_outer_manifest_for_test(&bad, &trusted_outer).unwrap();
        let err = verify_sdk(&bad, &trusted_outer).unwrap_err();
        assert!(
            err.contains("closure validation failed") || err.contains("drift"),
            "{err}"
        );

        // 4. Wrong host declared identically in package + external trusted.
        let bad = td.path.join("bad-host");
        copy_dir_all(&out, &bad).unwrap();
        let trusted_host = td.path.join("trusted-host.m5sdk");
        std::fs::copy(&trusted, &trusted_host).unwrap();
        for path in [bad.join(MANIFEST_FILE), trusted_host.clone()] {
            let text = std::fs::read_to_string(&path).unwrap();
            let text2 = text.replace(
                &format!(
                    "runtime_host {}/{}",
                    std::env::consts::OS,
                    std::env::consts::ARCH
                ),
                "runtime_host wrong/host",
            );
            std::fs::write(&path, text2).unwrap();
        }
        let err = verify_sdk(&bad, &trusted_host).unwrap_err();
        assert!(err.contains("host mismatch"), "{err}");

        // 5. Same-name different-implementation tool; package manifest rewritten
        // only -> external trusted manifest still holds the genuine digest.
        let bad = td.path.join("bad-same-name");
        copy_dir_all(&out, &bad).unwrap();
        let fake = bad.join(TOOL_REL);
        let fake_bytes = b"#!/bin/sh\necho fake-tool\n";
        std::fs::write(&fake, fake_bytes).unwrap();
        set_mode(&fake, 0o755).unwrap();
        let fake_sha = sha256_hex(fake_bytes);
        let pkg_manifest = bad.join(MANIFEST_FILE);
        let text = std::fs::read_to_string(&pkg_manifest).unwrap();
        let mut lines: Vec<String> = Vec::new();
        for line in text.lines() {
            if line.starts_with("tool_bytes ") {
                lines.push(format!("tool_bytes {}", fake_bytes.len()));
            } else if line.starts_with("tool_sha256 ") {
                lines.push(format!("tool_sha256 {fake_sha}"));
            } else {
                lines.push(line.to_string());
            }
        }
        std::fs::write(&pkg_manifest, lines.join("\n") + "\n").unwrap();
        let err = verify_sdk(&bad, &trusted).unwrap_err();
        assert!(err.contains("manifest") && err.contains("differ"), "{err}");
        // Genuine package manifest + same-name fake tool: tool digest catches it.
        std::fs::copy(&out.join(MANIFEST_FILE), &pkg_manifest).unwrap();
        let err = verify_sdk(&bad, &trusted).unwrap_err();
        assert!(err.contains("tool mismatch"), "{err}");

        // 6. Missing runtime dependency declared identically in package+trusted.
        let bad = td.path.join("bad-lib");
        copy_dir_all(&out, &bad).unwrap();
        let trusted_lib = td.path.join("trusted-lib.m5sdk");
        std::fs::copy(&trusted, &trusted_lib).unwrap();
        for path in [bad.join(MANIFEST_FILE), trusted_lib.clone()] {
            let mut text = std::fs::read_to_string(&path).unwrap();
            text.push_str(if cfg!(windows) {
                "runtime_library m5_sdk_missing.dll\n"
            } else {
                "runtime_library libm5_sdk_missing.so\n"
            });
            std::fs::write(&path, text).unwrap();
        }
        let err = verify_sdk(&bad, &trusted_lib).unwrap_err();
        assert!(err.contains("runtime dependency mismatch"), "{err}");

        // A trusted manifest that omits a real DLL is also refused.
        #[cfg(windows)]
        {
            let bad = td.path.join("bad-undeclared");
            copy_dir_all(&out, &bad).unwrap();
            let reduced = std::fs::read_to_string(&trusted)
                .unwrap()
                .replace("runtime_library kernel32.dll\n", "");
            let anchor = td.path.join("trusted-undeclared.m5sdk");
            std::fs::write(&anchor, &reduced).unwrap();
            std::fs::write(bad.join(MANIFEST_FILE), &reduced).unwrap();
            let err = verify_sdk(&bad, &anchor).unwrap_err();
            assert!(err.contains("unexpected [kernel32.dll]"), "{err}");
        }

        // 7. Removing installed tool while original path still exists.
        let bad = td.path.join("bad-removed-tool");
        copy_dir_all(&out, &bad).unwrap();
        std::fs::remove_file(bad.join(TOOL_REL)).unwrap();
        assert!(
            out.join(TOOL_REL).is_file(),
            "original tool path must remain"
        );
        let err = verify_sdk(&bad, &trusted).unwrap_err();
        assert!(err.contains("tool") && err.contains("missing"), "{err}");

        // 8. Template tree and delivery README tamper are refused by the tool.
        let bad = td.path.join("bad-template");
        copy_dir_all(&out, &bad).unwrap();
        let mut readme = std::fs::read(bad.join("template/README.md")).unwrap();
        readme.extend_from_slice(b"\n tampered template\n");
        std::fs::write(bad.join("template/README.md"), readme).unwrap();
        let err = verify_sdk(&bad, &trusted).unwrap_err();
        assert!(err.contains("template tree mismatch"), "{err}");

        let bad = td.path.join("bad-readme");
        copy_dir_all(&out, &bad).unwrap();
        let mut readme = std::fs::read(bad.join("README.md")).unwrap();
        readme.extend_from_slice(b"\n tampered delivery readme\n");
        std::fs::write(bad.join("README.md"), readme).unwrap();
        let err = verify_sdk(&bad, &trusted).unwrap_err();
        assert!(err.contains("delivery README mismatch"), "{err}");

        // The real installed-tool CLI path and the std-only consumer are
        // exercised by the delivered `verify.sh` cases (including loaded-path
        // output); this example test keeps only the in-process receiver checks
        // so daily test timing does not depend on the delivered tool profile.
    }

    #[test]
    fn v03_preflight_switch_and_rollback() {
        let td = TestDir::new("v03");
        let pkg_a = td.path.join("A");
        let trusted_a = td.path.join("trusted-a.m5sdk");
        let tool = tool_binary_for_tests();
        package_sdk("scalar", None, &pkg_a, &trusted_a, &tool).expect("package A");
        let pkg_b = td.path.join("B");
        let trusted_b = td.path.join("trusted-b.m5sdk");
        package_sdk("auto", None, &pkg_b, &trusted_b, &tool).expect("package B");

        let snap_a = tree_snapshot(&pkg_a.join("closure")).unwrap();
        let snap_b = tree_snapshot(&pkg_b.join("closure")).unwrap();
        let src = std::fs::read_to_string(template_path("samples/legal.at")).unwrap();

        // Bad B preflight rejects before use and does not disturb usable A.
        let bad_b = td.path.join("B-bad");
        copy_dir_all(&pkg_b, &bad_b).unwrap();
        std::fs::remove_file(bad_b.join("closure/aace_gen_ast.at")).unwrap();
        let err = verify_sdk(&bad_b, &trusted_b).unwrap_err();
        assert!(
            err.contains("closure") || err.contains("incomplete"),
            "{err}"
        );

        let a1 = parse_internal(&pkg_a, &trusted_a, &src);
        let b1 = parse_internal(&pkg_b, &trusted_b, &src);
        let a2 = parse_internal(&pkg_a, &trusted_a, &src);
        assert!(a1.contains("LOCKED|config=scalar profile=scalar "), "{a1}");
        assert!(b1.contains("LOCKED|config=auto profile=auto "), "{b1}");
        assert!(b1.contains("overlays=auto-file-mode"), "{b1}");
        assert_ne!(a1, b1);
        assert_eq!(a1, a2, "rollback A must reproduce initial output exactly");
        assert_eq!(snap_a, tree_snapshot(&pkg_a.join("closure")).unwrap());
        assert_eq!(snap_b, tree_snapshot(&pkg_b.join("closure")).unwrap());
    }

    fn resign_outer_manifest_for_test(pkg: &Path, trusted: &Path) -> Result<(), String> {
        let closure_dir = pkg.join("closure");
        let tree = tree_snapshot(&closure_dir)?;
        let entries = closure_entries_from_tree(&tree);
        let digest = tree_digest(&tree);
        let manifest = std::fs::read_to_string(pkg.join(MANIFEST_FILE))
            .map_err(|e| format!("read manifest: {e}"))?;
        let mut out = String::new();
        for line in manifest.lines() {
            if line.starts_with("closure_tree_sha256 ") {
                out.push_str(&format!("closure_tree_sha256 {digest}\n"));
            } else if line.starts_with("closure_file ") {
                continue;
            } else {
                out.push_str(line);
                out.push('\n');
            }
        }
        for entry in &entries {
            out.push_str(&format!(
                "closure_file {} {} {}\n",
                entry.name, entry.bytes, entry.sha256
            ));
        }
        std::fs::write(pkg.join(MANIFEST_FILE), &out)
            .map_err(|e| format!("write manifest: {e}"))?;
        std::fs::write(trusted, &out).map_err(|e| format!("write trusted: {e}"))?;
        Ok(())
    }

    #[test]
    fn v03_bad_input_diagnostics_survive_rollback() {
        let td = TestDir::new("v03-bad-rollback");
        let pkg_a = td.path.join("A");
        let trusted_a = td.path.join("trusted-a.m5sdk");
        let tool = tool_binary_for_tests();
        package_sdk("scalar", None, &pkg_a, &trusted_a, &tool).expect("package A");
        let bad_src = std::fs::read_to_string(template_path("samples/bad.at")).unwrap();
        let first = parse_internal(&pkg_a, &trusted_a, &bad_src);
        let rollback = parse_internal(&pkg_a, &trusted_a, &bad_src);
        assert_eq!(
            first, rollback,
            "A bad-input diagnostics must survive rollback"
        );
        assert!(first.contains("STRICT|rc=-"), "{first}");
        assert!(
            first.contains("0..25 recovered at malformed `fn-item`"),
            "{first}"
        );
        let reference = reference_sections("scalar", &bad_src).unwrap();
        let lines: Vec<&str> = first.lines().collect();
        let cs = lines.iter().position(|l| *l == "CST").unwrap();
        let ds = lines.iter().position(|l| *l == "DIAGS").unwrap();
        let as_ = lines.iter().position(|l| *l == "AST").unwrap();
        let rs = lines.iter().position(|l| l.starts_with("ROLES|")).unwrap();
        let got = format_sections(
            &lines[cs + 1..ds].join("\n"),
            &lines[ds + 1..as_].join("\n"),
            &lines[as_ + 1..rs].join("\n"),
        );
        assert_eq!(
            got, reference,
            "bad-input structure/diagnostics differ from Rust reference"
        );
    }

    #[test]
    fn v03_bad_input_after_good_b_adoption() {
        let td = TestDir::new("v03-bad-b");
        let pkg_b = td.path.join("B");
        let trusted_b = td.path.join("trusted-b.m5sdk");
        let tool = tool_binary_for_tests();
        package_sdk("auto", None, &pkg_b, &trusted_b, &tool).expect("package B");
        let bad_src = std::fs::read_to_string(template_path("samples/bad.at")).unwrap();
        let out = parse_internal(&pkg_b, &trusted_b, &bad_src);
        assert!(out.contains("LOCKED|config=auto profile=auto "), "{out}");
        assert!(out.contains("STRICT|rc=-"), "{out}");
        assert!(out.contains("recovered at malformed `fn-item`"), "{out}");
        let reference = reference_sections("auto", &bad_src).unwrap();
        let lines: Vec<&str> = out.lines().collect();
        let cs = lines.iter().position(|l| *l == "CST").unwrap();
        let ds = lines.iter().position(|l| *l == "DIAGS").unwrap();
        let as_ = lines.iter().position(|l| *l == "AST").unwrap();
        let rs = lines.iter().position(|l| l.starts_with("ROLES|")).unwrap();
        let got = format_sections(
            &lines[cs + 1..ds].join("\n"),
            &lines[ds + 1..as_].join("\n"),
            &lines[as_ + 1..rs].join("\n"),
        );
        assert_eq!(
            got, reference,
            "B bad-input structure/diagnostics differ from Rust reference"
        );
    }

    // -----------------------------------------------------------------------
    // PLAN-1459: offline upgrade cache through the real PLAN-1444 entry
    // -----------------------------------------------------------------------

    struct CacheFixture {
        td: TestDir,
        pkg_a: PathBuf,
        trusted_a: PathBuf,
        pkg_b: PathBuf,
        trusted_b: PathBuf,
        cache: PathBuf,
    }

    fn cache_fixture(tag: &str) -> CacheFixture {
        let td = TestDir::new(tag);
        let pkg_a = td.path.join("A");
        let trusted_a = td.path.join("trusted-a.m5sdk");
        let pkg_b = td.path.join("B");
        let trusted_b = td.path.join("trusted-b.m5sdk");
        let tool = tool_binary_for_tests();
        package_sdk("scalar", None, &pkg_a, &trusted_a, &tool).expect("package A");
        package_sdk("auto", None, &pkg_b, &trusted_b, &tool).expect("package B");
        let cache = td.path.join("cache");
        std::fs::create_dir_all(&cache).unwrap();
        CacheFixture {
            td,
            pkg_a,
            trusted_a,
            pkg_b,
            trusted_b,
            cache,
        }
    }

    /// Two independent packages differ in generated content and identity.
    fn assert_generations_differ(fx: &CacheFixture) {
        let a = std::fs::read_to_string(&fx.trusted_a).unwrap();
        let b = std::fs::read_to_string(&fx.trusted_b).unwrap();
        let field = |text: &str, key: &str| {
            text.lines()
                .find(|l| l.starts_with(&format!("{key} ")))
                .unwrap_or("")
                .to_string()
        };
        for key in [
            "config",
            "profile",
            "overlays",
            "source_hash",
            "modules_digest",
        ] {
            assert_ne!(
                field(&a, key),
                field(&b, key),
                "A and B must differ in `{key}` (a version string alone is not an upgrade)"
            );
        }
        for key in ["generator_commit", "tool_sha256", "target", "runtime_host"] {
            assert_eq!(field(&a, key), field(&b, key), "shared `{key}`");
        }
        let ca = std::fs::read_dir(fx.pkg_a.join("closure")).unwrap().count();
        let cb = std::fs::read_dir(fx.pkg_b.join("closure")).unwrap().count();
        assert_eq!((ca, cb), (10, 10));
    }

    fn cache_field(out: &CacheOutcome, key: &str) -> String {
        out.line
            .split('|')
            .find_map(|p| p.strip_prefix(&format!("{key}=")))
            .unwrap_or("")
            .to_string()
    }

    fn sample(rel: &str) -> String {
        std::fs::read_to_string(template_path(rel)).unwrap()
    }

    fn expected_nodes(rel: &str) -> Vec<String> {
        std::fs::read_to_string(template_path(rel))
            .unwrap()
            .lines()
            .map(str::to_string)
            .collect()
    }

    #[test]
    fn v05_reference_nodes_match_template_expected() {
        for (config, name) in [
            ("scalar", "scalar"),
            ("auto", "auto"),
            ("auto-plain", "auto-plain"),
        ] {
            for smp in ["legal", "script"] {
                let rows =
                    reference_node_rows(config, &sample(&format!("samples/{smp}.at"))).unwrap();
                assert_eq!(
                    rows,
                    expected_nodes(&format!("expected/{name}__{smp}.nodes")),
                    "{config} {smp}: template node file is not the Rust reference"
                );
            }
        }
    }

    #[test]
    fn v05_cache_cold_then_hit_reads_rows_of_independent_reference() {
        let fx = cache_fixture("v05-cold-hit");
        assert_generations_differ(&fx);
        let v = verify_sdk(&fx.pkg_a, &fx.trusted_a).unwrap();
        let (fe, cs) = compile_cache_frontend(&v.closure_files).unwrap();
        let src = sample("samples/legal.at");

        let cold = cache_aware_parse_with(&v, &fe, &cs, &src, &fx.cache).unwrap();
        assert_eq!(cold.use_kind, CacheUse::Cold);
        assert_eq!(cache_field(&cold, "producer_calls"), "1");
        assert_eq!(cache_field(&cold, "restore"), "no-store");
        assert_eq!(cache_field(&cold, "gen"), "gen0");
        assert_eq!(cache_field(&cold, "pointer"), "switched:gen0");
        let want = reference_node_rows("scalar", &src).unwrap();
        assert_eq!(
            cold.nodes, want,
            "cold-built rows differ from Rust reference"
        );

        // A later independent read of the same store: no producer call.
        let v2 = verify_sdk(&fx.pkg_a, &fx.trusted_a).unwrap();
        let hit = cache_aware_parse_with(&v2, &fe, &cs, &src, &fx.cache).unwrap();
        assert_eq!(hit.use_kind, CacheUse::Hit);
        assert_eq!(cache_field(&hit, "producer_calls"), "0");
        assert_eq!(cache_field(&hit, "admit_code"), "0");
        assert_eq!(hit.nodes, want, "hit rows differ from Rust reference");
        assert_eq!(
            cache_field(&hit, "record_sha"),
            cache_field(&cold, "record_sha")
        );
    }

    #[test]
    fn v05_other_generation_record_is_refused_never_used() {
        let fx = cache_fixture("v05-cross");
        let va = verify_sdk(&fx.pkg_a, &fx.trusted_a).unwrap();
        let vb = verify_sdk(&fx.pkg_b, &fx.trusted_b).unwrap();
        let (fa, ca) = compile_cache_frontend(&va.closure_files).unwrap();
        let (fb, cb) = compile_cache_frontend(&vb.closure_files).unwrap();
        let src = sample("samples/legal.at");

        let a_cold = cache_aware_parse_with(&va, &fa, &ca, &src, &fx.cache).unwrap();
        let a_rows = a_cold.nodes.clone();

        // B finds A's record at the same input slot.
        let b = cache_aware_parse_with(&vb, &fb, &cb, &src, &fx.cache).unwrap();
        assert_eq!(cache_field(&b, "restore"), "found");
        assert_eq!(cache_field(&b, "hit"), "0", "cross-version false hit");
        assert_eq!(
            cache_field(&b, "admit_code"),
            "8",
            "frontend mismatch not reported"
        );
        assert_eq!(cache_field(&b, "action"), "cold-isolated");
        assert_eq!(cache_field(&b, "gen"), "gen1");
        assert_ne!(b.nodes, a_rows, "A and B parse the same source differently");
        assert_eq!(b.nodes, reference_node_rows("auto", &src).unwrap());

        for key in ["record_key", "frontend_key", "bound_key"] {
            assert_ne!(
                cache_field(&b, key),
                cache_field(&a_cold, key),
                "{key} A vs B"
            );
        }
        let hit = cache_aware_parse_with(&vb, &fb, &cb, &src, &fx.cache).unwrap();
        assert_eq!(hit.use_kind, CacheUse::Hit);
        assert_eq!(cache_field(&hit, "gen"), "gen1");
    }

    #[test]
    fn v05_rollback_refuses_newer_generation_and_keeps_own_identity() {
        let fx = cache_fixture("v05-rollback");
        let va = verify_sdk(&fx.pkg_a, &fx.trusted_a).unwrap();
        let vb = verify_sdk(&fx.pkg_b, &fx.trusted_b).unwrap();
        let (fa, ca) = compile_cache_frontend(&va.closure_files).unwrap();
        let (fb, cb) = compile_cache_frontend(&vb.closure_files).unwrap();
        let src = sample("samples/legal.at");
        let a_cold = cache_aware_parse_with(&va, &fa, &ca, &src, &fx.cache).unwrap();
        let b = cache_aware_parse_with(&vb, &fb, &cb, &src, &fx.cache).unwrap();
        assert_eq!(cache_field(&b, "admit_code"), "8");

        // Back to A: B's record is refused the same way; A's rebuild is A's generation.
        let back = cache_aware_parse_with(&va, &fa, &ca, &src, &fx.cache).unwrap();
        assert_eq!(cache_field(&back, "restore"), "found");
        assert_eq!(cache_field(&back, "admit_code"), "8");
        assert_eq!(
            cache_field(&back, "hit"),
            "0",
            "rollback produced a cross-version hit"
        );
        assert_eq!(cache_field(&back, "gen"), "gen2");
        assert_eq!(
            back.nodes, a_cold.nodes,
            "rollback rows differ from the first A generation"
        );
        for key in [
            "record_key",
            "frontend_key",
            "build_key",
            "bound_key",
            "fact_key",
        ] {
            assert_eq!(cache_field(&back, key), cache_field(&a_cold, key), "{key}");
            assert_ne!(
                cache_field(&back, key),
                cache_field(&b, key),
                "{key} A vs B"
            );
        }
    }

    #[test]
    fn v05_diagnostic_input_is_never_cached() {
        let fx = cache_fixture("v05-diag");
        let v = verify_sdk(&fx.pkg_a, &fx.trusted_a).unwrap();
        let (fe, cs) = compile_cache_frontend(&v.closure_files).unwrap();
        let out =
            cache_aware_parse_with(&v, &fe, &cs, &sample("samples/bad.at"), &fx.cache).unwrap();
        assert_eq!(out.use_kind, CacheUse::Direct);
        assert_eq!(cache_field(&out, "action"), "direct");
        assert_eq!(cache_field(&out, "outcome"), "diagnostics");
        assert!(out.nodes.is_empty());
        let entries: Vec<String> = std::fs::read_dir(&fx.cache)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
            .collect();
        assert!(
            entries.is_empty(),
            "a diagnostic input published cache entries: {entries:?}"
        );
        // The direct result keeps the independent diagnostics.
        let direct = parse_internal(&fx.pkg_a, &fx.trusted_a, &sample("samples/bad.at"));
        assert!(direct.contains("STRICT|rc=-"), "{direct}");
    }

    fn corrupt_visible_block(fx: &CacheFixture) -> (PathBuf, Vec<u8>) {
        let visible = std::fs::read_to_string(fx.cache.join("visible"))
            .unwrap()
            .trim()
            .to_string();
        let mut newest: Option<(u64, PathBuf)> = None;
        for entry in walk_files(&Path::new(&visible).join("blocks")) {
            let len = std::fs::metadata(&entry).unwrap().len();
            if newest.as_ref().is_none_or(|(l, _)| len > *l) {
                newest = Some((len, entry));
            }
        }
        let block = newest.expect("content block").1;
        let orig = std::fs::read(&block).unwrap();
        let mut bad = orig.clone();
        bad[64] ^= 0xa5;
        std::fs::write(&block, &bad).unwrap();
        (PathBuf::from(visible), orig)
    }

    fn walk_files(dir: &Path) -> Vec<PathBuf> {
        let mut out = Vec::new();
        let Ok(rd) = std::fs::read_dir(dir) else {
            return out;
        };
        for entry in rd.flatten() {
            let p = entry.path();
            if p.is_dir() {
                out.extend(walk_files(&p));
            } else {
                out.push(p);
            }
        }
        out
    }

    #[test]
    fn v05_corrupt_visible_store_refused_then_isolated_repair() {
        let fx = cache_fixture("v05-corrupt");
        let v = verify_sdk(&fx.pkg_a, &fx.trusted_a).unwrap();
        let (fe, cs) = compile_cache_frontend(&v.closure_files).unwrap();
        let src = sample("samples/legal.at");
        let cold = cache_aware_parse_with(&v, &fe, &cs, &src, &fx.cache).unwrap();
        assert_eq!(cache_field(&cold, "gen"), "gen0");

        let (visible, _orig) = corrupt_visible_block(&fx);
        let repaired = cache_aware_parse_with(&v, &fe, &cs, &src, &fx.cache).unwrap();
        assert!(
            cache_field(&repaired, "restore").starts_with("store-corrupt"),
            "restore={}",
            cache_field(&repaired, "restore")
        );
        assert_eq!(
            cache_field(&repaired, "hit"),
            "0",
            "a corrupt store produced a hit"
        );
        assert_eq!(cache_field(&repaired, "action"), "cold-isolated");
        assert_eq!(cache_field(&repaired, "gen"), "gen1");
        // The corrupt generation is left untouched, the pointer moved once.
        assert_eq!(
            std::fs::read_to_string(fx.cache.join("visible"))
                .unwrap()
                .trim(),
            fx.cache.join("gen1").join("store").display().to_string()
        );
        assert!(visible.exists(), "corrupt generation was removed");

        let hit = cache_aware_parse_with(&v, &fe, &cs, &src, &fx.cache).unwrap();
        assert_eq!(hit.use_kind, CacheUse::Hit);
        assert_eq!(cache_field(&hit, "gen"), "gen1");
        assert_eq!(hit.nodes, cold.nodes, "rows changed across the repair");
    }

    /// Run the prepared tool binary as an independent process stopped at a
    /// named point of the publish sequence (exit 70, as a power loss).
    fn interrupted_tool_parse(fx: &CacheFixture, stage: &str) -> std::process::Output {
        let src_path = fx.td.path.join("src.at");
        std::fs::write(&src_path, sample("samples/legal.at")).unwrap();
        // The installed (stripped) copy inside the package: the tool checks its
        // own running executable against the trusted manifest.
        std::process::Command::new(fx.pkg_a.join(TOOL_REL))
            .arg("parse")
            .arg("--sdk")
            .arg(&fx.pkg_a)
            .arg("--trusted")
            .arg(&fx.trusted_a)
            .arg("--source")
            .arg(&src_path)
            .arg("--cache")
            .arg(&fx.cache)
            .env("M5SDK_INTERRUPT", stage)
            .output()
            .expect("run tool")
    }

    fn assert_interrupted(fx: &CacheFixture, out: &std::process::Output, stage: &str) {
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            stderr.contains(&format!("M5SDK|interrupt|stage={stage}")),
            "stderr: {stderr}"
        );
        assert_eq!(out.status.code(), Some(70));
        assert!(
            !fx.cache.join("visible").exists(),
            "interrupted publish switched the pointer"
        );
        assert!(
            fx.cache.join("gen0").join("store").is_dir(),
            "no torn generation left"
        );
    }

    #[test]
    fn v05_interrupted_before_root_switch_restarts_in_a_new_generation() {
        let fx = cache_fixture("v05-int-record");
        assert_interrupted(
            &fx,
            &interrupted_tool_parse(&fx, "after-record"),
            "after-record",
        );
        let v = verify_sdk(&fx.pkg_a, &fx.trusted_a).unwrap();
        let (fe, cs) = compile_cache_frontend(&v.closure_files).unwrap();
        let src = sample("samples/legal.at");
        // (A's direct result after the interrupt is covered by verify.sh
        // v05-interrupt-*; keep this case inside the 10-second budget.)
        let restart = cache_aware_parse_with(&v, &fe, &cs, &src, &fx.cache).unwrap();
        assert_eq!(cache_field(&restart, "restore"), "no-store");
        assert_eq!(cache_field(&restart, "gen"), "gen1", "torn gen0 was reused");
        let hit = cache_aware_parse_with(&v, &fe, &cs, &src, &fx.cache).unwrap();
        assert_eq!(hit.use_kind, CacheUse::Hit);
        assert_eq!(cache_field(&hit, "gen"), "gen1");
    }

    #[test]
    fn v05_interrupted_before_pointer_switch_restarts_in_a_new_generation() {
        let fx = cache_fixture("v05-int-root");
        assert_interrupted(
            &fx,
            &interrupted_tool_parse(&fx, "after-root"),
            "after-root",
        );
        let v = verify_sdk(&fx.pkg_a, &fx.trusted_a).unwrap();
        let (fe, cs) = compile_cache_frontend(&v.closure_files).unwrap();
        let src = sample("samples/legal.at");
        let restart = cache_aware_parse_with(&v, &fe, &cs, &src, &fx.cache).unwrap();
        assert_eq!(cache_field(&restart, "restore"), "no-store");
        assert_eq!(
            cache_field(&restart, "gen"),
            "gen1",
            "unpointed gen0 was reused"
        );
        assert_eq!(
            cache_field(&restart, "pointer"),
            "switched:gen1",
            "pointer after restart"
        );
    }

    #[test]
    fn v05_cache_dir_must_be_an_absolute_real_directory() {
        let fx = cache_fixture("v05-cachedir");
        let v = verify_sdk(&fx.pkg_a, &fx.trusted_a).unwrap();
        let (fe, cs) = compile_cache_frontend(&v.closure_files).unwrap();
        let src = sample("samples/legal.at");
        let rel = PathBuf::from("relative-cache");
        assert!(cache_aware_parse_with(&v, &fe, &cs, &src, &rel).is_err());
        let file = fx.td.path.join("not-a-dir");
        std::fs::write(&file, b"x").unwrap();
        assert!(cache_aware_parse_with(&v, &fe, &cs, &src, &file).is_err());
        #[cfg(unix)]
        {
            let link = fx.td.path.join("cache-link");
            std::os::unix::fs::symlink(&fx.cache, &link).unwrap();
            assert!(cache_aware_parse_with(&v, &fe, &cs, &src, &link).is_err());
        }
    }

    fn copy_dir_all(src: &Path, dst: &Path) -> Result<(), String> {
        std::fs::create_dir_all(dst).map_err(|e| format!("create {}: {e}", dst.display()))?;
        for entry in std::fs::read_dir(src).map_err(|e| format!("read {}: {e}", src.display()))? {
            let entry = entry.map_err(|e| format!("entry: {e}"))?;
            let ft = entry.file_type().map_err(|e| format!("type: {e}"))?;
            let to = dst.join(entry.file_name());
            if ft.is_dir() {
                copy_dir_all(&entry.path(), &to)?;
            } else if ft.is_file() {
                std::fs::copy(entry.path(), &to)
                    .map_err(|e| format!("copy {}: {e}", entry.path().display()))?;
                let mode = file_mode(&std::fs::metadata(entry.path()).unwrap());
                set_mode(&to, mode)?;
            } else {
                return Err(format!(
                    "unexpected non-file in package: {}",
                    entry.path().display()
                ));
            }
        }
        Ok(())
    }
}
