---
plan_id: PLAN-1527
status: reviewed
feature_name: m9-spark-constraint-prototype
author: [Codex]
created_at: 2026-12-28
updated_at: 2026-12-30
plan_revision: 1
priority: P1
milestone: v0.6-M9
depends_on: [PLAN-1509, PLAN-1510]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac/aac-instantiation-and-cte]
current_step: 5
total_steps: 6
---

# [PLAN-1527] M9 预研 · 泛型约束求解与调用点诊断

## 0. 变更摘要

r1 预研已独立复审通过。用现有 Auto 语法实现一个有限的名义约束求解原型，逐个调用对照真实 AAC。交 [1530](1530-m9-spark-fact-handoff.md) 可重放的约束事实和反例。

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

执行记录见 §9。按 [M8 SDK 指南](../guides/m8-aace-cli-and-sdk.md)在专树独立制备 CLI、校验可重建的 SDK 与前端身份。明确 CLI、SDK、源码、目标、权限和工具摘要，缺件具名停止。各轮用 P 下独立输出。拟新增以下入口，单测只读夹具与已准备结果，SDK 集成单列。向 1530 提交本案 cases.json、solver.at、replay.py 的复审版路径、摘要与重放方式。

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

- [✅] T-01 work · 核 §4 基面与工具，准备 `cases.json`、七例和混合变体的独立预期，V-01/02，AC-01。
- [✅] T-02 work · 接 T-01。实现 `solver.at` 的有界遍历与逐槽判据，V-02/03，AC-02。
- [✅] T-03 work · 接 T-01/02。实现 `replay.py`，分开执行模型与真实样例，V-01/02，AC-01/02。
- [✅] T-04 work · 接 T-03。完成 `test_constraints.py` 与 §6 验证，提交原型及静态语料，冻结重放方法，AC-01/02。
- [✅] T-05 review · 接 T-04。逐项独立复审，核定提交和 §9 记录，AC-03。E 前留在独立分支。
- [ ] T-06 merge · 接 T-05 及 E 后采用决定。重验差异，执行 AC-04。

## 9. 复审记录

2026-12-28 · `stage: new` · PLAN-1527 r1 · `outcome: pass`（编制）· `next: work` 待用户确认 §1～8。原型与验收均未执行。

### 2026-12-29 · 用户确认 r1

批准文本为 `0bdc9c67ec:docs/plans/1527-m9-spark-constraint-prototype.md` §1～8（blob `209fbeba77d2fa1a8ad2c6eadd77653d7474cdff`）。仅限 Spark 独立预研。Windows 1526 及 M8.5-C/D/E 独立推进，E 前保留专树，不合入、归档或替换产品。

`stage: work` · PLAN-1527 r1 · executing。Codex 已从共同基面 `0bdc9c67ec848a11f94d681a83409d5ed3782581` 分出 `plan-1527-dev`，独占 `~/autostack/.wt/lang-1527/auto-lang`。组内只读 `auto-down@ec81459e1b`、`auto-parser@58dfaa8437`。无链接，材料根 `P=~/autostack/plan-artifacts/plan-1527` 已登记。三案并行，各自准备 CLI 和 SDK，按 §8 追踪。

