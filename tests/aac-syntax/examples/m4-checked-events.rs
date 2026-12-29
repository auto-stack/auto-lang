//! PLAN-1450: out-of-process checked-event export command.
//!
//! One process handles ONE request against a prepared Gen1 compiler. The
//! request is a JSON document naming the source snapshot, package/entry,
//! selected component and instance, module generation and the expected
//! compiler/package/checker identity. The output is a structured JSON
//! response; the Auto producer (`aac/hir/checked_event.at` through the
//! `AAC1047_HIR=events` driver) supplies every checked fact after the real
//! declaration/binding/type passes, and this host owns the request validation,
//! identity recomputation, bounded output, cancellation/timeout cleanup,
//! generation checks and last-good publication.
//!
//! Commands:
//!   m4-checked-events prepare --gen1 <directory> [--out <file>]
//!       Validate the prepared compiler and print/write its identity.
//!   m4-checked-events check --gen1 <directory> --request <file> [--state <dir>]
//!       [--timeout-ms <n>] [--cancel-file <file>] [--max-report-bytes <n>]
//!       Read one request, run one producer process in a private snapshot and
//!       print one response frame. Exit: 0 ok, 2 rejected, 3 failed, 4 stale.
//!
//! The command never reads another Plan's preparation directory implicitly and
//! never exposes test-only helpers to its consumers.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{json, Map, Value};

pub const PROTOCOL: &str = "M4CE/1";
pub const CHECKER: &str = "m4ce-event/1";
pub const EXIT_OK: i32 = 0;
pub const EXIT_REJECTED: i32 = 2;
pub const EXIT_FAILED: i32 = 3;
pub const EXIT_STALE: i32 = 4;

const MAX_FILES: usize = 64;
const MAX_FILE_BYTES: usize = 524_288;
const MAX_TOTAL_BYTES: usize = 4 * 1024 * 1024;
const MAX_REPORT_BYTES: usize = 4 * 1024 * 1024;
const MAX_TOKEN_BYTES: usize = 128;
const DEFAULT_TIMEOUT_MS: u64 = 30_000;

fn is_hex64(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn unescape_tab(s: &str) -> Result<String, String> {
    let bytes = s.as_bytes();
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
            b't' => b'\t',
            b'n' => b'\n',
            b'r' => b'\r',
            _ => return Err("bad-escape".into()),
        });
        i += 2;
    }
    String::from_utf8(out).map_err(|_| "bad-utf8".into())
}

fn tab_i64(field: &str) -> Result<i64, String> {
    field
        .parse::<i64>()
        .map_err(|_| format!("bad-int `{field}`"))
}

fn tab_range(start: &str, end: &str) -> Result<Value, String> {
    let a = tab_i64(start)?;
    let b = tab_i64(end)?;
    if a < 0 && b < 0 {
        return Ok(Value::Null);
    }
    if a < 0 || b < a {
        return Err("bad-range".into());
    }
    Ok(json!([a, b]))
}

fn tab_module(field: &str) -> Value {
    if field == "?" {
        Value::Null
    } else {
        field.into()
    }
}

fn random_suffix() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{}-{}", std::process::id(), nanos)
}

fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(parent).map_err(|e| format!("create {}: {e}", parent.display()))?;
    let tmp = parent.join(format!(
        ".{}.tmp-{}",
        path.file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("result"),
        random_suffix()
    ));
    std::fs::write(&tmp, bytes).map_err(|e| format!("write {}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("rename {}: {e}", path.display())
    })
}

// ---------------------------------------------------------------------------
// Prepared compiler identity
// ---------------------------------------------------------------------------

struct Producer {
    dir: PathBuf,
    exe: PathBuf,
    compiler: String,
    package: String,
    checker: String,
}

fn load_producer(dir: &Path) -> Result<Producer, String> {
    if !dir.is_absolute() {
        return Err("producer-missing: --gen1 must be an absolute directory".into());
    }
    let manifest_path = dir.join("compile.manifest");
    let text = std::fs::read_to_string(&manifest_path).map_err(|e| {
        format!(
            "producer-manifest-missing: {}: {e}",
            manifest_path.display()
        )
    })?;
    let lines: Vec<&str> = text.lines().collect();
    if lines.len() < 2 {
        return Err("producer-manifest-malformed: fewer than two identity lines".into());
    }
    let package = lines[0].trim().to_string();
    let compiler = lines[1].trim().to_string();
    if !is_hex64(&package) || !is_hex64(&compiler) {
        return Err("producer-manifest-malformed: identity lines are not blake3 hex".into());
    }
    let exe = dir.join("aac1053-compile.exe");
    let bytes = std::fs::read(&exe)
        .map_err(|e| format!("producer-entry-missing: {}: {e}", exe.display()))?;
    let digest = blake3::hash(&bytes).to_hex().to_string();
    if digest != compiler {
        return Err(
            "producer-entry-mismatch: executable digest differs from compile.manifest".into(),
        );
    }
    // The same shared admission as every in-process consumer: v3 format,
    // public mode (never `baseline-a2r`), path/backend/purpose, target/ABI.
    ace_aac_syntax_conformance::m4_checked_events::admit_producer_entry(dir)
        .map_err(|err| format!("producer-manifest-refused: {err}"))?;
    Ok(Producer {
        dir: dir.to_path_buf(),
        exe,
        compiler,
        package,
        checker: CHECKER.to_string(),
    })
}

fn identity_json(producer: &Producer) -> Value {
    json!({
        "compiler": producer.compiler,
        "package": producer.package,
        "checker": producer.checker,
    })
}

fn prepare_command(gen1: &Path, out: Option<&Path>) -> i32 {
    let producer = match load_producer(gen1) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("m4-checked-events: {e}");
            return EXIT_FAILED;
        }
    };
    let value = json!({
        "protocol": PROTOCOL,
        "identity": identity_json(&producer),
        "gen1": producer.dir.display().to_string(),
        "entry": producer.exe.display().to_string(),
    });
    let text = format!(
        "{}\n",
        serde_json::to_string_pretty(&value).unwrap_or_else(|_| "{}".into())
    );
    if let Some(path) = out {
        if let Err(e) = atomic_write(path, text.as_bytes()) {
            eprintln!("m4-checked-events: {e}");
            return EXIT_FAILED;
        }
    }
    print!("{text}");
    EXIT_OK
}

// ---------------------------------------------------------------------------
// Request validation
// ---------------------------------------------------------------------------

#[derive(Debug)]
struct FileDoc {
    name: String,
    inventory: String,
    version: i64,
    epoch: i64,
    content: String,
}

#[derive(Debug)]
struct Request {
    id: String,
    package: String,
    entry: String,
    component: String,
    instance: String,
    generation: i64,
    files: Vec<FileDoc>,
    expected_compiler: String,
    expected_package: String,
    expected_checker: String,
    bases: Vec<usize>,
}

fn request_token(value: &Value, key: &str) -> Result<String, String> {
    let s = value
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("missing-token:{key}"))?;
    if s.is_empty()
        || s.len() > MAX_TOKEN_BYTES
        || s.bytes().any(|b| b <= 32 || b == 127 || b == b'\\')
    {
        return Err(format!("bad-token:{key}"));
    }
    Ok(s.to_string())
}

fn valid_identifier(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn validate_file_name(name: &str) -> Result<String, String> {
    if name.is_empty()
        || name.len() > MAX_TOKEN_BYTES
        || name.starts_with('/')
        || name.contains('\\')
    {
        return Err("bad-file-name".into());
    }
    let parts: Vec<&str> = name.split('/').collect();
    if parts.is_empty() || parts.len() > 2 {
        return Err("bad-file-path-depth".into());
    }
    for (i, part) in parts.iter().enumerate() {
        if part.is_empty() || *part == "." || *part == ".." || part.starts_with('.') {
            return Err("bad-file-path-component".into());
        }
        if i + 1 == parts.len() {
            if !part.ends_with(".at") || part.len() <= 3 {
                return Err("bad-file-extension".into());
            }
            let stem = &part[..part.len() - 3];
            if !stem
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
            {
                return Err("bad-file-name".into());
            }
        } else if !part
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        {
            return Err("bad-file-path-component".into());
        }
    }
    Ok(name.strip_suffix(".at").unwrap_or(name).to_string())
}

fn parse_request(text: &str) -> Result<Request, String> {
    let value: Value = serde_json::from_str(text).map_err(|e| format!("invalid-json: {e}"))?;
    let obj = value.as_object().ok_or("request-not-object")?;
    let protocol = obj
        .get("protocol")
        .and_then(Value::as_str)
        .ok_or("missing-protocol")?;
    if protocol != PROTOCOL {
        return Err("wrong-protocol".into());
    }
    let id = request_token(&value, "request_id")?;
    let package = request_token(&value, "package")?;
    if !valid_identifier(&package) {
        return Err("bad-token:package".into());
    }
    let entry = request_token(&value, "entry")?;
    let component = request_token(&value, "component")?;
    let instance = request_token(&value, "instance")?;
    let generation = obj
        .get("module_generation")
        .and_then(Value::as_i64)
        .ok_or("missing-module-generation")?;
    if generation < 0 {
        return Err("bad-module-generation".into());
    }
    let files = obj
        .get("files")
        .and_then(Value::as_array)
        .ok_or("missing-files")?;
    if files.is_empty() || files.len() > MAX_FILES {
        return Err("bad-file-count".into());
    }
    let mut docs = Vec::with_capacity(files.len());
    let mut names = BTreeMap::new();
    let mut stems = BTreeMap::new();
    let mut bases = Vec::with_capacity(files.len());
    let mut total = 0usize;
    for item in files {
        let name = item
            .get("name")
            .and_then(Value::as_str)
            .ok_or("missing-file-name")?;
        let inventory = validate_file_name(name)?;
        if names.insert(name.to_string(), ()).is_some()
            || stems.insert(inventory.clone(), ()).is_some()
        {
            return Err("duplicate-file".into());
        }
        let version = item
            .get("version")
            .and_then(Value::as_i64)
            .ok_or("missing-file-version")?;
        let epoch = item
            .get("epoch")
            .and_then(Value::as_i64)
            .ok_or("missing-file-epoch")?;
        if version < 0 || epoch < 0 {
            return Err("bad-file-version".into());
        }
        if epoch != generation {
            return Err("cross-generation".into());
        }
        let content = item
            .get("content")
            .and_then(Value::as_str)
            .ok_or("missing-file-content")?;
        let bytes = content.as_bytes();
        if bytes.len() > MAX_FILE_BYTES {
            return Err("file-too-large".into());
        }
        total += bytes.len();
        if total > MAX_TOTAL_BYTES {
            return Err("request-too-large".into());
        }
        bases.push(total - bytes.len());
        docs.push(FileDoc {
            name: name.to_string(),
            inventory,
            version,
            epoch,
            content: content.to_string(),
        });
    }
    if !stems.contains_key(&entry) {
        return Err("missing-entry".into());
    }
    let expected = obj
        .get("expected")
        .and_then(Value::as_object)
        .ok_or("missing-expected-identity")?;
    let expected_compiler = expected
        .get("compiler")
        .and_then(Value::as_str)
        .ok_or("missing-expected-compiler")?
        .to_string();
    let expected_package = expected
        .get("package")
        .and_then(Value::as_str)
        .ok_or("missing-expected-package")?
        .to_string();
    let expected_checker = expected
        .get("checker")
        .and_then(Value::as_str)
        .ok_or("missing-expected-checker")?
        .to_string();
    if expected_checker.is_empty() || expected_compiler.is_empty() || expected_package.is_empty() {
        return Err("missing-expected-identity".into());
    }
    Ok(Request {
        id,
        package,
        entry,
        component,
        instance,
        generation,
        files: docs,
        expected_compiler,
        expected_package,
        expected_checker,
        bases,
    })
}

fn snapshot_identity(req: &Request) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"m4ce-snapshot/1\n");
    for f in &req.files {
        hasher.update(f.name.as_bytes());
        hasher.update(&[0]);
        hasher.update(f.version.to_string().as_bytes());
        hasher.update(&[0]);
        hasher.update(f.epoch.to_string().as_bytes());
        hasher.update(&[0]);
        hasher.update(f.content.as_bytes());
        hasher.update(&[0]);
    }
    hasher.finalize().to_hex().to_string()
}

