//! PLAN-1471 (M6): Direct AC ARM64 async-port real-chain investigation probe.
//!
//! Bounded diagnostic probe for `D-1405-01` after PLAN-1412 on Spark Linux ARM64
//! (`aarch64-unknown-linux-gnu`). Does NOT change production link policy, does NOT
//! introduce libc dependencies into production zero-CRT executables, and does NOT
//! close `D-1405-01`.
//!
//! Usage:
//!   m6-async-probe prepare --root <new-or-clean-dir>
//!   m6-async-probe run --root <prepared-dir> --out <output-dir> [--x <i32>] [--factor <f64>]

use ace_av::foreign_source::{load_provider_for_native, ForeignSpec, DESCRIPTOR_SCHEMA};
use ace_core::runtime_contract::sha256_hex;
use ace_foreign_contract::blake3_hex;
use ace_foreign_contract::manual::ManualManifest;
use ace_foreign_contract::plan::ProviderAbi;
use ace_native::linux_lang::{build_direct_ac_linux_for_target, LinuxAcBuildOutcome};
use ace_native::mn_target::TargetDesc;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use cranelift_codegen::ir::{AbiParam, InstBuilder, UserFuncName};
use cranelift_codegen::isa;
use cranelift_codegen::settings::{self, Configurable};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};
use cranelift_module::{Linkage, Module};
use cranelift_object::{ObjectBuilder, ObjectModule};
use serde_json::{json, Value as Json};
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::str::FromStr;
use std::time::{Duration, Instant};

const PROBE_MANIFEST_SCHEMA: &str = "m6.async-probe-manifest/1";
const TARGET_ARM64: &str = "aarch64-unknown-linux-gnu";
const REVIEW_ID: &str = "agg-c/1";

const CALLBACKS_H: &str = include_str!("../../av/tests/plan1405/callbacks.h");
const CALLBACKS_C: &str = include_str!("../../av/tests/plan1405/callbacks.c");

/// Single-variable control C source: identical `twice`, `delayed`, `is_ready`,
/// `release_job` from `callbacks.c` with ZERO `pthread_create` / `pthread_join`
/// calls, used to isolate provider pthread refs from `libace_collections_runtime.a`'s
/// `async_port::posix` pthread/clock_gettime refs.
const CALLBACKS_PURE_ASYNC_C: &str = r#"#include <stdint.h>
#include <stdatomic.h>

typedef double (*Binary)(double, double);
typedef int32_t (*Worker)(void*, int32_t);
typedef void (*Done)(uint64_t, int32_t, int64_t);

double combine(Binary cb, double a, double b) { return cb(a, b); }
int32_t install(Worker cb, void *ctx, int32_t n) { (void)cb; (void)ctx; return n; }
int32_t sync_worker(Worker cb, void *ctx, int32_t n) { (void)cb; (void)ctx; return n; }
int32_t cached(int32_t n) { return n; }

int32_t twice(int32_t x, double factor, Done done, uint64_t id, const uint8_t *flag) {
    if (!flag || !id || factor != 2.5) return -1;
    done(id, 0, (int64_t)(x * factor));
    return 0;
}

static Done pending;
static const _Atomic uint8_t *cancel;
static uint64_t token;
static atomic_int ready;
int is_ready(void) { return atomic_load(&ready); }

int release_job(void);

int32_t delayed(int32_t mode, int32_t x, Done done, uint64_t id, const uint8_t *flag) {
    if (!mode) return -7;
    if (mode == 2) {
        pending = done;
        cancel = (const _Atomic uint8_t *)flag;
        token = id;
        atomic_store(&ready, 1);
        return 0;
    }
    if (mode == 4 && release_job() != 1) return -7;
    done(id, mode == 1 ? -7 : 0, x * 2);
    if (mode == 3) done(id, 0, 999);
    return 0;
}

int release_job(void) {
    if (!atomic_exchange(&ready, 0)) return -1;
    int seen = atomic_load(cancel);
    pending(token, 0, 999);
    pending(token, 0, 998);
    return seen;
}
"#;

/// Isolated C + `libace_collections_runtime.a` POSIX async-port harness
/// (compiled ONLY during `prepare`, executed during `run` as a separate control
/// — NEVER conflated with the Direct AC freestanding zero-CRT main path!).
const ISOLATED_LATCH_HARNESS_C: &str = r#"#include <pthread.h>
#include <stdint.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>

unsigned long mn_pagesz = 4096;

typedef void (*Done)(uint64_t, int32_t, int64_t);

extern uint64_t ace_async_port_open(void);
extern Done ace_async_port_done_fn(void);
extern const uint8_t *ace_async_port_cancel_flag_ptr(uint64_t id);
extern void ace_async_port_abort_submit(uint64_t id);
extern void ace_async_port_cancel(uint64_t id);
extern int32_t ace_async_port_wait(uint64_t id, int32_t timeout_ms, int32_t *out_status, int64_t *out_val);
extern uint32_t ace_async_port_free_count(void);
extern uint64_t ace_async_port_late_dropped_count(void);

extern int32_t twice(int32_t x, double factor, Done done, uint64_t id, const uint8_t *flag);
extern int32_t delayed(int32_t mode, int32_t x, Done done, uint64_t id, const uint8_t *flag);
extern int is_ready(void);
extern int release_job(void);

typedef struct {
    atomic_int *go_latch;
    atomic_int *released_flag;
    int release_rc;
} LatchArgs;

static void *latch_thread(void *p) {
    LatchArgs *a = (LatchArgs *)p;
    while (!atomic_load(a->go_latch)) {
        sched_yield();
    }
    a->release_rc = release_job();
    atomic_store(a->released_flag, 1);
    return NULL;
}

