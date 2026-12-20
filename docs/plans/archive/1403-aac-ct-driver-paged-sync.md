---
plan_id: PLAN-1403
status: archived
feature_name: AAC 编译期引导驱动与托管 Gen0 客户端分页存储同步（关闭 D-1400-03）
author: [Antigravity]
created_at: 2026-12-20
updated_at: 2026-12-20

# /auto-plan:review 逐项核过 §5 的 SD-* 后定稿（无契约变化则保持为空）：
supersedes_spec_components: []
new_spec_components: []
touched_goals: []

affects: [auto-ac, aac-syntax, aac-bridge]
current_step: 5
total_steps: 5
---

# [PLAN-1403] AAC 编译期引导驱动与托管 Gen0 客户端分页存储同步

## 0. 变更摘要

修复 [D-1400-03](../KNOWN-DEBT-AND-RISKS.md) 登记的阻断缺陷：在 PLAN-1054（`1298d46f9f`）将 `aac/host/bridge/client.at`、`aac/host/cte-entry/invoke.at` 与 `aac/support/digest.at` 迁移至分页元素存储（`app.paged` / `app.paged_file`，`List<List<int>>`）之后，三处 CT 引导/托管测试调用点未同步更新，导致 `prepare-native <dir> ct` 在编译期即以 `source.module-missing unknown module app.paged` 失败。本计划不修改任何 ABI、线协议或公开规范。

## 1. 目标

1. 使 `prepare-native <dir> ct` 在 Windows x64 MSVC 下可正常编译产出 `aac1055-ct.exe` 与带完整模块指纹的 `driver.manifest`。
2. 同步 `tests/aac-syntax/ct_driver.at` 与 `crates/aac-bridge/tests/hosted.rs::run_gen0_ct_client` 至分页存储 `List<List<int>>` 接口。
3. 实跑闭合 D-1400-03 要求的 4 项 `semantic_conformance` CT 测试与 2 项 `hosted` 消费者测试，并完成 `ace-aac-bridge` 固定组回归。

## 2. 架构方案

复用现有 `aac/support/paged.at`（`paged_new`、`paged_push`、`paged_len`）与 `aac/support/paged_file.at`（`paged_read_file`、`paged_write_file`），与 `native_driver.at`、`semantic_driver.at` 及 `tests/aac-gen1` 保持一致。不新增模块、抽象或协议字段。

## 3. 技术栈

Windows x64 MSVC，Rust / Cargo / nextest，`ace-aac-syntax-conformance`（`aac-ct-bootstrap,aac-foreign-semantics`），`ace-aac-bridge`，`ace-collections-runtime` / `ace-text-runtime`（`runtime-dev`）。

## 4. 需求分析与背景调查

依据 [docs/specs/overview.md](../../specs/overview.md)、[D-1400-03](../KNOWN-DEBT-AND-RISKS.md) 及 PLAN-1054 提交 `1298d46f9f`。源码核查定位三处未同步点：

1. `tests/aac-syntax/src/native.rs::ct_modules` 仅包含 `digest.at`、`client.at`、`invoke.at`，缺少 `paged.at` 与 `paged_file.at`；`ct_fingerprint()` 复用 `ct_modules()`，补齐后指纹自动涵盖两模块。
2. `tests/aac-syntax/ct_driver.at` 仍导入并使用扁平 `std.file.read_bytes`、`std.file.write_bytes` 与 `frame.len()`，而 `invoke_ct` 的 `abc` 与返回 `result.frame` 已均为 `List<List<int>>`。
3. `crates/aac-bridge/tests/hosted.rs::run_gen0_ct_client` 生成的 `main.at` 仍以扁平 `List<int>` 构造 `abc` 且 `modules` 列表缺少 `paged.at` 与 `paged_file.at`。

## 5. 详细设计

