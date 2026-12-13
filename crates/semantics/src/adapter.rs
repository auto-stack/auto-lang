//! Read-only ac-core AST adapter (PLAN-796 §5.2) — feature `core-ast`.
//!
//! Projects the existing ac-core PUBLIC AST (parsed by
//! `parse_program_with`) into the neutral [`SemaInput`] model, and
//! exposes the OLD pipeline verdict (resolve + typecheck) for
//! differential cross-checks. The projection is READ-ONLY: this crate
//! never rewrites the parser, never calls the old typecheck and relabels
//! its output as new inference — the two run independently and results
//! are compared by tests.
//!
//! Constructions outside the limited inference surface (text methods,
//! records in value position, named-construction, field paths in
//! assignment targets…) project to explicit `Unsupported` nodes so the
//! solver reports `unsupported-construct` — never a silent mistype.
//! Named call arguments are mapped to positional form here (argument
//! NAME→POSITION mapping is a frontend concern; inference checks types).

use crate::input::{
    Ann, BinOpKind, InputArg, InputBlock, InputExpr, InputExprKind, InputFn, InputRecord,
    InputStmt, SemaInput, Span,
};
#[cfg(feature = "core-ast")]
use ace_core::source::ast as core_ast;
#[cfg(feature = "core-ast")]
use ace_core::source::SourceProfile;

/// Typed language load failure (F-796-R6-07): a PARSE diagnostic is a
/// language verdict (typed code/message, judged against the case
/// oracle), never an infrastructure error. Projection failures remain
/// infrastructure.
#[cfg(feature = "core-ast")]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LanguageDiagnostic {
    Parse { code: String, message: String },
    Projection(String),
}

/// Parse `.at` source under a profile and project it into the neutral
/// input model. A parse diagnostic is surfaced as a TYPED language
/// error; the probe never invents a partial program.
#[cfg(feature = "core-ast")]
pub fn parse_into_input_typed(
    src: &str,
    package: &str,
    module: &str,
    profile: SourceProfile,
) -> Result<SemaInput, LanguageDiagnostic> {
    let prog = ace_core::source::parse_program_with(src, profile).map_err(|d| {
        LanguageDiagnostic::Parse {
            code: d.code,
            message: d.message,
        }
    })?;
    let mut input = project(&prog, package, module).map_err(LanguageDiagnostic::Projection)?;
    input.source_fp =
        ace_semantics_contract::identity::domain_hash("ac796/source-fp/v1", &[src.as_bytes()]);
    Ok(input)
}

/// Back-compat string form used by library/bin callers.
#[cfg(feature = "core-ast")]
pub fn parse_into_input(
    src: &str,
    package: &str,
    module: &str,
    profile: SourceProfile,
) -> Result<SemaInput, String> {
    parse_into_input_typed(src, package, module, profile).map_err(|e| match e {
        LanguageDiagnostic::Parse { code, message } => format!("parse: {} ({})", message, code),
        LanguageDiagnostic::Projection(m) => m,
    })
}

/// The old pipeline's verdict for differential cross-checks: accept iff
/// resolve AND typecheck both pass; on accept, the resolved local
/// binding types come back for fact comparison.
#[cfg(feature = "core-ast")]
pub fn old_pipeline_verdict(src: &str, profile: SourceProfile) -> OldVerdict {
    let prog = match ace_core::source::parse_program_with(src, profile) {
        Ok(p) => p,
        Err(d) => return OldVerdict::Rejected(format!("parse: {}", d.message)),
    };
    let resolved = match ace_core::source::resolve_with(&prog, &[], profile) {
        Ok(r) => r,
        Err(diags) => return OldVerdict::Rejected(format!("resolve: {}", diags[0].message)),
    };
    match ace_core::source::typecheck_with(&resolved, profile) {
        Ok(()) => OldVerdict::Accepted(Box::new(OldFacts {
            fns: resolved
                .fns
                .iter()
                .map(|f| OldFn {
                    name: f.name.clone(),
                    params: f
                        .param_names
                        .iter()
                        .map(|n| n.clone())
                        .zip(f.params.iter().map(vt_name))
                        .collect(),
                    result: vt_name(&f.result),
                    locals: f
                        .locals
                        .iter()
                        .map(|l| (l.name.clone(), vt_name(&l.vt)))
                        .collect(),
                })
                .collect(),
        })),
        Err(diags) => OldVerdict::Rejected(format!("typecheck: {}", diags[0].message)),
    }
}

