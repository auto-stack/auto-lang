---
plan_id: PLAN-1603
status: drafting
feature_name: aace-cold-multicore-parallel-compile
author: [Antigravity]
created_at: 2027-01-02
updated_at: 2027-01-02
plan_revision: 1
priority: P0
depends_on: [PLAN-1602]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac/aac-service-boundary]
current_step: 0
total_steps: 6
---

# [PLAN-1603] Phase 4：冷编多核并行（默认并行解析 + 中端模块并行）与全链终验收口

## 0. 变更摘要

**r1 立项完成（2027-01-02，Phase 1–4 终章，紧接 PLAN-1602）。** 经过 Phase 1（运行时与 ARM64 直接调用）、Phase 2（紧凑 `List<int>` + 嵌套直读 + 原生层内联）和 Phase 3（AAC 整型 `kind_code` 分发与热循环）后，AACE 单线程冷编已大幅压入百秒以内；但 Spark 具备 10 颗 Cortex-X925 大核（共 20 核），冷编默认仍单核串行：
1. PLAN-1584 已在 `m8-aace-cli` 实证 `--parse-jobs 4` 将 Stage 1 解析提速 `3.07×`，但尚未设为冷编默认，且 `gen-next` 未接入有界并行解析；
2. PLAN-1585 已落地 `A-06` 模块导出接口与 `abc_link` 分片确定性链接（含全量 `verify_abc`/`verify_mir`），为中端按独立模块/批次并行降低冷编墙钟奠定了现成基础设施。

本案在严格保持**单核与多核产出 100% 逐字节一致（确定性归约顺序）**、**`--jobs 1` 显式串行回退**、**`Gen2 == Gen3` 零字节固定点**与**既有 `P90 ≤ 2000ms` 增量会话门禁零退化**的前提下，落地多核并行冷析与中端有界并行编译（配合 `aac-bridge` `N=4` 并行发射），并完成 Phase 1–4 全链三代自举与多路复验收口。

## 1. 目标

1. **Stage 1 解析默认有界多核并行**：在 `m8-aace-cli` 与 `gen-next` 的多模块冷编路径中按可用核数默认启用有界并行解析（如 `J = min(4..8, modules)`，保留 `--parse-jobs 1` / `--jobs 1` 串行回退），确保 `J=1` 与 `J=4/8` 产出 AST 与 `s.abc` 100% 逐字节一致；
2. **Stage 2 中端有界并行冷编**：基于 PLAN-1585 `l2_cache` / `abc_link` 的模块导出摘要与确定性分片链接（或模块分批并行求解 + 确定性合并），对多模块冷编实现跨核并行（含强连通分量保守串行与首错确定性剪枝），在 81 模块 `s-project` 上实证与 `J=1` 产出的 `s.abc` 100% 逐字节一致且通过全量 `verify_abc`/`verify_mir`；
3. **端到端冷编实测达标**：81 模块 `s-project` 全量冷编在 Spark 多核下较 PLAN-1602 单线程再降 **≥35%**（综合 Phase 0 基线降幅目标 **≥85% / ≥7×**，逼近 18–35 s 量级）；
4. **Phase 1–4 终章收口**：在最新 `master` 上完成三代冷建 `Gen2 == Gen3` 零字节固定点、`boot-1/2/3` 执行验证（`1128033384`、`MN-COLL live=0`）与 `m8-aace-cli session` `P90 ≤ 2000ms` 回归验证，保持默认 RACE 不变。

## 2. 架构方案

1. **有界并行解析默认化（`crates/auto-lang-ace-host` + `tests/aac-gen1/src/bin/gen-next`）**：
   - 复用 PLAN-1584 `AC1584P1` 隔离解析进程池，对模块数 `≥4` 的多模块冷编默认开启有界并发（上限受 CPU 核数与内存预算约束，如默认 `min(available_parallelism, 4..8)`，环境变量/CLI `--parse-jobs 1` 可强制串行）；
   - 严格保证任意并发度下写出顺序、错误首诊与最终 `s.abc` 逐字节一致。
