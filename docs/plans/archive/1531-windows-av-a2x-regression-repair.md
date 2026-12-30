---
plan_id: PLAN-1531
status: archived
feature_name: windows-av-a2x-regression-repair
author: [Codex]
created_at: 2026-12-28
updated_at: 2026-12-30
plan_revision: 1
priority: P0
milestone: v0.6-M8.5
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-a2x/architecture, stdlib/reference/ace-stdlib-api-reference]
current_step: 7
total_steps: 7
---

# [PLAN-1531] Windows AV 与 A2X 八项回归的修复设计

## 0. 变更摘要

[PLAN-1526](1526-m85-windows-station-c-repair-and-revalidation.md) 在 Windows x64 复验 M8.5 时，AV 2635/2642、A2X 728/729。八项在原归档串行重放中复现。2026-12-28 用户授权在 Spark 另立配套计划，先提交设计供复核。本版仅起草，复核通过后才改产品、测试或文档生成物。

## 1. 目标

将每个失败追溯到实际入口与契约，分别修复错误实现、过期断言或漏掉的交付物。在新鲜的 Windows 专树执行原有测试及能区分错误实现的反例。交付可由 1526 合入复验的主线提交。保留原测试 ID 的映射、预算、样本和真实执行路径。

## 2. 架构方案