- `tests/aac-syntax/src/native.rs`：`ct_modules()` 在 `digest.at` 前加入 `("paged.at".into(), crate::PAGED_SOURCE.into())` 和 `("paged_file.at".into(), crate::PAGED_FILE_SOURCE.into())`。
- `tests/aac-syntax/ct_driver.at`：将 `std.file.read_bytes` / `std.file.write_bytes` 替换为 `app.paged.{paged_len, paged_new}` 与 `app.paged_file.{paged_read_file, paged_write_file}`；`run()` 用 `paged_len(frame) == 0` 和 `paged_write_file(get("AAC1055_FRAME"), frame)`；`read_inputs()` 用 `var abc = paged_new()` 和 `paged_read_file(get("AAC1055_ABC"), abc)`。
- `crates/aac-bridge/tests/hosted.rs`：`run_gen0_ct_client` 在生成的 `main.at` 导入 `app.paged.{paged_new, paged_push}`，改用 `var abc = paged_new()` 与 `paged_push(abc, {octet})`；在 `modules` 向量加入 `paged.at` 和 `paged_file.at`。

### 规范增量

SD 为空。本次修复仅恢复 PLAN-1054 分页迁移后 CT 引导驱动及托管测试客户端与现有 `app.paged` / `app.paged_file` 合同的一致性，不改变 ABI、线协议、能力模型或公开接口。

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|

## 6. 测试设计

在专属 worktree `D:/autostack/.wt/lang-1403/auto-lang`（材料根 `D:/autostack/plan-artifacts/plan-1403/auto-lang/r01/`）执行：

- V-01：构建 `runtime-dev` 运行库、`ace-aac-bridge` 及 `prepare-native`（`aac-ct-bootstrap,aac-foreign-semantics`），执行 `prepare-native "$P/ct" ct` 与 `prepare-native "$P/sem" semantic`，均 exit 0 且生成可执行文件与 `driver.manifest`，记录 SHA-256。
- V-02：运行 `ace-aac-syntax-conformance`（`--features aac-ct-bootstrap --test semantic_conformance`）全部 4 项 CT 测试：`aac1055_ct_executes_literal_arguments_and_lazy_bool_through_bridge`、`aac1055_ct_resource_failure_has_no_value_and_recovers`、`aac1048_ct_executes_instanced_generic_closure_through_bridge`、`aac1048_ct_constant_change_recomputes_no_stale_freeze`，要求 4/4 通过。
- V-03：经 `ace-aac-bridge --example prepare_foreign` 制备 967 F0 夹具，运行 `ace-aac-bridge --test hosted` 全部 2 项 `gen0_native_auto_client_` 消费者，要求 2/2 通过且 `MN-COLL live=0`、请求/响应临时文件已清理。
- V-04：运行固定组 `cargo t ace-aac-bridge --out "$P/bridge-group"`、`cargo check` 及 `git diff --check`，要求 `gate_passed: true`、变更文件零新增警告。

## 7. 验收标准

- AC-01 · work · V-01 两种驱动制备通过且清单指纹涵盖 `paged.at` / `paged_file.at`。
- AC-02 · work · V-02 四项 CT 引导用例 4/4 通过。
- AC-03 · work · V-03 两项 `gen0_native_auto_client_` 消费者 2/2 通过，资源回收与 SDK 准入成立。
- AC-04 · review · 独立复审 diff、测试证据、健康检查及 SD 为空。
- AC-05 · merge · V-04 固定组通过，合并至 `master`，关闭 D-1400-03，完成归档及守卫清理。

## 8. 执行步骤

- [x] T-01 · work · 在 `lang-1403` 专树修改 `tests/aac-syntax/src/native.rs`、`tests/aac-syntax/ct_driver.at`、`crates/aac-bridge/tests/hosted.rs`。AC-01～03。
- [x] T-02 · work · 执行 V-01～V-04 实测并记录命令、退出码、耗时与摘要。AC-01～03。
- [x] T-03 · review · 独立复审冻结 diff、证据、警告与规范影响。AC-04。
- [x] T-04 · merge · 合入 `master`，更新 D-1400-03 状态为 CLOSED，归档本计划并执行守卫清理。AC-05。

## 9. 复审记录

2026-12-20 · stage: new · PLAN-1403 · outcome: pass · next: work（T-01）。基面 `32913f2c1b`。范围严格限定于 D-1400-03 的三处分页存储同步。

### 2026-12-20 · work · 实测记录（`plan-1403-dev` @ `28a43d1622`，合入 `e3d1807ad1`）

变更 3 文件（+24/−11）：`tests/aac-syntax/src/native.rs`、`tests/aac-syntax/ct_driver.at`、`crates/aac-bridge/tests/hosted.rs`。Windows x64 MSVC，`CARGO_INCREMENTAL=0`、`CARGO_NET_OFFLINE=true`，禁用 `RUSTC_WRAPPER` / `CARGO_BUILD_RUSTC_WRAPPER` 规避 sccache 抖动。

