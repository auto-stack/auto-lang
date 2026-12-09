//! Escape analysis engine — Plan 310 Phase 1.
//!
//! Walks a function body to decide, for each local binding, whether it can be
//! represented as a Rust borrow (Tier 1: `&`/`&mut`) or must fall back to a
//! clone (Tier 2) or smart pointer (Tier 3+). See `escape_map.rs` for the tier
//! model and `docs/plans/310-auto-ownership-escape-analysis.md` §4 for the
//! algorithm.
//!
//! ## Conservative invariant (the one rule that matters)
//!
//! The analyzer is a **conservative superset** of rustc's borrow checker:
//! a binding marked `BorrowView`/`BorrowMut` MUST be sound as a Rust reference.
//! If we cannot *prove* soundness, we escalate. False positives (a borrowable
//! value that we conservatively wrap in `Rc`) are acceptable; false negatives
//! (emit `&` that rustc rejects) are bugs.
//!
//! ## Phase 1 scope
//!
//! Only synchronous, single-function escape is analyzed. Cross-function alias,
//! dynamic dispatch (spec/tag method bodies), recursive cycles, and async
//! captures are all treated as "escape" (escalate). See §4.4.

use auto_lang_core::ast::{Arg, Body, Expr, Fn, For, If, Iter, Name, Stmt};
use crate::rust_backend::escape::escape_map::{BindingId, EscapeMap, OwnershipTier};

/// The analyzer. Stateless across functions — create one per function (or per
/// `analyze_body` call) so scope depths start fresh.
pub struct EscapeAnalyzer<'p> {
    map: EscapeMap,
    /// Lexical scope stack. `scope_stack.len() - 1` is the current depth.
    /// Each entry is the set of binding names introduced at that depth, so we
    /// can record a fresh `BindingId` for shadowing.
    scope_stack: Vec<Vec<Name>>,
    /// Plan 310 Phase 2: buffered borrow-use sites collected during the single
    /// traversal. After `visit_body` finishes, [`apply_lowering`] walks this
    /// list and lowers any `Owned` binding to `BorrowView`/`BorrowMut` (the
    /// borrow opportunity detected at a View/Mut use site). Each entry is
    /// (binding id, intended tier) — the id is resolved at collection time so
    /// the depth is captured correctly.
    borrow_uses: Vec<(BindingId, OwnershipTier)>,
    /// PLAN-917: optional `(obj, field) -> bool` predicate deciding whether
    /// `obj.field` is a Copy projection. When it returns true, a field READ of
    /// that projection in a `return` expression does NOT escalate the binding
    /// (reading a Copy field never moves or aliases the binding, so borrowing
    /// it elsewhere — e.g. an earlier `x.mut` — stays sound). `None` keeps the
    /// historical conservative escalation for every projection.
    copy_field_pred: Option<&'p dyn std::ops::Fn(&str, &str) -> bool>,
}

impl<'p> EscapeAnalyzer<'p> {
    pub fn new() -> Self {
        Self {
            map: EscapeMap::new(),
            // depth 0 = function body; pushed by analyze_fn / analyze_body.
            scope_stack: vec![Vec::new()],
            borrow_uses: Vec::new(),
            copy_field_pred: None,
        }
    }

    /// Analyze a top-level function's body and return the escape decisions.
    pub fn analyze_fn(func: &Fn) -> EscapeMap {
        Self::analyze_fn_with(func, None)
    }

    /// PLAN-917: `analyze_fn` with a Copy-projection predicate (see the field
    /// doc). Pass `None` for the pre-917 conservative behavior.
    pub fn analyze_fn_with(
        func: &Fn,
        copy_field_pred: Option<&'p dyn std::ops::Fn(&str, &str) -> bool>,
    ) -> EscapeMap {
        let mut analyzer = Self::new();
        analyzer.copy_field_pred = copy_field_pred;
        analyzer.visit_body(&func.body, 0);
        analyzer.apply_lowering();
        analyzer.detect_closure_write_captures(&func.body);
        // PLAN-667 (F-04): 折叠到名称合并的根身份——生成侧（rust.rs）恒以
        // depth 0 查询（current_scope_depth 从不递增），嵌套/兄弟作用域的
        // 逃逸必须按名称保守合并到根，否则生成侧漏报逃逸。
        analyzer.map.fold_to_root();
        analyzer.map
    }

    /// Analyze a bare body (e.g. for testing). Treats it as depth 0.
    pub fn analyze_body(body: &Body) -> EscapeMap {
        let mut analyzer = Self::new();
        analyzer.visit_body(body, 0);
        analyzer.apply_lowering();
        analyzer.map.fold_to_root();
        analyzer.map
    }

    /// Plan 310 Phase 2: post-pass that lowers `Owned` bindings to borrows
    /// where a View/Mut use site was recorded. This runs AFTER the single
    /// traversal completes, so the escape set is final: a binding still at
    /// `Owned` (ordinal 0) is provably non-escaping, and borrowing it is
    /// rustc-safe. Bindings already escalated to `Clone`/`RcRefCell` are left
    /// untouched — `record` rejects the ordinal-lowering (escape wins).
    fn apply_lowering(&mut self) {
        // Drain so we don't hold a borrow of self.borrow_uses while mutating map.
        let uses = std::mem::take(&mut self.borrow_uses);
        for (id, intended_tier) in uses {
            // Only BorrowView/BorrowMut are valid lowering targets.
            if !intended_tier.is_borrow() {
                continue;
            }
            // Check current tier. Lowering is sound only if the binding is at
            // Owned (never escaped). Escalated bindings keep their tier.
            let current = self.map.lookup(id.scope_depth, &id.name);
            match current {
                Some(OwnershipTier::Owned) => {
                    self.map
                        .record(id, intended_tier, "lowered: borrow use, non-escaping");
                }
                _ => {
                    // Already escalated (Clone/RcRefCell) or untracked — leave as is.
                }
            }
        }
    }

    /// Plan 419 §4.5: 闭包写捕获后置检测 —— 闭包体内被赋值(Bina Op::Asn
    /// 的 Ident LHS)的外层绑定标记为写捕获(RcRefCell + write_captures),
    /// a2r 侧自动升级 Rc<RefCell<T>>。
    fn detect_closure_write_captures(&mut self, body: &Body) {
        let mut writers: Vec<auto_lang_core::ast::Name> = Vec::new();
        scan_closures_in_body(body, &mut writers);
        let names: Vec<_> = writers.into_iter().collect();
        for name in names {
            // 在已记录的绑定里找(任一深度);函数参数等未跟踪绑定跳过。
            if let Some(id) = self.find_binding_id(&name) {
                self.map.record_write_capture(id);
            }
        }
    }

    fn find_binding_id(&self, name: &Name) -> Option<BindingId> {
        for depth in (0..self.scope_stack.len()).rev() {
            for n in &self.scope_stack[depth] {
                if *n == *name {
                    return Some(BindingId {
                        scope_depth: depth,
                        name: name.clone(),
                    });
                }
            }
        }
        None
    }

    // ---------------------------------------------------------------------
    // Scope management
    // ---------------------------------------------------------------------

    fn current_depth(&self) -> usize {
        self.scope_stack.len() - 1
    }

    fn push_scope(&mut self) {
        self.scope_stack.push(Vec::new());
    }

    fn pop_scope(&mut self) {
        self.scope_stack.pop();
    }

    /// Register a new binding at the current scope depth and return its id.
    fn introduce(&mut self, name: Name) -> BindingId {
        let depth = self.current_depth();
        self.scope_stack.last_mut().unwrap().push(name.clone());
        BindingId {
            scope_depth: depth,
            name,
        }
    }

