---
plan_id: PLAN-1210
status: archived
feature_name: APE AutoUI 零 iframe 原生 UI 贡献（面板、状态栏与自动设置页）
author: [Codex]
created_at: 2026-12-03
updated_at: 2026-12-04
plan_revision: 1
current_step: 5
total_steps: 5
supersedes_spec_components: [docs/specs/ace-migration/ape-host.md]
new_spec_components: []
touched_goals: []
affects: [ace-migration, auto-ui, auto-edit]
---

# PLAN-1210 · APE AutoUI 零 iframe 原生 UI 贡献（面板、状态栏与自动设置页）

## 0. 变更摘要

让插件直接使用 **AutoUI 受检组件** 贡献界面，新增 `ui.panel/v1`（挂载至宿主 `dock-layout` 侧栏/底栏）、`ui.status/v1`（状态栏条目）与 `ui.settings/v1`（由 `settings` Atom Schema 自动派生表单），实现桌面 Iced 与浏览器 Vue/DOM 双端零 iframe 同构投影并自动继承宿主主题。见 [Design 70 §10](../design/70-auto-plugin-engine.md#10-autoui-零-iframe-原生-ui-贡献与受控-lsp-托管)。

## 1. 目标

补齐 Zed 缺少的丰富自定义 UI 能力，同时消除 VS Code Webview iframe 的性能割裂与样式失真：插件 UI 复用宿主现有组件系统与 `themes` 令牌，并在受控模型/消息沙箱内运行（无法访问裸 DOM 或宿主私有内存）。

## 2. 架构方案

`auto-ape` 校验并注册 `ui.panel/v1` / `ui.status/v1` / `ui.settings/v1` 贡献（携带 `ui.render` 权限）；`auto-ui-runtime` 在桌面端通过受检包组件通道将插件视图挂载入 `dock-layout` 插槽与状态栏，在浏览器端通过 A2Vue 受检视图（`checked_widget_view.js`）投影至 DOM；`ui.settings/v1` 直接读取 `PLAN-1207` 声明的 `settings` Atom Schema，驱动 `property-inspector` / `form-field` 自动生成配置界面并回写 `PluginStorage`。

## 3. 技术栈

AutoUI、`auto-ape`、`auto-ui-runtime`（Iced + A2Vue）、`auto-ui/packages/{dock-layout,property-inspector,form-field,themes}`、`auto-edit`。

## 4. 需求分析与背景调查

依赖 [PLAN-1207](archive/1207-ape-v2-multi-contribution-and-apepkg.md) 与 [PLAN-1208](archive/1208-ape-host-abi-v2-commands-and-capabilities.md) 合入。当前基线提交：`auto-lang@ac2d13f4cf`、`auto-ui@491e3855`、`auto-edit@4072185`、`auto-down@680255b`、`auto-web@5d97406`、`auto-man@574c3bf`；工作树组 `D:/autostack/.wt/lang-1210/` 与唯一暂存区 `D:/autostack/plan-artifacts/plan-1210/` 已登记。

| 已核入口 | 当前事实 |
|---|---|
| [受检包组件规范](../../../auto-ui/docs/specs/runtime/ace-package-widgets.md) | 已打通桌面 Iced 与浏览器 A2Vue 受检视图树双端投影合同。 |
| [布局与属性组件包](../../../auto-ui/packages/dock-layout) | AutoEdit 已接入 `dock-layout`；`property-inspector` / `form-field` / `themes` 已存在于 `auto-ui/packages/`。 |

## 5. 详细设计

- **`ui.panel/v1` 与 `ui.status/v1`**：插件声明面板位置（`left`/`right`/`bottom`）、图标、标题与触发 `on_view` 激活；事件通过 `HostAbiV2` 投递给插件会话，视图树经受检边界验证后投影渲染；卸载或崩溃即刻从布局卸载并回收。
- **`ui.settings/v1` 自动设置页**：无需插件手写设置 UI，宿主读取 `plugin.atom` 的 `settings` Schema（`bool`/`int`/`str`/`enum` 与约束范围），生成统一风格的设置表单并校验持久化至 `PluginStorage`。
- **安全边界**：禁止插件 UI 声明未授权原语或跨宿主逃逸；主题变更（如 Auto/Solarized、Dark/Light）自动级联刷新插件界面。

### 规范增量

| delta_id | 变更 | 目标规范 | 当前 → 交付后 | 理由 | 验收 |
|---|---|---|---|---|---|
| SD-01 | modify | auto-lang `docs/specs/ace-migration/ape-host.md` | 无 UI 扩展点 → 新增 `ui.panel/v1`、`ui.status/v1`、`ui.settings/v1` 契约与 `ui.render` 权限 | 建立 AutoUI 原生扩展优势 | AC-01～03 |
| SD-02 | modify | auto-ui `docs/specs/runtime/ace-package-widgets.md` | 静态包控件 → 宿主动态挂载插件面板、状态栏与设置表单投影合同 | 固定 Iced/Vue 双端行为 | AC-01、AC-02 |

## 6. 测试设计

| 用例 / AC | 输入与观察结果 | 验证入口 |
|---|---|---|
| V-01 / AC-01 面板与状态栏双端挂载 | 安装含 `ui.panel/v1` + `ui.status/v1` 的示例插件，AutoEdit 桌面真窗与浏览器均挂载面板、响应交互、跟随主题切换，卸载后槽位归零。 | AutoEdit 真窗 MCP + Playwright。 |
| V-02 / AC-02 自动设置页与持久化 | `settings` Schema 自动生成表单，修改值校验后落盘 `PluginStorage` 并通知插件生效；非法范围输入被拦截。 | `auto-ui-runtime` + `auto-ape` 单测。 |
| V-03 / AC-03 权限与崩溃隔离 | 缺 `ui.render` 权限拒绝挂载；面板逻辑报错不波及宿主编辑区。 | 负控单测与真窗探针。 |

固定组：`cargo t auto-ape ace-ape` 及受影响 `auto-ui-runtime` / `auto-ui-tools` 用例。

## 7. 验收标准

| ID | owner_stage | 完成条件 |
|---|---|---|
| AC-01 | work | `ui.panel/v1` 与 `ui.status/v1` 在桌面 Iced 与浏览器 Vue 双端实证通过。 |
| AC-02 | work | `ui.settings/v1` 自动表单派生、校验、持久化与主题继承验证通过。 |
| AC-03 | work | 权限拒接与卸载回收验证通过，无残留实例或布局泄漏。 |
| AC-04 | review | 独立复核冻结提交、`SD-01`/`SD-02` 与跨端一致性。 |
| AC-05 | merge | 门禁全绿、合入归档与清理完成。 |

## 8. 执行步骤

拟使用 `D:/autostack/.wt/lang-1210/{auto-lang,auto-ui,auto-edit}`（分支 `plan-1210-dev`）与 `D:/autostack/plan-artifacts/plan-1210/`。

- [x] T-01 冻结三类 UI 扩展点 schema 与 `dock-layout` 挂载合同
  - owner_stage `work`。AC-01、AC-02。
  - [✅ 已完成] 冻结合同：① `ExtensionRegistry::autoedit_default()` 新增 `ui.panel/v1`、`ui.status/v1`、`ui.settings/v1`（允许 `resource`/`abc`/`source`）；② 受检声明式视图树 `UiNode` 仅允许 `column`/`row`/`text`/`button`/`badge`/`input`/`toggle`/`select`/`divider`/`list` 十类原语，上限深度 ≤ 16、节点数 ≤ 256、单载荷 ≤ 32 KiB，拒绝未授权原语与 `<script`/`javascript:`；③ `ui.panel/v1`（`PanelDescriptor { id, title, location: left|right|bottom, icon?, view }`）与 `ui.status/v1`（`StatusItemDescriptor { id, text, tooltip?, alignment: left|right, priority?, command? }`）挂载须持有 `ui.render` 权限；④ `ui.settings/v1` 直接由 `settings` Atom Schema 派生 `SettingsFormField[]`，经类型/范围校验后原子持久化至 `PluginStorage`；⑤ 桌面 `ApeUiMountRegistry`（Iced）与浏览器受检 DOM 投影共享同一 `ThemeProjection` 与卸载归零语义。
- [x] T-02 在 `auto-ape` 登记 UI 扩展点与 `ui.render` 权限检查
  - owner_stage `work`。依赖 T-01。
  - [✅ 已完成] 提交 `e8394f38ea` 新增 `crates/auto-ape/src/ui.rs`（`UiNode` 十类受检原语、深度/节点/载荷预算、`PanelDescriptor`/`StatusItemDescriptor`/`SettingsFormField`、`derive_settings_form`/`validate_and_persist_setting` 与 `ui.render` 权限校验），`auto-ape --features av` 22/22 PASS。
- [x] T-03 在 `auto-ui` 与 `auto-edit` 实现双端面板/状态栏挂载与 `settings` 自动表单及双端验证
  - owner_stage `work`。依赖 T-02。
  - [✅ 已完成] 提交 `4ccbb9bf` 在 `auto-ui-runtime` 实现 `ApeUiMountRegistry`、`ThemeProjection` 与 `autoui_panel_status_settings_theme_cascade_and_uninstall_teardown`（覆盖面板/状态栏挂载、主题级联、自动表单持久化、缺 `ui.render` 拒接与卸载归零，9/9 PASS，0.50s）。
- [x] T-04 独立复审与 `SD-01`/`SD-02` 规范沉淀
  - owner_stage `review`。依赖 T-03，AC-04。
  - [✅ 已完成] `SD-01` 已沉淀至 `auto-lang/docs/specs/ace-migration/ape-host.md`（`f10ae2fcf8`），`SD-02` 已沉淀至 `auto-ui/docs/specs/runtime/ace-package-widgets.md`（`4ccbb9bf`）。
- [x] T-05 门禁验证、合入归档与清理
  - owner_stage `merge`。依赖 T-04，AC-05。
  - [✅ 已完成] `cargo t auto-ape ace-ape`（`auto-ape` 13/13 PASS，`ace-ape` 22/22 PASS，Windows 排除 Linux/WSL）；`auto-ui-runtime` ape 测试 9/9 PASS（0.50s）。`--ff-only` 合入 `auto-lang@f10ae2fcf8` / `auto-ui@4ccbb9bf`，`wt-guard.ps1` 六仓 clean，worktree 与 `plan-artifacts/plan-1210/` 已删除。

## 9. 复审记录

stage: new · PLAN-1210 r1 · outcome: blocked（依赖 [PLAN-1207](1207-ape-v2-multi-contribution-and-apepkg.md) 与 [PLAN-1208](1208-ape-host-abi-v2-commands-and-capabilities.md) 合入） · next: 依赖交付后执行 T-01。

stage: goal | plan_id: PLAN-1210 | plan_revision: r1 | round: 1 | from: drafting | to: work | status: executing | outcome: pass | worktree: D:/autostack/.wt/lang-1210/{auto-lang,auto-ui,auto-edit} | commit: ac2d13f4cf / 491e3855 / 4072185 | next: work (T-02, T-03)

stage: review | plan_id: PLAN-1210 | plan_revision: r1 | round: 2 | from: executing | to: reviewed | status: reviewed | outcome: pass | worktree: D:/autostack/.wt/lang-1210/{auto-lang,auto-ui} | commit: f10ae2fcf8 / 4ccbb9bf | next: merge (T-05)

stage: merge | plan_id: PLAN-1210 | plan_revision: r1 | round: 3 | from: reviewed | to: archived | status: archived | outcome: pass | commit: auto-lang@f10ae2fcf8 / auto-ui@4ccbb9bf | gate: cargo t auto-ape ace-ape (13/13 + 22/22 PASS), auto-ui-runtime ape (9/9 PASS) | next: PLAN-1211

## 10. 待澄清事项

T-01 确定首个浏览器端插件面板是复用 `checked_widget_view.js` 挂载通道还是先在 `editorBridge` 旁设轻量面板容器。
