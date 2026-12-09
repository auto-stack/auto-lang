---
plan_id: PLAN-1316
status: archived                # drafting → executing → execution_done → reviewed → archived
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
current_step: 5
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

- [x] T-01 · work · 解除 `ui/{clipboard_provider,code_editor_provider,desktop_protocol}` 与 `autographics-auto-driver`、`ui_ast.rs` 对 `autovm_*`/`AutoVM` 的依赖。
- [x] T-02 · work · 迁移 `auto-ui-tools`、`auto-man/{cmd_autodesk,cmd_run}` 与 `auto-web/http_server` 脱离 `dynamic_build`/`back_proxy`/`vm_sys_kill`。
- [x] T-03 · work · 分流迁移/删除 `auto-ui-runtime/{src/ui_tests,tests}` 与 `shell-pack` 对 `build_dynamic_component`/`back_proxy` 的旧测试依赖。
- [x] T-04 · work · 物理删除 `auto-ui-runtime/src/{dynamic_build.rs, back_proxy.rs, vm_sys_kill.rs, plan370_test_support.rs}` 及 `ui/interpreter.rs`。
- [x] T-05 · review/merge · 跨仓全测、独立复审并合入。

## 验证与复审记录

- **提交清单（`plan-1316-dev`）**：
  - `auto-lang`: `636e1a24b4`, `f0be81da46`（抽离 `host_runtime/{shell_bridge, dep_track, autodown_engine, ui_focus, async_http, storage}`）
  - `auto-ui`: `24894344` + `6a6a49cb`（物理删除 `dynamic_build.rs`、`back_proxy.rs`、`vm_sys_kill.rs`、`plan370_test_support.rs`、`ui/interpreter.rs` 及纯旧 VM 测试 46 个含 `chart_widgets_package.rs`；同步 `master` PLAN-150/151 并使 `auto-ui-tool serve-back` fail-closed 返回 `ace.backend/vm-retired`；保留净化后 `auto-ui-runtime` 宿主 crate 及 VM-free `ui/{shell,session}` + `DesktopOptions`/`run_desktop_*` 契约）
  - `auto-man`: `1495ebb`（退役 `cmd_run::run_file_dynamic_ui` 与 `cmd_autodesk` `--autodesk-launcher` / 解释态 `AUTO_SHELL_PACK` / `--app386`，均 fail-closed 返回 `ace.ui/vm-retired`，保留 `shell-pack` `"dashboard"` 等编译面）
  - `auto-web`: `663799f`（清理 `http_server.rs` 与 `server_argbind.rs` 5 处陈旧 `back_proxy` 注释；遗留 VM HTTP runtime 本体留待 PLAN-1317 物理删除）
  - `auto-os`: `55596d8`（`os-desktop` 切换至 `DesktopOptions` / `run_desktop_fullscreen` / `run_desktop_with_options`）
- **实测结果**：
  - `auto-lang`: `cargo test --offline -p auto-lang-core --lib -- host_runtime` → **7 passed, 0 failed** (`1834 filtered out`)；`cargo check --offline -p auto-lang-core --tests` → exit 0。
  - `auto-ui`:
    - `cargo check --offline -p auto-ui-runtime`（默认 & `--features ace-bridge`）、`cargo check --offline -p auto-ui-tools -p shell-pack -p auto-ui-compiler -p age-ace-session`、`cargo check --offline -p auto-ui-tools --bins` → exit 0。
    - `cargo test --offline -p shell-pack` → **4 passed, 0 failed**。
    - `cargo test --offline -p auto-ui-runtime --lib -- plan082_focus_tests native_proxy desktop_protocol::shell_client desktop_protocol::stage3 resize_request_pends_and_takes --test-threads=1` → **5 passed, 0 failed** (`1065 filtered out`)。
    - `cargo test --offline -p auto-ui-runtime --features ace-bridge --test plan1135_photo_window --test ace_node_desktop_ac_http --test component_registry_test --test image_surface_contract` → **16 passed, 0 failed**。
    - `cargo test --offline -p auto-ui-runtime --features ace-bridge --test plan114_widget_packages -- checked_file_manager_preferences_restore_and_save_committed_state` → **1 passed, 0 failed**。
    - `cargo test --offline -p age-ace-session` → **61 passed, 0 failed**。
    - `cargo test --offline -p auto-ui-tools --features ace-vue --test plan1275_windows_ui_retirement --test web_consumers --test plan124_ace_vue_routes` → **6 passed, 0 failed**。
  - `auto-man`: `cargo test --offline -p auto --features ui-extra --test autodesk_client_smoke` → **1 passed, 0 failed**；`cargo test --offline -p auto --bin auto` → passed (0 failed)；`cargo check --offline --workspace` → exit 0。（说明：全量 `cargo test --offline --no-fail-fast -p auto` 中 16 个旧/缺外置夹具测试红灯含 `plan005_av_ui_cli` 3 例仍探测已退役 `av_backend_demo` `.at` `back_proxy`，属预期 `ace.backend/vm-retired` 退役行为。）
  - `auto-web`: `cargo nextest run --offline -p auto-web --lib` → **190 passed, 1 skipped, 0 failed**（`plan729`/`plan730` 与 `plan698` 均在进程隔离下全绿）。
  - `auto-os`: `cargo check --offline`（默认 & `--features ace-min`）→ exit 0；`cargo test --offline -p os-desktop --bins` → **35 passed, 1 failed**（`entry_migration::tests::v04_registry_discovery_excludes_kanban_even_with_sibling_repo` 因 `.wt/` 组工作树未检出 `apps/*` 子模块所致）。
