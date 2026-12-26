---
plan_id: PLAN-1493
status: archived
feature_name: "M6 C1 · 冻结四类同工作量成本对照与预算实测"
author: [Antigravity]
created_at: 2026-12-26
updated_at: 2026-12-26
plan_revision: 1
priority: P0
depends_on: [PLAN-1468, PLAN-1472, PLAN-1473, PLAN-1474, PLAN-1475, PLAN-1476, PLAN-1477, PLAN-1478, PLAN-1479, PLAN-1480]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac, auto-abi, auto-av, auto-a2r]
current_step: 6
total_steps: 6
---

# [PLAN-1493] M6 C1 · 冻结四类同工作量成本对照与预算实测

## 0. 变更摘要

按 [M6 服务清单 §5](../guides/m6-service-inventory.md) 冻结的四类工作量（`W1-LARGE-EMIT`、`W2-COMPILE-CACHE`、`W3-GRAPHICS-BATCH`、`W4-LONG-HOST`），在 Spark Linux ARM64 上交付可复跑驱动 `scripts/m6_c1_workload_cost.py` 与完整对照文档 `docs/guides/m6-workload-cost-comparison.md`，先核输出与工作量等价，再分列调用数、批大小、延迟 P50/P90/max、吞吐、复制字节、峰值 RSS、存活量与释放及预算达标情况。

## 1. 目标

对 W1～W4 全部四类冻结输入，建立同工作量、先核结果再比成本的透明实测台账。所有结果基于真实制备工件与实际执行，严禁拿优化试验数据或未核对输出的空跑代替对照；超预算项与待确认门槛如实标注，绝不事后改门槛。

## 2. 架构方案

新增独立只读量测驱动 `scripts/m6_c1_workload_cost.py`（消费已制备工具与冻结输入，将全部临时输出写入 `$P`，不污染源码树）及 `docs/guides/m6-workload-cost-comparison.md`。所有四类对照均在运行前/中先验证独立结果判据（输出值、字节摘要、UTF-16 范围、终态零残留），再记录冷/暖重复次数、分段耗时、P50/P90/max、吞吐、复制字节、峰值 RSS（`/usr/bin/time -v` 或 `resource.getrusage`）与资源释放计数。

## 3. 技术栈

Spark Linux ARM64（`aarch64-unknown-linux-gnu`）、Python 3、Cargo dev/release 已制备二进制、`prepare-gen1`、`m5-frontend-cache`、`m6_bulk_bindings.py`、`m5-project-session`、`m4-project-check`、`m5-host-session`、`auto-lang-ace-host` `m6_inprocess_service`、`ace-av` `plan981_age_package_av`。保持产品默认 RACE，AACE 显式启用，`aace-dev` 只读。

## 4. 需求分析与背景调查

