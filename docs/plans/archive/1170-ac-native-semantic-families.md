---
plan_id: PLAN-1170
status: archived               # drafting → executing → execution_done → reviewed → archived
feature_name: ac-native-semantic-families
author: [Codex]
created_at: 2026-11-30
updated_at: 2026-12-01

# /auto-plan:review 结束时填写：
supersedes_spec_components: [docs/specs/auto-ac/language-native-lane.md]
new_spec_components: [docs/specs/auto-ac/native-scheduler-and-unwind.md]
touched_goals: [GOAL-002, GOAL-016]

affects: [auto-ac, ace-migration, auto-test-case]
current_step: 8
total_steps: 8
---

# [PLAN-1170] AC 原生语义面补齐（调度臂 / 错误展开 / 闭包容器 / 剩余指令面）

## 0. 变更摘要

PLAN-1163 把直接 AC 视图从 21 行接到 **264 PASS / 623 行**（语言源原生车道：
`ac/mir-native-language-v1`），并冻结了 359 条跳过行的逐行归属。剩余缺口按根因分成五类：

| 类 | 行数（ac-direct 视图） | 根因 | owner |
|---|---|---|---|
| A 原生后端语义 | **~102** | 调度臂未接 33；`mn.invoke` 错误展开 17；closures+容器（List/Variant）21；其余指令/类型（FieldMove/ListFieldView/StrFind/Trim/Upper/窄类型/入口/verify）31 | **本计划** |
| B 前端面 | 78 | `source.undefined` 58、`source.cte.unserved` 9、nested-fn 7、nil-op 3、iterate 1 | 前端面计划（1171，T-01 后立） |
| C AV/原生语义分歧 | 5 | `D-1163-02` trap 70 vs AV 42 | 本计划 T-05 裁定或记档 |
| D 面域/观测 | 44 | N1 auto-script 10、N3 文本返回值 18、F1 FFI 16 | PLAN-1164 |
| E 未测/原族标签 | ~128 | packages/多文件 C1 113、C2 12、C4 3 | T-01 审计后归 1171/1164 |

**本计划只承接 A（含 C 的裁定）：目标 AC ≈ 366/623（约 59%）**，不承诺单独把 AC 补到 AV 的
620；完整齐平需要 A+B+C+D+E 四条线合流（D 见 1164，B/E 见 1171，C 见本计划裁定）。这是对
“1170 能否补齐所有缺口”的明确回答：**不能单独补齐，但它是最大的一块（约 102 行）**。

## 1. 目标

- 在语言原生车道上接通**调度臂**：语言 lowering 产出的 SCHED_*/`__sched_*` 单元按 1167/1067
  的调度车道契约发射，`17_async` 等族从具名 `sched-lane` 转 PASS。
- 实现**错误展开**（`Invoke/Raise` 终止子）在原生面的等价执行（失败值分支 / landing pad 的
  加法方案），`13_errors`/`14_generators` 的 `mn.invoke` 行转 PASS 或按 C 类记档。
- 接通 **closures + 容器**：闭包单元携带 List/Variant 槽与容器指令（或按能力路由到
  collections 单元契约），`07_collections`/`15_generics` 的 `mn.unsupported.type` 行转 PASS。
- 补齐**剩余指令面**：FieldMove/owned 字段提取、ListFieldView、StrFind/StrTrim/StrUpper、
  float 打印（实现或具名边界）、窄类型运算、`function-kind` 的 Method 单元。
- 对 `D-1163-02` 五条 trap 语义分歧给出**裁定**（修到 AV 等价或更新行预期并记档），不留悬空。
- 非目标：不改 AV/A2R/Gen1 判据；不承接 N1/N3/F1（1164）与 frontend/packages 面（1171）；
  不做第二前端；不改变已转 PASS 的 264 行判据。

## 2. 架构方案

- **调度臂**：`ace-native` 已有 `Arm::Sched`（`sched_native_build`/`emit_sched_unit_coff`/
  `SchedCtx`）。本计划新增语言 lowering → 调度单元的构建适配（任务序言/`.is_task` 形状与
  `sched_callees` 表对齐），并按 PLAN-1067 的串行/预算契约链接运行；不新造调度运行时。
