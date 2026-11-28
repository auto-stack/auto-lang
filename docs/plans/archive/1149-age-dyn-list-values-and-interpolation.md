---
plan_id: PLAN-1149
status: archived
completion_kind: delivered
feature_name: AGE 动态列表里的具体数值：物化与插值显示的裁定
author: [ZCode]
created_at: 2026-11-28
updated_at: 2026-11-28
plan_revision: 5
current_step: 5
total_steps: 5
depends_on: [auto-ui/PLAN-118, auto-ui/PLAN-131]
supersedes_spec_components: [docs/specs/ace-migration/m2-autoui.md]
new_spec_components: []
touched_goals: [GOAL-002]
---

# PLAN-1149 AGE 动态列表里的具体数值：物化与插值显示的裁定

承接 PLAN-131 归档时的唯一已知红：auto-ui `plan114_widget_packages::p107_chart_builder_uses_types_of_selected_bound_record_fields`（两仓 master 上均红）。用户裁定（2026-11-28）：「另开计划」——缺口不并入 PLAN-131。

## 0. 变更摘要

AGE 包面把具体标量 `push` 进 `List<Dyn>` 后再插值，当前实测报 `Infra("dyn-take operand holds f32 (admission violation)")`。2026-11-28 按用户委托裁定 **Q1=A、Q2=A**。具体标量在入槽前装箱，文本插值按实际标量类型格式化。r2 完成 T-01，实施从 T-02 开始。

## 1. 目标

- **目标**是让下列受检 AGE 包面路径保留实际数值类型，并在以 `mobile`、`desktop` 为选择顺序时输出 `13/7.5`。

  ```
  var selected List = []
  for row in .data { for field in .fields { selected.push(row[field]) } }
  .coordinates = selected
  view { text f"${.coordinates[0]}/${.coordinates[1]}" {} }
  ```

  （`.data` 的行是 `{ m: str, desktop: f32, mobile: f32 }`，`.fields` 是 `List<str>`。）

- **非目标**：
  - 混合类型记录按变量名取字段的元素类型推断。`row[field]` 被解成按字段类型分支的 `is` 链，混合类型报 `is arm type mismatch`，那是另一条缺口，本计划不动。
  - 组件面与场景面的动态值规则。
  - json 值进入 `Dyn` 列表的既有通道（PLAN-120）。

## 2. 架构方案

语言侧（auto-lang `experimental/ace`），不涉及 auto-ui 产品代码；auto-ui 侧只把 `p107_chart_builder` 当作验收用例。

## 3. 技术栈

Rust；`ace-core`（resolve）与 `ace-av`（`av-core` 解释器）。

## 4. 需求分析与背景调查

2026-11-28 用户明确另开计划，并委托决定 Q1、Q2。r2 记录两项决定，写面沿用已登记的 AutoLang AGE 受检包面及规范增量，AutoUI 侧仅取验收。规划基面为 AutoLang `91c89c829`、AutoUI `5852f7b3`，开工重新记录实际配对提交及失败基线。[131 归档](../../../auto-ui/docs/plans/archived/131-w1-av-missing-row-receipts.md)

**观察到的路径**（PLAN-131 第 21 轮的临时探针，已删；下列为实测首错）：

| 变体 | 结果 |
|---|---|
| 原样（`row[field]`，两个字段均为 f32） | `DynTake` 处 `Infra("dyn-take operand holds f32 (admission violation)")`，要取的类型是 `Str` |
| 字段名换成字面量 `row["desktop"]` | 同上，与按变量名取字段无关 |
| 不经局部变量，直接 `push` 进 model 列表 | `Trap { DynTypeMismatch }` |
| 字段混合类型（`"m"` 与 `"desktop"`） | 编译期 `source.type-mismatch: is arm type mismatch: expected f32, found Str` |

**根因**（代码位置，auto-lang master `91c89c829`，路径相对 `experimental/ace/crates/`）：

- `core/src/source/resolve.rs::coerce_assigned_list`（约 14773 行）：具体元素列表到 `Dyn` 元素列表的赋值位只对**文本元素**物化（注释「仅文本元素有已受检的物化通道」）。`List.push` 的实参进入 `Dyn` 列表时没有对应的物化，数值按原值入槽。
- `core/src/source/resolve.rs` 中的 `convert_list_elements` 有既有文本收窄路径。`__fstr` 另有把 `VT::Dyn` 强制到 `StrOwned` 的分支。T-02 要从真实包面复现分别定位入槽和插值的生成语句。
- `av-core/src/av.rs` 的 `MirInstr::DynTake`（约 8357 行）：操作数不是 `Value::Dyn` 时直接报 Infra。类型不符的 `Value::Dyn` 走 `dyn_materialize_to`，不成再落 `Trap { DynTypeMismatch }`。
- `av-core/src/mir_verify/mod.rs` 中的 `MOVE` 有既有 JSON 列表特例，该特例与标量入槽分属不同路径。`TextDisplay` 已有受检 `Dyn` 准入，`av-core/src/av.rs::TextDisplay` 当前可打印部分装箱标量。`av-core/src/dynamic.rs::DynValue::pack` 已支持 `F32`、`F64`、`I32` 和 `Bool`。

**规范现状**：`docs/specs/ace-migration/` 下没有条文写明这两条规则。检索 `DYN_TAKE`、`DynCast`、`DynTake` 与「列表」「物化」「插值」的组合无命中，规则只在上述代码注释里。需在本计划补规范增量（SD-01）。

**待验证的实现位置**。PLAN-131 试过在 `DynTake` 时补物化，复现的目标类型是 `Str`，该探针未解开问题。T-02 要核对局部列表与 model 列表各自的写入指令，选择能在列表可见前完成装箱、且可由受检链验证的落点。

## 5. 详细设计

### 已定合同

- **Q1=A，入槽前装箱。** 受检 AGE 包面 `List<Dyn>.push(v)` 接收 `f32`、`f64`、`int`、`bool`。每个值进入槽位时携带其具体类型和值，浮点位模式原样保留。从列表读出的元素继续是 `Dyn`。已有装箱值按原路径写入。局部列表、model 列表和跨到 model 的同型赋值遵守同一个槽位不变量。列表字面量、其他写操作及 JSON 通道按既有准入验证兼容。
- **Q2=A，插值时格式化。** AGE 包面 `${x}` 中的 `Dyn` 若持有上述标量或文本，分别复用实际类型的既有显示规则，包括 `7.5`、`13`、`true`、`false` 和原文本。显示产出独立文本，列表中的值和类型保持原状。格式化仅作用于该插值入口。一般 `DynTake`、强制类型提取、同型列表边界继续按现有合同检查。未支持的动态载荷进入插值时返回具名语言陷阱。**只有这一种情形**：包面上列表元素的静态类型就是 `Dyn`，没有编译期可判定的拒绝（终审 R-5，r4 改写；原文「可静态判定时具名拒绝」没有对应的实现，也没有可以静态判定的输入）。受检源中合法到达插值的路径有稳定结果，遇不支持类型也能给出诊断。

### 规范增量

