//! M2-A (`Aggregates` profile) control-flow, error propagation, and generator
//! lowering helpers inside `source::resolve` (PLAN-965).

use std::collections::{BTreeMap, BTreeSet};

use super::*;

pub(super) const FOREIGN_INDEX_SENTINEL: usize = 1_000_000_000;
const GENERATOR_DISPATCH_LOOP: LoopRef = LoopRef(usize::MAX);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct VariantUnwrapInfo {
    pub vi: usize,
    pub success_disc: u32,
    pub success_vt: VT,
    pub err_vt: Option<VT>,
    pub is_option: bool,
}

#[derive(Clone, Debug)]
pub(super) struct GenElemMeta {
    pub elem_vt: VT,
    pub opt_vt: VT,
    pub rec_idx: usize,
    pub next_fn_index: usize,
    pub close_fn_index: usize,
    pub retired_fn_index: Option<usize>,
    pub instances: Vec<GenInstanceData>,
}

#[derive(Clone, Debug)]
pub(super) struct GenInstanceData {
    pub gen_id: i32,
    pub states: Vec<GenStateBlock>,
    /// Non-parameter locals kept step-local (e.g. `VariantGuardTest` temporaries
    /// and generator-synthesized temps), with `__it` at `LocalRef(0)` excluded.
    /// In `build_next_fn`, these occupy `[base .. base + step_locals.len()]`,
    /// where original `LocalRef(1 + k)` maps to `LocalRef(base + k)`.
    pub step_locals: Vec<LocalDecl>,
    /// `(local_idx -> (field_idx_on_iter_rec, orig_vt, option_vi_if_wrapped))`
    pub field_map: BTreeMap<usize, (usize, VT, Option<(usize, VT)>)>,
    /// `(suspended_state_id -> index into close_cleanup_blocks)`
    pub close_finally_map: Vec<(i32, usize)>,
    pub close_cleanup_blocks: Vec<Vec<RBlock>>,
    prefix: Option<ScopedPrefix>,
}

#[derive(Clone, Debug)]
pub(super) struct GenStateBlock {
    pub id: i32,
    pub stmts: Vec<RStmt>,
    pub term: GenStateTerm,
}

#[derive(Clone, Debug)]
pub(super) enum GenStateTerm {
    Goto(i32),
    Branch {
        cond: ResolvedExpr,
        then_state: i32,
        else_state: i32,
    },
    Yield {
        value: ResolvedExpr,
        next_state: i32,
        span: Span,
    },
    Done,
    Terminated,
}

#[derive(Clone, Debug, Default)]
pub(super) struct AggIterRegistry {
    /// Keyed by element `VT` -> metadata + synthesized `next`/`close` indices.
    pub by_elem: Vec<GenElemMeta>,
    pub elem_to_meta: BTreeMap<VT, usize>,
    pub rec_to_meta: BTreeMap<usize, usize>,
    /// Mapping from `flat` user `fn_index` -> `(meta_idx, gen_id)`.
    pub gen_fns: BTreeMap<usize, (usize, i32)>,
    pub next_gen_id: i32,
}

impl AggIterRegistry {
    pub fn synth_fn_count(&self) -> usize {
        self.by_elem
            .iter()
            .map(|meta| 2 + usize::from(meta.retired_fn_index.is_some()))
            .sum()
    }
}

pub(super) fn variant_unwrap_info(vt: VT, coll: &CollTables) -> Option<VariantUnwrapInfo> {
    let VT::Variant(vi) = vt else {
        return None;
    };
    let v = coll.variants.get(vi)?;
    if v.name == "Option" && v.arms.len() >= 2 && v.arms[0].0 == "Some" {
        let success_vt = v.arms[0].1?;
        return Some(VariantUnwrapInfo {
            vi,
            success_disc: 0,
            success_vt,
            err_vt: None,
            is_option: true,
        });
    }
    if v.name == "Result" && v.arms.len() >= 2 && v.arms[0].0 == "Ok" {
        let success_vt = v.arms[0].1?;
        let err_vt = v.arms[1].1;
        return Some(VariantUnwrapInfo {
            vi,
            success_disc: 0,
            success_vt,
            err_vt,
            is_option: false,
        });
    }
    None
}

pub(super) fn is_owned_or_agg_type(vt: VT) -> bool {
    matches!(
        vt,
        VT::StrOwned
            | VT::Rec(_)
            | VT::Variant(_)
            | VT::List(_)
            | VT::Tuple(_)
            | VT::Object(_)
            | VT::ExternHandle(_)
    )
}

