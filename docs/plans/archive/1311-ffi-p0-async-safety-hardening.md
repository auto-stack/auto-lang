---
id: 1311
title: "FFI P0: Async FFI Safety, Cancel Flag Lifetime, and Port Reclamation Hardening"
status: archived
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

- [✅] **T-01**: Provision `PLAN-1311`, bump `.next-id`, create worktree group `D:/autostack/.wt/lang-1311/{auto-lang,auto-down}`, and `D:/autostack/plan-artifacts/plan-1311/`.
- [✅] **T-02**: Harden `ResourceSig::validate()` in `ace-foreign-contract` and add negative tests for borrowed async parameters.
- [✅] **T-03**: Harden `register_async_wait` and `call_dynamic` in `av-core/src/foreign_exec.rs` + add cancellation late-completion non-eviction unit test.
- [✅] **T-04**: Harden `collections-runtime/src/lib.rs`, `native/src/lower.rs`, and extend `ffi_3b_slice_async_parity_1310.rs` (`v06_p0_async_safety_hardening_1311`).
- [✅] **T-05**: Run all 7 offline gates sequentially, audit diff, commit, merge, archive, and clean up.

## §7 验证记录 (Verification Record)

所有 7 个离线门禁均在最终代码定稿后按顺序跑通（单条 cargo、`--offline`，零新增警告，零跳过断言）：

1. `cargo test -q --offline --manifest-path D:/autostack/.wt/lang-1311/auto-lang/Cargo.toml -p auto-bindgen` → **45 passed; 0 failed** (plus 0+0 doc/empty targets)
2. `cargo test -q --offline --manifest-path D:/autostack/.wt/lang-1311/auto-lang/experimental/ace/Cargo.toml -p ace-foreign-contract` → **66 passed + 3 passed; 0 failed**
3. `cargo test -q --offline --manifest-path D:/autostack/.wt/lang-1311/auto-lang/experimental/ace/Cargo.toml -p ace-core foreign_resources` → **8 passed; 0 failed** (159+1172 filtered out)
4. `cargo test -q --offline --manifest-path D:/autostack/.wt/lang-1311/auto-lang/experimental/ace/Cargo.toml -p ace-av-core --lib` → **132 passed; 0 failed**
5. `cargo test -q --offline --manifest-path D:/autostack/.wt/lang-1311/auto-lang/experimental/ace/Cargo.toml -p ace-native --lib` → **34 passed; 0 failed**
6. `cargo test -q --offline --manifest-path D:/autostack/.wt/lang-1311/auto-lang/experimental/ace/Cargo.toml -p ace-abi --test conformance ffi_3b_slice_async_parity_1310 -- --test-threads=1` → **6 passed; 0 failed** (含 `v06_p0_async_safety_hardening_1311` 对 256 容量、`CANCELLED` 非复用、`late_dropped` 回收、`abort_submit` 与 15ms `Wait` 超时的 PE 实测)
7. `cargo test -q --offline --manifest-path D:/autostack/.wt/lang-1311/auto-lang/experimental/ace/Cargo.toml -p ace-abi --test conformance f0_async` → **2 passed; 0 failed**

## §9 复审记录 (Independent Review Record)

- **Checklist Verification**: AC-1..AC-4 与 T-01..T-05 全部核对落地：
  - `experimental/ace/crates/foreign-contract/src/resource.rs`: `async_completion = true` 拒绝所有借用/栈生命周期参数（`ViewText`、`ViewBytes`、`OutBytes`、`BufViewI64`、`Rec`、`RecPtr`、`TypedSlice`、回调）并强制 `params.len() <= 13` / `phys_param_count() <= 16`。
  - `experimental/ace/crates/av-core/src/foreign_exec.rs`: `call_dynamic` 防御性拒绝借用参数（`foreign.async-borrowed`），`register_async_wait` 移除 `slots.retain(...)` 驱逐逻辑并设上限 `MAX_LIVE_ASYNC_WAITS = 4096`（`foreign.async-capacity`），仅在 `async_done_trampoline` / 同步提交失败时移除。
  - `experimental/ace/crates/collections-runtime/src/lib.rs`: `ACE_ASYNC_PORT_CAP = 256`，`ace_async_port_open` 仅分配 `ASYNC_STATE_FREE`，`ace_async_port_complete` 在匹配 generation 时将 `CANCELLED` 回收至 `FREE` 并累加 `ACE_ASYNC_LATE_DROPPED`，`ace_async_port_wait` 采用 `GetTickCount64` 单调截止时间并在非 Windows 显式返回 `-2147483646`，新增 `ace_async_port_abort_submit` 与 `ace_async_port_free_count`。
  - `experimental/ace/crates/native/src/lower.rs`: 移除 submit 后过早的 `release_acquired_bytes!()`，改为仅在 `sub_err`（`ace_async_port_abort_submit` 之后）与 `sub_ok`（`ace_async_port_wait` 返回之后、`foreign_failure_on` 之前）释放。
- **Workaround / Hygiene Scan**: diff 中无 `println!`/`eprintln!`/`dbg!`，改动文件无新增编译器警告；worktree branch `plan-1311-dev` commit `d6543ad0c9` 已 `--no-ff` 合入 `master`。
