---
plan_id: PLAN-1447
status: archived
completion_kind: delivered
feature_name: "M4 · Gen1 快速预制、分段计时与增量缓存"
author: [Codex]
created_at: 2026-12-24
updated_at: 2026-12-24
plan_revision: 2
supersedes_spec_components: [docs/specs/auto-ac/aac-service-boundary.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac]
current_step: 6
total_steps: 6
---

# [PLAN-1447] M4 · Gen1 快速预制、分段计时与增量缓存

## 0. 变更摘要

2026-12-24 · r2。保留现有 A2R 路径的预制优化。向 1449 交付通用缓存与发布机制，并把原参数对照和后续 `release` 的优化产物分开。

2026-12-24 · r1。用户同意将 Gen1 迭代提速提前到 M4。本案在既有 A2R 路径上减少重复工作，立即可与 [1448](../1448-m4-aace-gen1-direct-ac.md) 并行。

## 1. 目标

修改一处 AACE 源码时复用兼容的中间结果。输入未变时验证并复用已生成的编译器，单独替换 Worker 或 Bridge 时只重组工具。用实际用例验证每轮都运行了期望版本。

## 2. 架构方案

分离三种生命周期。Gen0 预制工具按构建配置重用，rustc 增量目录在同一专树的兼容构建间保留，最终编译器按完整输入精确匹配。每轮交给消费者的目录仍是新目录。同一产物有多个消费者时禁止原地改写。

## 3. 技术栈

Spark Linux ARM64，现有 Cargo、Rust stable、BLAKE3、A2R 和 §4 的 Gen1 工具。保留调试断言、溢出检查、原资源与超时限制。无跨仓写入，不需 nightly。

## 4. 需求分析与背景调查

