---
plan_id: PLAN-1412
status: archived
feature_name: "M3.5 Spark ARM64 FFI 一致性补齐（D-1407-01 与 D-1407-02）"
author: [Antigravity]
created_at: 2026-12-20
updated_at: 2026-12-20
plan_revision: 1
current_step: 6
total_steps: 6
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-lang/foreign-contract, auto-lang/av, auto-lang/a2x-worker, auto-lang/text-runtime, auto-lang/native]
---

# PLAN-1412 · M3.5 Spark ARM64 FFI 一致性补齐（D-1407-01 与 D-1407-02）

## 0. 变更摘要

关闭 `PLAN-1407` 遗留的两条 ARM64 FFI 债务：`D-1407-01`（AV 72 键与 A2R 3 键：Rust 文本视图、C `parity1093_c`、Python `p967.frame/*`）与 `D-1407-02`（静态直接 AC 的 5 键 `av.parity.1093.*` 外部归档路线），使 `scripts/spark_parity.py language` 从 80 项失败降至 0 项失败。`D-1405-01`（零 CRT 直接 AC 异步端口 pthread 链接）明确保持 `OPEN`，不在本案范围内。

## 1. 目标

1. **`D-1407-01`**：在 `foreign-contract` 准入 `aarch64-unknown-linux-gnu`（AAPCS64）同步借用 UTF-8 文本视图与 `p967.frame/*` 单 `ViewText` 参数签名，并在 `a2x-worker` 与 `av/src/foreign_source.rs` 识别 `LINUX_ARM_TARGET`。
2. **`D-1407-02`**：在 `text-runtime` 提供 freestanding `strlen`，打通 `ace-native` 的 ARM64 静态直接 AC `foreign` 单元发射与 `link_arm` 外部归档校验/暂存/回滚，并更新 `scripts/spark_parity.py` 制备 `libparity1093_c.a` 与 `libf0_text_provider.a`。
3. 保持所有既有负向拒绝不变（`OutBytes`/`Handle`/`TypedSlice`/`RawPtr`/`ViewBytes`、异步借用视图、`(LINUX_ARM_TARGET, "sysv64")`、错机器归档）。

## 2. 架构方案

| 组件 | 改动 |
|---|---|
| `crates/foreign-contract/src/resource.rs` | 新增 `ResourceSig::is_aapcs64_borrowed_text_or_frame()`。 |
| `crates/foreign-contract/src/manual.rs` | `ManualManifest::validate` 在 AAPCS64 分支纳入 `is_aapcs64_borrowed_text_or_frame()`。 |
| `crates/a2x-worker/src/bin/a2x-worker.rs`、`crates/av/src/foreign_source.rs` | `expected` 目标映射补充 `LINUX_ARM_TARGET`。 |
| `crates/text-runtime/src/freestanding_memory.rs` | 新增 freestanding `strlen`。 |
| `crates/native/src/emit.rs` | `emit_arm_language_unit` 接收并透传 `Option<&AdmittedForeign>`。 |
| `crates/native/src/link_driver.rs` | `ArmRuntime::Language` 支持 `extra_libs` 与 `allow_multiple_definition`，校验成员架构、预算、暂存清理与回滚。 |
| `crates/native/src/linux_lang.rs` | 移除 ARM64 `foreign` 一刀切拒绝，按 `target` 校验 `ProviderAbi` 与归档机器类型并透传 `foreign_env`/`extra_libs`。 |
| `scripts/spark_parity.py` | 制备 `libparity1093_c.a`；按需要隔离 `f0_text` `cdylib` 与 `panic=abort` `staticlib`。 |

## 3. 执行步骤

- [x] T-01 · work · 分配 `PLAN-1412` 并建立 `.wt/lang-1412` worktree 组。
- [x] T-02 · work · 实施 `D-1407-01`（AV + A2R ARM64 借用文本/帧准入）。
- [x] T-03 · work · 实施 `D-1407-02`（ARM64 静态直接 AC 外部归档路线）。
- [x] T-04 · work · 添加单测并跑聚焦 `spark_parity.py language` 复验。
- [x] T-05 · work · 跑完整 `scripts/spark_parity.py language` 及固定验证组 `ace-syntax ace-spark-av`。
- [x] T-06 · review/merge · 提交、合入 `master`、关闭 `D-1407-01/02`、归档并清理。

## 4. 验收标准

- **AC-01**：`ace-foreign-contract`、`ace-native` 单元与新增负向测试全绿。
- **AC-02**：`scripts/spark_parity.py language` 全量 0 失败（关闭 72 AV + 3 A2R + 5 ac-direct = 80 项）。
- **AC-03**：`cargo t ace-syntax ace-spark-av` `gate_passed=True`、`errors=[]`、`not_run=[]`。
- **AC-04**：`D-1405-01` 保持 `OPEN`；无既有拒绝门控被弱化；无 symlink；清理 `.wt/lang-1412` 与 `plan-artifacts/plan-1412`。

## 5. 复审记录

- 2026-12-20 · stage: new · PLAN-1412 r1 · outcome: executing
- 2026-12-20 · stage: review/merge · commit `c1752a96827a3b0516f83657cec3bc3961f1be27` · outcome: PASS · report: [plan-1412.md](../../reports/plan-1412.md) · review: [plan-1412.md](../../reviews/plan-1412.md)
