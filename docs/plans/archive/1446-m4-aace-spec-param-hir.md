---
plan_id: PLAN-1446
status: archived
completion_kind: delivered
feature_name: "M4 · 受检 HIR 支持 spec 类型形参与闭合 witness-enum 派发"
author: [Antigravity]
created_at: 2026-12-24
updated_at: 2026-12-24
plan_revision: 1
supersedes_spec_components: [docs/specs/auto-ac/aac-semantic-authority.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac]
current_step: 6
total_steps: 6
---

# [PLAN-1446] M4 · 受检 HIR 支持 spec 类型形参与闭合 witness-enum 派发

## 0. 变更摘要

[Design 78 · 受检 HIR spec 形参决策](../../design/78-v06-aace-and-product-architecture.md#m4-spec-param-hir) · [M4 交付路线](../../design/strategy/v06-m4-delivery-roadmap.md#spark-second) · [PLAN-1430](../1430-m4-aace-checked-events.md) · [交接文档](../../../../plan-artifacts/plan-1430/spec-param-handoff.md) · [交付报告](../../reports/plan-1446.md) · [复审记录](../../reviews/plan-1446.md)

采用**方案 A（受检 HIR 层闭合 witness-enum 降层）**，在 `aac/hir/core_records.at` 与 `aac/hir/core_hir.at` 中直接把用作值类型的 `spec-item` lane 降为既有的单载荷 `enum_marker`（`-6`）与合成派发函数，复用 `variant_pack (0x27)` / `variant_guard (0x29)` / `variant_project (0x2A)` 通道。**零 MIR/ABC/AV 格式变更、零源码文本重解析**，与 RACE PLAN-1088 语义齐平。`#[with(T as Tag)] fn read<T>(x T)` 的 `INFER|-20` 单列为已知缺口，不在本案解决。

## 1. 目标

- 让 `fn read(x Tag) int`（含方法调用 `x.tag()` 与不含方法调用 `return 1` 两种形态）及多实现（`GoodA as Tag`、`GoodB as Tag`）通过 AACE 受检 HIR → Base MIR/ABC → AV，在普通函数与 AGE `node` 事件处理器（`AAC1047_HIR=events`）双上下文发布成功并执行正确。
- 保持未声明 `as Tag` 的 `Bad` 实参在共享检查处以 `INFER|-97`、精确作者实参跨度和空 ABC 拒绝。
- **非目标**：不改变 `base_ir.at` / `base_abc.at` / AV 线格式或新增虚表操作码；不做源码文本改写与重解析（不改 `mode == "mir"` 的 `desugar_spec_dispatch`）；不纳入 `#[with(T as Tag)] fn read<T>(x T)` 的共享泛型类型推断与结构化单态化；不做跨动态库开放世界 vtable。

## 2. 架构方案

```text
原始解析 AST（保持作者原始字节跨度，零文本重解析）
  └→ 共享 bind_source + infer_source（INFER|-97 由 specs.at::declaration_claims 拒绝 Bad）
      └→ core_records.at::source_record_shapes
           为具 >=1 个 witness 的 spec-item lane 登记闭合 enum_marker (-6) 行
      └→ core_hir.at
           ├─ lower_call_mapped_arguments / 绑定 / 返回边界：witness record → enum_pack_op + arm_idx（跳过 record_view_op）
           └─ lower_call_expression（spec 接收者方法调用）：按 (spec, method) 合成闭合派发 def
                （enum_guard_op → enum_project_op → [record_view_op] → 具体 method_decl）
      └→ 既有 core_atom_bound / lower_base / verify_base / base_abc / AV（零格式变更）
```

该设计直接对齐 RACE PLAN-1088（`crates/core/src/source/cst/project.rs::materialize_spec_values`、`spec_dispatch_method` 与 `crates/core/src/source/resolve.rs::adapt_spec_value`）。

## 3. 技术栈

- Spark Linux ARM64，Auto 实现与 Rust 验证宿主。
- 实施分支 `plan-1446-dev`（在 PLAN-1430 合入 `aace-dev` 后从对应 `aace-dev` 提交分出），专树 `~/.codex/worktrees/lang-1446/auto-lang`，材料目录 `P=~/autostack/plan-artifacts/plan-1446`。计划簿记留 Spark `master`。
- **必须遵守的硬约束**（承接交接文档）：
  1. 代码同时经过三种编译配置，最严为 Gen1（`prepare-gen1`）。Gen1 不接受：`while` 循环（只能 `for (<条件>) { }`）、`Str.replace`、用 `get` 读出 `List<Str>` 的整个元素（要用 `remove`，或先赋给局部变量再 `.move`）。1395/1423 等既有规则同样有效。
  2. `aac/hir/core_hir.at` 是 **CRLF** 文件，编辑时必须保持 CRLF 行尾。
  3. `Cargo.lock` 不能变。
  4. 测试断言精确匹配诊断码、作者跨度与阶段，禁止子串匹配，禁止手造 AST。

## 4. 需求分析与背景调查

[仓库总览](../../specs/overview.md) · [目标规范](../../specs/auto-ac/aac-semantic-authority.md) · [Design 78](../../design/78-v06-aace-and-product-architecture.md#m4-spec-param-hir) · [M4 交付路线](../../design/strategy/v06-m4-delivery-roadmap.md#spark-second) · [泛型与 spec 事实](../../specs/ace-migration/m2-generics.md)

**基线指纹**：计划簿 `master@85819d8b8`，研发线 `aace-dev@68a8f25d8`，交接观测点 `plan-1430-dev@dcbc3f20b`。

**根因与已核源码路径**（均按 `plan-1430-dev@dcbc3f20b` 核实）：

1. `tests/aac-syntax/semantic_driver.at:1339-1343`：`mode == "events"` 直接进入 `checked_event_report`，绕开了 `mode == "mir"` 路径（L1467-L1730）里的三段源码级文本改写（`desugar_attributes`、`expand_instances`、`desugar_spec_dispatch`）。绕开文本重解析本身符合 PLAN-1430 §5.3 并保住了作者原始跨度与 `INFER|-97`，但暴露了受检 HIR 尚无 `spec-item` 值类型表示。
2. `aac/hir/core_records.at:287-358`：`core_value_type` 与 `source_record_shapes` 仅接纳标量、文本、`type-item` 记录及单载荷 `enum-item`（`enum_marker() = -6`），未给 `spec-item` lane 登记形状。
3. `aac/hir/core_hir.at:5703`：`lower_core` 中 `fn-item` 形参校验 `!core_value_type(records, ty)` 直接返回 `hir_unsupported()`（`-30`），因此即使函数体不调用任何方法（`return 1`）也被拒绝在形参行。
4. `aac/semantics/typecheck.at:1186-1265`：`member_type` 对 `spec-item` 接收者走 `spec_member_type` 并**不**写入 `uses[token]`；导致 `aac/hir/core_hir.at:2161` 的 `lower_call_expression` 落入 `target < 0` → `closure_shape_at < 0` → `hir_unsupported()`（`-30`）。
5. `aac/hir/core_hir.at:1762-1786`：`lower_call_mapped_arguments` 对具体记录实参默认包一层 `record_view_op()`；当目标形参是 spec witness enum 时须跳过借用包装并改发 `enum_pack_op() + arm_idx`。
6. 可复用基础：`aac/semantics/specs.at:28-125` 已提供 `spec_owner`、`nominal_owner`、`declaration_claims`（含传递 super-spec）；`aac/semantics/typecheck.at:2901-2905` 已实现 `INFER|-97` 拒绝；`aac/hir/core_ops.at:145-150` 与 `aac/mir/{base_ir,lower_base,verify_base,base_abc}.at` 已完整支持 `enum_marker` + `variant_pack` / `variant_guard` / `variant_project`。
7. RACE 参考实现：`crates/core/src/source/cst/project.rs:19037-19150`（`materialize_spec_values`、`spec_dispatch_method`）与 `crates/core/src/source/resolve.rs:31258-31287`（`adapt_spec_value`）。

**依赖与并发边界**：PLAN-1430 **不受本案阻塞**，先按原范围（精确断言 `-30`）合入 `aace-dev`；本案在 PLAN-1430 合入后从新 `aace-dev` 提交分出 `plan-1446-dev`，主写 `aac/hir/core_records.at`、`aac/hir/core_hir.at` 及 `tests/aac-syntax/tests/m4/checked_events.rs`。

**已知缺口（不在本案范围）**：`#[with(T as Tag)] fn read<T>(x T) int { return x.tag() }` 在共享类型推断 `infer_source` 中报 `INFER|-20`（`type_unknown`，行是 `ann-ty` `T`）。该写法属受约束泛型（参数多态），与 `x Tag`（spec 存在类型/动态派发）机制不同，留待后续结构化泛型推断与单态化计划单独解决。

## 5. 详细设计

1. **Spec witness enum 形状登记（`aac/hir/core_records.at`）**：
   - 在 `source_record_shapes` 末尾（记录行与既有 `enum-item` 行登记完成之后）扫描 `spec-item` 类型 lane。
   - 按稳定声明顺序通过 `app.specs.declaration_claims` 收集本程序闭包内所有声明 `as Spec`（含传递 super-spec）的具体 `type-item` 记录 lane。
   - 仅当 witness 数量 ≥ 1 时，为该 `spec-item` lane 登记一条 `enum_marker()`（`-6`）行：arm `i`（`0..n-1`）存 `(i, witness_record_lane_i)`。
   - 零 witness（0 实现）的 spec lane **不**登记形状，`core_value_type` 返回假，保持受控 `hir_unsupported()`（`-30`）拒绝；核 `verify_record_shapes` 对 witness enum 行及嵌套记录的拓扑校验通过。
   - 保留既有 `core_records.at` 索引顺序，不影响无 spec 程序的任何类型/记录编号。

2. **调用、绑定与返回边界的 witness 包装（`aac/hir/core_hir.at`）**：
   - T-01 先审计全文件 `count * N` 合成 expr/def/block ID 乘数表，为 witness `enum_pack_op` 包装与派发函数分配互不冲突的独立合成 ID 段。
   - 在 `lower_call_mapped_arguments`（L1732-L1789）以及局部变量初始化（`let`/`var`）与 `return` 边界检查目标槽位 lane：
     - 若目标 lane 是已登记的 spec witness enum（`spec_owner >= 0 && is_enum(records, target_lane)`），且实参 lane 是其第 `arm_idx` 个具体 witness 记录：**跳过** `record_view_op()` 包装，直接发射 `enum_pack_op() + arm_idx`；若实参 lane 与目标 spec lane 相同（透传），直接传递不重复包装。
     - 若目标与实参不匹配（正常情况已被 `INFER|-97` 拦截），返回 `hir_type_error()` / `hir_unsupported()`，禁止静默通过。

3. **Spec 方法调用派发降层（`aac/hir/core_hir.at`）**：
   - 在 `lower_call_expression`（L2161 附近）进入 `target < 0` 分支且 `closure_shape_at < 0` 之前，识别接收者表达式 lane 满足 `spec_owner >= 0 && is_enum(records, recv_lane)` 的实例方法调用（核对 `postfix` 末段 `member` 名存在于该 `spec-item` 或其 super-spec 的 `spec-member` 中）。
   - 为每个实际被调用的 `(spec_row, method_name)` 合成并去重一个闭合 HIR 派发函数 `def`：
     - 参数 0 为 `self`（lane = `spec_lane`），其余参数与 `spec-member` 签名一致；
     - 体内按 witness arm `0..n-1` 依次生成 `enum_guard_op() + i` → 条件分支 → `enum_project_op() + i` →（目标方法为非 `move` 实例方法且载荷为记录时插 `record_view_op()`）→ 直接 `call_op` 调用第 `i` 个 witness 记录对应的具体 `method_decl`（包含经 super-spec 继承或类型自身实现的方法）→ `return`。
   - 调用点改降为对该合成 `def` 的普通 `call_op`，按声明槽位映射接收者与实参。
   - 保持 `aac/hir/core_atom_bound.at`、`aac/mir/base_ir.at`、`aac/mir/lower_base.at`、`aac/mir/verify_base.at`、`aac/mir/base_abc.at` **零线格式改动**；若 `verify_core` 或 `lower_base` 对合成 def 的块/局部/返回值有额外断言，只在 `core_hir.at` 侧按既有合同构造合法形状（若确需触碰其他文件须按 re-plan 停下确认）。

4. **兼容与边界**：
   - 闭合世界范围为当前编译包/模块闭包。
   - `mode == "mir"` 的 `desugar_spec_dispatch` 保持不变，避免意外回归。
   - `#[with(T as Tag)] fn read<T>(x T)` 的 `INFER|-20` 维持原状并登记为已知缺口。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/aac-semantic-authority.md` | 受检 HIR 拒绝 `spec-item` 值类型形参（`-30`） → 受检 HIR 通过闭合 witness enum 接纳 spec 类型形参/值并派发 spec 方法，不改变 base MIR/ABC 格式；零 witness 与泛型模板 `#[with(T as Spec)]` 维持既定拒绝 | 与 RACE PLAN-1088 语义齐平，消除事件与普通路径中 spec 形参的 HIR 阻断且不引入文本重解析 | AC-01、AC-02 |

## 6. 测试设计

以下检查均**待执行**（待 PLAN-1430 合入 `aace-dev` 后在 `plan-1446-dev` 专树运行）。测试文件：`tests/aac-syntax/tests/m4/checked_events.rs`（更新 `v03_spec_parameter_constraint_in_handler_and_ordinary` 并新增多实现/无方法调用/零 witness 用例）。

| ID | AC / 不变量 | 输入与动作 | 实际入口 | 可独立核验的预期与反控 | 覆盖边界 |
|---|---|---|---|---|---|
| V-01 | AC-01，spec 形参方法调用 | `fn read(x Tag) int { return x.tag() }`，`node S` `.Set(v) -> { .count = read(Good(n: v)) }` 及普通函数调用对照 | `AAC1047_HIR=events`（Gen1 `aac1053-compile.exe` + `checked_events.rs`）→ AV | 共享检查均 0；`HIR\|` 发布成功且产出非空 `ABC\|`；AV 执行 `Set(7)` 后 `count == 7`。变异 `Good.tag()` 为 `return self.n + 10` 后结果变为 `17`（排除硬编码） | 单包、单实现、值返回 `int` |
| V-02 | AC-01，无方法调用 spec 形参 | `fn read(x Tag) int { return 1 }`，`node S` `.Set(v) -> { .count = read(Good(n: v)) }` | 同上 | 从 `HIR\|\|<param>\|-30` 变为发布成功且产出非空 `ABC\|`；AV 执行 `Set(7)` 后 `count == 1` | 证明形参类型校验本身已打通，不依赖方法调用 |
| V-03 | AC-01，多实现运行期多态与透传 | 同一程序内声明 `GoodA as Tag`（返回 `self.n`）与 `GoodB as Tag`（返回 `self.n * 2`），分支选择不同实现传给 `fn read(x Tag) int`；含透传函数 `fn forward(x Tag) int { return read(x) }` 与一层传递 super-spec | 同上 | 分别传入 `GoodA(7)`、`GoodB(7)` 与经 `forward` 调用，返回 `7`、`14`、`14`；证明生成真实 `enum_guard`+`enum_project` 分派而非单实现替换 | 闭合世界双实现与 super-spec |
| V-04 | AC-02，精确负控与已知缺口 | ① `Bad`（不声明 `as Tag`）在事件处理器与普通函数实参传给 `read`；② 零 witness `spec EmptyTag { fn f() int }` 用作 `fn noop(x EmptyTag) int { return 1 }`；③ `#[with(T as Tag)] fn read<T>(x T) int { return x.tag() }` | 同上 | ① `BIND\|0\|-` 且精确断言 `INFER\|-97\|expr <start>..<end> 0 <start>..<end>` 与空 `ABC\|`；② 在 HIR 受控拒绝 `-30`，无陷阱、无 ABC；③ 记录 `INFER\|-20` 现状为已知缺口（本案不改） | 负控区分度与边界 |
| V-05 | AC-01/AC-02，Gen1 预制与回归 | 按 PLAN-1406 预制 Gen1（`ACE_LINUX_ELF_LINKER`、`ACE_AAC_COLLECTIONS_LIB`、`ACE_PREPARE_GEN1_COMPILE_ONLY=1`、`ACE_AAC1053_BRIDGE`、`ACE_AAC1053_WORKER`、`prepare-gen1 <dir>`），运行交接文档复现命令及受影响回归组：`cargo t ace-aac-frontend`、`cargo t ace-aac-gen1`、`cargo t ace-aac ace-semantics ace-lowering ace-spark-av`、`cargo test --offline -p ace-core --test conformance plan981_event_b` | Spark CLI / Cargo | 全部受影响组通过（记录发现/执行/排除/首败/耗时）；`git diff Cargo.lock` 为空；`file aac/hir/core_hir.at` 确认 CRLF 保持 | Spark Linux ARM64；不代签其他平台 |

## 7. 验收标准

- **AC-01 · work** · V-01～V-03 与 V-05 通过：两个最小程序（有/无方法调用）及双实现多态/透传均经真实 `AAC1047_HIR=events` 与 Gen1 发布 ABC 并在 AV 得到独立预期结果（`Set(7)` 后 `count == 7` / `1` / 变异敏感），无 MIR/ABC 格式变更、无源码文本重解析。
- **AC-02 · work** · V-04 与 V-05 负控/约束通过：`Bad` 实参保持 `INFER|-97` 精确作者跨度与空 ABC；零 witness spec 受控拒绝；遵守 Gen1 编码约束（无 `while`、无 `Str.replace`、无 `List<Str>.get` 读整元素）、`core_hir.at` CRLF 行尾与 `Cargo.lock` 不变；`#[with(T as Tag)]` 的 `INFER|-20` 清晰登记为已知缺口。
- **AC-03 · review** · 独立复核真实调用链、合成 ID 无冲突、多实现分派与变异敏感性、负控精确断言、无隐藏文本重解析/回退、Gen1 回归及 SD-01。
- **AC-04 · merge** · 冻结提交复验受影响组并集后合入 `aace-dev`，回填 SD-01、报告与路线状态，归档并按守卫规则清理专树。

## 8. 执行步骤

按 §3 专树与材料目录执行：在 PLAN-1430 合入 `aace-dev` 后，从新 `aace-dev` 提交建 `plan-1446-dev` 分支与专树 `~/.codex/worktrees/lang-1446/auto-lang`，登记 `P=~/autostack/plan-artifacts/plan-1446`。计划状态在 Spark `master` 维护。

- [x] T-01 · work · 核对 `aace-dev@68a8f25d8` 基面、审计 `aac/hir/core_hir.at` 合成 expr/def/block ID 空间与 `aac/hir/core_records.at` 布局，在 `aac/hir/core_records.at` 实现 spec witness `enum_marker` 形状登记与零 witness 边界。V-02、V-04，AC-01、AC-02。
- [x] T-02 · work · 接 T-01，在 `aac/hir/core_hir.at`（保持 CRLF）实现 `lower_call_mapped_arguments` 及绑定/返回边界的 witness `enum_pack_op` 包装（跳过 `record_view_op()`）与透传处理，并补齐 `typecheck.at` 绑定/返回 witness 校验与 `lower_base.at` 非 `move` 记录形参克隆对齐，使无方法调用最小程序通过发布并执行。V-02、V-04，AC-01、AC-02。
- [x] T-03 · work · 接 T-02，在 `aac/hir/core_hir.at`（保持 CRLF）实现 `lower_call_expression` 的 spec 方法调用识别与每 `(spec, method)` 合成派发函数（`enum_guard_op` + `enum_project_op` + `record_view_op` + 具体 `method_decl` 调用），支持多实现与传递 super-spec，核 `verify_base` / `base_abc` 零格式改动通过。V-01、V-03，AC-01。
- [x] T-04 · work · 接 T-03，因 `aace-dev@68a8f25d8` 尚未合入 PLAN-1430（无 `checked_events.rs`），新增 `AAC1047_NO_DESUGAR=1` 开关、`tests/aac-gen1/tests/spec_param_hir.rs`（V-01～V-04 精确断言与变异/负控）与 `tests/aac-syntax/tests/m4/spec_param_hir.rs`，预制 Gen1 并跑通全部 §6 定向用例与回归组，核 CRLF 与 `Cargo.lock`。（`checked_events.rs` 翻转待 PLAN-1430/1449 汇合。）V-01～V-05，AC-01、AC-02。
- [x] T-05 · review · 接 T-04，独立只读复审子代理复核 §6 真实路径、合成 ID 段、变异、负控、Gen1 约束与 SD-01，结论 `pass`（见 [复审记录](../../reviews/plan-1446.md)）。AC-03。
- [x] T-06 · merge · 接 T-05 通过，落地 SD-01（`c25b9f451`）、fast-forward 合入 `aace-dev`、生成报告并更新路线与归档、按守卫规则清理专树与材料目录（见 [交付报告](../../reports/plan-1446.md)）。AC-04。

## 9. 复审记录

2026-12-24 · stage: new · PLAN-1446 r1 · outcome: pass · next: work（待 PLAN-1430 合入 `aace-dev` 且用户授权开工后从 T-01 开始）。草案 0/6，已锁定方案 A（HIR 闭合 witness-enum 降层，零 MIR/ABC 变更、零文本重解析），并将 `#[with(T as Tag)] fn read<T>(x T)`（`INFER|-20`）单列为已知缺口；未实施、未运行验收。

2026-12-24 · stage: work · PLAN-1446 r1 · status: `executing`（0/6）。用户以 `/goal 完成计划1446` 授权端到端执行（work → review → bounded repair → merge）。在 Spark `master` 提交取号与设计/路线记录后，从当前 `aace-dev` 建立专树 `~/.codex/worktrees/lang-1446/auto-lang`（分支 `plan-1446-dev`），材料目录 `~/autostack/plan-artifacts/plan-1446`。

2026-12-24 · stage: work · PLAN-1446 r1 · commit: `plan-1446-dev@e62eb265e`（base `aace-dev@68a8f25d8`）· outcome: pass · T-01..T-04 完成。9 个文件（`+1478/-62`），CRLF 保留、`Cargo.lock` 0  diff、0 符号链接。5 项新用例全机空闲单测均 `<= 10.000s`（`0.299s`–`1.639s`）；全部回归组全绿（`ace-aac-frontend` 99/99、`ace-aac-gen1` 22/22、`spark_gen1` 3/3 + `spec_param_hir` 4/4、`ace-aac` 28/28、`ace-semantics` 307/307、`ace-lowering` 12/12、`ace-spark-av` 4/4、`plan981_event_b` 9/9）。因 `aace-dev@68a8f25d8` 尚未合入 PLAN-1430，`checked_events.rs`（`AAC1047_HIR=events`）翻转留待 PLAN-1430/1449 汇合。详情见 [交付报告](../../reports/plan-1446.md)。

2026-12-24 · stage: review · PLAN-1446 r1 · reviewed: `plan-1446-dev@e62eb265e` · outcome: `pass`（0 阻塞，NB-01～NB-04）· 独立只读子代理（`aae7670e-05e0-4e3c-bbbc-85b30ee024de`）复核合成 ID 段、Gen1 约束、CRLF、`Cargo.lock`、SD-01 及真实端到端测试并独立复跑 `spec_param_hir`（4/4，`2.70s`）与 `m4::spec_param_hir`（1/1，`1.62s`）。见 [复审记录](../../reviews/plan-1446.md)。

2026-12-24 · stage: merge · PLAN-1446 r1 · checkpoints: `prepared`（tools `5.023s`、gen1 `70.283s`、fixed-tests 6 组 `174.317s`）· `landed`（`aace-dev@c25b9f451`，严格 fast-forward，父提交 `e62eb265e` → `68a8f25d8`）· `canonical_verified`（SD-01 已落 `docs/specs/auto-ac/aac-semantic-authority.md`，`c25b9f451` 相对 `e62eb265e` 零代码/测试差异）· `archived`（`docs/plans/archive/1446-m4-aace-spec-param-hir.md`，`completion_kind: delivered`）· `cleaned`（已守卫移除专树 `~/.codex/worktrees/lang-1446/auto-lang`、分支 `plan-1446-dev` 与材料目录 `~/autostack/plan-artifacts/plan-1446`）。显式边界：`checked_events.rs`（`AAC1047_HIR=events`）待 PLAN-1430 变基/合入及 PLAN-1449 汇合时翻转；`#[with(T as Tag)] fn read<T>(x T)` 维持已知缺口。见 [交付报告](../../reports/plan-1446.md) · [复审记录](../../reviews/plan-1446.md)。

## 10. 待澄清事项

以下均为不阻塞本案的后续演进项：

1. **`#[with(T as Tag)] fn read<T>(x T)` 的 `INFER|-20`**：需另立计划打通共享 `infer_source` 的泛型形参推导与结构化单态化。
2. **`mode == "mir"` 的文本级 `desugar_spec_dispatch` 退役时机**：待本案 HIR 路径后续补齐含 owned 资源字段记录的 clone/move 边界与 `List<Tag>` 等全部 `spec-dispatch.case.ad` 覆盖后再评估统一退役。
3. **跨动态库开放世界 vtable**：留给 M6 / M9+ 评估，不在本案闭合世界范围内。
