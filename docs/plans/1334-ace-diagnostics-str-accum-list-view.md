---
plan_id: PLAN-1334
status: executing               # drafting → executing → execution_done → reviewed → archived
feature_name: ace-diagnostics-str-accum-list-view
author: []
created_at: 2026-12-11
updated_at: 2026-12-11

# /auto-plan:review 结束时填写：
supersedes_spec_components: []
new_spec_components: []
touched_goals: []             # 引用 docs/specs/goals.md 的 GOAL-NNN

affects: [crates/core, crates/auto-host-runtime, crates/auto-lang-ace-host]
current_step: 1
total_steps: 6
---

# [PLAN-1334] ace-diagnostics-str-accum-list-view

## 变更摘要

解决 AutoPub PLAN-006（[ACE引擎语法问题报告.md](D:/autostack/plan-artifacts/plan-006/ACE引擎语法问题报告.md) §12.5 & §12.9）中的 B1、B2、B3 三项阻塞/体验问题（跨仓协同 `auto-lang` + `auto-man`）：
1. **B2（span 对齐 + 附带函数名 + 全量输出）**：修复 `binding.rs` 扁平化平移中 `Stmt::IndexAssign.base.span` 等漏平移项；在 `PackageDiagnostic` / `AceDiagnostic` / `BoundPackages::locate` 中附带所在函数名；`AceRunReport` 携带完整 `diagnostics: Vec<AceDiagnostic>`，`project_script.rs` 与 `auto-man/ace_candidate.rs` 不再丢弃 `diags[1..]`。
2. **B1（`-> str` 累加字符串返回提升）**：补齐 `infer.rs` 中 `complete_owned_text_results(..., promote_concat_str = true)` 对 `Stmt::Assign`（如 `out = out + "a"`、`out = out + s`）及分支/循环内文本局部赋值的检测，并在 `resolve.rs` aggregates `Stmt::Return` 分支对普通 Auto 面 `fn_result == VT::StrOwned && value.vt == VT::Str` 补齐借用转拥有拷贝；AGE / 单单元面（`plan116_helper_fn`）保持不变。
3. **B3（列表元素视图作只读实参）**：在普通 Auto 面允许 `for row in rows { jstrs(row) }` 将 `VT::List(_)` 元素视图作为只读调用实参传入（与已有字段形态列表 `b.items` 共享句柄语义对齐），继续拒绝 `let`/`return`/`push`/赋值逃逸。

**非目标（按用户裁定保留现状）**：
- **B4**（`xs[i].f = v`）：保持 `source.place-elem-field` 拒绝（PLAN-1082 D-1082-10 冻结面），模板侧可用 `var tmp = xs[i].clone(); tmp.f = v; xs[i] = tmp.move` 改写。
- **B5**（`.move` 仅限具名局部）：保留既定所有权规则。

## 目标

- 修复 `explicit[ctx_xstyle] = x` 等 `IndexAssign` 报错归属错乱到前面模块（`app::ir:42151..42159`）的问题，保证包级诊断的模块、偏移与函数名精确对应源文件。
- 一次运行输出全部阶段诊断（不因单条截断阻塞多轮盘点）。
- 使普通 Auto 包中 `-> str` 函数返回累加字符串变量（`n/o/r/o6`）直接编译运行通过，同时不破坏 AGE 面 `plan116_helper_fn`。
- 使普通 Auto 中 `for row in rows { jstrs(row) }` 列表元素视图实参通过。

## 架构方案

1. **B2-1（`crates/core/src/source/packages/binding.rs`）**：
   - `shift_stmt` 补齐 `Stmt::IndexAssign` 的 `ia.base.span` 平移，以及 `Stmt::NestedFn`、`Stmt::IsMatch`、`Item::Const`/`Item::Store`、`shift_type` 的漏平移字段。
   - `PackageDiagnostic` 新增 `pub function: Option<String>`，`BoundPackages::enclosing_function(flat_span)` 按最窄包含的函数/方法 span 反查原始名并在 `BoundPackages::locate` 中写入。
   - `resolve.rs` 中 `check_push_value` 对 `IndexAssign` / `PlaceAssign` / `.set` 区分 `"storing"` 与 `"pushing"` 提示语（保持 `source.move-required` 诊断码）。
2. **B2-2（`crates/auto-host-runtime/src/ace_entry.rs` + `crates/auto-lang-ace-host/src/{project,debug,lib,project_script}.rs` + `auto-man/crates/auto/src/ace_candidate.rs`）**：
   - `AceDiagnostic` 新增 `pub function: Option<String>`；`AceRunReport` 新增 `pub diagnostics: Vec<AceDiagnostic>`。
   - `project_script.rs` 与 `lib.rs::diag_list_report` 填充全量 `diagnostics` 并在首条消息附 `[fn <name>]`。
   - `auto-man` 的 `ace_candidate.rs` 保留首行格式兼容并逐条追加 `diagnostics[1..]`，同时写入 receipt。
