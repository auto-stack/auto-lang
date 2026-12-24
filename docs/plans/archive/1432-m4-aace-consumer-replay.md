---
plan_id: PLAN-1432
status: archived
feature_name: "M4 · 七类同源用例、真实宿主对照与第二批交接"
author: [Codex]
created_at: 2026-12-22
updated_at: 2026-12-24
plan_revision: 4
supersedes_spec_components: [docs/specs/auto-test-case/aac-language-parity.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-test-case]
current_step: 8
total_steps: 8
---

# [PLAN-1432] M4 · 七类同源用例、真实宿主对照与第二批交接

## 0. 变更摘要

[第二批路线](../../design/strategy/v06-m4-delivery-roadmap.md#spark-second) · [Design 78 §2.1](../../design/78-v06-aace-and-product-architecture.md#m4-generated-consumers) · [Parser-021](../../../../auto-parser/docs/plans/archived/021-aace-frontend-integration-and-m4-m5-parity.md)

在同一组提交上核对前端、共享检查和消费结果，给下一批宿主接入者一份可以逐例重放的差异清单。

## 1. 目标

交付七类代表样本、真实 AGE 会话对照、Config 文档与编辑器输入，逐项说明 AACE 实际走到哪一步。这里验 Spark 第二批，不宣布联合 M4、全量 Gen1 或产品切换完成。

## 2. 架构方案

复用 `tests/aac-syntax/tests/m4/corpus.rs::{load_language_corpus_manifest,load_m4_pair_fixtures,compare_frontends}` 和各案真实入口。按实际角色区分 Rust 参考、手写 Auto、生成 Auto、现有宿主与已接入宿主。保留原 CheckKey 和公共预期，不改写 1422 的基准结果。

## 3. 技术栈

Spark Linux ARM64，Auto 实现与 Rust 验证宿主。在已核对的 `aace-dev` 提交分出 `plan-1432-dev`，实施树 `~/.codex/worktrees/lang-1432/auto-lang`。同组依赖用只读真实检出，不建链接。按[执行指南](../../guides/m35-spark-execution.md)登记 `P=~/autostack/plan-artifacts/plan-1432`。计划簿记留 Spark `master`。

## 4. 需求分析与背景调查

[仓库总览](../../specs/overview.md) · [目标规范](../../specs/auto-test-case/aac-language-parity.md) · [分支与交接](../../design/78-v06-aace-and-product-architecture.md#aace-dev)

调查基面为 `aace-dev@5fd9e92e2`、`auto-parser@2f7175c`，文档基面为 `master@7d40ea303`。以下源码位置按研发线读取。T-00 已在专树完成。合流时核实际提交、依赖和上游差额，不改生产默认或 M3/M3.5 候选。

[1422](../../reports/plan-1422.md) 给出 47 文件、821 Case、3104 检查、69 项无配对 AV 的历史分母。七类中 Config 缺公共 Case，`generated_auto_av_status` 建立时仍是 `unverified`。首批代码复审曾发现两处测试问题，T-00 的修复和待复验范围见 §9：① `tests/aac-syntax/tests/m4/corpus.rs` 中 `build_manifest_from_suite` 静态预设 2 例为 `CheckStatus::Verified`、`run_rust_scalar_with` 按 `ParseOk` 推导 `lossless` 未实测无损重构、`compare_observation_pair` 漏核 `ExecutionIdentity` 的 `entrypoint`/`build_version`/`platform`/`status`；② `tests/aac-syntax/tests/m4/incremental.rs:272` 的 100 步循环每步执行 `old_out = cold;`（L459 亦传 `&fcold_bad`）重置增量状态，掩盖跨步累积漂移与错误污染，且仅跑 Rust 运行时、仓库内缺 JSON 100 步串联重放、以预规整 `__fstr(...)` 替代真实 `f"..."`、未在 1424/1425 样本断言 `reused_decls > 0`、`v03` 负控仅靠首行 `SRC_SHA256` 与不等长替换。`auto-ui@d613af87` 的 `AgeSession` 调用既有 Rust 包入口，LSP 调用 `check_ace_project`。成功的宿主对照只能证明该条参考路径。

**当前状态与下一步。** `executing` 2/8。T-00 的 `94c431444` 已保留。T-01 在原树合入 `aace-dev@3833e43316`（含 [1430](../../reports/plan-1430.md) 和 [1446](../../reports/plan-1446.md)），同步提交为 `plan-1432-dev@4ff482a230`。七类样本、检查阶段和宿主版本已冻结，详见 §9。按[当前顺序](../../design/strategy/v06-m4-delivery-roadmap.md#entry)推进 T-02 的真实消费与反例，T-02b 在冻结版复验 T-00 和上游修复。Parser-021 r3 已归档，T-04/T-04b 的复验仍按本案同版要求。采用 Parser-027 候选及 Parser-022 均非启动条件。

**宿主准备。** §9 已记录 AGE 参考构建首败。T-01 冻结 `auto-ui/master@66004bd5`。T-03 使用干净、只读的同级检出，核相对依赖和两仓锁，按 §6 保留 `--offline --locked` 重试 1297 及 `s3`。若仍失败，保留两个提交及首败并交 UI 负责人。此次构建尚未运行到测试，宿主对照仍未完成。

**准备与合流的分界**　准备阶段按 [1428](../../reports/plan-1428.md) 的 `8125b5c` 八配置清单、[1429](../../reports/plan-1429.md) 的 `conf-a`、`conf-b` 及 [1431](../../reports/plan-1431.md) 的工程和会话序列核对来源。两个独立 Config 样本由 `2f7175c` 生成，未随八套配置重锁。保留原样本作对照，用同一配置和角色映射在候选生成器上复验后再计入同版结果。合流后以 1430 实际受检执行值与作者实参位置复验事件诊断，分列 `UNLOCATED`、原始 EOF 记录与可定位诊断。上游复审只作来源依据，T-02b 仍须在冻结组合重放。

**2026-12-24 验收范围。** 仅在 Spark Linux ARM64 开发、执行、独立复审与签收。T-00、T-01 已完成，余下实施顺序为 T-02 → T-02b → T-03 → T-04。只读 AGE 对照须实跑，UI 构建首败不能按平台排除。027 已归档，1428 原锁继续作为正式对照，换包须先重锁并复验。不要求每案同步 Windows、启动 Aunix 或交叉制备。仅平台专属项列输入、预期和后续归属，交 [M8.5](../../design/strategy/v06-m4-m13-platforms.md#m85)。Spark 必验项、已知失败、负控和批量回归规则保持。

## 5. 详细设计

1. 按[语言矩阵](../../specs/auto-test-case/language-feature-matrix.md)复算当前清单，逐 ID 解释与 1422 的增删和分类。封存七类样本的源码、邻接文件、独立预期和适用阶段后再执行。保留无配对、声明跳过、失败及未执行的区别，历史 67 项 `AC-SCOPE-PYTHON` 按外部服务单列。Config 使用 1429 独立样本，公共分母不变。
2. 对普通函数、别名、借用、插值、AGE、Config、增量逐类执行正反例。共同语法核 CST、十列 AST、诊断及位置。按适用阶段继续核绑定、类型、受检产物、执行或编辑结果。手写不支持的配置用独立原文预期和适用参考，不伪造第三条结果。失败和未执行不能以汇总通过掩盖。
3. 用相同作者文件对照 `AgeSession::send_args` 与 1430 的真实受检执行。核 `auto-ui-compiler/src/ui_gen/rust.rs::rewrite_if_event_arg`、`age_session_core.rs` 和 `auto-lsp/src/diagnostics.rs` 的实际调用，记录重复解释或运行时文本改写的输入、阶段、当前负责仓与替代条件。仅有源码命中不能认定执行。按样本说明哪些要接宿主、哪些可保留为后端发射。

合入后在[第二批路线](../../design/strategy/v06-m4-delivery-roadmap.md#spark-second)回填研发线提交、交件与未验范围。生产采用另记。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-test-case/aac-language-parity.md` | 静态语料配对与比较入口 → 同版逐阶段实际观测、独立 Config 用例及宿主来源分类 | 区分参考对照、生成消费与实际采用 | AC-01、AC-02 |

## 6. 测试设计

T-00 已完成部分验证，实测范围见 §9。合流验收仍待执行。T-00 的指定入口为 `cargo test --offline -p ace-aac-syntax-conformance --features portable-frontend --test portable_frontend -- m4::corpus m4::incremental` 和 `cargo t ace-aac-frontend ace-aac-incremental`。清单默认未执行，实际观测才可晋级。按各自独立预期验证两侧执行者，不要求异构执行者的身份相同。用错入口、错构建、错平台、错状态和损坏无损重构的负控逐项验敏。连续编辑区分 Rust 的跨步状态和生成入口的实际可复用状态。只重传源串的成对比较不能当成跨步树复用。能力缺口具名交上游，保留未通过项。

T-00 只验 V-01、V-03 的非事件部分。Rust scalar 和 JSON 各 100 步与生成版 scalar AV 的 4 步分列。Config 的零复用留待 T-02b 按实际语法核对，不能作为正复用证据。T-01 起才进入正式合流。新增 `tests/aac-syntax/tests/m4/consumer_replay.rs`，在同目录 `mod.rs` 串行登记。work 先跑具名反例与受影响完整组，review 独立复查，merge 在冻结提交复核并集。起始组为 `cargo t ace-aac ace-aac-frontend ace-aac-incremental ace-semantics ace-lowering ace-spark-av ace-spark-a2r auto-ace-config`。按实际触面补组，核新用例确实执行，记录首次失败、发现、执行、排除、未运行、耗时与版本。

以 `AUTO_PLAN_ARTIFACTS="$P" M4_CORPUS_DUMP_MANIFEST=1 cargo t ace-aac-frontend` 重建清单。对同组 UI 只读源码执行 `cargo test --manifest-path ../auto-ui/Cargo.toml --offline --locked -p age-ace-session --test legacy_ui_events_and_lifecycle_1297 p1297_ev_send_args_updates_multiple_fields --target-dir "$P/ui-target"`，第二次把测试目标和过滤名换为 `--test s3`，保留其他参数。单独核 1431 的 Spark 诊断序列，Spark 真实进程交 UI 的 LSP 接入案，Windows 专属进程复验归 M8.5-C。按 Parser-021 T-04 复核四个 Overlay 和八门示范语法的对应版本。复用证据须证明输入、执行者和检查等价，缺证或变动时补跑。对新增工程用同机同源记录冷编译、增量、峰值内存与复用数，避免把 1426 的 scalar 数值外推到组件。

| 检查 | 输入与动作 | 可独立核验的结果 |
|---|---|---|
| V-01 | 冻结七类正反例，含 `av.parity.1088.local-generic-alias-explicit`、`av.parity.1086.mut-reborrow` 及 1429 Config | 逐类有真实生成结果和独立判据，合法与拒绝均能区分。普通函数与事件必须有执行值，Config 至少到结构回读。原清单每项有去向，禁止把清单数量列成通过数 |
| V-02 | 同版 `legacy_ui_events_and_lifecycle_1297.rs` 的 Counter、`s3.rs` 的坏编辑与修复，以及 1431 的编辑器序列 | 事件 7、5 后两字段从 (7,7) 到 (12,5)，生成执行与现有会话分别取证。`s3` 观察失败保旧及修复。核诊断原文、版本和清空，明确实际运行的宿主 |
| V-03 | 删结果、换执行者、错用旧包、移诊断位置，重放上一组合再恢复当前组合；另在仓库内实跑**状态串联（`old_out = inc`，含错误步传 `&finc_bad`）**的 scalar 与 JSON 100 步增量编辑（含真实 `f"..."` 源与 `reused_decls > 0`） | 每个变异实际发生且整项失败，`compare_observation_pair` 全字段核对 `ExecutionIdentity` 且 Rust 参考实测无损重构（无静态预设 `Verified`）。100 步增量串联无累积漂移与错误污染（禁止 `old_out = cold` 每步重置），Parser-021 `T-04b` 与 1428–1431 修复 Phase 全项核销。两次恢复均按所选身份产生结果，不出现隐式切路。列可复验命令、首次差异和各端责任 |

## 7. 验收标准

- AC-01 · work · 七类正反例达到冻结的必验阶段，计数可重建，无未解释差异、跳过冒充通过或替代执行。见 V-01、V-02。
- AC-02 · work · 真实 AGE 对照与 AACE 结果分别可重放，回退和负控有效，宿主实际采用与 M8.5 待验项有明确接手方。见 V-02、V-03。
- AC-03 · review · 核真实调用链、变异确实生效、独立预期、无隐藏回退、无遗漏、格式与新增告警，复核 SD-01。
- AC-04 · merge · 冻结并集与交接可追溯，核 Spark 同版实测和后续 M8.5 适用项，归档并按守卫规则清理。

## 8. 执行步骤

按 §2 写入范围与 §6 入口执行，每步记录命令、提交与可区分的结果。

- [x] T-00 · work · 接已归档的 1422、1426，在本案专树提前实施 T-02b 第①②项的比较器和连续编辑修复，保留首败、重放和未验项。不得提前勾选 T-02b 或冻结事件预期。V-01、V-03，AC-01、AC-02。
- [x] T-01 · work · 接 T-00 与 1430 复审合入，冻结公共清单、独立补充样本、宿主提交，以及各例应达到的最深检查阶段。V-01，AC-01。
- [x] T-02 · work · 接 T-01，接各案真实入口逐例观测，验证删项、错代和执行者调换会被拒绝。V-01、V-02，AC-01。
- [x] T-02b · work · **修复 Phase（首批 1422/1426 比较器与 100 步串联增量加固，并核销上游修复 Phase）**。接 T-02，在同一冻结组合复核 T-00 成果，补齐差额并逐项闭环：① 加固 `tests/aac-syntax/tests/m4/corpus.rs`：移除 `build_manifest_from_suite` 静态预设 `Verified`、`run_rust_scalar_with` 改用真实无损重构判定 `lossless`、`compare_observation_pair` 补全 `entrypoint`/`build_version`/`platform`/`status` 核对；② 修复 `tests/aac-syntax/tests/m4/incremental.rs` 100 步循环（改为 `old_out = inc` 真实串联，错误步传 `&finc_bad`，补仓库内可重放的生成式前端与 JSON 100 步串联、真实 `f"..."` 源、`reused_decls > 0` 及真正等长词法负控）；③ 逐项核销 Parser-021 `T-04b`、1428 `T-02b`、1429 `T-02b`、1430 `T-01b`、1431 `T-02b` 的落地提交与真实调用链证据，未核销项不得宣布第二批出口通过。V-01、V-03，AC-01、AC-02。
- [x] T-03 · work · 接 T-02b，运行只读宿主对照及回退复建，核对文本改写和实际调用路径。V-02、V-03，AC-02。
- [x] T-04 · work · 接 T-03，执行 §6 并集，输出逐项差异和宿主交接，列 1418～1420 最终交件后须重算部分。V-01～03，AC-01、AC-02。
- [x] T-05 · review · 接 T-04，独立在同树复核 §6 的真实路径与失败出口，记录结论。AC-03。
- [x] T-06 · merge · 接 T-05 通过，复验并合回 `aace-dev`，沉淀 SD-01、报告、路线和归档，核清理结果。AC-04。

## 9. 复审记录

2026-12-22 · stage: new · PLAN-1432 r1 · outcome: pass · next: work（确认并具备 §4 对应输入后）。草案 0/6，未实施、未运行验收。

2026-12-22 · stage: new · PLAN-1432 r2 · outcome: pass · next: work（保留 `drafting` 0/7）。基于首批 1422/1426 深度代码复审，新增修复 Phase `T-02b`（总步骤 6→7）与 V-03 防复发判据，收口 `corpus.rs` 静态 `Verified`/无损/身份全字段核对、`incremental.rs` 100 步 `old_out = inc` 真实串联与 JSON/真实 `f"..."` 重放，以及上游各修复 Phase 的合流总核销。

2026-12-23 · PLAN-1432 r2 · 排期核对。保持 `drafting` 0/7。可先核对 `aace-dev@7018b42c7` 的已交输入与远端 1418 §7.2 交接。1430 仍在实施，正式合流按 §4 执行。T-02 → T-02b → T-03 顺序不变，尤其保留比较器加固与 scalar、JSON 各 100 步连续增量验收。

2026-12-23 · stage: new · PLAN-1432 r3 · outcome: pass · next: work（确认后先做 T-00）。`drafting` 0/8。以 `master@4cfe1e5ff` 的 r2 和 `aace-dev@7018b42c7` 为基面。把可独立的两项实现前移，合流、V-01～03、SD-01 和宿主验收完整保留。历史 r2 的只读排期由本条取代。

2026-12-23 · stage: work (T-00) · PLAN-1432 r3 · outcome: executing（1/8，仅完成 T-00 非事件准备）· worktree: `~/.codex/worktrees/lang-1432/auto-lang` · branch: `plan-1432-dev` · base: `aace-dev@c0db8f28f` · commit: `94c431444`（未合入 `aace-dev`）· next: 等待 `PLAN-1430` 复审并合入 `aace-dev` 后再开始 T-01 / T-02 / T-02b。
- 写入边界：仅改 `tests/aac-syntax/tests/m4/corpus.rs` 与 `tests/aac-syntax/tests/m4/incremental.rs`；未触碰 `mod.rs`、`native.rs`、`generated_profiles.rs`、`domain.rs`、`profiles.locked.json`。
- `corpus.rs`：移除 `build_manifest_from_suite` 静态预设 `CheckStatus::Verified`（新建清单 `verified=0`）并新增受清洁报告门控的 `promote_verified_rows`；`run_rust_scalar_with` / `run_handwritten_auto_av` 改用真实无损重构判定 `lossless`（补损坏快照 `assert_lossless` 失败负控）；新增 `ExpectedIdentity` 与 `compare_frontends_with_expected`（严格核对 `entrypoint`/`build_version`/`platform`/`status`，默认 `compare_frontends` 仍拒空/空白/`unwired:*` 入口、空版本、错平台与非 `Executed` 状态，兼容既有 `domain.rs` / `generated_profiles.rs` 调用方）。
- `incremental.rs`：`v01_scalar_100_step_edits_and_reuse` 改为 `old_out = chain_incremental(inc)` 真实串联（含 10 错误 + 10 恢复步）；`v01_replay_1424_and_1425_samples` 改用 `&chain_incremental(finc_bad)` 与真实 `f"..."`（`age-package` 原生解析，未闭合引号退化至 EOF 诚实保冷等价，再链一次平衡编辑断言 `reused_decls > 0`），1424 CJK/CRLF 与 1425 AGE 断言 `reused_decls > 0`；新增仓内可重放 `v01_json_100_step_chained_edits_and_reuse`（冻结 `auto-parser/grammars/json/grammar.at` SHA-256 `cc35784d…f2d`，100 步串联）及 `v01_generated_scalar_chained_incremental_on_av`（锁定 5 模块 `scalar` 包 AV 上 4 步串联，`assert_lossless == 0`、`reused_decls > 0`）；四份 Overlay 负控改为严格等长同类型与等长异结构双控。
- 首败与上游备注：① 初版 `compare_frontends` 硬编码精确 `entrypoint`/`build_version` 导致兄弟模块 `domain.rs:1374`、`generated_profiles.rs:696` 失败（`t00-verify` 98/100），已改为 `ExpectedIdentity` + `compare_frontends_with_expected` 收口；② `auto-config.at` 将所有 `cfg-line` 包裹在单一顶层 `cfg-document-item` 且无 `reuse: true`，1425 Config 样本实测 `reused_decls == 0`（如实断言并留交上游评估）。
- 验证（`t00-verify-r2`，Spark Linux `aarch64` debug/test 档，机器空闲，`source_state == prepared_source_state == 0e60f6e1f35f8035fbc089c69cb4bcd0360073b16a0756d0d1d081d240b6b16c`，`gate_passed: true`，prep `1.951s` / driver `99.726s` / wall `100.080s`）：`ace-aac-frontend` **100/100 PASS**（3 项既有 `#[ignore]` 排除，`93.707s`）、`ace-aac-incremental` **29/29 PASS**（`3.092s`）。所改文件零新增告警；新增/修改用例均 `<= 10.000s`：
  - `m4::corpus::v01_corpus_manifest_is_complete_unique_and_reconciles_1375` `4.147s`
  - `m4::corpus::v02_missing_right_brace_preserves_stage_and_span` `6.344s`
  - `m4::corpus::v02_valid_ordinary_function_parity_and_stable_identity` `6.490s`
  - `m4::corpus::v03_comparator_catches_delete_duplicate_span_and_executor_swap` `7.895s`
  - `m4::incremental::v01_json_100_step_chained_edits_and_reuse` `0.019s`（新）
  - `m4::incremental::v01_auto_incremental_lex_bound_gate` `1.344s`
  - `m4::incremental::v01_scalar_100_step_edits_and_reuse` `0.085s`
  - `m4::incremental::v01_replay_1424_and_1425_samples` `0.195s`
  - `m4::incremental::v03_four_overlays_parity_and_error_source_injection` `0.196s`
  - `m4::incremental::v02_store_and_query_frontend_identity_on_av` `1.431s`
  - `m4::incremental::v01_generated_scalar_chained_incremental_on_av` `4.314s`（新）
  - 兼容复核：`m4::domain::v03_error_copy_detection_via_corpus_comparator` `0.006s`、`m4::generated_profiles::v01_scalar_comparator_three_way_parity` `1.448s`。
- 未验项 / 恢复条件：T-01～T-06、事件诊断（`1430`）、真实 AGE/LSP 宿主对照（`V-02`）、T-02b 第③项上游修复总核销与 SD-01 均待 `PLAN-1430` 复审并合入 `aace-dev` 后在同树续做。

2026-12-23 · stage: work (T-00 准备审计) · PLAN-1432 r3 · outcome: executing（1/8，仍待 `PLAN-1430` 合入）。
- **语料清单落盘**：`AUTO_PLAN_ARTIFACTS=~/autostack/plan-artifacts/plan-1432 M4_CORPUS_DUMP_MANIFEST=1 cargo test ... m4::corpus::v01_corpus_manifest_is_complete_unique_and_reconciles_1375` → PASS（`4.31s`），产出 `m4-corpus-manifest.json`（文件 SHA-256 `c231ed1ba7906d12648d7991f4569057b42e460cb9737d2beaa4e4d39640cc4c`，内部 `manifest_sha256=da66c81dc36792d1a8392bcd1f94afb655ed62e7e45229f5227200283ee05af7`）：47 文件 / 821 Case / 3104 检查 / 69 无配对 AV，`status={declared_skip: 281, scope_excluded: 67, unexecuted: 2752, unpaired: 4}`（`verified=0`）。
- **只读 `auto-ui` AGE 参考构建首败（`§10` 保全）**：`auto-ui` 主检出位于 `5245b313`（与 `d613af87` 在 `crates/age-ace-session`、`crates/auto-lsp`、`crates/auto-ui-compiler/src/ui_gen/rust.rs` 零差异；主检出另有 60+ 处无关未提交 WIP）。按 §6 原命令 `cargo test --manifest-path /home/zpm/autostack/auto-ui/Cargo.toml --offline --locked -p age-ace-session --test legacy_ui_events_and_lifecycle_1297 p1297_ev_send_args_updates_multiple_fields --target-dir ~/autostack/plan-artifacts/plan-1432/ui-target` 退出 `101`：`cannot update the lock file /home/zpm/autostack/auto-ui/Cargo.lock because --locked was passed`（主检出 `auto-lang/Cargo.lock` 含未提交的 `a2r-std` +`chrono` 变动，且 `age-ace-session/Cargo.toml` 相对路径指向 `../../../auto-lang/crates/{core,av}`）。未擅自去掉 `--locked` 或改动两仓锁文件；T-03 须在干净只读 `auto-ui` + `auto-lang` 同级组合检出复验。
- **§5.3 宿主调用链只读审计（基于 `auto-ui@5245b313` 提交态）**：
  1. `auto-ui/crates/auto-ui-compiler/src/ui_gen/rust.rs:13208,13305` `rewrite_if_event_arg`：**后端发射期文本改写**（解析事件实参字符串 `if <cond> { <then> } else { <else> }` 为 Rust `Value::as_str`/`.get()`/`truthy`/`.to_string()`）。当前责任仓 `auto-ui`；替代条件：待 AACE 输出受检事件 HIR/IR 表达式后再退场。
  2. `auto-ui/crates/age-ace-session/src/age_session_core.rs:551,560,596` `send_args` / `send_args_to` / `send_args_to_component`：**现有 Rust 参考宿主入口**，调 `ace_core::source::age_component::ScenarioOp::send_args_from_values`（`anchor` 为整源区间 `0..source.len()`，非实参跨度）。当前责任仓 `auto-ui` + `auto-lang`（`ace-core`）；替代条件：1430 交付受检事件执行与作者实参跨度后，由宿主接入批切换。
  3. `auto-ui/crates/auto-lsp/src/diagnostics.rs:31,187`：`check_ace_project(AceEngineChoice::AceAV, &request)`：**现有 Rust/AV 工程诊断入口**，无旧解析器回退，按文档 URI 映射模块并转 UTF-16 列。当前责任仓 `auto-ui` + `auto-lang`（`auto-host-runtime`）；替代条件：待 AACE 工程诊断投影（1431）接通宿主并复验 1430 实参定位后切换。
- **T-02b 第③项上游修复预核销（只读）**：
  - `Parser-021 T-04b`：已交 Spark 阶段提交（`auto-parser/main` `6ca4374`、`d086940`、`08bda3b`；1428 重锁来源为 `plan-021-dev@8125b5c`）。
  - `1428 T-02b`：已合入 `aace-dev@94a3e0c2c`（`docs/reports/plan-1428.md`），八配置包已重锁 `8125b5c`。
  - `1429 T-02b`：已合入 `aace-dev@e03ffbb90`（`docs/reports/plan-1429.md`）；独立 Config 样本 `conf-a`/`conf-b` 来自 `auto-parser@2f7175c`，未随 `8125b5c` 重锁（合流时按 §4 复验后再计入同版）。
  - `1431 T-02b`：已合入 `aace-dev@7018b42c7`（`docs/reports/plan-1431.md`）；另 `1437`（`c0db8f28f`）与 `1438`（`e279d405a`）亦已合入 `aace-dev`。
  - `1418`（`6a814b4e0`）与 `1436`（`d51298ef6` / `8b607017a`）已在本地 git 历史可达，供 T-01/T-04 核对。
  - **`1430 T-01b`：OPEN / 未合入**（`plan-1430-dev@ef7e6bf27`，11 个已修改 + 2 个未跟踪 WIP，最后修改 `2026-12-23 16:37`；严格阻塞 `PLAN-1432` `T-01～T-06`）。

2026-12-24 · stage: new · PLAN-1432 r4 · outcome: pass · next: work / 1430 复审合入后 T-01。按用户裁定改为 Spark 单端签收，跨端移交 M8.5。保留原状态和证据，变更涉及的验收条件按本版重核。本次修订不计执行进度。

2026-12-24 · stage: work · PLAN-1432 r4 · 依赖核对。1430 T-01b 已随 [1430 整案](1430-m4-aace-checked-events.md) 交付，先前等待记录至此解除。当前 T-00 仍在 `plan-1432-dev@94c431444`。next: work / T-01，未计入新步骤。按实际同步点冻结，核对 1430 分阶段报告、派发与状态，重放 1446 的具名 spec 正反例。宿主参考核至 `auto-ui/master@66004bd5`（[UI-289](../../../../auto-ui/docs/reports/plan-289.md) 已交），在干净的只读组合上复核 §6，保留前次锁文件首败。原来待交的 [1420](../../reports/plan-1420.md) 已有条件联签，T-04 按实交组合核差额。无需等待 1447～1449 或 UI-290、291。

2026-12-24 · stage: work (T-01) · PLAN-1432 r4 · outcome: executing（2/8）· worktree: `~/.codex/worktrees/lang-1432/auto-lang` · branch: `plan-1432-dev` · sync base: `aace-dev@3833e43316`（含 1430/1431/1437/1438/1440/1442/1443/1444）· commit: `4ff482a230`（合并提交，工作区干净；相对 `aace-dev` 只差 T-00 的 `corpus.rs`、`incremental.rs`）· `Cargo.lock` SHA-256 `bf2ed355018087d951f5eabc695fd4b30937b114a0561d574e7297ff03223de4` · next: work / T-02。
- **同步与冲突**：`git merge --no-ff aace-dev`，唯一内容冲突在 `incremental.rs`（5 块）。上游 `fb90a400c5`（1430）把 M4 AV 闭包改为原生程序 `m4_native::run_native`，T-00 重写了同一批测试。以 T-00 版为底只重放上游四类语义改动（改走 `run_native`、删进程内 AV 辅助函数与大栈包装、精简 import），核对为相对 T-00 仅新增 3 行、删除 123 行，内嵌 Auto 源码与 T-00 逐字节一致，rustfmt 通过。脚本与三方版本留 `plan-artifacts/plan-1432/t01-sync/`。`corpus.rs` 自动合并。
- **首败**（`t01-sync/run`，214.806 s，期间有他人 `--release` 构建并发，不作计时依据）：`ace-aac-frontend` 108/120，12 败全为上游 `m4::checked_events::*`，同一 panic `prepare the Gen1 compile entry (prepare-gen1, PLAN-1406) and set AAC1053_GEN1_DIR`，属合并带入的环境前置；`ace-aac-incremental` 37/37 PASS。T-00 的 `v01_generated_scalar_chained_incremental_on_av` 改走原生运行器首轮 PASS 4.307 s（闭包冷构建）。
- **Gen1 入口预制**（测试外，`t01-sync/gen1_chain.sh`、`gen1/`）：STEP2 构建 37.33 s，STEP3 `prepare-gen1` 84.41 s，`CHAIN_EXIT 0`。
- **空闲窗口复验**（`t01-sync/run2`，等 1441 merge gate 结束 116 s 后启动，运行中无并发，`gate_passed: true`，`source_state == prepared_source_state == 253f3e1f08add787f009baad53fffc49fd71e360f0ec3e75fa1ec5bdddc7e45f`，driver 30.012 s）：`ace-aac-frontend` **120/120 PASS**（3 例既有 `#[ignore]` 排除，20.106 s）、`ace-aac-incremental` **37/37 PASS**（9.869 s）。
  - `checked_events` 12 例 0.313–1.830 s；T-00 用例：`corpus::v03_…executor_swap` 8.093 s，`corpus::v01/v02_*` 3.932–4.247 s，`incremental::v01_scalar_100_step…` 0.075 s、`v01_json_100_step_chained…` 0.022 s、`v01_replay_1424_and_1425_samples` 0.210 s、`v03_four_overlays…` 0.225 s、`v01_generated_scalar_chained…` 0.036 s（闭包缓存命中）。
  - `spec_param_hir`（1446）1 例 PASS 1.665 s。
  - **既有用例超门**：上游 1431 的 `editor_diagnostics::v03_domain_string_producer_is_unlocated_and_classes_stay_apart` 本次 11.350 s（1431 报告为 5.633 s）。非本案新增，未改动，交 1431 负责人评估余量。
- **公共清单冻结**：`AUTO_PLAN_ARTIFACTS=$P/t01-sync/manifest M4_CORPUS_DUMP_MANIFEST=1 cargo t ace-aac-frontend --run-prepared …`（`run3`，rc=0，33.394 s）→ 47 文件 / 821 Case / 3104 检查 / 69 无配对，`manifest_sha256=da66c81dc36792d1a8392bcd1f94afb655ed62e7e45229f5227200283ee05af7`，文件 SHA-256 `c231ed1ba7906d12648d7991f4569057b42e460cb9737d2beaa4e4d39640cc4c`，与 T-00 文件字节相同；3104 行逐 ID 对照 1422 零增删、零改类，`delta_vs_1375` 全 0。`status={declared_skip: 281, scope_excluded: 67, unexecuted: 2752, unpaired: 4}`，`verified=0`，67 项 `AC-SCOPE-PYTHON` 单列为 `declared_skip_ac_scope_python`。
- **独立补充样本冻结**：Config 用 1429 的 `tests/aac-syntax/fixtures/aace-domain-rows/{conf-a,conf-b}`（由 `e024d2e845` 入库，生成器 `auto-parser@2f7175c`；自 1429 合入 `e03ffbb90` 起零改动；各 5 模块，`aace_frontend_rt.at` 37697 B、`aace_gen_parser.at` 119955 B）。未随 1428 的 `8125b5c` 八配置重锁，计入同版前须在候选生成器上复验。公共分母不变。
- **宿主与依赖提交冻结**：`auto-ui/master@66004bd5`（UI-289 已交）。`auto-ui` 主检出在 `spark-desktop-parity@5245b313`，有 77 处 WIP 且含 `crates/auto-ui-compiler/src/ui_gen/rust.rs`，T-03 须用干净只读检出。`auto-parser` 主检出 `c72274c`（含 `2f7175c`）。`auto-lang` 主检出 `master@953795de86`。
- **七类样本与冻结的最深检查阶段**（V-01；"执行值"指独立预期，不以汇总通过代替）：

| 类 | 冻结样本 | 负例 | 必验最深阶段 |
|---|---|---|---|
| 普通函数 | `av.parity.1078.baseline-value` | `lang.02_basics_120_unclosed_brace` | 执行值 + CST/诊断/位置 |
| 别名 | `av.parity.1088.local-generic-alias-explicit` | `ops.methods.1136.two-definitions-of-one-slot` | 绑定、类型、受检产物 |
| 借用 | `av.parity.1086.mut-reborrow` | 同文件拒绝样本 | 绑定、类型、受检产物 |
| 插值 | `av.parity.1079.text-nul-and-format` | 1424 错配分隔符 | CST、十列 AST、诊断位置；捕获接线未交则列缺口 |
| AGE | `av.parity.1095.node-ordinary-coexist` + 1430 Counter | `s3` 坏编辑 | 绑定、领域角色、受检事件执行值 |
| Config | `conf-a` / `conf-b`（独立样本，公共清单无 Case） | 坏行 | 结构回读 |
| 增量 | `av.parity.1096.source-mutation-sensitive` + T-00 的 Rust/JSON 100 步 | 错误步后修复 | 编辑结果、跨步复用数 |

- 未验项：T-02～T-06、`consumer_replay.rs`、真实 AGE/LSP 宿主对照（V-02）、上游修复总核销、SD-01。

2026-12-24 · T-02 在途核对（14:50，Spark）。`t02/dev1`、`dev2` 编译失败后，`dev3` 已进入消费回放。9 例运行 6 例，3 过、3 败，余 3 例遇错停止，退出码 100。别名与插值两例报 `CstMismatch`，错误编辑后的增量对照断言失败。后续 `dev4` 跑完 9 例，4 过、5 败，退出码 100。插值记录用例通过，增量对照、冻结样本覆盖、别名与借用、删项与替换反例、比较器反例仍待核查。两轮用例有改动，结果不累加。
2026-12-24 · stage: work (T-02 + T-02b) · PLAN-1432 r4 · outcome: executing（4/8）· worktree: `~/.codex/worktrees/lang-1432/auto-lang` · branch: `plan-1432-dev` · commits: `ab8e6cbed3`（T-02）、`7132733c7c`（T-02b V-03 补齐）、`9c99a3e1db`（再次同步 `aace-dev@eef2784946`，1441 已合入，无冲突，上游只新增文件）· next: work / T-03。上一条的 `dev3`、`dev4` 是迭代中间态；以本条的 `t02/union` 与 `dev13` 为准。
- **新增 `tests/aac-syntax/tests/m4/consumer_replay.rs`**（`mod.rs` 按字母序登记），11 例，全部走拥有者模块的真实入口，无第二条执行路径。既有文件只做可见性与薄封装：`corpus::load_case_source_and_key`、`frontend::run_rust_scalar_exec_i32`、`incremental::chain_incremental` 改 `pub(crate)`；`checked_events::counter_dispatch_trace`、`domain_rows::config_readback` 为新增的 `pub(crate)` 入口，复用原驱动；既有用例的断言与路径未变。
- **重放表** `FROZEN_REPLAY`（schema `m4-consumer-replay-sheet/1`，`AUTO_PLAN_ARTIFACTS` 下导出 `m4-consumer-replay-sheet.json`）：每类一行，含清单冻结样本、本案实际重放对象、负例、真实入口、两端执行者、必验最深阶段、实测结果与未执行项归属，与 `load_m4_pair_fixtures()` 逐行对账。
- **七类实测**（`t02/union`，内容即 `ab8e6cbed3`，等空闲后启动，`gate_passed: true`，driver 44.340 s）：

| 类 | 样本 | 两端结果（`scalar` 档） | 哨兵归一后仍不同行数 | Rust 受检车道 | 最深阶段 |
|---|---|---|---|---|---|
| 普通函数 | `av.parity.1078.baseline-value` | 一致，均 `parse-ok` | 0 | 类型检查通过 | 执行值 14（用例文件 `exit: 14`） |
| 别名 | `av.parity.1088.local-generic-alias-explicit` | `CstMismatch`，均 `parse-error` | 35 | 停在 `resolve`（`source.instances-uninstantiated … type parameter T`） | 仅 Rust 车道 |
| 借用 | `av.parity.1086.mut-reborrow` | `CstMismatch`，均 `parse-error` | 19 | 停在 `bind`（`.mut` 参数不在 packages 面，PLAN-962） | 仅 Rust 车道 |
| 插值 | `av.parity.1079.text-nul-and-format` | `CstMismatch`，均 `parse-error` | 241 | 类型检查通过 | 仅 Rust 车道 |
| AGE | `av.parity.1095.node-ordinary-coexist` + 1430 Counter | `CstMismatch`，均 `parse-error` | 14 | 停在 `bind`（`expected expression, found view`） | 受检事件状态 `(7,7)→(12,5)→(0,0)` |
| Config | `conf-a` / `conf-b` | — | — | 不可用（公共清单无 Case） | 结构回读 |
| 增量 | `av.parity.1096.source-mutation-sensitive` | 一步出错、一步修复，串联结果与干净解析一致且无损 | — | 单运行时 | 复用数 `(0, 0)` |

- **发现（交上游，未在本案修改）**：
  1. **两个前端在标量档下对同一份出错样本做了不同的错误恢复。** 别名、借用、插值、AGE `1095` 在 Rust 标量参考与手写 Auto 上都是 `parse-error`，把无符号节点哨兵（`n4294967294` 对 `n-2`；`corpus.rs` 只把 `u32::MAX` 转有符号）还原后仍有 35 / 19 / 241 / 14 行不同，首处差异即节点种类（`n-2` 对 `n-1`；插值 `n-4` 对 `n-3`）。这不是转储格式的假差异。归属 PLAN-1423（别名、借用）、1424（插值）、1425（AGE）。
  2. **Rust 受检车道有三个停点**：别名在 `resolve` 拒绝未实例化的类型参数；借用与 AGE `1095` 在 `bind` 拒绝。标量档不适合泛型、AGE 与 f-string 样本，这些样本的“两端一致”在标量档下无从成立。
  3. **增量修复步不报告复用。** `1096` 删掉闭合花括号再补回，错误步与修复步的 `reused_decls` 均为 0，尽管 `fn twice` 未被触碰且树与干净解析一致。归属 PLAN-1426。已冻结为确切值 `(0, 0)`。
- **负控**（V-01、V-03）：重放表层——删任一行报出该家庭、把借用样本放到别名行报 `alias`、给 Config 伪造 Case 报 `config`；观测层——删结果 `missing`、错代 `stage`+`cst`、调换执行者 `executor-swap`、错用旧包（语法身份过期）`identity`、移诊断位置 `span`，恢复后干净。把改过的观测放错执行者位时比较器先报 `executor-swap`，身份核对先于内容核对。
- **计时**（新用例，热跑，空闲窗口）：`v01_config_structure_readback…` 0.126 s、`v01_incremental_edit…` 3.758 s、`v01_alias…` 7.665 s、`v01_borrow…` 7.678 s、`v01_interpolation…` 7.814 s、`v01_age_checked_events…` 8.130 s、`v01_ordinary_function_pair_and_checked_stage` 7.921 s、`v01_ordinary_function_reaches_execution_value` 3.871 s、`v01_replay_sheet…` 0.006 s、`v03_sheet…` 0.005 s、`v03_comparator…` 7.644 s（补两项后 8.109 s，`dev13`）。首版把别名与借用、对照与执行值合在同一用例，热跑 15.0 s 与 11.2 s 超门，已拆分。迭代期首败保留在 `plan-artifacts/plan-1432/t02/dev1..dev12`（编译错误、占位预期、编辑位置写错各若干，均在本文件内）。
- **完整受影响组**：`ace-aac-frontend` **131/131 PASS**（3 例既有 `#[ignore]` 排除，34.5 s）、`ace-aac-incremental` **37/37 PASS**（9.8 s）。既有用例超门：1431 的 `editor_diagnostics::v03_domain_string_producer_is_unlocated_and_classes_stay_apart` 11.284 s（另一次 11.350 s；1431 自记 5.633 s）。
- **T-02b 复核与核销**：
  - ①② T-00 成果在同一冻结组合上的证据（`t02/union`）：`corpus::v01_corpus_manifest…` 4.659 s、`v02_valid…` 3.944 s、`v02_missing_right_brace…` 4.147 s、`v03_comparator_catches_delete_duplicate_span_and_executor_swap` 8.045 s；`incremental::v01_scalar_100_step…` 0.087 s、`v01_json_100_step_chained…` 0.046 s、`v01_replay_1424_and_1425_samples` 0.234 s、`v01_generated_scalar_chained_incremental_on_av` 0.034 s（原生运行器，闭包缓存命中）、`v03_four_overlays…` 0.196 s。清单 `verified=0`，无静态预设。
  - Config 零复用按语法核对：`grammars/overlays/auto-config.at` 的 `reuse` 属性数为 0，`cfg-line` 无 `reuse: true`，属实，交 Parser-021 评估。
  - ③ 上游落地：`94a3e0c2c`（1428 T-02b）、`e03ffbb90`（1429 T-02b）、`5747df5bf`（1430 T-01b）、`7018b42c7`（1431 T-02b）均为 `aace-dev` 祖先；Parser-021 的 `6ca4374`、`d086940`、`08bda3b` 在 `auto-parser` 主线。调用链证据为上述用例在本组合上的实跑（`checked_events` 12 例 0.329–1.717 s；`editor_diagnostics` 除超门一例外均在 0.088 s 内；`generated_profiles` 全部通过）。
  - **锁来源备注**：`auto-parser@8125b5c`（1428 八配置重锁）与 `2f7175c`（1429 样本生成器）只在 `plan-021-dev` 分支上，未进 `auto-parser` 主线；两者的 `crates/*/src`、`Cargo.toml`、`Cargo.lock` 与主线 `6ca4374` 两两零差异，生成器源码等同。`conf-a/conf-b` 未重新生成，按此源码等同计入同版。
  - **示范语法数目更正**：`auto-parser/grammars/` 实际 9 个目录（autodown、css、html、json、pymini、sql、toml、tsmini、yaml），非“八门”；`8125b5c` 与主线全部一致，JSON 哈希 `cc35784d84bb14dc…` 与 T-00 冻结值相符。
- 未验项：T-03～T-06、真实 AGE/LSP 宿主对照（V-02 的 `AgeSession::send_args`、`s3`、1431 编辑器序列）、§6 并集、SD-01。同步 `eef2784946` 后未重跑受影响组（上游只新增文件），在 T-04 冻结提交上复验。

2026-12-24 · stage: work (T-03) · PLAN-1432 r4 · outcome: executing（5/8）· 组合：`auto-ui@66004bd5` + `auto-lang@9c99a3e1db` + `auto-parser@c72274c` + `auto-web@f5ea253` + `auto-down@c4c9e89`，全部 detached、零改动、无链接，位于 `~/.codex/worktrees/lang-1432/` · next: work / T-04。
- **首败与更正**：按 §6 原命令在只含 `auto-ui` 与 `auto-lang` 的组里运行，rc=101，`failed to load manifest … crates/auto-ui-runtime → dependency auto-parser-core`。`auto-ui` 工作区经相对路径依赖同组的 `auto-parser`（必需）、`auto-web`、`auto-down`，补齐后通过。**这更正了 T-00 的归因**：当时记的“锁文件首败”并非主检出 WIP 所致，而是取决于同级 `auto-lang` 是哪条线（见下）。首败留 `plan-artifacts/plan-1432/t03/firstfail-1297.*`。
- **当前组合实跑**（`t03/ui_compare.sh r1`，`--offline --locked`，独立 target `t03/ui-target`，编译 104 个 crate 30.01 s，启动时无并发）：
  - `cargo test --manifest-path ../auto-ui/Cargo.toml --offline --locked -p age-ace-session --test legacy_ui_events_and_lifecycle_1297 p1297_ev_send_args_updates_multiple_fields` → **PASS**，用例 0.08 s，命令 30.1 s。断言 `send_args("Add", 7)` 后两字段 `(7, 7)`，`send_args("Add", 5)` 后 `(12, 5)`。
  - 同参数换 `--test s3 s3` → **3/3 PASS**，0.07 s，命令 2.6 s：`s3_effective_edit_updates_same_pid`、`s3_bad_edit_keeps_the_old_generation_then_recovers`（坏编辑被拒并报 `source.*` 诊断、代数不涨、旧值可观察，修复后生效）、`s3_update_needs_no_cargo_or_rustc_on_path`。
- **V-02 逐值对照**：现有会话（`AgeSession::send_args`，Rust 参考宿主入口）与 AACE 受检执行（`consumer_replay` 的 Counter 轨迹 `(7,7)→(12,5)→(0,0)`）分别取证，7、5 两步的结果一致。AGE 这一条的宿主对照只证明该参考路径，不证明宿主已接入受检事件。
- **回退对照（上一组合）**：另建 `~/.codex/worktrees/lang-1432-prev/`，只把 `auto-lang` 换成 `master@953795de86`（`t03/ui_compare.sh r2`）→ rc=101，`cannot update the lock file … --locked was passed`。用 `cargo metadata --offline` 试算锁差异**仅一行**：`master` 线需要多一条 `chrono` 依赖边；`aace-dev` 线不需要。检出已还原。结论：`auto-ui@66004bd5` 的锁与研发线 `auto-lang` 相配，与 `master@953795de86` 不相配；宿主证据绑定在当前组合上。恢复当前组合即 `r1`。
- **§5.3 调用链**（在 `66004bd5` 干净检出上核实，均有定义与调用点）：`auto-ui-compiler/src/ui_gen/rust.rs:13756` `rewrite_if_event_arg`，`:13659` 调用——后端发射期文本改写，责任仓 `auto-ui`；`age-ace-session/src/age_session_core.rs:551/560/596` `send_args`/`send_args_to`/`send_args_to_component`，内部调 `ace_core::source::age_component::ScenarioOp::send_args_from_values`——1297 用例第 41、43 行走此入口；`auto-lsp/src/diagnostics.rs:192` `check_ace_project(AceEngineChoice::AceAV, …)`，实现在 `auto-lang` 的 `auto_host_runtime`。
- **1431 编辑器序列**：由 `m4::editor_diagnostics` 22 例在受影响组实跑覆盖，含 `t01_lsp_inputs_frozen_with_independent_positions`（`LSP_VERSION_SEQUENCE`）。诊断原文、版本与清空以 `v02_late_result_is_refused_and_fix_clears` 等用例为准。**真实 LSP 进程未运行**，按 §6 归 UI 的 LSP 接入案；`UNLOCATED` 与原始 EOF 记录的分列见 1431 报告 §3，本案未新增观测。
- 未验项：T-04～T-06、§6 并集在冻结提交上的复验、SD-01、路线回填。两组检出在 T-06 按守卫规则清理。

2026-12-24 · stage: work (T-04) · PLAN-1432 r4 · outcome: **execution_done**（6/8）· worktree: `~/.codex/worktrees/lang-1432/auto-lang` · branch: `plan-1432-dev` · 并集提交 `9c99a3e1db`；其上 `37bcb017e3` 仅含 SD-01 文档 · next: review / T-05，在 `37bcb017e3` 上复核并集。
- **§6 并集**（`t04/union`，`t04/run_union.sh`，提交 `9c99a3e1db`，`source_state == prepared_source_state == dd72ba2990f0…`，`gate_passed: true`，等空闲后启动，driver 141.137 s；启动瞬间系统负载 23.85，无 cargo 进程，逐例耗时偏保守）：

| 组 | 执行 / 排除 | 组内最高单测 | 结果 | 用时 |
|---|---:|---:|---|---:|
| `ace-aac` | 28 / 0 | 1.531 s | PASS | 6.4 s |
| `ace-aac-frontend` | 131 / 3（既有 `#[ignore]`） | 10.958 s（见下） | PASS | 33.4 s |
| `ace-aac-incremental` | 37 / 0 | 3.854 s | PASS | 9.8 s |
| `ace-semantics` | 307 / 0 | 0.546 s | PASS | 5.9 s |
| `ace-lowering` | 12 / 0 | 0.095 s | PASS | 0.5 s |
| `ace-spark-av` | 4 / 0 | 48.421 s（1383 既有） | PASS | 50.4 s |
| `ace-spark-a2r` | 19 / 0 | 30.065 s（1383 既有） | PASS | 33.1 s |
| `auto-ace-config` | 1 / 0 | 0.005 s | PASS | 0.3 s |

  合计 **539/539**。本案触面只在 `tests/aac-syntax/tests/m4/`，按 §6 起始组执行，未再扩组。1383 的既有用例 19–48 s 与 1431 的 `editor_diagnostics::v03_domain_string_producer_is_unlocated_and_classes_stay_apart` 10.958 s 均为既有用例，照实报告、未改动。
- **清单重建**：`M4_CORPUS_DUMP_MANIFEST=1` 下重建，与 T-00 文件逐字节相同（SHA-256 `c231ed1ba7906d12648d7991f4569057b42e460cb9737d2beaa4e4d39640cc4c`）。重放表导出为 `m4-consumer-replay-sheet/1`（7 行，含 `lines_differing_after_signed_sentinels`）。
- **一次不计证的重跑**（`t04/manifest-run`）：为补清单导出重跑八组，539 例全部通过，但运行期间提交了 `37bcb017e3`，门禁报 `code/config/inputs changed during execution`、`gate_passed: false`。这是门禁的应有行为；该次结果只取清单文件，不作通过证据。有效证据为 `t04/union`。
- **冷/热与复用**：`consumer_replay` 不新增工程；其原生闭包首次构建计入首轮（合并在别名+借用用例里 15.0 s、普通函数 11.2 s），缓存命中后 0.005–8.130 s。峰值内存未测。
- **逐项差异（交上游，本案不修）**：

| # | 差异 | 归属 |
|---|---|---|
| 1 | 别名 `1088`、借用 `1086`、插值 `1079`、AGE `1095` 在 `scalar` 档两端均出错并恢复成不同的树（归一后 35 / 19 / 241 / 14 行） | PLAN-1423、1424、1425 |
| 2 | Rust 受检车道：别名停在 `resolve`，借用与 AGE 停在 `bind` | PLAN-1425 |
| 3 | 增量 `1096` 错误步与修复步的复用声明数为 0 | PLAN-1426 |
| 4 | `auto-config.at` 无 `reuse` 属性，配置文档零复用 | Parser-021 |
| 5 | `corpus.rs` 只把 `u32::MAX` 转有符号，其余节点哨兵仍按无符号打印 | PLAN-1422（本案未改比较器，以归一化对比旁证） |
| 6 | 1431 用例超 10 s 门（三次 10.958–11.350 s，自记 5.633 s） | PLAN-1431 |
| 7 | `8125b5c`、`2f7175c` 只在 `plan-021-dev`，未进 `auto-parser` 主线；示范语法为 9 个目录而非“八门” | Parser-021 |
| 8 | `auto-ui@66004bd5` 的锁与 `auto-lang@master@953795de86` 差一条 `chrono` 依赖边 | auto-ui |

- **宿主交接（哪些要接宿主、哪些留在后端发射）**：

| 样本 | 现有来源 | AACE 结果 | 下一步 | 当前负责仓与替代条件 |
|---|---|---|---|---|
| AGE 事件 `send_args("Add", 7)`、`(5)` | `AgeSession::send_args` → Rust 参考 `ScenarioOp` | 1430 受检执行，`(7,7)`、`(12,5)` | **要接宿主** | `auto-ui`；1430 已交，由宿主接入批切换 `send_args` |
| 事件实参 `if cond { … } else { … }` | `rewrite_if_event_arg` 文本改写 | 未产出受检表达式 | **留后端发射** | `auto-ui`；待 AACE 产出受检事件 HIR/IR 表达式后退场 |
| 工程诊断 | `check_ace_project(AceEngineChoice::AceAV)` | 1431 工程诊断投影 | **要接宿主** | `auto-ui` + `auto-lang`；接通后复验 1430 的实参定位再切换 |
| 编辑器序列 | 1431 的 22 例（进程内） | 同左 | 真实 LSP 进程归 UI 的 LSP 接入案；Windows 专属进程归 M8.5-C | `auto-ui` |
| `s3` 坏编辑保旧后修复 | `AgeSession::update_body` | — | 已验证，无需接入 | — |
| 普通函数、别名、借用、插值、配置、增量 | Rust 参考与生成前端 | 见上表 #1–#5 | 后端对齐，不接宿主 | 语言仓各案 |

- **1418～1420 之后须重算的部分**：三案为 M3/M3.5 签收案，其报告未给 1432 留重算项，本案度量不取自它们的交付件。唯一绑定是 `language.suite.ad`（SHA-256 `939069704eed…`）；若其最终交付改动语料，须重算清单分母与七类样本。
- **SD-01 已备**（`37bcb017e3`，待复审）：`docs/specs/auto-test-case/aac-language-parity.md` 新增 §5.1。
- 未验项：T-05 独立复审、T-06 合并与清理；`37bcb017e3` 上的并集复核；路线 `#spark-second` 回填；峰值内存；真实 LSP 进程。两组检出（`lang-1432`、`lang-1432-prev`）待 T-06 清理。

2026-12-24 · stage: review · PLAN-1432 r4 · outcome: **needs_fix** · reviewed_commit `37bcb017e3afb1505949ecc3065ec89fb8d510bf`（基 `aace-dev@eef2784946`）· 复审人：独立上下文的 final reviewer，非实施会话，未改动实施树 · 正式复审见 [plan-1432 复审](../../reviews/plan-1432.md) · next: work（有界修复）后受影响复审。
- **有实测证据的部分**：11 个新用例热跑最高 8.309 s；八组冻结并集 539/539、`gate_passed: true`（`source_state == prepared_source_state == 8021a64a07f7…`，driver 138.477 s，等 1448 构建结束约 5 分钟）；宿主对照以 `ui_compare.sh rv1` 重跑，1297 与 `s3` 3/3 通过，五仓前后零改动；七个负控经推演与实跑确认真实发生且被点名；`signed_sentinels` 判定正确；SD-01 的实测基线数值逐项复现。
- **阻断发现**：F-01 SD-01 一句失实——原文称身份不符即 `IdentityMismatch` 或 `ExecutorSwap`、不再比较树与诊断；实际只有 `ExecutorSwap` 早退，`IdentityMismatch` 记录后仍继续比较并并列报告。F-02 `corpus.rs` 中 T-00 新增的 3 处 rustfmt 偏差（基线干净，故为本案引入；实施者在 T-01 同步时误判为上游既有）。
- **非阻断**：F-03 插值行未把“十列 AST”具名列入未执行项；F-04 1431 既有用例 10.86 s 超门，非本案；F-05 表级 helper 对 `none:` 前缀与 `replayed` 字段不做内容校验（观测级负控不受影响）；F-06 `aace-dev` 已前进，合并前须重新同步并重跑门禁。
- **修复**（`00e63d10aa`，有界修复第 1 轮）：SD-01 该句改为分别陈述两种身份不符的处理；`corpus.rs` 三处格式化（纯格式，另按 rustfmt 惯例补尾逗号，无行为变化）；插值行补具名 `ten-column AST projection`。随后同步 `aace-dev@60a30cab18`（1447、1448 已合入，无重叠）→ `f373603cc2`，其上重跑八组并集待记。

2026-12-24 · stage: review · PLAN-1432 r4 · outcome: **pass**（第 2 轮聚焦复审）· reviewed_commit `20f2ac17e28e3734c3ede8f0898253e8c52227eb`（基 `aace-dev@60a30cab18`）· next: merge。F-01～F-03 关闭，F-04、F-05 维持非阻断，F-06 关闭并保留合流关卡。复审人在该提交上重跑：`consumer_replay` 11/11（最高 8.015 s），`corpus` 与 `incremental` 10/10（最高 7.914 s），`checked_events` 12/12；八组并集复用 `t05`（`f373603cc2`，`gate_passed: true`，539/539，`source_state == prepared_source_state == e4b3ac84bca6…`，driver 138.267 s）。正式复审见 [plan-1432 复审](../../reviews/plan-1432.md)。

2026-12-24 · stage: merge · PLAN-1432 r4 · outcome: **pass**。
- `landed`：`aace-dev` 由 `60a30cab18` 快进到 **`8472c2b47a`**，与 `plan-1432-dev` 顶端一致。合入前复核：工作区干净，`aace-dev` 为分支祖先，`00e63d10aa..f373603cc2` 的 15 个文件与本计划零重叠，`f373603cc2..8472c2b47a` 只有两份复审文档。
- `canonical_verified`：`60a30cab18..aace-dev` 共 9 个文件（`docs/reviews/plan-1432.md`、`docs/specs/auto-test-case/aac-language-parity.md`、`tests/aac-syntax/tests/m4/` 下 7 个），+2183 / −125。SD-01 即规范现有的 §5.1。
- `archived`：报告 [plan-1432.md](../../reports/plan-1432.md)；路线 `#spark-second` 回填，第二批 7/7，语言仓 17/18 已归档。
- 未闭项交后续：`aace-dev` 不含产品线 1436（`d51298ef6`、`8b607017a`），其语法与增量改动正是本案 Rust 参考路径所依赖的库，两线合流后须复验清单分母与七类冻结值；[报告 §3](../../reports/plan-1432.md) 的八项差异、[§4](../../reports/plan-1432.md) 的宿主交接。
- `cleaned`：`plan-1432-dev` 顶端与 `aace-dev` 同为 `8472c2b47a`，十个检出（`lang-1432` 与 `lang-1432-prev` 两组，各含 `auto-lang`、`auto-ui`、`auto-parser`、`auto-web`、`auto-down`）逐一核对为干净、零链接后用 `git worktree remove` 移除，共约 22.7 GB；空组目录已删；分支 `plan-1432-dev` 在确认与 `aace-dev` 顶端相同后删除；`plan-artifacts/plan-1432`（5.7 GB：清单、Gen1 入口、各轮运行与复审材料）在证据折入本计划 §9、报告与复审后删除，登记表 `.retention/policy.json` 由在途改为已删除，无具名持有。本机为 Linux，无 `wt-guard.ps1`，以链接扫描（全部为 0）加 `git status --short` 代替。
- 批量回归：上次收据覆盖 `PLAN-1430`（十号触发），1432 不是十的倍数，M4 尚未签收，不触发新一批。

**归档后复核（2026-12-24）。** 本节 T-02/T-02b 的生成器源码等同判断与示范语法目录推断已由[报告 §6](../../reports/plan-1432.md#generator-audit)更正。保留历史执行记录与归档状态。独立 Config 样本须同版重建后再验收。

## 10. 待澄清事项

若现有宿主不可在 Spark 构建，保留首败、依赖版本和最小重现，交 UI 负责人。必需的 AGE 对照在补验前保持未完成。生产候选的跨端接管归 M8.5。
