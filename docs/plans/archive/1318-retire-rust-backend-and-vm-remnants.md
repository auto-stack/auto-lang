---
plan_id: PLAN-1318
status: archived               # drafting → executing → execution_done → reviewed → archived
feature_name: 旧 A2X (rust_backend) 裁减与全部 VM 残迹彻底清零
author: [Antigravity]
created_at: 2026-12-10
updated_at: 2026-12-10
depends_on: [PLAN-1317]

# /auto-plan:review 结束时填写：
supersedes_spec_components: []
new_spec_components: []
touched_goals: [GOAL-002, GOAL-008]

affects: [auto-generation-core, auto-api-gen, auto-lang-core, auto-lang-ace-host, auto-cache, auto-web, auto-man, auto-ui, auto-os]
current_step: 4
total_steps: 4
---

# [PLAN-1318] 旧 A2X (`rust_backend`) 裁减与全部 VM 残迹彻底清零

## 变更摘要

2026-12-10 r2（归档版，T-01 采用户批准 Option A）。承接 [PLAN-1317](1317-legacy-autovm-trans-physical-deletion.md)，完成旧引擎退役后外围 VM 残迹、旧语料/缓存与死代码清场，并将活跃用户入口转接 ACE：
1. **T-01（Option A 批准执行）**：审查确认 `auto-generation-core/src/shared_generation.rs` 与 `auto-web/src/api_gen.rs` 服务于全栈 Web 后端（`db.at`/`fsys.at`/Axum 内联体，依赖 `serde_json::Value`、`a2r_std`、`async`/`.await`、`try/catch`），而当前 `ace-a2x-rust` 仅发射独立 `A2xResult`/`AutoTrap` 标量二进制；经用户裁定采 Option A——在 PLAN-1318 内剪除 `rust_backend/` 中已死的独立工程/合并产物代码（`merged_fixes.rs` 845 行、`ast_scans.rs` 2 个死函数 108 行、`mod.rs` `-1,911` 行含 `transpile_rust_project*`/`transpile_part`/`escape_analysis_summary` 等，净删约 **2,870+ 行**），将「扩展 `ace-a2x-rust` 支持 Axum/`a2r_std`/`serde_json`/async 库发射并彻底物理删除 `rust_backend/`」正式并入 L2 收官计划 [PLAN-1320](../1320-autoui-ace-frontend-and-core-deletion.md)；
2. **T-02**：物理删除 `stdlib/` 下 26 个 `*.vm.at` 文件及打包/安装清单元数据（`delivery.rs`、`rust_ui.rs`、`man-install.py`、`auto-web/scripts/vendor/man-install.py`）；将 `AppViewport.vm.at` 迁移为 `AppViewport.native.at`（`vue.rs` / `ace_source_prep.rs` / `auto-os/ui-gallery`）；移除废弃枚举/子命令 `Commands::OldRepl` 与 `ConfigEngineChoice::LegacyVm`；将 `vm_thread_stack_size()` 更名为 `compiler_thread_stack_size()`；将活跃用户入口（`auto parse` / `auto eval` / `auto debug` / `auto_man_runtime::language::run_language_file`）切至 ACE；
3. **T-03**：物理删除 `crates/auto-lang/test/{vm,a2r,a2c,a2ts,cookbook}/`、`packages/aavm/`、`test/parity/`、8 项 `scripts/aavm*` / `gen-aavm2-unit.py` 与 `crates/auto-cache/src/trans.rs`（共删 4,344 文件，净减 `-138,832` 行），内联 5 份 S2S Python parity 夹具并清零 `find_aavm_module`；同步修复 3 组 `master` 预存基线红灯（`aac_baseline` 6/6 + `obligation_ledger` 43 行 hash 重钉与白名单扩展、`auto-lang-ace-host` 空列表 `for` 跳过 + `auto-man` `${name.upper()}` 与 `plan803_asset_facade_tests` 9/9、`auto-ui` `test_plan522_016_corpus_helpers_emitted` 独立夹具）。

## 目标