fn vt_name(v: &ace_core::source::resolve::VT) -> &'static str {
    use ace_core::source::resolve::VT;
    match v {
        VT::I32 => "i32",
        // PLAN-1356: fixed-length array surface.
        VT::Array(_) => "array",
        // PLAN-962: the tuple surface is outside this inference profile.
        VT::Tuple(_) => "tuple",
        // PLAN-961: the numeric surface is outside this inference
        // profile's value set — a distinct label, never a silent i32.
        VT::I8 | VT::U8 | VT::U32 | VT::I64 | VT::U64 | VT::F32 | VT::F64 => "numeric",
        // PLAN-968: scheduler handles/futures are outside this inference
        // profile (distinct label, never a silent i32).
        VT::Task(_) | VT::TaskRef(_) | VT::Future(_) | VT::Deferred(_) => "scheduler",
        VT::Bool => "bool",
        VT::Str | VT::StrOwned | VT::Char => "text",
        VT::Rec(_) => "record",
        // PLAN-862: Unit is a result-only type; the semantic adapter has no
        // unit value channel, so it is reported as its own name (never
        // folded into "i32").
        VT::Unit => "unit",
        // PLAN-864: collections composites are outside this adapter's
        // limited inference surface; they report their own kind names.
        VT::List(_) => "list",
        VT::Variant(_) => "variant",
        // PLAN-865: preserve the old pipeline function type identity.
        VT::Function(_) => "function",
        // PLAN-964: object/nil are outside this adapter's limited
        // inference surface (aggregates belongs to the new pipeline).
        VT::Object(_) => "object",
        VT::Nil => "nil",
        VT::Dyn => "dyn",
        VT::ExternHandle(_) => "extern_handle",
    }
}

/// Outcome of the old pipeline on one source.
#[cfg(feature = "core-ast")]
#[derive(Debug)]
pub enum OldVerdict {
    Accepted(Box<OldFacts>),
    Rejected(String),
}

#[cfg(feature = "core-ast")]
#[derive(Debug)]
pub struct OldFacts {
    pub fns: Vec<OldFn>,
}