- **V-01 制备**：`build-runtimes` 1.42s rc=0、`build-bridge` 71.21s rc=0、`build-prepare-native` 53.705s rc=0、`prep-ct` 4.699s rc=0、`prep-sem` 116.022s rc=0。
  - `ct/aac1055-ct.exe` SHA-256：`85B11E4BE9909EFE280C80C395508BBC4F9563E8B375BA8B4E10967F14C2910B`
  - `ct/driver.manifest` SHA-256：`50E088945536896715E31577B002C48693DBE1DD960653EDE4648C829E19438D`（首行指纹 `095e68bfea319515523a6f65cceb37e321e5a2631ad8206a81c797d79bd7a321`）
  - `sem/aac1047-driver.exe` SHA-256：`8884335DC0493D0CBF1B7FA3B240C3BE64A0DEC502365C6702F343D31D651413`
  - `sem/driver.manifest` SHA-256：`2DEB2EA4D19A1678BA1EF53DEBDF1CD9BE15DD40494711B647C9C209949DD995`
- **V-02 四项 CT 引导用例**（`ace-aac-syntax-conformance --features aac-ct-bootstrap --test semantic_conformance`，169.648s rc=0，测试运行 4.57s）：4/4 通过，0 失败，0 忽略（83 未选）：`aac1048_ct_constant_change_recomputes_no_stale_freeze`、`aac1048_ct_executes_instanced_generic_closure_through_bridge`、`aac1055_ct_executes_literal_arguments_and_lazy_bool_through_bridge`、`aac1055_ct_resource_failure_has_no_value_and_recovers`。
- **V-03 两项 hosted 消费者**（`prep-foreign-f0` 53.838s rc=0，`test-hosted` 6.673s rc=0，测试运行 3.71s）：2/2 通过，0 失败，0 忽略（16 未选）：`gen0_native_auto_client_executes_ct_and_releases_its_exchange`（scalar request=943 B elapsed=1.641s）、`gen0_native_auto_client_requires_sdk_authority_for_ct_foreign_calls`（967 F0 request=2122 B elapsed=1.974s）。含 `MN-COLL live=0`、请求/响应文件清理与 SDK 授权 60/2/9 断言。
- **V-04 固定组与健康检查**：首调 `cargo t ace-aac-bridge --out ...` rc=2（0.647s，`PREPARATION_REQUIRED`），改按 `--prepare-only --debug-tools`（174.644s rc=0）+ `--run-prepared`（1.985s rc=0，发现 0.400s、执行 0.701s、invocation 1.118s）：12/12 PASS，`gate_passed: true`，`child_validation.valid: true`，`not_run: []`，`errors: []`，`results.json` SHA-256 `2b9e4d3e538c2e499cdf5dae94edcfc231c67fec790d909095f08af7b5364403`。`cargo check` 49.743s rc=0，变更包（`ace-aac-bridge`、`ace-aac-syntax-conformance`、`ace-aac-host-conformance`）零新增警告；`git diff --check` clean。

### 2026-12-20 · review · 独立复审

outcome: **pass**（只读 `research` 子代理独立核验）：确认 3 个修改文件范围干净、`ct_fingerprint()` 涵盖 `paged.at` / `paged_file.at`、`ct_driver.at` 与 `hosted.rs::run_gen0_ct_client` 无扁平接口残留、所有 4+2+12 用例真实通过且原断言完整、SD 为空、无 workaround 或未批准延后。

### 2026-12-20 · merge · 归档与清理

- 实施提交 `28a43d162208b252f6176730ce9664996325e9f5`，合并提交 `e3d1807ad1f44b856ebe56fe4c8a14644ff3a5f8`（`master`）。
- 已将 [D-1400-03](../KNOWN-DEBT-AND-RISKS.md) 状态更新为 `CLOSED (2026-12-20 PLAN-1403)`。
- 守卫清理：`D:/autostack/.wt/lang-1403/{auto-lang,auto-down}` 均通过 `wt-guard.ps1`（`clean`）后移除，分支 `plan-1403-dev` 删除，`D:/autostack/plan-artifacts/plan-1403/` 整目录删除。

## 10. 待澄清事项

无。
