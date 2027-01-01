---
plan_id: PLAN-1536
status: archived
feature_name: m9-suspension-borrow-checks
author: [Codex]
created_at: 2026-12-30
updated_at: 2027-01-01
plan_revision: 3
priority: P1
milestone: v0.6-M9
depends_on: [PLAN-1535]
supersedes_spec_components: [docs/specs/auto-ac/aac-complete-semantics.md, docs/specs/auto-ac/aac-mir-lowering.md, docs/specs/auto-ac/aac-certification.md]
new_spec_components: []
touched_goals: []
affects: [auto-ac/aac-complete-semantics, auto-ac/aac-mir-lowering, auto-ac/aac-certification]
current_step: 9
total_steps: 9
---

# [PLAN-1536] M9 · 跨挂起借用检查与活值事实

## 0. 变更摘要

**r3 · 2026-12-31**　用户同意先做不依赖 1535 的产品功能。增设 T-08，接 T-00 并在原 T-01 前执行，沿用原步骤编号、产品验收和合入顺序。在 `aac/semantics/desugar_sched.at` 通过原始 AST 分析同步闭包读取、异步体捕获及挂起位置，保留绑定所需来源和错误位置供后续复核。不得据此签发资源代次、末用或安全证明。

**r2 · 2026-12-31**　用户批准提前建专树做测试准备。当时仅 T-00 可独立执行，原 T-01 起的产品依赖、验收与合入顺序不变。

沿用 1370 的同步消费和异步捕获对照。在 1535 共用检查入口上补足静态判定、准确诊断、挂起点持有事实与合法 ABC 的独立准入。交 1538 消费，运行时责任归 1537。

## 1. 目标

闭包已同步读完借用值时，允许将标量结果交给异步体。异步体捕获仍借用局部值的闭包时，在原调用处拒绝。分别说明挂起时谁仍持有值、哪些借用已经结束、谁负责清理。

## 2. 架构方案

先从原文核实捕获绑定和实际使用，再经现有异步改写、重解析和共享检查核对。保留原位置与受检结果的关联。用独立消费者核实生成的 ABC 包含真实异步操作。运行结果与静态结论分别验收。

## 3. 技术栈

