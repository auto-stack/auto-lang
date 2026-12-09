---
plan_id: PLAN-1317
status: archived               # drafting → executing → execution_done → reviewed → archived
feature_name: auto-lang-core 旧 AutoVM/Trans/Interpreter 物理删码与最终清场（Track 4）
author: [Antigravity]
created_at: 2026-12-09
updated_at: 2026-12-09
depends_on: [PLAN-1277, PLAN-1314, PLAN-1315, PLAN-1316]

# /auto-plan:review 结束时填写：
supersedes_spec_components: []
new_spec_components: []
touched_goals: [GOAL-002, GOAL-008]

affects: [auto-lang-core, auto-lang, auto-ui, auto-man, auto-web, auto-os, auto-shell, test-groups]
current_step: 5
total_steps: 5
---

# [PLAN-1317] `auto-lang-core` 旧 AutoVM / Trans / Interpreter 物理删码与最终清场

## 变更摘要

2026-12-09 r1。承接 [PLAN-1277](archive/1277-ace-age-experimental-promotion.md) 收尾路线，待前置解耦计划 [PLAN-1314](1314-host-runtime-extract-from-vm.md)、[PLAN-1315](1315-legacy-trans-interpreter-migration.md) 与 [PLAN-1316](1316-auto-ui-runtime-iced-split-and-vm-retire.md) 全部合入并清零全部跨 7 仓非测试生产调用后，执行**最终物理删码**：整树删除 `auto-lang-core/src/{vm, vm.rs, trans, trans.rs, interpreter, execution_engine.rs, script_entry.rs, autovm_*.rs, entry*, runtime.rs, multi_mode.rs, test_runner.rs, legacy_doc_for_trans.rs}`（以及 `crates/auto-lang/src/lib.rs` 中旧再导出与 `test_cases/{a2r,avm,a2r_emit_917_cert,ace_*_certify}` 中仅剩旧比对臂），清理 `.config/nextest*.toml` 与 `scripts/test-groups.toml` 中残留旧过滤表达式，完成全仓空 target 冷编、`cargo t all` 与 `man-install`/`web-install` 终验闭环。

## 目标

1. 物理删除 `crates/auto-lang-core/src/{vm, trans, interpreter}` 整目录以及 `vm.rs`、`trans.rs`、`execution_engine.rs`、`script_entry.rs`、`autovm_client.rs`、`autovm_daemon.rs`、`autovm_persistent.rs`、`autovm_repl.rs`、`test_runner.rs`、`legacy_doc_for_trans.rs` 与 `entry` 中旧 VM 派发臂。
2. 清理 `crates/auto-lang/src/lib.rs` 与 `crates/auto-lang-core/src/lib.rs` 中全部旧 `vm`/`trans`/`interpreter`/`script_entry`/`execution_engine` 导出及失效兼容层；核销 `crates/auto-lang/test/{vm,a2r,a2c,a2ts,cookbook,parity}` 等不再被任何正式测试消费的冻结旧语料（按 `legacy-test-triage.md` 最终清单归档/清理）。
3. 更新 `scripts/test-groups.toml`（删除 `a2js`/`a2gd`/`s2s`/`integration`/`stdlib`/`ffi`/`storage`/`http` 等表达式中已不存在的 `vm::`/`trans::` 过滤项）与 `.config/nextest*.toml`、`scripts/fixed-tests.py`、`scripts/tests/test_fixed_groups.py`。
4. 全 6 仓冷编、`retirement_gate_987` 与 `man-install.py`/`web-install.py` 安装包验证全绿。

## 架构方案

- 本计划严格以 `PLAN-1314`–`PLAN-1316` 全部合入 `master` 为硬前提（`rg -n "auto_lang_core::(vm|trans|interpreter|execution_engine|script_entry|autovm_)"` 在全部生产仓非测试代码中返回 0）；
- 先删除旧模块并编译定位任何隐藏的测试/示例/夹具残余边，按“纯旧 VM/Trans 测试删、高价值测试迁移或留中立用例”原则收口；
- 通过 `ace-m2-build::retirement_gate_987` 与全下游冷编验证旧引擎物理零存在与零可达。

## 需求分析与背景调查

