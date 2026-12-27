---
plan_id: PLAN-1510
status: archived
feature_name: "M8 A4 · 净仓 AACE 产品 CLI、脱 project.rs 工程模型与离线 SDK/方言包候选"
author: [Antigravity]
created_at: 2026-12-27
updated_at: 2026-12-27
plan_revision: 1
priority: P1
depends_on: [PLAN-1507, PLAN-1508]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac, auto-av, auto-a2r, auto-host-runtime]
current_step: 6
total_steps: 6
---

# [PLAN-1510] M8 A4 · 净仓 AACE 产品 CLI、脱 project.rs 工程模型与离线 SDK/方言包候选

## 0. 变更摘要

构建 M8 脱 RACE 净仓的首个完整端到端产品入口：显式 `--ace-impl=auto` 产品 CLI 与仓外可重定位离线 Spark ARM64 AACE SDK 包。当用户或测试显式选择 `--ace-impl=auto` 时，`check`（工程检查）、`run`（纯 Auto `aav` 执行）、`build`（纯 Auto `aac` 原生静态 ELF64 编译）、`emit-rust`（纯 Auto `aa2r` 离线 Rust 转译）与 `gen-frontend`（纯 Auto `auto-parser-auto` 前端/方言重生成）全部直连净仓纯 Auto 工件，**零调用 Rust `crates/auto-lang-ace-host/src/project.rs`、零依赖 `ace-frontend-autoparser`、零回落 RACE**；同时证明省略 `--ace-impl` 时默认仍 100% 走 **RACE**（`zero_aace_invocations = true`）。本案处于 `drafting`，尚未执行实施或测试。

## 1. 目标

1. **显式 AACE 净仓 CLI 与脱 `project.rs` 工程入口**：
   - 在中性 `auto-host-runtime` 中提供干净的 AACE 候选工具清单解析、命令路由与缓存身份契约（严守 L04，零 `auto-lang-ace-host`/`ace-core`/`ace-frontend-autoparser` 依赖）；
   - 提供可独立执行的显式 AACE 候选 CLI 入口，覆盖真实多模块 Auto 工程的 5 个核心动作：`check`、`run`（`aav`）、`build`（`aac` + 原生链接）、`emit-rust`（`aa2r` + `cargo build --offline --locked`）、`gen-frontend`（`auto-parser-auto` 方言重生成），全程零调用 Rust `project.rs` 与手写 RACE；
2. **可重定位离线 Spark ARM64 AACE SDK 打包器与独立消费验证**：
   - 交付 `scripts/m8_sdk_package.py`，将冻结的 `aac1053-compile.exe`（生成式五模块）、`aav`、`aa2r`、`auto-parser-auto`、生成式前端配置包、标准库源码、Spark ARM64 `runtime-dev` 静态归档与签名清单打包为**无源码树、无符号链接、无绝对路径**的独立离线 SDK 目录；
   - 在仓库外的全新干净目录（最小 `PATH`、`CARGO_NET_OFFLINE=true`）独立消费该 SDK：完成普通多模块工程 `check`/`run`/`build`/`emit-rust`、自定义方言插件重建、版本升级（v1 → v2）与损坏回退（v2 损坏自动回退 v1 复跑通过）；
3. **严格隔离与 fail-closed 负控**：
   - 缺失任一核心二进制、篡改清单/前端包摘要、传入错目标归档（`EM_X86_64`）、企图复用 RACE 缓存目录或伪造 `AUTO_ACE_IMPL` 时，全部在执行前具名拒绝且零启动 RACE；
   - 省略 `--ace-impl` 时默认走 RACE，且实测零 AACE 磁盘探测、零 AACE 子进程启动。

## 2. 架构方案

1. **中性契约层 `crates/auto-host-runtime/src/aace_cli.rs`（新增）**：
   - 定义 `AaceSdkManifest`（`schema = "m8.aace-sdk/1"`）、`AaceCliCommand`（`Check | Run | Build | EmitRust | GenFrontend`）、`AaceCacheNamespace`（强制将 `ace_impl=auto`、`sdk_digest`、`frontend_digest`、`target_triple` 纳入缓存根路径，物理阻断与 RACE 共享缓存）；
   - 严格保持 `auto-host-runtime` 零 `ace-core`/`auto-lang-ace-host`/`ace-frontend-autoparser` 依赖（由 `aace-module-dependencies.py --check --check-m8-isolation` 护航）。