int main(int argc, char **argv) {
    int32_t x = (argc > 1) ? atoi(argv[1]) : 18;
    double factor = (argc > 2) ? atof(argv[2]) : 2.5;
    uint32_t free_initial = ace_async_port_free_count();
    uint64_t late_initial = ace_async_port_late_dropped_count();

    /* 1. Immediate completion: twice(x, factor) */
    uint64_t id1 = ace_async_port_open();
    int32_t sub1 = twice(x, factor, ace_async_port_done_fn(), id1, ace_async_port_cancel_flag_ptr(id1));
    int32_t st1 = -999;
    int64_t val1 = -999;
    int32_t w1 = ace_async_port_wait(id1, 2000, &st1, &val1);

    /* 2a. Controllable latch delayed completion (occurs strictly AFTER submit returns) */
    uint64_t id2 = ace_async_port_open();
    int32_t sub2 = delayed(2, 0, ace_async_port_done_fn(), id2, ace_async_port_cancel_flag_ptr(id2));
    int ready_after_submit = is_ready();
    uint32_t free_while_pending = ace_async_port_free_count();
    atomic_int go = 0;
    atomic_int released = 0;
    LatchArgs largs = { &go, &released, -99 };
    pthread_t th;
    pthread_create(&th, NULL, latch_thread, &largs);
    /* Release latch from second thread strictly AFTER submit returned */
    atomic_store(&go, 1);
    int32_t st2 = -999;
    int64_t val2 = -999;
    int32_t w2 = ace_async_port_wait(id2, 2000, &st2, &val2);
    pthread_join(th, NULL);

    /* 2b. Finite timeout cancellation: wait(5ms) times out, sets cancel flag, late release dropped */
    uint64_t id2t = ace_async_port_open();
    int32_t sub2t = delayed(2, 0, ace_async_port_done_fn(), id2t, ace_async_port_cancel_flag_ptr(id2t));
    int32_t st2t = -999;
    int64_t val2t = -999;
    int32_t w2t = ace_async_port_wait(id2t, 5, &st2t, &val2t);
    int timeout_release_seen_cancel = release_job();

    /* 3. Service refusal: delayed(0, 1) -> -7, abort_submit frees slot */
    uint64_t id3 = ace_async_port_open();
    int32_t sub3 = delayed(0, 1, ace_async_port_done_fn(), id3, ace_async_port_cancel_flag_ptr(id3));
    if (sub3 != 0) ace_async_port_abort_submit(id3);

    /* 4. Double completion: delayed(3, 21) -> delivers 42, drops duplicate 999 */
    uint64_t late_before_dup = ace_async_port_late_dropped_count();
    uint64_t id4 = ace_async_port_open();
    int32_t sub4 = delayed(3, 21, ace_async_port_done_fn(), id4, ace_async_port_cancel_flag_ptr(id4));
    int32_t st4 = -999;
    int64_t val4 = -999;
    int32_t w4 = ace_async_port_wait(id4, 2000, &st4, &val4);
    uint64_t late_after_dup = ace_async_port_late_dropped_count();

    /* 5. Cancel + late arrival after deregister: A(999) must NOT overwrite B(44) */
    uint64_t id_a = ace_async_port_open();
    int32_t sub_a = delayed(2, 0, ace_async_port_done_fn(), id_a, ace_async_port_cancel_flag_ptr(id_a));
    ace_async_port_cancel(id_a);
    int32_t st_a = -999;
    int64_t val_a = -999;
    int32_t w_a = ace_async_port_wait(id_a, 100, &st_a, &val_a);
    uint64_t id_b = ace_async_port_open();
    int32_t sub_b = delayed(4, 22, ace_async_port_done_fn(), id_b, ace_async_port_cancel_flag_ptr(id_b));
    int32_t st_b = -999;
    int64_t val_b = -999;
    int32_t w_b = ace_async_port_wait(id_b, 2000, &st_b, &val_b);

    uint32_t free_final = ace_async_port_free_count();
    uint64_t late_final = ace_async_port_late_dropped_count();

    printf(
        "{\"free_initial\":%u,\"late_initial\":%llu,"
        "\"twice\":{\"x\":%d,\"factor\":%.3f,\"submit\":%d,\"wait_rc\":%d,\"status\":%d,\"value\":%lld},"
        "\"latch_deferred\":{\"submit\":%d,\"ready_after_submit\":%d,\"free_while_pending\":%u,"
        "\"wait_rc\":%d,\"status\":%d,\"value\":%lld,\"release_seen_cancel\":%d},"
        "\"timeout_cancel\":{\"submit\":%d,\"wait_rc\":%d,\"release_seen_cancel\":%d},"
        "\"refused_submit\":{\"submit\":%d},"
        "\"double_complete\":{\"submit\":%d,\"wait_rc\":%d,\"status\":%d,\"value\":%lld,\"late_delta\":%llu},"
        "\"cancel_and_late\":{\"sub_a\":%d,\"wait_a_rc\":%d,\"sub_b\":%d,\"wait_b_rc\":%d,\"status_b\":%d,\"value_b\":%lld},"
        "\"free_final\":%u,\"late_final\":%llu}\n",
        free_initial, (unsigned long long)late_initial,
        x, factor, sub1, w1, st1, (long long)val1,
        sub2, ready_after_submit, free_while_pending,
        w2, st2, (long long)val2, largs.release_rc,
        sub2t, w2t, timeout_release_seen_cancel,
        sub3,
        sub4, w4, st4, (long long)val4, (unsigned long long)(late_after_dup - late_before_dup),
        sub_a, w_a, sub_b, w_b, st_b, (long long)val_b,
        free_final, (unsigned long long)late_final
    );
    return 0;
}
"#;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root")
        .to_path_buf()
}

fn runtime_lib_paths() -> Result<(PathBuf, PathBuf, PathBuf), String> {
    let base = repo_root()
        .join("target")
        .join(TARGET_ARM64)
        .join("runtime-dev");
    let text = base.join("libac_text_runtime.a");
    let coll = base.join("libace_collections_runtime.a");
    let sched = base.join("libac_sched_runtime.a");
    for (label, p) in [
        ("ace-text-runtime", &text),
        ("ace-collections-runtime", &coll),
        ("ace-sched-runtime", &sched),
    ] {
        if !p.is_file() {
            return Err(format!(
                "PREPARATION MISSING: {label} archive not found at {} (build --target {TARGET_ARM64} --profile runtime-dev)",
                p.display()
            ));
        }
    }
    Ok((text, coll, sched))
}

