---
plan_id: PLAN-1514
status: archived
feature_name: "M8 B4 · 脱 RACE 净仓下的 1338 内存安全、AMP 持久化/故障恢复与 ROS2 ForeignView 重放"
author: [Antigravity]
created_at: 2026-12-27
updated_at: 2026-12-27
plan_revision: 1
priority: P1
depends_on: [PLAN-1507, PLAN-1508, PLAN-1509, PLAN-1510]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac, auto-av, auto-a2r, auto-host-runtime]
current_step: 6
total_steps: 6
---

# [PLAN-1514] M8 B4 · 脱 RACE 净仓下的 1338 内存安全、AMP 持久化/故障恢复与 ROS2 `ForeignView` 重放

## 0. 变更摘要

按 [Design 78 §6](../design/78-v06-aace-and-product-architecture.md#safety-amp) 要求，在完全隔离手写 RACE 的 M8 净仓 AACE 候选（`PLAN-1508` 生成式前端 + `PLAN-1509` 静态清债 + `PLAN-1510` 离线 SDK）上，统一重放并取证三项关键可靠性与互操作承诺：
1. **PLAN-1338 内存安全（P0/P1）跨三组件（`aac` / `aav` / `aa2r`）净仓重放**：验证所有权移动、重初始化、错误合流、异常 `try/catch/finally` 清理、恰好一次最后释放（`live_allocs=0`、`drops==created`）以及编译期 `use-after-move` / 借用逃逸 / 不可变写拒控（0 误接受）+ 既有 21/21 宿主与执行层对照；
2. **AMP 持久化、故障恢复与真 `aav` CTE 隔离重放**：按 Design 59 严格区分静态展开、缓存命中与真 `aav` CTE 执行，验证 `cte.foreign-forbidden`（`EXTERNAL_CALLS=0`）、跨进程冻结/持久化产物恢复、注入损坏/撤权故障恢复与恰好一次资源回收（`ace-source-cte` 57/57 + 纯 Auto `aav` CTE + `evaluation-macros` 26/26）；
3. **ROS2 既有 `ForeignView` 兼容性复核**：按 [roadmap-v0.6.md](../roadmap-v0.6.md) 要求，在 M8 基面上重放 `p1007_foreign_views` 7/7 及 M6 FFI RAII（`created=6/drops=6/live=0`），诚实登记 ROS2 实板与新 IPC 仍归 ROS2 专项 / M13。

## 1. 目标

1. 在仓外隔离目录仅使用 M8 净仓 SDK（`m8-aace-cli --ace-impl=auto`，`race_invocations=0`、`project_rs_invocations=0`），对一组代表性 1338 内存安全正反例（P0 移动/重初始化/借用拒绝、P1 `try/catch/finally` 异常清理与 RAII 最后释放）分别在 `aac`（静态 ELF64）、`aav`（纯 Auto 字节码执行器）、`aa2r`（纯 Auto 离线 Rust）三端实跑并核对 `live=0` 与 0 误接受；
2. 在同一净仓环境实证 AMP 三路径区分（静态展开 vs 缓存命中 vs 真 `aav` 执行）、跨进程持久化与崩溃/篡改恢复、`cte.foreign-forbidden`（`EXTERNAL_CALLS=0`）及既有 `ace-source-cte` 57/57 + 1338 21/21 + ROS2 `p1007_foreign_views` 7/7；
3. 交付 `scripts/m8_b4_safety_amp_verify.py`、快速负控自测 `scripts/test_m8_b4_safety_amp_verify.py`（`<= 10.000s`，零隐式构建）与权威文档 `docs/guides/m8-safety-amp-recovery-replay.md`（为 Batch 3 `M8-C1` 三路恢复重放提供统一样本集）。

## 2. 架构方案

1. **`scripts/m8_b4_safety_amp_verify.py`**：
   - `--run --out "$P/m8-b4"`：
     * 阶段 1（脱 RACE 净仓三端 1338 样本重放）：在仓外隔离目录以 `m8-aace-cli --ace-impl=auto` 分别在 `aac`（`build --verify-run`）、`aav`（`run`）、`aa2r`（`emit-rust --cargo-build-and-run`）执行 P0 合法移动/重初始化、P1 异常 `try/catch/finally` 清理与资源释放样本，并在 `check` 阶段注入 P0 非法 `use-after-move`、借用逃逸、不可变写负控（全部必须编译期拒绝，0 误接受，全程 `race_invocations=0`、`project_rs_invocations=0`）；
     * 阶段 2（脱 RACE 净仓 AMP 持久化与故障恢复重放）：实跑纯 Auto `aav` CTE（`m7_aav_full_diff` 含 `cte.foreign-forbidden` `EXTERNAL_CALLS=0`）、跨进程缓存命中 vs 修改源码失效重算 vs 篡改缓存文件 fail-closed 恢复重算、`ace-source-cte` 57/57 与 1338 21/21；
     * 阶段 3（ROS2 `ForeignView` 与 M6 FFI RAII 兼容性复核）：重跑 `p1007_foreign_views` 7/7 与 `m7_aa2r_full_diff`（含 M6 FFI RAII `created=6/drops=6/live=0`）；
   - 输出结构化收据 `$P/m8-b4/b4-safety-amp-report.json`（`schema = "m8.b4-safety-amp/1"`），供 `M8-C1` 三路恢复直接复用同一批样本 ID 与预期。
2. **`scripts/test_m8_b4_safety_amp_verify.py`**（`<= 10.000s`，零隐式构建）：校验 `m8.b4-safety-amp/1` Schema、负控（编译期误接受 `false_accepts>0`、资源泄漏 `live_allocs>0`、CT 外部调用 `external_calls>0`、RACE 回落 `race_invocations>0`、缺失 ROS2 边界说明）及 `docs/guides/m8-safety-amp-recovery-replay.md` 一致性。
3. **`docs/guides/m8-safety-amp-recovery-replay.md`**：记录脱 RACE 净仓下 1338、AMP 持久化/恢复与 ROS2 `ForeignView` 完整实测矩阵、可复用样本 ID 与 `M8-C1` 交接说明。

## 3. 技术栈

Spark Linux ARM64（`aarch64-unknown-linux-gnu`）、Python 3、M8 离线 SDK（`PLAN-1510`）、`m8-aace-cli`、既有 Rust 测试（1338 21/21、`ace-source-cte` 57/57、`p1007_foreign_views` 7/7、`m7_aav_full_diff`、`m7_aa2r_full_diff`）。严禁触碰 `time_shims.rs`、`aac/syntax/` 或并行案 `1511`/`1512`/`1513` 写面。

## 4. 需求分析与背景调查

- [Design 78 §6 内存安全与 AMP 跨代验收](../design/78-v06-aace-and-product-architecture.md#safety-amp) · [M8 专项路线图 §3](../design/strategy/v06-m8-delivery-roadmap.md#batch2) · [M6 统一服务签收清单 `SVC-07`/`SVC-09`](../guides/m6-service-signoff-checklist.md) · [PLAN-1509 报告](../reports/plan-1509.md)
- Design 78 §6 明确要求：“M8 隔离手写 RACE 后复验产品的持久化、失败恢复和资源回收。三条恢复路径抵达同一目标版本后重放样本。”本案先在净仓候选上冻结并实跑该样本集，再交由 `M8-C1` 在三条恢复路径上逐路重放。

## 5. 详细设计

1. **`scripts/m8_b4_safety_amp_verify.py`**：冻结稳定样本 ID（`s1338_move_reinit`、`s1338_try_finally_cleanup`、`s1338_neg_use_after_move`、`s1338_neg_immutable_write`、`samp_cte_foreign_forbidden`、`samp_cache_persist_and_tamper_recover`），支持 `--sdk <dir>` 与 `--cli <bin>` 参数以便 `M8-C1` 三路恢复直接调用同一套重放器验证不同恢复路径产物！
2. **`scripts/test_m8_b4_safety_amp_verify.py`**：快速单元测试与负控（`<= 10.000s`，零隐式构建）。
3. **`docs/guides/m8-safety-amp-recovery-replay.md`**：权威实测台账与 `M8-C1` 复用接口说明。

### 规范增量

- **SD-1514-01**：目标文件 [docs/guides/m8-safety-amp-recovery-replay.md](../guides/m8-safety-amp-recovery-replay.md) 与 [docs/guides/m8-candidate-inventory.md](../guides/m8-candidate-inventory.md)。冻结脱 RACE 净仓下 1338 内存安全、AMP 持久化/故障恢复与 ROS2 `ForeignView` 重放合同及供 `M8-C1` 三路恢复复用的统一样本集。关联 `AC-01`、`AC-02`、`AC-03`。

## 6. 测试设计

```bash
set -euo pipefail
P="$HOME/autostack/plan-artifacts/plan-1514"
mkdir -p "$P/tmp" "$P/m8-b4"
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" CARGO_BUILD_JOBS=4 RUSTC_WRAPPER="" CARGO_NET_OFFLINE=true

python3 -B scripts/m8_b4_safety_amp_verify.py --run --out "$P/m8-b4"
python3 -B scripts/test_m8_b4_safety_amp_verify.py
python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation
```

- V-01 / AC-01：脱 RACE 净仓三端（`aac`/`aav`/`aa2r`）1338 正例全通、`live_allocs=0`、编译期负控 0 误接受、既有 1338 21/21 全绿。
- V-02 / AC-02：AMP 三路径区分、`cte.foreign-forbidden`（`EXTERNAL_CALLS=0`）、持久化与损坏缓存恢复、`ace-source-cte` 57/57 全绿。
- V-03 / AC-03：ROS2 `p1007_foreign_views` 7/7 + `m7_aa2r_full_diff`（RAII `6/6/0`）全绿，`test_m8_b4_safety_amp_verify.py` `<= 10.000s` 全绿。

### 实测证据（2026-12-27 · Spark Linux ARM64 · `plan-1514-dev`）

- **全量三阶段实跑**（`python3 -B scripts/m8_b4_safety_amp_verify.py --run --out "$P/m8-b4"`，耗时 `49s`）：产出 `$P/m8-b4/b4-safety-amp-report.json`（`schema = "m8.b4-safety-amp/1"`，`--validate-report` `valid = true, errors = []`），绑定 `sdk-v1`（`sdk_digest = 2d33ca91844c6757880b4a3da26598b2d65101c4aa275ea4fafca555bf127bf7`），`replay_receipt_sha256 = 48461a5dd6f2679a1181b029ac37f649a6a4a7ee7ce874768b2f155e3064499d`（与 `--replay-only` 模式逐字一致），全程 `race_invocations = 0`、`project_rs_invocations = 0`、`handwritten_syntax_files = 0`、`race_crates_count = 0`。
  - **阶段 1（1338 净仓三端 + 21/21 对照）**：`s1338_move_reinit` 三端（`aac` `806,088 B` 静态 ARM64 ELF64 / `aav` `steps=22` / `aa2r` 离线 Rust）均得 `12`（`live_allocs = 0`）；`s1338_try_finally_cleanup` 三端（`aac` `1,238,944 B` 静态 ARM64 ELF64 `MN-COLL allocs=6/frees=6/live=0` / `aav` `steps=28` `live_allocs=0` / `aa2r` 离线 Rust）均得 `20`；`s1338_neg_use_after_move`（`mir.use-after-move`）与 `s1338_neg_immutable_write`（`verify.immutable-write`）均编译期拒控（`false_accepts = 0`）；`cli_four_command_parity` 四命令均得 `42`；既有 1338 参照 **21/21 PASS**（`ace-av` 8/8、`ace-native` 7/7、`auto-lang-ace-host::m6_inprocess_service` 6/6）。
  - **阶段 2（AMP 持久化、故障恢复与真 `aav` CTE）**：`samp_cte_foreign_forbidden` 区分静态展开（`aav_cte_invocations=0`）、真 `aav` CTE（`AR01/OK/i32:42`, `STEPS=4`, `EXTERNAL_CALLS=0`, `LIVE_ALLOCS=0`）与新进程缓存命中（`aav_cte_invocations=0`），`print("forbidden")` 触发 `cte.foreign-forbidden`（`rc=3`, `EXTERNAL_CALLS=0`, `LIVE_ALLOCS=0`），死循环限步触发 `av.resource.instr-steps`（`rc=2`, `EXTERNAL_CALLS=0`）；`samp_cache_persist_and_tamper_recover` 完成 RACE 隔离冷建持久化 → 新进程暖命中（`recomputed=false`）→ 源码变更失效重算（`i32:49`）→ 盘上 `s.abc` 1B 翻转 fail-closed 拒控（`aace.cache/corrupt-artifact`）→ 清理重建逐字节恢复原 `hir_sha256` 与 `abc_sha256`（`live_allocs = 0`）；既有 `ace-source-cte` **57/57 PASS** + `m7_aav_full_diff` **9/9 PASS**。
  - **阶段 3（ROS2 `ForeignView` 与 M6 FFI RAII）**：`p1007_foreign_views` **7/7 PASS** + `m7_aa2r_full_diff` **10/10 PASS**（含 M6 FFI RAII `created=6/drops=6/live=0`），收据与指南均诚实登记 ROS2 实板归 ROS2 专项（`R06-01..12`）、新 IPC 归 M13。
- **快速单测与负控**（`python3 -B scripts/test_m8_b4_safety_amp_verify.py`）：**11/11 PASS**（`<= 0.05s << 10.000s`，零隐式构建）。
- **M8 依赖与隔离门禁**（`python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation`）：**PASS**（`violations = 0`）。

## 7. 验收标准

- AC-01 · work：脱 RACE 净仓三端（`aac`/`aav`/`aa2r`）通过 1338 P0/P1 正反例重放（0 误接受、`live=0`、`race_invocations=0`）+ 既有 1338 21/21 全绿。
- AC-02 · work：完成 AMP 静态展开/缓存命中/真 `aav` CTE 执行区分、持久化与损坏恢复重放（`EXTERNAL_CALLS=0`）+ `ace-source-cte` 57/57 全绿。
- AC-03 · work：完成 ROS2 `p1007_foreign_views` 7/7 兼容性复核，交付 `scripts/m8_b4_safety_amp_verify.py`（支持 `--sdk`/`--cli` 供 `M8-C1` 复用）、`scripts/test_m8_b4_safety_amp_verify.py`（`<= 10.000s`）与 `docs/guides/m8-safety-amp-recovery-replay.md`，`--check-m8-isolation` PASS。
- AC-04 · review / merge：独立复审在独立产物目录复跑核验通过，合入 `master`、发布报告并归档清理。

## 8. 执行步骤

- [x] T-01 · work · 依 Design 78 §6 与 `PLAN-1510` SDK 冻结 1338 / AMP / ROS2 统一样本集与 `m8.b4-safety-amp/1` Schema。
- [x] T-02 · work · 实现 `scripts/m8_b4_safety_amp_verify.py`（支持 `--sdk`/`--cli` 供 `M8-C1` 三路恢复复用）与 `scripts/test_m8_b4_safety_amp_verify.py`（`<= 10.000s`）。
- [x] T-03 · work · 在 Spark Linux ARM64 实跑 `m8_b4_safety_amp_verify.py --run --out "$P/m8-b4"`，取证全部 1338、AMP 持久化/恢复与 ROS2 `ForeignView` 实测收据。
- [x] T-04 · work · 编写 `docs/guides/m8-safety-amp-recovery-replay.md`，复核 `test_m8_b4_safety_amp_verify.py` 与 `--check-m8-isolation`，提交至专树 `plan-1514-dev`（worktree `~/.codex/worktrees/plan-1514`）。
- [x] T-05 · review · 独立复审复跑脚本与负控，核查 0 误接受、`live=0`、`EXTERNAL_CALLS=0`，记录 `docs/reviews/plan-1514.md`。
- [x] T-06 · merge · 合入 `master`、落 `SD-1514-01`、同步路线图、发布报告并归档清理。（已合入 `master`，报告 [plan-1514.md](../reports/plan-1514.md)）

## 9. 复审记录

- 2026-12-27 · stage: new · PLAN-1514 r1 · outcome: pass · next: work（semantic baseline: `auto-lang@f9608acf78`, Batch 1 4/4 archived, authorized by user `/goal` + `启动实施`）。
- 2026-12-27 · stage: work · PLAN-1514 r1 · outcome: execution_done · next: review（worktree: `~/.codex/worktrees/plan-1514`, branch: `plan-1514-dev`, base: `f7943b9dbb`; full `--run` PASS `49s`, `replay_receipt_sha256=48461a5dd6f2679a...`, 1338 3-component + 21/21, AMP 3-path + tamper recovery + 57/57 + 9/9, ROS2 `p1007_foreign_views` 7/7 + `m7_aa2r_full_diff` 10/10, `test_m8_b4_safety_amp_verify.py` 11/11 `<=0.05s`, `--check-m8-isolation` PASS `violations=0`）。
- 2026-12-27 · stage: review · PLAN-1514 r1 · outcome: pass · next: merge（`reviewed_commit: 271578b142778f5780ad0009f7898f8024e2aa2b`, 独立复跑目录 `$HOME/autostack/plan-artifacts/plan-1514/review-r1`; `--run` PASS `48.60s` & `--replay-only` PASS `41.96s` 均得 `replay_receipt_sha256=48461a5dd6f2679a1181b029ac37f649a6a4a7ee7ce874768b2f155e3064499d`, `--validate-report` valid=true, `test_m8_b4_safety_amp_verify.py` 11/11 `0.005s`, `--check-m8-isolation` PASS `violations=0`, 严格 4 文件写面；详见 [docs/reviews/plan-1514.md](../reviews/plan-1514.md)）。

## 10. 待澄清事项

- 无阻断性待澄清事项；ROS2 实板执行与 M13 类型化 IPC 仍按既有路线归 ROS2 专项与 M13。
