//! PLAN-904 (AX-C) collections lowering: HIR (collections domain) → the
//! typed Rust IR of [`crate::lower`], driven ENTIRELY by the verifier's
//! collections body facts (own/consume/exit responsibility — plan §5.3/§5.4).
//!
//! The lowering never re-derives ownership: every free — normal exits,
//! assignment replacement, and the error path of every fallible node —
//! comes from [`ace_core::collections_facts::CollectionsBodyFacts`], and
//! the Rust compiler cross-checks the schedule (a wrong schedule is a
//! generated-code compile error, not a silent leak). Representation
//! follows the T-02 freeze: `A2xList<E>` backing, nominal `A2xv<Name>`
//! enums, explicit frees only (no Drop, no implicit Clone), checked
//! views through `a2x_coll_list_borrow_elem`, cooperative polling at
//! loop back-edges and call frames, ctor/call/clone/list-node/Str-byte
//! billing inside the runtime helpers.

use ace_a2x_core::{A2xReject, FnFacts, SemanticView, Ty};
use ace_core::collections_facts::{CollectionsBodyFacts, FreeRef, OwnedKind};
use ace_core::hir;

use crate::lower::{
    rust_fn_name, rust_record_name, rust_variant_name, sanitize, AgeHostCall, CmpOp, RExpr,
    RStatic, RStmt, RustFn, RustParam, RustProgram, RustVariant,
};

/// Rust type text of a view type (collections surface).
pub fn rust_ty_str(view: &SemanticView<'_>, ty: Ty) -> String {
    match ty {
        Ty::I32 => "i32".into(),
        // PLAN-961: numeric names are their Rust spellings.
        Ty::I8 => "i8".into(),
        Ty::U8 => "u8".into(),
        Ty::U32 => "u32".into(),
        Ty::I64 => "i64".into(),
        Ty::U64 => "u64".into(),
        Ty::F32 => "f32".into(),
        Ty::F64 => "f64".into(),
        Ty::Bool => "bool".into(),
        Ty::Char => "char".into(),
        Ty::Str => "&str".into(),
        Ty::StrOwned => "A2xStr".into(),
        Ty::Record(id) => view
            .record(id)
            .map(|r| rust_record_name(&r.name))
            .unwrap_or_else(|| "Rec".into()),
        Ty::Variant(id) => view
            .variant(id)
            .map(|v| rust_variant_name(&v.name))
            .unwrap_or_else(|| "A2xv".into()),
        Ty::List(id) => view
            .list_elem(id)
            .ok()
            .map(|e| format!("A2xList<{}>", rust_ty_str(view, e)))
            .unwrap_or_else(|| "A2xList".into()),
        Ty::Array(id) => match (view.array_elem(id), view.array_len(id)) {
            (Ok(e), Ok(len)) => format!("A2xArray<{}, {}>", rust_ty_str(view, e), len),
            _ => "A2xArray<i32, 0>".into(),
        },
        Ty::Unit => "()".into(),
        // PLAN-972 (T-03): closure values render as argument-position
        // `impl Fn(P...) -> R` (params take them by value). The signature
        // is interned in the type table — the infallible lookup mirrors
        // the Record/Variant precedent.
        Ty::Closure(idx) => match view.closure_sig(idx) {
            Some(sig) => {
                let ps: Vec<String> = sig
                    .params
                    .iter()
                    .map(|t| {
                        let ty = view.resolve_use_ty(*t).ok()?;
                        Some(rust_ty_str(view, ty))
                    })
                    .collect::<Option<Vec<_>>>()
                    .unwrap_or_default();
                let r = view
                    .resolve_use_ty(sig.result)
                    .map(|ty| rust_ty_str(view, ty))
                    .unwrap_or_else(|_| "()".into());
                // the closure body fn is fallible (A2xResult) — the literal
                // forwards it and the call site unwraps with `?`.
                // PLAN-1168 T-02 (D-1145-03): `FnMut` so a SHARED (var-cell)
                // capture can write through; an Fn closure still satisfies
                // the bound at every call site.
                format!("impl FnMut({}) -> A2xResult<{}>", ps.join(", "), r)
            }
            None => "impl FnMut".into(),
        },
        // PLAN-1115 (T-03): the whole dynamic family (nil/dyn/object) is
        // the checked dynamic value — one runtime type.
        Ty::Nil | Ty::Dyn | Ty::Object(_) => "A2xDyn".into(),
        Ty::ExternHandle(id) => view
            .extern_handle(id)
            .map(crate::foreign_bridge::handle_type_name)
            .unwrap_or_else(|| format!("A2xHandle_{id}")),
    }
}

/// Lower a whole collections module and select its entry by source name.
pub fn lower_collections_program(
    view: &SemanticView<'_>,
    entry_name: &str,
) -> Result<RustProgram, A2xReject> {
    let entry = view.entry(entry_name)?;
    let mut p = lower_coll_functions(view)?;
    p.entry = rust_fn_name(entry.source_name);
    Ok(p)
}

/// Event modules link the standard-library runtime, whose owned collections
/// release through Rust drop glue on an uncaught error return.
pub(crate) fn lower_event_collections_program(
    view: &SemanticView<'_>,
    entry_name: &str,
) -> Result<RustProgram, A2xReject> {
    let entry = view.entry(entry_name)?;
    let mut program = lower_coll_functions_channel(view, false, true)?;
    program.entry = rust_fn_name(entry.source_name);
    Ok(program)
}

/// PLAN-1115 (T-02): lower a whole ORDINARY-language module (profile
/// `auto.source.language.av/v1`, aggregates/closures superset) and select
/// its entry. The ordinary face rides the collections-family lowerer —
/// the unified surface (numerics + text + records + lists/variants +
/// capture-free closures) — under the LANGUAGE channel identity.
pub fn lower_language_program(
    view: &SemanticView<'_>,
    entry_name: &str,
) -> Result<RustProgram, A2xReject> {
    // PLAN-1115 (T-03): the language lane — the collections-family surface
    // WITH the cross-frame error slot machinery enabled.
    // PLAN-1168 T-02: the language entry accepts `void` too (unit mains are
    // observed through their prints; the wrapper prints no value line).
    let entry = view.entry_language(entry_name)?;
    let mut p = lower_coll_functions_channel(view, true, false)?;
    p.entry = rust_fn_name(entry.source_name);
    Ok(p)
}

/// Lower every function of a collections view WITHOUT entry selection
/// (the store's per-fragment produce path needs the function table only).
pub fn lower_coll_functions(view: &SemanticView<'_>) -> Result<RustProgram, A2xReject> {
    lower_coll_functions_channel(view, false, false)
}

fn lower_coll_functions_channel(
    view: &SemanticView<'_>,
    lang_channel: bool,
    drop_on_error_return: bool,
) -> Result<RustProgram, A2xReject> {
    let mut functions = Vec::new();
    let mut clones: Vec<u32> = Vec::new();
    for f in view.functions() {
        let (rf, used) = lower_coll_fn_with_cleanup(view, f, lang_channel, drop_on_error_return)?;
        for c in used {
            if !clones.contains(&c) {
                clones.push(c);
            }
        }
        functions.push(rf);
    }
    let mut marks: Vec<&'static str> = view.trace_symbols().into_iter().collect();
    marks.sort_unstable();
    let records = crate::lower::lower_records(view)?;
    let variants = lower_coll_variants(view);
    // PLAN-973: list element table for the printer's A2xList<E> payloads.
    let mut list_elems = std::collections::BTreeMap::new();
    for v in view.variants() {
        for a in &v.arms {
            collect_list_elems(view, a.payload, &mut list_elems);
        }
    }
    // PLAN-1115 (T-02): record FIELDS with list types join the element
    // table too — the ordinary face carries `type Row { xs List<int> }`
    // shapes (nested containers), not only variant payloads.
    for r in &records {
        for (_, ty) in &r.fields {
            collect_list_elems(view, Some(*ty), &mut list_elems);
        }
    }
    // PLAN-1115 (T-03, from 981): module-level globals -> static decls
    // with zero init; the init chain (dependency order) runs in main
    // before the entry. Scalar compute globals only in this slice —
    // owned/record globals stay the compute lane's named boundary.
    let mut statics = Vec::new();
    for g in view.globals_model()? {
        let (init, storage) = match g.ty {
            Ty::I32 | Ty::I8 | Ty::U8 | Ty::U32 | Ty::I64 | Ty::U64 => ("0".to_string(), None),
            Ty::F32 | Ty::F64 => ("0.0".to_string(), None),
            Ty::Bool => ("false".to_string(), None),
            Ty::Str | Ty::StrOwned => ("A2xStr::empty()".to_string(), Some("A2xStr".to_string())),
            Ty::List(_) => ("A2xList::empty()".to_string(), Some(rust_ty_str(view, g.ty))),
            // PLAN-1103: AGE port globals are nominal records; the checked
            // initializer writes the authored value before any read.
            Ty::Record(id) => match crate::lower::zero_record_init(view, id) {
                Some(text) => (
                    text,
                    Some(crate::lower::rust_record_name(
                        &view.record(id).map(|r| r.name.clone()).unwrap_or_default(),
                    )),
                ),
                None => {
                    return Err(A2xReject::unsupported_expr(format!(
                        "module global `{}` has record type `{}` without a zero initializer",
                        g.name,
                        view.ty_name(g.ty)
                    )));
                }
            },
            other => {
                return Err(A2xReject::unsupported_expr(format!(
                    "module global `{}` has type `{}` — only scalar/str/list globals lower to Rust statics in this slice",
                    g.name,
                    other.as_str()
                )))
            }
        };
        statics.push(RStatic {
            name: crate::lower::global_static_name(&g.symbol),
            ty: g.ty,
            init,
            storage,
        });
    }
    let init_fns = view
        .global_init_fns()
        .into_iter()
        .map(crate::lower::rust_fn_name)
        .collect();
    Ok(RustProgram {
        statics,
        init_fns,
        functions,
        entry: String::new(),
        marks,
        records,
        clones,
        borrowed: false,
        variants,
        coll: true,
        lang_channel,
        list_elems,
        array_lens: collect_array_lens(view),
        handles: view
            .extern_handles()
            .into_iter()
            .map(|(id, name)| (id, crate::foreign_bridge::handle_type_name(&name)))
            .collect(),
    })
}

/// Lower one function of the collections channel (PLAN-1115: also returns
/// the record ids whose deep-clone helpers the body referenced).
pub fn lower_coll_fn(
    view: &SemanticView<'_>,
    f: &FnFacts<'_>,
) -> Result<(RustFn, Vec<u32>), A2xReject> {
    lower_coll_fn_channel(view, f, false)
}

/// PLAN-1115 (T-03): channel-aware form — the language lane enables the
/// cross-frame error slot machinery.
pub fn lower_coll_fn_channel(
    view: &SemanticView<'_>,
    f: &FnFacts<'_>,
    lang_channel: bool,
) -> Result<(RustFn, Vec<u32>), A2xReject> {
    lower_coll_fn_with_cleanup(view, f, lang_channel, false)
}

fn lower_coll_fn_with_cleanup(
    view: &SemanticView<'_>,
    f: &FnFacts<'_>,
    lang_channel: bool,
    drop_on_error_return: bool,
) -> Result<(RustFn, Vec<u32>), A2xReject> {
    let facts = view.body_facts(f).ok_or_else(|| {
        A2xReject::new(
            "a2x.internal",
            format!(
                "collections lowering requires the verifier's body facts for `{}`",
                f.source_name
            ),
        )
    })?;
    // Lowering asks about binding mutability for each local and temporary.
    // Index the verified cleanup schedule once, leaving the cleanup order intact.
    let mut freed_locals: std::collections::HashSet<_> =
        facts.replace_frees.values().copied().collect();
    for free in facts.exit_frees.values().flatten() {
        if let FreeRef::Local(local) = *free {
            freed_locals.insert(local);
        }
    }
    let mut freed_temps = std::collections::HashSet::new();
    let mut error_deep_types = std::collections::HashSet::new();
    for free in facts.err_frees.values().flatten() {
        match *free {
            FreeRef::Local(local) => {
                freed_locals.insert(local);
            }
            FreeRef::Temp(expr, kind) => {
                freed_temps.insert(expr);
                if drop_on_error_return {
                    if let OwnedKind::Deep(ty) = kind {
                        error_deep_types.insert(ty.0);
                    }
                }
            }
        }
    }
    let mut w = CollLower {
        shared_list_params: std::collections::HashSet::new(),
        view,
        f,
        facts,
        freed_locals,
        freed_temps,
        locals: Vec::new(),
        loop_stack: Vec::new(),
        clones: Vec::new(),
        borrow_list_locals: std::collections::HashSet::new(),
        borrowed_place_temps: std::collections::HashSet::new(),
        moved_locals: std::collections::HashSet::new(),
        multi_read_locals: local_read_counts(f.body, 2),
        multi_project_roots: multi_project_roots(f.body),
        state_temp_sources: std::collections::HashMap::new(),
        pending_project: None,
        pending_writebacks: Vec::new(),
        protected: None,
        lang_channel,
        drop_on_error_return,
        shared_captures: std::collections::HashSet::new(),
        copy_seq: 0,
        branch_locals: Vec::new(),
    };
    // PLAN-1363 V-05: a shared cell can have several live closure owners at
    // once (a writer and a reader, two writers, or a closure factory's
    // returned handles). Every Shared capture in this body therefore names a
    // local represented by `Rc<RefCell<T>>`, including the outer binding that
    // encloses this closure body. The old `&mut T` representation borrowed
    // the caller's slot exclusively and rustc rejected the second closure.
    for e in &f.body.exprs {
        if let hir::ExprKind::CreateClosure { captures, .. } = &e.kind {
            for c in captures {
                if c.mode == hir::CaptureMode::Shared {
                    w.shared_captures.insert(c.local.0);
                }
            }
        }
    }
    // param names follow the HIR local table (l<LocalId>_<name>) so body
    // references and the signature agree on one naming
    let mut named_params = Vec::new();
    let mut param_locals: Vec<(u32, &hir::LocalDef)> = f
        .body
        .locals
        .iter()
        .enumerate()
        .filter(|(_, l)| matches!(l.role, hir::LocalRole::Param))
        .map(|(i, l)| (i as u32, l))
        .collect();
    param_locals.sort_by_key(|(_, l)| l.index.unwrap_or(u32::MAX));
    // PLAN-1115 (T-02): Capture-role locals become the body fn's LEADING
    // params — the CreateClosure literal binds them from the enclosing
    // scope (Move transfers by value; Borrow copies/views the immutable
    // source). Names follow the HIR local table so body references and
    // the signature agree, exactly like declared params.
    let mut capture_locals: Vec<(u32, &hir::LocalDef)> = f
        .body
        .locals
        .iter()
        .enumerate()
        .filter(|(_, l)| matches!(l.role, hir::LocalRole::Capture))
        .map(|(i, l)| (i as u32, l))
        .collect();
    capture_locals.sort_by_key(|(_, l)| l.index.unwrap_or(u32::MAX));
    // PLAN-1168 T-02 (D-1145-03): the closure's capture MODES come from the
    // CreateClosure site(s) whose callee is this def (the checked HIR keeps
    // the body's Capture locals but not their mode). A mode-less body (no
    // site in this view) keeps the previous named-reject behavior.
    let capture_modes = capture_modes_for(view, f.def_index, capture_locals.len());
    for (i, (idx, l)) in capture_locals.iter().enumerate() {
        let ty = view.resolve_use_ty(l.ty)?;
        let shared = matches!(
            capture_modes.as_ref().and_then(|m| m.get(i)).copied(),
            Some(hir::CaptureMode::Shared)
        );
        if shared {
            // The write-through cell is a scalar Copy domain: the cell
            // contract never shares an owned aggregate or promotes a borrow.
            if !matches!(
                ty,
                Ty::I32
                    | Ty::I8
                    | Ty::U8
                    | Ty::U32
                    | Ty::I64
                    | Ty::U64
                    | Ty::F32
                    | Ty::F64
                    | Ty::Bool
                    | Ty::Char
            ) {
                return Err(A2xReject::unsupported_op(format!(
                    "shared (var-cell write-through) capture of `{}` is outside the scalar cell domain",
                    ty.as_str()
                )));
            }
            w.shared_captures.insert(*idx);
            named_params.push(RustParam {
                name: local_name(&l.name, *idx),
                ty,
                mode: hir::ParamMode::View,
                ty_text: Some(format!(
                    "std::rc::Rc<std::cell::RefCell<{}>>",
                    rust_ty_str(view, ty)
                )),
            });
            continue;
        }
        named_params.push(RustParam {
            // PLAN-1168 T-03: a writable Move capture (K06 private env) is
            // assigned inside the body — the binding must be `mut`.
            name: if l.mutable {
                format!("mut {}", local_name(&l.name, *idx))
            } else {
                local_name(&l.name, *idx)
            },
            ty,
            mode: hir::ParamMode::View,
            ty_text: Some(rust_ty_str(view, ty)),
        });
    }
    for (p, (idx, l)) in f.params.iter().zip(param_locals.iter()) {
        if p.mode == hir::ParamMode::View && matches!(p.ty, Ty::List(_) | Ty::Array(_)) {
            w.shared_list_params.insert(local_name(&l.name, *idx));
        }
        named_params.push(RustParam {
            name: local_name(&l.name, *idx),
            ty: p.ty,
            mode: p.mode,
            // PLAN-946: bake the element-typed list text with the live view
            // (the printer's fragment ctx carries no element table).
            ty_text: Some(rust_ty_str(view, p.ty)),
        });
    }
    w.locals = f.body.locals.clone();
    if w.drop_on_error_return {
        let known_deep_type = |id| {
            view.record(id).is_some()
                || view.variant(id).is_some()
                || view.is_dyn_or_object(id)
                || view.extern_handle(id).is_some()
        };
        // Bound the renderer's work by distinct cleanup types. Unknown
        // helper names still go through the module verifier's rejection.
        w.drop_on_error_return = error_deep_types.into_iter().all(known_deep_type)
            && w.freed_locals.iter().all(|local| {
                match w
                    .local_ty(hir::LocalId(*local))
                    .ok()
                    .and_then(|ty| w.owned_kind_of_ty(ty))
                {
                    Some(OwnedKind::Deep(ty)) => known_deep_type(ty.0),
                    _ => true,
                }
            });
    }
    let mut body: Vec<RStmt> = Vec::new();
    // callee-frame work charge (billing table: 4 WU per call frame); its
    // failure path frees nothing (the frame is empty at entry)
    body.push(RStmt::EvalExpr {
        expr: RExpr::Wrap {
            inner: Box::new(RExpr::CollCall {
                func: "a2x_coll_charge_call".into(),
                turbo: None,
                args: Vec::new(),
            }),
            frees: Vec::new(),
        },
    });
    body.extend(w.block(f.body.entry)?);
    // PLAN-972 (T-03): List/closure results need the view-resolved text
    // (the PrintCtx has no element table); other results keep the
    // historical rendering.
    let result_text = match f.result {
        Ty::List(_) | Ty::Array(_) | Ty::Closure(_) | Ty::ExternHandle(_) => {
            Some(rust_ty_str(view, f.result))
        }
        _ => None,
    };
    Ok((
        RustFn {
            name: rust_fn_name(f.source_name),
            params: named_params,
            result: f.result,
            origin: f.origin,
            body,
            result_text,
        },
        std::mem::take(&mut w.clones),
    ))
}

/// PLAN-1115 (T-03): pack a typed value into the dynamic representation
/// by its own static type (identity for the dynamic family).
fn pack_to_dyn(view: &SemanticView<'_>, v: RExpr, ty: Ty) -> Result<RExpr, A2xReject> {
    Ok(match ty {
        Ty::Dyn | Ty::Nil | Ty::Object(_) => v,
        Ty::I32 => RExpr::PlainCall {
            func: "a2x_dyn_int".into(),
            args: vec![v],
        },
        Ty::Bool => RExpr::PlainCall {
            func: "a2x_dyn_bool".into(),
            args: vec![v],
        },
        Ty::Char => RExpr::PlainCall {
            func: "a2x_dyn_char".into(),
            args: vec![v],
        },
        Ty::F32 => RExpr::Call {
            func: "a2x_dyn_pack_f32".into(),
            args: vec![v],
        },
        Ty::F64 => RExpr::Call {
            func: "a2x_dyn_pack_f64".into(),
            args: vec![v],
        },
        Ty::I64 => RExpr::Call {
            func: "a2x_dyn_pack_i64".into(),
            args: vec![v],
        },
        Ty::U64 => RExpr::Call {
            func: "a2x_dyn_pack_u64".into(),
            args: vec![v],
        },
        Ty::U32 => RExpr::Call {
            func: "a2x_dyn_pack_u32".into(),
            args: vec![v],
        },
        // owned text packs as a COPY (read semantics — the operand local
        // stays live; AV value reads never alias the source buffer); a
        // borrowed LITERAL packs through the view (it is not an A2xStr
        // binding).
        Ty::StrOwned if matches!(v, RExpr::StrLit(_)) => RExpr::Call {
            func: "a2x_dyn_str_view".into(),
            args: vec![v],
        },
        Ty::StrOwned => RExpr::Call {
            func: "a2x_dyn_str_share".into(),
            args: vec![RExpr::Ref { inner: Box::new(v) }],
        },
        Ty::Str => RExpr::Call {
            func: "a2x_dyn_str_view".into(),
            args: vec![v],
        },
        // a list packs through the element-typed helper (the dyn-element
        // helper is only for lists that already hold A2xDyn).
        Ty::List(id) | Ty::Array(id) => {
            let elem = view.list_elem(id).unwrap_or(Ty::Dyn);
            let func = match elem {
                Ty::I32 => "a2x_dyn_pack_list_i32",
                Ty::Bool => "a2x_dyn_pack_list_bool",
                Ty::Char => "a2x_dyn_pack_list_char",
                Ty::Str | Ty::StrOwned => "a2x_dyn_pack_list_str",
                Ty::F32 => "a2x_dyn_pack_list_f32",
                Ty::F64 => "a2x_dyn_pack_list_f64",
                Ty::Dyn | Ty::Nil | Ty::Object(_) => "a2x_dyn_pack_list",
                other => {
                    return Err(A2xReject::unsupported_expr(format!(
                        "cannot pack `List<{}>` into `A2xDyn`",
                        other.as_str()
                    )))
                }
            };
            RExpr::Call {
                func: func.into(),
                args: vec![RExpr::Ref { inner: Box::new(v) }],
            }
        }
        other => {
            return Err(A2xReject::unsupported_expr(format!(
                "cannot pack `{}` into `A2xDyn`",
                other.as_str()
            )))
        }
    })
}

/// Generate recovery helpers from the checked record and list layouts.
pub(crate) fn dyn_record_decoder(
    view: &SemanticView<'_>,
    ty: Ty,
    helpers: &mut std::collections::BTreeMap<u32, String>,
) -> Result<String, A2xReject> {
    let (id, body) = match ty {
        Ty::Record(id) => {
            let name = format!("a2x_dyn_decode_{id}");
            if helpers.contains_key(&id) {
                return Ok(name);
            }
            helpers.insert(id, String::new());
            let record = view.record(id).ok_or_else(|| {
                A2xReject::new(
                    "a2x.internal",
                    "record is absent from the checked type table",
                )
            })?;
            let mut fields = String::new();
            for field in &record.fields {
                let decode = dyn_record_decoder(view, field.ty, helpers)?;
                let rust_name = crate::lower::sanitize(&field.name);
                fields.push_str(&format!(
                    "        f_{rust_name}: {decode}(&a2x_dyn_get(value, &a2x_dyn_str_view({:?})?)?, depth + 1)?,\n",
                    field.name
                ));
            }
            (
                id,
                format!(
                    "    a2x_dyn_as_object(value)?;\n    Ok({} {{\n{fields}    }})\n",
                    rust_ty_str(view, ty)
                ),
            )
        }
        Ty::List(id) | Ty::Array(id) => {
            let name = format!("a2x_dyn_decode_{id}");
            if helpers.contains_key(&id) {
                return Ok(name);
            }
            helpers.insert(id, String::new());
            let decode = dyn_record_decoder(view, view.list_elem(id)?, helpers)?;
            (
                id,
                format!("    a2x_dyn_unpack_list_with(value, |item| {decode}(item, depth + 1))\n"),
            )
        }
        other => {
            let func = match other {
                Ty::I32 => "a2x_dyn_as_int",
                Ty::I64 => "a2x_dyn_as_i64",
                Ty::U64 => "a2x_dyn_as_u64",
                Ty::Bool => "a2x_dyn_as_bool",
                Ty::F32 => "a2x_dyn_as_f32",
                Ty::F64 => "a2x_dyn_as_f64",
                Ty::StrOwned => "a2x_dyn_as_str",
                Ty::Object(_) => "a2x_dyn_take_object",
                Ty::Dyn => "a2x_dyn_share",
                _ => {
                    return Err(A2xReject::unsupported_op(format!(
                        "cannot recover a dynamic record field of type `{}`",
                        view.ty_name(other)
                    )))
                }
            };
            return Ok(format!("(|v, _depth| {func}(v))"));
        }
    };
    let name = format!("a2x_dyn_decode_{id}");
    let rust_ty = rust_ty_str(view, ty);
    helpers.insert(id, format!(
        "fn {name}(value: &A2xDyn, depth: u32) -> A2xResult<{rust_ty}> {{\n    if depth > A2X_MAX_DYN_DEPTH {{ return Err(AutoTrap::Budget); }}\n{body}}}\n"
    ));
    Ok(name)
}

fn dyn_scalar_recovery(ty: Ty) -> Option<&'static str> {
    match ty {
        Ty::I32 => Some("a2x_dyn_as_int"),
        Ty::Bool => Some("a2x_dyn_as_bool"),
        Ty::Char => Some("a2x_dyn_as_char"),
        Ty::Str | Ty::StrOwned => Some("a2x_dyn_as_str"),
        Ty::F32 => Some("a2x_dyn_as_f32"),
        Ty::F64 => Some("a2x_dyn_as_f64"),
        Ty::I64 => Some("a2x_dyn_as_i64"),
        Ty::U64 => Some("a2x_dyn_as_u64"),
        _ => None,
    }
}

/// A static object-key literal's runtime rendering.
fn key_lit(k: &ace_core::hir::ObjectKey) -> RExpr {
    use ace_core::hir::ObjectKey;
    match k {
        ObjectKey::Text(t) => RExpr::PlainCall {
            func: "a2x_key_text".into(),
            args: vec![RExpr::StrLit(t.clone())],
        },
        ObjectKey::Int(i) => RExpr::PlainCall {
            func: "a2x_key_int".into(),
            args: vec![RExpr::I32Lit(*i)],
        },
        ObjectKey::Bool(b) => RExpr::PlainCall {
            func: "a2x_key_bool".into(),
            args: vec![RExpr::BoolLit(*b)],
        },
    }
}

/// The i-th param type of a view fn (an arg-classification helper).
fn param_ty_cache(w: &CollLower<'_, '_>, target: usize, i: usize) -> Option<Ty> {
    w.view
        .fn_by_def(target)
        .and_then(|t| t.params.get(i).map(|p| p.ty))
}

fn local_name(name: &str, id: u32) -> String {
    format!("l{}_{}", id, sanitize(name))
}

/// PLAN-1168 T-02 (D-1145-03): the capture modes of the closure body
/// `def_index`, as declared by the CreateClosure site(s) that produce it
/// in this view. The checked HIR keeps the body's Capture-role locals but
/// not their mode, so the enclosing literal is the authority. `None` means
/// "no usable site" and the caller keeps the previous behavior.
fn capture_modes_for(
    view: &SemanticView<'_>,
    def_index: usize,
    count: usize,
) -> Option<Vec<hir::CaptureMode>> {
    if count == 0 {
        return None;
    }
    for f in view.functions() {
        for e in &f.body.exprs {
            if let hir::ExprKind::CreateClosure { callee, captures } = &e.kind {
                if callee.0 as usize == def_index && captures.len() == count {
                    return Some(captures.iter().map(|c| c.mode).collect());
                }
            }
        }
    }
    None
}

struct CollLower<'a, 'v> {
    /// PLAN-946: names of View-mode List params (rendered `&'a mut
    /// A2xList<E>`); their in-body place refs pass the name bare — Rust
    /// reborrows/coerces at the argument position.
    shared_list_params: std::collections::HashSet<String>,
    view: &'v SemanticView<'a>,
    f: &'v FnFacts<'a>,
    facts: &'v CollectionsBodyFacts,
    freed_locals: std::collections::HashSet<u32>,
    freed_temps: std::collections::HashSet<u32>,
    locals: Vec<hir::LocalDef>,
    /// PLAN-1036 (AUDIT-1024 F35): the enclosing loops' (id, body block) —
    /// a `continue` must pay the same back-edge poll as the fall-through.
    loop_stack: Vec<(hir::LoopId, hir::BlockId)>,
    /// PLAN-1115 (T-02): record ids whose `a2x_rt_clone_*` deep-clone
    /// helpers this body referenced (threaded to the program's clone set).
    clones: Vec<u32>,
    /// PLAN-1115 (T-02): locals bound to an ALIAS of a container (List)
    /// field — rendered as `&mut A2xList<E>` bindings (the ordinary face
    /// shares container handles; writes flow through). They never free
    /// (the owning record does) and list operands pass them bare.
    borrow_list_locals: std::collections::HashSet<u32>,
    /// Expression IDs (`e<id>`) of module-global list accessors lowered
    /// in place (`GlobalPlace` / `GlobalRead`) without binding an owned `e<id>`
    /// temp; skip them when rendering `FreeRef::Temp` schedules.
    borrowed_place_temps: std::collections::HashSet<u32>,
    /// PLAN-1115 (T-02): locals whose owned value already MOVED into a
    /// record construction (or another consumer) — later error-path and
    /// exit frees of these names are stale (the consumer owns them now).
    moved_locals: std::collections::HashSet<u32>,
    /// PLAN-1145 T-02: locals READ more than once in this body. A by-value
    /// (MoveOwn) argument whose source local is read again later must not
    /// be moved out — AV keeps the caller's binding live (records/lists are
    /// handles, not consumption sites). The call clones instead.
    multi_read_locals: std::collections::HashSet<u32>,
    /// PLAN-1145 T-02: variant scrutinee locals projected MORE THAN ONCE
    /// (an `is` chain's guard arm falls through to the next arm). The
    /// projection helper TAKES the variant by value, so a second
    /// projection borrows an already-moved scrutinee (rustc E0382);
    /// these roots are deep-cloned before the take instead.
    multi_project_roots: std::collections::HashSet<u32>,
    /// PLAN-1116 (T-02): generator STATE-field unwrap temps (`__gen_v*`
    /// materializations of a `&mut __ace_iter_*` field) →
    /// (state local, field, option variant). AV aliases every field read
    /// through the handle; A2R clones per read, so a mutation through
    /// such a temp must be written back to its field (the frontend
    /// re-reads the field per use and never rewraps).
    state_temp_sources: std::collections::HashMap<String, (String, String, String)>,
    /// PLAN-1116 (T-02): the VariantProject just lowered out of a
    /// generator state field — (state local, field, option variant). The
    /// enclosing `tmp_val = project(...)` Assign registers the write-back
    /// mapping under its target name.
    pending_project: Option<(String, String, String)>,
    /// PLAN-1116 (T-02): state temps mutated by the CURRENT statement's
    /// `&mut` receivers — written back to their fields right after it.
    pending_writebacks: Vec<String>,
    /// PLAN-1115 (T-03): the nearest enclosing PROTECTED region's
    /// (kind-local, message-local) names — fallible expressions inside
    /// intercept LangError and break out to the catch arm.
    protected: Option<(String, String, String)>,
    /// PLAN-1115 (T-03): the LANGUAGE channel flag — the cross-frame
    /// message slot (`a2x_lang_fail`/`a2x_lang_take_err`) exists only in
    /// the language runtime; the collections channel keeps its frozen
    /// `a2x_coll_fail` shape.
    lang_channel: bool,
    drop_on_error_return: bool,
    /// PLAN-1168 T-02 / PLAN-1363 V-05: locals represented by a shared
    /// `Rc<RefCell<T>>` cell because a closure captures them in Shared
    /// (var-cell write-through) mode. This includes both the outer binding
    /// in the current function and its capture-role bindings in a closure
    /// body. Reads borrow the cell, writes borrow it mutably, and each
    /// closure receives an `Rc::clone` so several live closures observe the
    /// same state (AV alias semantics) without exclusive `&mut` borrows.
    shared_captures: std::collections::HashSet<u32>,
    copy_seq: u32,
    branch_locals: Vec<std::collections::HashSet<u32>>,
}

impl<'a, 'v> CollLower<'a, 'v> {
    fn local_name_of(&self, id: hir::LocalId) -> String {
        match self.locals.get(id.0 as usize) {
            Some(l) => local_name(&l.name, id.0),
            None => format!("l{}", id.0),
        }
    }

    fn local_ty(&self, id: hir::LocalId) -> Result<Ty, A2xReject> {
        let l = self
            .locals
            .get(id.0 as usize)
            .ok_or_else(|| A2xReject::new("a2x.internal", "local index out of range"))?;
        self.view.resolve_use_ty(l.ty)
    }

    /// PLAN-1168 T-03: the local behind a borrowed list ALIAS read (a
    /// View `&mut A2xList` param or an alias binding), when `e` is exactly
    /// a whole-local read of it. Used where an OWNED value slot would
    /// otherwise receive the borrow.
    fn alias_list_local(&self, e: hir::ExprId) -> Option<hir::LocalId> {
        let mut cur = e;
        loop {
            match &self.f.body.exprs[cur.0 as usize].kind {
                hir::ExprKind::Move { inner } => cur = *inner,
                hir::ExprKind::BorrowView { base } => cur = *base,
                _ => break,
            }
        }
        let hir::ExprKind::ReadLocal { local } = &self.f.body.exprs[cur.0 as usize].kind else {
            return None;
        };
        let name = self.local_name_of(*local);
        (self.shared_list_params.contains(&name) || self.borrow_list_locals.contains(&local.0))
            .then_some(*local)
    }

    fn alias_list_local_id(&self, local: u32) -> bool {
        let name = self.local_name_of(hir::LocalId(local));
        self.shared_list_params.contains(&name) || self.borrow_list_locals.contains(&local)
    }

    fn is_borrowed_record_param(&self, local: u32) -> bool {
        let Some(d) = self.f.body.locals.get(local as usize) else {
            return false;
        };
        matches!(d.role, hir::LocalRole::Param | hir::LocalRole::Capture)
            && !matches!(d.param_mode, hir::ParamMode::MoveOwn)
            && matches!(self.view.resolve_use_ty(d.ty), Ok(Ty::Record(_)))
    }

    fn is_borrowed_str_param(&self, local: u32) -> bool {
        let Some(d) = self.f.body.locals.get(local as usize) else {
            return false;
        };
        matches!(d.role, hir::LocalRole::Param | hir::LocalRole::Capture)
            && !matches!(d.param_mode, hir::ParamMode::MoveOwn)
            && matches!(self.view.resolve_use_ty(d.ty), Ok(Ty::StrOwned | Ty::Str))
    }

    fn is_borrowed_record_expr(&self, e: hir::ExprId) -> bool {
        match &self.f.body.exprs[e.0 as usize].kind {
            hir::ExprKind::BorrowView { .. } | hir::ExprKind::ListGet { .. } => true,
            hir::ExprKind::ReadLocal { local } => self.is_borrowed_record_param(local.0),
            _ => false,
        }
    }

    fn local_from_outer_branch(&self, local: u32) -> bool {
        self.branch_locals
            .last()
            .is_some_and(|s| !s.contains(&local))
    }