2. **中端模块级有界并行编译（`crates/auto-lang-ace-host`）**：
   - 充分利用 PLAN-1585 已验证的 `l2_cache.rs` 模块边界与 `abc_link.rs` 确定性分片链接：
     - **Pass 1（导出界面）**：快速并行提取各模块导出签名与依赖图（DAG / SCC）；
     - **Pass 2（并行降级与分片发射）**：对无环或同层独立模块/分片（使用导出接口 stub 或并行子进程分片编译，每个子进程只对分配到的模块集合执行完整类型检查 + `core_hir` + MIR + ABC 发射）并发执行，所有工作进程带严格超时与取消清理（0 孤儿进程）；
     - **Pass 3（确定性合并与全量验证）**：由 `abc_link` 按规范模块序确定性链接所有分片为单一 `s.abc`，再运行全量 `verify_abc` + `verify_mir` 守门（任何分片缺失/错误/跨模块不变量违背立即 fail-closed 报错并按最小模块序报告首错）。
   - 若某些高度耦合/循环依赖项目（如存在大型 SCC）不适合完全拆片，自动按 SCC 粒度合并或回退单进程编译（fail-closed 保守策略，绝不牺牲语义正确性）。
3. **端到端冷编协同与终章复验**：将 Stage 1 并行解析 + Stage 2 并行中端 + PLAN-1489 Bridge `N=4` 并行发射全链路接通，验证全量 81 模块 `s-project` 冷编、三代 `Gen2 == Gen3` 零字节固定点、以及 PLAN-1586 常驻会话 `P90 ≤ 2000ms` 增量编辑无任何退化。

## 3. 技术栈

Spark Linux ARM64（20 核 / 10 Cortex-X925 大核）、Rust `auto-lang-ace-host`（`m8-aace-cli` / `l2_cache.rs` / `abc_link.rs` / `resident_session.rs`）、`ace-aac-bridge`、`gen-next`。

## 4. 需求分析与背景调查

