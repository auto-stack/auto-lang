---
plan_id: PLAN-1160
status: archived
feature_name: AC 组件可加载模块与状态根
author: [Codex]
created_at: 2026-11-29
updated_at: 2026-11-29
plan_revision: 2
current_step: 0
total_steps: 6
depends_on: [PLAN-1097, PLAN-980, PLAN-1045]
supersedes_spec_components: [docs/specs/auto-ac/native-backend-and-retirement.md]
new_spec_components: [docs/specs/auto-ac/component-loadable-module.md]
touched_goals: [GOAL-002]
affects: [auto-ac, ace-migration]
---

# [PLAN-1160] AC 组件可加载模块与状态根

## 0. 变更摘要

**2026-11-29 归档（r2，未执行即并入）**：用户 2026-11-29 裁定编译器侧接缝直接在
[1097](../1097-ace-ac-autoui-w2-and-age-host.md) T-02 内实施（接续其 worktree 中的 T-02 WIP），本计划
未开工即并入，`lang-1160` worktree 从未建立。交付与证据以 1097 §0 r8 / §9 为准，代码
`plan-1097-dev@433c79034`。本计划任务与 1097 的对应：

| 本计划 | 落点（1097 T-02） | 状态 |
|---|---|---|
| T-01 状态根与模块形态冻结 | 实测定案 `state.mode: module`（B2）；同路径共享状态由回归钉住。**B1 状态根作首参未做**，Q-63-01 仅对本切片关闭 | 部分 |
| T-02 组件程序到 native 的驱动路径 | `acmod::build`（共享前门 → 一次 lowering → `Program` 车道单元 + 数据对象） | 已交 |
| T-03 导出表与 `/DLL` 链接 | `link_driver::link_dll`（`/DLL /NOENTRY /NOIMPLIB` + `/EXPORT`） | 已交 |
| T-04 回执与装载期校验 | `.acmod.json`；`acmod_load::{parse_receipt, verify, LoadedModule}`（指纹、导出集含转发器、导入与延迟加载、回执完整性） | 部分——**未交**：按 ordinal／arity／类型拒调用的 `acmod.call.rejected`，以及 `acmod.state.invalid`／`released`；装载器不执行这些核对，调用前核对帧归 1161 宿主派发面 |
| T-05 验证与负控 | `tests/acmod_loadable_module.rs` 7 例；`cargo t ace-native` 316/339（23 红＝基线存量 D-1129-06/D-1142-05） | 已交（缺口见下） |
| T-06 合入与交接 | **未做**：随 1097 的独立复审与阶段合入；接口交 1161 | 未交 |

与原合同的差额（1097 r9 独立复审补全，详见 `docs/specs/auto-ac/component-loadable-module.md` §9）：导出名沿既有 `ac8.<owner-axis>.<def_id>` / `acg.<owner-axis>.<n>` 符号，**未**另造 `acmod.call.<n>.v1` 序号导出，也无 `acmod.ping.v1`、`acmod.state.size.v1`；回执无 `state {size, align, cells[].offset}`（cell 以导出符号交出地址）、无 `desugar_hash`、`per_unit_sha256`、`manifest_fp`、`linker`、显式 `arity`（`params[]` 仅为信息性）；诊断 `acmod.state.invalid`／`acmod.state.released`／`acmod.call.rejected` 未实现，V-1160-NEG 的"错 arity／类型在副作用前拒"与 V-1160-STATE 的"释放后再调必拒"由宿主生命周期承担、未在本层实现；导出表不区分函数与数据导出；V-1160-AV-CONTROL（`ace-av`／`ace-lowering`／`ace-abi` 组）未在本切片运行。文本叶返回值出口（Q-63-03）、带载荷 handler 与多 cell/浮点字段的机器读回用例未交。