| delta_id | add/modify/retire | docs/specs/… target | before/after rule | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/ace-migration/m2-autoui.md` | 现有章节登记了 JSON 入口与列表所有权。补充受检包面标量 `push` 的装箱、插值格式、强制类型提取及具名拒绝边界 | 让语言与 UI 使用同一套精度、类型和诊断预期 | AC-03 |

- **Q3=A，float 注解位的取值沿用现行规则（用户，2026-11-28）**。`Dyn` 落到 float 注解位时按既有的 JSON 数值取值处理（`int` 42 → f32 42），不新增拒绝，也不新增转换。

**A2X-TS 的数值边界（终审 R-2，r4）**。未启用 JSON 能力时，TS 运行时里的动态值是普通 JS 数字，不带 f32／f64 标签。恰为 f32 可表示的数字按 f32 规则显示，其余按 f64 的控制台规则显示（与 AV 的 `fmt_console_f64` 相同）。因此**恰为 f32 可表示的 f64 值**在 TS 侧按 f32 规则显示（f64 的 `1.0000000474974513` 显示 `1`、`Infinity` 显示 `inf`），AV 则按 f64 显示。这条边界需要用户确认是否接受（§10 Q5）；彻底消除它需要在入槽时给 f64 打类型标签，属于新的设计。

## 6. 测试设计

**不变量**。受检 `List<Dyn>` 的合法写入产生类型与内容相符的槽位。`push` 对局部和 model 两条入口一致。既有字面量、赋值和 JSON 写入继续满足各自准入与所有权约定。插值无副作用，可重复读取同一值。

| 用例 | 输入 | 期望 |
|---|---|---|
| V-01 | §1 的包面源，按 `mobile`、`desktop` 顺序读两个 f32 字段 | 挂载成功，真实文本叶为 `13/7.5`。局部列表先构造再赋到 model，以及直接 `push` 到 model 两支均验证 |
| V-02 | 混合 `int`、`f32`、`f64`、`bool` 和文本的 `List<Dyn>`，含 `16777217.0` 的 f64 输入 | 在包面执行中核对每项动态类型与对应值，浮点按位核对。逐个插值，f64 显示 `16777217`，bool 为 `true`／`false`，文本原样。插值前后状态一致 |
| V-03 | `List<Dyn>` 存有 `int`，在 float 注解位提取（`var f float = xs[0]`） | **按既有 Dyn→float 数值取值**（Q3=A，2026-11-28）：`int` 42 取成 f32 42，显示 `42`。这是包面对「`Dyn` 落到 float 注解」的既有规则（`coerce_expected_dynamic` → `auto.json.number-f32.v1`），本计划不改 |
| V-04 | 字段混合类型（`"m"` 与 `"desktop"`） | 编译期 `is arm type mismatch`，保留原守卫 |
| V-05 | 具体 `f32` `1.5` 直接插值，文本列表既有路径和 PLAN-120 JSON 行为 | 显示 `1.5`，文本和 JSON 回归保持既有结果 |
| V-06 | `Dyn` 持有不支持直接显示的对象或列表，进入插值 | 执行终态是具名语言陷阱 `DynTypeMismatch`。没有静态可判定的情形：包面上列表元素的静态类型就是 `Dyn`（AV 实测；TS 侧为同名运行时陷阱，由 node 用例覆盖） |
| V-07 | AutoUI 原 `p107_chart_builder_uses_types_of_selected_bound_record_fields` | 原源、生成与运行路径及期望均按现有用例。实测受检 frame 文本必须为 `13/7.5` |

**入口**。

- AutoLang 定向门在 `experimental/ace` 执行 `cargo nextest run -p ace-av --test conformance plan1149`。T-02 在 `experimental/ace/crates/av/tests/cases/plan1149_dyn_list_values.rs` 新增并登记定向样本，复用包面编译、挂载与状态/文本读取。
- AutoLang 在专用工作树以 `cargo t ace-source ace-av` 运行职责组，覆盖 resolver、MIR 校验和 AV 执行。
- auto-ui：`cargo test -p auto-ui-runtime --features ace-bridge --test plan114_widget_packages`。

以上用例已执行，结果见 §9「测试记录」与终审后的修复记录。未能执行的：`insert` 入槽不在场景车道的可执行脚本域内（文本阶段即拒），它与 `push` 共用 `check_push_value` 是读代码得知，未实测。

**角色**：实现与内部检查由承接的工作会话承担；终审由独立上下文的复审承担，尚未指派，开工时确认。

**实现工作树**：`D:/autostack/.wt/lang-1149/auto-lang`，分支 `plan-1149-dev`。auto-ui 验收用同级树 `D:/autostack/.wt/lang-1149/auto-ui`，只跑用例，不改产品代码。

## 7. 验收标准

- **AC-01**（work）V-01 在 AutoLang 受检包面按指定顺序产出 `13/7.5`，局部和 model 写入均能取到正确值。
- **AC-02**（work）V-02～V-06 达到各自的类型、精度、兼容及诊断预期。
- **AC-03**（work）：SD-01 写入 `m2-autoui.md`，条文与实现一致。
- **AC-04**（work）V-07 原样转绿。`ace-core` 全过，`ace-av` 按开工时的配对基面实跑对照，核对失败用例和首错，零新增失败或错误变化。
- **AC-05**（merge）：按计划流程落主、归档；`plan114_widget_packages` 整组在 master 上通过。

## 8. 执行步骤

开工前若有原生 TODO 工具，先把下列任务 ID 登记进去（见 work 技能「在当前工具里跟踪」）。

- [x] T-01 记录裁定（owner_stage: work）
  - Q1=A、Q2=A，r2 已写入 §5、§6、§7。仅完成规划裁定，产品用例待执行。
  - 依赖：无。关联：AC-01、AC-03。
- [x] T-02 验证并补齐标量入槽（owner_stage: work）
  - **决策记录（2026-11-28）**：`push`／`insert` 的实参位**已经装箱**——`resolve.rs::check_push_value` 对 `Dyn` 列表的非 `Dyn` 值做 `coerce_dynamic(…, Dyn)`，降成 `DynPack`。T-02 不需要补写入指令。缺口只在读取侧：插值构建把 `Dyn` 部件强制成文本（`DynTake` 取 `Str`），持数值的 `Dyn` 取不到。PLAN-131 当时记的「数值不物化」归因因此更正。
  - 基面（auto-lang `91c89c829`，`plan1149_*` 7 例 1 过 6 败）：逐类型、局部→赋值、直接 push 三例都是插值处 `Trap { DynTypeMismatch }`；图表形编译级用例与混合字段用例因用例写法问题未到达目标（已改正）；「列表进插值」一例基面即过。
  - 用例形态的取舍：场景车道不支持 `for row in .data`（以 widget 形参作被迭代量），跨包子 widget 也不在场景可定向的组件表里。所以图表形（V-07）在语言侧只做受检编译（`compile_age_package_widget_runtime`，与宿主同一入口、含 MIR 校验），执行结果由 auto-ui 原用例判定；语言侧的执行用例用单 widget 场景车道覆盖同一条读路径。
  - 先复现 V-01，并在同一编译路径核对局部、model 列表生成的写入指令。登记实际基面、失败和定向样本。复用既有 `DynPack` 表示，在写入边界验证装箱与所有权，再按 V-02 验证存储和值。插值输出由 T-03 关闭。
  - 命令 `cargo nextest run -p ace-av --test conformance plan1149`。交付前复核 V-03、V-04 与既有约束。
  - 依赖：T-01。关联：AC-01、AC-02。
- [x] T-03 实现动态标量插值（owner_stage: work）
  - `resolve.rs`：包面的 `Dyn` 插值部件改为对操作数做 `TextDisplay`（原为 `coerce_dynamic(…, StrOwned)`）。只改插值入口；`DynTake` 式提取不动。
  - `av-core/src/av.rs`：`TextDisplay` 对装箱值补 f64、u64、bool；不能显示的装箱载荷由 Infra 改为 `Trap { DynTypeMismatch }`。
  - **T-02 时未知的第二条路径**：auto-ui 的原用例在运行前先过 A2X-TS 后端（生成 Vue SFC），它拒绝 `TextDisplay of Dyn`。`a2x-ts` 增加运行时函数 `a2x_dyn_display_plain`（没有 JSON 能力时动态值是普通 JS 值），包面的 `Dyn` 显示降到它；已开 JSON 能力的仍走原有 `a2x_dyn_display`。TS 侧数字：恰为 f32 的按 f32 规则显示，其余按 f64。
  - 核对 AGE `__fstr` 生成的 `TextDisplay` 或等价受检显示适配，复用实际类型的格式化。校验编译、MIR 准入和 AV 终态，不扩大 `DynTake` 的类型转换规则。关闭 V-01、V-02、V-05～V-07。
  - 依赖：T-02。关联：AC-01、AC-04。
- [x] T-04 规范增量 SD-01（owner_stage: work）
  - `docs/specs/ace-migration/m2-autoui.md` 新增一节「受检包面动态列表里的标量与插值显示（PLAN-1149）」，位于 PLAN-110 节之后、015 Notes 节之前：入槽前装箱、插值时格式化、拒绝的边界。
  - 依赖：T-02、T-03。关联：AC-03。
- [x] T-05 终审与合并（owner_stage: review，随后 merge）
  - 终审三轮（独立上下文）：第一、二轮 `needs_fix`，第三轮 `pass`。合并见下方「合并与归档」。
  - 独立复核入槽、显示、具名拒绝及原 AutoUI 用例。冻结通过复审的提交，跑 `cargo t ace-source ace-av` 与 AutoUI `plan114_widget_packages` 整组，按计划流程核对两仓版本、落主与归档。
  - 依赖：T-02～T-04。关联：AC-04、AC-05。

## 9. 复审记录

2026-11-28 stage: new | plan_id: PLAN-1149 | plan_revision: r1 | outcome: blocked（待 Q1、Q2 裁定）| from: PLAN-131 归档遗留 | next: user（§10 的 Q1、Q2），裁定后转 work

2026-11-28 stage: new | plan_id: PLAN-1149 | plan_revision: r2 | outcome: pass（Q1=A、Q2=A，T-01 已完成） | tasks: T-02～T-05 待实施 | acceptance: AC-01～AC-05 | spec_delta: SD-01 | next: work，T-02 固定失败基面并验证装箱路径。产品测试未运行。

## 10. 待澄清事项

- Q1、Q2 已定，见 §5。
- **Q3 已裁定：A（用户，2026-11-28）**——维持现行取值，V-03 与合同条文已按此改写（r3）。原问题记录：V-03 与 §5「已定合同」写的是「`Dyn` 持 int 落到 `List<float>` 赋值或提取位置须具名拒绝，无隐式 int 到 f32 的宽度转换」。**现行规则相反**：包面对「`Dyn` 落到 float 注解位」走既有的 JSON 数值取值（`resolve.rs::coerce_expected_dynamic` → `auto.json.number-f32.v1`），`var f float = xs[0]`（xs 持 int 42）静默得到 f32。两条路可选：**A** 维持现行取值，把 V-03 与合同条文改成「按既有 Dyn→float 数值取值」；**B** 按条文改成具名拒绝，这会改动既有的 json 数值取值规则（PLAN-117/120 的消费点受影响）。本会话没有改动它；用例 `plan1149_an_int_in_a_dynamic_list_is_not_widened_to_float` 按条文写、标 `#[ignore]` 并注明原因。
- T-02 基面失败集合（见 §9 的记录）：`ace-av` 18 例，全在 c_provider_1125、py_lane_probe_1094 与三个资源硬门三族，与上一计划的记录同族。131 的原始日志已按「合并即删」清除，本次只能按族名对应，没有逐例名比对。
- **Q4 已了**：终审已由独立上下文的复审承担（第一轮 `needs_fix`，见 §9）。
- **Q5（待用户确认，阻塞 T-05）**：A2X-TS 后端在没有 JSON 能力时，动态值是不带 f32／f64 标签的普通 JS 数字。它与 AV 的显示只在「**恰为 f32 可表示的 f64 值**」上不同（TS 按 f32 规则，AV 按 f64），例如 `1.0000001192092896`、`Infinity`、`-0.0`，以及 2²⁴ 以上 f32 可表示的大整数：f64 的 `1073741824.0`（2³⁰）在 TS 显示 `1073741800`、在 AV 显示 `1073741824`（终审 R-12 实测）。第二轮独立复审的结论：接受并写明在合同上站得住，不必强制选 B。两条路：**A（建议）** 接受这条边界，规范已如实写明；**B** 彻底消除——入槽时给 f64 打类型标签，属于新的设计，需要另立任务。
- **观察（与本计划无关，不阻塞）**：auto-ui `plan120_auto_edit::iced_editor_change_reaches_the_oninput_handler` 在两仓 master 上即红（编辑器 `on_change` 没有派发 authored `oninput` handler，实际 0、期望 1）。本计划的改动没有触及这条路径。

