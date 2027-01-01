---
plan_id: PLAN-1538
status: archived
feature_name: m9-checked-instance-facts
author: [Codex]
created_at: 2026-12-30
updated_at: 2027-01-01
plan_revision: 1
priority: P1
milestone: v0.6-M9
depends_on: [PLAN-1534, PLAN-1536]
supersedes_spec_components: [docs/specs/auto-ac/aac-instantiation-and-cte.md, docs/specs/auto-ac/aac-complete-semantics.md, docs/specs/auto-ac/aac-semantic-authority.md]
new_spec_components: []
touched_goals: []
affects: [auto-ac/aac-instantiation-and-cte, auto-ac/aac-semantic-authority, auto-ac/aac-complete-semantics]
current_step: 7
total_steps: 7
---

# [PLAN-1538] M9 · 由 Auto 语义层发布受检实例、借用与效果事实

## 0. 变更摘要

r1 立项。已有实例化、绑定和受检 HIR，四案预研已复验。本案补齐从原调用到受检实例的关联，按真实依赖判定有限效果，将可读结果交给 [1539](1539-m9-query-and-cte-handoff.md)。尚未执行。

## 1. 目标

让编译器回答每次调用选了谁、哪些约束成立、借用了什么、可能发生哪些效果，以及结论对哪个版本和目标成立。合法调用可共享实例，来源各自保留。无法证明安全时给出原因，普通运行时程序仍按原规则检查。

## 2. 架构方案

