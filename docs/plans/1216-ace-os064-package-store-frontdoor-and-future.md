---
plan_id: PLAN-1216
status: executing
feature_name: ace-os064-package-store-frontdoor-and-future
author: [Antigravity]
created_at: 2026-12-03
updated_at: 2026-12-04

supersedes_spec_components: []
new_spec_components: []
touched_goals: [GOAL-002]

affects: [ace-core, ace-av]
current_step: 2
total_steps: 5
---

# [PLAN-1216] ACE OS-064 包面 Store 投影、剩余前门语法与 future/await 修复

## 变更摘要

承接 [auto-os PLAN-064](../../../auto-os/docs/plans/064-ace-desktop-and-app-migration-batches.md) 在 `auto-lang @ 73e9777fdb` + `auto-ui @ 929bf947` 复筛后暴露的 **15 个多单元包面深度阻塞**，按三组共因集中收口：
1. **Store 与跨单元绑定（7 Apps）**：
   - `A01 (auto-kanban)`：`source.age.component-event: on St_LoadCurrent assigns undeclared model field meta`
   - `A18 (018-book-reader)`：`source.age.component-event: on St_ImportBook assigns undeclared model field last_import`
   - `A05 (037-klondike)`：`source.age.component-unsupported: .store.waste_card is not a field of the store declaration (S1)`
   - `A06 (036-tetris)`：`source.age.store-import: cannot project Store declarations in app::tetris_store: source.syntax: expected fn, found store`
   - `A16 (016-calendar)`：`source.age.store-import: cannot project Store declarations in app::calendar_store: source.age.handler-return-value: a widget handler cannot return a value`
   - `A17 (017-chat)`：`source.age.component-unsupported: model has no field store. Declare the store in the same package unit.`
   - `A25 (026-database)`：`source.age.store-import: Store dependency filter_tree conflicts with an import in this widget`
2. **剩余包面前门语法（5 Apps）**：
   - `A04 (auto-term)`、`A10 (jade-edit` 经 `\u{XXXX}` 探针后)、`A14 (014-weather` `module map_view::map_view`)、`A26 (027-file-manager` 经 `\u{1f}/\u{1e}` 探针后)：均命中 `source.syntax: expected fn, found widget`
   - `A13 (013-todo)`：`source.syntax: module app::types: expected field or method, found link`
3. **`future` / `.await` 类型与投影（3 Apps）**：
   - `A19 (023-realworld)`：`source.age.await: app::app:3:1: a deferred ~T value must be explicitly .awaited; do not discard an unawaited future`
   - `A23 (031-paint)`：`source.type-mismatch: app::app:600:24: both operands of == must have the same type (future vs Str)`
   - `A24 (025-sys-monitor)`：`source.type-mismatch: app::app:1:1: field access requires a record-typed value, found future`

## 目标

在不破坏 `ace-core` / `ace-av` 既有合同的前提下，按根因分三组修复上述包面 Store 投影、剩余前门语法与 `future`/`.await` 阻塞，每项补齐独立正反例回归测试（`<=10s/例`），经独立只读复审后合入 `master`。

## 架构方案

- 仅修改 `experimental/ace/`（`crates/core/`、`crates/av/`、`grammars/auto-source.at`）及其测试，不触碰 `crates/`（Category A）。
- 语法改动同步更新 `plan981_grammar_scope.rs` 受影响 profile 的冻结 grammar hash，邻近 profile 保持字节一致。

## 详细设计

1. **Store 与跨单元绑定**：
   - 核查 `age_component.rs` `inline_stores` / `project_store_decls` 对多模块 store 导入（`A06`、`A17`、`A25` 同名冲突消解）、Store 衍生/只读属性与 model 字段集合合并（`A01`、`A05`、`A18`），以及 Store helper/handler 的合法 `return`（`A16`）。
