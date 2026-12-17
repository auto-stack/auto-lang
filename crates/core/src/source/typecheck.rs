//! Exact type checking for the `auto.source.core-i32.draft` and
//! `auto.source.scalar-i32.draft` profiles (PLAN-745 T-03, PLAN-767 T-03).
//!
//! Runs over the resolver output (names resolved, value types inferred) and
//! enforces the profile's exact-type rules with stage `verify` /
//! `source.type-mismatch` diagnostics:
//!
//! - arithmetic (`+ - * / %`) take two i32 operands and produce i32,
//! - relational (`< > <= >=`) take two i32 operands and produce bool,
//! - `== !=` take two operands of the SAME type (both i32 or both bool)
//!   and produce bool — mixed types are rejected, no implicit conversion,
//! - `&& ||` take two bool operands and produce bool,
//! - unary `-` takes i32 and produces i32; unary `!` takes bool and
//!   produces bool,
//! - `if`/`while`/`for` conditions must be bool,
//! - `return` values must match the function result type,
//! - call arguments must match the bound formal's type (through the
//!   named-argument map, not by position),
//! - annotated `let`/`var` initializers must match the annotation,
//! - assignment values must match the target local's type.
//!
//! Control flow (all-paths return) and mutability are deliberately NOT
//! checked here: the emitted HIR goes through the existing semantic
//! verifier (`crate::verify`), whose conservative rules own those rejections.

use super::ast::{BinOp, Receiver, UnaryOp};
use super::resolve::{
    param_position, FStrPart, RBlock, RExprKind, RStmt, ResolvedArg, ResolvedExpr, ResolvedFn,
    ResolvedProgram, VT,
};
use super::SourceProfile;
use std::collections::BTreeSet;

use crate::atom_text::{Diagnostic, Span, Stage};

pub fn typecheck(program: &ResolvedProgram) -> Result<(), Vec<Diagnostic>> {
    typecheck_with(program, SourceProfile::Core)
}

/// Typecheck with an explicit profile surface. The core surface cannot
/// reach scalar-only nodes (the parser rejected them), so the walk is
/// shared; only documentation of the checked rules differs.
pub fn typecheck_with(
    program: &ResolvedProgram,
    surface: SourceProfile,
) -> Result<(), Vec<Diagnostic>> {
    // PLAN-980 on-if 刀：AGE 两面的字符串相等性跨借用/owned 放行
    // （`t == "light"`——内容相等）；其它面（text 族等）保持严格拒绝。
    let age_eq = matches!(
        surface,
        SourceProfile::AgeComponent | SourceProfile::AgePackage
    );
    typecheck_with_skip(program, age_eq, &BTreeSet::new())
}

/// PLAN-909 §5.5: the whole-module typecheck walk, minus a named skip set —
/// a warm apply skips the bodies (and lambdas) of owners the frontend cache
/// reused verbatim. The skip is a REAL work skip: no `typecheck` body-work
/// is recorded for a skipped name.
pub fn typecheck_with_skip(
    program: &ResolvedProgram,
    age_eq: bool,
    skip: &BTreeSet<String>,
) -> Result<(), Vec<Diagnostic>> {
    let mut diags = Vec::new();
    for f in &program.fns {
        if skip.contains(&f.name) {
            continue;
        }
        check_block(&f.body, program, f, &mut diags, age_eq);
    }
    if diags.is_empty() {
        Ok(())
    } else {
        Err(diags)
    }
}

/// PLAN-828 D-01: typecheck ONE function body against the retained
/// (grafted) environment — the same `check_block` walk the whole-module
/// pass runs per function; every other entry is consulted, never
/// re-walked.
pub fn check_body_in(program: &ResolvedProgram, fn_index: usize) -> Vec<Diagnostic> {
    let mut diags = Vec::new();
    let f = &program.fns[fn_index];
    check_block(&f.body, program, f, &mut diags, false);
    diags
}

fn is_dyn_list(program: &ResolvedProgram, vt: VT) -> bool {
    matches!(vt, VT::List(li) if program.lists.get(li) == Some(&VT::Dyn))
}

fn text_list_element(program: &ResolvedProgram, vt: VT) -> bool {
    matches!(vt, VT::List(li) if program.lists.get(li).is_some_and(|elem| elem.is_text()))
}

fn describe_vt(program: &ResolvedProgram, vt: VT) -> String {
    fn inner(program: &ResolvedProgram, vt: VT, depth: usize) -> String {
        if depth < 8 {
            if let VT::List(li) = vt {
                if let Some(&elem) = program.lists.get(li) {
                    return format!("list<{}>", inner(program, elem, depth + 1));
                }
            } else if let VT::Array(ai) = vt {
                if let Some(&(len, elem)) = program.arrays.get(ai) {
                    return format!("[{len}]{}", inner(program, elem, depth + 1));
                }
            }
        }
        vt.as_str().to_string()
    }
    inner(program, vt, 0)
}

