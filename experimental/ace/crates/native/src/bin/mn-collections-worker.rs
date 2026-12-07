//! Explicit collections consumer. Expected values never cross this boundary.
//! Transport is the existing bounded MN rounds shape; recipe/ABI are distinct.
use ace_native::{
    collections_incremental::{CollectionRun, CollectionsIncrementalSession},
    driver::MnDriver,
    MnError,
};
use base64::Engine as _;
use serde_json::{json, Value};
use std::{
    io::{BufRead, Write},
    path::Path,
    process::ExitCode,
};
#[global_allocator]
static ALLOCATOR: ace_native::collections_memory::CollectionsAllocator =
    ace_native::collections_memory::CollectionsAllocator;
const RECIPE: &str = ace_native::collections_layout::RECIPE;
/// PLAN-919: the lifecycle recipe rides this worker (same runtime/ABI and
/// observe channel; only the wrapper knobs and the request face differ).
const RESOURCE_EVENTS_RECIPE: &str = "ac/mir-native-resource-events-v1";
/// PLAN-923: the resource-guards recipe rides the same worker with the
/// per-seam injection knobs (fail_seam / fail_text_nth / fail_ledger_nth).
const RESOURCE_GUARDS_RECIPE: &str = "ac/mir-native-resource-guards-v1";
/// PLAN-924: the native closures-resource recipe rides the same worker and
/// runtime library (mn.collections.runtime/4 with the closure env surface);
/// the seam domain extends to S9 (the env node allocation).
const CLOSURES_RESOURCE_RECIPE: &str = "ac/mir-native-closures-resource-v1";
const LINE_CAP: usize = (4 << 20) * 4 / 3 + (64 << 10);
static PRIVATE_BASE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
fn process_memory() -> (u64, u64, bool) {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::{
            ProcessStatus::{
                K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
            },
            Threading::GetCurrentProcess,
        };
        let mut counters: PROCESS_MEMORY_COUNTERS_EX = std::mem::zeroed();
        let size = std::mem::size_of_val(&counters) as u32;
        counters.cb = size;
        if K32GetProcessMemoryInfo(
            GetCurrentProcess(),
            (&mut counters as *mut PROCESS_MEMORY_COUNTERS_EX).cast::<PROCESS_MEMORY_COUNTERS>(),
            size,
        ) != 0
        {
            return (
                counters.PrivateUsage as u64,
                counters.PeakPagefileUsage as u64,
                true,
            );
        }
    }
    (0, 0, false)
}
fn worker_memory() -> Value {
    let (current, peak, ok) = process_memory();
    let base = PRIVATE_BASE.load(std::sync::atomic::Ordering::Relaxed);
    json!({"base":base,"current":current,"peak":peak,"delta":peak.saturating_sub(base),"ok":u32::from(ok)})
}
/// PLAN-1034 IPC-02: the reader's three ends stay DISTINCT — pure EOF at
/// the frame start (Ok(None) = "missing request"), a frame that exceeds
/// the LINE_CAP (which counts the trailing LF — this channel REQUIRES a
/// final LF and strict `serde_json::from_slice` byte admission; it must
/// NOT be loosened to match the other line workers), and EOF mid-frame
/// without the terminating LF. I/O errors propagate as named errors from
/// `read_until`. All three keep their own message; none is folded into
/// another.
fn read_line(reader: &mut impl BufRead) -> Result<Option<Value>, String> {
    read_line_with_cap(reader, LINE_CAP)
}