    /// Record the analyzer's decision for a binding.
    fn decide(&mut self, id: BindingId, tier: OwnershipTier, reason: impl Into<String>) {
        self.map.record(id, tier, reason);
    }

    // ---------------------------------------------------------------------
    // Body / statement traversal
    // ---------------------------------------------------------------------

    fn visit_body(&mut self, body: &Body, _fn_depth: usize) {
        for stmt in &body.stmts {
            self.visit_stmt(stmt);
        }
    }

    fn visit_stmt(&mut self, stmt: &Stmt) {
        match stmt {
            Stmt::Store(store) => {
                // First analyze the initializer expression for escapes it may
                // cause in *other* bindings (e.g. `let y = f(x.view)` — x is
                // borrowed here). Then decide this binding's own tier.
                let escapes = self.collect_escapes(&store.expr);
                for (name, reason) in escapes {
                    self.escalate_visible(&name, reason);
                }
                // Phase 2: also collect View/Mut borrow uses in the initializer.
                self.collect_borrow_uses(&store.expr);
                // Phase 3: detect Send boundaries (Go/tokio::spawn captures).
                self.collect_send_escapes(&store.expr);

                let id = self.introduce(store.name.clone());
                let tier = self.initial_tier(&store.expr, &store.name);
                let reason = if tier.is_borrow() {
                    "local, non-escaping".to_string()
                } else {
                    "initializer escapes".to_string()
                };
                self.decide(id, tier, reason);
            }

            Stmt::Expr(expr) => {
                let escapes = self.collect_escapes(expr);
                for (name, reason) in escapes {
                    self.escalate_visible(&name, reason);
                }
                // Phase 2: collect borrow uses in expression statements too.
                self.collect_borrow_uses(expr);
                // Phase 3: detect Send boundaries.
                self.collect_send_escapes(expr);
            }

            Stmt::Return(expr) => {
                // Returning a reference would require a lifetime parameter on
                // the function signature — which Auto does not emit. So any
                // visible binding referenced in a return expression escapes.
                let mut names = Vec::new();
                // PLAN-917: use the Copy-projection-aware gather — a read of a
                // provably-Copy `obj.field` in the return expression does not
                // move/alias `obj` and must not escalate it (corpus R07:
                // `return now + x.value` with an earlier `bump(x.mut, 1)`).
                self.gather_return_refs(expr, &mut names);
                // PLAN-667 (F-03): a closure returned from the function takes
                // its captures with it — descend via find_escapes too.
                let mut esc = Vec::new();
                self.find_escapes(expr, &mut esc);
                for name in names {
                    self.escalate_visible(&name, "returned from function");
                }
                for (name, reason) in esc {
                    self.escalate_visible(&name, reason);
                }
                // Phase 2: a View/Mut in a return expression still records a
                // borrow use, but the same binding is also escalated above, so
                // the lowering pass will skip it (escape wins). Collect anyway
                // for completeness.
                self.collect_borrow_uses(expr);
                // Phase 3: detect Send boundaries in return expressions.
                self.collect_send_escapes(expr);
            }

            Stmt::If(if_stmt) => self.visit_if(if_stmt),

            Stmt::For(for_stmt) => self.visit_for(for_stmt),

            Stmt::Block(body) => {
                self.push_scope();
                for s in &body.stmts {
                    self.visit_stmt(s);
                }
                self.pop_scope();
            }

            // Statements that don't introduce bindings or affect escape.
            Stmt::Break | Stmt::Continue | Stmt::EmptyLine(_) | Stmt::Comment(_) => {}

            Stmt::Try(t) => {
                // PLAN-667 (F-04): try/catch previously fell into the silent
                // `_` arm — captures inside try bodies escaped analysis.
                self.visit_body(&t.body, 0);
                if let Some(p) = &t.catch_param {
                    self.push_scope();
                    self.introduce(p.clone().into());
                    self.visit_body(&t.catch_body, 0);
                    self.pop_scope();
                } else {
                    self.visit_body(&t.catch_body, 0);
                }
                if let Some(f) = &t.finally_body {
                    self.visit_body(f, 0);
                }
            }

            Stmt::Reply(expr) => {
                // PLAN-667 (F-04): reply 与 return 同族——回复值引用的可见
                // 绑定逃逸；闭包/嵌套形式同样经 find_escapes 覆盖。
                let mut names = Vec::new();
                self.gather_var_refs(expr, &mut names);
                let mut esc = Vec::new();
                self.find_escapes(expr, &mut esc);
                for name in names {
                    self.escalate_visible(&name, "replied from function");
                }
                for (name, reason) in esc {
                    self.escalate_visible(&name, reason);
                }
                self.collect_borrow_uses(expr);
                self.collect_send_escapes(expr);
            }

            // PLAN-667 (F-04): 未覆盖语句形式 fail-closed——全部可见绑定
            // 升级（不允许"未调查即安全"）。旧实现静默忽略，漏报的逃逸
            // 会让 BorrowView 层发射不健全的 `&`。
            _ => {
                let visible: Vec<Name> = self.scope_stack.iter().flatten().cloned().collect();
                for name in visible {
                    self.escalate_visible(
                        &name,
                        "unhandled statement form (fail-closed escalation)",
                    );
                }
            }
        }
    }

    fn visit_if(&mut self, if_stmt: &If) {
        // Condition is evaluated in the current scope.
        let escapes = self.collect_escapes_collecting(
            &if_stmt.branches.iter().map(|b| &b.cond).collect::<Vec<_>>(),
        );
        for (name, reason) in escapes {
            self.escalate_visible(&name, reason);
        }
        // Each branch opens its own scope.
        for branch in &if_stmt.branches {
            self.push_scope();
            for s in &branch.body.stmts {
                self.visit_stmt(s);
            }
            self.pop_scope();
        }
        if let Some(else_body) = &if_stmt.else_ {
            self.push_scope();
            for s in &else_body.stmts {
                self.visit_stmt(s);
            }
            self.pop_scope();
        }
    }

    fn visit_for(&mut self, for_stmt: &For) {
        // The range expression is evaluated in the current scope.
        let escapes = self.collect_escapes(&for_stmt.range);
        for (name, reason) in escapes {
            self.escalate_visible(&name, reason);
        }
        // The loop body is a nested scope; loop variables live there.
        self.push_scope();
        match &for_stmt.iter {
            Iter::Indexed(idx, iter_name) => {
                self.introduce(idx.clone());
                self.introduce(iter_name.clone());
            }
            Iter::Named(iter_name) => {
                self.introduce(iter_name.clone());
            }
            Iter::Destructured(k, v) => {
                self.introduce(k.clone());
                self.introduce(v.clone());
            }
            Iter::Call(_) | Iter::Ever | Iter::Cond => {}
        }
        for s in &for_stmt.body.stmts {
            self.visit_stmt(s);
        }
        self.pop_scope();
    }

    // ---------------------------------------------------------------------
    // Escape detection in expressions
    // ---------------------------------------------------------------------

    /// Collect (binding-name, reason) pairs for visible bindings that escape
    /// through `expr`. Each escape triggers an escalation of that binding.
    fn collect_escapes(&mut self, expr: &Expr) -> Vec<(Name, String)> {
        let mut out = Vec::new();
        self.find_escapes(expr, &mut out);
        out
    }

