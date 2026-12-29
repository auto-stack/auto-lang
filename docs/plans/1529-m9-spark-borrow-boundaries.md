---
plan_id: PLAN-1529
status: executing
feature_name: m9-spark-borrow-boundaries
author: [Codex]
created_at: 2026-12-28
updated_at: 2026-12-29
plan_revision: 1
priority: P1
milestone: v0.6-M9
depends_on: [PLAN-1510, PLAN-1514]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac/aac-mir-lowering, auto-av/language-parity]
current_step: 0
total_steps: 6
---

# [PLAN-1529] M9 Spark 预研 · 移动、借用与跨挂起、跨线程边界

## 0. 变更摘要

r1 已确认，执行中。给同一资源在调用、挂起和线程交接时的合法与非法用法建立成对样本。只交独立模型、同源重放入口及差距记录。M8.5-E 前止于独立复审。

## 1. 目标

回答每个访问点谁持有值、借用何时结束、何时可以移动，以及失败或取消后谁负责最后释放。向 [1530](1530-m9-spark-fact-handoff.md) 提供能追溯到具体调用的输入和独立预期，供 M10 查询、M11 帧与 M12 任务交接设计使用。

## 2. 架构方案

从既有 Auto 作者语料取原文。一路走显式 AACE，另一路把人工标注的资源事件送入有限状态模型，各自对照事先登记的预期。模型只解释输入事件，不推导任意 Auto 源码的语义。模型成功不能补成编译器已确认的事实。

## 3. 技术栈

Spark Linux ARM64、Python 3 标准库、既有 Auto 语法与本案独立制备的 `m8-aace-cli` 和 SDK。拟新增文件均在 `tests/m9/borrows/`，不增加 Cargo 组。

## 4. 需求分析与背景调查

