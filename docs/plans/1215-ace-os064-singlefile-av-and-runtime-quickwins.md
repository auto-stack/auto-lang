---
plan_id: PLAN-1215
status: execution_done
feature_name: ace-os064-singlefile-av-and-runtime-quickwins
author: [Antigravity]
created_at: 2026-12-03
updated_at: 2026-12-04

supersedes_spec_components: []
new_spec_components: []
touched_goals: [GOAL-002]

affects: [ace-core, ace-av]
current_step: 5
total_steps: 5
---

# [PLAN-1215] ACE OS-064 单文件 AV 车道与运行期/MIR/JSON/词法快赢修复

## 变更摘要

承接 [auto-os PLAN-064](../../../auto-os/docs/plans/064-ace-desktop-and-app-migration-batches.md) 在 `auto-lang @ 73e9777fdb` + `auto-ui @ 929bf947`（含 `PLAN-1190` 与 `PLAN-1206`）复筛后暴露的 **7 个高性价比单点上游阻塞**（修复后可直接解锁对应独立产品仓进入 `B-Axx-I/V/R` 交付，其中 `A30` 同时解锁 `A29 auto-scape` 下载交接）：
1. **`A12 (012-clock)`**：单文件 AV 车道 `str` 参数事件派发报 `Infra("entry argument #0 has kind str, param slot type 4 — admission violation")`（`experimental/ace/crates/av-core/src/av.rs:4642`）。
2. **`A08 (028-launcher)` & `A09 (039-syslog)`**：单文件 AV 车道裸标签槽报 `source.age.structure: expected spacer at the declared bare-tag slot`。
3. **`A15 (015-notes)`**：`source.unsupported: view is not part of this source profile`。
4. **`A22 (029-photo-gallery)`**：`Storage.get/set` 改为 `storage.get/set` 后报 `verify widget runtime MIR in d_p3_appm3_app___age_p_hidden_runtime_handler_0_0: Invalid { code: "mir.use-after-move", message: "read of moved slot __age_s_0_photos (list source)" }`。
5. **`A27 (024-charts)`**：`source.json-argument: app::app:129:177: json value primitive json.parse has no overload for (Dyn)`。
6. **`A30 (auto-get)`（兼解锁 `A29 auto-scape` 下载交接）**：`source.lex: unknown character \``（反引号词法）。

## 目标

在不破坏 `ace-core` / `ace-av` 既有合同的前提下，按根因逐项消除上述 6 类共 7 个 App 的上游阻塞，每项补齐独立正反例回归测试（`<=10s/例`），经独立只读复审后合入 `master`。

## 架构方案

- 仅修改 `experimental/ace/`（`crates/core/`、`crates/av/`、`crates/av-core/`、`grammars/auto-source.at`）及其测试，不触碰 `crates/`（Category A）。
- 语法改动同步更新 `plan981_grammar_scope.rs` 受影响 profile 的冻结 grammar hash，邻近 profile 保持字节一致。

## 详细设计

1. **`A12` (`av-core/src/av.rs:4642` + `ace-av`)**：核实 `SelectTab(str)` / `SetDialMode(str)` 在 `entry argument` admission check 中的参数槽位类型映射（slot type 4 vs `str`），按根因支持单文件 AV 车道 `str` 参数事件派发并保持错型参数拒绝。
2. **`A08` / `A09` (`age_component.rs` / `cst/`)**：支持单文件组件车道对裸标签槽的实际合法写法（或仅在确属非法空槽时拒绝），消除 `expected spacer at the declared bare-tag slot` 误杀。
3. **`A15` (`auto-notes`)**：核实 `notes` 在 `--internal-vm-exec-ace` 入口下命中 `source.unsupported: view is not part of this source profile` 的前门路由/语法原因并补齐支持。
4. **`A22` (`mir.use-after-move` on `__age_s_0_photos`)**：修复 `view_data` 列表源在隐藏/运行期 handler 中被多次读取或移动后的 MIR 所有权/借用降级，确保 `read of moved slot` 不再触发。
5. **`A27` (`json.parse(Dyn)`)**：在 `resolve.rs` 为 `json.parse` 增加 `VT::Dyn` 重载（经 `coerce_dynamic(arg, VT::Str)` 在运行期校验为字符串，非字符串按契约 trap）。
6. **`A30` (`source.lex: unknown character \``)**：在 `ace-core` 词法器支持反引号字符串/模板或原产品所用反引号字面量语法。

## 验收标准

- AC-01：上述 6 类修复落地且 `ace-core --test conformance` 与 `ace-av --test conformance` 零新增失败。
- AC-02：每项均有独立正反例编译/执行测试（`<=10s/例`），且用 `auto-ui-tool --internal-vm-exec-ace` 实测 `A12/A08/A09/A15/A22(probe)/A27/A30` 原入口通过。
- AC-03：独立只读复审 `PASS`（零 workaround），合入 `master` 并清理工作树。

## 执行步骤

- [x] T-01 创建独立 worktree 并复现上述 6 类最小用例
- [x] T-02 实施 `A12` (`component_event_sessions.rs` 补 `TEXT_RUNTIME_CAPABILITY`)、`A08/A09` (`auto-source.at` 单文件 `for ... key:` + `age-view-entry-sep` `;`/`,`)；核实 `A15` (`auto-notes` `view fn`) 根因位于 `auto-ui/crates/auto-ui-runtime/src/ui/ace_source_prep.rs:4871` (`base + off` 双加偏移)，转 `auto-ui` 伴随修复落地
- [x] T-03 实施 `A22` (`resolve.rs` `let`/`var` 改用 `is_age_state_slot`)、`A27` (`resolve.rs` `json.parse(Dyn)` coerce) 与 `A30` (`fstr.rs` `desugar_backticks_age` + `frontdoor.rs` `PackagesFace::Age`) 修复
- [x] T-04 补齐正反例测试 (`plan1215_age_syntax_and_backticks.rs`、`plan1215_av_quickwins.rs`)、更新 `plan981_grammar_scope.rs` 仅 `AgeComponent`/`AgePackage` 冻结哈希并跑 `ace-core`/`ace-av` 回归
- [ ] T-05 独立只读复审 `PASS` 后合入 `master` 并归档清理
