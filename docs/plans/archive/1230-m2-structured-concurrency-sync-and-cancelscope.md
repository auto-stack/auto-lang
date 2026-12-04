---
plan_id: PLAN-1230
status: archived               # drafting → executing → execution_done → reviewed → archived
plan_revision: 1
feature_name: m2-structured-concurrency-sync-and-cancelscope
author: []
created_at: 2026-12-04
updated_at: 2026-12-04
design:
  - docs/design/72-ace-modular-stdlib-evolution.md
specs:
  - docs/specs/stdlib/design/ace-storage-allocation.md
  - docs/specs/stdlib/design/ace-byte-stream-io.md
  - docs/specs/stdlib/design/ace-concurrency-and-cancel.md
supersedes_spec_components: []
new_spec_components:
  - stdlib/asm/cancel
  - stdlib/asm/sync
touched_goals:
  - ace-m2-stdlib-wave2
  - ace-m2-structured-concurrency
affects:
  - docs/specs/stdlib/design/ace-concurrency-and-cancel.md
current_step: 7
total_steps: 7
---

# [PLAN-1230] M2 结构化取消（CancelScope/Deadline）与可组合同步原语（Mutex/RwLock/Condvar/Channel）

## 0. 变更摘要

在 `std.memstorage`（[PLAN-1220](archive/1220-m2-storage-and-composable-io.md)）与 `std.bytestream` 拆半单调截止点模型之上，新增 L2 纯 Auto 结构化取消树 `std.cancel`（`CancelScope` 父子级联取消、收紧型 `Deadline` 继承）与 L2 纯 Auto 可组合同步原语 `std.sync`（`Mutex`、`RwLock`、`Condvar`、基于 `FixedStorage` 有界环的 `Channel`，支持 close-and-drain 与取消/超时中止），零 OS 导入并兼容 `AV`、`AC`（独立 PE）与 `A2R` 三端。

## 1. 目标

1. 交付 `stdlib/ace/asm/cancel.at`（`std.cancel`），实现结构化取消树（父取消自动级联全部子孙、子取消绝不反向污染父节点或兄弟节点）及单调 `(lo, hi)` 截止点算术。
2. 交付 `stdlib/ace/asm/sync.at`（`std.sync`），提供确定性协同 `Mutex`、`RwLock`（写优先防饿死）、`Condvar` 与基于 `std.memstorage` 有界环的 `Channel`。
3. 跑通取消传播、并发互斥/读写/条件通知/有界通道排空测试，并通过裸机零 `sys.*` 与三端一致门禁。

## 2. 架构方案

- **零 OS 协同状态机内核**：`std.cancel` 零导入、`std.sync` 仅导入 `std.memstorage` 与 `std.cancel`，可在无 OS 线程调度器的 `AV`、裸机单核/协程环境及 `AC PE`/`A2R` 直接确定性运行；需要真实单调时钟时可由调用方传入 `std.time.mono_ms()` 拆半后的 `(now_lo, now_hi)`。
- **结构化取消不变式**：子 `CancelScope` 的有效截止时间始终取 `min(parent_deadline, child_deadline)`，且关闭/取消遵循树拓扑单向传播。

## 3. 技术栈与分层边界

- **实现语言**：ACE 纯 Auto（纯 `i32` `(lo, hi)` 毫秒时间算术与 `List<int>` 句柄状态机）。
- **边界约束**：不依赖 `sys.process`、`sys.net` 或宿主 OS 线程库，为 Wave 4 `Reactor/TaskGroup` 提供可组合调度原语底座。

## 4. 需求分析与背景调查

- **来源与依据**：[Design 72 §2 G4 / §3 L2 / §4 Wave 2](../design/72-ace-modular-stdlib-evolution.md)、[ace-byte-stream-io.md §2](../specs/stdlib/design/ace-byte-stream-io.md)、[ace-storage-allocation.md](../specs/stdlib/design/ace-storage-allocation.md)。
- **已观察基线**：
  - `std.bytestream`（PLAN-1180）已采用 `(deadline_lo, deadline_hi)` 拆半单调毫秒截止点；`std.time.mono_ms()` 已提供单调时钟源。
  - `std.memstorage`（PLAN-1220）已提供零扩容 `FixedStorage` 有界缓冲。
  - 公共装配标准库尚无 `CancelScope` 树形取消、`Deadline` 组合算术、`Mutex`/`RwLock`/`Condvar` 与有界 `Channel`。
- **授权与并发边界**：本阶段仅完成 `drafting` 建档；后续执行须在独立 worktree `D:/autostack/.wt/lang-1230/auto-lang`（分支 `plan-1230-dev`）进行。

