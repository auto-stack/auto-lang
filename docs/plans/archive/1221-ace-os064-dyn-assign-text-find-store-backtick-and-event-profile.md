---
plan_id: PLAN-1221
status: archived
feature_name: ace-os064-dyn-assign-text-find-store-backtick-and-event-profile
author: [Antigravity]
created_at: 2026-12-04
updated_at: 2026-12-04

supersedes_spec_components: []
new_spec_components: []
touched_goals: [GOAL-002]

affects: [ace-core, ace-av]
current_step: 5
total_steps: 5
---

# [PLAN-1221] ACE OS-064 动态字段赋值装箱、包面 `.find()`、Store 反引号与事件 Profilie 修复

## 变更摘要

承接 [auto-os PLAN-064](../../../auto-os/docs/plans/064-ace-desktop-and-app-migration-batches.md) 在 `PLAN-1215` 落地后的首批复筛暴露出的 5 处明确根因缺陷，按最小根因一次性收口：
1. **`A22 (029-photo-gallery)` 动态元素字段赋值未装箱导致 `DynTypeMismatch`**：`resolve_dynamic_place_assign`（`resolve.rs:11506`）在 `place.op == PlaceOp::Set` 时直接发出 `RExprKind::ObjectSet`，未对 `VT::Dyn` 目标槽位执行 `check_push_value` + `coerce_dynamic`，导致 `.photos[i].fav = !.photos[i].fav` 把裸 `Bool` 写入 `Object`，随后读取 `.photos[i].fav` 触发 `TrapKind::DynTypeMismatch`。
2. **`A30 (040-downloader)` Store 声明解析缺少反引号模板脱糖**：`parse_age_store_declarations`（`cst/frontdoor.rs:757`）未调用 `fstr::desugar_backticks_age`（及错误 span 还原），导致 `store` 单元内的 `` `...${x}...` `` 报 `source.lex: unknown character \``。
3. **`A27 (024-charts)` 包面 `.find()` 接枝与 `int` 绑定缺失**：`needs_linked_text_predicates` / `graft_package_text_predicates`（`adapter.rs:862`）未把 `.find(` 与 `__av_text_find` 接枝到 `__std_text_find`，且显式 `var dot0 int = s.find(".")` 需要兼容 `-1`/Option 语义。
4. **`A09 (039-syslog)` 事件车道 `Collections` 拒绝借用 `str` 形参**：`derive_event_items`（`age_component.rs:10909`）在存在无类型列表字段/view-data 且包含 `str` 消息载荷形参时选择了 `SourceProfile::Collections`，被 `verify.rs:5681` 以 `verify.local-type: text types exist only in the text-i32-draft profile` 拒绝；应切至 `SourceProfile::Auto`。
5. **`A08 (028-launcher)` 单行分号语句语法阻塞**：`cst/project.rs:14871`（`empty_value_quirk`）对 `AgeH0 | AgeComponent | AgePackage` 的语句末尾判定补上 `text == ";"`（与 `}` 和换行同级），使 `.SetAppsVer(v) -> { .apps_ver = v; .RecomputeAdmit(); .ApplyFilter() }` 中的空参 `leading-dot` 调用在分号处干净收束而不重入 primary 报错；零改动 `auto-source.at`，冻结 grammar hash 不变。

## 目标

在不触碰 `crates/`（Category A）且不破坏 `ace-core` / `ace-av` 既有合同的前提下，修复上述 5 项缺陷并补齐独立正反例回归测试（`<=10s/例`），经独立只读复审 `PASS` 后合入 `master`。

## 执行步骤

- [x] T-01 创建独立 worktree `plan-1221` 并定位 5 项根因
- [x] T-02 实施 5 项修复（`resolve.rs` / `frontdoor.rs` / `adapter.rs` / `age_component.rs` / `project.rs`）
- [x] T-03 补齐 `ace-core` 与 `ace-av` 正反例回归测试并全量跑通
  - `ace-core --test conformance plan1221`: 3/3 PASS (`p1221_store_backtick_strings_compile_and_reject_unterminated`, `p1221_package_text_find_links_and_supports_int_and_option_bindings`, `p1221_singlefile_handler_semicolon_statements`)
  - `ace-core --test conformance` (`RUST_MIN_STACK=8388608`): 1109 passed, 2 failed（仅 `master` 既有基线红：`p1072_untyped_scalar_field_stays_rejected`、`p981_grammar_ids_match_the_recorded_frozen_values` `Closures`）
  - `ace-av --lib`: 48/48 PASS
  - `ace-av --test conformance`: `plan1221` 2/2 PASS、`plan1146` 4/4 PASS、`plan1152` 7/7 PASS、`plan1153` 13/13 PASS、`plan1215` 3/3 PASS；`plan981` 116 passed, 2 failed（仅 `master` 既有 `p107_chart_*` 基线红）
- [x] T-04 独立只读复审 `PASS`（`PLAN-1221 Code Reviewer`：Category A 零违规、5 项根因无 workaround、`ace-core` & `ace-av` `plan1221` 全过）
- [x] T-05 合入 `master`（`41b0434f0f`）、归档并清理 worktree
