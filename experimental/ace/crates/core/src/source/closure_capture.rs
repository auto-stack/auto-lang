//! PLAN-865 free-local capture discovery. This pass is deliberately separate
//! from lowering: it records first-use order and writes without selecting a
//! move/clone/borrow mode.

use std::collections::{BTreeMap, BTreeSet};

use crate::atom_text::Span;

use super::ast::{self, AggArmBody, Arg, ClosureBody, Expr, ExprKind, MatchPattern, Stmt};

// Walk contiguous binary operators left to right without recursive stack growth.
fn visit_binary_operands(lhs: &Expr, rhs: &Expr, mut visit: impl FnMut(&Expr)) {
    let mut pending = vec![rhs, lhs];
    while let Some(expr) = pending.pop() {
        if let ExprKind::Binary { lhs, rhs, .. } = &expr.kind {
            pending.extend([rhs.as_ref(), lhs.as_ref()]);
        } else {
            visit(expr);
        }
    }
}

// A unary chain introduces no scope or capture before its innermost operand.
fn innermost_unary_operand(mut expr: &Expr) -> &Expr {
    while let ExprKind::Unary { operand, .. } = &expr.kind {
        expr = operand;
    }
    expr
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct CaptureUse {
    pub name: String,
    pub span: Span,
    pub written: bool,
}

/// Find reads and writes of the enclosing function's locals that remain free
/// after accounting for lambda parameters and body-local declarations.
/// Results are ordered by first source occurrence, which is also the frozen
/// CREATE_CLOSURE/environment field order.
pub(crate) fn analyze_capture_uses(
    params: &[ast::Param],
    body: &ClosureBody,
    outer_locals: &BTreeSet<String>,
) -> Vec<CaptureUse> {
    let mut scopes = vec![params
        .iter()
        .map(|param| param.name.name.clone())
        .collect::<BTreeSet<_>>()];
    let mut uses = Vec::new();
    let mut by_name = BTreeMap::<String, usize>::new();

    fn record(
        id: &ast::Ident,
        written: bool,
        outer_locals: &BTreeSet<String>,
        scopes: &[BTreeSet<String>],
        uses: &mut Vec<CaptureUse>,
        by_name: &mut BTreeMap<String, usize>,
    ) {
        if !outer_locals.contains(&id.name)
            || scopes.iter().rev().any(|scope| scope.contains(&id.name))
        {
            return;
        }
        if let Some(index) = by_name.get(&id.name).copied() {
            uses[index].written |= written;
        } else {
            by_name.insert(id.name.clone(), uses.len());
            uses.push(CaptureUse {
                name: id.name.clone(),
                span: id.span,
                written,
            });
        }
    }

    fn visit_expr(
        expr: &Expr,
        outer_locals: &BTreeSet<String>,
        scopes: &mut Vec<BTreeSet<String>>,
        uses: &mut Vec<CaptureUse>,
        by_name: &mut BTreeMap<String, usize>,
    ) {
        match &expr.kind {
            // PLAN-936（T-04）：CT 需求原子——inner 递归（scalar-ct 面无
            // 闭包，本臂仅为穷尽性与未来面安全）。
            ExprKind::HashExpr { expr: inner } => {
                visit_expr(inner, outer_locals, scopes, uses, by_name)
            }
            // PLAN-968: await/go capture through their operand.
            ExprKind::Await(inner) | ExprKind::Go(inner) => {
                visit_expr(inner, outer_locals, scopes, uses, by_name)
            }
            // PLAN-117（U05 029 真语料）：if 表达式捕获 cond/then/链/els。
            ExprKind::If {
                cond,
                then,
                else_chain,
                els,
                ..
            } => {
                visit_expr(cond, outer_locals, scopes, uses, by_name);
                visit_expr(then, outer_locals, scopes, uses, by_name);
                for (c, t) in else_chain {
                    visit_expr(c, outer_locals, scopes, uses, by_name);
                    visit_expr(t, outer_locals, scopes, uses, by_name);
                }
                if let Some(e) = els {
                    visit_expr(e, outer_locals, scopes, uses, by_name);
                }
            }
            // PLAN-961: a typed literal captures nothing.
            ExprKind::TypedLit { .. } => {}
            // PLAN-962: a range captures through its bounds.
            ExprKind::Range { start, end, .. } => {
                visit_expr(start, outer_locals, scopes, uses, by_name);
                visit_expr(end, outer_locals, scopes, uses, by_name);
            }

            ExprKind::ArrayConditionalElem { cond, value } => {
                visit_expr(cond, outer_locals, scopes, uses, by_name);
                visit_expr(value, outer_locals, scopes, uses, by_name);
            }
            // PLAN-962: an array literal captures through its elements.
            ExprKind::ArrayLit(elems) => {
                for e in elems {
                    visit_expr(e, outer_locals, scopes, uses, by_name);
                }
            }
            // PLAN-962 (T-08): a grid captures through its cells.
            ExprKind::GridLit { rows, .. } => {
                for row in rows {
                    for e in row {
                        visit_expr(e, outer_locals, scopes, uses, by_name);
                    }
                }
            }
            // PLAN-962: a tuple literal captures through its elements.
            ExprKind::TupleLit(elems) => {
                for e in elems {
                    visit_expr(e, outer_locals, scopes, uses, by_name);
                }
            }
            ExprKind::Index { base, index } => {
                visit_expr(base, outer_locals, scopes, uses, by_name);
                visit_expr(index, outer_locals, scopes, uses, by_name);
            }
            ExprKind::PySlice { base, bounds } => {
                visit_expr(base, outer_locals, scopes, uses, by_name);
                for bound in bounds.iter().flatten() {
                    visit_expr(bound, outer_locals, scopes, uses, by_name);
                }
            }
            ExprKind::Var(id) => record(id, false, outer_locals, scopes, uses, by_name),
            ExprKind::Call { callee, args } => {
                record(callee, false, outer_locals, scopes, uses, by_name);
                for arg in args {
                    visit_arg(arg, outer_locals, scopes, uses, by_name);
                }
            }
            // PLAN-963（T-04）：值实参调用——值实参是字面量（不捕获），实参按
            // 普通调用捕获。
            ExprKind::ConstCall { callee, args, .. } => {
                record(callee, false, outer_locals, scopes, uses, by_name);
                for arg in args {
                    visit_arg(arg, outer_locals, scopes, uses, by_name);
                }
            }
            ExprKind::CallValue { callee, args } => {
                visit_expr(callee, outer_locals, scopes, uses, by_name);
                for arg in args {
                    visit_arg(arg, outer_locals, scopes, uses, by_name);
                }
            }
            ExprKind::Method { recv, args, .. } | ExprKind::MethodCall { recv, args, .. } => {
                visit_expr(recv, outer_locals, scopes, uses, by_name);
                for arg in args {
                    visit_arg(arg, outer_locals, scopes, uses, by_name);
                }
            }
            ExprKind::Binary { lhs, rhs, .. } => {
                visit_binary_operands(lhs, rhs, |operand| {
                    visit_expr(operand, outer_locals, scopes, uses, by_name);
                });
            }
            ExprKind::Unary { operand, .. } => {
                visit_expr(
                    innermost_unary_operand(operand),
                    outer_locals,
                    scopes,
                    uses,
                    by_name,
                )
            }
            ExprKind::Field { base, .. } => visit_expr(base, outer_locals, scopes, uses, by_name),
            ExprKind::CtorNamed { fields, .. } => {
                for field in fields {
                    visit_expr(&field.value, outer_locals, scopes, uses, by_name);
                }
            }
            ExprKind::Closure { params, body, .. } => {
                scopes.push(params.iter().map(|param| param.name.name.clone()).collect());
                visit_closure_body(body, outer_locals, scopes, uses, by_name);
                scopes.pop();
            }
            ExprKind::IntLit(_)
            | ExprKind::BoolLit(_)
            | ExprKind::StrLit(_)
            | ExprKind::CharLit(_)
            | ExprKind::TypeWordArg(_)
            | ExprKind::MutArg { .. }
            | ExprKind::ViewArg { .. }
            | ExprKind::GenericType { .. }
            // PLAN-964: nil is a leaf; object literals capture through
            // their values; text-display captures through its operand.
            | ExprKind::NilLit => {}
            ExprKind::ObjectLit { fields } => {
                for f in fields {
                    visit_expr(&f.value, outer_locals, scopes, uses, by_name);
                }
            }
            ExprKind::TextDisplay(inner) => {
                visit_expr(inner, outer_locals, scopes, uses, by_name)
            }
            ExprKind::Propagate { inner } => {
                visit_expr(inner, outer_locals, scopes, uses, by_name)
            }
            ExprKind::UnwrapOr { inner, fallback } => {
                visit_expr(inner, outer_locals, scopes, uses, by_name);
                visit_expr(fallback, outer_locals, scopes, uses, by_name);
            }
            ExprKind::IsExpr { scrutinee, arms } => {
                visit_expr(scrutinee, outer_locals, scopes, uses, by_name);
                for arm in arms {
                    let mut bound = BTreeSet::new();
                    if let MatchPattern::Variant { bindings, .. } = &arm.pat
                    {
                        for b in bindings {
                            bound.insert(b.name.clone());
                        }
                    }
                    scopes.push(bound);
                    match &arm.body {
                        AggArmBody::Block(b) => visit_block(b, outer_locals, scopes, uses, by_name),
                        AggArmBody::Expr(e) => visit_expr(e, outer_locals, scopes, uses, by_name),
                    }
                    scopes.pop();
                }
            }
        }
    }

    fn visit_arg(
        arg: &Arg,
        outer_locals: &BTreeSet<String>,
        scopes: &mut Vec<BTreeSet<String>>,
        uses: &mut Vec<CaptureUse>,
        by_name: &mut BTreeMap<String, usize>,
    ) {
        match arg {
            Arg::Pos(expr) | Arg::MovePos(expr) => {
                visit_expr(expr, outer_locals, scopes, uses, by_name)
            }
            Arg::Named { value, .. } => visit_expr(value, outer_locals, scopes, uses, by_name),
        }
    }

    fn visit_closure_body(
        body: &ClosureBody,
        outer_locals: &BTreeSet<String>,
        scopes: &mut Vec<BTreeSet<String>>,
        uses: &mut Vec<CaptureUse>,
        by_name: &mut BTreeMap<String, usize>,
    ) {
        match body {
            ClosureBody::Expr(expr) => visit_expr(expr, outer_locals, scopes, uses, by_name),
            ClosureBody::Block(block) => visit_block(block, outer_locals, scopes, uses, by_name),
        }
    }

    fn visit_block(
        block: &ast::Block,
        outer_locals: &BTreeSet<String>,
        scopes: &mut Vec<BTreeSet<String>>,
        uses: &mut Vec<CaptureUse>,
        by_name: &mut BTreeMap<String, usize>,
    ) {
        scopes.push(BTreeSet::new());
        for stmt in &block.stmts {
            match stmt {
                Stmt::ExprStmt { value, .. } | Stmt::Return { value, .. } => {
                    visit_expr(value, outer_locals, scopes, uses, by_name)
                }
                // PLAN-1081: a nested fn item is a separate function (Rust
                // nested-fn semantics) — its body is never walked for
                // captures of THIS scope.
                Stmt::NestedFn { .. } => {}
                // PLAN-962: an index assign reads base/index/value.
                Stmt::IndexAssign(ia) => {
                    visit_expr(&ia.index, outer_locals, scopes, uses, by_name);
                    visit_expr(&ia.value, outer_locals, scopes, uses, by_name);
                }
                // PLAN-1082: a place assign reads its index/value exprs.
                Stmt::PlaceAssign(pa) => {
                    for st in &pa.steps {
                        if let ast::PlaceStep::Index(ix) = st {
                            visit_expr(ix, outer_locals, scopes, uses, by_name);
                        }
                    }
                    visit_expr(&pa.value, outer_locals, scopes, uses, by_name);
                }
                // PLAN-962: tuple destructuring reads the value.
                Stmt::LetDestruct { value, .. } => {
                    visit_expr(value, outer_locals, scopes, uses, by_name);
                }
                Stmt::VarUninit { name, .. } => {
                    scopes.last_mut().unwrap().insert(name.name.clone());
                }
                // PLAN-962 (T-08): hold — the body's expression statements
                // capture through the aliased local (name alias).
                Stmt::Hold { bind, body, .. } => {
                    scopes.push([bind.name.clone()].into_iter().collect());
                    for st in &body.stmts {
                        if let Stmt::ExprStmt { value, .. } | Stmt::Return { value, .. } = st {
                            visit_expr(value, outer_locals, scopes, uses, by_name);
                        }
                    }
                    scopes.pop();
                }
                Stmt::Let { name, value, .. } => {
                    visit_expr(value, outer_locals, scopes, uses, by_name);
                    scopes.last_mut().unwrap().insert(name.name.clone());
                }
                Stmt::Assign { target, value, .. } => {
                    record(&target.base, true, outer_locals, scopes, uses, by_name);
                    visit_expr(value, outer_locals, scopes, uses, by_name);
                }
                Stmt::If {
                    cond, then, els, ..
                } => {
                    visit_expr(cond, outer_locals, scopes, uses, by_name);
                    visit_block(then, outer_locals, scopes, uses, by_name);
                    if let Some(els) = els {
                        visit_block(els, outer_locals, scopes, uses, by_name);
                    }
                }
                Stmt::While { cond, body, .. } => {
                    visit_expr(cond, outer_locals, scopes, uses, by_name);
                    visit_block(body, outer_locals, scopes, uses, by_name);
                }
                Stmt::Loop { body, .. } => visit_block(body, outer_locals, scopes, uses, by_name),
                Stmt::ForIn {
                    var, iter, body, ..
                } => {
                    visit_expr(iter, outer_locals, scopes, uses, by_name);
                    scopes.push(BTreeSet::from([var.name.clone()]));
                    visit_block(body, outer_locals, scopes, uses, by_name);
                    scopes.pop();
                }
                Stmt::IsMatch {
                    scrutinee, arms, ..
                } => {
                    record(scrutinee, false, outer_locals, scopes, uses, by_name);
                    for arm in arms {
                        scopes.push(
                            arm.binding
                                .as_ref()
                                .map(|binding| BTreeSet::from([binding.name.clone()]))
                                .unwrap_or_default(),
                        );
                        visit_block(&arm.body, outer_locals, scopes, uses, by_name);
                        scopes.pop();
                    }
                }
                Stmt::Break { .. } | Stmt::Continue { .. } => {}
                Stmt::Yield { value, .. } => {
                    visit_expr(value, outer_locals, scopes, uses, by_name);
                }
                // PLAN-966（T-02）：语句级 CT——两臂/体内语句参与捕获扫描
                //（折叠前它们仍是源事实；折叠后不应再见到这些变体）。
                Stmt::HashIf { then, els, .. } => {
                    visit_block(then, outer_locals, scopes, uses, by_name);
                    if let Some(e) = els {
                        visit_block(e, outer_locals, scopes, uses, by_name);
                    }
                }
                Stmt::HashFor { body, .. } => {
                    visit_block(body, outer_locals, scopes, uses, by_name);
                }
                Stmt::HashIs { arms, .. } => {
                    for a in arms {
                        visit_block(&a.body, outer_locals, scopes, uses, by_name);
                    }
                }
                Stmt::AggIsMatch {
                    scrutinee, arms, ..
                } => {
                    visit_expr(scrutinee, outer_locals, scopes, uses, by_name);
                    for arm in arms {
                        let mut bound = BTreeSet::new();
                        if let MatchPattern::Variant { bindings, .. } = &arm.pat
                        {
                            for b in bindings {
                                bound.insert(b.name.clone());
                            }
                        }
                        scopes.push(bound);
                        match &arm.body {
                            AggArmBody::Block(b) => {
                                visit_block(b, outer_locals, scopes, uses, by_name)
                            }
                            AggArmBody::Expr(e) => {
                                visit_expr(e, outer_locals, scopes, uses, by_name)
                            }
                        }
                        scopes.pop();
                    }
                }
                Stmt::Try {
                    body,
                    catch,
                    finally,
                    ..
                } => {
                    visit_block(body, outer_locals, scopes, uses, by_name);
                    if let Some(c) = catch {
                        let mut bound = BTreeSet::new();
                        if let Some(b) = &c.bind {
                            bound.insert(b.name.clone());
                        }
                        scopes.push(bound);
                        visit_block(&c.body, outer_locals, scopes, uses, by_name);
                        scopes.pop();
                    }
                    if let Some(f) = finally {
                        visit_block(f, outer_locals, scopes, uses, by_name);
                    }
                }
                // PLAN-1094: `with <expr> [as <name>] { body }` — the bind
                // is a block-scoped name for capture analysis.
                Stmt::With {
                    expr,
                    bind,
                    body,
                    ..
                } => {
                    visit_expr(expr, outer_locals, scopes, uses, by_name);
                    let mut bound = BTreeSet::new();
                    if let Some(b) = bind {
                        bound.insert(b.name.clone());
                    }
                    scopes.push(bound);
                    visit_block(body, outer_locals, scopes, uses, by_name);
                    scopes.pop();
                }
            }
        }
        scopes.pop();
    }

    visit_closure_body(body, outer_locals, &mut scopes, &mut uses, &mut by_name);
    uses
}

/// PLAN-909 shared-write cell grouping (static semantics). Binding identity
/// is the DECLARING span (a `let`/`var` initializer phrase, a param phrase,
/// a for-in/is-match binding) — never a bare name. The scan walks one
/// function body with its own scope model: every declaration inserts its
/// binding span (innermost shadows), closure PARAMETERS shadow at closure
/// entry, and closure captures deliberately PASS THROUGH to the enclosing
/// mapping (a free name in a nested closure names the same outer binding
/// the creating closure captured). For every NON-move closure, free WRITTEN
/// uses resolve against that model; a `var` binding they land on joins the
/// shared-cell set S. `let` bindings and for-in/is-match bindings shadow
/// correctly but are never eligible (writing them stays the static
/// immutable-assignment rejection). The resolver later marks the matching
/// `LocalDecl`s (matched by the identical span join) and the lowering
/// materializes each cell once, at its declaration, before any closure
/// that shares it — a reader created first still observes shared writes.
pub(crate) fn scan_shared_capture_cells(
    params: &[ast::Param],
    body: &ast::Block,
) -> BTreeSet<usize> {
    /// Binding identity: the declaration phrase's START offset (the `let`/
    /// `var` name token, a param name, a for-in/is-match binding) — unique
    /// per token, so distinct declarations never collide. The second
    /// component marks cell eligibility: only a mutable scalar `var`
    /// initializer can join the shared-cell set.
    type Binding = (usize, bool);

    let mut shared = BTreeSet::new();
    let mut scopes: Vec<BTreeMap<String, Binding>> = vec![params
        .iter()
        .map(|param| (param.name.name.clone(), (param.span.start, false)))
        .collect()];

    fn lookup(scopes: &[BTreeMap<String, Binding>], name: &str) -> Option<Binding> {
        scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(name).copied())
    }

    fn record_shared(
        params: &[ast::Param],
        body: &ClosureBody,
        scopes: &[BTreeMap<String, Binding>],
        shared: &mut BTreeSet<usize>,
    ) {
        // Reuse the per-closure free-use analysis: `outer_locals` is every
        // name visible at the closure point under this scope model.
        let visible: BTreeSet<String> = scopes
            .iter()
            .flat_map(|scope| scope.keys().cloned())
            .collect();
        for use_ in analyze_capture_uses(params, body, &visible) {
            if use_.written {
                if let Some((start, eligible)) = lookup(scopes, &use_.name) {
                    if eligible {
                        shared.insert(start);
                    }
                }
            }
        }
    }

    fn visit_expr(
        expr: &Expr,
        scopes: &mut Vec<BTreeMap<String, Binding>>,
        shared: &mut BTreeSet<usize>,
    ) {
        match &expr.kind {
            ExprKind::HashExpr { expr: inner } => visit_expr(inner, scopes, shared),
            // PLAN-968: await/go share through their operand.
            ExprKind::Await(inner) | ExprKind::Go(inner) => {
                visit_expr(inner, scopes, shared)
            }
            // PLAN-117（U05 029 真语料）：if 表达式 share cond/then/链/els。
            ExprKind::If {
                cond,
                then,
                else_chain,
                els,
                ..
            } => {
                visit_expr(cond, scopes, shared);
                visit_expr(then, scopes, shared);
                for (c, t) in else_chain {
                    visit_expr(c, scopes, shared);
                    visit_expr(t, scopes, shared);
                }
                if let Some(e) = els {
                    visit_expr(e, scopes, shared);
                }
            }
            // PLAN-962: a range captures through its bounds.
            ExprKind::Range { start, end, .. } => {
                visit_expr(start, scopes, shared);
                visit_expr(end, scopes, shared);
            }
            ExprKind::ArrayConditionalElem { cond, value } => {
                visit_expr(cond, scopes, shared);
                visit_expr(value, scopes, shared);
            }
            // PLAN-962: an array literal captures through its elements.
            ExprKind::ArrayLit(elems) => {
                for e in elems {
                    visit_expr(e, scopes, shared);
                }
            }
            // PLAN-962 (T-08): a grid captures through its cells.
            ExprKind::GridLit { rows, .. } => {
                for row in rows {
                    for e in row {
                        visit_expr(e, scopes, shared);
                    }
                }
            }
            // PLAN-962: a tuple literal captures through its elements.
            ExprKind::TupleLit(elems) => {
                for e in elems {
                    visit_expr(e, scopes, shared);
                }
            }
            ExprKind::Index { base, index } => {
                visit_expr(base, scopes, shared);
                visit_expr(index, scopes, shared);
            }
            ExprKind::PySlice { base, bounds } => {
                visit_expr(base, scopes, shared);
                for bound in bounds.iter().flatten() {
                    visit_expr(bound, scopes, shared);
                }
            }
            // PLAN-961: a typed literal captures nothing.
            ExprKind::TypedLit { .. } => {}
            ExprKind::Call { args, .. } | ExprKind::ConstCall { args, .. } => {
                for arg in args {
                    visit_arg(arg, scopes, shared);
                }
            }
            ExprKind::CallValue { callee, args } => {
                visit_expr(callee, scopes, shared);
                for arg in args {
                    visit_arg(arg, scopes, shared);
                }
            }
            ExprKind::Method { recv, args, .. } | ExprKind::MethodCall { recv, args, .. } => {
                visit_expr(recv, scopes, shared);
                for arg in args {
                    visit_arg(arg, scopes, shared);
                }
            }
            ExprKind::Binary { lhs, rhs, .. } => {
                visit_binary_operands(lhs, rhs, |operand| visit_expr(operand, scopes, shared));
            }
            ExprKind::Unary { operand, .. } => {
                visit_expr(innermost_unary_operand(operand), scopes, shared)
            }
            ExprKind::Field { base, .. } => visit_expr(base, scopes, shared),
            ExprKind::CtorNamed { fields, .. } => {
                for field in fields {
                    visit_expr(&field.value, scopes, shared);
                }
            }
            ExprKind::Closure {
                move_capture,
                params,
                body,
                ..
            } => {
                // A move closure's writes are PRIVATE (snapshot semantics),
                // never shared-cell facts (§5.1 mixed-row).
                if !move_capture {
                    record_shared(params, body, scopes, shared);
                }
                // Descend with the closure's own params shadowing; captures
                // pass through to the enclosing binding model.
                scopes.push(
                    params
                        .iter()
                        .map(|param| (param.name.name.clone(), (param.span.start, false)))
                        .collect(),
                );
                match &**body {
                    ClosureBody::Expr(expr) => visit_expr(expr, scopes, shared),
                    ClosureBody::Block(block) => visit_block(block, scopes, shared),
                }
                scopes.pop();
            }
            ExprKind::Var(_)
            | ExprKind::IntLit(_)
            | ExprKind::BoolLit(_)
            | ExprKind::StrLit(_)
            | ExprKind::CharLit(_)
            | ExprKind::TypeWordArg(_)
            | ExprKind::MutArg { .. }
            | ExprKind::ViewArg { .. }
            | ExprKind::GenericType { .. }
            // PLAN-964: nil is a leaf.
            | ExprKind::NilLit => {}
            ExprKind::TextDisplay(inner) | ExprKind::Propagate { inner } => {
                visit_expr(inner, scopes, shared)
            }
            ExprKind::UnwrapOr { inner, fallback } => {
                visit_expr(inner, scopes, shared);
                visit_expr(fallback, scopes, shared);
            }
            ExprKind::IsExpr { scrutinee, arms } => {
                visit_expr(scrutinee, scopes, shared);
                for arm in arms {
                    let mut bound = BTreeMap::new();
                    if let MatchPattern::Variant { bindings, .. } = &arm.pat
                    {
                        for b in bindings {
                            bound.insert(b.name.clone(), (b.span.start, false));
                        }
                    }
                    scopes.push(bound);
                    match &arm.body {
                        AggArmBody::Block(b) => visit_block(b, scopes, shared),
                        AggArmBody::Expr(e) => visit_expr(e, scopes, shared),
                    }
                    scopes.pop();
                }
            }
            ExprKind::ObjectLit { fields } => {
                for f in fields {
                    visit_expr(&f.value, scopes, shared);
                }
            }
        }
    }

    fn visit_arg(
        arg: &Arg,
        scopes: &mut Vec<BTreeMap<String, Binding>>,
        shared: &mut BTreeSet<usize>,
    ) {
        match arg {
            Arg::Pos(expr) | Arg::MovePos(expr) => visit_expr(expr, scopes, shared),
            Arg::Named { value, .. } => visit_expr(value, scopes, shared),
        }
    }

    fn visit_block(
        block: &ast::Block,
        scopes: &mut Vec<BTreeMap<String, Binding>>,
        shared: &mut BTreeSet<usize>,
    ) {
        scopes.push(BTreeMap::new());
        for stmt in &block.stmts {
            match stmt {
                Stmt::ExprStmt { value, .. } | Stmt::Return { value, .. } => {
                    visit_expr(value, scopes, shared)
                }
                // PLAN-1081: a nested fn item owns no shared capture cells
                // of this scope (separate function).
                Stmt::NestedFn { .. } => {}
                // PLAN-962: an index assign reads index/value.
                Stmt::IndexAssign(ia) => {
                    visit_expr(&ia.index, scopes, shared);
                    visit_expr(&ia.value, scopes, shared);
                }
                // PLAN-1082: a place assign reads its index/value exprs.
                Stmt::PlaceAssign(pa) => {
                    for st in &pa.steps {
                        if let ast::PlaceStep::Index(ix) = st {
                            visit_expr(ix, scopes, shared);
                        }
                    }
                    visit_expr(&pa.value, scopes, shared);
                }
                // PLAN-962: tuple destructuring reads the value.
                Stmt::LetDestruct { value, .. } => visit_expr(value, scopes, shared),
                Stmt::VarUninit { name, .. } => {
                    scopes
                        .last_mut()
                        .unwrap()
                        .insert(name.name.clone(), (name.span.start, false));
                }
                // PLAN-962 (T-08): hold — body expression statements only.
                Stmt::Hold { body, .. } => {
                    for st in &body.stmts {
                        if let Stmt::ExprStmt { value, .. } | Stmt::Return { value, .. } = st {
                            visit_expr(value, scopes, shared);
                        }
                    }
                }
                Stmt::Let {
                    name,
                    value,
                    mutable,
                    ..
                } => {
                    visit_expr(value, scopes, shared);
                    scopes
                        .last_mut()
                        .unwrap()
                        .insert(name.name.clone(), (name.span.start, *mutable));
                }
                Stmt::Assign { value, .. } => visit_expr(value, scopes, shared),
                Stmt::If {
                    cond, then, els, ..
                } => {
                    visit_expr(cond, scopes, shared);
                    visit_block(then, scopes, shared);
                    if let Some(els) = els {
                        visit_block(els, scopes, shared);
                    }
                }
                Stmt::While { cond, body, .. } => {
                    visit_expr(cond, scopes, shared);
                    visit_block(body, scopes, shared);
                }
                Stmt::Loop { body, .. } => visit_block(body, scopes, shared),
                Stmt::ForIn {
                    var, iter, body, ..
                } => {
                    visit_expr(iter, scopes, shared);
                    scopes.push(BTreeMap::from([(
                        var.name.clone(),
                        (var.span.start, false),
                    )]));
                    visit_block(body, scopes, shared);
                    scopes.pop();
                }
                Stmt::IsMatch { arms, .. } => {
                    for arm in arms {
                        scopes.push(
                            arm.binding
                                .as_ref()
                                .map(|binding| {
                                    BTreeMap::from([(
                                        binding.name.clone(),
                                        (binding.span.start, false),
                                    )])
                                })
                                .unwrap_or_default(),
                        );
                        visit_block(&arm.body, scopes, shared);
                        scopes.pop();
                    }
                }
                Stmt::Break { .. } | Stmt::Continue { .. } => {}
                Stmt::Yield { value, .. } => visit_expr(value, scopes, shared),
                // PLAN-966（T-02）：语句级 CT——捕获分析看进两臂/体内。
                Stmt::HashIf { then, els, .. } => {
                    visit_block(then, scopes, shared);
                    if let Some(e) = els {
                        visit_block(e, scopes, shared);
                    }
                }
                Stmt::HashFor { body, .. } => visit_block(body, scopes, shared),
                Stmt::HashIs { arms, .. } => {
                    for a in arms {
                        visit_block(&a.body, scopes, shared);
                    }
                }
                Stmt::AggIsMatch {
                    scrutinee, arms, ..
                } => {
                    visit_expr(scrutinee, scopes, shared);
                    for arm in arms {
                        let mut bound = BTreeMap::new();
                        if let MatchPattern::Variant { bindings, .. } = &arm.pat
                        {
                            for b in bindings {
                                bound.insert(b.name.clone(), (b.span.start, false));
                            }
                        }
                        scopes.push(bound);
                        match &arm.body {
                            AggArmBody::Block(b) => visit_block(b, scopes, shared),
                            AggArmBody::Expr(e) => visit_expr(e, scopes, shared),
                        }
                        scopes.pop();
                    }
                }
                Stmt::Try {
                    body,
                    catch,
                    finally,
                    ..
                } => {
                    visit_block(body, scopes, shared);
                    if let Some(c) = catch {
                        let mut bound = BTreeMap::new();
                        if let Some(b) = &c.bind {
                            bound.insert(b.name.clone(), (b.span.start, false));
                        }
                        scopes.push(bound);
                        visit_block(&c.body, scopes, shared);
                        scopes.pop();
                    }
                    if let Some(f) = finally {
                        visit_block(f, scopes, shared);
                    }
                }
                // PLAN-1094: the with bind is a block-scoped name.
                Stmt::With {
                    expr,
                    bind,
                    body,
                    ..
                } => {
                    visit_expr(expr, scopes, shared);
                    let mut bound = BTreeMap::new();
                    if let Some(b) = bind {
                        bound.insert(b.name.clone(), (b.span.start, false));
                    }
                    scopes.push(bound);
                    visit_block(body, scopes, shared);
                    scopes.pop();
                }
            }
        }
        scopes.pop();
    }

    visit_block(body, &mut scopes, &mut shared);
    shared
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source::{parse_program_with, SourceProfile};

    fn closure_from(source: &str) -> (Vec<ast::Param>, Box<ClosureBody>) {
        let program = parse_program_with(source, SourceProfile::Closures).unwrap();
        let ast::Item::Fn(main) = &program.items[0] else {
            panic!("expected a function");
        };
        let Stmt::Let { value, .. } = &main.body.stmts[2] else {
            panic!("expected a closure binding");
        };
        let ExprKind::Closure { params, body, .. } = &value.kind else {
            panic!("expected a closure expression");
        };
        (params.clone(), body.clone())
    }

    #[test]
    fn captures_follow_first_source_use_and_exclude_parameters_and_locals() {
        let source = "fn main() int { let a = 1; let b = 2; let f = (n int) => { let inner = n + b; return a + inner }; return 0 }";
        let (params, body) = closure_from(source);
        let captures = analyze_capture_uses(
            &params,
            &body,
            &BTreeSet::from(["a".to_string(), "b".to_string()]),
        );
        assert_eq!(
            captures
                .iter()
                .map(|capture| capture.name.as_str())
                .collect::<Vec<_>>(),
            ["b", "a"]
        );
        assert!(captures.iter().all(|capture| !capture.written));
    }

    #[test]
    fn writes_to_outer_locals_are_reported_as_writes() {
        let source = "fn main() int { let a = 1; let b = 2; let f = (n int) => { a = n; return b }; return 0 }";
        let (params, body) = closure_from(source);
        let captures = analyze_capture_uses(
            &params,
            &body,
            &BTreeSet::from(["a".to_string(), "b".to_string()]),
        );
        assert_eq!(captures[0].name, "a");
        assert!(captures[0].written);
        assert_eq!(captures[1].name, "b");
        assert!(!captures[1].written);
    }
}
