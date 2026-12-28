//! `gen1-worker` — the bounded Gen1 corpus worker (PLAN-1053 T-03).
//!
//! One request on stdin, one JSON response on stdout, then exit — the same
//! single-exchange discipline as the mn-worker (`mnworker/1` precedent):
//! the AutoDown runner (auto-lang-core `ac_gen1`) spawns this worker per
//! case under Job containment and judges PARENT-SIDE; the worker never
//! sees the expected outcomes.
//!
//! Request (one JSON line):
//!   { "schema": "gen1worker/1",
//!     "prep_dir": "<absolute AAC1053_GEN1_DIR with the prepared exes>",
//!     "source_path": "<absolute .at source file>",
//!     "entry": "d_main",
//!     "budget_ms": 8000,
//!     "observe": ["channel", "result", "artifacts", "trace", "nodes"] }
//! Multi-file requests also carry `project: {root, files}` with the entry
//! first and every file named relative to the declared project directory.
//! `observe` (PLAN-1141) is optional and names the extra observation faces
//! the parent will judge; an unknown face is a request error, never a
//! silently omitted observation.
//!
//! Response (one JSON line):
//!   { "schema": "gen1worker/1", "nonce": <echoed>,
//!     "outcome": { "kind": "exit", "code": 14, "stdout": [], "stderr": [],
//!                  "evidence": { ... },
//!                  "channel": {"kind": "unit"|"value"|"text"|"object"|"other",
//!                              "observable": true|false, "payload": <i32|null>,
//!                              "detail": "<why>"},
//!                  "result": {"observable": bool, "text": <str|null>, "reason": "<text>"},
//!                  "artifacts": {"observable": bool, "entries": [...], "reason": "<text>"},
//!                  "trace": {"observable": bool, "events": [...], "reason": "<text>"},
//!                  "nodes": {"observable": bool, "entries": [...], "reason": "<text>"} }
//!                | { "kind": "refused", "report_head": "ERROR bind.unresolved 0 1..5" }
//!                | { "kind": "failure", "code": "<bridge/link/run failure class>",
//!                  "detail": "<text>" } }
//!
//! The chain: aac1053-compile (the Gen1 Auto compiler, mir) -> ABC ->
//! ace-aac-bridge (the 1051 machine-backend service) -> COFF or ARM ELF objects ->
//! parent-side link -> real PE or sealed ELF run. Every tool identity is admitted from
//! the preparation manifests before use.
//!
//! PLAN-1141 observation contract: every observation face is a REAL product
//! of this chain or is explicitly declared unobservable with a reason. The
//! entry channel comes from the decoded ABC entry signature (`unit` vs an
//! i32 `value`); the i32 payload is the native exit result. A text/object
//! program result has no PE-carried form, so `result` reports
//! `observable: false` rather than inventing text; the corpus artifact,
//! mark-trace and node faces likewise declare their producer boundary.

use ace_aac_gen1_conformance::SPARK;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

#[macro_use]
extern crate serde_json;

const PE_STREAM_CAP: usize = 4096;
/// The cap the PLAN-919 decoder accepts (a longer stderr is a truncated
/// observation, refused by the decoder rather than silently cut).
const LIFECYCLE_STREAM_CAP: usize = ace_native::config::STREAM_CAP;

fn main() {
    let stdin = std::io::stdin();
    let line = stdin
        .lock()
        .lines()
        .next()
        .and_then(|l| l.ok())
        .unwrap_or_default();
    let response = run_request(&line);
    let mut stdout = std::io::stdout().lock();
    let _ = stdout.write_all(response.as_bytes());
    let _ = stdout.write_all(b"\n");
}

// The explicit Spark benchmark binds stderr telemetry to its own nonce.
// No request or response fields change, and a failed observation cannot
// replace the chain's result. The parent rejects incomplete samples.
#[derive(Default)]
struct CycleTrace {
    start: Option<Instant>,
    admission: Option<u64>,
    compile: Option<u64>,
    bridge: Option<u64>,
    link: Option<u64>,
    run: Option<u64>,
    report: Option<String>,
    abc: Option<usize>,
    objects: Option<usize>,
    elf: Option<u64>,
    snapshot: Option<serde_json::Value>,
}

impl CycleTrace {
    fn timer(&self) -> Option<Instant> {
        self.start.map(|_| Instant::now())
    }

    fn publish(self, nonce: &serde_json::Value) {
        let Some(start) = self.start else { return };
        let mut row = json!({
            "schema": "gen1-cycle-worker/1",
            "nonce": nonce,
            "elapsed_ns": start.elapsed().as_nanos(),
            "stages_ns": {
                "admission": self.admission, "compile": self.compile,
                "bridge": self.bridge, "link": self.link, "run": self.run,
            },
            "bytes": {"abc": self.abc, "objects": self.objects, "elf": self.elf},
            "report": self.report,
        });
        if let Some(snapshot) = self.snapshot {
            row["snapshot"] = snapshot;
        }
        let _ = writeln!(std::io::stderr().lock(), "{row}");
    }
}

fn elapsed_ns(timer: Option<Instant>) -> Option<u64> {
    timer.map(|t| t.elapsed().as_nanos() as u64)
}

fn run_request(line: &str) -> String {
    let Ok(req) = serde_json::from_str::<serde_json::Value>(line) else {
        return json!({"schema": "gen1worker/1", "outcome": {"kind": "failure", "code": "gen1.request", "detail": "malformed request line"}}).to_string();
    };
    let nonce = req.get("nonce").cloned().unwrap_or(serde_json::Value::Null);
    let respond = |outcome: serde_json::Value| {
        json!({"schema": "gen1worker/1", "nonce": nonce, "outcome": outcome}).to_string()
    };
    let Some(prep_dir) = req.get("prep_dir").and_then(|v| v.as_str()) else {
        return respond(
            json!({"kind": "failure", "code": "gen1.request", "detail": "prep_dir missing"}),
        );
    };
    let Some(source_path) = req.get("source_path").and_then(|v| v.as_str()) else {
        return respond(
            json!({"kind": "failure", "code": "gen1.request", "detail": "source_path missing"}),
        );
    };
    if !Path::new(prep_dir).is_absolute() || !Path::new(source_path).is_absolute() {
        return respond(
            json!({"kind": "failure", "code": "gen1.request", "detail": "prep_dir and source_path must be absolute"}),
        );
    }
    let project = match ProjectInput::from_request(req.get("project"), Path::new(source_path)) {
        Ok(project) => project,
        Err(detail) => {
            return respond(json!({"kind": "failure", "code": "gen1.request", "detail": detail}));
        }
    };
    let budget = WorkerBudget::from_request(
        &req,
        std::env::var_os("AAC_GEN1_BUDGET_MAX_MS").as_deref(),
        std::env::var("AAC1054_CL_GENERATION").ok().as_deref(),
    );
    let observe = match Observe::from_request(req.get("observe")) {
        Ok(observe) => observe,
        Err(detail) => {
            return respond(json!({"kind": "failure", "code": "gen1.request", "detail": detail}));
        }
    };
    // PLAN-1142 T-07: `caps` (an array of capability strings) is optional;
    // present means the parent stated the check's capabilities, empty
    // included. They travel to the compile driver newline-separated.
    let caps = req.get("caps").and_then(|v| v.as_array()).map(|list| {
        list.iter()
            .filter_map(|cap| cap.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    });
    let foreign = match req.get("foreign") {
        Some(fv) => match serde_json::from_value::<ace_av::foreign_source::ForeignSpec>(fv.clone())
        {
            Ok(spec) => Some(spec),
            Err(detail) => {
                return respond(
                    json!({"kind": "failure", "code": "gen1.request", "detail": format!("invalid foreign spec: {detail}")}),
                );
            }
        },
        None => None,
    };
    let expected_mode = match req.get("mode") {
        Some(value) => match value.as_str() {
            Some(text) => match ace_aac_gen1_conformance::Gen1Mode::parse(text.trim()) {
                Ok(mode) => Some(mode),
                Err(detail) => {
                    return respond(json!({
                        "kind": "failure",
                        "code": "gen1.preparation",
                        "detail": format!("request mode: {detail}"),
                    }));
                }
            },
            None => {
                return respond(json!({
                    "kind": "failure",
                    "code": "gen1.request",
                    "detail": "mode must be `debug` or `release`",
                }));
            }
        },
        None => match ace_aac_gen1_conformance::expected_mode_from_env() {
            Ok(mode) => mode,
            Err(detail) => {
                return respond(json!({
                    "kind": "failure",
                    "code": "gen1.preparation",
                    "detail": detail,
                }));
            }
        },
    };
    let mut cycle = CycleTrace::default();
    if SPARK
        && std::env::var("ACE_GEN1_CYCLE_NONCE")
            .is_ok_and(|id| !id.is_empty() && nonce.as_str() == Some(id.as_str()))
    {
        cycle.start = Some(Instant::now());
    }
    let result = with_workspace(|work| {
        run_chain(
            work,
            Path::new(prep_dir),
            Path::new(source_path),
            project.as_ref(),
            budget,
            &observe,
            caps.as_deref(),
            foreign.as_ref(),
            expected_mode,
            &mut cycle,
        )
    });
    cycle.publish(&nonce);
    match result {
        Ok(Chain::Ran {
            code,
            stdout,
            stderr,
            evidence,
            observations,
        }) => {
            let mut outcome = json!({
                "kind": "exit", "code": code, "stdout": stdout, "stderr": stderr,
                "evidence": evidence,
            });
            for (name, value) in observations.into_iter().flatten() {
                outcome[name] = value;
            }
            respond(outcome)
        }
        Ok(Chain::Refused(head)) => respond(json!({"kind": "refused", "report_head": head})),
        Err(e) => respond(json!({"kind": "failure", "code": e.0, "detail": e.1})),
    }
}

/// PLAN-1141: the observation faces the parent asked this request to report.
/// A face is reported when requested and is a real chain product; an
/// unrequested face is never emitted (the parent judges only what it asked
/// for), and an unknown name is a request error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Face {
    Channel,
    Result,
    Artifacts,
    Trace,
    Nodes,
    /// PLAN-1142: the native runtime's PLAN-919 resource events of the real PE.
    Lifecycle,
}

#[derive(Debug, Clone, Default)]
struct Observe {
    faces: Vec<Face>,
}

impl Observe {
    fn from_request(value: Option<&serde_json::Value>) -> Result<Self, String> {
        let Some(value) = value else {
            return Ok(Self::default());
        };
        let items = value
            .as_array()
            .ok_or("observe must be an array of observation face names")?;
        let mut faces = Vec::new();
        for item in items {
            let name = item.as_str().ok_or("observe entries must be strings")?;
            let face = match name {
                "channel" => Face::Channel,
                "result" => Face::Result,
                "artifacts" => Face::Artifacts,
                "trace" => Face::Trace,
                "nodes" => Face::Nodes,
                "lifecycle" => Face::Lifecycle,
                other => return Err(format!("unknown observation face {other:?}")),
            };
            if faces.contains(&face) {
                return Err(format!("duplicate observation face {name:?}"));
            }
            faces.push(face);
        }
        Ok(Self { faces })
    }

    fn includes(&self, face: Face) -> bool {
        self.faces.contains(&face)
    }
}

/// The decoded ABC entry signature's result family (PLAN-1141). This is the
/// real channel declaration of the compiled program; the parent uses it to
/// separate a unit entry from an int entry returning 0 (PLAN-862's rule).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ChannelKind {
    Unit,
    Value,
    Text,
    Object,
    Other,
}

impl ChannelKind {
    fn as_str(self) -> &'static str {
        match self {
            ChannelKind::Unit => "unit",
            ChannelKind::Value => "value",
            ChannelKind::Text => "text",
            ChannelKind::Object => "object",
            ChannelKind::Other => "other",
        }
    }

    fn observable(self) -> bool {
        matches!(self, ChannelKind::Unit | ChannelKind::Value)
    }

    fn detail(self) -> &'static str {
        match self {
            ChannelKind::Unit => "the entry returns Unit (no i32 payload)",
            ChannelKind::Value if SPARK => "the ARM64 ELF returned an i32 through the checked Linux exit channel",
            ChannelKind::Value => "the entry returns an integer/bool result carried as the PE exit code",
            ChannelKind::Text => {
                "the entry result is a text value; the native program lane carries only the int exit code, so no text channel is observable"
            }
            ChannelKind::Object => {
                "the entry result is a dynamic/record/list value with no native text form on the program lane"
            }
            ChannelKind::Other => "the entry signature is not a value the native program lane can expose",
        }
    }
}

/// The lane family a cell transcript line names.
#[derive(Clone, Copy, PartialEq, Eq)]
enum CellFamily {
    Bool,
    Int,
    Str,
    StrView,
    List,
    Record,
    Variant,
    Closure,
}

/// The type of the slot an access to cell `index` reads or writes: the type
/// the compiled program itself states for that cell.
fn cell_type(module: &ace_av_core::mir::MirModule, index: u32) -> Option<u32> {
    use ace_av_core::mir::MirInstr;
    for function in &module.funcs {
        for block in &function.blocks {
            for instruction in &block.instrs {
                let slot = match instruction {
                    MirInstr::GlobalGet { dst, global, .. }
                    | MirInstr::GlobalTake { dst, global, .. }
                        if *global == index =>
                    {
                        *dst
                    }
                    MirInstr::GlobalSet { src, global, .. } if *global == index => *src,
                    _ => continue,
                };
                let ty = function.slots.get(slot as usize)?.ty;
                return Some(ty);
            }
        }
    }
    None
}

