---
plan_id: PLAN-1451
status: archived
completion_kind: delivered
feature_name: "M4 · 生成器版本核对、同版重锁与回退"
author: [Codex]
created_at: 2026-12-24
updated_at: 2026-12-24
plan_revision: 1
priority: P0
depends_on: [PLAN-1428, PLAN-1429, PLAN-1438, auto-parser/PLAN-027]
supersedes_spec_components: [docs/specs/auto-ac/aac-source-frontend.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac]
current_step: 6
total_steps: 6
---

# [PLAN-1451] M4 · 生成器版本核对、同版重锁与回退

## 0. 变更摘要

**P0 · 可在 Spark 独立开工。** 复核 1428 八配置锁与 1429 独立样本的生成器差额，以真实重建决定采用版本。与 [1449](../1449-m4-aace-gen1-build-modes.md)、[1450](../1450-m4-aace-checked-event-export.md) 并行，不等两案给新工具。

## 1. 目标

提供可从固定源码和文法独立再生、可拒绝混包、可恢复上次良品的生成包。让 [1452](../1452-m4-aace-generated-replay.md)、[1453](../1453-m4-aace-generated-incremental.md) 在同一版本复验，避免凭相同 GrammarId 或原样本通过推定等价。

## 2. 架构方案

分开保留旧锁复建、Parser-027 候选、最终采用三组记录。先在本案材料目录重复生成，再经语言仓独立预期装配与真实消费。选择有证据的一个版本，原子发布整组结果。旧包和拒绝样本供回退与负控。

## 3. 技术栈

Spark 原生 auto-parser CLI、五模块 Auto 输出、Rust 装配与消费驱动、AV。仅修改 auto-lang。用独立只读版本的 auto-parser 源码，构建目标及生成物隔离到本案目录。

## 4. 需求分析与背景调查

