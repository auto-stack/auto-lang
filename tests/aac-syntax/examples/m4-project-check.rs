//! PLAN-1440: the standalone project check command (research interface).
//!
//! One process handles ONE check request. An editor host submits the UNSAVED
//! text of a whole project, this command materializes a private snapshot
//! directory, runs the generated frontend over it and answers with one
//! length-bounded response frame. The frontend is bound to ONE configuration
//! (a 1429 locked grammar profile): a request naming another configuration
//! is refused before anything is materialized (PLAN-1454). The user program under check is never
//! executed.
//!
//! Split of responsibility:
//!   * Auto owns the diagnostics: `aac/source/check_response.at` projects
//!     every field from the REAL `project_check` outputs (file table, source
//!     bytes, AST, raw rows). Nothing is parsed out of `diagnostic_report`
//!     and no position is guessed from a message string.
//!   * this host owns the versioned request, the isolated snapshot directory,
//!     the tool start and the response framing/decoding.
//!   * the receiving end (`receiver` below) re-checks the WHOLE snapshot, the
//!     cancel state and the affected file list, and publishes or clears valid
//!     versions only. Editor integration is accepted by the UI repository.
//!
//! Not offered here (the older entries keep them): declaration index, test
//! discovery, general compilation. Component event refusals (unknown message,
//! arity, argument and handler parameter types) are part of the check.
//!
//! ```text
//! m4-project-check prepare --out <new-directory> [--config <id>]
//!     builds the generated frontend of one configuration once (default
//!     `rules-v1`), writes units.bin + MANIFEST + IDENTITY, prints the
//!     identity (blake3 hex).
//! m4-project-check check --frontend <directory> [--snap-root <directory>]
//!     request on stdin, ONE response frame on stdout, logs on stderr.
//!     exit 0 = ok, 2 = rejected request, 3 = failed check / unusable frontend.
//! ```
//!
//! Request (stdin): `M4PC/1 request <n>\n` + exactly n bytes of records — one
//! per line, TAB-separated, values escaped (`\\`, `\t`, `\n`, `\r`):
//! `version`, `request`, `package`, `entry`, `config`, `frontend`, optional
//! `probe`, `files <n>`, then n x `file <name> <version> <epoch> <text>`.
//!
//! Response (stdout): `M4PC/1 <ok|failed|rejected> <code> <n> <blake3>\n` +
//! n payload bytes + `M4PC/1 end <digest prefix>\n`. The payload of an `ok`
//! frame is the Auto payload plus the host records `tool-sources`,
//! `frontend`, `elapsed-ms` and `snapshot-dir`.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Instant;

use ace_aac_syntax_conformance::m4_profiles::{assemble_profile_files, fixture_profile_files};
use ace_av_core::contract::{ExecOutcome, Value};
use ace_av_core::mir::OwnerScope;
#[cfg(not(windows))]
use ace_av_core::platform_io::LinuxPlatformIo;
#[cfg(windows)]
use ace_av_core::platform_io::Win32PlatformIo;
use ace_av_core::program_snapshot::ProgramSnapshot;
use ace_av_core::{decode_abc, encode_abc, verify_abc, verify_mir};
use ace_core::source::adapter::RUNTIME_TEXT_CAPABILITY;
use ace_core::source::packages::{
    AssemblyBackend, PackageAssemblyContext, PackageModuleInput, PACKAGES_CAPABILITY,
    ProviderChoice, TargetOs,
};

// ---------------------------------------------------------------------------
// Limits
// ---------------------------------------------------------------------------

pub const PROTOCOL: &str = "M4PC/1";
pub const REQUEST_VERSION: i64 = 1;
/// Upper bound of one request body and of one response payload.
pub const MAX_FRAME_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_FILES: usize = 64;
/// One module of the generated `aac` frontend (its catalog cap).
pub const MAX_FILE_BYTES: usize = 524_288;
pub const MAX_TOTAL_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_NAME_BYTES: usize = 128;
pub const MAX_TOKEN_BYTES: usize = 64;
const PROBES: [&str; 6] = ["shift", "owner", "utf8", "past", "file", "row"];

/// The configurations a prepared frontend can be bound to, each with the
/// 1429 locked grammar profile it checks with (PLAN-1454, SD-01). The request
/// `config` is one of these identifiers — never a free token: the grammar a
/// project is read with stays an explicit, re-checkable fact.
pub const CONFIGS: &[(&str, &str)] = &[
    ("rules-v1", "aac"),
    ("rules-age-component-v1", "age-component"),
    ("rules-age-package-v1", "age-package"),
];
pub const DEFAULT_CONFIG: &str = "rules-v1";

/// The locked profile of a configuration identifier, `None` for any other.
pub fn profile_of(config: &str) -> Option<&'static str> {
    CONFIGS
        .iter()
        .find(|(id, _)| *id == config)
        .map(|(_, profile)| *profile)
}

const EXIT_OK: i32 = 0;
const EXIT_REJECTED: i32 = 2;
const EXIT_FAILED: i32 = 3;

// ---------------------------------------------------------------------------
// Escaped records
// ---------------------------------------------------------------------------

fn escape(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    for &b in bytes {
        match b {
            b'\\' => out.extend_from_slice(b"\\\\"),
            b'\n' => out.extend_from_slice(b"\\n"),
            b'\r' => out.extend_from_slice(b"\\r"),
            b'\t' => out.extend_from_slice(b"\\t"),
            _ => out.push(b),
        }
    }
    out
}

fn unescape(bytes: &[u8]) -> Result<Vec<u8>, &'static str> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'\\' {
            out.push(bytes[i]);
            i += 1;
            continue;
        }
        let next = bytes.get(i + 1).copied().ok_or("bad-escape")?;
        out.push(match next {
            b'\\' => b'\\',
            b'n' => b'\n',
            b'r' => b'\r',
            b't' => b'\t',
            _ => return Err("bad-escape"),
        });
        i += 2;
    }
    Ok(out)
}

fn push_line(out: &mut Vec<u8>, fields: &[&[u8]]) {
    for (i, f) in fields.iter().enumerate() {
        if i > 0 {
            out.push(b'\t');
        }
        out.extend(escape(f));
    }
    out.push(b'\n');
}

/// Split one record line on unescaped TABs and unescape every field.
fn record(line: &[u8]) -> Result<Vec<Vec<u8>>, &'static str> {
    let mut fields = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < line.len() {
        match line[i] {
            b'\\' => {
                if i + 1 >= line.len() {
                    return Err("bad-escape");
                }
                i += 2;
            }
            b'\t' => {
                fields.push(unescape(&line[start..i])?);
                start = i + 1;
                i += 1;
            }
            _ => i += 1,
        }
    }
    fields.push(unescape(&line[start..])?);
    Ok(fields)
}

fn text(field: &[u8]) -> Result<&str, &'static str> {
    std::str::from_utf8(field).map_err(|_| "bad-utf8")
}

/// A free token (request id, package, entry, config): printable, no separator.
fn token(field: &[u8]) -> Result<String, &'static str> {
    let s = text(field)?;
    let ok = !s.is_empty()
        && s.len() <= MAX_TOKEN_BYTES
        && s.bytes().all(|b| b.is_ascii_graphic() && b != b'\\');
    if !ok {
        return Err("bad-token");
    }
    Ok(s.to_string())
}

fn number(field: &[u8]) -> Result<i64, &'static str> {
    let s = text(field)?;
    let digits = !s.is_empty() && s.len() <= 18 && s.bytes().all(|b| b.is_ascii_digit());
    if !digits {
        return Err("bad-number");
    }
    s.parse().map_err(|_| "bad-number")
}

/// A module name is a plain file name of the snapshot: never a path.
fn file_name(field: &[u8]) -> Result<String, &'static str> {
    let s = text(field)?;
    let plain = s.len() <= MAX_NAME_BYTES
        && s.len() > 3
        && s.ends_with(".at")
        && !s.starts_with('.')
        && !s.contains("..")
        && s
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_' || b == b'-');
    if !plain {
        return Err("bad-name");
    }
    Ok(s.to_string())
}

fn is_hex64(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

// ---------------------------------------------------------------------------
// Request
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileDoc {
    pub name: String,
    pub version: i64,
    pub epoch: i64,
    pub bytes: Vec<u8>,
}

/// One checked request. `files[0]` is the entry document's inventory position
/// only by convention of the caller; `entry` names the entry document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub id: String,
    pub package: String,
    pub entry: String,
    pub config: String,
    pub frontend: String,
    pub probe: String,
    pub files: Vec<FileDoc>,
}

impl Request {
    /// The record text of this request (frame body).
    pub fn body(&self) -> Vec<u8> {
        let mut out = Vec::new();
        let version = REQUEST_VERSION.to_string();
        let count = self.files.len().to_string();
        push_line(&mut out, &[b"version", version.as_bytes()]);
        push_line(&mut out, &[b"request", self.id.as_bytes()]);
        push_line(&mut out, &[b"package", self.package.as_bytes()]);
        push_line(&mut out, &[b"entry", self.entry.as_bytes()]);
        push_line(&mut out, &[b"config", self.config.as_bytes()]);
        push_line(&mut out, &[b"frontend", self.frontend.as_bytes()]);
        if self.probe != "none" {
            push_line(&mut out, &[b"probe", self.probe.as_bytes()]);
        }
        push_line(&mut out, &[b"files", count.as_bytes()]);
        for f in &self.files {
            let version = f.version.to_string();
            let epoch = f.epoch.to_string();
            push_line(
                &mut out,
                &[b"file", f.name.as_bytes(), version.as_bytes(), epoch.as_bytes(), &f.bytes],
            );
        }
        out
    }

    /// The whole request frame as the tool reads it from stdin.
    pub fn frame(&self) -> Vec<u8> {
        let body = self.body();
        let mut out = format!("{PROTOCOL} request {}\n", body.len()).into_bytes();
        out.extend(body);
        out
    }
}

/// Parse the request body into its fields and validate every bound.
pub fn parse_request_body(body: &[u8]) -> Result<Request, String> {
    let mut version: Option<i64> = None;
    let mut single: BTreeMap<String, String> = BTreeMap::new();
    let mut count: Option<i64> = None;
    let mut files: Vec<FileDoc> = Vec::new();
    for line in body.split(|&b| b == b'\n') {
        if line.is_empty() {
            continue;
        }
        let f = record(line)?;
        if f.len() < 2 {
            return Err("bad-record".into());
        }
        let key = text(&f[0]).map_err(|_| "bad-record")?.to_string();
        match key.as_str() {
            "version" => {
                if version.replace(number(&f[1])?).is_some() {
                    return Err("duplicate-version".into());
                }
            }
            "request" | "package" | "entry" | "config" | "frontend" | "probe" => {
                if f.len() != 2 || single.insert(key.clone(), token(&f[1])?).is_some() {
                    return Err(format!("duplicate-{key}"));
                }
            }
            "files" => {
                if f.len() != 2 || count.replace(number(&f[1])?).is_some() {
                    return Err("bad-file-count".into());
                }
            }
            "file" => {
                if f.len() != 5 {
                    return Err("bad-file-record".into());
                }
                files.push(FileDoc {
                    name: file_name(&f[1])?,
                    version: number(&f[2])?,
                    epoch: number(&f[3])?,
                    bytes: f[4].clone(),
                });
            }
            _ => return Err("unknown-field".into()),
        }
    }
    if version != Some(REQUEST_VERSION) {
        return Err("bad-request-version".into());
    }
    let files_count = count.ok_or("missing-files")?;
    if files_count < 1 || files_count > MAX_FILES as i64 || files_count != files.len() as i64 {
        return Err("bad-file-count".into());
    }
    let need = |name: &str| -> Result<String, String> {
        single
            .get(name)
            .cloned()
            .ok_or_else(|| format!("missing-{name}"))
    };
    let req = Request {
        id: need("request")?,
        package: need("package")?,
        entry: need("entry")?,
        config: need("config")?,
        frontend: need("frontend")?,
        probe: single.get("probe").cloned().unwrap_or_else(|| "none".into()),
        files,
    };
    if !is_hex64(&req.frontend) {
        return Err("bad-frontend".into());
    }
    let mut names = BTreeSet::new();
    let mut total = 0usize;
    for f in &req.files {
        if !names.insert(f.name.as_str()) {
            return Err("duplicate-file".into());
        }
        if f.version < 1 {
            return Err("bad-version-number".into());
        }
        if f.epoch < 1 {
            return Err("bad-epoch".into());
        }
        if f.bytes.len() > MAX_FILE_BYTES {
            return Err("file-too-large".into());
        }
        total += f.bytes.len();
    }
    if total > MAX_TOTAL_BYTES {
        return Err("too-large".into());
    }
    file_name(req.entry.as_bytes())?;
    if !names.contains(req.entry.as_str()) {
        return Err("missing-entry".into());
    }
    if req.probe != "none" && !PROBES.contains(&req.probe.as_str()) {
        return Err("bad-probe".into());
    }
    Ok(req)
}

