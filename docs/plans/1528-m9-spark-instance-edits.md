---
plan_id: PLAN-1528
status: reviewed
feature_name: m9-spark-instance-edits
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
affects: [auto-ac/aac-instantiation-and-cte, auto-ac/aac-incremental-driver]
current_step: 5
total_steps: 6
---

# [PLAN-1528] M9 Spark 预研 · 泛型实例身份与编辑失效

## 0. 变更摘要

r1 预研已独立复审通过。只在 Spark 独立分支新增 `tests/m9/edits/` 下的输入、预期、重放脚本和模型。保留全部既有源码、产品默认、语料及测试期望。不给 Windows 验收增加前置条件。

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

执行记录见 §9。按 [SDK 指南 §3](../guides/m8-aace-cli-and-sdk.md)在本案显式制备，所有路径替换为本案绝对路径，记录源码、锁、工具和前端身份。拟由 T-02～04 提供以下命令，缺件报制备失败，测试内不构建。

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

- [✅] T-01 work · 核同批基面与 §4 差异，独立制备 §6 工具，冻结 `tests/m9/edits/cases.json` 和原文字节，V-01～03，AC-01。
- [✅] T-02 work · 接 T-01。在同目录实现 `replay.py`，以 §6 第二条命令追踪表和 SDK 两路，V-01～03，AC-01。
- [✅] T-03 work · 接 T-01 的原文及预期冻结，静态模型不依赖工具制备成功。实现 `model.py` 和 `test_model.py`，以 §6 第一条命令核重算与恢复，V-01～03，AC-02。
- [✅] T-04 work · 接 T-02、03。补 `test_replay.py` 反控，运行 §6 两命令，核计时和交件，V-01～04，AC-01、02。
- [✅] T-05 review · 接 T-04。同树冻结写入，独立核 AC-03，§9 记录结论。E 前最多到 reviewed，保留专树及登记。
- [ ] T-06 merge · 接 T-05 通过及 E 签收。按 AC-04 核验、取舍与收尾，产品变更另案。

## 9. 复审记录

2026-12-28 · `stage: new` · PLAN-1528 r1 · `outcome: pass`（仅编制）。仅静态核对源码和原文，未建树、制备、实施或测试。待用户确认本版 §4～8 后 `next: work`。

### 2026-12-29 · 用户确认 r1

批准文本为 `0bdc9c67ec:docs/plans/1528-m9-spark-instance-edits.md` §1～8（blob `ad4d89899473ef13dccdec440f1c5d3b1bcf52eb`）。仅限 Spark 独立预研。Windows 1526 及 M8.5-C/D/E 独立推进，E 前保留专树，不合入、归档或替换产品。

`stage: work` · PLAN-1528 r1 · executing。Codex 已从共同基面 `0bdc9c67ec848a11f94d681a83409d5ed3782581` 分出 `plan-1528-dev`，独占 `~/autostack/.wt/lang-1528/auto-lang`。组内只读 `auto-down@ec81459e1b`、`auto-parser@58dfaa8437`。无链接，材料根 `P=~/autostack/plan-artifacts/plan-1528` 已登记。三案并行，各自准备 CLI 和 SDK，按 §8 追踪。