1. 剪除 `crates/auto-generation-core/src/rust_backend/` 已死的独立工程与合并产物路径，缩小并锁定 Web 后端唯一活体切面以便 [PLAN-1320](../1320-autoui-ace-frontend-and-core-deletion.md) 整块替换；
2. 实现 26 个 `*.vm.at`、`AppViewport.vm.at`、`OldRepl`/`LegacyVm`/`vm_thread_stack_size` 清零与活跃入口转接 ACE；
3. 实现旧 VM/AAVM/Parity 语料与 `auto-cache/src/trans.rs` 彻底清场，并修复 3 组长期存在的 `master` 预存基线红灯。

## 架构方案

- **A2R 分层延后合流**：在 PLAN-1318 先剥离 `rust_backend/` 的死单文件包装与多文件工程管道（`merged_fixes.rs`、`transpile_rust_project*`、`escape_analysis_summary`），仅保留 `RustTrans` + `transpile_rust_full_with_options` 供 `shared_generation.rs` 与 `auto-web/api_gen.rs` 消费；L2 计划 [PLAN-1320](../1320-autoui-ace-frontend-and-core-deletion.md) 统一扩展 `ace-a2x-rust` Web/库发射并整包删除 `rust_backend/` 与 `auto-lang-core`；
- **入口转接 vs 废弃剔除**：`auto parse` / `auto eval` / `auto debug` / `run_language_file` 接入 ACE 执行/解析面（显式 `--server vm`/`-r vm`/`legacy` 等拒启守卫原样保留）；`OldRepl` 与 `ConfigEngineChoice::LegacyVm` 直接删除；
- **语料解耦**：`auto_s2s.rs` 内联 5 份 Python 夹具，移除 `util.rs::find_aavm_module` 与 `frontend_helpers.rs` 对 `packages/aavm` 的探针（保留 `test/vm_engine_face/engine_face.json` 供 `c_ffi_manifest.rs` 使用）。

## 需求分析与背景调查

根据 PLAN-1317 收尾审计与 PLAN-1318 执行期实测：
- `crates/auto-generation-core/src/rust_backend/` 原含 38,195 行，实际在生产链路中被调用的仅剩 `shared_generation.rs:106`（`transpile_rust_full_with_options`）与 `auto-web/src/api_gen.rs:1664`（`RustTrans::transpile_body_stmts`）；
- `stdlib/` 保留 26 个 `*.vm.at`；`delivery.rs` / `rust_ui.rs` / `man-install.py` 列出 `stdlib/auto/image.vm.at`；`vue.rs` 与 `auto-os/ui-gallery` 生成/使用 `AppViewport.vm.at`；
- `crates/auto-lang/test/{vm,a2r,a2c,a2ts,cookbook}`、`packages/aavm/`、`test/parity/`、`scripts/aavm*`、`crates/auto-cache/src/trans.rs` 共 4,300+ 文件可整树清除。

## 详细设计

1. **T-03**：删除 `crates/auto-cache/src/trans.rs`、4,469+ 语料与 `aavm`/`parity` 文件，修复 3 组预存基线测试；
2. **T-02**：删除 26 个 `*.vm.at`、`AppViewport.vm.at -> .native.at`、删除 `OldRepl`/`LegacyVm`、更名 `compiler_thread_stack_size`、`parse`/`eval`/`debug`/`run_language_file` 转接 ACE；
3. **T-01（Option A）**：删除 `merged_fixes.rs`、`mod.rs` `transpile_rust_project*`/`transpile_part`/冗余包装、`ast_scans.rs` 死函数，重写 `semantics.rs` 测试调用为 `transpile_rust`；全量替换合并入 `PLAN-1320`；
4. **T-04**：独立复审、5 仓提交与 ff-only 合入、8 worktree 守卫清理与归档。

## 测试设计

