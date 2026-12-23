---
plan_id: PLAN-1439
status: drafting
feature_name: "M5 前置 · 脱离旧工具和旧表重建手写前端对照"
author: [Codex]
created_at: 2026-12-23
updated_at: 2026-12-23
plan_revision: 1
supersedes_spec_components: [docs/specs/auto-syntax/grammar-contract.md, docs/specs/auto-ac/aac-source-frontend.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-syntax, auto-lang/auto-ac]
current_step: 0
total_steps: 5
---

# [PLAN-1439] M5 前置 · 脱离旧工具和旧表重建手写前端对照

## 0. 变更摘要

为 [Parser-021 V-04](../../../auto-parser/docs/plans/021-aace-frontend-integration-and-m4-m5-parity.md) 提供语言仓替代证明。交一条无需预存语法表即可运行的离线重建路径和可重复的消费测试。保留旧工具、旧表和手写对照。

## 1. 目标

从有版本的语法和 profile 输入重建手写前端需要的八份 canonical bytes，验证原文件可逐字节再生，且重建后的手写前端能实际解析、拒绝和恢复。退役裁定、物理删除、生成版接管及自举验证不在此案。

## 2. 架构方案

沿用 `ace-syntax-grammar` 的共享编译器，拟在 `crates/syntax-grammar/examples/aac-grammar-table.rs` 增加显式开发工具，支持生成到新文件与只读比对。用现有编译 API 和独立的输入清单，避免反向依赖包含旧表的测试宿主。保持语法引擎、生产 CLI 和发行依赖不变。

## 3. 技术栈

Cargo 离线构建、Rust 语法编译器、手写 Auto 与 AV。Spark Linux ARM64。按[执行指南](../guides/m35-spark-execution.md)核专树，显式从 `aace-dev` 分出 `plan-1439-dev` 到 `~/.codex/worktrees/lang-1439/auto-lang`。同组依赖用真实只读检出，不建链接。登记 `P=~/autostack/plan-artifacts/plan-1439`，计划进度记在 Spark `master`。

## 4. 需求分析与背景调查

