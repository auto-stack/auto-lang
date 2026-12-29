---
plan_id: PLAN-1527
status: executing
feature_name: m9-spark-constraint-prototype
author: [Codex]
created_at: 2026-12-28
updated_at: 2026-12-29
plan_revision: 1
priority: P1
milestone: v0.6-M9
depends_on: [PLAN-1509, PLAN-1510]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac/aac-instantiation-and-cte]
current_step: 0
total_steps: 6
---

# [PLAN-1527] M9 预研 · 泛型约束求解与调用点诊断

## 0. 变更摘要

r1 已确认，Spark 执行中。用现有 Auto 语法实现一个有限的名义约束求解原型，逐个调用对照真实 AAC。交 [1530](1530-m9-spark-fact-handoff.md) 可重放的约束事实和反例。

## 1. 目标

同一泛型在一份源码内被正确和错误地调用时，判定错误属于哪一个调用、哪个参数和哪条约束。交换调用顺序后结论仍归属原调用。合法实例单独运行取得正确值，含错误的整体不能发布可执行文件。

## 2. 架构方案

限定单包、具名类型、显式声明和单继承边。模型输入是人工核对的声明及调用事实，独立预期随用例编写。模型在 Auto 中对有序实参逐槽查名义实现，沿继承边有界求解。Python 负责组装样本、调用已制备工具并比较原始结果。禁止让模型替代 AAC 解析、用当前输出生成金样或建立生产语法分支。

## 3. 技术栈

Spark Linux ARM64，Auto、预制 AACE SDK、Python 3 标准库。拟只写 `tests/m9/constraints/` 下的 `solver.at`、`cases.json`、`replay.py` 和 `test_constraints.py`。不增 Cargo 成员，不接入默认构建。模型与其输入用当前支持的整数、列表和记录表达，逐例生成的工程放 P。

## 4. 需求分析与背景调查