fn module_key(req: &Request, source_id: usize) -> String {
    let Some(f) = req.files.get(source_id) else {
        return "?".into();
    };
    if let Some((owner, module)) = f.inventory.split_once('/') {
        format!("{owner}.{module}")
    } else {
        format!("{}.{}", req.package, f.inventory)
    }
}

// ---------------------------------------------------------------------------
// Compiler process
// ---------------------------------------------------------------------------

enum ProcOutcome {
    Done(std::process::ExitStatus),
    Killed(&'static str),
    SpawnFailed(String),
}

fn kill_and_reap(child: &mut std::process::Child) {
    let _ = child.kill();
    let _ = child.wait();
}

fn run_producer(
    producer: &Producer,
    req: &Request,
    snapshot_dir: &Path,
    report_path: &Path,
    timeout_ms: u64,
    cancel_file: Option<&Path>,
) -> ProcOutcome {
    let inventory = req
        .files
        .iter()
        .map(|f| f.inventory.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    let mut command = Command::new(&producer.exe);
    command
        .current_dir(snapshot_dir)
        .env("AAC1047_PROJECT", snapshot_dir)
        .env("AAC1047_PACKAGE", &req.package)
        .env("AAC1047_INVENTORY", inventory)
        .env("AAC1047_TYPED", "1")
        .env("AAC1047_HIR", "events")
        .env("AAC1430_PROBES", "")
        .env("AAC1450_COMPONENT", &req.component)
        .env("AAC1450_INSTANCE", &req.instance)
        .env("AAC1047_OUTPUT", report_path)
        .env_remove("AAC1047_INPUT")
        .env_remove("AAC1047_HIR_INPUT")
        .env_remove("AAC1047_FOREIGN_PATH")
        .env_remove("AAC1047_FOREIGN_AUTHORITY")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let mut child = match command.spawn() {
        Ok(c) => c,
        Err(e) => return ProcOutcome::SpawnFailed(format!("spawn producer: {e}")),
    };
    let started = Instant::now();
    let timeout = Duration::from_millis(timeout_ms);
    loop {
        if let Some(path) = cancel_file {
            if path.exists() {
                kill_and_reap(&mut child);
                return ProcOutcome::Killed("cancelled");
            }
        }
        if started.elapsed() >= timeout {
            kill_and_reap(&mut child);
            return ProcOutcome::Killed("timeout");
        }
        match child.try_wait() {
            Ok(Some(status)) => return ProcOutcome::Done(status),
            Ok(None) => std::thread::sleep(Duration::from_millis(2)),
            Err(e) => {
                kill_and_reap(&mut child);
                return ProcOutcome::SpawnFailed(format!("poll producer: {e}"));
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Report parsing
// ---------------------------------------------------------------------------

fn diag_code_for_rc(stage: &str, rc: i64) -> String {
    let code = match rc {
        -10 => "bind.duplicate",
        -11 => "bind.unresolved",
        -12 => "verify.immutable-write",
        -13 => "resource.semantic",
        -14 => "bind.arguments",
        -15 => "source.module-missing",
        -16 => "source.module-private",
        -17 => "source.module-cycle",
        -146 => "source.unsupported",
        -92 => "source.unresolved",
        -94 => "source.nested-fn-no-capture",
        -20 => "type.unresolved",
        -21 => "type.operator",
        -22 => "type.value",
        -23 => "type.return",
        -24 => "type.argument",
        -25 => "type.branch",
        -26 => "type.condition",
        -27 => "type.member",
        -36 => "source.array-lit-empty",
        -83 => "source.type-mismatch",
        -84 => "type-mismatch",
        -85 => "source.type-mismatch",
        -86 => "source.type-mismatch",
        -87 => "source.not-callable",
        -88 => "source.type-mismatch",
        -93 => "source.type-mismatch",
        -95 => "source.type-mismatch",
        -103 => "source.list-new-empty",
        -105 => "source.legacy-to-uint",
        -114 => "source.unannotated-parameter",
        _ => return format!("{stage}.failed"),
    };
    code.to_string()
}

/// A failure extracted from an early report stage or an EVENT-DIAG row.
struct Refusal {
    code: String,
    stage: String,
    module: Value,
    range: Value,
    tail: String,
    located: bool,
}

fn parse_location_tail(rest: &str) -> Option<(i64, i64, usize, i64, i64)> {
    // `ident 293..297 0 293..297` (kind, global span, source id, file span).
    let fields: Vec<&str> = rest.split_whitespace().collect();
    if fields.len() < 4 {
        return None;
    }
    let gspan = fields[1];
    let (g0, g1) = gspan.split_once("..")?;
    let _g0 = g0.parse::<i64>().ok()?;
    let _g1 = g1.parse::<i64>().ok()?;
    let sid = fields[2].parse::<usize>().ok()?;
    let (f0, f1) = fields[3].split_once("..")?;
    let f0 = f0.parse::<i64>().ok()?;
    let f1 = f1.parse::<i64>().ok()?;
    Some((_g0, _g1, sid, f0, f1))
}

fn parse_pgate_diag(rest: &str, req: &Request) -> Refusal {
    // EVENT-DIAG <code> <global-span> <stage> <tail free text>
    let prefix = "EVENT-DIAG ";
    let body = rest.strip_prefix(prefix).unwrap_or(rest);
    let parts: Vec<&str> = body.splitn(4, ' ').collect();
    let code = parts
        .first()
        .copied()
        .unwrap_or("source.age.component-event")
        .to_string();
    let span = parts.get(1).copied().unwrap_or("0..0");
    let stage = parts.get(2).copied().unwrap_or("domain").to_string();
    let tail = parts.get(3).copied().unwrap_or("").to_string();
    let mut located = false;
    let mut module = Value::Null;
    let mut range = Value::Null;
    if let Some((a, b)) = span.split_once("..") {
        if let (Ok(a), Ok(b)) = (a.parse::<i64>(), b.parse::<i64>()) {
            {
                let mut sid_found = None;
                for (sid, base) in req.bases.iter().enumerate() {
                    if let Some(file) = req.files.get(sid) {
                        if a >= 0
                            && (*base as i64) <= a
                            && a <= (*base as i64) + file.content.len() as i64
                        {
                            sid_found = Some(sid);
                            break;
                        }
                    }
                }
                if let Some(sid) = sid_found {
                    if let Some(file) = req.files.get(sid) {
                        let base = req.bases[sid] as i64;
                        let f0 = a - base;
                        let f1 = b - base;
                        if f0 >= 0 && f1 >= f0 && f1 <= file.content.len() as i64 {
                            located = true;
                            module = Value::String(module_key(req, sid));
                            range = json!([f0, f1]);
                        }
                    }
                }
            }
        }
    }
    Refusal {
        code,
        stage,
        module,
        range,
        tail,
        located,
    }
}

fn baseline_refusal_from_report(report: &str, req: &Request) -> Option<Refusal> {
    for line in report.lines() {
        for (prefix, stage, is_pgate) in [
            ("DECL|", "parse", false),
            ("WITH|", "resolve", false),
            ("PGATE|", "domain", true),
            ("BIND|", "bind", false),
            ("PROMOTE|", "resolve", false),
            ("ORDER|", "resolve", false),
            ("INFER|", "typecheck", false),
            ("GLOBALS|", "global", false),
        ] {
            if let Some(rest) = line.strip_prefix(prefix) {
                let fields: Vec<&str> = rest.splitn(2, '|').collect();
                let rc = fields[0].parse::<i64>().unwrap_or(0);
                if rc == 0 {
                    continue;
                }
                if is_pgate {
                    let tail = fields.get(1).copied().unwrap_or("");
                    return Some(parse_pgate_diag(tail, req));
                }
                let row = fields.get(1).copied().unwrap_or("-");
                let mut module = Value::Null;
                let mut range = Value::Null;
                let mut located = false;
                if row != "-" && !row.is_empty() {
                    if let Some((_, _, sid, f0, f1)) = parse_location_tail(row) {
                        if let Some(file) = req.files.get(sid) {
                            if f0 >= 0 && f1 >= f0 && f1 <= file.content.len() as i64 {
                                located = true;
                                module = Value::String(module_key(req, sid));
                                range = json!([f0, f1]);
                            }
                        }
                    }
                }
                return Some(Refusal {
                    code: diag_code_for_rc(stage, rc),
                    stage: stage.to_string(),
                    module,
                    range,
                    tail: format!("{prefix}{rc}"),
                    located,
                });
            }
        }
    }
    if let Some(first) = report.lines().find(|l| !l.trim().is_empty()) {
        if let Some(rest) = first.strip_prefix("ERROR ") {
            let mut words = rest.split_whitespace();
            let code = words.next().unwrap_or("producer.error").to_string();
            let tail = rest.to_string();
            return Some(Refusal {
                code,
                stage: "parse".into(),
                module: Value::Null,
                range: Value::Null,
                tail,
                located: false,
            });
        }
    }
    None
}

struct Publication {
    status: &'static str,
    hir: Option<String>,
    hir_errors: Option<[i64; 2]>,
    globals: Vec<String>,
    abc_hex: Option<String>,
    message: Option<String>,
}

fn joined_lines(report: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for line in report.lines() {
        if line.is_empty() {
            continue;
        }
        if line.starts_with('|') {
            if let Some(last) = lines.last_mut() {
                last.push_str(line);
            } else {
                lines.push(line.to_string());
            }
        } else {
            lines.push(line.to_string());
        }
    }
    lines
}

fn parse_publication(report: &str) -> Publication {
    let lines = joined_lines(report);
    let mut hir_line = None;
    let mut globals = Vec::new();
    let mut abc_hex = None;
    for line in &lines {
        if let Some(rest) = line.strip_prefix("HIR|") {
            hir_line = Some(rest.to_string());
        } else if line.starts_with("G|")
            && !line.starts_with("G|global")
            && !line.starts_with("G|init")
        {
            // keep only transcript records with their G prefix stripped later
        } else if line.starts_with("G|") {
            globals.push(line["G|".len()..].to_string());
        } else if let Some(rest) = line.strip_prefix("ABC|") {
            abc_hex = Some(rest.trim().to_string());
        }
    }
    let Some(rest) = hir_line else {
        return Publication {
            status: "missing",
            hir: None,
            hir_errors: None,
            globals,
            abc_hex,
            message: Some("HIR line missing".into()),
        };
    };
    let mut parts = rest.rsplitn(3, '|');
    let e1 = parts.next().and_then(|s| s.parse::<i64>().ok());
    let e0 = parts.next().and_then(|s| s.parse::<i64>().ok());
    let doc = parts.next().unwrap_or("").to_string();
    let mut hir_ok = !doc.is_empty() && e0 == Some(-1) && e1 == Some(-1);
    if doc.is_empty()
        && (e0.map(|v| v >= 0).unwrap_or(false) || e1.map(|v| v >= 0).unwrap_or(false))
    {
        hir_ok = false;
    }
    let abc_ok = abc_hex
        .as_deref()
        .map(|h| !h.is_empty() && h.len() % 2 == 0)
        .unwrap_or(false);
    if hir_ok && abc_ok {
        Publication {
            status: "ok",
            hir: Some(doc),
            hir_errors: None,
            globals,
            abc_hex,
            message: None,
        }
    } else {
        Publication {
            status: "failed",
            hir: if doc.is_empty() { None } else { Some(doc) },
            hir_errors: Some([e0.unwrap_or(-1), e1.unwrap_or(-1)]),
            globals,
            abc_hex,
            message: Some(format!(
                "HIR/ABC publication refused (e0={:?}, e1={:?})",
                e0, e1
            )),
        }
    }
}

fn publication_json(pubout: &Publication) -> Value {
    json!({
        "status": pubout.status,
        "hir": pubout.hir,
        "hir_errors": pubout.hir_errors,
        "globals": pubout.globals,
        "abc_hex": if pubout.status == "ok" { pubout.abc_hex.clone() } else { None::<String> },
        "message": pubout.message,
    })
}

fn parse_event_export(
    report: &str,
    req: &Request,
    producer: &Producer,
) -> Result<(Value, Publication), ResponseErr> {
    let joined = joined_lines(report);
    let mut header: Option<(i64, String, String, i64, i64)> = None;
    let mut header_checker = String::new();
    let mut node = Value::Null;
    let mut messages: Vec<Value> = Vec::new();
    let mut handlers: Vec<Value> = Vec::new();
    let mut closures: Vec<Value> = Vec::new();
    let mut sends: Vec<Value> = Vec::new();
    let mut diags: Vec<Value> = Vec::new();
    let mut seen_export_line = false;
    for raw in &joined {
        if !raw.starts_with("EVENT-") {
            continue;
        }
        let fields: Vec<&str> = raw.split('\t').collect();
        let need = |n: usize| -> Result<(), ResponseErr> {
            if fields.len() < n {
                Err(ResponseErr {
                    status: "failed",
                    code: "malformed-response".into(),
                    stage: "transport".into(),
                    message: format!(
                        "truncated event record `{}`",
                        fields.first().copied().unwrap_or("")
                    ),
                    diagnostic: None,
                })
            } else {
                Ok(())
            }
        };
        match fields[0] {
            "EVENT-EXPORT" => {
                if seen_export_line || fields.len() != 8 {
                    return Err(malformed("duplicate or malformed EVENT-EXPORT"));
                }
                seen_export_line = true;
                let result = parse_i(fields[2])?;
                let checker = unescape_tab(fields[3]).map_err(|e| bad(&e))?;
                let component = unescape_tab(fields[4]).map_err(|e| bad(&e))?;
                let instance = unescape_tab(fields[5]).map_err(|e| bad(&e))?;
                let node_row = parse_i(fields[6])?;
                let nodes = parse_i(fields[7])?;
                header_checker = checker;
                header = Some((result, component, instance, node_row, nodes));
            }
            "EVENT-NODE" => {
                need(7)?;
                node = json!({
                    "component": unescape_tab(fields[1]).map_err(|e| bad(&e))?,
                    "row": parse_i(fields[2])?,
                    "module": fields[3],
                    "range": tab_range(fields[4], fields[5]).map_err(|e| bad(&e))?,
                    "slice": unescape_tab(fields[6]).map_err(|e| bad(&e))?,
                });
            }
            "EVENT-MSG" => {
                need(9)?;
                messages.push(json!({
                    "node": unescape_tab(fields[1]).map_err(|e| bad(&e))?,
                    "name": unescape_tab(fields[2]).map_err(|e| bad(&e))?,
                    "row": parse_i(fields[3])?,
                    "module": fields[4],
                    "range": tab_range(fields[5], fields[6]).map_err(|e| bad(&e))?,
                    "slot_count": parse_i(fields[7])?,
                    "slice": unescape_tab(fields[8]).map_err(|e| bad(&e))?,
                    "slots": [],
                }));
            }
            "EVENT-SLOT" => {
                need(9)?;
                let m = messages
                    .last_mut()
                    .ok_or_else(|| malformed("slot before message"))?;
                m["slots"].as_array_mut().unwrap().push(json!({
                    "index": parse_i(fields[3])?,
                    "type": unescape_tab(fields[4]).map_err(|e| bad(&e))?,
                    "module": fields[5],
                    "range": tab_range(fields[6], fields[7]).map_err(|e| bad(&e))?,
                    "slice": unescape_tab(fields[8]).map_err(|e| bad(&e))?,
                }));
            }
            "EVENT-HANDLER" => {
                need(10)?;
                handlers.push(json!({
                    "node": unescape_tab(fields[1]).map_err(|e| bad(&e))?,
                    "msg": unescape_tab(fields[2]).map_err(|e| bad(&e))?,
                    "row": parse_i(fields[3])?,
                    "form": fields[4],
                    "module": fields[5],
                    "range": tab_range(fields[6], fields[7]).map_err(|e| bad(&e))?,
                    "param_count": parse_i(fields[8])?,
                    "slice": unescape_tab(fields[9]).map_err(|e| bad(&e))?,
                    "params": [],
                }));
            }
            "EVENT-PARAM" => {
                need(11)?;
                let h = handlers
                    .last_mut()
                    .ok_or_else(|| malformed("param before handler"))?;
                h["params"].as_array_mut().unwrap().push(json!({
                    "index": parse_i(fields[3])?,
                    "name": unescape_tab(fields[4]).map_err(|e| bad(&e))?,
                    "module": fields[5],
                    "range": tab_range(fields[6], fields[7]).map_err(|e| bad(&e))?,
                    "type": fields[8],
                    "lane": parse_i(fields[9])?,
                    "slice": unescape_tab(fields[10]).map_err(|e| bad(&e))?,
                }));
            }
            "EVENT-CLOSURE" => {
                need(7)?;
                closures.push(json!({
                    "node": unescape_tab(fields[1]).map_err(|e| bad(&e))?,
                    "row": parse_i(fields[2])?,
                    "module": fields[3],
                    "range": tab_range(fields[4], fields[5]).map_err(|e| bad(&e))?,
                    "slice": unescape_tab(fields[6]).map_err(|e| bad(&e))?,
                }));
            }
            "EVENT-SEND" => {
                need(13)?;
                sends.push(json!({
                    "id": parse_i(fields[1])?,
                    "node": unescape_tab(fields[2]).map_err(|e| bad(&e))?,
                    "kind": fields[3],
                    "msg": unescape_tab(fields[4]).map_err(|e| bad(&e))?,
                    "variant_row": parse_i(fields[5])?,
                    "handler_row": parse_i(fields[6])?,
                    "closure_row": parse_i(fields[7])?,
                    "module": fields[8],
                    "range": tab_range(fields[9], fields[10]).map_err(|e| bad(&e))?,
                    "arg_count": parse_i(fields[11])?,
                    "slice": unescape_tab(fields[12]).map_err(|e| bad(&e))?,
                    "args": [],
                }));
            }
            "EVENT-ARG" => {
                need(10)?;
                let s = sends
                    .last_mut()
                    .ok_or_else(|| malformed("arg before send"))?;
                s["args"].as_array_mut().unwrap().push(json!({
                    "index": parse_i(fields[2])?,
                    "kind": fields[3],
                    "module": fields[4],
                    "range": tab_range(fields[5], fields[6]).map_err(|e| bad(&e))?,
                    "type": fields[7],
                    "lane": parse_i(fields[8])?,
                    "slice": unescape_tab(fields[9]).map_err(|e| bad(&e))?,
                    "bindings": [],
                    "fields": [],
                    "indices": [],
                    "branches": [],
                    "placeholder": Value::Null,
                }));
            }
            "EVENT-BIND" => {
                need(16)?;
                let arg = find_arg(&mut sends, parse_i(fields[1])?, parse_i(fields[2])?)?;
                arg["bindings"].as_array_mut().unwrap().push(json!({
                    "name": unescape_tab(fields[3]).map_err(|e| bad(&e))?,
                    "module": fields[4],
                    "range": tab_range(fields[5], fields[6]).map_err(|e| bad(&e))?,
                    "target_kind": fields[7],
                    "target_row": parse_i(fields[8])?,
                    "target_module": tab_module(fields[9]),
                    "target_range": tab_range(fields[10], fields[11]).map_err(|e| bad(&e))?,
                    "type": fields[12],
                    "lane": parse_i(fields[13])?,
                    "shadowed": parse_i(fields[14])? != 0,
                    "slice": unescape_tab(fields[15]).map_err(|e| bad(&e))?,
                }));
            }
            "EVENT-FIELD" => {
                need(10)?;
                let arg = find_arg(&mut sends, parse_i(fields[1])?, parse_i(fields[2])?)?;
                arg["fields"].as_array_mut().unwrap().push(json!({
                    "name": unescape_tab(fields[3]).map_err(|e| bad(&e))?,
                    "module": fields[4],
                    "range": tab_range(fields[5], fields[6]).map_err(|e| bad(&e))?,
                    "receiver": unescape_tab(fields[7]).map_err(|e| bad(&e))?,
                    "type": fields[8],
                    "lane": parse_i(fields[9])?,
                }));
            }
            "EVENT-INDEX" => {
                need(9)?;
                let arg = find_arg(&mut sends, parse_i(fields[1])?, parse_i(fields[2])?)?;
                arg["indices"].as_array_mut().unwrap().push(json!({
                    "module": fields[3],
                    "range": tab_range(fields[4], fields[5]).map_err(|e| bad(&e))?,
                    "type": fields[6],
                    "lane": parse_i(fields[7])?,
                    "slice": unescape_tab(fields[8]).map_err(|e| bad(&e))?,
                }));
            }
            "EVENT-BRANCH" => {
                need(10)?;
                let arg = find_arg(&mut sends, parse_i(fields[1])?, parse_i(fields[2])?)?;
                arg["branches"].as_array_mut().unwrap().push(json!({
                    "which": fields[3],
                    "module": fields[4],
                    "range": tab_range(fields[5], fields[6]).map_err(|e| bad(&e))?,
                    "type": fields[7],
                    "lane": parse_i(fields[8])?,
                    "slice": unescape_tab(fields[9]).map_err(|e| bad(&e))?,
                }));
            }
            "EVENT-PLACEHOLDER" => {
                need(9)?;
                let arg = find_arg(&mut sends, parse_i(fields[1])?, parse_i(fields[2])?)?;
                arg["placeholder"] = json!({
                    "name": unescape_tab(fields[3]).map_err(|e| bad(&e))?,
                    "module": fields[4],
                    "range": tab_range(fields[5], fields[6]).map_err(|e| bad(&e))?,
                    "type": fields[7],
                    "lane": parse_i(fields[8])?,
                });
            }
            "EVENT-DIAG" => {
                need(8)?;
                let module = tab_module(fields[3]);
                let range = tab_range(fields[4], fields[5]).map_err(|e| bad(&e))?;
                let located = !module.is_null() && !range.is_null();
                diags.push(json!({
                    "code": unescape_tab(fields[1]).map_err(|e| bad(&e))?,
                    "stage": unescape_tab(fields[2]).map_err(|e| bad(&e))?,
                    "module": module,
                    "range": range,
                    "tail": unescape_tab(fields[6]).map_err(|e| bad(&e))?,
                    "site_row": parse_i(fields[7])?,
                    "located": located,
                }));
            }
            other => {
                return Err(malformed(&format!("unknown event record `{other}`")));
            }
        }
    }
    let Some((result, component, instance, node_row, nodes)) = header else {
        return Err(malformed("EVENT-EXPORT header missing"));
    };
    if header_checker != producer.checker {
        return Err(ResponseErr {
            status: "failed",
            code: "checker-mismatch".into(),
            stage: "identity".into(),
            message: format!(
                "producer checker `{header_checker}` differs from expected `{}`",
                producer.checker
            ),
            diagnostic: None,
        });
    }
    if component != req.component || instance != req.instance {
        return Err(ResponseErr {
            status: "failed",
            code: "response-mismatch".into(),
            stage: "transport".into(),
            message: "producer answered for a different component/instance".into(),
            diagnostic: None,
        });
    }
    if result != 0 || !diags.is_empty() {
        let diag = diags.first().cloned().unwrap_or_else(|| {
            json!({
                "code": "source.age.component-event",
                "stage": "domain",
                "module": null,
                "range": null,
                "tail": "event export refused",
                "site_row": -1,
            })
        });
        return Err(ResponseErr {
            status: "rejected",
            code: diag["code"]
                .as_str()
                .unwrap_or("source.age.component-event")
                .into(),
            stage: diag["stage"].as_str().unwrap_or("domain").into(),
            message: diag["tail"]
                .as_str()
                .unwrap_or("event export refused")
                .into(),
            diagnostic: Some(diag),
        });
    }
    let result_value = json!({
        "component": component,
        "instance": instance,
        "node_row": node_row,
        "node_count": nodes,
        "node": node,
        "messages": messages,
        "handlers": handlers,
        "closures": closures,
        "sends": sends,
        "checker": header_checker,
    });
    Ok((result_value, parse_publication(report)))
}

fn parse_i(s: &str) -> Result<i64, ResponseErr> {
    s.parse::<i64>()
        .map_err(|_| malformed(&format!("bad integer `{s}`")))
}

fn malformed(message: &str) -> ResponseErr {
    ResponseErr {
        status: "failed",
        code: "malformed-response".into(),
        stage: "transport".into(),
        message: message.to_string(),
        diagnostic: None,
    }
}

fn bad(message: &str) -> ResponseErr {
    malformed(message)
}

fn find_arg<'a>(
    sends: &'a mut [Value],
    send_id: i64,
    index: i64,
) -> Result<&'a mut Value, ResponseErr> {
    let send = sends
        .iter_mut()
        .rev()
        .find(|s| s["id"].as_i64() == Some(send_id))
        .ok_or_else(|| malformed("event detail before its send"))?;
    send["args"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|a| a["index"].as_i64() == Some(index))
        .ok_or_else(|| malformed("event detail before its argument"))
}

// ---------------------------------------------------------------------------
// Response and state
// ---------------------------------------------------------------------------

#[derive(Debug)]
struct ResponseErr {
    status: &'static str,
    code: String,
    stage: String,
    message: String,
    diagnostic: Option<Value>,
}

fn exit_for_status(status: &str) -> i32 {
    match status {
        "ok" => EXIT_OK,
        "rejected" => EXIT_REJECTED,
        "failed" => EXIT_FAILED,
        "stale" => EXIT_STALE,
        _ => EXIT_FAILED,
    }
}

fn base_response(
    status: &str,
    code: &str,
    stage: &str,
    message: &str,
    req: Option<&Request>,
    producer: Option<&Producer>,
    snapshot: Option<&str>,
) -> Map<String, Value> {
    let mut map = Map::new();
    map.insert("protocol".into(), json!(PROTOCOL));
    map.insert("status".into(), json!(status));
    map.insert("code".into(), json!(code));
    map.insert("stage".into(), json!(stage));
    map.insert("message".into(), json!(message));
    if let Some(req) = req {
        map.insert("request_id".into(), json!(req.id));
        map.insert("package".into(), json!(req.package));
        map.insert("entry".into(), json!(req.entry));
        map.insert("component".into(), json!(req.component));
        map.insert("instance".into(), json!(req.instance));
        map.insert("module_generation".into(), json!(req.generation));
        map.insert(
            "files".into(),
            Value::Array(
                req.files
                    .iter()
                    .map(|f| {
                        json!({
                            "name": f.name,
                            "inventory": f.inventory,
                            "version": f.version,
                            "epoch": f.epoch,
                            "bytes": f.content.len(),
                        })
                    })
                    .collect(),
            ),
        );
    }
    if let Some(p) = producer {
        map.insert("identity".into(), identity_json(p));
        map.insert("gen1".into(), json!(p.dir.display().to_string()));
    }
    if let Some(snap) = snapshot {
        map.insert("snapshot".into(), json!(snap));
    }
    map
}

fn finish_response(map: Map<String, Value>) -> Value {
    Value::Object(map)
}

fn read_accepted(state: &Path) -> Result<Option<(i64, String, String)>, String> {
    let path = state.join("accepted.json");
    if !path.exists() {
        return Ok(None);
    }
    let text = std::fs::read_to_string(&path).map_err(|e| format!("read accepted.json: {e}"))?;
    let value: Value =
        serde_json::from_str(&text).map_err(|e| format!("parse accepted.json: {e}"))?;
    let gen = value
        .get("module_generation")
        .and_then(Value::as_i64)
        .ok_or("accepted.json missing module_generation")?;
    let id = value
        .get("request_id")
        .and_then(Value::as_str)
        .ok_or("accepted.json missing request_id")?
        .to_string();
    let snap = value
        .get("snapshot")
        .and_then(Value::as_str)
        .ok_or("accepted.json missing snapshot")?
        .to_string();
    Ok(Some((gen, id, snap)))
}

fn publish_state(state: &Path, response: &Value, accepted: Option<(i64, String, String)>) {
    let state_displays = state.display().to_string();
    let bytes = format!(
        "{}\n",
        serde_json::to_string_pretty(response).unwrap_or_else(|_| "{}".into())
    );
    if let Some((gen, id, snap)) = accepted {
        if let Err(e) = atomic_write(&state.join("result.json"), bytes.as_bytes()) {
            eprintln!("m4-checked-events: publish result failed: {e}");
            return;
        }
        let accepted_value = json!({
            "module_generation": gen,
            "request_id": id,
            "snapshot": snap,
            "result_path": state.join("result.json").display().to_string(),
        });
        if let Err(e) = atomic_write(
            &state.join("accepted.json"),
            format!(
                "{}\n",
                serde_json::to_string_pretty(&accepted_value).unwrap_or_default()
            )
            .as_bytes(),
        ) {
            eprintln!("m4-checked-events: publish accepted failed: {e}");
        }
    }
    if let Err(e) = atomic_write(&state.join("last-response.json"), bytes.as_bytes()) {
        eprintln!("m4-checked-events: publish last-response failed: {e}");
    }
    let _ = state_displays;
}

fn record_failure_state(state: &Path, response: &Value) {
    let bytes = format!(
        "{}\n",
        serde_json::to_string_pretty(response).unwrap_or_else(|_| "{}".into())
    );
    if let Err(e) = atomic_write(&state.join("error.json"), bytes.as_bytes()) {
        eprintln!("m4-checked-events: publish error.json failed: {e}");
    }
    if let Err(e) = atomic_write(&state.join("last-response.json"), bytes.as_bytes()) {
        eprintln!("m4-checked-events: publish last-response failed: {e}");
    }
}

// ---------------------------------------------------------------------------
// Check command
// ---------------------------------------------------------------------------

struct CheckOptions {
    gen1: PathBuf,
    request: PathBuf,
    state: Option<PathBuf>,
    timeout_ms: u64,
    cancel_file: Option<PathBuf>,
    max_report_bytes: usize,
}

fn read_request_text(path: &Path) -> Result<String, String> {
    if path.to_string_lossy() == "-" {
        let mut text = String::new();
        std::io::stdin()
            .read_to_string(&mut text)
            .map_err(|e| format!("read stdin: {e}"))?;
        Ok(text)
    } else {
        std::fs::read_to_string(path).map_err(|e| format!("read request {}: {e}", path.display()))
    }
}

fn check_command(opts: &CheckOptions) -> i32 {
    let started = Instant::now();
    // Producer first: a disabled producer is a transport failure, distinct
    // from a rejected request and from stale generations.
    let producer = match load_producer(&opts.gen1) {
        Ok(p) => p,
        Err(e) => {
            let (code, msg) = e
                .split_once(':')
                .map(|(c, m)| (c.to_string(), m.trim().to_string()))
                .unwrap_or_else(|| ("producer-disabled".into(), e.clone()));
            let map = base_response("failed", &code, "producer", &msg, None, None, None);
            let response = finish_response(map);
            if let Some(state) = &opts.state {
                record_failure_state(state, &response);
            }
            println!(
                "{}",
                serde_json::to_string_pretty(&response).unwrap_or_else(|_| "{}".into())
            );
            return EXIT_FAILED;
        }
    };
    let request_text = match read_request_text(&opts.request) {
        Ok(text) => text,
        Err(e) => {
            let map = base_response(
                "failed",
                "request-read",
                "transport",
                &e,
                None,
                Some(&producer),
                None,
            );
            let response = finish_response(map);
            if let Some(state) = &opts.state {
                record_failure_state(state, &response);
            }
            println!(
                "{}",
                serde_json::to_string_pretty(&response).unwrap_or_else(|_| "{}".into())
            );
            return EXIT_FAILED;
        }
    };
    let req = match parse_request(&request_text) {
        Ok(req) => req,
        Err(e) => {
            let map = base_response(
                "rejected",
                &e,
                "request",
                "request validation refused",
                None,
                Some(&producer),
                None,
            );
            let response = finish_response(map);
            if let Some(state) = &opts.state {
                record_failure_state(state, &response);
            }
            println!(
                "{}",
                serde_json::to_string_pretty(&response).unwrap_or_else(|_| "{}".into())
            );
            return EXIT_REJECTED;
        }
    };
    let snapshot = snapshot_identity(&req);
    // Request identity binds the actual prepared compiler, its source package
    // fingerprint and the checker contract before any producer process starts.
    let mut mismatch: Option<(&str, String)> = None;
    if req.expected_compiler != producer.compiler {
        mismatch = Some((
            "wrong-compiler",
            format!(
                "expected compiler {} but prepared compiler is {}",
                req.expected_compiler, producer.compiler
            ),
        ));
    } else if req.expected_package != producer.package {
        mismatch = Some((
            "wrong-package",
            format!(
                "expected package {} but prepared package is {}",
                req.expected_package, producer.package
            ),
        ));
    } else if req.expected_checker != producer.checker {
        mismatch = Some((
            "wrong-checker",
            format!(
                "expected checker {} but checker is {}",
                req.expected_checker, producer.checker
            ),
        ));
    }
    if let Some((code, msg)) = mismatch {
        let map = base_response(
            "rejected",
            code,
            "identity",
            &msg,
            Some(&req),
            Some(&producer),
            Some(&snapshot),
        );
        let response = finish_response(map);
        if let Some(state) = &opts.state {
            record_failure_state(state, &response);
        }
        println!(
            "{}",
            serde_json::to_string_pretty(&response).unwrap_or_else(|_| "{}".into())
        );
        return EXIT_REJECTED;
    }
    if let Some(state) = &opts.state {
        if let Err(e) = std::fs::create_dir_all(state) {
            let map = base_response(
                "failed",
                "state-unusable",
                "state",
                &format!("create state: {e}"),
                Some(&req),
                Some(&producer),
                Some(&snapshot),
            );
            let response = finish_response(map);
            println!(
                "{}",
                serde_json::to_string_pretty(&response).unwrap_or_else(|_| "{}".into())
            );
            return EXIT_FAILED;
        }
        match read_accepted(state) {
            Ok(Some((gen, _, _))) if req.generation < gen => {
                let map = base_response(
                    "stale",
                    "stale-generation",
                    "generation",
                    &format!(
                        "request generation {} is older than accepted generation {}",
                        req.generation, gen
                    ),
                    Some(&req),
                    Some(&producer),
                    Some(&snapshot),
                );
                let response = finish_response(map);
                record_failure_state(state, &response);
                println!(
                    "{}",
                    serde_json::to_string_pretty(&response).unwrap_or_else(|_| "{}".into())
                );
                return EXIT_STALE;
            }
            Ok(_) => {}
            Err(e) => {
                let map = base_response(
                    "failed",
                    "state-corrupt",
                    "state",
                    &e,
                    Some(&req),
                    Some(&producer),
                    Some(&snapshot),
                );
                let response = finish_response(map);
                record_failure_state(state, &response);
                println!(
                    "{}",
                    serde_json::to_string_pretty(&response).unwrap_or_else(|_| "{}".into())
                );
                return EXIT_FAILED;
            }
        }
    }
    if let Some(cancel) = &opts.cancel_file {
        if cancel.exists() {
            let map = base_response(
                "failed",
                "cancelled",
                "transport",
                "cancelled before producer start",
                Some(&req),
                Some(&producer),
                Some(&snapshot),
            );
            let response = finish_response(map);
            if let Some(state) = &opts.state {
                record_failure_state(state, &response);
            }
            println!(
                "{}",
                serde_json::to_string_pretty(&response).unwrap_or_else(|_| "{}".into())
            );
            return EXIT_FAILED;
        }
    }
    // Private snapshot directory: request filenames are validated relative
    // names, so no request path can escape this root.
    let root = opts.state.clone().unwrap_or_else(std::env::temp_dir);
    let snapshot_dir = root.join(format!("m4ce-snap-{}", random_suffix()));
    if let Err(e) = std::fs::create_dir_all(&snapshot_dir) {
        let map = base_response(
            "failed",
            "snapshot-unusable",
            "transport",
            &format!("create snapshot: {e}"),
            Some(&req),
            Some(&producer),
            Some(&snapshot),
        );
        let response = finish_response(map);
        if let Some(state) = &opts.state {
            record_failure_state(state, &response);
        }
        println!(
            "{}",
            serde_json::to_string_pretty(&response).unwrap_or_else(|_| "{}".into())
        );
        return EXIT_FAILED;
    }
    let mut setup_error = None;
    for f in &req.files {
        let path = snapshot_dir.join(&f.name);
        if let Some(parent) = path.parent() {
            if let Err(e) = std::fs::create_dir_all(parent) {
                setup_error = Some(format!("create module directory: {e}"));
                break;
            }
        }
        if let Err(e) = std::fs::write(&path, f.content.as_bytes()) {
            setup_error = Some(format!("write module {}: {e}", f.name));
            break;
        }
    }
    if let Some(e) = setup_error {
        let _ = std::fs::remove_dir_all(&snapshot_dir);
        let map = base_response(
            "failed",
            "snapshot-write",
            "transport",
            &e,
            Some(&req),
            Some(&producer),
            Some(&snapshot),
        );
        let response = finish_response(map);
        if let Some(state) = &opts.state {
            record_failure_state(state, &response);
        }
        println!(
            "{}",
            serde_json::to_string_pretty(&response).unwrap_or_else(|_| "{}".into())
        );
        return EXIT_FAILED;
    }
    let report_path = snapshot_dir.join("report.txt");
    let outcome = run_producer(
        &producer,
        &req,
        &snapshot_dir,
        &report_path,
        opts.timeout_ms,
        opts.cancel_file.as_deref(),
    );
    let (status, report_bytes) = match outcome {
        ProcOutcome::Done(status) if status.success() => (None, std::fs::read(&report_path).ok()),
        ProcOutcome::Done(status) => (
            Some((
                "producer-exit",
                format!("producer exited {:?}", status.code()),
            )),
            None,
        ),
        ProcOutcome::Killed("cancelled") => (
            Some(("cancelled", "producer cancelled and reaped".into())),
            None,
        ),
        ProcOutcome::Killed("timeout") => (
            Some((
                "timeout",
                "producer exceeded its time budget and was reaped".into(),
            )),
            None,
        ),
        ProcOutcome::Killed(other) => (Some((other, "producer stopped".into())), None),
        ProcOutcome::SpawnFailed(e) => (Some(("producer-spawn", e)), None),
    };
    let _ = std::fs::remove_dir_all(&snapshot_dir);
    if let Some((code, msg)) = status {
        let map = base_response(
            "failed",
            code,
            "transport",
            &msg,
            Some(&req),
            Some(&producer),
            Some(&snapshot),
        );
        let response = finish_response(map);
        if let Some(state) = &opts.state {
            record_failure_state(state, &response);
        }
        println!(
            "{}",
            serde_json::to_string_pretty(&response).unwrap_or_else(|_| "{}".into())
        );
        return EXIT_FAILED;
    }
    let Some(report_bytes) = report_bytes else {
        let map = base_response(
            "failed",
            "response-missing",
            "transport",
            "producer did not write its report",
            Some(&req),
            Some(&producer),
            Some(&snapshot),
        );
        let response = finish_response(map);
        if let Some(state) = &opts.state {
            record_failure_state(state, &response);
        }
        println!(
            "{}",
            serde_json::to_string_pretty(&response).unwrap_or_else(|_| "{}".into())
        );
        return EXIT_FAILED;
    };
    if report_bytes.len() > opts.max_report_bytes {
        let map = base_response(
            "failed",
            "truncated",
            "transport",
            &format!(
                "producer report {} bytes exceeds bound {}",
                report_bytes.len(),
                opts.max_report_bytes
            ),
            Some(&req),
            Some(&producer),
            Some(&snapshot),
        );
        let response = finish_response(map);
        if let Some(state) = &opts.state {
            record_failure_state(state, &response);
        }
        println!(
            "{}",
            serde_json::to_string_pretty(&response).unwrap_or_else(|_| "{}".into())
        );
        return EXIT_FAILED;
    }
    let report = match String::from_utf8(report_bytes) {
        Ok(r) => r,
        Err(_) => {
            let map = base_response(
                "failed",
                "malformed-response",
                "transport",
                "producer report is not UTF-8",
                Some(&req),
                Some(&producer),
                Some(&snapshot),
            );
            let response = finish_response(map);
            if let Some(state) = &opts.state {
                record_failure_state(state, &response);
            }
            println!(
                "{}",
                serde_json::to_string_pretty(&response).unwrap_or_else(|_| "{}".into())
            );
            return EXIT_FAILED;
        }
    };
    // Early stage refusals (before the structured export) and export refusals
    // are semantic rejections; transport/producer faults stay failures.
    let parsed = parse_event_export(&report, &req, &producer);
    let (map, code_status) = match parsed {
        Ok((mut result, publication)) => {
            let mut map = base_response(
                "ok",
                "ok",
                "check",
                "checked-event result",
                Some(&req),
                Some(&producer),
                Some(&snapshot),
            );
            result["publication"] = publication_json(&publication);
            map.insert("result".into(), result);
            map.insert("publication".into(), publication_json(&publication));
            (map, EXIT_OK)
        }
        Err(err) => {
            let mut map = base_response(
                err.status,
                &err.code,
                &err.stage,
                &err.message,
                Some(&req),
                Some(&producer),
                Some(&snapshot),
            );
            if let Some(diag) = err.diagnostic {
                map.insert("diagnostic".into(), diag);
            }
            (map, exit_for_status(err.status))
        }
    };
    if code_status == EXIT_OK {
        // The export header is authoritative; if it was absent, try the early
        // stage lines only for refusal classification.
        let mut final_map = map;
        if let Some(state) = &opts.state {
            match read_accepted(state) {
                Ok(Some((gen, _, _))) if gen > req.generation => {
                    let mut stale = base_response(
                        "stale",
                        "stale-result",
                        "generation",
                        &format!(
                            "result generation {} is older than accepted generation {}",
                            req.generation, gen
                        ),
                        Some(&req),
                        Some(&producer),
                        Some(&snapshot),
                    );
                    stale.insert("discarded_status".into(), json!("ok"));
                    let response = finish_response(stale);
                    record_failure_state(state, &response);
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&response).unwrap_or_else(|_| "{}".into())
                    );
                    return EXIT_STALE;
                }
                Err(e) => {
                    let mut fail = base_response(
                        "failed",
                        "state-corrupt",
                        "state",
                        &e,
                        Some(&req),
                        Some(&producer),
                        Some(&snapshot),
                    );
                    fail.insert("discarded_status".into(), json!("ok"));
                    let response = finish_response(fail);
                    record_failure_state(state, &response);
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&response).unwrap_or_else(|_| "{}".into())
                    );
                    return EXIT_FAILED;
                }
                _ => {}
            }
            final_map.insert("snapshot".into(), json!(snapshot));
            let response = finish_response(final_map);
            publish_state(
                state,
                &response,
                Some((req.generation, req.id.clone(), snapshot.clone())),
            );
            println!(
                "{}",
                serde_json::to_string_pretty(&response).unwrap_or_else(|_| "{}".into())
            );
        } else {
            println!(
                "{}",
                serde_json::to_string_pretty(&finish_response(final_map))
                    .unwrap_or_else(|_| "{}".into())
            );
        }
        return EXIT_OK;
    }
    // A missing EVENT-EXPORT may still carry an early stage refusal; classify
    // it from the real report lines rather than from a transport guess.
    if map.get("code").and_then(Value::as_str) == Some("malformed-response")
        && map.get("stage").and_then(Value::as_str) == Some("transport")
    {
        if let Some(refusal) = baseline_refusal_from_report(&report, &req) {
            let mut rejected = base_response(
                "rejected",
                &refusal.code,
                &refusal.stage,
                "checked-event check refused",
                Some(&req),
                Some(&producer),
                Some(&snapshot),
            );
            rejected.insert(
                "diagnostic".into(),
                json!({
                    "code": refusal.code,
                    "stage": refusal.stage,
                    "module": refusal.module,
                    "range": refusal.range,
                    "tail": refusal.tail,
                    "located": refusal.located,
                }),
            );
            let response = finish_response(rejected);
            if let Some(state) = &opts.state {
                record_failure_state(state, &response);
            }
            println!(
                "{}",
                serde_json::to_string_pretty(&response).unwrap_or_else(|_| "{}".into())
            );
            return EXIT_REJECTED;
        }
    }
    let response = finish_response(map);
    if let Some(state) = &opts.state {
        record_failure_state(state, &response);
    }
    eprintln!(
        "m4-checked-events: {} {} stage={} elapsed-ms={}",
        response["status"].as_str().unwrap_or("failed"),
        response["code"].as_str().unwrap_or("unknown"),
        response["stage"].as_str().unwrap_or("unknown"),
        started.elapsed().as_millis()
    );
    println!(
        "{}",
        serde_json::to_string_pretty(&response).unwrap_or_else(|_| "{}".into())
    );
    code_status
}