**测试记录（2026-11-28，工作会话；命令均在 `D:/autostack/.wt/lang-1149/`）**

| 范围 | 命令 | 结果 | 用时 |
|---|---|---|---|
| 新增用例（`ace-av` conformance `plan1149_*`） | `cd auto-lang/experimental/ace && cargo nextest run -p ace-av --test conformance plan1149` | 7 例：6 过、1 例 `#[ignore]`（Q3） | 合计 0.23 s；单例 0.11～0.23 s |
| `ace-core` conformance | `cargo nextest run -p ace-core --test conformance --no-fail-fast` | 1031/1031 | 7.9 s |
| `ace-av` conformance | `cargo nextest run -p ace-av --test conformance --no-fail-fast` | 1696 例，1677 过，19 败（18 例基面＋上述 ignore 前的 Q3 用例） | 334 s |
| `ace-a2x-ts` | `cargo nextest run -p ace-a2x-ts` | 48/48 | 0.5 s |
| auto-ui `plan114_widget_packages` | `cargo test -p auto-ui-runtime --features ace-bridge --test plan114_widget_packages -- --test-threads=1` | 61/61，含原版 `p107_chart_builder`（`13/7.5`） | 59 s |

新增 7 例的行为与耗时：图表形过受检 widget 运行时编译 0.20 s；混合字段编译期 `is arm type mismatch` 0.22 s；装箱标量逐类型插值与重复读取 0.20 s；model 列表直接 push 与局部再赋值一致 0.16 s；具体 f32 插值对照 0.16 s；列表进插值具名陷阱 0.16 s；int 取 float（ignore）。基线上的首错：三例 `Trap { DynTypeMismatch }`（插值处）。

`ace-av` 失败按族：`c_provider_1125` 8、`py_lane_probe_1094` 7、`av_owned_resources`／`av_dynamic_resources`／`av_collections_resources` 各 1，另有 Q3 一例。与改动相关的 `plan118_*`、`plan116_*`、`plan131_*` 全过。资源等待：auto-ui 新工作树首次全量构建一次，provider 需在树内自带构建预备一次（不带 `ACE_NODE_DESKTOP_PREPARED_RUSTC`，退出 0），否则 `require_prepared` 报缺 provider。未跑 `cargo t ace-source ace-av` 固定组（留给 T-05）。

工作树：auto-lang `D:/autostack/.wt/lang-1149/auto-lang`，分支 `plan-1149-dev`，基面 `91c89c829`，代码提交 `b96eb4300`。同级树：auto-ui `5852f7b3`（只跑用例，未改）、auto-web `5d97406`、auto-down `456c86a`（分离头）。原始日志在 `D:/autostack/plan-artifacts/plan-1149/`（`core.log`、`av.log`、`a2x.log`、`av-fails-u.txt`）。

stage: work | plan_id: PLAN-1149 | plan_revision: r2 | outcome: pass（T-02～T-04 完成并提交；Q3=A 已落；T-05 转独立复审）| worktree_path: D:/autostack/.wt/lang-1149/auto-lang | branch: plan-1149-dev | base_commit: 91c89c829 | code_commit: b96eb4300 | dependency_revisions: auto-ui 5852f7b3（只读验收）| task_ids: T-02、T-03、T-04 已完成；T-05 待办 | evidence: 见上表 | blockers: 无 | next_responsible_role: review（用户已要求独立复审）

2026-11-28 stage: work | plan_id: PLAN-1149 | plan_revision: r3 | outcome: pass | change: Q3=A——V-03 与 §5 合同改为「float 注解位沿用现行 Dyn→float 数值取值」；用例 `plan1149_an_int_in_a_dynamic_list_takes_the_existing_float_rule` 去掉 ignore、钉住 `42` | next: review（独立上下文）

2026-11-28 stage: review | review_scope: final | plan_id: PLAN-1149 | plan_revision: r3 | outcome: needs_fix | reviewer: 独立终审上下文（与实现会话不同；子代理会话，未暴露模型/会话 ID；`auto-plan-review` skill 在本环境无法按名调用，改为读取其 SKILL.md 按流程执行）| worktree_path: D:/autostack/.wt/lang-1149/auto-lang | branch: plan-1149-dev | reviewed_commit: 3e25b48d3（代码提交 b96eb4300 + Q3 用例/规范提交 3e25b48d3）| base_commit: 91c89c829 | dependency_revisions: auto-ui 5852f7b3（同级树，只读验收）| worktree_state: 复审前后 `git status --short` 均为空 | acceptance_results: AC-01 pass；AC-02 fail（V-06 在待审提交上无用例，见 R-1；V-02 的两条后端一致性对 f64 不成立，见 R-2）；AC-03 partial（SD-01「AV 与 A2X-TS 给出同样的文本」对部分 f64 输入不成立，见 R-2）；AC-04 partial（`ace-core` 1031/1031、`ace-a2x-ts` 48/48、auto-ui `plan114_widget_packages` 61/61 含原版 `p107_chart_builder` 均由本会话重跑；`ace-av` 整套未重跑，18 例基面败按日志与本会话抽查判定）| pending_closeout_gates: `cargo t ace-source ace-av` 固定组、`ace-av` 整套对照、master 上 `plan114_widget_packages` 整组 | findings: R-1、R-2 major；R-3～R-6 minor | next: work（T-02/T-03 受影响部分重开，修 R-1、R-2 后重新提交复审；T-05 待办）

**本会话实际运行的命令与结果**（均在 `3e25b48d3` 上；临时探针已删除并还原，`git status` 干净）