- **错误展开**：`Terminator::Invoke/Raise` 是 AV 的既有语义；原生面需要一个**加法**方案
  （优先“失败值 + 显式分支”把 Invoke 降为普通控制流，避免引入 SEH/landing pad 平台依赖；
  若不可行则落具名边界）。T-01 先出决策记录，不在未定案前改 ISA 形状。
- **闭包+容器**：复用 1163 的 routing；为 closures 单元扩展容器槽/指令的发射（或把带容器的
  闭包单元交给 collections 单元的 cell 契约），保持既有 264 行不变。
- **剩余指令**：按族逐个接运行期（collections-runtime / text-runtime）或具名边界；
  float 打印按 console/1 文案格式决定实现或具名（`language-native-lane.md` §5 记录）。
- 所有新能力只对 Language 臂生效；AV/标量/数字/Stateful 臂零行为变化。

## 3. 技术栈

Windows x64 MSVC、ACE CST 语言前端 + 共享 Typed MIR、`ace-native`（`LowerMode::Language`、
closures/collections/sched 发射器）、`ace-collections-runtime`、`ace-sched-runtime`、
rust-lld、TestCase AutoDown（`--target ac`）。实施专树
`D:/autostack/.wt/lang-1170/auto-lang`，分支 `plan-1170-dev`，材料目录
`D:/autostack/plan-artifacts/plan-1170/`。

## 4. 需求分析与背景调查

- 依据 [Design 64](../design/64-cst-language-native-bridge.md)、[归档 PLAN-1163](archive/1163-ace-cst-language-native-bridge.md)
  的族表与 §9 证据、[language-native-lane.md](../specs/auto-ac/language-native-lane.md) §4/§5、
  [m2-denominator delta-2026-11-30](../specs/ace-migration/m2-denominator.md)、PLAN-1067（调度臂）、
  PLAN-1164（面域）与 PLAN-1068（三端验收）。
- 冻结输入（1163 归档轮）：ac-direct 623 = 264 PASS + 359 SKIP；A 类 102 行的实测消息分布：
  `sched-lane` 33、`mn.unsupported.type` 21、`mn.invoke` 17、`mn.unsupported.instruction` 13、
  FieldMove 4、backend.lowering 其余 5、text-scan 2、float 打印 2、function-kind 2、
  runtime-value 3、admit.mir 1、verify 1。
- 代码接缝：`driver.rs` 的 Language 臂与 routing；`closures_lower.rs`/`collections_lower.rs`
  的容器与打印面；`sched.rs` 的 `emit_sched_program_objects`/`sched_callees`；
  `ace-lowering` 的 `Terminator::Invoke/Raise` 产出；`collections-runtime` 的 `mn_coll_*` 面。
- 约束：1163 已转 PASS 的 264 行不得回退；AV 视图 620 PASS + 3 条既有基面红不变；固定组与
  `cargo t` 纪律按仓规；Linux/WSL 腿不在 Windows 执行（2026-11-14 裁定）。

## 5. 详细设计

### 5.1 T-01 缺口审计与决策（先冻结分母）

对 A 类 102 行逐行复核（1163 的诊断证据 + 当前代码），产出：
1) 每行的**接缝分类**：调度/错误展开/闭包容器/指令/运行期符号/入口；
2) 调度臂与 Invoke/Raise 的**加法方案决策**（Design 65 或等价决策记录）：失败值分支 vs
   landing pad；调度单元契约（任务序言、callee 表、预算/串行）；
3) float 打印与 `function-kind` 的**边界裁定**（实现或具名，理由入规范）；
4) `D-1163-02` 五条的 AV 等价判定（可修/记档）。

### 5.2 族接线

- **调度**：语言模块出现 `Sched*`/`__sched_*` 时路由 `Arm::Sched`；任务单元构建按 1067
  的 `sched_callees` 表对齐，console/文本运行期沿用既有链接；每族正例真实 PE、诊断例
  stage/code。
- **错误展开**：按 T-01 决策把 `Invoke/Raise` 降为显式控制流（失败值 + 分支/landing
  块），保持 `catch/finally` 的既有语义；负例（未捕获/重复抛出）按 AV 的判据。
