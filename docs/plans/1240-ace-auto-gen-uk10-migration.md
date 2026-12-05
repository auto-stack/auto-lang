---
plan_id: PLAN-1240
status: executing
feature_name: ace-auto-gen-uk10-migration
author:
  - antigravity
created_at: 2026-12-05
updated_at: 2026-12-05

supersedes_spec_components: []
new_spec_components:
  - auto_lang_ace_host::template
  - auto-gen/ace-migration
touched_goals: []

affects:
  - ace-migration/m2-man-gen
current_step: 1
total_steps: 6
---

# [PLAN-1240] Revive & Migrate `auto-gen` (`autodbc` / `autodcm`, UK-10) to Public ACE Host

## 变更摘要

为 `D:/autostack/auto-gen`（`UK-10`，`crates/auto-gen`、`crates/autodbc`、`crates/autodcm`）立项并实施向公开 ACE 宿主的全面迁移：
1. 在 `auto-lang-ace-host` 新增公开零回退模板求值桥 `pub mod template`（`eval_template`），将翻转后的 Auto 模板编译运行在 ACE AV（`SourceProfile::Auto` + `ConsoleCapture`），零 `auto_lang::interp::Interpreter` / `AutoInterpreter` 回退；
2. 迁移 `D:/autostack/auto-gen` 根工作区与 `crates/auto-gen`：彻底移除旧 `auto-lang` 依赖（`Cargo.toml` / `Cargo.lock` 零残留），切换至 `auto-lang-core` + `auto-lang-ace-host` + `auto-val` + `auto-atom`，并实现失败保旧的原子生成 `try_gen()`；
3. 复活并迁移 `crates/autodbc` 与 `crates/autodcm` 进入 `[workspace] members`：清理 2024 年失效 `gpui`/`auto-ui` 存根，更新 `autoval -> auto_val` API，迁离旧 `autolang::eval_template`/`Universe`/`interpret` 至 `auto-gen` ACE 公开宿主与 `clap` CLI，并提供真实 `.dbc`/`.cdd` 模板端到端与负控测试；
4. 收口更新 `docs/specs/ace-migration/m2-man-gen.md` 与 `ab-obligations.tsv` SHA-16 锚点，独立复审并合入双仓 `master`，归档计划并在 `PLAN-984` 闭环审计脚本关闭 `UK-10`。

## 目标

- **关闭 `UK-10`**：`D:/autostack/auto-gen` 全仓（`auto-gen` / `autodbc` / `autodcm`）编译测试全绿，零旧 `auto-lang` 依赖，所有模板渲染通过公开 ACE 宿主 `auto_lang_ace_host::template::eval_template`（`engine="av"`, `legacy_dispatches=0`）。
- **事务保旧（fail-closed）**：任意模板语法错、未绑定变量、不合法绑定名或运行时错误均返回结构化诊断并逐字节保留既有输出文件。

## 需求分析与背景调查

- 2026-12-05 用户裁定：复活并迁移 `D:/autostack/auto-gen` 至 ACE 公开宿主，结束 `UK-10` 悬置状态。
- 现况：`D:/autostack/auto-gen/Cargo.toml` 仅包含 `crates/auto-gen` 且依赖旧 `../auto-lang/crates/auto-lang`（`Universe::new()` + `Interpreter::with_scope(universe).with_fstr_note(self.note)` + `eval_template`）；`crates/autodbc` 与 `crates/autodcm` 自 2025-03 起未纳入 workspace，且残存失效的 `gpui`/`autogui`/`autoui::dyna::app::DynaApp` 与 `autolang::*`、`autoval::*` 调用。
- `auto-lang-ace-host` 已有 `shell_bridge.rs` 与 `config_document.rs` 证明 `ace_core::source::adapter::compile_language_source_with` + `ace_lowering::lower_checked_auto_language` + `ace_av_core::verify_mir` + `wire_admit` + `execute_sched` + `ConsoleCapture` 可直接在专用 VM 栈线程上无 legacy 回退执行普通 Auto 代码与反引号/插值输出。

## 详细设计

