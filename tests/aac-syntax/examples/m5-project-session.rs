//! PLAN-1458: M5 engineering project check and held sessions (research interface).
//!
//! One long-lived host process answers MANY project-check session requests while
//! the Auto session state survives across requests. It stays on the 1440 single
//! check protocol and projection (`M4PC/1`, `aac/source/check_response.at`,
//! `aac/driver/project_check.at`) and adds the 1443 session/result lifetime
//! (`aac/driver/check_session.at`) through the new connection module
//! `aac/driver/project_session.at`.
//!
//! Split of responsibility:
//!   * Auto owns every session/identity decision (open, submit, complete,
//!     cancel, hold, read, release, reset, close and the whole-project byte
//!     verification) and the real `project_check` diagnostics;
//!   * this Rust host owns only the `M5PS/1` frame I/O, private snapshot
//!     directories, starting the prepared Auto driver once per request and the
//!     witness (real check count, request generations, resource stats);
//!   * the checked user program is never executed.
//!
//! ```text
//! m5-project-session prepare --out <new-directory>
//!     builds the native Auto session driver closure once and writes
//!     session-driver + MANIFEST + IDENTITY; prints the frontend identity.
//! m5-project-session serve --frontend <directory> [--snap-root <directory>]
//!     reads `M5PS/1 request <n>` frames from stdin until EOF and writes
//!     exactly one `M5PS/1 <ok|rejected|failed> <code> <n> <blake3>` frame on
//!     stdout per request. Logs go to stderr. Session state is retained
//!     across requests for the lifetime of this process.
//! ```
//!
//! Request body (TAB-separated escaped records; `\` `\\`, TAB `\t`, LF `\n`,
//! CR `\r`):
//!   `op <name>` — open|submit|check|complete|cancel|hold|read_current|
//!                 read_hold|release|reset|close|stats|world_reset
//!   `impl <implementation id>`
//!   `key <session key>` (open)
//!   `token <session token>` (session-bound operations)
//!   `hold <hold token>` (read_hold / release)
//!   `seq <request generation>` (complete)
//!   `cancel <0|1>` (complete)
//!   `version 1` · `request <id>` · `package <pkg>` · `entry <name>` ·
//!   `config <id>` · `frontend <64 hex>` · optional `probe <name>` ·
//!   `files <n>` · `file <name> <version> <epoch> <bytes>` (submit/check/
//!   complete result snapshot; IDENTICAL to the M4PC/1 request records)
//!   `cur-version 1` · `cur-entry <name>` · `cur-config <id>` ·
//!   `cur-frontend <64 hex>` · `cur-files <n>` · `cur-file <name> <version>
//!   <epoch> <bytes>` (complete current open documents)
//!
//! Response body (`M5PS-AUTO/1` + host records): the Auto payload from
//! `aac/driver/project_session.at` (`op`, `rc`, `seq`, `token`, `hold`,
//! `checked`, `applied`, `stats`, `current`, `result`, `publish` lines and
//! the exact `M4PC-AUTO/1` projection between `---check---`/`---end---`)
//! followed by host records `tool-sources`, `frontend`, `elapsed-ms`,
//! `snapshot-dir` and `executed` (cumulative real check count of this host
//! process).
//!
//! Run/prepare rules and the complete hold/publication contract are in
//! `docs/guides/m5-project-session.md`.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;

use ace_aac_syntax_conformance::m4_profiles::{assemble_profile_files, fixture_profile_files};

const PROTOCOL: &str = "M5PS/1";
pub const REQUEST_VERSION: i64 = 1;
pub const MAX_FRAME_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_FILES: usize = 64;
pub const MAX_FILE_BYTES: usize = 524_288;
pub const MAX_TOTAL_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_NAME_BYTES: usize = 128;
pub const MAX_TOKEN_BYTES: usize = 64;
const PROBES: [&str; 6] = ["shift", "owner", "utf8", "past", "file", "row"];

/// The configurations a prepared frontend can be bound to (PLAN-1454 SD-01,
/// same table as the 1440 single entry and the shared M4PC/1 request frame).
pub const CONFIGS: &[(&str, &str)] = &[
    ("rules-v1", "aac"),
    ("rules-age-component-v1", "age-component"),
    ("rules-age-package-v1", "age-package"),
];
pub const DEFAULT_CONFIG: &str = "rules-v1";

/// The locked grammar profile of a configuration identifier.
pub fn profile_of(config: &str) -> Option<&'static str> {
    CONFIGS
        .iter()
        .find(|(id, _)| *id == config)
        .map(|(_, profile)| *profile)
}

/// The `config` line of a manifest; a manifest without one is the original
/// `rules-v1`.
fn manifest_config(manifest: &str) -> String {
    manifest
        .lines()
        .filter_map(|l| l.split_once('\t'))
        .find(|(k, _)| *k == "config")
        .map(|(_, v)| v.to_string())
        .unwrap_or_else(|| DEFAULT_CONFIG.to_string())
}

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