- **闭包+容器**：扩展 closures 单元槽/指令面或路由到 collections 单元；为 List/Variant
  槽提供 cell 表示与所有权/借用纪律（资源面按 1167 的 state carrier 对账）。
- **剩余指令**：FieldMove/ListFieldView/StrFind/StrTrim/StrUpper/窄类型/入口/verify 逐项
  接运行期或具名；console 打印的 float 分支按裁定落地。

### 5.3 判据与回归

- 每行仍用**自己的 oracle**（exit 或 stage/code），不以“能编译/能退出”代替负例；
- 反控：改错一行 oracle 必须 FAIL；语法错必须在 parse 面拒绝（沿用 1163 V-02 机制）；
- 1163 的 264 行与本计划新增行同门：`case-ac-language-parity` 必须全绿（按行计）。

## 6. 测试设计

| ID | 输入、入口和判据 |
|---|---|
| V-01 | T-01 对 102 行逐行分类，分类互斥、总数守恒；决策记录落 Design/规范。 |
| V-02 | 调度族：正例真实 PE exit 与 oracle 一致；`native.sched-unsupported` 不再出现于转 PASS 行；负例按 stage/code。 |
| V-03 | 错误展开：`13_errors`/`14_generators` 的 `mn.invoke` 行按族给出“转 PASS/记档”两列；catch/finally 正负例成对。 |
| V-04 | 闭包+容器：`07_collections`/`15_generics` 的 `type` 行转 PASS；既有 closure 行不回退。 |
| V-05 | 剩余指令/边界：每族正例 + 具名负例；float 打印与 function-kind 有裁定记录。 |
| V-06 | 冻结门：`case-ac-language-parity`、`case-ac-native`、`case-ac-mn`、`case-ac-cte`、`case-av-language-parity`（620 PASS/3 基面红不变）、`auto-test-case`，按真实修改加 `ace-native`/`ace-lowering`/`ace-av`/`ace-source` 受影响组。 |

## 7. 验收标准

| ID | owner_stage | 可验收结果 |
|---|---|---|
| AC-01 | work | A 类 102 行逐行有归属：转 PASS 的行有真实 PE 证据；保留的行有 `mn.unsupported.backend/<code>` 或裁定记录。V-01～V-05。 |
| AC-02 | work | 调度与错误展开两族按 T-01 决策落地（或按裁定记档），`native.sched-unsupported`/`mn.invoke` 不再作为未经裁定的终态。V-02/V-03。 |
| AC-03 | work | 闭包+容器与剩余指令族按族接线；1163 的 264 PASS 零回退；`D-1163-02` 有裁定（修或记档）。V-04/V-05。 |
| AC-04 | review | 独立复审逐项核断言/真实 PE/未覆盖族/AV/Gen1 邻接；规范增量（language-native-lane 更新 + scheduler/unwind 新规范）复核。 |
| AC-05 | merge | 规范落库、计划归档、材料与专树清理；1171/1164 的族清单更新。 |

## 8. 执行步骤

- [x] T-01 冻结 A 类分母与决策（work）。逐行分类 102 行；出调度臂/错误展开/float 打印/
  function-kind/D-1163-02 的决策记录；必要时立 Design 65。AC-01、V-01。
- [x] T-02 调度臂接线（work）。语言模块 → 调度单元 → 真实 PE；`17_async` 族转 PASS。AC-02、V-02。
- [x] T-03 错误展开（work）。按 T-01 决策实现 Invoke/Raise 的加法方案；`13_errors`/
  `14_generators` 族验收。AC-02、V-03。
- [x] T-04 闭包+容器（work）。closures 单元携带 List/Variant；`07_collections`/`15_generics`
  族验收；1163 的 closure 行零回退。AC-03、V-04。
- [x] T-05 剩余指令与边界（work）。FieldMove/ListFieldView/StrFind/Trim/Upper/窄类型/入口/
  verify；float 打印与 function-kind 裁定落地；`D-1163-02` 裁定。AC-03、V-05。
- [x] T-06 汇总并复验（work）。冻结逐行结果与族表，跑 V-06，准备规范增量。AC-01～03。
- [x] T-07 独立复审（review）。AC-04。
- [x] T-08 合入并交（merge）。AC-05。

