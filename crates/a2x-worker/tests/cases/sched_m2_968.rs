//! PLAN-968 (M2-A): the scheduler surface on the a2r lane — task actor
//! sources through the Rust emit (`std` threads + bounded channels, the
//! same observable semantics as the AV lane) with byte-exact stdout
//! oracles. The generated wrapper appends `value:<exit>` after the drain.

use ace_a2x_rust::RustTargetProvider;
use ace_a2x_store::A2xSession;
use ace_core::source::SourceProfile;

fn run_a2x_sched_rust(name: &str, src: &str) -> String {
    // per-case store: the corpus declares the same synthesized driver names
    // (`__task_Echo`) with different bodies across cases — the fragment
    // store keys by decl identity, so each case owns its namespace.
    let store = std::env::temp_dir().join(format!("a2x-968-r-store-{name}-{}", std::process::id()));
    let dir = std::env::temp_dir().join(format!("a2x-968-r-out-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut s = A2xSession::open(
        &store,
        "a2r-968",
        "probe",
        128 * 1024 * 1024,
        RustTargetProvider::v1(),
    )
    .expect("open Rust session");
    let asm = s
        .cold_assemble_profile(src, SourceProfile::Scheduler, &[], "main", false)
        .unwrap_or_else(|e| panic!("Rust assembly failed for {name}: {e:?}"));
    for (path, content) in &asm.files {
        let p = dir.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, content).unwrap();
    }
    std::fs::write(dir.join("manifest.json"), &asm.manifest).unwrap();
    let exe = dir.join("out.exe");
    let mut compiler =
        std::process::Command::new(std::env::var("RUSTC").unwrap_or_else(|_| "rustc".to_string()));
    compiler
        .args(["--edition", "2021", "-O", "-o"])
        .arg(&exe)
        .arg("main.rs")
        .current_dir(&dir);
    let out = ace_core::link::run_contained_output(&mut compiler).expect("spawn rustc");
    assert!(
        out.status.success(),
        "rustc failed for {name}:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let run = std::process::Command::new(&exe)
        .current_dir(&dir)
        .output()
        .expect("run exe");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&store);
    String::from_utf8_lossy(&run.stdout).to_string()
}

const CASES: &[(&str, &str, &str)] = &[
    (
        "message_handler",
        include_str!(
            "../../../../crates/auto-lang/test/cases/ace-m2/scheduler/src/message_handler.at"
        ),
        "got one\nvalue:0\n",
    ),
    (
        "spawn_with_state",
        include_str!(
            "../../../../crates/auto-lang/test/cases/ace-m2/scheduler/src/spawn_with_state.at"
        ),
        "mycounter: 15
value:0
",
    ),
    (
        "mailbox_fifo",
        include_str!(
            "../../../../crates/auto-lang/test/cases/ace-m2/scheduler/src/mailbox_fifo.at"
        ),
        "got two\ngot one\nvalue:0\n",
    ),
    (
        "ask_reply",
        include_str!(
            "../../../../crates/auto-lang/test/cases/ace-m2/scheduler/src/ask_reply.at"
        ),
        "reply:\n42\nvalue:0\n",
    ),
    (
        "go_join",
        include_str!(
            "../../../../crates/auto-lang/test/cases/ace-m2/scheduler/src/go_join.at"
        ),
        "go:\n7\nvalue:0\n",
    ),
    (
        "backpressure",
        include_str!(
            "../../../../crates/auto-lang/test/cases/ace-m2/scheduler/src/backpressure.at"
        ),
        "1\n2\n3\nvalue:0\n",
    ),
    (
        "stop_hook",
        include_str!(
            "../../../../crates/auto-lang/test/cases/ace-m2/scheduler/src/stop_hook.at"
        ),
        "one\nstopped\nvalue:0\n",
    ),
];

#[test]
fn sched_968_a2r_rust_emit() {
    if !tools_available() {
        eprintln!("infra-blocked: rustc unavailable — skipped");
        return;
    }
    for &(name, src, want) in CASES {
        let got = run_a2x_sched_rust(name, src);
        assert_eq!(got, want, "a2r scheduler case {name} stdout mismatch");
    }
}

