---
plan_id: PLAN-1432
status: drafting
feature_name: "M4 · 七类同源用例、真实宿主对照与第二批交接"
author: [Codex]
created_at: 2026-12-22
updated_at: 2026-12-23
plan_revision: 3
supersedes_spec_components: [docs/specs/auto-test-case/aac-language-parity.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-test-case]
current_step: 0
total_steps: 8
---

# [PLAN-1432] M4 · 七类同源用例、真实宿主对照与第二批交接

## 0. 变更摘要

[第二批路线](../design/strategy/v06-m4-delivery-roadmap.md#spark-second) · [Design 78 §2.1](../design/78-v06-aace-and-product-architecture.md#m4-generated-consumers) · [Parser-021](../../../auto-parser/docs/plans/021-aace-frontend-integration-and-m4-m5-parity.md)

在同一组提交上核对前端、共享检查和消费结果，给下一批宿主接入者一份可以逐例重放的差异清单。

## 1. 目标

交付七类代表样本、真实 AGE 会话对照、Config 文档与编辑器输入，逐项说明 AACE 实际走到哪一步。这里验 Spark 第二批，不宣布联合 M4、全量 Gen1 或产品切换完成。

## 2. 架构方案

复用 `tests/aac-syntax/tests/m4/corpus.rs::{load_language_corpus_manifest,load_m4_pair_fixtures,compare_frontends}` 和各案真实入口。按实际角色区分 Rust 参考、手写 Auto、生成 Auto、现有宿主与已接入宿主。保留原 CheckKey 和公共预期，不改写 1422 的基准结果。

## 3. 技术栈

Spark Linux ARM64，Auto 实现与 Rust 验证宿主。在已核对的 `aace-dev` 提交分出 `plan-1432-dev`，实施树 `~/.codex/worktrees/lang-1432/auto-lang`。同组依赖用只读真实检出，不建链接。按[执行指南](../guides/m35-spark-execution.md)登记 `P=~/autostack/plan-artifacts/plan-1432`。计划簿记留 Spark `master`。

## 4. 需求分析与背景调查

[仓库总览](../specs/overview.md) · [目标规范](../specs/auto-test-case/aac-language-parity.md) · [分支与交接](../design/78-v06-aace-and-product-architecture.md#aace-dev)

调查基面为 `aace-dev@5fd9e92e2`、`auto-parser@2f7175c`，文档基面为 `master@7d40ea303`。以下源码位置按研发线读取。仅授权起草，实施时核实际提交、依赖和上游差额，不改生产默认或 M3/M3.5 候选。

[1422](../reports/plan-1422.md) 给出 47 文件、821 Case、3104 检查、69 项无配对 AV 的历史分母。七类中 Config 缺公共 Case，`generated_auto_av_status` 建立时仍是 `unverified`。首批代码复审同时发现两处测试基建遗留须在合流前加固：① `tests/aac-syntax/tests/m4/corpus.rs` 中 `build_manifest_from_suite` 静态预设 2 例为 `CheckStatus::Verified`、`run_rust_scalar_with` 按 `ParseOk` 推导 `lossless` 未实测无损重构、`compare_observation_pair` 漏核 `ExecutionIdentity` 的 `entrypoint`/`build_version`/`platform`/`status`；② `tests/aac-syntax/tests/m4/incremental.rs:272` 的 100 步循环每步执行 `old_out = cold;`（L459 亦传 `&fcold_bad`）重置增量状态，掩盖跨步累积漂移与错误污染，且仅跑 Rust 运行时、仓库内缺 JSON 100 步串联重放、以预规整 `__fstr(...)` 替代真实 `f"..."`、未在 1424/1425 样本断言 `reused_decls > 0`、`v03` 负控仅靠首行 `SRC_SHA256` 与不等长替换。`auto-ui@d613af87` 的 `AgeSession` 调用既有 Rust 包入口，LSP 调用 `check_ace_project`。成功的宿主对照只能证明该条参考路径。

**依赖与写入边界**　按[当前顺序](../design/strategy/v06-m4-delivery-roadmap.md#entry)确认后可先在本案专树实施 T-00，宿主和上游只读，不借用在途工作区。1426～1429、1431 已归档，Parser-021 T-04/T-04b 的 Spark 结果已交。等 [1430](../design/strategy/v06-m4-delivery-roadmap.md#spark-second) 通过复审并合入 `aace-dev` 后再冻结同版组合。M5 的 T-05 与 Parser-022 均非前置。

**T-00 可先实施。** 从 `aace-dev@7018b42c7` 或含该提交的研发线分出本案专树，仅写 `tests/aac-syntax/tests/m4/{corpus,incremental}.rs` 和本案独有的子模块，依托现有测试入口。1430 持有 `m4/mod.rs`、`native.rs` 的事件接线，1438 持有 `generated_profiles.rs`。不改这些文件、配置锁或共用驱动。可单独提交准备成果，保留在本案分支。T-01 前同步已含 1430 交付的研发线，重核变化的输入并在 T-02b 重放。1437～1439、Parser-027 不作为启动条件。

**准备与合流的分界**　准备阶段按 [1428](../reports/plan-1428.md) 的 `8125b5c` 八配置清单、[1429](../reports/plan-1429.md) 的 `conf-a`、`conf-b` 及 [1431](../reports/plan-1431.md) 的工程和会话序列核对来源。两个独立 Config 样本由 `2f7175c` 生成，未随八套配置重锁。保留原样本作对照，用同一配置和角色映射在候选生成器上复验后再计入同版结果。合流后以 1430 实际受检执行值与作者实参位置复验事件诊断，分列 `UNLOCATED`、原始 EOF 记录与可定位诊断。上游复审只作来源依据，T-02b 仍须在冻结组合重放。

## 5. 详细设计

1. 按[语言矩阵](../specs/auto-test-case/language-feature-matrix.md)复算当前清单，逐 ID 解释与 1422 的增删和分类。封存七类样本的源码、邻接文件、独立预期和适用阶段后再执行。保留无配对、声明跳过、失败及未执行的区别，历史 67 项 `AC-SCOPE-PYTHON` 按外部服务单列。Config 使用 1429 独立样本，公共分母不变。
2. 对普通函数、别名、借用、插值、AGE、Config、增量逐类执行正反例。共同语法核 CST、十列 AST、诊断及位置。按适用阶段继续核绑定、类型、受检产物、执行或编辑结果。手写不支持的配置用独立原文预期和适用参考，不伪造第三条结果。失败和未执行不能以汇总通过掩盖。
3. 用相同作者文件对照 `AgeSession::send_args` 与 1430 的真实受检执行。核 `auto-ui-compiler/src/ui_gen/rust.rs::rewrite_if_event_arg`、`age_session_core.rs` 和 `auto-lsp/src/diagnostics.rs` 的实际调用，记录重复解释或运行时文本改写的输入、阶段、当前负责仓与替代条件。仅有源码命中不能认定执行。按样本说明哪些要接宿主、哪些可保留为后端发射。

合入后在[第二批路线](../design/strategy/v06-m4-delivery-roadmap.md#spark-second)回填研发线提交、交件与未验范围。生产采用另记。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-test-case/aac-language-parity.md` | 静态语料配对与比较入口 → 同版逐阶段实际观测、独立 Config 用例及宿主来源分类 | 区分参考对照、生成消费与实际采用 | AC-01、AC-02 |

## 6. 测试设计

以下均待执行。T-00 在原目标执行 `cargo test --offline -p ace-aac-syntax-conformance --features portable-frontend --test portable_frontend -- m4::corpus m4::incremental` 和 `cargo t ace-aac-frontend ace-aac-incremental`。清单默认未执行，实际观测才可晋级。按各自独立预期验证两侧执行者，不要求异构执行者的身份相同。用错入口、错构建、错平台、错状态和损坏无损重构的负控逐项验敏。连续编辑区分 Rust 的跨步状态和生成入口的实际可复用状态。只重传源串的成对比较不能当成跨步树复用。能力缺口具名交上游，保留未通过项。

T-00 只验 V-01、V-03 的非事件部分。若 1430 尚未交付，在 §9 记录专树提交、已验范围和恢复条件，保持 `executing`，在同树继续。T-01 起才进入正式合流。新增 `tests/aac-syntax/tests/m4/consumer_replay.rs`，在同目录 `mod.rs` 串行登记。work 先跑具名反例与受影响完整组，review 独立复查，merge 在冻结提交复核并集。起始组为 `cargo t ace-aac ace-aac-frontend ace-aac-incremental ace-semantics ace-lowering ace-spark-av ace-spark-a2r auto-ace-config`。按实际触面补组，核新用例确实执行，记录首次失败、发现、执行、排除、未运行、耗时与版本。

以 `AUTO_PLAN_ARTIFACTS="$P" M4_CORPUS_DUMP_MANIFEST=1 cargo t ace-aac-frontend` 重建清单。对同组 UI 只读源码执行 `cargo test --manifest-path ../auto-ui/Cargo.toml --offline --locked -p age-ace-session --test legacy_ui_events_and_lifecycle_1297 p1297_ev_send_args_updates_multiple_fields --target-dir "$P/ui-target"`，第二次把测试目标和过滤名换为 `--test s3`，保留其他参数。单独核 1431 的 Spark 诊断序列，进程实测归 M4-W。按 Parser-021 T-04 复核四个 Overlay 和八门示范语法的对应版本。复用证据须证明输入、执行者和检查等价，缺证或变动时补跑。对新增工程用同机同源记录冷编译、增量、峰值内存与复用数，避免把 1426 的 scalar 数值外推到组件。

| 检查 | 输入与动作 | 可独立核验的结果 |
|---|---|---|
| V-01 | 冻结七类正反例，含 `av.parity.1088.local-generic-alias-explicit`、`av.parity.1086.mut-reborrow` 及 1429 Config | 逐类有真实生成结果和独立判据，合法与拒绝均能区分。普通函数与事件必须有执行值，Config 至少到结构回读。原清单每项有去向，禁止把清单数量列成通过数 |
| V-02 | 同版 `legacy_ui_events_and_lifecycle_1297.rs` 的 Counter、`s3.rs` 的坏编辑与修复，以及 1431 的编辑器序列 | 事件 7、5 后两字段从 (7,7) 到 (12,5)，生成执行与现有会话分别取证。`s3` 观察失败保旧及修复。核诊断原文、版本和清空，明确实际运行的宿主 |
| V-03 | 删结果、换执行者、错用旧包、移诊断位置，重放上一组合再恢复当前组合；另在仓库内实跑**状态串联（`old_out = inc`，含错误步传 `&finc_bad`）**的 scalar 与 JSON 100 步增量编辑（含真实 `f"..."` 源与 `reused_decls > 0`） | 每个变异实际发生且整项失败，`compare_observation_pair` 全字段核对 `ExecutionIdentity` 且 Rust 参考实测无损重构（无静态预设 `Verified`）。100 步增量串联无累积漂移与错误污染（禁止 `old_out = cold` 每步重置），Parser-021 `T-04b` 与 1428–1431 修复 Phase 全项核销。两次恢复均按所选身份产生结果，不出现隐式切路。列可复验命令、首次差异和各端责任 |

## 7. 验收标准

- AC-01 · work · 七类正反例达到冻结的必验阶段，计数可重建，无未解释差异、跳过冒充通过或替代执行。见 V-01、V-02。
- AC-02 · work · 真实 AGE 对照与 AACE 结果分别可重放，回退和负控有效，宿主实际采用与 Windows、Aunix 缺项有明确接手方。见 V-02、V-03。
- AC-03 · review · 核真实调用链、变异确实生效、独立预期、无隐藏回退、无遗漏、格式与新增告警，复核 SD-01。
- AC-04 · merge · 冻结并集与交接可追溯，登记 [M4-W、M4-A](../design/strategy/v06-m4-m13-platforms.md#m4) 受影响项，归档并按守卫规则清理。

## 8. 执行步骤

按 §2 写入范围与 §6 入口执行，每步记录命令、提交与可区分的结果。

- [ ] T-00 · work · 接已归档的 1422、1426，在本案专树提前实施 T-02b 第①②项的比较器和连续编辑修复，保留首败、重放和未验项。不得提前勾选 T-02b 或冻结事件预期。V-01、V-03，AC-01、AC-02。
- [ ] T-01 · work · 接 T-00 与 1430 复审合入，冻结公共清单、独立补充样本、宿主提交，以及各例应达到的最深检查阶段。V-01，AC-01。
- [ ] T-02 · work · 接 T-01，接各案真实入口逐例观测，验证删项、错代和执行者调换会被拒绝。V-01、V-02，AC-01。
- [ ] T-02b · work · **修复 Phase（首批 1422/1426 比较器与 100 步串联增量加固，并核销上游修复 Phase）**。接 T-02，在同一冻结组合复核 T-00 成果，补齐差额并逐项闭环：① 加固 `tests/aac-syntax/tests/m4/corpus.rs`：移除 `build_manifest_from_suite` 静态预设 `Verified`、`run_rust_scalar_with` 改用真实无损重构判定 `lossless`、`compare_observation_pair` 补全 `entrypoint`/`build_version`/`platform`/`status` 核对；② 修复 `tests/aac-syntax/tests/m4/incremental.rs` 100 步循环（改为 `old_out = inc` 真实串联，错误步传 `&finc_bad`，补仓库内可重放的生成式前端与 JSON 100 步串联、真实 `f"..."` 源、`reused_decls > 0` 及真正等长词法负控）；③ 逐项核销 Parser-021 `T-04b`、1428 `T-02b`、1429 `T-02b`、1430 `T-01b`、1431 `T-02b` 的落地提交与真实调用链证据，未核销项不得宣布第二批出口通过。V-01、V-03，AC-01、AC-02。
- [ ] T-03 · work · 接 T-02b，运行只读宿主对照及回退复建，核对文本改写和实际调用路径。V-02、V-03，AC-02。
- [ ] T-04 · work · 接 T-03，执行 §6 并集，输出逐项差异和宿主交接，列 1418～1420 最终交件后须重算部分。V-01～03，AC-01、AC-02。
- [ ] T-05 · review · 接 T-04，独立在同树复核 §6 的真实路径与失败出口，记录结论。AC-03。
- [ ] T-06 · merge · 接 T-05 通过，复验并合回 `aace-dev`，沉淀 SD-01、报告、路线和归档，核清理结果。AC-04。

## 9. 复审记录

2026-12-22 · stage: new · PLAN-1432 r1 · outcome: pass · next: work（确认并具备 §4 对应输入后）。草案 0/6，未实施、未运行验收。

2026-12-22 · stage: new · PLAN-1432 r2 · outcome: pass · next: work（保留 `drafting` 0/7）。基于首批 1422/1426 深度代码复审，新增修复 Phase `T-02b`（总步骤 6→7）与 V-03 防复发判据，收口 `corpus.rs` 静态 `Verified`/无损/身份全字段核对、`incremental.rs` 100 步 `old_out = inc` 真实串联与 JSON/真实 `f"..."` 重放，以及上游各修复 Phase 的合流总核销。

2026-12-23 · PLAN-1432 r2 · 排期核对。保持 `drafting` 0/7。可先核对 `aace-dev@7018b42c7` 的已交输入与远端 1418 §7.2 交接。1430 仍在实施，正式合流按 §4 执行。T-02 → T-02b → T-03 顺序不变，尤其保留比较器加固与 scalar、JSON 各 100 步连续增量验收。

2026-12-23 · stage: new · PLAN-1432 r3 · outcome: pass · next: work（确认后先做 T-00）。`drafting` 0/8。以 `master@4cfe1e5ff` 的 r2 和 `aace-dev@7018b42c7` 为基面。把可独立的两项实现前移，合流、V-01～03、SD-01 和宿主验收完整保留。历史 r2 的只读排期由本条取代。

## 10. 待澄清事项

若现有宿主不可在 Spark 构建，保留首败、依赖版本和最小重现，交 UI 负责人。必需的 AGE 对照在补验前保持未完成。最终主线候选与双端签收按路线另核。