## 9. 复审记录

- 2026-11-30，`stage: new | plan_id: PLAN-1170 | plan_revision: 1 | outcome: pass | next: work/T-01`。
  依据 1163 归档族表与 359 条具名缺口；明确本计划只承接 A 类 102 行（+C 的裁定），B/E 交
  1171（待立），D 交 1164，验收 owner 仍为 1068。T-01～T-08、AC-01～AC-05 待实施与复验。

- 2026-11-30，T-01/T-02/T-04 进行中记录（`stage: work | plan_revision: 1 | outcome: pass | next: work/T-03`）。
  专树 `D:/autostack/.wt/lang-1170/auto-lang`，分支 `plan-1170-dev`，基面 master `1791e9abf8`。
  **T-01 分母（实测）**：623 = 264 非缺口 + 359 具名缺口；逐行按真实 worker 首失败分类，本计划范围 A+C = 131 行
  （调度 44 / 错误展开 19 / 闭包容器 22 / 指令 28 / float 4 / 准入 9 / D-1163-02 5），前端 178、面域与多文件
  归 1171/1164。决策记录落 [Design 68](../design/68-ac-native-scheduler-and-unwind.md)（65/66 号已被占用）。
  **T-02 调度**：语言模块的 `Sched*` 改走 1067 lane 表 + 调度库 + drain 包装层（路由，不新造运行时）；
  加法新增 `SchedVal` tag 3（宽整数，普通 Auto 的 int 消息是 I64）；21 行真实 PE 通过并翻转语料
  （`17_async`）。具名边界 15 行：future/deferred/detach 12（运行时无 future 单元）、singleton 1、
  RecordView 形参 1、未回复 ask 1。
  **T-04 闭包+容器**：closures 单元移植 collections 车道的 List/Variant/Place/Str 臂；`DefKind::Method` 单元；
  放宽只对语言路由生效（既有 K06/typed-container 拒绝断言保留）。15 行 PASS 并翻转。剩余：owned 元素 place 7、
  `ListFieldView` 1、`mn.invoke` 1。
  **T-05（部分）**：StrFind/StrTrim/StrUpper（全 Unicode 大写）、owned Str 字段读、ListFieldView、console float
  （AV 规则 + no_std Dragon4）；16 行 PASS 并翻转。未闭合：`Dyn(List)` 动态下标 5、`D-1163-02` 裁定。
  **基线红核实**：`sched_m2_1067`（基面 28 中 20 红，`mn_pio_state_address`）与 `closures_typed_tier` 3 条
  （缺 `ACE_COLLECTIONS_RUNTIME_LIB`）在未改动基面同红（临时专树复跑后已清理），非本计划引入。
  T-03（错误展开 lowering）实施中；T-05 收尾、T-06 冻结门、T-07、T-08 未开始。