经 `PLAN-1277` 统计，待清理核心模块体量如下：
- `crates/auto-lang-core/src/vm/` + `vm.rs`；
- `crates/auto-lang-core/src/trans/` + `trans.rs`；
- `crates/auto-lang-core/src/interpreter/`；
- `crates/auto-lang-core/src/{execution_engine.rs, script_entry.rs, autovm_client.rs, autovm_daemon.rs, autovm_persistent.rs, autovm_repl.rs, runtime.rs, multi_mode.rs, test_runner.rs, legacy_doc_for_trans.rs}`；
- `crates/auto-lang-core/src/entry.rs` & `entry/run_bridge.rs` & `ace_entry.rs` 中的 `run_autovm` fallback 臂；
- `crates/auto-lang-core/src/lib.rs`（`execute_autovm*`、`create_vm_from_source` 等 1,000+ 行旧根函数）与 `crates/auto-lang/src/lib.rs`；
- `crates/auto-lang-core/src/test_cases/{avm.rs, a2r.rs, a2r_emit_917_cert.rs, ace_*certify.rs}` 中引用 `crate::vm`/`crate::trans` 的旧对拍脚。

## 详细设计

1. **前置零依赖门检**：在全部 7 仓运行静态扫描确认零残余非测试生产引用，如有遗漏先补单修正。
2. **整库物理删码**：`git rm -r` 删除 `auto-lang-core` 上述旧目录和文件，剪除 `lib.rs`、`entry.rs`、`ace_entry.rs`、`test_cases/` 中的旧导入与 `run_autovm` 臂；清理 `crates/auto-lang/src/lib.rs` 中不再使用的 `AUTO_LIB_FILES*`（同步更新 `scripts/acc_inventory.py` / 夹具）及旧再导出。
3. **测试工具链同步**：清理 `scripts/test-groups.toml`、`scripts/fixed-tests.py`（移除 `T3_MILESTONE`/`aavm2_t3` 与 `source_bindings` 旧 wrapper 分支）、`.config/nextest*.toml` 与 `scripts/tests/test_fixed_groups.py`。
4. **全仓冷编与发行 E2E 验收**。

## 测试设计

- `auto-lang`：`cargo test --offline --workspace` / `cargo t all`（排除约定条件组）+ `cargo t ace`；
- `retirement_gate_987` + `test_fixed_groups.py`；
- `auto-ui` / `auto-man` / `auto-web` / `auto-os` / `auto-shell` 全 workspace 编译与 `man-install.py`（`core` + `full` + `ace-candidate`）+ `web-install.py` 仓外冷编安装验证。

## 验收标准

| ID | owner_stage | 关闭条件 |
|---|---|---|
| AC-ZERO-LEGACY-ENGINE | work | `crates/auto-lang-core/src/{vm,trans,interpreter,execution_engine.rs,script_entry.rs,autovm_*.rs}` 物理零存在。 |
| AC-WORKSPACE-GREEN | work | `auto-lang` 与全部下游仓（`auto-ui`/`auto-man`/`auto-web`/`auto-os`/`auto-shell`）从空 target 冷编通过。 |
| AC-REBUILD-INSTALL | review | `man-install.py`（全 profile）与 `web-install.py`、`retirement_gate_987` 全部通过，独立复审与归档完成。 |

## 执行步骤

- [x] T-01 · work · 核验 `PLAN-1314`/`1315`/`1316` 已全部合入，静态扫描确认 7 仓生产代码对 `vm`/`trans`/`interpreter`/`autovm_*` 零引用。
- [x] T-02 · work · 物理删除 `auto-lang-core/src/{vm,trans,interpreter,execution_engine.rs,script_entry.rs,autovm_*.rs,test_runner.rs,legacy_doc_for_trans.rs}` 并清理 `lib.rs`/`entry.rs`/`ace_entry.rs`/`test_cases/`。
- [x] T-03 · work · 清理 `crates/auto-lang/src/lib.rs` 旧再导出及不再消费的 `test/{vm,a2r,a2c,a2ts,cookbook}` / `scripts/acc_inventory.py` 锚点。
- [x] T-04 · work · 清理 `scripts/test-groups.toml`、`scripts/fixed-tests.py`、`.config/nextest*.toml`、`scripts/tests/test_fixed_groups.py` 与 `Cargo.toml` 中已无用户的旧依赖。
- [x] T-05 · review/merge · 全 6 仓冷编、测试、`man-install`/`web-install` 终验，独立复审、合入并归档。