pub(super) fn dummy_expr_for_vt(
    vt: VT,
    records: &[ResolvedRecord],
    coll: &CollTables,
    span: Span,
    depth: usize,
) -> ResolvedExpr {
    let fallback = || ResolvedExpr {
        span,
        vt: VT::I32,
        kind: RExprKind::IntLit(0),
    };
    if depth > 24 {
        return fallback();
    }
    match vt {
        VT::I32 => ResolvedExpr {
            span,
            vt,
            kind: RExprKind::IntLit(0),
        },
        // PLAN-968: scheduler handles/futures synthesize the 0 id literal.
        VT::Task(_) | VT::TaskRef(_) | VT::Future(_) | VT::Deferred(_) => ResolvedExpr {
            span,
            vt,
            kind: RExprKind::IntLit(0),
        },
        VT::I8 | VT::U8 | VT::U32 | VT::I64 | VT::U64 | VT::F32 | VT::F64 => ResolvedExpr {
            span,
            vt,
            kind: RExprKind::TypedLit { vt, bits: 0 },
        },
        VT::Bool => ResolvedExpr {
            span,
            vt,
            kind: RExprKind::BoolLit(false),
        },
        VT::Char => ResolvedExpr {
            span,
            vt,
            kind: RExprKind::CharLit(0),
        },
        VT::Unit => ResolvedExpr {
            span,
            vt,
            kind: RExprKind::Unit,
        },
        VT::Dyn => ResolvedExpr {
            span,
            vt,
            kind: RExprKind::DynCast {
                test_nil: false,
                operand: Box::new(ResolvedExpr {
                    span,
                    vt: VT::Nil,
                    kind: RExprKind::NilLit,
                }),
            },
        },
        VT::Nil => ResolvedExpr {
            span,
            vt,
            kind: RExprKind::NilLit,
        },
        VT::Str => ResolvedExpr {
            span,
            vt: VT::Str,
            kind: RExprKind::StrLit(String::new()),
        },
        VT::StrOwned => ResolvedExpr {
            span,
            vt: VT::StrOwned,
            kind: RExprKind::StrLit(String::new()),
        },
        VT::List(li) => ResolvedExpr {
            span,
            vt,
            kind: RExprKind::ListNew { list: li },
        },
        VT::Array(_) => ResolvedExpr {
            span,
            vt,
            kind: RExprKind::IntLit(0),
        },
        VT::Object(_) => ResolvedExpr {
            span,
            vt,
            kind: RExprKind::ObjectCtor {
                keys: Vec::new(),
                args: Vec::new(),
            },
        },
        VT::ExternHandle(_) => fallback(),
        VT::Tuple(ti) => {
            let elems_vt = coll.tuples.get(ti).cloned().unwrap_or_default();
            let elems = elems_vt
                .into_iter()
                .map(|ev| dummy_expr_for_vt(ev, records, coll, span, depth + 1))
                .collect();
            ResolvedExpr {
                span,
                vt,
                kind: RExprKind::TupleLit { elems },
            }
        }
        VT::Variant(vi) => {
            let arms = coll
                .variants
                .get(vi)
                .map(|v| v.arms.clone())
                .unwrap_or_default();
            if let Some((disc, _)) = arms.iter().enumerate().find(|(_, (_, pl))| pl.is_none()) {
                return ResolvedExpr {
                    span,
                    vt,
                    kind: RExprKind::VariantCtor {
                        variant: vi,
                        disc: disc as u32,
                        payload: None,
                    },
                };
            }
            if let Some((_, Some(pvt))) = arms.first() {
                let pl = dummy_expr_for_vt(*pvt, records, coll, span, depth + 1);
                return ResolvedExpr {
                    span,
                    vt,
                    kind: RExprKind::VariantCtor {
                        variant: vi,
                        disc: 0,
                        payload: Some(Box::new(pl)),
                    },
                };
            }
            fallback()
        }
        VT::Rec(ri) => {
            let fields = records
                .get(ri)
                .map(|r| {
                    r.fields
                        .iter()
                        .map(|f| (f.name.clone(), f.vt))
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            let args = fields
                .into_iter()
                .map(|(name, fvt)| (name, dummy_expr_for_vt(fvt, records, coll, span, depth + 1)))
                .collect();
            ResolvedExpr {
                span,
                vt,
                kind: RExprKind::CtorNamed {
                    rec: ri,
                    fields: args,
                },
            }
        }
        VT::Function(_) => fallback(),
    }
}

pub(super) fn stream_elem_type_ann(ann: &ast::TypeAnn) -> Option<&ast::TypeAnn> {
    match &ann.kind {
        ast::TypeRef::Stream(inner) => Some(inner),
        ast::TypeRef::Generic { name, args } if name.name == "Iter" && args.len() == 1 => {
            Some(&args[0])
        }
        _ => None,
    }
}

/// Does this block transitively contain a `yield` statement?
///
/// Generator lowering (state machine + suspended `finally` maps) only applies
/// to a `~Iter<T>` function that actually yields. A `~Iter<T>` function that
/// merely hands another generator back (`22_generator/004_indirect_return`:
/// `fn get_counter() ~Iter<int> { return counter() }`) is an ordinary
/// function whose result is the iterator record — see [`block_returns_iter_value`].
fn block_has_yield(b: &ast::Block) -> bool {
    b.stmts.iter().any(stmt_has_yield)
}

fn stmt_has_yield(s: &ast::Stmt) -> bool {
    match s {
        ast::Stmt::Yield { .. } => true,
        ast::Stmt::If { then, els, .. } => {
            block_has_yield(then) || els.as_ref().is_some_and(block_has_yield)
        }
        ast::Stmt::While { body, .. }
        | ast::Stmt::Loop { body, .. }
        | ast::Stmt::ForIn { body, .. }
        | ast::Stmt::Hold { body, .. } => block_has_yield(body),
        ast::Stmt::Try {
            body,
            catch,
            finally,
            ..
        } => {
            block_has_yield(body)
                || catch.as_ref().is_some_and(|c| block_has_yield(&c.body))
                || finally.as_ref().is_some_and(block_has_yield)
        }
        ast::Stmt::AggIsMatch { arms, .. } => arms.iter().any(|a| match &a.body {
            ast::AggArmBody::Block(b) => block_has_yield(b),
            ast::AggArmBody::Expr(_) => false,
        }),
        ast::Stmt::IsMatch { arms, .. } => arms.iter().any(|a| block_has_yield(&a.body)),
        _ => false,
    }
}

/// Does this block hand back an already-built generator — `return g()` or a
/// trailing `g()` expression, where `g` is itself a `~Iter<T>` function?
fn block_returns_iter_value(b: &ast::Block, iter_fns: &BTreeSet<String>) -> bool {
    let returns = b.stmts.iter().any(|s| match s {
        ast::Stmt::Return { value, .. } => expr_is_iter_call(value, iter_fns),
        _ => false,
    });
    if returns {
        return true;
    }
    matches!(
        b.stmts.last(),
        Some(ast::Stmt::ExprStmt { value, .. }) if expr_is_iter_call(value, iter_fns)
    )
}

fn block_returns_value(body: &ast::Block) -> bool {
    let mut pending = vec![body];
    while let Some(block) = pending.pop() {
        for stmt in &block.stmts {
            match stmt {
                ast::Stmt::Return { value, .. } => {
                    let empty = matches!(&value.kind, ast::ExprKind::TupleLit(items) if items.is_empty())
                        || matches!(&value.kind, ast::ExprKind::Var(name) if name.name == "None");
                    if !empty {
                        return true;
                    }
                }
                ast::Stmt::If { then, els, .. } => {
                    pending.push(then);
                    pending.extend(els);
                }
                ast::Stmt::While { body, .. }
                | ast::Stmt::Loop { body, .. }
                | ast::Stmt::ForIn { body, .. }
                | ast::Stmt::Hold { body, .. } => pending.push(body),
                ast::Stmt::Try {
                    body,
                    catch,
                    finally,
                    ..
                } => {
                    pending.push(body);
                    pending.extend(catch.iter().map(|clause| &clause.body));
                    pending.extend(finally);
                }
                ast::Stmt::AggIsMatch { arms, .. } => {
                    pending.extend(arms.iter().filter_map(|arm| match &arm.body {
                        ast::AggArmBody::Block(body) => Some(body),
                        ast::AggArmBody::Expr(_) => None,
                    }));
                }
                ast::Stmt::IsMatch { arms, .. } => pending.extend(arms.iter().map(|arm| &arm.body)),
                _ => {}
            }
        }
    }
    false
}

fn expr_is_iter_call(e: &ast::Expr, iter_fns: &BTreeSet<String>) -> bool {
    matches!(&e.kind, ast::ExprKind::Call { callee, .. } if iter_fns.contains(&callee.name))
}

pub(super) fn collect_agg_iter_records(
    program: &ast::Program,
    flat: &[&ast::FnItem],
    records: &mut Vec<ResolvedRecord>,
    rec_index: &mut BTreeMap<String, usize>,
    coll: &mut CollTables,
) -> AggIterRegistry {
    let mut reg = AggIterRegistry::default();
    let mut anns: Vec<&ast::TypeAnn> = Vec::new();
    fn collect_fn_anns<'a>(f: &'a ast::FnItem, anns: &mut Vec<&'a ast::TypeAnn>) {
        anns.push(&f.ret);
        for p in &f.params {
            anns.push(&p.ty);
        }
    }
    for item in &program.items {
        match item {
            ast::Item::Fn(f) => collect_fn_anns(f, &mut anns),
            // PLAN-1026: the py import frontdoor carries no type anns.
            ast::Item::UsePy(_) => {}
            // PLAN-968: task declarations carry anns in arm binding patterns;
            // hook/field/body anns flow through the resolve-synthesized
            // functions (never this ast-level walk).
            ast::Item::Task(t) => {
                for arm in &t.arms {
                    if let ast::TaskPattern::Bind { ty, .. } = &arm.pattern {
                        anns.push(ty);
                    }
                }
            }
            // PLAN-1095: node bodies carry no ordinary type annotations.
            ast::Item::Node(_) | ast::Item::ExternType(_) => {}
            ast::Item::Type(t) => {
                for f in &t.fields {
                    anns.push(&f.ty);
                }
                for m in &t.methods {
                    collect_fn_anns(m, &mut anns);
                }
            }
            ast::Item::Enum(e) => {
                for a in &e.arms {
                    if let Some(p) = &a.payload {
                        anns.push(p);
                    }
                    for (_, ty) in &a.fields {
                        anns.push(ty);
                    }
                }
            }
            ast::Item::Const(c) => anns.push(&c.ty),
            ast::Item::Store(s) => anns.push(&s.ty),
            // PLAN-967 `use.rs` frontdoor: no `~Iter<T>` surface in this item.
            ast::Item::UseRs(_) => {}
        }
    }

    if coll.ordinary_auto {
        // Also visit nested functions and enum methods flattened by the resolver.
        for f in flat {
            collect_fn_anns(f, &mut anns);
        }
    }

    let mut visited_elem_anns: Vec<ast::TypeAnn> = Vec::new();
    let mut stack: Vec<ast::TypeAnn> = anns.into_iter().cloned().collect();
    while let Some(a) = stack.pop() {
        match &a.kind {
            ast::TypeRef::Stream(inner) => {
                visited_elem_anns.push((**inner).clone());
                stack.push((**inner).clone());
            }
            ast::TypeRef::Generic { name, args } if name.name == "Iter" && args.len() == 1 => {
                visited_elem_anns.push(args[0].clone());
                stack.push(args[0].clone());
            }
            ast::TypeRef::Generic { args, .. } | ast::TypeRef::Tuple(args) => {
                for arg in args {
                    stack.push(arg.clone());
                }
            }
            ast::TypeRef::Optional(inner) | ast::TypeRef::ResultBang(inner) => {
                stack.push((**inner).clone());
            }
            ast::TypeRef::Function { params, result } => {
                for p in params {
                    stack.push(p.clone());
                }
                stack.push((**result).clone());
            }
            _ => {}
        }
    }

    for elem_ann in visited_elem_anns {
        let mut dummy_diags = Vec::new();
        let elem_vt = vt_of_ann_coll(
            &elem_ann,
            rec_index,
            coll,
            &mut dummy_diags,
            TypePos::ContainerPayload,
        );
        if reg.elem_to_meta.contains_key(&elem_vt) {
            continue;
        }
        let rec_name = iter_record_name(elem_vt);
        let ri = if let Some(&existing) = rec_index.get(&rec_name) {
            existing
        } else {
            let ri = records.len();
            records.push(ResolvedRecord {
                name: rec_name.clone(),
                name_span: Span { start: 0, end: 0 },
                fields: vec![
                    ResolvedField {
                        name: "__state".to_string(),
                        vt: VT::I32,
                        readonly: false,
                        span: Span { start: 0, end: 0 },
                    },
                    ResolvedField {
                        name: "__gen_id".to_string(),
                        vt: VT::I32,
                        readonly: false,
                        span: Span { start: 0, end: 0 },
                    },
                ],
                methods: Vec::new(),
            });
            rec_index.insert(rec_name, ri);
            ri
        };
        let opt_vi = coll.intern_variant(
            "Option",
            Span { start: 0, end: 0 },
            vec![
                ("Some".to_string(), Some(elem_vt)),
                ("None".to_string(), None),
            ],
        );
        let meta_idx = reg.by_elem.len();
        reg.elem_to_meta.insert(elem_vt, meta_idx);
        reg.rec_to_meta.insert(ri, meta_idx);
        reg.by_elem.push(GenElemMeta {
            elem_vt,
            opt_vt: VT::Variant(opt_vi),
            rec_idx: ri,
            next_fn_index: 0,
            close_fn_index: 0,
            retired_fn_index: None,
            instances: Vec::new(),
        });
    }

    let iter_fns: BTreeSet<_> = flat
        .iter()
        .filter(|f| stream_elem_type_ann(&f.ret).is_some())
        .map(|f| f.name.name.clone())
        .collect();
    for (index, f) in flat.iter().enumerate() {
        let Some(inner) = stream_elem_type_ann(&f.ret) else {
            continue;
        };
        if !block_has_yield(&f.body)
            && (block_returns_iter_value(&f.body, &iter_fns)
                || (coll.ordinary_auto && block_returns_value(&f.body)))
        {
            continue;
        }
        let elem = vt_of_ann_coll(
            inner,
            rec_index,
            coll,
            &mut Vec::new(),
            TypePos::ContainerPayload,
        );
        if let Some(&meta_idx) = reg.elem_to_meta.get(&elem) {
            reg.next_gen_id += 1;
            reg.gen_fns.insert(index, (meta_idx, reg.next_gen_id));
        }
    }

    reg
}

pub(super) fn register_agg_iter_sigs(
    reg: &mut AggIterRegistry,
    sigs: &mut BTreeMap<String, FnSig>,
    records: &[ResolvedRecord],
    flat_len: usize,
    ordinary_auto: bool,
) {
    let mut next_idx = flat_len;
    for meta in &mut reg.by_elem {
        let rec_name = &records[meta.rec_idx].name;
        let next_name = format!("{rec_name}::next");
        let close_name = format!("{rec_name}::close");
        meta.next_fn_index = next_idx;
        next_idx += 1;
        meta.close_fn_index = next_idx;
        next_idx += 1;
        if ordinary_auto {
            meta.retired_fn_index = Some(next_idx);
            next_idx += 1;
        }

        sigs.insert(
            next_name,
            FnSig {
                param_names: vec!["__it".to_string()],
                params: vec![VT::Rec(meta.rec_idx)],
                defaults: vec![None],
                result: meta.opt_vt,
                index: meta.next_fn_index,
            },
        );
        sigs.insert(
            close_name,
            FnSig {
                param_names: vec!["__it".to_string()],
                params: vec![VT::Rec(meta.rec_idx)],
                defaults: vec![None],
                result: VT::I32,
                index: meta.close_fn_index,
            },
        );
    }
}

fn rstmt_has_yield(s: &RStmt) -> bool {
    match s {
        RStmt::ExprStmt { value, .. } => {
            matches!(&value.kind, RExprKind::CallIntrinsic { symbol, .. } if *symbol == "__ace_yield")
        }
        RStmt::If { then, els, .. } => {
            rblock_has_yield(then) || els.as_ref().is_some_and(rblock_has_yield)
        }
        RStmt::While { body, .. } | RStmt::Loop { body, .. } => rblock_has_yield(body),
        _ => false,
    }
}

fn rblock_has_yield(b: &RBlock) -> bool {
    b.stmts.iter().any(rstmt_has_yield)
}

fn rewrite_expr_reads_to_st(
    e: &mut ResolvedExpr,
    st_local: LocalRef,
    rec_idx: usize,
    field_map: &BTreeMap<usize, (usize, VT, Option<(usize, VT)>)>,
    coll: &CollTables,
    records: &[ResolvedRecord],
    temp_locals: &mut Vec<LocalDecl>,
    pre_stmts: &mut Vec<RStmt>,
) {
    // Bottom-up walk via recursion/explicit children (AST depth is bounded; uses shallow match)
    match &mut e.kind {
        RExprKind::ReadLocal(lref) => {
            if let Some(&(fi, orig_vt, opt_wrap)) = field_map.get(&lref.0) {
                let rec_vt = VT::Rec(rec_idx);
                let field_get = ResolvedExpr {
                    span: e.span,
                    vt: opt_wrap.map(|(vi, _)| VT::Variant(vi)).unwrap_or(orig_vt),
                    kind: RExprKind::FieldGet {
                        base: Box::new(ResolvedExpr {
                            span: e.span,
                            vt: rec_vt,
                            kind: RExprKind::ReadLocal(st_local),
                        }),
                        path: vec![(rec_idx, fi)],
                    },
                };
                if let Some((opt_vi, inner_vt)) = opt_wrap {
                    let tmp_opt = LocalRef(temp_locals.len());
                    temp_locals.push(LocalDecl {
                        name: format!("__gen_r{}", tmp_opt.0),
                        vt: VT::Variant(opt_vi),
                        mutable: false,
                        is_param: false,
                        param_index: None,
                        capture_index: None,
                        cell: false,
                        is_capture: false,
                        mode: ast::ParamMode::Default,
                        span: e.span,
                    });
                    let tmp_val = LocalRef(temp_locals.len());
                    temp_locals.push(LocalDecl {
                        name: format!("__gen_v{}", tmp_val.0),
                        vt: inner_vt,
                        mutable: true,
                        is_param: false,
                        param_index: None,
                        capture_index: None,
                        cell: false,
                        is_capture: false,
                        mode: ast::ParamMode::Default,
                        span: e.span,
                    });
                    pre_stmts.push(RStmt::Let {
                        local: tmp_opt,
                        value: field_get,
                        span: e.span,
                    });
                    let dummy_v = dummy_expr_for_vt(inner_vt, records, coll, e.span, 0);
                    pre_stmts.push(RStmt::Let {
                        local: tmp_val,
                        value: dummy_v,
                        span: e.span,
                    });
                    pre_stmts.push(RStmt::If {
                        cond: ResolvedExpr {
                            span: e.span,
                            vt: VT::Bool,
                            kind: RExprKind::VariantGuardTest {
                                local: tmp_opt,
                                variant: opt_vi,
                                disc: 0,
                            },
                        },
                        then: RBlock {
                            stmts: vec![RStmt::Assign {
                                local: tmp_val,
                                path: Vec::new(),
                                value: ResolvedExpr {
                                    span: e.span,
                                    vt: inner_vt,
                                    kind: RExprKind::VariantProject {
                                        local: tmp_opt,
                                        variant: opt_vi,
                                        disc: 0,
                                    },
                                },
                                span: e.span,
                            }],
                            span: e.span,
                        },
                        els: Some(RBlock {
                            stmts: vec![RStmt::Fail {
                                value: ResolvedExpr {
                                    span: e.span,
                                    vt: VT::StrOwned,
                                    kind: RExprKind::StrLit(
                                        "uninitialized generator local".to_string(),
                                    ),
                                },
                                span: e.span,
                            }],
                            span: e.span,
                        }),
                        span: e.span,
                    });
                    *e = ResolvedExpr {
                        span: e.span,
                        vt: inner_vt,
                        kind: RExprKind::ReadLocal(tmp_val),
                    };
                } else {
                    *e = field_get;
                }
            }
        }
        RExprKind::Binary { lhs, rhs, .. } => {
            rewrite_expr_reads_to_st(
                lhs,
                st_local,
                rec_idx,
                field_map,
                coll,
                records,
                temp_locals,
                pre_stmts,
            );
            rewrite_expr_reads_to_st(
                rhs,
                st_local,
                rec_idx,
                field_map,
                coll,
                records,
                temp_locals,
                pre_stmts,
            );
        }
        RExprKind::Unary { operand, .. }
        | RExprKind::Move { inner: operand }
        | RExprKind::RecordClone { base: operand }
        | RExprKind::OwnedClone { operand }
        | RExprKind::ListLen { list: operand }
        | RExprKind::ListClear { list: operand }
        | RExprKind::TextDisplay { operand }
        | RExprKind::DynCast { operand, .. }
        | RExprKind::TupleGet { base: operand, .. } => {
            rewrite_expr_reads_to_st(
                operand,
                st_local,
                rec_idx,
                field_map,
                coll,
                records,
                temp_locals,
                pre_stmts,
            );
        }
        RExprKind::ListSameRef { lhs, rhs } => {
            rewrite_expr_reads_to_st(
                lhs,
                st_local,
                rec_idx,
                field_map,
                coll,
                records,
                temp_locals,
                pre_stmts,
            );
            rewrite_expr_reads_to_st(
                rhs,
                st_local,
                rec_idx,
                field_map,
                coll,
                records,
                temp_locals,
                pre_stmts,
            );
        }
        RExprKind::FieldGet { base, .. } => {
            rewrite_expr_reads_to_st(
                base,
                st_local,
                rec_idx,
                field_map,
                coll,
                records,
                temp_locals,
                pre_stmts,
            );
        }
        RExprKind::CallFn { args, .. } | RExprKind::CtorPos { args, .. } => {
            for a in args {
                rewrite_expr_reads_to_st(
                    &mut a.value,
                    st_local,
                    rec_idx,
                    field_map,
                    coll,
                    records,
                    temp_locals,
                    pre_stmts,
                );
            }
        }
        RExprKind::Method { recv, args, .. } => {
            rewrite_expr_reads_to_st(
                recv,
                st_local,
                rec_idx,
                field_map,
                coll,
                records,
                temp_locals,
                pre_stmts,
            );
            for a in args {
                rewrite_expr_reads_to_st(
                    &mut a.value,
                    st_local,
                    rec_idx,
                    field_map,
                    coll,
                    records,
                    temp_locals,
                    pre_stmts,
                );
            }
        }
        RExprKind::MethodCall { recv, args, .. } => {
            if let Some(r) = recv {
                rewrite_expr_reads_to_st(
                    r,
                    st_local,
                    rec_idx,
                    field_map,
                    coll,
                    records,
                    temp_locals,
                    pre_stmts,
                );
            }
            for a in args {
                rewrite_expr_reads_to_st(
                    &mut a.value,
                    st_local,
                    rec_idx,
                    field_map,
                    coll,
                    records,
                    temp_locals,
                    pre_stmts,
                );
            }
        }
        RExprKind::CtorNamed { fields, .. } => {
            for (_, v) in fields {
                rewrite_expr_reads_to_st(
                    v,
                    st_local,
                    rec_idx,
                    field_map,
                    coll,
                    records,
                    temp_locals,
                    pre_stmts,
                );
            }
        }
        RExprKind::TupleLit { elems } => {
            for v in elems {
                rewrite_expr_reads_to_st(
                    v,
                    st_local,
                    rec_idx,
                    field_map,
                    coll,
                    records,
                    temp_locals,
                    pre_stmts,
                );
            }
        }
        RExprKind::CallIntrinsic { args, .. } => {
            for v in args {
                rewrite_expr_reads_to_st(
                    v,
                    st_local,
                    rec_idx,
                    field_map,
                    coll,
                    records,
                    temp_locals,
                    pre_stmts,
                );
            }
        }
        RExprKind::CallGlobalSet { value, .. } => {
            rewrite_expr_reads_to_st(
                value,
                st_local,
                rec_idx,
                field_map,
                coll,
                records,
                temp_locals,
                pre_stmts,
            );
        }
        RExprKind::CallClosure { callee, args } => {
            rewrite_expr_reads_to_st(
                callee,
                st_local,
                rec_idx,
                field_map,
                coll,
                records,
                temp_locals,
                pre_stmts,
            );
            for a in args {
                rewrite_expr_reads_to_st(
                    &mut a.value,
                    st_local,
                    rec_idx,
                    field_map,
                    coll,
                    records,
                    temp_locals,
                    pre_stmts,
                );
            }
        }
        RExprKind::ListGet { list, index }
        | RExprKind::ListRemove { list, index }
        | RExprKind::ListFieldGet { list, index, .. }
        | RExprKind::ElemView { list, index, .. } => {
            rewrite_expr_reads_to_st(
                list,
                st_local,
                rec_idx,
                field_map,
                coll,
                records,
                temp_locals,
                pre_stmts,
            );
            rewrite_expr_reads_to_st(
                index,
                st_local,
                rec_idx,
                field_map,
                coll,
                records,
                temp_locals,
                pre_stmts,
            );
        }
        RExprKind::ListPush { list, value } => {
            rewrite_expr_reads_to_st(
                list,
                st_local,
                rec_idx,
                field_map,
                coll,
                records,
                temp_locals,
                pre_stmts,
            );
            rewrite_expr_reads_to_st(
                value,
                st_local,
                rec_idx,
                field_map,
                coll,
                records,
                temp_locals,
                pre_stmts,
            );
        }
        RExprKind::ListInsert { list, index, value }
        | RExprKind::ListSet { list, index, value } => {
            rewrite_expr_reads_to_st(
                list,
                st_local,
                rec_idx,
                field_map,
                coll,
                records,
                temp_locals,
                pre_stmts,
            );
            rewrite_expr_reads_to_st(
                index,
                st_local,
                rec_idx,
                field_map,
                coll,
                records,
                temp_locals,
                pre_stmts,
            );
            rewrite_expr_reads_to_st(
                value,
                st_local,
                rec_idx,
                field_map,
                coll,
                records,
                temp_locals,
                pre_stmts,
            );
        }
        RExprKind::ObjectCtor { args, .. } => {
            for v in args {
                rewrite_expr_reads_to_st(
                    v,
                    st_local,
                    rec_idx,
                    field_map,
                    coll,
                    records,
                    temp_locals,
                    pre_stmts,
                );
            }
        }
        RExprKind::ObjectGet { base, key } => {
            rewrite_expr_reads_to_st(
                base,
                st_local,
                rec_idx,
                field_map,
                coll,
                records,
                temp_locals,
                pre_stmts,
            );
            rewrite_expr_reads_to_st(
                key,
                st_local,
                rec_idx,
                field_map,
                coll,
                records,
                temp_locals,
                pre_stmts,
            );
        }
        RExprKind::VariantCtor { payload, .. } => {
            if let Some(p) = payload {
                rewrite_expr_reads_to_st(
                    p,
                    st_local,
                    rec_idx,
                    field_map,
                    coll,
                    records,
                    temp_locals,
                    pre_stmts,
                );
            }
        }
        RExprKind::FStr { parts } => {
            for part in parts {
                match part {
                    FStrPart::Text(x) | FStrPart::Expr(x) => rewrite_expr_reads_to_st(
                        x,
                        st_local,
                        rec_idx,
                        field_map,
                        coll,
                        records,
                        temp_locals,
                        pre_stmts,
                    ),
                }
            }
        }
        RExprKind::VariantGuardTest { local, .. }
        | RExprKind::VariantProject { local, .. }
        | RExprKind::BorrowMut { local } => {
            // Guard locals are step-local (never in `field_map`), and `BorrowMut` on
            // unmapped locals stays local. If a `BorrowMut` local IS persistent in
            // `field_map` (e.g. a nested generator loop), unwrap/rewrap is handled
            // around statement emission if needed.
            let _ = local;
        }
        _ => {}
    }
}

fn collect_guard_locals_block(b: &RBlock, exclude: &mut BTreeSet<usize>) {
    let mut stack = vec![b];
    while let Some(cur) = stack.pop() {
        for s in &cur.stmts {
            match s {
                RStmt::If {
                    cond, then, els, ..
                } => {
                    collect_guard_locals_expr(cond, exclude);
                    stack.push(then);
                    if let Some(e) = els {
                        stack.push(e);
                    }
                }
                RStmt::While { cond, body, .. } => {
                    collect_guard_locals_expr(cond, exclude);
                    stack.push(body);
                }
                RStmt::Loop { body, .. } => stack.push(body),
                RStmt::Let { value, .. }
                | RStmt::Return { value, .. }
                | RStmt::ExprStmt { value, .. }
                | RStmt::Fail { value, .. }
                | RStmt::Assign { value, .. } => collect_guard_locals_expr(value, exclude),
                _ => {}
            }
        }
    }
}

fn collect_guard_locals_expr(e: &ResolvedExpr, exclude: &mut BTreeSet<usize>) {
    let mut stack = vec![e];
    while let Some(cur) = stack.pop() {
        match &cur.kind {
            RExprKind::VariantGuardTest { local, .. }
            | RExprKind::VariantProject { local, .. }
            | RExprKind::BorrowMut { local } => {
                exclude.insert(local.0);
            }
            RExprKind::Binary { lhs, rhs, .. } => {
                stack.push(lhs);
                stack.push(rhs);
            }
            RExprKind::Unary { operand, .. }
            | RExprKind::Move { inner: operand }
            | RExprKind::RecordClone { base: operand }
            | RExprKind::OwnedClone { operand }
            | RExprKind::ListLen { list: operand }
            | RExprKind::ListClear { list: operand }
            | RExprKind::TextDisplay { operand }
            | RExprKind::DynCast { operand, .. }
            | RExprKind::TupleGet { base: operand, .. }
            | RExprKind::FieldGet { base: operand, .. } => stack.push(operand),
            RExprKind::CallFn { args, .. } | RExprKind::CtorPos { args, .. } => {
                for a in args {
                    stack.push(&a.value);
                }
            }
            RExprKind::Method { recv, args, .. } => {
                stack.push(recv);
                for a in args {
                    stack.push(&a.value);
                }
            }
            RExprKind::MethodCall { recv, args, .. } => {
                if let Some(r) = recv {
                    stack.push(r);
                }
                for a in args {
                    stack.push(&a.value);
                }
            }
            RExprKind::CtorNamed { fields, .. } => {
                for (_, v) in fields {
                    stack.push(v);
                }
            }
            RExprKind::TupleLit { elems } => {
                for v in elems {
                    stack.push(v);
                }
            }
            RExprKind::CallIntrinsic { args, .. } | RExprKind::ObjectCtor { args, .. } => {
                for v in args {
                    stack.push(v);
                }
            }
            RExprKind::CallGlobalSet { value, .. } => stack.push(value),
            RExprKind::CallClosure { callee, args } => {
                stack.push(callee);
                for a in args {
                    stack.push(&a.value);
                }
            }
            RExprKind::ListGet { list, index }
            | RExprKind::ListRemove { list, index }
            | RExprKind::ListFieldGet { list, index, .. }
            | RExprKind::ElemView { list, index, .. }
            | RExprKind::ObjectGet {
                base: list,
                key: index,
            } => {
                stack.push(list);
                stack.push(index);
            }
            RExprKind::ListPush { list, value } => {
                stack.push(list);
                stack.push(value);
            }
            RExprKind::ListInsert { list, index, value }
            | RExprKind::ListSet { list, index, value } => {
                stack.push(list);
                stack.push(index);
                stack.push(value);
            }
            RExprKind::VariantCtor { payload, .. } => {
                if let Some(p) = payload {
                    stack.push(p);
                }
            }
            RExprKind::FStr { parts } => {
                for part in parts {
                    match part {
                        FStrPart::Text(x) | FStrPart::Expr(x) => stack.push(x),
                    }
                }
            }
            _ => {}
        }
    }
}

pub(crate) fn visit_local_refs_expr(e: &mut ResolvedExpr, visit: &mut impl FnMut(&mut LocalRef)) {
    let mut stack: Vec<*mut ResolvedExpr> = vec![e as *mut ResolvedExpr];
    while let Some(ptr) = stack.pop() {
        // SAFETY: each AST node pointer is owned exclusively and visited once.
        let cur = unsafe { &mut *ptr };
        match &mut cur.kind {
            RExprKind::ReadLocal(lref)
            | RExprKind::VariantGuardTest { local: lref, .. }
            | RExprKind::VariantProject { local: lref, .. }
            | RExprKind::BorrowMut { local: lref } => {
                visit(lref);
            }
            RExprKind::CreateClosure { captures, .. } => {
                for (local, _) in captures {
                    visit(local);
                }
            }
            RExprKind::Binary { lhs, rhs, .. } | RExprKind::ListSameRef { lhs, rhs } => {
                stack.push(&mut **lhs);
                stack.push(&mut **rhs);
            }
            RExprKind::Unary { operand, .. }
            | RExprKind::Move { inner: operand }
            | RExprKind::HashExpr { inner: operand, .. }
            | RExprKind::RecordClone { base: operand }
            | RExprKind::OwnedClone { operand }
            | RExprKind::ListLen { list: operand }
            | RExprKind::ListClear { list: operand }
            | RExprKind::TextDisplay { operand }
            | RExprKind::DynCast { operand, .. }
            | RExprKind::TupleGet { base: operand, .. }
            | RExprKind::FieldGet { base: operand, .. } => stack.push(&mut **operand),
            RExprKind::CallFn { args, .. } | RExprKind::CtorPos { args, .. } => {
                for a in args {
                    stack.push(&mut a.value);
                }
            }
            RExprKind::Method { recv, args, .. } => {
                stack.push(&mut **recv);
                for a in args {
                    stack.push(&mut a.value);
                }
            }
            RExprKind::MethodCall { recv, args, .. } => {
                if let Some(r) = recv {
                    stack.push(&mut **r);
                }
                for a in args {
                    stack.push(&mut a.value);
                }
            }
            RExprKind::CtorNamed { fields, .. } => {
                for (_, v) in fields {
                    stack.push(v);
                }
            }
            RExprKind::TupleLit { elems }
            | RExprKind::CallIntrinsic { args: elems, .. }
            | RExprKind::ObjectCtor { args: elems, .. } => {
                for v in elems {
                    stack.push(v);
                }
            }
            RExprKind::CallGlobalSet { value, .. } => stack.push(&mut **value),
            RExprKind::CallClosure { callee, args } => {
                stack.push(&mut **callee);
                for a in args {
                    stack.push(&mut a.value);
                }
            }
            RExprKind::ListGet { list, index }
            | RExprKind::ListRemove { list, index }
            | RExprKind::ListFieldGet { list, index, .. }
            | RExprKind::ElemView { list, index, .. }
            | RExprKind::ObjectGet {
                base: list,
                key: index,
            } => {
                stack.push(&mut **list);
                stack.push(&mut **index);
            }
            RExprKind::ListPush { list, value } => {
                stack.push(&mut **list);
                stack.push(&mut **value);
            }
            RExprKind::ListInsert { list, index, value }
            | RExprKind::ListSet { list, index, value } => {
                stack.push(&mut **list);
                stack.push(&mut **index);
                stack.push(&mut **value);
            }
            RExprKind::VariantCtor { payload, .. } => {
                if let Some(p) = payload {
                    stack.push(&mut **p);
                }
            }
            RExprKind::FStr { parts } => {
                for part in parts {
                    match part {
                        FStrPart::Text(x) | FStrPart::Expr(x) => stack.push(x),
                    }
                }
            }
            _ => {}
        }
    }
}

fn visit_local_refs_stmts(stmts: &mut [RStmt], visit: &mut impl FnMut(&mut LocalRef)) {
    let mut stack: Vec<*mut RStmt> = stmts.iter_mut().map(|s| s as *mut RStmt).collect();
    while let Some(ptr) = stack.pop() {
        // SAFETY: disjoint statement pointers.
        let s = unsafe { &mut *ptr };
        match s {
            RStmt::Let { local, value, .. } | RStmt::Assign { local, value, .. } => {
                visit(local);
                visit_local_refs_expr(value, visit);
            }
            RStmt::Return { value, .. }
            | RStmt::ExprStmt { value, .. }
            | RStmt::Fail { value, .. } => visit_local_refs_expr(value, visit),
            RStmt::If {
                cond, then, els, ..
            } => {
                visit_local_refs_expr(cond, visit);
                for ts in &mut then.stmts {
                    stack.push(ts);
                }
                if let Some(eb) = els {
                    for es in &mut eb.stmts {
                        stack.push(es);
                    }
                }
            }
            RStmt::While { cond, body, .. } => {
                visit_local_refs_expr(cond, visit);
                for bs in &mut body.stmts {
                    stack.push(bs);
                }
            }
            RStmt::Loop { body, unwind, .. } => {
                if let Some((kind, error)) = unwind {
                    visit(kind);
                    visit(error);
                }
                for bs in &mut body.stmts {
                    stack.push(bs);
                }
            }
            RStmt::EndView { local, .. } => visit(local),
            RStmt::Break { .. } | RStmt::Continue { .. } => {}
        }
    }
}

fn offset_step_locals_stmts(stmts: &mut [RStmt], offset: usize) {
    let mut stack: Vec<*mut RStmt> = stmts.iter_mut().map(|s| s as *mut RStmt).collect();
    let shift = |l: &mut LocalRef| {
        // PLAN-1116 (T-01): the error-recovery sentinel (an earlier
        // `source.undefined` recovery node) is not a real local — leave
        // it untouched; the pending diagnostic fails the compile anyway.
        if l.0 >= 1 && l.0 != usize::MAX {
            l.0 += offset;
        }
    };
    while let Some(ptr) = stack.pop() {
        let s = unsafe { &mut *ptr };
        match s {
            RStmt::Let { local, value, .. } | RStmt::Assign { local, value, .. } => {
                shift(local);
                offset_step_locals_expr(value, offset);
            }
            RStmt::Return { value, .. }
            | RStmt::ExprStmt { value, .. }
            | RStmt::Fail { value, .. } => offset_step_locals_expr(value, offset),
            RStmt::If {
                cond, then, els, ..
            } => {
                offset_step_locals_expr(cond, offset);
                for ts in &mut then.stmts {
                    stack.push(ts);
                }
                if let Some(eb) = els {
                    for es in &mut eb.stmts {
                        stack.push(es);
                    }
                }
            }
            RStmt::While { cond, body, .. } => {
                offset_step_locals_expr(cond, offset);
                for bs in &mut body.stmts {
                    stack.push(bs);
                }
            }
            RStmt::Loop { body, .. } => {
                for bs in &mut body.stmts {
                    stack.push(bs);
                }
            }
            RStmt::EndView { local, .. } => shift(local),
            RStmt::Break { .. } | RStmt::Continue { .. } => {}
        }
    }
}

fn offset_step_locals_expr(e: &mut ResolvedExpr, offset: usize) {
    let mut stack: Vec<*mut ResolvedExpr> = vec![e as *mut ResolvedExpr];
    while let Some(ptr) = stack.pop() {
        let cur = unsafe { &mut *ptr };
        match &mut cur.kind {
            RExprKind::ReadLocal(lref)
            | RExprKind::VariantGuardTest { local: lref, .. }
            | RExprKind::VariantProject { local: lref, .. }
            | RExprKind::BorrowMut { local: lref } => {
                // PLAN-1163 (D-1163-01): the same error-recovery sentinel
                // the statement walker guards — an undefined-local
                // recovery node (`usize::MAX`) is not a real local; adding
                // the offset would overflow. The pending diagnostic fails
                // the compile anyway.
                if lref.0 >= 1 && lref.0 != usize::MAX {
                    lref.0 += offset;
                }
            }
            RExprKind::Binary { lhs, rhs, .. } | RExprKind::ListSameRef { lhs, rhs } => {
                stack.push(&mut **lhs);
                stack.push(&mut **rhs);
            }
            RExprKind::Unary { operand, .. }
            | RExprKind::Move { inner: operand }
            | RExprKind::RecordClone { base: operand }
            | RExprKind::OwnedClone { operand }
            | RExprKind::ListLen { list: operand }
            | RExprKind::ListClear { list: operand }
            | RExprKind::TextDisplay { operand }
            | RExprKind::DynCast { operand, .. }
            | RExprKind::TupleGet { base: operand, .. }
            | RExprKind::FieldGet { base: operand, .. } => stack.push(&mut **operand),
            RExprKind::CallFn { args, .. } | RExprKind::CtorPos { args, .. } => {
                for a in args {
                    stack.push(&mut a.value);
                }
            }
            RExprKind::Method { recv, args, .. } => {
                stack.push(&mut **recv);
                for a in args {
                    stack.push(&mut a.value);
                }
            }
            RExprKind::MethodCall { recv, args, .. } => {
                if let Some(r) = recv {
                    stack.push(&mut **r);
                }
                for a in args {
                    stack.push(&mut a.value);
                }
            }
            RExprKind::CtorNamed { fields, .. } => {
                for (_, v) in fields {
                    stack.push(v);
                }
            }
            RExprKind::TupleLit { elems }
            | RExprKind::CallIntrinsic { args: elems, .. }
            | RExprKind::ObjectCtor { args: elems, .. } => {
                for v in elems {
                    stack.push(v);
                }
            }
            RExprKind::CallGlobalSet { value, .. } => stack.push(&mut **value),
            RExprKind::CallClosure { callee, args } => {
                stack.push(&mut **callee);
                for a in args {
                    stack.push(&mut a.value);
                }
            }
            RExprKind::ListGet { list, index }
            | RExprKind::ListRemove { list, index }
            | RExprKind::ListFieldGet { list, index, .. }
            | RExprKind::ElemView { list, index, .. }
            | RExprKind::ObjectGet {
                base: list,
                key: index,
            } => {
                stack.push(&mut **list);
                stack.push(&mut **index);
            }
            RExprKind::ListPush { list, value } => {
                stack.push(&mut **list);
                stack.push(&mut **value);
            }
            RExprKind::ListInsert { list, index, value }
            | RExprKind::ListSet { list, index, value } => {
                stack.push(&mut **list);
                stack.push(&mut **index);
                stack.push(&mut **value);
            }
            RExprKind::VariantCtor { payload, .. } => {
                if let Some(p) = payload {
                    stack.push(&mut **p);
                }
            }
            RExprKind::FStr { parts } => {
                for part in parts {
                    match part {
                        FStrPart::Text(x) | FStrPart::Expr(x) => stack.push(x),
                    }
                }
            }
            _ => {}
        }
    }
}

struct StateBuilder<'a> {
    st_local: LocalRef,
    rec_idx: usize,
    opt_vt: VT,
    opt_vi: usize,
    field_map: &'a BTreeMap<usize, (usize, VT, Option<(usize, VT)>)>,
    coll: &'a CollTables,
    records: &'a [ResolvedRecord],
    temp_locals: &'a mut Vec<LocalDecl>,
    states: Vec<GenStateBlock>,
    yield_loops: Vec<(LoopRef, i32, i32)>,
    try_finally_pairs: &'a [(LoopRef, LoopRef)],
    active_fin_loops: Vec<LoopRef>,
    suspended_fin_loops: BTreeMap<i32, Vec<LoopRef>>,
    fin_loop_stmts: BTreeMap<usize, RBlock>,
    /// PLAN-965 (F-965-R1-03): the resolver's control-state locals
    /// (`__agg_ck_*` kind / `__agg_ce_*` message). A `fail` inside a `finally`
    /// is lowered to `kind=4` + message, so a replayed close MUST dispatch that
    /// pending error; without it the close silently swallowed it.
    ctrl_locals: Option<(LocalRef, LocalRef)>,
}