fn read_line_with_cap(reader: &mut impl BufRead, cap: usize) -> Result<Option<Value>, String> {
    use std::io::Read;
    let mut bytes = Vec::new();
    reader
        .take((cap + 1) as u64)
        .read_until(b'\n', &mut bytes)
        .map_err(|e| format!("request line i/o: {e}"))?;
    if bytes.is_empty() {
        return Ok(None);
    }
    if bytes.len() > cap {
        return Err(format!(
            "request line exceeds the {}-byte cap ({} observed, LF included)",
            cap,
            bytes.len()
        ));
    }
    if bytes.last() != Some(&b'\n') {
        return Err("request line missing the terminating LF (EOF mid-frame)".into());
    }
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(|e| e.to_string())
}
fn respond(echo: &Value, result: Result<Value, String>) -> Result<(), String> {
    let mut response = echo.clone();
    match result {
        Ok(ok) => response["ok"] = ok,
        Err(error) => response["error"] = json!({"code":"mn.collections.worker","message":error}),
    }
    let bytes = serde_json::to_vec(&response).map_err(|e| e.to_string())?;
    if bytes.len() > LINE_CAP {
        return Err("response exceeds line cap".into());
    }
    let stdout = std::io::stdout();
    let mut output = stdout.lock();
    output
        .write_all(&bytes)
        .and_then(|_| output.write_all(b"\n"))
        .and_then(|_| output.flush())
        .map_err(|e| e.to_string())
}
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
fn identity() -> Value {
    json!({"recipe":RECIPE,"worker_version":"mnworker/1.0","mn_abi":ace_native::config::MN_ABI,"worker_memory":worker_memory(),
    "mn_target":ace_native::config::MN_TARGET,"collections_abi":ace_native::collections_lower::ABI,
    "collections_codegen":ace_native::collections_layout::codegen_build(),"counters":{},"spans":{}})
}
fn run_json(
    run: CollectionRun,
    op: &str,
    changed: Option<&str>,
    runtime: Option<&ace_native::collections_runtime::Identity>,
    link: Option<&[String; 3]>,
) -> Value {
    let mut out = identity();
    out["allocation_meter"] = json!(ace_native::collections_memory::snapshot());
    out["runtime_identity"] = json!(runtime);
    out["link_identity"] = json!(link);
    out["op"] = json!(op);
    out["exit_code"] = json!(run.exit_code);
    out["stderr_hex"] = json!(hex(&run.stderr));
    out["stdout_hex"] = json!(hex(&run.stdout));
    out["manifest_fp"] = json!(run.build.manifest_fp);
    out["manifest_id"] = json!(run.build.manifest_artifact_id);
    out["wall_ms"] = json!(run.work.elapsed_ms);
    out["changed_fn"] = json!(changed);
    out["codegen_units"] = json!(run
        .work
        .obs
        .counters
        .get("codegen_emit_units")
        .copied()
        .unwrap_or(0));
    out["cache_hits"] = json!(run
        .work
        .obs
        .counters
        .get("cache_hit_coff")
        .copied()
        .unwrap_or(0));
    out["reused_history_unit"] = json!(
        changed.is_some()
            && run
                .work
                .obs
                .counters
                .get("codegen_emit_units")
                .copied()
                .unwrap_or(0)
                == 0
    );
    out["refused"] = Value::Null;
    out["infra"] = Value::Null;
    // Session preparation structurally checks actual stage observations and Rc
    // identities before publication; include the raw producer observations too.
    out["unaffected_stage_delta"] = json!(run
        .work
        .bodies
        .iter()
        .filter(|(name, _)| Some(name.as_str()) != changed)
        .map(|(_, w)| (w.resolve + w.typecheck + w.plan + w.bind) as u64)
        .sum::<u64>());
    out["whole_module_stage_delta"] = json!(0);
    out["fallback_whole_lower"] = json!(0);
    out["parsed_functions"] = json!(run.work.syntax.parsed_functions);
    out["bodies"] = json!(run
        .work
        .bodies
        .iter()
        .map(|(name, w)| (name, json!([w.resolve, w.typecheck, w.plan, w.bind])))
        .collect::<std::collections::BTreeMap<_, _>>());
    out["ledger_peaks"] = json!(run.work.obs.ledger.peaks());
    out["counters"] = json!(run.work.obs.counters);
    out["spans"] = json!(run.work.obs.spans);
    out
}
fn error_json(error: MnError) -> Result<Value, String> {
    if matches!(
        error,
        MnError::Admit("collections-observation" | "runtime-value", _)
    ) {
        return Err(format!("{}: {}", error.code(), error.message()));
    }
    match error {
        MnError::Unsupported(..) | MnError::Admit(..) => {
            let mut out = identity();
            out["diagnostic"] = json!({"code":error.code(),"message":error.message()});
            Ok(out)
        }
        _ => Err(format!("{}: {}", error.code(), error.message())),
    }
}
fn str_field<'a>(request: &'a Value, key: &str) -> Result<&'a str, String> {
    request
        .get(key)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("missing {key}"))
}
fn serve() -> Result<(), String> {
    let stdin = std::io::stdin();
    let mut input = stdin.lock();
    ace_native::collections_memory::reset_peaks();
    let mut request = read_line(&mut input)?.ok_or("missing request")?;
    let echo = json!({"schema":"mnworker/1","nonce":request["nonce"],"request_hash":request["request_hash"]});
    let mut execute = || -> Result<(Option<CollectionsIncrementalSession>, Value), String> {
        let recipe_field = str_field(&request, "recipe")?.to_string();
        if recipe_field != RECIPE
            && recipe_field != RESOURCE_EVENTS_RECIPE
            && recipe_field != RESOURCE_GUARDS_RECIPE
            && recipe_field != CLOSURES_RESOURCE_RECIPE
        {
            return Err("wrong collections recipe".into());
        }
        // Binding is recomputed from the actual request, not merely echoed.
        use sha2::{Digest, Sha256};
        // Map::remove may swap the final key into the removed position when
        // preserve_order is enabled. Reconstruct the unsigned object so a
        // legitimate hash key in the middle cannot reorder signed fields.
        let unsigned = Value::Object(
            request
                .as_object()
                .ok_or("request object")?
                .iter()
                .filter(|(key, _)| key.as_str() != "request_hash")
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect(),
        );
        let actual_request_hash = hex(&Sha256::digest(unsigned.to_string().as_bytes()));
        if str_field(&request, "request_hash")? != actual_request_hash {
            return Err(format!(
                "request hash mismatch (render_bytes={}, actual={}, supplied={})",
                unsigned.to_string().len(),
                actual_request_hash,
                str_field(&request, "request_hash")?
            ));
        }
        drop(unsigned);
        if request.get("mode").and_then(Value::as_str) == Some("identity") {
            let runtime =
                ace_native::collections_runtime::prepare(None).map_err(|e| e.message())?;
            let mut out = identity();
            out["runtime_identity"] = json!(runtime.identity);
            let (lld, sdk, kernel) =
                ace_native::link_driver::collections_link_identities().map_err(|e| e.message())?;
            out["link_identity"] = json!([lld, sdk, kernel]);
            return Ok((None, out));
        }
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(str_field(&request, "source_b64")?)
            .map_err(|e| e.to_string())?;
        if bytes.len() > ace_native::config::MAX_INPUT_BYTES {
            return Err("source cap".into());
        }
        let source = String::from_utf8(bytes).map_err(|e| e.to_string())?;
        // The signed wire image is no longer a producer input. Keep the decoded
        // source, not two base64 copies, throughout the retained frontend build.
        request.as_object_mut().unwrap().remove("source_b64");
        let store = Path::new(str_field(&request, "store_root")?);
        let workdir = Path::new(str_field(&request, "workdir")?);
        if let Some(parent) = store.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            ace_native::link_driver::set_tool_disk_memo(
                parent.join("mn-collections-tool-hints.json"),
            );
        }
        let entry = str_field(&request, "entry")?;
        if std::env::var("AC_MN_COLLECTIONS_FAULT").as_deref() == Ok("omit-frame-free") {
            // Actual incorrect native code, with no persistent cache available.
            ace_native::collections_lower::test_omit_frame_free(true);
            let mut isolated = MnDriver::ephemeral();
            let run = isolated.request_collections(&source, entry, workdir, None);
            let omitted = ace_native::collections_lower::test_omitted_returns();
            ace_native::collections_lower::test_omit_frame_free(false);
            std::fs::create_dir_all(workdir).map_err(|e| e.to_string())?;
            std::fs::write(workdir.join(".mn889-omitted-free.stderr"), &run.stderr)
                .map_err(|e| e.to_string())?;
            std::fs::write(workdir.join(".mn889-omitted-free.json"),json!({"omitted_native_returns":omitted,"exit_code":run.exit_code,"codegen_units":run.obs.counters.get("codegen_emit_units"),"source_hash":ace_native::cache::content_hash(source.as_bytes())}).to_string()).map_err(|e|e.to_string())?;
            let mut out = identity();
            out["allocation_meter"] = json!(ace_native::collections_memory::snapshot());
            out["exit_code"] = json!(run.exit_code);
            out["stderr_hex"] = json!(hex(&run.stderr));
            out["stdout_hex"] = json!(hex(&run.stdout));
            out["counters"] = json!(run.obs.counters);
            out["spans"] = json!(run.obs.spans);
            out["omitted_native_returns"] = json!(omitted);
            return Ok((None, out));
        }
        // PLAN-919/923: the lifecycle and resource-guards requests — the
        // SAME collections pipeline and the SAME managed publication
        // (manifest identity chain), with the observation switch on and
        // the exit/injection knobs baked into the wrapper. Operations and
        // budgets only; the parent judges stderr. Guards adds the per-seam
        // injection knob (fail_seam [seam, nth]) and the embedded text
        // runtime's own seam channels (fail_text_nth / fail_ledger_nth).
        if recipe_field == RESOURCE_EVENTS_RECIPE
            || recipe_field == RESOURCE_GUARDS_RECIPE
            || recipe_field == CLOSURES_RESOURCE_RECIPE
        {
            let res = request
                .get("resource")
                .ok_or("resource recipes require a resource object")?;
            let knob = |k: &str| -> Result<Option<u64>, String> {
                match res.get(k) {
                    None | Some(Value::Null) => Ok(None),
                    Some(v) => v
                        .as_u64()
                        .filter(|n| *n >= 1)
                        .map(Some)
                        .ok_or_else(|| format!("resource.{k} must be an integer >= 1")),
                }
            };
            let fail_seam = match res.get("fail_seam") {
                None | Some(Value::Null) => None,
                Some(v) => {
                    let arr = v
                        .as_array()
                        .ok_or("resource.fail_seam must be a [seam, nth] pair")?;
                    if arr.len() != 2 {
                        return Err("resource.fail_seam must be a [seam, nth] pair".into());
                    }
                    let seam_max = if recipe_field == CLOSURES_RESOURCE_RECIPE {
                        9
                    } else {
                        8
                    };
                    let seam = arr[0]
                        .as_u64()
                        .filter(|n| (1..=seam_max).contains(n))
                        .ok_or("resource.fail_seam seam must be 1..=8 (1..=9 for closures)")?;
                    let nth = arr[1]
                        .as_u64()
                        .filter(|n| *n >= 1)
                        .ok_or("resource.fail_seam nth must be >= 1")?;
                    Some((seam as u32, nth))
                }
            };
            let knobs = ace_native::collections_lower::WrapperKnobs {
                observe: true,
                quiet_text: false,
                budget_bytes: knob("budget_bytes")?,
                cancel_after_work: knob("cancel_after_work")?,
                fail_nth: knob("fail_nth")?,
                fail_seam,
                fail_text_nth: knob("fail_text_nth")?,
                fail_ledger_nth: knob("fail_ledger_nth")?,
                lang_error: false,
                bind_platform_ledger: false,
                net_drain: false,
                lang_nonce: 0,
                sched_drain: false,
            };
            let mut driver =
                MnDriver::with_store(store, "mn-collections-case").map_err(|e| e.message())?;
            let run = if recipe_field == CLOSURES_RESOURCE_RECIPE {
                driver.request_closures_resource(&source, entry, workdir, None, knobs)
            } else {
                driver.request_resource_events(&source, entry, workdir, None, knobs)
            };
            // A trap/budget/cancel exit is a REAL run whose facts (exit +
            // stderr with the event stream) were retained — report them;
            // only a run with no facts at all is a worker error.
            if run.exit_code.is_none() {
                return Err(run
                    .error
                    .map(|e| e.message())
                    .unwrap_or("resource run failed".into()));
            }
            let runtime =
                ace_native::collections_runtime::prepare(None).map_err(|e| e.message())?;
            let (lld, sdk, kernel) =
                ace_native::link_driver::collections_link_identities().map_err(|e| e.message())?;
            let mut out = identity();
            // The recipe echo follows the REQUEST identity (the lifecycle
            // and guards recipes are this worker's admitted faces).
            out["recipe"] = json!(recipe_field);
            out["allocation_meter"] = json!(ace_native::collections_memory::snapshot());
            out["exit_code"] = json!(run.exit_code);
            out["stderr_hex"] = json!(hex(&run.stderr));
            out["stdout_hex"] = json!(hex(&run.stdout));
            out["manifest_fp"] = json!(run.manifest_fp);
            out["runtime_identity"] = json!(runtime.identity);
            out["link_identity"] = json!([lld, sdk, kernel]);
            out["counters"] = json!(run.obs.counters);
            out["spans"] = json!(run.obs.spans);
            return Ok((None, out));
        }
        let mut driver =
            MnDriver::with_store(store, "mn-collections-case").map_err(|e| e.message())?;
        if let Some(id) = request.get("manifest_id").and_then(Value::as_str) {
            if request.get("mode").and_then(Value::as_str) == Some("rounds") {
                return Err("restore cannot create a retained source session".into());
            }
            let persisted = ace_artifacts::store::ManagedStore::open_existing(store)
                .map_err(|e| e.to_string())?;
            let manifest = ace_native::collections_artifacts::get_manifest(&persisted, id)
                .map_err(|e| e.message())?;
            let normalized = if entry.starts_with("d_") {
                entry.to_owned()
            } else {
                format!("d_{entry}")
            };
            if manifest.source_hash != ace_native::cache::content_hash(source.as_bytes())
                || manifest.entry != normalized
            {
                return Err("restore source/entry binding mismatch".into());
            }
            drop(persisted);
            driver.forbid_codegen = true;
            let run = driver.request_restored_collections(id, workdir, None);
            if !run.ok {
                return Err(run
                    .error
                    .map(|e| e.message())
                    .unwrap_or("restore failed".into()));
            }
            let mut out = identity();
            out["allocation_meter"] = json!(ace_native::collections_memory::snapshot());
            out["exit_code"] = json!(run.exit_code);
            out["stderr_hex"] = json!(hex(&run.stderr));
            out["stdout_hex"] = json!(hex(&run.stdout));
            out["manifest_fp"] = json!(run.manifest_fp);
            out["runtime_identity"] = json!(manifest.runtime);
            out["link_identity"] = json!([manifest.lld, manifest.sdk, manifest.kernel32]);
            out["manifest_id"] = json!(run.manifest_artifact_id);
            out["counters"] = json!(run.obs.counters);
            out["spans"] = json!(run.obs.spans);
            return Ok((None, out));
        }
        match CollectionsIncrementalSession::new(&source, entry, driver, workdir, None) {
            Ok((session, run)) => {
                let out = run_json(
                    run,
                    if request.get("mode").and_then(Value::as_str) == Some("rounds") {
                        "warmup"
                    } else {
                        "run"
                    },
                    None,
                    session.runtime_identity(),
                    session.link_identity(),
                );
                Ok((Some(session), out))
            }
            Err(error) => Ok((None, error_json(error)?)),
        }
    };
    let (session, out) = match execute() {
        Ok(value) => value,
        Err(error) => {
            respond(&echo, Err(error))?;
            return Ok(());
        }
    };
    respond(&echo, Ok(out))?;
    let Some(mut session) = session else {
        return Ok(());
    };
    match std::env::var("AC_MN_COLLECTIONS_FAULT").as_deref() {
        Ok("whole-front") => session.negative_controls.whole_frontend = true,
        Ok("whole-lower") => session.negative_controls.whole_lower = true,
        Ok("copy-unchanged") => session.negative_controls.copy_unchanged_code = true,
        _ => {}
    }
    if request.get("mode").and_then(Value::as_str) != Some("rounds") {
        session.close();
        return Ok(());
    }
    loop {
        ace_native::collections_memory::reset_peaks();
        let Some(step) = read_line(&mut input)? else {
            break;
        };
        let echo = json!({"schema":"mnworker/1","nonce":step["nonce"]});
        if step.get("op").and_then(Value::as_str) == Some("close") {
            session.close();
            respond(
                &echo,
                Ok(
                    json!({"op":"close","allocation_meter":ace_native::collections_memory::snapshot(),"worker_memory":worker_memory()}),
                ),
            )?;
            return Ok(());
        }
        let result = (|| -> Result<Value, String> {
            let op = str_field(&step, "op")?;
            let before = session.identities();
            match op {
                "edit-source" => {
                    let from = str_field(&step, "from")?;
                    let to = step.get("to").and_then(Value::as_str).ok_or("missing to")?;
                    if session.source().matches(from).count() != 1 {
                        return Err("edit must match exactly once".into());
                    }
                    let source = session.source().replacen(from, to, 1);
                    let candidate = session.prepare_source(&source).map_err(|e| {
                        format!(
                            "{}; actual parsed={:?}; actual bodies={:?}; actual counters={:?}",
                            e.message(),
                            session.last_work().syntax.parsed_functions,
                            session.last_work().bodies,
                            session.last_work().obs.counters
                        )
                    })?;
                    let changed = candidate.changed_function().map(str::to_string);
                    let run = session
                        .commit_prepared(candidate)
                        .map_err(|e| e.message())?;
                    let mut out = run_json(
                        run,
                        op,
                        changed.as_deref(),
                        session.runtime_identity(),
                        session.link_identity(),
                    );
                    let after = session.identities();
                    out["identities_before"] = json!(before);
                    out["identities_after"] = json!(after);
                    Ok(out)
                }
                "declaration-invalidate" => {
                    // PLAN-914 (I04): the explicit declaration/layout
                    // invalidation round — cold declaration frontend, then a
                    // dependency-precise rebuild (byte-identical units keep
                    // their resident objects).
                    let from = str_field(&step, "from")?;
                    let to = step.get("to").and_then(Value::as_str).ok_or("missing to")?;
                    if session.source().matches(from).count() != 1 {
                        return Err("declaration edit must match exactly once".into());
                    }
                    let source = session.source().replacen(from, to, 1);
                    let candidate = session.prepare_declaration_change(&source).map_err(|e| {
                        format!(
                            "{}; actual counters={:?}",
                            e.message(),
                            session.last_work().obs.counters
                        )
                    })?;
                    let run = session
                        .commit_prepared(candidate)
                        .map_err(|e| e.message())?;
                    let mut out = run_json(
                        run,
                        op,
                        None,
                        session.runtime_identity(),
                        session.link_identity(),
                    );
                    let after = session.identities();
                    out["identities_before"] = json!(before);
                    out["identities_after"] = json!(after);
                    Ok(out)
                }
                "run" => {
                    let source = session.source().to_owned();
                    let run = session.apply_source(&source).map_err(|e| e.message())?;
                    let mut out = run_json(
                        run,
                        op,
                        None,
                        session.runtime_identity(),
                        session.link_identity(),
                    );
                    out["identities_before"] = json!(before);
                    out["identities_after"] = json!(session.identities());
                    Ok(out)
                }
                _ => Err("unsupported collections operation".into()),
            }
        })();
        respond(&echo, result)?;
    }
    session.close();
    Ok(())
}
fn main() -> ExitCode {
    PRIVATE_BASE.store(process_memory().0, std::sync::atomic::Ordering::Relaxed);
    match serve() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("mn-collections-worker: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod allocation_controls {
    #[test]
    fn exact_backing_alignment_realloc_unwind_and_partition_boundary() {
        use ace_native::{collections_memory as meter, resources::Partition};
        use std::alloc::{alloc, dealloc, realloc, Layout};
        let initial = meter::snapshot().current;
        unsafe {
            let layout = Layout::from_size_align(37, 4096).unwrap();
            let ptr = meter::scoped(Partition::Io, || alloc(layout));
            assert!(!ptr.is_null());
            assert_eq!((ptr as usize) % 4096, 0);
            for i in 0..37 {
                ptr.add(i).write(i as u8);
            }
            assert_eq!(meter::snapshot().current[2] - initial[2], 4133);
            let resized = realloc(ptr, layout, 80);
            assert!(!resized.is_null());
            assert_eq!((resized as usize) % 4096, 0);
            for i in 0..37 {
                assert_eq!(resized.add(i).read(), i as u8);
            }
            assert_eq!(meter::snapshot().current[2], initial[2]);
            dealloc(resized, Layout::from_size_align(80, 4096).unwrap());
            meter::reset_peaks();
            let size = (8 << 20) - 4 * std::mem::size_of::<usize>();
            let layout = Layout::from_size_align(size, 8).unwrap();
            let boundary = meter::scoped(Partition::Io, || alloc(layout));
            assert!(!boundary.is_null());
            assert_eq!(meter::snapshot().current[2] - initial[2], 8 << 20);
            assert!(meter::check().is_ok());
            let one = Layout::from_size_align(1, 1).unwrap();
            let excess = meter::scoped(Partition::Io, || alloc(one));
            assert!(!excess.is_null());
            assert!(meter::check().is_err());
            dealloc(excess, one);
            dealloc(boundary, layout);
            assert_eq!(meter::snapshot().current[2], initial[2]);
            meter::reset_peaks();
            assert!(meter::check().is_ok());
        }
        // Scope restoration runs during unwinding too; the original partition
        // owns its eventual frees even when the caller changes scopes.
        let _ = std::panic::catch_unwind(|| {
            meter::scoped(Partition::MirSymbol, || panic!("allocator scope control"))
        });
        let mut after = std::vec::Vec::<u8>::with_capacity(1024);
        after.push(7);
        assert_eq!(meter::snapshot().current[0], initial[0]);
        drop(after);
    }
}

// ---- PLAN-1034 T-03（IPC-02 同族断言）：mn line 的含LF cap/必须尾LF/严格字节 ----
#[cfg(test)]
mod audit1034_ipc_02_mn {
    use super::*;

    /// 冻结 cap 值自检：5657941 = (4MiB * 4/3) + 64KiB（含 LF 计量）。
    #[test]
    fn line_cap_is_the_frozen_native_inclusive_value() {
        assert_eq!(LINE_CAP, (4usize << 20) * 4 / 3 + (64 << 10));
        assert_eq!(LINE_CAP, 5_657_941);
    }

    /// 恰 cap（含 LF）接受；cap+1 拒绝——本通道 LF 计入 cap。
    #[test]
    fn cap_includes_lf_boundary() {
        let cap = 8usize;
        // 帧 b'{',"a",:,"1",}' = 7B + LF = 8B == cap：接受。
        let frame: &[u8] = &[b'{', b'"', b'a', b'"', b':', b'1', b'}', 0x0au8];
        assert_eq!(frame.len(), cap);
        match read_line_with_cap(&mut &frame[..], cap) {
            Ok(Some(v)) => assert_eq!(v["a"], 1),
            other => panic!("cap-equal (LF included) must pass, got {other:?}"),
        }
        // 8B 帧 + LF = 9B = cap+1：超限。
        let over: &[u8] = &[b'{', b'"', b'a', b'"', b':', b'1', b'2', b'}', 0x0au8];
        assert_eq!(over.len(), cap + 1);
        match read_line_with_cap(&mut &over[..], cap) {
            Err(m) => assert!(m.contains("exceeds the 8-byte cap"), "{m}"),
            other => panic!("cap+1 must be rejected, got {other:?}"),
        }
    }

    /// EOF 起始 → Ok(None)（missing request 语境）；EOF 半帧无尾 LF →
    /// 具名拒绝（不与超限混淆）；IO 错误经 read_until 具名传播。
    #[test]
    fn eof_overcap_and_missing_lf_stay_distinct() {
        match read_line_with_cap(&mut &b""[..], 8) {
            Ok(None) => {}
            other => panic!("empty start is Ok(None), got {other:?}"),
        }
        let half: &[u8] = &[b'{', b'"', b'a', b'"'];
        match read_line_with_cap(&mut &half[..], 8) {
            Err(m) => assert!(m.contains("missing the terminating LF"), "{m}"),
            other => panic!("EOF mid-frame must be named missing-LF, got {other:?}"),
        }
        struct IoReader;
        impl std::io::Read for IoReader {
            fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                Err(std::io::Error::other("kernel read gone"))
            }
        }
        impl std::io::BufRead for IoReader {
            fn fill_buf(&mut self) -> std::io::Result<&[u8]> {
                Err(std::io::Error::other("kernel read gone"))
            }
            fn consume(&mut self, _: usize) {}
        }
        match read_line_with_cap(&mut IoReader, 8) {
            Err(m) => assert!(m.contains("i/o"), "{m}"),
            other => panic!("IO must be named, got {other:?}"),
        }
    }

    /// 严格字节准入：非 UTF-8 字节帧（有尾 LF）拒绝，不 lossy。
    #[test]
    fn strict_bytes_reject_invalid_utf8() {
        let frame: &[u8] = &[b'{', 0xffu8, b'}', 0x0au8];

        match read_line_with_cap(&mut &frame[..], 8) {
            // 严格 from_slice：非法字节帧拒绝（serde 的语法/UTF-8 错误皆
            // 可），绝不 lossy 成可解析文本。
            Err(_) => {}
            other => panic!("invalid utf-8 must be rejected strictly, got {other:?}"),
        }
    }
}