fn file_name(field: &[u8]) -> Result<String, &'static str> {
    let s = text(field)?;
    let plain = s.len() <= MAX_NAME_BYTES
        && s.len() > 3
        && s.ends_with(".at")
        && !s.starts_with('.')
        && !s.contains("..")
        && s.bytes()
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
// Request model
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileDoc {
    pub name: String,
    pub version: i64,
    pub epoch: i64,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckReq {
    pub id: String,
    pub package: String,
    pub entry: String,
    pub config: String,
    pub frontend: String,
    pub probe: String,
    pub files: Vec<FileDoc>,
}

impl CheckReq {
    pub fn body(&self) -> Vec<u8> {
        let mut out = Vec::new();
        record_req(&mut out, self, b"");
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurReq {
    pub entry: String,
    pub config: String,
    pub frontend: String,
    pub files: Vec<FileDoc>,
}

impl CurReq {
    pub fn body(&self) -> Vec<u8> {
        let mut out = Vec::new();
        record_cur(&mut out, self, b"cur-");
        out
    }
}

fn record_req(out: &mut Vec<u8>, req: &CheckReq, _prefix: &[u8]) {
    let version = REQUEST_VERSION.to_string();
    let count = req.files.len().to_string();
    push_line(out, &[b"version", version.as_bytes()]);
    push_line(out, &[b"request", req.id.as_bytes()]);
    push_line(out, &[b"package", req.package.as_bytes()]);
    push_line(out, &[b"entry", req.entry.as_bytes()]);
    push_line(out, &[b"config", req.config.as_bytes()]);
    push_line(out, &[b"frontend", req.frontend.as_bytes()]);
    if req.probe != "none" {
        push_line(out, &[b"probe", req.probe.as_bytes()]);
    }
    push_line(out, &[b"files", count.as_bytes()]);
    for f in &req.files {
        let v = f.version.to_string();
        let e = f.epoch.to_string();
        push_line(
            out,
            &[b"file", f.name.as_bytes(), v.as_bytes(), e.as_bytes(), &f.bytes],
        );
    }
}

fn record_cur(out: &mut Vec<u8>, cur: &CurReq, prefix: &[u8]) {
    let key = |k: &str| -> Vec<u8> {
        let mut v = prefix.to_vec();
        v.extend_from_slice(k.as_bytes());
        v
    };
    let version = REQUEST_VERSION.to_string();
    let count = cur.files.len().to_string();
    push_line(out, &[&key("version"), version.as_bytes()]);
    push_line(out, &[&key("entry"), cur.entry.as_bytes()]);
    push_line(out, &[&key("config"), cur.config.as_bytes()]);
    push_line(out, &[&key("frontend"), cur.frontend.as_bytes()]);
    push_line(out, &[&key("files"), count.as_bytes()]);
    for f in &cur.files {
        let v = f.version.to_string();
        let e = f.epoch.to_string();
        push_line(
            out,
            &[
                &key("file"),
                f.name.as_bytes(),
                v.as_bytes(),
                e.as_bytes(),
                &f.bytes,
            ],
        );
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Op {
    pub kind: String,
    pub impl_id: Option<String>,
    pub key: Option<String>,
    pub token: Option<i64>,
    pub hold: Option<i64>,
    pub seq: Option<i64>,
    pub cancelled: bool,
    pub req: Option<CheckReq>,
    pub cur: Option<CurReq>,
}

fn validate_files(
    files: Vec<FileDoc>,
    entry: &str,
    declared_count: Option<i64>,
    prefix: &str,
) -> Result<Vec<FileDoc>, String> {
    let count = declared_count.ok_or_else(|| format!("{prefix}missing-files"))?;
    if count < 1 || count > MAX_FILES as i64 || count != files.len() as i64 {
        return Err(format!("{prefix}bad-file-count"));
    }
    let mut names = BTreeSet::new();
    let mut total = 0usize;
    for f in &files {
        if !names.insert(f.name.as_str()) {
            return Err(format!("{prefix}duplicate-file"));
        }
        if f.version < 1 {
            return Err(format!("{prefix}bad-version-number"));
        }
        if f.epoch < 1 {
            return Err(format!("{prefix}bad-epoch"));
        }
        if f.bytes.len() > MAX_FILE_BYTES {
            return Err(format!("{prefix}file-too-large"));
        }
        total += f.bytes.len();
    }
    if total > MAX_TOTAL_BYTES {
        return Err(format!("{prefix}too-large"));
    }
    file_name(entry.as_bytes())?;
    if !names.contains(entry) {
        return Err(format!("{prefix}missing-entry"));
    }
    Ok(files)
}

fn finish_check_req(
    version: Option<i64>,
    req_map: &BTreeMap<String, String>,
    files: Vec<FileDoc>,
    files_count: Option<i64>,
) -> Result<CheckReq, String> {
    if version != Some(REQUEST_VERSION) {
        return Err("bad-request-version".into());
    }
    let need = |name: &str| -> Result<String, String> {
        req_map
            .get(name)
            .cloned()
            .ok_or_else(|| format!("missing-{name}"))
    };
    let req = CheckReq {
        id: need("request")?,
        package: need("package")?,
        entry: need("entry")?,
        config: need("config")?,
        frontend: need("frontend")?,
        probe: req_map.get("probe").cloned().unwrap_or_else(|| "none".into()),
        files: Vec::new(),
    };
    if !is_hex64(&req.frontend) {
        return Err("bad-frontend".into());
    }
    if req.probe != "none" && !PROBES.contains(&req.probe.as_str()) {
        return Err("bad-probe".into());
    }
    let files = validate_files(files, &req.entry, files_count, "")?;
    Ok(CheckReq { files, ..req })
}

fn finish_cur_req(
    version: Option<i64>,
    cur_map: &BTreeMap<String, String>,
    files: Vec<FileDoc>,
    files_count: Option<i64>,
) -> Result<CurReq, String> {
    if version != Some(REQUEST_VERSION) {
        return Err("cur-bad-version".into());
    }
    let need = |name: &str| -> Result<String, String> {
        let key = format!("cur-{name}");
        cur_map
            .get(&key)
            .cloned()
            .ok_or_else(|| format!("missing-cur-{name}"))
    };
    let cur = CurReq {
        entry: need("entry")?,
        config: need("config")?,
        frontend: need("frontend")?,
        files: Vec::new(),
    };
    if !is_hex64(&cur.frontend) {
        return Err("cur-bad-frontend".into());
    }
    let files = validate_files(files, &cur.entry, files_count, "cur-")?;
    Ok(CurReq { files, ..cur })
}

pub fn parse_op_body(body: &[u8]) -> Result<Op, String> {
    let mut op_map: BTreeMap<String, String> = BTreeMap::new();
    let mut req_map: BTreeMap<String, String> = BTreeMap::new();
    let mut cur_map: BTreeMap<String, String> = BTreeMap::new();
    let mut version: Option<i64> = None;
    let mut cur_version: Option<i64> = None;
    let mut files: Vec<FileDoc> = Vec::new();
    let mut cur_files: Vec<FileDoc> = Vec::new();
    let mut files_count: Option<i64> = None;
    let mut cur_files_count: Option<i64> = None;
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
            "op" | "impl" | "key" => {
                if f.len() != 2 || op_map.insert(key.clone(), token(&f[1])?).is_some() {
                    return Err(format!("duplicate-{key}"));
                }
            }
            "token" | "hold" | "seq" | "cancel" => {
                if f.len() != 2 {
                    return Err(format!("bad-{key}-record"));
                }
                let n = number(&f[1])?;
                let name = match key.as_str() {
                    "token" => {
                        if n < 1 {
                            return Err("bad-token".into());
                        }
                        "token"
                    }
                    "hold" => {
                        if n < 1 {
                            return Err("bad-hold".into());
                        }
                        "hold"
                    }
                    "seq" => {
                        if n < 1 {
                            return Err("bad-seq".into());
                        }
                        "seq"
                    }
                    _ => {
                        if n > 1 {
                            return Err("bad-cancel".into());
                        }
                        "cancel"
                    }
                };
                if op_map.insert(name.to_string(), n.to_string()).is_some() {
                    return Err(format!("duplicate-{name}"));
                }
            }
            "version" => {
                if version.replace(number(&f[1])?).is_some() {
                    return Err("duplicate-version".into());
                }
            }
            "request" | "package" | "entry" | "config" | "frontend" | "probe" => {
                if f.len() != 2 || req_map.insert(key.clone(), token(&f[1])?).is_some() {
                    return Err(format!("duplicate-{key}"));
                }
            }
            "files" => {
                if f.len() != 2 || files_count.replace(number(&f[1])?).is_some() {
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
            "cur-version" => {
                if cur_version.replace(number(&f[1])?).is_some() {
                    return Err("duplicate-cur-version".into());
                }
            }
            "cur-entry" | "cur-config" | "cur-frontend" => {
                if f.len() != 2 || cur_map.insert(key.clone(), token(&f[1])?).is_some() {
                    return Err(format!("duplicate-{key}"));
                }
            }
            "cur-files" => {
                if f.len() != 2 || cur_files_count.replace(number(&f[1])?).is_some() {
                    return Err("cur-bad-file-count".into());
                }
            }
            "cur-file" => {
                if f.len() != 5 {
                    return Err("cur-bad-file-record".into());
                }
                cur_files.push(FileDoc {
                    name: file_name(&f[1])?,
                    version: number(&f[2])?,
                    epoch: number(&f[3])?,
                    bytes: f[4].clone(),
                });
            }
            _ => return Err("unknown-field".into()),
        }
    }
    let kind = op_map.get("op").cloned().ok_or("missing-op")?;
    let allowed = [
        "open",
        "submit",
        "check",
        "complete",
        "cancel",
        "hold",
        "read_current",
        "read_hold",
        "release",
        "reset",
        "close",
        "stats",
        "world_reset",
    ];
    if !allowed.contains(&kind.as_str()) {
        return Err("bad-op".into());
    }
    let has_req = version.is_some()
        || !req_map.is_empty()
        || files_count.is_some()
        || !files.is_empty();
    let has_cur = cur_version.is_some()
        || !cur_map.is_empty()
        || cur_files_count.is_some()
        || !cur_files.is_empty();
    let has = |name: &str| op_map.contains_key(name);
    let mut allowed_op: Vec<&str> = vec!["op"];
    match kind.as_str() {
        "open" => allowed_op.extend(["key", "impl"]),
        "submit" | "check" => allowed_op.extend(["token", "impl"]),
        "complete" => allowed_op.extend(["token", "impl", "seq", "cancel"]),
        "cancel" | "reset" | "close" | "hold" | "read_current" => {
            allowed_op.extend(["token", "impl"])
        }
        "read_hold" => allowed_op.extend(["hold", "impl"]),
        "release" => allowed_op.extend(["token", "impl", "hold"]),
        "stats" | "world_reset" => {}
        _ => {}
    }
    for k in op_map.keys() {
        if !allowed_op.contains(&k.as_str()) {
            return Err("unexpected-field".into());
        }
    }
    let require = |name: &str| -> Result<(), String> {
        if has(name) {
            Ok(())
        } else {
            Err(match name {
                "key" => "missing-key".into(),
                "impl" => "missing-impl".into(),
                "token" => "missing-token".into(),
                "hold" => "missing-hold".into(),
                "seq" => "missing-seq".into(),
                _ => "missing-field".into(),
            })
        }
    };
    let mut req = None;
    let mut cur = None;
    match kind.as_str() {
        "open" => {
            require("key")?;
            require("impl")?;
            if has_req || has_cur {
                return Err("unexpected-field".into());
            }
        }
        "submit" | "check" => {
            require("token")?;
            require("impl")?;
            if !has_req {
                return Err("missing-request".into());
            }
            if has_cur {
                return Err("unexpected-field".into());
            }
            req = Some(finish_check_req(version, &req_map, files, files_count)?);
        }
        "complete" => {
            require("token")?;
            require("impl")?;
            require("seq")?;
            if !has_req {
                return Err("missing-request".into());
            }
            if !has_cur {
                return Err("missing-current".into());
            }
            req = Some(finish_check_req(version, &req_map, files, files_count)?);
            cur = Some(finish_cur_req(
                cur_version,
                &cur_map,
                cur_files,
                cur_files_count,
            )?);
        }
        "cancel" | "reset" | "close" | "hold" | "read_current" => {
            require("token")?;
            require("impl")?;
            if has_req || has_cur {
                return Err("unexpected-field".into());
            }
        }
        "read_hold" => {
            require("hold")?;
            require("impl")?;
            if has_req || has_cur {
                return Err("unexpected-field".into());
            }
        }
        "release" => {
            require("token")?;
            require("impl")?;
            require("hold")?;
            if has_req || has_cur {
                return Err("unexpected-field".into());
            }
        }
        "stats" | "world_reset" => {
            if has_req || has_cur {
                return Err("unexpected-field".into());
            }
        }
        _ => return Err("bad-op".into()),
    }
    let num_of = |name: &str| -> Option<i64> {
        op_map
            .get(name)
            .and_then(|s| s.parse::<i64>().ok())
    };
    Ok(Op {
        cancelled: op_map.get("cancel").map(String::as_str) == Some("1"),
        kind,
        impl_id: op_map.get("impl").cloned(),
        key: op_map.get("key").cloned(),
        token: num_of("token"),
        hold: num_of("hold"),
        seq: num_of("seq"),
        req,
        cur,
    })
}

// ---------------------------------------------------------------------------
// The native Auto session driver: closure, prepare, load, run
// ---------------------------------------------------------------------------

const SOURCE_CATALOG: &str = include_str!("../../../aac/source/source_catalog.at");
const SOURCE_POSITION: &str = include_str!("../../../aac/source/source_position.at");
const SEMANTIC_TREE: &str = include_str!("../../../aac/semantics/semantic_tree.at");
const PROJECT_DIAGNOSTICS: &str = include_str!("../../../aac/source/project_diagnostics.at");
const CHECK_RESPONSE: &str = include_str!("../../../aac/source/check_response.at");
const CHECKED_EVENT: &str = include_str!("../../../aac/hir/checked_event.at");
const CHECK_DRIVER: &str = include_str!("../../../aac/driver/project_check.at");
const CHECK_SESSION: &str = include_str!("../../../aac/driver/check_session.at");
const SESSION_DRIVER: &str = include_str!("../../../aac/driver/project_session.at");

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
    mods.push(("check_session.at".into(), CHECK_SESSION.to_string()));
    mods.push(("project_check.at".into(), CHECK_DRIVER.to_string()));
    mods.push(("main.at".into(), SESSION_DRIVER.to_string()));
    retain_reachable_app_files(mods)
}

pub fn sources_identity(config: &str) -> String {
    let mut mods = closure_sources(config);
    mods.sort_by(|a, b| a.0.cmp(&b.0));
    let mut frame = String::from("m5ps/sources/1|");
    for (name, src) in &mods {
        frame.push_str(&format!(
            "{name}:{}:{}|",
            src.len(),
            blake3::hash(src.as_bytes()).to_hex()
        ));
    }
    blake3::hash(frame.as_bytes()).to_hex().to_string()
}

fn frontend_identity(manifest: &str) -> String {
    blake3::hash(format!("m5ps/native-frontend/1|{manifest}").as_bytes())
        .to_hex()
        .to_string()
}

pub fn prepare(out: &Path, config: &str) -> Result<String, String> {
    if profile_of(config).is_none() {
        return Err(format!("config-unknown {config}"));
    }
    if out.exists() {
        return Err(format!("{} already exists", out.display()));
    }
    let mods = closure_sources(config);
    let program = ace_aac_syntax_conformance::m4_native::native_program("m5ps", &mods)?;
    let exe_bytes = std::fs::read(&program.exe).map_err(|e| format!("read driver: {e}"))?;
    std::fs::create_dir(out).map_err(|e| format!("create {}: {e}", out.display()))?;
    let mut manifest = String::from("m5ps-frontend/1\n");
    manifest.push_str("sources\t");
    manifest.push_str(&sources_identity(config));
    manifest.push_str(&format!("\nconfig\t{config}\n"));
    manifest.push_str("entry\tmain\n");
    manifest.push_str(&format!(
        "exe\t{}\t{}\n",
        exe_bytes.len(),
        blake3::hash(&exe_bytes).to_hex()
    ));
    let identity = frontend_identity(&manifest);
    let driver = out.join("session-driver");
    std::fs::write(&driver, &exe_bytes).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(&driver).map_err(|e| e.to_string())?.permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&driver, perms).map_err(|e| e.to_string())?;
    }
    std::fs::write(out.join("MANIFEST"), &manifest).map_err(|e| e.to_string())?;
    std::fs::write(out.join("IDENTITY"), format!("{identity}\n")).map_err(|e| e.to_string())?;
    Ok(identity)
}

#[derive(Debug, Clone)]
pub struct Frontend {
    pub identity: String,
    /// The configuration this package is bound to (`config` in its manifest).
    pub config: String,
    pub sources: String,
    pub exe: PathBuf,
}

impl Frontend {
    pub fn load(dir: &Path) -> Result<Frontend, String> {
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
        let mut sources = String::new();
        let mut entry = String::new();
        let mut exe_len = 0usize;
        let mut exe_digest = String::new();
        for line in manifest.lines().skip(1) {
            let f: Vec<&str> = line.split('\t').collect();
            match f.first().copied() {
                Some("sources") if f.len() == 2 => sources = f[1].to_string(),
                Some("config") if f.len() == 2 => {}
                Some("entry") if f.len() == 2 => entry = f[1].to_string(),
                Some("exe") if f.len() == 3 => {
                    exe_len = f[1].parse().map_err(|_| "frontend-corrupt")?;
                    exe_digest = f[2].to_string();
                }
                _ => {}
            }
        }
        if entry != "main" || !is_hex64(&sources) || !is_hex64(&exe_digest) {
            return Err("frontend-corrupt".into());
        }
        let exe = dir.join("session-driver");
        let bytes = std::fs::read(&exe).map_err(|_| "frontend-missing")?;
        if bytes.len() != exe_len || blake3::hash(&bytes).to_hex().as_str() != exe_digest {
            return Err("frontend-corrupt".into());
        }
        if sources != sources_identity(&config) {
            return Err("frontend-stale".into());
        }
        Ok(Frontend {
            identity,
            config,
            sources,
            exe,
        })
    }

    fn run(&self, work: &Path, env: &BTreeMap<&'static str, String>, out: &Path) -> Result<String, String> {
        let _ = std::fs::remove_file(out);
        let speech = run_driver(&self.exe, work, env)?;
        let _ = speech;
        let payload = std::fs::read_to_string(out).map_err(|_| "driver-no-output")?;
        if payload.is_empty() {
            return Err("driver-empty-output".into());
        }
        Ok(payload)
    }
}

fn run_driver(
    exe: &Path,
    work: &Path,
    env: &BTreeMap<&'static str, String>,
) -> Result<String, String> {
    let mut command = Command::new(exe);
    command.current_dir(work);
    command.stdin(Stdio::null());
    command.stdout(Stdio::piped());
    command.stderr(Stdio::piped());
    for (k, v) in env {
        command.env(k, v);
    }
    let run = command.output().map_err(|e| format!("driver-spawn {e}"))?;
    let speech = format!(
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    if run.status.code() != Some(0) {
        return Err(format!("driver-exit {:?}", run.status.code()));
    }
    if speech.contains("trap:") {
        return Err("driver-trap".into());
    }
    Ok(speech)
}

// ---------------------------------------------------------------------------
// Response frame
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Ok,
    Rejected,
    Failed,
}

impl Status {
    pub fn name(self) -> &'static str {
        match self {
            Status::Ok => "ok",
            Status::Rejected => "rejected",
            Status::Failed => "failed",
        }
    }
}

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
// The long-lived session host
// ---------------------------------------------------------------------------

const ENV_KEYS: &[&str] = &[
    "AAC1458_OP",
    "AAC1458_STATE",
    "AAC1458_OUT",
    "AAC1458_KEY",
    "AAC1458_TOKEN",
    "AAC1458_HOLD",
    "AAC1458_IMPL",
    "AAC1458_SEQ",
    "AAC1458_CANCELLED",
    "AAC1458_DIR",
    "AAC1458_CUR_DIR",
    "AAC1458_PACKAGE",
    "AAC1458_REQUEST",
    "AAC1458_ENTRY",
    "AAC1458_CONFIG",
    "AAC1458_FRONTEND",
    "AAC1458_PROFILE",
    "AAC1458_INVENTORY",
    "AAC1458_VERSIONS",
    "AAC1458_EPOCHS",
    "AAC1458_DIGESTS",
    "AAC1458_PROBE",
    "AAC1458_CUR_INVENTORY",
    "AAC1458_CUR_VERSIONS",
    "AAC1458_CUR_EPOCHS",
    "AAC1458_CUR_ENTRY",
    "AAC1458_CUR_CONFIG",
    "AAC1458_CUR_FRONTEND",
    "AAC1458_CUR_DIGESTS",
];

fn empty_env() -> BTreeMap<&'static str, String> {
    ENV_KEYS.iter().map(|k| (*k, String::new())).collect()
}

fn files_digests(files: &[FileDoc]) -> String {
    files
        .iter()
        .map(|f| blake3::hash(&f.bytes).to_hex().to_string())
        .collect::<Vec<_>>()
        .join(",")
}

fn files_names(files: &[FileDoc]) -> String {
    files
        .iter()
        .map(|f| f.name.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

fn files_versions(files: &[FileDoc]) -> String {
    files
        .iter()
        .map(|f| f.version.to_string())
        .collect::<Vec<_>>()
        .join(",")
}

fn files_epochs(files: &[FileDoc]) -> String {
    files
        .iter()
        .map(|f| f.epoch.to_string())
        .collect::<Vec<_>>()
        .join(",")
}

fn write_snapshot(dir: &Path, files: &[FileDoc]) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("snapshot-dir {e}"))?;
    for f in files {
        std::fs::write(dir.join(&f.name), &f.bytes).map_err(|e| format!("snapshot-write {e}"))?;
    }
    Ok(())
}

fn fill_req_env(env: &mut BTreeMap<&'static str, String>, req: &CheckReq) {
    env.insert("AAC1458_PACKAGE", req.package.clone());
    env.insert("AAC1458_REQUEST", req.id.clone());
    env.insert("AAC1458_ENTRY", req.entry.clone());
    env.insert("AAC1458_CONFIG", req.config.clone());
    env.insert("AAC1458_FRONTEND", req.frontend.clone());
    env.insert("AAC1458_INVENTORY", files_names(&req.files));
    env.insert("AAC1458_VERSIONS", files_versions(&req.files));
    env.insert("AAC1458_EPOCHS", files_epochs(&req.files));
    env.insert("AAC1458_DIGESTS", files_digests(&req.files));
    env.insert("AAC1458_PROBE", req.probe.clone());
}