impl<'a> StateBuilder<'a> {
    fn new_state(&mut self) -> usize {
        let id = self.states.len() as i32;
        let idx = self.states.len();
        self.states.push(GenStateBlock {
            id,
            stmts: Vec::new(),
            term: GenStateTerm::Done,
        });
        idx
    }

    fn set_state_stmt(&self, s: i32, span: Span) -> RStmt {
        RStmt::Assign {
            local: self.st_local,
            path: vec![(self.rec_idx, 0)],
            value: ResolvedExpr {
                span,
                vt: VT::I32,
                kind: RExprKind::IntLit(s),
            },
            span,
        }
    }

    fn rewrite_non_yield_stmt(&mut self, mut s: RStmt, out: &mut Vec<RStmt>) {
        match &mut s {
            RStmt::Let { local, value, span } => {
                rewrite_expr_reads_to_st(
                    value,
                    self.st_local,
                    self.rec_idx,
                    self.field_map,
                    self.coll,
                    self.records,
                    self.temp_locals,
                    out,
                );
                if let Some(&(fi, _orig_vt, opt_wrap)) = self.field_map.get(&local.0) {
                    let stored = if let Some((opt_vi, _)) = opt_wrap {
                        ResolvedExpr {
                            span: *span,
                            vt: VT::Variant(opt_vi),
                            kind: RExprKind::VariantCtor {
                                variant: opt_vi,
                                disc: 0,
                                payload: Some(Box::new(value.clone())),
                            },
                        }
                    } else {
                        value.clone()
                    };
                    out.push(RStmt::Assign {
                        local: self.st_local,
                        path: vec![(self.rec_idx, fi)],
                        value: stored,
                        span: *span,
                    });
                    return;
                }
            }
            RStmt::Assign {
                local,
                path,
                value,
                span,
            } => {
                rewrite_expr_reads_to_st(
                    value,
                    self.st_local,
                    self.rec_idx,
                    self.field_map,
                    self.coll,
                    self.records,
                    self.temp_locals,
                    out,
                );
                if path.is_empty() {
                    if let Some(&(fi, _orig_vt, opt_wrap)) = self.field_map.get(&local.0) {
                        let stored = if let Some((opt_vi, _)) = opt_wrap {
                            ResolvedExpr {
                                span: *span,
                                vt: VT::Variant(opt_vi),
                                kind: RExprKind::VariantCtor {
                                    variant: opt_vi,
                                    disc: 0,
                                    payload: Some(Box::new(value.clone())),
                                },
                            }
                        } else {
                            value.clone()
                        };
                        out.push(RStmt::Assign {
                            local: self.st_local,
                            path: vec![(self.rec_idx, fi)],
                            value: stored,
                            span: *span,
                        });
                        return;
                    }
                } else if let Some(&(fi, orig_vt, opt_wrap)) = self.field_map.get(&local.0) {
                    if let Some((opt_vi, _)) = opt_wrap {
                        let mut inner_read = ResolvedExpr {
                            span: *span,
                            vt: orig_vt,
                            kind: RExprKind::ReadLocal(*local),
                        };
                        rewrite_expr_reads_to_st(
                            &mut inner_read,
                            self.st_local,
                            self.rec_idx,
                            self.field_map,
                            self.coll,
                            self.records,
                            self.temp_locals,
                            out,
                        );
                        if let RExprKind::ReadLocal(tmp_val) = inner_read.kind {
                            let rhs = std::mem::replace(
                                value,
                                ResolvedExpr {
                                    span: *span,
                                    vt: VT::Unit,
                                    kind: RExprKind::Unit,
                                },
                            );
                            out.push(RStmt::Assign {
                                local: tmp_val,
                                path: path.clone(),
                                value: rhs,
                                span: *span,
                            });
                            out.push(RStmt::Assign {
                                local: self.st_local,
                                path: vec![(self.rec_idx, fi)],
                                value: ResolvedExpr {
                                    span: *span,
                                    vt: VT::Variant(opt_vi),
                                    kind: RExprKind::VariantCtor {
                                        variant: opt_vi,
                                        disc: 0,
                                        payload: Some(Box::new(ResolvedExpr {
                                            span: *span,
                                            vt: orig_vt,
                                            kind: RExprKind::ReadLocal(tmp_val),
                                        })),
                                    },
                                },
                                span: *span,
                            });
                            return;
                        }
                    } else {
                        *local = self.st_local;
                        let mut new_path = vec![(self.rec_idx, fi)];
                        new_path.extend_from_slice(path);
                        *path = new_path;
                    }
                }
            }
            RStmt::ExprStmt { value, .. } | RStmt::Fail { value, .. } => {
                rewrite_expr_reads_to_st(
                    value,
                    self.st_local,
                    self.rec_idx,
                    self.field_map,
                    self.coll,
                    self.records,
                    self.temp_locals,
                    out,
                );
            }
            RStmt::Return { span, .. } => {
                let sp = *span;
                if self.coll.ordinary_auto {
                    out.extend(clear_generator_fields(self.rec_idx, self.records, sp));
                }
                out.push(self.set_state_stmt(-1, sp));
                out.push(RStmt::Return {
                    value: ResolvedExpr {
                        span: sp,
                        vt: self.opt_vt,
                        kind: RExprKind::VariantCtor {
                            variant: self.opt_vi,
                            disc: 1,
                            payload: None,
                        },
                    },
                    span: sp,
                });
                return;
            }
            RStmt::Break { target, span } => {
                if let Some(t) = target {
                    if let Some(&(_, _, after)) =
                        self.yield_loops.iter().rev().find(|(lr, _, _)| lr == t)
                    {
                        let sp = *span;
                        out.push(self.set_state_stmt(after, sp));
                        out.push(RStmt::Continue {
                            target: Some(if self.coll.ordinary_auto {
                                GENERATOR_DISPATCH_LOOP
                            } else {
                                LoopRef(0)
                            }),
                            span: sp,
                        });
                        return;
                    }
                }
            }
            RStmt::Continue { target, span } => {
                if let Some(t) = target {
                    if let Some(&(_, head, _)) =
                        self.yield_loops.iter().rev().find(|(lr, _, _)| lr == t)
                    {
                        let sp = *span;
                        out.push(self.set_state_stmt(head, sp));
                        out.push(RStmt::Continue {
                            target: Some(if self.coll.ordinary_auto {
                                GENERATOR_DISPATCH_LOOP
                            } else {
                                LoopRef(0)
                            }),
                            span: sp,
                        });
                        return;
                    }
                }
            }
            RStmt::If {
                cond, then, els, ..
            } => {
                rewrite_expr_reads_to_st(
                    cond,
                    self.st_local,
                    self.rec_idx,
                    self.field_map,
                    self.coll,
                    self.records,
                    self.temp_locals,
                    out,
                );
                let mut then_new = Vec::new();
                for ts in std::mem::take(&mut then.stmts) {
                    self.rewrite_non_yield_stmt(ts, &mut then_new);
                }
                then.stmts = then_new;
                if let Some(eb) = els {
                    let mut els_new = Vec::new();
                    for es in std::mem::take(&mut eb.stmts) {
                        self.rewrite_non_yield_stmt(es, &mut els_new);
                    }
                    eb.stmts = els_new;
                }
            }
            RStmt::While { cond, body, .. } => {
                rewrite_expr_reads_to_st(
                    cond,
                    self.st_local,
                    self.rec_idx,
                    self.field_map,
                    self.coll,
                    self.records,
                    self.temp_locals,
                    out,
                );
                let mut bnew = Vec::new();
                for bs in std::mem::take(&mut body.stmts) {
                    self.rewrite_non_yield_stmt(bs, &mut bnew);
                }
                body.stmts = bnew;
            }
            RStmt::Loop { body, .. } => {
                let mut bnew = Vec::new();
                for bs in std::mem::take(&mut body.stmts) {
                    self.rewrite_non_yield_stmt(bs, &mut bnew);
                }
                body.stmts = bnew;
            }
            RStmt::EndView { .. } => {}
        }
        out.push(s);
    }

