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
//!     "budget_ms": 8000 }
//! Multi-file requests also carry `project: {root, files}` with the entry
//! first and every file named relative to the declared project directory.
//!
//! Response (one JSON line):
//!   { "schema": "gen1worker/1", "nonce": <echoed>,
//!     "outcome": { "kind": "exit", "code": 14, "stdout": [], "stderr": [],
//!                  "evidence": { ... } }
//!                | { "kind": "refused", "report_head": "ERROR bind.unresolved 0 1..5" }
//!                | { "kind": "failure", "code": "<bridge/link/run failure class>",
//!                  "detail": "<text>" } }
//!
//! The chain: aac1053-compile (the Gen1 Auto compiler, mir) -> ABC ->
//! ace-aac-bridge (the 1051 machine-backend service) -> COFF objects ->
//! parent-side link -> real PE run. Every tool identity is admitted from
//! the preparation manifests before use.

use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

#[macro_use]
extern crate serde_json;

const PE_STREAM_CAP: usize = 4096;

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

fn run_request(line: &str) -> String {
    let Ok(req) = serde_json::from_str::<serde_json::Value>(line) else {
        return json!({"schema": "gen1worker/1", "outcome": {"kind": "failure", "code": "gen1.request", "detail": "malformed request line"}}).to_string();
    };
    let nonce = req.get("nonce").cloned().unwrap_or(serde_json::Value::Null);
    let respond = |outcome: serde_json::Value| {
        json!({"schema": "gen1worker/1", "nonce": nonce, "outcome": outcome}).to_string()
    };
    let Some(prep_dir) = req.get("prep_dir").and_then(|v| v.as_str()) else {
        return respond(json!({"kind": "failure", "code": "gen1.request", "detail": "prep_dir missing"}));
    };
    let Some(source_path) = req.get("source_path").and_then(|v| v.as_str()) else {
        return respond(json!({"kind": "failure", "code": "gen1.request", "detail": "source_path missing"}));
    };
    if !Path::new(prep_dir).is_absolute() || !Path::new(source_path).is_absolute() {
        return respond(json!({"kind": "failure", "code": "gen1.request", "detail": "prep_dir and source_path must be absolute"}));
    }
    let project = match ProjectInput::from_request(req.get("project"), Path::new(source_path)) {
        Ok(project) => project,
        Err(detail) => {
            return respond(json!({"kind": "failure", "code": "gen1.request", "detail": detail}));
        }
    };
    let budget_ms = req
        .get("budget_ms")
        .and_then(|v| v.as_u64())
        .unwrap_or(8000)
        .min(15000) as u32;
    match run_chain(
        Path::new(prep_dir),
        Path::new(source_path),
        project.as_ref(),
        budget_ms,
    ) {
        Ok(Chain::Ran {
            code,
            stdout,
            stderr,
            evidence,
        }) => respond(json!({
            "kind": "exit", "code": code, "stdout": stdout, "stderr": stderr,
            "evidence": evidence,
        })),
        Ok(Chain::Refused(head)) => respond(json!({"kind": "refused", "report_head": head})),
        Err(e) => respond(json!({"kind": "failure", "code": e.0, "detail": e.1})),
    }
}

