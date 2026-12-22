---
plan_id: PLAN-1427
status: archived
feature_name: "M4 · 可复建的多配置生成前端"
author: [Codex]
created_at: 2026-12-22
updated_at: 2026-12-22
plan_revision: 1
supersedes_spec_components: [docs/specs/auto-ac/aac-source-frontend.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac]
current_step: 6
total_steps: 6
---

# [PLAN-1427] M4 · 可复建的多配置生成前端

## 0. 变更摘要

[第二批路线](../../design/strategy/v06-m4-delivery-roadmap.md#spark-second) · [Design 78 §2.1](../../design/78-v06-aace-and-product-architecture.md#m4-generated-consumers) · [Parser-021](../../../auto-parser/docs/plans/021-aace-frontend-integration-and-m4-m5-parity.md)

让同一个 AACE 入口按指定配置装配五个原样生成模块，第一轮就能识别误用 scalar、混装或静默回退。

## 1. 目标

交给 1428、1429、1431 可独立使用的装配入口，包含正常与恢复语法结果。此处只验语法和模块身份，目录、角色消费、事件执行和 SDK 留给对应计划。

## 2. 架构方案

以 `tests/aac-syntax/src/bin/prepare-m4-generated.rs::generated_closure_files`、`tests/aac-syntax/aace_generated_frontend.at` 和 `aac/semantics/{semantic_frontend,semantic_tree}.at` 为入口。将选择和校验放在装配端，Auto 模块消费静态生成的词法、规则、字段和诊断。保留显式手写对照及 1423 原命令。

## 3. 技术栈

Spark Linux ARM64，Auto 实现与 Rust 验证宿主。在已核对的 `aace-dev` 提交分出 `plan-1427-dev`，实施树 `~/.codex/worktrees/lang-1427/auto-lang`。同组依赖用只读真实检出，不建链接。按[执行指南](../../guides/m35-spark-execution.md)登记 `P=~/autostack/plan-artifacts/plan-1427`。计划簿记留 Spark `master`。

## 4. 需求分析与背景调查

[仓库总览](../../specs/overview.md) · [目标规范](../../specs/auto-ac/aac-source-frontend.md) · [分支与交接](../../design/78-v06-aace-and-product-architecture.md#aace-dev)

调查基面为 `aace-dev@5fd9e92e2`、`auto-parser@2f7175c`，文档基面为 `master@7d40ea303`。以下源码位置按研发线读取。仅授权起草，实施时核实际提交、依赖和上游差额，不改生产默认或 M3/M3.5 候选。

[1423](../../reports/plan-1423.md) 固定 `tests/aac-syntax/fixtures/aace-frontend/scalar/manifest.json` 和五处 `include_str!`。生成适配器只收 `mode=0`，只转回 AST 和诊断。`grammars/overlays/auto-age.at` 与 `auto-ui-component.at` 只声明标记，真实节点来自 `grammars/auto-source.at` 的 profile。单看 Overlay 文件名无法证明解析了组件。

**依赖与写入边界**　1426 在途时可从 1425 冻结点做独立装配，避免写 1426 的增量和缓存文件。合入前对齐 1426 的生成身份并重放交集，先交可验证的模块清单和调用约定。无需等待 Parser-021 T-04 的最终结论。

## 5. 详细设计

1. 保留 `scalar`。冻结 `auto` + `auto-file-mode`、`aac`、`config-document` + `auto-config`、`age-h0` + `auto-age`、`age-component` + `auto-ui-component`、`age-package` + `auto-ui-component` 的逐项装配表。各自用该 profile 真实可识别且能区分错误选路的输入。普通 Auto 也验不带 Overlay 的对照。不能编译的必需组合交生成器负责人修复。
2. 以调用方锁定的生成器提交、语法源、profile、有序 Overlay、角色映射、GrammarId、contract、codec、页宽及五文件清单为预期。校验实际装入的模块字节和名称。缺件、错代、重复或相互替换时在编译前拒绝。五模块走真实包导入，禁止展平、拼装 Rust AST、手调生成文件或加载手写语法表。
3. 交付可重放的装配命令、编译闭包及 Auto 端可读的实际身份。区分严格检查与容错语法观察，两者使用同一解析结果。让下游能取到 CST、10 列 AST、原始诊断、角色提取入口和来源。为 1429 提供规则与种类查询，覆盖 `domains.at` 对 `n_rules/rule_kind/rule_name` 的使用，避免下游为通过测试另造语法表。对无效模式保留 `-10`。1428 负责接非零插值模式，1429 负责具体角色。

合入后在[第二批路线](../../design/strategy/v06-m4-delivery-roadmap.md#spark-second)回填研发线提交、交件与未验范围。生产采用另记。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/aac-source-frontend.md` | 仅 scalar 固定装配 → 研发线按配置验证并装配生成模块，区分检查与容错语法观察 | 防止配置漂移及错误回退 | AC-01、AC-02 |

## 6. 测试设计

以下均待执行。新增 `tests/aac-syntax/tests/m4/generated_profiles.rs`，在同目录 `mod.rs` 串行登记。work 先跑具名反例与受影响完整组，review 独立复查，merge 在冻结提交复核并集。起始组为 `cargo t ace-aac ace-aac-frontend ace-aac-incremental ace-syntax ace-spark-av`。按实际触面补组，核新用例确实执行，记录首次失败、发现、执行、排除、未运行、耗时与版本。

在语言专树设 `P` 为本案材料目录。用 `RUSTC_WRAPPER="" CARGO_TARGET_DIR="$P/parser-target" cargo run --manifest-path ../auto-parser/Cargo.toml --offline -j 4 -p auto-parser-cli -- codegen --target aace-frontend --grammar grammars/auto-source.at --profile auto --overlay grammars/overlays/auto-file-mode.at -o "$P/auto"`，同参追加 `--check`。按表替换 profile 和 Overlay。复跑 `cargo run --offline -p ace-aac-syntax-conformance --features m4-generated-driver --bin prepare-m4-generated -- "$P/scalar"`。T-02 记录逐配置新增入口实参。

| 检查 | 输入与动作 | 可独立核验的结果 |
|---|---|---|
| V-01 | 各组合两次生成、独立装配并实跑，加入 `#![script]`、配置键值、`node` 与组件 handler 等区分样本 | 五文件逐字一致，记录实际模块及 AV 验证结果，单函数不超过 16 MiB。与适用参考逐项核对原文、树、诊断和位置。原 scalar ABC 仍执行为 14 |
| V-02 | 同源切换 profile，再切回。换掉一个 lexer、删必需导入、改角色摘要、用错包和自带清单整体替换 | 错包对独立预期校验失败，删导入的独立编译负控在绑定处失败。无手写回退。切回正确组合可复建 |
| V-03 | 同一可恢复的缺右括号输入跑容错与严格路径，再修复 | 容错结果保留错误节点和原位置，严格检查拒绝且无 Checked HIR。修复后的结果与从零构建逐项一致 |

## 7. 验收标准

- AC-01 · work · 全部必需配置真实装配，保留 scalar 基线。独立错误包、删导入和错误身份均可识别。见 V-01、V-02。
- AC-02 · work · 两类语法结果明确分开，同源修复可复建，交付下游可调用的接口及精确版本。见 V-02、V-03。
- AC-03 · review · 核真实调用链、变异确实生效、独立预期、无隐藏回退、无遗漏、格式与新增告警，复核 SD-01。
- AC-04 · merge · 冻结并集与交接可追溯，登记 [M4-W、M4-A](../../design/strategy/v06-m4-m13-platforms.md#m4) 受影响项，归档并按守卫规则清理。

## 8. 执行步骤

按 §2 写入范围与 §6 入口执行，每步记录命令、提交与可区分的结果。

- [x] T-01 · work · 核对 1423 清单、1426 写入范围及 profile 区分样本，记录生成前后两端身份。V-01，AC-01。
- [x] T-02 · work · 接 T-01，改造 §2 装配端，提交多配置加载和独立错误包负控，公布可供并行消费的接口。V-01、V-02，AC-01。
- [x] T-03 · work · 接 T-02，接语法观察和严格入口，证明无手写模块及无回退，复放 scalar 原命令。V-02、V-03，AC-02。
- [x] T-04 · work · 接 T-03，对齐 1426 已提交身份，重放逐配置矩阵和 §6 固定组，交给 1428、1429、1431。V-01～03，AC-01、AC-02。
- [x] T-05 · review · 接 T-04，独立在同树复核 §6 的真实路径与失败出口，记录结论。AC-03。
- [x] T-06 · merge · 接 T-05 通过，复验并合回 `aace-dev`，沉淀 SD-01、报告、路线和归档，核清理结果。AC-04。

## 9. 复审记录

2026-12-22 · stage: new · PLAN-1427 r1 · outcome: pass · next: work（确认并具备 §4 对应输入后）。草案 0/6，未实施、未运行验收。

2026-12-22 · stage: work · PLAN-1427 r1 · outcome: execution_done · branch: `plan-1427-dev`（专树 `~/.codex/worktrees/lang-1427/auto-lang`，基面 `aace-dev@4f01269d7`，含 PLAN-1426 合流；只读依赖 `auto-parser@2f7175c`，同组 `~/.codex/worktrees/lang-1427/auto-parser` 真检出，无链接；`Cargo.lock` 零改动；材料 `~/autostack/plan-artifacts/plan-1427/`）· commits: `660149729`（冻结 7 配置+对照五模块生成包与 `profiles.locked.json`，`auto-parser@2f7175c` `grammars/auto-source.at` sha256 `f5d5b424…a988`）、`b3515cf3e`（`m4_profiles.rs` 装配预校验与可读身份、`prepare-m4-profile`、`aace_generated_frontend.at` 严格/容错共用解析核心与身份/规则查询/角色提取、`m4::generated_profiles` 12 例）、`4fb52fdea`（`v01_scalar_comparator_three_way_parity` 三路比较器）、`b7742503d`（SD-01 `docs/specs/auto-ac/aac-source-frontend.md` 增量，sha256 `254cc8e7…`）。
- **T-01**：核 1423 `scalar` 五文件与 `auto-parser@2f7175c` 重生成逐字节一致（`aace_frontend_rt.at` 22191B `67747961…fe03`、`aace_gen_kinds.at` 42679B `f04f13c7…ac6e`、`aace_gen_lexer.at` 77712B `d0215bd7…93e3`、`aace_gen_parser.at` 86400B `a448eae4…855b`、`aace_gen_ast.at` 29384B `9f896cff…904d`）；六必需配置+普通 Auto 对照（`auto-plain`）生成两次逐字一致且 `--check` rc=0：`auto`（`auto+auto-file-mode`，GrammarId `f4c22ff5…`，domain `bcaa8104…`）、`aac`（`63e783c0…`，`e66c6a1e…`）、`config-document`（`130f7519…`，`a9e57b94…`）、`age-h0`（`15b9c30e…`，`819c511e…`）、`age-component`（`e7c37b71…`，`cbf77b6d…`）、`age-package`（`1a2e1a2b…`，`93fa8287…`）、`auto-plain`（`edab9c30…`，`bcaa8104…`）；生成器 `auto-parser 0.1.0`、contract 2、codec 6。`profiles.locked.json` sha256 `37e18952…`。
- **T-02**：`tests/aac-syntax/src/m4_profiles.rs::validate_profile_files` 以独立锁定预期校验实际五模块（banner 的 generator/contract/codec/grammar/grammar_id/overlays/domain_hash/source_hash、逐文件 bytes+sha256、kinds 计数与 grammar_name/domain_map_hash、仓库 grammar 摘要），编译前拒绝缺件/多余/重复/单字节漂移/错 profile/错包整包替换/模块互换（self-declared file 检查）/自带清单替换；`assemble_profile_files` 仅用校验后字节+装配写入的 `profile_identity.at`，零展平、零手改生成物、零手写语法表；`prepare-m4-profile <config> <out>` 8 配置全 rc=0（manifest 落盘）。
- **T-03**：`aace_generated_frontend.at` 新增 `frontend_parse_core` 共用解析；严格 `frontend_parse_semantic_source` 保持 `-10/-9/-3/-4/-7/-8`（模式/契约/布局/UTF-8/错误拒绝且 rows 空），容错 `frontend_observe_semantic_source` 同源保留错误节点与位置并输出 CST/10 列 AST/诊断/捕获/来源；CST/AST/诊断渲染与 5 列角色提取、`frontend_n_rules/rule_kind/rule_name/...` 查询；实际身份可读；`v03_strict_and_tolerant_separation_and_repair` 与 `v03_invalid_mode_keeps_minus_10_and_observation_rejects_nonempty_buffers` 通过。`prepare-m4-generated` scalar 原命令复放 rc=0：`module_count=35 abc_bytes=280 abc_blake3=110ecfaf…6ebb exec_result=14 bad=ERROR source.syntax 0 0..32`。
- **T-04**：对齐 1426 已提交身份（`profile_identity` 暴露 profile/overlays/generator/modules_digest/source_hash/domain_map_hash，对应 `store.at::frontend_identity_key`/`overlay_order_digest` 字段）；`m4::generated_profiles::*` 12 例逐配置真实装配并与独立 Rust 参考 CST/10 列 AST/诊断/位置 0-Diff（各自 `<= 7.636s`）；固定组 `ace-aac ace-aac-frontend ace-aac-incremental ace-syntax ace-spark-av`（`1427-r07-groups`：prep `4.735s`，driver `72.748s`，`source_state == prepared_source_state == 1a9c9def…`）5/5 组 PASS：28+49+24+180+4=285/285 用例。首败与修复：`v03_cross_page_boundaries_and_bad_layout_utf8` 因适配器漏 `paged_utf8_valid` 使 `BAD_UTF8=-7` → 修复后 `-4`；`v02` 单测 9.571s 超慢拆为 6.976s+1.118s；`v01` 8 配置单测 21.58s 拆为 8 个 profile 单测（最长 `aac` 4.939s/union 7.636s 内）。最终冻结 `4f6335ee8`（`1427-r08-groups`：`source_state == prepared_source_state == d6b61383…ec1b`，prep `4.709s`，driver `72.994s`）5/5 组 PASS（`ace-aac` 28、`ace-aac-frontend` 49、`ace-aac-incremental` 24、`ace-syntax` 180、`ace-spark-av` 4，共 285/285），新增 `m4::generated_profiles::*` 14 例（`0.125s`–`8.042s`，全部 `<= 10s`），`ace-aac-frontend` 最长 8.323s。未验：Windows/Aunix（`M4-W`/`M4-A`）、真实 GUI 宿主。

2026-12-22 · stage: review · PLAN-1427 r1 · review_scope: final · outcome: **`pass`** · 独立只读子代理 `agent_fac34ffe-48d6-4125-8690-e1f9340b6be3` 核实 `plan-1427-dev@434d6f74e`（基面 `aace-dev@4f01269d7`）独立锁定表与 8 配置 fixture 逐文件哈希一致、`validate_profile_files` 编译前拒绝路径、共用解析核心的严格/容错分叉、规则查询覆盖 `domains.at`、14 个新增用例计时（`0.162s`–`8.066s`）、`1427-r09-groups` 5/5 组 285/285 PASS、scalar 复放、SD-01 及 `rustfmt`/`git diff --check` 均通过；记 5 项非阻塞注记（区分样本部分共用、banner 分支仅经 SHA 漂移路径、spec 接口/计数已校正、1426 对齐为字段级、`profiles.locked.json` 为溯源副本）。详见[正式复审](../../reviews/plan-1427.md)。

2026-12-22 · stage: merge · PLAN-1427 r1 · outcome: **`pass`**（6/6，已归档）· checkpoints: `prepared` → `landed`（`auto-lang/aace-dev` fast-forward `4f01269d71ccc4ebff6833fda3e71d24f70f87ec` → `434d6f74e7b082cc724462ebe68207a46a87e353`；`master` 仅簿记，M3/M3.5/`Cargo.lock` 零改动）→ `canonical_verified`（SD-01 `aac-source-frontend.md` SHA-256 `af77d326…10d5`、`m4_profiles.rs` `6ce6c711…0576`、`aace_generated_frontend.at` `117ad902…dfe`、`generated_profiles.rs` `05df9b98…9252`、`profiles.locked.json` `37e18952…b808`）→ `archived`（迁入 `docs/plans/archive/`，更新[报告](../../reports/plan-1427.md)、[复审](../../reviews/plan-1427.md)与[路线](../../design/strategy/v06-m4-delivery-roadmap.md#spark-second)）→ `cleaned`（守卫 0 项，移除专树 `~/.codex/worktrees/lang-1427/`、分支 `plan-1427-dev` 与 `~/autostack/plan-artifacts/plan-1427/`）。冻结并集 `1427-r09-groups`（`434d6f74e`, `source_state == prepared_source_state == 56596bfc…2648`, prep `6.952s`, driver `73.176s`）：5/5 组 285/285 PASS（`ace-aac` 28、`ace-aac-frontend` 49、`ace-aac-incremental` 24、`ace-syntax` 180、`ace-spark-av` 4）；14 个新增 `m4::generated_profiles::*` `0.162s`–`8.066s`。未验项：Windows/Aunix（`M4-W`/`M4-A`）、真实 GUI/AGE/UI/LSP 宿主与下游消费者。

## 10. 待澄清事项

若某 profile 的实际表或包超出 AV 限额，语言负责人提供最小输入和实际失败阶段，Parser-021 负责人处理生成问题。该组合通过复验前保持未交，不放宽验证器。
