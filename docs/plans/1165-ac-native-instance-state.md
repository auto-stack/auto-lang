---
plan_id: PLAN-1165
status: reviewed
feature_name: AC 原生模块的实例状态（owned 状态根与首参入口）
author: [Codex]
created_at: 2026-11-29
updated_at: 2026-11-29
plan_revision: 12
current_step: 8
total_steps: 7
depends_on: [PLAN-1097]
supersedes_spec_components: [docs/specs/auto-ac/component-loadable-module.md]
new_spec_components: [docs/specs/auto-ac/native-instance-state.md]
touched_goals: [GOAL-002]
affects: [auto-ac, ace-migration, autoui]
---

# [PLAN-1165] AC 原生模块的实例状态（owned 状态根与首参入口）

## 0. 变更摘要

2026-11-29 立项。实施 [Design 65](../design/65-ac-native-instance-state.md)（L2，r4 独立评审 **approve**），
解决 D-1097-01：W1 全量 107 个输入里 **73 个**在 AC 模块构建期被 `acmod.state.unsupported-carrier`
拒（`str` 类型的 model 字段没有原生状态载体）。用户 r14 裁定：`str` 状态载体单独立项、先设计再定实施
计划；设计已批准，本计划按 Design 65 §8 的 B-1～B-5 分批实施，原型 P1–P6 与独立 oracle 见 §6。

本计划不改 AV／A2R 车道，不做 JIT，不改 MIR/ABC 指令集形状；`List`／`[]T`／可选字段、窗口 `Str` 载荷
产者、组件包导入（D-1097-03）不在本计划范围内。

## 1. 目标

一份 AC 模块产物在**同一进程内**服务多个实例，每实例一份宿主持有的状态根；`model` 字段（先 `str`，
record 按原页实际形状）在根内按实例持久化，业务可读、写、覆盖与释放，宿主经版本化入口读回；一实例
失败不影响另一实例、不结束 Iced 宿主。

成功的样子：

- 002 Counter 式最小程序在两块根上各自计数、互不串；`str` 字段可写、可覆盖、可移出，旧值恰好
  释放一次，根释放后全部归零、无泄漏、双释放为零。
- 有状态模块**不导入** `ExitProcess`；失败调用返回具名状态、根停在上一次提交、宿主继续渲染。
- 初始化失败能回收该实例的根并让宿主与其他实例继续运行。
- 1097 T-03 可消费本计划的状态能力，把 r13 的 73 个输入逐页推进。

## 2. 架构方案

```mermaid
flowchart TD
  SRC["组件源"] --> FE["共享前门 + 唯一 verify"]
  FE --> LOW["per-def lowering（MIR 不变）"]
  LOW --> ST["状态化车道<br/>每个函数机器 ABI 多一个前导 state"]
  ST --> CELL["cell = state + offset<br/>标量字 / owned Str 句柄"]
  ST --> RET["返回首位 status<br/>（value/ptr,len/out 随形状）"]
  HOST["宿主：AcGuestEngine 根模式"] --> ROOT["每实例一块根<br/>size/align 由模块导出"]
  ROOT --> ST
  HOST -->|"acmod.state.init/seed/release<br/>acmod.call.<n> / acmod.field.<n> / acmod.text.<n>"| ST
  ST -->|"失败：status + 回滚到上一提交"| HOST
```

要点（契约细节见 Design 65 §3–§5）：状态字只加在**机器 ABI**上，MIR 签名不动；`global_address` 由导入
数据符号改为 `state + offset`；`owned Str` 的读是借用视图、写是替换并释放旧值一次、移出交所有权、
根释放逐 cell 一次；入口级事务（快照＋运行时 epoch＋延迟释放队列，队列在根内且有容量上限）；整套
共享 trap 块改为"跑 exit sweep、写 status、从当前函数返回"，错误出口不结束宿主；状态化模块的导入
符号表禁止 `ExitProcess`／`mn_exit`，审计在状态化返回落地后启用。

## 3. 技术栈

`experimental/ace/crates/native`（`lower.rs` 的 `LowerMode`/`global_address`/trap 块、`emit.rs` 的
`cranelift_sig_of_for`/`emit_program_*`/`admit_*`、`acmod.rs`、`acmod_load.rs`、`acmod_thunk.rs`、新增
状态化车道与探针）、`experimental/ace/crates/text-runtime`（epoch API 与延迟释放队列）、
`experimental/ace/crates/av-core`（`ProgramSnapshot` 作语义对照与 oracle）、auto-ui
`crates/auto-ui-runtime`（`AcGuestEngine` 根模式）。实施在 `D:/autostack/.wt/lang-1165/auto-lang`，
分支 `plan-1165-dev`（auto-ui 侧同组 `auto-ui` 树，分支同名）；证据归
`D:/autostack/plan-artifacts/plan-1165/`。

## 4. 需求分析与背景调查

| 事实 | 依据 |
|---|---|
| 73/107 输入首错是状态载体；静态准入后 8 页可构建 | 1097 r13 逐页探测；`plan-artifacts/plan-1097/t01-probe2/results.tsv` |
| 字段形状普查：`str` 478、`int` 134、`bool` 113、`List` 20、`float` 18、`[]str` 13；独立 record 字段只有 023-realworld 的 `User`/`Article` 与 041-auto-edit 的 `list` | `plan-artifacts/plan-1097/survey_field_types.{py,out}` |
| AV 的 `ProgramSnapshot` 就是逐实例 cell 表：`GlobalGet` 复制/借用、`GlobalTake` 移出清空、`GlobalSet` 替换并释放旧值一次、失败 `with_global_transaction` 回滚 | `av-core/src/program_snapshot.rs` |
| 原生 Program 车道 cell 是模块导出数据、`global_address` 取导入符号；`admit_program_startup` 拒非标量载体与 `GlobalTake` | `native/src/lower.rs:3487-3512`；`native/src/emit.rs:551-628` |
| 退出面是一个共享 trap 块、至少四类可达；已交付模块实测导入 `KERNEL32!ExitProcess` | Design 65 §2／§5.1；`window-ac/mod/app.acmod.dll` 导入表 |
| 文本运行时是 `no_std`、状态在 `static mut`，无事务概念 | `text-runtime/src/lib.rs` |
| 当前无任何载体能给一份模块分配两块根 | Design 65 §6；`crates/native/src/bin` 与 `acmod_load` 的调用方 |

授权：用户 2026-11-29 裁定"取号建立计划；先完成新计划，再回 1097"；设计已按 r14 要求先出并过四轮
独立评审（r4 approve）。本计划不做并行面的 1097 工作。

假设：Design 65 §10 的 Q-65-01～06 在对应批次内按原型实测关闭（见 §10）。

## 5. 详细设计

契约以 [Design 65](../design/65-ac-native-instance-state.md) 为准，本节只列实施落点与批次边界。