/// PLAN-120（T-14）：所有类型相等位的统一入口——先判动态列表边界，再报
/// `expected …, found …`。
fn expect_vt(
    program: &ResolvedProgram,
    diags: &mut Vec<Diagnostic>,
    expected: VT,
    found: VT,
    span: Span,
) {
    if expected != found && list_dynamic_boundary(program, expected, found) {
        return;
    }
    diags.push(Diagnostic::new(
        Stage::Verify,
        "source.type-mismatch",
        format!(
            "expected {}, found {}",
            describe_vt(program, expected),
            describe_vt(program, found)
        ),
        span,
    ));
}

/// PLAN-120（T-14）：AGE 面的**动态列表边界**——无类型 `list` 字段
/// （`tree_expanded`/`tree_nodes`）与宿主填充值（`json.to_value(fs.tree(…))`
/// 的 `Dyn`）可以和带元素的 `List<T>` 互相赋值。VM 的 `list` 本就是动态容器；
/// 受检面只保留两侧都带元素且都不是 `Dyn` 时的类型相等要求（`List<int>` →
/// `List<str>` 仍拒）。
fn list_dynamic_boundary(program: &ResolvedProgram, want: VT, found: VT) -> bool {
    match (want, found) {
        (VT::List(want), VT::List(found)) => {
            program.lists.get(want).copied() == Some(VT::Dyn)
                || program.lists.get(found).copied() == Some(VT::Dyn)
        }
        (VT::List(_), VT::Dyn) => true,
        _ => false,
    }
}

fn check_block(
    root: &RBlock,
    program: &ResolvedProgram,
    f: &ResolvedFn,
    diags: &mut Vec<Diagnostic>,
    age_eq: bool,
) {
    crate::body_work::record_typecheck(&f.work_key(&program.records));
    // Iterative walk (R6: block nesting is unlimited, so no recursion).
    // Frames advance one statement at a time; an if pushes its else-arm
    // frame before its then-arm frame (LIFO), so conditions, arms and
    // following statements are checked in exactly the previous recursive
    // order.
    struct TCFrame<'a> {
        src: &'a RBlock,
        idx: usize,
    }
    let mut frames: Vec<TCFrame> = vec![TCFrame { src: root, idx: 0 }];
    while let Some(frame) = frames.last_mut() {
        let next = {
            let src: &RBlock = frame.src;
            let n = src.stmts.get(frame.idx);
            if n.is_some() {
                frame.idx += 1;
            }
            n
        };
        let Some(s) = next else {
            frames.pop();
            continue;
        };
        match s {
            RStmt::Let { local, value, .. } => {
                check_expr(value, program, f, diags, age_eq);
                // With an annotation the resolver pinned the local's type to
                // it; without one the local took the value's type, so this
                // compares annotation vs initializer exactly.
                let want = f.locals[local.0].vt;
                if value.vt != want
                    && !list_dynamic_boundary(program, want, value.vt)
                    // PLAN-1190 (041 dock-layout): the same AGE text write
                    // allowance the assignment arm carries — a local promoted
                    // to owned text still accepts its borrowed-view initializer
                    // (`var name str = stem` then `name = name + "-"`).
                    && !(age_eq && value.vt.is_text() && want.is_text())
                {
                    expect_vt(program, diags, want, value.vt, value.span);
                }
            }
            RStmt::Assign {
                local, path, value, ..
            } => {
                check_expr(value, program, f, diags, age_eq);
                if local.0 != usize::MAX {
                    // the write target's type: the path's final field for
                    // field-path places, the local itself otherwise
                    let mut want = f.locals[local.0].vt;
                    for (ri, fi) in path {
                        want = program.records[*ri].fields[*fi].vt;
                    }
                    if value.vt != want
                        // PLAN-117（round-31 ②）：AGE 面文本写位跨借用/owned
                        // 放行（内容写入；AP-4 字面量提升与 json 值链 coerce
                        // 的 owned 产物落回借用期望位——029 真语料字段写）。
                        && !(age_eq && value.vt.is_text() && want.is_text())
                        // PLAN-120（T-14）：动态列表边界（见 helper）。
                        && !list_dynamic_boundary(program, want, value.vt)
                        // PLAN-110（Q7）：**动态列表**字段接收 json 值域（Dyn）——
                        // 运行期 JSON 数组即列表（`Http.get_json` 的顶层数组赋值，
                        // 017 的 contacts/messages）。非数组由运行期拒绝。
                        && !(is_dyn_list(program, want) && value.vt == VT::Dyn)
                    {
                        expect_vt(program, diags, want, value.vt, value.span);
                    }
                }
            }
            // PLAN-862: the script tail — its assertions live in resolve
            // (position + i32-only); here it is just one more expression
            // whose operators/arguments must typecheck.
            RStmt::ExprStmt { value, span } => {
                check_expr(value, program, f, diags, age_eq);
                if age_eq && value.vt != VT::Unit {
                    diags.push(Diagnostic::new(
                        Stage::Text,
                        "source.unsupported",
                        "AGE expression statements must perform a unit effect. Use a value in an initializer, assignment, condition, or return.",
                        *span,
                    ).tagged(crate::atom_text::SurfaceFact::ProfileSurface));
                }
            }
            RStmt::Fail { value, .. } => check_expr(value, program, f, diags, age_eq),
            RStmt::Return { value, .. } => {
                check_expr(value, program, f, diags, age_eq);
                // PLAN-1134（T-02）：AGE 的 `~T` 结果是**文档类型**（调用点必须
                // `.await`）；函数体 `return` 的仍是 payload 值。scheduler 面
                // 的 future 句柄语义不受此放行影响（只在 age_eq 面生效）。
                let deferred_payload = age_eq
                    && matches!(f.result, VT::Deferred(i)
                        if program.function_types.get(i).is_some_and(|sig| sig.result == value.vt));
                if value.vt != f.result && !deferred_payload {
                    expect_vt(program, diags, f.result, value.vt, value.span);
                }
            }
            RStmt::If {
                cond, then, els, ..
            } => {
                check_expr(cond, program, f, diags, age_eq);
                if cond.vt != VT::Bool {
                    expect_vt(program, diags, VT::Bool, cond.vt, cond.span);
                }
                if let Some(e) = els {
                    frames.push(TCFrame { src: e, idx: 0 });
                }
                frames.push(TCFrame { src: then, idx: 0 });
            }
            RStmt::While { cond, body, .. } => {
                check_expr(cond, program, f, diags, age_eq);
                if cond.vt != VT::Bool {
                    expect_vt(program, diags, VT::Bool, cond.vt, cond.span);
                }
                frames.push(TCFrame { src: body, idx: 0 });
            }
            RStmt::Loop { body, .. } => frames.push(TCFrame { src: body, idx: 0 }),
            RStmt::Break { .. } | RStmt::Continue { .. } | RStmt::EndView { .. } => {}
        }
    }
}

