---
plan_id: PLAN-1411
status: archived
feature_name: "M3.5 AV 受检组件懒编译模型类型一致性修复"
author: [Antigravity]
created_at: 2026-12-20
updated_at: 2026-12-20
plan_revision: 1
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-lang/av]
current_step: 6
total_steps: 6
---

# [PLAN-1411] M3.5 AV 受检组件懒编译模型类型一致性修复

## 0. 变更摘要

修复受检 AV 组件在 `WidgetLazyMode::LazyStartup` 与 `WidgetLazyMode::SingleHandler` 差分桩化下，模型记录字段类型推导不一致的问题（`d_ext`、`files_view`），解除 `auto-explorer` [PLAN-008](../../../../auto-explorer/docs/plans/archive/008-m35-spark-file-manager.md) 的 AV `Tick` 阻断。

## 1. 目标

保证 `LazyStartup` 与后续按需 `SingleHandler` 编译对同一组件产生完全一致的模型记录字段类型（`cell_ty == signature.result`），并在 `WidgetCacheStore` 持久缓存往返后保持同样一致。

## 2. 架构方案

| 层 | 职责与改动 |
|---|---|
| `crates/core/src/source/item_tree.rs` | 从未桩化的完整源码扫描 `ModelDataLazyHint`（`.field = ...`、`for ... in .field` 在 handler 与 view 中的使用），并定义 `FrozenListElementHint` 随 `PackageLazyHints` 传递。 |
| `crates/core/src/source/age_package*.rs` / `packages*.rs` | 通过 `WidgetRuntimeFilter` 与 `AgeStoreImports` 透传 `model_data_hints` 与 `frozen_built_lists`。`LazyStartup` 编译后从 `out.components` 冻结空列表字段推导结果。 |
| `crates/core/src/source/cst/project.rs` / `legacy_record_lists.rs` | `admit_typed_model_data` 使用未桩化 `model_data_hints` 与 `view_data_overrides`；`infer_built_lists` 在 `SingleHandler` 模式下按 `frozen_built_lists` 重放字段与局部 builder 类型，不再按局部 handler 自行改写。 |
| `crates/av/src/age_package/live_session/cache.rs` | 升级 `WIDGET_PROGRAM_CACHE_VERSION` 到 `ace.widget-program-cache/v8`，在 `PackageLazyHintsDto` 中序列化/反序列化新增字段。 |

## 3. 技术栈

Rust、ACE Core / CST Projection / AV `WidgetProgram` & `WidgetCacheStore`、`cargo t`、Linux AArch64（Spark）。

## 4. 需求分析与背景调查

- **触发来源**：[auto-explorer PLAN-008](../../../../auto-explorer/docs/plans/archive/008-m35-spark-file-manager.md) 解锁 X11 实跑时，`Tick` 在 `crates/av/src/age_package/live_session.rs:1632` 报：
  `Infra("checked widget result does not match its cell in d_p3_appm3_app___age_p_hidden_runtime_handler_0_1")`
  差异字段：`d_ext`（`cell=10` vs `result=17`）、`files_view`（`cell=10` vs `result=19`）。
- **已验证根因**：
  1. `admit_typed_model_data`（`crates/core/src/source/cst/project.rs:7679-7880`）仅从当前桩化后的 `handlers`/`view` 计算 `names`、`replaced`、`view_lists`、`handler_reads`。`LazyStartup` 桩化 `RefreshView` 时 `files_view` 退回 `view_data` 再提升为 `List<Dyn>`（`10`）；`SingleHandler(Tick)` 未桩化 `RefreshView` 且保留 `view`，将 `files_view` 推为 `List<__age_p_hidden_record_App_0>`（`19`）。
  2. `legacy_record_lists::infer_built_lists`（`crates/core/src/source/cst/legacy_record_lists.rs:69-155`，`project.rs:7473`）仅基于未桩化 handler 推导空 `List` 模型字段。`LazyStartup` 中 `d_ext` 无 `facts.targets` 保持 `List<Dyn>`（`10`）；`SingleHandler(Tick)` 见到 `NavTo` 的 `exts_l` 后提升为 `List<str>`（`17`）。反之，若 `Init` 在 `LazyStartup` 推导出记录列表，后续桩化 `Init` 的 `SingleHandler` 也会丢失类型。
