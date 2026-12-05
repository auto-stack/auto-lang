---
plan_id: PLAN-1216
status: archived
feature_name: ace-os064-package-store-frontdoor-and-future
author: [Antigravity]
created_at: 2026-12-03
updated_at: 2026-12-06

supersedes_spec_components: []
new_spec_components: []
touched_goals: [GOAL-002]

affects: [ace-core, ace-av]
current_step: 5
total_steps: 5
archived_at: 2026-12-06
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
- [x] T-02 实施包面 Store 与跨单元绑定修复（`A01/A05/A06/A16/A17/A18/A25`）
- [x] T-03 实施剩余前门语法与 `link` 修复（`A04/A10/A13/A14/A26`）
- [x] T-04 实施 `future` / `.await` 类型修复（`A19/A23/A24`）并补齐全套回归测试
- [x] T-05 独立只读复审 `PASS` 后合入 `master` 并归档清理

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

## Wave 4 / Wave 5a–5s 实施记录（2026-12-04 ~ 12-05，各波复审 PASS 后逐波合入 master）

下游 auto-os PLAN-064 逐 App 交付时暴露的新阻塞按波次收口；每波 = 源码修复 + 独立复审 + 合入。
测试文件：`experimental/ace/crates/core/tests/cases/plan1216_wave*.rs`（22 个）与
`experimental/ace/crates/av/tests/cases/plan1216_wave*_av.rs`（13 个），均经各 crate 的
`tests/conformance.rs` 以 `#[path]` 注册。

| 波次 | 提交 | 内容 | 用例 |
|---|---|---|---|
| 4 | `b0c443cc80` `a900bd67bf` | 单文件自 handler 内联；包面 `Map<K, V>`；移除重复的早 Map 臂使导入 Map 遮蔽内建 | wave4 (core 2 / av 1) |
| 4b | `b0efe6e7c1` | 可变 outbound 队列、`store_calls > 12`、`List.sort`、view_data lane helper | wave4b (3 / 1) |
| 4c | `703093f651` | 扁平记录赋值克隆、3 参 `json.stringify`、store Send 标记、`clipboard_set_text` widget host | wave4c (6 / 2) |
| 4d | `81877fb7a5` | 可变 `null` 局部拓宽为 Dyn | wave4d (1 / 1) |
| 4e | `26ddb4ef23` | Dyn 到标量/文本的强制转换 | wave4e (1 / 1) |
| 4f | `91fd7b5872` | 比较与 i32 赋值中 `str.find(sub)` 直降 i32 | wave4f (1 / 1) |
| 4g | `e8db0687d5` | i32 语境 `.to_int()` 强制转换 | wave4g (1 / 1) |
| 4h | `6dc30feb3a` | Dyn Object→Record 物化；`Time.now_ms` widget host | wave4h (1 / 2) |
| 4i | `7edeaae63e` | text+dyn TextDisplay、`var = []` dyn 拓宽、Http object body | wave4i (1 / 1) |
| 4j | `452fc9e78d` | 子组件回调透传 | wave4j (3) |
| 5a | `f81f05b6c8` | `lbrace` 上 `cut` 以暴露被遮蔽的语法错误；`text (attrs) { expr }`（**文法**） | wave5a (3) |
| 5b | `47816ba11e` | 语法提示解蔽、pkg 优先级、store helper 的合法 `return`（`A16`）、类型声明 `link` 成员（`A13`）（**文法**） | wave5b (4) |
| 5c | `8a16032c21` | 数值拓宽、空列表推断、尾逗号、catch 绑定名、r-spec、store span（**文法**） | wave5c (5) |
| 5d | `edcd4a8314` | `type_ref_same`、r-link ctor/member、store 参数推断、r-spawn（`A06`）（**文法**） | wave5d (5) |
| 5g | `e95812a8ca` | 包面 handler `Send` 直降转移调用 | wave5g (3) |
| 5h | `171354b798` | 跨包 `use pkg.mod: Widget` 组件导入 | wave5h (3) |
| 5i | `2284b7b575` | int 组件参数文本叶经 TextDisplay 降级 | wave5i (2) |
| 5j | `6a92cf968d` | 无状态子组件的空操作 handler | wave5j (2) |
| 5k | `5004a5c66c` | Char `==`/`!=` 经 `CharToCodepoint` 降级 | `text_semantics::char_eq_and_ne_compile_and_evaluate` |
| 5l | `a37aa90197` | 空 `catch`、`.task` 字段/成员、带引号的事件键（**文法**） | wave5l (2) |
| 5m | `7944d59e76` | 投影 `age-on-try-body` 语句 | `live_session` 内联 `p1216_w5m_*` |
| 5n | `a15c309194` | 投影 handler 循环内的 `break`/`continue` | `live_session` 内联 `p1216_w5n_*` |
| 5o | `85796eec81` | 软关键字 `ext`/`has`/`tag`、`catch (e)`、对象字面量尾逗号（**文法**，提交信息未带 PLAN-1216 字样） | `live_session` 内联 `p1216_w5o_*` |
| 5p | `04a3a1a7f2` | 参数化/有状态子组件启用 `live_children`（提交信息未带 PLAN-1216 字样） | `live_session` 内联 `p1216_w5p_*` |
| 5q | `aaabcd52cb` | `decoded_module_budget()` 的 AGE 分档 128 MiB | `av-core` `mir::verify_budget_tier_tests` 2 |
| 5r | `b0c1f19c98` | `node.design` 四表达槽的 store 字段重写 | `age_component` 内联 2 |
| 5s | `3b9f22ecb3` | 组件事件道准入 `Str.contains` | `component_event_sessions` 内联 `wave5s_*` 1 |
| 收尾 | `1764c00db9` `1246c3e3b7` | 文法冻结值补记 + Wave 5 反例 + 独立 age-component 冻结用例 | `plan1216_wave5_neg_av` 5 + `p981_age_component_grammar_id_is_frozen` |