/// PLAN-1142 T-05: admit the module cells the compiler transcribed beside the
/// ABC. The transcript names each cell's lane word and whether it is mutable,
/// plus the initializer functions in run order; the wire index of a lane is
/// resolved against the decoded type table, so no numbering is duplicated.
fn admit_cells(
    module: &ace_av_core::mir::MirModule,
    path: &Path,
) -> Result<(Vec<ace_aac_bridge::WireGlobal>, Vec<u32>), (&'static str, String)> {
    use ace_av_core::mir::MirType;
    let transcript = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(("gen1.io", format!("read cell transcript: {error}"))),
    };
    let mut globals = Vec::new();
    let mut initializers = Vec::new();
    for line in transcript.lines() {
        let mut parts = line.split_whitespace();
        match parts.next() {
            Some("global") => {
                let name = parts.next().unwrap_or("cell").to_string();
                let lane = parts.next().unwrap_or("int");
                let mutable = parts.next() == Some("mut");
                // PLAN-1142 T-04: a cell's type is taken from the ABC itself,
                // the operand slot of an access to that cell. The transcript's
                // lane word only names the family (a list's element lane
                // cannot be spelled in a word).
                let family = match lane {
                    "bool" => CellFamily::Bool,
                    "int" => CellFamily::Int,
                    "str" => CellFamily::Str,
                    "str_view" => CellFamily::StrView,
                    "list" => CellFamily::List,
                    "record" => CellFamily::Record,
                    "variant" => CellFamily::Variant,
                    "closure" => CellFamily::Closure,
                    other => {
                        return Err((
                            "gen1.abc",
                            format!("cell `{name}` has unsupported lane `{other}`"),
                        ))
                    }
                };
                let ty = cell_type(module, globals.len() as u32).ok_or_else(|| {
                    (
                        "gen1.abc",
                        format!("cell `{name}` has no access in the ABC to type it"),
                    )
                })?;
                let agrees = match (family, &module.types[ty as usize]) {
                    (CellFamily::Bool, MirType::Bool)
                    | (CellFamily::Int, MirType::I32)
                    | (CellFamily::Str, MirType::Str)
                    | (CellFamily::StrView, MirType::StrView)
                    | (CellFamily::List, MirType::List(_))
                    | (CellFamily::Record, MirType::Record(_))
                    | (CellFamily::Variant, MirType::Variant(_))
                    | (CellFamily::Closure, MirType::Closure(_)) => true,
                    _ => false,
                };
                if !agrees {
                    return Err((
                        "gen1.abc",
                        format!(
                            "cell `{name}` is typed {:?} in the ABC but declared `{lane}`",
                            module.types[ty as usize]
                        ),
                    ));
                }
                globals.push(ace_aac_bridge::WireGlobal { name, ty, mutable });
            }
            Some("init") => {
                let index = parts
                    .next()
                    .and_then(|value| value.parse::<u32>().ok())
                    .ok_or_else(|| {
                        (
                            "gen1.abc",
                            "cell transcript names a malformed initializer".to_string(),
                        )
                    })?;
                initializers.push(index);
            }
            _ => {}
        }
    }
    Ok((globals, initializers))
}

fn entry_channel(module: &ace_av_core::mir::MirModule) -> ChannelKind {
    use ace_av_core::mir::MirType;
    let Some(func) = module.funcs.get(module.entry as usize) else {
        return ChannelKind::Other;
    };
    let Some(MirType::Fn(sig)) = module.types.get(func.sig as usize) else {
        return ChannelKind::Other;
    };
    match module.types.get(sig.result as usize) {
        Some(MirType::Unit) => ChannelKind::Unit,
        Some(
            MirType::I32
            | MirType::Bool
            | MirType::I8
            | MirType::U8
            | MirType::U32
            | MirType::I64
            | MirType::U64,
        ) => ChannelKind::Value,
        Some(MirType::Str | MirType::StrView | MirType::Char) => ChannelKind::Text,
        Some(_) => ChannelKind::Object,
        None => ChannelKind::Other,
    }
}

