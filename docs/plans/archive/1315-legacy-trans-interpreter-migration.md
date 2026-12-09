---
plan_id: PLAN-1315
status: archived               # drafting → executing → execution_done → reviewed → archived
feature_name: 旧 Trans 转译器、AutoInterpreter 与 auto-playground 前门迁移替换（Track 2）
author: [Antigravity]
created_at: 2026-12-09
updated_at: 2026-12-09
depends_on: [PLAN-1277, PLAN-1314]

# /auto-plan:review 结束时填写：
supersedes_spec_components: []
new_spec_components: []
touched_goals: [GOAL-002, GOAL-008]

affects: [auto-lang-core, auto-gen, auto-generation-core, auto-playground, auto-web, auto-man, auto-ui-compiler, auto-ui-dialect]
current_step: 6
total_steps: 6
---

# [PLAN-1315] 旧 Trans 转译器、AutoInterpreter 与 auto-playground 前门迁移替换

## 变更摘要

2026-12-09 r1。承接 [PLAN-1277](archive/1277-ace-age-experimental-promotion.md) 与 [PLAN-1314](1314-host-runtime-extract-from-vm.md)：逐一将仍在直接消费旧 `auto_lang_core::trans::{RustTrans, CTrans, TypeScriptTrans, GDScriptTrans}` 与 `auto_lang_core::interpreter::AutoInterpreter` 的活跃组件（`auto-gen`、`auto-lang-core` `atom.rs`/`comptime`、`auto-web/api_gen.rs`、`auto-generation-core`、`auto-man-runtime`、`auto-ui-compiler/{ts_adapter,ark_adapter}`、`auto-ui-dialect` 及 `auto-playground` HTTP 端点）迁移至 ACE（A2R / A2C / A2JS / AV / ACE Session）并关闭全部旧转译与解释器调用边。

## 目标

1. **Template / Comptime 脱离 `AutoInterpreter`**：迁移 `crates/auto-gen`（`bin/autogen.rs`, `data.rs`, `lib.rs`, `template.rs`, `test_framework.rs`）与 `auto-lang-core/src/{atom.rs, comptime/transformer.rs}` 至 ACE `ace-av` / ACE 求值接口。
2. **代码生成消费者脱离旧 `trans::*`**：将 `auto-web/src/api_gen.rs`、`auto-generation-core/src/shared_generation.rs`、`auto-man-runtime/src/{target.rs, util.rs}`、`auto-ui-compiler/src/ui_gen/{ark_adapter.rs, ts_adapter.rs}`、`auto-ui-dialect/src/regression/{mod.rs, trans_gdscript.rs, trans_tscn.rs}` 与 `stdlib_assembly/emission.rs` 切换为 ACE A2R / A2C / A2JS（或移除已退役的旧转译分支）。
3. **`auto-playground` 旧前门整体迁入 ACE**：将 `crates/auto-playground/src/{vm_runner.rs, code_runner.rs, agent_debug/, debugger/, routes/{run.rs, run_abt.rs, test.rs, trans.rs}}` 全部替换为 ACE 会话/编译器入口，彻底移除 `create_vm_from_source` 与旧 `trans::*` 依赖。

## 架构方案

- 利用已在 `PLAN-1277` 扶正进主工作区的 `crates/a2x-core`、`crates/a2x-rust`、`crates/a2x-c`、`crates/a2x-ts`、`crates/av` 与 `crates/auto-lang-ace-host`，提供统一的 Rust/C/TS 生成与即时运行接口；
- 对已无业务需求的旧目标（如旧 `run_abt` 字节码汇编端点、旧 `RustTrans::code_region_mask` 局部工具）视消费者实际情况做纯语法提取或具名下线；
- 在 `auto-lang/test/parity/` 与 `test/fixtures/modularity/` 同步核对并迁移/下线残留的 `trans_python`/`execute_autovm` 夹具调用。

## 需求分析与背景调查

`PLAN-1277` 跨仓调用点清单已锁定的全部 `trans::` / `interpreter::` 与 `auto-playground` 消费方：
1. `AutoInterpreter`：
   - `crates/auto-gen/src/{bin/autogen.rs, data.rs, lib.rs, template.rs, test_framework.rs}`
   - `crates/auto-lang-core/src/{atom.rs, comptime/transformer.rs}`
2. 旧 `trans::{rust, c, typescript, gdscript, tscn, r2a}`：
   - `auto-web/crates/auto-web/src/api_gen.rs`（`RustTrans`、`try_transpile_body_with_proofs`）
   - `crates/auto-generation-core/src/shared_generation.rs`（`transpile_rust_full_with_options`, `RustTrans::code_region_mask`, `run_autovm`）
   - `auto-man/crates/auto-man-runtime/src/{target.rs, util.rs}`（`transpile_c`, `transpile_rust*`, `TypeScriptTrans`）
   - `auto-ui/crates/auto-ui-compiler/src/ui_gen/{ark_adapter.rs, ts_adapter.rs}`（`TypeScriptTrans`）
   - `auto-ui/crates/auto-ui-dialect/src/regression/{mod.rs, trans_gdscript.rs, trans_tscn.rs}`
   - `crates/auto-lang-core/src/stdlib_assembly/emission.rs`