## 5. 详细设计

### 5.1 `std.cancel`（`stdlib/ace/asm/cancel.at`）

1. **错误与取消原因常量**：`CANCEL_OK() -> 0`、`CANCEL_ERR_CANCELLED() -> -18`、`CANCEL_ERR_DEADLINE_EXCEEDED() -> -11`、`CANCEL_ERR_INVALID_ARG() -> -3`、`CANCEL_ERR_CLOSED() -> -6`。
2. **`Deadline`（拆半单调毫秒 `(lo, hi)`）**：`deadline_none()`、`deadline_from_offset(now_lo, now_hi, delta_ms)`、`deadline_min(a_lo, a_hi, b_lo, b_hi)`、`deadline_expired(dl_lo, dl_hi, now_lo, now_hi)`、`deadline_remaining_ms(dl_lo, dl_hi, now_lo, now_hi)`。
3. **`CancelScope` 树**：
   - `scope_tree_new()`、`scope_root(tree, dl_lo, dl_hi) -> scope_id`
   - `scope_child(tree, parent_id, dl_lo, dl_hi) -> child_id`（自动继承父截止点并与自身取更早者；若父已取消则子出生即处于已取消态）
   - `scope_cancel(tree, scope_id, reason)`（递归级联标记自身及全部子孙，不影响父与兄弟节点）
   - `scope_is_cancelled(tree, scope_id)`、`scope_reason(tree, scope_id)`、`scope_check(tree, scope_id, now_lo, now_hi)`、`scope_close(tree, scope_id)`。

### 5.2 `std.sync`（`stdlib/ace/asm/sync.at`）

1. **`Mutex`**：`mutex_new()`、`mutex_try_lock(m, owner_id)`、`mutex_unlock(m, owner_id)`（非持有者解锁拒绝 `SYNC_ERR_NOT_OWNER`）、`mutex_mark_poisoned(m)`、`mutex_is_locked(m)`。
2. **`RwLock`**：`rwlock_new()`、`rwlock_try_read(rw)`、`rwlock_read_unlock(rw)`、`rwlock_try_write(rw, owner_id)`、`rwlock_write_unlock(rw, owner_id)`（支持多读并发与写者占位防饿死）。
3. **`Condvar`**：`cond_new()`、`cond_wait_begin(cv, m, owner_id, waiter_id)`、`cond_notify_one(cv)`、`cond_notify_all(cv)`、`cond_poll_waiter(cv, tree, scope_id, now_lo, now_hi, waiter_id)`（支持被唤醒、取消或超时退出）。
4. **有界 `Channel`（基于 `std.memstorage` `FixedStorage` 环）**：
   - `chan_new(cap)`、`chan_cap`、`chan_len`、`chan_is_closed`
   - `chan_try_send(ch, val)`、`chan_try_recv(ch, out_val)`
   - `chan_send_with_scope(ch, tree, scope_id, now_lo, now_hi, val)`、`chan_recv_with_scope(ch, tree, scope_id, now_lo, now_hi, out_val)`
   - `chan_close(ch)`（关闭后拒绝新写入 `SYNC_ERR_CLOSED`，但仍允许消费队列中已缓存元素直至排空后再报关闭）。

### 规范增量

| ID | 路径 | 变更前 | 变更后 | 关联 AC |
|---|---|---|---|---|
| `SD-1230-01` | `stdlib/ace/asm/cancel.at` | 仅 `std.bytestream` 含局部拆半 deadline 参数 | 新增独立可复用 `CancelScope` 树与 `Deadline` 算术模块 `std.cancel` | `AC-1`, `AC-3` |
| `SD-1230-02` | `stdlib/ace/asm/sync.at` | 无纯 Auto 同步原语与有界通道 | 新增 `Mutex`/`RwLock`/`Condvar`/有界 `Channel`（接入 `CancelScope` 与 `FixedStorage`） | `AC-2`, `AC-3` |

*状态同步（merge 时执行）*：更新 [Design 72](../design/72-ace-modular-stdlib-evolution.md) §4 与 [Roadmap §43](../design/strategy/ace-m2-delivery-roadmap.md) 为 `archived`。

## 6. 测试设计