/// Borrow-mode contract (PLAN-771 / 774 D-04): a record param declared
/// `mut` must receive a `p.mut` argument, and a `p.mut` argument must land
/// on a `mut` param — both directions are `source.type-mismatch` at the
/// call site (the HIR verifier re-checks on the emitted borrows).
fn check_arg_modes(
    fn_index: usize,
    first_visible: usize,
    args: &[ResolvedArg],
    program: &ResolvedProgram,
    diags: &mut Vec<Diagnostic>,
    span: Span,
) {
    let Some(callee) = program.fns.get(fn_index) else {
        return;
    };
    for a in args {
        let pos = match &a.name {
            None => args.iter().position(|x| std::ptr::eq(x, a)),
            Some(n) => callee.param_names.iter().position(|p| *p == n.name),
        };
        let Some(pos) = pos else { continue };
        let param_i = pos + first_visible;
        let param_mut = callee.param_modes.get(param_i).copied() == Some(true);
        let arg_is_mut = matches!(a.value.kind, RExprKind::BorrowMut { .. });
        let param_is_record = matches!(callee.params.get(param_i), Some(VT::Rec(_)));
        if param_is_record && param_mut && !arg_is_mut {
            diags.push(Diagnostic::new(
                Stage::Verify,
                "source.type-mismatch",
                format!(
                    "parameter `{}` of `{}` is declared `mut` and requires a `.mut` argument at the call site",
                    callee.param_names.get(param_i).unwrap_or(&"?".to_string()),
                    callee.name
                ),
                span,
            ));
        }
        if arg_is_mut && (!param_mut || !param_is_record) {
            diags.push(Diagnostic::new(
                Stage::Verify,
                "source.type-mismatch",
                format!(
                    "a `.mut` argument requires the parameter to be a `mut` record parameter of `{}`",
                    callee.name
                ),
                span,
            ));
        }
    }
}

