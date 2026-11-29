---
plan_id: PLAN-1163
status: drafting
feature_name: ACE 语言源直达原生 PE（CST 语言前端 → 共享 Typed MIR → ace-native）
author: [Codex]
created_at: 2026-11-29
updated_at: 2026-11-29
plan_revision: 1
current_step: 2
total_steps: 7
depends_on: [PLAN-1068, PLAN-1144]
supersedes_spec_components: [docs/specs/auto-ac/project.md, docs/specs/ace-migration/m2-denominator.md]
new_spec_components: [docs/specs/auto-ac/language-native-lane.md]
touched_goals: [GOAL-002, GOAL-016]
affects: [auto-ac, ace-migration, auto-test-case]
---

# [PLAN-1163] ACE 语言源直达原生 PE（CST 语言前端 → 共享 Typed MIR → ace-native）

## 0. 变更摘要

PLAN-1144 实测：直接 AC 原生车道（标量事实面）对共享语言语料只有 21/625 行可真实运行，
604 条具名缺口里 443 条在 parse 面即被拒。根因是前端宽度——AV 车道用
`compile_language_source_with_metadata`（CST 语言面）编过 622/623 条 AV 行，而 MN 用标量
面。本计划按 [Design 64](../design/64-cst-language-native-bridge.md) 把**同一语言前端 + 共享
`lower_checked_auto_language` 的 Typed MIR** 接到 `ace-native` 的后端链，按族把 604 条具名
行逐族转 PASS。零新前端、零新 IR、AV 车道零改动。

## 1. 目标

- 在 `experimental/ace/crates/native` 增加一条**语言源原生车道**：`compile_language_source_with_metadata`
  → `lower_checked_auto_language` → `verify_mir` → `split_units` → closures/collections 单元
  COFF → rust-lld → 真实 PE，入口 `d_main`，i32 结果即进程 exit；诊断沿用同一 `stage/code`。
- 用计划内检查（`case-ac-language-parity` 的 625 条直接 AC 行）逐行判定，把已覆盖族的
  `#ignore` 移除并转 PASS；未覆盖族保行、保 oracle、以 `mn.unsupported.backend/<code>`
  具名并交 `D-1144-01` 的族清单。
- 非目标：不改 AV 车道行为、不改 `MirInstr` 形状、不建第二前端、不承诺 AV 运行时语义
  （trace/取消/预算）在原生面等价；auto-script 入口域、文本返回值观测、FFI provider 绑定
  归 PLAN-1164。

## 2. 架构方案

见 [Design 64](../design/64-cst-language-native-bridge.md)：

- 复用 `ace_core::source::adapter::compile_language_source_with_metadata`（与 AV 同一条前端，
  含 packages/instances/CT 钩子位）与 `ace_lowering::lower_checked_auto_language`。
- 新车道只做**接线与族覆盖**：把语言 lowering 的 `MirModule` 交给既有 `split_units` 与
  `closures_units_inner`/`collections_units_inner`，链接既有原生运行期库。
- 诊断面：前端 `Diagnostic` 的 `stage/code` 原样成为 `mn.unsupported.frontend/<stage>/<code>`
  （与今日非语言行同形），后端缺族用 `mn.unsupported.backend/<code>`。

## 3. 技术栈

Windows x64 MSVC、ACE Rust 前端（CST 语言面）、共享 lowering（`AUTO_LANGUAGE_MIR_LOWERING_VERSION`）、
`ace-native`（MIR→CLIF→函数 COFF→rust-lld→PE）、TestCase AutoDown（`--target ac`）。实施专树
`D:/autostack/.wt/lang-1163/auto-lang`，分支 `plan-1163-dev`，材料目录
`D:/autostack/plan-artifacts/plan-1163/`。Linux/WSL 腿按 2026-11-14 裁定不在 Windows 执行。

## 4. 需求分析与背景调查

- 依据 [仓库总览](../specs/overview.md)、[AC 规范](../specs/auto-ac/project.md)（含 1144 交付的
  「直接 AC 共享语料入口」）、[共享语料规范](../specs/auto-test-case/feature-organized-corpus.md)
  §2.1、[M2 分母](../specs/ace-migration/m2-denominator.md)、[1144 归档计划](archive/1144-ace-ac-language-corpus-parity.md)
  与 [Design 64](../design/64-cst-language-native-bridge.md)。起草基面 `d9c888404`，执行时重验
  代码、配置与输入身份。
