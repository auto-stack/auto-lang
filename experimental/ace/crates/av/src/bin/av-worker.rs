//! PLAN-798 bounded worker: cross-process restore + re-verify + execute.
//!
//! Subcommands:
//! - `restore-run`: open the managed store, load the module manifest and its
//!   ABC units BY ARTIFACT ID (the store's address admission guards every
//!   read), re-validate every envelope, re-decode and re-verify each unit,
//!   re-bind diagnostics sidecars, assemble + verify the closure, execute
//!   the entry. Never receives the source; prints one JSON result line.
//! - `request`: ONE driver request in THIS fresh process (restart-scenario
//!   entrypoint); prints the outcome JSON and exits 0 only on success.
//! - `gc-loop`: run store GC repeatedly until a stop file appears
//!   (concurrent-GC scenario driver).
//! - `bench-turnaround`: the six-scenario turnaround tier (plan §5.5 r2
//!   semantics). Enforces the hard gate: `--gate-ms` is the enforced P90
//!   bound; `--gate-ms 0` MUST fail (review F798-R1-03 countercontrol).
//!   Writes raw JSONL samples, prints a REAL summary object, exits non-zero
//!   on any gate/validation failure.

use std::io::Write;
use std::path::PathBuf;
use std::process::exit;

#[cfg(feature = "test-case-batch")]
#[path = "../test_batch.rs"]
mod test_batch;
#[cfg(feature = "test-case-batch")]
#[path = "../test_combined.rs"]
mod test_combined;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        usage();
    }
    match args[0].as_str() {
        "restore-run" => restore_run(&args[1..]),
        "data-restore-run" => data_restore_run(&args[1..]),
        "data-mem-envelope" => data_mem_envelope(&args[1..]),
        "request" => request(&args[1..]),
        "owned-request" => owned_request(&args[1..]),
        "collections-request" => collections_request(&args[1..]),
        "dynamic-request" => dynamic_request(&args[1..]),
        "owned-restore-run" => owned_restore_run(&args[1..]),
        "closures-restore-run" => closures_restore_run(&args[1..]),
        "closures-request" => closures_request(&args[1..]),
        "gc-loop" => gc_loop(&args[1..]),
        "case-serve" => case_serve(),
        "node-observe" => node_observe(),
        #[cfg(feature = "test-case-batch")]
        "test-batch-serve" => {
            if let Err(error) = test_batch::serve(case_request) {
                eprintln!("test batch: {error}");
                exit(2);
            }
        }
        #[cfg(feature = "test-case-batch")]
        "test-batch-capabilities" => println!("{}", test_batch::capabilities()),
        #[cfg(feature = "test-case-batch")]
        "test-combined-serve" => {
            if let Err(error) = test_combined::serve() {
                eprintln!("test combined: {error}");
                exit(2);
            }
        }
        "load-revision" => load_revision(&args[1..]),
        "bench-turnaround" => bench_turnaround(&args[1..]),
        "frontend-attribution" => frontend_attribution(),
        "session-serve" => session_serve(),
        "stdlib-run" => stdlib_run(),
        other => {
            eprintln!("unknown subcommand `{}`", other);
            usage();
        }
    }
}

fn usage() -> ! {
    eprintln!("usage: av-worker restore-run --store DIR --owner NAME --entry FN --manifest-artifact ID [--snapshot HEX] [--caps C1,C2]");
    eprintln!("       av-worker data-restore-run --store DIR --owner NAME --entry FN --snapshot HEX --types-fp FP   (PLAN-820: data-profile module restore, re-verify, execute)");
    eprintln!("       av-worker data-mem-envelope [--rounds N] [--store DIR] [--transient MIB] [--hold-ms N]   (PLAN-820 F820-R1-02: parent-sampled memory-envelope worker modes)");
    eprintln!("       av-worker request --store DIR --src-file FILE --entry FN [--project P] [--caps C1,C2]");
    eprintln!("       av-worker owned-request --store DIR --src-file FILE --entry FN   (PLAN-821 T-02: owned whole path + arena ledger + sampled peak, one JSON line)");
    eprintln!("       av-worker collections-request --store DIR --fixture ID   (PLAN-822 T-09: collections whole path + ledger face + sampled peaks, one JSON line)");
    eprintln!("       av-worker closures-request --store DIR --fixture ID   (PLAN-823 R1-F02: closures whole path + ledger face + sampled peaks, one JSON line)");
    eprintln!("       av-worker closures-restore-run --store DIR --owner NAME --entry FN --snapshot HEX --types-fp FP   (PLAN-823 R1-F02: closures new-process restore, re-verify + execute)");
    eprintln!("       av-worker dynamic-request --store DIR --fixture ID   (PLAN-824 T-02: dynamic whole path + portable round + sampled peaks, one JSON line)");
    eprintln!("       av-worker owned-restore-run --store DIR --owner NAME --entry FN --snapshot HEX --types-fp FP   (PLAN-821 R1-F10: owned new-process restore, re-verify + execute)");
    eprintln!("       av-worker gc-loop --store DIR --stop-file FILE [--interval-ms N]");
    eprintln!("       av-worker bench-turnaround --samples N --gate-ms MS --out FILE");
    eprintln!("       av-worker frontend-attribution  (PLAN-828 T-07: Line-A frontend transient, isolated, one JSON line)");
    eprintln!("       av-worker session-serve  (PLAN-828 T-08: persistent formal-session worker, JSON-lines on stdio)");
    eprintln!("       av-worker case-serve  (PLAN-798 T-07: AutoDown probe envelope on stdin)");
    eprintln!("       av-worker node-observe (PLAN-1251: node CPU facts of one source on stdin)");
    exit(2)
}

/// PLAN-820 F820-R1-02: the data-pipeline memory-envelope worker modes.
/// The PARENT samples THIS process's private-bytes peak externally
/// (`mempeek::ChildPeakSampler`) for the child's whole lifetime; this
/// child never self-reports a verdict. Composable modes:
///   --rounds N       run N data requests (the load; a varying record
///                    source per round — the exact pipeline the old
///                    in-process envelope ran, store round trip included)
///   --store DIR      store directory for the rounds
///   --transient MIB  allocate + touch + free an MIB-sized staging buffer
///                    mid-life (the sampler-capture counter-control)
///   --hold-ms N      sleep before exit (a stable observation window)
fn data_mem_envelope(args: &[String]) -> ! {
    let rounds: usize = flag(args, "--rounds")
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let transient_mib: usize = flag(args, "--transient")
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let hold_ms: u64 = flag(args, "--hold-ms")
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let store = flag(args, "--store").map(std::path::PathBuf::from);
    let mut failures: Vec<String> = Vec::new();
    let mut ok_rounds = 0usize;
    for i in 0..rounds {
        let src = format!(
            "type Inner {{ x int }}
type Outer {{ inner Inner }}
fn main() int {{
    var o = Outer {{ inner: Inner {{ x: {i} }} }}
    o.inner.x = o.inner.x + 2
    return o.inner.x
}}
"
        );
        let dir = store
            .clone()
            .unwrap_or_else(|| std::env::temp_dir().join("av820-mem-envelope"));
        match ace_av::data_driver::request_data(Some(&dir), "mem", &src, "d_main", &[]) {
            Ok(r)
                if matches!(
                    r.av,
                    Some(ace_av_core::contract::ExecOutcome::Success { .. })
                ) =>
            {
                ok_rounds += 1;
            }
            Ok(r) => failures.push(format!("round {i}: non-success outcome {:?}", r.av)),
            Err(e) => failures.push(format!("round {i}: {e}")),
        }
    }
    if transient_mib > 0 {
        // The staging buffer must stay ALIVE across several parent-side
        // sampling periods before it is freed — a spike shorter than the
        // poll interval is legitimately missable (poll-quantized evidence).
        let mut v = vec![0u8; transient_mib * 1024 * 1024];
        for chunk in v.chunks_mut(4096 * 64) {
            chunk[0] = 1;
        }
        std::thread::sleep(std::time::Duration::from_millis(hold_ms.max(300)));
        drop(v);
    } else if hold_ms > 0 {
        std::thread::sleep(std::time::Duration::from_millis(hold_ms));
    }
    let line = serde_json::json!({
        "ok": failures.is_empty(),
        "rounds": rounds,
        "ok_rounds": ok_rounds,
        "transient_mib": transient_mib,
        "hold_ms": hold_ms,
        "failures": failures,
    });
    println!("{line}");
    exit(if failures.is_empty() { 0 } else { 4 })
}

fn flag(args: &[String], name: &str) -> Option<String> {
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == name {
            return it.next().cloned();
        }
    }
    None
}

