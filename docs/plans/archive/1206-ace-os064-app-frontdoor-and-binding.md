---
plan_id: PLAN-1206
status: archived
feature_name: ace-os064-app-frontdoor-and-binding
author: [Antigravity]
created_at: 2026-12-03
updated_at: 2026-12-03

supersedes_spec_components: []
new_spec_components: []
touched_goals: [GOAL-002]

affects: [ace-core, ace-av]
current_step: 1
total_steps: 5
---

# [PLAN-1206] ACE OS-064 应用前门与绑定根因修复

## 变更摘要

为打通 [auto-os PLAN-064](../../../auto-os/docs/plans/064-ace-desktop-and-app-migration-batches.md) 在 `UI-146`（`auto-ui @ 5306915b`）包分流修复后暴露的三类共用 `ace-core` 编译/绑定阻塞，在独立计划工作树中按根因修复并建立正反例回归测试：
1. **A22 (`029-photo-gallery`) · `Dyn` 文本大小写方法**：`resolve.rs` 对 `VT::Dyn` 仅放行 `contains | starts_with | ends_with`，缺 `lower | upper | to_lower | to_upper`（`p.title.lower().contains(ql)`）。另核实 `Storage`（大写 `S`）在旧 `auto-lang`/`stdlib`/`auto-ui-compiler` 均不存在，旧契约恒为小写 `storage.get/set`，归 A22 产品侧迁移。
2. **A21 (`020-music-player`) / A23 (`031-paint`) / `D-1153-03` · `no local named self in scope`**：
   - **A21**：`auto-music/src/front/app.at:118` 在 `view mini` 中写 `button (onclick: .PrevTrack)`，消息 `PrevTrack` 声明在 `PlayerStore` 而非 `App` 自身 `msg {}`；`inline_stores` 将 store 消息前缀为 `St_PrevTrack` 并入 `node.messages`，但 `rewrite_store_view_items` 未同步改写 view 事件绑定 `.PrevTrack` → `.St_PrevTrack`，导致 `event_binding_msg` 漏判并落入 `hidden_value_fn` 报 `no local named self`。
   - **A23**：`auto-paint/src/front/app.at:247` 在 `while k < .palette.len()` 中读取 `.palette[k]`（`var palette = [...]` 为只读 `view_data` 字符串列表）；`rewrite_view_data_reads_in` 因 `pending_surfaces = true` 跳过 `ExprKind::Index` 基座改写，留下 `self.palette` 报 `no local named self`。按需将读到的 `view_data` 列表物化并放行索引基座改写（保留 `for r in .rows` 待定面拒绝）。
   - **`D-1153-03`**：在包面复测同一 handler 两次调用同一 helper、`for` 循环读写 model 字段及 `while` 循环读写类型化列表字段均已通过，补齐 `for` / `while` / 重复 helper 永久正反例测试后关闭 `D-1153-03`。
3. **A04 (`auto-term`) / A17 (`auto-chat`) / A26 (`auto-explorer`) / A27 (`auto-charts`) · `expected fn, found widget` 掩盖的前门解析缺口**：
   - **A04 + A27**：`age-on-widget-stmt` 与 `age-on-branch-stmt` 缺失 `loop` / `break` / `continue` 语句臂（A04 `loop { if i >= npanes { break } ... }`；A27 `bar_chart.at:170` `while base > rawm { ... if guard > 12 { break } }`）。
   - **A04**：`age-use-module-item` 仅接受带 `: sym` 的导入，拒绝裸 `use back.api`（A04 `app.at:26`）。
   - **A17**：`age-on-widget-stmt` / `age-on-branch-stmt` 缺失 `store.<field> = <expr>` 赋值臂（A17 `app.at:187,193` `store.show_conv_list = ...` / `store.login_secret = ...`）；且 `age-param-ty` 缺失 `[]T` 数组参数类型写法（`chat_sidebar.at:9` `contacts: []Contact`）。
   - **A26**：`age-event-key` 缺失保留字 `ext` 臂（`FileIcon (is_dir: ..., ext: ..., size: 36) {}`）。
   - **A27**：模块顶层 `design { theme: "Auto" mode: "light" }`（`app.at:26-29`）在 `age-package` 顶级 `item` 位被拒，接纳并绑定到根 widget。

## 目标

在不破坏已有 `ace-core` / `ace-av` 合同与 `PLAN-1190` 在途工作的前提下，一次性消除上述三组上游根因阻塞，每项补齐独立正反例回归测试（<=10s/例），经独立只读复审后合入 `master`。

## 架构方案

- 仅修改 `experimental/ace/grammars/auto-source.at`、`experimental/ace/crates/core/src/source/{resolve,age_component,age_package,cst/project,cst/frontdoor}.rs` 及其测试文件，不触碰 `crates/`（Category A）及 `.wt/lang-1190/` 在途文件。
- 语法改动同步刷新 `experimental/ace/crates/core/tests/cases/plan981_grammar_scope.rs` 中受影响 profile 的冻结 grammar hash。

## 需求分析与背景调查