/// The observations collected for one successful chain run, in the order the
/// parent expects them (`None` for faces that were not requested).
type Observations = [Option<(&'static str, serde_json::Value)>; 5];

enum Chain {
    Ran {
        code: i32,
        stdout: Vec<u8>,
        stderr: Vec<u8>,
        evidence: serde_json::Value,
        observations: Observations,
    },
    Refused(String),
}

fn file_digest(path: &Path) -> std::io::Result<blake3::Hash> {
    std::fs::read(path).map(|bytes| blake3::hash(&bytes))
}

struct ProjectInput {
    root: PathBuf,
    files: Vec<String>,
}

impl ProjectInput {
    fn from_request(
        value: Option<&serde_json::Value>,
        entry: &Path,
    ) -> Result<Option<Self>, String> {
        let Some(value) = value else {
            return Ok(None);
        };
        let root = value
            .get("root")
            .and_then(serde_json::Value::as_str)
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .ok_or("project.root must be absolute")?;
        let names = value
            .get("files")
            .and_then(serde_json::Value::as_array)
            .filter(|items| !items.is_empty())
            .ok_or("project.files must name the entry and its sources")?;
        let canonical_root = root
            .canonicalize()
            .map_err(|e| format!("project.root: {e}"))?;
        let entry = entry
            .canonicalize()
            .map_err(|e| format!("project entry: {e}"))?;
        let mut files = Vec::with_capacity(names.len());
        let mut identities = std::collections::BTreeSet::new();
        for name in names {
            let path = name
                .as_str()
                .ok_or("project file must be a relative .at path")?;
            if !path.ends_with(".at")
                || path.contains(['\\', ':', '\r', '\n'])
                || path
                    .split('/')
                    .any(|part| part.is_empty() || matches!(part, "." | ".."))
            {
                return Err(format!("invalid project source path {path:?}"));
            }
            let actual = root
                .join(path)
                .canonicalize()
                .map_err(|e| format!("project source {path:?}: {e}"))?;
            if !actual.starts_with(&canonical_root)
                || !actual.is_file()
                || !identities.insert(actual.clone())
            {
                return Err(format!(
                    "project source {path:?} must name a distinct file in project.root"
                ));
            }
            if files.is_empty() && actual != entry {
                return Err("the first project source must be the entry".into());
            }
            files.push(path.to_owned());
        }
        Ok(Some(Self { root, files }))
    }

    fn digest(&self) -> std::io::Result<blake3::Hash> {
        let mut hash = blake3::Hasher::new_derive_key("aac Gen1 project sources v1");
        for file in &self.files {
            hash.update(&(file.len() as u64).to_le_bytes());
            hash.update(file.as_bytes());
            hash.update(file_digest(&self.root.join(file))?.as_bytes());
        }
        Ok(hash.finalize())
    }

    /// Total admitted source bytes (the PLAN-1142 T-03 work-budget input).
    fn bytes(&self) -> u64 {
        self.files
            .iter()
            .filter_map(|file| std::fs::metadata(self.root.join(file)).ok())
            .map(|meta| meta.len())
            .sum()
    }

    fn inventory(&self) -> String {
        self.files
            .iter()
            .map(|name| name.strip_suffix(".at").expect("validated project source"))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

fn bundled_input(build: blake3::Hash, role: &str) -> [u8; 32] {
    // The preparation fingerprint binds source, grammar and stdlib bytes.
    let mut digest = blake3::Hasher::new_derive_key(role);
    digest.update(build.as_bytes());
    *digest.finalize().as_bytes()
}

// Decode a Spark Linux ARM64 process exit and authenticated transport lines.
// On freestanding scalar/text lanes (no console grant), only the authenticated
// wide exit or typed arithmetic trap may write to stderr. On collections lanes,
// the authenticated wide-exit line (`MN-LANG-EXIT <nonce:016x> <bits:08x>`) is
// decoded and stripped without disturbing `MN-LANG-ERROR`, `MN-LANG-TRAP`,
// `MN-LANG-RESULT`, `MN-COLL-TRAP`, lifecycle telemetry, or guest stderr.
fn decode_spark_exit(
    status: i32,
    stderr: Vec<u8>,
    nonce: u64,
    runtime: ace_aac_bridge::NativeRuntime,
) -> Result<(i32, Vec<u8>, Option<serde_json::Value>), (&'static str, String)> {
    if runtime == ace_aac_bridge::NativeRuntime::Collections {
        if nonce == 0 || stderr.is_empty() {
            return Ok((status, stderr, None));
        }
        let prefix = format!("MN-LANG-EXIT {nonce:016x} ");
        let mut decoded_code = status;
        let mut cleaned = Vec::with_capacity(stderr.len());
        let mut found_wide = false;
        for chunk in stderr.split_inclusive(|b| *b == b'\n') {
            if !found_wide {
                if let Ok(line) = std::str::from_utf8(chunk) {
                    if let Some(hex) = line
                        .strip_prefix(&prefix)
                        .and_then(|s| s.strip_suffix('\n'))
                    {
                        if hex.len() == 8 {
                            if let Ok(bits) = u32::from_str_radix(hex, 16) {
                                if hex == format!("{bits:08x}")
                                    && bits > 255
                                    && (bits as u8 as i32) == status
                                {
                                    decoded_code = bits as i32;
                                    found_wide = true;
                                    continue;
                                }
                            }
                        }
                    }
                }
            }
            cleaned.extend_from_slice(chunk);
        }
        return Ok((decoded_code, cleaned, None));
    }
    if stderr.is_empty() {
        return Ok((status, stderr, None));
    }
    let line = std::str::from_utf8(&stderr).unwrap_or_default();
    if let Some(hex) = line
        .strip_prefix(&format!("MN-LANG-EXIT {nonce:016x} "))
        .and_then(|s| s.strip_suffix('\n'))
    {
        if let Ok(bits) = u32::from_str_radix(hex, 16) {
            if hex == format!("{bits:08x}") && bits > 255 && bits as u8 as i32 == status {
                return Ok((bits as i32, Vec::new(), None));
            }
        }
    }
    if status == 70 {
        for reason in 1..=9 {
            if let Some(label) = ace_native::typed_entry::trap_label(reason) {
                if line == format!("MN-LANG-TRAP {nonce:016x} {label}\n") {
                    return Ok((70, Vec::new(), Some(json!({ "native_reason": label }))));
                }
            }
        }
    }
    Err(("gen1.run", "invalid Spark scalar transport".into()))
}

type ChainResult = Result<Chain, (&'static str, String)>;

fn with_workspace(run: impl FnOnce(&Path) -> ChainResult) -> ChainResult {
    use std::hash::{BuildHasher, RandomState};
    let work = std::env::temp_dir().join(format!(
        "aac1053-gen1worker-{}-{:016x}",
        std::process::id(),
        RandomState::new().hash_one(())
    ));
    std::fs::create_dir(&work).map_err(|e| ("gen1.io", e.to_string()))?;
    let result = run(&work);
    std::fs::remove_dir_all(&work).map_err(|e| ("gen1.cleanup", format!("{work:?}: {e}")))?;
    result
}

/// Admit a self-hosted PE32+ or static ELF64 child compiler directory (Gen2/Gen3)
/// when `expected_mode` is unset. Rejects a tampered manifest, foreign executable,
/// stale source fingerprint, or bridge mismatch.
fn try_admit_gen_next_child(
    prep: &Path,
) -> Result<
    Option<(PathBuf, blake3::Hash, blake3::Hash, String, String, String)>,
    (&'static str, String),
> {
    let windows = ace_aac_gen1_conformance::WINDOWS_MSVC;
    if !(SPARK || windows) || !prep.is_absolute() {
        return Ok(None);
    }
    let manifest_path = prep.join(ace_aac_gen1_conformance::COMPILE_MANIFEST);
    let Ok(text) = std::fs::read_to_string(&manifest_path) else {
        return Ok(None);
    };
    let lines: Vec<&str> = text.lines().collect();
    let is_gen_next_child = !text.starts_with("exp1:")
        && lines.len() >= 10
        && lines.iter().any(|l| l.starts_with("link-receipt="))
        && lines.iter().any(|l| l.starts_with("bridge-source="))
        && lines.iter().any(|l| l.starts_with("abc="))
        && lines.iter().any(|l| {
            l.strip_prefix("target=")
                == Some(
                    ace_aac_gen1_conformance::certification::TargetFormat::host_default()
                        .target_platform(),
                )
        });
    if !is_gen_next_child {
        return Ok(None);
    }
    let expected_fp = ace_aac_gen1_conformance::compile_fingerprint()
        .to_hex()
        .to_string();
    if lines.first().copied() != Some(expected_fp.as_str()) {
        return Err((
            "gen1.preparation",
            "stale self-hosted child compiler source fingerprint".into(),
        ));
    }
    let compile = prep.join(ace_aac_gen1_conformance::COMPILE_EXE);
    let compiler_bytes = std::fs::read(&compile)
        .map_err(|e| ("gen1.preparation", format!("read {compile:?}: {e}")))?;
    let compiler_digest = ace_aac_gen1_conformance::host_tool_digest(&compiler_bytes)
        .map_err(|e| ("gen1.preparation", format!("{compile:?}: {e}")))?;
    if lines.get(1).copied() != Some(compiler_digest.to_hex().as_str()) {
        return Err((
            "gen1.preparation",
            "self-hosted child compiler executable digest differs from compile.manifest".into(),
        ));
    }
    if SPARK {
        ace_aac_gen1_conformance::elf::verify_declared_elf_runtime(&compiler_bytes).map_err(
            |e| {
                (
                    "gen1.preparation",
                    format!("self-hosted child compiler ELF64 runtime audit failed: {e}"),
                )
            },
        )?;
    }
    let tools_path = prep.join(ace_aac_gen1_conformance::TOOLS_MANIFEST);
    let tools_text = std::fs::read_to_string(&tools_path)
        .map_err(|e| ("gen1.preparation", format!("read {tools_path:?}: {e}")))?;
    let bridge_exe = prep.join(ace_aac_gen1_conformance::BRIDGE_EXE);
    let bridge_bytes = std::fs::read(&bridge_exe)
        .map_err(|e| ("gen1.preparation", format!("read {bridge_exe:?}: {e}")))?;
    let bridge_digest = ace_aac_gen1_conformance::host_tool_digest(&bridge_bytes)
        .map_err(|e| ("gen1.preparation", format!("{bridge_exe:?}: {e}")))?;
    let mut tool_lines = tools_text.lines();
    if tool_lines.next() != Some("ace-aac-bridge")
        || tool_lines.next() != Some(bridge_digest.to_hex().as_str())
        || lines.get(3).copied() != Some(bridge_digest.to_hex().as_str())
    {
        return Err((
            "gen1.preparation",
            "self-hosted child bridge digest differs from compile.manifest / tools.manifest".into(),
        ));
    }
    if windows {
        ace_aac_gen1_conformance::pe::verify_compiler_generation(
            prep,
            &lines,
            &compiler_bytes,
            bridge_digest,
        )
        .map_err(|e| ("gen1.preparation", e))?;
    } else {
        let gen_manifest_path = prep.join("generation.manifest");
        let gen_manifest_text = std::fs::read_to_string(&gen_manifest_path).map_err(|e| {
            (
                "gen1.preparation",
                format!("read {gen_manifest_path:?}: {e}"),
            )
        })?;
        let gen_manifest: serde_json::Value =
            serde_json::from_str(&gen_manifest_text).map_err(|e| {
                (
                    "gen1.preparation",
                    format!("parse generation.manifest: {e}"),
                )
            })?;
        if gen_manifest.get("image_blake3").and_then(|v| v.as_str())
            != Some(compiler_digest.to_hex().as_str())
        {
            return Err((
                "gen1.preparation",
                "generation.manifest image_blake3 differs from self-hosted compiler digest".into(),
            ));
        }
    }
    Ok(Some((
        compile,
        compiler_digest,
        ace_aac_gen1_conformance::compile_fingerprint(),
        "self-hosted".to_owned(),
        "direct-ac".to_owned(),
        "cranelift".to_owned(),
    )))
}

struct WorkerBudget {
    stage_ms: u32,
    explicit_child_cl: bool,
}

impl WorkerBudget {
    fn from_request(
        req: &serde_json::Value,
        cap: Option<&std::ffi::OsStr>,
        generation: Option<&str>,
    ) -> Self {
        // PLAN-1142: preserve the daily cap and the parent's explicit override.
        let requested = req["budget_ms"].as_u64().unwrap_or(8_000);
        let cap_ms = cap
            .and_then(|v| v.to_str()?.parse::<u64>().ok())
            .filter(|v| *v > 0)
            .unwrap_or(15_000);
        Self {
            stage_ms: requested.min(cap_ms) as u32,
            // PLAN-1504: the Windows CL caller already requests 25 s / 30 s.
            // Even an invalid explicit cap must keep the old fallback.
            explicit_child_cl: ace_aac_gen1_conformance::WINDOWS_MSVC
                && cap.is_none()
                && matches!(generation, Some("gen2" | "gen3"))
                && requested == 25_000
                && req["schema"] == "gen1worker/1"
                && req["entry"] == "d_main",
        }
    }

    fn compile_ms(&self, admitted_child: bool, admitted_bytes: u64) -> u64 {
        let stage = u64::from(self.stage_ms);
        if (admitted_child && self.explicit_child_cl) || admitted_bytes > 50_000 {
            stage.max(25_000)
        } else if admitted_bytes > 15_000 {
            stage.max(9_500)
        } else {
            stage
        }
    }
}

fn run_chain(
    work: &Path,
    prep: &Path,
    source: &Path,
    project: Option<&ProjectInput>,
    budget: WorkerBudget,
    observe: &Observe,
    caps: Option<&str>,
    foreign: Option<&ace_av::foreign_source::ForeignSpec>,
    expected_mode: Option<ace_aac_gen1_conformance::Gen1Mode>,
    cycle: &mut CycleTrace,
) -> Result<Chain, (&'static str, String)> {
    use auto_tool_execution::{run_command_capture, ExitKind, TreeScope};
    let started = std::time::Instant::now();
    let admission_start = cycle.timer();
    let mut snapshot_key = None;
    let budget_ms = budget.stage_ms;
    let mut admitted_child = false;
    let (
        compile,
        compiler_digest,
        compiler_source,
        prep_mode,
        prep_compile_path,
        prep_codegen_backend,
    ) = if expected_mode.is_none() {
        if let Some(child) = try_admit_gen_next_child(prep)? {
            admitted_child = true;
            child
        } else {
            let (compile, manifest) = ace_aac_gen1_conformance::admit_consumer(prep, None)
                .map_err(|detail| ("gen1.preparation", detail))?;
            let compiler_source =
                blake3::Hash::from_hex(&manifest.fingerprint).map_err(|error| {
                    (
                        "gen1.preparation",
                        format!("compiler source fingerprint: {error}"),
                    )
                })?;
            if SPARK && compiler_source != ace_aac_gen1_conformance::compile_fingerprint() {
                return Err((
                    "gen1.preparation",
                    "stale Spark compiler source fingerprint".into(),
                ));
            }
            let compiler_bytes = std::fs::read(&compile)
                .map_err(|e| ("gen1.preparation", format!("read {compile:?}: {e}")))?;
            let compiler_digest = ace_aac_gen1_conformance::host_tool_digest(&compiler_bytes)
                .map_err(|e| ("gen1.preparation", format!("{compile:?}: {e}")))?;
            let prep_mode = manifest.mode.clone().ok_or((
                "gen1.preparation",
                "preparation manifest missing mode".to_owned(),
            ))?;
            let prep_compile_path = manifest.compile_path.clone().unwrap_or_default();
            let prep_codegen_backend = manifest.codegen_backend.clone().unwrap_or_default();
            (
                compile,
                compiler_digest,
                compiler_source,
                prep_mode,
                prep_compile_path,
                prep_codegen_backend,
            )
        }
    } else {
        let (compile, manifest) = ace_aac_gen1_conformance::admit_consumer(prep, expected_mode)
            .map_err(|detail| ("gen1.preparation", detail))?;
        if cycle.start.is_some()
            && manifest.format.as_deref()
                == Some(ace_aac_gen1_conformance::native_identity::EXP_FORMAT)
        {
            snapshot_key = manifest.key.clone();
        }
        let compiler_source = blake3::Hash::from_hex(&manifest.fingerprint).map_err(|error| {
            (
                "gen1.preparation",
                format!("compiler source fingerprint: {error}"),
            )
        })?;
        if SPARK && compiler_source != ace_aac_gen1_conformance::compile_fingerprint() {
            return Err((
                "gen1.preparation",
                "stale Spark compiler source fingerprint".into(),
            ));
        }
        let compiler_bytes = std::fs::read(&compile)
            .map_err(|e| ("gen1.preparation", format!("read {compile:?}: {e}")))?;
        let compiler_digest = ace_aac_gen1_conformance::host_tool_digest(&compiler_bytes)
            .map_err(|e| ("gen1.preparation", format!("{compile:?}: {e}")))?;
        let prep_mode = manifest.mode.clone().ok_or((
            "gen1.preparation",
            "preparation manifest missing mode".to_owned(),
        ))?;
        let prep_compile_path = manifest.compile_path.clone().unwrap_or_default();
        let prep_codegen_backend = manifest.codegen_backend.clone().unwrap_or_default();
        (
            compile,
            compiler_digest,
            compiler_source,
            prep_mode,
            prep_compile_path,
            prep_codegen_backend,
        )
    };
    let bridge_exe = prep.join(ace_aac_gen1_conformance::BRIDGE_EXE);
    let bridge_bytes = std::fs::read(&bridge_exe)
        .map_err(|e| ("gen1.preparation", format!("read {bridge_exe:?}: {e}")))?;
    let bridge_digest = ace_aac_gen1_conformance::host_tool_digest(&bridge_bytes)
        .map_err(|e| ("gen1.preparation", format!("{bridge_exe:?}: {e}")))?;
    let read_source_identity = || {
        match project {
            Some(project) => project.digest(),
            None => file_digest(source),
        }
        .map_err(|e| ("gen1.io", e.to_string()))
    };
    let source_digest = read_source_identity()?;
    cycle.admission = elapsed_ns(admission_start);

    if let Some(spec) = foreign {
        if spec.kind == "python" || spec.provider == "py" {
            return Err((
                "gen1.scope.foreign-python",
                "Python foreign provider (use.py) is outside direct native AC PE scope; owned by AV and A2PY lanes".into(),
            ));
        }
        #[cfg(not(any(
            windows,
            all(target_os = "linux", target_arch = "aarch64", target_env = "gnu")
        )))]
        return Err((
            "gen1.foreign",
            "prepared foreign providers require Windows x64 or Spark Linux AArch64".into(),
        ));
    }
    #[cfg(any(
        windows,
        all(target_os = "linux", target_arch = "aarch64", target_env = "gnu")
    ))]
    let foreign_art = foreign
        .map(|spec| {
            ace_av::foreign_source::load_provider_for_native(spec).map_err(|diag| {
                let code = diag
                    .get("code")
                    .and_then(|v| v.as_str())
                    .unwrap_or("foreign.prepared");
                let msg = diag
                    .get("message")
                    .and_then(|v| v.as_str())
                    .unwrap_or("prepared foreign provider error");
                ("gen1.foreign", format!("{code}: {msg}"))
            })
        })
        .transpose()?;

    let output = work.join("report.txt");
    let abc_path = work.join("closure.abc");
    // PLAN-1142 T-05: the compile transcript carries the module cells and the
    // initializer order (the ABC wire itself carries no cell table).
    let globals_path = work.join("globals.txt");
    #[cfg(not(any(
        windows,
        all(target_os = "linux", target_arch = "aarch64", target_env = "gnu")
    )))]
    let (foreign_decls_info, spark_verified_archive) =
        (None::<(PathBuf, String)>, None::<(PathBuf, blake3::Hash)>);
    #[cfg(any(
        windows,
        all(target_os = "linux", target_arch = "aarch64", target_env = "gnu")
    ))]
    let (foreign_decls_info, spark_verified_archive) = if let Some(ref art) = foreign_art {
        let decls_path = work.join("foreign-decls.json");
        let decls_bytes = serde_json::to_vec(art.admitted.source_declarations_ref())
            .map_err(|e| ("gen1.foreign", format!("serialize foreign decls: {e}")))?;
        let authority = blake3::hash(&decls_bytes).to_hex().to_string();
        #[cfg(all(target_os = "linux", target_arch = "aarch64", target_env = "gnu"))]
        let verified_archive = if let Some(spec) = foreign {
            Some(verify_spark_foreign_provider(spec, art, &authority)?)
        } else {
            None
        };
        #[cfg(not(all(target_os = "linux", target_arch = "aarch64", target_env = "gnu")))]
        let verified_archive: Option<(PathBuf, blake3::Hash)> = None;
        std::fs::write(&decls_path, &decls_bytes).map_err(|e| ("gen1.io", e.to_string()))?;
        (Some((decls_path, authority)), verified_archive)
    } else {
        (None, None)
    };

    // 1. Gen1 compile (mir) — the Auto pipeline is the authority.
    //
    // PLAN-1142 T-03: the compile executable is itself produced by the A2R
    // collections lane, whose work billing charges a large constant per
    // admitted source row. A fixed floor refused a real 59,546 B / 8,505-line
    // document for its own bookkeeping, so the work budget is derived from the
    // admitted source size with the documented linear formula below. A
    // super-linear blow-up still trips it, and the wall-clock deadline remains
    // the separate bound.
    const COMPILE_WORK_FLOOR: u64 = 1 << 27;
    const COMPILE_WORK_PER_BYTE: u64 = 1 << 17;
    let prepared_inputs = stdlib_graft::prepare_compile_inputs(work, source, project)?;
    let admitted_bytes = prepared_inputs.admitted_bytes;
    let compile_work = COMPILE_WORK_FLOOR.max(admitted_bytes.saturating_mul(COMPILE_WORK_PER_BYTE));
    let mut cmd = Command::new(&compile);
    cmd.env_clear();
    if let Some(system_root) = std::env::var_os("SystemRoot") {
        cmd.env("SystemRoot", system_root);
    }
    // The semantic step budget is the compiler's own fuel, charged per
    // admitted row; the driver default (10^6) covers roughly 4,000 rows, so
    // it is derived from the same admitted size (documented linear formula:
    // the measured need is ~1,024-2,048 steps per source row, and this dense
    // sample shape spends ~7 bytes per row).
    const COMPILE_STEP_FLOOR: u64 = 8_000_000;
    const COMPILE_STEPS_PER_BYTE: u64 = 512;
    let compile_steps =
        COMPILE_STEP_FLOOR.max(admitted_bytes.saturating_mul(COMPILE_STEPS_PER_BYTE));
    cmd.current_dir(&work)
        .env("A2X_RT_BUDGET", compile_work.to_string())
        .env("AAC1047_STEPS", compile_steps.to_string())
        .env("AAC1047_OUTPUT", &output)
        .env("AAC1047_TYPED", "1")
        .env("AAC1047_HIR", "mir")
        .env("AAC1055_ABC", &abc_path)
        .env("AAC1055_GLOBALS", &globals_path);
    // PLAN-1142 T-07: the check's declared capabilities are an input of the
    // compile (the AV oracle compiles under the same list). Present but empty
    // states "no capability"; absent keeps the caller's legacy behaviour.
    if let Some(caps) = caps {
        cmd.env("AAC1147_CAPS", caps);
        cmd.env("AAC1147_CAPS_STATED", "1");
    }
    if let Some((ref decls_path, ref authority)) = foreign_decls_info {
        cmd.env("AAC1047_FOREIGN_PATH", decls_path)
            .env("AAC1047_FOREIGN_AUTHORITY", authority);
    }
    if let Some((proj_root, proj_inv)) = prepared_inputs.project {
        cmd.env("AAC1047_PROJECT", proj_root)
            // Match the AV language oracle (`language_source_worker.rs`): the
            // unqualified CL project root belongs to package `auto`.
            .env("AAC1047_PACKAGE", "auto")
            .env("AAC1047_INVENTORY", proj_inv)
            .env(
                "AAC1047_SYS_TARGET",
                if SPARK { "Linux" } else { "Windows" },
            );
    } else if let Some(input_path) = prepared_inputs.single_file {
        cmd.env("AAC1047_INPUT", input_path);
    } else {
        cmd.env("AAC1047_INPUT", source);
    }
    let compile_budget_ms = budget.compile_ms(admitted_child, admitted_bytes);
    let compile_start = cycle.timer();
    let run = run_command_capture(
        cmd,
        TreeScope::ProcessTree,
        Some(std::time::Duration::from_millis(compile_budget_ms)),
    )
    .map_err(|e| ("gen1.compile", e.to_string()))?;
    cycle.compile = elapsed_ns(compile_start);
    if !matches!(run.kind, ExitKind::Success) {
        return Err((
            "gen1.compile",
            format!(
                "compile exited {:?}: {}",
                run.kind,
                String::from_utf8_lossy(run.stderr.as_deref().unwrap_or_default())
            ),
        ));
    }
    if read_source_identity()? != source_digest
        || file_digest(&compile).map_err(|e| ("gen1.io", e.to_string()))? != compiler_digest
        || file_digest(&bridge_exe).map_err(|e| ("gen1.io", e.to_string()))? != bridge_digest
    {
        return Err((
            "gen1.identity",
            "input or admitted tool changed during compilation".into(),
        ));
    }
    let report = std::fs::read_to_string(&output).map_err(|error| {
        let stdout = run.stdout_lossy().unwrap_or_default();
        let stderr = run.stderr_lossy().unwrap_or_default();
        let kind = match (error.kind(), stdout.trim()) {
            (std::io::ErrorKind::NotFound, "trap:Budget") => "gen1.resource",
            (std::io::ErrorKind::NotFound, _) => "gen1.compile",
            _ => "gen1.io",
        };
        (
            kind,
            format!(
                "read compile report: {error}; stdout={:?}; stderr={:?}",
                stdout.trim(),
                stderr.trim()
            ),
        )
    })?;
    let abc = match std::fs::read(&abc_path) {
        Ok(bytes) => Some(bytes),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(("gen1.io", e.to_string())),
    };
    if cycle.start.is_some() {
        cycle.report = Some(report.trim_end().chars().take(256).collect());
        cycle.abc = abc.as_ref().map(Vec::len);
        // PLAN-1483. admit_consumer already checked the external exp1 pin.
        // Only return small, complete compiler products to the nonce-bound
        // snapshot reader. No change to ordinary timing or worker responses.
        if snapshot_key.is_some()
            && std::env::var("ACE_GEN1_CYCLE_SNAPSHOT").as_deref() == Ok("1")
            && project.is_none()
            && foreign.is_none()
            && admitted_bytes <= 256
            && report.len() <= 256
            && abc.as_ref().is_none_or(|b| b.len() <= 4096)
        {
            cycle.snapshot = Some(json!({
                "report": report, "abc": abc,
                "source_blake3": source_digest.to_string(),
                "compiler_blake3": compiler_digest.to_string(),
                "bridge_blake3": bridge_digest.to_string(),
                "preparation_key": snapshot_key,
            }));
        }
    }
    let Some(abc) = abc else {
        return Ok(Chain::Refused(report.trim_end().to_string()));
    };

    // 2. Bridge exchange — the 1051 machine-backend service.
    let decoded = ace_av_core::abc::decode_abc(&abc).map_err(|e| ("gen1.abc", format!("{e:?}")))?;
    let channel_kind = entry_channel(&decoded.module);
    let module = &decoded.module;
    let entry_is_bool = module
        .funcs
        .get(module.entry as usize)
        .and_then(|f| module.sig_of(f.sig))
        .and_then(|sig| module.types.get(sig.result as usize))
        .is_some_and(|ty| matches!(ty, ace_av_core::mir::MirType::Bool));
    let (wire_globals, initializers) = admit_cells(module, &globals_path)?;
    // PLAN-1142 T-04: the cells are known here (the bridge binds them after
    // routing); a non-scalar cell takes the collections lane.
    let (expected_schema, mode) = ace_aac_gen1_conformance::native_bridge_route_module_with_cells(
        module,
        &wire_globals
            .iter()
            .map(|global| global.ty)
            .collect::<Vec<_>>(),
    )
    .ok_or_else(|| {
        (
            "gen1.abc",
            format!("unsupported ABC family: {}", module.profile),
        )
    })?;
    let lang_nonce = if SPARK {
        use std::hash::{BuildHasher, RandomState};
        RandomState::new().hash_one(source_digest.as_bytes()) | 1
    } else if matches!(
        mode,
        ace_aac_bridge::Mode::NativeCollections | ace_aac_bridge::Mode::NativeHostedCollections
    ) {
        u64::from_le_bytes(
            source_digest.as_bytes()[..8]
                .try_into()
                .expect("8-byte nonce prefix"),
        ) | 1
    } else {
        0
    };
    #[cfg(not(any(
        windows,
        all(target_os = "linux", target_arch = "aarch64", target_env = "gnu")
    )))]
    let (foreign_cfg_info, foreign_hash_opt, foreign_archive_blake3) =
        (None::<(PathBuf, [u8; 32])>, None, None::<String>);
    #[cfg(any(
        windows,
        all(target_os = "linux", target_arch = "aarch64", target_env = "gnu")
    ))]
    let (foreign_cfg_info, foreign_hash_opt, foreign_archive_blake3) =
        if let Some(ref art) = foreign_art {
            let (canonical_lib, library_hash_obj) =
                if let Some((ref path, hash)) = spark_verified_archive {
                    (path.clone(), hash)
                } else {
                    #[cfg(windows)]
                    let library_source = &art.runtime_dll;
                    #[cfg(all(target_os = "linux", target_arch = "aarch64", target_env = "gnu"))]
                    let library_source = &art.import_lib;
                    let canonical = library_source.canonicalize().map_err(|e| {
                        (
                            "gen1.foreign",
                            format!("canonicalize provider library: {e}"),
                        )
                    })?;
                    let bytes = std::fs::read(&canonical)
                        .map_err(|e| ("gen1.foreign", format!("read provider library: {e}")))?;
                    (canonical, blake3::hash(&bytes))
                };
            let library_hash: [u8; 32] = *library_hash_obj.as_bytes();
            let manifest = art.admitted.manifest().clone();
            let contract_digest = manifest
                .contract_digest()
                .map_err(|e| ("gen1.foreign", format!("contract digest: {e}")))?;
            let exports = manifest
                .declarations
                .iter()
                .flat_map(|d| std::iter::once(d.symbol.clone()).chain(d.context_symbol.clone()))
                .collect::<std::collections::BTreeSet<_>>();
            let cfg = ace_aac_bridge::ForeignConfig {
                library: canonical_lib,
                library_hash,
                contract_digest,
                provider_digest: art.admitted.provider_digest().to_string(),
                exports,
                manifest,
            };
            let cfg_path = work.join("foreign-config.json");
            let cfg_bytes = serde_json::to_vec(&cfg)
                .map_err(|e| ("gen1.foreign", format!("serialize foreign config: {e}")))?;
            let cfg_hash: [u8; 32] = *blake3::hash(&cfg_bytes).as_bytes();
            std::fs::write(&cfg_path, &cfg_bytes).map_err(|e| ("gen1.io", e.to_string()))?;
            (
                Some((cfg_path, cfg_hash)),
                Some(cfg_hash),
                Some(library_hash_obj.to_hex().to_string()),
            )
        } else {
            (None, None, None)
        };
    let request = ace_aac_bridge::Request {
        id: source_digest.as_bytes()[..16]
            .try_into()
            .expect("16-byte request id"),
        mode,
        domains: if SPARK {
            ace_aac_bridge::Domains::spark(mode)
                .ok_or_else(|| ("gen1.bridge", format!("unsupported Spark service {mode:?}")))?
        } else {
            ace_aac_bridge::Domains::windows(mode)
        },
        inputs: ace_aac_bridge::InputIdentity {
            source: *source_digest.as_bytes(),
            grammar: bundled_input(compiler_source, "aac Gen1 bundled grammar v1"),
            passes: *compiler_digest.as_bytes(),
            stdlib: bundled_input(compiler_source, "aac Gen1 bundled stdlib v1"),
            dependencies: *bridge_digest.as_bytes(),
        },
        owner: if module.owner.module.is_empty() {
            "aac1053.gen1.worker".to_string()
        } else {
            module.owner.module.clone()
        },
        mir_schema: expected_schema.to_string(),
        options: ace_aac_bridge::Options {
            remaining_ms: budget_ms,
            // An explicit request only: the entry wrapper then turns the
            // runtime's observation channel on before the entry runs.
            observe_lifecycle: observe.includes(Face::Lifecycle),
            lang_nonce,
        },
        capabilities: module.capabilities.clone(),
        external_provider: foreign_hash_opt,
        globals: wire_globals,
        initializers,
    };
    let mut bridge =
        ace_aac_bridge::Client::new(&bridge_exe).map_err(|e| ("gen1.bridge", e.to_string()))?;
    if let Some((ref cfg_path, cfg_hash)) = foreign_cfg_info {
        bridge = bridge
            .with_foreign_provider(cfg_path, cfg_hash)
            .map_err(|e| ("gen1.bridge", e.to_string()))?;
    }
    let bridge_start = cycle.timer();
    let (response, bytes) = bridge
        .run(&request, &abc)
        .map_err(|e| ("gen1.bridge", e.to_string()))?;
    cycle.bridge = elapsed_ns(bridge_start);
    cycle.objects = Some(bytes.len());
    let ace_aac_bridge::Outcome::Objects {
        units,
        wrapper,
        runtime,
        ..
    } = response.outcome
    else {
        return Err((
            "gen1.bridge",
            format!("not an object bundle: {:?}", response.outcome),
        ));
    };
    if SPARK
        && (!matches!(
            runtime,
            ace_aac_bridge::NativeRuntime::None
                | ace_aac_bridge::NativeRuntime::Text
                | ace_aac_bridge::NativeRuntime::Collections
        ) || wrapper.symbol != "ac_start")
    {
        return Err((
            "gen1.bridge",
            "expected a freestanding scalar, text, or collections entry".into(),
        ));
    }
    let mut remaining = bytes.as_slice();
    let mut objects = Vec::new();
    for object in units {
        let Some((unit, rest)) = remaining.split_at_checked(object.len as usize) else {
            return Err(("gen1.bridge", "truncated object bundle".into()));
        };
        objects.push(ace_native::link_driver::ObjectInput {
            name: object.symbol,
            bytes: unit.to_vec(),
        });
        remaining = rest;
    }

    // 3. Link the bridge response. 4. Execute the linked image.
    // The Win64 scalar ABI has no lifecycle runtime, but float remainder
    // lowers to fmod/fmodf. Resolve them from our static support archive
    // without changing the entry ABI or the scalar-trap observation path.
    let scalar_math = if cfg!(all(windows, target_arch = "x86_64"))
        && runtime == ace_aac_bridge::NativeRuntime::None
        && ace_aac_gen1_conformance::scalar_trap::needs_float_remainder(module)
    {
        let support = ace_aac_gen1_conformance::scalar_trap::prepared_runtime(prep)
            .map_err(|detail| ("gen1.link", detail))?
            .ok_or((
                "gen1.link",
                "missing scalar math runtime manifest".to_owned(),
            ))?;
        Some(support)
    } else {
        None
    };
    let base_libraries = if let Some((path, _)) = &scalar_math {
        vec![path.clone()]
    } else {
        ace_aac_gen1_conformance::native_runtime_libraries(runtime)
            .map_err(|detail| ("gen1.link", detail))?
    };
    #[cfg(any(
        windows,
        all(target_os = "linux", target_arch = "aarch64", target_env = "gnu")
    ))]
    let libraries = base_libraries
        .iter()
        .cloned()
        .chain(foreign_art.as_ref().map(|art| art.import_lib.clone()))
        .collect::<Vec<_>>();
    #[cfg(not(any(
        windows,
        all(target_os = "linux", target_arch = "aarch64", target_env = "gnu")
    )))]
    let libraries = base_libraries.clone();
    let mut library_digests = if let Some((_, digest)) = &scalar_math {
        vec![*digest]
    } else {
        base_libraries
            .iter()
            .map(|path| file_digest(path))
            .collect::<std::io::Result<Vec<_>>>()
            .map_err(|error| ("gen1.link", format!("read runtime library: {error}")))?
    };
    if let Some((_, hash)) = spark_verified_archive {
        library_digests.push(hash);
    } else if libraries.len() > base_libraries.len() {
        for path in &libraries[base_libraries.len()..] {
            library_digests.push(
                file_digest(path)
                    .map_err(|error| ("gen1.link", format!("read runtime library: {error}")))?,
            );
        }
    }
    let link_start = cycle.timer();
    #[cfg(all(target_os = "linux", target_arch = "aarch64", target_env = "gnu"))]
    let image = if let Some(ref art) = foreign_art {
        let text_archive = base_libraries.first().map(PathBuf::as_path);
        ace_native::link_driver::link_aarch64_elf_with_foreign(
            &objects,
            remaining,
            &work.join("link"),
            text_archive,
            std::slice::from_ref(&art.import_lib),
        )
    } else if let Some(runtime_lib) = base_libraries.first() {
        let link_dir = work.join("link");
        let elf_out = link_dir.join("program.elf");
        ace_native::link_driver::link_aarch64_hosted_elf(
            &objects,
            remaining,
            &link_dir,
            runtime_lib,
            &elf_out,
        )
    } else {
        ace_native::link_driver::link_aarch64_elf(&objects, remaining, &work.join("link"))
    }
    .map_err(|e| ("gen1.link", format!("{e:?}")))?;
    #[cfg(not(all(target_os = "linux", target_arch = "aarch64", target_env = "gnu")))]
    let image = ace_native::link_driver::link_only(
        &objects,
        remaining,
        &wrapper.symbol,
        &work.join("link"),
        &libraries,
        "aac1053-gen1worker",
    )
    .map_err(|e| ("gen1.link", format!("{e:?}")))?;
    cycle.link = elapsed_ns(link_start);
    if cycle.start.is_some() {
        cycle.elf = std::fs::metadata(&image.exe_path).ok().map(|m| m.len());
    }
    for (library, expected) in libraries.iter().zip(&library_digests) {
        if file_digest(library).map_err(|e| ("gen1.link", e.to_string()))? != *expected {
            return Err((
                "gen1.identity",
                "runtime library changed during linking".into(),
            ));
        }
    }
    let image_digest = file_digest(&image.exe_path).map_err(|e| ("gen1.link", e.to_string()))?;
    let link_receipt =
        file_digest(&image.receipt_path).map_err(|e| ("gen1.link", e.to_string()))?;
    #[cfg(windows)]
    if let Some(ref art) = foreign_art {
        if let Some(pe_dir) = image.exe_path.parent() {
            let staged_dll = pe_dir.join(&art.runtime_dll_name);
            std::fs::copy(&art.runtime_dll, &staged_dll)
                .map_err(|e| ("gen1.link", format!("stage provider dll: {e}")))?;
        }
    }
    #[cfg(all(target_os = "linux", target_arch = "aarch64", target_env = "gnu"))]
    let sealed = ace_native::linux_exec::open_aarch64_elf(&image)
        .map_err(|e| ("gen1.identity", format!("{e:?}")))?;
    #[cfg(all(target_os = "linux", target_arch = "aarch64", target_env = "gnu"))]
    let executable = {
        use std::os::fd::AsRawFd;
        PathBuf::from(format!("/proc/self/fd/{}", sealed.as_raw_fd()))
    };
    #[cfg(not(all(target_os = "linux", target_arch = "aarch64", target_env = "gnu")))]
    let executable = image.exe_path.clone();
    let mut spec = auto_tool_execution::ExecutionSpec::new([executable.into_os_string()]);
    spec.tree_scope = TreeScope::ProcessTree;
    // Only the collections runtime's entry wrapper carries the PLAN-919
    // observation switch; a program on the scalar lane has nothing to observe.
    let lifecycle_requested = observe.includes(Face::Lifecycle);
    let lifecycle = lifecycle_requested && runtime != ace_aac_bridge::NativeRuntime::None;
    // Keep runtime accounting telemetry out of the program's console bytes,
    // unless the lifecycle face was requested: the PLAN-919 decoder needs the
    // resource summary those diagnostics carry.
    if !lifecycle {
        spec.env
            .push(("ACE_NATIVE_RESOURCE_DIAGNOSTICS".into(), "0".into()));
    }
    let run_start = cycle.timer();
    let result = auto_tool_execution::run_bounded(
        &spec,
        &auto_tool_execution::BoundedPolicy {
            exec_deadline: std::time::Duration::from_millis(u64::from(budget_ms)),
            cleanup_deadline: std::time::Duration::from_secs(1),
            stdout_cap: Some(PE_STREAM_CAP),
            stderr_cap: Some(if lifecycle {
                LIFECYCLE_STREAM_CAP
            } else {
                PE_STREAM_CAP
            }),
        },
    )
    .map_err(|e| ("gen1.run", e.to_string()))?;
    cycle.run = elapsed_ns(run_start);
    if file_digest(&image.exe_path).map_err(|e| ("gen1.run", e.to_string()))? != image_digest {
        return Err((
            "gen1.identity",
            "linked executable changed during execution".into(),
        ));
    }
    let code = match result.kind {
        ExitKind::Success => 0,
        ExitKind::Failure(code) => code,
        other => {
            return Err(("gen1.run", format!("unexpected exit kind {other:?}")));
        }
    };
    let scalar_trap = if !SPARK
        && code == 70
        && runtime == ace_aac_bridge::NativeRuntime::None
        && result.stdout.as_ref().is_some_and(Vec::is_empty)
        && result.stderr.as_ref().is_some_and(Vec::is_empty)
    {
        let owner = ace_av_core::mir::OwnerScope {
            schema: request.mir_schema.clone(),
            module: request.owner.clone(),
        };
        let remaining = std::time::Duration::from_millis(u64::from(budget_ms))
            .saturating_sub(started.elapsed());
        ace_aac_gen1_conformance::scalar_trap::observe(
            prep,
            decoded,
            &owner,
            &work.join("scalar-trap"),
            remaining,
            scalar_math.map(|(_, digest)| digest),
        )
    } else {
        Ok(None)
    };
    let scalar_trap = scalar_trap.map_err(|detail| ("gen1.scalar-trap", detail))?;
    let stdout = result
        .stdout
        .ok_or(("gen1.run", "native stdout was not captured".into()))?;
    let raw_stderr = result
        .stderr
        .ok_or(("gen1.run", "native stderr was not captured".into()))?;
    // Preserve the raw nonce-bearing transport before normal M8 decoding.
    #[cfg(all(target_os = "linux", target_arch = "aarch64", target_env = "gnu"))]
    if let Some(snapshot) = cycle.snapshot.as_mut() {
        let nonce = format!("{lang_nonce:016x}");
        let prefix = format!("MN-LANG-EXIT {nonce} ");
        let has_nonce = |data: &[u8]| data.windows(prefix.len()).any(|w| w == prefix.as_bytes());
        let receipt = std::fs::read_to_string(&image.receipt_path).ok();
        let linked = receipt.is_some_and(|text| {
            // The link driver records the wrapper first, then all bridge units.
            let inputs = std::iter::once(("ac_start", remaining))
                .chain(
                    objects
                        .iter()
                        .map(|obj| (obj.name.as_str(), obj.bytes.as_slice())),
                )
                .map(|(name, data)| format!("input {name:?} blake3={}", blake3::hash(data)));
            blake3::hash(text.as_bytes()) == link_receipt
                && text.lines().filter(|l| l.starts_with("input ")).eq(inputs)
                && text
                    .trim_end()
                    .ends_with(&format!(" image blake3={image_digest}"))
                && image.arm_digest() == Some(image_digest)
        });
        let nonce_in_elf = std::fs::read(&image.exe_path)
            .is_ok_and(|elf| blake3::hash(&elf) == image_digest && has_nonce(&elf));
        snapshot["native"] = json!({
            "lang_nonce": nonce, "status": code, "stdout_empty": stdout.is_empty(),
            "transport": (raw_stderr.len() <= 128).then(|| std::str::from_utf8(&raw_stderr).ok()),
            "cleanup_deadline_used": result.cleanup_elapsed.is_some(),
            "target": request.domains.target, "abi": request.domains.abi, "runtime": runtime,
            "abc_blake3": blake3::hash(&abc).to_string(),
            "object_bundle_blake3": blake3::hash(&bytes).to_string(),
            "executable_blake3": image_digest.to_string(),
            "link_receipt_blake3": link_receipt.to_string(),
            "linked": linked, "nonce_in_objects": has_nonce(&bytes), "nonce_in_elf": nonce_in_elf,
        });
    }
    let (code, raw_stderr, spark_scalar_trap) = if SPARK {
        decode_spark_exit(code, raw_stderr, lang_nonce, runtime)?
    } else {
        (code, raw_stderr, None)
    };
    let scalar_trap = scalar_trap.or(spark_scalar_trap);
    let (lang_diag, lang_result, stderr) = if lang_nonce != 0 {
        let diag = if let Some(msg) =
            ace_native::config::language_run_error(Some(code), &raw_stderr, lang_nonce)
        {
            Some(("lang.error".to_string(), msg))
        } else {
            ace_native::config::language_run_trap(Some(code), &raw_stderr, lang_nonce).map(
                |trap_code| {
                    let canonical = match trap_code.as_str() {
                        "mn.trap.list-index" => "av.trap.list-index",
                        "mn.trap.int-overflow" => "av.trap.int-overflow",
                        "mn.trap.div-by-zero" => "av.trap.div-by-zero",
                        "mn.trap.global-moved" => "av.trap.global-moved",
                        "mn.trap.dyn-type" => "av.trap.dyn-type",
                        other => other,
                    };
                    (
                        canonical.to_string(),
                        format!("native language runtime trap ({trap_code})"),
                    )
                },
            )
        };
        let res = if diag.is_none() {
            ace_native::config::language_run_result(Some(code), &raw_stderr, lang_nonce)
        } else {
            None
        };
        let mut clean = ace_native::config::strip_lang_transport_lines(&raw_stderr, lang_nonce);
        if diag.is_some() {
            let text = String::from_utf8_lossy(&clean);
            let mut filtered = String::new();
            for line in text.split_inclusive('\n') {
                if !line.starts_with("MN-COLL-TRAP ")
                    && !line.starts_with("MN-LANG-ERROR:")
                    && !line.starts_with("MN-LANG-EXIT ")
                {
                    filtered.push_str(line);
                }
            }
            clean = filtered.into_bytes();
        }
        (diag, res, clean)
    } else {
        (None, None, raw_stderr.clone())
    };
    let libraries = library_digests
        .iter()
        .map(|digest| digest.to_hex().to_string())
        .collect::<Vec<_>>();
    let mut evidence = json!({
        "source_blake3": source_digest.to_hex().as_str(),
        "source_files": project.map_or(1, |project| project.files.len()),
        "compiler_source_blake3": compiler_source.to_hex().as_str(),
        "compiler_blake3": compiler_digest.to_hex().as_str(),
        "bridge_blake3": bridge_digest.to_hex().as_str(),
        "preparation_mode": prep_mode,
        "compile_path": prep_compile_path,
        "codegen_backend": prep_codegen_backend,
        "abc_blake3": blake3::hash(&abc).to_hex().as_str(),
        "object_bundle_blake3": blake3::hash(&bytes).to_hex().as_str(),
        "executable_blake3": image_digest.to_hex().as_str(),
        "link_receipt_blake3": link_receipt.to_hex().as_str(),
        "runtime": runtime,
        "runtime_libraries_blake3": libraries,
    });
    if SPARK {
        evidence["target"] = json!(request.domains.target);
        evidence["abi"] = json!(request.domains.abi);
        if let Some(spec) = foreign {
            evidence["foreign_provider"] = json!(spec.provider);
        }
        if let Some(ref hash_hex) = foreign_archive_blake3 {
            evidence["foreign_archive_blake3"] = json!(hash_hex);
        }
    }
    if let Some((ref d_code, ref d_msg)) = lang_diag {
        evidence["lang_diagnostic"] = json!({ "code": d_code, "message": d_msg });
    }
    if let Some(observation) = scalar_trap {
        evidence["scalar_trap"] = observation;
    }
    if lifecycle {
        // The whole event stream or nothing: the decoder refuses a truncated
        // or over-cap stderr and a missing end marker.
        let observation = ace_native::collections_observe::decode(Some(code), &raw_stderr)
            .map_err(|error| ("gen1.lifecycle", format!("{error:?}")))?;
        evidence["lifecycle"] = lifecycle_json(&observation);
    } else if lifecycle_requested {
        evidence["lifecycle"] = json!({
            "observable": false,
            "events": [],
            "reason": "this program runs on the scalar lane, whose entry wrapper has no PLAN-919 observation switch; module cells carried by the collections runtime are observable",
        });
    }
    let observations = collect_observations(
        observe,
        channel_kind,
        code,
        entry_is_bool,
        lang_diag.is_some(),
        lang_result
            .as_ref()
            .map(|(ch, txt)| (ch.as_str(), txt.as_str())),
    );
    Ok(Chain::Ran {
        code,
        stdout,
        stderr,
        evidence,
        observations,
    })
}