#[cfg(feature = "core-ast")]
#[derive(Debug)]
pub struct OldFn {
    pub name: String,
    pub params: Vec<(String, &'static str)>,
    pub result: &'static str,
    /// (name, type) per local in registration order.
    pub locals: Vec<(String, &'static str)>,
}

#[cfg(feature = "core-ast")]
pub fn project(prog: &core_ast::Program, package: &str, module: &str) -> Result<SemaInput, String> {
    let mut fns = Vec::new();
    let mut records = Vec::new();
    for item in &prog.items {
        match item {
            core_ast::Item::Fn(f) => fns.push(project_fn(f)?),
            // PLAN-864: enum declarations project nothing here (no
            // functions; the sema input has no variant record shape).
            core_ast::Item::Enum(_) => {}
            // PLAN-960: module globals are not functions; their accessor
            // pseudo-signatures live in the resolver, not the fn summary.
            core_ast::Item::Const(_) | core_ast::Item::Store(_) => {}
            // PLAN-967 F0 / PLAN-1307: the import / extern handle declarations project nothing.
            core_ast::Item::UseRs(_) => {}
            core_ast::Item::UsePy(_) => {}
            core_ast::Item::ExternType(_) => {}
            // PLAN-968: task declarations desugar before this projection
            // on the scheduler face; nothing to project here.
            core_ast::Item::Task(_) => {}
            // PLAN-1095: node declarations project nothing (domain facts).
            core_ast::Item::Node(_) => {}
            core_ast::Item::Type(t) => {
                records.push(InputRecord {
                    name: t.name.name.clone(),
                    fields: t
                        .fields
                        .iter()
                        .map(|fd| Ok::<_, String>((fd.name.name.clone(), ann_of(&fd.ty)?)))
                        .collect::<Result<Vec<_>, _>>()?,
                    methods: t
                        .methods
                        .iter()
                        .map(project_fn)
                        .collect::<Result<Vec<_>, _>>()?,
                });
            }
        }
    }
    Ok(SemaInput {
        external_signatures: Vec::new(),
        package: package.into(),
        module: module.into(),
        fns,
        records,
        source_fp: String::new(),
    })
}

fn project_fn(f: &core_ast::FnItem) -> Result<InputFn, String> {
    let tps: Vec<String> = f
        .type_params
        .iter()
        .filter(|t| t.kind == core_ast::TypeParamKind::Type)
        .map(|t| t.name.name.clone())
        .collect();
    // PLAN-963（T-04）：值参数只带名字（声明类型 u32 已在投影核验）。
    let cps: Vec<crate::input::ConstParam> = f
        .type_params
        .iter()
        .filter(|t| t.kind == core_ast::TypeParamKind::Const)
        .map(|t| crate::input::ConstParam {
            name: t.name.name.clone(),
        })
        .collect();
    Ok(InputFn {
        name: f.name.name.clone(),
        type_params: tps.clone(),
        const_params: cps,
        params: f
            .params
            .iter()
            .map(|p| Ok::<_, String>((p.name.name.clone(), ann_of_tp(&p.ty, &tps)?)))
            .collect::<Result<Vec<_>, _>>()?,
        ret: ann_of_tp(&f.ret, &tps)?,
        body: project_block(&f.body)?,
    })
}

/// PLAN-935 (T-04): `ann_of` with the enclosing fn's declared type params —
/// a `TyVar` spelling that names one of them projects as `Ann::TyParam(i)`.
fn ann_of_tp(a: &core_ast::TypeAnn, tps: &[String]) -> Result<Ann, String> {
    if let core_ast::TypeRef::TyVar(id) = &a.kind {
        if let Some(i) = tps.iter().position(|t| *t == id.name) {
            return Ok(Ann::TyParam(i as u16));
        }
        return Err(format!(
            "type parameter `{}` is not declared by this fn",
            id.name
        ));
    }
    ann_of(a)
}

/// PLAN-934 SQ-A: BODY-SCOPED projection — the single-body lazy input of
/// the ordinary-source query layer.
///
/// The target function is projected with its REAL body; every other
/// function contributes only its signature with an EMPTY body, so an
/// unrelated body is never materialised and the caller never has to clone
/// or rebuild the program to get one body's input. Records keep their
/// field order and signature-only methods (the scalar query surface does
/// not consume them).
///
/// This is an input-builder extension, not a second solver: the same
/// [`crate::infer::InferSession`] runs over the result.
#[cfg(feature = "core-ast")]
pub fn project_body_scoped(
    prog: &core_ast::Program,
    target: &str,
    package: &str,
    module: &str,
) -> Result<SemaInput, String> {
    project_body_scoped_with_caps(prog, target, package, module, &[])
}

/// PLAN-934 T-08: the body-scoped input for a caller who provided
/// CAPABILITIES.
///
/// Capability-provided intrinsics (`mark_a`/`mark_b` under
/// `hir.test.trace.v1`) are real callees of a body: without their
/// signatures the solver reports `unknown-name` on a program the core
/// frontend accepts. They are injected as signature-only functions when
/// the capability is present and the module does not shadow the name (a
/// user declaration always wins, exactly as core resolves it).
#[cfg(feature = "core-ast")]
pub fn project_body_scoped_with_caps(
    prog: &core_ast::Program,
    target: &str,
    package: &str,
    module: &str,
    capabilities: &[String],
) -> Result<SemaInput, String> {
    let mut fns = Vec::new();
    let mut records = Vec::new();
    for item in &prog.items {
        match item {
            core_ast::Item::Fn(f) => fns.push(project_fn_scoped(f, target)?),
            core_ast::Item::Enum(_) => {}
            // PLAN-960: module globals are not functions; their accessor
            // pseudo-signatures live in the resolver, not the fn summary.
            core_ast::Item::Const(_) | core_ast::Item::Store(_) => {}
            // PLAN-967 F0 / PLAN-1307: the import / extern handle declarations project nothing.
            core_ast::Item::UseRs(_) => {}
            core_ast::Item::UsePy(_) => {}
            core_ast::Item::ExternType(_) => {}
            // PLAN-968: task declarations desugar before this projection
            // on the scheduler face; nothing to project here.
            core_ast::Item::Task(_) => {}
            // PLAN-1095: node declarations project nothing (domain facts).
            core_ast::Item::Node(_) => {}
            core_ast::Item::Type(t) => {
                records.push(InputRecord {
                    name: t.name.name.clone(),
                    fields: t
                        .fields
                        .iter()
                        .map(|fd| Ok::<_, String>((fd.name.name.clone(), ann_of(&fd.ty)?)))
                        .collect::<Result<Vec<_>, _>>()?,
                    methods: t
                        .methods
                        .iter()
                        .map(|m| project_fn_scoped(m, target))
                        .collect::<Result<Vec<_>, _>>()?,
                });
            }
        }
    }
    // Capability intrinsics: signature-only entries, no body.  The name set
    // matches core's closed intrinsic registry; a source function of the
    // same name shadows the intrinsic (core resolves user names first).
    if capabilities
        .iter()
        .any(|c| c == ace_core::source::TRACE_CAPABILITY)
    {
        for name in ["mark_a", "mark_b"] {
            if ace_core::source::trace_intrinsic(name).is_none() {
                continue;
            }
            if fns.iter().any(|f| f.name == name) {
                continue;
            }
            fns.push(InputFn {
                name: name.to_string(),
                params: Vec::new(),
                ret: Ann::I32,
                type_params: Vec::new(),
                const_params: Vec::new(),
                body: InputBlock { stmts: Vec::new() },
            });
        }
    }
    Ok(SemaInput {
        external_signatures: Vec::new(),
        package: package.into(),
        module: module.into(),
        fns,
        records,
        source_fp: String::new(),
    })
}

#[cfg(feature = "core-ast")]
fn project_fn_scoped(f: &core_ast::FnItem, target: &str) -> Result<InputFn, String> {
    let tps: Vec<String> = f
        .type_params
        .iter()
        .filter(|t| t.kind == core_ast::TypeParamKind::Type)
        .map(|t| t.name.name.clone())
        .collect();
    let cps: Vec<crate::input::ConstParam> = f
        .type_params
        .iter()
        .filter(|t| t.kind == core_ast::TypeParamKind::Const)
        .map(|t| crate::input::ConstParam {
            name: t.name.name.clone(),
        })
        .collect();
    // PLAN-935 (T-04): a TEMPLATE contributes its signature (with
    // `Ann::TyParam` positions) and never a body — a template body is only
    // ever checked as one of its concrete instances (plan §5.1).
    // PLAN-963（T-04）：只要带声明参数（类型或值）就是模板。
    let is_template = !tps.is_empty() || !cps.is_empty();
    Ok(InputFn {
        name: f.name.name.clone(),
        type_params: tps.clone(),
        const_params: cps,
        params: f
            .params
            .iter()
            .map(|p| Ok::<_, String>((p.name.name.clone(), ann_of_tp(&p.ty, &tps)?)))
            .collect::<Result<Vec<_>, _>>()?,
        ret: ann_of_tp(&f.ret, &tps)?,
        body: if f.name.name == target && !is_template {
            project_block(&f.body)?
        } else {
            InputBlock { stmts: Vec::new() }
        },
    })
}

fn ann_of(a: &core_ast::TypeAnn) -> Result<Ann, String> {
    match &a.kind {
        // PLAN-1080：Inferred 是 Auto 面补全遍前置标记，query 面不消费
        //（具名拒，不猜类型）。
        core_ast::TypeRef::Inferred => Err("inferred-annotation".to_string()),
        // PLAN-962: tuple types are outside the query surface (named).
        core_ast::TypeRef::Tuple(_) => Err("tuple-type".to_string()),
        // PLAN-1356: fixed-length arrays are outside the query surface (named).
        core_ast::TypeRef::FixedArr { .. } => Err("fixed-array-type".to_string()),
        core_ast::TypeRef::Builtin(w) => Ok(match w {
            core_ast::TypeWord::Int | core_ast::TypeWord::I32 => Ann::I32,
            core_ast::TypeWord::Bool => Ann::Bool,
            // text/char annotations are outside the limited profile
            // PLAN-961: numeric annotations are outside the limited
            // inference profile (controlled rejection by name).
            core_ast::TypeWord::I8
            | core_ast::TypeWord::U8
            | core_ast::TypeWord::Byte
            | core_ast::TypeWord::Uint
            | core_ast::TypeWord::U32
            | core_ast::TypeWord::I64
            | core_ast::TypeWord::U64
            | core_ast::TypeWord::Float
            | core_ast::TypeWord::Double
            | core_ast::TypeWord::F64 => Ann::Unsupported("numeric-annotation"),
            core_ast::TypeWord::Str | core_ast::TypeWord::StrOwned => Ann::Text,
            // PLAN-963（T-02）：char 仍是文本面之外的字符面（具名拒）。
            core_ast::TypeWord::Char => Ann::Unsupported("text-annotation"),
            // PLAN-862: the Unit result word is outside this adapter's
            // annotation model (it is a RESULT type, not a value type).
            core_ast::TypeWord::Void => Ann::Unsupported("unit-annotation"),
        }),
        core_ast::TypeRef::Record(ident) => Ok(Ann::Record(record_static(&ident.name)?)),
        // PLAN-935 (T-04): plain `ann_of` has no type-parameter context — a
        // TyVar here is outside any template signature (the instances layer
        // maps declared parameters through `ann_of_tp` before this). Surface
        // the spelling, never widen to a concrete/record.
        core_ast::TypeRef::TyVar(_) => Ok(Ann::Unsupported("type-parameter")),
        // PLAN-865: the closures profile adds this AST type, but the limited semantic model does not.
        core_ast::TypeRef::Function { .. } => Ok(Ann::Unsupported("closure-function-type")),
        // PLAN-864: the collections type grammar (?T / Name<..>) is outside
        // this adapter's annotation model.
        core_ast::TypeRef::Optional(_)
        | core_ast::TypeRef::Generic { .. }
        | core_ast::TypeRef::ResultBang(_)
        | core_ast::TypeRef::Stream(_) => Ok(Ann::Unsupported("collections-type-annotation")),
    }
}

fn record_static(name: &str) -> Result<&'static str, String> {
    match name {
        "Pair" => Ok("Pair"),
        "Node" => Ok("Node"),
        "List" => Ok("List"),
        "Tree" => Ok("Tree"),
        "Cell" => Ok("Cell"),
        "Outer" => Ok("Outer"),
        "Inner" => Ok("Inner"),
        other => registered(other),
    }
}

/// BOUNDED registry for dynamically-named records (F-796-R4-08): a
/// fixed-capacity intern table replaces unbounded `Box::leak` — the
/// residency is accounted and a table overflow is a controlled error,
/// not silent process-lifetime growth.
fn registered(name: &str) -> Result<&'static str, String> {
    use std::collections::BTreeSet;
    use std::sync::Mutex;
    const MAX_INTERNED: usize = 8192;
    static TABLE: Mutex<Option<BTreeSet<&'static str>>> = Mutex::new(None);
    let mut guard = TABLE.lock().map_err(|_| "intern table poisoned")?;
    let table = guard.get_or_insert_with(BTreeSet::new);
    if let Some(s) = table.get(name) {
        return Ok(s);
    }
    if table.len() >= MAX_INTERNED {
        return Err(format!(
            "record name registry full ({} entries) — refusing unbounded residency",
            MAX_INTERNED
        ));
    }
    let leaked: &'static str = Box::leak(name.to_string().into_boxed_str());
    table.insert(leaked);
    Ok(leaked)
}

