//! PLAN-1361 (M3 W2 A05b): A2R owned async capture (`~{ ... }`) & lifecycle.
//!
//! True chain: source -> compile_language_source -> SemanticView ->
//! lower_language_program -> assemble_language_file_set -> real rustc ->
//! real exe -> parent-side verification of V-01..V-05 plus cross-thread
//! lifecycle observer & negative ledger controls.

use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use ace_a2x_core::SemanticView;
use ace_a2x_rust::{
    assemble_language_file_set, canonical_execution_config, lower_language_program,
};
use ace_core::source::compile_language_source;

const LANG_CAPS: &[&str] = &[
    "ac.source.language.av/v1",
    "console.stdout",
    "console.stderr",
];

static NEXT_SCRATCH: AtomicU64 = AtomicU64::new(1);

struct ScratchDir(PathBuf);

impl ScratchDir {
    fn new(tag: &str) -> Self {
        let id = NEXT_SCRATCH.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("plan1361-{}-{}-{}", tag, std::process::id(), id));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create scratch dir");
        Self(dir)
    }

    fn path(&self) -> &std::path::Path {
        &self.0
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn rustc() -> String {
    std::env::var("RUSTC").unwrap_or_else(|_| "rustc".to_string())
}

fn assert_rustc_available() {
    let ok = Command::new(rustc())
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    assert!(ok, "rustc must be available to run PLAN-1361 A2R tests");
}

fn emit_fileset(name: &str, src: &str) -> BTreeMap<String, String> {
    let caps: Vec<String> = LANG_CAPS.iter().map(|s| (*s).to_string()).collect();
    let compiled = compile_language_source(src, "main.at", &caps).unwrap_or_else(|ds| {
        panic!(
            "frontend diagnostics for {name}: {}",
            ds.iter()
                .map(|d| format!("{}: {}", d.code, d.message))
                .collect::<Vec<_>>()
                .join("; ")
        )
    });
    let view = SemanticView::from_checked(&compiled.checked)
        .unwrap_or_else(|r| panic!("view admission for {name}: {r}"));
    let program = lower_language_program(&view, "main")
        .unwrap_or_else(|r| panic!("lowering for {name}: {r}"));
    let cfg = canonical_execution_config("debug", 16_777_216, None, false, false);
    let fs =
        assemble_language_file_set(&view, &program, &compiled.input_hash, "1361", &cfg, "main");
    fs.files
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

fn compile_and_run_files(tag: &str, files: &BTreeMap<String, String>) -> (bool, String, String) {
    assert_rustc_available();
    let scratch = ScratchDir::new(tag);
    for (path, content) in files {
        std::fs::write(scratch.path().join(path), content).expect("write generated file");
    }
    let exe = scratch.path().join("a2x_lang_run.exe");
    let mut compiler = Command::new(rustc());
    compiler
        .args(["--edition", "2021"])
        .arg("-o")
        .arg(&exe)
        .arg("main.rs")
        .current_dir(scratch.path());
    let compile_out = auto_tool_execution::run_command_capture(
        compiler,
        auto_tool_execution::TreeScope::ProcessTree,
        None,
    )
    .expect("spawn rustc");
    assert_eq!(
        compile_out.kind,
        auto_tool_execution::ExitKind::Success,
        "rustc compile failed for {tag}:\n{}",
        String::from_utf8_lossy(compile_out.stderr.as_deref().unwrap_or_default())
    );
    let mut cmd = Command::new(&exe);
    cmd.current_dir(scratch.path());
    let run = auto_tool_execution::run_command_capture(
        cmd,
        auto_tool_execution::TreeScope::ProcessTree,
        None,
    )
    .expect("run compiled exe");
    let stdout = String::from_utf8_lossy(run.stdout.as_deref().unwrap_or_default()).to_string();
    let stderr = String::from_utf8_lossy(run.stderr.as_deref().unwrap_or_default()).to_string();
    (
        run.kind == auto_tool_execution::ExitKind::Success,
        stdout,
        stderr,
    )
}

#[test]
fn plan1361_v01_case220_owned_capture_compiles_and_runs() {
    let src = "fn main() int {\n let text Str = \"stays owned\"\n let f = ~{\n   sleep(25)\n   print(text)\n   42\n }\n return f.wait\n}\n";
    let files = emit_fileset("v01-case220", src);
    let generated = files.get("generated.rs").expect("generated.rs");
    assert!(
        !generated.contains("__cap_str_"),
        "async block must not double-lower sync closure capture:\n{generated}"
    );
    let (ok, stdout, stderr) = compile_and_run_files("v01-case220", &files);
    assert!(ok, "exe must exit cleanly; stderr={stderr}");
    assert_eq!(stdout, "stays owned\nvalue:42\n");
    assert!(stderr.is_empty(), "unexpected stderr: {stderr}");
}

#[test]
fn plan1361_v02_mixed_unicode_two_strings_scalar_swap_and_lazy_start() {
    // Runtime-concatenated Unicode Str + second distinct Str + scalar, plus queued lazy check.
    let src_ab = r#"fn main() int {
  let tag Str = "中文" + "数据"
  let tail Str = "第二" + "段"
  let scale int = 7
  let f = ~{
    print(tag + ":" + tail)
    scale * 6
  }
  print("queued")
  let first = f.wait
  let empty Str = ""
  let fe = ~{
    print("empty:" + empty)
    1
  }
  let fs = ~{ scale + 2 }
  return first + fe.wait + fs.wait
}
"#;
    let files_ab = emit_fileset("v02-ab", src_ab);
    let (ok, stdout_ab, stderr_ab) = compile_and_run_files("v02-ab", &files_ab);
    assert!(ok, "stderr={stderr_ab}");
    assert_eq!(stdout_ab, "queued\n中文数据:第二段\nempty:\nvalue:52\n");

    // Swapping the two captured inputs flips slot order cleanly.
    let src_ba = r#"fn main() int {
  let tag Str = "第二" + "段"
  let tail Str = "中文" + "数据"
  let scale int = 7
  let f = ~{
    print(tag + ":" + tail)
    scale * 6
  }
  print("queued")
  return f.wait
}
"#;
    let files_ba = emit_fileset("v02-ba", src_ba);
    let (ok2, stdout_ba, stderr_ba) = compile_and_run_files("v02-ba", &files_ba);
    assert!(ok2, "stderr={stderr_ba}");
    assert_eq!(stdout_ba, "queued\n第二段:中文数据\nvalue:42\n");
}

