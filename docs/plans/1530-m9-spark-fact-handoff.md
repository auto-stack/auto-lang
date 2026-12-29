---
plan_id: PLAN-1530
status: executing
feature_name: m9-spark-fact-handoff
author: [Codex]
created_at: 2026-12-28
updated_at: 2026-12-29
plan_revision: 1
priority: P1
milestone: v0.6-M9
depends_on: [PLAN-1527, PLAN-1528, PLAN-1529]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac/aac-instantiation-and-cte, auto-ac/aac-incremental-driver, auto-ac/aac-complete-semantics]
current_step: 0
total_steps: 6
---

# [PLAN-1530] M9 预研 · 具体实例向 M10 提供可核验的事实

## 0. 变更摘要

r1 已确认，三份输入通过独立复审，Spark 执行中。首批收尾只验证一个只读消费者能否区分已确定、失败、缺失和失效的事实，并交付接管后的重放清单。首批前三案分别通过独立复审后才启动本案。无须等它们合回主线。

## 1. 目标

给定同一调用的约束、实例版本、借用和效果，判断哪些查询可以回答，何时必须重新检查。只读签名和允许编译期求值的条件分别定义。目标是让下游知道缺少哪一项证据，不从执行成功推定纯度或借用安全。

## 2. 架构方案

