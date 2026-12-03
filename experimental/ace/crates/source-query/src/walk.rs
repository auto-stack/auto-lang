//! Canonical structural walk of one function body (PLAN-934 §5.5).
//!
//! The walk is the SINGLE definition of the body's structural identity:
//!
//! * every statement and expression node gets a [`NodeId`] in canonical
//!   pre-order (block statements in source order; a statement's child
//!   expressions/blocks in source order);
//! * the same traversal emits the span-free canonical bytes of the body,
//!   whose content version is the body axis of the semantic key.
//!
//! Because ids are positions in the walk of THIS body version, a fact
//! page can only be used against a body whose version matches: whitespace
//! or prefix drift keeps the version (spans are excluded), while any
//! change of structure, literal value, name, operator or argument
//! binding changes it. Names/absolute spans/intern slots are therefore
//! never identity by themselves.
//!
//! The traversal is iterative (explicit task stack): legal operator
//! spines are unbounded, so a recursive walk could overflow on a long
//! chain — the same discipline the core AST/projection apply.

use crate::ident::{content_version, type_canonical, BODY_DOMAIN};
use ace_core::atom_text::Span;
use ace_core::source::ast::{
    Arg, BinOp, Block, CtBinOp, CtExpr, Expr, ExprKind, Stmt, TypeWord, UnaryOp,
};
use ace_semantics_contract::ContentVersion;

/// Upper bound on one body's structural nodes (a controlled rejection;
/// the plan's deep-chain control is 4096 semantic edges, this is only a
/// sanity ceiling for a single body's syntax nodes).
pub const MAX_BODY_NODES: usize = 1_000_000;

/// Structural node handle inside one body version. Only meaningful
/// together with [`BodyWalk::version`].
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct NodeId(pub u32);

/// One structural node: id, kind tag and the CURRENT source span (the
/// span is source-map data — refreshed on drift, never an identity).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct NodeInfo {
    pub id: NodeId,
    pub kind: &'static str,
    pub span: Span,
}

impl NodeInfo {
    /// Expression nodes carry a type fact; statement nodes only anchor
    /// structure and block scoping.
    pub fn is_expr(&self) -> bool {
        self.kind.starts_with("expr.")
    }
}

/// One `let`/`var` declaration in body order (the binding facts align on
/// this list; the declaration node id is its structural identity).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LetDecl {
    pub node: NodeId,
    pub name: String,
}

/// The canonical walk of one body.
#[derive(Clone, Debug)]
pub struct BodyWalk {
    pub nodes: Vec<NodeInfo>,
    pub lets: Vec<LetDecl>,
    /// Span-free semantic version of exactly this structure.
    pub version: ContentVersion,
    /// Number of expression nodes (their type facts are required for a
    /// complete page).
    pub expr_nodes: usize,
}

impl BodyWalk {
    pub fn node(&self, id: NodeId) -> Option<&NodeInfo> {
        self.nodes.get(id.0 as usize)
    }

    pub fn expr_ids(&self) -> impl Iterator<Item = NodeId> + '_ {
        self.nodes.iter().filter(|n| n.is_expr()).map(|n| n.id)
    }

    /// Map `(start,end)` → node id for expression nodes of THIS walk.
    /// Duplicate spans are reported (an ambiguous fact mapping is an
    /// infrastructure error, never a guess).
    pub fn span_index(&self) -> Result<std::collections::BTreeMap<(u32, u32), NodeId>, SpanDup> {
        let mut map = std::collections::BTreeMap::new();
        for n in self.nodes.iter().filter(|n| n.is_expr()) {
            let key = (n.span.start as u32, n.span.end as u32);
            if let std::collections::btree_map::Entry::Occupied(prev) = map.entry(key) {
                return Err(SpanDup {
                    start: key.0,
                    end: key.1,
                    first: *prev.get(),
                    second: n.id,
                });
            }
            map.insert(key, n.id);
        }
        Ok(map)
    }

    /// Map `(start,end)` → the expression node ids carrying that span, in
    /// WALK ORDER (PLAN-934 T-08 corpus finding).
    ///
    /// A duplicate span is real: the core parser gives a unary expression
    /// the span of its operand (`!1` → unary and literal both `30..31`), so
    /// one source position legitimately describes a parent and its child.
    /// The solver reports one type fact per expression in the same
    /// parent-before-child order, so the occurrence order is the mapping
    /// key. A wrong pairing cannot silently produce a mistyped HIR: core
    /// re-checks every installed fact against its own rule for THAT node
    /// (`source.fact-mismatch`), which is exactly the T-04 invariant.
    pub fn span_occurrences(&self) -> std::collections::BTreeMap<(u32, u32), Vec<NodeId>> {
        let mut map: std::collections::BTreeMap<(u32, u32), Vec<NodeId>> =
            std::collections::BTreeMap::new();
        for n in self.nodes.iter().filter(|n| n.is_expr()) {
            map.entry((n.span.start as u32, n.span.end as u32))
                .or_default()
                .push(n.id);
        }
        map
    }
}

