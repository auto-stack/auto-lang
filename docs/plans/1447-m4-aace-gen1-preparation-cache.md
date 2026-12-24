---
plan_id: PLAN-1447
status: executing
feature_name: "M4 · Gen1 快速预制、分段计时与增量缓存"
author: [Codex]
created_at: 2026-12-24
updated_at: 2026-12-24
plan_revision: 2
supersedes_spec_components: [docs/specs/auto-ac/aac-service-boundary.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac]
current_step: 0
total_steps: 6
---

# [PLAN-1447] M4 · Gen1 快速预制、分段计时与增量缓存

## 0. 变更摘要

2026-12-24 · r2。保留现有 A2R 路径的预制优化。向 1449 交付通用缓存与发布机制，并把原参数对照和后续 `release` 的优化产物分开。

2026-12-24 · r1。用户同意将 Gen1 迭代提速提前到 M4。本案在既有 A2R 路径上减少重复工作，立即可与 [1448](1448-m4-aace-gen1-direct-ac.md) 并行。

## 1. 目标

修改一处 AACE 源码时复用兼容的中间结果。输入未变时验证并复用已生成的编译器，单独替换 Worker 或 Bridge 时只重组工具。用实际用例验证每轮都运行了期望版本。

## 2. 架构方案

分离三种生命周期。Gen0 预制工具按构建配置重用，rustc 增量目录在同一专树的兼容构建间保留，最终编译器按完整输入精确匹配。每轮交给消费者的目录仍是新目录。同一产物有多个消费者时禁止原地改写。

## 3. 技术栈

Spark Linux ARM64，现有 Cargo、Rust stable、BLAKE3、A2R 和 §4 的 Gen1 工具。保留调试断言、溢出检查、原资源与超时限制。无跨仓写入，不需 nightly。

## 4. 需求分析与背景调查

