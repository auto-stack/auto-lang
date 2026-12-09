---
plan_id: PLAN-1314
status: drafting               # drafting → executing → execution_done → reviewed → archived
feature_name: 从 vm/ 与 trans/ 中剥离共享宿主运行时与 ACE lowering（Track 1）
author: [Antigravity]
created_at: 2026-12-09
updated_at: 2026-12-09
depends_on: [PLAN-1277]

# /auto-plan:review 结束时填写：
supersedes_spec_components: []
new_spec_components: []
touched_goals: [GOAL-002, GOAL-008]

affects: [auto-lang-core, auto-man, auto-web, auto-ui, auto-shell]
current_step: 0
total_steps: 5
---

# [PLAN-1314] 从 `vm/` 与 `trans/` 中剥离共享宿主运行时与 ACE lowering

## 变更摘要

2026-12-09 r1。承接 [PLAN-1277](archive/1277-ace-age-experimental-promotion.md) 收尾拆分：在物理删除 `auto-lang-core/src/{vm,trans}` 前，必须先将目前混居在 `vm::*` 与 `trans::*` 命名空间下的**非 VM 生产基础库**（HTTP 服务宿主能力、预算/审计策略、storage/time shim、`ui_console`、FFI/ABI/registry、`auto_s2s`/`emit` source map）迁移到中立模块或 `crates/auto-host-runtime` / `crates/lowering`，消除所有生产仓对 `auto_lang_core::vm` 与 `auto_lang_core::trans::auto_s2s` 的路径耦合。

## 目标

1. 将非 VM 生产模块迁出 `auto-lang-core/src/vm/`，形成不依赖 `AutoVM`/`Codegen`/`VirtualFlash` 的中立模块或独立 crate（按依赖边界归入 `auto-lang-core/src/host_runtime/` 或独立包）。
2. 将 ACE 活跃使用的 `trans::auto_s2s`（`lower_source`, `lower_source_for_ace`）与 `trans::emit::source_line_for_output` / `SourceMapEntry` 迁出 `auto-lang-core/src/trans/`。
3. 同步切换 `auto-man`、`auto-web`、`auto-ui`、`auto-os`、`auto-shell`、`auto-lang-ace-host` 与 `auto-playground` 的模块引用，保持全仓编译与运行行为零回归。

## 架构方案

- **中立导出层**：先将零 VM 耦合的纯类型与宿主能力端口整块迁至中立命名空间（在迁移窗口期 `vm::*` 可保留薄转发，待 `PLAN-1317` 一并退役）。
- **代码生成发射路径同步**：`auto-ui-compiler/src/ui_gen/rust.rs` 生成的 Rust 代码中的 `auto_lang_core::vm::ui_console::*` / `shim_storage_*` / `shim_time_*` / `shell_add_recent` 字符串模板统一切换至新中立路径，并同步刷新已有生成金样/产品。
- **跨仓协同 worktree**：使用 sibling group `D:/autostack/.wt/lang-1314/{auto-lang,auto-man,auto-web,auto-ui,auto-os,auto-shell}` 协同验证。

## 需求分析与背景调查

根据 [PLAN-1277](archive/1277-ace-age-experimental-promotion.md) 静态跨仓审计，以下非 VM 生产依赖目前穿透 `vm::` 或 `trans::auto_s2s`：
- `auto-man/crates/auto/src/{cmd_run.rs, main.rs}`：`vm::budget_policy`、`vm::ffi::stdlib::exit_audit`、`vm::ffi::c_ffi::load_builtin_manifest`。
- `auto-man/crates/auto/src/cmd_stdlib.rs` & `crates/auto-lang-core/src/stdlib_assembly/*`：`vm::native_registry::{AutoVMNativeRegistry, BIGVM_NATIVES, NativeRetType, TYPE_CANONICAL_MAP}`、`vm::native_catalog::NATIVE_ID_ENTRIES`、`vm::native::{NativeInterface, NativeContract}`。
- `auto-man/crates/auto/src/cmd_trans.rs` & `crates/auto-lang-ace-host/tests/p977_reverse_s2s.rs`：`trans::auto_s2s::lower_source_for_ace`、`trans::emit::source_line_for_output`。
- `auto-man/crates/auto-man-runtime/src/{http_service.rs, language.rs}` & `auto-web/crates/auto-web/src/{lib.rs, host.rs, main.rs, http_server.rs, http_server/server_dispatch.rs, http_server_handle.rs}`：`vm::host_capabilities::{http_service, request_context}`、`vm::ffi::{http_server, stdlib::media_response_for_vm_request, async_http, axum_adapter, http_return_resource, http_server_file, http_stream, http_transfer, http_upload}`。
- `auto-ui/crates/auto-ui-compiler/src/{app_registry.rs, ui_gen/rust.rs}` & `auto-ui-tools/src/{vue.rs, run_vm.rs, bin/auto_ui_tool.rs}` & `shell-pack/src/lib.rs` & `auto-shell/ash-gui/ash-server/src/backend.rs`：`vm::ui_console`、`vm::native::shell_add_recent`、`vm::ffi::stdlib::{storage_host_read, shim_storage_*, shim_time_*, resolve_http_base_url}`、`vm::backend_abi`、`vm::host_bridge`、`vm::codegen::bare_native_intrinsics`。

