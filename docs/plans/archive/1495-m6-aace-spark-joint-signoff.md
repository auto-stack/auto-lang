---
plan_id: PLAN-1495
status: archived
feature_name: "M6 C3 · Spark 联合冻结、统一签收清单与 v0.6-M6 收口"
author: [Antigravity]
created_at: 2026-12-26
updated_at: 2026-12-26
plan_revision: 1
priority: P0
depends_on: [PLAN-1493, PLAN-1494]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac, auto-abi, auto-av, auto-a2r, auto-ui]
current_step: 6
total_steps: 6
---

# [PLAN-1495] M6 C3 · Spark 联合冻结、统一签收清单与 v0.6-M6 收口

## 0. 变更摘要

在 C1（`PLAN-1493`）与 C2（`PLAN-1494`）合入 `master` 后，统一 `auto-lang`、`auto-ui`、`auto-parser`、`auto-man` 的采用提交、工具、配置、运行库与服务版本，重放必需项正反例、同源旧协议、默认 RACE 隔离与跨仓消费者（UI-294/295/296），完成独立复审、冻结受影响固定组并集与里程碑批次对账，发布 AAC/AAV/AA2R 共用的统一 M6 服务签收清单，同步 [M6 专项路线图](../design/strategy/v06-m6-delivery-roadmap.md)、[v0.6 总路线](../roadmap-v0.6.md) 与 [Design 78](../design/78-v06-aace-and-product-architecture.md)，并在本地创建附注标签 `v0.6-M6`（不推送）。

## 1. 目标

完成联合 M6 在 Spark Linux ARM64（`aarch64-unknown-linux-gnu`）的正式收口与向 M7（AAC、AAV、AA2R 完整自举）的完整交接。所有签收行均须有同版复验实证，未验或平台范围外项（Windows/Aunix/IDE/默认切换，归 M8.5；`L-04`、`L-06` A2C/`select` 等）诚实登记、绝不代签。

## 2. 架构方案

1. **统一冻结基面**：锁定 `auto-lang/master`、`auto-ui/master@7628a783`（只读核查，不触碰 `spark-desktop-parity`）、`auto-parser/main@1f0973b4`、`auto-man@030d9563`、`auto-down@ec81459`、`auto-web@f5ea253` 的精确提交与锁摘要。
2. **跨仓联合复验**：以统一后的 `auto-lang/master` 为唯一工具/库来源，在隔离临时目录复建并重放：
   - 语言仓核心正反例（1472 Gen1 1093 实链、1473 ABI 三端、1474 批量与 A2R L-05、1475/1476/1478 联合宿主与进程内派发、1477 F/T 查询服务、1479/1480 零 CRT 异步与 `CancelScope` 取消）
   - 跨仓 `auto-ui@7628a783` 三宿主（UI-294 LSP、UI-295 AGE、UI-296 组件）+ 原单次协议（`M4PC/1`/`M4CE/1`）+ 默认 RACE 隔离
3. **统一签收清单与总文档同步**：发布 `docs/guides/m6-service-signoff-checklist.md`（每行以“服务键 × 方向 × 消费方 × 目标”定位，填满 10 项必录字段），更新 `v06-m6-delivery-roadmap.md`、`docs/roadmap-v0.6.md`、`docs/design/78-v06-aace-and-product-architecture.md`、`docs/guides/m6-service-inventory.md`，运行独立复审、受影响固定组并集与里程碑 `fixed-tests.py all` 批次对账，归档后在本地打标 `v0.6-M6`（严禁 `git push`）。

## 3. 技术栈

Spark Linux ARM64（`aarch64-unknown-linux-gnu`），产品默认 RACE、AACE 显式启用、`aace-dev` 只读。

## 4. 需求分析与背景调查

