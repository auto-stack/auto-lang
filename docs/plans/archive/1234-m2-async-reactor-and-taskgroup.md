---
plan_id: PLAN-1234
status: archived                # drafting → executing → execution_done → reviewed → archived
plan_revision: 1
feature_name: m2-async-reactor-and-taskgroup
author: []
created_at: 2026-12-05
updated_at: 2026-12-05
design:
  - docs/design/72-ace-modular-stdlib-evolution.md
specs:
  - docs/specs/stdlib/design/ace-reactor-and-taskgroup.md
  - docs/specs/stdlib/design/ace-concurrency-and-cancel.md
supersedes_spec_components: []
new_spec_components:
  - stdlib/asm/reactor
  - stdlib/asm/taskgroup
  - stdlib/sys/netpoll
touched_goals:
  - ace-m2-stdlib-wave4
  - ace-m2-reactor-taskgroup
affects:
  - docs/specs/stdlib/design/ace-reactor-and-taskgroup.md
  - docs/specs/stdlib/design/ace-concurrency-and-cancel.md
current_step: 7
total_steps: 7
---

# [PLAN-1234] M2 异步 I/O 反应器与结构化任务组（Wave 4-A）

## 0. 变更摘要

围绕 [Design 72 §4 Wave 4](../design/72-ace-modular-stdlib-evolution.md#4-四波演进路线wave-1--wave-4共-11-项计划)（依赖已落主的 [PLAN-1230](archive/1230-m2-structured-concurrency-sync-and-cancelscope.md) 与 [PLAN-1233](archive/1233-m2-process-pipes-signals-and-tty.md)），为 ACE 标准库交付：(1) L2 纯 Auto 零 OS 依赖的事件反应器状态机 `std.reactor`（fd/句柄兴趣登记、TimerWheel 截止调度与事件分发）与结构化任务组 `std.taskgroup`（联动 `std.cancel.CancelScope`，支持 `cancel_on_error` 失败联动取消）；(2) L1 按需宿主多路复用原语 `net_poll_ready`（`av-core` / `native` / Win32 `WSAPoll` / Linux `SYS_POLL`）与 opt-in 模块 `std.netpoll`。

## 1. 目标

1. 新增纯 Auto 零 OS 依赖的 `stdlib/ace/asm/reactor.at`（`std.reactor`）与 `stdlib/ace/asm/taskgroup.at`（`std.taskgroup`），注册于 `stdlib_assembled_files` + `uses_any_asm`。
2. 新增受检网络多路复用平台原语 `net_poll_ready`（`CAP_NET_READ = "platform.net.read"`），在 `core` / `av-core` / `native` / `collections-runtime`（Win32 `WSAPoll` & Linux `SYS_POLL`）实现，并封装为按需装配模块 `stdlib/ace/sys/netpoll.at`（`stdlib_netpoll_files`）。
3. 完成 Windows（AV + AC PE + A2R `std.reactor`/`std.taskgroup` + 真实 loopback TCP `std.netpoll`）与 Linux VM（`192.168.29.131` `mn_pio_net_poll_ready` 实跑）验证。

## 2. 架构方案

- **零 OS 纯调度核心 + 按需宿主轮询**：`std.reactor` 与 `std.taskgroup` 完全以纯 Auto 值列表实现（零 `sys.*` 依赖），可在裸机/AV/AC/A2R 独立测试定时器、就绪队列与失败传播；真实 OS Socket 多路复用通过 `std.netpoll`（仅当代码提及 `std.netpoll` 时注入，不污染非网络消费者）桥接宿主 `WSAPoll` / `poll`。
- **结构化取消联动**：`TaskGroup` 绑定 `std.cancel` `CancelScope` 树节点；任一子任务 `tg_fail`（当 `cancel_on_error=true`）或 `tg_sync_cancel` 触发时自动取消组作用域并级联标记未完成任务为 `TASK_CANCELLED`。

## 3. 验收标准

- `AC-1`: `std.reactor` 源注册/修改/注销、定时器有序触发与 `reactor_next_deadline_ms` 在 AV / AC PE / A2R 三端一致且零 `sys.*` 依赖。
- `AC-2`: `std.taskgroup` 任务生命周期、`cancel_on_error` 联动 `CancelScope` 与 `tg_first_error` / `tg_is_settled` 在 AV / AC PE / A2R 一致。
- `AC-3`: `std.netpoll`（`net_poll_ready`）在 AV 与 AC PE 真实 loopback TCP 读写就绪及超时、缺权拒绝（`platform.net.read`）全绿，`audit_ordinary_net_pe_imports` 无越界 DLL。
- `AC-4`: Linux VM（`192.168.29.131`）交叉编译实跑 `mn_pio_net_poll_ready` 真实 loopback TCP 就绪检测通过。
- `AC-5`: `ace-core stdlib::tests` 与 `cargo t ace-stdlib ace-a2x` 零回归、零新增告警。

### 验证记录（已执行）

1. `ace-core stdlib::tests`：`4 passed; 0 failed`。
2. `reactor_taskgroup_1234`（rebase 后 `82f1fdcfea` 实测）：
   - `reactor_taskgroup_1234_v01_reactor_taskgroup_a2r`：PASS `1.172s`（A2R `rustc --edition 2021`）
   - `reactor_taskgroup_1234_v01_reactor_taskgroup_av_ac`：PASS `1.649s`（零 `sys.*` + AV + AC PE `audit_ordinary_pe_imports`）
   - `reactor_taskgroup_1234_v02_netpoll_loopback_ac_pe`：PASS `1.275s`（真实 loopback TCP + `audit_ordinary_net_pe_imports`）
   - `reactor_taskgroup_1234_v02_netpoll_loopback_av`：PASS `2.274s`（真实 loopback TCP + `platform.net.read` 缺权拒绝）
3. `cargo t ace-stdlib ace-a2x`：`PASS: ace-stdlib`、`PASS: ace-a2x`（exit 0，零回归）。
4. Linux VM（`visus@192.168.29.131`）：`cargo check --config 'profile.dev.panic="abort"' --target x86_64-unknown-linux-musl -p ace-collections-runtime` 0 warnings；`probe_1234.elf`（SHA256 `C471D93F3B612A5B665020F6726F1AEC487D6799A622AEC8AD8106EAADE5A3AA`）输出 `NETPOLL_LINUX_OK port=39613`（exit 0），远端已清理。
5. 规范沉淀：`docs/specs/stdlib/design/ace-reactor-and-taskgroup.md`（SHA256 `DA344794F0E6BFB5A880614B459FE44B489C2ACCB19DC002E363E1CE614AC3F7`）。

## 4. 执行步骤

- [x] `T-01`: (`work`) 创建 `D:/autostack/.wt/lang-1234/auto-lang`（`plan-1234-dev`）及 `D:/autostack/plan-artifacts/plan-1234/`。
- [x] `T-02`: (`work`) 在 `core`/`av-core`/`native`/`collections-runtime`（Win32 `WSAPoll` + Linux `SYS_POLL`）实现 `net_poll_ready`。
- [x] `T-03`: (`work`) 新增纯 Auto `stdlib/ace/asm/reactor.at` 与 `stdlib/ace/asm/taskgroup.at`。
- [x] `T-04`: (`work`) 新增 opt-in `stdlib/ace/sys/sysplat_netpoll.at` + `stdlib/ace/sys/netpoll.at` 并完成分层注册。
- [x] `T-05`: (`work`) 编写并跑通 Windows `reactor_taskgroup_1234.rs`（AV / AC PE / A2R + 真实 loopback `netpoll`，单用例 `<= 10.000s`）。
- [x] `T-06`: (`work`) 交叉编译 Linux 探针并在 `visus@192.168.29.131` 实跑 `mn_pio_net_poll_ready`，跑通回归 `cargo t ace-stdlib ace-a2x` 与 `ace-core stdlib::tests`。
- [x] `T-07`: (`review` / `merge`) 沉淀规范至 `docs/specs/stdlib/design/ace-reactor-and-taskgroup.md`（并更新 `ace-concurrency-and-cancel.md` 索引），完成独立复审、`--ff-only` 落主、归档与 worktree 清理。

## 5. 复审记录

- `stage: new` | `plan_id: PLAN-1234` | `plan_revision: 1` | `outcome: pass`
- `stage: review` | `plan_id: PLAN-1234` | `outcome: pass` | `commit: 82f1fdcfea` | 备注：实际能力常量复用既有 `CAP_NET_READ = "platform.net.read"`。
- `stage: merge` | `plan_id: PLAN-1234` | `outcome: pass` | `--ff-only` 合入 `master`，规范已沉淀并归档至 `docs/plans/archive/`。