2026-11-29 立项。依据 [Design 63](../design/63-ac-autoui-native-host-seam.md) §5 阶段 1 与
[1097](1097-ace-ac-autoui-w2-and-age-host.md) T-01/T-02 的实测：组件源已在共享前门受理
（`compile_component_event_program`），逐 def 的组件 lowering 也已存在，但 AC 侧没有任何
产品路径消费它们，`ace-native` 只出 `/entry:ac_start` 的 PE exe、无导出表与可加载模块。
本计划交"组件程序 → AC 可加载模块（DLL＋导出表＋调用方状态根＋回执）"，供
[1161](1161-ac-guest-host-dispatch.md) 的宿主后端装载与派发。当前 drafting，0/6，未实施。

## 1. 目标

把一份 AutoUI/Node 组件源编译成宿主可装载、可逐事件派发的 AC 机器模块，使
"同一个 Node 源的业务与绑定由 AC 机器码执行"在编译器侧成立：

- 输入是共享前门的 `ComponentEventProgram`（唯一 verify 已过），不是另开语法前门。
- 输出是一个可加载模块，导出 init／每 handler／每文本叶入口，附机器可读回执。
- 字段 cell 的状态在**调用方提供的状态根**里常驻，按实例隔离，由宿主分配与释放。
- 缺能力、错 def、错 arity、错类型、状态根为空都在产生副作用前具名拒。

不在本计划内：宿主侧接线（1161）、全 W2（1097 T-03）、`Str`/record 类型 model 字段成为
原生全局（Design 63 §6 已划定不做）、Linux 腿。

## 2. 架构方案

```mermaid
flowchart LR
  SRC["AutoUI node 源"] --> FE["compile_component_event_program<br/>共享前门 + 唯一 verify"]
  FE --> LOW["per-def lower_checked_collections_age_component"]
  LOW --> EMIT["emit_program_unit_coff<br/>（Program 模式，标量全局）"]
  EMIT --> ADMIT["admit_program_startup + 导出表"]
  ADMIT --> LINK["rust-lld /DLL /EXPORT /NOENTRY"]
  LINK --> OUT["&lt;stem&gt;.acmod.dll<br/>+ &lt;stem&gt;.acmod.json 回执"]
```

要点（逐条对应已实测事实，见 Design 63 §1）：

1. **状态根**：标量全局从"模块 `.data`"改为"首参指向的状态块"，`global_address` 增加外部
   状态根寻址。大小与布局由回执给出，宿主按实例分配。这是本计划唯一触及 native 发射器的改动。
2. **导出表**：不 mangling Auto def 名，按回执里的序导出 `acmod.call.<ordinal>.v1`
   （附 `acmod.state.size.v1`、`acmod.ping.v1`），回执给 ordinal → def_id/msg/arity 的映射。
3. **载荷形态**：沿 967 已交的 tag-arg frame（`p967.frame/2`），可在调用期承载 `Str`
   （指针＋长度，返回前复制/促升）；不走 stdin/stdout 帧。
4. **地址形态**：默认 `Layout`。内部算法与 `mn` 现有 `LowerMode::Program` 语义一致，
   不再新造一套值语义。

## 3. 技术栈

复用 ACE 的共享前门与 lowering（`experimental/ace/crates/core`、`crates/lowering`）、
`ace-native` 的 `Program` 车道（`emit_program_unit_coff`、`admit_program_startup`、
`emit_program_wrapper_coff`、`scalar_global_carrier`）、`ace-abi`／`ace-foreign-contract`
的导入侧降级、`ace-artifacts` 的 store 与回执纪律。实施在
`D:/autostack/.wt/lang-1160/auto-lang`，分支 `plan-1160-dev`；证据归
`D:/autostack/plan-artifacts/plan-1160/`。

## 4. 需求分析与背景调查

