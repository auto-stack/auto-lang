---
plan_id: PLAN-1141
status: archived
feature_name: AAC CL 语料入口、Oracle 与逐项复跑
author: [Codex]
created_at: 2026-11-26
updated_at: 2026-11-26
plan_revision: 3
current_step: 6
total_steps: 6
depends_on: [PLAN-1054, PLAN-1140]
supersedes_spec_components: [docs/specs/auto-test-case/aac-language-parity.md]
new_spec_components: []
touched_goals: [GOAL-002]
affects: [auto-test-case, auto-ac]
---

# [PLAN-1141] AAC CL 语料入口、Oracle 与逐项复跑

## 0. 变更摘要

承接 1054/T-14 的测试接入与观测债务。历史 551 项中有 128 项 `adapter_error`、32 项 `unsupported_entry`、5 项 `unsupported_av_options`、1 项 `no_paired_av_check`。先建立当前版本的逐项清单，再补齐真实观测，供 1142 编译实现与 1143 三代认证使用。

## 1. 目标

固定现行 `language.suite.ad` 的用例、检查项和适用条件。让每个 required 项可以按检查契约执行并产生可信的结果、拒绝或具名编译缺口。语言实现依赖由对应计划负责。

## 2. 架构方案

`crates/auto-lang/test/cases/language.suite.ad`、`crates/auto-lang-core/src/test_cases/ac_gen1.rs`、`experimental/ace/tests/aac-gen1/src/bin/gen1-worker.rs` 和共享 `auto-test-case` 契约。以 `gen1_cl_matrix_replay` 的手工入口和 `ac-aac-gen1/native-run-v1` 为起点，复用原样 AutoDown 用例和退出码、流、诊断比较器。

## 3. 技术栈

Windows x64 MSVC，AAC Auto 主体和仓内 Rust 测试/机器后端。实施使用专树 `D:/autostack/.wt/lang-1141/auto-lang` 与 `plan-1141-dev`，材料登记在 `D:/autostack/plan-artifacts/plan-1141/`。保留原有工具制备、样本、资源和平台条件。

## 4. 需求分析与背景调查

用户于 2026-11-26 要求核查 1054 归档债务并起草后继计划，本次交付范围为仓内计划和追踪文档。按现行清单及原样检查冻结范围。

1054 归档首轮是历史快照。1140 已整理语料编号，按文件内容、fixture、检查 ID 与 oracle 摘要比对，单列改名与真实分母变化。1068 的已交和在途义务以实际 check 行核对。

依据 [1054 归档](1054-aac-generations-and-independent-certification.md)、[债务清单](../KNOWN-DEBT-AND-RISKS.md)、[1068 现行任务](../1068-ace-m2b-three-backend-parity-and-aac-proof.md) 与 [aac-language-parity.md](../../specs/auto-test-case/aac-language-parity.md).

## 5. 详细设计

- 先保存源身份、清单版本、适用 profile/target、用例及 oracle 指纹、现有 551 项的可追溯对应关系和缺口 owner。同一 check 的 adapter、源语义和后端缺口可以依次暴露，主结果按真实阶段记账。
- 按原契约支持 `av_channel`（含 `unit`＋非空 stdout）、`result`、`artifacts`、`trace`、`nodes`。以真实进程流、经声明入口的返回值、实际产物及对应阶段的观测为来源。缺生产观测时列明需要的最小边界，由适配层和该生产 owner 对齐。特别区分程序 `exit` 与函数 `result`，诊断与流独立比较。
- 逐条处理不支持的 entry/options 和缺 paired oracle。对真实不同阶段采用相符入口和等价的选项语义，检查视图、包、模块、环境及边界。缺对照用已有真 AV/规范证据补接。维持既有适用条件，required 项以外的理由可审计。
- 输出可供 `PLAN-1143` 读取的逐行真实记录，带阶段、输入/工具/产物身份和独立期望来源。AV 只能为独立对照，AAC 行从所声明的 AAC 路径产生。

### 规范增量

| delta_id | 操作 | 目标 | 合同变化与依据 | 验收 |
|---|---|---|---|---|
| SD-01 | 按实测修订 | `docs/specs/auto-test-case/aac-language-parity.md` | 从 program/exit/streams 限定入口扩展至已交付的分阶段观测，规定 required 行与证据身份。 | AC-01/02/03 |

## 6. 测试设计

以下验证待实施。按实际触面使用固定组，重用冻结身份一致的收据。

| ID | 计划验证 |
|---|---|
| V-01 | 在 `ac_gen1.rs` 命名 `gen1_cl_matrix_replay` 入口使用绝对路径 `AAC1054_CL_SUITE`、`AAC1054_CL_OUT` 与已钉扎准备目录。保留 discovery 错误、真实执行数、旧新 ID、原适用条件和分桶。 |
| V-02 | 真实 PE 和各阶段产物对照。用错 stdout、结果类型、缺/错 artifact、trace/nodes、替换 worker 与未声明通道反控。跑 `cargo t case-aac-gen1-language-parity ace-aac-gen1`。 |
| V-03 | 逐项复验原 entry/options/no pair 的现行对应行。用原样 AV 入口或规范提供的独立 oracle 检查适用条件和真实语义。 |
| V-04 | 重跑当前完整 Gen1 CL，逐项核对接入账，所有 required 行可追溯。待生产侧实现的观测和语义逐项交接 1142 或 1068 的实际 owner。 |

## 7. 验收标准

| ID | owner_stage | 结果 |
|---|---|---|
| AC-01 | work | 现行清单覆盖全部历史对应项，调整可审计，所有 required 行都有独立预期、执行入口和责任记录。V-01/03。 |
| AC-02 | work | 适配器覆盖约定观测，未出现无归属的接入错误。缺生产能力的行有真实证据与对应任务。V-02/04。 |
| AC-03 | review | 逐项复核验收、原样证据及边界，核未闭项、格式和规范增量。 |
| AC-04 | merge | 核落地身份，交可复用的证据和剩余具名交接。 |