## 验证与复审记录

- **合并提交清单（`master`，4 仓实改 + 4 仓零改动）**：
  - `auto-lang`：`7024416e1eb47970b1eaf9667a73a79194c446f3`（245 files changed, 1110 insertions(+), 177340 deletions(-)；物理删除 `crates/auto-lang-core/src/{vm, vm.rs, trans, trans.rs, interpreter, execution_engine.rs, script_entry.rs, autovm_*, runtime.rs, multi_mode.rs, test_runner.rs, legacy_doc_for_trans.rs, entry, entry.rs, ffi.rs, py_ffi.rs, flags.rs, stdlib_assembly/ace.rs}`、旧 examples/bench/http 契约测试，新增 `frontend_helpers.rs`，更新 `config.rs`/`compile.rs`/`stdlib_assembly/*`/`test_cases/*`/`scripts/test-groups.toml`/`.config/nextest.toml`/`retirement_gate_987.rs`）。
  - `auto-web`：`787af9582e32150427550b10c9938d2e0c977567`（17 files changed, 690 insertions(+), 8736 deletions(-)；删除 `http_server_handle.rs`、`http_server/{server_argbind.rs, server_legacy.rs}`、`tests/plan983_module_init_frame.rs`，清理 `http_server*`/`host.rs`/`main.rs`/`av_service*` 与 `tests/http_runtime.rs` 迁移至 ACE TCP 运行验证）。
  - `auto-man`：`1556dc42dc344c799f97d831121486bf475483d8`（13 files changed, 545 insertions(+), 687 deletions(-)；移除 CLI/runtime 旧 VM/Trans 残留并显式返回 `ace.cli/vm-retired`/`ace.config/vm-retired`，修复 `cmd_watch.rs` `--no-default-features --features core` 编译、刷新 `core/Cargo.lock` 并修复 `scripts/man-install.py` 的 `auto-down` SDK 暂存路径/工作区排除）。
  - `auto-ui`：`7767c6f3f0d574e3e8197c533f636b6511e00581`（1 file changed, 4 insertions(+), 20 deletions(-)；`crates/auto-ui-tools/src/run_vm.rs` 退役回退为 `ace.ui/vm-retired`，rebase 至最新 `master` PLAN-152 后 `--ff-only` 合入）。
  - 未改动兄弟仓：`auto-os`、`auto-shell`、`auto-down`、`auto-ai`（0 代码变更）。
- **物理零残留与静态门禁（AC-ZERO-LEGACY-ENGINE）**：
  - 删除清单目录/文件物理检查：`PHYSICAL_PRESENT=0`。
  - 跨 6 仓 `rg -n "auto_lang_core::(vm|trans|interpreter|execution_engine|script_entry|autovm_)"`（`auto-lang/crates`、`auto-web/crates`、`auto-man/crates`、`auto-ui/crates`、`auto-os/host`、`auto-shell/ash`）：仅存 `auto-ui` 文档注释、`retirement_gate_987.rs`  gate 串与 `auto_lang_core::vm_thread_stack_size()` 线程栈辅助函数；活跃代码/测试对已删模块引用数为 0。
- **跨 6 仓空 target 冷编（AC-WORKSPACE-GREEN，`D:/autostack/plan-artifacts/plan-1317/cold-target`）**：
  - `auto-lang`（`auto-lang-core`/`auto-lang`/`auto-lang-ace-host`/`auto-generation-core`/`ace-m2-build`）：56.42s, exit 0；
  - `auto-web`（`--workspace`）：47.06s, exit 0；
  - `auto-man`（`--workspace`）：1m 04s, exit 0；
  - `auto-ui-runtime --features ace-bridge`：51.89s, exit 0；
  - `auto-ui`（`auto-ui-tools`/`auto-ui-compiler`/`shell-pack`/`age-ace-session`）：36.15s, exit 0；
  - `auto-os`（default / `--features ace-min`）：34.21s / 39.33s, exit 0；
  - `auto-shell/ash --workspace`：1m 06s, exit 0。
- **安装包 E2E 验收（AC-REBUILD-INSTALL）**：
  - `man-install.py`（`install` + `verify` 全绿，exit 0）：`core`（2580 files）、`full`（12404 files）、`ace-candidate`（12480 files）；
  - `web-install.py`（`source` → `install` → `verify` 全绿，exit 0）：`source`（40 packages, `candidate: true`）、`install` + `verify`（4199 files）。
