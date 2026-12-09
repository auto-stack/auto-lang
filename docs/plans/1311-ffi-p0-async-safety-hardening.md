---
id: 1311
title: "FFI P0: Async FFI Safety, Cancel Flag Lifetime, and Port Reclamation Hardening"
status: executing
created: 2026-12-09
owner: agent
branch: plan-1311-dev
worktree: D:/autostack/.wt/lang-1311/auto-lang
supersedes_spec_components: []
new_spec_components: []
touched_goals:
  - ACE-FFI-P0-async-safety
---

# PLAN-1311: FFI P0 — Async FFI Safety, `cancel_flag` Lifetime, and Port Reclamation Hardening

## 1. Goal & Background

During post-FFI-3B audit of ACE FFI (`foreign-contract`, `av-core`, `collections-runtime`, `ace-native`), four P0 concurrency and lifetime defects were found in async FFI execution:
1. **Borrowed buffer UAF**: `ResourceSig::validate()` allowed `async_completion = true` entries to carry borrowed/stack-lifetime parameters (`ViewText`, `ViewBytes`, `OutBytes`, `BufViewI64`, `RecPtr`, `TypedSlice`, callbacks). On cancellation/timeout (`av-core`) or right after submit (`native::lower` `release_acquired_bytes!()` before `ace_async_port_wait`), borrowed buffers can be freed while the background worker thread is still running.
2. **AV `cancel_flag` UAF on registry eviction**: `register_async_wait` evicted `cancel_flag != 0` entries above 1024 slots, dropping `Arc<AsyncWaitState>` while late worker threads may still poll `*cancel_flag`.
3. **AC `cancel_flag` overwrite on cancelled-slot reuse**: `ace_async_port_open` could reuse `ASYNC_STATE_CANCELLED` slots before the worker completed, resetting `cancel_flag = 0` mid-flight.
4. **AC deadline precision**: `ace_async_port_wait` used relative timeout per wakeup without monotonic `GetTickCount64` deadline tracking, and non-Windows paths fell through to `INVALID`.

## 2. Acceptance Criteria

- **AC-1 (`ace-foreign-contract`)**: `ResourceSig::validate()` rejects any borrowed/stack-lifetime parameter on `async_completion = true` entries and enforces `phys_param_count() <= 16`.
- **AC-2 (`av-core`)**: `register_async_wait` never evicts uncompleted `AsyncWaitState` entries; bounds total entries at `MAX_LIVE_ASYNC_WAITS = 4096` with `foreign.async-capacity` error; keeps `cancel_flag` alive until `async_done_trampoline` removes the slot.
- **AC-3 (`collections-runtime` + `ace-native`)**: `ACE_ASYNC_PORT_CAP = 256`; `ace_async_port_open` only allocates `ASYNC_STATE_FREE` slots; `ace_async_port_complete` transitions `CANCELLED -> FREE` while incrementing `late_dropped`; `ace_async_port_wait` enforces monotonic `GetTickCount64` deadlines; `native/src/lower.rs` runs `release_acquired_bytes!()` only after `ace_async_port_wait`.
- **AC-4 (Tests & Gates)**: All 7 affected offline gates pass (`0 failed`, `0 new warnings`).

## 3. Task Checklist

- [ ] **T-01**: Provision `PLAN-1311`, bump `.next-id`, create worktree group `D:/autostack/.wt/lang-1311/{auto-lang,auto-down}`, and `D:/autostack/plan-artifacts/plan-1311/`.
- [ ] **T-02**: Harden `ResourceSig::validate()` in `ace-foreign-contract` and add negative tests for borrowed async parameters.
- [ ] **T-03**: Harden `register_async_wait` and `call_dynamic` in `av-core/src/foreign_exec.rs` + add cancellation late-completion non-eviction unit test.
- [ ] **T-04**: Harden `collections-runtime/src/lib.rs`, `native/src/lower.rs`, and extend `ffi_3b_slice_async_parity_1310.rs` (`v06_p0_async_safety_hardening_1311`).
- [ ] **T-05**: Run all 7 offline gates sequentially, audit diff, commit, merge, archive, and clean up.

## §7 验证记录 (Verification Record)

(Pending execution.)

## §9 复审记录 (Independent Review Record)

(Pending execution.)