## 8. 执行步骤

实施开始时在可用任务面板登记下列任务 ID。

- [x] T-01 冻结当前清单与行归属
  - owner_stage: work。运行当前 Gen1 清单重放，保留历史 551 项对账和现行逐行快照。对照 1068 T-11–T-17 分派实际首个失败环节：1141 交付逐行 `phase`/`code`/`gap_family`/`owner` 台账（收据行），[1142](../1142-aac-cl-compiler-implementation-and-hir-verification.md) T-01 以该台账对账 1068 已认领/在途条目并分派自身批次；1141 不认领生产、不改 1068 范围。 对应 V-01。
  - ✅ 2026-11-26：现行套件 `language.suite.ad`（37 文件/617 例/617 AV 检查，suite SHA-256 `78c26d5e…`）逐行快照 617 行；与历史 551 对账见 §9：1054 归档终态 551 = 31 PASS/248 FAIL/106 ERROR/128 adapter_error/32 unsupported_entry/5 unsupported_av_options/1 no_paired；保留的最近语料 `1107ce03e`（33 文件/585 例，suite SHA-256 `8208c209…`）同入口 585 行（24/261/107/130/57/5/1）。现行 585/585 历史 Case 按 ID 与源码字节全保留、0 改名；新增 32 例（1136 的 11 ops + 2 py.operators，1137 的 19 py.reflected），17 条 1137 适用性 held 行 + 1 条无配对行为现行排除，required = 599。逐行首个失败环节与 owner 由 T-04 收据承载。
- [x] T-02 接入观测契约
  - owner_stage: work。前置 T-01。覆盖 channel/result/artifacts/trace/nodes 及原有诊断/流。验证真实进程、工件和阶段观测，补缺失通道及内容篡改负控。 对应 V-02。
  - ✅ 2026-11-26：worker 新增 `observe` 请求面与 `channel`（解码 ABC 入口签名 + 真实 PE 退出码）、`result`、`artifacts`、`trace`、`nodes` 观测；未请求面出现、请求面缺失、通道/结果/工件/trace/nodes 内容篡改、替换 worker、unit 与 int 0 区分均有负控（`test_cases::ac_gen1` 22 例）。真实观测：32 条 run PASS 均带 `channel=value` 与 PE/ABC 身份，2 条诊断 PASS 带阶段/码；缺失生产面声明 `observable:false` 并记具名缺口，不臆造值。unit/文本/对象结果当前无真实运行行（见 §10）。
- [x] T-03 补入口与选项映射
  - owner_stage: work。前置 T-02。逐项处理 32/5/1 个历史接入问题在现行清单中的对应情况。按 contract 校验生成工具包和运行上下文，核缺 fixture、错调用方式、错选项的拒绝。 对应 V-03。
  - ✅ 2026-11-26：历史 32 unsupported_entry 现为 0 预拒绝——`AutoScript`（`.as`）按其真实字节进 AAC 前端（旧 71 行全部进入编译，失败具名为 `bind.*`/`instance.*` 缺口）；历史 5 unsupported_av_options 与现行 `foreign`/`error-kind`/`error-span`/`session`/`product-from`/`entry-unit` 逐项映射为具名选项缺口，不再静默通过。新增 worker 请求准入控制（畸形行、相对路径、未知/重复观测面、入口非首、`..`、重复源、越根路径）与缺 fixture/解析失败 → 不可信 adapter_error（收据拒绝）核对。
- [x] T-04 交付重放报告
  - owner_stage: work。前置 T-03。串行复跑现行 Gen1 矩阵，逐行记录适配进展、首个缺口与 owner，交 `PLAN-1143` 收据格式及划界。 对应 V-04。
  - ✅ 2026-11-26：`gen1_cl_matrix_replay` 现输出 `aac-cl-receipt/1`（`gen1-cl-receipt.json`）+ 逐行 JSONL；fail-closed 校验分母、重复行、闭集状态、PASS 源/预期/观测身份、缺口 owner。冻结修订 r6：617 行 = 599 required + 17 declared_skip + 1 no_pair，34 PASS / 78 FAIL / 487 named_gap / 0 adapter_error，receipt 校验通过。1143 收据格式与划界见 §9。
- [x] T-05 独立复审
  - owner_stage: review。前置 T-04。独立核对冻结变更、逐项证据、现行适用条件及漏项。复用身份不变的验证记录，按实际触面补必要回归并核规范增量。 对应 AC-03。
- [x] T-06 落地与交接
  - owner_stage: merge。前置 T-05。核正式版本与受审身份，沉淀实测规范增量、记录债务进展、交接证据、归档并按守卫清理。 对应 AC-04。

## 9. 复审记录

2026-11-26 r2 同步三计划交接，当前 0/6。1141 的逐项分母、适用条件、证据和测试适配验收沿用 r1。

- 2026-11-26 stage: work | plan_id: PLAN-1141 | plan_revision: r2 | outcome: pass | worktree: D:/autostack/.wt/lang-1141/auto-lang | branch: plan-1141-dev | base_commit: f20b108bf | code_commit: ff5a4c90e | dependency_revisions: PLAN-1054/1140 archived；Gen1 工具 prep2（tools.manifest blake3 65f385e7…、compile.manifest f2c5db88…）| task_ids: T-01..T-04（4/4）| evidence: 下述四节 + `D:/autostack/plan-artifacts/plan-1141/`（cl-final、groups/final-*）| blockers: 无 | next: review

### T-01 清单冻结与历史 551 对账