[Design 78 §2.3](../../design/78-v06-aace-and-product-architecture.md#m4-integration) · [M4 第六批](../../design/strategy/v06-m4-delivery-roadmap.md#remaining) · [规范总览](../../specs/overview.md) · [aac-source-frontend](../../specs/auto-ac/aac-source-frontend.md)

研发基面 `aace-dev@8472c2b47a`。见 [1432 报告 §6](../../reports/plan-1432.md#generator-audit)、[1429](../../reports/plan-1429.md)、[1438](../../reports/plan-1438.md) 与 [Parser-027](../../../../auto-parser/docs/plans/archived/027-aace-incremental-diagnostics-and-host-output.md)。`tests/aac-syntax/fixtures/aace-frontend/profiles.locked.json` 的 40 份文件与 `8125b5c` 所记摘要一致。`fixtures/aace-domain-rows/{conf-a,conf-b}` 来自 `2f7175c`，生成器源码有三处文件差异。`6ca4374` 与原锁模板相同但 core 有变。候选 `64219b2` 与 `main@c72274c` 仍须记录实际编译的提交和适配器。来源不可取得时报告缺件，不拿分支头顶替。

**并行边界。** 本案独占 `tests/aac-syntax/` 下上述两套夹具、`src/m4_profiles.rs`、`src/bin/prepare-m4-profile.rs`、生成包验证与必要的装配适配。只读 1449 的 Gen1 制备、清单与 Worker，1450 的事件段、外部命令和受检投影。不得更改公共编译入口、共享 Cargo 锁或外仓。与 1450 分开使用输出根和原始样本。候选生成器自身错误交 Parser 维护方在 Spark 独立立案。

## 5. 详细设计

1. 列出 `scalar`、`auto`、`auto-plain`、`aac`、`config-document`、`age-h0`、`age-component`、`age-package` 及有序 Overlay、角色映射和文法。核 `grammars/auto-source.at`、`grammars/overlays/` 及 1429 的原始映射生成方法。独立样本再核 `cus-a`、`cus-b`、`mini-age`、`ui-component`；逐包列入同版或具名历史对照。缺原始输入先从 1429 核出可复建配方，不能从待验结果推导预期。
2. 对照 `crates/auto-parser-dialect/src/aace_codegen.rs`、core、CLI、Cargo 依赖和文法内容，记录完整提交、二进制摘要、命令与输出。每种版本在两个新目录重复生成，逐字节核五文件，校验契约 v2、codec 6、页宽 256/32768 和 524288 B 上限。候选的每配置 +8002 B 仅作历史对照，不替代实际摘要。
3. 在 `src/m4_profiles.rs` 的 `M4_LOCKED_PROFILES`、`validate_profile_files`、`publish_assembled_profile` 与独立清单中核实身份。保留原始生成结果，不手改生成源码，不放宽摘要。`conf-a/conf-b` 以同一采用版本重新生成并取得独立可复核身份。角色、文法和配置差异保留，不要求不同语法输出相同。
4. V-01～05 均有实测才决定版本。原锁可满足必验项时允许保留八配置原锁并重锁独立样本。原锁阻断增量诊断等必验项时，须采用已修复且复验通过的组合，若候选仍失败则阻塞交付。只向新目录发布，禁止就地覆盖。保留上次完整包，恢复后重开再验。为下游提交 `docs/guides/m4-generator-relock.md`、独立重建方法、选择理由和回退说明，更新 Design 78 与 M4 路线的实际采用版本。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/aac-source-frontend.md` | 从八配置锁扩展到独立角色样本的生成器来源、同版准入、重开与回退 | 防止异版输出冒充同版 | AC-01、AC-02、AC-03 |

## 6. 测试设计

以下均待实施。只在 Spark Linux ARM64 验收。先用 `git diff --name-status <旧> <新> -- 'crates/*/src/**' Cargo.toml Cargo.lock` 递归核差额。取实际 Parser 源根为 `$AP`，输出目标为 `$P/parser-<提交>`。按该版 Cargo 清单构建 `cargo build --manifest-path "$AP/Cargo.toml" --offline --locked -p auto-parser-cli --features dialect --bin auto-parser --target-dir "$P/parser-<提交>"`。照 `crates/auto-parser-cli/tests/plan027_candidate_rebuild.rs::codegen_args` 用实际 profile、映射和 Overlay 执行 `auto-parser codegen --grammar <文法> --profile <档> --target aace-frontend --json -o <新目录>`。对照旧版 CLI 实际支持参数，逐轮保存命令。

| 用例 | 核验方法 | 验收 |
|---|---|---|
| V-01 | 原锁复建 8 × 5 文件，与仓内锁和原始文件分别核对。候选独立生成两次，核每份内容、版本差额与角色身份；修改一个输入，旧锁拒收 | AC-01 |
| V-02 | 同版重建两个 Config 映射，用 `tests/m4/domain_rows.rs::config_readback` 与原角色预期核 A → B → A、十列 AST、五列角色、错误位置及真实消费。故意换一个旧模块、交换映射、伪造相同 GrammarId，逐项拒绝 | AC-01、AC-02 |
| V-03 | 经 `prepare-m4-profile <配置> <新绝对目录> --bundle <绝对源目录>` 发布，独立进程重开并运行。缺件、截断、页宽或摘要错误、重复目标、写入中断不得暴露半包，旧件可恢复，无内置夹具回退 | AC-02 |
| V-04 | 原锁与候选同源核增量词法诊断的保留、删除、新增及偏移，越界编辑拒绝，宿主输出与冷解析对照。单独核 1436 参考差异与实际生成差异。完整连续编辑交 1453 | AC-03 |
| V-05 | 最终版本重验 1428 跨文件 1 → 9 → 拒绝 → 1、真实格式串捕获、1431/1440 诊断、1438 外包、1442 SDK 和 1444 缓存。换回旧整包重开，确认旧结果身份，再采用新版。若 1450 已合入，复验独立调用与错包拒绝 | AC-02、AC-03 |

本树执行 `cargo build --offline --locked -p ace-aac-syntax-conformance --features m4-generated-driver --bin prepare-m4-profile`。按 [1406](../../reports/plan-1406.md) 或已交的 1449 单独制备 `AAC1053_GEN1_DIR`。work 和 review 跑上述反例及 `cargo t ace-aac ace-aac-frontend ace-aac-incremental`，按 1440、1442、1444 的报告显式执行相应示例测试和外部调用，固定组不能代替。候选专测参考 `cargo test --release --offline --locked -p auto-parser-dialect --test plan027_aace_incremental`，在隔离的只读源码组合显式指定外置 target 与适配器。merge 核冻结并集、实际消费者和回退。

## 7. 验收标准

- AC-01 · work · V-01、02 可独立复建八配置与角色样本，来源有文件级证据。未重建的 Config 不得交付。
- AC-02 · work · V-02、03、05 各替换均在真实采用前拒绝，发布失败保旧，整组回退与再次采用均有读回。
- AC-03 · work · V-04、05 有逐案结论和版本选择依据。交 1452、1453 可在独立树复建的输入，首败与未验明确。
- AC-04 · review · 从独立目录重建一对 Config 和一个八配置包，变异一份身份或模块，检查失败、恢复和 SD-01。
- AC-05 · merge · 冻结并集、下游差额、重建与回退指南可追溯，最终合入点可由新树复建。

## 8. 执行步骤

Spark 主检出 `master` 仅维护计划与路线。满足 §4 后从已核对的 `aace-dev` 显式建立 `plan-1451-dev`，专树 `~/.codex/worktrees/lang-1451/auto-lang`。登记 `P=~/autostack/plan-artifacts/plan-1451`，本案材料和外置缓存只写该目录，仓间依赖用真实同级检出，不建链接。每步按任务号登记进度，§9 留实际提交、命令、首败、复验、执行与排除数、耗时和未验项。

- [x] T-01 · work · 接 §4，核 Parser 版本、CLI、文法、配置锁和 1429 映射来源，冻结独立预期。V-01、02，AC-01。
- [x] T-02 · work · 接 T-01，复建两版八配置与角色包，核真实诊断、编辑范围与输出，确定候选。V-01、02、04，AC-01、03。
- [x] T-03 · work · 接 T-02，在 `m4_profiles.rs`、锁和夹具接入选定版本，验证外部发布、负控和恢复。V-01～03，AC-01、02。
- [x] T-04 · work · 接 T-03，按 §6 核完整消费者与回退，补复建指南和差异清单。V-04、05，AC-02、03。
- [x] T-05 · review · 接 T-04，独立重建与变异，核实际读取者和 SD-01。AC-04。
- [x] T-06 · merge · 接 T-05 通过，核冻结并集与批次，合回 `aace-dev`，沉淀 SD-01、报告、路线和采用提交，归档并守卫清理。AC-05。

## 9. 复审记录

2026-12-24 · stage: new · PLAN-1451 r1 · outcome: pass · next: work / T-01。用户已同意 `master@a4c1d323e5` 的 M4 路线 r13 §1.1 五案范围，Spark 取号提交 `f55652e7c8`。本次为立案核对，未实施、未运行 §6。


2026-12-24 · stage: work · PLAN-1451 r1 · outcome: execution_done（T-01～T-04 完成，待 T-05 独立复审）· worktree `~/.codex/worktrees/lang-1451/auto-lang`（`plan-1451-dev`，基面 `aace-dev@8472c2b47a`，提交 `7f1e5428d1b5bf0754d6180009c906b70331504e`）· 材料 `~/autostack/plan-artifacts/plan-1451/`。

- **T-01 版本与来源固定**　导出只读源码并向同级放真实 `auto-lang@e20293713` 检出，逐版离线构建 `auto-parser-cli --features dialect --bin auto-parser`。`--locked` 四版均首败（`Cargo.lock` 缺 `ace-native -> "rustix"` 一行）；记录 `logs/Cargo.lock.<short>.diff`（恰 `+ "rustix",`）后以 `--offline` 构建并还原源码锁。二进制 SHA-256：`8125b5c` `7c164b6d9d7d1aca…`、`2f7175c` `79841b308b1a81d2…`、`dfbe052` `b162f41e7472ac2e…`、`64219b2` `823c1b7beeb9a3ae…`、`c72274c` `ae8c1d645263e207…`。逐对 `git diff --name-status <旧> <新> -- 'crates/*/src/**' Cargo.toml Cargo.lock`：`8125b5c→6ca4374` core 5 文件变、生成器对象同 `4cc6b0b8…`；`8125b5c→c72274c` 生成器 `4cc6b0b8…→2888a2ab5207…`（`v2-fstr-capture-t04b→v3-inc-diags-host-output`）；`64219b2→c72274c` 范围 0 文件且生成器同对象。文法 `grammars/auto-source.at` SHA-256 `f5d5b424d6fb9820…a988`（五版一致）。
- **T-02 重建与选型**　每版两新目录生成八配置并逐字节比较（全 deterministic）、`--check`、单字节与 CRLF 篡改/恢复。`8125b5c` 复建 40/40 与仓内锁及原夹具逐字节一致（scalar 290,027 B 等）；`64219b2` 与 `c72274c` 八配置输出逐字节相同，均相对原锁每配置 `rt`/`kinds`/`parser` 仅横幅 `source_hash` 一行、`lexer` +43/−1、`ast` +151/−14，总字节各 +8,002（scalar 298,029；age-package 648,664 等，详表见 `docs/guides/m4-generator-relock.md`）。六角色样本用 1429 §4 输入重建：`2f7175c` 复建无 `format_mode` 且 `--check` 不拒 CRLF，不能复现原夹具（报告所述生成器不成立）；`dfbe052`/`288c0bc`（同生成器对象 `f5957ac2…`，`v2-fstr-capture`）与仓内六样本 30/30 逐字节一致，确认原来源；`c72274c`（与 `64219b2` 相同）六样本独立重生成并 `--check` 通过。**V-01/02**：八配置与角色身份以文件级摘要/横幅证据固定；同 GrammarId 的 `conf-a`/`conf-b` 交换映射、换入他包模块与伪造身份均由新锁在编译前具名拒绝（`m4::generator_relock::v02_…`）。**V-04**：导出旧树 `old-probe-lang` 实跑旧锁：新增词法错误编辑 `aace_incremental_report` 返回 `MATCH 0`（不比较词法诊断），头字段 `2147483648` 触发 AV `trap:Overflow`；候选在保留前缀、删除、新增、后缀平移四类编辑上 `MATCH 1` 且 `aace_incremental_diag_report` FRESH/INC 逐行一致，三种越界头 `BAD_BOUNDS`，`aace_host_semantic_dump` `same=111/layout=0,0,0`，坏页/预填发布 `-1` 且无半包。1436 参考提交 `d51298ef6`/`8b607017a` 不在 `aace-dev`（`git merge-base --is-ancestor` 均否），其 3 文件 +994/−67 改动与候选生成差额独立记录，不混为实际生成差异。**选型**：原锁阻断必验增量诊断与越界拒绝，采用已修复且复验的 `auto-parser main@c72274ca65aeb6cad5f6ffbe3a600597f8321b4b`（含候选 `64219b2`）；历史夹具仅作对照。
- **T-03 接入与发布/负控**　候选 40 文件替换 `tests/aac-syntax/fixtures/aace-frontend/`，同步重锁 `profiles.locked.json`、`scalar/manifest.json`、`m4_profiles.rs`（`AUTO_PARSER_COMMIT=c72274ca…`；GrammarId/domain_hash 不变、source_hash 与字节/SHA 更新）；六角色样本替换 `fixtures/aace-domain-rows/` 并更新 `domain_rows.rs` 锁与摘要（GrammarId/domain_hash 不变）。`prepare-m4-profile` 八配置外部 `--bundle` 装配落盘 9 文件/配置；`m4::generated_profiles` 外部重开 11/11 PASS（`M4_EXTERNAL_ASSEMBLED_ROOT`/`M4_EXTERNAL_BUNDLE_ROOT`，8 reopen + auto-plain 区分 + v02/v03）。负控：旧锁整包在新锁下 `SHA-256 drift` 拒绝（scalar rt expected 4d88ea95… got 376578dc…）；向既有目录发布 `output directory already exists` 且旧包 10 文件摘要不变；单字节篡改发布失败不建目录，恢复原字节后新目录发布成功（`source=external`）。旧树 `v01_external_reopen_scalar` 重开通过，确认旧包身份可回退，不冒充新锁。
- **T-04 消费者与交付**　新增 `tests/aac-syntax/tests/m4/generator_relock.rs`（`mod.rs` 登记）V-02 与 V-04 永久断言；提交 `7f1e5428d1`。提交后固定组（`ace-aac ace-aac-frontend ace-aac-incremental`，`AAC1053_GEN1_DIR=$P/gen1/run1`，prep 5.397s，driver 47.505s，`gate_passed=true`，`source_state==prepared_source_state==6d879c94…`）：`ace-aac 28/28`、`ace-aac-frontend 133/3 排除/0 未运行`（最高单测 9.764s 既有 `editor_diagnostics::v03…`；新增两例 0.021s、0.030s）、`ace-aac-incremental 37/37`。显式消费者：`m4-project-check` 15/15（13.22s，`--test-threads=4`）且外部独立进程请求返回 `ok diagnostics`（`util.at 28..34 bind.unresolved`，总 4143 ms）；`m5-frontend-sdk` 10/10（8.31s），`--profile test` 打包工具 18,955,064 B，空白消费副本 `verify.sh` 20/20 PASS（每 case 0.018–5.783s，全部 ≤10s，含回退 A 与坏输入诊断保持）；`m5-frontend-cache` prepare auto/auto-plain（身份 `3ee3c586…`/`d433f370…`）后 15/15（5.72s）；`ace-aac-incremental` 已含 1444 store 11/11。规范增量 SD-01 已写 `docs/specs/auto-ac/aac-source-frontend.md` PLAN-1451 节，指南 `docs/guides/m4-generator-relock.md` 已交；`m5-sdk-consumer/README.md` 当前生成器更新为 `c72274c`。**未验/限制**：Windows/Aunix、真实 UI/LSP 宿主、1450 未合入事件外部调用、1453 连续编辑、1454 联合冻结；消费模板源码与 `Cargo.lock` 未改（仅 `m5-sdk-consumer/README.md` 当前生成器说明更新）；工作分支未合入前不得视为交付。


2026-12-24 · stage: review · PLAN-1451 r1 · scope: final · outcome: **pass** · reviewed_commit: `7f1e5428d1b5bf0754d6180009c906b70331504e`（文档修复 `4a23d4cfca`、复审文档 `9ed84a22fc` 为 docs-only 后继）· worktree `plan-1451-dev`，基面 `aace-dev@8472c2b47a` · reviewer: 独立只读复审子代理（独立上下文，未参与实现；材料 `review/`）· [formal review](../../reviews/plan-1451.md)。
- **独立复现**　八配置和六角色样本独立重建两次，40/40 与 30/30 逐字节一致；历史 `8125b5c` 40/40、`dfbe052` 30/30、`2f7175c` 不能复现 conf-a 且 CRLF 不拒绝、`64219b2==c72274c` 均复核；独立发布八配置到新目录并外部重开 25 用例通过（5.03s）；变异模块 `SHA-256 drift` 拒绝且无目录/既有包不变；旧锁整包被新锁拒收；旧树物质探针重跑 `MATCH 0`/`trap:Overflow`；新 `generator_relock` 2/2（0.05s）；1436 两提交非 `aace-dev` 祖先。
- **发现**　Round 1 `needs_fix`：F-01 SD-01 对 GrammarId/`validate_custom_bundle`/历史样本计数失实；F-02 指南两处摘要前缀与输入保留位置不准。有界 docs-only 修复 `4a23d4cfca` 后聚焦复审 **pass**，0 阻塞发现；残余 R-01～R-06 见正式复审（R-04 措辞已在本节修正）。实现与生成物未改。
- **待 T-06**　冻结并集/基线差额、合入 `aace-dev`、Design 78 与 M4 路线采用版本、master 报告/归档、清理与 `.retention`、批量到期核查（1451 非 10 倍数）。


2026-12-24 · stage: merge · PLAN-1451 r1 · outcome: **pass** · delivery `aace-dev@9ed84a22fc`（严格 fast-forward 自 `8472c2b47a`；实现 `7f1e5428d1`、docs 修复 `4a23d4cfca`、复审文档 `9ed84a22fc`）· `Cargo.lock`/`Cargo.toml`/`grammars/**` 零改动 · 82 文件（实现 81 文件 + 复审文档）。
- **landed/canonical_verified**　`aace-dev` 实测 HEAD `9ed84a22fc355fb5a9fccc99c99e7677c283074b`；入库 `docs/specs/auto-ac/aac-source-frontend.md` PLAN-1451 节 SHA-256 `0551a12ba3acdef6…`、`docs/guides/m4-generator-relock.md` `f044f2bddcecb328…`、`docs/reviews/plan-1451.md` `b51bfb064323adeb…`；锁/夹具/测试常量与独立复审逐字节一致。沿用冻结提交 `7f1e5428d1` 的固定组并集 `group2`（`gate_passed=true`、`source_state==prepared_source_state==6d879c94…`、`28+133+37`、`0` 失败、`3` 既有 ignored 排除、driver `47.505s`）与显式消费者证据；docs-only 后继不改代码/依赖/输入，复用有效。
- **归档与状态**　[报告](../../reports/plan-1451.md)、[独立复审](../../reviews/plan-1451.md) 发布；本计划移至 `docs/plans/archive/1451-m4-aace-generator-relock.md` 并设 `status: archived`/`completion_kind: delivered`；master [Design 78](../../design/78-v06-aace-and-product-architecture.md#m4-integration) 与 [M4 路线](../../design/strategy/v06-m4-delivery-roadmap.md#remaining) 已更新采用 `auto-parser@c72274ca65aeb6cad5f6ffbe3a600597f8321b4b`、1451 已归档状态与 1452/1453 可开工。
- **批量到期**　1451 非 10 倍数且 M4 未签收，无 `cargo t all` 到期；1450 十倍号由 1450 处理。
- **cleaned / cleanup verified**　worktree `~/.codex/worktrees/lang-1451/auto-lang`（31,598 文件 / 10,375,572,412 B / 0 符号链接，HEAD `9ed84a22fc`、tracked clean）已确认与 `aace-dev@9ed84a22fc` 同提交并移除（0.923s）；分支 `plan-1451-dev`（`git merge-base --is-ancestor plan-1451-dev aace-dev` 通过后删除）与空组目录已移除；材料 `~/autostack/plan-artifacts/plan-1451/`（224,029 文件 / 34,113,375,789 B / 0 符号链接，含独立重建、旧树探针、Gen1 前置与复审材料）已删除（3.598s），摘要折叠于本计划 §9、[复审](../../reviews/plan-1451.md) 与 [报告](../../reports/plan-1451.md)；`.retention/policy.json` 登记 `status: deleted`、`landed_commit 9ed84a22fc`、`archived_commit 950212a8a5` 与 plan/review/report SHA-256；无具名 hold。

## 10. 待澄清事项

版本选型由本案负责人在 T-02 按 V-01、02、04 提出，T-04 用全套证据确认。缺失输入或必验项失败时标明具体提交和失败点，修复重放前维持原良品，不能仅按较新版本直接替换。