/// The decoded PLAN-919 observation of one real PE run, as plain data.
fn lifecycle_json(observation: &ace_native::collections_observe::Observation) -> serde_json::Value {
    use ace_native::collections_observe::Outcome;
    let outcome = match observation.outcome {
        Outcome::Return(code) => json!({ "return": code }),
        Outcome::Trap(code) => json!({ "trap": code }),
    };
    let counts = |rows: &std::collections::BTreeMap<String, u64>| {
        json!(rows
            .iter()
            .map(|(k, v)| (k.clone(), *v))
            .collect::<std::collections::BTreeMap<_, _>>())
    };
    json!({
        "observable": true,
        "outcome": outcome,
        "resources": counts(&observation.resources),
        "text": counts(&observation.text),
        "events": observation.events.iter().map(|event| {
            json!({
                "seq": event.seq,
                "act": event.act,
                "kind": event.kind,
                "id": event.id,
                "key": event.key,
                "via": event.via,
                "frame": event.frame,
                "slot": event.slot,
                "bytes": event.bytes,
            })
        }).collect::<Vec<_>>(),
    })
}

/// Build the requested observation faces from REAL chain products. A face is
/// either observed (channel: the decoded entry signature plus the real PE
/// exit code) or explicitly unobservable with the producer boundary named —
/// never a fabricated value.
fn collect_observations(
    observe: &Observe,
    kind: ChannelKind,
    code: i32,
    entry_is_bool: bool,
    has_lang_diag: bool,
    lang_result: Option<(&str, &str)>,
) -> Observations {
    let channel = observe.includes(Face::Channel).then(|| {
        if let Some((ch, _)) = lang_result {
            (
                "channel",
                json!({
                    "kind": ch,
                    "observable": true,
                    "payload": serde_json::Value::Null,
                    "detail": "the entry result was carried on the authenticated native language result channel",
                }),
            )
        } else {
            (
                "channel",
                json!({
                    "kind": kind.as_str(),
                    "observable": kind.observable(),
                    "payload": if kind == ChannelKind::Value {
                        json!(code)
                    } else {
                        serde_json::Value::Null
                    },
                    "detail": kind.detail(),
                }),
            )
        }
    });
    let result = observe.includes(Face::Result).then(|| {
        if let Some((_, text)) = lang_result {
            (
                "result",
                json!({
                    "observable": true,
                    "text": text,
                    "reason": "",
                }),
            )
        } else if kind == ChannelKind::Value && !has_lang_diag {
            let text = if entry_is_bool {
                if code != 0 {
                    "true".to_string()
                } else {
                    "false".to_string()
                }
            } else {
                code.to_string()
            };
            (
                "result",
                json!({
                    "observable": true,
                    "text": text,
                    "reason": "",
                }),
            )
        } else {
            (
                "result",
                json!({
                    "observable": false,
                    "text": serde_json::Value::Null,
                    "reason": "the native program lane carries only the int exit code; the entry's value form is reported on `channel`, never as invented text",
                }),
            )
        }
    });
    let artifacts = observe.includes(Face::Artifacts).then(|| {
        (
            "artifacts",
            json!({
                "observable": false,
                "entries": [],
                "reason": "the linked executable and link receipt are identified in evidence",
            }),
        )
    });
    let trace = observe.includes(Face::Trace).then(|| {
        (
            "trace",
            json!({
                "observable": false,
                "events": [],
                "reason": "the AAC Gen1 program lane has no mark-trace producer",
            }),
        )
    });
    let nodes = observe.includes(Face::Nodes).then(|| {
        (
            "nodes",
            json!({
                "observable": false,
                "entries": [],
                "reason": "the AAC profile carries no AGE node domain, so no node CPU observation exists",
            }),
        )
    });
    [channel, result, artifacts, trace, nodes]
}