| 范围 | 命令 | 结果 |
|---|---|---|
| `plan1149_*` | `cargo nextest run -p ace-av --test conformance plan1149` | **6/6 过**（0.124～0.176 s），不是记录里的 7 例 |
| `ace-core` | `cargo nextest run -p ace-core --test conformance --no-fail-fast` | 1031/1031，8.5 s |
| `ace-a2x-ts` | `cargo nextest run -p ace-a2x-ts` | 48/48 |
| auto-ui | `cargo test -p auto-ui-runtime --features ace-bridge --test plan114_widget_packages -- --test-threads=1`（带 `ACE_NODE_DESKTOP_PREPARED_RUSTC`、`AUTO_UI_ACE_NODE_E2E=1`） | 61/61，90 s，含 `p107_chart_builder_uses_types_of_selected_bound_record_fields` |
| 基面败抽查 | `plan1125_c_provider_calls_the_real_c_strlen`、`plan1094_py_nested_call_runs_42`、`av_owned_r1_worker_memory_hard_gate_parent_sampled` | 仍败：`foreign.prepared: parity1093_c closure missing …descriptor.json`；`prepared provider closure missing …py.descriptor.json`；`AC_AV_CASE_WORKER is not set`。均为未跑 prepare 车道，与动态值/文本显示无关 |
| 变异 1：`resolve.rs` 临时回到基面 | 同上 plan1149 定向 + 临时探针 | 4 例红（逐类型、model/局部、具体 f32 对照、int 取 float）；`chart_shape` 编译级、混合字段、V-06 探针仍绿 |
| 变异 2：`av.rs` 临时回到基面 | 同上 | 仅「逐类型」红（`Infra("text-display operand holds Dyn(f64)")`）；V-06 探针红（`Infra("…holds Dyn(list) (admission violation)")`）——即待审提交上**没有任何用例**守护这个 Infra→Trap 改动 |
| AV 探针（临时用例） | f64/f32 边值、列表进插值、带 `json.value/1` 的包面 | f32 `0.1`→`0.1`；f64 `0.1d`→`0.1`；f32 `16777217.0`→`16777216`；f64 `16777217.0`→`16777217`；f64 `1.0000000474974513d`→`1.0000000474974513`；f64 `13.0000000001d`→`13`；f64 `1e21`→`100000000000000000000`；列表进插值→`Trap { DynTypeMismatch }`（不是 Infra）；带 JSON 能力 push 标量再插值成功 |
| TS 探针 | node 直接调用 `rt_body.js` 的 `a2x_dyn_display_plain`；并用临时 a2x-ts 用例打印包面降级片段 | 片段确认：包面 `Dyn` 部件降为 `a2x_dyn_display_plain(a2x_list_get(...))`，f32 字面量为 `a2x_f32_bits(bits)`（创建时即精确 f32），f64 为 `a2x_f64_bits`；开 JSON 能力时 push 的标量**不**打 `A2xDyn` 标签，同样走 `a2x_dyn_display_plain`。函数输出：`7.5`、`13`、f32 `0.1`→`0.1`、f64 `0.1`→`0.1`、`16777217`、`true`/`false`、`42`、文本 `note`；列表/对象/null → `DynTypeMismatch`；**f64 `1.0000000474974513`→`1.0000001`、`13.0000000001`→`13.0000000001`、`1e21`→`1e+21`、Infinity→`inf`** |

未独立重跑、沿用实现会话证据的部分：`ace-av` 整套 1696 例（仅读了 `D:/autostack/plan-artifacts/plan-1149/av.log` 的 19 条失败并抽查 3 例）；`cargo t ace-source ace-av`。18 例基面败的判定依据是日志里的首错信息（`c_provider_1125`×8 为 `parity1093_c.descriptor.json` 缺失；`py_lane_probe_1094`×7 为 `py.descriptor.json` 缺失；三个资源硬门为 `AC_AV_CASE_WORKER` 未设），三族都不经过 `TextDisplay`／`__fstr`。限制同实现会话：没有基面上的逐例名可比，只能按族名和首错信息判定。

**发现表**

| ID | 级别 | 问题 | 证据 | 处置建议 |
|---|---|---|---|---|
| R-1 | major | **V-06 在待审提交上没有用例。** `3e25b48d3` 在改 Q3 的同时删掉了 `plan1149_a_list_inside_a_dynamic_list_is_refused_by_name_at_interpolation`，文件头仍写着判据⑥；§9「测试记录」仍列 7 例并写「列表进插值具名陷阱 0.16 s」。`av.rs` 的 Infra→Trap 改动因此没有任何用例守护（变异 2 证明）。AC-02（V-06）无证据。 | `git diff b96eb4300 3e25b48d3`（删 31 行含该用例）；定向跑得 6/6；把该用例临时放回可过（本会话探针：`Trap { DynTypeMismatch }`） | 在 `3e25b48d3` 之后恢复该用例（断言含 `DynTypeMismatch`、不含 `Infra`/`admission violation`），可顺带加 TS 侧的列表/对象→`DynTypeMismatch` 用例；改正 §9 的例数与文件头。T-03 重开。 |
| R-2 | major | **两条后端对 f64 不是同一规则，SD-01 的「AV 执行器与 A2X-TS 后端给出同样的文本」对部分 f64 输入不成立。** `a2x_dyn_display_plain` 用 `Math.fround(v) === v` 判 f32：无 JSON 时 plain JS number 丢失类型，恰为 f32 可表示的 f64 被按 f32 规则显示；非 f32 的 f64 用 `String(v)`，与 AV 具体 f64 的 `fmt_console_f64`（近整数取整、不用指数记法）不同。AV 对装箱 f64 用的是实际类型（f64）规则，TS 不是，违反 Q2=A「按装箱内实际类型的既有规则」。另：`a2x_dyn_display_plain` 在 `ace-a2x-ts` 没有任何用例（48 例无新增），TS 一侧只靠 auto-ui `p107` 的 `13/7.5` 覆盖。 | AV 探针 vs TS 探针：`1.0000000474974513d`→AV `1.0000000474974513`／TS `1.0000001`；`13.0000000001d`→AV `13`／TS `13.0000000001`；`1e21`→AV `100000000000000000000`／TS `1e+21`。常用值（`7.5`、`13.0d`、`0.1`、f32 与 f64 的 `0.1`、bool、文本、int）两后端一致，f32 `0.1` 不会显示成 `0.10000000149011612`（字面量创建即 `a2x_f32_bits`，走 `_displayF32`）。 | 需要裁定而不是纯修补：plain number 无法区分「f32」与「恰为 f32 的 f64」。可选（a）无 JSON 时给 push 进列表的 f64 也打类型标记，让显示按实际类型；（b）用户接受该边界，则把 SD-01 的表述收窄为「f32、int、bool、文本一致；f64 在 TS 后端按 plain number 规则」并写明差异。两种都要补 TS 用例（至少 `0.1d`、`13.0d`、bool、文本、列表→陷阱），AV 侧补 f64 边值的钉住用例。T-03、T-04 重开。 |
| R-3 | minor | 计划文件自洽：§6 末尾仍写「以上用例均为拟定，**未执行**」；§9 测试记录写 7 例（含已删的 V-06），r3 行只提 Q3 用例改名，没提删用例；V-03 的测试把结果经 model 列表带出，断言的是 `42`，与条文一致。Q3 在 §5/§6/§7/§10/SD-01 之间一致（均为 A）。 | 通读计划文件 | 改正 §6 的陈旧句和 §9 的例数；r3 行补「同时删除 V-06 用例」或直接恢复用例（R-1）。 |
| R-4 | minor | V-02「核对每项动态类型与对应值，浮点按位核对」只经显示文本间接核对。f64 `16777217.0`→`16777217` 能区分「被收窄成 f32」，但没有任何断言能区分「f32 被存成 f64」（`7.5` 两种类型显示相同）。V-01 的两支用的是 int `13`，不是 f32 `13.0`；规范提到的 `insert` 没有用例。 | 读用例；AV 探针显示实际行为正确（f32 `16777217.0`→`16777216`，与 f64 可区分） | 加 f32 `16777217.0`（期望 `16777216`）与 f32 `13.0`（期望 `13`）的断言；补一条 `insert` 用例。 |
| R-5 | minor | Q2 条文「未支持的动态载荷在可静态判定时具名拒绝」没有对应的实现或用例。包面上列表元素静态类型就是 `Dyn`，载荷类型要到运行时才知道；实测只有运行时陷阱这一种情形。 | `resolve.rs` 的 `__fstr` 分支对任何 `VT::Dyn` 都发 `TextDisplay`；MIR 校验对 `MirType::Dyn` 源一律放行 | 条文与 SD-01 写明「包面上无可静态判定的情形，一律运行时 `DynTypeMismatch`」，或删去该半句。 |
| R-6 | minor | `plan1149_chart_shape_compiles_through_the_checked_widget_runtime` 只做编译，把 `resolve.rs` 的改动回退它仍绿，本身不是判别用例；支撑 V-07 的是 auto-ui 原用例（本会话重跑通过）。可以接受，但用例注释应说明它不判别插值输出。 | 变异 1 | 注释补一句；或在语言侧用场景车道补一条同形的执行用例。 |

**其余核实项（未列入发现表）**