**文法冻结值更正（收尾发现）**：Wave 5a/5b/5c/5d/5l 每次只重冻了 age-package 一个值；
5o 改完文法后完全没重冻。逐 profile 实测比对另发现 age-component 也已漂移
（`c94f79d2…` → `256d235f…`），来源是各波对两面共用规则的改动（5a 五处 `lbrace` `cut: true`、
5c `age-handler-param-name`、5d `age-var-name` 与 `ctor-field` 单臂包裹、5l `age-on-try-body` /
`age-keyword-field-name` / 成员位 `r-task`）。收尾提交把两个值具名重冻，并把 5c 注记里
"其余 profile 逐字节不变"的错误说法更正。

## §7 验证记录

**收尾冻结身份**：master `1246c3e3b7`（变基自 `7fc03158f7`；变基前后结果一致）。命令均在
`experimental/ace/` 下以裸 `cargo test` 执行。

| 范围 | 结果 | 用时 |
|---|---|---|
| `ace-core --test conformance`（全量） | 1170 passed / 2 failed（均为既有红，见下） | 5.06s |
| `ace-core --test conformance -- plan1216 plan981_grammar_scope` | 62 passed / 1 failed（Closures，D-1190-05） | 0.71s |
| `ace-av --test conformance -- plan1216` | 22 passed / 0 failed（原 17 + 收尾反例 5） | 0.23s |
| `ace-av --lib -- age_package::live_session component_event_sessions` | 22 + 22 passed | 0.84s |
| `ace-av-core --lib -- verify_budget_tier` | 2 passed | 0.00s |
| 新增反例 5 例单跑 | 5 passed | 0.06s（约 12ms/例） |

- 修复前对照（master `004302fde9`）：`ace-core` 全量 1168 passed / **3** failed，其中
  `p981_age_package_grammar_id_is_frozen` 为 1216 引入的新红；`ace-av --test conformance plan1216` 17/17。
- **`cargo t ace-av` 固定组（日常口径，主检出单实例，master `ed301e59e3`）**：准备
  `python scripts/fixed-tests.py ace-av --prepare-only` 38s；执行 1536.8s，**2257 例：2225 passed / 32 failed / 34 skipped**。
  32 条红逐条对账，**零条归本计划**：
  - 已登记环境红 20：`c_provider_1125` ×8、`py_lane_probe_1094` ×7、`import_fixture_1148` ×5（D-1097-19 所列）。
  - 已登记 strict 负控红 2：`plan981_age_package_av::p107_chart_*`（D-1097-19 及后继）。
  - 并行负载红，隔离重放转绿 5：`crypto_x509_1245_v03b_ecc_ed25519_verify`、`crypto_x509_1245_v04b_x509_ed25519_verify`、
    `stdlib_sys_973::sys973_v03_process_spawn_capture_timeout_exit`（台账已登记墙钟预算项）、
    `bits_mathx_fmt_prng_1236_v03_zero_os_and_a2r_parity`、`crypto_1229_v01a_hmac_hkdf_av`。
  - 台账已登记的负载断言红 1：`bstr_1064_v01_large_64k_a2r`。
  - 既有红、本次补登记 3：`plan1079_language_semantics::conversions_are_checked_and_mixed_widths_are_source_rejections`、
    `plan1100_platformer2d_av::p1100_original_dialect_is_named_rejected`、`plan1101_platformer3d_av::p1101_original_dialect_is_named_rejected`
    ——在 1216 首波之前的 `a4756b8632` 上同样失败（D-1216-04）。
  - 他计划回归 1：`io_seam_1147::io_seam_1147_ac_used_wide_type_still_rejected`——`a4756b8632` 上绿，
    二分首坏提交 `82cbed399ef`（PLAN-1224，两端均实测；D-1216-05）。
  合计 20 + 2 + 5 + 1 + 3 + 1 = 32。