#[test]
fn plan1361_v03_bounded_sync_point_real_wait_and_ready_first() {
    // Variant A: real await blocks on a bounded Condvar gate until release.
    let src = "fn main() int {\n let text Str = \"stays owned\"\n let f = ~{\n   print(text)\n   42\n }\n return f.wait\n}\n";
    let mut files = emit_fileset("v03-sync-gate", src);
    let mut rt = files.get("a2x_runtime.rs").expect("a2x_runtime.rs").clone();
    let gate_code = r#"
struct ObsGate {
    await_entered: bool,
    body_entered: bool,
}
fn obs_gate() -> &'static (std::sync::Mutex<ObsGate>, std::sync::Condvar) {
    static GATE: std::sync::OnceLock<(std::sync::Mutex<ObsGate>, std::sync::Condvar)> =
        std::sync::OnceLock::new();
    GATE.get_or_init(|| (
        std::sync::Mutex::new(ObsGate { await_entered: false, body_entered: false }),
        std::sync::Condvar::new(),
    ))
}
"#;
    rt.push_str(gate_code);
    let orig_spawn = "    let thread = std::thread::spawn(move || {\n        let value = f(env);";
    let patched_spawn = "    let thread = std::thread::spawn(move || {\n        {\n            let (mtx, cv) = obs_gate();\n            let guard = mtx.lock().unwrap();\n            let (guard, timed) = cv.wait_timeout_while(guard, std::time::Duration::from_secs(5), |s| !s.await_entered).unwrap();\n            assert!(!timed.timed_out(), \"bounded sync gate timed out waiting for await\");\n            drop(guard);\n            eprintln!(\"obs:gate_open\");\n        }\n        eprintln!(\"obs:body_read\");\n        let value = f(env);\n        eprintln!(\"obs:reply_send\");";
    assert!(
        rt.contains(orig_spawn),
        "spawn needle missing in a2x_runtime.rs"
    );
    rt = rt.replacen(orig_spawn, patched_spawn, 1);

    let orig_await = "pub fn a2x_sched_await_raw(port: i32) -> Result<SchedValue, &'static str> {";
    let patched_await = "pub fn a2x_sched_await_raw(port: i32) -> Result<SchedValue, &'static str> {\n    eprintln!(\"obs:await_enter\");\n    {\n        let (mtx, cv) = obs_gate();\n        let mut g = mtx.lock().unwrap();\n        g.await_entered = true;\n        cv.notify_all();\n    }";
    assert!(rt.contains(orig_await), "await needle missing");
    rt = rt.replacen(orig_await, patched_await, 1);

    let orig_recv = "    match rrx.recv() {\n        Ok(v) => Ok(v),\n        Err(_) => Err(\"sched: task closed without replying\"),\n    }";
    let patched_recv = "    let res = match rrx.recv() {\n        Ok(v) => Ok(v),\n        Err(_) => Err(\"sched: task closed without replying\"),\n    };\n    eprintln!(\"obs:await_return\");\n    res";
    assert!(rt.contains(orig_recv), "recv needle missing");
    rt = rt.replacen(orig_recv, patched_recv, 1);

    files.insert("a2x_runtime.rs".to_string(), rt);
    let (ok, stdout, stderr) = compile_and_run_files("v03-sync-gate", &files);
    assert!(ok, "stderr={stderr}");
    assert_eq!(stdout, "stays owned\nvalue:42\n");
    let events: Vec<&str> = stderr.lines().filter(|l| l.starts_with("obs:")).collect();
    assert_eq!(
        events,
        vec![
            "obs:await_enter",
            "obs:gate_open",
            "obs:body_read",
            "obs:reply_send",
            "obs:await_return",
        ],
        "await must wait strictly until gate opens and reply sends"
    );

    // Variant B: body already completed before `.wait` reads the result.
    let ready_src = "fn main() int {\n let msg Str = \"pre-\" + \"ready\"\n let f = ~{ print(msg); 42 }\n sleep(20)\n let ans = f.wait\n return ans\n}\n";
    let ready_files = emit_fileset("v03-ready-first", ready_src);
    let (ok_r, out_r, err_r) = compile_and_run_files("v03-ready-first", &ready_files);
    assert!(ok_r, "stderr={err_r}");
    assert_eq!(out_r, "pre-ready\nvalue:42\n");

    // Variant C: wait-chain-interleave business order.
    let interleave_src = r#"task Worker {
    on {
        n int -> {
            print("other")
            reply(n + 1)
        }
    }
}
fn main() int {
    let h = Task.spawn("Worker", 1)
    print("before")
    let f = h.ask(41)
    let value = f.wait
    print("after")
    print(value)
    h.stop()
    return value
}
"#;
    let il_files = emit_fileset("v03-interleave", interleave_src);
    let (ok_i, out_i, err_i) = compile_and_run_files("v03-interleave", &il_files);
    assert!(ok_i, "stderr={err_i}");
    assert_eq!(out_i, "before\nother\nafter\n42\nvalue:42\n");
}