    /// Variant taking a list of expressions (for if-conditions).
    fn collect_escapes_collecting<'a>(&mut self, exprs: &[&'a Expr]) -> Vec<(Name, String)> {
        let mut out = Vec::new();
        for e in exprs {
            self.find_escapes(e, &mut out);
        }
        out
    }

    /// Plan 310 Phase 2: scan `expr` for `Expr::View`/`Expr::Mut` use sites
    /// and buffer each resolved borrow use into [`Self::borrow_uses`] for the
    /// post-traversal lowering pass. The resolution captures the current scope
    /// depth (via [`scope_depth_of`]) so the later lowering can target the
    /// right binding even in nested scopes.
    fn collect_borrow_uses(&mut self, expr: &Expr) {
        self.find_borrow_uses(expr);
    }

    /// Plan 310 Phase 3: scan `expr` for Send-boundary sites (`Expr::Go`) and
    /// directly escalate captured bindings to `ArcMutex` tier. Unlike
    /// `collect_escapes` (which buffers to a Vec for later default-Clone
    /// escalation), this escalates immediately to the specific tier because Go
    /// captures need ArcMutex (not Clone). Called alongside collect_escapes in
    /// visit_stmt.
    fn collect_send_escapes(&mut self, expr: &Expr) {
        self.find_send_boundaries(expr);
    }

    /// Recursive helper for [`collect_send_escapes`]. Detects `Expr::Go` (= the
    /// tokio::spawn Send boundary) and escalates captured visible bindings to
    /// ArcMutex. Recurses into compound expressions to find nested Go calls.
    fn find_send_boundaries(&mut self, expr: &Expr) {
        match expr {
            Expr::Go { expr: inner } => {
                // tokio::spawn requires the future (and its captures) to be Send.
                // Any visible local captured here must be Arc<Mutex<T>>, not
                // Rc<RefCell<T>> (which is !Send). Escalate to ArcMutex tier.
                let mut captured = Vec::new();
                self.gather_var_refs(inner, &mut captured);
                for name in captured {
                    self.escalate_to(
                        &name,
                        OwnershipTier::ArcMutex,
                        "captured across Send boundary (.go/tokio::spawn)",
                    );
                }
                // Also recurse into inner for nested Go or escape patterns.
                self.find_send_boundaries(inner);
            }
            // Recurse into compound expressions.
            Expr::Call(call) => {
                self.find_send_boundaries(&call.name);
                for arg in &call.args.args {
                    if let Arg::Pos(e) = arg {
                        self.find_send_boundaries(e);
                    }
                }
            }
            Expr::Unary(_, e) => self.find_send_boundaries(e),
            Expr::Bina(l, _, r) => {
                self.find_send_boundaries(l);
                self.find_send_boundaries(r);
            }
            Expr::Dot(obj, _) => self.find_send_boundaries(obj),
            Expr::Index(base, idx) => {
                self.find_send_boundaries(base);
                self.find_send_boundaries(idx);
            }
            Expr::Array(elems) => {
                for e in elems {
                    self.find_send_boundaries(e);
                }
            }
            _ => {}
        }
    }

    /// Recursive helper for [`collect_borrow_uses`]. Records a borrow use only
    /// when the View/Mut operand is a visible binding (`Expr::Ident`/`Expr::Ref`).
    /// Other forms (e.g. `f().view`) have no binding to lower and are skipped.
    fn find_borrow_uses(&mut self, expr: &Expr) {
        match expr {
            Expr::View(inner) => {
                if let Some(id) = self.resolve_binding(inner) {
                    self.borrow_uses.push((id, OwnershipTier::BorrowView));
                }
                // Still recurse into inner for nested View/Mut (rare but possible).
                self.find_borrow_uses(inner);
            }
            Expr::Mut(inner) => {
                if let Some(id) = self.resolve_binding(inner) {
                    self.borrow_uses.push((id, OwnershipTier::BorrowMut));
                }
                self.find_borrow_uses(inner);
            }
            // Do NOT descend into closures: their captures are accounted for by
            // the escape pass (escalate), and their internal View/Mut uses refer
            // to the closure's own params, not this function's bindings.
            Expr::Closure(_) | Expr::Lambda(_) => {}

            // Recurse into compound expressions to find nested borrow uses.
            Expr::Call(call) => {
                self.find_borrow_uses(&call.name);
                for arg in &call.args.args {
                    if let Arg::Pos(e) = arg {
                        self.find_borrow_uses(e);
                    }
                }
            }
            Expr::Unary(_, e) => self.find_borrow_uses(e),
            Expr::Bina(l, _, r) => {
                self.find_borrow_uses(l);
                self.find_borrow_uses(r);
            }
            Expr::Dot(obj, _) => self.find_borrow_uses(obj),
            Expr::Index(base, idx) => {
                self.find_borrow_uses(base);
                self.find_borrow_uses(idx);
            }
            Expr::Array(elems) => {
                for e in elems {
                    self.find_borrow_uses(e);
                }
            }
            Expr::Object(pairs) => {
                for p in pairs {
                    self.find_borrow_uses(&p.value);
                }
            }
            Expr::Range(r) => {
                self.find_borrow_uses(&r.start);
                self.find_borrow_uses(&r.end);
            }
            _ => {}
        }
    }

    /// Resolve `expr` to a `BindingId` if it's a direct variable reference to a
    /// visible binding. Returns None for non-ident expressions or bindings not
    /// in any open scope (e.g. function params, which aren't tracked here).
    fn resolve_binding(&self, expr: &Expr) -> Option<BindingId> {
        let name = match expr {
            Expr::Ident(name) | Expr::Ref(name) => name,
            _ => return None,
        };
        let depth = self.scope_depth_of(name)?;
        Some(BindingId {
            scope_depth: depth,
            name: name.clone(),
        })
    }

    /// Recursively scan an expression for escape patterns and push (name,
    /// reason) for each visible binding that escapes.
    ///
    /// Escape patterns detected (§4.2):
    ///   - Stored into a struct field: `Type { f: x }` / `Pair(name, expr)` —
    ///     but Auto object literals rarely reference locals this way in the
    ///     a2r test corpus; we handle the common cases below.
    ///   - Captured by a closure/lambda.
    ///   - Passed to an external (`use.rust`) function call by reference.
    ///   - Crosses an `await` point (Phase 3; flagged conservatively here).
    fn find_escapes(&mut self, expr: &Expr, out: &mut Vec<(Name, String)>) {
        match expr {
            // Closure/lambda capture: any referenced local escapes into the
            // closure environment. This is the single most important case for
            // a2r (closures are common in the cookbook).
            //
            // PLAN-667 (F-03): the old arm routed through `gather_var_refs`,
            // which never descends into closures — the "single most important
            // case" collected an empty set and every capture escaped the
            // analysis. Descend properly, respecting closure-local shadowing
            // (params + lets in source order).
            Expr::Closure(c) => {
                let visible: Vec<Name> = self.scope_stack.iter().flatten().cloned().collect();
                let mut shadowed: std::collections::HashSet<Name> =
                    c.params.iter().map(|p| p.name.clone()).collect();
                let mut captured = Vec::new();
                collect_free_vars_in_expr(&c.body, &mut shadowed, &visible, &mut captured);
                for name in captured {
                    out.push((name, "captured by closure".to_string()));
                }
            }
            Expr::Lambda(f) => {
                let visible: Vec<Name> = self.scope_stack.iter().flatten().cloned().collect();
                let mut shadowed: std::collections::HashSet<Name> =
                    f.params.iter().map(|p| p.name.clone()).collect();
                let mut captured = Vec::new();
                collect_free_vars_in_body(&f.body, &mut shadowed, &visible, &mut captured);
                for name in captured {
                    out.push((name, "captured by lambda".to_string()));
                }
            }

            Expr::AsyncBlock { .. } => {
                // Phase 3 territory: async blocks default to move capture in
                // our model, so referenced locals are conservatively treated
                // as escaping (they may need to outlive the async frame).
                let mut captured = Vec::new();
                self.gather_var_refs(expr, &mut captured);
                for name in captured {
                    out.push((name, "captured by async block".to_string()));
                }
            }

            Expr::Await { expr: inner, .. } => {
                // A value living across an await point cannot be a stack borrow.
                let mut captured = Vec::new();
                self.gather_var_refs(inner, &mut captured);
                for name in captured {
                    out.push((name, "used across await point".to_string()));
                }
            }

            Expr::Call(call) => {
                // Plan 310 Phase 2 (revised): do NOT treat bare variable call
                // arguments as escapes. The original conservative rule ("any
                // local passed to a call escapes") killed nearly every borrow
                // opportunity because variables are routinely passed to
                // functions like print(), len(), etc. that do not store the
                // reference.
                //
                // Per design doc §4.2, only *external* (`use.rust`) calls and
                // the specific escape patterns (closure capture, return, await,
                // struct-field storage) trigger escalation. Ordinary Auto
                // function calls are pass-by-value (owned) and do not escape.
                //
                // We still recurse into compound argument expressions so that,
                // e.g., a closure passed as an argument is detected.
                for arg in &call.args.args {
                    if let Arg::Pos(inner) = arg {
                        self.find_escapes(inner, out);
                    }
                }
                // Also analyze the callee itself (e.g. method receiver).
                self.find_escapes(&call.name, out);
            }

            // Recurse into compound expressions.
            Expr::Unary(_, e) => self.find_escapes(e, out),
            Expr::Bina(l, _, r) => {
                self.find_escapes(l, out);
                self.find_escapes(r, out);
            }
            Expr::Dot(obj, _) => self.find_escapes(obj, out),
            Expr::Index(base, idx) => {
                self.find_escapes(base, out);
                self.find_escapes(idx, out);
            }
            Expr::Array(elems) => {
                for e in elems {
                    self.find_escapes(e, out);
                }
            }
            Expr::Object(pairs) => {
                for p in pairs {
                    self.find_escapes(&p.value, out);
                }
            }
            Expr::Pair(p) => self.find_escapes(&p.value, out),
            Expr::Range(r) => {
                self.find_escapes(&r.start, out);
                self.find_escapes(&r.end, out);
            }
            Expr::If(expr_if) => {
                // Analyze if-as-expression branches for escapes too.
                for b in &expr_if.branches {
                    self.find_escapes(&b.cond, out);
                    for s in &b.body.stmts {
                        if let Stmt::Expr(e) = s {
                            self.find_escapes(e, out);
                        }
                    }
                }
                if let Some(else_body) = &expr_if.else_ {
                    for s in &else_body.stmts {
                        if let Stmt::Expr(e) = s {
                            self.find_escapes(e, out);
                        }
                    }
                }
            }

            // PLAN-667 (F-04): compound forms previously swallowed by `_`.
            Expr::FStr(f) => {
                for part in &f.parts {
                    self.find_escapes(part, out);
                }
            }
            Expr::Tuple(elems) => {
                for e in elems {
                    self.find_escapes(e, out);
                }
            }
            Expr::TupleDestruct { names, expr } => {
                self.find_escapes(expr, out);
                let _ = names;
            }
            Expr::NullCoalesce(l, r) => {
                self.find_escapes(l, out);
                self.find_escapes(r, out);
            }
            Expr::ErrorPropagate(e)
            | Expr::Some(e)
            | Expr::Ok(e)
            | Expr::Err(e)
            | Expr::BoxExpr(e)
            | Expr::ArcExpr(e)
            | Expr::Yield(e) => {
                self.find_escapes(e, out);
            }
            Expr::Cast { expr, .. } | Expr::To { expr, .. } => {
                self.find_escapes(expr, out);
            }
            Expr::View(e) | Expr::Mut(e) | Expr::Move(e) | Expr::Take(e) => {
                self.find_escapes(e, out);
            }
            Expr::Block(body) => {
                for s in &body.stmts {
                    if let Stmt::Expr(e) = s {
                        self.find_escapes(e, out);
                    }
                }
            }

            // Literals / simple forms with no sub-expressions.
            Expr::Int(_)
            | Expr::Uint(_)
            | Expr::Byte(_)
            | Expr::Float(_, _)
            | Expr::Double(_, _)
            | Expr::Bool(_)
            | Expr::Char(_)
            | Expr::Str(_)
            | Expr::CStr(_)
            | Expr::Ident(_)
            | Expr::GenName(_)
            | Expr::Ref(_)
            | Expr::Nil
            | Expr::Null
            | Expr::None => {}

            // PLAN-667 (F-04): unhandled compound forms are fail-closed —
            // every visible binding escalates. An untraversed form can hide
            // an escape; marking it "proven safe" is the unsound direction.
            _ => {
                let visible: Vec<Name> = self.scope_stack.iter().flatten().cloned().collect();
                for name in visible {
                    out.push((
                        name,
                        "unhandled expression form (fail-closed escalation)".to_string(),
                    ));
                }
            }
        }
    }

    /// Gather all variable references (`Expr::Ident` / `Expr::Ref`) reachable
    /// from `expr`. Used for closure/async capture and return-value tracking.
    /// Does NOT descend into nested closures (their captures belong to them).
    /// PLAN-917: `gather_var_refs` variant for `Stmt::Return`. Identical
    /// escalation behavior EXCEPT that `obj.field` — where `obj` is a visible
    /// binding and the [`Self::copy_field_pred`] predicate proves the
    /// projection Copy — is a pure read: it never moves `obj` nor hands out a
    /// reference to it, so escalating it would be a false positive that kills
    /// legitimate earlier/later `x.mut` borrows (corpus R07). Without a
    /// predicate, or for a non-Copy projection, the historical conservative
    /// escalation is kept (`return x.y` may move a non-Copy field out of `x`,
    /// which can conflict with an outstanding borrow — keep the Clone tier so
    /// the borrow site falls back to a warned clone instead of rustc E0503).
    /// This mirrors gather_var_refs' recursion exactly (including the
    /// fail-closed catch-all); only two arms differ:
    ///  - `obj.field` with a provably-Copy projection (see above) is skipped;
    ///  - a `.view`/`.mut` **nested inside** the return expression (e.g. an
    ///    argument of a call returned directly, `return wrap(bump(x.mut, 1))`)
    ///    hands the borrow only within the expression — Rust elided lifetimes
    ///    cannot retain it — so a bare visible binding operand is NOT
    ///    escalated. At the return ROOT the historical escalation is kept
    ///    (`return x.mut` would escape the borrow).
    fn gather_return_refs(&self, expr: &Expr, out: &mut Vec<Name>) {
        self.gather_return_refs_inner(expr, true, out)
    }

    fn gather_return_refs_inner(&self, expr: &Expr, root: bool, out: &mut Vec<Name>) {
        match expr {
            Expr::Dot(obj, field) => match obj.as_ref() {
                Expr::Ident(name) | Expr::Ref(name) if self.is_visible(name) => {
                    let is_copy_projection = self
                        .copy_field_pred
                        .map(|p| p(name.as_str(), field.as_str()))
                        .unwrap_or(false);
                    if !is_copy_projection {
                        out.push(name.clone());
                    }
                }
                _ => self.gather_return_refs_inner(obj, false, out),
            },
            Expr::View(e) | Expr::Mut(e) | Expr::Move(e) | Expr::Take(e) => {
                let bare_visible_binding = matches!(
                    e.as_ref(),
                    Expr::Ident(name) | Expr::Ref(name) if self.is_visible(name)
                );
                if root || !bare_visible_binding {
                    // Historical behavior: the borrow/move operand is gathered
                    // (and thus escalated).
                    self.gather_var_refs(expr, out);
                }
                // else: pure borrow operand nested in the return expression —
                // non-escaping (see gather_return_refs doc).
            }
            // Compound forms: recurse with the same refined gather so nested
            // projections get the same treatment.
            Expr::Call(call) => {
                self.gather_return_refs_inner(&call.name, false, out);
                for arg in &call.args.args {
                    if let Arg::Pos(e) = arg {
                        self.gather_return_refs_inner(e, false, out);
                    }
                }
            }
            Expr::Unary(_, e) => self.gather_return_refs_inner(e, false, out),
            Expr::Bina(l, _, r) => {
                self.gather_return_refs_inner(l, false, out);
                self.gather_return_refs_inner(r, false, out);
            }
            Expr::Index(base, idx) => {
                self.gather_return_refs_inner(base, false, out);
                self.gather_return_refs_inner(idx, false, out);
            }
            Expr::Array(elems) => {
                for e in elems {
                    self.gather_return_refs_inner(e, false, out);
                }
            }
            Expr::Object(pairs) => {
                for p in pairs {
                    self.gather_return_refs_inner(&p.value, false, out);
                }
            }
            Expr::AsyncBlock { body, .. } => {
                for s in &body.stmts {
                    if let Stmt::Expr(e) = s {
                        self.gather_return_refs_inner(e, false, out);
                    }
                }
            }
            Expr::FStr(f) => {
                for part in &f.parts {
                    self.gather_return_refs_inner(part, false, out);
                }
            }
            Expr::Tuple(elems) => {
                for e in elems {
                    self.gather_return_refs_inner(e, false, out);
                }
            }
            Expr::TupleDestruct { expr, .. } => self.gather_return_refs_inner(expr, false, out),
            Expr::NullCoalesce(l, r) => {
                self.gather_return_refs_inner(l, false, out);
                self.gather_return_refs_inner(r, false, out);
            }
            Expr::ErrorPropagate(e)
            | Expr::Some(e)
            | Expr::Ok(e)
            | Expr::Err(e)
            | Expr::BoxExpr(e)
            | Expr::ArcExpr(e)
            | Expr::Yield(e) => {
                self.gather_return_refs_inner(e, false, out);
            }
            Expr::Cast { expr, .. } | Expr::To { expr, .. } => {
                self.gather_return_refs_inner(expr, false, out);
            }
            Expr::Block(body) => {
                for s in &body.stmts {
                    if let Stmt::Expr(e) = s {
                        self.gather_return_refs_inner(e, false, out);
                    }
                }
            }
            // Leaves and the fail-closed catch-all keep the historical gather
            // (identical behavior: leaves no-op, unknown forms surface all
            // visible bindings).
            _ => self.gather_var_refs(expr, out),
        }
    }

    fn gather_var_refs(&self, expr: &Expr, out: &mut Vec<Name>) {
        match expr {
            Expr::Ident(name) | Expr::Ref(name) => {
                if self.is_visible(name) {
                    out.push(name.clone());
                }
            }
            Expr::Closure(_) | Expr::Lambda(_) => {
                // Don't descend into nested closures; their captures are theirs.
            }
            Expr::Call(call) => {
                self.gather_var_refs(&call.name, out);
                for arg in &call.args.args {
                    if let Arg::Pos(e) = arg {
                        self.gather_var_refs(e, out);
                    }
                }
            }
            Expr::Unary(_, e) => self.gather_var_refs(e, out),
            Expr::Bina(l, _, r) => {
                self.gather_var_refs(l, out);
                self.gather_var_refs(r, out);
            }
            Expr::Dot(obj, _) => self.gather_var_refs(obj, out),
            Expr::Index(b, i) => {
                self.gather_var_refs(b, out);
                self.gather_var_refs(i, out);
            }
            Expr::Array(elems) => {
                for e in elems {
                    self.gather_var_refs(e, out);
                }
            }
            Expr::Object(pairs) => {
                for p in pairs {
                    self.gather_var_refs(&p.value, out);
                }
            }
            Expr::AsyncBlock { body, .. } => {
                for s in &body.stmts {
                    if let Stmt::Expr(e) = s {
                        self.gather_var_refs(e, out);
                    }
                }
            }
            // PLAN-667 (F-04): compound forms previously swallowed by `_`.
            Expr::FStr(f) => {
                for part in &f.parts {
                    self.gather_var_refs(part, out);
                }
            }
            Expr::Tuple(elems) => {
                for e in elems {
                    self.gather_var_refs(e, out);
                }
            }
            Expr::TupleDestruct { expr, .. } => self.gather_var_refs(expr, out),
            Expr::NullCoalesce(l, r) => {
                self.gather_var_refs(l, out);
                self.gather_var_refs(r, out);
            }
            Expr::ErrorPropagate(e)
            | Expr::Some(e)
            | Expr::Ok(e)
            | Expr::Err(e)
            | Expr::BoxExpr(e)
            | Expr::ArcExpr(e)
            | Expr::Yield(e) => {
                self.gather_var_refs(e, out);
            }
            Expr::Cast { expr, .. } | Expr::To { expr, .. } => {
                self.gather_var_refs(expr, out);
            }
            Expr::View(e) | Expr::Mut(e) | Expr::Move(e) | Expr::Take(e) => {
                self.gather_var_refs(e, out);
            }
            Expr::Block(body) => {
                for s in &body.stmts {
                    if let Stmt::Expr(e) = s {
                        self.gather_var_refs(e, out);
                    }
                }
            }
            Expr::Int(_)
            | Expr::Uint(_)
            | Expr::Byte(_)
            | Expr::Float(_, _)
            | Expr::Double(_, _)
            | Expr::Bool(_)
            | Expr::Char(_)
            | Expr::Str(_)
            | Expr::CStr(_)
            | Expr::GenName(_)
            | Expr::Nil
            | Expr::Null
            | Expr::None => {}
            // PLAN-667 (F-04): unknown forms fail closed — collect every
            // visible binding (callers escalate what is collected).
            _ => {
                let _ = out;
                // no-op for literals already matched; reachable only for
                // genuinely unhandled compound forms — surface them all.
                let visible: Vec<Name> = self.scope_stack.iter().flatten().cloned().collect();
                for name in visible {
                    out.push(name);
                }
            }
        }
    }

    /// Is `name` a binding introduced in any currently-open scope?
    fn is_visible(&self, name: &Name) -> bool {
        self.scope_stack.iter().flatten().any(|n| n == name)
    }

    /// Escalate a visible binding: record (or upgrade) its tier to a non-borrow.
    /// Bindings not visible (e.g. params, globals) are ignored — they're owned
    /// by their own scope and out of this function's escape analysis.
    fn escalate_visible(&mut self, name: &Name, reason: impl Into<String>) {
        // Find the binding's scope depth (nearest enclosing).
        let depth = self.scope_depth_of(name);
        if let Some(depth) = depth {
            let id = BindingId {
                scope_depth: depth,
                name: name.clone(),
            };
            // Default fallback tier for escape: Clone. Phase 2 will refine
            // (Copy types stay Clone; others become RcRefCell). For Phase 1 we
            // record Clone as the conservative escape tier.
            self.decide(id, OwnershipTier::Clone, reason);
        }
    }

    /// Plan 310 Phase 3: Escalate a visible binding to a SPECIFIC tier (not
    /// just the default Clone). Used for Send-boundary detection: variables
    /// captured across `Expr::Go` (= tokio::spawn) must be ArcMutex (thread-safe),
    /// not Clone or RcRefCell. If the binding is already at a HIGHER tier
    /// (ordinal), record keeps the higher one (conservative).
    fn escalate_to(&mut self, name: &Name, tier: OwnershipTier, reason: impl Into<String>) {
        let depth = self.scope_depth_of(name);
        if let Some(depth) = depth {
            let id = BindingId {
                scope_depth: depth,
                name: name.clone(),
            };
            self.decide(id, tier, reason);
        }
    }

    /// Find the scope depth where `name` was introduced (nearest = highest depth).
    fn scope_depth_of(&self, name: &Name) -> Option<usize> {
        for (depth, names) in self.scope_stack.iter().enumerate().rev() {
            if names.iter().any(|n| n == name) {
                return Some(depth);
            }
        }
        None
    }

    /// Decide the initial tier for a freshly-introduced binding.
    ///
    /// Most bindings start as `Owned` (the default own-by-default model). The
    /// escape patterns that would *lower* a binding to BorrowView are detected
    /// later at *use* sites (`Expr::View`/`Expr::Mut`), not at definition —
    /// so here we conservatively mark everything `Owned` unless the user wrote
    /// an explicit view/mut in the initializer.
    fn initial_tier(&self, _expr: &Expr, _name: &Name) -> OwnershipTier {
        // Phase 1: every binding is Owned at definition. The escape escalation
        // (return/closure/call) raises it further; the borrow opportunity is
        // detected at View/Mut use sites in Phase 2.
        OwnershipTier::Owned
    }
}

