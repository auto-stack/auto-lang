---
plan_id: PLAN-1511
status: archived
feature_name: "M8 B1 · IDE/LSP 与增量编辑 AACE 净仓候选（M5PS/1、auto-ape、只读 auto-ui auto-lsp 与 ui290_v01 核验）"
author: [Antigravity]
created_at: 2026-12-27
updated_at: 2026-12-27
plan_revision: 1
priority: P1
depends_on: [PLAN-1507, PLAN-1508, PLAN-1510]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ape, auto-host-runtime, auto-ui/auto-lsp]
current_step: 6
total_steps: 6
---

# [PLAN-1511] M8 B1 · IDE/LSP 与增量编辑 AACE 净仓候选

## 0. 变更摘要

在 Batch 1 交付的生成式五模块全主体（`PLAN-1508`/`1509`）与脱 RACE 离线 SDK（`PLAN-1510`）基面上，在 Spark Linux ARM64 上完成 **IDE / LSP 与长驻增量编辑会话** 的净仓 AACE 候选实证：
1. 以最新 M8 生成式前端（`auto-parser@58dfaa8`）驱动 `M5PS/1` 长驻项目会话、UTF-16 诊断、增量编辑、同进程复开、取消/迟到/崩溃回收与零 RACE 回落；
2. 覆盖语言仓 `auto-ape` LSP/编辑会话路径与隔离只读 `auto-ui` detached worktree（`7628a783` / `master`，严禁触碰 `spark-desktop-parity`）下的 `auto-lsp`（UI-294 全部正反例 + 默认 RACE 零 AACE 调用对照），并对 M6 移交的 `ui290_v01`（PLAN-1482 前移拒控断言差额）作精确对照核销登记；
3. 交付可重放验收脚本 `scripts/m8_b1_lsp_verify.py`、快速自测 `scripts/test_m8_b1_lsp_verify.py`（`<= 10.000s`，零隐式构建）与文档 `docs/guides/m8-ide-lsp-candidate.md`。

## 1. 目标

1. 在最新 M8 基面上用最新生成式前端包制备并实跑长驻诊断/增量会话（`m5-host-session`、`m6_session_consumer`、`auto-ape` LSP 单元/集成测试、`ace-aac-incremental`），确认 UTF-16 诊断定位、增量修改更新、取消/迟到不覆新态与终态资源清零（`STATS sessions=0 results=0 holds=0 refs=0 rows=0 bytes=0`）；
2. 在完全隔离的只读 `auto-ui` detached worktree（运行后立即销毁，`leftover_worktrees = 0`）中对接本仓最新 M8 工具重跑 `auto-lsp`（UI-294 全套件 + 旧 `M4PC/1` + 默认 RACE 对照），验证显式 AACE 下零 RACE 回落、默认 RACE 下零 AACE 调用；
3. 对 `ui290_v01` 在最新 M8 生成式 `gen1` 下的精确行为（PLAN-1482 前移 `checked-failed` vs 旧 `checked-rejected`）复验取证并给出面向 M8.5 `auto-ui` 合并后的明确收口记录（严禁越权改动 `auto-ui` `spark-desktop-parity`）。

## 2. 架构方案

1. **`scripts/m8_b1_lsp_verify.py`**：
   - `--run --out "$P/m8-b1"`：统一使用当前提交制备 `M5PS/1` / `M4PC/1` 前端配置（基于最新 `auto-parser@58dfaa8` 锁件），串行运行：① 语言仓 `m5-host-session`、`verify-joint`、`m6_session_consumer`、`auto-ape` LSP 套件及增量编辑器诊断/重开测试；② 只读隔离 `auto-ui` detached worktree（`7628a783` + 同级只读挂载 `auto-lang`/`auto-parser`/`auto-down`/`auto-web`）的 `auto-lsp` 显式 AACE 与默认 RACE 对照及 `ui290_v01` 精确核验；运行结束强制 `git worktree remove --force` 并校验 `leftover_worktrees == 0`、`lingering_processes == 0`；
   - 输出结构化收据 `$P/m8-b1/b1-lsp-report.json`（`schema = "m8.b1-lsp-verify/1"`）。
2. **`scripts/test_m8_b1_lsp_verify.py`**（`<= 10.000s`，零隐式构建）：校验 `m8.b1-lsp-verify/1` Schema、负控（漏跑套件、资源未清零 `sessions>0`、残留 worktree `leftover_worktrees>0`、默认 RACE 误调用 AACE `zero_aace_invocations=false`、缺失 `ui290_v01` 登记）及 `docs/guides/m8-ide-lsp-candidate.md` 一致性。
3. **`docs/guides/m8-ide-lsp-candidate.md`**：记录 M8-B1 实测套件矩阵、UTF-16 诊断与增量重开证据、只读 `auto-ui` `auto-lsp` 对照、`ui290_v01` 核销台账与一键复验命令。

## 3. 技术栈