- 「只在插值入口」：`resolve.rs` 新分支的判据是 `self.coll.age_package`，该标记只在 `resolve_age_package` 里由 `legacy_widgets.is_some()` 置位（第 2457 行），组件面由 `elem_view_admission` 单独标识，不改 `DynTake`、`coerce_dynamic`、`coerce_expected_dynamic`（第 10642 行的 Dyn→F32 未动）。组件面与场景面的 `Dyn` 插值仍走原分支；包面内的场景车道同样命中，这是预期（用例正走这条路）。非 AutoLang profile 不进 `__fstr`。读代码推断，未对组件面跑反例。
- Q1：入槽侧无代码改动，`check_push_value` → `coerce_dynamic(_, Dyn)` 既有；AV 探针 f64 `16777217.0` 与 f32 `16777217.0` 显示不同，证明按位保留且未经 f32。`insert` 未经实测。
- `TextDisplay` 的 Infra→Trap：改动前该 `other` 分支可由 json 值链的 `.str()`（PLAN-117）和组件面的 Dyn 显示到达，载荷为列表/记录时报 Infra；`resolve.rs` 改动后包面插值也会到达。MIR 校验本来就对 `Dyn` 源放行、不看载荷，所以载荷类型不合属语言陷阱，改 Trap 合理，没有把真实缺陷改成陷阱。非 `Dyn` 操作数的 Infra 分支原样保留。`ace-av` 整套日志里没有因这个改动新出现的失败。
- 规范增量：新增一节与 PLAN-110 段（`List<Dyn>` 的 JSON 通道）不矛盾；链接 `../../plans/1149-…` 在主检出存在；条文与实现除 R-2 一句外一致。
- 测试成本：新增 6 例单例 0.12～0.18 s，无超过 10 s 的用例。

**终审第一轮（独立上下文，2026-11-28）：`needs_fix`，2 major、4 minor**——记录见本节上一条 stage: review。处理（提交 `19430e69f`）：

| 发现 | 处置 | 证据 |
|---|---|---|
| R-1 major：V-06 用例在 `3e25b48d3` 被误删 | **已修**：恢复 `plan1149_a_list_inside_a_dynamic_list_is_refused_by_name_at_interpolation` | 定向 7/7；回退 `av.rs` 时该例红（复审者的变异实验） |
| R-2 major：TS 侧 f64 显示与 AV 不同 | **部分修复＋提请裁定**：非 f32 可表示的数字改按 AV 的 f64 控制台规则（`_displayF64`）；新增真 node 用例 `plain_dynamic_display_follows_the_av_rules`。剩余边界（恰为 f32 可表示的 f64）无法在裸 JS 数字上消除，已写入规范与 §5，待 Q5 | `ace-a2x-ts` 49/49 |
| R-3 minor：计划文件陈旧句、例数 | **已修**（r4） | 本文件 |
| R-4 minor：f32/f64 区分、`insert` | **部分**：补 f32 `16777217.0`→`16777216`、`0.1`→`0.1`、f32 `13.0`；`insert` 无法在场景车道执行，记为未实测 | 定向 7/7 |
| R-5 minor：「可静态判定时具名拒绝」无实现 | **已修**：合同与规范改为「只有运行时陷阱」 | SD-01 |
| R-6 minor：图表形用例不判别 | **已修**：注释写明它不判别插值输出 | — |

修复后的检查：`plan1149_*` 7/7（0.12～0.17 s）；`ace-a2x-ts` 49/49（0.47 s）；auto-ui `plan114_widget_packages` 61/61（58 s）。`ace-core`、`ace-av` 整套未重跑：本轮改动只在 TS 运行时与测试文件，AV/Core 的产品代码与第一轮复审时逐字节相同（`git diff 3e25b48d3 19430e69f -- experimental/ace/crates/av-core experimental/ace/crates/core` 为空）。

stage: work | plan_id: PLAN-1149 | plan_revision: r4 | outcome: blocked（终审第一轮的发现已处理；待 Q5 确认与第二轮复审）| code_commit: 19430e69f | task_ids: T-02～T-04 已完成；T-05 待办 | blockers: Q5（§10）| next_responsible_role: user（Q5）→ review（第二轮）

2026-11-28 stage: review | plan_id: PLAN-1149 | plan_revision: r4 | reviewed_commit: 19430e69f | outcome: needs_fix | review_scope: final（第二轮）| reviewer: 独立终审上下文（与实现会话不同；子代理会话，未暴露模型/会话 ID）| worktree_path: D:/autostack/.wt/lang-1149/auto-lang | branch: plan-1149-dev | base_commit: 91c89c829 | dependency_revisions: auto-ui 5852f7b3（同级树，只读验收）| worktree_state: 复审前后 `git status --short` 均为空，HEAD 仍为 `19430e69f` | acceptance_results: AC-01 pass；AC-02 partial（V-01～V-06 均有用例且可判别，但 Q2 在「启用 JSON 能力的包面」上 TS 与 AV 不一致，见 R-9）；AC-03 partial（SD-01 新增一节有一处示例写错、一处断言不成立，见 R-8、R-9）；AC-04 partial（见下表，`ace-av` 整套仍未重跑）| q5: 作为已知边界来审——A 在合同上站得住，前提是文字改准（见 R-8）；不需要为满足 Q2=A 强制选 B | pending_closeout_gates: `cargo t ace-source ace-av` 固定组、`ace-av` 整套对照、master 上 `plan114_widget_packages` 整组 | findings: R-7、R-9 major；R-8、R-10、R-11 minor | next: work（修 R-7、R-9，改 R-8、R-10、R-11 后重新提交复审）；Q5 仍待用户确认，不因本轮结论改变选项

**第一轮发现的关闭情况**

| 第一轮 ID | 结论 | 依据 |
|---|---|---|
| R-1 | 已关闭 | 用例已恢复；把 `av.rs` 临时回到基面后该例红（`Infra("…holds Dyn(list) (admission violation)")`），`19430e69f` 上绿 |
| R-2 | 部分关闭，余下两处（R-7、R-9） | 非 f32 可表示的 f64 现在走 `_displayF64`；把 `rt_body.js` 临时回到 `3e25b48d3` 后新用例红（`13.0000000001` ≠ `13`）。但 `_displayF64` 对小于 1e-6 的值会截位（R-7），JSON 包面未覆盖（R-9） |
| R-3 | 已关闭 | §6「未执行」句已改；例数更正为 7 |
| R-4 | 已关闭（`insert` 记为未实测，如实） | f32 `16777217.0`→`16777216`、f32 `0.1`→`0.1`、两支改用 f32 `13.0`，均在用例里 |
| R-5 | 已关闭（§6 一处漏改，见 R-11） | §5 合同与 SD-01 已改为「只有运行时陷阱」 |
| R-6 | **未处理**，处理表写「已修」不实（见 R-11） | `plan1149_dyn_list_values.rs` 第 74～78 行注释与第一轮逐字相同，没有「不判别插值输出」的说明 |

**本轮实际运行的命令与结果**（均在 `19430e69f` 上）

| 范围 | 命令 | 结果 |
|---|---|---|
| `plan1149_*` | `cargo nextest run -p ace-av --test conformance plan1149` | 7/7，0.095～0.148 s |
| `ace-a2x-ts` | `cargo nextest run -p ace-a2x-ts --no-fail-fast` | 49/49，0.5 s |
| `ace-core` | `cargo nextest run -p ace-core --test conformance --no-fail-fast` | 1031/1031，6.9 s |
| auto-ui | `cargo test -p auto-ui-runtime --features ace-bridge --test plan114_widget_packages -- --test-threads=1`（带 `ACE_NODE_DESKTOP_PREPARED_RUSTC`、`AUTO_UI_ACE_NODE_E2E=1`） | 61/61，79 s，含 `p107_chart_builder_uses_types_of_selected_bound_record_fields` |
| 修复 diff 的范围 | `git diff 3e25b48d3 19430e69f -- experimental/ace/crates/av-core experimental/ace/crates/core` | 0 行，确为空；全部改动是 `rt_body.js`、`ts_runtime_and_provider.rs`、`plan1149_dyn_list_values.rs`、`m2-autoui.md` |
| 变异 3：`av.rs` → 基面 | 同上 plan1149 定向（当时探针模块尚在，共 9 例） | V-06 与「逐类型」两例红，其余绿 |
| 变异 4：`rt_body.js` → `3e25b48d3` | `cargo nextest run -p ace-a2x-ts` | 仅 `plain_dynamic_display_follows_the_av_rules` 红（actual `13.0000000001`，expected `13`） |
| AV 探针（临时用例，已删） | 向 `List<Dyn>` push 23 个 f64 字面量后逐个插值 | 见下方 AV／TS 对照表 |
| TS 探针 | node 直接调用 `rt_body.js` 的 `a2x_dyn_display_plain` | 见下方对照表 |
| JSON 包面探针（临时 a2x-ts 用例，已删） | 以 `ac.source.modules.packages/v1` + `json.value/1` 编译一个 widget：handler `xs.push(7.5)`、`xs.push(true)`、`xs.push(fields.a)`，view 插值三个元素 | 视图降级为 `a2x_dyn_display(…)`（不是 `a2x_dyn_display_plain`）；handler 为 `a2x_dyn_pack(a2x_f32_bits(…), "f32")`、`a2x_dyn_pack(t4, "bool")`，即**带标签** |