enum Chain {
    Ran {
        code: i32,
        stdout: Vec<u8>,
        stderr: Vec<u8>,
        evidence: serde_json::Value,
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
    fn from_request(value: Option<&serde_json::Value>, entry: &Path) -> Result<Option<Self>, String> {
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
        let canonical_root = root.canonicalize().map_err(|e| format!("project.root: {e}"))?;
        let entry = entry.canonicalize().map_err(|e| format!("project entry: {e}"))?;
        let mut files = Vec::with_capacity(names.len());
        let mut identities = std::collections::BTreeSet::new();
        for name in names {
            let path = name.as_str().ok_or("project file must be a relative .at path")?;
            if !path.ends_with(".at")
                || path.contains(['\\', ':', '\r', '\n'])
                || path.split('/').any(|part| part.is_empty() || matches!(part, "." | ".."))
            {
                return Err(format!("invalid project source path {path:?}"));
            }
            let actual = root.join(path).canonicalize().map_err(|e| format!("project source {path:?}: {e}"))?;
            if !actual.starts_with(&canonical_root) || !actual.is_file() || !identities.insert(actual.clone()) {
                return Err(format!("project source {path:?} must name a distinct file in project.root"));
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

fn run_chain(
    prep: &Path,
    source: &Path,
    project: Option<&ProjectInput>,
    budget_ms: u32,
) -> Result<Chain, (&'static str, String)> {
    use auto_tool_execution::{run_command_capture, ExitKind, TreeScope};
    let started = std::time::Instant::now();
    let compile = prep.join(ace_aac_gen1_conformance::COMPILE_EXE);
    let bridge_exe = prep.join(ace_aac_gen1_conformance::BRIDGE_EXE);
    for (name, exe) in [("compile", &compile), ("bridge", &bridge_exe)] {
        if !exe.is_file() {
            return Err(("gen1.preparation", format!("{name} exe missing from {prep:?}")));
        }
    }
    let admit = |exe_name: &str,
                 manifest_name: &str|
     -> Result<(String, blake3::Hash), (&'static str, String)> {
        let manifest = prep.join(manifest_name);
        let text = std::fs::read_to_string(&manifest)
            .map_err(|e| ("gen1.preparation", format!("read {manifest:?}: {e}")))?;
        let mut lines = text.lines();
        let identity = lines.next().unwrap_or("");
        let declared = lines.next().unwrap_or("");
        let exe = prep.join(exe_name);
        let digest = file_digest(&exe)
            .map_err(|e| ("gen1.preparation", format!("read {exe:?}: {e}")))?;
        if declared != digest.to_hex().as_str() {
            return Err(("gen1.preparation", format!("{exe:?} digest differs from {manifest:?}")));
        }
        Ok((identity.to_owned(), digest))
    };
    let (compiler_source, compiler_digest) = admit(
        ace_aac_gen1_conformance::COMPILE_EXE,
        ace_aac_gen1_conformance::COMPILE_MANIFEST,
    )?;
    let compiler_source = blake3::Hash::from_hex(compiler_source)
        .map_err(|error| ("gen1.preparation", format!("compiler source fingerprint: {error}")))?;
    let (tool, bridge_digest) = admit(
        ace_aac_gen1_conformance::BRIDGE_EXE,
        ace_aac_gen1_conformance::TOOLS_MANIFEST,
    )?;
    if tool != "ace-aac-bridge" {
        return Err(("gen1.preparation", "unexpected bridge tool identity".into()));
    }
    let read_source_identity = || {
        match project {
            Some(project) => project.digest(),
            None => file_digest(source),
        }
        .map_err(|e| ("gen1.io", e.to_string()))
    };
    let source_digest = read_source_identity()?;

    let work = std::env::temp_dir().join(format!(
        "aac1053-gen1worker-{}-{}",
        std::process::id(),
        started.elapsed().as_nanos()
    ));
    std::fs::create_dir_all(&work).map_err(|e| ("gen1.io", e.to_string()))?;
    let output = work.join("report.txt");
    let abc_path = work.join("closure.abc");

    // 1. Gen1 compile (mir) — the Auto pipeline is the authority.
    let mut cmd = Command::new(&compile);
    cmd.env_clear();
    if let Some(system_root) = std::env::var_os("SystemRoot") {
        cmd.env("SystemRoot", system_root);
    }
    cmd.current_dir(&work)
        .env("A2X_RT_BUDGET", "33554432")
        .env("AAC1047_OUTPUT", &output)
        .env("AAC1047_TYPED", "1")
        .env("AAC1047_HIR", "mir")
        .env("AAC1055_ABC", &abc_path);
    if let Some(project) = project {
        cmd.env("AAC1047_PROJECT", &project.root)
            .env("AAC1047_PACKAGE", "app")
            .env("AAC1047_INVENTORY", project.inventory())
            .env("AAC1047_SYS_TARGET", "Windows");
    } else {
        cmd.env("AAC1047_INPUT", source);
    }
    let run = run_command_capture(cmd, TreeScope::ProcessTree, Some(std::time::Duration::from_millis(u64::from(budget_ms))))
        .map_err(|e| ("gen1.compile", e.to_string()))?;
    if !matches!(run.kind, ExitKind::Success) {
        return Err(("gen1.compile", format!("compile exited {:?}: {}", run.kind, String::from_utf8_lossy(run.stderr.as_deref().unwrap_or_default()))));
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
    let Some(abc) = abc else {
        let _ = std::fs::remove_dir_all(&work);
        return Ok(Chain::Refused(report.trim_end().to_string()));
    };

    // 2. Bridge exchange — the 1051 machine-backend service.
    let decoded = ace_av_core::abc::decode_abc(&abc).map_err(|e| ("gen1.abc", format!("{e:?}")))?;
    let module = &decoded.module;
    let (expected_schema, mode) = ace_aac_gen1_conformance::native_bridge_route_module(module)
        .ok_or_else(|| ("gen1.abc", format!("unsupported ABC family: {}", module.profile)))?;
    let request = ace_aac_bridge::Request {
        id: source_digest.as_bytes()[..16]
            .try_into()
            .expect("16-byte request id"),
        mode,
        domains: ace_aac_bridge::Domains::windows(mode),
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
        options: ace_aac_bridge::Options { remaining_ms: budget_ms },
        capabilities: module.capabilities.clone(),
        external_provider: None,
        globals: module
            .globals
            .iter()
            .map(|global| ace_aac_bridge::WireGlobal {
                name: global.name.clone(),
                ty: global.ty,
                mutable: global.mutable,
            })
            .collect(),
        initializers: module.init.clone(),
    };
    let bridge = ace_aac_bridge::Client::new(&bridge_exe).map_err(|e| ("gen1.bridge", e.to_string()))?;
    let (response, bytes) = bridge
        .run(&request, &abc)
        .map_err(|e| ("gen1.bridge", e.to_string()))?;
    let ace_aac_bridge::Outcome::Objects { units, wrapper, runtime, .. } = response.outcome else {
        return Err(("gen1.bridge", format!("not an object bundle: {:?}", response.outcome)));
    };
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

    // 3. Link + 4. run the real PE.
    let libraries = ace_aac_gen1_conformance::native_runtime_libraries(runtime)
        .map_err(|detail| ("gen1.link", detail))?;
    let library_digests = libraries
        .iter()
        .map(|path| file_digest(path))
        .collect::<std::io::Result<Vec<_>>>()
        .map_err(|error| ("gen1.link", format!("read runtime library: {error}")))?;
    let image = ace_native::link_driver::link_only(
        &objects,
        remaining,
        &wrapper.symbol,
        &work.join("link"),
        &libraries,
        "aac1053-gen1worker",
    )
    .map_err(|e| ("gen1.link", format!("{e:?}")))?;
    for (library, expected) in libraries.iter().zip(&library_digests) {
        if file_digest(library).map_err(|e| ("gen1.link", e.to_string()))? != *expected {
            return Err((
                "gen1.identity",
                "runtime library changed during linking".into(),
            ));
        }
    }
    let image_digest = file_digest(&image.exe_path).map_err(|e| ("gen1.link", e.to_string()))?;
    let link_receipt = file_digest(&image.receipt_path).map_err(|e| ("gen1.link", e.to_string()))?;
    let mut spec = auto_tool_execution::ExecutionSpec::new([std::ffi::OsStr::new(&image.exe_path)]);
    spec.tree_scope = TreeScope::ProcessTree;
    // Keep runtime accounting telemetry out of the program's console bytes.
    spec.env
        .push(("ACE_NATIVE_RESOURCE_DIAGNOSTICS".into(), "0".into()));
    let result = auto_tool_execution::run_bounded(
        &spec,
        &auto_tool_execution::BoundedPolicy {
            exec_deadline: std::time::Duration::from_millis(u64::from(budget_ms)),
            cleanup_deadline: std::time::Duration::from_secs(1),
            stdout_cap: Some(PE_STREAM_CAP),
            stderr_cap: Some(PE_STREAM_CAP),
        },
    )
    .map_err(|e| ("gen1.run", e.to_string()))?;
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
            let _ = std::fs::remove_dir_all(&work);
            return Err(("gen1.run", format!("unexpected exit kind {other:?}")));
        }
    };
    let scalar_trap = if code == 70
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
        )
    } else {
        Ok(None)
    };
    let _ = std::fs::remove_dir_all(&work);
    let scalar_trap = scalar_trap.map_err(|detail| ("gen1.scalar-trap", detail))?;
    let stdout = result.stdout.ok_or(("gen1.run", "PE stdout was not captured".into()))?;
    let stderr = result.stderr.ok_or(("gen1.run", "PE stderr was not captured".into()))?;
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
        "abc_blake3": blake3::hash(&abc).to_hex().as_str(),
        "object_bundle_blake3": blake3::hash(&bytes).to_hex().as_str(),
        "executable_blake3": image_digest.to_hex().as_str(),
        "link_receipt_blake3": link_receipt.to_hex().as_str(),
        "runtime": runtime,
        "runtime_libraries_blake3": libraries,
    });
    if let Some(observation) = scalar_trap {
        evidence["scalar_trap"] = observation;
    }
    Ok(Chain::Ran {
        code,
        stdout,
        stderr,
        evidence,
    })
}
