//! PLAN-1080 (D-04/D-05): the ordinary-Auto-face signature completion pass.
//!
//! The Auto grammar admits the legacy untyped spellings the frozen narrow
//! faces reject: omitted parameter/return annotations (`fn add(a, b) {
//! a + b }`) and the signature-only prototype (`fn test() int;`). The
//! projection marks both with [`crate::source::ast::TypeRef::Inferred`] /
//! `FnItem::proto`; THIS pass runs between parse and resolve and rewrites
//! every `Inferred` into a concrete annotation, or reports a named
//! `bind/source.inference` diagnostic — resolve never sees an `Inferred`
//! and no silent default type exists anywhere.
//!
//! Inference rule (monomorphic, call-site driven, body-checked):
//! - a parameter's type is fixed by the argument types at the call sites
//!   (positional by index, named by parameter name); all sites must agree;
//! - a return type is derived from the body's tail / `return` expressions
//!   under the inferred parameters (all must agree; `fn main()` with no
//!   value tail is Unit);
//! - unresolved (no constraining site) or conflicting shapes are named
//!   rejections, never defaults;
//! - a prototype unifies with the same-named body (its annotations may
//!   fill body omissions); a prototype without a body is
//!   `bind/source.unresolved`.
//!
//! The pass is a whole-module fixed point over the small untyped set:
//! argument expressions may themselves be calls to untyped functions
//! (`add(add(1, 2), add(3, 4))`), so site collection and return
//! derivation alternate until the assignment stops changing. A round cap
//! (untyped slots + 2) turns a non-converging shape into a named
//! `source.inference` diagnostic instead of a loop.

use crate::atom_text::{Diagnostic, Span, Stage};
use crate::source::ast::{
    Arg, BinOp, Block, Expr, ExprKind, FnItem, Item, Program, Receiver, Stmt, TypeAnn, TypeItem,
    TypeRef, TypeWord,
};
use std::collections::BTreeMap;

/// One inferred-or-declared signature slot value used inside the pass.
#[derive(Clone, PartialEq, Debug)]
enum Ty {
    /// A concrete annotation (or a fixed inference result).
    Concrete(TypeRef),
    /// Not yet constrained.
    Unknown,
}

impl Ty {
    fn of_ann(ann: &TypeAnn) -> Ty {
        match &ann.kind {
            TypeRef::Inferred => Ty::Unknown,
            other => Ty::Concrete(other.clone()),
        }
    }
}

/// Per untyped free function (methods keep the typed record face in this
/// batch): param slots + return slot, keyed by flat item index.
#[derive(Clone)]
struct UntypedFn {
    name: String,
    param_names: Vec<String>,
    inferred_params: Vec<bool>,
    params: Vec<Ty>,
    ret: Ty,
}

#[derive(Default)]
struct Ctx<'p> {
    records: BTreeMap<String, &'p TypeItem>,
    enums: BTreeMap<String, &'p super::ast::EnumItem>,
    task_messages: BTreeMap<String, TypeAnn>,
    /// Typed free-function returns by name.
    typed_rets: BTreeMap<String, Ty>,
    /// Typed method returns by `Rec::name`.
    method_rets: BTreeMap<String, Ty>,
    /// Item index of each untyped free function by name.
    untyped_idx: BTreeMap<String, usize>,
    untyped: BTreeMap<usize, UntypedFn>,
    /// PLAN-1182: the first source offset that belongs to GRAFTED library
    /// text rather than the submitted source. Call sites past it are never
    /// recorded for a same-named function the user wrote — a grafted helper's
    /// `f(...)` is not a call of the user's `f`. `None` = no graft.
    grafted_from: Option<usize>,
}

pub(crate) fn complete(program: &mut Program) -> Result<(), Vec<Diagnostic>> {
    complete_with_seed_mode(program, &BTreeMap::new(), false)
}

/// Ordinary Auto package completion also promotes `-> str` functions returning
/// binary `+` string concatenations to `Str`, while AGE / single-unit lanes
/// preserve PLAN-116's refusal of `-> str` concat returns.
pub(crate) fn complete_auto_package(program: &mut Program) -> Result<(), Vec<Diagnostic>> {
    complete_with_seed_mode(program, &BTreeMap::new(), true)
}

/// PLAN-1097 T-03b: the same completion pass with a package-wide signature
/// seed. The AGE package lane parses units one by one; a return that calls a
/// function declared in another unit needs that unit's concrete signature.
pub(crate) fn complete_with_seed(
    program: &mut Program,
    seed: &BTreeMap<String, TypeAnn>,
) -> Result<(), Vec<Diagnostic>> {
    complete_with_seed_mode(program, seed, false)
}

pub(crate) fn complete_with_seed_mode(
    program: &mut Program,
    seed: &BTreeMap<String, TypeAnn>,
    promote_concat_str: bool,
) -> Result<(), Vec<Diagnostic>> {
    // PLAN-1182: an empty `List.new()` takes its element type from what the
    // same function pushes into it, and that type can be what a later call
    // site needs to constrain an untyped parameter (`xs.push(x);
    // g(xs.get(0))`). One pass cannot see both ends, so the pass re-runs
    // after a rewrite. Each rewrite turns one bare `List.new()` into a
    // typed one, so this terminates; the bound only guards the invariant.
    let mut depth = 0;
    loop {
        let bare = count_bare_list_new(program);
        let result = complete_once(program, seed, promote_concat_str);
        if depth >= 4 || count_bare_list_new(program) == bare {
            return result;
        }
        depth += 1;
    }
}

fn complete_once(
    program: &mut Program,
    seed: &BTreeMap<String, TypeAnn>,
    promote_concat_str: bool,
) -> Result<(), Vec<Diagnostic>> {
    let mut diags = Vec::new();
    normalize_auto_face(program);
    merge_prototypes(program, &mut diags);
    complete_owned_text_results(program, promote_concat_str);
    infer_unit_methods(program);
    for item in &mut program.items {
        let Item::Type(record) = item else {
            continue;
        };
        for method in &mut record.methods {
            if method.receiver == Receiver::View && writes_self(&method.body) {
                method.receiver = Receiver::Mut;
            }
            if method.receiver == Receiver::Mut
                && method.ret.kind == TypeRef::Inferred
                && !returns_value(&method.body)
            {
                method.ret.kind = TypeRef::Builtin(TypeWord::Void);
            }
        }
    }

    let global_get = crate::source::packages::GLOBAL_GET_PREFIX;
    let inferred_globals: Vec<_> = program
        .items
        .iter()
        .enumerate()
        .filter_map(|(index, item)| match item {
            Item::Store(store) if store.ty.kind == TypeRef::Inferred => {
                Some((index, format!("{global_get}{}", store.name.name)))
            }
            _ => None,
        })
        .collect();
    let has_inferred = !inferred_globals.is_empty()
        || program.items.iter().any(|i| match i {
            Item::Fn(f) => {
                f.ret.kind == TypeRef::Inferred
                    || f.params.iter().any(|p| p.ty.kind == TypeRef::Inferred)
                    // PLAN-1182: an unannotated `List.new()` also needs this
                    // pass — a plain script (no untyped function anywhere)
                    // still has to take its element type from its pushes.
                    || block_has_empty_list_new(&f.body)
            }
            _ => false,
        });
    if !has_inferred {
        // Fast path: fully typed module — the pass is a no-op (every
        // frozen-narrow-face-shaped Auto program lands here).
        return if diags.is_empty() { Ok(()) } else { Err(diags) };
    }

    let mut ctx = Ctx::default();
    // PLAN-1182: grafted library items are shifted past the submitted source;
    // the earliest such item marks where the user's own text ends.
    ctx.grafted_from = program
        .items
        .iter()
        .filter(|item| matches!(item, Item::Fn(f) if f.span.start > 0 && f.name.name.starts_with("__std_")))
        .map(|item| match item {
            Item::Fn(f) => f.span.start,
            _ => usize::MAX,
        })
        .min();
    for (idx, item) in program.items.iter().enumerate() {
        match item {
            Item::Fn(f) => {
                if f.proto {
                    continue;
                }
                let untyped = f.ret.kind == TypeRef::Inferred
                    || f.params.iter().any(|p| p.ty.kind == TypeRef::Inferred);
                if untyped {
                    ctx.untyped_idx.entry(f.name.name.clone()).or_insert(idx);
                    ctx.untyped.insert(
                        idx,
                        UntypedFn {
                            name: f.name.name.clone(),
                            param_names: f.params.iter().map(|p| p.name.name.clone()).collect(),
                            inferred_params: f
                                .params
                                .iter()
                                .map(|p| p.ty.kind == TypeRef::Inferred)
                                .collect(),
                            params: f.params.iter().map(|p| Ty::of_ann(&p.ty)).collect(),
                            ret: Ty::of_ann(&f.ret),
                        },
                    );
                } else {
                    ctx.typed_rets
                        .entry(f.name.name.clone())
                        .or_insert_with(|| Ty::of_ann(&f.ret));
                }
            }
            Item::Type(t) => {
                ctx.records.entry(t.name.name.clone()).or_insert(t);
                register_method_returns(&mut ctx, &t.name.name, &t.methods);
            }
            Item::Enum(e) => register_method_returns(&mut ctx, &e.name.name, &e.methods),
            Item::Task(task) => {
                ctx.task_messages.insert(
                    task.name.name.clone(),
                    super::sched_desugar::ordinary_message_type(task, &mut diags),
                );
            }
            Item::Store(crate::source::ast::StoreItem { name, ty, .. })
            | Item::Const(crate::source::ast::ConstItem { name, ty, .. }) => {
                ctx.typed_rets
                    .insert(format!("{global_get}{}", name.name), Ty::of_ann(ty));
            }
            _ => {}
        }
    }
    // Package-wide signatures from other units take part after the unit's own
    // declarations (the unit's own items keep precedence).
    for (name, ret) in seed {
        ctx.typed_rets
            .entry(name.clone())
            .or_insert_with(|| Ty::of_ann(ret));
    }

    // Fixed point: alternate site collection and return derivation until
    // the slot assignment stops changing (bounded; overrun falls through
    // to the unresolved-slot rejections below).
    let slot_count: usize = ctx
        .untyped
        .values()
        .map(|u| u.params.len() + 1)
        .sum::<usize>()
        .max(1);
    let cap = slot_count + inferred_globals.len() + 2;
    for _round in 0..cap {
        let before = fingerprint(&ctx);
        let mut sites: Vec<(String, Vec<(usize, Ty)>, Span)> = Vec::new();
        for item in program.items.iter() {
            match item {
                Item::Fn(f) => {
                    if f.proto {
                        continue;
                    }
                    let env = fn_env(f, &ctx);
                    walk_block(&f.body, &env, &mut ctx, &mut sites);
                }
                Item::Type(t) => {
                    for m in &t.methods {
                        let env = fn_env(m, &ctx);
                        walk_block(&m.body, &env, &mut ctx, &mut sites);
                    }
                }
                _ => {}
            }
        }
        let mut globals_changed = false;
        for (index, accessor) in &inferred_globals {
            let Item::Store(store) = &program.items[*index] else {
                unreachable!("inferred global index must refer to a store");
            };
            let ty = estimate(&store.value, &Env::default(), &mut ctx, &mut sites);
            if ty != Ty::Unknown && ctx.typed_rets.get(accessor) != Some(&ty) {
                ctx.typed_rets.insert(accessor.clone(), ty);
                globals_changed = true;
            }
        }
        feed_sites(&mut ctx, sites, &mut diags);
        derive_returns(program, &mut ctx, &mut diags);
        if !globals_changed && fingerprint(&ctx) == before {
            break;
        }
    }

    // PLAN-1081 (T-03): snapshot the resolved module return types BEFORE
    // the rewrite (the LAST ctx reads); the nested-item completion below
    // runs on this OWNED map after the rewrite.
    let mut owned_rets: BTreeMap<String, TypeRef> = BTreeMap::new();
    for u in ctx.untyped.values() {
        if let Ty::Concrete(tr) = &u.ret {
            owned_rets.insert(u.name.clone(), tr.clone());
        }
    }
    for (name, ty) in &ctx.typed_rets {
        if let Ty::Concrete(tr) = ty {
            owned_rets.entry(name.clone()).or_insert_with(|| tr.clone());
        }
    }

    let inferred_global_types: Vec<_> = inferred_globals
        .into_iter()
        .map(|(index, accessor)| (index, ctx.typed_rets.get(&accessor).cloned()))
        .collect();
    // PLAN-1182: with every signature known, an empty `List.new()` can take
    // its element type from what is pushed into it. The pass rewrites the
    // program, so it gets owned copies of the signatures, not `ctx` (which
    // borrows the program through its record table).
    let mut signatures = Ctx::default();
    signatures.typed_rets = ctx.typed_rets.clone();
    signatures.method_rets = ctx.method_rets.clone();
    signatures.untyped_idx = ctx.untyped_idx.clone();
    signatures.untyped = ctx.untyped.clone();
    drop(ctx);
    for (index, ty) in inferred_global_types {
        let Item::Store(store) = &mut program.items[index] else {
            unreachable!("inferred global index must refer to a store");
        };
        if let Some(Ty::Concrete(ty)) = ty {
            store.ty.kind = ty;
        } else {
            diags.push(Diagnostic::new(
                Stage::Bind,
                "source.inference",
                "the type of the module global cannot be inferred from its initializer",
                store.name.span,
            ));
        }
    }

    infer_empty_lists(program, &mut signatures);
    if signatures
        .untyped
        .values()
        .any(|u| u.ret == Ty::Unknown)
    {
        let mut retry_diags = Vec::new();
        derive_returns(program, &mut signatures, &mut retry_diags);
    }
    let untyped = signatures.untyped;

    // Rewrite annotations + reject unresolved/conflicting slots.
    for (idx, u) in untyped {
        let Item::Fn(f) = &mut program.items[idx] else {
            unreachable!("untyped slot keyed by fn item");
        };
        for (pi, slot) in u.params.iter().enumerate() {
            match slot {
                Ty::Concrete(tr) => {
                    f.params[pi].ty = TypeAnn {
                        kind: tr.clone(),
                        span: f.params[pi].ty.span,
                    };
                }
                Ty::Unknown => {
                    diags.push(Diagnostic::new(
                        Stage::Bind,
                        "source.inference",
                        format!(
                            "the type of parameter `{}` of `{}` cannot be inferred: no call site constrains it here",
                            u.param_names[pi], u.name
                        ),
                        f.params[pi].name.span,
                    ));
                }
            }
        }
        match &u.ret {
            Ty::Concrete(tr) => {
                f.ret = TypeAnn {
                    kind: tr.clone(),
                    span: f.ret.span,
                };
            }
            Ty::Unknown => {
                // An omitted return with no value tail is Unit (the
                // worker's unit channel); anything else was already
                // reported by derive_returns.
                if !returns_value(&f.body) {
                    f.ret = TypeAnn {
                        kind: TypeRef::Builtin(TypeWord::Void),
                        span: f.ret.span,
                    };
                } else {
                    diags.push(Diagnostic::new(
                        Stage::Bind,
                        "source.inference",
                        format!(
                            "the return type of `{}` cannot be inferred from its body",
                            u.name
                        ),
                        f.name.span,
                    ));
                }
            }
        }
    }

    // PLAN-1081 (T-03): nested fn items complete in place (no ctx reads
    // past this point). Params must be annotated — a named rejection,
    // never a silent default. An Inferred ret derives from the body's
    // value tails against the snapshot (console builtins are Unit
    // intrinsics); a body with no value tail/return is Unit (the legacy
    // d01 shape).
    complete_nested_items(program, &owned_rets, &mut diags);

    if diags.is_empty() {
        Ok(())
    } else {
        Err(diags)
    }
}