/// Read one request frame: the header line, exactly n body bytes, nothing else.
fn read_request(input: &mut dyn Read) -> Result<Request, String> {
    let mut header = Vec::new();
    loop {
        let mut one = [0u8; 1];
        let n = input.read(&mut one).map_err(|_| "read")?;
        if n == 0 || one[0] == b'\n' {
            break;
        }
        header.push(one[0]);
        if header.len() > 64 {
            return Err("bad-frame".into());
        }
    }
    let header = text(&header).map_err(|_| "bad-frame")?;
    let mut parts = header.split(' ');
    let magic = parts.next().unwrap_or("");
    let kind = parts.next().unwrap_or("");
    let len = parts.next().unwrap_or("");
    let digits = !len.is_empty() && len.bytes().all(|b| b.is_ascii_digit());
    if magic != PROTOCOL || kind != "request" || parts.next().is_some() || !digits {
        return Err("bad-frame".into());
    }
    let len: usize = len.parse().unwrap_or(usize::MAX);
    if len > MAX_FRAME_BYTES {
        return Err("frame-too-large".into());
    }
    let mut body = vec![0u8; len];
    input.read_exact(&mut body).map_err(|_| "frame-truncated")?;
    let mut rest = [0u8; 1];
    if input.read(&mut rest).map_err(|_| "read")? != 0 {
        return Err("trailing-bytes".into());
    }
    parse_request_body(&body)
}

// ---------------------------------------------------------------------------
// The generated frontend: closure, prepare, load
// ---------------------------------------------------------------------------

const SOURCE_CATALOG: &str = include_str!("../../../aac/source/source_catalog.at");
const SOURCE_POSITION: &str = include_str!("../../../aac/source/source_position.at");
const SEMANTIC_TREE: &str = include_str!("../../../aac/semantics/semantic_tree.at");
const CHECKED_EVENT: &str = include_str!("../../../aac/hir/checked_event.at");
const PROJECT_DIAGNOSTICS: &str = include_str!("../../../aac/source/project_diagnostics.at");
const CHECK_RESPONSE: &str = include_str!("../../../aac/source/check_response.at");
const CHECK_DRIVER: &str = include_str!("../../../aac/driver/project_check.at");

/// The bind/type-check modules the 1431 project closure rides on, plus the
/// shared event gate the check depth of PLAN-1454 calls.
const CORE_DEPS: &[(&str, &str)] = &[
    ("atom_data.at", include_str!("../../../aac/support/atom_data.at")),
    ("core_index.at", include_str!("../../../aac/support/core_index.at")),
    ("digest.at", include_str!("../../../aac/support/digest.at")),
    ("binding.at", include_str!("../../../aac/semantics/binding.at")),
    ("choices.at", include_str!("../../../aac/semantics/choices.at")),
    ("float_literal.at", include_str!("../../../aac/semantics/float_literal.at")),
    ("foreign_contract.at", include_str!("../../../aac/semantics/foreign_contract.at")),
    ("foreign_json.at", include_str!("../../../aac/semantics/foreign_json.at")),
    ("initializers.at", include_str!("../../../aac/semantics/initializers.at")),
    ("nominal_layout.at", include_str!("../../../aac/semantics/nominal_layout.at")),
    ("numeric_literal.at", include_str!("../../../aac/semantics/numeric_literal.at")),
    ("patterns.at", include_str!("../../../aac/semantics/patterns.at")),
    ("specs.at", include_str!("../../../aac/semantics/specs.at")),
    ("typecheck.at", include_str!("../../../aac/semantics/typecheck.at")),
    ("types.at", include_str!("../../../aac/semantics/types.at")),
    ("core_atom_bound.at", include_str!("../../../aac/hir/core_atom_bound.at")),
    ("core_globals.at", include_str!("../../../aac/hir/core_globals.at")),
    ("core_hir.at", include_str!("../../../aac/hir/core_hir.at")),
    ("core_ops.at", include_str!("../../../aac/hir/core_ops.at")),
    ("core_records.at", include_str!("../../../aac/hir/core_records.at")),
    ("base_abc.at", include_str!("../../../aac/mir/base_abc.at")),
    ("base_ir.at", include_str!("../../../aac/mir/base_ir.at")),
    ("lower_base.at", include_str!("../../../aac/mir/lower_base.at")),
    ("verify_base.at", include_str!("../../../aac/mir/verify_base.at")),
    ("domains.at", include_str!("../../../aac/semantics/domains/domains.at")),
];

fn app_refs(src: &str) -> Vec<String> {
    let mut out = Vec::new();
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
    out
}

fn std_refs(src: &str, out: &mut Vec<String>) {
    for line in src.lines() {
        if let Some(rest) = line.trim().strip_prefix("use std.") {
            if let Some(id) = rest.split('.').next() {
                let id = id.trim();
                if !id.is_empty() {
                    out.push(id.to_string());
                }
            }
        }
    }
}

/// Drop app modules the entry does not transitively `use` (the same trimming
/// as the 1428/1431 test closures; no oracle changes).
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
            queue.extend(app_refs(src));
        }
    }
    by_id
        .into_values()
        .filter(|(name, _)| keep.contains(name.strip_suffix(".at").unwrap_or(name)))
        .collect()
}

fn retain_reachable_std_inputs(
    std_inputs: Vec<PackageModuleInput>,
    app_files: &[(String, String)],
) -> Vec<PackageModuleInput> {
    let mut by_id: BTreeMap<String, PackageModuleInput> = BTreeMap::new();
    for inp in std_inputs {
        by_id.insert(inp.id.clone(), inp);
    }
    let mut queue = Vec::new();
    for (_, src) in app_files {
        std_refs(src, &mut queue);
    }
    let mut keep = BTreeSet::new();
    while let Some(id) = queue.pop() {
        if !keep.insert(id.clone()) {
            continue;
        }
        if let Some(inp) = by_id.get(&id) {
            std_refs(&inp.source, &mut queue);
        }
    }
    by_id
        .into_iter()
        .filter(|(id, _)| keep.contains(id))
        .map(|(_, inp)| inp)
        .collect()
}

/// The app modules of the check closure after reachability trimming: the
/// 1431 project closure plus the check response and the driver entry.
fn closure_sources(config: &str) -> Vec<(String, String)> {
    let profile = profile_of(config).unwrap_or_else(|| panic!("unknown config `{config}`"));
    let files = fixture_profile_files(profile).expect("locked fixture bundle");
    let (_bundle, mut mods) =
        assemble_profile_files(profile, &files).expect("assemble the locked profile");
    mods.push((
        "paged_file.at".to_string(),
        ace_aac_syntax_conformance::PAGED_FILE_SOURCE.to_string(),
    ));
    mods.push(("source_catalog.at".into(), SOURCE_CATALOG.to_string()));
    mods.push(("source_position.at".into(), SOURCE_POSITION.to_string()));
    mods.push(("semantic_tree.at".into(), SEMANTIC_TREE.to_string()));
    for (name, src) in CORE_DEPS {
        mods.push(((*name).to_string(), (*src).to_string()));
    }
    mods.push((
        "platform_data.at".to_string(),
        ace_aac_syntax_conformance::platform_signatures_source(),
    ));
    mods.push((
        "hir_schema_data.at".to_string(),
        ace_aac_syntax_conformance::hir_schema_source(),
    ));
    mods.push(("checked_event.at".into(), CHECKED_EVENT.to_string()));
    mods.push(("project_diagnostics.at".into(), PROJECT_DIAGNOSTICS.to_string()));
    mods.push(("check_response.at".into(), CHECK_RESPONSE.to_string()));
    mods.push(("main.at".into(), CHECK_DRIVER.to_string()));
    retain_reachable_app_files(mods)
}

/// blake3 identity of the check closure sources this binary embeds: every
/// module name, length and content, in name order.
pub fn sources_identity(config: &str) -> String {
    let mut mods = closure_sources(config);
    mods.sort_by(|a, b| a.0.cmp(&b.0));
    let mut frame = String::from("m4pc/sources/1|");
    for (name, src) in &mods {
        frame.push_str(&format!(
            "{name}:{}:{}|",
            src.len(),
            blake3::hash(src.as_bytes()).to_hex()
        ));
    }
    blake3::hash(frame.as_bytes()).to_hex().to_string()
}

/// The `config` line of a manifest; a manifest without one was prepared
/// before configurations existed and is the original `rules-v1`.
fn manifest_config(manifest: &str) -> String {
    manifest
        .lines()
        .filter_map(|l| l.split_once('\t'))
        .find(|(k, _)| *k == "config")
        .map(|(_, v)| v.to_string())
        .unwrap_or_else(|| DEFAULT_CONFIG.to_string())
}

fn frontend_identity(manifest: &str) -> String {
    blake3::hash(format!("m4pc/frontend/1|{manifest}").as_bytes())
        .to_hex()
        .to_string()
}

/// Build the generated frontend once and write it to a NEW directory:
/// `units.bin`, `MANIFEST` and `IDENTITY`. Returns the identity.
pub fn prepare(out: &Path, config: &str) -> Result<String, String> {
    if profile_of(config).is_none() {
        return Err(format!("config-unknown {config}"));
    }
    let mods = closure_sources(config);
    let (raw_std, needs_in) =
        ace_source_query::modules::packages::assemble_auto_package_stdlib_inputs(&mods);
    let mut inputs = retain_reachable_std_inputs(raw_std, &mods);
    for (name, source) in &mods {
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
            ace_aac_syntax_conformance::BUDGET,
            Some(&ctx),
            |_| Ok(()),
        )
        .map_err(|ds| {
            format!(
                "compile: {} {} {}",
                ds[0].module, ds[0].diagnostic.code, ds[0].diagnostic.message
            )
        })?;
    let init_names: Vec<String> = product
        .bound
        .module_init_order
        .iter()
        .filter_map(|k| product.bound.module_init_fns.get(k).cloned())
        .collect();
    let mut mir = ace_lowering::lower_checked_ac_auto_package_with_init(
        &product.compiled.checked,
        "d_main",
        1,
        &init_names,
    )
    .map_err(|e| format!("lower: {e:?}"))?;
    if !mir.capabilities.iter().any(|c| c == RUNTIME_TEXT_CAPABILITY) {
        mir.capabilities.push(RUNTIME_TEXT_CAPABILITY.to_string());
    }
    let units = ace_av::cache::split_units(&mir).map_err(|e| format!("split: {e}"))?;
    // Every unit's bytes, concatenated in link order.
    let mut bin = Vec::new();
    let mut table = String::new();
    for unit in units.iter() {
        let verified = verify_mir(unit).map_err(|e| format!("verify_mir: {e:?}"))?;
        let abc = encode_abc(verified.module()).map_err(|e| format!("encode_abc: {e:?}"))?;
        let bytes = abc.to_flat();
        // owner schema and module: the verifier binds every unit to its own
        let owner = &verified.module().owner;
        table.push_str(&format!(
            "unit\t{}\t{}\t{}\t{}\n",
            bin.len(),
            bytes.len(),
            owner.schema,
            owner.module
        ));
        bin.extend_from_slice(&bytes);
    }
    std::fs::create_dir(out).map_err(|e| format!("create {}: {e}", out.display()))?;
    let mut manifest = String::from("m4pc-frontend/1\n");
    manifest.push_str("sources\t");
    manifest.push_str(&sources_identity(config));
    manifest.push_str(&format!("\nconfig\t{config}\n"));
    manifest.push_str("entry\td_main\n");
    manifest.push_str(&format!(
        "bin\t{}\t{}\n",
        bin.len(),
        blake3::hash(&bin).to_hex()
    ));
    manifest.push_str(&table);
    let identity = frontend_identity(&manifest);
    std::fs::write(out.join("units.bin"), &bin).map_err(|e| e.to_string())?;
    std::fs::write(out.join("MANIFEST"), &manifest).map_err(|e| e.to_string())?;
    std::fs::write(out.join("IDENTITY"), format!("{identity}\n")).map_err(|e| e.to_string())?;
    Ok(identity)
}

/// A prepared generated frontend, loaded and linked.
pub struct Frontend {
    pub identity: String,
    /// The configuration this package is bound to (`config` in its manifest).
    pub config: String,
    pub sources: String,
    snapshot: Arc<ProgramSnapshot>,
}

impl Frontend {
    /// Load a prepared frontend directory. The directory identity, the unit
    /// bytes and the sources this binary embeds are re-verified; a damaged
    /// package is refused by name.
    /// The manifest and directory identity of a prepared frontend, without
    /// loading its units (enough to judge a request's named package).
    fn manifest_of(dir: &Path) -> Result<(String, String, String), String> {
        let manifest =
            std::fs::read_to_string(dir.join("MANIFEST")).map_err(|_| "frontend-missing")?;
        let identity = std::fs::read_to_string(dir.join("IDENTITY"))
            .map_err(|_| "frontend-missing")?
            .trim()
            .to_string();
        if !is_hex64(&identity) || frontend_identity(&manifest) != identity {
            return Err("frontend-corrupt".into());
        }
        let config = manifest_config(&manifest);
        if profile_of(&config).is_none() {
            return Err("frontend-corrupt".into());
        }
        Ok((manifest, identity, config))
    }

