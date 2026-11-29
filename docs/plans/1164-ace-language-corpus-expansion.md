---
plan_id: PLAN-1164
status: drafting
feature_name: AC 语料扩容与面域补齐（脚本入口 / 文本返回值 / FFI provider）
author: [Codex]
created_at: 2026-11-29
updated_at: 2026-11-29
plan_revision: 1
current_step: 0
total_steps: 7
depends_on: [PLAN-1163, PLAN-1068]
supersedes_spec_components: [docs/specs/auto-test-case/feature-organized-corpus.md, docs/specs/auto-ac/project.md]
new_spec_components: [docs/specs/auto-ac/script-entry-and-result-observation.md]
touched_goals: [GOAL-002, GOAL-016]
affects: [auto-ac, auto-test-case, ace-migration]
---

# [PLAN-1164] AC 语料扩容与面域补齐（脚本入口 / 文本返回值 / FFI provider）

## 0. 变更摘要

PLAN-1144 把 604 条直接 AC 缺口按类具名；其中 93 条不属于「前端宽度」问题，而是**面域能力
缺口**：auto-script 入口 21 条（`N1`）、文本/对象返回值 18 条（`N3`）、外部 provider 绑定
72 条（`F1`）、节点 CPU oracle 1 条（`F3`）。同时用户 2026-11-29 要求「继续补齐更多的 AC
语料」。本计划承接这 93 条面域与语料扩容：把 `ac-native` 既有 42 案的同源行搬进共享语料、
为上述面域立 profile 义务或实现观测出口，并把能跑的行从 `#ignore` 转 PASS。

## 1. 目标

- **语料扩容**：把 `crates/auto-lang/test/cases/ac-native/` 的 42 案（core/scalar/red-controls/
  syntax/invalid）按「同一源 + 独立预期」并入共享 `language.suite.ad` 的作者结构（或按规范裁定
  保持引用式），使直接 AC 视图覆盖这批既有义务；缺口以具名行登记。
- **脚本入口面域**：为 `auto-script`（`.as`）决定 AC 侧义务——立 profile 义务并接线，或在
  `docs/specs/auto-ac/` 明写不属于直接 AC 面（21 行转 PASS 或转「已裁定不适用」）。
- **文本返回值观测**：为 `channel: text|object` 的返回值建立可判观测出口（例如受控 stdout
  result 通道或 typed result 帧），使 18 行可判；不可行则立 spec 边界。
- **外部 provider**：与 PLAN-1093/ABI 线对账，为直接 AC 面接 prepared provider 链接或明确
  记为无 AC 义务（72 + 1 行）。
- 非目标：不重做 LANGUAGE 前端（归 1163）、不改 AV/ABI 既有判据、不扩平台范围。

## 2. 架构方案

- 语料侧沿用 [Design 64](../design/64-cst-language-native-bridge.md) 的语言 lane 与 1144 的
  named-skip 机制；新增面域以**加法**方式接在 `ac/mir-native-scalar-v1` 之外（新 recipe 或
  recipe 能力位），不改变既有 21 行的判据。
- 观测出口优先复用已交面：console 输出（`console.stdout`）、AV 的 `channel/result` 判定、
  ABI 的 prepared provider（`foreign: { kind, provider }`）。
- 与 1163 的族表解耦：1163 管「语言前端宽度」，本计划管「入口/返回值/provider 三类面域」。

## 3. 技术栈

Windows x64 MSVC、ACE 语言前端 + 共享 MIR、`ace-native`、TestCase AutoDown（`--target ac`）、
prepared provider（`scripts/test-governance/toolchains.json`）。实施专树
`D:/autostack/.wt/lang-1164/auto-lang`，分支 `plan-1164-dev`，材料目录
`D:/autostack/plan-artifacts/plan-1164/`。

## 4. 需求分析与背景调查

- 依据 [仓库总览](../specs/overview.md)、[AC 规范](../specs/auto-ac/project.md)、[共享语料
  规范](../specs/auto-test-case/feature-organized-corpus.md) §2.1、[1144 归档计划](archive/1144-ace-ac-language-corpus-parity.md)
  §9 的 1068 消费表与 `D-1144-01..04`。
- 已实测：`N1` 21 行在 `ac_mn.rs:1740` 被 recipe 的 `.at` 断言拒（`syntax: auto-script`）；
  `N3` 18 行是 `channel: text|object` + `result` 文本；`F1` 72 行带 `foreign: { kind, provider }`
  （AV 的 prepared provider 面）；`F3` 1 行是 `nodes` 视图 oracle。
- `ac-native` 既有 42 案：`core-run`/`scalar-run`/`src-invalid`/`hir-*`/`red-controls`/`syntax`
  七类，均带独立 oracle；与共享语料的 `ac-direct` 行存在同源重叠，需先盘点去重再并。
- 授权：用户 2026-11-29「继续补齐更多的 AC 语料」。平台/预算不变；若某面域需要改 AV/ABI
  判据，先回 §10 提案。

## 5. 详细设计

### 5.1 语料并库与去重（T-01）

盘点 `ac-native` 42 案的 `(case id, 源 sha256, oracle)` 与共享语料 `ac-direct` 行做三向对账：
同源同 oracle → 保留共享行、ac-native 套件保持原样（引用关系写入语料规范）；同源异 oracle →
按行记录差异并交 1068；仅在 ac-native 的 → 以 `ac-direct` 或独立 check id 并入共享语料，
带独立预期与 `#ignore`（若当前 lane 不支持）或直接 RUN。

### 5.2 面域三件套（T-02～T-04）

