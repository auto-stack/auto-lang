---
plan_id: PLAN-1449
status: archived
feature_name: "M4 · Gen1 debug 与 release 构建、真实消费与同源差分"
author: [Codex]
created_at: 2026-12-24
updated_at: 2026-12-24
plan_revision: 2
completion_kind: delivered
supersedes_spec_components: [docs/specs/auto-ac/aac-service-boundary.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac]
current_step: 6
total_steps: 6
---

# [PLAN-1449] M4 · Gen1 debug 与 release 构建、真实消费与同源差分

## 0. 变更摘要

2026-12-24 · r2。Gen1 只提供 `debug`、`release`。原生开发统一走直接 AC，优化构建暂借 A2R 使用 LLVM。原 A2R 参数保留为内部回归对照，取消 rustc Cranelift 实验。

2026-12-24 · r1。用户同意统一 Gen1 开发入口。接 [1447](1447-m4-aace-gen1-preparation-cache.md) 的预制复用与 [1448](1448-m4-aace-gen1-direct-ac.md) 的直接原生编译器。两案均复审合入 `aace-dev` 后启动。

## 1. 目标

开发者能在标准原生开发构建和优化构建之间选择，在同一套真实 Auto 用例上查实运行了哪个编译器、结果是否一致以及何时能缩短周转。构建失败可明确回到已验版本。

## 2. 架构方案

以 `prepare-gen1` 为唯一正式制备入口。统一发布、身份准入、缓存隔离与差分，复用两案实际实现。把制备模式、前端配置、RACE/AACE 实现选择、用户程序执行目标分别记录。1449 交付后拟让 Spark 上省略模式的命令使用 `debug`。此前保留现有命令行为。不调整 M5 产品选项、M7 自举认证或 M8.5 迁移门。

## 3. 技术栈

Spark Linux ARM64，既有 Gen0、Auto 语义模块、A2R、rustc LLVM、直接 AC/Cranelift、Bridge、Worker、LLD 和 AV。沿用现有稳定工具链，无 nightly 依赖。

## 4. 需求分析与背景调查