fn restore_run(args: &[String]) -> ! {
    let store_dir = flag(args, "--store").unwrap_or_else(|| usage());
    let owner = flag(args, "--owner").unwrap_or_else(|| usage());
    let entry = flag(args, "--entry").unwrap_or_else(|| usage());
    let manifest_artifact = flag(args, "--manifest-artifact").unwrap_or_else(|| usage());
    let snapshot = flag(args, "--snapshot")
        .map(|s| u64::from_str_radix(s.trim_start_matches("0x"), 16).expect("snapshot hex"))
        .unwrap_or(0);
    // The CURRENT request's capability authorization (F798-R3-02): a
    // trace-requiring module restores only under a live grant.
    let caps: Vec<String> = flag(args, "--caps")
        .map(|c| {
            c.split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default();

    let outcome = ace_av::worker_restore::restore_and_run(
        &PathBuf::from(store_dir),
        &owner,
        &entry,
        &manifest_artifact,
        snapshot,
        &caps,
    );
    let mut line = serde_json::to_string(&outcome).unwrap_or_else(|e| {
        eprintln!("serialize: {}", e);
        exit(3)
    });
    line.push('\n');
    std::io::stdout().write_all(line.as_bytes()).ok();
    exit(if outcome.executed_ok { 0 } else { 4 })
}

/// One request in a fresh process. The wall time covers the full
/// request → outcome span inside this process (store open included).
fn request(args: &[String]) -> ! {
    let store_dir = flag(args, "--store").unwrap_or_else(|| usage());
    let src_file = flag(args, "--src-file").unwrap_or_else(|| usage());
    let entry = flag(args, "--entry").unwrap_or_else(|| usage());
    let project = flag(args, "--project").unwrap_or_else(|| "restart".into());
    let caps: Vec<String> = flag(args, "--caps")
        .map(|c| {
            c.split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default();
    let src = std::fs::read_to_string(&src_file).unwrap_or_else(|e| {
        eprintln!("read {}: {}", src_file, e);
        exit(2)
    });
    let started = std::time::Instant::now();
    let sampler = ace_av::mempeek::PeakSampler::start(5);
    let mut d = ace_av::driver::Driver::with_store(&PathBuf::from(store_dir), &project)
        .unwrap_or_else(|e| {
            eprintln!("store: {}", e);
            exit(3)
        });
    let r = d.request(&src, &entry, &caps);
    let wall_ms = started.elapsed().as_secs_f64() * 1000.0;
    let private_bytes_peak = sampler.stop();
    let payload = serde_json::json!({
        "wall_ms": wall_ms,
        "private_bytes_peak": private_bytes_peak,
        "ok": r.ok(),
        "value": r.value_i32(),
        "diag": r.diag.as_ref().map(|d| format!("{}:{}", d.stage, d.code)),
        "counters": r.counters.iter().map(|(k, v)| (k.clone(), *v)).collect::<std::collections::BTreeMap<String, u64>>(),
        "source_hash": r.source_hash,
    });
    let mut line = serde_json::to_string(&payload).unwrap_or_default();
    line.push('\n');
    std::io::stdout().write_all(line.as_bytes()).ok();
    exit(if r.ok() { 0 } else { 4 })
}

/// PLAN-821 R1-F10: restore a persisted owned module from the store in
/// THIS fresh process and execute — the real NEW-WORKER seam (envelope
/// admission, decode and the FULL deep verification re-run; nothing on
/// disk is trusted). Prints the outcome as one JSON line; non-zero exit
/// unless the restored module verifies AND executes to Success.
fn owned_restore_run(args: &[String]) -> ! {
    let mut store = None;
    let mut owner = String::new();
    let mut entry = String::new();
    let mut snapshot = None;
    let mut types_fp = String::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--store" => store = Some(args[i + 1].clone()),
            "--owner" => owner = args[i + 1].clone(),
            "--entry" => entry = args[i + 1].clone(),
            "--snapshot" => {
                snapshot = Some(
                    u64::from_str_radix(args[i + 1].trim_start_matches("0x"), 16)
                        .expect("snapshot hex"),
                )
            }
            "--types-fp" => types_fp = args[i + 1].clone(),
            other => {
                eprintln!("owned-restore-run: unknown flag `{other}`");
                exit(2);
            }
        }
        i += 2;
    }
    let (Some(store), Some(snapshot)) = (store, snapshot) else {
        eprintln!(
            "owned-restore-run: --store/--owner/--entry/--snapshot/--types-fp are all required"
        );
        exit(2);
    };
    let payload = match ace_av::owned_driver::restore_owned(
        std::path::Path::new(&store),
        &owner,
        &entry,
        snapshot,
        &types_fp,
    ) {
        Ok(ace_av_core::contract::ExecOutcome::Success { value, .. }) => {
            let face = ace_av::owned_fixture::canonical_owned(&value, &Default::default())
                .unwrap_or(serde_json::json!({ "note": "non-canonical" }));
            serde_json::json!({
                "ok": true,
                "restored": true,
                "result": face,
            })
        }
        Ok(other) => serde_json::json!({
            "ok": false,
            "restored": true,
            "outcome": format!("{other:?}"),
        }),
        Err(e) => serde_json::json!({
            "ok": false,
            "restored": false,
            "error": e,
            "dispatched": false,
        }),
    };
    let mut line = serde_json::to_string(&payload).unwrap_or_default();
    line.push('\n');
    std::io::stdout().write_all(line.as_bytes()).ok();
    exit(if payload["ok"].as_bool() == Some(true) {
        0
    } else {
        4
    })
}

/// PLAN-821 T-02: one owned-profile whole-path request in THIS fresh
/// process — the CPU/memory evidence entry. Wall covers the full
/// request → outcome span (store round trip included); the peak is the
/// parent-side-style sampled private-bytes high-water of THIS process.
/// The result face and post-release ledger mirror case-serve's owned
/// branch; the JUDGE is always the caller.
fn owned_request(args: &[String]) -> ! {
    let store_dir = flag(args, "--store").unwrap_or_else(|| usage());
    let src_file = flag(args, "--src-file").unwrap_or_else(|| usage());
    let entry = flag(args, "--entry").unwrap_or_else(|| usage());
    let src = std::fs::read_to_string(&src_file).unwrap_or_else(|e| {
        eprintln!("read {}: {}", src_file, e);
        exit(2)
    });
    let started = std::time::Instant::now();
    let sampler = ace_av::mempeek::PeakSampler::start(5);
    let r = ace_av::owned_driver::request_owned(
        Some(&PathBuf::from(&store_dir)),
        "owned-evidence",
        &src,
        &entry,
        &[],
    );
    let wall_ms = started.elapsed().as_secs_f64() * 1000.0;
    let peak = sampler.stop();
    let payload = match r {
        Ok(mut r) => {
            let av = r.av.take().expect("request_owned sets av");
            let ok = matches!(av, ace_av_core::contract::ExecOutcome::Success { .. });
            let owned = match av {
                ace_av_core::contract::ExecOutcome::Success { value, .. } => {
                    let face = ace_av::owned_fixture::canonical_owned(&value, &r.record_names);
                    match face {
                        Some(face) => {
                            // Host release before the ledger read (the
                            // live=0 oracle's ordering).
                            drop(value);
                            let arena = r.arena.as_ref().expect("owned arena");
                            serde_json::json!({
                                "result": face,
                                "live_after_release": arena.live(),
                                "allocs": arena.alloc_events().iter()
                                    .map(|a| serde_json::json!({ "id": a.id, "bytes": a.bytes }))
                                    .collect::<Vec<_>>(),
                                "frees": arena.free_events().iter()
                                    .map(|e| serde_json::json!({ "id": e.id }))
                                    .collect::<Vec<_>>(),
                            })
                        }
                        None => serde_json::json!({ "error": "non-canonicalizable owned result" }),
                    }
                }
                other => serde_json::json!({ "av": format!("{:?}", other) }),
            };
            serde_json::json!({
                "ok": ok,
                "wall_ms": wall_ms,
                "private_bytes_peak": peak,
                "peak_hot_bytes": r.peak_hot_bytes,
                "peak_staging_bytes": r.peak_staging_bytes,
                "peak_exec_slot_bytes": r.peak_exec_slot_bytes,
                "owned": owned,
                "snapshot": format!("{:016x}", r.snapshot),
            })
        }
        Err(e) => serde_json::json!({
            "ok": false,
            "wall_ms": wall_ms,
            "private_bytes_peak": peak,
            "error": e,
        }),
    };
    let mut line = serde_json::to_string(&payload).unwrap_or_default();
    line.push('\n');
    std::io::stdout().write_all(line.as_bytes()).ok();
    exit(if payload["ok"].as_bool() == Some(true) {
        0
    } else {
        4
    })
}

/// PLAN-824 T-02: one dynamic whole-path request in THIS fresh process -
/// the CPU/memory evidence entry over the frozen fixture (the dynamic
/// profile has no source surface; the input is the worker's programmatic
/// typed fixture admitted by the real gates). Mirrors collections-request
/// plus the portable round axes; the JUDGE is always the caller.
fn dynamic_request(args: &[String]) -> ! {
    let store_dir = flag(args, "--store").unwrap_or_else(|| usage());
    let fixture = flag(args, "--fixture").unwrap_or_else(|| usage());
    let started = std::time::Instant::now();
    let sampler = ace_av::mempeek::PeakSampler::start(5);
    let r = ace_av::dynamic_fixture::request_dynamic(
        Some(&PathBuf::from(&store_dir)),
        "dynamic-evidence",
        &fixture,
    );
    let wall_ms = started.elapsed().as_secs_f64() * 1000.0;
    let peak = sampler.stop();
    let payload = match r {
        Ok(mut r) => {
            let av = r.av.take().expect("request_dynamic sets av");
            let ok = matches!(av, ace_av_core::contract::ExecOutcome::Success { .. });
            let dynamic = match av {
                ace_av_core::contract::ExecOutcome::Success { value, .. } => {
                    let face = ace_av::owned_fixture::canonical_owned(&value, &r.type_names);
                    match face {
                        Some(face) => {
                            drop(value);
                            let arena = r.arena.as_ref().expect("dynamic arena");
                            serde_json::json!({
                                "result": face,
                                "live_after_release": arena.live(),
                                "allocs": arena.alloc_events().iter()
                                    .map(|a| serde_json::json!({ "id": a.id, "bytes": a.bytes }))
                                    .collect::<Vec<_>>(),
                                "frees": arena.free_events().iter()
                                    .map(|e| serde_json::json!({ "id": e.id, "bytes": e.bytes }))
                                    .collect::<Vec<_>>(),
                                "portable_bytes": r.portable_bytes.len(),
                                "portable_roundtrip": r.portable_roundtrip_ok,
                            })
                        }
                        None => {
                            serde_json::json!({ "error": "non-canonicalizable dynamic result" })
                        }
                    }
                }
                other => serde_json::json!({ "av": format!("{:?}", other) }),
            };
            serde_json::json!({
                "ok": ok,
                "wall_ms": wall_ms,
                "private_bytes_peak": peak,
                "dynamic": dynamic,
                "snapshot": format!("{:016x}", r.snapshot),
            })
        }
        Err(e) => serde_json::json!({
            "ok": false,
            "wall_ms": wall_ms,
            "private_bytes_peak": peak,
            "error": e,
        }),
    };
    let mut line = serde_json::to_string(&payload).unwrap_or_default();
    line.push('\n');
    std::io::stdout().write_all(line.as_bytes()).ok();
    exit(if payload["ok"].as_bool() == Some(true) {
        0
    } else {
        4
    })
}

/// PLAN-822 T-09: one collections whole-path request in THIS fresh
/// process — the CPU/memory evidence entry over the frozen fixture (the
/// collections profile has no source surface; the input is the worker's
/// programmatic typed fixture admitted by the real gates). Mirrors
/// owned-request: the parent samples the private-bytes peak, the JUDGE is
/// always the caller.
fn collections_request(args: &[String]) -> ! {
    let store_dir = flag(args, "--store").unwrap_or_else(|| usage());
    let fixture = flag(args, "--fixture").unwrap_or_else(|| usage());
    let started = std::time::Instant::now();
    let sampler = ace_av::mempeek::PeakSampler::start(5);
    let r = ace_av::collections_fixture::request_collections(
        Some(&PathBuf::from(&store_dir)),
        "collections-evidence",
        &fixture,
    );
    let wall_ms = started.elapsed().as_secs_f64() * 1000.0;
    let peak = sampler.stop();
    let payload = match r {
        Ok(mut r) => {
            let av = r.av.take().expect("request_collections sets av");
            let ok = matches!(av, ace_av_core::contract::ExecOutcome::Success { .. });
            let collections = match av {
                ace_av_core::contract::ExecOutcome::Success { value, .. } => {
                    let face = ace_av::owned_fixture::canonical_owned(&value, &r.type_names);
                    match face {
                        Some(face) => {
                            // Host release before the ledger read (the
                            // live=0 oracle's ordering).
                            drop(value);
                            let arena = r.arena.as_ref().expect("collections arena");
                            serde_json::json!({
                                "result": face,
                                "live_after_release": arena.live(),
                                "allocs": arena.alloc_events().iter()
                                    .map(|a| serde_json::json!({ "id": a.id, "bytes": a.bytes }))
                                    .collect::<Vec<_>>(),
                                "frees": arena.free_events().iter()
                                    .map(|e| serde_json::json!({ "id": e.id, "bytes": e.bytes }))
                                    .collect::<Vec<_>>(),
                            })
                        }
                        None => serde_json::json!({
                            "error": "non-canonicalizable collections result"
                        }),
                    }
                }
                other => serde_json::json!({ "av": format!("{:?}", other) }),
            };
            serde_json::json!({
                "ok": ok,
                "wall_ms": wall_ms,
                "private_bytes_peak": peak,
                "peak_hot_bytes": r.peak_hot_bytes,
                "peak_staging_bytes": r.peak_staging_bytes,
                "peak_exec_slot_bytes": r.peak_exec_slot_bytes,
                "collections": collections,
                "snapshot": format!("{:016x}", r.snapshot),
            })
        }
        Err(e) => serde_json::json!({
            "ok": false,
            "wall_ms": wall_ms,
            "private_bytes_peak": peak,
            "error": e,
        }),
    };
    let mut line = serde_json::to_string(&payload).unwrap_or_default();
    line.push('\n');
    std::io::stdout().write_all(line.as_bytes()).ok();
    exit(if payload["ok"].as_bool() == Some(true) {
        0
    } else {
        4
    })
}

/// Repeated GC until the stop file appears (real cross-process concurrency
/// against requests in other processes).
fn gc_loop(args: &[String]) -> ! {
    let store_dir = flag(args, "--store").unwrap_or_else(|| usage());
    let stop_file = flag(args, "--stop-file").unwrap_or_else(|| usage());
    let interval_ms: u64 = flag(args, "--interval-ms")
        .and_then(|s| s.parse().ok())
        .unwrap_or(25);
    let store =
        ace_artifacts::store::ManagedStore::open(&PathBuf::from(store_dir)).unwrap_or_else(|e| {
            eprintln!("store: {}", e);
            exit(3)
        });
    let sampler = ace_av::mempeek::PeakSampler::start(10);
    let cfg = ace_artifacts::store::gc::gc_config_default();
    let mut passes = 0u64;
    while !std::path::Path::new(&stop_file).exists() {
        let _ = ace_artifacts::store::gc::run_gc(&store, cfg);
        passes += 1;
        std::thread::sleep(std::time::Duration::from_millis(interval_ms));
    }
    let peak = sampler.stop();
    // Machine-readable peak line for the parent bench to fold in.
    eprintln!("GCPeak={}", peak);
    eprintln!("gc-loop: {} passes", passes);
    exit(0)
}

/// The av-core identity a recipe's response must echo (admission mirror
/// of the parent-side constants): core=av.core-i32/1, data=av.data/1,
/// owned=av.owned/1 (PLAN-821).
fn core_version_for(recipe: &str) -> &'static str {
    match recipe {
        // PLAN-866: the resident recipe rides the scalar profile identity.
        "ac-av/resident-run-v1" => "av.core-i32/1",
        "ac-av/data-run-v1" => ace_av_core::contract::AV_DATA_PROFILE,
        // PLAN-914: the data INCREMENTAL recipe rides the same data profile.
        "ac-av/data-incremental-v1" => ace_av_core::contract::AV_DATA_PROFILE,
        "ac-av/owned-run-v1" => ace_av_core::contract::AV_OWNED_PROFILE,
        "ac-av/collections-run-v1" => ace_av_core::contract::AV_COLLECTIONS_PROFILE,
        // PLAN-864: the collections SOURCE recipe rides the same profile-4
        // core identity (the source frontend lowers onto it unchanged).
        "ac-av/collections-source-run-v1" => ace_av_core::contract::AV_COLLECTIONS_PROFILE,
        // PLAN-964: the aggregates SOURCE recipe lowers through the
        // closures-superset entry — same av.closures/1 identity.
        "ac-av/aggregates-source-run-v1" => ace_av_core::contract::AV_CLOSURES_PROFILE,
        "ac-av/closures-run-v1" => ace_av_core::contract::AV_CLOSURES_PROFILE,
        "ac-av/closures-source-run-v1" => ace_av_core::contract::AV_CLOSURES_PROFILE,
        // PLAN-912: the FUNCTION-session closures source recipe rides the
        // same av.closures/1 profile identity (same wire/runtime contract).
        "ac-av/closures-fn-run-v1" => ace_av_core::contract::AV_CLOSURES_PROFILE,
        // PLAN-913: the source-bound recovery recipe — same closures wire,
        // same profile; only the binding/restore phase differs.
        "ac-av/closures-recovery-run-v1" => ace_av_core::contract::AV_CLOSURES_PROFILE,
        // PLAN-1078: the ordinary AV language-source recipe lowers through
        // the same closures-superset wire family (aggregates face).
        "ac-av/language-source-run-v1" => ace_av_core::contract::AV_CLOSURES_PROFILE,
        "ac-av/dynamic-run-v1" => ace_av_core::contract::AV_DYNAMIC_PROFILE,
        _ => ace_av_core::contract::AV_PROFILE,
    }
}

/// PLAN-798 T-07 AutoDown probe envelope (`avworker/1`): one bounded
/// request on stdin → one response on stdout. The worker NEVER sees the
/// check's expected outcomes — it reports the pipeline's observed result
/// and the parent-side runner judges. Request cap 4 MiB (probe metadata
/// budget); the run store is a fresh per-request scratch under the given
/// store root.
/// PLAN-914 (I04/I09): the DATA-profile INCREMENTAL recipe. A retained
/// `DataIncrementalSession` is driven by the request's steps; every edit
/// reports the dependency-precise rebuild set it really produced and the
/// per-def resident code identities before/after, so the PARENT can judge
/// which defs were rebuilt and which kept their resident code object.
fn data_incremental_case(req: &serde_json::Value) -> Result<serde_json::Value, String> {
    use base64::Engine;
    let source = req["source_b64"]
        .as_str()
        .and_then(|b| base64::engine::general_purpose::STANDARD.decode(b).ok())
        .ok_or("missing/invalid source_b64")?;
    let source = String::from_utf8(source).map_err(|_| "source is not utf-8")?;
    let entry = req["entry"].as_str().unwrap_or("d_main").to_string();
    let caps: Vec<String> = req["caps"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|c| c.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default();
    let steps = req["steps"].as_array().ok_or("steps")?;
    if steps.last().and_then(|s| s["op"].as_str()) != Some("run") {
        return Err("the data-incremental sequence must end with a run step".into());
    }
    let mut session = ace_av::data_session::DataIncrementalSession::warmup(&source, &entry, &caps)?;
    let mut current = source.clone();
    let mut step_outs: Vec<serde_json::Value> = Vec::new();
    let id_map = |m: &std::collections::BTreeMap<String, ace_av::data_session::CodeIdentity>| {
        serde_json::json!(m
            .iter()
            .map(|(k, v)| (k.clone(), serde_json::json!([v.ptr, v.generation])))
            .collect::<std::collections::BTreeMap<_, _>>())
    };
    for st in steps {
        match st["op"].as_str().unwrap_or("") {
            "run" => {
                let value = session.run()?;
                step_outs.push(serde_json::json!({
                    "op": "run",
                    "outcome": "success",
                    "value": value.as_i32(),
                    "channel": "value",
                    "source_hash": format!("{:016x}", ace_av_core::contract::fnv1a64(current.as_bytes())),
                    "wall_ms": 0.0,
                    "counters": session.counters(),
                    "trace": [],
                }));
            }
            "edit-source" => {
                let from = st["from"].as_str().ok_or("missing from")?;
                let to = st["to"].as_str().ok_or("missing to")?;
                let hits = current.matches(from).count();
                if hits != 1 {
                    return Err(format!(
                        "edit-source literal matched {hits} times (expected exactly once)"
                    ));
                }
                let next = current.replacen(from, to, 1);
                let before = session.identity_all();
                let rebuilt = session.apply_source(&next)?;
                let after = session.identity_all();
                current = next;
                step_outs.push(serde_json::json!({
                    "op": "edit-source",
                    "outcome": "edited",
                    "rebuilt_defs": rebuilt,
                    "identities_before": id_map(&before),
                    "identities_after": id_map(&after),
                    "counters": session.counters(),
                    "wall_ms": 0.0,
                }));
            }
            "partial-rebuild" => {
                // PLAN-914 (I09): the CONTROLLED partial rebuild — only the
                // named defs are rebuilt against the edited source while the
                // other residents stay; the link/env-contract gate must
                // REFUSE the incompatible mix (the transactional prepare
                // never installs a rejected mix).
                let from = st["from"].as_str().ok_or("missing from")?;
                let to = st["to"].as_str().ok_or("missing to")?;
                let hits = current.matches(from).count();
                if hits != 1 {
                    return Err(format!(
                        "partial-rebuild literal matched {hits} times (expected exactly once)"
                    ));
                }
                let next = current.replacen(from, to, 1);
                let defs: Vec<&str> = st["defs"]
                    .as_array()
                    .map(|a| a.iter().filter_map(|d| d.as_str()).collect())
                    .unwrap_or_default();
                match session.apply_source_partial(&next, &defs) {
                    Ok(rebuilt) => {
                        return Err(format!("partial rebuild unexpectedly linked: {rebuilt:?}"))
                    }
                    Err(e) if e.contains("env-contract") || e.contains("link rejected") => {
                        // The link gate's typed refusal of the incompatible
                        // mix: an env-contract drift or a signature mismatch.
                        let kind = if e.contains("env-contract") {
                            "env-contract"
                        } else {
                            "link-rejected"
                        };
                        step_outs.push(serde_json::json!({
                            "op": "partial-rebuild",
                            "outcome": "refused",
                            "refusal": {"kind": kind, "reason": e},
                            "wall_ms": 0.0,
                        }));
                    }
                    Err(e) => {
                        return Err(format!("partial rebuild failed with a non-refusal: {e}"))
                    }
                }
            }
            other => {
                return Err(format!(
                    "the data-incremental recipe does not take {other:?} steps"
                ))
            }
        }
    }
    Ok(serde_json::json!({
        "recipe": "ac-av/data-incremental-v1",
        "steps": step_outs,
        "worker_version": EXPECTED_WORKER_VERSION,
        "av_core_version": core_version_for("ac-av/data-incremental-v1"),
    }))
}
/// PLAN-915: the R02/R03 scenario recipe. One `run` step selects either a
/// frozen corpus source (`source:<l04|l05|v05|k02>`, swept over EVERY
/// allocation attempt) or a typed stale-Place witness
/// (`place:<push|insert|remove|replace>`). The worker reports operational
/// facts only — it never sees the parent's frozen expectation table.
fn resource_case(req: &serde_json::Value) -> Result<serde_json::Value, String> {
    use ace_av::resource_915::{self, PlaceMutation, SourceFrontend};
    use base64::Engine;
    let entry = req["entry"]
        .as_str()
        .ok_or("missing entry (source:<id>|place:<mutation>)")?;
    let steps = req["steps"].as_array().ok_or("steps")?;
    if steps.len() != 1 || steps[0]["op"].as_str() != Some("run") {
        return Err("the resource recipe takes exactly one run step".into());
    }
    let started = std::time::Instant::now();
    let (step, core_version) = if let Some(id) = entry.strip_prefix("source:") {
        let source = req["source_b64"]
            .as_str()
            .and_then(|b| base64::engine::general_purpose::STANDARD.decode(b).ok())
            .ok_or("missing/invalid source_b64")?;
        let source = String::from_utf8(source).map_err(|_| "source is not utf-8")?;
        let (frontend, core) = if id.starts_with("k02") {
            (
                SourceFrontend::Closures,
                ace_av_core::contract::AV_CLOSURES_PROFILE,
            )
        } else {
            (
                SourceFrontend::Collections,
                ace_av_core::contract::AV_COLLECTIONS_PROFILE,
            )
        };
        let mut facts = resource_915::source_fault_sweep(&source, "main", frontend)?;
        let mode = std::env::var("AV915_SABOTAGE").unwrap_or_default();
        if mode == "drop-point" {
            // Test-only negative control (never set in production): a worker
            // that skips one allocation point must be rejected by the
            // parent's frozen attempt count.
            if let Some(points) = facts["arena_points"].as_array_mut() {
                points.pop();
            }
        }
        let value = facts["source_value"].as_i64().unwrap_or(0) as i32;
        (
            serde_json::json!({
                "op": "run",
                "outcome": "success",
                "value": value,
                "source_hash": format!("{:016x}", ace_av_core::contract::fnv1a64(source.as_bytes())),
                "resource": facts,
                "wall_ms": started.elapsed().as_secs_f64() * 1000.0,
            }),
            core,
        )
    } else if entry == "capture:clone" {
        let source = req["source_b64"]
            .as_str()
            .and_then(|b| base64::engine::general_purpose::STANDARD.decode(b).ok())
            .ok_or("missing/invalid source_b64")?;
        let source = String::from_utf8(source).map_err(|_| "source is not utf-8")?;
        let facts = resource_915::capture_clone_sweep()?;
        (
            serde_json::json!({
                "op": "run",
                "outcome": "success",
                "value": null,
                "source_hash": format!("{:016x}", ace_av_core::contract::fnv1a64(source.as_bytes())),
                "capture": facts,
                "wall_ms": started.elapsed().as_secs_f64() * 1000.0,
            }),
            ace_av_core::contract::AV_CLOSURES_PROFILE,
        )
    } else if let Some(name) = entry.strip_prefix("place:") {
        let source = req["source_b64"]
            .as_str()
            .and_then(|b| base64::engine::general_purpose::STANDARD.decode(b).ok())
            .ok_or("missing/invalid source_b64")?;
        let source = String::from_utf8(source).map_err(|_| "source is not utf-8")?;
        let mutation =
            PlaceMutation::parse(name).ok_or_else(|| format!("unknown place mutation {name}"))?;
        let mode = std::env::var("AV915_SABOTAGE").unwrap_or_default();
        // Test-only measurement control: drive the wrong access-before-validate
        // order so the parent's frozen `buffer_reads == 1` must go red.
        let access_first = mode == "read-first";
        let mut sequence = resource_915::place_sequence_with(mutation, access_first)?;
        if mode == "no-stale" {
            // Test-only negative control: a worker that claims the stale use
            // did not happen must be rejected by the frozen place table.
            sequence["stale"]["facts"]["get_stale"] = serde_json::json!(0);
        }
        (
            serde_json::json!({
                "op": "run",
                "outcome": "success",
                "value": null,
                "source_hash": format!("{:016x}", ace_av_core::contract::fnv1a64(source.as_bytes())),
                "place": sequence,
                "wall_ms": started.elapsed().as_secs_f64() * 1000.0,
            }),
            ace_av_core::contract::AV_COLLECTIONS_PROFILE,
        )
    } else {
        return Err(format!(
            "resource entry `{entry}` is neither source:<id> nor place:<mutation>"
        ));
    };
    Ok(serde_json::json!({
        "recipe": ace_av::resource_915::RESOURCE_RECIPE,
        "steps": [step],
        "worker_version": EXPECTED_WORKER_VERSION,
        "av_core_version": core_version,
    }))
}

fn case_serve() -> ! {
    use std::io::Read;
    const REQUEST_CAP: usize = 4 * 1024 * 1024;
    let mut buf = Vec::new();
    match std::io::stdin()
        .take(REQUEST_CAP as u64 + 1)
        .read_to_end(&mut buf)
    {
        Ok(n) if n > REQUEST_CAP => {
            eprintln!("request exceeds {REQUEST_CAP} bytes");
            exit(2);
        }
        Ok(_) => {}
        Err(e) => {
            eprintln!("read stdin: {e}");
            exit(2);
        }
    }
    let req: serde_json::Value = match serde_json::from_slice(&buf) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("bad request json: {e}");
            exit(2);
        }
    };
    let response = case_request(req);
    let mut line = serde_json::to_string(&response).unwrap_or_default();
    line.push('\n');
    std::io::stdout().write_all(line.as_bytes()).ok();
    exit(0)
}