- 已实测事实（1144 冻结轮）：625 条直接 AC 行 = 21 PASS（15 真实 PE + 6 诊断拒绝）+ 604 具名
  （C1 443 parse 面、C2 36 语义面、C3 8 脚本尾返回、C4 5 运行期观测、F1 72 foreign、F3 1 节点、
  N1 21 auto-script、N3 18 文本返回值）。`C1/C2/C3/C4` 共 492 行是本计划的工作面；`F*/N*`
  93 行归 PLAN-1164。
- 代码接缝已核对：`av/src/language_source_worker.rs:881-907` 的前端+lowering 序列；
  `native/Cargo.toml` 已依赖 `ace-av`/`ace-lowering`/`ace-source-query`/`ace-av-core`；
  `av/src/cache.rs:1020 split_units` 对任意 `MirModule` 可用；`closures_driver.rs:333`/
  `collections_driver.rs:552` 的单元构建入口已存在。**未测**：语言 lowering 实际用到的
  `MirInstr` 子集与 native 覆盖率的差集（T-01 交付）。
- 授权：用户 2026-11-29 明示「这个需要建立新的计划解决，并且继续补齐更多的 AC 语料」；
  Design 64 已注册于 `docs/design/00-intro.md`。本计划不含用户未授权的平台/预算变更。
- 约束：AV 车道与 Gen1/AAC 身份不动；`case-av-language-parity`（622 PASS / 1 基面 FAIL）不得
  因本计划新增红；固定组预算与 `cargo t` 纪律按仓规，不引入全量重跑。

## 5. 详细设计

### 5.1 车道接线（M1/M2）

1. `native/src/driver.rs` 增加语言 lane 的域分支（`Domain::LanguageAuto`）：前端走
   `compile_language_source_with_metadata`（`prepare` 回调供 instances/CT 钩子），lowering 走
   `lower_checked_auto_language(checked, "d_main", snapshot)`，随后 `verify_mir` + `split_units`，
   按模块指令族路由到 `closures_units_inner`/`collections_units_inner`。
2. 入口/退出：`d_main` 的 i32 结果即进程 exit；unit 入口 exit 0。脚本形态（顶层语句序列）
   由语言前端归一化（`normalize_script_if`/脚本尾 return），`C3` 8 行由此关闭。
3. 诊断透传：前端 `Diagnostic{stage,code,message,span}` → worker 的 `mn.unsupported.frontend`
   同形载荷；`source-v1` 诊断通道对语言 lane 同样可用（负例判定面不变）。
4. 不做隐式回退：语言 lane 失败**不回退**标量面（不同判据），直接以该 lane 的 `stage/code`
   报告；`Selection`/`ac` 视图与判据不变。

### 5.2 覆盖矩阵与族划分（M1 决策产物）

以 604 条具名行为输入，对每条记录：前端 stage、lowering 结果、首个未覆盖 MIR 指令/运行期
符号或后端错误码，落成矩阵并折叠进计划 §9。族划分与关单顺序建议：值/算术/控制流/调用 →
记录/枚举 → 泛型/实例 → 所有权/借用 → 错误/生成器 → CT/属性/任务。未覆盖族以
`mn.unsupported.backend/<code>` 具名，交 `D-1144-01` 的族清单更新。

### 5.3 运行期链接

语言 lane 复用既有原生运行期（text/collections/closures/trace）与既有链接器；console/print
若在语言 lowering 中落到宿主调用，按现有 console 运行时映射或具名拒绝（不静默丢弃）。
每族的正例与诊断例成对验收，语义差记入 §9 与 `D-1144-03`。

### 规范增量

| ID | 操作与目标 | 验收 |
|---|---|---|
| SD-01 | 新增 `docs/specs/auto-ac/language-native-lane.md`：语言源原生车道的入口、判据、族覆盖矩阵与具名边界。 | AC-01、AC-02 |
| SD-02 | 更新 `docs/specs/auto-ac/project.md`：直接 AC 入口改为「语言 lane 优先、标量 lane 保留」的现状描述。 | AC-02、AC-04 |
| SD-03 | 更新 `docs/specs/ace-migration/m2-denominator.md`：语言义务在原生面的覆盖计数（族级）。 | AC-03、AC-04 |

## 6. 测试设计

`case-ac-language-parity`（`--target ac`）是唯一主判据；计划内新增用例必须 ≤10 s/例并绑定
断言。逐条验收按「同一源 + 该行自己的 oracle」判定，不以「能编译/能 exit」代替负例。

