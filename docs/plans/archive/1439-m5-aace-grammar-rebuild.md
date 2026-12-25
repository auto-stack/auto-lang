---
plan_id: PLAN-1439
status: archived
feature_name: "M5 · 脱离旧工具重建手写前端对照并退役 generate-grammar.rs"
author: [Codex, Antigravity]
created_at: 2026-12-23
updated_at: 2026-12-23
plan_revision: 2
supersedes_spec_components: [docs/specs/auto-syntax/grammar-contract.md, docs/specs/auto-ac/aac-source-frontend.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-syntax, auto-lang/auto-ac]
current_step: 6
total_steps: 6
---

# [PLAN-1439] M5 · 脱离旧工具重建手写前端对照并退役 generate-grammar.rs

## 0. 变更摘要

为 [Parser-021 V-04](../../../auto-parser/docs/plans/021-aace-frontend-integration-and-m4-m5-parity.md) 提供语言仓替代证明，并在 `aace-dev` 研发线上完成旧工具 `tests/aac-syntax/src/bin/generate-grammar.rs` 的退役。交付无需预存语法表即可运行的离线重建路径、可重复的隔离消费测试、规范切换（`SD-01`、`SD-02`）与退役后复建验证；保留手写对照前端与 `aac/syntax/syntax_grammar_data.at` 的八组 canonical bytes。

## 1. 目标

1. 从有版本的语法和 profile 输入重建手写前端需要的八份 canonical bytes，验证原文件可逐字节再生，且重建后的手写前端能实际解析、拒绝和恢复。
2. 在替代路径于无旧表、无旧工具、空 target 隔离副本中证明等价可用后，于 `aace-dev` 正式删除 `tests/aac-syntax/src/bin/generate-grammar.rs`，更新 `aac/syntax/syntax_grammar_data.at` 首行注释并切换 `SD-01`/`SD-02` 规范命令；退役后再次执行隔离重建验证。
3. `master` 与 M3/M3.5 候选保持不动；Windows（`M5-W`，含仅限 Windows 的 `conformance.rs::aac1046_grammar_data_identity_binding`）与 Aunix x64（`M5-A`）跨端回执单独列为未验外部项。生成版接管与 M7 自举验证仍不在此案。

## 2. 架构方案

沿用 `ace-syntax-grammar` 的共享编译器，在 `crates/syntax-grammar/examples/aac-grammar-table.rs` 增加显式开发工具，支持原子 `--output` 生成到新文件与严格只读字节级 `--check` 比对。仅依赖 `std` 与 `ace-syntax-grammar`（零新增 crate 依赖），避免反向依赖包含旧表的测试宿主。保持语法引擎、生产 CLI 和发行依赖不变。

## 3. 技术栈

Cargo 离线构建、Rust 语法编译器、手写 Auto 与 AV。Spark Linux ARM64。按[执行指南](../guides/m35-spark-execution.md)核专树，显式从 `aace-dev`（`7018b42c7`）分出 `plan-1439-dev` 到 `~/.codex/worktrees/lang-1439/auto-lang`。同组依赖用真实只读检出，不建链接。登记 `P=~/autostack/plan-artifacts/plan-1439`，计划进度记在 Spark `master`。

## 4. 需求分析与背景调查