以 [Design 42 §8.1](../design/42-semantic-metadata-inference-and-comptime.md#amp-m9-m10) 与 [Design 86 §2～3](../design/86-v06-typed-instances-and-task-lifetimes.md#instances) 为依据。三个独立提交提供静态样例和各自的模型，1530 负责对齐原文、重新执行并将结果分为模型推断和当前编译器观测。新建测试专用读取器，纯度作为有来源的显式输入。不给编译器、缓存和语言增加接口。

## 3. 技术栈

Spark Linux ARM64，Python 3 标准库、当前 Auto、独立制备的 AAC、AAV、显式 AACE CLI。只新增 `tests/m9/facts/` 下的 `sources.json`、`queries.json`、`consume.py`、`replay.py` 与 `test_facts.py`，不修改三个上游案。

## 4. 需求分析与背景调查

- [规范总览](../specs/overview.md) · [首批路线](../design/strategy/v06-m9-m13-delivery-roadmap.md#first) · [实例化和 CT](../specs/auto-ac/aac-instantiation-and-cte.md) · [增量读取](../specs/auto-ac/aac-incremental-driver.md) · [控制效果分类](../specs/auto-ac/aac-complete-semantics.md)。编制时核 `0a8f688635`。短路表达式右侧的 `CTL-LAZY` 分类不能说明整个函数为纯。
- [1527](1527-m9-spark-constraint-prototype.md) 给逐槽约束，[1528](1528-m9-spark-instance-edits.md) 给版本、调用位置和失效预测，[1529](1529-m9-spark-borrow-boundaries.md) 给人工资源流与观测边界。以各案 §9 复审核定的提交和输入摘要为依赖，不能取分支最新值或读取其他计划的临时输出。
- [1514](../reports/plan-1514.md) 已在 M8 区分静态展开、AAV 执行和脚本读取持久化结果。[现有入口](../../scripts/m8_b4_safety_amp_verify.py) 的 `run_sdk_aav_cte` 可验证权限和步数拒绝。尚未证明 M9 的实例事实已供真实反射读取。
- 遵循[隔离约束](../design/strategy/v06-m9-m13-delivery-roadmap.md#isolation)。不消费或修改 1520/1526 产物，不改 Windows 输入、默认实现、SDK 格式和认证。M10 正式生成、公开语义查询和通用效果推断均在范围外。

## 5. 详细设计

1. `sources.json` 锁三个经审提交、允许读取的 Git 普通文件、相对路径及内容摘要。用 `git show <完整提交>:<已核文件>` 领取各案 `cases.json`、必要原文与模型到本案 P，核类型与摘要再按原命令适配重放。明确拒绝路径逃逸、链接、错版本、重复或丢失记录。无上游材料目录依赖。
2. 对齐[1364 交替实例](../../crates/auto-lang/test/cases/language/15_generics/record-templates.case.ad#L1043)的 `main.at`（582 B，保留末尾 LF）。以源码摘要、模块、UTF-8 半开字节范围、有序实参关联三次调用。前后两处同实例不同位置。版本、目标、证据来源和工具身份另列。重算原文切片并核对每项来源，拒绝按行号或名称合并。编辑后须重新定位，不继承旧调用授权。
3. `consume.py` 按请求声明读取项。有效且可见的签名可回答签名查询。需要求值时再核函数体、效果、借用、目标、权限和预算。缺一项时给出阻止该请求的原因。错误、未决和预算耗尽不得变成纯或无借用。即使值可以复用，也重新核当前位置和权限。模型假设只能在模型结果中生效。
4. 复用 1514 的三条真实 AAV 语料独立做控制。观察现有执行器的行为，禁止将其记作新读取器已实际接入 AAV。按可采用、需改写和缺证三类报告各案结论、仍缺的编译器能力及 E 后重放顺序。

### 规范增量

无。测试模型只交接已核样例，保留 AMP L0～L2 范围。更新首批路线状态，正式发布事实、反射和生成由后续实施案分别审查。

## 6. 测试设计

全部未执行。按 [M8 SDK 指南](../guides/m8-aace-cli-and-sdk.md)显式制备本案 CLI 和离线 SDK，核实际路径、目标、锁、五模块和工具摘要。拟提供以下入口，日常单测不构建。拟新增自动用例及测试包装各自计时，含子进程、清理均 ≤10 s。制备与集成开销另列。

```bash
python3 -B -m unittest discover -s tests/m9/facts -p 'test_*.py' -v
python3 -B tests/m9/facts/replay.py --sources tests/m9/facts/sources.json --out "$P/replay" --cli "$CLI" --sdk "$SDK"
```

| ID | 输入与独立判据 | 验收 |
|---|---|---|
| V-01 | 在无上游暂存目录的环境重建 1527～1529 锚点，要求两个实例、三处调用，求值预期 42、43、42。交换第二处实参、错用第一处跨度、删一行、替换提交或文件分别拒绝 | AC-01 |
| V-02 | 明确给出已决纯、借用安全的模型正例。逐个改为冲突、未知、过期、错目标、缺权限、预算耗尽。合法的签名读取与需要更多事实的求值分开判定。把模型纯度标为实际观测须被检出 | AC-02 |
| V-03 | 只改体、只移调用、撤掉 Beta 的 First 后恢复、缓存后撤销权限。核实际读取集合、失效原因与新位置。失效或未决时没有成功发布或外部调用，修复后与干净重算一致 | AC-02 |
| V-04 | 从 `FROZEN_SOURCES` 取 `samp_cte_ok`、`samp_cte_foreign`、`samp_cte_fuel_loop`，经 `run_sdk_aac` 得各自 ABC，再 `"$SDK/bin/aav" cte-eval "$ABC" - strict`，循环例追加 2000。依次核退出 0、`i32:42` 且步骤数大于 0，退出 3 与 `cte.foreign-forbidden`、退出 2 与 `av.resource.instr-steps`。核零外调、零存活分配 | AC-03 |

## 7. 验收标准

- AC-01 · work　V-01 关联无歧义，负控各自命中正确原因，凭冻结提交可从零重建。上游缺失、中途改变或版本不一致不得报通过。
- AC-02 · work　V-02/03 的模型结论可重算。对真实 AAC 缺失的证据显式报未决，禁止拿人工标注替代，负例无错误授权。
- AC-03 · work　V-04 经实际工具验证，保留首败、重放和未覆盖项。预研仅运行本案脚本、显式集成与三个定版模型，不改固定组。正式接入另案按触面复核 ace-aac-gen1、ace-aac-incremental、ace-comptime 和下游实际消费者。交正式 M9 与 M10 的逐项复验表。
- AC-04 · review　独立核对三个冻结提交、工具身份、运行路径、诊断、反控、耗时、失败与规范影响，换新目录重放。
- AC-05 · merge　E 后按实际采用范围同步、重验并独立复审。仅合获准资产，核固定组及整十交付批量责任，完成归档和守卫清理。

## 8. 执行步骤

仅在确认且三案审定提交可领取后从已核主线建 `~/autostack/.wt/lang-1530/auto-lang`、`plan-1530-dev`，登记 `P="$HOME/autostack/plan-artifacts/plan-1530"` 的 owner、用途和在途状态。主检出仅做计划簿记。

- [ ] T-01 work · 核依赖与提交，冻结 `sources.json`、`queries.json` 和原文核对表，V-01～03，AC-01/02。
- [ ] T-02 work · 接 T-01。实现 `replay.py` 的输入核对和三案重放，V-01，AC-01。
- [ ] T-03 work · 接 T-02。实现 `consume.py`、`test_facts.py` 和状态反例，V-02/03，AC-02。
- [ ] T-04 work · 接 T-03。补显式 AAV 对照并完整运行 §6，汇总接管后的逐项决策，V-01～04，AC-01～03。
- [ ] T-05 review · 接 T-04。独立复审并登记 AC-04，E 前最多到 reviewed。
- [ ] T-06 merge · 接 T-05 和 E 签收。按 AC-05 核取舍与复验，未经确认不推广产品功能。

## 9. 复审记录

2026-12-28 · `stage: new` · PLAN-1530 r1 · `outcome: pass`（仅编制）· `next: work` 待用户确认和前三案独立复审通过。未建树，未验证。

### 2026-12-29 · 用户确认 r1

批准文本为 `0bdc9c67ec:docs/plans/1530-m9-spark-fact-handoff.md` §1～8（blob `2ef7ceae729dbc22b0528b82ba25579dd761afc7`）。仅限 Spark 独立预研。Windows 1526 及 M8.5-C/D/E 独立推进，E 前保留专树，不合入、归档或替换产品。

本案保留 `drafting`。待 1527、1528、1529 分别达到 `reviewed`，才可领取审定提交、建树及执行 T-01。用户已批准该顺序，无需重复确认。

### 2026-12-29 · T-01 启动

`stage: work` · PLAN-1530 r1 · executing。主线 `7c38e53483` 已记录 1527、1528、1529 全部独立复审通过。1529 首审的 F-01 由 `89c6f29aa2` 修复，再审通过后才建树。领取以下审定的代码提交，不以分支或复审文档作为代码源。

| 上游 | 审定代码 | 复审文档所在提交 |
|---|---|---|
| 1527 | `6a81dfe50f38f04d8866aca1fd47181844d1812d` | `67013b4bfb` |
| 1528 | `f7331789d7440cac9eb75185ac6d713293ad0e2e` | `457af4d379` |
| 1529 | `89c6f29aa2c8848274262d8f4430a7bb2a3ba4b4` | `a9a2198343` |

Codex 使用 `~/autostack/.wt/lang-1530/auto-lang` 的 `plan-1530-dev`，沿用共同基面 `0bdc9c67ec848a11f94d681a83409d5ed3782581`（到审批提交仅文档差异），兄弟 `auto-parser@58dfaa8437`、`auto-down@ec81459e1b`。无链接，`P=~/autostack/plan-artifacts/plan-1530` 已独立登记。按共同制备步骤另核 1510 工具和库，七项 SHA 一致，显式打包 0.49 s，独立校验 0.11 s。SDK 摘要 `2d33ca91844c6757880b4a3da26598b2d65101c4aa275ea4fafca555bf127bf7`。与 1520、1526 分离。

## 10. 待澄清事项

执行人须在 T-01 确认三份输入是否来自相容语义基面。若调用或工具身份无法对应，先由相应上游补齐或重放，禁止猜测配对。是否向产品提供查询接口留待 E 后正式设计。
