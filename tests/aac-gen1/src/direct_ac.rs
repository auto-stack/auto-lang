//! PLAN-1448/PLAN-1449: Spark ARM64 direct AC Gen1 compiler path.
//!
//! The legacy single-positional probe stays byte-for-byte compatible: it
//! probes the in-process AC(mn) lower and reports the named refusal.
//! `probe-native-compile --spark-compile <new-absolute-dir>` and the
//! `prepare-gen1 --mode debug` lane share the same `semantic_modules()` +
//! semantic driver closure: assembled and checked with the AC front end,
//! lowered through the shared MIR, emitted by Cranelift as Linux ARM64 ELF
//! objects, and linked with the real LLD and collections runtime. Neither
//! path invokes A2R or rustc to generate the Gen1 executable.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

use ace_aac_syntax_conformance::{semantic_modules, BUDGET};
use ace_core::source::packages::{
    AssemblyBackend, PackageAssemblyContext, ProviderChoice, TargetOs,
};
use ace_native::linux_lang::{
    build_stdlib_ac_linux_for_target_configured, DirectAcTrace, LinuxAcBuildOutcome,
};
use ace_native::mn_target::TargetDesc;
use ace_source_query::modules::packages::{
    assemble_stdlib_sys_inputs, compile_assembled_aggregates_inputs,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::COMPILE_DRIVER_SOURCE;

/// Capabilities the driver's reachable platform imports may consume. The
/// lowering still authorizes only what the entry reaches; the record saves
/// both the requested list and the link outcome.
const REQUESTED_CAPS: &[&str] = &[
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

const RECORD_SCHEMA: &str = "gen1.direct-ac/1";

/// Requested platform grants. The default is the documented sys grant
/// vector; `AAC1448_REQUEST_CAPS` may only narrow it (subset), never widen.
pub fn requested_caps() -> Result<Vec<String>, String> {
    canonical_caps(
        std::env::var("AAC1448_REQUEST_CAPS")
            .map(Some)
            .or_else(|err| match err {
                std::env::VarError::NotPresent => Ok(None),
                _ => Err("AAC1448_REQUEST_CAPS must be valid UTF-8".to_owned()),
            })?
            .as_deref(),
    )
}

pub(crate) fn canonical_caps(raw: Option<&str>) -> Result<Vec<String>, String> {
    let Some(raw) = raw else {
        return Ok(REQUESTED_CAPS.iter().map(|s| (*s).to_owned()).collect());
    };
    let mut out = Vec::new();
    for item in raw.split(',') {
        let item = item.trim();
        if item.is_empty() {
            continue;
        }
        if !REQUESTED_CAPS.iter().any(|known| *known == item) {
            return Err(format!(
                "AAC1448_REQUEST_CAPS may not request unknown/extra capability `{item}`"
            ));
        }
        if !out.iter().any(|seen| seen == item) {
            out.push(item.to_owned());
        }
    }
    out.sort_by_key(|cap| REQUESTED_CAPS.iter().position(|item| *item == cap));
    Ok(out)
}

fn trace_json(trace: &DirectAcTrace) -> Value {
    json!({
        "last_stage": trace.last_stage,
        "requested_caps": trace.requested_caps,
        "granted_caps": trace.granted_caps,
        "host_imports": trace.host_imports,
        "unit_count": trace.unit_count,
        "isa_readback": trace.isa_readback,
        "lowering_ms": trace.lowering_ms,
        "authorize_ms": trace.authorize_ms,
        "units_admit_ms": trace.units_admit_ms,
        "emit_ms": trace.emit_ms,
        "link_ms": trace.link_ms,
    })
}
pub(crate) fn budget_json() -> Value {
    json!({
        "front_budget": format!("{:?}", ace_aac_syntax_conformance::BUDGET),
        "max_input_bytes": ace_native::config::MAX_INPUT_BYTES,
        "max_verify_analysis_bytes": ace_av_core::contract::MAX_VERIFY_ANALYSIS_BYTES,
        "max_link_input_bytes": ace_native::config::MAX_LINK_INPUT_BYTES,
        "age_capability_claimed": false,
    })
}

pub fn is_elf64_aarch64_le(bytes: &[u8]) -> bool {
    bytes.len() >= 64
        && &bytes[..4] == b"\x7fELF"
        && bytes[4] == 2
        && bytes[5] == 1
        && bytes[18..20] == 183u16.to_le_bytes()
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    format!("{:x}", h.finalize())
}

fn fingerprint_part(hash: &mut blake3::Hasher, value: &[u8]) {
    hash.update(&(value.len() as u64).to_le_bytes());
    hash.update(value);
}

fn digest_module_list(files: &[(String, String)]) -> blake3::Hash {
    let mut sorted = files.to_vec();
    sorted.sort_by(|a, b| a.0.cmp(&b.0));
    let mut hash = blake3::Hasher::new();
    for (name, source) in sorted {
        fingerprint_part(&mut hash, name.as_bytes());
        fingerprint_part(&mut hash, source.as_bytes());
    }
    hash.finalize()
}

fn digest_assembled(inputs: &[ace_core::source::packages::PackageModuleInput]) -> blake3::Hash {
    let mut sorted = inputs.to_vec();
    sorted.sort_by(|a, b| {
        a.package
            .cmp(&b.package)
            .then_with(|| a.id.cmp(&b.id))
            .then_with(|| a.source.cmp(&b.source))
    });
    let mut hash = blake3::Hasher::new();
    for input in sorted {
        fingerprint_part(&mut hash, input.package.as_bytes());
        fingerprint_part(&mut hash, input.version.as_bytes());
        fingerprint_part(&mut hash, input.id.as_bytes());
        fingerprint_part(&mut hash, input.source.as_bytes());
        match &input.provider {
            Some(layer) => {
                fingerprint_part(&mut hash, b"provider");
                fingerprint_part(&mut hash, layer.kind.label().as_bytes());
                fingerprint_part(&mut hash, layer.source.as_bytes());
            }
            None => fingerprint_part(&mut hash, b"public"),
        }
    }
    hash.finalize()
}

fn assembled_key(input: &ace_core::source::packages::PackageModuleInput) -> String {
    format!("{}::{}", input.package, input.id)
}

pub fn closure_compare() -> Value {
    let mut files = semantic_modules();
    files.push(("main.at".to_owned(), COMPILE_DRIVER_SOURCE.to_owned()));
    let input_digest = digest_module_list(&files);
    let entry = "app::main";
    let compare_ctx = |backend: AssemblyBackend| {
        let mut ctx = PackageAssemblyContext::new(backend, ProviderChoice::Auto, TargetOs::Linux);
        let inputs = assemble_stdlib_sys_inputs(&files, entry, &mut ctx)
            .map_err(|err| format!("{} assemble: {err}", backend.label()))?;
        Ok::<(Vec<_>, PackageAssemblyContext), String>((inputs, ctx))
    };
    let (a2r_inputs, a2r_ctx) = match compare_ctx(AssemblyBackend::A2R) {
        Ok(v) => v,
        Err(err) => {
            return json!({
                "ok": false,
                "input_module_count": files.len(),
                "input_module_digest": input_digest.to_hex().to_string(),
                "error": err,
            })
        }
    };
    let (ac_inputs, ac_ctx) = match compare_ctx(AssemblyBackend::Ac) {
        Ok(v) => v,
        Err(err) => {
            return json!({
                "ok": false,
                "input_module_count": files.len(),
                "input_module_digest": input_digest.to_hex().to_string(),
                "error": err,
            })
        }
    };
    let a2r_map: BTreeMap<String, _> = a2r_inputs.iter().map(|i| (assembled_key(i), i)).collect();
    let ac_map: BTreeMap<String, _> = ac_inputs.iter().map(|i| (assembled_key(i), i)).collect();
    let only_a2r: Vec<String> = a2r_map
        .keys()
        .filter(|k| !ac_map.contains_key(*k))
        .cloned()
        .collect();
    let only_ac: Vec<String> = ac_map
        .keys()
        .filter(|k| !a2r_map.contains_key(*k))
        .cloned()
        .collect();
    let mut content_diffs = Vec::new();
    let mut provider_diffs = Vec::new();
    for (key, a2r) in &a2r_map {
        let Some(ac) = ac_map.get(key) else {
            continue;
        };
        if a2r.source != ac.source {
            content_diffs.push(json!({
                "module": key,
                "a2r_blake3": blake3::hash(a2r.source.as_bytes()).to_hex().to_string(),
                "ac_blake3": blake3::hash(ac.source.as_bytes()).to_hex().to_string(),
                "a2r_bytes": a2r.source.len(),
                "ac_bytes": ac.source.len(),
            }));
        }
        let kind = |input: &ace_core::source::packages::PackageModuleInput| {
            input.provider.as_ref().map(|p| p.kind.label().to_string())
        };
        let pk = (kind(a2r), kind(ac));
        if pk.0 != pk.1 {
            provider_diffs.push(json!({
                "module": key,
                "a2r_kind": pk.0,
                "ac_kind": pk.1,
                "a2r_provider_blake3": a2r.provider.as_ref().map(|p| blake3::hash(p.source.as_bytes()).to_hex().to_string()),
                "ac_provider_blake3": ac.provider.as_ref().map(|p| blake3::hash(p.source.as_bytes()).to_hex().to_string()),
            }));
        }
    }
    let provider_diff_modules: Vec<String> = a2r_inputs
        .iter()
        .zip(ac_inputs.iter())
        .filter(|(a, b)| {
            a.provider.as_ref().map(|p| p.kind) != b.provider.as_ref().map(|p| p.kind)
                || a.provider.as_ref().map(|p| &p.source) != b.provider.as_ref().map(|p| &p.source)
        })
        .map(|(a, _)| assembled_key(a))
        .collect();
    let same_provider_selection =
        a2r_ctx.available == ac_ctx.available && a2r_ctx.backend != ac_ctx.backend;
    json!({
        "ok": true,
        "entry": entry,
        "provider_choice": "auto",
        "target_os": "linux",
        "input_module_count": files.len(),
        "input_module_digest": input_digest.to_hex().to_string(),
        "a2r": {
            "backend": "a2r",
            "module_count": a2r_inputs.len(),
            "digest": digest_assembled(&a2r_inputs).to_hex().to_string(),
            "context_backend": a2r_ctx.backend.label(),
            "provider_choice": a2r_ctx.provider.label(),
        },
        "direct_ac": {
            "backend": "ac",
            "module_count": ac_inputs.len(),
            "digest": digest_assembled(&ac_inputs).to_hex().to_string(),
            "context_backend": ac_ctx.backend.label(),
            "provider_choice": ac_ctx.provider.label(),
        },
        "same_available_candidates": same_provider_selection,
        "only_a2r": only_a2r,
        "only_direct_ac": only_ac,
        "content_diff_modules": content_diffs,
        "provider_diff_modules": provider_diffs,
        "provider_selection_diff_modules": provider_diff_modules,
    })
}

fn source_identity() -> (String, Option<bool>) {
    if let Some(commit) = std::env::var_os("AAC1448_SOURCE_COMMIT") {
        return (commit.to_string_lossy().into_owned(), None);
    }
    let commit = std::process::Command::new("git")
        .args(["rev-parse", "HEAD"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown".into());
    let dirty = std::process::Command::new("git")
        .args(["status", "--porcelain"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| !o.stdout.is_empty());
    (commit, dirty)
}

fn current_exe_identity() -> Value {
    match std::env::current_exe().and_then(std::fs::read) {
        Ok(bytes) => json!({
            "path": std::env::current_exe().ok().map(|p| p.display().to_string()),
            "bytes": bytes.len(),
            "blake3": blake3::hash(&bytes).to_hex().to_string(),
            "sha256": sha256_hex(&bytes),
        }),
        Err(err) => json!({"error": format!("{err}")}),
    }
}

fn linker_identity() -> Value {
    let Some(path) = std::env::var_os("ACE_LINUX_ELF_LINKER").map(PathBuf::from) else {
        return json!({"path": null, "state": "unset ACE_LINUX_ELF_LINKER"});
    };
    let readable = path.is_absolute() && path.is_file();
    let version = if readable {
        std::process::Command::new(&path)
            .arg("--version")
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
    } else {
        None
    };
    let digest = if readable {
        std::fs::read(&path).ok().map(|b| {
            json!({
                "bytes": b.len(),
                "blake3": blake3::hash(&b).to_hex().to_string(),
                "sha256": sha256_hex(&b),
            })
        })
    } else {
        None
    };
    json!({
        "path": path.display().to_string(),
        "readable": readable,
        "version": version,
        "digest": digest,
    })
}

fn write_json_atomic(path: &Path, value: &Value) -> std::io::Result<()> {
    let tmp = path.with_extension("json.tmp");
    let result = (|| {
        let body = serde_json::to_vec_pretty(value)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
        std::fs::write(&tmp, body)?;
        std::fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

fn cleanup_dir(path: &Path) -> Option<String> {
    if !path.exists() {
        return None;
    }
    match std::fs::remove_dir_all(path) {
        Ok(()) => None,
        Err(err) => Some(format!("cleanup {}: {err}", path.display())),
    }
}

pub fn is_new_or_empty_dir(path: &Path) -> Result<(), String> {
    if !path.is_absolute() {
        return Err("Spark compile directory must be an absolute path".into());
    }
    match std::fs::read_dir(path) {
        Ok(mut entries) => {
            if entries.next().is_some() {
                Err(format!(
                    "Spark compile directory must be new or empty: {}",
                    path.display()
                ))
            } else {
                Ok(())
            }
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            std::fs::create_dir_all(path).map_err(|e| format!("create {}: {e}", path.display()))
        }
        Err(err) => Err(format!("inspect {}: {err}", path.display())),
    }
}

// ---------------------------------------------------------------------------
// Shared builder used by the PLAN-1448 probe and `prepare-gen1 --mode debug`
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct DirectAcArtifact {
    pub source_commit: String,
    pub source_dirty: Option<bool>,
    pub target: String,
    pub abi: String,
    pub arm: String,
    pub lang_error: bool,
    pub module_manifest: Value,
    pub closure_compare: Value,
    pub authorization: Value,
    pub runtime_path: String,
    pub runtime_blake3: String,
    pub elf_bytes: Vec<u8>,
    pub stages_ms: BTreeMap<String, u64>,
    pub trace_json: Value,
    pub link_receipt: Option<Vec<u8>>,
    pub arm_digest: Option<String>,
    pub units: usize,
    pub total_ms: u64,
}

#[derive(Clone, Debug)]
pub struct DirectAcRefusal {
    pub stage: String,
    pub code: String,
    pub message: String,
    pub stages_ms: BTreeMap<String, u64>,
    pub trace_json: Value,
    pub module_manifest: Option<Value>,
    pub closure_compare: Option<Value>,
    pub authorization: Option<Value>,
    pub runtime: Value,
    pub source_commit: String,
    pub source_dirty: Option<bool>,
    pub total_ms: u64,
    pub extra: Value,
}

struct CoreFailure {
    stage: String,
    code: String,
    message: String,
    extra: Value,
}

fn refusal_from_parts(
    work_root: &Path,
    started: Instant,
    source_commit: String,
    source_dirty: Option<bool>,
    runtime_path: &Path,
    runtime_blake3: Option<String>,
    stage_times: &RefCell<BTreeMap<String, u64>>,
    trace: &RefCell<DirectAcTrace>,
    authorization: Option<Value>,
    failure: CoreFailure,
) -> DirectAcRefusal {
    let _ = cleanup_dir(work_root);
    let module_manifest = failure.extra.get("module_manifest").cloned();
    let closure_compare = failure.extra.get("closure_compare").cloned();
    let mut extra = failure.extra;
    if let Value::Object(map) = &mut extra {
        map.remove("module_manifest");
        map.remove("closure_compare");
    }
    DirectAcRefusal {
        stage: failure.stage,
        code: failure.code,
        message: failure.message,
        stages_ms: stage_times.borrow().clone(),
        trace_json: trace_json(&trace.borrow()),
        module_manifest,
        closure_compare,
        authorization,
        runtime: json!({
            "path": runtime_path.display().to_string(),
            "blake3": runtime_blake3,
        }),
        source_commit,
        source_dirty,
        total_ms: started.elapsed().as_millis() as u64,
        extra,
    }
}

/// Build the Gen1 compiler with the shared direct AC -> MIR -> Cranelift ->
/// LLD path. `work_root` is a scratch directory owned by this call: the
/// complete staged output is cleaned up before returning (success or
/// refusal), so callers receive the ELF and link receipt bytes in memory.
pub fn build_direct_ac(
    work_root: &Path,
    runtime: &Path,
) -> Result<DirectAcArtifact, DirectAcRefusal> {
    build_configured(
        work_root,
        runtime,
        requested_caps(),
        ace_native::gen1_codegen::Config::new("none", "backtracking"),
    )
}

// The prepared lane must consume exactly the request used for the cache lookup.
pub(crate) fn build_configured(
    work_root: &Path,
    runtime: &Path,
    caps: Result<Vec<String>, String>,
    config: Result<ace_native::gen1_codegen::Config, String>,
) -> Result<DirectAcArtifact, DirectAcRefusal> {
    let started = Instant::now();
    let (source_commit, source_dirty) = source_identity();
    let stage_times = RefCell::new(BTreeMap::<String, u64>::new());
    let trace = RefCell::new(DirectAcTrace::default());

    let runtime_identity =
        if runtime.as_os_str().is_empty() || !runtime.is_absolute() || !runtime.is_file() {
            Err("runtime.env".to_owned())
        } else {
            ace_native::collections_runtime::file_hash(runtime)
                .map_err(|_| "runtime.identity".to_owned())
        };
    let runtime_blake3 = match runtime_identity {
        Ok(identity) => identity,
        Err(code) => {
            let message = if code == "runtime.env" {
                "ACE_AAC_COLLECTIONS_LIB must name an absolute existing collections runtime archive"
                    .to_owned()
            } else {
                format!("read runtime identity {} failed", runtime.display())
            };
            return Err(refusal_from_parts(
                work_root,
                started,
                source_commit,
                source_dirty,
                runtime,
                None,
                &stage_times,
                &trace,
                None,
                CoreFailure {
                    stage: "runtime".to_owned(),
                    code,
                    message,
                    extra: json!({}),
                },
            ));
        }
    };

    let requested = match caps {
        Ok(caps) => caps,
        Err(err) => {
            return Err(refusal_from_parts(
                work_root,
                started,
                source_commit,
                source_dirty,
                runtime,
                Some(runtime_blake3),
                &stage_times,
                &trace,
                Some(json!({"requested_caps": []})),
                CoreFailure {
                    stage: "authorization".to_owned(),
                    code: "caps.request".to_owned(),
                    message: err,
                    extra: json!({}),
                },
            ));
        }
    };

    let config = match config {
        Ok(config) => config,
        Err(message) => {
            return Err(refusal_from_parts(
                work_root,
                started,
                source_commit,
                source_dirty,
                runtime,
                Some(runtime_blake3),
                &stage_times,
                &trace,
                None,
                CoreFailure {
                    stage: "isa".into(),
                    code: "isa.config".into(),
                    message,
                    extra: json!({}),
                },
            ))
        }
    };
    if let Some(err) = cleanup_dir(work_root) {
        return Err(DirectAcRefusal {
            stage: "stage".into(),
            code: "stage.create".into(),
            message: err,
            stages_ms: stage_times.borrow().clone(),
            trace_json: trace_json(&trace.borrow()),
            module_manifest: None,
            closure_compare: None,
            authorization: None,
            runtime: json!({"path": runtime.display().to_string(), "blake3": runtime_blake3}),
            source_commit,
            source_dirty,
            total_ms: started.elapsed().as_millis() as u64,
            extra: json!({}),
        });
    }
    let staged = work_root.join(".stage-direct");
    let workdir = staged.join("link");
    let staged_elf = staged.join("aac-gen1-direct.elf");

    let result: Result<Result<DirectAcArtifact, CoreFailure>, ()> = (|| {
        let compare_start = Instant::now();
        let closure = closure_compare();
        stage_times.borrow_mut().insert(
            "closure_compare".into(),
            compare_start.elapsed().as_millis() as u64,
        );
        let closure_ok = closure.get("ok").and_then(Value::as_bool).unwrap_or(false);
        let mut files = semantic_modules();
        files.push(("main.at".to_owned(), COMPILE_DRIVER_SOURCE.to_owned()));
        let input_digest = digest_module_list(&files);
        if !closure_ok {
            let message = closure
                .get("error")
                .and_then(Value::as_str)
                .unwrap_or("closure assembly failed")
                .to_owned();
            return Ok(Err(CoreFailure {
                stage: "closure_compare".into(),
                code: "closure.assembly".into(),
                message,
                extra: json!({
                    "module_manifest": {
                        "input_module_count": files.len(),
                        "input_digest": input_digest.to_hex().to_string(),
                    },
                    "closure_compare": closure,
                }),
            }));
        }
        let asm_start = Instant::now();
        let mut ctx =
            PackageAssemblyContext::new(AssemblyBackend::Ac, ProviderChoice::Auto, TargetOs::Linux);
        let inputs = match assemble_stdlib_sys_inputs(&files, "app::main", &mut ctx) {
            Ok(inputs) => inputs,
            Err(err) => {
                return Ok(Err(CoreFailure {
                    stage: "assemble".into(),
                    code: "assemble.refused".into(),
                    message: err,
                    extra: json!({
                        "module_manifest": {
                            "input_module_count": files.len(),
                            "input_digest": input_digest.to_hex().to_string(),
                        },
                        "closure_compare": closure,
                    }),
                }));
            }
        };
        let assembled_digest = digest_assembled(&inputs);
        stage_times
            .borrow_mut()
            .insert("assemble".into(), asm_start.elapsed().as_millis() as u64);
        let check_start = Instant::now();
        let product = match compile_assembled_aggregates_inputs(&inputs, "app::main", BUDGET, &ctx)
        {
            Ok(product) => product,
            Err(ds) => {
                let first = ds.first();
                let message = first
                    .map(|d| {
                        format!(
                            "{} {} {} @{}..{}",
                            d.module,
                            d.diagnostic.code,
                            d.diagnostic.message,
                            d.diagnostic.span.start,
                            d.diagnostic.span.end
                        )
                    })
                    .unwrap_or_else(|| "compile returned no diagnostic".into());
                let code = first
                    .map(|d| d.diagnostic.code.clone())
                    .unwrap_or_else(|| "check.refused".into());
                return Ok(Err(CoreFailure {
                    stage: "check".into(),
                    code,
                    message,
                    extra: json!({
                        "module_manifest": {
                            "input_module_count": files.len(),
                            "input_digest": input_digest.to_hex().to_string(),
                            "assembled_module_count": inputs.len(),
                            "assembled_digest": assembled_digest.to_hex().to_string(),
                        },
                        "closure_compare": closure,
                    }),
                }));
            }
        };
        stage_times
            .borrow_mut()
            .insert("check".into(), check_start.elapsed().as_millis() as u64);
        let module_manifest = json!({
            "input_module_count": files.len(),
            "input_digest": input_digest.to_hex().to_string(),
            "assembled_module_count": inputs.len(),
            "assembled_digest": assembled_digest.to_hex().to_string(),
        });
        if let Err(err) = std::fs::create_dir_all(&staged) {
            return Ok(Err(CoreFailure {
                stage: "stage".into(),
                code: "stage.create".into(),
                message: format!("{err}"),
                extra: json!({
                    "module_manifest": module_manifest,
                    "closure_compare": closure,
                }),
            }));
        }
        let caps: Vec<String> = requested.clone();
        let snapshot = u64::from_le_bytes(
            assembled_digest.as_bytes()[..8]
                .try_into()
                .expect("8-byte blake3 prefix"),
        );
        let lower_start = Instant::now();
        let built = {
            let mut trace_guard = trace.borrow_mut();
            build_stdlib_ac_linux_for_target_configured(
                TargetDesc::LINUX_AARCH64,
                &product.compiled.checked,
                "main",
                &caps,
                &workdir,
                &staged_elf,
                runtime,
                snapshot,
                0x1448,
                &mut trace_guard,
                &config,
            )
        };
        let lower_total_ms = lower_start.elapsed().as_millis() as u64;
        {
            let tr = trace.borrow();
            stage_times
                .borrow_mut()
                .insert("lowering".into(), tr.lowering_ms);
            stage_times
                .borrow_mut()
                .insert("authorize".into(), tr.authorize_ms);
            stage_times
                .borrow_mut()
                .insert("units_admit".into(), tr.units_admit_ms);
            stage_times.borrow_mut().insert("emit".into(), tr.emit_ms);
            stage_times.borrow_mut().insert("link".into(), tr.link_ms);
        }
        stage_times
            .borrow_mut()
            .insert("lower_emit_link".into(), lower_total_ms);
        let (lang_error, link, target, abi, arm) = match built {
            LinuxAcBuildOutcome::Ready {
                link,
                arm,
                lang_error,
                target,
                abi,
                elf_path,
                ..
            } => {
                if link.is_none() {
                    return Ok(Err(CoreFailure {
                        stage: "link".into(),
                        code: "link.missing_credentials".into(),
                        message: "Ready outcome carries no in-process ARM link credentials".into(),
                        extra: json!({
                            "module_manifest": module_manifest,
                            "closure_compare": closure,
                            "reported_elf_path": elf_path,
                        }),
                    }));
                }
                (lang_error, link, target, abi, arm)
            }
            LinuxAcBuildOutcome::Diagnosed {
                code,
                message,
                source_error,
            } => {
                return Ok(Err(CoreFailure {
                    stage: "lowering".into(),
                    code,
                    message,
                    extra: json!({
                        "module_manifest": module_manifest,
                        "closure_compare": closure,
                        "source_error": source_error,
                    }),
                }));
            }
            LinuxAcBuildOutcome::Error { code, message } => {
                let stage = {
                    let tr = trace.borrow();
                    if code == "mn.admit.isa" {
                        "emit".to_owned()
                    } else if tr.last_stage.is_empty() {
                        "lowering".to_owned()
                    } else {
                        tr.last_stage.clone()
                    }
                };
                return Ok(Err(CoreFailure {
                    stage,
                    code,
                    message,
                    extra: json!({
                        "module_manifest": module_manifest,
                        "closure_compare": closure,
                    }),
                }));
            }
        };
        let link = link.expect("checked above");
        let elf_bytes = match std::fs::read(&staged_elf) {
            Ok(bytes) => bytes,
            Err(err) => {
                return Ok(Err(CoreFailure {
                    stage: "publish.read".into(),
                    code: "elf.read".into(),
                    message: format!("read staged ELF {}: {err}", staged_elf.display()),
                    extra: json!({
                        "module_manifest": module_manifest,
                        "closure_compare": closure,
                    }),
                }));
            }
        };
        if !is_elf64_aarch64_le(&elf_bytes) {
            return Ok(Err(CoreFailure {
                stage: "publish.elf".into(),
                code: "elf.machine".into(),
                message: "staged output is not a little-endian ELF64 AArch64 image".into(),
                extra: json!({
                    "module_manifest": module_manifest,
                    "closure_compare": closure,
                }),
            }));
        }
        let elf_blake3 = blake3::hash(&elf_bytes);
        let arm_digest = link.arm_digest().map(|h| h.to_hex().to_string());
        if let Some(arm) = &arm_digest {
            if arm != &elf_blake3.to_hex().to_string() {
                return Ok(Err(CoreFailure {
                    stage: "publish.elf".into(),
                    code: "elf.credential_mismatch".into(),
                    message: "published ELF digest differs from the link credential".into(),
                    extra: json!({
                        "module_manifest": module_manifest,
                        "closure_compare": closure,
                        "elf_blake3": elf_blake3.to_hex().to_string(),
                        "link_arm_digest": arm_digest,
                    }),
                }));
            }
        } else {
            return Ok(Err(CoreFailure {
                stage: "publish.elf".into(),
                code: "elf.credential_missing".into(),
                message: "link outcome carries no admitted ARM digest".into(),
                extra: json!({
                    "module_manifest": module_manifest,
                    "closure_compare": closure,
                }),
            }));
        }
        let receipt = std::fs::read(&link.receipt_path).ok();
        let final_trace = trace.borrow().clone();
        Ok(Ok(DirectAcArtifact {
            source_commit: source_commit.clone(),
            source_dirty,
            target,
            abi,
            arm,
            lang_error,
            module_manifest,
            closure_compare: closure,
            authorization: json!({
                "requested_caps": requested,
                "granted_caps": final_trace.granted_caps,
                "host_imports": final_trace.host_imports,
                "age_caps": false,
            }),
            runtime_path: runtime.display().to_string(),
            runtime_blake3: runtime_blake3.clone(),
            elf_bytes,
            stages_ms: stage_times.borrow().clone(),
            trace_json: trace_json(&final_trace),
            link_receipt: receipt,
            arm_digest,
            units: final_trace.unit_count,
            total_ms: started.elapsed().as_millis() as u64,
        }))
    })();

    match result {
        Ok(Ok(mut artifact)) => {
            let _ = cleanup_dir(work_root);
            artifact.total_ms = started.elapsed().as_millis() as u64;
            Ok(artifact)
        }
        Ok(Err(failure)) => {
            let auth = Some(json!({
                "requested_caps": requested,
                "granted_caps": trace.borrow().granted_caps,
                "host_imports": trace.borrow().host_imports,
                "age_caps": false,
            }));
            Err(refusal_from_parts(
                work_root,
                started,
                source_commit,
                source_dirty,
                runtime,
                Some(runtime_blake3),
                &stage_times,
                &trace,
                auth,
                failure,
            ))
        }
        Err(()) => Err(refusal_from_parts(
            work_root,
            started,
            source_commit,
            source_dirty,
            runtime,
            Some(runtime_blake3),
            &stage_times,
            &trace,
            Some(json!({"requested_caps": requested})),
            CoreFailure {
                stage: "internal".into(),
                code: "internal".into(),
                message: "direct AC builder returned early".into(),
                extra: json!({}),
            },
        )),
    }
}

/// Run the independent Spark direct-AC probe. Returns the process exit code.
/// Success publishes the complete ELF + record; every failure removes
/// semi-finished products, writes only a failure record, and returns nonzero.
pub fn run(root: PathBuf) -> i32 {
    let started = Instant::now();
    if let Err(err) = is_new_or_empty_dir(&root) {
        eprintln!("{err}");
        return 2;
    }
    let runtime = std::env::var_os("ACE_AAC_COLLECTIONS_LIB")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute() && p.is_file())
        .unwrap_or_default();
    let record_path = root.join("direct-ac-record.json");
    let failure_path = root.join("direct-ac-failure.json");
    let staged_root = root.join(".stage-1448");
    let final_elf = root.join("aac-gen1-direct.elf");
    let started_ms = started.elapsed().as_millis() as u64;

    let failure = |refusal: DirectAcRefusal| -> i32 {
        let _ = cleanup_dir(&staged_root);
        let mut record = json!({
            "schema": RECORD_SCHEMA,
            "status": "refused",
            "source_commit": refusal.source_commit,
            "source_dirty": refusal.source_dirty,
            "compile_path": "direct-ac",
            "codegen_backend": "cranelift",
            "target": "aarch64-unknown-linux-gnu",
            "failure_stage": refusal.stage,
            "code": refusal.code,
            "message": refusal.message,
            "stages_ms": refusal.stages_ms,
            "stage_trace": refusal.trace_json,
            "total_ms": refusal.total_ms,
            "initial_ms": started_ms,
            "probe": current_exe_identity(),
            "runtime": refusal.runtime,
            "budgets": budget_json(),
        });
        if let (Value::Object(base), Value::Object(more)) = (&mut record, &refusal.extra) {
            for (k, v) in more {
                base.insert(k.clone(), v.clone());
            }
        }
        if let Some(manifest) = refusal.module_manifest {
            if let Value::Object(base) = &mut record {
                base.insert("module_manifest".into(), manifest);
            }
        }
        if let Some(close) = refusal.closure_compare {
            if let Value::Object(base) = &mut record {
                base.insert("closure_compare".into(), close);
            }
        }
        if let Some(auth) = refusal.authorization {
            if let Value::Object(base) = &mut record {
                base.insert("authorization".into(), auth);
            }
        }
        let write_error = write_json_atomic(&failure_path, &record).err();
        if let Some(err) = write_error {
            eprintln!("write failure record: {err}");
        }
        eprintln!(
            "SPARK-COMPILE REFUSED [{}] {}: {}",
            refusal.stage, refusal.code, refusal.message
        );
        1
    };

    let artifact = match build_direct_ac(&staged_root, &runtime) {
        Ok(artifact) => artifact,
        Err(refusal) => return failure(refusal),
    };
    let receipt_dest = root.join("aac-gen1-direct.link.txt");
    let receipt_summary = artifact.link_receipt.as_ref().map(|bytes| {
        json!({
            "source_path": receipt_dest.display().to_string(),
            "path": receipt_dest.display().to_string(),
            "bytes": bytes.len(),
            "blake3": blake3::hash(bytes).to_hex().to_string(),
            "sha256": sha256_hex(bytes),
        })
    });
    let receipt_excerpt = artifact.link_receipt.as_ref().map(|bytes| {
        let text = String::from_utf8_lossy(bytes);
        let mut out = String::new();
        for line in text.lines().take(24) {
            out.push_str(line);
            out.push('\n');
        }
        if out.len() > 4000 {
            out.truncate(4000);
        }
        out
    });
    let elf_blake3 = blake3::hash(&artifact.elf_bytes);
    let source_text = format!(
        "schema={RECORD_SCHEMA}\nsource_commit={}\nsource_dirty={:?}\ninput_digest={}\nassembled_digest={}\ntarget={}\nruntime_blake3={}\nelf_blake3={}\nelf_sha256={}\n",
        artifact.source_commit,
        artifact.source_dirty,
        artifact
            .module_manifest
            .get("input_digest")
            .and_then(Value::as_str)
            .unwrap_or(""),
        artifact
            .module_manifest
            .get("assembled_digest")
            .and_then(Value::as_str)
            .unwrap_or(""),
        artifact.target,
        artifact.runtime_blake3,
        elf_blake3.to_hex(),
        sha256_hex(&artifact.elf_bytes),
    );
    let publish_start = Instant::now();
    if let Some(bytes) = &artifact.link_receipt {
        if let Err(err) = std::fs::write(&receipt_dest, bytes) {
            let _ = cleanup_dir(&staged_root);
            let _ = std::fs::remove_file(&final_elf);
            return failure(DirectAcRefusal {
                stage: "publish".into(),
                code: "publish.receipt".into(),
                message: format!("publish link receipt {}: {err}", receipt_dest.display()),
                stages_ms: artifact.stages_ms.clone(),
                trace_json: artifact.trace_json.clone(),
                module_manifest: Some(artifact.module_manifest.clone()),
                closure_compare: Some(artifact.closure_compare.clone()),
                authorization: Some(artifact.authorization.clone()),
                runtime: json!({"path": artifact.runtime_path, "blake3": artifact.runtime_blake3}),
                source_commit: artifact.source_commit.clone(),
                source_dirty: artifact.source_dirty,
                total_ms: started.elapsed().as_millis() as u64,
                extra: json!({}),
            });
        }
    }
    if let Err(err) = std::fs::write(&final_elf, &artifact.elf_bytes) {
        let _ = std::fs::remove_file(&receipt_dest);
        return failure(DirectAcRefusal {
            stage: "publish".into(),
            code: "publish.elf".into(),
            message: format!("publish ELF {}: {err}", final_elf.display()),
            stages_ms: artifact.stages_ms.clone(),
            trace_json: artifact.trace_json.clone(),
            module_manifest: Some(artifact.module_manifest.clone()),
            closure_compare: Some(artifact.closure_compare.clone()),
            authorization: Some(artifact.authorization.clone()),
            runtime: json!({"path": artifact.runtime_path, "blake3": artifact.runtime_blake3}),
            source_commit: artifact.source_commit.clone(),
            source_dirty: artifact.source_dirty,
            total_ms: started.elapsed().as_millis() as u64,
            extra: json!({}),
        });
    }
    let mut stages_snapshot = artifact.stages_ms.clone();
    stages_snapshot.insert("publish".into(), publish_start.elapsed().as_millis() as u64);
    let record = json!({
        "schema": RECORD_SCHEMA,
        "status": "ready",
        "source_commit": artifact.source_commit.clone(),
        "source_dirty": artifact.source_dirty,
        "compile_path": "direct-ac",
        "codegen_backend": "cranelift",
        "runtime_generation": {"a2r": false, "rustc": false},
        "target": artifact.target,
        "abi": artifact.abi,
        "arm": artifact.arm,
        "lang_error": artifact.lang_error,
        "module_manifest": artifact.module_manifest,
        "closure_compare": artifact.closure_compare,
        "runtime": {
            "path": artifact.runtime_path.clone(),
            "blake3": artifact.runtime_blake3.clone(),
        },
        "tools": {
            "probe": current_exe_identity(),
            "linker": linker_identity(),
            "frontend": "ace-core/source packages AC assembly",
            "lowering": "ace-lowering shared MIR",
            "codegen": "cranelift (ARM64 ELF objects)",
        },
        "authorization": artifact.authorization,
        "link_credentials": {
            "receipt": receipt_summary,
            "receipt_path": receipt_dest.display().to_string(),
            "receipt_excerpt": receipt_excerpt,
            "arm_digest": artifact.arm_digest,
            "elf_path": final_elf.display().to_string(),
        },
        "elf": {
            "path": final_elf.display().to_string(),
            "bytes": artifact.elf_bytes.len(),
            "blake3": elf_blake3.to_hex().to_string(),
            "sha256": sha256_hex(&artifact.elf_bytes),
        },
        "failure_stage": null,
        "budgets": budget_json(),
        "stage_trace": artifact.trace_json,
        "units": artifact.units,
        "stages_ms": stages_snapshot,
        "publish_ms": publish_start.elapsed().as_millis() as u64,
        "total_ms": started.elapsed().as_millis() as u64,
        "source_record_text": source_text,
    });
    let write_result: Result<(), std::io::Error> = write_json_atomic(&record_path, &record);
    if let Err(err) = write_result {
        let _ = std::fs::remove_file(&final_elf);
        let _ = std::fs::remove_file(&receipt_dest);
        let _ = std::fs::remove_file(&record_path);
        return failure(DirectAcRefusal {
            stage: "publish".into(),
            code: "publish.record".into(),
            message: format!("publish probe record: {err}"),
            stages_ms: artifact.stages_ms.clone(),
            trace_json: artifact.trace_json.clone(),
            module_manifest: Some(artifact.module_manifest.clone()),
            closure_compare: Some(artifact.closure_compare.clone()),
            authorization: Some(artifact.authorization.clone()),
            runtime: json!({"path": artifact.runtime_path, "blake3": artifact.runtime_blake3}),
            source_commit: artifact.source_commit.clone(),
            source_dirty: artifact.source_dirty,
            total_ms: started.elapsed().as_millis() as u64,
            extra: json!({}),
        });
    }
    println!(
        "SPARK-COMPILE READY elf={} bytes={} modules={} assembled={} total_ms={}",
        final_elf.display(),
        artifact.elf_bytes.len(),
        artifact
            .module_manifest
            .get("input_module_count")
            .and_then(Value::as_u64)
            .unwrap_or(0),
        artifact
            .module_manifest
            .get("assembled_module_count")
            .and_then(Value::as_u64)
            .unwrap_or(0),
        started.elapsed().as_millis()
    );
    0
}

#[cfg(test)]
mod grant_tests {
    use super::*;

    #[test]
    fn requests_only_narrow_and_use_canonical_order() {
        assert_eq!(
            canonical_caps(Some("platform.mem, platform.clock, platform.mem")).unwrap(),
            ["platform.clock", "platform.mem"]
        );
        assert!(canonical_caps(Some(" ")).unwrap().is_empty());
        assert!(canonical_caps(Some("platform.clock,not.a.capability")).is_err());
    }
}