/// Two expression nodes share one source span — the fact mapping cannot
/// be resolved structurally.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SpanDup {
    pub start: u32,
    pub end: u32,
    pub first: NodeId,
    pub second: NodeId,
}

/// Why a body cannot be described by this bounded SQ-A layer.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum WalkError {
    /// Construct outside the finite ordinary-source surface. Reported,
    /// never silently skipped.
    Unsupported { what: &'static str, span: Span },
    /// Node ceiling of one body exceeded (controlled rejection).
    TooManyNodes { count: usize, max: usize },
}

impl std::fmt::Display for WalkError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WalkError::Unsupported { what, span } => write!(
                f,
                "`{what}` at {}..{} is outside the finite ordinary-source query surface",
                span.start, span.end
            ),
            WalkError::TooManyNodes { count, max } => {
                write!(f, "body has {count} structural nodes (limit {max})")
            }
        }
    }
}

enum Task<'a> {
    Tok(&'static str),
    Name(&'a str),
    Int(i32),
    Bool(bool),
    Stmt(&'a Stmt),
    Expr(&'a Expr),
    Arg(&'a Arg),
    Block(&'a Block),
}

/// Walk one function body: structural ids + span-free body version.
pub fn walk_body(body: &Block) -> Result<BodyWalk, WalkError> {
    let mut nodes: Vec<NodeInfo> = Vec::new();
    let mut lets: Vec<LetDecl> = Vec::new();
    let mut canon: Vec<u8> = Vec::new();
    let mut stack: Vec<Task<'_>> = vec![Task::Block(body)];
    while let Some(task) = stack.pop() {
        match task {
            Task::Tok(t) => {
                canon.extend_from_slice(t.as_bytes());
                canon.push(0);
            }
            Task::Name(n) => {
                canon.extend_from_slice(n.as_bytes());
                canon.push(0);
            }
            Task::Int(v) => {
                canon.extend_from_slice(&v.to_le_bytes());
                canon.push(0);
            }
            Task::Bool(b) => canon.push(u8::from(b)),
            Task::Block(b) => {
                canon.extend_from_slice(b"block");
                canon.push(0);
                stack.push(Task::Tok("end-block"));
                for s in b.stmts.iter().rev() {
                    stack.push(Task::Stmt(s));
                }
            }
            Task::Stmt(s) => walk_stmt(s, &mut nodes, &mut lets, &mut canon, &mut stack)?,
            Task::Expr(e) => walk_expr(e, &mut nodes, &mut canon, &mut stack)?,
            Task::Arg(a) => match a {
                Arg::Pos(e) => {
                    canon.extend_from_slice(b"pos");
                    canon.push(0);
                    stack.push(Task::Expr(e));
                }
                Arg::MovePos(e) => {
                    canon.extend_from_slice(b"move");
                    canon.push(0);
                    stack.push(Task::Expr(e));
                }
                Arg::Named { name, value, .. } => {
                    canon.extend_from_slice(b"named");
                    canon.push(0);
                    canon.extend_from_slice(name.name.as_bytes());
                    canon.push(0);
                    stack.push(Task::Expr(value));
                }
            },
        }
        if nodes.len() > MAX_BODY_NODES {
            return Err(WalkError::TooManyNodes {
                count: nodes.len(),
                max: MAX_BODY_NODES,
            });
        }
    }
    let expr_nodes = nodes.iter().filter(|n| n.is_expr()).count();
    Ok(BodyWalk {
        nodes,
        lets,
        version: content_version(BODY_DOMAIN, &canon),
        expr_nodes,
    })
}

fn push_node(
    nodes: &mut Vec<NodeInfo>,
    canon: &mut Vec<u8>,
    kind: &'static str,
    span: Span,
) -> NodeId {
    let id = NodeId(nodes.len() as u32);
    nodes.push(NodeInfo { id, kind, span });
    canon.extend_from_slice(kind.as_bytes());
    canon.push(0);
    id
}

fn walk_stmt<'a>(
    s: &'a Stmt,
    nodes: &mut Vec<NodeInfo>,
    lets: &mut Vec<LetDecl>,
    canon: &mut Vec<u8>,
    stack: &mut Vec<Task<'a>>,
) -> Result<(), WalkError> {
    match s {
        // PLAN-962: tuple destructuring — named-unsupported here.
        Stmt::LetDestruct { span, .. } => {
            return Err(WalkError::Unsupported {
                what: "let-destructure-statement",
                span: *span,
            });
        }
        // PLAN-962 (T-08): hold — named-unsupported here.
        Stmt::Hold { span, .. } => {
            return Err(WalkError::Unsupported {
                what: "hold-statement",
                span: *span,
            });
        }
        // PLAN-1081: a nested fn item is its own function unit — named
        // unsupported on this query walk (never a silent drop).
        Stmt::NestedFn { item } => {
            return Err(WalkError::Unsupported {
                what: "nested-fn-statement",
                span: item.span,
            });
        }
        // PLAN-1082: a place-chain assign — named-unsupported on this
        // query walk (never a silent drop).
        Stmt::PlaceAssign(pa) => {
            return Err(WalkError::Unsupported {
                what: "place-assign-statement",
                span: pa.span,
            });
        }
        Stmt::VarUninit { span, .. } => {
            return Err(WalkError::Unsupported {
                what: "var-uninit-statement",
                span: *span,
            });
        }
        Stmt::Let {
            name,
            ann,
            mutable,
            value,
            span,
            ..
        } => {
            let id = push_node(nodes, canon, "stmt.let", *span);
            lets.push(LetDecl {
                node: id,
                name: name.name.clone(),
            });
            canon.extend_from_slice(if *mutable { b"var" } else { b"let" });
            canon.push(0);
            canon.extend_from_slice(name.name.as_bytes());
            canon.push(0);
            match ann {
                Some(a) => {
                    canon.extend_from_slice(b"ann");
                    canon.push(0);
                    type_canonical(a, canon);
                }
                None => {
                    canon.extend_from_slice(b"no-ann");
                    canon.push(0);
                }
            }
            stack.push(Task::Tok("end-let"));
            stack.push(Task::Expr(value));
        }
        Stmt::Assign {
            target,
            value,
            span,
        } => {
            push_node(nodes, canon, "stmt.assign", *span);
            canon.extend_from_slice(b"assign");
            canon.push(0);
            canon.extend_from_slice(target.base.name.as_bytes());
            canon.push(0);
            for p in &target.path {
                canon.extend_from_slice(p.name.as_bytes());
                canon.push(0);
            }
            stack.push(Task::Tok("end-assign"));
            stack.push(Task::Expr(value));
        }
        // PLAN-962: an index assign is an aggregates-surface effect —
        // named-unsupported on the query surface.
        Stmt::IndexAssign(ia) => {
            return Err(WalkError::Unsupported {
                what: "index-assign-statement",
                span: ia.span,
            });
        }
        Stmt::Return { value, span } => {
            push_node(nodes, canon, "stmt.return", *span);
            canon.extend_from_slice(b"return");
            canon.push(0);
            stack.push(Task::Tok("end-return"));
            stack.push(Task::Expr(value));
        }
        Stmt::ExprStmt { value, span } => {
            push_node(nodes, canon, "stmt.expr", *span);
            canon.extend_from_slice(b"expr-stmt");
            canon.push(0);
            stack.push(Task::Tok("end-expr-stmt"));
            stack.push(Task::Expr(value));
        }
        Stmt::If {
            cond,
            then,
            els,
            span,
        } => {
            push_node(nodes, canon, "stmt.if", *span);
            canon.extend_from_slice(b"if");
            canon.push(0);
            stack.push(Task::Tok("end-if"));
            if let Some(e) = els {
                stack.push(Task::Block(e));
            } else {
                stack.push(Task::Tok("no-else"));
            }
            stack.push(Task::Block(then));
            stack.push(Task::Expr(cond));
        }
        Stmt::While { cond, body, span } => {
            push_node(nodes, canon, "stmt.while", *span);
            canon.extend_from_slice(b"while");
            canon.push(0);
            stack.push(Task::Tok("end-while"));
            stack.push(Task::Block(body));
            stack.push(Task::Expr(cond));
        }
        Stmt::Loop { body, span } => {
            push_node(nodes, canon, "stmt.loop", *span);
            canon.extend_from_slice(b"loop");
            canon.push(0);
            stack.push(Task::Tok("end-loop"));
            stack.push(Task::Block(body));
        }
        Stmt::Break { span } => {
            push_node(nodes, canon, "stmt.break", *span);
            canon.extend_from_slice(b"break");
            canon.push(0);
        }
        Stmt::Continue { span } => {
            push_node(nodes, canon, "stmt.continue", *span);
            canon.extend_from_slice(b"continue");
            canon.push(0);
        }
        // Collections/entry-unit statements are outside the finite
        // ordinary-source i32/bool surface of this step.
        Stmt::IsMatch { span, .. } => {
            return Err(WalkError::Unsupported {
                what: "is-dispatch",
                span: *span,
            })
        }
        Stmt::ForIn { span, .. }
        | Stmt::AggIsMatch { span, .. }
        | Stmt::Try { span, .. }
        | Stmt::Yield { span, .. }
        | Stmt::With { span, .. } => {
            return Err(WalkError::Unsupported {
                what: "aggregates-control",
                span: *span,
            })
        }
        // PLAN-966（T-02）：语句级 CT 的结构身份——折叠前后都可稳定行走
        //（谓词域是标量事实，字节形不进 span）。
        Stmt::HashIf {
            cond,
            then,
            els,
            span,
        } => {
            push_node(nodes, canon, "stmt.hash-if", *span);
            canon.extend_from_slice(b"hash-if");
            canon.push(0);
            ct_expr_canonical(cond, canon);
            stack.push(Task::Tok("end-hash-if"));
            if let Some(e) = els {
                stack.push(Task::Block(e));
            } else {
                stack.push(Task::Tok("no-else"));
            }
            stack.push(Task::Block(then));
        }
        Stmt::HashFor {
            var,
            start,
            end,
            body,
            span,
        } => {
            push_node(nodes, canon, "stmt.hash-for", *span);
            canon.extend_from_slice(b"hash-for");
            canon.push(0);
            canon.extend_from_slice(var.name.as_bytes());
            canon.push(0);
            ct_expr_canonical(start, canon);
            ct_expr_canonical(end, canon);
            stack.push(Task::Tok("end-hash-for"));
            stack.push(Task::Block(body));
        }
        Stmt::HashIs {
            scrutinee,
            arms,
            span,
        } => {
            push_node(nodes, canon, "stmt.hash-is", *span);
            canon.extend_from_slice(b"hash-is");
            canon.push(0);
            ct_expr_canonical(scrutinee, canon);
            stack.push(Task::Tok("end-hash-is"));
            for a in arms.iter().rev() {
                canon.extend_from_slice(b"arm");
                canon.push(0);
                match &a.pattern {
                    Some(p) => ct_expr_canonical(p, canon),
                    None => {
                        canon.extend_from_slice(b"else");
                        canon.push(0);
                    }
                }
                stack.push(Task::Block(&a.body));
            }
        }
    }
    Ok(())
}

/// PLAN-966（T-02）：CT 标量表达式的规范字节（无 span；结构与常量进身份）。
fn ct_expr_canonical(e: &CtExpr, canon: &mut Vec<u8>) {
    match e {
        CtExpr::Int(v) => {
            canon.extend_from_slice(b"ct-int");
            canon.push(0);
            canon.extend_from_slice(v.to_string().as_bytes());
            canon.push(0);
        }
        CtExpr::Bool(b) => {
            canon.extend_from_slice(if *b { b"ct-true" } else { b"ct-false" });
            canon.push(0);
        }
        CtExpr::Ref { head, member, .. } => {
            canon.extend_from_slice(b"ct-ref");
            canon.push(0);
            canon.extend_from_slice(head.as_bytes());
            canon.push(0);
            if let Some(m) = member {
                canon.extend_from_slice(m.as_bytes());
            }
            canon.push(0);
        }
        CtExpr::Bin { op, lhs, rhs, .. } => {
            canon.extend_from_slice(b"ct-bin");
            canon.push(0);
            canon.extend_from_slice(ct_op_label(*op).as_bytes());
            canon.push(0);
            ct_expr_canonical(lhs, canon);
            ct_expr_canonical(rhs, canon);
        }
    }
}

fn ct_op_label(op: CtBinOp) -> &'static str {
    match op {
        CtBinOp::Eq => "eq",
        CtBinOp::Ne => "ne",
        CtBinOp::Lt => "lt",
        CtBinOp::Le => "le",
        CtBinOp::Gt => "gt",
        CtBinOp::Ge => "ge",
        CtBinOp::And => "and",
        CtBinOp::Or => "or",
    }
}

fn walk_expr<'a>(
    e: &'a Expr,
    nodes: &mut Vec<NodeInfo>,
    canon: &mut Vec<u8>,
    stack: &mut Vec<Task<'a>>,
) -> Result<(), WalkError> {
    match &e.kind {
        // PLAN-962: a range never reaches the query walk as a value (it
        // is only the for-in iterable, consumed by the resolver); a
        // structural walk of a retained program hits this named reject.
        ExprKind::Range { .. } => {
            return Err(WalkError::Unsupported {
                what: "range-expression",
                span: e.span,
            });
        }
        // PLAN-968: scheduler-surface forms, named-unsupported here (they
        // desugar before any retained query walk on the scheduler face).
        ExprKind::Await(_) => {
            return Err(WalkError::Unsupported {
                what: "await-expression",
                span: e.span,
            });
        }
        ExprKind::Go(_) => {
            return Err(WalkError::Unsupported {
                what: "go-expression",
                span: e.span,
            });
        }
        // PLAN-117（U05 029 真语料）：if 表达式是 AGE 作者面操作数形式，
        // 查询面（named）不承载——显式拒。
        ExprKind::If { .. } => {
            return Err(WalkError::Unsupported {
                what: "if-expression",
                span: e.span,
            });
        }
        // PLAN-962: aggregates-surface forms, named-unsupported here.
        ExprKind::TupleLit(_) => {
            return Err(WalkError::Unsupported {
                what: "tuple-literal",
                span: e.span,
            });
        }
        ExprKind::ArrayLit(_) | ExprKind::ArrayConditionalElem { .. } => {
            return Err(WalkError::Unsupported {
                what: "array-literal",
                span: e.span,
            });
        }
        ExprKind::PySlice { .. } => unsupported("python-slice", e.span)?,
        ExprKind::Index { .. } => {
            return Err(WalkError::Unsupported {
                what: "index-expression",
                span: e.span,
            });
        }
        ExprKind::IntLit(v) => {
            push_node(nodes, canon, "expr.int", e.span);
            canon.extend_from_slice(b"int");
            canon.push(0);
            stack.push(Task::Int(*v));
        }
        // PLAN-961: the typed literal carries its type word + raw bits in
        // the canonical stream (bit-exact identity for every width). The
        // value task keeps the query lane's i32 narrowing for the
        // cross-reference stream; the canonical bytes keep full width.
        ExprKind::TypedLit { ty, bits } => {
            push_node(nodes, canon, "expr.typed_lit", e.span);
            canon.extend_from_slice(builtin_word_query(ty));
            canon.push(0);
            canon.extend_from_slice(&bits.to_le_bytes());
            stack.push(Task::Int(*bits as i32));
        }
        ExprKind::BoolLit(b) => {
            push_node(nodes, canon, "expr.bool", e.span);
            canon.extend_from_slice(b"bool");
            canon.push(0);
            stack.push(Task::Bool(*b));
        }
        ExprKind::Var(id) => {
            push_node(nodes, canon, "expr.var", e.span);
            canon.extend_from_slice(b"var");
            canon.push(0);
            stack.push(Task::Name(&id.name));
        }
        ExprKind::Call { callee, args } => {
            push_node(nodes, canon, "expr.call", e.span);
            canon.extend_from_slice(b"call");
            canon.push(0);
            canon.extend_from_slice(callee.name.as_bytes());
            canon.push(0);
            canon.extend_from_slice(&(args.len() as u32).to_le_bytes());
            for a in args.iter().rev() {
                stack.push(Task::Arg(a));
            }
        }
        // PLAN-963（T-04）：值实参调用是结构节点——值实参（声明序）进结构
        // 身份/体版本，实参照常递归（否则仅值不同的两个模板体同版本）。
        ExprKind::ConstCall {
            callee,
            types,
            consts,
            args,
        } => {
            push_node(nodes, canon, "expr.const-call", e.span);
            canon.extend_from_slice(b"const-call");
            canon.push(0);
            canon.extend_from_slice(callee.name.as_bytes());
            canon.push(0);
            canonical_instance_arguments(types, consts, canon);
            canon.extend_from_slice(&(args.len() as u32).to_le_bytes());
            for a in args.iter().rev() {
                stack.push(Task::Arg(a));
            }
        }
        ExprKind::Binary { op, lhs, rhs } => {
            push_node(nodes, canon, "expr.binary", e.span);
            canon.extend_from_slice(b"bin");
            canon.push(0);
            canon.extend_from_slice(bin_tag(*op).as_bytes());
            canon.push(0);
            stack.push(Task::Expr(rhs));
            stack.push(Task::Expr(lhs));
        }
        ExprKind::Unary { op, operand } => {
            push_node(nodes, canon, "expr.unary", e.span);
            canon.extend_from_slice(b"un");
            canon.push(0);
            canon.extend_from_slice(unary_tag(*op).as_bytes());
            canon.push(0);
            stack.push(Task::Expr(operand));
        }
        // PLAN-936（T-08）：`#{ e }` 是事实面的一等节点——结构身份含
        // hash 包裹（kind=expr.hash，body 版本随 inner 变化），类型即
        // inner 的类型。
        ExprKind::HashExpr { expr: inner } => {
            push_node(nodes, canon, "expr.hash", e.span);
            canon.extend_from_slice(b"hash:");
            canon.push(0);
            stack.push(Task::Expr(inner));
        }
        // PLAN-963（T-02）：文本字面量 / 记录构造 / 字段读取 / 方法调用是
        // 记录域的值形——结构身份在此登记（事实页的类型供给仍由
        // `PortableTy` 的可移植面决定：标量事实 lane 对记录/文本类型给出
        // 受控拒绝，而不是在这里按表达式种类拒绝）。
        ExprKind::StrLit(v) => {
            push_node(nodes, canon, "expr.str", e.span);
            canon.extend_from_slice(b"str:");
            canon.push(0);
            canon.extend_from_slice(v.as_bytes());
            canon.push(0);
        }
        ExprKind::CtorNamed { ty, fields, .. } => {
            push_node(nodes, canon, "expr.ctor", e.span);
            canon.extend_from_slice(b"ctor:");
            canon.push(0);
            canon.extend_from_slice(ty.name.as_bytes());
            canon.push(0);
            canon.extend_from_slice(&(fields.len() as u32).to_le_bytes());
            for f in fields.iter() {
                canon.extend_from_slice(f.name.name.as_bytes());
                canon.push(0);
            }
            for f in fields.iter().rev() {
                stack.push(Task::Expr(&f.value));
            }
        }
        ExprKind::Field { base, name } => {
            push_node(nodes, canon, "expr.field", e.span);
            canon.extend_from_slice(b"field:");
            canon.push(0);
            canon.extend_from_slice(name.name.as_bytes());
            canon.push(0);
            stack.push(Task::Expr(base));
        }
        ExprKind::MethodCall {
            recv,
            name,
            args,
            instance,
        } => {
            push_node(nodes, canon, "expr.method-call", e.span);
            canon.extend_from_slice(b"method:");
            canon.push(0);
            canon.extend_from_slice(name.name.as_bytes());
            canon.push(0);
            if let Some(explicit) = instance {
                canon.extend_from_slice(b"method-instance\0");
                canonical_instance_arguments(&explicit.types, &explicit.consts, canon);
            }
            canon.extend_from_slice(&(args.len() as u32).to_le_bytes());
            for a in args.iter().rev() {
                let value = match a {
                    Arg::Pos(e) | Arg::MovePos(e) => e,
                    Arg::Named { value, .. } => value,
                };
                stack.push(Task::Expr(value));
            }
            stack.push(Task::Expr(recv));
        }
        ExprKind::CharLit(_) => unsupported("char-literal", e.span)?,
        ExprKind::Method { .. } => unsupported("text-method", e.span)?,
        ExprKind::TypeWordArg(_) => unsupported("type-word-arg", e.span)?,
        ExprKind::CallValue { .. } => unsupported("closure-call", e.span)?,
        ExprKind::MutArg { .. } => unsupported("mut-arg", e.span)?,
        // PLAN-962 (T-08): the view marker.
        ExprKind::ViewArg { .. } => unsupported("view-arg", e.span)?,
        // PLAN-962 (T-08): the grid literal.
        ExprKind::GridLit { .. } => unsupported("grid-literal", e.span)?,
        ExprKind::GenericType { .. } => unsupported("generic-type-receiver", e.span)?,
        ExprKind::Closure { .. } => unsupported("closure-expression", e.span)?,
        // PLAN-964: aggregates-surface forms, named-unsupported here.
        ExprKind::ObjectLit { .. } => unsupported("object-literal", e.span)?,
        ExprKind::NilLit => unsupported("nil-literal", e.span)?,
        ExprKind::TextDisplay(_) => unsupported("text-display", e.span)?,
        ExprKind::Propagate { .. } => unsupported("propagate", e.span)?,
        ExprKind::UnwrapOr { .. } => unsupported("unwrap-or", e.span)?,
        ExprKind::IsExpr { .. } => unsupported("is-expr", e.span)?,
    }
    Ok(())
}

fn unsupported(what: &'static str, span: Span) -> Result<(), WalkError> {
    Err(WalkError::Unsupported { what, span })
}

/// PLAN-961: the canonical type-word bytes for the query walk.
fn builtin_word_query(w: &TypeWord) -> &'static [u8] {
    match w {
        TypeWord::Int | TypeWord::I32 => b"i32",
        TypeWord::Bool => b"bool",
        TypeWord::Str => b"str",
        TypeWord::StrOwned => b"Str",
        TypeWord::Char => b"char",
        TypeWord::Void => b"void",
        TypeWord::I8 => b"i8",
        TypeWord::U8 | TypeWord::Byte => b"u8",
        TypeWord::U32 | TypeWord::Uint => b"u32",
        TypeWord::I64 => b"i64",
        TypeWord::U64 => b"u64",
        TypeWord::Float => b"f32",
        TypeWord::Double | TypeWord::F64 => b"f64",
    }
}

fn bin_tag(op: BinOp) -> &'static str {
    match op {
        BinOp::Add => "+",
        BinOp::Sub => "-",
        BinOp::Mul => "*",
        BinOp::Div => "/",
        BinOp::Rem => "%",
        // PLAN-961: bit-op canonical tags.
        BinOp::BitAnd => "&",
        BinOp::BitOr => "|",
        BinOp::BitXor => "^",
        BinOp::Lt => "<",
        BinOp::Le => "<=",
        BinOp::Gt => ">",
        BinOp::Ge => ">=",
        BinOp::Eq => "==",
        BinOp::Ne => "!=",
        BinOp::And => "&&",
        BinOp::Or => "||",
        BinOp::NullCoalesce => "??",
    }
}

fn unary_tag(op: UnaryOp) -> &'static str {
    match op {
        UnaryOp::Neg => "-",
        UnaryOp::Not => "!",
    }
}

fn canonical_instance_arguments(
    types: &[ace_core::source::ast::TypeAnn],
    consts: &[ace_core::source::ast::ConstArgUse],
    canon: &mut Vec<u8>,
) {
    if types.is_empty() {
        canon.extend_from_slice(&(consts.len() as u32).to_le_bytes());
        for c in consts {
            canon.extend_from_slice(&c.value.to_le_bytes());
        }
    } else {
        canon.extend_from_slice(b"explicit-types\0");
        canon.extend_from_slice(&((types.len() + consts.len()) as u32).to_le_bytes());
        let mut values = consts.iter().peekable();
        for ty in types {
            while values.peek().is_some_and(|c| c.span.start < ty.span.start) {
                canon.push(b'v');
                canon.extend_from_slice(&values.next().unwrap().value.to_le_bytes());
            }
            canon.push(b't');
            crate::ident::type_canonical(ty, canon);
        }
        for c in values {
            canon.push(b'v');
            canon.extend_from_slice(&c.value.to_le_bytes());
        }
    }
}