#[test]
fn plan1361_v04_negative_controls_borrow_double_wait_detach_fail_and_use_after_move() {
    let caps: Vec<String> = LANG_CAPS.iter().map(|s| (*s).to_string()).collect();

    // 1. Borrowed async capture rejects at frontend `resolve` with `source.closure-capture-unsupported`.
    let borrowed = "fn wait(text str) ~int { print(text); return 42 }\nfn main() int { return wait(\"borrowed\").wait }\n";
    let ds = compile_language_source(borrowed, "main.at", &caps)
        .expect_err("borrowed capture must reject");
    assert_eq!(ds[0].code, "source.closure-capture-unsupported", "{ds:?}");

    // 2. Double `.wait` runs body once and traps with `already-consumed future`.
    let dbl_wait = "fn main() int {\n let s Str = \"once-\" + \"wait\"\n let f = ~{ print(s); 42 }\n print(f.wait)\n return f.wait\n}\n";
    let dbl_files = emit_fileset("v04-dbl-wait", dbl_wait);
    let (ok_dw, out_dw, err_dw) = compile_and_run_files("v04-dbl-wait", &dbl_files);
    assert!(!ok_dw, "second wait must abort");
    assert_eq!(
        out_dw.matches("once-wait").count(),
        1,
        "body must run only once: {out_dw}"
    );
    let combined_dw = format!("{out_dw}\n{err_dw}");
    assert!(
        combined_dw.contains("already-consumed"),
        "expected already-consumed in {combined_dw}"
    );

    // 3. `.go` followed by `.wait` runs body once and fails on `.wait` with `already-consumed future`.
    let go_wait = "fn main() int {\n let s Str = \"go-\" + \"then-wait\"\n let f = ~{ print(s); 42 }\n f.go\n return f.wait\n}\n";
    let gw_files = emit_fileset("v04-go-wait", go_wait);
    let (ok_gw, out_gw, err_gw) = compile_and_run_files("v04-go-wait", &gw_files);
    assert!(!ok_gw, "wait after go must abort");
    let combined_gw = format!("{out_gw}\n{err_gw}");
    assert!(
        combined_gw.contains("already-consumed"),
        "expected already-consumed in {combined_gw}"
    );

    // 4. Async body reading captured Str then failing is caught cleanly by `try/catch` and returns 42.
    let fail_catch = r#"fn main() int {
  let s Str = "caught-" + "body"
  let f = ~{
    print(s)
    if s.len() > 0 { fail("async-err") }
    0
  }
  var ans = 0
  try {
    ans = f.wait
  } catch e {
    if e == "async-err" { ans = 42 }
  }
  return ans
}
"#;
    let fc_files = emit_fileset("v04-fail-catch", fail_catch);
    let (ok_fc, out_fc, err_fc) = compile_and_run_files("v04-fail-catch", &fc_files);
    assert!(ok_fc, "stderr={err_fc}");
    assert_eq!(out_fc, "caught-body\nvalue:42\n");

    // 5. Outer read after move into `~{ ... }` rejects cleanly at frontend `resolve` with `source.closure-use-after-move`.
    let uam = "fn main() int {\n let text Str = \"stays-\" + \"moved\"\n let f = ~{ print(text); 42 }\n return text.len() + f.wait\n}\n";
    let uam_ds =
        compile_language_source(uam, "main.at", &caps).expect_err("use-after-move must reject");
    assert_eq!(
        uam_ds[0].code, "source.closure-use-after-move",
        "{uam_ds:?}"
    );
}