fn check_expr(
    root: &ResolvedExpr,
    program: &ResolvedProgram,
    f: &ResolvedFn,
    diags: &mut Vec<Diagnostic>,
    age_eq: bool,
) {
    // Iterative walk (R3-QA-02): legal operator chains are unbounded in
    // depth, so no recursion. Visitation order (operands left-to-right
    // before the node's own checks) matches the previous recursive form.
    let mut stack: Vec<&ResolvedExpr> = vec![root];
    while let Some(e) = stack.pop() {
        match &e.kind {
            // PLAN-962: tuple literal elements typecheck recursively (the
            // tuple VT equals the interned shape by construction).
            RExprKind::TupleLit { elems } => {
                for el in elems {
                    stack.push(el);
                }
            }
            RExprKind::TupleGet { base, .. } => {
                stack.push(base);
            }
            // PLAN-117（U05 029 真语料）：if 表达式——cond/then/链/末 else
            // 逐支走检（类型收敛由 resolve 完成；verify 面只核对可诊断性）。
            RExprKind::If {
                cond,
                then,
                else_chain,
                els,
                ..
            } => {
                stack.push(cond);
                stack.push(then);
                for (c, t) in else_chain {
                    stack.push(c);
                    stack.push(t);
                }
                if let Some(e) = els {
                    stack.push(e);
                }
            }
            RExprKind::IntLit(_)
            | RExprKind::BoolLit(_)
            | RExprKind::ReadLocal(_)
            | RExprKind::StrLit(_)
            | RExprKind::CharLit(_)
            // PLAN-961: a typed literal is a leaf.
            | RExprKind::TypedLit { .. }
            | RExprKind::Method { .. }
            | RExprKind::Unit
            | RExprKind::Move { .. } => {}
            // PLAN-939 S06: a named callback target is a leaf whose
            // VT::Function type already confines it to a foreign call's
            // callback lane argument (every other binding rule mismatches).
            // Only a FREE source function may serve (methods carry owner
            // symbols the lane never marshals).
            RExprKind::CallbackRef { fn_index } => {
                if program
                    .fns
                    .get(*fn_index)
                    .map(|f| f.receiver)
                    != Some(Receiver::Free)
                {
                    diags.push(Diagnostic::new(
                        Stage::Verify,
                        "source.foreign.callback-target",
                        "a callback target must be a free source function",
                        e.span,
                    ));
                }
            }
            RExprKind::TypeWord(_) => {
                diags.push(Diagnostic::new(
                    Stage::Verify,
                    "source.type-mismatch",
                    "a type word is only allowed inside `.to(...)` or as the `char.from_codepoint` receiver",
                    e.span,
                ));
            }
            // PLAN-936（T-04）：走到 typecheck 的 HashExpr = 未服务 CT 需求
            // ——受控拒（合法路径：CT 车道在发射前以冻结常量结构性替换该
            // 节点，T-06/T-07）。子树不再走检（同一需求的诊断不重复）。
            RExprKind::HashExpr { .. } => {
                diags.push(Diagnostic::new(
                    Stage::Verify,
                    "source.cte.unserved",
                    "a `#{ ... }` compile-time demand was not served — this compile lane carries                      no CT service (the frozen constant must replace the node before emit)",
                    e.span,
                ));
            }
            // meta 查询只在 HashExpr 子树内可绑定（bind 强制）；独立出现为
            // 防御性受控拒。
            RExprKind::MetaQuery { .. } => {
                diags.push(Diagnostic::new(
                    Stage::Verify,
                    "source.cte.unserved",
                    "a CT meta query is only legal inside a `#{ ... }` compile-time demand",
                    e.span,
                ));
            }
            RExprKind::CallIntrinsic { args, .. } => {
                stack.extend(args.iter());
            }
            // PLAN-960: global accessors are already typed by the resolver
            // from the pseudo-signature; only the written value needs a walk.
            RExprKind::CallGlobalGet { .. } => {}
            RExprKind::CallGlobalSet { value, .. } => stack.push(value),
            RExprKind::CallFn { fn_index, args } => {
                let callee = program.fns.get(*fn_index);
                for (idx, a) in args.iter().enumerate() {
                    stack.push(&a.value);
                    if let Some(c) = callee {
                        if let Some(pos) = param_position(idx, a, c) {
                            let want = c.params[pos];
                            // PLAN-105 T-02（U03 真语料 012）：AGE 入口允许文本实参
                            // 跨借用/owned（`str` ↔ `Str` 同一文本内容语义）。
                            let text_cross = age_eq
                                && want.is_text()
                                && a.value.vt.is_text();
                            // PLAN-118：AGE 面文本列表实参同样跨借用/owned
                            //（`List<str>` ↔ `List<Str>`；088 的裸 `List` 形参
                            // 收模型文本列表）。
                            let text_list_cross = age_eq
                                && (text_list_element(program, want)
                                    || is_dyn_list(program, want))
                                && matches!(a.value.vt, VT::List(_));
                            if a.value.vt != want && !text_cross && !text_list_cross {
                                expect_vt(program, diags, want, a.value.vt, a.value.span);
                            }
                        }
                    }
                }
                if let Some(d) = fn_index
                    .checked_sub(program.fns.len())
                    .and_then(|i| program.foreign_by_slot(i))
                {
                    // PLAN-939: ONE resource-aware signature (scalar is its
                    // special case). Record/callback shapes were admitted
                    // by the signature pass; here only the per-argument
                    // type, borrow mode and move rules are checked.
                    let sig = match crate::foreign_resources::source_sig_readonly_full(
                        d,
                        &program.records,
                        &program.extern_handles,
                        &program.function_types,
                        Some(&program.lists),
                        Some(&program.variants),
                    ) {
                        Ok(s) => s,
                        Err((code, message)) => {
                            diags.push(Diagnostic::new(Stage::Verify, code, message, e.span));
                            continue;
                        }
                    };
                    for (idx, a) in args.iter().enumerate() {
                        let pos = a
                            .name
                            .as_ref()
                            .and_then(|n| {
                                n.name
                                    .strip_prefix("arg")
                                    .and_then(|i| i.parse::<usize>().ok())
                            })
                            .unwrap_or(idx);
                        if let Some(want) = sig.params.get(pos).copied() {
                            if a.value.vt != want && !(want == VT::Str && a.value.vt == VT::StrOwned) {
                                expect_vt(program, diags, want, a.value.vt, a.value.span);
                            }
                            // `Rec{role: Mut}` needs the explicit `.mut`
                            // borrow; every other lane must NOT be `.mut`.
                            let is_mut_arg = matches!(a.value.kind, RExprKind::BorrowMut { .. });
                            let want_mut = sig.mut_params.get(pos).copied().unwrap_or(false);
                            if want_mut != is_mut_arg {
                                diags.push(Diagnostic::new(
                                    Stage::Verify,
                                    "source.foreign-mode",
                                    if want_mut {
                                        "foreign mut record view requires an explicit `.mut` argument"
                                    } else {
                                        "`.mut` is only legal for a foreign mut record view"
                                    },
                                    a.value.span,
                                ));
                            }
                        }
                        if a.moved {
                            // Ownership transfer is only meaningful on a
                            // provider handle lane (plan §5.2 move point).
                            let is_handle = matches!(
                                crate::foreign_resources::param_kind(d, pos),
                                Some(
                                    ace_foreign_contract::resource::ResKind::Handle { .. }
                                        | ace_foreign_contract::resource::ResKind::TypedHandle {
                                            consume: true,
                                            ..
                                        }
                                )
                            );
                            if !is_handle {
                                diags.push(Diagnostic::new(
                                    Stage::Verify,
                                    "source.foreign-mode",
                                    "only a consuming foreign handle argument can be moved",
                                    a.value.span,
                                ));
                            }
                        }
                    }
                } else {
                    check_arg_modes(*fn_index, 0, args, program, diags, e.span);
                }
            }
            RExprKind::CallClosure { callee, args } => {
                stack.push(callee.as_ref());
                let signature = match callee.vt {
                    VT::Function(index) => program.function_types.get(index),
                    _ => None,
                };
                for (index, arg) in args.iter().enumerate() {
                    stack.push(&arg.value);
                    if let Some(want) = signature.and_then(|s| s.params.get(index)).copied() {
                        if arg.value.vt != want {
                            expect_vt(program, diags, want, arg.value.vt, arg.value.span);
                        }
                    }
                }
                if let Some(signature) = signature {
                    if args.len() != signature.params.len() {
                        diags.push(Diagnostic::new(
                            Stage::Verify,
                            "source.argument",
                            format!(
                                "closure expects {} argument(s), found {}",
                                signature.params.len(),
                                args.len()
                            ),
                            e.span,
                        ));
                    }
                    if e.vt != signature.result {
                        expect_vt(program, diags, signature.result, e.vt, e.span);
                    }
                }
            }
            RExprKind::CreateClosure { callee, captures } => {
                // PLAN-909: the callee is referenced by its owner-stable
                // name; the module index never leaks here (inserting an
                // unrelated lambda shifts no cached body).
                if let Some(closure) = program.fns.iter().find(|f| &f.name == callee) {
                    let signature = match e.vt {
                        VT::Function(index) => program.function_types.get(index),
                        _ => None,
                    };
                    if signature.is_none_or(|signature| {
                        signature.params != closure.params || signature.result != closure.result
                    }) {
                        expect_vt(program, diags, VT::Function(usize::MAX), e.vt, e.span);
                    }
                    let mut capture_locals: Vec<_> = closure
                        .locals
                        .iter()
                        .filter(|local| local.is_capture)
                        .collect();
                    capture_locals.sort_by_key(|local| local.capture_index);
                    if captures.len() != capture_locals.len() {
                        diags.push(Diagnostic::new(
                            Stage::Verify,
                            "source.closure-env-mismatch",
                            "closure capture list does not match its environment declaration",
                            e.span,
                        ));
                    }
                    for ((source, mode), target) in captures.iter().zip(capture_locals) {
                        let Some(source_decl) = f.locals.get(source.0) else {
                            continue;
                        };
                        let want = target.vt;
                        let matches = source_decl.vt == want
                            || (*mode == crate::hir::CaptureMode::Borrow
                                && source_decl.vt == VT::StrOwned
                                && want == VT::Str);
                        if !matches {
                            expect_vt(program, diags, want, source_decl.vt, e.span);
                        }
                    }
                }
            }
            RExprKind::Binary { op, lhs, rhs, .. } => {
                // push rhs first so lhs is checked first (LIFO)
                stack.push(rhs.as_ref());
                stack.push(lhs.as_ref());
                match op {
                    BinOp::Add => {
                        // PLAN-770: text + text is concatenation; i32 + i32
                        // stays arithmetic. Any mixed shape is a mismatch.
                        // PLAN-961: same-type non-I32 numeric pairs are the
                        // typed surface.
                        let both_text = lhs.vt.is_text() && rhs.vt.is_text();
                        let both_i32 = lhs.vt == VT::I32 && rhs.vt == VT::I32;
                        let typed_num = crate::source::resolve::vt_is_numeric(lhs.vt)
                            && !matches!(lhs.vt, VT::I32)
                            && lhs.vt == rhs.vt;
                        if !both_text && !both_i32 && !typed_num {
                            expect_vt(program, diags, VT::I32, lhs.vt, lhs.span);
                            expect_vt(program, diags, VT::I32, rhs.vt, rhs.span);
                        }
                    }
                    BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem => {
                        // PLAN-961: same-type non-I32 numeric operands are
                        // the typed surface (resolver-typed); skip the i32
                        // expectation.
                        let typed_num = crate::source::resolve::vt_is_numeric(lhs.vt)
                            && !matches!(lhs.vt, VT::I32)
                            && lhs.vt == rhs.vt;
                        if !typed_num {
                            for (role, v) in [("lhs", lhs), ("rhs", rhs)] {
                                if v.vt != VT::I32 {
                                    expect_vt(program, diags, VT::I32, v.vt, v.span);
                                    let _ = role;
                                }
                            }
                        }
                    }
                    BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                        // PLAN-961: as above — same-type numeric pairs pass.
                        let typed_num = crate::source::resolve::vt_is_numeric(lhs.vt)
                            && !matches!(lhs.vt, VT::I32)
                            && lhs.vt == rhs.vt;
                        if !typed_num {
                            for v in [lhs.as_ref(), rhs.as_ref()] {
                                if v.vt != VT::I32 {
                                    expect_vt(program, diags, VT::I32, v.vt, v.span);
                                }
                            }
                        }
                    }
                    BinOp::Eq | BinOp::Ne => {
                        // PLAN-980 on-if 刀：AGE 面字符串相等性跨借用/owned
                        // 放行（内容相等）；其它面保持严格（text 族负控在案）。
                        let str_pair = age_eq
                            && matches!(
                                (lhs.vt, rhs.vt),
                                (VT::Str, VT::StrOwned) | (VT::StrOwned, VT::Str)
                            );
                        if lhs.vt != rhs.vt && !str_pair {
                            diags.push(Diagnostic::new(
                                Stage::Verify,
                                "source.type-mismatch",
                                format!(
                                    "both operands of `{}` must have the same type ({} vs {})",
                                    op.as_str(),
                                    lhs.vt.as_str(),
                                    rhs.vt.as_str()
                                ),
                                lhs.span.join(rhs.span),
                            ));
                        }
                    }
                    BinOp::And | BinOp::Or => {
                        for v in [lhs.as_ref(), rhs.as_ref()] {
                            if v.vt != VT::Bool {
                                expect_vt(program, diags, VT::Bool, v.vt, v.span);
                            }
                        }
                    }
                    // PLAN-961: the typed numeric surface — same-type
                    // numeric operands for every numeric op; the bit ops
                    // are int-only. The resolver validated this; the walk
                    // re-verifies (defense in depth).
                    BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor => {
                        if crate::source::resolve::vt_is_numeric(lhs.vt)
                            && lhs.vt == rhs.vt
                            && !crate::source::resolve::vt_is_float(lhs.vt)
                        {
                            // ok
                        } else {
                            diags.push(Diagnostic::new(
                                Stage::Verify,
                                "source.type-mismatch",
                                format!(
                                    "bit operator `{}` requires same-type integer operands ({} vs {})",
                                    op.as_str(),
                                    lhs.vt.as_str(),
                                    rhs.vt.as_str()
                                ),
                                lhs.span.join(rhs.span),
                            ));
                        }
                    }
                    BinOp::NullCoalesce => {
                        unreachable!("?? lowers to control flow in resolve")
                    }
                }
            }
            // -- record profile (PLAN-771): typing was resolved inline in
            // the resolve stage (nominal ctor fields, per-segment field
            // paths, method sigs); here the borrow-mode contract is
            // enforced (a `mut` record param requires its `p.mut` argument;
            // a `p.mut` argument requires a `mut` param) and children walk.
            RExprKind::CtorPos { args, .. } => {
                for a in args {
                    stack.push(&a.value);
                }
            }
            RExprKind::CtorNamed { fields, .. } => {
                for (_, v) in fields {
                    stack.push(v);
                }
            }
            RExprKind::FieldGet { base, .. } => {
                stack.push(base.as_ref());
            }
            RExprKind::BorrowMut { .. } => {}
            // PLAN-782: `r.clone()` carries the receiver's record type;
            // nominal equality was already established at dispatch.
            RExprKind::RecordClone { .. } => {}
            RExprKind::OwnedClone { operand } => stack.push(operand),
            RExprKind::MethodCall {
                fn_index,
                recv,
                args,
            } => {
                if let Some(r) = recv {
                    stack.push(r.as_ref());
                }
                check_arg_modes(
                    *fn_index,
                    if recv.is_some() { 1 } else { 0 },
                    args,
                    program,
                    diags,
                    e.span,
                );
                for a in args {
                    stack.push(&a.value);
                }
            }
            RExprKind::Unary { op, operand } => {
                stack.push(operand.as_ref());
                match op {
                    UnaryOp::Neg => {
                        // PLAN-961: typed negation admits the signed and
                        // float numerics (unsigned was rejected at bind).
                        let typed_num = crate::source::resolve::vt_is_numeric(operand.vt)
                            && !matches!(operand.vt, VT::I32);
                        if operand.vt != VT::I32 && !typed_num {
                            expect_vt(program, diags, VT::I32, operand.vt, operand.span);
                        }
                    }
                    UnaryOp::Not => {
                        if operand.vt != VT::Bool {
                            expect_vt(program, diags, VT::Bool, operand.vt, operand.span);
                        }
                    }
                }
            }
            // -- PLAN-864 collections surface: typing was resolved inline
            // (list interning, ctor arms); here the element/arg type
            // contracts are enforced and children walk.
            RExprKind::ListNew { list } => {
                if e.vt != VT::List(*list) {
                    expect_vt(program, diags, VT::List(*list), e.vt, e.span);
                }
            }
            RExprKind::ArrayNew { array, elems } => {
                if e.vt != VT::Array(*array) {
                    expect_vt(program, diags, VT::Array(*array), e.vt, e.span);
                }
                if let Some(&(len, elem_vt)) = program.arrays.get(*array) {
                    for el in elems {
                        stack.push(el);
                        if el.vt != elem_vt {
                            expect_vt(program, diags, elem_vt, el.vt, el.span);
                        }
                    }
                    let _ = len;
                }
            }
            RExprKind::ListLen { list } => {
                stack.push(list.as_ref());
                if e.vt != VT::I32 {
                    expect_vt(program, diags, VT::I32, e.vt, e.span);
                }
                if !matches!(list.vt, VT::List(_) | VT::Array(_)) {
                    expect_vt(program, diags, VT::List(0), list.vt, list.span);
                }
            }
            RExprKind::ListClear { list } => {
                stack.push(list.as_ref());
                if e.vt != VT::Unit || !matches!(list.vt, VT::List(_)) {
                    expect_vt(program, diags, VT::Unit, e.vt, e.span);
                }
            }
            RExprKind::ListSameRef { lhs, rhs } => {
                stack.push(lhs.as_ref());
                stack.push(rhs.as_ref());
                if !matches!(lhs.vt, VT::List(_)) {
                    expect_vt(program, diags, VT::List(0), lhs.vt, lhs.span);
                } else if rhs.vt != lhs.vt {
                    expect_vt(program, diags, lhs.vt, rhs.vt, rhs.span);
                }
                if e.vt != VT::Bool {
                    expect_vt(program, diags, VT::Bool, e.vt, e.span);
                }
            }
            RExprKind::ListPush { list, value } => {
                stack.push(list.as_ref());
                stack.push(value.as_ref());
                if let VT::List(li) = list.vt {
                    let elem = program.lists.get(li).copied().unwrap_or(VT::I32);
                    if value.vt != elem {
                        expect_vt(program, diags, elem, value.vt, value.span);
                    }
                }
                if e.vt != VT::Unit {
                    expect_vt(program, diags, VT::Unit, e.vt, e.span);
                }
            }
            RExprKind::ListInsert { list, index, value }
            | RExprKind::ListSet { list, index, value } => {
                stack.push(list.as_ref());
                stack.push(index.as_ref());
                stack.push(value.as_ref());
                if index.vt != VT::I32 {
                    expect_vt(program, diags, VT::I32, index.vt, index.span);
                }
                if let Some(elem) = match list.vt {
                    VT::List(li) => program.lists.get(li).copied(),
                    VT::Array(ai) => program.arrays.get(ai).map(|&(_, ev)| ev),
                    _ => None,
                } {
                    if value.vt != elem {
                        expect_vt(program, diags, elem, value.vt, value.span);
                    }
                }
                if e.vt != VT::Unit {
                    expect_vt(program, diags, VT::Unit, e.vt, e.span);
                }
            }
            RExprKind::ListGet { list, index } | RExprKind::ListRemove { list, index } => {
                stack.push(list.as_ref());
                stack.push(index.as_ref());
                if index.vt != VT::I32 {
                    expect_vt(program, diags, VT::I32, index.vt, index.span);
                }
                if let Some(elem) = match list.vt {
                    VT::List(li) => program.lists.get(li).copied(),
                    VT::Array(ai) => program.arrays.get(ai).map(|&(_, ev)| ev),
                    _ => None,
                } {
                    if e.vt != elem {
                        expect_vt(program, diags, elem, e.vt, e.span);
                    }
                }
            }
            RExprKind::ListFieldGet { list, index, path } => {
                stack.push(list.as_ref());
                stack.push(index.as_ref());
                if index.vt != VT::I32 {
                    expect_vt(program, diags, VT::I32, index.vt, index.span);
                }
                check_field_path_vt(program, path, e.vt, e.span, diags);
            }
            RExprKind::ElemView { list, index, path } => {
                stack.push(list.as_ref());
                stack.push(index.as_ref());
                if index.vt != VT::I32 {
                    expect_vt(program, diags, VT::I32, index.vt, index.span);
                }
                check_field_path_vt(program, path, e.vt, e.span, diags);
                // PLAN-962: a whole-element view's terminal type is the
                // list's ELEMENT type — the 864-era whole-element views
                // were Str-terminal only; the aggregates surface extends
                // the same shape to every owned element kind.
                if let VT::List(li) = list.vt {
                    let elem = program.lists.get(li).copied().unwrap_or(VT::I32);
                    if path.is_empty() {
                        if e.vt != elem {
                            expect_vt(program, diags, elem, e.vt, e.span);
                        }
                    } else if e.vt != VT::StrOwned {
                        expect_vt(program, diags, VT::StrOwned, e.vt, e.span);
                    }
                }
            }
            RExprKind::VariantCtor {
                variant,
                disc,
                payload,
            } => {
                if let Some(pl) = payload {
                    stack.push(pl.as_ref());
                }
                if e.vt != VT::Variant(*variant) {
                    expect_vt(program, diags, VT::Variant(*variant), e.vt, e.span);
                }
                if let Some(v) = program.variants.get(*variant) {
                    match (v.arms.get(*disc as usize), payload) {
                        (Some((_, Some(pvt))), Some(pl)) => {
                            if pl.vt != *pvt {
                                expect_vt(program, diags, *pvt, pl.vt, pl.span);
                            }
                        }
                        (Some((_, None)), Some(pl)) => {
                            expect_vt(program, diags, VT::Unit, pl.vt, pl.span);
                        }
                        (Some((_, Some(_))), None) => {
                            diags.push(Diagnostic::new(
                                Stage::Verify,
                                "source.argument",
                                format!(
                                    "arm `{}` requires a payload value",
                                    v.arms[*disc as usize].0
                                ),
                                e.span,
                            ));
                        }
                        _ => {}
                    }
                }
            }
            RExprKind::CtorUnknown { name, .. } => {
                diags.push(Diagnostic::new(
                    Stage::Verify,
                    "source.type-ambiguous",
                    format!(
                        "constructor `{}` has no expected type here (bare constructors bind in returns, annotated lets and assignments)",
                        name
                    ),
                    e.span,
                ));
            }
            RExprKind::VariantGuardTest { variant, disc, .. } => {
                if e.vt != VT::Bool {
                    expect_vt(program, diags, VT::Bool, e.vt, e.span);
                }
                check_disc(program, *variant, *disc, e.span, diags);
            }
            RExprKind::VariantProject { variant, disc, .. } => {
                check_disc(program, *variant, *disc, e.span, diags);
            }
            // -- PLAN-964 object/nil/FStr surface --------------------------
            // Resolve already pinned these types (elem homogeneity, Str
            // keys, i32 display domain); the walk only descends operands.
            RExprKind::ObjectCtor { args, .. } => {
                stack.extend(args.iter());
            }
            RExprKind::ObjectGet { base, key } => {
                stack.push(base);
                stack.push(key);
            }
            RExprKind::ObjectSet { base, key, value } => {
                stack.push(base);
                stack.push(key);
                stack.push(value);
            }
            RExprKind::NilLit => {}
            RExprKind::TextDisplay { operand } | RExprKind::DynCast { operand, .. } => {
                stack.push(operand)
            }
            RExprKind::FStr { parts } => {
                for p in parts {
                    let (FStrPart::Text(e) | FStrPart::Expr(e)) = p;
                    stack.push(e);
                }
            }
        }
    }
}

/// PLAN-864: the final type of a resolved field path through the record
/// table must equal the declared expression type.
fn check_field_path_vt(
    program: &ResolvedProgram,
    path: &[(usize, usize)],
    want: VT,
    span: crate::atom_text::Span,
    diags: &mut Vec<Diagnostic>,
) {
    let Some(&(ri, fi)) = path.last() else {
        return;
    };
    let Some(rec) = program.records.get(ri) else {
        return;
    };
    let Some(f) = rec.fields.get(fi) else {
        return;
    };
    if f.vt != want {
        expect_vt(program, diags, f.vt, want, span);
    }
}

/// PLAN-864: a dispatch discriminant must name an existing arm.
fn check_disc(
    program: &ResolvedProgram,
    variant: usize,
    disc: u32,
    span: crate::atom_text::Span,
    diags: &mut Vec<Diagnostic>,
) {
    if let Some(v) = program.variants.get(variant) {
        if disc as usize >= v.arms.len() {
            diags.push(Diagnostic::new(
                Stage::Verify,
                "source.pattern-unknown-arm",
                format!("discriminant {} out of range for `{}`", disc, v.name),
                span,
            ));
        }
    }
}
