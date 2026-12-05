---
plan_id: PLAN-1241
status: archived                # drafting → executing → execution_done → reviewed → archived
plan_revision: 1
feature_name: m2-os-threads-atomics-and-futex
author: []
created_at: 2026-12-05
updated_at: 2026-12-05
design:
  - docs/design/74-ace-stdlib-phase2-wave5-to-wave7.md
specs:
  - docs/specs/stdlib/design/ace-thread-and-atomic.md
  - docs/specs/stdlib/design/ace-host-services.md
  - docs/specs/stdlib/design/ace-six-backend-matrix.md
  - docs/specs/stdlib/reference/ace-stdlib-api-reference.md
supersedes_spec_components: []
new_spec_components:
  - stdlib/sys/thread
  - stdlib/sys/atomic
touched_goals:
  - ace-m2-stdlib-wave6
  - ace-m2-os-threads-and-atomics
affects:
  - experimental/ace/crates/av-core/src/platform_io.rs
  - experimental/ace/crates/native/src/platform_io.rs
  - experimental/ace/crates/collections-runtime/src/pio_1147.rs
  - experimental/ace/crates/collections-runtime/src/pio_linux.rs
  - experimental/ace/crates/core/src/source/packages/stdlib.rs
  - stdlib/ace/sys/sysplat_thread.at
  - stdlib/ace/sys/thread.at
  - stdlib/ace/sys/atomic.at
  - docs/specs/stdlib/design/ace-thread-and-atomic.md
  - docs/specs/stdlib/design/ace-six-backend-matrix.md
  - docs/specs/stdlib/reference/ace-stdlib-api-reference.md
current_step: 7
total_steps: 7
---

# [PLAN-1241] M2 OS 多线程、硬件原子与 Futex 原语（Wave 6-A）

## 0. 变更摘要