- 现行身份：`language.suite.ad` suite SHA-256 `78c26d5e…`，37 文件 / 617 例 / 617 AV 检查；选择后 617 行，无 discovery 错误。
- 历史锚点：1054 归档终态 551 行 = 31 PASS / 248 FAIL / 106 ERROR / 128 adapter_error / 32 unsupported_entry / 5 unsupported_av_options / 1 no_paired；保留的最近语料 `1107ce03e`（33 文件 / 585 例，suite SHA-256 `8208c209…`）同入口重放 585 行 = 24 / 261 / 107 / 130 / 57 / 5 / 1（1054 §9 r9 记录）。
- Case 身份映射（按源码字节 SHA-256 与 Case ID 比对 `1107ce03e` 快照与现行语料）：历史 585/585 Case 全部保留（0 改名、0 删除）；新增 32 例 = `08_types/operator-methods` 11（1136）+ `20_script/python-operators` 2（1136）+ `20_script/python-reflected-arithmetic` 19（1137）；文档级变化为 PLAN-1140 两级编号（23 类目录、标题 `NNN-slug`；Case ID 与块体字节不变，见 1140 §9）。
- 分母：现行 617 行 = 599 required + 17 `declared_skip`（`py.reflected.1137.*` 的 AV-ONLY-1078-1096 held 行）+ 1 `no_paired_av_check`（`av.parity.1086.collections-str` 的 AV 检查使用 `ac-av/collections-source-run-v1`，不属本选择）。
- 具名证据限制：1054 材料区按 merge 全删裁定已删除，551 的逐行清单不可重建；551→617 只能以归档聚合、`1107ce03e` 快照与现行 Case 身份映射对账，不能逐行声称一一对应。该限制在 1143 T-01 核受审分母时沿用。

### T-02 观测契约

- `gen1-worker` 新增 `observe` 面：`channel`（解码 ABC 入口签名 unit/value/text/object + 真实 PE 退出码载荷）、`result`、`artifacts`、`trace`、`nodes`；请求面缺失或未请求面出现即拒绝（替换/陈旧 worker 控制）。
- 判定：unit 通道同时核通道名与「unit → PE 退出 0」消费者映射；`value` 载荷必须等于真实退出码；text/object 结果、artifacts、trace、nodes 无本车道生产形态时 worker 声明 `observable:false` 并给出边界，父端记具名缺口，不臆造值。
- 负控（`test_cases::ac_gen1` 22 例；`cargo test -p auto-lang-core --lib test_cases::ac_gen1` exit 0）：错 stdout 字节、unit 与 int 0 区分、unit 载荷、错 result 文本、缺/错 artifact、trace/nodes 不符、请求面缺失/未声明面、替换 worker 摘要、AV 选项面缺口、receipt 伪造/少报/重复/无身份/adapter_error。
- 真实观测：final 收据 34 PASS 中 32 条 run 行带 `channel=value` 与 PE/ABC/对象包/桥/编译者身份，2 条诊断 PASS 带 parse 阶段与 `source.syntax` 码；`MN-COLL-TRAP code=21` 的 list-index 陷阱现映射 `av.trap.list-index`（1082 bounds 行转 PASS）。

### T-03 入口与选项映射

- 历史 32 `unsupported_entry`：现行预拒绝归零。`AutoScript`（`.as`）按真实字节进 AAC 前端（旧 71 行全部进入编译，失败具名为 `bind.*`/`instance.*`）；适配器不再按语法预拒。
- 历史 5 `unsupported_av_options`：现行 `foreign` 72 行、`error-kind`/`error-span` 20 行（`product_from`/`session`/`entry-unit` 现为 0）逐项映射；AV 专属观测面在 Gen1 无等价形式，行不得因其余面通过而 PASS，记 `gen1.option.*` 具名缺口（owner PLAN-1142，细节指向 T-09/provider 范围）。
- 运行上下文拒绝：新增 `gen1_worker_request_admission_refuses_wrong_invocations`（畸形行、缺 prep/source、相对路径、未知/重复 `observe` 面、project 入口非首、`..`、重复源、越根路径 → `gen1.request`；良构请求真实运行 exit 7 并绑定 PE 身份），`ace-aac-gen1` 20/20 PASS。缺 fixture/解析失败走 `adapter_error`，被 receipt 闭集拒绝，不充 PASS。

### T-04 重放收据与 1143 交接

- 入口：`cargo test --offline -p auto-lang-core --lib test_cases::ac_gen1::tests::gen1_cl_matrix_replay -- --ignored --exact --nocapture`；env `AAC1054_CL_SUITE`（绝对）、`AAC1054_CL_OUT`（绝对）、`AAC1053_GEN1_DIR`、`ACE_AAC_COLLECTIONS_LIB`/`ACE_AAC_TEXT_LIB`。
- 冻结修订 `ff5a4c90e` 实测：617 行，required 599，34 PASS / 78 FAIL / 487 named_gap / 17 declared_skip / 1 no_pair / **0 adapter_error**；wall 131.8 s，exit 0（receipt 校验通过）。suite SHA-256 `78c26d5e…`；receipt SHA-256 `7d9ab6cf…`（509,946 B），rows JSONL SHA-256 `8a1c8fd1…`（420,861 B）；工具 tools.manifest blake3 `65f385e7…`、compile.manifest `f2c5db88…`。
- 缺口分布（named_gap 487）：resolve 133（含 `bind.unresolved` 99，控制台 `print` 等内建未绑定）、pending-work/effects 92、typecheck 78、pending-work/foreign 55、hir 35、pending-work/templates 32、instances 29、pending-work/compile-time 26、parse 5、mir 1、compile 1；FAIL 78 为与 AV oracle 的具体阶段/码矛盾（owner PLAN-1142）。
- 收据格式（1143 直接消费）：`aac-cl-receipt/1` JSON：`schema/generation/suite_path/suite_sha256/tool_identity{gen1_dir,tools_manifest_blake3,compile_manifest_blake3,driver_manifest_blake3}/rows_total/denominator/status_counts/rows[]`；每行 `case/case_file/case_file_sha256/check/expect/status/owner/phase/code/gap_family/gap_code/channel/source_sha256/oracle_sha256/evidence{abc,object_bundle,executable,compiler,bridge,…}/detail`。校验 fail-closed：闭集状态、唯一 `(case,check)`、`rows_total`=行数、`denominator`=required 行数、PASS 带源/预期摘要 + run 行入口通道/PE 身份或诊断码、named_gap 带 gap_code+owner、FAIL 带 mismatch/code、排除行带适用性理由。1143 须对 Gen1/Gen2/Gen3 各交同分母 receipt，并在父门拒绝少报分母、重复行、无身份 PASS。