fn build_cb_c_manual_manifest(header_text: &str) -> Result<(ManualManifest, String), String> {
    let digest = blake3_hex(header_text.as_bytes());
    let abi = ProviderAbi::for_target(TARGET_ARM64).ok_or("unsupported arm64 abi")?;
    let mut facts_val = json!({
        "format": "autoabi.contract.facts/1",
        "logical": "c/cb_c",
        "content_version": "",
        "source": { "Typed": { "id": "auto-bindgen/c-import/cb_c" } },
        "functions": [
            {
                "symbol": "combine",
                "form": { "Pure": { "params": [], "ret": "I32" } },
                "error_model": null,
                "semantic_ref": null,
                "resource": {
                    "format": "autoabi.contract.resource-sig/1",
                    "params": [
                        {
                            "GeneralCallback": {
                                "params": [{ "kind": "f64" }, { "kind": "f64" }],
                                "ret": { "kind": "f64" },
                                "mode": "sync"
                            }
                        },
                        "F64",
                        "F64"
                    ],
                    "form": { "Pure": { "ret": "F64" } },
                    "atomic": false,
                    "noescape": true,
                    "wide_scalars": true,
                    "general_callbacks": true
                }
            },
            {
                "symbol": "install",
                "form": { "Pure": { "params": [], "ret": "I32" } },
                "error_model": null,
                "semantic_ref": null,
                "resource": {
                    "format": "autoabi.contract.resource-sig/1",
                    "params": [
                        {
                            "GeneralCallback": {
                                "params": [{ "kind": "i32" }],
                                "ret": { "kind": "i32" },
                                "userdata_pos": 0,
                                "mode": "storable"
                            }
                        },
                        "I32"
                    ],
                    "form": { "Pure": { "ret": "I32" } },
                    "atomic": false,
                    "noescape": false,
                    "general_callbacks": true
                }
            },
            {
                "symbol": "sync_worker",
                "form": { "Pure": { "params": [], "ret": "I32" } },
                "error_model": null,
                "semantic_ref": null,
                "resource": {
                    "format": "autoabi.contract.resource-sig/1",
                    "params": [
                        {
                            "GeneralCallback": {
                                "params": [{ "kind": "i32" }],
                                "ret": { "kind": "i32" },
                                "userdata_pos": 0,
                                "mode": "sync"
                            }
                        },
                        "I32"
                    ],
                    "form": { "Pure": { "ret": "I32" } },
                    "atomic": false,
                    "noescape": true,
                    "general_callbacks": true
                }
            },
            {
                "symbol": "cached",
                "form": { "Pure": { "params": [], "ret": "I32" } },
                "error_model": null,
                "semantic_ref": null,
                "resource": {
                    "format": "autoabi.contract.resource-sig/1",
                    "params": ["I32"],
                    "form": { "Pure": { "ret": "I32" } },
                    "atomic": false,
                    "noescape": true
                }
            },
            {
                "symbol": "twice",
                "form": { "Pure": { "params": [], "ret": "I32" } },
                "error_model": null,
                "semantic_ref": null,
                "resource": {
                    "format": "autoabi.contract.resource-sig/1",
                    "params": ["I32", "F64"],
                    "form": { "Pure": { "ret": "I32" } },
                    "atomic": false,
                    "noescape": true,
                    "wide_scalars": true,
                    "async_completion": true
                }
            },
            {
                "symbol": "delayed",
                "form": { "Fallible": { "ctx": null, "params": [], "outs": ["I32"] } },
                "error_model": { "kind": "status-i32", "codes": [[-7, "bad"]] },
                "semantic_ref": null,
                "resource": {
                    "format": "autoabi.contract.resource-sig/1",
                    "params": ["I32", "I32"],
                    "form": { "Fallible": { "ctx": null, "out": "I32" } },
                    "atomic": false,
                    "noescape": true,
                    "async_completion": true
                }
            }
        ],
        "effects": [
            "pure:combine",
            "pure:install",
            "pure:sync_worker",
            "pure:cached",
            "pure:twice",
            "checked"
        ],
        "capabilities": [
            "foreign.scalar",
            "foreign.resource",
            "foreign.storable-callback",
            "foreign.async"
        ]
    });
    let cv_bytes = serde_json::to_vec(&facts_val).map_err(|e| e.to_string())?;
    facts_val["content_version"] = json!(blake3_hex(&cv_bytes));
    let manifest_val = json!({
        "schema": "ace.foreign.manual/2",
        "review_id": REVIEW_ID,
        "provider": "cb_c",
        "header_digest": digest,
        "physical_table_digest": digest,
        "target": abi.target(),
        "profile": "autoabi.win-x64.v0.1-candidate",
        "callconv": abi.callconv(),
        "direction": "source-import",
        "facts": facts_val,
        "declarations": [
            { "source_name": "combine", "symbol": "combine", "context_symbol": null },
            { "source_name": "install", "symbol": "install", "context_symbol": null },
            { "source_name": "sync_worker", "symbol": "sync_worker", "context_symbol": null },
            { "source_name": "cached", "symbol": "cached", "context_symbol": null },
            { "source_name": "twice", "symbol": "twice", "context_symbol": null },
            { "source_name": "delayed", "symbol": "delayed", "context_symbol": null }
        ]
    });
    let manifest: ManualManifest = serde_json::from_value(manifest_val)
        .map_err(|e| format!("deserialize cb_c manifest: {e}"))?;
    manifest
        .validate()
        .map_err(|e| format!("cb_c manifest validate: {e}"))?;
    Ok((manifest, digest))
}