| 面域 | 行数 | 处置 | 出口 |
|---|---|---|---|
| auto-script（`N1`） | 21 | 立 profile 义务 `ac.source.language.script/v1` 并接线，或 spec 明确不属于直接 AC | 新的 recipe 能力位或 spec 边界 |
| 文本/对象返回值（`N3`） | 18 | 以受控结果通道（stdout `result:<text>` 或 typed result）判值 | 父侧 oracle 比对，不改 exit 语义 |
| 外部 provider（`F1`）/节点（`F3`） | 72 + 1 | 与 1093/ABI、979 对账；可接则接 prepared provider，否则 spec 记无 AC 义务 | provider 根 + stub 准入 |

### 规范增量

| ID | 操作与目标 | 验收 |
|---|---|---|
| SD-01 | 新增 `docs/specs/auto-ac/script-entry-and-result-observation.md`：脚本入口域与文本返回值观测的 profile 义务（或明确不属于）。 | AC-02、AC-04 |
| SD-02 | 更新 `docs/specs/auto-test-case/feature-organized-corpus.md`：ac-native 42 案的并库/引用关系与新增面域行。 | AC-01、AC-04 |
| SD-03 | 更新 `docs/specs/auto-ac/project.md`：直接 AC 面域边界表（脚本入口/文本返回值/FFI）。 | AC-02、AC-04 |

## 6. 测试设计

| ID | 输入、入口和判据 |
|---|---|
| V-01 | T-01：ac-native 42 案逐案对账表（case/源 sha/oracle/归属）；并库后 `auto-case inventory` 的 `(case, check)` 集与源/oracle 摘要可复算，总数守恒。 |
| V-02 | T-02/T-03：脚本入口与文本返回值各给正例（真实运行 + 结果 oracle）与负例（拒绝/边界）；两族每行给出转 PASS 或「已裁定不适用」两态之一，不允许第三态。 |
| V-03 | T-04：provider 绑定正例（prepared provider 真实调用）与无权限负例；节点 oracle 行按 979 观测判定。 |
| V-04 | 冻结门：`case-ac-language-parity`（1163 后的族表不变红）、`case-ac-native`、`case-ac-mn`、`case-av-language-parity`（不新增红）、`cargo nextest -p auto-test-case`。 |

## 7. 验收标准

| ID | owner_stage | 可验收结果 |
|---|---|---|
| AC-01 | work | 语料扩容落地：ac-native 既有 42 案有明确归属（并库/引用），共享语料新增行带独立预期并可复跑。V-01。 |
| AC-02 | work | 三类面域（脚本入口/文本返回值/FFI+节点）各有结论：实现（行转 PASS）或 spec 明写不适用，二者互斥且逐行可查。V-02/V-03。 |
| AC-03 | work | 不新增 AV/ABI/Gen1 回归；直接 AC 既有 21 行判据不变。V-04。 |
| AC-04 | review | 独立复审核面域结论的证据与规范表述；核对无「静默不适用」。 |
| AC-05 | merge | 规范落库、归档与清理；1068 可消费面域结论。 |

## 8. 执行步骤

开工时在可用任务面板登记下列 ID。

- [ ] T-01 ac-native 42 案对账与并库
  - owner_stage: work。产出三向对账表；把仅存的案以同源独立预期并入共享语料（或按规范保留引用），跑 `inventory` 守恒核对。AC-01、V-01。
- [ ] T-02 脚本入口面域（N1 21 行）
  - owner_stage: work。依赖 T-01。立 profile 义务并接线，或按 spec 记不适用；逐行给结论。AC-02、V-02。
- [ ] T-03 文本/对象返回值观测（N3 18 行）
  - owner_stage: work。依赖 T-01。建立受控结果通道与父侧比对；正负例成对。AC-02、V-02。
- [ ] T-04 外部 provider 与节点 oracle（F1 72 + F3 1）
  - owner_stage: work。依赖 T-01。与 1093/ABI、979 对账；可接则接，否则 spec 记无 AC 义务。AC-02、V-03。
- [ ] T-05 汇总并复验
  - owner_stage: work。依赖 T-02～04。冻结逐行结论、命令与条件，跑 V-04，准备 SD-01～03。AC-01～03。
- [ ] T-06 独立复审
  - owner_stage: review。依赖 T-05。复核面域结论、语料守恒与邻接车道。AC-04。
- [ ] T-07 合入并交 1068
  - owner_stage: merge。依赖 T-06。冻结门、登记结论、归档与清理。AC-05。

## 9. 复审记录

- 2026-11-29，`stage: new | plan_id: PLAN-1164 | plan_revision: 1 | outcome: pass | next: work/T-01`。
  依据用户 2026-11-29 裁定与 PLAN-1144 §9 的 1068 消费表（N1 21 / N3 18 / F1 72 / F3 1）。
  与 PLAN-1163 的分工：1163 管语言前端宽度（C1/C2/C3/C4 492 行），本计划管入口/返回值/provider
  三类面域与语料扩容。T-01～T-07、AC-01～AC-05 待实施与复验。

## 10. 待澄清事项

- 若 `auto-script`（`.as`）域被裁定**属于** AC 义务，需要一个脚本入口 profile（`ac.source.language.script/v1`）
  与对应原生入口约定；这属于新增能力，T-02 需先给最小合同再由用户确认。
- 文本返回值若走 stdout 结果通道，需与 AV 的 console oracle 区分（同一行不能既判 exit 又判
  stdout 而无独立预期）；T-03 的通道形状先在 §10 记录取舍。