### 固定组与基线（冻结 `ff5a4c90e`）

- `case-aac-gen1-language-parity` PASS（29 项选中，gen1 行 28/28）；`ace-aac-gen1` PASS（20/20，含新请求准入控制）；`ace-adapters` 116/117，唯一红 `test_cases::abi::source_protocol_tests::source_parent_oracle_failure_rejudges_the_same_compiler_root_without_caching_pass` 报 `abi worker error restore: foreign.authority.runtime-or-emitter`，即 KNOWN-DEBT `D-1109-ABI-C-RUNTIME-PIN` 的既有 A2C runtime 摘要钉红（1136 已用前后差集证明非其计划所致）；本计划模块 `test_cases::ac_gen1` 全绿。并集 wall 48.1 s。

- 2026-11-26 stage: goal | plan_id: PLAN-1141 | plan_revision: r2 | round: 1 | from: work | to: review | status: execution_done | outcome: pass | worktree: D:/autostack/.wt/lang-1141/auto-lang | commit: ff5a4c90e | next: review

- 2026-11-26 · stage: review | review_scope: final | reviewer_identity: 独立复审子代理 reviewer（新上下文，未参与实现；限制：未重建 Gen1 工具制备，复用 gen1-prep2 并按 blake3 逐文件复核；CL 矩阵独立复跑 1 次，未重建 1054 已删的 551 逐行清单）| plan_id: PLAN-1141 | plan_revision: r2 | outcome: needs_fix | worktree_path: D:/autostack/.wt/lang-1141/auto-lang | branch: plan-1141-dev | reviewed_commit: ff5a4c90e | base_commit: f20b108bf | dependency_revisions: PLAN-1054 archived（r10：551=31/248/106/128/32/5/1；r9@1107ce03e 585=24/261/107/130/57/5/1）、PLAN-1140 archived（语料两级编号）、PLAN-1142/1143 drafting；Gen1 prep2 tools.manifest blake3 65f385e7…、compile.manifest f2c5db88…、driver.manifest 3362855c…、gen1-worker 8d577235…、ace-aac-bridge 827d6592…、aac1053-compile d0bc7dd2… | spec_inputs: docs/specs/auto-test-case/aac-language-parity.md @ ff5a4c90e（+67/−20，SD-01）；参考 docs/specs/auto-ac/aac-certification.md、aac-complete-semantics.md、docs/plans/KNOWN-DEBT-AND-RISKS.md（D-1109-ABI-C-RUNTIME-PIN）| acceptance_results: AC-01 partial（617 行/599 分母/585 身份对账/32 新增/全 required 行 expect 与 owner 可复核；T-01 的 1068 保留项延后=F-02）/ AC-02 pass（现行矩阵 0 adapter_error；487 named_gap + 78 FAIL 全 owner=PLAN-1142；观测契约与负控为真实变异；潜在 option 面空洞 F-01）/ AC-03 fail（新增编译告警 F-01；规范措辞 F-03；收据字段命名 F-04）/ AC-04 pending(merge) | pending_closeout_gates: F-01 消告警并落实 refusal 路径的 option 面语义+单测；F-02 补 1068↔行 owner 对账或以 r3 明确记录延后与 owner；F-03 规范 §3 措辞；F-04 receipt 身份字段算法命名；F-05 记录 1143 的 PE 归一化消费边界；修后重跑模块 22 例 + `case-aac-gen1-language-parity ace-aac-gen1 ace-adapters` 并集并回 review | findings: F-1141-R1-01（中）`judge_refusal_row` 的 `option_gap` 未使用→新增 `ac_gen1.rs:1229 unused variable` 告警；refusal/PASS 路径不消费选项面，error-oracle 行未来可在选项面未观测时 PASS（现行 617 行无此类 PASS，潜在空洞）；F-1141-R1-02（中低）T-01 的「1068 T-11–T-17 保留/分派」被延后到 1142 T-01，收据无 1068 归属（565 非 PASS 行 owner 全为 PLAN-1142）；F-1141-R1-03（低）规范 §3 把 result/artifacts/trace/nodes 写成「已交付的面」，实际恒 `observable:false`（§4 又正确声明无生产者）；F-1141-R1-04（低）receipt `tool_identity.*_sha256` 实际存 blake3（helper `manifest_sha256` 返回 blake3），1143 消费有算法歧义；F-1141-R1-05（info）`evidence.executable_blake3` 每次重链不同，冻结 receipt 哈希不可跨跑复现，1143 须按 `normalize_pe_for_determinism` 判 PE 确定性 | evidence: 复审独立重跑 `cargo test -p auto-lang-core --lib test_cases::ac_gen1`（exit 0，22 passed/1 ignored，新告警见 F-01）与 `gen1_cl_matrix_replay`（exit 0，617 行/599 分母/34 PASS/78 FAIL/487 named_gap/17 skip/1 no_pair/0 adapter_error，wall 171.54 s）；重算 receipt SHA-256 `7d9ab6cf…`（509,946 B）、rows `8a1c8fd1…`（420,861 B）与冻结一致；独立重跑 receipt 仅 32 条 `executable_blake3` 不同（F-05）；`cargo check -p ace-aac-gen1-conformance --all-targets` exit 0、被改 ACE 文件 0 告警；四个被改 Rust 文件 rustfmt --check exit 0；固定组复用：`case-aac-gen1-language-parity` 29/29（gen1 28/28）、`ace-aac-gen1` 20/20、`ace-adapters` 116/117（唯一红为 D-1109 既有基线），并集 48.08 s | 时序：ac_gen1 模块 22 例 build 2.03 s + run 0.02 s；新用例 `gen1_worker_request_admission_refuses_wrong_invocations` 0.864 s（≤10 s）；手工 CL 重放为 `#[ignore]` 计量入口非日常；日常车道用 pinned_worker 不隐式构建 | next: work（修 F-01..F-04，F-05 记录；修后回 review）