    fn ty_contains_extern_handle(&self, ty: Ty) -> bool {
        fn inner(view: &SemanticView<'_>, ty: Ty, seen: &mut std::collections::BTreeSet<u32>) -> bool {
            match ty {
                Ty::ExternHandle(_) => true,
                Ty::Record(id) => {
                    if !seen.insert(id) {
                        return false;
                    }
                    view.record(id).is_some_and(|r| {
                        r.fields.iter().any(|f| inner(view, f.ty, seen))
                    })
                }
                Ty::Variant(id) => {
                    if !seen.insert(id) {
                        return false;
                    }
                    view.variant(id).is_some_and(|v| {
                        v.arms
                            .iter()
                            .any(|a| a.payload.is_some_and(|p| inner(view, p, seen)))
                    })
                }
                _ => false,
            }
        }
        inner(self.view, ty, &mut std::collections::BTreeSet::new())
    }

    fn is_view_handle_param(&self, local: u32) -> bool {
        let Some(l) = self.locals.get(local as usize) else {
            return false;
        };
        if !matches!(l.role, hir::LocalRole::Param) {
            return false;
        }
        let Some(idx) = l.index else {
            return false;
        };
        self.f.params.get(idx as usize).is_some_and(|p| {
            matches!(p.ty, Ty::ExternHandle(_))
                && matches!(p.mode, hir::ParamMode::View | hir::ParamMode::MutBorrow)
        })
    }

    fn should_clone_owned_local(&self, local: u32) -> bool {
        if self
            .local_ty(hir::LocalId(local))
            .is_ok_and(|ty| self.ty_contains_extern_handle(ty))
        {
            return false;
        }
        self.multi_read_locals.contains(&local)
            || self.is_borrowed_record_param(local)
            || self.local_from_outer_branch(local)
    }

    fn ensure_owned_list(
        &mut self,
        expr_id: hir::ExprId,
        ty: Ty,
        val: RExpr,
        out: &mut Vec<RStmt>,
    ) -> Result<RExpr, A2xReject> {
        let (Ty::List(list_id) | Ty::Array(list_id)) = ty else {
            return Ok(val);
        };
        if matches!(&val, RExpr::Local(n) if n.contains("_cp_") || n.contains("_lc_")) {
            return Ok(val);
        }
        if !matches!(&val, RExpr::RefMut { .. }) && self.alias_list_local(expr_id).is_none() {
            return Ok(val);
        }
        let elem = self.view.list_elem(list_id)?;
        let ref_arg = match val {
            RExpr::RefMut { inner } => RExpr::Ref { inner },
            other => other,
        };
        let seq = self.copy_seq;
        self.copy_seq += 1;
        let name = format!("e{}_lc_{}", expr_id.0, seq);
        if self.lang_channel {
            let call = RExpr::PlainCall {
                func: "a2x_coll_list_alias".into(),
                args: vec![ref_arg],
            };
            out.push(RStmt::CollLet {
                name: name.clone(),
                ty_str: rust_ty_str(self.view, ty),
                mutable: true,
                init: call,
            });
            return Ok(RExpr::Local(name));
        }
        let call = RExpr::CollCall {
            func: "a2x_coll_list_clone".into(),
            turbo: Some(rust_ty_str(self.view, elem)),
            args: vec![ref_arg],
        };
        out.push(RStmt::CollLet {
            name: name.clone(),
            ty_str: rust_ty_str(self.view, ty),
            mutable: true,
            init: self.wrap(expr_id, call),
        });
        Ok(RExpr::Local(name))
    }

    fn list_index_i32(
        &mut self,
        index: hir::ExprId,
        out: &mut Vec<RStmt>,
    ) -> Result<RExpr, A2xReject> {
        let i = self.expr(index, out)?;
        let ity = root_ty_of(self, index)?;
        if let Some(from_b) = crate::lower::ty_builtin(ity) {
            if from_b != hir::BuiltinType::I32 {
                let func = if self.lang_channel && from_b == hir::BuiltinType::U64 {
                    "a2x_lang_u64_i32"
                } else {
                    crate::lower::conv_helper(from_b, hir::BuiltinType::I32)?
                };
                return Ok(RExpr::Checked {
                    func,
                    args: vec![i],
                });
            }
        }
        Ok(i)
    }

    fn is_borrowed_dyn_expr(&self, mut id: hir::ExprId) -> bool {
        while let Some(ex) = self.f.body.exprs.get(id.0 as usize) {
            if let hir::ExprKind::DynCast { operand, test_nil: false } = ex.kind {
                let from_dyn = root_ty_of(self, operand)
                    .map(|t| matches!(t, Ty::Dyn | Ty::Nil | Ty::Object(_)))
                    .unwrap_or(false);
                let to_dyn = self
                    .view
                    .resolve_use_ty(ex.ty)
                    .map(|t| matches!(t, Ty::Dyn | Ty::Nil | Ty::Object(_)))
                    .unwrap_or(false);
                if from_dyn && to_dyn {
                    id = operand;
                    continue;
                }
            }
            break;
        }
        matches!(
            self.f.body.exprs.get(id.0 as usize).map(|e| &e.kind),
            Some(hir::ExprKind::ListGet { list, .. })
                if matches!(
                    self.list_elem_of(*list),
                    Ok(Ty::Dyn | Ty::Object(_) | Ty::Nil)
                )
        )
    }

    fn read_local_unwrapping_dyn_cast(&self, mut id: hir::ExprId) -> Option<hir::LocalId> {
        while let Some(ex) = self.f.body.exprs.get(id.0 as usize) {
            match ex.kind {
                hir::ExprKind::Move { inner } => {
                    id = inner;
                    continue;
                }
                hir::ExprKind::DynCast {
                    operand,
                    test_nil: false,
                } => {
                    let from_dyn = root_ty_of(self, operand)
                        .map(|t| matches!(t, Ty::Dyn | Ty::Nil | Ty::Object(_)))
                        .unwrap_or(false);
                    let to_dyn = self
                        .view
                        .resolve_use_ty(ex.ty)
                        .map(|t| matches!(t, Ty::Dyn | Ty::Nil | Ty::Object(_)))
                        .unwrap_or(false);
                    if from_dyn && to_dyn {
                        id = operand;
                        continue;
                    }
                }
                _ => {}
            }
            break;
        }
        match self.f.body.exprs.get(id.0 as usize).map(|e| &e.kind) {
            Some(hir::ExprKind::ReadLocal { local }) => Some(*local),
            _ => None,
        }
    }

    fn ensure_owned_dyn(
        &mut self,
        expr_id: hir::ExprId,
        ty: Ty,
        val: RExpr,
        out: &mut Vec<RStmt>,
    ) -> (RExpr, bool) {
        if !matches!(ty, Ty::Dyn | Ty::Object(_)) || !matches!(&val, RExpr::Local(_)) {
            return (val, false);
        }
        if self.is_borrowed_dyn_expr(expr_id) {
            let seq = self.copy_seq;
            self.copy_seq += 1;
            let name = format!("e{}_dyn_{}", expr_id.0, seq);
            out.push(RStmt::CollLet {
                name: name.clone(),
                ty_str: "A2xDyn".into(),
                mutable: false,
                init: self.wrap(
                    expr_id,
                    RExpr::Call {
                        func: "a2x_dyn_clone".into(),
                        args: vec![val],
                    },
                ),
            });
            return (RExpr::Local(name), true);
        }
        // Share any live local/temp A2xDyn binding into a fresh temp so
        // caller cleanup or earlier struct-ctor moves cannot borrow it.
        let seq = self.copy_seq;
        self.copy_seq += 1;
        let name = format!("e{}_dyn_{}", expr_id.0, seq);
        out.push(RStmt::CollLet {
            name: name.clone(),
            ty_str: "A2xDyn".into(),
            mutable: false,
            init: self.wrap(
                expr_id,
                RExpr::Call {
                    func: "a2x_dyn_share".into(),
                    args: vec![RExpr::Ref {
                        inner: Box::new(val),
                    }],
                },
            ),
        });
        (RExpr::Local(name), true)
    }

    fn pack_expr_to_dyn(
        &mut self,
        expr_id: hir::ExprId,
        v: RExpr,
        ty: Ty,
        out: &mut Vec<RStmt>,
    ) -> Result<RExpr, A2xReject> {
        if matches!(ty, Ty::Dyn | Ty::Object(_)) {
            let (v, _) = self.ensure_owned_dyn(expr_id, ty, v, out);
            return pack_to_dyn(self.view, v, ty);
        }
        if matches!(ty, Ty::StrOwned) && self.text_operand_is_view(expr_id) {
            return pack_to_dyn(self.view, v, Ty::Str);
        }
        if matches!(ty, Ty::List(_) | Ty::Array(_) | Ty::Record(_)) {
            if let Some(local) = self.read_local_unwrapping_dyn_cast(expr_id) {
                self.moved_locals.remove(&local.0);
            }
        }
        let needs_helper = match ty {
            Ty::Record(_) => true,
            Ty::List(id) | Ty::Array(id) => matches!(self.view.list_elem(id)?, Ty::Record(_) | Ty::List(_) | Ty::Array(_)),
            _ => false,
        };
        if !needs_helper {
            return pack_to_dyn(self.view, v, ty);
        }

        let helper = self.emit_dyn_pack_helper(ty, out, &mut Vec::new())?;
        let packed = RExpr::Call {
            func: helper,
            args: vec![RExpr::Ref { inner: Box::new(v) }, RExpr::I32Lit(0)],
        };
        let name = format!("e{}_packed", expr_id.0);
        out.push(RStmt::CollLet {
            name: name.clone(),
            ty_str: "A2xDyn".into(),
            mutable: false,
            init: self.wrap(expr_id, packed),
        });
        Ok(RExpr::Local(name))
    }

