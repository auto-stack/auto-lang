---
plan_id: PLAN-1509
status: archived
feature_name: "M8 A3 · M7 静态 AAC 语言债务清零（D-M7-B2-01..05 与 while/CL 边界终裁）"
author: [Antigravity]
created_at: 2026-12-27
updated_at: 2026-12-27
plan_revision: 1
priority: P1
depends_on: [PLAN-1508]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac, auto-av, auto-a2r]
current_step: 6
total_steps: 6
---

# [PLAN-1509] M8 A3 · M7 静态 AAC 语言债务清零（D-M7-B2-01..05 与 while/CL 边界终裁）

## 0. 变更摘要

在 `PLAN-1508` 将全编译器主体 `gen1_modules()` 切至生成式前端之后，彻底清零 M7 移交的剩余静态 AAC 语言债务与前端 `while` 语法缺口：
1. 关闭 `docs/plans/KNOWN-DEBT-AND-RISKS.md` 登记的全部 **8 条 `D-M7-B2-01..05` 静态 AAC 债务**；
2. 随生成式前端切入实证关闭原被手写 `aac/syntax/` 阻塞的 **3 条 `while` 语法用例**；
3. 对剩余 **27 条编译期诊断码/阶段体系映射行** 与 **1 条 `entry-script-coexists-main` 入口规则行** 进行逐项复核与机器可验证的 M8 边界终裁（零放宽、零编译期误接受），并保持 `67 AC-SCOPE-PYTHON`、`9 D-1144-01 DynValue` 与 `2` 条测试探针域外行诚实透明保留。本案已完成实施与 Spark ARM64 全量验证（`execution_done`，专树 `plan-1509-dev`），等待独立复审。

## 1. 目标

1. **清零 `D-M7-B2-01..05`（8/8 转为真实 `PASS`）**：
   - `D-M7-B2-01`（1 条）：`av.parity.1122.legacy-global`（跨模块 `u64` 顶层全局初始化）；
   - `D-M7-B2-02`（1 条）：`av.parity.1372.cross-call-finally-cleanup`（跨调用 `mut` 记录 `finally` 清理）；
   - `D-M7-B2-03`（2 条）：`av.parity.1089.module-owned-variant-list`、`av.parity.1089.module-generic-record-items`（跨模块 `~Iter` 变体列表载荷与泛型记录元素）；
   - `D-M7-B2-04`（3 条）：`av.parity.1088.cross-module-record-template-method`、`av.parity.1364.multi-bound-nested-record`、`av.parity.1364.inherited-bound-nested-record`（跨模块泛型记录方法与多/继承 spec 约束嵌套记录）；
   - `D-M7-B2-05`（1 条）：`legacy.23_actor.012_external_enum_msg`（actor 外部带载荷枚举消息）；
2. **关闭 `3` 条 `while` 语法行**：基于 `PLAN-1508` 生成式前端验证原被冻结手写语法阻塞的 `3` 条 `while` 语法例全部通过（若有受检语义/HIR 降层残差一并补齐）；
3. **27 条诊断映射 + 1 条 `entry-script` 边界终裁**：核验每条编译期拒绝的阶段、位置与诊断码，能对齐公共规范的直接修复对齐，属独立设计裁定的（如 `competing_entries_error`）显式固化在 `ac_gen1.rs` 边界台账，严禁靠放松拒绝或伪改预期过关；
4. **全量复验零回归**：Spark ARM64 全量 752 行 `gen1_cl_matrix_replay`（`reused = 0`）+ 1338 内存安全（21/21）+ AMP（57/57 + 26/26）+ `m7_aav_full_diff` + `m7_aa2r_full_diff` 全部无回归。

## 2. 架构方案

1. **五组静态语义/HIR 修复（均在纯 Auto `aac/` 内完成，零 RACE 依赖）**：
   - **`D-M7-B2-01`（跨模块 `u64` 全局初始化）**：在 `aac/semantics/` 与 `aac/hir/` 打通跨模块 `u64` 常量/全局初始值符号解析与降层，避免落入 `hir.unsupported`；
   - **`D-M7-B2-02`（跨调用 `mut` 记录 `finally` 清理）**：在 `aac/semantics/` 资源生命周期分析与 `aac/hir/` 中精确区分跨调用可变借用结束后的 `finally` 所有权释放，不放松 1338 `use-after-move`/借用逃逸拒绝；
   - **`D-M7-B2-03`（跨模块 `~Iter` 变体列表与泛型记录元素）**：在 `aac/semantics/` 跨模块泛型/变体符号导入与 `aac/hir/` `yield-close` 降层补齐跨模块单态化记录与变体列表布局；
   - **`D-M7-B2-04`（跨模块泛型记录模板方法与多/继承 spec 约束）**：在 `aac/semantics/specs.at` / `typecheck.at` 与 `aac/hir/core_records.at` 完善跨模块记录方法实例化及多/继承 spec witness 传递；
   - **`D-M7-B2-05`（actor 外部带载荷枚举消息）**：在 `aac/hir/` 补齐 actor 消息通道中跨模块带载荷枚举类型映射，关闭 `hir.type` 拒绝。
