//! PLAN-1150 V-06: host values are released when the run ends.
//!
//! Records from `shell_query` and texts from `system()` are detached
//! Rust-owned values with no arena hook, so the arena ledger says nothing
//! about them. The proof that a run does not leak them is a before/after
//! comparison of live allocations around a run that holds many of them —
//! which needs a counting allocator, so this is its own test target.
//!
//! What bounds them while the run is alive is the executor's live-slot
//! budget, pinned on the lane (`v06_host_values_are_bounded_by_the_live_slot_budget`).

use ace_av::console_host::ConsoleCapture;
use ace_av_core::abc::encode_abc;
use ace_av_core::abc_verify::{verify_abc_bytes, LoadedModule};
use ace_av_core::av::{execute_sched, CancelFlag, ExecLimits};
use ace_av_core::contract::ExecOutcome;
use ace_av_core::host::HostError;
use ace_av_core::shell_host::{ShellHostProvider, ShellRun};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::{Arc, Mutex};

struct CountAllocator;

thread_local! {
    static TRACK: Cell<bool> = const { Cell::new(false) };
    static LIVE: Cell<usize> = const { Cell::new(0) };
    static PEAK: Cell<usize> = const { Cell::new(0) };
    static HEALTHY: Cell<bool> = const { Cell::new(true) };
}

fn allocated(size: usize) {
    let _ = TRACK.try_with(|track| {
        if track.get() {
            LIVE.with(|n| {
                let live = n.get() + size;
                n.set(live);
                PEAK.with(|p| p.set(p.get().max(live)));
            });
        }
    });
}

fn freed(size: usize) {
    let _ = TRACK.try_with(|track| {
        if track.get() {
            LIVE.with(|n| {
                if size > n.get() {
                    HEALTHY.with(|h| h.set(false));
                }
                n.set(n.get().saturating_sub(size));
            });
        }
    });
}

unsafe impl GlobalAlloc for CountAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        allocated(layout.size());
        System.alloc(layout)
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        allocated(layout.size());
        System.alloc_zeroed(layout)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        freed(layout.size());
        System.dealloc(ptr, layout)
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        allocated(size);
        freed(layout.size());
        System.realloc(ptr, layout, size)
    }
}

#[global_allocator]
static ALLOCATOR: CountAllocator = CountAllocator;

/// A host whose answers are big enough to see: 3,000 records per query,
/// 100 KiB of text per capture.
struct BigHost;

impl ShellHostProvider for BigHost {
    fn run(&mut self, cmd: &str) -> Result<ShellRun, HostError> {
        let stdout: Vec<u8> = match cmd {
            "records" => {
                let record = format!("{{\"name\":\"a.txt\",\"pad\":\"{}\"}}", "p".repeat(64));
                format!("[{}]", vec![record.as_str(); 3_000].join(",")).into_bytes()
            }
            "text" => vec![b'x'; 100 * 1024],
            other => format!("{other}-out\n").into_bytes(),
        };
        Ok(ShellRun {
            status: 0,
            stdout,
            stderr: Vec::new(),
        })
    }

    fn last_status(&mut self) -> i32 {
        0
    }

    fn export(&mut self, _key: &str, _value: &str) -> Result<(), HostError> {
        Ok(())
    }
}

const SOURCE: &str = r#"let a = shell_query("records")
let b = shell_query("records")
let c = shell_query("records")
let t = system("text")
let u = system("text")
print("done")"#;

fn compile(source: &str) -> LoadedModule {
    let caps = vec!["shell.host/1".to_string()];
    let path = "plan1150_release.at";
    let checked =
        ace_core::source::adapter::compile_language_source_with(source, path, &caps, |program| {
            ace_source_query::instances::instantiate_auto_program(program, path, &caps)
        })
        .expect("compile");
    let mir =
        ace_lowering::lower_checked_auto_language(&checked.checked, "d_main", 0).expect("lower");
    ace_av_core::verify_mir(&mir).expect("verify");
    let abc = encode_abc(&mir).expect("encode");
    verify_abc_bytes(&abc.to_flat(), &mir.owner).expect("admit")
}

/// One run of the script with a fresh console capture.
fn one_run(loaded: &LoadedModule, host: &Arc<Mutex<dyn ShellHostProvider>>) -> ExecOutcome {
    let mut capture = ConsoleCapture::default();
    let (outcome, _) = ace_av_core::shell_host::with_host(Some(host.clone()), || {
        execute_sched(
            loaded,
            &ExecLimits::default(),
            &CancelFlag::new(false),
            &mut capture,
        )
    });
    outcome
}

/// The peak of live bytes while the run went on, and what is still live
/// after it (the window starts from zero).
fn measure(loaded: &LoadedModule, host: &Arc<Mutex<dyn ShellHostProvider>>) -> (usize, usize) {
    struct Guard;
    impl Drop for Guard {
        fn drop(&mut self) {
            TRACK.with(|t| t.set(false));
        }
    }
    LIVE.with(|n| n.set(0));
    PEAK.with(|n| n.set(0));
    HEALTHY.with(|h| h.set(true));
    TRACK.with(|t| t.set(true));
    let guard = Guard;
    let outcome = one_run(loaded, host);
    drop(guard);
    assert!(
        matches!(outcome, ExecOutcome::Success { .. }),
        "the run succeeds: {outcome:?}"
    );
    assert!(
        HEALTHY.with(Cell::get),
        "the window freed bytes it did not allocate"
    );
    (PEAK.with(Cell::get), LIVE.with(Cell::get))
}

/// A run that holds about a megabyte of host records and a fifth of a
/// megabyte of host text ends with none of it left alive.
#[test]
fn host_values_are_released_when_the_run_ends() {
    let loaded = compile(SOURCE);
    let host: Arc<Mutex<dyn ShellHostProvider>> = Arc::new(Mutex::new(BigHost));
    // The first run may leave executor state behind (thread-locals, caches);
    // it is not what is measured.
    one_run(&loaded, &host);

    for round in 0..3 {
        let (peak, after) = measure(&loaded, &host);
        assert!(
            peak >= 1024 * 1024,
            "round {round}: the run held its host values (peak {peak})"
        );
        assert!(
            after <= 64 * 1024,
            "round {round}: {after} live bytes remain after the run (peak was {peak})"
        );
    }
}