[Design 78 §2.2](../design/78-v06-aace-and-product-architecture.md#m4-gen1) · [M4 第五批](../design/strategy/v06-m4-delivery-roadmap.md#gen1) · [规范总览](../specs/overview.md) · [1406 复建](archive/1406-m35-spark-aac-native.md) · [服务边界](../specs/auto-ac/aac-service-boundary.md)

- 基面 `aace-dev@68a8f25d8`。在 `tests/aac-gen1/src/lib.rs`，`compile_gen1_compile` 装配语义入口，`prepare_gen1` 每次调用 `PackageA2xTarget::cold_aggregates` 后直接执行 rustc。已有 `ACE_PREPARE_GEN1_RUSTC_INCR` 接受绝对目录。`compile_fingerprint` 包含嵌入源码、标准库、预制入口源码及锁文件，不能独自证明工具链和全部生成输入相同。
- 1430 r06～r13 文件时间戳推算预制中位约 79 s，检查约 17 s、A2R 约 29 s、rustc 与链接约 32 s。每轮增量路径不同。r12/r13 编译器相同，Worker 不同。仅用于选择实验，无需读取他案材料。
- 写入限 `tests/aac-gen1/src/bin/prepare-gen1.rs`、`src/lib.rs` 的 A2R 制备段和本包新增的 `src/preparation_cache.rs`、测试及使用说明。保留 1430 对 `gen1_modules` 的改动。不改 1448 探针、Host 或原生后端、1430/1446 语义源码、1444 前端结果缓存、公共模式选择与消费者协议。1447 和 1448 可分别复审、合入，不等待 1430、1432、Parser 或 M5。

## 5. 详细设计

1. 原命令和未启用缓存的行为保持。新增显式专树缓存根及强制冷建选项。按 [1406](../reports/plan-1406.md) 保留 `ACE_PREPARE_GEN1_COMPILE_ONLY=1`、原运行库与工具来源。将 Cargo 工具构建、检查、A2R、rustc 与链接、校验发布、用例分别计时。核对实际子进程和生成调用。单测计数不得代替进程证据。
2. 最终键至少覆盖有序模块名和内容、驱动、标准库、装配参数、锁、Gen0/生成器可执行身份、后端及版本、宿主目标、rustc 与链接器身份和生效参数、运行库与格式版本。记录实际工具及来源，排除不影响语义的每轮输出位置。不可确认等价时冷建。增量目录按工具、ABI、代码生成选项和专树隔离，允许源码编辑沿用同一兼容目录。不能把目录存在算作有效命中。
3. 每次校验编译器、Worker、Bridge 的 ELF 身份和内容。分别绑定工具摘要与所需协议，组件变化时复核兼容性并重写本轮 `tools.manifest`。完整验证后才发布 `compile.manifest` 和配套工具，保留历史清单读取方式。并发写相同键须协调。失配、损坏、取消和写入失败均不得发布半套工具或破坏上一良品。有据可查地拒用坏条目，可在同一路径重新冷建。
4. 实测按 Cargo 开发配置构建的 Gen0 制备器与优化的稳定 Gen0 依赖或独立优化制备器。把 `include_str!` 变更触发的 Cargo 重编计入开发总耗时，择优保留。若采用运行时读取，先核模块闭包、身份和结果与嵌入版一致，禁止读取他树源码。不得改全仓默认 profile。交 [1449](1449-m4-aace-gen1-build-modes.md) 可复用的键、计时和冷建入口。
5. 本案不增加公开模式。把生成后端、实际参数与用途分开记录，明确哪些缓存只适用于 A2R。1449 负责将通用身份校验和发布机制接到 `debug`、`release`。直接 AC 使用的 `debug` 不依赖 rustc 增量目录。原参数对照独立保存，不能命中优化版 `release` 的最终缓存。
6. 合入时只更新 M4 第五批本行及 Design 78 的实测边界，注明未达目标与原因。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | docs/specs/auto-ac/aac-service-boundary.md | 当前每轮预制，新增显式缓存、组件复核、独占发布和强制冷建语义，旧调用保留 | 区分编译器复用与消费者拿到的整套身份 | AC-01、AC-02 |

## 6. 测试设计

进度与实测范围见 §9。按 1406 §9 在本树设环境并构建三库、工具。原命令 `target/debug/prepare-gen1 "$P/cold"` 作为对照。T-02 拟交 `target/debug/prepare-gen1 --cache-dir "$P/cache" "$P/round-1"`，各轮换输出目录，强制冷建另加 `--cold`。显式缓存与原增量环境变量同时指定时，须明确解析并记录生效目录，冲突时拒绝。强制冷建使用全新的增量目录或关闭增量。每次将 `AAC1053_GEN1_DIR` 指向本轮结果，由新进程读取。用同一个编译器配置和相同输入比较，避免并发压测。保留样本、首轮和各阶段原始数字摘要。

| 用例 | 操作及独立判据 | 验收 |
|---|---|---|
| V-01 | 禁用缓存、首建、跨进程不变重开。逐段对时，命中轮未进入 Gen0 检查、A2R 与 rustc 代码生成，真实 Worker 仍返回 14。强制冷建须恢复全部生成步骤 | AC-01 |
| V-02 | 在本树临时改变语义驱动可观测的报告标记，再恢复。改动版须实际显示新标记，未改版不得泄漏。另改输入模块、编译参数、制备器或运行库身份，逐项证实旧最终件被拒。专测同源 A2R 原参数与显式 LLVM 优化参数不互用最终件。比对稳定增量目录与独立冷建的输出，记录真实复用或重编范围 | AC-01、AC-02 |
| V-03 | 分别换同协议但内容不同的 Worker 和 Bridge，核真实启动文件与摘要、工具清单换新且编译器复用。替换错架构、截断 ELF 或伪造摘要必须在消费前拒绝，修复后可重试 | AC-02 |
| V-04 | 两进程争用同键，注入写入失败或中断。其他进程只能见到完整良品或明确失败。独立重开旧目录后仍得 14，新目录重试得 257，错误源拒绝后仍可得 14 | AC-02 |
| V-05 | 对固定输入分别测冷建、单模块真编辑和无变重开，与同机原路径成对比较。单列 Cargo、预制和到首个用例结果的总耗时。重复样本报告中位及范围。核优化 Gen0 对总时间的实效 | AC-01 |

执行 `cargo test --offline --locked -p ace-aac-gen1-conformance --lib preparation_cache`（T-02 新增，确认实际发现测试）和 `cargo t ace-aac-gen1 ace-aac-bridge`。显式补 `cargo test --offline --locked -p ace-aac-gen1-conformance --features spark-integration --test spark_gen1 -- --test-threads=1`。若触及 A2X 公共实现须先校正分工并补 `ace-a2x`。work、review 核定向反例和受影响完整组，merge 核冻结并集。条件排除和空集单列。

## 7. 验收标准

- AC-01 · work · V-01、02、05 证实零改动真实跳过生成、编辑后正确失效、跨轮增量目录可用、A2R 优化参数改变时隔离、至少一种重复场景实测提速。无改动预制目标 ≤1 s，编辑目标 5～10 s，完整预制目标 ≤20 s 由 1449 综合评估。逐项报告达标情况和差距，不能把推算当实测。
- AC-02 · work · V-02～04 和显式 Spark 集成通过。身份变化可区分，坏缓存不进入消费，冷建、回退和新工具重组可复现。
- AC-03 · review · 独立从入口追到各阶段、磁盘与 Worker，至少重做一次真实变更和一次损坏反控。核 AC-01～02、SD-01、告警、格式及遗漏。
- AC-04 · merge · 冻结复验后交出可单独复建的提交、命令、计时和限制。无 1448 工件依赖。

## 8. 执行步骤

仅在 Spark 实施。开工时从含已核输入的 `aace-dev` 显式创建 `plan-1447-dev` 专树 `~/.codex/worktrees/lang-1447/auto-lang`，记录起点和差额。登记 `P=~/autostack/plan-artifacts/plan-1447`，缓存、临时输入、收据和日志限本案目录，不建链接。计划簿记留在 Spark `master`。按下列编号跟踪，完成时在 §9 记录命令、提交、首败、复验、数量、排除与耗时。

- [ ] T-01 · work · 核 §4 基面和 1406 旧命令，在 `prepare_gen1` 分段计时，取得 V-01、05 原对照。AC-01。
- [ ] T-02 · work · 接 T-01，新增 `preparation_cache.rs`，在预制入口实现显式缓存、身份、兼容增量与强制冷建。V-01、02，AC-01。
- [ ] T-03 · work · 接 T-02，按 §5 分开复核发布组件，补并发、破损、回退测试。V-02～04，AC-02。
- [ ] T-04 · work · 接 T-03，实测 Gen0 优化与日常周转，补 `docs/guides/gen1-preparation-cache.md` 及 §6 全部验证，交 1449。AC-01、02。
- [ ] T-05 · review · 接 T-04，独立复核 §6 与交接件，记录首败及修复。AC-03。
- [ ] T-06 · merge · 接 T-05，核冻结并集与批量回归到期，合入 `aace-dev`，落实 SD-01、路线和归档，按守卫及材料规则清理。AC-04。

## 9. 复审记录

2026-12-24 · stage: new · PLAN-1447 r1 · outcome: pass · next: work / T-01。用户已同意第五批方案。本次只立案，§6 未运行。批准范围见 Design 78 §2.2 与本案 §1～8。

2026-12-24 · stage: new · PLAN-1447 r2 · outcome: pass · next: work / T-01（可与 1448 并行）。按用户确认的两种构建模式修订 [Design 78 §2.2](../design/78-v06-aace-and-product-architecture.md#m4-gen1) 与本案交接及验收。仍为 drafting 0/6，未实施、未运行 §6。

2026-12-24 · stage: work · PLAN-1447 r2 · 进度核对。Spark 已从 `aace-dev@59530ad224` 建立 `plan-1447-dev` 专树，已开始准备原路径基线与工具，待核对各轮制备结果。T-01 执行中，0/6，尚未记入验收结果。

2026-12-24 · 在途核对（14:50，Spark）。专树已接入预制缓存，正验证失效、恢复和实改耗时。`v01-r1` 首建未命中，`v01-r2`、`v01-r3` 的 `preparation.receipt.json` 显示同键命中，两次预制各 0.20 s。Worker 分别回读 14 和 257。V-02 单模块变更未命中，预制 39.94 s，V-05 编辑轮 `v05-edit-r2` 为 37.56 s。两次均未达到 5～10 s 目标。待汇总 V-05 成对计时、固定组和异常恢复结果。以上为未提交版本的局部记录，§8 暂记 0/6。

## 10. 待澄清事项

无待定开工条件。若稳定增量目录仍全量重编，由本案定位路径、嵌入输入与选项差异，记录命中边界。不能为追求数字省掉身份校验。