1510 SDK v1 只读核验后，复制五个工具与两个运行库到本案 `$P/prep/inputs`，七项 SHA-256 复核一致。在专树用 [共同制备步骤](../design/strategy/v06-m9-m13-delivery-roadmap.md#first)显式指定七份输入，重装 `$P/prep/sdk` 并独立验证，均退出 0，摘要 `2d33ca91844c6757880b4a3da26598b2d65101c4aa275ea4fafca555bf127bf7`。未借用 1520 或 1526 的制备件。

### 2026-12-29 · Spark 专树工作交接

2026-12-29 · stage work · r1 · T-01～04 / AC-01～02 取证完成 · next T-05。仅限 Spark 预研。基面 0bdc9c67ec848a11f94d681a83409d5ed3782581，与 0a8f688635 比较 docs 外零差。专树 ~/autostack/.wt/lang-1528/auto-lang · plan-1528-dev · f7331789d7440cac9eb75185ac6d713293ad0e2e，新增 tests/m9/edits/ 五文件，git diff --check 零错，状态净。兄弟 auto-parser@58dfaa8437、auto-down@ec81459e1b，Cargo.lock SHA256 95d3482696657d4b1765097b9acde232acb82606bac400c739f704a893d90cf1。原文 SHA、半开跨度见 §5。

独立 P=~/autostack/plan-artifacts/plan-1528，CLI=$PWD/target/debug/examples/m8-aace-cli，SDK=$P/prep/sdk，TMPDIR=$P/tmp，AUTO_PLAN_ARTIFACTS=$P。主调度制备。dev、offline、locked，cargo build -p auto-lang-ace-host --example m8-aace-cli 初建 60.15s，单轮原 CLI 约 2.2s，同档增量 --config 'profile.dev.package.sha2.opt-level=2' 复用 Cargo.toml 日常 sha2 档 17.76s，CLI SHA256 02a04a1b9c63de6228f6b63e328a43a000efe52e701cd0074db9ae8b3cd64e1a。仅既有 Cargo 依赖告警（含 unused workspace dependency、ace-core、auto-host-runtime 等），新增 5 文件无编译告警。核 1510 冻结件，显式独立重装 Linux ARM64 离线 SDK、验证 0.50/0.09s，SDK 2d33ca91844c6757880b4a3da26598b2d65101c4aa275ea4fafca555bf127bf7，前端 4721173dc13c1efd2df0b1aea64bd333e00a701471c263273a5c24536a8c3129，AAC be0b106a54592d8f0175ae7f58c47ca3d1679d9c2d87078e1c75ff1b815a7122。五工具按清单核验。无产品、SDK 格式、Windows 候选变更。

执行 §6 原两命令，无跳过或排除。单元 11/11 通过，含进程共 0.036153153s。unittest 框架正文报告 0.002s，发现和清理未单独计时。逐项计时含 setup/cleanup。

- test_model.DependencyTests.test_negative_dependency_and_recovery 0.000532778s、test_original_and_shift 0.000188274s、test_signature_reader 0.000149876s、test_source_and_plain_control 0.000168803s。
- test_replay.ReceiptTests.test_gap_is_not_success 0.000066545s、test_no_publication 0.000038994s。
- test_replay.WorksheetTests.test_dropped_duplicate 0.000193620s、test_old_spans 0.000162643s、test_stale_sheet 0.000164707s、test_wrong_body 0.000161716s、test_wrong_instance 0.000148403s。变异确实发生且按预期被拒绝。

显式集成 replay 退出 0 指重放与分栏判定完成。两路并行，路内串行。7×2 组运行、14 份 AAC 报告（12 份类型、2 份约束拒绝）、10 张有模板的实例工作表、14 次 CLI。V-01～04 同目录重开与干净逐项一致，含子进程总墙钟 2.841555849s，脚本 2.809101216s。重开/干净各轮秒数，base 0.402690/0.403244、shift 0.423463/0.424814、body 0.426139/0.433003、signature 0.450560/0.424373、missing 0.268565/0.251886、restore 0.412158/0.440090、plain 0.188263/0.193859。全程 0 RACE、0 project.rs，拒绝时 AACE 1 次，其他 AACE 2 次。P 下按案留存，不另做清理。仅本案定向，无固定组或统一回归。

- 工作表按字节解析。base 2 个不同键、3 处调用，首尾同键，仅移位三处 +1 未改键，体、签名分改只改对应版本和完整键，三版共 6 键。missing 两路均准确拒绝，resolve / source.instances-bound，type argument `Beta` does not satisfy `First`，无成功表、ABC、运行值。0 0..0 是真实定位缺口。模型仅第二处失效，42/null/42，Beta as First 负依赖入读集，不发布整体值。恢复重算后与原结果相同。只读签名者仅签名改动重算，模型各步与独立重算匹配。重开不能证明编译器缓存命中。
- **运行缺口保留**。原文首测 CLI run rc3 / AAV exit2 av.trap.unsupported，live=0，ABC 1918B。重放 base、shift、body、signature、restore 各两次仍 TRAP，步数 19、19、21、21、19，无执行值，不能记为 42/42/0/42/42 通过。plain 两路无表并正常返回 i32:42。明细 $P/replay/facts.json，SHA256 31810f26af72db496af2707fa8e2244d4f023833ea7441d8706fd461d3899e55。最小复现如下。改成 fn get(a A) 正常 i32:42。

```auto
type A { n int
 fn value() int { return .n } }
fn get<T>(a T) int { return a.value() }
fn main() int { let a = A { n: 42 }
 let x = get(a)
 return get(a) }
```

额外独立 native 集成对照在 P/native-control.py，未纳入日常脚本。命令 CLI 与 §6 相同前缀，run 后另用 build --package app --project "$PROJ" --linker "$ACE_LINUX_ELF_LINKER" --verify-run --out "$P/native/$CASE/app.elf"。10 组逐一核两路 ABC SHA 相同、零回落，全部原生退出值与 verify_run_result 一致。总 5.72s。base 42 0.611260s、body 0 0.613884s、signature 42 0.633343s、shift 42 0.643709s、restore 42 0.639858s、最小反例 repeated_generic 42 0.440132s（AAV 第 12 步 trap）、具体参数 repeated_method 42 0.395631s、仅单次 choose(a,b) 42 0.540615s、仅单次 choose(b,a) 43 0.515132s、三处分别用新记录 fresh_all 42 0.671179s。后四项 AAV 与 native 值一致。严禁以原生结果代填 AAV。

1530 取上述提交直接 git show 导出四项，按下列 SHA256 核验。实际从 P/export 提取原文及上述三文件后，在同基面 checkout 执行 python3 -B "$P/export/edits/replay.py" --repo "$P/export" --sdk "$SDK" --cli "$CLI" --root "$P/from-git"。共 2.82s，除秒数外输出逐项一致。输出 <root>/facts.json 中 cases.base、shift、body、signature、missing、restore、plain 含 module、sha256、calls、model、worksheet、sdk。calls.value 仅模型。主机依赖 cwd/scripts/m8_sdk_package.py 及其导入。无需读取上游 P。

```text
595032909dbbe2978a3da2f2c1e4f2ea680637207dcf8d263eb48cefab33bbb7  tests/m9/edits/cases.json
8513880238dd12684a4a645f3ca5456f74ff3c5e4a6dccc2afcad8dad9edd739  tests/m9/edits/model.py
0f641a678a5d47a85a6301f8b97041b1546d46e7e3368ac993fb79849fd9fff2  tests/m9/edits/replay.py
be2bfd5877ed661293ec6e124f35a252fe6e071f5dbf74716f765983793f17b7  crates/auto-lang/test/cases/language/15_generics/record-templates.case.ad
```

`stage: work` · PLAN-1528 r1 · `outcome: pass`（预研取证）· `execution_done` · 冻结 `f7331789d7440cac9eb75185ac6d713293ad0e2e`。已知产品差距不计语义通过。规范增量为空，`next: review`。

### 2026-12-29 · 独立复审 · 457af4d379

`stage: review` · PLAN-1528 r1 · `review_scope: final` · `outcome: pass`。复审人 Codex 独立上下文 `review_1528`，基面 `0bdc9c67ec`，`reviewed_commit` 为 `f7331789d7440cac9eb75185ac6d713293ad0e2e`。正式记录见专树文档提交 `git show 457af4d3799f44e4ab976325ffb8be92c59f605c:docs/reviews/plan-1528.md`。

AC-01～03 通过。单测 11/11 用时 0.037128341 s，7×2 重放 2.722351186 s，Git 导出四件重放 2.754464696 s。补验七个变异及缺件，泛型 12 步触发异常，具体类型得 42。零跨度及 AAV 差距保留。规范无增量。保留分支与材料，T-06 等 M8.5-E 后的采用决定与复验。

### 2026-12-30 · M8.5-E 后在原专树复验

r1 · `stage: work` · `outcome: pass`（仅预研）。原专树合入 `v0.6-M8.5`（`8fa5460e5f`），双父保留原复审与签收历史，无冲突。组内 `auto-parser@ec94e23571`、`auto-down@ec81459e1b`。沿用 §9 环境，`D="$P/post-e"`，`SDK="$D/sdk"`。按[首批复验记录](../design/strategy/v06-m9-m13-delivery-roadmap.md#post-e)离线重建 CLI 28.95 s，复核 1510 签收输入并用 E 源重组 SDK 0.52 s，校验通过。旧包与重组包分列。无产品代码改动，构建仅既有告警。

- 同步提交 `0478566180`，复验提交 `ad2ea38388b60f2b7744760e35abee795fc08dbf` 只更新 `cases.json` 的 SDK 摘要。E CLI 与 A 原包跑旧脚本 2.88 s，新旧脚本各错配一次 SDK 均按预期退出 1（0.13/0.14 s）。§6 单元 11/11（0.03 s）。原树和 Git 四件导出各跑 7×2 路（各 2.79 s），退出 0，无排除。除计时外结果相同。`D/e-replay/facts.json` SHA-256 `acc47354692cd791d3285803706fd862990afc81378302cfe96a9509b132d795`。编辑与恢复结果维持，未证明真实缓存命中。
- `python3 -B "$D/native-control.py"` 复核上述十组同 ABC 对照，5.83 s。原例原生 42、AAV 第 19 步中止，最小泛型例第 12 步中止，具体参数例第 15 步得 42。混合拒绝仍报 `0..0`。

#### D-1528-01 · 重复调用的参数所有权

用上节最小源码和仅将 `fn get<T>(a T)` 改为 `fn get(a A)` 的对照，各取 run、build 两路的 `s.abc`，核字节与收据一致。按 [ABC 解码](../../aav/core/abc_decode.at#L715)读类型表、签名、槽及调用，两个版本都从主调槽 0（类型 9）连续两次传同一实参，中间无重建。两份 ABC 的第 9、10 号类型分别是同一 `m.t14` 的 Record 与 RecordView。

| 样本 | ABC SHA-256 | get 形参与首槽 | AAV 指令预算 11 / 12 / 15 |
|---|---|---|---|
| 泛型 | `7514ac17491885b85e4700c76ea569973a8b4d2cc8ec7666244b5708add817c6` | 9，Record | 步数耗尽 / 第 12 步 unsupported / 同前 |
| 具体 | `0a2d26429e5fa5e18296fd05f286fb2e9da852de2f5648240a93a30fbc9dac98` | 10，RecordView | 步数耗尽 / 步数耗尽 / 42 |

`python3 -B "$D/abc-inspect/read.py"`（脚本 SHA-256 `e04b3305e6b1612f2ea26be5701456f9205ac32eadb0d03b9890640af1740f43`）解码并运行六次 `"$SDK/bin/aav" "$ABC" - "$LIMIT"`，0.06 s，均零存活。按 [AAV 所有权分类](../../aav/core/exec.at#L875)和[调用传参](../../aav/core/exec.at#L1467)推演，泛型版首调时实参、形参均为所有权类型，清空槽 0。具体版形参是视图，保留原槽。第 12 步对应第二次进入 `value` 后[读取字段](../../aav/core/exec.at#L2218)。这是对照与代码推断，未直接观测运行时槽。优先核实例化后非 `move` 形参到 ABC 的转换，同时验证显式移动与原生路径。尚未判定所有后端的责任或修复产品。

`stage: review` · r1 · `review_scope: final` · `outcome: pass`。独立复审 `review_e1528` 核 AC-01～03，审定上列复验提交。见专树 `git show 2d58ec9aa84b23ad79a7c7d42a58e3a16029a06a:docs/reviews/plan-1528.md`。另核 AC-04 的重放部分。单元 11/11 用时 0.037725 s，7×2 重放 2.737075 s，Git 导出 2.711763 s，旧锁 2.814604 s。12 项变异、4 项制备反控、10 份 ELF 和两版最小 ABC 及 6 次预算探测均复核。规范无增量。保留专树与登记，T-06 待采用决定。

#### 追加对照 · 显式移动

`python3 -B "$D/move-controls/probe.py"`（SHA-256 `27cef10026aa524899e6cf1efb54379dca8ee111c9faa54875fb0b18fa4636d6`）取最小例，交叉变换具体/泛型、有无显式 `move`，一次/两次调用（一次版去掉 `let x = get(a)`）。8 组各跑一次 CLI run、build --verify-run，共 3.33 s。独立复审人 `review_e1528` 补核 16 份收据，不改审定提交。

| 形参 | 一次调用 | 两次调用 |
|---|---|---|
| `get(a A)` | AAV 9 步得 42 | 15 步得 42 |
| `get(move a A)` | AAV 9 步得 42 | 第 12 步 `av.trap.unsupported` |
| `get<T>(a T)` | AAV 9 步得 42 | 第 12 步 `av.trap.unsupported` |
| `get<T>(move a T)` | `source.syntax`，无 ABC | `source.syntax`，无 ABC |

六组可执行样本中，各组两路 ABC 一致，原生均得 42，AAV 均零存活。显式移动后再用是观察错误路径的反控，其原生退出值不能作为程序合法的判据。两组语法拒绝在 run、build 均退出 1，无新 ELF。所有调用均无回落。

**优先核查的路径。** [实例展开](../../aac/semantics/instances/instances_expand.at#L273)给解析成记录的具名形参直接插入 `move `，此处未检查已有模式或函数体用途。随后 [HIR](../../aac/hir/core_hir.at#L6123) 以移动标记区分形参，[MIR](../../aac/mir/lower_base.at#L1760) 区分所有权槽与普通槽，[ABC 签名](../../aac/mir/base_abc.at#L1414)按槽决定是否用视图。尚未观测真实展开文本，不能断定泛型显式移动的语法错误由重复插入引起。实施案应先核展开文本及重解析后的模式，同时覆盖只读、显式移动、返回记录和移入字段四种用途，防止破坏原有所有权转移。

## 10. 待澄清事项

T-01 负责人核对同批选定版本的 SDK 与 AAC 来源。若无法独立制备，记录缺件并暂停真实重放，仍可完成静态模型。诊断或语义差异交正式 M9 负责人裁决，保留原预期。
