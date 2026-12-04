# ACE 进程流式管道、信号控制与终端（TTY / ANSI）规范（PLAN-1233）

> **状态**：已验证交付（PLAN-1233，`master` 已合入）；覆盖 `std.process` 流式管道与 `CancelScope` 联动、`std.signal`（`CAP_SIGNAL = "platform.signal"`）、`std.tty` 与纯 Auto 零 OS 依赖的 `std.ansi`。

## 1. 宿主原语与能力边界

1. **进程流式管道（`CAP_PROC = "platform.process"`）**：
   - `proc_spawn_piped_w16` / `proc_spawn_piped_bytes`：等价于 `mode = 3`（`capture stdout/stderr` + `stdin` 匿名写管道）。Win32 使用 `CreateJobObjectW` + `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` + `CreatePipe`；Linux 使用 `pipe2(..., O_CLOEXEC)` + `fork` + `setpgid(0, 0)` + `dup2` + `execve`。
   - `proc_pipe_write(ph, region, off, len, timeout_ms) -> int`：写入子进程 `stdin`（受 `MAX_PLATFORM_CALL_BYTES` 与 `MAX_PLATFORM_RUN_BYTES` 预算限制）。
   - `proc_pipe_close(ph, which) -> int`：`which=0` 关闭子进程 `stdin` 写端并置零槽位，触发子进程 EOF；已关闭或 `which!=0` 返回 `ERR_INVALID_VALUE (-7)`。
   - `proc_try_wait(ph) -> int`：已退出返回退出码 `>=0`（POSIX 信号终止返回 `-sig`），仍在运行返回 `ERR_STILL_RUNNING (-12)`。
   - `proc_kill(ph) -> int`：关闭 `stdin` 写端并立即终止进程树（Win32 `TerminateJobObject` / Linux `kill(-pgid, SIGKILL)` + `wait4`）。
2. **受控信号锁存（`CAP_SIGNAL = "platform.signal"`，opt-in 按需装配）**：
   - 仅当消费方代码提及 `std.signal` 时，由 `stdlib_signal_files()`（`sysplat_sig.at` + `signal.at`）注入，确保未声明 `platform.signal` 的普通 `std.sys` 程序不被强加该能力需求。
   - `signal_install(mask)`（`SIG_INT=1`, `SIG_TERM=2`）、`signal_poll()`（原子读清待处理掩码）、`signal_raise_self(sig)`（AV 与 Win32 AC 原子锁存，Linux AC 真实 `getpid` + `kill`）。
3. **终端控制（`CAP_STDOUT` / `CAP_STDIN`）**：
   - `tty_is_tty(stream_id)`、`tty_size(stream_id)`（`cols * 65536 + rows`，非 TTY 返回 `0`）、`tty_set_raw(enable)`（非 TTY 返回 `ERR_NOT_A_TTY (-14)`；Win32 与 Linux `termios` 均保存原模式并在 `Drop`/退出时恢复）。

## 2. L1/L2 标准库公开契约

- **`std.process`（`stdlib/ace/sys/process.at`）**：
  - `child_spawn_piped(prog, a1, a2, a3, a4)` / `child_spawn_piped_cps(cps)`
  - `child_write_stdin(ph, data)`、`child_close_stdin(ph)`、`child_read_stdout(ph, out, max_n, timeout_ms)`、`child_read_stderr(ph, out, max_n, timeout_ms)`
  - `child_try_wait(ph)`、`child_wait(ph, timeout_ms)`、`child_kill(ph)`、`child_release(ph)`
  - `child_wait_cancel(ph, tree, scope_id, poll_ms, total_timeout_ms)`：轮询 `std.cancel.scope_is_cancelled(tree, scope_id)`，取消即调用 `child_kill(ph)` 并返回 `CANCEL_ERR_CANCELLED() (-18)`。
- **`std.signal`（`stdlib/ace/sys/signal.at`）**：`SIG_INT()`、`SIG_TERM()`、`signal_install`、`signal_poll`、`signal_has`、`signal_raise_self`、`signal_bind_cancel(tree, scope_id)`。
- **`std.tty`（`stdlib/ace/sys/tty.at`）**：`STREAM_STDIN/STDOUT/STDERR()`、`TTY_ERR_NOT_A_TTY() (-14)`、`is_tty`、`tty_cols`、`tty_rows`、`tty_enter_raw`、`tty_exit_raw`、`tty_supports_color`（同时检查 `is_tty` 与 `NO_COLOR` 环境变量）。
- **`std.ansi`（`stdlib/ace/asm/ansi.at`，纯 Auto 零 OS 依赖）**：`ANSI_RED..ANSI_CYAN`、`ansi_reset`、`ansi_fg`、`ansi_bold`、`ansi_dim`、`ansi_strip`、`ansi_visible_len`，仅注册于 `stdlib_assembled_files` + `uses_any_asm`，不拉取任何 `sys.*` 模块，AV / AC PE / A2R 三端逐值一致。