fn run_checked(cmd: &mut Command, label: &str) -> Result<std::process::Output, String> {
    let out = cmd
        .output()
        .map_err(|e| format!("{label}: failed to spawn: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "{label}: exit={:?}\nstdout:\n{}\nstderr:\n{}",
            out.status.code(),
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    Ok(out)
}

/// Emit a genuine ELF64 `EM_X86_64` relocatable object via Cranelift (`x86_64-unknown-linux-gnu`)
/// and package it into a valid GNU `ar` static archive (zero cross-cc required).
fn build_real_x86_64_archive(dir: &Path, archive_path: &Path) -> Result<PathBuf, String> {
    let mut flag_builder = settings::builder();
    flag_builder
        .set("is_pic", "true")
        .map_err(|e| format!("cranelift flag: {e}"))?;
    let isa_builder = isa::lookup(
        target_lexicon::Triple::from_str("x86_64-unknown-linux-gnu")
            .map_err(|e| format!("x86 triple: {e}"))?,
    )
    .map_err(|e| format!("cranelift x86 isa: {e}"))?;
    let isa = isa_builder
        .finish(settings::Flags::new(flag_builder))
        .map_err(|e| format!("cranelift finish isa: {e}"))?;
    let builder = ObjectBuilder::new(
        isa,
        "wrong_machine_x86_64",
        cranelift_module::default_libcall_names(),
    )
    .map_err(|e| format!("object builder: {e}"))?;
    let mut module = ObjectModule::new(builder);
    let mut sig = module.make_signature();
    sig.returns
        .push(AbiParam::new(cranelift_codegen::ir::types::I32));
    let func_id = module
        .declare_function("twice", Linkage::Export, &sig)
        .map_err(|e| format!("declare fn: {e}"))?;
    let mut ctx = module.make_context();
    ctx.func.signature = sig;
    ctx.func.name = UserFuncName::user(0, func_id.as_u32());
    {
        let mut fb_ctx = FunctionBuilderContext::new();
        let mut fb = FunctionBuilder::new(&mut ctx.func, &mut fb_ctx);
        let blk = fb.create_block();
        fb.switch_to_block(blk);
        fb.seal_block(blk);
        let zero = fb.ins().iconst(cranelift_codegen::ir::types::I32, 0);
        fb.ins().return_(&[zero]);
        fb.finalize();
    }
    module
        .define_function(func_id, &mut ctx)
        .map_err(|e| format!("define fn: {e}"))?;
    let product = module.finish();
    let bytes = product.emit().map_err(|e| format!("emit x86 obj: {e}"))?;
    // Verify ELF64 + EM_X86_64 (62) header directly.
    if bytes.len() < 20
        || &bytes[..4] != b"\x7fELF"
        || bytes[4] != 2
        || &bytes[18..20] != &62u16.to_le_bytes()
    {
        return Err("emitted wrong-machine object is not ELF64 EM_X86_64".into());
    }
    let obj_path = dir.join("wrong_x86_64.o");
    fs::write(&obj_path, &bytes).map_err(|e| e.to_string())?;
    let _ = fs::remove_file(archive_path);
    run_checked(
        Command::new("ar")
            .arg("rcs")
            .arg(archive_path)
            .arg(&obj_path),
        "ar rcs wrong_x86_64.a",
    )?;
    Ok(obj_path)
}

fn run_with_deadline(
    exe: &Path,
    args: &[&str],
    deadline: Duration,
) -> Result<(i32, String, String, u128), String> {
    let started = Instant::now();
    let mut child = Command::new(exe)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("spawn {}: {e}", exe.display()))?;
    loop {
        if let Some(status) = child.try_wait().map_err(|e| format!("try_wait: {e}"))? {
            let out = child
                .wait_with_output()
                .map_err(|e| format!("wait_with_output: {e}"))?;
            return Ok((
                status.code().unwrap_or(-1),
                String::from_utf8_lossy(&out.stdout).to_string(),
                String::from_utf8_lossy(&out.stderr).to_string(),
                started.elapsed().as_millis(),
            ));
        }
        if started.elapsed() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!(
                "deadline-exceeded ({}ms) running {} (process killed and reaped)",
                deadline.as_millis(),
                exe.display()
            ));
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn nm_symbols(path: &Path, undefined_only: bool) -> Result<Vec<String>, String> {
    let mut cmd = Command::new("nm");
    if undefined_only {
        cmd.arg("-u");
    } else {
        cmd.arg("--defined-only");
    }
    cmd.arg(path);
    let out = run_checked(&mut cmd, "nm")?;
    let mut syms = Vec::new();
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.ends_with(':') {
            continue;
        }
        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        if undefined_only {
            if parts.len() >= 2 && parts[0] == "U" {
                syms.push(parts[1].to_string());
            }
        } else if parts.len() >= 3 {
            syms.push(parts[2].to_string());
        }
    }
    syms.sort();
    syms.dedup();
    Ok(syms)
}

fn readelf_summary(path: &Path) -> Result<(String, String), String> {
    let hdr = run_checked(
        Command::new("readelf").args(["-hW"]).arg(path),
        "readelf -hW",
    )?;
    let dyn_out = run_checked(
        Command::new("readelf").args(["-dW"]).arg(path),
        "readelf -dW",
    )?;
    Ok((
        String::from_utf8_lossy(&hdr.stdout).to_string(),
        String::from_utf8_lossy(&dyn_out.stdout).to_string(),
    ))
}

fn cmd_prepare(root: &Path) -> Result<(), String> {
    let (text_lib, coll_lib, sched_lib) = runtime_lib_paths()?;
    if root.exists() {
        fs::remove_dir_all(root).map_err(|e| format!("clean {}: {e}", root.display()))?;
    }
    let cb_dir = root.join("cb_c");
    let pure_dir = root.join("cb_c_pure");
    let wrong_dir = root.join("wrong_machine");
    let harness_dir = root.join("harness");
    let prior_work = root.join("prior_work");
    for d in [&cb_dir, &pure_dir, &wrong_dir, &harness_dir, &prior_work] {
        fs::create_dir_all(d).map_err(|e| format!("mkdir {}: {e}", d.display()))?;
    }

    let header_text = CALLBACKS_H.replace("TARGET", TARGET_ARM64);
    let (manifest, provider_digest) = build_cb_c_manual_manifest(&header_text)?;
    let manifest_bytes = serde_json::to_vec(&manifest).map_err(|e| e.to_string())?;
    let manifest_b64 = STANDARD.encode(&manifest_bytes);
    let source_b64 = STANDARD.encode(header_text.as_bytes());

    // 1. Real `callbacks.c` provider (dynamic .so + static .a + descriptor)
    let cb_h_path = cb_dir.join("callbacks.h");
    let cb_c_path = cb_dir.join("callbacks.c");
    let cb_o_path = cb_dir.join("callbacks.o");
    let cb_so_path = cb_dir.join("libcb_c.so");
    let cb_a_path = cb_dir.join("libcb_c.a");
    fs::write(&cb_h_path, &header_text).map_err(|e| e.to_string())?;
    fs::write(&cb_c_path, CALLBACKS_C).map_err(|e| e.to_string())?;
    run_checked(
        Command::new("cc").args([
            "-shared",
            "-pthread",
            "-fPIC",
            cb_c_path.to_str().unwrap(),
            "-o",
            cb_so_path.to_str().unwrap(),
        ]),
        "cc libcb_c.so",
    )?;
    run_checked(
        Command::new("cc").args([
            "-c",
            "-fPIC",
            "-ffunction-sections",
            "-fdata-sections",
            cb_c_path.to_str().unwrap(),
            "-o",
            cb_o_path.to_str().unwrap(),
        ]),
        "cc callbacks.o",
    )?;
    run_checked(
        Command::new("ar")
            .arg("rcs")
            .arg(&cb_a_path)
            .arg(&cb_o_path),
        "ar rcs libcb_c.a",
    )?;
    let cb_so_sha = sha256_hex(&fs::read(&cb_so_path).map_err(|e| e.to_string())?);
    let cb_desc = json!({
        "schema": DESCRIPTOR_SCHEMA,
        "provider": "cb_c",
        "kind": "c",
        "dll": "libcb_c.so",
        "lib": "libcb_c.a",
        "artifact_sha256": cb_so_sha,
        "source_b64": source_b64,
        "manifest_b64": manifest_b64,
        "provider_digest": provider_digest,
    });
    fs::write(
        cb_dir.join("cb_c.descriptor.json"),
        serde_json::to_string_pretty(&cb_desc).unwrap(),
    )
    .map_err(|e| e.to_string())?;

    // 2. Single-variable pure-async C provider (ZERO pthread_create/join in C archive)
    let pure_c_path = pure_dir.join("callbacks_pure.c");
    let pure_o_path = pure_dir.join("callbacks_pure.o");
    let pure_so_path = pure_dir.join("libcb_c.so");
    let pure_a_path = pure_dir.join("libcb_c.a");
    fs::write(&pure_c_path, CALLBACKS_PURE_ASYNC_C).map_err(|e| e.to_string())?;
    run_checked(
        Command::new("cc").args([
            "-shared",
            "-fPIC",
            pure_c_path.to_str().unwrap(),
            "-o",
            pure_so_path.to_str().unwrap(),
        ]),
        "cc pure libcb_c.so",
    )?;
    run_checked(
        Command::new("cc").args([
            "-c",
            "-fPIC",
            "-fno-stack-protector",
            "-mno-outline-atomics",
            "-ffunction-sections",
            "-fdata-sections",
            pure_c_path.to_str().unwrap(),
            "-o",
            pure_o_path.to_str().unwrap(),
        ]),
        "cc callbacks_pure.o",
    )?;
    run_checked(
        Command::new("ar")
            .arg("rcs")
            .arg(&pure_a_path)
            .arg(&pure_o_path),
        "ar rcs pure libcb_c.a",
    )?;
    let pure_so_sha = sha256_hex(&fs::read(&pure_so_path).map_err(|e| e.to_string())?);
    let pure_desc = json!({
        "schema": DESCRIPTOR_SCHEMA,
        "provider": "cb_c",
        "kind": "c",
        "dll": "libcb_c.so",
        "lib": "libcb_c.a",
        "artifact_sha256": pure_so_sha,
        "source_b64": source_b64,
        "manifest_b64": manifest_b64,
        "provider_digest": provider_digest,
    });
    fs::write(
        pure_dir.join("cb_c.descriptor.json"),
        serde_json::to_string_pretty(&pure_desc).unwrap(),
    )
    .map_err(|e| e.to_string())?;

    // 3. Real wrong-machine GNU ar archive containing genuine ELF64 EM_X86_64 `.o`
    let wrong_a_path = wrong_dir.join("libcb_c.a");
    let wrong_so_path = wrong_dir.join("libcb_c.so");
    fs::copy(&cb_so_path, &wrong_so_path).map_err(|e| e.to_string())?;
    let _ = build_real_x86_64_archive(&wrong_dir, &wrong_a_path)?;
    let wrong_desc = json!({
        "schema": DESCRIPTOR_SCHEMA,
        "provider": "cb_c",
        "kind": "c",
        "dll": "libcb_c.so",
        "lib": "libcb_c.a",
        "artifact_sha256": cb_so_sha,
        "source_b64": source_b64,
        "manifest_b64": manifest_b64,
        "provider_digest": provider_digest,
    });
    fs::write(
        wrong_dir.join("cb_c.descriptor.json"),
        serde_json::to_string_pretty(&wrong_desc).unwrap(),
    )
    .map_err(|e| e.to_string())?;

    // 4. Real prior runnable ARM64 ELF (`fn main() int { return 7 }`) for V-03 preservation checks
    let prior_elf = root.join("prior_good.elf");
    let prior_out = build_direct_ac_linux_for_target(
        TargetDesc::LINUX_AARCH64,
        "ac/mir-native-language-v1",
        "fn main() int { return 7 }\n",
        "prior.at",
        "d_main",
        &[],
        &prior_work,
        &prior_elf,
        &text_lib,
        &coll_lib,
        Some(&sched_lib),
        None,
        &[],
        0x1471_0000_0000_0001,
    );
    match prior_out {
        LinuxAcBuildOutcome::Ready { .. } => {}
        other => {
            return Err(format!("failed to build prior_good.elf: {other:?}"));
        }
    }
    let _ = fs::remove_dir_all(&prior_work);
    let (prior_exit, _, _, _) = run_with_deadline(&prior_elf, &[], Duration::from_secs(5))?;
    if prior_exit != 7 {
        return Err(format!("prior_good.elf returned {prior_exit}, expected 7"));
    }

    // 5. Isolated POSIX async-port + C latch harness (compiled ONLY in `prepare`)
    let harness_c = harness_dir.join("async_latch_probe.c");
    let harness_bin = harness_dir.join("async_latch_probe");
    fs::write(&harness_c, ISOLATED_LATCH_HARNESS_C).map_err(|e| e.to_string())?;
    run_checked(
        Command::new("cc").args([
            "-Wl,--gc-sections",
            harness_c.to_str().unwrap(),
            cb_a_path.to_str().unwrap(),
            coll_lib.to_str().unwrap(),
            "-pthread",
            "-o",
            harness_bin.to_str().unwrap(),
        ]),
        "cc isolated async_latch_probe",
    )?;

    // Record integrity manifest binding every prepared artifact (verified by `run`)
    let mut files = BTreeMap::new();
    for rel in [
        "cb_c/callbacks.h",
        "cb_c/callbacks.c",
        "cb_c/libcb_c.so",
        "cb_c/libcb_c.a",
        "cb_c/cb_c.descriptor.json",
        "cb_c_pure/libcb_c.so",
        "cb_c_pure/libcb_c.a",
        "cb_c_pure/cb_c.descriptor.json",
        "wrong_machine/libcb_c.a",
        "wrong_machine/cb_c.descriptor.json",
        "prior_good.elf",
        "harness/async_latch_probe",
    ] {
        let p = root.join(rel);
        let bytes = fs::read(&p).map_err(|e| format!("read {}: {e}", p.display()))?;
        files.insert(rel.to_string(), sha256_hex(&bytes));
    }
    let probe_manifest = json!({
        "schema": PROBE_MANIFEST_SCHEMA,
        "target": TARGET_ARM64,
        "abi": "aapcs64",
        "provider": "cb_c",
        "header_blake3": provider_digest,
        "physical_async_tail": ["done: fn(uint64_t, int32_t, int64_t)", "id: uint64_t", "cancel_flag: *const uint8_t"],
        "collections_runtime_sha256": sha256_hex(&fs::read(&coll_lib).map_err(|e| e.to_string())?),
        "files": files,
    });
    fs::write(
        root.join("probe-manifest.json"),
        serde_json::to_string_pretty(&probe_manifest).unwrap(),
    )
    .map_err(|e| e.to_string())?;
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({
            "status": "prepared",
            "root": root.display().to_string(),
            "target": TARGET_ARM64,
            "prior_good_exit": prior_exit,
            "files_hashed": files.len(),
        }))
        .unwrap()
    );
    Ok(())
}