fn fill_cur_env(env: &mut BTreeMap<&'static str, String>, cur: &CurReq) {
    env.insert("AAC1458_CUR_INVENTORY", files_names(&cur.files));
    env.insert("AAC1458_CUR_VERSIONS", files_versions(&cur.files));
    env.insert("AAC1458_CUR_EPOCHS", files_epochs(&cur.files));
    env.insert("AAC1458_CUR_ENTRY", cur.entry.clone());
    env.insert("AAC1458_CUR_CONFIG", cur.config.clone());
    env.insert("AAC1458_CUR_FRONTEND", cur.frontend.clone());
    env.insert("AAC1458_CUR_DIGESTS", files_digests(&cur.files));
}

struct Host {
    frontend: Frontend,
    work: PathBuf,
    state: PathBuf,
    out: PathBuf,
    snaps: u64,
    executions: u64,
}

impl Host {
    fn snapshot_dir(&mut self, tag: &str) -> PathBuf {
        self.snaps += 1;
        self.work.join(format!("snap-{}-{tag}", self.snaps))
    }

    fn auto_check_count(payload: &str) -> u64 {
        for line in payload.lines() {
            if let Some(v) = line.strip_prefix("checked\t") {
                if v.trim() == "1" {
                    return 1;
                }
            }
        }
        0
    }

    fn handle(&mut self, op: &Op, started: Instant) -> (Status, String, String) {
        let mut env = empty_env();
        env.insert("AAC1458_OP", op.kind.clone());
        env.insert("AAC1458_STATE", self.state.to_string_lossy().into_owned());
        env.insert("AAC1458_OUT", self.out.to_string_lossy().into_owned());
        if let Some(v) = &op.impl_id {
            env.insert("AAC1458_IMPL", v.clone());
        }
        if let Some(v) = &op.key {
            env.insert("AAC1458_KEY", v.clone());
        }
        if let Some(v) = op.token {
            env.insert("AAC1458_TOKEN", v.to_string());
        }
        if let Some(v) = op.hold {
            env.insert("AAC1458_HOLD", v.to_string());
        }
        if let Some(v) = op.seq {
            env.insert("AAC1458_SEQ", v.to_string());
        }
        if op.cancelled {
            env.insert("AAC1458_CANCELLED", "1".into());
        }
        env.insert(
            "AAC1458_PROFILE",
            profile_of(&self.frontend.config).unwrap_or("aac").to_string(),
        );
        // the single check entry refuses an unknown configuration, a
        // configuration this package was not prepared for and an unknown
        // package before materializing anything; the session entry keeps the
        // same rules for every result snapshot it is asked to check
        if let Some(req) = &op.req {
            if profile_of(&req.config).is_none() {
                return (Status::Rejected, "config-unknown".into(), String::new());
            }
            if req.config != self.frontend.config {
                return (Status::Rejected, "config-mismatch".into(), String::new());
            }
            if req.frontend != self.frontend.identity {
                return (Status::Rejected, "frontend-unknown".into(), String::new());
            }
        }
        let mut cleanup: Vec<PathBuf> = Vec::new();
        let result = (|| -> Result<String, String> {
            match op.kind.as_str() {
                "submit" => {
                    let req = op.req.as_ref().expect("parsed submit");
                    let dir = self.snapshot_dir("req");
                    write_snapshot(&dir, &req.files)?;
                    cleanup.push(dir.clone());
                    env.insert("AAC1458_DIR", dir.to_string_lossy().into_owned());
                    fill_req_env(&mut env, req);
                }
                "check" => {
                    let req = op.req.as_ref().expect("parsed check");
                    let dir = self.snapshot_dir("req");
                    write_snapshot(&dir, &req.files)?;
                    cleanup.push(dir.clone());
                    let d = dir.to_string_lossy().into_owned();
                    env.insert("AAC1458_DIR", d.clone());
                    env.insert("AAC1458_CUR_DIR", d);
                    fill_req_env(&mut env, req);
                    fill_cur_env(
                        &mut env,
                        &CurReq {
                            entry: req.entry.clone(),
                            config: req.config.clone(),
                            frontend: req.frontend.clone(),
                            files: req.files.clone(),
                        },
                    );
                }
                "complete" => {
                    let req = op.req.as_ref().expect("parsed complete result");
                    let cur = op.cur.as_ref().expect("parsed complete current");
                    let rdir = self.snapshot_dir("result");
                    let cdir = self.snapshot_dir("current");
                    write_snapshot(&rdir, &req.files)?;
                    write_snapshot(&cdir, &cur.files)?;
                    cleanup.push(rdir.clone());
                    cleanup.push(cdir.clone());
                    env.insert("AAC1458_DIR", rdir.to_string_lossy().into_owned());
                    env.insert("AAC1458_CUR_DIR", cdir.to_string_lossy().into_owned());
                    fill_req_env(&mut env, req);
                    fill_cur_env(&mut env, cur);
                }
                _ => {}
            }
            let payload = self
                .frontend
                .run(&self.work, &env, &self.out)
                .map_err(|e| e)?;
            Ok(payload)
        })();
        for dir in cleanup {
            let _ = std::fs::remove_dir_all(&dir);
        }
        match result {
            Ok(mut payload) => {
                self.executions += Self::auto_check_count(&payload);
                let elapsed = started.elapsed().as_millis();
                payload.push_str(&format!(
                    "tool-sources\t{}\nfrontend\t{}\nelapsed-ms\t{}\nsnapshot-dir\tremoved\nexecuted\t{}\n",
                    self.frontend.sources, self.frontend.identity, elapsed, self.executions
                ));
                (Status::Ok, "ok".into(), payload)
            }
            Err(code) => (
                Status::Failed,
                code.clone(),
                format!("failure\t{code}\n"),
            ),
        }
    }
}

fn default_snap_root() -> PathBuf {
    std::env::var_os("AUTO_PLAN_ARTIFACTS")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
}

fn read_header(reader: &mut dyn BufRead) -> Result<Option<String>, String> {
    let mut line = Vec::new();
    loop {
        let mut one = [0u8; 1];
        let n = reader.read(&mut one).map_err(|_| "read")?;
        if n == 0 {
            if line.is_empty() {
                return Ok(None);
            }
            return Err("bad-frame".into());
        }
        if one[0] == b'\n' {
            break;
        }
        line.push(one[0]);
        if line.len() > 64 {
            return Err("bad-frame".into());
        }
    }
    let s = String::from_utf8(line).map_err(|_| "bad-frame")?;
    Ok(Some(s))
}

fn serve(frontend_dir: &Path, snap_root: Option<&Path>, input: &mut dyn BufRead, out: &mut dyn Write, log: &mut dyn Write) -> i32 {
    let frontend = match Frontend::load(frontend_dir) {
        Ok(f) => f,
        Err(code) => {
            let _ = writeln!(log, "m5-project-session: {}", code);
            let _ = out.write_all(&frame(Status::Failed, &code, b""));
            let _ = out.flush();
            return 3;
        }
    };
    let root = snap_root.unwrap_or(&default_snap_root()).to_path_buf();
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let work = root.join(format!("m5ps-{}-{}", std::process::id(), stamp));
    if std::fs::create_dir_all(&work).is_err() {
        let _ = out.write_all(&frame(Status::Failed, "snapshot-dir", b""));
        let _ = out.flush();
        return 3;
    }
    let host = Host {
        frontend,
        state: work.join("state"),
        out: work.join("out"),
        work: work.clone(),
        snaps: 0,
        executions: 0,
    };
    struct WorkGuard(PathBuf);
    impl Drop for WorkGuard {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let _guard = WorkGuard(work);
    let mut host = host;
    let mut hit = 0u64;
    loop {
        let header = match read_header(input) {
            Ok(Some(h)) => h,
            Ok(None) => break,
            Err(code) => {
                let _ = out.write_all(&frame(Status::Rejected, &code, b""));
                let _ = out.flush();
                break;
            }
        };
        let parts: Vec<&str> = header.split(' ').collect();
        let digits = parts.len() == 3
            && parts[0] == PROTOCOL
            && parts[1] == "request"
            && !parts[2].is_empty()
            && parts[2].bytes().all(|b| b.is_ascii_digit());
        if !digits {
            let _ = out.write_all(&frame(Status::Rejected, "bad-frame", b""));
            let _ = out.flush();
            break;
        }
        let len: usize = parts[2].parse().unwrap_or(usize::MAX);
        if len > MAX_FRAME_BYTES {
            let _ = out.write_all(&frame(Status::Rejected, "frame-too-large", b""));
            let _ = out.flush();
            break;
        }
        let mut body = vec![0u8; len];
        if input.read_exact(&mut body).is_err() {
            let _ = out.write_all(&frame(Status::Rejected, "frame-truncated", b""));
            let _ = out.flush();
            break;
        }
        hit += 1;
        let started = Instant::now();
        let response = match parse_op_body(&body) {
            Err(code) => (Status::Rejected, code, String::new()),
            Ok(op) => host.handle(&op, started),
        };
        let (status, code, payload) = response;
        let _ = out.write_all(&frame(status, &code, payload.as_bytes()));
        let _ = out.flush();
        let _ = writeln!(
            log,
            "m5-project-session: request {hit} {} {code} ({} ms, checks={})",
            status.name(),
            started.elapsed().as_millis(),
            host.executions
        );
    }
    0
}

fn usage() -> i32 {
    eprintln!("usage: m5-project-session prepare --out <new-directory> [--config <id>]");
    eprintln!("       m5-project-session serve --frontend <directory> [--snap-root <directory>]");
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
                eprintln!("m5-project-session: config-unknown {config}");
                3
            } else {
                match prepare(&out, config) {
                    Ok(identity) => {
                        println!("{identity}");
                        0
                    }
                    Err(e) => {
                        eprintln!("m5-project-session: {e}");
                        3
                    }
                }
            }
        }
        Some("serve")
            if flag("--frontend").is_some()
                && args.len() >= 3
                && args.len() % 2 == 1
                && args[1..].chunks(2).all(|p| p[0] == "--frontend" || p[0] == "--snap-root") =>
        {
            let frontend = flag("--frontend").expect("checked above");
            let snap_root = flag("--snap-root");
            serve(
                &frontend,
                snap_root.as_deref(),
                &mut std::io::BufReader::new(std::io::stdin().lock()),
                &mut std::io::stdout().lock(),
                &mut std::io::stderr().lock(),
            )
        }
        _ => usage(),
    };
    std::process::exit(code);
}

#[cfg(test)]
mod tests {
    //! Every case runs the REAL built examples (`M5PS_TOOL` / `M4PC_TOOL`)
    //! against prepared frontend directories (`M5PS_FRONTEND` /
    //! `M4PC_FRONTEND`). Nothing is compiled inside a test body: a missing or
    //! stale input is a NAMED preparation failure. The prepared session driver
    //! runs a project check in milliseconds, so each case stays well under the
    //! ten-second gate.

    use super::*;
    use std::io::Read;
    use std::process::{Child, ChildStdin, ChildStdout};
    use std::sync::atomic::Ordering;
    use std::sync::{Arc, Mutex, OnceLock};

    const MAIN_GOOD: &str = "use ws.util.hello\nfn main() int { return hello() }\n";
    const MAIN_BAD: &str = "use ws.util.hello\nfn main() int { return nosuch_main }\n";
    const UTIL_GOOD: &str = "pub fn hello() int { return 1 }\n";
    const UTIL_BAD: &str = "pub fn hello() int { return nosuch }\n";
    const UTIL_BAD_2: &str = "pub fn hello() int { return also_bad }\n";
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

    fn range_of(text: &str, token: &str) -> (i64, i64) {
        let start = text
            .find(token)
            .unwrap_or_else(|| panic!("{token:?} not in text"));
        (start as i64, (start + token.len()) as i64)
    }