`ace-av` 整套与 `cargo t ace-source ace-av` 未重跑。沿用第一轮证据的范围：`ace-core`（本轮已重跑，结果相同）、`ace-av` 整套的 18 例基面败判定。成立理由：`av-core`、`core` 两个目录在两轮待审提交之间逐字节相同；`ace-av` 的测试二进制里变了的只有 `plan1149_dyn_list_values.rs`（已重跑 7/7）。TS 运行时的改动不进入 `ace-av`。

**AV 与 TS 的 f64 对照**（AV 为包面执行实测；TS 为直接调用 `a2x_dyn_display_plain`。第一轮已确认包面 `Dyn` 部件降级到该函数、f64 字面量经 `a2x_f64_bits`）

| 输入（f64） | AV | TS | 结论 |
|---|---|---|---|
| `0.1`、`13.0`、`2.5`、`-2.5`、`0.5`、`1.5`、`3.141592653589793`、`0.30000000000000004` | 最短十进制 | 同 | 一致 |
| `13.0000000001`、`-13.0000000001`、`-12.9999999999` | `13`、`-13`、`-13` | 同 | 一致（近整数取整） |
| `999999999999999.9`、`1000000000000000.0` | 原样、`1000000000000000` | 同 | 一致（1e15 边界） |
| `100000000000000000000.0`、`123456789012345680000.0`、`1e21`、`1.5e21` | 不用指数记法 | 同 | 一致 |
| `0.000001`、`0.0000001`、`0.0000001234567890123` | 不用指数记法 | 同 | 一致 |
| **`0.00000012345678901234567`**（及其负值） | `0.00000012345678901234566` | `0.00000012345678901235` | **不一致**：`toFixed(20)` 只给 20 位小数，需 24 位，丢了 4 位有效数字（R-7） |
| `1e-27` | `0`（近整数取整） | `0` | 一致 |
| `-0.0` | `0` | `-0` | **不一致**（属 Q5 边界类，但文字没提，R-8） |
| `1.0000000474974513` | `1.0000000474974513` | `1.0000001` | 不一致，即 Q5 边界 |
| `Infinity`、`-Infinity` | `Infinity`、`-Infinity`（读 `fmt_console_f64` 推断，未在 AV 实测） | `inf`、`-inf` | Q5 边界 |
| `NaN` | `NaN`（读代码推断） | `NaN` | 一致 |
| `1e308` | 未测 | 309 位整数 | 未核实 |

非数字：bool `true`/`false`、文本、bigint（`10n`→`10`，`-10n`→`-10`）、列表/对象→`DynTypeMismatch`，TS 侧实测；与 AV 一致（AV 一侧为第一轮与现有用例的证据）。

**发现表**

| ID | 级别 | 问题 | 证据 | 处置建议 |
|---|---|---|---|---|
| R-7 | major | **`_displayF64` 与 `fmt_console_f64` 不等价：小于 1e-6 的值被 `toFixed(20)` 截位。** 需要 20 位以上小数的 f64（约 1e-7 量级带 15～17 位有效数字）在 TS 侧少掉末尾几位。这不是 Q5 所说的边界（该值不是 f32 可表示的），是 R-2 的残留。新用例只测了 `1.5e-8`（有效数字少，不触发）。 | AV `0.00000012345678901234566`／TS `0.00000012345678901235` | 用 `toExponential` 的数字自行展开成定点记法（或按需增加 `toFixed` 位数，上限 100 位足够，AV 会把 <1e-9 的差值取整，实际只在 1e-7～1e-6 之间需要多于 20 位）；用例补 `1.2345678901234567e-7` → `0.00000012345678901234566`。 |
| R-9 | major | **「启用 JSON 能力时动态值带类型标签，没有这条边界」不成立。** 启用 JSON 能力的包面（如 `017-chat` 这类用 `Http.get_json` 的控件）里，push 进 `List<Dyn>` 的值确实带标签、视图走 `a2x_dyn_display`；但该函数（`src/runtime/widget_json.js`，本次未改）只认 `str`、`f32`、`i32/u32/i64/u64/f64`：装箱的 **bool** 落到 `_trap("DynTypeMismatch")`，而 AV 显示 `true`；装箱的 **f64** 用 `String(value)`，`13.0000000001` 给 `13.0000000001`（AV 给 `13`）。Q2=A 的 bool／f64 在这条面上没有落实，SD-01 的断言与实现相反。基面上这条路径同样会陷阱（经 `a2x_dyn_take`），所以不是回归，是合同与新写的规范条文没有兑现，也没有用例。 | JSON 包面探针的降级片段（实测）；`widget_json.js` 第 102～110 行（读代码）。未在 node 里端到端执行 `a2x_dyn_display(…, "bool")`，陷阱是读代码推断。 | `a2x_dyn_display` 补 bool 分支，f64 分支改用 `_displayF64`；加一条 JSON 包面的 node 用例（push bool、f64 后插值）。若决定不在本计划处理，则 SD-01 删去该句并写明「JSON 包面上 bool／f64 的插值仍为已知缺口」，且 AC-02/AC-03 不能记 pass。 |
| R-8 | minor | **Q5 与规范边界文字有三处不准。** ① SD-01 示例「f64 的 `1.0000000474974513` 显示 `1`」不对，TS 实测显示 `1.0000001`。② 边界不只有「需要 17 位有效数字才看得出」的冷门值：`-0.0`（AV `0`／TS `-0`）和 `Infinity`（AV `Infinity`／TS `inf`）都在其中，更容易遇到，文字没提。③ §9 处理表写「已写入规范与 §5」，但 §5 合同里没有边界文字，只有 §10 Q5 和 SD-01 有。 | TS 探针（`-0`、`1.0000001`、`inf`）；AV 探针（`-0.0d`→`0`）；§5 第 80 行 | 改正示例；把 `-0.0`、`Infinity` 列进边界说明；§5 补一句或把处理表改成「已写入规范与 §10」。 |
| R-10 | minor | `_displayF64` 的其余部分经上述对照与代码核对等价：近整数判据 `abs(value - rounded) < 1e-9 && abs(rounded) < 1e15` 与 Rust 一致；负数中点（`-2.5`）因差值不小于 1e-9 不进取整分支，`Math.round` 与 `f64::round` 的半舍入方向差异不可达；≥1e21 的 double 都是整数，`BigInt(value)` 安全；17 位有效数字在 1e-6～1e21 区间 `String` 与 Rust 最短十进制一致。 | 对照表 | 无需处置，记录核对结论。 |
| R-11 | minor | 计划自洽：§6 的 V-06 行仍写「静态可判定时报具名诊断」，与 §5、SD-01 的「只有运行时陷阱」矛盾（R-5 漏改）；R-6 的处理表写「已修：注释写明它不判别插值输出」，实际注释未改。 | §6 第 101 行；用例文件第 74～78 行 | 改 V-06 行；补注释或把处理表改为「未处理」。 |

**关于 Q5 的判断**。A（接受并写明）在合同上站得住：Q2=A 要求「按装箱内实际类型的既有规则」，在无 JSON 能力的 A2X-TS 运行时里，f32 与 f64 落到同一个不带标签的 JS number 上，类型信息在入槽时已不存在，显示函数无从遵守；要消除只能改入槽表示（B），那确实是新的设计。它不构成「必须选 B 才满足 Q2=A」的理由，但有两个前提：边界文字要准（R-8），并且规范不能同时声称其它面「没有边界」而实际有（R-9）。R-7 不属于 Q5，无论选 A 或 B 都要修。本轮 `needs_fix` 不取决于 Q5 的选择。

**连续两轮终审未过的诊断（work 技能要求，2026-11-28）**。第一轮 needs_fix（R-1、R-2 major），修复后第二轮仍 needs_fix（R-7、R-9 major）。错在哪：

| 遗漏 | 为什么前两轮检查没发现 | 本轮的调整 |
|---|---|---|
| 修复 R-6 的脚本中途断言失败，注释根本没写进用例，而处理表写了「已修」 | 我没有回读文件就报了结果 | 逐条回读改动（`git diff`）后再填处理表 |
| `_displayF64` 用 `toFixed(20)` 展开小值，17 位有效数字时截位（R-7） | 只用手挑的几个简单值对拍，没有覆盖「有效数字多且绝对值小」的输入 | 让 AV 的 `fmt_console_f64` 自己产出 30 个值的期望文本（含复审点名的值），逐值写进 node 用例对拍；改为逐位取最短可回读十进制再自行展开 |
| 规范写了「启用 JSON 能力时没有这条边界」，但那条路径的显示函数不认 bool、f64 也不用控制台规则（R-9） | 那句话是推断，没有在该路径上跑过 | 修 `a2x_dyn_display`（补 bool、f64 走 `_displayF64`），node 用例直接对带类型标签的值断言 |
| 边界文字的例子写错（`1.0000000474974513` 其实不是 f32 可表示的值），漏了 `-0.0` | 例子凭记忆写 | 用对拍实测更正为 `1.0000001192092896`（1＋2⁻²³），并把 `-0.0`、`Infinity` 列入 |