/// PLAN-1251: the 979 node CPU observer as its own operation. The Windows
/// direct AC parent observes a case's `nodes` oracle by running the shared
/// producer on the exact same source (`mn-worker.rs` `observe_node_facts`);
/// a Linux runner has no parent process for a bare ELF, so the same
/// observation is served from the worker.
///
/// stdin: `{"source_b64", "source_path"}`. stdout: one line
/// `{"schema":"avworker/1","op":"node-observe","nodes":[…]|null}` — `null`
/// when the source declares no node or the H0 observation yields none (the
/// caller judges that as "nothing observed", never as a worker failure).
fn node_observe() -> ! {
    use base64::Engine;
    use std::io::Read;
    const REQUEST_CAP: usize = 4 * 1024 * 1024;
    let mut buf = Vec::new();
    match std::io::stdin()
        .take(REQUEST_CAP as u64 + 1)
        .read_to_end(&mut buf)
    {
        Ok(n) if n > REQUEST_CAP => {
            eprintln!("request exceeds {REQUEST_CAP} bytes");
            exit(2);
        }
        Ok(_) => {}
        Err(e) => {
            eprintln!("read stdin: {e}");
            exit(2);
        }
    }
    let req: serde_json::Value = match serde_json::from_slice(&buf) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("bad request json: {e}");
            exit(2);
        }
    };
    let source = match req["source_b64"]
        .as_str()
        .and_then(|b| base64::engine::general_purpose::STANDARD.decode(b).ok())
        .ok_or("missing/invalid source_b64")
        .and_then(|bytes| String::from_utf8(bytes).map_err(|_| "source is not utf-8"))
    {
        Ok(source) => source,
        Err(error) => {
            eprintln!("{error}");
            exit(2);
        }
    };
    let path = req["source_path"].as_str().unwrap_or("main.at");
    let nodes = ace_av::language_source_worker::observe_node_facts(&source, path);
    let mut line = serde_json::to_string(&serde_json::json!({
        "schema": "avworker/1",
        "op": "node-observe",
        "nodes": nodes,
    }))
    .unwrap_or_default();
    line.push('\n');
    std::io::stdout().write_all(line.as_bytes()).ok();
    exit(0)
}