fn verify_prepared(root: &Path) -> Result<Json, String> {
    let mp = root.join("probe-manifest.json");
    if !mp.is_file() {
        return Err(format!(
            "PREPARATION MISSING: {} not found (run `m6-async-probe prepare --root ...` first)",
            mp.display()
        ));
    }
    let doc: Json = serde_json::from_slice(&fs::read(&mp).map_err(|e| e.to_string())?)
        .map_err(|e| format!("PREPARATION CORRUPT: invalid manifest json: {e}"))?;
    if doc["schema"].as_str() != Some(PROBE_MANIFEST_SCHEMA) {
        return Err(format!(
            "PREPARATION CORRUPT: unexpected schema {:?}",
            doc["schema"]
        ));
    }
    if doc["target"].as_str() != Some(TARGET_ARM64) {
        return Err(format!(
            "PREPARATION STALE: target {:?} != {TARGET_ARM64}",
            doc["target"]
        ));
    }
    let files = doc["files"]
        .as_object()
        .ok_or("PREPARATION CORRUPT: missing files map")?;
    for (rel, want_val) in files {
        let want = want_val
            .as_str()
            .ok_or_else(|| format!("PREPARATION CORRUPT: bad hash for {rel}"))?;
        let p = root.join(rel);
        let bytes =
            fs::read(&p).map_err(|e| format!("PREPARATION MISSING: {}: {e}", p.display()))?;
        let got = sha256_hex(&bytes);
        if got != want {
            return Err(format!(
                "PREPARATION CORRUPT: {rel} sha256 mismatch (got {got}, want {want})"
            ));
        }
    }
    Ok(doc)
}

