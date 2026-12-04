---
plan_id: PLAN-1171
status: archived
feature_name: 直接 AC 共享语言前端与包入口齐平
author: [Codex]
created_at: 2026-12-04
updated_at: 2026-12-04
plan_revision: 2
current_step: 7
total_steps: 7
depends_on: [PLAN-1170, PLAN-1164]
supersedes_spec_components: [docs/specs/auto-ac/language-native-lane.md, docs/specs/auto-ac/project.md]
new_spec_components: []
touched_goals: [GOAL-002]
affects: [ace-core, ace-native, auto-test-case]
---

# [PLAN-1171] 直接 AC 共享语言前端与包入口齐平

## 0. 变更摘要

2026-12-04 启用 [1170 §10](archive/1170-ac-native-semantic-families.md#10-待澄清事项) 预留号。按 [Design 73 §1–2](../design/73-ace-m2b-parity-closure.md) 先冻结逐行归因，再实施有证据的前端扩展。

## 1. 目标

找出直接 AC 上的真实前端缺口，补齐原 M2 必验的语法、绑定、CTE 与包闭包行，交 [1068 T-02/T-06](1068-ace-m2b-three-backend-parity-and-aac-proof.md) 同源运行收据。

## 2. 架构方案

共享 CST → Checked HIR → shared MIR → 现有 native 配方。继承 [Design 64](../design/64-cst-language-native-bridge.md) 的唯一前端和诊断载体。优先复用已存在的语言/包/CTE 能力。原生值表示或调度首错交 [1223](1223-ac-native-runtime-parity-closeout.md)，包库资源首错交 [1224](1224-ac-native-package-stdlib-and-ffi.md)，AAC Gen1 仍走 1142。

## 3. 技术栈

`experimental/ace/crates/core/src/source/adapter.rs` 的 `compile_language_source_with_metadata`、`native/src/source_diagnostics.rs`、`native/src/bin/mn-worker.rs`、现有 `core`/CTE/package 接缝和 `crates/auto-lang/test/cases/language.suite.ad`。

## 4. 需求分析与背景调查

用户授权本轮制定 1068 全部后继计划。历史 B=78/178 与 E≈128/28+12 分属不同来源。r19 原报告确认 `ac-direct` 408 PASS、235 SKIP，其中 67 条为不适用的 Python provider，168 条其余 SKIP 待跨前端/后端等归因。历史备注含 15 条 `source.cte.capability`；其出现表示当时绑定未获能力。`mn.unsupported.frontend` 是包装码，不能代替其内层诊断。已验的 1164 面域采用正式归档结果。

## 5. 详细设计

T-01 冻结实际候选及语料身份，逐行复跑或读取同身份证据。缺多文件配方的行使用原源和独立预期作定向探针。按真实首错分配前端、原生后端、包库、夹具或适用边界。处于前端的行再区分合法输入被拒、预期拒绝但阶段/诊断不符、入口投影错误。T-02 把确认的 L2 变更写入 Design 73 或其后继设计，明确按源语义/CTE/包划分的可执行批次、平台和负控。新增共享语义或能力服务接入经设计确认后进入 T-03/T-04。

### 规范增量

| delta_id | 操作 | 目标 | 规则变化及理由 | 验收 |
|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/language-native-lane.md` | 将归因后可验的源形态与诊断记入正式支持面 | AC-02/03 |
| SD-02 | modify | `docs/specs/auto-ac/project.md` | 记录已有包入口新增的受检闭包、CTE 能力及明确边界 | AC-02/03 |

## 6. 测试设计

| 检查 | 入口与区分性预期 | 关联 |
|---|---|---|
| V-01 | 用 `cargo t case-ac-language-parity` 与同源逐行重放；对未启用行输出稳定 ID、内层阶段/码、归属及两个候选路径的结果 | AC-01 |
| V-02 | 在确认适用的 CTE/nested-fn/nil-op/iterate 等旧例上取实际 PE 结果；相邻非法捕获、未授权 CTE或不合法操作以原阶段及具名码拒绝 | AC-02 |
| V-03 | 原多文件 `use`/包可见性检查；依现行合同冻结选中静态分支与 CTE 结果，缺失模块、越权私有导入或失配闭包的负例精确拒绝 | AC-02 |
| V-04 | 完整受影响组 `ace-source ace-semantics ace-lowering ace-comptime ace-native` 按触面选；必须比较 `case-ac-language-parity case-av-language-parity`，若共享路径变更则加入 A2R/适用 A2X 与 `auto-test-case` | AC-03 |

## 7. 验收标准

- AC-01（work）逐行归因覆盖本分母，源、oracle、入口身份完整，移交项具名且责任可追踪。
- AC-02（work）本计划负责的 required 行按同源 oracle 真跑或精确拒绝。共享契约改动可追至审批后的设计与反例。
- AC-03（review）独立核对源码身份、原 oracle、适用边界、直接 AC 机器路径、回归结果与 Spec 增量。
- AC-04（merge）向 1068 按批交验收收据，落规范并归档。

## 8. 执行步骤

开工时在可用的任务面板登记下列 ID。专树 `D:/autostack/.wt/lang-1171/auto-lang`，分支 `plan-1171-dev`。

- [x] T-01 冻结直接 AC 差额与归因
  - [✅ 已完成 2026-12-04（`master@f49828a934`）] `case-ac-language-parity` 基线 408 PASS / 235 SKIP（`suite_sha256 = 0c4a4f93...`）；全量无跳过重放（`t01-replay-out1` / `t01-replay-out2`）完成 235/235 逐行归因：`67` `AC-SCOPE-PYTHON`、`117` `PLAN-1171`（52 换配方即过 + 10 Verify 阶段映射 + 14 CTE + 39 多文件/包/全局 + 2 其余）、`50` 移交 `PLAN-1223`、`1` 移交 `PLAN-1226`。台账：`plan-artifacts/plan-1171/{t01-ac-direct-attribution.tsv,t01-summary.md}`。
- [x] T-02 确定前端方案和实施批次
  - [✅ 已完成 2026-12-04] 已在 [Design 73 §2.1](../design/73-ace-m2b-parity-closure.md#21-plan-1171-直接-ac-前端分批方案2026-12-04基于-masterf49828a934-实跑) 冻结 Batch 1（T-03：`Verify` 阶段 + CTE + 配方对齐）与 Batch 2（T-04：多文件/包/模块全局前门）。
- [x] T-03 补齐前端源形态与 CTE
  - [✅ 已完成 2026-12-04（`plan-1171-dev`）] 接入 `ace-source-cte`（`driver.rs::prepare_ct_language`）并增补 CTE 正反单测；将 76 条（52 换配方即过 + 10 `Verify`→`typecheck` 阶段对齐 + 14 CTE）晋级为 `ac/mir-native-language-v1`。`case-ac-language-parity` 全绿：**484 PASS（+76）/ 159 SKIP / 0 FAIL / 0 ERROR**（`t03-gate-v2`）。
- [x] T-04 补齐直接 AC 包和多文件接线
  - [✅ 已完成 2026-12-04（`plan-1171-dev`）] 打通 `ac_mn.rs` → `mn-worker.rs` → `driver.rs::compile_language_project` 多文件/包入口（复用 `compile_package_product_auto_prepared` 与按文件精确的 `source-v1` 诊断绑定），新增多文件与缺包单测；晋级 24 条包/多文件正反例。`case-ac-language-parity` 全绿：**508 PASS（累计 +100）/ 135 SKIP（67 `AC-SCOPE-PYTHON` + 67 `PLAN-1223` + 1 `PLAN-1226`）/ 0 FAIL / 0 ERROR**（`t04-gate`）。余下 15 条模块全局与 1 条 `variant-arm` 已具名移交 `PLAN-1223`。
- [x] T-05 复跑受影响组并交逐行结果
  - [✅ 已完成 2026-12-04（`plan-1171-dev@4b73807bbb`，合入 `master@752d755ee2`）] V-04 冻结实跑：`ace-native` **PASS**（524/524）；`case-ac-language-parity` **PASS**（`ac-direct` **508 PASS / 135 SKIP / 0 FAIL / 0 ERROR**，基线 408→508 净增 **+100**）；`auto-test-case` **100% PASS**；`auto-lang-core ac_mn` **34/34 PASS**；`case-av-language-parity` 623 PASS / 296 SKIP，仅 2 项已有非本计划项（`cookbook.asynchronous.002_timeout` [PLAN-1226]、`py.float-args.1129.torch-lr-computed` [Python 环境]）。
- [x] T-06 独立复审逐行证据和前端边界
  - [✅ 已完成 2026-12-04] 独立 `research` 复审 `pass`：确认 20 个 `.case.ad` 仅改 `### Probe ac-direct`（零 `### Auto`/`Probe av`/`Probe a2r`/`Probe a2py`/oracle 改动、零 CRLF 噪声）、`source-v1` 按文件精确绑定、无越界改动。
- [x] T-07 合入、沉淀规范并归档
  - [✅ 已完成 2026-12-04] 已合入 `master`（`65fe00a9df` T-03 + `752d755ee2` T-04），沉淀 SD-01/SD-02 至 `docs/specs/auto-ac/{language-native-lane,project}.md`，移交 `67` 条后端/全局行至 `PLAN-1223`、`1` 条超时行至 `PLAN-1226`，并清理 `.wt/lang-1171` 与 `plan-artifacts/plan-1171`。

## 9. 复审记录

2026-12-04 `stage: new | plan_id: PLAN-1171 | plan_revision: 1 | outcome: pass（审计可开工） | next: work/T-01`。r19 JSON 已按检查重算。
2026-12-04 `stage: review+merge | plan_id: PLAN-1171 | plan_revision: 2 | outcome: pass | next: archived`：
- 交付提交：`65fe00a9df`（Batch 1：CTE + 76 行晋级）+ `752d755ee2`（Batch 2：多文件/包前门 + 24 行晋级），合入前冻结复测 `4b73807bbb` 全绿。
- 235 基线 SKIP 收口台账：`100 PASS` 晋级（52 换配方 + 10 `Verify`→`typecheck` + 14 CTE + 24 包/多文件）、`67 AC-SCOPE-PYTHON`、`67` 移交 `PLAN-1223`（50 原后端 + 15 模块全局 + 1 `variant-arm` + 1 `diamond-initializer-order`）、`1` 移交 `PLAN-1226`。
- 规范沉淀：`docs/specs/auto-ac/language-native-lane.md`（SD-01）、`docs/specs/auto-ac/project.md`（SD-02）。

## 10. 待澄清事项

CTE 能力投影、静态分支的包解析与语言合法性以 T-01 实跑定性，确认需扩大共享语义或准入后先提交 T-02 设计。