impl Default for EscapeAnalyzer<'static> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use auto_lang_core::ast::{Body, Expr, Fn, Name, Stmt, Store, StoreKind, Type};

    fn make_store(name: &str, expr: Expr) -> Stmt {
        Stmt::Store(Store {
            kind: StoreKind::Let,
            name: Name::from(name),
            ty: Type::Unknown,
            expr,
            attrs: Vec::new(),
            is_pub: false,
        })
    }

    #[test]
    fn test_local_binding_is_owned() {
        // let x = 42
        let body = Body {
            stmts: vec![make_store("x", Expr::Int(42))],
            has_new_line: false,
            source_lines: vec![],
        };
        let map = EscapeAnalyzer::analyze_body(&body);
        // A plain local with no escape starts as Owned.
        assert_eq!(map.lookup(0, &"x".into()), Some(OwnershipTier::Owned));
    }

    #[test]
    fn test_returned_binding_escapes() {
        // let x = ...
        // return x
        let body = Body {
            stmts: vec![
                make_store("x", Expr::Ident(Name::from("y"))),
                Stmt::Return(Box::new(Expr::Ident(Name::from("x")))),
            ],
            has_new_line: false,
            source_lines: vec![],
        };
        let map = EscapeAnalyzer::analyze_body(&body);
        // x is returned → escapes → escalated past Owned.
        let tier = map.lookup(0, &"x".into()).expect("x should be tracked");
        assert!(
            !tier.is_borrow(),
            "returned binding should not be a borrow, got {:?}",
            tier
        );
    }

    #[test]
    fn test_binding_in_nested_scope_is_distinct() {
        // let x = 1
        // { let x = 2 }   // shadows
        let body = Body {
            stmts: vec![
                make_store("x", Expr::Int(1)),
                Stmt::Block(Body {
                    stmts: vec![make_store("x", Expr::Int(2))],
                    has_new_line: false,
                    source_lines: vec![],
                }),
            ],
            has_new_line: false,
            source_lines: vec![],
        };
        let map = EscapeAnalyzer::analyze_body(&body);
        // PLAN-667 (F-04): 分析后折叠到名称合并的根身份（生成侧恒 depth 0
        // 查询）。同名绑定合并为单根条目；无逃逸时 tier=Owned。同名任一
        // 绑定逃逸即以最高序 tier 反映到根（见 plan667 探针
        // nested_scope_merges_to_root_identity）。
        assert_eq!(
            map.len(),
            1,
            "same-name bindings fold to a single root entry"
        );
        assert_eq!(map.lookup(0, &"x".into()), Some(OwnershipTier::Owned));
    }

    #[test]
    fn test_empty_fn_body() {
        let func = Fn {
            kind: auto_lang_core::ast::FnKind::Function,
            name: Name::from("f"),
            parent: None,
            params: vec![],
            body: Body::new(),
            ret: Type::Void,
            ret_name: None,
            is_static: false,
            is_pub: false,
            is_mut: false,
            is_test: false,
            type_params: vec![],
            const_params: Vec::new(),
            doc: None,
            span: None,
            api_attrs: None,
            attrs: Vec::new(),
            export_abi: None,
        };
        let map = EscapeAnalyzer::analyze_fn(&func);
        assert!(map.is_empty());
    }

    /// End-to-end: parse real Auto source, then analyze the main function.
    /// This proves the analyzer runs correctly on Parser-produced AST
    /// (not just hand-built AST), which is what transpile_rust relies on.
    #[test]
    fn test_end_to_end_real_source() {
        use auto_lang_core::parser::Parser;
        // A function with: a local binding, a for loop (nested scope), and a
        // returned value — exercises the main traversal paths.
        let src = "fn compute(n int) int {\n    let total = 0\n    for i in 0..n {\n        total = total + i\n    }\n    return total\n}\n";
        let mut parser = Parser::from(src);
        parser.set_dest(auto_lang_core::parser::CompileDest::TransRust);
        let ast = parser.parse().expect("parse should succeed");

        // Find the Fn statement and analyze it.
        let func = ast
            .stmts
            .iter()
            .find_map(|s| if let Stmt::Fn(f) = s { Some(f) } else { None })
            .expect("expected an fn declaration");

        let map = EscapeAnalyzer::analyze_fn(func);
        // `total` at depth 0 should be tracked (Owned by default).
        assert!(
            map.lookup(0, &"total".into()).is_some(),
            "total should be tracked"
        );
        // `total` is returned → should be escalated past Borrow (Owned or Clone).
        let total_tier = map.lookup(0, &"total".into()).unwrap();
        assert!(
            !total_tier.is_borrow(),
            "returned binding should not be a borrow tier, got {:?}",
            total_tier
        );
        // `i` is a loop variable in the nested scope (depth 1) — it's owned
        // and not returned, so Owned. It may or may not be tracked depending
        // on whether the for-body reassignment introduces it; the key check
        // is that analysis ran without panic.
    }

    /// Plan 310 Phase 2: a non-escaping binding that has a View use site
    /// should be lowered from Owned → BorrowView.
    #[test]
    fn test_lowering_owned_to_borrow_view() {
        // let x = 1
        // let y = x.view    ← View use of x; x is local, non-escaping
        let body = Body {
            stmts: vec![
                make_store("x", Expr::Int(1)),
                make_store("y", Expr::View(Box::new(Expr::Ident(Name::from("x"))))),
            ],
            has_new_line: false,
            source_lines: vec![],
        };
        let map = EscapeAnalyzer::analyze_body(&body);
        // x should be lowered to BorrowView (was Owned, View use detected,
        // no escape).
        let x_tier = map.lookup(0, &"x".into()).expect("x should be tracked");
        assert_eq!(
            x_tier,
            OwnershipTier::BorrowView,
            "non-escaping binding with View use should lower to BorrowView, got {:?}",
            x_tier
        );
    }

    /// Plan 310 Phase 2: a binding that escapes (returned) should NOT be
    /// lowered even if it has a View use site — escape wins.
    #[test]
    fn test_lowering_skipped_when_escaping() {
        // let x = 1
        // let y = x.view    ← View use of x
        // return x          ← but x is also returned → escapes
        let body = Body {
            stmts: vec![
                make_store("x", Expr::Int(1)),
                make_store("y", Expr::View(Box::new(Expr::Ident(Name::from("x"))))),
                Stmt::Return(Box::new(Expr::Ident(Name::from("x")))),
            ],
            has_new_line: false,
            source_lines: vec![],
        };
        let map = EscapeAnalyzer::analyze_body(&body);
        // x is returned → escalated past Owned. The View use should NOT lower it.
        let x_tier = map.lookup(0, &"x".into()).expect("x should be tracked");
        assert!(
            !x_tier.is_borrow(),
            "returned binding should stay escalated (not lowered to borrow), got {:?}",
            x_tier
        );
    }

    /// Plan 310 Phase 2: Expr::Mut use site lowers Owned → BorrowMut.
    #[test]
    fn test_lowering_owned_to_borrow_mut() {
        // let x = 1
        // let y = x.mut     ← Mut use of x
        let body = Body {
            stmts: vec![
                make_store("x", Expr::Int(1)),
                make_store("y", Expr::Mut(Box::new(Expr::Ident(Name::from("x"))))),
            ],
            has_new_line: false,
            source_lines: vec![],
        };
        let map = EscapeAnalyzer::analyze_body(&body);
        let x_tier = map.lookup(0, &"x".into()).expect("x should be tracked");
        assert_eq!(
            x_tier,
            OwnershipTier::BorrowMut,
            "non-escaping binding with Mut use should lower to BorrowMut, got {:?}",
            x_tier
        );
    }

    /// Plan 310 Phase 2: binding with NO View/Mut use stays Owned.
    #[test]
    fn test_no_lowering_without_borrow_use() {
        // let x = 1
        // let y = x         ← plain use, not a View/Mut → no lowering
        let body = Body {
            stmts: vec![
                make_store("x", Expr::Int(1)),
                make_store("y", Expr::Ident(Name::from("x"))),
            ],
            has_new_line: false,
            source_lines: vec![],
        };
        let map = EscapeAnalyzer::analyze_body(&body);
        let x_tier = map.lookup(0, &"x".into()).expect("x should be tracked");
        assert_eq!(
            x_tier,
            OwnershipTier::Owned,
            "binding without View/Mut use should stay Owned, got {:?}",
            x_tier
        );
    }

    /// Plan 310 Phase 3: a binding captured across `Expr::Go` (tokio::spawn
    /// Send boundary) should be escalated to ArcMutex tier.
    #[test]
    fn test_go_capture_escalates_to_arc_mutex() {
        // let x = 1
        // x.go         ← Go captures x across Send boundary → ArcMutex
        let body = Body {
            stmts: vec![
                make_store("x", Expr::Int(1)),
                Stmt::Expr(Expr::Go {
                    expr: Box::new(Expr::Ident(Name::from("x"))),
                }),
            ],
            has_new_line: false,
            source_lines: vec![],
        };
        let map = EscapeAnalyzer::analyze_body(&body);
        let x_tier = map.lookup(0, &"x".into()).expect("x should be tracked");
        assert_eq!(
            x_tier,
            OwnershipTier::ArcMutex,
            "binding captured across .go should be ArcMutex, got {:?}",
            x_tier
        );
    }

    /// Plan 310 Phase 3: a binding captured by an async block (NOT across Go)
    /// should be escalated to Clone (not ArcMutex) — async blocks are same-task.
    #[test]
    fn test_async_block_capture_is_clone_not_arc() {
        // let x = 1
        // ~{ x }       ← async block captures x, but no Go → Clone tier
        let body = Body {
            stmts: vec![
                make_store("x", Expr::Int(1)),
                Stmt::Expr(Expr::AsyncBlock {
                    body: Body {
                        stmts: vec![Stmt::Expr(Expr::Ident(Name::from("x")))],
                        has_new_line: false,
                        source_lines: vec![],
                    },
                    return_type: None,
                }),
            ],
            has_new_line: false,
            source_lines: vec![],
        };
        let map = EscapeAnalyzer::analyze_body(&body);
        let x_tier = map.lookup(0, &"x".into()).expect("x should be tracked");
        // AsyncBlock capture → Clone (escalated, but not ArcMutex since no
        // Send boundary). ArcMutex is higher ordinal than Clone, so if both
        // were applied ArcMutex would win — but only Go triggers ArcMutex.
        assert_ne!(
            x_tier,
            OwnershipTier::ArcMutex,
            "async block (no Go) should NOT escalate to ArcMutex, got {:?}",
            x_tier
        );
    }
}

