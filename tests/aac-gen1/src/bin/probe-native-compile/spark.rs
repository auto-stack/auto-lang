//! PLAN-1448 T-01/T-02: Spark ARM64 direct AC probe path.
//!
//! The legacy single-positional invocation stays byte-for-byte compatible:
//! it probes the in-process AC(mn) lower and reports the named refusal.
//! This module owns the independent `--spark-compile <new-absolute-dir>`
//! argument: the same `semantic_modules()` + semantic driver closure is
//! assembled and checked with the AC front end, lowered through the shared
//! MIR, emitted by Cranelift as Linux ARM64 ELF objects, and linked with
//! the real LLD and collections runtime. It never invokes A2R or rustc to
//! generate the Gen1 executable.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

use ace_aac_gen1_conformance::COMPILE_DRIVER_SOURCE;
use ace_aac_syntax_conformance::{semantic_modules, BUDGET};
use ace_core::source::packages::{
    AssemblyBackend, PackageAssemblyContext, ProviderChoice, TargetOs,
};
use ace_native::linux_lang::{
    build_stdlib_ac_linux_for_target_traced, DirectAcTrace, LinuxAcBuildOutcome,
};
use ace_native::mn_target::TargetDesc;
use ace_source_query::modules::packages::{
    assemble_stdlib_sys_inputs, compile_assembled_aggregates_inputs,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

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
pub(crate) fn requested_caps() -> Result<Vec<String>, String> {
    let Some(raw) = std::env::var_os("AAC1448_REQUEST_CAPS") else {
        return Ok(REQUESTED_CAPS.iter().map(|s| (*s).to_owned()).collect());
    };
    let raw = raw.to_string_lossy();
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
    Ok(out)
}

fn trace_json(trace: &DirectAcTrace) -> Value {
    json!({
        "last_stage": trace.last_stage,
        "requested_caps": trace.requested_caps,
        "granted_caps": trace.granted_caps,
        "host_imports": trace.host_imports,
        "unit_count": trace.unit_count,
        "lowering_ms": trace.lowering_ms,
        "authorize_ms": trace.authorize_ms,
        "units_admit_ms": trace.units_admit_ms,
        "emit_ms": trace.emit_ms,
        "link_ms": trace.link_ms,
    })
}
fn budget_json() -> Value {
    json!({
        "front_budget": format!("{:?}", ace_aac_syntax_conformance::BUDGET),
        "max_input_bytes": ace_native::config::MAX_INPUT_BYTES,
        "max_verify_analysis_bytes": ace_av_core::contract::MAX_VERIFY_ANALYSIS_BYTES,
        "max_link_input_bytes": ace_native::config::MAX_LINK_INPUT_BYTES,
        "age_capability_claimed": false,
    })
}

pub(crate) fn is_elf64_aarch64_le(bytes: &[u8]) -> bool {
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

pub(crate) fn closure_compare() -> Value {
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

pub(crate) fn is_new_or_empty_dir(path: &Path) -> Result<(), String> {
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

/// Run the independent Spark direct-AC probe. Returns the process exit code.
/// Success publishes the complete ELF + record; every failure removes
/// semi-finished products, writes only a failure record, and returns nonzero.
pub fn run(root: PathBuf) -> i32 {
    let started = Instant::now();
    let (source_commit, source_dirty) = source_identity();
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
    let staged = root.join(".stage-1448");
    let workdir = staged.join("link");
    let staged_elf = staged.join("aac-gen1-direct.elf");
    let final_elf = root.join("aac-gen1-direct.elf");
    let started_ms = started.elapsed().as_millis() as u64;

    let stage_times = std::cell::RefCell::new(BTreeMap::<String, u64>::new());
    let trace = std::cell::RefCell::new(DirectAcTrace::default());
    let failure = |stage: &str, code: &str, message: &str, extra: Value| -> i32 {
        let _ = cleanup_dir(&staged);
        let trace_now = trace.borrow().clone();
        let mut record = json!({
            "schema": RECORD_SCHEMA,
            "status": "refused",
            "source_commit": source_commit,
            "source_dirty": source_dirty,
            "compile_path": "direct-ac",
            "codegen_backend": "cranelift",
            "target": "aarch64-unknown-linux-gnu",
            "failure_stage": stage,
            "code": code,
            "message": message,
            "stages_ms": stage_times.borrow().clone(),
            "stage_trace": trace_json(&trace_now),
            "total_ms": started.elapsed().as_millis() as u64,
            "initial_ms": started_ms,
            "probe": current_exe_identity(),
            "runtime": {
                "path": runtime.display().to_string(),
                "blake3": if runtime.as_os_str().is_empty() { None } else { ace_native::collections_runtime::file_hash(&runtime).ok() },
            },
            "budgets": budget_json(),
        });
        if let (Value::Object(base), Value::Object(more)) = (&mut record, extra) {
            for (k, v) in more {
                base.insert(k, v);
            }
        }
        let write_error = write_json_atomic(&failure_path, &record).err();
        if let Some(err) = write_error {
            eprintln!("write failure record: {err}");
        }
        eprintln!("SPARK-COMPILE REFUSED [{stage}] {code}: {message}");
        1
    };

    if runtime.as_os_str().is_empty() {
        return failure(
            "runtime",
            "runtime.env",
            "ACE_AAC_COLLECTIONS_LIB must name an absolute existing collections runtime archive",
            json!({}),
        );
    }
    let requested = match requested_caps() {
        Ok(caps) => caps,
        Err(err) => return failure("authorization", "caps.request", &err, json!({})),
    };

    // Closure comparison and AC assembly + check.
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
        return failure(
            "closure_compare",
            "closure.assembly",
            &closure
                .get("error")
                .and_then(Value::as_str)
                .unwrap_or("closure assembly failed"),
            json!({
                "module_manifest": {
                    "input_module_count": files.len(),
                    "input_digest": input_digest.to_hex().to_string(),
                },
                "closure_compare": closure,
            }),
        );
    }
    let asm_start = Instant::now();
    let mut ctx =
        PackageAssemblyContext::new(AssemblyBackend::Ac, ProviderChoice::Auto, TargetOs::Linux);
    let inputs = match assemble_stdlib_sys_inputs(&files, "app::main", &mut ctx) {
        Ok(inputs) => inputs,
        Err(err) => {
            return failure(
                "assemble",
                "assemble.refused",
                &err,
                json!({
                    "module_manifest": {
                        "input_module_count": files.len(),
                        "input_digest": input_digest.to_hex().to_string(),
                    },
                    "closure_compare": closure,
                }),
            )
        }
    };
    let assembled_digest = digest_assembled(&inputs);
    stage_times
        .borrow_mut()
        .insert("assemble".into(), asm_start.elapsed().as_millis() as u64);
    let check_start = Instant::now();
    let product = match compile_assembled_aggregates_inputs(&inputs, "app::main", BUDGET, &ctx) {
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
            return failure(
                "check",
                &code,
                &message,
                json!({
                    "module_manifest": {
                        "input_module_count": files.len(),
                        "input_digest": input_digest.to_hex().to_string(),
                        "assembled_module_count": inputs.len(),
                        "assembled_digest": assembled_digest.to_hex().to_string(),
                    },
                    "closure_compare": closure,
                }),
            );
        }
    };
    stage_times
        .borrow_mut()
        .insert("check".into(), check_start.elapsed().as_millis() as u64);

    let runtime_blake3 = match ace_native::collections_runtime::file_hash(&runtime) {
        Ok(h) => h,
        Err(err) => {
            return failure(
                "runtime",
                "runtime.identity",
                &format!("{err:?}"),
                json!({
                    "module_manifest": {
                        "input_module_count": files.len(),
                        "input_digest": input_digest.to_hex().to_string(),
                        "assembled_module_count": inputs.len(),
                        "assembled_digest": assembled_digest.to_hex().to_string(),
                    },
                    "closure_compare": closure,
                    "authorization": {"requested_caps": requested},
                }),
            )
        }
    };
    if let Err(err) = std::fs::create_dir_all(&staged) {
        return failure(
            "stage",
            "stage.create",
            &format!("{err}"),
            json!({
                "module_manifest": {
                    "input_module_count": files.len(),
                    "input_digest": input_digest.to_hex().to_string(),
                    "assembled_module_count": inputs.len(),
                    "assembled_digest": assembled_digest.to_hex().to_string(),
                },
                "closure_compare": closure,
            }),
        );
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
        build_stdlib_ac_linux_for_target_traced(
            TargetDesc::LINUX_AARCH64,
            &product.compiled.checked,
            "main",
            &caps,
            &workdir,
            &staged_elf,
            &runtime,
            snapshot,
            0x1448,
            &mut trace_guard,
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
                return failure(
                    "link",
                    "link.missing_credentials",
                    "Ready outcome carries no in-process ARM link credentials",
                    json!({
                        "module_manifest": {
                            "input_module_count": files.len(),
                            "input_digest": input_digest.to_hex().to_string(),
                            "assembled_module_count": inputs.len(),
                            "assembled_digest": assembled_digest.to_hex().to_string(),
                        },
                        "closure_compare": closure,
                        "authorization": {"requested_caps": requested},
                        "reported_elf_path": elf_path,
                    }),
                );
            }
            (lang_error, link, target, abi, arm)
        }
        LinuxAcBuildOutcome::Diagnosed {
            code,
            message,
            source_error,
        } => {
            return failure(
                "lowering",
                &code,
                &message,
                json!({
                    "module_manifest": {
                        "input_module_count": files.len(),
                        "input_digest": input_digest.to_hex().to_string(),
                        "assembled_module_count": inputs.len(),
                        "assembled_digest": assembled_digest.to_hex().to_string(),
                    },
                    "closure_compare": closure,
                    "authorization": {"requested_caps": requested},
                    "source_error": source_error,
                }),
            )
        }
        LinuxAcBuildOutcome::Error { code, message } => {
            let stage = {
                let tr = trace.borrow();
                if tr.last_stage.is_empty() {
                    "lowering".to_owned()
                } else {
                    tr.last_stage.clone()
                }
            };
            return failure(
                &stage,
                &code,
                &message,
                json!({
                    "module_manifest": {
                        "input_module_count": files.len(),
                        "input_digest": input_digest.to_hex().to_string(),
                        "assembled_module_count": inputs.len(),
                        "assembled_digest": assembled_digest.to_hex().to_string(),
                    },
                    "closure_compare": closure,
                    "authorization": {"requested_caps": requested},
                }),
            );
        }
    };
    let link = link.expect("checked above");
    let elf_bytes = match std::fs::read(&staged_elf) {
        Ok(bytes) => bytes,
        Err(err) => {
            return failure(
                "publish.read",
                "elf.read",
                &format!("read staged ELF {}: {err}", staged_elf.display()),
                json!({
                    "module_manifest": {
                        "input_module_count": files.len(),
                        "input_digest": input_digest.to_hex().to_string(),
                        "assembled_module_count": inputs.len(),
                        "assembled_digest": assembled_digest.to_hex().to_string(),
                    },
                    "closure_compare": closure,
                    "authorization": {"requested_caps": requested},
                }),
            )
        }
    };
    if !is_elf64_aarch64_le(&elf_bytes) {
        return failure(
            "publish.elf",
            "elf.machine",
            "staged output is not a little-endian ELF64 AArch64 image",
            json!({
                "module_manifest": {
                    "input_module_count": files.len(),
                    "input_digest": input_digest.to_hex().to_string(),
                    "assembled_module_count": inputs.len(),
                    "assembled_digest": assembled_digest.to_hex().to_string(),
                },
                "closure_compare": closure,
                "authorization": {"requested_caps": requested},
            }),
        );
    }
    let elf_blake3 = blake3::hash(&elf_bytes);
    let arm_digest = link.arm_digest().map(|h| h.to_hex().to_string());
    if let Some(arm) = &arm_digest {
        if arm != &elf_blake3.to_hex().to_string() {
            return failure(
                "publish.elf",
                "elf.credential_mismatch",
                "published ELF digest differs from the link credential",
                json!({
                    "module_manifest": {
                        "input_module_count": files.len(),
                        "input_digest": input_digest.to_hex().to_string(),
                        "assembled_module_count": inputs.len(),
                        "assembled_digest": assembled_digest.to_hex().to_string(),
                    },
                    "closure_compare": closure,
                    "authorization": {"requested_caps": requested},
                    "elf_blake3": elf_blake3.to_hex().to_string(),
                    "link_arm_digest": arm_digest,
                }),
            );
        }
    } else {
        return failure(
            "publish.elf",
            "elf.credential_missing",
            "link outcome carries no admitted ARM digest",
            json!({
                "module_manifest": {
                    "input_module_count": files.len(),
                    "input_digest": input_digest.to_hex().to_string(),
                    "assembled_module_count": inputs.len(),
                    "assembled_digest": assembled_digest.to_hex().to_string(),
                },
                "closure_compare": closure,
                "authorization": {"requested_caps": requested},
            }),
        );
    }
    let receipt = std::fs::read(&link.receipt_path).ok();
    let receipt_dest = root.join("aac-gen1-direct.link.txt");
    let receipt_summary = receipt.as_ref().map(|bytes| {
        json!({
            "source_path": link.receipt_path.display().to_string(),
            "path": receipt_dest.display().to_string(),
            "bytes": bytes.len(),
            "blake3": blake3::hash(bytes).to_hex().to_string(),
            "sha256": sha256_hex(bytes),
        })
    });
    let receipt_excerpt = receipt.as_ref().map(|bytes| {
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
    let final_trace = trace.borrow().clone();
    let source_text = format!(
        "schema={RECORD_SCHEMA}\nsource_commit={source_commit}\nsource_dirty={source_dirty:?}\ninput_digest={}\nassembled_digest={}\ntarget={target}\nruntime_blake3={runtime_blake3}\nelf_blake3={}\nelf_sha256={}\n",
        input_digest.to_hex(),
        assembled_digest.to_hex(),
        elf_blake3.to_hex(),
        sha256_hex(&elf_bytes),
    );
    let publish_start = Instant::now();
    if let Some(bytes) = &receipt {
        if let Err(err) = std::fs::write(&receipt_dest, bytes) {
            return failure(
                "publish",
                "publish.receipt",
                &format!("publish link receipt {}: {err}", receipt_dest.display()),
                json!({
                    "module_manifest": {
                        "input_module_count": files.len(),
                        "input_digest": input_digest.to_hex().to_string(),
                        "assembled_module_count": inputs.len(),
                        "assembled_digest": assembled_digest.to_hex().to_string(),
                    },
                    "closure_compare": closure,
                }),
            );
        }
    }
    if let Err(err) = std::fs::rename(&staged_elf, &final_elf) {
        let _ = std::fs::remove_file(&receipt_dest);
        return failure(
            "publish",
            "publish.elf",
            &format!("publish ELF {}: {err}", final_elf.display()),
            json!({
                "module_manifest": {
                    "input_module_count": files.len(),
                    "input_digest": input_digest.to_hex().to_string(),
                    "assembled_module_count": inputs.len(),
                    "assembled_digest": assembled_digest.to_hex().to_string(),
                },
                "closure_compare": closure,
            }),
        );
    }
    if let Some(note) = cleanup_dir(&staged) {
        let _ = std::fs::remove_file(&final_elf);
        let _ = std::fs::remove_file(&receipt_dest);
        return failure(
            "publish",
            "publish.cleanup",
            &note,
            json!({
                "module_manifest": {
                    "input_module_count": files.len(),
                    "input_digest": input_digest.to_hex().to_string(),
                    "assembled_module_count": inputs.len(),
                    "assembled_digest": assembled_digest.to_hex().to_string(),
                },
                "closure_compare": closure,
            }),
        );
    }
    let mut stages_snapshot = stage_times.borrow().clone();
    stages_snapshot.insert("publish".into(), publish_start.elapsed().as_millis() as u64);
    let record = json!({
        "schema": RECORD_SCHEMA,
        "status": "ready",
        "source_commit": source_commit,
        "source_dirty": source_dirty,
        "compile_path": "direct-ac",
        "codegen_backend": "cranelift",
        "runtime_generation": {"a2r": false, "rustc": false},
        "target": target,
        "abi": abi,
        "arm": arm,
        "lang_error": lang_error,
        "module_manifest": {
            "input_module_count": files.len(),
            "input_digest": input_digest.to_hex().to_string(),
            "assembled_module_count": inputs.len(),
            "assembled_digest": assembled_digest.to_hex().to_string(),
        },
        "closure_compare": closure,
        "runtime": {
            "path": runtime.display().to_string(),
            "blake3": runtime_blake3,
        },
        "tools": {
            "probe": current_exe_identity(),
            "linker": linker_identity(),
            "frontend": "ace-core/source packages AC assembly",
            "lowering": "ace-lowering shared MIR",
            "codegen": "cranelift (ARM64 ELF objects)",
        },
        "authorization": {
            "requested_caps": requested,
            "granted_caps": final_trace.granted_caps,
            "host_imports": final_trace.host_imports,
            "age_caps": false,
        },
        "link_credentials": {
            "receipt": receipt_summary,
            "receipt_path": receipt_dest.display().to_string(),
            "receipt_excerpt": receipt_excerpt,
            "arm_digest": arm_digest,
            "elf_path": final_elf.display().to_string(),
        },
        "elf": {
            "path": final_elf.display().to_string(),
            "bytes": elf_bytes.len(),
            "blake3": elf_blake3.to_hex().to_string(),
            "sha256": sha256_hex(&elf_bytes),
        },
        "failure_stage": null,
        "budgets": budget_json(),
        "stage_trace": trace_json(&final_trace),
        "units": final_trace.unit_count,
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
        return failure(
            "publish",
            "publish.record",
            &format!("publish probe record: {err}"),
            json!({
                "module_manifest": {
                    "input_module_count": files.len(),
                    "input_digest": input_digest.to_hex().to_string(),
                    "assembled_module_count": inputs.len(),
                    "assembled_digest": assembled_digest.to_hex().to_string(),
                },
                "closure_compare": closure,
            }),
        );
    }
    println!(
        "SPARK-COMPILE READY elf={} bytes={} modules={} assembled={} total_ms={}",
        final_elf.display(),
        elf_bytes.len(),
        files.len(),
        inputs.len(),
        started.elapsed().as_millis()
    );
    0
}