#[cfg(all(target_os = "linux", target_arch = "aarch64", target_env = "gnu"))]
fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}

#[cfg(all(target_os = "linux", target_arch = "aarch64", target_env = "gnu"))]
fn verify_spark_foreign_provider(
    spec: &ace_av::foreign_source::ForeignSpec,
    art: &ace_av::foreign_source::NativeProviderArtifacts,
    authority_blake3: &str,
) -> Result<(PathBuf, blake3::Hash), (&'static str, String)> {
    let canonical_lib = art.import_lib.canonicalize().map_err(|e| {
        (
            "gen1.foreign",
            format!("foreign.archive-path: {}: {e}", art.import_lib.display()),
        )
    })?;
    let archive_bytes = std::fs::read(&canonical_lib).map_err(|e| {
        (
            "gen1.foreign",
            format!("foreign.archive-read: {}: {e}", canonical_lib.display()),
        )
    })?;
    ace_native::mn_target::TargetDesc::LINUX_AARCH64
        .check_runtime_archive_bytes(&canonical_lib, &archive_bytes)
        .map_err(|e| {
            (
                "gen1.foreign",
                format!("foreign.archive-machine: {}", e.message()),
            )
        })?;
    let archive_blake3 = blake3::hash(&archive_bytes);

    let Some(approval_os) = std::env::var_os("ACE_GEN1_FOREIGN_APPROVAL") else {
        return Ok((canonical_lib, archive_blake3));
    };
    let approval_path = PathBuf::from(approval_os);
    if !approval_path.is_absolute() {
        return Err((
            "gen1.foreign",
            "approval.path: ACE_GEN1_FOREIGN_APPROVAL must be an absolute path".into(),
        ));
    }
    let approval_canon = approval_path.canonicalize().map_err(|e| {
        (
            "gen1.foreign",
            format!("approval.missing: {}: {e}", approval_path.display()),
        )
    })?;
    let artifact_root_canon = Path::new(&spec.artifact_root).canonicalize().map_err(|e| {
        (
            "gen1.foreign",
            format!("approval.root: {}: {e}", spec.artifact_root),
        )
    })?;
    if approval_canon.starts_with(&artifact_root_canon)
        || artifact_root_canon.parent().is_some_and(|parent| {
            approval_canon.starts_with(parent) && parent.join(&spec.provider) == artifact_root_canon
        })
    {
        return Err((
            "gen1.foreign",
            format!(
                "approval.self-certifying: approval {} must live outside provider root {}",
                approval_canon.display(),
                artifact_root_canon.display()
            ),
        ));
    }
    let approval_bytes = std::fs::read(&approval_canon).map_err(|e| {
        (
            "gen1.foreign",
            format!("approval.read: {}: {e}", approval_canon.display()),
        )
    })?;
    let doc: serde_json::Value = serde_json::from_slice(&approval_bytes)
        .map_err(|e| ("gen1.foreign", format!("approval.json: {e}")))?;
    if doc.get("schema").and_then(|v| v.as_str()) != Some("m6.foreign-approval/1") {
        return Err((
            "gen1.foreign",
            "approval.schema: expected m6.foreign-approval/1".into(),
        ));
    }
    if doc.get("target").and_then(|v| v.as_str()) != Some("aarch64-unknown-linux-gnu") {
        return Err((
            "gen1.foreign",
            "approval.target: expected aarch64-unknown-linux-gnu".into(),
        ));
    }
    if doc.get("abi").and_then(|v| v.as_str()) != Some("aapcs64-linux-gnu") {
        return Err((
            "gen1.foreign",
            "approval.abi: expected aapcs64-linux-gnu".into(),
        ));
    }
    let entry = doc
        .get("providers")
        .and_then(|p| p.get(&spec.provider))
        .ok_or_else(|| {
            (
                "gen1.foreign",
                format!("approval.provider-missing: {}", spec.provider),
            )
        })?;
    if entry.get("kind").and_then(|v| v.as_str()) != Some(spec.kind.as_str())
        || entry.get("provider").and_then(|v| v.as_str()) != Some(spec.provider.as_str())
        || entry.get("target").and_then(|v| v.as_str()) != Some("aarch64-unknown-linux-gnu")
        || entry.get("abi").and_then(|v| v.as_str()) != Some("aapcs64-linux-gnu")
    {
        return Err((
            "gen1.foreign",
            format!(
                "approval.entry-mismatch: provider {} metadata mismatch",
                spec.provider
            ),
        ));
    }
    let descriptor_path = artifact_root_canon.join(format!("{}.descriptor.json", spec.provider));
    let descriptor_bytes = std::fs::read(&descriptor_path).map_err(|e| {
        (
            "gen1.foreign",
            format!(
                "approval.descriptor-read: {}: {e}",
                descriptor_path.display()
            ),
        )
    })?;
    let expected_desc = entry
        .get("descriptor_sha256")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    if sha256_hex(&descriptor_bytes) != expected_desc {
        return Err((
            "gen1.foreign",
            format!(
                "approval.descriptor-mismatch: {} descriptor differs from host approval",
                spec.provider
            ),
        ));
    }
    let expected_archive = entry
        .get("static_archive_sha256")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    if sha256_hex(&archive_bytes) != expected_archive {
        return Err((
            "gen1.foreign",
            format!(
                "approval.archive-mismatch: {} static archive differs from host approval",
                spec.provider
            ),
        ));
    }
    let expected_auth = entry
        .get("decls_blake3")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    if authority_blake3 != expected_auth {
        return Err((
            "gen1.foreign",
            format!(
                "approval.authority-mismatch: {} declaration authority differs from host approval",
                spec.provider
            ),
        ));
    }
    Ok((canonical_lib, archive_blake3))
}