依据[规范总览](../specs/overview.md)、[Design 86 §2](../design/86-v06-typed-instances-and-task-lifetimes.md#instances)及[§4](../design/86-v06-typed-instances-and-task-lifetimes.md#lifetime)、[首批分工](../design/strategy/v06-m9-m13-delivery-roadmap.md#first)。已查 `master@0a8f688635`。1527、1528 与本案可独立推进，开工前核共同基面与语料差异。

- [1514](../reports/plan-1514.md) 在 Spark 验过 1338 的移动后重新初始化、异常清理与两个拒绝。重放取 [FROZEN_SOURCES](../../scripts/m8_b4_safety_amp_verify.py) 的原始输入，[AAC MIR](../specs/auto-ac/aac-mir-lowering.md) 的 [槽位校验](../../aac/mir/verify_base.at) 与前端检查所见不同。
- [1370](../reports/plan-1370.md) 与 [AV 规范](../specs/auto-av/language-parity.md) 记录同步借用后等待及异步捕获拒绝，460 例原生跳过、A2R 后端不支持。[AAC 驱动](../../tests/aac-syntax/semantic_driver.at) 存在 `source.closure-capture-unsupported 0 0..0` 路径。[AC Gen1 分类表](../../crates/auto-test-cases/src/ac_gen1.rs#L1622) 对 470 记录 Resolve 阶段的上述拒绝，AV 期望 Verify。须以 1510 的显式 CLI 逐例实测，保留阶段与位置差异。

## 5. 详细设计

1. `cases.json` 固定来源路径、用例 ID、原文及其摘要、UTF-8 半开字节范围、实参顺序、手工事件、预期值或首冲突及清理集合。分列历史 AV 预期、研究假设与产品已证范围。实测只写材料根。原文和预期由人核对，禁止从模型或本次输出回填。
2. 共用[泛型例](../../crates/auto-lang/test/cases/language/15_generics/record-templates.case.ad) `av.parity.1364.multi-bound-alternating-instances`。取 `main.at` 围栏内原文，保留末尾 LF，SHA-256 为 `b06a09cbee3de21eddf2760f2fa9f4173161a8677f54024859fdae2104bc394e`。三次 `choose` 调用为 `[453,465)`、`[478,490)`、`[503,515)`，分别对应 Alpha/Beta、Beta/Alpha、Alpha/Beta。逐次标注调用内只读、返回后仍可用的假设，不从结果倒推借用或纯度。
3. `model.py` 按资源及代次记录所有者、读者、独占者、最后使用、活帧、线程亲和与释放义务。带活动借用时阻止冲突移动或写入。取消与完成只允许一个终态，迟到访问须拒绝。缺少必要事实返回未决，禁止导出可安全转交的结论。
4. `replay.py` 核对输入后逐例区分准确命中、位置或阶段偏差、未支持、误接受、工具失败与未运行。向 1530 交复审核定的提交、上述三文件的 SHA-256、用例 ID 及重放命令，可由 Git 提取后独立跑模型。原始日志、缓存、SDK 和观测输出均不入库。采用决策仅更新路线对应行。

### 规范增量

无。只验证有限样本与人工给定的资源流，不改变语法、检查器、运行时、ABI、产品缓存或已发布的诊断约定。正式接入另案复审。

## 6. 测试设计

以下均未执行。按 [M8 指南](../guides/m8-aace-cli-and-sdk.md) 在专树显式制备并锁定工具、SDK、源码、锁文件及目标摘要。CLI 用 `cargo build --offline --locked -p auto-lang-ace-host --example m8-aace-cli`。以本案绝对路径指定 `CLI`、`SDK`，缺件退回制备。拟新增入口如下，分别使用空输出目录。

```bash
python3 -B tests/m9/borrows/replay.py --model --out "$P/model"
python3 -B tests/m9/borrows/replay.py --aac --cli "$CLI" --sdk "$SDK" --out "$P/aac"
```

后者在隔离目录对每个源例调用 `"$CLI" --ace-impl=auto --sdk-root "$SDK" --cache-dir "$CACHE" check --project "$PROJ"`，另以 `run` 观察 MIR 拒绝或 AAV 结果。记命令、首诊阶段、码、原始跨度、输出、调用及清理计数。禁止回落和隐式制备。日常新增单例及测试包装各计墙钟 ≤10 秒，制备、真实集成重放和清理单列。

| 用例 | 独立判据及反控 | 验收 |
|---|---|---|
| V-01 | 1364 原始结果 42，三调用人工期望 42、43、42。替换调用范围、颠倒第二次实参或混入旧摘要均拒收。末值相同不能证明三处绑定 | AC-01 |
| V-02 | 1338 移动后重置得 12，异常清理得 20，AAV 活分配归零。未重置读取在 MIR 报 `mir.use-after-move`，写不可变量在 check 报 `verify.immutable-write`，拒绝时无执行结果 | AC-02 |
| V-03 | [1086](../../crates/auto-lang/test/cases/language/12_ownership/borrows-moves.case.ad) 的 `mut-reborrow` 得 42，`mut-alias-rejected` 对同一值两次独占，AV 预期 `verify.mut-conflict`。核实际冲突操作及两个独占访问位置 | AC-02 |
| V-04 | [1370](../../crates/auto-lang/test/cases/language/17_async/tasks-actors.case.ad) 的 460 同步消费后等待，AV 预期 42。470 捕获借用闭包，AV 预期 `verify.closure-borrow-escape`，不得输出 `must-not-run`。当前 AACE 的不支持或零跨度分别登记 | AC-02 |
| V-05 | 仅模型。挂起前借用结束对照恢复后读取已失效局部。唯一所有者转交对照重复移动、跨线程使用主线程对象、亲和未知。交错完成与取消，旧代访问拒绝，每代恰好一次释放。漏放或重复释放应被检查器检出 | AC-03 |

## 7. 验收标准

- AC-01 work · 来源、摘要与有序实参可复核，V-01 反控全被识别，模型与观测分栏。
- AC-02 work · V-01～04 每个源例均有真实 AACE 记录，RACE 与旧 project.rs 调用为零。V-02 复现既有合同。其余差距保留原文和可复现原因，通用拒绝不计精准命中。误接受、既有合同回归、缺件或漏跑阻止交审。
- AC-03 work · V-05 的首冲突、活值和释放逐项符合预期，未决无正面授权。1530 能从固定提交独立重放。
- AC-04 review · 新目录复核 V-01～05、资源归属、未支持项、漏项与规范影响。锁定提交和摘要，E 前保留专树。
- AC-05 merge · E 后同步接管版重验差异并再复审。只合获准成果，另核受影响固定组并集及批量回归到期责任，归档并按守卫清理。

## 8. 执行步骤

确认后建 `~/autostack/.wt/lang-1529/auto-lang`、`plan-1529-dev`，登记 `P="$HOME/autostack/plan-artifacts/plan-1529"` 的负责人、用途和在途状态。禁用链接，1526 优先，与 1520 计量错峰，不读写两案材料、候选或工作区。主检出仅记计划进度。

- [ ] T-01 work · 核基面后编制 `cases.json`，独立复算 §5 来源和位置，V-01～05，AC-01。
- [ ] T-02 work · 接 T-01，建立 `model.py` 及 `replay.py --model`，跑 §6 首条和异常序列，V-01～05，AC-01、03。
- [ ] T-03 work · 接 T-02，扩展 `replay.py --aac`，按 §6 制备并重放真实源例，V-01～04，AC-02。
- [ ] T-04 work · 接 T-02、03，对照全部结果与反例，固化重放方法及 1530 交件，AC-01～03。
- [ ] T-05 review · 接 T-04，独立按 AC-04 审核，在 §9 记录，E 前止于 `reviewed`。
- [ ] T-06 merge · 接 T-05 及 M8.5-E 签收，按 AC-05 处理，正式语言能力另立实施案。

## 9. 复审记录

2026-12-28 · `stage: new` · PLAN-1529 r1 · `outcome: pass`（仅编制）· `next: work` 待用户确认。未建树、未制备、未执行验证。

### 2026-12-29 · 用户确认 r1

批准文本为 `0bdc9c67ec:docs/plans/1529-m9-spark-borrow-boundaries.md` §1～8（blob `8d0bcf2f8e8e986d602012b736e2c605f1e9dd39`）。仅限 Spark 独立预研。Windows 1526 及 M8.5-C/D/E 独立推进，E 前保留专树，不合入、归档或替换产品。

`stage: work` · PLAN-1529 r1 · executing。Codex 已从共同基面 `0bdc9c67ec848a11f94d681a83409d5ed3782581` 分出 `plan-1529-dev`，独占 `~/autostack/.wt/lang-1529/auto-lang`。组内只读 `auto-down@ec81459e1b`、`auto-parser@58dfaa8437`。无链接，材料根 `P=~/autostack/plan-artifacts/plan-1529` 已登记。三案并行，各自准备 CLI 和 SDK，按 §8 追踪。

1510 SDK v1 只读核验后，复制五个工具与两个运行库到本案 `$P/prep/inputs`，七项 SHA-256 复核一致。在专树用 [共同制备步骤](../design/strategy/v06-m9-m13-delivery-roadmap.md#first)显式指定七份输入，重装 `$P/prep/sdk` 并独立验证，均退出 0，摘要 `2d33ca91844c6757880b4a3da26598b2d65101c4aa275ea4fafca555bf127bf7`。未借用 1520 或 1526 的制备件。

## 10. 待澄清事项

T-03 由执行人核实当前 AACE 可观察的诊断与清理字段，不能观察的内容具名列出，保留原预期。若需要新增产品接口，交后续实施案决定。