沿用 [Design 78 §5](../design/78-v06-aace-and-product-architecture.md#cutover) 和 [M8.5 路线图 §3](../design/strategy/v06-m85-delivery-roadmap.md#station-cd)。按既有模块边界修复语言和工具链。标准库适应现有装配语法，Python 降低阶段独立维护各控制流路径的所有权，验证工具在消费者侧组合 A2X 与 native。涉及依赖方向、发射能力或执行计数的意图冲突先以已交付契约和可区分的实测裁定。没有证据时保留失败。

本案不改变生产默认 RACE，不更改手写语法文件、引导固定点、CL 分母、M4CE/M4PC 协议、auto-ui 入口或 Station C 收据。Windows 专树从最新 master 独立建立。1526 的失败收据是输入，两个计划之间没有环形完成依赖。

## 3. 技术栈

PowerShell、Windows x64 MSVC、离线锁定 Cargo、nextest、Python 3、Auto 装配包。实施树 `D:/autostack/.wt/lang-1531/auto-lang`，分支 `plan-1531-dev`，按需同组配置 auto-down。仅开工时登记 `D:/autostack/plan-artifacts/plan-1531`。所有临时输入和日志在登记目录下，常规编译在专树内，不创建链接。Spark 只在主检出 master 取号和更新本计划。涉及 M7 的 Linux ARM64 工具由 Spark 独立专树按原站流程核验，Windows 不跑 Linux 或 WSL 用例。

## 4. 需求分析与背景调查

依据[仓库总览](../specs/overview.md)、[标准库装配](../specs/stdlib/design/ace-binding-and-assembly.md)、[并发与取消](../specs/stdlib/design/ace-concurrency-and-cancel.md)、[A2X 架构与依赖方向](../specs/auto-a2x/architecture.md)、[原生闭包](../specs/auto-ac/native-closures-source.md)和 [API 参考](../specs/stdlib/reference/ace-stdlib-api-reference.md)。取号基面为 `87534810b8`，取号提交 `e94a9f31d7`。Windows 发现版为 `8fdf05c4f1d34649b5a01694b6c1a4d0d79da9df`，其代码基面对照为 `3425d10ce6`。源码相同只能支持定位，旧版运行结果仍须实测。

| ID | 原测试及观察 | 需要区分的原因 |
|---|---|---|
| R1 | `language_source_worker::compile_time_tests::ct_cancel_reaches_the_av_and_preserves_the_demand_span` 得到 ct_execute=0，原期望 1 | PLAN-1478 在阶段入口检查取消。预先取消和真正进入 AV 后才取消应有独立见证 |
| R2 | `io_seam_1147::io_seam_1147_ac_used_wide_type_still_rejected` 产生 PE，退出 0 | 原 PLAN-985 要求拒绝 f64。PLAN-1448 的平台路径接受此参数，旧程序返回常量，无法证明传值正确 |
| R3 | `httpclient_1184::plan1369_v03_v04_v05_http_framing_errors_recovery_cross_end` 在 A2PY 生成前拒绝读取 l2_out | `stdlib/ace/asm/url.at` 的 parse_query_with 早返回支构造 UrlQuery。PLAN-1466 的 RecordCtor 可能把该支的移动标记传播到仍可读取的路径 |
| R4 | `plan1466_decimal::p1466_high_precision_transcendentals` 得到 ExecutionWall | 保持 5000 万步、默认 2000ms 及精度，区分执行开销、算法成本和机器负载 |
| R5 | `stdlib_autodown_runner_1286::stdlib_autodown_1286_run_universal_corpus_shard_5` 在 numerics_math 装配阶段失败 | `stdlib/ace/asm/decimal.at` 的 else if 于字节 7246..7248 被拒绝 |
| R6 | `wave9b_numerics_1278::wave9b_1278_bigint_decimal_stats_linalg_six_backends` 同一位置失败 | 需另核六后端，前一个入口通过不能替代 |
| R7 | `stdlib_matrix_audit_1235::stdlib_matrix_audit_1235_v03_matrix_and_api_reference_completeness_gate` 报 DRIFT | 175 模块，参考清单 2410 与生成结果 2418 不同。1466 的 3 个舍入接口和 1480 的 5 个异步接口待逐条核验 |
| R8 | `boundaries::manifest_face_only_sanctioned_dependencies` 拒绝 a2x-rust 的 ace-native 开发依赖 | 1499 的 AA2R 例程和 M7 恢复测试跨层消费，现有边界覆盖 dev-dependencies |

并行线 1520～1522 负责 Spark 性能与恢复，1527～1530 负责 M9 研究。执行前核对最新 master 对上述入口的修改，按实际采用版本重算受影响组，禁止套用其他树的归档。

## 5. 详细设计

### 5.1 取消与宽类型

- R1 从 `crates/av/src/language_source_worker.rs` 进入 `crates/source-cte/src/service.rs`。入口已取消时不得执行或发布。另用可重复的执行阶段同步点，在 AV 进入后触发取消，验证计数、需求范围和释放。不得以定时 sleep 模拟已进入。若 1478 对计数定义与此相悖，先按 §10 复核。
- R2 追踪 `crates/av/tests/cases/io_seam_1147.rs`、`crates/native/src/closures_lower.rs` 与 `closures_layout.rs` 的平台资格。保留 i64 成功和不受支持输入的具名拒绝、无 PE。仅当平台准入有明确依据时，在授权路径以参数决定返回值，核对两个不同输入的实机 PE 结果。未授权边界仍须验证，禁止仅把原拒绝改成退出 0。

### 5.2 Python 所有权

R3 在 `crates/a2x-python/src/lower.rs` 的 RecordCtor、赋值和分支出口复核 moved_locals 及实际清理。为每个分支从相同入口状态开始分析，只合并可到达后继的路径。只要有可达路径发生移动且未重新初始化，后续无条件读就必须拒绝。早返回路径已交给记录的资源不能在退出时再次释放。覆盖嵌套、无 else、循环回边与重新赋值，核对真实移动和保留原值两种情形。若需重定义共享 HIR 的移动语义，先停止该项并提出设计修订。

### 5.3 标准库与执行成本

- R4 保留 `crates/av/tests/cases/plan1466_decimal.rs` 现有常量与预期，按 checked source → MIR 验证 → ABC 编解码 → AV → arena.live 逐段计时。若独占重放仍慢，在实测热点消除重复计算或分配，保留精度、舍入、可取消性和资源计量。不得放宽 wall、步数或改用宿主近似值。
- R5、R6 复核 `grammars/auto-source.at` 与装配入口的语法差异。对 decimal.at 已定位的五处链式分支采用等义的嵌套块，检查正负、零和边界舍入。完整运行 shard 5 后续条目和 1278 各后端。原非法装配输入仍应在同一阶段拒绝。
- R7 从实际导出与签名核对 API 差分，运行 `scripts/gen_ace_stdlib_api_docs.py` 重建唯一生成物，确认二次生成无变化。新增或移除项逐一对照来源，不手工修改数量。

### 5.4 验证工具依赖

R8 核对 `crates/a2x-rust/Cargo.toml`、`examples/prepare_m7_aa2r.rs`、`examples/prepare_m7_aa2r_closure.rs`、`tests/m7_aa2r_full_closure_recovery.rs` 与实际引用者。优先把确需 native 的装配和 ELF 检查移到现有合适的高层验证消费者，保持 a2x-rust 产品依赖方向和 `crates/a2x-worker/tests/cases/boundaries.rs` 的拒绝能力。原命令、快照、脚本和调用方先完整列举，兼容入口和测试选集合并交付。若无合适消费者或必须改变发布契约，见 §10。禁止笼统放开开发依赖，禁止删掉 Spark 恢复腿。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-1531-01 | modify | docs/specs/stdlib/reference/ace-stdlib-api-reference.md | 在现有生成清单中补齐已交付且核实的舍入与异步接口 | 依据实际导出和签名恢复文档一致性 | AC-04 |

其余工作旨在恢复已交付契约。若发现必须修改契约，先修订本计划并重新复核。1526 仅接收经复审的提交和重放说明，M8.5 路线图的签收状态由各站独立维护。

## 6. 测试设计

下列为拟执行的验证，1531 尚无测试结果。以本计划专树和独立输出目录为准。work 与 review 做定向复验和职责组，merge 在冻结提交跑去重后的受影响并集。

| 用例 | 命令与生产者、消费者 | 判据与负控 |
|---|---|---|
| V-01 | `cargo t ace-av ace-a2x`。可分组使用 `--prepare-only --debug-tools --out <prep>`，再用 `cargo t --run-prepared <prep>/prepared.json --out <run>`。在未改版和修复版分别准备，原归档中逐一筛选 §4 的 8 个全名并单线程重放 | 比对源、组、配置、工具链和执行阶段。记录首次失败、独占重放、环境差异、实际计数及子进程。零用例、跳过和准备失败不作成功 |
| V-02 | `cargo t ace-comptime ace-av ace-native`，从 R1 的真实需求和 R2 的 AC 组装路径进入 | 入口取消和执行中取消均返回 cte.cancelled，范围精确覆盖原需求，执行次数分别 0 和 1，发布均为 0，普通请求仍能执行。宽类型按 §5.1 验证，包括错误路径和 PE 存在性 |
| V-03 | `cargo t ace-a2x ace-python ace-av`，复跑 R3 原跨端 HTTP 用例与 parse_query_with 最小对照 | AV、AC、A2R、A2PY 实际运行并核对既有响应、错误与恢复。早返回不污染另一支，真实移动后读仍拒绝，重新赋值恢复，清理无遗漏和重复 |
| V-04 | `cargo t ace-source ace-av ace-stdlib`，R4～R6 原调用链，必要时补 `cargo t ace-stdlib-full` 中受影响的其他消费者 | 高精度全部值与原 oracle 一致，退出 I32(0)、arena.live()=0，保持原时限并验证资源拒控。装配语法负控、整分片和六后端全部实跑 |
| V-05 | `python -B scripts/gen_ace_stdlib_api_docs.py --check`、R7 及生成后第二次比较 | 导出清单逐项一致，零漂移。隔离副本少一项时校验须失败，不污染真实参考 |
| V-06 | `cargo metadata --offline --locked --format-version 1`、`cargo t ace-a2x ace-adapters`、`python -B scripts/aace-module-dependencies.py --check --check-m8-isolation` | 核开发与正式两类依赖，R8 通过且人为增加未许可后端依赖仍被拒绝。核 PLAN-1499 与现行 M7 调用清单，原始产物和源摘要不变，Spark 专树重放受影响工具及 ARM64 恢复用例，Windows 重放受影响种子入口 |
| V-07 | 冻结修复后按 V-01～V-06 实改并集运行，交 1526 在含此提交的候选上重测 | 记录版本、选集增减与原因、发现/执行/排除数、各段耗时、退出码、警告归属和未决项。固定批量回归按既有 covered_commit 与里程碑另核 |

## 7. 验收标准

- AC-01（work / review，V-01）八项均有修复前后可追溯证据。与 1526 不同的结果须解释，缺任何原入口不得签收。
- AC-02（work / review，V-02）取消、发布和宽类型正反路径满足已复核的契约，断言可排除空实现、越权发射和只返回常量。
- AC-03（work / review，V-03）R3 四路径通过，分支所有权正反例与资源清理均通过。
- AC-04（work / review，V-04、V-05）R4～R7 原输入、预算、完整后端和文档生成门通过，SD-1531-01 与实际签名一致。
- AC-05（work / review，V-06）R8 边界检查和负控有效，受影响的 M7 外部消费者未退化，跨站证据分列。
- AC-06（review / merge，V-07）受影响组无未处理失败及新增警告。复核无删例、未批准延后、预算放宽或其他规避，提交由 1526 按版本领取。不得据本案单独宣布 C 通过。

## 8. 执行步骤

- [✅] T-01（work，待用户复核 r1，V-01 / AC-01）建专树并登记材料，核最新基面和全部测试 ID，分别制备原始归档，记录 8 项与触发版本。
- [✅] T-02（work，依赖 T-01，V-02 / AC-02）核定 service.rs 取消时机和 closures_lower.rs 平台承诺，补两条取消路径和 i64、f64、拒控见证，复验真实 native。
- [✅] T-03（work，依赖 T-01，V-03 / AC-03）用 url.at 最小反例定位 lower.rs 的分支所有权，先保留红例再修复并重跑 HTTP。
- [✅] T-04（work，依赖 T-01，V-04、V-05 / AC-04）分离 decimal.at 装配和高精度执行成本，逐项修复，核 R5、R6，重建 API 参考并复验 R7。
- [✅] T-05（work，依赖 T-01 与 §10 依赖边界核实，V-06 / AC-05）核 a2x-rust 依赖和 AA2R 工具消费者，按 §5.4 隔离验证责任，保留拒控和原站复验。
- [✅] T-06（review，依赖 T-02～T-05，V-01～V-06 / AC-01～AC-05）独立对照原始失败、产品行为和八项新结果，核平台条件、警告、反例及 SD-1531-01。
- [✅] T-07（merge，依赖 T-06，V-07 / AC-06）冻结实改并集，复核主线落地、文档及批量门到期条件，向 1526 提供提交与需复跑范围，按仓约归档清理。

## 9. 复审记录

- stage: new · PLAN-1531 r1 · outcome: pass · next: 用户复核 §5～§8 后进入 work。该状态仅表示计划已起草。
- 来源为 1526 的 2026-12-28 Windows 固定组及重放记录，详见该案 §9。AV 准备 89.17s、运行 514.95s，A2X 与 adapters 准备 74.13s、运行 188.70s。修正工具链环境后原归档串行次序复验 AV 七项 21.40s、A2X 一项 8.87s，nextest 均退出 100。开发工作尚未开始。

- 2026-12-30 · stage: review/merge · outcome: pass（归档）
  - **修复与合入**：全部 8 项 Windows AV 与 A2X 回归（`R1`–`R8`）均已在 Windows 专树（`plan-1531-dev@7787491665`）修复并验证，全部功能提交随 `plan-1526-dev` 快进合入 `master@21f77a3c35`（终态 `cb0a036d0a`）。
  - **Windows 终验**：8 个受影响固定组 **5,674/5,674 PASS、0 FAIL、27 excl**；串行重放 `final-serial-0` **9/9 PASS**、`final-serial-1` **1/1 PASS**（`results.json` SHA-256 `c843d32e...`）。
  - **Spark ARM64 交叉复核（`cb0a036d0a`）**：`cargo test -p ace-a2x-python --test branch_ownership_1531` **10/10 OK**，`aace-module-dependencies.py --check --check-m8-isolation` **0 violations**，API 参考与 `SD-1531-01` 一致。生产默认保持 `RACE`，5 份手写语法源码 0 字节未改，随 `v0.6-M8.5` 正式归档至 `docs/plans/archive/`。

## 10. 待澄清事项

- 用户复核设计后方可执行。T-02 由实现人和独立复审人核对 1448 平台准入与 1478 计数语义，若既有契约不能支持分轨断言，先提案复核，禁止直接放松旧拒绝。
- T-04 由 AV 负责人根据独占结果定位成本。若满足预算需要跨模块更改执行模型，保留失败并另作设计裁定。
- T-05 由工具链负责人出具所有既有调用者与候选承载模块清单。若必须改变公共命令、允许新增依赖或改变 Linux 验证范围，先提交兼容性方案并复核。