    pub fn load(dir: &Path) -> Result<Frontend, String> {
        let (manifest, identity, _config) = Self::manifest_of(dir)?;
        let mut sources = String::new();
        let mut bin_len = 0usize;
        let mut bin_digest = String::new();
        let mut units: Vec<(usize, usize, String, String)> = Vec::new();
        for line in manifest.lines().skip(1) {
            let f: Vec<&str> = line.split('\t').collect();
            match f.first().copied() {
                Some("sources") if f.len() == 2 => sources = f[1].to_string(),
                Some("bin") if f.len() == 3 => {
                    bin_len = f[1].parse().map_err(|_| "frontend-corrupt")?;
                    bin_digest = f[2].to_string();
                }
                Some("unit") if f.len() == 5 => {
                    let offset = f[1].parse().map_err(|_| "frontend-corrupt")?;
                    let len = f[2].parse().map_err(|_| "frontend-corrupt")?;
                    units.push((
                        offset,
                        len,
                        f[3].to_string(),
                        f[4].to_string(),
                    ));
                }
                _ => {}
            }
        }
        if units.is_empty() || !is_hex64(&sources) || !is_hex64(&bin_digest) {
            return Err("frontend-corrupt".into());
        }
        let bin = std::fs::read(dir.join("units.bin")).map_err(|_| "frontend-missing")?;
        if bin.len() != bin_len || blake3::hash(&bin).to_hex().as_str() != bin_digest.as_str() {
            return Err("frontend-corrupt".into());
        }
        // every unit is decoded, verified and admitted on its own; the work
        // is split over the available cores and the link order is kept
        let admit = |(offset, len, schema, module): &(usize, usize, String, String)| {
            let bytes = bin
                .get(*offset..*offset + *len)
                .ok_or("frontend-corrupt")?;
            let decoded = decode_abc(bytes).map_err(|_| "frontend-corrupt")?;
            let owner = OwnerScope {
                schema: schema.clone(),
                module: module.clone(),
            };
            let loaded = verify_abc(decoded, &owner).map_err(|_| "frontend-corrupt")?;
            ace_av_core::function_code::FunctionCode::admit_unit(loaded, 1)
                .map(Arc::new)
                .map_err(|_| "frontend-corrupt".to_string())
        };
        let workers = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1)
            .min(units.len())
            .max(1);
        let chunks = units.chunks(units.len().div_ceil(workers));
        let codes: Vec<Arc<ace_av_core::function_code::FunctionCode>> =
            std::thread::scope(|scope| -> Result<_, String> {
                let handles: Vec<_> = chunks
                    .map(|chunk| scope.spawn(move || chunk.iter().map(admit).collect::<Vec<_>>()))
                    .collect();
                let mut codes = Vec::with_capacity(units.len());
                for handle in handles {
                    for code in handle.join().expect("unit worker panicked") {
                        codes.push(code?);
                    }
                }
                Ok(codes)
            })?;
        let snapshot =
            ProgramSnapshot::link(codes, "d_main", 1).map_err(|_| "frontend-corrupt")?;
        Ok(Frontend {
            identity,
            config: manifest_config(&manifest),
            sources,
            snapshot: std::sync::Arc::new(snapshot),
        })
    }

    /// Run the check driver over the snapshot directory of ONE request and
    /// return the Auto payload text.
    fn run(&self, req: &Request, dir: &Path, out: &Path) -> Result<String, String> {
        let grants: Vec<String> = PLATFORM_CAPS.iter().map(|s| (*s).to_string()).collect();
        let limits = ace_av_core::ExecLimits {
            max_steps: 2_000_000_000,
            wall: std::time::Duration::from_secs(30),
            max_slot_bytes: 512 * 1024 * 1024,
            ..ace_av_core::ExecLimits::default()
        };
        let names = req
            .files
            .iter()
            .map(|f| f.name.as_str())
            .collect::<Vec<_>>();
        let versions = req
            .files
            .iter()
            .map(|f| f.version.to_string())
            .collect::<Vec<_>>()
            .join(",");
        let epochs = req
            .files
            .iter()
            .map(|f| f.epoch.to_string())
            .collect::<Vec<_>>()
            .join(",");
        let env: [(&str, String); 12] = [
            ("AAC1440_DIR", dir.to_string_lossy().into_owned()),
            ("AAC1440_OUT", out.to_string_lossy().into_owned()),
            ("AAC1440_PACKAGE", req.package.clone()),
            ("AAC1440_INVENTORY", names.join("\n")),
            ("AAC1440_VERSIONS", versions),
            ("AAC1440_EPOCHS", epochs),
            ("AAC1440_REQUEST", req.id.clone()),
            ("AAC1440_CONFIG", req.config.clone()),
            ("AAC1440_FRONTEND", req.frontend.clone()),
            ("AAC1440_ENTRY", req.entry.clone()),
            ("AAC1440_PROBE", req.probe.clone()),
            (
                "AAC1440_PROFILE",
                profile_of(&self.config).unwrap_or("aac").to_string(),
            ),
        ];
        #[cfg(windows)]
        let env = env
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value))
            .collect();
        #[cfg(windows)]
        let _env = ace_aac_syntax_conformance::windows_driver_env::scoped_environment(&env)?;
        #[cfg(windows)]
        let mut backend = Win32PlatformIo::default();
        #[cfg(not(windows))]
        let mut backend = LinuxPlatformIo::default();
        #[cfg(not(windows))]
        for (key, value) in &env {
            backend
                .env_overrides
                .insert(key.as_bytes().to_vec(), Some(value.as_bytes().to_vec()));
        }
        let (outcome, _trace, _summary) = ace_av_core::av::execute_program_platform(
            &self.snapshot,
            &limits,
            &ace_av_core::CancelFlag::default(),
            &grants,
            None,
            &mut backend,
        )
        .map_err(|e| format!("av-admission {}", e.code))?;
        let code = match outcome {
            ExecOutcome::Success { value: Value::I32(v), .. } => v,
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
        std::fs::read_to_string(out).map_err(|_| "payload-missing".into())
    }
}

const PLATFORM_CAPS: &[&str] = &[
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

// ---------------------------------------------------------------------------
// Response frame
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Ok,
    Failed,
    Rejected,
}

impl Status {
    pub fn name(self) -> &'static str {
        match self {
            Status::Ok => "ok",
            Status::Failed => "failed",
            Status::Rejected => "rejected",
        }
    }

    pub fn exit(self) -> i32 {
        match self {
            Status::Ok => EXIT_OK,
            Status::Rejected => EXIT_REJECTED,
            Status::Failed => EXIT_FAILED,
        }
    }

    fn parse(s: &str) -> Option<Status> {
        match s {
            "ok" => Some(Status::Ok),
            "failed" => Some(Status::Failed),
            "rejected" => Some(Status::Rejected),
            _ => None,
        }
    }
}

/// The response frame: header, payload, trailer.
pub fn frame(status: Status, code: &str, payload: &[u8]) -> Vec<u8> {
    let digest = blake3::hash(payload).to_hex().to_string();
    let mut out = format!(
        "{PROTOCOL} {} {code} {} {digest}\n",
        status.name(),
        payload.len()
    )
    .into_bytes();
    out.extend_from_slice(payload);
    out.extend_from_slice(format!("{PROTOCOL} end {}\n", &digest[..16]).as_bytes());
    out
}

// ---------------------------------------------------------------------------
// `check`: one request, one private snapshot, one frame
// ---------------------------------------------------------------------------

/// Check the Auto payload against the request it answers, then append the host
/// records. Returns the response code (`publish` / `diagnostics`).
fn admit_payload(
    req: &Request,
    frontend: &Frontend,
    auto: &str,
    elapsed_ms: u128,
) -> Result<(String, Vec<u8>), String> {
    let mut lines = auto.lines();
    if lines.next() != Some("M4PC-AUTO/1") {
        return Err("payload-magic".into());
    }
    let mut single: BTreeMap<String, String> = BTreeMap::new();
    let mut affects = 0usize;
    let mut declared_diags = 0usize;
    let mut diags = 0usize;
    let mut affect_index = 0i64;
    for line in lines {
        if line.is_empty() {
            continue;
        }
        let f = record(line.as_bytes())?;
        let key = text(&f[0]).map_err(|_| "payload-record")?.to_string();
        match key.as_str() {
            "request" | "package" | "entry" | "config" | "frontend" | "documents" | "snapshot"
            | "status" | "outcome" => {
                let value = text(f.get(1).ok_or("payload-record")?)
                    .map_err(|_| "payload-record")?
                    .to_string();
                if f.len() != 2 || single.insert(key.clone(), value).is_some() {
                    return Err("payload-record".into());
                }
            }
            "files" => {
                let count = number(f.get(1).ok_or("payload-record")?)?;
                if f.len() != 2 || single.insert(key.clone(), String::new()).is_some() || count != req.files.len() as i64 {
                    return Err("payload-files".into());
                }
            }
            "diagnostics" => {
                if f.len() != 2 || single.insert(key.clone(), String::new()).is_some() {
                    return Err("payload-record".into());
                }
                declared_diags = number(f.get(1).ok_or("payload-record")?)? as usize;
            }
            "affect" => {
                let want = req.files.get(affects).ok_or("payload-affect")?;
                let index = number(f.get(1).ok_or("payload-record")?)?;
                let name = text(f.get(2).ok_or("payload-record")?).map_err(|_| "payload-record")?;
                if f.len() != 5
                    || index != affect_index
                    || name != want.name
                    || number(&f[3])? != want.version
                    || number(&f[4])? != want.epoch
                {
                    return Err("payload-affect".into());
                }
                affects += 1;
                affect_index += 1;
            }
            "diag" if f.len() == 10 => diags += 1,
            "unloc" if f.len() == 6 => diags += 1,
            _ => return Err("payload-record".into()),
        }
    }
    let get = |name: &str| single.get(name).map(String::as_str).ok_or("payload-missing");
    let same = |name: &str, want: &str| {
        if get(name)? == want {
            Ok(())
        } else {
            Err(format!("payload-{name}"))
        }
    };
    same("request", &req.id)?;
    same("package", &req.package)?;
    same("entry", &req.entry)?;
    same("config", &req.config)?;
    same("frontend", &frontend.identity)?;
    for name in ["documents", "snapshot"] {
        if !is_hex64(get(name)?) {
            return Err(format!("payload-{name}"));
        }
    }
    let status = get("status")?;
    if status == "failed" {
        return Err(format!("check-failed {}", get("outcome").unwrap_or("-")));
    }
    let code = match status {
        "publish" => "publish",
        "diagnostics" => "diagnostics",
        _ => return Err("payload-status".into()),
    };
    if get("outcome")?.is_empty() {
        return Err("payload-outcome".into());
    }
    if affects != req.files.len() {
        return Err("payload-files".into());
    }
    if diags != declared_diags {
        return Err("payload-count".into());
    }
    if (code == "publish") != (diags == 0) {
        return Err("payload-status".into());
    }
    let mut payload = auto.as_bytes().to_vec();
    let host = format!(
        "tool-sources\t{}\nfrontend\t{}\nelapsed-ms\t{elapsed_ms}\nsnapshot-dir\tremoved\n",
        frontend.sources, frontend.identity
    );
    payload.extend_from_slice(host.as_bytes());
    Ok((code.to_string(), payload))
}

/// Remove the snapshot directory when the check ends, on every path.
struct Snapshot(PathBuf);