/// Same per-request pipeline for the independent and test-group transports.
/// Returning drops every request-owned driver before the next item is admitted.
fn case_request(req: serde_json::Value) -> serde_json::Value {
    let recipe = req["recipe"].as_str().unwrap_or_default().to_string();
    let nonce = req["nonce"].as_str().unwrap_or_default().to_string();
    let request_hash = req["request_hash"].as_str().unwrap_or_default().to_string();
    let echo = |ok: serde_json::Value| {
        serde_json::json!({
            "schema": "avworker/1",
            "nonce": nonce,
            "request_hash": request_hash,
            "ok": ok,
        })
    };
    if recipe == "ac-av/resource-run-v1" {
        return match resource_case(&req) {
            Ok(ok) => echo(ok),
            Err(error) => {
                eprintln!("resource request: {error}");
                exit(2);
            }
        };
    }
    if recipe == "ac-av/data-incremental-v1" {
        return match data_incremental_case(&req) {
            Ok(ok) => echo(ok),
            Err(error) => {
                eprintln!("data-incremental request: {error}");
                exit(2);
            }
        };
    }
    // PLAN-968: the scheduler recipe producer (task actor sources).
    if recipe == ace_av::sched_worker::RECIPE {
        return match ace_av::sched_worker::serve(&req) {
            Ok(observations) => echo(observations),
            Err(error) => {
                eprintln!("scheduler request: {error}");
                exit(2);
            }
        };
    }
    // PLAN-1078: the ordinary AV language-source recipe producer.
    if recipe == ace_av::language_source_worker::RECIPE {
        return match ace_av::language_source_worker::serve(&req) {
            Ok(observations) => echo(observations),
            Err(error) => {
                eprintln!("language-source request: {error}");
                exit(2);
            }
        };
    }
    if recipe == ace_av::console_worker::RECIPE {
        return match ace_av::console_worker::serve(&req) {
            Ok(observations) => echo(observations),
            Err(error) => {
                eprintln!("console request: {error}");
                exit(2);
            }
        };
    }
    let data_recipe = recipe == "ac-av/data-run-v1";
    // PLAN-821 T-02: the owned-profile recipe (`avworker/1` envelope domain
    // — the recipe id itself is the discriminator, no field grows).
    let owned_recipe = recipe == "ac-av/owned-run-v1";
    // PLAN-919: the per-owner lifecycle recipe — a REAL source program on
    // one of the two admitted production profiles (`profile`: owned |
    // collections) with the lifecycle channel on and the R06 exit knobs
    // (`limits.max_steps` / `limits.wall_ms` / `cancel_after_ms`). The
    // request carries operations and budgets only — never expectations.
    let resource_events_recipe = recipe == "ac-av/resource-events-v1";
    let resource_events_profile: Option<ace_av::resource_events::SourceProfile> =
        if resource_events_recipe {
            match req["profile"]
                .as_str()
                .and_then(ace_av::resource_events::SourceProfile::from_wire)
            {
                Some(p) => Some(p),
                None => {
                    eprintln!("resource-events: profile must be owned|collections");
                    exit(2);
                }
            }
        } else {
            None
        };
    let resource_events_core: Option<&'static str> = resource_events_profile.map(|p| match p {
        ace_av::resource_events::SourceProfile::Owned => ace_av_core::contract::AV_OWNED_PROFILE,
        ace_av::resource_events::SourceProfile::Collections => {
            ace_av_core::contract::AV_COLLECTIONS_PROFILE
        }
    });
    // PLAN-822 T-02: the collections-profile recipe (avworker/1 envelope
    // domain; the recipe id is the discriminator).
    let collections_recipe = recipe == "ac-av/collections-run-v1";
    // PLAN-864: the collections SOURCE recipe — real .at sources through
    // the collections frontend onto the frozen 822 execution.
    let collections_source_recipe = recipe == "ac-av/collections-source-run-v1";
    // PLAN-964: the aggregates SOURCE recipe — real .at sources through
    // the aggregates frontend (objects/nil/fstr) onto the same closures-
    // superset lowering/runtime the crate-level M2 tests drive.
    let aggregates_source_recipe = recipe == "ac-av/aggregates-source-run-v1";
    // PLAN-865: real closures-profile source through per-function units and
    // the existing closures update/link/runtime session.
    let closures_source_recipe = recipe == "ac-av/closures-source-run-v1";
    // PLAN-912: the single-function closures recipe — the FUNCTION session
    // (retained frontend + registry + per-unit zero production).
    let closures_fn_recipe = recipe == "ac-av/closures-fn-run-v1";
    // PLAN-913: the source-bound recovery recipe (publish → restore in a
    // fresh process → the next warm edit through the restored context).
    let closures_recovery_recipe = recipe == "ac-av/closures-recovery-run-v1";
    // PLAN-866: the resident-online recipe — one continuously-running
    // guest chain (fuel slices, edits at call-boundary safety points).
    let resident_recipe = recipe == "ac-av/resident-run-v1";
    let loaded_recipe = recipe == "ac-av/loaded-run-v1";
    let closures_recipe = recipe == "ac-av/closures-run-v1";
    let closures_fixture_id = req["closures_fixture"].as_str().map(|s| s.to_string());
    // PLAN-824: the dynamic-profile recipe (avworker/1 envelope domain).
    let dynamic_recipe = recipe == "ac-av/dynamic-run-v1";
    // PLAN-826: the compact-wire recipe (avworker/1 envelope domain; the
    // recipe id is the discriminator) — the scalar profile over the AVAC
    // wire generation (codec-dimensioned cache namespace + compact
    // admission).
    let compact_recipe = recipe == "ac-av/compact-run-v1";
    // PLAN-820 F820-R6-01: the typed-fixture entry (`av.entry` of the
    // form `typed:<id>`, validated by the parent against its OWN frozen
    // table before the request) selects a frozen av.data-fixture/1 input
    // instead of a record source.
    let typed_fixture = req["typed_fixture"].as_str().map(|s| s.to_string());
    // PLAN-821: the owned-fixture entry (`owned:<id>`, parent-validated
    // first) selects a frozen av.owned-fixture/1 source.
    let owned_fixture = req["owned_fixture"].as_str().map(|s| s.to_string());
    // PLAN-822: the collections-fixture entry (`collections:<id>`,
    // parent-validated first) selects a frozen av-collections fixture.
    let collections_fixture_id = req["collections_fixture"].as_str().map(|s| s.to_string());
    // PLAN-824: the dynamic-fixture entry (`dynamic:<id>`, parent-validated
    // first) selects a frozen av-dynamic fixture.
    let dynamic_fixture_id = req["dynamic_fixture"].as_str().map(|s| s.to_string());
    if recipe != "ac-av/core-run-v1"
        && !data_recipe
        && !owned_recipe
        && !resource_events_recipe
        && !collections_recipe
        && !collections_source_recipe
        && !aggregates_source_recipe
        && !closures_source_recipe
        && !closures_fn_recipe
        && !closures_recovery_recipe
        && !resident_recipe
        && !loaded_recipe
        && !closures_recipe
        && !dynamic_recipe
        && !compact_recipe
    {
        eprintln!("unknown recipe {recipe}");
        exit(2);
    }
    // Steps contract (T-07 edit-session, F798-R3-07): run + edit-source
    // steps; a sequence may LEAD with edits (the measured formal window)
    // but must END with the judged run; edits apply to the materialized
    // source before any leading run executes.
    let steps_json = match req["steps"].as_array() {
        Some(a)
            if !a.is_empty()
                && (a[a.len() - 1]["op"].as_str() == Some("run")
                    || (resident_recipe
                        && a[a.len() - 1]["op"].as_str() == Some("resident-finish"))) =>
        {
            a.clone()
        }
        _ => {
            eprintln!(
                "step sequences must end with a {} step",
                if resident_recipe {
                    "resident-finish"
                } else {
                    "run"
                }
            );
            exit(2);
        }
    };
    let source = match req["source_b64"].as_str().and_then(|b| {
        use base64::Engine;
        base64::engine::general_purpose::STANDARD.decode(b).ok()
    }) {
        Some(s) => s,
        None => {
            eprintln!("missing/invalid source_b64");
            exit(2);
        }
    };
    let source = match String::from_utf8(source) {
        Ok(s) => s,
        Err(_) => {
            eprintln!("source is not utf-8");
            exit(2);
        }
    };
    let entry = req["entry"].as_str().unwrap_or("d_main").to_string();
    let caps: Vec<String> = req["caps"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|c| c.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default();
    let store_root = req["store_root"].as_str().unwrap_or_default().to_string();
    if store_root.is_empty() {
        eprintln!("missing store_root");
        exit(2);
    }
    // Session model (F798-R3-07): with an explicit `session` id the store
    // directory is SHARED across worker calls of that session (the formal
    // two-call window: warm-up call, then the measured edit+run call over
    // the warm store) and the PARENT owns cleanup — the worker never
    // removes it. Without a session the store stays private per request
    // and is removed on completion.
    let session = req["session"].as_str().map(String::from);
    if let Some(s) = &session {
        if s.is_empty()
            || s.len() > 64
            || !s
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            eprintln!("invalid session id");
            exit(2);
        }
    }
    let mut store_dir = std::path::PathBuf::from(&store_root);
    match &session {
        Some(s) => store_dir.push(format!("case-{s}")),
        None => store_dir.push(format!("case-{}", nonce.get(0..16).unwrap_or("x"))),
    }
    if session.is_none() {
        let _ = std::fs::remove_dir_all(&store_dir);
    }
    // PLAN-862: the SOURCE-profile selector (append-only). Absent keeps the
    // historical scalar path byte-for-byte; "entry-unit" serves
    // `auto.source.entry-unit.draft` → `av.entry-unit/1` on the `AVAU` wire.
    let entry_unit_profile = match req.get("profile").and_then(|p| p.as_str()) {
        None => false,
        Some("entry-unit") => {
            if recipe != "ac-av/core-run-v1" {
                eprintln!("the entry-unit profile belongs to ac-av/core-run-v1, not {recipe}");
                exit(2);
            }
            true
        }
        // PLAN-919: the lifecycle recipe's profile selector (owned |
        // collections) is validated by the recipe's own gate below.
        Some("owned") | Some("collections") if recipe == "ac-av/resource-events-v1" => false,
        Some(other) => {
            eprintln!("unknown request profile {other:?}");
            exit(2);
        }
    };
    let mut d = if data_recipe || resident_recipe {
        None
    } else {
        let mut driver = ace_av::driver::Driver::with_store(&store_dir, "autodown-case")
            .unwrap_or_else(|e| {
                eprintln!("store: {e}");
                exit(3)
            });
        if compact_recipe {
            driver.set_wire_compact();
        }
        if entry_unit_profile {
            driver.set_profile(ace_av::driver::RequestProfile::EntryUnit);
        }
        Some(driver)
    };

    let replace_once = |src: &str, from: &str, to: &str| -> Result<String, String> {
        let hits = src.matches(from).count();
        if hits != 1 {
            return Err(format!(
                "edit-source literal matched {hits} times (expected exactly once)"
            ));
        }
        Ok(src.replacen(from, to, 1))
    };

    let mut current_source = source;
    let mut closures_source_session = if closures_source_recipe {
        Some(ace_av::closures_865_support::ClosuresSourceSession::new(
            &store_dir,
        ))
    } else {
        None
    };
    // PLAN-912: lazily created per source path (the path pins the store's
    // source-snapshot axis exactly like the 865 recipe).
    let mut closures_fn_session: Option<ace_av::closures_fn_session::ClosuresFunctionSession> =
        None;
    // PLAN-913: the restored FUNCTION session (created by the first restore
    // run of a recovery check; later runs in this process are warm edits).
    let mut recovery_session: Option<ace_av::closures_fn_session::ClosuresFunctionSession> = None;
    // PLAN-866: the resident-online serving state — ONE chain (the 828
    // session + the resident driver, frozen 64-step fuel slices), created
    // lazily on the first resident step; the names of functions edited
    // this session feed the structural zero-rework counter.
    let mut resident: Option<ace_av::resident::ResidentRunner> = None;
    let mut resident_edited: Vec<String> = Vec::new();
    let mut resident_apply_counters: std::collections::BTreeMap<String, u64> =
        std::collections::BTreeMap::new();
    fn resident_runner<'a>(
        slot: &'a mut Option<ace_av::resident::ResidentRunner>,
        source: &str,
        entry: &str,
        caps: &[String],
    ) -> Result<&'a mut ace_av::resident::ResidentRunner, String> {
        if slot.is_none() {
            let session = ace_av::session::warmup(source, entry, caps)?;
            *slot = Some(ace_av::resident::ResidentRunner::start(
                session,
                ace_av::resident::ResidentConfig {
                    slice_steps: 64,
                    ..std::default::Default::default()
                },
            ));
        }
        Ok(slot.as_mut().expect("just ensured"))
    }
    let mut step_outs: Vec<serde_json::Value> = Vec::new();
    for st in steps_json.iter() {
        let step_started = std::time::Instant::now();
        match st["op"].as_str() {
            Some("edit-source") => {
                let from = st["from"].as_str().unwrap_or_default();
                let to = st["to"].as_str().unwrap_or_default();
                if resident_recipe {
                    // PLAN-866: the edit is PREPARED AND QUEUED against the
                    // live session (old-source byte coordinates of the
                    // session's CURRENT source), never installed here —
                    // installation happens at the next call-boundary safety
                    // point via resident-apply.
                    let r = match resident_runner(&mut resident, &current_source, &entry, &caps) {
                        Ok(r) => r,
                        Err(e) => {
                            eprintln!("resident warmup: {e}");
                            exit(3);
                        }
                    };
                    let session_src = r.session().src().to_string();
                    let hits = session_src.matches(from).count();
                    if hits != 1 {
                        eprintln!("edit-source literal matched {hits} times in the session source");
                        exit(2);
                    }
                    let pos = session_src.find(from).expect("unique match checked");
                    match r.submit_edit(
                        pos as u64,
                        (pos + from.len()) as u64,
                        to.as_bytes().to_vec(),
                    ) {
                        Ok(Ok(())) => {}
                        Ok(Err(out)) => {
                            eprintln!("resident prepare rejected: {:?}", out.non_fast_path_reason);
                            exit(2);
                        }
                        Err(e) => {
                            eprintln!("resident prepare: {e}");
                            exit(2);
                        }
                    }
                    if let Some(c) = r.pending().last() {
                        resident_edited.push(c.changed_name().to_string());
                    }
                }
                match replace_once(&current_source, from, to) {
                    Ok(next) => {
                        current_source = next;
                        step_outs.push(serde_json::json!({
                            "op": "edit-source",
                            "outcome": "edited",
                            "wall_ms": step_started.elapsed().as_secs_f64() * 1000.0,
                        }));
                    }
                    Err(e) => {
                        // A non-discriminating edit literal is a request
                        // error (the parent validates the same rule).
                        eprintln!("{e}");
                        exit(2);
                    }
                }
            }
            Some("resident-slice") => {
                let slices = st["slices"].as_u64().unwrap_or(0);
                if slices == 0 {
                    eprintln!("resident-slice needs a positive `slices` count");
                    exit(2);
                }
                let r = match resident_runner(&mut resident, &current_source, &entry, &caps) {
                    Ok(r) => r,
                    Err(e) => {
                        eprintln!("resident warmup: {e}");
                        exit(3);
                    }
                };
                for _ in 0..slices {
                    r.slice();
                }
                let mut counters = std::collections::BTreeMap::new();
                counters.insert(
                    "resident:slices".to_string(),
                    r.counters().get("resident:slices").copied().unwrap_or(0),
                );
                counters.insert("resident:guest_steps".to_string(), r.total_steps());
                counters.insert("resident:chain_entries".to_string(), r.chain_entries());
                step_outs.push(serde_json::json!({
                    "op": "resident-slice",
                    "outcome": "sliced",
                    "value": null,
                    "trap": null,
                    "diag": null,
                    "counters": counters,
                    "source_hash": String::new(),
                    "wall_ms": step_started.elapsed().as_secs_f64() * 1000.0,
                }));
            }
            Some("resident-apply") => {
                let r = match resident_runner(&mut resident, &current_source, &entry, &caps) {
                    Ok(r) => r,
                    Err(e) => {
                        eprintln!("resident warmup: {e}");
                        exit(3);
                    }
                };
                let queued = r.pending().len();
                let mut installed = 0u64;
                let mut refused = 0u64;
                let mut boundary_steps = 0u64;
                let mut visibility_us = 0u64;
                for _ in 0..queued {
                    let sp = r.apply_pending_at_safety_point();
                    if sp.edit.ok {
                        installed += 1;
                        if let Some(b) = sp.steps_at_boundary {
                            boundary_steps = b;
                        }
                        if let Some(v) = sp.visibility {
                            visibility_us = visibility_us.max(v.as_micros() as u64);
                        }
                    } else {
                        refused += 1;
                    }
                    if r.state() != ace_av::resident::ResidentState::Running {
                        break;
                    }
                }
                let mut counters = std::collections::BTreeMap::new();
                counters.insert("resident:installed".to_string(), installed);
                counters.insert("resident:refused".to_string(), refused);
                counters.insert("resident:boundary_steps".to_string(), boundary_steps);
                counters.insert("resident:visibility_us".to_string(), visibility_us);
                // F-866-R4: the authoritative CUMULATIVE swap ledger from
                // the runner (this apply's contribution is `installed`).
                counters.insert(
                    "resident:swaps".to_string(),
                    r.counters().get("resident:swaps").copied().unwrap_or(0),
                );
                counters.insert("resident:chain_entries".to_string(), r.chain_entries());
                resident_apply_counters = counters.clone();
                step_outs.push(serde_json::json!({
                    "op": "resident-apply",
                    "outcome": "applied",
                    "value": null,
                    "trap": null,
                    "diag": null,
                    "counters": counters,
                    "source_hash": String::new(),
                    "wall_ms": step_started.elapsed().as_secs_f64() * 1000.0,
                }));
            }
            Some("resident-finish") => {
                let r = match resident_runner(&mut resident, &current_source, &entry, &caps) {
                    Ok(r) => r,
                    Err(e) => {
                        eprintln!("resident warmup: {e}");
                        exit(3);
                    }
                };
                let mut guard = 0u64;
                while r.state() == ace_av::resident::ResidentState::Running {
                    r.slice();
                    guard += 1;
                    if guard > 2_000_000 {
                        eprintln!("resident-finish exceeded the slice guard");
                        exit(3);
                    }
                }
                let (outcome, value, trap) = match r.outcome() {
                    Some(ace_av_core::contract::ExecOutcome::Success { value, .. }) => {
                        match value {
                            ace_av_core::contract::Value::I32(v) => ("success", Some(*v), None),
                            _ => {
                                eprintln!("resident chain returned a non-i32 value");
                                exit(3);
                            }
                        }
                    }
                    Some(ace_av_core::contract::ExecOutcome::Trap { kind, .. }) => {
                        ("trap", None, Some(format!("{kind:?}")))
                    }
                    Some(other) => {
                        eprintln!("resident chain ended in {other:?}");
                        exit(3);
                    }
                    None => {
                        eprintln!("resident chain finished without an outcome");
                        exit(3);
                    }
                };
                // Structural faces judged parent-side: the no-restart
                // ledger and the zero-rework proof (unchanged functions'
                // production stages + whole-module zeros).
                let mut counters = std::collections::BTreeMap::new();
                counters.insert("resident:chain_entries".to_string(), r.chain_entries());
                counters.insert("resident:guest_steps".to_string(), r.total_steps());
                counters.insert("resident:slices".to_string(), r.slice_count());
                for (k, v) in &resident_apply_counters {
                    counters.insert(k.clone(), *v);
                }
                let unaffected: u64 = r
                    .session()
                    .function_names()
                    .iter()
                    .filter(|f| !resident_edited.contains(f))
                    .map(|f| r.session().counters().stages_of(f).values().sum::<u64>())
                    .sum();
                counters.insert("resident:unaffected_stages".to_string(), unaffected);
                let whole: u64 = r.session().counters().whole_module().values().sum();
                counters.insert("resident:whole_module_stages".to_string(), whole);
                let source_hash = format!(
                    "{:016x}",
                    ace_av_core::contract::fnv1a64(current_source.as_bytes())
                );
                step_outs.push(serde_json::json!({
                    "op": "resident-finish",
                    "outcome": outcome,
                    "value": value,
                    "trap": trap,
                    "diag": null,
                    "counters": counters,
                    "source_hash": source_hash,
                    "wall_ms": step_started.elapsed().as_secs_f64() * 1000.0,
                }));
            }
            Some("run") => {
                // PLAN-822 T-02: the collections-profile pipeline. A frozen
                // `collections:<id>` fixture carries its own face (result +
                // post-release ledger); there is NO source surface for this
                // profile (contract non-goal), so the fixture entry is the
                // only run shape. The PARENT judges against its own frozen
                // expectations — never the worker's word.
                // PLAN-824 T-02: the dynamic-profile pipeline. A frozen
                // `dynamic:<id>` fixture carries the judged face (result +
                // ledger + the Dyn/portable axes); NO source surface — the
                // fixture entry is the only run shape. The PARENT judges.
                if dynamic_recipe {
                    let Some(fid) = &dynamic_fixture_id else {
                        eprintln!("dynamic recipe requires a dynamic:<id> entry");
                        exit(2);
                    };
                    let f = match ace_av::dynamic_fixture::dynamic_fixture(fid) {
                        Some(f) => f,
                        None => {
                            eprintln!("unknown dynamic fixture {fid}");
                            exit(2);
                        }
                    };
                    let started = std::time::Instant::now();
                    match ace_av::dynamic_fixture::run_dynamic_fixture(
                        f.id,
                        Some(&store_dir),
                        "autodown-dynamic-case",
                    ) {
                        Ok(dynamic) => step_outs.push(serde_json::json!({
                            "op": "run",
                            "outcome": "success",
                            "value": null,
                            "collections": dynamic,
                            "dynamic": dynamic.get("dyn").cloned().unwrap_or(serde_json::Value::Null),
                            "trap": null,
                            "diag": null,
                            "source_hash": format!("{:016x}", ace_av_core::contract::fnv1a64(entry.as_bytes())),
                            "wall_ms": started.elapsed().as_secs_f64() * 1000.0,
                        })),
                        Err(e) => {
                            eprintln!("dynamic fixture {fid}: {e}");
                            exit(2);
                        }
                    }
                    continue;
                }
                if collections_source_recipe {
                    // PLAN-864: real source -> collections frontend ->
                    // shared lowering -> verify -> ABC admit -> AV. The
                    // judged face is the standard run outcome (value /
                    // trap / diag) — no fixture table.
                    let started = std::time::Instant::now();
                    let source_hash = current_source.clone();
                    match ace_av::collections_864_support::compile_and_execute(
                        &current_source,
                        &entry,
                    ) {
                        Ok(collections) => {
                            step_outs.push(serde_json::json!({
                                "op": "run",
                                "outcome": "success",
                                "value": collections.value,
                                "collections": null,
                                "trap": null,
                                "diag": null,
                                "source_hash": format!("{:016x}", ace_av_core::contract::fnv1a64(source_hash.as_bytes())),
                                "wall_ms": started.elapsed().as_secs_f64() * 1000.0,
                            }));
                        }
                        Err(e) if e.starts_with("trap: ") => {
                            step_outs.push(serde_json::json!({
                                "op": "run",
                                "outcome": "trap",
                                "value": null,
                                "collections": null,
                                "trap": e.trim_start_matches("trap: "),
                                "diag": null,
                                "source_hash": format!("{:016x}", ace_av_core::contract::fnv1a64(source_hash.as_bytes())),
                                "wall_ms": started.elapsed().as_secs_f64() * 1000.0,
                            }));
                        }
                        Err(e) => {
                            // a compile-stage rejection surfaces as a
                            // diagnostic completion (the parent judges the
                            // stage/code axes against the case oracle)
                            let (stage, code) = if let Some(rest) = e.strip_prefix("probe.at:") {
                                let rest = rest.trim();
                                // "L:C: error[stage/code]: msg"
                                let code_part = rest
                                    .split("error[")
                                    .nth(1)
                                    .and_then(|x| x.split(']').next())
                                    .unwrap_or("");
                                let stage = match code_part.split('/').next().unwrap_or("") {
                                    "text" => "parse",
                                    "bind" => "resolve",
                                    "verify" => "typecheck",
                                    _ => "typecheck",
                                };
                                (stage.to_string(), code_part.to_string())
                            } else {
                                ("run".to_string(), String::new())
                            };
                            step_outs.push(serde_json::json!({
                                "op": "run",
                                "outcome": "diag",
                                "value": null,
                                "collections": null,
                                "trap": null,
                                "diag": {"stage": stage, "code": code, "message": e},
                                "source_hash": format!("{:016x}", ace_av_core::contract::fnv1a64(source_hash.as_bytes())),
                                "wall_ms": started.elapsed().as_secs_f64() * 1000.0,
                            }));
                        }
                    }
                    continue;
                }
                if aggregates_source_recipe {
                    // PLAN-964: real .at sources through the aggregates
                    // frontend (objects/nil/fstr) onto the shared closures-
                    // superset lowering/runtime; the judged face is the
                    // standard run outcome (value / trap / diag).
                    let started = std::time::Instant::now();
                    let source_hash = current_source.clone();
                    match ace_av::collections_864_support::compile_and_execute_aggregates(
                        &current_source,
                        &entry,
                    ) {
                        Ok(collections) => {
                            step_outs.push(serde_json::json!({
                                "op": "run",
                                "outcome": "success",
                                "value": collections.value,
                                "collections": null,
                                "trap": null,
                                "diag": null,
                                "source_hash": format!("{:016x}", ace_av_core::contract::fnv1a64(source_hash.as_bytes())),
                                "wall_ms": started.elapsed().as_secs_f64() * 1000.0,
                            }));
                        }
                        Err(e) if e.starts_with("trap: ") => {
                            step_outs.push(serde_json::json!({
                                "op": "run",
                                "outcome": "trap",
                                "value": null,
                                "collections": null,
                                "trap": e.trim_start_matches("trap: "),
                                "diag": null,
                                "source_hash": format!("{:016x}", ace_av_core::contract::fnv1a64(source_hash.as_bytes())),
                                "wall_ms": started.elapsed().as_secs_f64() * 1000.0,
                            }));
                        }
                        Err(e) => {
                            let (stage, code) = if let Some(rest) = e.strip_prefix("probe.at:") {
                                let rest = rest.trim();
                                let code_part = rest
                                    .split("error[")
                                    .nth(1)
                                    .and_then(|x| x.split(']').next())
                                    .unwrap_or("");
                                let stage = match code_part.split('/').next().unwrap_or("") {
                                    "text" => "parse",
                                    "bind" => "resolve",
                                    "verify" => "typecheck",
                                    _ => "typecheck",
                                };
                                (stage.to_string(), code_part.to_string())
                            } else {
                                ("run".to_string(), String::new())
                            };
                            step_outs.push(serde_json::json!({
                                "op": "run",
                                "outcome": "diag",
                                "value": null,
                                "collections": null,
                                "trap": null,
                                "diag": {"stage": stage, "code": code, "message": e},
                                "source_hash": format!("{:016x}", ace_av_core::contract::fnv1a64(source_hash.as_bytes())),
                                "wall_ms": started.elapsed().as_secs_f64() * 1000.0,
                            }));
                        }
                    }
                    continue;
                }
                if collections_recipe {
                    let Some(fid) = &collections_fixture_id else {
                        eprintln!("collections recipe requires a collections:<id> entry");
                        exit(2);
                    };
                    let f = match ace_av::collections_fixture::collections_fixture(fid) {
                        Some(f) => f,
                        None => {
                            eprintln!("unknown collections fixture {fid}");
                            exit(2);
                        }
                    };
                    let started = std::time::Instant::now();
                    match ace_av::collections_fixture::run_collections_fixture(
                        f.id,
                        Some(&store_dir),
                        "autodown-collections-case",
                    ) {
                        Ok(collections) => step_outs.push(serde_json::json!({
                            "op": "run",
                            "outcome": "success",
                            "value": null,
                            "collections": collections,
                            "trap": null,
                            "diag": null,
                            "source_hash": format!("{:016x}", ace_av_core::contract::fnv1a64(entry.as_bytes())),
                            "wall_ms": started.elapsed().as_secs_f64() * 1000.0,
                        })),
                        Err(e) => {
                            eprintln!("collections fixture {fid}: {e}");
                            exit(2);
                        }
                    }
                    continue;
                }
                if closures_fn_recipe {
                    let Some(selector) = entry.strip_prefix("source:") else {
                        eprintln!("closures-fn requires a source:<id> entry");
                        exit(2);
                    };
                    let mut parts = selector.split(':');
                    let source_id = parts.next().unwrap_or_default();
                    let mode = parts.next();
                    if parts.next().is_some()
                        || mode.is_some_and(|mode| {
                            !matches!(mode, "fresh" | "restart" | "body-edit" | "hit")
                        })
                    {
                        eprintln!("invalid closures-fn selector {selector}");
                        exit(2);
                    }
                    if !matches!(
                        source_id,
                        "K01"
                            | "K02"
                            | "K03"
                            | "K04"
                            | "K05"
                            | "K06"
                            | "S01"
                            | "S02"
                            | "S03"
                            | "S04"
                            | "S05"
                            | "S06"
                            | "S07"
                            | "S08"
                            | "F01"
                            | "F02"
                    ) {
                        eprintln!("unknown closures-fn source id {source_id}");
                        exit(2);
                    }
                    if mode == Some("body-edit")
                        && source_id != "K01"
                        && !source_id.starts_with('S')
                        && !source_id.starts_with('F')
                    {
                        eprintln!("body-edit source mode is frozen to K01");
                        exit(2);
                    }
                    let started = std::time::Instant::now();
                    let source_hash = current_source.clone();
                    let session = closures_fn_session.get_or_insert_with(|| {
                        ace_av::closures_fn_session::ClosuresFunctionSession::new(
                            &store_dir,
                            &format!("{source_id}.at"),
                        )
                    });
                    let sampler = ace_av::mempeek::PeakSampler::start(5);
                    let result = session.apply_source(&current_source);
                    let process_peak_bytes = sampler.stop();
                    match result {
                        Ok(run) => {
                            let mut stage_attempts = serde_json::Map::new();
                            for ((unit, stage), n) in &run.stages.by_unit {
                                if *n > 0 {
                                    let key = format!("{}|{}", unit, stage.as_str());
                                    stage_attempts.insert(key, serde_json::json!(n));
                                }
                            }
                            let mut body_work = serde_json::Map::new();
                            for (unit, work) in &run.body {
                                body_work.insert(
                                    unit.clone(),
                                    serde_json::json!({
                                        "resolve": work.resolve,
                                        "typecheck": work.typecheck,
                                        "plan": work.plan,
                                        "bind": work.bind,
                                    }),
                                );
                            }
                            step_outs.push(serde_json::json!({
                                "op": "run",
                                "outcome": "success",
                                "value": run.value,
                                "closures_source": {
                                    "live_after_release": run.live_after_release,
                                    "allocs": run.allocs,
                                    "frees": run.frees,
                                    "submitted_units": run.submitted_units,
                                    "submitted_unit_names": run.submitted_unit_names,
                                    "verified": run.production.verified,
                                    "encoded": run.production.encoded,
                                    "admitted": run.production.admitted,
                                    "store_writes": run.production.store_writes,
                                    "cache_hits": run.production.cache_hits,
                                    "cache_misses": run.production.cache_misses,
                                    "current_hot_bytes": run.current_hot_bytes,
                                    "history_hot_bytes": run.history_hot_bytes,
                                    "process_peak_bytes": process_peak_bytes,
                                    // PLAN-912 axes the parent judges.
                                    "route": run.route.as_str(),
                                    "warm_gate_pass": run.warm_gate.as_ref().map(|g| g.pass()),
                                    "whole_attempts": run.stages.whole_total(),
                                    "mir_lower_attempts": run.stages.total(ace_core::body_work::Stage::MirLower),
                                    "retained_bytes": run.retained_bytes,
                                    "stage_attempts": stage_attempts,
                                    "body_work": body_work,
                                },
                                "trap": null,
                                "diag": null,
                                "source_hash": format!("{:016x}", ace_av_core::contract::fnv1a64(source_hash.as_bytes())),
                                "wall_ms": started.elapsed().as_secs_f64() * 1000.0,
                            }));
                        }
                        Err(ace_av::closures_865_support::CompileAndRunError::Diagnostics(ds)) => {
                            let diagnostic =
                                ds.first().expect("compiler diagnostics are non-empty");
                            step_outs.push(serde_json::json!({
                                "op": "run",
                                "outcome": "diag",
                                "value": null,
                                "closures_source": null,
                                "trap": null,
                                "diag": {
                                    "stage": diagnostic.stage.as_str(),
                                    "code": diagnostic.code,
                                    "message": diagnostic.message,
                                },
                                "source_hash": format!("{:016x}", ace_av_core::contract::fnv1a64(source_hash.as_bytes())),
                                "wall_ms": started.elapsed().as_secs_f64() * 1000.0,
                            }));
                        }
                        Err(ace_av::closures_865_support::CompileAndRunError::Pipeline(error)) => {
                            eprintln!("closures-fn {source_id}: {error}");
                            exit(2);
                        }
                    }
                    continue;
                }
                if closures_recovery_recipe {
                    // PLAN-913: the source-bound recovery entry. `publish` is a
                    // real production + publication; `restore` / `restore-edit`
                    // run in a FRESH process and take the caller-held binding
                    // from the ticket file the publish step wrote.
                    let Some(selector) = entry.strip_prefix("source:") else {
                        eprintln!("closures-recovery requires a source:<id> entry");
                        exit(2);
                    };
                    let mut parts = selector.split(':');
                    let source_id = parts.next().unwrap_or_default();
                    let mode = parts.next().unwrap_or("restore");
                    if parts.next().is_some()
                        || !matches!(mode, "publish" | "restore" | "restore-edit")
                    {
                        eprintln!("invalid closures-recovery selector {selector}");
                        exit(2);
                    }
                    if !matches!(source_id, "K01" | "K06" | "S02" | "F01" | "F02") {
                        eprintln!("unknown closures-recovery source id {source_id}");
                        exit(2);
                    }
                    let module = format!("{source_id}.at");
                    let project = format!("ac913-{source_id}");
                    let ticket_path = std::path::Path::new(&store_dir).join("recovery-ticket.json");
                    let started = std::time::Instant::now();
                    let source_hash = format!(
                        "{:016x}",
                        ace_av_core::contract::fnv1a64(current_source.as_bytes())
                    );
                    if mode == "publish" {
                        let mut session = ace_av::closures_fn_session::ClosuresFunctionSession::new(
                            &store_dir, &module,
                        );
                        let run = match session.apply_source(&current_source) {
                            Ok(run) => run,
                            Err(error) => {
                                eprintln!("closures-recovery publish {source_id}: {error:?}");
                                exit(2);
                            }
                        };
                        let ticket = match session.publish_source_recovery(&project) {
                            Ok(ticket) => ticket,
                            Err(error) => {
                                eprintln!("closures-recovery publish {source_id}: {error}");
                                exit(2);
                            }
                        };
                        let _ = session.close();
                        let _ = std::fs::write(
                            &ticket_path,
                            serde_json::json!({
                                "manifest": ticket.manifest_artifact,
                                "digest": ticket.manifest_digest,
                                "source_sha256": ticket.source_sha256,
                                "units": ticket.units,
                            })
                            .to_string(),
                        );
                        step_outs.push(serde_json::json!({
                            "op": "run",
                            "outcome": "success",
                            "value": run.value,
                            "recovery": {
                                "phase": "publish",
                                "manifest": ticket.manifest_artifact,
                                "digest": ticket.manifest_digest,
                                "units": ticket.units,
                                "source_sha256": ticket.source_sha256,
                                "accepted_generation": ticket.accepted_generation,
                                "p_verified": run.production.verified,
                                "p_encoded": run.production.encoded,
                                "p_admitted": run.production.admitted,
                            },
                            "trap": null,
                            "diag": null,
                            "source_hash": source_hash,
                            "wall_ms": started.elapsed().as_secs_f64() * 1000.0,
                        }));
                        continue;
                    }
                    if recovery_session.is_none() {
                        let ticket: serde_json::Value = match std::fs::read_to_string(&ticket_path)
                            .ok()
                            .and_then(|t| serde_json::from_str(&t).ok())
                        {
                            Some(t) => t,
                            None => {
                                eprintln!(
                                    "closures-recovery restore {source_id}: no published ticket"
                                );
                                exit(2);
                            }
                        };
                        let manifest = ticket["manifest"].as_str().unwrap_or_default();
                        let digest = ticket["digest"].as_str().unwrap_or_default();
                        let request = ace_av::closures_source_recovery::RestoreRequest {
                            expected_manifest: manifest,
                            expected_digest: digest,
                            source: &current_source,
                            logical_owner: &module,
                            entry: "d_main",
                            profile: ace_core::source::CLOSURES_SOURCE_PROFILE,
                            capabilities: &[],
                            read_only: true,
                        };
                        let restored =
                            match ace_av::closures_source_recovery::restore_source_session(
                                &store_dir, &request,
                            ) {
                                Ok(r) => r,
                                Err(error) => {
                                    eprintln!(
                                        "closures-recovery restore {source_id}: {}: {}",
                                        error.code, error.message
                                    );
                                    exit(2);
                                }
                            };
                        let restore_value = restored.restore_value;
                        recovery_session = Some(restored.session);
                        let counters = restored.counters;
                        step_outs.push(serde_json::json!({
                            "op": "run",
                            "outcome": "success",
                            "value": restore_value,
                            "recovery": {
                                "phase": "restore",
                                "manifest": ticket["manifest"].clone(),
                                "digest": ticket["digest"].clone(),
                                "units": ticket["units"].clone(),
                                "source_sha256": ticket["source_sha256"].clone(),
                                "p_axis_attempts": counters.p_axis_attempts,
                                "r_manifest_reads": counters.manifest_reads,
                                "r_unit_reads": counters.unit_reads,
                                "r_deep_verifies": counters.unit_deep_verifies,
                                "r_admits": counters.unit_admits,
                                "r_context_reads": counters.context_reads,
                                "manifest_bytes": counters.manifest_bytes,
                                "wire_bytes": counters.wire_bytes,
                            },
                            "trap": null,
                            "diag": null,
                            "source_hash": source_hash,
                            "wall_ms": started.elapsed().as_secs_f64() * 1000.0,
                        }));
                        continue;
                    }
                    // A later run in the SAME restored process: the warm edit.
                    let session = recovery_session.as_mut().expect("restored session");
                    let before: Vec<(String, std::sync::Arc<ace_av_core::FunctionCode>)> = session
                        .unit_names()
                        .into_iter()
                        .filter_map(|name| session.unit(&name).cloned().map(|c| (name, c)))
                        .collect();
                    let run = match session.apply_source(&current_source) {
                        Ok(run) => run,
                        Err(error) => {
                            eprintln!("closures-recovery edit {source_id}: {error:?}");
                            exit(2);
                        }
                    };
                    let changed: Vec<String> = run.submitted_unit_names.clone();
                    let mut unchanged_same_object = 0usize;
                    let mut unchanged_total = 0usize;
                    let mut unchanged_production_attempts = 0u64;
                    for (name, code) in &before {
                        let now = session.unit(name).expect("installed unit");
                        if changed.iter().any(|c| c == name) {
                            continue;
                        }
                        unchanged_total += 1;
                        if std::sync::Arc::ptr_eq(now, code) {
                            unchanged_same_object += 1;
                        }
                        for stage in [
                            ace_core::body_work::Stage::ParseProject,
                            ace_core::body_work::Stage::HirVerify,
                            ace_core::body_work::Stage::MirLower,
                            ace_core::body_work::Stage::MirVerify,
                            ace_core::body_work::Stage::AbcEncode,
                            ace_core::body_work::Stage::DecodeAdmit,
                            ace_core::body_work::Stage::IndexBuild,
                            ace_core::body_work::Stage::ArtifactWrite,
                            ace_core::body_work::Stage::RestartDecode,
                            ace_core::body_work::Stage::RestartDeepVerify,
                            ace_core::body_work::Stage::RestartRelower,
                        ] {
                            unchanged_production_attempts += run.stages.of(name, stage);
                        }
                    }
                    let mut stage_attempts = serde_json::Map::new();
                    for ((unit, stage), n) in &run.stages.by_unit {
                        if *n > 0 {
                            stage_attempts.insert(
                                format!("{}|{}", unit, stage.as_str()),
                                serde_json::json!(n),
                            );
                        }
                    }
                    let mut body_work = serde_json::Map::new();
                    for (unit, work) in &run.body {
                        body_work.insert(
                            unit.clone(),
                            serde_json::json!({
                                "resolve": work.resolve,
                                "typecheck": work.typecheck,
                                "plan": work.plan,
                                "bind": work.bind,
                            }),
                        );
                    }
                    step_outs.push(serde_json::json!({
                        "op": "run",
                        "outcome": "success",
                        "value": run.value,
                        "recovery": {
                            "phase": "edit",
                            "route": run.route.as_str(),
                            "warm_gate_pass": run.warm_gate.as_ref().map(|g| g.pass()),
                            "warm_gate_violations": run.warm_gate.as_ref().map(|g| g.violations.clone()),
                            "whole_attempts": run.stages.whole_total(),
                            "submitted_units": run.submitted_units,
                            "submitted_unit_names": run.submitted_unit_names,
                            "unchanged_total": unchanged_total,
                            "unchanged_same_object": unchanged_same_object,
                            "unchanged_production_attempts": unchanged_production_attempts,
                            "store_writes": run.production.store_writes,
                            "live_after_release": run.live_after_release,
                            "allocs": run.allocs,
                            "frees": run.frees,
                            "stage_attempts": stage_attempts,
                            "body_work": body_work,
                        },
                        "trap": null,
                        "diag": null,
                        "source_hash": source_hash,
                        "wall_ms": started.elapsed().as_secs_f64() * 1000.0,
                    }));
                    continue;
                }
                if closures_source_recipe {
                    let Some(selector) = entry.strip_prefix("source:") else {
                        eprintln!("closures-source requires a source:<id> entry");
                        exit(2);
                    };
                    let mut parts = selector.split(':');
                    let source_id = parts.next().unwrap_or_default();
                    let mode = parts.next();
                    if parts.next().is_some()
                        || mode
                            .is_some_and(|mode| !matches!(mode, "fresh" | "restart" | "body-edit"))
                    {
                        eprintln!("invalid closures source selector {selector}");
                        exit(2);
                    }
                    // PLAN-909: the K01..K06 corpus plus the dedicated
                    // shared-mutable-909 sources (S01..S08).
                    if !matches!(
                        source_id,
                        "K01"
                            | "K02"
                            | "K03"
                            | "K04"
                            | "K05"
                            | "K06"
                            | "S01"
                            | "S02"
                            | "S03"
                            | "S04"
                            | "S05"
                            | "S06"
                            | "S07"
                            | "S08"
                            // PLAN-928 V-09：同文 λ 异 owner（x=1/2）值面。
                            | "U1"
                            // PLAN-964 (M2-A, T-02/T-08)：动态闭包语料
                            // (D01: List 捕获+HOF → 369；D02: 对象存可调用
                            // 值动态派发 → 9)。
                            | "D01"
                            | "D02"
                    ) {
                        eprintln!("unknown closures source id {source_id}");
                        exit(2);
                    }
                    // body-edit stays frozen to K01 among the K corpus; the
                    // PLAN-909 sources may edit their writer bodies.
                    if mode == Some("body-edit")
                        && source_id != "K01"
                        && !source_id.starts_with('S')
                    {
                        eprintln!("body-edit source mode is frozen to K01");
                        exit(2);
                    }
                    let started = std::time::Instant::now();
                    let source_hash = current_source.clone();
                    let session = closures_source_session
                        .as_mut()
                        .expect("source recipe has a live closures session");
                    let sampler = ace_av::mempeek::PeakSampler::start(5);
                    let result = session.apply_source(&current_source, &format!("{source_id}.at"));
                    let process_peak_bytes = sampler.stop();
                    match result {
                        Ok(run) => {
                            step_outs.push(serde_json::json!({
                                "op": "run",
                                "outcome": "success",
                                "value": run.value,
                                "closures_source": {
                                    "live_after_release": run.live_after_release,
                                    "allocs": run.allocs,
                                    "frees": run.frees,
                                    "submitted_units": run.submitted_units,
                                    "submitted_unit_names": run.submitted_unit_names,
                                    "verified": run.production.verified,
                                    "encoded": run.production.encoded,
                                    "admitted": run.production.admitted,
                                    "store_writes": run.production.store_writes,
                                    "cache_hits": run.production.cache_hits,
                                    "cache_misses": run.production.cache_misses,
                                    "current_hot_bytes": run.current_hot_bytes,
                                    "history_hot_bytes": run.history_hot_bytes,
                                    "process_peak_bytes": process_peak_bytes,
                                },
                                "trap": null,
                                "diag": null,
                                "source_hash": format!("{:016x}", ace_av_core::contract::fnv1a64(source_hash.as_bytes())),
                                "wall_ms": started.elapsed().as_secs_f64() * 1000.0,
                            }));
                        }
                        Err(ace_av::closures_865_support::CompileAndRunError::Diagnostics(ds)) => {
                            let diagnostic =
                                ds.first().expect("compiler diagnostics are non-empty");
                            step_outs.push(serde_json::json!({
                                "op": "run",
                                "outcome": "diag",
                                "value": null,
                                "closures_source": null,
                                "trap": null,
                                "diag": {
                                    "stage": diagnostic.stage.as_str(),
                                    "code": diagnostic.code,
                                    "message": diagnostic.message,
                                },
                                "source_hash": format!("{:016x}", ace_av_core::contract::fnv1a64(source_hash.as_bytes())),
                                "wall_ms": started.elapsed().as_secs_f64() * 1000.0,
                            }));
                        }
                        Err(ace_av::closures_865_support::CompileAndRunError::Pipeline(error)) => {
                            eprintln!("closures source {source_id}: {error}");
                            exit(2);
                        }
                    }
                    continue;
                }
                // PLAN-823 T-11 (R1-F02): the closures-profile pipeline. A
                // frozen `closures:<id>` fixture carries its own face;
                // the PARENT judges against its own frozen expectations.
                if closures_recipe {
                    let Some(fid) = &closures_fixture_id else {
                        eprintln!("closures recipe requires a closures:<id> entry");
                        exit(2);
                    };
                    let f = match ace_av::closures_fixture::closures_fixture(fid) {
                        Some(f) => f,
                        None => {
                            eprintln!("unknown closures fixture {fid}");
                            exit(2);
                        }
                    };
                    let started = std::time::Instant::now();
                    match ace_av::closures_fixture::run_closures_fixture(
                        f.id,
                        Some(&store_dir),
                        "autodown-closures-case",
                    ) {
                        Ok(closures) => step_outs.push(serde_json::json!({
                            "op": "run",
                            "outcome": "success",
                            "value": null,
                            "closures": closures,
                            "trap": null,
                            "diag": null,
                            "source_hash": format!("{:016x}", ace_av_core::contract::fnv1a64(entry.as_bytes())),
                            "wall_ms": started.elapsed().as_secs_f64() * 1000.0,
                        })),
                        Err(e) => {
                            eprintln!("closures fixture {fid}: {e}");
                            exit(2);
                        }
                    }
                    continue;
                }
                if resource_events_recipe {
                    // PLAN-919: the observed run. Knobs are plain numbers;
                    // anything else is a protocol error (exit 2), never a
                    // language face.
                    let knob_u64 = |v: &serde_json::Value, name: &str| -> Option<u64> {
                        if v.is_null() {
                            None
                        } else if let Some(n) = v.as_u64() {
                            Some(n)
                        } else {
                            eprintln!("resource-events: {name} must be a non-negative integer");
                            exit(2);
                        }
                    };
                    let knobs = ace_av::resource_events::ResourceEventsKnobs {
                        max_steps: knob_u64(&req["limits"]["max_steps"], "limits.max_steps"),
                        wall_ms: knob_u64(&req["limits"]["wall_ms"], "limits.wall_ms"),
                        cancel_after_ms: knob_u64(&req["cancel_after_ms"], "cancel_after_ms"),
                    };
                    let profile = resource_events_profile.expect("recipe-gated");
                    let source_hex = format!(
                        "{:016x}",
                        ace_av_core::contract::fnv1a64(current_source.as_bytes())
                    );
                    match ace_av::resource_events::compile_and_execute_observed(
                        &current_source,
                        &entry,
                        profile,
                        knobs,
                    ) {
                        Ok(r) => {
                            let events: Vec<serde_json::Value> = r
                                .events
                                .iter()
                                .map(ace_av::resource_events::event_json)
                                .collect();
                            step_outs.push(serde_json::json!({
                                "op": "run",
                                "outcome": r.outcome,
                                "value": r.value,
                                "trap": r.trap,
                                "exit_kind": r.resource,
                                "diag": r.infra.as_ref().map(|m| serde_json::json!({ "detail": m })),
                                "lifecycle": {
                                    "schema": ace_av_core::lifecycle::SCHEMA,
                                    "profile": profile.wire(),
                                    "overflowed": r.overflowed,
                                    "events": events,
                                    "allocs": r.allocs.iter().map(|(id, b)| serde_json::json!({ "id": id, "bytes": b })).collect::<Vec<_>>(),
                                    "frees": r.frees.iter().map(|(id, b)| serde_json::json!({ "id": id, "bytes": b })).collect::<Vec<_>>(),
                                    "live_at_end": r.live_at_end,
                                    "live_after_result_drop": r.live_after_result_drop,
                                    "steps": r.steps,
                                },
                                "source_hash": source_hex,
                                "wall_ms": r.wall_ms,
                            }));
                        }
                        Err(e) => {
                            let stage = if e.starts_with("lower") || e.contains("error[") {
                                "frontend"
                            } else if e.starts_with("verify_mir")
                                || e.starts_with("encode")
                                || e.starts_with("abc admit")
                            {
                                "verify"
                            } else {
                                eprintln!("resource-events pipeline: {e}");
                                exit(2);
                            };
                            // Rendered frontend diagnostics carry
                            // `error[<code>]:`; surface the code for the
                            // parent-side judgement.
                            let code = e
                                .split("error[")
                                .nth(1)
                                .and_then(|rest| rest.split(']').next())
                                .unwrap_or("");
                            step_outs.push(serde_json::json!({
                                "op": "run",
                                "outcome": "diag",
                                "value": null,
                                "trap": null,
                                "exit_kind": null,
                                "diag": { "stage": stage, "code": code, "message": e },
                                "lifecycle": null,
                                "source_hash": source_hex,
                                "wall_ms": 0.0,
                            }));
                        }
                    }
                    continue;
                }
                if owned_recipe {
                    // PLAN-821 T-02: the owned-profile pipeline. A frozen
                    // `owned:<id>` fixture carries its own face (result +
                    // post-release ledger); a source run reports the same
                    // owned face for its success value. The PARENT judges
                    // against its own frozen expectations — never the
                    // worker's word.
                    if let Some(fid) = &owned_fixture {
                        let f = match ace_av::owned_fixture::owned_fixture(fid) {
                            Some(f) => f,
                            None => {
                                // The parent validates ids too; an unknown
                                // id here is a protocol violation.
                                eprintln!("unknown owned fixture {fid}");
                                exit(2);
                            }
                        };
                        let started = std::time::Instant::now();
                        match ace_av::owned_fixture::run_owned_fixture(
                            f,
                            Some(&store_dir),
                            "autodown-owned-case",
                        ) {
                            Ok(owned) => step_outs.push(serde_json::json!({
                                "op": "run",
                                "outcome": "success",
                                "value": null,
                                "owned": owned,
                                "trap": null,
                                "diag": null,
                                "source_hash": format!("{:016x}", ace_av_core::contract::fnv1a64(entry.as_bytes())),
                                "wall_ms": started.elapsed().as_secs_f64() * 1000.0,
                            })),
                            Err(e) => {
                                eprintln!("owned fixture {fid}: {e}");
                                exit(2);
                            }
                        }
                        continue;
                    }
                    match ace_av::owned_driver::request_owned(
                        Some(&store_dir),
                        "autodown-owned-case",
                        &current_source,
                        &entry,
                        &caps,
                    ) {
                        Ok(mut r) => {
                            let av = r.av.take().expect("request_owned sets av");
                            let snapshot_hex = format!("{:016x}", r.snapshot);
                            match av {
                                ace_av_core::contract::ExecOutcome::Success { value, .. } => {
                                    let value_i32 = value.as_i32();
                                    let face = ace_av::owned_fixture::canonical_owned(
                                        &value,
                                        &r.record_names,
                                    );
                                    let owned = match face {
                                        Some(face) => {
                                            // Host release BEFORE the ledger
                                            // read — the live=0 oracle's
                                            // ordering is part of the face.
                                            drop(value);
                                            let arena = r
                                                .arena
                                                .as_ref()
                                                .expect("owned execution carries the arena");
                                            serde_json::json!({
                                                "result": face,
                                                "live_after_release": arena.live(),
                                                "allocs": arena.alloc_events().iter()
                                                    .map(|a| serde_json::json!({ "id": a.id, "bytes": a.bytes }))
                                                    .collect::<Vec<_>>(),
                                                "frees": arena.free_events().iter()
                                                    .map(|e| serde_json::json!({ "id": e.id }))
                                                    .collect::<Vec<_>>(),
                                            })
                                        }
                                        // A view/token crossing the entry is
                                        // a protocol violation, never green.
                                        None => {
                                            eprintln!("owned result is not canonicalizable (view/token crossed entry)");
                                            exit(2);
                                        }
                                    };
                                    step_outs.push(serde_json::json!({
                                        "op": "run",
                                        "outcome": "success",
                                        "value": value_i32,
                                        "owned": owned,
                                        "trap": null,
                                        "diag": null,
                                        "source_hash": snapshot_hex,
                                        "wall_ms": r.wall_ms,
                                    }));
                                }
                                ace_av_core::contract::ExecOutcome::Trap { kind, .. } => {
                                    step_outs.push(serde_json::json!({
                                        "op": "run",
                                        "outcome": "trap",
                                        "value": null,
                                        "owned": null,
                                        "trap": kind.code().to_string(),
                                        "diag": null,
                                        "source_hash": snapshot_hex,
                                        "wall_ms": r.wall_ms,
                                    }));
                                }
                                other => {
                                    step_outs.push(serde_json::json!({
                                        "op": "run",
                                        "outcome": "infra",
                                        "value": null,
                                        "owned": null,
                                        "trap": null,
                                        "diag": { "detail": format!("{other:?}") },
                                        "source_hash": snapshot_hex,
                                        "wall_ms": r.wall_ms,
                                    }));
                                }
                            }
                        }
                        Err(e) => {
                            // Same stage mapping as the data recipe: source
                            // gate rejections are frontend; admission
                            // failures are verify; anything else is a
                            // request error (infra, never a language face).
                            let stage = if e.starts_with("front door")
                                || e.starts_with("frontend")
                                || e.starts_with("lower")
                            {
                                "frontend"
                            } else if e.starts_with("mir verify")
                                || e.starts_with("encode")
                                || e.starts_with("abc admit")
                            {
                                "verify"
                            } else {
                                eprintln!("owned pipeline: {e}");
                                exit(2);
                            };
                            // The source-gate rejections carry their
                            // diagnostic code as the first token after the
                            // layer prefix ("frontend: <code> <message>")
                            // — surface it for parent-side code judgement.
                            let code = e
                                .strip_prefix("frontend: ")
                                .or_else(|| e.strip_prefix("front door: "))
                                .and_then(|rest| rest.split_whitespace().next())
                                .unwrap_or("");
                            step_outs.push(serde_json::json!({
                                "op": "run",
                                "outcome": "diag",
                                "value": null,
                                "owned": null,
                                "trap": null,
                                "diag": { "stage": stage, "code": code, "message": e },
                                "source_hash": format!(
                                    "{:016x}",
                                    ace_av_core::contract::fnv1a64(current_source.as_bytes())
                                ),
                                "wall_ms": 0.0,
                            }));
                        }
                    }
                    continue;
                }
                if data_recipe {
                    if let Some(fid) = &typed_fixture {
                        // F820-R6-01: frozen typed fixture through the REAL
                        // admission chain; the produced value is reported
                        // as canonical {kind, bits} — the PARENT compares
                        // tag and exact raw bits against its own frozen
                        // expectation (never the worker's word).
                        match ace_av::typed_fixture::typed_fixture(fid) {
                            None => {
                                // The parent validates ids too; an unknown
                                // id here is a protocol violation.
                                eprintln!("unknown typed fixture {fid}");
                                exit(2);
                            }
                            Some(f) => {
                                let started = std::time::Instant::now();
                                match ace_av::typed_fixture::run_fixture(f)
                                    .and_then(|v| {
                                        ace_av::typed_fixture::canonical_typed(&v)
                                            .map(|(kind, bits)| (kind, bits))
                                            .ok_or_else(|| {
                                                "non-scalar fixture result".to_string()
                                            })
                                    }) {
                                    Ok((kind, bits)) => step_outs.push(serde_json::json!({
                                        "op": "run",
                                        "outcome": "success",
                                        "value": null,
                                        "typed": { "kind": kind, "bits": bits },
                                        "trap": null,
                                        "diag": null,
                                        "source_hash": format!("{:016x}", ace_av_core::contract::fnv1a64(entry.as_bytes())),
                                        "wall_ms": started.elapsed().as_secs_f64() * 1000.0,
                                    })),
                                    Err(e) => {
                                        eprintln!("typed fixture {fid}: {e}");
                                        exit(2);
                                    }
                                }
                            }
                        }
                        continue;
                    }
                    // PLAN-820: the data-profile pipeline (record source →
                    // data MIR → AVAD → AV) with the same store model; the
                    // first case's oracle is parent-side like the core
                    // recipe. Wide scalars have no source syntax — data
                    // cases are record-source programs with scalar exits.
                    match ace_av::data_driver::request_data_staged(
                        Some(&store_dir),
                        "autodown-data-case",
                        &current_source,
                        &entry,
                        &caps,
                    ) {
                        Ok(r) => {
                            let (outcome, value, trap, diag, typed) = match &r.av {
                                Some(ace_av_core::contract::ExecOutcome::Success {
                                    value, ..
                                }) => {
                                    // F820-R6-01: the canonical typed report
                                    // rides EVERY data success — bool/wide
                                    // results are no longer lost to the
                                    // i32-only `value` channel (records
                                    // report no typed face).
                                    let typed = ace_av::typed_fixture::canonical_typed(
                                        value,
                                    )
                                    .map(|(kind, bits)| serde_json::json!({ "kind": kind, "bits": bits }));
                                    ("success".to_string(), value.as_i32(), None, None, typed)
                                }
                                Some(ace_av_core::contract::ExecOutcome::Trap { kind, .. }) => (
                                    "trap".to_string(),
                                    None,
                                    Some(kind.code().to_string()),
                                    None,
                                    None,
                                ),
                                other => (
                                    "infra".to_string(),
                                    None,
                                    None,
                                    Some(serde_json::json!({ "detail": format!("{:?}", other) })),
                                    None,
                                ),
                            };
                            step_outs.push(serde_json::json!({
                                "op": "run",
                                "outcome": outcome,
                                "value": value,
                                "typed": typed,
                                "trap": trap,
                                "diag": diag,
                                "source_hash": format!("{:016x}", r.snapshot),
                                "wall_ms": r.wall_ms,
                                // PLAN-914: the record/data execution's
                                // real mark events, same channel and
                                // alphabet as the scalar recipe's run step.
                                "trace": r.trace.iter().map(|e| match e {
                                    ace_av_core::mir::TraceEvent::MarkA => "a",
                                    ace_av_core::mir::TraceEvent::MarkB => "b",
                                }).collect::<Vec<&str>>(),
                            }));
                        }
                        Err(e) => {
                            // Classify while the actual typed failure still
                            // exists. Display prefixes are never authority.
                            let Some(diag) = e.diagnostic() else {
                                eprintln!("data pipeline: {e}");
                                exit(2);
                            };
                            step_outs.push(serde_json::json!({
                                "op": "run",
                                "outcome": "diag",
                                "value": null,
                                "trap": null,
                                "diag": { "stage": diag.stage, "code": diag.code, "message": diag.message },
                                "source_hash": format!(
                                    "{:016x}",
                                    ace_av_core::contract::fnv1a64(current_source.as_bytes())
                                ),
                                "wall_ms": 0.0,
                            }));
                        }
                    }
                    continue;
                }
                let r = d
                    .as_mut()
                    .expect("core driver")
                    .request(&current_source, &entry, &caps);
                let (outcome, value, channel, trap, diag) = if let Some(dg) = &r.diag {
                    (
                        "diag".to_string(),
                        None,
                        None,
                        None,
                        Some(serde_json::json!({
                            "stage": dg.stage, "code": dg.code, "message": dg.message,
                        })),
                    )
                } else {
                    match &r.av {
                        Some(ace_av_core::contract::ExecOutcome::Success { value, .. }) => {
                            // PLAN-862: the channel is reported explicitly —
                            // `Value::Unit` has NO i32 form, so a consumer
                            // that printed only a number could never tell it
                            // from an int 0 (entry-contract §4/§6).
                            let channel = match value {
                                ace_av_core::contract::Value::Unit => "unit",
                                _ => "value",
                            };
                            (
                                "success".to_string(),
                                value.as_i32(),
                                Some(channel.to_string()),
                                None,
                                None,
                            )
                        }
                        Some(ace_av_core::contract::ExecOutcome::Trap { kind, .. }) => (
                            "trap".to_string(),
                            None,
                            None,
                            Some(kind.code().to_string()),
                            None,
                        ),
                        other => (
                            "infra".to_string(),
                            None,
                            None,
                            None,
                            Some(serde_json::json!({ "detail": format!("{:?}", other) })),
                        ),
                    }
                };
                let counters: std::collections::BTreeMap<String, u64> =
                    r.counters.iter().map(|(k, v)| (k.clone(), *v)).collect();
                // Stage spans (bounded observability, plan 5.5): each span's
                // own duration in ms — nested spans never summed.
                let spans: Vec<(String, f64)> = r
                    .spans
                    .iter()
                    .map(|sp| (sp.name.clone(), sp.dur.as_secs_f64() * 1000.0))
                    .collect();
                step_outs.push(serde_json::json!({
                    "op": "run",
                    "outcome": outcome,
                    "value": value,
                    "channel": channel,
                    "trap": trap,
                    "diag": diag,
                    "counters": counters,
                    "spans": spans,
                    "source_hash": r.source_hash,
                    "wall_ms": r.wall_ms,
                    "trace": r.trace.iter().map(|e| match e {
                        ace_av_core::mir::TraceEvent::MarkA => "a",
                        ace_av_core::mir::TraceEvent::MarkB => "b",
                    }).collect::<Vec<&str>>(),
                }));
            }
            other => {
                eprintln!("unknown step op {other:?}");
                exit(2);
            }
        }
    }
    if session.is_none() {
        let _ = std::fs::remove_dir_all(&store_dir);
    }

    // Test-only fault injection seam (F798-R3-05/06 counter-controls; the
    // same pattern the sema worker's FAULT env uses). The parent runner's
    // formal negatives set AV798_FAULT to verify that worker-contract
    // violations are INFRA, never green language verdicts. Never set in
    // production paths.
    if let Ok(fault) = std::env::var("AV798_FAULT") {
        match fault.as_str() {
            "exit9" => {
                let mut line = serde_json::to_string(&serde_json::json!({
                    "schema": "avworker/1", "nonce": nonce, "request_hash": request_hash,
                }))
                .unwrap_or_default();
                line.push('\n');
                use std::io::Write;
                std::io::stdout().write_all(line.as_bytes()).ok();
                std::io::stdout().flush().ok();
                exit(9);
            }
            "extra-frame" => {
                use std::io::Write;
                let ok_out = serde_json::json!({
                    "schema": "avworker/1",
                    "nonce": nonce,
                    "request_hash": request_hash,
                    "ok": {
                        "recipe": recipe,
                        "steps": step_outs,
                        "worker_version": EXPECTED_WORKER_VERSION,
                        "av_core_version": if let Some(p) = resource_events_core { p } else if entry_unit_profile { ace_av_core::contract::AV_ENTRY_UNIT_PROFILE } else { core_version_for(&recipe) },
                    },
                });
                let mut line = serde_json::to_string(&ok_out).unwrap_or_default();
                line.push('\n');
                line.push_str("NOT_A_VALID_PROTOCOL_FRAME\n");
                std::io::stdout().write_all(line.as_bytes()).ok();
                std::io::stdout().flush().ok();
                exit(0);
            }
            "wrong-hash" => {
                for st in step_outs.iter_mut() {
                    if st["op"] == "run" {
                        st["source_hash"] = serde_json::json!("ffffffffffffffff");
                    }
                }
            }
            other if other.starts_with("delay-ms:") => {
                let ms: u64 = other["delay-ms:".len()..].trim().parse().unwrap_or(0);
                std::thread::sleep(std::time::Duration::from_millis(ms));
            }
            _ => {}
        }
    }

    echo(serde_json::json!({
        "recipe": recipe,
        "steps": step_outs,
        "worker_version": EXPECTED_WORKER_VERSION,
        "av_core_version": if std::env::var("AV798_FAULT").as_deref() == Ok("wrong-core-version") { "invalid.profile/1" } else if let Some(p) = resource_events_core { p } else if entry_unit_profile { ace_av_core::contract::AV_ENTRY_UNIT_PROFILE } else { core_version_for(&recipe) },
    }))
}

