---
plan_id: PLAN-1163
status: reviewed
feature_name: ACE 语言源直达原生 PE（CST 语言前端 → 共享 Typed MIR → ace-native）
author: [Codex]
created_at: 2026-11-29
updated_at: 2026-11-30
plan_revision: 1
current_step: 7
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
- [x] T-03 组合族（记录/枚举/泛型/所有权/错误/生成器）
  - owner_stage: work。依赖 T-02。按矩阵逐族接线与验收，未覆盖族以 `mn.unsupported.backend/<code>` 具名保留。AC-02、AC-03、V-03。
  - 结果（2026-11-30，专树 `D:/autostack/.wt/lang-1163/auto-lang`）：按族接线落地，直接 AC 视图由
    167 行扩到 **264 PASS**（`case-ac-language-parity` PASS，264 ac-direct PASS + 359 SKIP）。
    445 条单文件正例探针：**260 条真实 PE exit 与 oracle 一致**（+101 相对 T-02），180 条具名
    诊断、5 条 trap 语义分歧（`D-1163-02`，其中 `1089.cancel-during-suspension` 为 T-03 新出现：
    分配器路径进入 native trap 70 而 oracle 42）、0 探针崩溃。**`D-1163-01` 已修**：共享前端
    `agg_lower.rs` 的恢复哨兵（`usize::MAX` 局部引用）在表达式偏移遍历中溢出 panic，现按语句
    遍历同规则跳过，`1089.close-finally-once` 回到 `bind/source.nested-fn-no-capture` 诊断。
    接线内容（均只对 Language 车道生效，AV/Gen1/标量/数字车道行为不变）：
    1) `Unit` 值/结果：generic 车道 `LowerMode::Language` + 零表示 token、`fn-sig` Unit→无返回、
      collections/closures 车道 Unit 描述符与准入、Unit 入口（script `fn main()`）由包装层调用后
      退出 0；
    2) console/1 `print`：collections/closures 车道改为 `collections-runtime` 新增的
      `mn_coll_console_{text,i32,bool,char}` 帮助函数（十进制/true-false/UTF-8/原文 + 单 LF，
      stdout/stderr 分派）；generic 车道由 `Language` 模式复用既有 console/1 内联格式化 +
      `mn_console_write` shim（链接时注入 console shim 对象），`PlatformCall` 注入 platform shim；
    3) 动态/对象值面：语言模块的 `Dyn`/`Nil`/`Object` 槽与 object opcode 路由到 collections 车道，
      Nil-only 模块补 `av.language-values/1` 能力；
    4) script `Dyn` 尾值入口：collections 包装层以 `mn_coll_dyn_take` + i32 描述符解箱，
      i32 载荷即进程 exit（拒绝保持 70），解箱后 drop 两格保持 live 审计为 0；
    5) 借用记录实参走 view 地址（generic call ABI 修正）；
    6) closures 逐函数单元：Intrinsic def 按 host 表声明（console/platform/config/json/shell）而非
      整模块拒绝，单元携带 checked 模块能力（console/1、text.scan），签名域接受 Unit；
    7) 单元指纹按 profile 分派（closures = ABC wire），入口 meta 与 ephemeral collections manifest
      一致（console 声明不再 panic）；
    8) `D-1163-02` 的 4 条既有 + 1 条新 trap 分歧仍具名保留（AV 运行时语义非本车道承诺）。
    **族表（probed 445 条；转 PASS / 保留）**：01_controls 10/0、02_basics 9/0、03_numbers 5/4、
    04_text 4/0、05_calls 16/0、06_functions 10/1、07_collections 10/8、08_types 33/3、
    09_patterns 12/0、10_dynamic 23/6、11_modules 0/8、12_ownership 31/10、13_errors 6/9、
    14_generators 13/11、15_generics 65/14、16_comptime 5/6、17_async 0/34、18_metadata 5/4、
    19_ffi 0/3、20_script 1/54、21_composition 0/3、22_domain 1/0、23_stdlib 1/7。
    保留族主码：17_async/sched-lane 31（调度车道，T-04 判定）、closures List/Variant 17、
    `mn.invoke` 错误展开 17、frontend 78、`mn.backend.lowering` 其余（function-kind/list-get-owned/
    FieldMove/text.scan/object slot）。原始证据在 `D:/autostack/plan-artifacts/plan-1163/`。