impl Drop for Snapshot {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

static SNAPSHOTS: AtomicU64 = AtomicU64::new(0);

fn default_snap_root() -> PathBuf {
    std::env::var_os("AUTO_PLAN_ARTIFACTS")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
}

/// Run one check: read the request, materialize the snapshot, run the
/// generated frontend, write ONE response frame. Returns the exit code.
pub fn check(
    frontend_dir: &Path,
    snap_root: Option<&Path>,
    input: &mut dyn Read,
    out: &mut dyn Write,
    log: &mut dyn Write,
) -> i32 {
    let started = Instant::now();
    let (_manifest, identity, frontend_config) = match Frontend::manifest_of(frontend_dir) {
        Ok(m) => m,
        Err(code) => return write_frame(out, log, Status::Failed, &code, b""),
    };
    let req = match read_request(input) {
        Ok(r) => r,
        Err(code) => return write_frame(out, log, Status::Rejected, &code, b""),
    };
    // The configuration is a known identifier, and it is the one this
    // frontend was prepared for. A component project read by the wrong
    // grammar yields misplaced syntax rows or runs into the execution wall,
    // so the mismatch is refused by name here — nothing is loaded,
    // materialized or run.
    if profile_of(&req.config).is_none() {
        return write_frame(out, log, Status::Rejected, "config-unknown", b"");
    }
    if req.config != frontend_config {
        return write_frame(out, log, Status::Rejected, "config-mismatch", b"");
    }
    // The request names the package it expects; an unknown one is refused
    // before anything is loaded or materialized.
    if req.frontend != identity {
        return write_frame(out, log, Status::Rejected, "frontend-unknown", b"");
    }
    let loaded = Instant::now();
    let frontend = match Frontend::load(frontend_dir) {
        Ok(f) => f,
        Err(code) => return write_frame(out, log, Status::Failed, &code, b""),
    };
    // The prepared package must be built from the sources this tool embeds.
    if frontend.sources != sources_identity(&frontend.config) {
        return write_frame(out, log, Status::Failed, "frontend-stale", b"");
    }
    let verified = Instant::now();
    let root = snap_root.unwrap_or(&default_snap_root()).to_path_buf();
    let dir = root.join(format!(
        "m4pc-{}-{}",
        std::process::id(),
        SNAPSHOTS.fetch_add(1, Ordering::Relaxed)
    ));
    if std::fs::create_dir_all(&root).is_err() || std::fs::create_dir(&dir).is_err() {
        return write_frame(out, log, Status::Failed, "snapshot-dir", b"");
    }
    let snapshot = Snapshot(dir.clone());
    for f in &req.files {
        if std::fs::write(dir.join(&f.name), &f.bytes).is_err() {
            return write_frame(out, log, Status::Failed, "snapshot-write", b"");
        }
    }
    let started_run = Instant::now();
    let auto = match frontend.run(&req, &dir, &dir.join("payload.out")) {
        Ok(auto) => auto,
        Err(code) => {
            let failure = format!("failure\t{code}\n");
            return write_frame(out, log, Status::Failed, "check-error", failure.as_bytes());
        }
    };
    drop(snapshot);
    let _ = writeln!(
        log,
        "m4-project-check: read {} ms, load {} ms, sources {} ms, run {} ms, total {} ms",
        (loaded - started).as_millis(),
        (verified - loaded).as_millis(),
        (started_run - verified).as_millis(),
        started.elapsed().as_millis() - (started_run - started).as_millis(),
        started.elapsed().as_millis()
    );
    let elapsed_ms = started.elapsed().as_millis();
    match admit_payload(&req, &frontend, &auto, elapsed_ms) {
        Ok((code, payload)) => write_frame(out, log, Status::Ok, &code, &payload),
        Err(code) => {
            // the code is one word; the detail and the Auto payload ride along
            let name = code.split(' ').next().unwrap_or("payload").to_string();
            let mut payload = format!("failure\t{code}\n").into_bytes();
            payload.extend_from_slice(auto.as_bytes());
            write_frame(out, log, Status::Failed, &name, &payload)
        }
    }
}

/// Write ONE response frame and its log line; returns the exit code.
fn write_frame(
    out: &mut dyn Write,
    log: &mut dyn Write,
    status: Status,
    code: &str,
    payload: &[u8],
) -> i32 {
    let _ = out.write_all(&frame(status, code, payload));
    let _ = out.flush();
    let _ = writeln!(log, "m4-project-check: {} {code}", status.name());
    status.exit()
}

fn usage() -> i32 {
    eprintln!("usage: m4-project-check prepare --out <new-directory> [--config <id>]");
    eprintln!("       m4-project-check check --frontend <directory> [--snap-root <directory>]");
    1
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |name: &str| -> Option<PathBuf> {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .map(PathBuf::from)
    };
    let code = match args.first().map(String::as_str) {
        Some("prepare")
            if (args.len() == 3 || (args.len() == 5 && args[3] == "--config"))
                && args[1] == "--out" =>
        {
            let out = PathBuf::from(&args[2]);
            let config = args.get(4).map(String::as_str).unwrap_or(DEFAULT_CONFIG);
            if profile_of(config).is_none() {
                eprintln!("m4-project-check: config-unknown {config}");
                EXIT_FAILED
            } else if out.exists() {
                eprintln!("m4-project-check: {} already exists", out.display());
                EXIT_FAILED
            } else {
                match prepare(&out, config) {
                    Ok(identity) => {
                        println!("{identity}");
                        EXIT_OK
                    }
                    Err(e) => {
                        eprintln!("m4-project-check: {e}");
                        EXIT_FAILED
                    }
                }
            }
        }
        Some("check")
            if flag("--frontend").is_some()
                && args.len() % 2 == 1
                && args[1..].chunks(2).all(|p| p[0] == "--frontend" || p[0] == "--snap-root") =>
        {
            let frontend = flag("--frontend").expect("checked above");
            check(
                &frontend,
                flag("--snap-root").as_deref(),
                &mut std::io::stdin().lock(),
                &mut std::io::stdout().lock(),
                &mut std::io::stderr().lock(),
            )
        }
        _ => usage(),
    };
    std::process::exit(code);
}

// ---------------------------------------------------------------------------
// The receiving end: publish or clear valid versions only
// ---------------------------------------------------------------------------

/// One open document of the receiver's state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Doc {
    pub name: String,
    pub version: i64,
    pub epoch: i64,
}

pub fn doc(name: &str, version: i64, epoch: i64) -> Doc {
    Doc {
        name: name.to_string(),
        version,
        epoch,
    }
}

/// A located diagnostic: its own file's half-open byte range.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Located {
    pub file: String,
    pub stage: String,
    pub code: String,
    pub start: i64,
    pub end: i64,
    pub class: i64,
    /// The enclosing top-level declaration: kind and file-relative range.
    pub decl: Option<(String, i64, i64)>,
    pub slice: String,
}

/// A diagnostic that keeps its stage and code and names why it has no place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unlocated {
    pub file: String,
    pub stage: String,
    pub code: String,
    pub reason: String,
}

/// The decoded payload of one `ok` frame.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Payload {
    pub id: String,
    pub config: String,
    pub frontend: String,
    pub status: String,
    pub outcome: String,
    pub snapshot: String,
    /// Every document the result covers, in request order.
    pub affects: Vec<Doc>,
    pub located: Vec<Located>,
    pub unlocated: Vec<Unlocated>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transport {
    /// The exit code disagrees with the frame, or the process was killed.
    Exit,
    NoHeader,
    BadHeader,
    Truncated,
    DigestMismatch,
    BadTrailer,
    Unreadable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Admission {
    /// Applied: every affected document got its count (0 = cleared).
    Applied,
    StaleEntry,
    DocumentsChanged,
    ConfigChanged,
    FrontendChanged,
    Cancelled,
    Transport(Transport),
    /// The tool answered, but not with a usable check result.
    Failed(String),
}

fn range(field: &[u8]) -> Result<(i64, i64), ()> {
    let s = std::str::from_utf8(field).map_err(|_| ())?;
    let (a, b) = s.split_once("..").ok_or(())?;
    Ok((a.parse().map_err(|_| ())?, b.parse().map_err(|_| ())?))
}

fn decode_payload(body: &[u8]) -> Result<Payload, ()> {
    let mut p = Payload::default();
    for line in body.split(|&b| b == b'\n') {
        if line.is_empty() {
            continue;
        }
        let f = record(line).map_err(|_| ())?;
        let text = |i: usize| -> Result<String, ()> {
            std::str::from_utf8(f.get(i).ok_or(())?)
                .map(String::from)
                .map_err(|_| ())
        };
        let num = |i: usize| number(f.get(i).ok_or(())?).map_err(|_| ());
        match text(0)?.as_str() {
            "request" => p.id = text(1)?,
            "config" => p.config = text(1)?,
            "frontend" => p.frontend = text(1)?,
            "status" => p.status = text(1)?,
            "outcome" => p.outcome = text(1)?,
            "snapshot" => p.snapshot = text(1)?,
            "affect" if f.len() == 5 => p.affects.push(doc(&text(2)?, num(3)?, num(4)?)),
            // diag <i> <stage> <code> <file> <start>..<end> <class> <decl-kind> <decl-range> <slice>
            "diag" if f.len() == 10 => {
                let (start, end) = range(&f[5])?;
                let decl = match (text(7)?.as_str(), text(8)?.as_str()) {
                    ("-", "-..-") => None,
                    (kind, r) => {
                        let (ds, de) = range(r.as_bytes())?;
                        Some((kind.to_string(), ds, de))
                    }
                };
                p.located.push(Located {
                    file: text(4)?,
                    stage: text(2)?,
                    code: text(3)?,
                    start,
                    end,
                    class: num(6)?,
                    decl,
                    slice: text(9)?,
                });
            }
            "unloc" if f.len() == 6 => p.unlocated.push(Unlocated {
                file: text(5)?,
                stage: text(2)?,
                code: text(3)?,
                reason: text(4)?,
            }),
            // `documents`, `files`, `diagnostics`, `outcome` and the host records
            _ => {}
        }
    }
    if p.id.is_empty() || p.affects.is_empty() {
        return Err(());
    }
    Ok(p)
}

/// Decode one response frame: header, exactly n payload bytes with the
/// announced digest, the trailer, and nothing after it.
pub fn decode_frame(stdout: &[u8]) -> Result<(Status, String, Option<Payload>), Transport> {
    let nl = stdout.iter().take(256).position(|&b| b == b'\n').ok_or(Transport::NoHeader)?;
    let header = std::str::from_utf8(&stdout[..nl]).map_err(|_| Transport::BadHeader)?;
    let f: Vec<&str> = header.split(' ').collect();
    if f.len() != 5 || f[0] != PROTOCOL || !is_hex64(f[4]) {
        return Err(Transport::BadHeader);
    }
    let status = Status::parse(f[1]).ok_or(Transport::BadHeader)?;
    let len: usize = f[3].parse().map_err(|_| Transport::BadHeader)?;
    let end = nl + 1 + len;
    let body = stdout.get(nl + 1..end).ok_or(Transport::Truncated)?;
    if blake3::hash(body).to_hex().as_str() != f[4] {
        return Err(Transport::DigestMismatch);
    }
    let trailer = format!("{PROTOCOL} end {}\n", &f[4][..16]);
    if stdout[end..] != trailer.as_bytes()[..] {
        return Err(Transport::BadTrailer);
    }
    if status != Status::Ok {
        return Ok((status, f[2].to_string(), None));
    }
    let payload = decode_payload(body).map_err(|_| Transport::Unreadable)?;
    Ok((status, f[2].to_string(), Some(payload)))
}

/// The receiving end of one editor: its open documents, the entry document,
/// the configuration, the generated package, and what was last published.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Receiver {
    /// The whole open-document set.
    pub docs: Vec<Doc>,
    pub entry: String,
    pub config: String,
    pub frontend: String,
    /// One row per document that ever received a publication:
    /// (document, the version the count was computed for, count).
    pub published: Vec<(String, i64, usize)>,
}

impl Receiver {
    pub fn new(docs: Vec<Doc>, entry: &str, config: &str, frontend: &str) -> Self {
        Receiver {
            docs,
            entry: entry.to_string(),
            config: config.to_string(),
            frontend: frontend.to_string(),
            published: Vec::new(),
        }
    }

    /// The count last published for `name` (0 = none or cleared).
    pub fn count(&self, name: &str) -> usize {
        self.published
            .iter()
            .find(|(d, _, _)| d == name)
            .map(|(_, _, c)| *c)
            .unwrap_or(0)
    }

    /// The version the published count of `name` was computed for.
    pub fn version_of(&self, name: &str) -> i64 {
        self.published
            .iter()
            .find(|(d, _, _)| d == name)
            .map(|(_, v, _)| *v)
            .unwrap_or(0)
    }

    /// Deliver the raw output of one tool process. Nothing is published or
    /// cleared unless the frame is whole AND the WHOLE snapshot the result
    /// was computed from is still current.
    pub fn deliver(&mut self, stdout: &[u8], exit: Option<i32>, cancelled: bool) -> Admission {
        if cancelled {
            return Admission::Cancelled;
        }
        // the exit code must agree with the frame: a whole frame under the
        // wrong exit code is a transport fault, never a result
        let (status, code, payload) = match decode_frame(stdout) {
            Ok(frame) => frame,
            Err(why) => return Admission::Transport(why),
        };
        if exit != Some(status.exit()) {
            return Admission::Transport(Transport::Exit);
        }
        if status != Status::Ok {
            return Admission::Failed(code);
        }
        let p = payload.expect("an ok frame carries a payload");
        // 1. the whole open-document set, then every version and epoch —
        //    the entry document first, every dependency after it
        if p.affects.len() != self.docs.len() {
            return Admission::DocumentsChanged;
        }
        for a in &p.affects {
            let Some(d) = self.docs.iter().find(|d| d.name == a.name) else {
                return Admission::DocumentsChanged;
            };
            if d.version != a.version || d.epoch != a.epoch {
                return if d.name == self.entry {
                    Admission::StaleEntry
                } else {
                    Admission::DocumentsChanged
                };
            }
        }
        // 2. the configuration and the generated package
        if p.config != self.config {
            return Admission::ConfigChanged;
        }
        if p.frontend != self.frontend {
            return Admission::FrontendChanged;
        }
        // 3. every diagnostic names a document of the affected set
        let mut counts = vec![0usize; self.docs.len()];
        let mut land = |file: &str| -> Result<(), Admission> {
            match self.docs.iter().position(|d| d.name == file) {
                Some(i) => {
                    counts[i] += 1;
                    Ok(())
                }
                None => Err(Admission::Failed("unattributable-diagnostic".into())),
            }
        };
        for d in &p.located {
            if let Err(e) = land(&d.file) {
                return e;
            }
        }
        for u in &p.unlocated {
            if let Err(e) = land(&u.file) {
                return e;
            }
        }
        // 4. land: every affected document is published or CLEARED
        for (d, count) in self.docs.iter().zip(counts) {
            self.published
                .retain(|(name, _, _)| name != &d.name);
            self.published.push((d.name.clone(), d.version, count));
        }
        Admission::Applied
    }
}

#[cfg(test)]
mod tests {
    //! Every case runs the REAL built example binary — never a test function
    //! and never a UI-compiled test package — against a prepared generated
    //! frontend. The inputs come from the preparation stage:
    //!   M4PC_TOOL      the built `m4-project-check`
    //!   M4PC_FRONTEND  a directory made by `m4-project-check prepare`
    //! A missing or stale input is a NAMED preparation failure.