#[derive(Debug)]
struct ObsEvent {
    kind: String,
    id: u64,
    len: usize,
    thread: u64,
}

fn verify_lifecycle_ledger(
    stderr: &str,
    expect_16byte_allocs: usize,
    expect_threads: usize,
) -> Result<(), String> {
    let mut allocs: BTreeMap<u64, usize> = BTreeMap::new();
    let mut freed: HashSet<u64> = HashSet::new();
    let mut started_threads: HashSet<u64> = HashSet::new();
    let mut joined_threads: HashSet<u64> = HashSet::new();
    let mut alloc_16_count = 0usize;

    for line in stderr.lines() {
        let Some(rest) = line.strip_prefix("obs:") else {
            continue;
        };
        let parts: Vec<&str> = rest.split(':').collect();
        match parts.as_slice() {
            ["thread_start", tid] => {
                let t: u64 = tid.parse().map_err(|_| format!("bad tid: {line}"))?;
                started_threads.insert(t);
            }
            ["thread_join", tid] => {
                let t: u64 = tid.parse().map_err(|_| format!("bad tid: {line}"))?;
                joined_threads.insert(t);
            }
            [kind @ ("alloc" | "read" | "free"), id_s, len_s, tid_s] => {
                let ev = ObsEvent {
                    kind: (*kind).to_string(),
                    id: id_s.parse().map_err(|_| format!("bad id: {line}"))?,
                    len: len_s.parse().map_err(|_| format!("bad len: {line}"))?,
                    thread: tid_s.parse().map_err(|_| format!("bad tid: {line}"))?,
                };
                let _ = ev.thread;
                match ev.kind.as_str() {
                    "alloc" => {
                        if allocs.contains_key(&ev.id) {
                            return Err(format!("duplicate alloc for id {}", ev.id));
                        }
                        allocs.insert(ev.id, ev.len);
                        if ev.len == 16 {
                            alloc_16_count += 1;
                        }
                    }
                    "read" => {
                        if !allocs.contains_key(&ev.id) {
                            return Err(format!("read before alloc for id {}", ev.id));
                        }
                        if freed.contains(&ev.id) {
                            return Err(format!("read after free for id {}", ev.id));
                        }
                    }
                    "free" => {
                        if !allocs.contains_key(&ev.id) {
                            return Err(format!("free before alloc for id {}", ev.id));
                        }
                        if !freed.insert(ev.id) {
                            return Err(format!("double free for id {}", ev.id));
                        }
                    }
                    _ => {}
                }
            }
            other => return Err(format!("unrecognized obs line: {other:?}")),
        }
    }

    if alloc_16_count != expect_16byte_allocs {
        return Err(format!(
            "expected {expect_16byte_allocs} 16-byte allocs, got {alloc_16_count}"
        ));
    }
    let unfreed: Vec<u64> = allocs
        .keys()
        .copied()
        .filter(|id| !freed.contains(id))
        .collect();
    if !unfreed.is_empty() {
        return Err(format!("leaked live instances at exit: {unfreed:?}"));
    }
    if started_threads.len() != expect_threads || started_threads != joined_threads {
        return Err(format!(
            "thread start/join mismatch: expected={expect_threads}, started={started_threads:?}, joined={joined_threads:?}"
        ));
    }
    Ok(())
}

