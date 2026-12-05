# ACE `std.thread` 与 `std.atomic` 规范（PLAN-1241）

- **状态**: `active`（PLAN-1241 Wave 6-A）
- **位置**:
  - `stdlib/ace/sys/sysplat_thread.at`、`stdlib/ace/sys/sysplat_atomic.at`（平台垫片，归 `stdlib_thread_files()` 按需装配）
  - `stdlib/ace/sys/atomic.at`（`std.atomic`：硬件原子槽、Futex 等待/唤醒与 OS 互斥锁）
  - `stdlib/ace/sys/thread.at`（`std.thread`：线程查询、调度、park/unpark 与受控 OS worker 线程）

## 1. 权限与装配隔离

- 新增主机类别 `CATEGORY_THREAD = "platform.thread/1"` 与两项独立能力：
  - `CAP_THREAD = "platform.thread"`：线程 ID/核数/让出/park-unpark 及 worker 线程 spawn/join/release。
  - `CAP_ATOMIC = "platform.atomic"`：原子槽分配/释放、`SeqCst` 读写/CAS/`fetch_add`/`fetch_sub` 与 futex `wait`/`wake`。
- 通过 `stdlib_thread_files()` 按需装配：仅当程序显式引用 `std.thread` 或 `std.atomic` 时注入；`bare-metal` 与 `cli-tool` L4 场景零额外能力、零额外 DLL（Windows 端仅使用 `kernel32.dll` 内建 `SRWLOCK`、`CONDITION_VARIABLE` 与 `CreateThread`）。

## 2. 资源上限与错误码

- 原子槽表上限 `MAX_ATOMIC_SLOTS = 256`；受控 worker 线程句柄上限 `MAX_THREAD_HANDLES = 16`。
- 句柄携带 generation 校验；非法/已释放句柄返回 `ERR_INVALID_HANDLE (-2)`，池满返回 `ERR_BUDGET (-9)`，超时返回 `ERR_TIMEOUT (-11)`，缺权返回 `ERR_UNAUTHORIZED (-1)`。
- `atomic_wait(ah, expected, timeout_ms)`：被唤醒返回 `0`，当前值不等于 `expected` 立即返回 `1`，超时返回 `-11`。

## 3. 跨端实现

- **AV（`av-core`）**：`std::sync::atomic::AtomicI32 (SeqCst)` + `Mutex<u64>/Condvar` + `std::thread::spawn`，会话 `cleanup`/`Drop` 保证未释放句柄全部 join 回收。
- **AC Windows（`pio_1147.rs`）**：`#![no_std]` 静态槽表 + `kernel32.dll`（`GetCurrentThreadId`、`SwitchToThread`、`GetSystemInfo`、`CreateThread`、`AcquireSRWLockExclusive`/`ReleaseSRWLockExclusive`、`SleepConditionVariableSRW`/`WakeConditionVariable`/`WakeAllConditionVariable`）。
- **AC Linux（`pio_linux.rs`）**：`#![no_std]` 静态槽表 + x86_64 裸 syscall（`SYS_GETTID`、`SYS_SCHED_GETAFFINITY`、`SYS_SCHED_YIELD`、`SYS_FUTEX` `FUTEX_WAIT_PRIVATE`/`FUTEX_WAKE_PRIVATE`、`SYS_CLONE` `CLONE_CHILD_CLEARTID`、`SYS_MMAP`/`SYS_MUNMAP`）。