    use super::*;
    use std::process::Command;
    use std::sync::{Arc, Mutex, OnceLock};

    const MAIN_GOOD: &str = "use ws.util.hello\nfn main() int { return hello() }\n";
    const UTIL_GOOD: &str = "pub fn hello() int { return 1 }\n";
    const UTIL_NINE: &str = "pub fn hello() int { return 9 }\n";
    const UTIL_BAD: &str = "pub fn hello() int { return nosuch }\n";
    const UTIL_CJK: &str = "// 中文 😀\r\npub fn hello() int { return nosuch }\r\n";
    const MAIN_UNCLOSED: &str = "use ws.util.hello\nfn main() int { return hello(\n";
    /// 1428's delimiter-mismatch sample: its diagnostic is an EMPTY range at EOF.
    const FSTR_BAD: &str = "fn main() int { let s = f\"abc ${1 + 2\" }";

    /// Independent byte range of `token` in `text` (the position oracle).
    fn range_of(text: &str, token: &str) -> (i64, i64) {
        let start = text.find(token).unwrap_or_else(|| panic!("{token:?} not in text"));
        (start as i64, (start + token.len()) as i64)
    }

    fn scratch(tag: &str) -> PathBuf {
        let dir = default_snap_root().join(format!(
            "m4pc-test-{tag}-{}-{}",
            std::process::id(),
            SNAPSHOTS.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// The prepared inputs of this lane, or a named preparation failure.
    fn prepared() -> (PathBuf, PathBuf, String) {
        static PREPARED: OnceLock<(PathBuf, PathBuf, String)> = OnceLock::new();
        PREPARED.get_or_init(prepared_now).clone()
    }

    fn prepared_now() -> (PathBuf, PathBuf, String) {
        let tool = std::env::var_os("M4PC_TOOL").map(PathBuf::from).unwrap_or_else(|| {
            panic!(
                "PREPARATION MISSING: M4PC_TOOL is unset; run `cargo build --offline -p \
                 ace-aac-syntax-conformance --example m4-project-check` and point it at the \
                 built binary"
            )
        });
        let frontend = std::env::var_os("M4PC_FRONTEND").map(PathBuf::from).unwrap_or_else(|| {
            panic!(
                "PREPARATION MISSING: M4PC_FRONTEND is unset; run `m4-project-check prepare \
                 --out <new-directory>` and point it at that directory"
            )
        });
        assert!(tool.is_file(), "PREPARATION MISSING: {}", tool.display());
        let fe = Frontend::load(&frontend)
            .unwrap_or_else(|e| panic!("PREPARATION MISSING: frontend {e}"));
        let identity = fe.identity.clone();
        assert_eq!(
            fe.sources,
            sources_identity(&fe.config),
            "PREPARATION STALE: the frontend was prepared from other sources; prepare again"
        );
        (tool, frontend, identity)
    }

    #[derive(Debug, Clone)]
    struct Run {
        exit: Option<i32>,
        stdout: Vec<u8>,
        stderr: String,
    }

    /// One real tool process: the request on its stdin, the frame on stdout.
    fn process(tool: &Path, frontend: &Path, snap_root: &Path, stdin: &[u8]) -> Run {
        use std::process::Stdio;
        let mut child = Command::new(tool)
            .arg("check")
            .arg("--frontend")
            .arg(frontend)
            .arg("--snap-root")
            .arg(snap_root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap_or_else(|e| panic!("spawn {}: {e}", tool.display()));
        // a refused request exits before it reads: the broken pipe is expected
        let _ = child.stdin.take().unwrap().write_all(stdin);
        let out = child.wait_with_output().unwrap();
        Run {
            exit: out.status.code(),
            stdout: out.stdout,
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        }
    }

    /// The prepared `rules-age-component-v1` inputs of this lane, or a named
    /// preparation failure.
    fn prepared_component() -> (PathBuf, PathBuf, String) {
        static PREPARED: OnceLock<(PathBuf, PathBuf, String)> = OnceLock::new();
        PREPARED.get_or_init(prepared_component_now).clone()
    }

    fn prepared_component_now() -> (PathBuf, PathBuf, String) {
        let tool = std::env::var_os("M4PC_TOOL")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                panic!(
                    "PREPARATION MISSING: M4PC_TOOL is unset; run `cargo build --offline -p \
                     ace-aac-syntax-conformance --example m4-project-check` and point it at the \
                     built binary"
                )
            });
        let frontend = std::env::var_os("M4PC_COMPONENT_FRONTEND")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                panic!(
                    "PREPARATION MISSING: M4PC_COMPONENT_FRONTEND is unset; run `m4-project-check \
                     prepare --out <new-directory> --config rules-age-component-v1` and point it \
                     at that directory"
                )
            });
        assert!(tool.is_file(), "PREPARATION MISSING: {}", tool.display());
        let fe = Frontend::load(&frontend)
            .unwrap_or_else(|e| panic!("PREPARATION MISSING: component frontend {e}"));
        assert_eq!(
            fe.config, "rules-age-component-v1",
            "PREPARATION STALE: expected rules-age-component-v1 frontend, got {}",
            fe.config
        );
        let identity = fe.identity.clone();
        assert_eq!(
            fe.sources,
            sources_identity(&fe.config),
            "PREPARATION STALE: the component frontend was prepared from other sources; prepare \
             again"
        );
        (tool, frontend, identity)
    }

    /// Outputs of real tool processes, shared by every case asking for the
    /// same `(frontend, request frame)`: one process per DISTINCT request per
    /// frontend directory per test binary.
    fn runs_with(frontend: &Path, reqs: &[Request]) -> Vec<Arc<Run>> {
        type Slots = BTreeMap<(PathBuf, Vec<u8>), Arc<OnceLock<Arc<Run>>>>;
        static CACHE: OnceLock<Mutex<Slots>> = OnceLock::new();
        let cache = CACHE.get_or_init(|| Mutex::new(BTreeMap::new()));
        let slots: Vec<Arc<OnceLock<Arc<Run>>>> = {
            let mut cache = cache.lock().unwrap();
            reqs.iter()
                .map(|req| {
                    cache
                        .entry((frontend.to_path_buf(), req.frame()))
                        .or_default()
                        .clone()
                })
                .collect()
        };
        let (tool, _default_frontend, _identity) = prepared();
        let snap_root = scratch("snaps");
        let pending: Vec<usize> = (0..slots.len())
            .filter(|i| slots[*i].get().is_none())
            .collect();
        std::thread::scope(|scope| {
            let handles: Vec<_> = pending
                .iter()
                .map(|i| {
                    let frame = reqs[*i].frame();
                    let (tool, frontend, snap, slot) = (
                        tool.clone(),
                        frontend.to_path_buf(),
                        snap_root.clone(),
                        slots[*i].clone(),
                    );
                    scope.spawn(move || {
                        let run = Arc::new(process(&tool, &frontend, &snap, &frame));
                        let _ = slot.set(run);
                    })
                })
                .collect();
            for handle in handles {
                handle.join().expect("tool thread panicked");
            }
        });
        let left = std::fs::read_dir(&snap_root)
            .map(|mut d| d.next().is_some())
            .unwrap_or(true);
        assert!(!left, "snapshot directories left in {}", snap_root.display());
        slots
            .iter()
            .map(|slot| slot.get().cloned().expect("the request ran"))
            .collect()
    }

    fn runs(reqs: &[Request]) -> Vec<Arc<Run>> {
        let (_tool, frontend, _identity) = prepared();
        runs_with(&frontend, reqs)
    }

    fn run(req: &Request) -> Arc<Run> {
        runs(&[req.clone()]).remove(0)
    }

    /// A request over `files` (name, version, epoch, text); the first file
    /// is the entry document.
    fn request_with_config(
        config: &str,
        frontend: &str,
        files: &[(&str, i64, i64, &str)],
    ) -> Request {
        Request {
            id: format!("req-{}", files.len()),
            package: "ws".into(),
            entry: files[0].0.to_string(),
            config: config.to_string(),
            frontend: frontend.to_string(),
            probe: "none".into(),
            files: files
                .iter()
                .map(|(name, version, epoch, text)| FileDoc {
                    name: (*name).to_string(),
                    version: *version,
                    epoch: *epoch,
                    bytes: text.as_bytes().to_vec(),
                })
                .collect(),
        }
    }

    fn request(frontend: &str, files: &[(&str, i64, i64, &str)]) -> Request {
        request_with_config("rules-v1", frontend, files)
    }

    fn probe(mut req: Request, name: &str) -> Request {
        req.probe = name.to_string();
        req
    }

    /// The receiver of the two-document project in the state of `req`.
    fn receiver(frontend: &str, req: &Request) -> Receiver {
        Receiver::new(
            req.files
                .iter()
                .map(|f| doc(&f.name, f.version, f.epoch))
                .collect(),
            &req.entry,
            &req.config,
            frontend,
        )
    }