// ---------------------------------------------------------------------------
// Main
// ---------------------------------------------------------------------------

fn usage() {
    eprintln!("usage: m4-checked-events prepare --gen1 <directory> [--out <file>]");
    eprintln!("       m4-checked-events check --gen1 <directory> --request <file> [--state <dir>]");
    eprintln!("           [--timeout-ms <n>] [--cancel-file <file>] [--max-report-bytes <n>]");
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        usage();
        std::process::exit(EXIT_FAILED);
    }
    match args[0].as_str() {
        "prepare" | "identity" => {
            let mut gen1 = None;
            let mut out = None;
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--gen1" if i + 1 < args.len() => {
                        gen1 = Some(PathBuf::from(&args[i + 1]));
                        i += 2;
                    }
                    "--out" if i + 1 < args.len() => {
                        out = Some(PathBuf::from(&args[i + 1]));
                        i += 2;
                    }
                    other => {
                        eprintln!("m4-checked-events: unknown argument `{other}`");
                        usage();
                        std::process::exit(EXIT_FAILED);
                    }
                }
            }
            let Some(gen1) = gen1 else {
                usage();
                std::process::exit(EXIT_FAILED);
            };
            std::process::exit(prepare_command(&gen1, out.as_deref()));
        }
        "check" => {
            let mut gen1 = None;
            let mut request = None;
            let mut state = None;
            let mut timeout_ms = DEFAULT_TIMEOUT_MS;
            let mut cancel_file = None;
            let mut max_report_bytes = MAX_REPORT_BYTES as u64;
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--gen1" if i + 1 < args.len() => {
                        gen1 = Some(PathBuf::from(&args[i + 1]));
                        i += 2;
                    }
                    "--request" if i + 1 < args.len() => {
                        request = Some(PathBuf::from(&args[i + 1]));
                        i += 2;
                    }
                    "--state" if i + 1 < args.len() => {
                        state = Some(PathBuf::from(&args[i + 1]));
                        i += 2;
                    }
                    "--timeout-ms" if i + 1 < args.len() => {
                        timeout_ms = args[i + 1].parse().unwrap_or(DEFAULT_TIMEOUT_MS);
                        i += 2;
                    }
                    "--cancel-file" if i + 1 < args.len() => {
                        cancel_file = Some(PathBuf::from(&args[i + 1]));
                        i += 2;
                    }
                    "--max-report-bytes" if i + 1 < args.len() => {
                        max_report_bytes = args[i + 1].parse().unwrap_or(MAX_REPORT_BYTES as u64);
                        i += 2;
                    }
                    other => {
                        eprintln!("m4-checked-events: unknown argument `{other}`");
                        usage();
                        std::process::exit(EXIT_FAILED);
                    }
                }
            }
            let (Some(gen1), Some(request)) = (gen1, request) else {
                usage();
                std::process::exit(EXIT_FAILED);
            };
            let opts = CheckOptions {
                gen1,
                request,
                state,
                timeout_ms,
                cancel_file,
                max_report_bytes: max_report_bytes as usize,
            };
            std::process::exit(check_command(&opts));
        }
        "-h" | "--help" => {
            usage();
            std::process::exit(EXIT_OK);
        }
        other => {
            eprintln!("m4-checked-events: unknown command `{other}`");
            usage();
            std::process::exit(EXIT_FAILED);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn producer() -> Producer {
        Producer {
            dir: PathBuf::from("/tmp/prepared-gen1"),
            exe: PathBuf::from("/tmp/prepared-gen1/aac1053-compile.exe"),
            compiler: "a".repeat(64),
            package: "b".repeat(64),
            checker: CHECKER.to_string(),
        }
    }

    fn request_value() -> Value {
        json!({
            "protocol": PROTOCOL,
            "request_id": "r1",
            "package": "app",
            "entry": "main",
            "component": "Counter",
            "instance": "counter-1",
            "module_generation": 2,
            "files": [
                {"name": "main.at", "version": 1, "epoch": 2, "content": "fn main() int { return 1 }\n"}
            ],
            "expected": {
                "compiler": "a".repeat(64),
                "package": "b".repeat(64),
                "checker": CHECKER,
            }
        })
    }

    fn parse_value(v: &Value) -> Result<Request, String> {
        parse_request(&serde_json::to_string(v).unwrap())
    }

    #[test]
    fn request_validation_rejects_cross_generation_duplicates_and_escaping_paths() {
        let ok = parse_value(&request_value()).expect("valid request");
        assert_eq!(ok.generation, 2);
        assert_eq!(ok.files[0].inventory, "main");
        assert_eq!(ok.bases, vec![0]);

        let mut cross = request_value();
        cross["files"][0]["epoch"] = json!(1);
        assert_eq!(parse_value(&cross).unwrap_err(), "cross-generation");

        let mut duplicate = request_value();
        let first = duplicate["files"][0].clone();
        duplicate["files"].as_array_mut().unwrap().push(first);
        assert_eq!(parse_value(&duplicate).unwrap_err(), "duplicate-file");

        let mut escape = request_value();
        escape["files"][0]["name"] = json!("../main.at");
        assert_eq!(parse_value(&escape).unwrap_err(), "bad-file-path-component");

        let mut absolute = request_value();
        absolute["files"][0]["name"] = json!("/main.at");
        assert_eq!(parse_value(&absolute).unwrap_err(), "bad-file-name");

        let mut missing_entry = request_value();
        missing_entry["entry"] = json!("other");
        assert_eq!(parse_value(&missing_entry).unwrap_err(), "missing-entry");

        let mut too_many = request_value();
        too_many["files"] = json!([]);
        assert_eq!(parse_value(&too_many).unwrap_err(), "bad-file-count");
    }

    #[test]
    fn snapshot_identity_binds_content_version_and_generation() {
        let base = parse_value(&request_value()).unwrap();
        let snap = snapshot_identity(&base);
        assert_eq!(snap.len(), 64);

        let mut changed = request_value();
        changed["files"][0]["content"] = json!("fn main() int { return 2 }\n");
        let other = parse_value(&changed).unwrap();
        assert_ne!(snap, snapshot_identity(&other));

        let mut version = request_value();
        version["files"][0]["version"] = json!(3);
        let other_version = parse_value(&version).unwrap();
        assert_ne!(snap, snapshot_identity(&other_version));

        let mut generation = request_value();
        generation["module_generation"] = json!(3);
        generation["files"][0]["epoch"] = json!(3);
        let other_generation = parse_value(&generation).unwrap();
        assert_ne!(snap, snapshot_identity(&other_generation));
    }

    #[test]
    fn exported_records_group_checked_arguments_and_publication() {
        let req = parse_value(&request_value()).unwrap();
        let report = "\
EVENTS|10|5
DECL|0|-
WITH|0|-
PGATE|0|
BIND|0|-
PROMOTE|0|-
ORDER|0|-
INFER|0|-
GLOBALS|0|-
EVENT-EXPORT\t1\t0\tm4ce-event/1\tCounter\tcounter-1\t2\t1
EVENT-NODE\tCounter\t2\tapp.main\t0\t9\tfn main()
EVENT-MSG\tCounter\tAdd\t1\tapp.main\t0\t7\t1\tAdd(int)
EVENT-SLOT\tCounter\tAdd\t0\tint\tapp.main\t4\t7\tint
EVENT-HANDLER\tCounter\tAdd\t2\tage-on-widget-handler\tapp.main\t0\t9\t1\t.Add(d)
EVENT-PARAM\tCounter\tAdd\t0\td\tapp.main\t3\t4\tint\t1\td
EVENT-CLOSURE\tCounter\t5\tapp.main\t0\t2\t() => {}
EVENT-SEND\t10\tCounter\tclosure-call\tAdd\t1\t2\t5\tapp.main\t0\t5\t2\t.Add(d, 1)
EVENT-ARG\t10\t0\texpression\tapp.main\t2\t3\tint\t1\td
EVENT-ARG\t10\t1\tconditional\tapp.main\t4\t5\tint\t1\tif c { 1 } else { 2 }
EVENT-BIND\t10\t0\td\tapp.main\t2\t3\tparameter\t3\tapp.main\t3\t4\tint\t1\t0\td
EVENT-FIELD\t10\t0\tdate\tapp.main\t2\t3\tcell\tstr\t3
EVENT-INDEX\t10\t1\tapp.main\t4\t5\tint\t1\t0
EVENT-BRANCH\t10\t1\tcondition\tapp.main\t0\t1\tbool\t2\tc
EVENT-BRANCH\t10\t1\tthen\tapp.main\t2\t3\tint\t1\t1
EVENT-BRANCH\t10\t1\telse\tapp.main\t4\t5\tint\t1\t2
HIR|MIR aac.base-mir/1 1
|-1|-1
G|global count#0 int mut
G|init 0
ABC|00
";
        let (result, publication) =
            parse_event_export(report, &req, &producer()).expect("parsed export");
        assert_eq!(result["node_row"], 2);
        assert_eq!(result["messages"][0]["slots"][0]["type"], "int");
        assert_eq!(result["handlers"][0]["params"][0]["name"], "d");
        assert_eq!(result["closures"].as_array().unwrap().len(), 1);
        let send = &result["sends"][0];
        assert_eq!(send["kind"], "closure-call");
        assert_eq!(send["closure_row"], 5);
        let args = send["args"].as_array().unwrap();
        assert_eq!(args.len(), 2);
        assert_eq!(args[0]["type"], "int");
        assert_eq!(args[0]["bindings"][0]["target_kind"], "parameter");
        assert_eq!(args[0]["fields"][0]["name"], "date");
        assert_eq!(args[1]["kind"], "conditional");
        assert!(args[1]["indices"].as_array().unwrap().len() == 1);
        assert_eq!(args[1]["branches"].as_array().unwrap().len(), 3);
        assert_eq!(publication.status, "ok");
        assert_eq!(publication.globals.len(), 2);
    }

    #[test]
    fn export_refusals_carry_stage_code_and_location() {
        let req = parse_value(&request_value()).unwrap();
        let report = "\
EVENT-EXPORT\t1\t-85\tm4ce-event/1\tCounter\tcounter-1\t2\t1
EVENT-DIAG\tsource.type-mismatch\ttypecheck\tapp.main\t3\t4\targument 0 disagrees\t10
";
        let err = parse_event_export(report, &req, &producer())
            .err()
            .expect("refusal");
        assert_eq!(err.status, "rejected");
        assert_eq!(err.code, "source.type-mismatch");
        assert_eq!(err.stage, "typecheck");
        let diag = err.diagnostic.expect("diag");
        assert_eq!(diag["module"], "app.main");
        assert_eq!(diag["range"], json!([3, 4]));
        assert_eq!(diag["located"], true);
    }

    #[test]
    fn response_identity_mismatch_and_truncation_are_transport_failures() {
        let req = parse_value(&request_value()).unwrap();
        let report = "EVENT-EXPORT\t1\t0\tm4ce-event/1\tCounter\tWRONG\t2\t1\n";
        let err = parse_event_export(report, &req, &producer())
            .err()
            .expect("mismatch");
        assert_eq!(err.status, "failed");
        assert_eq!(err.code, "response-mismatch");

        let report =
            "EVENT-EXPORT\t1\t0\tm4ce-event/1\tCounter\tcounter-1\t2\t1\nEVENT-NODE\tbroken\n";
        let err = parse_event_export(report, &req, &producer())
            .err()
            .expect("malformed");
        assert_eq!(err.status, "failed");
        assert_eq!(err.code, "malformed-response");

        let mut wrong_checker = producer();
        wrong_checker.checker = "other".into();
        let report = "EVENT-EXPORT\t1\t0\tm4ce-event/1\tCounter\tcounter-1\t2\t1\n";
        let err = parse_event_export(report, &req, &wrong_checker)
            .err()
            .expect("checker");
        assert_eq!(err.code, "checker-mismatch");
    }

    #[test]
    fn early_stage_lines_map_to_located_semantic_refusals() {
        let req = parse_value(&request_value()).unwrap();
        let report = "EVENTS|10|5\nBIND|-11|ident 2..3 0 2..3\n";
        let refusal = baseline_refusal_from_report(report, &req).expect("refusal");
        assert_eq!(refusal.code, "bind.unresolved");
        assert_eq!(refusal.stage, "bind");
        assert_eq!(refusal.module, json!("app.main"));
        assert_eq!(refusal.range, json!([2, 3]));
        assert!(refusal.located);

        let report = "EVENTS|10|5\nPGATE|-85|EVENT-DIAG source.age.handler-parameter-type 4..5 typecheck d\n";
        let refusal = baseline_refusal_from_report(report, &req).expect("pgate refusal");
        assert_eq!(refusal.code, "source.age.handler-parameter-type");
        assert_eq!(refusal.range, json!([4, 5]));
    }

    /// A minimal v3 manifest whose fields match the public `debug` contract.
    fn public_manifest(package: &str, compiler: &str, mode: &str) -> String {
        let (target, debug_abi, release_abi) = if cfg!(all(
            target_os = "windows",
            target_arch = "x86_64",
            target_env = "msvc"
        )) {
            (
                "x86_64-pc-windows-msvc",
                "msvc-x64/priv-i32-bool-v1",
                "x86_64-pc-windows-msvc",
            )
        } else {
            (
                "aarch64-unknown-linux-gnu",
                "aapcs64/priv-i32-bool-v1",
                "aapcs64-linux-gnu",
            )
        };
        let (path, backend, purpose_backend, abi) = match mode {
            "debug" => ("direct-ac", "cranelift", "direct-ac", debug_abi),
            _ => ("a2r", "rustc-llvm", "a2r", release_abi),
        };
        format!(
            "{package}\n{compiler}\npurpose=gen1-compile-entry\nmode={mode}\ncompile_path={path}\n\
             codegen_backend={backend}\nbackend={purpose_backend}\ntarget={target}\n\
             abi={abi}\nfrontend=semantic-driver/1\nfrontend_mode=generated-auto-av\n\
             handwritten_syntax_files=0\nimplementation=independent-m5-ace-impl\n\
             execution_target={target}\nformat=gen1-compile-manifest/3\n"
        )
    }

    fn producer_dir(name: &str, manifest: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("m4ce-producer-{name}-{}", random_suffix()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("compile.manifest"), manifest).unwrap();
        std::fs::write(dir.join("aac1053-compile.exe"), b"prepared compiler").unwrap();
        dir
    }

    #[test]
    fn producer_identity_refuses_missing_or_tampered_executable() {
        let digest = blake3::hash(b"prepared compiler").to_hex().to_string();
        let dir = producer_dir("test", &public_manifest(&digest, &digest, "debug"));
        let loaded = load_producer(&dir).expect("matching producer");
        assert_eq!(loaded.compiler, digest);
        assert_eq!(loaded.package, digest);

        std::fs::write(dir.join("aac1053-compile.exe"), b"tampered compiler").unwrap();
        let err = load_producer(&dir).err().expect("tamper refused");
        assert!(err.starts_with("producer-entry-mismatch"), "{err}");

        std::fs::remove_dir_all(&dir).ok();
        let err = load_producer(&dir).err().expect("missing refused");
        assert!(err.starts_with("producer-manifest-missing"), "{err}");
    }

    fn preparation_receipt(package: &str, compiler: &str) -> Value {
        json!({
            "fingerprint": package, "compiler_digest": compiler,
            "frontend": "semantic-driver/1", "frontend_mode": "generated-auto-av",
            "handwritten_syntax_files": 0, "implementation": "independent-m5-ace-impl",
        })
    }

    #[test]
    fn producer_refuses_inconsistent_frontend_before_publishing_identity() {
        let digest = blake3::hash(b"prepared compiler").to_hex().to_string();
        for mode in ["debug", "release"] {
            let good = public_manifest(&digest, &digest, mode);
            let dir = producer_dir("frontend", &good);
            let manifest = dir.join("compile.manifest");
            let receipt = dir.join("preparation.receipt.json");
            let original = preparation_receipt(&digest, &digest);
            let out = dir.join("identity.json");
            std::fs::write(&receipt, original.to_string()).unwrap();
            load_producer(&dir).expect("matching frontend");
            let refused = |field: &str| {
                let error = load_producer(&dir).err().expect("inconsistent frontend");
                assert!(
                    error.starts_with("producer-manifest-refused") && error.contains(field),
                    "{error}"
                );
                assert_eq!(prepare_command(&dir, Some(&out)), EXIT_FAILED);
                assert!(!out.exists());
            };
            for (field, value, invalid) in [
                ("frontend", "semantic-driver/1", "unknown"),
                ("frontend_mode", "generated-auto-av", "invalid"),
                ("handwritten_syntax_files", "0", "1"),
                ("implementation", "independent-m5-ace-impl", "unknown"),
            ] {
                let line = format!("{field}={value}\n");
                for replacement in [
                    String::new(),
                    format!("{field}={invalid}\n"),
                    line.repeat(2),
                ] {
                    std::fs::write(&manifest, good.replace(&line, &replacement)).unwrap();
                    refused(field);
                }
                std::fs::write(&manifest, &good).unwrap();
                let mut changed = original.clone();
                changed[field] = if field == "handwritten_syntax_files" {
                    json!(1)
                } else {
                    json!(invalid)
                };
                std::fs::write(&receipt, changed.to_string()).unwrap();
                refused(field);
                let mut cached = original.clone();
                cached["cache_hit"] = json!(true);
                cached["produced_by"] = changed;
                std::fs::write(&receipt, cached.to_string()).unwrap();
                refused(field);
                std::fs::write(&receipt, original.to_string()).unwrap();
            }
            assert_eq!(prepare_command(&dir, Some(&out)), EXIT_OK);
            assert!(out.is_file());
            std::fs::remove_dir_all(dir).unwrap();
        }
    }

    #[test]
    fn wrong_request_package_is_rejected_but_conflicting_preparation_fails_first() {
        let digest = blake3::hash(b"prepared compiler").to_hex().to_string();
        let package = "b".repeat(64);
        let other = "c".repeat(64);
        let dir = producer_dir("package", &public_manifest(&package, &digest, "release"));
        std::fs::write(
            dir.join("preparation.receipt.json"),
            preparation_receipt(&package, &digest).to_string(),
        )
        .unwrap();
        let state = dir.join("state");
        std::fs::create_dir(&state).unwrap();
        let last_good = state.join("result.json");
        let old = br#"{"status":"ok","request_id":"last-good"}"#;
        std::fs::write(&last_good, old).unwrap();
        let opts = CheckOptions {
            gen1: dir.clone(),
            request: dir.join("request.json"),
            state: Some(state.clone()),
            timeout_ms: DEFAULT_TIMEOUT_MS,
            cancel_file: None,
            max_report_bytes: MAX_REPORT_BYTES,
        };
        let check = |expected: &str, exit| -> Value {
            let mut req = request_value();
            req["expected"]["compiler"] = json!(digest);
            req["expected"]["package"] = json!(expected);
            std::fs::write(&opts.request, req.to_string()).unwrap();
            assert_eq!(check_command(&opts), exit);
            assert_eq!(std::fs::read(&last_good).unwrap(), old);
            assert!(!state.join("accepted.json").exists());
            let error = std::fs::read(state.join("error.json")).unwrap();
            assert_eq!(
                error,
                std::fs::read(state.join("last-response.json")).unwrap()
            );
            serde_json::from_slice(&error).unwrap()
        };

        let wrong = check(&other, EXIT_REJECTED);
        assert_eq!(wrong["status"], "rejected");
        assert_eq!(wrong["stage"], "identity");
        assert_eq!(wrong["code"], "wrong-package");
        assert_eq!(wrong["identity"]["package"], package);

        // UI-290: only the manifest is altered. The original receipt still
        // binds the package, so PLAN-1482 fails admission before any request.
        std::fs::write(
            dir.join("compile.manifest"),
            public_manifest(&other, &digest, "release"),
        )
        .unwrap();
        let conflict = check(&package, EXIT_FAILED);
        assert_eq!(conflict["status"], "failed");
        assert_eq!(conflict["stage"], "producer");
        assert_eq!(conflict["code"], "producer-manifest-refused");
        assert_eq!(
            conflict["message"],
            "stripped or conflicting event preparation identity"
        );
        assert!(conflict.get("identity").is_none());
        assert!(conflict.get("request_id").is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// PLAN-1454 F-01: the out-of-process entry must refuse what the library
    /// admission refuses, instead of serving events from a comparison-only or
    /// legacy compiler.
    #[test]
    fn producer_refuses_baseline_and_non_v3_manifests() {
        let digest = blake3::hash(b"prepared compiler").to_hex().to_string();

        let old_two_line = producer_dir("old-two-line", &format!("{digest}\n{digest}\n"));
        let err = load_producer(&old_two_line)
            .err()
            .expect("old two-line refused");
        assert!(err.contains("not the mode-bearing format"), "{err}");

        let baseline = producer_dir(
            "baseline",
            &public_manifest(&digest, &digest, "baseline-a2r"),
        );
        let err = load_producer(&baseline).err().expect("baseline refused");
        assert!(err.contains("is not public"), "{err}");

        let mismatch = producer_dir(
            "mismatch",
            &public_manifest(&digest, &digest, "debug")
                .replace("compile_path=direct-ac", "compile_path=a2r"),
        );
        let err = load_producer(&mismatch)
            .err()
            .expect("path/backend mismatch refused");
        assert!(err.contains("does not match its mode"), "{err}");

        let release = producer_dir("release", &public_manifest(&digest, &digest, "release"));
        let loaded = load_producer(&release).expect("public release mode admitted");
        assert_eq!(loaded.compiler, digest);

        for dir in [old_two_line, baseline, mismatch, release] {
            std::fs::remove_dir_all(&dir).ok();
        }
    }
}
