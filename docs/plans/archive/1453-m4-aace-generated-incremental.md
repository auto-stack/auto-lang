---
plan_id: PLAN-1453
status: archived
completion_kind: delivered
feature_name: "M4 · 生成前端增量诊断与持久恢复"
author: [Codex]
created_at: 2026-12-24
updated_at: 2026-12-24
plan_revision: 1
priority: P1
depends_on: [PLAN-1437, PLAN-1444, PLAN-1451]
supersedes_spec_components: [docs/specs/auto-ac/aac-incremental-driver.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac]
current_step: 6
total_steps: 6
---

# [PLAN-1453] M4 · 生成前端增量诊断与持久恢复

## 0. 变更摘要

**P1 · 执行中，与 1452 并行。** 从上一步实际返回的增量状态继续编辑，核错误与修复、复用证据及重启后的身份准入。与 [1452](../1452-m4-aace-generated-replay.md) 并行。

## 1. 目标

同版生成包在每一步都应与独立冷解析给出一致的内容、诊断次序和原文位置。证明至少一个适用样本确实复用，拒绝错代写入，损坏后可恢复。

## 2. 架构方案

把连续编辑、声明复用、进程内热读和跨进程持久缓存分开观测。先验证源输入和编辑范围，再记录增量路径或冷建原因。持久层以先验证后发布的方式管理良品与新代。

## 3. 技术栈

Auto 生成前端、Rust 增量驱动、AV、独立原生缓存示例、ManagedStore。使用本案独立目录、同一生成器和稳定上下文。

## 4. 需求分析与背景调查