/// PLAN-1067 T-06: the two scheduler corpus legs the original case list did
/// not cover — the real-timer program (byte-exact with the AV/native stdout
/// plus this lane's `value:<exit>` trailer) and the closed-task delivery,
/// which must be the SAME named language error the other two lanes report
/// (this lane used to return a silent success — three-end divergence).
#[test]
fn sched_1067_a2r_timer_and_closed_task() {
    if !tools_available() {
        eprintln!("infra-blocked: rustc unavailable — skipped");
        return;
    }
    // 1) The real-timer program: same stdout as AV/native, plus this lane's
    //    `value:<exit>` trailer.
    let timer = include_str!(
        "../../../../crates/auto-lang/test/cases/ace-m2/scheduler/src/virtual_timer.at"
    );
    let (exit, stdout, stderr) = run_a2x_sched_rust_probe("virtual_timer", timer);
    assert_eq!(exit, Some(0), "virtual_timer exit drift: {stderr:?}");
    assert_eq!(
        stdout, "main\nlater\nvalue:0\n",
        "virtual_timer stdout drift"
    );
    assert_eq!(stderr, "", "virtual_timer stderr noise");

    // 2) Closed-task delivery: the named language error, never a silent
    //    success (the divergence this plan found and closed).
    let closed = include_str!(
        "../../../../crates/auto-lang/test/cases/ace-m2/scheduler/src/neg_send_after_stop.at"
    );
    let (exit, stdout, stderr) = run_a2x_sched_rust_probe("neg_send_after_stop", closed);
    assert_eq!(exit, Some(70), "closed-task delivery must be the trap exit");
    assert_eq!(stdout, "", "no value may be produced");
    assert_eq!(stderr, "sched: send on a closed task\n", "named error text");
}

fn run_a2x_sched_rust_probe(name: &str, src: &str) -> (Option<i32>, String, String) {
    let store = std::env::temp_dir().join(format!("a2x-968-p-store-{name}-{}", std::process::id()));
    let dir = std::env::temp_dir().join(format!("a2x-968-p-out-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut s = A2xSession::open(
        &store,
        "a2r-968",
        "probe",
        128 * 1024 * 1024,
        RustTargetProvider::v1(),
    )
    .expect("open Rust session");
    let asm = s
        .cold_assemble_profile(src, SourceProfile::Scheduler, &[], "main", false)
        .unwrap_or_else(|e| panic!("Rust assembly failed for {name}: {e:?}"));
    for (path, content) in &asm.files {
        let p = dir.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, content).unwrap();
    }
    std::fs::write(dir.join("manifest.json"), &asm.manifest).unwrap();
    let exe = dir.join("out.exe");
    let mut compiler =
        std::process::Command::new(std::env::var("RUSTC").unwrap_or_else(|_| "rustc".to_string()));
    compiler
        .args(["--edition", "2021", "-O", "-o"])
        .arg(&exe)
        .arg("main.rs")
        .current_dir(&dir);
    let out = ace_core::link::run_contained_output(&mut compiler).expect("spawn rustc");
    assert!(
        out.status.success(),
        "rustc failed for {name}:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let run = std::process::Command::new(&exe)
        .current_dir(&dir)
        .output()
        .expect("run exe");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&store);
    (
        run.status.code(),
        String::from_utf8_lossy(&run.stdout).to_string(),
        String::from_utf8_lossy(&run.stderr).to_string(),
    )
}

fn tools_available() -> bool {
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".to_string());
    std::process::Command::new(rustc)
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
}

/// PLAN-1067 review R-1067-3/R-1067-4 (parity repair): capacity 0 and a
/// consumed future are NAMED outcomes on the a2r lane too — never a silent
/// clamp to 1 (capacity) and never a silent zero value (await).
#[test]
fn sched_1067_a2r_capacity_and_consumed_future_are_named() {
    if !tools_available() {
        eprintln!("infra-blocked: rustc unavailable — skipped");
        return;
    }
    let zero_cap = r#"
task Z {
    on { n int -> {
        print(n)
    } }
}
fn main() {
    let h = Task.spawn("Z", 0)
    h.send(1)
    print(99)
}
"#;
    let (exit, stdout, stderr) = run_a2x_sched_rust_probe("a2r-zero-cap", zero_cap);
    assert_eq!(
        exit,
        Some(70),
        "capacity 0 must be refused by name: {stderr:?}"
    );
    assert_eq!(stdout, "", "no value may be produced");
    assert_eq!(
        stderr, "sched: task mailbox capacity must be at least 1\n",
        "named capacity message"
    );

    let double_await = r#"
task L {
    on {
        n int -> {
            reply(1)
        }
    }
}
fn main() {
    let h = Task.spawn("L", 4)
    let p = h.ask(9)
    let a = p.wait
    print(a)
    let b = p.wait
    print(b)
}
"#;
    let (exit, stdout, stderr) = run_a2x_sched_rust_probe("a2r-double-await", double_await);
    assert_eq!(exit, Some(70), "consumed future must be named: {stderr:?}");
    assert_eq!(stdout, "1\n", "the second await must not yield a value");
    assert_eq!(
        stderr, "sched: await on an already-consumed future\n",
        "named already-consumed message"
    );
}