    // Replay a language error recorded by the generator's structured control
    // lowering. The close driver handles it independently of resource exits.
    fn emit_close_error(&mut self, span: Span, out: &mut Vec<RStmt>) {
        if let Some((ck, ce)) = self.ctrl_locals {
            if self.field_map.contains_key(&ck.0) && self.field_map.contains_key(&ce.0) {
                let cond = ResolvedExpr {
                    span,
                    vt: VT::Bool,
                    kind: RExprKind::Binary {
                        op: ast::BinOp::Eq,
                        lhs: Box::new(ResolvedExpr {
                            span,
                            vt: VT::I32,
                            kind: RExprKind::ReadLocal(ck),
                        }),
                        rhs: Box::new(ResolvedExpr {
                            span,
                            vt: VT::I32,
                            kind: RExprKind::IntLit(4),
                        }),
                    },
                };
                let fail = RStmt::Fail {
                    value: ResolvedExpr {
                        span,
                        vt: VT::StrOwned,
                        kind: RExprKind::Move {
                            inner: Box::new(ResolvedExpr {
                                span,
                                vt: VT::StrOwned,
                                kind: RExprKind::ReadLocal(ce),
                            }),
                        },
                    },
                    span,
                };
                let dispatch = RStmt::If {
                    cond,
                    then: RBlock {
                        stmts: vec![fail],
                        span,
                    },
                    els: None,
                    span,
                };
                self.rewrite_non_yield_stmt(dispatch, out);
            }
        }
    }