fn instrument_runtime_for_lifecycle(rt: &str) -> String {
    let mut s = rt.to_string();
    let header = r#"
static OBS_NEXT_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
static OBS_NEXT_TID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
fn obs_worker(id: std::thread::ThreadId) -> usize {
    static WORKERS: std::sync::Mutex<Vec<std::thread::ThreadId>> = std::sync::Mutex::new(Vec::new());
    let mut workers = WORKERS.lock().unwrap();
    if let Some(i) = workers.iter().position(|&w| w == id) {
        return i + 1;
    }
    workers.push(id);
    workers.len()
}
fn obs_tid() -> u64 {
    std::thread_local! {
        static TID: u64 = OBS_NEXT_TID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
    TID.with(|t| *t)
}
"#;
    assert!(
        s.contains("#![allow(dead_code)]"),
        "missing allow(dead_code) header"
    );
    s = s.replacen(
        "#![allow(dead_code)]",
        &format!("#![allow(dead_code)]\n{header}"),
        1,
    );
    s = s.replacen(
        "pub struct A2xStr {\n    buf: Option<String>,\n}",
        "pub struct A2xStr {\n    buf: Option<String>,\n    obs_id: u64,\n}",
        1,
    );
    s = s.replacen("A2xStr { buf: None }", "A2xStr { buf: None, obs_id: 0 }", 1);
    s = s.replacen(
        ".unwrap_or(A2xStr { buf: Some(String::new()) })",
        ".unwrap_or(A2xStr { buf: Some(String::new()), obs_id: 0 })",
        1,
    );
    s = s.replacen(
        "*s.borrow_mut() = Some(A2xStr {\n            buf: Some(format!(\"IndexError: index {} out of range\", index)),\n        })",
        "*s.borrow_mut() = Some(A2xStr {\n            buf: Some(format!(\"IndexError: index {} out of range\", index)),\n            obs_id: 0,\n        })",
        1,
    );
    s = s.replacen(
        "Ok(A2xStr { buf: Some(b) })",
        "let obs_id = if cap > 0 { let id = OBS_NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed); eprintln!(\"obs:alloc:{}:{}:{}\", id, cap, obs_tid()); id } else { 0 };\n    Ok(A2xStr { buf: Some(b), obs_id })",
        1,
    );
    s = s.replacen(
        "b.push_str(l);\n    b.push_str(r);\n    Ok(A2xStr { buf: Some(b) })",
        "b.push_str(l);\n    b.push_str(r);\n    let obs_id = if cap > 0 { let id = OBS_NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed); eprintln!(\"obs:alloc:{}:{}:{}\", id, cap, obs_tid()); id } else { 0 };\n    Ok(A2xStr { buf: Some(b), obs_id })",
        1,
    );
    s = s.replacen(
        "pub fn a2x_str_free(s: &mut A2xStr) {\n    // zero-charge, zero-poll, zero-allocation release path\n    if let Some(b) = s.buf.take() {",
        "pub fn a2x_str_free(s: &mut A2xStr) {\n    // zero-charge, zero-poll, zero-allocation release path\n    if let Some(b) = s.buf.take() {\n        if s.obs_id != 0 { eprintln!(\"obs:free:{}:{}:{}\", s.obs_id, b.len(), obs_tid()); }",
        1,
    );
    s = s.replacen(
        "pub fn a2x_sched_as_str(v: &SchedValue) -> &str {\n    match v {\n        SchedValue::S(s) => s.as_str(),",
        "pub fn a2x_sched_as_str(v: &SchedValue) -> &str {\n    match v {\n        SchedValue::S(s) => { if s.obs_id != 0 { eprintln!(\"obs:read:{}:{}:{}\", s.obs_id, s.as_str().len(), obs_tid()); } s.as_str() }",
        1,
    );
    // Match the concrete worker to its join, including work registered by
    // another worker after the first drain pass. Never infer IDs by position.
    let start = "    let thread = std::thread::spawn(move || {\n        let value = f(env);";
    let join = "            let _ = handle.join();";
    assert_eq!(s.matches(start).count(), 1, "scheduler worker hook changed");
    assert_eq!(s.matches(join).count(), 1, "scheduler join hook changed");
    s = s.replacen(
        start,
        "    let thread = std::thread::spawn(move || {\n        eprintln!(\"obs:thread_start:{}\", obs_worker(std::thread::current().id()));\n        let value = f(env);",
        1,
    );
    s = s.replacen(
        join,
        "            let tid = obs_worker(handle.thread().id());\n            handle.join().expect(\"worker panic\");\n            eprintln!(\"obs:thread_join:{}\", tid);",
        1,
    );
    s
}

#[test]
fn plan1361_v05_lifecycle_rounds_0_1_2_32_four_exits_and_ledger_negatives() {
    for &rounds in &[0usize, 1, 2, 32] {
        // Run all 4 exit modes inside one program for `rounds` iterations:
        // 1) `.wait` normal, 2) read + `fail` + `catch`, 3) `.go` detach, 4) unstarted `~{}`.
        let src = format!(
            r#"fn step(i int) int {{
  let s1 Str = "01234567" + "89abcdef"
  let f1 = ~{{ print(s1); i }}
  let a = f1.wait

  let s2 Str = "01234567" + "89abcdef"
  let f2 = ~{{
    if s2.len() == 16 {{ fail("boom") }}
    0
  }}
  var b = 0
  try {{
    b = f2.wait
  }} catch e {{
    b = 1
  }}

  let s3 Str = "01234567" + "89abcdef"
  let f3 = ~{{
    if s3.len() == 16 {{ 1 }} else {{ 0 }}
  }}
  f3.go

  let s4 Str = "01234567" + "89abcdef"
  let f4 = ~{{
    print("UNSTARTED_LEAK")
    s4.len()
  }}
  return a + b
}}
fn main() int {{
  var sum = 0
  for i in 0..{rounds} {{
    sum = sum + step(i)
  }}
  return sum
}}
"#
        );

        let files = emit_fileset(&format!("v05-r{rounds}"), &src);

        // 1. Standard uninstrumented run.
        let (ok, stdout, stderr) = compile_and_run_files(&format!("v05-std-r{rounds}"), &files);
        assert!(ok, "std r={rounds} stderr={stderr}");
        assert!(
            stderr.is_empty(),
            "std r={rounds} unexpected stderr: {stderr}"
        );
        assert!(
            !stdout.contains("UNSTARTED_LEAK"),
            "unstarted async block must not execute (r={rounds}): {stdout}"
        );
        let expected_sum: usize = (0..rounds).map(|i| i + 1).sum();
        assert!(
            stdout.ends_with(&format!("value:{expected_sum}\n")),
            "std r={rounds} unexpected stdout: {stdout}"
        );

        // 2. Instrumented lifecycle observer run on the exact same `generated.rs`.
        let mut obs_files = files.clone();
        let rt = obs_files.get("a2x_runtime.rs").expect("a2x_runtime.rs");
        obs_files.insert(
            "a2x_runtime.rs".to_string(),
            instrument_runtime_for_lifecycle(rt),
        );
        let (ok_o, out_o, err_o) = compile_and_run_files(&format!("v05-obs-r{rounds}"), &obs_files);
        assert!(ok_o, "obs r={rounds} stderr={err_o}");
        assert_eq!(
            out_o, stdout,
            "observer must match uninstrumented stdout (r={rounds})"
        );

        // Expect 16-byte allocs: per round, 4 strings x (2 halves 8 bytes each + 1 16-byte concat + catch msg if any = 1 16-byte buffer per step, so 4 * rounds 16-byte buffers).
        // Threads spawned: modes 1, 2, 3 spawn (mode 4 never starts) => 3 * rounds.
        verify_lifecycle_ledger(&err_o, 4 * rounds, 3 * rounds)
            .unwrap_or_else(|e| panic!("lifecycle ledger failed for r={rounds}: {e}\n{err_o}"));

        // 3. Negative ledger controls on r=1 ledger: remove one free, double one free, move free before read.
        if rounds == 1 {
            let free_lines: Vec<usize> = err_o
                .lines()
                .enumerate()
                .filter(|(_, l)| l.starts_with("obs:free:"))
                .map(|(i, _)| i)
                .collect();
            assert!(!free_lines.is_empty());

            let lines: Vec<&str> = err_o.lines().collect();
            // Neg A: delete a free
            let mut drop_one = lines.clone();
            drop_one.remove(free_lines[0]);
            assert!(
                verify_lifecycle_ledger(&drop_one.join("\n"), 4, 3).is_err(),
                "neg1: deleting a free must be caught"
            );

            // Neg B: duplicate a free
            let mut dup_one = lines.clone();
            dup_one.insert(free_lines[0], lines[free_lines[0]]);
            assert!(
                verify_lifecycle_ledger(&dup_one.join("\n"), 4, 3).is_err(),
                "neg2: duplicating a free must be caught"
            );

            // Neg C: move free before its matching read
            let read_idx = lines
                .iter()
                .position(|l| l.starts_with("obs:read:"))
                .expect("at least one read");
            let read_id = lines[read_idx].split(':').nth(2).unwrap();
            let matching_free_idx = lines
                .iter()
                .position(|l| l.starts_with(&format!("obs:free:{read_id}:")))
                .expect("matching free");
            let mut reordered = lines.clone();
            let free_line = reordered.remove(matching_free_idx);
            reordered.insert(read_idx, free_line);
            assert!(
                verify_lifecycle_ledger(&reordered.join("\n"), 4, 3).is_err(),
                "neg3: free before read must be caught"
            );
        }
    }
}