Spark Linux ARM64，Auto AAC、离线 AACE SDK、Python 3 专测及 Rust `ace-av-core` 独立准入。按[共同门禁](../design/strategy/v06-m9-m13-delivery-roadmap.md#m9-gates)制备同源候选，保留 RACE 默认与双轨。

## 4. 需求分析与背景调查

依据[规范总览](../specs/overview.md)、[Design 86 §2.1](../design/86-v06-typed-instances-and-task-lifetimes.md#m9-product)及[产品批次](../design/strategy/v06-m9-m13-delivery-roadmap.md#m9-product)。产品基线为 `v0.6-M8.5@8fa5460e5f`。实施接 [1535](archive/1535-m9-borrow-move-consistency.md) 已验收的资源检查、原文定位及降糖入口。与 1534 的实例诊断并行，第二波 `semantic_driver.at` 由 1534 独写。

**已有实现与可复用项**

- [1370 原文](../../crates/auto-lang/test/cases/language/17_async/tasks-actors.case.ad#L3152) 和 [AV 合同](../specs/auto-av/language-parity.md#L360) 已给出 460 的 42 和 470 的 Verify 拒绝。原生 460 跳过、A2R 后端不支持单列，Rust AV 的挂起与唤醒记录仅作对照。
- [1529 §9](1529-m9-spark-borrow-boundaries.md) 专树 `~/autostack/.wt/lang-1529/auto-lang`，`plan-1529-dev@763ed5ec93` 核定 `c65faf209c`，汇总 `f1279a9a8f`。用 `git show c65faf209c:tests/m9/borrows/cases.json` 复核原文、字节范围和模型对照，复用 `replay.py` 的源、收据、ABC 摘要核法。预研未合入，不改其材料或将模型当成已证事实。
- E 后检查分别报 `bind.unresolved` 于 `sleep` 的 `115..120`、`119..124`。460 运行产 794 B ABC，AAV 第 0 步拒 `abc.decode.opcode`。470 运行报 resolve / `source.closure-capture-unsupported 0..0`。[旧分类](../../crates/auto-test-cases/src/ac_gen1.rs#L1622) 允许这项偏差。长度和通用拒绝均不足以结案。

## 5. 详细设计

1. 本案独写 [desugar_source.at](../../aac/semantics/desugar_source.at) 的 `has_escaping_borrow_closure/desugar_local_closures_fn/run_desugar_pass` 和 [desugar_sched.at](../../aac/semantics/desugar_sched.at) 的 `desugar_scheduler` 相关分支。用 1535 入口在丢失原结构前确定捕获来源，绑定后复核。明确区分原局部、借用闭包和同步返回的标量。不能仅查名字、文本顺序或是否存在 `sleep`。
2. 在 1535 的 [资源模块](../../aac/semantics/resources/resources.at) 补充跨挂起检查。按模块、源版、原文 UTF-8 半开区间、绑定和代次关联捕获、末用、借用结束、各挂起点活值与清理义务。分别记录主调者与异步体，保留已决、冲突、未知、耗尽。失败不得污染既有状态、发布成功事实或可执行物。交 1538 原始调用和受检记录，不推断纯度、跨线程安全或运行时释放次数。
3. 用既有诊断回传接口拒绝 470，保留真实捕获位置和来源。仅撤销 `crates/auto-test-cases/src/ac_gen1.rs` 的 `M8_DIAG_TAXONOMY_RULINGS` 对该例的例外，错阶段不再通过。同步更新[原 27 项断言](../../crates/auto-test-cases/src/ac_gen1.rs#L2494)和注释，逐项核对剩余 26 项等于原集合去掉 470，保留历史验收记录。保留 1363 的分类及 [直接借入 str 的对照](../../tests/aac-syntax/tests/aac1050_mir.rs#L4036)，禁止整体改写 `sched_capture_unsupported_error`。
4. 消费现有 `lower_base/verify_base` 和 [base_abc.at](../../aac/mir/base_abc.at) 的 `write_instr`。对真实 460 字节独立验所有者、捕获槽、等待和唤醒所需指令，拒绝伪造及把任务折成常数。1537 负责 AAV 解码、执行和释放，双方按同源语料独立交件，1539 以同一候选合验。这里不实现 M11 帧布局、M12 调度或新后端。

合入更新路线本案状态和交件，[D-1529-01](KNOWN-DEBT-AND-RISKS.md#L8644) 保留尚未完成的运行时义务。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/aac-complete-semantics.md` §2、§5 | 从闭包通用拒绝补到同步消费与跨挂起捕获的判定、实际位置及活值 | 防止漏拒逃逸和误拒合法标量 | AC-01、AC-02 |
| SD-02 | modify | `docs/specs/auto-ac/aac-mir-lowering.md` §2 | 将异步缺口细分，列明已验 460 的受检输入、ABC 与独立准入边界 | 区分编译和执行证据 | AC-03 |
| SD-03 | modify | `docs/specs/auto-ac/aac-certification.md` §8 | 保留 M7 历史差额，注明 M9 的 470 必须直接命中原 Verify 诊断 | 避免旧分类掩盖回归 | AC-02 |

## 6. 测试设计

**T-00 独立准备。** 从本树原始 case 提取源码，保留末尾 LF。核对 1370 的 460/470 原文、改名与移位、改加数、同步后再捕获和恢复，建立真实 ABC 独立准入工具及拒绝判据，反控错误阶段、旧位置和错误产物。用 `python3 -B tests/m9/product/1536/replay.py --self-test` 核验用例及断言的区分能力。独立准入工具按下列显式开发构建命令制备，核已有同源样本或工具级正反控。工具自检、历史样本与真实候选分列。不得使用在途上游 SDK 或手工填补产品事实。

**T-08 功能验证。** 从 1370 的 460、470 原文及改名、中文移位和先同步再捕获例核实际分析结果。区分同步标量和借用闭包，长度或名字相同的局部绑定不得混用。可在本树 `tests/m9/product/1536/` 和 `tests/aac-syntax/examples/m9_1536_sched.rs` 增加观察实际生产路径的定向入口。仅用本树源码、锁和显式制备工具，分列改前缺口、通过与待接项。

以下为上游交付后的候选验证，尚未执行。T-01 在 `tests/m9/product/1536/replay.py` 接入候选专测，改前按下述 CLI 命令记录两例。T-04 用真实候选补验 `tests/aac-syntax/examples/m9_1536_abc.rs`，复用 [execute_scheduler_auto_mir](../../tests/aac-syntax/tests/aac1050_mir.rs#L3809) 的所有者和 [verify_abc_bytes](../../crates/av-core/src/abc_verify.rs#L386) 作外部判据。工具与 SDK 从当前提交显式制备，`CLI`、`SDK`、`AAC1053_GEN1_DIR` 均用本案绝对路径，复验使用新输出目录。

```bash
P="$HOME/autostack/plan-artifacts/plan-1536"
cargo build --offline --locked -p ace-aac-syntax-conformance --example m9_1536_abc
python3 -B tests/m9/product/1536/replay.py --cli "$CLI" --sdk "$SDK" \
  --admit "$CARGO_TARGET_DIR/debug/examples/m9_1536_abc" --out "$P/candidate"
cargo t ace-aac-syntax ace-aac-gen1 ace-adapters
cargo test --offline --locked -p auto-test-cases --lib m8_diag_taxonomy_and_competing_entries_rulings_are_strict_and_never_false_accept
cargo test --offline --locked -p ace-aac-gen1-conformance --features spark-integration --test spark_gen1 --test spec_param_hir -- --test-threads=1
python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation
```

专测对每个工程以独立缓存运行 `"$CLI" --ace-impl=auto --sdk-root "$SDK" --cache-dir "$CACHE"` 后接 `check --project "$PROJ"` 和 `run --project "$PROJ"`，470 另接 `build --project "$PROJ" --out "$FRESH/app.elf"`。从原报告、受检记录和 CLI 收据追踪每一阶段。460 须以实际 `s.abc` 对照收据后送独立准入。旧 AAV 解码拒绝单记为运行缺口，禁止以该拒绝代替 ABC 验收。不得要求先合 1537。

| 用例 | 判据和反控 | 验收 |
|---|---|---|
| V-01 | 460 `async-borrow-consumed-before-wait` 检查 clean。`s.len()` 在 `71..78`，同步 `size()` 在 `93..99`。借用在异步体建立前结束，只捕获标量 n。核 `sleep` 和 `f.wait`（`146..152`）两处活值与所有者，s 的清理义务留在主调者。区分借用结束与资源释放 | AC-01 |
| V-02 | 470 `async-borrow-capture-rejects` 三路首诊 verify / `verify.closure-borrow-escape`，原调用 `size()` 为 `130..136`，含 `cannot be captured by another closure`。禁止归到 `sleep`、零跨度或生成代码。无 ABC、ELF、执行值、AAV 调用及 `must-not-run` 输出 | AC-02 |
| V-03 | 两例一致改名、加中文注释，核跨度随字节变化。460 只改标量加数，核异步结果相应变化。470 先同步调用一次又异步捕获同一闭包仍拒。复核直接 `str` 参数及 1363 近邻不被误改。把旧 resolve 拒绝送入真实判分器须失败 | AC-01、AC-02 |
| V-04 | 460 实际 ABC 以 `MIR_CLOSURES_SCHEMA`、`app.main` 准入。检查可达的异步体、标量槽、sleep 和等待指令，独立 Rust AV 对照 42，改 `+36` 为 `+35` 得 41。篡改字节或换错模块必须拒绝。Rust 对照不计纯 Auto 执行 | AC-03 |
| V-05 | 同工程 460→470→恢复，同源冷建对照。对实际检查函数删除捕获来源、替换资源代次并触发预算耗尽，各自不得产生可用安全结论。失败前后核资源状态无部分转移，再用 `tests/m9/product/1535/replay.py` 重放同步正反例 | AC-01、AC-02、AC-03 |

固定组覆盖 AAC 装配、Gen1 和实际判分适配器。Windows 专属及未启用特性分列，Spark 集成另跑。记录逐例源码、工具、ABC 与依赖摘要、退出码、首次失败、实际运行与排除数、各段耗时。新日常单例及包装各不超过 10 秒，制备与集成分列。

## 7. 验收标准

- AC-01 work · V-01、03、05 由真实 AAC 产生可追溯的捕获、借用结束、活值与清理义务，1538 可按源版和代次独立读取。
- AC-02 work · V-02、03、05 在原处准确拒绝，旧判分例外失效。拒绝不转移资源，不发布新成功记录或执行物。
- AC-03 work · V-04、05 与 §6 适用门禁通过。真实产物、独立准入和执行结果分列，显式路径 RACE、旧 project.rs 调用为零。交 1537、1539 可重建的源码、工具身份和字节证据。
- AC-04 review · 同一冻结专树独立核 V-01～05、SD-01～03，检查失配、未验路径和判分绕过，定稿规范影响。
- AC-05 merge · 冻结候选复核适用固定组并集及集成，核周期批量是否到期，按共同门禁合回、沉淀、归档及守卫清理。

## 8. 执行步骤

从 Spark 已提交的 `master` 建 `~/autostack/.wt/lang-1536/auto-lang`、`plan-1536-dev`，登记 P、实际基面和同组只读依赖，不建链接。T-00、T-08 先行并保留原树。待 1535 独立复审通过并合入后，同步含前置的主线，核对输入及接口变化，重放准备项，再执行 T-01。主检出仅簿记。

- [x] T-00 work · 独立于上游，仅写 `tests/m9/product/1536/` 和 `tests/aac-syntax/examples/m9_1536_abc.rs`，完成 §6 测试准备及自检，记录可复用输入和未验项。不得改产品、例外表或提前签收 AC。
- [x] T-08 work · 接 T-00。在 `aac/semantics/desugar_sched.at` 通过原始 AST 分析同步闭包读取、异步体捕获及挂起位置，保留绑定所需来源和错误位置供后续复核。不得据此签发资源代次、末用或安全证明。按 §6 实跑定向正反控，保留独立提交，交 T-01 同步复验。
- [x] T-01 work · 接 T-08，核 1535 交件，接入 §6 专测并复现 V-01、02，定位原节点、重写和首次拒绝，AC-01、02。
- [x] T-02 work · 接 T-01，在 desugar_source.at 的原文重写前调用 T-08 的 scheduler_source_edges，以 1535 的真实绑定、代次和资源状态核对捕获与挂起事实，串起降糖后对应节点，核 V-01、03、05，AC-01。
- [x] T-03 work · 接 T-02，接入拒绝定位，更新 ac_gen1.rs 的 470 例外、实数断言和反控，核 V-02、03，AC-02。
- [x] T-04 work · 接 T-02，对接 §6 独立准入入口，核合法源码至 ABC 全链和变异，V-04，AC-03。
- [x] T-05 work · 接 T-03、04，重建候选并跑 §6，冻结交 1538、1537 与 1539 的依据，AC-01～03。
- [x] T-06 review · 接 T-05，停写独审冻结提交和适用检查，发现问题回原树修复再审，AC-04。
- [x] T-07 merge · 接 T-06，按 AC-05 复验合入，更新规范、路线和债务覆盖，归档并据实核对清理。

## 9. 复审记录

2026-12-30 · `stage: new` · PLAN-1536 r1 · `outcome: pass`（仅计划制订）· `next: work` 待确认及 1535 交付。用户已同意首批立项。未建实施树、制备或运行产品验证。

2026-12-31 · `stage: new` · PLAN-1536 r2 · `outcome: pass`。用户确认 1534、1536 测试工具和用例先行，1538、1539 仅整理验收输入。依据 `54d07862eb` 的 r1 与本次 §0、§6、§8 限定调整。`next: work` 仅 T-00，T-01 仍待 1535 交付。

### 2026-12-31 · r2 · T-00 测试准备

`stage: work` · `outcome: pass`（仅 T-00）。Spark ARM64，`~/autostack/.wt/lang-1536/auto-lang`，`plan-1536-dev` 自 `master@0aa502be09650eb479a9ab47a0519d48ff6a425c` 分出。组内 detached Parser `ec94e23571`、Down `ec81459e1b`，Cargo.lock `4b2c13cc23f5…`。已登记 `P=$HOME/autostack/plan-artifacts/plan-1536`，设 `AUTO_PLAN_ARTIFACTS=$P`、`TMPDIR=$P/tmp`。保留在途树和材料。

- `36ae6bec69` 的 Python 用例和 `f3d57e2453dfa6b252a34961a399e0077c1f0dff` 的 Rust 准入与进程绑定只写 §8 测试文件。§6 自检退出 0，50/50，无排除。提取 0.000231955 s，脚本主体 0.000572264 s，含进程 0.035914363 s，自检不建工具。八个输入含改名、中文移位、加数变化和先同步再捕获。CLI 投影反控为断言单测。
- 自检单项按脚本顺序计时（µs）。八例 0.400/0.192/0.129/0.128/0.096/0.096/0.080/0.096，跨度和恢复 0.128/76.321。身份五项 1.408/1.985/0.767/0.752/0.976，进程三项 46.961/27.345/6.128，载荷三项 1.233/1.152/0.511。check/run/build 正反控 13.392/2.208、7.008/1.169、4.912/0.959。路由及 SDK 十一项 0.624/0.560/0.591/0.512/0.511/0.544/0.495/0.880/0.816/0.736/0.784，首诊八项 4.608/4.112/3.953/3.744/4.016/4.464/3.967/5.345，AAV/HIR/多调/输出 2.224/1.920/0.752/4.016。
- Rust 1.100.1，开发构建 `CARGO_BUILD_JOBS=4 CARGO_PROFILE_DEV_DEBUG=0 RUSTC_WRAPPER= CARGO_TARGET_DIR=$PWD/target`。仅定向制备，未发起统一组。先按 §6 包名 `--lib` 32.235 s，再建 example 75.399 s，收紧 owner 后重编 2.239 s。仅依赖及清单既有告警，无新增文件告警。`rustfmt --edition 2021 --check tests/aac-syntax/examples/m9_1536_abc.rs` 通过。准入工具 SHA-256 `ab7612678504af9111755e32daf4df680caeb5e0483f6af47e3438744f1c5386`。
- **参考件制备。** 使用已签 1510 SDK `2d33ca91844c…`，校验 0.274 s。在 `$P/reference` 用 `scripts/m8_b4_safety_amp_verify.py::run_sdk_aac` 对各独立 main.at 取 main、mir，包名 app。460 与 +35 各产 794 B，摘要 `ecd40164fc30…`、`a8157e7465dc…`，用时 0.163989/0.113482 s。原文仅改包名为 elsewhere 时字节不变（0.151645 s），常量返回 42 产 140 B（0.023879 s）。[验证器](../../crates/av-core/src/abc_verify.rs#L355) 用调用者提供的 owner 重新标记。显式传模块名，并核验项目、实际 CLI PID、缓存目录、收据、受检模块及源摘要，拒绝旧运行的同名文件。
- **Rust 对照。** `"$CARGO_TARGET_DIR/debug/examples/m9_1536_abc" "$ABC" 42 app.main`，+35 传 41。12/12，无排除，共 0.025459140 s。两项均 33 步、挂起/唤醒各 1、清理后存活 0，7.270/2.951 ms。缺 owner、错 owner、常量、两例对调预期分别拒绝，1.363/1.529/2.034/2.084/1.520 ms。以 1537 的 `wire_layout/change/seal` 定位，末字节翻转、睡眠改 24、捕获 Move 改 Clone、主调返回槽脱离 await、等长文本换为 uvwxyz，后四种重算校验和。五项均在预期检查处拒绝，1.098/1.111/1.301/1.381/1.681 ms。
- **历史 CLI 输入。** 本树 `cargo build --offline --locked -p auto-lang-ace-host --example m8-aace-cli` 7.020 s，五次历史对照共 10.674007 s 超出 10 s。依共同配方补 `cargo --config 'profile.dev.package.sha2.opt-level=2' build` 24.912 s，原五项重放 1.184122 s。最终版按 §6 独立缓存再跑 1.154750 s（0.295471/0.293010/0.200721/0.181296/0.183658 s，进程计入，留档待清）。460 与 +35 的旧 AAV 都以 3 退出、`abc.decode.opcode`，其实际 s.abc 经同次收据核对并送 Rust 得 42/41。470 的 check 报 `bind.unresolved 119..124`，run/build 报 resolve 零跨度，三路均被新判据识别为不合格。仅用已知项目身份校准工具，未取得新编译器的受检记录。
- `next: work` 等 1535 合入后原树同步，再从 T-01 开始。实际 CLI 调度、上游捕获和资源记录、同工程恢复、例外表、固定组、自举与纯 Auto AAV 联验均待执行。工具严格检查 460 当前直线指令路径，若降层变化须重核等价路径。

2026-12-31 · `stage: new` · PLAN-1536 r3 · `outcome: pass`。按用户要求拆出原计划中独立的功能实现，沿用 r2 `075503a0f7` 的范围和 AC，T-00 结果保留。`next: work` T-08。共享资源与驱动、工具链联合认证、最终复审与合入均待原前置。

### 2026-12-31 · r3 · T-08 原始捕获与挂起分析

`stage: work` · `outcome: pass`（仅 T-08）。原树 `plan-1536-dev@05b9f4a041253188c3560c8f10c7b774bdbec488`，承接 T-00。原调度降糖接到的节点已经过部分闭包改写。新增 `desugar_sched.at::scheduler_source_edges`，在原 AST 采集种类、表达式、标识符、词法声明、所属体、来源六个字段。后续按标识符行对照绑定，按表达式行生成定位。预算不足（-13）不交付半张表。

- 原环境，`CARGO_BUILD_JOBS=3`，`AUTO_PARSER_DIR="$PWD/../auto-parser"`，材料在 `$P/t08`。运行 `cargo build --offline --locked -p ace-aac-syntax-conformance --example m9_1536_sched` 增量 2.57 s，`SCHED=$(target/debug/examples/m9_1536_sched)` 显式制备约 20 s。使用本树真实生成前端及生产函数，实跑工具 SHA-256 `21cd4a1cb859f56736cc00d559c61b6aecf00cd2823ded62ba328bc3d2a699df`，Auto 源 `d5acdfbb58c3…`。开发首轮局部名 task 触发 source.syntax，改 async_row 后通过。直接 str 原例最初漏记隐式异步函数，补入 `~T` 与 `#[async]` 函数体，再对照普通函数与显式异步块。
- `python3 -B tests/m9/product/1536/scheduler.py "$SCHED"` 30/30，无排除，主体 0.266220 s，含进程 0.298320 s，提交后重放 0.286 s。按输出顺序单例 ms 为 8.005/7.952/9.079/9.910/9.831/10.069/10.016/10.214/8.277/10.508/11.584/5.328/10.425/11.743/10.621/10.232/4.598/3.514/2.187/4.452/2.294/4.872/11.573/9.978/12.263/10.015/8.754/11.784/11.421/13.388。覆盖中文移位、改名、近邻 1363、遮蔽、分组、别名、嵌套、同宽编辑、直接传参与预算边界。原 T-00 自检复跑 50/50。
- 460 读 `71..78`，同步调用 `93..99`，异步只捕获 `126..127` 的 n，来源是同步调用。sleep 与 wait 在 `115..124`、`146..152`。470 `130..136` 指回 `20..40` 的借用源，先同步再捕获仍在 `149..155`。直接 str 参数只形成自由值关系。模块依赖和 M8 隔离检查 2.915 s 零违规，rustfmt、git show --check 通过，构建仅见既有依赖及清单告警。
- `next: work` 等 1535 合入，T-01 同步重放后，在首次资源改写前接入。当前 wait 来源覆盖显式异步块和不可变别名。调用返回、全局同名、变更后绑定、资源代次、末用和转移仍由真实上游复核。未更新 CLI 与例外表，尚未签收 AC、候选 SDK、固定组或联合执行。

### 2026-12-31 · T-01..T-05 候选冻结与验证回执（`plan-1536-dev@003c9a26a1`）

`stage: work` · `outcome: pass`（T-01～T-05 冻结，待 T-06 独立复审）。专树 `/home/zpm/autostack/.wt/lang-1536/auto-lang`，`plan-1536-dev@003c9a26a13289cc8924c79ff3d836e982a916f1`（基于 `master@86087c7200`，提交序列 `5796bc7996 -> 9e5b5a0bd2 -> 12d92d3de9 -> d0073492f1 -> dcef879c11 -> 82006c2f04 -> 003c9a26a1`）。

- **边界与体积约束**：未修改 `tests/aac-syntax/semantic_driver.at`（由 PLAN-1534 独占），经 1535 已接入的 `resources.at::before_resource_rewrite` / `resource_needs_rewrite` / `resource_rewrite_diagnostic` 挂接；`aac/semantics/desugar_source.at` = **427,582 B**（< 429,632 B 分页上限，净增 203 B）；`aac/hir/core_hir.at` 未改（`524,184 B <= 524,288 B`）；`scripts/aace-module-dependencies.py --check --check-m8-isolation` 0 违例；RACE 默认保持 `ace_impl=rust, sdk_probed=false, 1/0`（64ms）。
- **核心产物摘要（`P=/home/zpm/autostack/plan-artifacts/plan-1536`）**：CLI `0960086db9a8…`、post-1537 静态 `aav` `19fdf9befee1…`、`m9_1536_abc` `035dd5d0df26…`、Debug SDK（`$P/pair05/sdk`，`sdk_digest=6cf9850822bf…`，manifest `4f9c6dda9947…`）、静态 Gen2 SDK（`$P/gen2-v4/sdk`，`sdk_digest=f6dc3bd3a22f…`，manifest `54693095e3a0…`）、三代 C1（`$P/m7-c1-v4`，默认 15s 预算，0 timeout / 0 `adapter_error`，收据 `548e65334992…`），Gen2 == Gen3 四件逐字节一致（`compile/aac1053-compile.exe=7d70afef00db…`，`compile/s.abc=44499400c479…`，`boot/aac1054-gen{2,3}.exe=7768fa94b3ca…`，`boot/s.abc=e58fa5ae9eb9…`）。首败：初版 `m7-c1-v2` 在高负载下两例 150 KB `std.json` 触发 15s 超时；经 `dcef879c11` + `82006c2f04` 合并整型 kind 快路径并消除热循环字符串分配后，于 `m7-c1-v4` 保持默认 15s 预算 0 超时通过。
- **V-01..V-05 与门禁结果**：`replay.py --self-test` 50/50（0.00062s）；`scheduler.py` 30/30（0.173s）。Debug SDK：`1536/replay.py` **100% PASS（2.714s <= 10s）**、`1535/replay.py` **100% PASS（8.221s <= 10s）**；Gen2 SDK：`1536/replay.py` **100% PASS（1.421s <= 10s）**、`1535/replay.py` **100% PASS（6.710s <= 10s）**。460 真实 ABC `794 B`（`ecd40164fc30…`）在 post-1537 AAV 返回 `i32:42`（21 steps）、在 `m9_1536_abc` 返回 `42`（`parked_awaits=1, woken_awaits=1, live_text_after_cleanup=0`）；`460-plus35` 返回 `41`；`460->470->460` 恢复与冷态字节一致。470 从 `M8_DIAG_TAXONOMY_RULINGS` 精准移除（27 -> 26），`auto-test-cases --lib ac_gen1` **31/31 PASS**（2 ignored）；三代 CL 821/821 零跨代差异（**647 PASS** / 101 named_gap [26 M8-DIAG-TAXONOMY, 67 AC-SCOPE-PYTHON, 8 other] / 4 既有 1084 FAIL / 0 adapter_error / 69 no_paired，`M8_ROWS=4622b584ad64…`，SHA-256 证明 821 行中仅 470 一行由 `named_gap` 升级为 `PASS`）。Spark 集成 `spark_gen1` **5/5**（42.34s）、`spec_param_hir` **4/4**（3.23s）、`m7_generated_frontend_default` **6/6**（2.99s）、`m7_c1_three_gen_certification` **4/4**（15.01s）；`cargo t --run-prepared` `ace-aac-syntax` **13/13**（2.460s）、`ace-aac-gen1` **88/88**（13 excluded / 1 native_unselected，15.831s）；Linux 下 `ace-adapters` 因 `toolchains.json` 硬编码 Windows `ace_trace_runtime.lib` 无法直接 `--prepare-only`，已直跑 `auto-test-cases --lib ac_gen1` 31/31 核验。AC-01～03 齐备，转 T-06 独立复审。

**2026-12-31 · T-06 第一轮独审 `needs_fix`。** [第一轮独审](../reviews/plan-1536.md#round1)（`plan-1536-dev@2c48698949`）核 `003c9a26a1`：原 50 自检、30 `scheduler.py`、双 SDK `1536/replay.py` 与 `1535/replay.py`、三代固定点与 647 PASS CL 均通过；对抗探针检出三项局部阻断：（1）**F-01** `resources.at::sched_ensure_state` 单槽覆写最大代次致合法 `var` 重赋（`var f` / `var s` / `var n`）误报 `verify.resource-unknown`；（2）**F-02a/b/c/d** 传递闭包、`var` 别名重赋、推导非字面借用源（`.clone()`/`make()`/`s.view`/`Box`/`List<int>.new()`）及异步块内联借用 lambda 四类真实逃逸绕过 `sched_borrow_capture` 并发布伪 `SUSPENSION-STATUS resolved`；（3）**F-03** `desugar_sched.at::ds_closure_direct_sync_only` 对未调用但被内层纯闭包遮蔽的外层闭包及 `~T`/`#[async]` 函数内先同步消费的局部闭包误判逃逸。转原树自动修复（第 1 轮，同时变基至含 1534 的最新主线）并全量复验后进入第二轮独立复审。

### 2026-12-31 · Round-1 阻断缺陷修复与 v2 候选冻结回执（`plan-1536-dev@13eccffe98`）

- **基准与冻结提交**：已无冲突变基至 `master@29b6bd02ff`（含已合入 PLAN-1534 与 PLAN-1536 一轮评审 `3fdc5d0ae4`），冻结 v2 候选提交 `13eccffe98049351dda557bfa842f4188d98e599`（工作树干净，`tests/aac-syntax/semantic_driver.at` 零改动，`aac/semantics/desugar_source.at` = **427,833 B** `< 429,632 B`，`aac/hir/core_hir.at` = **524,184 B** `<= 524,288 B` 未改）。
- **F-01 / F-02 / F-03 修复要点**：
  - **F-01**：取消 `sched_ensure_state` 对最大代次的预覆写；`check_suspension_edges` 改为 Phase-1 只读按边单调核验代次（首边精确核对保活 V-05 篡改拒绝，后续边按 `assign-stmt` 单调递增），Phase-2 原子提交并按边发布真实代次。4 项 F-01 复现例全部闭合。
  - **F-02（a/b/c/d + 本地 `str` 视图 + 清理）**：外层未执行 lambda 内调用借用闭包改为向上传播 `sched_borrow_read`；`scheduler_source_edges` 追踪 `assign-stmt` 与 `var` 别名/重赋值；扩展非字面量借用源识别并在 `check_suspension_edges` 核验 `edges[i+2]`（`ident`）；异步块内联借用闭包及跨挂起本地 `str` 视图均原位拒 `verify.closure-borrow-escape`（零虚假 `SUSPENSION-STATUS resolved`，保持 `direct-str` 形参近邻行为不变）；清理零调用函数 `ds_has_async_borrow_escape`。
  - **F-03**：`ds_closure_direct_sync_only` 区分同步直调（`1`）、零引用未逃逸（`2`）、异步块内延后（`3`）与逃逸（`0`），并以 `decl_row < up` 限定跨边界判断；`check_suspension_edges` 增加异步体内跨 `sleep`/`wait` 检查。
- **v2 产物摘要（`P=/home/zpm/autostack/plan-artifacts/plan-1536`）**：CLI `0960086db9a8…`、post-1537 `aav` `19fdf9befee1…`、`m9_1536_abc` `9c25e3798a6b…`、`m9_1536_facts` `530efce9e187…`；Debug SDK（`$P/pair06/sdk`，`sdk_digest=e8e159d24c94…`，manifest `9a06ebf9c1e0…`）；静态 Gen2 SDK（`$P/gen2-v5/sdk`，`sdk_digest=cbb1c7cad351…`，manifest `8dd8defb8212…`）；三代 C1（`$P/m7-c1-v5`，`--fresh`，默认 15s 预算，0 timeout / 0 `adapter_error`，2673.31s，收据 `ec7a22e62d75…`），Gen2 == Gen3 四件零字节差（`compile/aac1053-compile.exe=ab75e425bc1f…`，`compile/s.abc=6bf9fb575d79…`，`boot/aac1054-gen{2,3}.exe=81f8bda230bb…`，`boot/s.abc=9fa95f016da8…`）。
- **v2 全量门禁结果**：`replay.py --self-test` 50/50（0.00057s）；`scheduler.py` 39/39（0.166s）。Debug SDK：`1536/replay.py` **30/30 PASS（1.927s）**、`1535/replay.py` **100% PASS（7.999s）**、`1534/replay.py` **32/32 PASS（4.169s）**；Gen2 SDK：`1536/replay.py` **30/30 PASS（1.513s，与 Debug 0 差异）**、`1535/replay.py` **100% PASS（6.297s）**、`1534/replay.py` **32/32 PASS（3.388s）**。460/460-plus35/restore 真实 ABC 字节一致（`460`=`ecd40164fc30…`/`i32:42`、`460-plus35`=`a8157e7465dc…`/`i32:41`、`live_text_after_cleanup=0`）。`auto-test-cases --lib ac_gen1` **31/31**、`aace-module-dependencies` 0 违例、RACE 默认不变、`spark_gen1` **5/5**、`spec_param_hir` **4/4**、`m7_generated_frontend_default` **6/6**、`m7_c1_three_gen_certification` **4/4**（CL 821/821 零差：`647 PASS / 101 named_gap [26 M8-DIAG-TAXONOMY] / 4 FAIL / 0 adapter_error / 69 no_paired`）；`cargo t --run-prepared`（`$P/final02-run`）`ace-aac-syntax` **13/13**、`ace-aac-gen1` **88/88**（13 excluded / 1 native_unselected）。停止在 v2 冻结态，转第二轮独立复审。

**2026-12-31 · T-06 第二轮独审 `needs_fix`。** [第二轮独审](../reviews/plan-1536.md#round2)（`plan-1536-dev@a3fd9f43f5`）核 `13eccffe98`：原 F-01 与 F-03 全部闭合，30/30 `1536/replay.py`、114/114 `1535/replay.py`、32/32 `1534/replay.py`、三代固定点与 647 PASS CL 全通过；新对抗探针检出三项局部遗漏：（1）**F-04** `desugar_sched.at:1164` 条件分支合流后 `var g` 仅在 `lam_val < 0` 时调用 `ds_find_assigned_borrow_lambda`，致 `if (cond) { g = size } else { g = pure }` 漏检；（2）**F-05** 含泛型模板时 `run_pre_desugar_pass` 早于 `expand_instances` 与 `before_resource_rewrite` 触发 `sched_capture_unsupported_error()`，致 470 与模板共存退回 `resolve/0..0` 且遮蔽 1534 约束错；（3）**F-06** `ds_fn_return_is_borrow` / `ds_borrow_source` 未查方法返回类型（`m.make()`）与字符串二元拼接（`"abc" + "def"` / `a + b`）。转原树自动修复（第 2 轮）并全量复验后进入第三轮独立复审。

### 2026-12-31 · Round-2 阻断缺陷修复与 v3 候选冻结回执（`plan-1536-dev@8ef0efd961`）

- **冻结提交与边界**：在 `plan-1536-dev`（保留二轮评审 `a3fd9f43f5`）上冻结 v3 候选提交 `8ef0efd96186deb2d95c0c4c6d852bc05115d07b`（仅改 `desugar_sched.at` 与 `tests/m9/product/1536/{scheduler.py,replay.py}`，工作树干净；`aac/semantics/desugar_source.at` 维持 **427,833 B** `+0 B` `< 429,632 B`，`aac/hir/core_hir.at` 维持 **524,184 B** 未改，`tests/aac-syntax/semantic_driver.at` 零修改）。
- **F-04 / F-05 / F-06 修复要点**：**F-04** `ds_source_use` 对 `var-stmt`（含别名）在末次赋值为纯闭包时重置 `lam_val = -1` 触发条件分支扫描；**F-05** `ds_closure_direct_sync_only` 对跨异步边界逃逸返回 `3`（延后至 `expand_instances` 后的 `before_resource_rewrite`，非异步 `1363` 与 `direct-str` 保持原样）；**F-06** `ds_fn_return_is_borrow` 补齐 `type-item`/`ext-item` 内 `view-method`/`static-method` 返回类型检查，`ds_expr_is_borrow` 补齐 `plus` 字符串拼接与 `ident` 操作数递归检查。
- **v3 产物摘要（`P=/home/zpm/autostack/plan-artifacts/plan-1536`）**：CLI `0960086db9a8…`、post-1537 `aav` `19fdf9befee1…`、`m9_1536_abc` `9c25e3798a6b…`、`m9_1536_facts` `ed3acca5c2f4…`；Debug SDK（`$P/pair07/sdk`，`sdk_digest=4d8ff2953458…`，manifest `521cbee95d3a…`）；静态 Gen2 SDK（`$P/gen2-v6/sdk`，`sdk_digest=4042641c8235…`，manifest `11f54bb10485…`）；三代 C1（`$P/m7-c1-v6`，`--fresh`，默认 15s 预算，0 timeout / 0 `adapter_error`，2713.71s，收据 `4fba381398f8…`），Gen2 == Gen3 四件零字节差（`compile/aac1053-compile.exe=15c4ef51e526…`，`compile/s.abc=953fc7460def…`，`boot/aac1054-gen{2,3}.exe=8f65bf808b36…`，`boot/s.abc=1d0c66f697c9…`）。
- **v3 全量门禁结果**：`replay.py --self-test` 50/50（0.00057s）；`scheduler.py` 46/46（0.202s）。Debug SDK：`1536/replay.py` **42/42 PASS（2.319s）**、`1535/replay.py` **100% PASS（7.682s）**、`1534/replay.py` **32/32 PASS（4.046s）**；Gen2 SDK：`1536/replay.py` **42/42 PASS（2.175s，0 差）**、`1535/replay.py` **100% PASS（6.583s）**、`1534/replay.py` **32/32 PASS（3.566s）**。460/460-plus35/restore 真实 ABC 保持字节恒等。`auto-test-cases --lib ac_gen1` **31/31**、`aace-module-dependencies` 0 违例、RACE 默认不变、`spark_gen1` **5/5**、`spec_param_hir` **4/4**、`m7_generated_frontend_default` **6/6**、`m7_c1_three_gen_certification` **4/4**（CL 821/821 零差：`647 PASS / 101 named_gap [26 M8-DIAG-TAXONOMY] / 4 FAIL / 0 adapter_error / 69 no_paired`）；`cargo t --run-prepared`（`$P/final03-run`）`ace-aac-syntax` **13/13**、`ace-aac-gen1` **88/88**（13 excluded / 1 native_unselected）。停止在 v3 冻结态，转第三轮独立复审。

**2026-12-31 · T-06 第三轮独审 `needs_fix`。** [第三轮独审](../reviews/plan-1536.md#round3)（`plan-1536-dev@08349f67f0`）核 `8ef0efd961`：F-06 全部闭合（12/12 探针通过），42/42 `1536/replay.py`、114/114 `1535/replay.py`、32/32 `1534/replay.py`、三代固定点与 647 PASS CL 全通过；新对抗探针仅检出 `desugar_sched.at` 内两项细微残余：（1）**F-07** 条件分支合流后再经别名传递（`let h = g` / `var h = pure; h = g`）时 `ds_resolve_alias_value` 丢弃中间 `var-stmt` `g`，跳过 `ds_find_assigned_borrow_lambda`；（2）**F-08** `ds_closure_direct_sync_only` 仅对直接出现在 `async-block` 内的 `size` 返回 `3`，含模板时经 `let g = size` 或分支赋值传递的借用闭包仍在 `run_pre_desugar_pass` 触发 `resolve/0..0` 并遮蔽 1534 约束错。转原树第 3 轮自动修复（仅改 `desugar_sched.at` 与专测）并全量复验后进入第四轮独立复审。

### 2027-01-01 · Round-3 阻断缺陷修复与 v4 候选冻结回执（`plan-1536-dev@335d3d8467`）

- **冻结提交与边界**：在 `plan-1536-dev`（保留三轮评审 `08349f67f0`）上冻结 v4 候选提交 `335d3d8467`（增量 `08349f67f0..335d3d8467` 仅改动 `aac/semantics/desugar_sched.at` 与 `tests/m9/product/1536/{replay.py,scheduler.py}`，+133 / -60 行，工作树干净；`aac/semantics/desugar_source.at` 维持 **427,833 B** `+0 B` `< 429,632 B`，`aac/hir/core_hir.at` 维持 **524,184 B** 未改，`tests/aac-syntax/semantic_driver.at` 零修改）。
- **F-07 / F-08 修复要点**：**F-07** 在 `desugar_sched.at` 中引入有界深度递归的 `ds_find_borrow_lambda_for_decl` 追踪多跳别名链上的全部中间 `var-stmt` 及其在对应 `limit_row` 处的条件分支借用闭包（保留同块无条件覆写 `g = pure` 对照不误报）；**F-08** 在 `ds_closure_direct_sync_only` 中结合 `fn_has_async` 判断，对含异步语法函数内的局部 `let-stmt`/`var-stmt`/`assign-stmt` 借用闭包引用返回 `3` 以延后至泛型展开后的 `before_resource_rewrite` 判定（完整保留非异步 `1363` 与 `return size` 的旧 `source.closure-capture-unsupported`）。
- **v4 产物摘要（`P=/home/zpm/autostack/plan-artifacts/plan-1536`）**：CLI `0960086db9a8…`、post-1537 `aav` `19fdf9befee1…`、`m9_1536_abc` `9c25e3798a6b…`、`m9_1536_facts` `7dff9bbca776…`、`m9_1536_sched` `fba79ee442a7…`；Debug SDK（`$P/pair08/sdk`，`sdk_digest=9d53f98bbd8b…`，manifest `d83e39045e0e…`）；静态 Gen2 SDK（`$P/gen2-v7/sdk`，`sdk_digest=4142aee4bf4a…`，manifest `7b1efdc88489…`）；三代 C1（`$P/m7-c1-v7`，`--fresh`，默认 15s 预算，0 timeout / 0 `adapter_error`，2663.45s，收据 `e8a5370af1ae…`），Gen2 == Gen3 四件零字节差（`compile/aac1053-compile.exe=b3178f549ca8…`，`compile/s.abc=83b5b7159f45…`，`boot/aac1054-gen{2,3}.exe=febf883532d4…`，`boot/s.abc=124977bc9e4d…`）。
- **v4 全量门禁结果**：`replay.py --self-test` 50/50（0.0006s）；`scheduler.py` 51/51（0.385s）。Debug SDK：`1536/replay.py` **51/51 PASS（2.163s）**、`1535/replay.py` **114/114 PASS（5.985s）**、`1534/replay.py` **32/32 PASS（3.180s）**；Gen2 SDK：`1536/replay.py` **51/51 PASS（1.857s，与 Debug 0 差异）**、`1535/replay.py` **114/114 PASS（4.859s）**、`1534/replay.py` **32/32 PASS（2.639s）**。460 真实 ABC `794 B`（`ecd40164fc30…`）在 post-1537 AAV 与 Rust AV `m9_1536_abc` 均返回 `42`（`parked=1, woken=1, live_text=0`）。`auto-test-cases --lib ac_gen1` **31/31**、`aace-module-dependencies` 0 违例、RACE 默认不变、`spark_gen1` **5/5**、`spec_param_hir` **4/4**、`m7_generated_frontend_default` **6/6**、`m7_c1_three_gen_certification` **4/4**（CL 821/821 零差：`647 PASS / 101 named_gap [26 M8-DIAG-TAXONOMY] / 4 FAIL / 0 adapter_error / 69 no_paired`）；`cargo t --run-prepared`（`$P/final04-run`，`5463e17ab0fc…`，`18.018s`，`gate_passed=true`）`ace-aac-syntax` **13/13**、`ace-aac-gen1` **88/88**（13 excluded / 1 native_unselected）。停止在 v4 冻结态，转第四轮独立复审。

**2027-01-01 · T-06 第四轮独审 `needs_fix`。** [第四轮独审](../reviews/plan-1536.md#round4)（`plan-1536-dev@cf04e3b99b`）核 `335d3d8467`：F-07 全部闭合（15/15 对抗探针全绿），F-08 直接别名/条件汇流+模板路径全绿，双 SDK `1536` 51/51、`1535` 114/114、`1534` 32/32、三代固定点 4/4 与 CL 821/821（647 PASS）全通过，SD-01～03 与 `D-1529-01` 审定定稿；但对抗探针检出 1 项阻断缺陷 **F-09**：`aac/semantics/desugar_sched.at:1354`（`ds_closure_direct_sync_only`）计算 `in_async_block` 时仅检查 `async-block` 而遗漏 `block && ds_async_body`（`~T` / `#[async]` 函数体），致使模块中存在任意泛型模板时，`fn work() ~int` / `#[async] fn work() int` 内在 `sleep(25)` 后调用局部借用闭包会被 `run_pre_desugar_pass` 提前提升并**静默误放行**（CLI `check` 返回 `verdict=clean`，`run`/`build` 产出 `s.abc`）。用户已追加授权最多 3 轮修复，转原树修复并全量复验后进入第五轮独立复审。

### 2027-01-01 · Round-4 阻断缺陷修复与 v5 候选冻结回执（`plan-1536-dev@09b1cf41c4`）

- **冻结提交与边界**：在 `plan-1536-dev`（保留四轮评审 `cf04e3b99b`）上冻结 v5 候选提交 `09b1cf41c4`（增量 `cf04e3b99b..09b1cf41c4` 仅改 2 文件 `+17 / -1`：`aac/semantics/desugar_sched.at` 行 1354 单行修复补齐 `|| (kind_is(pg, ast, p_decl, "block") && ds_async_body(pg, ast, links, src, p_decl))`，及 `tests/m9/product/1536/replay.py` 新增 5 项 F-09 回归与正控；工作树干净，`aac/semantics/desugar_source.at` 维持 **427,833 B** `+0 B` `< 429,632 B`，`aac/hir/core_hir.at` 维持 **524,184 B** 未改，`tests/aac-syntax/semantic_driver.at` 零修改）。
- **v5 产物摘要（`P=/home/zpm/autostack/plan-artifacts/plan-1536`）**：CLI `0960086db9a8…`、post-1537 `aav` `19fdf9befee1…`、`m9_1536_abc` `9c25e3798a6b…`、`m9_1536_sched` `0e0b1b92d66b…`、`m9_1536_facts` `07ce068bba16…`；Debug SDK（`$P/pair09/sdk`，`sdk_digest=5df16f49b591…`，manifest `d381428d97df…`）；静态 Gen2 SDK（`$P/gen2-v8/sdk`，`sdk_digest=f32e6bca35f0…`，manifest `ff6f88082abb…`）；三代 C1（`$P/m7-c1-v8`，`--fresh`，默认 15s 预算，0 timeout / 0 `adapter_error`，2658.04s，收据 `a0e22e5bbd56…`），Gen2 == Gen3 四件零字节差（`compile/aac1053-compile.exe=4d78f4abdc9b…`，`compile/s.abc=11001d46f5ff…`，`boot/aac1054-gen{2,3}.exe=39d7f8738df7…`，`boot/s.abc=1d56407b8606…`）。
- **v5 全量门禁结果**：`replay.py --self-test` 50/50（0.0006s）；`scheduler.py` 51/51。Debug SDK：`1536/replay.py` **56/56 PASS（2.903s）**、`1535/replay.py` **114/114 PASS（7.296s）**、`1534/replay.py` **32/32 PASS（3.686s）**；Gen2 SDK：`1536/replay.py` **56/56 PASS（1.891s，与 Debug 0 差异）**、`1535/replay.py` **114/114 PASS（4.915s）**、`1534/replay.py` **32/32 PASS（2.635s）**。460 真实 ABC `794 B`（`ecd40164fc30…`）在 post-1537 AAV 与 Rust AV `m9_1536_abc` 均返回 `42`（`parked=1, woken=1, live_text=0`）。`auto-test-cases --lib ac_gen1` **31/31**、`aace-module-dependencies` 0 违例、RACE 默认不变、`spark_gen1` **5/5**、`spec_param_hir` **4/4**、`m7_generated_frontend_default` **6/6**、`m7_c1_three_gen_certification` **4/4**（CL 821/821 零差：`647 PASS / 101 named_gap [26 M8-DIAG-TAXONOMY] / 4 FAIL / 0 adapter_error / 69 no_paired`）；`cargo t --run-prepared`（`$P/final05-run`，`93423fac9615…`，`17.925s`，`gate_passed=true`）`ace-aac-syntax` **13/13**、`ace-aac-gen1` **88/88**（13 excluded / 1 native_unselected）。停止在 v5 冻结态，转第五轮独立复审。

**2027-01-01 · T-06 第五轮独审 `needs_fix`。** [第五轮独审](../reviews/plan-1536.md#round5)（`plan-1536-dev@e8aad8f676`）核 `09b1cf41c4`：F-09 全部 19 项跨挂起逃逸探针与 1534 约束错共存探针全通过，双 SDK `1536` 56/56、`1535` 114/114、`1534` 32/32、三代固定点 4/4 与 CL 821/821（647 PASS）全绿；但检出 `09b1cf41c4` 新引入的 1 项回归 **F-10**：`ds_closure_direct_sync_only` 对 `block && ds_async_body` 一律置 `in_async_block = true`（返回 `3` 禁止提升），致使带形参的 `fn work(n int) ~int` / `#[async] fn work(n int) int` 中仅在挂起前同步消费的合法局部闭包（以及无 `sleep`/捕获 `var int` 的局部闭包）在 `ds_wrap_async_fn` 包装 `__fc` 后未提升，触发 `semantic/hir.reference`（v2/v3/v4 均 `clean`）。在已授权的追加修复额度内（第 2/3 轮），转原树按 `async_body_row` 精确判定挂起点并重建 v6 候选后进入第六轮独立复审。

### 2027-01-01 · Round-5 阻断缺陷修复与 v6 候选冻结回执（`plan-1536-dev@391ae1d081`）

- **冻结提交与边界**：在 `plan-1536-dev`（保留五轮评审 `e8aad8f676`）上冻结 v6 候选提交 `391ae1d081`（增量 `e8aad8f676..391ae1d081` 仅改 2 文件 `+103 / -1`：`aac/semantics/desugar_sched.at` 恢复 `in_async_block` 仅判 `async-block`，新增 `ds_direct_async_owner` / `ds_is_direct_sleep_in_owner` 与 `async_body_row` 追踪，使 `~T`/`#[async]` 函数体内的局部闭包仅在存在直接归属该异步体的跨挂起点（`sleep`/`.wait`，与 `resources.at:1718` 同构）或嵌套/别名逃逸时延后，同步消费均正常提升、`B16` ABC 恢复紧凑 `842 B`；`tests/m9/product/1536/replay.py` 新增 7 项 F-10 回归与正控；工作树干净，`aac/semantics/desugar_source.at` 维持 **427,833 B** `+0 B` `< 429,632 B`，`aac/hir/core_hir.at` 维持 **524,184 B** 未改，`tests/aac-syntax/semantic_driver.at` 零修改）。
- **v6 产物摘要（`P=/home/zpm/autostack/plan-artifacts/plan-1536`）**：CLI `0960086db9a8…`、post-1537 `aav` `19fdf9befee1…`、`m9_1536_abc` `9c25e3798a6b…`、`m9_1536_sched` `0e0b1b92d66b…`、`m9_1536_facts` `07ce068bba16…`；Debug SDK（`$P/pair10/sdk`，`sdk_digest=6ed9da51c632…`，manifest `22d0a69ca77a…`）；静态 Gen2 SDK（`$P/gen2-v9/sdk`，`sdk_digest=156215e9b518…`，manifest `bf7a4446c1e2…`）；三代 C1（`$P/m7-c1-v9`，`--fresh`，默认 15s 预算，0 timeout / 0 `adapter_error`，2652.84s，收据 `d74835dbd733…`），Gen2 == Gen3 四件零字节差（`compile/aac1053-compile.exe=3b6b07a06d46…`，`compile/s.abc=6537c4f4f6cc…`，`boot/aac1054-gen{2,3}.exe=1c7cd0b94dcf…`，`boot/s.abc=99d62c152e4d…`）。
- **v6 全量门禁结果**：`replay.py --self-test` 50/50（0.0006s）；`scheduler.py` 51/51（0.351s）。Debug SDK：`1536/replay.py` **63/63 PASS（2.789s）**、`1535/replay.py` **114/114 PASS（6.630s）**、`1534/replay.py` **32/32 PASS（3.337s）**；Gen2 SDK：`1536/replay.py` **63/63 PASS（2.192s，与 Debug 0 差异）**、`1535/replay.py` **114/114 PASS（4.837s）**、`1534/replay.py` **32/32 PASS（2.650s）**。460 真实 ABC `794 B`（`ecd40164fc30…`）在 post-1537 AAV 与 Rust AV `m9_1536_abc` 均返回 `42`（`parked=1, woken=1, live_text=0`）。`auto-test-cases --lib ac_gen1` **31/31**、`aace-module-dependencies` 0 违例、RACE 默认不变、`spark_gen1` **5/5**、`spec_param_hir` **4/4**、`m7_generated_frontend_default` **6/6**、`m7_c1_three_gen_certification` **4/4**（CL 821/821 零差：`647 PASS / 101 named_gap [26 M8-DIAG-TAXONOMY] / 4 FAIL / 0 adapter_error / 69 no_paired`）；`cargo t --run-prepared`（`$P/final06-run`，`03c6af21115b…`，`17.898s`，`gate_passed=true`）`ace-aac-syntax` **13/13**、`ace-aac-gen1` **88/88**（13 excluded / 1 native_unselected）。停止在 v6 冻结态，转第六轮独立复审。

**2027-01-01 · T-06 第六轮独审 `pass`。** [第六轮独审](../../reviews/plan-1536.md#round6)（`plan-1536-dev@4abace2aaf`）核冻结 v6 候选 `391ae1d081`：零阻断缺陷，F-10 闭合 7/7、F-09 保活 9/9、新增 16/16 边缘对抗探针全通过；Debug/Gen2 双 SDK `1536` 63/63（`3.538s`/`2.966s`，0 差异）、`1535` 114/114、`1534` 32/32、三代固定点 `Gen2 == Gen3` 4/4 零字节差、CL 821/821 零差（`647 PASS / 101 named_gap [26 M8-DIAG-TAXONOMY] / 4 FAIL / 0 adapter_error`）、`m7_c1_three_gen_certification` 4/4、`ac_gen1` 31/31、默认 RACE 与硬边界全部通过；定稿 SD-01～SD-03 与 `D-1529-01` 保持 `OPEN`。

### 2027-01-01 · T-07 合入、规范沉淀与归档回执（`master@2a795be2d5`）

`stage: merge` · `outcome: pass`。`plan-1536-dev`（18/18 `git range-diff` 全 `=`，`git diff --check` 零告警，`aace-module-dependencies` 0 违例）变基至最新 `master@d535c0dbc3` 后重建 `m8-aace-cli`（`e79854b460ef…`）复跑 Gen2 SDK `1536/replay.py` **63/63 PASS**（`2.978s`）与 `ac_gen1` **31/31 PASS**，快进合入 `master@2a795be2d5`。已发布规范增量 SD-01（`aac-complete-semantics.md` §8）、SD-02（`aac-mir-lowering.md` §2/§7）、SD-03（`aac-certification.md` §10）、正式报告 [plan-1536.md](../../reports/plan-1536.md)、路线与 `D-1529-01`（继续保持 `OPEN` 交 1539 联验关闭）并归档至 `docs/plans/archive/1536-m9-suspension-borrow-checks.md`（`2baf3329d4`）。

- **守卫清理回执（2027-01-01）**：核对 `plan-1536-dev` 为 `master` 祖先且工作树干净后，移除 `/home/zpm/autostack/.wt/lang-1536/{auto-lang,auto-parser,auto-down}`（`auto-lang` 3.256s / `auto-parser` 0.157s / `auto-down` 0.039s，删除分支 `plan-1536-dev`）与 `/home/zpm/autostack/plan-artifacts/plan-1536`（3.293s），共回收 `173,656` 个文件 / `61,867,559,102 B`（约 57.62 GiB，0 符号链接；产物 `62,146` 文件 `12,625,678,091 B` + 工作树 `111,510` 文件 `49,241,881,011 B`），已更新 `plan-artifacts/.retention/policy.json` 状态为 `deleted`（保留归档报告 SHA-256 `f768a61329e3…`、复审 SHA-256 `532d00458a62…`）。

## 10. 待澄清事项

T-01 由执行人核 1535 接口能否在改写前取到原调用并在重解析后唯一关联。缺失时由原生产方补齐，以 V-01、02 复验再接入，不并写 1534 的驱动。若 V-04 发现 AAC 产出本身无效，由本案追至首处分歧并修复编译侧，不能转记为 1537 的执行缺口。
