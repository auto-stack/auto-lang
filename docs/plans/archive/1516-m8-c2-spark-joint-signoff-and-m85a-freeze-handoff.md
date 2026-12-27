---
plan_id: PLAN-1516
status: archived
feature_name: "M8 C2 · M8 Spark 联合签收、性能对照、M8.5-A 迁移冻结清单与 v0.6-M8 阶段交付"
author: [Antigravity]
created_at: 2026-12-27
updated_at: 2026-12-27
plan_revision: 1
priority: P0
depends_on: [PLAN-1515]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac, auto-av, auto-a2r, auto-parser]
current_step: 6
total_steps: 6
---

# [PLAN-1516] M8 C2 · M8 Spark 联合签收、性能对照、M8.5-A 迁移冻结清单与 `v0.6-M8` 阶段交付

## 0. 变更摘要

作为联合 **M8（脱 RACE 净仓与 AACE Spark 全能力产品候选）** 的终章签收案，在 `PLAN-1507`～`1515`（9/10）全部独立复审归档之后，于 Spark Linux ARM64 上完成最终统一签收与 **M8.5-A** 交接：
1. 交付 `scripts/m8_c2_joint_signoff.py` 与 `scripts/test_m8_c2_joint_signoff.py`（`<= 10.000s`，零隐式构建）：统一复核 M8 全部 9 案快速门禁、`m8.candidate-manifest/1` 与 `m8.three-path-recovery/1` 校验、Spark ARM64 `debug` vs `release` 实测性能/体积对照（对照 M7 基线与 M6 C1 `OVER_BUDGET` 项实态）、盘上 5 份旧手写源码零删改证明及跨仓 **M8.5-A 迁移冻结清单**；
2. 编写唯一权威签收与交接文档 `docs/guides/m8-candidate-signoff-checklist.md`，同步回写 `docs/roadmap-v0.6.md`、`docs/design/78-v06-aace-and-product-architecture.md`、`docs/design/strategy/v06-m8-delivery-roadmap.md` 与 `auto-parser/docs/plans/022-aace-handwritten-frontend-retirement-and-true-bootstrap.md`（闭环 `[x] T-05` V-05，诚实保留 `[ ] T-06` 归 M8.5-E 物理删码）；
3. 完成独立 T-05 终审、合入归档、主线单实例里程碑 `python3 -B scripts/fixed-tests.py all` 回归对账并建立本地附注标签 **`v0.6-M8`**（保持产品默认 **RACE**、`aace-dev` 只读与盘上旧手写源码零删改，整洁交棒 **M8.5-A**）。

## 1. 目标

1. 在统一基面清理 `PLAN-1515` 披露的 `OBS-1515-01`（对 `aac/semantics/desugar_source.at` 超 16 MiB 单函数做零语义变更的辅助函数拆分，使 `master` 头 `prepare-gen1 --mode debug` 与 `gen-next` 均稳居冻结 `16 MiB` `MAX_VERIFY_ANALYSIS_BYTES` 内），并生成通过严格校验的最终 `m8.candidate-manifest/1`（`$P/m8-c2/candidate-manifest.json`）与跨仓 **M8.5-A 迁移冻结清单**（`$P/m8-c2/m85-migration-freeze-manifest.json`）；
2. 实测 M8 最终生成式全主体下的 Spark ARM64 `debug`（Direct AC / Cranelift）vs `release`（A2R / rustc-LLVM）冷暖制备、可执行体尺寸与 5 代表负载编译延迟，并与 M7 `PLAN-1506` 基线及 M6 C1 `OVER_BUDGET` 项逐项对照（诚实列账，绝不美化）；
3. 汇合 M8 全三批 10 案交付台账、RACE 对照与差额表、三路恢复手册、M8.5-A..E 交接红线与 M3.5 非首发 89 行 M8-后交接提示，写入 `docs/guides/m8-candidate-signoff-checklist.md`，同步更新全部路线图与 `Parser-022` T-05；
4. 独立复审通过并合入后，执行主线单实例里程碑 `fixed-tests.py all`（0 M8 新增红项），记录 `docs/plans/.last-batch-regression.json` 并本地打标 `v0.6-M8`（不提前推送）。

## 2. 架构方案