/// PLAN-1501: Pure-Auto `std.json` / `std.csv` stdlib grafting for `gen1-worker`,
/// mirroring `crates/core/src/source/adapter.rs` without ever mutating the original
/// source file or project root (preserving `read_source_identity()`).
mod stdlib_graft {
    use super::ProjectInput;
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};

    const STDLIB_CSV_AT: &str = include_str!("../../../../stdlib/ace/std/csv.at");
    const STDLIB_JSON_AT: &str = include_str!("../../../../stdlib/ace/std/json.at");
    const STDLIB_JSON_AUTO_AT: &str = include_str!("../../../../stdlib/ace/std/json_auto.at");

    const AUTO_JSON_NAMES: &[&str] = &[
        "JsonValue",
        "JsonEncodable",
        "parse",
        "parse_strict",
        "is_valid",
        "minify",
        "prettify",
        "encode",
        "encode_pretty",
    ];
    const AUTO_CSV_NAMES: &[&str] = &[
        "csv_parse",
        "csv_parse_with_delimiter",
        "csv_encode",
        "csv_encode_with_delimiter",
        "csv_parse_rows",
        "csv_encode_rows",
    ];
    const JSON_FORWARDERS: &[(&str, &str)] = &[
        (
            "parse",
            "fn parse(s str) ?JsonValue { return __std_json_parse(s) }",
        ),
        (
            "parse_strict",
            "fn parse_strict(s str) JsonValue { return __std_json_parse_strict(s) }",
        ),
        (
            "is_valid",
            "fn is_valid(s str) bool { return __std_json_is_valid(s) }",
        ),
        (
            "minify",
            "fn minify(s str) Str { return __std_json_minify(s) }",
        ),
        (
            "prettify",
            "fn prettify(s str) Str { return __std_json_prettify(s) }",
        ),
    ];
    const CSV_FORWARDERS: &[(&str, &str)] = &[
        (
            "csv_parse",
            "fn csv_parse(text str) Str { return __std_csv_csv_parse(text) }",
        ),
        (
            "csv_parse_with_delimiter",
            "fn csv_parse_with_delimiter(text str, delim str) Str { return __std_csv_csv_parse_with_delimiter(text, delim) }",
        ),
        (
            "csv_encode",
            "fn csv_encode(data str) Str { return __std_csv_csv_encode(data) }",
        ),
        (
            "csv_encode_with_delimiter",
            "fn csv_encode_with_delimiter(data str, delim str) Str { return __std_csv_csv_encode_with_delimiter(data, delim) }",
        ),
        (
            "csv_parse_rows",
            "fn csv_parse_rows(text str, delim str = \",\") List<List<Str>> { return __std_csv_csv_parse_rows(text, delim) }",
        ),
        (
            "csv_encode_rows",
            "fn csv_encode_rows(rows List<List<Str>>, delim str = \",\") Str { return __std_csv_csv_encode_rows(rows, delim) }",
        ),
    ];

    pub(super) struct PreparedInputs {
        pub(super) single_file: Option<PathBuf>,
        pub(super) project: Option<(PathBuf, String)>,
        pub(super) admitted_bytes: u64,
    }

    pub(super) fn prepare_compile_inputs(
        work: &Path,
        source: &Path,
        project: Option<&ProjectInput>,
    ) -> Result<PreparedInputs, (&'static str, String)> {
        if let Some(proj) = project {
            return prepare_project(work, proj);
        }
        let orig_bytes = std::fs::metadata(source)
            .map_err(|e| ("gen1.io", e.to_string()))?
            .len();
        let Ok(src) = std::fs::read_to_string(source) else {
            return Ok(PreparedInputs {
                single_file: Some(source.to_path_buf()),
                project: None,
                admitted_bytes: orig_bytes,
            });
        };
        let (refs, declared, top_declared) = scan_names(&src);
        let needs_json = refs
            .iter()
            .any(|n| !declared.contains(n) && AUTO_JSON_NAMES.contains(&n.as_str()));
        let needs_csv = refs
            .iter()
            .any(|n| !declared.contains(n) && AUTO_CSV_NAMES.contains(&n.as_str()));
        if !needs_json && !needs_csv {
            return Ok(PreparedInputs {
                single_file: Some(source.to_path_buf()),
                project: None,
                admitted_bytes: orig_bytes,
            });
        }
        let mut combined = if needs_json {
            let s1 = synthesize_json_encodable(&src, false);
            let s2 = rewrite_encode_calls(
                &s1,
                !top_declared.contains("encode"),
                !top_declared.contains("encode_pretty"),
            );
            rewrite_json_opt_patterns(&s2)
        } else {
            src
        };
        if needs_json {
            let record_taken = top_declared.contains("JsonValue");
            let mut body = mangle_stdlib(
                &patch_json_for_aac(&format!("{STDLIB_JSON_AT}\n{STDLIB_JSON_AUTO_AT}")),
                "__std_json_",
                false,
            );
            for (name, fwd) in JSON_FORWARDERS {
                if !top_declared.contains(*name) {
                    body.push('\n');
                    body.push_str(fwd);
                }
            }
            if combined.contains("__std_json_none_str()") {
                body.push_str(
                    "\nfn __std_json_none_str() ?Str {\n    let r ?Str = None\n    return r\n}\n",
                );
            }
            if record_taken {
                body = rename_ident(&body, "JsonValue", "__std_json_JsonValue");
            }
            body = compact_and_prune_stdlib(&body, &combined);
            combined.push('\n');
            combined.push_str(&body);
        }
        if needs_csv {
            let mut body = mangle_stdlib(STDLIB_CSV_AT, "__std_csv_", false);
            for (name, fwd) in CSV_FORWARDERS {
                if !top_declared.contains(*name) {
                    body.push('\n');
                    body.push_str(fwd);
                }
            }
            body = compact_and_prune_stdlib(&body, &combined);
            combined.push('\n');
            combined.push_str(&body);
        }
        let grafted = work.join("grafted.at");
        std::fs::write(&grafted, &combined).map_err(|e| ("gen1.io", e.to_string()))?;
        Ok(PreparedInputs {
            single_file: Some(grafted),
            project: None,
            admitted_bytes: combined.len() as u64,
        })
    }

    fn prepare_project(
        work: &Path,
        proj: &ProjectInput,
    ) -> Result<PreparedInputs, (&'static str, String)> {
        let mut needs_json = false;
        let mut needs_csv = false;
        let mut texts = Vec::with_capacity(proj.files.len());
        for rel in &proj.files {
            let txt = std::fs::read_to_string(proj.root.join(rel))
                .map_err(|e| ("gen1.io", e.to_string()))?;
            if txt.contains("use std.json") || txt.contains("as JsonEncodable") {
                needs_json = true;
            }
            if txt.contains("use std.csv") || txt.contains("use std.encoding.csv") {
                needs_csv = true;
            }
            texts.push((rel.clone(), txt));
        }
        if !needs_json && !needs_csv {
            return Ok(PreparedInputs {
                single_file: None,
                project: Some((proj.root.clone(), proj.inventory())),
                admitted_bytes: proj.bytes(),
            });
        }
        let staged = work.join("grafted-proj");
        let std_dir = staged.join("std");
        std::fs::create_dir_all(&std_dir).map_err(|e| ("gen1.io", e.to_string()))?;
        let mut total_bytes = 0u64;
        let mut inv_lines: Vec<String> = Vec::new();
        let mut project_root_src = String::new();
        for (rel, mut txt) in texts {
            txt = txt.replace("use std.encoding.csv.", "use std.csv.");
            txt = txt.replace("use std.encoding.csv:", "use std.csv:");
            if needs_json && txt.contains("as JsonEncodable") {
                txt = synthesize_json_encodable(&txt, true);
            }
            if needs_json && (txt.contains("encode(") || txt.contains("encode_pretty(")) {
                txt = rewrite_encode_calls(&txt, true, true);
                txt = txt
                    .replace("use std.json: encode, ", "use std.json: ")
                    .replace("use std.json: encode_pretty, ", "use std.json: ")
                    .replace(", encode_pretty", "")
                    .replace(", encode", "");
                if txt.contains("__json_reserialize(")
                    && !txt.contains("use std.json.__json_reserialize")
                {
                    txt = format!("use std.json.__json_reserialize\n{txt}");
                }
            }
            project_root_src.push_str(&txt);
            project_root_src.push('\n');
            let dest = staged.join(&rel);
            if let Some(p) = dest.parent() {
                std::fs::create_dir_all(p).map_err(|e| ("gen1.io", e.to_string()))?;
            }
            total_bytes += txt.len() as u64;
            std::fs::write(&dest, &txt).map_err(|e| ("gen1.io", e.to_string()))?;
            inv_lines.push(rel.strip_suffix(".at").unwrap_or(&rel).to_string());
        }
        if needs_json {
            let jtxt = patch_json_for_aac(&format!("{STDLIB_JSON_AT}\n{STDLIB_JSON_AUTO_AT}"))
                .replace("\nfn __json_quote(", "\npub fn __json_quote(")
                .replace("\nfn __json_reserialize(", "\npub fn __json_reserialize(");
            let jtxt = compact_and_prune_stdlib(&jtxt, &project_root_src);
            total_bytes += jtxt.len() as u64;
            std::fs::write(std_dir.join("json.at"), &jtxt)
                .map_err(|e| ("gen1.io", e.to_string()))?;
            inv_lines.push("std/json".to_string());
        }
        if needs_csv {
            let ctxt = compact_and_prune_stdlib(STDLIB_CSV_AT, &project_root_src);
            total_bytes += ctxt.len() as u64;
            std::fs::write(std_dir.join("csv.at"), &ctxt)
                .map_err(|e| ("gen1.io", e.to_string()))?;
            inv_lines.push("std/csv".to_string());
        }
        Ok(PreparedInputs {
            single_file: None,
            project: Some((staged, inv_lines.join("\n"))),
            admitted_bytes: total_bytes,
        })
    }

    fn collect_idents(text: &str, out: &mut BTreeSet<String>) {
        let bytes = text.as_bytes();
        let mut i = 0usize;
        while i < bytes.len() {
            let b = bytes[i];
            if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
                continue;
            }
            if b == b'"' || b == b'\'' {
                let q = b;
                i += 1;
                while i < bytes.len() {
                    if bytes[i] == b'\\' {
                        i += 2;
                        continue;
                    }
                    if bytes[i] == q {
                        i += 1;
                        break;
                    }
                    i += 1;
                }
                continue;
            }
            if b.is_ascii_alphabetic() || b == b'_' {
                let start = i;
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                out.insert(text[start..i].to_owned());
                continue;
            }
            i += 1;
        }
    }

    fn brace_delta(line: &str) -> isize {
        let bytes = line.as_bytes();
        let mut i = 0usize;
        let mut delta = 0isize;
        while i < bytes.len() {
            let b = bytes[i];
            if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
                break;
            }
            if b == b'"' || b == b'\'' {
                let q = b;
                i += 1;
                while i < bytes.len() {
                    if bytes[i] == b'\\' {
                        i += 2;
                        continue;
                    }
                    if bytes[i] == q {
                        i += 1;
                        break;
                    }
                    i += 1;
                }
                continue;
            }
            if b == b'{' {
                delta += 1;
            } else if b == b'}' {
                delta -= 1;
            }
            i += 1;
        }
        delta
    }

    /// Semantics-preserving compaction + dead-function/dead-method pruning on
    /// the grafted stdlib appendix (never touches user source). Strips
    /// comment-only lines and leading indentation, keeps all struct/type fields
    /// intact (preserving layout), and drops unreachable top-level stdlib helper
    /// functions and unreachable `type` methods via identifier BFS from
    /// `root_src`.
    fn compact_and_prune_stdlib(stdlib_src: &str, root_src: &str) -> String {
        enum Item {
            Fixed(String),
            Spec {
                name: String,
                body: String,
            },
            Fn {
                name: String,
                body: String,
            },
            TypeBlock {
                header: String,
                fields: Vec<String>,
                methods: Vec<(String, String)>,
            },
        }

        let mut items: Vec<Item> = Vec::new();
        let mut raw_blocks: Vec<Vec<String>> = Vec::new();
        let mut cur: Vec<String> = Vec::new();
        let mut depth: isize = 0;
        let mut seen_brace = false;

        for raw_line in stdlib_src.lines() {
            let trimmed = raw_line.trim();
            if trimmed.is_empty() || trimmed.starts_with("//") {
                continue;
            }
            if depth == 0 && (!seen_brace || !cur.is_empty()) {
                let starts_item = trimmed.starts_with("fn ")
                    || trimmed.starts_with("pub fn ")
                    || trimmed.starts_with("type ")
                    || trimmed.starts_with("pub type ")
                    || trimmed.starts_with("enum ")
                    || trimmed.starts_with("pub enum ")
                    || trimmed.starts_with("spec ")
                    || trimmed.starts_with("pub spec ")
                    || trimmed.starts_with("use ");
                if starts_item && !cur.is_empty() {
                    raw_blocks.push(std::mem::take(&mut cur));
                    seen_brace = false;
                }
            }
            cur.push(trimmed.to_owned());
            let d = brace_delta(trimmed);
            if d > 0 {
                seen_brace = true;
            }
            depth += d;
            if depth <= 0 && (seen_brace || trimmed.starts_with("use ")) {
                depth = 0;
                seen_brace = false;
                if !cur.is_empty() {
                    raw_blocks.push(std::mem::take(&mut cur));
                }
            }
        }
        if !cur.is_empty() {
            raw_blocks.push(cur);
        }

        let mut root_idents = BTreeSet::new();
        collect_idents(root_src, &mut root_idents);
        let root_needs_encodable = root_idents.contains("JsonEncodable")
            || root_idents.contains("encode")
            || root_idents.contains("encode_pretty")
            || root_idents.contains("json_encode");

        for lines in raw_blocks {
            let first = lines[0].as_str();
            if let Some(rest) = first
                .strip_prefix("pub spec ")
                .or_else(|| first.strip_prefix("spec "))
            {
                let name = rest
                    .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                    .next()
                    .unwrap_or("")
                    .to_owned();
                items.push(Item::Spec {
                    name,
                    body: lines.join("\n") + "\n",
                });
                continue;
            }
            if let Some(rest) = first
                .strip_prefix("pub fn ")
                .or_else(|| first.strip_prefix("fn "))
            {
                if let Some(end) = rest.find(['(', '<']) {
                    let name = rest[..end].trim().to_owned();
                    let body = lines.join("\n") + "\n";
                    items.push(Item::Fn { name, body });
                    continue;
                }
            }
            if (first.starts_with("type ") || first.starts_with("pub type "))
                && first.ends_with('{')
                && lines.last().map(String::as_str) == Some("}")
            {
                let header = if !root_needs_encodable {
                    first.replace(" as JsonEncodable", "")
                } else {
                    first.to_owned()
                };
                let mut fields = Vec::new();
                let mut methods: Vec<(String, String)> = Vec::new();
                let mut m_name: Option<String> = None;
                let mut m_lines: Vec<String> = Vec::new();
                let mut m_depth: isize = 0;
                for line in &lines[1..lines.len() - 1] {
                    if m_name.is_none() {
                        if let Some(rest) = line
                            .strip_prefix("pub fn ")
                            .or_else(|| line.strip_prefix("fn "))
                        {
                            if let Some(end) = rest.find(['(', '<']) {
                                m_name = Some(rest[..end].trim().to_owned());
                                m_lines.push(line.clone());
                                m_depth = brace_delta(line);
                                if m_depth <= 0 {
                                    methods.push((
                                        m_name.take().unwrap(),
                                        std::mem::take(&mut m_lines).join("\n") + "\n",
                                    ));
                                    m_depth = 0;
                                }
                                continue;
                            }
                        }
                        fields.push(line.clone());
                    } else {
                        m_lines.push(line.clone());
                        m_depth += brace_delta(line);
                        if m_depth <= 0 {
                            methods.push((
                                m_name.take().unwrap(),
                                std::mem::take(&mut m_lines).join("\n") + "\n",
                            ));
                            m_depth = 0;
                        }
                    }
                }
                items.push(Item::TypeBlock {
                    header,
                    fields,
                    methods,
                });
                continue;
            }
            items.push(Item::Fixed(lines.join("\n") + "\n"));
        }

        let mut reachable = root_idents;
        if root_needs_encodable {
            reachable.insert("json_encode".to_owned());
        }
        let mut keep_item = vec![false; items.len()];
        let mut keep_methods: Vec<Vec<bool>> = items
            .iter()
            .map(|it| match it {
                Item::TypeBlock { methods, .. } => vec![false; methods.len()],
                _ => Vec::new(),
            })
            .collect();

        for (idx, item) in items.iter().enumerate() {
            match item {
                Item::Fixed(body) => {
                    keep_item[idx] = true;
                    collect_idents(body, &mut reachable);
                }
                Item::TypeBlock { header, fields, .. } => {
                    keep_item[idx] = true;
                    collect_idents(header, &mut reachable);
                    for f in fields {
                        collect_idents(f, &mut reachable);
                    }
                }
                Item::Spec { name, body } => {
                    if reachable.contains(name) {
                        keep_item[idx] = true;
                        collect_idents(body, &mut reachable);
                    }
                }
                Item::Fn { .. } => {}
            }
        }
        loop {
            let mut changed = false;
            for (idx, item) in items.iter().enumerate() {
                match item {
                    Item::Fn { name, body } | Item::Spec { name, body } => {
                        if !keep_item[idx] && reachable.contains(name) {
                            keep_item[idx] = true;
                            collect_idents(body, &mut reachable);
                            changed = true;
                        }
                    }
                    Item::TypeBlock { methods, .. } => {
                        for (mi, (mname, mbody)) in methods.iter().enumerate() {
                            if !keep_methods[idx][mi] && reachable.contains(mname) {
                                keep_methods[idx][mi] = true;
                                collect_idents(mbody, &mut reachable);
                                changed = true;
                            }
                        }
                    }
                    Item::Fixed(_) => {}
                }
            }
            if !changed {
                break;
            }
        }
        let mut out = String::with_capacity(stdlib_src.len() / 2);
        for (idx, item) in items.into_iter().enumerate() {
            if !keep_item[idx] {
                continue;
            }
            match item {
                Item::Fixed(body) | Item::Spec { body, .. } | Item::Fn { body, .. } => {
                    out.push_str(&body)
                }
                Item::TypeBlock {
                    header,
                    fields,
                    methods,
                } => {
                    out.push_str(&header);
                    out.push('\n');
                    for f in fields {
                        out.push_str(&f);
                        out.push('\n');
                    }
                    for (mi, (_, mbody)) in methods.into_iter().enumerate() {
                        if keep_methods[idx][mi] {
                            out.push_str(&mbody);
                        }
                    }
                    out.push_str("}\n");
                }
            }
        }
        out
    }

    fn patch_json_for_aac(src: &str) -> String {
        src.replace(
            "        result = None\n",
            "        let _none ?JsonValue = None\n        result = _none\n",
        )
        .replace(
            "var out Str = if rt == 4 { \"[\" } else { \"{\" }",
            "var out Str = \"[\"\n    if rt != 4 { out = \"{\" }",
        )
    }

    fn scan_names(src: &str) -> (BTreeSet<String>, BTreeSet<String>, BTreeSet<String>) {
        let mut refs = BTreeSet::new();
        let mut declared = BTreeSet::new();
        let mut top_declared = BTreeSet::new();
        let bytes = src.as_bytes();
        let mut i = 0usize;
        let mut brace_depth = 0usize;
        let mut prev_kw = String::new();
        let mut prev_char = b'\0';
        let mut in_fn_params = false;
        let mut expect_param_name = false;
        while i < bytes.len() {
            let b = bytes[i];
            if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
                continue;
            }
            if b == b'"' || b == b'\'' {
                let q = b;
                i += 1;
                while i < bytes.len() {
                    if bytes[i] == b'\\' {
                        i += 2;
                        continue;
                    }
                    if bytes[i] == q {
                        i += 1;
                        break;
                    }
                    i += 1;
                }
                prev_char = q;
                prev_kw.clear();
                continue;
            }
            if b.is_ascii_alphabetic() || b == b'_' {
                let start = i;
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                let word = &src[start..i];
                if matches!(
                    prev_kw.as_str(),
                    "fn" | "type" | "enum" | "spec" | "let" | "var"
                ) {
                    declared.insert(word.to_string());
                    if brace_depth == 0
                        && matches!(prev_kw.as_str(), "fn" | "type" | "enum" | "spec")
                    {
                        top_declared.insert(word.to_string());
                    }
                    if prev_kw == "fn" {
                        // Look ahead for `(` to enter param list.
                        let mut k = i;
                        while k < bytes.len() && bytes[k].is_ascii_whitespace() {
                            k += 1;
                        }
                        if k < bytes.len() && bytes[k] == b'(' {
                            in_fn_params = true;
                            expect_param_name = true;
                        }
                    }
                    prev_kw.clear();
                } else if in_fn_params && expect_param_name && word != "mut" && word != "move" {
                    declared.insert(word.to_string());
                    expect_param_name = false;
                    prev_kw.clear();
                } else {
                    if prev_char != b'.' {
                        refs.insert(word.to_string());
                    }
                    if matches!(word, "fn" | "type" | "enum" | "spec" | "let" | "var") {
                        prev_kw = word.to_string();
                        if word == "fn" {
                            let mut k = i;
                            while k < bytes.len() && bytes[k].is_ascii_whitespace() {
                                k += 1;
                            }
                            if k < bytes.len() && bytes[k] == b'(' {
                                in_fn_params = true;
                                expect_param_name = true;
                                prev_kw.clear();
                            }
                        }
                    } else {
                        prev_kw.clear();
                    }
                }
                prev_char = b'a';
                continue;
            }
            if b == b'{' {
                brace_depth += 1;
                in_fn_params = false;
            } else if b == b'}' {
                brace_depth = brace_depth.saturating_sub(1);
            } else if b == b')' {
                in_fn_params = false;
            } else if b == b',' && in_fn_params {
                expect_param_name = true;
            }
            if !b.is_ascii_whitespace() {
                prev_char = b;
                if b != b'(' && b != b'<' {
                    prev_kw.clear();
                }
            }
            i += 1;
        }
        (refs, declared, top_declared)
    }

    fn mangle_stdlib(source: &str, prefix: &str, keep_pub: bool) -> String {
        let plain: Vec<&str> = source
            .lines()
            .filter_map(|line| {
                let rest = line
                    .strip_prefix("pub fn ")
                    .or_else(|| line.strip_prefix("fn "))?;
                let at = rest.find(['(', '<'])?;
                let generic = rest.as_bytes()[at] == b'<';
                let name = &rest[..at];
                (!generic && !name.starts_with("__")).then_some(name)
            })
            .collect();
        let mut out = String::with_capacity(source.len() + 2048);
        for line in source.lines() {
            let cleaned = if keep_pub {
                line
            } else {
                line.strip_prefix("pub ").unwrap_or(line)
            };
            let is_method = cleaned.starts_with(' ') && cleaned.trim_start().starts_with("fn ");
            if is_method {
                out.push_str(cleaned);
            } else {
                out.push_str(&mangle_line(cleaned, &plain, prefix));
            }
            out.push('\n');
        }
        out
    }

    fn mangle_line(line: &str, fns: &[&str], prefix: &str) -> String {
        let bytes = line.as_bytes();
        let mut out = String::with_capacity(line.len());
        let mut i = 0usize;
        let mut prev_char = b'\0';
        while i < bytes.len() {
            let b = bytes[i];
            if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
                out.push_str(&line[i..]);
                break;
            }
            if b == b'"' || b == b'\'' {
                let q = b;
                let start = i;
                i += 1;
                while i < bytes.len() {
                    if bytes[i] == b'\\' {
                        i += 2;
                        continue;
                    }
                    if bytes[i] == q {
                        i += 1;
                        break;
                    }
                    i += 1;
                }
                out.push_str(&line[start..i]);
                prev_char = q;
                continue;
            }
            if b.is_ascii_alphabetic() || b == b'_' {
                let start = i;
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                let word = &line[start..i];
                let mut k = i;
                while k < bytes.len() && bytes[k].is_ascii_whitespace() {
                    k += 1;
                }
                let followed_by_paren = k < bytes.len() && bytes[k] == b'(';
                if prev_char != b'.' && followed_by_paren && fns.contains(&word) {
                    out.push_str(prefix);
                }
                out.push_str(word);
                prev_char = b'a';
                continue;
            }
            let ch = line[i..].chars().next().unwrap();
            out.push(ch);
            if !b.is_ascii_whitespace() {
                prev_char = b;
            }
            i += ch.len_utf8();
        }
        out
    }

    fn rename_ident(src: &str, from: &str, to: &str) -> String {
        let bytes = src.as_bytes();
        let mut out = String::with_capacity(src.len());
        let mut i = 0usize;
        while i < bytes.len() {
            let b = bytes[i];
            if b.is_ascii_alphanumeric() || b == b'_' {
                let start = i;
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                if &src[start..i] == from {
                    out.push_str(to);
                } else {
                    out.push_str(&src[start..i]);
                }
            } else {
                let ch = src[i..].chars().next().unwrap();
                out.push(ch);
                i += ch.len_utf8();
            }
        }
        out
    }

    fn synthesize_json_encodable(src: &str, multi_module: bool) -> String {
        let mut out = String::with_capacity(src.len() + 512);
        let mut need_std_imports = false;
        let bytes = src.as_bytes();
        let mut i = 0usize;
        while i < bytes.len() {
            let rest = &src[i..];
            let is_decl = (i == 0 || bytes[i - 1] == b'\n')
                && (rest.starts_with("type ") || rest.starts_with("pub type "));
            if is_decl {
                if let Some(brace_rel) = rest.find('{') {
                    let header = &rest[..brace_rel];
                    if header.contains("as JsonEncodable") {
                        // Find matching closing brace.
                        let body_start = i + brace_rel + 1;
                        let mut depth = 1usize;
                        let mut j = body_start;
                        while j < bytes.len() && depth > 0 {
                            if bytes[j] == b'{' {
                                depth += 1;
                            } else if bytes[j] == b'}' {
                                depth -= 1;
                            }
                            j += 1;
                        }
                        let body_end = j.saturating_sub(1);
                        let body = &src[body_start..body_end];
                        if !body.contains("fn json_encode(") {
                            let method = build_json_encode_method(body, multi_module);
                            if multi_module {
                                need_std_imports = true;
                            }
                            out.push_str(&src[i..body_end]);
                            if !body.ends_with('\n') {
                                out.push('\n');
                            }
                            out.push_str(&method);
                            out.push('}');
                            i = j;
                            continue;
                        }
                    }
                }
            }
            let ch = src[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
        if need_std_imports && !out.contains("use std.json: __json_quote") {
            let imp = "use std.json: __json_quote, __std_json_bool_str, __std_json_f64_str, __std_json_f32_str\n";
            return format!("{imp}{out}");
        }
        out
    }

    fn rewrite_json_opt_patterns(src: &str) -> String {
        let mut out = String::with_capacity(src.len() + 128);
        let mut seq = 0usize;
        for line in src.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with("let ") && trimmed.contains(" ?? parse_strict(") {
                if let Some((lhs_decl, rhs)) = line.split_once(" ?? ") {
                    if let Some((prefix, lhs_expr)) = lhs_decl.split_once(" = ") {
                        let indent = &line[..line.len() - trimmed.len()];
                        let var_name = prefix.trim().strip_prefix("let ").unwrap_or("").trim();
                        if !var_name.is_empty() {
                            seq += 1;
                            out.push_str(&format!(
                                "{indent}var {var_name} = {rhs}\n\
                                 {indent}let __jopt_{seq} = {lhs_expr}\n\
                                 {indent}is __jopt_{seq} {{ Some(__jval_{seq}) -> {{ {var_name} = __jval_{seq} }} None -> {{}} }}\n"
                            ));
                            continue;
                        }
                    }
                }
            }
            if trimmed == "note: None," || trimmed == "note: None" {
                let indent = &line[..line.len() - trimmed.len()];
                let comma = if trimmed.ends_with(',') { "," } else { "" };
                out.push_str(&format!("{indent}note: __std_json_none_str(){comma}\n"));
                continue;
            }
            out.push_str(line);
            out.push('\n');
        }
        out
    }

    fn rewrite_encode_calls(src: &str, do_encode: bool, do_pretty: bool) -> String {
        if !do_encode && !do_pretty {
            return src.to_string();
        }
        let bytes = src.as_bytes();
        let mut out = String::with_capacity(src.len() + 64);
        let mut i = 0usize;
        let mut prev_char = b'\0';
        while i < bytes.len() {
            let b = bytes[i];
            if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
                let start = i;
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
                out.push_str(&src[start..i]);
                prev_char = b'\n';
                continue;
            }
            if b == b'"' || b == b'\'' {
                let q = b;
                let start = i;
                i += 1;
                while i < bytes.len() {
                    if bytes[i] == b'\\' {
                        i += 2;
                        continue;
                    }
                    if bytes[i] == q {
                        i += 1;
                        break;
                    }
                    i += 1;
                }
                out.push_str(&src[start..i]);
                prev_char = q;
                continue;
            }
            if b.is_ascii_alphabetic() || b == b'_' {
                let start = i;
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                let word = &src[start..i];
                let is_enc = do_encode && word == "encode";
                let is_pre = do_pretty && word == "encode_pretty";
                if prev_char != b'.' && (is_enc || is_pre) {
                    let mut k = i;
                    while k < bytes.len() && bytes[k].is_ascii_whitespace() {
                        k += 1;
                    }
                    if k < bytes.len() && bytes[k] == b'(' {
                        // Find matching closing paren (respecting strings and nesting).
                        let arg_start = k + 1;
                        let mut depth = 1usize;
                        let mut j = arg_start;
                        while j < bytes.len() && depth > 0 {
                            let c = bytes[j];
                            if c == b'"' || c == b'\'' {
                                j += 1;
                                while j < bytes.len() {
                                    if bytes[j] == b'\\' {
                                        j += 2;
                                        continue;
                                    }
                                    if bytes[j] == c {
                                        j += 1;
                                        break;
                                    }
                                    j += 1;
                                }
                                continue;
                            }
                            if c == b'(' {
                                depth += 1;
                            } else if c == b')' {
                                depth -= 1;
                                if depth == 0 {
                                    break;
                                }
                            }
                            j += 1;
                        }
                        if depth == 0 {
                            let arg = &src[arg_start..j];
                            if is_enc {
                                out.push_str(&format!("({arg}).json_encode()"));
                            } else {
                                out.push_str(&format!(
                                    "__json_reserialize(({arg}).json_encode(), 1)"
                                ));
                            }
                            i = j + 1;
                            prev_char = b')';
                            continue;
                        }
                    }
                }
                out.push_str(word);
                prev_char = b'a';
                continue;
            }
            let ch = src[i..].chars().next().unwrap();
            out.push(ch);
            if !b.is_ascii_whitespace() {
                prev_char = b;
            }
            i += ch.len_utf8();
        }
        out
    }

    fn build_json_encode_method(body: &str, _is_pub: bool) -> String {
        let mut fields: Vec<(String, String)> = Vec::new();
        for raw_line in body.lines() {
            let line = raw_line.trim();
            if line.is_empty()
                || line.starts_with("//")
                || line.starts_with("fn ")
                || line.starts_with("pub fn ")
            {
                continue;
            }
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 2 {
                fields.push((parts[0].to_string(), parts[1..].join(" ")));
            }
        }
        if fields.is_empty() {
            return "    fn json_encode() Str { return \"{}\" }\n".to_string();
        }
        let mut m = "    fn json_encode() Str {\n        var _out Str = \"{\"\n".to_string();
        for (idx, (fname, fty)) in fields.iter().enumerate() {
            if idx > 0 {
                m.push_str("        _out = _out + \",\"\n");
            }
            m.push_str(&format!("        _out = _out + \"\\\"{fname}\\\":\"\n"));
            let access = format!(".{fname}");
            if fty == "Str" {
                m.push_str(&format!(
                    "        _out = _out + __json_quote({access}.clone())\n"
                ));
            } else if fty == "str" {
                m.push_str(&format!("        _out = _out + __json_quote({access})\n"));
            } else if fty == "bool" {
                m.push_str(&format!(
                    "        _out = _out + __std_json_bool_str({access})\n"
                ));
            } else if fty == "f64" {
                m.push_str(&format!(
                    "        _out = _out + __std_json_f64_str({access})\n"
                ));
            } else if fty == "f32" {
                m.push_str(&format!(
                    "        _out = _out + __std_json_f32_str({access})\n"
                ));
            } else if matches!(
                fty.as_str(),
                "int" | "i32" | "i64" | "u32" | "u64" | "i8" | "u8" | "i16" | "u16"
            ) {
                m.push_str(&format!("        _out = _out + {access}.to(Str)\n"));
            } else if let Some(inner) = fty.strip_prefix('?') {
                let enc_v = match inner {
                    "Str" => "__json_quote(_v.clone())".to_string(),
                    "str" => "__json_quote(_v)".to_string(),
                    "bool" => "__std_json_bool_str(_v)".to_string(),
                    "f64" => "__std_json_f64_str(_v)".to_string(),
                    "f32" => "__std_json_f32_str(_v)".to_string(),
                    "int" | "i32" | "i64" | "u32" | "u64" => "_v.to(Str)".to_string(),
                    _ => "_v.json_encode()".to_string(),
                };
                m.push_str(&format!(
                    "        is {access} {{\n            Some(_v) -> {{ _out = _out + {enc_v} }}\n            None -> {{ _out = _out + \"null\" }}\n        }}\n"
                ));
            } else if let Some(inner) = fty.strip_prefix("List<").and_then(|s| s.strip_suffix('>'))
            {
                let enc_el = match inner {
                    "Str" => format!("__json_quote({access}.get(_i).clone())"),
                    "bool" => format!("__std_json_bool_str({access}.get(_i))"),
                    "f64" => format!("__std_json_f64_str({access}.get(_i))"),
                    "f32" => format!("__std_json_f32_str({access}.get(_i))"),
                    "int" | "i32" | "i64" | "u32" | "u64" => format!("{access}.get(_i).to(Str)"),
                    _ => format!("{access}.get(_i).json_encode()"),
                };
                m.push_str(&format!(
                    "        _out = _out + \"[\"\n        var _i = 0\n        for _i < {access}.len() {{\n            if _i > 0 {{ _out = _out + \",\" }}\n            _out = _out + {enc_el}\n            _i = _i + 1\n        }}\n        _out = _out + \"]\"\n"
                ));
            } else {
                m.push_str(&format!("        _out = _out + {access}.json_encode()\n"));
            }
        }
        m.push_str("        _out = _out + \"}\"\n        return _out\n    }\n");
        m
    }
}

