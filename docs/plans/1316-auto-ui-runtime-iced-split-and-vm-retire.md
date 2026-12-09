---
plan_id: PLAN-1316
status: drafting               # drafting → executing → execution_done → reviewed → archived
feature_name: auto-ui-runtime Iced 宿主拆分与旧 UI VM 运行时退役（Track 3）
author: [Antigravity]
created_at: 2026-12-09
updated_at: 2026-12-09
depends_on: [PLAN-1277, PLAN-1314]

# /auto-plan:review 结束时填写：
supersedes_spec_components: []
new_spec_components: []
touched_goals: [GOAL-002, GOAL-008]

affects: [auto-ui-runtime, auto-ui-tools, shell-pack, autographics-auto-driver, auto-man, auto-web, auto-os]
current_step: 0
total_steps: 5
---

# [PLAN-1316] `auto-ui-runtime` Iced 宿主拆分与旧 UI VM 运行时退役

## 变更摘要

2026-12-09 r1。承接 [PLAN-1277](archive/1277-ace-age-experimental-promotion.md) 与 [PLAN-1314](1314-host-runtime-extract-from-vm.md)：`auto-ui-runtime` 目前将“中立 Iced GUI 渲染器 / View / CodeEditor / 桌面宿主”（187+ 处 `auto-ui-tools` 与 `shell-pack`、`auto-scape` 在线依赖）与“旧 VM 动态 UI 运行时”（`dynamic_build.rs`、`back_proxy.rs`、`vm_sys_kill.rs`、`ui/interpreter.rs`）打包在同一个 crate 中。本计划将 Iced/桌面宿主层保留或重命名为主渲染宿主包，将 `autographics-auto-driver`、`auto-man/{cmd_autodesk,cmd_run}`、`auto-ui-tools`、`auto-web/http_server` 及遗留 UI 测试迁出旧 VM 路径并物理删除旧 UI VM 模块。

## 目标

1. 拆分并净化 `auto-ui-runtime`（或迁出中立 `auto-ui-iced` 宿主层）：使正式 UI 渲染宿主不再依赖 `AutoVM` / `Codegen` / `VirtualFlash` / `autovm_daemon` / `autovm_persistent`。
2. 迁移 `auto-ui-compiler/src/ui_ast.rs` 测试、`crates/autographics-auto-driver/src/lib.rs`（去掉 `create_vm_from_source`）、`auto-man/src/{cmd_autodesk.rs, cmd_run.rs}`（去掉 `build_dynamic_component` / `run_file_dynamic_ui`）至 `age-ace-session` / ACE UI 入口。
3. 替换/清理 `auto-ui-tools/{desktop_backends,lib,proc_host,run_vm,run_vue,vue}` 与 `auto-web/http_server` 中的 `back_proxy` / `vm_sys_kill` / `run_file_dynamic_ui` 调用及遗留 VM 测试（30+ `auto-ui-runtime/tests/*.rs`），物理删除旧模块。

## 架构方案

- **中立 GUI 层与 VM 桥解耦**：保留 `View`、`VTree`、`iced::*`、`host_adapters`、`code_editor` 等纯渲染与宿主适配模块，使其仅依赖 `auto-ui-compiler`（AST/样式数据）与 `PLAN-1314` 提取的中立宿主库；
- **动态 UI 与后端代理替换**：`auto-ui-tools` 的 `merged`/`split`/`managed` 会话与 `auto-man cmd_autodesk` 统一切至 `age-ace-session` + `ace-av` / `ace-a2x-rust` 后端（不再经 `back_proxy::load_back_session` 起 `AutoVM`）；
- **逐包退役测试与遗留模块**：完成替换后物理删除 `dynamic_build.rs`、`back_proxy.rs`、`vm_sys_kill.rs`、`ui/interpreter.rs`、`plan370_test_support.rs` 及对应纯旧 VM UI 测试。

## 需求分析与背景调查