1. **`scripts/m8_c2_joint_signoff.py`**：
   - `--perf --out "$P/m8-c2"`：在最新 M8 生成式全主体基面实跑 `debug` vs `release` 冷/暖制备与 5 项代表负载编译延迟对照（复用 M7 `PLAN-1506` 同口径负载以保证可比性），验证两模式 ABC 逐字节 0-diff；
   - `--emit-freeze-manifests --out "$P/m8-c2"`：汇总跨仓冻结提交/锁/哈希（`auto-lang`、`auto-parser@58dfaa8`、`auto-ui`、`auto-man`、`auto-os`、5 应用仓）、Batch 1–3 全部收据摘要、生成最终 `candidate-manifest.json`（过 `m8_isolation_audit.py --validate-manifest`）与 `m85-migration-freeze-manifest.json`（含 RACE 对照、AACE 候选、允许保留服务白名单、差额表与三路恢复入口）；
   - `--all --out "$P/m8-c2"`：串联全部 M8 快速自测与隔离门禁（`test_m8_isolation_audit`、`test_m8_sdk_package`、`test_m8_b1`..`b4`、`test_m8_c1`、`aace-module-dependencies --check --check-m8-isolation`、`test_m7_baseline_audit`、`test_m7_c3_joint_verify`）+ `--perf` + `--emit-freeze-manifests` + 5 份盘上手写源码 SHA-256 零改动校验。
2. **`scripts/test_m8_c2_joint_signoff.py`**（`<= 10.000s`，零隐式构建）：校验 `m85-migration-freeze-manifest` Schema、跨文档一致性（`m8-candidate-signoff-checklist.md`、`v06-m8-delivery-roadmap.md`、`roadmap-v0.6.md`、`Design 78`、`Parser-022`）、篡改负控与 5 份手写源码盘上完好检查。
3. **`docs/guides/m8-candidate-signoff-checklist.md`**：M8 唯一权威联合签收与 M8.5-A 交接总文档。

## 3. 技术栈

Spark Linux ARM64（`aarch64-unknown-linux-gnu`）、Python 3、M8 全套脚本与测试框架、`auto-parser` 只读协同（仅在 T-06 同步回写 `Parser-022` T-05 状态并单独本地提交/打标 `v0.6-M8`）。严禁触碰 `time_shims.rs`、`aac/syntax/` 与 `auto-ui`/`auto-os` 工作分支。

## 4. 需求分析与背景调查

