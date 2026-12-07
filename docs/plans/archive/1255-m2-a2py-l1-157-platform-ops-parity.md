---
plan_id: PLAN-1255
status: archived                 # drafting → executing → execution_done → reviewed → archived
plan_revision: 1
feature_name: m2-a2py-l1-157-platform-ops-parity
author: []
created_at: 2026-12-07
updated_at: 2026-12-07
design:
  - docs/design/75-ace-stdlib-phase3-wave8-to-wave11.md
specs:
  - docs/specs/stdlib/design/ace-six-backend-matrix.md
supersedes_spec_components: []
new_spec_components:
  - ace-a2x-python/rt-sys-ext
touched_goals:
  - ace-m2-stdlib-wave8
  - ace-a2py-l1-parity
affects:
  - experimental/ace/crates/a2x-python/src/lib.rs
  - experimental/ace/crates/a2x-python/src/ports.rs
  - experimental/ace/crates/a2x-python/src/runtime.rs
  - experimental/ace/crates/a2x-python/src/rt_sys_ext.rs
  - experimental/ace/crates/a2x-python/tests/a2py_l1_stdlib_1255.rs
  - experimental/ace/crates/av/tests/cases/stdlib_matrix_audit_1235.rs
  - docs/specs/stdlib/design/ace-six-backend-matrix.md
current_step: 7
total_steps: 7
---

# [PLAN-1255] Wave 8-A：`A2PY` 全量 L1 157/157 `PLATFORM_SOURCE_OPS` 齐平

## 0. 变更摘要