- 2026-12-01，T-03/T-05/T-06（`stage: work | plan_revision: 1 | outcome: pass | next: review/T-07`）。
  代码提交 `9dd1254b35`（其后仅文档提交）。**T-03 错误展开**：`Invoke`/`Raise`/`LangFail` 降为失败值 + 显式分支
  （每线程错误记录、失败在调用点离帧、每个 Return 复查、未捕获经包装层打印 `MN-LANG-ERROR` 并 exit 70、
  handler 下越界按 AV 文案成为语言错误），通用/collections/closures/调度四条语言路由；worker+父侧把语言错误
  传输报告为 `run/lang.error`。**T-05 收尾**：`D-1163-02` 五行裁定为原生表示缺陷（记档，仍 OPEN，owner 为
  生成器/变体状态表示）。**T-06**：直接 AC 视图 **337 RUN / 286 SKIP**（本计划翻转 73 行：调度 21、闭包容器/
  方法单元/文本/字段/float 28、错误展开 24），其余保留行的 `skip-reason` 刷新为当前实测码。
  **V-06 冻结门（专树，机器空闲时单实例；冻结代码 `9dd1254b35`）**：

  | 组 | 结果 | 墙钟 |
  |---|---|---|
  | `case-ac-language-parity` | **PASS**：337 PASS / 447 SKIP / 884 NOT_RUN（target=ac） | 71 s |
  | `case-ac-native` / `case-ac-mn` / `case-ac-cte` / `auto-test-case` | PASS | 18 / 6 / 7 / 5 s |
  | `ace-lowering` / `ace-av` | PASS | 5 / 114 s |
  | `case-av-language-parity` | 620 PASS + 3 红（`legacy.cookbook.asynchronous.002_timeout` FAIL、`py.slicing.1127.numpy-torch`、`py.float-args.1129.torch-lr-computed` ERROR）——与 PLAN-1163 记录的基面红同集，AV 零回归 | 208 s |
  | `ace-source` | 1198/1200，2 红 = packages 既有红（与 1163 同） | 35 s |
  | `ace-native` | 377/400，23 红 = 22 条 `sched_*` + `console_out_native_1041::out01…import_closure` | 108 s |

  准备：`python scripts/fixed-tests.py <10 组> --prepare-only` 13 m 27 s（冷）+ 53 s（父侧修正后增量）；资源等待
  约 2 min（另一会话 PLAN-1097 在跑 `cargo t ace-native`，等其结束才启动）。**基线红核实**（临时基面专树
  `1791e9abf8` 复跑后已清理）：`sched_m2_1067` 基面 28 中 20 红（`mn_pio_state_address`）；
  `out01…import_closure` 基面同行同消息红（`GetEnvironmentVariableA` 被 PE 导入审计拒绝）——均非本计划引入。
  **本计划新增用例（13 条，debug，均含准备/清理）**：`closures_t04_1170`（3 条：1.38 / 1.65 / 1.77 s）、
  `plan1170_t05_text`（4 条：0.32 / 0.52 / 1.11 / 1.48 s）、`lang_error_t03_1170`（6 条：0.50–1.09 s）。
  **逐行探针**（595 条单文件 `.at` 行，真实 worker，6 并行）：70 s，单例最长 4.06 s。探针口径修正：
  auto-script 语法行不在本车道（曾误翻 5 行，门首跑暴露后恢复）。**门首跑红**：父侧未读语言配方的
  `ok.diagnostic`（8 条 `lang.error` 行被当成功运行）——已修；重跑全绿。
  **已知限制**（记入规范 §3）：恢复路径未设包装层开关；`task` 体内 try/catch 在调度路由为具名拒绝；
  通用车道 `Invoke` 下 `ListGet`/`ListPlace`/`ForeignCall`/`HttpCall`/`SchedAwait` 为具名拒绝。
  T-07 独立复审、T-08 合入未开始。

- 2026-12-01，T-07 独立复审第一轮（`stage: review | plan_revision: 1 | outcome: needs_fix | next: work`）。
  全新上下文的复审子代理按「核实不信任」审计（HEAD `9b20b6b1b9`）。**确认成立**：语料算术 623 = 337 + 286
  （基面 359 ignored，翻转 73）；337 条 live 行经真实 worker 330 PASS（其余 7 条为探针读不了的判据，由门覆盖）；
  8 条 `lang.error` 行消息与 AV 文本逐字一致；43 条带 stdout 的翻转行逐字节相等；零回退（按 id 对账 595 行，
  260 → 335）；`ace-lowering` 为加法；共享运行时的修复成立；无调试打印/被削弱的断言。**必修 5 项**：
  (1) 调度路由上未被保护的调用失败后所在帧继续执行；(2) `lang.error` 靠嗅探 stderr 可被程序伪造；
  (3) 12 条 skip 原因非当前实测码；(4) `av.parity.1090.late-reply` 的 `native.sched-unsupported` 未经裁定；
  (5) closures 放宽有多处未按路由门控（捕获/签名域、指令白名单、`BorrowEnd` drop；`lower.rs` 三条文本指令同类）。
  **修复**（代码提交 `183fdb14f3`，语料 `f017de7b70`，规范 `2bc99398bb`）：(1) 通用 lowerer 在未被保护的
  `Call` 后查失败标志并跳失败出口；(2) 新增 `LANG_ERROR_EXIT_CODE = 73`，只有语言车道错误出口帮助函数能产生，
  worker 按「73 + 标记行」判定，1067 调度车道保持 exit 70；(3)(4) skip 原因改为实测码，`late-reply` 裁定为 future 族
  边界；(5) 全部按 language 标志选择。修复后独立复核：全量探针逐行无变化、本计划测试 17/17、`ace-lowering` 9/9、
  closures tier 既有拒绝断言 4/4。**V-06 复跑（修复后代码 `183fdb14f3`，机器空闲时单实例）**：准备 213 s；
  `case-ac-language-parity` PASS 337（74 s）；`case-ac-native`/`case-ac-mn`/`case-ac-cte`/`auto-test-case`/
  `ace-lowering`/`ace-av` PASS（20/8/7/5/7/114 s）；`case-av-language-parity` 620 PASS + 同一组 3 条基面红（137 s）；
  `ace-source` 1198/1200（19 s）；`ace-native` 377/400，23 红 = 22 条 `sched_*` + 1 条 console 审计（96 s），与首轮同集。
  **记入的已知差**（规范 §3/§4）：声明了 task 的模块中任何 try/catch 在调度路由为具名拒绝；`typed-handle-return`
  并发 handler 的 stdout 顺序不确定（探针只钉 exit）。**未修、记债**：collections 运行时 `prepare` 只有进程内互斥，
  冷 target 下多进程 nextest 可能 os error 5（调度运行时的 `prepare` 有跨进程锁可照搬）。
  第二轮复审（限定上述修复）进行中；T-08 未开始。