/// Whether every return/tail expression in a block is either a string literal
/// or a `Call` / `MethodCall` (such as `__fstr(...)`, `.join(...)`, or an
/// owned-returning helper), with at least one call. Plain literals stay
/// borrowed `str`; binary `+` concatenations stay refused under `-> str` in AGE
/// mode (PLAN-116 `p116_borrowed_str_result_refuses_owned_text_by_name`) and are
/// promoted only when `promote_concat_str` is enabled for Auto package mode.
fn has_owning_call_return(block: &Block, promote_concat_str: bool) -> bool {
    fn walk(
        b: &Block,
        allow_tail: bool,
        promote_concat_str: bool,
        arm_bindings: &std::collections::BTreeSet<String>,
        saw_call: &mut bool,
    ) -> bool {
        let last = b.stmts.last();
        for s in &b.stmts {
            match s {
                Stmt::Return { value, .. } => {
                    if is_bare_return(value) {
                        return false;
                    }
                    match &value.kind {
                        ExprKind::Call { .. }
                        | ExprKind::MethodCall { .. }
                        | ExprKind::Method { .. } => *saw_call = true,
                        ExprKind::Binary { op: BinOp::Add, .. } if promote_concat_str => {
                            *saw_call = true
                        }
                        ExprKind::Var(id) if promote_concat_str && arm_bindings.contains(&id.name) => {
                            *saw_call = true
                        }
                        ExprKind::Var(_) if promote_concat_str => {}
                        ExprKind::Binary { .. } | ExprKind::StrLit(_) => {}
                        _ => return false,
                    }
                }
                Stmt::Let { ann, value, .. } => {
                    if promote_concat_str
                        && (ann
                            .as_ref()
                            .is_some_and(|a| a.kind == TypeRef::Builtin(TypeWord::StrOwned))
                            || (ann.is_none()
                                && matches!(
                                    &value.kind,
                                    ExprKind::Call { .. }
                                        | ExprKind::MethodCall { .. }
                                        | ExprKind::Method { .. }
                                        | ExprKind::Binary { op: BinOp::Add, .. }
                                )))
                    {
                        *saw_call = true;
                    }
                }
                Stmt::ExprStmt { value, .. }
                    if allow_tail && last.is_some_and(|l| std::ptr::eq(s, l)) =>
                {
                    if !is_no_result_call(value) {
                        match &value.kind {
                            ExprKind::Call { .. }
                            | ExprKind::MethodCall { .. }
                            | ExprKind::Method { .. } => {
                                *saw_call = true;
                            }
                            ExprKind::Binary { op: BinOp::Add, .. } if promote_concat_str => {
                                *saw_call = true;
                            }
                            ExprKind::Var(id)
                                if promote_concat_str && arm_bindings.contains(&id.name) =>
                            {
                                *saw_call = true;
                            }
                            ExprKind::Var(_) if promote_concat_str => {}
                            ExprKind::Binary { .. } | ExprKind::StrLit(_) => {}
                            _ => return false,
                        }
                    }
                }
                Stmt::If { then, els, .. } => {
                    if !walk(then, false, promote_concat_str, arm_bindings, saw_call) {
                        return false;
                    }
                    if let Some(e) = els {
                        if !walk(e, false, promote_concat_str, arm_bindings, saw_call) {
                            return false;
                        }
                    }
                }
                Stmt::While { body, .. } | Stmt::Loop { body, .. } | Stmt::ForIn { body, .. } => {
                    if !walk(body, false, promote_concat_str, arm_bindings, saw_call) {
                        return false;
                    }
                }
                Stmt::IsMatch { arms, .. } => {
                    for a in arms {
                        let mut inner_bindings = arm_bindings.clone();
                        if let Some(b) = &a.binding {
                            inner_bindings.insert(b.name.clone());
                        }
                        if !walk(&a.body, false, promote_concat_str, &inner_bindings, saw_call) {
                            return false;
                        }
                    }
                }
                Stmt::AggIsMatch { arms, .. } => {
                    for a in arms {
                        if let super::ast::AggArmBody::Block(inner) = &a.body {
                            let mut inner_bindings = arm_bindings.clone();
                            if let super::ast::MatchPattern::Variant { bindings, .. } = &a.pat {
                                for b in bindings {
                                    inner_bindings.insert(b.name.clone());
                                }
                            }
                            if !walk(inner, false, promote_concat_str, &inner_bindings, saw_call) {
                                return false;
                            }
                        }
                    }
                }
                Stmt::Assign { target, value, .. } => {
                    if promote_concat_str && target.path.is_empty() {
                        match &value.kind {
                            ExprKind::Call { .. }
                            | ExprKind::MethodCall { .. }
                            | ExprKind::Method { .. }
                            | ExprKind::Binary { op: BinOp::Add, .. } => {
                                *saw_call = true;
                            }
                            ExprKind::Var(id) if arm_bindings.contains(&id.name) => {
                                *saw_call = true;
                            }
                            _ => {}
                        }
                    }
                }
                Stmt::Try {
                    body,
                    catch,
                    finally,
                    ..
                } => {
                    if !walk(body, false, promote_concat_str, arm_bindings, saw_call) {
                        return false;
                    }
                    if let Some(c) = catch {
                        let mut inner_bindings = arm_bindings.clone();
                        if let Some(b) = &c.bind {
                            inner_bindings.insert(b.name.clone());
                        }
                        if !walk(&c.body, false, promote_concat_str, &inner_bindings, saw_call) {
                            return false;
                        }
                    }
                    if let Some(f) = finally {
                        if !walk(f, false, promote_concat_str, arm_bindings, saw_call) {
                            return false;
                        }
                    }
                }
                Stmt::With { body, .. } => {
                    if !walk(body, false, promote_concat_str, arm_bindings, saw_call) {
                        return false;
                    }
                }
                _ => {}
            }
        }
        true
    }
    let mut saw_call = false;
    walk(
        block,
        true,
        promote_concat_str,
        &std::collections::BTreeSet::new(),
        &mut saw_call,
    ) && saw_call
}

/// Fixed-point over a function body: find text locals (`Str`/`StrOwned`/unannotated)
/// that become owned (`StrOwned`) via reassignment (`out = out + ...`, etc.).
fn collect_owned_text_assigned_locals(
    block: &Block,
    initial_env: &Env,
    ctx: &mut Ctx,
) -> std::collections::BTreeSet<String> {
    let owned = Ty::Concrete(TypeRef::Builtin(TypeWord::StrOwned));
    let is_text = |ty: &Ty| {
        matches!(
            ty,
            Ty::Concrete(TypeRef::Builtin(TypeWord::Str | TypeWord::StrOwned))
        )
    };
    fn pass(
        b: &Block,
        env: &mut Env,
        ctx: &mut Ctx,
        promoted: &mut std::collections::BTreeSet<String>,
        owned: &Ty,
        is_text: &impl Fn(&Ty) -> bool,
    ) -> bool {
        let mut changed = false;
        let mut dummy_sites = Vec::new();
        for s in &b.stmts {
            match s {
                Stmt::Let {
                    name, ann, value, ..
                } => {
                    let inferred = estimate(value, env, ctx, &mut dummy_sites);
                    let mut ty = ann.as_ref().map_or(inferred, Ty::of_ann);
                    if promoted.contains(&name.name) && is_text(&ty) {
                        ty = owned.clone();
                    }
                    env.0.insert(name.name.clone(), ty);
                }
                Stmt::VarUninit { name, ann, .. } => {
                    let mut ty = Ty::of_ann(ann);
                    if promoted.contains(&name.name) && is_text(&ty) {
                        ty = owned.clone();
                    }
                    env.0.insert(name.name.clone(), ty);
                }
                Stmt::Assign { target, value, .. } if target.path.is_empty() => {
                    let rhs_ty = estimate(value, env, ctx, &mut dummy_sites);
                    if rhs_ty == *owned
                        && env.0.get(&target.base.name).is_some_and(is_text)
                    {
                        if promoted.insert(target.base.name.clone()) {
                            changed = true;
                        }
                        env.0.insert(target.base.name.clone(), owned.clone());
                    }
                }
                Stmt::If { then, els, .. } => {
                    let mut then_env = env.clone();
                    if pass(then, &mut then_env, ctx, promoted, owned, is_text) {
                        changed = true;
                    }
                    if let Some(e) = els {
                        let mut els_env = env.clone();
                        if pass(e, &mut els_env, ctx, promoted, owned, is_text) {
                            changed = true;
                        }
                    }
                }
                Stmt::While { body, .. } | Stmt::Loop { body, .. } => {
                    let mut body_env = env.clone();
                    if pass(body, &mut body_env, ctx, promoted, owned, is_text) {
                        changed = true;
                    }
                }
                Stmt::ForIn {
                    var,
                    value,
                    iter,
                    body,
                    ..
                } => {
                    let it = estimate(iter, env, ctx, &mut dummy_sites);
                    let mut inner = env.clone();
                    inner
                        .0
                        .insert(var.name.clone(), loop_element(iter, &it, value.is_some()));
                    if pass(body, &mut inner, ctx, promoted, owned, is_text) {
                        changed = true;
                    }
                }
                Stmt::IsMatch { arms, .. } => {
                    for a in arms {
                        let mut arm_env = env.clone();
                        if pass(&a.body, &mut arm_env, ctx, promoted, owned, is_text) {
                            changed = true;
                        }
                    }
                }
                Stmt::AggIsMatch {
                    scrutinee, arms, ..
                } => {
                    for a in arms {
                        if let super::ast::AggArmBody::Block(inner) = &a.body {
                            let mut inner_env = bind_agg_arm_env(a, Some(scrutinee), env, ctx);
                            if pass(inner, &mut inner_env, ctx, promoted, owned, is_text) {
                                changed = true;
                            }
                        }
                    }
                }
                Stmt::Try {
                    body,
                    catch,
                    finally,
                    ..
                } => {
                    let mut b_env = env.clone();
                    if pass(body, &mut b_env, ctx, promoted, owned, is_text) {
                        changed = true;
                    }
                    if let Some(c) = catch {
                        let mut c_env = env.clone();
                        if pass(&c.body, &mut c_env, ctx, promoted, owned, is_text) {
                            changed = true;
                        }
                    }
                    if let Some(f) = finally {
                        let mut f_env = env.clone();
                        if pass(f, &mut f_env, ctx, promoted, owned, is_text) {
                            changed = true;
                        }
                    }
                }
                Stmt::With { body, .. } => {
                    let mut w_env = env.clone();
                    if pass(body, &mut w_env, ctx, promoted, owned, is_text) {
                        changed = true;
                    }
                }
                _ => {}
            }
        }
        changed
    }

    let mut promoted = std::collections::BTreeSet::new();
    for _ in 0..8 {
        let mut env = initial_env.clone();
        if !pass(block, &mut env, ctx, &mut promoted, &owned, &is_text) {
            break;
        }
    }
    promoted
}

