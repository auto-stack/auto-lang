---
plan_id: PLAN-1496
status: archived
feature_name: "M7 A1 · M7 统一分母、Spark CL/CS 实测摸底、双清单与零回落守卫"
author: [Antigravity]
created_at: 2026-12-26
updated_at: 2026-12-26
plan_revision: 1
priority: P0
depends_on: [PLAN-1495]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac, auto-av, auto-a2r]
current_step: 6
total_steps: 6
---

# [PLAN-1496] M7 A1 · M7 统一分母、Spark CL/CS 实测摸底、双清单与零回落守卫

## 0. 变更摘要

承接已签收的 M6（`v0.6-M6` / [统一服务签收清单](../guides/m6-service-signoff-checklist.md)），为联合 M7（共享生成式前端 + AAC + AAV + AA2R 完整自举）在 Spark Linux ARM64 上建立单点事实台账 [m7-bootstrap-inventory.md](../guides/m7-bootstrap-inventory.md)、可重放摸底与守卫脚本 `scripts/m7_baseline_audit.py` 及快速自测 `scripts/test_m7_baseline_audit.py`，并扩展 `scripts/aace-module-dependencies.py` 支持 `aav/` 与 `aa2r/` 新模块根及零 RACE 回落静态检查。

## 1. 目标