- 2026-12-01，T-07 第二轮复审（`stage: review | plan_revision: 1 | outcome: needs_fix | next: work`）。第一个复审子代理
  因使用额度上限中断，无结论；换新上下文重跑，范围限定第一轮的 5 项修复。**确认成立**：未保护调用离帧（通用与
  调度路由、成功调用不受影响）、语料 skip 原因、closures 门控（冻结调用方全为 `false`）、消息与规范数字
  （337/286、73 行翻转）。**必修 1 项**：`lang.error` 通道仍可伪造——包装层把入口的 i32 返回值直接交给
  `ExitProcess`，`fn main() int { eprint("MN-LANG-ERROR: fake"); return 73 }` 即可报出任意 `lang.error`。
  **建议项 3 个**：冻结 closures 准入对零参 lambda 与基面不符（`k02` 要求非空参数）；两处新 rustfmt 差异
  （`sched.rs`、`mn-worker.rs`）；一条拒绝消息里多了一串空格。
  **两次未过的诊断**（按 auto-plan:work 规矩）：未闭合的不变量是「`lang.error` 的判定依据必须是程序写不了的通道」。
  第一轮检查只覆盖「不应依赖 stderr 文本」，我据此换成专用退出码 73，但没有验证「程序能否自己产生该码」——
  任意单一退出码都是 i32 可返回值，这是设计错误而非实现错误；第一轮的伪造测试只覆盖了「exit 70 + 伪造文本」这一半。
  **调整后的方案**：改用程序写不了的**尾行**——错误出口帮助函数在 `ExitProcess(73)` 之前最后打印
  `MN-LANG-EXIT 1`，此时程序代码已不再运行，既不能伪造也压不掉；worker 要求「exit 73 + stderr 末行为该尾行」，
  消息取尾行的前一行（帮助函数自己打印），并取消「必须是首行」的要求。伪造测试补齐四种：`return 73` + 伪造消息
  （两种前缀）、exit 73 无尾行、尾行夹在中间后面还有程序输出、exit 70 + 伪造尾行。
  修复进行中；修复后须再复审并通过，才进入 T-08。