2. **独立显式 AACE 候选 CLI 驱动（`crates/auto-lang-ace-host/examples/m8-aace-cli.rs`）**：
   - 解析 `--ace-impl=rust|auto`（沿用 `auto_host_runtime::parse_ace_impl_with_env`，省略默认 `rust`）；
   - 当 `--ace-impl=auto` 时，严格从 `--sdk-root <dir>` 校验 `m8.aace-sdk/1` 清单与工具 SHA-256，绝不调用 `auto_lang_ace_host::install()` 或 `auto_lang_ace_host::project`，直接派发纯 Auto `aac`/`aav`/`aa2r`/`auto-parser-auto` 子进程完成多模块工程检查与执行，并输出结构化 JSON 收据（含实际调用路径、工具哈希、缓存身份、`race_invocations = 0`、`project_rs_invocations = 0`）；
   - 当 `--ace-impl=rust` 或省略时，仅执行既有 RACE 路径（`aace_invocations = 0`），不读取或探测 `--sdk-root`。
3. **离线 SDK 打包与自测脚本 `scripts/m8_sdk_package.py` & `scripts/test_m8_sdk_package.py`**：
   - `--build-sdk --out "$P/sdk-v1"`：从已制备的 M8 工件（不隐式调用 `cargo build` 编译工具链，缺件显式提示制备命令）组装独立可重定位离线 SDK 目录并写出 `sdk-manifest.json`，同时用 `scripts/m8_isolation_audit.py` 验证零 RACE / 零手写语法机 / 零绝对路径 / 零符号链接；
   - `--verify-relocated --sdk "$P/sdk-v1" --workdir "$P/consumer"`：将 SDK 拷贝到仓外路径并运行 5 项产品工作流 + 方言插件重建 + v1→v2 升级与坏 v2 回退 v1 演练；
   - `test_m8_sdk_package.py`（`<= 10.000s`，零隐式构建）：校验 SDK 清单 Schema、绝对路径扫描、缺件/篡改/错目标/跨轨缓存串扰负控。

## 3. 技术栈

Spark Linux ARM64（`aarch64-unknown-linux-gnu`）、Rust `auto-host-runtime` & `auto-lang-ace-host` example、Python 3、纯 Auto `aac`/`aav`/`aa2r`/`auto-parser-auto` 静态 ELF64 工件。绝不修改 `crates/auto-host-runtime/src/host_runtime/time_shims.rs`（用户 WIP），也不触碰 `auto-man` 生产默认 CLI 切换（留 M8.5-E）。

## 4. 需求分析与背景调查