// ============================================================================
// PLAN-667 (F-03): 闭包自由变量收集器
// ============================================================================

/// 收集 body 中引用、未被闭包本地绑定遮蔽、且在 enclosing 可见集中的名字。
/// 按源序插入 shadowed（Store 先收集 initializer 再登记名），保证使用先于
/// 声明的引用仍算捕获。未知形式按 fail-closed 收集全部可见名。
fn collect_free_vars_in_body(
    body: &Body,
    shadowed: &mut std::collections::HashSet<Name>,
    visible: &[Name],
    out: &mut Vec<Name>,
) {
    for stmt in &body.stmts {
        collect_free_vars_in_stmt(stmt, shadowed, visible, out);
    }
}

fn collect_free_vars_in_stmt(
    stmt: &Stmt,
    shadowed: &mut std::collections::HashSet<Name>,
    visible: &[Name],
    out: &mut Vec<Name>,
) {
    match stmt {
        Stmt::Store(s) => {
            collect_free_vars_in_expr(&s.expr, shadowed, visible, out);
            shadowed.insert(s.name.clone());
        }
        Stmt::Expr(e) => collect_free_vars_in_expr(e, shadowed, visible, out),
        Stmt::Return(e) | Stmt::Reply(e) => collect_free_vars_in_expr(e, shadowed, visible, out),
        Stmt::If(i) => {
            for b in &i.branches {
                collect_free_vars_in_expr(&b.cond, shadowed, visible, out);
                collect_free_vars_in_body(&b.body, shadowed, visible, out);
            }
            if let Some(els) = &i.else_ {
                collect_free_vars_in_body(els, shadowed, visible, out);
            }
        }
        Stmt::For(f) => {
            collect_free_vars_in_expr(&f.range, shadowed, visible, out);
            match &f.iter {
                auto_lang_core::ast::Iter::Indexed(idx, it) => {
                    shadowed.insert(idx.clone());
                    shadowed.insert(it.clone());
                }
                auto_lang_core::ast::Iter::Named(it) => {
                    shadowed.insert(it.clone());
                }
                auto_lang_core::ast::Iter::Destructured(k, v) => {
                    shadowed.insert(k.clone());
                    shadowed.insert(v.clone());
                }
                _ => {}
            }
            collect_free_vars_in_body(&f.body, shadowed, visible, out);
        }
        Stmt::Block(b) => collect_free_vars_in_body(b, shadowed, visible, out),
        Stmt::Try(t) => {
            collect_free_vars_in_body(&t.body, shadowed, visible, out);
            if let Some(p) = &t.catch_param {
                shadowed.insert(p.clone().into());
            }
            collect_free_vars_in_body(&t.catch_body, shadowed, visible, out);
            if let Some(f) = &t.finally_body {
                collect_free_vars_in_body(f, shadowed, visible, out);
            }
        }
        // 声明/控制流无引用面；未覆盖形式 fail-closed 由 expr 侧兜底。
        _ => {}
    }
}

