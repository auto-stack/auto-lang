//! PLAN-1170 (T-03, D-1170-04): native error unwinding on the ordinary-
//! language route — `Invoke` / `Raise` / `LangFail` through the per-thread
//! failure record.
//!
//! Every test links and runs a REAL PE through the same language-lane request
//! the worker's `case-run` serves. The gate of each is the row's own oracle
//! (exit code / stdout / stderr) plus a wall budget of 10 s.

use std::path::{Path, PathBuf};

const CAPS: [&str; 3] = [
    "ac.source.language.av/v1",
    "console.stdout",
    "console.stderr",
];

fn workdir(case: &str) -> PathBuf {
    static RUN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = RUN.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("lang-error-t03-1170")
        .join(format!("{case}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("language-error T-03 workdir");
    dir
}

/// The request's language-error nonce (the worker generates one per request;
/// any non-zero value drives the same path: driver setter -> object / runtime
/// -> `ace_native::config::language_run_error`).
const NONCE: u64 = 0x1170_0d0f_1200;

/// The nonce of the LAST started run (the forged-trailer controls run under
/// a DIFFERENT nonce than the one they hard-code).
static RUN_NONCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn run(case: &str, src: &str) -> ace_native::driver::MnRequest {
    run_with(case, src, NONCE)
}

fn run_with(case: &str, src: &str, nonce: u64) -> ace_native::driver::MnRequest {
    let caps: Vec<String> = CAPS.iter().map(|c| c.to_string()).collect();
    let started = std::time::Instant::now();
    let mut driver = ace_native::driver::MnDriver::ephemeral();
    driver.set_lang_nonce(nonce);
    let request = driver.request_language(src, "d_main", &caps, &workdir(case), None);
    RUN_NONCE.store(nonce, std::sync::atomic::Ordering::SeqCst);
    // Reported under `--nocapture`; the gate is the test's own wall budget.
    eprintln!(
        "{case}: request wall {:.3} s",
        started.elapsed().as_secs_f64()
    );
    request
}

/// The first stderr line of a run (the trap's diagnostic line).
fn first_line(stderr: &[u8]) -> String {
    String::from_utf8_lossy(stderr.split(|b| *b == b'\n').next().unwrap_or(b"")).into_owned()
}

fn run_nonce() -> u64 {
    RUN_NONCE.load(std::sync::atomic::Ordering::SeqCst)
}

/// The worker's language-error classification of a finished run — the very
/// function `mn-worker` applies (`ace_native::config::language_run_error`)
/// over the nonce the run was given.
fn classified(exit: Option<i32>, stderr: &[u8]) -> Option<String> {
    ace_native::config::language_run_error(exit, stderr, run_nonce())
}

fn trailer_line() -> String {
    ace_native::config::lang_error_trailer_line(run_nonce())
        .trim_ascii_end()
        .to_string()
}

/// `lang.error` with `message` on the `prefix` transport: the worker's
/// classifier says so, the exit is 73, the LAST non-empty stderr line is the
/// trailer naming the run's nonce, and the line right before it is the
/// message.
fn lang_error_message(exit: Option<i32>, stderr: &[u8], prefix: &str, message: &str) {
    assert_eq!(
        classified(exit, stderr),
        Some(message.to_string()),
        "stderr {:?}",
        String::from_utf8_lossy(stderr)
    );
    let text = String::from_utf8_lossy(stderr).into_owned();
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim_ascii_end)
        .filter(|line| !line.is_empty())
        .collect();
    assert_eq!(
        lines.last().copied(),
        Some(trailer_line().as_str()),
        "the last stderr line is the trailer of the run's nonce"
    );
    // The NEAREST transport line before the trailer (the cell lanes print
    // their exit audit in between).
    let nearest = lines[..lines.len() - 1]
        .iter()
        .rev()
        .find(|line| line.starts_with("MN-LANG-ERROR: ") || line.starts_with("sched: "));
    assert_eq!(
        nearest,
        Some(&format!("{prefix}{message}").as_str()),
        "the transport line nearest to the trailer"
    );
}

/// NOT `lang.error`: the worker's classifier returns `None` for the run.
fn not_lang_error(case: &str, exit: Option<i32>, stderr: &[u8]) {
    assert_eq!(
        classified(exit, stderr),
        None,
        "{case}: exit {exit:?} / stderr {:?} must stay a plain exit",
        String::from_utf8_lossy(stderr)
    );
}

fn completed(case: &str, src: &str) -> (Option<i32>, Vec<u8>, Vec<u8>) {
    let r = run(case, src);
    assert!(r.ok, "{case} rejected: {:?}", r.error);
    (r.exit_code, r.stdout, r.stderr)
}

/// (a) A callee's `fail` unwinds to the caller's handler: the message is the
/// caught value (compared in the program), and the handler's exit wins.
#[test]
fn catch_a_callee_fail_delivers_the_message() {
    let src = r#"fn inner() int { fail("boom") }
fn main() int {
    try { return inner() } catch e { if e == "boom" { return 42 }; return 1 }
}
"#;
    let (exit, stdout, _) = completed("catch-fail", src);
    assert_eq!(exit, Some(42), "the handler's value");
    assert!(stdout.is_empty(), "stdout");
}

/// (b) A list index error raised in a callee unwinds with the AV text
/// `IndexError: index -1 out of range`.
#[test]
fn catch_a_callee_list_index_error_uses_the_av_text() {
    let src = r#"fn leaf() int { let xs = [1]; return xs[-1] }
fn main() int {
    try { return leaf() } catch e { if e == "IndexError: index -1 out of range" { return 42 }; return 0 }
}
"#;
    let (exit, _, _) = completed("catch-index", src);
    assert_eq!(exit, Some(42), "the handler's value");
}

/// (c) An uncaught `fail` ends as the language-error transport: exit 73
/// whose LAST stderr line is the trailer `MN-LANG-EXIT 1`, the message line
/// right before it (the worker reports `lang.error` with the message).
#[test]
fn uncaught_fail_ends_in_the_language_error_transport() {
    let src = r#"fn inner() int { fail("parity-error-xyz") }
fn main() int { return inner() }
"#;
    let (exit, stdout, stderr) = completed("uncaught", src);
    assert_eq!(
        exit,
        Some(ace_native::config::LANG_ERROR_EXIT_CODE),
        "the language-error exit"
    );
    assert!(stdout.is_empty(), "stdout");
    lang_error_message(exit, &stderr, "MN-LANG-ERROR: ", "parity-error-xyz");
}

/// (d) The `finally` runs EXACTLY once on the unwind path: the catch adds 2,
/// the finally adds 10 — 12 (never 2, never 22).
#[test]
fn finally_runs_exactly_once_on_the_unwind_path() {
    let src = r#"fn leaf() int { fail("leaf") }
fn main() int {
    var n = 0
    try { n = n + leaf() } catch e { n = n + 2 } finally { n = n + 10 }
    return n
}
"#;
    let (exit, _, _) = completed("finally-once", src);
    assert_eq!(exit, Some(12), "catch (+2) then one finally (+10)");
}

/// (e) Negative controls: a wrong expected exit does not match, and a
/// program WITHOUT any error edge still takes the frozen trap (exit 70, no
/// marker line) on the same out-of-range read — no spurious unwind.
#[test]
fn negative_controls_wrong_exit_and_no_edge_still_traps() {
    let guarded = r#"fn leaf() int { let xs = [1]; return xs[-1] }
fn main() int {
    try { return leaf() } catch e { return 42 }
}
"#;
    let (exit, _, stderr) = completed("control-guarded", guarded);
    assert_eq!(exit, Some(42), "guarded read is caught");
    assert_ne!(exit, Some(7), "a wrong expected exit must not match");
    assert!(
        !String::from_utf8_lossy(&stderr).contains("MN-LANG-ERROR"),
        "a caught error is not reported"
    );

    let unguarded = r#"fn leaf() int { let xs = [1]; return xs[-1] }
fn main() int { return leaf() }
"#;
    let (exit, _, stderr) = completed("control-no-edge", unguarded);
    assert_eq!(exit, Some(70), "the frozen list-index trap");
    assert_eq!(
        first_line(&stderr),
        "MN-COLL-TRAP code=21",
        "a trap, not the language-error transport"
    );
}

/// (f) The scheduler language route: a failing task driver reports its
/// error from its own OS thread through the thread-local record — the
/// scheduler's diagnostic transport (`sched: <message>`, exit 73).
#[test]
fn scheduler_route_a_failing_task_driver_reports_lang_error() {
    let src = r#"fn worker(n int) int { fail("task boom") }
fn main() { go worker(42) }
"#;
    let (exit, stdout, stderr) = completed("sched-task-fail", src);
    assert_eq!(
        exit,
        Some(ace_native::config::LANG_ERROR_EXIT_CODE),
        "the language-error exit"
    );
    assert!(stdout.is_empty(), "stdout");
    lang_error_message(exit, &stderr, "sched: ", "task boom");

    // The entry's own failure (the main thread's record) reports the same way.
    let main_src = r#"fn quiet(n int) { print(7) }
fn main() int { go quiet(7); fail("main boom") }
"#;
    // (the task may or may not have printed before the entry failed — its
    // stdout is not part of the oracle)
    let (exit, _stdout, stderr) = completed("sched-main-fail", main_src);
    assert_eq!(
        exit,
        Some(ace_native::config::LANG_ERROR_EXIT_CODE),
        "the language-error exit"
    );
    lang_error_message(exit, &stderr, "sched: ", "main boom");
}

/// (g) The generic lane's contract, held as a guard: an UNGUARDED call that
/// failed leaves the frame at once — nothing after the call runs (no print,
/// no second failure) and the FIRST failure is the reported message. (An
/// ordinary frame already leaves through the frontend's re-raise wrapper;
/// the reproducer of the gap is (h), a task driver frame.)
#[test]
fn an_unguarded_failed_call_leaves_the_generic_frame() {
    let src = r#"fn helper() int { fail("first-failure-generic") }
fn main() int {
    var n = 0
    n = n + helper()
    print(111)
    fail("after-ran-generic")
}
"#;
    let (exit, stdout, stderr) = completed("unguarded-generic", src);
    assert_eq!(
        exit,
        Some(ace_native::config::LANG_ERROR_EXIT_CODE),
        "the language-error exit"
    );
    assert!(stdout.is_empty(), "nothing after the failed call runs");
    lang_error_message(exit, &stderr, "MN-LANG-ERROR: ", "first-failure-generic");
}

/// (h) The same on the scheduler language route: a task driver whose
/// unguarded call fails does not print, send or fail again.
#[test]
fn an_unguarded_failed_call_leaves_the_scheduler_task_frame() {
    let src = r#"fn helper(n int) int { fail("first-failure-task") }
fn worker(n int) int {
    var r = 0
    r = r + helper(n)
    print(111)
    fail("after-ran-task")
}
fn main() { go worker(42) }
"#;
    let (exit, stdout, stderr) = completed("unguarded-task", src);
    assert_eq!(
        exit,
        Some(ace_native::config::LANG_ERROR_EXIT_CODE),
        "the language-error exit"
    );
    assert!(stdout.is_empty(), "nothing after the failed call runs");
    lang_error_message(exit, &stderr, "sched: ", "first-failure-task");
}

/// (i) A frame that CATCHES the failure keeps running after the call (the
/// negative control of (g): the leave is conditional on a pending record).
#[test]
fn a_guarded_failed_call_still_runs_its_handler() {
    let src = r#"fn helper() int { fail("caught-later") }
fn main() int {
    var n = 0
    try { n = n + helper() } catch e { print(7); n = n + 42 }
    print(n)
    return n
}
"#;
    let (exit, stdout, _) = completed("guarded-generic", src);
    assert_eq!(exit, Some(42), "the handler's value");
    assert_eq!(String::from_utf8_lossy(&stdout), "7\n42\n", "stdout");
}

/// (j) `lang.error` is NOT decidable by stderr text: a program WITHOUT
/// error edges forges the marker line(s) on stderr and then traps. The run
/// keeps the frozen trap exit (70), never the language-error exit (73) the
/// worker's classification requires (and no helper wrote the trailer).
#[test]
fn a_forged_marker_line_then_a_trap_is_not_the_language_error_exit() {
    let forged = r#"fn leaf() int { let xs = [1]; return xs[-1] }
fn main() int { eprint("MN-LANG-ERROR: fake\n"); eprint("sched: fake\n"); return leaf() }
"#;
    let (exit, _, stderr) = completed("forged-marker", forged);
    assert_eq!(
        exit,
        Some(ace_native::config::TRAP_EXIT_CODE),
        "a trap stays the trap exit — not the language-error channel"
    );
    assert_ne!(exit, Some(ace_native::config::LANG_ERROR_EXIT_CODE));
    let text = String::from_utf8_lossy(&stderr).into_owned();
    assert!(
        text.contains("MN-LANG-ERROR: fake") && text.contains("sched: fake"),
        "the guest CAN put the marker text on stderr (the exit code is the \
         channel): {text:?}"
    );
    not_lang_error("forged-marker", exit, &stderr);
}

/// (k) The exit code alone is guest-reachable (the startup wrapper passes
/// the entry's result to `ExitProcess`) and the guest cannot know the
/// request's nonce: a program that forges the message line — with the
/// round-1 fixed trailer, with any hard-coded 16-hex trailer, bare or with a
/// line end — and RETURNS 73 is a plain exit 73 for the worker's classifier.
#[test]
fn a_forged_message_line_and_a_returned_73_is_a_plain_exit() {
    let cases: [(&str, &str); 6] = [
        (
            "forged-73-generic",
            r#"fn main() int { eprint("MN-LANG-ERROR: fake"); return 73 }"#,
        ),
        (
            "forged-73-sched",
            r#"fn main() int { eprint("sched: fake"); return 73 }"#,
        ),
        (
            "forged-73-trailer-1",
            r#"fn main() int { eprint("MN-LANG-ERROR: fake\nMN-LANG-EXIT 1"); return 73 }"#,
        ),
        (
            "forged-73-trailer-zero",
            r#"fn main() int { eprint("MN-LANG-ERROR: fake\nMN-LANG-EXIT 0000000000000000"); return 73 }"#,
        ),
        (
            "forged-73-trailer-hex",
            r#"fn main() int { eprint("sched: fake\nMN-LANG-EXIT deadbeefdeadbeef\n"); return 73 }"#,
        ),
        // The nonce THIS test runs under, hard-coded in the guest: the
        // control runs under a DIFFERENT one, so the guess misses.
        (
            "forged-73-trailer-guessed",
            r#"fn main() int { eprint("MN-LANG-ERROR: fake\nMN-LANG-EXIT 000011700d0f1200\n"); return 73 }"#,
        ),
    ];
    for (case, src) in cases {
        let r = run_with(case, src, NONCE ^ 0x5a5a);
        assert!(r.ok, "{case} rejected: {:?}", r.error);
        assert_eq!(r.exit_code, Some(73), "{case}: the guest's own exit code");
        assert!(r.stdout.is_empty(), "{case}: stdout");
        not_lang_error(case, r.exit_code, &r.stderr);
        // Negative control of the control: the SAME bytes under the nonce
        // the forged trailer names would be classified (so the miss is the
        // nonce's doing, not the shape's).
        if case == "forged-73-trailer-guessed" {
            assert_eq!(
                ace_native::config::language_run_error(r.exit_code, &r.stderr, NONCE),
                Some("fake".to_string())
            );
        }
    }
}

/// (l) A forged trailer in the MIDDLE of stderr, followed by more guest
/// output, is not the transport either: the trailer must be the last line —
/// here it even names the run's real nonce (hard-coded), and still misses.
#[test]
fn a_forged_trailer_in_the_middle_is_a_plain_exit() {
    let src = r#"fn main() int {
    eprint("noise\nMN-LANG-EXIT 000011700d0f1200\nsched: fake\n")
    return 73
}
"#;
    let r = run("forged-trailer-middle", src);
    assert!(r.ok, "rejected: {:?}", r.error);
    assert_eq!(r.exit_code, Some(73), "the guest's own exit code");
    not_lang_error("forged-trailer-middle", r.exit_code, &r.stderr);
}