`PLAN-1277` 跨仓调用点实测结果：
- **中立 GUI 依赖方（必须保留渲染器能力）**：`auto-ui-tools`（187 处，含 `View` / `iced::renderer` / `app_registry` / `code_editor`）、`shell-pack`（`View`、`auto_val`、`style`）、`auto-os/apps/auto-scape`。
- **旧 UI VM 消费方（待迁移/退役）**：
  - `auto-ui/crates/auto-ui-compiler/src/ui_ast.rs`（测试中 `Codegen`/`AutoVM`）；
  - `auto-ui/crates/autographics-auto-driver/src/lib.rs`（`create_vm_from_source`）；
  - `auto-ui/crates/auto-ui-runtime/src/ui/{clipboard_provider, code_editor_provider, desktop_protocol/transport}.rs`（`autovm_persistent` / `autovm_daemon`）；
  - `auto-ui/crates/auto-ui-tools/src/{desktop_backends, lib, proc_host, run_vm, run_vue, vue}.rs`；
  - `auto-man/crates/auto/src/{cmd_autodesk.rs, cmd_run.rs}` 与 `crates/auto-man/tests/{autodesk_client_smoke.rs, plan811_media_consumers.rs}`；
  - `auto-web/crates/auto-web/src/{http_server.rs, http_server/server_argbind.rs}`（`back_proxy` 相关声明）；
  - `auto-ui/crates/auto-ui-runtime/{src/ui_tests/*, tests/*}` 中直接调用 `build_dynamic_component` / `back_proxy` / `vm_sys_kill` 的旧集成测试。

## 详细设计

1. **剥离 `ui/{clipboard_provider, code_editor_provider, desktop_protocol/transport}` 中的 `autovm_*` 依赖**：改为中立协议接口或 ACE session host。
2. **迁移 `auto-ui-tools`、`auto-man`、`auto-web`、`autographics-auto-driver` 脱离 `back_proxy` / `dynamic_build` / `vm_sys_kill` / `create_vm_from_source`**。
3. **分批迁出或退役 `auto-ui-runtime/tests/*` 中纯旧 VM 测试**（高价值桌面/控件用例改写为 `age-ace-session` / `ace-native` 驱动，纯 VM 内部探测用例物理删除）。
4. **物理删除旧模块**：移除 `dynamic_build.rs`、`back_proxy.rs`、`vm_sys_kill.rs`、`plan370_test_support.rs` 与 `ui/interpreter.rs`，验证 `auto-ui-runtime` 对 `auto-lang-core::{vm,trans,interpreter,autovm_*}` 零依赖。

## 测试设计

- `auto-ui`：`cargo test --offline --workspace --exclude autographics-auto-driver` + `cargo test -p age-ace-session`；
- `auto-man`：`cargo test --offline -p auto`；
- `auto-web`：`cargo test --offline -p auto-web`；
- `auto-os`：桌面与 OS-064 `test_vue_desktop_track.py` / `test_v_shell_age.py` 验收。

## 验收标准

| ID | owner_stage | 关闭条件 |
|---|---|---|
| AC-UI-HOST-SPLIT | work | `auto-ui-runtime` 编译链路不再引用任何 `auto_lang_core::vm` / `autovm_*` / `create_vm_from_source`。 |
| AC-UI-VM-RETIRED | work | `dynamic_build.rs`、`back_proxy.rs`、`vm_sys_kill.rs` 及其下游调用边在 `auto-ui`/`auto-man`/`auto-web` 全部清零。 |
| AC-UI-VERIFY | review | `auto-ui`、`auto-man`、`auto-web`、`auto-os` 核心运行与测试全部通过。 |

## 执行步骤

- [ ] T-01 · work · 解除 `ui/{clipboard_provider,code_editor_provider,desktop_protocol}` 与 `autographics-auto-driver`、`ui_ast.rs` 对 `autovm_*`/`AutoVM` 的依赖。
- [ ] T-02 · work · 迁移 `auto-ui-tools`、`auto-man/{cmd_autodesk,cmd_run}` 与 `auto-web/http_server` 脱离 `dynamic_build`/`back_proxy`/`vm_sys_kill`。
- [ ] T-03 · work · 分流迁移/删除 `auto-ui-runtime/{src/ui_tests,tests}` 与 `shell-pack` 对 `build_dynamic_component`/`back_proxy` 的旧测试依赖。
- [ ] T-04 · work · 物理删除 `auto-ui-runtime/src/{dynamic_build.rs, back_proxy.rs, vm_sys_kill.rs, plan370_test_support.rs}` 及 `ui/interpreter.rs`。
- [ ] T-05 · review/merge · 跨仓全测、独立复审并合入。

## 复审记录

- 2026-12-09：stage: drafting，自 PLAN-1277 Track 3 拆出建档。

## 待澄清事项

- `auto-ui-runtime` 在删完旧 VM 模块后是否保留原 crate 名（仅作纯 Iced UI runtime）或重命名为 `auto-ui-iced`（仅保留兼容包名），由执行时结合 `auto-os` 依赖面确定。