1510 SDK v1 只读核验后，复制五个工具与两个运行库到本案 `$P/prep/inputs`，七项 SHA-256 复核一致。在专树用 [共同制备步骤](../design/strategy/v06-m9-m13-delivery-roadmap.md#first)显式指定七份输入，重装 `$P/prep/sdk` 并独立验证，均退出 0，摘要 `2d33ca91844c6757880b4a3da26598b2d65101c4aa275ea4fafca555bf127bf7`。未借用 1520 或 1526 的制备件。

### 2026-12-29 · Spark 专树工作交接

2026-12-29 · `stage: work` · r1 · `outcome: pass` T-01～04 / AC-01～02 · `next: review`。基面 `0bdc9c67ec848a11f94d681a83409d5ed3782581`，`~/autostack/.wt/lang-1527/auto-lang` 的 `plan-1527-dev@6a81dfe50f38f04d8866aca1fd47181844d1812d`（仅 `tests/m9/constraints/` 四文件），兄弟 auto-down `ec81459e1b`、auto-parser `58dfaa8437`。专树 clean，`git diff --cached --check` 通过。无生产路径、默认行为、语法、既有语料和固定组变动，未运行 Cargo 组。T-05 独立复审未做，T-06 等 E 后决定。

- 制备见总案并发调度。dev CLI（初构 60.80 s；依赖 sha2 单包优化重编 17.46 s，均沿用现有依赖警告）SHA-256 `02a04a1b9c63de6228f6b63e328a43a000efe52e701cd0074db9ae8b3cd64e1a`，SDK 0.6.0-m8.1 组装/验证 0.50/0.10 s，`sdk_digest=2d33ca91844c6757880b4a3da26598b2d65101c4aa275ea4fafca555bf127bf7`。SDK 取 PLAN-1510 静态 Gen2 (PLAN-1508)；另将 PLAN-1509 独立核过的 `~/autostack/plan-artifacts/plan-1509/gen1-release/aac1053-compile.exe` 只读复制到 `$P/prep/gen1-1509`（SHA-256 `e535daf14b81834c011eea463b6b8960e6b68c60c89a3f3e6403d04d27f53a75`），仅额外对照嵌套两例，未注入 SDK。
- 专树根执行 §6 两命令，`P=$HOME/autostack/plan-artifacts/plan-1527`、`CLI=$PWD/target/debug/examples/m8-aace-cli`、`SDK=$P/prep/sdk`、`TMPDIR=$P/tmp`、`AUTO_PLAN_ARTIFACTS=$P`、`ACE_LINUX_ELF_LINKER="$(rustc --print sysroot)/lib/rustlib/aarch64-unknown-linux-gnu/bin/gcc-ld/ld.lld"`，`ulimit -s 32768`，各轮换新 `--out`。需 strace。输出保留在 P 待复审，清理未执行，判据与计时在落盘和回收子进程后取。Python 单元 9/9，退出 0，单独发现 0.011069137 s，用例约 0.002 s，独立进程包装 0.052934474 s。另跑显式集成 12/12 程序、7/7 纯模型控制，退出 0，制备核验及发现 0.095867122 s，含进程启动和退出总 6.468051527 s，三路独立目录并发，定向检查无统一组排队。全部自动用例与包装均 ≤10 s，无跳过。按下表顺序列实测秒数。
- `test_constraints.Constraints.test_` 前缀，anchor_and_recovery 0.000528951、missed_rejection 0.000260307、missing_call 0.000205922、moved_rejection 0.000182963、no_false_diagnostic 0.000224099、original_coverage 0.000174786、slot_codec 0.000207571、wrong_location 0.000185090、wrong_slot 0.000167330。
- `cases.json` 原七例按顺序（compose、nested、alternating、first missing、second missing、lookalike、inherited）0.820578 / 1.273453 / 1.862989 / 1.136584 / 1.192505 / 1.196779 / 1.660278。mixed、swapped、legal-x、legal-z、restored 分别 1.948492 / 1.899243 / 0.917389 / 0.873383 / 1.791532。ample、exact、short、missing-edge、cycle、unknown、cycle-at-bound 分别 0.250458 / 0.232408 / 0.239055 / 0.247291 / 0.227903 / 0.250153 / 0.249601。
- V-01～03 用 Auto 求解 21 处调用/类型引用共 40 个槽，另跑 7 组继承图（含目标在环中），四状态及遍历路径齐全，结论限定手填的单包事实，最多两槽、两项名义声明、单父，每槽三边。首版 List 复用探针在旧 SDK AAV 报 `av.trap.unsupported`，改为无损整型 ID/路径，保留遍历及断言。首轮完整重放 4.82 s 红，错误是手写 mixed 与 swapped 的第二槽 Alpha 路径漏列 Second，依据原文 `U has Second` 与 `Alpha as First, Second` 修正为 First → Second，加独立证据一致性断言，重放 7.22 s 后最终轮如上。
- 1510 SDK `check` 全 12 例只达 `aac.pending-work/1`。真实 `run` 的组合、两条隔离合法调用均得 42。三个原反例及 mixed、swapped，`run` 和 `build` 均 rc=1、`resolve/source.instances-bound`，类型/约束分别 SecondOnly/First、Plain/Second、Lookalike/First、Beta/First ×2。每个诊断轮 strace 仅见 CLI → AAC，无 AAV/桥、无新 ABC/ELF；独立工作表拒绝轮无新表；AAC 位置均 `0..0`，模型只将混合与换序冲突定位于 [471,483)、[460,472) 的槽 1。位置不能用模型代填。
- 交替原文与恢复版工作表 2 实例 3 调用，`run` rc=3、19 步 AAV `av.trap.unsupported`，同字节码 `build --verify-run` 实际退出 42，原文 guard 联合核 42、43、42。两条嵌套例 1510 MIR 分别 `hir.unsupported 0 423..433`、`type.unresolved 0 195..213`，继承例工作表仅 3 行 TYPE。额外 1509 Gen1 直编 + SDK AAV 各得 42。以上是具名产品差距，未计成 SDK 全绿。E 后换接管基面须重测。
- 1530 取审定实现提交的 `tests/m9/constraints/{cases.json,solver.at,replay.py}`，保持同目录，在拥有原始 1364 语料的仓根用 §6 显式集成命令加 `--anchor-only`（不需 1509 对照）。`<out>/facts.json` 的 `cases[0]` 提供 `sha256,module,calls[{span,args,slice,value,slots,bounds,...}],check,run,build,worksheet,value_observation,gaps`；value 是原文 guard 的独立预期，模型只求解 slots。三文件 SHA-256 顺序如下。

```text
5c52cb101f23ee0be658630efe6d1e1fcebeb4c3378c8d28440a6a1a46194998  tests/m9/constraints/cases.json
45a30c175a4a60fec2ee967f85f103a2c15a79645e3b221e79e63de018cfba6d  tests/m9/constraints/solver.at
614605eccec66d63a4d0b59d62ae9a884f1f5ce1bc1699f7c7f0ff3b74593d7b  tests/m9/constraints/replay.py
```

`stage: work` · PLAN-1527 r1 · `outcome: pass`（预研取证）· `execution_done` · 冻结 `6a81dfe50f38f04d8866aca1fd47181844d1812d`。已知产品差距不计语义通过。规范增量为空，`next: review`。

### 2026-12-29 · 独立复审 · 67013b4bfb

`stage: review` · PLAN-1527 r1 · `review_scope: final` · `outcome: pass`。复审人 Codex 独立上下文 `review_1527`，基面 `0bdc9c67ec`，`reviewed_commit` 为 `6a81dfe50f38f04d8866aca1fd47181844d1812d`。正式记录见专树文档提交 `git show 67013b4bfbe0a354592823ea45e40b8ef33449d1:docs/reviews/plan-1527.md`。

AC-01～03 通过。单测 9/9 用时 0.051839176 s，集成 12+7 例 6.986971064 s，Git 导出锚点 1.971810937 s。错读槽、提前接受环均被检出。保留泛型嵌套、零跨度及 AAV 异常。规范无增量。保留分支与材料，T-06 等 M8.5-E 后的采用决定与复验。

### 2026-12-30 · M8.5-E 后在原专树复验

r1 · `stage: work` · `outcome: pass`（仅预研）。原专树合入 `v0.6-M8.5`（`8fa5460e5f`），双父保留原复审与签收历史，无冲突。组内 `auto-parser@ec94e23571`、`auto-down@ec81459e1b`。沿用 §9 环境，`D="$P/post-e"`，`SDK="$D/sdk"`。按[首批复验记录](../design/strategy/v06-m9-m13-delivery-roadmap.md#post-e)离线重建 CLI 28.86 s，复核 1510 签收输入并用 E 源重组 SDK 0.52 s，校验通过。旧包与重组包分列。无产品代码改动，构建仅既有告警。

- 同步 `65b15f1b55`。复验提交 `3b8c7c3649c83ff58fb3df064b30637bfd246922` 更新 `replay.py` 的输入锁及来源标签，增加 CLI 校验，沿用求解器、语料与预期。旧脚本拒绝重组包（0.075677 s）。新版拒绝错误 CLI、A 原包（0.086435/0.122533 s），均退出 1。
- `python3 -B "$P/time_units.py"` 跑 §6 单测 9/9（0.052488 s）。§6 集成增加 `--gen1 "$P/prep/gen1-1509"`，新 CLI 配原包和旧脚本 6.989336 s，配重组包和新脚本 `--out "$D/recheck"` 6.897245 s（准备与发现 0.090753 s，最长单例 2.186964 s）。两轮各 12 个程序、7 个图反控，均退出 0，无排除。比对 31 份收据、21 次调用与 7 个反控用时 0.015961 s，行为无差异。`D/recheck/facts.json` SHA-256 `decc7ae889c43c4940dde34c7202a7c94c722cf240edd78ed00e6d71fcf6837d`。
- 仅第二处调用不满足约束时，实际位置仍为 `0..0`。交替实例 AAV 第 19 步中止，原生得 42。两条嵌套样本仍在 SDK 的 MIR 路径失败，独立 1509 Gen1 各得 42。保留 D-1527-01、D-1528-01。 E 标签的[语义驱动](../../tests/aac-syntax/semantic_driver.at#L996)在收到带消息的约束错误时直接输出 `0 0..0 resolve`。后续需核实例需求能否携带原始调用范围至诊断入口。

`stage: review` · r1 · `review_scope: final` · `outcome: pass`。独立复审 `review_e1527` 核 AC-01～03，审定上列复验提交。见专树 `git show f184a29439bc95c49e5a18e8bae0a1cff9f0d46d:docs/reviews/plan-1527.md`。单元 9/9 用时 0.038333 s，12+7 集成 7.157443 s，四件 Git 导出锚点 1.990657 s，三项工具错配和三项模型变异均检出。规范无增量。保留专树与登记，T-06 待采用决定。

## 10. 待澄清事项

首批已确认采用单包、名义约束和单继承的研究范围。多重继承消歧、完整类型推断及产品诊断改动由后续 M9 设计负责人在正式接入前裁定。