pub const EXPECTED_WORKER_VERSION: &str = "avworker/1.0";

/// Emit the frozen load's revision `n` (0 = base) source and independent
/// expected value as JSON on stdout — the single source of truth for the
/// frozen load stays in this workspace (the formal AutoDown turnaround
/// harness in auto-lang fetches revisions through this command instead of
/// duplicating the generator).
fn load_revision(args: &[String]) -> ! {
    let rev: u32 = flag(args, "--rev")
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(|| {
            eprintln!("load-revision needs --rev N");
            exit(2)
        });
    let load = ace_av::load256::generate_revision(rev);
    let out = serde_json::json!({
        "revision": rev,
        "source": load.source,
        "expected_main": load.expected_main,
    });
    let mut line = serde_json::to_string(&out).unwrap_or_default();
    line.push('\n');
    std::io::stdout().write_all(line.as_bytes()).ok();
    exit(0)
}

/// PLAN-828 T-07 dual-line budget verdict, Line A: the LANDED scalar
/// frontend's own transient peak on the frozen load, measured in
/// ISOLATION in this fresh process — the same attribution 口径 as
/// `bench-turnaround`'s `frontend_peak_bytes` (798 r5 §5.9). One JSON
/// line on stdout; the caller (the T-08 campaign test) gates Line A at
/// 224 MiB and computes Line B (probe-owned residual = worker sampled
/// peak − Line A) at 128 MiB.
fn frontend_attribution() -> ! {
    let load = ace_av::load256::generate_revision(0);
    let sampler = ace_av::mempeek::PeakSampler::start(5);
    let compiled = ace_core::source::compile_scalar_source(&load.source, "attribution.at", &[]);
    let frontend_peak = sampler.stop();
    let ok = compiled.is_ok();
    let line = serde_json::json!({
        "ok": ok,
        "frontend_peak_bytes": frontend_peak,
    });
    println!("{line}");
    exit(if ok { 0 } else { 5 })
}