[专项路线 §2/§4](../design/strategy/v06-ace-performance-roadmap.md#wave2) · [PLAN-1584 报告](../reports/plan-1584.md) · [PLAN-1585 报告](../reports/plan-1585.md) · [PLAN-1586 报告](../reports/plan-1586.md) · [PLAN-1522 报告](../reports/plan-1522.md)。

- PLAN-1584 已证实 81 模块解析 4 路并行提速 `3.07×`（`108.66 s → 35.40 s`）且 `s.abc` 逐字节一致。
- PLAN-1585 已证实 `abc_link` 分片链接 + 全量 `verify_abc`/`verify_mir` 仅需 `~361 ms`（覆盖 81 模块 6,424 符号、`8,362,455 B` ABC），且单模块局部重建可零字节精准合流。

## 5. 详细设计

1. **确定性与首错剪枝不变量**：无论并发度 `J=1 / 2 / 4 / 8`，最终产出的 `s.abc`、ELF 二进制与诊断输出（含首错模块与位置）必须 **100% 逐字节一致**；出现编译错、子进程崩溃或取消时立即终止其余在途任务并清理全部临时目录，确保 0 孤儿进程、0 半成品写入缓存。
2. **内存与并发界限**：依据 PLAN-1601 压缩后的单进程 RSS，设定默认并发上限 `J_default`（保证总进程树内存留足安全余量，避免 OOM 抖动），并记录 `J=1 / 2 / 4 / 8` 扩展曲线与进程树峰值 RSS。
3. **显式串行回退与增量兼容**：保留 `--jobs 1` / `--parse-jobs 1` / `--no-cache` 完整原路；确保 PLAN-1586 常驻会话增量编辑（4 模块与 81 模块 `P90 ≤ 2000ms`）不受影响。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/guides/m8-aace-cli-and-sdk.md` / `docs/guides/aace-native-cycle.md` | 记录 `m8-aace-cli` 与 `gen-next` 多核冷编并发参数（`--jobs` / `--parse-jobs` 默认有界并行与 `=1` 串行回退）及 Phase 1–4 实测基线 | 同步用户/运维文档与实际 CLI 默认行为 | AC-01～AC-05 |

## 6. 测试设计

| 用例 | 入口与反控 | 判定 |
|---|---|---|
| V-01 并发确定性与负控单测 | 多模块工程 `J=1 vs J=2 vs J=4` 对比 `s.abc`/ELF SHA-256；注入单模块语法错/类型错（确认按规范模块序报首错、0 脏缓存、0 孤儿进程）；循环依赖 SCC 保守合并/回退正反控 | 100% 逐字节一致，负控全绿，每例 `≤10 s` |
| V-02 受影响完整固定组 | `auto-lang-ace-host`、`ace-aac-bridge`、`ace-aac-gen1-conformance`、M8 隔离、`m8-aace-cli session`（验证 `P90 ≤ 2000ms` 无退化） | 全绿，0 回归 |
| V-03 81 模块多核扩展与三代自举固定点 | Spark 多核实测 `J=1 / 4 / 8` 81 模块 `s-project` 冷编墙钟与峰值 RSS；执行完整 `Gen1 -> Gen2 -> Gen3` 冷建与 `boot-1/2/3` 实跑 | `J=4/8` 产出与 `J=1` 逐字节一致、耗时较 PLAN-1602 单线程再降 **≥35%**；`Gen2 == Gen3` 0 字节固定点（`s.abc ≤ 8 MiB`、`boot exit=1128033384`、`MN-COLL live=0`） |

## 7. 验收标准

- **AC-01 · work**：完成默认有界并行解析与中端有界并行冷编实现，V-01 确定性与负控全绿。
- **AC-02 · work**：V-02 固定组、M8 隔离与常驻会话 `P90 ≤ 2000ms` 回归全绿。
- **AC-03 · work**：V-03 81 模块多核冷编较 PLAN-1602 再降 **≥35%**，且完整三代自举 `Gen2 == Gen3` 零字节固定点与 `boot` 实跑全通过。
- **AC-04 · review**：独立终审（核并发竞争、孤儿清理、首错顺序、零字节固定点与 `SD-01`），产出 `docs/reviews/plan-1603.md`（`verdict: pass`）。
- **AC-05 · merge**：合入 `master`，发布 `docs/reports/plan-1603.md` 与指南更新，更新路线并完成守卫清理。

## 8. 执行步骤

工作树：`/home/zpm/autostack/.wt/lang-1603/auto-lang`，分支：`plan-1603-dev`。

- [ ] T-01（work）：基于 PLAN-1602 合入后的 `master` 创建工作树并登记 `plan-artifacts/plan-1603`，审计 `s-project` 81 模块依赖图（DAG/SCC 结构）与 `l2_cache`/`abc_link` 并行切分边界。（AC-01）
- [ ] T-02（work，依赖 T-01）：接通 `m8-aace-cli` 与 `gen-next` 默认有界并行 Stage 1 解析（保留 `=1` 回退）并验证零字节一致。（AC-01）
- [ ] T-03（work，依赖 T-02）：实现中端模块/分片有界并行冷编与 `abc_link` 确定性合并 + 全量 `verify_abc`/`verify_mir` 守门 + 首错/取消/SCC 回退负控。（AC-01）
- [ ] T-04（work，依赖 T-03）：执行 V-01/V-02 完整固定组与常驻会话 `P90 ≤ 2000ms` 回归验证。（AC-02）
- [ ] T-05（work，依赖 T-04）：执行 V-03 81 模块 `J=1/4/8` 扩展实测与三代自举 `Gen2 == Gen3` 零字节固定点验证，提交证据至 §9。（AC-03）
- [ ] T-06（review → merge，依赖 T-05）：独立终审（`docs/reviews/plan-1603.md`）并合入 `master`、发布 `docs/reports/plan-1603.md` 与指南增量、归档与守卫清理。（AC-04, AC-05）

## 9. 复审记录

- `stage: new` | `plan: PLAN-1603 r1` | `outcome: pass` | `next: work (after PLAN-1602)` | 语义基线：`master@a17b145802` + Phase 0 实测报告。已获用户正式立项与 `/goal` 授权。

## 10. 待澄清事项

无阻断待澄清事项（81 模块 SCC 粒度与并发切分策略在 T-01 依赖图实测后固化）。