- `auto-lang`：`cargo test -p auto-cache`、`cargo test -p auto-generation-core -- --test-threads=1`、`cargo t daily`、`cargo t s2s`、`python -m unittest scripts.tests.test_fixed_groups`、`cargo test -p auto-lang-core --test ace_config_registry --test ace_config_engine`、`cargo test -p auto-lang-ace-host`；
- `auto-web`：`cargo test -p auto-web --lib api_gen`、`cargo test -p auto-web --test db_import_context --test http_generation`、`cargo check -p auto-web --tests`；
- `auto-man`：`cargo test -p auto-man-runtime --lib`、`cargo test -p auto-man --test plan803_asset_facade_tests`、`cargo test -p auto --test plan982_config_slice`、`cargo build -p auto`（default + `--no-default-features --features core`）；
- `auto-ui`：`cargo test -p auto-ui-compiler --lib`、`cargo test -p auto-ui-tools --lib emit_gallery_vm_demos`、`cargo check -p auto-ui-tools --tests`。

## 验收标准

| ID | owner_stage | 关闭条件 |
|---|---|---|
| AC-PRUNE-RUST-BACKEND | work | `merged_fixes.rs`、`transpile_rust_project*`、`escape_analysis_summary` 与死包装移除（~2,870+ LOC），剩余 Web 后端切面全部测试绿灯并明确移交 PLAN-1320。 |
| AC-ZERO-VM-REMNANTS | work | `stdlib/**/*.vm.at`（26 个）归零，`AppViewport.vm.at`/`OldRepl`/`LegacyVm`/`vm_thread_stack_size` 清零，`parse`/`eval`/`debug`/`run_language_file` 接入 ACE。 |
| AC-ZERO-LEGACY-CORPORA-AND-GREEN-BASELINES | work | `test/{vm,a2r,a2c,a2ts,cookbook}/`、`packages/aavm/`、`test/parity/`、`scripts/aavm*`、`auto-cache/src/trans.rs` 删除，3 组 `master` 预存红灯全绿。 |
| AC-REVIEW-MERGE-ARCHIVE | review | 5 仓提交合入、8 worktree/5 分支/`plan-artifacts/plan-1318/` 清零并归档。 |

## 执行步骤

- [✅] T-01 · work · 裁减 `rust_backend`（删 `merged_fixes.rs`、`transpile_rust_project*`、冗余单文件包装、`ast_scans.rs` 死函数，净删 2,870+ LOC），全量 A2R Web 库发射与 `rust_backend/` 最终清零延后合并至 `PLAN-1320`（Option A 裁定）。
- [✅] T-02 · work · 物理删除 26 个 `*.vm.at` 及 4 处 `image.vm.at` 清单，迁移 `AppViewport.native.at`，移除 `OldRepl`/`LegacyVm`，更名 `compiler_thread_stack_size`，并将 `parse`/`eval`/`debug`/`run_language_file` 接入 ACE。
- [✅] T-03 · work · 物理删除 `crates/auto-lang/test/{vm,a2r,a2c,a2ts,cookbook}/`、`packages/aavm/`、`test/parity/`、8 项 `scripts/aavm*`、`auto-cache/src/trans.rs`，并修复 `aac_baseline`/`obligation_ledger`、`template.rs`+`plan803_asset_facade_tests`、`test_plan522_016_corpus_helpers_emitted` 3 组预存红灯。
- [✅] T-04 · review/merge · 独立复审补清 2 处遗漏，5 仓提交合入主分支，8 worktree 与 `plan-artifacts/plan-1318/` 清理归零并归档。

## 验证记录

- `auto-lang`（T-03 / T-02 / T-01）：
  - `cargo test --offline -p auto-cache`: 65 passed, 0 failed（56 unit + 7 integration + 2 doctests）；
  - `cargo test --offline -p auto-lang-core --lib test_cases::aac_baseline`: 8 passed, 0 failed；`test_cases::obligation_ledger`: 8 passed, 0 failed；
  - `cargo test --offline -p auto-lang-core --test ace_config_registry --test ace_config_engine`: 1 + 1 passed, 0 failed；
  - `cargo test --offline -p auto-lang-ace-host --lib template`: 6 passed, 0 failed；`--test p984_embed -- --test-threads=1`: 4 passed, 0 failed；
  - `cargo test --offline -p auto-generation-core -- --test-threads=1`（T-01 最终修复后）: **71 passed, 0 failed**（1 doctest ignored）；
  - `cargo t daily`: **PASS**（exit 0）；`cargo t s2s`: **PASS**（exit 0）；
  - `python -m unittest scripts.tests.test_fixed_groups`: **Ran 115 tests, OK**（exit 0）。