- [x] T-04 CT/属性/任务族判定与边界
  - owner_stage: work。依赖 T-03。判定 `ace-source-cte`/调度族是否在本计划接线；能接则转 PASS，不能则具名并交 1068（`D-1144-01` 族清单）。AC-03。
  - 结果（2026-11-30）：**判定不接线**，两族具名保留并交 PLAN-1068 族清单（`D-1144-01`）：
    1) CT/属性：`16_comptime` 11 条探针中 5 条经语言前端正常（无 `#` 的邻接行，已转 PASS），
       6 条在 frontend 面被拒（`#{}`/`#if` 的 CTE 车道未接入原生 worker；`ace-source-cte`
       是独立发射面）。接线需要 CTE 引擎 + store 的独立车道，超出本计划“接线与族覆盖”范围。
    2) 调度/任务：`17_async` 34 条 + `18_metadata` 4 条 + `23_stdlib` 3 条在 `__sched_*`
       intrinsic/`Sched*` 指令面命中具名拒绝（`lower.intrinsic` "belongs to the scheduler
       lane" / `native.sched-unsupported` / `collections native instruction SchedStopping`）。
       调度车道是独立臂（PLAN-1067：`Arm::Sched` + `sched_native_build` + `SchedCtx` 单元构建），
       语言 lowering 的调度单元 `.is_task`/任务序言与调度车道的前端门不一致；接线需要新的
       调度单元构建契约，不在本计划内做（避免半接线静默丢语义）。
- [x] T-05 汇总并复验
  - owner_stage: work。依赖 T-02～04。冻结逐行结果、族表、命令与条件，跑 V-04，准备 SD-01～03。AC-01～03。
  - 结果（2026-11-30）：逐行结果、族表与命令冻结于 T-03 结果段与规范
    [auto-ac/language-native-lane.md](../specs/auto-ac/language-native-lane.md) §4；SD-01（新规范）、
    SD-02（`auto-ac/project.md` 直接 AC 入口改为“语言 lane 优先、标量 lane 保留”）、SD-03
    （[`ace-migration/m2-denominator.md`](../specs/ace-migration/m2-denominator.md) `delta-2026-11-30` 族级覆盖表）已起草于专树。
    **V-04 冻结门（最终代码：master `0ac3eabe25`，含 PLAN-1097 P-03；语言语料 + `D-1163-01`
    修复 + 版本钉扎后，2026-11-30）**：
    - `case-ac-language-parity` **PASS**：264 ac-direct PASS / 359 SKIP（master `run-amncet_g`；
      私有专树复跑同数，`run-3cy7onk1` 同刻语料）。
    - `case-ac-mn` / `case-ac-native` / `case-ac-cte` / `auto-test-case` **PASS**（专树私有 prepared
      批次 `wt-*`；`case-ac-native` 含 3 条设计内 red-control）。
    - `case-av-language-parity`（消费方）**620 PASS + 3 条基面既有红**：1 FAIL
      `legacy.cookbook.asynchronous.002_timeout` + 2 ERROR（`py.slicing.1127.numpy-torch`、
      `py.float-args.1129.torch-lr-computed`，AV infra failure）——与 T-02 记录的 3 条基面红
      （D-1148-01、D-1129-04×2）同集，**AV 车道零回归**（专树 `run-3cy7onk1`，master HEAD 同码）。
    - `ace-lowering` 9/9 PASS；`ace-core`（含 `agg_lower` 修复与新增回归单测）1198/1200，2 条
      packages 既有红；`ace-native` 保持 sched_m2_1067/platform-shim 与 console 审计同集既有红
      （stash 基线复跑同红）。
    - 版本钉扎（合流后暴露、本计划修复）：`MIR_LOWERING_VERSION=6` /
      `AUTO_LANGUAGE_MIR_LOWERING_VERSION=10`，`auto-lang-core` 三处 pinned 期望同步；
      `closures_fn_912` 版本断言改为比较常量。
    - 并发主检出的 prepared 目录会被其他会话清理（AV 首轮出现 `AC_AV_CASE_WORKER` missing-file /
      `ExecutionWall` 环境失败）；最终 AV/AC 批次在私有专树（已 ff 到 master HEAD）复跑，见上。
    构建/格式：变更文件零新警告、无 debug 打印；`rustfmt --check` 在变更 hunk 上无新增 diff
    （仓库基面存在既有 fmt 漂移，T-06 记录范围）。
- [x] T-06 独立复审
  - owner_stage: review。依赖 T-05。复核断言、真实 PE、未覆盖族清单、AV/Gen1 邻接车道。AC-04。
  - 结果（2026-11-30，`stage: review | plan_revision: 1 | outcome: pass | next: merge/T-07`）：
    逐项复核见 §9 T-06 记录；AC-01～AC-04 全部有代码/实测证据；无可放行的遗漏项；具名延后
    （D-1163-02 五条 trap、`mn.invoke` 17、sched 33、closures List/Variant 21、frontend 78、
    float 打印 2）均有 owner 与关闭条件，未以 workaround 冒充 PASS。