- 2026-12-01，第二轮必修项修复与门复跑（`stage: work | plan_revision: 1 | outcome: pass | next: review`）。
  修复子代理指出「固定尾行」仍可被程序打印，最终通道加**每请求随机数**：worker 生成，只嵌在本次发射的
  目标里（调度路由由包装层在入口前经加法的 `mn_sched_lang_nonce_set` 交给运行时）；worker 规则为
  「exit 73 + stderr 末行 = `MN-LANG-EXIT <nonce>`」，消息取尾行前最近的一条传输行（cell 车道二者之间有
  退出审计行）。代码提交 `7a56d22505`，规范/设计 `5ec7155d29`。独立复核：三种伪造（伪造消息、固定尾行、
  硬编码随机数尾行）均为普通退出；全量探针逐行无变化；本计划测试 + worker 单测 33/33；`ace-lowering` 9/9；
  closures tier 断言 4/4。**V-06 第三次（代码 `7a56d22505`；机器持续有其他会话的构建，准备 1094 s）**：
  `case-ac-language-parity` PASS 337（74 s）；`case-ac-native`/`case-ac-mn`/`case-ac-cte`/`auto-test-case`/
  `ace-lowering` PASS；`case-av-language-parity` 621 PASS + 2 条基面红（`legacy.cookbook.asynchronous.002_timeout`、
  `py.float-args.1129.torch-lr-computed`；`py.slicing.1127.numpy-torch` 本轮通过）（118 s）；`ace-source` 1198/1200；
  `ace-native` 377/400（同集基线红，63 s）。**`ace-av`**：2002 条测试全部 PASS，但运行器判组 FAIL
  （`discovery_complete: false`，并发竞争下的发现/串行性判定）；单独重跑时 `stdlib_sys_973::sys973_v03_process_spawn_capture_timeout_exit`
  报「平台调用超出墙钟预算」（当时 4 个外部构建），隔离重放 PASS ×2——负载归因，与本计划改动无关（前两轮门同组 PASS）。
  第三轮复审进行中。
- 2026-12-01，T-07 第三轮复审（`stage: review | plan_revision: 1 | outcome: needs_fix | next: work`）。前两轮的伪造全部
  确认堵住（伪造消息、固定尾行、硬编码随机数尾行、尾行夹中间、trap 前伪造尾行均为普通退出；8 条 `lang.error` 行、
  调度路由失败任务、同源两次随机数不同均确认）；第二轮三条建议项确认。**必修 1 项**：规范称「程序拿不到随机数」
  不成立——带 `platform.mem`/`file`/`process` 的程序能读自身命令行并打开留在 workdir 的自身 exe，随机数是其中的明文。
  **取舍**：进程内没有对这类程序保密的值，不再换通道，改为把保证范围说准并强制——嵌入随机数的链接按名拒绝这三类
  能力（`mn.unsupported.native.lang-error-channel`；语料无 ac-direct 行用到）。代码+规范 `18ed5acf0b`，设计 `046a1e3cea`；
  本计划测试 34/34，全量探针无变化。**V-06 第四次（代码 `18ed5acf0b`；准备 134 s）**：`case-ac-language-parity` PASS 337（68 s）；
  `case-ac-native`/`case-ac-mn`/`case-ac-cte`/`auto-test-case`/`ace-lowering` PASS；`ace-av` PASS 2002（73 s）；
  `case-av-language-parity` 620 PASS + 同一组 3 条基面红；`ace-source` 1198/1200；`ace-native` 377/400 同集基线红。
  第四轮复审（范围限定能力边界）进行中。
- 2026-12-01，T-07 第四轮复审（`stage: review | plan_revision: 1 | outcome: pass | next: merge/T-08`；
  `reviewed_commit` `47ad713561`）。范围限定第三轮的能力边界：101 个平台符号逐一映射到能力，四条嵌入随机数的
  链接（通用/collections/closures/调度路由）的检查点全部确认；真实 worker 探测——带错误边缘且调用被拒操作的程序、
  调度路由调用被拒操作的程序均以 `mn.unsupported.native.lang-error-channel` 具名拒绝，不带错误边缘的程序行为不变；
  随机数不进环境变量和命令行；全量探针对 `probe-fix.json` 零判定变化；本计划测试 + worker 单测 34/34（最慢 3.9 s）；
  `ace-lowering` 9/9；五文件 rustfmt 无差异。低优先级意见 4 条：时钟能力可缩小随机数的时间候选（已写入规范）、
  拒绝消息里的空格串（已修）、两处过时注释（已修）、collections 车道平台导入本就链接不上（既有缺口，非本计划）。
  四轮合计 3 次 `needs_fix`（5 + 1 + 1 项）全部闭合。T-08 合入开始。