- 参考基线：`auto-lang master @ c99b0accc3`；相关历史：`D-1153-03`（`KNOWN-DEBT-AND-RISKS.md:25`）、`PLAN-1153`、`PLAN-1190`（`1190-ace-w2-w3-desktop-closeout.md`）、`PLAN-064`（`auto-os/docs/plans/064-ace-desktop-and-app-migration-batches.md:956-966`）。
- 为避免与 `.wt/lang-1190/` 发生合并冲突，不改动 `materialize_mutable_view_data_lists` 等 1190 独占区域；A23 的 `view_data` 下标读取通过既有 `rewrite_view_data_reads_in` + `handler_reads_view_data` 通道实现。

## 详细设计

1. **`resolve.rs` (`VT::Dyn` 文本大小写)**：在 `recv.vt == VT::Dyn && to_word.is_none() && args.is_empty()` 分支中，新增 `matches!(name.name.as_str(), "to_upper" | "to_lower" | "lower" | "upper")`，先 `Self::coerce_dynamic(recv, VT::Str)` 再走 `__ace_text_upper` / `__ace_text_lower`，返回 `VT::StrOwned`。
2. **`age_component.rs` + `cst/`（A21 / A23 / D-1153-03）**：
   - **A21**：在 `inline_stores` 将 `store.messages` 并入 `node.messages` 时收集原消息名 → `St_<key>` 映射，并在 `rewrite_store_view_items` 中对 `en.is_event` 的 `.Msg` / `.Msg(...)`（仅当 `Msg` 不在 widget 自有原 `messages` 中时）改写为 `.St_<key>`。
   - **A23**：在 `rewrite_view_data_reads_in` 移除 `ExprKind::Index` 对 `pending_surfaces` 的基座跳过，使 `.palette[k]` 改写为物化局部 `__age_s_0_palette[k]`；同步更新 `p105_list_index_expr_projects` 与 `p1153_package_handlers_bind_view_data_reads_outside_the_pending_surfaces` 对索引的期望（保留 `for r in .rows` 拒绝）。
3. **`auto-source.at` + `cst/project.rs` + `age_component.rs`（A04 / A17 / A26 / A27）**：
   - `age-on-widget-stmt` & `age-on-branch-stmt` 新增 `loop-stmt`、`break`、`continue`（`age-package` / `age-component`）及 `age-on-store-assign`（`store.<field> = <expr>`，投影为 `ComponentStmt::Assign` 到 `store_field` 或 `store.<field>`，由 `inline_stores` 解析校验）。
   - `age-use-module-item` 允许可选 `: imports`（裸 `use back.api`）。
   - `age-param-ty` 增加 `[]T`（`lbracket rbracket` + 元素类型）臂。
   - `age-event-key` 增加 `r-ext` 臂（`ext:`）。
   - 顶层 `item` 在 `age-package` 接受 `age-design-member`，并在 `project_packages_front_with_widget_lists` 将模块顶层 `design` 挂接到主 widget（仅当 widget 自身未声明 `design` 时）。

## 测试设计

- `experimental/ace/crates/core/tests/cases/plan1206_os064_frontdoor_and_binding.rs`：覆盖每项修复的正反例（`Dyn.lower()` 正例与非文本 `Dyn` 错型、`view mini` store 事件绑定与未知消息拒、`view_data` 索引与越界/未知字段、`for`/`while`/重复 helper 正反例、`loop`/`break`/`continue`、裸 `use mod.sub`、`store.field = expr`、`[]T` 参数、`ext:` 属性键、顶层 `design`），全部 `<=10s`。
- `experimental/ace/crates/av/tests/`（或 `ace-av` 现有运行测试）：运行期验证 `Dyn.lower()`（含非文本 `Dyn` trap）与 `while` 索引 `view_data` / model 字段的真实 AV 执行结果。

## 验收标准

- AC-01：上述 3 组修复均落地且 `ace-core --test conformance` 与 `ace-av` 回归零新增失败。
- AC-02：所有新增正反例测试通过且单测 `<=10s`；`D-1153-03` 验证闭合。
- AC-03：独立只读复审 `PASS`（零 workaround），合入 `master` 并清理工作树。

## 执行步骤

- [x] T-01 创建 `lang-1206` 工作树并验证 3 组基线复现
- [x] T-02 实施 `Dyn.lower()`、`view mini` store 事件绑定、`view_data` 索引及 `D-1153-03` 回归
- [x] T-03 实施 `auto-source.at` 与 `cst/` 前门修复并刷新冻结 grammar hash
- [x] T-04 运行 `ace-core` / `ace-av` 回归与独立只读复审
- [x] T-05 合入 `master`、关闭 `D-1153-03`、归档并清理工作树

## 复审记录

- **2026-12-03 独立只读复审（`research` subagent）**：`PASS`。核验 `c00a5200cb` 全量 diff 仅涉及 `experimental/ace/`（零 `crates/` 改动、零 workaround），16 个邻近 grammar profile 保持字节一致，所有正反例均覆盖编译与 AV 运行期。
- **测试实证**：
  - `cargo test -p ace-av --test conformance -- plan1206 -- --test-threads=1` -> `2 passed; 0 failed`
  - `RUST_MIN_STACK=8388608 cargo test -p ace-core --test conformance -- --test-threads=4` -> `1100 passed; 2 failed`（仅 `master` 既有基线红：`p1072_untyped_scalar_field_stays_rejected` 与 `p981_grammar_ids_match_the_recorded_frozen_values` `Closures` hash，零新增失败）。

## 待澄清事项
