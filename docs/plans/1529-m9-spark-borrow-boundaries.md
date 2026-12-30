---
plan_id: PLAN-1529
status: reviewed
feature_name: m9-spark-borrow-boundaries
author: [Codex]
created_at: 2026-12-28
updated_at: 2026-12-30
plan_revision: 1
priority: P1
milestone: v0.6-M9
depends_on: [PLAN-1510, PLAN-1514]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac/aac-mir-lowering, auto-av/language-parity]
current_step: 5
total_steps: 6
---

# [PLAN-1529] M9 Spark 预研 · 移动、借用与跨挂起、跨线程边界

## 0. 变更摘要

r1 预研已独立复审通过。给同一资源在调用、挂起和线程交接时的合法与非法用法建立成对样本。只交独立模型、同源重放入口及差距记录。M8.5-E 前止于独立复审。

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

执行记录见 §9。按 [M8 指南](../guides/m8-aace-cli-and-sdk.md) 在专树显式制备并锁定工具、SDK、源码、锁文件及目标摘要。CLI 用 `cargo build --offline --locked -p auto-lang-ace-host --example m8-aace-cli`。以本案绝对路径指定 `CLI`、`SDK`，缺件退回制备。拟新增入口如下，分别使用空输出目录。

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

- [✅] T-01 work · 核基面后编制 `cases.json`，独立复算 §5 来源和位置，V-01～05，AC-01。
- [✅] T-02 work · 接 T-01，建立 `model.py` 及 `replay.py --model`，跑 §6 首条和异常序列，V-01～05，AC-01、03。
- [✅] T-03 work · 接 T-02，扩展 `replay.py --aac`，按 §6 制备并重放真实源例，V-01～04，AC-02。
- [✅] T-04 work · 接 T-02、03，对照全部结果与反例，固化重放方法及 1530 交件，AC-01～03。
- [✅] T-05 review · 接 T-04，独立按 AC-04 审核，在 §9 记录，E 前止于 `reviewed`。
- [ ] T-06 merge · 接 T-05 及 M8.5-E 签收，按 AC-05 处理，正式语言能力另立实施案。

## 9. 复审记录

2026-12-28 · `stage: new` · PLAN-1529 r1 · `outcome: pass`（仅编制）· `next: work` 待用户确认。未建树、未制备、未执行验证。

### 2026-12-29 · 用户确认 r1

批准文本为 `0bdc9c67ec:docs/plans/1529-m9-spark-borrow-boundaries.md` §1～8（blob `8d0bcf2f8e8e986d602012b736e2c605f1e9dd39`）。仅限 Spark 独立预研。Windows 1526 及 M8.5-C/D/E 独立推进，E 前保留专树，不合入、归档或替换产品。

`stage: work` · PLAN-1529 r1 · executing。Codex 已从共同基面 `0bdc9c67ec848a11f94d681a83409d5ed3782581` 分出 `plan-1529-dev`，独占 `~/autostack/.wt/lang-1529/auto-lang`。组内只读 `auto-down@ec81459e1b`、`auto-parser@58dfaa8437`。无链接，材料根 `P=~/autostack/plan-artifacts/plan-1529` 已登记。三案并行，各自准备 CLI 和 SDK，按 §8 追踪。