#[cfg(test)]
mod budget_tests {
    use super::*;

    fn request(ms: u64) -> serde_json::Value {
        json!({"schema": "gen1worker/1", "entry": "d_main", "budget_ms": ms})
    }

    #[test]
    fn only_admitted_explicit_windows_children_restore_the_cl_compile_request() {
        for generation in ["gen2", "gen3"] {
            let budget = WorkerBudget::from_request(&request(25_000), None, Some(generation));
            assert_eq!(budget.stage_ms, 15_000);
            assert_eq!(budget.compile_ms(false, 38_000), 15_000);
            let expected = if ace_aac_gen1_conformance::WINDOWS_MSVC {
                25_000
            } else {
                15_000
            };
            assert_eq!(budget.compile_ms(true, 38_000), expected);
        }
    }

    #[test]
    fn generation_and_raw_request_must_match_before_clamping() {
        for generation in [None, Some("gen1"), Some("gen4"), Some("Gen2")] {
            let budget = WorkerBudget::from_request(&request(25_000), None, generation);
            assert_eq!(budget.compile_ms(true, 38_000), 15_000);
        }
        for ms in [24_999, 25_001, (1_u64 << 32) + 25_000] {
            let budget = WorkerBudget::from_request(&request(ms), None, Some("gen2"));
            assert_eq!(budget.compile_ms(true, 38_000), 15_000);
        }
        for (key, expected) in [("schema", 15_000), ("entry", 15_000), ("budget_ms", 9_500)] {
            let mut req = request(25_000);
            req[key] = json!("invalid");
            let budget = WorkerBudget::from_request(&req, None, Some("gen2"));
            assert_eq!(budget.compile_ms(true, 38_000), expected);
        }
    }