- [x] T-07 合入并交 1068
  - owner_stage: merge。依赖 T-06。执行冻结门，登记正式结果与族表，归档并清理。AC-05。
  - 结果（2026-11-30）：分支 `plan-1163-dev`（含与 master 的合流）合入 master；规范 SD-01～03 落库、
    计划归档、材料目录与专树清理一并执行（收据见 §9 T-07 记录）。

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

- 2026-11-30，T-03 组合族接线（`stage: work | plan_revision: 1 | outcome: pass | next: work/T-04`）。
  按族接入 Unit 值面/结果、console/1 打印（collections/closures 走 runtime 帮助函数、generic 走
  console shim）、动态/对象值面路由与 Dyn 尾值入口、借用记录实参 ABI、closures 逐函数单元的
  Intrinsic host 声明 + 能力传递 + Unit 签名、profile 感知单元指纹；`D-1163-01` 修复并补两条
  `agg_lower` 回归单测。直接 AC 视图 167 → **264 PASS**；445 条单文件正例探针 **260 条真实 PE
  exit 对齐**（+101），180 条具名诊断、5 条 trap 分歧（`D-1163-02`）。保留行已按实测码写入语料
  skip 元数据（`D-1144-01` / `D-1163-02` / `PLAN-1164` 配方门）。族表与代码分布见 §8 T-03 结果与
  [language-native-lane.md](../specs/auto-ac/language-native-lane.md) §4。

- 2026-11-30，T-04 CT/调度族判定（`stage: work | plan_revision: 1 | outcome: pass | next: work/T-05`）。
  **不接线**：CTE 是独立发射面（6 条 `#` 行在 frontend `source.cte.unserved` 具名），调度车道是
  独立臂（34 条 async + 4 metadata + 3 stdlib 行具名 `sched-lane`）；两族交 `D-1144-01` 族清单 /
  PLAN-1068，避免半接线静默丢语义。

- 2026-11-30，T-05 汇总并复验（`stage: work | plan_revision: 1 | outcome: pass | next: review/T-06`）。
  SD-01～03 起草于专树；V-04 冻结门见 §8 T-05 结果（语言视图 PASS 264 / 359；ac-native/ac-mn/
  auto-test-case/ace-lowering PASS；AV 视图 620 PASS + 3 条基面既有红；ace-native 23 条与
  ace-source 2 条既有红经 stash 基线复跑归因于分支基面环境，与本计划改动无关）。


- 2026-11-30，T-06 独立复审（`stage: review | plan_revision: 1 | outcome: pass | next: merge/T-07`）。
  **清单审计（逐条对代码/实测，不信任勾选）**：
  - AC-01：语言 lane 入口 `driver.rs` 的 `Arm::Language` / `request_language` / `compile_language`
    与 recipe `ac/mir-native-language-v1`（`mn-worker.rs:1457/1671`、`contract.rs:3323`）在位；
    exit 面 = 260 条真实 PE exit 对齐（exec-t03i）；诊断面 = `source-v1` strict（`SourceProfile::Language`）
    + 语料 64 条负例按 stage/code PASS；Unit/Dyn 入口包装层分别 exit 0 / 解箱 i32。
  - AC-02：625 行视图 264 PASS（256 行语言 recipe + 8 条标量车道既有正/负例）；359 SKIP 中 187 行已写
    实测码（`D-1144-01`/`D-1163-02`/`PLAN-1164` 配方门），其余 172 行为未探域（packages/auto-script/
    CT/FFI/N1），保原 `D-1144-*` 族名与 owner；探针守恒 445=260+180+5。
  - AC-03：覆盖族（值/算术/控制流/调用/记录/枚举/泛型/所有权大部分）已转 PASS（族表见 §8 T-03）；
    未覆盖族清单与唯一 owner 已写入 `D-1144-01`（PARTIAL 注记）与规范 §4/§5；`D-1144-02` 8 行
    `issue=D-1144-C3` 实测 8/8 PASS（债关闭），`D-1144-03` 5 行中 2 行转 PASS（PARTIAL 注记）。
  - AC-04：AV 视图 620 PASS 与 T-02 同集 3 条基面红（零回归）；Gen1 视图未选（target 分离）；
    `ace-lowering` PASS；`ace-native`/`ace-source`/`ace-av` 的失败逐项 stash 基线或隔离重放归因。
  **遗漏/延后/workaround 扫描**：`D-1163-02`（5 条 trap 70≠42，AV 运行时语义）、`mn.invoke`
  错误展开 17 行、调度族 33 行（T-04 判定不接线）、closures List/Variant 21 行、frontend 78 行、
  float 打印 2 行——全部具名且不被计为 PASS；console 打印帮助函数绕过 console/1 逐调用字节预算
  （规范 §5 已声明不承诺预算等价，非静默丢失）；无新增 TODO/unimplemented/dbg 打印。
  **健康检查**：变更文件零新警告（`ace-native` 3 条警告属 av-core 既有）；变更 hunk `rustfmt`
  无新增 diff（基面文件存在既有漂移，未顺手重排）；新增 2 条 `agg_lower` 回归单测 PASS。
  **规范增量复核**：SD-01 新规范落点与链接可达；SD-02 project.md 现述“语言 lane 优先、标量
  lane 保留”；SD-03 m2 `delta-2026-11-30` 族级表 PASS/保留合计 260/185 = 445（探针守恒）。
  **结论**：pass；遗留为具名债务/边界（见 `KNOWN-DEBT-AND-RISKS.md` D-1144-01/-03、D-1163-02），
  无阻断项。

