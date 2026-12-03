---
plan_id: PLAN-1208
status: drafting
feature_name: APE 双向宿主 ABI v2、命令系统与细粒度能力门控
author: [Codex]
created_at: 2026-12-03
updated_at: 2026-12-03
plan_revision: 1
current_step: 0
total_steps: 5
supersedes_spec_components: [docs/specs/ace-migration/ape-host.md]
new_spec_components: []
touched_goals: []
affects: [ace-migration, auto-ui, auto-edit]
---

# PLAN-1208 · APE 双向宿主 ABI v2、命令系统与细粒度能力门控

## 0. 变更摘要

在 [PLAN-1207](1207-ape-v2-multi-contribution-and-apepkg.md) 多贡献包模型之上，新增双向宿主 ABI v2 与三个核心编辑器扩展点：`editor.command/v1`、`editor.diagnostics/v1`、`editor.action/v1`，并将细粒度能力表（`editor.read`、`editor.edit`、`storage.plugin`、`net.http`、`fs.workspace.read`）接入既有权限增权挂起审批机制。见 [Design 70 §9](../design/70-auto-plugin-engine.md#9-双向宿主-abi-v2能力门控与安全点在线热替换)。

## 1. 目标

使插件能够响应命令面板命令、输出结构化诊断（行/列/严重度/消息）、返回经编辑器撤销栈原子应用的 `TextEdit[]`，并在严格能力白名单下读写隔离插件 KV 与工作区只读文件，同时始终不暴露裸缓冲区指针。

## 2. 架构方案

在 `auto-ape` 定义 `HostAbiV2` 契约、`CommandDescriptor`/`DiagnosticItem`/`TextEdit` 校验器及 `PluginStorage`（`<root>/hosts/<host_id>/storage/<plugin_id>.json` 有界 KV，≤ 64 KiB）；在 `auto-ui-runtime` 与 `auto-edit` 接入命令注册、诊断渲染与原子 `TextEdit[]` 事务应用（带 `docRevision` 乐观并发校验）。

## 3. 技术栈

Rust、APE `HostAbiV2`、AV text/json 边界、`auto-ui/packages/command-palette`、`auto-edit`。

## 4. 需求分析与背景调查

依赖 [PLAN-1207](1207-ape-v2-multi-contribution-and-apepkg.md) 合入。基线参考：`auto-lang@73e9777fdb`、`auto-ui@929bf947`、`auto-edit@8a50610`。

| 已核入口 | 当前事实 |
|---|---|
| [APE 宿主扩展点表](../../crates/auto-ape/src/store.rs) | 仅登记 `editor.syntax/v1` 与 `editor.outline/v1`，`av.rs` 仅支持 `main(str) []int`。 |
| [命令面板包](../../../auto-ui/packages/command-palette) | AutoUI 已有 `command-palette` 组件包，可作为 `editor.command/v1` 消费者入口。 |
| [编辑器核心桥](../../../auto-ui/crates/auto-ui-runtime/src/ui/code_editor/core/ape.rs) | 已有代次与文档修订号校验，扩展为命令/诊断/编辑事务调度。 |

## 5. 详细设计

- **扩展点契约**：
  - `editor.command/v1`：声明命令 ID、标题、可选快捷键与 `when` 条件，触发时按 `on_command` 激活插件执行。
  - `editor.diagnostics/v1`：输出 ≤ 256 条 `{ start, end, severity, code, message }`，经 UTF-8 边界与长度校验后渲染。
  - `editor.action/v1`：返回 `{ base_revision, edits: [{ start, end, new_text }] }`，校验不重叠、UTF-8 边界及 `base_revision == current_revision` 后经编辑器撤销栈单事务应用；过期修订丢弃。
- **细粒度能力与增量审批**：能力表新增 `editor.read`、`editor.edit`、`storage.plugin`、`net.http`（声明允许域名/前缀）、`fs.workspace.read`（禁止工作区外路径与 `..`）。未声明或未审批的能力调用由宿主边界拒绝（`ape.permission`），更新新增能力自动进入 `pending`/`approve-update`。

### 规范增量

| delta_id | 变更 | 目标规范 | 当前 → 交付后 | 理由 | 验收 |
|---|---|---|---|---|---|
| SD-01 | modify | auto-lang `docs/specs/ace-migration/ape-host.md` | 纯函数高亮/大纲 → 双向宿主 ABI v2、命令/诊断/原子编辑与能力门控 | 支撑 IDE 级交互插件 | AC-01～03 |
| SD-02 | modify | auto-edit `docs/specs/modules/editor-store.md` | 仅高亮/大纲 → 命令面板集成、诊断视图与撤销安全 `TextEdit[]` | 固定产品消费行为 | AC-02 |

## 6. 测试设计

| 用例 / AC | 输入与观察结果 | 验证入口 |
|---|---|---|
| V-01 / AC-01 命令与原子编辑 | 命令触发插入/格式化 `TextEdit[]`，单步 `Undo` 完整回退；过期 `base_revision` 与重叠编辑区间被拒绝且正文零破坏。 | `auto-ape` + `auto-ui-runtime` 单测 + AutoEdit 真窗探针。 |
| V-02 / AC-02 能力门控与隔离 KV | 无 `editor.edit` 权限拒绝编辑、越界 `fs.workspace.read` 拒绝、`storage.plugin` 跨插件隔离；权限增权进入 `pending` 直至审批。 | `auto-ape` 权限负控单测。 |
| V-03 / AC-03 诊断渲染 | 插件输出诊断在编辑器可见，修正文本后诊断清除。 | `auto-ui-runtime` + AutoEdit 探针。 |

固定组：`cargo t auto-ape ace-ape` 及受影响 `auto-ui-runtime` `ape` 用例。

## 7. 验收标准

| ID | owner_stage | 完成条件 |
|---|---|---|
| AC-01 | work | `editor.command/v1`、`editor.diagnostics/v1`、`editor.action/v1` 正例与过期/越界负控全通过。 |
| AC-02 | work | 五类细粒度能力门控、隔离 KV 与权限增权挂起全通过；AutoEdit 真窗闭环验证通过。 |
| AC-03 | work | 编译与单测无回归，旧 `editor.syntax/v1` 与 `editor.outline/v1` 兼容保持。 |
| AC-04 | review | 独立复核冻结提交、`SD-01`/`SD-02` 与无 workaround。 |
| AC-05 | merge | 门禁全绿、按序快进合入、归档与清理完成。 |

## 8. 执行步骤

拟使用 `D:/autostack/.wt/lang-1208/{auto-lang,auto-ui,auto-edit}`（分支 `plan-1208-dev`）与 `D:/autostack/plan-artifacts/plan-1208/`。

- [ ] T-01 冻结双向宿主 ABI v2 数据格式与能力白名单
  - owner_stage `work`。AC-01、AC-02。
- [ ] T-02 在 `auto-ape` 实现三类新扩展点校验、能力门控与 `PluginStorage`
  - owner_stage `work`。依赖 T-01，修改 `crates/auto-ape`。
- [ ] T-03 在 `auto-ui` 与 `auto-edit` 接入命令触发、诊断与原子 `TextEdit[]` 应用及真窗探针
  - owner_stage `work`。依赖 T-02。
- [ ] T-04 独立复审与 `SD-01`/`SD-02` 规范沉淀
  - owner_stage `review`。依赖 T-03，AC-04。
- [ ] T-05 门禁验证、合入归档与清理
  - owner_stage `merge`。依赖 T-04，AC-05。

## 9. 复审记录

stage: new · PLAN-1208 r1 · outcome: blocked（依赖 [PLAN-1207](1207-ape-v2-multi-contribution-and-apepkg.md) 合入） · next: 依赖交付后执行 T-01。

## 10. 待澄清事项

`net.http` 在 AV 同步入口中采用有界单次请求还是在 [PLAN-1209](1209-ape-resident-sessions-and-safepoint-hotswap.md) 常驻会话中异步挂起恢复，在 T-01 明确边界。
