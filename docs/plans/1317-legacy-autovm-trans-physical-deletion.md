---
plan_id: PLAN-1317
status: drafting               # drafting → executing → execution_done → reviewed → archived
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
current_step: 0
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

- [ ] T-01 · work · 核验 `PLAN-1314`/`1315`/`1316` 已全部合入，静态扫描确认 7 仓生产代码对 `vm`/`trans`/`interpreter`/`autovm_*` 零引用。
- [ ] T-02 · work · 物理删除 `auto-lang-core/src/{vm,trans,interpreter,execution_engine.rs,script_entry.rs,autovm_*.rs,test_runner.rs,legacy_doc_for_trans.rs}` 并清理 `lib.rs`/`entry.rs`/`ace_entry.rs`/`test_cases/`。
- [ ] T-03 · work · 清理 `crates/auto-lang/src/lib.rs` 旧再导出及不再消费的 `test/{vm,a2r,a2c,a2ts,cookbook}` / `scripts/acc_inventory.py` 锚点。
- [ ] T-04 · work · 清理 `scripts/test-groups.toml`、`scripts/fixed-tests.py`、`.config/nextest*.toml`、`scripts/tests/test_fixed_groups.py` 与 `Cargo.toml` 中已无用户的旧依赖。
- [ ] T-05 · review/merge · 全 6 仓冷编、测试、`man-install`/`web-install` 终验，独立复审、合入并归档。

## 复审记录

- 2026-12-09：stage: drafting，自 PLAN-1277 Track 4 拆出建档，依赖 `PLAN-1314`/`1315`/`1316` 前置清零。

## 待澄清事项

- `crates/auto-lang/test/{vm,a2r,a2c,a2ts,cookbook}/` 目录下的历史 `.case.ad` / `.at` 语料在迁移与对照需求完结后，是随本计划一并清理还是压缩归档至只读档案目录，执行前确认。