[Design 78 §2.2](../../design/78-v06-aace-and-product-architecture.md#m4-gen1) · [M4 第五批](../../design/strategy/v06-m4-delivery-roadmap.md#gen1) · [规范总览](../../specs/overview.md) · [1406 复建](1406-m35-spark-aac-native.md) · [本机服务](../../specs/auto-ac/aac-service-boundary.md) · [认证范围](../../specs/auto-ac/aac-certification.md)

- 立案基面 `aace-dev@68a8f25d8`。开工前记录两个合入点，核 1447 的强制冷建、命中与拒绝证据，复建 1448 的完整语义入口并实际得到 ABC。两项缺一即保持等待，不消费其他专树的临时二进制。
- `tests/aac-gen1/src/lib.rs` 的 `prepared_compile`、`admit_compile_from`、`prepared_worker`、`prepared_bridge` 和 `src/bin/gen1-worker.rs` 都有身份读取，部分读取按进程缓存。`gen-next.rs`、`aac-cert.rs` 也消费制备清单。1430 的 `tests/aac-syntax/src/m4_checked_events.rs` 读取摘要，按实际合入版本核对。不能只在制备器做模式校验。
- 本案独占统一参数、两案实现的组合、清单版本、Worker 消费和跨模式测试。1446 已归档至 `aace-dev@c25b9f451`。[1430](../../reports/plan-1430.md) 已合入 `aace-dev@5747df5bf` 并验证 1446 形参。V-05 的事件输入已就绪，开工后与 1406 标量闭环一并验证。1432 已完成同版重放与宿主参考对照。

**并行交接（2026-12-24）。** [三案边界](../../design/strategy/v06-m4-delivery-roadmap.md#parallel)沿用本案的制备、模式清单、消费准入及 V-05 责任。1450 负责外部事件投影与调用，1451 负责生成包锁和独立角色样本。本案不等待两者。本案若后合入，按实际源码差额重建 Gen1 并重放受影响的事件、形参与拒绝用例；若先合入，向后续计划交付模式入口和身份。1454 统一复验。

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

- [x] T-01 · work · 先验 1447、1448 两个合入点，重建各自交件，清点 §4 全部清单读写者，建立独立的 1406 原参数冷建对照。核 V-01 基准。AC-01。
- [x] T-02 · work · 接 T-01，统一 `prepare-gen1.rs`、`lib.rs` 的模式分发与发布，复用两案实现，补默认调用、无效模式和缺工具测试。V-01，AC-01。
- [x] T-03 · work · 接 T-02，接 `gen1-worker.rs` 与适用消费入口，在 `tests/aac-gen1/tests/spark_gen1.rs` 或其子模块补错件、恢复、同源差分和变异控制。V-02～05，AC-01、02。
- [x] T-04 · work · 接 T-03，执行 §6 各组、计时与选型，交指南和事件复验记录。V-05、06，AC-02、03。
- [x] T-05 · review · 接 T-04，独立按 §6 核实程序来源、对照与失败恢复。AC-04。
- [x] T-06 · merge · 接 T-05，核冻结并集和批量回归到期，合入 `aace-dev`，落实 SD-01、路线、归档及守卫清理。AC-05。

## 9. 复审记录

2026-12-24 · stage: new · PLAN-1449 r1 · outcome: pass · next: work / T-01（1447、1448 均复审合入且可复建后）。用户同意第五批方案，范围见 Design 78 §2.2 与本案 §1～8。未开工，未运行验收。

2026-12-24 · stage: new · PLAN-1449 r2 · outcome: pass · next: work / T-01（1447、1448 均复审合入且可复建后）。按用户确认的两种构建模式修订 [Design 78 §2.2](../../design/78-v06-aace-and-product-architecture.md#m4-gen1) 与本案交接及验收。仍为 drafting 0/6，未实施、未运行 §6。

2026-12-24 · 进度核对 · 1430 和 1446 已交，V-05 的适用条件已满足。1447 已有缓存命中记录，1448 已有原生 ELF 和 ABC 对照。两案都还在专树验证，须分别复审合入，再在本案独立复建。保留 drafting 0/6，不提前执行 T-01。

2026-12-24 · 开工核对。1447、1448 已分别合入 `1d49876c01`、`60a30cab18`。`plan-1449-dev` 自 `aace-dev@8472c2b47a` 建树，已含 1432。T-01 执行中，按本案独立复建、核消费方与基线，尚未计入完成步骤。

2026-12-24 · stage: work · PLAN-1449 r2 · outcome: execution_done（T-01～T-04 完成，待 T-05 独立复审）· worktree `~/.codex/worktrees/lang-1449/auto-lang`（`plan-1449-dev`，基面 `aace-dev@8472c2b47a`，提交 `3040d2f5cd678ffe691b710f42ab85ea5823db9e`）· 材料 `~/autostack/plan-artifacts/plan-1449/`。依赖 1447 `aace-dev@1d49876c01`、1448 `aace-dev@60a30cab18`（均已复审归档）。指南 `docs/guides/gen1-build-modes.md` 与 SD-01 `docs/specs/auto-ac/aac-service-boundary.md#plan-1449-gen1-debug-与-release-构建模式真实消费与同源差分2026-12-24` 在工作分支；路线/Design/报告/归档留 T-06。

- **T-01 基线与清单清点**　核两合入点均在 `aace-dev@8472c2b47a` 祖先；重建 1447 原 A2R 冷建（开发制备器 86.9s，命中 1.87s，收据 `gen0_check 17.7s + a2r_emit 29.5s + rustc 37.5s`）与 1448 直接 AC 探针（99.5s，66 输入/94 装配，ELF 13,075,192 B）；`14/257/43/missing_name` 报告与 ABC（280/140/210 B，SHA-256 `862944cb…`/`1f922985…`/`a299d418…`）两路逐字节一致、AV 值 14/257/43，`missing_name`=`ERROR bind.unresolved 0 23..35` 无 ABC。清点 §4 全部读写者：`lib.rs` 的 `admit_manifest/admit_compile_from/prepared_*`、`gen1-worker`、`gen-next`、`aac-cert`、`m4_checked_events`；新增隔离对照入口 `prepare-gen1-baseline`（同版源码/工具、1406 原参数，清单 `mode=baseline-a2r`/`comparison_only=true`）。**首败/修正**：对照运行库副本追加字节使归档截断（`truncated or malformed archive`），改用独立 target 重建的有效不同字节归档作失效样本；跨模式测试初始因 release 收据 `tool_identity` 尾随换行与清单不等被拒，统一收据 trim 后通过。
- **T-02 模式分发、发布与缓存**　`prepare-gen1` 支持 `--mode debug|release`；Spark 省略模式默认 `debug`。`debug` 直接 AC → 受检 MIR → Cranelift → LLD（复用 1448 管线抽为 `direct_ac.rs`，`rustc_invoked=false`/`a2r_invoked=false`，`IncrementalPolicy::Disabled`，忽略 `ACE_PREPARE_GEN1_RUSTC_INCR`）；`release` 经 A2R → `rustc/LLVM`，固定实测 `opt-level=3`（保留 `debug-assertions=yes`/`overflow-checks=yes`，仅该路使用隔离 rustc 增量）。清单升至 `format=gen1-compile-manifest/3`，绑定 `mode/compile_path/codegen_backend/backend/purpose/target/abi/frontend/implementation/execution_target/key` 及工具/运行库/参数；`tools.manifest` 追加 mode/路径/后端/compiler_key；收据同步并含 `generation_details`/模式化 `skipped_stages`。键含模式/后端/ABI/参数等，默认与显式 debug 同键，debug/release 互不命中；opt1/2/3 键 `a2081de3…`/`1a6e0a65…`/`471b7634…`、对照 `aa0ccdaf…`。`cargo check --lib --bins --tests --features spark-integration` 通过；CLI 单测拒绝 `fast/dev/baseline`/未知、重复冲突、缺值与缺工具；模式缓存隔离与同键复用单测通过。
- **T-03 消费边界、恢复与差分**　`lib.rs` 准入改为 v3 模式/路径/后端/目标/ABI/指纹/ELF/收据/工具全链校验，`prepared_*` 进程内缓存以（目录、预期模式）为键；`admit_compile_from_with_mode` 接受显式预期模式；`ACE_GEN1_MODE` 强制匹配。`gen1-worker` 启动前同一准入并按请求 `mode` 校验；`gen-next` 经 `admit_compile_from`；`aac-cert` 仅接受 release 模式并显式拒绝 debug（不授予自证资格）；`m4_checked_events` 改为 v3 模式校验和按目录/模式缓存。新增 `mode_diff.rs`（预列非语义忽略字段；位置偏移/错 ABC/错结果/报告差异变异单测与未列字段拒绝）及 `spark_gen1.rs` 两案例/三案例：同源跨模式差分含 `43`、错件单字段混换/旧清单/收据/Worker 拒绝与显式回原良品、Worker 跨进程拒绝不启动编译器。`gen1.rs` 旧两行清单断言按新规范改为 v3 并要求旧清单拒绝。取消（`kill -9`）无输出目录、仅留隐藏暂存；重试 `--cold` 17.0s 成功；显式回原 `debug` 得 14；缓存损坏记 `cache_refusals`/隔离重建，工具替换命中并重写清单，截断工具构建前拒绝。
- **T-04 验证、计时与交付**　最终二进制（release 制备器 SHA-256 `9a5a364c…`；对照 `bf0316b4…`）在 `$P/default`（省略=debug 冷建 17.93s）与 `$P/debug`（显式同键命中 `total_ms=161`）、`$P/release`（独立键冷建 71.72s）、`$P/release-hit`（命中 `total_ms=173`）、`$P/debug-cold`（强制冷建 20.86s）、`$P/baseline`（40.44s）制备。`strace` 证实 debug 无 rustc/cargo/A2R，release 调 `rustc --edition 2021 -C opt-level=3 -C debug-assertions=yes -C overflow-checks=yes`。负控（模式/冲突/缺链接器/坏链接器/缺 bridge/`release` 下 `RUSTC=/bin/false`/debug 缩窄能力）均原错非零且不建输出目录。V-05 两模式：`m4::checked_events` 12/12（debug 30.89s、release 0.78s）、`spec_param_hir` 4/4（12.27s/0.62s）；`spark_gen1` 5/5 两模式（debug 32.86s、release 24.33s；新增单例约 4.6s）；`gen1.rs` 4/4（12 ignored，6.58s）。§6 固定组：`ace-aac-gen1 52`、`ace-aac-host 15`、`ace-aac-bridge 11`，`gate_passed=true`（driver 11.42s；`ace-native` 固定组准备因既有 Windows 工具工件缺失失败，按 1448 口径改跑 Spark 直接子集：lib 57/0/2 ignored/1 filtered、spark_object 5/5、spark_elf 1+3、spark_runtime 0/12 ignored，均 PASS）；`cargo test -p ace-aac-bridge --test spark_hosted -- --test-threads=1` 2/2 PASS（2.73s）；新增 `m4_checked_events::admission_tests` 1/1（0.00s）。**V-06 实测（release 制备器；样本数/中位/范围）**：强制冷建 debug 3 样本墙钟 22.04s（18.50–22.13；收据 total 21889ms，check 3026、直接发射 18126、链接 330；峰值 1.58GB），release 3 样本 68.85s（66.28–69.03；total 68724ms，Gen0 2975、A2R 6003、rustc+链接 59559；峰值 1.82GB）；无变复用 debug 0.17s（0.16–0.17，total 164ms）/release 0.16s（0.16–0.17，total 154ms），均 ≤1s；同模块实改（驱动注释 + Cargo 重编 3.71–3.72s）debug 制备 16.82/21.68s，含 Cargo 端到端 20.54/25.39s（中位 22.97s），release 制备 67.75/58.90s，端到端 71.47/62.61s（中位 67.04s），恢复源码重编后制备器 SHA-256 与编辑前一致并命中旧键；1406 对照冷建 40.44s（rustc 30.79s），编译器单例/5 例/复杂样本 0.2303/1.2361/0.2980s，两模式与对照报告/ABC/AV 值逐字节一致。编译器纯执行：debug 单例 0.7555s、5 例 3.7574s、复杂 1.1924s；release 0.0242s、0.1193s、0.0310s；Worker 单例 debug 2.55s/release 1.76s、5 例 12.74/8.71s、复杂 3.06/1.77s（Worker 固定链路约 1.7–1.8s/请求）。编译器峰值 RSS debug 15.3MB、release 6.6MB；Worker 父进程 116/110MB。**选型**：opt1/2/3 冷建墙钟 66.82/72.65/66.82s，编译器 7 样本 5 例中位 0.1201/0.0984/0.0663s，选 `opt-level=3`。**目标结论**：无变 ≤1s 达标；debug 冷建 17.9–22.1s 接近但未稳定 ≤20s（3 样本中位 22.04s）；release 冷建 66.3–69.0s（差约 49s，rustc 57–60s）；单模块编辑 debug 20.5–25.4s（差约 10–15s）、release 62.6–71.5s；未达项阶段/后续负责人见指南 §6.5（直接 AC 发射/直接 LLVM 增量、release 大源 rustc 编译、Cargo 重编）；默认仍 debug，release 显式用于复杂/长语料/性能，不按用例大小自动切换。**显著既有案例**：`spark_gen1` 既有 `compiler_output_changes_and_survives_refusal` 在 debug 模式下 11.37s（>10s，为 1406/1447 原样本且未改；release 更快；新增案例均约 4.6s ≤10s）。**健康**：新文件 rustfmt clean，`git diff --check` clean，无新增告警，`Cargo.toml`/`Cargo.lock` 未改。**未验/排除**：Windows/Aunix、完整 `ace-native` 固定组（工具准备缺口，已跑等价 Spark 子集）、`ace-av` 全组（未改共享 A2X/AV；仅定向 V-05）、正式压力套件与 M7/M8.5。T-05/T-06 待复审后由 review/merge 拥有。


2026-12-24 · stage: review · PLAN-1449 r2 · outcome: needs_fix · next: work / T-02～T-04 修复后重送 T-05。依据 `plan-1449-dev@5286ee2672` 的 `docs/reviews/plan-1449.md`，受审实现 `3040d2f5cd`。保留原工作记录及 T-01，以下受影响项重新打开，当前 `executing` 1/6。原 T-03 关于认证入口的结论以本次复审为准。

- **阻断项 F-01。** `aac-cert emit-cs --gen gen1` 对 debug、内部基线和旧两行清单均返回 0 并出具收据。`evaluate` 的拒绝不能覆盖该入口。T-03 修复后分别复验两入口对 v3 release、错模式、旧清单及工具身份的准入。
- **其余发现。** T-02 复核 F-02、F-07 涉及的清单与收据字段、命令行反例和格式。T-03、T-04 按复审逐项处理 F-02～F-07 的读取范围、指南、计量与工具证据。保留不受影响的对照结果，重放受影响项并记录新提交。
- **合入顺序。** T-05 复审通过后才能进入 T-06。核对已含 1451、1450 的 `aace-dev`，重建 Gen1、复验两模式、认证与事件消费，再按实际差额验冻结并集。尚未交付，不阻塞四个下游案使用已合入入口。

2026-12-24 · stage: work（bounded repair 1）· PLAN-1449 r2 · outcome: execution_done · next: T-05 复审 / 修复提交 `8200ce6f7409fba2cbd738f50de24b7d265f03f2`（worktree `~/.codex/worktrees/lang-1449/auto-lang`，`plan-1449-dev`，基面 `aace-dev@8472c2b47a`，实现提交 `3040d2f5cd` 保持固定，复审文档 `5286ee2672` 保持）。T-02～T-04 修复项关闭：

- **F-01（阻断）关闭。** `aac-cert` 新增 `validate_gen1_release_preparation`：要求 v3、`mode=release`、拒绝 `debug`/`baseline-a2r`/两行旧清单并调用 `admit_compile_from_with_mode(Release)` 全链准入（清单/收据/工具/固定参数）；`emit-cs --gen gen1` 与 `evaluate` 共用该守卫，Gen2/Gen3 保持原行为。回归单测 `aac-cert --bin tests::gen1_certification_gate_requires_public_release_v3_manifest_and_fixed_args` 1/1（0.02s）覆盖 release 接受、debug/baseline `preparation.mode`、两行 `preparation.format`、opt2 `preparation.admission`。CLI 复验：`emit-cs --gen gen1` 对 `$P/repair/f01/{debug,baseline,legacy}` 分别 `rc=1 preparation.mode`/`preparation.mode`/`preparation.format`，对 release `rc=0 modules=144`；`evaluate` 共用守卫。
- **F-02 关闭。** `admit_preparation` 收据交叉核对新增 `frontend`/`implementation`/`execution_target`/`cache_scope=gen1-compile-entry`/`comparison_only=false` 与 `effective_rustc_args`；另强制 `debug` 不记录 rustc 参数、`release` 有效参数含 `opt-level=3`+`debug-assertions=yes`+`overflow-checks=yes`。`read_cached_entry` 同核四轴、收据有效参数、`comparison_only`。真实 Worker 复验：篡改 release 副本收据 `frontend`/`implementation`/`execution_target`/`cache_scope` 分别 `gen1.preparation` 拒绝，恢复后得 14；opt2 夹具被单测拒绝。注意固定 opt-level 为制备器固定策略且消费端同核，不仅文档口径。
- **F-03 关闭。** SD-01/指南按实际边界改写：完整链（清单/收据/工具/固定参数）归 `admit_preparation` 及 `gen1-worker`/`gen-next`/`aac-cert`；`m4_checked_events` 为不依赖 Gen1 套件的直接读取者（v3/公开模式/路径/后端/purpose/目标/ABI/ELF 摘要，不读收据/工具/源码指纹），测试更名 `m4_reader_rejects_non_public_mixed_and_digest_tampered_manifests`。
- **F-04 关闭。** 指南 §4 与 SD-01 明确：Bridge/Worker 替换不换编译器键、每轮重验并重写 `tools.manifest`；命中轮顶层收据无 `generation_details`，产出轮明细在 `produced_by.receipt`。
- **F-05 关闭。** 修正指南 §6.3 两处中位（debug link 330ms、release identity 58ms）；§6.2 改为 7 样本原始值并落盘 `v06/opt-bench.json`（opt1/2/3 单例中位 0.0290/0.0237/0.0236s、5 例 0.1189/0.1163/0.1143s，ABC 哈希一致），注明独立复审重测差异在噪声内，保留 opt3（冷建不劣、执行不劣、保留断言/溢出）。
- **F-06 处置。** 工具摘要与冻结制备改为 T-06 明确复验项：合并前从最终提交重建 Bridge/Worker（objcopy strip）、记录新摘要，重建两模式制备目录与 `cargo t` 冻结并集；补齐取消/首败日志（`v02-cancel.log`）与 `aac-cert`/`gen-next` 定向复验。复审所需临时材料在 `$P/review/` 保留至 T-06 后随全案清理。
- **F-07 关闭。** `lib.rs`/`preparation_cache.rs` 已 rustfmt（含改动文件；新文件与 `aac-cert`/`gen1-worker`/`spark_gen1`/`m4_checked_events` 均 `skip_children` 检查 0 漂移）；CLI 单测新增 `--mode` 末尾缺值与 `--mode --cold <dir>` 反例；`wrong_artifacts` 以 `eprintln!` 保留首拒摘要。复验：lib 27/27（0.47s）；`cargo test --bin aac-cert` 1/1；`spark_gen1` debug 5/5（32.75s）、release 5/5（24.38s）；`m4_checked_events` 单测 1/1；`git diff --check` clean、无新增告警、Cargo/lock 未改。旧 §9 `链接 330` 以本次 330 更正（脚本样本 2 中位值）。

2026-12-24 · stage: review（final 受影响复审）· PLAN-1449 r2 · outcome: pass · next: T-06 merge。依据 `plan-1449-dev@bd5ca73fda47352518f28e1eb2ae3c4acace0de1` 的 `docs/reviews/plan-1449.md` 续节，修复提交 `8200ce6f74`（原实现 `3040d2f5cd`、原复审 `5286ee2672` 固定；工作树 clean）。F-01 阻断关闭、F-02～F-05/F-07 关闭；F-06 明确交 T-06 冻结复验（最终提交重建 Bridge/Worker 及摘要、两模式制备与 `cargo t` 冻结并集、取消/首败日志、`aac-cert`/`gen-next` 定向复验）。复审独立实测：lib 27/27（0.45s）、`aac-cert` 1/1（0.02s）、m4 admission 1/1（0.00s）、`spark_gen1` debug 5/5（26.84s）/release 5/5（18.39s），新例 2.68–4.32s；F-01 CLI debug/baseline/legacy 各 `rc=1`、release `rc=0 modules=144`；F-02 Worker 六项收据篡改全拒、缓存条目篡改 `cache_refusals`/quarantine/重建，无新增告警、Cargo/lock 未改。T-06 待办：含 1450/1451 的 `aace-dev` 变基、冻结工具/双模式/事件/认证复验、路线/Design/报告/归档/清理与批次检查。

2026-12-24 · stage: merge（T-06）· PLAN-1449 r2 · outcome: archived（delivered）· 落地 `aace-dev@270b915e542d157241cc5006c241728c4a555752`（严格 fast-forward 自 `3282820921`，含 1450/1451；原审链变基 `range-diff` 4/4 `=`，集成修复 `a0cedaf666`，集成复审 `270b915e54` pass）· master 簿记提交见本文件所在提交。交付内容：`prepare-gen1 [--mode debug|release]`（Spark 省略=debug；release A2R→rustc/LLVM opt-level=3；debug 直接 AC→Cranelift 无 rustc/A2R）、清单 v3/收据/工具清单、跨模式缓存隔离/恢复、消费/Worker/认证/m4 准入、`mode_diff` 比较器、baseline 对照隔离、指南与 SD-01、`aac/hir/checked_event.at` 10 行 `.clone()` 集成修复。**冻结复验（最终 commit/tools）**：tools bridge `2b95fc66…`、worker `10d97b7b…`、runtime `8d62bbe2…`、release preparer `ac7f0a0e13…`、baseline preparer `6f98cf937a…`；源码指纹 `7582693d…`；final/debug key `080c985d…`（冷建 18.02s `total_ms=18020`；显式 debug 命中 `total_ms=145`），final/release key `f00c4634…`（冷建 70.16s `total_ms=70160`；命中 `total_ms=175`），final/baseline `1e712247…`（`total_ms=39352`）；`spark_gen1` debug 5/5 33.68s、release 5/5 26.34s（新例 ≤10s；首拒 `single mode swap: Gen1 manifest backend direct-ac does not match release mode a2r` 与反向均捕获）；`spec_param_hir` 4/4 两模式（12.31/0.64s）；`m4::checked_events` 12/12 两模式（31.01/0.74s）；1450 `verify_external.py` 84/84 两模式（45.67/2.79s）；`gen1.rs` 4 passed/12 ignored；`aac-cert` bin 1/1、`gen-next` bin 6 passed/1 ignored；`emit-cs --gen gen1` debug/baseline `preparation.mode`、旧两行 `preparation.format`、release `rc=0 modules=144`；`spark_hosted` 2/2；ace-native 等价 Spark 子集 lib 57/2 ignored/1 filtered、object 5/5、elf 1+3、runtime 0/12 ignored；最终冻结并集 `ace-aac-gen1 53 / ace-aac-host 15 / ace-aac-bridge 11 / ace-aac-frontend 133`，`gate_passed=true`，`source_state == prepared_source_state == 304c2a7259…`，`not_run=[]`，prep 3.88s / driver 39.485s（空载）；取消（kill -9 无输出/仅隐藏 staging，随后清理）、重试 `--cold` `total_ms=21780`、显式回良品 `exit 72`、收据 `frontend` 篡改被 fresh Worker `gen1.preparation` 拒绝；缓存损坏拒绝/隔离重建、工具替换命中重写清单、LLD/运行库/opt-level 换键与恢复均验证。V-06 100s 级计时战与选型见指南 §6（opt1/2/3 冷建 66.82/72.65/66.82s，选 opt3；debug 冷建 17.9–22.1s 未稳定 ≤20s、release 68.9s 差约 49s、无变 0.16–0.17s 达标、编辑 debug 20.5–25.4s/release 62.6–71.5s 未达；默认 debug、复杂/性能显式 release）。排除：Windows/Aunix/PE（12 ignored）、完整 ace-native 固定组工具工件缺口（等价 Spark 子集）、ace-av 全组（定向 V-05）、正式压力/M5/M7/M8.5；批量回归 `.last-batch-regression.json` 覆盖 1450，1449 非 10 倍数/M4 未签收，不触发新批次（交 1454）。**清理**：worktree `~/.codex/worktrees/lang-1449/auto-lang`（54,621 文件/25,014,833,621 B/0 链接，移除 3s）与分支 `plan-1449-dev`、空组目录已删除；`plan-artifacts/plan-1449`（422,486 文件/11,411,151,099 B/2 案内链接，删除 4.495s）已删除，证据折叠至本计划/报告/复审；`.retention/policy.json` 登记 deleted；无具名未闭 hold。详见 [报告](../../reports/plan-1449.md) · [复审](../../reviews/plan-1449.md) · 指南 `docs/guides/gen1-build-modes.md`。

## 10. 待澄清事项

已由本案 T-04 实测选定 `release` 的 LLVM 优化级为 `opt-level=3`（比较 opt1/2/3 的冷建与执行数据，见 §9 与指南 §6.2）。1448 已交完整入口。若本案复建失败，保留失败并复验，禁止以 A2R 替代 `debug`。
