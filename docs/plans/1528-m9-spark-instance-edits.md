---
plan_id: PLAN-1528
status: executing
feature_name: m9-spark-instance-edits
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
affects: [auto-ac/aac-instantiation-and-cte, auto-ac/aac-incremental-driver]
current_step: 0
total_steps: 6
---

# [PLAN-1528] M9 Spark 预研 · 泛型实例身份与编辑失效

## 0. 变更摘要

r1 已确认，执行中。只在 Spark 独立分支新增 `tests/m9/edits/` 下的输入、预期、重放脚本和模型。保留全部既有源码、产品默认、语料及测试期望。不给 Windows 验收增加前置条件。

## 1. 目标

同一模板交替调用两个实例时，区分声明身份、签名、函数体和调用位置。回答一次编辑影响哪些读者，约束失败再恢复后是否会读到错误版本。

## 2. 架构方案

以同一份 Auto 原文驱动三条独立路径。AAC 工作表给出实例和调用的对应关系，显式 AACE SDK 执行给出可观察结果，测试模型依据实际读取项预测失效范围。分别记录预期、实测和未覆盖项。

## 3. 技术栈

Spark Linux ARM64，当前 Auto 语法、Python 3 标准库、显式制备的 `m8-aace-cli` 和本案离线 SDK。无新 Cargo 组，不依赖其他计划的工具或缓存。

## 4. 需求分析与背景调查

