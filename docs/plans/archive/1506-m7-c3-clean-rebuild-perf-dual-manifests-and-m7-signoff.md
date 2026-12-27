---
plan_id: PLAN-1506
status: archived
feature_name: "M7 C3 · 无手写语法机干净重建、Debug vs Release 性能对照、双清单与 v0.6-M7 联合签收"
author: [Antigravity]
created_at: 2026-12-27
updated_at: 2026-12-27
plan_revision: 1
priority: P0
depends_on: [PLAN-1504, PLAN-1505]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac, auto-lang/auto-av, auto-lang/auto-a2r, auto-parser]
current_step: 6
total_steps: 6
---

# [PLAN-1506] M7 C3 · 无手写语法机干净重建、Debug vs Release 性能对照、双清单与 v0.6-M7 联合签收

## 0. 变更摘要

作为联合 **v0.6-M7（AACE 完整自举）** 的收官与联合签收计划，在 `PLAN-1504`（原生三代全闭环）与 `PLAN-1505`（AA2R 四组件无 Auto 种子离线 Rust 恢复）均归档之后，在 Spark Linux ARM64（`aarch64-unknown-linux-gnu`）上完成四项终验并签发本地里程碑标签 `v0.6-M7`：
1. **无手写语法机干净重建证明**：在隔离构建目录中**彻底剔除** 4 份手写语法机文件（`syntax_{program,lexer,parse,grammar_data}.at`）、`syntax_frontend.at` 与旧表构造器（主仓盘上源码原样保留供 RACE 参考，物理清理留 M8.5-E），清空全部构建缓存从零干净重建 AACE 默认生成式前端 + AAC + AAV + AA2R 闭包，重放语言/工程/故障恢复测试并实证零静默回落；
2. **Debug（Direct AC / Cranelift）vs Release（AA2R / rustc-LLVM）性能实测对照**：在 Spark ARM64 实测并发布编译耗时、可执行体尺寸、启动/执行耗时与三代固定点吞吐的诚实对照表；
3. **最终宿主/目标双清单与 M7 联合交接签收清单**：产出最终 `m7.host-manifest/1`（`aa2r_recovery_snapshot.state = "verified"`）与 `m7.target-manifest/1`，发布 `docs/guides/m7-bootstrap-signoff-checklist.md`，并同步更新 [v06-m7-delivery-roadmap.md](../design/strategy/v06-m7-delivery-roadmap.md)、[roadmap-v0.6.md](../roadmap-v0.6.md)、[Design 78](../design/78-v06-aace-and-product-architecture.md)、[m7-bootstrap-inventory.md](../guides/m7-bootstrap-inventory.md) 与 `auto-parser` [Parser-022](../../../auto-parser/docs/plans/022-aace-handwritten-frontend-retirement-and-true-bootstrap.md)；
4. **单实例里程碑全量回归与本地打标 `v0.6-M7`**：完成独立 T-05 终审、合入 `master`、在主检出单实例运行 `fixed-tests.py all` 并刷新 `docs/plans/.last-batch-regression.json`（0 M7 新增红项），随后在本地创建带注释标签 `v0.6-M7`（不执行 `git push`）。

## 1. 目标

完成联合 M7 全部退出判据并向 M8（脱 RACE 净仓与产品全能力候选）交付清晰、诚实、可复验的交接包，同时严格维持产品默认 **RACE**、AACE 显式启用、`aace-dev` 只读与 Windows/Aunix 跨端回签留 M8.5 的红线。

## 2. 架构方案

1. **无手写干净重建与综合校验脚本（`scripts/m7_c3_joint_verify.py` + `scripts/test_m7_c3_joint_verify.py`）**：
   - 在 `$AUTO_PLAN_ARTIFACTS/m7-c3/clean-tree/` 构造不含 `syntax_{program,lexer,parse,grammar_data}.at` 与 `syntax_frontend.at` 的隔离构建闭包，校验 0 份手写文件进入输入，清缓存干净重建并重放前端/语义/AAV/AA2R/故障恢复验证；
   - 采集 Spark ARM64 `debug`（Direct AC / Cranelift）vs `release`（AA2R / rustc-LLVM）真实性能样本（尺寸、构建/制备耗时、运行耗时）；
   - 生成并强校验最终 `m7.host-manifest/1`（`aa2r_recovery_snapshot.state = "verified"`）与 `m7.target-manifest/1`（沿用 `m7_baseline_audit.py` 跨目标混用负控）。
2. **统一签收文档与路线同步**：
   - 新增 `docs/guides/m7-bootstrap-signoff-checklist.md`（总览两条自举路径、三组件指标、42 条裁定边界 + `D-M7-B2-01..05` 8 条债务 + `67 AC-SCOPE-PYTHON` + 跨端留 M8.5 边界）；
   - 同步更新 `v06-m7-delivery-roadmap.md`、`roadmap-v0.6.md`、`78-v06-aace-and-product-architecture.md`、`m7-bootstrap-inventory.md` 与 `auto-parser/docs/plans/022-aace-handwritten-frontend-retirement-and-true-bootstrap.md`。

## 3. 技术栈

Spark Linux ARM64（`aarch64-unknown-linux-gnu`）、Python 3.12、`scripts/m7_baseline_audit.py`、`scripts/aace-module-dependencies.py`、`scripts/fixed-tests.py`。

## 4. 需求分析与背景调查

