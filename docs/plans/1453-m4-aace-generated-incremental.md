---
plan_id: PLAN-1453
status: executing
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
current_step: 0
total_steps: 6
---

# [PLAN-1453] M4 · 生成前端增量诊断与持久恢复

## 0. 变更摘要

**P1 · 执行中，与 1452 并行。** 从上一步实际返回的增量状态继续编辑，核错误与修复、复用证据及重启后的身份准入。与 [1452](1452-m4-aace-generated-replay.md) 并行。

## 1. 目标

同版生成包在每一步都应与独立冷解析给出一致的内容、诊断次序和原文位置。证明至少一个适用样本确实复用，拒绝错代写入，损坏后可恢复。

## 2. 架构方案

把连续编辑、声明复用、进程内热读和跨进程持久缓存分开观测。先验证源输入和编辑范围，再记录增量路径或冷建原因。持久层以先验证后发布的方式管理良品与新代。

## 3. 技术栈

Auto 生成前端、Rust 增量驱动、AV、独立原生缓存示例、ManagedStore。使用本案独立目录、同一生成器和稳定上下文。

## 4. 需求分析与背景调查

[Design 78 §2.3](../design/78-v06-aace-and-product-architecture.md#m4-integration) · [M4 第六批](../design/strategy/v06-m4-delivery-roadmap.md#remaining) · [规范总览](../specs/overview.md) · [aac-incremental-driver](../specs/auto-ac/aac-incremental-driver.md)

[1451](archive/1451-m4-aace-generator-relock.md) 已复审合入。先在本树复建同版包和独立 Config，核对通过后执行 T-01。`8472c2b47a` 的 `tests/aac-syntax/tests/m4/incremental.rs` 已有 Rust scalar、JSON 各 100 步，`v01_generated_scalar_chained_incremental_on_av` 有生成版 4 步。[1432](../reports/plan-1432.md) 的 1096 错误与修复步复用数为零。`grammars/overlays/auto-config.at` 未声明复用，须核实际文法。原锁与 [Parser-027](../../../auto-parser/docs/plans/archived/027-aace-incremental-diagnostics-and-host-output.md) 的词法诊断不同。另接 [1437](../reports/plan-1437.md) 严格恢复和 [1444](../reports/plan-1444.md) 缓存。

本案独占 `incremental.rs`、`tests/incremental/tests/{session_restore,store}.rs` 和必要的 `aac/store/frontend_cache.at`、`tests/aac-syntax/examples/m5-frontend-cache.rs`。在原模块内加测试。只读 1451 的包、锁和装配器，1452 的七类表、比较器与注册。不使用其他专树产物。

## 5. 详细设计

1. 明确每步的旧状态、编辑字节、实际受影响范围和期望。接 `chain_incremental`，当前步增量结果进入下一步，冷解析只作独立预期。记录真正复用、明确冷建、输入拒绝和恢复，不能用同一份新结果两次比较。对拒绝编辑保留上次有效快照。
2. 保留现有长序列，补生成版长序列与词法诊断变化。核保留前缀、重扫区、后缀偏移及顺序。分别验证可复用的未改声明和不得复用的受影响声明。若 Config 确无复用声明，明列文法证据和退回原因，另用适用正例验证非零复用。
3. 在独立进程验证严格恢复、同键重开、身份失配、损坏隔离、修复再命中。记录实际读写、拒绝原因、发布与代次。错误响应、超时、写入失败和重启后不得把无效结果作为最新良品。向 [1454](1454-m4-aace-joint-signoff.md) 交重放输入、实际身份、分步对照和拒绝分类，更新 M4 与 1444 接入边界。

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

- [ ] T-01 · work · 接 1451，冻结真实锁和文法，核 `incremental.rs`、`frontend_cache.at` 的复用条件与首次差异。V-01、03，AC-01。
- [ ] T-02 · work · 接 T-01，在 `incremental.rs` 接生成版跨步状态与独立冷预期，补诊断和反例。V-01～03，AC-01。
- [ ] T-03 · work · 接 T-02，在 `store.rs`、`session_restore.rs` 与缓存示例补跨进程恢复、错代和中断。V-04、05，AC-02。
- [ ] T-04 · work · 接 T-03，按 §6 跑全案对照与固定组，交复用与退回分类。AC-01、02。
- [ ] T-05 · review · 接 T-04，独立核跨步状态、冷预期与代际。AC-03。
- [ ] T-06 · merge · 接 T-05 通过，核冻结并集和批次，合回 `aace-dev`，沉淀 SD-01、报告与路线，归档并守卫清理。AC-04。

## 9. 复审记录

2026-12-24 · stage: new · PLAN-1453 r1 · outcome: pass · next: 1451 交付且在新树可复建后 work / T-01。用户已同意 `master@a4c1d323e5` 的 M4 路线 r13 §1.1 五案范围，Spark 取号提交 `f55652e7c8`。本次为立案核对，未实施、未运行 §6。

2026-12-24 · 排期更新。`plan-1453-dev` 已从 `aace-dev@3282820921` 建树，含 1451 的 `9ed84a22fc` 和 1450 的事件入口。按 [1451 交接](../reports/plan-1451.md) 以 `auto-parser@c72274ca65aeb6cad5f6ffbe3a600597f8321b4b` 在本树复建。1449 未合入时沿用 1406，独立准备 Gen1、编辑状态与缓存，不等 1449、1452 或 UI。已见本案专树 `tests/aac-syntax/tests/m4/incremental.rs` 的跨步编辑与冷建对照改动，以及本案材料目录的 T-02 试跑记录。当前 `executing` 0/6，T-01 的锁、文法及复建证据与 T-02 的验收结果待负责人回填。

## 10. 待澄清事项

本案负责人在 T-01 区分 1096、Config 的零复用是文法适用性、明确退回还是实现缺陷。生成器缺陷交 Parser，锁或装配问题交语言仓负责人，在修复组合重放前不得以无条件冷建代替增量验收。