fn collect_free_vars_in_expr(
    expr: &Expr,
    shadowed: &mut std::collections::HashSet<Name>,
    visible: &[Name],
    out: &mut Vec<Name>,
) {
    use auto_lang_core::ast::Expr as E;
    match expr {
        E::Ident(n) | E::Ref(n) => {
            if !shadowed.contains(n) && visible.iter().any(|v| v == n) {
                out.push(n.clone());
            }
        }
        E::Closure(c) => {
            // 嵌套闭包：自己的参数遮蔽期间下降；其对我们可见名的捕获
            // 同样是捕获。退出嵌套域后恢复遮蔽集（嵌套参数不遮蔽外层）。
            let saved = shadowed.clone();
            for p in &c.params {
                shadowed.insert(p.name.clone());
            }
            collect_free_vars_in_expr(&c.body, shadowed, visible, out);
            *shadowed = saved;
        }
        E::Lambda(f) => {
            let saved = shadowed.clone();
            for p in &f.params {
                shadowed.insert(p.name.clone());
            }
            collect_free_vars_in_body(&f.body, shadowed, visible, out);
            *shadowed = saved;
        }
        E::Call(call) => {
            collect_free_vars_in_expr(&call.name, shadowed, visible, out);
            for arg in &call.args.args {
                if let auto_lang_core::ast::Arg::Pos(e) = arg {
                    collect_free_vars_in_expr(e, shadowed, visible, out);
                }
            }
        }
        E::Unary(_, e) => collect_free_vars_in_expr(e, shadowed, visible, out),
        E::Bina(l, _, r) => {
            collect_free_vars_in_expr(l, shadowed, visible, out);
            collect_free_vars_in_expr(r, shadowed, visible, out);
        }
        E::Dot(o, _) => collect_free_vars_in_expr(o, shadowed, visible, out),
        E::Index(b, i) => {
            collect_free_vars_in_expr(b, shadowed, visible, out);
            collect_free_vars_in_expr(i, shadowed, visible, out);
        }
        E::Array(elems) => {
            for e in elems {
                collect_free_vars_in_expr(e, shadowed, visible, out);
            }
        }
        E::Object(pairs) => {
            for p in pairs {
                collect_free_vars_in_expr(&p.value, shadowed, visible, out);
            }
        }
        E::Pair(p) => collect_free_vars_in_expr(&p.value, shadowed, visible, out),
        E::Range(r) => {
            collect_free_vars_in_expr(&r.start, shadowed, visible, out);
            collect_free_vars_in_expr(&r.end, shadowed, visible, out);
        }
        E::FStr(f) => {
            for part in &f.parts {
                collect_free_vars_in_expr(part, shadowed, visible, out);
            }
        }
        E::Tuple(elems) => {
            for e in elems {
                collect_free_vars_in_expr(e, shadowed, visible, out);
            }
        }
        E::TupleDestruct { expr, .. } => collect_free_vars_in_expr(expr, shadowed, visible, out),
        E::NullCoalesce(l, r) => {
            collect_free_vars_in_expr(l, shadowed, visible, out);
            collect_free_vars_in_expr(r, shadowed, visible, out);
        }
        E::ErrorPropagate(e)
        | E::Some(e)
        | E::Ok(e)
        | E::Err(e)
        | E::BoxExpr(e)
        | E::ArcExpr(e)
        | E::Yield(e) => {
            collect_free_vars_in_expr(e, shadowed, visible, out);
        }
        E::Cast { expr, .. } | E::To { expr, .. } => {
            collect_free_vars_in_expr(expr, shadowed, visible, out);
        }
        E::View(e) | E::Mut(e) | E::Move(e) | E::Take(e) => {
            collect_free_vars_in_expr(e, shadowed, visible, out);
        }
        E::Block(body) => collect_free_vars_in_body(body, shadowed, visible, out),
        E::If(i) => {
            for b in &i.branches {
                collect_free_vars_in_expr(&b.cond, shadowed, visible, out);
                collect_free_vars_in_body(&b.body, shadowed, visible, out);
            }
            if let Some(els) = &i.else_ {
                collect_free_vars_in_body(els, shadowed, visible, out);
            }
        }
        // 字面量/空形式无引用。
        E::Int(_)
        | E::Uint(_)
        | E::Byte(_)
        | E::Float(_, _)
        | E::Double(_, _)
        | E::Bool(_)
        | E::Char(_)
        | E::Str(_)
        | E::CStr(_)
        | E::GenName(_)
        | E::Nil
        | E::Null
        | E::None => {}
        // PLAN-667 (F-04): 未覆盖复合形式 fail-closed——全部可见名算捕获。
        _ => {
            for v in visible {
                if !shadowed.contains(v) {
                    out.push(v.clone());
                }
            }
        }
    }
}