- [M8 专项路线图 §4–5](../design/strategy/v06-m8-delivery-roadmap.md#exit) · [M8.5 双轨验证与正式替换](../design/strategy/v06-m4-m13-platforms.md#m85) · [Design 78 §5](../design/78-v06-aace-and-product-architecture.md#cutover) · [M7 统一自举签收清单](../guides/m7-bootstrap-signoff-checklist.md) · [Parser-022](../../../auto-parser/docs/plans/022-aace-handwritten-frontend-retirement-and-true-bootstrap.md)
- 严格遵循 M8.5 入口定义：“用一份迁移清单记录语言、生成器、UI、系统和应用的确定提交、锁及哈希，列出 RACE 对照、AACE 候选、工具与种子、标准库、插件、目标 ABI、服务、用例和安装恢复方法。”

## 5. 详细设计

1. **`scripts/m8_c2_joint_signoff.py`**：输出 `$P/m8-c2/{perf-debug-vs-release.json,candidate-manifest.json,m85-migration-freeze-manifest.json,c2-joint-signoff-report.json}`。
2. **`scripts/test_m8_c2_joint_signoff.py`**：快速自测与跨文档一致性及篡改负控（`<= 10.000s`，零隐式构建）。
3. **文档同步清单**：`docs/guides/m8-candidate-signoff-checklist.md`、`docs/design/strategy/v06-m8-delivery-roadmap.md`、`docs/design/78-v06-aace-and-product-architecture.md`、`docs/roadmap-v0.6.md`、`auto-parser/docs/plans/022-aace-handwritten-frontend-retirement-and-true-bootstrap.md`（勾选 `[x] T-05`，保持 `[ ] T-06` 留 M8.5-E）。

### 规范增量

- **SD-1516-01**：目标文件 [docs/guides/m8-candidate-signoff-checklist.md](../guides/m8-candidate-signoff-checklist.md)、[Design 78 §5](../design/78-v06-aace-and-product-architecture.md#cutover) 与 [docs/roadmap-v0.6.md](../roadmap-v0.6.md#joint-m4-m13)。正式签收联合 M8（Spark Linux ARM64 脱 RACE 净仓与 AACE 全能力候选 `v0.6-M8`），冻结 M8.5-A 跨仓迁移清单，保持产品默认 RACE 与盘上旧手写源码零删改至 M8.5-E。关联 `AC-01`、`AC-02`、`AC-03`、`AC-04`。

## 6. 测试设计

```bash
set -euo pipefail
P="$HOME/autostack/plan-artifacts/plan-1516"
mkdir -p "$P/tmp" "$P/m8-c2"
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" CARGO_BUILD_JOBS=4 RUSTC_WRAPPER="" CARGO_NET_OFFLINE=true

python3 -B scripts/m8_c2_joint_signoff.py --all --out "$P/m8-c2"
python3 -B scripts/m8_isolation_audit.py --validate-manifest "$P/m8-c2/candidate-manifest.json"
python3 -B scripts/test_m8_c2_joint_signoff.py
python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation
```

- V-01 / AC-01：`--all` 全绿（`294.734s`，`c2-joint-signoff-report.json` `62d73521e3a95be7…`，`symlinks_in_out_dir = 0`），10/10 M8 & M7 快速门禁全绿（`8.191s`），`candidate-manifest.json`（`a5410c49fc8d3e02…`）通过 `m8_isolation_audit.py --validate-manifest`（0 violations），`plan-1515/m8-c1/three-path-recovery.json`（`83d2b79ed62ed99c…`）通过 `--validate-recovery`（0 violations），`aace-module-dependencies.py --check --check-m8-isolation` PASS（0 violations）。
- V-02 / AC-02：`OBS-1515-01` 闭环实证（无语义变更将 `aac/semantics/desugar_source.at::desugar_mut_params` 拆分为 4 辅助函数，`gen-next --target linux-arm64 --no-cache --compiler-entry` 完整编译 `s.abc` `7,128,066 B` / `objects=3,827` 全函数 `< 16,777,216 B`、`bridge_ms=3,859 ms`、0 `verify-memory` 错误、产出静态 `Gen2` ELF64 `14,373,000 B`；3 份 `PLAN-1509` 回归文件 39/39 PASS 含 `av.parity.1122.legacy-global` / `av.parity.1372.cross-call-finally-cleanup` / `lang.01_controls_090_while_loop_retest`）；Spark ARM64 `debug` vs `release` 实测（冷建 `59.504s` vs `93.955s`、暖命中 `0.150s` vs `0.156s`、`spark_gen1` 5/5 `20.061s` vs `16.277s`、5 负载中位数合计 `4,188.633ms` vs `32.715ms` `128.03×` 5/5 ABC 0-diff，较 M7 提速 `41.91%`/`65.45%`）；盘上 5/5 手写语法源码 SHA-256 零改动（`git diff aac/syntax/` 100% 为空）。
- V-03 / AC-03：`m85-migration-freeze-manifest.json`（`d334abe2a7960495…`，10 仓冻结、12 项允许 M6 服务、6 项 M6 C1 `OVER_BUDGET` 诚实列账、三路恢复摘要、M8.5-A..E 五站判据与 M3.5 非首发 89 行交接）、权威 `docs/guides/m8-candidate-signoff-checklist.md`、`v06-m8-delivery-roadmap.md`、`Design 78 §5` 与 `roadmap-v0.6.md` 同步一致，`test_m8_c2_joint_signoff.py` **10/10 PASS (`0.014s <= 10.000s`)**（`Parser-022` T-05 留 T-06 同步）。
- V-04 / AC-04：独立 T-05 终审通过、主线归档后执行单实例里程碑 `fixed-tests.py all`（0 M8 新增红项）并本地打标 `v0.6-M8`。

## 7. 验收标准

- AC-01 · work：M8 全部快速门禁、`m8.candidate-manifest/1`、`m8.three-path-recovery/1` 与 5 份盘上手写源码零改动证明全部通过。
- AC-02 · work：完成 M8 生成式全主体 Spark ARM64 `debug` vs `release` 实测性能对照与 M7/M6 C1 诚实对比。
- AC-03 · work：交付权威 [docs/guides/m8-candidate-signoff-checklist.md](../guides/m8-candidate-signoff-checklist.md) 与 M8.5-A 跨仓迁移冻结清单，同步全部路线图与 `Parser-022` T-05，`test_m8_c2_joint_signoff.py` `<= 10.000s` 全绿。
- AC-04 · review / merge：独立 T-05 终审 `pass`、合入归档、主线单实例里程碑 `fixed-tests.py all` 对账通过（0 M8 新增红项）并本地建立附注标签 `v0.6-M8`。

## 8. 执行步骤

- [x] T-01 · work · 接 `PLAN-1515` 归档基面，锁定 M8 10 案台账、跨仓冻结版本与 M8.5-A 迁移冻结清单 Schema，并零语义变更拆分 `aac/semantics/desugar_source.at::desugar_mut_params` 闭环 `OBS-1515-01`（`gen-next` `s.abc` `7,128,066 B` 全函数 `< 16,777,216 B`，39/39 `PLAN-1509` 回归抽检 PASS）。
- [x] T-02 · work · 实现 `scripts/m8_c2_joint_signoff.py` 与 `scripts/test_m8_c2_joint_signoff.py`（10/10 PASS，`0.014s <= 10.000s`，零隐式构建）。
- [x] T-03 · work · 在 Spark Linux ARM64 实跑 `m8_c2_joint_signoff.py --all --out "$P/m8-c2"`（`294.734s`），取证 10/10 快速门禁、`debug` vs `release` 实测（5/5 ABC 0-diff）、最终 `candidate-manifest.json`（0 违例）与 `m85-migration-freeze-manifest.json`（0 违例，10 仓冻结）。
- [x] T-04 · work · 编写 `docs/guides/m8-candidate-signoff-checklist.md`，同步 `v06-m8-delivery-roadmap.md`、`Design 78`、`roadmap-v0.6.md`，复核全部快速自测与 `git diff aac/syntax/` 为空并提交至专树 `plan-1516-dev`（worktree `~/.codex/worktrees/plan-1516`）。
- [x] T-05 · review · 独立终审复跑 `m8_c2_joint_signoff.py`、全部负控与跨文档一致性，记录 `docs/reviews/plan-1516.md`（2026-12-27 独立终审 `pass`，绑定 `07ac0b4a19`）。
- [x] T-06 · merge · 合入 `master`、同步 `auto-parser` `Parser-022` T-05、发布报告、归档清理、执行主线单实例里程碑 `fixed-tests.py all` 记录 `.last-batch-regression.json`，并在 `auto-lang` 与 `auto-parser` 建立本地附注标签 `v0.6-M8`。（已合入 `master`，报告 [plan-1516.md](../reports/plan-1516.md)）

## 9. 复审记录

- 2026-12-27 · stage: new · PLAN-1516 r1 · outcome: pass · next: 等待 `PLAN-1515` 归档后立即进入 work（semantic baseline: `auto-lang@3dff3d5705`）。
- 2026-12-27 · stage: work · PLAN-1516 r1 (`T-01`～`T-04` 完成，`execution_done`) · 在专树 `plan-1516-dev`（基面 `master@c2376ea489`）闭环 `OBS-1515-01`（`desugar_source.at` 零语义变更小拆分，`gen-next` `s.abc` `7,128,066 B` 全函数 `< 16,777,216 B`，`Gen2` `14,373,000 B`、`compiler-smoke` PASS、39/39 `PLAN-1509` 抽检 PASS），实跑 `m8_c2_joint_signoff.py --all --out "$P/m8-c2"`（`294.734s`，10/10 快速门禁、`debug` vs `release` 5/5 ABC 0-diff `4,188.633ms` vs `32.715ms` `128.03×`、`candidate-manifest.json` `a5410c49fc8d3e02…` 0 违例、`m85-migration-freeze-manifest.json` `d334abe2a7960495…` 0 违例、`three-path-recovery.json` 0 违例），交付 `docs/guides/m8-candidate-signoff-checklist.md` 并同步三份路线/架构文档，`test_m8_c2_joint_signoff.py` 10/10 PASS（`0.014s`）、`aace-module-dependencies.py --check --check-m8-isolation` PASS、`git diff aac/syntax/` 为空。移交独立 T-05 终审。
- 2026-12-27 · stage: review · PLAN-1516 r1 (`review_scope: final`, `reviewed_commit: 07ac0b4a19223c48ffc0acc89f76f730449a24c0`) · outcome: pass · affected: `AC-01`, `AC-02`, `AC-03`, `AC-04` (review), `SD-1516-01`, `T-05` · next: merge (`T-06`) · 独立复审落盘至 `$P/review-r1`（10/10 快速门禁、`debug` vs `release` 全绿且可执行体与 5/5 ABC 0-diff、`candidate-manifest.json` & `three-path-recovery.json` 0 违例、`test_m8_c2_joint_signoff.py` 10/10 `0.006s`、`aace-module-dependencies --check-m8-isolation` 0 违例、`OBS-1515-01` `s.abc` 0-diff 与 5/5 手写源码零改动）。详见 [PLAN-1516 独立终审](../reviews/plan-1516.md)。

## 10. 待澄清事项

- 无阻断性待澄清事项；本案仅建立本地附注标签 `v0.6-M8`，待用户确认后再推送远端。