| ID | 输入、入口和判据 |
|---|---|
| V-01 | T-01 用 604 具名行跑语言 lane，产出覆盖矩阵（stage/指令/运行期符号/错误码）；矩阵必须解释每条首失败，且分类互斥、总数守恒 604。 |
| V-02 | T-02 首族：值/算术/控制流/调用的正例在真实 PE 上 exit 与 oracle 一致；6 条诊断例按 `stage/code` 判；`C3` 8 行转 PASS。反控：把一行 oracle 改错必须 FAIL；把源改成语法错必须在 parse 面拒绝。 |
| V-03 | T-03 组合族逐族：正例真实 PE、诊断例 stage/code；每族给出「转 PASS 行数/保留具名行数」两列，未覆盖族必须有 `mn.unsupported.backend/<code>` 实证。 |
| V-04 | 冻结门：`case-ac-language-parity`、`case-ac-native`、`case-ac-mn`、`case-av-language-parity`（消费方，622 PASS/1 基面 FAIL 不变）、`cargo nextest -p auto-test-case`；按真实修改加 `ace-source`/`ace-lowering`/`ace-native` 受影响组。 |

## 7. 验收标准

| ID | owner_stage | 可验收结果 |
|---|---|---|
| AC-01 | work | 语言 lane 存在并可用：同一 Auto 源经该 lane 得到真实 PE 运行结果或协议具名拒绝；入口/exit/诊断三面有实证。V-01/V-02。 |
| AC-02 | work | 604 条具名行有逐行归属：转 PASS 的行有真实运行证据，保留的行有 `mn.unsupported.backend/<code>` 或前端 stage/code 具名。V-01～V-03。 |
| AC-03 | work | 已覆盖族（至少值/控制流/调用 + 记录/枚举）在本轮转 PASS；未覆盖族清单与唯一 owner 记入 `D-1144-01`。V-03。 |
| AC-04 | review | 独立复审逐项核前端/指令/运行期/期望；AV 与 Gen1 车道零回归；规范增量 SD-01～03 复核。 |
| AC-05 | merge | 规范落库、计划归档、材料与专树清理；1068 可按族表消费。 |

## 8. 执行步骤

开工时在可用任务面板登记下列 ID。

- [x] T-01 冻结语言 lane 基线与覆盖矩阵
  - owner_stage: work。读 Design 64 与 1144 归档计划；在专树内建语言 lane 的最小接线（前端+lowering+split_units），对 604 具名行跑首轮，产出「首失败 stage/指令/运行期符号/错误码」矩阵。AC-01、V-01。
  - 结果（2026-11-29，专树 `D:/autostack/.wt/lang-1163/auto-lang`，提交 `d8a575767`）：新增
    dev-only 探针 `experimental/ace/crates/native/examples/language_lane_matrix.rs`（前端
    `compile_language_source_with_metadata`（带 instances 钩子）→ `lower_checked_auto_language`
    → `verify_mir` → `split_units`，逐案 catch_unwind）。623 条 `ac-direct` 行实测：
    **414 条到达 per-function units**（其中单文件 auto 正例 347/359），前端 203、MIR verify 5、
    panic 1。单文件 auto 负例 64 条按期望 stage/code 拒绝、24 条「编译接受」（正是 `av.trap.*`
    运行期期望，需执行面判定）。按 lane 保真度分桶：single-file-auto 347 编译 / 12 前端缺口 /
    1 panic；project 多文件 22 未探（需 packages 车道）；auto-script 53 未探（`.as`/py 域）；
    CT 12 编译 + 9 需 CTE。指令族前 6：Const 17,059、Bin 10,579、Copy 8,942、BorrowEnd 3,679、
    Call 3,278、Move 3,018，另有 List*/Str*/Variant* 等 → 组合族是 T-03 的主战场。
    **结论**：T-02 的可执行目标是 347 编译行 + 24 条 trap 行；96 条（project 22 / auto-script 53 /
    CTE 9 / 其他 12）按 lane 归 T-03/T-04 与 PLAN-1164。
- [x] T-02 接通首族（值/算术/控制流/调用/脚本入口）
  - owner_stage: work。依赖 T-01。入口 `d_main`/exit、诊断透传、文本与集合运行期链接；把该族行从 `#ignore` 转 PASS，`C3` 8 行一并关闭。AC-01、AC-02、V-02。
  - 结果（2026-11-29，提交 `e9dd068c4`）：新增 `Arm::Language` + `Domain::LanguageAuto` +
    `compile_language`/`MnDriver::request_language`（`native/src/driver.rs`）、`SourceProfile::Language`
    （`source_diagnostics.rs`）、worker 食谱 `ac/mir-native-language-v1`（同 `mnworker/1` 信封、
    同 `source-v1` 严格诊断通道）、父侧常量与派发（`ac_mn.rs`/`mod.rs`）、`contract.rs` 注册表、
    `--target ac` 与驱动过滤双食谱。语料：**159 行从具名缺口转 RUN 并真跑真实 PE**；
    `case-ac-language-parity` **167/167 PASS**（52.9 s 墙钟，单行 93–4813 ms）。零回归：
    `case-ac-native`/`case-ac-mn`/`auto-test-case`（165 例）PASS；`case-av-language-parity`
    620 PASS + 3 条基面既有红（D-1148-01、D-1129-04×2）。执行探针（445 条单文件正例）：
    159 exit 对齐、4 条 native trap(70)≠声明 42（记 `D-1163-02`）、281 条后端缺口按码分类
    为 T-03 输入（`mn.backend.lowering` 76、`mn.unsupported.type` 73、`result` 27、`invoke` 15、
    `instruction` 7、`admit.*` 5，其余为无快照前端拒绝）。