**第二轮发现的处置（提交见下）**：R-7 已修（对拍表含 `0.00000012345678901234566`）；R-9 已修（JSON 路径的显示按标签走）；R-8 已修（三处文字）；R-10 无需处置；R-11 已修（§6 V-06 行、图表形用例注释）。检查：`ace-a2x-ts` 49/49；`plan1149_*` 7/7；auto-ui `plan114_widget_packages` 61/61（见下一条记录的实际数字）。

stage: work | plan_id: PLAN-1149 | plan_revision: r5 | outcome: blocked（第二轮发现已处理；待 Q5 确认与第三轮复审）| next_responsible_role: user（Q5）→ review（第三轮）

第二轮处置的提交：`3a8c4ff02`。检查（auto-ui 同级树）：`ace-a2x-ts` 49/49（0.55 s，对拍表 30 个 f64 值）；`plan1149_*` 7/7（0.14 s）；auto-ui `plan114_widget_packages` 61/61（60 s）；相邻走脚本后端／JSON 能力的文件：`plan105_u03_sfc_status` 3/3、`plan105_p013_sfc` 5/5、`plan111_package_text_input` 1/1、`plan113_026_sqlite_bridge` 1/1、`plan112_a2vue_lane_store` 6/6、`plan112_a2vue_sites` 1 过 2 忽略、`plan1134_a2vue_front` 1/1、`plan110_av_lane` 4/4、`plan120_a2vue` 1/1、`plan116_a2vue_sites` 2 忽略。`plan120_auto_edit` 9 过 1 败（`iced_editor_change_reaches_the_oninput_handler`）——**同一例在两仓 master 的主检出上同样失败**，是与本计划无关的基面红；它是本次新发现的 master 已知红，登记在 §10。`av-core`、`core` 自 `3e25b48d3` 起无改动（diff 为空），`ace-core`／`ace-av` 整套沿用第一、二轮复审的证据。

2026-11-28 stage: review | plan_id: PLAN-1149 | plan_revision: r5 | reviewed_commit: 3a8c4ff02 | outcome: pass | review_scope: final（第三轮）| reviewer: 独立终审上下文（与实现会话不同；子代理会话，未暴露模型/会话 ID）| worktree_path: D:/autostack/.wt/lang-1149/auto-lang | branch: plan-1149-dev | base_commit: 91c89c829 | dependency_revisions: auto-ui 5852f7b3（同级树，只读验收）| worktree_state: 复审前后 `git status --short` 均为空，HEAD 仍为 `3a8c4ff02`；auto-ui 树干净 | acceptance_results: AC-01 pass；AC-02 pass（V-01～V-07 均有可判别用例或由 auto-ui 原用例判定；Q5 边界为已写明的例外）；AC-03 pass（SD-01 与实现一致，边界条文准确；一处可选补充见 R-14）；AC-04 partial（见下）；AC-05 pending（merge）| q5: A 站得住，重申第二轮结论；pass 的前提是用户按 Q5=A 确认或另作裁定——若选 B，属新设计，另行立项，不影响本提交的 pass | findings: 无 major；R-12、R-13 minor（文字）；R-14 可选 | pending_closeout_gates: Q5 的用户确认；`cargo t ace-source ace-av` 固定组；`ace-av` 整套对照（沿用证据，见下）；master 上 `plan114_widget_packages` 整组；auto-ui 浏览器腿（`plan120_a2vue_browser`、`plan1134_a2vue_chrome`）未跑 | next: user（Q5）→ merge（T-05）

**第二轮发现的关闭情况**

| 第二轮 ID | 结论 | 依据 |
|---|---|---|
| R-7 | 已关闭 | `_displayF64` 改为逐位取最短可回读十进制后自行展开。本会话用另写的 8062 个值对拍（含随机位模式），非 f32 可表示的值零差异。把 `widget_json.js` 临时回到 `19430e69f` 时新用例红（actual `13.0000000001`） |
| R-9 | 已关闭 | `a2x_dyn_display` 补 bool、f64 走 `_displayF64`；node 用例对带标签的 `A2xDyn` 直接断言；`checked_widget_json_*` 五例均过 |
| R-8 | 已关闭 | SD-01 与 §5 边界段、§10 Q5 的例子改为 `1.0000001192092896`（TS `1.0000001`），列入 `Infinity`、`-0.0`；`1.0000000474974513` 改为「不是边界」的反例 |
| R-10 | 无需处置 | — |
| R-11 | 已关闭 | §6 V-06 行改为「没有静态可判定的情形」；图表形用例注释含「它**不判别插值输出**」 |

**本会话实际运行的命令与结果**（均在 `3a8c4ff02` 上）

| 范围 | 命令 | 结果 |
|---|---|---|
| `plan1149_*` | `cargo nextest run -p ace-av --test conformance plan1149` | 7/7，0.160～0.180 s |
| `ace-a2x-ts` | `cargo nextest run -p ace-a2x-ts --no-fail-fast` | 49/49，0.56 s（含 `checked_widget_json_*` 与 `plain_dynamic_display_follows_the_av_rules`） |
| `ace-core` | `cargo nextest run -p ace-core --test conformance --no-fail-fast` | 1031/1031，8.2 s |
| auto-ui | `cargo test -p auto-ui-runtime --features ace-bridge --test plan114_widget_packages -- --test-threads=1`（带 `ACE_NODE_DESKTOP_PREPARED_RUSTC`、`AUTO_UI_ACE_NODE_E2E=1`） | 61/61，84 s，含 `p107_chart_builder_uses_types_of_selected_bound_record_fields` |
| auto-ui Vue 车道 | `cargo test -p auto-ui-runtime --features ace-bridge --test plan120_a2vue --test plan112_a2vue_lane_store --test plan1134_a2vue_front` | 6/6、1/1（17.5 s）、1/1；浏览器腿未跑 |
| auto-ui 观察 | `cargo test … --test plan120_auto_edit iced_editor_change_reaches_the_oninput_handler -- --test-threads=1` | 在同级树上同样失败：`left: 0, right: 1`（编辑器变更没有派发 handler） |
| 修复 diff 范围 | `git diff 19430e69f 3a8c4ff02 -- experimental/ace/crates/av-core experimental/ace/crates/core` | 0 行 |
| 变异 5：`widget_json.js` → `19430e69f` | `cargo nextest run -p ace-a2x-ts` | 仅 `plain_dynamic_display_follows_the_av_rules` 红 |
| AV 文本对拍 | 把 `av.rs::fmt_console_f64` 原样抄成独立程序（`D:/autostack/plan-artifacts/plan-1149/review/my_oracle.rs`），输出 56 个指定值 + 4000 个随机位模式 + 4000 个分频带随机值的文本；node 侧用 `a2x_f64_bits(位模式)` 重建同一 double 后过 `a2x_dyn_display_plain` | 8062 个值：非 f32 可表示的 **0 个差异**；f32 可表示的 273 个差异，全部是 `-0`（AV `0`／TS `-0`） |

指定值覆盖：负数近整数（`-13.0000000001`、`-0.9999999995`、`-1.000000001`）、1e15 边界两侧（`999999999999999.9`、`999999999999998.9`、`1000000000000000.1`、`-999999999999999.9`）、1e-9 判据两侧（`1.0000000005`、`1.000000001`、`0.999999999`、`-0.9999999995`）、`toPrecision` 进位（`9.999999999999999e5`、`…e6`、`…e14`、`…e15`、`…e16`、`…e20`、`…e21`）、需 17 位的小值（`1.2345678901234567e-5`、`…e-6`、`…e-7`、`1.0000000000000002e-7`、`2.2250738585072014e-308`、`1e-100`）、`1e21` 恰好、`1e21` 两侧、`1.7976931348623157e308`、`-0.0`、`5e-324`、半整数（`2.5`、`-2.5`、`4503599627370495.5`）。展开逻辑逐情形核对：前导零（`0.000001` → 数字串 `0000001` 去成 `1`，`scale = -6`）；介于 0 与 1e-6 之间（`1.2345678901234566e-7` → `scale = -23`，补 6 个零）；恰好 `1e21`（`1e+21` → `scale = 21`）；带小数的指数形式（`1.5e+21`）。

沿用前两轮证据、本轮未重跑：`ace-av` 整套、`cargo t ace-source ace-av`。成立理由不变：`av-core`、`core` 自 `3e25b48d3` 起逐字节相同，`ace-av` 测试二进制里只有 `plan1149_dyn_list_values.rs` 变过（已重跑）。