    fn lower_block(
        &mut self,
        cur_idx: usize,
        mut block: RBlock,
        fallthrough_state: Option<i32>,
    ) -> usize {
        let mut cur = cur_idx;
        for stmt in std::mem::take(&mut block.stmts) {
            if !rstmt_has_yield(&stmt) {
                if let RStmt::Loop {
                    target: fl, body, ..
                } = &stmt
                {
                    if self.try_finally_pairs.iter().any(|&(_, f)| f == *fl) {
                        let mut fstmts = Vec::new();
                        if self.coll.ordinary_auto {
                            // Keep the finally's loop: an explicit fail may
                            // break out before its last statement.
                            if let Some((kind, _)) = self.ctrl_locals {
                                self.rewrite_non_yield_stmt(
                                    RStmt::Assign {
                                        local: kind,
                                        path: Vec::new(),
                                        value: ResolvedExpr {
                                            span: body.span,
                                            vt: VT::I32,
                                            kind: RExprKind::IntLit(0),
                                        },
                                        span: body.span,
                                    },
                                    &mut fstmts,
                                );
                            }
                            self.rewrite_non_yield_stmt(stmt.clone(), &mut fstmts);
                        } else {
                            let mut fin_stmts = body.stmts.clone();
                            if matches!(
                                fin_stmts.last(),
                                Some(RStmt::Break { target: Some(t), .. }) if *t == *fl
                            ) {
                                fin_stmts.pop();
                            }
                            for fs in fin_stmts {
                                self.rewrite_non_yield_stmt(fs, &mut fstmts);
                            }
                        }
                        self.emit_close_error(body.span, &mut fstmts);
                        self.fin_loop_stmts.insert(
                            fl.0,
                            RBlock {
                                stmts: fstmts,
                                span: body.span,
                            },
                        );
                    }
                }
                match &stmt {
                    RStmt::Return { .. } => {
                        let mut tmp = Vec::new();
                        self.rewrite_non_yield_stmt(stmt, &mut tmp);
                        // rewrite_non_yield_stmt produces `[set_state(-1), return None]`
                        self.states[cur].stmts.extend(tmp);
                        self.states[cur].term = GenStateTerm::Terminated;
                        return cur;
                    }
                    RStmt::Fail { .. } => {
                        let mut tmp = Vec::new();
                        self.rewrite_non_yield_stmt(stmt, &mut tmp);
                        self.states[cur].stmts.extend(tmp);
                        self.states[cur].term = GenStateTerm::Terminated;
                        return cur;
                    }
                    RStmt::Break {
                        target: Some(t), ..
                    } => {
                        if let Some(&(_, _, after)) =
                            self.yield_loops.iter().rev().find(|(lr, _, _)| lr == t)
                        {
                            self.states[cur].term = GenStateTerm::Goto(after);
                            return cur;
                        }
                    }
                    RStmt::Continue {
                        target: Some(t), ..
                    } => {
                        if let Some(&(_, head, _)) =
                            self.yield_loops.iter().rev().find(|(lr, _, _)| lr == t)
                        {
                            self.states[cur].term = GenStateTerm::Goto(head);
                            return cur;
                        }
                    }
                    _ => {}
                }
                let mut pre = Vec::new();
                self.rewrite_non_yield_stmt(stmt, &mut pre);
                self.states[cur].stmts.extend(pre);
                continue;
            }
            match stmt {
                RStmt::ExprStmt { mut value, span } => {
                    if let RExprKind::CallIntrinsic { symbol, mut args } =
                        std::mem::replace(&mut value.kind, RExprKind::Unit)
                    {
                        if symbol == "__ace_yield" && args.len() == 1 {
                            let mut yval = args.remove(0);
                            let mut pre = Vec::new();
                            rewrite_expr_reads_to_st(
                                &mut yval,
                                self.st_local,
                                self.rec_idx,
                                self.field_map,
                                self.coll,
                                self.records,
                                self.temp_locals,
                                &mut pre,
                            );
                            self.states[cur].stmts.extend(pre);
                            let next_s = self.new_state();
                            if !self.active_fin_loops.is_empty() {
                                self.suspended_fin_loops.insert(
                                    next_s as i32,
                                    self.active_fin_loops.iter().rev().copied().collect(),
                                );
                            }
                            self.states[cur].term = GenStateTerm::Yield {
                                value: yval,
                                next_state: next_s as i32,
                                span,
                            };
                            cur = next_s;
                            continue;
                        }
                    }
                }
                RStmt::If {
                    mut cond,
                    then,
                    els,
                    ..
                } => {
                    let mut pre = Vec::new();
                    rewrite_expr_reads_to_st(
                        &mut cond,
                        self.st_local,
                        self.rec_idx,
                        self.field_map,
                        self.coll,
                        self.records,
                        self.temp_locals,
                        &mut pre,
                    );
                    self.states[cur].stmts.extend(pre);
                    let then_s = self.new_state();
                    let join_s = self.new_state();
                    let else_s = if els.is_some() {
                        self.new_state()
                    } else {
                        join_s
                    };
                    self.states[cur].term = GenStateTerm::Branch {
                        cond,
                        then_state: then_s as i32,
                        else_state: else_s as i32,
                    };
                    self.lower_block(then_s, then, Some(join_s as i32));
                    if let Some(eb) = els {
                        self.lower_block(else_s, eb, Some(join_s as i32));
                    }
                    cur = join_s;
                }
                RStmt::Loop { body, target, .. } => {
                    let head_s = self.new_state();
                    let after_s = self.new_state();
                    self.states[cur].term = GenStateTerm::Goto(head_s as i32);
                    let matching_fin = self
                        .try_finally_pairs
                        .iter()
                        .find(|&&(tl, _)| tl == target)
                        .map(|&(_, fl)| fl);
                    if let Some(fl) = matching_fin {
                        self.active_fin_loops.push(fl);
                    }
                    self.yield_loops
                        .push((target, head_s as i32, after_s as i32));
                    self.lower_block(head_s, body, Some(head_s as i32));
                    self.yield_loops.pop();
                    if matching_fin.is_some() {
                        self.active_fin_loops.pop();
                    }
                    cur = after_s;
                }
                RStmt::While {
                    mut cond,
                    body,
                    target,
                    ..
                } => {
                    let head_s = self.new_state();
                    let body_s = self.new_state();
                    let after_s = self.new_state();
                    self.states[cur].term = GenStateTerm::Goto(head_s as i32);
                    let mut pre = Vec::new();
                    rewrite_expr_reads_to_st(
                        &mut cond,
                        self.st_local,
                        self.rec_idx,
                        self.field_map,
                        self.coll,
                        self.records,
                        self.temp_locals,
                        &mut pre,
                    );
                    self.states[head_s].stmts.extend(pre);
                    self.states[head_s].term = GenStateTerm::Branch {
                        cond,
                        then_state: body_s as i32,
                        else_state: after_s as i32,
                    };
                    self.yield_loops
                        .push((target, head_s as i32, after_s as i32));
                    self.lower_block(body_s, body, Some(head_s as i32));
                    self.yield_loops.pop();
                    cur = after_s;
                }
                _ => {}
            }
        }
        if let Some(next_id) = fallthrough_state {
            if matches!(self.states[cur].term, GenStateTerm::Done) {
                self.states[cur].term = GenStateTerm::Goto(next_id);
            }
        }
        cur
    }
}