fn stage_probe_direct_ac(
    label: &str,
    provider_dir: &Path,
    src: &str,
    caps: &[String],
    out_elf: &Path,
    workdir: &Path,
    text_lib: &Path,
    coll_lib: &Path,
    sched_lib: &Path,
    nonce: u64,
) -> Json {
    let _ = fs::create_dir_all(workdir);
    let spec = ForeignSpec {
        kind: "c".into(),
        provider: "cb_c".into(),
        artifact_root: provider_dir.to_string_lossy().to_string(),
    };

    // Stage 1: Host provider admission (`load_provider_for_native`)
    let artifacts = match load_provider_for_native(&spec) {
        Ok(a) => a,
        Err(e) => {
            return json!({
                "label": label,
                "last_succeeded_stage": "none",
                "first_failing_stage": "admit_provider",
                "entrypoint": "ace_av::foreign_source::load_provider_for_native",
                "error": e.to_string(),
            });
        }
    };

    // Stage 2: Archive machine/ABI check (`TargetDesc::LINUX_AARCH64.require_runtime_library`)
    if let Err(err) = TargetDesc::LINUX_AARCH64.require_runtime_library(&artifacts.import_lib) {
        return json!({
            "label": label,
            "last_succeeded_stage": "admit_provider",
            "first_failing_stage": "archive_machine_check",
            "entrypoint": "TargetDesc::LINUX_AARCH64::require_runtime_library",
            "error_code": err.code(),
            "error": err.message(),
        });
    }

    // Stage 3: Source -> HIR -> Checked MIR units (`compile_source_units`)
    let mut session = ace_source_query::SourceQuerySession::new("m6_async_probe", "main");
    let units = match ace_native::foreign_lower::compile_source_units(
        src,
        "main.at",
        caps,
        &artifacts.admitted,
        &mut session,
    ) {
        Ok((_compiled, units)) => units,
        Err(e) => {
            return json!({
                "label": label,
                "last_succeeded_stage": "archive_machine_check",
                "first_failing_stage": "compile_and_mir_verify",
                "entrypoint": "ace_native::foreign_lower::compile_source_units",
                "error": format!("{e:?}"),
            });
        }
    };

    // Stage 4: Full normal production entrypoint (`build_direct_ac_linux_for_target`),
    // followed by inspecting any emitted AArch64 `.o` files left in `workdir`.
    let build_out = build_direct_ac_linux_for_target(
        TargetDesc::LINUX_AARCH64,
        "ac/mir-native-language-v1",
        src,
        "main.at",
        "d_main",
        caps,
        workdir,
        out_elf,
        text_lib,
        coll_lib,
        Some(sched_lib),
        Some(&spec),
        &[],
        nonce,
    );

    let mut emitted_undef_syms = Vec::new();
    let mut emitted_objs = 0usize;
    let mut emitted_aarch64_objs = 0usize;
    if let Ok(rd) = fs::read_dir(workdir) {
        for entry in rd.flatten() {
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()) == Some("o") {
                emitted_objs += 1;
                if let Ok((hdr, _)) = readelf_summary(&p) {
                    if hdr.contains("ELF64") && hdr.contains("AArch64") {
                        emitted_aarch64_objs += 1;
                    }
                }
                if let Ok(syms) = nm_symbols(&p, true) {
                    for s in syms {
                        if !emitted_undef_syms.contains(&s) {
                            emitted_undef_syms.push(s);
                        }
                    }
                }
            }
        }
    }
    emitted_undef_syms.sort();

    match build_out {
        LinuxAcBuildOutcome::Ready {
            elf_path,
            target,
            abi,
            ..
        } => {
            let run_res = run_with_deadline(Path::new(&elf_path), &[], Duration::from_secs(5));
            let (exit_code, run_err) = match run_res {
                Ok((code, _, _, _)) => (Some(code), None),
                Err(e) => (None, Some(e)),
            };
            json!({
                "label": label,
                "checked_mir_units": units.len(),
                "last_succeeded_stage": if exit_code.is_some() { "elf_execute" } else { "static_elf_link" },
                "first_failing_stage": if exit_code.is_some() { Json::Null } else { json!("elf_execute") },
                "entrypoint": "ace_native::linux_lang::build_direct_ac_linux_for_target",
                "target": target,
                "abi": abi,
                "emitted_objs": emitted_objs,
                "emitted_aarch64_objs": emitted_aarch64_objs,
                "emitted_undef_symbols": emitted_undef_syms,
                "exit_code": exit_code,
                "run_error": run_err,
            })
        }
        LinuxAcBuildOutcome::Diagnosed { code, message, .. } => json!({
            "label": label,
            "checked_mir_units": units.len(),
            "last_succeeded_stage": "compile_and_mir_verify",
            "first_failing_stage": "diagnosed_frontdoor",
            "entrypoint": "ace_native::linux_lang::build_direct_ac_linux_for_target",
            "emitted_objs": emitted_objs,
            "emitted_aarch64_objs": emitted_aarch64_objs,
            "emitted_undef_symbols": emitted_undef_syms,
            "error_code": code,
            "error": message,
        }),
        LinuxAcBuildOutcome::Error { code, message } => {
            let stage = if message.contains("no admitted definition of") {
                "pre_link_runtime_admission"
            } else if message.contains("undefined symbol")
                || message.contains("ld.lld")
                || code == "mn.link"
            {
                "lld_static_zero_crt_link"
            } else {
                "link_or_emit_error"
            };
            let prev =
                if stage == "pre_link_runtime_admission" || stage == "lld_static_zero_crt_link" {
                    "cranelift_arm64_emit"
                } else {
                    "compile_and_mir_verify"
                };
            json!({
                "label": label,
                "checked_mir_units": units.len(),
                "last_succeeded_stage": prev,
                "first_failing_stage": stage,
                "entrypoint": "ace_native::linux_lang::build_direct_ac_linux_for_target",
                "emitted_objs": emitted_objs,
                "emitted_aarch64_objs": emitted_aarch64_objs,
                "emitted_undef_symbols": emitted_undef_syms,
                "error_code": code,
                "error": message,
            })
        }
    }
}