Spark Linux ARM64（`aarch64-unknown-linux-gnu`）、Python 3、Rust `auto-ape` / `auto-host-runtime` / `auto-lang-ace-host` / `ace-aac-syntax-conformance`、只读 `auto-ui@7628a783` detached worktree。严禁触碰 `time_shims.rs`、`aac/syntax/`、`auto-ui` 工作分支 `spark-desktop-parity` 及并行的 `PLAN-1512`～`1514` 写面。

## 4. 需求分析与背景调查

- [M8 专项路线图 §3](../design/strategy/v06-m8-delivery-roadmap.md#batch2) · [M8 候选台账](../guides/m8-candidate-inventory.md) · [M6 统一服务签收清单 `SVC-02`/`SVC-14`](../guides/m6-service-signoff-checklist.md) · [PLAN-1475 报告](../reports/plan-1475.md)
- M6 曾在旧前端锁件上验证 `auto-ui@7628a783` `auto-lsp`；M8 Batch 1 已切换至 `auto-parser@58dfaa8` 新锁件与生成式 `gen1`，必须在 M8 最新净仓基面上完整复证 IDE/LSP 增量编辑与跨仓隔离消费。

## 5. 详细设计

1. 复用 [scripts/m6_c3_joint_verify.py](../../scripts/m6_c3_joint_verify.py) 中久经验证的只读隔离 detached worktree 挂载模式（零符号链接、运行后必销毁），绝不污染主仓与兄弟仓。
2. 在 `scripts/m8_b1_lsp_verify.py` 串联语言仓 `auto-ape` LSP 测试、`m5-host-session`、`m6_session_consumer`、增量前端测试及只读 `auto-ui` `auto-lsp`（显式 AACE + 默认 RACE）与 `ui290_v01` 复核。
3. 如 `crates/auto-ape/` 已有 LSP 测试需要补充 M8 显式 AACE 诊断/会话校验且不引入任何 RACE 反向边，可做最小有界增补（不改写面外任何文件）。

### 规范增量

- **SD-1511-01**：目标文件 [docs/guides/m8-ide-lsp-candidate.md](../guides/m8-ide-lsp-candidate.md) 与 [docs/guides/m8-candidate-inventory.md](../guides/m8-candidate-inventory.md)。记录 M8 净仓基面（`auto-parser@58dfaa8` + `PLAN-1508`/`1509`/`1510`）下 IDE/LSP 与增量编辑会话的实证结果、零 RACE 回落与 `ui290_v01` 精确核销状态。关联 `AC-01`、`AC-02`、`AC-03`。

## 6. 测试设计

```bash
set -euo pipefail
P="$HOME/autostack/plan-artifacts/plan-1511"
mkdir -p "$P/tmp" "$P/m8-b1"
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" CARGO_BUILD_JOBS=4 RUSTC_WRAPPER="" CARGO_NET_OFFLINE=true

python3 -B scripts/m8_b1_lsp_verify.py --run --out "$P/m8-b1"
python3 -B scripts/test_m8_b1_lsp_verify.py
python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation
```

- V-01 / AC-01：`m5-host-session`（`21/21`）、`verify-joint`（`1/1`，`STATS sessions=0 results=0 holds=0 refs=0 rows=0 bytes=0`）、`m6_session_consumer`（`1/1`，零 RACE 依赖中性门面）、`auto-ape` LSP（`3/3`）与全量库测试（`40/40`）、`portable_frontend` `m4::incremental`（`17/17`）与 `m4::editor_diagnostics`（`23/23`，1 条旧手写机 `#[ignore]`）及 `default_race_m5_ace_impl`（`3/3`）在 Spark ARM64 实跑全绿（合计 `8` 套件 `109/109`，`lingering_processes = 0`）。
- V-02 / AC-02：隔离只读 `auto-ui@7628a783`（`$P/ro-ui-b1`，0 符号链接）`ui294_m6_lsp_session`（`8/8`）、`ui294_legacy_m4pc_ordinary`（`10/10`）、`ui294_legacy_m4pc_component`（`7/7`）、`ui294_default_race`（`8/8`，`zero_aace_invocations = true`）、`ui295_legacy_m4ce_siblings`（`9/9`）全绿（合计 `5` 套件 `42/42`）；`ui290_v01` 在 M8 生成式 `plan-1509/gen1-release`（`generated-auto-av`, `handwritten_syntax_files = 0`）下精确复证 `plan1482_hardened_refusal_delta`（前半段 line 189 PASS，后半段 line 206 命中 `PLAN-1482` `source.session.checked-failed: producer-manifest-refused`）；`leftover_worktrees = 0`，`auto-ui` `spark-desktop-parity@8909a68b72` 零触碰。
- V-03 / AC-03：`test_m8_b1_lsp_verify.py`（`11/11`，`<= 10.000s`，零隐式构建）全绿且覆盖全部负控与文档一致性校验，`aace-module-dependencies.py --check --check-m8-isolation` PASS（`violations = 0`）。收据落盘 `$HOME/autostack/plan-artifacts/plan-1511/m8-b1/b1-lsp-report.json`（Schema `m8.b1-lsp-verify/1`）。

## 7. 验收标准

- AC-01 · work：语言仓 IDE/LSP 与长驻增量编辑会话在 M8 生成式新基面上全绿，资源终态全 `0`、零泄漏进程。
- AC-02 · work：只读隔离 `auto-ui@7628a783` `auto-lsp` 全套件（显式 AACE + 默认 RACE）与 `ui290_v01` 实态复核完成，`leftover_worktrees=0`，不触碰 `spark-desktop-parity`。
- AC-03 · work：交付 `scripts/m8_b1_lsp_verify.py`、`scripts/test_m8_b1_lsp_verify.py`（`<= 10.000s`）与 `docs/guides/m8-ide-lsp-candidate.md`，`--check-m8-isolation` PASS。
- AC-04 · review / merge：独立复审在独立产物目录复跑核验通过，合入 `master`、发布报告并归档清理。

## 8. 执行步骤

- [x] T-01 · work · 核查 `auto-ape` LSP 现有测试、`m5-host-session` 与 `m6_c3_joint_verify.py` 只读 `auto-ui` 复验入口，锁定 M8-B1 套件清单与 `m8.b1-lsp-verify/1` Schema。
- [x] T-02 · work · 实现 `scripts/m8_b1_lsp_verify.py` 与 `scripts/test_m8_b1_lsp_verify.py`（零隐式构建负控自测 `<= 10.000s`）。
- [x] T-03 · work · 在 Spark Linux ARM64 实跑 `m8_b1_lsp_verify.py --run --out "$P/m8-b1"`，取证全部语言仓与只读 `auto-ui` `auto-lsp` + `ui290_v01` 实测结果。
- [x] T-04 · work · 编写 `docs/guides/m8-ide-lsp-candidate.md`，复核 `test_m8_b1_lsp_verify.py` 与 `--check-m8-isolation`，提交至专树 `plan-1511-dev`（worktree `~/.codex/worktrees/plan-1511`）。
- [x] T-05 · review · 独立复审复跑脚本与负控并确认 `leftover_worktrees=0`、`auto-ui` 零触碰，记录 `docs/reviews/plan-1511.md`。
- [x] T-06 · merge · 合入 `master`、落 `SD-1511-01`、同步路线图、发布报告并归档清理。（已合入 `master`，报告 [plan-1511.md](../reports/plan-1511.md)）

## 9. 复审记录

- 2026-12-27 · stage: new · PLAN-1511 r1 · outcome: pass · next: work（semantic baseline: `auto-lang@f9608acf78`, Batch 1 4/4 archived, authorized by user `/goal` + `启动实施`）。
- 2026-12-27 · stage: work · PLAN-1511 r1 · outcome: execution_done · next: review（worktree: `~/.codex/worktrees/plan-1511`, branch `plan-1511-dev`, base `master@f7943b9dbb`; Spark ARM64 `m8_b1_lsp_verify.py --run` PASS: lang `8` suites `109/109`, ro-ui@`7628a783` `5` suites `42/42`, `STATS sessions=0 results=0 holds=0 refs=0 rows=0 bytes=0`, `ui290_v01` = `plan1482_hardened_refusal_delta` on M8 `generated-auto-av` `gen1-release`, `zero_aace_invocations=true`, `leftover_worktrees=0`, `lingering_processes=0`, `auto-ui` `spark-desktop-parity@8909a68b72` untouched; `test_m8_b1_lsp_verify.py` `11/11` `<= 10.000s`; `aace-module-dependencies.py --check --check-m8-isolation` PASS）。
- 2026-12-27 · stage: review · PLAN-1511 r1 · outcome: pass · next: merge（`review_scope: final`, `reviewed_commit: c0de0e7593014df54d8a56df1346b80a07ce03fd`, `plan_revision: 1`, 独立产物目录 `$HOME/autostack/plan-artifacts/plan-1511/review-r1` 完整复跑 PASS：`265.149s`, lang `8` 套件 `109/109`, ro-ui@`7628a783` `5` 套件 `42/42`, `STATS sessions=0 results=0 holds=0 refs=0 rows=0 bytes=0`, `ui290_v01` = `plan1482_hardened_refusal_delta`, `zero_aace_invocations=true`, `leftover_worktrees=0`, `lingering_processes=0`, `auto-ui` `spark-desktop-parity@8909a68b72` 零触碰; `test_m8_b1_lsp_verify.py` `11/11` `0.001s <= 10.000s`; `--check-m8-isolation` PASS `violations=0`; 详见 [plan-1511.md](../reviews/plan-1511.md)）。

## 10. 待澄清事项

- 无阻断性待澄清事项；M8 全期不修改 `auto-ui` `spark-desktop-parity` 工作分支，`ui290_v01` 断言代码更新保持留交 `auto-ui` 自身合入后核销。