1510 SDK v1 只读核验后，复制五个工具与两个运行库到本案 `$P/prep/inputs`，七项 SHA-256 复核一致。在专树用 [共同制备步骤](../design/strategy/v06-m9-m13-delivery-roadmap.md#first)显式指定七份输入，重装 `$P/prep/sdk` 并独立验证，均退出 0，摘要 `2d33ca91844c6757880b4a3da26598b2d65101c4aa275ea4fafca555bf127bf7`。未借用 1520 或 1526 的制备件。

### 2026-12-29 · Spark 专树工作交接

`stage: work` · r1 · T-01～04、AC-01～03 · `outcome: pass`（预研）· `next: review`。基面与组内依赖同上，`plan-1529-dev@781252d930f20b50d4b07a6e7e0481aecb166fd8` 仅新增 `tests/m9/borrows/` 下三个文件，专树 clean，`git diff 0bdc9c67ec..HEAD --check` 通过。静态输入 `cases.json` 命中全局 `*.json` 忽略，按本案计划显式纳入，未改忽略规则。无规范增量。当前只验证手工事件与可重放差距，未向产品发布借用或纯度。T-05 独立审查待办，T-06 在 E 后另行决定。

| 1530 可从上述提交读取的文件 | SHA-256 |
|---|---|
| `cases.json` | `01f53f97bdc739e7be255ccaf359e0cdca1955b3771be4905296bc89d8ddeec5` |
| `model.py` | `a83efc1790b235760a5ef4dfb3ab8657769caac50662ed5ecac8121778ad0e3c` |
| `replay.py` | `929e7c6df681bfcd9f041c4888b704939dc80d13070f177ecfaad25d4b95e50d` |

制备及定向验证遵 §6。组内 CLI dev 初编 60.72 s，保留依赖已有 warning。按共同配方 `CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=4 RUSTC_WRAPPER= cargo --config 'profile.dev.package.sha2.opt-level=2' build --offline --locked -p auto-lang-ace-host --example m8-aace-cli` 重编 18.14 s，SDK 组装及验证各 0.50、0.11 s，均退出 0。显式 `CLI="$PWD/target/debug/examples/m8-aace-cli"` 为 `02a04a1b9c63de6228f6b63e328a43a000efe52e701cd0074db9ae8b3cd64e1a`，源 `4dfee58734678fb35125d8401422583c1ac3f02f6a2ab8bfe0d74c75a01f5a1a`，Cargo.lock `95d3482696657d4b1765097b9acde232acb82606bac400c739f704a893d90cf1`，`SDK="$P/prep/sdk"` 同上。入口校验制备件，不隐式构建。仅定向执行，未运行统一组。运行前确认 1520 处于功能探测，避开正式计量及 1526，低优先级串行，无额外资源等待。专树运行 `export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp"`、`ulimit -s 32768` 及 §6 两命令，复验须用新目录。

| 核查 | 执行与结果 | 发现 s | 主体 s | 总墙钟 s |
|---|---|---:|---:|---:|
| `--model` | 22/22、反控 6/6 | .021545 | .000876 | .068930 |
| `--aac` | 9/9 源、check/run 18/18、直接 SDK AAV 复核 5/5，零漏跑 | .022282 | 3.781556 | 3.853536 |
| `git show <SHA>:tests/m9/borrows/<file>` 三件导出，在共同源码根用 `python3 -B <导出目录>/replay.py --model --out "$P/model-export"` | 全部结果逐条相同 | 未分计 | 未分计 | .053759 |
| 缺 CLI、将 CLI 换成 SDK AAV | 两者均在出件前 `PREPARATION_REQUIRED`，无编译 | 未分计 | 未分计 | .081233 / .069800 |

主体含输入与工具核对，墙钟另含进程起停与报告落盘。证据按在途保护，清理未执行。最初定向全样本探测所得产品差距保留如下，脚本初版两入口 0.06/3.61 s，加入严格制备件和差距识别后记录上表。P 下 `model/report.json` 与 `aac/report.json` 分列，均可按用例 `id` 读取。1364 模型 `rows[0].calls` 含 `span, args, types, expected, access, returned`，静态 `cases[0].source` 存原文，三次 42/43/42 为独立假设，AACE 无成功授权。

| 源例 ID | 模型 μs | AACE 合计 s | check 与 run 原始观察 |
|---|---:|---:|---|
| av.parity.1364.multi-bound-alternating-instances | 251.80 | .539523 | `aac.pending-work/1` 的 CLI 位置 0..0，原始 PENDING 为 290..317。MIR 出 1918 B，AAV 19 步 TRAP `av.trap.unsupported` |
| s1338_move_reinit | 21.62 | .428963 | clean，12，AAV 22 步 |
| s1338_try_finally_cleanup | 15.92 | .436554 | clean，20，AAV 28 步 |
| s1338_neg_use_after_move | 11.82 | .380175 | check clean，run MIR 路径 `mir.use-after-move`，原始无阶段，CLI 显示 semantic，44..143 宽于人工操作 132..141 |
| s1338_neg_immutable_write | 8.02 | .321088 | 两者均 verify `verify.immutable-write`，35..36 定位左值，完整赋值 35..41 |
| av.parity.1086.mut-reborrow | 77.17 | .470088 | `hir.mutability` 36..49，run 42 |
| av.parity.1086.mut-alias-rejected | 46.91 | .351469 | 两者 verify `verify.mut-conflict`，首次独占 114..119，冲突于第二次 121..126 |
| av.parity.1370.async-borrow-consumed-before-wait | 46.86 | .454217 | `bind.unresolved` 115..120，MIR 出 794 B，AAV 0 步 REJECT `abc.decode.opcode` |
| av.parity.1370.async-borrow-capture-rejects | 30.48 | .343333 | `bind.unresolved` 119..124，run resolve `source.closure-capture-unsupported` 0..0，未命中 AV 的 verify 精确判据。未生成 ABC，无 AAV 调用或 must-not-run 输出 |

18 条 CLI 收据均显式 auto，RACE/project.rs 各 0，AACE 共 23 次。5 份 ABC 按 SHA 复核后用本案 SDK `bin/aav <ABC> - 1000000` 重放各自结果和退出状态，全部 `LIVE_ALLOCS=0` 且 `MN-COLL allocs=frees`，不据此推断逐资源释放。编译拒绝时不产生 ABC、执行值或 AAV 调用。两条有 ABC 的 AV 缺口经独立执行重现，判为未支持，不计语义通过，具体缺失操作仍待产品定位。无编译器逐点借用、释放次数、纯度事实。E 后按新工具重验。

V-05 各序列逐项核首冲突、后续拒绝、活帧、终态及释放，未知缺证不授权。按 `cases.json` 中 `traces` 次序单例 μs 为 ended-before-suspend 7.84，expired-on-resume 7.55，shared-blocks-move-write 11.14，exclusive-blocks-move-write 8.93，suspend-with-borrow 5.81，transfer 5.25，move-twice 5.23，wrong-thread 5.81，unknown-thread 5.31，missing-resource 2.85，cancel-wins 6.08，completion-wins 4.86，reuse-after-cancel 7.87。六个拒控 span、args、types、digest、missing-drop、double-drop 各为 55.09、40.29、36.99、30.51、49.15、53.09 μs。两入口及新增单例均低于 10 s。

`stage: work` · PLAN-1529 r1 · `outcome: pass`（预研取证）· `execution_done` · 冻结 `781252d930f20b50d4b07a6e7e0481aecb166fd8`。已知产品差距不计语义通过。规范增量为空，`next: review`。

### 2026-12-29 · 独立复审 · 16ed0c1f3a

`stage: review` · PLAN-1529 r1 · `review_scope: final` · `outcome: needs_fix`。复审人 Codex 独立上下文 `review_1529`，基面 `0bdc9c67ec`，`reviewed_commit` 为 `781252d930f20b50d4b07a6e7e0481aecb166fd8`。正式记录见专树文档提交 `git show 16ed0c1f3a6b0a19d72c36897fd0ebafb8bd49ca:docs/reviews/plan-1529.md`。

AC-03/04 发现 F-01。模型 22+6 用时 0.059818155 s，9×2 CLI 及 5 次 AAV 3.718579426 s，Git 导出 0.058556311 s。追加反例在第二实参缺失时出现部分借用，后续清理被拒。拒绝须保持原有读者、独占与最后使用记录。 暂停给 1530 交件，先修复、冻结并重新独立复审。

### 2026-12-29 · 首轮复审与 F-01 修复

`stage: review` · r1 · `needs_fix` · 复审记录 `16ed0c1f3a6b0a19d72c36897fd0ebafb8bd49ca:docs/reviews/plan-1529.md`。F-01 阻断 AC-03、AC-04。对 `781252d930` 的 1364 用例只给 `new a@1 main any let`、`call 0`、`finish main complete` 三步，缺失第二实参时已将第一实参写成在借用且最后使用为 1，额外报 `[2,"borrow-active"]` 并阻止释放。原反控只测单资源缺证。

`stage: work` · r1 · repair 1 · T-02/04、AC-03 · `outcome: pass` · `next: review`。原树 `plan-1529-dev@89c6f29aa2c8848274262d8f4430a7bb2a3ba4b4`，基面与依赖同上。一次多实参操作在有限模型副本上完成借入、结束和回读，全部成功后才提交状态。首例仅拒绝 `[1,"unknown-resource"]`，未决、无调用，a 的最后使用仍为 None，正常完成并释放一次。另以首参已有读者、第二实参有独占或同名读者，逐项比对拒绝前后全部状态，再解除原借用并成功重试和释放。

`R="$P/repair-1"`，同 §6 `python3 -B tests/m9/borrows/replay.py --model --out "$R/fixed"`。修复前新增反控真红（退出 1，0.07 s，`failed call retained its first argument`）。修复后专树 22/22 + 9/9，发现 0.021348 s、主体 0.001245 s、墙钟 0.068918 s。按新提交导出三件到 `$R/git` 重放，22 行与修复前合法样本除时间外逐项一致，9 反控全通过，发现 0.020937 s、主体 0.001268 s、墙钟 0.068616 s，含提取与核对 0.076383 s。新增 missing-second、mut-conflict-second、duplicate-handle-second 各 32.13、73.87、67.61 μs，导出分别 26.22、73.63、68.08 μs。两遍最长单例分别为 1364 的 312.94、325.36 μs，均低于 10 s。无排除、构建、额外资源等待或清理，仅模型与内置反控变更。原文、CLI、SDK 和 AAC 执行逻辑未变，复用首轮 18 条 CLI 及 5 份 ABC 复核，不计本轮新执行。专树 clean，差异格式检查通过。

供再审的三件 SHA-256 分别为 `cases.json` `01f53f97bdc739e7be255ccaf359e0cdca1955b3771be4905296bc89d8ddeec5`、`model.py` `4bb127fcc3d3a600917e993fa16a8af5ac95c3441b7ed9389fc91b63c2533320`、`replay.py` `255264af09130980fe4c722f04e40ee70c5eb5eba81261e266ce2f24119a7a17`。无规范增量，T-05 独立再审通过后方可供 1530 使用。

### 2026-12-29 · 独立复审 · a9a2198343

`stage: review` · PLAN-1529 r1 · `review_scope: final` · `outcome: pass`。复审人 Codex 独立上下文 `review_1529`，基面 `0bdc9c67ec`，`reviewed_commit` 为 `89c6f29aa2c8848274262d8f4430a7bb2a3ba4b4`。正式记录见专树文档提交 `git show a9a2198343326a12e1584b033992064525c18f46:docs/reviews/plan-1529.md`。

F-01 已关闭，AC-01～04 通过。22+9 模型 0.047011621 s，Git 导出 0.045270334 s，额外 6 组 0.000896059 s。源与采集逻辑不变，复用首轮 18 条 CLI 和 5 次 AAV。规范无增量。保留分支与材料，T-06 等 M8.5-E 后的采用决定与复验。

### 2026-12-30 · M8.5-E 后在原专树复验

r1 · `stage: work` · `outcome: pass`（仅预研）。原专树合入 `v0.6-M8.5`（`8fa5460e5f`），双父保留原复审与签收历史，无冲突。组内 `auto-parser@ec94e23571`、`auto-down@ec81459e1b`。沿用 §9 环境，`D="$P/post-e"`，`SDK="$D/sdk"`。按[首批复验记录](../design/strategy/v06-m9-m13-delivery-roadmap.md#post-e)离线重建 CLI 28.69 s，复核 1510 签收输入并用 E 源重组 SDK 0.53 s，校验通过。旧包与重组包分列。无产品代码改动，构建仅既有告警。

- 同步 `2d68783dc1`，复验提交 `c65faf209cbbaf0d531156b003044dfa9cda6179` 仅改 `replay.py` 的工具、清单和源码身份检查。旧脚本拒绝新 SDK、新 CLI 加 A 原包（0.07/0.12 s）。新版拒绝旧 SDK、错 CLI、清单追加 LF、错误或缺失目标。辅助目标反控首次传空样例触发 KeyError，改用真实样例后验证目标拒绝。
- §6 两命令分别用 `--out "$D/final/model"` 和 `--out "$D/final/aac"`。22 例和 9 项反控本树、Git 导出各 0.04 s。AAC 预核 0.014135 s，主体 3.741562 s，整命令 3.78 s。均退出 0，无排除。9 源、18 次 CLI、23 次 AACE、5 份 ABC，零回落。辅助比对首次误要求路径变化后进程内存统计完全相等，改变参数总长 6 字节复现分配与释放各增 12。五份 ABC 与原诊断均保持，零存活。
- 1338 四项原合同复现。1364 仍第 19 步中止，1086 合法再借用检查报错但运行得 42，1370 等待前消费仍在 ABC 解码时失败，捕获拒绝未达到期望诊断。保留 D-1528-01、D-1529-01，不据模型推断产品已给出借用事实。

`stage: review` · r1 · `review_scope: final` · `outcome: pass`。独立复审 `review_e1529` 核 AC-01～04，审定上列复验提交。见专树 `git show 763ed5ec93663d1d6b652d85a1db06fa2ec7c2bc:docs/reviews/plan-1529.md`。另核 AC-05 的复验部分。模型 22+9 用时 0.070921 s，真实集成 3.749570 s，Git 取件新旧分别 0.046361/0.046215 s。24 项目标变异和 9 项 F-01 反控均命中。AAV 命令及 ABC 参数等长后五例计数一致。规范无增量。保留专树与登记，T-06 待采用决定。

## 10. 待澄清事项

T-03 由执行人核实当前 AACE 可观察的诊断与清理字段，不能观察的内容具名列出，保留原预期。若需要新增产品接口，交后续实施案决定。