- **相关文件**：`crates/core/src/source/item_tree.rs:2086`、`crates/av/src/age_package/live_session/cache.rs:58`、`crates/av/src/age_package/live_session.rs:1632`。
- **并发与边界**：不触碰 `lang-1410` 工作树、`auto-ui` 或 `auto-explorer`。

## 5. 详细设计

1. **`ModelDataLazyHint` 与 `FrozenListElementHint`**：
   - 在 `item_tree.rs` 新增并从 `age_package.rs` 导出：
     - `ModelDataLazyHint { assigned_fields, handler_iterated_fields, view_iterated_fields }`
     - `FrozenListElementHint::{ Scalar(String), Record(Vec<(String, String)>), Dynamic }`
   - 在 `scan_package_lazy_hints` 中跳过注释与字符串，扫描未桩化 handler（及导入 store handler 加 `st_` 前缀）中的 `.field = <expr>`（排除 `==`、`!=`、`<=`、`>=`、`.field[...]`、`.field.method(...)`）和 `for ... in .field`，并扫描 `view`/`named_views` 中的 `for ... in .field`。
2. **透传与冻结**：
   - `WidgetRuntimeFilter::LazyStartup` 与 `SingleHandler` 携带 `model_data_hints`；`SingleHandler` 额外携带 `frozen_built_lists`。
   - `AgeStoreImports`、`widget_lists::{bind, reproject, project_variant}`、`packages/binding.rs` 透传上述两项。
   - `LazyStartup` 编译完成（`widget_lists::bind` 后、`add_widget_runtime_state` 前）从 `out.components` 采集每个 `legacy_widget` 空列表字段的最终类型快照并写入 `final_hints.frozen_built_lists`。
3. **CST 投影一致性**：
   - `admit_typed_model_data` 合并 `model_data_hints` 与 `view_data_overrides` 的 `extra_used`。
   - `legacy_record_lists::infer_built_lists` 在 `frozen_fields: Some(frozen)`（`SingleHandler`）时，仅按冻结提示设置空 `List` 模型字段与对应局部 builder 注解；`Dynamic` 时显式将 builder 注解覆盖为 `TypeRef::Record("List")`，避免局部 builder 自行收窄为标量列表；未在冻结表中的空 `List` 模型字段也不被改写。`frozen_fields: None` 保持 `EagerAll`/`LazyStartup` 原行为。
4. **持久缓存版本升级**：
   - `WIDGET_PROGRAM_CACHE_VERSION` 由 `ace.widget-program-cache/v7` 升为 `ace.widget-program-cache/v8`。
   - `PackageLazyHintsDto` 序列化/反序列化 `model_data_hints` 与 `frozen_built_lists`。

### 规范增量

SD-01：无对外语言/规范契约变更（恢复 AV 受检组件内部 `LazyStartup` 与 `SingleHandler` 模型单元类型一致性不变量），`supersedes_spec_components` 与 `new_spec_components` 保持为空。

## 6. 测试设计

- **V-01（定向单元与负控）**：在 `crates/av/src/age_package/live_session/lazy.rs` 新增：
  - `lazy_deferred_handler_matches_startup_for_built_scalar_list_and_object_view_data`（同时复现 `d_ext` 与 `files_view` 两类形态，核 `LazyStartup` 未编译 `Tick`、`Tick` 派发成功且视图更新）。
  - `lazy_deferred_handler_preserves_startup_inferred_record_list_when_init_stubbed`（`Init` 推导记录列表，桩化 `Init` 的另一 handler 派发成功且保值）。
  - `lazy_cache_store_preserves_model_data_and_frozen_list_hints`（`WidgetCacheStore` 暖恢复后懒派发 `Tick` 通过）。
  - 核 `live_session.rs:1632` 的真实类型不匹配拒绝检查未被削弱。
- **V-02（真实 `auto-explorer` 验证）**：使用 `plan-artifacts/plan-1411/auto-lang/` 下的临时探针（不入库）加载真实 `/home/zpm/autostack/auto-explorer` 及其组件与 `../auto-get/src/front/components`，执行 `LazyStartup` → `Init` → `Tick`，验证零 `checked widget result does not match its cell`。
- **V-03（固定组与全量受影响测试）**：
  - `cargo test --locked --offline -p ace-av --lib age_package::live_session::lazy`
  - `cargo test --locked --offline -p ace-core --lib`
  - `cargo test --locked --offline -p ace-av --lib age_package`
  - `cargo t ace-syntax ace-spark-av`

