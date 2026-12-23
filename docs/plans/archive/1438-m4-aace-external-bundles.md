---
plan_id: PLAN-1438
status: archived
feature_name: "M4 → M5 · 语言仓从外部目录装配生成包并在 AV 重放"
author: [Codex]
created_at: 2026-12-23
updated_at: 2026-12-23
plan_revision: 1
supersedes_spec_components: [docs/specs/auto-ac/aac-source-frontend.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac]
current_step: 5
total_steps: 5
---

# [PLAN-1438] M4 → M5 · 语言仓从外部目录装配生成包并在 AV 重放

## 0. 变更摘要

把 [1427](../../reports/plan-1427.md) 的装配入口扩展到外部五文件目录。以 [1428](../../reports/plan-1428.md) 的锁作为唯一预期，补上从仓外生成到语言仓实际读取、装配、重开和执行的验证。

## 1. 目标

在 Spark 用八个配置的 40 个真实生成文件完成离线消费，验证错包、缺件与回退。为 Parser-021 V-04 提供语言侧证据。无需 1430 或新生成器，未覆盖的角色定制包、事件与双端实测单列。

## 2. 架构方案

扩展 `tests/aac-syntax/src/bin/prepare-m4-profile.rs`，保留旧的两参数模式。新增显式 `--bundle <绝对目录>`，复用 `tests/aac-syntax/src/m4_profiles.rs` 的读取、独立验证、装配和清单。执行测试放在已有 `tests/aac-syntax/tests/m4/generated_profiles.rs`，不改共用注册文件。

## 3. 技术栈

Rust CLI、Auto 五模块、Gen0 与 AV。Spark Linux ARM64。按[执行指南](../../guides/m35-spark-execution.md)核专树，显式从 `aace-dev` 分出 `plan-1438-dev` 到 `~/.codex/worktrees/lang-1438/auto-lang`。同组依赖用真实只读检出，不建链接。登记 `P=~/autostack/plan-artifacts/plan-1438`，计划进度记在 Spark `master`。

## 4. 需求分析与背景调查