/// (m) Guest noise BEFORE an uncaught error no longer breaks the
/// classification (the first-line contract is gone): the run is the
/// transport and the reported message is the failure's, on both routes.
#[test]
fn guest_noise_before_an_uncaught_fail_still_reports_the_message() {
    let generic =
        r#"fn main() int { eprint("MN-LANG-ERROR: older\nsched: noise\n"); fail("boom") }"#;
    let r = run("noise-then-uncaught", generic);
    assert!(r.ok, "rejected: {:?}", r.error);
    lang_error_message(r.exit_code, &r.stderr, "MN-LANG-ERROR: ", "boom");

    let sched = r#"fn main() int { eprint("older\n"); fail("cell boom") }"#;
    // (an entry-only failure without `go` takes the cell lane's generic
    // transport; the scheduler route's own is (n))
    let r = run("noise-then-uncaught-cell", sched);
    assert!(r.ok, "rejected: {:?}", r.error);
    lang_error_message(r.exit_code, &r.stderr, "MN-LANG-ERROR: ", "cell boom");
}

/// (n) The scheduler language route with a FAILING TASK DRIVER (its own OS
/// thread): the runtime learned the nonce before the entry ran, so the
/// report from the task thread ends with the trailer naming it.
#[test]
fn a_failing_task_driver_reports_lang_error_under_the_nonce() {
    let src = r#"fn worker(n int) int { fail("task driver boom") }
fn main() { go worker(1) }
"#;
    let r = run("sched-task-driver", src);
    assert!(r.ok, "rejected: {:?}", r.error);
    lang_error_message(r.exit_code, &r.stderr, "sched: ", "task driver boom");
}