### 状态根与入口

| 项 | 实施落点 |
|---|---|
| 新 `LowerMode::Stateful` + `admit_stateful_module` | `native/src/lower.rs`；准入四项见 Design 65 §3.3 |
| 机器 ABI 前导 state 与返回首位 status | `emit.rs::cranelift_sig_of_for` 加模式参数（参数与返回两侧）；消费者全列在 Design 65 §3.3 |
| `global_address` = `state + offset` | `lower.rs::global_address`；偏移由模块布局表给出 |
| 导出面 | `acmod.state.size/init/seed/release`、`acmod.call.<n>`（状态首参）、`acmod.field.<n>`（status out 指针）、`acmod.text.<n>`（thunk 加 state） |
| 回执 | `state { mode: "root", abi: "ac.state/1", size, align }`；`cells[]` 只留 `field_entry`；版本问题 Q-65-01 |

### owned 值与事务

| 项 | 实施落点 |
|---|---|
| `str` cell＝owned 句柄；读借用、写替换释放旧值一次、移出交所有权、根释放逐 cell 一次 | 状态化车道的 `GlobalGet/Set/Take` lowering；`text-runtime` 的 `ac_rt_own_*` |
| 事务：入口快照 + epoch + 延迟释放队列（根内，有容量与溢出规则） | 入口包装生成 + `text-runtime` 新增 `ac_rt_epoch_*` 与全局当前-epoch 指针（单线程串行前提写进 Spec） |
| 失败：回滚到上一提交、status 具名、宿主 `errors[]` | trap 块集合按返回形状拆开；每个错误返回路径跑 `emit_exit_sweep` |

### 规范增量

| delta_id | 动作 | 目标 | 变更前后 | 验收 |
|---|---|---|---|---|
| SD-1165-01 | new | `docs/specs/auto-ac/native-instance-state.md`：状态模式、根布局口径、入口帧、owned 语义、事务与错误出口、导入符号审计 | 无 → 有 | AC-01～AC-06 |
| SD-1165-02 | modify | `docs/specs/auto-ac/component-loadable-module.md`：`state.mode` 增 `root`，`state.mode: module` 保留为对照；回执增 `state` 块 | 只有 module 模式 → 两模式 | AC-01、AC-07 |
| SD-1165-03 | modify | `docs/specs/auto-ac/mir-native-scalar.md`：状态化车道的机器 ABI 轴与缓存身份 | 单车道 → 加状态化车道 | AC-01、AC-03 |

## 6. 测试设计

原型与 oracle 以 Design 65 §6 为准；本节的稳定 ID 绑定到 AC 与任务。

| 验证 | 真实输入与判据 |
|---|---|
| V-1165-ROOT（P1） | 002 式计数器（int 字段）在两块根上：`(2,1)` 互不串；`acmod.field` 逐字段读回；错模式／错帧／未解析导出在机器码前具名拒；`release` 之后宿主不得再用该根（Q-65-06，不设墓碑） |
| V-1165-STR（P2） | 001-helloworld（`theme_name`）：读、写、覆盖、移出；覆盖后旧值恰好释放一次；take-then-fail 回滚后句柄仍有效；空值／Unicode／内嵌 NUL；视图失效规则。判据：`ac_rt_summary` 的 `invalid_frees == 0`、`live_bytes` 回采样基线、逐 id `LIT`／`FREE` 成对 |
| V-1165-EXIT（P3） | 受控失败（分配失败或注入负状态）：先在探针宿主验状态化返回，再在进程内模块验；模块不导入 `ExitProcess`（符号级审计＋PE 导入表实读）；根停在上一次提交；宿主继续渲染；另一实例照常 |
| V-1165-INITFAIL（P4） | 第二实例 `init` 失败：该实例 `release` 后停用；第一实例不变；宿主存活；summary 回基线（进程级计数前后各采一次） |
| V-1165-RELEASE（P5） | 两实例 `release`：每个活值恰好释放一次；二次 `release` 幂等；重新 `init` 取新代 |
| V-1165-B2（P6） | 同批页面用每实例模块副本（`state.mode: module`）对照：闭包降级范围、隔离、错误恢复、卸载 |
| V-1165-HOST（P7，B-5） | `AcGuestEngine` 根模式：窗口里 002／001 原页真跑，状态与文本读回；`ace_node_desktop_ac` 既有 12 例不回归 |

固定组：`cargo t ace-native`（状态化车道、发射、链接、既有模块用例）；文本运行时若不在固定组，以
`ace-native` 的链接用例覆盖 epoch API；auto-ui 侧按 `ace_node_desktop_ac` 与既有入口逐条运行并记命令
与退出码。原型宿主为独立进程（B-1 交付），不依赖 Iced。

新增用例单例 ≤10s；每条新增用例必须有能区分"错误实现"的断言（例如"共享模块全局"会在两实例一致性
上判红；"漏释放"会在 `invalid_frees`／`live_bytes` 上判红）。

## 7. 验收标准

| AC | 阶段 | 通过条件 |
|---|---|---|
| AC-01 | work | 状态根与入口帧落地：两块根、`acmod.state.*`、`acmod.field` 读回、错帧/错模式/未解析导出具名拒；release 后宿主不得再用（V-1165-ROOT） |
| AC-02 | work | `str` 字段读写移出与借用规则、覆盖恰释放一次、take-then-fail 安全（V-1165-STR） |
| AC-03 | work | 状态化返回替代整块 trap 块出口；模块不导入 `ExitProcess`；失败回滚到上一提交；宿主存活；另一实例不受影响（V-1165-EXIT） |
| AC-04 | work | 初始化失败清理与幂等释放，无泄漏（V-1165-INITFAIL、V-1165-RELEASE） |
| AC-05 | work | record `User` 形按原页形状进根、根释放全覆盖；`Article` 形与嵌套字段写按 D-1165-02 具名延后（V-1165-RELEASE 扩面） |
| AC-06 | work | 宿主根模式接入：窗口里 002／001 原页真跑，既有 `ace_node_desktop_ac` 不回归（V-1165-HOST） |
| AC-07 | work | B2 对照记录与 ABI 冻结（回执版本、读回形状、事务深度）：Design 65 Q-65-01～03 关闭并写进 Spec |
| AC-REVIEW | review | 独立复核状态根/所有权/事务/退出面/缓存身份与负控真实性 |
| AC-LAND | merge | 变更落主、规范增量沉淀、向 1097 交状态能力收据与提交号 |

## 8. 执行步骤

在开工前用本会话的 TODO 工具登记下列任务 ID 与标题。