| 事实 | 证据 |
|---|---|
| 组件前门已受理 `node` 源并产 `checked` + 每 def 的 `def_id` + `cell_names` | `core/src/source/age_component.rs:6739-6764,7758` |
| 组件 lowering 存在且只被 AV 消费 | `lowering/src/hir_adapter.rs:579`；`av/src/age_component.rs:355`；`crates/native`/`m2-build`/`aac` 零引用 |
| native 域判定无 component 分支 | `native/src/driver.rs:212-223` |
| 标量全局车道已存在但只在 `Program` 模式 | `native/src/lower.rs:3444-3461`；`emit.rs:522-589` |
| 标量全局边界：需标量载体、零参 `I32` initializer、拒 `GlobalTake` | `emit.rs:550-588` |
| 只出 PE exe，硬编 `/entry:ac_start`，无 `/DLL`／导出 | `native/src/link_driver.rs:620,915` |
| AC 源 profile 前门拒 `node`（exit 1，五 profile 同错） | 1097 §6 V-AC-DESKTOP-FEAS 第 2 行 |

结论：本计划的工程量集中在"接线 + 三处有界扩展"（状态根寻址、DLL/导出、回执），
不需要新的指令语义。

## 5. 详细设计

### 模块产物与回执

| 产物 | 内容 |
|---|---|
| `<stem>.acmod.dll` | 导出 `acmod.ping.v1`、`acmod.state.size.v1`、`acmod.call.0..N-1.v1`；只依赖白名单 DLL（沿既有 PE 导入审计，`platform_io.rs`） |
| `<stem>.acmod.json` | `abi`（如 `ac.mod/1`）、`backend`（`mn:<abi>+mir-v<N>`）、`source_sha256`、`desugar_hash`、`hir_profile`、`capabilities`、`state {size, align, cells[{name, ty, offset}]}`、`entries[{ordinal, def_id, msg, arity, kind(init/seed/handler/text)}]`、`per_unit_sha256`、`manifest_fp`、`linker` |

- 回执即身份：宿主只按回执装载与派发；回执与模块不一致（指纹或导出缺失）在装载期具名拒。
- `init` 仍要求零参返回 `I32`（沿 `admit_program_startup`）；`seed` 按字段声明序传参；
  handler 按 `msg` 的声明载荷传参。

### 状态根

| 项 | 契约 |
|---|---|
| 形态 | `*mut u8` 指向宿主分配的连续块；块内按回执 `cells[].offset` 布局，标量载体沿 `scalar_global_carrier` |
| 生命周期 | 宿主每次 `open` 分配、`close` 释放；释放后任何入口调用必须具名拒（`acmod.state.released`），不复活旧代 |
| 隔离 | 两个实例两块状态根，互不可见；同一模块可被多实例共享（只读代码段） |
| 退化 | 若「状态根作首参」在 T-01 实测中被证不可行（见 §10 Q-63-01），退回每实例一份模块副本，回执增加 `state.mode: module` 标记 |

### 拒绝面

| 情形 | 诊断 |
|---|---|
| 状态根为空／已释放／对齐不符 | `acmod.state.invalid` |
| def ordinal 越界、未知 msg、arity 不符、类型不符 | `acmod.call.rejected`（带 ordinal 与原源位置） |
| 组件程序里出现无标量载体的 model 字段 | `acmod.state.unsupported-carrier`（指名字段，构建期拒） |
| 模块与回执不一致 | `acmod.module.mismatch` |
| 能力未请求 | 沿现有 capability 拒绝，构建期即拒，不生成模块 |

### 规范增量

| ID | 动作 | 目标 | 验收 |
|---|---|---|---|
| SD-1160-01 | new | `docs/specs/auto-ac/component-loadable-module.md`（产物形态、状态根、导出表、拒绝面） | AC-01～AC-05 |
| SD-1160-02 | modify | `docs/specs/auto-ac/native-backend-and-retirement.md` 增加"可加载模块"通道，与 PE exe 通道并列 | AC-01 |

## 6. 测试设计

