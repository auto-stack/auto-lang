//! PLAN-1007 T-C01 (C01-AV): event jobs on the AV scheduler. A foreign
//! event callable starts a job and returns at once; the provider completes
//! the port from ANOTHER thread; the calling chain parks at `await` and
//! resumes on the executor's own thread.
//!
//! Executor-level only: the scheduler source is compiled with an ordinary
//! `ask` and the ask instruction is then replaced by the event
//! `ForeignCall` before verification, so these cases need no source-level
//! typing of event results (that lands with the bindgen form).
use ace_av::console_host::ConsoleCapture;
use ace_av_core::av::{execute_console_foreign, CancelFlag, ExecLimits};
use ace_av_core::contract::ExecOutcome;
use ace_av_core::foreign_exec::{ForeignCallable, ForeignStub, ForeignStubTable};
use ace_av_core::mir::{MirInstr, MirModule};
use ace_av_core::{encode_abc, verify_mir};
use ace_core::source::compile_scheduler_source;
use ace_foreign_contract::manual::{
    HostAuthority, ManualDecl, ManualManifest, SourceDecl, MANUAL_SCHEMA_V2,
};
use ace_foreign_contract::resource::{ResKind, ResOut, ResourceForm, ResourceSig};
use ace_foreign_contract::{
    Completion, CompletionDisposition, FactsSource, FnFact, FnForm, InterfaceFacts, LaneKind,
    FACTS_FORMAT,
};
use ace_foreign_contract::{PortEvent, PortValue};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const SYMBOL: &str = "p1007_fetch_v1";
/// The non-event control function of the same provider.
const PLAIN_SYMBOL: &str = "p1007_plain_v1";
/// The unit job of the same provider (`ret=unit`).
const UNIT_SYMBOL: &str = "p1007_start_v1";

/// Scheduler source that calls the event function the way a user does.
const SOURCE_ONE: &str = "task W {\n on {\n n int -> {\n reply(n + 1)\n }\n }\n}\nfn main() {\n let f = p1007_fetch(1001)\n let v = f.wait\n print(v)\n}\n";

/// Compiles scheduler source against the admitted provider: the combined
/// entry (task/surface.wait plus a foreign provider).
fn compile_event(src: &str, table: &ForeignStubTable) -> Result<ace_av_core::LoadedModule, String> {
    let m = manifest();
    let admitted = m.clone().admit(&authority(&m)).expect("admits");
    let caps = [
        ace_foreign_contract::manual::SOURCE_CAP.to_string(),
        ace_foreign_contract::resource::RESOURCE_CAP.to_string(),
    ];
    let compiled = ace_core::source::adapter::compile_scheduler_source_with_foreign(
        src, "probe.at", &caps, &admitted,
    )
    .map_err(|ds| {
        ds.iter()
            .map(|d| d.render("probe.at", src))
            .collect::<Vec<_>>()
            .join("\n")
    })?;
    let mir = ace_lowering::lower_checked_closures(&compiled.checked, "d_main", 0)
        .map_err(|e| format!("lower: {e:?}"))?;
    verify_mir(&mir).map_err(|e| format!("mir: {e:?}"))?;
    let flat = encode_abc(&mir)
        .map_err(|e| format!("encode: {e:?}"))?
        .to_flat();
    let decoded = ace_av_core::decode_abc(&flat).map_err(|e| format!("decode: {e:?}"))?;
    // A module with foreign calls is admitted against the bound provider.
    ace_av_core::abc_verify::verify_abc_foreign(decoded, &mir.owner, table)
        .map_err(|e| format!("admit: {e}"))
}

const TASK: &str = "task Q {\n on {\n n int -> {\n reply(n + 1)\n }\n }\n}\n";