/// Legacy str result annotations can describe an owning expression body.
/// Determine the ABI before binding callers, preserving borrowed results.
fn complete_owned_text_results(program: &mut Program, promote_concat_str: bool) {
    let candidate = |function: &FnItem| {
        !function.proto
            && function.ret.kind == TypeRef::Builtin(TypeWord::Str)
            && has_owning_call_return(&function.body, promote_concat_str)
    };
    if !program.items.iter().any(|item| match item {
        Item::Fn(f) => candidate(f),
        Item::Type(t) => t.methods.iter().any(candidate),
        Item::Enum(e) => e.methods.iter().any(candidate),
        _ => false,
    }) {
        return;
    }
    let owned = Ty::Concrete(TypeRef::Builtin(TypeWord::StrOwned));
    loop {
        let mut ctx = Ctx::default();
        for item in &program.items {
            match item {
                Item::Fn(f) if !f.proto => {
                    ctx.typed_rets
                        .insert(f.name.name.clone(), Ty::of_ann(&f.ret));
                }
                Item::Type(t) => {
                    ctx.records.insert(t.name.name.clone(), t);
                    register_method_returns(&mut ctx, &t.name.name, &t.methods);
                }
                Item::Enum(e) => {
                    ctx.enums.insert(e.name.name.clone(), e);
                    register_method_returns(&mut ctx, &e.name.name, &e.methods);
                }
                _ => {}
            }
        }
        let mut promoted = Vec::new();
        for (item_index, item) in program.items.iter().enumerate() {
            let (owner, functions): (Option<&str>, &[FnItem]) = match item {
                Item::Fn(f) => (None, std::slice::from_ref(f)),
                Item::Type(t) => (Some(t.name.name.as_str()), &t.methods),
                Item::Enum(e) => (Some(e.name.name.as_str()), &e.methods),
                _ => continue,
            };
            for (index, f) in functions.iter().enumerate().filter(|(_, f)| candidate(f)) {
                let mut env = fn_env(f, &ctx);
                if let Some(owner_name) = owner {
                    env.0.insert(
                        "self".into(),
                        Ty::Concrete(TypeRef::Record(super::ast::Ident {
                            name: owner_name.into(),
                            span: f.span,
                        })),
                    );
                }
                let mut tails = Vec::new();
                if promote_concat_str {
                    let promoted_locals =
                        collect_owned_text_assigned_locals(&f.body, &env, &mut ctx);
                    collect_block_value_with_promoted(
                        &f.body,
                        &env,
                        &mut ctx,
                        &mut Vec::new(),
                        &mut tails,
                        &promoted_locals,
                    );
                } else {
                    collect_block_value(&f.body, &env, &mut ctx, &mut Vec::new(), &mut tails);
                }
                if !tails.is_empty() {
                    let has_owned = tails.iter().any(|t| *t == owned);
                    let all_text_or_unknown = tails.iter().all(|t| {
                        matches!(
                            t,
                            Ty::Unknown
                                | Ty::Concrete(TypeRef::Builtin(TypeWord::Str | TypeWord::StrOwned))
                        )
                    });
                    if has_owned && all_text_or_unknown {
                        promoted.push((item_index, index));
                    }
                }
            }
        }
        if promoted.is_empty() {
            break;
        }
        for (item, index) in promoted {
            let function = match &mut program.items[item] {
                Item::Fn(f) => f,
                Item::Type(t) => &mut t.methods[index],
                Item::Enum(e) => &mut e.methods[index],
                _ => unreachable!("recorded function declaration"),
            };
            function.ret.kind = TypeRef::Builtin(TypeWord::StrOwned);
        }
    }
}

fn infer_unit_methods(program: &mut Program) {
    let mut ctx = Ctx::default();
    let mut unit_methods = Vec::new();
    for (index, item) in program.items.iter().enumerate() {
        if let Item::Type(record) = item {
            ctx.records.insert(record.name.name.clone(), record);
            register_method_returns(&mut ctx, &record.name.name, &record.methods);
            for (method_index, method) in record.methods.iter().enumerate() {
                if method.ret.kind == TypeRef::Inferred
                    && ctx.method_rets[&format!("{}::{}", record.name.name, method.name.name)]
                        == Ty::Concrete(TypeRef::Builtin(TypeWord::Void))
                {
                    unit_methods.push((index, method_index));
                }
            }
        }
    }
    for (index, method_index) in unit_methods {
        if let Item::Type(record) = &mut program.items[index] {
            record.methods[method_index].ret.kind = TypeRef::Builtin(TypeWord::Void);
        }
    }
}

fn register_method_returns(ctx: &mut Ctx, owner: &str, methods: &[FnItem]) {
    for method in methods {
        let ty = if method.ret.kind == TypeRef::Inferred {
            let mut env = fn_env(method, ctx);
            env.0.insert(
                "self".into(),
                Ty::Concrete(TypeRef::Record(super::ast::Ident {
                    name: owner.into(),
                    span: method.span,
                })),
            );
            let mut values = Vec::new();
            collect_block_value(&method.body, &env, ctx, &mut Vec::new(), &mut values);
            if values
                .iter()
                .all(|ty| *ty == Ty::Concrete(TypeRef::Builtin(TypeWord::Void)))
            {
                Ty::Concrete(TypeRef::Builtin(TypeWord::Void))
            } else {
                Ty::Unknown
            }
        } else {
            Ty::of_ann(&method.ret)
        };
        ctx.method_rets
            .entry(format!("{owner}::{}", method.name.name))
            .or_insert(ty);
    }
}

fn fn_env(f: &FnItem, ctx: &Ctx) -> Env {
    let mut env = Env::default();
    // An untyped fn's own params resolve through its CURRENT slots so a
    // body like `let x = a + a; x` propagates the pending parameter type.
    if let Some(&idx) = ctx.untyped_idx.get(&f.name.name) {
        if let Some(u) = ctx.untyped.get(&idx) {
            for (p, slot) in f.params.iter().zip(u.params.iter()) {
                env.0.insert(p.name.name.clone(), slot.clone());
            }
            return env;
        }
    }
    for p in &f.params {
        env.0.insert(p.name.name.clone(), Ty::of_ann(&p.ty));
    }
    env
}

fn fingerprint(ctx: &Ctx) -> String {
    let mut out = String::new();
    for (idx, u) in &ctx.untyped {
        out.push_str(&idx.to_string());
        for s in u.params.iter().chain(std::iter::once(&u.ret)) {
            out.push_str(&ty_text(s));
        }
    }
    out
}

fn ty_text(t: &Ty) -> String {
    match t {
        Ty::Concrete(TypeRef::Builtin(w)) => format!("b{w:?}"),
        Ty::Concrete(TypeRef::Record(r)) => format!("r{}", r.name),
        Ty::Concrete(_) => "x".to_string(),
        Ty::Unknown => "?".to_string(),
    }
}

/// The ordinary Auto face preserves legacy methods that write their
/// receiver without the explicit `mut fn` spelling.
fn writes_self(body: &Block) -> bool {
    let mut blocks = vec![body];
    while let Some(block) = blocks.pop() {
        for statement in &block.stmts {
            match statement {
                Stmt::Assign { target, .. } if target.base.name == "self" => return true,
                Stmt::IndexAssign(target) if target.base.name == "self" => return true,
                Stmt::PlaceAssign(target) if target.base.name == "self" => return true,
                Stmt::If { then, els, .. } => {
                    blocks.push(then);
                    blocks.extend(els);
                }
                Stmt::While { body, .. }
                | Stmt::Loop { body, .. }
                | Stmt::ForIn { body, .. }
                | Stmt::Hold { body, .. } => blocks.push(body),
                Stmt::IsMatch { arms, .. } => blocks.extend(arms.iter().map(|arm| &arm.body)),
                Stmt::AggIsMatch { arms, .. } => {
                    blocks.extend(arms.iter().filter_map(|arm| match &arm.body {
                        crate::source::ast::AggArmBody::Block(body) => Some(body),
                        _ => None,
                    }))
                }
                Stmt::Try {
                    body,
                    catch,
                    finally,
                    ..
                } => {
                    blocks.push(body);
                    blocks.extend(catch.iter().map(|clause| &clause.body));
                    blocks.extend(finally);
                }
                _ => {}
            }
        }
    }
    false
}

/// A body "returns a value" when it has a trailing expression statement or
/// any `return <expr>` — used to distinguish Unit mains from unresolved
/// returns. A valueless `return` returns no value (PLAN-984), and neither
/// does a trailing call that never comes back (PLAN-1182).
fn returns_value(b: &Block) -> bool {
    block_tail(b).is_some_and(|e| !is_no_result_call(e)) || has_return(b)
}

/// Owned text offered as an argument constrains a parameter as text, not
/// as owned text: the parameter keeps the borrowed spelling and the binder
/// adapts an owned argument to it.
fn as_borrowed_text(ty: Ty) -> Ty {
    match ty {
        Ty::Concrete(TypeRef::Builtin(TypeWord::StrOwned)) => {
            Ty::Concrete(TypeRef::Builtin(TypeWord::Str))
        }
        other => other,
    }
}

/// A call that never returns to its caller, so it has no result value and
/// is not a tail: the shell host's `exit` (PLAN-1182). Scripts end a
/// function's branch with `exit(1)`; typing that branch as "a value of
/// unknown type" left the function's own result uninferable.
fn is_no_result_call(e: &Expr) -> bool {
    matches!(&e.kind, ExprKind::Call { callee, .. } if callee.name == "exit")
}

/// The value position a valueless `return` carries (the empty tuple literal
/// the projection synthesizes) — the same empty-return spelling the
/// aggregates generators use.
pub(crate) fn is_bare_return(value: &Expr) -> bool {
    matches!(&value.kind, ExprKind::TupleLit(xs) if xs.is_empty())
}

fn has_return(b: &Block) -> bool {
    b.stmts.iter().any(|s| match s {
        Stmt::Return { value, .. } => !is_bare_return(value),
        Stmt::If { then, els, .. } => has_return(then) || els.as_ref().is_some_and(has_return),
        Stmt::While { body, .. } | Stmt::Loop { body, .. } => has_return(body),
        Stmt::ForIn { body, .. } => has_return(body),
        _ => false,
    })
}

/// The trailing expression statement of a block (the tail value).
fn block_tail(b: &Block) -> Option<&Expr> {
    match b.stmts.last() {
        Some(Stmt::ExprStmt { value, .. }) => Some(value),
        _ => None,
    }
}

/// Prototype unification: `fn f(..) R;` merges into the same-named body —
/// the prototype's annotations may fill the body's omissions — and the
/// prototype item is removed. Unmatched prototypes are named rejections.
fn merge_prototypes(program: &mut Program, diags: &mut Vec<Diagnostic>) {
    let protos: Vec<FnItem> = program
        .items
        .iter()
        .filter(|i| matches!(i, Item::Fn(f) if f.proto))
        .map(|i| match i {
            Item::Fn(f) => f.clone(),
            _ => unreachable!(),
        })
        .collect();
    if protos.is_empty() {
        return;
    }
    for proto in &protos {
        let body_idx = program
            .items
            .iter()
            .position(|i| matches!(i, Item::Fn(f) if !f.proto && f.name.name == proto.name.name));
        match body_idx {
            Some(bi) => {
                let Item::Fn(body) = &mut program.items[bi] else {
                    unreachable!();
                };
                if body.ret.kind == TypeRef::Inferred && proto.ret.kind != TypeRef::Inferred {
                    body.ret = proto.ret.clone();
                }
                for (pp, bp) in proto.params.iter().zip(body.params.iter_mut()) {
                    if bp.ty.kind == TypeRef::Inferred && pp.ty.kind != TypeRef::Inferred {
                        bp.ty = pp.ty.clone();
                    }
                }
            }
            None => diags.push(Diagnostic::new(
                Stage::Bind,
                "source.unresolved",
                format!(
                    "prototype `{}` has no matching function body in this module",
                    proto.name.name
                ),
                proto.span,
            )),
        }
    }
    program
        .items
        .retain(|i| !matches!(i, Item::Fn(f) if f.proto));
}

/// One estimation environment: parameter/local name → Ty.
#[derive(Clone, Default)]
struct Env(BTreeMap<String, Ty>);