- [x] T-01 状态根与入口原型（B-1）
  - 依赖：Design 65 §3；`native` 状态化车道与探针宿主都是**新**路径。
  - 做：`LowerMode::Stateful`、`admit_stateful_module`、机器 ABI 前导 state、`global_address` 改 `state+offset`、`acmod.state.{size,init,seed,release}` 与 `acmod.field.<n>` 导出、回执 `state` 块；新建独立进程双根探针宿主（`ace-native` 的 example／bin）。
  - 验证：探针跑 002 式计数器两块根＝V-1165-ROOT；`cargo t ace-native`。
  - 验收：AC-01。
- [x] T-02 `str` 字段的存储与生命周期（B-2）
  - 依赖：T-01。
  - 做：状态化车道的 `GlobalGet/Set/Take` owned 语义；`text-runtime` 新增 `ac_rt_epoch_begin/commit/rollback`＋全局当前-epoch 指针＋延迟释放队列（根内，容量与溢出）；借用视图失效规则。
  - 验证：V-1165-STR（含 take-then-fail 与视图后写同一 cell 的负控）。
  - 验收：AC-02。
- [x] T-03 状态化错误出口与事务（B-3）
  - 依赖：T-02。
  - 做：整块 trap 块集合按返回形状拆开、每个错误返回路径跑 exit sweep、入口快照/回滚、状态化模块导入符号审计（审计在返回落地后启用）。
  - 验证：V-1165-EXIT、V-1165-INITFAIL；PE 导入表实读无 `ExitProcess`。
  - 验收：AC-03、AC-04。
- [x] T-04 record 与根释放全覆盖（B-4）
  - 依赖：T-03。
  - 做：`User`/`Article` 形状进根（copy/drop 沿既有 field 级语义）；根释放遍历全覆盖。
  - 验证：V-1165-RELEASE 扩面；按原页（023-realworld）构建探测。
  - 验收：AC-05。
- [x] T-05 宿主根模式接入与原页复验（B-5）
  - 依赖：T-04；auto-ui 侧同组 worktree。
  - 做：`AcGuestEngine` 根模式（分配根、读回入口、关闭释放、事务失败转 `errors[]`）；002／001 原页真窗。
  - 验证：V-1165-HOST；`ace_node_desktop_ac` 12 例不回归；两实例对照。
  - 验收：AC-06。
- [x] T-06 B2 对照与 ABI 冻结（work）
  - 依赖：T-05。
  - 做：P6 对照记录；关闭 Q-65-01～03 并写进 Spec；SD-1165-01/02/03 定稿。
  - 验证：回执版本/读回形状/事务深度三项在 Spec 中可追溯；`cargo t ace-native` 与 auto-ui 侧用例齐绿。
  - 验收：AC-07。
- [x] T-07 独立复审（review）
  - 依赖：T-06。逐条核 AC-01～07 与负控真实性；记录 findings。
- [x] T-08 合入与交接（merge）
  - 依赖：T-07 pass。落主两仓、沉淀规范、向 1097 交状态能力收据与提交号。

## 9. 复审记录

2026-11-29 stage: new | plan_id: PLAN-1165 | plan_revision: r1 | outcome: pass（Design 65 r4 已批准，任务与 AC 对齐 §8 分批） | next: work（T-01） | 本轮只立计划，未实现、未建树、未运行。

2026-11-30 stage: merge | plan_id: PLAN-1165 | plan_revision: r12 | outcome: **merged**（auto-lang `7b2928130`、auto-ui `e35e5eaf`；post-merge 固定组与基线一致；worktree 已清；规范已沉淀） | next: archived; 回 1097（W2 余下页面）

2026-11-30 stage: review | plan_id: PLAN-1165 | plan_revision: r11 | outcome: review round 3 **approve**（F1 越界写修复＋canary；F2/F3/F4/F6 闭合；F5/m4/m5/m6 具名债务） | next: merge（T-08）

2026-11-30 stage: review | plan_id: PLAN-1165 | plan_revision: r10 | outcome: review round 1 request-changes → 15/16 已处置（#7 受控接受） | next: review round 2

2026-11-30 stage: work | plan_id: PLAN-1165 | plan_revision: r9 | outcome: T-06 pass（B2 对照＋ABI 冻结，规范 `docs/specs/auto-ac/native-instance-state.md`；Q-65-01～06 全关） | next: review（T-07）

2026-11-30 stage: work | plan_id: PLAN-1165 | plan_revision: r8 | outcome: T-05（B-5）pass（V-1165-HOST，auto-ui `5ea21c40`，12/12；真窗帧为本环境排除） | next: work（T-06 ABI 冻结/B2 对照）

2026-11-30 stage: work | plan_id: PLAN-1165 | plan_revision: r7 | outcome: T-04（B-4）pass（V-1165-RELEASE 扩面，提交 `a8be4f8b7`；User 形 record cell、释放全覆盖；嵌套字段写/Article 形列为具名边界） | next: work（T-05 宿主根模式）

2026-11-30 stage: work | plan_id: PLAN-1165 | plan_revision: r4 | outcome: T-03（B-3）pass（V-1165-EXIT，提交 `68d54cea7`；`GlobalTake` 端到端负控随包面）；T-04（B-4）part 1 提交 `aeb60039f`，阻断于 cell 物化 | next: work（T-04 part 2 → T-05）

2026-11-29 stage: work | plan_id: PLAN-1165 | plan_revision: r3 | outcome: T-02（B-2）pass（V-1165-STR，提交 `f620a544b`；take-then-fail 负控具名 carry 到 T-03） | next: work（T-03） | outcome: T-01（B-1）pass（V-1165-ROOT，commit `ae6a9aada`） | next: work（T-02） | 固定组 23 红全为既有基线债（D-1129-06/D-1142-05），master 零 WIP 正交复跑同错。

## 10. 待澄清事项

- Q-65-01～06 原样承接 Design 65 §10，分别由 T-01／T-02／T-03／T-04／T-06 按原型实测关闭；关闭时
  更新 Design 65 与 Spec。
- 单线程串行派发（当前-epoch 全局指针的前提）要写进 SD-1165-01；若将来宿主改为多线程派发，需要
  重新设计 epoch 绑定。

## 11. 验证记录（逐步登记）

### T-01 / V-1165-ROOT（2026-11-29）

产物：`D:/autostack/.wt/lang-1165/auto-lang`（分支 `plan-1165-dev`，提交 `ae6a9aada`）。

- 双根探针：`ACE_TEXT_RUNTIME_LIB=<text-runtime lib> experimental/ace/target/debug/examples/acmod_state_probe.exe
  <ace-node-counter app.at> D:/autostack/plan-artifacts/plan-1165/probe`，退出码 0，输出：
  `root: size=8 align=8`、`two roots: a=2 b=1`、`capacity: status=-30`、`released: value=0`、
  `refusals: wrong-mode/wrong-frame/unresolved-export named`、`PROBE PASS`。
  覆盖：`acmod.state.size.v1` 与回执 `state.size` 一致；每个入口 `params[0] == "i64"`；两块 8 对齐零初始化根
  各自计数 2:1 互不串；短缓冲是具名容量状态 `-30` 而非静默截断；二次 `release` 幂等且 cell 归零。