[Design 78 §2.3](../../design/78-v06-aace-and-product-architecture.md#m4-integration) · [M4 第六批](../../design/strategy/v06-m4-delivery-roadmap.md#remaining) · [规范总览](../../specs/overview.md) · [aac-incremental-driver](../../specs/auto-ac/aac-incremental-driver.md)

[1451](archive/1451-m4-aace-generator-relock.md) 已复审合入。先在本树复建同版包和独立 Config，核对通过后执行 T-01。`8472c2b47a` 的 `tests/aac-syntax/tests/m4/incremental.rs` 已有 Rust scalar、JSON 各 100 步，`v01_generated_scalar_chained_incremental_on_av` 有生成版 4 步。[1432](../../reports/plan-1432.md) 的 1096 错误与修复步复用数为零。`grammars/overlays/auto-config.at` 未声明复用，须核实际文法。原锁与 [Parser-027](../../../../auto-parser/docs/plans/archived/027-aace-incremental-diagnostics-and-host-output.md) 的词法诊断不同。另接 [1437](../../reports/plan-1437.md) 严格恢复和 [1444](../../reports/plan-1444.md) 缓存。

本案独占 `incremental.rs`、`tests/incremental/tests/{session_restore,store}.rs` 和必要的 `aac/store/frontend_cache.at`、`tests/aac-syntax/examples/m5-frontend-cache.rs`。在原模块内加测试。只读 1451 的包、锁和装配器，1452 的七类表、比较器与注册。不使用其他专树产物。

## 5. 详细设计

1. 明确每步的旧状态、编辑字节、实际受影响范围和期望。接 `chain_incremental`，当前步增量结果进入下一步，冷解析只作独立预期。记录真正复用、明确冷建、输入拒绝和恢复，不能用同一份新结果两次比较。对拒绝编辑保留上次有效快照。
2. 保留现有长序列，补生成版长序列与词法诊断变化。核保留前缀、重扫区、后缀偏移及顺序。分别验证可复用的未改声明和不得复用的受影响声明。若 Config 确无复用声明，明列文法证据和退回原因，另用适用正例验证非零复用。
3. 在独立进程验证严格恢复、同键重开、身份失配、损坏隔离、修复再命中。记录实际读写、拒绝原因、发布与代次。错误响应、超时、写入失败和重启后不得把无效结果作为最新良品。向 [1454](../1454-m4-aace-joint-signoff.md) 交重放输入、实际身份、分步对照和拒绝分类，更新 M4 与 1444 接入边界。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/aac-incremental-driver.md` | 从分立的编辑和恢复验证扩展到同版生成诊断、跨步复用与独立进程恢复分类 | 区分真实复用、冷建与拒绝 | AC-01、AC-02 |

## 6. 测试设计

以下均待实施。只在 Spark Linux ARM64 验收。单独预制 `AAC1053_GEN1_DIR`，记录程序、源码与 1451 配置身份。每个案例均另起冷建目录。

| 用例 | 入口与判据 | 验收 |
|---|---|---|
| V-01 | 重放 1096 与 Config 的有效编辑、错误、修复、再编辑。比较冷解析和生成增量的 token、CST、适用 AST、诊断、跨度和顺序。保留 Rust 两组 100 步及生成 4 步，新增同一生成配置的 100 步连续有效与错误混合编辑 | AC-01 |
| V-02 | 在旧错误前插入中文与 CRLF，保留前缀、移除重扫区错误、平移后缀，再制造新错误。核页边界、非法编辑范围和修复，旧诊断不得重复、遗漏或泄漏。强制把上一步替换成冷建或破坏后缀坐标，反控必须被检出 | AC-01 |
| V-03 | 同一未变输入重开后，真实见证适用声明被复用；只改依赖使相关声明失效。核 1096 的两次零值原因。禁用复用后输出仍相同，复用计数与路径检查必须识别差别 | AC-01 |
| V-04 | 经 `session_restore.rs`、`store.rs` 与 `m5-frontend-cache` 在新进程重开。分别改六轴之一、删前端身份、换包、损坏记录，拒绝热读并按既有策略隔离或冷建。移除身份比较的变异要被捕获。冷建修复后再重开命中 | AC-02 |
| V-05 | 中断新代写入、取消、坏编辑后旧快照可用，独立新进程能观察最近良品。恢复并再次修改，比较结果与重建一致且旧代不能覆盖新代 | AC-02 |

work、review 运行 `cargo test --offline --locked -p ace-aac-syntax-conformance --features portable-frontend --test portable_frontend m4::incremental`、`cargo test --offline --locked -p ace-aac-incremental-conformance --test session_restore --test store`、`cargo test --offline --locked -p ace-aac-syntax-conformance --example m5-frontend-cache`，按 1444 另跑真实新进程。完整组 `cargo t ace-aac ace-aac-incremental ace-aac-frontend ace-syntax`，涉及语义消费再补对应组。merge 复核冻结并集与未执行项。

## 7. 验收标准

- AC-01 · work · V-01～03 真实连续状态与独立冷建逐步一致，位置和顺序正确，复用、失效和冷建有独立证据。
- AC-02 · work · V-04、05 真实持久层拒绝、恢复、重开和发布不污染旧良品。
- AC-03 · review · 独立重放跨步错误、身份变异及一个全新路径的恢复；核 SD-01、格式、告警与遗漏。
- AC-04 · merge · 冻结报告明确哪些配置验证了增量、哪些退回冷建及原因，1454 能在独立目录复现。

## 8. 执行步骤

Spark 主检出 `master` 仅维护计划与路线。使用已从 `aace-dev@3282820921` 建立的 `plan-1453-dev` 专树 `~/.codex/worktrees/lang-1453/auto-lang`。登记 `P=~/autostack/plan-artifacts/plan-1453`，本案材料和外置缓存只写该目录，仓间依赖用真实同级检出，不建链接。每步按任务号登记进度，§9 留实际提交、命令、首败、复验、执行与排除数、耗时和未验项。

- [x] T-01 · work · 接 1451，冻结真实锁和文法，核 `incremental.rs`、`frontend_cache.at` 的复用条件与首次差异。V-01、03，AC-01。
- [x] T-02 · work · 接 T-01，在 `incremental.rs` 接生成版跨步状态与独立冷预期，补诊断和反例。V-01～03，AC-01。
- [x] T-03 · work · 接 T-02，在 `store.rs`、`session_restore.rs` 与缓存示例补跨进程恢复、错代和中断。V-04、05，AC-02。
- [x] T-04 · work · 接 T-03，按 §6 跑全案对照与固定组，交复用与退回分类。AC-01、02。
- [x] T-05 · review · 接 T-04，独立核跨步状态、冷预期与代际。AC-03。
- [x] T-06 · merge · 接 T-05 通过，核冻结并集和批次，合回 `aace-dev`，沉淀 SD-01、报告与路线，归档并守卫清理。AC-04。

## 9. 复审记录

2026-12-24 · stage: new · PLAN-1453 r1 · outcome: pass · next: 1451 交付且在新树可复建后 work / T-01。用户已同意 `master@a4c1d323e5` 的 M4 路线 r13 §1.1 五案范围，Spark 取号提交 `f55652e7c8`。本次为立案核对，未实施、未运行 §6。

2026-12-24 · 排期更新。`plan-1453-dev` 已从 `aace-dev@3282820921` 建树，含 1451 的 `9ed84a22fc` 和 1450 的事件入口。按 [1451 交接](../../reports/plan-1451.md) 以 `auto-parser@c72274ca65aeb6cad5f6ffbe3a600597f8321b4b` 在本树复建。1449 未合入时沿用 1406，独立准备 Gen1、编辑状态与缓存，不等 1449、1452 或 UI。已见本案专树 `tests/aac-syntax/tests/m4/incremental.rs` 的跨步编辑与冷建对照改动，以及本案材料目录的 T-02 试跑记录。当前 `executing` 0/6，T-01 的锁、文法及复建证据与 T-02 的验收结果待负责人回填。

2026-12-24 · stage: work · PLAN-1453 r1 · outcome: execution_done · next: review / T-05（AC-03）。

- **树与基线**：`~/.codex/worktrees/lang-1453/auto-lang`，`plan-1453-dev`，基线 `aace-dev@3282820921`。提交：`1530193f6d`（T-01/T-02 生成版跨步链）、`5855d9731c`（T-03 跨进程恢复、错代与中断）、`618d40d2c`（SD-01，docs-only）。重锁身份不变：`auto` 闭包 `3ee3c586…`、`auto-plain` `d433f370…`（与 [1451 报告](../../reports/plan-1451.md) 一致）。
- **范围**：`tests/aac-syntax/tests/m4/incremental.rs`（+10 用例）、`tests/incremental/tests/session_restore.rs`（+2 用例与子进程探针）、`tests/incremental/tests/store.rs`（+1）、`tests/incremental/support/frontend_cache_cases.at`（+`generation_sequence_report`）、`tests/aac-syntax/examples/m5-frontend-cache.rs`（宿主修复、钩子、变异体、+8 用例）、`docs/specs/auto-ac/aac-incremental-driver.md`（SD-01）。1451 的包、锁与装配器只读。
- **V-01～03（AC-01）**：生成版 100 步连续有效/错误/修复混合编辑，每步 token、CST、诊断与投影 AST 同独立冷解析一致，10 个错误步有诊断；路径与诊断数同 Rust 运行时。1096 删/补 `}` 两步为明确冷建（`fb=2`，Rust `NoConvergence`）；Config 单顶层声明、八配置 `rule_is_reuse=false`，走增量词法路径、候选 0。词法诊断前缀保留、后缀平移、重扫区删除/新增；跨 256/512 页界；越界与标量中间的编辑被拒；两类状态篡改与强制冷建对照均被识别。
- **V-04/05（AC-02）**：六轴、删身份、换包、损坏记录在独立工作进程拒绝并具名；损坏→隔离代冷建修复→下一进程命中成链；身份比较变异体在六轴记录上准入而真实闭包拒绝。新代写入中断（记录已入库、根与指针未切，退出码 70）后指针与旧代不变，新进程热读最近良品。持久 AV 会话以子进程严格恢复：四种坏身份记录具名拒绝后愈合；被拒编辑、过期候选、取消候选不替换最近良品，新进程观察到它并再编辑等于重建。
- **发现**：F-01 生成版 `parse_tokens_with_reuse` 每次至多嫁接一个前缀声明、尾部候选从不嫁接（1451 单步入口独立复现；Rust 同步复用 1/2/2/2/4/6，生成版 1/0/1/1/1/1），内容与冷解析一致，冻结实测值并交 Parser。F-02 缓存示例宿主原在冷建成功后无条件改写可见性指针，启动于旧代的晚到提交会把指针拉回；已改为“任务被交予指针且提交时指针未变”才切换（`stale_generation`/码 5），去掉该比较的变异核对复现回归。
- **限制**：生成版链驱动每步两次完整解析，a2x 默认预算 2^24 约 25 步耗尽，100 步用例显式 `A2X_RT_BUDGET=134217728`。原生闭包首次构建约 3.6 秒，故每例最多两个闭包。目标目录新旧由调用方保证，宿主不按路径判断。

§6 命令（Spark Linux ARM64，`rustc 1.100.1`，提交 `618d40d2c`，材料 `~/autostack/plan-artifacts/plan-1453`，日志 `logs/`）：

| 范围 | 结果 | 准备/耗时 |
|---|---|---|
| `cargo test --offline --locked -p ace-aac-syntax-conformance --features portable-frontend --test portable_frontend m4::incremental` | 17 通过、0 排除 | 冷缓存逐例 3.5～7.7 s；整组 4.5 s |
| `cargo test --offline --locked -p ace-aac-incremental-conformance --test session_restore --test store` | 12 + 12 通过 | 3.5 s + 17.2 s；新例 1.9 / 0.7 / 0.2 s |
| `cargo test … --example m5-frontend-cache`（`prepare --config auto`、`auto-plain` 后） | 23 通过 | 准备 10.2 s/包（含变异体）；整组 93.7 s |
| `cargo t ace-aac ace-aac-incremental ace-aac-frontend ace-syntax --run-prepared` | 全 PASS：28/0、41/0、143/3（既有 ignore）、180/0 | `prepare-gen1` 80.5 s（`AAC1053_GEN1_DIR=$P/gen1/run1`）；`--prepare-only` 34.4 s；执行 189 s（frontend 组 171 s） |

新用例（均 ≤10 s，含准备与清理）：

| 用例 | 行为与判据 | 实测 |
|---|---|---|
| `v01_generated_scalar_100_step_chained_mixed_edits` | 100 步链式状态对独立冷解析，路径同 Rust | 4.58 s |
| `v01_generated_replays_1096_and_config_with_reuse_causes` | 1096 两次冷建原因、Config 文法适用性 | 7.66 s |
| `v02_generated_lex_diags_prefix_rescan_suffix` | 前缀/重扫/后缀词法诊断与强制冷建对照 | 7.32 s |
| `v02_generated_edits_across_page_boundary_and_out_of_range` | 跨 256/512 页界、越界拒绝 | 7.30 s |
| `v02_generated_comparator_detects_corrupted_suffix_coordinates` | 后缀坐标篡改被检出 | 3.77 s |
| `v02_generated_comparator_detects_dropped_prior_diagnostic` | 丢弃旧诊断记录被检出 | 7.32 s |
| `v03_generated_reopen_and_invalidation_witnesses` | 同输入重开、单声明失效的候选集 | 7.40 s |
| `v03_generated_reuse_disabled_same_output_different_path` | 禁用复用：内容同、计数异 | 3.60 s |
| `v03_generated_error_declaration_not_offered_on_next_step` | 错误声明下一步不再候选 | 4.17 s |
| `v03_generated_graft_deficit_frozen_against_rust_runtime` | F-01 冻结表（1451 单步入口） | 3.51 s |
| `v04_new_process_{schema_profile_overlay,dialect_generator_artifact}_axes_refuse` | 六轴在独立进程拒绝并定轴 | 6.64 / 6.60 s |
| `v04_new_process_missing_identity_and_swapped_package_refuse` | 删身份、换包拒绝与准入对照 | 7.49 s |
| `v04_new_process_corrupt_record_then_repair_and_reopen_hits` | 损坏→隔离修复→下一进程命中 | 6.83 s |
| `v04_identity_comparison_mutation_is_caught` | 变异体准入、真实闭包拒绝 | 8.19 s |
| `v05_interrupted_generation_write_keeps_last_good_visible` | 中断后指针不动，新进程读良品 | 6.77 s |
| `v05_old_generation_publish_cannot_override_newer_visible` | 晚到旧代 `stale_generation` | 6.81 s |
| `v05_write_into_old_generation_stays_invisible` | 旧库写入不切换指针 | 6.88 s |
| `session_restore::v04_new_process_refuses_bad_identity_records_then_heals` | 子进程严格恢复四种坏记录 | 0.68 s |
| `session_restore::v05_new_process_observes_latest_good_and_restored_edit_matches_rebuild` | 子进程观察良品并再编辑 | 0.23 s |
| `store::v05_generation_sequence_publish_never_regresses_visible` | 守卫发布码代际次序 | 1.93 s |

未验：Windows/Aunix 与真实宿主接入（M8.5）；F-01 修复前的完整复用率。合并前由 merge 复核冻结并集与未执行项（AC-04）。

2026-12-24 · stage: review · PLAN-1453 r1 · outcome: needs_fix → 有界修复 1 · [独立复审](../reviews/plan-1453.md)（`reviewed_commit 618d40d2c`，复审提交 `d8d4db1678`）。F-01 新增区域 rustfmt 偏差、F-02 两个未用包装的 dead-code 告警、F-03 SD-01 方位词，三项均为机械项；验收实质无缺陷，复审者自行重放了指针守卫变异并实测新例冷缓存耗时。修复提交见专树 `plan-1453-dev` 最新提交；受影响复验 `session_restore`+`store` 12+12、缓存示例 23 通过，新例 6.6～8.2 s。next: 聚焦复审后 execution_done → reviewed。

2026-12-24 · stage: review · PLAN-1453 r1 · outcome: pass · 聚焦复审确认 F-01～F-03 关闭，无新发现（复审提交 `d81cdb1f8d`，`reviewed_commit e59506f680` 为修复提交；原复审 `49cc88410c` 保留）。

2026-12-24 · stage: merge · PLAN-1453 r1 · outcome: delivered · 变基到 `aace-dev@270b915e54`（含 1449），六个提交逐一等价（`git range-diff`）。落地提交 `50c8335565`、`4ad6191d87`、`86ae4d353e`、`49cc88410c`、`e59506f680`、`d81cdb1f8d`。严格 fast-forward `270b915e54` → `d81cdb1f8d4f70853cc8c8d5553ac8a8b8359316`。

变基后重跑（`AAC1053_GEN1_DIR=$P/gen1/run2`，日志 `logs/t06-*.log`）：`m4::incremental` 17 通过 4.9 s；`session_restore`+`store` 12+12 通过 3.6 s + 17.5 s；缓存示例 `prepare` 后 23 通过 93.9 s，身份 `3ee3c586…`/`d433f370…` 不变；`prepare-gen1` 93.7 s、`--prepare-only` 3.8 s；固定组并集全 PASS（`ace-aac` 28/0、`ace-aac-incremental` 41/0、`ace-aac-frontend` 143/3 既有 ignore、`ace-syntax` 180/0），`gate_passed=true`，`source_state == prepared_source_state == 87570aaa2fe3…`。AC-04：验证了增量路径的配置为 `scalar` 与 `config-document` 生成包；明确冷建为文末编辑（1096 两步）与工作进程里的损坏读/无库；未执行项为 Windows/Aunix 与真实宿主。[报告](../../reports/plan-1453.md) · [复审](../../reviews/plan-1453.md)。

2026-12-24 · stage: cleaned · 专树 `~/.codex/worktrees/lang-1453/auto-lang`（32,275 文件 / 10,536,314,870 B / 0 符号链接，clean，含于 `aace-dev@d81cdb1f8d`）已移除（2.4 s）；分支 `plan-1453-dev` 经祖先核验后删除，空组目录已移除。材料 `~/autostack/plan-artifacts/plan-1453`（178,868 文件 / 1,355,168,582 B / 0 符号链接）已删除（1.8 s）；命令、冻结表、对照与耗时已折叠于 §9、[报告](../../reports/plan-1453.md) 与[复审](../../reviews/plan-1453.md)；`.retention/policy.json` 登记删除与落地/归档提交，无具名 hold。

## 10. 待澄清事项

T-01 已区分：1096 是明确冷建，Config 是文法适用性；另发现生成器缺陷 F-01（声明嫁接亏损），交 Parser，修复组合重放前不以无条件冷建代替增量验收。锁与装配未发现问题。