3. `crates/auto-playground/src/`：`agent_debug/{controller,session}.rs`、`debugger/{controller,session}.rs`、`vm_runner.rs`、`code_runner.rs`、`routes/{run,run_abt,test,trans}.rs`。

## 详细设计

1. **迁移 `auto-gen` 与 `atom.rs` / `comptime/transformer.rs`**：用 ACE 求值端口替代 `AutoInterpreter`。
2. **迁移 `auto-web/api_gen.rs`、`auto-generation-core`、`auto-man-runtime` 与 `stdlib_assembly/emission.rs`**：改用 `ace-a2x-rust` / `ace-a2x-c` / `ace-a2x-ts`（将 `code_region_mask` 式纯语法辅助独立抽离）。
3. **迁移 `auto-ui-compiler/{ark_adapter,ts_adapter}` 与 `auto-ui-dialect` 回归腿**。
4. **改造 `auto-playground`**：用 `auto-lang-ace-host` / `ace_entry` / `ace-a2x-*` 重写 `/api/run`、`/api/test`、`/api/trans` 及调试会话，删除 `vm_runner.rs`、`run_abt.rs` 及旧 `Disassembler`/`BytecodeMeta` 依赖。

## 测试设计

- `cargo test --offline -p auto-gen -p auto-generation-core -p auto-playground`；
- `cargo test --offline -p auto-web`（重点 `http_generation` / `api_gen` 集成用例）；
- `cargo test --offline -p auto-man-runtime` 与 `cargo test --offline -p auto-ui-compiler -p auto-ui-dialect`。

## 验收标准

| ID | owner_stage | 关闭条件 |
|---|---|---|
| AC-NO-INTERP | work | `auto-gen` 与 `auto-lang-core/{atom,comptime}` 不再引用 `interpreter::AutoInterpreter`。 |
| AC-NO-OLD-TRANS | work | `auto-web`、`auto-generation-core`、`auto-man-runtime`、`auto-ui-compiler`、`auto-ui-dialect`、`stdlib_assembly` 不再引用 `trans::{rust,c,typescript,gdscript,tscn,r2a}`。 |
| AC-PLAYGROUND-ACE | work | `auto-playground` 编译与测试完全不依赖 `AutoVM` / `trans::*` / `test_runner`。 |

## 执行步骤

- [✅] T-01 · work · 迁移 `auto-gen` 与 `atom.rs`/`comptime/transformer.rs` 脱离 `AutoInterpreter`。
- [✅] T-02 · work · 迁移 `auto-generation-core`、`stdlib_assembly/emission.rs` 与 `auto-web/src/api_gen.rs` 脱离 `trans::rust`/`trans::c`。
- [✅] T-03 · work · 迁移 `auto-man-runtime/{target,util}.rs` 与 `auto-ui-compiler/{ark_adapter,ts_adapter}.rs`、`auto-ui-dialect`。
- [✅] T-04 · work · 改造 `crates/auto-playground` 全端点迁入 ACE 并删除 `vm_runner.rs` / `run_abt` 旧通道。
- [✅] T-05 · work · 清理 `test/parity` 与 `test/fixtures/modularity` 剩余旧调用夹具。
- [✅] T-06 · review/merge · 全跨仓测试验证、独立复审并合入。

## 复审记录