[总览](../specs/overview.md) · [Design 78](../design/78-v06-aace-and-product-architecture.md#m4-parallel) · [第三批排期](../design/strategy/v06-m4-delivery-roadmap.md#spark-third) · [grammar-contract](../specs/auto-syntax/grammar-contract.md) · [aac-source-frontend](../specs/auto-ac/aac-source-frontend.md)

按 `master@b2eb2573a` 的文档与 `aace-dev@7018b42c7` 的实现调查。r2 按 2026-12-23 用户授权合并原拟另案的 `generate-grammar.rs` 退役 Phase（仅写 `aace-dev` 研发线，不动 `master` 候选）。

1. `tests/aac-syntax/src/bin/generate-grammar.rs` 用 `SYNTAX_PROFILES`，而 `tests/aac-syntax/src/lib.rs` 通过 `include_str!` 嵌入旧表，存在从零恢复的循环依赖。虽无显式 `[[bin]]`，包仅设置了 `autotests = false`（未设 `autobins = false`），Cargo 仍自动发现该二进制 target，须用 `cargo metadata` 核对退役前后差异。
2. `aac/syntax/syntax_frontend.at` 仍导入八个 `*_parts`。按顺序为 `auto`、`age-package`、`packages-ct`、`packages-modules`、`text-record-instances`、`scalar`、`scheduler`、`aac`。仅 `auto`、`aac` 使用 `auto-file-mode`。这与 1428 的八个五模块生成包不同，1438 不负责旧表。
3. `tests/aac-syntax/tests/conformance.rs::aac1046_grammar_data_identity_binding` 限 Windows x64。Spark 可复用 `tests/aac-syntax/tests/portable_frontend.rs` 的 AV 路径。本案只写 `crates/syntax-grammar/{Cargo.toml,examples/aac-grammar-table.rs}`、`aac/syntax/syntax_grammar_data.at`（退役阶段仅首行注释变更）、`tests/aac-syntax/src/bin/generate-grammar.rs`（`git rm`）及两份规范文件；不写 1430/1438 的共用文件（`m4/mod.rs`、`native.rs`、`prepare-m4-profile.rs`、`m4_profiles.rs`），不改 Parser 仓。
4. `master` 主检出存在预存未暂存 `Cargo.lock` 变动（`a2r-std` 的 `+ "chrono"`），本案簿记提交只显式暂存文档文件，严禁 `git add -A`。

## 5. 详细设计

1. **基线核对（`T-01`）**：在专树用 `cargo metadata` 与原工具输出核基线，记录相对路径、编译器、依赖锁、输入摘要、profile 顺序、Overlay 与 GrammarId。输出写在 `$P/old.at`，先验证 `cmp "$P/old.at" aac/syntax/syntax_grammar_data.at` 为 0。不得用旧表内容作新工具输入。
2. **独立替代工具（`T-02`）**：新增 `crates/syntax-grammar/examples/aac-grammar-table.rs`（显式 `[[example]]`，零新依赖），接收 `<grammar.at> <file-mode-overlay.at>` 与互斥的 `--output <path>` / `--check <path>`。从显式语法与 Overlay 调用 `compile_profile`、`compile_profile_overlay` 和 `canonical_bytes`。保留原 LF、函数名、64 字节分块（128 位小写 hex）、末块格式。`--output` 须先在内存编译全部 8 个 profile 成功后，经同目录临时文件原子 `rename` 落盘；`--check` 做严格只读逐字节比对（不规范化 CRLF），漂移时打印首个差异偏移/行号并以非零退出且不改磁盘。`T-02`/`T-03` 阶段暂保原 3 行头以便 `cmp "$P/old.at"` 证明字节等价。
3. **退役前隔离复建（`T-03`）**：从已提交的实施版本用 `git archive` 在 `$P/isolated-src` 生成无链接隔离源码副本，删除旧工具与旧表，另用空 `$P/isolated-target`。仅用声明输入复建 `syntax_grammar_data.at` 后，在该副本跑 `--check`、`cmp "$P/old.at"` 及手写 AV `portable_frontend` 测例。
4. **旧工具退役与切换（`T-04`）**：`git rm tests/aac-syntax/src/bin/generate-grammar.rs`；将 `aac-grammar-table.rs` 首行头注释更新为 `// AAC canonical grammar data. Regenerate with the ace-syntax-grammar aac-grammar-table example.`（保留其余两行头不变），重新生成 `aac/syntax/syntax_grammar_data.at` 并验证与 `$P/old.at` 的 `diff -u` 仅首行注释变化、第 2 行至 EOF 零字节差异；更新 `SD-01`、`SD-02` 规范命令；用 `cargo metadata` 证实 `generate-grammar` target 消失，跑 `git grep` 清零非归档/非历史报告引用；执行完整测试与退役后隔离重建验证。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-syntax/grammar-contract.md` | 单一旧命令 `generate-grammar` → 替换为 `cargo run --offline --locked -p ace-syntax-grammar --example aac-grammar-table -- grammars/auto-source.at grammars/overlays/auto-file-mode.at --output aac/syntax/syntax_grammar_data.at`（附只读 `--check`） | 脱离旧表循环依赖并完成旧工具退役切换 | AC-01、AC-04 |
| SD-02 | modify | `docs/specs/auto-ac/aac-source-frontend.md` | 表必须由 `generate-grammar` 生成 → 改由 `aac-grammar-table` 确定性生成纯 LF 输出，并记录 `generate-grammar` 已在 `aace-dev` 退役、手写参考前端继续可用 | 保持原语法表与手写解析语义 | AC-02、AC-04 |

## 6. 测试设计

以下均待执行。work 先跑具名反例和受影响完整组，review 独立沿真实路径复核，merge 在冻结提交核验受影响组并集，按实际依赖增补。记录输入、首败、重放、发现数、执行数、跳过及耗时。空集和平台排除不计通过。

```bash
export RUSTC_WRAPPER=""
# T-01 基线
cargo metadata --offline --locked --no-deps --format-version 1 > "$P/metadata-before.json"
cargo run --offline --locked -p ace-aac-syntax-conformance --bin generate-grammar > "$P/old.at"
cmp "$P/old.at" aac/syntax/syntax_grammar_data.at

# T-02 工具单测与字节等价
cargo test --offline --locked -p ace-syntax-grammar --example aac-grammar-table
cargo run --offline --locked -p ace-syntax-grammar --example aac-grammar-table -- grammars/auto-source.at grammars/overlays/auto-file-mode.at --output "$P/t02-out.at"
cmp "$P/old.at" "$P/t02-out.at"
cargo run --offline --locked -p ace-syntax-grammar --example aac-grammar-table -- grammars/auto-source.at grammars/overlays/auto-file-mode.at --check aac/syntax/syntax_grammar_data.at

# T-03 / T-04 隔离副本重建（空 target，无旧表无旧工具）
export CARGO_TARGET_DIR="$P/isolated-target"
cargo run --offline --locked -p ace-syntax-grammar --example aac-grammar-table -- grammars/auto-source.at grammars/overlays/auto-file-mode.at --output aac/syntax/syntax_grammar_data.at
cargo run --offline --locked -p ace-syntax-grammar --example aac-grammar-table -- grammars/auto-source.at grammars/overlays/auto-file-mode.at --check aac/syntax/syntax_grammar_data.at
cargo test --offline --locked -p ace-aac-syntax-conformance --features portable-frontend --test portable_frontend scalar_cst
cargo test --offline --locked -p ace-aac-syntax-conformance --features portable-frontend --test portable_frontend missing_close_reports_span_then_recovers

# T-04 退役后回归
cargo metadata --offline --locked --no-deps --format-version 1 > "$P/metadata-after.json"
cargo t ace-syntax ace-aac-frontend
```

原 `ace-aac-syntax` 原生测例（含 `aac1046_grammar_data_identity_binding`）交 Windows x64（`M5-W`）；Aunix x64 干净重建交 `M5-A`。

| ID | 实际对照 | 必须观察到 |
|---|---|---|
| V-01 | 原始表、原工具、新工具输出（退役前） | 文件字节一致（`cmp` 0），八组解码后逐项等于独立编译的 canonical bytes。核顺序与 Overlay（仅 `auto`/`aac`），不能只核数量或摘要 |
| V-02 | 复制后改一片 hex、改 LF→CRLF、移除/替换 Overlay、错误语法、目标已有内容、非法 CLI 参数 | `--check` 严格拒绝漂移且不改文件；输入失败无新表、原目标保全；合法语法变化可产生不同输出并可恢复 |
| V-03 | 隔离副本缺旧表与旧工具且无缓存，重建后跑手写 scalar、丢右括号再修复 | 旧工具未参与，合法 CST 与独立 Rust 对照一致，坏输入有真实位置，修复清空。记录实际 target、模块来源与可复建命令 |
| V-04 | 退役后 `cargo metadata`、`git diff`、`git grep`、隔离重建及固定组 | `generate-grammar.rs` 已删且无 bin target；`diff -u "$P/old.at" aac/syntax/syntax_grammar_data.at` 仅首行注释变更；非归档/非历史报告零 `generate-grammar` 引用；退役后隔离重建、`--check`、`scalar_cst`/`missing_close` 与 `cargo t ace-syntax ace-aac-frontend` 全绿 |

## 7. 验收标准

- AC-01 · work · V-01、V-02 可区分正确、漂移及失败，工具可在旧表不存在时独立构建。
- AC-02 · work · V-03 是从新表编出的手写消费者。保留原有手写参考前端入口和跨平台待办。
- AC-03 · review · 独立核无旧表、无预编译消费者的证据，审计 `aac-grammar-table.rs` 原子写入/严格比对、每组输出、变异、告警、退役边界与 SD-01/SD-02。
- AC-04 · merge · V-04 通过，冻结验证合回 `aace-dev`，交付替代与退役证据、未验 `M5-W`/`M5-A` 项，归档清理并回填交接。

## 8. 执行步骤

- [x] T-01 · work · 在原 `tests/aac-syntax` 包核 Cargo 自动发现的 bin target、八份输入、原工具输出与旧表逐字节一致。V-01，AC-01。
- [x] T-02 · work · 接 T-01，新增 `crates/syntax-grammar/examples/aac-grammar-table.rs`（`[[example]]`）及单测，核重建、原子落盘、严格只读校验与失败反例。V-01、V-02，AC-01。
- [x] T-03 · work · 接 T-02，完成退役前隔离源码（无旧表无旧工具空 target）重建与 AV 消费证明。V-03，AC-02。
- [x] T-04 · work · 接 T-03，在 `aace-dev` 删除 `tests/aac-syntax/src/bin/generate-grammar.rs`，更新表头注释与 `SD-01`/`SD-02` 规范，核 `metadata-after`/`diff`/固定组 `ace-syntax ace-aac-frontend` 及退役后隔离重建。V-04，AC-01、AC-02、AC-04。
- [x] T-05 · review · 接 T-04，独立只读复核 `aace-dev..plan-1439-dev` 差异、原子/校验逻辑、隔离日志、退役证据与 `SD-01`/`SD-02`。AC-03。
- [x] T-06 · merge · 接 T-05 通过，仅快进合回 `aace-dev`，在 `master` 落报告/复审/路线并归档，按守卫清理 worktree 与 `$P`，同步 Parser-021 M5 交接。AC-04。

## 9. 复审记录

2026-12-23 · stage: new · PLAN-1439 r1 · outcome: pass · next: work（确认后从 T-01 开始）。以 §4 提交和本案 r1 作为提案基线。尚未实施或运行验收。

2026-12-23 · stage: new · PLAN-1439 r2 · outcome: pass · next: work / T-01（`executing` 0/6）。按用户授权合并 `generate-grammar.rs` 退役 Phase（`T-04`，仅 `aace-dev` 研发线，不动 `master` 候选）；新增 `V-04`、调整 `SD-01`/`SD-02` 为退役后命令切换；`M5-W`/`M5-A` 跨端回执保持为未验外部项。

2026-12-23 · stage: work · PLAN-1439 r2 · outcome: done (`T-01`..`T-04`) · commits: `2f34b29a7`、`ef7e6bf27`（base `aace-dev@7018b42c7`）。`T-01` 基线 `old.at == syntax_grammar_data.at`（SHA-256 `f691d23c…`）；`T-02` 新增 `aac-grammar-table.rs`（`v01`/`v02` 2/2 PASS `2.23s`，首败 #6 因 `auto-file-mode` 拒绝 `auto-source-mut`，改为递增 `revision: 99`）；`T-03` 退役前隔离重建（无旧工具/旧表/链接、空 target、`cmp` 0、`scalar_cst` `2.67s`、`missing_close_reports_span_then_recovers` `4.38s`）；`T-04` `git rm generate-grammar.rs`，`diff -u` 仅首行注释变更（新 SHA-256 `50aba80e…`），`metadata-after.json` 已无 `generate-grammar`，`SD-01`/`SD-02` 已切换，单测 2/2 PASS（`2.25s`），固定组 `ace-syntax` 180/180 + `ace-aac-frontend` 87/87 PASS（`gate_passed: true`，制备 `84.516s`、驱动 `95.075s`），退役后隔离重建 PASS（`scalar_cst` `2.73s`、`missing_close` `4.41s`）。

2026-12-23 · stage: review · PLAN-1439 r2 · outcome: **pass** · reviewer: independent read-only subagent（`bd68160c-9cf0-4ed5-87ad-add2b544702d`）· [复审](../../reviews/plan-1439.md)。确认零新依赖、零改动 `Cargo.lock`/共用文件、原子写入/严格 `--check`/8 配置顺序/Overlay 精确、首行单行 diff、固定组 267/267 PASS、触面零编译警告；保留 `M5-W`/`M5-A` 未验外部项。

2026-12-23 · stage: merge · PLAN-1439 r2 · outcome: **archived** · `aace-dev` 快进至 `ef7e6bf27` · [报告](../../reports/plan-1439.md)。摘要已折叠，专树 `~/.codex/worktrees/lang-1439/auto-lang`、分支 `plan-1439-dev` 与材料目录 `~/autostack/plan-artifacts/plan-1439` 已清理；`Parser-021` `m5-m6-handoff.md` 已同步。

## 10. 待澄清事项

- 原工具与现存表若已漂移，语法负责人须先逐 profile 解释并复核候选，禁止顺手重写原件。
- Windows（`M5-W`，含 `conformance.rs::aac1046_grammar_data_identity_binding`）与 Aunix x64（`M5-A`）跨端复验不由 Spark 代签，待对应平台负责人按 `aace-dev` 合入提交回放。
- `master` 上产品线/M3.5 候选若后续需同步 `aace-dev` 的退役改动，由相应合流计划另行决定。