| 验证 | 真实输入与判据 |
|---|---|
| V-1160-MOD | 对 `auto-ui/examples/ui/ace-node-counter/src/front/app.at` 与 002 原例分别构建；核对回执字段与模块导出集逐项一致、`state.cells` 与源 `model` 声明同序同名、`entries` 覆盖 init/每个 `on` 分支/每个文本叶 |
| V-1160-STATE | 两实例两块状态根：`Inc` 各派发一次互不串；`0→1→0→0` 轨迹由模块返回的标量读回独立核对；释放后再调必拒且不改内存 |
| V-1160-NEG | 删导出必红（回执与导出不一致）；非 `Program` 模式喂带 global 的单元必红（既有 `mn.surface` 拒绝）；错 arity／错类型在副作用前拒；只算 `byte_len` 的假派发不通过 |
| V-1160-AV-CONTROL | 同一源在 AV 侧 `cargo t ace-av` 相关 case 保持绿，证明本计划未改组件语义 |
| V-1160-DLL-AUDIT | 模块的 PE 导入审计只允许白名单 DLL；出现额外依赖即判红 |

固定组：`cargo t ace-native`（发射/链接/cache）、`cargo t ace-lowering`（组件 lowering）、
`cargo t ace-abi`（导入侧 FFI）、`cargo t ace-av`（AV 控制面回归）。

## 7. 验收标准

| AC | 阶段 | 通过条件 |
|---|---|---|
| AC-01 | work | 最小计数器与 002 原例都能构建出模块并给出完整回执，导出集与回执逐项一致 |
| AC-02 | work | 状态根隔离、轨迹 `0→1→0→0`、释放后拒绝均有独立读回证据 |
| AC-03 | work | 负控四条分别可判别地红；假派发（只算 byte_len）不通过 |
| AC-04 | review | 独立复核产物身份、回执、拒绝面与 AV 控制面未回归 |
| AC-05 | merge | 模块通道落主，规范增量落 `auto-ac` 两份组件，向 1161 交接口与提交号 |

## 8. 执行步骤

| task | owner_stage | depends_on | 工作及结果 |
|---|---|---|---|
| [ ] T-01 状态根与模块形态冻结 | work | Design 63 §4 | 实测「状态根作首参」与「每实例 DLL 副本」两种做法的隔离/释放/迟到事件行为，定案并写进回执契约 |
| [ ] T-02 组件程序到 native 的驱动路径 | work | T-01 | 把 `ComponentEventProgram` 的 per-def lowering 接到 `Program` 模式单元与发射；能力位与 `arm_of_domain` 判定对齐 |
| [ ] T-03 导出表与 `/DLL` 链接 | work | T-02 | `link_driver` 增加 `/DLL`／`/EXPORT`／`/NOENTRY` 通道，导出集按回执序生成；PE 导入审计沿用 |
| [ ] T-04 回执与装载期校验 | work | T-03 | 生成 `.acmod.json`；装载期校验指纹与导出集，不一致具名拒 |
| [ ] T-05 验证与负控 | work | T-04 | 跑 §6 五条验证与固定组，取可复现命令与结果；AV 控制面回归 |
| [ ] T-06 合入与交接 | merge | 独立复审 pass | 落主并交 1161 模块接口与提交号；规范增量沉淀 |

## 9. 复审记录

2026-11-29 stage: new | plan_id: PLAN-1160 | plan_revision: r2 | outcome: superseded（并入 1097 T-02，用户裁定；未执行、未运行、未建树） | status: archived | next: 无（后续见 1097 与 1161）。

2026-11-29 stage: new | plan_id: PLAN-1160 | plan_revision: r1 | outcome: pass（设计 63 阶段 1 的可执行合同，事实全部来自 1097 T-01 实测） | next: work（T-01 从状态根定案开始） | 本轮只立项，未实现、未运行、未建树。

## 10. 待澄清事项

- Q-63-01（状态根 B1 vs 每实例 DLL 副本）由 T-01 实测定，回执两侧都要能表达。
- Q-63-02（组件 capability 族与 `arm_of_domain` 映射）由 T-02 定。
- Q-63-03（文本叶返回值出口形状）由 T-03 定，须与 ui980 既有形态一致。