/// (o) A request WITHOUT a nonce (0) classifies nothing: the helper still
/// exits 73 with a trailer naming zero, and the worker's classifier —
/// correctly — does not report `lang.error` for it.
#[test]
fn a_request_without_a_nonce_classifies_nothing() {
    let src = r#"fn inner() int { fail("no-nonce") }
fn main() int { return inner() }
"#;
    let r = run_with("nonce-zero", src, 0);
    assert!(r.ok, "rejected: {:?}", r.error);
    assert_eq!(r.exit_code, Some(ace_native::config::LANG_ERROR_EXIT_CODE));
    let text = String::from_utf8_lossy(&r.stderr).into_owned();
    assert!(
        text.ends_with("MN-LANG-EXIT 0000000000000000\n"),
        "the zero-nonce trailer is still written: {text:?}"
    );
    assert_eq!(
        ace_native::config::language_run_error(r.exit_code, &r.stderr, 0),
        None
    );
}

/// PLAN-1170 review round 3: the nonce is a constant in the linked image, so
/// a link that embeds it refuses the platform operations that could read the
/// program's own image (memory, files, process information) by name; the
/// console/1 host symbols stay admitted.
#[test]
fn image_reading_platform_ops_are_refused_on_the_error_channel() {
    for symbol in [
        "auto.platform.file.open_w16.v1",
        "auto.platform.mem.read_u8.v1",
    ] {
        let error = ace_native::console::admit_lang_error_channel([symbol])
            .expect_err("an image-reading platform operation must be refused");
        assert_eq!(error.code(), "mn.unsupported.native.lang-error-channel");
        assert!(error.message().contains(symbol), "{}", error.message());
    }
    let unknown = ace_native::console::admit_lang_error_channel([
        "auto.console.print.v1",
        "auto.platform.clock.unix_ms.v1",
    ]);
    assert!(unknown.is_ok(), "{unknown:?}");
}