3. **B1（`crates/core/src/source/infer.rs` + `crates/core/src/source/resolve.rs`）**：
   - `has_owning_call_return` 补 `Stmt::Assign`、`Stmt::Try`、`Stmt::With` 遍历。
   - `complete_owned_text_results` 在 `promote_concat_str == true` 时收敛计算被赋值为 owned 文本的文本局部（`collect_owned_text_assigned_locals`），使 `var out = ""` / `var out str = ""` 经 `out = out + ...` 后推导为 `StrOwned` 并提升函数返回类型为 `Str`。
   - `resolve.rs` aggregates `Stmt::Return` 在 `self.profile.is_auto_language() && self.fn_result == VT::StrOwned && value.vt == VT::Str` 时调用 `Self::own_dynamic_text(value)`。
4. **B3（`crates/core/src/source/resolve.rs` + `crates/core/src/verify.rs`）**：
   - `resolve.rs::check_argument_shape` 对普通 Auto 面非 `.move` 的 `VT::List(_)` 实参跳过 `reject_elem_view_use`。
   - `verify.rs::check_collection_rules` 对 `ordinary_auto` 下直接作为 `Call` 实参（含 `BorrowView` 包装）且类型为 `List` 的 `ListGet` 放行，其余逃逸路径仍报 `verify.view-escape`。

## 需求分析与背景调查

- 核查结论见 `D:/autostack/plan-artifacts/plan-006/ACE引擎语法问题报告.md` §12.5 与 §12.9：
  - `app::ir` span `42151..42159` 实为 `style.at` 偏移 `45432..45440` 的 `explicit[ctx_xstyle] = x`（`45432 - (academic 3137 + 1 + env 142 + 1) = 42151`），根因是 `shift_stmt` 漏了 `ia.base.span`。
  - `complete_auto_package` 已在普通 Auto 包启用 `promote_concat_str = true`，但 `has_owning_call_return` 漏了 `Stmt::Assign`，`collect_block_value` 也未跟踪赋值后的文本局部所有权升级。

## 详细设计

（同架构方案，按 Step 2–5 原子修改实施。）

## 测试设计

1. 新增 `crates/auto-lang-ace-host/tests/p1334_diagnostics_str_list_view.rs`，覆盖：
   - B2 span 对齐（跨模块 `IndexAssign` 缺 `.move` 命中真实模块、偏移和函数名）；
   - B2 全量多诊断输出（>=3 条跨模块诊断全返回）；
   - B2 verify 报错附带函数名；
   - B1 多形态 `-> str` 累加函数运行通过（字面量累加、循环累加、显式 `var out str`、链式 `out2 = out`、混合借用/拥有多分支返回）；
   - B3 `[][]str` 的 `for row in rows { jstrs(row) }` 运行通过，且 `let r = row` / `return row` / `out.push(row)` 仍被 `source.view-escape` 拒绝。
2. `auto-man/crates/auto/tests/plan1330_project_script_cli.rs` 新增 CLI 多诊断输出测试用例。
3. 运行 `cargo t ace-semantics ace-host auto-host-runtime`（`auto-lang`）与 `plan1330_project_script_cli`（`auto-man`）。
4. 使用新构建的 `auto.exe` 复测 `D:/autostack/plan-artifacts/plan-006/autopub/dialect/` 下的 `mini.py`、`mini2.py` 与 `walk2.py`。

## 验收标准

- `cargo t ace-semantics ace-host auto-host-runtime` 全部通过且零新增编译警告。
- `auto-man` `plan1330_project_script_cli` 全部通过且零新增编译警告。
- AutoPub `mini.py` / `mini2.py` 中 `n`、`o`、`r`、`o6` 全部 OK，`s`/`u`/`w`/`y` 保持预期错误。
- AutoPub `walk2.py` 原先错位的 `app::ir:42151..42159` 对齐到 `app::style` 的 `explicit[ctx_xstyle] = x` 并给出所在函数名与全部剩余 bind 诊断。

## 执行步骤

- [ ] Step 1: 分配 PLAN-1334 并建立 `D:/autostack/.wt/lang-1334/{auto-lang, auto-down, auto-man}` 分组工作树与 `D:/autostack/plan-artifacts/plan-1334/`。
- [ ] Step 2: 修复 `binding.rs` span 平移、`PackageDiagnostic.function` 与 `BoundPackages::locate`，及 `resolve.rs` `check_push_value` 文案。
- [ ] Step 3: 扩展 `AceDiagnostic` / `AceRunReport` 并打通 `auto-lang-ace-host` 与 `auto-man` 全量诊断与函数名输出。
- [ ] Step 4: 修复 `infer.rs` & `resolve.rs`（B1）及 `resolve.rs` & `verify.rs`（B3）。
- [ ] Step 5: 补齐回归测试并跑通 `cargo t`、`auto-man` CLI 测试及 AutoPub `mini.py`/`mini2.py`/`walk2.py` 复测。
- [ ] Step 6: 独立复审、删去 `plan-artifacts/plan-1334`、合入双仓 `master`、归档计划并通过 `wt-guard.ps1` 清理工作树。

## 复审记录

## 待澄清事项