依据[总览](../specs/overview.md)、[Design 86 §2](../design/86-v06-typed-instances-and-task-lifetimes.md#instances)、[第一批](../design/strategy/v06-m9-m13-delivery-roadmap.md#first)、[实例身份](../specs/auto-ac/aac-instantiation-and-cte.md)与[增量读集](../specs/auto-ac/aac-incremental-driver.md)。承接已交 1509 的嵌套约束和 1510 的 SDK。与 1527、1529 平行，只共用已入库原文。

- 编制基面 `0a8f688635`。[template_identities 与 key_parts_for](../../aac/semantics/instances/instances_core.at)分别计算逻辑标识、签名和体版本，完整实例键包含三者及有序实参。[run_instance_pass](../../aac/semantics/instances/instances_expand.at)先核约束再写 `TEMPLATE / INSTANCE / CALL`。
- [语义驱动](../../tests/aac-syntax/semantic_driver.at)的 `project_tail` 在显式实例模式走专门分支，部分约束失败只报 `0 0..0`。[CLI](../../crates/auto-lang-ace-host/examples/m8-aace-cli.rs)的 `run_aac_compile` 清环境重启 AAC。重开目录、同键或模型复用均不能证明编译器命中缓存。

## 5. 详细设计

1. 拟新增 `cases.json`，从[1364 语料](../../crates/auto-lang/test/cases/language/15_generics/record-templates.case.ad)提取 `av.parity.1364.multi-bound-alternating-instances` 的 `main.at`。UTF-8 保留末尾 LF，582 B，SHA-256 `b06a09cbee3de21eddf2760f2fa9f4173161a8677f54024859fdae2104bc394e`。三次调用的原文半开字节范围为 `453..465 / 478..490 / 503..515`，实参依次为 Alpha,Beta、Beta,Alpha、Alpha,Beta。编辑后按原文字节重新定位。
2. 拟新增 `replay.py`。每次编辑从原文派生，在同一项目重开与独立干净目录分别重放，逐轮单独输出。核 SDK 清单和工具摘要。核工作表的版本、模块、实参、唯一实例、每处 CALL 的键及原文切片，再核 SDK 诊断或运行值。不得复用旧表解释新失败。
3. 拟新增 `model.py`。按读集区分只读签名、读取函数体、查询既有或缺失的名义实现、读取位置。每步以全量重算核对增量结果，另核实际重算的读者集合。模型不从 AAC 输出反推预期。失败不发布成功值，恢复须重查负依赖。
4. 向 [1530](1530-m9-spark-fact-handoff.md) 交复审核定提交与文件摘要。可用 `git show <提交>:tests/m9/edits/cases.json` 读原文路径、Case ID、编辑和静态断言，再按同一提交读取原文、`tests/m9/edits/{model,replay}.py` 重新生成。实测摘要写 §9，原始报告留在本案材料根。路线仅更新本案状态。

### 规范增量

无。研究模型不接入产品，不改变实例键、诊断、缓存或公开契约。正式采用另案评审。

## 6. 测试设计

全部待执行。按 [SDK 指南 §3](../guides/m8-aace-cli-and-sdk.md)在本案显式制备，所有路径替换为本案绝对路径，记录源码、锁、工具和前端身份。拟由 T-02～04 提供以下命令，缺件报制备失败，测试内不构建。

```bash
python3 -B -m unittest discover -s tests/m9/edits -p 'test_*.py' -v
python3 -B tests/m9/edits/replay.py --sdk "$SDK" --cli "$CLI" --root "$P/replay"
```

重放器在各项目目录运行 [AAC 实例入口](../../tests/aac-gen1/examples/mir-hotspots/instances.py) `env -i A2X_RT_BUDGET=536870912 AAC1047_PROJECT="$PROJ" AAC1047_PACKAGE=app AAC1047_INVENTORY=main AAC1047_OUTPUT="$REPORT" AAC1047_TYPED=1 AAC1048_INSTANCES=1 AAC1048_WORKSHEET="$SHEET" "$SDK/bin/aac1053-compile.exe"`。另跑 `"$CLI" --ace-impl=auto --sdk-root "$SDK" --cache-dir "$CACHE" run --package app --project "$PROJ"`，核 `race_invocations=0`、`project_rs_invocations=0`、实际 AACE 调用及返回记录。

| ID | 编辑与独立判据 |
|---|---|
| V-01 | 原文应有一个 choose 模板、两个实例、三处调用，首尾同键且与中间不同。源码推算为 42、43、42，SDK 应返回 `i32:42` 且零存活分配。只在首个 let x 声明前插入 LF，三处位置各加一，版本和键不变。 |
| V-02 | 只给 choose 返回式加一，体和两个完整键变，签名不变，原断言分支返回 0。另从原文给 choose 增加未使用的 `pad int` 并在三处补 0，签名和完整键变，体不变，返回 42。两次逻辑标识均不变。模型只读签名者仅在后者重算。 |
| V-03 | 移除 Beta 对 First 的声明，保留方法和 Second。仅第二处不满足 First，模型保留首尾合法事实，整体拒绝，AAC 核 `resolve/source.instances-bound` 及原因，无成功表、ABC 或执行值。零跨度记定位缺口。恢复声明后重新求解，值、表及调用位置回到 V-01。 |
| V-04 | 将首尾键之一替换成中间键、漏掉重复调用、错配体版本、沿用旧跨度或在失败后喂入旧成功表，逐项验证变异生效且判定失败。无模板 `fn main() int { return 42 }` 应无工作表且仍能运行。 |

## 7. 验收标准

- AC-01 · work　V-01～03 两路真实观测可追到同一输入，干净与重开逐项核对。已有诊断或能力差距保留最小反例，不能计作符合预期。缺实跑、错误接受或串用旧结果不通过。
- AC-02 · work　V-01～04 模型结果与独立预期一致，检查器拒绝全部变异。新用例及新增测试包装逐项计时含子进程和清理，每项 ≤10 秒。制备、运行、排除及未验分列。
- AC-03 · review　独立复核冻结提交、身份、原始输出、负控、遗漏、告警和规范影响，在新目录重放并核 1530 可从提交重建输入。
- AC-04 · merge　M8.5-E 通过后在接管基面重放并独立复审差异，只合获准研究成果，核批量回归责任、归档和守卫清理。

## 8. 执行步骤

确认后依[隔离规则](../design/strategy/v06-m9-m13-delivery-roadmap.md#isolation)建 `~/autostack/.wt/lang-1528/auto-lang`、`plan-1528-dev`。登记 `P="$HOME/autostack/plan-artifacts/plan-1528"` 的负责人、用途和在途状态。避开 1520 独占计量及 1526 验证，不改双方工作区、冻结件或收据。

- [ ] T-01 work · 核同批基面与 §4 差异，独立制备 §6 工具，冻结 `tests/m9/edits/cases.json` 和原文字节，V-01～03，AC-01。
- [ ] T-02 work · 接 T-01。在同目录实现 `replay.py`，以 §6 第二条命令追踪表和 SDK 两路，V-01～03，AC-01。
- [ ] T-03 work · 接 T-01 的原文及预期冻结，静态模型不依赖工具制备成功。实现 `model.py` 和 `test_model.py`，以 §6 第一条命令核重算与恢复，V-01～03，AC-02。
- [ ] T-04 work · 接 T-02、03。补 `test_replay.py` 反控，运行 §6 两命令，核计时和交件，V-01～04，AC-01、02。
- [ ] T-05 review · 接 T-04。同树冻结写入，独立核 AC-03，§9 记录结论。E 前最多到 reviewed，保留专树及登记。
- [ ] T-06 merge · 接 T-05 通过及 E 签收。按 AC-04 核验、取舍与收尾，产品变更另案。

## 9. 复审记录

2026-12-28 · `stage: new` · PLAN-1528 r1 · `outcome: pass`（仅编制）。仅静态核对源码和原文，未建树、制备、实施或测试。待用户确认本版 §4～8 后 `next: work`。

### 2026-12-29 · 用户确认 r1

批准文本为 `0bdc9c67ec:docs/plans/1528-m9-spark-instance-edits.md` §1～8（blob `ad4d89899473ef13dccdec440f1c5d3b1bcf52eb`）。仅限 Spark 独立预研。Windows 1526 及 M8.5-C/D/E 独立推进，E 前保留专树，不合入、归档或替换产品。

`stage: work` · PLAN-1528 r1 · executing。Codex 已从共同基面 `0bdc9c67ec848a11f94d681a83409d5ed3782581` 分出 `plan-1528-dev`，独占 `~/autostack/.wt/lang-1528/auto-lang`。组内只读 `auto-down@ec81459e1b`、`auto-parser@58dfaa8437`。无链接，材料根 `P=~/autostack/plan-artifacts/plan-1528` 已登记。三案并行，各自准备 CLI 和 SDK，按 §8 追踪。

1510 SDK v1 只读核验后，复制五个工具与两个运行库到本案 `$P/prep/inputs`，七项 SHA-256 复核一致。在专树用 [共同制备步骤](../design/strategy/v06-m9-m13-delivery-roadmap.md#first)显式指定七份输入，重装 `$P/prep/sdk` 并独立验证，均退出 0，摘要 `2d33ca91844c6757880b4a3da26598b2d65101c4aa275ea4fafca555bf127bf7`。未借用 1520 或 1526 的制备件。

## 10. 待澄清事项

T-01 负责人核对同批选定版本的 SDK 与 AAC 来源。若无法独立制备，记录缺件并暂停真实重放，仍可完成静态模型。诊断或语义差异交正式 M9 负责人裁决，保留原预期。