**发现表**

| ID | 级别 | 问题 | 证据 | 处置建议 |
|---|---|---|---|---|
| R-12 | minor | **边界条文字面准确，但例子偏冷门，低估了可见程度。** 「恰为 f32 可表示的 f64」还包括 2²⁴ 以上的 2 的幂等 f32 可表示的大整数：它们在 TS 按 f32 规则（至多 9 位有效数字）显示。f64 `1073741824.0`（2³⁰）TS 显示 `1073741800`、AV 显示 `1073741824`；2⁶⁰ TS `1152921500000000000`、AV `1152921504606847000`。比 `1.0000001192092896` 更显眼，且仍属 Q5=A 所接受的同一类。 | node 直接调用（TS）；AV 文本来自抄录的 `fmt_console_f64` 程序，未在包面执行 | 规范边界段与 Q5 各加一个大整数的例子。不阻塞。 |
| R-13 | minor | §9 末尾 `stage: work` 记录写在 `plan_revision: r5`，行内 `outcome: blocked` 与 Q5 待确认一致；诊断表四行与两轮复审记录逐条相符，如实。§10「观察」称该例在两仓 master 复现——本会话未在 master 复跑，只在同级树复现；归因判断见下。 | 通读 §5、§6、§9、§10 | 无需处置。 |

**关于 auto-ui `plan120_auto_edit` 归因的判断**：站得住。理由：① 该用例的源只含 `text "count"`、`int` model 和 store 消息，没有 f 字符串、没有 `List<Dyn>`、没有 `Dyn` 插值；② 失败点是 `push_editor_change` 之后计数仍为 0，即编辑器变更到 handler 的事件派发，本计划的四处改动（`resolve.rs` 的 `__fstr` Dyn 分支、`av.rs` 的 `TextDisplay` Dyn 载荷分支、`rt_body.js`、`widget_json.js`）都不在这条路径上；③ 同一失败在同级树复现，与实现会话报告的 master 现象一致。未独立做的：在两仓 master 主检出上复跑。

**关于 Q5 的判断（重申）**：A（接受并写明）在合同上站得住。无 JSON 能力时 f32 与 f64 在入槽后是同一个不带标签的 JS number，显示函数无从区分；要消除只能改入槽表示（B），属新设计。本轮已核实差异仅限「f32 可表示的数字」：数值上非 f32 可表示的零差异；`NaN` 两侧都是 `NaN`；bool、文本、整数（含 bigint）一致；启用 JSON 能力时按标签显示，bool／f64／f32／整数与 AV 一致。前提「文字准确」已满足，建议按 R-12 补例。

**验证了与读代码推断的区分**

- 实测：上表全部命令；8062 值对拍（AV 文本来自抄录的 `fmt_console_f64`，不是包面执行，但函数体与 `av.rs` 逐字相同）；TS 侧是直接调用运行时函数，包面降级到该函数是第一轮实测的，本轮降级代码未改。
- 读代码推断：JSON 包面上 `a2x_dyn_display` 的新分支只由 node 用例对 `A2xDyn` 直接断言覆盖，没有经过完整的 JSON 包面编译＋执行。
- 未能核实：auto-ui 浏览器腿；`ace-av` 整套与 `cargo t` 固定组；在 master 上复跑 `plan120_auto_edit`；`insert` 入槽。

**第三轮独立终审（2026-11-28，待审 `3a8c4ff02`）：`pass`**，无 major；R-7、R-9、R-8、R-11 均确认关闭。复审者另取 8062 个值把 `_displayF64` 与 `fmt_console_f64` 对拍：非 f32 可表示的值零差异。两条 minor：
- R-12：边界文字准确，但例子偏冷门——2²⁴ 以上 f32 可表示的大整数在 TS 按 f32 规则显示（至多 9 位有效数字），f64 `1073741824.0` 在 TS 显示 `1073741800`。**已补**进规范边界段与 Q5（纯文档提交，见下）。
- R-13：无需处置（§10「观察」里「在两仓 master 主检出复现」是本会话跑的，复审者只在同级树复现）。

T-05 合并前仍挂着的门：Q5 的用户确认；`cargo t ace-source ace-av` 固定组；落主后 master 上的 `plan114_widget_packages` 整组；auto-ui 浏览器腿（`plan120_a2vue_browser`、`plan1134_a2vue_chrome`，三轮都没跑）。

stage: review | plan_id: PLAN-1149 | plan_revision: r5 | reviewed_commit: 3a8c4ff02 | outcome: pass（详见本节上一条独立复审记录）| next: user（Q5）→ merge（T-05）

**合并与归档（2026-11-28）**

用户回复「继续」，按建议的 **Q5=A** 执行（接受并保留已写明的 A2X-TS 数值边界）；这不是对 A 的显式点名，若要改为 B（入槽打类型标签）需另立计划，不影响本次交付的内容。

| 检查点 | 证据 |
|---|---|
| `prepared` | 复审 `pass`（r5，待审 `3a8c4ff02`）；其后两个纯文档后继：边界补大整数例子、规范里的来源链接改为归档路径。规范增量：`docs/specs/ace-migration/m2-autoui.md` 新增一节 |
| 固定组门 | `python scripts/fixed-tests.py ace-source ace-av`（先 `--prepare-only`，再 `--run-prepared`；日志 `plan-artifacts/plan-1149/fixed-group.log`，已随暂存范围删除）：`ace-source` 1147 例 1145 过、2 败、1 跳过；`ace-av` 1863 例 1848 过、15 败、33 跳过。**17 例失败全部在 master 上同样失败**：`ace-core` lib 的 `packages_reject_private_access_const_assign_store_export_and_templates`、`age_package_legacy_list_default_types_match_their_elements`（已在主检出 master `f0add074b` 复跑确认）；`c_provider_1125` 8 例、`py_lane_probe_1094` 7 例（缺 prepare 车道的描述文件） |
| 未执行 | auto-ui 浏览器腿 `plan120_a2vue_browser`、`plan1134_a2vue_chrome`：需要 `AUTO_UI_ACE_WEB_E2E=1` 与一份已构建的 Vue 工程，没有设置时用例自行返回，**等于没跑** |
| `landed` | 变基到 master `f0add074b`（只多 1 条他人文档提交，无冲突；代码与复审时逐字节相同）。哈希映射：`b96eb4300`→`f607e202d`、`3e25b48d3`→`9439c3129`、`19430e69f`→`d845c84bf`、`3a8c4ff02`→`85b507f22`、`a469bfb52`→`b8bf0c20a`，其后 `dca68441d`（来源链接）。master `f0add074b` → `dca68441d`，`--ff-only`，合并提交 0 个 |
| 落主后验证（主检出） | auto-ui master `5852f7b3` 对 auto-lang master `dca68441d`：`plan114_widget_packages` 61/61（66 s，含原版 `p107_chart_builder`）；`plan105_u03_sfc_status` 3/3、`plan105_p013_sfc` 5/5、`plan131_013_todo_component_lane` 1/1、`plan110_av_lane` 4/4、`plan112_a2vue_lane_store` 6/6、`plan1134_a2vue_front` 1/1、`plan120_a2vue` 1/1。auto-lang：`plan1149_*` 7/7 |
| `archived` | `docs/plans/archive/1149-age-dyn-list-values-and-interpolation.md` |

**验收对照**：AC-01～AC-03 由 `plan1149_*`（7 例）与 SD-01 满足；AC-04 由 `p107_chart_builder` 转绿与 `ace-core`／`ace-av` 失败集不超出基面满足；AC-05 落主与 master 上的整组满足。浏览器腿未执行，见上。

**留下的事项**：auto-ui `plan120_auto_edit::iced_editor_change_reaches_the_oninput_handler` 与 `ace-core` lib 的上述两例在 master 上为红，均与本计划无关，未处理。Q5 的边界若要消除需另立计划。

stage: merge | plan_id: PLAN-1149 | plan_revision: r5 | outcome: pass | delivery_commit: auto-lang `dca68441d` | canonical: `docs/specs/ace-migration/m2-autoui.md` | archive: `docs/plans/archive/1149-age-dyn-list-values-and-interpolation.md` | cleaned: 见下

**清理（2026-11-28）**：移除前 4 个工作树逐一确认洁净、提交全在 master 上、`wt-guard.ps1` clean。已移除 `D:/autostack/.wt/lang-1149/{auto-lang,auto-ui,auto-web,auto-down}` 与空的组目录；已删分支 `plan-1149-dev`（`dca68441d`）。`plan-artifacts/plan-1149/` 按「合并即删」整范围删除，无持有项；登记表已记 `plan-1149`＝`deleted-at-merge`。批回归到期检查：1149 不是 10 的倍数，不触发。发布产物不在范围内，未检查。