- 机器码前的具名拒（探针内三条负控，全部在 `LoadedModule` 之前/装载期拒绝）：`state_mode: "module"`
  配根模式 cell → `receipt cells[].symbol is missing`；`entries[0].params` 不以 `i64` 起头 →
  `does not lead with the state word in root mode`（本轮新增的装载器校验）；`state.release_entry` 指向
  不存在的导出 → `module does not export 1 receipt symbol(s)`。
- 固定组：`cargo t ace-native` → 348 用例：325 passed / 23 failed / 19 skipped（56.4 s）。
  23 条失败逐条属既有基线债、非本计划改动：22 条 `sched_m2_1067`（`D-1129-06`，默认工具档
  `ac_sched_runtime.lib` 引用 `mn_pio_state_address` 等未解析）＋1 条
  `console_out_native_1041::out01_…`（`D-1142-05`，基线 `a5eb5836f` 即红的 ANSI/W 导入闭集）。
  基线对照：在零 WIP 的 master 检出上直接 nextest 复跑
  `scheduler_zero_capacity_is_a_named_error`，报同一链接错误（`mn_pio_state_address` / `mn_pio_local_alloc_slot`），
  确认失败集合与本计划无关。
- 格式：本轮触及文件 `rustfmt --check` 干净（`emit.rs` 的 `mod coff_buffer` 递归风险改为手改单行，
  未批量重排既有文件）。

与计划文本的差异（T-01 记录，B-2 落地时并回）：状态支持导出本轮为 `acmod.state.size.v1` 与
`acmod.state.release.v1`——`init`/`seed` 用的是组件自身入口（它们已收到根），不另设
`acmod.state.init/seed` 别名；原型根的布局只有 cell 表（`8 × globals`，下限 8），快照与 epoch 区在
B-2 扩入 `size`。

### T-02 / V-1165-STR（2026-11-29）

产物：`D:/autostack/.wt/lang-1165/auto-lang` 提交 `f620a544b`（承接 T-01 `ae6a9aada`）。

- 根布局（模块所有）：头 64B（magic/queue/cells/desc 字段，`text-runtime/src/epoch.rs` 读）→ cell 表
  （标量 8B、`str` 16B 的 owned 对）→ 快照 → 延迟释放队列（容量按全模块 `GlobalSet`/`GlobalTake` 站点数＋
  owned 槽位数的最坏单调用上界，下限 16）→ `str` cell 偏移表。`size`/`align` 是回执唯一发布的布局信息。
- 事务：每个非文本入口改为 `acmod.call.<n>.v1 (state, 载荷…) -> i32` 包装（`init` 先写头，全部入口
  `ac_rt_epoch_begin` → 体 → `commit`；`commit` 中毒时 `rollback` 并返回 `-31`）。epoch 下的释放只入队：
  `ac_rt_own_free` 延迟到调用边界；`rollback` 恢复快照后按 ledger 扫掉本 epoch 内不再被 cell 引用的分配。
- `str` 语义：读 `StrView` 借视图、读 `Str` 克隆（本轮修掉的双释放：owned 读槽在出口 sweep 时会释放
  共享指针）；写先克隆后替换，旧值恰好释放一次；`GlobalTake` 移出并清 cell（其释放随 rollback 扫）。
- V-1165-STR 探针（合成源 `D:/autostack/plan-artifacts/plan-1165/str-probe.at`，002 式 node 形状）：
  `acmod_str_probe` 退出 0，输出 `initial: both roots read "Auto"`、`capacity: short read is -len`（`-4`，
  status 0）、`overwrite: a="Solarized"(twice), b="Auto"`（两实例互不串）、`empty: a reads ""`、
  `released: both roots zeroed, release idempotent`、`PROBE PASS`。
  ledger：`LIT`/`CLONE` 13 个 id 与 `FREE` 13 个 id **一一配对**（无未释放、无重复释放），
  `FREE-INVALID` 计数 **0**；初始化基线在本探针进程内为空（首条分配即 id=1），释放后无存活。
- B-1 探针同时复跑（回执新增 `state.open_entry`、入口符号改包装名后仍绿）：`two roots: a=2 b=1`、
  `capacity: status=-30`、`refusals: wrong-mode/wrong-frame/unresolved-export named`、`PROBE PASS`。
- 固定组：`cargo t ace-native` → 348 用例 325 passed / 23 failed / 19 skipped，失败集合与 T-01 基线
  **逐名相同**（22 `sched_m2_1067`＝D-1129-06，1 `console_out_native_1041`＝D-1142-05）；
  `cargo t ace-runtime` → PASS。
- 根车道现在**恒链接文本运行时**（入口包装的 epoch API 与 release 的 `ac_rt_own_free` 都在其中）——已写入
  回执构建路径注释；`str` cell 宽度 16 进回执，装载器接受 4/8/16 并要求根模式入口 `params[0]=="i64"`。

carry：`take-then-fail` 负控不在本轮落地——`GlobalTake` 唯一产者是包访问器
（`lowering/src/hir_adapter.rs:6202`，需包导入面），且"入口以失败状态结束"的通道本身就是 B-3 的
状态化返回；本轮的 `rollback` 只由 `commit` 中毒触发。T-03 落地状态化返回时用同一 epoch 机制补
`take-then-fail`（0 双释放证据）。AC-02 的其余各项已由上面的探针覆盖。

## 12. T-03 预备记录（B-3，下一步开工点）

T-02 收尾时已定位本轮需要的全部改动面（行号为 `f620a544b` 基面），B-3 按下列顺序做：

1. **机器 ABI 加状态**：`emit.rs::cranelift_sig_of_stateful` 在 returns 首位插 `I32` status（参数侧不变），
   初始器随之变 `(state) -> (status, value)`（Design 65 §3.3②）。
2. **返回点**：`lower.rs` 的 `Terminator::Return`（约 :4515–4550）在任何返回形状前补 `iconst 0`；文本叶
   `(ptr,len)` 变 `(0, ptr, len)`。**trap 块**（:556 起现在的 `ExitProcess(70)`）改为具名状态返回：
   `${-(1000+reason)}` ＋按签名补零；`LangFail`（:4556）同样返 `-1001`（复审 R2-F2 后改为 `-2000`），两者前都跑 `emit_exit_sweep`。
   这是"模块不导入 `ExitProcess`"的结构保证——不是白名单审计兜底。
3. **调用点**：`lower.rs` 调用发射（:2790 起）读 `inst_results[0]` 为 status，负则先 sweep 再跳本函数
   失败块（返回该 status 与零结果）；非负则从 `inst_results[1..]` 取原结果。
