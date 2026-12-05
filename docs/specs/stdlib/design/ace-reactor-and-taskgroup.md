# ACE 异步 I/O 反应器与结构化任务组规范（PLAN-1234）

> **状态**：已验证交付（PLAN-1234，`master` 已合入）；覆盖零 OS 纯 Auto 事件反应器 `std.reactor`、结构化任务组 `std.taskgroup` 与按需宿主网络多路复用 `std.netpoll`。

## 1. 纯 Auto 零 OS 调度核心（L2 `asm`）

1. **`std.reactor`（`stdlib/ace/asm/reactor.at`）**：
   - 事件掩码：`REACTOR_READ=1`、`REACTOR_WRITE=2`、`REACTOR_ERR=4`、`REACTOR_HUP=8`、`REACTOR_TIMER=16`、`REACTOR_CANCEL=32`。
   - 源登记与定时器：`reactor_new`、`reactor_register`、`reactor_modify`、`reactor_deregister`、`reactor_add_timer`、`reactor_cancel_timer`、`reactor_next_deadline_ms`、`reactor_inject_ready`、`reactor_tick`、`reactor_active_sources`、`reactor_active_timers`。
   - 零 `sys.*` 导入：可直接在 `AV` / `AC` / `A2R` 与裸机 profile 独立编译运行。
2. **`std.taskgroup`（`stdlib/ace/asm/taskgroup.at`）**：
   - 状态机：`TASK_PENDING=0`、`TASK_READY=1`、`TASK_RUNNING=2`、`TASK_DONE=3`、`TASK_FAILED=4`、`TASK_CANCELLED=5`。
   - 结构化取消：基于 `std.cancel.CancelScope` 树（`tg_new` 创建子作用域），支持 `cancel_on_error` 失败自动取消组作用域并级联标记未完成任务为 `TASK_CANCELLED`（`tg_fail` / `tg_cancel_all` / `tg_sync_cancel`）。

## 2. 按需宿主网络多路复用（L1 `sys`，opt-in）

- **宿主原语**：`net_poll_ready(region, count, timeout_ms) -> int`（`CAP_NET_READ = "platform.net.read"`）。
  - `region` 布局：每项 12 字节小端 `[handle: i32, events: i32, revents: i32]`，上限 `64` 项。
  - Win32 由 `WSAPoll`（`av-core` `Win32PlatformIo` 与 `collections-runtime/pio_net.rs`）实现；Linux 由 `SYS_POLL`（`av-core` `LinuxPlatformIo` 与 `pio_linux_net.rs`）实现。
- **按需装配隔离**：`std.netpoll`（`sysplat_netpoll.at` + `netpoll.at`）通过 `stdlib_netpoll_files()` 仅在消费方提及 `std.netpoll` 时注入，非网络 `std.sys` 程序不继承 `platform.net.read`。