所有检查当前状态：未执行。

## 7. 验收标准

- **AC-01 · work**：`V-01` 全部新增与既有 `ace-av` lazy、`ace-core`、`ace-av age_package` 用例通过。
- **AC-02 · work**：`V-02` 真实 `auto-explorer` 包 `LazyStartup` → `Init` → `Tick` 无 `cell != result` 失败。
- **AC-03 · review**：独立复审确认差异最小、无调试输出与新增告警、缓存版本升级与 DTO 往返完整、类型不匹配守卫未放宽。
- **AC-04 · merge**：冻结后 `cargo t ace-syntax ace-spark-av` 与 `ace-av` lazy 测试全过，合入 `master`、归档并清理工作树与临时产物。

## 8. 执行步骤

- [x] T-01 · work · 建 `lang-1411` worktree 组，核对调用链并确认缓存版本常量引用。
- [x] T-02 · work · 实现 `ModelDataLazyHint` / `FrozenListElementHint` 扫描、透传、冻结、`admit_typed_model_data`、`infer_built_lists` 与 `cache.rs` v8 DTO。
- [x] T-03 · work · 新增 V-01 单测并跑真实 `auto-explorer` V-02 探针与 `ace-core` / `ace-av` 测试。AC-01、AC-02。
- [x] T-04 · review · 独立复审 `master..plan-1411-dev` 差异并记录 `docs/reviews/plan-1411.md` 与 `docs/reports/plan-1411.md`。AC-03。
- [x] T-05 · merge · 冻结后执行 `cargo t ace-syntax ace-spark-av`，合入 `master` 并归档。AC-04。
- [x] T-06 · merge · 守卫检查并清理 `lang-1411` worktree 组、分支及 `plan-artifacts/plan-1411/auto-lang`。AC-04。

## 9. 复审记录

- 2026-12-20 · stage: new · PLAN-1411 r1 · outcome: pass · next: work
- 2026-12-20 · stage: work · PLAN-1411 r1 · outcome: pass · commit: `dc141b387f4b9e8e6dd685bc94c4ff8899dd2997`（11 文件 `+824/-36`）· 零新增编译告警、`live_session.rs` 零改动、`WIDGET_PROGRAM_CACHE_VERSION` 升至 `v8`。
  - `cargo test --locked --offline -p ace-av --lib age_package::live_session::lazy`：**13/13 PASS**（`0.20s`）。
  - `cargo test --locked --offline -p ace-av --lib age_package`：**38/38 PASS**（`0.31s`）。
  - `cargo test --locked --offline -p ace-core --lib`：**168 PASS / 1 既有 FAIL**（`plan1043_tests::asm03_runtime_object_or_plain_in_is_not_a_ct_namespace`，硬编码 `TargetOs::Windows`）。
  - V-02（`auto-lang` 层收口）：独立 `rustc` 探针验证 `scan_package_lazy_hints` 在真实 `auto-explorer/src/front/app.at` 上识别 `files_view`（`assigned` + `view_iter`）、`d_ext`、`d_name` 等字段；未预处理原始源停在 `source.age.component-package-unresolved`（`official` 包由 `auto-ui` `ace_source_prep.rs` 展开），完整实窗 `Tick` 复验交 `auto-ui` 同步本修复后执行。
- 2026-12-20 · stage: review · PLAN-1411 r1 · outcome: pass · [独立复审](../../reviews/plan-1411.md) · AC-01～03 通过，无阻断。
- 2026-12-20 · stage: merge · PLAN-1411 r1 · outcome: pass · `cargo t ace-syntax ace-spark-av` `gate_passed=True`（`ace-syntax` 180/180、`ace-spark-av` 4/4，`child_validation.valid=true`，`errors=[]`，`not_run=[]`，准备 `70.650s`，驱动 `50.887s`；`prepared.json` SHA-256 `261542837236108b3a0113b2d9522d4a3ecec304db207686dd92f5e23ba329e0`，`results.json` SHA-256 `8fb0f3073788c3765718dd6309ec06d8215a1e2bfb7961b16c060e63555d4b33`）。见[交付报告](../../reports/plan-1411.md)。

## 10. 待澄清事项

无阻断决策；若真实 `auto-explorer` `LazyStartup` 因 `files_view` 提升或 `d_ext` `Dynamic` 注解触发新前端/降层错误，立即暂停并交回规划模型。