[总览](../../specs/overview.md) · [Design 78](../../design/78-v06-aace-and-product-architecture.md#m4-parallel) · [第三批排期](../../design/strategy/v06-m4-delivery-roadmap.md#spark-third) · [aac-source-frontend](../../specs/auto-ac/aac-source-frontend.md)

按 `master@4cfe1e5ff` 的文档和 `aace-dev@7018b42c7` 的实现调查。 前提为 1428 已交的版本锁和可复建的生成工具。 本轮仅立案，确认后才实施。

- 现有 `fixture_profile_files` 从编译时仓路径取件。`read_bundle_dir` 仅读五个名字，向量校验不保证磁盘无多余模块。`assemble_profile_files` 装配五模块、paged、profile_identity、semantic_frontend、semantic_tree。原命令逐件写入，不能证明仓外输入确实被消费或半成品不可用。
- [Parser-021](../../../../auto-parser/docs/plans/021-aace-frontend-integration-and-m4-m5-parity.md#m4-handoff) 的 `plan021_m5_sdk_and_plugins` 有外部生成和插件测例，未覆盖本仓新入口。锁源 `8125b5ca075bf4913bee00faca9d03229c7bea1f`。变基后的 `6ca4374` 与之生成模板相同，core 等输入有差额，不能按提交等价处理。
- 1430 持有事件驱动、`native.rs` 和 `m4/mod.rs` 的接线，1432 持有比较器与连续编辑。这里不改这些文件、已有锁、生成内容、1439 的旧表或解析器仓。严禁以候选包自报的摘要替换调用者预期。

## 5. 详细设计

1. 在同组只读 Parser 树从锁定版本离线构建工具，按 `tests/aac-syntax/fixtures/aace-frontend/profiles.locked.json` 的 profile 和有序 Overlay，用语言仓 `grammars/auto-source.at` 复建。记录工具实际提交、二进制摘要和每条命令。若原对象不可得，单列候选工具的实际来源和差异，不改锁。
2. 外部模式只收五个约定的常规模块，查目录实际成员，清单在包外保存。先验证再写新输出，成功时一次发布。输出已存在、包不合格或写入失败均不得覆盖旧产物或留下可被当作成功的新目录。失败绝不转用仓内夹具。
3. 对照独立锁核文件字节、顺序、GrammarId、领域映射、页宽和合同。重开落盘模块、适配器和清单，用 `profile_driver_main`、`run_av_auto` 执行。实跑用落盘内容，不能重新调用夹具读取。交第三批登记已验工具、组合与模块清单，M5 再接独立 SDK。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/aac-source-frontend.md` | 固定夹具装配 → 另有外部受检目录及可重开的本机装配结果 | 给离线消费提供独立入口 | AC-01、AC-02 |

## 6. 测试设计

以下均待执行。work 先跑具名反例和受影响完整组，review 独立沿真实路径复核，merge 在冻结提交核验受影响组并集，按实际依赖增补。记录输入、首败、重放、发现数、执行数、跳过及耗时。空集和平台排除不计通过。

在专树设 `G=$PWD/grammars/auto-source.at`，`PARSER` 指向用 `RUSTC_WRAPPER="" cargo build --offline --locked -j 4 -p auto-parser-cli --features dialect --bin auto-parser` 构建的同组工具。以下为新增模式样例，标识 `auto-plain` 使用 `auto` profile 且无 Overlay。其余按独立锁替换参数，Overlay 从 `grammars/overlays/` 读取。先核每项输入与实际角色映射。

```bash
"$PARSER" codegen --grammar "$G" --profile auto --target aace-frontend -o "$P/plain" --json
cargo run --offline -p ace-aac-syntax-conformance --features m4-generated-driver --bin prepare-m4-profile -- auto-plain "$P/assembled" --bundle "$P/plain"
cargo test --offline -p ace-aac-syntax-conformance --features portable-frontend --test portable_frontend m4::generated_profiles
cargo t ace-aac-frontend ace-aac-incremental
```

| ID | 对照 | 必须观察到 |
|---|---|---|
| V-01 | scalar、auto、auto-plain、aac、config-document、age-h0、age-component、age-package 各两次外部生成，实际 CLI 装配并将输出传给重放用例 | 40 个文件均可逐字节复建，八套结果从各自落盘目录读回并执行 `profile_sample`。独立 Rust 参考核对应 CST、AST、诊断及身份，确认 auto 与 auto-plain 区分。保留旧 CLI 正例 |
| V-02 | 删件、额外模块、CRLF 变异、交换 auto 与 auto-plain 模块、旧输入自带伪清单、缺外部目录但仓内副本完好 | 分别具名失败，未运行 AV，未产生有效新输出。对同一外部目录只改一字节就要由成功转拒绝，复原后再通过 |
| V-03 | 同名已有输出、发布前注入写失败、已装配目录改一模块，随后重开旧组合及修复组合 | 老产物与执行结果不变，半成品不可读作成功。消费端检测输出篡改。修复后真重读、重验并执行，未借用前一次内存内容 |

## 7. 验收标准

- AC-01 · work · V-01 八配置的工具、文件、重开内容和 AV 结果可追溯。能区分锁定来源、实际构建来源与内容一致。
- AC-02 · work · V-02、V-03 拒绝和恢复有效，无静默回落或修改原件。
- AC-03 · review · 独立重放一个 Overlay 和普通 Auto，核旧入口、错误出口、首败、格式、告警和 SD-01。
- AC-04 · merge · 合入研发线并登记交接范围，回填批量到期与跨端影响，完成归档清理。

## 8. 执行步骤

- [x] T-01 · work · 按 §5 复建锁版本，核 `profiles.locked.json` 的配置、40 个摘要与映射。V-01，AC-01。
- [x] T-02 · work · 接 T-01，在 `prepare-m4-profile.rs` 和 `m4_profiles.rs` 接显式目录、独立校验和安全发布，测真 CLI。V-01、V-02，AC-01、AC-02。
- [x] T-03 · work · 接 T-02，在 `generated_profiles.rs` 重读落盘闭包跑八配置，补失败、恢复与同名旧输出反例，执行 §6。V-01～03，AC-01、AC-02。
- [x] T-04 · review · 核实际读取路径、回退、独立参照和对旧模式的影响。AC-03。
- [x] T-05 · merge · 通过后仅合回 `aace-dev`，交 Parser-021 已验和未验项，沉淀 SD-01、报告并清理。AC-04。

## 9. 复审记录

2026-12-23 · stage: new · PLAN-1438 r1 · outcome: pass · next: work（确认后从 T-01 开始）。以 §4 提交和本案 r1 作为提案基线。尚未实施或运行验收。

2026-12-23 · stage: work · PLAN-1438 r1 · outcome: execution_done (`T-01`..`T-03`, 3/5) · worktree: `~/.codex/worktrees/lang-1438/auto-lang` (`plan-1438-dev`, base `aace-dev@ef7e6bf27`, commit `e279d405a7e94496eb3b7711be505a214631ab23`) · deps: `auto-parser@8125b5ca075bf4913bee00faca9d03229c7bea1f`, `auto-down@c4c9e89cad5e355e86bc1f167b612e75b0823872`。首败记录：Spark Linux ARM64 离线构建 `auto-parser@8125b5c` 加 `--locked` 退出 101（`Cargo.lock` 漏 `ace-native -> "rustix"` 单行边，`rustix 1.1.6` 已在锁内）；去 `--locked` 构建完成（`58.859s`，SHA-256 `a314ad6784bd…`），确认唯一差异 `+ "rustix",` 后已还原 `Cargo.lock`（`auto-parser` 保持干净）。`T-01` 8 配置双次生成与 `--check --json` 全 0，`40/40` 文件与 `profiles.locked.json` 及仓内夹具逐字节一致。`T-02` `prepare-m4-profile` 构建 `26.709s`（触面零告警），8 外部 + 2 旧模式 CLI 正例一致，18 项 CLI 负控（`neg/*.err`）全数具名拒收。`T-03` 外部回放 `m4::generated_profiles::*` 25/25 PASS（`72.185s`，11 新例 `1.439s..5.009s`），冻结固定组并集 `ace-aac-frontend ace-aac-incremental` `gate_passed: true`（`source_state == prepared_source_state == d0702f2d…`，制备 `13.062s`，驱动 `98.410s`：`ace-aac-frontend` 98/98 + 3 原 ignore、`ace-aac-incremental` 26/26，11 新例 `1.510s..5.117s`）。next: review（T-04）。

2026-12-23 · stage: review · PLAN-1438 r1 · outcome: **pass** · scope: final (Spark ARM64) · reviewer: independent read-only subagent (`9999d61c-8cac-469d-a108-ecb199e1aaf6`) · reviewed_commit: `e279d405a7e94496eb3b7711be505a214631ab23` · [复审](../../reviews/plan-1438.md)。零阻塞发现，确认仅改 4 个授权文件、零改动 `Cargo.lock`/夹具/共用文件、`SD-01` 与实现一致且保留 `PLAN-1439` 内容、11 新例均 `<= 10.000s`、触面零编译警告；独立端到端重放 `age-component`（`3.871s`）、`auto-plain`（`3.205s`）与脚本区分（`3.156s`）全绿。保留 `M4-W`/`M5-W`/`M4-A`/`M5-A` 外部未验项，并修正 `neg/` 负控计数为 18。

2026-12-23 · stage: merge · PLAN-1438 r1 · outcome: **archived** · `aace-dev` 快进至 `e279d405a7e94496eb3b7711be505a214631ab23` · [报告](../../reports/plan-1438.md) · 已同步 `Parser-021` `m5-m6-handoff.md`（含 `auto-parser` `Cargo.lock` 漏列 `ace-native -> "rustix"` 事项）。批量回归 `1438` 非 10 倍数且非里程碑收口，不触发 `cargo t all`。

2026-12-23 · stage: cleanup · PLAN-1438 r1 · outcome: **cleaned** · 归档提交 `e32d369435497818c61bc33dae19854188c64fd2`。确认三棵专树干净且零符号链接、`plan-1438-dev` 已与 `aace-dev@e279d405a` 一致后，已移除 `~/.codex/worktrees/lang-1438/{auto-lang,auto-down,auto-parser}`、分支 `plan-1438-dev` 及空组目录；已删除 `~/autostack/plan-artifacts/plan-1438`（`434` 项 / `227,784,288` B / `0` 符号链接 / `0.042s`）并更新 `.retention/policy.json`（`status: deleted`，归档计划 SHA-256 `4b8bb6c8…`、复审 `31b862f4…`、报告 `fdb24a01…`）。

## 10. 待澄清事项

若某个配置不能仅凭锁和已提交的语法重建，装配负责人先定位缺少的输入并向生成器负责人核实来源。原始差异保留至重放通过，不拿仓内夹具充当新生成物。