fn project_block(b: &core_ast::Block) -> Result<InputBlock, String> {
    Ok(InputBlock {
        stmts: b
            .stmts
            .iter()
            .map(project_stmt)
            .collect::<Result<Vec<_>, _>>()?,
    })
}

fn project_stmt(s: &core_ast::Stmt) -> Result<InputStmt, String> {
    Ok(match s {
        core_ast::Stmt::Let {
            name,
            ann,
            mutable,
            value,
            span: sp,
            ..
        } => InputStmt::Let {
            name: name.name.clone(),
            ann: ann
                .as_ref()
                .map(ann_of)
                .transpose()?
                .unwrap_or(Ann::Inferred),
            mutable: *mutable,
            value: project_expr(&value),
            span: Span::new(sp.start as u32, sp.end as u32),
        },
        core_ast::Stmt::VarUninit { .. } => {
            return Err("uninitialized var is unsupported in this semantic profile".to_string());
        }
        core_ast::Stmt::Assign {
            target,
            value,
            span: sp,
        } => InputStmt::Assign {
            target: target.base.name.clone(),
            path: target.path.iter().map(|p| p.name.clone()).collect(),
            value: project_expr(&value),
            span: Span::new(sp.start as u32, sp.end as u32),
        },
        // PLAN-962: an index assign is an aggregates-surface effect —
        // named-unsupported on the query surface.
        core_ast::Stmt::IndexAssign(_) => return Err("index-assign statement".to_string()),
        // PLAN-1082: a place-chain assign is an aggregates-surface effect —
        // named-unsupported on the query surface.
        core_ast::Stmt::PlaceAssign(_) => return Err("place-assign statement".to_string()),
        // PLAN-962: tuple destructuring likewise.
        core_ast::Stmt::LetDestruct { .. } => return Err("let-destructure statement".to_string()),
        // PLAN-962 (T-08): hold — aggregates-surface form.
        core_ast::Stmt::Hold { .. } => return Err("hold statement".to_string()),
        core_ast::Stmt::Return { value, span: sp } => InputStmt::Return {
            value: project_expr(&value),
            span: Span::new(sp.start as u32, sp.end as u32),
        },
        core_ast::Stmt::If {
            cond,
            then,
            els,
            span: sp,
        } => InputStmt::If {
            cond: project_expr(&cond),
            then: project_block(&then)?,
            els: els.as_ref().map(project_block).transpose()?,
            span: Span::new(sp.start as u32, sp.end as u32),
        },
        core_ast::Stmt::While {
            cond,
            body,
            span: sp,
        } => InputStmt::While {
            cond: project_expr(&cond),
            body: project_block(&body)?,
            span: Span::new(sp.start as u32, sp.end as u32),
        },
        core_ast::Stmt::Loop { body, span: sp } => InputStmt::Loop {
            body: project_block(&body)?,
            span: Span::new(sp.start as u32, sp.end as u32),
        },
        core_ast::Stmt::Break { span: sp } => InputStmt::Break {
            span: Span::new(sp.start as u32, sp.end as u32),
        },
        core_ast::Stmt::Continue { span: sp } => InputStmt::Continue {
            span: Span::new(sp.start as u32, sp.end as u32),
        },
        // PLAN-862: an expression statement only exists as the entry-unit
        // script tail, which has no projection into this restricted
        // inference surface — a controlled rejection, never a silent drop.
        core_ast::Stmt::ExprStmt { .. } => {
            return Err(
                "expression statement (entry-unit script tail) is outside this adapter".into(),
            )
        }
        // PLAN-864: the collections statements are outside this limited
        // inference surface — controlled rejections, never silent drops.
        core_ast::Stmt::IsMatch { span, .. } => {
            let _ = span;
            return Err("`is` dispatch is outside this adapter's inference surface".into());
        }
        core_ast::Stmt::ForIn { span, .. }
        | core_ast::Stmt::AggIsMatch { span, .. }
        | core_ast::Stmt::Try { span, .. }
        | core_ast::Stmt::Yield { span, .. }
        | core_ast::Stmt::With { span, .. } => {
            let _ = span;
            return Err("aggregates control/generator statement is outside this adapter's inference surface".into());
        }
        // PLAN-1081：嵌套 fn 项（Auto 面）是独立函数单元，不在本受限
        // 推断面内——受控拒，不静默丢。
        core_ast::Stmt::NestedFn { .. } => {
            return Err("nested fn item is outside this adapter's inference surface".into());
        }
        // PLAN-966（T-02）：语句级 CT 必须在装配期折叠；到达语义适配即受控
        // 拒绝（不静默当普通语句）。
        core_ast::Stmt::HashIf { span, .. }
        | core_ast::Stmt::HashFor { span, .. }
        | core_ast::Stmt::HashIs { span, .. } => {
            let _ = span;
            return Err(
                "a compile-time statement reached semantic adaptation without being folded".into(),
            );
        }
    })
}