fn bench_turnaround(args: &[String]) -> ! {
    let samples: usize = flag(args, "--samples")
        .and_then(|s| s.parse().ok())
        .unwrap_or(30);
    let gate_ms: f64 = flag(args, "--gate-ms")
        .and_then(|s| s.parse().ok())
        .unwrap_or(2000.0);
    let out_path = flag(args, "--out").unwrap_or_else(|| "-".into());
    let self_exe = std::env::current_exe().expect("self exe");

    // Worker private-bytes PEAK (F798-R2-02): a background sampler polls
    // PrivateUsage for the whole bench; child processes report their own
    // peaks and the bench folds in the maximum. The endpoint delta stays
    // as informational context only — the budget gates on the peak.
    #[cfg(windows)]
    let mem0 = ace_artifacts::sysinfo::current_process_memory();
    let sampler = ace_av::mempeek::PeakSampler::start(5);

    let load = ace_av::load256::generate();
    // Frontend attribution Line A (r5 §5.9, ac-core owned): measure the
    // LANDED scalar frontend's own transient peak on the frozen load, in
    // isolation. HARD-gated at 224 MiB (anchored to the measured
    // ~200-212 MiB; descriptor::bind alone ≈158.9 MiB per the R12-04
    // stage attribution). ac-core is read-only for this plan — the line
    // reports and gates the frontend's own cost; the probe's residual
    // (Line B) is gated separately.
    let frontend_peak = {
        let s = ace_av::mempeek::PeakSampler::start(5);
        let _ = ace_core::source::compile_scalar_source(&load.source, "attribution.at", &[]);
        s.stop()
    };
    let bench = ace_av::bench::BenchInputs {
        conflict: ace_av::load256::edit_signature_conflict(&ace_av::load256::generate().source),
        load,
        samples,
        gate_ms,
        self_exe: self_exe.clone(),
        revision_target: 256 * 1024,
    };
    let (rows, mut summary) = ace_av::bench::run_six_scenarios(&bench);
    summary.frontend_peak_bytes = Some(frontend_peak);

    let mut out: Box<dyn Write> = if out_path == "-" {
        Box::new(std::io::stdout())
    } else {
        Box::new(std::fs::File::create(&out_path).expect("out file"))
    };
    for row in &rows {
        let mut l = serde_json::to_string(row).unwrap_or_default();
        l.push('\n');
        out.write_all(l.as_bytes()).ok();
    }

    let own_peak = sampler.stop();
    #[cfg(windows)]
    {
        let mem1 = ace_artifacts::sysinfo::current_process_memory();
        // Informational endpoint delta; both r5 budget lines gate on the
        // sampled PEAKS (own process + max child), per F798-R2-02/§5.9.
        summary.worker_private_bytes_delta =
            Some((mem1.private_bytes as f64 - mem0.private_bytes as f64).max(0.0));
        let overall = own_peak.max(summary.child_private_bytes_peak);
        summary.private_bytes_peak = Some(overall);
        // r5 two-line targets (§5.9): Line A frontend transient (ac-core
        // owned) ≤224 MiB; Line B probe-owned residual ≤128 MiB.
        summary.frontend_transient_target_met =
            Some(frontend_peak <= ace_av::bench::BUDGET_FRONTEND_TRANSIENT_PEAK_BYTES);
        let residual = overall.saturating_sub(frontend_peak);
        summary.worker_private_bytes_target_met =
            Some(residual <= ace_av::bench::BUDGET_WORKER_PRIVATE_PEAK_BYTES);
    }
    #[cfg(not(windows))]
    {
        let _ = own_peak;
    }

    // Real summary + gate enforcement (F798-R1-03): gate failures make the
    // exit non-zero. `--gate-ms 0` always fails by construction.
    let failures = ace_av::bench::validate_and_gate(&rows, &summary, samples);
    let mut summary_value = serde_json::to_value(&summary).unwrap_or_default();
    if let serde_json::Value::Object(map) = &mut summary_value {
        map.insert("hard_gate_failures".into(), serde_json::json!(failures));
    }
    let mut line = serde_json::to_string(&summary_value).unwrap_or_default();
    line.push('\n');
    std::io::stdout().write_all(line.as_bytes()).ok();
    exit(if failures.is_empty() { 0 } else { 5 })
}