/// Walk one block, keeping a sequential local env, recording call sites of
/// untyped functions and estimating every subexpression once.
fn walk_block(
    b: &Block,
    env: &Env,
    ctx: &mut Ctx,
    sites: &mut Vec<(String, Vec<(usize, Ty)>, Span)>,
) {
    let mut env = env.clone();
    for s in &b.stmts {
        match s {
            Stmt::Let {
                name, ann, value, ..
            } => {
                let inferred = estimate(value, &env, ctx, sites);
                let ty = ann.as_ref().map_or(inferred, Ty::of_ann);
                env.0.insert(name.name.clone(), ty);
            }
            Stmt::VarUninit { name, ann, .. } => {
                env.0.insert(name.name.clone(), Ty::of_ann(ann));
            }
            Stmt::Assign { value, .. } => {
                estimate(value, &env, ctx, sites);
            }
            Stmt::ExprStmt { value, .. } => {
                estimate(value, &env, ctx, sites);
            }
            Stmt::Return { value, .. } => {
                estimate(value, &env, ctx, sites);
            }
            Stmt::If {
                cond, then, els, ..
            } => {
                estimate(cond, &env, ctx, sites);
                walk_block(then, &env, ctx, sites);
                if let Some(e) = els {
                    walk_block(e, &env, ctx, sites);
                }
            }
            Stmt::While { cond, body, .. } => {
                estimate(cond, &env, ctx, sites);
                walk_block(body, &env, ctx, sites);
            }
            Stmt::Loop { body, .. } => walk_block(body, &env, ctx, sites),
            Stmt::ForIn {
                var,
                value,
                iter,
                body,
                ..
            } => {
                // PLAN-1182: the loop variable carries the element type of a
                // statically known list (or of a range), so the calls made in
                // the body constrain their untyped parameters. In the
                // `for (k, v) in <map>` form the key is text and the value is
                // left to the binder's face-based degradation.
                let it = estimate(iter, &env, ctx, sites);
                let mut inner = env.clone();
                inner
                    .0
                    .insert(var.name.clone(), loop_element(iter, &it, value.is_some()));
                if let Some(v) = value {
                    // The value binding's face is the binder's call; here it
                    // simply must not read as a free name.
                    inner.0.insert(v.name.clone(), Ty::Unknown);
                }
                walk_block(body, &inner, ctx, sites);
            }
            // PLAN-1182: a call inside `try`/`with`/`is` is still a call site
            // (`search_log(..)` in a script's `try` block constrains its
            // parameters exactly like a bare call).
            Stmt::Try {
                body,
                catch,
                finally,
                ..
            } => {
                walk_block(body, &env, ctx, sites);
                if let Some(cc) = catch {
                    let mut inner = env.clone();
                    if let Some(bind) = &cc.bind {
                        // The catch binding is the caught message text.
                        inner.0.insert(
                            bind.name.clone(),
                            Ty::Concrete(TypeRef::Builtin(TypeWord::Str)),
                        );
                    }
                    walk_block(&cc.body, &inner, ctx, sites);
                }
                if let Some(fb) = finally {
                    walk_block(fb, &env, ctx, sites);
                }
            }
            Stmt::With {
                expr, bind, body, ..
            } => {
                estimate(expr, &env, ctx, sites);
                let _ = bind;
                walk_block(body, &env, ctx, sites);
            }
            Stmt::IsMatch { arms, .. } => {
                for arm in arms {
                    walk_block(&arm.body, &env, ctx, sites);
                }
            }
            Stmt::AggIsMatch {
                scrutinee, arms, ..
            } => {
                estimate(scrutinee, &env, ctx, sites);
                for arm in arms {
                    if let crate::source::ast::AggArmBody::Block(b) = &arm.body {
                        walk_block(b, &env, ctx, sites);
                    }
                }
            }
            _ => {}
        }
    }
}

/// What `for v in <iter>` binds `v` to when that is statically known:
/// a list's element, a range's integer; otherwise unknown.
fn loop_element(iter: &Expr, iter_ty: &Ty, pair_key: bool) -> Ty {
    // PLAN-1182 (ruling 6): the key of `for (k, v) in <map>` is text.
    if pair_key {
        return Ty::Concrete(TypeRef::Builtin(TypeWord::Str));
    }
    if matches!(iter.kind, ExprKind::Range { .. }) {
        return Ty::Concrete(TypeRef::Builtin(TypeWord::Int));
    }
    match iter_ty {
        Ty::Concrete(TypeRef::Generic { name, args }) if name.name == "List" => args
            .first()
            .map(|a| Ty::Concrete(a.kind.clone()))
            .unwrap_or(Ty::Unknown),
        _ => Ty::Unknown,
    }
}

/// Whether a block (at any nesting depth) declares a bare `List.new()` local.
fn block_has_empty_list_new(b: &Block) -> bool {
    b.stmts.iter().any(|s| match s {
        Stmt::Let { value, .. } => is_empty_list_new(value),
        Stmt::If { then, els, .. } => {
            block_has_empty_list_new(then) || els.as_ref().is_some_and(block_has_empty_list_new)
        }
        Stmt::While { body, .. } | Stmt::Loop { body, .. } => block_has_empty_list_new(body),
        Stmt::ForIn { body, .. } => block_has_empty_list_new(body),
        _ => false,
    })
}

/// How many bare `List.new()` declarations remain in the program — the
/// measure `complete_with_seed` uses to decide whether a rewrite happened.
fn count_bare_list_new(program: &Program) -> usize {
    fn count_block(b: &Block, n: &mut usize) {
        for s in &b.stmts {
            match s {
                Stmt::Let { value, .. } => {
                    if is_empty_list_new(value) {
                        *n += 1;
                    }
                }
                Stmt::If { then, els, .. } => {
                    count_block(then, n);
                    if let Some(e) = els {
                        count_block(e, n);
                    }
                }
                Stmt::While { body, .. } | Stmt::Loop { body, .. } => count_block(body, n),
                Stmt::ForIn { body, .. } => count_block(body, n),
                _ => {}
            }
        }
    }
    let mut n = 0;
    for item in &program.items {
        match item {
            Item::Fn(f) => count_block(&f.body, &mut n),
            Item::Type(t) => {
                for m in &t.methods {
                    count_block(&m.body, &mut n);
                }
            }
            _ => {}
        }
    }
    n
}

/// `List.new()` with no type argument and no elements — the form a script
/// fills later with `push`.
fn is_empty_list_new(e: &Expr) -> bool {
    matches!(
        &e.kind,
        ExprKind::MethodCall {
            recv,
            name,
            args,
            instance: None,
        } if matches!(&recv.kind, ExprKind::Var(id) if id.name == "List")
            && name.name == "new"
            && args.is_empty()
    )
}

fn is_empty_list_init(e: &Expr) -> bool {
    is_empty_list_new(e) || matches!(&e.kind, ExprKind::ArrayLit(items) if items.is_empty())
}

/// What one function pushes into each of its empty `List.new()` locals:
/// the element type of every `xs.push(e)`, in source order.
fn collect_list_pushes(
    b: &Block,
    ctx: &mut Ctx,
    pending: &mut BTreeMap<String, Option<Vec<TypeRef>>>,
    outer: &Env,
) {
    let mut env = outer.clone();
    let mut sites = Vec::new();
    for s in &b.stmts {
        match s {
            Stmt::Let { name, ann, value, .. } => {
                if ann.is_none() && is_empty_list_init(value) {
                    pending.entry(name.name.clone()).or_insert(Some(Vec::new()));
                } else {
                    pending.remove(&name.name);
                }
                let inferred = estimate(value, &env, ctx, &mut sites);
                let ty = ann.as_ref().map_or(inferred, Ty::of_ann);
                env.0.insert(name.name.clone(), ty);
            }
            Stmt::Assign { target, value, .. } => {
                // A local re-bound to something else no longer names the
                // empty list.
                pending.remove(&target.base.name);
                estimate(value, &env, ctx, &mut sites);
            }
            Stmt::ExprStmt { value, .. } => {
                if let ExprKind::MethodCall {
                    recv,
                    name,
                    args,
                    instance: None,
                } = &value.kind
                {
                    if name.name == "push" && args.len() == 1 {
                        if let ExprKind::Var(id) = &recv.kind {
                            if let Some(Some(pushes)) = pending.get_mut(&id.name) {
                                if let Arg::Pos(e) = &args[0] {
                                    // Borrowed and owned text are one element
                                    // type here (`List<Str>`).
                                    pushes.push(match estimate(e, &env, ctx, &mut sites) {
                                        Ty::Concrete(TypeRef::Builtin(
                                            TypeWord::Str | TypeWord::StrOwned,
                                        )) => TypeRef::Builtin(TypeWord::Str),
                                        Ty::Concrete(tr) => tr,
                                        Ty::Unknown => TypeRef::Inferred,
                                    });
                                }
                            }
                        }
                    }
                }
                estimate(value, &env, ctx, &mut sites);
            }
            Stmt::If { then, els, .. } => {
                collect_list_pushes(then, ctx, pending, &env);
                if let Some(e) = els {
                    collect_list_pushes(e, ctx, pending, &env);
                }
            }
            Stmt::While { body, .. } | Stmt::Loop { body, .. } => {
                collect_list_pushes(body, ctx, pending, &env);
            }
            Stmt::Try {
                body,
                catch,
                finally,
                ..
            } => {
                collect_list_pushes(body, ctx, pending, &env);
                if let Some(cc) = catch {
                    collect_list_pushes(&cc.body, ctx, pending, &env);
                }
                if let Some(fb) = finally {
                    collect_list_pushes(fb, ctx, pending, &env);
                }
            }
            Stmt::With { body, .. } => collect_list_pushes(body, ctx, pending, &env),
            Stmt::IsMatch { arms, .. } => {
                for arm in arms {
                    collect_list_pushes(&arm.body, ctx, pending, &env);
                }
            }
            Stmt::AggIsMatch { arms, .. } => {
                for arm in arms {
                    if let crate::source::ast::AggArmBody::Block(b) = &arm.body {
                        collect_list_pushes(b, ctx, pending, &env);
                    }
                }
            }
            Stmt::ForIn {
                var,
                value,
                iter,
                body,
                ..
            } => {
                let it = estimate(iter, &env, ctx, &mut sites);
                let mut inner = env.clone();
                inner
                    .0
                    .insert(var.name.clone(), loop_element(iter, &it, value.is_some()));
                collect_list_pushes(body, ctx, pending, &inner);
            }
            _ => {}
        }
    }
}

/// Rewrite the empty `List.new()` of a local whose pushes agreed on one
/// element type into `List<T>.new()`.
fn patch_empty_lists(b: &mut Block, element: &BTreeMap<String, TypeRef>) {
    for s in &mut b.stmts {
        match s {
            Stmt::Let { name, ann, value, .. } => {
                if ann.is_none() && is_empty_list_init(value) {
                    if let Some(tr) = element.get(&name.name) {
                        let span = value.span;
                        if let ExprKind::MethodCall { recv, .. } = &mut value.kind {
                            recv.kind = ExprKind::GenericType {
                                name: super::ast::Ident {
                                    name: "List".into(),
                                    span,
                                },
                                args: vec![TypeAnn {
                                    kind: tr.clone(),
                                    span,
                                }],
                            };
                        } else if matches!(&value.kind, ExprKind::ArrayLit(items) if items.is_empty()) {
                            *ann = Some(TypeAnn {
                                kind: TypeRef::Generic {
                                    name: super::ast::Ident {
                                        name: "List".into(),
                                        span,
                                    },
                                    args: vec![TypeAnn {
                                        kind: tr.clone(),
                                        span,
                                    }],
                                },
                                span,
                            });
                        }
                    }
                }
            }
            Stmt::If { then, els, .. } => {
                patch_empty_lists(then, element);
                if let Some(e) = els {
                    patch_empty_lists(e, element);
                }
            }
            Stmt::While { body, .. } | Stmt::Loop { body, .. } => {
                patch_empty_lists(body, element);
            }
            Stmt::ForIn { body, .. } => patch_empty_lists(body, element),
            Stmt::Try {
                body,
                catch,
                finally,
                ..
            } => {
                patch_empty_lists(body, element);
                if let Some(cc) = catch {
                    patch_empty_lists(&mut cc.body, element);
                }
                if let Some(fb) = finally {
                    patch_empty_lists(fb, element);
                }
            }
            _ => {}
        }
    }
}

/// PLAN-1182: `var xs = List.new()` — an empty list with no type argument —
/// takes its element type from what the same function pushes into it, when
/// every push agrees on one type. A local that is never pushed to, or that
/// receives more than one type, is left as written: the binder's named
/// `source.list-new-empty` refusal then stands. Aliases, other functions
/// and re-bound locals are not followed.
fn infer_empty_lists(program: &mut Program, ctx: &mut Ctx) {
    for (index, item) in program.items.iter_mut().enumerate() {
        let Item::Fn(f) = item else {
            continue;
        };
        // The parameters are known by now — annotated, or inferred from the
        // call sites — so a pushed parameter has a type to offer.
        let mut outer = Env::default();
        for (pi, param) in f.params.iter().enumerate() {
            let ty = ctx
                .untyped
                .get(&index)
                .and_then(|u| u.params.get(pi))
                .cloned()
                .unwrap_or_else(|| Ty::of_ann(&param.ty));
            outer.0.insert(param.name.name.clone(), ty);
        }
        let mut pending: BTreeMap<String, Option<Vec<TypeRef>>> = BTreeMap::new();
        collect_list_pushes(&f.body, ctx, &mut pending, &outer);
        let element: BTreeMap<String, TypeRef> = pending
            .into_iter()
            .filter_map(|(name, pushes)| {
                let mut pushes = pushes?;
                let first = pushes.pop()?;
                if first == TypeRef::Inferred
                    || pushes
                        .iter()
                        .any(|tr| !type_ref_same(tr, &first) || *tr == TypeRef::Inferred)
                {
                    return None;
                }
                Some((name, first))
            })
            .collect();
        if !element.is_empty() {
            patch_empty_lists(&mut f.body, &element);
        }
    }
}