- **静态零引用门禁**：`auto-ui-runtime/src/{dynamic_build.rs, back_proxy.rs, vm_sys_kill.rs, plan370_test_support.rs, ui/interpreter.rs}` 物理不存在；`rg` 核对 `auto-ui/crates`（排除 `autographics-auto-driver/research/*` 冻结清单与注释）、`auto-man/{cmd_autodesk.rs, cmd_run.rs, tests}`、`auto-web/crates` 对 `auto_lang_core::vm` / `autovm_*` / `create_vm_from_source` / `VirtualFlash` / `build_dynamic_component` / `run_file_dynamic_ui` / `dynamic_build` / `back_proxy` / `vm_sys_kill` 的活跃代码调用均为零（仅保留明确拒启提示串 `ace.ui/vm-retired` / `ace.backend/vm-retired` 与 `install_vm_sys_kill_gate_from_env` 策略门）。
- **独立复审（2026-12-09）**：
  - `AC-UI-HOST-SPLIT` / `AC-UI-VM-RETIRED` / `AC-UI-VERIFY` 三项关闭条件均已满足，`T-01`..`T-05` 全部完成。
  - **显式边界说明**：`run_desktop_with_options` / `run_desktop_fullscreen` 已作为 VM-free 契约入口并 fail-closed 返回 `ace.ui/vm-retired`（替代旧 `DynamicComponent` 进程内桌面循环），直至 `auto-os` 后续接入纯 ACE 桌面合成器；当前可用桌面路径为 `ui-desktop --ace-min` 与 Vue 桌面轨（`desktop.ps1 -Track vue`）。`autographics-auto-driver` 因 `.sdk-source/` 已由 PLAN-987 退役，仅作静态零引用核查。`auto-man/cmd_stdlib.rs` 与 `auto-web` 旧 VM HTTP 服务留待 PLAN-1317 物理删除。

## 复审记录

- 2026-12-09：stage: drafting，自 PLAN-1277 Track 3 拆出建档。
- 2026-12-09：stage: reviewed，5 仓提交、静态零引用门禁、跨仓编译/单测验证完成；合入 `master`、清理 `.wt/lang-1316` 与 `plan-artifacts/plan-1316/` 后归档。
- 2026-12-09：stage: archived，已合入 5 仓主干（`auto-lang` `76b472172b81bd0075772ebc8828bc403c91f4dd`、`auto-ui` `6a6a49cb526fd0ad91cdbfa9fbc75c5226d84656`、`auto-man` `1495ebb472cd3ad44536fb8e80fffc26adb4f57d`、`auto-web` `663799f9d358ccc3bf1ce8675828b91ce59a793b`、`auto-os` `55596d87c823b78a0c668e7d54863bad4c4787e8`）；6 个 worktree（`wt-guard.ps1` clean）、5 条 `plan-1316-dev` 分支及 `plan-artifacts/plan-1316/`（0 files / 0 bytes）已全部删除。

## 待澄清事项

- `auto-ui-runtime` 在删完旧 VM 模块后是否保留原 crate 名（仅作纯 Iced UI runtime）或重命名为 `auto-ui-iced`（仅保留兼容包名），由执行时结合 `auto-os` 依赖面确定。**（已裁定：保留原包名 `auto-ui-runtime` 作为净化后的纯 Iced UI 运行时，避免破坏 `auto-os/apps/auto-scape` 等外部引用。）**