1. **`auto-lang-ace-host::template`（`auto-lang` 仓）**
   - 公开类型：`TemplateValue`（`Nil`/`Bool`/`Int`/`Float`/`Str`/`List`/`Obj`）、`TemplateRequest<'a>`（`template`/`note`/`bindings`/`wall`/`cancel`）、`TemplateReport`（`output`/`engine="av"`/`legacy_dispatches=0`）、`TemplateError`（`stage`/`code`/`message`/`span`）、`eval_template(&TemplateRequest) -> Result<TemplateReport, TemplateError>`。
   - 类型化绑定前导：校验绑定名与字段名合法性；对 `List<Obj>` 跨元素统一键集与字段类型（以支持如 `dbc.rs` 中稀疏可选字段 `src_pduid`/`send_type`/`cycle_time`），生成唯一记录 `type __TplRec<N> { ... }` 与 `let <name> = ...`；异构标量/对象列表与非有限浮点具名拒绝。
   - 模板翻转：`flip_template(template, note)` 按行分类（`trim_start()` 以 `"{note} "` 开头为 Auto 代码行，其余为文本行），文本行解析 `{note}{note}`（转义字面 `note`）、`{note}{expr}`（平衡大括号，支持引号字符串）、`{note}ident(.ident)*`，其余孤立 `note` 保持字面（如 `user@host`、`$100`）；输出 `print(...)` / `print(__fstr(...))` 在 ACE AV 执行并捕获 `ConsoleCapture.stdout`。
2. **`auto-gen` 迁移（`auto-gen` 仓）**
   - 根 `Cargo.toml`：`members = ["crates/auto-gen", "crates/autodbc", "crates/autodcm"]`；移除 `auto-lang`，改为 `auto-lang-core`、`auto-lang-ace-host`、`auto-val`、`auto-atom`。
   - `crates/auto-gen/src/lib.rs`：提供 `value_to_template_value`、`obj_to_bindings`、`atom_to_bindings`、`render_template_with_obj`、`render_template_with_atom`、`AutoGen::render_mold`、`AutoGen::try_gen`（全量内存求值后再写盘，任一失败逐字节保留既有文件）。
   - `crates/autodbc` & `crates/autodcm`：清理 `gpui`/`auto-ui`/`auto-lang`，修正 `auto_val` API 与 `Display` 无限递归，迁移 `gen.rs` 到 `auto_gen::render_template_with_obj`，提供 `clap` CLI（`parse` / `gen`）与真实 `.at.c`/`.at.h` 模板及负控测试。

## 测试设计

- `auto-lang-ace-host::template::tests`：纯文本/空模板/Unicode、标量与表达式插值、自定义 `note='@'`、控制流 `if`/`for` 与稀疏嵌套 `List<Obj>`、负控（未闭合 `@{`/`${`、语法错、未定义变量、非法绑定名）。
- `auto-gen` workspace 测试：`auto-gen`（保留 `test_gen`/`test_is_template`/`test_replace_name` + 新增 ACE 渲染与坏模板保旧负控）、`autodbc`（解析真实 `assets/t1n.dbc` + ACE 渲染 `CanIf_Cfg.at.h`/`CanIf_Lcfg.at.c` + 负控保旧）、`autodcm`（`cdd::tests` + 解析真实 `assets/sample.cdd` + ACE 渲染 `Dcm_Callout_Stubs.at.h`/`Dcm_Lcfg.at.c` + 负控保旧）。
- 零 legacy 审计：`cargo metadata --format-version 1` 确认解析图中零 `"auto-lang"` 包；双 CLI 实跑验证。

## 验收标准

1. `auto-lang-ace-host --lib`、`auto-lang-core --lib obligation_ledger`（8/8）、`auto-gen --workspace` 全部测试 PASS，改动 crate 零编译警告。
2. `auto-gen` 依赖图零 `"auto-lang"` 包、源码零 `autolang`/`Interpreter::with_scope`/`AutoInterpreter`/`gpui`/`DynaApp`。
3. 独立复审 `PASS`，双仓 `--ff-only` 合入 `master`，计划归档，worktree 与 `plan-artifacts/plan-1240` 清理干净，`audit_closure.py --check --controls` 中 `UK-10` 关闭且结构/负控全绿。

## 执行步骤

- [ ] **T-01**: 分配 `PLAN-1240` 并建组 worktree `D:/autostack/.wt/lang-1240/{auto-lang, auto-gen, auto-down}` 与 `D:/autostack/plan-artifacts/plan-1240/`
- [ ] **T-02**: `auto-lang-ace-host` 实现公开 `template` 模块与全套单测/负控
- [ ] **T-03**: 迁移 `auto-gen` 根工作区与 `crates/auto-gen` 至 `auto-lang-ace-host::template`
- [ ] **T-04**: 复活并迁移 `crates/autodbc` 与 `crates/autodcm`（`auto_val`、`gen.rs`、`clap` CLI、真实模板与测试）
- [ ] **T-05**: 全量编译测试、CLI 实跑与零 legacy 依赖审计
- [ ] **T-06**: 更新 `m2-man-gen.md` 与 `ab-obligations.tsv` SHA-16 锚点，独立复审，双仓合入 `master`，归档计划，关闭 `UK-10` 并清理 worktree/artifacts

## 复审记录

（待 T-06 独立复审后回填）

## 待澄清事项

无。