- [总览](../specs/overview.md) · [实例化与 CT](../specs/auto-ac/aac-instantiation-and-cte.md) · [Design 86 §2](../design/86-v06-typed-instances-and-task-lifetimes.md#instances) · [首批分工](../design/strategy/v06-m9-m13-delivery-roadmap.md#first)。核查基面 `0a8f688635`。依赖已归档的 [1509](../reports/plan-1509.md) 与 [1510](../reports/plan-1510.md)，和 1528、1529 可同时开展。
- [现有实现](../../aac/semantics/instances/instances_core.at)有 `decl_satisfies_spec`、`check_type_param_bounds` 和 `check_type_param_bounds_names`，涵盖名义约束与继承。[展开层](../../aac/semantics/instances/instances_expand.at)在创建表前检查需求。[驱动](../../tests/aac-syntax/semantic_driver.at)部分失败写 `0 0..0`，当前缺少精确位置时应记录缺口。
- [1364 原始七例](../../crates/auto-lang/test/cases/language/15_generics/record-templates.case.ad#L935)含组合、嵌套、交替、两个缺失约束、形似未声明和继承。1509 已核两条嵌套记录用例，尚不能证明混合调用的错误隔离。
- 遵循[分支规则](../design/strategy/v06-m9-m13-delivery-roadmap.md#isolation)。与 1520 性能负载错峰，不领取其实验父件。禁止更改 1526、Windows SDK、AAC、共享语料、主线实现和冻结清单。

## 5. 详细设计

1. 读取原始七例，每条保留 ID、源码原文、预期阶段和依据。以 `av.parity.1364.multi-bound-alternating-instances` 的三个 `choose` 为跨案锚点，按原文 UTF-8 字节区间、参数顺序和实际类型区分。另造变体，将 `type Beta as First, Second` 改为 `type Beta as Second`，保留同名方法。此时只有中间调用的第一个参数违反 First。单独运行两个合法调用时一并调整外层结果检查。
2. 原型以声明 ID 和槽位为准，返回成立、冲突、未决或超预算以及逐边依据。未知实参、继承环和耗尽保留路径，不允许上次成功、另一实例或同名方法补足证据。原型只接收显式提供的事实，不宣称实现自动推断、通用 trait 求解或新语言语义。
3. 分开执行普通 SDK 检查和运行、实例工作表观测、模型求解。保留错误阶段、诊断原文、位置、是否生成新产物。整份源码失败时不要求 AAC 输出部分成功表。缺少实例位置不能用模型位置代填。

### 规范增量

无。隔离原型不修改现行产品合同。复审后在[首批表](../design/strategy/v06-m9-m13-delivery-roadmap.md#first)登记结论、提交与剩余差距，正式接入另案。

## 6. 测试设计

全部未执行。按 [M8 SDK 指南](../guides/m8-aace-cli-and-sdk.md)在专树独立制备 CLI、校验可重建的 SDK 与前端身份。明确 CLI、SDK、源码、目标、权限和工具摘要，缺件具名停止。各轮用 P 下独立输出。拟新增以下入口，单测只读夹具与已准备结果，SDK 集成单列。向 1530 提交本案 cases.json、solver.at、replay.py 的复审版路径、摘要与重放方式。

```bash
python3 -B -m unittest discover -s tests/m9/constraints -p 'test_*.py'
python3 -B tests/m9/constraints/replay.py --cli "$CLI" --sdk "$SDK" --out "$P/replay"
```

驱动以 `"$CLI" --ace-impl=auto --sdk-root "$SDK" --cache-dir "$CACHE" check --project "$PROJ"` 检查。所有源例另以相同显式参数走 `run` 的 MIR 入口，正例核真实值，三个拒绝例和混合反例核首诊、无新 ABC、无 AAV 启动，再用 `build --project "$PROJ" --out "$FRESH/app.elf"` 核无新 ELF。每次用新目录，诊断轮观察子进程。仅 check 的 verify 路径不足以证明实例展开已拒绝。按 [1490 的工作表入口](../../tests/aac-gen1/examples/mir-hotspots/instances.py#L91)独立读 AAC 报告，单文件 inventory 为 `main`。不将工具启动失败记为语义拒绝。

| ID | 输入与独立断言 | 验收 |
|---|---|---|
| V-01 | 七例逐项跑。四个正例应得 42，交替实例各调用为 42、43、42。三个负例对照 resolve / `source.instances-bound`，分别核 First、Second、名义缺失。原始诊断与预期分列 | AC-01 |
| V-02 | 混合变体、调换独立调用顺序、恢复声明。模型只拒 Beta 置于第一槽的调用，核 UTF-8 原文跨度。合法子工程可运行，整体失败路径不写新 ABC，旧工作表不可误读 | AC-02 |
| V-03 | 将继承关系替换为缺边、循环和未知实参。预算设为足够、刚好及少一步。合法路径稳定，循环和不足不能成功。注入错槽、错调用位置和漏拒绝，比较器必须报错 | AC-02 |

新增自动用例逐项及新增测试包装计时，含子进程与清理均须 ≤10 s。单列显式制备和集成。原型未改产品模块，无新增固定组。若需改共享语义，停止越界写入并另案评估 `ace-aac-syntax`、`ace-aac-gen1` 与后端消费者。

## 7. 验收标准

- AC-01 · work　七例输入可追溯，真实检查和模型输出分列。逐例解释拒绝、诊断差异与缺失，零静默回落。
- AC-02 · work　V-02/03 的独立模型结论、依据和位置全部匹配。4 类状态保真，误接受或漏跑不能计通过。记录实测与设计差距，提交可复建样例及重放方法。
- AC-03 · review　独立在新目录重放 V-01～03，复核原文、真实调用、负控灵敏度、用时、告警和写入范围。交 1530 审定提交、路径及摘要。
- AC-04 · merge　E 后核采用决定、复验与独立复审状态，按实际影响合入批准的研究资产、归档及守卫清理。

## 8. 执行步骤

批准后从已核 `master` 建 `~/autostack/.wt/lang-1527/auto-lang`、`plan-1527-dev`。登记 `P="$HOME/autostack/plan-artifacts/plan-1527"` 的负责人、路径、用途和在途状态。主检出仅簿记。

- [ ] T-01 work · 核 §4 基面与工具，准备 `cases.json`、七例和混合变体的独立预期，V-01/02，AC-01。
- [ ] T-02 work · 接 T-01。实现 `solver.at` 的有界遍历与逐槽判据，V-02/03，AC-02。
- [ ] T-03 work · 接 T-01/02。实现 `replay.py`，分开执行模型与真实样例，V-01/02，AC-01/02。
- [ ] T-04 work · 接 T-03。完成 `test_constraints.py` 与 §6 验证，提交原型及静态语料，冻结重放方法，AC-01/02。
- [ ] T-05 review · 接 T-04。逐项独立复审，核定提交和 §9 记录，AC-03。E 前留在独立分支。
- [ ] T-06 merge · 接 T-05 及 E 后采用决定。重验差异，执行 AC-04。

## 9. 复审记录

2026-12-28 · `stage: new` · PLAN-1527 r1 · `outcome: pass`（编制）· `next: work` 待用户确认 §1～8。原型与验收均未执行。

### 2026-12-29 · 用户确认 r1

批准文本为 `0bdc9c67ec:docs/plans/1527-m9-spark-constraint-prototype.md` §1～8（blob `209fbeba77d2fa1a8ad2c6eadd77653d7474cdff`）。仅限 Spark 独立预研。Windows 1526 及 M8.5-C/D/E 独立推进，E 前保留专树，不合入、归档或替换产品。

`stage: work` · PLAN-1527 r1 · executing。Codex 已从共同基面 `0bdc9c67ec848a11f94d681a83409d5ed3782581` 分出 `plan-1527-dev`，独占 `~/autostack/.wt/lang-1527/auto-lang`。组内只读 `auto-down@ec81459e1b`、`auto-parser@58dfaa8437`。无链接，材料根 `P=~/autostack/plan-artifacts/plan-1527` 已登记。三案并行，各自准备 CLI 和 SDK，按 §8 追踪。

1510 SDK v1 只读核验后，复制五个工具与两个运行库到本案 `$P/prep/inputs`，七项 SHA-256 复核一致。在专树用 [共同制备步骤](../design/strategy/v06-m9-m13-delivery-roadmap.md#first)显式指定七份输入，重装 `$P/prep/sdk` 并独立验证，均退出 0，摘要 `2d33ca91844c6757880b4a3da26598b2d65101c4aa275ea4fafca555bf127bf7`。未借用 1520 或 1526 的制备件。

## 10. 待澄清事项

首批已确认采用单包、名义约束和单继承的研究范围。多重继承消歧、完整类型推断及产品诊断改动由后续 M9 设计负责人在正式接入前裁定。