fn type_ref_same(a: &TypeRef, b: &TypeRef) -> bool {
    match (a, b) {
        (TypeRef::Builtin(x), TypeRef::Builtin(y)) => x == y,
        (TypeRef::TyVar(x), TypeRef::TyVar(y)) | (TypeRef::Record(x), TypeRef::Record(y)) => {
            x.name == y.name
        }
        (TypeRef::Generic { name: na, args: aa }, TypeRef::Generic { name: nb, args: ab }) => {
            na.name == nb.name
                && aa.len() == ab.len()
                && aa
                    .iter()
                    .zip(ab.iter())
                    .all(|(x, y)| type_ref_same(&x.kind, &y.kind))
        }
        (TypeRef::Optional(x), TypeRef::Optional(y))
        | (TypeRef::ResultBang(x), TypeRef::ResultBang(y))
        | (TypeRef::Stream(x), TypeRef::Stream(y)) => type_ref_same(&x.kind, &y.kind),
        (TypeRef::Tuple(xs), TypeRef::Tuple(ys)) => {
            xs.len() == ys.len()
                && xs
                    .iter()
                    .zip(ys.iter())
                    .all(|(x, y)| type_ref_same(&x.kind, &y.kind))
        }
        (
            TypeRef::Function { params: pa, result: ra },
            TypeRef::Function { params: pb, result: rb },
        ) => {
            pa.len() == pb.len()
                && pa
                    .iter()
                    .zip(pb.iter())
                    .all(|(x, y)| type_ref_same(&x.kind, &y.kind))
                && type_ref_same(&ra.kind, &rb.kind)
        }
        (TypeRef::Inferred, TypeRef::Inferred) => true,
        _ => false,
    }
}

/// Estimate an expression's type under the environment, recording call
/// sites of untyped functions along the way. Unknown shapes return
/// `Ty::Unknown` (deferred to a later fixed-point round).
fn estimate(
    e: &Expr,
    env: &Env,
    ctx: &mut Ctx,
    sites: &mut Vec<(String, Vec<(usize, Ty)>, Span)>,
) -> Ty {
    match &e.kind {
        ExprKind::IntLit(_) => Ty::Concrete(TypeRef::Builtin(TypeWord::Int)),
        ExprKind::BoolLit(_) => Ty::Concrete(TypeRef::Builtin(TypeWord::Bool)),
        ExprKind::StrLit(_) => Ty::Concrete(TypeRef::Builtin(TypeWord::StrOwned)),
        ExprKind::CharLit(_) => Ty::Concrete(TypeRef::Builtin(TypeWord::Char)),
        ExprKind::TypedLit { ty, .. } => Ty::Concrete(TypeRef::Builtin(*ty)),
        ExprKind::TupleLit(items) if items.is_empty() => {
            Ty::Concrete(TypeRef::Builtin(TypeWord::Void))
        }
        ExprKind::Var(id) => env.0.get(&id.name).cloned().unwrap_or(Ty::Unknown),
        ExprKind::Binary { op, lhs, rhs } => {
            let lt = estimate(lhs, env, ctx, sites);
            let rt = estimate(rhs, env, ctx, sites);
            let is_text = |t: &Ty| {
                matches!(
                    t,
                    Ty::Concrete(TypeRef::Builtin(TypeWord::Str | TypeWord::StrOwned))
                )
            };
            match op {
                BinOp::Lt
                | BinOp::Le
                | BinOp::Gt
                | BinOp::Ge
                | BinOp::Eq
                | BinOp::Ne
                | BinOp::And
                | BinOp::Or => Ty::Concrete(TypeRef::Builtin(TypeWord::Bool)),
                // A sum with a text operand is text (concatenation), whichever
                // side it is on — the legacy `+` of a shell script.
                BinOp::Add if is_text(&lt) || is_text(&rt) => {
                    Ty::Concrete(TypeRef::Builtin(TypeWord::StrOwned))
                }
                _ => lt,
            }
        }
        ExprKind::HashExpr { expr } => estimate(expr, env, ctx, sites),
        ExprKind::Unary { op, operand } => {
            let t = estimate(operand, env, ctx, sites);
            match op {
                crate::source::ast::UnaryOp::Not => Ty::Concrete(TypeRef::Builtin(TypeWord::Bool)),
                _ => t,
            }
        }
        ExprKind::Call { callee, args } => {
            // A positional constructor routes to the record when the name
            // is one; otherwise the free-function signature answers.
            for a in args {
                estimate_arg(a, env, ctx, sites);
            }
            if let Some(rec) = ctx.records.get(&callee.name) {
                return Ty::Concrete(TypeRef::Record(rec.name.clone()));
            }
            if callee.name == "__fstr"
                && !ctx.typed_rets.contains_key(&callee.name)
                && !ctx.untyped_idx.contains_key(&callee.name)
            {
                return Ty::Concrete(TypeRef::Builtin(TypeWord::StrOwned));
            }
            // The console builtins are Unit-result intrinsics (not user
            // fns); a trailing `print(..)` therefore types a void body.
            if matches!(callee.name.as_str(), "print" | "eprint" | "say")
                && !ctx.typed_rets.contains_key(&callee.name)
                && !ctx.untyped_idx.contains_key(&callee.name)
            {
                return Ty::Concrete(TypeRef::Builtin(TypeWord::Void));
            }
            // PLAN-1182 (T-06): the shell host's `system` returns owned text
            // (`shell_ops.rs`); a script threads that text into untyped
            // parameters, so the call site has to constrain them.
            if callee.name == "system"
                && !ctx.typed_rets.contains_key(&callee.name)
                && !ctx.untyped_idx.contains_key(&callee.name)
            {
                return Ty::Concrete(TypeRef::Builtin(TypeWord::StrOwned));
            }
            // PLAN-1182 (ruling 9): `system_status()` is the host's last exit
            // status — an int; a function returning it is not "uninferable".
            if callee.name == "system_status"
                && !ctx.typed_rets.contains_key(&callee.name)
                && !ctx.untyped_idx.contains_key(&callee.name)
            {
                return Ty::Concrete(TypeRef::Builtin(TypeWord::Int));
            }
            if ctx.untyped_idx.contains_key(&callee.name) {
                // Record the site: positional by index, named by name.
                let names: Vec<String> = ctx
                    .untyped_idx
                    .get(&callee.name)
                    .and_then(|&i| ctx.untyped.get(&i))
                    .map(|u| u.param_names.clone())
                    .unwrap_or_default();
                let slots: Vec<(usize, Ty)> = args
                    .iter()
                    .enumerate()
                    .filter_map(|(i, a)| {
                        let pos = match a {
                            Arg::Pos(_) | Arg::MovePos(_) => Some(i),
                            Arg::Named { name, .. } => names.iter().position(|n| *n == name.name),
                        }?;
                        let val = match a {
                            Arg::Pos(x) | Arg::MovePos(x) => x,
                            Arg::Named { value, .. } => value,
                        };
                        // A text parameter takes borrowed and owned text
                        // alike (the binder adapts), so a call site offers
                        // one text type — a literal and host text must not
                        // read as a conflict (PLAN-1182 T-03 chain 1).
                        Some((pos, as_borrowed_text(estimate(val, env, ctx, sites))))
                    })
                    .collect();
                let in_graft = ctx.grafted_from.is_some_and(|from| e.span.start >= from);
                if !in_graft {
                    sites.push((callee.name.clone(), slots, e.span));
                }
                let ret = ctx
                    .untyped_idx
                    .get(&callee.name)
                    .and_then(|&i| ctx.untyped.get(&i))
                    .map(|u| u.ret.clone())
                    .unwrap_or(Ty::Unknown);
                return ret;
            }
            ctx.typed_rets
                .get(&callee.name)
                .cloned()
                .unwrap_or(Ty::Unknown)
        }
        ExprKind::ArrayLit(values) => {
            estimate_collection("List", e.span, values.iter(), env, ctx, sites)
        }
        ExprKind::ArrayConditionalElem { cond, value } => {
            estimate(cond, env, ctx, sites);
            estimate(value, env, ctx, sites)
        }
        ExprKind::ObjectLit { fields } => {
            for field in fields {
                estimate(&field.value, env, ctx, sites);
            }
            // Ordinary Auto object literals use the shared Dyn element type.
            Ty::Concrete(TypeRef::Generic {
                name: super::ast::Ident {
                    name: super::resolve::INFERRED_OBJECT_TYPE.into(),
                    span: e.span,
                },
                args: Vec::new(),
            })
        }
        ExprKind::If {
            cond,
            then,
            else_chain,
            els,
            ..
        } => {
            estimate(cond, env, ctx, sites);
            let mut result = estimate(then, env, ctx, sites);
            for (c, v) in else_chain {
                estimate(c, env, ctx, sites);
                let branch = estimate(v, env, ctx, sites);
                if matches!(result, Ty::Unknown) {
                    result = branch;
                }
            }
            if let Some(e) = els {
                let branch = estimate(e, env, ctx, sites);
                if matches!(result, Ty::Unknown) {
                    result = branch;
                }
            }
            result
        }
        ExprKind::CtorNamed { ty, fields, .. } => {
            for f in fields {
                estimate(&f.value, env, ctx, sites);
            }
            Ty::Concrete(TypeRef::Record(ty.clone()))
        }
        ExprKind::Field { base, name } => {
            let bt = estimate(base, env, ctx, sites);
            if let Ty::Concrete(TypeRef::Record(r)) = bt {
                if let Some(rec) = ctx.records.get(&r.name) {
                    for f in &rec.fields {
                        if f.name.name == name.name {
                            return Ty::of_ann(&f.ty);
                        }
                    }
                }
            }
            Ty::Unknown
        }
        ExprKind::Method { recv, name, args }
        | ExprKind::MethodCall {
            recv, name, args, ..
        } => {
            let rt = estimate(recv, env, ctx, sites);
            for a in args {
                estimate_arg(a, env, ctx, sites);
            }
            if name.name == "clone" || (name.name == "move" && args.is_empty()) {
                return rt;
            }
            if let Ty::Concrete(TypeRef::Record(r)) = &rt {
                let key = format!("{}::{}", r.name, name.name);
                if let Some(t) = ctx.method_rets.get(&key) {
                    return t.clone();
                }
                // A bare List on the AGE package surface carries dynamic
                // elements, but its length has the same type as List<T>.
                // Respect a user-defined record and its methods first.
                if r.name == "List"
                    && !ctx.records.contains_key("List")
                    && name.name == "len"
                    && args.is_empty()
                {
                    return Ty::Concrete(TypeRef::Builtin(TypeWord::Int));
                }
            }
            if name.name == "spawn"
                && matches!(&recv.kind, ExprKind::Var(id) if id.name == "Task")
                && !ctx.records.contains_key("Task")
                && matches!(rt, Ty::Unknown)
            {
                if let Some(Arg::Pos(Expr {
                    kind: ExprKind::StrLit(task),
                    ..
                })) = args.first()
                {
                    if let Some(message) = ctx.task_messages.get(task) {
                        return Ty::Concrete(TypeRef::Generic {
                            name: super::ast::Ident {
                                name: "TaskRef".into(),
                                span: e.span,
                            },
                            args: vec![message.clone()],
                        });
                    }
                }
            }
            if matches!(&rt, Ty::Concrete(TypeRef::Generic { name, .. }) if name.name == "TaskRef")
                && matches!(name.name.as_str(), "send" | "stop")
            {
                return Ty::Concrete(TypeRef::Builtin(TypeWord::Void));
            }
            if name.name == "to_upper"
                && args.is_empty()
                && matches!(
                    rt,
                    Ty::Concrete(TypeRef::Builtin(TypeWord::Str | TypeWord::StrOwned))
                )
            {
                return Ty::Concrete(TypeRef::Builtin(TypeWord::StrOwned));
            }
            if matches!(name.name.as_str(), "to_string" | "str")
                && args.is_empty()
                && matches!(
                    rt,
                    Ty::Concrete(TypeRef::Builtin(
                        TypeWord::Int
                            | TypeWord::I32
                            | TypeWord::I8
                            | TypeWord::U8
                            | TypeWord::Byte
                            | TypeWord::Uint
                            | TypeWord::U32
                            | TypeWord::I64
                            | TypeWord::U64
                            | TypeWord::Float
                            | TypeWord::Double
                            | TypeWord::F64
                    ))
                )
            {
                return Ty::Concrete(TypeRef::Builtin(TypeWord::StrOwned));
            }
            // PLAN-1182 (T-06): the text chain a shell script leans on —
            // host text, its methods and the list they produce — is typed
            // here, by what the binder actually returns for it, so a call
            // site can constrain an untyped parameter.
            if let Some(t) = text_method_type(&name.name, &rt, args.len(), e.span) {
                return t;
            }
            // PLAN-1182: `list.get(i)` reads an element — its type is the
            // list's element type, the same as `list[i]`.
            if name.name == "get" && args.len() == 1 {
                if let Some(t) = list_element_of(&rt) {
                    return t;
                }
            }
            // PLAN-1182: `List<T>.new()` — the receiver is the type word
            // itself, so the container carries `T` (including the typed form
            // `infer_empty_lists` rewrites a bare `List.new()` into).
            if name.name == "new" {
                if let ExprKind::GenericType {
                    name: ty,
                    args: targs,
                } = &recv.kind
                {
                    return Ty::Concrete(TypeRef::Generic {
                        name: ty.clone(),
                        args: targs.clone(),
                    });
                }
            }
            Ty::Unknown
        }
        // PLAN-1182 (Dyn-parameter line): reading an element of a statically
        // known list carries that element's type, so a call site can constrain
        // an untyped parameter (`fields.get(0)`, `fields[0]`).
        ExprKind::Index { base, index } => {
            let bt = estimate(base, env, ctx, sites);
            estimate(index, env, ctx, sites);
            list_element_of(&bt).unwrap_or(Ty::Unknown)
        }
        ExprKind::Go(_) => Ty::Concrete(TypeRef::Builtin(TypeWord::Void)),
        // PLAN-1182: `.move t` / `t.view` name a local to hand over — the
        // argument's type is that local's, so `xs.push(t.move)` offers a real
        // element type instead of "unknown"; `.view` borrows an owned `Str` as
        // `str`.
        ExprKind::MutArg { name } => env.0.get(&name.name).cloned().unwrap_or(Ty::Unknown),
        ExprKind::ViewArg { name } => match env.0.get(&name.name) {
            Some(Ty::Concrete(TypeRef::Builtin(TypeWord::StrOwned))) => {
                Ty::Concrete(TypeRef::Builtin(TypeWord::Str))
            }
            Some(ty) => ty.clone(),
            None => Ty::Unknown,
        },
        // PLAN-1182: `List<T>.new()` (a receiver written with a type
        // argument, including the one `infer_empty_lists` rewrites an
        // unannotated `List.new()` into) has that container's type.
        ExprKind::GenericType { name, args } => Ty::Concrete(TypeRef::Generic {
            name: name.clone(),
            args: args.iter().map(|a| a.clone()).collect(),
        }),
        _ => Ty::Unknown,
    }
}