- [M7 专项路线图](../design/strategy/v06-m7-delivery-roadmap.md) · [PLAN-1495 M6 联合签收报告](../reports/plan-1495.md) · [PLAN-1504](../plans/1504-m7-c1-three-gen-generator-frontend-aac-certification.md) · [PLAN-1505](../plans/1505-m7-c2-full-aace-aa2r-zero-seed-offline-recovery.md)

## 5. 详细设计

1. 编写 `scripts/m7_c3_joint_verify.py` 与快速单测 `scripts/test_m7_c3_joint_verify.py`（`<= 10.000s`，零隐式构建，覆盖无手写剔除负控、性能表守恒、最终双清单校验与签收清单防篡改）。
2. 实跑无手写干净重建、Debug vs Release 性能实测与双清单产出，将真实数值写入 `docs/guides/m7-bootstrap-signoff-checklist.md` 与 `docs/reports/plan-1506.md`。
3. 同步更新总路线、Design 78、M7 路线图、M7 台账与 `auto-parser` `Parser-022`。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | add | `docs/guides/m7-bootstrap-signoff-checklist.md` | 新增联合 M7 Spark ARM64 统一自举签收清单（双路径证据、无手写干净重建、Debug vs Release 性能对照、最终双清单与 M8 交接边界） | 作为 M7 → M8 唯一权威交接台账 | AC-01, AC-02, AC-03 |
| SD-02 | modify | `docs/roadmap-v0.6.md` & `docs/design/78-v06-aace-and-product-architecture.md` | 更新 M7 状态为 Spark ARM64 联合签收完成（`v0.6-M7`），明确 M8 / M8.5 边界不变 | 保持总路线与顶层架构同步 | AC-03, AC-04 |

## 6. 测试设计

- V-01 / AC-01：无 4 份手写语法机文件的隔离闭包干净重建成功并通过前端/语义/AAV/AA2R/故障恢复重放。
- V-02 / AC-02：Spark ARM64 `debug` vs `release` 性能实测完成，最终 `m7.host-manifest/1`（`verified`）与 `m7.target-manifest/1` 跨目标负控全绿。
- V-03 / AC-03：`test_m7_c3_joint_verify.py`、`test_m7_baseline_audit.py`、`aace-module-dependencies.py --check` 全绿（均 `<= 10.000s`）。
- V-04 / AC-04：独立 T-05 终审通过，主检出单实例里程碑 `fixed-tests.py all` 完成对账（0 M7 新增红项）并更新 `.last-batch-regression.json`，本地打标 `v0.6-M7`。

## 7. 验收标准

- AC-01 · work：剔除 4 份手写文件与旧表构造器后的干净重建与故障恢复实证通过（主仓源码仍完好保留供 RACE）。
- AC-02 · work：Debug vs Release 真实性能对照与最终双清单（`verified`）发布并校验通过。
- AC-03 · work：统一 M7 签收清单、路线图、Design 78 与 `Parser-022` 同步完成，所有门禁脚本全绿。
- AC-04 · review / merge：独立复审通过，合入 `master`，单实例里程碑 `fixed-tests.py all` 达标并本地打标 `v0.6-M7`。

## 8. 执行步骤

- [x] T-01 work · 等待 `PLAN-1504` 与 `PLAN-1505` 归档，编写 `scripts/m7_c3_joint_verify.py` 与 `scripts/test_m7_c3_joint_verify.py`。
- [x] T-02 work · 实跑无手写语法机干净重建、故障恢复、Debug vs Release 性能对照与最终双清单生成。
- [x] T-03 work · 编写 `docs/guides/m7-bootstrap-signoff-checklist.md` 并同步 `v06-m7-delivery-roadmap.md`、`roadmap-v0.6.md`、`Design 78`、`m7-bootstrap-inventory.md` 与 `auto-parser` `Parser-022`。
- [x] T-04 work · 跑通全部校验单测与依赖守卫，提交专树 `plan-1506-dev`（`.wt/lang-1506`）。
- [x] T-05 review · 同树独立复审全部 M7 签收证据、防篡改与边界诚实性，提交 `docs/reviews/plan-1506.md`。
- [x] T-06 merge · 合回 `master`，单实例执行里程碑 `fixed-tests.py all` 并更新 `.last-batch-regression.json`，归档清理全部工作树并在本地创建注释标签 `v0.6-M7`。

## 9. 复审记录

- `stage: new` · `PLAN-1506 r1` · `outcome: pass` · `next: wait_deps (PLAN-1504, PLAN-1505)`。
- `stage: final` · `round: 1` · `PLAN-1506 r1` · `outcome: pass` · `reviewed_commit: 03d2b3efe6`（协同 `auto-parser@9387ff8745`，复审 `5dd28d17e1`）：独立核查无手写干净重建（80 文件 / 48/48 PASS）、Spark ARM64 `debug` vs `release` 实测数据与 `gcd_loop` 抽检、23 项提交/指标交叉核对、最终双清单与 5/5 跨目标负控、`test_m7_c3_joint_verify.py`（6/6）、`test_m7_baseline_audit.py`（13/13）与依赖守卫全绿；已合入 `master`、发布报告、完成单实例里程碑回归、归档清理并本地打标 `v0.6-M7`。

## 10. 待澄清事项

无阻断项；默认实现保持 **RACE**，`aace-dev` 只读，不主动 `git push`。