## 详细设计

1. **宿主能力与运行时服务剥离**：
   - 将 `host_capabilities::{http_service, request_context}`、`budget_policy`、`ui_console`、`backend_abi`、`host_bridge`、`ffi::{http_server, async_http, axum_adapter, http_*, stdlib::{exit_audit, storage_host_read, shim_storage_*, shim_time_*, resolve_http_base_url, media_response_for_vm_request}, c_ffi::load_builtin_manifest}` 从 `vm/` 下移至中立模块（与 `AutoVM`/`Codegen`/`VirtualFlash` 完全断开引用）。
2. **Stdlib/Native 契约纯数据化**：
   - 将 `NativeContract` / `NATIVE_ID_ENTRIES` / `TYPE_CANONICAL_MAP` 等纯元数据与 `NativeInterface` 拆离 `AutoVM` 任务栈类型。
3. **ACE `s2s` 与 `SourceMapEntry` 迁出 `trans/`**：
   - 将 `trans::auto_s2s` 与 `trans::{SourceMapEntry, emit::source_line_for_output}` 迁至中立模块或 `ace-lowering` / `auto-lang-core::s2s`。
4. **下游消费切换**：
   - 逐仓更新 `auto-man`、`auto-web`、`auto-ui`（含 `ui_gen/rust.rs` 生成目标与 `shell-pack`）、`auto-os`、`auto-shell`、`auto-playground` 的导入路径并移除 `auto-web/src/lib.rs` 的 `pub use auto_lang_core::vm::*;`。

## 测试设计

- `auto-lang`：`cargo t ace-syntax ace-semantics ace-stdlib`、`cargo t http stdlib ffi`、`cargo test -p auto-lang-ace-host --test p977_reverse_s2s`；
- `auto-web`：`cargo test --offline -p auto-web`；
- `auto-man`：`cargo test --offline -p auto -p auto-man-runtime`；
- `auto-ui` & `auto-os` / `auto-shell`：`cargo check --offline --workspace`。

## 验收标准

| ID | owner_stage | 关闭条件 |
|---|---|---|
| AC-HOST-NEUTRAL | work | `budget_policy`/`host_capabilities`/`http_server`/`ui_console`/`backend_abi`/`shim_*`/`auto_s2s` 已全部脱离 `vm/` 与 `trans/` 且零循环依赖 `AutoVM`。 |
| AC-DOWNSTREAM-BUILD | work | `auto-man`、`auto-web`、`auto-ui`、`auto-os`、`auto-shell` 生产代码不再直接引用 `auto_lang_core::vm::host_capabilities`/`vm::ffi::http_server`/`vm::ui_console`/`vm::backend_abi`/`trans::auto_s2s`。 |
| AC-VERIFY | review | 各仓编译与回归测试通过，无新增警告或临时适配债。 |

## 执行步骤

- [ ] T-01 · work · 梳理并创建中立模块树，迁移 `budget_policy`、`host_capabilities`、`ui_console`、`backend_abi`、`host_bridge` 及 `http_server`/shim 等非 VM 代码。
- [ ] T-02 · work · 将 `trans::auto_s2s` 与 `SourceMapEntry`/`source_line_for_output` 迁出 `trans/`。
- [ ] T-03 · work · 抽离 `stdlib_assembly` 与 `auto-man/cmd_stdlib.rs` 所需的纯元数据（脱离 `AutoVM` 执行类型）。
- [ ] T-04 · work · 切换 `auto-man`、`auto-web`、`auto-ui`（含 `ui_gen/rust.rs`、`shell-pack`）、`auto-os`、`auto-shell`、`auto-lang-ace-host` 引用路径。
- [ ] T-05 · review/merge · 全 6 仓离线检查与测试验证，独立复审并合入。

## 复审记录

- 2026-12-09：stage: drafting，自 PLAN-1277 Track 1 拆出建档。

## 待澄清事项

- 是否将通用 HTTP server / host capabilities 一并从 `auto-lang-core` 上移到独立 crate `auto-host-runtime`（供 `auto-web`/`auto-man`/`auto-ui` 共用而无需拉入前端语言包），执行前在工作计划设计阶段拍板。