[Design 78 §2.2](../../design/78-v06-aace-and-product-architecture.md#m4-gen1) · [M4 第五批](../../design/strategy/v06-m4-delivery-roadmap.md#gen1) · [规范总览](../../specs/overview.md) · [1406 复建](1406-m35-spark-aac-native.md) · [服务边界](../../specs/auto-ac/aac-service-boundary.md)

- 基面 `aace-dev@68a8f25d8`。在 `tests/aac-gen1/src/lib.rs`，`compile_gen1_compile` 装配语义入口，`prepare_gen1` 每次调用 `PackageA2xTarget::cold_aggregates` 后直接执行 rustc。已有 `ACE_PREPARE_GEN1_RUSTC_INCR` 接受绝对目录。`compile_fingerprint` 包含嵌入源码、标准库、预制入口源码及锁文件，不能独自证明工具链和全部生成输入相同。
- 1430 r06～r13 文件时间戳推算预制中位约 79 s，检查约 17 s、A2R 约 29 s、rustc 与链接约 32 s。每轮增量路径不同。r12/r13 编译器相同，Worker 不同。仅用于选择实验，无需读取他案材料。
- 写入限 `tests/aac-gen1/src/bin/prepare-gen1.rs`、`src/lib.rs` 的 A2R 制备段和本包新增的 `src/preparation_cache.rs`、测试及使用说明。保留 1430 对 `gen1_modules` 的改动。不改 1448 探针、Host 或原生后端、1430/1446 语义源码、1444 前端结果缓存、公共模式选择与消费者协议。1447 和 1448 可分别复审、合入，不等待 1430、1432、Parser 或 M5。

## 5. 详细设计

1. 原命令和未启用缓存的行为保持。新增显式专树缓存根及强制冷建选项。按 [1406](../../reports/plan-1406.md) 保留 `ACE_PREPARE_GEN1_COMPILE_ONLY=1`、原运行库与工具来源。将 Cargo 工具构建、检查、A2R、rustc 与链接、校验发布、用例分别计时。核对实际子进程和生成调用。单测计数不得代替进程证据。
2. 最终键至少覆盖有序模块名和内容、驱动、标准库、装配参数、锁、Gen0/生成器可执行身份、后端及版本、宿主目标、rustc 与链接器身份和生效参数、运行库与格式版本。记录实际工具及来源，排除不影响语义的每轮输出位置。不可确认等价时冷建。增量目录按工具、ABI、代码生成选项和专树隔离，允许源码编辑沿用同一兼容目录。不能把目录存在算作有效命中。
3. 每次校验编译器、Worker、Bridge 的 ELF 身份和内容。分别绑定工具摘要与所需协议，组件变化时复核兼容性并重写本轮 `tools.manifest`。完整验证后才发布 `compile.manifest` 和配套工具，保留历史清单读取方式。并发写相同键须协调。失配、损坏、取消和写入失败均不得发布半套工具或破坏上一良品。有据可查地拒用坏条目，可在同一路径重新冷建。
4. 实测按 Cargo 开发配置构建的 Gen0 制备器与优化的稳定 Gen0 依赖或独立优化制备器。把 `include_str!` 变更触发的 Cargo 重编计入开发总耗时，择优保留。若采用运行时读取，先核模块闭包、身份和结果与嵌入版一致，禁止读取他树源码。不得改全仓默认 profile。交 [1449](../1449-m4-aace-gen1-build-modes.md) 可复用的键、计时和冷建入口。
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

- [x] T-01 · work · 核 §4 基面和 1406 旧命令，在 `prepare_gen1` 分段计时，取得 V-01、05 原对照。AC-01。
- [x] T-02 · work · 接 T-01，新增 `preparation_cache.rs`，在预制入口实现显式缓存、身份、兼容增量与强制冷建。V-01、02，AC-01。
- [x] T-03 · work · 接 T-02，按 §5 分开复核发布组件，补并发、破损、回退测试。V-02～04，AC-02。
- [x] T-04 · work · 接 T-03，实测 Gen0 优化与日常周转，补 `docs/guides/gen1-preparation-cache.md` 及 §6 全部验证，交 1449。AC-01、02。
- [x] T-05 · review · 接 T-04，独立复核 §6 与交接件，记录首败及修复。AC-03。
- [x] T-06 · merge · 接 T-05，核冻结并集与批量回归到期，合入 `aace-dev`，落实 SD-01、路线和归档，按守卫及材料规则清理。AC-04。

## 9. 复审记录

2026-12-24 · stage: new · PLAN-1447 r1 · outcome: pass · next: work / T-01。用户已同意第五批方案。本次只立案，§6 未运行。批准范围见 Design 78 §2.2 与本案 §1～8。

2026-12-24 · stage: new · PLAN-1447 r2 · outcome: pass · next: work / T-01（可与 1448 并行）。按用户确认的两种构建模式修订 [Design 78 §2.2](../../design/78-v06-aace-and-product-architecture.md#m4-gen1) 与本案交接及验收。仍为 drafting 0/6，未实施、未运行 §6。

2026-12-24 · stage: work · PLAN-1447 r2 · 进度核对。Spark 已从 `aace-dev@59530ad224` 建立 `plan-1447-dev` 专树，已开始准备原路径基线与工具，待核对各轮制备结果。T-01 执行中，0/6，尚未记入验收结果。

2026-12-24 · 在途核对（14:50，Spark）。专树已接入预制缓存，正验证失效、恢复和实改耗时。`v01-r1` 首建未命中，`v01-r2`、`v01-r3` 的 `preparation.receipt.json` 显示同键命中，两次预制各 0.20 s。Worker 分别回读 14 和 257。V-02 单模块变更未命中，预制 39.94 s，V-05 编辑轮 `v05-edit-r2` 为 37.56 s。两次均未达到 5～10 s 目标。待汇总 V-05 成对计时、固定组和异常恢复结果。以上为未提交版本的局部记录，§8 暂记 0/6。


### stage: work · PLAN-1447 r2 · 2026-12-24 · outcome: pass（工作部分）· next: review / T-05

**范围、树与提交**

- 基面：计划 §4 记 `aace-dev@68a8f25d8`，立案后研发线已前进到 `aace-dev@59530ad224`（两点差 55 文件 +13272/-3093，含已审 1442/1443 等输入）。按 §8 从开工时已核 `aace-dev@59530ad224` 显式建 `plan-1447-dev` 专树 `/home/zpm/.codex/worktrees/lang-1447/auto-lang`，无跨仓依赖；起点即 `59530ad224`。登记 `P=/home/zpm/autostack/plan-artifacts/plan-1447`，缓存、输入、收据、日志和脚本均在同案目录，不建链接。
- 工作提交：`5479f6f67f`（`feat(aac): add Gen1 preparation cache, stage timing and cold rebuild`），`f7a5aa6031`（`fix(aac): accept two-line legacy compile manifest before machine check`）。T-01～T-04 完成。SD-01 已在工作树 `docs/specs/auto-ac/aac-service-boundary.md` 落文本，`docs/guides/gen1-preparation-cache.md` 新增并含 1449 接口与实测；M4 第五批行、Design 78 实测边界、归档与清理归 T-06。
- 写入仅限 `tests/aac-gen1/src/{preparation_cache.rs(新),bin/prepare-gen1.rs,lib.rs 的 A2R 制备段}`、新增指南和 SD-01。保留 1430 的 `gen1_modules` 装配；未改 1448 探针/Host/原生后端、1430/1446 语义源码、1444 前端结果缓存、公共模式选择与消费者协议，未改 Cargo 清单、锁或全仓默认 profile。V-02 临时改动的 `semantic_driver.at` 与 `aac/semantics/choices.at` 已恢复；恢复后 release 制备器与开工备份逐字节相同（`sha256 1324e653…`，f7a5aa6031 后最终构建为 `16365396…`）。

**实现摘要**

- 新增完整编译键（用途/后端、目标/宿主/ABI、有序模块名与内容、驱动、标准库、装配 owner/预算/配额/provider、锁、制备器可执行摘要与 `compile_fingerprint`、A2R/Rust 生成器版本、rustc 身份/摘要/规范化有效参数、链接器 `cc` 版本/摘要、运行库摘要、格式版本），排除每轮输出位置与增量路径。
- 增量目录按 rustc 身份、目标/ABI、代码生成选项和专树（`CARGO_MANIFEST_DIR` 规范路径）隔离，源码编辑不改隔离键；显式缓存根与原 `ACE_PREPARE_GEN1_RUSTC_INCR` 必须解析到 `<cache>/incr`，否则冲突拒绝并记录；`--cold` 忽略命中并关闭共享增量；隔离工作区路径稳定且按兼容键加锁。
- 每次校验编译器、Worker、Bridge 的 ARM64 Linux ELF 头/程序段/节表完整性（拒绝错架构与截断）、内容摘要与协议标记（Bridge `AQ01`/`AR01`，Worker `gen1worker/1`）；工具单换时复用编译器、重写本轮 `tools.manifest`（保留历史 6 行前缀，追加协议与 `compiler_key`）；`compile.manifest` 保留前 5 行前缀并追加键/用途/后端/格式/身份字段，历史 2 行/6 行清单继续可读。
- 同键锁协调并发、坏条目入 `quarantine` 并在收据记 `cache_refusals`/`quarantined_entries`、条目与轮目录暂存后原子 `rename`、轮发布失败恢复旧良品、失配/损坏/取消/写失败不产生半套。分段计时代入 `preparation.receipt.json`（身份/工具校验/锁等待/查键/Gen0/A2R/rustc+链接/校验发布/总耗时、`children`、`skipped_stages`、生效增量目录与备注）。

**V-01～V-05 实测（Spark Linux ARM64，rustc 1.100.1、LLVM 23.1.5，空载采样；日志与收据在 P）**

- V-01：release 制备器禁缓存首建/冷建 `v01-r1` 48.83s（收据 total 48.724s：Gen0 3.173s、A2R 6.464s、rustc+链接 38.760s）；跨进程重开 `v01-r2`/`v01-r3`/`final-r1` 0.20/0.20/0.20s，`total_ms` 192～197，`skipped_stages=["gen0-check","a2r-emit","rustc-link"]`，三段 0；命中轮 strace 只见 `rustc -vV`、`cc --version` 身份探针，无 `main.rs` 编译；冷建 strace 见实际 `rustc --edition 2021 -C debug-assertions=yes -C overflow-checks=yes main.rs -o …` 与 `cc → collect2 → ld`。Worker 真进程在命中轮与冷建轮分别得 14、257（证据摘要与本轮 `compile.manifest`/`tools.manifest` 一致）。`--cold` 重跑 Gen0/A2R/rustc，收据 `skipped_stages=[]`，Worker 仍得 14。开发配置对照 `v05-legacy-debug` 87.36s（Gen0 18.064、A2R 29.963、rustc 37.121、身份 1.072、工具 0.609）；开发命中轮此前实测 1.87s。
- V-02：临时在驱动报告追加 `aac.marker/1 gen1-prep-edit-marker`，dev/release Cargo 重编 4.57/3.57s，`v02-driver-r1` 新键未命中、预制 40.61s，直接运行新编译器报告实际含标记；恢复后 dev/release 重编 5.01/5.30s，`v02-restore-r1` 回原键命中 0.23s，报告无标记。`choices.at` 注释改动：recompile 4.50/3.61s、新键未命中、预制 39.94s；恢复后重编 4.49/3.58s、回原键命中 0.19s；第二编辑样本 `v05-edit-r2` 新键未命中 37.56s（rustc 27.904s）。运行库副本追加字节（`v02-runtime-r1` 36.27s，键 `802fa6c1…`）、制备器副本追加字节（`v02-preparer-r1` 38.35s，键 `975d308d…`）及输入模块/驱动改动均改变键并冷建，旧最终件未被消费。带 `-C opt-level=1` 的同键条目在 `v02-params-cache` 以 `compile.manifest effective rustc arguments mismatch` 拒用、隔离并重建（`v02-params-r1`），另由单测证明两种有效参数键不同。稳定增量关键未命中明复用：`rustc_link_ms` 38.760s → 26～30s；同一输入稳定增量产出编译器 `633af211…`（后续未命中/恢复一致），独立关增量冷建产出 `473066b7…`（ELF 第 25 字节布局不同），报告/ABC（`110ecfaf…`）/执行 14、257 一致。
- V-03：单独换同协议不同内容 Worker（`v03-worker-swap`，0.19s，worker 摘要 `ffa4091a…`）或 Bridge（`v03-bridge-swap`，0.17s，bridge 摘要 `b1fd235e…`）均命中并复用同一编译器字节，新 `tools.manifest` 更新摘要/协议且 `compiler_key` 不变；真 Worker 分别得 14，证据 `bridge_blake3` 对应替换后桥。错架构 Bridge、截断 Worker、全量替换协议标记 Worker 在 0.08/0.12/0.13s 拒绝且无输出目录；伪造编译器摘要被 Worker 在消费前报 `gen1.preparation` 拒绝，恢复清单后得 14；好工具重试命中（`v03-recover2`）。
- V-04：两进程同时争用空缓存同键，一进程未命中 48.54s，另一进程等待 47.962s 后命中 48.15s；仅 1 条目，两轮均 14。中断：构建中 kill -9 第一进程，无输出目录、无半套轮；旧锁按进程消失清理，第二进程重建 48.56s 并得 14；重开旧目录得 14，新目录重试 257，错误源 `missing_name` 报 `ERROR bind.unresolved`，再恢复 14。条目写入/轮发布失败注入由 `preparation_cache_failed_publish_preserves_previous_good_and_no_partial_round` 单测证明旧良品保留且无半套。
- V-05 配对（预制备器已构建；release 制备器）：冷建三次墙钟 48.83/48.54/48.56s（中位 48.56，范围 48.54～48.83），到首例（Worker 14）48.83+1.32=50.15s；无改动重开 0.20/0.20/0.23/0.19/0.20s（中位 0.20，范围 0.19～0.23），到首例 0.20+1.26=1.46s；单模块编辑两次 39.94/37.56s（中位 38.75，范围 37.56～39.94），到首例 37.56+0.52=38.08s（含 release Worker），Cargo 重编 dev 4.80s/release 4.84s 单列。原路径对照：debug 无缓存 87.36s（到首例 88.68s），release 无缓存同编辑 46.16s（Cargo 4.38s，到首例 46.68s），release 无缓存原输入 46.40s。目标：无改动 ≤1s 由优化制备器达标（开发制备器 1.87s 为差距）；A2R 路径单编辑 5～10s 与完整预制 ≤20s 未达，实测差距 28～33s，主因 rustc 27.9～38.4s 与 Gen0/A2R 9.8s，交 1449 综合评估，不按推算签收。Gen0 优化结论：保留独立 `cargo build --release --bin prepare-gen1`（不改进仓默认 profile），相对开发制备器冷建 87.36→48.54～48.83s、命中 1.87→0.19～0.23s；`include_str!` 重编计入开发总耗时 4.5～4.8s，未采用运行时读取。f7a5aa6031 后新缓存 `final2-cache` 复验：未命中 45.52s（当时另有 1 个他案进程）、命中 0.20s（key `ed2dc29a…`）、Worker 14。

**本次实际测试会话报告**

| 实际测试模块/范围 | 结果与执行/排除数 | 准备/构建 | 发现 | 测试 | 清理 | 总墙钟 |
|---|---|---|---:|---:|---:|---:|
| `cargo test --offline --locked -p ace-aac-gen1-conformance --lib preparation_cache -- --test-threads=1`（f7a5aa6031，缓存热） | 14 通过、0 失败、0 忽略；另 2 条按过滤器未选 | 0.16s（含为重编旧值 3.11s 的冷值另记 3.42s） | 含在命令 | 0.28s | 0 | 0.44s（冷编版 3.42s） |
| `cargo test --offline --locked -p ace-aac-gen1-conformance --features spark-integration --test spark_gen1 -- --test-threads=1`（`AAC1053_GEN1_DIR=P/final2-r2`，f7a5aa6031） | 3 通过、0 失败、0 忽略 | 4.25s | 含在命令 | 11.34s | 含在测试 | 15.59s |
| `cargo t ace-aac-gen1 ace-aac-bridge --prepare-only --out P/prep-final2` | 2 个 invocation 已准备 | 4.960s | 含在命令 | 未运行 | 含在命令 | 5.11s |
| `cargo t ace-aac-gen1 ace-aac-bridge --run-prepared P/prep-final2/prepared.json --out P/run-final2` | ace-aac-gen1 36 执行通过、0 失败、13 条件排除/跳过；ace-aac-bridge 11 执行通过、0 失败、0 排除 | 复用上轮 | 含在组内 | gen1 4.606s；bridge 1.237s；driver 5.878s | 含在命令 | 6.28s |
| V-01～V-05 显式隔离/集成 lane（P/scripts/run_worker.py、run_compile_report.py、strace、多进程等，见上节） | 全部判据通过；无 NOT_RUN；首败见下 | 各轮墙钟已在 V 节列出（含冷建 48.83s、编辑 37.56～40.61s、命中 0.17～0.23s） | 含在脚本 | Worker 首例 0.52～1.32s；编译报告直接运行见 V-02 | 各脚本删除临时工作目录；P 保留证据 | 分项见 V 节 |

**新增用例（均为 `preparation_cache` 库测试，dev/test profile；nextest 实测秒）**

| 新用例 ID | 判据 | profile | 实际秒 | 结果/10s 门 |
|---|---|---|---:|---|
| `preparation_cache::tests::preparation_cache_bad_tools_refuse_before_consumption_and_recover` | 错架构/截断/错协议在构建前拒、修复后恢复、工具摘要伪造被校 | test(dev) | 0.033 | 通过 |
| `preparation_cache::tests::preparation_cache_edit_invalidates_and_cold_rebuilds_same_path` | 输入编辑变键、恢复命中、强制冷建重跑各段 | test(dev) | 0.056 | 通过 |
| `preparation_cache::tests::preparation_cache_corrupt_entry_is_refused_rebuilds_and_records_evidence` | 坏条目/伪造清单摘要被拒、隔离并记据、重建可复用 | test(dev) | 0.063 | 通过 |
| `preparation_cache::tests::preparation_cache_incremental_key_isolates_tool_abi_options_tree_not_edits` | 增量键按工具/ABI/选项/专树隔离、源码编辑与输出位置不改变隔离键 | test(dev) | 0.005 | 通过 |
| `preparation_cache::tests::preparation_cache_key_covers_identity_and_ignores_output_locations` | 全字段键覆盖并剥离增量/输出位置 | test(dev) | 0.005 | 通过 |
| `preparation_cache::tests::preparation_cache_manifest_roundtrip_and_legacy_compat` | 新旧编译/工具清单往返与历史前缀、错协议拒绝 | test(dev) | 0.004 | 通过 |
| `preparation_cache::tests::preparation_cache_hit_reuses_compiler_skips_stages_and_rewrites_tools` | 命中不调构建闭包、三段 0、单换工具重写清单且复用编译器 | test(dev) | 0.029 | 通过 |
| `preparation_cache::tests::preparation_cache_concurrent_same_key_builds_once_and_both_get_complete_rounds` | 同键并发只构建一次、两轮均完整 | test(dev) | 0.101 | 通过 |
| `preparation_cache::tests::preparation_cache_failed_publish_preserves_previous_good_and_no_partial_round` | 条目写入/轮发布故障保旧良品且不发布半套 | test(dev) | 0.068 | 通过 |
| `preparation_cache::tests::preparation_cache_rejects_wrong_arch_truncated_and_corrupt_elf` | ARM64 ELF 头/程序段/节界校验拒绝错架构、截断、越界 | test(dev) | 0.004 | 通过 |
| `preparation_cache::tests::preparation_cache_other_codegen_args_do_not_reuse_final_artifact` | 同源原参数与 `opt-level=1` 键不同，错参数条目被拒并记据 | test(dev) | 0.028 | 通过 |
| `preparation_cache::tests::preparation_cache_receipt_records_stage_timing_and_incremental_policy` | 收据分段计时、后端/用途、增量策略与生效目录 | test(dev) | 0.024 | 通过 |
| `preparation_cache_policy_tests::preparation_cache_policy_rejects_conflicting_incremental_root` | 显式缓存根与增量环境变量冲突/相对路径拒绝 | test(dev) | 0.004 | 通过 |
| `preparation_cache_policy_tests::preparation_cache_policy_accepts_same_root_and_isolates_or_disables` | 同根接受、隔离键、`--cold`/legacy/相对忽略语义 | test(dev) | 0.005 | 通过 |

最大新用例 0.101s，均 ≤10s。显式 Spark 集成 3 例为既有用例（未新增），在 `P/final2-r2` 通过；固定组 `ace-aac-gen1` 的 13 条排除均为 Spark 下 `cfg_attr(ignore)` 的 Windows PE/外部 provider 及 gen-next 原 ignore 项，未计通过；`ace-aac-bridge` 无排除；`not_run=[]`。

**首败与修正**

- T-01 首次基线 `base-1`（85.304s）在工具目录阶段失败：`cargo build ... --bin gen1-worker --bin prepare-gen1` 的 `--bin` 过滤未构建 `ace-aac-bridge`，后单独 `cargo build -p ace-aac-bridge`（13.14s）；`base-2` 成功 86.713s。首轮 `spark_gen1` 因 shell `export P=...` 同命令展开错误指向 `/base-2` 失败（0 passed/3 failed，0.00s），改用独立 export 后 3/3 通过 11.38s。两处保留为执行首败。
- 首次 `cargo t` 未带 `--prepare-only`，仓库驱动报 `PREPARATION_REQUIRED`（0.35s），按现行固定组流程改为 prepare-only + run-prepared。
- 固定组首轮 `ace-aac-gen1` 1 失败 35 通过 13 skipped（0.077s）：`spark_refuses_foreign_machine_even_with_matching_digest` 构造历史 2 行 `compile.manifest`，新解析过早要求 `rustc_args` 行；`f7a5aa6031` 在解析层保留 2 行历史读取、缓存条目仍须新字段，重跑 36/36 通过、11/11 bridge 通过。V-03 坏协议首轮因 worker 二进制有 3 处 `gen1worker/1` 只替换一处仍命中，改为替换全部后拒绝。

**交接与待办**　T-01～T-04 及 AC-01/AC-02 的工作证据在 `plan-1447-dev@f7a5aa6031`；AC-01 的 A2R 控制路径编辑/完整预制目标差距与开发制备器命中差距已如实列出。待 T-05 独立 review（AC-03：从入口追到各阶段/磁盘/Worker、重做一次真实变更与损坏反控、核 SD-01/告警/格式/遗漏）与 T-06 merge（AC-04：冻结并集/批量回归到期、合入 `aace-dev`、发布 SD-01、更新 M4 第五批行与 Design 78 实测边界、归档与专树/材料清理）。

2026-12-24 · stage: review · PLAN-1447 r2 · scope: final（独立复审子代理，独立上下文，未参与实现）· reviewed commit `f7a5aa6031` · outcome: **needs_fix** · next: work / 有界修复。主体验收 AC-01/02 通过：独立重放命中 0.17s（key `ed2dc29a`）、坏参数缓存反控 46.70s 有 `cache_refusals`/`quarantined_entries` 并隔离重建、运行库副本改身份 37.15s 新键冷建，Worker 14/257；库测试 14/14 0.26s；`git diff --check` 退出 0；首败与记录核对。发现 F-01（medium，指南 §6 将增量/冷建摘要写成 sha256 且 P 无匹配、§1 并存早期 0.224s/54.5s 与最终样本）、F-02（medium，缓存条目 `receipt.json`/命中 `produced_by.timings.total_ms=0`，`publish_ms` 未含条目发布耗时）、F-03（low，命中路径第二次写收据失败未清理暂存）、F-04（low，`--cold` 不校验既有坏条目时不记录拒用，仅需指南边界说明）；另有极短替换窗口/陈旧锁竞争/链接子工具绑定等非阻塞备注。评审原文待聚焦复看通过后写入 `docs/reviews/plan-1447.md`。

2026-12-24 · stage: work · PLAN-1447 r2 · 有界修复 1 · 提交 `608b9b7b57` · F-01/F-02（及 F-03、F-04 说明）已修：指南 §1/§6 数值与收据/§9 统一并保留早期样本标注；`preparation_cache.rs` 在条目发布后计算最终 `total_ms` 并把条目发布耗时计入 `publish_ms`，在键锁内以同一最终字节更新条目 `receipt.json`，轮与条目收据一致；`restore_entry` 无旧备份时清除失败轮产生的新条目；命中第二次收据写失败清理暂存；补单测断言。验证：库过滤器 14/14（0.27s）；`spark_gen1` 3/3（11.52s，`final3-r2`）；固定组在 `prep-final3`/`run-final3` 重新准备 7.17s、运行 ace-aac-gen1 36 执行+13 排除/4.752s、ace-aac-bridge 11/0 排除/1.202s、`not_run=[]`（期间仅他案 cargo check/rustc，已记录）；真实冒烟 `final3-cache`：`final3-r1` 48.18s 未命中（key `cfa75ddb…`，entry receipt `total_ms=48010`、`publish_ms=54` 与轮收据逐项相同），`final3-r2` 0.25s 命中（`produced_by.timings` 同值），Worker 14；release 制备器 sha256 `14000745…`。T-01～T-04 保持完成，待独立复审聚焦复看。

2026-12-24 · stage: review · PLAN-1447 r2 · final focused re-review · reviewed commit `608b9b7b57` · outcome: **pass** · next: merge / T-06。初审 `needs_fix` 的 F-01～F-04 已在 `608b9b7b57` 关闭（指南摘要/样本统一、条目与轮收据计时一致并在键锁内同字节更新、命中第二次写失败清暂存、`--cold` 边界说明）；聚焦复看确认 14/14 库测试 0.48s、`final3` 收据与 Worker 14、`run-final3` 固定组 36/11 通过、`git diff --check` 干净、SD-01 与实装一致。正式复审见 [docs/reviews/plan-1447.md](../../reviews/plan-1447.md)。merge 闸门：按当前 `aace-dev@eef2784946` 变基/核映射、冻结复建与固定并集 `source_state==prepared_source_state`、合入、SD-01/路线/Design 78、归档清理。

### stage: merge · PLAN-1447 r2 · 2026-12-24 · outcome: pass · archived

- **提交与变基映射**：reviewed `608b9b7b57`（基 `aace-dev@59530ad224`）→ 变基至 `aace-dev@eef2784946` 后 reviewed commit `1d49876c011826614920320d0e1c810dcd09aa9a`。映射 `5479f6f67f→5d1eb9bcb7`（`!` 仅上游 1441 规范章节作上下文）、`f7a5aa6031→058ada44c9`（`=`）、`608b9b7b57→1d49876c01`（`=`）；`git diff 608b9b7b57 1d49876c01 -- docs/guides/gen1-preparation-cache.md tests/aac-gen1/src/{preparation_cache.rs,lib.rs,bin/prepare-gen1.rs}` 为空；`git diff --check eef2784946..1d49876c01` 退出 0；变更范围 5 文件 +3239/-31，无 `Cargo.toml`/`Cargo.lock` 或符号链接。
- **冻结复验（`1d49876c01`，清理前干净树）**：变基后重建 runtime-dev 0.16s、debug 工具 7.90s + bridge 8.23s、release 制备器 29.82s（sha256 `68980fa3c108…`；桥 `eb540663…`、worker `febfeb4c…`）。`P/frozen-r1` 未命中 46.74s（key `f3949bd9…`，收据 `total_ms=46625`：Gen0 3110/A2R 6317/rustc+链接 36922/校验发布 58）；`P/frozen-r2` 命中 0.19s（`total_ms=187`，`skipped_stages` 三段全 0，`produced_by.timings` 与条目收据一致），Worker 14（`compiler_blake3=633af211…`、ABC `110ecfaf…`）。库测试 `preparation_cache` 14/14 通过 0.29s；`spark_gen1` 3/3 通过 14.07s。固定组前置 `P/prep-frozen` 准备 11.644s；`P/run-frozen/results.json`：`gate_passed=true`、`source_state == prepared_source_state == 72df976aefc4006986b2ce51ab16e23b9828740d89363360c254805674d1c621`，ace-aac-gen1 36 执行通过/13 条件排除/5.145s，ace-aac-bridge 11/11/0 排除/1.267s，`not_run=[]`（准备前观测 1 个他案进程，未停止他案；结果与门通过）。独立复审已确认该冻结闸门与变基等价，pass 延续至 `1d49876c01`。
- **checkpoints**：`prepared`（Plan reviewed、独立复审 pass、SD-01/指南/冻结证据齐备）· `landed`（在专树 `git checkout aace-dev && git merge --ff-only plan-1447-dev`，`aace-dev` 由 `eef2784946` 严格 fast-forward 至 `1d49876c01`，`git rev-parse aace-dev == plan-1447-dev == 1d49876c01`）· `canonical_verified`（`docs/specs/auto-ac/aac-service-boundary.md` 的 PLAN-1447 节在交付提交，位于上游 1441 节后；`docs/guides/gen1-preparation-cache.md` 已交付；`docs/plans` 簿记外无缺失）· `archived`（本文件移至 `docs/plans/archive/1447-m4-aace-gen1-preparation-cache.md`，`status: archived`、`completion_kind: delivered`、6/6；`docs/reports/plan-1447.md`、`docs/reviews/plan-1447.md` 与链接、M4 第五批行、Design 78 实测边界已更新）· `cleaned`（专树 `~/.codex/worktrees/lang-1447/auto-lang` 33,029 文件/12,146,718,828 B/0 链接、分支 `plan-1447-dev`、组目录及 `~/autostack/plan-artifacts/plan-1447` 473,947 文件/9,061,998,540 B/0 链接已删除；`.retention/policy.json` 记录删除与归档摘要；无具名未闭 hold）。
- **范围与交接**：SD-01 已随合入发布；1449 可在 `aace-dev@1d49876c01` 新树复建，1447 未依赖 1448 工件；目标差距（编辑 5～10s、完整预制 ≤20s 未达；优化制备器无改动重开 ≤1s 达标）交 1449 综合评估。批量回归：`.last-batch-regression.json` 覆盖 1446，1447 非 10 倍数且 M4 未签收，不触发 `cargo t all`。正式交付见 [docs/reports/plan-1447.md](../../reports/plan-1447.md)、[docs/reviews/plan-1447.md](../../reviews/plan-1447.md)。
## 10. 待澄清事项

无待定开工条件。若稳定增量目录仍全量重编，由本案定位路径、嵌入输入与选项差异，记录命中边界。不能为追求数字省掉身份校验。