- 2026-12-09：stage: drafting，自 PLAN-1277 Track 2 拆出建档。
- 2026-12-09：stage: reviewed / archived（PLAN-1315 完成跨 4 仓迁移并独立复审合入 `master`）：
  - **合入提交**：
    - `auto-lang`：`1b27c8a6c8de2e2eea2504f2b569999a9972b862`（合入 `985ad3dfd5` Waves 1–3 与 `cf2d6e0242` Wave 6）
    - `auto-web`：`f2aaacc9db8695a2b0c9fa5bba64ea1eb9c3b49b`（合入 `8f6ef5bf582c46d8ab360a1fc346633c43b19949` Wave 6）
    - `auto-ui`：`67a8d00ad915778120324875e7a8ff2f935ac4e9`（合入 `9d2c6e9eca29eaba2b41a677691d58944b0f4687` Wave 4）
    - `auto-man`：`5b95a020918d8222b3a3efa4ef1715df82fa00df`（合入 `ca86bdc1712b8fb8aa30cc4f8f8ae580d78045cb` Wave 5）
  - **主要迁移决策**：
    - Wave 1：`crates/auto-lang-core/src/{atom.rs, comptime/}`、`auto-lang-ace-host/src/template.rs` 与 `crates/auto-gen` 全部切换至 `ace-av` / ACE 模板求值，实现 `for i, v in xs` 索引拆包与 bool 插值脱糖；同步清理 `v02_compat_golden.rs` / `at_note.txt` 旧解释器奇异格式。
    - Wave 2：`crates/auto-playground` 删除 `vm_runner.rs` 与 `routes/run_abt.rs`，新增 `ace_runner.rs` 并迁入 `/api/run`、`/api/test`、`/api/trans`、debugger 与 agent_debug（`project.rs::execute_project` 支持 `entry_def_id: ""` 仅跑测试）。
    - Wave 3/6A：`shared_generation.rs` 抽离纯词法 `rust_code_region_mask`；并将嵌入式 Axum/Tauri Rust 生成器从 `auto-lang-core/src/trans/{rust*, escape}` 整体迁入 `auto-generation-core/src/rust_backend/`（与 Wave 4 `auto-ui-compiler/src/ui_gen/ts_emit.rs` 对称），替换 `shared_generation.rs:106`、`auto-web/src/api_gen.rs:1664` 与 `test/fixtures/modularity/lang-web-e2e` 对 `auto_lang_core::trans::rust` 的全部消费边，内部清单读取改走 PLAN-1314 中立 `host_runtime::c_ffi_manifest`。
    - Wave 4：`auto-ui-compiler/src/ui_gen/{ts_adapter, ark_adapter}.rs` 改用自持 `TsEmitter`；`auto-ui-dialect` 移除遗留 `trans_gdscript.rs` 与 `trans_tscn.rs`。
    - Wave 5：`auto-man-runtime`（`c_engine.rs`、`rust_engine.rs`、`script_engine.rs`、`target.rs`、`util.rs`）与 `crates/auto/src/{cmd_trans.rs, cmd_watch.rs}` 默认走 ACE（A2C / A2R / A2JS），显式 `legacy`/`0`/`vm` 报 `ace.engine/legacy-retired`；`gd`/`tscn`/`godot` 具名延迟；同步更新 `plan982_*` CLI 验收。
    - Wave 6B：`auto-lang-core/src/stdlib_assembly/{host.rs, emission.rs}` 新增 AST 级校验 `verify_rust_ast_call` 与 `check_c_stdlib_ext_calls`，移除 `RustTrans` / `CTrans` 依赖。
  - **验收与实测证据**：
    - 全 7 仓静态扫描：`rg` 确认 `auto-gen`、`atom.rs`、`comptime/`、`stdlib_assembly/`、`auto-generation-core`、`auto-playground`、`lang-web-e2e`、`auto-web`、`auto-man`、`auto-ui-compiler`、`auto-ui-dialect`、`auto-os`、`auto-shell`、`auto-musk` 均零 `auto_lang_core::(trans::|trans_|interpreter::)`、`crate::trans::` 与 `AutoInterpreter` 引用（`auto-ui-runtime/src/ui_tests/*` 归入 `PLAN-1316` 范围）。
    - `cargo test --offline -p auto-lang-core --lib atom`：6 passed, 0 failed；`comptime`：exit 0；`stdlib_assembly:: -- --test-threads=1`：58 passed, 0 failed, 2 ignored（此前并行运行因共享模块名测试目录碰撞报 2 项 `plan738_repairs` 失败，串行隔离复跑全绿）。
    - `cargo test --offline -p auto-lang-ace-host --lib template`：exit 0；`--test p982_test_filter`：1 passed, 0 failed。
    - `cargo test --offline -p auto-gen`：11 passed lib + 14 passed `v02_compat_golden` + 8 passed `v03_failure_semantics` + 5 doc-tests passed。
    - `cargo test --offline -p auto-playground`：16 passed, 0 failed。
    - `cargo test --offline -p auto-generation-core --lib -- --test-threads=1`：71 passed, 0 failed。
    - `cargo check --offline --manifest-path test/fixtures/modularity/lang-web-e2e/Cargo.toml --tests`：exit 0。
    - `cargo test --offline -p auto-web --lib api_gen`：53 passed, 0 failed, 1 ignored（含 `generation_consumer_identity_matches_cli_actual` 装配证明一致性校验）。
    - `cargo test --offline -p auto-ui-dialect`：88 lib + 6 `node2d_pilot` + 4 `node_mixed_embed_parse` + 2 `view_stack` + 2 doc-tests 全部通过。
    - `cargo test --offline -p auto-ui-compiler --lib`：1194 passed, 2 ignored, 1 上游固有漂移失败（`test_plan522_016_corpus_helpers_emitted`，因 `master` 提交 `24b19668` Plan 128 删除了 `calendar_util.at`）。
    - `cargo test --offline -p auto-man-runtime`：lib 133 passed, 0 failed, 4 ignored（`plan816_t03_non_ui_service` 存在上游固有失败 `ace.service/vm-retired`，因 `master` 已退役 `--server vm`）；`auto` (`ace-candidate`)：`plan982_c_cli_ace` 3 passed、`plan982_ace_s2s_map_cli` 3 passed、`plan982_ace_ts_zero_dispatch` 1 passed、`plan982_ace_c_exec` 1 passed / 1 ignored；`cargo check --offline --workspace --tests` 与 `--features ace-candidate --tests` 均 exit 0。

## 待澄清事项

- `auto-playground` 的 `/api/run_abt` 与 `debugger` 端点：是否随旧 VM 一并退役下线或仅保留 ACE/AV 文本求值调试界面，开工前确认。