    /// Assert the frame answers `req` with `status` and hand its payload over.
    fn ok<'a>(run: &Run, req: &Request, status: &str) -> Payload {
        assert_eq!(run.exit, Some(0), "{}", run.stderr);
        let (got, code, payload) = decode_frame(&run.stdout).unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(got, Status::Ok);
        assert_eq!(code, status, "{}", String::from_utf8_lossy(&run.stdout));
        let p = payload.unwrap();
        assert_eq!(p.id, req.id);
        assert_eq!(p.config, req.config);
        p
    }

    fn write_disk(dir: &Path, files: &[(&str, &str)]) -> Vec<(String, Vec<u8>)> {
        std::fs::create_dir_all(dir).unwrap();
        files
            .iter()
            .map(|(name, text)| {
                std::fs::write(dir.join(name), text).unwrap();
                ((*name).to_string(), text.as_bytes().to_vec())
            })
            .collect()
    }

    // V-01 -------------------------------------------------------------------

    /// V-01: the UNSAVED util (returning an unbound name) is diagnosed in
    /// util's own bytes while the disk file still returns 1; main is clean,
    /// the user program is never executed and the disk is untouched.
    #[test]
    fn v01_unsaved_dependency_is_diagnosed_in_its_own_file() {
        let started = Instant::now();
        let (_tool, _frontend, identity) = prepared();
        let disk_dir = scratch("v01-disk");
        let disk = write_disk(&disk_dir, &[("main.at", MAIN_GOOD), ("util.at", UTIL_GOOD)]);
        let req = request(
            &identity,
            &[("main.at", 1, 1, MAIN_GOOD), ("util.at", 2, 1, UTIL_BAD)],
        );
        let run = run(&req);
        let p = ok(&run, &req, "diagnostics");
        assert!(p.outcome.starts_with("CHECK bind "), "{}", p.outcome);
        assert_eq!(p.affects.len(), 2);
        assert_eq!(p.unlocated.len(), 0);
        assert_eq!(p.located.len(), 1, "main is not diagnosed");
        let d = &p.located[0];
        assert_eq!(d.file, "util.at");
        assert_eq!(d.code, "bind.unresolved");
        assert_eq!(d.stage, "ordinary");
        let (start, end) = range_of(UTIL_BAD, "nosuch");
        assert_eq!((d.start, d.end), (start, end));
        assert_eq!((start, end), (28, 34));
        assert_eq!(d.slice, "nosuch");
        let (ds, de) = range_of(UTIL_BAD, "pub fn hello() int { return nosuch }");
        assert_eq!(d.decl, Some(("item".to_string(), ds, de)));
        // the receiver publishes util only
        let mut rx = receiver(&identity, &req);
        assert_eq!(rx.deliver(&run.stdout, run.exit, false), Admission::Applied);
        assert_eq!((rx.count("util.at"), rx.version_of("util.at")), (1, 2));
        assert_eq!(rx.count("main.at"), 0);
        // the disk project is unchanged
        for (name, bytes) in &disk {
            assert_eq!(std::fs::read(disk_dir.join(name)).unwrap(), *bytes);
        }
        eprintln!("TIMING v01_unsaved: {:?}", started.elapsed());
    }

    /// V-01: CJK, an astral emoji and CRLF in front of the offending token —
    /// the range is the file's own byte range (independent oracle), the slice
    /// reads back exactly.
    #[test]
    fn v01_cjk_emoji_crlf_range_follows_the_original_bytes() {
        let started = Instant::now();
        let (_tool, _frontend, identity) = prepared();
        let req = request(
            &identity,
            &[("main.at", 1, 1, MAIN_GOOD), ("util.at", 2, 1, UTIL_CJK)],
        );
        let run = run(&req);
        let p = ok(&run, &req, "diagnostics");
        assert_eq!(p.located.len(), 1);
        let d = &p.located[0];
        assert_eq!((d.file.as_str(), d.code.as_str()), ("util.at", "bind.unresolved"));
        let (start, end) = range_of(UTIL_CJK, "nosuch");
        assert_eq!((start, end), (44, 50), "after 2x3 B CJK + 4 B emoji + CRLF");
        assert_eq!((d.start, d.end), (start, end));
        assert_eq!(d.slice, "nosuch");
        let (ds, de) = range_of(UTIL_CJK, "pub fn hello() int { return nosuch }");
        assert_eq!(d.decl, Some(("item".to_string(), ds, de)));
        eprintln!("TIMING v01_cjk: {:?}", started.elapsed());
    }

    // V-02 -------------------------------------------------------------------

    /// V-02: the repaired util is an EMPTY result that clears util; an
    /// unclosed entry document is a syntax diagnostic with its own code in
    /// main's own bytes and publishes nothing.
    #[test]
    fn v02_repair_clears_and_syntax_error_keeps_its_own_code() {
        let started = Instant::now();
        let (_tool, _frontend, identity) = prepared();
        let bad = request(
            &identity,
            &[("main.at", 1, 1, MAIN_GOOD), ("util.at", 2, 1, UTIL_BAD)],
        );
        let good = request(
            &identity,
            &[("main.at", 1, 1, MAIN_GOOD), ("util.at", 3, 1, UTIL_GOOD)],
        );
        let unclosed = request(
            &identity,
            &[("main.at", 2, 1, MAIN_UNCLOSED), ("util.at", 1, 1, UTIL_GOOD)],
        );
        let out = runs(&[bad.clone(), good.clone(), unclosed.clone()]);
        let mut rx = receiver(&identity, &bad);
        assert_eq!(rx.deliver(&out[0].stdout, out[0].exit, false), Admission::Applied);
        assert_eq!(rx.count("util.at"), 1);
        // the repair: a publishable empty result CLEARS util
        let mut rx = receiver(&identity, &good);
        let p = ok(&out[1], &good, "publish");
        assert!(p.outcome.starts_with("PUBLISH "), "{}", p.outcome);
        assert!(p.located.is_empty() && p.unlocated.is_empty());
        assert_eq!(rx.deliver(&out[1].stdout, out[1].exit, false), Admission::Applied);
        assert_eq!((rx.count("util.at"), rx.count("main.at")), (0, 0));
        // the unclosed entry document: its own code, its own file
        let mut rx = receiver(&identity, &unclosed);
        let p = ok(&out[2], &unclosed, "diagnostics");
        assert!(p.outcome.starts_with("CHECK syntax "), "{}", p.outcome);
        assert_eq!(p.located.len() + p.unlocated.len(), 1);
        assert_eq!(p.located[0].file, "main.at");
        assert!(
            p.located[0].code.starts_with("source.syntax."),
            "{}",
            p.located[0].code
        );
        assert_ne!(p.located[0].code, "bind.unresolved");
        assert_eq!(rx.deliver(&out[2].stdout, out[2].exit, false), Admission::Applied);
        assert_eq!((rx.count("main.at"), rx.count("util.at")), (1, 0));
        eprintln!("TIMING v02_repair: {:?}", started.elapsed());
    }

    /// V-02: a diagnostic whose range is EMPTY at the end of the file is a
    /// located diagnostic of that file (never rounded or dropped).
    #[test]
    fn v02_empty_range_at_eof_is_located() {
        let started = Instant::now();
        let (_tool, _frontend, identity) = prepared();
        let req = request(&identity, &[("main.at", 1, 1, FSTR_BAD)]);
        let run = run(&req);
        let p = ok(&run, &req, "diagnostics");
        assert_eq!(p.located.len(), 1, "one raw record, located");
        let d = &p.located[0];
        assert_eq!((d.file.as_str(), d.code.as_str()), ("main.at", "source.fstr-syntax"));
        assert_eq!((d.start, d.end), (FSTR_BAD.len() as i64, FSTR_BAD.len() as i64));
        assert_eq!(d.slice, "");
        eprintln!("TIMING v02_eof: {:?}", started.elapsed());
    }

    /// V-02: forged rows are told apart by name. A row shifted by one byte is
    /// a DIFFERENT original slice (never re-aligned); a row claimed by another
    /// file or leaving its file is unlocated with its reason; a diagnostic
    /// that names no document is never published.
    #[test]
    fn v02_forged_rows_are_named_and_never_published() {
        let started = Instant::now();
        let (_tool, _frontend, identity) = prepared();
        let base = [("main.at", 1, 1, MAIN_GOOD), ("util.at", 2, 1, UTIL_BAD)];
        let shift = probe(request(&identity, &base), "shift");
        let owner = probe(request(&identity, &base), "owner");
        let past = probe(request(&identity, &base), "past");
        let file = probe(request(&identity, &base), "file");
        let row = probe(request(&identity, &base), "row");
        let out = runs(&[shift.clone(), owner.clone(), past.clone(), file.clone(), row.clone()]);
        // shift: located, one byte off, a different slice
        let p = ok(&out[0], &shift, "diagnostics");
        assert_eq!(p.located.len(), 1);
        assert_eq!((p.located[0].start, p.located[0].end), (29, 35));
        assert_eq!(p.located[0].slice, "osuch ");
        // owner / past / file / row: unlocated, by name
        for (i, req, reason) in [
            (1usize, &owner, "OWNER-MISMATCH"),
            (2, &past, "OWNER-MISMATCH"),
            (3, &file, "UNKNOWN-FILE"),
            (4, &row, "UNKNOWN-ROW"),
        ] {
            let p = ok(&out[i], req, "diagnostics");
            assert_eq!(p.located.len(), 0, "{reason}");
            assert_eq!(p.unlocated.len(), 1, "{reason}");
            let u = &p.unlocated[0];
            assert_eq!(u.reason, reason);
            assert_eq!((u.stage.as_str(), u.code.as_str()), ("ordinary", "bind.unresolved"));
            // the receiver publishes nothing from it
            let mut rx = receiver(&identity, req);
            assert_eq!(
                rx.deliver(&out[i].stdout, out[i].exit, false),
                if reason == "UNKNOWN-FILE" {
                    Admission::Failed("unattributable-diagnostic".into())
                } else {
                    Admission::Applied
                }
            );
        }
        // an unlocated row bound to a real document is counted on THAT file
        let mut rx = receiver(&identity, &owner);
        rx.deliver(&out[1].stdout, out[1].exit, false);
        assert_eq!((rx.count("main.at"), rx.count("util.at")), (1, 0));
        eprintln!("TIMING v02_forged: {:?}", started.elapsed());
    }

    /// V-02: a range that cuts a multi-byte scalar is refused by name (byte
    /// 11 sits inside the emoji of `UTIL_CJK`).
    #[test]
    fn v02_range_cutting_a_scalar_is_unlocated() {
        let started = Instant::now();
        let (_tool, _frontend, identity) = prepared();
        let req = probe(
            request(&identity, &[("main.at", 1, 1, MAIN_GOOD), ("util.at", 2, 1, UTIL_CJK)]),
            "utf8",
        );
        let run = run(&req);
        let p = ok(&run, &req, "diagnostics");
        assert_eq!(p.located.len(), 0);
        assert_eq!(p.unlocated.len(), 1);
        assert_eq!(p.unlocated[0].reason, "BAD-BOUNDARY");
        assert_eq!(p.unlocated[0].file, "util.at");
        eprintln!("TIMING v02_boundary: {:?}", started.elapsed());
    }

    /// V-02: a broken frame, a non-zero tool exit, a failed or rejected frame
    /// never publish and never clear — and the next valid result recovers.
    #[test]
    fn v02_bad_frames_and_failures_never_clear_and_valid_recovers() {
        let started = Instant::now();
        let (_tool, _frontend, identity) = prepared();
        let req = request(
            &identity,
            &[("main.at", 1, 1, MAIN_GOOD), ("util.at", 2, 1, UTIL_BAD)],
        );
        let run = run(&req);
        ok(&run, &req, "diagnostics");
        let good = run.stdout.clone();
        let mut rx = receiver(&identity, &req);
        assert_eq!(rx.deliver(&good, run.exit, false), Admission::Applied);
        let before = rx.published.clone();
        assert_eq!(rx.count("util.at"), 1);

        let trailer_len = format!("{PROTOCOL} end {}\n", "0".repeat(16)).len();
        let mut cut_in_trailer = good.clone();
        cut_in_trailer.truncate(cut_in_trailer.len() - 3);
        let mut cut_in_payload = good.clone();
        cut_in_payload.truncate(cut_in_payload.len() - trailer_len - 10);
        let mut no_trailer = good.clone();
        no_trailer.truncate(no_trailer.len() - trailer_len);
        let mut flipped = good.clone();
        let payload_at = good.iter().position(|&b| b == b'\n').unwrap() + 1 + 40;
        flipped[payload_at] ^= 0x01;
        let mut extra_line = good.clone();
        extra_line.extend_from_slice(b"M4PC/1 end 0000000000000000\n");
        let mut log_line_first = b"m4-project-check: ok diagnostics\n".to_vec();
        log_line_first.extend_from_slice(&good);
        let failed = frame(Status::Failed, "check-error", b"failure\tav-trap\n");
        let rejected = frame(Status::Rejected, "frontend-unknown", b"");
        let cases: Vec<(&str, Vec<u8>, Option<i32>)> = vec![
            ("non-zero exit after a whole frame", good.clone(), Some(1)),
            ("killed by a signal", good.clone(), None),
            ("failed exit code, ok frame", good.clone(), Some(EXIT_FAILED)),
            ("cut inside the trailer", cut_in_trailer, Some(0)),
            ("cut inside the payload", cut_in_payload, Some(0)),
            ("no trailer", no_trailer, Some(0)),
            ("one payload byte flipped", flipped, Some(0)),
            ("bytes after the trailer", extra_line, Some(0)),
            ("a log line in front of the frame", log_line_first, Some(0)),
            ("no output at all", Vec::new(), Some(0)),
            ("failed frame", failed.clone(), Some(EXIT_FAILED)),
            ("rejected frame", rejected.clone(), Some(EXIT_REJECTED)),
        ];
        for (name, bytes, exit) in &cases {
            let admit = rx.deliver(bytes, *exit, false);
            assert_ne!(admit, Admission::Applied, "{name}");
            assert_eq!(rx.published, before, "{name}: the published set moved");
            assert_eq!(rx.count("util.at"), 1, "{name}: util was cleared");
        }
        // the failed and rejected frames keep their code
        assert_eq!(
            rx.deliver(&failed, Some(EXIT_FAILED), false),
            Admission::Failed("check-error".into())
        );
        assert_eq!(
            rx.deliver(&rejected, Some(EXIT_REJECTED), false),
            Admission::Failed("frontend-unknown".into())
        );
        // the next valid result recovers
        assert_eq!(rx.deliver(&good, run.exit, false), Admission::Applied);
        assert_eq!(rx.published, before);
        eprintln!("TIMING v02_frames: {:?}", started.elapsed());
    }

    /// V-03: two processes answered out of order. The current generation is
    /// published; the OLDER result arriving late is refused and never
    /// resurrects the cleared diagnostic.
    #[test]
    fn v03_out_of_order_results_publish_the_current_generation_only() {
        let started = Instant::now();
        let (_tool, _frontend, identity) = prepared();
        let bad = request(&identity, &[("main.at", 1, 1, MAIN_GOOD), ("util.at", 2, 1, UTIL_BAD)]);
        let good = request(&identity, &[("main.at", 1, 1, MAIN_GOOD), ("util.at", 3, 1, UTIL_GOOD)]);
        let out = runs(&[bad.clone(), good.clone()]);
        let mut rx = receiver(&identity, &good);
        assert_eq!(rx.deliver(&out[1].stdout, out[1].exit, false), Admission::Applied);
        assert_eq!(rx.count("util.at"), 0);
        // the older bad result arrives after the repair
        assert_eq!(rx.deliver(&out[0].stdout, out[0].exit, false), Admission::DocumentsChanged);
        assert_eq!(rx.count("util.at"), 0, "the late result resurrected nothing");
        eprintln!("TIMING v03_out_of_order: {:?}", started.elapsed());
    }

    /// V-03: a dependency edit is detected although the entry document's own
    /// version never moved — the old result neither republishes nor clears.
    #[test]
    fn v03_dependency_edit_is_detected_with_the_entry_unchanged() {
        let started = Instant::now();
        let (_tool, _frontend, identity) = prepared();
        let old = request(&identity, &[("main.at", 1, 1, MAIN_GOOD), ("util.at", 2, 1, UTIL_BAD)]);
        let new = request(&identity, &[("main.at", 1, 1, MAIN_GOOD), ("util.at", 3, 1, UTIL_GOOD)]);
        let out = runs(&[old.clone(), new.clone()]);
        let mut rx = receiver(&identity, &old);
        assert_eq!(rx.deliver(&out[0].stdout, out[0].exit, false), Admission::Applied);
        assert_eq!(rx.count("util.at"), 1);
        // only util moved (2 -> 3); main is still v1
        rx.docs[1].version = 3;
        assert_eq!(rx.deliver(&out[0].stdout, out[0].exit, false), Admission::DocumentsChanged);
        assert_eq!((rx.count("util.at"), rx.version_of("util.at")), (1, 2), "untouched");
        // the request of the new generation recovers
        assert_eq!(rx.deliver(&out[1].stdout, out[1].exit, false), Admission::Applied);
        assert_eq!((rx.count("util.at"), rx.version_of("util.at")), (0, 3));
        eprintln!("TIMING v03_dependency: {:?}", started.elapsed());
    }

    /// V-03: closing the imported document is a hard, named failure of the
    /// tool (nothing is published or cleared); the pre-close result is
    /// refused after the close AND after a same-name reopen; the reopened
    /// generation recovers.
    #[test]
    fn v03_close_and_reopen_refuse_old_results() {
        let started = Instant::now();
        let (_tool, _frontend, identity) = prepared();
        let open = request(&identity, &[("main.at", 1, 1, MAIN_GOOD), ("util.at", 4, 1, UTIL_NINE)]);
        let closed = request(&identity, &[("main.at", 1, 1, MAIN_GOOD)]);
        let reopened = request(&identity, &[("main.at", 1, 1, MAIN_GOOD), ("util.at", 4, 2, UTIL_NINE)]);
        let out = runs(&[open.clone(), closed.clone(), reopened.clone()]);
        let mut rx = receiver(&identity, &open);
        assert_eq!(rx.deliver(&out[0].stdout, out[0].exit, false), Admission::Applied);
        let before = rx.published.clone();
        // util closed: the pre-close result names a document set that is gone
        rx.docs.truncate(1);
        assert_eq!(rx.deliver(&out[0].stdout, out[0].exit, false), Admission::DocumentsChanged);
        // the tool on the closed set: a named failure, never an empty success
        assert_eq!(out[1].exit, Some(EXIT_FAILED), "{}", out[1].stderr);
        let (status, code, payload) = decode_frame(&out[1].stdout).unwrap();
        assert_eq!((status, payload.is_none()), (Status::Failed, true));
        assert!(code.starts_with("check-failed"), "{code}");
        assert_eq!(
            rx.deliver(&out[1].stdout, out[1].exit, false),
            Admission::Failed(code)
        );
        // same-name reopen at the SAME content version: only the epoch moved
        rx.docs.push(doc("util.at", 4, 2));
        assert_eq!(rx.deliver(&out[0].stdout, out[0].exit, false), Admission::DocumentsChanged);
        assert_eq!(rx.published, before, "nothing was published or cleared");
        // the reopened generation recovers
        assert_eq!(rx.deliver(&out[2].stdout, out[2].exit, false), Admission::Applied);
        assert_eq!((rx.count("util.at"), rx.version_of("util.at")), (0, 4));
        eprintln!("TIMING v03_close: {:?}", started.elapsed());
    }

    /// V-03: a configuration or package switch refuses results computed under
    /// the previous one, for an unchanged document set; the tool itself
    /// refuses a request naming a package it is not.
    #[test]
    fn v03_config_and_package_switch_refuse_unchanged_documents() {
        let started = Instant::now();
        let (_tool, _frontend, identity) = prepared();
        let req = request(&identity, &[("main.at", 1, 1, MAIN_GOOD), ("util.at", 2, 1, UTIL_BAD)]);
        let run = run(&req);
        ok(&run, &req, "diagnostics");
        let mut rx = receiver(&identity, &req);
        assert_eq!(rx.deliver(&run.stdout, run.exit, false), Admission::Applied);
        rx.config = "rules-v2".into();
        assert_eq!(rx.deliver(&run.stdout, run.exit, false), Admission::ConfigChanged);
        rx.config = "rules-v1".into();
        assert_eq!(rx.deliver(&run.stdout, run.exit, false), Admission::Applied);
        rx.frontend = "0".repeat(64);
        assert_eq!(rx.deliver(&run.stdout, run.exit, false), Admission::FrontendChanged);
        // the tool refuses an unknown package before anything is materialized
        let (tool, frontend, _identity) = prepared();
        let snap_root = scratch("v03-unknown");
        let mut unknown = req.clone();
        unknown.frontend = "0".repeat(64);
        let out = process(&tool, &frontend, &snap_root, &unknown.frame());
        assert_eq!(out.exit, Some(EXIT_REJECTED), "{}", out.stderr);
        assert_eq!(
            decode_frame(&out.stdout),
            Ok((Status::Rejected, "frontend-unknown".to_string(), None))
        );
        assert!(std::fs::read_dir(&snap_root).unwrap().next().is_none());
        eprintln!("TIMING v03_config: {:?}", started.elapsed());
    }
    /// V-03: a cancelled delivery publishes and clears nothing, whether the
    /// published set is empty or already holds a result.
    #[test]
    fn v03_cancelled_delivery_changes_nothing() {
        let started = Instant::now();
        let (_tool, _frontend, identity) = prepared();
        let req = request(&identity, &[("main.at", 1, 1, MAIN_GOOD), ("util.at", 2, 1, UTIL_BAD)]);
        let run = run(&req);
        let mut rx = receiver(&identity, &req);
        assert_eq!(rx.deliver(&run.stdout, run.exit, true), Admission::Cancelled);
        assert!(rx.published.is_empty());
        assert_eq!(rx.deliver(&run.stdout, run.exit, false), Admission::Applied);
        assert_eq!(rx.deliver(&run.stdout, run.exit, true), Admission::Cancelled);
        assert_eq!(rx.count("util.at"), 1);
        eprintln!("TIMING v03_cancel: {:?}", started.elapsed());
    }

    /// Duplicates, out-of-range values, unknown identities, missing parts and
    /// limits are refused BY NAME before anything is materialized.
    #[test]
    fn requests_are_validated_by_name() {
        let started = Instant::now();
        let (tool, frontend, identity) = prepared();
        let base = request(
            &identity,
            &[("main.at", 1, 1, MAIN_GOOD), ("util.at", 1, 1, UTIL_GOOD)],
        );
        let body = String::from_utf8(base.body()).unwrap();
        // `from` must really be in the request body
        let edit = |from: &str, to: &str| {
            assert!(body.contains(from), "{from:?} not in the request body");
            body.replace(from, to).into_bytes()
        };
        let frame_of = |body: &[u8]| {
            let mut frame = format!("{PROTOCOL} request {}\n", body.len()).into_bytes();
            frame.extend_from_slice(body);
            frame
        };
        let mut edited: Vec<(&str, Vec<u8>)> = vec![
            ("bad-request-version", edit("version\t1", "version\t2")),
            ("duplicate-request", edit("package\tws", "package\tws\nrequest\tr")),
            ("missing-config", edit("config\trules-v1\n", "")),
            ("duplicate-config", edit("package\tws", "package\tws\nconfig\tc")),
            ("bad-token", edit("request\treq-2", "request\t")),
            ("bad-token", edit("request\treq-2", &format!("request\t{}", "r".repeat(MAX_TOKEN_BYTES + 1)))),
            (
                "bad-frontend",
                edit(&format!("frontend\t{identity}"), "frontend\tnot-hex"),
            ),
            ("missing-files", edit("files\t2\n", "")),
            ("bad-name", edit("file\tutil.at", "file\tutil.txt")),
            ("bad-name", edit("file\tutil.at", "file\t../util.at")),
            ("bad-name", edit("file\tutil.at", "file\tdir/util.at")),
            ("bad-name", edit("file\tutil.at", "file\t.Hidden.at")),
            ("bad-name", edit("entry\tmain.at", "entry\tmain")),
            ("bad-version-number", edit("file\tutil.at\t1\t1", "file\tutil.at\t0\t1")),
            ("bad-epoch", edit("file\tutil.at\t1\t1", "file\tutil.at\t1\t0")),
            ("bad-number", edit("file\tutil.at\t1\t1", "file\tutil.at\tx\t1")),
            ("bad-file-record", edit("file\tutil.at\t1\t1\t", "file\tutil.at\t1\t")),
            ("missing-entry", edit("entry\tmain.at", "entry\tother.at")),
            ("bad-probe", edit("files\t2", "probe\tdrop\nfiles\t2")),
            ("unknown-field", edit("files\t2", "files\t2\nextra\t1")),
            ("bad-escape", edit("use ws.util.hello", "use\\q ws.util.hello")),
            ("bad-file-count", edit("files\t2", "files\t1")),
            ("bad-file-count", edit("files\t2", "files\t65")),
        ]
        .into_iter()
        .map(|(name, body)| (name, frame_of(&body)))
        .collect();
        // a second record for the same document name
        let mut duplicate = base.body();
        duplicate.extend_from_slice(b"file\tutil.at\t1\t1\tpub fn other() int { return 2 }\n");
        let duplicate = String::from_utf8(duplicate)
            .unwrap()
            .replace("files\t2", "files\t3")
            .into_bytes();
        edited.push(("duplicate-file", frame_of(&duplicate)));
        // an invalid UTF-8 byte inside a document name
        let mut bad_utf8 = base.body();
        let at = bad_utf8
            .windows(b"file\tutil".len())
            .position(|w| w == b"file\tutil")
            .unwrap();
        bad_utf8[at + b"file\tut".len()] = 0xff;
        edited.push(("bad-utf8", frame_of(&bad_utf8)));
        // a document past the per-file limit
        let big = "a".repeat(MAX_FILE_BYTES + 1);
        edited.push((
            "file-too-large",
            request(&identity, &[("main.at", 1, 1, MAIN_GOOD), ("util.at", 1, 1, &big)]).frame(),
        ));
        // the package the tool is not
        let mut other = base.clone();
        other.frontend = "0".repeat(64);
        edited.push(("frontend-unknown", other.frame()));
        // framing itself
        let mut trailing = base.frame();
        trailing.extend_from_slice(b"x");
        let mut short = format!("{PROTOCOL} request {}\n", base.body().len() + 5).into_bytes();
        short.extend_from_slice(&base.body());
        edited.push(("trailing-bytes", trailing));
        edited.push(("frame-truncated", short));
        edited.push((
            "frame-too-large",
            format!("{PROTOCOL} request {}\n", MAX_FRAME_BYTES + 1).into_bytes(),
        ));
        edited.push(("bad-frame", b"M4PC/2 request 4\nbody".to_vec()));
        edited.push(("bad-frame", b"M4PC/1 check 4\nbody".to_vec()));
        edited.push(("bad-frame", b"M4PC/1 request x\nbody".to_vec()));
        edited.push(("bad-frame", b"M4PC/1 request 4 extra\nbody".to_vec()));

        let snap_root = scratch("validation");
        for (want, stdin) in &edited {
            let out = process(&tool, &frontend, &snap_root, stdin);
            assert_eq!(out.exit, Some(EXIT_REJECTED), "{want}: {}", out.stderr);
            let (status, code, payload) = decode_frame(&out.stdout).unwrap();
            assert_eq!((status, payload.is_none()), (Status::Rejected, true), "{want}");
            assert_eq!(code, *want);
        }
        assert!(std::fs::read_dir(&snap_root).unwrap().next().is_none());
        eprintln!("TIMING validation: {} cases {:?}", edited.len(), started.elapsed());
    }

    /// The text of a document round-trips byte-exact through the escaped
    /// records: TAB, CR, LF, backslash, CJK, emoji and an empty document.
    #[test]
    fn document_text_round_trips_through_the_records() {
        let texts = ["a\tb\r\nc\\d \"e\" 中文 😀\n", "", "\n\r\t\\"];
        for (i, text) in texts.iter().enumerate() {
            let req = request(&"f".repeat(64), &[("main.at", 7, 3, text)]);
            assert_eq!(parse_request_body(&req.body()).as_ref(), Ok(&req), "text {i}");
        }
        // the document count has a bound too
        let mut over = request(&"f".repeat(64), &[("main.at", 1, 1, MAIN_GOOD)]);
        over.files = (0..=MAX_FILES)
            .map(|i| FileDoc {
                name: format!("m{i}.at"),
                version: 1,
                epoch: 1,
                bytes: MAIN_GOOD.as_bytes().to_vec(),
            })
            .collect();
        assert_eq!(parse_request_body(&over.body()).unwrap_err(), "bad-file-count");
    }

    /// A prepared frontend directory is verified before use: a missing one,
    /// a tampered unit byte and a rewritten manifest are refused by name.
    #[test]
    fn frontend_directory_is_verified_before_use() {
        let started = Instant::now();
        let (tool, frontend, identity) = prepared();
        let req = request(&identity, &[("main.at", 1, 1, MAIN_GOOD), ("util.at", 1, 1, UTIL_GOOD)]);
        let copy = |tag: &str| {
            let dir = scratch(tag);
            std::fs::create_dir_all(dir.join("x")).unwrap();
            for name in ["MANIFEST", "IDENTITY", "units.bin"] {
                std::fs::copy(frontend.join(name), dir.join("x").join(name)).unwrap();
            }
            dir.join("x")
        };
        let snap_root = scratch("frontend-verify");
        let missing = process(&tool, &scratch("no-frontend"), &snap_root, &req.frame());
        assert_eq!(
            (missing.exit, decode_frame(&missing.stdout).unwrap().1),
            (Some(EXIT_FAILED), "frontend-missing".to_string())
        );
        let tampered = copy("tampered");
        let mut bytes = std::fs::read(tampered.join("units.bin")).unwrap();
        let mid = bytes.len() / 2;
        bytes[mid] ^= 0x80;
        std::fs::write(tampered.join("units.bin"), &bytes).unwrap();
        let out = process(&tool, &tampered, &snap_root, &req.frame());
        assert_eq!(
            (out.exit, decode_frame(&out.stdout).unwrap().1),
            (Some(EXIT_FAILED), "frontend-corrupt".to_string())
        );
        let rewritten = copy("rewritten");
        let manifest = std::fs::read_to_string(rewritten.join("MANIFEST")).unwrap();
        std::fs::write(rewritten.join("MANIFEST"), manifest.replace("entry\td_main", "entry\tx"))
            .unwrap();
        let out = process(&tool, &rewritten, &snap_root, &req.frame());
        assert_eq!(
            (out.exit, decode_frame(&out.stdout).unwrap().1),
            (Some(EXIT_FAILED), "frontend-corrupt".to_string())
        );
        assert!(std::fs::read_dir(&snap_root).unwrap().next().is_none());
        eprintln!("TIMING frontend_verify: {:?}", started.elapsed());
    }

    // V-06 / SD-01 (PLAN-1454 r3) --------------------------------------------

    const COMP_SELECTDAY_GOOD: &str = "\
node C {
  msg M { SelectDay(str, int) }
  model { s str = \"\"; d int = 0 }
  view { button \"b\" { onclick: .SelectDay(.s, .d) } }
  on { .SelectDay(a, b) -> {} }
}
";
    const COMP_SELECTDAY_BAD: &str = "\
node C {
  msg M { SelectDay(str, int) }
  model { s str = \"\"; d int = 0 }
  view { button \"b\" { onclick: .SelectDay(.d, .s) } }
  on { .SelectDay(a, b) -> {} }
}
";
    const COMP_UNKNOWN_MSG_SEND: &str = "\
node C {
  model { count int = 0 }
  view { button \"b\" { onclick: .Add(1) } }
}
";
    const COMP_WRONG_ARITY: &str = "\
node C {
  msg M { SelectDay(str, int) }
  model { s str = \"\"; d int = 0 }
  view { button \"b\" { onclick: .SelectDay(.s) } }
  on { .SelectDay(a, b) -> {} }
}
";
    const COMP_UNKNOWN_HANDLER: &str = "\
node K {
  msg Msg { Add(int) }
  model { count int = 0 }
  on { .Reset -> { .count = 0 } }
}
";
    const COMP_BAD_PARAM_TYPE: &str = "\
node C {
  msg M { SelectDay(str, int) }
  model { s str = \"\"; d int = 0 }
  on { .SelectDay(a int, b int) -> {} }
}
";
    const COMP_RULES_V1_TINY: &str = "node N { on { .Add(n) -> { x = n } } }\n";

    fn range_after(text: &str, anchor: &str, token: &str) -> (i64, i64) {
        let base = text
            .find(anchor)
            .unwrap_or_else(|| panic!("{anchor:?} not in text"));
        let rel = text[base..]
            .find(token)
            .unwrap_or_else(|| panic!("{token:?} not after {anchor:?}"));
        let start = base + rel;
        (start as i64, (start + token.len()) as i64)
    }

    /// V-06 / SD-01: unknown config tokens and frontend/config mismatches are
    /// rejected before materialization; `rules-v1` given component source is
    /// never misread as an empty publish.
    #[test]
    fn v06_config_rejection_and_rules_v1_non_empty() {
        let started = Instant::now();
        let (tool, frontend, identity) = prepared();
        let (_ctool, comp_frontend, comp_identity) = prepared_component();
        let snap_root = scratch("v06-reject");

        let unknown = request_with_config(
            "rules-bogus",
            &identity,
            &[("main.at", 1, 1, MAIN_GOOD)],
        );
        let mismatch_comp_on_aac = request_with_config(
            "rules-age-component-v1",
            &identity,
            &[("main.at", 1, 1, COMP_SELECTDAY_GOOD)],
        );
        let mismatch_aac_on_comp = request_with_config(
            "rules-v1",
            &comp_identity,
            &[("main.at", 1, 1, COMP_SELECTDAY_GOOD)],
        );
        for (label, fe_dir, req, want) in [
            ("unknown", &frontend, &unknown, "config-unknown"),
            (
                "comp-on-aac",
                &frontend,
                &mismatch_comp_on_aac,
                "config-mismatch",
            ),
            (
                "aac-on-comp",
                &comp_frontend,
                &mismatch_aac_on_comp,
                "config-mismatch",
            ),
        ] {
            let out = process(&tool, fe_dir, &snap_root, &req.frame());
            assert_eq!(out.exit, Some(EXIT_REJECTED), "{label}: {}", out.stderr);
            assert_eq!(
                decode_frame(&out.stdout),
                Ok((Status::Rejected, want.to_string(), None)),
                "{label}"
            );
        }
        assert!(std::fs::read_dir(&snap_root).unwrap().next().is_none());

        let bad_out = scratch("v06-bad-prep").join("out");
        let err = prepare(&bad_out, "rules-bogus").unwrap_err();
        assert!(err.contains("config-unknown"), "{err}");
        assert!(!bad_out.exists(), "refused prepare must create no directory");

        // `rules-v1` given component source must never publish empty.
        let comp_on_v1 = request(&identity, &[("main.at", 1, 1, COMP_RULES_V1_TINY)]);
        let out = runs_with(&frontend, &[comp_on_v1]).remove(0);
        if out.exit == Some(0) {
            let (status, code, _payload) = decode_frame(&out.stdout).unwrap();
            assert_eq!(status, Status::Ok);
            assert_ne!(code, "publish", "component source must not publish empty");
        } else {
            assert_eq!(out.exit, Some(EXIT_FAILED), "{}", out.stderr);
        }
        eprintln!("TIMING v06_config_rejection: {:?}", started.elapsed());
    }

    /// V-06 / SD-01: clean locked-profile `SelectDay` publishes empty (clearing
    /// any previously published diagnostic on the receiving side).
    #[test]
    fn v06_component_config_publishes_clean_selectday() {
        let started = Instant::now();
        let (_tool, comp_frontend, comp_identity) = prepared_component();
        let good = request_with_config(
            "rules-age-component-v1",
            &comp_identity,
            &[("main.at", 2, 1, COMP_SELECTDAY_GOOD)],
        );
        let out = runs_with(&comp_frontend, &[good.clone()]).remove(0);
        let p_good = ok(&out, &good, "publish");
        assert!(p_good.outcome.starts_with("PUBLISH "), "{}", p_good.outcome);
        assert!(p_good.located.is_empty() && p_good.unlocated.is_empty());
        let mut rx = receiver(&comp_identity, &good);
        rx.published.push(("main.at".into(), 1, 2));
        assert_eq!(rx.deliver(&out.stdout, out.exit, false), Admission::Applied);
        assert_eq!(rx.count("main.at"), 0);
        eprintln!("TIMING v06_selectday_clean: {:?}", started.elapsed());
    }

    /// V-06 / SD-01: swapped `SelectDay(str, int)` arguments locate
    /// `source.type-mismatch` at both offending author argument spans.
    #[test]
    fn v06_component_config_locates_swapped_event_args() {
        let started = Instant::now();
        let (_tool, comp_frontend, comp_identity) = prepared_component();
        let bad = request_with_config(
            "rules-age-component-v1",
            &comp_identity,
            &[("main.at", 1, 1, COMP_SELECTDAY_BAD)],
        );
        let out = runs_with(&comp_frontend, &[bad.clone()]).remove(0);
        let p_bad = ok(&out, &bad, "diagnostics");
        assert!(p_bad.outcome.starts_with("CHECK event "), "{}", p_bad.outcome);
        assert_eq!(p_bad.unlocated.len(), 0);
        assert_eq!(p_bad.located.len(), 2, "{:?}", p_bad.located);
        let want_d = range_after(COMP_SELECTDAY_BAD, ".SelectDay(", ".d");
        let want_s = range_after(COMP_SELECTDAY_BAD, ".SelectDay(.d, ", ".s");
        assert_eq!(p_bad.located[0].stage, "ordinary");
        assert_eq!(p_bad.located[0].code, "source.type-mismatch");
        assert_eq!((p_bad.located[0].start, p_bad.located[0].end), want_d);
        assert_eq!(p_bad.located[0].slice, ".d");
        assert_eq!(p_bad.located[1].stage, "ordinary");
        assert_eq!(p_bad.located[1].code, "source.type-mismatch");
        assert_eq!((p_bad.located[1].start, p_bad.located[1].end), want_s);
        assert_eq!(p_bad.located[1].slice, ".s");
        let mut rx = receiver(&comp_identity, &bad);
        assert_eq!(rx.deliver(&out.stdout, out.exit, false), Admission::Applied);
        assert_eq!(rx.count("main.at"), 2);
        eprintln!("TIMING v06_selectday_swapped: {:?}", started.elapsed());
    }

    /// V-06 / SD-01: undeclared send locates `source.age.component-event` at
    /// the offending message token.
    #[test]
    fn v06_component_config_locates_unknown_msg_send() {
        let started = Instant::now();
        let (_tool, comp_frontend, comp_identity) = prepared_component();
        let unknown = request_with_config(
            "rules-age-component-v1",
            &comp_identity,
            &[("main.at", 1, 1, COMP_UNKNOWN_MSG_SEND)],
        );
        let out = runs_with(&comp_frontend, &[unknown.clone()]).remove(0);
        let p_unk = ok(&out, &unknown, "diagnostics");
        assert_eq!(p_unk.outcome, "CHECK event 1");
        assert_eq!(p_unk.located.len(), 1, "{:?}", p_unk.located);
        assert_eq!(p_unk.located[0].code, "source.age.component-event");
        assert_eq!(
            (p_unk.located[0].start, p_unk.located[0].end),
            range_of(COMP_UNKNOWN_MSG_SEND, "Add")
        );
        assert_eq!(p_unk.located[0].slice, "Add");
        eprintln!("TIMING v06_unknown_msg_send: {:?}", started.elapsed());
    }

    /// V-06 / SD-01: wrong send arity locates `source.age.component-event` at
    /// the argument span.
    #[test]
    fn v06_component_config_locates_wrong_arity() {
        let started = Instant::now();
        let (_tool, comp_frontend, comp_identity) = prepared_component();
        let arity = request_with_config(
            "rules-age-component-v1",
            &comp_identity,
            &[("main.at", 1, 1, COMP_WRONG_ARITY)],
        );
        let out = runs_with(&comp_frontend, &[arity.clone()]).remove(0);
        let p_ar = ok(&out, &arity, "diagnostics");
        assert_eq!(p_ar.outcome, "CHECK event 1");
        assert_eq!(p_ar.located.len(), 1, "{:?}", p_ar.located);
        assert_eq!(p_ar.located[0].code, "source.age.component-event");
        assert_eq!(
            (p_ar.located[0].start, p_ar.located[0].end),
            range_after(COMP_WRONG_ARITY, ".SelectDay(", ".s")
        );
        assert_eq!(p_ar.located[0].slice, ".s");
        eprintln!("TIMING v06_wrong_arity: {:?}", started.elapsed());
    }

    /// V-06 / SD-01: unknown `on { .Reset ... }` emits `source.age.msg-unknown`
    /// without a duplicate `source.age.component-event` on the same span.
    #[test]
    fn v06_component_config_locates_unknown_handler_without_duplicate() {
        let started = Instant::now();
        let (_tool, comp_frontend, comp_identity) = prepared_component();
        let unk_handler = request_with_config(
            "rules-age-component-v1",
            &comp_identity,
            &[("main.at", 1, 1, COMP_UNKNOWN_HANDLER)],
        );
        let out = runs_with(&comp_frontend, &[unk_handler.clone()]).remove(0);
        let p_unk = ok(&out, &unk_handler, "diagnostics");
        assert_eq!(p_unk.outcome, "CHECK event 1", "{:?}", p_unk.located);
        assert_eq!(p_unk.located.len(), 1, "{:?}", p_unk.located);
        assert_eq!(p_unk.located[0].code, "source.age.msg-unknown");
        assert_eq!(
            (p_unk.located[0].start, p_unk.located[0].end),
            range_of(COMP_UNKNOWN_HANDLER, "Reset")
        );
        assert_eq!(p_unk.located[0].slice, "Reset");
        eprintln!("TIMING v06_unknown_handler: {:?}", started.elapsed());
    }

    /// V-06 / SD-01: wrong handler parameter type locates
    /// `source.age.handler-parameter-type` at the annotation span.
    #[test]
    fn v06_component_config_locates_bad_handler_param_type() {
        let started = Instant::now();
        let (_tool, comp_frontend, comp_identity) = prepared_component();
        let bad_param = request_with_config(
            "rules-age-component-v1",
            &comp_identity,
            &[("main.at", 1, 1, COMP_BAD_PARAM_TYPE)],
        );
        let out = runs_with(&comp_frontend, &[bad_param.clone()]).remove(0);
        let p_bp = ok(&out, &bad_param, "diagnostics");
        assert_eq!(p_bp.outcome, "CHECK event 1", "{:?}", p_bp.located);
        assert_eq!(p_bp.located.len(), 1, "{:?}", p_bp.located);
        assert_eq!(p_bp.located[0].stage, "ordinary");
        assert_eq!(p_bp.located[0].code, "source.age.handler-parameter-type");
        assert_eq!(
            (p_bp.located[0].start, p_bp.located[0].end),
            range_after(COMP_BAD_PARAM_TYPE, ".SelectDay(a ", "int")
        );
        assert_eq!(p_bp.located[0].slice, "int");
        eprintln!("TIMING v06_bad_handler_param: {:?}", started.elapsed());
    }
}