围绕 [Design 75 §1 Wave 8-A](../design/75-ace-stdlib-phase3-wave8-to-wave11.md#1-四波演进总览与优先级wave-8--wave-11)，仿照 `PLAN-1248` 在 `A2R` 上的实现路径，补齐 `experimental/ace/crates/a2x-python` 中缺失的 **47 项 `PLATFORM_SOURCE_OPS`**（当前 `110/157`），使 `A2PY` 达到 **`157/157` 覆盖率**并打通全部 43 个 L1 `sys` / `http` / `signal` / `netpoll` / `thread` / `netx` / `sysx` / `dl` 标准库模块：
1. 核心 `sys` 残余（8）：`mem.{page_size, alloc_granularity, mapped_len, borrow, unborrow}`、`probe.{openat, write_fd, close}`。
2. Wave 6-A `thread` + `atomic`（16）：`thread.{query, park_timeout, unpark, spawn_work, join, is_finished, release}`、`atomic.{new, load, store, swap, cas, fetch_add, wait, wake, release}`。
3. Wave 6-B `netx`（11）：`net.{udp_bind, udp_send_to, udp_recv_from, udp_ctrl, ipc_open, ipc_accept, ipc_io, dns_resolve, sock_opt, tls_srv_open, tls_srv_io}`。
4. Wave 6-C `fsx` + `info` + `dl`（12）：`file.{link_op, attr_op, lock_op, mmap_open, mmap_ctrl, watch_op}`、`sys.{info_str, info_i32}`、`dl.{open, sym, call, close}`。

## 1. 目标

1. `ace_core::source::platform_io::PLATFORM_SOURCE_OPS` 在 `ace-a2x-python` 覆盖率达到 `157/157`。
2. 仅当程序实际使用平台原语时才按需注入 `rt_sys_ext.rs`（纯 Auto 程序零体积/加载膨胀）。
3. 使用真实 CPython（`Python 3.14.2` / `ace_a2x_worker::pyrun`）端到端实跑 `mem`/`thread`/`atomic`/`udp`/`ipc`/`dns`/`fsx`/`info`/`dl` 全部新接入模块。
4. 升级 `ace-six-backend-matrix.md §2`（新增 `A2PY` 列覆盖全部 43 个 L1 模块）并由 `stdlib_matrix_audit_1235` 程序化锁定。

## 2. 架构方案

- **按需注入 `rt_sys_ext.rs`**：参考 `experimental/ace/crates/a2x-rust/src/rt_sys_ext.rs`，新增 `experimental/ace/crates/a2x-python/src/rt_sys_ext.rs`，仅在 `has_platform_ops` 为真时拼接到生成的 Python 运行时尾部；纯 Auto 54 模块生成的 Python 运行时字节保持不变。
- **标准库映射**：全部 47 项均基于 Python 3 标准库实现（`threading` / `socket` / `ssl` / `os` / `mmap` / `platform` / `ctypes`），零第三方 pip 依赖。

## 3. 详细设计

- **`ports.rs`**：补齐 47 个条目的签名、ABI 转换与符号绑定表。
- **`rt_sys_ext.rs`**：
  - `mem_*` / `probe_*`：对齐既有 `pio_*` 缓冲槽与 `-10` 不支持哨兵契约。
  - `thread_*` / `atomic_*`：基于 `threading.Thread` / `threading.Condition` / `threading.Lock` 管理线程句柄表与原子整数槽位。
  - `net_*`：基于 `socket`（UDP/DNS/SockOpt）、回环 TCP/Unix Domain Socket/Windows Named Pipe 适配器（IPC）与 `ssl.SSLContext`（TLS Server）。
  - `file_*` / `sys_*` / `dl_*`：基于 `os.symlink`/`os.link`/`os.stat`/`msvcrt` or `fcntl`、`mmap`、轮询 `watch_op`、`platform` 以及 `ctypes.CDLL`。

## 4. 验收标准

- `AC-1`: `ace-a2x-python` 单测确认 `PLATFORM_SOURCE_OPS` 覆盖率为 `157/157`，且纯非 `sys` 程序不注入 `rt_sys_ext`。
- `AC-2`: 真实 CPython E2E 测试覆盖 `mem`/`thread`/`atomic`/`udp`/`ipc`/`dns`/`fsx`/`info`/`dl` 全部 PASS。
- `AC-3`: `ace-six-backend-matrix.md §2` 补齐 `A2PY` 列且 `stdlib_matrix_audit_1235` **3/3 PASS**。
- `AC-4`: `cargo t ace-a2x ace-stdlib` 全绿无回归。

## 5. 执行步骤

- [x] `T-01`: (`work`) 创建 `D:/autostack/.wt/lang-1255/auto-lang`（分支 `plan-1255-dev`）及 `D:/autostack/plan-artifacts/plan-1255/`。
- [x] `T-02`: (`work`) 新增 `experimental/ace/crates/a2x-python/src/rt_sys_ext.rs` 并补齐 `ports.rs` / `runtime.rs` 中缺失的 47 项平台原语。
- [x] `T-03`: (`work`) 编写 `157/157` 覆盖率单测与纯非 `sys` 零膨胀断言。
- [x] `T-04`: (`work`) 编写真实 CPython E2E 集成测试 `a2py_l1_stdlib_1255.rs`（覆盖 `mem`/`thread`/`atomic`/`udp`/`ipc`/`dns`/`fsx`/`info`/`dl`）。
- [x] `T-05`: (`work`) 升级 `ace-six-backend-matrix.md §2`（新增 `A2PY` 列）与 `stdlib_matrix_audit_1235.rs`。
- [x] `T-06`: (`work`) 跑通 `ace-a2x-python`、`stdlib_matrix_audit_1235` 与 `cargo t ace-a2x ace-stdlib`。
- [x] `T-07`: (`review` / `merge`) 独立复审、`--ff-only` 合入 `master`、归档 `PLAN-1255`、同步 Design 75 与 Roadmap §45、执行 `wt-guard.ps1` 并清理 worktree 与 `plan-artifacts/plan-1255`。

## 6. 复审记录

- `stage: new` | `plan_id: PLAN-1255` | `plan_revision: 1` | `outcome: pass`
- `stage: review` | `plan_id: PLAN-1255` | `commit: 1d0e85a754` | `outcome: pass`（`157/157 PLATFORM_SOURCE_OPS` 全覆盖，纯非 `sys` 程序零膨胀，`ace-a2x-python` 零警告，无 workaround）

## 7. 验证记录

- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-a2x-python --lib tests_1255 -- --nocapture`: **1/1 PASS**（0.01s）
- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-a2x-python --test a2py_l1_stdlib_1255 -- --nocapture --test-threads=1`: **2/2 PASS**（0.14s，CPython 3.14.2 E2E）
- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-av --test conformance stdlib_matrix_audit_1235 -- --nocapture --test-threads=1`: **3/3 PASS**（6.84s，`modules=97`，`PE_BYTES=[77824, 121856, 86016]`）
- `cargo t ace-a2x ace-stdlib`: **PASS**（`ace-a2x`: 454 executed PASS；`ace-stdlib`: 2 executed PASS）
- `docs/specs/stdlib/design/ace-six-backend-matrix.md` SHA256: `CB4F7528B11FE29520B7824406BA1C7679D229C71888CA1D2B70D51C7B6C07F0`