    /// Emit only the helpers reachable from this conversion. Recursive checked
    /// record/list shapes reuse their helper and are bounded at runtime.
    fn emit_dyn_pack_helper(
        &self,
        ty: Ty,
        out: &mut Vec<RStmt>,
        seen: &mut Vec<Ty>,
    ) -> Result<String, A2xReject> {
        let name = match ty {
            Ty::Record(id) => format!("a2x_dyn_pack_{}", rust_ty_str(self.view, Ty::Record(id))),
            Ty::List(id) | Ty::Array(id) => format!("a2x_dyn_pack_typed_list_{id}"),
            _ => {
                return Err(A2xReject::new(
                    "a2x.internal",
                    "dynamic pack helper needs a container",
                ))
            }
        };
        if seen.contains(&ty) {
            return Ok(name);
        }
        seen.push(ty);
        let mut body = String::new();
        if let Ty::Record(id) = ty {
            let record = self.view.record(id).ok_or_else(|| {
                A2xReject::new("a2x.internal", "dynamic pack record out of range")
            })?;
            body.push_str(
                "    a2x_coll_poll()?;
    let obj = a2x_obj_new();
",
            );
            for field in &record.fields {
                let place = format!("&value.f_{}", sanitize(&field.name));
                let packed = self.pack_borrowed_dyn(field.ty, &place, out, seen)?;
                body.push_str(&format!(
                    "    a2x_obj_init(&obj, a2x_key_text({:?}), {packed});
",
                    field.name
                ));
            }
            body.push_str(
                "    Ok(A2xDyn::Object(obj))
",
            );
        } else if let Ty::List(id) | Ty::Array(id) = ty {
            let packed = self.pack_borrowed_dyn(self.view.list_elem(id)?, "item", out, seen)?;
            body.push_str(&format!(
                "    a2x_dyn_pack_list_read(value, |item| Ok({packed}))
"
            ));
        }
        let rust_ty = rust_ty_str(self.view, ty);
        self.emit_raw_fn_once(
            out,
            format!(
                "fn {name}(value: &{rust_ty}, depth: u32) -> A2xResult<A2xDyn> {{
    if depth > A2X_MAX_DYN_DEPTH {{ return Err(AutoTrap::Budget); }}
{body}}}
"
            ),
        );
        Ok(name)
    }

    fn pack_borrowed_dyn(
        &self,
        ty: Ty,
        place: &str,
        out: &mut Vec<RStmt>,
        seen: &mut Vec<Ty>,
    ) -> Result<String, A2xReject> {
        let source = match ty {
            Ty::Record(_) | Ty::List(_) | Ty::Array(_) => {
                let helper = self.emit_dyn_pack_helper(ty, out, seen)?;
                format!("{helper}({place}, depth + 1)?")
            }
            Ty::Dyn | Ty::Nil | Ty::Object(_) => format!("a2x_dyn_share({place})?"),
            Ty::StrOwned => format!("a2x_dyn_str_share({place})?"),
            Ty::Str => format!("a2x_dyn_str_view({place})?"),
            _ => crate::print::render_val(&pack_to_dyn(
                self.view,
                RExpr::Local(format!("*({place})")),
                ty,
            )?),
        };
        Ok(source)
    }

    /// PLAN-1168 T-03: whether this text operand renders as a BORROWED view
    /// (`&str`) — a `str`-typed local or a View-mode param/capture read.
    fn text_operand_is_view(&self, e: hir::ExprId) -> bool {
        let hir::ExprKind::ReadLocal { local } = &self.f.body.exprs[e.0 as usize].kind else {
            return false;
        };
        let Some(d) = self.f.body.locals.get(local.0 as usize) else {
            return false;
        };
        let Ok(ty) = self.view.resolve_use_ty(d.ty) else {
            return false;
        };
        match ty {
            Ty::Str => true,
            Ty::StrOwned => {
                matches!(d.role, hir::LocalRole::Param | hir::LocalRole::Capture)
                    && !matches!(d.param_mode, hir::ParamMode::MoveOwn)
            }
            _ => false,
        }
    }

    /// PLAN-1168 T-03: an IMMUTABLE record receiver's field place — a
    /// View-mode record param (`&self`) whose field this expression reads.
    fn field_of_view_record_param(&self, e: hir::ExprId) -> bool {
        let hir::ExprKind::FieldGet { base, .. } = &self.f.body.exprs[e.0 as usize].kind else {
            return false;
        };
        let hir::ExprKind::ReadLocal { local } = &self.f.body.exprs[base.0 as usize].kind else {
            return false;
        };
        let Some(d) = self.f.body.locals.get(local.0 as usize) else {
            return false;
        };
        matches!(d.role, hir::LocalRole::Param)
            && !matches!(
                d.param_mode,
                hir::ParamMode::MutBorrow | hir::ParamMode::MoveOwn
            )
            && matches!(self.view.resolve_use_ty(d.ty), Ok(Ty::Record(_)))
    }

    /// PLAN-1168 T-02 (D-1145-01): the resolver's nested index-place base
    /// temp (`__agg_pl_b_*`) — it holds an ELEMENT PLACE, never a value.
    fn is_index_place_base(&self, id: hir::LocalId) -> bool {
        self.locals
            .get(id.0 as usize)
            .is_some_and(|l| l.name.starts_with("__agg_pl_b_"))
    }

    /// PLAN-1168 T-02: build an EXCLUSIVE place for a nested index chain
    /// (`m[0]`, `m[0][1]`, `r.xs[0]`) — the base is an exclusive borrow and
    /// each index step is the runtime's checked mutable element view. The
    /// result is the element place itself (`&mut E`), so the enclosing
    /// ListSet mutates the real element instead of a discarded copy.
    fn place_mut_chain(
        &mut self,
        e: hir::ExprId,
        out: &mut Vec<RStmt>,
    ) -> Result<RExpr, A2xReject> {
        match &self.f.body.exprs[e.0 as usize].kind {
            hir::ExprKind::BorrowView { base } => self.place_mut_chain(*base, out),
            hir::ExprKind::ListGet { list, index } => {
                let l = self.place_mut_chain(*list, out)?;
                let i = self.list_index_i32(*index, out)?;
                // the element view is a fallible runtime call — carry its
                // `?` at this level so a nested chain composes.
                // The exclusive element view carries no owned temporaries:
                // an empty free schedule keeps a prior statement's temps
                // out of this error path.
                Ok(RExpr::Wrap {
                    inner: Box::new(RExpr::CollCall {
                        func: "a2x_coll_list_borrow_elem_mut".into(),
                        turbo: None,
                        args: vec![l, i],
                    }),
                    frees: Vec::new(),
                })
            }
            hir::ExprKind::Call { callee, .. } => {
                if let Some((sym, false)) = self.view.global_accessor(callee.0 as usize) {
                    self.borrowed_place_temps.insert(e.0);
                    return Ok(RExpr::GlobalPlace {
                        name: crate::lower::global_static_name(&sym),
                    });
                }
                self.place_ref(e, true, out)
            }
            _ => self.place_ref(e, true, out),
        }
    }

    /// Resolve a sequence of field declaration IDs into sanitized Rust field
    /// names (`f_<name>`) along with the final field's type.
    fn resolve_field_names(
        &self,
        mut owner: Ty,
        path: &[hir::FieldId],
    ) -> Result<(Vec<String>, Ty), A2xReject> {
        let mut names = Vec::with_capacity(path.len());
        for fid in path {
            let rec = match owner {
                Ty::Record(rid) => self
                    .view
                    .record(rid)
                    .ok_or_else(|| A2xReject::new("a2x.internal", "record out of range"))?,
                other => {
                    return Err(A2xReject::unsupported_type(format!(
                        "field path through non-record `{}`",
                        other.as_str()
                    )))
                }
            };
            let fld = rec
                .fields
                .get(fid.0 as usize)
                .ok_or_else(|| A2xReject::new("a2x.internal", "field index out of range"))?;
            names.push(format!("f_{}", sanitize(&fld.name)));
            owner = fld.ty;
        }
        Ok((names, owner))
    }

    /// The free-helper call for an owned kind.
    fn free_call(&self, kind: OwnedKind) -> String {
        match kind {
            OwnedKind::Str => "a2x_str_free".into(),
            OwnedKind::List => "a2x_coll_list_free".into(),
            OwnedKind::Deep(tid) => {
                if let Some(r) = self.view.record(tid.0) {
                    format!("a2x_coll_free_{}", rust_record_name(&r.name))
                } else if let Some(v) = self.view.variant(tid.0) {
                    format!("a2x_coll_free_{}", rust_variant_name(&v.name))
                } else if self.view.is_dyn_or_object(tid.0) {
                    "a2x_coll_dyn_free".into()
                } else if let Some(hname) = self.view.extern_handle(tid.0) {
                    crate::foreign_bridge::handle_free_name(hname)
                } else {
                    format!("a2x_coll_free_T{}", tid.0)
                }
            }
        }
    }

    /// PLAN-1036 (AUDIT-1024 F35): the cooperative back-edge statement for
    /// the loop whose body block is `lb` — 1 WU + the cancel check, with the
    /// per-iteration deaths AND the loop survivors on its error path (the
    /// frees are idempotent, so the overlap with the fall-through schedule
    /// stays safe). Emitted once per real back edge: at the body's
    /// fall-through and at every `continue` into this loop.
    fn back_edge_poll(&self, lb: hir::BlockId) -> RStmt {
        let mut poll_frees = Vec::new();
        if let Some(surv) = self.facts.loop_survivors.get(&lb.0) {
            for l in surv {
                if self.borrow_list_locals.contains(l) || self.moved_locals.contains(l) {
                    continue;
                }
                if let Some(ty) = self.local_ty(hir::LocalId(*l)).ok() {
                    if let Some(k) = self.owned_kind_of_ty(ty) {
                        poll_frees.push((self.local_name_of(hir::LocalId(*l)), self.free_call(k)));
                    }
                }
            }
        }
        RStmt::EvalExpr {
            expr: self.propagate(
                RExpr::CollCall {
                    func: "a2x_coll_poll".into(),
                    turbo: None,
                    args: Vec::new(),
                },
                poll_frees,
            ),
        }
    }

    /// Render one scheduled free set as statements.
    fn free_stmts(&self, frees: &[FreeRef]) -> Vec<RStmt> {
        frees
            .iter()
            .filter_map(|r| match r {
                FreeRef::Local(l) => {
                    // PLAN-1115 (T-02): alias bindings borrow — the owning
                    // record frees; skip (a free would double-free). Moved
                    // locals are the consumer's responsibility.
                    if self.borrow_list_locals.contains(l) || self.moved_locals.contains(l) {
                        return None;
                    }
                    let ty = self.local_ty(hir::LocalId(*l)).ok();
                    let call = ty
                        .and_then(|t| self.owned_kind_of_ty(t))
                        .map(|k| self.free_call(k));
                    // PLAN-1115 (T-03): no owned kind (the dynamic family
                    // rides Rc) -> no caller-side free.
                    let call = call?;
                    Some(RStmt::FreeSlot {
                        name: self.local_name_of(hir::LocalId(*l)),
                        call,
                    })
                }
                FreeRef::Temp(e, kind) => {
                    if self.borrowed_place_temps.contains(e) {
                        return None;
                    }
                    Some(RStmt::FreeSlot {
                        name: format!("e{}", e),
                        call: self.free_call(*kind),
                    })
                }
            })
            .collect()
    }

    fn owned_kind_of_ty(&self, ty: Ty) -> Option<OwnedKind> {
        match ty {
            Ty::StrOwned => Some(OwnedKind::Str),
            Ty::List(_) | Ty::Array(_) => Some(OwnedKind::List),
            Ty::Object(id) => Some(OwnedKind::Deep(hir::TypeId(id))),
            Ty::Record(id) => {
                let rec = self.view.record(id)?;
                rec.resource
                    .then(|| OwnedKind::Deep(hir::TypeId(id)))
                    .or(if rec.resource {
                        None
                    } else {
                        Some(OwnedKind::Deep(hir::TypeId(id)))
                    })
            }
            Ty::Variant(id) => {
                let v = self.view.variant(id)?;
                let owns = v.arms.iter().any(|a| {
                    a.payload
                        .as_ref()
                        .and_then(|p| self.owned_kind_of_ty(*p))
                        .is_some()
                });
                owns.then(|| OwnedKind::Deep(hir::TypeId(id)))
            }
            Ty::ExternHandle(id) => Some(OwnedKind::Deep(hir::TypeId(id))),
            _ => None,
        }
    }

    fn err_frees_of(&self, expr_id: u32) -> Vec<(String, String)> {
        if self.drop_on_error_return && self.protected.is_none() {
            return Vec::new();
        }
        self.facts
            .err_frees
            .get(&expr_id)
            .map(|set| {
                set.iter()
                    .filter_map(|r| match r {
                        FreeRef::Local(l) => {
                            // PLAN-1115 (T-02): an alias binding borrows —
                            // the owning record frees; a free here would
                            // double-free through the borrow. A local whose
                            // value already MOVED into a consumer is the
                            // consumer's responsibility from the move on.
                            if self.borrow_list_locals.contains(l) || self.moved_locals.contains(l)
                            {
                                return None;
                            }
                            let ty = self.local_ty(hir::LocalId(*l)).ok();
                            let call = ty
                                .and_then(|t| self.owned_kind_of_ty(t))
                                .map(|k| self.free_call(k));
                            // PLAN-1115 (T-03): no owned kind -> no free.
                            let call = call?;
                            Some((self.local_name_of(hir::LocalId(*l)), call))
                        }
                        FreeRef::Temp(e, kind) => {
                            if self.borrowed_place_temps.contains(e) {
                                return None;
                            }
                            Some((format!("e{}", e), self.free_call(*kind)))
                        }
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Wrap a fallible expression with its verifier-scheduled error frees.
    /// PLAN-1115 (T-03): inside a PROTECTED region the wrap INTERCEPTS the
    /// language error (kind=4 + the stored message + break to the catch
    /// arm); other traps keep propagating.
    /// PLAN-1168 T-02 (D-1145-02): emit a generated RAW fn item once per
    /// block scope. The same task's adapter is byte-identical at every call
    /// site; two definitions in one block are a Rust E0428 error, while a
    /// definition in a sibling block stays scoped there.
    fn emit_raw_fn_once(&self, out: &mut Vec<RStmt>, text: String) {
        if out
            .iter()
            .any(|s| matches!(s, RStmt::RawFn { text: t } if t == &text))
        {
            return;
        }
        out.push(RStmt::RawFn { text });
    }

    /// Specialize the list materializer using the checked HIR element type.
    fn dyn_list_recovery(&self, list: u32, out: &mut Vec<RStmt>) -> Result<String, A2xReject> {
        let element = self.view.list_elem(list)?;
        let recover = match element {
            Ty::List(inner) | Ty::Array(inner) => self.dyn_list_recovery(inner, out)?,
            Ty::Object(_) => "a2x_dyn_take_object".into(),
            ty => {
                let unpack = match ty {
                    Ty::Dyn | Ty::Nil => "a2x_dyn_unpack_list",
                    Ty::I32 => "a2x_dyn_unpack_list_i32",
                    Ty::Bool => "a2x_dyn_unpack_list_bool",
                    Ty::Char => "a2x_dyn_unpack_list_char",
                    Ty::Str | Ty::StrOwned => "a2x_dyn_unpack_list_str",
                    Ty::F32 => "a2x_dyn_unpack_list_f32",
                    Ty::F64 => "a2x_dyn_unpack_list_f64",
                    other => {
                        return Err(A2xReject::unsupported_op(format!(
                            "A2R cannot recover dynamic list elements as `{}`",
                            rust_ty_str(self.view, other)
                        )));
                    }
                };
                return Ok(unpack.into());
            }
        };
        let name = format!("__a2x_dyn_take_list_{list}");
        let result_ty = rust_ty_str(self.view, Ty::List(list));
        self.emit_raw_fn_once(
            out,
            format!(
                "fn {name}(value: &A2xDyn) -> A2xResult<{result_ty}> {{\n    a2x_dyn_unpack_list_with(value, {recover})\n}}"
            ),
        );
        Ok(name)
    }

    #[inline(never)]
    fn list_borrow_rexpr(
        &mut self,
        arg_id: hir::ExprId,
        is_mut: bool,
        out: &mut Vec<RStmt>,
    ) -> Result<RExpr, A2xReject> {
        let a = self.expr(arg_id, out)?;
        let is_ref_already = matches!(
            self.f.body.exprs[arg_id.0 as usize].kind,
            hir::ExprKind::BorrowView { .. } | hir::ExprKind::BorrowMut { .. }
        ) || matches!(&a, RExpr::Local(n) if self.shared_list_params.contains(n));
        Ok(if is_ref_already {
            a
        } else if is_mut {
            RExpr::RefMut { inner: Box::new(a) }
        } else {
            RExpr::Ref { inner: Box::new(a) }
        })
    }

    #[inline(never)]
    fn rec_borrow_rexpr(
        &mut self,
        arg_id: hir::ExprId,
        is_mut: bool,
        out: &mut Vec<RStmt>,
    ) -> Result<RExpr, A2xReject> {
        let a = self.expr(arg_id, out)?;
        let is_ref_already = matches!(
            self.f.body.exprs[arg_id.0 as usize].kind,
            hir::ExprKind::BorrowView { .. } | hir::ExprKind::BorrowMut { .. }
        );
        Ok(if is_ref_already {
            a
        } else if is_mut {
            RExpr::RefMut { inner: Box::new(a) }
        } else {
            RExpr::Ref { inner: Box::new(a) }
        })
    }

    fn abi_to_rust_field_expr(
        view: &SemanticView<'_>,
        src: &str,
        abi_fname: &str,
        fty: Ty,
        abi_ty: &ace_foreign_contract::resource::CFieldType,
    ) -> Result<String, A2xReject> {
        use ace_foreign_contract::resource::CFieldType;
        Ok(match (fty, abi_ty) {
            (Ty::Bool, _) | (_, CFieldType::Bool) => format!("{src}.{abi_fname} != 0"),
            (Ty::Char, _) | (_, CFieldType::Char) => {
                format!("char::from_u32({src}.{abi_fname}).unwrap_or('\\0')")
            }
            (_, CFieldType::I16) => format!("{src}.{abi_fname} as i32"),
            (_, CFieldType::U16) => format!("{src}.{abi_fname} as u32"),
            (_, CFieldType::RawPtr) => format!("{src}.{abi_fname}"),
            (_, CFieldType::CStr) => format!(
                "{{ let __p = {src}.{abi_fname} as usize as *const std::ffi::c_char; if __p.is_null() {{ A2xStr::empty() }} else {{ let __s = unsafe {{ std::ffi::CStr::from_ptr(__p).to_str().unwrap_or(\"\") }}; a2x_str_from_lit(__s).unwrap_or_else(|_| A2xStr::empty()) }} }}"
            ),
            (Ty::Record(rid), CFieldType::Struct(sub)) => {
                let rec = view
                    .record(rid)
                    .ok_or_else(|| A2xReject::new("a2x.internal", "unknown nested record"))?;
                let rname = rust_record_name(&rec.name);
                let sub_src = format!("{src}.{abi_fname}");
                let mut parts = Vec::with_capacity(rec.fields.len());
                for (fi, f) in rec.fields.iter().enumerate() {
                    let r_fname = format!("f_{}", sanitize(&f.name));
                    let sub_abi_fname = format!(
                        "f_{}",
                        crate::foreign_bridge::abi_sanitize(&sub.fields[fi].0)
                    );
                    let expr = Self::abi_to_rust_field_expr(
                        view,
                        &sub_src,
                        &sub_abi_fname,
                        f.ty,
                        &sub.fields[fi].1,
                    )?;
                    parts.push(format!("{r_fname}: {expr}"));
                }
                format!("{rname} {{ {} }}", parts.join(", "))
            }
            _ => format!("{src}.{abi_fname}"),
        })
    }

    fn rust_to_abi_field_expr(
        view: &SemanticView<'_>,
        src: &str,
        r_fname: &str,
        fty: Ty,
        abi_ty: &ace_foreign_contract::resource::CFieldType,
        abi_mod: &str,
        cstr_keep: Option<&str>,
    ) -> Result<String, A2xReject> {
        use ace_foreign_contract::resource::CFieldType;
        Ok(match (fty, abi_ty) {
            (Ty::Bool, _) | (_, CFieldType::Bool) => {
                format!("if {src}.{r_fname} {{ 1u8 }} else {{ 0u8 }}")
            }
            (Ty::Char, _) | (_, CFieldType::Char) => format!("{src}.{r_fname} as u32"),
            (_, CFieldType::I16) => format!("{src}.{r_fname} as i16"),
            (_, CFieldType::U16) => format!("{src}.{r_fname} as u16"),
            (_, CFieldType::RawPtr) => format!("{src}.{r_fname}"),
            (_, CFieldType::CStr) => {
                if let Some(ck) = cstr_keep {
                    format!(
                        "{{ let __cs = std::ffi::CString::new({src}.{r_fname}.as_str()).expect(\"cstr nul\"); let __p = __cs.as_ptr() as usize as u64; {ck}.push(__cs); __p }}"
                    )
                } else {
                    "0u64".to_string()
                }
            }
            (Ty::Record(rid), CFieldType::Struct(sub)) => {
                let rec = view
                    .record(rid)
                    .ok_or_else(|| A2xReject::new("a2x.internal", "unknown nested record"))?;
                let sub_abi_ty = format!(
                    "{abi_mod}::{}",
                    crate::foreign_bridge::abi_sanitize(&sub.name)
                );
                let sub_src = format!("{src}.{r_fname}");
                let mut parts = Vec::with_capacity(rec.fields.len());
                for (fi, f) in rec.fields.iter().enumerate() {
                    let sub_r_fname = format!("f_{}", sanitize(&f.name));
                    let sub_abi_fname = format!(
                        "f_{}",
                        crate::foreign_bridge::abi_sanitize(&sub.fields[fi].0)
                    );
                    let expr = Self::rust_to_abi_field_expr(
                        view,
                        &sub_src,
                        &sub_r_fname,
                        f.ty,
                        &sub.fields[fi].1,
                        abi_mod,
                        cstr_keep,
                    )?;
                    parts.push(format!("{sub_abi_fname}: {expr}"));
                }
                format!("{sub_abi_ty} {{ {} }}", parts.join(", "))
            }
            _ => format!("{src}.{r_fname}"),
        })
    }

    #[inline(never)]
    fn lower_foreign_call_coll(
        &mut self,
        id: hir::ExprId,
        expr_ty: hir::TypeUse,
        target: usize,
        eval_args: &[hir::ExprId],
        bindings: &[hir::CallBinding],
        out: &mut Vec<RStmt>,
    ) -> Result<RExpr, A2xReject> {
        use ace_foreign_contract::resource::{ResKind, ResOut, ResourceForm, SliceElem, ViewRole};
        let decl = self
            .view
            .foreign_by_def(target)
            .cloned()
            .ok_or_else(|| A2xReject::new("a2x.internal", "missing foreign declaration"))?;
        crate::foreign_bridge::wrapper_source(&decl).map_err(|r| {
            A2xReject::unsupported_expr(format!(
                "foreign entry `{}` is outside the A2R bridge domain: {r}",
                decl.name
            ))
        })?;
        let res = decl
            .resource()
            .ok_or_else(|| A2xReject::unsupported_expr("foreign entry lacks resource sig"))?;
        let abi_mod = format!(
            "a2x_abi_{}",
            crate::foreign_bridge::abi_sanitize(&decl.name)
        );
        let lanes = &res.params;
        let mut arg_ids: Vec<Option<hir::ExprId>> = vec![None; lanes.len()];
        if bindings.is_empty() {
            for (i, a) in eval_args.iter().enumerate().take(lanes.len()) {
                arg_ids[i] = Some(*a);
            }
        } else {
            for b in bindings {
                if let Some(slot) = arg_ids.get_mut(b.param as usize) {
                    *slot = eval_args.get(b.arg as usize).copied();
                }
            }
        }

        let any_cstr = lanes.iter().any(|l| match l {
            ResKind::RecVal(d) | ResKind::RecPtr { def: d, .. } => d.contains_cstr(),
            ResKind::TypedSlice {
                elem: SliceElem::Rec(d),
                ..
            } => d.contains_cstr(),
            _ => false,
        });
        let ck_var = if any_cstr {
            let var = format!("_cstr_keep_{}", id.0);
            out.push(RStmt::CollLet {
                name: var.clone(),
                ty_str: "Vec<std::ffi::CString>".into(),
                mutable: true,
                init: RExpr::CollCall {
                    func: "Vec::new".into(),
                    turbo: None,
                    args: vec![],
                },
            });
            Some(var)
        } else {
            None
        };

        let mut args = Vec::with_capacity(lanes.len());
        let mut post_writebacks: Vec<RExpr> = Vec::new();
        for (i, lane) in lanes.iter().enumerate() {
            let arg_id = arg_ids[i].ok_or_else(|| {
                A2xReject::new("a2x.internal", "missing foreign call argument")
            })?;
            match lane {
                ResKind::ViewText => {
                    args.push(self.operand_str_view(arg_id, out)?);
                }
                ResKind::ViewBytes => {
                    let list_ref = self.list_borrow_rexpr(arg_id, false, out)?;
                    args.push(RExpr::CollCall {
                        func: "a2x_coll_list_as_slice".into(),
                        turbo: None,
                        args: vec![list_ref],
                    });
                }
                ResKind::TypedSlice { elem, role } => match elem {
                    SliceElem::Rec(def) => {
                        let arg_ty = self.view.resolve_use_ty(self.f.body.exprs[arg_id.0 as usize].ty)?;
                        let (Ty::List(lid) | Ty::Array(lid)) = arg_ty else {
                            return Err(A2xReject::unsupported_expr(
                                "typed slice lane requires list argument",
                            ));
                        };
                        let elem_ty = self.view.list_elem(lid)?;
                        let Ty::Record(rid) = elem_ty else {
                            return Err(A2xReject::unsupported_expr(
                                "typed struct slice requires list<Record>",
                            ));
                        };
                        let rec = self.view.record(rid).ok_or_else(|| {
                            A2xReject::new("a2x.internal", "unknown record in slice")
                        })?;
                        let rname = rust_record_name(&rec.name);
                        let abi_ty = format!(
                            "{abi_mod}::{}",
                            crate::foreign_bridge::abi_sanitize(&def.name)
                        );
                        let pack_fn = format!("_a2x_spack_{}_{}", id.0, i);
                        let mut pack_fields = Vec::with_capacity(rec.fields.len());
                        let mut unpack_fields = Vec::with_capacity(rec.fields.len());
                        let has_cstr = def.contains_cstr();
                        let ck_param = if has_cstr { Some("_ck") } else { None };
                        for (fi, f) in rec.fields.iter().enumerate() {
                            let fname = format!("f_{}", sanitize(&f.name));
                            let abi_fname = format!(
                                "f_{}",
                                crate::foreign_bridge::abi_sanitize(&def.fields[fi].0)
                            );
                            let abi_ft = &def.fields[fi].1;
                            pack_fields.push(format!(
                                "{abi_fname}: {}",
                                Self::rust_to_abi_field_expr(
                                    self.view, "e", &fname, f.ty, abi_ft, &abi_mod, ck_param
                                )?
                            ));
                            unpack_fields.push(format!(
                                "d.{fname} = {};",
                                Self::abi_to_rust_field_expr(
                                    self.view, "s", &abi_fname, f.ty, abi_ft
                                )?
                            ));
                        }
                        let ck_sig = if has_cstr {
                            ", _ck: &mut Vec<std::ffi::CString>"
                        } else {
                            ""
                        };
                        self.emit_raw_fn_once(
                            out,
                            format!(
                                "fn {pack_fn}(xs: &A2xList<{rname}>{ck_sig}) -> Vec<{abi_ty}> {{\n\
                                 \x20   a2x_coll_list_as_slice(xs).iter().map(|e| {abi_ty} {{ {} }}).collect()\n\
                                 }}",
                                pack_fields.join(", ")
                            ),
                        );
                        let is_mut = !matches!(role, ViewRole::Const);
                        let sh = format!("_rsh_{}_{}", id.0, i);
                        let list_expr = self.list_borrow_rexpr(arg_id, is_mut, out)?;
                        if is_mut {
                            let unpack_fn = format!("_a2x_sunpack_{}_{}", id.0, i);
                            self.emit_raw_fn_once(
                                out,
                                format!(
                                    "fn {unpack_fn}(src: &[{abi_ty}], dst: &mut A2xList<{rname}>) {{\n\
                                     \x20   for (d, s) in a2x_coll_list_as_mut_slice(dst).iter_mut().zip(src.iter()) {{\n\
                                     \x20       {}\n\
                                     \x20   }}\n\
                                     }}",
                                    unpack_fields.join(" ")
                                ),
                            );
                            let sh_init_fn = format!("_a2x_spack_{}_{}", id.0, i);
                            let list_ro_name = format!("_lref_{}_{}", id.0, i);
                            // Borrow list exclusively in local, pack first from it.
                            out.push(RStmt::CollLet {
                                name: list_ro_name.clone(),
                                ty_str: format!("&mut A2xList<{rname}>"),
                                mutable: false,
                                init: list_expr,
                            });
                            let mut pack_args = vec![RExpr::Local(list_ro_name.clone())];
                            if has_cstr {
                                if let Some(ref ck) = ck_var {
                                    pack_args.push(RExpr::RefMut {
                                        inner: Box::new(RExpr::Local(ck.clone())),
                                    });
                                }
                            }
                            out.push(RStmt::CollLet {
                                name: sh.clone(),
                                ty_str: format!("Vec<{abi_ty}>"),
                                mutable: true,
                                init: RExpr::CollCall {
                                    func: sh_init_fn,
                                    turbo: None,
                                    args: pack_args,
                                },
                            });
                            args.push(RExpr::RefMut {
                                inner: Box::new(RExpr::Local(sh.clone())),
                            });
                            post_writebacks.push(RExpr::CollCall {
                                func: unpack_fn,
                                turbo: None,
                                args: vec![
                                    RExpr::Ref {
                                        inner: Box::new(RExpr::Local(sh)),
                                    },
                                    RExpr::Local(list_ro_name),
                                ],
                            });
                        } else {
                            let mut pack_args = vec![list_expr];
                            if has_cstr {
                                if let Some(ref ck) = ck_var {
                                    pack_args.push(RExpr::RefMut {
                                        inner: Box::new(RExpr::Local(ck.clone())),
                                    });
                                }
                            }
                            out.push(RStmt::CollLet {
                                name: sh.clone(),
                                ty_str: format!("Vec<{abi_ty}>"),
                                mutable: false,
                                init: RExpr::CollCall {
                                    func: pack_fn,
                                    turbo: None,
                                    args: pack_args,
                                },
                            });
                            args.push(RExpr::Ref {
                                inner: Box::new(RExpr::Local(sh)),
                            });
                        }
                    }
                    _ => {
                        let is_mut = !matches!(role, ViewRole::Const);
                        let list_ref = self.list_borrow_rexpr(arg_id, is_mut, out)?;
                        args.push(RExpr::CollCall {
                            func: if is_mut {
                                "a2x_coll_list_as_mut_slice".into()
                            } else {
                                "a2x_coll_list_as_slice".into()
                            },
                            turbo: None,
                            args: vec![list_ref],
                        });
                    }
                },
                ResKind::RecVal(def) | ResKind::RecPtr { def, .. } => {
                    let arg_ty = self.view.resolve_use_ty(self.f.body.exprs[arg_id.0 as usize].ty)?;
                    let Ty::Record(rid) = arg_ty else {
                        return Err(A2xReject::unsupported_expr(
                            "record lane requires a record argument",
                        ));
                    };
                    let rec = self.view.record(rid).ok_or_else(|| {
                        A2xReject::new("a2x.internal", "unknown record in foreign call")
                    })?;
                    let rname = rust_record_name(&rec.name);
                    let abi_ty = format!(
                        "{abi_mod}::{}",
                        crate::foreign_bridge::abi_sanitize(&def.name)
                    );
                    let pack_fn = format!("_a2x_rpack_{}_{}", id.0, i);
                    let mut pack_fields = Vec::with_capacity(rec.fields.len());
                    let mut unpack_fields = Vec::with_capacity(rec.fields.len());
                    let has_cstr = def.contains_cstr();
                    let ck_param = if has_cstr { Some("_ck") } else { None };
                    for (fi, f) in rec.fields.iter().enumerate() {
                        let fname = format!("f_{}", sanitize(&f.name));
                        let abi_fname = format!(
                            "f_{}",
                            crate::foreign_bridge::abi_sanitize(&def.fields[fi].0)
                        );
                        let abi_ft = &def.fields[fi].1;
                        pack_fields.push(format!(
                            "{abi_fname}: {}",
                            Self::rust_to_abi_field_expr(
                                self.view, "e", &fname, f.ty, abi_ft, &abi_mod, ck_param
                            )?
                        ));
                        unpack_fields.push(format!(
                            "d.{fname} = {};",
                            Self::abi_to_rust_field_expr(self.view, "s", &abi_fname, f.ty, abi_ft)?
                        ));
                    }
                    let ck_sig = if has_cstr {
                        ", _ck: &mut Vec<std::ffi::CString>"
                    } else {
                        ""
                    };
                    self.emit_raw_fn_once(
                        out,
                        format!(
                            "fn {pack_fn}(e: &{rname}{ck_sig}) -> {abi_ty} {{ {abi_ty} {{ {} }} }}",
                            pack_fields.join(", ")
                        ),
                    );
                    match lane {
                        ResKind::RecVal(_) => {
                            let rref = self.rec_borrow_rexpr(arg_id, false, out)?;
                            let mut pack_args = vec![rref];
                            if has_cstr {
                                if let Some(ref ck) = ck_var {
                                    pack_args.push(RExpr::RefMut {
                                        inner: Box::new(RExpr::Local(ck.clone())),
                                    });
                                }
                            }
                            args.push(RExpr::CollCall {
                                func: pack_fn,
                                turbo: None,
                                args: pack_args,
                            });
                        }
                        ResKind::RecPtr {
                            role: ViewRole::Const,
                            ..
                        } => {
                            let rref = self.rec_borrow_rexpr(arg_id, false, out)?;
                            let sh = format!("_recsh_{}_{}", id.0, i);
                            let mut pack_args = vec![rref];
                            if has_cstr {
                                if let Some(ref ck) = ck_var {
                                    pack_args.push(RExpr::RefMut {
                                        inner: Box::new(RExpr::Local(ck.clone())),
                                    });
                                }
                            }
                            out.push(RStmt::CollLet {
                                name: sh.clone(),
                                ty_str: abi_ty,
                                mutable: false,
                                init: RExpr::CollCall {
                                    func: pack_fn,
                                    turbo: None,
                                    args: pack_args,
                                },
                            });
                            args.push(RExpr::Ref {
                                inner: Box::new(RExpr::Local(sh)),
                            });
                        }
                        ResKind::RecPtr { .. } => {
                            let unpack_fn = format!("_a2x_runpack_{}_{}", id.0, i);
                            self.emit_raw_fn_once(
                                out,
                                format!(
                                    "fn {unpack_fn}(s: &{abi_ty}, d: &mut {rname}) {{ {} }}",
                                    unpack_fields.join(" ")
                                ),
                            );
                            let rmut = self.rec_borrow_rexpr(arg_id, true, out)?;
                            let rname_var = format!("_rvar_{}_{}", id.0, i);
                            out.push(RStmt::CollLet {
                                name: rname_var.clone(),
                                ty_str: format!("&mut {rname}"),
                                mutable: false,
                                init: rmut,
                            });
                            let mut pack_args = vec![RExpr::Local(rname_var.clone())];
                            if has_cstr {
                                if let Some(ref ck) = ck_var {
                                    pack_args.push(RExpr::RefMut {
                                        inner: Box::new(RExpr::Local(ck.clone())),
                                    });
                                }
                            }
                            let sh = format!("_recsh_{}_{}", id.0, i);
                            out.push(RStmt::CollLet {
                                name: sh.clone(),
                                ty_str: abi_ty,
                                mutable: true,
                                init: RExpr::CollCall {
                                    func: pack_fn,
                                    turbo: None,
                                    args: pack_args,
                                },
                            });
                            args.push(RExpr::RefMut {
                                inner: Box::new(RExpr::Local(sh.clone())),
                            });
                            post_writebacks.push(RExpr::CollCall {
                                func: unpack_fn,
                                turbo: None,
                                args: vec![
                                    RExpr::Ref {
                                        inner: Box::new(RExpr::Local(sh)),
                                    },
                                    RExpr::Local(rname_var),
                                ],
                            });
                        }
                        _ => unreachable!(),
                    }
                }
                ResKind::TypedHandle { consume, .. } => {
                    if *consume {
                        let mut cur = arg_id;
                        while let hir::ExprKind::Move { inner } =
                            self.f.body.exprs[cur.0 as usize].kind
                        {
                            cur = inner;
                        }
                        let val = self.expr(arg_id, out)?;
                        if let hir::ExprKind::ReadLocal { local } =
                            self.f.body.exprs[cur.0 as usize].kind
                        {
                            self.moved_locals.insert(local.0);
                        }
                        args.push(val);
                    } else {
                        let mut cur = arg_id;
                        while let hir::ExprKind::BorrowView { base } =
                            self.f.body.exprs[cur.0 as usize].kind
                        {
                            cur = base;
                        }
                        if let hir::ExprKind::ReadLocal { local } =
                            self.f.body.exprs[cur.0 as usize].kind
                        {
                            if self.moved_locals.contains(&local.0) {
                                return Err(A2xReject::new(
                                    "source.handle-use-after-move",
                                    "borrowed external handle after move/consume",
                                ));
                            }
                            let lname = self.local_name_of(local);
                            if self.is_view_handle_param(local.0) {
                                args.push(RExpr::Local(lname));
                            } else {
                                args.push(RExpr::Ref {
                                    inner: Box::new(RExpr::Local(lname)),
                                });
                            }
                        } else {
                            let v = self.expr(arg_id, out)?;
                            args.push(RExpr::Ref {
                                inner: Box::new(v),
                            });
                        }
                    }
                }
                _ => {
                    args.push(self.expr(arg_id, out)?);
                }
            }
        }

        let wrapper = format!("a2x_foreign_{}", decl.name);
        let ty = self.view.resolve_use_ty(expr_ty)?;
        let ret_rec_def = match &res.form {
            ResourceForm::Pure {
                ret: ResOut::RecVal(def),
            }
            | ResourceForm::Fallible {
                out: Some(ResOut::RecVal(def)),
                ..
            } => Some(def.clone()),
            _ => None,
        };

        if let (Some(def), Ty::Record(rid)) = (ret_rec_def, ty) {
            let rec = self
                .view
                .record(rid)
                .ok_or_else(|| A2xReject::new("a2x.internal", "unknown return record"))?;
            let rname = rust_record_name(&rec.name);
            let abi_ty = format!(
                "{abi_mod}::{}",
                crate::foreign_bridge::abi_sanitize(&def.name)
            );
            let raw_var = format!("_raw_ret_{}", id.0);
            out.push(RStmt::CollLet {
                name: raw_var.clone(),
                ty_str: abi_ty.clone(),
                mutable: false,
                init: self.wrap(
                    id,
                    RExpr::Call {
                        func: wrapper,
                        args,
                    },
                ),
            });
            for wb in post_writebacks {
                out.push(RStmt::EvalExpr { expr: wb });
            }
            let conv_fn = format!("_a2x_ret_rec_{}", id.0);
            let mut fields = Vec::with_capacity(rec.fields.len());
            for (fi, f) in rec.fields.iter().enumerate() {
                let fname = format!("f_{}", sanitize(&f.name));
                let abi_fname = format!(
                    "f_{}",
                    crate::foreign_bridge::abi_sanitize(&def.fields[fi].0)
                );
                fields.push(format!(
                    "{fname}: {}",
                    Self::abi_to_rust_field_expr(
                        self.view,
                        "s",
                        &abi_fname,
                        f.ty,
                        &def.fields[fi].1
                    )?
                ));
            }
            self.emit_raw_fn_once(
                out,
                format!(
                    "fn {conv_fn}(s: {abi_ty}) -> {rname} {{ {rname} {{ {} }} }}",
                    fields.join(", ")
                ),
            );
            return self.coll_temp_plain(
                id,
                rust_ty_str(self.view, ty),
                RExpr::CollCall {
                    func: conv_fn,
                    turbo: None,
                    args: vec![RExpr::Local(raw_var)],
                },
                out,
            );
        }

        let ty_str = if !res.wide_scalars
            && matches!(
                res.form,
                ResourceForm::Pure {
                    ret: ResOut::I64 | ResOut::U64 | ResOut::Handle { .. }
                } | ResourceForm::Fallible {
                    out: Some(ResOut::I64 | ResOut::U64 | ResOut::Handle { .. }),
                    ..
                }
            ) {
            "i32".to_string()
        } else {
            rust_ty_str(self.view, ty)
        };
        if let Some(sr) = crate::foreign_bridge::structured_return(res) {
            use ace_foreign_contract::resource::StructuredReturn;
            let Ty::Variant(vid) = ty else {
                return Err(A2xReject::new(
                    "a2x.internal",
                    "structured foreign return expects Variant HIR type",
                ));
            };
            let var_facts = self.view.variant(vid).ok_or_else(|| {
                A2xReject::new("a2x.internal", "unknown variant for structured foreign return")
            })?;
            let ok_arm_name = match sr {
                StructuredReturn::ResultI32 => "Ok",
                StructuredReturn::Option => "Some",
            };
            let ok_payload_ty = var_facts
                .arms
                .iter()
                .find(|a| a.name == ok_arm_name)
                .and_then(|a| a.payload);
            let out_lane_opt = match &res.form {
                ResourceForm::Pure { ret } => Some(ret),
                ResourceForm::Fallible { out, .. } => out.as_ref(),
            };
            let (wrap_inner_ty, ok_val_expr) = match (out_lane_opt, ok_payload_ty) {
                (None, _) => ("()".to_string(), "()".to_string()),
                (Some(ResOut::Void), _) => ("()".to_string(), "()".to_string()),
                (Some(ResOut::I32), _) => ("i32".to_string(), "v".to_string()),
                (Some(ResOut::U32), _) => ("u32".to_string(), "v".to_string()),
                (Some(ResOut::I64 | ResOut::Handle { .. }), _) => (
                    if res.wide_scalars { "i64" } else { "i32" }.to_string(),
                    "v".to_string(),
                ),
                (Some(ResOut::U64), _) => (
                    if res.wide_scalars { "u64" } else { "i32" }.to_string(),
                    "v".to_string(),
                ),
                (Some(ResOut::F32), _) => ("f32".to_string(), "v".to_string()),
                (Some(ResOut::F64), _) => ("f64".to_string(), "v".to_string()),
                (Some(ResOut::Bool), _) => ("bool".to_string(), "v".to_string()),
                (Some(ResOut::Char), _) => ("char".to_string(), "v".to_string()),
                (Some(ResOut::CEnum(def)), _) => (
                    if def.unsigned { "u32" } else { "i32" }.to_string(),
                    "v".to_string(),
                ),
                (Some(ResOut::OwnedStr), _) => ("A2xStr".to_string(), "v".to_string()),
                (Some(ResOut::OwnedBytes), _) => ("A2xList<u8>".to_string(), "v".to_string()),
                (Some(ResOut::TypedHandle(def)), _) => (
                    crate::foreign_bridge::handle_type_name(&def.name),
                    "v".to_string(),
                ),
                (Some(ResOut::RecVal(def)), Some(Ty::Record(rid))) => {
                    let rec = self.view.record(rid).ok_or_else(|| {
                        A2xReject::new("a2x.internal", "unknown return record in structured return")
                    })?;
                    let rname = rust_record_name(&rec.name);
                    let abi_ty = format!(
                        "{abi_mod}::{}",
                        crate::foreign_bridge::abi_sanitize(&def.name)
                    );
                    let mut fields = Vec::with_capacity(rec.fields.len());
                    for (fi, f) in rec.fields.iter().enumerate() {
                        let fname = format!("f_{}", sanitize(&f.name));
                        let abi_fname = format!(
                            "f_{}",
                            crate::foreign_bridge::abi_sanitize(&def.fields[fi].0)
                        );
                        fields.push(format!(
                            "{fname}: {}",
                            Self::abi_to_rust_field_expr(
                                self.view,
                                "v",
                                &abi_fname,
                                f.ty,
                                &def.fields[fi].1
                            )?
                        ));
                    }
                    (abi_ty, format!("{rname} {{ {} }}", fields.join(", ")))
                }
                _ => {
                    return Err(A2xReject::unsupported_expr(
                        "unsupported structured foreign return payload in A2R",
                    ));
                }
            };
            let ok_ctor = if ok_payload_ty.is_some() {
                format!("{ty_str}::{ok_arm_name}({ok_val_expr})")
            } else {
                format!("{ty_str}::{ok_arm_name}")
            };
            let adapter = format!("_a2x_foreign_structured_{}", id.0);
            let adapter_src = match sr {
                StructuredReturn::ResultI32 => format!(
                    "fn {adapter}(value: A2xResult<core::result::Result<{wrap_inner_ty}, i32>>) -> A2xResult<{ty_str}> {{ value.map(|r| match r {{ Ok(v) => {{ let _ = &v; {ok_ctor} }}, Err(e) => {ty_str}::Err(e) }}) }}"
                ),
                StructuredReturn::Option => format!(
                    "fn {adapter}(value: A2xResult<core::option::Option<{wrap_inner_ty}>>) -> A2xResult<{ty_str}> {{ value.map(|o| match o {{ Some(v) => {{ let _ = &v; {ok_ctor} }}, None => {ty_str}::None }}) }}"
                ),
            };
            self.emit_raw_fn_once(out, adapter_src);
            let call = RExpr::Call {
                func: adapter,
                args: vec![RExpr::PlainCall {
                    func: wrapper,
                    args,
                }],
            };
            let res_expr = self.coll_temp(id, ty_str.clone(), call, out)?;
            if !post_writebacks.is_empty() {
                out.push(RStmt::If {
                    cond: RExpr::VariantIs {
                        variant: ty_str,
                        arm: ok_arm_name.to_string(),
                        payload: ok_payload_ty.is_some(),
                        root: Box::new(res_expr.clone()),
                    },
                    then: post_writebacks
                        .into_iter()
                        .map(|expr| RStmt::EvalExpr { expr })
                        .collect(),
                    els: None,
                });
            }
            return Ok(res_expr);
        }
        let call = RExpr::Call {
            func: wrapper,
            args,
        };
        let res_expr = self.coll_temp(id, ty_str, call, out)?;
        for wb in post_writebacks {
            out.push(RStmt::EvalExpr { expr: wb });
        }
        Ok(res_expr)
    }

    fn wrap(&self, id: hir::ExprId, inner: RExpr) -> RExpr {
        let frees = self.err_frees_of(id.0);
        if let Some((kind, msg, label)) = &self.protected.clone().filter(|_| self.lang_channel) {
            return RExpr::WrapIntercept(Box::new(crate::lower::WrapInterceptData {
                inner,
                frees,
                kind: kind.clone(),
                msg: msg.clone(),
                label: label.clone(),
            }));
        }
        self.propagate(inner, frees)
    }

    fn propagate(&self, inner: RExpr, frees: Vec<(String, String)>) -> RExpr {
        let frees = if self.drop_on_error_return
            && !frees.iter().any(|(_, call)| {
                call.strip_prefix("a2x_coll_free_T")
                    .is_some_and(|suffix| suffix.bytes().all(|byte| byte.is_ascii_digit()))
            })
        {
            // The std guest runtime releases strings and lists in Drop.
            // Records, variants and dynamic containers drop their owned
            // fields. Rust drops live slots on return in reverse binding
            // order and follows transfers into aggregates. In particular,
            // a fallible operation after a move must not borrow the old slot.
            // Explicit scoped deaths and caught-error cleanup keep their
            // verifier schedules.
            Vec::new()
        } else {
            frees
        };
        RExpr::Wrap {
            inner: Box::new(inner),
            frees,
        }
    }

    /// The consuming-variant wrap (push/insert/set): the value operand has
    /// MOVED into the runtime helper, which owns and frees the uncommitted
    /// input on its own failure path — the operand temp itself drops out
    /// of the caller-side error frees.
    fn wrap_consume(&self, id: hir::ExprId, value: hir::ExprId, inner: RExpr) -> RExpr {
        let frees = self
            .err_frees_of(id.0)
            .into_iter()
            .filter(|(name, _)| name != &format!("e{}", value.0))
            .collect();
        self.propagate(inner, frees)
    }

    fn block(&mut self, block: hir::BlockId) -> Result<Vec<RStmt>, A2xReject> {
        let mut out: Vec<RStmt> = Vec::new();
        let stmts = self.f.body.blocks[block.0 as usize].stmts.clone();
        for (si, stmt) in stmts.iter().enumerate() {
            match stmt {
                hir::Stmt::Let { local, value } => {
                    // PLAN-1168 T-02 (D-1145-01): the resolver hoists a
                    // nested index-place base (`m[0][1] = v` → base `m[0]`)
                    // into an `__agg_pl_b_*` temp. Binding that temp by the
                    // ordinary read path materializes a SHARED borrow view
                    // (`&A2xList`), which cannot receive the element write.
                    // Bind the exclusive element place instead: the write
                    // then mutates the real element in place (AV alias
                    // semantics), through the language channel's checked
                    // `a2x_coll_list_borrow_elem_mut`.
                    if self.is_index_place_base(*local)
                        && matches!(
                            self.f.body.exprs[value.0 as usize].kind,
                            hir::ExprKind::ListGet { .. }
                        )
                    {
                        let ty = self.local_ty(*local)?;
                        let place = self.place_mut_chain(*value, &mut out)?;
                        self.borrow_list_locals.insert(local.0);
                        out.push(RStmt::CollLet {
                            name: self.local_name_of(*local),
                            ty_str: format!("&mut {}", rust_ty_str(self.view, ty)),
                            mutable: false,
                            init: place,
                        });
                        continue;
                    }
                    // an owned-position literal promotes (a2x_str_from_lit)
                    let mut v = if is_lit(self.f.body, *value) && owned_target(self, local.0) {
                        self.owned_or_plain_child(*value, &mut out)?
                    } else {
                        self.expr(*value, &mut out)?
                    };
                    // PLAN-968: a borrowed str initializing an owned field
                    // (the scheduler driver's state locals take spawn
                    // initializers through the Str-view import seam)
                    // promotes through the runtime's owned conversion.
                    // PLAN-968: a scheduler driver's state field local
                    // may initialize from a borrowed str PARAM read (the
                    // import seam types spawn initializers as the str
                    // view). The let TARGET is owned — promote the source
                    // local read through the runtime's owned conversion.
                    let mut promoted_str_param = false;
                    if owned_target(self, local.0) && !is_lit(self.f.body, *value) {
                        // A PARAM/CAPTURE read renders as a borrowed view
                        // (`&'a str`) even when its declared type is `Str`
                        // (`Ty::StrOwned`) — promote once via `a2x_str_to_owned`
                        // and wrap errors without moving or double-cloning.
                        let src_param = match &self.f.body.exprs[value.0 as usize].kind {
                            hir::ExprKind::ReadLocal { local: src } => {
                                self.is_borrowed_str_param(src.0)
                            }
                            _ => false,
                        };
                        if src_param {
                            v = self.wrap(
                                *value,
                                RExpr::StrFn {
                                    func: "a2x_str_to_owned".into(),
                                    args: vec![v],
                                },
                            );
                            promoted_str_param = true;
                        }
                    }
                    let l = self.locals.get(local.0 as usize).ok_or_else(|| {
                        A2xReject::new("a2x.internal", "local index out of range")
                    })?;
                    let ty = self.view.resolve_use_ty(l.ty)?;
                    // PLAN-1168 T-03: an `is` scrutinee hoisted from a
                    // whole local that is READ AGAIN (a for-condition /
                    // loop-carried value) must not move the source: the
                    // verifier still schedules the source's own free. Deep
                    // copy the scrutinee instead.
                    let mut scrutinee_cloned = false;
                    if !promoted_str_param
                        && self
                            .locals
                            .get(local.0 as usize)
                            .is_some_and(|d| d.name.starts_with("__agg_is_scr_"))
                    {
                        if let hir::ExprKind::ReadLocal { local: src } =
                            &self.f.body.exprs[value.0 as usize].kind
                        {
                            if let Some(cloned) =
                                self.copy_for_live_source(*value, src.0, v.clone(), &mut out)
                            {
                                v = cloned;
                                scrutinee_cloned = true;
                            }
                        }
                    }
                    // PLAN-1168 T-03: a DYNAMIC value bound from a dyn
                    // element read or live local receives its own cloned/shared
                    // handle so the source local stays live for later reads.
                    let dyn_shared = if !scrutinee_cloned {
                        let (v_next, shared) = self.ensure_owned_dyn(*value, ty, v, &mut out);
                        v = v_next;
                        shared
                    } else {
                        false
                    };
                    // PLAN-1168 T-03: an OWNED record/variant slot bound from
                    // a list-element READ receives the borrow view — clone
                    // through the record/variant deep-clone helper.
                    if matches!(ty, Ty::Record(_) | Ty::Variant(_)) && matches!(&v, RExpr::Local(_))
                    {
                        if let hir::ExprKind::ListGet { list, .. } =
                            &self.f.body.exprs[value.0 as usize].kind
                        {
                            if matches!(self.list_elem_of(*list), Ok(e) if e == ty) {
                                let helper = match ty {
                                    Ty::Record(id) => self.view.record(id).map(|r| {
                                        format!("a2x_coll_clone_{}", rust_record_name(&r.name))
                                    }),
                                    Ty::Variant(id) => self.view.variant(id).map(|x| {
                                        format!("a2x_coll_clone_{}", rust_variant_name(&x.name))
                                    }),
                                    _ => None,
                                };
                                if let Some(func) = helper {
                                    v = self.wrap(
                                        *value,
                                        RExpr::Call {
                                            func,
                                            args: vec![v],
                                        },
                                    );
                                }
                            }
                        }
                    }
                    // PLAN-1115 (T-03): the ordinary face's whole-root
                    // move is a PLAIN local-to-local binding (`.move` or
                    // implicit) — an owned source dies here; later reads
                    // reject by name (mir.use-after-move's A2R form).
                    // Reassignment below revives the local.
                    if let Some(top) = self.branch_locals.last_mut() {
                        top.insert(local.0);
                    }
                    if matches!(ty, Ty::List(_) | Ty::Array(_)) && self.alias_list_local(*value).is_some() {
                        v = self.ensure_owned_list(*value, ty, v, &mut out)?;
                    } else if !dyn_shared && !promoted_str_param {
                        if let hir::ExprKind::ReadLocal { local: src } =
                            &self.f.body.exprs[value.0 as usize].kind
                        {
                            let src_ty = self.local_ty(*src).ok();
                            if src_ty.is_some_and(|t| self.owned_kind_of_ty(t).is_some())
                                && src.0 != local.0
                            {
                                let is_scrutinee = self
                                    .locals
                                    .get(local.0 as usize)
                                    .is_some_and(|d| d.name.starts_with("__agg_is_scr_"));
                                if !is_scrutinee
                                    && (self.is_borrowed_record_param(src.0)
                                        || self.local_from_outer_branch(src.0)
                                        || (src_ty == Some(Ty::StrOwned)
                                            && self.multi_read_locals.contains(&src.0)))
                                {
                                    if let Some(cloned) = self.copy_for_live_source(
                                        *value,
                                        src.0,
                                        v.clone(),
                                        &mut out,
                                    ) {
                                        v = cloned;
                                    } else {
                                        self.moved_locals.insert(src.0);
                                    }
                                } else if !is_scrutinee || !scrutinee_cloned {
                                    self.moved_locals.insert(src.0);
                                }
                            }
                        }
                    }
                    // PLAN-1115 (T-02): a let bound to a container-field
                    // ALIAS renders as an exclusive borrow binding — the
                    // local table keeps the LIST type (the facts address
                    // it as a list operand), the Rust binding borrows.
                    if self.lang_channel
                        && matches!(ty, Ty::List(_) | Ty::Array(_))
                        && matches!(
                            &v,
                            RExpr::RefMut { inner }
                                if matches!(inner.as_ref(), RExpr::FieldPath { .. })
                        )
                    {
                        let RExpr::RefMut { inner } = v else {
                            unreachable!();
                        };
                        out.push(RStmt::CollLet {
                            name: self.local_name_of(*local),
                            ty_str: rust_ty_str(self.view, ty),
                            mutable: true,
                            init: RExpr::PlainCall {
                                func: "a2x_coll_list_alias".into(),
                                args: vec![RExpr::Ref { inner }],
                            },
                        });
                    } else if matches!(
                        &v,
                        RExpr::RefMut { inner }
                            if matches!(inner.as_ref(), RExpr::FieldPath { .. })
                    ) {
                        self.borrow_list_locals.insert(local.0);
                        out.push(RStmt::CollLet {
                            name: self.local_name_of(*local),
                            ty_str: format!("&mut {}", rust_ty_str(self.view, ty)),
                            mutable: false,
                            init: v,
                        });
                    } else {
                        if self.shared_captures.contains(&local.0) {
                            // PLAN-1363 V-05: the declared var is itself the
                            // shared cell, so outer reads/writes and every
                            // closure owner use the same interior-mutable
                            // handle without an exclusive borrow.
                            let inner_ty = rust_ty_str(self.view, ty);
                            out.push(RStmt::CollLet {
                                name: self.local_name_of(*local),
                                ty_str: format!("std::rc::Rc<std::cell::RefCell<{inner_ty}>>"),
                                mutable: false,
                                init: RExpr::PlainCall {
                                    func: "std::rc::Rc::new".into(),
                                    args: vec![RExpr::PlainCall {
                                        func: "std::cell::RefCell::new".into(),
                                        args: vec![v],
                                    }],
                                },
                            });
                        } else {
                            // closure-typed locals infer at their binding
                            // (annotation-free — `impl Trait` is not a binding
                            // type; the compute lane's rule).
                            let ty_str = match ty {
                                Ty::Closure(_) => String::new(),
                                _ => rust_ty_str(self.view, ty),
                            };
                            out.push(RStmt::CollLet {
                                name: self.local_name_of(*local),
                                ty_str,
                                // PLAN-1168 T-02: closure locals are called
                                // through a mutable binding for the existing
                                // FnMut closure forms. PLAN-1363's shared
                                // cells are interior-mutable; the annotation
                                // stays conservative for related literals.
                                mutable: self.local_needs_mut(local.0)
                                    // PLAN-1168 T-02: a closure-typed local is
                                    // called through a mutable binding (`impl
                                    // FnMut`), as are closure literals in the
                                    // captured-shared family.
                                    || matches!(ty, Ty::Closure(_))
                                    || matches!(
                                        &self.f.body.exprs[value.0 as usize].kind,
                                        hir::ExprKind::CreateClosure { captures, .. }
                                            if captures
                                                .iter()
                                                .any(|c| c.mode == hir::CaptureMode::Shared)
                                    ),
                                init: v,
                            });
                        }
                    }
                }
                hir::Stmt::Return { value } => {
                    // PLAN-1168 T-03: a VIEW of a frame-local cannot cross
                    // the return boundary — the local's storage dies with the
                    // frame. AV rejects this as `mir.borrow-escape`; the A2R
                    // lane names it `borrow-escape` at lowering (the same
                    // obligation in this lane's vocabulary). A view rooted in
                    // a param/capture still returns legally.
                    if let hir::ExprKind::ReadLocal { local } =
                        &self.f.body.exprs[value.0 as usize].kind
                    {
                        if let Some(d) = self.f.body.locals.get(local.0 as usize) {
                            let is_view = matches!(self.view.resolve_use_ty(d.ty), Ok(Ty::Str));
                            if is_view
                                && !matches!(
                                    d.role,
                                    hir::LocalRole::Param | hir::LocalRole::Capture
                                )
                            {
                                if let Some(root) = self.let_view_root(*local) {
                                    let rooted_in_frame =
                                        self.f.body.locals.get(root.0 as usize).is_some_and(|rd| {
                                            !matches!(
                                                rd.role,
                                                hir::LocalRole::Param | hir::LocalRole::Capture
                                            )
                                        });
                                    if rooted_in_frame {
                                        return Err(A2xReject::unsupported_expr(format!(
                                            "borrow-escape: a `str` view of local `{}` cannot cross the return boundary",
                                            d.name
                                        )));
                                    }
                                }
                            }
                        }
                    }
                    // an owned-result literal promotes at the return slot
                    let owned_ret = self
                        .view
                        .resolve_use_ty(self.f.body.exprs[value.0 as usize].ty)
                        .map(|t| matches!(t, Ty::StrOwned))
                        .unwrap_or(false);
                    let mut v = if is_lit(self.f.body, *value) && owned_ret {
                        self.owned_or_plain_child(*value, &mut out)?
                    } else {
                        self.expr(*value, &mut out)?
                    };
                    if let hir::ExprKind::ReadLocal { local: src } =
                        &self.f.body.exprs[value.0 as usize].kind
                    {
                        if self.is_borrowed_record_param(src.0) {
                            if let Some(cloned) =
                                self.copy_for_live_source(*value, src.0, v.clone(), &mut out)
                            {
                                v = cloned;
                            }
                        } else if matches!(self.f.result, Ty::StrOwned)
                            && self.is_borrowed_str_param(src.0)
                        {
                            let seq = self.copy_seq;
                            self.copy_seq += 1;
                            let name = format!("e{}_own_{}", value.0, seq);
                            out.push(RStmt::CollLet {
                                name: name.clone(),
                                ty_str: "A2xStr".into(),
                                mutable: false,
                                init: self.wrap(
                                    *value,
                                    RExpr::StrFn {
                                        func: "a2x_str_to_owned".into(),
                                        args: vec![v],
                                    },
                                ),
                            });
                            v = RExpr::Local(name);
                        }
                    }
                    v = self.ensure_owned_list(*value, self.f.result, v, &mut out)?;
                    if matches!(self.f.result, Ty::Dyn | Ty::Object(_))
                        && self.is_borrowed_dyn_expr(*value)
                    {
                        let (owned, _) =
                            self.ensure_owned_dyn(*value, self.f.result, v, &mut out);
                        v = owned;
                    }
                    // PLAN-1145 T-02: the exit frees run BEFORE the return
                    // value is evaluated. A value read through a borrow of a
                    // freed buffer (`return copied[0].id` → `let e: &Rec =
                    // borrow_elem(&copied, 0); free(copied); return e.f_id`)
                    // is a use-after-free at the type level (E0502). Pin a
                    // non-bare value into its deterministic temp first, then
                    // free, then return the temp — the same order the scalar
                    // lane already enforces (PLAN-1015 exit frees).
                    let v = match self.facts.exit_frees.get(&(block.0, Some(si))) {
                        Some(frees) if !frees.is_empty() => {
                            let frees = frees.clone();
                            let v = if matches!(v, RExpr::Local(_)) {
                                v
                            } else {
                                let ty = self
                                    .view
                                    .resolve_use_ty(self.f.body.exprs[value.0 as usize].ty)
                                    .unwrap_or(Ty::I32);
                                let name = format!("e{}_rv", value.0);
                                out.push(RStmt::Let {
                                    name: name.clone(),
                                    ty,
                                    mutable: false,
                                    init: v,
                                });
                                RExpr::Local(name)
                            };
                            out.extend(self.free_stmts(&frees));
                            v
                        }
                        _ => v,
                    };
                    out.push(RStmt::Return { value: v });
                }
                hir::Stmt::Assign { place, value } => {
                    let p_pre = &self.f.body.places[place.0 as usize];
                    // PLAN-1116 (T-02): assigning one OWNED local from
                    // another (`x = y` on a record/list/owned text) is a
                    // MOVE in Rust — the source dies (the frontend's
                    // iterator-swap protocol relies on this: the terminal
                    // temp must not be freed after it moves into the
                    // active slot). Copy scalars/views keep plain reads.
                    let mut src_read = match &self.f.body.exprs[value.0 as usize].kind {
                        hir::ExprKind::ReadLocal { local }
                            if Some(*local)
                                != (match &p_pre.kind {
                                    hir::PlaceKind::Local => Some(p_pre.local),
                                    _ => None,
                                }) =>
                        {
                            Some(local.0)
                        }
                        _ => None,
                    };
                    let target_ty = match &p_pre.kind {
                        hir::PlaceKind::Local => self.local_ty(p_pre.local).ok(),
                        hir::PlaceKind::FieldPath(path) => self
                            .local_ty(p_pre.local)
                            .and_then(|ty| self.resolve_field_names(ty, path).map(|(_, fty)| fty))
                            .ok(),
                    };
                    let owned_place = matches!(target_ty, Some(Ty::StrOwned));
                    let v = if is_lit(self.f.body, *value) && owned_place {
                        self.owned_or_plain_child(*value, &mut out)?
                    } else {
                        self.expr(*value, &mut out)?
                    };
                    let value_ty = self
                        .view
                        .resolve_use_ty(self.f.body.exprs[value.0 as usize].ty)?;
                    let assign_str_param =
                        match &self.f.body.exprs[value.0 as usize].kind {
                            hir::ExprKind::ReadLocal { local: src } => {
                                self.is_borrowed_str_param(src.0)
                            }
                            _ => false,
                        };
                    let mut v = if owned_place && (matches!(value_ty, Ty::Str) || assign_str_param)
                    {
                        if assign_str_param {
                            src_read = None;
                        }
                        self.wrap(
                            *value,
                            RExpr::StrFn {
                                func: "a2x_str_to_owned".into(),
                                args: vec![v],
                            },
                        )
                    } else if let (Some(Ty::List(dst_i) | Ty::Array(dst_i)), Ty::List(src_i) | Ty::Array(src_i)) = (target_ty, value_ty) {
                        let dst_elem = self.view.list_elem(dst_i);
                        let src_elem = self.view.list_elem(src_i);
                        if matches!(dst_elem, Ok(Ty::StrOwned))
                            && matches!(src_elem, Ok(Ty::Dyn))
                        {
                            let tmp = format!("e{}_list_str", value.0);
                            out.push(RStmt::CollLet {
                                name: tmp.clone(),
                                ty_str: "A2xList<A2xStr>".to_string(),
                                mutable: false,
                                init: self.wrap(
                                    *value,
                                    RExpr::Call {
                                        func: "a2x_coll_list_dyn_to_str".to_string(),
                                        args: vec![RExpr::RefMut { inner: Box::new(v) }],
                                    },
                                ),
                            });
                            RExpr::Local(tmp)
                        } else if matches!(dst_elem, Ok(Ty::Dyn))
                            && matches!(src_elem, Ok(Ty::StrOwned))
                        {
                            let tmp = format!("e{}_list_dyn", value.0);
                            out.push(RStmt::CollLet {
                                name: tmp.clone(),
                                ty_str: "A2xList<A2xDyn>".to_string(),
                                mutable: false,
                                init: self.wrap(
                                    *value,
                                    RExpr::Call {
                                        func: "a2x_coll_list_str_to_dyn".to_string(),
                                        args: vec![RExpr::RefMut { inner: Box::new(v) }],
                                    },
                                ),
                            });
                            RExpr::Local(tmp)
                        } else {
                            v
                        }
                    } else {
                        v
                    };
                    if let Some(tty) = target_ty {
                        if matches!(tty, Ty::Dyn | Ty::Object(_)) {
                            let (v_next, dyn_shared) = self.ensure_owned_dyn(*value, tty, v, &mut out);
                            v = v_next;
                            if dyn_shared {
                                src_read = None;
                            }
                        }
                    }
                    if let Some(src) = src_read {
                        if self.should_clone_owned_local(src) {
                            if let Some(cloned) =
                                self.copy_for_live_source(*value, src, v.clone(), &mut out)
                            {
                                v = cloned;
                                src_read = None;
                            }
                        }
                    }
                    if let Some(tty @ (Ty::List(_) | Ty::Array(_))) = target_ty {
                        v = self.ensure_owned_list(*value, tty, v, &mut out)?;
                        if matches!(&v, RExpr::Local(n) if n.contains("_lc_")) {
                            src_read = None;
                        }
                    }
                    // PLAN-1116 (T-02): `tmp_val = take(state.field)` —
                    // the target temp becomes the state field's alias;
                    // mutations through it are written back after the
                    // mutating statement.
                    if let Some((state, field, variant)) = self.pending_project.take() {
                        if matches!(
                            &self.f.body.exprs[value.0 as usize].kind,
                            hir::ExprKind::VariantProject { .. }
                        ) && matches!(p_pre.kind, hir::PlaceKind::Local)
                        {
                            let target = self.local_name_of(p_pre.local);
                            self.state_temp_sources
                                .insert(target, (state, field, variant));
                        }
                    }
                    let p = &self.f.body.places[place.0 as usize];
                    match &p.kind {
                        hir::PlaceKind::Local => {
                            if let Some(old) = self.facts.replace_frees.get(&(block.0, si)) {
                                // PLAN-1360 T-03: a local that was previously
                                // moved out has no live previous value to free.
                                if !self.moved_locals.contains(&p.local.0) {
                                    let ty = self.local_ty(p.local).ok();
                                    let call = ty
                                        .and_then(|t| self.owned_kind_of_ty(t))
                                        .map(|k| self.free_call(k));
                                    // PLAN-1115 (T-03): no owned kind -> no free.
                                    if let Some(call) = call {
                                        out.push(RStmt::FreeSlot {
                                            name: self.local_name_of(p.local),
                                            call,
                                        });
                                    }
                                }
                                let _ = old;
                            }
                            let shared_lhs = self.shared_captures.contains(&p.local.0);
                            let name = self.local_name_of(p.local);
                            let value = if shared_lhs {
                                // PLAN-1363 review repair: even an inline RHS
                                // such as `!flag` or a bare `flag` holds a
                                // RefCell shared borrow through the assignment
                                // statement. Materialize every shared-cell RHS
                                // first so its borrow ends at the semicolon
                                // before `borrow_mut()` on the next line.
                                let seq = self.copy_seq;
                                self.copy_seq += 1;
                                let temp = format!("__a2x_shared_rhs_{seq}");
                                let ty_str = self
                                    .local_ty(p.local)
                                    .ok()
                                    .map(|ty| rust_ty_str(self.view, ty))
                                    .unwrap_or_default();
                                out.push(RStmt::CollLet {
                                    name: temp.clone(),
                                    ty_str,
                                    mutable: false,
                                    init: v,
                                });
                                RExpr::Local(temp)
                            } else {
                                v
                            };
                            out.push(RStmt::Assign {
                                // PLAN-1168 T-02 / PLAN-1363 V-05: a SHARED
                                // capture writes through the shared cell.
                                name: if shared_lhs {
                                    format!("*{name}.borrow_mut()")
                                } else {
                                    name
                                },
                                value,
                            });
                            // PLAN-1115 (T-03) / PLAN-1360 T-03: assigning a
                            // whole local revives a previously moved root AFTER
                            // RHS evaluation & old-value free check.
                            self.moved_locals.remove(&p.local.0);
                        }
                        hir::PlaceKind::FieldPath(path) => {
                            if self.moved_locals.contains(&p.local.0) {
                                return Err(A2xReject::unsupported_expr(format!(
                                    "use-after-move: the root `{}` moved at its `.move` site and cannot be field-assigned here",
                                    self.local_name_of(p.local),
                                )));
                            }
                            let base_ty = self.local_ty(p.local)?;
                            let (names, _) = self.resolve_field_names(base_ty, path)?;
                            out.push(RStmt::AssignField {
                                name: self.local_name_of(p.local),
                                path: names,
                                value: v,
                            });
                        }
                    }
                    if let Some(src) = src_read {
                        if let Ok(ty) = self.local_ty(hir::LocalId(src)) {
                            if self.owned_kind_of_ty(ty).is_some() {
                                self.moved_locals.insert(src);
                            }
                        }
                    }
                }
                hir::Stmt::If { cond, then, els } => {
                    let c = self.expr(*cond, &mut out)?;
                    // PLAN-1360 T-03: match AV ownership join semantics: any
                    // reaching non-exiting branch's move/unrecovered kill keeps
                    // the root dead at the join (UNION across reaching paths,
                    // ignoring paths that always exit early).
                    let saved = self.moved_locals.clone();
                    self.branch_locals.push(Default::default());
                    let t = self.block(*then);
                    self.branch_locals.pop();
                    let t = t?;
                    let then_kills = self.moved_locals.clone();
                    let then_exits =
                        ace_a2x_core::semantic_view::block_always_terminates(self.f.body, *then);
                    self.moved_locals = saved;
                    let mut else_exits = false;
                    let e = match els {
                        Some(eb) => {
                            self.branch_locals.push(Default::default());
                            let eb_res = self.block(*eb);
                            self.branch_locals.pop();
                            else_exits = ace_a2x_core::semantic_view::block_always_terminates(
                                self.f.body,
                                *eb,
                            );
                            Some(eb_res?)
                        }
                        None => None,
                    };
                    let merged: std::collections::HashSet<u32> = match (then_exits, else_exits) {
                        (true, false) => self.moved_locals.clone(),
                        (false, true) => then_kills,
                        _ => then_kills.union(&self.moved_locals).copied().collect(),
                    };
                    self.moved_locals = merged;
                    out.push(RStmt::If {
                        cond: c,
                        then: t,
                        els: e,
                    });
                }
                hir::Stmt::Loop {
                    id,
                    body: lb,
                    unwind,
                } => {
                    // PLAN-1036 (F35): lower the body with this loop on the
                    // stack so every `continue` into it carries the same
                    // back-edge poll.
                    self.loop_stack.push((*id, *lb));
                    // PLAN-1115 (T-03): a loop carrying an unwind spec is a
                    // PROTECTED region — fallible expressions inside
                    // intercept the language error into (kind, message).
                    let saved = self.protected.clone();
                    let prot_label = if let (true, Some(u)) = (self.lang_channel, unwind) {
                        let lbl = format!("'__prot_{}", id.0);
                        self.protected = Some((
                            self.local_name_of(u.kind),
                            self.local_name_of(u.message),
                            lbl.clone(),
                        ));
                        Some(lbl)
                    } else {
                        None
                    };
                    // PLAN-1053: a kill inside the loop body executes only
                    // if the body runs, so it must not escape past the
                    // header — restore the pre-loop set (kills before the
                    // loop stay in effect inside and after; real
                    // use-after-move is still refused by the frozen MIR
                    // ownership verification upstream).
                    let saved_moves = self.moved_locals.clone();
                    self.branch_locals.push(Default::default());
                    let lowered_body = self.block(*lb);
                    self.branch_locals.pop();
                    self.protected = saved;
                    self.loop_stack.pop();
                    let mut body_stmts = lowered_body?;
                    // back-edge: per-iteration scoped frees (recorded at the
                    // body block's fall-through) use the loop body's moved
                    // locals so values moved in this iteration are not freed,
                    // then restore pre-loop moved_locals before polling
                    // outer-scope survivors.
                    if let Some(frees) = self.facts.exit_frees.get(&(lb.0, None)) {
                        body_stmts.extend(self.free_stmts(frees));
                    }
                    self.moved_locals = saved_moves;
                    if !ace_a2x_core::semantic_view::block_always_terminates(self.f.body, *lb) {
                        body_stmts.push(self.back_edge_poll(*lb));
                    }
                    if let Some(lbl) = prot_label {
                        out.push(RStmt::LabeledLoop {
                            label: lbl,
                            body: body_stmts,
                        });
                    } else {
                        out.push(RStmt::Loop { body: body_stmts });
                    }
                }
                hir::Stmt::Break { .. } => {
                    if let Some(frees) = self.facts.exit_frees.get(&(block.0, Some(si))) {
                        out.extend(
                            self.free_stmts(frees)
                                .into_iter()
                                .filter(|s| !free_targets_error_slot(s)),
                        );
                    }
                    out.push(RStmt::Break);
                }
                hir::Stmt::Continue { target } => {
                    if let Some(frees) = self.facts.exit_frees.get(&(block.0, Some(si))) {
                        out.extend(
                            self.free_stmts(frees)
                                .into_iter()
                                .filter(|s| !free_targets_error_slot(s)),
                        );
                    }
                    // PLAN-1036 (F35): every `continue` IS a back edge — it
                    // pays the same 1-WU poll and cancel check the
                    // fall-through back edge pays, and its error path frees
                    // the same survivors.
                    let poll = self
                        .loop_stack
                        .iter()
                        .rev()
                        .find(|(id, _)| id == target)
                        .map(|(_, lb)| (*lb, self.back_edge_poll(*lb)))
                        .map(|(_, poll)| poll);
                    if let Some(poll) = poll {
                        out.push(poll);
                    }
                    out.push(RStmt::Continue);
                }
                hir::Stmt::Eval { value } => {
                    let v = self.expr(*value, &mut out)?;
                    if !matches!(v, RExpr::UnitExpr) {
                        out.push(RStmt::EvalExpr { expr: v });
                    }
                }
                hir::Stmt::Fail { value } => {
                    let owned_msg = self
                        .view
                        .resolve_use_ty(self.f.body.exprs[value.0 as usize].ty)
                        .map(|t| matches!(t, Ty::StrOwned))
                        .unwrap_or(false);
                    let v = if is_lit(self.f.body, *value) && owned_msg {
                        self.owned_or_plain_child(*value, &mut out)?
                    } else {
                        self.expr(*value, &mut out)?
                    };
                    // PLAN-1115 (T-03): the language error carries its
                    // message — inside a protected region the catch arm
                    // reads the (kind, message) locals directly (break's
                    // never type needs no value); outside, the frame's
                    // error slot carries it across the call boundary.
                    if let Some((kind, msg, label)) = self.protected.clone() {
                        out.push(RStmt::Assign {
                            name: kind.clone(),
                            value: RExpr::I32Lit(4),
                        });
                        out.push(RStmt::Assign {
                            name: msg.clone(),
                            value: v,
                        });
                        out.push(RStmt::LabeledBreak { label });
                        continue;
                    }
                    let frees = self
                        .facts
                        .exit_frees
                        .get(&(block.0, Some(si)))
                        .map(|fs| {
                            fs.iter()
                                .filter_map(|r| match r {
                                    FreeRef::Local(l) => {
                                        // PLAN-1116 (T-02): alias/moved
                                        // locals keep the same filter as
                                        // every other free schedule (a
                                        // state-field temp written back is
                                        // owned by the field now).
                                        if self.borrow_list_locals.contains(l)
                                            || self.moved_locals.contains(l)
                                        {
                                            return None;
                                        }
                                        self.local_ty(hir::LocalId(*l)).ok().and_then(|ty| {
                                            self.owned_kind_of_ty(ty).map(|k| {
                                                (
                                                    self.local_name_of(hir::LocalId(*l)),
                                                    self.free_call(k),
                                                )
                                            })
                                        })
                                    }
                                    FreeRef::Temp(e, kind) => {
                                        if self.borrowed_place_temps.contains(e) {
                                            return None;
                                        }
                                        Some((format!("e{}", e), self.free_call(*kind)))
                                    }
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    let frees: Vec<(String, String)> = frees;
                    // the message operand MOVED into the fail call — its
                    // own error-path free drops out of the wrap.
                    let msg_name = match &v {
                        RExpr::Local(n) => Some(n.clone()),
                        _ => None,
                    };
                    let frees = frees
                        .into_iter()
                        .filter(|(n, _)| Some(n) != msg_name.as_ref())
                        .collect();
                    // the language channel carries the message through
                    // the frame slot; the collections channel keeps the
                    // frozen arg-less shape.
                    let (func, args) = if self.lang_channel {
                        ("a2x_lang_fail".to_string(), vec![v])
                    } else {
                        ("a2x_coll_fail".to_string(), Vec::new())
                    };
                    out.push(RStmt::Return {
                        value: self.propagate(
                            RExpr::CollCall {
                                func,
                                turbo: None,
                                args,
                            },
                            frees,
                        ),
                    });
                }
                hir::Stmt::Drop { local } => {
                    // PLAN-1115 (T-05): explicit cleanup of an owned local
                    // — the verifier-scheduled free by the local's owned
                    // kind (the compiler-emitted form; programmatic bundles
                    // carry it).
                    let ty = self.local_ty(*local).ok();
                    if let Some(kind) = ty.and_then(|t| self.owned_kind_of_ty(t)) {
                        out.push(RStmt::FreeSlot {
                            name: self.local_name_of(*local),
                            call: self.free_call(kind),
                        });
                    }
                }
            }
            // PLAN-1116 (T-02): write back every generator state-field
            // temp this statement mutated through a `&mut` receiver (AV
            // aliases in place; A2R clones per field read).
            self.drain_state_writebacks(&mut out);
        }
        self.drain_state_writebacks(&mut out);
        Ok(out)
    }

    /// PLAN-1116 (T-02): emit `state.field = Some(temp)` for every state
    /// temp the current statement mutated; the temp's value now lives in
    /// the field (frees skip it, later field reads see the mutation).
    fn drain_state_writebacks(&mut self, out: &mut Vec<RStmt>) {
        if self.pending_writebacks.is_empty() {
            return;
        }
        let temps = std::mem::take(&mut self.pending_writebacks);
        for t in temps {
            let Some((state, field, variant)) = self.state_temp_sources.get(&t).cloned() else {
                continue;
            };
            out.push(RStmt::AssignField {
                name: state,
                path: vec![field],
                value: RExpr::VariantCtorExpr {
                    variant,
                    arm: "Some".into(),
                    payload: Some(Box::new(RExpr::Local(t.clone()))),
                },
            });
            if let Some(id) = self.local_id_of_name(&t) {
                self.moved_locals.insert(id);
            }
        }
    }

    /// PLAN-1116 (T-02): the HIR local id rendering to this name.
    fn local_id_of_name(&self, name: &str) -> Option<u32> {
        self.f
            .body
            .locals
            .iter()
            .enumerate()
            .find(|(i, _)| self.local_name_of(hir::LocalId(*i as u32)) == name)
            .map(|(i, _)| i as u32)
    }

    /// PLAN-1116 (T-02): whether `name` is the `&mut __ace_iter_*` state
    /// struct parameter of a generator next/close function.
    fn is_state_struct_local(&self, name: &str) -> bool {
        let Some(id) = self.local_id_of_name(name) else {
            return false;
        };
        let Some(decl) = self.f.body.locals.get(id as usize) else {
            return false;
        };
        if !matches!(decl.role, hir::LocalRole::Param) {
            return false;
        }
        self.view
            .resolve_use_ty(decl.ty)
            .ok()
            .and_then(|ty| match ty {
                Ty::Record(rec) => self.view.record(rec).map(|r| r.name.contains("__ace_iter")),
                _ => None,
            })
            .unwrap_or(false)
    }

    /// PLAN-1116 (T-02): the HIR initializer expression binding a local
    /// (`let x = e` / `x = e`), searched across the whole fn body (the
    /// synthesized generator unwrap temps bind in enclosing blocks).
    fn hir_local_binding(&self, local: hir::LocalId) -> Option<hir::ExprId> {
        for b in &self.f.body.blocks {
            for s in &b.stmts {
                match s {
                    hir::Stmt::Let { local: l, value } if *l == local => return Some(*value),
                    hir::Stmt::Assign { place, value } => {
                        let p = &self.f.body.places[place.0 as usize];
                        if matches!(p.kind, hir::PlaceKind::Local) && p.local == local {
                            return Some(*value);
                        }
                    }
                    _ => {}
                }
            }
        }
        None
    }

    /// PLAN-1116 (T-02): whether `value` reads one field of the generator
    /// state struct parameter (`&(state.field)` — the `__gen_r*`
    /// initializer shape), returning (state local name, field name).
    fn state_field_of_expr(&self, value: hir::ExprId) -> Option<(String, String)> {
        let hir::ExprKind::FieldGet { base, path } = &self.f.body.exprs[value.0 as usize].kind
        else {
            return None;
        };
        if path.len() != 1 {
            return None;
        }
        let hir::ExprKind::ReadLocal { local: bl } = &self.f.body.exprs[base.0 as usize].kind
        else {
            return None;
        };
        let state = self.local_name_of(*bl);
        if !self.is_state_struct_local(&state) {
            return None;
        }
        let base_ty = self.local_ty(*bl).ok()?;
        let (names, _) = self.resolve_field_names(base_ty, path).ok()?;
        if names.len() == 1 {
            Some((state, names[0].clone()))
        } else {
            None
        }
    }

    /// True when `e` denotes a persistent list place (not a fresh value/temp)
    /// that `place_ref` can borrow directly without materializing a clone.
    fn is_shared_place(&self, e: hir::ExprId) -> bool {
        match &self.f.body.exprs[e.0 as usize].kind {
            hir::ExprKind::ReadLocal { .. }
            | hir::ExprKind::FieldGet { .. }
            | hir::ExprKind::ListGet { .. } => true,
            hir::ExprKind::Call { callee, .. } => {
                matches!(self.view.global_accessor(callee.0 as usize), Some((_, false)))
            }
            _ => false,
        }
    }

    /// A reference to a local's value place (for &list / &mut list args).
    fn place_ref(
        &mut self,
        e: hir::ExprId,
        mut_: bool,
        out: &mut Vec<RStmt>,
    ) -> Result<RExpr, A2xReject> {
        let inner = match &self.f.body.exprs[e.0 as usize].kind {
            hir::ExprKind::Call { callee, .. }
                if matches!(self.view.global_accessor(callee.0 as usize), Some((_, false))) =>
            {
                let (sym, _) = self
                    .view
                    .global_accessor(callee.0 as usize)
                    .expect("checked global accessor");
                self.borrowed_place_temps.insert(e.0);
                let name = crate::lower::global_static_name(&sym);
                return Ok(if mut_ {
                    RExpr::GlobalPlace { name }
                } else {
                    RExpr::GlobalRead {
                        name,
                        owned_clone: false,
                        list_clone: false,
                        record_read: true,
                    }
                });
            }
            hir::ExprKind::ReadLocal { local } => {
                if self.moved_locals.contains(&local.0) {
                    return Err(A2xReject::unsupported_expr(format!(
                        "use-after-move: the root `{}` moved at its binding site and is dead here (read at {}..{})",
                        self.local_name_of(*local),
                        self.f.body.exprs[e.0 as usize].span.start,
                        self.f.body.exprs[e.0 as usize].span.end
                    )));
                }
                let n = self.local_name_of(*local);
                // PLAN-1116 (T-02): a mutation through a generator
                // state-field temp must be written back to its field
                // after the current statement (AV aliases in place).
                if mut_ && self.state_temp_sources.contains_key(&n) {
                    self.pending_writebacks.push(n.clone());
                }
                // PLAN-946: a `&'a mut A2xList` param place passes the name
                // bare (Rust reborrows at the argument position).
                // PLAN-1115 (T-02): an ALIAS binding (a `&mut A2xList`
                // local) passes bare too — Rust reborrows/derefs at the
                // operand position for both & and &mut consumers.
                if self.shared_list_params.contains(&n)
                    || self.borrow_list_locals.contains(&local.0)
                {
                    return Ok(RExpr::Local(n));
                }
                RExpr::Local(n)
            }
            // PLAN-1115 (T-05): a record-FIELD place base (`r.xs[...]`) —
            // borrow the field path into the base's storage.
            hir::ExprKind::FieldGet { base, path } => {
                let b = self.expr(*base, out)?;
                let base_ty = self
                    .view
                    .resolve_use_ty(self.f.body.exprs[base.0 as usize].ty)?;
                let (names, _) = self.resolve_field_names(base_ty, path)?;
                let inner = RExpr::FieldPath {
                    base: Box::new(b),
                    path: names,
                };
                return Ok(if mut_ {
                    RExpr::RefMut {
                        inner: Box::new(inner),
                    }
                } else {
                    RExpr::Ref {
                        inner: Box::new(inner),
                    }
                });
            }
            // PLAN-1054 T-10: an owned-element read (`chunks.get(i)`) used as
            // the operand of an outer list operation materializes the
            // runtime's checked borrow view — the exact same
            // `a2x_coll_list_borrow_elem` contract as a standalone owned
            // element read — and the operand receives a reference to that
            // temp. Only the shared borrow exists: a nested element cannot
            // be mutated through the view (the source discipline already
            // routes mutation through `remove`/push-back).
            hir::ExprKind::ListGet { list, index } => {
                // PLAN-1168 T-03 (review repair): a NON-place list operand —
                // a call result (`xs.filter(p)[0]`) or any materialized
                // value — is indexed through an owned temp. Reading a temp
                // is legal; write-through is impossible through a temporary
                // (AV's value semantics are the same).
                let l = if self.is_shared_place(*list) {
                    self.place_ref(*list, false, out)?
                } else {
                    let temp = self.expr(*list, out)?;
                    RExpr::Ref {
                        inner: Box::new(temp),
                    }
                };
                let i = self.expr(*index, out)?;
                let elem = self.list_elem_of(*list)?;
                let call = RExpr::CollCall {
                    func: "a2x_coll_list_borrow_elem".into(),
                    turbo: None,
                    args: vec![l, i],
                };
                let name = format!("e{}", e.0);
                out.push(RStmt::CollLet {
                    name: name.clone(),
                    ty_str: format!("&{}", rust_ty_str(self.view, elem)),
                    mutable: false,
                    init: self.wrap(e, call),
                });
                if mut_ {
                    return Err(A2xReject::unsupported_expr(
                        "nested list element is immutable through a borrow view; take it out with `remove`, mutate, and push back",
                    ));
                }
                return Ok(RExpr::Ref {
                    inner: Box::new(RExpr::Local(name)),
                });
            }
            _ => {
                // PLAN-1168 T-04: a VALUE of list type (a call result, a
                // list literal, a CT-produced value) is materialized for a
                // READ; a write through a temporary would be lost, so only
                // the shared-place form is admitted here.
                if !mut_
                    && matches!(
                        self.view.resolve_use_ty(self.f.body.exprs[e.0 as usize].ty),
                        Ok(Ty::List(_) | Ty::Array(_))
                    )
                {
                    let temp = self.expr(e, out)?;
                    return Ok(RExpr::Ref {
                        inner: Box::new(temp),
                    });
                }
                // PLAN-1168 T-03: name the offending operand span so a
                // corpus row can be traced to its source construct.
                let span = self.f.body.exprs[e.0 as usize].span;
                return Err(A2xReject::unsupported_expr(format!(
                    "list operand must be a whole-local read (operand at {}..{})",
                    span.start, span.end
                )));
            }
        };
        Ok(if mut_ {
            RExpr::RefMut {
                inner: Box::new(inner),
            }
        } else {
            RExpr::Ref {
                inner: Box::new(inner),
            }
        })
    }

    /// PLAN-1145 T-02: deep-copy an owned value whose source binding stays
    /// live (a second argument / later read). Returns `None` when the type
    /// has no copy helper on this lane — the caller then keeps the plain
    /// read (and the existing move bookkeeping applies).
    fn copy_for_live_source(
        &mut self,
        id: hir::ExprId,
        local: u32,
        v: RExpr,
        out: &mut Vec<RStmt>,
    ) -> Option<RExpr> {
        let ty = self.local_ty(hir::LocalId(local)).ok()?;
        if self.ty_contains_extern_handle(ty) {
            return None;
        }
        let call = match ty {
            Ty::Record(r) => {
                let rec = self.view.record(r)?;
                if !self.clones.contains(&r) {
                    self.clones.push(r);
                }
                let arg = if self.is_borrowed_record_param(local) {
                    v
                } else {
                    RExpr::Ref { inner: Box::new(v) }
                };
                RExpr::StrFn {
                    func: format!("a2x_coll_clone_{}", rust_record_name(&rec.name)),
                    args: vec![arg],
                }
            }
            Ty::Variant(vid) => {
                let var = self.view.variant(vid)?;
                RExpr::Call {
                    func: format!("a2x_coll_clone_{}", rust_variant_name(&var.name)),
                    args: vec![RExpr::Ref { inner: Box::new(v) }],
                }
            }
            Ty::List(list_id) | Ty::Array(list_id) => {
                if self.lang_channel {
                    let arg = if self.alias_list_local_id(local) {
                        v
                    } else {
                        RExpr::Ref { inner: Box::new(v) }
                    };
                    let seq = self.copy_seq;
                    self.copy_seq += 1;
                    let name = format!("e{}_cp_{}", id.0, seq);
                    out.push(RStmt::CollLet {
                        name: name.clone(),
                        ty_str: rust_ty_str(self.view, ty),
                        mutable: true,
                        init: RExpr::PlainCall {
                            func: "a2x_coll_list_alias".into(),
                            args: vec![arg],
                        },
                    });
                    return Some(RExpr::Local(name));
                }
                let elem = self.view.list_elem(list_id).ok()?;
                let arg = if self.alias_list_local_id(local) {
                    v
                } else {
                    RExpr::Ref { inner: Box::new(v) }
                };
                RExpr::CollCall {
                    func: "a2x_coll_list_clone".into(),
                    turbo: Some(rust_ty_str(self.view, elem)),
                    args: vec![arg],
                }
            }
            Ty::Dyn | Ty::Object(_) => RExpr::Call {
                func: "a2x_dyn_share".into(),
                args: vec![RExpr::Ref {
                    inner: Box::new(v),
                }],
            },
            Ty::StrOwned => {
                let is_view = self.f.body.locals.get(local as usize).is_some_and(|d| {
                    matches!(d.role, hir::LocalRole::Param | hir::LocalRole::Capture)
                        && !matches!(d.param_mode, hir::ParamMode::MoveOwn)
                });
                let arg = if is_view {
                    v
                } else {
                    RExpr::AsStr {
                        val: Box::new(v),
                        owned: true,
                    }
                };
                RExpr::StrFn {
                    func: "a2x_str_clone".into(),
                    args: vec![arg],
                }
            }
            _ => return None,
        };
        let seq = self.copy_seq;
        self.copy_seq += 1;
        let name = format!("e{}_cp_{}", id.0, seq);
        out.push(RStmt::CollLet {
            name: name.clone(),
            ty_str: rust_ty_str(self.view, ty),
            mutable: matches!(ty, Ty::List(_) | Ty::Array(_)),
            init: self.wrap(id, call),
        });
        Some(RExpr::Local(name))
    }

    /// PLAN-1168 T-03: the frame-local a view local borrows from — the
    /// initializer of `let v = s.view` / `s.sub(..)` / a text slice, when that
    /// initializer is a borrow of a local.
    fn let_view_root(&self, local: hir::LocalId) -> Option<hir::LocalId> {
        for block in &self.f.body.blocks {
            for stmt in &block.stmts {
                let hir::Stmt::Let {
                    local: bound,
                    value,
                } = stmt
                else {
                    continue;
                };
                if *bound != local {
                    continue;
                }
                let operand = match &self.f.body.exprs[value.0 as usize].kind {
                    hir::ExprKind::TextToBorrowed { operand } => Some(*operand),
                    hir::ExprKind::TextSlice { operand, .. } => Some(*operand),
                    hir::ExprKind::BorrowView { base } => Some(*base),
                    _ => None,
                }?;
                if let hir::ExprKind::ReadLocal { local: root } =
                    &self.f.body.exprs[operand.0 as usize].kind
                {
                    return Some(*root);
                }
                return None;
            }
        }
        None
    }
    /// Whether an expression node produces an owned value that the facts
    /// model as a pending temp (mirrors `Walker::temp_kind`).
    fn temp_kind_of(&self, e: &hir::Expr) -> Option<OwnedKind> {
        match &e.kind {
            hir::ExprKind::TextConcat { .. }
            | hir::ExprKind::TextClone { .. }
            | hir::ExprKind::TextToOwned { .. } => Some(OwnedKind::Str),
            hir::ExprKind::ListNew { .. } | hir::ExprKind::ArrayNew { .. } => Some(OwnedKind::List),
            _ => self.owned_kind_of_expr_ty(e),
        }
    }

    fn owned_kind_of_expr_ty(&self, e: &hir::Expr) -> Option<OwnedKind> {
        self.view
            .resolve_use_ty(e.ty)
            .ok()
            .and_then(|t| self.owned_kind_of_ty(t))
    }

    /// Emit one expression; fallible/owned nodes materialize as named
    /// temps (`e<expr-id>`) so the verifier's free schedule can address
    /// them. `out` receives the side statements in evaluation order.
    fn expr(&mut self, id: hir::ExprId, out: &mut Vec<RStmt>) -> Result<RExpr, A2xReject> {
        let e = self
            .f
            .body
            .exprs
            .get(id.0 as usize)
            .ok_or_else(|| A2xReject::new("a2x.internal", "expr index out of range"))?;
        let kind = e.kind.clone();
        match kind {
            hir::ExprKind::ReadLocal { local } => {
                if self.moved_locals.contains(&local.0) {
                    return Err(A2xReject::unsupported_expr(format!(
                        "use-after-move: the root `{}` moved at its `.move` site and is dead here (read at {}..{})",
                        self.local_name_of(local),
                        e.span.start,
                        e.span.end
                    )));
                }
                // PLAN-1168 T-02 / PLAN-1363 V-05: a SHARED (var-cell)
                // binding is an `Rc<RefCell<T>>`; every read observes the
                // same cell through a short immutable borrow.
                let name = self.local_name_of(local);
                if self.shared_captures.contains(&local.0) {
                    return Ok(RExpr::Local(format!("*{name}.borrow()")));
                }
                Ok(RExpr::Local(name))
            }
            hir::ExprKind::Constant { value } => Ok(RExpr::I32Lit(value)), // PLAN-1115 (T-02): the zero-width unit value — the return
            // operand of a Unit-result function on the ordinary face.
            hir::ExprKind::Unit => Ok(RExpr::UnitExpr),
            // PLAN-972 (T-03): typed numeric constants ride the shared
            // numeric-surface literal forms in the collections family too
            // (the typed binops already ride the num_bin matrix above).
            hir::ExprKind::NumericConst { ty: bty, bits } => crate::lower::num_lit(bty, bits),
            // PLAN-972 (T-03): the 961 conversion matrix rides the
            // collections family as well (conv helper keyed on the
            // operand's builtin type; identity casts pass through).
            hir::ExprKind::Cast { operand, to } => {
                let o = self.expr(operand, out)?;
                let from = root_ty_of(self, operand)?;
                let from_b = crate::lower::ty_builtin(from).ok_or_else(|| {
                    A2xReject::unsupported_type(format!(
                        "cast source {from:?} is not a numeric builtin"
                    ))
                })?;
                if from_b == to {
                    return Ok(o);
                }
                // PLAN-1168 T-03: the language channel carries the checked
                // u64 -> i32 narrowing (AV traps int-overflow outside the
                // range); the shared 961 matrix stays frozen.
                if self.lang_channel
                    && from_b == hir::BuiltinType::U64
                    && to == hir::BuiltinType::I32
                {
                    return Ok(RExpr::Checked {
                        func: "a2x_lang_u64_i32",
                        args: vec![o],
                    });
                }
                let func = crate::lower::conv_helper(from_b, to)?;
                Ok(RExpr::Checked {
                    func,
                    args: vec![o],
                })
            }
            // PLAN-972 (T-03): capture-free closure values — the literal is
            // a `move` closure over the (already emitted) body fn.
            // PLAN-1115 (T-02): capturing closures ride the same shape —
            // each CaptureBinding becomes the body fn's LEADING argument
            // (the body declares matching Capture-role locals as leading
            // params). Move = by-value transfer (the Rust `move` closure
            // owns it); Borrow = copy/view of the IMMUTABLE source (exact
            // for the Copy-scalar and borrowed-str view domain; owned
            // borrows stay the named closure-env debt); Shared (var cell
            // write-through) stays the named closure-env debt.
            hir::ExprKind::CreateClosure { callee, captures } => {
                let f = self.view.fn_by_def(callee.0 as usize).ok_or_else(|| {
                    A2xReject::new("a2x.internal", "closure callee def not in view")
                })?;
                let mut env_args: Vec<RExpr> = Vec::new();
                for c in &captures {
                    match c.mode {
                        hir::CaptureMode::Move => {
                            let ty = self.local_ty(c.local)?;
                            if matches!(ty, Ty::Dyn | Ty::Object(_) | Ty::Nil) {
                                let cap_name = format!("__cap_dyn_{}_{}", id.0, env_args.len());
                                let src_name = self.local_name_of(c.local);
                                out.push(RStmt::CollLet {
                                    name: cap_name.clone(),
                                    ty_str: "A2xDyn".into(),
                                    mutable: false,
                                    init: self.wrap(
                                        id,
                                        RExpr::Call {
                                            func: "a2x_dyn_share".into(),
                                            args: vec![RExpr::Ref {
                                                inner: Box::new(RExpr::Local(src_name)),
                                            }],
                                        },
                                    ),
                                });
                                env_args.push(RExpr::Call {
                                    func: "a2x_dyn_share".into(),
                                    args: vec![RExpr::Ref {
                                        inner: Box::new(RExpr::Local(cap_name)),
                                    }],
                                });
                            } else if matches!(ty, Ty::Str | Ty::StrOwned) {
                                // Capture params render as `&'a str` (`ParamMode::View`),
                                // so `move` promotes views/clones live locals into an
                                // owned `A2xStr` captured inside the `move` closure
                                // and passed to each `FnMut` invocation as `.as_str()`.
                                let cap_name = format!("__cap_str_{}_{}", id.0, env_args.len());
                                let src_name = self.local_name_of(c.local);
                                let is_view = matches!(ty, Ty::Str)
                                    || self.f.body.locals.get(c.local.0 as usize).is_some_and(|d| {
                                        matches!(
                                            d.role,
                                            hir::LocalRole::Param | hir::LocalRole::Capture
                                        ) && !matches!(d.param_mode, hir::ParamMode::MoveOwn)
                                    });
                                let init = if is_view {
                                    self.wrap(
                                        id,
                                        RExpr::StrFn {
                                            func: "a2x_str_to_owned".into(),
                                            args: vec![RExpr::Local(src_name)],
                                        },
                                    )
                                } else if self.should_clone_owned_local(c.local.0) {
                                    self.wrap(
                                        id,
                                        RExpr::StrFn {
                                            func: "a2x_str_clone".into(),
                                            args: vec![RExpr::AsStr {
                                                val: Box::new(RExpr::Local(src_name)),
                                                owned: true,
                                            }],
                                        },
                                    )
                                } else {
                                    self.moved_locals.insert(c.local.0);
                                    RExpr::Local(src_name)
                                };
                                out.push(RStmt::CollLet {
                                    name: cap_name.clone(),
                                    ty_str: "A2xStr".into(),
                                    mutable: false,
                                    init,
                                });
                                env_args.push(RExpr::AsStr {
                                    val: Box::new(RExpr::Local(cap_name)),
                                    owned: true,
                                });
                            } else {
                                env_args.push(RExpr::Local(self.local_name_of(c.local)));
                            }
                        }
                        hir::CaptureMode::Borrow => {
                            let ty = self.local_ty(c.local)?;
                            match ty {
                                Ty::I32
                                | Ty::I8
                                | Ty::U8
                                | Ty::U32
                                | Ty::I64
                                | Ty::U64
                                | Ty::F32
                                | Ty::F64
                                | Ty::Bool
                                | Ty::Char
                                | Ty::Str => {
                                    env_args.push(RExpr::Local(self.local_name_of(c.local)));
                                }
                                other => {
                                    return Err(A2xReject::unsupported_op(format!(
                                        "borrow capture of `{}` awaits the closure-env unit \
                                         (PLAN-1115 debt: immutable Copy/str-view domain only)",
                                        other.as_str()
                                    )));
                                }
                            }
                        }
                        hir::CaptureMode::Shared => {
                            // PLAN-1168 T-02 / PLAN-1363 V-05: the var-cell
                            // write-through. The body's Capture param is an
                            // `Rc<RefCell<T>>`; every closure owner receives
                            // its own `Rc::clone`, so a writer and a reader
                            // (or two writers) can be live at the same time
                            // and observe one state.
                            let ty = self.local_ty(c.local)?;
                            if !matches!(
                                ty,
                                Ty::I32
                                    | Ty::I8
                                    | Ty::U8
                                    | Ty::U32
                                    | Ty::I64
                                    | Ty::U64
                                    | Ty::F32
                                    | Ty::F64
                                    | Ty::Bool
                                    | Ty::Char
                            ) {
                                return Err(A2xReject::unsupported_op(format!(
                                    "shared (var-cell write-through) capture of `{}` is outside the scalar cell domain",
                                    ty.as_str()
                                )));
                            }
                            let name = self.local_name_of(c.local);
                            // Clone the Rc handle OUTSIDE the move closure.
                            // Mentioning `name.clone()` inside the literal
                            // would make the `move ||` capture the original
                            // binding by value and consume it before the next
                            // sibling closure is created.
                            let temp = format!("__cap_rc_{}_{}", id.0, env_args.len());
                            out.push(RStmt::CollLet {
                                name: temp.clone(),
                                ty_str: format!(
                                    "std::rc::Rc<std::cell::RefCell<{}>>",
                                    rust_ty_str(self.view, ty)
                                ),
                                mutable: false,
                                init: RExpr::Local(format!("{name}.clone()")),
                            });
                            // The move closure owns `temp`; each invocation
                            // lends a fresh Rc handle to the body. Passing
                            // `temp` bare would move it out on the first call
                            // and make the closure FnOnce instead of Fn.
                            let arg = RExpr::Local(format!("{temp}.clone()"));
                            env_args.push(arg);
                        }
                    }
                }
                let func = crate::lower::rust_fn_name(f.source_name);
                // PLAN-1145 T-02: the literal's declared parameter is the
                // CALLER-facing (owned) type; the forwarded argument is
                // mode-legalized to the body fn's parameter mode. A View
                // text/record/list parameter renders as `&'a str` / `&'a R`
                // / `&'a mut A2xList` in the body signature, so the literal
                // must borrow (or `.as_str()` on an owned value) instead of
                // forwarding the bare binding — which produced
                // `expected &str, found A2xStr` in the generated Rust.
                let mut params: Vec<(String, String)> = Vec::new();
                let mut args: Vec<RExpr> = env_args;
                for (i, p) in f.params.iter().enumerate() {
                    let name = format!("p{}", i);
                    let ty = p.ty;
                    let mut decl = rust_ty_str(self.view, ty);
                    let arg = match (p.mode, ty) {
                        (hir::ParamMode::MoveOwn, _) => RExpr::Local(name.clone()),
                        (_, Ty::StrOwned) => RExpr::AsStr {
                            val: Box::new(RExpr::Local(name.clone())),
                            owned: true,
                        },
                        (_, Ty::Str) => RExpr::Local(name.clone()),
                        (hir::ParamMode::View, Ty::Record(_)) => RExpr::Ref {
                            inner: Box::new(RExpr::Local(name.clone())),
                        },
                        (hir::ParamMode::MutBorrow, Ty::Record(_))
                        | (hir::ParamMode::View, Ty::List(_) | Ty::Array(_)) => {
                            decl = format!("mut {}", decl);
                            RExpr::RefMut {
                                inner: Box::new(RExpr::Local(name.clone())),
                            }
                        }
                        _ => RExpr::Local(name.clone()),
                    };
                    params.push((name, decl));
                    args.push(arg);
                }
                Ok(RExpr::ClosureLit(Box::new(crate::lower::ClosureLitData {
                    func,
                    params,
                    args,
                })))
            }
            // PLAN-972 (T-03): the char expression surface (scalar-indexed
            // codepoints; invalid scalars are the typed trap).
            hir::ExprKind::CharLit { scalar } => {
                let c = char::from_u32(scalar).ok_or_else(|| {
                    A2xReject::new("a2x.internal", "invalid scalar in checked CharLit")
                })?;
                Ok(RExpr::CharLit(c))
            }
            hir::ExprKind::CharToCodepoint { operand } => {
                let o = self.expr(operand, out)?;
                Ok(RExpr::CharToI32 { inner: Box::new(o) })
            }
            hir::ExprKind::CharFromCodepoint { operand } => {
                let o = self.expr(operand, out)?;
                self.checked_temp_ty("a2x_char_from_codepoint", vec![o], id, out, Ty::Char)
            }
            // PLAN-975 B1: `c.to(Str)` — char materialized as a fresh
            // owned 1-scalar Str (the shared decode/parse primitive).
            hir::ExprKind::TextFromChar { operand } => {
                let o = self.expr(operand, out)?;
                self.checked_temp_ty("a2x_str_from_char", vec![o], id, out, Ty::StrOwned)
            }
            // PLAN-972 (T-03): the scalar-indexed text expression surface
            // (the shared runtime helpers; slices stay borrowed views).
            hir::ExprKind::TextLenBytes { operand } => {
                let o = self.operand_str_view(operand, out)?;
                self.checked_temp("a2x_str_len_bytes", vec![o], id, out)
            }
            hir::ExprKind::TextCharAt { operand, index } => {
                let o = self.operand_str_view(operand, out)?;
                let i = self.expr(index, out)?;
                self.checked_temp_ty("a2x_str_char_at", vec![o, i], id, out, Ty::Char)
            }
            hir::ExprKind::TextSlice {
                operand,
                start,
                end,
            } => {
                let o = self.operand_str_view(operand, out)?;
                let a = self.expr(start, out)?;
                let b = self.expr(end, out)?;
                self.checked_temp_ty("a2x_str_slice", vec![o, a, b], id, out, Ty::Str)
            }
            hir::ExprKind::TextToOwned { operand } => {
                let o = self.operand_str_view(operand, out)?;
                self.checked_temp_ty("a2x_str_to_owned", vec![o], id, out, Ty::StrOwned)
            }
            hir::ExprKind::TextConcat { lhs, rhs } => {
                let l = self.operand_str_view(lhs, out)?;
                let r = self.operand_str_view(rhs, out)?;
                self.checked_temp_ty("a2x_str_concat", vec![l, r], id, out, Ty::StrOwned)
            }
            hir::ExprKind::TextClone { operand } => {
                let o = self.operand_str_view(operand, out)?;
                self.checked_temp_ty("a2x_str_clone", vec![o], id, out, Ty::StrOwned)
            }
            // PLAN-972 (T-03): indirect call through the closure value.
            hir::ExprKind::CallClosure { callee, eval_args } => {
                let callee_ty = self
                    .view
                    .resolve_use_ty(self.f.body.exprs[callee.0 as usize].ty)
                    .ok();
                let closure_param_tys: Vec<Option<Ty>> = match callee_ty {
                    Some(Ty::Closure(idx)) => self
                        .view
                        .closure_sig(idx)
                        .map(|sig| {
                            sig.params
                                .iter()
                                .map(|t| self.view.resolve_use_ty(*t).ok())
                                .collect()
                        })
                        .unwrap_or_default(),
                    _ => Vec::new(),
                };
                let f = self.expr(callee, out)?;
                let mut args = Vec::with_capacity(eval_args.len());
                for (idx, a) in eval_args.into_iter().enumerate() {
                    let param_ty = closure_param_tys.get(idx).and_then(|t| *t);
                    if matches!(param_ty, Some(Ty::StrOwned)) {
                        let is_lit = matches!(
                            self.f.body.exprs[a.0 as usize].kind,
                            hir::ExprKind::StrLit { .. }
                        );
                        let arg_ty = self
                            .view
                            .resolve_use_ty(self.f.body.exprs[a.0 as usize].ty)
                            .ok();
                        if is_lit {
                            args.push(self.owned_or_plain_child(a, out)?);
                            continue;
                        } else if self.text_operand_is_view(a) || matches!(arg_ty, Some(Ty::Str)) {
                            let raw = self.expr(a, out)?;
                            let seq = self.copy_seq;
                            self.copy_seq += 1;
                            let name = format!("e{}_own_{}", a.0, seq);
                            out.push(RStmt::CollLet {
                                name: name.clone(),
                                ty_str: "A2xStr".into(),
                                mutable: false,
                                init: self.wrap(
                                    a,
                                    RExpr::StrFn {
                                        func: "a2x_str_to_owned".into(),
                                        args: vec![raw],
                                    },
                                ),
                            });
                            args.push(RExpr::Local(name));
                            continue;
                        }
                    }
                    let v = self.expr(a, out)?;
                    // PLAN-1145 T-02: an indirect call has no declared
                    // parameter modes; a closure's by-value record param
                    // would MOVE the caller's item, which a later
                    // `push(item)` still uses (filter builds the output
                    // from the same binding). Copy when the local is read
                    // again later.
                    let cloned = match &self.f.body.exprs[a.0 as usize].kind {
                        hir::ExprKind::ReadLocal { local } => {
                            let local = local.0;
                            self.copy_for_live_source(id, local, v.clone(), out)
                        }
                        _ => None,
                    };
                    args.push(cloned.unwrap_or(v));
                }
                // PLAN-1145 T-02: an indirect call is fallible and may
                // raise the language-level failure from INSIDE the closure
                // body (`(n) => { fail("x") }`). Inside a protected region
                // it must ride the same intercept as every other fallible
                // call — otherwise the caller's `catch` never runs and the
                // trap escapes to the top (`trap:LangError`).
                let call = RExpr::IndirectCall {
                    func: Box::new(f),
                    args,
                };
                Ok(if self.protected.is_some() {
                    self.wrap(id, call)
                } else {
                    call
                })
            }
            hir::ExprKind::Binary { op, lhs, rhs, .. } => {
                let lt = self
                    .view
                    .resolve_use_ty(self.f.body.exprs[lhs.0 as usize].ty)?;
                if matches!(op, hir::BinOp::Eq | hir::BinOp::Ne) && lt.is_text() {
                    let l = self.operand_str_view(lhs, out)?;
                    let r = self.operand_str_view(rhs, out)?;
                    return Ok(RExpr::StrCmp {
                        eq: matches!(op, hir::BinOp::Eq),
                        lhs: Box::new(l),
                        rhs: Box::new(r),
                    });
                }
                // PLAN-1115 (T-03): dynamic-family equality (nil, dyn and
                // object operands) — the shared tagged comparator.
                if matches!(op, hir::BinOp::Eq | hir::BinOp::Ne)
                    && matches!(lt, Ty::Dyn | Ty::Nil | Ty::Object(_))
                {
                    let l = self.expr(lhs, out)?;
                    let r = self.expr(rhs, out)?;
                    let eq = matches!(op, hir::BinOp::Eq);
                    let call = RExpr::PlainCall {
                        func: "a2x_dyn_eq".into(),
                        args: vec![
                            RExpr::Ref { inner: Box::new(l) },
                            RExpr::Ref { inner: Box::new(r) },
                        ],
                    };
                    return if eq {
                        self.coll_temp_plain(id, "bool".into(), call, out)
                    } else {
                        self.coll_temp_plain(id, "bool".into(), RExpr::Not(Box::new(call)), out)
                    };
                }
                let l = self.expr(lhs, out)?;
                let r = self.expr(rhs, out)?;
                match op {
                    hir::BinOp::AddI32 => self.checked_temp("a2x_add", vec![l, r], id, out),
                    hir::BinOp::SubI32 => self.checked_temp("a2x_sub", vec![l, r], id, out),
                    hir::BinOp::MulI32 => self.checked_temp("a2x_mul", vec![l, r], id, out),
                    hir::BinOp::DivI32 => self.checked_temp("a2x_div", vec![l, r], id, out),
                    hir::BinOp::RemI32 => self.checked_temp("a2x_rem", vec![l, r], id, out),
                    hir::BinOp::LtI32 => Ok(RExpr::Cmp {
                        op: CmpOp::Lt,
                        lhs: Box::new(l),
                        rhs: Box::new(r),
                    }),
                    hir::BinOp::LeI32 => Ok(RExpr::Cmp {
                        op: CmpOp::Le,
                        lhs: Box::new(l),
                        rhs: Box::new(r),
                    }),
                    hir::BinOp::GtI32 => Ok(RExpr::Cmp {
                        op: CmpOp::Gt,
                        lhs: Box::new(l),
                        rhs: Box::new(r),
                    }),
                    hir::BinOp::GeI32 => Ok(RExpr::Cmp {
                        op: CmpOp::Ge,
                        lhs: Box::new(l),
                        rhs: Box::new(r),
                    }),
                    hir::BinOp::Eq => Ok(RExpr::Cmp {
                        op: CmpOp::Eq,
                        lhs: Box::new(l),
                        rhs: Box::new(r),
                    }),
                    hir::BinOp::Ne => Ok(RExpr::Cmp {
                        op: CmpOp::Ne,
                        lhs: Box::new(l),
                        rhs: Box::new(r),
                    }),
                    // PLAN-961: typed numeric ops ride the shared
                    // num_bin matrix (checked helpers / native compares).
                    hir::BinOp::Num { op, ty } => {
                        let (v, _) = crate::lower::num_bin_expr(op, ty, l, r)?;
                        Ok(v)
                    }
                }
            }
            other_kind => self.expr_rest(id, e, other_kind, out),
        }
    }

    fn checked_temp(
        &self,
        func: &'static str,
        args: Vec<RExpr>,
        id: hir::ExprId,
        out: &mut Vec<RStmt>,
    ) -> Result<RExpr, A2xReject> {
        self.checked_temp_ty(func, args, id, out, Ty::I32)
    }

    /// PLAN-972 (T-03): typed checked helpers declare their temp with the
    /// helper's REAL result type (the i32 ops keep Ty::I32; the 961 typed
    /// matrix ops pass their builtin result type — never a hard-coded i32).
    fn checked_temp_ty(
        &self,
        func: &'static str,
        args: Vec<RExpr>,
        id: hir::ExprId,
        out: &mut Vec<RStmt>,
        ty: Ty,
    ) -> Result<RExpr, A2xReject> {
        let name = format!("e{}", id.0);
        let m = self.temp_needs_mut(id);
        out.push(RStmt::CollLet {
            name: name.clone(),
            ty_str: rust_ty_str(self.view, ty).to_string(),
            mutable: m,
            init: self.wrap(id, RExpr::Checked { func, args }),
        });
        Ok(RExpr::Local(name))
    }

    /// Whether a LOCAL appears in any free schedule (its binding needs
    /// `mut` for the explicit free, independent of source mutability).
    fn local_needs_mut(&self, local: u32) -> bool {
        self.freed_locals.contains(&local)
            || self
                .locals
                .get(local as usize)
                .map(|l| l.mutable)
                .unwrap_or(false)
    }

    /// An error-path free needs a mutable temp binding.
    fn temp_needs_mut(&self, id: hir::ExprId) -> bool {
        self.freed_temps.contains(&id.0)
    }

    /// Emit an infallible value into a typed temp (no Wrap).
    fn coll_temp_plain(
        &self,
        id: hir::ExprId,
        ty_str: String,
        value: RExpr,
        out: &mut Vec<RStmt>,
    ) -> Result<RExpr, A2xReject> {
        let name = format!("e{}", id.0);
        // PLAN-1115 (T-05): closure-typed temps infer at their binding
        // (`impl Trait` is not a binding type). PLAN-1168 T-02: a closure
        // temp is called through a mutable binding (`impl FnMut`).
        let closure = ty_str.starts_with("impl Fn");
        let ty_str = if closure { String::new() } else { ty_str };
        let m = self.temp_needs_mut(id) || closure;
        out.push(RStmt::CollLet {
            name: name.clone(),
            ty_str,
            mutable: m,
            init: value,
        });
        Ok(RExpr::Local(name))
    }

    /// Emit a fallible collections call into a typed temp.
    fn coll_temp(
        &self,
        id: hir::ExprId,
        ty_str: String,
        call: RExpr,
        out: &mut Vec<RStmt>,
    ) -> Result<RExpr, A2xReject> {
        let name = format!("e{}", id.0);
        // PLAN-1115 (T-05): closure-typed temps infer at their binding.
        // PLAN-1168 T-02: a closure temp is called through a mutable
        // binding (`impl FnMut`).
        let closure = ty_str.starts_with("impl Fn");
        let ty_str = if closure { String::new() } else { ty_str };
        let m = self.temp_needs_mut(id) || closure;
        out.push(RStmt::CollLet {
            name: name.clone(),
            ty_str,
            mutable: m,
            init: self.wrap(id, call),
        });
        Ok(RExpr::Local(name))
    }

    /// A temp the generated code passes as `&mut` at a call site the HIR
    /// does not model (PLAN-1168 T-03) — always a mutable binding.
    fn coll_temp_mut(
        &self,
        id: hir::ExprId,
        ty_str: String,
        call: RExpr,
        out: &mut Vec<RStmt>,
    ) -> Result<RExpr, A2xReject> {
        let name = format!("e{}", id.0);
        out.push(RStmt::CollLet {
            name: name.clone(),
            ty_str,
            mutable: true,
            init: self.wrap(id, call),
        });
        Ok(RExpr::Local(name))
    }

    #[allow(clippy::too_many_lines)]
    fn lower_age_call_coll(
        &mut self,
        symbol: &str,
        id: hir::ExprId,
        eval_args: &[hir::ExprId],
        out: &mut Vec<RStmt>,
    ) -> Result<RExpr, A2xReject> {
        use ace_core::source::age_resources::{
            AgeGfxLane, AgeGfxParam, AgeGfxResult, AGE_PORT_FIELDS,
        };
        use ace_core::source::resolve::VT;

        let port_record = |port: &str| -> Result<(String, u32), A2xReject> {
            let record = self
                .view
                .records()
                .iter()
                .find(|record| record.name == port)
                .ok_or_else(|| {
                    A2xReject::unsupported_expr(format!(
                        "AGE port `{port}` has no checked nominal record"
                    ))
                })?;
            Ok((rust_record_name(&record.name), record.type_index))
        };

        let lower_host_identity = |this: &mut Self,
                                   sym: &str,
                                   callee: &str,
                                   port: &str,
                                   args: &[hir::ExprId],
                                   out: &mut Vec<RStmt>|
         -> Result<RExpr, A2xReject> {
            let func = match sym {
                "age.model3d.glb.v1" => "a2r_age_model3d_glb",
                "age.map2d.load.v1" => "a2r_age_map2d_load",
                "age.scene3d.load.v1" => "a2r_age_scene3d_load",
                "age.image2d.png.v1" => "a2r_age_image2d_png",
                other => {
                    return Err(A2xReject::unsupported_op(format!(
                        "AGE host-identity resource `{other}` has no A2R host bridge"
                    )))
                }
            };
            let path = args
                .first()
                .copied()
                .ok_or_else(|| A2xReject::unsupported_expr(format!("`{callee}` takes a path")))?;
            let path = this.operand_str_view(path, out)?;
            let (record, _) = port_record(port)?;
            this.coll_temp(
                id,
                record,
                RExpr::StrFn {
                    func: func.to_string(),
                    args: vec![path],
                },
                out,
            )
        };

        if let Some(op) = self.view.age_resource_op(symbol) {
            if op.params.iter().any(|p| matches!(p, VT::Str)) {
                return lower_host_identity(
                    self,
                    op.symbol,
                    op.callee,
                    op.result_port,
                    eval_args,
                    out,
                );
            }
            let fields = AGE_PORT_FIELDS
                .iter()
                .find(|(name, _)| *name == op.result_port)
                .map(|(_, fields)| fields)
                .ok_or_else(|| {
                    A2xReject::unsupported_expr(format!(
                        "AGE port `{}` has no field table",
                        op.result_port
                    ))
                })?;
            let mut lowered = Vec::with_capacity(eval_args.len());
            for &arg in eval_args {
                lowered.push(self.expr(arg, out)?);
            }
            let values = if op.callee == "mesh2d.circle" && lowered.len() == 1 {
                let d = lowered[0].clone();
                vec![d.clone(), d]
            } else {
                lowered
            };
            if values.len() != fields.len() {
                return Err(A2xReject::unsupported_expr(format!(
                    "`{}` takes {} component(s), got {}",
                    op.callee,
                    fields.len(),
                    values.len()
                )));
            }
            let (record, _) = port_record(op.result_port)?;
            let fields = fields
                .iter()
                .map(|(f, _)| format!("f_{}", sanitize(f)))
                .zip(values)
                .collect();
            return self.coll_temp_plain(
                id,
                record.clone(),
                RExpr::RecCtor { record, fields },
                out,
            );
        }

        if let Some(op) = self.view.age_gfx_op(symbol) {
            match op.lane {
                AgeGfxLane::HostAlgorithm => {
                    let mut lowered = Vec::with_capacity(eval_args.len());
                    let mut params = Vec::with_capacity(eval_args.len());
                    for (&arg, param) in eval_args.iter().zip(op.params) {
                        let kind = match param {
                            AgeGfxParam::Scalar(VT::I32) => "i32",
                            AgeGfxParam::Scalar(VT::Bool) => "bool",
                            AgeGfxParam::Scalar(VT::F32) => "f32",
                            AgeGfxParam::Scalar(VT::Str) => "str",
                            _ => {
                                return Err(A2xReject::unsupported_op(format!(
                                    "AGE host operation `{}` carries an unsupported parameter",
                                    op.callee
                                )))
                            }
                        };
                        params.push(kind);
                        let expr = if kind == "str" {
                            self.operand_str_view(arg, out)?
                        } else {
                            self.expr(arg, out)?
                        };
                        lowered.push(expr);
                    }
                    let call = RExpr::AgeHost(Box::new(AgeHostCall {
                        symbol: op.symbol.to_string(),
                        params,
                        args: lowered,
                    }));
                    let token = format!("age_tok_{}", id.0);
                    out.push(RStmt::CollLet {
                        name: token.clone(),
                        ty_str: "i64".to_string(),
                        mutable: false,
                        init: self.wrap(id, call),
                    });
                    let getter = |kind: &str, index: usize| -> RExpr {
                        let func = if kind == "f32" {
                            "a2x_age_host_f32"
                        } else {
                            "a2x_age_host_i32"
                        };
                        RExpr::PlainCall {
                            func: func.to_string(),
                            args: vec![RExpr::Local(token.clone()), RExpr::I32Lit(index as i32)],
                        }
                    };
                    match op.result {
                        AgeGfxResult::Scalar(ty) => {
                            let (kind, ty_str) = match ty {
                                VT::I32 => ("i32", "i32"),
                                VT::Bool => ("bool", "bool"),
                                VT::F32 => ("f32", "f32"),
                                _ => {
                                    return Err(A2xReject::unsupported_op(format!(
                                        "AGE host operation `{}` has an unsupported result",
                                        op.callee
                                    )))
                                }
                            };
                            let expr = if kind == "bool" {
                                RExpr::Cmp {
                                    op: CmpOp::Ne,
                                    lhs: Box::new(getter("i32", 0)),
                                    rhs: Box::new(RExpr::I32Lit(0)),
                                }
                            } else {
                                getter(kind, 0)
                            };
                            return self.coll_temp_plain(id, ty_str.to_string(), expr, out);
                        }
                        AgeGfxResult::Port(port) => {
                            let (record, _) = port_record(port)?;
                            let fields = AGE_PORT_FIELDS
                                .iter()
                                .find_map(|(name, fields)| (*name == port).then_some(*fields))
                                .ok_or_else(|| {
                                    A2xReject::unsupported_op(format!(
                                        "AGE port `{port}` has no checked field table"
                                    ))
                                })?;
                            let mut init = Vec::with_capacity(fields.len());
                            for (field_index, (name, kind)) in fields.iter().enumerate() {
                                let expr = if *kind == "bool" {
                                    RExpr::Cmp {
                                        op: CmpOp::Ne,
                                        lhs: Box::new(getter("i32", field_index)),
                                        rhs: Box::new(RExpr::I32Lit(0)),
                                    }
                                } else {
                                    getter(kind, field_index)
                                };
                                init.push((format!("f_{}", sanitize(name)), expr));
                            }
                            return self.coll_temp_plain(
                                id,
                                record.clone(),
                                RExpr::RecCtor {
                                    record,
                                    fields: init,
                                },
                                out,
                            );
                        }
                    }
                }
                AgeGfxLane::HostIdentity => {
                    let port = match op.result {
                        AgeGfxResult::Port(port) => port,
                        AgeGfxResult::Scalar(_) => {
                            return Err(A2xReject::unsupported_op(format!(
                                "host-identity operation `{}` has a scalar result",
                                op.callee
                            )))
                        }
                    };
                    return lower_host_identity(self, op.symbol, op.callee, port, eval_args, out);
                }
                AgeGfxLane::ValueCtor => {
                    let port = match op.result {
                        AgeGfxResult::Port(port) => port,
                        AgeGfxResult::Scalar(_) => {
                            return Err(A2xReject::unsupported_op(format!(
                                "value constructor `{}` has a scalar result",
                                op.callee
                            )))
                        }
                    };
                    let fields = AGE_PORT_FIELDS
                        .iter()
                        .find(|(name, _)| *name == port)
                        .map(|(_, fields)| fields)
                        .ok_or_else(|| {
                            A2xReject::unsupported_expr(format!(
                                "AGE port `{port}` has no field table"
                            ))
                        })?;
                    let mut lowered = Vec::with_capacity(eval_args.len());
                    for (&arg, param) in eval_args.iter().zip(op.params.iter()) {
                        let expr = self.expr(arg, out)?;
                        let expr = match (param, expr) {
                            (
                                AgeGfxParam::Port(arg_port),
                                expr @ (RExpr::GlobalRead {
                                    record_read: true, ..
                                }
                                | RExpr::Ref { .. }),
                            ) => {
                                let (rec_name, rec_id) = port_record(arg_port)?;
                                if !self.clones.contains(&rec_id) {
                                    self.clones.push(rec_id);
                                }
                                let borrowed = match expr {
                                    RExpr::Ref { inner }
                                        if matches!(
                                            inner.as_ref(),
                                            RExpr::GlobalRead {
                                                record_read: true,
                                                ..
                                            }
                                        ) =>
                                    {
                                        *inner
                                    }
                                    other => other,
                                };
                                RExpr::StrFn {
                                    func: format!("a2x_coll_clone_{rec_name}"),
                                    args: vec![borrowed],
                                }
                            }
                            (_, expr) => expr,
                        };
                        lowered.push(expr);
                    }
                    if lowered.len() != fields.len() {
                        return Err(A2xReject::unsupported_expr(format!(
                            "`{}` takes {} component(s), got {}",
                            op.callee,
                            fields.len(),
                            lowered.len()
                        )));
                    }
                    let (record, _) = port_record(port)?;
                    let fields = fields
                        .iter()
                        .map(|(f, _)| format!("f_{}", sanitize(f)))
                        .zip(lowered)
                        .collect();
                    return self.coll_temp_plain(
                        id,
                        record.clone(),
                        RExpr::RecCtor { record, fields },
                        out,
                    );
                }
            }
        }

        Err(A2xReject::unsupported_expr(format!(
            "resource intrinsic `{symbol}` is not an AGE declaration"
        )))
    }

    #[allow(clippy::too_many_lines)]
    /// PLAN-968: lower one scheduler intrinsic call on the collections
    /// path — the same runtime mapping as the scalar lane (threads +
    /// bounded channels; AV-equivalent observable semantics).
    fn lower_sched_call_coll(
        &mut self,
        symbol: &str,
        def_id: usize,
        id: hir::ExprId,
        ty: Ty,
        eval_args: &[hir::ExprId],
        out: &mut Vec<RStmt>,
    ) -> Result<RExpr, A2xReject> {
        // Console print spellings: println!/eprintln! helpers.
        if let Some(tail) = symbol.strip_prefix("auto.console.") {
            let (is_print, ty_word) = if let Some(w) = tail.strip_prefix("print.") {
                (true, w)
            } else if let Some(w) = tail.strip_prefix("eprint.") {
                (false, w)
            } else {
                return Err(A2xReject::unsupported_expr(format!(
                    "console intrinsic `{symbol}` is outside the scheduler surface"
                )));
            };
            let helper = match (is_print, ty_word) {
                (true, "str.v1") => "a2x_print_str",
                (true, "i32.v1") => "a2x_print_i32",
                (true, "bool.v1") => "a2x_print_bool",
                // PLAN-1168 T-03: the wide/float console faces (the
                // ordinary language corpus prints f32/f64 and wide ints).
                (true, "f32.v1") => "a2x_print_f32",
                (true, "f64.v1") => "a2x_print_f64",
                (false, "str.v1") => "a2x_eprint_str",
                (false, "i32.v1") => "a2x_eprint_i32",
                (false, "bool.v1") => "a2x_eprint_bool",
                (false, "f32.v1") => "a2x_eprint_f32",
                (false, "f64.v1") => "a2x_eprint_f64",
                _ => {
                    return Err(A2xReject::unsupported_expr(format!(
                        "console intrinsic `{symbol}` is outside the scheduler surface"
                    )))
                }
            };
            let v = self.expr(eval_args[0], out)?;
            out.push(RStmt::EvalExpr {
                expr: RExpr::PlainCall {
                    func: helper.to_string(),
                    args: vec![v],
                },
            });
            return self.coll_temp_plain(id, "i32".into(), RExpr::I32Lit(0), out);
        }

        let Some(Ok((sig_params, _sig_result))) = self.view.sched_sig_types(def_id) else {
            return Err(A2xReject::new(
                "a2x.internal",
                format!("scheduler intrinsic `{symbol}` lacks its fn-type seam"),
            ));
        };

        let rest = symbol.strip_prefix("__sched_").unwrap_or(symbol);

        // PLAN-1361 T-03: `~{ ... }` async blocks take their thunk via the
        // `future_` arm's checked capture list instead of eagerly lowering an
        // unreachable sync closure that would prematurely move owned captures.
        let mut args = Vec::new();
        if !rest.starts_with("future_") {
            args.reserve(eval_args.len());
            for a in eval_args {
                args.push(self.expr(*a, out)?);
            }
        }
        let wrap = |e: RExpr, t: &Ty| -> RExpr {
            let text_lit = matches!(&e, RExpr::StrLit(_));
            let f = match t {
                Ty::Bool => "a2x_v_b",
                Ty::Str | Ty::StrOwned => {
                    if text_lit {
                        "a2x_v_lit"
                    } else {
                        "a2x_v_s"
                    }
                }
                // PLAN-1168 T-04: the actor message domain is int32; a
                // 64-bit-typed message value narrows at the boundary.
                Ty::I64 | Ty::U64 | Ty::U32 | Ty::I8 | Ty::U8 => "a2x_v_i64",
                Ty::Variant(_) | Ty::Record(_) => "a2x_v_any",
                _ => "a2x_v_i",
            };
            RExpr::PlainCall {
                func: f.to_string(),
                args: vec![e],
            }
        };
        let unwrap = |e: RExpr, t: &Ty| -> RExpr {
            if matches!(t, Ty::Variant(_) | Ty::Record(_)) {
                return RExpr::PlainCall {
                    func: format!("a2x_un_any::<{}>", rust_ty_str(self.view, *t)),
                    args: vec![e],
                };
            }
            let f = match t {
                Ty::Bool => "a2x_un_b",
                Ty::Str | Ty::StrOwned => "a2x_un_s",
                // PLAN-1168 T-03: awaiting a unit-valued future yields unit.
                Ty::Unit => "a2x_un_unit",
                // PLAN-1168 T-04: widen the int32 mailbox value back to the
                // declared 64-bit message type.
                Ty::I64 | Ty::U64 => "a2x_un_i64",
                _ => "a2x_un_i",
            };
            RExpr::PlainCall {
                func: f.to_string(),
                args: vec![e],
            }
        };
        let plain = |func: &str, args: Vec<RExpr>| RExpr::PlainCall {
            func: func.to_string(),
            args,
        };

        let call: RExpr = if rest == "sleep" || rest == "stop" {
            plain(&format!("a2x_sched_{rest}"), args)
        } else if rest.starts_with("send_") {
            plain(
                "a2x_sched_send",
                vec![args[0].clone(), wrap(args[1].clone(), &sig_params[1])],
            )
        } else if rest.starts_with("ask_") {
            plain(
                "a2x_sched_ask",
                vec![args[0].clone(), wrap(args[1].clone(), &sig_params[1])],
            )
        } else if rest.starts_with("reply_") {
            plain(
                "a2x_sched_reply",
                vec![wrap(args[0].clone(), &sig_params[0])],
            )
        } else if rest.starts_with("await_deferred_") {
            // `await` on a Deferred value (an ask reply future's live port
            // or a lazy async body) — the runtime discriminates by sign.
            // Checked BEFORE the plain `await_` prefix (a Deferred's
            // symbol is `await_deferred_<sig>`).
            if self.lang_channel {
                let sv = self.coll_temp(
                    id,
                    "crate::a2x_runtime::SchedValue".into(),
                    RExpr::Call {
                        func: "a2x_sched_await_any_lang".into(),
                        args: vec![args[0].clone()],
                    },
                    out,
                )?;
                unwrap(sv, &ty)
            } else {
                unwrap(plain("a2x_sched_await_any", vec![args[0].clone()]), &ty)
            }
        } else if rest.starts_with("await_") {
            if self.lang_channel {
                let sv = self.coll_temp(
                    id,
                    "crate::a2x_runtime::SchedValue".into(),
                    RExpr::Call {
                        func: "a2x_sched_await_lang".into(),
                        args: vec![args[0].clone()],
                    },
                    out,
                )?;
                unwrap(sv, &ty)
            } else {
                unwrap(plain("a2x_sched_await", vec![args[0].clone()]), &ty)
            }
        } else if rest.starts_with("recv_") {
            unwrap(plain("a2x_sched_recv", Vec::new()), &ty)
        } else if rest.starts_with("port_") {
            plain("a2x_sched_port", Vec::new())
        } else if rest.starts_with("stopping_") {
            plain("a2x_sched_stopping", Vec::new())
        } else if let Some(t) = rest.strip_prefix("singleton_") {
            // PLAN-1168 T-02 (D-1145-02): a `#[single]` task's static
            // access — the SAME driver/mailbox is reused across spawn
            // sites (the runtime keys its registry by the task name), so
            // repeated asks observe one mailbox.
            let name = args[0].clone();
            let cap = args[1].clone();
            let mut vals = Vec::new();
            for (k, a) in args[2..].iter().enumerate() {
                vals.push(wrap(a.clone(), &sig_params[2 + k]));
            }
            let adapter = format!("__sched_task_adapter_{t}");
            self.emit_raw_fn_once(out, sched_task_adapter_text(t, &sig_params[2..]));
            let vec_call = match vals.len() {
                0 => plain("a2x_sched_vec0", Vec::new()),
                1 => plain("a2x_sched_vec1", vals),
                2 => plain("a2x_sched_vec2", vals),
                3 => plain("a2x_sched_vec3", vals),
                _ => plain("a2x_sched_vec", vals),
            };
            plain(
                "a2x_sched_singleton",
                vec![name, cap, vec_call, RExpr::Local(adapter)],
            )
        } else if let Some(t) = rest.strip_prefix("spawn_") {
            let cap = args[1].clone();
            let mut vals = Vec::new();
            for (k, a) in args[2..].iter().enumerate() {
                vals.push(wrap(a.clone(), &sig_params[2 + k]));
            }
            let adapter = format!("__sched_task_adapter_{t}");
            self.emit_raw_fn_once(out, sched_task_adapter_text(t, &sig_params[2..]));
            let vec_call = match vals.len() {
                0 => plain("a2x_sched_vec0", Vec::new()),
                1 => plain("a2x_sched_vec1", vals),
                2 => plain("a2x_sched_vec2", vals),
                3 => plain("a2x_sched_vec3", vals),
                _ => plain("a2x_sched_vec", vals),
            };
            plain(
                "a2x_sched_spawn",
                vec![cap, vec_call, RExpr::Local(adapter)],
            )
        } else if let Some(rest2) = rest.strip_prefix("go_") {
            let name = rest2.splitn(2, '_').nth(1).unwrap_or("").to_string();
            let mut vals = Vec::new();
            for (k, a) in args[1..].iter().enumerate() {
                vals.push(wrap(a.clone(), &sig_params[1 + k]));
            }
            let adapter = format!("__sched_go_adapter_{name}");
            self.emit_raw_fn_once(out, sched_go_adapter_text(&name, &sig_params[1..]));
            let vec_call = match vals.len() {
                0 => plain("a2x_sched_vec0", Vec::new()),
                1 => plain("a2x_sched_vec1", vals),
                2 => plain("a2x_sched_vec2", vals),
                3 => plain("a2x_sched_vec3", vals),
                _ => plain("a2x_sched_vec", vals),
            };
            plain("a2x_sched_go", vec![vec_call, RExpr::Local(adapter)])
        } else if rest.starts_with("future_") {
            // PLAN-1116 T-02: an async block `~{ ... }`. The desugar hands
            // the zero-argument thunk as a literal closure; its captures
            // ride the adapter's argument vec (the same env contract the
            // task/go adapters use), the thunk runs on its own thread and
            // the reply port IS the Deferred value.
            let sig = &rest["future_".len()..];
            let sig_name: String = sig
                .chars()
                .map(|c| {
                    if c.is_ascii_alphanumeric() || c == '_' {
                        c
                    } else {
                        '_'
                    }
                })
                .collect();
            if eval_args.is_empty() {
                return Err(A2xReject::new("a2x.internal", "future thunk expr missing"));
            }
            let thunk_expr = self
                .f
                .body
                .exprs
                .get(eval_args[0].0 as usize)
                .ok_or_else(|| A2xReject::new("a2x.internal", "future thunk expr out of range"))?;
            let hir::ExprKind::CreateClosure { callee, captures } = &thunk_expr.kind else {
                return Err(A2xReject::unsupported_expr(format!(
                    "`{symbol}` requires a literal async body"
                )));
            };
            let name = format!("{sig_name}_c{}_e{}", callee.0, id.0);
            let f = self
                .view
                .fn_by_def(callee.0 as usize)
                .ok_or_else(|| A2xReject::new("a2x.internal", "future thunk def not in view"))?;
            let mut env_tys: Vec<Ty> = Vec::new();
            let mut env_vals: Vec<RExpr> = Vec::new();
            for c in captures {
                if self.moved_locals.contains(&c.local.0) {
                    return Err(A2xReject::unsupported_expr(format!(
                        "use-after-move: the root `{}` moved earlier and cannot be captured by an async block",
                        self.local_name_of(c.local)
                    )));
                }
                let ty = self.local_ty(c.local)?;
                let is_str_view = matches!(ty, Ty::Str)
                    || (matches!(ty, Ty::StrOwned)
                        && self.f.body.locals.get(c.local.0 as usize).is_some_and(|d| {
                            matches!(d.role, hir::LocalRole::Param | hir::LocalRole::Capture)
                                && !matches!(d.param_mode, hir::ParamMode::MoveOwn)
                        }));
                match c.mode {
                    hir::CaptureMode::Move => {
                        // The env takes the value: a Move-captured local
                        // dies here (the verifier's scheduled free is
                        // filtered by the moved set — same contract as
                        // every other consuming move site).
                        // PLAN-1168 T-03: a Copy SCALAR written inside the
                        // async block is a PRIVATE COPY (K06) — the source
                        // binding stays live and unchanged (AV's
                        // `~{ x = 1 }.go; print(x)` prints 0).
                        let copy_scalar = matches!(
                            ty,
                            Ty::I32
                                | Ty::I8
                                | Ty::U8
                                | Ty::U32
                                | Ty::I64
                                | Ty::U64
                                | Ty::F32
                                | Ty::F64
                                | Ty::Bool
                                | Ty::Char
                        );
                        if !copy_scalar && !is_str_view {
                            self.moved_locals.insert(c.local.0);
                        }
                    }
                    hir::CaptureMode::Borrow => match ty {
                        Ty::I32
                        | Ty::I8
                        | Ty::U8
                        | Ty::U32
                        | Ty::I64
                        | Ty::U64
                        | Ty::F32
                        | Ty::F64
                        | Ty::Bool
                        | Ty::Char
                        | Ty::Str => {}
                        other => {
                            return Err(A2xReject::unsupported_op(format!(
                                "borrow capture of `{}` in an async body awaits the closure-env \
                                 unit (PLAN-1115 debt: immutable Copy/str-view domain only)",
                                other.as_str()
                            )));
                        }
                    },
                    hir::CaptureMode::Shared => {
                        return Err(A2xReject::unsupported_op(
                            "shared (var-cell write-through) captures in an async body await \
                             the closure-env unit (PLAN-1115 debt)",
                        ));
                    }
                }
                env_tys.push(ty);
                let src_local = RExpr::Local(self.local_name_of(c.local));
                let packed = if matches!(ty, Ty::Str | Ty::StrOwned) && is_str_view {
                    RExpr::PlainCall {
                        func: "a2x_v_lit".into(),
                        args: vec![src_local],
                    }
                } else {
                    wrap(src_local, &ty)
                };
                env_vals.push(packed);
            }
            if !matches!(
                f.result,
                Ty::I32 | Ty::Bool | Ty::Str | Ty::StrOwned | Ty::Unit
            ) {
                return Err(A2xReject::unsupported_type(format!(
                    "an async body returning `{}` is outside the scheduler value domain",
                    f.result.as_str()
                )));
            }
            let adapter = format!("__sched_future_adapter_{name}");
            self.emit_raw_fn_once(
                out,
                sched_future_adapter_text(
                    &name,
                    &crate::lower::rust_fn_name(f.source_name),
                    &env_tys,
                    &f.result,
                ),
            );
            let vec_call = match env_vals.len() {
                0 => plain("a2x_sched_vec0", Vec::new()),
                1 => plain("a2x_sched_vec1", env_vals),
                2 => plain("a2x_sched_vec2", env_vals),
                3 => plain("a2x_sched_vec3", env_vals),
                _ => plain("a2x_sched_vec", env_vals),
            };
            plain(
                "a2x_sched_future_lazy",
                vec![RExpr::Local(adapter), vec_call],
            )
        } else if rest.starts_with("await_deferred_") {
            // `await` on a Deferred value (an ask reply future's live port
            // or a lazy async body) — the runtime discriminates by sign.
            if self.lang_channel {
                let sv = self.coll_temp(
                    id,
                    "crate::a2x_runtime::SchedValue".into(),
                    RExpr::Call {
                        func: "a2x_sched_await_any_lang".into(),
                        args: vec![args[0].clone()],
                    },
                    out,
                )?;
                unwrap(sv, &ty)
            } else {
                unwrap(plain("a2x_sched_await_any", vec![args[0].clone()]), &ty)
            }
        } else if rest == "detach" {
            // `go` on a future: the body already runs eagerly; detach only
            // discards the reply port.
            plain("a2x_sched_detach", vec![args[0].clone()])
        } else {
            return Err(A2xReject::unsupported_expr(format!(
                "scheduler intrinsic `{symbol}` is outside the a2r support domain"
            )));
        };
        let ty_str = rust_ty_str(self.view, ty);
        self.coll_temp_plain(id, ty_str, call, out)
    }

    fn expr_rest(
        &mut self,
        id: hir::ExprId,
        e: &hir::Expr,
        kind: hir::ExprKind,
        out: &mut Vec<RStmt>,
    ) -> Result<RExpr, A2xReject> {
        match kind {
            hir::ExprKind::Unary { op, operand } => {
                let o = self.expr(operand, out)?;
                match op {
                    hir::UnaryOp::NegI32 => self.checked_temp("a2x_neg", vec![o], id, out),
                    hir::UnaryOp::NotBool => Ok(RExpr::Not(Box::new(o))),
                    // PLAN-961: typed negation via the runtime helpers.
                    hir::UnaryOp::NegNumeric(bty) => {
                        let func = match bty {
                            hir::BuiltinType::I8 => "a2x_neg_i8",
                            hir::BuiltinType::I64 => "a2x_neg_i64",
                            hir::BuiltinType::F32 => "a2x_neg_f32",
                            hir::BuiltinType::F64 => "a2x_neg_f64",
                            other => {
                                return Err(A2xReject::unsupported_op(format!(
                                    "typed negation on {other:?}"
                                )))
                            }
                        };
                        let ty = crate::lower::builtin_ty(bty)?;
                        self.checked_temp_ty(func, vec![o], id, out, ty)
                    }
                }
            }
            hir::ExprKind::Logical { op, lhs, rhs } => {
                let l = self.expr(lhs, out)?;
                let mut rhs_stmts = Vec::new();
                let r = self.expr(rhs, &mut rhs_stmts)?;
                let block = crate::lower::RBlock {
                    stmts: rhs_stmts,
                    value: r,
                };
                Ok(match op {
                    hir::LogicOp::And => RExpr::AndSC {
                        lhs: Box::new(l),
                        rhs: Box::new(block),
                    },
                    hir::LogicOp::Or => RExpr::OrSC {
                        lhs: Box::new(l),
                        rhs: Box::new(block),
                    },
                })
            }
            hir::ExprKind::Call {
                callee,
                eval_args,
                bindings,
            } => {
                let target = callee.0 as usize;
                // PLAN-1116 (T-03): a foreign callee bridges through the
                // generated wrapper (the SAME checked-shim exports every
                // other lane binds; A2xResult shape). Text lanes ride as
                // views; scalars pass plain.
                if let Some(decl) = self.view.foreign_by_def(target) {
                    if decl.is_event() && !self.view.has_sched_ops() {
                        return Err(A2xReject::new(
                            "a2r.foreign-unsupported",
                            format!(
                                "foreign event entry `{}` requires a scheduler module",
                                decl.name
                            ),
                        ));
                    }
                    return self.lower_foreign_call_coll(id, e.ty, target, &eval_args, &bindings, out);
                }
                // PLAN-968: scheduler-surface intrinsics map to the
                // appended scheduler runtime (the AV-equivalent threads +
                // bounded channels semantics).
                if let Some(sym) = self.view.sched_symbol(target) {
                    let ty = self.view.resolve_use_ty(e.ty)?;
                    return self.lower_sched_call_coll(sym, target, id, ty, &eval_args, out);
                }
                // PLAN-1115 (T-05): the checked text-scan intrinsics map
                // to the language runtime's text helpers (str params as
                // views; results fallible).
                if let Some(sym) = self.view.text_scan_symbol(target) {
                    let helper = match sym {
                        "__ace_text_find" => "a2x_str_find",
                        "__ace_text_trim" => "a2x_str_trim",
                        "__ace_text_trim_len" => "a2x_str_trim_len",
                        "__ace_text_lower" => "a2x_str_lower",
                        _ => "a2x_str_upper",
                    };
                    let mut sargs = Vec::new();
                    for a in eval_args.iter() {
                        sargs.push(self.operand_str_view(*a, out)?);
                    }
                    let ty = self.view.resolve_use_ty(e.ty)?;
                    let ty_text = match ty {
                        Ty::StrOwned => "A2xStr".to_string(),
                        _ => "i32".to_string(),
                    };
                    return self.coll_temp(
                        id,
                        ty_text,
                        RExpr::Call {
                            func: helper.into(),
                            args: sargs,
                        },
                        out,
                    );
                }
                // PLAN-1115 (T-03, from 981): module.global accessors ->
                // static read/write (admitted only with the facts plan).
                if let Some((sym, is_set)) = self.view.global_accessor(target) {
                    let name = crate::lower::global_static_name(sym);
                    let event_cell = sym.starts_with("__age_ev_g_");
                    if is_set {
                        let value = eval_args.first().copied().ok_or_else(|| {
                            A2xReject::new(
                                "a2x.internal",
                                "module.global.set call without exactly one argument",
                            )
                        })?;
                        let v = self.expr(value, out)?;
                        let global_ty = self
                            .view
                            .globals_model()?
                            .into_iter()
                            .find(|g| g.symbol == sym)
                            .map(|g| g.ty);
                        let str_cell = matches!(
                            global_ty,
                            Some(ace_a2x_core::Ty::Str | ace_a2x_core::Ty::StrOwned)
                        );
                        let list_cell = matches!(global_ty, Some(ace_a2x_core::Ty::List(_) | Ty::Array(_)));
                        // the setter contract yields i32 (the write expr
                        // renders as an assignment producing 0) — the
                        // compute lane's shape.
                        let v = if let Some(Ty::Record(record)) = global_ty {
                            // A handler writes its snapshot back to the cell.
                            // The checked exit still owns and frees that snapshot.
                            if event_cell
                                && (self.read_local_unwrapping_dyn_cast(value).is_some()
                                    || matches!(v, RExpr::Ref { .. } | RExpr::GlobalRead { record_read: true, .. }))
                            {
                                let arg = match v {
                                    RExpr::Ref { .. } | RExpr::GlobalRead { record_read: true, .. } => v,
                                    _ => RExpr::Ref { inner: Box::new(v) },
                                };
                                self.wrap(value, RExpr::Call {
                                    func: format!("a2x_coll_clone_{}", rust_ty_str(self.view, Ty::Record(record))),
                                    args: vec![arg],
                                })
                            } else {
                                match v {
                                    RExpr::Ref { inner } => *inner,
                                    other => other,
                                }
                            }
                        } else {
                            v
                        };
                        return Ok(RExpr::GlobalWrite {
                            name,
                            value: Box::new(v),
                            str_cell,
                            list_cell,
                            convert_from_borrowed: str_cell,
                        });
                    }
                    if !eval_args.is_empty() {
                        return Err(A2xReject::new(
                            "a2x.internal",
                            "module.global.get call carries arguments",
                        ));
                    }
                    // PLAN-1168 T-04: the read temp carries the GLOBAL's
                    // declared type (the static is emitted with it) — a u64
                    // global read must not be typed i32.
                    let ty = self.view.resolve_use_ty(e.ty)?;
                    if matches!(ty, Ty::Record(_)) {
                        let read = RExpr::GlobalRead {
                            name,
                            owned_clone: false,
                            list_clone: false,
                            record_read: true,
                        };
                        if !event_cell {
                            return Ok(read);
                        }
                        let rust_ty = rust_ty_str(self.view, ty);
                        return self.coll_temp(
                            id,
                            rust_ty.clone(),
                            RExpr::Call {
                                func: format!("a2x_coll_clone_{rust_ty}"),
                                args: vec![read],
                            },
                            out,
                        );
                    }
                    let owned_clone = matches!(ty, ace_a2x_core::Ty::StrOwned);
                    let list_clone = matches!(ty, ace_a2x_core::Ty::List(_) | Ty::Array(_));
                    return self.coll_temp_plain(
                        id,
                        rust_ty_str(self.view, ty),
                        RExpr::GlobalRead {
                            name,
                            owned_clone,
                            list_clone,
                            record_read: false,
                        },
                        out,
                    );
                }
                if let Some(sym) = self.view.resource_symbol(target) {
                    let sym = sym.to_string();
                    return self.lower_age_call_coll(&sym, id, &eval_args, out);
                }
                if let Some(sym) = self.view.gfx_symbol(target) {
                    let sym = sym.to_string();
                    return self.lower_age_call_coll(&sym, id, &eval_args, out);
                }
                if let Some(sym) = self.view.widget_host_symbol(target) {
                    let sym = sym.to_string();
                    if let Some(op) = crate::module::widget_import(&sym) {
                        let mut args = Vec::new();
                        for (arg, ty) in eval_args.iter().zip(op.params) {
                            args.push(if *ty == ace_core::source::resolve::VT::Str {
                                self.operand_str_view(*arg, out)?
                            } else {
                                self.expr(*arg, out)?
                            });
                        }
                        let ty = self.view.resolve_use_ty(e.ty)?;
                        return self.coll_temp(
                            id,
                            rust_ty_str(self.view, ty),
                            RExpr::Call {
                                func: crate::module::widget_import_name(&sym),
                                args,
                            },
                            out,
                        );
                    }
                    match sym.as_str() {
                        "auto.widget.storage.get.v1" => {
                            if eval_args.len() != 1 {
                                return Err(A2xReject::unsupported_expr(format!(
                                    "`storage.get` expects 1 argument, got {}",
                                    eval_args.len()
                                )));
                            }
                            let key = self.operand_str_view(eval_args[0], out)?;
                            let call = RExpr::Call {
                                func: "a2x_widget_storage_get".to_string(),
                                args: vec![key],
                            };
                            return self.coll_temp(id, "A2xStr".to_string(), call, out);
                        }
                        "auto.widget.storage.set.v1" => {
                            if eval_args.len() != 2 {
                                return Err(A2xReject::unsupported_expr(format!(
                                    "`storage.set` expects 2 arguments, got {}",
                                    eval_args.len()
                                )));
                            }
                            let key = self.operand_str_view(eval_args[0], out)?;
                            let val = self.operand_str_view(eval_args[1], out)?;
                            let call = RExpr::Call {
                                func: "a2x_widget_storage_set".to_string(),
                                args: vec![key, val],
                            };
                            return self.coll_temp(id, "()".to_string(), call, out);
                        }
                        "auto.widget.time.now-sec.v1" => {
                            let call = RExpr::Call {
                                func: "a2x_widget_time_now_sec".to_string(),
                                args: Vec::new(),
                            };
                            return self.coll_temp(id, "i32".to_string(), call, out);
                        }
                        "auto.widget.clipboard.set-text.v1" => {
                            if eval_args.len() != 1 {
                                return Err(A2xReject::unsupported_expr(format!(
                                    "`clipboard.set_text` expects 1 argument, got {}",
                                    eval_args.len()
                                )));
                            }
                            let text = self.operand_str_view(eval_args[0], out)?;
                            let call = RExpr::Call {
                                func: "a2x_widget_clipboard_set_text".to_string(),
                                args: vec![text],
                            };
                            return self.coll_temp(id, "bool".to_string(), call, out);
                        }
                        "auto.http.get.v1" | "auto.http.delete.v1" => {
                            if eval_args.len() != 1 {
                                return Err(A2xReject::unsupported_expr(format!(
                                    "`{sym}` expects 1 argument, got {}",
                                    eval_args.len()
                                )));
                            }
                            let url = self.operand_str_view(eval_args[0], out)?;
                            let func = if sym == "auto.http.get.v1" {
                                "a2x_widget_http_get"
                            } else {
                                "a2x_widget_http_delete"
                            };
                            let call = RExpr::Call {
                                func: func.to_string(),
                                args: vec![url],
                            };
                            return self.coll_temp(id, "A2xStr".to_string(), call, out);
                        }
                        "auto.http.get-json.v1" => {
                            if eval_args.len() != 1 {
                                return Err(A2xReject::unsupported_expr(format!(
                                    "`{sym}` expects 1 argument, got {}",
                                    eval_args.len()
                                )));
                            }
                            let url = self.operand_str_view(eval_args[0], out)?;
                            let call = RExpr::Call {
                                func: "a2x_widget_http_get_json".to_string(),
                                args: vec![url],
                            };
                            return self.coll_temp(id, "A2xDyn".to_string(), call, out);
                        }
                        "auto.http.post.v1"
                        | "auto.http.post-json.v1"
                        | "auto.http.put.v1"
                        | "auto.http.put-json.v1"
                        | "auto.http.patch.v1"
                        | "auto.http.patch-json.v1" => {
                            if eval_args.len() != 2 {
                                return Err(A2xReject::unsupported_expr(format!(
                                    "`{sym}` expects 2 arguments, got {}",
                                    eval_args.len()
                                )));
                            }
                            let url = self.operand_str_view(eval_args[0], out)?;
                            let body = self.operand_str_view(eval_args[1], out)?;
                            let call = RExpr::Call {
                                func: "a2x_widget_http_send".to_string(),
                                args: vec![RExpr::StrLit(sym), url, body],
                            };
                            return self.coll_temp(id, "A2xStr".to_string(), call, out);
                        }
                        "auto.json.parse.v1" => {
                            if eval_args.len() != 1 {
                                return Err(A2xReject::unsupported_expr(format!(
                                    "`json.parse` expects 1 argument, got {}",
                                    eval_args.len()
                                )));
                            }
                            let raw = self.operand_str_view(eval_args[0], out)?;
                            let call = RExpr::Call {
                                func: "a2x_json_parse".to_string(),
                                args: vec![raw],
                            };
                            return self.coll_temp(id, "A2xDyn".to_string(), call, out);
                        }
                        "auto.json.stringify.v1"
                        | "auto.json.has-key.v1"
                        | "auto.json.number-f32.v1" => {
                            let expected_args = if sym == "auto.json.has-key.v1" { 2 } else { 1 };
                            if eval_args.len() != expected_args {
                                return Err(A2xReject::unsupported_expr(format!(
                                    "`{sym}` expects {expected_args} argument(s), got {}",
                                    eval_args.len()
                                )));
                            }
                            let arg_id = eval_args[0];
                            let o = self.expr(arg_id, out)?;
                            let from = root_ty_of(self, arg_id)?;
                            let packed = if matches!(from, Ty::Dyn | Ty::Nil | Ty::Object(_)) {
                                o
                            } else {
                                self.pack_expr_to_dyn(arg_id, o, from, out)?
                            };
                            let dyn_val = if matches!(packed, RExpr::Local(_)) {
                                packed
                            } else {
                                let dname = format!("e{}_d", id.0);
                                let init = if packed.is_fallible_root() {
                                    self.wrap(arg_id, packed)
                                } else {
                                    packed
                                };
                                out.push(RStmt::CollLet {
                                    name: dname.clone(),
                                    ty_str: "A2xDyn".to_string(),
                                    mutable: false,
                                    init,
                                });
                                RExpr::Local(dname)
                            };
                            let val_ref = RExpr::Ref {
                                inner: Box::new(dyn_val),
                            };
                            match sym.as_str() {
                                "auto.json.stringify.v1" => {
                                    let call = RExpr::Call {
                                        func: "a2x_json_stringify".to_string(),
                                        args: vec![val_ref],
                                    };
                                    return self.coll_temp(id, "A2xStr".to_string(), call, out);
                                }
                                "auto.json.has-key.v1" => {
                                    let key = self.operand_str_view(eval_args[1], out)?;
                                    let call = RExpr::Call {
                                        func: "a2x_json_has_key".to_string(),
                                        args: vec![val_ref, key],
                                    };
                                    return self.coll_temp(id, "bool".to_string(), call, out);
                                }
                                _ => {
                                    let call = RExpr::Call {
                                        func: "a2x_json_number_f32".to_string(),
                                        args: vec![val_ref],
                                    };
                                    return self.coll_temp(id, "f32".to_string(), call, out);
                                }
                            }
                        }
                        "auto.json.object-i32.v1" => {
                            if eval_args.len() != 3 {
                                return Err(A2xReject::unsupported_expr(format!(
                                    "`json.object_i32` expects 3 arguments, got {}",
                                    eval_args.len()
                                )));
                            }
                            let raw = self.operand_str_view(eval_args[0], out)?;
                            let key = self.operand_str_view(eval_args[1], out)?;
                            let fb = self.expr(eval_args[2], out)?;
                            let call = RExpr::Call {
                                func: "a2x_json_object_i32".to_string(),
                                args: vec![raw, key, fb],
                            };
                            return self.coll_temp(id, "i32".to_string(), call, out);
                        }
                        "auto.json.object-text.v1" => {
                            if eval_args.len() != 3 {
                                return Err(A2xReject::unsupported_expr(format!(
                                    "`json.object_text` expects 3 arguments, got {}",
                                    eval_args.len()
                                )));
                            }
                            let raw = self.operand_str_view(eval_args[0], out)?;
                            let key = self.operand_str_view(eval_args[1], out)?;
                            let fb = self.operand_str_view(eval_args[2], out)?;
                            let call = RExpr::Call {
                                func: "a2x_json_object_text".to_string(),
                                args: vec![raw, key, fb],
                            };
                            return self.coll_temp(id, "A2xStr".to_string(), call, out);
                        }
                        other => {
                            return Err(A2xReject::unsupported_expr(format!(
                                "widget host intrinsic `{other}` is outside the A2R runtime surface"
                            )));
                        }
                    }
                }
                let mut trace_name: Option<&'static str> = None;
                let mut fn_call = false;
                let func = if let Some(sym) = self.view.trace_symbol(target) {
                    // PLAN-1115 (T-02): the authorized trace marks are
                    // INFALLIBLE i32 runtime fns on this lane — a plain
                    // temp, never the fallible `?` wrap.
                    trace_name = Some(if sym == "hir.test.mark_a" {
                        "a2x_mark_a"
                    } else {
                        "a2x_mark_b"
                    });
                    String::new()
                } else if let Some(t) = self.view.fn_by_def(target) {
                    fn_call = true;
                    rust_fn_name(t.source_name)
                } else if let Some(x) = self.view.external_by_def(target) {
                    rust_fn_name(&x.source_name)
                } else if let Some(sym) = self.view.platform_symbol(target) {
                    // PLAN-973: system-library platform intrinsics map to
                    // the plain target-runtime stubs (a2x_<callee>) and are
                    // re-wrapped as infallible results in this failable
                    // lane; the shared op table owns the callee spelling
                    // and the Str-parameter positions.
                    let op = ace_core::source::platform_io::PLATFORM_SOURCE_OPS
                        .iter()
                        .find(|o| o.symbol == sym)
                        .ok_or_else(|| {
                            A2xReject::unsupported_expr(format!(
                                "platform symbol {sym} is not in the op table"
                            ))
                        })?;
                    let mut args = Vec::new();
                    for (i, a) in eval_args.iter().enumerate() {
                        let is_str =
                            matches!(op.params.get(i), Some(ace_core::source::resolve::VT::Str));
                        let v = if is_str {
                            self.operand_str_view(*a, out)?
                        } else {
                            self.expr(*a, out)?
                        };
                        args.push(v);
                    }
                    let call = RExpr::PlainCall {
                        func: format!("a2x_{}", op.callee),
                        args,
                    };
                    let ty = self.view.resolve_use_ty(e.ty)?;
                    return self.coll_temp_plain(id, rust_ty_str(self.view, ty), call, out);
                } else {
                    return Err(A2xReject::unsupported_expr(format!(
                        "call target not admitted (def #{target})"
                    )));
                };
                // PLAN-946: View-mode List parameters borrow exclusively at
                // the call (`&mut x`) — the caller keeps its list (callee
                // mutations visible), mirroring the AV's shared handle.
                let shared_list_param: Vec<bool> = if let Some(t) = self.view.fn_by_def(target) {
                    t.params
                        .iter()
                        .map(|p| p.mode == hir::ParamMode::View && matches!(p.ty, Ty::List(_) | Ty::Array(_)))
                        .collect()
                } else if let Some(x) = self.view.external_by_def(target) {
                    x.params
                        .iter()
                        .zip(x.modes.iter())
                        .map(|(ty, m)| *m == hir::ParamMode::View && matches!(ty, Ty::List(_) | Ty::Array(_)))
                        .collect()
                } else {
                    Vec::new()
                };
                // PLAN-972 (T-03): str-borrowed callee params take the
                // operand's VIEW form (owned temps borrow through
                // `.as_str()`; already-borrowed params pass as-is).
                let str_view_param: Vec<bool> = if let Some(t) = self.view.fn_by_def(target) {
                    t.params
                        .iter()
                        .map(|p| {
                            matches!(p.ty, Ty::Str | Ty::StrOwned)
                                && p.mode != hir::ParamMode::MoveOwn
                        })
                        .collect()
                } else {
                    Vec::new()
                };
                let mut args = Vec::new();
                // PLAN-1115 (T-05): the callee's param modes drive both the
                // by-value classification and the variant-clone wrap below.
                let modes: Vec<hir::ParamMode> = self
                    .view
                    .fn_by_def(target)
                    .map(|t| t.params.iter().map(|p| p.mode).collect())
                    .or_else(|| self.view.external_by_def(target).map(|x| x.modes.clone()))
                    .unwrap_or_default();
                let param_tys: Vec<Ty> = self
                    .view
                    .fn_by_def(target)
                    .map(|t| t.params.iter().map(|p| p.ty).collect())
                    .or_else(|| self.view.external_by_def(target).map(|x| x.params.clone()))
                    .unwrap_or_default();
                let mut cloned_args: Vec<usize> = Vec::new();
                for (i, a) in eval_args.iter().enumerate() {
                    let param_idx = if fn_call && !bindings.is_empty() {
                        bindings
                            .iter()
                            .find(|b| b.arg as usize == i)
                            .map(|b| b.param as usize)
                            .unwrap_or(i)
                    } else {
                        i
                    };
                    let v = if str_view_param.get(param_idx).copied().unwrap_or(false) {
                        self.operand_str_view(*a, out)?
                    } else if modes.get(param_idx) == Some(&hir::ParamMode::MutBorrow)
                        && matches!(
                            &self.f.body.exprs[a.0 as usize].kind,
                            hir::ExprKind::FieldGet { .. } | hir::ExprKind::BorrowView { .. }
                        )
                    {
                        self.place_mut_chain(*a, out)?
                    } else {
                        self.expr(*a, out)?
                    };
                    if shared_list_param.get(param_idx).copied().unwrap_or(false) {
                        // PLAN-972 (T-02 map slice): an arg that is itself
                        // the bare name of a View-List param ALREADY renders
                        // as `&'a mut A2xList` — pass it bare (Rust
                        // reborrows at the argument position). Wrapping it
                        // in `&mut` would borrow the binding itself
                        // (E0596), not the list — the same discipline the
                        // BorrowMut arm below applies to place refs.
                        // PLAN-1115 (T-02): an ALIAS binding (a
                        // `&mut A2xList` local) passes bare the same way.
                        let bare_param = matches!(&v, RExpr::Local(n) if self.shared_list_params.contains(n))
                            || matches!(
                                &self.f.body.exprs[a.0 as usize].kind,
                                hir::ExprKind::ReadLocal { local }
                                    if self.borrow_list_locals.contains(&local.0)
                            )
                            // PLAN-1168 T-03: a FIELD place already lowered
                            // to an exclusive borrow (`&mut self.tags`) is
                            // the list operand itself — wrapping it again
                            // produced `&mut (&mut ...)` behind `&self`.
                            || matches!(&v, RExpr::RefMut { .. });
                        if !bare_param {
                            let shared_borrow_value = matches!(&v, RExpr::Ref { .. })
                                || matches!(
                                    &self.f.body.exprs[a.0 as usize].kind,
                                    hir::ExprKind::ListGet { list, .. }
                                        if !matches!(
                                            root_ty_of(self, *list).ok(),
                                            Some(Ty::Dyn | Ty::Object(_))
                                        )
                                );
                            if shared_borrow_value {
                                // PLAN-1360 T-02 (D-1346-03): a borrowed element
                                // view (`a[0]` from `ListGet`) is `&A2xList<E>`;
                                // binding a shared alias handle once preserves
                                // single evaluation, owner liveness/cleanup,
                                // and `&mut A2xList<E>` view passing.
                                let list_ty = self
                                    .view
                                    .resolve_use_ty(self.f.body.exprs[a.0 as usize].ty)?;
                                if self.lang_channel {
                                    let seq = self.copy_seq;
                                    self.copy_seq += 1;
                                    let name = format!("e{}_lc_{}", a.0, seq);
                                    out.push(RStmt::CollLet {
                                        name: name.clone(),
                                        ty_str: rust_ty_str(self.view, list_ty),
                                        mutable: true,
                                        init: RExpr::PlainCall {
                                            func: "a2x_coll_list_alias".into(),
                                            args: vec![v],
                                        },
                                    });
                                    args.push(RExpr::RefMut {
                                        inner: Box::new(RExpr::Local(name)),
                                    });
                                } else if let Ty::List(list_id) | Ty::Array(list_id) = list_ty {
                                    let elem = self.view.list_elem(list_id)?;
                                    let call = RExpr::CollCall {
                                        func: "a2x_coll_list_clone".into(),
                                        turbo: Some(rust_ty_str(self.view, elem)),
                                        args: vec![v],
                                    };
                                    let temp = self.coll_temp_mut(
                                        *a,
                                        rust_ty_str(self.view, list_ty),
                                        call,
                                        out,
                                    )?;
                                    args.push(RExpr::RefMut {
                                        inner: Box::new(temp),
                                    });
                                } else {
                                    args.push(RExpr::RefMut { inner: Box::new(v) });
                                }
                            } else if self.field_of_view_record_param(*a) {
                                // PLAN-1168 T-03: a `&self` receiver cannot
                                // lend `&mut` to its fields. The callee's
                                // contract is READ-ONLY over the immutable
                                // receiver, so lend a CLONE instead (AV
                                // readers observe the same values).
                                let place = match v {
                                    RExpr::Ref { .. } => v,
                                    RExpr::RefMut { inner } => RExpr::Ref { inner },
                                    other => RExpr::Ref {
                                        inner: Box::new(other),
                                    },
                                };
                                let list_ty = self
                                    .view
                                    .resolve_use_ty(self.f.body.exprs[a.0 as usize].ty)?;
                                if let Ty::List(list_id) | Ty::Array(list_id) = list_ty {
                                    let elem = self.view.list_elem(list_id)?;
                                    let call = RExpr::CollCall {
                                        func: "a2x_coll_list_clone".into(),
                                        turbo: Some(rust_ty_str(self.view, elem)),
                                        args: vec![place],
                                    };
                                    let temp = self.coll_temp_mut(
                                        *a,
                                        rust_ty_str(self.view, list_ty),
                                        call,
                                        out,
                                    )?;
                                    args.push(RExpr::RefMut {
                                        inner: Box::new(temp),
                                    });
                                } else {
                                    args.push(RExpr::RefMut {
                                        inner: Box::new(place),
                                    });
                                }
                            } else {
                                args.push(RExpr::RefMut { inner: Box::new(v) });
                            }
                        } else {
                            args.push(v);
                        }
                    } else if modes.get(param_idx) == Some(&hir::ParamMode::View)
                        && matches!(param_tys.get(param_idx), Some(Ty::Record(_)))
                    {
                        if matches!(&v, RExpr::Ref { .. }) || self.is_borrowed_record_expr(*a) {
                            args.push(v);
                        } else {
                            args.push(RExpr::Ref { inner: Box::new(v) });
                        }
                    } else if modes.get(param_idx) == Some(&hir::ParamMode::View)
                        && matches!(param_tys.get(param_idx), Some(Ty::Dyn | Ty::Object(_)))
                    {
                        // Rust carries dynamic view arguments by value. Share
                        // the handle while the caller's binding remains live.
                        let (owned, _) = self.ensure_owned_dyn(*a, param_tys[param_idx], v, out);
                        args.push(owned);
                    } else if modes.get(param_idx) == Some(&hir::ParamMode::View)
                        && matches!(param_ty_cache(&self, target, param_idx), Some(Ty::Variant(_)))
                    {
                        // PLAN-1115 (T-05): a variant passed under View mode
                        // crosses BY VALUE — clone at the call (the source
                        // stays live; AV's call-site clone semantics).
                        let vid = match root_ty_of(self, *a).ok() {
                            Some(Ty::Variant(v)) => Some(v),
                            _ => None,
                        };
                        let cloned = match vid.and_then(|v| self.view.variant(v)) {
                            Some(vv) => RExpr::Call {
                                func: format!("a2x_coll_clone_{}", rust_variant_name(&vv.name)),
                                args: vec![RExpr::Ref { inner: Box::new(v) }],
                            },
                            None => v,
                        };
                        args.push(cloned);
                    } else if modes.get(param_idx) == Some(&hir::ParamMode::MoveOwn)
                        && matches!(
                            self.f.body.exprs[a.0 as usize].kind,
                            hir::ExprKind::ReadLocal { local } if self.should_clone_owned_local(local.0)
                        )
                    {
                        // PLAN-1145 T-02: the source binding is read again
                        // after this call (`base(p) + derived(p)`) — hand
                        // the callee a copy and keep the caller's value
                        // live, matching AV's handle semantics. The consumed
                        // bookkeeping below skips this index.
                        let local = match self.f.body.exprs[a.0 as usize].kind {
                            hir::ExprKind::ReadLocal { local } => local,
                            _ => unreachable!(),
                        };
                        match self.copy_for_live_source(id, local.0, v.clone(), out) {
                            Some(cloned) => {
                                cloned_args.push(i);
                                args.push(cloned);
                            }
                            // no copy helper: keep the move and its
                            // use-after-move bookkeeping
                            None => args.push(RExpr::Local(self.local_name_of(local))),
                        }
                    } else {
                        args.push(v);
                    }
                }
                let ty = self.view.resolve_use_ty(e.ty)?;
                // PLAN-1115 (T-05): an OWNED local moved by value into a
                // callee (MoveOwn params) is the callee's from the call on
                // — its caller-side error free drops out of this wrap and
                // later reads reject by name (the whole-root transfer).
                let mut consumed_names: Vec<String> = Vec::new();
                if fn_call {
                    for (i, a) in eval_args.iter().enumerate() {
                        let param_idx = if !bindings.is_empty() {
                            bindings
                                .iter()
                                .find(|b| b.arg as usize == i)
                                .map(|b| b.param as usize)
                                .unwrap_or(i)
                        } else {
                            i
                        };
                        // by-value = MoveOwn, or a View param whose type is
                        // NOT in the borrowing set (variants pass by value).
                        let by_value = modes.get(param_idx) == Some(&hir::ParamMode::MoveOwn);
                        if !by_value || cloned_args.contains(&i) {
                            continue;
                        }
                        match &self.f.body.exprs[a.0 as usize].kind {
                            hir::ExprKind::ReadLocal { local } => {
                                if self
                                    .local_ty(*local)
                                    .ok()
                                    .and_then(|t| self.owned_kind_of_ty(t))
                                    .is_some()
                                {
                                    consumed_names.push(self.local_name_of(*local));
                                    self.moved_locals.insert(local.0);
                                }
                            }
                            hir::ExprKind::Move { inner } => {
                                if let hir::ExprKind::ReadLocal { local } =
                                    &self.f.body.exprs[inner.0 as usize].kind
                                {
                                    if self
                                        .local_ty(*local)
                                        .ok()
                                        .and_then(|t| self.owned_kind_of_ty(t))
                                        .is_some()
                                    {
                                        consumed_names.push(self.local_name_of(*local));
                                        self.moved_locals.insert(local.0);
                                    }
                                } else if let Some(RExpr::Local(n)) = args.get(i) {
                                    consumed_names.push(n.clone());
                                }
                            }
                            _ => {
                                // a materialized temp (e{id}) whose value
                                // moved — drop its error free too (never
                                // re-evaluate `*a`)
                                if let Some(RExpr::Local(n)) = args.get(i) {
                                    consumed_names.push(n.clone());
                                }
                            }
                        }
                    }
                }
                let mut args = args;
                if fn_call && !bindings.is_empty() {
                    // PLAN-1115 (T-02): named/reordered calls place by the
                    // HIR binding map — `sub(b: f(), a: g())` evaluates in
                    // source order (the temps above) but binds by NAME.
                    let n = bindings
                        .iter()
                        .map(|b| b.param as usize + 1)
                        .max()
                        .unwrap_or(0);
                    let mut placed: Vec<Option<RExpr>> = (0..n).map(|_| None).collect();
                    for b in bindings {
                        let v = args.get(b.arg as usize).cloned().ok_or_else(|| {
                            A2xReject::new("a2x.internal", "call binding arg out of range")
                        })?;
                        placed[b.param as usize] = Some(v);
                    }
                    args = placed
                        .into_iter()
                        .collect::<Option<Vec<_>>>()
                        .ok_or_else(|| {
                            A2xReject::new("a2x.internal", "call binding missing a param slot")
                        })?;
                }
                if let Some(name) = trace_name {
                    // PLAN-1115 (T-02): the authorized trace marks are the
                    // INFALLIBLE effect node (`RExpr::Trace`) — `RExpr::Call`
                    // is a fallible root by contract and would grow a `?`.
                    self.coll_temp_plain(
                        id,
                        rust_ty_str(self.view, ty),
                        RExpr::Trace { func: name },
                        out,
                    )
                } else if consumed_names.is_empty() {
                    let call = RExpr::Call { func, args };
                    self.coll_temp(id, rust_ty_str(self.view, ty), call, out)
                } else {
                    // consumed owned args: fallible temp with the filtered
                    // error frees (the callee owns them from here on)
                    let call = RExpr::Call { func, args };
                    let name = format!("e{}", id.0);
                    let frees: Vec<(String, String)> = self
                        .err_frees_of(id.0)
                        .into_iter()
                        .filter(|(n, _)| !consumed_names.contains(n))
                        .collect();
                    let init = if let Some((kind, msg, label)) =
                        self.protected.clone().filter(|_| self.lang_channel)
                    {
                        RExpr::WrapIntercept(Box::new(crate::lower::WrapInterceptData {
                            inner: call,
                            frees,
                            kind,
                            msg,
                            label,
                        }))
                    } else {
                        self.propagate(call, frees)
                    };
                    out.push(RStmt::CollLet {
                        name: name.clone(),
                        ty_str: rust_ty_str(self.view, ty),
                        mutable: self.temp_needs_mut(id),
                        init,
                    });
                    Ok(RExpr::Local(name))
                }
            }
            hir::ExprKind::StrLit { value } => {
                // borrowed literal; owned positions promote via the parent
                Ok(RExpr::StrLit(value))
            }
            hir::ExprKind::TextLen { operand } => {
                let o = self.operand_str_view(operand, out)?;
                self.coll_temp(
                    id,
                    "i32".into(),
                    RExpr::StrFn {
                        func: "a2x_str_len".into(),
                        args: vec![o],
                    },
                    out,
                )
            }
            hir::ExprKind::TextClone { operand } => {
                let o = self.operand_str_view(operand, out)?;
                self.coll_temp(
                    id,
                    "A2xStr".into(),
                    RExpr::StrFn {
                        func: "a2x_str_clone".into(),
                        args: vec![o],
                    },
                    out,
                )
            }
            hir::ExprKind::TextToBorrowed { operand } => {
                // PLAN-968: the scheduler f-string chain borrows owned
                // parts — a plain as_str view, no ownership transfer.
                let o = self.operand_str_view(operand, out)?;
                Ok(o)
            }
            hir::ExprKind::TextDisplay { operand } => {
                let oty = root_ty_of(self, operand)?;
                // Event modules include the dynamic runtime even though
                // their functions use collections lowering.
                let dyn_display = (self.lang_channel || self.view.allows_event_text_display())
                    && matches!(oty, Ty::Dyn | Ty::Nil | Ty::Object(_));
                // PLAN-1168 T-03: the ordinary face's `?int` display — AV
                // renders the PAYLOAD of `Some` (e.g. an f-string `$val`),
                // never a variant name. Only the Some(i32)/None shape is
                // synthesized by the printer.
                let option_display = if self.lang_channel {
                    match oty {
                        Ty::Variant(vid) => self.view.variant(vid).and_then(|v| {
                            let names: Vec<&str> = v.arms.iter().map(|a| a.name.as_str()).collect();
                            let some_i32 = v
                                .arms
                                .iter()
                                .any(|a| a.name == "Some" && matches!(a.payload, Some(Ty::I32)));
                            (names == ["Some", "None"] && some_i32)
                                .then(|| format!("a2x_str_display_{}", rust_variant_name(&v.name)))
                        }),
                        _ => None,
                    }
                } else {
                    None
                };
                let option_func = option_display.is_some();
                let func: String = if let Some(f) = option_display {
                    f
                } else if dyn_display {
                    "a2x_str_display_dyn".to_string()
                } else if self.lang_channel {
                    match oty {
                        Ty::Bool => "a2x_str_display_bool".to_string(),
                        Ty::U64 => "a2x_str_display_u64".to_string(),
                        Ty::I64 => "a2x_str_display_i64".to_string(),
                        Ty::U32 => "a2x_str_display_u32".to_string(),
                        Ty::F64 => "a2x_str_display_f64".to_string(),
                        Ty::F32 => "a2x_str_display_f32".to_string(),
                        _ => "a2x_str_display_i32".to_string(),
                    }
                } else {
                    match oty {
                        Ty::U64 => "a2x_str_display_u64".to_string(),
                        Ty::I64 => "a2x_str_display_i64".to_string(),
                        Ty::F64 => "a2x_str_display_f64".to_string(),
                        Ty::F32 => "a2x_str_display_f32".to_string(),
                        _ => "a2x_str_display_i32".to_string(),
                    }
                };
                let o = self.expr(operand, out)?;
                let o = if option_func || (dyn_display && !self.is_borrowed_dyn_expr(operand)) {
                    // the synthesized helper takes the value by reference
                    RExpr::Ref { inner: Box::new(o) }
                } else {
                    o
                };
                self.coll_temp(
                    id,
                    "A2xStr".into(),
                    RExpr::StrFn {
                        func: func.into(),
                        args: vec![o],
                    },
                    out,
                )
            }
            hir::ExprKind::TextConcat { lhs, rhs } => {
                // PLAN-968: the scheduler f-string chain concatenates
                // borrowed parts into an owned buffer.
                let l = self.operand_str_view(lhs, out)?;
                let r = self.operand_str_view(rhs, out)?;
                self.coll_temp(
                    id,
                    "A2xStr".into(),
                    RExpr::StrFn {
                        func: "a2x_str_concat".into(),
                        args: vec![l, r],
                    },
                    out,
                )
            }
            hir::ExprKind::TextFromChar { operand } => {
                // PLAN-975 B1: the scheduler chain can materialize a
                // dynamic codepoint the same way (fresh owned 1-scalar).
                let o = self.expr(operand, out)?;
                self.coll_temp(
                    id,
                    "A2xStr".into(),
                    RExpr::StrFn {
                        func: "a2x_str_from_char".into(),
                        args: vec![o],
                    },
                    out,
                )
            }
            // ---- PLAN-1115 (T-03): the ordinary dynamic surface --------
            hir::ExprKind::NilLit => Ok(RExpr::PlainCall {
                func: "a2x_dyn_nil".into(),
                args: Vec::new(),
            }),
            hir::ExprKind::DynCast { operand, test_nil } => {
                let o = self.expr(operand, out)?;
                let from = root_ty_of(self, operand)?;
                let to = self.view.resolve_use_ty(e.ty)?;
                if test_nil {
                    // dyn -> bool: the nil test.
                    return self.coll_temp_plain(
                        id,
                        "bool".into(),
                        RExpr::PlainCall {
                            func: "a2x_dyn_is_nil".into(),
                            args: vec![RExpr::Ref { inner: Box::new(o) }],
                        },
                        out,
                    );
                }
                if matches!(from, Ty::Dyn | Ty::Nil | Ty::Object(_))
                    && matches!(to, Ty::Dyn | Ty::Nil | Ty::Object(_))
                {
                    // already the dynamic representation
                    return Ok(o);
                }
                if matches!(to, Ty::Dyn | Ty::Nil | Ty::Object(_)) {
                    // Packing a list reads it and preserves its live binding.
                    return self.pack_expr_to_dyn(operand, o, from, out);
                }
                // Dyn -> T: the checked recover (type mismatch = DynType).
                if matches!(to, Ty::Record(_)) {
                    let mut decoders = std::collections::BTreeMap::new();
                    let func = dyn_record_decoder(self.view, to, &mut decoders)?;
                    for helper in decoders.into_values() {
                        self.emit_raw_fn_once(out, helper);
                    }
                    return self.coll_temp(
                        id,
                        rust_ty_str(self.view, to),
                        RExpr::Call {
                            func,
                            args: vec![RExpr::Ref { inner: Box::new(o) }, RExpr::I32Lit(0)],
                        },
                        out,
                    );
                }
                let func = if let Ty::List(list) | Ty::Array(list) = to {
                    self.dyn_list_recovery(list, out)?
                } else {
                    dyn_scalar_recovery(to).map(str::to_owned).ok_or_else(|| {
                        A2xReject::unsupported_op(format!(
                            "dyn recover to `{}` awaits the dyn-conversion unit (PLAN-1115 debt)",
                            to.as_str()
                        ))
                    })?
                };
                let rust_ty = rust_ty_str(self.view, to);
                let call = RExpr::Call {
                    func,
                    args: vec![RExpr::Ref { inner: Box::new(o) }],
                };
                if matches!(to, Ty::List(_) | Ty::Array(_)) {
                    self.coll_temp_mut(id, rust_ty, call, out)
                } else {
                    self.coll_temp(id, rust_ty, call, out)
                }
            }
            hir::ExprKind::ObjectCtor {
                eval_args, keys, ..
            } => {
                // source-order entry values (each dyn-packed by its own
                // type), then the shared map handle; static keys only.
                let mut vals = Vec::new();
                for a in &eval_args {
                    let v = self.expr(*a, out)?;
                    let aty = root_ty_of(self, *a)?;
                    vals.push(self.pack_expr_to_dyn(*a, v, aty, out)?);
                }
                let obj_name = format!("e{}_obj", id.0);
                out.push(RStmt::CollLet {
                    name: obj_name.clone(),
                    ty_str: "A2xObject".into(),
                    mutable: false,
                    init: RExpr::PlainCall {
                        func: "a2x_obj_new".into(),
                        args: Vec::new(),
                    },
                });
                for (k, v) in keys.iter().zip(vals.into_iter()) {
                    out.push(RStmt::EvalExpr {
                        expr: RExpr::PlainCall {
                            func: "a2x_obj_init".into(),
                            args: vec![
                                RExpr::Ref {
                                    inner: Box::new(RExpr::Local(obj_name.clone())),
                                },
                                key_lit(k),
                                v,
                            ],
                        },
                    });
                }
                self.coll_temp_plain(
                    id,
                    "A2xDyn".into(),
                    RExpr::PlainCall {
                        func: "a2x_dyn_object".into(),
                        args: vec![RExpr::Local(obj_name)],
                    },
                    out,
                )
            }
            hir::ExprKind::ObjectGet { base, key } => {
                let b = self.expr(base, out)?;
                let k = self.expr(key, out)?;
                let kty = root_ty_of(self, key)?;
                let k = self.pack_expr_to_dyn(key, k, kty, out)?;
                self.coll_temp(
                    id,
                    "A2xDyn".into(),
                    RExpr::Call {
                        func: "a2x_dyn_get".into(),
                        args: vec![
                            RExpr::Ref { inner: Box::new(b) },
                            RExpr::Ref { inner: Box::new(k) },
                        ],
                    },
                    out,
                )
            }
            hir::ExprKind::ObjectSet { base, key, value } => {
                let b = self.expr(base, out)?;
                let k = self.expr(key, out)?;
                let kty = root_ty_of(self, key)?;
                let k = self.pack_expr_to_dyn(key, k, kty, out)?;
                let v = self.expr(value, out)?;
                let vty = root_ty_of(self, value)?;
                let v = self.pack_expr_to_dyn(value, v, vty, out)?;
                out.push(RStmt::EvalExpr {
                    expr: self.wrap(
                        id,
                        RExpr::Call {
                            func: "a2x_dyn_set".into(),
                            args: vec![
                                RExpr::Ref { inner: Box::new(b) },
                                RExpr::Ref { inner: Box::new(k) },
                                v,
                            ],
                        },
                    ),
                });
                Ok(RExpr::UnitExpr)
            }
            hir::ExprKind::RecordCtor {
                record,
                eval_args,
                bindings,
            } => {
                // source-order argument temps first (owned/promoted values
                // materialize exactly where the facts model them)
                let rec = self
                    .view
                    .record(record.0)
                    .ok_or_else(|| A2xReject::new("a2x.internal", "record out of range"))?;
                let mut arg_vals: Vec<RExpr> = Vec::new();
                for a in &eval_args {
                    let mut val = self.owned_or_plain_child(*a, out)?;
                    // PLAN-1168 T-03: an owned text field receiving a
                    // borrowed VIEW (a `str` param/local read renders `&str`)
                    // copies; values that already produce an owned A2xStr
                    // (literal promotion, clone/concat) pass through.
                    let field_ty = bindings
                        .iter()
                        .find(|b| eval_args.get(b.arg as usize) == Some(a))
                        .and_then(|b| rec.fields.get(b.field as usize))
                        .map(|f| f.ty);
                    if let Some(fty @ (Ty::List(_) | Ty::Array(_))) = field_ty {
                        val = self.ensure_owned_list(*a, fty, val, out)?;
                    }
                    let promoted =
                        matches!(field_ty, Some(Ty::StrOwned)) && self.text_operand_is_view(*a);
                    if promoted {
                        let seq = self.copy_seq;
                        self.copy_seq += 1;
                        let name = format!("e{}_own_{}", a.0, seq);
                        out.push(RStmt::CollLet {
                            name: name.clone(),
                            ty_str: "A2xStr".into(),
                            mutable: false,
                            init: self.wrap(
                                *a,
                                RExpr::StrFn {
                                    func: "a2x_str_to_owned".into(),
                                    args: vec![val],
                                },
                            ),
                        });
                        arg_vals.push(RExpr::Local(name));
                    } else {
                        if !matches!(&val, RExpr::Local(_))
                            && field_ty.is_some_and(|t| self.owned_kind_of_ty(t).is_some())
                        {
                            let ty = field_ty.unwrap();
                            let name = format!("e{}", a.0);
                            out.push(RStmt::CollLet {
                                name: name.clone(),
                                ty_str: rust_ty_str(self.view, ty),
                                mutable: true,
                                init: val,
                            });
                            val = RExpr::Local(name);
                        }
                        arg_vals.push(val);
                    }
                }
                // ctor charge (fallible; frees = the pending arg temps)
                out.push(RStmt::EvalExpr {
                    expr: self.wrap(
                        id,
                        RExpr::CollCall {
                            func: "a2x_coll_charge_ctor".into(),
                            turbo: None,
                            args: Vec::new(),
                        },
                    ),
                });
                let rname = rust_record_name(&rec.name);
                // PLAN-1115 (T-02): a whole owned LOCAL moved into a field
                // dies here — later error-path/exit frees of its name are
                // stale (the record owns the value from this point on).
                for b in &bindings {
                    let field_owned = rec
                        .fields
                        .get(b.field as usize)
                        .map(|f| f.ty)
                        .is_some_and(|t| self.owned_kind_of_ty(t).is_some());
                    if !field_owned {
                        continue;
                    }
                    if let (Some(hir::ExprKind::ReadLocal { local }), Some(RExpr::Local(arg_name))) =
                        (
                            eval_args
                                .get(b.arg as usize)
                                .map(|a| &self.f.body.exprs[a.0 as usize].kind),
                            arg_vals.get(b.arg as usize),
                        )
                    {
                        if arg_name == &self.local_name_of(*local) {
                            self.moved_locals.insert(local.0);
                        }
                    }
                }
                let mut fields = Vec::new();
                for b in &bindings {
                    let fname = rec
                        .fields
                        .get(b.field as usize)
                        .map(|f| format!("f_{}", sanitize(&f.name)))
                        .unwrap_or_else(|| format!("f{}", b.field));
                    let v = arg_vals
                        .get(b.arg as usize)
                        .cloned()
                        .unwrap_or(RExpr::I32Lit(0));
                    fields.push((fname, v));
                }
                let ctor = RExpr::RecCtor {
                    record: rname,
                    fields,
                };
                if self.temp_kind_of(e).is_some() {
                    let ty = self.view.resolve_use_ty(e.ty)?;
                    self.coll_temp_plain(id, rust_ty_str(self.view, ty), ctor, out)
                } else {
                    Ok(ctor)
                }
            }
            hir::ExprKind::FieldGet { base, path } => {
                let b = self.expr(base, out)?;
                let base_ty = self
                    .view
                    .resolve_use_ty(self.f.body.exprs[base.0 as usize].ty)?;
                let (names, fty) = self.resolve_field_names(base_ty, &path)?;
                // PLAN-1115 (T-02): a container (List) field READ is an
                // ALIAS on the ordinary face (AV handles share; the
                // resolver's place hoists rely on write-through). The Rust
                // representation is an exclusive mutable borrow of the
                // field path — never a copy (independence needs an
                // explicit `.clone()`).
                if matches!(fty, Ty::List(_) | Ty::Array(_)) {
                    let fp = RExpr::FieldPath {
                        base: Box::new(b),
                        path: names,
                    };
                    // PLAN-1168 T-03: a `&self` receiver cannot lend its
                    // field as `&mut`; the read CLONES (an immutable
                    // receiver's field is read-only by contract).
                    if self.field_of_view_record_param(id) || self.is_borrowed_record_expr(base) {
                        let list_ty = self.view.resolve_use_ty(e.ty)?;
                        if let Ty::List(lid) | Ty::Array(lid) = list_ty {
                            let elem = self.view.list_elem(lid)?;
                            let call = RExpr::CollCall {
                                func: "a2x_coll_list_clone".into(),
                                turbo: Some(rust_ty_str(self.view, elem)),
                                args: vec![RExpr::Ref {
                                    inner: Box::new(fp),
                                }],
                            };
                            return self.coll_temp(id, rust_ty_str(self.view, list_ty), call, out);
                        }
                    }
                    return Ok(RExpr::RefMut {
                        inner: Box::new(fp),
                    });
                }
                // PLAN-1115 (T-05): an OWNED field read (text / record /
                // variant) CLONES — a partial move out of the record would
                // kill later whole-record borrows; reading is an rvalue
                // copy.
                match fty {
                    Ty::StrOwned => {
                        let fp = RExpr::FieldPath {
                            base: Box::new(b),
                            path: names,
                        };
                        return self.coll_temp(
                            id,
                            "A2xStr".into(),
                            RExpr::Call {
                                func: "a2x_str_clone".into(),
                                args: vec![RExpr::AsStr {
                                    val: Box::new(fp),
                                    owned: true,
                                }],
                            },
                            out,
                        );
                    }
                    Ty::Record(rid) | Ty::Variant(rid) => {
                        let name = if matches!(fty, Ty::Record(_)) {
                            self.view.record(rid).map(|r| rust_record_name(&r.name))
                        } else {
                            self.view.variant(rid).map(|v| rust_variant_name(&v.name))
                        };
                        if let Some(name) = name {
                            let fp = RExpr::FieldPath {
                                base: Box::new(b),
                                path: names,
                            };
                            return self.coll_temp(
                                id,
                                rust_ty_str(self.view, fty),
                                RExpr::Call {
                                    func: format!("a2x_coll_clone_{name}"),
                                    args: vec![RExpr::Ref {
                                        inner: Box::new(fp),
                                    }],
                                },
                                out,
                            );
                        }
                    }
                    Ty::Dyn | Ty::Nil | Ty::Object(_) => {
                        let fp = RExpr::FieldPath {
                            base: Box::new(b),
                            path: names,
                        };
                        return self.coll_temp(
                            id,
                            "A2xDyn".into(),
                            RExpr::Call {
                                func: "a2x_dyn_share".into(),
                                args: vec![RExpr::Ref {
                                    inner: Box::new(fp),
                                }],
                            },
                            out,
                        );
                    }
                    _ => {}
                }
                Ok(RExpr::FieldPath {
                    base: Box::new(b),
                    path: names,
                })
            }
            hir::ExprKind::BorrowView { base } => {
                let inner = self.expr(base, out)?;
                if let RExpr::Local(n) = &inner {
                    if self.shared_list_params.contains(n) {
                        return Ok(inner);
                    }
                }
                Ok(RExpr::Ref {
                    inner: Box::new(inner),
                })
            }
            hir::ExprKind::BorrowMut { local } => {
                let n = self.local_name_of(local);
                if self.shared_list_params.contains(&n) {
                    return Ok(RExpr::Local(n));
                }
                // PLAN-1145 T-02: a `mut` param binding already renders as
                // `&'a mut T`; `.mut` on it is a REBORROW — pass the
                // binding bare (Rust reborrows at the argument position).
                // `&mut l0_t` would borrow the BINDING, which is not
                // declared `mut` (E0596), not the record behind it.
                let already_exclusive = self
                    .f
                    .body
                    .locals
                    .get(local.0 as usize)
                    .map(|d| {
                        d.param_mode == hir::ParamMode::MutBorrow
                            || self.borrow_list_locals.contains(&local.0)
                    })
                    .unwrap_or(false);
                if already_exclusive {
                    return Ok(RExpr::Local(n));
                }
                Ok(RExpr::RefMut {
                    inner: Box::new(RExpr::Local(n)),
                })
            }
            hir::ExprKind::Move { inner } => {
                // PLAN-1115 (T-03): the whole-root transfer KILLS the
                // source local — lower the read FIRST, then record the
                // kill; any later read rejects by name (the AV lane's
                // mir.use-after-move equivalent).
                // PLAN-1145 T-02: EXCEPT when the frontend passes a record
                // to a by-value spec parameter (an implicit wrapper, no
                // `.move` in source): the caller's binding stays live in
                // AV (`base(p) + derived(p)`), so hand over a copy instead
                // of killing a root that is read again.
                let v = self.expr(inner, out)?;
                if let hir::ExprKind::ReadLocal { local } =
                    &self.f.body.exprs[inner.0 as usize].kind
                {
                    // PLAN-1360 T-03 (D-1346-04): an explicit `.move` kills
                    // `List`/`Array`/`StrOwned` and resource records just like
                    // AV's `mir.use-after-move`. A borrowed record parameter
                    // (e.g. Map.set's value) is &T in Rust. Its recipient needs
                    // an owned copy even when the source binding dies.
                    let must_kill = matches!(
                        self.local_ty(*local),
                        Ok(Ty::List(_) | Ty::Array(_) | Ty::StrOwned | Ty::ExternHandle(_))
                    ) || self
                        .local_ty(*local)
                        .is_ok_and(|ty| self.ty_contains_extern_handle(ty))
                        || matches!(
                            self.local_ty(*local),
                            Ok(Ty::Record(rid)) if self.view.record(rid).is_some_and(|r| r.resource)
                        );
                    if self.is_borrowed_record_param(local.0)
                        || (!must_kill && self.should_clone_owned_local(local.0))
                    {
                        if let Some(cloned) = self.copy_for_live_source(id, local.0, v.clone(), out) {
                            if must_kill {
                                self.moved_locals.insert(local.0);
                            }
                            return Ok(cloned);
                        }
                    }
                    // no copy helper or explicit resource move: record the kill
                    // so later reads reject with `use-after-move`.
                    self.moved_locals.insert(local.0);
                }
                Ok(v)
            }
            // PLAN-1115 (T-05): the ordinary face's independent copy —
            // containers deep-clone (element shares for Rc payloads), the
            // dynamic value deep-copies.
            hir::ExprKind::OwnedClone { operand } => {
                let o = self.expr(operand, out)?;
                let oty = root_ty_of(self, operand)?;
                match oty {
                    Ty::List(list_ty) | Ty::Array(list_ty) => {
                        let elem = self.view.list_elem(list_ty).ok();
                        self.coll_temp(
                            id,
                            rust_ty_str(self.view, oty),
                            RExpr::CollCall {
                                func: "a2x_coll_list_clone".into(),
                                turbo: elem.map(|e| rust_ty_str(self.view, e)),
                                args: vec![RExpr::Ref { inner: Box::new(o) }],
                            },
                            out,
                        )
                    }
                    Ty::Dyn | Ty::Nil | Ty::Object(_) => {
                        let ty = self.view.resolve_use_ty(e.ty)?;
                        self.coll_temp(
                            id,
                            rust_ty_str(self.view, ty),
                            RExpr::Call {
                                func: "a2x_dyn_deep".into(),
                                args: vec![RExpr::Ref { inner: Box::new(o) }],
                            },
                            out,
                        )
                    }
                    // owned text clones through the runtime view helper;
                    // records ride their generated deep-clone helper.
                    Ty::StrOwned | Ty::Str => {
                        let sv = self.operand_str_view(operand, out)?;
                        self.coll_temp(
                            id,
                            "A2xStr".into(),
                            RExpr::Call {
                                func: "a2x_str_clone".into(),
                                args: vec![sv],
                            },
                            out,
                        )
                    }
                    Ty::ExternHandle(_) => {
                        return Err(A2xReject::unsupported_op(
                            "cannot clone droppable external handle",
                        ));
                    }
                    Ty::Record(rec_id) => {
                        let rec = self.view.record(rec_id).ok_or_else(|| {
                            A2xReject::new("a2x.internal", "record out of range in OwnedClone")
                        })?;
                        let func = format!("a2x_coll_clone_{}", rust_record_name(&rec.name));
                        self.coll_temp(
                            id,
                            rust_ty_str(self.view, oty),
                            RExpr::Call {
                                func,
                                args: vec![RExpr::Ref { inner: Box::new(o) }],
                            },
                            out,
                        )
                    }
                    Ty::Variant(var_id) => {
                        let var = self.view.variant(var_id).ok_or_else(|| {
                            A2xReject::new("a2x.internal", "variant out of range in OwnedClone")
                        })?;
                        let func = format!("a2x_coll_clone_{}", rust_variant_name(&var.name));
                        self.coll_temp(
                            id,
                            rust_ty_str(self.view, oty),
                            RExpr::Call {
                                func,
                                args: vec![RExpr::Ref { inner: Box::new(o) }],
                            },
                            out,
                        )
                    }
                    other => Err(A2xReject::unsupported_op(format!(
                        "owned clone of `{}` awaits the copy unit (PLAN-1115 debt)",
                        other.as_str()
                    ))),
                }
            }
            // PLAN-1115 (T-02): explicit deep clone (PLAN-782) rides the
            // collections family — the same per-record generated helper
            // set as the record-text lane (one allocation per non-empty
            // owned Str field; fallible: Resource).
            hir::ExprKind::RecordClone { record, base } => {
                let rec = self.view.record(record.0).ok_or_else(|| {
                    A2xReject::new("a2x.internal", "unknown record type in RecordClone")
                })?;
                if !self.clones.contains(&record.0) {
                    self.clones.push(record.0);
                }
                let b = self.expr(base, out)?;
                let rname = rust_record_name(&rec.name);
                self.coll_temp(
                    id,
                    rname.clone(),
                    RExpr::StrFn {
                        func: format!("a2x_coll_clone_{rname}"),
                        args: vec![RExpr::Ref { inner: Box::new(b) }],
                    },
                    out,
                )
            }
            hir::ExprKind::ArrayNew { array, elems } => {
                let elem = self.view.array_elem(array.0)?;
                let len = self.view.array_len(array.0)?;
                let mut args = Vec::with_capacity(elems.len());
                for el in elems {
                    args.push(self.expr(el, out)?);
                }
                let call = RExpr::CollCall {
                    func: "a2x_coll_array_new".into(),
                    turbo: Some(format!("{}, {}", rust_ty_str(self.view, elem), len)),
                    args: vec![RExpr::CollCall {
                        func: "std::vec!".into(),
                        turbo: None,
                        args,
                    }],
                };
                let ty = self.view.resolve_use_ty(e.ty)?;
                self.coll_temp_plain(id, rust_ty_str(self.view, ty), call, out)
            }
            hir::ExprKind::ListNew { list } => {
                let elem = self.view.list_elem(list.0)?;
                let call = RExpr::CollCall {
                    func: "a2x_coll_list_new".into(),
                    turbo: Some(rust_ty_str(self.view, elem)),
                    args: Vec::new(),
                };
                let ty = self.view.resolve_use_ty(e.ty)?;
                self.coll_temp(id, rust_ty_str(self.view, ty), call, out)
            }
            hir::ExprKind::ListLen { list } => {
                // PLAN-1115 (T-05): a DYNAMIC list operand routes through
                // the dyn helpers (the shared-list len reads the buffer).
                if matches!(
                    root_ty_of(self, list).ok(),
                    Some(Ty::Dyn) | Some(Ty::Object(_))
                ) {
                    let b = self.expr(list, out)?;
                    return self.coll_temp(
                        id,
                        "i32".into(),
                        RExpr::PlainCall {
                            func: "a2x_dyn_list_len".into(),
                            args: vec![RExpr::Ref { inner: Box::new(b) }],
                        },
                        out,
                    );
                }
                let l = self.place_ref(list, false, out)?;
                // PLAN-973: pin through a temp — an exit sweep between the
                // lowering and the return would otherwise free the list
                // BEFORE this inline call renders (len()==0 bug).
                let call = RExpr::CollCall {
                    func: "a2x_coll_list_len".into(),
                    turbo: None,
                    args: vec![l],
                };
                self.coll_temp_plain(id, "i32".into(), call, out)
            }
            hir::ExprKind::ListPush { list, value } => {
                let l = self.place_mut_chain(list, out)?;
                let v = self.owned_or_plain_child(value, out)?;
                let v = self.owned_text_into_list(list, value, v, out)?;
                out.push(RStmt::EvalExpr {
                    expr: self.wrap_consume(
                        id,
                        value,
                        RExpr::CollCall {
                            func: "a2x_coll_list_push".into(),
                            turbo: None,
                            args: vec![l, v],
                        },
                    ),
                });
                Ok(RExpr::UnitExpr)
            }
            hir::ExprKind::ListInsert { list, index, value } => {
                let l = self.place_mut_chain(list, out)?;
                let i = self.list_index_i32(index, out)?;
                let v = self.owned_or_plain_child(value, out)?;
                let v = self.owned_text_into_list(list, value, v, out)?;
                out.push(RStmt::EvalExpr {
                    expr: self.wrap_consume(
                        id,
                        value,
                        RExpr::CollCall {
                            func: "a2x_coll_list_insert".into(),
                            turbo: None,
                            args: vec![l, i, v],
                        },
                    ),
                });
                Ok(RExpr::UnitExpr)
            }
            hir::ExprKind::ListSet { list, index, value } => {
                // PLAN-1103: a nested index-place (`m[i][j] = v`) must take
                // the checked EXCLUSIVE element view; a shared borrow view
                // made the inner list immutable.
                let l = self.place_mut_chain(list, out)?;
                let i = self.list_index_i32(index, out)?;
                let v = self.owned_or_plain_child(value, out)?;
                let v = self.owned_text_into_list(list, value, v, out)?;
                out.push(RStmt::EvalExpr {
                    expr: self.wrap_consume(
                        id,
                        value,
                        RExpr::CollCall {
                            func: "a2x_coll_list_set".into(),
                            turbo: None,
                            args: vec![l, i, v],
                        },
                    ),
                });
                Ok(RExpr::UnitExpr)
            }
            hir::ExprKind::ListGet { list, index } => {
                // PLAN-1115 (T-05): a DYNAMIC list operand routes through
                // the dyn get (the shared handle semantics).
                if matches!(
                    root_ty_of(self, list).ok(),
                    Some(Ty::Dyn) | Some(Ty::Object(_))
                ) {
                    let b = self.expr(list, out)?;
                    let i = self.expr(index, out)?;
                    let ity = root_ty_of(self, index)?;
                    let k = pack_to_dyn(self.view, i, ity)?;
                    let ty = self.view.resolve_use_ty(e.ty)?;
                    let inner = match ty {
                        Ty::Dyn | Ty::Object(_) => "A2xDyn",
                        Ty::I32 => "i32",
                        Ty::Bool => "bool",
                        _ => "A2xDyn",
                    };
                    let call = RExpr::Call {
                        func: "a2x_dyn_get".into(),
                        args: vec![
                            RExpr::Ref { inner: Box::new(b) },
                            RExpr::Ref { inner: Box::new(k) },
                        ],
                    };
                    if inner == "A2xDyn" {
                        return self.coll_temp(id, "A2xDyn".into(), call, out);
                    }
                    let rec = format!("a2x_dyn_as_{}", if inner == "i32" { "int" } else { "bool" });
                    let got = self.coll_temp(id, "A2xDyn".into(), call, out)?;
                    return self.coll_temp(
                        id,
                        inner.to_string(),
                        RExpr::Call {
                            func: rec,
                            args: vec![RExpr::Ref {
                                inner: Box::new(got),
                            }],
                        },
                        out,
                    );
                }
                let l = self.place_ref(list, false, out)?;
                let i = self.list_index_i32(index, out)?;
                let ty = self.view.resolve_use_ty(e.ty)?;
                if self.temp_kind_of(e).is_some() || !is_copy(ty) {
                    // owned-element read: the CHECKED VIEW (no materialization)
                    let elem = self.list_elem_of(list)?;
                    let call = RExpr::CollCall {
                        func: "a2x_coll_list_borrow_elem".into(),
                        turbo: None,
                        args: vec![l, i],
                    };
                    let name = format!("e{}", id.0);
                    let m = self.temp_needs_mut(id);
                    out.push(RStmt::CollLet {
                        name: name.clone(),
                        ty_str: format!("&{}", rust_ty_str(self.view, elem)),
                        mutable: m,
                        init: self.wrap(id, call),
                    });
                    Ok(RExpr::Local(name))
                } else {
                    let call = RExpr::CollCall {
                        func: "a2x_coll_list_get".into(),
                        turbo: None,
                        args: vec![l, i],
                    };
                    self.coll_temp(id, rust_ty_str(self.view, ty), call, out)
                }
            }
            hir::ExprKind::ListRemove { list, index } => {
                let l = self.place_mut_chain(list, out)?;
                let i = self.list_index_i32(index, out)?;
                let ty = self.view.resolve_use_ty(e.ty)?;
                let call = RExpr::CollCall {
                    func: "a2x_coll_list_remove".into(),
                    turbo: None,
                    args: vec![l, i],
                };
                self.coll_temp(id, rust_ty_str(self.view, ty), call, out)
            }
            hir::ExprKind::ListClear { list } => {
                let l = self.place_mut_chain(list, out)?;
                out.push(RStmt::EvalExpr {
                    expr: RExpr::CollCall {
                        func: "a2x_coll_list_clear".into(),
                        turbo: None,
                        args: vec![l],
                    },
                });
                Ok(RExpr::UnitExpr)
            }
            hir::ExprKind::ListSameRef { lhs, rhs } => {
                let l = if self.is_shared_place(lhs) {
                    self.place_ref(lhs, false, out)?
                } else {
                    let temp = self.expr(lhs, out)?;
                    RExpr::Ref { inner: Box::new(temp) }
                };
                let r = if self.is_shared_place(rhs) {
                    self.place_ref(rhs, false, out)?
                } else {
                    let temp = self.expr(rhs, out)?;
                    RExpr::Ref { inner: Box::new(temp) }
                };
                let call = RExpr::CollCall {
                    func: "a2x_coll_list_same_ref".into(),
                    turbo: None,
                    args: vec![l, r],
                };
                self.coll_temp_plain(id, "bool".into(), call, out)
            }
            hir::ExprKind::VariantCtor {
                variant,
                disc,
                payload,
            } => {
                let v = self
                    .view
                    .variant(variant.0)
                    .ok_or_else(|| A2xReject::new("a2x.internal", "variant out of range"))?;
                let arm = v
                    .arms
                    .get(disc as usize)
                    .ok_or_else(|| A2xReject::new("a2x.internal", "arm out of range"))?;
                let payload_expr = match payload {
                    Some(p) => {
                        let mut val = self.owned_or_plain_child(p, out)?;
                        // PLAN-1168 T-03: a generator state-field alias is a
                        // `&mut A2xList` param; an OWNED payload slot needs
                        // the value, so deep-clone the alias (AV's field read
                        // materializes a value there).
                        if let (Some(Ty::List(list_idx) | Ty::Array(list_idx)), Some(_alias)) =
                            (arm.payload, self.alias_list_local(p))
                        {
                            if !matches!(&val, RExpr::Local(n) if n.contains("_cp_") || n.contains("_lc_"))
                            {
                                if self.lang_channel {
                                    val = RExpr::PlainCall {
                                        func: "a2x_coll_list_alias".into(),
                                        args: vec![val],
                                    };
                                } else {
                                    let elem = self.view.list_elem(list_idx)?;
                                    let elem_text = rust_ty_str(self.view, elem);
                                    let call = RExpr::CollCall {
                                        func: "a2x_coll_list_clone".into(),
                                        turbo: Some(elem_text),
                                        args: vec![val],
                                    };
                                    val = self.wrap(p, call);
                                }
                            }
                        }
                        if !matches!(&val, RExpr::Local(_))
                            && arm.payload.is_some_and(|t| self.owned_kind_of_ty(t).is_some())
                        {
                            let pty = arm.payload.unwrap();
                            let name = format!("e{}", p.0);
                            out.push(RStmt::CollLet {
                                name: name.clone(),
                                ty_str: rust_ty_str(self.view, pty),
                                mutable: true,
                                init: val,
                            });
                            val = RExpr::Local(name);
                        }
                        Some(val)
                    }
                    None => None,
                };
                out.push(RStmt::EvalExpr {
                    expr: self.wrap(
                        id,
                        RExpr::CollCall {
                            func: "a2x_coll_charge_ctor".into(),
                            turbo: None,
                            args: Vec::new(),
                        },
                    ),
                });
                let vname = rust_variant_name(&v.name);
                let aname = sanitize(&arm.name);
                let ctor = RExpr::VariantCtorExpr {
                    variant: vname,
                    arm: aname,
                    payload: payload_expr.map(Box::new),
                };
                if self.temp_kind_of(e).is_some() {
                    let ty = self.view.resolve_use_ty(e.ty)?;
                    self.coll_temp_plain(id, rust_ty_str(self.view, ty), ctor, out)
                } else {
                    Ok(ctor)
                }
            }
            hir::ExprKind::VariantGuardTest { root, disc } => {
                let (vname, aname, has_payload) =
                    self.variant_arm(root_ty_of(self, root)?, disc)?;
                let r = self.expr(root, out)?;
                Ok(RExpr::VariantIs {
                    variant: vname,
                    arm: aname,
                    payload: has_payload,
                    root: Box::new(r),
                })
            }
            hir::ExprKind::VariantProject { root, disc } => {
                let (vname, aname, _) = self.variant_arm(root_ty_of(self, root)?, disc)?;
                let r = self.expr(root, out)?;
                // PLAN-1116 (T-02): a take out of a generator state field
                // — resolve the root temp's HIR initializer to its field
                // (the enclosing Assign's target registers the write-back
                // mapping). The HIR scan (not the emitted stmts) sees
                // through nested blocks.
                if let hir::ExprKind::ReadLocal { local: r } =
                    &self.f.body.exprs[root.0 as usize].kind
                {
                    if let Some(init) = self.hir_local_binding(*r) {
                        if let Some((state, field)) = self.state_field_of_expr(init) {
                            self.pending_project = Some((state, field, vname.clone()));
                        }
                    }
                }
                // PLAN-1145 T-02: a scrutinee that is projected more than
                // once (guard arm → next arm) must survive the take. Deep
                // clone it and take out of the clone; the source stays
                // live for the following arm's test/projection.
                let root_ty = root_ty_of(self, root)?;
                let has_handle = self.ty_contains_extern_handle(root_ty);
                let r = if let hir::ExprKind::ReadLocal { local: root_local } =
                    &self.f.body.exprs[root.0 as usize].kind
                {
                    if self.multi_project_roots.contains(&root_local.0) && !has_handle {
                        let clone_call = RExpr::Call {
                            func: format!("a2x_coll_clone_{}", vname),
                            args: vec![RExpr::Ref { inner: Box::new(r) }],
                        };
                        self.wrap(id, clone_call)
                    } else {
                        self.moved_locals.insert(root_local.0);
                        r
                    }
                } else {
                    r
                };
                let call = RExpr::VariantTake {
                    helper: format!("a2x_coll_take_{}_{}", vname, aname),
                    root: Box::new(r),
                };
                let ty = self.view.resolve_use_ty(e.ty)?;
                self.coll_temp(id, rust_ty_str(self.view, ty), call, out)
            }
            other => Err(A2xReject::unsupported_expr(format!(
                "expression kind `{:?}` outside the collections surface",
                other
            ))),
        }
    }

    /// A child in an owned-value slot: owned-producing children lower to
    /// their temps (by value); a literal promotes through
    /// `a2x_str_from_lit` into a named temp exactly where the facts model
    /// the pending; plain values pass through.
    fn owned_or_plain_child(
        &mut self,
        child: hir::ExprId,
        out: &mut Vec<RStmt>,
    ) -> Result<RExpr, A2xReject> {
        let ce = self
            .f
            .body
            .exprs
            .get(child.0 as usize)
            .ok_or_else(|| A2xReject::new("a2x.internal", "expr index out of range"))?;
        if let hir::ExprKind::StrLit { value } = &ce.kind {
            let name = format!("e{}", child.0);
            let m = self.temp_needs_mut(child);
            out.push(RStmt::CollLet {
                name: name.clone(),
                ty_str: "A2xStr".into(),
                mutable: m,
                init: self.wrap(
                    child,
                    RExpr::StrFn {
                        func: "a2x_str_from_lit".into(),
                        args: vec![RExpr::StrLit(value.clone())],
                    },
                ),
            });
            return Ok(RExpr::Local(name));
        }
        // PLAN-1116 (T-02): an owned slot CONSUMES its operand — a local
        // read here is a move (the yield-value into `Some(..)`, record
        // fields): the source dies and the verifier's exit-edge frees
        // must skip it. Marked moved AFTER the read is lowered (the
        // use-after-move guard must not see this very read).
        let ce_ty = ce.ty;
        let mut read_expr = child;
        while let Some(ex) = self.f.body.exprs.get(read_expr.0 as usize) {
            if let hir::ExprKind::DynCast { operand, test_nil: false } = ex.kind {
                let from_dyn = root_ty_of(self, operand)
                    .map(|t| matches!(t, Ty::Dyn | Ty::Nil | Ty::Object(_)))
                    .unwrap_or(false);
                let to_dyn = self
                    .view
                    .resolve_use_ty(ex.ty)
                    .map(|t| matches!(t, Ty::Dyn | Ty::Nil | Ty::Object(_)))
                    .unwrap_or(false);
                if from_dyn && to_dyn {
                    read_expr = operand;
                    continue;
                }
            }
            break;
        }
        let moved_owned_read = if self.text_operand_is_view(read_expr) {
            None
        } else {
            match self.f.body.exprs.get(read_expr.0 as usize).map(|e| &e.kind) {
                Some(hir::ExprKind::ReadLocal { local }) => self
                    .local_ty(*local)
                    .ok()
                    .and_then(|ty| self.owned_kind_of_ty(ty))
                    .map(|_| local.0),
                _ => None,
            }
        };
        let lowered = self.expr(child, out)?;
        let cty = self.view.resolve_use_ty(ce_ty)?;
        if matches!(cty, Ty::Dyn | Ty::Object(_)) {
            let (owned, _) = self.ensure_owned_dyn(child, cty, lowered, out);
            return Ok(owned);
        }
        if let Some(local) = moved_owned_read {
            // PLAN-1145 T-02: an owned slot that CONSUMES its operand is
            // the A2R form of a move. When the source binding is read
            // again later (the frontend packs a record into a spec
            // parameter's witness variant and the caller still uses it —
            // `base(p) + derived(p)`), hand over a copy and keep the
            // binding live, matching AV's handle semantics.
            if self.should_clone_owned_local(local) || self.alias_list_local_id(local) {
                if let Some(cloned) = self.copy_for_live_source(child, local, lowered.clone(), out) {
                    return Ok(cloned);
                }
            }
            self.moved_locals.insert(local);
            return Ok(lowered);
        }
        self.ensure_owned_list(child, cty, lowered, out)
    }

    /// A text operand as a borrowed `&str` view.
    fn operand_str_view(
        &mut self,
        operand: hir::ExprId,
        out: &mut Vec<RStmt>,
    ) -> Result<RExpr, A2xReject> {
        let o = self.expr(operand, out)?;
        let ty = self
            .view
            .resolve_use_ty(self.f.body.exprs[operand.0 as usize].ty)?;
        // PLAN-972 (T-03): a View/MutBorrow Str param already RENDERS as a
        // borrow (`&'a str`) — `.as_str()` on it is the unstable str
        // method. Only genuinely owned values (MoveOwn params, owned
        // temps) carry the A2xStr borrow step.
        // a literal renders as a borrowed `&str` already — `.as_str()`
        // on it is the unstable str method.
        let is_lit = matches!(
            &self.f.body.exprs[operand.0 as usize].kind,
            hir::ExprKind::StrLit { .. }
        );
        let borrowed_param = is_lit
            || match &self.f.body.exprs[operand.0 as usize].kind {
                hir::ExprKind::ReadLocal { local } => self
                    .f
                    .body
                    .locals
                    .get(local.0 as usize)
                    .map(|d| {
                        // PLAN-1116 T-02: a closure body's CAPTURE params
                        // render as borrows too (`&'a str`, the same
                        // mode-legalized contract as plain params) — a
                        // captured text is already a view; `.as_str()` on
                        // it is the unstable str method.
                        matches!(d.role, hir::LocalRole::Param | hir::LocalRole::Capture)
                            && !matches!(d.param_mode, hir::ParamMode::MoveOwn)
                    })
                    .unwrap_or(false),
                _ => false,
            };
        Ok(match ty {
            Ty::StrOwned if !borrowed_param => RExpr::AsStr {
                val: Box::new(o),
                owned: true,
            },
            _ => o,
        })
    }

    /// A value stored into a list of owned text must be owned text: an
    /// operand that renders as a borrowed `&str` (a view param or local, a
    /// literal view, directly or under a `.move`) is cloned into a temp. Any
    /// other value is returned unchanged.
    fn owned_text_into_list(
        &mut self,
        list: hir::ExprId,
        value: hir::ExprId,
        lowered: RExpr,
        out: &mut Vec<RStmt>,
    ) -> Result<RExpr, A2xReject> {
        if !matches!(self.list_elem_of(list), Ok(Ty::StrOwned)) {
            return Ok(lowered);
        }
        let cty = self
            .view
            .resolve_use_ty(self.f.body.exprs[value.0 as usize].ty)?;
        if !matches!(cty, Ty::Str | Ty::StrOwned) {
            return Ok(lowered);
        }
        let mut read = value;
        while let Some(hir::ExprKind::Move { inner }) =
            self.f.body.exprs.get(read.0 as usize).map(|e| &e.kind)
        {
            read = *inner;
        }
        let borrowed = self.text_operand_is_view(read)
            || matches!(
                &self.f.body.exprs[read.0 as usize].kind,
                hir::ExprKind::ReadLocal { local }
                    if self.f.body.locals.get(local.0 as usize).is_some_and(|d| {
                        matches!(d.role, hir::LocalRole::Param | hir::LocalRole::Capture)
                            && !matches!(d.param_mode, hir::ParamMode::MoveOwn)
                    })
            );
        if !borrowed {
            return Ok(lowered);
        }
        Ok(self.borrowed_text_clone(value, lowered, out))
    }

    /// Clone a lowered borrowed text into an owned temp.
    fn borrowed_text_clone(
        &mut self,
        child: hir::ExprId,
        lowered: RExpr,
        out: &mut Vec<RStmt>,
    ) -> RExpr {
        self.checked_temp_ty("a2x_str_clone", vec![lowered], child, out, Ty::StrOwned)
            .expect("a2x_str_clone of a text operand")
    }

    fn list_elem_of(&self, list_place: hir::ExprId) -> Result<Ty, A2xReject> {
        // PLAN-1168 T-03: the operand's RESOLVED type is authoritative —
        // whole-local reads, record-field paths and nested index chains all
        // carry it (the old kind-only match rejected legal non-local list
        // places).
        let ty = self
            .view
            .resolve_use_ty(self.f.body.exprs[list_place.0 as usize].ty)?;
        match ty {
            Ty::List(id) | Ty::Array(id) => self.view.list_elem(id),
            other => Err(A2xReject::unsupported_type(format!(
                "expected list operand, found `{}`",
                other.as_str()
            ))),
        }
    }

    fn variant_arm(&self, ty: Ty, disc: u32) -> Result<(String, String, bool), A2xReject> {
        let Ty::Variant(id) = ty else {
            return Err(A2xReject::unsupported_type(
                "variant guard/projection root must be variant-typed",
            ));
        };
        let v = self
            .view
            .variant(id)
            .ok_or_else(|| A2xReject::new("a2x.internal", "variant out of range"))?;
        let arm = v
            .arms
            .get(disc as usize)
            .ok_or_else(|| A2xReject::new("a2x.internal", "arm out of range"))?;
        Ok((
            rust_variant_name(&v.name),
            sanitize(&arm.name),
            arm.payload.is_some(),
        ))
    }
}

/// Locals with at least `min_reads` `ReadLocal` uses in this body.
fn local_read_counts(body: &hir::Body, min_reads: u32) -> std::collections::HashSet<u32> {
    let mut counts: std::collections::HashMap<u32, u32> = std::collections::HashMap::new();
    for e in &body.exprs {
        if let hir::ExprKind::ReadLocal { local } = &e.kind {
            *counts.entry(local.0).or_insert(0) += 1;
        }
    }
    counts
        .into_iter()
        .filter(|(_, n)| *n >= min_reads)
        .map(|(l, _)| l)
        .collect()
}

/// Locals used as the root of more than one `VariantProject` in this body —
/// the `is`-chain shape where the guard arm's fall-through re-projects the
/// same scrutinee.
fn multi_project_roots(body: &hir::Body) -> std::collections::HashSet<u32> {
    let mut counts: std::collections::HashMap<u32, u32> = std::collections::HashMap::new();
    for e in &body.exprs {
        // PLAN-1168 T-03: a guard TEST after a guard-arm take keeps the
        // scrutinee live for the following arm even though it does not
        // project — count it so the take clones first.
        let root = match &e.kind {
            hir::ExprKind::VariantProject { root, .. } => Some(*root),
            hir::ExprKind::VariantGuardTest { root, .. } => Some(*root),
            _ => None,
        };
        if let Some(root) = root {
            if let hir::ExprKind::ReadLocal { local } = &body.exprs[root.0 as usize].kind {
                *counts.entry(local.0).or_insert(0) += 1;
            }
        }
    }
    counts
        .into_iter()
        .filter(|(_, n)| *n > 1)
        .map(|(l, _)| l)
        .collect()
}

/// PLAN-1145 T-02: the frame's language-error slot (`__agg_ce_*`) carries the
/// pending `fail(msg)` text across a protected region's exit. A `break` /
/// `continue` never leaves the function, so freeing the slot on that edge
/// dropped the message the ENCLOSING `catch` still needs (a nested
/// `try { } finally { }` inside a `try { } catch { }` saw an empty `e`).
/// The slot is freed at the real return/fail exits, and an ordinary
/// re-assignment drops the previous buffer like any other value.
fn free_targets_error_slot(stmt: &RStmt) -> bool {
    match stmt {
        RStmt::Free { name, .. } | RStmt::FreeSlot { name, .. } => name.contains("___agg_ce_"),
        _ => false,
    }
}

fn root_ty_of(w: &CollLower<'_, '_>, root: hir::ExprId) -> Result<Ty, A2xReject> {
    w.view.resolve_use_ty(w.f.body.exprs[root.0 as usize].ty)
}

fn is_lit(body: &hir::Body, id: hir::ExprId) -> bool {
    matches!(body.exprs[id.0 as usize].kind, hir::ExprKind::StrLit { .. })
}

fn owned_target(w: &CollLower<'_, '_>, local: u32) -> bool {
    w.local_ty(hir::LocalId(local))
        .map(|t| matches!(t, Ty::StrOwned))
        .unwrap_or(false)
}

fn is_copy(ty: Ty) -> bool {
    // PLAN-1168 T-03: every numeric scalar is a Copy cell (list element
    // reads copy; never a borrow view). Floats joined with the JSON library.
    matches!(
        ty,
        Ty::I32
            | Ty::I8
            | Ty::U8
            | Ty::U32
            | Ty::I64
            | Ty::U64
            | Ty::F32
            | Ty::F64
            | Ty::Bool
            | Ty::Char
    )
}

/// The nominal variant table of a collections view (PLAN-904).
pub fn lower_coll_variants(view: &SemanticView<'_>) -> Vec<RustVariant> {
    view.variants()
        .iter()
        .map(|v| RustVariant {
            type_index: v.type_index,
            name: rust_variant_name(&v.name),
            arms: v
                .arms
                .iter()
                .map(|a| (sanitize(&a.name), a.payload))
                .collect(),
        })
        .collect()
}

/// PLAN-1116 (T-02): find a single-segment field path rooted at a local
/// inside an expression (the clone receiver `&(state.field)` of a
/// generator state-field read — possibly under a fallibility Wrap or a
/// clone call's arguments).
fn field_path_in(e: &RExpr) -> Option<(String, String)> {
    match e {
        RExpr::FieldPath { base, path } => {
            if let RExpr::Local(state) = &**base {
                if path.len() == 1 {
                    return Some((state.clone(), path[0].clone()));
                }
            }
            field_path_in(base)
        }
        RExpr::Ref { inner } | RExpr::RefMut { inner } | RExpr::Wrap { inner, .. } => {
            field_path_in(inner)
        }
        RExpr::CollCall { args, .. } | RExpr::Call { args, .. } | RExpr::PlainCall { args, .. } => {
            args.iter().find_map(field_path_in)
        }
        RExpr::Local(_)
        | RExpr::I32Lit(_)
        | RExpr::BoolLit(_)
        | RExpr::StrLit(_)
        | RExpr::CharLit(_)
        | RExpr::GlobalRead { .. }
        | RExpr::GlobalWrite { .. }
        | RExpr::UnitExpr => None,
        _ => None,
    }
}

/// PLAN-968: the synthesized `fn(Vec<SchedValue>)` adapter that runs a
/// task's driver with typed initializers (built by plain concatenation —
/// no brace escaping).
fn sched_task_adapter_text(task: &str, field_tys: &[Ty]) -> String {
    let mut b = String::new();
    b.push_str("fn __sched_task_adapter_");
    b.push_str(task);
    b.push_str("(a: ::std::vec::Vec<crate::a2x_runtime::SchedValue>) {");
    b.push('\n');
    b.push_str("    let _ = a;");
    b.push('\n');
    b.push_str("    let _ = fn___task_");
    b.push_str(task);
    b.push_str("(");
    for (k, t) in field_tys.iter().enumerate() {
        if k > 0 {
            b.push_str(", ");
        }
        if matches!(t, Ty::Str | Ty::StrOwned) {
            b.push_str(unwrap_helper(t));
            b.push_str("(a[");
            b.push_str(&k.to_string());
            b.push_str("].clone()).as_str()");
        } else {
            b.push_str(unwrap_helper(t));
            b.push_str("(a[");
            b.push_str(&k.to_string());
            b.push_str("].clone())");
        }
    }
    b.push_str(");");
    b.push('\n');
    b.push_str("}");
    b.push('\n');
    b
}

/// PLAN-968: the synthesized `fn(Vec<SchedValue>)` adapter for a `go` call.
fn sched_go_adapter_text(name: &str, param_tys: &[Ty]) -> String {
    let mut b = String::new();
    b.push_str("fn __sched_go_adapter_");
    b.push_str(name);
    b.push_str("(a: ::std::vec::Vec<crate::a2x_runtime::SchedValue>) {");
    b.push('\n');
    b.push_str("    let _ = a;");
    b.push('\n');
    b.push_str("    let _ = fn_");
    b.push_str(name);
    b.push_str("(");
    for (k, t) in param_tys.iter().enumerate() {
        if k > 0 {
            b.push_str(", ");
        }
        if matches!(t, Ty::Str | Ty::StrOwned) {
            b.push_str(unwrap_helper(t));
            b.push_str("(a[");
            b.push_str(&k.to_string());
            b.push_str("].clone()).as_str()");
        } else {
            b.push_str(unwrap_helper(t));
            b.push_str("(a[");
            b.push_str(&k.to_string());
            b.push_str("].clone())");
        }
    }
    b.push_str(");");
    b.push('\n');
    b.push_str("}");
    b.push('\n');
    b
}

/// PLAN-968: the typed unwrap helper name for an adapter parameter.
fn unwrap_helper(t: &Ty) -> &'static str {
    match t {
        Ty::Bool => "a2x_un_b",
        Ty::Str | Ty::StrOwned => "a2x_un_s",
        _ => "a2x_un_i",
    }
}

/// PLAN-1116 T-02: the typed wrap helper name for an adapter result.
fn wrap_helper(t: &Ty) -> &'static str {
    match t {
        Ty::Bool => "a2x_v_b",
        Ty::Str | Ty::StrOwned => "a2x_v_s",
        // PLAN-1168 T-03: a unit-returning async body joins the scheduler
        // value domain as the zero int (only its completion is observed).
        Ty::Unit => "a2x_v_unit",
        _ => "a2x_v_i",
    }
}

/// PLAN-1116 T-02: the synthesized `fn(Vec<SchedValue>) -> SchedValue`
/// adapter that runs an async block's thunk with its captures (the env
/// rides the argument vec; the result joins the scheduler value domain).
/// The thunk is fallible like every language-channel function: a trap in
/// an async body is published as the process-level sched failure (a
/// catchable cross-thread trap propagation awaits the catch-chain unit,
/// the PLAN-1115 named debt).
fn sched_future_adapter_text(name: &str, thunk: &str, env_tys: &[Ty], result: &Ty) -> String {
    let mut b = String::new();
    b.push_str("fn __sched_future_adapter_");
    b.push_str(name);
    b.push_str(
        "(a: ::std::vec::Vec<crate::a2x_runtime::SchedValue>) -> crate::a2x_runtime::SchedValue {",
    );
    b.push('\n');
    b.push_str("    let _ = &a;");
    b.push('\n');
    b.push_str("    let __result = ");
    b.push_str(thunk);
    b.push('(');
    for (k, t) in env_tys.iter().enumerate() {
        if k > 0 {
            b.push_str(", ");
        }
        if matches!(t, Ty::Str | Ty::StrOwned) {
            b.push_str("crate::a2x_runtime::a2x_sched_as_str(&a[");
            b.push_str(&k.to_string());
            b.push_str("])");
        } else {
            b.push_str(unwrap_helper(t));
            b.push_str("(a[");
            b.push_str(&k.to_string());
            b.push_str("].clone())");
        }
    }
    b.push_str(");\n");
    b.push_str("    crate::a2x_runtime::a2x_sched_free_vec(a);\n");
    b.push_str("    let __ok = match __result {\n        Ok(v) => v,\n        Err(crate::a2x_runtime::AutoTrap::LangError) => {\n            let mut __err = crate::a2x_runtime::a2x_lang_take_err();\n            let msg = __err.as_str().to_string();\n            crate::a2x_runtime::a2x_str_free(&mut __err);\n            return crate::a2x_runtime::SchedValue::LangErr(msg);\n        }\n        Err(trap) => a2x_sched_fail(&format!(\"sched: async body trapped: {}\", trap.name())),\n    };\n    ");
    b.push_str(wrap_helper(result));
    b.push_str("(__ok)\n}");
    b.push('\n');
    b
}

/// PLAN-973: collect list type-index -> element type over a payload tree
/// (variant payloads today; signatures can join the same table).
/// PLAN-1357: every array type in the module with its fixed length.
pub fn collect_array_lens(
    view: &SemanticView<'_>,
) -> std::collections::BTreeMap<u32, u32> {
    view.hir_module()
        .types
        .iter()
        .enumerate()
        .filter_map(|(i, t)| match &t.kind {
            hir::TypeKind::Array { len, .. } => Some((i as u32, *len)),
            _ => None,
        })
        .collect()
}

pub fn collect_list_elems(
    view: &SemanticView<'_>,
    ty: Option<Ty>,
    out: &mut std::collections::BTreeMap<u32, Ty>,
) {
    let mut visited = std::collections::BTreeSet::new();
    collect_list_elems_inner(view, ty, out, &mut visited);
}

fn collect_list_elems_inner(
    view: &SemanticView<'_>,
    ty: Option<Ty>,
    out: &mut std::collections::BTreeMap<u32, Ty>,
    visited: &mut std::collections::BTreeSet<u32>,
) {
    let Some(t) = ty else { return };
    match t {
        Ty::List(id) | Ty::Array(id) => {
            if !visited.insert(id) {
                return;
            }
            if let Ok(e) = view.list_elem(id) {
                out.insert(id, e);
                collect_list_elems_inner(view, Some(e), out, visited);
            }
        }
        Ty::Record(id) => {
            if !visited.insert(id) {
                return;
            }
            if let Some(rec) = view.record(id) {
                for f in &rec.fields {
                    collect_list_elems_inner(view, Some(f.ty), out, visited);
                }
            }
        }
        Ty::Variant(id) => {
            if !visited.insert(id) {
                return;
            }
            if let Some(var) = view.variant(id) {
                for arm in &var.arms {
                    collect_list_elems_inner(view, arm.payload, out, visited);
                }
            }
        }
        _ => {}
    }
}