[总览](../specs/overview.md) · [Design 78](../design/78-v06-aace-and-product-architecture.md#m4-parallel) · [第三批排期](../design/strategy/v06-m4-delivery-roadmap.md#spark-third) · [grammar-contract](../specs/auto-syntax/grammar-contract.md) · [aac-source-frontend](../specs/auto-ac/aac-source-frontend.md)

按 `master@4cfe1e5ff` 的文档和 `aace-dev@7018b42c7` 的实现调查。 既有语法和手写对照可独立使用。 本轮仅立案，确认后才实施。

1. `tests/aac-syntax/src/bin/generate-grammar.rs` 用 `SYNTAX_PROFILES`，而 `tests/aac-syntax/src/lib.rs` 通过 `include_str!` 嵌入旧表，存在从零恢复的依赖问题。虽无显式 `[[bin]]`，包仅设置了 `autotests = false`，应核 Cargo 实际发现的 target。不要按文本搜索判定退役。
2. `aac/syntax/syntax_frontend.at` 仍导入八个 `*_parts`。按顺序为 auto、age-package、packages-ct、packages-modules、text-record-instances、scalar、scheduler、aac。仅 auto、aac 使用 `auto-file-mode`。这与 1428 的八个五模块包不同，1438 不负责旧表。
3. `tests/aac-syntax/tests/conformance.rs::aac1046_grammar_data_identity_binding` 限 Windows x64。Spark 可复用 `tests/aac-syntax/tests/portable_frontend.rs` 的 AV 路径。只增开发入口、必要测试及复建说明，不写 1430 的驱动或注册文件，不改 Parser 及旧工具源码。

## 5. 详细设计

1. 在专树用 Cargo 元数据和原工具输出核基线，记录相对路径、编译器、依赖锁、输入摘要、profile 顺序、Overlay 与 GrammarId。输出写在材料目录。不得用旧表内容作新工具输入。
2. 从显式语法与 Overlay 调用 `compile_profile`、`compile_profile_overlay` 和 `canonical_bytes`。保留原 LF、函数名、64 字节分块、末块与文件头的兼容格式。输出只在全部编译成功后可见，校验模式不得改文件。兼容头中旧命令的更新留给实际退役案。
3. 从已提交的实施版本在本案材料目录准备无链接的隔离源码副本，排除旧工具和旧表，另用空 target。仅用声明输入复建后，在该副本重新编译消费方核 AV，不能以专树内嵌旧表的二进制代测。记录工具依赖图和复建指令，交 M5-W、M5-A 对照。回填路线时分列替代证明和实际删除。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-syntax/grammar-contract.md` | 单一旧工具命令 → 并列离线重建与只读比对步骤 | 从空表可恢复 | AC-01 |
| SD-02 | modify | `docs/specs/auto-ac/aac-source-frontend.md` | 表需由原工具生成 → 允许经八份字节等价和手写消费验证的替代命令 | 保持原语法表和解析语义 | AC-02 |

## 6. 测试设计

以下均待执行。work 先跑具名反例和受影响完整组，review 独立沿真实路径复核，merge 在冻结提交核验受影响组并集，按实际依赖增补。记录输入、首败、重放、发现数、执行数、跳过及耗时。空集和平台排除不计通过。

专树先运行 `cargo metadata --offline --locked --no-deps --format-version 1` 和 `cargo run --offline --locked -p ace-aac-syntax-conformance --bin generate-grammar > "$P/old.at"`。下列为待建示例的调用约定，在隔离副本根执行。声明的同级路径依赖用对应真实检出，核对 Cargo 没有指向原宿主。外置 target 仅放本案目录。

```bash
export CARGO_TARGET_DIR="$P/isolated-target"
cargo run --offline --locked -p ace-syntax-grammar --example aac-grammar-table -- grammars/auto-source.at grammars/overlays/auto-file-mode.at --output aac/syntax/syntax_grammar_data.at
cargo run --offline --locked -p ace-syntax-grammar --example aac-grammar-table -- grammars/auto-source.at grammars/overlays/auto-file-mode.at --check aac/syntax/syntax_grammar_data.at
cmp "$P/old.at" aac/syntax/syntax_grammar_data.at
cargo test --offline --locked -p ace-aac-syntax-conformance --features portable-frontend --test portable_frontend scalar_cst
cargo test --offline --locked -p ace-aac-syntax-conformance --features portable-frontend --test portable_frontend missing_close_reports_span_then_recovers
```

专树另跑 `cargo test --offline -p ace-syntax-grammar --example aac-grammar-table` 和 `cargo t ace-syntax ace-aac-frontend`。原 `ace-aac-syntax` 原生测例交 Windows x64。涉及 Gen1 指纹则补 `ace-aac-gen1` 的适用入口。

| ID | 实际对照 | 必须观察到 |
|---|---|---|
| V-01 | 原始表、原工具、两处干净目录的新工具输出 | 文件字节一致，八组解码后逐项等于独立编译的 canonical bytes。核顺序与 Overlay，不能只核数量或摘要 |
| V-02 | 复制后改一片 hex、改 LF、移除 Overlay、错误语法、目标已有内容 | 比对拒绝漂移，输入失败无新表，原表保全。用合法语法变化证明实际读取输入并能恢复 |
| V-03 | 隔离副本缺两件且无缓存，重建后跑手写 scalar、丢右括号再修复 | 旧工具未参与，合法 CST 与独立 Rust 对照一致，坏输入有真实位置，修复清空。记录实际 target、模块来源与可复建命令 |

## 7. 验收标准

- AC-01 · work · V-01、V-02 可区分正确、漂移及失败，工具可在旧表不存在时独立构建。
- AC-02 · work · V-03 是从新表编出的手写消费者。保留原有回退入口和平台待办。
- AC-03 · review · 独立从空目标复建并核对每组、变异、格式、告警与 SD-01、SD-02。
- AC-04 · merge · 冻结验证并交付实际替代证明、未验项及批量到期核对，归档清理。

## 8. 执行步骤

- [ ] T-01 · work · 在原 `tests/aac-syntax` 包核 Cargo 目标、八份输入、原工具输出和旧表引用。V-01，AC-01。
- [ ] T-02 · work · 接 T-01，新增 §2 开发工具和示例内测试，核重建、只读校验与失败。V-01、V-02，AC-01。
- [ ] T-03 · work · 接 T-02，完成隔离源码重建、AV 消费及 §6 固定组，给 021 交实际命令。V-03，AC-02。
- [ ] T-04 · review · 独立核无旧表、无预编译消费者的证据，查退役边界。AC-03。
- [ ] T-05 · merge · 通过后仅合回 `aace-dev`，记录两项规范增量、报告和第三批交接，按守卫清理。AC-04。

## 9. 复审记录

2026-12-23 · stage: new · PLAN-1439 r1 · outcome: pass · next: work（确认后从 T-01 开始）。以 §4 提交和本案 r1 作为提案基线。尚未实施或运行验收。

## 10. 待澄清事项

原工具与现存表若已漂移，语法负责人须先逐 profile 解释并复核候选，禁止顺手重写原件。跨端复验和物理退役由后续语言仓负责人按 Parser-021 V-04 跟进，不由本案代签。