/// F798-R7-01 helper: the UNSUPERVISED native build stages, run inside this
/// PLAN-828 T-08 (F-12): the PERSISTENT formal-session worker. One
/// process, ONE resident session: `init` warms it up once (the ready
/// handshake carries the CONSTANT worker identity — session id —
/// verified once per §5.5), then a stream of real body edits. Each
/// publication carries the verified CURRENT result, the worker-internal
/// phase timings (attribution only — the judge owns the measured
/// window), the cumulative counter snapshot (the judge takes deltas) and
/// the sampled worker-line memory peak. EOF or `close` terminates. This
/// side never decides the verdict.
fn session_serve() -> ! {
    use ace_av::formal_worker::{
        ClosedMsg, DispatchedIdentity, EditOp, EditResultMsg, ReadyMsg, WorkerReply, WorkerRequest,
    };
    use ace_av::session::{warmup, FunctionIncrementalSession};
    use ace_av_core::av::{CancelFlag, ExecLimits};
    use ace_av_core::contract::ExecOutcome;
    use std::io::BufRead as _;
    use std::time::Instant;

    let stdin = std::io::stdin();
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    let peak = ace_av::mempeek::PeakSampler::start(20);
    let mut session: Option<FunctionIncrementalSession> = None;
    let cancel = CancelFlag::new(false);

    for line in stdin.lock().lines() {
        let line = match line {
            Ok(l) => l,
            Err(_) => break,
        };
        if line.trim().is_empty() {
            continue;
        }
        let req: WorkerRequest = match serde_json::from_str(line.trim()) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("session-serve: bad request line: {e}");
                break;
            }
        };
        match req {
            WorkerRequest::Init(op) => {
                if session.is_some() {
                    eprintln!("session-serve: double init refused");
                    break;
                }
                let s = match warmup(&op.src, &op.entry, &op.caps) {
                    Ok(s) => s,
                    Err(e) => {
                        eprintln!("session-serve: warm-up failed: {e}");
                        std::process::exit(3);
                    }
                };
                let (exec, _) = s.run(&ExecLimits::default(), &cancel);
                if !matches!(exec, ExecOutcome::Success { .. }) {
                    eprintln!("session-serve: initial run is not a success: {exec:?}");
                    std::process::exit(3);
                }
                // B3-C03: the published value AND the dispatched
                // identities come from the SAME execution's record (one
                // `run` call — the executor's own trace evidence).
                let (dispatched_record, value, run_seq) = s.last_run_publication();
                let value = value.expect("checked Success above");
                let reply = WorkerReply::Ready(ReadyMsg {
                    session_id: s.session_id(),
                    functions: s.function_names().len(),
                    revision: s.revision(),
                    value,
                    // B3-C03: the ready baseline directory — identities
                    // from the initial run's own trace evidence.
                    dispatched: dispatched_record
                        .into_iter()
                        .map(
                            |(name, ptr, generation, content, resident)| DispatchedIdentity {
                                name,
                                ptr,
                                generation,
                                content,
                                resident,
                            },
                        )
                        .collect(),
                    run_seq,
                    av_seq: ace_av_core::av::execution_seq(),
                });
                let _ = session.insert(s);
                writeln!(out, "{}", serde_json::to_string(&reply).unwrap()).unwrap();
                out.flush().unwrap();
            }
            WorkerRequest::Edit(op) => {
                let Some(s) = session.as_mut() else {
                    eprintln!("session-serve: edit before init refused");
                    break;
                };
                let EditOp {
                    req_id,
                    start,
                    end,
                    insert,
                } = op;
                let t0 = Instant::now();
                let outcome = s.edit(start, end, insert.into_bytes());
                let worker_edit_us = t0.elapsed().as_micros() as u64;
                let msg = match outcome {
                    Ok(o) => {
                        let (exec, _) = s.run(&ExecLimits::default(), &cancel);
                        let total = t0.elapsed().as_micros() as u64;
                        let _ = &exec; // non-success outcomes surface via the record below
                        let (dispatched_record, value, run_seq) = s.last_run_publication();
                        EditResultMsg {
                            req_id,
                            ok: o.ok,
                            revision: s.revision(),
                            changed_fn: o.changed_fn.clone(),
                            install_set: o.install_set.clone(),
                            diagnostics: o.diagnostics.clone(),
                            non_fast_path_reason: o.non_fast_path_reason.clone(),
                            worker_edit_us,
                            worker_edit_to_result_us: total,
                            counters: s.counters().snapshot(),
                            worker_peak_bytes: peak.current_peak(),
                            // B3-C03: value AND identities from the
                            // SAME run's record — the executor's trace
                            // evidence, never a wrapper's view.
                            value,
                            dispatched: dispatched_record
                                .into_iter()
                                .map(|(name, ptr, generation, content, resident)| {
                                    DispatchedIdentity {
                                        name,
                                        ptr,
                                        generation,
                                        content,
                                        resident,
                                    }
                                })
                                .collect(),
                            phase_walls: s.phase_walls().clone(),
                            phase_io: s.phase_io().clone(),
                            store_attached: s.has_store(),
                            run_seq,
                            av_seq: ace_av_core::av::execution_seq(),
                        }
                    }
                    Err(e) => {
                        eprintln!("session-serve: edit infrastructure failure: {e}");
                        std::process::exit(4);
                    }
                };
                writeln!(
                    out,
                    "{}",
                    serde_json::to_string(&WorkerReply::EditResult(msg)).unwrap()
                )
                .unwrap();
                out.flush().unwrap();
            }
            WorkerRequest::Close(_) => {
                if let Some(s) = session.as_mut() {
                    s.close();
                }
                writeln!(
                    out,
                    "{}",
                    serde_json::to_string(&WorkerReply::Closed(ClosedMsg {})).unwrap()
                )
                .unwrap();
                out.flush().unwrap();
                break;
            }
        }
    }
    exit(0)
}

