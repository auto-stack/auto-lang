# PLAN-968 — M2-A Task Actor & Event Scheduler (`av.scheduler` lane)

Status: delivered (M2-A slice; PLAN-968, reviewed commit aa630a2eb).
Scope: `task`/`on` actor declarations, `Task.spawn`, handle `send`/`ask`/`stop`,
`reply`, `.wait`, `go`, `sleep`, bounded mailboxes, virtual timers, and the
orderly stop-hook drain — with the same observable semantics on the AV lane
(deterministic cooperative scheduler) and the a2r lane (Rust emit: std threads
+ bounded channels). Source front door: `auto.source.scheduler.draft`
(aggregates superset + the task actor face + the legacy `{ident}` f-string
dialect). The **native (AC) lane executes the same surface as real machine code**
since PLAN-1067 (`mn.sched.runtime/1`; see
[native-async-scheduler.md](../auto-ac/native-async-scheduler.md)); the A2C lane
remains outside its original support domain. Three implementation-consistency
rules are shared by all three executing lanes: `Task.spawn` only in the program
entry (`main`), mailbox `cap >= 1`, and `stopping()` reports only on an empty
mailbox (buffered deliveries always precede the stop hook).

## Verified support (producer → consumer)

| End | Status | Evidence entrypoints |
|---|---|---|
| AV (`ac-av/scheduler-source-run-v1`) | Full | `ace-av` conformance `sched_m2_968` (17 cases, 0.07s); case-runner corpus `case-ace-m2-scheduler-968` (11 cases: canonicals `message_handler.at`/`spawn_with_state.at` + FIFO/ask/go/backpressure/stop-hook/virtual-timer + 3 named negatives) |
| a2r (Rust emit) | Full | `ace-a2x-worker` conformance `sched_968_a2r_rust_emit` (8 cases incl. `spawn_with_state`, byte-exact stdout) + `sched_1067_a2r_timer_and_closed_task` / `sched_1067_a2r_capacity_and_consumed_future_are_named` (real-timer, closed-task, cap<1 and consumed-future named outcomes) |
| Native (AC) | **Full** (PLAN-1067) | `ace-native` conformance `sched_m2_1067` (28 cases: the same 8-case corpus byte-exact as real PEs + closed-future/cancel/resource/import-audit cases); contract + evidence in [native-async-scheduler.md](../auto-ac/native-async-scheduler.md) |
| A2C | Outside original support domain | A2C complete alignment is an enhancement item (M2-B); the lane is not a parity gate |

## Semantic contract (frozen in PLAN-968 §5.1, D1/D2)

- `task Name { <state fields> fn start() ! {} fn stop() ! {} on { arms } }`;
  state fields default from int/bool/Str literals; `Task.spawn(name, cap, inits..)`
  initializes fields positionally. Desugar (`sched_desugar`) lowers each task to
  one driver function `__task_<Name>(inits...)` with the recv/dispatch loop.
- Handles/futures are monomorphic per task (`VT::Task(i)`/`VT::Future(i)`);
  at runtime both are opaque i32 ids. Mailbox capacity = the spawn argument;
  a full mailbox parks the SENDER (bounded backpressure, FIFO delivery).
- `ask` opens a 1-based reply port. `reply(v)` publishes on the current message's
  port. A reply in send mode raises a named runtime error. `future.wait` parks the
  caller until publication. Other ready chains continue running. Reply ports are
  single-consumer.
- `sleep(ms)` parks on a virtual clock (AV) / real thread sleep (a2r);
  program exit runs the orderly drain: mailboxes close (buffered messages
  still deliver), stop flags wake drivers, stop hooks run, all threads join.
- No late commits: send/ask on a stopped or closed task is a named error.
- Text crossing a scheduler handoff materializes into an owned buffer
  (AV `sched_materialize`; a2r owned promotion at field-let).

## MIR/contract seams

- MIR opcodes `SCHED_*` (0x41–0x4B) ride the closures wire family additively
  (the PLAN-965 LANG_FAIL precedent): encode/decode, mir_verify def/use +
  type rules, ownership arms, native named rejection. Console host imports
  are admitted for scheduler modules (`auto.console.print.*` → HostCall).
- Per-task intrinsic symbols (`__sched_spawn_<task>` …) carry the resolved
  fn index + exact signature; lowering rewrites call sites to the SCHED ops.
- AV execution: `execute_sched` multiplexes chains round-robin with park
  points (mailbox empty/full, pending reply port, sleep deadline); parking
  instructions rewind ip and re-execute on wake (idempotent ops).

## Deferred/out-of-scope

- B-phase consumers and deep incremental editing are not part of the M2-A
  slice. Streams ride the 965 generator ownership rules; no new platform
  promises beyond the frozen D1–D6 table.

## Ordinary Auto on AV (PLAN-1090)

The ordinary Auto source entry supports lazy async blocks and `~T` functions, with `future.wait` and the existing `go` forms. A future owns its captured environment across suspension. It can travel through function calls, return values, lists, and records. `TaskRef<T>` checks the mailbox payload type at bind time. Ordinary functions and handlers can spawn tasks, and records can carry task references. An `ask` through a typed handle requires a consistent reply type for actors sharing its mailbox payload type.

A full mailbox parks the sender until capacity is available. Stop drains accepted messages in FIFO order before the stop hook. Closed sends, missing replies, and repeated consumption report named errors. A late reply leaves a consumed port closed. Cancellation releases retained text and futures. `SCHED_FUTURE` and `SCHED_DETACH` extend the fixed ABC instructions, and the ordinary AV MIR lowering identity is 8. The entry and type restrictions above apply to the frozen scheduler profile. [PLAN-1090](../../plans/archive/1090-av-parity-tasks-async-and-actors.md)

## A2R Language-Channel Parity Additions (PLAN-1222, SD-02)

- **Cross-thread `LangError` catch propagation**: `sched_rt.txt` / `coll.rs` adds `SchedValue::LangErr(String)` and `a2x_sched_await_lang` / `a2x_sched_await_any_lang`; uncaught traps in detached `go` wrappers exit with status 70 (`"sched: async body trapped: ..."`), while waiting on a task re-raises `AutoTrap::LangError` into the caller's `try/catch` (`av.parity.1090.recovery-after-error`).
- **Composite actor payloads**: `SchedValue::Any(SendAny)` with `a2x_v_any<T>` / `a2x_un_any<T>` transports `Ty::Variant` and `Ty::Record` across actor mailboxes (`legacy.23_actor.007_named_variants`, `legacy.23_actor.012_external_enum_msg`).
- **Unreplied `ask` convergence**: `a2x_sched_recv()` and `a2x_sched_stopping()` clear `TASK_REPLY` when leaving an arm without calling `reply(...)`, dropping the reply `Sender` immediately so the caller receives `"sched: task closed without replying"` (`av.parity.1090.unreplied`).
- **OS-thread concurrency boundary**: Because A2R executes tasks on OS threads (`std::thread::spawn`), deterministic cross-task stdout interleaving (`one\ntwo` in `av.parity.1090.typed-handle-return`) is outside A2R's concurrency contract and is not enabled on the A2R lane.