4. **入口包装**（`acmod_state.rs::emit_entry_wrapper_coff`）恢复被 B-2 注掉的 status 检查：负 → `rollback`
   ＋返回该值；`commit` 中毒 `-31` 同路。文本 thunk（`acmod_thunk.rs`）把叶的负 status 折进
   `i32::MIN + |status|`（Design 65 §3.2 的 thunk 帧）。
5. **导入审计**（`emit.rs::admit_stateful_module`）：拒绝 `ExitProcess`／`mn_exit`／`mn_coll_abort`
   进入根车道产物；PE 导入表实读作证据（探针侧读导出表已有 `acmod_load` 的 PE 解析器可复用）。
6. **失败载体**（V-1165-EXIT / INITFAIL）：宿主无法调用模块内 `ac_rt_fail_nth_alloc`（运行时静态链进
   DLL，探针进程里是另一份 ledger），因此受控失败用**语言级运行期错误**（如处理体内除零 trap → 具名状态）
   作探针源，而不是分配注入；`take-then-fail` 的 `GlobalTake` 产者仍需包访问器（
   `lowering/src/hir_adapter.rs:6202`），与 B-3 同轮用 MIR 级用例补。

T-03 完成后 T-02 遗留的 AC-02 `take-then-fail` 项才算闭合。

### T-03 / V-1165-EXIT（2026-11-30）

产物：提交 `68d54cea7`（承接 `f620a544b`）。

- **内部 ABI**：`emit.rs::cranelift_sig_of_stateful` 的 returns 首位加 `I32` status（MIR 签名不变）；
  **例外是文本叶**——三个寄存器返回超出 Win x64 的 fastcall 上限，且 Design 65 §3.2 已定"文本叶的内部
  status 折进 `i32::MIN+code`"，故 `stateful_carries_status` 对 `Str` 结果返回 false，失败走既有负长度通道。
- **出口**：`lower.rs` 新增 `status_fail` 块与 `STATUS_TRAP_BASE(-1000)`/`STATUS_LANG_FAIL(-1001)`（本段为 T-03 时值；R2-F2 后 `STATUS_LANG_FAIL` 改为 `-2000`）；
  `branch_to_trap_on` 与 `LangFail` 在状态化车道改跳该块（先 `emit_exit_sweep`），按签名补零返回
  `(status, 0…)`；`ExitProcess(70)` 的 trap 块不再被状态化函数引用。调用点经 `emit_checked_call`
  读首位 status，负则 sweep 后转失败块传播。
- **入口包装**恢复 status 检查（负→`rollback`→返回）；`commit` 中毒 `-31` 同路。
- **导入审计**：`acmod_load::FORBIDDEN_IMPORTS = ["ExitProcess","mn_exit","mn_coll_abort"]`，`verify` 对
  **根模式**回执做符号级拒绝（`acmod.module.forbidden-import`）；模块模式保留既有进程退出契约
  （范围由 `state_mode` 决定，模块模式 11 条既有用例因此不回归）。构建路径本身经 `verify` 自检。
- V-1165-EXIT 探针（`D:/autostack/plan-artifacts/plan-1165/exit-probe.at`，`count/zero/name` 三字段）：
  退出 0，输出 `imports : [GetEnvironmentVariableA, GetProcessHeap, GetStdHandle, HeapAlloc, HeapFree, WriteFile]`
  （**PE 导入表实读，无 `ExitProcess`**）、`setup a=2 b=0`、`owned a.name="Solarized"`、
  `failed status=-1000`、`rollback a still 2`、`owned a.name still "Solarized"（旧值恢复、新克隆释放）`、
  `alive a=3 b=1`、`PROBE PASS`；ledger 17 个分配 id ↔ 17 个 FREE、无重复、`FREE-INVALID=0`。
- 固定组：`cargo t ace-native` 348 例 325 过 / 23 红（与基线逐名相同）、`cargo t ace-runtime` PASS。

**take-then-fail 的具名边界**：`GlobalTake` 的 lowering 已实现并通过准入（只许 `str`/record cell），但其
唯一产者是包访问器的 `.move()`（`lowering/src/hir_adapter.rs:6202`，需包导入面，D-1097-03 范围）。
本轮用"失败调用先覆盖 owned cell 再 trap"证明了同一回滚规则（快照恢复＋按 ledger 扫掉未被恢复 cell
引用的本 epoch 分配），旧值恢复、新值恰好释放一次；`GlobalTake` 本身的端到端负控随包导入面落地。

### T-04（B-4）进行中：已落地部分与当前阻断（2026-11-30）

产物：提交 `aeb60039f`（未完成的批次，probe 尚未转绿）。

已落地：
- `acmod_state` 根布局支持 record cell（size/align 来自 `layout::record_layout`，`str_offsets` 由
  `str_field_paths` 解析成根内绝对偏移）；`release` 与 `acmod.field.<n>` 覆盖 record（字节镜像读回，
  容量不足 `-size`）；装载器 `cells[].width` 放宽为 4..=4096 的 4 的倍数。
- lowering：`GlobalGet/Set/Take` 的 record 分支（读到 `RecordView` 为别名、到 `Record` 走
  `clone_record_to_addr`：先释放目的旧叶、拷贝字节、再逐叶克隆；take 为字节搬移＋cell 叶清零）。
- 前门：`compile_component_event_program_root` 经 thread-local 旗标让**根车道**的 model 字段接受已声明
  record 类型（事件车道与场景车道两处 gate 同步）；模块模式/AV 切片行为不变。

**当前阻断（r5，提交 `4c0399a0e` 后前移）**：cell 物化已补（`event_cell_type` 接受已声明 record →
`TypeRef::Record`；`cell_placeholder` 用模型初值；seed 跳过 record 字段），v-d 形源已通过前门与 gate，
record 字段 `str`→`StrOwned` 的归一已在 `out_items` 投影处补上（`4c0399a0e` 之后一笔），但探针仍未
转绿，剩下两处并列阻断：① 带 `on` 的源在 **AGE 视图投影**就报 `source.age.structure: expected spacer at
the declared bare-tag slot`（handler 体里的 `.user.name` 嵌套写形不被视图/处理器语法接受）；② 无 handler
的源会退到**场景车道**，那里还有未补的 `field_type(f).expect("field gate passed")` 物化点（
`age_component.rs` 场景版，需与事件版同改）。下一步：先补场景车道的 record 物化并改探针源为
**整 record 赋值**（`.user = Profile { ... }`）或改用 `seed` 覆盖，绕开嵌套字段写；若整赋值仍被投影拒，
则在 AGE 处理器重写里把 `rec.field = v` 归一为 `cell_set` 的 record 更新。