    #[test]
    fn custom_limits_and_preexisting_source_tiers_are_unchanged() {
        for (raw, expected) in [
            ("12000", 12_000),
            ("15000", 15_000),
            ("19000", 19_000),
            ("30000", 25_000),
            ("0", 15_000),
            ("bad", 15_000),
        ] {
            let budget =
                WorkerBudget::from_request(&request(25_000), Some(raw.as_ref()), Some("gen3"));
            assert_eq!(u64::from(budget.stage_ms), expected);
            assert_eq!(budget.compile_ms(true, 38_000), expected);
        }
        let normal = WorkerBudget::from_request(&request(8_000), None, Some("gen1"));
        assert_eq!(normal.stage_ms, 8_000);
        assert_eq!(normal.compile_ms(false, 15_000), 8_000);
        assert_eq!(normal.compile_ms(false, 15_001), 9_500);
        assert_eq!(normal.compile_ms(false, 50_000), 9_500);
        assert_eq!(normal.compile_ms(false, 50_001), 25_000);
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    #[test]
    fn a_child_label_cannot_admit_an_ordinary_or_stale_manifest() {
        let result = with_workspace(|prep| {
            let path = prep.join(ace_aac_gen1_conformance::COMPILE_MANIFEST);
            let write =
                |text: &str| std::fs::write(&path, text).map_err(|e| ("gen1.io", e.to_string()));
            write("mode=release\n")?;
            let ordinary = try_admit_gen_next_child(prep)?;
            let budget = WorkerBudget::from_request(&request(25_000), None, Some("gen2"));
            assert_eq!(budget.compile_ms(ordinary.is_some(), 38_000), 15_000);
            write(
                "stale\nimage\nruntime\nbridge\nlink-receipt=x\nbridge-source=y\n\
                 abc=z\ntarget=windows-x64-msvc\nmode=self-hosted\nextra\n",
            )?;
            try_admit_gen_next_child(prep)?;
            Err(("test", "stale child was not rejected".into()))
        });
        assert!(matches!(
            result,
            Err(("gen1.preparation", detail)) if detail.contains("stale self-hosted")
        ));
    }
}