- 2026-11-30，T-07 合入/归档/清理（`stage: merge | plan_revision: 1 | outcome: pass | next: archived`）。
  **合入**：`plan-1163-dev` 先合入 master（`e2617cbee6`，冲突仅 emit.rs/lower.rs 与 PLAN-1165 `Stateful`
  车道的签名分支，保留两条分支），随后 master 前进到 `0ac3eabe25`（PLAN-1097 P-03 等）；规范
  SD-01～03 随分支落库。**最终冻结门（master 同码）**：`case-ac-language-parity` PASS 264/359；
  `case-ac-mn`/`case-ac-native`/`case-ac-cte`/`auto-test-case` PASS；`case-av-language-parity`
  620 PASS + 3 条基面既有红（零回归）；`ace-lowering` 9/9；`ace-core` 1198/1200（2 条既有
  packages 红，agg_lower 两条新回归单测通过）；`ace-native` 保持既有 sched/console 红集；
  `ace-av` 的 2 条 `kv_zip` ExecutionWall 隔离重放 4/4 PASS（负载环境归因）。共享主检出的
  prepared 目录被并发会话清理导致 AV 首轮 missing-file 环境失败，最终 AV/AC 批次在私有专树
  （ff 到 master HEAD）复跑。
  **证据折叠（原始目录已删除）**：
  - 输入身份：`probe/cases.json` sha256 `d00063ff…16c01c81`（623 行）；`probe/matrix.json`
    `53598630…369df917f`；`probe/exec-all.json` `b85925de…237f7d74`（T-02：159/281/4/1）；
    `exec-t03i.json` `61dc20ab…523d973c`（T-03 终轮：260/180/5/0）；`diag-final.json`
    `83ef2f75…4b807415`（180 行含 frontend causes）。
  - 探针命令：`python -I plan-artifacts/plan-1163/exec_probe.py probe/cases.json exec-t03i.json`
    （4 worker 并行、单例 ≤600 s）；`diag_probe.py probe/cases.json exec-t03i.json diag-final.json`；
    语料转换 `convert_rows.py`（101 行新转 PASS，4 条 auto-script 回退）；保留行命名
    `name_kept_rows.py`（187 行写入实测码）。
  - 门禁命令与结果：`cargo t case-ac-language-parity|case-ac-mn|case-ac-native|case-ac-cte|
    auto-test-case|case-av-language-parity|ace-lowering|ace-native|ace-source|ace-av`（逐组
    `Results:` JSON 已随目录删除；计数见上及 §8 T-05）；`cargo nextest -p ace-core --lib --tests
    --no-fail-fast` 1198/1200；`cargo nextest -p ace-native --lib --tests --no-fail-fast`
    sched/console 同集既有红。
  - 清理：`wt-guard.ps1` 对 `D:/autostack/.wt/lang-1163/auto-lang` 与 `auto-down` 均输出 clean；
    auto-lang worktree 与分支 `plan-1163-dev` 已删除；auto-down 兄弟 worktree 的注册项删除后
    残留目录（无 `.git`、guard clean）已删除；组目录 `D:/autostack/.wt/lang-1163` 已删除；
    `D:/autostack/plan-artifacts/plan-1163/`（55 文件，1.4 MB）在折叠本节后整目录删除；
    `.retention/policy.json` 登记为 `deleted-at-merge`，无持有项。

## 10. 待澄清事项

- T-01 若矩阵显示语言 lowering 的 MIR 需要新的 `MirInstr` 形状（而非常量/运行期接线），按
  Design 64 §5 的加法纪律处置；若确需改 ISA，先回 §10 记具体提案并由用户裁定，不在本计划
  内改指令形状。
- CT（`#{…}`/`#if`）是否在首批接入取决于 T-01 的依赖判定（`ace-source-cte` + store）；默认
  不在首批，16_comptime 族保具名缺口。