（以下为 r4 时的记录，保留作历史）**前一阻断**：通过 gate 后在 cell 物化处 panic——`event_cell_type(f)` 只认
builtin/`List`，record 字段还需要：① `TypeRef` 的具名类型注解（`type Profile` → cell 类型）；
② `cell_placeholder` 的 record 零值占位（或直接用模型初值表达式）；③ 后续 `init` 写入与
`observed` 观测字段选择（int 叶 `years` 已满足观测通道）。补完这三处后跑 `acmod_record_probe`
（`D:/autostack/plan-artifacts/plan-1165/record-probe.at`，User 形 `name str` + `years int`）并按
V-1165-RELEASE 扩面记录 ledger 配对。

### T-04 / V-1165-RELEASE（扩面）（2026-11-30）

产物：提交 `aeb60039f`＋`4c0399a0e`＋`8288c08d8`＋`a8be4f8b7`。

- 根布局：record cell 的 size/align 走 `layout::record_layout`（owned record 的 `Str` 字段是
  **12 字节**（ptr i64 + len i32，align 8），标量按其宽度 `next_multiple_of`），`str_offsets` 由
  `str_field_paths` 解析成根内绝对偏移；`release` 遍历所有 owned 叶（str cell 的 pair 指针＋record
  每个 str 叶）；`acmod.field` 对 record 返回字节镜像（容量不足 `-size`）。
- lowering：`GlobalGet` 到 `RecordView` 为别名、到 `Record` 走 `clone_record_to_addr`（释放目的旧叶→
  拷贝字节→逐叶克隆）；`GlobalSet` 同律；`GlobalTake` 搬移＋cell 叶清零。准入接受 `Record` cell。
- 前门：根车道（thread-local 旗标）接受已声明 record 作为 model 字段，两处 gate 同步；cell 物化用
  `TypeRef::Record`＋模型初值占位，seed 跳过 record 字段；record 的 `str` 叶在 `out_items` 投影处归一为
  `StrOwned`（否则 MIR `verify.field-borrow` 拒）。
- V-1165-RELEASE 扩面探针（`D:/autostack/plan-artifacts/plan-1165/record-probe.at`，User 形
  `Profile { name str, years int }`）：`acmod_record_probe` 退出 0，输出 `cell user type=Profile width=16`、
  `initial name_len=4 age=0`、`rename a.name_len=9（b 不动）`、`scalar a.years=1 且 name_len 仍 9`、
  `clear a.name_len=0`、`released record cell zeroed, release idempotent`、`PROBE PASS`；
  ledger **11 个分配 id ↔ 11 个 FREE，无未释放、无重复、`FREE-INVALID=0`**。
- 追加（提交 `dd5619cf4`）：同一探针加**失败调用下的 record 回滚**——`Boom` 先把 record 覆盖成
  `Profile { name: "Changed", years: 9 }` 再除零触发 guard：`status=-1000`、读回 `name_len=0 years=0`
  （恢复成功，新克隆被回滚扫掉），全程 12 分配 ↔ 12 释放、无重复、`FREE-INVALID=0`。
- 回归：`acmod_state_probe`／`acmod_str_probe`／`acmod_exit_probe` 三个探针仍 PASS；
  `cargo t ace-runtime` PASS（84 例 0 红）；`cargo t ace-native` 348 例 325 过 / 23 红（与基线逐名相同）。

**本批边界（具名）**：
1. `on` 处理体里的**嵌套字段写**（`.user.name = …`）仍被 AGE 视图投影拒（`source.age.structure`）；
   探针改用**整 record 赋值**（`.user = Profile { … }`），这也正好覆盖 record 的克隆/替换/释放路径。
   嵌套写归入 023 真页接线（D-1097-03 包面）时的处理器重写工作。
2. `Article` 形（多 str 叶＋嵌套）未单独探针：其页面依赖包导入，与上一条同批；本轮用 User 形覆盖
   "str 叶 + 标量叶"的根内布局与释放。
3. 场景车道（AV 观测）的 record 物化未开：`root_record_fields()` 只在根车道为真，AV/模块模式不可达，
   故该处的 record 分支保持未实现（不是遗留 bug，是范围外）。

### T-05 / V-1165-HOST（2026-11-30）

产物：`auto-ui` worktree `D:/autostack/.wt/lang-1165/auto-ui` 提交 `5ea21c40`
（`crates/auto-ui-runtime/src/ui/ace_ac_guest.rs`）。

- 引擎按回执 `state_mode` 分派：`root` → **一个模块镜像** ＋ 每实例一块宿主分配的 8 对齐零初始化状态根
  （大小取回执 `state.size`）；入口帧按 `(i64 state, …) -> i32` 调用；`cell` 读回走 `acmod.field.<n>`
  （4/8 标量、16 的 `str`/`Str`，先取长度再按长度读），文本走 stateful thunk，派发失败（负 status）转
  `acmod.call.status` 错误；**某根 `init` 失败时该根 `release` 后标记停用，其余根与宿主继续**
  （`stopped_instances()`）；引擎析构先对每根调 `acmod.state.release.v1` 再卸载模块。`module` 模式
  代码路径保留，但**宿主侧已无自动化用例**（见复审 R2-m1）。
- 宿主构建改 `acmod::build_root`（`AceGuestEngine::load` 的构建分支）；镜像 staging/rename/清扫逻辑抽成
  `map_copy` 复用。
- 实测（第 1 轮复审后 fixture 已改 `build_root`，全部用例走根模式并在回执上断言 `state_mode:"root"`）：
  `cargo test -p auto-ui-runtime --features ace-bridge --test ace_node_desktop_ac -- --test-threads=1`
  → 首轮（R1 后）**14 passed**，第二轮补 >256B/空串 str 与 init 停用后**15 passed / 0 failed**（含
  `ac_node_desktop_counter_runs_in_machine_code` 的 0→1→0→0 与两实例 2:1、001 `theme_name`/`dark_mode`
  读回、`INITFAIL` 停用、绑定/清扫/两引擎隔离等）。环境前置：`target/ace-node-desktop` 的 provider 已 `--prep-only`，
  `ACE_NODE_DESKTOP_PREPARED_RUSTC` 与 `ACE_TEXT_RUNTIME_LIB` 已设。
- 真窗冒烟（`ace_node_desktop_window --source … --evidence …`，`AUTO_UI_ENGINE=ac`）：002 派生
  Counter 与 001-helloworld 均**装载成功、0 错误**（001 的 `field_names = [theme_name, dark_mode]`），
  但本会话的窗口框架 **frames 为空**（非交互桌面，画面未渲染）——真窗帧这条腿记为该环境的具名排除，
  交付面上由 15 例宿主套件覆盖机器码轨迹/文本/两实例/init 停用；交互桌面复跑一次即可补齐帧证据。

### T-06 / B2 对照与 ABI 冻结（2026-11-30）

**B2 对照（P6）**：同一 002 派生 Counter 源在两条 lane 上的记录：