#[derive(Clone, Debug)]
pub(super) struct ScopedPrefix {
    body: Vec<RStmt>,
    inputs: BTreeSet<usize>,
    initialized: BTreeSet<usize>,
}

pub(super) fn generator_borrow_param(mode: ast::ParamMode, vt: VT) -> bool {
    mode == ast::ParamMode::Mut
        || vt == VT::Str
        || (mode != ast::ParamMode::Move && matches!(vt, VT::Rec(_)))
}

/// Split the pre-suspension prefix from a scoped generator. Its direct
/// for-in consumer calls it exactly when it is ready to request the first
/// item. The resumed state carries only owned values computed by the prefix.
pub(super) fn extract_scoped_prefix(
    resolved: &mut ResolvedFn,
    diags: &mut Vec<Diagnostic>,
) -> Option<ScopedPrefix> {
    let inputs: BTreeSet<_> = resolved
        .locals
        .iter()
        .take(resolved.params.len())
        .enumerate()
        .filter_map(|(index, decl)| generator_borrow_param(decl.mode, decl.vt).then_some(index))
        .collect();
    let name_span = resolved.name_span;
    let error = |span, message| {
        Diagnostic::new(Stage::Bind, "source.generator-borrow-param", message, span)
    };
    let Some(first_yield) = resolved.body.stmts.iter().position(rstmt_has_yield) else {
        diags.push(error(name_span, "a scoped generator requires a yield"));
        return None;
    };
    // A direct first yield computes its operand in the borrowed prefix.
    // A compound step still runs lazily through the ordinary state machine;
    // only its preceding, suspension-free statements can access the input.
    let yielded = match &mut resolved.body.stmts[first_yield] {
        RStmt::ExprStmt {
            value:
                ResolvedExpr {
                    kind: RExprKind::CallIntrinsic { args, .. },
                    ..
                },
            ..
        } if args.len() == 1 => args.pop(),
        _ => None,
    };

    let mut continued = BTreeSet::new();
    visit_local_refs_stmts(&mut resolved.body.stmts[first_yield..], &mut |local| {
        continued.insert(local.0);
    });
    if let Some(&local) = inputs.intersection(&continued).next() {
        diags.push(error(
            resolved.locals[local].span,
            "borrowed input is used after suspension",
        ));
    }

    let mut prefix = ScopedPrefix {
        body: Vec::new(),
        inputs,
        initialized: BTreeSet::new(),
    };
    for stmt in &mut resolved.body.stmts[..first_yield] {
        if let RStmt::Let { local, value, .. } = stmt {
            if continued.contains(&local.0) {
                let mut derived_borrow = false;
                visit_local_refs_expr(value, &mut |local| {
                    derived_borrow |= prefix.inputs.contains(&local.0)
                });
                let borrowed_ty = matches!(value.vt, VT::Str | VT::Rec(_) | VT::Function(_));
                let explicit_clone = matches!(value.kind, RExprKind::RecordClone { .. });
                if value.vt == VT::Str || (derived_borrow && borrowed_ty && !explicit_clone) {
                    diags.push(error(
                        value.span,
                        "a view computed from a borrowed input crosses suspension",
                    ));
                }
                prefix.initialized.insert(local.0);
            }
        }
    }
    prefix.body.extend(resolved.body.stmts.drain(..first_yield));
    if let Some(mut yielded) = yielded {
        if matches!(yielded.vt, VT::Str | VT::Rec(_) | VT::Function(_)) {
            let mut derived_borrow = false;
            visit_local_refs_expr(&mut yielded, &mut |local| {
                derived_borrow |= prefix.inputs.contains(&local.0)
            });
            if derived_borrow && !matches!(yielded.kind, RExprKind::RecordClone { .. }) {
                diags.push(error(
                    yielded.span,
                    "a borrowed input cannot be yielded as an owner",
                ));
            }
        }
        let local = LocalRef(resolved.locals.len());
        let span = yielded.span;
        let vt = yielded.vt;
        resolved.locals.push(LocalDecl {
            name: "__scoped_yield".into(),
            vt,
            span,
            mutable: false,
            is_param: false,
            param_index: None,
            capture_index: None,
            cell: false,
            is_capture: false,
            mode: ast::ParamMode::Default,
        });
        let RStmt::ExprStmt {
            value:
                ResolvedExpr {
                    kind: RExprKind::CallIntrinsic { args, .. },
                    ..
                },
            ..
        } = &mut resolved.body.stmts[0]
        else {
            unreachable!("yield checked above")
        };
        args.push(ResolvedExpr {
            span,
            vt,
            kind: RExprKind::ReadLocal(local),
        });
        prefix.body.push(RStmt::Let {
            local,
            value: yielded,
            span,
        });
        prefix.initialized.insert(local.0);
    }
    Some(prefix)
}

/// Transform a resolved generator `ResolvedFn` into its constructor (`return __ace_iter_T { ... }`),
/// appending persistent local fields to `records[iter_rec_idx]` and recording its states for
/// `__ace_iter_next` / `__ace_iter_close`.
pub(super) fn finalize_one_generator(
    resolved_fn: &mut ResolvedFn,
    meta_idx: usize,
    gen_id: i32,
    try_finally_pairs: &[(LoopRef, LoopRef)],
    prefix: Option<ScopedPrefix>,
    reg: &mut AggIterRegistry,
    records: &mut [ResolvedRecord],
    coll: &mut CollTables,
) {
    let rec_idx = reg.by_elem[meta_idx].rec_idx;
    let opt_vt = reg.by_elem[meta_idx].opt_vt;
    let opt_vi = match opt_vt {
        VT::Variant(vi) => vi,
        _ => unreachable!(),
    };
    let mut excluded_from_record = BTreeSet::new();
    collect_guard_locals_block(&resolved_fn.body, &mut excluded_from_record);

    let mut field_map: BTreeMap<usize, (usize, VT, Option<(usize, VT)>)> = BTreeMap::new();
    let param_count = resolved_fn.params.len();
    for (li, decl) in resolved_fn.locals.iter().enumerate() {
        if prefix
            .as_ref()
            .is_some_and(|prefix| prefix.inputs.contains(&li))
        {
            continue;
        }
        // Keep guard/mut locals local to each step if they are NOT parameters,
        // otherwise params & ordinary user/control locals persist across yields.
        if li >= param_count && excluded_from_record.contains(&li) {
            continue;
        }
        if decl.vt == VT::Unit {
            continue;
        }
        let field_name = format!("__g{gen_id}_l{li}");
        let fi = records[rec_idx].fields.len();
        if is_owned_or_agg_type(decl.vt) {
            let opt_vi = coll.intern_variant(
                "Option",
                decl.span,
                vec![
                    ("Some".to_string(), Some(decl.vt)),
                    ("None".to_string(), None),
                ],
            );
            records[rec_idx].fields.push(ResolvedField {
                name: field_name,
                vt: VT::Variant(opt_vi),
                readonly: false,
                span: decl.span,
            });
            field_map.insert(li, (fi, decl.vt, Some((opt_vi, decl.vt))));
        } else {
            records[rec_idx].fields.push(ResolvedField {
                name: field_name,
                vt: decl.vt,
                readonly: false,
                span: decl.span,
            });
            field_map.insert(li, (fi, decl.vt, None));
        }
    }

    // Parameter 0 of `__ace_iter_next` will be `LocalRef(0)` (`__it: mut __ace_iter_T`).
    // Any non-mapped locals (e.g. single-step VariantGuardTest temps) get fresh step_locals
    // starting at `LocalRef(1)`.
    let st_local = LocalRef(0);
    let mut step_locals = vec![LocalDecl {
        name: "__it".to_string(),
        vt: VT::Rec(rec_idx),
        mutable: true,
        is_param: true,
        param_index: Some(0),
        capture_index: None,
        cell: false,
        is_capture: false,
        mode: ast::ParamMode::Mut,
        span: resolved_fn.item_span,
    }];
    let mut step_remap: BTreeMap<usize, LocalRef> = BTreeMap::new();
    // Reserve a separate index range for the synthetic step locals while
    // rewriting the source body. A new step-local ID must never be mistaken
    // for a source local stored in the iterator record.
    let persistent_base = resolved_fn.locals.len() + 1;
    for &li in field_map.keys() {
        step_remap.insert(li, LocalRef(persistent_base + li));
    }
    for (li, decl) in resolved_fn.locals.iter().enumerate() {
        if !field_map.contains_key(&li) && decl.vt != VT::Unit {
            let new_idx = step_locals.len();
            let mut d = decl.clone();
            d.is_param = false;
            d.param_index = None;
            step_locals.push(d);
            step_remap.insert(li, LocalRef(new_idx));
        }
    }

    // PLAN-965 (F-965-R1-03): the resolver's control-state locals, when this
    // generator has any try/catch/finally, so a replayed close can dispatch a
    // pending language error instead of dropping it.
    let ctrl_locals = {
        let kind = resolved_fn
            .locals
            .iter()
            .position(|d| d.name.starts_with("__agg_ck_"));
        let err = resolved_fn
            .locals
            .iter()
            .position(|d| d.name.starts_with("__agg_ce_"));
        match (kind, err) {
            (Some(k), Some(e)) => step_remap.get(&k).copied().zip(step_remap.get(&e).copied()),
            _ => None,
        }
    };

    let mut orig_body = std::mem::replace(
        &mut resolved_fn.body,
        RBlock {
            stmts: Vec::new(),
            span: resolved_fn.item_span,
        },
    );
    if !step_remap.is_empty() {
        visit_local_refs_stmts(&mut orig_body.stmts, &mut |local| {
            if let Some(&mapped) = step_remap.get(&local.0) {
                *local = mapped;
            }
        });
    }

    let persistent_fields = field_map
        .iter()
        .map(|(&local, &field)| (persistent_base + local, field))
        .collect();
    let mut builder = StateBuilder {
        st_local,
        rec_idx,
        opt_vt,
        opt_vi,
        field_map: &persistent_fields,
        coll,
        records,
        temp_locals: &mut step_locals,
        states: Vec::new(),
        yield_loops: Vec::new(),
        try_finally_pairs,
        active_fin_loops: Vec::new(),
        suspended_fin_loops: BTreeMap::new(),
        fin_loop_stmts: BTreeMap::new(),
        ctrl_locals,
    };
    let s0 = builder.new_state();
    builder.lower_block(s0, orig_body, None);
    let states = builder.states;
    let mut close_finally_map = Vec::new();
    let mut close_cleanup_blocks = Vec::new();
    for (state_id, fin_lrs) in builder.suspended_fin_loops {
        let mut cstmts = Vec::new();
        for fl in fin_lrs {
            if let Some(fs) = builder.fin_loop_stmts.get(&fl.0) {
                cstmts.push(fs.clone());
            }
        }
        if !cstmts.is_empty() {
            let bidx = close_cleanup_blocks.len();
            close_cleanup_blocks.push(cstmts);
            close_finally_map.push((state_id, bidx));
        }
    }
    let instance_step_locals = step_locals.into_iter().skip(1).collect();

    reg.by_elem[meta_idx].instances.push(GenInstanceData {
        gen_id,
        states,
        step_locals: instance_step_locals,
        field_map,
        close_finally_map,
        close_cleanup_blocks,
        prefix,
    });
}