- **既有红（均在 1216 首波之前的提交 `a4756b8632` 上以同一断言复现，不归本计划）**：
  - `plan1072_component_style::p1072_untyped_scalar_field_stays_rejected`（core）
  - `plan981_grammar_scope::p981_grammar_ids_match_the_recorded_frozen_values`（Closures/Aggregates/Scheduler，D-1190-05）
  - `plan981_age_package_av::p107_chart_empty_model_list_uses_the_handler_record_shape`、`p107_legacy_chart_label_reads_snapshot_the_list_text`（av；前一条已登记为 D-1097-19，2026-12-01 即在干净 master 上红）

**产品原入口（AC-02 后半，本次实跑）**：工具 `D:/autostack/auto-ui/target/debug/auto-ui-tool.exe`
（构建于 2026-12-05 22:48，晚于 Wave 5s 合入；本计划收尾提交仅改测试与冻结常量，不影响编译器行为）。
命令形式沿用 auto-os PLAN-064：`AUTO_UI_ENGINE=ace auto-ui-tool.exe --internal-vm-exec-ace <app>/src/front/app.at`，
在 `D:/autostack/auto-ui` 下逐个串行执行，每例 40s 窗口后由 `timeout` 结束。
判据经负控验证：故意写坏的入口（`let let x = 1`）不打印 topology 行、`rc=1`、
`VM_SESSION_FATAL: … source.age.structure …`；因此"打印 `[ace-desktop] topology: merged` + 无 `source.*`/`FATAL`
+ 进程存活到窗口结束（`rc=124`）"等价于源码准备通过并进入运行期。

| App（原始项） | 入口 | rc | 结果 |
|---|---|---|---|
| `auto-reader`（A18） | `auto-reader/src/front/app.at` | 124 | 通过，有 API 请求 |
| `auto-solitaire`（A05） | `auto-solitaire/src/front/app.at` | 124 | 通过 |
| `auto-tetris`（A06） | `auto-tetris/src/front/app.at` | 124 | 通过，有 API 请求 |
| `auto-calendar`（A16） | `auto-calendar/src/front/app.at` | 124 | 通过，有 API 请求 |
| `auto-chat`（A17） | `auto-chat/src/front/app.at` | 124 | 通过 |
| `auto-database`（A25） | `auto-database/src/front/app.at` | 124 | 通过 |
| `auto-term`（A04） | `auto-term/app/src/front/app.at` | 124 | 通过，大量 API 请求 |
| `jade-edit`（A10） | `jade-edit/src/front/app.at` | 124 | 通过 |
| `auto-weather`（A14） | `auto-weather/src/front/app.at` | 124 | 通过，有 API 请求 |
| `auto-explorer`（A26） | `auto-explorer/src/front/app.at` | 124 | 通过，有 API 请求 |
| `auto-todo`（A13） | `auto-todo/src/front/app.at` | 124 | 通过，有 API 请求 |
| `auto-blog`（A19） | `auto-blog/src/front/app.at` | 124 | 通过，有 API 请求 |
| `auto-paint`（A23） | `auto-paint/src/front/app.at` | 124 | 通过 |
| `auto-monitor`（A24） | `auto-monitor/src/front/app.at` | 124 | 通过，有 API 请求 |
| `auto-kanban`（A01） | `auto-kanban/src/front/app.at` | 1 | **未通过**：`VM_SESSION_FATAL: global.shared-store: field type cannot cross widget programs` |

14/15 通过；原始诊断（`assigns undeclared model field`、`.store.waste_card is not a field`、
`cannot project Store declarations`、`expected fn, found widget/store`、`found link`、`found future`）均不再出现。
`auto-kanban` 的原始阻塞已消失，但该 App 现停在另一条运行期错误上；auto-os PLAN-064 已将其记为"退役核销"，
不计入通过，登记为 D-1216-06（用户 2026-12-06 裁定：随退役处置算作关闭）。A19/A23/A24 对应的 App 均能进入运行期，与 §8 关于 `.await` 的裁定一致。
下游 auto-os PLAN-064 的逐 App 收据（已归档 103/103）作为补充记录保留。

## §8 验收对账

- **AC-01**：3 组修复落地；`ace-core` 全量零新增失败（仅 2 条既有红）；`ace-av` `plan1216` 22/22，
  `cargo t ace-av` 固定组 32 条红逐条对账零条归本计划（见 §7）。