[M6 专项路线图 §4](../design/strategy/v06-m6-delivery-roadmap.md#exit) · [服务清单 §5](../guides/m6-service-inventory.md) · [PLAN-1474 报告](../reports/plan-1474.md) · [PLAN-1475 报告](../reports/plan-1475.md) · [PLAN-1476 报告](../reports/plan-1476.md)

- 首批 `PLAN-1468` 已冻结 `W1-LARGE-EMIT`、`W2-COMPILE-CACHE`、`W3-GRAPHICS-BATCH`、`W4-LONG-HOST` 四类输入、独立结果判据、必录维度与既有/建议预算。
- 第二批 12/12（语言仓 1472～1480 + `auto-ui/master@7628a783` UI-294～296）已全部归档，全部必需服务均已具备真实可运行路径。
- 本案不替代正式性能门禁 `cargo t ace-perf`，仅在 Spark ARM64 上交付 M6 C1 冻结同工作量成本对照与透明预算判定。

## 5. 详细设计

1. **`W1-LARGE-EMIT`（大模块发射）**：对比 `prepare-gen1 --mode debug`（Direct AC Cranelift）与 `--mode release`（A2R `opt-level=3`）冷建与无变暖重开（`>= 3` 轮），并对比 1093 同步 vs 含外部 FFI 发射（`m6-gen1-foreign-exec` 9/0/5）。先核 ELF64 AArch64 合法性与精确输出（`14/257/43/17` / `9/0/5`），记录冷/暖耗时、P50/P90/max、ELF 体积、峰值 RSS、临时文件归零与对 1449 基线的比值。
2. **`W2-COMPILE-CACHE`（工程冷暖编译与缓存）**：对比直接 Rust `ace-source-query` 与 AACE `m5-frontend-cache`（`auto` 与 `auto-plain` 两档）的冷建 1 次 + 独立进程暖命中 10 次 + 单文件失效 5 次。先核六轴匹配时 CST/AST 逐字节一致且改轴必 `hit=false`，记录冷/暖耗时、冷暖加速比、P50/P90/max、序列化复制字节、峰值 RSS 与存活页归零。
3. **`W3-GRAPHICS-BATCH`（图形帧批量提交）**：对比直接 Rust / AV（`plan981_age_package_av`、`m6_bulk_bindings` 3 元素 & 256 元素批量单次调用）与 Direct AC / A2R 三端同源批量调用。先核独立算术/状态机 oracle 与失败回滚，记录每批调用数（单批 1 次业务调用）、批大小、延迟 P50/P90/max、吞吐、复制字节、存活对象漂移（`0`）与退出释放余额。
4. **`W4-LONG-HOST`（长期宿主会话）**：在同源 `good → bad → repaired` 30 轮连续编辑上，对照单次 `M4PC/1`、长驻 `M5PS/1`（`m5-host-session` / `m6_session_consumer`）与进程内 `InProcessServiceHost`（`m6_inprocess_service` 60 次派发、0 外部子进程）。先核 UTF-16 范围、清空与保旧，再记录每轮 P50/P90/max、吞吐、进程启动数、RSS 增长、终态活实例/结果/持有/字节计数（严格归 `0`）。
5. **诚实预算判定与可重放产出**：输出结构化 JSON `$P/c1-report.json` 与持久文档 `docs/guides/m6-workload-cost-comparison.md`，逐项标明“已达标 / 超预算（附原因与后续优化归属）/ 建议门槛待确认”。

## 6. 测试设计

```bash
set -e
P="$HOME/autostack/plan-artifacts/plan-1493"
mkdir -p "$P/tmp"
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" CARGO_BUILD_JOBS=8
python3 -B scripts/m6_c1_workload_cost.py --prepare --out "$P/run"
python3 -B scripts/m6_c1_workload_cost.py --run --out "$P/run"
python3 -B scripts/test_m6_c1_workload_cost.py
```

- V-01 / AC-01：`W1-LARGE-EMIT` 与 `W2-COMPILE-CACHE` 输出等价校验先通过，再输出冷/暖/P50/P90/max/RSS/资源归零 JSON 与文档表。
- V-02 / AC-02：`W3-GRAPHICS-BATCH` 与 `W4-LONG-HOST` 输出等价校验先通过，记录批调用数、复制字节、30 轮 RSS 漂移与终态零残留。
- V-03 / AC-03：`scripts/test_m6_c1_workload_cost.py` 验证统计计算（P50/P90/max/吞吐）、输出等价失败必须阻断报告（篡改 1 处返回值或位置判 FAIL）与预算状态诚实分类。
- V-04 / AC-04：独立复审在空载主机复跑 `--run` 核实真实数据、等价性、零临时残留与文档数字一致。

## 7. 验收标准

- AC-01 · work：W1～W4 四类冻结工作量全部在 Spark ARM64 上完成先验等价再实测，零捏造数据。
- AC-02 · work：完整记录调用数、批大小、延迟 P50/P90/max、吞吐、复制字节、峰值 RSS、存活量与释放、冷暖、重复次数与预算状态。
- AC-03 · work：负控验证输出篡改阻断与统计函数正确性（`test_m6_c1_workload_cost.py` 全绿，`<= 10s`）。
- AC-04 · review / merge：独立复审复跑一致，报告 `docs/guides/m6-workload-cost-comparison.md` 与 `docs/reports/plan-1493.md` 落盘，归档清理。

## 8. 执行步骤

- [x] T-01 work · 核服务清单 §5 四类冻结输入与既有工具入口，固化制备与等价性断言。
- [x] T-02 work · 实现 `scripts/m6_c1_workload_cost.py` 与 `scripts/test_m6_c1_workload_cost.py` 覆盖 W1～W4 与输出篡改负控。
- [x] T-03 work · 在 Spark ARM64 实跑全部四类冻结对照，产出 `$P/run/c1-report.json` 并编写 `docs/guides/m6-workload-cost-comparison.md`。
- [x] T-04 work · 复核全部数字、预算诚实状态、资源归零与脚本自测，提交专树。
- [x] T-05 review · 同树独立复跑 `m6_c1_workload_cost.py` 与 `test_m6_c1_workload_cost.py`，核对全部等价断言、数字来源与无虚报。
- [x] T-06 merge · 冻结复验，合回 `master`，发布报告、更新路线图与清单、归档清理。

## 9. 复审记录

- `stage: new` · `PLAN-1493 r1` · `outcome: pass` · `next: work`。
- `stage: final` · `PLAN-1493 r1` · `reviewed_commit: b48c040355`（变基合入 `3afb522a7b` / `eb4312d284`）· `outcome: pass` · [复审记录](../reviews/plan-1493.md) · [交付报告](../reports/plan-1493.md)。