// ============================================================================
// Plan 419 §4.5: 闭包写捕获扫描器
// ============================================================================

/// 深扫 body 中的全部闭包,收集"闭包体内被赋值的标识符"。
fn scan_closures_in_body(body: &Body, writers: &mut Vec<Name>) {
    for stmt in &body.stmts {
        scan_closures_in_stmt(stmt, writers);
    }
}

fn scan_closures_in_stmt(stmt: &Stmt, writers: &mut Vec<Name>) {
    use auto_lang_core::ast::Stmt as S;
    match stmt {
        S::Expr(e) => scan_closures_in_expr(e, writers),
        S::If(i) => {
            for b in &i.branches {
                scan_closures_in_expr(&b.cond, writers);
                scan_closures_in_body(&b.body, writers);
            }
            if let Some(els) = &i.else_ {
                scan_closures_in_body(els, writers);
            }
        }
        S::For(f) => {
            scan_closures_in_body(&f.body, writers);
        }
        S::Store(st) => {
            scan_closures_in_expr(&st.expr, writers);
        }
        S::Block(b) => scan_closures_in_body(b, writers),
        S::Return(e) | S::Reply(e) => scan_closures_in_expr(e, writers),
        _ => {}
    }
}

fn scan_closures_in_expr(expr: &Expr, writers: &mut Vec<Name>) {
    use auto_lang_core::ast::Expr as E;
    match expr {
        E::Closure(c) => {
            // 进入闭包:体内所有赋值目标(嵌套闭包亦然)都是写捕获。
            collect_assigns_in_expr(&c.body, writers);
        }
        E::Block(b) => scan_closures_in_body(b, writers),
        E::Call(call) => {
            scan_closures_in_expr(&call.name, writers);
            for arg in &call.args.args {
                if let auto_lang_core::ast::Arg::Pos(e) = arg {
                    scan_closures_in_expr(e, writers);
                }
            }
        }
        E::Bina(l, _, r) => {
            scan_closures_in_expr(l, writers);
            scan_closures_in_expr(r, writers);
        }
        E::Dot(o, _) => scan_closures_in_expr(o, writers),
        _ => {}
    }
}