- [ ] T-03 组合族（记录/枚举/泛型/所有权/错误/生成器）
  - owner_stage: work。依赖 T-02。按矩阵逐族接线与验收，未覆盖族以 `mn.unsupported.backend/<code>` 具名保留。AC-02、AC-03、V-03。
- [ ] T-04 CT/属性/任务族判定与边界
  - owner_stage: work。依赖 T-03。判定 `ace-source-cte`/调度族是否在本计划接线；能接则转 PASS，不能则具名并交 1068（`D-1144-01` 族清单）。AC-03。
- [ ] T-05 汇总并复验
  - owner_stage: work。依赖 T-02～04。冻结逐行结果、族表、命令与条件，跑 V-04，准备 SD-01～03。AC-01～03。
- [ ] T-06 独立复审
  - owner_stage: review。依赖 T-05。复核断言、真实 PE、未覆盖族清单、AV/Gen1 邻接车道。AC-04。
- [ ] T-07 合入并交 1068
  - owner_stage: merge。依赖 T-06。执行冻结门，登记正式结果与族表，归档并清理。AC-05。

## 9. 复审记录

- 2026-11-29，`stage: new | plan_id: PLAN-1163 | plan_revision: 1 | outcome: pass | next: work/T-01`。
  依据 Design 64（已注册 `docs/design/00-intro.md`）与 PLAN-1144 冻结实测（625 行 = 21 PASS +
  604 具名）。工作面 492 行（C1 443/C2 36/C3 8/C4 5），`F*/N*` 93 行归 PLAN-1164。代码接缝已
  逐点核对（前端/lowering/单元构建/依赖可达），唯一未测项是语言 MIR 的指令覆盖面，交 T-01
  以有界调查交付决策矩阵。T-01～T-07、AC-01～AC-05 待实施与复验。

- 2026-11-29，T-01 覆盖矩阵（`stage: work | plan_revision: 1 | outcome: pass | next: work/T-02`）。
  探针与原始矩阵在 `D:/autostack/plan-artifacts/plan-1163/probe/`（merge 时折叠删除）。矩阵四类
  stop 互斥且总数守恒 623（frontend 203 / verify 5 / panic 1 / none 414）。**新发现的真实缺陷**：
  `av.parity.1089.close-finally-once` 在共享前端 `core/src/source/agg_lower.rs:1463` 触发
  `attempt to add with overflow`（panic，非诊断），已登记 `D-1163-01`；这是 AV 车道同源路径的
  潜在崩溃，需在 T-03 之前单独修（前端契约要求诊断而非 panic）。另：`ac/mir-native-scalar-v1`
  的 `.at` 断言使 `N1` 21 行不可用（1144 已判不适用），本计划不再处理。

- 2026-11-29，T-02 首族接通（`stage: work | plan_revision: 1 | outcome: pass | next: work/T-03`）。
  语言臂 + 新食谱 + 父侧接线全部落地并实测；直接 AC 从 21 行扩到 167 行（159 行走语言车道真跑
  真实 PE，8 行仍是标量车道既有正/负例）。原始证据在 `D:/autostack/plan-artifacts/plan-1163/`
  （矩阵、执行探针、准备/门禁日志；merge 时折叠删除）。**T-03 的输入**：281 条后端缺口按码分
  类（见 T-02 结果末段），4 条 trap 语义分歧（`D-1163-02`），另有 project/auto-script/CTE 三域
  未在本车道探（归 T-03/T-04 与 PLAN-1164）。

## 10. 待澄清事项

- T-01 若矩阵显示语言 lowering 的 MIR 需要新的 `MirInstr` 形状（而非常量/运行期接线），按
  Design 64 §5 的加法纪律处置；若确需改 ISA，先回 §10 记具体提案并由用户裁定，不在本计划
  内改指令形状。
- CT（`#{…}`/`#if`）是否在首批接入取决于 T-01 的依赖判定（`ace-source-cte` + store）；默认
  不在首批，16_comptime 族保具名缺口。