- 2026-11-26 stage: goal | plan_id: PLAN-1141 | plan_revision: r2 | round: 2 | from: review | to: work | status: executing | outcome: needs_fix | worktree: D:/autostack/.wt/lang-1141/auto-lang | commit: ff5a4c90e | next: work

### r3 修复记录（2026-11-26，回应 F-1141-R1-01..05）

- **F-01（中）已闭**：`judge_refusal_row` 现消费 `option_gap`——Error oracle 的声明诊断匹配但行同时声明 AV 专属选项面时，记 `gen1.option.*`/`gen1.entry.*` 具名缺口（不再 PASS），矛盾诊断仍优先 FAIL，success oracle 仍保留更早的编译器缺口。新增 `an_error_oracle_with_an_unobserved_option_face_is_a_named_gap`（匹配→缺口、错误诊断→FAIL、success→编译器缺口三臂）。顺带修正确诊：声明码相同但适配器无 Stage 映射的诊断（如 `source.argument`）按码+消息身份比较，匹配即 PASS/消息不符即 FAIL，不再一律记缺口。`cargo check -p auto-lang-core --lib --tests` 对被改文件 0 告警（原 `ac_gen1.rs:1229 unused variable` 消失）。
- **F-02（中低）已闭**：计划 r3 修订 T-01 完成谓词——1141 交逐行 `phase`/`code`/`gap_family`/`owner` 台账，1142 T-01 以该台账对账 1068 已认领/在途条目并分派自身批次；1141 不认领生产、不改 1068 范围。AC-01 不变。
- **F-03（低）已闭**：规范 §3 改为「已交付且可判定」= 退出码/流/诊断/入口通道；`result`/`artifacts`/`trace`/`nodes` 为「契约判定已接线、当前无生产者 → 具名缺口」，并写明入口通道对每个运行行总是观测（除它外只请求 oracle 声明的面）。
- **F-04（低）已闭**：receipt `ToolIdentity` 字段改为 `tools_manifest_blake3`/`compile_manifest_blake3`/`driver_manifest_blake3`，helper 改 `manifest_blake3`；规范与 §9 T-04 schema 同步，注明按算法命名、消费方不得按 SHA-256 比对。
- **F-05（info）已记录**：规范 §3 与 §10 注明 `evidence.executable_blake3` 是单次重链工件身份、跨跑不稳定，1143 须按 `normalize_pe_for_determinism` 判 PE 确定性。
- **验证（修复提交 `8868f7227`）**：
  - 模块：`cargo test -p auto-lang-core --lib test_cases::ac_gen1` exit 0，**23 passed / 1 ignored**。
  - CL 重放（同 prep2、同 suite）：617 行 / 599 required / 34 PASS / 78 FAIL / 487 named_gap / 17 skip / 1 no_pair / **0 adapter_error**，wall 135.36 s，exit 0；与修复前冻结行逐行比较（忽略 `executable_blake3`）**0 处差异**；receipt SHA-256 `db99cb96…`、rows `1b99652a…`，`tool_identity` 已为 `*_blake3` 字段。
  - 固定组并集（新 prepared `0fdce2bfc3b6724a`）：`case-aac-gen1-language-parity` PASS（29 选中）、`ace-aac-gen1` PASS（20/20，新用例 1.216 s ≤10 s）、`ace-adapters` 117/118；唯一红仍为 D-1109 基线（`source_parent_oracle_failure…`，`foreign.authority.runtime-or-emitter`），wall 52.35 s。
  - 首轮并集另见 `ac_a2r_hir::audit1034_ipc_03::hang_hits_exec_deadline_as_error`（"exactly one spawn: 0"，1.05 s）；同 manifest 即时重放通过（117/118 仅 D-1109），且本 diff 未触及 a2r/IPC，按机器负载/计时环境归因记录，不判本计划红。
  - 复审遗留：`worker_binary()`/`locate_worker` 已无调用点（既有文档漂移，非本 diff 引入），不扩 scope。
