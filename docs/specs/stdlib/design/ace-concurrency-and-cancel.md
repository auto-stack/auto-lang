# ACE 结构化取消与同步原语规范（`std.cancel` / `std.sync`）

> 路径：共享纯 Auto `stdlib/ace/asm/{cancel,sync}.at`（零 OS 导入）
> 状态：active（PLAN-1230 交付）

## 1. 结构化取消与截止点（`std.cancel`）

- **拆半单调截止点 `Deadline`**：以 `(lo, hi)` 表示毫秒时间戳（`0 <= lo < 1_000_000_000`，`hi >= 0`；`hi < 0` 表示无截止点），支持 `deadline_from_offset` 进位、`deadline_min` 收紧取小、`deadline_expired` 与 `deadline_remaining_ms`。
- **`CancelScope` 树**：`scope_tree_new`、`scope_root`、`scope_child`（自动继承更早截止点；若父已取消则子出生即处于已取消态）、`scope_cancel`（单向级联全部子孙而不影响父或兄弟节点）、`scope_check`、`scope_close`。

## 2. 可组合同步原语（`std.sync`）

仅导入 `std.memstorage` 与 `std.cancel`（零 OS/线程库依赖），兼容 `AV`、`AC`（独立 PE）与 `A2R`：

- **`Mutex`**：`mutex_new`、`mutex_try_lock`、`mutex_unlock`（非持有者返回 `SYNC_ERR_NOT_OWNER() = -21`）、`mutex_mark_poisoned`（`SYNC_ERR_POISONED() = -22`）。
- **`RwLock`（写优先）**：`rwlock_new`、`rwlock_request_write`、`rwlock_try_read`（存在等待写者时阻塞新读者防饿死）、`rwlock_read_unlock`、`rwlock_try_write`、`rwlock_write_unlock`。
- **`Condvar`**：`cond_new`、`cond_wait_begin`、`cond_notify_one`、`cond_notify_all`、`cond_poll_waiter`（支持被通知、取消或截止点到期唤醒）。
- **有界 FIFO `Channel`**：`chan_new(cap)`、`chan_try_send`（满容 `SYNC_ERR_FULL() = -24`）、`chan_try_recv`（空且未关 `SYNC_ERR_EMPTY() = -25`；关闭后先排空已有元素再报 `SYNC_ERR_CLOSED() = -23`）、`chan_send_with_scope`、`chan_recv_with_scope`、`chan_close`。

## 3. 验证指针

- `experimental/ace/crates/av/tests/cases/sync_cancel_1230.rs`
- `cargo t ace-stdlib ace-a2x`
- **PLAN-1234 增量（2026-12-05）**：结构化 `TaskGroup`、纯 Auto `std.reactor` 与按需 `std.netpoll` 多路复用契约见 [ace-reactor-and-taskgroup.md](ace-reactor-and-taskgroup.md)。