测试文件：`experimental/ace/crates/av/tests/cases/sync_cancel_1230.rs`（注册于 `conformance.rs`）。
- **V-01（`CancelScope` 与 `Deadline`）**: 父取消级联子/孙而兄弟与父未受影响、已取消父创建子即刻取消、子截止点自动收紧（不能放宽父截止点）、单调时间跨 32-bit 进位检查。
- **V-02（`Mutex`/`RwLock`/`Condvar`/`Channel`）**: 非持有者解锁拒绝、写者优先互斥、条件变量 `notify_one`/`notify_all` 与取消唤醒、`Channel` 满容拒绝、`close()` 后排空剩余数据再返回关闭、取消/超时立即中止等待。
- **V-03（三端与零 OS 门禁）**: `["memstorage", "cancel", "sync"]` 最小闭包在 `AV`、`AC PE`（`audit_ordinary_pe_imports` 零 `ws2_32.dll`/`advapi32.dll`）与 `A2R` 三端一致，单用例 `<= 10.000s`，回归 `cargo t ace-stdlib ace-a2x`。（当前均未执行）

## 7. 验收标准

- `AC-1`: `CancelScope` 树形级联与 `Deadline` 收紧继承通过全部正反控测试。
- `AC-2`: `Mutex`、`RwLock`、`Condvar` 与有界 `Channel`（含 close-and-drain 与取消中止）通过全部边界测试。
- `AC-3`: `std.cancel` + `std.sync` 零 OS 导入，`AV` / `AC` / `A2R` 三端结果一致。
- `AC-4`: 零新增编译告警，无临时 workaround。

## 8. 执行步骤

- [x] `T-01`: (`work`) 创建 `D:/autostack/.wt/lang-1230/auto-lang`（`plan-1230-dev`）及 `D:/autostack/plan-artifacts/plan-1230/`，核对 `std.memstorage` 与 `std.time.mono_ms` 接口。
- [x] `T-02`: (`work`) 实现 `stdlib/ace/asm/cancel.at`（`Deadline` 算术与 `CancelScope` 树）。
- [x] `T-03`: (`work`) 实现 `stdlib/ace/asm/sync.at`（`Mutex`、`RwLock`、`Condvar`、有界 `Channel`）。
- [x] `T-04`: (`work`) 在 `experimental/ace/crates/core/src/source/packages/stdlib.rs` 与 `experimental/ace/crates/source-query/src/modules/packages.rs` 注册 `std.cancel` 与 `std.sync`（仅 `uses_any_asm`）。
- [x] `T-05`: (`work`) 编写并跑通 `sync_cancel_1230.rs`（`AV` / `AC PE` / `A2R` 三端与零 OS 门禁，单用例 `<= 10.000s`）。
- [x] `T-06`: (`work`) 跑通回归 `cargo t ace-stdlib ace-a2x` 与 `ace-core stdlib::tests`。
- [x] `T-07`: (`review` / `merge`) 沉淀规范至 `docs/specs/stdlib/design/ace-concurrency-and-cancel.md`，完成独立复审、`--ff-only` 落主、归档与 worktree 清理。

## 9. 复审记录

- `stage: new` (2026-12-04): `plan_id: PLAN-1230`, `plan_revision: 1`, `outcome: pass`, `next: work` — 基于 `PLAN-1220` 的 `std.memstorage` 与 `std.bytestream` 单调截止点协议完成 Wave 2 并发与取消底座建档。
- `stage: goal` (2026-12-04): started in D:/autostack/.wt/lang-1230/auto-lang (plan-1230-dev).
- `stage: reviewed` (2026-12-04): independent planner review APPROVED (`6cafb60cdd`, `sync_cancel_1230` 5/5 PASS: `v01_ac_pe` `1.265s`, `v01_av` `0.218s`, `v02_ac_pe` `4.740s`, `v02_av` `1.460s`, `v03_a2r` `4.263s`; `ace-stdlib` + `ace-a2x` PASS; `ace-core stdlib::tests` 4/4 PASS `0.65s`; `ace-concurrency-and-cancel.md` SHA256 `C45F77CE1D7C73825C95BEE5F216AA6913C907A5EE6DFB7DDA4F108E15CC94BA`).
- `stage: merged` (2026-12-04): landed on master via --ff-only (`6cafb60cdda0a797927ef055d4c45cc7a12c795a`), archived to `docs/plans/archive/1230-m2-structured-concurrency-sync-and-cancelscope.md`.
- `stage: cleaned` (2026-12-04): wt-guard.ps1 clean; removed D:/autostack/.wt/lang-1230/auto-lang, D:/autostack/.wt/lang-1230, branch plan-1230-dev, and D:/autostack/plan-artifacts/plan-1230/.

## 10. 待澄清事项与 Re-plan 条件

- 待澄清事项：无（协同状态机与拆半毫秒时间模型已在 `std.bytestream` 验证）。
- **Re-plan if**: `CancelScope` 树在循环或重平衡场景下出现 `a2x-rust` 所有权检查冲突，或单用例超过 `10.000s`。