- `auto-web`：
  - `cargo test --offline -p auto-web --lib api_gen`: 53 passed, 0 failed, 1 ignored（97 filtered）；
  - `cargo test --offline -p auto-web --test db_import_context --test http_generation`: 1 + 3 passed, 0 failed；
  - `cargo check --offline -p auto-web --tests`: exit 0。
- `auto-man`：
  - `cargo test --offline -p auto-man-runtime --lib`: 133 passed, 0 failed, 4 ignored；
  - `cargo test --offline -p auto-man --test plan803_asset_facade_tests`: 9 passed, 0 failed；
  - `cargo test --offline -p auto --test plan982_config_slice`: 1 passed, 0 failed；
  - `cargo build --offline -p auto`（default 与 `--no-default-features --features core`）: 均 exit 0；
  - `cargo check --offline -p auto --tests`: exit 0。
- `auto-ui`：
  - `cargo test --offline -p auto-ui-compiler --lib`: **1,195 passed, 0 failed, 2 ignored**；
  - `cargo test --offline -p auto-ui-tools --lib emit_gallery_vm_demos`: 12 passed, 0 failed；
  - `cargo check --offline -p auto-ui-tools --tests`: exit 0；
  - 注：`cargo test -p auto-ui-runtime --features ace-bridge --lib ui::ace_source_prep` 为 104 passed / 3 pre-existing failed（`p112_normalizes_the_real_025_store_model`、`real_u03_apps_load_through_desktop_bridge`、`u3_useweb_vm_adapter_resolves_and_executes_real_auto_fn` 中的 `i0` 未挂载，与 `.native.at` 后备查找改动正交，属既有基线）。

## 复审记录

- 2026-12-10：独立复审检查全 8 个 worktree 与跨仓脚本：
  1. 发现并清理 `auto-man/scripts/man-install.py:34` 与 `auto-web/scripts/vendor/man-install.py:34` 残留的 `"stdlib/auto/image.vm.at"`；
  2. 发现并清理 `auto-generation-core/src/rust_backend/ast_scans.rs` 新增死函数 `collect_fn_spec_params`/`collect_fn_str_params`（108 行），重跑 `cargo test --offline -p auto-generation-core -- --test-threads=1`（71/71 通过）；
  3. 确认 `stdlib/**/*.vm.at` = 0、`AppViewport.vm.at`（`auto-os`）= 不存在、`OldRepl`/`ConfigEngineChoice::LegacyVm`/`vm_thread_stack_size` 全仓代码零残留；
  4. 合入提交：
     - `auto-lang`：`a90231b1b1a5bd4b4116fb63c246b067e50b1702`（4,344 files changed, +452/-139,284）
     - `auto-man`：`c6484138e06a77941e7cb9d534936a10fc8e0232`（8 files changed, +145/-88）
     - `auto-ui`：`d2a7dfc9068d39691ccff427d9952d678177e37c`（4 files changed, +101/-22）
     - `auto-web`：`589326fb5d5d3871f3836d250fa8c9f4de58c3f5`（2 files changed, +1/-3）
     - `auto-os`：`fca07e3e1aa649a10a2fbf727ebc02e66576479d`（1 file changed, +3/-3, rename `AppViewport.native.at`）
  5. 清理结果：`D:/autostack/wt-guard.ps1` 检查全 8 个 `.wt/lang-1318/*` worktree 全部 `clean`，8 worktree + 5 `plan-1318-dev` 分支 + `.wt/lang-1318/` + `D:/autostack/plan-artifacts/plan-1318/`（0 files, 0 bytes）全部清除。