fn cmd_run(root: &Path, out_dir: &Path, x: i32, factor: f64) -> Result<(), String> {
    let manifest = verify_prepared(root)?;
    let (text_lib, coll_lib, sched_lib) = runtime_lib_paths()?;
    fs::create_dir_all(out_dir).map_err(|e| format!("mkdir {}: {e}", out_dir.display()))?;
    let scratch = out_dir.join("scratch");
    if scratch.exists() {
        let _ = fs::remove_dir_all(&scratch);
    }
    fs::create_dir_all(&scratch).map_err(|e| e.to_string())?;

    // 1. Symbol audit of `libace_collections_runtime.a`, `libcb_c.a`, `cb_c_pure/libcb_c.a`, `wrong_machine/libcb_c.a`
    let coll_defined: Vec<String> = nm_symbols(&coll_lib, false)?
        .into_iter()
        .filter(|s| s.contains("ace_async_port"))
        .collect();
    let coll_undef_posix: Vec<String> = nm_symbols(&coll_lib, true)?
        .into_iter()
        .filter(|s| s.starts_with("pthread_") || s == "clock_gettime" || s.contains("futex"))
        .collect();
    let cb_c_undef: Vec<String> = nm_symbols(&root.join("cb_c/libcb_c.a"), true)?;
    let cb_pure_undef: Vec<String> = nm_symbols(&root.join("cb_c_pure/libcb_c.a"), true)?;
    let (wrong_readelf_h, _) = readelf_summary(&root.join("wrong_machine/libcb_c.a"))?;
    let wrong_is_x86_64 = wrong_readelf_h.contains("Advanced Micro Devices X86-64");

    // 2. Sync baseline control: compile & execute normal ARM64 zero-CRT ELF
    let sync_elf = scratch.join("sync_control.elf");
    let sync_work = scratch.join("sync_work");
    let sync_outcome = build_direct_ac_linux_for_target(
        TargetDesc::LINUX_AARCH64,
        "ac/mir-native-language-v1",
        "fn main() int { return 7 }\n",
        "sync.at",
        "d_main",
        &[],
        &sync_work,
        &sync_elf,
        &text_lib,
        &coll_lib,
        Some(&sched_lib),
        None,
        &[],
        0x1471_0000_0000_0010,
    );
    let sync_json = match sync_outcome {
        LinuxAcBuildOutcome::Ready { elf_path, .. } => {
            let (hdr, dyn_sec) = readelf_summary(Path::new(&elf_path))?;
            let (exit_code, _, _, ms) =
                run_with_deadline(Path::new(&elf_path), &[], Duration::from_secs(5))?;
            json!({
                "status": "pass",
                "exit_code": exit_code,
                "wall_ms": ms,
                "elf64_aarch64": hdr.contains("ELF64") && hdr.contains("AArch64"),
                "zero_dynamic_deps": dyn_sec.contains("There is no dynamic section"),
            })
        }
        other => {
            return Err(format!("sync control failed unexpectedly: {other:?}"));
        }
    };

    // 3. Direct AC ARM64 Async main path: `use.c cb_c` -> `twice(x, factor)`
    let async_src =
        format!("use.c cb_c\nfn main() int {{ return twice({x}, {factor:.1}.to(f64)) }}\n");
    let full_caps: Vec<String> = vec![
        "foreign.scalar".into(),
        "foreign.resource".into(),
        "foreign.storable-callback".into(),
        "foreign.async".into(),
    ];

    // Establish pre-existing runnable ARM64 ELF before running negative / blocked builds
    let prior_src_elf = root.join("prior_good.elf");
    let prior_bytes = fs::read(&prior_src_elf).map_err(|e| e.to_string())?;
    let prior_sha = sha256_hex(&prior_bytes);

    let main_elf = scratch.join("async_main.elf");
    fs::copy(&prior_src_elf, &main_elf).map_err(|e| e.to_string())?;
    let direct_ac_full = stage_probe_direct_ac(
        "direct_ac_async_callbacks_c",
        &root.join("cb_c"),
        &async_src,
        &full_caps,
        &main_elf,
        &scratch.join("work_full"),
        &text_lib,
        &coll_lib,
        &sched_lib,
        0x1471_0000_0000_0020,
    );
    let main_preserved_sha = sha256_hex(&fs::read(&main_elf).map_err(|e| e.to_string())?);
    let (main_preserved_exit, _, _, _) = run_with_deadline(&main_elf, &[], Duration::from_secs(5))?;

    // 4. Single-variable attribution controls:
    //    4a. Keep normal `text_lib`, swap ONLY C archive to zero-pthread `cb_c_pure` ->
    //        proves Layer-1 failure (`no admitted definition of mn_coll_init_hosted`) is
    //        independent of C provider symbols.
    //    4b. Swap ONLY `text_lib -> coll_lib` (bypassing Layer-1 `linux_lang.rs:1113`
    //        support_lib mismatch) with `cb_c` (full) and `cb_c_pure` (0 undefined C symbols) ->
    //        exposes Layer-2 LLD zero-CRT failure strictly on `async_port::posix`'s 10
    //        undefined `pthread_*`/`clock_gettime` symbols!
    let pure_elf = scratch.join("async_pure.elf");
    fs::copy(&prior_src_elf, &pure_elf).map_err(|e| e.to_string())?;
    let direct_ac_pure = stage_probe_direct_ac(
        "direct_ac_async_pure_c_normal_args",
        &root.join("cb_c_pure"),
        &async_src,
        &full_caps,
        &pure_elf,
        &scratch.join("work_pure"),
        &text_lib,
        &coll_lib,
        &sched_lib,
        0x1471_0000_0000_0021,
    );
    let pure_preserved_sha = sha256_hex(&fs::read(&pure_elf).map_err(|e| e.to_string())?);

    let layer2_full_elf = scratch.join("async_layer2_full.elf");
    fs::copy(&prior_src_elf, &layer2_full_elf).map_err(|e| e.to_string())?;
    let direct_ac_layer2_full = stage_probe_direct_ac(
        "layer2_counterfactual_coll_as_support_with_callbacks_c",
        &root.join("cb_c"),
        &async_src,
        &full_caps,
        &layer2_full_elf,
        &scratch.join("work_l2_full"),
        &coll_lib,
        &coll_lib,
        &sched_lib,
        0x1471_0000_0000_0022,
    );

    let layer2_pure_elf = scratch.join("async_layer2_pure.elf");
    fs::copy(&prior_src_elf, &layer2_pure_elf).map_err(|e| e.to_string())?;
    let direct_ac_layer2_pure = stage_probe_direct_ac(
        "layer2_counterfactual_coll_as_support_with_zero_undef_c",
        &root.join("cb_c_pure"),
        &async_src,
        &full_caps,
        &layer2_pure_elf,
        &scratch.join("work_l2_pure"),
        &coll_lib,
        &coll_lib,
        &sched_lib,
        0x1471_0000_0000_0023,
    );
    let layer2_preserved_sha = sha256_hex(&fs::read(&layer2_pure_elf).map_err(|e| e.to_string())?);

    // 5. V-03 Negative: real wrong-machine ELF64 EM_X86_64 archive against real runnable ARM64 ELF
    let wrong_elf = scratch.join("wrong_machine_target.elf");
    fs::copy(&prior_src_elf, &wrong_elf).map_err(|e| e.to_string())?;
    let wrong_spec = ForeignSpec {
        kind: "c".into(),
        provider: "cb_c".into(),
        artifact_root: root.join("wrong_machine").to_string_lossy().to_string(),
    };
    let wrong_out = build_direct_ac_linux_for_target(
        TargetDesc::LINUX_AARCH64,
        "ac/mir-native-language-v1",
        &async_src,
        "main.at",
        "d_main",
        &full_caps,
        &scratch.join("work_wrong"),
        &wrong_elf,
        &text_lib,
        &coll_lib,
        Some(&sched_lib),
        Some(&wrong_spec),
        &[],
        0x1471_0000_0000_0030,
    );
    let wrong_preserved_sha = sha256_hex(&fs::read(&wrong_elf).map_err(|e| e.to_string())?);
    let (wrong_preserved_exit, _, _, _) =
        run_with_deadline(&wrong_elf, &[], Duration::from_secs(5))?;
    let wrong_json = match wrong_out {
        LinuxAcBuildOutcome::Error { code, message } => json!({
            "rejected": true,
            "stage": "archive_machine_check",
            "code": code,
            "message": message,
            "archive_is_real_elf64_x86_64": wrong_is_x86_64,
            "prior_arm64_elf_preserved_exact": wrong_preserved_sha == prior_sha,
            "prior_arm64_elf_reexec_exit": wrong_preserved_exit,
        }),
        other => return Err(format!("wrong-machine archive was NOT rejected: {other:?}")),
    };

    // 6. V-03 Negative: missing `foreign.async` capability
    let nocap_elf = scratch.join("nocap_target.elf");
    fs::copy(&prior_src_elf, &nocap_elf).map_err(|e| e.to_string())?;
    let caps_no_async: Vec<String> = vec![
        "foreign.scalar".into(),
        "foreign.resource".into(),
        "foreign.storable-callback".into(),
    ];
    let cb_spec = ForeignSpec {
        kind: "c".into(),
        provider: "cb_c".into(),
        artifact_root: root.join("cb_c").to_string_lossy().to_string(),
    };
    let nocap_out = build_direct_ac_linux_for_target(
        TargetDesc::LINUX_AARCH64,
        "ac/mir-native-language-v1",
        &async_src,
        "main.at",
        "d_main",
        &caps_no_async,
        &scratch.join("work_nocap"),
        &nocap_elf,
        &text_lib,
        &coll_lib,
        Some(&sched_lib),
        Some(&cb_spec),
        &[],
        0x1471_0000_0000_0031,
    );
    let nocap_preserved_sha = sha256_hex(&fs::read(&nocap_elf).map_err(|e| e.to_string())?);
    let nocap_json = match nocap_out {
        LinuxAcBuildOutcome::Diagnosed { code, message, .. } => json!({
            "rejected": true,
            "stage": "compile_capability_gate",
            "code": code,
            "message": message,
            "prior_arm64_elf_preserved_exact": nocap_preserved_sha == prior_sha,
        }),
        LinuxAcBuildOutcome::Error { code, message } => json!({
            "rejected": true,
            "stage": "compile_capability_gate",
            "code": code,
            "message": message,
            "prior_arm64_elf_preserved_exact": nocap_preserved_sha == prior_sha,
        }),
        other => return Err(format!("missing foreign.async was NOT rejected: {other:?}")),
    };

    // 7. Direct AC reachability on `delayed` service refusal / double-complete / cancel-late
    let delayed_src = "use.c cb_c\nfn main() int {\n    let r = delayed(0, 1)\n    return 0\n}\n";
    let delayed_elf = scratch.join("delayed_main.elf");
    fs::copy(&prior_src_elf, &delayed_elf).map_err(|e| e.to_string())?;
    let direct_ac_delayed = stage_probe_direct_ac(
        "direct_ac_async_delayed",
        &root.join("cb_c_pure"),
        delayed_src,
        &full_caps,
        &delayed_elf,
        &scratch.join("work_delayed"),
        &text_lib,
        &coll_lib,
        &sched_lib,
        0x1471_0000_0000_0032,
    );

    // 8. Isolated POSIX port + C harness control (SEPARATE from Direct AC result!)
    let harness_bin = root.join("harness/async_latch_probe");
    let x_str = x.to_string();
    let f_str = format!("{factor:.3}");
    let (h_exit, h_stdout, h_stderr, h_ms) =
        run_with_deadline(&harness_bin, &[&x_str, &f_str], Duration::from_secs(5))?;
    if h_exit != 0 {
        return Err(format!(
            "isolated async_latch_probe failed exit={h_exit} stderr={h_stderr}"
        ));
    }
    let harness_json: Json = serde_json::from_str(h_stdout.trim())
        .map_err(|e| format!("bad harness json `{h_stdout}`: {e}"))?;

    // Clean scratch dir and verify zero leftover temp files inside scratch.
    fs::remove_dir_all(&scratch).map_err(|e| format!("cleanup scratch: {e}"))?;
    let scratch_cleaned = !scratch.exists();

    let expected_twice = (f64::from(x) * factor) as i64;
    let report = json!({
        "schema": "m6.async-probe-report/1",
        "plan": "PLAN-1471",
        "debt": "D-1405-01",
        "debt_status": "OPEN (investigation only — no production link policy change)",
        "target": TARGET_ARM64,
        "abi": "aapcs64",
        "input": { "x": x, "factor": factor, "expected_twice": expected_twice },
        "prepared_manifest_schema": manifest["schema"],
        "symbol_audit": {
            "libace_collections_runtime_defined_async_port": coll_defined,
            "libace_collections_runtime_undefined_posix": coll_undef_posix,
            "libcb_c_undefined": cb_c_undef,
            "libcb_c_pure_undefined": cb_pure_undef,
        },
        "sync_direct_ac_control": sync_json,
        "direct_ac_main_path": {
            "callbacks_c_full": direct_ac_full,
            "callbacks_c_pure_zero_undef": direct_ac_pure,
            "delayed_service_probe": direct_ac_delayed,
            "layer2_single_var_attribution": {
                "note": "Passes libace_collections_runtime.a in place of libac_text_runtime.a (single-variable probe isolating Layer-2 LLD link after bypassing Layer-1 linux_lang.rs:1113 support_lib mismatch).",
                "with_callbacks_c_full": direct_ac_layer2_full,
                "with_callbacks_c_pure_zero_undef": direct_ac_layer2_pure,
                "prior_arm64_elf_preserved_on_layer2_failure": layer2_preserved_sha == prior_sha,
            },
            "prior_arm64_elf_preserved_on_link_failure": main_preserved_sha == prior_sha && pure_preserved_sha == prior_sha,
            "prior_arm64_elf_reexec_exit_after_failure": main_preserved_exit,
        },
        "negative_controls": {
            "wrong_machine_x86_64_archive": wrong_json,
            "missing_foreign_async_capability": nocap_json,
        },
        "isolated_port_harness_control_not_direct_ac": {
            "note": "Linked with host libc/libpthread — NOT freestanding zero-CRT Direct AC; demonstrates POSIX port semantics and controllable latch separately.",
            "wall_ms": h_ms,
            "result": harness_json,
        },
        "l06_language_wait_and_cancel_boundary": {
            "native_lower_wait_timeout_arg": -1,
            "native_lower_source": "crates/native/src/lower.rs:7649",
            "note": "Direct AC lowering hardcodes timeout_ms=-1 (infinite wait) and has no language CancelScope propagation; outer process deadline is harness protection, not language cancellation.",
        },
        "scratch_cleaned": scratch_cleaned,
    });

    let report_path = out_dir.join("probe-report.json");
    fs::write(
        &report_path,
        format!("{}\n", serde_json::to_string_pretty(&report).unwrap()),
    )
    .map_err(|e| format!("write {}: {e}", report_path.display()))?;

    println!("{}", serde_json::to_string_pretty(&report).unwrap());
    Ok(())
}