| 维度 | 模块模式（B2） | 根模式（B1/B5） |
|---|---|---|
| 实例隔离载体 | 每实例一份映射镜像（模块自己的 data cells） | 一份镜像 ＋ 每实例一块状态根 |
| 隔离证据 | `acmod_machine_counter_trajectory_and_two_instance_isolation` **PASS**（0.677s，`ACE_TEXT_RUNTIME_LIB` 已设） | `acmod_state_probe` 2:1＋`ace_node_desktop_ac` `ac_node_desktop_counter_runs_in_machine_code` PASS |
| `str`/record model 字段 | 拒（标量边界） | 支持（str cell 与 User 形 record） |
| 失败出口 | trap → `ExitProcess(70)`（进程级） | 具名负 status（`-1000-reason`/`-2000`/`-31`），根回滚，宿主存活 |
| 文本运行时 | 有文本叶才需要 | 恒需要（epoch API 在运行时里） |
| 卸载 | 镜像 drop 即释放 | 先逐根 `release` 再卸载 |

**ABI 冻结**：`docs/specs/auto-ac/native-instance-state.md`（新规范，回执版本、读回形状、事务深度、
导入审计、owned 语义、宿主接入、未交项）；Design 65 §10 的 **Q-65-01～06 全部关闭**并写入设计表；
`component-loadable-module.md` §1 的"不做"边界加根车道指针不再与之冲突。
- 回执版本：`ac.mod/1` ＋ `module.state_mode` ＋ `state{}`（Q-65-01）。
- 读回形状：每 cell 一个 `acmod.field.<n>.v1`＋`status` 分离错误/容量（Q-65-02）。
- 事务深度：入口级串行、嵌套共享（Q-65-03）。
- SD-1165-01（单线程串行派发前提）已写入规范 §7；SD-1165-02（`state_mode` 决定导入审计范围）§1；
  SD-1165-03（文本叶无独立 status 字、折进 `i32::MIN+code`）§4。

### T-07 独立复审（第 1 轮，2026-11-30）

外部复审（只读）：**request changes**——1 blocker + 7 major + 9 minor。逐条处置：

| # | 级别 | 事实 | 处置 |
|---|---|---|---|
| 1 | blocker | `ace_node_desktop_ac` 的 fixture 用 `acmod::build`（模块模式），12 例**从未进入根模式**；§11 T-05 的"12 例覆盖根模式"不成立 | **已修**：fixture 改 `build_root` 并在 receipt 上断言 `state_mode:"root"`；新增 001 str 模型读回用例（每实例 `theme_name="Auto"`）与 INITFAIL 用例；套件 **14/14 绿**（`5ea21c40`→`07465e2a`→本轮提交） |
| 2 | major | 探针只在 `examples/`，`cargo t ace-native` 不跑；新车道无门禁 | **已修**：新增 `tests/acmod_state_lane.rs`（5 例：两根 2:1＋`-30`＋release 幂等、str 覆盖/空值、失败 status＋last commit、record 往返＋失败回滚、失败 init），组内执行数 348→**353**，失败集合不变（23 基线） |
| 3 | major | 宿主 `read_root_cell` 对 str 固定 256B、不按 `-len` 重试 | **已修**：两次调用（先探长度再按长度读） |
| 4 | major | thunk 失败编码 `len + i32::MIN` 在 status 为负时回绕 | **已修**：`code = \|status\|`（`len <= -100` 判为 status）再 `MIN + code`；宿主解码口径不变 |
| 5 | major | `build`（模块模式）被误改为无条件链文本运行时 | **已修**：恢复能力驱动；`build_root` 保持恒链并保留注释 |
| 6 | major | 装载器 width 放宽对两种模式同时生效 | **已修**：仅 `state_mode=="root"` 用 4..=4096/4 倍数，模块模式仍 4\|8 |
| 7 | major | `age_component.rs` 整文件 rustfmt 重排混进功能提交 | **接受并登记**：提交 `aeb60039f`…`8288c08d8` 已含重排；不改写历史，后续计划禁止整文件重排；本文件 master 原本 227 处 fmt 差异，功能面仅约 120 行 |
| 8 | minor | 回滚 keep-set 只含 str cell，不含 record 叶 | **已修**：desc 表改列为 str cell＋record 的 str 叶偏移 |
| 9 | minor | record `GlobalTake` 被准入拒（与实现矛盾）、陈旧文案 | **已修**：准入接受 record take；文案改为"scalars/str/records" |
| 10 | minor | `-1000-reason` 与 `-1001` 在 reason==1 撞码 | **已修**：`STATUS_LANG_FAIL = -2000` |
| 11 | minor | 导入符号审计不读 delay import 表 | **已修**：`delay_import_symbols` 并入 `PeSummary.imports` |
| 12 | minor | `map_copy` 吞掉 sweep 文档、宿主一处 fmt 违规 | **已修**（原 `:849` 为既有代码，按"不重排既有 auto-ui 文件"保留） |
| 13 | minor | 计划 record 探针数字（11↔11 vs 日志 12↔12） | **已修**：§11 T-04 增补 `dd5619cf4` 的 12↔12 结果 |
| 14 | minor | 测试注释"own mapped copy"过时 | **已修**：改为"one image + per-instance state root" |
| 15 | minor | AC-01 "无效句柄具名拒"与 Q-65-06 矛盾 | **已修**：AC-01 与 V-1165-ROOT 行均改为"release 后宿主不得再用（Q-65-06，不设墓碑）"；Design 65 §6 P1 行同步 |
| 16 | minor | 设计 §3.3 要求改 `cranelift_sig_of_for`，实现改新增 `cranelift_sig_of_stateful` | **登记为受控偏离**：既有消费者零改动、风险更低；Spec §4 已按实现记录 |

AC-04 的 INITFAIL 与 AC-05 的宿主 record cell 两条仍为具名边界：INITFAIL 现由 lane 用例
（失败 init → 负 status、根归零）＋宿主用例（实例 release 后停用、派发具名拒、宿主存活、`machine_dispatches=0`）
覆盖；宿主对 record cell 的读回仍未实现（`AceStateValue` 无 record 变体），Spec §8 已登记。

### T-07 独立复审（第 2 轮，2026-11-30，处置后）

第二轮复审结论：**request changes**（1 新 blocker + 5 major + 9 minor），逐条处置：