在进入大面积自举实施前，用真实 Spark Linux ARM64 实测数据冻结 M7 的统一分母与起点：
1. 锁定 `language.suite.ad`、1338 内存安全样本、AMP 编译期样本与 AGE 受检事件样本的精确分母与 SHA-256；
2. 实跑当前 Spark ARM64 Gen1（`debug` / `release`）的 CL/CS 基线摸底，逐桶量化剩余 FAIL 与非 Python `named_gap`（定位 `M7-B2` 每一桶的精确行数与责任点，含 `D-1375-02` `fmod` 与 `D-M4-1454`）；
3. 冻结 [M7 双清单](../design/strategy/v06-m4-m13-platforms.md#m7)（`m7.host-manifest/1` 宿主清单与 `m7.target-manifest/1` 目标清单）及 `aav/`、`aa2r/` 目录/模块与零 RACE 回落审计规则。

## 2. 架构方案

1. **只读摸底与统计驱动 `scripts/m7_baseline_audit.py`**：
   - 解析 `crates/auto-lang/test/cases/language/language.suite.ad` 与 M4/M5/M6 冻结语料清单，输出精确分母 JSON；
   - 扫描 `aac/`（83 文件）、`aav/`（预留）、`aa2r/`（预留）与 `auto-parser/bootstrap/auto-parser-auto/`（只读）的模块拓扑、行数与 SHA-256；
   - 调用已制备的 Spark ARM64 `gen1` 实测关键 CL 采样/全量基线并分桶输出（`pass` / `fail` / `named_gap` / `ac_scope_python` / `adapter_error`），所有临时产物写入 `$P`，绝不污染源码树；
   - 产出并校验 `m7.host-manifest/1` 与 `m7.target-manifest/1` 双清单（宿主工具/种子/AA2R 快照信息 vs 目标对象/链接输入/运行库信息）。
2. **依赖与零回落守卫扩展**：在不破坏既有 L01–L04 检查的前提下，让 `scripts/aace-module-dependencies.py` 支持可选检验 `aav/` 与 `aa2r/` 模块树不得反向依赖手写 RACE 语义入口，确保 Batch 1–3 新增代码从第一行就受门禁保护。
3. **持久台账 `docs/guides/m7-bootstrap-inventory.md`**：记录冻结分母、Spark CL/CS 摸底表、AAC/AAV/AA2R M6 服务消费映射、双清单 Schema 与 Batch 1–3 依赖图。

## 3. 技术栈

Spark Linux ARM64（`aarch64-unknown-linux-gnu`）、Python 3、既有 `tests/aac-gen1` 工具与 `scripts/aace-module-dependencies.py`。保持默认 RACE、AACE 显式启用、`aace-dev` 只读，绝不触碰并行优化案 `1483`～`1492` 与用户未提交 WIP。

## 4. 需求分析与背景调查

- [M7 专项路线图](../design/strategy/v06-m7-delivery-roadmap.md) · [Design 78 §4](../design/78-v06-aace-and-product-architecture.md#bootstrap) · [Design 59](../design/59-aac-native-bootstrap-and-compiler-subject.md) · [M6 统一服务签收清单](../guides/m6-service-signoff-checklist.md) · [1143/1375 认证基线](../specs/auto-ac/aac-certification.md)
- 当前实盘观察（`auto-lang@5adf2b26a2`）：`aac/` 共 83 个 `.at` 文件（66,922 行）；`aav/` 与 `aa2r/` 均为 0 行；`tests/aac-gen1` 的 `gen-next.rs` 与 `certification.rs` 尚停留在 Windows PE（由 `PLAN-1497` 迁通 Spark ELF64）；最近一次全量 CL 数据是 Windows 上的 `PLAN-1375`（553 PASS / 50 FAIL / 149 named_gap），尚无 Spark Linux ARM64 实测基线。

## 5. 详细设计

1. **`scripts/m7_baseline_audit.py`**：
   - `--freeze-corpus --out "$P/corpus.json"`：扫描 `language.suite.ad`、1338 内存安全、AMP 与 AGE 语料并计算精确行数、文件数与 SHA-256。
   - `--run-spark-cl --out "$P/spark-cl"`：在 Spark ARM64 上以预制备 `gen1` 实测 CL 分母与代表/全量分桶（支持 `--limit` 调试与完整默认跑全量），严格校验 0 `adapter_error` 静默吞错，逐桶归类 `pass` / `fail` / `named_gap` / `ac_scope_python`。
   - `--emit-manifests --out "$P/manifests"`：生成并通过 Schema 校验 `m7.host-manifest/1` 与 `m7.target-manifest/1`。
2. **`scripts/test_m7_baseline_audit.py`**（`<= 10.000s`，零隐式构建）：覆盖语料解析、分桶守恒（`pass + fail + named_gap == required`）、双清单 Schema 必填字段与篡改拒绝负控、以及 `docs/guides/m7-bootstrap-inventory.md` 完整性校验。
3. **`docs/guides/m7-bootstrap-inventory.md`**：冻结 M7 统一分母、Spark CL/CS 实测分桶基线、双清单合同、AAC/AAV/AA2R 三组件目录与 M6 服务依赖映射、以及手写语法机待隔离四文件清单。

### 规范增量

本案为 M7 起步摸底、分母冻结与双清单基建，不改变既有已交付运行时/ABI 契约；无 current-state Spec 增量（后续随 `1497`～`1499` 及 Batch 2/3 按实交付登记 `SD-*`）。

## 6. 测试设计

```bash
set -euo pipefail
P="$HOME/autostack/plan-artifacts/plan-1496"
mkdir -p "$P/tmp" "$P/run"
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" CARGO_BUILD_JOBS=8
python3 -B scripts/m7_baseline_audit.py --all --out "$P/run"
python3 -B scripts/test_m7_baseline_audit.py
python3 -B scripts/aace-module-dependencies.py --check
```

- V-01 / AC-01：`--freeze-corpus` 精确枚举当前 `language.suite.ad` 全部文件与用例，分母与盘上实际文件逐项一致。
- V-02 / AC-02：`--run-spark-cl` 在 Spark ARM64 实跑 Gen1 产出真实分桶基线 JSON，无捏造数字，篡改 1 行计数或漏行被 `test_m7_baseline_audit.py` 拦截。
- V-03 / AC-03：双清单（`m7.host-manifest/1`、`m7.target-manifest/1`）Schema 校验及缺字段/跨目标混用负控全绿。
- V-04 / AC-04：`test_m7_baseline_audit.py` `<= 10.000s` 全绿，`aace-module-dependencies.py --check` PASS，独立复审复跑一致。

## 7. 验收标准

- AC-01 · work：Spark ARM64 M7 统一语料分母与 `aac/`/`auto-parser-auto` 模块基线精确冻结，零猜测数据。
- AC-02 · work：产出真实 Spark ARM64 Gen1 CL/CS 摸底分桶与 `docs/guides/m7-bootstrap-inventory.md`，明确 `M7-B2` 全部待清桶。
- AC-03 · work：冻结宿主/目标双清单 Schema 与零 RACE 回落守卫，`test_m7_baseline_audit.py` `<= 10.000s` 全绿。
- AC-04 · review / merge：独立复审验证全部实测数字、Schema 负控与文档一致，合入 `master`、发布报告并归档清理。

## 8. 执行步骤

- [x] T-01 work · 核 `language.suite.ad`、1338/AMP/AGE 语料与 `tests/aac-gen1` 现有 Spark Gen1 入口，冻结分母与双清单 Schema。
- [x] T-02 work · 实现 `scripts/m7_baseline_audit.py`、`scripts/test_m7_baseline_audit.py` 与 `aace-module-dependencies.py` M7 模块根守卫支持。
- [x] T-03 work · 在 Spark ARM64 实跑 `m7_baseline_audit.py --all --out "$P/run"` 获取真实 CL/CS 摸底并编写 `docs/guides/m7-bootstrap-inventory.md`。
- [x] T-04 work · 跑通 `test_m7_baseline_audit.py`（`<= 10s`）与 `aace-module-dependencies.py --check`，提交专树 `plan-1496-dev`（`.wt/lang-1496`）。
- [x] T-05 review · 同树独立复审全部脚本、负控、Spark 摸底数据与台账一致性，提交 `docs/reviews/plan-1496.md`。
- [x] T-06 merge · 变基复验，合回 `master`，发布 `docs/reports/plan-1496.md`，同步 M7 路线图并归档清理。

## 9. 复审记录

- `stage: new` · `PLAN-1496 r1` · `outcome: pass` · `next: work`（M6 `v0.6-M6` 已签收推送，立即启动）。
- `stage: final` · `PLAN-1496 r1` · `reviewed_commit: 9d1eb5cce6`（复审提交 `1de63fc898`）· `outcome: pass` · [复审记录](../reviews/plan-1496.md) · [交付报告](../reports/plan-1496.md)。

## 10. 待澄清事项

无阻断项；`67` 项 `AC-SCOPE-PYTHON` 继续沿 `PLAN-1164` 保留具名边界，不计入原生静态 ELF 必过分子。
