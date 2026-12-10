---
plan_id: PLAN-1318
status: executing               # drafting → executing → execution_done → reviewed → archived
feature_name: 旧 A2X (rust_backend) 与全部 VM 残迹彻底清零
author: [Antigravity]
created_at: 2026-12-10
updated_at: 2026-12-10
depends_on: [PLAN-1317]

# /auto-plan:review 结束时填写：
supersedes_spec_components: []
new_spec_components: []
touched_goals: [GOAL-002, GOAL-008]

affects: [auto-generation-core, auto-api-gen, auto-lang-core, auto-lang-ace-host, auto-cache, auto-web, auto-man, auto-ui, auto-os]
current_step: 1
total_steps: 4
---

# [PLAN-1318] 旧 A2X (`rust_backend`) 与全部 VM 残迹彻底清零

## 变更摘要

2026-12-10 r1。承接 [PLAN-1317](archive/1317-legacy-autovm-trans-physical-deletion.md)，一次性清零旧引擎退役后残余的全部外围 A2X / VM 痕迹并将仍具产品价值的入口改接 ACE 真实引擎：
1. 将仅剩两条旧 `rust_backend`（38,195 行）生产消费链（`auto-generation-core/src/shared_generation.rs` 与 `auto-web/src/api_gen.rs`）迁至 ACE `ace-a2x-rust` / `auto-lang-ace-host::rust_transpile`，并整目录物理删除 `crates/auto-generation-core/src/rust_backend/`；
2. 物理删除 `stdlib/` 下 26 个 `*.vm.at` 文件及相关安装包/分发清单元数据（`man-install.py` / `web-install.py` / `delivery.rs` / `rust_ui.rs` / `stdlib_assembly` / `vue.rs` `AppViewport.vm.at`）；将用户入口（`auto eval`/`parse`/`repl`/`debug`、`auto-web run`、`mcp/server.rs`、`auto-ui-runtime` `run_desktop_*`）由 `vm-retired` 拒启桩切换至 ACE 执行引擎；移除纯废弃开关/变体（`OldRepl`、`ConfigEngineChoice::LegacyVm`、`-r vm`、`--server vm`）并更名迁出 `vm_thread_stack_size()`；
3. 解耦并物理删除 `crates/auto-lang/test/{vm,a2r,a2c,a2ts,cookbook}/`（4,469 文件）、`packages/aavm/`、`scratch/p532/`、`scripts/aavm*`、`scripts/gen-aavm2-unit.py`、`test/parity/` 与 `crates/auto-cache/src/trans.rs`；一并修复 3 组 `master` 预存基线红灯（`aac_baseline` + `obligation_ledger` 11 项文档 hash、`plan803_asset_facade_tests` 3 项、`test_plan522_016_corpus_helpers_emitted` 1 项）。

## 目标

1. 实现旧 A2X（`rust_backend` 38,195 行）100% 物理归零，`auto-api-gen` / `auto-web` / `auto-ui-tools` 后端生成全部由 ACE A2R 承担；
2. 实现 26 个 `*.vm.at`、旧 `vm-retired` 占位桩（转真 ACE 或删除纯旧开关）与旧 VM/AAVM 研究语料（4,469+ 文件）及 `auto-cache/src/trans.rs` 彻底清场；
3. 顺手清偿 3 组长期存在的 `master` 基线红灯，实现跨 6 仓冷编、单测、安装包 E2E 全绿。

## 架构方案

- **A2R 切换**：为 `auto-generation-core` 与 `auto-web/src/api_gen.rs` 构建 ACE A2R 后端适配器（消费 `ace-core` + `ace-a2x-rust` / `auto-lang-ace-host::rust_transpile`），保证 HTTP `db.rs` / 内联 endpoint handler / Tauri `tauri_backend.rs` 产出可编译并通过既有集成/E2E 验收后，删除 `crates/auto-generation-core/src/rust_backend/`；
- **入口转接 vs 废弃剔除**：凡仍承担 CLI/MCP/HTTP/桌面职责的入口接入 ACE（`ace-av` / `age-ace-session` / `--ace-min`）；纯粹为旧 VM 存在的标志/枚举变体与 `.vm.at` 资产直接删除；
- **语料解耦**：将 `legacy_a2*_parity_1297.rs` 与 `test/vm` 等磁盘路径解耦（已内嵌源码字符串的用标示标签或纯字符串 ID 替代路径常量），移除 `inventory_helpers`/`util.rs`/`frontend_helpers.rs`/`auto_playground` 对 `packages/aavm`、`test/{vm,a2r,cookbook}`、`test/parity` 的运行时路径假定后整树删除。

