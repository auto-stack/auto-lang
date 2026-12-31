---
plan_id: PLAN-1536
status: executing
feature_name: m9-suspension-borrow-checks
author: [Codex]
created_at: 2026-12-30
updated_at: 2026-12-31
plan_revision: 2
priority: P1
milestone: v0.6-M9
depends_on: [PLAN-1535]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac/aac-complete-semantics, auto-ac/aac-mir-lowering, auto-ac/aac-certification]
current_step: 0
total_steps: 8
---

# [PLAN-1536] M9 · 跨挂起借用检查与活值事实

## 0. 变更摘要

**r2 · 2026-12-31**　用户批准提前建专树做测试准备。仅 T-00 可独立执行，原 T-01 起的产品依赖、验收与合入顺序不变。

沿用 1370 的同步消费和异步捕获对照。在 1535 共用检查入口上补足静态判定、准确诊断、挂起点持有事实与合法 ABC 的独立准入。交 1538 消费，运行时责任归 1537。

## 1. 目标

闭包已同步读完借用值时，允许将标量结果交给异步体。异步体捕获仍借用局部值的闭包时，在原调用处拒绝。分别说明挂起时谁仍持有值、哪些借用已经结束、谁负责清理。

## 2. 架构方案

先从原文核实捕获绑定和实际使用，再经现有异步改写、重解析和共享检查核对。保留原位置与受检结果的关联。用独立消费者核实生成的 ABC 包含真实异步操作。运行结果与静态结论分别验收。

## 3. 技术栈

Spark Linux ARM64，Auto AAC、离线 AACE SDK、Python 3 专测及 Rust `ace-av-core` 独立准入。按[共同门禁](../design/strategy/v06-m9-m13-delivery-roadmap.md#m9-gates)制备同源候选，保留 RACE 默认与双轨。

## 4. 需求分析与背景调查

依据[规范总览](../specs/overview.md)、[Design 86 §2.1](../design/86-v06-typed-instances-and-task-lifetimes.md#m9-product)及[产品批次](../design/strategy/v06-m9-m13-delivery-roadmap.md#m9-product)。产品基线为 `v0.6-M8.5@8fa5460e5f`。实施接 [1535](1535-m9-borrow-move-consistency.md) 已验收的资源检查、原文定位及降糖入口。与 1534 的实例诊断并行，第二波 `semantic_driver.at` 由 1534 独写。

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

**T-00 独立准备。** 从本树原始 case 提取源码，保留末尾 LF。准备1370 的 460/470 原文、改名与移位、改加数、同步后再捕获和恢复，准备真实 ABC 独立准入工具及拒绝判据，反控错误阶段、旧位置和错误产物。用 `python3 -B tests/m9/product/1536/replay.py --self-test` 核验用例及断言的区分能力。独立准入工具按下列显式开发构建命令制备，核已有同源样本或工具级正反控。工具自检、历史样本与真实候选分列。不得使用在途上游 SDK 或手工填补产品事实。

以下均未执行。T-01 在 `tests/m9/product/1536/replay.py` 接入候选专测，改前按下述 CLI 命令记录两例。T-04 用真实候选补验 `tests/aac-syntax/examples/m9_1536_abc.rs`，复用 [execute_scheduler_auto_mir](../../tests/aac-syntax/tests/aac1050_mir.rs#L3809) 的所有者和 [verify_abc_bytes](../../crates/av-core/src/abc_verify.rs#L386) 作外部判据。工具与 SDK 从当前提交显式制备，`CLI`、`SDK`、`AAC1053_GEN1_DIR` 均用本案绝对路径，复验使用新输出目录。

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

从 Spark 已提交的 `master` 建 `~/autostack/.wt/lang-1536/auto-lang`、`plan-1536-dev`，登记 P、实际基面和同组只读依赖，不建链接。T-00 后保留原树。待 1535 独立复审通过并合入后，同步含前置的主线，核对输入及接口变化，重放准备项，再执行 T-01。主检出仅簿记。

- [ ] T-00 work · 独立于上游，仅写 `tests/m9/product/1536/` 和 `tests/aac-syntax/examples/m9_1536_abc.rs`，完成 §6 测试准备及自检，记录可复用输入和未验项。不得改产品、例外表或提前签收 AC。

- [ ] T-01 work · 核 1535 交件，接入 §6 专测并复现 V-01、02，定位原节点、重写和首次拒绝，AC-01、02。
- [ ] T-02 work · 接 T-01，在 desugar_source.at、desugar_sched.at 与资源模块接入捕获来源和挂起事实，核 V-01、03、05，AC-01。
- [ ] T-03 work · 接 T-02，接入拒绝定位，更新 ac_gen1.rs 的 470 例外、实数断言和反控，核 V-02、03，AC-02。
- [ ] T-04 work · 接 T-02，对接 §6 独立准入入口，核合法源码至 ABC 全链和变异，V-04，AC-03。
- [ ] T-05 work · 接 T-03、04，重建候选并跑 §6，冻结交 1538、1537 与 1539 的依据，AC-01～03。
- [ ] T-06 review · 接 T-05，停写独审冻结提交和适用检查，发现问题回原树修复再审，AC-04。
- [ ] T-07 merge · 接 T-06，按 AC-05 复验合入，更新规范、路线和债务覆盖，归档并据实核对清理。

## 9. 复审记录

2026-12-30 · `stage: new` · PLAN-1536 r1 · `outcome: pass`（仅计划制订）· `next: work` 待确认及 1535 交付。用户已同意首批立项。未建实施树、制备或运行产品验证。

2026-12-31 · `stage: new` · PLAN-1536 r2 · `outcome: pass`。用户确认 1534、1536 测试工具和用例先行，1538、1539 仅整理验收输入。依据 `54d07862eb` 的 r1 与本次 §0、§6、§8 限定调整。`next: work` 仅 T-00，T-01 仍待 1535 交付。

## 10. 待澄清事项

T-01 由执行人核 1535 接口能否在改写前取到原调用并在重解析后唯一关联。缺失时由原生产方补齐，以 V-01、02 复验再接入，不并写 1534 的驱动。若 V-04 发现 AAC 产出本身无效，由本案追至首处分歧并修复编译侧，不能转记为 1537 的执行缺口。