fn project_arg(a: &core_ast::Arg) -> Option<InputArg> {
    match a {
        core_ast::Arg::Pos(e) | core_ast::Arg::MovePos(e) => Some(InputArg::pos(project_expr(e))),
        // PLAN-934 T-04: a named argument keeps BOTH facts the semantic
        // layer needs — its parameter name (binding) and its position in
        // the argument list (source evaluation order).
        core_ast::Arg::Named { name, value, .. } => {
            Some(InputArg::named(name.name.clone(), project_expr(value)))
        }
    }
}

fn project_expr(e: &core_ast::Expr) -> InputExpr {
    let span = Span::new(e.span.start as u32, e.span.end as u32);
    let kind = match &e.kind {
        core_ast::ExprKind::IntLit(v) => InputExprKind::IntLit(*v),
        // PLAN-961: the typed literal is outside this profile (named).
        core_ast::ExprKind::TypedLit { .. } => InputExprKind::Unsupported {
            what: "typed-numeric-literal",
        },
        // PLAN-962: a range is only a for-in iterable, never a value
        // expression on the query surface (named rejection).
        core_ast::ExprKind::Range { .. } => InputExprKind::Unsupported {
            what: "range-expression",
        },
        // PLAN-968: await/go are scheduler-surface forms, desugared
        // before any query projection (named rejection if one escapes).
        core_ast::ExprKind::Await(_) => InputExprKind::Unsupported {
            what: "await-expression",
        },
        core_ast::ExprKind::Go(_) => InputExprKind::Unsupported {
            what: "go-expression",
        },
        // PLAN-117（U05 029 真语料）：if 表达式是 AGE 作者面操作数形式，
        // 查询面（named）不承载——显式拒（若泄漏即诊断）。
        core_ast::ExprKind::If { .. } => InputExprKind::Unsupported {
            what: "if-expression",
        },
        // PLAN-962: literals/index reads are aggregates-surface forms,
        // named-unsupported on the query surface.
        core_ast::ExprKind::ArrayLit(_) | core_ast::ExprKind::ArrayConditionalElem { .. } => {
            InputExprKind::Unsupported {
                what: "array-literal",
            }
        }
        // PLAN-962 (T-08): the grid literal.
        core_ast::ExprKind::GridLit { .. } => InputExprKind::Unsupported {
            what: "grid-literal",
        },
        core_ast::ExprKind::TupleLit(_) => InputExprKind::Unsupported {
            what: "tuple-literal",
        },
        core_ast::ExprKind::Index { .. } => InputExprKind::Unsupported {
            what: "index-expression",
        },
        core_ast::ExprKind::PySlice { .. } => InputExprKind::Unsupported {
            what: "python-slice",
        },
        core_ast::ExprKind::BoolLit(v) => InputExprKind::BoolLit(*v),
        core_ast::ExprKind::Var(v) => InputExprKind::Var(v.name.clone()),
        core_ast::ExprKind::Call { callee, args } => InputExprKind::Call {
            callee: callee.name.clone(),
            args: args.iter().filter_map(project_arg).collect(),
        },
        // PLAN-963（T-04）：值实参调用——值按声明序进需求（进实例身份）。
        core_ast::ExprKind::ConstCall { types, .. } if !types.is_empty() => {
            InputExprKind::Unsupported { what: "explicit-type-arguments" }
        }
        core_ast::ExprKind::ConstCall {
            callee,
            consts,
            args,
            ..
        } => InputExprKind::ConstCall {
            callee: callee.name.clone(),
            consts: consts.iter().map(|c| c.value as u32).collect(),
            args: args.iter().filter_map(project_arg).collect(),
        },
        // PLAN-865: preserve indirect calls as unsupported instead of treating them as named calls.
        core_ast::ExprKind::CallValue { .. } => InputExprKind::Unsupported {
            what: "closure-call",
        },
        core_ast::ExprKind::Binary { op, lhs, rhs } => {
            // PLAN-961: bit ops are outside this profile — a named
            // unsupported construct, never a silent arithmetic mapping.
            if matches!(
                op,
                core_ast::BinOp::BitAnd | core_ast::BinOp::BitOr | core_ast::BinOp::BitXor
            ) {
                InputExprKind::Unsupported {
                    what: "bit-operation",
                }
            } else {
                InputExprKind::Binary {
                    op: binop(*op),
                    lhs: Box::new(project_expr(&lhs)),
                    rhs: Box::new(project_expr(&rhs)),
                }
            }
        }
        core_ast::ExprKind::Unary { op, operand } => InputExprKind::Unary {
            neg: matches!(op, core_ast::UnaryOp::Neg),
            operand: Box::new(project_expr(&operand)),
        },
        // -- outside the limited inference surface: explicit unsupported --
        // PLAN-936（T-08）：`#{ e }` 对推理透明——其类型就是 inner 的类型
        //（服务/回灌是 CT 车道的事；事实面只管类型）。
        core_ast::ExprKind::HashExpr { expr } => {
            // 对推理透明：投影 inner 的结构（hash 的类型=inner 的类型）；
            // InputExpr 携 Drop，逐段克隆而非移动。
            let inner = project_expr(expr);
            inner.kind.clone()
        }
        // PLAN-963（T-02）：文本字面量/字段读取/方法调用/记录构造是记录域的
        // 值形——泛型实参可为文本与聚合，故它们进入推理输入（此前具名拒）。
        core_ast::ExprKind::StrLit(v) => InputExprKind::StrLit(v.clone()),
        core_ast::ExprKind::CharLit(_) => InputExprKind::Unsupported {
            what: "char-literal",
        },
        core_ast::ExprKind::Method { .. } => InputExprKind::Unsupported {
            what: "text-method",
        },
        core_ast::ExprKind::TypeWordArg(_) => InputExprKind::Unsupported {
            what: "type-word-arg",
        },
        core_ast::ExprKind::CtorNamed { ty, fields, .. } => match record_static(&ty.name) {
            Ok(name) => InputExprKind::Ctor {
                name,
                fields: fields
                    .iter()
                    .map(|f| InputArg::named(f.name.name.clone(), project_expr(&f.value)))
                    .collect(),
            },
            // 具名拒（登记表满）：构造名无法化为求解域键。
            Err(_) => InputExprKind::Unsupported {
                what: "record-name-registry",
            },
        },
        core_ast::ExprKind::Field { base, name } => InputExprKind::Field {
            base: Box::new(project_expr(base)),
            name: name.name.clone(),
        },
        core_ast::ExprKind::MethodCall {
            instance: Some(_), ..
        } => InputExprKind::Unsupported {
            what: "explicit-method-instance",
        },
        core_ast::ExprKind::MethodCall {
            recv,
            name,
            args,
            instance: None,
        } => InputExprKind::MethodCall {
            recv: Box::new(project_expr(recv)),
            name: name.name.clone(),
            args: args.iter().filter_map(project_arg).collect(),
        },
        core_ast::ExprKind::MutArg { .. } => InputExprKind::Unsupported { what: "mut-arg" },
        // PLAN-962 (T-08): the view marker.
        core_ast::ExprKind::ViewArg { .. } => InputExprKind::Unsupported { what: "view-arg" },
        // PLAN-864: a generic type receiver (List<T>.new()) is outside the
        // limited inference surface.
        // PLAN-865: lambda values are outside the adapter limited semantic profile.
        core_ast::ExprKind::Closure { .. } => InputExprKind::Unsupported {
            what: "closure-expression",
        },
        core_ast::ExprKind::GenericType { .. } => InputExprKind::Unsupported {
            what: "generic-type-receiver",
        },
        // PLAN-964: object literals / nil / text-display are aggregates-
        // surface forms, named-unsupported on the query surface.
        core_ast::ExprKind::ObjectLit { .. } => InputExprKind::Unsupported {
            what: "object-literal",
        },
        core_ast::ExprKind::NilLit => InputExprKind::Unsupported {
            what: "nil-literal",
        },
        core_ast::ExprKind::TextDisplay(_)
        | core_ast::ExprKind::Propagate { .. }
        | core_ast::ExprKind::UnwrapOr { .. }
        | core_ast::ExprKind::IsExpr { .. } => InputExprKind::Unsupported {
            what: "text-display",
        },
    };
    InputExpr { kind, span }
}