## 需求分析与背景调查

根据 PLAN-1317 收尾审计与全 7 仓实测扫描：
- `crates/auto-generation-core/src/rust_backend/` 含 **38,195 行** Rust 代码（PLAN-1315 从 `auto-lang-core/src/trans/rust/` 与 `trans/escape/` 整体迁入）；
- `stdlib/` 仍保留 **26 个** `*.vm.at` 文件，`man-install.py:34`、`web-install.py`、`delivery.rs:60`、`rust_ui.rs:5202` 仍列 `stdlib/auto/image.vm.at`，`vue.rs:11331` 仍发射 `AppViewport.vm.at`；
- `crates/auto-lang/test/{vm(1886), a2r(908), a2c(656), a2ts(299), cookbook(720)}` 共 **4,469 个文件**，加上 `packages/aavm/`、`scripts/aavm*`、`test/parity/`、`crates/auto-cache/src/trans.rs` 与 `scratch/p532/`。

## 详细设计

1. **T-03 优先推进语料/缓存清场与基线转绿**（降低工作区噪音，保障门禁基线纯绿）；
2. **T-02 推进 `*.vm.at` 删除、废弃变体移除与活跃入口转接 ACE**；
3. **T-01 推进 `shared_generation.rs` + `auto-web/api_gen.rs` 切换至 ACE A2R 并删除 `rust_backend/`**；
4. **T-04 跨 6 仓冷编、全量相关测试与 `man-install`/`web-install` 终验**。

## 测试设计

- `auto-lang`：`cargo test -p auto-cache`、`cargo test -p auto-generation-core`、`cargo t daily`（0 失败，含 `aac_baseline` & `obligation_ledger`）、`cargo t stdlib`、`cargo t s2s http ffi`、`ace-m2-build --test retirement_gate_987`；
- `auto-web`：`cargo nextest run --offline --workspace`（含 `api_gen`、`http_runtime`）；
- `auto-man`：`auto-man-runtime --lib`、`auto --bin auto`、`plan803_asset_facade_tests`（全绿）；
- `auto-ui`：`auto-ui-compiler --lib`（含 `test_plan522_016_corpus_helpers_emitted` 全绿）、`auto-ui-tools --features ace-vue`、`age-ace-session`；
- `auto-os`：default & `--features ace-min` 编译与单测；
- 全 6 仓空 target 冷编与 `man-install.py`（3 profile）+ `web-install.py` 安装验证。

## 验收标准

| ID | owner_stage | 关闭条件 |
|---|---|---|
| AC-ZERO-RUST-BACKEND | work | `crates/auto-generation-core/src/rust_backend/` 物理零存在，`auto-api-gen`/`auto-web`/`auto-ui-tools` 后端生成全部经 ACE A2R 且测试全绿。 |
| AC-ZERO-VM-REMNANTS | work | `stdlib/**/*.vm.at` 零存在，`AppViewport.vm.at`/`OldRepl`/`LegacyVm`/`vm_thread_stack_size` 清零，活跃入口全接 ACE。 |
| AC-ZERO-LEGACY-CORPORA-AND-GREEN-BASELINES | work | `crates/auto-lang/test/{vm,a2r,a2c,a2ts,cookbook}/`、`packages/aavm/`、`test/parity/`、`auto-cache/src/trans.rs` 物理删除，3 组 `master` 预存红灯全部转绿。 |
| AC-WORKSPACE-AND-INSTALL-GREEN | review | 跨 6 仓冷编与 `man-install.py`/`web-install.py` 全绿，独立复审与归档完成。 |

## 执行步骤

- [ ] T-01 · work · 迁移 `auto-generation-core/src/shared_generation.rs` 与 `auto-web/src/api_gen.rs` 至 ACE A2R，物理删除 `crates/auto-generation-core/src/rust_backend/`。
- [ ] T-02 · work · 物理删除 26 个 `*.vm.at` 与分发清单引用，移除纯废弃 VM 开关与 `vm_thread_stack_size`，并将活跃命令行/MCP/Web/桌面入口转接 ACE 引擎。
- [ ] T-03 · work · 物理删除 `crates/auto-lang/test/{vm,a2r,a2c,a2ts,cookbook}/`、`packages/aavm/`、`scratch/p532/`、`scripts/aavm*`、`test/parity/`、`auto-cache/src/trans.rs`，并修复 3 组 `master` 预存基线红灯。
- [ ] T-04 · review/merge · 全 6 仓冷编、测试与 `man-install`/`web-install` 验收，独立复审、合入并归档。

## 复审记录

- 2026-12-10：stage: executing，基于 PLAN-1317 收尾审计建档并启动执行。