2. **剩余前门语法**：
   - 逐一缩出 `A04`/`A10`/`A14`/`A26` 触发 `expected fn, found widget` 的具体未覆盖语法节点并在 `auto-source.at`（`profiles: [age-package]`）+ `cst/project.rs` 补齐；在类型声明文法补齐 `link` 成员（`A13`）。
3. **`future` / `.await`**：
   - 对齐包面 HTTP/异步调用与 `~T` 返回值在 `on {}` handler 中的自动/显式 `.await` 语义（`A19`、`A23`、`A24`），确保异步结果在比较与字段访问前完成解包且未消费 `future` 诊断准确。

## 验收标准

- AC-01：上述 3 组修复落地且 `ace-core --test conformance` 与 `ace-av --test conformance` 零新增失败。
- AC-02：每项均有独立正反例编译/执行测试（`<=10s/例`），且用 `auto-ui-tool --internal-vm-exec-ace` 实测覆盖对应产品原入口。
- AC-03：独立只读复审 `PASS`（零 workaround），合入 `master` 并清理工作树。

## 执行步骤

- [x] T-01 创建独立 worktree 并缩出 3 组最小复现用例
- [ ] T-02 实施包面 Store 与跨单元绑定修复（`A01/A05/A06/A16/A17/A18/A25`）
- [ ] T-03 实施剩余前门语法与 `link` 修复（`A04/A10/A13/A14/A26`）
- [ ] T-04 实施 `future` / `.await` 类型修复（`A19/A23/A24`）并补齐全套回归测试
- [ ] T-05 独立只读复审 `PASS` 后合入 `master` 并归档清理

## Wave 1 实施记录（零语法哈希变更）

- **`A27` (`Dyn.replace`)**：`resolve.rs` 为 `VT::Dyn` 的 `.replace(...)` 补充 `coerce_dynamic(recv, VT::Str)` + `resolve_std_text_method` 路由。
- **`A10`/`A26` (`\uXXXX`)**：`lexer.rs` 与 `cst/lex.rs` 在保留 `\u{...}` 的同时支持 4 位十六进制 `\uXXXX` 并复用 `text.invalid-scalar` / `text.invalid-escape` 校验。
- **`A09` (`auto-syslog` 事件 profile)**：`age_component.rs` `derive_event_items` 当 `node.messages` 含 `str` 载荷时同步切 `SourceProfile::Auto`。
- **`A05`/`A18` (未注解 store 字段)**：`cst/project.rs` / `age_component.rs` / `packages/binding.rs` / `age_package.rs` 为无类型 `null`/`nil` 与 `{ ... }` 字面量 store 字段提供 `ACTOR_PAYLOAD_TYPE` (`VT::Dyn`) / `INFERRED_OBJECT_TYPE` (`VT::Object(Dyn)`) 投影。
- **`A25` (Store 共享导入)**：`packages/binding.rs` 对 Store 继承导入与组件显式导入指向同一模块后缀路径时视为等价。
- **异步 `.await` 合同**：按已落主 `PLAN-1173` 裁定，`ace_back_api` 生成 `~T` 客户端，调用方未写 `.await` 属产品迁移面（`A19/A23/A24`），保留 `source.age.await` / `found future` 显式拒绝合同。

## Wave 2 实施记录（零语法哈希变更）

- **`A24` (`__std_text_compare` 接枝)**：`adapter.rs` 新增 `graft_package_text_compare`，并在 `age_package.rs` 的包面事件/编译入口为含非箭头 `<`/`>` 比较且尚未接枝 `text_predicates` 的程序按需接枝 `compare` / `compare_at`（保持 `SourceProfile::AgePackage` 不变）。
- **`A09` (`compile_component_scenario_with_initials` `Auto` profile)**：`age_component.rs` 在场景编译器中同步检测 `needs_coll && has_borrowed_str_param`（含 `node.messages` `str` 载荷），按需切换 `SourceProfile::Auto` + `verify_auto_language_age_elem_view`。
- **`A25` (目录包别名跨模块等价)**：`packages/binding.rs` 在 `directory_packages` 中补充 declaring unit package 作用域，并在 Store 继承导入冲突检查中按目录包别名解析同一 `(target_key, symbol)` 对（保留异模块同名冲突的 `source.age.store-import` 拒绝）。
- **回归测试**：`experimental/ace/crates/core/tests/cases/plan1216_wave2.rs`（3 用例全绿）。