| # | 级别 | 事实 | 处置 |
|---|---|---|---|
| F1 | blocker | #8 的修复只改了 desc **内容**，`desc_len`/`total` 仍按"仅 str cell"计数：record 叶条目落在 `state.size` 之外（`open` 越界写 8B），且 header 的 desc 长度截断 keep-set | **已修**：`desc_len` 由同一扁平向量派生（str cell 计 1、record 计其 str 叶数），`total` 同源；lane 的 record 用例在 `size` 后放 2 个 canary 槽，断言 init/dispatch/release 均不越过 `state.size` |
| F2 | major | Spec 仍写 `LangFail = -1001`（实现已 -2000），且 `-2000` 无钉值测试 | **已修**：Spec 改 -2000；`config.rs` 增单测钉 `-2000` 并断言 `-1000-reason`（0..=200）永不与之撞码；Spec 补"status 以绝对值折进 code" |
| F3 | major | 处置表 #15 声称改了 AC 措辞，实际未改 | **已修**：V-1165-ROOT 与 AC-01 均改为"release 后宿主不得再用（Q-65-06，不设墓碑）" |
| F4 | major | `-len` 重试修复无区分性用例（现有 str 仅 4B） | **已修**：新增宿主用例 `ac_node_desktop_reads_long_and_empty_str_cells`（600B 字面量整串读回＋Clear 后空串），旧 256B 实现必红 |
| F5 | major | 门禁用例不观察所有权计数（AC-02/05 的 `invalid_frees`/`live_bytes` 只在非门禁探针） | **具名接受**：模块把文本运行时静态链接进 DLL，宿主/测试进程无法读其 ledger；探针 stderr 轨迹是现有唯一来源。记入 Spec §8 与 KNOWN-DEBT（D-1165-03） |
| F6 | major | §11 T-05 仍写"init 非零转具名加载失败 / 12 例走 module 模式" | **已修**：T-05 叙事改为"失败根 release+停用、宿主继续"，套件数改 14→15；Spec §7 记录 stopped-instance 契约 |
| m1 | minor | 宿主 module 模式路径失去覆盖 | **登记**：Spec §8 明示；auto-lang 侧 module 模式仍由 `acmod_machine_counter_trajectory_and_two_instance_isolation` 覆盖 |
| m2 | minor | 空 str 时 field 入口执行 `memcpy(null,0)` | **已修**：guest 侧 `len==0` 早退返回 0；宿主侧已有空串用例 |
| m3 | minor | init 成功分支不清 `stopped` | **已修**：成功分支置 false |
| m4 | minor | INITFAIL 用例两实例同时失败，缺"成功兄弟不变" | **具名接受**：单源两实例的 init 失败不可分化（无每实例注入通道）；记 D-1165-04 |
| m5 | minor | delay-import 解析无 fixture/负控、x64-only 假设 | **登记**：注释声明 PE32+/8 字节 INT 假设；VA-based 表 fail-closed；负控随 D-1165-05 |
| m6 | minor | record take 无产者/无用例；空 record 失败点不一致 | **登记**：`size.max(1)` 保证 record_size>0，不存在 0 长分支；take-then-fail 端到端随包面（D-1165-02） |
| m7 | minor | `emit.rs` 两处注释仍写 scalar-only | **已修**：同步为 scalars/str/records |
| m8 | minor | 本轮新增测试有 rustfmt 差异 | **已修**：对新测试与 `acmod_state_lane.rs` 跑 rustfmt；既有 `:884` 按"不重排既有 auto-ui 文件"登记 |
| m9 | minor | record 用例未断言另一实例与 release 幂等 | **已修**：断言 b 仍读 "Auto"、二次 release 返回 0、canary 不动 |

### T-07 独立复审（第 3 轮，2026-11-30）——**approve**（复审方实跑后给出）

复审方在两棵 worktree clean 的提交上（auto-lang `3388f0828`／auto-ui `4c69c5f0`）逐项复核并**亲自实跑**：

- `cargo nextest run -p ace-native --test acmod_state_lane` → **5/5 passed**（0.366 s）；
  `--lib -E 'test(status_word_tests)'` → **1/1**；
- auto-ui `cargo test -p auto-ui-runtime --features ace-bridge --test ace_node_desktop_ac -- --test-threads=1`
  → **15/15 passed**（1.73 s，`--list` 确认含 600B/空串 str 与 INITFAIL 用例）；
- 附加整组（非固定组口径，未加 `not test(/::performance::/)`）：370 run / 346 passed / 24 failed——
  22 `sched_m2_1067`（D-1129-06）＋1 `console_out_native_1041`（D-1142-05）＋1 条 `::performance::`
  （固定组默认排除）；按固定组口径即 **23 条既有基线红、无新增红**；
- `pwsh D:/autostack/wt-guard.ps1` 两树均输出 clean。

裁决：F1/F2/F4 双向验证闭合（canary 在旧实现下必红；600B 用例在 256B 实现下必红），F3 在 AC-01 层闭合，
F6 核心叙事闭合；AC-01/03/06/07 达成，AC-02/04 达成带具名债务，AC-05 部分达成（User 形达成，Article/嵌套
写按 D-1165-02）。复审附条件为纯文本修正（M2 V-1165-ROOT 措辞、M1 第三轮记录改写、m3–m8 文档/计数），
**不影响代码合入**；本轮已按其条件修正（见下一条 bookkeeping 提交）。

## 13. 合入与交接（T-08，2026-11-30）

- **auto-lang**：`plan-1165-dev` 合入 master，合并提交 `7b2928130`（功能面 `9b489677e` 等 9 个提交）。
  合入后 master 固定组实测：`cargo t ace-runtime` → **PASS（84 例 0 红）**；
  `cargo t ace-native` → **354 executed / 23 红**（22 `sched_m2_1067`＝D-1129-06 ＋ 1 `console_out_native_1041`
  ＝D-1142-05，均为基线既有；含新增 `acmod_state_lane` 5 例与 `status_word_tests` 1 例）——无新增红。
- **auto-ui**：`plan-1165-dev` 合入 master，合并提交 `e35e5eaf`（`ace_ac_guest.rs` +196/−? 与 AC 套件）。
- **worktree 清理**：三棵树（auto-lang / auto-ui / auto-web）`wt-guard` 均输出 clean 后 `git worktree remove`
  ＋删除分支；组目录 `D:/autostack/.wt/lang-1165` 退役。构建中间产物随 target 删除（腾出 22 GiB）。
- **计划材料**：`D:/autostack/plan-artifacts/plan-1165/` 按"merge 即全删"折叠后删除——探针源（counter/str/
  record/exit）等价形状已内联进 `experimental/ace/crates/native/tests/acmod_state_lane.rs`（门禁用例），
  探针输出与 stderr 轨迹的关键数字已抄录在 §11。
- **规范沉淀**：`docs/specs/auto-ac/native-instance-state.md`（新）＋ Design 65 Q-65-01～06 全关＋
  `component-loadable-module.md` 边界指向；Design 65 标 active。
- **债务**：D-1165-01～06 登记于 `KNOWN-DEBT-AND-RISKS.md`。
- **向 1097 的状态能力收据**：见 1097 计划 r15 附录（提交 `7b2928130`/`e35e5eaf`；`ac.state/1` 根车道、
  str/record cell、status 化失败出口、导入审计；未接项与债务 D-1165-*）。