[Design 78 §3](../design/78-v06-aace-and-product-architecture.md#ffi) · [v0.6 总路线](../roadmap-v0.6.md) · [M6 专项路线图 §4](../design/strategy/v06-m6-delivery-roadmap.md#exit) · [服务清单](../guides/m6-service-inventory.md) · [PLAN-1493](1493-m6-aace-workload-cost-comparison.md) · [PLAN-1494](1494-m6-aace-bootstrap-rehearsal.md)

## 5. 详细设计

1. 新增联合验证驱动 `scripts/m6_c3_joint_verify.py`，以冻结的统一 `auto-lang` 提交制备工具并逐项重放语言仓关键服务与跨仓 `auto-ui@7628a783`（经只读 detached worktree，绝不触碰 `auto-ui` 主检出）的 UI-294/295/296、旧协议及默认 RACE 隔离。
2. 撰写统一签收清单 `docs/guides/m6-service-signoff-checklist.md`，按 AAC、AAV、AA2R 三组件分列全部 `SVC-01`～`SVC-14` 行（每行含服务键 × 方向 × 消费方 × 目标、来源与版本、独立预期、首次结果、拒绝阶段、恢复后实读、资源终态、成本与预算、复审提交、未验/阻断与责任方）。
3. 同步更新 `v06-m6-delivery-roadmap.md`、`docs/roadmap-v0.6.md`、`docs/design/78-v06-aace-and-product-architecture.md` 与 `docs/guides/m6-service-inventory.md`。
4. 独立复审通过并合入 `master` 后，于主检出单实例运行里程碑 `fixed-tests.py all` 批次对账（更新 `.last-batch-regression.json`），归档并清理全部工作树与临时材料，在 `auto-lang` 创建本地附注标签 `v0.6-M6`（严禁 `git push`）。

## 6. 测试设计

- V-01 / AC-01：统一提交下语言仓核心服务正反例与 `aace-module-dependencies.py --check` 全部通过。
- V-02 / AC-02：统一提交下跨仓 `auto-ui@7628a783` UI-294（8/8）、UI-295（8/8）、UI-296（8/8）+ 旧协议 + 默认 RACE 隔离全部通过。
- V-03 / AC-03：冻结受影响固定组并集与里程碑单实例 `fixed-tests.py all` 批次对账完成且零 M6 新红。
- V-04 / AC-04：独立复审通过，统一签收清单与 Design 78 / 总路线 / M6 路线图全部同步，本地标签 `v0.6-M6` 指向最终归档提交。

## 7. 验收标准

- AC-01 · work：统一版本下的语言仓与跨仓三宿主联合重放全绿，默认 RACE 隔离不变。
- AC-02 · work：统一 AAC/AAV/AA2R 服务签收清单字段完整、诚实标注全部未验与 M8.5 边界。
- AC-03 · review：独立复审逐项核对提交、命令、计数、清单与跨仓证据通过。
- AC-04 · merge：冻结并集、里程碑批次对账、文档同步、归档清理与本地附注标签 `v0.6-M6` 全部完成（无推送）。

## 8. 执行步骤

- [x] T-01 work · 锁定 C1/C2 合入后的四仓统一提交与工具清单。
- [x] T-02 work · 实现并运行 `scripts/m6_c3_joint_verify.py` 完成语言仓与跨仓 `auto-ui@7628a783` 联合重放。
- [x] T-03 work · 编写统一签收清单 `docs/guides/m6-service-signoff-checklist.md` 并提交专树。
- [x] T-04 review · 同树独立复审全部证据、清单字段、未验边界与跨仓隔离。
- [x] T-05 merge · 冻结固定组并集、合回 `master`、同步总路线/M6 路线/Design 78/清单、发布报告与归档清理。
- [x] T-06 regress & tag · 主检出单实例运行里程碑 `fixed-tests.py all` 更新 `.last-batch-regression.json` 并创建本地附注标签 `v0.6-M6`。

## 9. 复审记录

- `stage: new` · `PLAN-1495 r1` · `outcome: pass` · `next: work`（待 C1 `1493` 与 C2 `1494` 合入后启动）。
- `stage: final` · `PLAN-1495 r1` · `reviewed_commit: 9c00c879a2`（复审提交 `4fabbae7cf`）· `outcome: pass` · [复审记录](../reviews/plan-1495.md) · [交付报告](../reports/plan-1495.md) · 本地附注标签 `v0.6-M6`。
