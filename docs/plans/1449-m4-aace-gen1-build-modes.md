---
plan_id: PLAN-1449
status: executing
feature_name: "M4 · Gen1 debug 与 release 构建、真实消费与同源差分"
author: [Codex]
created_at: 2026-12-24
updated_at: 2026-12-24
plan_revision: 2
supersedes_spec_components: [docs/specs/auto-ac/aac-service-boundary.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac]
current_step: 0
total_steps: 6
---

# [PLAN-1449] M4 · Gen1 debug 与 release 构建、真实消费与同源差分

## 0. 变更摘要

2026-12-24 · r2。Gen1 只提供 `debug`、`release`。原生开发统一走直接 AC，优化构建暂借 A2R 使用 LLVM。原 A2R 参数保留为内部回归对照，取消 rustc Cranelift 实验。

2026-12-24 · r1。用户同意统一 Gen1 开发入口。接 [1447](archive/1447-m4-aace-gen1-preparation-cache.md) 的预制复用与 [1448](archive/1448-m4-aace-gen1-direct-ac.md) 的直接原生编译器。两案均复审合入 `aace-dev` 后启动。

## 1. 目标

开发者能在标准原生开发构建和优化构建之间选择，在同一套真实 Auto 用例上查实运行了哪个编译器、结果是否一致以及何时能缩短周转。构建失败可明确回到已验版本。

## 2. 架构方案

以 `prepare-gen1` 为唯一正式制备入口。统一发布、身份准入、缓存隔离与差分，复用两案实际实现。把制备模式、前端配置、RACE/AACE 实现选择、用户程序执行目标分别记录。1449 交付后拟让 Spark 上省略模式的命令使用 `debug`。此前保留现有命令行为。不调整 M5 产品选项、M7 自举认证或 M8.5 迁移门。

## 3. 技术栈

Spark Linux ARM64，既有 Gen0、Auto 语义模块、A2R、rustc LLVM、直接 AC/Cranelift、Bridge、Worker、LLD 和 AV。沿用现有稳定工具链，无 nightly 依赖。

## 4. 需求分析与背景调查