- **测试实测记录**：
  - `auto-lang`：`auto-lang-core --lib config::tests`（13 passed）、`ace_config_engine`（1 passed, 零警告）+ `ace_config_registry`（1 passed）、`auto-lang --lib`（77 passed）、`auto-lang-ace-host`（`p982_config_engine` 1 + `t08_facade` 3 passed）、`ace-m2-build --test retirement_gate_987`（6 passed）、`cargo t stdlib` / `s2s http ffi` / `ace-facade`（PASS）、`python -m unittest scripts.tests.test_fixed_groups`（115 OK）；`cargo t daily` 825 passed, 127 skipped, 11 failed（均属 `master` 预存文档 hash 漂移：`aac_baseline` 6 例源自 PLAN-1252 `8bf89424e6` + `obligation_ledger` 5 例源自 PLAN-1299 `474c4c92bf`，非本计划回归）。
  - `auto-web`：`cargo nextest run --offline --workspace` → 170 passed, 1 skipped, 0 failed（340.205s）。
  - `auto-man`：`auto-man-runtime --lib`（133 passed, 4 ignored）、`auto --bin auto`（28 passed）、`plan982_config_slice`（1 passed）、`plan805_toolchain_parity`（1 passed）、`plan809_management_core`（8 passed）、`plan816_t03_sidecar_request`（2 passed）；`plan803_asset_facade_tests`（6 passed, 3 pre-existing `master` baseline failures：PLAN-987 `a517f04` `render_scaffold_template` 行为变更 2 例 + PLAN-1315 `985ad3dfd5` `ace_template` 空列表绑定推断 1 例，非本计划回归）。
  - `auto-ui`：`age-ace-session --lib`（0 tests, exit 0）；`auto-ui-compiler --lib`（1194 passed, 2 ignored, 1 pre-existing `master` baseline failure：`test_plan522_016_corpus_helpers_emitted` 源自 PLAN-128 迁移 `016-calendar`）。
  - `auto-shell`：`auto-shell --lib`（775 passed, 0 failed）。
- **路径对账与清理**：
  - `D:/autostack/.wt/lang-1317/` 下 8 个 worktree（`auto-lang`/`auto-web`/`auto-man`/`auto-ui`/`auto-os`/`auto-shell`/`auto-down`/`auto-ai`）全部通过 `wt-guard.ps1`（`clean`）并移除，5 条 `plan-1317-dev` 分支及组目录已删除；
  - `D:/autostack/plan-artifacts/plan-1317/` 经 `wt-guard.ps1` 核查（`clean`）后按 merge 即全删政策整目录清除：**66,533** files / **16,313,288,631** bytes。

## 复审记录

- 2026-12-09：stage: drafting，自 PLAN-1277 Track 4 拆出建档，依赖 `PLAN-1314`/`1315`/`1316` 前置清零。
- 2026-12-09：stage: reviewed，Checkpoint 1 & Checkpoint 2 独立复审通过——`AC-ZERO-LEGACY-ENGINE`、`AC-WORKSPACE-GREEN`、`AC-REBUILD-INSTALL` 全项满足，零临时 workaround/debug 残留，3 项 `master` 预存基线红灯已核对归因并记录，批准合入与归档。
- 2026-12-09：stage: archived，已合入 4 仓 `master`（`auto-lang` `7024416e1eb47970b1eaf9667a73a79194c446f3`、`auto-web` `787af9582e32150427550b10c9938d2e0c977567`、`auto-man` `1556dc42dc344c799f97d831121486bf475483d8`、`auto-ui` `7767c6f3f0d574e3e8197c533f636b6511e00581`），8 个 worktree、5 条分支与 `plan-artifacts/plan-1317/`（66,533 files / 16,313,288,631 bytes）全部清理，迁入 `docs/plans/archive/`。

## 待澄清事项

- `crates/auto-lang/test/{vm,a2r,a2c,a2ts,cookbook}/` 目录下的历史 `.case.ad` / `.at` 语料：**已定案保留为只读历史对照/oracle 语料**（供 `crates/auto-lang/test/cases/language/migration/legacy-map.tsv` 与兼容对照规则索引），不再由旧 VM/Trans 执行引擎消费。