- 2026-12-01，T-08 合入（`stage: merge | plan_revision: 1 | outcome: pass | next: archived`）。
  **`prepared`**：复审基线 `reviewed_commit` `47ad713561`（25 个提交）。**变基**：逐提交解冲突不可行，
  先把分支压成单提交 `bda2f79ccd`——树哈希与 `47ad713561` 完全相同（`0b3337e8…57035b`，内容等价证明）——
  再变基到 master。**合流冲突两处**：(1) Design 68 编号已被 master 的 PLAN-1097 占用，本计划决策记录改号
  **Design 68**，全部引用同步；(2) git 未报的语义冲突——master（PLAN-1097）在 text-runtime 定义了
  `ac_rt_own_display_f32`（文本 display 语义），与本计划同名的 console 文案函数冲突，合并后 337 条全挂；
  保留 master 的名字，本计划的两个函数改名 `ac_rt_own_console_f64/_f32`。合流后复验：全量探针对
  `probe-fix.json` 逐行零变化（330 PASS）；本计划测试 + worker 单测 34/34；`ace-lowering` 9/9；
  closures tier 断言 11/11。
  **V-06 第五次（合流后代码 `47a4fad089`，机器持续有外部构建，准备 792 s）**：`case-ac-language-parity` PASS
  337（77 s）；`case-ac-native`（27 s）/`case-ac-mn`（6 s）/`case-ac-cte`（10 s）/`auto-test-case`（4 s）/
  `ace-lowering`（4 s）PASS；`case-av-language-parity` 622 PASS + 同一组 3 条基面红（134 s）；`ace-av`
  2002 条测试全过、组被运行器判 FAIL（`discovery_complete: false`，并发竞争，81 s）；`ace-source` 1198/1200（12 s）；
  `ace-native` 377/400，23 条同集基线红（90 s）。语料因 master 新增用例为 625 行（337 RUN / 286 SKIP / 2 行无 ac-direct 探针）。
  **`landed`**：`--ff-only` 两次被其他会话抢先（master 期间前进到 `6a19729998`），最终交付提交
  **`0072d136d3`**，master 顶端与之相等，无合并提交。`47a4fad089 → 740026286e → 0072d136d3` 之间只多进了
  其他计划的提交（PLAN-093 两条 `av/src` 改动、PLAN-1142/1097 的计划文档），与本计划文件无重叠；
  `740026286e` 上复跑全量探针（零变化）与 34/34、9/9。对应链：
  `47ad713561`（复审）=树= `bda2f79ccd` → `8dd8a51af4`（变基+冲突解法）→ `47a4fad089`（门）→
  `740026286e`（复验）→ `0072d136d3`（落地）。
  **`archived`**：`4f7478e850` + `cb3d771bd6`，`docs/plans/archive/1170-ac-native-semantic-families.md`（`status: archived`，
  8/8 步），债务 `D-1170-01`（collections 运行时 `prepare` 跨进程竞争）入 `KNOWN-DEBT-AND-RISKS.md`。
  **`cleaned`**：`wt-guard.ps1` 对 `D:/autostack/.wt/lang-1170/auto-lang` 与 `auto-down` 均 clean；两个 worktree、
  分支 `plan-1170-dev`（顶端 `0072d136d3`，已在 master 历史内）与组目录已删除；`D:/autostack/plan-artifacts/plan-1170/`
  （16 GB / 33343 文件，全部在 scope 内，未使用 scope 外路径）整目录删除，登记表记 `deleted-at-merge (no holds)`，
  无持有项。批量回归：1170 非 10 的倍数、无新具名里程碑，不触发。未做部署（不在授权范围内）。
  `completion_kind: delivered`。
## 10. 待澄清事项

- **frontend/packages 面（B 类 78 + E 类 ~128）是否立 1171**：需要 T-01 审计确认这些行是
  “前端未实现的语言形态”还是“AC 面不适用”；若前者，1171 承接前端扩展（L2，需 Design）。
- **错误展开的加法方案**：失败值分支 vs landing pad 的平台依赖取舍，T-01 决策后若触及
  MIR 形状，按 1163 §10 的加法纪律处理（不静默改 ISA）。
- **float 打印文案格式**：console/1 未定义 float 文本格式，若要转 PASS 需先定格式规范。