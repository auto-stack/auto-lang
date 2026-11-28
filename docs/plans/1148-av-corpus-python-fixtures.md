---
plan_id: PLAN-1148
status: drafting
feature_name: AV 共享语料的 Python 夹具导入与 17 例反向算术验收
author: [Codex]
created_at: 2026-11-27
updated_at: 2026-11-27
plan_revision: 1
current_step: 0
total_steps: 5
depends_on: [PLAN-1137, PLAN-1140]
supersedes_spec_components: [docs/specs/auto-test-case/document-cases.md, docs/specs/auto-test-case/feature-organized-corpus.md]
new_spec_components: []
touched_goals: [GOAL-016]
affects: [auto-test-case, auto-av]
---

# [PLAN-1148] AV 共享语料的 Python 夹具导入与 17 例反向算术验收

## 0. 变更摘要

r1 承接 [D-1137-01](KNOWN-DEBT-AND-RISKS.md#d-1137-01--分派语料用例对-av-语料运行器只能具名跳过open2026-11-26-plan-1137-merge-登记)。让普通 AV 共享语料运行器加载用例声明的 Python 夹具，恢复 17 条检查的实际执行。

## 1. 目标

从 `case-av-language-parity` 实跑 1137 的 17 个反向算术检查。共享 Auto 源、Case/check ID 和已有判据全部沿用，包括调用顺序、退出值、输出、异常类型及源码位置。范围限 AV 共享入口的夹具装配和相应测试维护。A2PY 的同源专项和现有语料选择继续沿用其现行入口。

## 2. 架构方案

AutoDown 的 AV 检查声明测试所需的 Python 模块文件。TestCase 父端读取声明，解析受管相对路径并绑定运行输入身份，通过现有的 `ac-av/language-source-run-v1`、AV worker 和已准备的 Python provider 把文件提供给本次执行。具体传递方式由 T-01 用一个成功例和缺件反例确定，优先复用 TestCase 已有文件解析和子进程会话。

## 3. 技术栈

AutoDown TestCase、Rust AV worker、已有 CPython provider。实施专树 `D:/autostack/.wt/lang-1148/auto-lang`，分支 `plan-1148-dev`，材料目录 `D:/autostack/plan-artifacts/plan-1148/`。Windows 首验，Linux/WSL 按既有环境规则执行。

## 4. 需求分析与背景调查

- 依据 [仓库总览](../specs/overview.md)、[文档式用例](../specs/auto-test-case/document-cases.md)、[共享语料规范](../specs/auto-test-case/feature-organized-corpus.md) 和 [1137 归档](archive/1137-ace-python-reflected-arithmetic.md)。起草读取 `8a61741ae` 的主检出，T-01 冻结实际工作基面。
- [共享语料](../../crates/auto-lang/test/cases/language/20_script/python-reflected-arithmetic.case.ad) 当前有 19 条 AV Probe，其中 17 条带 `#ignore`。跳过原因是 `pyops_1137` 未进入共享运行器的导入路径。另两个 Torch Probe 已启用。已有 `ace-abi` 专项用 `sys.path` 预备程序、A2PY 专项把模块放到生成入口旁，双方均用同一份 Auto 源和 [手写参考](../../crates/auto-lang/test/cases/ace-m2/python-1137/reflected_ref.py) 判定。`ace-abi` 中的语料清单测试还固定了旧 `#ignore`，恢复后应改为校验相同 17 条已启用并引用夹具。
- 2026-11-27 用户授权在 AutoLang 仓为 D-1137-01 建计划。此轮交付草案和债务归属，实施从 T-01 开始。

## 5. 详细设计

- 用例声明显式引用现有 [`pyops_1137.py`](../../crates/auto-lang/test/cases/ace-m2/python-1137/pyops_1137.py)，作为测试运行输入。优先复用 `crates/auto-test-case/src/{author,contract,ir}.rs` 的路径准入和解析能力。T-01 确认采用的属性与绑定粒度。夹具文件受 suite 既有根目录与读取约束，缺件或无效路径报具名准备错误。夹具内容或映射变化应使相关运行收据失效，并保留 Auto 作者源单独的指纹。
- `crates/auto-lang-core/src/test_cases/ac_av.rs` 把已解析的夹具交给本次 AV worker，核 `experimental/ace/crates/av/src/bin/av-worker.rs` 及现有 Python provider 接缝。测试使用本次运行的文件范围和已准备解释器，验证同名外部模块不会替代明示夹具，以及有夹具和无夹具的检查之间没有导入状态串扰。无声明用例沿现行配置。保持既有 provider 权限和资源判据。
- 修改语料说明和 `experimental/ace/crates/abi/tests/cases/py_binop_1137.rs` 的启用断言，再移除准确对应的 17 个 `#ignore`。保留两条现有 Torch AV 检查、A2PY 检查及原手写参考。

### 规范增量

| ID | 目标与变化 | 验收 |
| --- | --- | --- |
| SD-01 | 更新 [文档式用例](../specs/auto-test-case/document-cases.md)，记录夹具声明、路径约束、作用域、输入身份和缺件诊断。 | AC-01 |
| SD-02 | 更新 [共享语料规范](../specs/auto-test-case/feature-organized-corpus.md)，记录 AV 反向算术的直接执行方式、选择及实测证据。 | AC-02 |

## 6. 测试设计

以下为计划验证。优先复用原样用例和已有合约测试，在实现树绑定实际 worker 和 provider。

| ID | 输入、入口与预期 |
| --- | --- |
| V-01 | 从共享入口执行至少一个成功例及一个原有 Python 运行错误例。已声明文件能导入，以原 stdout、退出值或异常种类和位置判定。删除夹具、给出无效路径或在外部路径放置同名模块，分别核具名准备错误或实际执行了声明文件。 |
| V-02 | 改动夹具字节后原证据失效。相邻检查中只有明确声明者获得导入能力。用已启用的非夹具检查作正向对照。 |
| V-03 | 用 `cargo t case-av-language-parity` 核准确的 17 条由 SKIP 变成真实 PASS，逐项对已有 oracle。同一文档的 Torch 与 A2PY 选择沿用原条件。实跑 `ace-adapters`、`ace-abi` 的受影响测试，若触及文档解码、A2PY 或 provider 准备，则加 `corpus`、`case-a2py-language-parity` 或 `ace-python` 的相应固定组。环境、未执行与实际输出分列。 |

## 7. 验收标准

| ID | owner_stage | 可复验结果 |
| --- | --- | --- |
| AC-01 | work | TestCase 通过显式声明加载本次夹具，内容可追溯。缺件或非法路径有独立诊断。同名模块和相邻检查隔离经 V-01/02 验证。 |
| AC-02 | work | 17 条在共享 AV 视图逐一真实 PASS，原源码、判据和非目标用例条件对账一致，专项对照与受影响回归通过。V-03。 |
| AC-03 | review | 独立核查输入来源、实际导入与运行、失败判据以及前后 17 条清单对账，确认符合 SD-01/02。 |
| AC-04 | merge | 正式落地复验结果，更新规范和 D-1137-01 的关闭收据，按仓规归档、清理。 |

## 8. 执行步骤

开工时在可用任务面板登记下列任务。

- [ ] T-01 冻结 17 条并验证夹具接缝
  - owner_stage: work。读取共享清单和当前 `ac_av.rs` 至 worker/provider 的实际路径，记录相关 Case ID、源码及 oracle 身份，复现当前选择和一条缺夹具诊断。以 V-01 的最小正反例确定文件交接方式及证据身份。AC-01。
- [ ] T-02 接通每用例夹具导入
  - owner_stage: work。依赖 T-01。实现声明、受管文件解析与本次 worker 的导入，落实输入身份、缺件及隔离对照。V-01/02，AC-01。
- [ ] T-03 启用 17 条并复验
  - owner_stage: work。依赖 T-02。更新语料和专项清单断言，核完整固定组和逐条结果，准备 SD-01/02。V-03，AC-02。
- [ ] T-04 独立复审
  - owner_stage: review。依赖 T-03。从声明追到实际 Python 导入、AV 执行和父端终态，独立核对关键正反例。AC-03。
- [ ] T-05 合入并关闭债务
  - owner_stage: merge。依赖 T-04。对冻结版本按改面验收，将逐项结果写入本计划，更新规范与债务，归档并清理。AC-04。

## 9. 复审记录

- 2026-11-27，`stage: new | plan_id: PLAN-1148 | plan_revision: 1 | outcome: pass | next: work/T-01`。静态确认 19 条 AV Probe 中 17 条忽略，A2PY Probe 2 条，已定位需同步修改的 ABI 专项清单断言。实现与运行待开工。

## 10. 待澄清事项

T-01 先核定现有文件声明可否承载 Python 夹具，以及选用的导入方式能否保持原源码身份。若两者的现有接缝不足，按 V-01/02 的正反例选择最小扩展。