fn binop(op: core_ast::BinOp) -> BinOpKind {
    use core_ast::BinOp as B;
    match op {
        B::Add => BinOpKind::Add,
        B::Sub => BinOpKind::Sub,
        B::Mul => BinOpKind::Mul,
        B::Div => BinOpKind::Div,
        B::Rem => BinOpKind::Rem,
        // Unreachable: the Binary arm above intercepts bit ops first.
        B::BitAnd | B::BitOr | B::BitXor => BinOpKind::Lt,
        B::Lt => BinOpKind::Lt,
        B::Le => BinOpKind::Le,
        B::Gt => BinOpKind::Gt,
        B::Ge => BinOpKind::Ge,
        B::Eq => BinOpKind::Eq,
        B::Ne => BinOpKind::Ne,
        B::And => BinOpKind::And,
        B::Or => BinOpKind::Or,
        B::NullCoalesce => BinOpKind::Or,
    }
}

#[cfg(test)]
mod tests {
    use super::parse_into_input_typed;
    use crate::infer::{InferOutcome, InferSession};
    use crate::input::{Ann, InputExpr, InputExprKind, InputFn, InputStmt};
    use ace_core::source::SourceProfile;

    fn only_return_value(function: &InputFn) -> &InputExpr {
        match function.body.stmts.as_slice() {
            [InputStmt::Return { value, .. }] => value,
            other => panic!(
                "expected one return statement, got {} statements",
                other.len()
            ),
        }
    }