/// PLAN-1182: the element type of a statically known list.
fn list_element_of(ty: &Ty) -> Option<Ty> {
    match ty {
        Ty::Concrete(TypeRef::Generic { name, args }) if name.name == "List" => {
            args.first().map(|a| Ty::Concrete(a.kind.clone()))
        }
        _ => None,
    }
}

/// The result type of a text method as the binder resolves it (PLAN-1182,
/// T-06): each row was read off the binder by assigning the method's result
/// to an explicitly typed local. A method that is not listed keeps its
/// `Unknown` estimate — nothing is guessed here.
fn text_method_type(name: &str, rt: &Ty, argc: usize, span: Span) -> Option<Ty> {
    let text = matches!(
        rt,
        Ty::Concrete(TypeRef::Builtin(TypeWord::Str | TypeWord::StrOwned))
    );
    let list = |elem: TypeWord| {
        Ty::Concrete(TypeRef::Generic {
            name: super::ast::Ident {
                name: "List".into(),
                span,
            },
            args: vec![TypeAnn {
                kind: TypeRef::Builtin(elem),
                span,
            }],
        })
    };
    let of = |word: TypeWord| Ty::Concrete(TypeRef::Builtin(word));
    let list_len = argc == 0
        && matches!(rt, Ty::Concrete(TypeRef::Generic { name, .. }) if name.name == "List");
    match name {
        "len" if text && argc == 0 => Some(of(TypeWord::Int)),
        "len" if list_len => Some(of(TypeWord::Int)),
        "join"
            if argc == 1
                && matches!(rt, Ty::Concrete(TypeRef::Generic { name, .. }) if name.name == "List") =>
        {
            Some(of(TypeWord::StrOwned))
        }
        "clone" | "to_string" if text && argc == 0 => Some(of(TypeWord::StrOwned)),
        "trim" if text && argc == 0 => Some(of(TypeWord::StrOwned)),
        "to_upper" | "to_lower" | "upper" | "lower" | "reverse" if text && argc == 0 => {
            Some(of(TypeWord::StrOwned))
        }
        "repeat" if text && argc == 1 => Some(of(TypeWord::StrOwned)),
        "substr" if text && argc == 2 => Some(of(TypeWord::StrOwned)),
        "split" if text && argc == 1 => Some(list(TypeWord::Str)),
        "lines" if text && argc == 0 => Some(list(TypeWord::Str)),
        "replace" if text && argc == 2 => Some(of(TypeWord::StrOwned)),
        // PLAN-984 (B-SHELL): `text.sub(from, to)` is a text slice — a
        // borrowed view like `trim`, so the same element rules apply.
        "sub" if text && argc == 2 => Some(of(TypeWord::Str)),
        // `s.find(needle)` answers the first index, or nothing.
        "find" if text && argc == 1 => Some(Ty::Concrete(TypeRef::Generic {
            name: super::ast::Ident {
                name: "Option".into(),
                span,
            },
            args: vec![TypeAnn {
                kind: TypeRef::Builtin(TypeWord::Int),
                span,
            }],
        })),
        "find" if text && argc == 2 => Some(of(TypeWord::Int)),
        "to_int" if text && argc == 0 => Some(Ty::Concrete(TypeRef::Generic {
            name: super::ast::Ident {
                name: "Option".into(),
                span,
            },
            args: vec![TypeAnn {
                kind: TypeRef::Builtin(TypeWord::Int),
                span,
            }],
        })),
        // PLAN-1182 (ruling 7): the legacy `to_uint` teaches an explicit
        // `?u64`; `parse_u64` yields that optional, whose value is a U64.
        "to_uint" if text && argc == 0 => Some(of(TypeWord::U64)),
        "parse_u64" if text && argc == 0 => Some(Ty::Concrete(TypeRef::Generic {
            name: super::ast::Ident {
                name: "Option".into(),
                span,
            },
            args: vec![TypeAnn {
                kind: TypeRef::Builtin(TypeWord::U64),
                span,
            }],
        })),
        "contains" | "starts_with" | "ends_with" if text => Some(of(TypeWord::Bool)),
        _ => None,
    }
}

fn estimate_collection<'a>(
    name: &str,
    span: Span,
    values: impl IntoIterator<Item = &'a Expr>,
    env: &Env,
    ctx: &mut Ctx,
    sites: &mut Vec<(String, Vec<(usize, Ty)>, Span)>,
) -> Ty {
    let mut common = None;
    for value in values {
        let Ty::Concrete(ty) = estimate(value, env, ctx, sites) else {
            return Ty::Unknown;
        };
        if common.as_ref().is_some_and(|previous| previous != &ty) {
            return Ty::Unknown;
        }
        common = Some(ty);
    }
    match common {
        Some(kind) => Ty::Concrete(TypeRef::Generic {
            name: super::ast::Ident {
                name: name.into(),
                span,
            },
            args: vec![TypeAnn { kind, span }],
        }),
        None => Ty::Unknown,
    }
}

fn estimate_arg(
    a: &Arg,
    env: &Env,
    ctx: &mut Ctx,
    sites: &mut Vec<(String, Vec<(usize, Ty)>, Span)>,
) {
    match a {
        Arg::Pos(x) | Arg::MovePos(x) => {
            estimate(x, env, ctx, sites);
        }
        Arg::Named { value, .. } => {
            estimate(value, env, ctx, sites);
        }
    }
}

/// Feed the collected argument types into the untyped parameter slots.
/// The FIRST concrete shape wins; a later DIVERGENT shape at another site
/// is a named `bind/source.inference` rejection at that site (never a
/// silent first-wins under conflicting evidence).
fn feed_sites(
    ctx: &mut Ctx,
    sites: Vec<(String, Vec<(usize, Ty)>, Span)>,
    diags: &mut Vec<Diagnostic>,
) {
    for (callee, slots, span) in sites {
        let Some(&idx) = ctx.untyped_idx.get(&callee) else {
            continue;
        };
        let Some(u) = ctx.untyped.get_mut(&idx) else {
            continue;
        };
        for (pos, ty) in slots {
            // Explicit parameters are checked by resolve, including conversions
            // such as passing an owned string to a borrowed text parameter.
            if u.inferred_params.get(pos) != Some(&true) {
                continue;
            }
            if let Ty::Concrete(t) = ty {
                if let Some(slot) = u.params.get_mut(pos) {
                    match slot {
                        Ty::Unknown => *slot = Ty::Concrete(t),
                        Ty::Concrete(prev) if prev != &t => {
                            diags.push(Diagnostic::new(
                                Stage::Bind,
                                "source.inference",
                                format!(
                                    "conflicting argument types for parameter `{}` of `{}` ({} vs {})",
                                    u.param_names.get(pos).map(|n| n.as_str()).unwrap_or("?"),
                                    u.name,
                                    ty_text(&Ty::Concrete(prev.clone())),
                                    ty_text(&Ty::Concrete(t.clone()))
                                ),
                                span,
                            ));
                        }
                        _ => {}
                    }
                }
            }
        }
    }
}

/// Derive each untyped function's return slot from its body (tail + return
/// statements) under the CURRENT parameter slots.
fn derive_returns(program: &Program, ctx: &mut Ctx, diags: &mut Vec<Diagnostic>) {
    let idxs: Vec<usize> = ctx.untyped.keys().cloned().collect();
    for idx in idxs {
        let Item::Fn(f) = &program.items[idx] else {
            continue;
        };
        if f.ret.kind != TypeRef::Inferred {
            continue;
        }
        let env = fn_env(f, ctx);
        let mut dummy_sites: Vec<(String, Vec<(usize, Ty)>, Span)> = Vec::new();
        let mut tails: Vec<Ty> = Vec::new();
        collect_block_value(&f.body, &env, ctx, &mut dummy_sites, &mut tails);
        let mut agreed: Option<Ty> = None;
        for t in tails.iter().cloned() {
            if let Ty::Concrete(tr) = t {
                match &agreed {
                    None => agreed = Some(Ty::Concrete(tr)),
                    Some(Ty::Concrete(prev)) if prev == &tr => {}
                    Some(Ty::Concrete(TypeRef::Generic { name: a, args: aa }))
                        if matches!(
                            &tr,
                            TypeRef::Generic { name: b, args: ba }
                                if a.name == b.name && aa.is_empty() && ba.is_empty()
                        ) => {}
                    Some(Ty::Concrete(TypeRef::Record(a)))
                        if matches!(&tr, TypeRef::Record(b) if a.name == b.name) => {}
                    // PLAN-1190（041 `dock_without_group`）：匿名对象字面量（`<inferred-object>`）
                    // 与动态 `Val` 在 AGE 包面同归动态值 `Val`。
                    Some(Ty::Concrete(TypeRef::Generic { name: a, args: aa }))
                        if a.name == super::resolve::INFERRED_OBJECT_TYPE
                            && aa.is_empty()
                            && matches!(&tr, TypeRef::Record(b) if b.name == "Val") =>
                    {
                        agreed = Some(Ty::Concrete(tr));
                    }
                    Some(Ty::Concrete(TypeRef::Record(a)))
                        if a.name == "Val"
                            && matches!(
                                &tr,
                                TypeRef::Generic { name: b, args: ba }
                                    if b.name == super::resolve::INFERRED_OBJECT_TYPE && ba.is_empty()
                            ) => {}
                    Some(Ty::Concrete(TypeRef::Builtin(prev)))
                        if matches!(&tr, TypeRef::Builtin(next)
                            if super::resolve::vt_of_word(*prev) == super::resolve::vt_of_word(*next)) => {}
                    Some(Ty::Concrete(prev)) => {
                        diags.push(Diagnostic::new(
                            Stage::Bind,
                            "source.inference",
                            format!(
                                "the body of `{}` produces conflicting return types ({} vs {})",
                                f.name.name,
                                ty_text(&Ty::Concrete(prev.clone())),
                                ty_text(&Ty::Concrete(tr.clone()))
                            ),
                            f.name.span,
                        ));
                    }
                    _ => {}
                }
            }
        }
        // PLAN-1182: a function that ends in a method call whose result is
        // not known (`xs.push(e)` on a list the binder could not type) and
        // produces no other value returns nothing — it is not "a value of
        // an unknown type".
        let ends_in_a_method_call = matches!(
            block_tail(&f.body),
            Some(Expr {
                kind: ExprKind::MethodCall { .. },
                ..
            })
        );
        if agreed.is_none()
            && ends_in_a_method_call
            && !tails.iter().any(|t| matches!(t, Ty::Concrete(_)))
        {
            agreed = Some(Ty::Concrete(TypeRef::Builtin(TypeWord::Void)));
        }
        if let Some(Ty::Concrete(tr)) = agreed {
            if let Some(u) = ctx.untyped.get_mut(&idx) {
                u.ret = Ty::Concrete(tr);
            }
        }
    }
}