/// `ask` message 1001 = one event job whose result is printed.
const ONE: &str = "
fn main() {
 let h = Task.spawn(\"Q\", 16)
 let f = h.ask(1001)
 let v = f.wait
 print(v)
}
";

fn manifest() -> ManualManifest {
    ManualManifest {
        schema: MANUAL_SCHEMA_V2.into(),
        review_id: "p1007-event/1".into(),
        provider: "p1007_event".into(),
        header_digest: "a".repeat(64),
        physical_table_digest: "b".repeat(64),
        target: ace_foreign_contract::plan::TARGET.into(),
        profile: ace_foreign_contract::plan::PROFILE.into(),
        callconv: "windows-x64".into(),
        direction: "source-import".into(),
        facts: InterfaceFacts {
            format: FACTS_FORMAT.into(),
            logical: "rust/p1007_event".into(),
            content_version: "c".repeat(16),
            source: FactsSource::Typed {
                id: "p1007-event/1".into(),
            },
            functions: vec![
                FnFact {
                    completion: Some(Completion::Event),
                    symbol: SYMBOL.into(),
                    form: FnForm::Pure {
                        params: vec![LaneKind::I32],
                        ret: LaneKind::I32,
                    },
                    error_model: None,
                    semantic_ref: None,
                    resource: Some(ResourceSig {
                        format: ace_foreign_contract::resource::RESOURCE_SIG_FORMAT.into(),
                        params: vec![ResKind::I32],
                        form: ResourceForm::Pure { ret: ResOut::I32 },
                        atomic: false,
                        noescape: true,
                        typed_peer: false,
                        wide_scalars: false,
                        owned_bytes: false,
                        repr_c: false,
                        typed_handles: false,
                        structured_error: None,
                        general_callbacks: false,
                        typed_slices: false,
                        async_completion: false,
                    }),
                },
                // A unit job: same start shape, the awaited value is unit.
                // The resource `ret` stays the START status lane.
                FnFact {
                    completion: Some(Completion::EventUnit),
                    symbol: UNIT_SYMBOL.into(),
                    form: FnForm::Pure {
                        params: vec![LaneKind::I32],
                        ret: LaneKind::I32,
                    },
                    error_model: None,
                    semantic_ref: None,
                    resource: Some(ResourceSig {
                        format: ace_foreign_contract::resource::RESOURCE_SIG_FORMAT.into(),
                        params: vec![ResKind::I32],
                        form: ResourceForm::Pure { ret: ResOut::I32 },
                        atomic: false,
                        noescape: true,
                        typed_peer: false,
                        wide_scalars: false,
                        owned_bytes: false,
                        repr_c: false,
                        typed_handles: false,
                        structured_error: None,
                        general_callbacks: false,
                        typed_slices: false,
                        async_completion: false,
                    }),
                },
                // The control: same shape, an ordinary synchronous i32.
                FnFact {
                    completion: None,
                    symbol: PLAIN_SYMBOL.into(),
                    form: FnForm::Pure {
                        params: vec![LaneKind::I32],
                        ret: LaneKind::I32,
                    },
                    error_model: None,
                    semantic_ref: None,
                    resource: Some(ResourceSig {
                        format: ace_foreign_contract::resource::RESOURCE_SIG_FORMAT.into(),
                        params: vec![ResKind::I32],
                        form: ResourceForm::Pure { ret: ResOut::I32 },
                        atomic: false,
                        noescape: true,
                        typed_peer: false,
                        wide_scalars: false,
                        owned_bytes: false,
                        repr_c: false,
                        typed_handles: false,
                        structured_error: None,
                        general_callbacks: false,
                        typed_slices: false,
                        async_completion: false,
                    }),
                },
            ],
            effects: vec!["checked".into()],
            capabilities: vec![
                ace_foreign_contract::manual::SOURCE_CAP.into(),
                ace_foreign_contract::resource::RESOURCE_CAP.into(),
            ],
        },
        declarations: vec![
            ManualDecl {
                context_symbol: None,
                source_name: "p1007_fetch".into(),
                symbol: SYMBOL.into(),
            },
            ManualDecl {
                context_symbol: None,
                source_name: "p1007_start".into(),
                symbol: UNIT_SYMBOL.into(),
            },
            ManualDecl {
                context_symbol: None,
                source_name: "p1007_plain".into(),
                symbol: PLAIN_SYMBOL.into(),
            },
        ],
    }
}

fn authority(m: &ManualManifest) -> HostAuthority {
    HostAuthority {
        review_id: m.review_id.clone(),
        contract_digest: m.contract_digest().unwrap(),
        provider: m.provider.clone(),
        provider_digest: "d".repeat(64),
        header_digest: m.header_digest.clone(),
        physical_table_digest: m.physical_table_digest.clone(),
        target: m.target.clone(),
        capabilities: m.facts.capabilities.iter().cloned().collect(),
        available_symbols: m.facts.functions.iter().map(|f| f.symbol.clone()).collect(),
        binding_generation: 1,
    }
}

/// Every event job ONE run's provider was asked to start: (port, args).
/// The cases run in parallel, so the log is per run: `fresh_table` puts it
/// on the calling thread, `execute` copies it onto the provider thread.
struct StartLog {
    entries: Mutex<Vec<(u64, Vec<i32>)>>,
}

thread_local! {
    static LOG: std::cell::RefCell<Option<Arc<StartLog>>> = const { std::cell::RefCell::new(None) };
}

fn with_log<T>(f: impl FnOnce(&StartLog) -> T) -> T {
    LOG.with(|slot| {
        f(slot
            .borrow()
            .as_ref()
            .expect("no run on this thread: call fresh_table first"))
    })
}

/// The provider's start function. Message 2001 is refused with -7 and
/// message 3001 fails to start (status 1, what the generated shim reports
/// for a panic); the job never starts in either case.
unsafe extern "C" fn start_fetch(_ctx: i64, port: u64, args: *const i32, argc: u8) -> i32 {
    let args: Vec<i32> = (0..argc).map(|i| *args.add(i as usize)).collect();
    with_log(|log| {
        log.entries
            .lock()
            .expect("started")
            .push((port, args.clone()))
    });
    match args.first() {
        Some(2001) => -7,
        Some(3001) => 1,
        _ => 0,
    }
}

fn fresh_table() -> (ForeignStubTable, SourceDecl) {
    LOG.with_borrow_mut(|slot| {
        *slot = Some(Arc::new(StartLog {
            entries: Mutex::new(Vec::new()),
        }))
    });
    let m = manifest();
    let admitted = m.clone().admit(&authority(&m)).expect("admits");
    let decl = admitted
        .source_declarations_ref()
        .iter()
        .find(|d| d.function.symbol == SYMBOL)
        .expect("declared")
        .clone();
    let mut table = ForeignStubTable::new(1);
    // Both event declarations (the i32 job and the unit job) share the
    // provider's start function.
    for event in admitted
        .source_declarations_ref()
        .iter()
        .filter(|d| d.is_event())
    {
        table
            .insert(ForeignStub {
                provider: event.provider.clone(),
                symbol: event.function.symbol.clone(),
                content_version: event.content_version.clone(),
                generation: 1,
                callable: ForeignCallable::Event { start: start_fetch },
                frame: false,
            })
            .expect("binds");
    }
    (table, decl)
}

/// Scheduler source with every `ask` turned into an event job call.
fn load(src: &str, decl: &SourceDecl, table: &ForeignStubTable) -> ace_av_core::LoadedModule {
    let compiled = compile_scheduler_source(&format!("{TASK}{src}"), "probe.at", &[])
        .unwrap_or_else(|ds| {
            panic!(
                "compile failed: {}",
                ds.iter()
                    .map(|d| d.render("probe.at", src))
                    .collect::<Vec<_>>()
                    .join("\n")
            )
        });
    let mut mir: MirModule =
        ace_lowering::lower_checked_closures(&compiled.checked, "d_main", 0).expect("lower");
    let mut replaced = 0;
    for f in &mut mir.funcs {
        for b in &mut f.blocks {
            for i in &mut b.instrs {
                if let MirInstr::SchedAsk { dst, msg, .. } = *i {
                    *i = MirInstr::ForeignCall {
                        declaration: Box::new(decl.clone()),
                        dst,
                        args: vec![msg],
                        callbacks: Vec::new(),
                    };
                    replaced += 1;
                }
            }
        }
    }
    assert!(replaced >= 1, "no ask to replace in:\n{src}");
    // The rewritten module now carries a foreign call: it must require the
    // provider's capabilities, exactly as a compiled foreign module does.
    for capability in [
        ace_foreign_contract::manual::SOURCE_CAP,
        ace_foreign_contract::resource::RESOURCE_CAP,
    ] {
        if !mir.capabilities.iter().any(|c| c == capability) {
            mir.capabilities.push(capability.to_string());
        }
    }
    verify_mir(&mir).expect("mir");
    let flat = encode_abc(&mir).expect("encode").to_flat();
    let decoded = ace_av_core::decode_abc(&flat).expect("decode");
    ace_av_core::abc_verify::verify_abc_foreign(decoded, &mir.owner, table).expect("admits")
}

struct Run {
    outcome: ExecOutcome,
    stdout: String,
    events: Vec<PortEvent>,
    elapsed: Duration,
    /// When the provider arm said it acted, relative to the run's start.
    triggered: Option<Duration>,
}

fn run_with(
    table: &mut ForeignStubTable,
    decl: &SourceDecl,
    src: &str,
    cancel: &Arc<CancelFlag>,
    arm: impl FnOnce(Arc<ace_av_core::foreign_exec::CompletionPorts>) -> Option<Instant>
        + Send
        + 'static,
) -> Run {
    let module = load(src, decl, table);
    execute(table, module, cancel, arm)
}

type Arm = dyn FnOnce(Arc<ace_av_core::foreign_exec::CompletionPorts>) -> Option<Instant> + Send;

/// Runs an already loaded module on this thread under the watchdog; the
/// provider arm runs on its own thread.
fn execute(
    table: &mut ForeignStubTable,
    module: ace_av_core::LoadedModule,
    cancel: &Arc<CancelFlag>,
    arm: impl FnOnce(Arc<ace_av_core::foreign_exec::CompletionPorts>) -> Option<Instant>
        + Send
        + 'static,
) -> Run {
    let ports = table.completion_ports();
    ports.enable_observation();
    ports.take_events();
    // Every grant the module asks for: its host imports (print) plus the
    // provider's capabilities.
    let grants: Vec<String> = module
        .module()
        .host_imports
        .iter()
        .map(|h| h.capability.clone())
        .chain([
            ace_foreign_contract::manual::SOURCE_CAP.to_string(),
            ace_foreign_contract::resource::RESOURCE_CAP.to_string(),
        ])
        .collect();
    // "shutdown exits" is judged by a watchdog, not by a hanging test.
    let done = Arc::new(AtomicBool::new(false));
    let watchdog_done = Arc::clone(&done);
    let watchdog = std::thread::spawn(move || {
        for _ in 0..600 {
            std::thread::sleep(Duration::from_millis(50));
            if watchdog_done.load(Ordering::Relaxed) {
                return;
            }
        }
        eprintln!("P1007_WATCHDOG: executor did not shut down within 30s");
        std::process::abort();
    });
    // The provider arm runs on its own thread; the executor stays here.
    let log = LOG.with(|slot| slot.borrow().clone());
    let provider = std::thread::spawn(move || {
        LOG.with_borrow_mut(|slot| *slot = log);
        arm(ports)
    });
    let started = Instant::now();
    let mut host = ConsoleCapture::default();
    let (outcome, _) = execute_console_foreign(
        &module,
        &ExecLimits::default(),
        cancel,
        &grants,
        &mut host,
        table,
    )
    .expect("authorized run");
    let elapsed = started.elapsed();
    done.store(true, Ordering::Relaxed);
    watchdog.join().expect("watchdog");
    let triggered = provider
        .join()
        .expect("provider thread")
        .map(|at| at.duration_since(started));
    Run {
        outcome,
        stdout: String::from_utf8_lossy(&host.stdout).to_string(),
        events: table.completion_ports().take_events(),
        elapsed,
        triggered,
    }
}

/// How long after the provider acted the executor finished.
fn since_triggered(run: &Run) -> Duration {
    run.elapsed.saturating_sub(
        run.triggered
            .expect("the provider arm reports when it acted"),
    )
}

fn run(
    table: &mut ForeignStubTable,
    decl: &SourceDecl,
    src: &str,
    arm: impl FnOnce(Arc<ace_av_core::foreign_exec::CompletionPorts>) -> Option<Instant>
        + Send
        + 'static,
) -> Run {
    run_with(table, decl, src, &Arc::new(CancelFlag::new(false)), arm)
}

fn wait_started(count: usize) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while with_log(|log| log.entries.lock().expect("started").len()) < count {
        assert!(Instant::now() < deadline, "provider was not asked to start");
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn first_port() -> u64 {
    with_log(|log| log.entries.lock().expect("started")[0].0)
}

fn started_count() -> usize {
    with_log(|log| log.entries.lock().expect("started").len())
}

fn delivered(run: &Run, stdout: &str) {
    assert!(
        matches!(run.outcome, ExecOutcome::Success { .. }),
        "{:?} {:?}",
        run.outcome,
        run.events
    );
    assert_eq!(run.stdout, stdout, "{:?}", run.events);
}

fn count(run: &Run, is: fn(&PortEvent) -> bool) -> usize {
    run.events.iter().filter(|e| is(e)).count()
}

fn is_released(e: &PortEvent) -> bool {
    matches!(e, PortEvent::Released { .. })
}

#[path = "p1007_event_cases.rs"]
mod cases;

/// Scheduler source that waits a unit job as a statement.
const SOURCE_UNIT: &str = "task W {\n on {\n n int -> {\n reply(n + 1)\n }\n }\n}\nfn main() {\n let f = p1007_start(1001)\n f.wait\n print(\"done\")\n}\n";