2. **`while` 语法与 28 条边界行复核**：
   - 在 `PLAN-1508` 生成式前端上直接复跑 `3` 条 `while` 语法例，如 `aac/semantics/` 或 `aac/hir/` 尚缺 `while` 节点降层则按标准循环语义补齐；
   - 逐条核对 `27` 条诊断码/阶段差异行与 `1` 条 `entry-script-coexists-main`：凡可与规范诊断码对齐而不破坏独立作者跨度者直接修复，其余保留明确具名边界与 0 误接受断言。
3. **三组件联验**：上述语义改动同步复验 `aav/`（`m7_aav_full_diff`）与 `aa2r/`（`m7_aa2r_full_diff`），确保共享 HIR/MIR/ABC 零破坏。

## 3. 技术栈

Spark Linux ARM64（`aarch64-unknown-linux-gnu`）、纯 Auto `aac/{semantics,hir,mir}/`、`tests/aac-gen1`（在 `PLAN-1508` 合并后基面运行）、`crates/auto-test-cases/src/ac_gen1.rs`。串行在 `PLAN-1508` 合并后开工，避免与 `1508` 在 `aac/hir/core_hir.at` 冲突。

## 4. 需求分析与背景调查

- [M8 专项路线图 §1–2](../design/strategy/v06-m8-delivery-roadmap.md#batch1) · [M7 统一自举签收清单 §7](../guides/m7-bootstrap-signoff-checklist.md) · [KNOWN-DEBT-AND-RISKS.md `D-M7-B2-01..05`](KNOWN-DEBT-AND-RISKS.md) · [PLAN-1501 报告](../reports/plan-1501.md)
- 实盘起点（`PLAN-1501` / `PLAN-1504`）：Spark ARM64 全量 752 required CL 为 `635 PASS / 31 FAIL / 86 named_gap (67 AC-SCOPE-PYTHON + 19 non-Python) / 0 adapter_error`。其中 8 条静态 AAC 债务已具名定位至 5 组精确根因，3 条 `while` 语法行仅因 M7 期间 `gen1_modules()` 尚未切离冻结手写语法机而搁置。

## 5. 详细设计

1. **`aac/semantics/*` 与 `aac/hir/*`**：按上述 5 组根因逐组提交最小、清晰的纯 Auto 实现，每组配套独立正例与非法近邻负控（确保 0 编译期误接受）。
2. **`crates/auto-test-cases/src/ac_gen1.rs`**：更新已关闭的 `while` 与静态债务条目分类（不得将未修项标绿），固化 `27` 诊断码映射与 `1` `entry-script` 的精确最终分类与 0 误接受检查。
3. **`docs/plans/KNOWN-DEBT-AND-RISKS.md`**：将 `D-M7-B2-01..05` 更新为 `CLOSED` 并附精确提交号与实跑收据摘要。

### 规范增量

- **SD-1509-01**：目标文件 [KNOWN-DEBT-AND-RISKS.md](KNOWN-DEBT-AND-RISKS.md) 与 [M8 候选台账](../guides/m8-candidate-inventory.md)。
  - **变更前**：`D-M7-B2-01..05`（8 条静态 AAC 用例）与 `3` 条 `while` 语法行在 Spark ARM64 Gen1 CL 中处于 `FAIL`/`named_gap`。
  - **变更后**：上述 8 条静态 AAC 债务与 3 条 `while` 语法行在生成式前端全主体下全部转为真实 `PASS`（0 回归、0 编译期误接受），剩余 `27` 诊断映射与 `1` `entry-script` 行完成逐条终裁，保留 `67 AC-SCOPE-PYTHON`、`9 D-1144-01` 与 `2` 域外探针行。关联 `AC-01`、`AC-02`、`AC-03`。

## 6. 测试设计

```bash
set -euo pipefail
P="$HOME/autostack/plan-artifacts/plan-1509"
mkdir -p "$P/tmp" "$P/gen1-release" "$P/cl-full"
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" CARGO_BUILD_JOBS=4 RUSTC_WRAPPER=""

# 1. 重建最新生成式全主体 Gen1 release 并实跑全量 752 行 CL (reused=0)
cargo run --offline --locked -p ace-aac-gen1 --bin prepare-gen1 -- --mode release --cold "$P/gen1-release"
ACE_GEN1_DIR="$P/gen1-release" ACE_GEN1_MODE=release ACE_CL_OUT="$P/cl-full" \
  cargo test --offline --locked -p auto-test-cases --test gen1_cl_matrix_replay -- --nocapture

# 2. 内存安全 1338 + AMP + AAV/AA2R 联验
cargo test --offline --locked -p ace-aac-gen1 --test spark_gen1 -- --test-threads=1
cargo test --offline --locked -p ace-source-cte --lib --tests
python3 -B scripts/fixed-tests.py run ace-aac-gen1 ace-aac-bridge ace-spark-av ace-spark-a2r
```

- V-01 / AC-01：`D-M7-B2-01..05` 全部 8 条用例在 `gen1_cl_matrix_replay`（`reused = 0`）转为真实 `PASS`（8/8），并逐组通过非法近邻编译期拒绝负控（12/12 真实编译期拒绝，0 误接受）。
- V-02 / AC-02：`3` 条 `while` 语法例全部转为真实 `PASS`（3/3），`27` 条编译期诊断体系差异行固化为 `M8-DIAG-TAXONOMY`（精确 `(case_id, expected_stage, expected_code, actual_stage, actual_code)` 钉死，绝不标 `PASS`、0 误接受），`1` 条 `av.parity.1362.entry-script-coexists-main` 固化为 `M8-COMPETING-ENTRIES`；全量 CL 实测 **`646 PASS / 4 FAIL / 102 named_gap / 0 adapter_error / 69 no_paired_av_check`**（基线 `635 PASS` → `646 PASS`，0 回归，receipt SHA-256 `ce230dd0b7810e77fd5ec70f7176d4a948b7ea76f86e686a39f4bc8d82c65725`）。
- V-03 / AC-03：
  - 冷构建 release Gen1（`ACE_PREPARE_GEN1_COMPILE_ONLY=1 ACE_PREPARE_GEN1_WITH_BOOT=1 --mode release --cold`）：`frontend_mode=generated-auto-av`，`handwritten_syntax_files=0`，`compiler_digest=645dfa1faf4b52261cae5225ce04919e2ba39d74680edb4056fd7f29bade61a0`；冷构建 debug Gen1 同过；
  - 1338 内存安全 **21/21 PASS**（`ace-av` 8/8、`ace-native` 7/7、`auto-lang-ace-host` 6/6）；
  - AMP `ace-source-cte` **57/57 PASS** + CL `evaluation-macros` **26/26 PASS**；
  - `spark_gen1` **5/5 PASS**（`16.15s`，含 debug/release 跨模式差分）；`ace-aac-gen1-conformance`（lib + `gen1_conformance`）**74/74 PASS**；
  - `ace-aac-bridge --lib --tests` **23/23 PASS**；`auto-test-cases --lib ac_gen1` 全绿（含 `m8_diag_taxonomy_and_competing_entries_rulings_are_strict_and_never_false_accept`）；
  - `m7_aav_full_diff`（新鲜 `prepare_m7_aav`）**9/9 PASS**（`1.07s`）；`m7_aa2r_full_diff`（新鲜 `prepare_m7_aa2r`）**10/10 PASS**（`13.81s`）；
  - `python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation` **PASS**（`violations=0`），`git diff aac/syntax/` 为空。
- 状态：V-01/V-02/V-03 全部实测通过（`execution_done`）。

## 7. 验收标准

- AC-01 · work：`D-M7-B2-01..05` 8/8 静态 AAC 债务在 Spark ARM64 全量 CL（`reused = 0`）中转为真实 `PASS`，0 回归、0 误接受，`KNOWN-DEBT-AND-RISKS.md` 更新为 `CLOSED`。
- AC-02 · work：`3` 条 `while` 语法例转为真实 `PASS`，`27` 诊断映射 + `1` `entry-script` 完成可机器复核的终裁，域外项（`67 Python` / `9 DynValue` / `2` 探针）如实保留不混算。
- AC-03 · work：1338（21/21）、AMP（57/57 + 26/26）、`m7_aav_full_diff`、`m7_aa2r_full_diff` 与受影响固定组全绿。
- AC-04 · review / merge：独立复审重跑全量 CL（`reused = 0`）与负控核对，合入 `master`、落 `SD-1509-01`、发布报告并归档清理。

## 8. 执行步骤

- [x] T-01 · work · 基于合并后的 `PLAN-1508` 基面，复现 `D-M7-B2-01..05` 8 条与 `3` 条 `while` 现状并定位 `aac/semantics/`、`aac/hir/` 精确修改点。
- [x] T-02 · work · 修复 `D-M7-B2-01`（`legacy-global`）、`D-M7-B2-02`（`cross-call-finally-cleanup`）与 `D-M7-B2-05`（`external_enum_msg`）并补齐非法近邻负控。
- [x] T-03 · work · 修复 `D-M7-B2-03`（跨模块 `~Iter` 变体列表/泛型记录元素）、`D-M7-B2-04`（跨模块泛型记录模板方法/多与继承 spec 约束）与 `while` 残差，完成 `27+1` 边界行复核。
- [x] T-04 · work · 在 Spark ARM64 实跑全量 `gen1_cl_matrix_replay`（`reused = 0`）、1338、AMP、AAV/AA2R 差分与受影响固定组，更新 `KNOWN-DEBT-AND-RISKS.md`，提交至专树 `plan-1509-dev`（worktree `~/.codex/worktrees/plan-1509`）。
- [x] T-05 · review · 独立复审复跑全量 CL（`reused = 0`）、8 条债务关闭核验与 0 误接受检查，记录 `docs/reviews/plan-1509.md`。
- [x] T-06 · merge · 跑冻结受影响固定组并集、合入 `master`、落 `SD-1509-01`、同步路线图、发布报告并归档清理。（已合入 `master`，报告 [plan-1509.md](../reports/plan-1509.md)）

## 9. 复审记录

- 2026-12-27 · stage: new · PLAN-1509 r1 · outcome: pass · next: 等待用户确认 M8 首批四案并在 `PLAN-1508` 合并后进入 work（semantic baseline: `auto-lang@ec0e41fe15` / `v0.6-M7`, [M8 专项路线图](../design/strategy/v06-m8-delivery-roadmap.md#batch1)）。
- 2026-12-27 · stage: work · PLAN-1509 · outcome: execution_done · next: review · 基于 `master@cee67a2d49`（含 `PLAN-1507`、`PLAN-1508` 生成式前端切换）在专树 `~/.codex/worktrees/plan-1509`（`plan-1509-dev`）完成 `D-M7-B2-01..05`（8/8）、`while`（3/3）与 `27+1` 边界终裁。Spark ARM64 冷构建 release Gen1（`frontend_mode=generated-auto-av`，`handwritten_syntax_files=0`，`compiler_digest=645dfa1faf4b52261cae5225ce04919e2ba39d74680edb4056fd7f29bade61a0`）全量 752 行 CL（`reused=0`，`258.34s`，receipt SHA-256 `ce230dd0b7810e77fd5ec70f7176d4a948b7ea76f86e686a39f4bc8d82c65725`）达 **`646 PASS / 4 FAIL / 102 named_gap / 0 adapter_error`**（0 回归、0 误接受；`67 AC-SCOPE-PYTHON`、`9 D-1144-01`、`2` 域外探针原样诚实保留）；1338 `21/21`、AMP `57/57 + 26/26`、`spark_gen1` `5/5`、`ace-aac-bridge` `23/23`、`m7_aav_full_diff` `9/9`、`m7_aa2r_full_diff` `10/10`、`aace-module-dependencies.py --check --check-m8-isolation` 全绿，`git diff aac/syntax/` 为空。
- 2026-12-27 · stage: review · PLAN-1509 r1 · outcome: pass · next: merge · 独立终审绑定 `reviewed_commit: 058fc6e979`（`plan_revision: 1`，`AC-01`～`AC-04` review 部分、`SD-1509-01` 全通过），详证见 [docs/reviews/plan-1509.md](../reviews/plan-1509.md)。独立隔离产物目录 `$P/review-r1` 实证：冷构建 release `aac1053-compile.exe` 0 字节复现（`e535daf1...`）、新鲜全量 CL（`reused=0`，`257.13s`，receipt SHA-256 `52148415bda9bf7a...`）**`646 PASS / 4 FAIL / 102 named_gap / 0 adapter_error / 69 no_paired_av_check`**（0 编译期误接受、8/8 `D-M7-B2-01..05` + 3/3 `while` + 26/26 AMP 全 `PASS`、821 行语义与 `abc_blake3` 100% 一致）、7/7 独立对抗负控拒控、`ac_gen1` 31/31、1338 `21/21`、AMP `57/57`、`ace-aac-gen1-conformance` `74/74`、`spark_gen1` `5/5`、`ace-aac-bridge` `23/23`、`m7_aav_full_diff` `9/9`、`m7_aa2r_full_diff` `10/10` 与 M8 隔离门禁（`violations=0`）全绿。

## 10. 待澄清事项

- 无阻断性未决设计问题；待用户确认 M8 首批四案（`PLAN-1507`～`1510`）授权进入实施。