/// After all generator functions have added their fields to `records[rec_idx]`:
/// 1. Fill every generator `ResolvedFn` body with `return __ace_iter_<T> { ... }`.
/// 2. Synthesize `__ace_iter_next_<T>` and `__ace_iter_close_<T>` `ResolvedFn`s.
pub(super) fn build_all_generator_fns(
    fns: &mut Vec<ResolvedFn>,
    reg: &AggIterRegistry,
    records: &[ResolvedRecord],
    coll: &mut CollTables,
) {
    // Step 1: Rewrite generator entry functions -> construct initial `__ace_iter_<T>` record
    for (&fn_idx, &(meta_idx, gen_id)) in &reg.gen_fns {
        let meta = &reg.by_elem[meta_idx];
        let rec_idx = meta.rec_idx;
        let inst = meta
            .instances
            .iter()
            .find(|i| i.gen_id == gen_id)
            .expect("generator instance recorded");
        let gen_fn = &mut fns[fn_idx];
        let span = gen_fn.item_span;
        let param_count = gen_fn.params.len();
        let mut fields = Vec::with_capacity(records[rec_idx].fields.len());
        for (fi, rf) in records[rec_idx].fields.iter().enumerate() {
            let val = if rf.name == "__state" {
                ResolvedExpr {
                    span,
                    vt: VT::I32,
                    kind: RExprKind::IntLit(0),
                }
            } else if rf.name == "__gen_id" {
                ResolvedExpr {
                    span,
                    vt: VT::I32,
                    kind: RExprKind::IntLit(gen_id),
                }
            } else if let Some((&li, &(_, _, opt_wrap))) =
                inst.field_map.iter().find(|(_, &(mfi, _, _))| mfi == fi)
            {
                if li < param_count
                    || inst
                        .prefix
                        .as_ref()
                        .is_some_and(|prefix| prefix.initialized.contains(&li))
                {
                    let read_p = ResolvedExpr {
                        span,
                        vt: gen_fn.locals[li].vt,
                        kind: RExprKind::ReadLocal(LocalRef(li)),
                    };
                    if let Some((opt_vi, _)) = opt_wrap {
                        ResolvedExpr {
                            span,
                            vt: VT::Variant(opt_vi),
                            kind: RExprKind::VariantCtor {
                                variant: opt_vi,
                                disc: 0,
                                payload: Some(Box::new(read_p)),
                            },
                        }
                    } else {
                        read_p
                    }
                } else {
                    dummy_expr_for_vt(rf.vt, records, coll, span, 0)
                }
            } else {
                dummy_expr_for_vt(rf.vt, records, coll, span, 0)
            };
            fields.push((rf.name.clone(), val));
        }
        gen_fn.result = VT::Rec(rec_idx);
        let mut stmts = if let Some(prefix) = &inst.prefix {
            prefix.body.clone()
        } else {
            gen_fn.locals.truncate(param_count);
            Vec::new()
        };
        stmts.push(RStmt::Return {
            value: ResolvedExpr {
                span,
                vt: VT::Rec(rec_idx),
                kind: RExprKind::CtorNamed {
                    rec: rec_idx,
                    fields,
                },
            },
            span,
        });
        gen_fn.body = RBlock { stmts, span };
    }

    // Step 2: Emit `__ace_iter_next` and `__ace_iter_close` per element type in index order
    for meta in &reg.by_elem {
        let span = Span { start: 0, end: 0 };
        let rec_idx = meta.rec_idx;
        let rec_vt = VT::Rec(rec_idx);
        let rec_name = records[rec_idx].name.clone();

        // Build `__ace_iter_next`
        let next_fn = build_next_fn(meta, &rec_name, rec_vt, records, coll.ordinary_auto, span);
        let close_fn = build_close_fn(meta, &rec_name, rec_vt, records, coll.ordinary_auto, span);
        debug_assert_eq!(fns.len(), meta.next_fn_index);
        fns.push(next_fn);
        debug_assert_eq!(fns.len(), meta.close_fn_index);
        fns.push(close_fn);
        if let Some(index) = meta.retired_fn_index {
            debug_assert_eq!(fns.len(), index);
            fns.push(build_retired_fn(meta, &rec_name, records, coll, span));
        }
    }
}

fn build_next_fn(
    meta: &GenElemMeta,
    rec_name: &str,
    rec_vt: VT,
    records: &[ResolvedRecord],
    ordinary_auto: bool,
    span: Span,
) -> ResolvedFn {
    let rec_idx = meta.rec_idx;
    let opt_vi = match meta.opt_vt {
        VT::Variant(vi) => vi,
        _ => unreachable!(),
    };
    let st_local = LocalRef(0);
    let mut locals = vec![LocalDecl {
        name: "__it".to_string(),
        vt: rec_vt,
        mutable: true,
        is_param: true,
        param_index: Some(0),
        capture_index: None,
        cell: false,
        is_capture: false,
        mode: ast::ParamMode::Mut,
        span,
    }];
    let disp_loop = LoopRef(0);
    let mut loop_count = 1;
    let none_expr = ResolvedExpr {
        span,
        vt: meta.opt_vt,
        kind: RExprKind::VariantCtor {
            variant: opt_vi,
            disc: 1,
            payload: None,
        },
    };
    let read_state = |_name: &str, fi: usize| ResolvedExpr {
        span,
        vt: VT::I32,
        kind: RExprKind::FieldGet {
            base: Box::new(ResolvedExpr {
                span,
                vt: rec_vt,
                kind: RExprKind::ReadLocal(st_local),
            }),
            path: vec![(rec_idx, fi)],
        },
    };
    let _ = read_state;
    let field_i32 = |fi: usize| ResolvedExpr {
        span,
        vt: VT::I32,
        kind: RExprKind::FieldGet {
            base: Box::new(ResolvedExpr {
                span,
                vt: rec_vt,
                kind: RExprKind::ReadLocal(st_local),
            }),
            path: vec![(rec_idx, fi)],
        },
    };
    let set_state = |new_s: i32| RStmt::Assign {
        local: st_local,
        path: vec![(rec_idx, 0)],
        value: ResolvedExpr {
            span,
            vt: VT::I32,
            kind: RExprKind::IntLit(new_s),
        },
        span,
    };

    let mut gen_chain: Vec<RStmt> = vec![RStmt::Break {
        target: Some(disp_loop),
        span,
    }];

    for inst in meta.instances.iter().rev() {
        let step_offset = locals.len() - 1;
        for d in &inst.step_locals {
            locals.push(d.clone());
        }
        let mut state_chain: Vec<RStmt> = vec![
            set_state(-1),
            RStmt::Return {
                value: none_expr.clone(),
                span,
            },
        ];
        for sb in inst.states.iter().rev() {
            let mut stmts = sb.stmts.clone();
            if step_offset > 0 {
                offset_step_locals_stmts(&mut stmts, step_offset);
            }
            if ordinary_auto {
                // Each generator's source loops are local to its body. The
                // shared next function owns a fresh namespace per state.
                renumber_replay_loops(
                    &mut stmts,
                    &mut loop_count,
                    &mut BTreeMap::from([(GENERATOR_DISPATCH_LOOP.0, disp_loop)]),
                );
            }
            match &sb.term {
                GenStateTerm::Goto(next_id) => {
                    stmts.push(set_state(*next_id));
                    stmts.push(RStmt::Continue {
                        target: Some(disp_loop),
                        span,
                    });
                }
                GenStateTerm::Branch {
                    cond,
                    then_state,
                    else_state,
                } => {
                    let mut cond_c = cond.clone();
                    if step_offset > 0 {
                        offset_step_locals_expr(&mut cond_c, step_offset);
                    }
                    stmts.push(RStmt::If {
                        cond: cond_c,
                        then: RBlock {
                            stmts: vec![
                                set_state(*then_state),
                                RStmt::Continue {
                                    target: Some(disp_loop),
                                    span,
                                },
                            ],
                            span,
                        },
                        els: Some(RBlock {
                            stmts: vec![
                                set_state(*else_state),
                                RStmt::Continue {
                                    target: Some(disp_loop),
                                    span,
                                },
                            ],
                            span,
                        }),
                        span,
                    });
                }
                GenStateTerm::Yield {
                    value,
                    next_state,
                    span: yspan,
                } => {
                    let mut yval = value.clone();
                    if step_offset > 0 {
                        offset_step_locals_expr(&mut yval, step_offset);
                    }
                    // Materialize yield value into a local BEFORE updating `__state`,
                    // in case value reads `st` or has expressions.
                    let y_tmp = LocalRef(locals.len());
                    locals.push(LocalDecl {
                        name: format!("__yv_{}", locals.len()),
                        vt: meta.elem_vt,
                        mutable: false,
                        is_param: false,
                        param_index: None,
                        capture_index: None,
                        cell: false,
                        is_capture: false,
                        mode: ast::ParamMode::Default,
                        span: *yspan,
                    });
                    stmts.push(RStmt::Let {
                        local: y_tmp,
                        value: yval,
                        span: *yspan,
                    });
                    stmts.push(set_state(*next_state));
                    stmts.push(RStmt::Return {
                        value: ResolvedExpr {
                            span: *yspan,
                            vt: meta.opt_vt,
                            kind: RExprKind::VariantCtor {
                                variant: opt_vi,
                                disc: 0,
                                payload: Some(Box::new(ResolvedExpr {
                                    span: *yspan,
                                    vt: meta.elem_vt,
                                    kind: RExprKind::ReadLocal(y_tmp),
                                })),
                            },
                        },
                        span: *yspan,
                    });
                }
                GenStateTerm::Terminated => {}
                GenStateTerm::Done => {
                    if ordinary_auto {
                        stmts.extend(clear_generator_fields(rec_idx, records, span));
                    }
                    stmts.push(set_state(-1));
                    stmts.push(RStmt::Return {
                        value: none_expr.clone(),
                        span,
                    });
                }
            }
            let cond = ResolvedExpr {
                span,
                vt: VT::Bool,
                kind: RExprKind::Binary {
                    op: ast::BinOp::Eq,
                    lhs: Box::new(field_i32(0)),
                    rhs: Box::new(ResolvedExpr {
                        span,
                        vt: VT::I32,
                        kind: RExprKind::IntLit(sb.id),
                    }),
                },
            };
            state_chain = vec![RStmt::If {
                cond,
                then: RBlock { stmts, span },
                els: Some(RBlock {
                    stmts: state_chain,
                    span,
                }),
                span,
            }];
        }
        let gen_cond = ResolvedExpr {
            span,
            vt: VT::Bool,
            kind: RExprKind::Binary {
                op: ast::BinOp::Eq,
                lhs: Box::new(field_i32(1)),
                rhs: Box::new(ResolvedExpr {
                    span,
                    vt: VT::I32,
                    kind: RExprKind::IntLit(inst.gen_id),
                }),
            },
        };
        gen_chain = vec![RStmt::If {
            cond: gen_cond,
            then: RBlock {
                stmts: state_chain,
                span,
            },
            els: Some(RBlock {
                stmts: gen_chain,
                span,
            }),
            span,
        }];
    }

    ResolvedFn {
        name: format!("{rec_name}__next"),
        name_span: span,
        item_span: span,
        param_names: vec!["__it".to_string()],
        params: vec![rec_vt],
        param_modes: vec![true],
        result: meta.opt_vt,
        locals,
        body: RBlock {
            stmts: vec![
                RStmt::Loop {
                    body: RBlock {
                        stmts: gen_chain,
                        span,
                    },
                    span,
                    target: disp_loop,
                    unwind: None,
                },
                RStmt::Return {
                    value: none_expr,
                    span,
                },
            ],
            span,
        },
        loop_count,
        used_intrinsics: BTreeSet::new(),
        receiver: ast::Receiver::Free,
        owner_rec: None,
        owner_var: None,
    }
}