- **下一步**：回 review 做定向复评（F-01..F-05 关闭 + 影响面重放）；未重新复审前不声明 pass。
- 2026-11-26 stage: goal | plan_id: PLAN-1141 | plan_revision: r3 | round: 3 | from: work | to: review | status: execution_done | outcome: pass | worktree: D:/autostack/.wt/lang-1141/auto-lang | commit: 8868f7227 | next: review
- 2026-11-26 · stage: review | review_scope: final（r3 修复定向复评）| reviewer_identity: 独立复审子代理 reviewer（新上下文，未参与实现；限制：未重建 Gen1 制备，复用 gen1-prep2 并按 blake3 复核；模块测试/CL 重放/固定组并集均独立重跑，a2r IPC 计时用例单独 5 次重放）| plan_id: PLAN-1141 | plan_revision: r3 | outcome: needs_fix | worktree_path: D:/autostack/.wt/lang-1141/auto-lang | branch: plan-1141-dev | reviewed_commit: 8868f7227 | base_commit: f20b108bf | previous_reviewed_commit: ff5a4c90e | dependency_revisions: PLAN-1054 archived、PLAN-1140 archived、PLAN-1142/1143 drafting；prep2 tools.manifest blake3 65f385e7…、compile.manifest f2c5db88…、driver.manifest 3362855c… | spec_inputs: docs/specs/auto-test-case/aac-language-parity.md @ 8868f7227（SD-01，+27/−20 相对 r2）；参考 aac-certification.md（normalize_pe_for_determinism）、KNOWN-DEBT D-1109-ABI-C-RUNTIME-PIN | acceptance_results: AC-01 pass（r3 T-01 完成谓词修订可审计，AC-01 文字未变）/ AC-02 pass（0 adapter_error；选项面 refusal 路径不再 PASS；617 行与修复前逐行一致）/ AC-03 needs_fix（F-1141-R2-01 未映射码同码 PASS 跳过声明阶段且规范未记载；F-1141-R2-02 mapped 分支无测试+success 注释自相矛盾）/ AC-04 pending(merge) | findings: R1-01..R1-05 全部 closed（告警消失；error-oracle+选项面→named_gap；r3 T-01；规范 §3 分列；`*_blake3` 重命名；F-05 记录）；新增 F-1141-R2-01（低-中，现行 0 行触发；80 行声明码无 Stage 映射，1142 收敛后可能走到该分支）、F-1141-R2-02（低，mapped-Stage 选项分支无单测、success 分支注释与实现矛盾）、F-1141-R2-03（info，计时敏感门在并发负载下抖动：a2r IPC "exactly one spawn: 0" 隔离 5/5 PASS；`gen1_corpus_sweep` 在复审机并发负载 10.61 s > 10 s 门，工作件 8.223 s 通过；均非本 diff 触面）| pending_closeout_gates: F-R2-01 关闭（阶段一致性门或恢复一律 gap + 规范记载 + 阶段矛盾反控）、F-R2-02（补 mapped 码单测、修注释）、F-R2-03 由 merge 在 KNOWN-DEBT 记计时门抖动观察（owner=固定组/测试 owner，不扩 1141 scope）；修后重跑模块 23 例与并集并回 review | evidence: 复审独立重跑模块 23 passed/1 ignored（总告警 148，无 ac_gen1 告警）；CL 重放 exit 0、617/599/34/78/487/17/1/0、wall 140.37 s，与冻结行仅 32 条 `executable_blake3` 不同；并集 case 29 PASS、ace-aac-gen1 工作件 20/20（复审机并发负载 19/20，sweep 10.61 s）、ace-adapters 117/118 仅 D-1109；a2r IPC 隔离 5/5（0.67–0.71 s）；新用例 1.216–1.371 s ≤10 s；rustfmt clean；receipt 键已 `*_blake3` | next: work（F-R2-01/02 小修复 + 两连败诊断检查点；F-R2-03 交 merge 记 debt）

- 2026-11-26 stage: goal | plan_id: PLAN-1141 | plan_revision: r3 | round: 4 | from: review | to: work | status: executing | outcome: needs_fix | worktree: D:/autostack/.wt/lang-1141/auto-lang | commit: 8868f7227 | next: work

### 两连败诊断检查点（2026-11-26，第二次 final review needs_fix 后）

- **剩余不变量**
  - INV-1：一行只有在其 oracle 声明的**全部**面都真实观测、且适配器能比较**完整声明身份**（阶段+码+消息）时才可 PASS；无法比较阶段时不得以「同码」推断 PASS。
  - INV-2：每处修复分支都有「去掉修复即失败」的控制，且代码注释与实际行为一致。
- **为何前检漏掉**
  - INV-1：r3 为修 F-01 的假阴性（未映射码同码却记缺口）引入「同码即 PASS」，只考虑码身份、未考虑阶段维度；单测第一臂用未映射码且预期由测试自身构造为匹配，无法暴露「声明阶段未被核验」；现行矩阵 0 行触发，重放证据也无法暴露。
  - INV-2：新测只覆盖未映射分支；mapped 分支此前测试只覆盖「无选项面」的匹配/矛盾，未覆盖「选项面+匹配」；success 分支注释是更早草稿遗留，未随实现更新。
- **影响路径/状态**：`judge_refusal_row` 的 mapped（阶段已知）/unmapped（阶段未知）两分支 × `option_gap` 有无 × completion Success/Error；收据 `phase` 字段；规范 §3 诊断段。
- **设计/判据调整（本轮实施并验证）**
  1. 删除未映射码的「同码即 PASS」：未映射码一律记具名缺口（保守方向，不产生未核验 PASS）；规范 §3 明确「诊断 PASS 需阶段映射；未映射码仅记缺口，阶段一致性映射由 1142 扩展后启用」。
  2. mapped 分支保留阶段+码+消息全比较；option 面在诊断匹配时仍阻止 PASS。
  3. 控制表：unmapped 同码→缺口；mapped 匹配+无选项→PASS；mapped 匹配+选项→named_gap；mapped 矛盾+选项→FAIL；success+选项→更早编译器缺口。
  4. 修 success 分支注释与测试注释，使其与实现一致。
- **验证判据**：模块测试全绿（新控制 5 臂）；CL 重放行级与 r3 一致（仅链接身份差异）；并集仅 D-1109 基线红。
- **时序说明（回应 F-1141-R3-02）**：本检查点内容在实施 r4 修复前起草（约 15:41–15:43），修复提交 `5e9554295` 于 15:44:24 产生；计划簿记按规在 master 单独提交（`bdba2b810`，15:49:19），故 git 时间戳晚于修复提交，不代表检查点事后补写。

### r4 修复记录（2026-11-26，回应 F-1141-R2-01/02）