/// PLAN-1182: a loop body contributes only its `return` values to the
/// function's result — never its trailing expression. `for l in lines {
/// print(l) }` at the end of an int function is not a void return.
fn bind_agg_arm_env(
    arm: &super::ast::AggMatchArm,
    scrutinee: Option<&Expr>,
    env: &Env,
    ctx: &Ctx,
) -> Env {
    let mut inner = env.clone();
    if let super::ast::MatchPattern::Variant {
        qual,
        name,
        bindings,
    } = &arm.pat
    {
        if bindings.len() == 1 && !ctx.enums.is_empty() {
            let enum_hint = qual
                .as_ref()
                .map(|q| q.name.rsplit('.').next().unwrap_or(&q.name).to_string())
                .or_else(|| {
                    scrutinee.and_then(|s| match &s.kind {
                        ExprKind::Var(id) => match env.0.get(&id.name) {
                            Some(Ty::Concrete(TypeRef::Record(r))) => {
                                Some(r.name.rsplit('.').next().unwrap_or(&r.name).to_string())
                            }
                            _ => None,
                        },
                        _ => None,
                    })
                });
            if let Some(hint) = enum_hint {
                let suffix = format!("_{hint}");
                if let Some(enum_item) = ctx
                    .enums
                    .iter()
                    .find(|(k, _)| *k == &hint || k.ends_with(&suffix))
                    .map(|(_, e)| *e)
                {
                    if let Some(arm_decl) = enum_item.arms.iter().find(|a| a.name.name == name.name)
                    {
                        if let Some(payload) = &arm_decl.payload {
                            let ty = match &payload.kind {
                                TypeRef::Builtin(TypeWord::Str) => {
                                    Ty::Concrete(TypeRef::Builtin(TypeWord::StrOwned))
                                }
                                _ => Ty::of_ann(payload),
                            };
                            inner.0.insert(bindings[0].name.clone(), ty);
                        }
                    }
                }
            }
        }
    }
    inner
}

fn collect_loop_value_with_promoted(
    b: &Block,
    env: &Env,
    ctx: &mut Ctx,
    sites: &mut Vec<(String, Vec<(usize, Ty)>, Span)>,
    tails: &mut Vec<Ty>,
    promoted_locals: &std::collections::BTreeSet<String>,
) {
    let owned = Ty::Concrete(TypeRef::Builtin(TypeWord::StrOwned));
    let mut env = env.clone();
    for s in &b.stmts {
        match s {
            Stmt::Let {
                name, ann, value, ..
            } => {
                let inferred = estimate(value, &env, ctx, sites);
                let mut ty = ann.as_ref().map_or(inferred, Ty::of_ann);
                if promoted_locals.contains(&name.name)
                    && matches!(
                        ty,
                        Ty::Concrete(TypeRef::Builtin(TypeWord::Str | TypeWord::StrOwned))
                    )
                {
                    ty = owned.clone();
                }
                env.0.insert(name.name.clone(), ty);
            }
            Stmt::VarUninit { name, ann, .. } => {
                let mut ty = Ty::of_ann(ann);
                if promoted_locals.contains(&name.name)
                    && matches!(
                        ty,
                        Ty::Concrete(TypeRef::Builtin(TypeWord::Str | TypeWord::StrOwned))
                    )
                {
                    ty = owned.clone();
                }
                env.0.insert(name.name.clone(), ty);
            }
            Stmt::Return { value, .. } => tails.push(if is_bare_return(value) {
                Ty::Concrete(TypeRef::Builtin(TypeWord::Void))
            } else {
                estimate(value, &env, ctx, sites)
            }),
            Stmt::If { then, els, .. } => {
                collect_loop_value_with_promoted(then, &env, ctx, sites, tails, promoted_locals);
                if let Some(e) = els {
                    collect_loop_value_with_promoted(e, &env, ctx, sites, tails, promoted_locals);
                }
            }
            Stmt::While { body, .. } | Stmt::Loop { body, .. } => {
                collect_loop_value_with_promoted(body, &env, ctx, sites, tails, promoted_locals);
            }
            Stmt::ForIn {
                var,
                value,
                iter,
                body,
                ..
            } => {
                let it = estimate(iter, &env, ctx, sites);
                let mut inner = env.clone();
                inner
                    .0
                    .insert(var.name.clone(), loop_element(iter, &it, value.is_some()));
                collect_loop_value_with_promoted(body, &inner, ctx, sites, tails, promoted_locals);
            }
            Stmt::IsMatch { arms, .. } => {
                for a in arms {
                    collect_loop_value_with_promoted(
                        &a.body,
                        &env,
                        ctx,
                        sites,
                        tails,
                        promoted_locals,
                    );
                }
            }
            Stmt::AggIsMatch { arms, .. } => {
                for a in arms {
                    let inner_env = bind_agg_arm_env(a, None, &env, ctx);
                    match &a.body {
                        super::ast::AggArmBody::Block(inner) => {
                            collect_loop_value_with_promoted(
                                inner,
                                &inner_env,
                                ctx,
                                sites,
                                tails,
                                promoted_locals,
                            );
                        }
                        super::ast::AggArmBody::Expr(expr) => {
                            estimate(expr, &inner_env, ctx, sites);
                        }
                    }
                }
            }
            Stmt::Try {
                body,
                catch,
                finally,
                ..
            } => {
                collect_loop_value_with_promoted(body, &env, ctx, sites, tails, promoted_locals);
                if let Some(c) = catch {
                    collect_loop_value_with_promoted(
                        &c.body,
                        &env,
                        ctx,
                        sites,
                        tails,
                        promoted_locals,
                    );
                }
                if let Some(f) = finally {
                    collect_loop_value_with_promoted(f, &env, ctx, sites, tails, promoted_locals);
                }
            }
            Stmt::With { body, .. } => {
                collect_loop_value_with_promoted(body, &env, ctx, sites, tails, promoted_locals);
            }
            // Everything else is walked for call sites only (no value).
            Stmt::ExprStmt { value, .. } | Stmt::Assign { value, .. } => {
                estimate(value, &env, ctx, sites);
            }
            _ => {}
        }
    }
}

fn collect_block_value(
    b: &Block,
    env: &Env,
    ctx: &mut Ctx,
    sites: &mut Vec<(String, Vec<(usize, Ty)>, Span)>,
    tails: &mut Vec<Ty>,
) {
    let empty = std::collections::BTreeSet::new();
    collect_block_value_with_promoted(b, env, ctx, sites, tails, &empty);
}

fn collect_block_value_with_promoted(
    b: &Block,
    env: &Env,
    ctx: &mut Ctx,
    sites: &mut Vec<(String, Vec<(usize, Ty)>, Span)>,
    tails: &mut Vec<Ty>,
    promoted_locals: &std::collections::BTreeSet<String>,
) {
    let owned = Ty::Concrete(TypeRef::Builtin(TypeWord::StrOwned));
    let mut env = env.clone();
    for s in &b.stmts {
        match s {
            Stmt::Let {
                name, ann, value, ..
            } => {
                let inferred = estimate(value, &env, ctx, sites);
                let mut ty = ann.as_ref().map_or(inferred, Ty::of_ann);
                if promoted_locals.contains(&name.name)
                    && matches!(
                        ty,
                        Ty::Concrete(TypeRef::Builtin(TypeWord::Str | TypeWord::StrOwned))
                    )
                {
                    ty = owned.clone();
                }
                env.0.insert(name.name.clone(), ty);
            }
            Stmt::VarUninit { name, ann, .. } => {
                let mut ty = Ty::of_ann(ann);
                if promoted_locals.contains(&name.name)
                    && matches!(
                        ty,
                        Ty::Concrete(TypeRef::Builtin(TypeWord::Str | TypeWord::StrOwned))
                    )
                {
                    ty = owned.clone();
                }
                env.0.insert(name.name.clone(), ty);
            }
            // A valueless `return` is a Unit tail: every return bare = a
            // function with no result; bare mixed with a value keeps the
            // conflicting-return-types rejection below.
            Stmt::Return { value, .. } => tails.push(if is_bare_return(value) {
                Ty::Concrete(TypeRef::Builtin(TypeWord::Void))
            } else {
                estimate(value, &env, ctx, sites)
            }),
            Stmt::ExprStmt { value, .. } => {
                // Only the trailing statement is the tail value; a call that
                // never returns is not one (its arguments are still walked).
                if std::ptr::eq(s, b.stmts.last().expect("checked in loop")) {
                    if is_no_result_call(value) {
                        estimate(value, &env, ctx, sites);
                    } else {
                        tails.push(estimate(value, &env, ctx, sites));
                    }
                } else {
                    estimate(value, &env, ctx, sites);
                }
            }
            Stmt::If {
                cond, then, els, ..
            } => {
                estimate(cond, &env, ctx, sites);
                // PLAN-1182: an if-arm's trailing expression is that arm's
                // value, not the function's — `if x { print(y) }` inside a
                // value-returning function is not a void return.
                collect_loop_value_with_promoted(then, &env, ctx, sites, tails, promoted_locals);
                if let Some(e) = els {
                    collect_loop_value_with_promoted(e, &env, ctx, sites, tails, promoted_locals);
                }
            }
            Stmt::While { cond, body, .. } => {
                estimate(cond, &env, ctx, sites);
                collect_loop_value_with_promoted(body, &env, ctx, sites, tails, promoted_locals);
            }
            Stmt::Loop { body, .. } => {
                collect_loop_value_with_promoted(body, &env, ctx, sites, tails, promoted_locals)
            }
            Stmt::ForIn {
                var,
                value,
                iter,
                body,
                ..
            } => {
                let it = estimate(iter, &env, ctx, sites);
                let mut inner = env.clone();
                inner
                    .0
                    .insert(var.name.clone(), loop_element(iter, &it, value.is_some()));
                collect_loop_value_with_promoted(body, &inner, ctx, sites, tails, promoted_locals);
            }
            Stmt::Assign { value, .. } => {
                estimate(value, &env, ctx, sites);
            }
            Stmt::IsMatch { arms, .. } => {
                for a in arms {
                    collect_loop_value_with_promoted(
                        &a.body,
                        &env,
                        ctx,
                        sites,
                        tails,
                        promoted_locals,
                    );
                }
            }
            Stmt::AggIsMatch { scrutinee, arms, .. } => {
                estimate(scrutinee, &env, ctx, sites);
                for a in arms {
                    let inner_env = bind_agg_arm_env(a, Some(scrutinee), &env, ctx);
                    match &a.body {
                        super::ast::AggArmBody::Block(inner) => {
                            collect_loop_value_with_promoted(
                                inner,
                                &inner_env,
                                ctx,
                                sites,
                                tails,
                                promoted_locals,
                            );
                        }
                        super::ast::AggArmBody::Expr(expr) => {
                            estimate(expr, &inner_env, ctx, sites);
                        }
                    }
                }
            }
            Stmt::Try {
                body,
                catch,
                finally,
                ..
            } => {
                collect_loop_value_with_promoted(body, &env, ctx, sites, tails, promoted_locals);
                if let Some(c) = catch {
                    collect_loop_value_with_promoted(
                        &c.body,
                        &env,
                        ctx,
                        sites,
                        tails,
                        promoted_locals,
                    );
                }
                if let Some(f) = finally {
                    collect_loop_value_with_promoted(f, &env, ctx, sites, tails, promoted_locals);
                }
            }
            Stmt::With { body, .. } => {
                collect_loop_value_with_promoted(body, &env, ctx, sites, tails, promoted_locals);
            }
            _ => {}
        }
    }
}

/// PLAN-1081 (T-03)：嵌套 fn 项的原位补全（auto 面）。只走语句块（lambda
/// 内部不到达——resolve 侧具名拒），递归 if/while/loop/for/hold/try 体。
fn complete_nested_items(
    program: &mut Program,
    owned_rets: &BTreeMap<String, TypeRef>,
    diags: &mut Vec<Diagnostic>,
) {
    for item in program.items.iter_mut() {
        if let Item::Fn(f) = item {
            complete_nested_block(&mut f.body, owned_rets, diags);
        }
    }
}

/// 嵌套项体尾类型的最小估计器（本批冻结面）：控制台内建（print/eprint/say）
/// = Unit；模块 fn 调用 = 其已解析返回；int/bool 字面量。其余形状不产出
/// Concrete（落到显式返回要求）。
fn nested_tail_ty(e: &Expr, owned_rets: &BTreeMap<String, TypeRef>) -> Option<TypeRef> {
    match &e.kind {
        ExprKind::Call { callee, .. } => {
            if matches!(callee.name.as_str(), "print" | "eprint" | "say") {
                Some(TypeRef::Builtin(TypeWord::Void))
            } else {
                owned_rets.get(&callee.name).cloned()
            }
        }
        ExprKind::IntLit(_) => Some(TypeRef::Builtin(TypeWord::Int)),
        ExprKind::BoolLit(_) => Some(TypeRef::Builtin(TypeWord::Bool)),
        _ => None,
    }
}

