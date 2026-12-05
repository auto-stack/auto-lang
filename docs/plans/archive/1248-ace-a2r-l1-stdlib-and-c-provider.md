---
plan_id: PLAN-1248
status: archived
feature_name: ace-a2r-l1-stdlib-and-c-provider
author:
  - antigravity
created_at: 2026-12-05
updated_at: 2026-12-05

supersedes_spec_components: []
new_spec_components:
  - ace-a2x-rust/rt-sys-ext
  - ace-a2x-rust/c-provider
touched_goals: []

affects:
  - stdlib/design/ace-six-backend-matrix
current_step: 6
total_steps: 6
---

# [PLAN-1248] Wave 7-C 切片 1：A2R 全量 L1 系统/并发/网络/DL 运行时齐平与 `use.c` C Provider 接线（关闭 A2R 侧 `D-1169-02`）

## 变更摘要

1. **A2R `PLATFORM_SOURCE_OPS` 100% 覆盖（`157/157`）**：在 `experimental/ace/crates/a2x-rust/src/rt_sys_ext.rs` 补齐缺失的 48 项 `a2x_*` 平台运行时函数（仅在 `view.has_platform_ops()` 时注入，零额外依赖 crate，纯 `rustc --edition 2021` 可编）：
   - 核心 `sys` 残余（9）：`io_write_some`、`mem_page_size`/`alloc_granularity`/`mapped_len`/`borrow`/`unborrow`、`probe_openat`/`write_fd`/`close`
   - Wave 6-A `std.thread` + `std.atomic`（16）：线程查询/park/unpark/spawn_work/join/is_finished/release 与原子 new/load/store/swap/cas/fetch_add/wait/wake/release
   - Wave 6-B `std.udp` + `std.ipc` + `std.dns` + `sock_opt` + `tls_srv`（11）
   - Wave 6-C `std.fsx` + `std.info` + `std.dl`（12）
2. **A2R `use.c` C Provider 接线（关闭 A2R 侧 `D-1169-02`）**：
   - 扩展 `a2x-rust/src/foreign_bridge.rs` 与 `a2x-worker/src/bin/a2x-worker.rs::load_prepared_foreign`，使 A2R 车道同时支持 `"rust"` 与 `"c"` 预编译闭包（复用 `plan1093.provider-descriptor/1`、`ManualManifest`、`blake3` 头文件校验、`sha256` DLL 校验、`manual.admit`、`-L native` + `-l` 链接及 `.dll` 伴随暂存）。
3. **验证与规范同步**：补齐 `157/157` 覆盖率单测、真实 `rustc --edition 2021` 端到端测试与负控，更新 `ace-six-backend-matrix.md`、`Design 74` 与 `KNOWN-DEBT-AND-RISKS.md`（`D-1169-02`）。

## 目标

- `PLATFORM_SOURCE_OPS` 在 `a2x-rust` 覆盖率达到 `157/157`；纯非 `sys` 程序零膨胀。
- `std.fs` / `std.storage` / `std.thread` / `std.atomic` / `std.udp` / `std.ipc` / `std.dns` / `std.fsx` / `std.info` / `std.dl` 等 L1 模块通过 A2R + `rustc --edition 2021` 真跑实测。
- `use.c` C Provider 通过 A2R + `rustc` 编译链接并实跑，篡改 DLL / 非法 kind 严格 fail-closed。

## 执行步骤

- [x] **T-01**: 分配 `PLAN-1248` 并建组 worktree `D:/autostack/.wt/lang-1248/{auto-lang, auto-down}` 与 `D:/autostack/plan-artifacts/plan-1248/`
- [x] **T-02**: 实现 `experimental/ace/crates/a2x-rust/src/rt_sys_ext.rs` 补齐 48 项平台运行时原语与 `157/157` 覆盖率测试
- [x] **T-03**: 打通 `a2x-rust/src/foreign_bridge.rs` 与 `a2x-worker.rs` 的 `use.c` C Provider 校验、链接与 DLL 暂存
- [x] **T-04**: 新增真实 `rustc` 端到端集成测试 `a2r_l1_stdlib_and_c_provider_1245.rs`（含负控）并跑通 `cargo t ace-a2x` 与 `stdlib_matrix_audit_1235`
- [x] **T-05**: 同步更新 `ace-six-backend-matrix.md`、`Design 74` 与 `D-1169-02`（A2R 侧关闭记录），并完成独立复审
- [x] **T-06**: 合入 `master`、归档 `PLAN-1248` 并清理 worktree 与 `plan-artifacts/plan-1248/`

## 复审记录

- **独立复审结论**：`VERDICT: PASS`（`research` 独立复审，对照 `plan-1248-dev@718fd57594`）。
- **验证摘要**：
  - `cargo test -p ace-a2x-rust --lib rt::tests_1248`：1 passed, 0 failed（`157/157` `PLATFORM_SOURCE_OPS` 覆盖）。
  - `cargo test -p ace-a2x-rust --test a2r_l1_stdlib_and_c_provider_1245`：2 passed, 0 failed（真实 `rustc --edition 2021` 编译执行 + 纯非 `sys` 程序零膨胀负控）。
  - `cargo test -p ace-a2x-worker --test conformance plan1248`：1 passed, 0 failed（`use.c parity1093_c` -> `c_strlen("hello")` -> `value:5`，含 `a2x.foreign-kind` 与 `a2x.foreign-artifact` 负控；`ace-a2x-worker` 0 warnings）。
  - `cargo t ace-a2x`：`PASS: ace-a2x`。
  - `cargo test -p ace-av --test conformance stdlib_matrix_audit_1235`：3 passed, 0 failed。
- **债务闭环**：`D-1169-02` A2R 侧已由本计划关闭（A2PY 侧继续独立跟踪）；`KNOWN-DEBT-AND-RISKS.md` 因 `master` 存在并行未提交改动，未在合并前触碰该文件。