- **F-R2-01（低-中）已闭**：删除未映射诊断码的「同码即 PASS」；未映射阶段族的码即使码文本相同也一律记具名缺口（不产生未核验 PASS），规范 §3 记载「诊断 PASS 需完整声明身份（阶段+码+消息）；阶段映射扩展归生产侧 owner」。控制表新增 unmapped 同码→缺口一臂（`judge_refusal_row` 返回 `phase=parse`、`gap=source.argument`），并保留 mapped 匹配→PASS、mapped 匹配+选项→named_gap、mapped 矛盾+选项→FAIL、success+选项→更早编译器缺口四臂。
- **F-R2-02（低）已闭**：mapped-Stage 选项分支现由 `type.argument` + `foreign` 选项臂真实覆盖；success 分支注释改为「编译器拒绝是更早、更具体的生产边界，选项面不单独记录（该行无论如何不能 PASS）」；测试与实现注释一致。规范 §3 同时修正「出生边界」笔误为「生产边界」。
- **F-R2-03（info）交接 merge**：计时敏感门在并发负载下的抖动（a2r IPC 隔离 5/5 通过；`gen1_corpus_sweep` 8.86 s 本轮 < 10 s 门），由 merge 在 `KNOWN-DEBT-AND-RISKS.md` 记录观察（owner=固定组/测试 owner），不扩 1141 scope。
- **目录修正**：§9 的 goal/review 收据从 §10 之后移回 §9 时间序内；两连败诊断检查点紧接 r3 复评收据之后。
- **验证（修复提交 `5e9554295`）**：模块 `cargo test -p auto-lang-core --lib test_cases::ac_gen1` exit 0，23 passed / 1 ignored；CL 重放（prep2/同 suite）617/599/34/78/487/17/1/**0 adapter_error**，wall 149.42 s，与 r3 行级比较（忽略 `executable_blake3`）**0 处差异**，receipt `5716595e…`、rows `791ef2a2…`；固定组并集（prepared `ea76a2816d0ab76a`）`case-aac-gen1-language-parity` PASS（29）、`ace-aac-gen1` PASS（20/20，新准入用例 0.79 s、sweep 8.86 s）、`ace-adapters` 117/118，唯一红仍为 D-1109 基线，wall 49.56 s。
- **下一步**：回 review（第三次 final review；F-R2-01/02 关闭 + 影响面复验）。
- 2026-11-26 stage: goal | plan_id: PLAN-1141 | plan_revision: r3 | round: 5 | from: work | to: review | status: execution_done | outcome: pass | worktree: D:/autostack/.wt/lang-1141/auto-lang | commit: 5e9554295 | next: review
- 2026-11-26 · stage: review | review_scope: final | reviewer_identity: 独立复审子代理 reviewer（新上下文，未参与实现；限制：未重建 Gen1 制备，复用 gen1-prep2 并按 blake3 复核；模块测试/CL 重放/固定组并集均独立重跑；a2r IPC 计时用例本轮未重跑，沿用上轮隔离 5/5，因 r4 diff 不触 a2r/IPC）| plan_id: PLAN-1141 | plan_revision: r3 | outcome: pass | worktree_path: D:/autostack/.wt/lang-1141/auto-lang | branch: plan-1141-dev | reviewed_commit: 5e9554295 | base_commit: f20b108bf | previous_reviewed_commit: 8868f7227 | dependency_revisions: PLAN-1054 archived、PLAN-1140 archived、PLAN-1142/1143 drafting；prep2 tools.manifest blake3 65f385e7…、compile.manifest f2c5db88…、driver.manifest 3362855c… | spec_inputs: docs/specs/auto-test-case/aac-language-parity.md @ 5e9554295（SD-01；新增诊断 PASS 完整身份规则、生产边界笔误修正）；参考 docs/specs/auto-ac/aac-certification.md（normalize_pe_for_determinism）、KNOWN-DEBT D-1109-ABI-C-RUNTIME-PIN | acceptance_results: AC-01 pass（r3 T-01 完成谓词不变，台账可审计）/ AC-02 pass（0 adapter_error；选项面在 refusal 路径不可 PASS；617 行与冻结逐行一致）/ AC-03 pass（F-R1-01..05 保持关闭；F-R2-01/02 关闭且控制真实；规范 §3 与实现一致；仅 info 级 F-R3-01/02 记账项）/ AC-04 pending(merge) | findings: F-R1-01..05 保持 closed；F-R2-01 closed（同码 PASS 分支删除，unmapped 一律 gap_note；控制表 unmapped 同码→缺口；规范 §3 记载；独立重放 0 行变化）；F-R2-02 closed（mapped `type.argument`+`foreign`→named_gap 控制；5 臂控制表；success 注释与测试一致）；F-R2-03 handed to merge（计时门抖动记 KNOWN-DEBT，owner=固定组/测试 owner）；新增 F-R3-01（info：round-5 goal 收据仍在 §10 之后，合并时移回 §9——本次记录已移回）/ F-R3-02（info：两连败检查点内容充分，但其计划记账提交 bdba2b810（15:49:19）晚于修复提交 5e9554295（15:44:24）；检查点内容在修复实施前起草，计划簿记按规在 master 单独提交，无功能影响；已在本条记录时序）| pending_closeout_gates: AC-04 合并门；merge 记 F-R2-03 debt；合并时保留本复审行与 §9 结构 | evidence: 复审独立重跑模块 exit 0、23 passed/1 ignored（148 warnings，无 ac_gen1 告警；rustfmt clean）；CL 重放 exit 0、617/599/34/78/487/17/1、wall 140.62 s，行与 cl-final 仅 32 条 executable_blake3 不同；工作件 r4 收据 5716595E…/791EF2A2… 与声明一致；并集（复审机）wall 50.207 s、case 29/29、ace-aac-gen1 20/20（admission 0.977 s、sweep 9.101 s）、ace-adapters 117/118 仅 D-1109；prepared ea76a2816d0ab76a 匹配 | next: merge（AC-04；F-R2-03 记债；收据位置修正）
- 2026-11-26 stage: goal | plan_id: PLAN-1141 | plan_revision: r3 | round: 6 | from: review | to: merge | status: reviewed | outcome: pass | worktree: D:/autostack/.wt/lang-1141/auto-lang | commit: 5e9554295 | next: merge
- 2026-11-26 · stage: merge | plan_id: PLAN-1141 | plan_revision: r3 | outcome: pass | delivered: 交付提交 `a3fc7bcf5`（master，`--ff-only`；reviewed `5e9554295`）| rebase_mapping: `ff5a4c90e→60917d803`、`8868f7227→5b8039f0d`、`5e9554295→a3fc7bcf5`，`git range-diff f20b108bf..5e9554295 master..HEAD` 三对全 `=`（补丁等价）；master 自 base 前进 23 提交、与本分支 0 文件重叠 | spec_delta: `docs/specs/auto-test-case/aac-language-parity.md` 落主，SHA-256 `2A3D2055EED38DC0888E8C4F8FF7BE24B547C708450F43122EC7CBB197FDF6F7` = 受审内容；`python scripts/spec-lint.py` 4 个既有错误（`ace-migration`/`ase`/`design`/`history` 各缺 `project.md`）与 93 条既有警告，无本落主新增 | gate_on_rebased_base: master 改动触及 AAC 语法源（`experimental/ace/aac/syntax/syntax_grammar_data.at`）与 `ace-av/core`，故在 rebase 后的 `a3fc7bcf5` 重备 Gen1（`gen1-prep3`：tools.manifest blake3 `8892231e…`、compile.manifest `a178ccb7…`、driver.manifest `e51eb299…`）并重跑：CL 台账 617 行 / required 599 / 34 PASS / 78 FAIL / 487 named_gap / 17 skip / 1 no_pair / **0 adapter_error**，wall 124.06 s；与受审台账比较**非 evidence 字段 0 差异**，32 条 run 行仅工具/PE 身份变化（`compiler_source_blake3` 因 master 语法源改变、`bridge_blake3` 因 `ace-av/core` 改变；baseline-value 的 `abc_blake3` 不变），receipt SHA-256 `097b93f8…`、rows `d741b37c…`；固定组并集（prepared `78f065dbfea9bb55`）`case-aac-gen1-language-parity` PASS（29）、`ace-aac-gen1` PASS（20/20；admission 0.98 s、sweep 7.08 s）、`ace-adapters` 117/118，唯一红为既有 D-1109 基线，wall 47.9 s；首跑另见 a2r IPC 计时门抖动（F-R2-03），同 manifest 即时重放 117/118，已按 D-1141-01 记债 | debt: `KNOWN-DEBT-AND-RISKS.md` 提交 `f0f26c0cb`——D-1054 追加 1141 进展（0 adapter_error、599 分母、34/78/487 台账），新增 D-1141-01（计时敏感门抖动，owner=固定组/测试 owner，含关闭条件）| landing_checks: 主检出 `cargo check --offline -p auto-lang-core --lib` exit 0；本 workspace 无 `auto` 可执行目标（CLAUDE.md 的 `cargo build -p auto` 在当前检出无对应包），无 CLI 产物需刷新；spec-lint 已跑（见上）| cleanup: `wt-guard.ps1` clean → worktree `D:/autostack/.wt/lang-1141/auto-lang` 移除、分支 `plan-1141-dev` 删除（was `a3fc7bcf5`）、组目录 `D:/autostack/.wt/lang-1141` 删除；`plan-artifacts/plan-1141/` 折叠后整目录删除（32,927 文件 / 282.3 MiB；关键收据哈希已入本记录）；保留登记刷新（in-flight → deleted-at-merge）| batch_regression: 1141 非 10 倍数且无具名里程碑，批量全量门不触发（未跑 `cargo t all`）| archive: `docs/plans/archive/1141-aac-cl-corpus-oracles-and-replay.md`（本文件）| next: goal complete
- 2026-11-26 stage: goal | plan_id: PLAN-1141 | plan_revision: r3 | round: 7 | from: merge | to: complete | status: archived | outcome: pass | delivered: a3fc7bcf5 | next: goal complete

## 10. 待澄清事项

- 现行 unit/文本/对象结果通道无真实运行行：unit 入口在现行 AAC 前端即 `hir.unsupported`/`bind.unresolved`（如 `fn main() {}`、`print`），文本/对象程序结果无原生载荷。adapter 的 unit/结果判定由篡改负控覆盖，待 1142 落地相应生产后由真实行验收；在此之前按具名缺口记账，不充 PASS。
- 历史 551 逐行清单不可重建（T-01 证据限制）；1143 若需逐行来源绑定，以现行 599 required receipt 与 `1107ce03e` 的 Case 身份映射为受审分母。
- 1068 已认领的 T-11–T-17 与本清单 487 个具名缺口的逐项对应，由 1142 T-01 对账时按 gap_code/首个失败阶段核定，1141 不代其认领范围。r3（2026-11-26，回应复审 F-1141-R1-02）已把该延后写进 T-01 完成谓词：1141 交逐行 phase/code/gap_family/owner 台账，1142 T-01 以该台账对账 1068 已认领/在途条目；AC-01 不变。
- 1143 消费 1141 收据时，`evidence.executable_blake3` 只是单次重链工件身份，跨跑不稳定（复审 F-1141-R1-05 实测：同提交同 prep 重放，仅 32 条 run 行的该字段不同，其余字段与状态计数逐字节一致）。PE 确定性必须按 `normalize_pe_for_determinism` 判定，禁止把该字段当跨跑同一性。
- r4 复审 F-R2-03 待 merge 记入 `KNOWN-DEBT-AND-RISKS.md`：固定组的计时敏感门在并发构建负载下会抖动（a2r IPC `exactly one spawn: 0` 隔离 5/5 通过；`gen1_corpus_sweep` 并发 10.61 s vs 10 s 门），owner 为固定组/测试 owner，不属 1141 合同范围。