围绕 [Design 74 §2 Wave 6-A](../design/74-ace-stdlib-phase2-wave5-to-wave7.md#2-三波演进路线wave-5--wave-7共-9-项) 为 ACE 交付多核并行底座：
1. L1 宿主原语（`av-core` / `native` / `collections-runtime` Win32 & Linux）：新增 `CATEGORY_THREAD = "platform.thread/1"`，严格受检于 `CAP_THREAD = "platform.thread"` 与 `CAP_ATOMIC = "platform.atomic"`，提供 OS 线程查询/调度/park-unpark、受控 worker 线程 spawn/join 契约，以及硬件 `SeqCst` 原子槽表 + Futex 阻塞唤醒原语；
2. 独立按需装配模块 `stdlib/ace/sys/sysplat_thread.at`、`stdlib/ace/sys/atomic.at`（`std.atomic`）与 `stdlib/ace/sys/thread.at`（`std.thread`），通过 `stdlib_thread_files()` 在 `stdlib.rs` 按需注入，严格遵守 `MAX_TOTAL_HOST_IMPORTS = 64` 且不污染 `bare-metal` / `cli-tool` 普通 PE（`<= 512 KiB`、零额外 DLL）。

## 1. 目标

1. 在 `av-core/src/platform_io.rs`、`native/src/platform_io.rs`、`collections-runtime/src/{pio_1147,pio_linux}.rs` 实现 `platform.thread` 与 `platform.atomic` 宿主原语，Windows 端仅用 `kernel32.dll` 内建 `SRWLOCK` + `CONDITION_VARIABLE` + `CreateThread`（不引入 `Synchronization.lib` / `WaitOnAddress` 额外 DLL 依赖），Linux 端使用直接 syscall `SYS_FUTEX`（`FUTEX_WAIT_PRIVATE` / `FUTEX_WAKE_PRIVATE`）、`SYS_SCHED_YIELD`、`SYS_GETTID` 与轻量线程/futex 原语。
2. 新增 `stdlib/ace/sys/{sysplat_thread,atomic,thread}.at` 并注册为 `stdlib_thread_files()`，提供 `std.atomic`（硬件原子槽 + OS-backed `os_mutex_*` 真阻塞锁）与 `std.thread`（线程查询、调度、有界 worker 并发任务、与 `std.cancel.CancelScope` 协同）。
3. 编写 `docs/specs/stdlib/design/ace-thread-and-atomic.md`，同步更新 `ace-six-backend-matrix.md`、`stdlib_matrix_audit_1235.rs` 与 `gen_ace_stdlib_api_docs.py`。
4. 完成 Windows（`AV` + 原生 `AC PE` + `stdlib_matrix_audit_1235`）与 Linux VM（`visus@192.168.29.131` `x86_64-unknown-linux-musl` + 真实 `SYS_FUTEX` 与多线程争用探针）双端闭环验证。

## 2. 架构方案

- **零污染 Opt-In 装配**：所有 `platform.thread` / `platform.atomic` 导入隔离在 `sysplat_thread.at` 与 `stdlib_thread_files()`（与 `stdlib_signal_files()` / `stdlib_netpoll_files()` 同构），不进入 `sysplat_{win,lnx}.at`，确保 `bare-metal` / `cli-tool` L4 场景零额外能力与零额外 DLL 导入。
- **确定性边界与账本安全**：
  - 原子槽表 `MAX_ATOMIC_SLOTS = 256`、受控线程句柄池 `MAX_THREAD_HANDLES = 16`，全部由 ledger generation 校验并统一返回受检负错误码（`ERR_UNAUTHORIZED` / `ERR_INVALID_HANDLE` / `ERR_BUDGET` / `ERR_TIMEOUT = -11`）。
  - 因 ACE guest MIR 暂不跨 OS 线程传递任意函数指针，`std.thread` 采用受控 worker 任务契约（`spawn_atomic_inc` / `spawn_atomic_wake` 等内置 worker op），由宿主真实派生 OS 线程（Win32 `CreateThread` / Linux 线程）并发读写共享原子槽并唤醒 futex 等待者，实证多核可见性与零丢失更新。

## 3. 详细设计

### 3.1 L1 平台原语（`sysplat_thread.at` / `av-core` / `native` / `collections-runtime`）

1. **线程查询与调度**（`CAP_THREAD = "platform.thread"`）：
   - `pf_thread_current_id() int`：返回当前 OS 线程 TID（`> 0`）。
   - `pf_thread_available_parallelism() int`：返回逻辑 CPU 核数（`>= 1`）。
   - `pf_thread_yield() int`、`pf_thread_park_timeout(ms int) int`、`pf_thread_unpark(tid int) int`。
2. **受控 OS Worker 线程**（`CAP_THREAD`，`MAX_THREAD_HANDLES = 16`）：
   - `pf_thread_spawn_work(op_kind int, ah int, arg0 int, arg1 int) int`：派生真实 OS 线程执行指定原子/唤醒任务（如对原子槽 `ah` 循环 `fetch_add` `arg0` 次，或延时 `arg1` ms 后写入 `arg0` 并 `wake_one`/`wake_all`）。
   - `pf_thread_join(th int, timeout_ms int) int`、`pf_thread_is_finished(th int) int`、`pf_thread_release(th int) int`。
3. **硬件原子槽与 Futex**（`CAP_ATOMIC = "platform.atomic"`，`MAX_ATOMIC_SLOTS = 256`，`SeqCst`）：
   - `pf_atomic_new(init int) int`、`pf_atomic_load(ah int) int`、`pf_atomic_store(ah int, val int) int`、`pf_atomic_swap(ah int, val int) int`。
   - `pf_atomic_cas(ah int, expected int, desired int) int`（成功交换返回 `1`，值不匹配返回 `0`，非法句柄/未授权 `< 0`）。
   - `pf_atomic_fetch_add(ah int, delta int) int`、`pf_atomic_fetch_sub(ah int, delta int) int`。
   - `pf_atomic_wait(ah int, expected int, timeout_ms int) int`（被唤醒返回 `0`，值不匹配立即返回 `1`，超时返回 `-11`）。
   - `pf_atomic_wake_one(ah int) int`、`pf_atomic_wake_all(ah int) int`、`pf_atomic_release(ah int) int`。

### 3.2 公开标准库模块

1. **`std.atomic`（`stdlib/ace/sys/atomic.at`）**：封装 `atomic_*` 槽操作，并提供基于 `atomic_cas` + `atomic_wait`/`atomic_wake_one` 的真阻塞 `os_mutex_new`/`os_mutex_lock`/`os_mutex_try_lock`/`os_mutex_unlock`/`os_mutex_release`。
2. **`std.thread`（`stdlib/ace/sys/thread.at`）**：封装 `current_id`/`available_parallelism`/`yield_now`/`sleep_ms`/`park_timeout`/`unpark`、`spawn_atomic_inc`/`spawn_atomic_wake`/`join`/`is_finished`/`release`，以及与 `std.cancel.CancelScope` 协同的限时等待辅助。

## 4. 验收标准

- `AC-1`: `std.atomic` 硬件 CAS / `fetch_add` / `swap` / futex `wait` / `wake_one` / `wake_all` 与 `os_mutex` 在 AV 与原生 AC PE 通过（含跨 OS 线程唤醒、超时 `-11`、不匹配 `1`、无效句柄与缺 `platform.atomic` 拒绝）。
- `AC-2`: `std.thread`（`current_id > 0`、`available_parallelism >= 1`、`yield_now`、多线程 `spawn`/`join` 原子递增争用零丢失、缺 `platform.thread` 拒绝）在 AV 与原生 AC PE 通过；`stdlib_matrix_audit_1235` 全绿（裸机/普通 PE `<= 512 KiB` 且零额外 DLL）。
- `AC-3`: Linux `collections-runtime` 在 `x86_64-unknown-linux-musl`（`panic="abort"`）零告警编译通过，并在 `visus@192.168.29.131` 实跑独立探针验证真实 `SYS_FUTEX` wait/wake 与 OS 多线程争用（遵循 2026-11-14 裁定，不在 Windows 默认 `cargo t` 中运行 Linux/WSL 用例）。
- `AC-4`: 完成 `docs/specs/stdlib/design/ace-thread-and-atomic.md`，同步 `ace-six-backend-matrix.md` 与 `gen_ace_stdlib_api_docs.py --check`（exit 0），`ace-core stdlib::tests` 与 `cargo t ace-stdlib ace-a2x` 全绿零回归，新增单测均 `<= 10.0s`。

## 5. 执行步骤

- [x] `T-01`: (`work`) 创建 `D:/autostack/.wt/lang-1241/auto-lang`（分支 `plan-1241-dev`）及 `D:/autostack/plan-artifacts/plan-1241/`。
- [x] `T-02`: (`work`) 在 `av-core` / `native` / `collections-runtime`（Win32 `kernel32` SRWLOCK+CV+CreateThread 与 Linux `SYS_FUTEX`+线程）实现 `platform.thread` 与 `platform.atomic` 原语。
- [x] `T-03`: (`work`) 新增 `stdlib/ace/sys/{sysplat_thread,atomic,thread}.at` 并以 `stdlib_thread_files()` 注册到 `stdlib.rs`。
- [x] `T-04`: (`work`) 编写 `docs/specs/stdlib/design/ace-thread-and-atomic.md`，更新 `ace-six-backend-matrix.md`、`stdlib_matrix_audit_1235.rs` 并运行 `gen_ace_stdlib_api_docs.py`。
- [x] `T-05`: (`work`) 编写并跑通 `experimental/ace/crates/av/tests/cases/thread_atomic_1241.rs`（AV + AC PE + 权限负控）与 `stdlib_matrix_audit_1235`。
- [x] `T-06`: (`work`) 验证 `x86_64-unknown-linux-musl` 零告警编译并在 `visus@192.168.29.131` 实跑 Linux 探针，跑通 `ace-core stdlib::tests`、`gen_ace_stdlib_api_docs.py --check` 与 `cargo t ace-stdlib ace-a2x`。
- [x] `T-07`: (`review` / `merge`) 完成独立复审、`--ff-only` 落主、归档 `PLAN-1241` 并同步 Design 74 & Roadmap §44，清理 worktree 与暂存产物。

## 6. 复审记录

- `stage: new` | `plan_id: PLAN-1241` | `plan_revision: 1` | `outcome: pass`
- `stage: work` | `commit: bcb9e54587` | `outcome: pass`
  - 设计收口：为满足 `MAX_PLATFORM_IMPORTS = 16`，将原 20 个原语精简合并为 16 个（`thread_query(kind)` 与 `atomic_wake(ah, all)`；`atomic_fetch_sub` 在 `atomic.at` 中直接复用 `pf_atomic_fetch_add(ah, 0 - delta)`），并拆分为 `sysplat_thread.at`（7）与 `sysplat_atomic.at`（9）两张独立 opt-in 垫片。
  - Linux VM 实测修复：`pio_linux.rs` 对 `CLONE_CHILD_CLEARTID` 退出等待改用共享 `FUTEX_WAIT`（与内核 `mm_release` `FUTEX_WAKE` 一致），消除了私有桶漏唤醒超时。
  - Windows 验证（rebase 后 `bcb9e54587` 复跑）：
    - `thread_atomic_1241`：`2 passed; 0 failed`（`V-01 PASS pe_bytes=66560 elapsed=4.600s`，`V-02 PASS pe_bytes=84992 elapsed=5.153s`；`audit_ordinary_pe_imports` 零额外 DLL）。
    - `stdlib_matrix_audit_1235`：`3 passed; 0 failed`（`modules=73`，`V-01 sizes=[77824, 121856, 86016] elapsed=2.294s`，`V-02 0.003s`，`V-03 0.088s`）。
    - `ace-core stdlib::tests`：`4 passed; 0 failed`（`0.35s`）。
    - `python scripts/gen_ace_stdlib_api_docs.py --check`：exit 0（`79078` bytes）。
    - `cargo t ace-stdlib ace-a2x`：`PASS: ace-stdlib`；`ace-a2x` `443 passed, 15 skipped, exit: 0`（MSVC `vctip.exe` 遥测后台进程环境残留）。
  - Linux 验证：
    - `cargo check --config 'profile.dev.panic="abort"' --target x86_64-unknown-linux-musl -p ace-collections-runtime`：exit 0，0 warnings。
    - Linux VM（`visus@192.168.29.131`）`probe_1241`（SHA256 `F5B0A9F694536A7B50554E8738BD05BC79A919B3997E5B10BDBF856C2C5F1567`）：`THREAD_ATOMIC_LINUX_OK inc=8000 mtx=1500`（exit 0），远端已清理。
  - 交付物 SHA256：
    - `docs/specs/stdlib/design/ace-thread-and-atomic.md`: `1873889D089387A64B52B70B93A1D00B65D979401EBE4C35F2CEF6C04A98BB93`
    - `docs/specs/stdlib/design/ace-six-backend-matrix.md`: `FD2699FB1FD4F5E168752ECBDFEF5704D9ECA5ED6169AB2550DA936D638863D8`
    - `docs/specs/stdlib/reference/ace-stdlib-api-reference.md`: `099BFDC92C2E207C8881BEE3C2278717B148B24DB981C1D2343387D4D8F063DF`
- `stage: review` | `plan_id: PLAN-1241` | `outcome: pass` — AC-1..AC-4 全项复核通过，无 workaround。
- `stage: merge` | `plan_id: PLAN-1241` | `outcome: pass` — `--ff-only` 落主并归档至 `docs/plans/archive/`。