fn iter_field(rec_idx: usize, field: usize, vt: VT, span: Span) -> ResolvedExpr {
    ResolvedExpr {
        span,
        vt,
        kind: RExprKind::FieldGet {
            base: Box::new(ResolvedExpr {
                span,
                vt: VT::Rec(rec_idx),
                kind: RExprKind::ReadLocal(LocalRef(0)),
            }),
            path: vec![(rec_idx, field)],
        },
    }
}

fn clear_generator_fields(
    rec_idx: usize,
    records: &[ResolvedRecord],
    span: Span,
) -> impl Iterator<Item = RStmt> + '_ {
    records[rec_idx]
        .fields
        .iter()
        .enumerate()
        .skip(2)
        .filter_map(move |(field_index, field)| {
            let VT::Variant(option) = field.vt else {
                return None;
            };
            Some(RStmt::Assign {
                local: LocalRef(0),
                path: vec![(rec_idx, field_index)],
                value: ResolvedExpr {
                    span,
                    vt: field.vt,
                    kind: RExprKind::VariantCtor {
                        variant: option,
                        disc: 1,
                        payload: None,
                    },
                },
                span,
            })
        })
}

fn close_state(rec_idx: usize, span: Span) -> RStmt {
    RStmt::Assign {
        local: LocalRef(0),
        path: vec![(rec_idx, 0)],
        value: ResolvedExpr {
            span,
            vt: VT::I32,
            kind: RExprKind::IntLit(-1),
        },
        span,
    }
}

fn close_local(
    locals: &mut Vec<LocalDecl>,
    name: &str,
    vt: VT,
    mutable: bool,
    span: Span,
) -> LocalRef {
    let local = LocalRef(locals.len());
    locals.push(LocalDecl {
        name: name.into(),
        vt,
        mutable,
        is_param: false,
        param_index: None,
        capture_index: None,
        cell: false,
        is_capture: false,
        mode: ast::ParamMode::Default,
        span,
    });
    local
}

/// A finally body may be replayed from more than one suspended state. Give
/// each replay its own loop IDs while retaining the original break targets.
fn renumber_replay_loops(
    stmts: &mut [RStmt],
    next_loop: &mut usize,
    active: &mut BTreeMap<usize, LoopRef>,
) {
    for stmt in stmts {
        match stmt {
            RStmt::Loop { target, body, .. } | RStmt::While { target, body, .. } => {
                let original = target.0;
                *target = LoopRef(*next_loop);
                *next_loop += 1;
                let outer = active.insert(original, *target);
                renumber_replay_loops(&mut body.stmts, next_loop, active);
                if let Some(outer) = outer {
                    active.insert(original, outer);
                } else {
                    active.remove(&original);
                }
            }
            RStmt::If { then, els, .. } => {
                renumber_replay_loops(&mut then.stmts, next_loop, active);
                if let Some(els) = els {
                    renumber_replay_loops(&mut els.stmts, next_loop, active);
                }
            }
            RStmt::Break {
                target: Some(target),
                ..
            }
            | RStmt::Continue {
                target: Some(target),
                ..
            } => {
                if let Some(&mapped) = active.get(&target.0) {
                    *target = mapped;
                }
            }
            _ => {}
        }
    }
}

fn build_close_fn(
    meta: &GenElemMeta,
    rec_name: &str,
    rec_vt: VT,
    records: &[ResolvedRecord],
    ordinary_auto: bool,
    span: Span,
) -> ResolvedFn {
    let rec_idx = meta.rec_idx;
    let st_local = LocalRef(0);
    let mut locals = vec![LocalDecl {
        name: "__it".to_string(),
        vt: rec_vt,
        mutable: true,
        is_param: true,
        param_index: Some(0),
        capture_index: None,
        cell: false,
        is_capture: false,
        mode: ast::ParamMode::Mut,
        span,
    }];
    let mut close_stmts: Vec<RStmt> = Vec::new();
    let mut gen_chain: Vec<RStmt> = Vec::new();
    let mut loop_count = 0;
    let stored_state = iter_field(rec_idx, 0, VT::I32, span);
    let (state, unwind) = if ordinary_auto {
        let previous = close_local(&mut locals, "__closed_state", VT::I32, false, span);
        let kind = close_local(&mut locals, "__close_kind", VT::I32, true, span);
        let message = close_local(&mut locals, "__close_message", VT::StrOwned, true, span);
        close_stmts.extend([
            RStmt::Let {
                local: previous,
                value: stored_state.clone(),
                span,
            },
            RStmt::Let {
                local: kind,
                value: ResolvedExpr {
                    span,
                    vt: VT::I32,
                    kind: RExprKind::IntLit(0),
                },
                span,
            },
            RStmt::Let {
                local: message,
                value: ResolvedExpr {
                    span,
                    vt: VT::StrOwned,
                    kind: RExprKind::StrLit(String::new()),
                },
                span,
            },
            close_state(rec_idx, span),
        ]);
        (
            ResolvedExpr {
                span,
                vt: VT::I32,
                kind: RExprKind::ReadLocal(previous),
            },
            Some((kind, message)),
        )
    } else {
        (stored_state.clone(), None)
    };
    for inst in meta.instances.iter().rev() {
        if inst.close_finally_map.is_empty() {
            continue;
        }
        let step_offset = locals.len() - 1;
        for d in &inst.step_locals {
            locals.push(d.clone());
        }
        let mut state_chain: Vec<RStmt> = Vec::new();
        for &(state_id, bidx) in inst.close_finally_map.iter().rev() {
            let mut cstmts = Vec::new();
            for block in &inst.close_cleanup_blocks[bidx] {
                let mut body = block.clone();
                offset_step_locals_stmts(&mut body.stmts, step_offset);
                if let Some(unwind) = unwind {
                    renumber_replay_loops(&mut body.stmts, &mut loop_count, &mut BTreeMap::new());
                    let target = LoopRef(loop_count);
                    loop_count += 1;
                    body.stmts.push(RStmt::Break {
                        target: Some(target),
                        span: body.span,
                    });
                    cstmts.push(RStmt::Loop {
                        span: body.span,
                        body,
                        target,
                        unwind: Some(unwind),
                    });
                } else {
                    cstmts.append(&mut body.stmts);
                }
            }
            let cond = ResolvedExpr {
                span,
                vt: VT::Bool,
                kind: RExprKind::Binary {
                    op: ast::BinOp::Eq,
                    lhs: Box::new(state.clone()),
                    rhs: Box::new(ResolvedExpr {
                        span,
                        vt: VT::I32,
                        kind: RExprKind::IntLit(state_id),
                    }),
                },
            };
            state_chain = vec![RStmt::If {
                cond,
                then: RBlock {
                    stmts: cstmts,
                    span,
                },
                els: if state_chain.is_empty() {
                    None
                } else {
                    Some(RBlock {
                        stmts: state_chain,
                        span,
                    })
                },
                span,
            }];
        }
        if !state_chain.is_empty() {
            let gcond = ResolvedExpr {
                span,
                vt: VT::Bool,
                kind: RExprKind::Binary {
                    op: ast::BinOp::Eq,
                    lhs: Box::new(ResolvedExpr {
                        span,
                        vt: VT::I32,
                        kind: RExprKind::FieldGet {
                            base: Box::new(ResolvedExpr {
                                span,
                                vt: rec_vt,
                                kind: RExprKind::ReadLocal(st_local),
                            }),
                            path: vec![(rec_idx, 1)],
                        },
                    }),
                    rhs: Box::new(ResolvedExpr {
                        span,
                        vt: VT::I32,
                        kind: RExprKind::IntLit(inst.gen_id),
                    }),
                },
            };
            gen_chain = vec![RStmt::If {
                cond: gcond,
                then: RBlock {
                    stmts: state_chain,
                    span,
                },
                els: if gen_chain.is_empty() {
                    None
                } else {
                    Some(RBlock {
                        stmts: gen_chain,
                        span,
                    })
                },
                span,
            }];
        }
    }
    close_stmts.extend(gen_chain);
    close_stmts.extend(clear_generator_fields(rec_idx, records, span));
    if let Some((kind, message)) = unwind {
        close_stmts.push(RStmt::If {
            cond: ResolvedExpr {
                span,
                vt: VT::Bool,
                kind: RExprKind::Binary {
                    op: ast::BinOp::Eq,
                    lhs: Box::new(ResolvedExpr {
                        span,
                        vt: VT::I32,
                        kind: RExprKind::ReadLocal(kind),
                    }),
                    rhs: Box::new(ResolvedExpr {
                        span,
                        vt: VT::I32,
                        kind: RExprKind::IntLit(4),
                    }),
                },
            },
            then: RBlock {
                span,
                stmts: vec![RStmt::Fail {
                    value: ResolvedExpr {
                        span,
                        vt: VT::StrOwned,
                        kind: RExprKind::ReadLocal(message),
                    },
                    span,
                }],
            },
            els: None,
            span,
        });
    } else {
        close_stmts.push(close_state(rec_idx, span));
    }
    let already_closed = ResolvedExpr {
        span,
        vt: VT::Bool,
        kind: RExprKind::Binary {
            op: ast::BinOp::Ne,
            lhs: Box::new(stored_state),
            rhs: Box::new(ResolvedExpr {
                span,
                vt: VT::I32,
                kind: RExprKind::IntLit(-1),
            }),
        },
    };
    ResolvedFn {
        name: format!("{rec_name}__close"),
        name_span: span,
        item_span: span,
        param_names: vec!["__it".to_string()],
        params: vec![rec_vt],
        param_modes: vec![true],
        result: VT::I32,
        locals,
        body: RBlock {
            stmts: vec![
                RStmt::If {
                    cond: already_closed,
                    then: RBlock {
                        stmts: close_stmts,
                        span,
                    },
                    els: None,
                    span,
                },
                RStmt::Return {
                    value: ResolvedExpr {
                        span,
                        vt: VT::I32,
                        kind: RExprKind::IntLit(0),
                    },
                    span,
                },
            ],
            span,
        },
        loop_count,
        used_intrinsics: BTreeSet::new(),
        receiver: ast::Receiver::Free,
        owner_rec: None,
        owner_var: None,
    }
}

/// The terminal value installed in the caller before a fallible operation
/// on an owned iterator that may unwind across a write-back call.
fn build_retired_fn(
    meta: &GenElemMeta,
    name: &str,
    records: &[ResolvedRecord],
    coll: &CollTables,
    span: Span,
) -> ResolvedFn {
    let rec = meta.rec_idx;
    let vt = VT::Rec(rec);
    let fields = records[rec]
        .fields
        .iter()
        .enumerate()
        .map(|(index, field)| {
            let value = if index == 0 {
                ResolvedExpr {
                    span,
                    vt: VT::I32,
                    kind: RExprKind::IntLit(-1),
                }
            } else {
                dummy_expr_for_vt(field.vt, records, coll, span, 0)
            };
            (field.name.clone(), value)
        })
        .collect();
    ResolvedFn {
        name: format!("{name}__retired"),
        name_span: span,
        item_span: span,
        params: Vec::new(),
        param_names: Vec::new(),
        param_modes: Vec::new(),
        result: vt,
        locals: Vec::new(),
        body: RBlock {
            stmts: vec![RStmt::Return {
                value: ResolvedExpr {
                    span,
                    vt,
                    kind: RExprKind::CtorNamed { rec, fields },
                },
                span,
            }],
            span,
        },
        loop_count: 0,
        used_intrinsics: BTreeSet::new(),
        receiver: ast::Receiver::Free,
        owner_rec: None,
        owner_var: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn expr(kind: RExprKind) -> ResolvedExpr {
        ResolvedExpr {
            kind,
            span: Span { start: 0, end: 0 },
            vt: VT::I32,
        }
    }

    /// D-1163-01 regression: the undefined-local recovery sentinel
    /// (`usize::MAX`) reaching the expression offset walker must stay
    /// untouched — adding an offset to it used to overflow (debug panic).
    #[test]
    fn error_recovery_sentinel_survives_the_expr_offset_step() {
        let mut e = expr(RExprKind::ReadLocal(LocalRef(usize::MAX)));
        offset_step_locals_expr(&mut e, 3);
        let RExprKind::ReadLocal(l) = &e.kind else {
            unreachable!("the walker keeps the node kind")
        };
        assert_eq!(l.0, usize::MAX);
    }

    /// The guard must not lose the real shift: an ordinary local still
    /// moves by the step offset.
    #[test]
    fn an_ordinary_local_still_shifts() {
        let mut e = expr(RExprKind::ReadLocal(LocalRef(2)));
        offset_step_locals_expr(&mut e, 3);
        let RExprKind::ReadLocal(l) = &e.kind else {
            unreachable!("the walker keeps the node kind")
        };
        assert_eq!(l.0, 5);
    }
}