- **AC-02**：各项均有独立用例；Wave 1–4j、5a–5l 的用例文件自带正反例；5k/5m–5s 的正例内联在源码旁，
  反例由收尾的 `plan1216_wave5_neg_av.rs` 补齐（5m 未声明绑定名、5n 循环外 break/continue、
  5o 硬关键字仍拒且软名局部保型、5p 叶视图不启用 live_children、5s `contains` 非文本参数）。
  5k（期望值 25 区分真假分支）与 5q（冻结基线守卫）的原用例自带判别性断言。单例均 ≤10s。
  产品原入口 15 项对应 App 实跑 14/15 通过；未通过的 `auto-kanban` 已退役，用户 2026-12-06 裁定随退役关闭
  （D-1216-06 CLOSED），其原始阻塞本身已消失。AC-02 满足。
- **AC-03**：两轮独立只读复审（§9），零 workaround；已合入 `master`，工作树已清理。
- **原始 15 项**：A01/A18/A05/A06/A16/A17/A25 由 Wave 1–3、4b、4c、5b、5d、5h、5r 覆盖；
  A04/A10/A14/A26（`expected fn, found widget`）由 5a、5b、5c、5o 覆盖；A13（`link`）由 5b、5d 覆盖；
  A19/A23/A24（`.await`）按 PLAN-1173 裁定为产品迁移面，`source.age.await` / `found future` 的显式拒绝合同
  由既有 `plan1134_age_await.rs`、`plan1173_page_await_wiring.rs` 保持，A24 另由 Wave 2 的
  `__std_text_compare` 接枝解决。

## §9 复审记录

`stage: review | plan_id: PLAN-1216 | review_scope: final | reviewer: 独立只读子代理（与实施上下文分离；未跑产品入口）| base: master 987de234d3 | reviewed_commit: 7fc03158f7（变基后 1764c00db9；1246c3e3b7 为其后仅含独立冻结用例与注释的增补，未单独复审）| outcome: PASS`

- **第一轮（master `2e7115ee25`，NEEDS_FIX）**：范围与 workaround 扫描干净（改动全在 `experimental/ace/**`，
  无 `#[ignore]`/调试输出/按应用名特判）；发现 **B1**：Wave 5o 改文法未重冻 age-package 哈希，
  以及 5k/5m–5s 仅有正例、5o/5p 提交信息缺 PLAN-1216 字样。
- **门禁补充发现**：逐 profile 实测暴露 age-component 哈希同样漂移（第一轮未发现）；
  `p107_chart_*` 两条 strict 负控红经二分与旧提交复现确认早于 1216。
- **第二轮（`7fc03158f7`，PASS）**：两项重冻的归因逐行核实；非 AGE 邻居中 Core…Collections 七项与冻结值相等，
  Closures 之后被 D-1190-05 短路；5 条反例均断言具体诊断码。备注三条（5d `ctor-field` 未门控重排补记、
  5p 注释引用写精确、age-component 冻结值应有独立受检入口）已由 `1246c3e3b7` 收掉。
- **历史波次复审**：各波合入时的独立复审收据记在 auto-os PLAN-064（归档）对应轮次。

## 遗留与债务候选（本计划不修）

已登记进 `docs/plans/KNOWN-DEBT-AND-RISKS.md`（仅暂存本计划条目的独立提交，未动他人在该文件的未提交改动）：

1. **D-1097-19 后继**：strict 包面两条负控红——普通 `node` 包中裸 `List = []` 的视图逃逸被放行、
   混合形状 `push` 不再失败（`p107_chart_*` 两条）。首条 2026-12-01 已登记，本次补记姊妹用例；
   归口不变（PLAN-981/PLAN-1168 一线）。
   更正：收尾过程中曾按二分把首坏提交记为 PLAN-1063 的 `4c94c839b3`，该结论不成立
   （`git bisect start` 把起点直接判好而未实测，且 D-1097-19 证明 12-01 已红）；可靠事实仅为
   "在 1216 首波之前的 `a4756b8632` 上以同一断言复现"。
2. **D-1216-01**：子组件未知参数名与错类型参数被静默接受（1216 之前即如此）。
3. **D-1216-02**：`p1072_untyped_scalar_field_stays_rejected` 既有红，此前未具名登记。
4. **D-1216-03**（CLOSED）：本计划的文法冻结值漏重冻，已在 `1764c00db9` / `1246c3e3b7` 关闭。
5. **文法冻结漂移** D-1190-05 仍 OPEN（Closures/Aggregates/Scheduler），使逐行冻结循环短路；
   owner 不变（PLAN-1182/1206）。
6. **D-1216-04**：`plan1079` 混合宽度、`plan1100`/`plan1101` 旧方言诊断类别三条既有红（补登记）。
7. **D-1216-05**：`io_seam_1147_ac_used_wide_type_still_rejected` 回归，二分首坏 `82cbed399ef`（PLAN-1224）。
8. **D-1216-06**（CLOSED）：`auto-kanban` 入口运行期 `global.shared-store` 错误——用户 2026-12-06 裁定随退役处置关闭。