- [M8 专项路线图 §1–2](../design/strategy/v06-m8-delivery-roadmap.md#batch1) · [Design 78 §5](../design/78-v06-aace-and-product-architecture.md#cutover) · [M6 统一服务签收清单 `SVC-01`/`SVC-13`](../guides/m6-service-signoff-checklist.md) · [M7 统一自举签收清单](../guides/m7-bootstrap-signoff-checklist.md)
- 实盘现状：
  - M5 `PLAN-1460` 已在 `crates/auto-host-runtime/src/ace_impl.rs` 交付 `--ace-impl=rust|auto` 契约与 `m5-ace-impl` 研究驱动，但当时仅覆盖 `M4PC/1` 单次项目检查；
  - M7 已交付完整纯 Auto `aac`、`aav`、`aa2r` 与 `auto-parser-auto`，但四组件尚未装配为仓外独立离线 SDK 与统一脱 `project.rs` 显式 AACE CLI 候选；
  - 现有 `auto-man@599270eb` 保持 RACE 默认，M8 期间只读保留，不提前切换产品默认入口。

## 5. 详细设计

1. **`crates/auto-host-runtime/src/aace_cli.rs` & `lib.rs`**：新增 `AaceSdkManifest`、`validate_sdk_manifest`、`AaceCacheNamespace` 及单元测试（含跨轨缓存冲突拒绝、绝对路径/相对越界拒绝、摘要篡改拒绝）。
2. **`crates/auto-lang-ace-host/examples/m8-aace-cli.rs`**：实现 `--ace-impl=auto|rust` 显式分发，支持 `check`、`run`、`build`、`emit-rust`、`gen-frontend` 五个子命令，并在 `--ace-impl=auto` 路径零引用 `project.rs`、`ace-frontend-autoparser` 及手写 RACE。
3. **`scripts/m8_sdk_package.py` & `scripts/test_m8_sdk_package.py`**：实现离线 SDK 装配、仓外重定位验证、方言插件重建、v1→v2 升级与回退演练，接入 `m8_isolation_audit.py` 门禁。
4. **`docs/guides/m8-aace-cli-and-sdk.md`**：记录离线 SDK 目录规范、显式 `--ace-impl=auto` CLI 用法、脱 `project.rs` 证明、升级/回退步骤与故障排查命令。

### 规范增量

- **SD-1510-01**：目标文件 [Design 78 §5](../design/78-v06-aace-and-product-architecture.md#cutover) 与 [docs/guides/m8-aace-cli-and-sdk.md](../guides/m8-aace-cli-and-sdk.md)。
  - **变更前**：显式 `--ace-impl=auto` 仅存在 M5 单次 `M4PC/1` 检查原型，尚无脱 `project.rs` 的完整 `aac`/`aav`/`aa2r`/`auto-parser-auto` CLI 与离线 SDK 候选包。
  - **变更后**：建立 `m8.aace-sdk/1` 可重定位离线 Spark ARM64 AACE SDK 与显式 `--ace-impl=auto` CLI 候选（覆盖 `check`/`run`/`build`/`emit-rust`/`gen-frontend` 及方言重建/升级回退），零调用 `project.rs`/`ace-frontend-autoparser`/RACE，且默认省略 `--ace-impl` 继续保持 RACE 零 AACE 调用。关联 `AC-01`、`AC-02`、`AC-03`。

## 6. 测试设计

```bash
set -euo pipefail
P="$HOME/autostack/plan-artifacts/plan-1510"
mkdir -p "$P/tmp" "$P/sdk-v1" "$P/consumer"
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" CARGO_BUILD_JOBS=4 RUSTC_WRAPPER=""

# 1. 中性层与 CLI 单元/集成测试
cargo test --offline --locked -p auto-host-runtime --lib aace_cli
cargo build --offline --locked -p auto-lang-ace-host --example m8-aace-cli

# 2. 离线 SDK 打包 + 仓外重定位消费 + 升级回退 + 隔离门禁
python3 -B scripts/m8_sdk_package.py --build-sdk --out "$P/sdk-v1"
python3 -B scripts/m8_isolation_audit.py --audit-closure "$P/sdk-v1" --out "$P/audit"
python3 -B scripts/m8_sdk_package.py --verify-relocated --sdk "$P/sdk-v1" --workdir "$P/consumer"
python3 -B scripts/test_m8_sdk_package.py
python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation
```

- V-01 / AC-01：**PASS** — 仓外重定位消费目录 `$P/consumer` 实跑 5 项核心工作流（真实多模块工程 `main.at` + `util.at`）：
  - `check`：`verdict = "clean"`（`hir_bytes = 2540`），非法工程返回结构化 `diagnostics`（`bind.unresolved`），`race_invocations = 0`、`project_rs_invocations = 0`；
  - `run`：`aac` → `s.abc`（`743 B`）→ 纯 Auto `aav` 静态 ELF64 执行，`aav_status = "OK"`、`aav_result = "i32:42"`、`aav_steps = 52`、`aav_live_allocs = 0`、`race_invocations = 0`、`project_rs_invocations = 0`；
  - `build`：`aac` → `s.abc` → `ace-aac-bridge.exe` → `ld.lld` 产出独立静态 ARM64 ELF64（`4,712 B`，`EM_AARCH64`，0 `PT_INTERP`/0 `PT_DYNAMIC`），实跑退出码 `42`，`race_invocations = 0`、`project_rs_invocations = 0`；
  - `emit-rust`：`aac` 验证 HIR → 纯数据格式映射 → 纯 Auto `aa2r` 静态 ELF64 发射 4 文件零外部依赖 Rust 工程（`Cargo.toml`, `src/{aa2r_rt,main,util}.rs`）→ `CARGO_NET_OFFLINE=true cargo build --offline` 实跑退出码 `0`、输出 `value:42`，`race_invocations = 0`、`project_rs_invocations = 0`；
  - `gen-frontend`：纯 Auto `auto-parser-auto.elf` 离线重生成 `aac`（5/5 模块与 SDK 锁版逐字节一致，`combined_sha256 = 0bd89cc1bad89d70…`）与方言 `age-component`（5/5 模块，`combined_sha256 = 886f8e4a2536e99c…`），`race_invocations = 0`、`project_rs_invocations = 0`。
- V-02 / AC-02：**PASS** — 离线 SDK `$P/sdk-v1`（`sdk_digest = 2d33ca91844c6757880b4a3da26598b2d65101c4aa275ea4fafca555bf127bf7`，5 工具 + 5 生成式前端 + 58 stdlib + 2 ARM64 静态运行库 + 1 语法源）通过 `m8_isolation_audit.py --audit-closure`（`files=73, symlinks=0, violations=0`）；升级 `v1 → v2`（`v2_sdk_digest = 973952f2709f02e2…`，独立 `cache_key`）通过；篡改 `v2` `bin/aav` 被 `aace.sdk/digest-mismatch` 拒控（`race_invocations=0, aace_invocations=0`）并自动回退 `v1` 复跑得 `i32:42`。
- V-03 / AC-03：**PASS** — 全部 5 项负控（缺件 `aace.sdk/missing-file`、清单摘要篡改 `aace.sdk/digest-mismatch`、错目标 `EM_X86_64` 归档 `aace.sdk/wrong-target`、RACE 缓存冲突 `aace.cache/race-collision`、非法 `AUTO_ACE_IMPL` `ace.impl/unknown`）均在执行前 fail-closed 拒绝（`rc=2`, `race_invocations=0`）；省略 `--ace-impl` 走 RACE 默认且 `origin=default_omitted, sdk_probed=false, race_invocations=1, aace_invocations=0`。
- V-04 / AC-04：**PASS** — `cargo test --offline --locked -p auto-host-runtime --lib aace_cli`（5 passed / 0 failed, `0.01s`）、`test_m8_sdk_package.py`（9 passed / 0 failed, `0.018s <= 10.000s`）、`aace-module-dependencies.py --check --check-m8-isolation`（`pass`, `auto-host-runtime=67 .rs (0 forbidden), violations=0`）与 `test_m8_isolation_audit.py`（`3.474s`）全绿；`crates/auto-host-runtime/src/host_runtime/time_shims.rs` 零改动。
- 状态：`reviewed`（`T-05` 独立复审通过，待 `T-06` 合并收口）。

## 7. 验收标准

- AC-01 · work：交付中性 `auto-host-runtime::aace_cli` 与显式 `--ace-impl=auto` 净仓 CLI，5 项核心命令在仓外真实多模块工程全通且零调用 `project.rs`/`ace-frontend-autoparser`/RACE。
- AC-02 · work：交付可重定位离线 Spark ARM64 AACE SDK（`m8.aace-sdk/1`）并通过 `m8_isolation_audit.py`、方言重建、v1→v2 升级与坏包回退验证。
- AC-03 · work：全部 fail-closed 负控与默认 RACE 零 AACE 调用证明通过，`aace-module-dependencies.py --check --check-m8-isolation` 与 `test_m8_sdk_package.py`（`<= 10.000s`）全绿。
- AC-04 · review / merge：独立复审在仓外干净目录复跑离线 SDK 与负控，确认 `time_shims.rs` 零触碰，合入 `master`、落 `SD-1510-01`、发布报告并归档清理。

## 8. 执行步骤

- [x] T-01 · work · 依 `PLAN-1507` 清单与 `PLAN-1508` 生成式全主体工件，定稿 `m8.aace-sdk/1` 与 `AaceCacheNamespace` 契约。
- [x] T-02 · work · 在 `crates/auto-host-runtime/src/aace_cli.rs` 实现中性清单、缓存隔离校验与单测（严守 L04，零触碰 `time_shims.rs`）。
- [x] T-03 · work · 实现 `crates/auto-lang-ace-host/examples/m8-aace-cli.rs`（`check`/`run`/`build`/`emit-rust`/`gen-frontend` 显式 AACE 路由与默认 RACE 隔离）。
- [x] T-04 · work · 实现 `scripts/m8_sdk_package.py`、`scripts/test_m8_sdk_package.py` 与 `docs/guides/m8-aace-cli-and-sdk.md`，完成 Spark 仓外重定位消费、方言重建与升级回退实测，提交至专树 `plan-1510-dev`（worktree `~/.codex/worktrees/plan-1510`）。
- [x] T-05 · review · 独立复审在仓外目录复跑 SDK 消费、升级回退、全部负控与依赖门禁，记录 `docs/reviews/plan-1510.md`。
- [x] T-06 · merge · 跑受影响固定组并集、合入 `master`、落 `SD-1510-01`、同步路线图、发布报告并归档清理。（已合入 `master`，报告 [plan-1510.md](../reports/plan-1510.md)）

## 9. 复审记录

- 2026-12-27 · stage: new · PLAN-1510 r1 · outcome: pass · next: 等待用户确认 M8 首批四案并在 `PLAN-1507`/`PLAN-1508` 就绪后进入 work（semantic baseline: `auto-lang@ec0e41fe15` / `v0.6-M7`, [M8 专项路线图](../design/strategy/v06-m8-delivery-roadmap.md#batch1)）。
- 2026-12-27 · stage: work · PLAN-1510 r1 · outcome: execution_done · next: `T-05` 独立复审（`plan-1510-dev`, worktree `~/.codex/worktrees/plan-1510`; 实测 5 命令全通、SDK 隔离审计 `files=73, symlinks=0, violations=0`、v1→v2 升级与坏 v2 回退 v1 全通、5 负控与默认 RACE 零 AACE 调用全通、`time_shims.rs` 零触碰）。
- 2026-12-27 · stage: review · PLAN-1510 r1 · outcome: pass · next: merge（`T-06`；`reviewed_commit: 18484b904184e3eea1cee3080e7c944230ce5ee6`, `review_scope: final`, `supersedes_spec_components: []`, `new_spec_components: []`, `touched_goals: []`, 详见 [plan-1510.md](../reviews/plan-1510.md)）。

## 10. 待澄清事项

- 无阻断性未决设计问题；待用户确认 M8 首批四案（`PLAN-1507`～`1510`）授权进入实施。