    fn scratch(tag: &str) -> PathBuf {
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = default_snap_root().join(format!(
            "m5ps-test-{tag}-{}-{stamp}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn prepared_session() -> (PathBuf, PathBuf, String) {
        static PREPARED: OnceLock<(PathBuf, PathBuf, String)> = OnceLock::new();
        PREPARED
            .get_or_init(|| {
                let tool = std::env::var_os("M5PS_TOOL").map(PathBuf::from).unwrap_or_else(|| {
                    panic!(
                        "PREPARATION MISSING: M5PS_TOOL is unset; run `cargo build --offline \
                         -p ace-aac-syntax-conformance --features m4-generated-driver \
                         --example m5-project-session` and point it at the built binary"
                    )
                });
                let frontend = std::env::var_os("M5PS_FRONTEND")
                    .map(PathBuf::from)
                    .unwrap_or_else(|| {
                        panic!(
                            "PREPARATION MISSING: M5PS_FRONTEND is unset; run \
                             `m5-project-session prepare --out <new-directory>` and point it \
                             at that directory"
                        )
                    });
                assert!(tool.is_file(), "PREPARATION MISSING: {}", tool.display());
                let fe = Frontend::load(&frontend)
                    .unwrap_or_else(|e| panic!("PREPARATION MISSING/STALE: {e}"));
                assert_eq!(
                    fe.config, DEFAULT_CONFIG,
                    "PREPARATION STALE: expected the {DEFAULT_CONFIG} frontend, got {}",
                    fe.config
                );
                assert_eq!(
                    fe.sources,
                    sources_identity(&fe.config),
                    "PREPARATION STALE: the session frontend was prepared from other sources"
                );
                (tool, frontend, fe.identity)
            })
            .clone()
    }

    fn prepared_session_component() -> (PathBuf, PathBuf, String) {
        static PREPARED: OnceLock<(PathBuf, PathBuf, String)> = OnceLock::new();
        PREPARED
            .get_or_init(|| {
                let (tool, _, _) = prepared_session();
                let frontend = std::env::var_os("M5PS_COMPONENT_FRONTEND")
                    .map(PathBuf::from)
                    .unwrap_or_else(|| {
                        panic!(
                            "PREPARATION MISSING: M5PS_COMPONENT_FRONTEND is unset; run \
                             `m5-project-session prepare --out <new-directory> --config \
                             rules-age-component-v1` and point it at that directory"
                        )
                    });
                let fe = Frontend::load(&frontend)
                    .unwrap_or_else(|e| panic!("PREPARATION MISSING/STALE: {e}"));
                assert_eq!(
                    fe.config, "rules-age-component-v1",
                    "PREPARATION STALE: expected the rules-age-component-v1 frontend, got {}",
                    fe.config
                );
                assert_eq!(
                    fe.sources,
                    sources_identity(&fe.config),
                    "PREPARATION STALE: the component session frontend was prepared from other \
                     sources"
                );
                (tool, frontend, fe.identity)
            })
            .clone()
    }

    fn prepared_m4pc_component() -> (PathBuf, PathBuf, String) {
        static PREPARED: OnceLock<(PathBuf, PathBuf, String)> = OnceLock::new();
        PREPARED
            .get_or_init(|| {
                let (tool, _, _) = prepared_m4pc();
                let frontend = std::env::var_os("M4PC_COMPONENT_FRONTEND")
                    .map(PathBuf::from)
                    .unwrap_or_else(|| {
                        panic!(
                            "PREPARATION MISSING: M4PC_COMPONENT_FRONTEND is unset; run \
                             `m4-project-check prepare --out <new-directory> --config \
                             rules-age-component-v1` and point it at that directory"
                        )
                    });
                let manifest = std::fs::read_to_string(frontend.join("MANIFEST"))
                    .unwrap_or_else(|_| panic!("PREPARATION MISSING: {}", frontend.display()));
                let identity = std::fs::read_to_string(frontend.join("IDENTITY"))
                    .unwrap_or_else(|_| panic!("PREPARATION MISSING: {}", frontend.display()))
                    .trim()
                    .to_string();
                let want =
                    blake3::hash(format!("m4pc/frontend/1|{manifest}").as_bytes()).to_hex().to_string();
                assert_eq!(
                    want, identity,
                    "PREPARATION CORRUPT/STALE: the component frontend identity does not match \
                     its manifest"
                );
                assert!(is_hex64(&identity), "PREPARATION CORRUPT: bad identity");
                (tool, frontend, identity)
            })
            .clone()
    }

    fn prepared_m4pc() -> (PathBuf, PathBuf, String) {
        static PREPARED: OnceLock<(PathBuf, PathBuf, String)> = OnceLock::new();
        PREPARED
            .get_or_init(|| {
                let tool = std::env::var_os("M4PC_TOOL").map(PathBuf::from).unwrap_or_else(|| {
                    panic!(
                        "PREPARATION MISSING: M4PC_TOOL is unset; build the 1440 single \
                         entry (`--example m4-project-check`) and point it at the binary"
                    )
                });
                let frontend = std::env::var_os("M4PC_FRONTEND")
                    .map(PathBuf::from)
                    .unwrap_or_else(|| {
                        panic!(
                            "PREPARATION MISSING: M4PC_FRONTEND is unset; run \
                             `m4-project-check prepare --out <new-directory>` and point it \
                             at that directory"
                        )
                    });
                assert!(tool.is_file(), "PREPARATION MISSING: {}", tool.display());
                let manifest = std::fs::read_to_string(frontend.join("MANIFEST"))
                    .unwrap_or_else(|_| panic!("PREPARATION MISSING: {}", frontend.display()));
                let identity = std::fs::read_to_string(frontend.join("IDENTITY"))
                    .unwrap_or_else(|_| panic!("PREPARATION MISSING: {}", frontend.display()))
                    .trim()
                    .to_string();
                let want =
                    blake3::hash(format!("m4pc/frontend/1|{manifest}").as_bytes()).to_hex().to_string();
                assert_eq!(
                    want, identity,
                    "PREPARATION CORRUPT/STALE: the 1440 frontend identity does not match its manifest"
                );
                assert!(is_hex64(&identity), "PREPARATION CORRUPT: bad identity");
                (tool, frontend, identity)
            })
            .clone()
    }

    // -----------------------------------------------------------------------
    // Model/builders
    // -----------------------------------------------------------------------

    fn doc(name: &str, version: i64, epoch: i64, text: &str) -> FileDoc {
        FileDoc {
            name: name.to_string(),
            version,
            epoch,
            bytes: text.as_bytes().to_vec(),
        }
    }

    fn doc_bytes(name: &str, version: i64, epoch: i64, bytes: Vec<u8>) -> FileDoc {
        FileDoc {
            name: name.to_string(),
            version,
            epoch,
            bytes,
        }
    }

    fn mk_req(id: &str, frontend: &str, files: Vec<FileDoc>) -> CheckReq {
        let entry = files[0].name.clone();
        CheckReq {
            id: id.to_string(),
            package: "ws".into(),
            entry,
            config: "rules-v1".into(),
            frontend: frontend.to_string(),
            probe: "none".into(),
            files,
        }
    }

    fn cur_of(req: &CheckReq) -> CurReq {
        CurReq {
            entry: req.entry.clone(),
            config: req.config.clone(),
            frontend: req.frontend.clone(),
            files: req.files.clone(),
        }
    }

    fn cur_with(req: &CheckReq, entry: &str, config: &str, frontend: &str) -> CurReq {
        CurReq {
            entry: entry.to_string(),
            config: config.to_string(),
            frontend: frontend.to_string(),
            files: req.files.clone(),
        }
    }

    fn line(fields: &[&str]) -> Vec<u8> {
        let mut out = Vec::new();
        let bytes: Vec<&[u8]> = fields.iter().map(|s| s.as_bytes()).collect();
        push_line(&mut out, &bytes);
        out
    }

    fn body_open(key: &str, impl_id: &str) -> Vec<u8> {
        let mut b = line(&["op", "open"]);
        b.extend(line(&["key", key]));
        b.extend(line(&["impl", impl_id]));
        b
    }

    fn body_simple(op: &str, token: i64, impl_id: &str) -> Vec<u8> {
        let mut b = line(&["op", op]);
        b.extend(line(&["token", &token.to_string()]));
        b.extend(line(&["impl", impl_id]));
        b
    }

    fn body_with_req(op: &str, token: i64, impl_id: &str, req: &CheckReq) -> Vec<u8> {
        let mut b = line(&["op", op]);
        b.extend(line(&["token", &token.to_string()]));
        b.extend(line(&["impl", impl_id]));
        b.extend(req.body());
        b
    }

    fn body_complete(
        token: i64,
        impl_id: &str,
        seq: i64,
        req: &CheckReq,
        cur: &CurReq,
        cancel: bool,
    ) -> Vec<u8> {
        let mut b = line(&["op", "complete"]);
        b.extend(line(&["token", &token.to_string()]));
        b.extend(line(&["impl", impl_id]));
        b.extend(line(&["seq", &seq.to_string()]));
        if cancel {
            b.extend(line(&["cancel", "1"]));
        }
        b.extend(req.body());
        b.extend(cur.body());
        b
    }

    fn body_release(token: i64, impl_id: &str, hold: i64) -> Vec<u8> {
        let mut b = line(&["op", "release"]);
        b.extend(line(&["token", &token.to_string()]));
        b.extend(line(&["impl", impl_id]));
        b.extend(line(&["hold", &hold.to_string()]));
        b
    }

    fn body_read_hold(hold: i64, impl_id: &str) -> Vec<u8> {
        let mut b = line(&["op", "read_hold"]);
        b.extend(line(&["hold", &hold.to_string()]));
        b.extend(line(&["impl", impl_id]));
        b
    }

    fn body_none(op: &str) -> Vec<u8> {
        line(&["op", op])
    }

    fn m5_frame(body: &[u8]) -> Vec<u8> {
        let mut f = format!("{PROTOCOL} request {}\n", body.len()).into_bytes();
        f.extend_from_slice(body);
        f
    }

    fn m4_frame(req: &CheckReq) -> Vec<u8> {
        let body = req.body();
        let mut f = format!("M4PC/1 request {}\n", body.len()).into_bytes();
        f.extend_from_slice(&body);
        f
    }

    // -----------------------------------------------------------------------
    // Real session server process
    // -----------------------------------------------------------------------

    struct Resp {
        status: String,
        code: String,
        payload: String,
    }

    struct Server {
        child: Child,
        stdin: Option<ChildStdin>,
        stdout: std::io::BufReader<ChildStdout>,
    }

    impl Server {
        fn new(tool: &Path, frontend: &Path, snap_root: &Path) -> Server {
            use std::process::Stdio;
            let mut child = Command::new(tool)
                .arg("serve")
                .arg("--frontend")
                .arg(frontend)
                .arg("--snap-root")
                .arg(snap_root)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::inherit())
                .spawn()
                .unwrap_or_else(|e| panic!("spawn {}: {e}", tool.display()));
            let stdin = child.stdin.take();
            let stdout = std::io::BufReader::new(child.stdout.take().unwrap());
            Server {
                child,
                stdin,
                stdout,
            }
        }

        fn read_frame(&mut self) -> Result<(String, String, String), String> {
            let mut header = Vec::new();
            let n = self.stdout.read_until(b'\n', &mut header).map_err(|e| e.to_string())?;
            if n == 0 {
                return Err("eof".into());
            }
            if header.last() != Some(&b'\n') {
                return Err("bad-header".into());
            }
            header.pop();
            let h = String::from_utf8(header).map_err(|_| "bad-header")?;
            let f: Vec<&str> = h.split(' ').collect();
            if f.len() != 5 || f[0] != PROTOCOL || !is_hex64(f[4]) {
                return Err(format!("bad-header {h}"));
            }
            let len: usize = f[3].parse().map_err(|_| "bad-header")?;
            let mut body = vec![0u8; len];
            self.stdout.read_exact(&mut body).map_err(|_| "truncated")?;
            let mut trailer = Vec::new();
            self.stdout.read_until(b'\n', &mut trailer).map_err(|e| e.to_string())?;
            let want = format!("{PROTOCOL} end {}\n", &f[4][..16]);
            if trailer != want.as_bytes() {
                return Err("bad-trailer".into());
            }
            if blake3::hash(&body).to_hex().as_str() != f[4] {
                return Err("digest-mismatch".into());
            }
            Ok((
                f[1].to_string(),
                f[2].to_string(),
                String::from_utf8(body).map_err(|_| "unreadable")?,
            ))
        }

        fn send(&mut self, frame: &[u8]) -> Resp {
            self.stdin
                .as_mut()
                .expect("stdin")
                .write_all(frame)
                .expect("write frame");
            self.stdin.as_mut().expect("stdin").flush().unwrap();
            match self.read_frame() {
                Ok((status, code, payload)) => Resp {
                    status,
                    code,
                    payload,
                },
                Err(e) => panic!("session frame: {e}"),
            }
        }

        fn send_body(&mut self, body: &[u8]) -> Resp {
            self.send(&m5_frame(body))
        }

        fn finish(mut self) -> i32 {
            drop(self.stdin.take());
            self.child.wait().unwrap().code().unwrap_or(-1)
        }
    }

    // -----------------------------------------------------------------------
    // Payload parsers
    // -----------------------------------------------------------------------

    #[derive(Debug, Clone, PartialEq, Eq)]
    struct PubRow {
        index: i64,
        name: String,
        version: i64,
        count: i64,
    }

    #[derive(Debug, Clone)]
    struct SessionPayload {
        op: String,
        rc: i64,
        seq: i64,
        token: i64,
        hold: i64,
        checked: i64,
        applied: i64,
        stats: String,
        current: String,
        result: String,
        publishes: Vec<PubRow>,
        check: Option<M4Payload>,
        executed: i64,
        frontend: String,
        elapsed_ms: i64,
    }

    fn parse_range(field: &[u8]) -> (i64, i64) {
        let s = std::str::from_utf8(field).unwrap();
        let (a, b) = s.split_once("..").unwrap();
        (a.parse().unwrap(), b.parse().unwrap())
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    struct M4Diag {
        index: i64,
        stage: String,
        code: String,
        file: String,
        start: i64,
        end: i64,
        class: i64,
        decl_kind: String,
        decl_start: i64,
        decl_end: i64,
        slice: String,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    struct M4Unloc {
        index: i64,
        stage: String,
        code: String,
        reason: String,
        file: String,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    struct M4Eff {
        index: i64,
        name: String,
        version: i64,
        epoch: i64,
    }

    #[derive(Debug, Clone, Default, PartialEq, Eq)]
    struct M4Payload {
        request: String,
        package: String,
        entry: String,
        config: String,
        frontend: String,
        documents: String,
        snapshot: String,
        status: String,
        outcome: String,
        affects: Vec<M4Eff>,
        located: Vec<M4Diag>,
        unlocated: Vec<M4Unloc>,
    }

    impl M4Payload {
        /// Compare everything that does not depend on which prepared package
        /// answered the request (the `frontend` echo and the derived
        /// `snapshot` key differ between the two entries by design).
        fn assert_same_diagnostics(&self, other: &M4Payload, ctx: &str) {
            assert_eq!(self.request, other.request, "{ctx}: request");
            assert_eq!(self.package, other.package, "{ctx}: package");
            assert_eq!(self.entry, other.entry, "{ctx}: entry");
            assert_eq!(self.config, other.config, "{ctx}: config");
            assert_eq!(self.documents, other.documents, "{ctx}: documents");
            assert_eq!(self.status, other.status, "{ctx}: status");
            assert_eq!(self.outcome, other.outcome, "{ctx}: outcome");
            assert_eq!(self.affects, other.affects, "{ctx}: affects");
            assert_eq!(self.located, other.located, "{ctx}: located diagnostics");
            assert_eq!(self.unlocated, other.unlocated, "{ctx}: unlocated diagnostics");
        }
    }

    fn parse_m4_payload(text: &str) -> M4Payload {
        let mut p = M4Payload::default();
        let mut lines = text.lines();
        assert_eq!(lines.next(), Some("M4PC-AUTO/1"), "payload magic in {text:?}");
        for line in lines {
            if line.is_empty() {
                continue;
            }
            let f = record(line.as_bytes()).unwrap();
            let key = std::str::from_utf8(&f[0]).unwrap();
            let s = |i: usize| std::str::from_utf8(f.get(i).expect("field")).unwrap().to_string();
            let n = |i: usize| {
                std::str::from_utf8(f.get(i).expect("field"))
                    .unwrap()
                    .parse::<i64>()
                    .unwrap()
            };
            match key {
                "request" => p.request = s(1),
                "package" => p.package = s(1),
                "entry" => p.entry = s(1),
                "config" => p.config = s(1),
                "frontend" => p.frontend = s(1),
                "documents" => p.documents = s(1),
                "snapshot" => p.snapshot = s(1),
                "status" => p.status = s(1),
                "outcome" => p.outcome = s(1),
                "affect" if f.len() == 5 => p.affects.push(M4Eff {
                    index: n(1),
                    name: s(2),
                    version: n(3),
                    epoch: n(4),
                }),
                "diag" if f.len() == 10 => {
                    let (start, end) = parse_range(&f[5]);
                    let (ds, de) = parse_range(&f[8]);
                    p.located.push(M4Diag {
                        index: n(1),
                        stage: s(2),
                        code: s(3),
                        file: s(4),
                        start,
                        end,
                        class: n(6),
                        decl_kind: s(7),
                        decl_start: ds,
                        decl_end: de,
                        slice: s(9),
                    });
                }
                "unloc" if f.len() == 6 => p.unlocated.push(M4Unloc {
                    index: n(1),
                    stage: s(2),
                    code: s(3),
                    reason: s(4),
                    file: s(5),
                }),
                _ => {}
            }
        }
        p
    }

    fn parse_session(resp: &Resp) -> SessionPayload {
        assert_eq!(resp.status, "ok", "frame status: {}", resp.payload);
        assert_eq!(resp.code, "ok");
        let payload = &resp.payload;
        let start_marker = "---check---\n";
        let end_marker = "---end---\n";
        let ci = payload
            .find(start_marker)
            .unwrap_or_else(|| panic!("no check marker in {payload:?}"));
        let after = ci + start_marker.len();
        let ce_rel = payload[after..]
            .find(end_marker)
            .unwrap_or_else(|| panic!("no end marker in {payload:?}"));
        let check_text = payload[after..after + ce_rel].to_string();
        let check = if check_text.trim().is_empty() {
            None
        } else {
            Some(parse_m4_payload(&check_text))
        };
        let mut out = SessionPayload {
            op: String::new(),
            rc: 0,
            seq: 0,
            token: 0,
            hold: 0,
            checked: 0,
            applied: 0,
            stats: String::new(),
            current: String::new(),
            result: String::new(),
            publishes: Vec::new(),
            check,
            executed: 0,
            frontend: String::new(),
            elapsed_ms: 0,
        };
        let mut visit = |line: &str| {
            if line.is_empty() || line == "M5PS-AUTO/1" {
                return;
            }
            let f = record(line.as_bytes()).unwrap();
            let key = std::str::from_utf8(&f[0]).unwrap();
            let s = |i: usize| std::str::from_utf8(&f[i]).unwrap().to_string();
            let n = |i: usize| std::str::from_utf8(&f[i]).unwrap().parse::<i64>().unwrap();
            match key {
                "op" => out.op = s(1),
                "rc" => out.rc = n(1),
                "seq" => out.seq = n(1),
                "token" => out.token = n(1),
                "hold" => out.hold = n(1),
                "checked" => out.checked = n(1),
                "applied" => out.applied = n(1),
                "stats" => out.stats = s(1),
                "current" => out.current = s(1),
                "result" => out.result = s(1),
                "publish" if f.len() == 5 => out.publishes.push(PubRow {
                    index: n(1),
                    name: s(2),
                    version: n(3),
                    count: n(4),
                }),
                "tool-sources" => {}
                "frontend" => out.frontend = s(1),
                "elapsed-ms" => out.elapsed_ms = n(1),
                "snapshot-dir" => {}
                "executed" => out.executed = n(1),
                _ => {}
            }
        };
        for line in payload[..ci].lines() {
            visit(line);
        }
        for line in payload[after + ce_rel + end_marker.len()..].lines() {
            visit(line);
        }
        out
    }

    // -----------------------------------------------------------------------
    // 1440 single entry baseline processes (cached by request frame)
    // -----------------------------------------------------------------------

    #[derive(Debug, Clone)]
    struct Run {
        exit: Option<i32>,
        stdout: Vec<u8>,
        stderr: String,
    }

    fn m4_process(tool: &Path, frontend: &Path, snap_root: &Path, stdin: &[u8]) -> Run {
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
        let _ = child.stdin.take().unwrap().write_all(stdin);
        let out = child.wait_with_output().unwrap();
        Run {
            exit: out.status.code(),
            stdout: out.stdout,
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        }
    }

    fn m4_runs(reqs: &[CheckReq]) -> Vec<Arc<Run>> {
        type Slots = BTreeMap<Vec<u8>, Arc<OnceLock<Arc<Run>>>>;
        static CACHE: OnceLock<Mutex<Slots>> = OnceLock::new();
        let cache = CACHE.get_or_init(|| Mutex::new(BTreeMap::new()));
        let slots: Vec<Arc<OnceLock<Arc<Run>>>> = {
            let mut guard = cache.lock().unwrap();
            reqs.iter()
                .map(|req| guard.entry(m4_frame(req)).or_default().clone())
                .collect()
        };
        let (tool, frontend, _identity) = prepared_m4pc();
        let snap_root = scratch("m4snaps");
        let pending: Vec<usize> = (0..slots.len()).filter(|i| slots[*i].get().is_none()).collect();
        std::thread::scope(|scope| {
            let handles: Vec<_> = pending
                .iter()
                .map(|i| {
                    let frame = m4_frame(&reqs[*i]);
                    let (tool, frontend, snap, slot) = (
                        tool.clone(),
                        frontend.clone(),
                        snap_root.clone(),
                        slots[*i].clone(),
                    );
                    scope.spawn(move || {
                        let run = Arc::new(m4_process(&tool, &frontend, &snap, &frame));
                        let _ = slot.set(run);
                    })
                })
                .collect();
            for h in handles {
                h.join().expect("m4pc tool thread panicked");
            }
        });
        assert!(
            std::fs::read_dir(&snap_root).unwrap().next().is_none(),
            "snapshot directories left in {}",
            snap_root.display()
        );
        let _ = std::fs::remove_dir_all(&snap_root);
        slots
            .iter()
            .map(|s| s.get().cloned().expect("the request ran"))
            .collect()
    }

    fn decode_m4_frame(run: &Run) -> (String, String, Option<String>) {
        let stdout = &run.stdout;
        let nl = stdout
            .iter()
            .take(256)
            .position(|&b| b == b'\n')
            .unwrap_or_else(|| panic!("no header: {}", run.stderr));
        let header = std::str::from_utf8(&stdout[..nl]).unwrap();
        let f: Vec<&str> = header.split(' ').collect();
        assert_eq!(f.len(), 5, "{header}");
        assert_eq!(f[0], "M4PC/1", "{header}");
        let len: usize = f[3].parse().unwrap();
        let body = &stdout[nl + 1..nl + 1 + len];
        assert_eq!(blake3::hash(body).to_hex().as_str(), f[4], "frame digest");
        let trailer = format!("M4PC/1 end {}\n", &f[4][..16]);
        assert_eq!(&stdout[nl + 1 + len..], trailer.as_bytes(), "frame trailer");
        let payload = if f[1] == "ok" {
            Some(String::from_utf8(body.to_vec()).unwrap())
        } else {
            None
        };
        (f[1].to_string(), f[2].to_string(), payload)
    }

    fn m4_ok(run: &Run, req: &CheckReq) -> M4Payload {
        assert_eq!(run.exit, Some(0), "{}", run.stderr);
        let (status, code, payload) = decode_m4_frame(run);
        assert_eq!(status, "ok", "{code}");
        let p = parse_m4_payload(&payload.unwrap());
        assert_eq!(p.request, req.id);
        assert_eq!(p.config, req.config);
        p
    }

    // -----------------------------------------------------------------------
    // High-level session operations
    // -----------------------------------------------------------------------

    fn open(server: &mut Server, key: &str, impl_id: &str) -> i64 {
        let r = parse_session(&server.send_body(&body_open(key, impl_id)));
        assert!(r.token > 0, "open {key}: rc={} token={}", r.rc, r.token);
        r.token
    }

    fn check(server: &mut Server, token: i64, impl_id: &str, req: &CheckReq) -> SessionPayload {
        parse_session(&server.send_body(&body_with_req("check", token, impl_id, req)))
    }

    fn submit(server: &mut Server, token: i64, impl_id: &str, req: &CheckReq) -> SessionPayload {
        parse_session(&server.send_body(&body_with_req("submit", token, impl_id, req)))
    }

    fn complete(
        server: &mut Server,
        token: i64,
        impl_id: &str,
        seq: i64,
        req: &CheckReq,
        cur: &CurReq,
        cancel: bool,
    ) -> SessionPayload {
        parse_session(&server.send_body(&body_complete(token, impl_id, seq, req, cur, cancel)))
    }

    fn read_current(server: &mut Server, token: i64, impl_id: &str) -> SessionPayload {
        parse_session(&server.send_body(&body_simple("read_current", token, impl_id)))
    }

    fn hold(server: &mut Server, token: i64, impl_id: &str) -> SessionPayload {
        parse_session(&server.send_body(&body_simple("hold", token, impl_id)))
    }

    fn read_hold(server: &mut Server, hold_tok: i64, impl_id: &str) -> SessionPayload {
        parse_session(&server.send_body(&body_read_hold(hold_tok, impl_id)))
    }

    fn release(server: &mut Server, token: i64, impl_id: &str, hold_tok: i64) -> SessionPayload {
        parse_session(&server.send_body(&body_release(token, impl_id, hold_tok)))
    }

    fn stats(server: &mut Server) -> SessionPayload {
        parse_session(&server.send_body(&body_none("stats")))
    }

    fn counts(p: &SessionPayload) -> Vec<(String, i64, i64)> {
        p.publishes
            .iter()
            .map(|r| (r.name.clone(), r.version, r.count))
            .collect()
    }

    /// V-05: a `CHECK event` outcome of the component configuration is a
    /// publishable diagnostic result on the session entry, field for field as
    /// on the single entry; it is never mistaken for a tool failure (`15`).
    #[test]
    fn v05_component_config_publishes_event_diagnostics_on_both_entries() {
        let started = Instant::now();
        let (tool, frontend, sid) = prepared_session_component();
        let (m4tool, m4fe, mid) = prepared_m4pc_component();
        let mk = |id: &str, fe: &str, text: &str| {
            let mut r = mk_req(id, fe, vec![doc("main.at", 1, 1, text)]);
            r.config = "rules-age-component-v1".into();
            r
        };
        let single = |req: &CheckReq| {
            let snap = scratch("v05m4");
            let run = m4_process(&m4tool, &m4fe, &snap, &m4_frame(req));
            assert!(
                std::fs::read_dir(&snap).unwrap().next().is_none(),
                "snapshot directories left in {}",
                snap.display()
            );
            let _ = std::fs::remove_dir_all(&snap);
            m4_ok(&run, req)
        };
        let p_bad_single = single(&mk("ev-bad", &mid, COMP_SELECTDAY_BAD));
        assert_eq!(p_bad_single.status, "diagnostics");
        assert!(p_bad_single.outcome.starts_with("CHECK event "), "{}", p_bad_single.outcome);
        assert_eq!(p_bad_single.located.len(), 2, "{:?}", p_bad_single.located);
        let p_good_single = single(&mk("ev-good", &mid, COMP_SELECTDAY_GOOD));
        assert_eq!(p_good_single.status, "publish");

        let snap = scratch("v05");
        let mut server = Server::new(&tool, &frontend, &snap);
        let impl_id = "impl-v05";
        let token = open(&mut server, "v05", impl_id);
        let r_bad = check(&mut server, token, impl_id, &mk("ev-bad", &sid, COMP_SELECTDAY_BAD));
        assert_eq!(
            (r_bad.rc, r_bad.checked, r_bad.applied),
            (0, 1, 1),
            "a CHECK event result is diagnostics, not a tool failure"
        );
        assert_eq!(counts(&r_bad), vec![("main.at".into(), 1, 2)]);
        p_bad_single.assert_same_diagnostics(r_bad.check.as_ref().unwrap(), "event");
        let r_good = check(&mut server, token, impl_id, &mk("ev-good", &sid, COMP_SELECTDAY_GOOD));
        assert_eq!((r_good.rc, r_good.applied), (0, 1));
        assert_eq!(counts(&r_good), vec![("main.at".into(), 1, 0)]);
        p_good_single.assert_same_diagnostics(r_good.check.as_ref().unwrap(), "clean");
        assert_eq!(server.finish(), 0);
        let _ = std::fs::remove_dir_all(&snap);
        eprintln!("TIMING v05_component_event: {:?}", started.elapsed());
    }

    // -----------------------------------------------------------------------
    // V-01
    // -----------------------------------------------------------------------

    #[test]
    fn v01_single_and_session_entries_match_across_bad_fix_bad() {
        let started = Instant::now();
        let (tool, frontend, sid) = prepared_session();
        let (_m4tool, _m4fe, mid) = prepared_m4pc();
        let bad = |id: &str, fe: &str| {
            mk_req(
                id,
                fe,
                vec![
                    doc("main.at", 1, 1, MAIN_GOOD),
                    doc("util.at", 2, 1, UTIL_BAD),
                ],
            )
        };
        let fix = |id: &str, fe: &str| {
            mk_req(
                id,
                fe,
                vec![
                    doc("main.at", 1, 1, MAIN_GOOD),
                    doc("util.at", 3, 1, UTIL_GOOD),
                ],
            )
        };
        let bad2 = |id: &str, fe: &str| {
            mk_req(
                id,
                fe,
                vec![
                    doc("main.at", 2, 1, MAIN_BAD),
                    doc("util.at", 3, 1, UTIL_GOOD),
                ],
            )
        };
        let m4 = m4_runs(&[
            bad("req-bad", &mid),
            fix("req-fix", &mid),
            bad2("req-bad2", &mid),
        ]);
        let p_bad = m4_ok(&m4[0], &bad("req-bad", &mid));
        let p_fix = m4_ok(&m4[1], &fix("req-fix", &mid));
        let p_bad2 = m4_ok(&m4[2], &bad2("req-bad2", &mid));

        let snap = scratch("v01");
        let mut server = Server::new(&tool, &frontend, &snap);
        let token = open(&mut server, "sess-v01", "impl-v01");
        let r1 = check(&mut server, token, "impl-v01", &bad("req-bad", &sid));
        let r2 = check(&mut server, token, "impl-v01", &fix("req-fix", &sid));
        let r3 = check(&mut server, token, "impl-v01", &bad2("req-bad2", &sid));
        assert_eq!(server.finish(), 0);
        assert!(
            std::fs::read_dir(&snap).unwrap().next().is_none(),
            "server left its work directory behind"
        );

        // contiguous request generations in one session; real check witnesses
        assert_eq!((r1.seq, r2.seq, r3.seq), (1, 2, 3), "seq");
        assert_eq!((r1.checked, r2.checked, r3.checked), (1, 1, 1));
        assert_eq!((r1.executed, r2.executed, r3.executed), (1, 2, 3));
        assert_eq!((r1.applied, r2.applied, r3.applied), (1, 1, 1));

        // two entries: every diagnostic field equal on each generation
        p_bad.assert_same_diagnostics(r1.check.as_ref().unwrap(), "bad");
        p_fix.assert_same_diagnostics(r2.check.as_ref().unwrap(), "fix");
        p_bad2.assert_same_diagnostics(r3.check.as_ref().unwrap(), "bad2");

        // independent hand-listed expectations (never only the 2-way diff)
        let (bs, be) = range_of(UTIL_BAD, "nosuch");
        assert_eq!((bs, be), (28, 34));
        assert_eq!(p_bad.status, "diagnostics");
        assert!(p_bad.outcome.starts_with("CHECK bind "), "{}", p_bad.outcome);
        assert_eq!(p_bad.located.len(), 1);
        let d = &p_bad.located[0];
        assert_eq!(
            (d.file.as_str(), d.stage.as_str(), d.code.as_str()),
            ("util.at", "ordinary", "bind.unresolved")
        );
        assert_eq!((d.start, d.end, d.slice.as_str()), (bs, be, "nosuch"));
        let (ds, de) = range_of(UTIL_BAD, "pub fn hello() int { return nosuch }");
        assert_eq!((d.decl_kind.as_str(), d.decl_start, d.decl_end), ("item", ds, de));
        assert_eq!(counts(&r1), vec![("main.at".into(), 1, 0), ("util.at".into(), 2, 1)]);
        assert!(r1.current.contains("rows=1"), "{}", r1.current);
        assert!(r1.current.contains(&format!("util.at {bs}..{be} [nosuch]")), "{}", r1.current);

        assert_eq!(p_fix.status, "publish");
        assert!(p_fix.outcome.starts_with("PUBLISH "), "{}", p_fix.outcome);
        assert!(p_fix.located.is_empty() && p_fix.unlocated.is_empty());
        assert_eq!(counts(&r2), vec![("main.at".into(), 1, 0), ("util.at".into(), 3, 0)]);
        assert!(r2.current.contains("rows=0"), "{}", r2.current);
        assert!(!r2.current.contains("util.at"), "{}", r2.current);

        let (ms, me) = range_of(MAIN_BAD, "nosuch_main");
        assert_eq!(p_bad2.status, "diagnostics");
        assert_eq!(p_bad2.located.len(), 1);
        let d2 = &p_bad2.located[0];
        assert_eq!((d2.file.as_str(), d2.code.as_str()), ("main.at", "bind.unresolved"));
        assert_eq!((d2.start, d2.end, d2.slice.as_str()), (ms, me, "nosuch_main"));
        assert_eq!(counts(&r3), vec![("main.at".into(), 2, 1), ("util.at".into(), 3, 0)]);
        assert!(r3.current.contains(&format!("main.at {ms}..{me} [nosuch_main]")), "{}", r3.current);
        assert!(!r3.current.contains("util.at"), "{}", r3.current);
        eprintln!("TIMING v01_two_entries: {:?}", started.elapsed());
    }

    // -----------------------------------------------------------------------
    // V-02
    // -----------------------------------------------------------------------

    #[test]
    fn v02_interleaved_sessions_late_cancel_and_wrong_identity_keep_last() {
        let started = Instant::now();
        let (tool, frontend, sid) = prepared_session();
        let snap = scratch("v02a");
        let mut server = Server::new(&tool, &frontend, &snap);
        let impl_id = "impl-v02";
        let ta = open(&mut server, "sess-a", impl_id);
        let tb = open(&mut server, "sess-b", impl_id);
        assert_ne!(ta, tb);

        let a_bad = mk_req(
            "a-bad",
            &sid,
            vec![doc("main.at", 1, 1, MAIN_GOOD), doc("util.at", 2, 1, UTIL_BAD)],
        );
        let a_fix = mk_req(
            "a-fix",
            &sid,
            vec![doc("main.at", 1, 1, MAIN_GOOD), doc("util.at", 3, 1, UTIL_GOOD)],
        );
        let b_bad = mk_req(
            "b-bad",
            &sid,
            vec![doc("main.at", 2, 1, MAIN_BAD), doc("util.at", 1, 1, UTIL_GOOD)],
        );
        let ra1 = check(&mut server, ta, impl_id, &a_bad);
        assert_eq!((ra1.rc, ra1.applied, ra1.seq), (0, 1, 1));
        assert_eq!(counts(&ra1), vec![("main.at".into(), 1, 0), ("util.at".into(), 2, 1)]);
        let rb1 = check(&mut server, tb, impl_id, &b_bad);
        assert_eq!((rb1.rc, rb1.applied, rb1.seq), (0, 1, 1));
        assert_eq!(counts(&rb1), vec![("main.at".into(), 2, 1), ("util.at".into(), 1, 0)]);
        assert!(ra1.current.contains("[nosuch]") && !ra1.current.contains("nosuch_main"));
        assert!(rb1.current.contains("[nosuch_main]") && !rb1.current.contains("[nosuch]"));

        // late: two requests submitted on A; the newer completes, the older
        // arrives late and must not resurrect the cleared diagnostic
        let mut seqs_a = vec![ra1.seq];
        let s2 = submit(&mut server, ta, impl_id, &a_bad);
        assert_eq!((s2.rc, s2.seq), (0, 2));
        seqs_a.push(s2.seq);
        let s3 = submit(&mut server, ta, impl_id, &a_fix);
        assert_eq!((s3.rc, s3.seq), (0, 3));
        seqs_a.push(s3.seq);
        let c3 = complete(&mut server, ta, impl_id, 3, &a_fix, &cur_of(&a_fix), false);
        assert_eq!((c3.rc, c3.applied, c3.seq), (0, 1, 3));
        assert_eq!(counts(&c3), vec![("main.at".into(), 1, 0), ("util.at".into(), 3, 0)]);
        assert!(c3.current.contains("rows=0"), "{}", c3.current);
        seqs_a.push(c3.seq);
        let b_before = read_current(&mut server, tb, impl_id);
        let c2 = complete(&mut server, ta, impl_id, 2, &a_bad, &cur_of(&a_fix), false);
        assert_eq!((c2.rc, c2.applied, c2.seq), (13, 0, 2), "late old request must be stale");
        assert!(c2.publishes.is_empty(), "late request applied nothing");
        assert!(c2.current.contains("rows=0"), "cleared state preserved: {}", c2.current);
        seqs_a.push(c2.seq);
        assert_eq!(b_before.current, read_current(&mut server, tb, impl_id).current);

        // cancel before completion: code 5, nothing published or cleared
        let a_bad2 = mk_req(
            "a-bad2",
            &sid,
            vec![doc("main.at", 1, 1, MAIN_GOOD), doc("util.at", 4, 1, UTIL_BAD)],
        );
        let s4 = submit(&mut server, ta, impl_id, &a_bad2);
        assert_eq!((s4.rc, s4.seq), (0, 4));
        seqs_a.push(s4.seq);
        let canc = parse_session(&server.send_body(&body_simple("cancel", ta, impl_id)));
        assert_eq!(canc.rc, 0);
        let c4 = complete(&mut server, ta, impl_id, 4, &a_bad2, &cur_of(&a_bad2), false);
        assert_eq!((c4.rc, c4.applied), (5, 0));
        assert!(c4.publishes.is_empty());
        assert!(c4.current.contains("rows=0"), "{}", c4.current);
        seqs_a.push(c4.seq);

        // wrong entry name (switching the entry with the same versions/epochs)
        let a5 = mk_req(
            "a-5",
            &sid,
            vec![doc("main.at", 5, 1, MAIN_GOOD), doc("util.at", 5, 1, UTIL_GOOD)],
        );
        let s5 = submit(&mut server, ta, impl_id, &a5);
        assert_eq!((s5.rc, s5.seq), (0, 5));
        seqs_a.push(s5.seq);
        let c5 = complete(
            &mut server,
            ta,
            impl_id,
            5,
            &a5,
            &cur_with(&a5, "util.at", "rules-v1", &sid),
            false,
        );
        assert_eq!((c5.rc, c5.applied), (1, 0), "entry name switch must refuse");
        assert!(c5.publishes.is_empty());
        assert!(c5.current.contains("rows=0"));

        // wrong config, wrong frontend
        let s6 = submit(&mut server, ta, impl_id, &a5);
        assert_eq!((s6.rc, s6.seq), (0, 6));
        seqs_a.push(s6.seq);
        let c6 = complete(
            &mut server,
            ta,
            impl_id,
            6,
            &a5,
            &cur_with(&a5, "main.at", "rules-v2", &sid),
            false,
        );
        assert_eq!((c6.rc, c6.applied), (3, 0));
        assert!(c6.publishes.is_empty());
        let s7 = submit(&mut server, ta, impl_id, &a5);
        assert_eq!((s7.rc, s7.seq), (0, 7));
        seqs_a.push(s7.seq);
        let zeros = "0".repeat(64);
        let c7 = complete(
            &mut server,
            ta,
            impl_id,
            7,
            &a5,
            &cur_with(&a5, "main.at", "rules-v1", &zeros),
            false,
        );
        assert_eq!((c7.rc, c7.applied), (4, 0));
        assert!(c7.publishes.is_empty());
        assert!(c7.current.contains("rows=0"));

        // recovery: the next valid request publishes and clears
        let s8 = submit(&mut server, ta, impl_id, &a5);
        assert_eq!((s8.rc, s8.seq), (0, 8));
        seqs_a.push(s8.seq);
        let c8 = complete(&mut server, ta, impl_id, 8, &a5, &cur_of(&a5), false);
        assert_eq!((c8.rc, c8.applied, c8.seq), (0, 1, 8));
        assert_eq!(counts(&c8), vec![("main.at".into(), 5, 0), ("util.at".into(), 5, 0)]);
        assert!(c8.current.contains("rows=0"));
        seqs_a.push(c8.seq);

        // complete with the cancel flag (same session): code 5, nothing changes
        let a9 = mk_req(
            "a-9",
            &sid,
            vec![doc("main.at", 9, 1, MAIN_GOOD), doc("util.at", 9, 1, UTIL_BAD)],
        );
        let s9 = submit(&mut server, ta, impl_id, &a9);
        assert_eq!((s9.rc, s9.seq), (0, 9));
        seqs_a.push(s9.seq);
        let c9 = complete(&mut server, ta, impl_id, 9, &a9, &cur_of(&a9), true);
        assert_eq!((c9.rc, c9.applied, c9.seq), (5, 0, 9));
        assert!(c9.publishes.is_empty());
        assert!(c9.current.contains("rows=0"), "{}", c9.current);
        seqs_a.push(c9.seq);
        assert_eq!(seqs_a, vec![1, 2, 3, 3, 2, 4, 4, 5, 6, 7, 8, 8, 9, 9]);

        let st = stats(&mut server);
        assert!(st.stats.contains("sessions=2 results=2 holds=0 refs=2"), "{}", st.stats);
        let bc = read_current(&mut server, tb, impl_id);
        assert!(bc.current.contains("[nosuch_main]"), "session B untouched: {}", bc.current);
        assert_eq!(server.finish(), 0);
        let _ = std::fs::remove_dir_all(&snap);
        eprintln!("TIMING v02_interleaved: {:?}", started.elapsed());
    }

    #[test]
    fn v02_bytes_and_tool_failures_keep_last_publication() {
        let started = Instant::now();
        let (tool, frontend, sid) = prepared_session();
        let snap = scratch("v02b");
        let mut server = Server::new(&tool, &frontend, &snap);
        let impl_id = "impl-v02b";
        let ta = open(&mut server, "sess-bytes", impl_id);
        let base = mk_req(
            "base",
            &sid,
            vec![doc("main.at", 1, 1, MAIN_GOOD), doc("util.at", 2, 1, UTIL_BAD)],
        );
        let r0 = check(&mut server, ta, impl_id, &base);
        assert_eq!((r0.rc, r0.applied), (0, 1));
        let (bs, be) = range_of(UTIL_BAD, "nosuch");
        assert_eq!(counts(&r0), vec![("main.at".into(), 1, 0), ("util.at".into(), 2, 1)]);
        let good_current = r0.current.clone();
        let base_published = counts(&r0);

        // same version + same epoch, DIFFERENT bytes in the current snapshot
        let v10_bad = mk_req(
            "v10",
            &sid,
            vec![doc("main.at", 10, 1, MAIN_GOOD), doc("util.at", 10, 1, UTIL_BAD)],
        );
        let v10_other = mk_req(
            "v10-other",
            &sid,
            vec![doc("main.at", 10, 1, MAIN_GOOD), doc("util.at", 10, 1, UTIL_GOOD)],
        );
        let s10 = submit(&mut server, ta, impl_id, &v10_bad);
        assert_eq!(s10.rc, 0);
        let c10 = complete(&mut server, ta, impl_id, s10.seq, &v10_bad, &cur_of(&v10_other), false);
        assert_eq!((c10.rc, c10.applied), (18, 0), "same version, different bytes must refuse");
        assert!(c10.publishes.is_empty());
        assert_eq!(c10.current, good_current);

        // result snapshot bytes differ from the SUBMITTED request bytes
        let v11_bad = mk_req(
            "v11",
            &sid,
            vec![doc("main.at", 11, 1, MAIN_GOOD), doc("util.at", 11, 1, UTIL_BAD)],
        );
        let v11_bad2 = mk_req(
            "v11-bad2",
            &sid,
            vec![doc("main.at", 11, 1, MAIN_GOOD), doc("util.at", 11, 1, UTIL_BAD_2)],
        );
        let s11 = submit(&mut server, ta, impl_id, &v11_bad);
        assert_eq!(s11.rc, 0);
        let c11 = complete(&mut server, ta, impl_id, s11.seq, &v11_bad2, &cur_of(&v11_bad2), false);
        assert_eq!((c11.rc, c11.applied), (19, 0), "result bytes must match the submitted request");
        assert!(c11.publishes.is_empty());
        assert_eq!(c11.current, good_current);

        // tool failure (invalid UTF-8 source -> MODULE_ERR UTF8): code 15
        let v12 = mk_req(
            "v12",
            &sid,
            vec![
                doc("main.at", 12, 1, MAIN_GOOD),
                doc_bytes("util.at", 12, 1, vec![0xff, 0xfe, 0x0a]),
            ],
        );
        let s12 = submit(&mut server, ta, impl_id, &v12);
        assert_eq!(s12.rc, 0);
        let c12 = complete(&mut server, ta, impl_id, s12.seq, &v12, &cur_of(&v12), false);
        assert_eq!(c12.rc, 15, "hard tool failure must be named");
        assert_eq!(c12.applied, 0);
        assert!(c12.publishes.is_empty());
        assert_eq!(c12.current, good_current);

        // malformed rows (probe `file`): bad result code 16, never a clear
        let mut v13 = mk_req(
            "v13",
            &sid,
            vec![doc("main.at", 13, 1, MAIN_GOOD), doc("util.at", 13, 1, UTIL_BAD)],
        );
        v13.probe = "file".into();
        let c13 = check(&mut server, ta, impl_id, &v13);
        assert_eq!(c13.rc, 16, "malformed diagnostic row must be refused");
        assert_eq!(c13.applied, 0);
        assert!(c13.publishes.is_empty());
        assert_eq!(c13.current, good_current);

        // unknown frontend is rejected before materializing; the session is untouched
        let mut wrong_fe = base.clone();
        wrong_fe.id = "wrong-fe".into();
        wrong_fe.frontend = "0".repeat(64);
        let rej = server.send_body(&body_with_req("check", ta, impl_id, &wrong_fe));
        assert_eq!((rej.status.as_str(), rej.code.as_str()), ("rejected", "frontend-unknown"));
        let after_rej = stats(&mut server);
        assert!(after_rej.stats.contains("sessions=1 results=1"), "{}", after_rej.stats);

        // real check count: base(1) + 18(1) + 19(1) + 15(1) + 16(1) = 5 so far
        assert_eq!(c13.executed, 5, "real check executions counted");
        assert_eq!(c13.seq, 5, "gen 1 check, 2 submit, 3 submit, 4 submit, 5 check");

        // result frame metadata differs from the SUBMITTED request identity
        // (same bytes, config and generation; the result frame claims another
        // request id than the submitted request): code 19
        let v15 = mk_req(
            "v15",
            &sid,
            vec![doc("main.at", 15, 1, MAIN_GOOD), doc("util.at", 15, 1, UTIL_BAD)],
        );
        let s15 = submit(&mut server, ta, impl_id, &v15);
        assert_eq!((s15.rc, s15.seq), (0, 6));
        let mut v15_claim = v15.clone();
        v15_claim.id = "v15-result".into();
        let c15 = complete(&mut server, ta, impl_id, s15.seq, &v15_claim, &cur_of(&v15), false);
        assert_eq!((c15.rc, c15.applied), (19, 0), "result identity must match submitted request");
        assert!(c15.publishes.is_empty());
        assert_eq!(c15.current, good_current);
        assert_eq!((c15.checked, c15.executed), (1, 6));

        // recovery: a clean result publishes and clears
        let rec = mk_req(
            "recover",
            &sid,
            vec![doc("main.at", 14, 1, MAIN_GOOD), doc("util.at", 14, 1, UTIL_GOOD)],
        );
        let r14 = check(&mut server, ta, impl_id, &rec);
        assert_eq!((r14.rc, r14.applied, r14.seq), (0, 1, 7));
        assert_eq!(counts(&r14), vec![("main.at".into(), 14, 0), ("util.at".into(), 14, 0)]);
        assert!(r14.current.contains("rows=0"), "{}", r14.current);
        assert_eq!(r14.executed, 7);
        assert!(!base_published.is_empty());
        assert!(c13.current.contains(&format!("util.at {bs}..{be} [nosuch]")));
        assert_eq!(server.finish(), 0);
        let _ = std::fs::remove_dir_all(&snap);
        eprintln!("TIMING v02_bytes_failures: {:?}", started.elapsed());
    }

    // -----------------------------------------------------------------------
    // V-03
    // -----------------------------------------------------------------------

    #[test]
    fn v03_holds_reset_close_last_release_and_slot_reuse() {
        let started = Instant::now();
        let (tool, frontend, sid) = prepared_session();
        let snap = scratch("v03a");
        let mut server = Server::new(&tool, &frontend, &snap);
        let impl_id = "impl-v03a";
        let ta = open(&mut server, "holder", impl_id);
        let old = mk_req(
            "old",
            &sid,
            vec![doc("main.at", 1, 1, MAIN_GOOD), doc("util.at", 2, 1, UTIL_BAD)],
        );
        let new = mk_req(
            "new",
            &sid,
            vec![doc("main.at", 1, 1, MAIN_GOOD), doc("util.at", 3, 1, UTIL_GOOD)],
        );
        let r1 = check(&mut server, ta, impl_id, &old);
        assert_eq!((r1.rc, r1.applied), (0, 1));
        let old_current = r1.current.clone();
        let slot_field = |s: &str, key: &str| -> i64 {
            s.split_whitespace()
                .find_map(|t| t.strip_prefix(key).and_then(|v| v.parse().ok()))
                .unwrap_or_else(|| panic!("{key} in {s}"))
        };
        let old_slot = slot_field(&old_current, "slot=");
        let old_gen = slot_field(&old_current, "gen=");
        let h1 = hold(&mut server, ta, impl_id).hold;
        let h2 = hold(&mut server, ta, impl_id).hold;
        assert!(h1 > 0 && h2 > 0 && h1 != h2);

        // a second check in the same session publishes a NEW result and keeps
        // the old one alive through its explicit holds
        let r2 = check(&mut server, ta, impl_id, &new);
        assert_eq!((r2.rc, r2.applied, r2.seq), (0, 1, 2));
        assert!(r2.current.contains("rows=0"));
        let h1_read = read_hold(&mut server, h1, impl_id);
        assert!(h1_read.result.contains("rows=1") && h1_read.result.contains("refs=2"), "{}", h1_read.result);
        let (os, oe) = range_of(UTIL_BAD, "nosuch");
        assert!(h1_read.result.contains(&format!("util.at {os}..{oe} [nosuch]")));
        let h2_read = read_hold(&mut server, h2, impl_id);
        assert_eq!(h1_read.result, h2_read.result);

        // reset drops the session publication reference (new result freed),
        // explicit holds survive and block new holds
        let reset = parse_session(&server.send_body(&body_simple("reset", ta, impl_id)));
        assert_eq!(reset.rc, 0);
        let after_reset = read_current(&mut server, ta, impl_id);
        assert_eq!(after_reset.rc, 24);
        assert!(after_reset.result.starts_with("REFUSED 24"), "{}", after_reset.result);
        let held_after_reset = hold(&mut server, ta, impl_id);
        assert_eq!(held_after_reset.rc, -7);
        let h1_reset = read_hold(&mut server, h1, impl_id);
        assert!(h1_reset.result.contains("rows=1"), "{}", h1_reset.result);
        assert!(h1_reset.result.contains(&format!("util.at {os}..{oe} [nosuch]")));
        let st = stats(&mut server);
        assert!(st.stats.contains("results=1 holds=2"), "{}", st.stats);

        // independent release credentials: duplicate release and released read refused
        let rel1 = release(&mut server, ta, impl_id, h1);
        assert_eq!(rel1.rc, 0);
        let rel1_dup = release(&mut server, ta, impl_id, h1);
        assert_eq!(rel1_dup.rc, 22);
        let h1_after = read_hold(&mut server, h1, impl_id);
        assert!(h1_after.result.starts_with("REFUSED 22"), "{}", h1_after.result);
        let h2_after = read_hold(&mut server, h2, impl_id);
        assert!(h2_after.result.contains("refs=1"), "{}", h2_after.result);

        // close: current reads refused, new holds refused, held result still readable
        let close = parse_session(&server.send_body(&body_simple("close", ta, impl_id)));
        assert_eq!(close.rc, 0);
        let closed_read = read_current(&mut server, ta, impl_id);
        assert_eq!(closed_read.rc, 11);
        assert!(closed_read.result.starts_with("REFUSED 11"), "{}", closed_read.result);
        let closed_hold = hold(&mut server, ta, impl_id);
        assert_eq!(closed_hold.rc, -6);
        let h2_closed = read_hold(&mut server, h2, impl_id);
        assert!(h2_closed.result.contains("refs=1"), "{}", h2_closed.result);
        let rel2 = release(&mut server, ta, impl_id, h2);
        assert_eq!(rel2.rc, 0);
        let h2_final = read_hold(&mut server, h2, impl_id);
        assert!(h2_final.result.starts_with("REFUSED 22"), "{}", h2_final.result);
        let st = stats(&mut server);
        assert!(
            st.stats.contains("sessions=0 results=0 holds=0 refs=0 rows=0 bytes=0"),
            "{}",
            st.stats
        );

        // forced slot reuse: a new session reuses the freed result slot with a
        // new generation and different raw bytes; old handles are refused
        let tc = open(&mut server, "reuse", impl_id);
        assert!(tc > ta);
        let tc2 = read_current(&mut server, tc, impl_id);
        assert_eq!(tc2.rc, 24);
        let old_token = read_current(&mut server, ta, impl_id);
        assert!(old_token.result.starts_with("REFUSED 10"), "{}", old_token.result);
        let reuse = mk_req(
            "reuse",
            &sid,
            vec![doc("main.at", 1, 1, MAIN_GOOD), doc("util.at", 4, 1, UTIL_BAD_2)],
        );
        let r3 = check(&mut server, tc, impl_id, &reuse);
        assert_eq!((r3.rc, r3.applied), (0, 1));
        assert_eq!(slot_field(&r3.current, "slot="), old_slot, "freed result slot reused");
        assert!(slot_field(&r3.current, "gen=") > old_gen, "generation advanced");
        let (ns, ne) = range_of(UTIL_BAD_2, "also_bad");
        assert!(r3.current.contains(&format!("util.at {ns}..{ne} [also_bad]")), "{}", r3.current);
        assert!(!r3.current.contains("nosuch"), "{}", r3.current);
        let h3 = hold(&mut server, tc, impl_id).hold;
        assert!(h3 > 0);
        for h in [h1, h2] {
            let rd = read_hold(&mut server, h, impl_id);
            assert!(
                rd.result.starts_with("REFUSED 20") || rd.result.starts_with("REFUSED 22"),
                "old handle must refuse: {}",
                rd.result
            );
            let rl = release(&mut server, tc, impl_id, h).rc;
            assert!(rl == 20 || rl == 22, "old credential release: {rl}");
        }
        let h3_read = read_hold(&mut server, h3, impl_id);
        assert!(h3_read.result.contains(&format!("util.at {ns}..{ne} [also_bad]")), "{}", h3_read.result);
        assert!(!h3_read.result.contains("nosuch"), "{}", h3_read.result);
        let st = stats(&mut server);
        assert!(st.stats.contains("sessions=1 results=1 holds=1 refs=2"), "{}", st.stats);
        assert_eq!(server.finish(), 0);
        let _ = std::fs::remove_dir_all(&snap);
        eprintln!("TIMING v03_holds_release: {:?}", started.elapsed());
    }

    #[test]
    fn v03_capacity_contiguous_generations_and_world_reset() {
        let started = Instant::now();
        let (tool, frontend, sid) = prepared_session();
        let snap = scratch("v03b");
        let mut server = Server::new(&tool, &frontend, &snap);
        let impl_id = "impl-v03b";
        let ta = open(&mut server, "cap", impl_id);

        // repeated requests in one session observe contiguous generations 1..5
        let mut observed = Vec::new();
        let mut versions = 1i64;
        let bad = |ver: i64| {
            mk_req(
                "seq",
                &sid,
                vec![doc("main.at", 1, 1, MAIN_GOOD), doc("util.at", ver, 1, UTIL_BAD)],
            )
        };
        for _ in 0..3 {
            let r = check(&mut server, ta, impl_id, &bad(versions));
            assert_eq!((r.rc, r.applied), (0, 1));
            observed.push(r.seq);
            versions += 1;
        }
        for _ in 0..2 {
            let req = bad(versions);
            let s = submit(&mut server, ta, impl_id, &req);
            assert_eq!(s.rc, 0);
            observed.push(s.seq);
            let c = complete(&mut server, ta, impl_id, s.seq, &req, &cur_of(&req), false);
            assert_eq!(c.rc, 0);
            observed.push(c.seq);
            versions += 1;
        }
        assert_eq!(observed, vec![1, 2, 3, 4, 4, 5, 5]);

        // hold capacity: 8 live holds, the 9th is refused by name
        let mut holds = Vec::new();
        for _ in 0..8 {
            let h = hold(&mut server, ta, impl_id).hold;
            assert!(h > 0);
            holds.push(h);
        }
        let h9 = hold(&mut server, ta, impl_id);
        assert_eq!(h9.rc, -4, "hold capacity");
        for h in &holds {
            assert_eq!(release(&mut server, ta, impl_id, *h).rc, 0);
        }

        // session capacity: 4 open sessions, the 5th refused
        let c1 = open(&mut server, "c1", impl_id);
        let c2 = open(&mut server, "c2", impl_id);
        let c3 = open(&mut server, "c3", impl_id);
        let cx = parse_session(&server.send_body(&body_open("c4", impl_id)));
        assert_eq!(cx.rc, -4, "session capacity");
        for c in [c1, c2, c3] {
            let cl = parse_session(&server.send_body(&body_simple("close", c, impl_id)));
            assert_eq!(cl.rc, 0);
        }

        // live result capacity: 4 results kept alive by holds, the 5th publish
        // is refused without touching the current publication
        let mut live_holds = Vec::new();
        for _ in 0..3 {
            let h = hold(&mut server, ta, impl_id).hold;
            assert!(h > 0);
            live_holds.push(h);
            let r = check(&mut server, ta, impl_id, &bad(versions));
            assert_eq!((r.rc, r.applied), (0, 1), "publish while old result held");
            versions += 1;
        }
        let st4 = stats(&mut server);
        assert!(st4.stats.contains("results=4"), "{}", st4.stats);
        let before_over = read_current(&mut server, ta, impl_id).current;
        let over = check(&mut server, ta, impl_id, &bad(versions));
        assert_eq!((over.rc, over.applied), (17, 0), "result capacity");
        assert!(over.publishes.is_empty());
        assert_eq!(over.current, before_over, "current publication untouched");
        for h in live_holds {
            assert_eq!(release(&mut server, ta, impl_id, h).rc, 0);
        }

        // world reset clears live storage keeping monotonic token counters
        let before = stats(&mut server);
        let token_before: i64 = before
            .stats
            .split_whitespace()
            .find_map(|t| t.strip_prefix("next_session=").and_then(|v| v.parse().ok()))
            .unwrap();
        let wr = parse_session(&server.send_body(&body_none("world_reset")));
        assert_eq!(wr.rc, 0);
        let after = stats(&mut server);
        assert!(
            after.stats.contains("sessions=0 results=0 holds=0 refs=0 rows=0 bytes=0"),
            "{}",
            after.stats
        );
        let token_after: i64 = after
            .stats
            .split_whitespace()
            .find_map(|t| t.strip_prefix("next_session=").and_then(|v| v.parse().ok()))
            .unwrap();
        assert_eq!(token_after, token_before, "counters kept");
        let old_read = read_current(&mut server, ta, impl_id);
        assert!(old_read.result.starts_with("REFUSED 10"), "{}", old_read.result);
        let tw = open(&mut server, "world", impl_id);
        assert!(tw >= token_before, "new token never reuses an old token");
        let mut tokens = vec![tw];
        for _ in 0..3 {
            let t1 = open(&mut server, "loop", impl_id);
            parse_session(&server.send_body(&body_simple("close", t1, impl_id)));
            let t2 = open(&mut server, "loop2", impl_id);
            parse_session(&server.send_body(&body_simple("close", t2, impl_id)));
            tokens.push(t1);
            tokens.push(t2);
        }
        for w in tokens.windows(2) {
            assert!(w[1] > w[0], "session tokens strictly increase: {tokens:?}");
        }
        assert_eq!(server.finish(), 0);
        let _ = std::fs::remove_dir_all(&snap);
        eprintln!("TIMING v03_capacity_world: {:?}", started.elapsed());
    }

    // -----------------------------------------------------------------------
    // V-04
    // -----------------------------------------------------------------------

    #[test]
    fn v04_single_entry_and_session_agree_and_never_run_user_program() {
        let started = Instant::now();
        let (tool, frontend, sid) = prepared_session();
        let (_m4tool, _m4fe, mid) = prepared_m4pc();
        let base = scratch("v04");
        let marker = base.join("side-effect-marker.txt");
        let marker_str = marker.to_str().unwrap().to_string();
        let side_effect = format!(
            "use std.file.write_text\nfn main() int {{ return write_text(\"{marker_str}\", \"hit\") }}\n"
        );
        let clean = mk_req(
            "clean",
            &mid,
            vec![doc("main.at", 1, 1, MAIN_GOOD), doc("util.at", 1, 1, UTIL_GOOD)],
        );
        let side_m4 = mk_req(
            "side",
            &mid,
            vec![doc("main.at", 1, 1, &side_effect), doc("util.at", 1, 1, UTIL_GOOD)],
        );
        let closed = mk_req("closed", &mid, vec![doc("main.at", 1, 1, MAIN_GOOD)]);
        let mut rejected = clean.clone();
        rejected.id = "reject".into();
        rejected.frontend = "0".repeat(64);
        let runs = m4_runs(&[clean.clone(), side_m4.clone(), closed.clone(), rejected.clone()]);

        // single entry: one clean success
        let p_clean_single = m4_ok(&runs[0], &clean);
        assert_eq!(p_clean_single.status, "publish");
        assert!(p_clean_single.outcome.starts_with("PUBLISH "));

        // single entry: rejected frame (exit 2)
        assert_eq!(runs[3].exit, Some(2), "{}", runs[3].stderr);
        let (st, code, payload) = decode_m4_frame(&runs[3]);
        assert_eq!(
            (st.as_str(), code.as_str(), payload.is_none()),
            ("rejected", "frontend-unknown", true)
        );

        // single entry: tool failure (closed imported document, exit 3)
        assert_eq!(runs[2].exit, Some(3), "{}", runs[2].stderr);
        let (st, code, payload) = decode_m4_frame(&runs[2]);
        assert_eq!(st, "failed");
        assert!(code.starts_with("check-failed"), "{code}");
        assert!(payload.is_none());

        // side-effect sample: real check on both entries; the marker NEVER exists
        let clean_sid = mk_req(
            "clean",
            &sid,
            vec![doc("main.at", 1, 1, MAIN_GOOD), doc("util.at", 1, 1, UTIL_GOOD)],
        );
        let side_sid = mk_req(
            "side",
            &sid,
            vec![doc("main.at", 1, 1, &side_effect), doc("util.at", 1, 1, UTIL_GOOD)],
        );
        let p_side_single = m4_ok(&runs[1], &side_m4);
        assert!(!marker.exists(), "single entry executed the user program");

        let snap = scratch("v04snap");
        let mut server = Server::new(&tool, &frontend, &snap);
        let impl_id = "impl-v04";
        let t_clean = open(&mut server, "v04-clean", impl_id);
        let r_clean = check(&mut server, t_clean, impl_id, &clean_sid);
        assert_eq!((r_clean.rc, r_clean.applied), (0, 1));
        assert_eq!(counts(&r_clean), vec![("main.at".into(), 1, 0), ("util.at".into(), 1, 0)]);
        p_clean_single.assert_same_diagnostics(r_clean.check.as_ref().unwrap(), "clean");

        let t_side = open(&mut server, "v04-side", impl_id);
        let r_side = check(&mut server, t_side, impl_id, &side_sid);
        assert_eq!((r_side.rc, r_side.applied), (0, 1));
        assert!(!marker.exists(), "session entry executed the user program");
        p_side_single.assert_same_diagnostics(r_side.check.as_ref().unwrap(), "side-effect");
        assert_eq!(r_side.executed, 2, "clean and side-effect checks ran");

        // session reject: unknown prepared package, no state touched
        let mut wrong_sid = clean_sid.clone();
        wrong_sid.id = "wrong".into();
        wrong_sid.frontend = "0".repeat(64);
        let rej = server.send_body(&body_with_req("check", t_clean, impl_id, &wrong_sid));
        assert_eq!((rej.status.as_str(), rej.code.as_str()), ("rejected", "frontend-unknown"));
        assert!(stats(&mut server).stats.contains("sessions=2 results=2"));

        // session tool failure on a fresh session: named code 15, nothing published
        let closed_sid = mk_req("closed-s", &sid, vec![doc("main.at", 1, 1, MAIN_GOOD)]);
        let t_fail = open(&mut server, "v04-fail", impl_id);
        let r_fail = check(&mut server, t_fail, impl_id, &closed_sid);
        assert_eq!(r_fail.rc, 15, "hard failure named");
        assert_eq!(r_fail.applied, 0);
        assert!(r_fail.publishes.is_empty());
        let none_yet = read_current(&mut server, t_fail, impl_id);
        assert!(none_yet.result.starts_with("REFUSED 24"), "{}", none_yet.result);
        assert!(!marker.exists(), "marker still absent after all checks");
        assert_eq!(server.finish(), 0);
        let _ = std::fs::remove_dir_all(&base);
        let _ = std::fs::remove_dir_all(&snap);
        eprintln!("TIMING v04_entry_compat: {:?}", started.elapsed());
    }

    #[test]
    fn v04_independent_process_reproduces_the_documented_publication_set() {
        let started = Instant::now();
        let (tool, frontend, sid) = prepared_session();
        let bad = mk_req(
            "req-bad",
            &sid,
            vec![doc("main.at", 1, 1, MAIN_GOOD), doc("util.at", 2, 1, UTIL_BAD)],
        );
        let fix = mk_req(
            "req-fix",
            &sid,
            vec![doc("main.at", 1, 1, MAIN_GOOD), doc("util.at", 3, 1, UTIL_GOOD)],
        );
        let mut reproduced: Vec<Vec<(String, i64, i64)>> = Vec::new();
        for run in 0..2 {
            let snap = scratch(&format!("v04repro{run}"));
            let mut server = Server::new(&tool, &frontend, &snap);
            let t = open(&mut server, "repro", "impl-repro");
            let r1 = check(&mut server, t, "impl-repro", &bad);
            let r2 = check(&mut server, t, "impl-repro", &fix);
            assert_eq!((r1.seq, r2.seq), (1, 2));
            assert_eq!((r1.rc, r2.rc), (0, 0));
            assert_eq!((r1.applied, r2.applied), (1, 1));
            assert_eq!(counts(&r1), vec![("main.at".into(), 1, 0), ("util.at".into(), 2, 1)]);
            assert_eq!(counts(&r2), vec![("main.at".into(), 1, 0), ("util.at".into(), 3, 0)]);
            let (bs, be) = range_of(UTIL_BAD, "nosuch");
            assert!(r1.current.contains(&format!("util.at {bs}..{be} [nosuch]")));
            assert!(r2.current.contains("rows=0"));
            reproduced.push(counts(&r1));
            reproduced.push(counts(&r2));
            assert_eq!(server.finish(), 0);
            let _ = std::fs::remove_dir_all(&snap);
        }
        assert_eq!(reproduced[0], reproduced[2], "bad publication set reproducible");
        assert_eq!(reproduced[1], reproduced[3], "clear publication set reproducible");
        eprintln!("TIMING v04_independent_repro: {:?}", started.elapsed());
    }

    /// Bad frames are refused by name and the long-lived process keeps serving
    /// the next valid request; no snapshot or session state is created.
    #[test]
    fn rejected_frames_keep_the_session_process_alive() {
        let started = Instant::now();
        let (tool, frontend, sid) = prepared_session();
        let snap = scratch("rejects");
        let mut server = Server::new(&tool, &frontend, &snap);
        let impl_id = "impl-rej";
        let ta = open(&mut server, "alive", impl_id);
        let base = mk_req(
            "base",
            &sid,
            vec![doc("main.at", 1, 1, MAIN_GOOD), doc("util.at", 1, 1, UTIL_GOOD)],
        );
        let body = String::from_utf8(body_with_req("check", ta, impl_id, &base)).unwrap();
        let edit = |from: &str, to: &str| -> Vec<u8> {
            assert!(body.contains(from), "{from:?} missing");
            body.replace(from, to).into_bytes()
        };
        let cases: Vec<(&str, Vec<u8>)> = vec![
            ("bad-op", edit("op\tcheck", "op\tfrobnicate")),
            ("unknown-field", edit("files\t2", "files\t2\nextra\t1")),
            ("duplicate-version", edit("version\t1", "version\t1\nversion\t1")),
            ("bad-escape", edit("use ws.util.hello", "use\\q ws.util.hello")),
            ("bad-name", edit("file\tutil.at", "file\t../util.at")),
            ("bad-file-count", edit("files\t2", "files\t1")),
            ("bad-version-number", edit("file\tutil.at\t1\t1", "file\tutil.at\t0\t1")),
            ("bad-frontend", edit(&format!("frontend\t{sid}"), "frontend\tnot-hex")),
            ("config-unknown", edit("config\trules-v1", "config\trules-nope")),
            (
                "config-mismatch",
                edit("config\trules-v1", "config\trules-age-component-v1"),
            ),
        ];
        for (want, body) in cases {
            let r = server.send_body(&body);
            assert_eq!((r.status.as_str(), r.code.as_str()), ("rejected", want), "{}", r.payload);
            assert!(r.payload.is_empty());
        }
        let r = parse_session(&server.send_body(&body_open("alive", impl_id)));
        assert_eq!(r.rc, -2, "duplicate open still refused by name");
        let st = stats(&mut server);
        assert!(st.stats.contains("sessions=1 results=0"), "{}", st.stats);
        // one valid request still works after every refusal
        let ok = check(&mut server, ta, impl_id, &base);
        assert_eq!((ok.rc, ok.applied), (0, 1));
        assert_eq!(server.finish(), 0);
        let _ = std::fs::remove_dir_all(&snap);
        eprintln!("TIMING rejects_alive: {:?}", started.elapsed());
    }
}