[Design 78 §2.2](../design/78-v06-aace-and-product-architecture.md#m4-gen1) · [M4 第五批](../design/strategy/v06-m4-delivery-roadmap.md#gen1) · [规范总览](../specs/overview.md) · [1406 复建](archive/1406-m35-spark-aac-native.md) · [本机服务](../specs/auto-ac/aac-service-boundary.md) · [认证范围](../specs/auto-ac/aac-certification.md)

- 立案基面 `aace-dev@68a8f25d8`。开工前记录两个合入点，核 1447 的强制冷建、命中与拒绝证据，复建 1448 的完整语义入口并实际得到 ABC。两项缺一即保持等待，不消费其他专树的临时二进制。
- `tests/aac-gen1/src/lib.rs` 的 `prepared_compile`、`admit_compile_from`、`prepared_worker`、`prepared_bridge` 和 `src/bin/gen1-worker.rs` 都有身份读取，部分读取按进程缓存。`gen-next.rs`、`aac-cert.rs` 也消费制备清单。1430 的 `tests/aac-syntax/src/m4_checked_events.rs` 读取摘要，按实际合入版本核对。不能只在制备器做模式校验。
- 本案独占统一参数、两案实现的组合、清单版本、Worker 消费和跨模式测试。1446 已归档至 `aace-dev@c25b9f451`。[1430](../reports/plan-1430.md) 已合入 `aace-dev@5747df5bf` 并验证 1446 形参。V-05 的事件输入已就绪，开工后与 1406 标量闭环一并验证。1432 已完成同版重放与宿主参考对照。

**并行交接（2026-12-24）。** [三案边界](../design/strategy/v06-m4-delivery-roadmap.md#parallel)沿用本案的制备、模式清单、消费准入及 V-05 责任。1450 负责外部事件投影与调用，1451 负责生成包锁和独立角色样本。本案不等待两者。本案若后合入，按实际源码差额重建 Gen1 并重放受影响的事件、形参与拒绝用例；若先合入，向后续计划交付模式入口和身份。1454 统一复验。

## 5. 详细设计

1. 拟交 `prepare-gen1 [--mode debug|release] [--cache-dir <绝对目录>] [--cold] <新绝对目录>`。Spark 保持 `ACE_PREPARE_GEN1_COMPILE_ONLY=1`。省略模式与显式 `debug` 走同一入口，复用 1448 的直接 AC → Cranelift，不调用 rustc 生成 Gen1。`release` 暂用 A2R → rustc/LLVM，固定实测优化级并保留溢出、断言、ABI、资源与陷阱约束。未来直接 AC → LLVM 可在同一模式下替换后端，另行验证，本案不实现。未知模式、冲突或工具缺失直接报错。
2. 绑定生效模式、实际生成路径、代码生成后端、源码与标准库闭包、工具版本与参数、ABI、运行库、编译器和配套工具摘要。1447 缓存按模式和实际实现隔离，隐式和显式 `debug` 在其余输入相同时可复用。仅 A2R 路径使用 rustc 增量目录。后端或优化参数变化必须失效，旧清单不得冒充任一模式。保留旧版重制备与显式回退说明，不授予自举认证资格。
3. 消费时在启动前核实际工具、来源与预期模式，进程内缓存不能让前一目录冒充当前组合。每个模式独立进程、目录、运行记录和工具清单。验证取消、写入失败、重试及显式选择上一良品，记录首次失败，不用回退结果覆盖。
4. 在隔离的测试入口保留同版源码、同版工具及 1406 原参数的 A2R 冷建对照。原始清单只在对照侧使用，不能作为公开模式或失败时的自动替代。两模式先各对独立预期，再互比并复核原基线。追踪用户源码 → 实际 Gen1 → 报告、受检结果与 ABC → Worker、Bridge → 执行。预先列明可忽略的路径与时间等非语义字段；其余差异逐项失败归责。固定输入比较 ABC 字节与执行，不能要求不同模式的宿主 ELF 字节相等。
5. 在 `docs/guides/gen1-build-modes.md` 交使用、诊断、复建、适用范围和回退方法。更新 M4 路线及 Design 78 的交付事实，列出两模式的实现、默认调用的迁移和性能数据，禁止外推到完整多代能力。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | docs/specs/auto-ac/aac-service-boundary.md | 由原参数 A2R 预制过渡到仅 `debug`、`release`，记录省略模式时的选择、真实后端绑定、消费准入、旧基线隔离与回退 | 防止不同模式或世代交叉认领 | AC-01、AC-02、AC-03 |

## 6. 测试设计

执行记录见 §9。按 1406 §9 在新专树准备三库、工具和环境。制备沿用该案 32768 KiB 主线程栈设置，用例保留原执行预算。T-01 复建原 A2R 对照。T-02 后在独立目录分别验省略模式和两种显式调用。T-03 补跨进程拒绝和差分，用例不得因缺制备静默跳过。

```bash
unset ACE_PREPARE_GEN1_RUSTC_INCR
(ulimit -s 32768 && target/debug/prepare-gen1 "$P/default") || exit 1
AAC1053_GEN1_DIR="$P/default" cargo test --offline --locked -p ace-aac-gen1-conformance --features spark-integration --test spark_gen1 -- --test-threads=1 || exit 1
for mode in debug release; do
  (ulimit -s 32768 && target/debug/prepare-gen1 --mode "$mode" --cache-dir "$P/cache" "$P/$mode") || exit 1
  AAC1053_GEN1_DIR="$P/$mode" cargo test --offline --locked -p ace-aac-gen1-conformance --features spark-integration --test spark_gen1 -- --test-threads=1 || exit 1
done
```

| 用例 | 输入与可核结果 | 验收 |
|---|---|---|
| V-01 | 省略模式和显式 `debug` 在禁用 A2R 的生成阶段均可冷建，追到直接 AC 与 Cranelift。核 `release` 实际调用 A2R、rustc/LLVM 及生效优化参数。拒绝 `fast`、`dev`、`baseline`、未知模式及冲突参数。分别使直接发射或 rustc 不可用，须报原失败且不换路 | AC-01 |
| V-02 | 同根缓存中核默认与显式 `debug` 可复用，两模式互不命中。同一模式改后端身份或优化参数须失效。混换模式、编译器、旧清单、运行库或工具，保持一项摘要合法以排除只查单个字段。制备器、直接读取者和 Worker 均在各自消费边界拒绝错件，不能启动错误程序。模拟失败后显式回原组合成功 | AC-01 |
| V-03 | `spark_gen1` 同源实跑 `2 + 3 * 4` → 14、`missing_name` → 明确拒绝且无新 ABC、257 → 宽值 257、恢复 → 14。核报告、阶段、原位置、受检 HIR 与 ABC，核进程、用户 ELF、退出通道和运行结果。另以 `81 - 38` → 43 防止常量代跑 | AC-02 |
| V-04 | 区分正常 70、除零 `mn.trap.div-zero`、未开放集合与 provider 拒绝、再执行 42。对比较器注入一处位置偏移、错误 ABC 或错结果，必须能报出差异。项目样本不得越过已交能力边界 | AC-02 |
| V-05 | 1430 已合入时用真实 `AAC1047_HIR=events` 补 Counter 两次调用 (7,7) → (12,5) 及错实参拒绝，核同源受检结果。按 1446 交件重验 spec 形参，核旧 `-30` 断言已翻转及坏实参诊断。暂缺时具名交 M4 冻结复验，不宣称覆盖 | AC-02 |
| V-06 | 同一版同输入、固定工具和预算，成对比较强制冷建、同一模块实改、无变复用及单例/一组小例/较复杂已支持样本。分报 Cargo、预制各阶段、用例编译、执行、总壁钟及峰值内存，列样本数、中位、范围和各模式适用点 | AC-03 |

work、review 运行定向负控、`cargo t ace-aac-gen1 ace-aac-host ace-aac-bridge ace-native`，以及 `cargo test --offline --locked -p ace-aac-bridge --test spark_hosted -- --test-threads=1`。核旧认证调用者的参数与清单回归。涉及共享 A2X、AV 或前端时补 `ace-a2x`、`ace-av`、`ace-aac-frontend` 及实际受影响消费者。merge 核冻结并集，列排除与未执行。正式压力套件另行安排。

## 7. 验收标准

- AC-01 · work · V-01、02 证明仅两种公开模式，省略模式等同 `debug`，两种生成路径真实且隔离，错代、降级和混用拒绝，显式回退成功。
- AC-02 · work · V-03～05 的适用项通过，各模式与独立判据及原基线一致，差分负控有效。未就绪的事件项在 M4 出口指定重放责任，不能冲抵必验样本。
- AC-03 · work · V-06 给出实际周转与适用场景。按完整预制 ≤20 s、单模块编辑目标 5～10 s（更快亦可）、无变 ≤1 s 分项报告，目标只计预制，另列含 Cargo 的端到端时间。差距明确阶段和后续负责人。分别报告构建时间与 Gen1 执行时间，未证实提速时保留实测结论，不按用例大小自动切换。
- AC-04 · review · 独立重放一对模式、一次错代拒绝、一次回退和一个未用过的合法输入，审计首次失败、比较规则、SD-01、格式和告警。
- AC-05 · merge · 冻结并集、交付清单与使用说明一致，明确 M4 冻结补验、默认行为及 M7/M8 认证边界。

## 8. 执行步骤

仅在 Spark 实施。开工时从含已核输入的 `aace-dev` 显式创建 `plan-1449-dev` 专树 `~/.codex/worktrees/lang-1449/auto-lang`，记录起点和差额。登记 `P=~/autostack/plan-artifacts/plan-1449`，缓存、临时输入、收据和日志限本案目录，不建链接。计划簿记留在 Spark `master`。按下列编号跟踪，完成时在 §9 记录命令、提交、首败、复验、数量、排除与耗时。

- [ ] T-01 · work · 先验 1447、1448 两个合入点，重建各自交件，清点 §4 全部清单读写者，建立独立的 1406 原参数冷建对照。核 V-01 基准。AC-01。
- [ ] T-02 · work · 接 T-01，统一 `prepare-gen1.rs`、`lib.rs` 的模式分发与发布，复用两案实现，补默认调用、无效模式和缺工具测试。V-01，AC-01。
- [ ] T-03 · work · 接 T-02，接 `gen1-worker.rs` 与适用消费入口，在 `tests/aac-gen1/tests/spark_gen1.rs` 或其子模块补错件、恢复、同源差分和变异控制。V-02～05，AC-01、02。
- [ ] T-04 · work · 接 T-03，执行 §6 各组、计时与选型，交指南和事件复验记录。V-05、06，AC-02、03。
- [ ] T-05 · review · 接 T-04，独立按 §6 核实程序来源、对照与失败恢复。AC-04。
- [ ] T-06 · merge · 接 T-05，核冻结并集和批量回归到期，合入 `aace-dev`，落实 SD-01、路线、归档及守卫清理。AC-05。

## 9. 复审记录

2026-12-24 · stage: new · PLAN-1449 r1 · outcome: pass · next: work / T-01（1447、1448 均复审合入且可复建后）。用户同意第五批方案，范围见 Design 78 §2.2 与本案 §1～8。未开工，未运行验收。

2026-12-24 · stage: new · PLAN-1449 r2 · outcome: pass · next: work / T-01（1447、1448 均复审合入且可复建后）。按用户确认的两种构建模式修订 [Design 78 §2.2](../design/78-v06-aace-and-product-architecture.md#m4-gen1) 与本案交接及验收。仍为 drafting 0/6，未实施、未运行 §6。

2026-12-24 · 进度核对 · 1430 和 1446 已交，V-05 的适用条件已满足。1447 已有缓存命中记录，1448 已有原生 ELF 和 ABC 对照。两案都还在专树验证，须分别复审合入，再在本案独立复建。保留 drafting 0/6，不提前执行 T-01。

2026-12-24 · 开工核对。1447、1448 已分别合入 `1d49876c01`、`60a30cab18`。`plan-1449-dev` 自 `aace-dev@8472c2b47a` 建树，已含 1432。T-01 执行中，按本案独立复建、核消费方与基线，尚未计入完成步骤。

## 10. 待澄清事项

由本案按 V-01、06 实测选择并记录 `release` 的 LLVM 优化级。1448 已交完整入口。若本案复建失败，保留失败并复验，禁止以 A2R 替代 `debug`。