## Wave 3 实施记录（零语法哈希变更）

- **`A09` (`039-syslog` 单文件 `HirDomain::Closures` lowering)**：`crates/av/src/age_component.rs` `execute_value` 为 `HirDomain::Closures` 分派 `ace_lowering::lower_checked_age_package`。
- **`A18` (`018-book-reader` `dynamic` 内建类型词)**：`packages/binding.rs`、`resolve.rs`、`age_package.rs`、`age_component.rs` 将未遮蔽的 `dynamic` 作为 `VT::Dyn` 内建类型别名并启用 `SourceProfile::Auto`。
- **`A25` (`026-database` Store 扁平记录元素克隆)**：`resolve.rs` 允许 `age_package` 下含纯文本/布尔/数值字段的扁平记录元素局部读取（与 `legacy_widget` 同规则），普通 Auto `source.view-escape` 保持不变。
- **回归测试**：`experimental/ace/crates/core/tests/cases/plan1216_wave3.rs`（2 用例）+ `experimental/ace/crates/av/tests/cases/plan1216_wave3_av.rs`（1 用例）全绿。

## Wave 5e 实施记录（零语法哈希变更）

- **`A14` (`List<Record>` 物化入 `List<Dyn>` / `List<Object>`)**：`crates/av-core/src/av.rs` `dyn_materialize_to` 线程化传递 `st/limits/cancel/started`（返回 `Result<Option<Value>, ExecOutcome>`），新增 `(Value::Record(r), DynType::Object)` 与 `(Value::Record(r), DynType::Dyn)` 臂——经 `resolve_dyn_type` 解析记录描述符后通过 `record_as_object` 转为 `Value::Object`（`Dyn` 臂再经 `DynValue::pack(..., DynType::Object)` 装箱），使 `auto-weather` 等应用将 `List<HourPoint>`/`List<DayPoint>` 赋给未定型模型列表 `.hourly`/`.daily` 后在 handler 与 view 循环读取字段时不再触发 `DynTypeMismatch`。
- **回归测试**：`experimental/ace/crates/av/tests/cases/plan1216_wave5e_av.rs`（2 用例：正例验证 `List<Row>` 赋入 `var items = []` 后遍历渲染；反例验证类型不匹配读取仍以 `DynTypeMismatch` 陷阱拒绝）。

## Wave 5f 实施记录（零语法哈希变更）

- **`A27` (`ObjectGet` 支持 `Value::Dyn(Value::Record)`)**：`crates/av-core/src/av.rs` `MirInstr::ObjectGet` 新增 `(Value::Record(record), DynType::Record { fields, .. })` 臂——解析文本键并匹配记录字段，按 `field.ty.reify_subtype(d.ty())` 经 `DynValue::pack(own_text_deep(raw_val), field_ty)` 返回装箱 `Dyn` 值；缺键返回 `TrapKind::ObjectMissing`，打包/非对象标量仍返回 `TrapKind::DynTypeMismatch`。解除 `auto-charts` `line_chart.at` / `area_chart.at` / `donut_chart.at` 在 `d[f]` / `d[iname]` / `d[.field]` 上的 `DynTypeMismatch`。
- **回归测试**：`experimental/ace/crates/av/tests/cases/plan1216_wave5f_av.rs`（3 用例：正例 `r[ks]`/`r[ki]`、缺键 `ObjectMissing`、标量 `Dyn(I32)` `DynTypeMismatch`）。