/// 收集表达式(含块)内的赋值目标标识符:Ident = rhs(Op::Asn)。
fn collect_assigns_in_expr(expr: &Expr, writers: &mut Vec<Name>) {
    use auto_lang_core::ast::Expr as E;
    match expr {
        E::Block(b) => {
            for stmt in &b.stmts {
                collect_assigns_in_stmt(stmt, writers);
            }
        }
        E::Closure(c) => collect_assigns_in_expr(&c.body, writers),
        _ => {}
    }
}

fn collect_assigns_in_stmt(stmt: &Stmt, writers: &mut Vec<Name>) {
    use auto_lang_core::ast::Stmt as S;
    match stmt {
        S::Expr(auto_lang_core::ast::Expr::Bina(lhs, op, _)) if matches!(op, auto_val::Op::Asn) => {
            if let auto_lang_core::ast::Expr::Ident(n) = lhs.as_ref() {
                writers.push(n.clone());
            }
        }
        S::Expr(e) => collect_assigns_in_expr(e, writers),
        S::If(i) => {
            for b in &i.branches {
                for s in &b.body.stmts {
                    collect_assigns_in_stmt(s, writers);
                }
            }
        }
        S::For(f) => {
            for s in &f.body.stmts {
                collect_assigns_in_stmt(s, writers);
            }
        }
        S::Block(b) => {
            for s in &b.stmts {
                collect_assigns_in_stmt(s, writers);
            }
        }
        _ => {}
    }
}