// ---------------------------------------------------------------------------
// PLAN-820: data-profile module restore + run (new-worker seam)
// ---------------------------------------------------------------------------

fn data_restore_run(args: &[String]) -> ! {
    let mut store: Option<PathBuf> = None;
    let mut owner = String::new();
    let mut entry = String::new();
    let mut snapshot: Option<u64> = None;
    let mut types_fp = String::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--store" => store = Some(PathBuf::from(&args[i + 1])),
            "--owner" => owner = args[i + 1].clone(),
            "--entry" => entry = args[i + 1].clone(),
            "--snapshot" => {
                snapshot = Some(
                    u64::from_str_radix(args[i + 1].trim_start_matches("0x"), 16)
                        .expect("hex snapshot"),
                )
            }
            "--types-fp" => types_fp = args[i + 1].clone(),
            other => {
                eprintln!("data-restore-run: unknown flag `{}`", other);
                exit(2);
            }
        }
        i += 2;
    }
    let (Some(store), Some(snapshot)) = (store, snapshot) else {
        eprintln!(
            "data-restore-run: --store/--owner/--entry/--snapshot/--types-fp are all required"
        );
        exit(2);
    };
    match ace_av::data_driver::restore_data(&store, &owner, &entry, snapshot, &types_fp) {
        Ok(out) => {
            println!("{:?}", out);
            match out {
                ace_av_core::contract::ExecOutcome::Success { .. } => exit(0),
                _ => exit(3),
            }
        }
        Err(e) => {
            eprintln!("data-restore-run failed: {}", e);
            exit(1);
        }
    }
}

// -- PLAN-823 T-02/T-05 (R1-F02): the closures worker seam ---------------

fn closures_restore_run(args: &[String]) -> ! {
    let mut store: Option<PathBuf> = None;
    let mut owner = String::new();
    let mut entry = String::new();
    let mut snapshot: Option<u64> = None;
    let mut types_fp = String::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--store" => store = Some(PathBuf::from(&args[i + 1])),
            "--owner" => owner = args[i + 1].clone(),
            "--entry" => entry = args[i + 1].clone(),
            "--snapshot" => {
                snapshot = Some(
                    u64::from_str_radix(args[i + 1].trim_start_matches("0x"), 16)
                        .expect("hex snapshot"),
                )
            }
            "--types-fp" => types_fp = args[i + 1].clone(),
            other => {
                eprintln!("closures-restore-run: unknown flag `{}`", other);
                exit(2);
            }
        }
        i += 2;
    }
    let (Some(store), Some(snapshot)) = (store, snapshot) else {
        eprintln!(
            "closures-restore-run: --store/--owner/--entry/--snapshot/--types-fp are all required"
        );
        exit(2);
    };
    match ace_av::closures_fixture::restore_closures(&store, &owner, &entry, snapshot, &types_fp) {
        Ok(out) => {
            println!("{:?}", out);
            match out {
                ace_av_core::contract::ExecOutcome::Success { .. } => exit(0),
                _ => exit(3),
            }
        }
        Err(e) => {
            eprintln!("closures-restore-run failed: {}", e);
            exit(1);
        }
    }
}

fn closures_request(args: &[String]) -> ! {
    let store_dir = flag(args, "--store").unwrap_or_else(|| usage());
    let fixture = flag(args, "--fixture").unwrap_or_else(|| usage());
    let started = std::time::Instant::now();
    let sampler = ace_av::mempeek::PeakSampler::start(5);
    let r = ace_av::closures_fixture::request_closures(
        Some(&PathBuf::from(&store_dir)),
        "closures-evidence",
        &fixture,
    );
    let wall_ms = started.elapsed().as_secs_f64() * 1000.0;
    let peak = sampler.stop();
    let payload = match r {
        Ok(mut r) => {
            let av = r.av.take().expect("request_closures sets av");
            let ok = matches!(av, ace_av_core::contract::ExecOutcome::Success { .. });
            let face = match av {
                ace_av_core::contract::ExecOutcome::Success { value, .. } => {
                    let canonical = ace_av::owned_fixture::canonical_owned(&value, &r.type_names);
                    match canonical {
                        Some(face) => {
                            drop(value);
                            let arena = r.arena.as_ref().expect("closures arena");
                            serde_json::json!({
                                "result": face,
                                "live_after_release": arena.live(),
                                "allocs": arena.alloc_events().iter()
                                    .map(|a| serde_json::json!({ "id": a.id, "bytes": a.bytes }))
                                    .collect::<Vec<_>>(),
                                "frees": arena.free_events().iter()
                                    .map(|f| serde_json::json!({ "id": f.id, "bytes": f.bytes }))
                                    .collect::<Vec<_>>(),
                            })
                        }
                        None => serde_json::json!({
                            "error": "non-canonicalizable closures result"
                        }),
                    }
                }
                other => serde_json::json!({ "av": format!("{:?}", other) }),
            };
            serde_json::json!({
                "ok": ok,
                "wall_ms": wall_ms,
                "private_bytes_peak": peak,
                "peak_hot_bytes": r.peak_hot_bytes,
                "peak_staging_bytes": r.peak_staging_bytes,
                "peak_exec_slot_bytes": r.peak_exec_slot_bytes,
                "closures": face,
                "snapshot": format!("{:016x}", r.snapshot),
            })
        }
        Err(e) => serde_json::json!({
            "ok": false,
            "wall_ms": wall_ms,
            "private_bytes_peak": peak,
            "error": e,
        }),
    };
    let mut line = serde_json::to_string(&payload).unwrap_or_default();
    line.push('\n');
    std::io::stdout().write_all(line.as_bytes()).ok();
    exit(if payload["ok"].as_bool() == Some(true) {
        0
    } else {
        4
    });
}

fn stdlib_run() -> ! {
    use std::io::Read;
    let mut input = String::new();
    if std::io::stdin().read_to_string(&mut input).is_err() {
        println!(r#"{{"status":"error","detail":"read stdin failed"}}"#);
        exit(2);
    }
    let req: serde_json::Value = match serde_json::from_str(&input) {
        Ok(v) => v,
        Err(e) => {
            println!(
                "{}",
                serde_json::json!({ "status": "error", "detail": format!("invalid json: {e}") })
            );
            exit(2);
        }
    };
    let mode = req["mode"].as_str().unwrap_or("sys");
    let source = match req["source"].as_str() {
        Some(s) => s,
        None => {
            println!(r#"{{"status":"error","detail":"missing source"}}"#);
            exit(2);
        }
    };
    let entry = req["entry"].as_str().unwrap_or("d_main");
    let caps: Vec<String> = req["caps"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();

    let mut app_files = vec![("main.at".to_string(), source.to_string())];
    if source.contains("use app.json.") {
        app_files.push((
            "json.at".to_string(),
            include_str!("../../../../../../stdlib/ace/std/json.at").to_string(),
        ));
    }
    if source.contains("use app.csv.") {
        app_files.push((
            "csv.at".to_string(),
            include_str!("../../../../../../stdlib/ace/std/csv.at").to_string(),
        ));
    }
    if source.contains("use app.redis.") {
        app_files.push((
            "redis.at".to_string(),
            include_str!("../../../../../../stdlib/ace/std/redis.at").to_string(),
        ));
    }
    let mut ctx = ace_core::source::packages::PackageAssemblyContext::new(
        ace_core::source::packages::AssemblyBackend::Av,
        ace_core::source::packages::ProviderChoice::Auto,
        ace_core::source::packages::TargetOs::Linux,
    );
    let compiled = if mode == "pkg-std" || mode == "auto-std" {
        let inputs: Vec<ace_core::source::packages::PackageModuleInput> = app_files
            .iter()
            .map(|(name, content)| ace_core::source::packages::PackageModuleInput {
                package: "app".into(),
                version: "1.0.0".into(),
                id: name.trim_end_matches(".at").into(),
                source: content.clone(),
                provider: None,
            })
            .collect();
        if mode == "auto-std" {
            ace_source_query::modules::packages::compile_package_product_auto_prepared_with_context(
                &inputs,
                "app::main",
                &[ace_core::source::packages::PACKAGES_CAPABILITY.to_string()],
                ace_core::source::cst::FrontBudget::WORK_OWNED_64MIB,
                Some(&ctx),
                |_| Ok(()),
            )
        } else {
            ace_source_query::modules::packages::compile_package_product(
                &inputs,
                "app::main",
                &[ace_core::source::packages::PACKAGES_CAPABILITY.to_string()],
                ace_core::source::cst::FrontBudget::WORK_OWNED_64MIB,
            )
        }
    } else {
        let inputs_res = match mode {
            "aggregates" => ace_source_query::modules::packages::assemble_stdlib_aggregates_inputs(
                &app_files,
                "app::main",
                &mut ctx,
            ),
            _ => ace_source_query::modules::packages::assemble_stdlib_sys_inputs(
                &app_files,
                "app::main",
                &mut ctx,
            ),
        };
        let inputs = match inputs_res {
            Ok(v) => v,
            Err(e) => {
                println!(
                    "{}",
                    serde_json::json!({ "status": "assemble_error", "detail": e })
                );
                exit(3);
            }
        };
        ace_source_query::modules::packages::compile_assembled_aggregates_inputs(
            &inputs,
            "app::main",
            ace_core::source::cst::FrontBudget::WORK_OWNED_64MIB,
            &ctx,
        )
    };
    let product = match compiled {
        Ok(p) => p,
        Err(diags) => {
            let msg = diags
                .iter()
                .map(|d| format!("{}: {} {}", d.module, d.diagnostic.code, d.diagnostic.message))
                .collect::<Vec<_>>()
                .join("; ");
            println!(
                "{}",
                serde_json::json!({ "status": "compile_error", "detail": msg })
            );
            exit(3);
        }
    };
    let store_dir = std::env::temp_dir().join(format!("av-stdlib-run-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&store_dir);
    let _ = std::fs::create_dir_all(&store_dir);
    let target = match ace_av::modules::packages::PackageAvTarget::cold_with_entry(
        &store_dir,
        &product,
        entry,
    ) {
        Ok(t) => t,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&store_dir);
            println!(
                "{}",
                serde_json::json!({ "status": "link_error", "detail": e })
            );
            exit(3);
        }
    };
    #[cfg(target_os = "linux")]
    let mut backend = ace_av_core::platform_io::LinuxPlatformIo::default();
    #[cfg(not(target_os = "linux"))]
    let mut backend = ace_av_core::platform_io::Win32PlatformIo::default();
    let limits = ace_av_core::ExecLimits {
        max_steps: req["max_steps"].as_u64().unwrap_or(10_000_000),
        wall: std::time::Duration::from_secs(req["wall_secs"].as_u64().unwrap_or(20)),
        ..ace_av_core::ExecLimits::default()
    };
    struct StdlibConsole;
    impl ace_av_core::host::ConsoleHost for StdlibConsole {
        fn retained_bytes(&self) -> usize {
            0
        }
        fn write(
            &mut self,
            stream: ace_av_core::host::Stream,
            bytes: &[u8],
            _cancel: &ace_av_core::CancelFlag,
        ) -> Result<(), ace_av_core::host::HostError> {
            use std::io::Write as _;
            match stream {
                ace_av_core::host::Stream::Stdout => {
                    let _ = std::io::stdout().write_all(bytes);
                }
                ace_av_core::host::Stream::Stderr => {
                    let _ = std::io::stderr().write_all(bytes);
                }
            }
            Ok(())
        }
    }
    let mut console = StdlibConsole;
    let cancel = ace_av_core::CancelFlag::new(false);
    let run_res =
        target.run_platform_value_with(&limits, &cancel, Some(&mut console), &caps, &mut backend);
    let _ = std::fs::remove_dir_all(&store_dir);
    let out_json_path = req["out_json"].as_str();
    let emit_result = |payload: serde_json::Value, code: i32| -> ! {
        if let Some(p) = out_json_path {
            let _ = std::fs::write(p, payload.to_string());
        } else {
            println!("{payload}");
        }
        exit(code);
    };
    match run_res {
        Ok((outcome, _summary)) => {
            let (kind, val_i32) = match &outcome {
                ace_av_core::contract::ExecOutcome::Success {
                    value: ace_av_core::contract::Value::I32(v),
                    ..
                } => ("success", Some(*v)),
                ace_av_core::contract::ExecOutcome::Exit { code, .. } => ("exit", Some(*code)),
                _other => ("other", None),
            };
            emit_result(
                serde_json::json!({
                    "status": "ok",
                    "kind": kind,
                    "value": val_i32,
                    "outcome": format!("{outcome:?}"),
                }),
                0,
            );
        }
        Err(e) => {
            emit_result(
                serde_json::json!({ "status": "run_error", "detail": format!("{e:?}") }),
                4,
            );
        }
    }
}
