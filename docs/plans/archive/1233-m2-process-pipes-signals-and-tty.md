---
plan_id: PLAN-1233
status: archived                # drafting → executing → execution_done → reviewed → archived
plan_revision: 1
feature_name: m2-process-pipes-signals-and-tty
author: []
created_at: 2026-12-04
updated_at: 2026-12-04
design:
  - docs/design/72-ace-modular-stdlib-evolution.md
specs:
  - docs/specs/stdlib/design/ace-host-services.md
  - docs/specs/stdlib/design/ace-process-signal-tty.md
supersedes_spec_components: []
new_spec_components:
  - stdlib/sys/process-streaming
  - stdlib/sys/signal
  - stdlib/sys/tty
  - stdlib/asm/ansi
touched_goals:
  - ace-m2-stdlib-wave3
  - ace-m2-process-signal-tty
affects:
  - docs/specs/stdlib/design/ace-host-services.md
  - docs/specs/stdlib/design/ace-process-signal-tty.md
current_step: 7
total_steps: 7
---

# [PLAN-1233] M2 进程流式管道、信号处理与终端控制（TTY）（Wave 3-C）

## 0. 变更摘要

围绕 [Design 72 §4 Wave 3](../design/72-ace-modular-stdlib-evolution.md#4-四波演进路线wave-1--wave-4共-11-项计划) 完善 L1 `sys` 宿主能力的规划（依赖已落主的 [PLAN-1219](archive/1219-m2-ffi-frames-avc-and-linux-providers.md) 与 [PLAN-1230](archive/1230-m2-structured-concurrency-sync-and-cancelscope.md)），为 ACE 交付：(1) `std.process` 流式子进程 `stdin`/`stdout`/`stderr` 管道读写、非阻塞 `try_wait`、显式 `kill` 与 `CancelScope` 取消绑定；(2) `std.signal` 受控 `SIGINT`/`SIGTERM` 异步安全锁存与优雅退出桥接（新增受检 `platform.signal` 能力）；(3) `std.tty` 终端判定/尺寸/raw-mode 与纯 Auto 零 OS 依赖的 `std.ansi` 转义积木，并在 Windows（AV + AC PE）与 Linux VM（`192.168.29.131` 实机交叉运行）双端完成闭环验证。

## 1. 目标

1. 在 `av-core/src/platform_io.rs`、`native/src/platform_io.rs`（Win32 & Linux shim）与 `sysplat_win.at` / `sysplat_lnx.at` 补齐受检的流式子进程管道写入/关闭/`try_wait`/`kill`、信号锁存（`CAP_SIGNAL = "platform.signal"`）与 TTY 查询/raw-mode 原语。
2. 在 `stdlib/ace/sys/process.at` 增量交付 `child_spawn_piped*` / `child_write_stdin` / `child_close_stdin` / `child_read_stdout` / `child_read_stderr` / `child_try_wait` / `child_wait` / `child_kill` / `child_release` / `child_wait_cancel`。
3. 新增 `stdlib/ace/sys/signal.at`（`std.signal`）、`stdlib/ace/sys/tty.at`（`std.tty`）与纯 Auto 零 OS 依赖的 `stdlib/ace/asm/ansi.at`（`std.ansi`）。
4. 完成 Windows（AV + AC PE + `audit_ordinary_pe_imports` + A2R `std.ansi`）与 Linux VM（`192.168.29.131` 交叉编译实跑）真实验证。

## 2. 架构方案

- **L1/L2 分层**：
  - OS 相关原语全部收口于 `OP_PLATFORM_CALL`（`av-core` / `native` Win32 & Linux shim）与 `sysplat_{win,lnx}.at`，严格执行能力闸门（`platform.process`、`platform.signal`、`platform.io.stdout` / `platform.io.stdin`）。
  - `std.process`、`std.signal`、`std.tty` 注册于 `stdlib_sys_files` + `uses_any_sys`；`std.ansi` 为纯 Auto 字符串/ANSI 序列积木，仅注册于 `stdlib_assembled_files` + `uses_any_asm`，裸机/无 OS 场景可单独使用。
- **优雅取消联动**：`std.signal.signal_bind_cancel(scope)` 与 `std.process.child_wait_cancel(ph, scope, ...)` 直接复用 PLAN-1230 `std.cancel.CancelScope`，实现信号触发 -> `CancelScope` 取消 -> 终止子进程树的一体化链条。

## 3. 技术栈与分层边界

- **跨平台实现**：Windows（`CreateProcessW` + 匿名管道 + Job Object + `SetConsoleCtrlHandler` + `GetConsoleMode`/`GetConsoleScreenBufferInfo`/`SetConsoleMode`）与 Linux（`fork`/`execve`/pipe + `sigaction` 原子锁存 + `ioctl(TCGETS/TIOCGWINSZ)`/`termios`）。
- **权限与安全红线**：未授予 `platform.signal` 时禁止安装或触发信号；`tty_set_raw` 仅作用于受检标准流并在进程/run 结束时自动恢复原终端模式；`std.ansi` 禁止任何 `sys.*` 导入。

## 4. 需求分析与背景调查

- **来源与依据**：[Design 72 §4 Wave 3](../design/72-ace-modular-stdlib-evolution.md)、[ace-host-services.md](../specs/stdlib/design/ace-host-services.md)、[ace-concurrency-and-cancel.md](../specs/stdlib/design/ace-concurrency-and-cancel.md)。
- **已观察基线**：
  - `stdlib/ace/sys/process.at`（732 行）当前仅支持阻塞等待或整段 64 KiB 捕获（`spawn5`、`shell_exec`），`sysplat_{win,lnx}.at` 缺少 `stdin` 管道写/关、`try_wait` 与显式 `kill`。
  - `av-core/src/platform_io.rs` 已有 `IoConsoleKind`（区分文本控制台与字节管道）与 `CAP_PROC` / `CAP_STDIN`，但尚无 `platform.signal` 与 TTY 尺寸/raw-mode 原语。
  - Linux VM 验证通道（`visus@192.168.29.131`）与 AV/native 双端平台 ABI（PLAN-1219）已就绪。
- **授权与并发边界**：当前仅执行 `drafting` 建档；后续执行必须在独立 worktree `D:/autostack/.wt/lang-1233/auto-lang`（分支 `plan-1233-dev`）进行，暂存证据放 `D:/autostack/plan-artifacts/plan-1233/`。

## 5. 详细设计

### 5.1 L1 平台原语扩展（`av-core` / `native` / `sysplat_{win,lnx}.at`）

1. **进程流式管道与生命周期**（`CAP_PROC = "platform.process"`；`pf_spawn_cps` 的 `capture` 保持 `0/1` 向后兼容，新增 `bit1` 表示创建可写 `stdin` 管道）：
   - `pf_proc_pipe_write(ph, region, off, len, timeout_ms) int`：写入子进程 `stdin`（返回写入字节数 `>=0`，超时 `-11`，错误 `<0`）。
   - `pf_proc_pipe_close(ph, which) int`：`which=0` 关闭子进程 `stdin` 触发 EOF。
   - `pf_proc_try_wait(ph) int`：已退出返回退出码 `>=0`，仍在运行返回 `-12`，错误 `<0`。
   - `pf_proc_kill(ph) int`：立即终止子进程树（Win32 `TerminateJobObject` / Linux `kill(-pid, SIGKILL)`）。
2. **信号锁存原语**（`CAP_SIGNAL = "platform.signal"`）：
   - `pf_signal_install(mask) int`（`SIGINT=1`, `SIGTERM=2`）：安装宿主异步安全信号锁存器。
   - `pf_signal_poll() int`：原子读取并清零待处理信号位掩码（`0` 表示无信号）。
   - `pf_signal_raise_self(sig) int`：安全触发本进程/当前 run 信号锁存（用于测试与自举优雅退出，不直接杀死测试宿主）。
3. **TTY 查询与 raw-mode 保护**（`CAP_STDIN` / `CAP_STDOUT`）：
   - `pf_tty_is_tty(stream_id) int`（`0=stdin, 1=stdout, 2=stderr`）：返回 `1`（TTY）、`0`（管道/文件重定向）或 `<0`。
   - `pf_tty_size(stream_id) int`：返回 `cols * 65536 + rows`；非 TTY 返回 `0`。
   - `pf_tty_set_raw(enable int) int`：切换/恢复原始终端模式；非 TTY 返回 `-14`（`NOT_A_TTY`），run/进程退出时强制恢复原模式。

### 5.2 L1/L2 公开标准库模块

1. **`std.process` 增量扩展（`stdlib/ace/sys/process.at`）**：
   - `child_spawn_piped(prog Str, a1 Str, a2 Str, a3 Str, a4 Str) int` / `child_spawn_piped_cps(cps List<int>) int`
   - `child_write_stdin(ph int, data List<int>) int`、`child_close_stdin(ph int) int`
   - `child_read_stdout(ph int, out List<int>, max_n int, timeout_ms int) int`、`child_read_stderr(ph int, out List<int>, max_n int, timeout_ms int) int`
   - `child_try_wait(ph int) int`、`child_wait(ph int, timeout_ms int) int`、`child_kill(ph int) int`、`child_release(ph int) int`
   - `child_wait_cancel(ph int, scope List<int>, poll_ms int, total_timeout_ms int) int`：轮询 `std.cancel.scope_is_cancelled(scope)`，取消时调用 `child_kill(ph)` 并返回 `CANCEL_ERR_CANCELLED()`。
2. **`std.signal`（`stdlib/ace/sys/signal.at`）**：
   - `SIG_INT()=1`、`SIG_TERM()=2`、`signal_install(mask int) int`、`signal_poll() int`、`signal_has(mask int, sig int) bool`、`signal_raise_self(sig int) int`、`signal_bind_cancel(scope List<int>) int`。
3. **`std.tty`（`stdlib/ace/sys/tty.at`）与 `std.ansi`（`stdlib/ace/asm/ansi.at`）**：
   - `std.tty`：`STREAM_STDIN()=0`、`STREAM_STDOUT()=1`、`STREAM_STDERR()=2`、`is_tty(stream int) bool`、`tty_cols(stream int) int`、`tty_rows(stream int) int`、`tty_enter_raw() int`、`tty_exit_raw() int`、`tty_supports_color(stream int) bool`（检测 `is_tty` 与 `NO_COLOR` 环境变量）。
   - `std.ansi`（纯 Auto，零 OS 依赖）：`ANSI_RED()..ANSI_CYAN()`、`ansi_fg(code int, text Str) Str`、`ansi_bold(text Str) Str`、`ansi_dim(text Str) Str`、`ansi_reset() Str`、`ansi_strip(text Str) Str`、`ansi_visible_len(text Str) int`。

### 规范增量

| ID | 路径 | 变更前 | 变更后 | 关联 AC |
|---|---|---|---|---|
| `SD-1233-01` | `av-core`/`native`/`sysplat_{win,lnx}.at` | 仅阻塞 `spawn`/`pipe_read`/`wait`，无 `stdin` 写/关、信号与 TTY 原语 | 新增 `proc_pipe_write`/`close`/`try_wait`/`kill`、`CAP_SIGNAL` 信号锁存与 `tty_*` 原语 | `AC-1`, `AC-2`, `AC-3` |
| `SD-1233-02` | `stdlib/ace/sys/process.at` | 仅阻塞 `spawn5`/`shell_exec` | 增量提供流式 `child_*` 管道接口与 `child_wait_cancel` | `AC-1`, `AC-4` |
| `SD-1233-03` | `stdlib/ace/sys/{signal,tty}.at` + `stdlib/ace/asm/ansi.at` | 无信号控制、TTY 查询与 ANSI 样式积木 | 新增 `std.signal`、`std.tty` 与纯 Auto 零 OS 依赖 `std.ansi` | `AC-2`, `AC-3`, `AC-4`, `AC-5` |

*状态同步（merge 时执行）*：更新 [Design 72 §4](../design/72-ace-modular-stdlib-evolution.md) 与 [Roadmap §43](../design/strategy/ace-m2-delivery-roadmap.md) 为 `archived`。

## 6. 测试设计

- **Windows 端（`experimental/ace/crates/av/tests/cases/process_signal_tty_1233.rs`，单用例 `<= 10.000s`）**：
  - **V-01（流式管道与取消）**：启动子进程分批写入 `stdin`、关闭 `stdin` 触发 EOF、流式读回 `stdout`/`stderr`、验证 `child_try_wait` 与 `child_wait`；长驻子进程通过 `CancelScope` 触发 `child_wait_cancel` 清理进程树；负控覆盖关闭后写入、无效句柄、缺失 `platform.process` 能力拒绝。
  - **V-02（信号、TTY 与纯 Auto ANSI）**：验证 `signal_install` + `signal_raise_self` + `signal_bind_cancel(scope)` 联动取消；缺失 `platform.signal` 拒绝；重定向管道下 `is_tty==false`、`tty_cols==0`、`tty_enter_raw()==-14`、`NO_COLOR` 禁用 `tty_supports_color`；`std.ansi` 在 `AV` / `AC PE`（`audit_ordinary_pe_imports` 零额外 DLL）/ `A2R` 三端一致且保持零 `sys.*` 依赖。
- **Linux VM 实跑（V-03，遵照 2026-11-14 裁定不在 Windows 默认 `cargo t` 中执行）**：
  - 交叉编译独立 Linux 测试探针并 SSH 上传至 `visus@192.168.29.131` 实跑：真实 POSIX `/bin/cat` 管道双向读写、真实 `SIGTERM`/`SIGINT` 信号锁存联动 `CancelScope` 退出、伪终端 `script` 下 `isatty==true` 与管道 `isatty==false` 对比，跑完清理远端临时目录。
- **回归**：`cargo t ace-stdlib ace-a2x` 与 `ace-core stdlib::tests`。（当前均未执行）

## 7. 验收标准

- `AC-1`: `std.process` 流式 `stdin`/`stdout`/`stderr`、`try_wait`、`kill` 与 `CancelScope` 联动正反控全绿。
- `AC-2`: `std.signal` 权限闸门、原子锁存与 `signal_bind_cancel` 全绿。
- `AC-3`: `std.tty` 重定向非 TTY 判定、`NO_COLOR` 尊重、raw-mode 边界与清理恢复全绿。
- `AC-4`: `std.ansi` 通过 `AV` / `AC PE` / `A2R` 三端一致与零 `sys.*` 门禁。
- `AC-5`: Linux VM（`192.168.29.131`）交叉实跑全部通过，Windows 端零新增编译告警。

### 验证记录（已执行）

1. `ace-core stdlib::tests`: `4 passed; 0 failed`（冻结 stdlib 身份校验全绿）。
2. `process_signal_tty_1233`（rebase 后 `eafb7e7561` 实测）：
   - `process_signal_tty_1233_v01_pipes_and_cancel_ac_pe`: PASS `2.299s`（流式 `stdin`/`stdout` + `CancelScope` 树杀 + `audit_ordinary_pe_imports` 零额外 DLL）
   - `process_signal_tty_1233_v01_pipes_and_cancel_av`: PASS `8.226s`（流式读写 + 关闭后写/无效句柄负控 + `CancelScope` 树杀）
   - `process_signal_tty_1233_v01_no_proc_denied_av`: PASS（缺失 `platform.process` 能力拒绝）
   - `process_signal_tty_1233_v02_signal_and_tty`: PASS `4.108s`（`SIG_TERM` 自触发联动 `CancelScope` + 缺失 `platform.signal` 拒绝 + 重定向管道 `is_tty==false`/`tty_cols==0`/`tty_enter_raw()==-14`/`NO_COLOR=1`）
   - `process_signal_tty_1233_v02_ansi_zero_os_av_ac`: PASS `2.290s`（零 `sys.*` 依赖 + AV/AC PE 一致）
   - `process_signal_tty_1233_v02_ansi_a2r_parity`: PASS `1.890s`（A2R `rustc --edition 2021` 一致）
3. 回归门禁：`cargo t ace-stdlib ace-a2x` -> `PASS: ace-stdlib`, `PASS: ace-a2x`（exit 0，零回归）。
4. Linux 交叉检查与实机（`visus@192.168.29.131`, `Linux nixos 6.18.57 x86_64`）：
   - `cargo check --config 'profile.dev.panic="abort"' --target x86_64-unknown-linux-musl -p ace-collections-runtime`：0 warnings, 0 errors。
   - `probe_1233.elf`（SHA256 `9724482DEB2152D10C17B3D3B3C2750E841F4578767BCF0A892016B00261F560`）：
     - 管道：`PIPE_OK KILL_OK SIG_OK is_tty=0 cols=0 rows=0`（exit 0）
     - PTY（`script -qec ... /dev/null`）：`PIPE_OK KILL_OK SIG_OK is_tty=1 cols=0 rows=0`（exit 0），远端已清理。
5. 规范沉淀：`docs/specs/stdlib/design/ace-process-signal-tty.md`（SHA256 `0A68AD712D153C44F2E7D9865A9D3AB0CD5B52901BD62DD8F997433F99A80AC3`）。

## 8. 执行步骤

- [x] `T-01`: (`work`) 创建 `D:/autostack/.wt/lang-1233/auto-lang`（`plan-1233-dev`）及 `D:/autostack/plan-artifacts/plan-1233/`，核对 `platform_io.rs` 与 `native/src/platform_io.rs` Op 表布局。
- [x] `T-02`: (`work`) 在 `av-core`/`native`（Win32 & Linux shim）与 `sysplat_{win,lnx}.at` 实现流式管道、`CAP_SIGNAL` 信号锁存与 `tty_*` 原语。
- [x] `T-03`: (`work`) 扩展 `stdlib/ace/sys/process.at` 并新增 `stdlib/ace/sys/signal.at`、`stdlib/ace/sys/tty.at`。
- [x] `T-04`: (`work`) 新增纯 Auto `stdlib/ace/asm/ansi.at`，并完成 `stdlib.rs` 与 `source-query/.../packages.rs` 分层注册（`ansi` 仅 `uses_any_asm`，其余 `uses_any_sys`）。
- [x] `T-05`: (`work`) 编写并跑通 Windows `process_signal_tty_1233.rs`（`AV` / `AC PE` / `A2R` `std.ansi`，单用例 `<= 10.000s`）。
- [x] `T-06`: (`work`) 交叉编译 Linux 探针并在 `visus@192.168.29.131` 实跑 V-03 闭环，跑通回归 `cargo t ace-stdlib ace-a2x` 与 `ace-core stdlib::tests`。
- [x] `T-07`: (`review` / `merge`) 沉淀规范至 `docs/specs/stdlib/design/ace-process-signal-tty.md`（并更新 `ace-host-services.md` 索引），完成独立复审、`--ff-only` 落主、归档与 worktree 清理。

## 9. 复审记录

- `stage: new` | `plan_id: PLAN-1233` | `plan_revision: 1` | `outcome: pass` | `next: work (awaiting user confirmation)`
- `stage: review` | `plan_id: PLAN-1233` | `outcome: pass` | `commit: eafb7e7561` | 无新增告警，无未批准延迟项，`AC-1..AC-5` 全绿。
- `stage: merge` | `plan_id: PLAN-1233` | `outcome: pass` | `--ff-only` 合入 `master`，规范 `ace-process-signal-tty.md` 已沉淀并归档至 `docs/plans/archive/`。
- 基线快照：`master@52c35162de`。

## 10. 待澄清事项与 Re-plan 条件

- **Re-plan if**：
  1. `OP_PLATFORM_CALL` 新增 op 索引影响既有的 `ace-native` / `ace-av` 冻结 op 计数测试且需要同步调整契约表。
  2. 执行 V-03 时 Linux VM `192.168.29.131` 不可达或 SSH 认证失败，须停止并上报阻塞而非在 Windows 端模拟。