/// 收集嵌套项体的值尾（return/尾表达式/if 臂内的 return），返回
/// （一致类型, 是否冲突）。
fn nested_body_ret(b: &Block, owned_rets: &BTreeMap<String, TypeRef>) -> (Option<TypeRef>, bool) {
    let mut agreed: Option<TypeRef> = None;
    let mut conflict = false;
    fn feed(
        e: &Expr,
        owned_rets: &BTreeMap<String, TypeRef>,
        agreed: &mut Option<TypeRef>,
        conflict: &mut bool,
    ) {
        if let Some(tr) = nested_tail_ty(e, owned_rets) {
            match agreed {
                None => *agreed = Some(tr),
                Some(prev) if *prev == tr => {}
                Some(_) => *conflict = true,
            }
        }
    }
    fn walk(
        block: &Block,
        owned_rets: &BTreeMap<String, TypeRef>,
        agreed: &mut Option<TypeRef>,
        conflict: &mut bool,
    ) {
        for st in &block.stmts {
            match st {
                Stmt::Return { value, .. } => feed(value, owned_rets, agreed, conflict),
                Stmt::ExprStmt { value, .. } => feed(value, owned_rets, agreed, conflict),
                Stmt::If { then, els, .. } => {
                    for bl in std::iter::once(then).chain(els.iter()) {
                        for st2 in &bl.stmts {
                            if let Stmt::Return { value, .. } = st2 {
                                feed(value, owned_rets, agreed, conflict);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }
    walk(b, owned_rets, &mut agreed, &mut conflict);
    (agreed, conflict)
}

fn complete_nested_block(
    b: &mut Block,
    owned_rets: &BTreeMap<String, TypeRef>,
    diags: &mut Vec<Diagnostic>,
) {
    for stmt in b.stmts.iter_mut() {
        match stmt {
            Stmt::NestedFn { item } => {
                for p in item.params.iter() {
                    if p.ty.kind == TypeRef::Inferred {
                        diags.push(Diagnostic::new(
                            Stage::Bind,
                            "source.inference",
                            format!(
                                "a nested fn item requires annotated parameters (`fn {}(n int) ...`)",
                                item.name.name
                            ),
                            p.name.span,
                        ));
                    }
                }
                if item.ret.kind == TypeRef::Inferred {
                    let (agreed, conflict) = nested_body_ret(&item.body, owned_rets);
                    if conflict {
                        diags.push(Diagnostic::new(
                            Stage::Bind,
                            "source.inference",
                            format!(
                                "the body of `{}` produces conflicting return types",
                                item.name.name
                            ),
                            item.name.span,
                        ));
                    } else {
                        match agreed {
                            Some(tr) => {
                                item.ret = TypeAnn {
                                    kind: tr,
                                    span: item.ret.span,
                                };
                            }
                            None => {
                                if !returns_value(&item.body) {
                                    item.ret = TypeAnn {
                                        kind: TypeRef::Builtin(TypeWord::Void),
                                        span: item.ret.span,
                                    };
                                } else {
                                    diags.push(Diagnostic::new(
                                        Stage::Bind,
                                        "source.inference",
                                        format!(
                                            "the return type of `{}` cannot be inferred from its body (nested fn items need an explicit return type when they return a value)",
                                            item.name.name
                                        ),
                                        item.name.span,
                                    ));
                                }
                            }
                        }
                    }
                }
                complete_nested_block(&mut item.body, owned_rets, diags);
            }
            Stmt::If { then, els, .. } => {
                complete_nested_block(then, owned_rets, diags);
                if let Some(eb) = els {
                    complete_nested_block(eb, owned_rets, diags);
                }
            }
            Stmt::While { body, .. }
            | Stmt::Loop { body, .. }
            | Stmt::ForIn { body, .. }
            | Stmt::Hold { body, .. } => {
                complete_nested_block(body, owned_rets, diags);
            }
            Stmt::Try {
                body,
                catch,
                finally,
                ..
            } => {
                complete_nested_block(body, owned_rets, diags);
                if let Some(cc) = catch {
                    complete_nested_block(&mut cc.body, owned_rets, diags);
                }
                if let Some(fb) = finally {
                    complete_nested_block(fb, owned_rets, diags);
                }
            }
            _ => {}
        }
    }
}

// Use the same boolean match projection as an explicit if value. Only
// complete tails contribute a script result.
fn normalize_script_if(block: &mut Block) {
    let Some(last) = block.stmts.last_mut() else {
        return;
    };
    let Stmt::If {
        cond,
        then,
        els: Some(els),
        span,
    } = last
    else {
        return;
    };
    normalize_script_if(then);
    normalize_script_if(els);
    if block_tail(then).is_none() || block_tail(els).is_none() {
        return;
    }
    use crate::source::ast::{AggArmBody, AggMatchArm, MatchPattern};
    let take_block = |block: &mut Block| Block {
        span: block.span,
        stmts: std::mem::take(&mut block.stmts),
    };
    let arms = [(true, take_block(then)), (false, take_block(els))]
        .into_iter()
        .map(|(value, body)| AggMatchArm {
            pat: MatchPattern::BoolLit(value),
            span: body.span,
            body: AggArmBody::Block(body),
            guard: None,
        })
        .collect();
    *last = Stmt::ExprStmt {
        value: Expr {
            kind: ExprKind::IsExpr {
                scrutinee: Box::new(cond.clone()),
                arms,
            },
            span: *span,
        },
        span: *span,
    };
}

/// PLAN-1083 (auto face): parse→resolve normalizations for the ordinary
/// language face — both are pure AST rewrites, never a second parser:
///
/// - a trailing `is` statement of the SCRIPT main becomes the legal script
///   tail `ExprStmt(IsExpr)` (the arm values ARE the script's value);
/// - a trailing `is` statement of a declared VALUE-returning fn becomes
///   `Return(IsExpr)` (the is expression returns; a void fn keeps the
///   statement form);
/// - a `!T` fn whose `Err(..)` payloads all name ONE declared enum E is
///   rewritten to the explicit `Result<T, E>` spelling — the enum rides
///   the Err arm through the ordinary variant machinery (Str errors keep
///   the `!T` sugar untouched).
pub(crate) fn normalize_auto_face(program: &mut Program) {
    let enums: Vec<String> = program
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Enum(e) => Some(e.name.name.clone()),
            _ => None,
        })
        .collect();
    for item in &mut program.items {
        let Item::Fn(f) = item else { continue };
        if f.proto {
            continue;
        }
        if f.script {
            normalize_script_if(&mut f.body);
        }
        if let Some(last) = f.body.stmts.last_mut() {
            if let Stmt::AggIsMatch {
                scrutinee, arms, span
            } = last
            {
                // PLAN-1083: return-armed `is` (every arm body is a
                // return) keeps the STATEMENT form — the arms own the
                // control flow (a value rewrite would double-return).
                let return_armed = !arms.is_empty()
                    && arms.iter().all(|a| match &a.body {
                        crate::source::ast::AggArmBody::Block(b) => {
                            matches!(b.stmts.as_slice(), [Stmt::Return { .. }])
                        }
                        _ => false,
                    });
                if !return_armed {
                    // A complete conditional in a value arm must yield its
                    // selected tail, just like a script conditional. Otherwise
                    // the arm silently receives the result type's filler.
                    let mut value_arms = arms.clone();
                    for arm in &mut value_arms {
                        if let super::ast::AggArmBody::Block(body) = &mut arm.body {
                            normalize_script_if(body);
                        }
                    }
                    let is_expr = Expr {
                        span: *span,
                        kind: ExprKind::IsExpr {
                            scrutinee: Box::new(scrutinee.clone()),
                            arms: value_arms,
                        },
                    };
                    let span = *span;
                    if f.script {
                        *last = Stmt::ExprStmt {
                            value: is_expr,
                            span,
                        };
                    } else if !matches!(
                        f.ret.kind,
                        TypeRef::Inferred | TypeRef::Builtin(TypeWord::Void)
                    ) {
                        *last = Stmt::Return {
                            value: is_expr,
                            span,
                        };
                    }
                }
            }
        }
        if let TypeRef::ResultBang(inner) = f.ret.kind.clone() {
            let mut names: Vec<String> = Vec::new();
            let mut foreign = false;
            collect_err_payload_enums(&f.body, &enums, &mut names, &mut foreign);
            let distinct: Vec<&String> = {
                let mut seen: Vec<String> = Vec::new();
                names.iter().filter(|n| {
                    if seen.contains(n) {
                        false
                    } else {
                        seen.push((*n).clone());
                        true
                    }
                }).collect()
            };
            if !foreign && distinct.len() == 1 {
                let e = distinct[0].clone();
                let span = f.ret.span;
                f.ret.kind = TypeRef::Generic {
                    name: crate::source::ast::Ident {
                        name: "Result".to_string(),
                        span,
                    },
                    args: vec![
                        TypeAnn {
                            kind: inner.kind,
                            span: inner.span,
                        },
                        TypeAnn {
                            kind: TypeRef::Record(crate::source::ast::Ident {
                                name: e,
                                span,
                            }),
                            span,
                        },
                    ],
                };
                // The `!T` sugar auto-wraps a bare tail in `Ok(..)` with the
                // fn-result expectation; the explicit `Result<T, E>` spelling
                // does not — normalize the tail to `return Ok(v)` so the
                // constructor interns against the fn's own Result identity.
                if let Some(last) = f.body.stmts.last_mut() {
                    let tail = match last {
                        Stmt::ExprStmt { value, .. } => Some(value.clone()),
                        _ => None,
                    };
                    if let Some(v) = tail {
                        let wrapped = match &v.kind {
                            ExprKind::Call { callee, args }
                                if callee.name == "Ok" && args.len() == 1 =>
                            {
                                v
                            }
                            _ => Expr {
                                span: v.span,
                                kind: ExprKind::Call {
                                    callee: crate::source::ast::Ident {
                                        name: "Ok".to_string(),
                                        span: v.span,
                                    },
                                    args: vec![Arg::Pos(v)],
                                },
                            },
                        };
                        let span = wrapped.span;
                        *last = Stmt::Return {
                            value: wrapped,
                            span,
                        };
                    }
                }
            }
        }
    }
}

/// Walk a body collecting the enum names used as `Err(E.A..)` payload
/// expressions; any non-enum `Err(..)` payload marks the fn `foreign`
/// (Str errors keep the `!T` sugar — no rewrite).
fn collect_err_payload_enums(
    block: &Block,
    enums: &[String],
    names: &mut Vec<String>,
    foreign: &mut bool,
) {
    for stmt in &block.stmts {
        walk_stmt_enums(stmt, enums, names, foreign);
    }
}

fn walk_stmt_enums(
    stmt: &Stmt,
    enums: &[String],
    names: &mut Vec<String>,
    foreign: &mut bool,
) {
    match stmt {
        Stmt::Return { value, .. } => walk_expr_enums(value, enums, names, foreign),
        Stmt::If { then, els, .. } => {
            for s in &then.stmts {
                walk_stmt_enums(s, enums, names, foreign);
            }
            if let Some(e) = els {
                for s in &e.stmts {
                    walk_stmt_enums(s, enums, names, foreign);
                }
            }
        }
        Stmt::While { body, .. } | Stmt::Loop { body, .. } => {
            for s in &body.stmts {
                walk_stmt_enums(s, enums, names, foreign);
            }
        }
        _ => {}
    }
}

fn walk_expr_enums(
    e: &Expr,
    enums: &[String],
    names: &mut Vec<String>,
    foreign: &mut bool,
) {
    match &e.kind {
        ExprKind::Call { callee, args } if callee.name == "Err" => match args.first() {
            Some(Arg::Pos(inner) | Arg::MovePos(inner)) => {
                // `Err(E.A)` (bare) or `Err(E.A(args))` (constructed) — both
                // name the enum through the qualified receiver.
                let qual = match &inner.kind {
                    ExprKind::Field { base, .. } => match &base.kind {
                        ExprKind::Var(id) => Some(&id.name),
                        _ => None,
                    },
                    ExprKind::MethodCall { recv, .. } => match &recv.kind {
                        ExprKind::Var(id) => Some(&id.name),
                        _ => None,
                    },
                    _ => None,
                };
                match qual {
                    Some(n) if enums.contains(n) => {
                        names.push(n.clone());
                        return;
                    }
                    _ => *foreign = true,
                }
            }
            _ => *foreign = true,
        },
        ExprKind::Call { args, .. } | ExprKind::MethodCall { args, .. } => {
            for a in args {
                if let Arg::Pos(x) | Arg::MovePos(x) = a {
                    walk_expr_enums(x, enums, names, foreign);
                }
            }
        }
        _ => {}
    }
}