按 [Design 86 §2.1](../design/86-v06-typed-instances-and-task-lifetimes.md#m9-product) 和 [Design 42 §8.1](../design/42-semantic-metadata-inference-and-comptime.md#amp-m9-m10)，在 AAC 内沿用已选声明与调用映射。展开前保留位置，重解析后用绑定和受检 HIR 复核。实例事实只读，诊断、成功发布和执行许可分开处理。后端和下游查询共用同一选择。

## 3. 技术栈

Spark Linux ARM64，Auto 的 AAC 生成式前端、语义层、HIR 与 MIR，原生 Gen1 和显式 AACE SDK。Rust 查询实现作独立对照。拟增定向用例目录 `tests/m9/product/1538/`，Python 3 只负责组织输入和核验观测。

## 4. 需求分析与背景调查

[规范总览](../specs/overview.md) · [首批产品进度](../design/strategy/v06-m9-m13-delivery-roadmap.md#m9-product) · [共同门禁](../design/strategy/v06-m9-m13-delivery-roadmap.md#m9-gates)。产品基线 `v0.6-M8.5`（`8fa5460e5f`），预研复验记录 `f1279a9a8f`。

| 已有实现 | 可直接沿用的部分与缺口 |
|---|---|
| [AAC 实例化](../specs/auto-ac/aac-instantiation-and-cte.md)、[语义权威](../specs/auto-ac/aac-semantic-authority.md) | `aac/semantics/instances/instances_solve.at::discover_demands` 发现调用，`instances_expand.at::run_instance_pass` 按需求校验约束并生成实例和 CALL 行。`tests/aac-syntax/semantic_driver.at::observe` 重新绑定、推断并交受检 HIR。工作表在复核前即可产生，不能据它发布受检结论。 |
| [1313](../../crates/source-query/src/generic_query.rs) 和 [1477](../specs/auto-ac/aac-service-boundary.md#plan-1477-ft-query-service-layering) | Rust 已有 `query_fn_instance`、`query_enum_instance` 和 S1313 实例页，`OwnerFactRecord` 有版本、正负读取、原始位置。复用身份划分和反例。现有 Rust 页不提供 Auto 的逐槽借用与效果。 |
| [控制与资源](../specs/auto-ac/aac-complete-semantics.md)、[1478](../specs/auto-ac/aac-service-boundary.md#plan-1478-service-execution-authority)、[1514](../reports/plan-1514.md) | `control/control.at` 记录短路，`ct_bounds.at` 检查已知能力。已有执行许可与 AAV 拒绝外调的独立验证。短路标记、未打印、执行成功均不能证明整个实例纯。 |

签收后各专树的**代码 → 复审**分别为 [1527](1527-m9-spark-constraint-prototype.md) `3b8c7c3649 → f184a29439`、[1528](1528-m9-spark-instance-edits.md) `ad2ea38388 → 2d58ec9aa8`、[1529](1529-m9-spark-borrow-boundaries.md) `c65faf209c → 763ed5ec93`、[1530 §9](1530-m9-spark-fact-handoff.md#9-复审记录) `6db5486f87 → caa1ebeacd`。可取原文、编辑、资源反例和缺证判据。1530 的纯度与借用是模型输入，真实求值缺证。只从核定 Git 普通文件取样，复核完整提交、文件摘要和 1530 输入锁，不改预研树或依赖其材料。

待 [1534](archive/1534-m9-bound-callsite-diagnostics.md) 提供承接 1533 参数所有权的原调用、逐槽约束与实例定位，[1536](archive/1536-m9-suspension-borrow-checks.md) 提供承接 1535 同步借用的挂起事实。1537 负责 AAV 执行，可并行。只改语言仓，沿用 RACE 默认、双轨、五份手写语法和原种子。无公开查询协议、求值授权或 M11 帧变更。

## 5. 详细设计

1. **来源和归属。** 沿 `expand_instances → project_tail → observe` 传递 1534 的来源。包、模块、声明及按声明槽排列的带类型实参确定逻辑实例。签名、函数体、依赖版本与目标另记。调用按源版本、模块、原文 UTF-8 半开区间区分，保留实参范围、形参槽及约束依据。核对重写前后每次出现与所选定义，不以生成名、行号或展开后偏移猜配。
2. **消费资源结论。** 对照 `infer_source` 的绑定和类型、`checked_core_atom_with_foreign` 的已验输入，按资源绑定和代次接 1535/1536 已确认的读、独占、末用、移动、恢复、挂起活值与清理义务。各调用分别适用，禁止将一次安全借用扩到另一作用域。记录成立、冲突、未知、耗尽及其来源，失败调用不改变资源状态。
3. **有限效果。** 对已绑定的标量、只读字段、内建算术比较、已选静态函数和已解析的具体接收者方法，沿实际调用边核完整闭包。无可观察写入、外调或其他未决路径且依赖齐全才证明纯。保留所读常量、字段、方法与约束的版本、缺失候选等负依赖。记录可达写入、控制台、外部或平台服务、挂起等效果及传播链。未支持的动态调用保留未知。遇回边保留依赖链，未证明的环不给纯结论。沿用现有 fuel、截止和取消，区分耗尽与语义冲突，不拒绝原本合法的运行时递归。
4. **发布。** 拟在 `aac/semantics/instances/checked_facts.at` 实现内部只读结果，由驱动在相应检查成功后交给实际 HIR 消费路径和 1539。错误工程仅保留诊断用局部已知结论，不能提交新成功页、可求值事实或可执行物。未决效果不抹掉独立已决签名。取消、错代、缺项和失败均保留上版良品。测试观察在实际读取处，禁止从文本报告逆推事实。新增模块须同步制备清单和指纹，沿用共同门禁复核生成闭包。

合入后另更新首批进度与 Design 86 的实际覆盖面。

### 规范增量

| delta_id | 操作 | 目标 | 变化和理由 | 验收 |
|---|---|---|---|---|
| SD-01 | modify | [docs/specs/auto-ac/aac-instantiation-and-cte.md](../specs/auto-ac/aac-instantiation-and-cte.md) | 展开键与工作表增加受检实例和原始调用的对应规则，避免多次调用混用 | AC-01 |
| SD-02 | modify | [docs/specs/auto-ac/aac-complete-semantics.md](../specs/auto-ac/aac-complete-semantics.md) | 在现有控制分类上明确有限传递效果、借用来源及未知边界 | AC-02 |
| SD-03 | modify | [docs/specs/auto-ac/aac-semantic-authority.md](../specs/auto-ac/aac-semantic-authority.md) | 补充受检 HIR 与实例事实共同发布及错误时保旧的条件 | AC-03 |

## 6. 测试设计

<a id="edit-inputs"></a>

### 1538、1539 共用输入 · V-01/02、V-04

取 `6db5486f87:tests/m9/facts/sources.json` 的 `plans` 核预研输入，`host` 仅作差异核对。按 `ad2ea38388:tests/m9/edits/cases.json` 的 `edits` 和替换次数，从[1364 原文](../../crates/auto-lang/test/cases/language/15_generics/record-templates.case.ad#L1043)提取 `app.main` 的 `main.at`，保留末尾 LF。除 restore 从 missing 恢复外，均由 base 单独生成，随后依表序装入同一项目。下表用 SHA-256 前 16 位便于核对，脚本核原文件中的完整摘要。三处位置均为 UTF-8 字节半开区间。

| 版本 | 修改 | 字节 / 摘要前缀 | 三处调用 | 各处的独立预期 | main 预期 |
|---|---|---|---|---|---|
| base | 原文 | 582 / `b06a09cbee3de21e` | 453..465、478..490、503..515 | 42 / 43 / 42 | 42 |
| shift | x 行前插入 LF | 583 / `55ecd1eaf9e89e91` | 454..466、479..491、504..516 | 42 / 43 / 42 | 42 |
| body | choose 的和加 1 | 586 / `29e8e6ff7266a1d2` | 457..469、482..494、507..519 | 43 / 44 / 43 | 0 |
| signature | 末尾增 `pad int`，各调用传 0 | 600 / `5d3164f7eec96b06` | 462..477、490..505、518..533 | 42 / 43 / 42 | 42 |
| missing | Beta 撤掉 First，保留方法 | 575 / `a525034be7c43878` | 446..458、471..483、496..508 | 首尾合法，第二处拒绝 | 禁执行 |
| restore | 恢复 Beta 声明 | 582 / `b06a09cbee3de21e` | 453..465、478..490、503..515 | 42 / 43 / 42 | 42 |

- **接 1534。** 首尾选 `Alpha,Beta`，中间选 `Beta,Alpha`。missing 的 `b` 在 `478..479`，槽 1 缺 First。首尾仅保留诊断可用的结论，不能据此发布成功页。1528 的旧 `0..0` 仅作错误对照。body 的 main 仍检查原三值，故返回 0。
- **接 1535、1536。** 1086 的 `mut-reborrow` 在 `88..93` 独占，调用结束后可读。将 `mut-alias-rejected` 的第二处 `121..126` 与第一处 `114..119` 区分，拒绝前后核代次和状态。1370 的 460 在 `93..99` 完成同步读取，异步体只捕获 n，清理 s 仍属主调者。470 在 `130..136` 拒绝捕获。不得拿 460 的成功事实填入 470。
- **交 1539。** 由实际受检路径记录模块、源版、调用范围、声明与有序代换、签名和体版本、约束槽、资源代次与末用、可达效果和实际正负依赖。对调首尾来源、删去第二处的被调依赖或换资源代次后，在真实读取处检查拒绝。预研中的纯度和借用假设不能填入这些记录。

### 候选验证

以下均待执行。按共同门禁在本案 `P` 制备同源工具，`AAC1053_GEN1_DIR` 指向绝对路径，旁置 debug/release 两版。新增用例和包装含子进程及清理各 ≤10 秒，显式制备和集成另列。首条为 T-01～04 拟增入口，必须消费实际编译器输出，未取到事实、子项失败或零用例须报错。

```bash
python3 -B tests/m9/product/1538/replay.py --cli "$CLI" --sdk "$SDK" --out "$P/facts"
cargo t ace-aac-syntax ace-aac-gen1 ace-aac-frontend ace-semantics ace-aac-incremental
cargo test --offline --locked -p ace-aac-gen1-conformance --features spark-integration --test spark_gen1 --test spec_param_hir -- --test-threads=1
python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation
```

| 用例 | 入口和可区分的判据 | 验收 |
|---|---|---|
| V-01 | [1364](../../crates/auto-lang/test/cases/language/15_generics/record-templates.case.ad#L1043) 原文 582 B，位置 `453..465`、`478..490`、`503..515`。经新 AAC 的 `mir` 和显式 CLI，见两个实例、三处使用、首尾同键、第二处实参反序。对照同名异模块、中文移位、嵌套转发，核原文字节与所选 HIR 定义。只移位置重定位，只改体保签名，改签名重读 | AC-01 |
| V-02 | 去掉 Beta 对 First 的名义声明但保留方法。仅第二处冲突，首尾可供局部诊断，项目不发成功结果。恢复后与独立冷建一致。篡改一个槽、关联到旧版或删去被调定义，见证在读取处拒绝 | AC-01、03 |
| V-03 | 对照 1364 的只读方法与新增间接调用的打印、写入、外调，核根实例的效果和调用链。未执行的条件分支仍有可能效果。未知边、依赖环、耗尽和合法无环近邻分别核状态。伪造纯标记或删一条实际依赖，消费方不得接受 | AC-02 |
| V-04 | 重放 1535 的 1086 再借用、1536 的 [1370](../../crates/auto-lang/test/cases/language/17_async/tasks-actors.case.ad) 460/470。核读借用在等待前结束、捕获越界拒绝、失败不转移资源。替换资源代次或删除末用记录不得得到安全结论。此处核静态事实，460 纯 Auto 执行归 1537 | AC-02 |
| V-05 | 已有良品后注入检查失败、取消、预算耗尽及迟到旧代。核拒绝阶段、零新增成功发布和原良品摘要，下次实际读取仍可用。修复后重读新结果，和独立冷建一致。三端按共同门禁复核适用用例，`spec_param_hir` 仅作未展开路径对照 | AC-03 |

work 跑定向和受影响完整组，独立 review 在同树新目录复核。改到 HIR/MIR 或具体消费者时按触面补 `ace-lowering`、`ace-av`、`ace-native`、`ace-a2x` 及真实下游。将 `ace-aac-syntax` 内仅 Windows 适用的现场项移交 M9-W。merge 核冻结并集。§9 分列制备、发现、执行、清理，保留首败、反控、跳过和未执行，不借 1539 替代本案验证。

## 7. 验收标准

- AC-01 · work　V-01/02 逐槽及逐调用可追溯，原始位置、声明和版本没有串用。
- AC-02 · work　V-03/04 从 Auto 真实检查结果得到借用、传递效果和依赖。缺证、冲突、耗尽均无错误安全结论。
- AC-03 · work　V-02/05 验证成功发布、拒绝、保旧及下一次消费。交 1539 可复核提交、接口、用例与覆盖边界。
- AC-04 · review　独立重查 V-01～05、生产和消费位置、变异敏感性、固定组、告警、遗漏与 SD-01～03。
- AC-05 · merge　冻结候选通过适用并集，规范、路线、归档、整十批次核对和守卫清理完成。

## 8. 执行步骤

r1 确认且前置交付后，从含两案的已核主线建 `~/autostack/.wt/lang-1538/auto-lang`、`plan-1538-dev`，登记 `P="$HOME/autostack/plan-artifacts/plan-1538"`。各阶段共用专树，主检出仅簿记。

- [x] T-01 work · 接 1534、1536。核 §4 输入和 `semantic_driver.at` 的真实编译路径，在新 `tests/m9/product/1538/replay.py` 固定 V-01/02 原文及缺证基线，AC-01。
- [x] T-02 work · 接 T-01。在 `instances_expand.at`、`semantic_driver.at` 和拟增 `checked_facts.at` 关联重写前后调用与定义，跑 §6 V-01/02，AC-01。
- [x] T-03 work · 接 T-02。在 `checked_facts.at` 绑定上游资源代次、末用与挂起结论，跑 V-04，AC-02。
- [x] T-04 work · 接 T-03。沿受检 HIR 选择补效果闭包、依赖与发布控制，核 `tests/aac-syntax/src/native.rs`、`tests/aac-gen1/src/lib.rs`、`crates/av/examples/prepare_m7_aa2r_closure_native.rs` 装配，跑 V-02～05，AC-02/03。
- [x] T-05 work · 接 T-04。冻结提交，执行 §6 定向与适用固定组，记录失败与修复、交接 1539，AC-01～03。
- [x] T-06 review · 接 T-05。独立核查同一冻结提交及 §5～7，填写规范影响和 §9，AC-04。
- [x] T-07 merge · 接 T-06 通过。按共同门禁复核、合回、沉淀 SD-01～03、更新进度并归档清理，AC-05。

## 9. 复审记录

2026-12-30 · `stage: new` · PLAN-1538 r1 · `outcome: pass`（仅计划编制）。用户同意首批产品立项。`next: work` 待用户确认 r1 与上游交付。未建树、未运行产品测试。

2026-12-31 · r1 验收输入整理。在 `0aa502be09` 从 Git 只读核对 1530 清单及预研输入。1527/28/29 的 4+4+3 个文件在实现与复审版本均符合摘要，6 个 host 文件一致。逐版重建 6 份源码并核对摘要、18 个位置和预研预期，另取 1086、1370 各两例核原文，共 0.113856 s。仅核对输入，未建实施树、未执行产品验证或计入步骤。用户已确认首批 r1，执行仍待上游交付。

### 2027-01-01 · T-01..T-05 候选冻结与验证回执（`plan-1538-dev@2565be8630`）

`stage: work` · `outcome: pass`（T-01～T-05 冻结，待 T-06 独立复审）。专树 `/home/zpm/autostack/.wt/lang-1538/auto-lang`，`plan-1538-dev@2565be863098316e9d86c94b31f077271b7a3e5b`（基于 `master@7e7b0cb5cc`，3 个提交：`1716b60ae0` -> `af4ddaf219` -> `2565be8630`；同级只读 `auto-parser@58dfaa8437`、`auto-down@ec81459e1b`）。

- **实现与边界**：新增 `aac/semantics/instances/checked_facts.at`（74,315 B），在 `instances_expand.at`（保留 1534 `run_instance_pass_with_sites`）与 `tests/aac-syntax/semantic_driver.at` 中串通原调用来源、逐槽约束、1535/1536 资源代次与挂起事实、有界传递效果/正负依赖分析、失败零提交与保旧原子发布及真实消费端准入门（`AAC1047_HIR=admit-checked-facts`），并同步登记至 `tests/aac-syntax/src/native.rs`、`crates/av/examples/prepare_m7_aa2r_closure_native.rs` 与 `crates/a2x-rust/tests/m7_aa2r_full_closure_recovery.rs`。首败修复：`prepare-gen1 --mode release` A2R 编译暴露递归 `project_tail` 中 `next_span_origins` 借用冲突，经 `2565be8630` 消除后通过。边界核对：`aac/hir/core_hir.at` = `524,184 B <= 524,288 B`（未改），`aac/semantics/desugar_source.at` = `427,833 B < 429,632 B`（未改），`scripts/aace-module-dependencies.py --check --check-m8-isolation` **0 违例**，RACE 默认保持 `ace_impl=rust, sdk_probed=false, 1/0`（100ms），无 `specs.json` 写入。
- **冻结产物摘要（`P=/home/zpm/autostack/plan-artifacts/plan-1538`）**：post-1537 `aav` `378635900d33…`；Debug SDK（`$P/pair01/sdk`，`sdk_digest=01da2d3611ef…`，manifest `474394b620a4…`）；静态 Gen2 SDK（`$P/gen2-v1/sdk`，`sdk_digest=2c9089f22a38…`，manifest `426e51c864c2…`）；三代 C1（`$P/m7-c1-v1`，`--fresh`，大核 `5-9,15-19`，rustup `ld.lld`，`3020.20s`，收据 `68f1d7c5d072…`），**Gen2 == Gen3 4/4 + generator 5/5 逐字节一致**（Compiler `98bd57b31bb9…` / `s.abc` `70c7a90a9de0…`，Boot `8671b9302a96…` / `s.abc` `d8ace387fd0b…`，`boot_exit=1128033384`，CL 821/821 零差 `647 PASS / 101 named_gap [67 python] / 4 FAIL / 0 adapter_error / 69 no_paired`）。
- **专测、上游回归与固定组**：`1538/replay.py --self-test` PASS（`0.00067s`）；Debug/Gen2 双 SDK `1538/replay.py`（V-01..V-05）全通过（`8.775s` / `4.471s <= 10s`，40 份 `.facts` 文件 **0 字节差异**）；上游双 SDK 回归 `1536/replay.py` **63/63**（`3.853s`/`3.458s`）、`1535/replay.py` **114/114**（`8.543s`/`7.093s`）、`1534/replay.py` **32/32**（`4.335s`/`3.794s`）；`m7_c1_three_gen_certification` **4/4**（`9.10s`）、`spark_gen1` **5/5**（`11.61s`）、`spec_param_hir` **4/4**（`1.32s`）、`m7_generated_frontend_default` **6/6**（`1.53s`）；`cargo t`：`ace-aac-syntax` **13/13**、`ace-aac-gen1` **89/89**（13 excluded）、`ace-semantics` **310/310**、`ace-aac-incremental` **41/41**；`ace-aac-frontend` `136/167`（31 项失败为需单独 `$P/generated-replay/native-generated-auto` 制备包的 `m4::checked_events` / `m4::consumer_replay`，待独审核实）。停止在冻结态，转 T-06 独立复审。

**2027-01-01 · T-06 第一轮独审 `needs_fix`。** [第一轮独审](../reviews/plan-1538.md#round1)（`plan-1538-dev@ea1e2169b3`）核 `2565be8630`：硬边界、三代固定点（4/4 + 生成器 5/5 零字节差、CL 821/821 零差 647 PASS）、双 SDK `1538`/`1536`/`1535`/`1534`（40 份 `.facts` 零差）、12 项新鲜对抗探针及 `m4::checked_events`（17/17 PASS，确认 `ace-aac-frontend` 31 项非回归）均通过，SD-01～03 元字段定稿；但检出 2 项阻断缺陷：（1）**F-01** `build_checked_facts_page` 在 `run_resource_stage` 与 `desugar_mir_sources` 剥离 `mut` 参数写回与 `mut fn`（改写为 `__mutm_<Type>_<method>`）后运行，导致 `fn bump(mut p P)`、`fn write_box(mut b Box)` 与 `mut fn bump()` 被误判为 `pure resolved none` + `EVALUABLE true`；（2）**F-02** 消费端准入门 `admit_checked_facts_page` 漏核 `EVALUABLE`、`PACKAGE`、`TARGET`、`FRONTEND`、`TEMPLATE`、`NEG-DEP`、`EFFECT-CHAIN`、`CYCLE`、`SUSPEND-STATUS`、`RESOURCE-RESET` 与 `RESOURCE-CLEANUP`，重算 `PAGE-DIGEST` 后 5 类语义篡改被误放行（另附非阻断 NB-01 `is_platform_io_name` 中 `get` 顺序清理）。转原树第 1/3 轮自动修复并全量重建复验后进入第二轮独立复审。

### 2027-01-01 · Round-1 阻断缺陷修复与 v2 候选冻结回执（`plan-1538-dev@7f169f2d40`）

- **冻结提交与修复要点**：在 `plan-1538-dev`（保留一轮评审 `ea1e2169b3`）上冻结 v2 候选提交 `7f169f2d40`（`dc05ceac71` -> `b434471be5` -> `7f169f2d40`，工作树干净）：**F-01** 在改写前与泛型展开后、资源/降糖前采集 `capture_pre_rewrite_mut_facts`（`PMUT-FN`/`PMUT-METHOD`），传播 `mut` 形参与 `mut fn` 接收者写入为 `impure/write` 并还原 `<Type>.<method>` 名称、过滤 `__MpRet_*`/`__MutResult_*`/`__mutr_*` 合成名（局部 `var` 保持 `pure`）；**F-02** 收紧并拆分 `admit_checked_facts_page`（保持在 16 MiB 所有权分析预算内），补全结构不变式与全记录族逐行 live 交叉校验（除 `GENERATION`/`PAGE-DIGEST` 外全量核验）；**NB-01** 分离未解析后缀方法（`-4`）与直接调用（`-3`），消除 `get` 遮蔽。边界核对：`core_hir.at = 524,184 B`（未改）、`desugar_source.at = 427,833 B`（未改）、`checked_facts.at = 84,910 B`、`aace-module-dependencies` 0 违例。
- **v2 产物摘要（`P=/home/zpm/autostack/plan-artifacts/plan-1538`）**：post-1537 `aav` `378635900d33…`；Debug SDK（`$P/pair02/sdk`，`sdk_digest=de09f072a044…`，manifest `75adc4e8c9b1…`）；静态 Gen2 SDK（`$P/gen2-v2/sdk`，`sdk_digest=29b33221524f…`，manifest `31814d8b0848…`）；三代 C1 v2（`$P/m7-c1-v2`，`--fresh`，`2700.16s`，收据 `62c607ae6f0d…`），**Gen2 == Gen3 4/4 + 生成器 5/5 逐字节一致**（Compiler `9e6b63c53c27…` / `s.abc` `66a3b54ae536…`，Boot `9856ae72a7e5…` / `s.abc` `4e9ccf8b22b6…`，CL 821/821 零差 `647 PASS / 101 named_gap [67 python] / 4 FAIL / 0 adapter_error / 69 no_paired`）。
- **v2 全量门禁结果**：`1538/replay.py --self-test` PASS（`0.00062s`）；Debug/Gen2 双 SDK `1538/replay.py`（V-01..V-05 + F-01/F-02 全正反控）全通过（`6.811s` / `4.436s <= 10s`，**48/48 份 `.facts` 文件 0 字节差异**）；上游双 SDK 回归 `1536` **63/63**（`3.847s`/`3.252s`）、`1535` **114/114**（`8.456s`/`6.708s`）、`1534` **32/32**（`4.361s`/`3.642s`）；`m7_c1_three_gen_certification` **4/4**、`spark_gen1` **5/5**、`spec_param_hir` **4/4**、`m7_generated_frontend_default` **6/6**、`m4::checked_events` **17/17**、`cargo t` `ace-aac-syntax` **13/13** / `ace-aac-gen1` **89/89** / `ace-semantics` **310/310** / `ace-aac-incremental` **41/41**，默认 RACE clean（`43ms`）。停止在 v2 冻结态，转第二轮独立复审。

**2027-01-01 · T-06 第二轮独审 `pass`。** [第二轮独审](../../reviews/plan-1538.md#round2)（`plan-1538-dev@cbbb4772b2`）核冻结 v2 候选 `7f169f2d40`：零阻断缺陷，F-01（含泛型/扩展/跨模块/死分支 `mut` 写探针与局部 `var` 纯正控）、F-02（18/18 重签名篡改控制全部拒绝）与 NB-01 全部闭合；Debug/Gen2 双 SDK `1538`（`6.652s`/`4.225s`，48/48 `.facts` 零字节差）、`1536` 63/63、`1535` 114/114、`1534` 32/32、三代固定点 4/4 + 生成器 5/5 零字节差、CL 821/821 零差（647 PASS）、`m7_c1_three_gen_certification` 4/4、默认 RACE 与硬边界全通过；定稿 SD-01～SD-03。

### 2027-01-01 · T-07 合入、规范沉淀与归档回执（`master@3409573af8`）

`stage: merge` · `outcome: pass`。`plan-1538-dev`（8/8 `git range-diff` 全 `=`，`git diff --check` 零告警，`aace-module-dependencies` 0 违例）变基至最新 `master@2e0343e53e` 并复跑 Gen2 SDK `1538/replay.py` 全通（`4.213s`）后快进合入 `master@3409573af8`。已发布规范增量 SD-01（`aac-instantiation-and-cte.md` §8）、SD-02（`aac-complete-semantics.md` §9）、SD-03（`aac-semantic-authority.md` 末节）、正式报告 [plan-1538.md](../../reports/plan-1538.md)、路线与 `1539` 归档链接并归档至 `docs/plans/archive/1538-m9-checked-instance-facts.md`（`13ab9df86d`）。

- **守卫清理回执（2027-01-01）**：核对 `plan-1538-dev` 为 `master` 祖先且工作树干净后，移除 `/home/zpm/autostack/.wt/lang-1538/{auto-lang,auto-parser,auto-down}`（`auto-lang` 5.337s / `auto-parser` 0.014s / `auto-down` 0.035s，删除分支 `plan-1538-dev`）与 `/home/zpm/autostack/plan-artifacts/plan-1538`（1.742s），共回收 `105,220` 个文件 / `40,315,469,487 B`（约 37.55 GiB，0 符号链接；产物 `30,488` 文件 `5,213,057,285 B` + 工作树 `74,732` 文件 `35,102,412,202 B`），已更新 `plan-artifacts/.retention/policy.json` 状态为 `deleted`（报告 SHA-256 `84cdab49355d…`、复审 SHA-256 `91f5b0f3a1c0…`）。

## 10. 待澄清事项

T-01 由本案执行人核对 1534 与 1536 的来源、代次和槽映射。若同一调用无法唯一关联，先由对应生产方补齐并重放 V-01/04，再进入 T-02。不得以预研标注补缺。