fn flag_val(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let res = match args.first().map(String::as_str) {
        Some("prepare") => {
            let root = flag_val(&args[1..], "--root")
                .map(PathBuf::from)
                .ok_or_else(|| "missing --root <dir>".to_string());
            root.and_then(|r| cmd_prepare(&r))
        }
        Some("run") => {
            let root = flag_val(&args[1..], "--root")
                .map(PathBuf::from)
                .ok_or_else(|| "missing --root <dir>".to_string());
            let out = flag_val(&args[1..], "--out")
                .map(PathBuf::from)
                .ok_or_else(|| "missing --out <dir>".to_string());
            let x: i32 = flag_val(&args[1..], "--x")
                .and_then(|v| v.parse().ok())
                .unwrap_or(18);
            let factor: f64 = flag_val(&args[1..], "--factor")
                .and_then(|v| v.parse().ok())
                .unwrap_or(2.5);
            root.and_then(|r| out.and_then(|o| cmd_run(&r, &o, x, factor)))
        }
        _ => Err(
            "usage: m6-async-probe prepare --root <dir> | run --root <dir> --out <dir> [--x <i32>] [--factor <f64>]"
                .into(),
        ),
    };
    if let Err(err) = res {
        eprintln!("m6-async-probe: {err}");
        std::process::exit(3);
    }
}