    #[test]
    fn closure_ast_forms_remain_explicitly_unsupported_in_limited_sema_adapter() {
        let source = "fn apply(f fn(int) -> int, value int) int { return (f)(value) } fn make() fn(int) -> int { return (n int) => n + 1 }";
        let input = parse_into_input_typed(
            source,
            "closure-boundary",
            "adapter",
            SourceProfile::Closures,
        )
        .expect("closure-profile source parses and projects");

        let apply = input.lookup_fn("apply").expect("apply function");
        assert_eq!(apply.params[0].1, Ann::Unsupported("closure-function-type"));
        assert_eq!(apply.params[1].1, Ann::I32);
        assert!(matches!(
            &only_return_value(apply).kind,
            InputExprKind::Unsupported { what } if *what == "closure-call"
        ));

        let make = input.lookup_fn("make").expect("make function");
        assert_eq!(make.ret, Ann::Unsupported("closure-function-type"));
        assert!(matches!(
            &only_return_value(make).kind,
            InputExprKind::Unsupported { what } if *what == "closure-expression"
        ));

        for name in ["apply", "make"] {
            let mut session = InferSession::new(&input);
            match session.infer_function(name) {
                InferOutcome::Diags(summary) => assert!(summary
                    .facts
                    .diagnostics
                    .iter()
                    .any(|diagnostic| diagnostic.code == "unsupported-construct")),
                other => panic!("{name} must fail closed, got {other:?}"),
            }
        }

        let old = super::old_pipeline_verdict(
            "fn apply(f fn(int) -> int, value int) int { return (f)(value) } fn main() int { return 42 }",
            SourceProfile::Closures,
        );
        match old {
            super::OldVerdict::Accepted(facts) => assert!(facts.fns.iter().any(|function| {
                function.name == "apply"
                    && function
                        .params
                        .iter()
                        .any(|(name, ty)| name == "f" && *ty == "function")
            })),
            super::OldVerdict::Rejected(reason) => {
                panic!("the prior pipeline should retain its function parameter path: {reason}")
            }
        }
        let legacy = parse_into_input_typed(
            "fn main() int { let answer = 40 + 2; return answer }",
            "legacy-control",
            "adapter",
            SourceProfile::Scalar,
        )
        .expect("legacy scalar source remains supported");
        let mut session = InferSession::new(&legacy);
        match session.infer_function("main") {
            InferOutcome::Ok(summary) => assert!(summary.facts.diagnostics.is_empty()),
            other => panic!("legacy scalar control must remain accepted, got {other:?}"),
        }
    }
}
