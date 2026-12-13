//! PLAN-926 CA-C collections lowering: HIR (collections domain) → C11
//! statement lines, driven ENTIRELY by the verifier's collections body
//! facts (own/consume/exit responsibility — PLAN-904 §5.3/§5.4, the C
//! representation/responsibility/budget freeze of PLAN-926 T-02).
//!
//! The lowering never re-derives ownership: every free — normal exits
//! (`exit_frees`), assignment replacement (`replace_frees`), the loop
//! back-edge poll (per-iteration set + `loop_survivors`), and the error
//! path of every fallible node (`err_frees`) — comes from
//! [`ace_core::collections_facts::CollectionsBodyFacts`]. Representation
//! follows the T-02 freeze: nominal `a2x_list_<etag>` structs with typed
//! per-op helpers, `a2x_var_<name>` tagged unions whose `disc` guards
//! every access, `a2x_rec_<name>` structs, explicit IDEMPOTENT frees
//! only (a second free of the same slot is a no-op — the loop back-edge
//! poll's error path deliberately re-lists the per-iteration set).
//! Fallible nodes materialize their values in `e<expr-id>` temps so the
//! verifier's free schedule can address them by name; a consuming op
//! (push/insert/set) moves its owned input into the helper BY VALUE and
//! the helper owns the uncommitted-input free on its own failure path
//! (the temp drops out of the caller-side error frees — the
//! `wrap_consume` protocol). Billing sits inside the runtime/typed
//! helpers (charge before work, fault gate before the request, poll at
//! loop back-edges); cleanup paths never bill, never poll, never
//! allocate.

use ace_a2x_core::{A2xReject, FnFacts, SemanticView, Ty};
use ace_core::collections_facts::{CollectionsBodyFacts, FreeRef, OwnedKind};
use ace_core::hir;

use crate::lower::{c_fn_name, sanitize};
use crate::lower_rt::c_record_name;
use crate::seed_coll::{c_variant_name, SeedCollTy};

/// The result-wrapper kind of a collections function return type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CollRetKind {
    I32,
    Bool,
    /// PLAN-972 (T-03): typed numeric scalar results (the 961 channels).
    I64,
    U64,
    I8,
    U8,
    U32,
    /// PLAN-972 (T-09): float results (the f64/f32 channels).
    F64,
    F32,
    StrOwned,
    Record(String),
    Variant(String),
    /// PLAN-972 (T-03): a typed list result (the elem tag rides the
    /// wrapper names — a2x_res_list_<tag>/a2x_list_<tag>_value).
    List(String),
}

impl CollRetKind {
    /// The C return type of a function with this result kind.
    pub fn c_ret_ty(&self) -> String {
        match self {
            CollRetKind::I32 => "a2x_result".into(),
            CollRetKind::Bool => "a2x_bool_result".into(),
            CollRetKind::StrOwned => "a2x_stro_result".into(),
            CollRetKind::Record(n) => format!("a2x_res_{}", c_record_name(n)),
            CollRetKind::Variant(n) => format!("a2x_res_{}", c_variant_name(n)),
            CollRetKind::List(tag) => format!("a2x_res_list_{tag}"),
            CollRetKind::I64 => "a2x_result_i64".into(),
            CollRetKind::U64 => "a2x_result_u64".into(),
            CollRetKind::I8 => "a2x_result".into(),
            CollRetKind::U8 => "a2x_result".into(),
            CollRetKind::U32 => "a2x_result".into(),
            CollRetKind::F64 => "a2x_result_f64".into(),
            CollRetKind::F32 => "a2x_result_f32".into(),
        }
    }

    /// The runtime forwarder constructing a trapped result of this kind.
    fn fwd_fn(&self) -> String {
        match self {
            CollRetKind::I32 => "a2x_fwd_i32".into(),
            CollRetKind::Bool => "a2x_fwd_bool".into(),
            CollRetKind::StrOwned => "a2x_fwd_stro".into(),
            CollRetKind::Record(n) => format!("a2x_fwd_{}", c_record_name(n)),
            CollRetKind::Variant(n) => format!("a2x_fwd_{}", c_variant_name(n)),
            CollRetKind::List(tag) => format!("a2x_fwd_list_{tag}"),
            CollRetKind::I64 => "a2x_fwd_i64".into(),
            CollRetKind::U64 => "a2x_fwd_u64".into(),
            CollRetKind::I8 | CollRetKind::U8 | CollRetKind::U32 => "a2x_fwd_i32".into(),
            CollRetKind::F64 => "a2x_fwd_f64".into(),
            CollRetKind::F32 => "a2x_fwd_f32".into(),
        }
    }

    /// The value constructor of this kind (the `return` path).
    fn value_fn(&self) -> String {
        match self {
            CollRetKind::I32 => "a2x_value".into(),
            CollRetKind::Bool => "a2x_bool_value".into(),
            CollRetKind::StrOwned => "a2x_stro_value".into(),
            CollRetKind::Record(n) => format!("a2x_{}_value", c_record_name(n)),
            CollRetKind::Variant(n) => format!("a2x_{}_value", c_variant_name(n)),
            CollRetKind::List(tag) => format!("a2x_list_{tag}_value"),
            CollRetKind::I64 => "a2x_i64_value".into(),
            CollRetKind::U64 => "a2x_u64_value".into(),
            CollRetKind::I8 | CollRetKind::U8 | CollRetKind::U32 => "a2x_value".into(),
            CollRetKind::F64 => "a2x_f64_value".into(),
            CollRetKind::F32 => "a2x_f32_value".into(),
        }
    }
}

/// PLAN-972 (T-03): the C RESULT STRUCT name of a closure body's return
/// (the fn-pointer's pointee return + the indirect call's fall channel).
fn coll_ret_chan_of(view: &SemanticView<'_>, ty: Ty) -> Result<String, A2xReject> {
    Ok(match ty {
        Ty::I32 | Ty::Char => "a2x_result".into(),
        Ty::Bool => "a2x_bool_result".into(),
        Ty::StrOwned => "a2x_stro_result".into(),
        Ty::List(i) => {
            let elem = view.list_elem(i)?;
            format!("a2x_res_list_{}", seed_ty_of(view, elem)?.elem_tag())
        }
        other => {
            return Err(A2xReject::unsupported_type(format!(
                "closure result `{:?}` outside the C collections channel",
                other
            )))
        }
    })
}

fn ret_kind_of(view: &SemanticView<'_>, ty: Ty) -> Result<CollRetKind, A2xReject> {
    match ty {
        Ty::I32 => Ok(CollRetKind::I32),
        // PLAN-972 (T-03): typed scalar results ride the numeric channel
        // wrappers (i32 keeps the frozen a2x_result).
        Ty::I64 => Ok(CollRetKind::I64),
        Ty::U64 => Ok(CollRetKind::U64),
        Ty::I8 => Ok(CollRetKind::I8),
        Ty::U8 => Ok(CollRetKind::U8),
        Ty::U32 => Ok(CollRetKind::U32),
        Ty::F64 => Ok(CollRetKind::F64),
        Ty::F32 => Ok(CollRetKind::F32),
        Ty::Bool => Ok(CollRetKind::Bool),
        Ty::StrOwned => Ok(CollRetKind::StrOwned),
        Ty::Record(i) => view
            .record(i)
            .map(|r| CollRetKind::Record(r.name.clone()))
            .ok_or_else(|| A2xReject::unsupported_type("unknown record result type")),
        Ty::Variant(i) => view
            .variant(i)
            .map(|v| CollRetKind::Variant(v.name.clone()))
            .ok_or_else(|| A2xReject::unsupported_type("unknown variant result type")),
        // PLAN-972 (T-03): list results (filter/map-style signatures).
        Ty::List(i) => {
            let elem = view.list_elem(i)?;
            Ok(CollRetKind::List(seed_ty_of(view, elem)?.elem_tag()))
        }
        other => Err(A2xReject::unsupported_type(format!(
            "result type `{:?}` outside the C collections channel",
            other
        ))),
    }
}

/// One lowered C collections function.
#[derive(Clone, Debug)]
pub struct CFnColl {
    pub name: String,
    pub ret: CollRetKind,
    /// (c type, c name) per parameter, in parameter order.
    pub params: Vec<(String, String)>,
    pub origin: (u32, u32),
    /// The function body statements (indentation-free lines).
    pub body: Vec<String>,
}

/// Render one fragment: origin comment + prototype + definition. The
/// prototype line is the assembler's forward-declaration input.
pub fn print_fragment_coll(f: &CFnColl) -> String {
    let params = if f.params.is_empty() {
        "void".to_string()
    } else {
        f.params
            .iter()
            .map(|(t, n)| format!("{} {}", t, n))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let ret = f.ret.c_ret_ty();
    let mut out = format!(
        "// origin: {}..{} (def `{}`, byte span in the compiled source)\n",
        f.origin.0, f.origin.1, f.name
    );
    out.push_str(&format!("{} {}({});\n", ret, f.name, params));
    out.push_str(&format!("{} {}({}) {{\n", ret, f.name, params));
    for line in &f.body {
        out.push_str("    ");
        out.push_str(line);
        out.push('\n');
    }
    out.push_str("}\n");
    out
}

/// How a param local is passed at the C ABI.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ParamPass {
    /// By value of the value type (i32/bool/move Str/records/variants).
    Value,
    /// `const a2x_rec_X*` / `const a2x_var_X*` — view params.
    ConstPtr,
    /// `a2x_rec_X*` / `a2x_var_X*` — mut params (writeback through the
    /// pointer).
    MutPtr,
}

fn local_name(name: &str, id: u32) -> String {
    format!("l{}_{}", id, sanitize(name))
}

/// The C value type of a collections type (locals, fields, payloads).
pub fn coll_c_value_ty(view: &SemanticView<'_>, ty: Ty) -> Result<String, A2xReject> {
    match ty {
        Ty::I32 => Ok("int32_t".into()),
        Ty::Bool => Ok("bool".into()),
        // PLAN-972 (T-03): a char is its Unicode codepoint (uint32); the
        // 961 typed scalars ride their C spellings.
        Ty::Char => Ok("uint32_t".into()),
        Ty::I64 => Ok("int64_t".into()),
        Ty::U64 => Ok("uint64_t".into()),
        Ty::I8 => Ok("int8_t".into()),
        Ty::U8 => Ok("uint8_t".into()),
        Ty::U32 => Ok("uint32_t".into()),
        // PLAN-972 (T-09): float values on the C collections channel —
        // native IEEE doubles/floats; arithmetic rides the checked
        // runtime helpers (div traps ±0), comparisons inline.
        Ty::F32 => Ok("float".into()),
        Ty::F64 => Ok("double".into()),
        Ty::StrOwned => Ok("a2x_str".into()),
        Ty::Record(i) => view
            .record(i)
            .map(|r| c_record_name(&r.name))
            .ok_or_else(|| A2xReject::unsupported_type("unknown record type in value position")),
        Ty::Variant(i) => view
            .variant(i)
            .map(|v| c_variant_name(&v.name))
            .ok_or_else(|| A2xReject::unsupported_type("unknown variant type in value position")),
        Ty::List(i) => {
            let elem = view.list_elem(i)?;
            Ok(format!("a2x_list_{}", seed_ty_of(view, elem)?.elem_tag()))
        }
        other => Err(A2xReject::unsupported_type(format!(
            "the C collections channel does not serve `{:?}` in value position",
            other
        ))),
    }
}

pub(crate) fn seed_ty_of(view: &SemanticView<'_>, ty: Ty) -> Result<SeedCollTy, A2xReject> {
    match ty {
        Ty::I8 => Ok(SeedCollTy::I8),
        Ty::U8 => Ok(SeedCollTy::U8),
        Ty::I32 => Ok(SeedCollTy::I32),
        Ty::U32 => Ok(SeedCollTy::U32),
        Ty::I64 => Ok(SeedCollTy::I64),
        Ty::U64 => Ok(SeedCollTy::U64),
        Ty::Bool => Ok(SeedCollTy::Bool),
        Ty::Char => Ok(SeedCollTy::Char),
        Ty::F32 => Ok(SeedCollTy::F32),
        Ty::F64 => Ok(SeedCollTy::F64),
        Ty::StrOwned => Ok(SeedCollTy::StrOwned),
        Ty::Record(i) => view
            .record(i)
            .map(|r| SeedCollTy::Record(r.name.clone()))
            .ok_or_else(|| A2xReject::new("a2x.internal", "unknown record index")),
        Ty::Variant(i) => view
            .variant(i)
            .map(|v| SeedCollTy::Variant(v.name.clone()))
            .ok_or_else(|| A2xReject::new("a2x.internal", "unknown variant index")),
        Ty::List(i) => {
            let elem = view.list_elem(i)?;
            Ok(SeedCollTy::List(Box::new(seed_ty_of(view, elem)?)))
        }
        other => Err(A2xReject::unsupported_type(format!(
            "type `{:?}` is outside the collections domain",
            other
        ))),
    }
}

/// Lower every function of a collections view into C fragments.
pub fn lower_coll_functions_c(view: &SemanticView<'_>) -> Result<Vec<CFnColl>, A2xReject> {
    let mut out = Vec::new();
    for f in view.functions() {
        out.push(lower_coll_fn_c(view, f)?);
    }
    Ok(out)
}

/// Lower one function of the collections channel.
pub fn lower_coll_fn_c(view: &SemanticView<'_>, f: &FnFacts<'_>) -> Result<CFnColl, A2xReject> {
    let facts = view.body_facts(f).ok_or_else(|| {
        A2xReject::new(
            "a2x.internal",
            format!(
                "collections lowering requires the verifier's body facts for `{}`",
                f.source_name
            ),
        )
    })?;
    let ret = ret_kind_of(view, f.result)?;
    // params follow the HIR local table (l<LocalId>_<name>) so body
    // references and the signature agree on one naming
    let mut param_locals: Vec<(u32, &hir::LocalDef)> = f
        .body
        .locals
        .iter()
        .enumerate()
        .filter(|(_, l)| matches!(l.role, hir::LocalRole::Param))
        .map(|(i, l)| (i as u32, l))
        .collect();
    param_locals.sort_by_key(|(_, l)| l.index.unwrap_or(u32::MAX));
    let mut params = Vec::new();
    let mut passes = std::collections::HashMap::new();
    for (p, (idx, l)) in f.params.iter().zip(param_locals.iter()) {
        let ty = view.resolve_use_ty(l.ty)?;
        // PLAN-972 (T-03): a closure param is a C FUNCTION POINTER —
        // `ret (*name)(params...)` over the body fn's channel (the pointee
        // name embeds the param name, so it bypasses the pass table).
        if let Ty::Closure(sig_idx) = ty {
            let pname = local_name(&l.name, *idx);
            let sig = view
                .closure_sig(sig_idx)
                .ok_or_else(|| A2xReject::unsupported_type("closure type index out of range"))?;
            let ret_ty = view.resolve_use_ty(sig.result)?;
            let ret_chan = coll_ret_chan_of(view, ret_ty)?;
            let mut cparams: Vec<String> = Vec::new();
            for pt in &sig.params {
                let pty = view.resolve_use_ty(*pt)?;
                cparams.push(coll_c_value_ty(view, pty)?);
            }
            let cparams = if cparams.is_empty() {
                "void".to_string()
            } else {
                cparams.join(", ")
            };
            params.push((format!("{ret_chan} (*{pname})({cparams})"), String::new()));
            continue;
        }
        let pass = match (p.mode, ty) {
            // a scalar view is its ABI copy (mirror of the Rust leg's
            // by-value scalar params in every mode; PLAN-972 T-09: floats
            // join the scalar value channel)
            (
                _,
                Ty::I32
                | Ty::Bool
                | Ty::Char
                | Ty::I64
                | Ty::U64
                | Ty::I8
                | Ty::U8
                | Ty::U32
                | Ty::F32
                | Ty::F64,
            ) => ParamPass::Value,
            (hir::ParamMode::MoveOwn, _) => ParamPass::Value,
            (hir::ParamMode::View, Ty::Record(_) | Ty::Variant(_)) => ParamPass::ConstPtr,
            // PLAN-972 (T-03): a View-mode owned-Str param is a borrow of
            // the caller's buffer (const a2x_str* — the Rust leg's
            // `&'a str` mirror); MoveOwn keeps the by-value struct.
            (hir::ParamMode::View, Ty::StrOwned) => ParamPass::ConstPtr,
            (hir::ParamMode::MutBorrow, Ty::Record(_) | Ty::Variant(_)) => ParamPass::MutPtr,
            // PLAN-946: a View-mode List param passes as a mutable pointer —
            // C aliases naturally, so callee mutations are visible in the
            // caller (mirror of the Rust leg's `&'a mut A2xList<E>` and
            // the AV's shared handle).
            (hir::ParamMode::View, Ty::List(_)) => ParamPass::MutPtr,
            (hir::ParamMode::View | hir::ParamMode::MutBorrow, other) => {
                return Err(A2xReject::unsupported_type(format!(
                    "view/mut param of `{:?}` is outside the collections domain",
                    other
                )))
            }
        };
        let cty = match pass {
            ParamPass::Value => coll_c_value_ty(view, ty)?,
            ParamPass::ConstPtr => format!("const {}*", coll_c_value_ty(view, ty)?),
            ParamPass::MutPtr => format!("{}*", coll_c_value_ty(view, ty)?),
        };
        passes.insert(*idx, pass);
        params.push((cty, local_name(&l.name, *idx)));
    }
    let mut unused_params = Vec::new();
    for (_p, (idx, l)) in f.params.iter().zip(param_locals.iter()) {
        let pname = local_name(&l.name, *idx);
        let referenced = f.body.exprs.iter().any(|e| {
            matches!(
                e.kind,
                hir::ExprKind::ReadLocal { local }
                    | hir::ExprKind::BorrowMut { local }
                    if local.0 == *idx
            )
        }) || f
            .body
            .places
            .iter()
            .any(|pl| pl.local.0 == *idx)
            || facts
                .exit_frees
                .values()
                .any(|fs| fs.iter().any(|r| matches!(r, FreeRef::Local(id) if *id == *idx)));
        if !referenced {
            unused_params.push(pname);
        }
    }
    let mut w = CollLowerC {
        view,
        f,
        facts,
        ret_fwd: ret.fwd_fn(),
        ret_value: ret.value_fn(),
        locals: f.body.locals.clone(),
        passes,
        out: Vec::new(),
        temp_counter: 0,
        wrapper_temps: std::collections::BTreeSet::new(),
        loop_stack: Vec::new(),
    };
    // callee-frame work charge (4 WU per call frame); its failure path
    // frees nothing (the frame is empty at entry)
    let t = w.fresh_temp();
    w.out.push(format!(
        "{{ a2x_trap_code {t} = a2x_coll_charge_call(); if ({t} != A2X_TRAP_NONE) {{ return {fwd}({t}); }} }}",
        t = t,
        fwd = w.ret_fwd
    ));
    for pname in &unused_params {
        w.out
            .push(format!("(void){}; /* /W4: unused param */", pname));
    }
    w.block(f.body.entry)?;
    Ok(CFnColl {
        name: c_fn_name(f.source_name),
        ret,
        params,
        origin: f.origin,
        body: w.out,
    })
}

struct CollLowerC<'a, 'v> {
    view: &'v SemanticView<'a>,
    f: &'v FnFacts<'a>,
    facts: &'v CollectionsBodyFacts,
    ret_fwd: String,
    ret_value: String,
    locals: Vec<hir::LocalDef>,
    passes: std::collections::HashMap<u32, ParamPass>,
    out: Vec<String>,
    temp_counter: usize,
    /// expr ids whose `e<id>` temp is a RESULT-WRAPPER struct
    /// (`a2x_stro_result` / `a2x_res_*` from fallible calls): their free
    /// schedule addresses `.value`, not the wrapper.
    wrapper_temps: std::collections::BTreeSet<u32>,
    /// PLAN-1036 (AUDIT-1024 F35): the enclosing loops' (id, body block) —
    /// a `continue` must pay the same back-edge poll as the fall-through.
    loop_stack: Vec<(hir::LoopId, hir::BlockId)>,
}

impl<'a, 'v> CollLowerC<'a, 'v> {
    fn fresh_temp(&mut self) -> String {
        let t = format!("t{}", self.temp_counter);
        self.temp_counter += 1;
        t
    }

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

    /// Resolve a field path into C member names (`f_<name>`) and the final field type.
    fn resolve_field_names(
        &self,
        mut base_ty: Ty,
        path: &[hir::FieldId],
    ) -> Result<(Vec<String>, Ty), A2xReject> {
        let mut names = Vec::with_capacity(path.len());
        for fid in path {
            let Ty::Record(rid) = base_ty else {
                return Err(A2xReject::unsupported_type(
                    "field path through a non-record",
                ));
            };
            let rec = self
                .view
                .record(rid)
                .ok_or_else(|| A2xReject::new("a2x.internal", "record out of range"))?;
            let fld = rec
                .fields
                .get(fid.0 as usize)
                .ok_or_else(|| A2xReject::new("a2x.internal", "field index out of range"))?;
            names.push(format!("f_{}", sanitize(&fld.name)));
            base_ty = fld.ty;
        }
        Ok((names, base_ty))
    }

    #[inline(never)]
    fn coll_list_ptr_expr(&mut self, arg_id: hir::ExprId) -> Result<String, A2xReject> {
        match self.f.body.exprs[arg_id.0 as usize].kind.clone() {
            hir::ExprKind::BorrowMut { .. } => self.expr(arg_id),
            hir::ExprKind::BorrowView { base } => {
                if let hir::ExprKind::ReadLocal { local } = self.f.body.exprs[base.0 as usize].kind
                {
                    if matches!(
                        self.passes.get(&local.0),
                        Some(ParamPass::ConstPtr) | Some(ParamPass::MutPtr)
                    ) {
                        return Ok(self.local_name_of(local));
                    }
                }
                let b = self.expr(base)?;
                if b.starts_with("(*") && b.ends_with(')') {
                    Ok(b[2..b.len() - 1].to_string())
                } else {
                    Ok(format!("&({b})"))
                }
            }
            _ => {
                let v = self.expr(arg_id)?;
                if let hir::ExprKind::ReadLocal { local } = self.f.body.exprs[arg_id.0 as usize].kind
                {
                    if matches!(
                        self.passes.get(&local.0),
                        Some(ParamPass::ConstPtr) | Some(ParamPass::MutPtr)
                    ) {
                        return Ok(self.local_name_of(local));
                    }
                }
                if v.starts_with('&') {
                    Ok(v)
                } else {
                    Ok(format!("&({v})"))
                }
            }
        }
    }

    #[inline(never)]
    fn coll_rec_ptr_expr(&mut self, arg_id: hir::ExprId) -> Result<String, A2xReject> {
        match self.f.body.exprs[arg_id.0 as usize].kind.clone() {
            hir::ExprKind::BorrowMut { local } => {
                if matches!(
                    self.passes.get(&local.0),
                    Some(ParamPass::ConstPtr) | Some(ParamPass::MutPtr)
                ) {
                    return Ok(self.local_name_of(local));
                }
                Ok(format!("&{}", self.local_name_of(local)))
            }
            hir::ExprKind::BorrowView { base } => {
                let b = self.expr(base)?;
                if let hir::ExprKind::ReadLocal { local } = self.f.body.exprs[base.0 as usize].kind
                {
                    if matches!(
                        self.passes.get(&local.0),
                        Some(ParamPass::ConstPtr) | Some(ParamPass::MutPtr)
                    ) {
                        return Ok(self.local_name_of(local));
                    }
                }
                Ok(format!("&({b})"))
            }
            _ => {
                let v = self.expr(arg_id)?;
                if v.starts_with('&') {
                    Ok(v)
                } else {
                    Ok(format!("&({v})"))
                }
            }
        }
    }

    #[inline(never)]
    fn lower_foreign_coll_call(
        &mut self,
        id: hir::ExprId,
        target: usize,
        eval_args: &[hir::ExprId],
        bindings: &[hir::CallBinding],
    ) -> Result<String, A2xReject> {
        use ace_foreign_contract::resource::{ResKind, ResOut, ResourceForm, SliceElem, ViewRole};
        let declaration = self
            .view
            .foreign_by_def(target)
            .cloned()
            .ok_or_else(|| A2xReject::new("a2x.internal", "missing foreign declaration"))?;
        declaration
            .validate()
            .map_err(|e| A2xReject::new("a2c.foreign-contract", e))?;
        let res = declaration
            .resource()
            .ok_or_else(|| {
                A2xReject::new(
                    "a2c.foreign-contract",
                    "collections foreign requires a resource signature",
                )
            })?
            .clone();
        let mut arg_ids: Vec<Option<hir::ExprId>> = vec![None; res.params.len()];
        if bindings.is_empty() {
            for (i, a) in eval_args.iter().enumerate().take(res.params.len()) {
                arg_ids[i] = Some(*a);
            }
        } else {
            for b in bindings {
                if let Some(slot) = arg_ids.get_mut(b.param as usize) {
                    *slot = eval_args.get(b.arg as usize).copied();
                }
            }
        }

        let mut arguments: Vec<String> = Vec::new();
        let mut free_stmts: Vec<String> = Vec::new();
        let mut commit_stmts: Vec<String> = Vec::new();

        if let Some(symbol) = &declaration.context_symbol {
            arguments.push(format!("(void *)&{symbol}"));
        }

        for (i, p) in res.params.iter().enumerate() {
            let arg_id = arg_ids[i].ok_or_else(|| {
                A2xReject::new("a2c.foreign-binding", "missing foreign argument")
            })?;
            match p {
                ResKind::I32 => {
                    let v = self.expr(arg_id)?;
                    arguments.push(format!("(int32_t)({v})"));
                }
                ResKind::U32 => {
                    let v = self.expr(arg_id)?;
                    arguments.push(format!("(uint32_t)({v})"));
                }
                ResKind::I64 | ResKind::Handle { .. } | ResKind::TypedHandle { .. } => {
                    let v = self.expr(arg_id)?;
                    arguments.push(format!("(long long)({v})"));
                }
                ResKind::U64 => {
                    let v = self.expr(arg_id)?;
                    arguments.push(format!("(unsigned long long)({v})"));
                }
                ResKind::F32 => {
                    let v = self.expr(arg_id)?;
                    arguments.push(format!("(float)({v})"));
                }
                ResKind::F64 => {
                    let v = self.expr(arg_id)?;
                    arguments.push(format!("(double)({v})"));
                }
                ResKind::Char => {
                    let v = self.expr(arg_id)?;
                    arguments.push(format!("(uint32_t)({v})"));
                }
                ResKind::Bool => {
                    let v = self.expr(arg_id)?;
                    self.out.push(format!(
                        "if ((uint32_t)({v}) > 1u) ace_foreign_fail(INT32_MIN + 1);"
                    ));
                    arguments.push(format!("(uint8_t)({v})"));
                }
                ResKind::ViewText => {
                    let tv = self.text_operand(arg_id)?;
                    arguments.push(format!("(const uint8_t *)({tv})->data"));
                    arguments.push(format!("(uint64_t)({tv})->len"));
                }
                ResKind::ViewBytes => {
                    let lp = self.coll_list_ptr_expr(arg_id)?;
                    let lt = self.fresh_temp();
                    self.out.push(format!("const a2x_list_u8 *{lt} = {lp};"));
                    arguments.push(format!("(const uint8_t *)({lt}->data)"));
                    arguments.push(format!("(uint64_t)({lt}->len)"));
                }
                ResKind::RawPtr { mutable, .. } => {
                    let v = self.expr(arg_id)?;
                    let pty = if *mutable { "void *" } else { "const void *" };
                    arguments.push(format!("({pty})(uintptr_t)({v})"));
                }
                ResKind::CEnum(def) => {
                    let v = self.expr(arg_id)?;
                    arguments.push(format!("({})({v})", def.name));
                }
                ResKind::RecVal(def) => {
                    let arg_ty =
                        self.view.resolve_use_ty(self.f.body.exprs[arg_id.0 as usize].ty)?;
                    let Ty::Record(ri) = arg_ty else {
                        return Err(A2xReject::new(
                            "a2c.foreign-binding",
                            "record value lane requires a record argument",
                        ));
                    };
                    let rec_decl = self.view.record(ri).ok_or_else(|| {
                        A2xReject::new("a2x.internal", "unknown record type index")
                    })?;
                    let is_ptr_expr = match &self.f.body.exprs[arg_id.0 as usize].kind {
                        hir::ExprKind::BorrowView { .. } | hir::ExprKind::BorrowMut { .. } => true,
                        hir::ExprKind::ReadLocal { local } => matches!(
                            self.passes.get(&local.0),
                            Some(ParamPass::ConstPtr) | Some(ParamPass::MutPtr)
                        ),
                        _ => false,
                    };
                    let rct = c_record_name(&rec_decl.name);
                    let rvar = self.fresh_temp();
                    if is_ptr_expr {
                        let rp = self.coll_rec_ptr_expr(arg_id)?;
                        self.out.push(format!("const {rct} *{rvar} = {rp};"));
                    } else {
                        let rv_val = self.fresh_temp();
                        let v = self.expr(arg_id)?;
                        self.out.push(format!("const {rct} {rv_val} = {v};"));
                        self.out.push(format!("const {rct} *{rvar} = &{rv_val};"));
                    }
                    let sh = self.fresh_temp();
                    self.out.push(format!("{} {sh} = {{0}};", def.name));
                    for (fi, f) in rec_decl.fields.iter().enumerate() {
                        if let Some((cname, fty)) = def.fields.get(fi) {
                            let fname = format!("f_{}", sanitize(&f.name));
                            emit_a2c_pack_c_field(
                                &mut self.out,
                                &mut free_stmts,
                                fty,
                                &format!("{sh}.{cname}"),
                                &format!("{rvar}->{fname}"),
                                &format!("{sh}_{fi}"),
                            );
                        }
                    }
                    arguments.push(sh);
                }
                ResKind::RecPtr { def, role } => {
                    let arg_ty =
                        self.view.resolve_use_ty(self.f.body.exprs[arg_id.0 as usize].ty)?;
                    let Ty::Record(ri) = arg_ty else {
                        return Err(A2xReject::new(
                            "a2c.foreign-binding",
                            "record ptr lane requires a record argument",
                        ));
                    };
                    let rec_decl = self.view.record(ri).ok_or_else(|| {
                        A2xReject::new("a2x.internal", "unknown record type index")
                    })?;
                    let sh = self.fresh_temp();
                    self.out.push(format!("{} {sh} = {{0}};", def.name));
                    match role {
                        ViewRole::Const => {
                            let rp = self.coll_rec_ptr_expr(arg_id)?;
                            let rvar = self.fresh_temp();
                            let rct = c_record_name(&rec_decl.name);
                            self.out.push(format!("const {rct} *{rvar} = {rp};"));
                            for (fi, f) in rec_decl.fields.iter().enumerate() {
                                if let Some((cname, fty)) = def.fields.get(fi) {
                                    let fname = format!("f_{}", sanitize(&f.name));
                                    emit_a2c_pack_c_field(
                                        &mut self.out,
                                        &mut free_stmts,
                                        fty,
                                        &format!("{sh}.{cname}"),
                                        &format!("{rvar}->{fname}"),
                                        &format!("{sh}_{fi}"),
                                    );
                                }
                            }
                            arguments.push(format!("&{sh}"));
                        }
                        ViewRole::Mut | ViewRole::Out => {
                            let rp = self.coll_rec_ptr_expr(arg_id)?;
                            let rvar = self.fresh_temp();
                            let rct = c_record_name(&rec_decl.name);
                            self.out.push(format!("{rct} *{rvar} = {rp};"));
                            if *role == ViewRole::Mut {
                                for (fi, f) in rec_decl.fields.iter().enumerate() {
                                    if let Some((cname, fty)) = def.fields.get(fi) {
                                        let fname = format!("f_{}", sanitize(&f.name));
                                        emit_a2c_pack_c_field(
                                            &mut self.out,
                                            &mut free_stmts,
                                            fty,
                                            &format!("{sh}.{cname}"),
                                            &format!("{rvar}->{fname}"),
                                            &format!("{sh}_{fi}"),
                                        );
                                    }
                                }
                            }
                            arguments.push(format!("&{sh}"));
                            for (fi, f) in rec_decl.fields.iter().enumerate() {
                                if let Some((cname, fty)) = def.fields.get(fi) {
                                    let fname = format!("f_{}", sanitize(&f.name));
                                    emit_a2c_unpack_c_field(
                                        &mut commit_stmts,
                                        fty,
                                        &format!("{rvar}->{fname}"),
                                        &format!("{sh}.{cname}"),
                                    );
                                }
                            }
                        }
                    }
                }
                ResKind::TypedSlice { elem, role } => {
                    let arg_ty =
                        self.view.resolve_use_ty(self.f.body.exprs[arg_id.0 as usize].ty)?;
                    let Ty::List(lid) = arg_ty else {
                        return Err(A2xReject::new(
                            "a2c.foreign-binding",
                            "typed slice lane requires a list argument",
                        ));
                    };
                    let elem_ty = self.view.list_elem(lid)?;
                    let list_cty = seed_ty_of(self.view, arg_ty)?.c_ty();
                    let c_elem_ty = crate::foreign::slice_elem_c_type(elem);
                    let lp = self.coll_list_ptr_expr(arg_id)?;
                    let lp_var = self.fresh_temp();
                    let is_mut = !matches!(role, ViewRole::Const);
                    let qual = if is_mut { "" } else { "const " };
                    self.out.push(format!("{qual}{list_cty} *{lp_var} = {lp};"));
                    match elem {
                        SliceElem::Rec(def) => {
                            let Ty::Record(rid) = elem_ty else {
                                return Err(A2xReject::new(
                                    "a2c.foreign-binding",
                                    "struct slice requires List<Record>",
                                ));
                            };
                            let rec_decl = self.view.record(rid).ok_or_else(|| {
                                A2xReject::new("a2x.internal", "unknown record in slice")
                            })?;
                            let sh = self.fresh_temp();
                            let idx = self.fresh_temp();
                            self.out.push(format!(
                                "{c_elem_ty} *{sh} = ({c_elem_ty} *)calloc({lp_var}->len ? {lp_var}->len : 1, sizeof({c_elem_ty}));"
                            ));
                            if !matches!(role, ViewRole::Out) {
                                self.out.push(format!(
                                    "for (size_t {idx} = 0; {idx} < {lp_var}->len; {idx}++) {{"
                                ));
                                let mut dummy_free = Vec::new();
                                for (fi, f) in rec_decl.fields.iter().enumerate() {
                                    if let Some((cname, fty)) = def.fields.get(fi) {
                                        let fname = format!("f_{}", sanitize(&f.name));
                                        if matches!(fty, ace_foreign_contract::resource::CFieldType::CStr) {
                                            free_stmts.push(format!(
                                                "for (size_t _fi_{sh}_{fi} = 0; _fi_{sh}_{fi} < {lp_var}->len; _fi_{sh}_{fi}++) {{ free((void *){sh}[_fi_{sh}_{fi}].{cname}); }}"
                                            ));
                                        }
                                        emit_a2c_pack_c_field(
                                            &mut self.out,
                                            &mut dummy_free,
                                            fty,
                                            &format!("    {sh}[{idx}].{cname}"),
                                            &format!("{lp_var}->data[{idx}].{fname}"),
                                            &format!("{sh}_{fi}"),
                                        );
                                    }
                                }
                                self.out.push("}".into());
                            }
                            free_stmts.push(format!("free({sh});"));
                            if is_mut {
                                let widx = self.fresh_temp();
                                commit_stmts.push(format!(
                                    "for (size_t {widx} = 0; {widx} < {lp_var}->len; {widx}++) {{"
                                ));
                                for (fi, f) in rec_decl.fields.iter().enumerate() {
                                    if let Some((cname, fty)) = def.fields.get(fi) {
                                        let fname = format!("f_{}", sanitize(&f.name));
                                        emit_a2c_unpack_c_field(
                                            &mut commit_stmts,
                                            fty,
                                            &format!("    {lp_var}->data[{widx}].{fname}"),
                                            &format!("{sh}[{widx}].{cname}"),
                                        );
                                    }
                                }
                                commit_stmts.push("}".into());
                            }
                            arguments.push(format!("({qual}{c_elem_ty} *){sh}"));
                            arguments.push(format!("(uint64_t)({lp_var}->len)"));
                        }
                        _ => {
                            if !is_mut
                                && !matches!(
                                    elem,
                                    SliceElem::Bool | SliceElem::I16 | SliceElem::U16
                                )
                            {
                                arguments.push(format!(
                                    "({qual}{c_elem_ty} *)({lp_var}->data)"
                                ));
                                arguments.push(format!("(uint64_t)({lp_var}->len)"));
                            } else {
                                let sh = self.fresh_temp();
                                let idx = self.fresh_temp();
                                self.out.push(format!(
                                    "{c_elem_ty} *{sh} = ({c_elem_ty} *)calloc({lp_var}->len ? {lp_var}->len : 1, sizeof({c_elem_ty}));"
                                ));
                                if !matches!(role, ViewRole::Out) {
                                    self.out.push(format!(
                                        "for (size_t {idx} = 0; {idx} < {lp_var}->len; {idx}++) {{ {sh}[{idx}] = ({c_elem_ty}){lp_var}->data[{idx}]; }}"
                                    ));
                                }
                                free_stmts.push(format!("free({sh});"));
                                if is_mut {
                                    let widx = self.fresh_temp();
                                    let elem_c_decl = seed_ty_of(self.view, elem_ty)?.c_ty();
                                    commit_stmts.push(format!(
                                        "for (size_t {widx} = 0; {widx} < {lp_var}->len; {widx}++) {{ {lp_var}->data[{widx}] = ({elem_c_decl}){sh}[{widx}]; }}"
                                    ));
                                }
                                arguments.push(format!("({qual}{c_elem_ty} *){sh}"));
                                arguments.push(format!("(uint64_t)({lp_var}->len)"));
                            }
                        }
                    }
                }
                _ => {
                    return Err(A2xReject::new(
                        "a2c.foreign-binding",
                        "foreign parameter lane is unsupported in C collections lowering",
                    ));
                }
            }
        }

        let ret_ty = self.view.resolve_use_ty(self.f.body.exprs[id.0 as usize].ty)?;
        let res_var = self.fresh_temp();
        let emit_fail = |out: &mut Vec<String>, free_stmts: &[String], code: &str| {
            out.push(format!("if ({code} != 0) {{"));
            for fs in free_stmts {
                out.push(format!("    {fs}"));
            }
            out.push(format!("    ace_foreign_fail({code});"));
            out.push("}".into());
        };

        if res.async_completion {
            let slot = self.fresh_temp();
            self.out.push(format!("a2x_async_slot {slot};"));
            self.out.push(format!("a2x_async_slot_init(&{slot});"));
            arguments.push("a2x_async_done_cb".to_string());
            arguments.push(format!("(uint64_t)(uintptr_t)&{slot}"));
            arguments.push(format!("&{slot}.cancel_flag"));
            let submit = self.fresh_temp();
            self.out.push(format!(
                "int32_t {submit} = {}({});",
                declaration.function.symbol,
                arguments.join(", ")
            ));
            emit_fail(&mut self.out, &free_stmts, &submit);
            let raw_val = self.fresh_temp();
            self.out.push(format!("long long {raw_val} = 0;"));
            let ast = self.fresh_temp();
            self.out.push(format!(
                "int32_t {ast} = a2x_async_slot_wait(&{slot}, &{raw_val});"
            ));
            emit_fail(&mut self.out, &free_stmts, &ast);
            for cs in &commit_stmts {
                self.out.push(cs.clone());
            }
            for fs in &free_stmts {
                self.out.push(fs.clone());
            }
            if ret_ty == Ty::Unit {
                return Ok("0".to_string());
            }
            let c_decl_ty = seed_ty_of(self.view, ret_ty)?.c_ty();
            match ret_ty {
                Ty::Bool => {
                    self.out
                        .push(format!("bool {res_var} = ({raw_val} != 0);"));
                }
                Ty::F32 => {
                    self.out.push(format!(
                        "uint32_t {res_var}_bits = (uint32_t){raw_val}; float {res_var}; memcpy(&{res_var}, &{res_var}_bits, 4);"
                    ));
                }
                Ty::F64 => {
                    self.out.push(format!(
                        "double {res_var}; memcpy(&{res_var}, &{raw_val}, 8);"
                    ));
                }
                _ => {
                    self.out
                        .push(format!("{c_decl_ty} {res_var} = ({c_decl_ty})({raw_val});"));
                }
            }
            return Ok(res_var);
        }

        let out_lane = match &res.form {
            ResourceForm::Pure { ret } => Some((false, ret.clone())),
            ResourceForm::Fallible { out: Some(o), .. } => Some((true, o.clone())),
            ResourceForm::Fallible { out: None, .. } => None,
        };

        let emit_rec_unpack = |out: &mut Vec<String>,
                               def: &ace_foreign_contract::resource::CStructDef,
                               c_src: &str,
                               dst_var: &str,
                               rty_c: &str|
         -> Result<(), A2xReject> {
            let Ty::Record(rid) = ret_ty else {
                return Err(A2xReject::new(
                    "a2c.foreign-contract",
                    "foreign RecVal return mismatch",
                ));
            };
            let rec_decl = self.view.record(rid).ok_or_else(|| {
                A2xReject::new("a2x.internal", "unknown return record")
            })?;
            out.push(format!("{rty_c} {dst_var} = {{0}};"));
            for (fi, f) in rec_decl.fields.iter().enumerate() {
                if let Some((cname, fty)) = def.fields.get(fi) {
                    let fname = format!("f_{}", sanitize(&f.name));
                    emit_a2c_unpack_c_field(
                        out,
                        fty,
                        &format!("{dst_var}.{fname}"),
                        &format!("{c_src}.{cname}"),
                    );
                }
            }
            Ok(())
        };

        match out_lane {
            None => {
                let status = self.fresh_temp();
                self.out.push(format!(
                    "int32_t {status} = {}({});",
                    declaration.function.symbol,
                    arguments.join(", ")
                ));
                emit_fail(&mut self.out, &free_stmts, &status);
                for cs in &commit_stmts {
                    self.out.push(cs.clone());
                }
                for fs in &free_stmts {
                    self.out.push(fs.clone());
                }
                Ok("0".to_string())
            }
            Some((false, ResOut::Void)) => {
                self.out.push(format!(
                    "{}({});",
                    declaration.function.symbol,
                    arguments.join(", ")
                ));
                for cs in &commit_stmts {
                    self.out.push(cs.clone());
                }
                for fs in &free_stmts {
                    self.out.push(fs.clone());
                }
                Ok("0".to_string())
            }
            Some((fallible, ResOut::OwnedStr)) => {
                let ob = self.fresh_temp();
                self.out.push(format!("AceOwnedBuf {ob} = {{0}};"));
                arguments.push(format!("&{ob}"));
                if fallible {
                    let st = self.fresh_temp();
                    self.out.push(format!(
                        "int32_t {st} = {}({});",
                        declaration.function.symbol,
                        arguments.join(", ")
                    ));
                    self.out.push(format!(
                        "if ({st} != 0) {{ if ({ob}.drop_fn) {ob}.drop_fn({ob}.ptr, {ob}.len, {ob}.cap); }}"
                    ));
                    emit_fail(&mut self.out, &free_stmts, &st);
                } else {
                    self.out.push(format!(
                        "{}({});",
                        declaration.function.symbol,
                        arguments.join(", ")
                    ));
                }
                for cs in &commit_stmts {
                    self.out.push(cs.clone());
                }
                for fs in &free_stmts {
                    self.out.push(fs.clone());
                }
                let tr = self.fresh_temp();
                self.out.push(format!("a2x_str {res_var} = {{0}};"));
                self.out.push(format!(
                    "a2x_trap_code {tr} = a2x_str_clone({ob}.ptr, (size_t){ob}.len, &{res_var});"
                ));
                self.out.push(format!(
                    "if ({ob}.drop_fn) {ob}.drop_fn({ob}.ptr, {ob}.len, {ob}.cap);"
                ));
                self.out.push(format!(
                    "if ({tr} != A2X_TRAP_NONE) return {fwd}({tr});",
                    fwd = self.ret_fwd
                ));
                Ok(res_var)
            }
            Some((fallible, ResOut::OwnedBytes)) => {
                let ob = self.fresh_temp();
                self.out.push(format!("AceOwnedBuf {ob} = {{0}};"));
                arguments.push(format!("&{ob}"));
                if fallible {
                    let st = self.fresh_temp();
                    self.out.push(format!(
                        "int32_t {st} = {}({});",
                        declaration.function.symbol,
                        arguments.join(", ")
                    ));
                    self.out.push(format!(
                        "if ({st} != 0) {{ if ({ob}.drop_fn) {ob}.drop_fn({ob}.ptr, {ob}.len, {ob}.cap); }}"
                    ));
                    emit_fail(&mut self.out, &free_stmts, &st);
                } else {
                    self.out.push(format!(
                        "{}({});",
                        declaration.function.symbol,
                        arguments.join(", ")
                    ));
                }
                for cs in &commit_stmts {
                    self.out.push(cs.clone());
                }
                for fs in &free_stmts {
                    self.out.push(fs.clone());
                }
                let tr = self.fresh_temp();
                let idx = self.fresh_temp();
                self.out.push(format!("a2x_list_u8 {res_var} = {{0}};"));
                self.out.push(format!(
                    "a2x_trap_code {tr} = a2x_coll_list_u8_new(&{res_var});"
                ));
                self.out.push(format!(
                    "for (size_t {idx} = 0; {tr} == A2X_TRAP_NONE && {idx} < (size_t){ob}.len; {idx}++) {{ {tr} = a2x_coll_list_u8_push(&{res_var}, {ob}.ptr[{idx}]); }}"
                ));
                self.out.push(format!(
                    "if ({ob}.drop_fn) {ob}.drop_fn({ob}.ptr, {ob}.len, {ob}.cap);"
                ));
                self.out.push(format!(
                    "if ({tr} != A2X_TRAP_NONE) {{ a2x_coll_list_u8_free(&{res_var}); return {fwd}({tr}); }}",
                    fwd = self.ret_fwd
                ));
                Ok(res_var)
            }
            Some((fallible, lane)) => {
                let raw_c_ty = match &lane {
                    ResOut::I32 => "int32_t".to_string(),
                    ResOut::U32 | ResOut::Char => "uint32_t".to_string(),
                    ResOut::Bool => "uint8_t".to_string(),
                    ResOut::I64 | ResOut::Handle { .. } | ResOut::TypedHandle(_) => {
                        "long long".to_string()
                    }
                    ResOut::U64 => "unsigned long long".to_string(),
                    ResOut::F32 => "float".to_string(),
                    ResOut::F64 => "double".to_string(),
                    ResOut::RecVal(def) => def.name.clone(),
                    ResOut::CEnum(def) => def.name.clone(),
                    ResOut::Void | ResOut::OwnedStr | ResOut::OwnedBytes => unreachable!(),
                };
                let raw_tmp = self.fresh_temp();
                if fallible {
                    self.out.push(format!("{raw_c_ty} {raw_tmp};"));
                    arguments.push(format!("&{raw_tmp}"));
                    let st = self.fresh_temp();
                    self.out.push(format!(
                        "int32_t {st} = {}({});",
                        declaration.function.symbol,
                        arguments.join(", ")
                    ));
                    emit_fail(&mut self.out, &free_stmts, &st);
                } else {
                    self.out.push(format!(
                        "{raw_c_ty} {raw_tmp} = {}({});",
                        declaration.function.symbol,
                        arguments.join(", ")
                    ));
                }
                for cs in &commit_stmts {
                    self.out.push(cs.clone());
                }
                for fs in &free_stmts {
                    self.out.push(fs.clone());
                }
                if let ResOut::RecVal(def) = &lane {
                    let rty_c = seed_ty_of(self.view, ret_ty)?.c_ty();
                    emit_rec_unpack(&mut self.out, def, &raw_tmp, &res_var, &rty_c)?;
                    return Ok(res_var);
                }
                if matches!(lane, ResOut::Bool) {
                    self.out.push(format!(
                        "if ((uint32_t)({raw_tmp}) > 1u) ace_foreign_fail(INT32_MIN + 1);"
                    ));
                    self.out
                        .push(format!("bool {res_var} = ({raw_tmp} != 0);"));
                    return Ok(res_var);
                }
                if !res.wide_scalars
                    && matches!(
                        lane,
                        ResOut::I64 | ResOut::U64 | ResOut::Handle { .. }
                    )
                {
                    if matches!(lane, ResOut::U64) {
                        self.out.push(format!(
                            "if ((unsigned long long)({raw_tmp}) > 0x7fffffffLL) ace_foreign_fail(-2147483646);"
                        ));
                    } else {
                        self.out.push(format!(
                            "if (({raw_tmp}) < INT32_MIN || ({raw_tmp}) > INT32_MAX) ace_foreign_fail(-2147483646);"
                        ));
                    }
                    self.out
                        .push(format!("int32_t {res_var} = (int32_t)({raw_tmp});"));
                    return Ok(res_var);
                }
                let out_c_ty = seed_ty_of(self.view, ret_ty)?.c_ty();
                self.out
                    .push(format!("{out_c_ty} {res_var} = ({out_c_ty})({raw_tmp});"));
                Ok(res_var)
            }
        }
    }

    /// The reading expression of a local (pointer params deref).
    fn local_read(&self, id: u32) -> String {
        let name = self.local_name_of(hir::LocalId(id));
        match self.passes.get(&id) {
            Some(ParamPass::ConstPtr) | Some(ParamPass::MutPtr) => format!("(*{})", name),
            _ => name,
        }
    }

    fn seed_ty(&self, ty: Ty) -> Result<SeedCollTy, A2xReject> {
        seed_ty_of(self.view, ty)
    }

    /// The owned-kind classification of a type (mirror of the facts'
    /// TypeClassifier, resolved through the view).
    fn owned_kind_of_ty(&self, ty: Ty) -> Option<OwnedKind> {
        match ty {
            Ty::StrOwned => Some(OwnedKind::Str),
            Ty::List(_) => Some(OwnedKind::List),
            Ty::Record(id) => {
                let rec = self.view.record(id)?;
                rec.resource.then_some(OwnedKind::Deep(hir::TypeId(id)))
            }
            Ty::Variant(id) => {
                let v = self.view.variant(id)?;
                let owns = v.arms.iter().any(|a| {
                    a.payload
                        .as_ref()
                        .and_then(|p| self.owned_kind_of_ty(*p))
                        .is_some()
                });
                owns.then_some(OwnedKind::Deep(hir::TypeId(id)))
            }
            _ => None,
        }
    }

    /// The free-helper call of an owned kind (idempotent frees by
    /// construction — the T-02 freeze).
    fn free_call(&self, kind: OwnedKind, ty_of_local: Option<Ty>) -> String {
        match kind {
            OwnedKind::Str => "a2x_str_free".into(),
            OwnedKind::List => {
                if let Some(Ty::List(li)) = ty_of_local {
                    if let Ok(elem) = self.view.list_elem(li) {
                        if let Ok(tag) = self.seed_ty(elem).map(|t| t.elem_tag()) {
                            return format!("a2x_coll_list_{}_free", tag);
                        }
                    }
                }
                "a2x_coll_list_free".into()
            }
            OwnedKind::Deep(tid) => {
                if let Some(r) = self.view.record(tid.0) {
                    format!("a2x_coll_free_rec_{}", sanitize(&r.name))
                } else if let Some(v) = self.view.variant(tid.0) {
                    format!("a2x_coll_free_var_{}", sanitize(&v.name))
                } else {
                    format!("a2x_coll_free_T{}", tid.0)
                }
            }
        }
    }

    /// Render one scheduled free set as statements.
    fn free_stmts(&self, frees: &[FreeRef]) -> Vec<String> {
        frees.iter().filter_map(|r| self.free_stmt_of(r)).collect()
    }

    /// PLAN-1036 (AUDIT-1024 F35): the fresh temp plus the free list of the
    /// cooperative back-edge poll for the loop whose body block is `lb` —
    /// the per-iteration deaths AND the loop survivors (idempotent frees
    /// keep the overlap with the fall-through schedule safe). The caller
    /// renders the same `a2x_coll_poll()` trap-check the fall-through
    /// back edge emits.
    fn back_edge_poll(&mut self, lb: hir::BlockId) -> (String, String) {
        let mut poll_frees: Vec<String> = Vec::new();
        if let Some(frees) = self.facts.exit_frees.get(&(lb.0, None)) {
            poll_frees.extend(self.free_stmts(frees));
        }
        if let Some(surv) = self.facts.loop_survivors.get(&lb.0) {
            for l in surv {
                if let Ok(ty) = self.local_ty(hir::LocalId(*l)) {
                    if let Some(kind) = self.owned_kind_of_ty(ty) {
                        poll_frees.push(format!(
                            "{}(&{});",
                            self.free_call(kind, Some(ty)),
                            self.local_name_of(hir::LocalId(*l))
                        ));
                    }
                }
            }
        }
        let t = self.fresh_temp();
        let frees = if poll_frees.is_empty() {
            String::new()
        } else {
            format!(" {}", poll_frees.join(" "))
        };
        (t, frees)
    }

    fn free_stmt_of(&self, r: &FreeRef) -> Option<String> {
        match r {
            FreeRef::Local(l) => {
                let ty = self.local_ty(hir::LocalId(*l)).ok()?;
                let kind = self.owned_kind_of_ty(ty)?;
                Some(format!(
                    "{}(&{});",
                    self.free_call(kind, Some(ty)),
                    self.local_name_of(hir::LocalId(*l))
                ))
            }
            FreeRef::Temp(e, kind) => {
                let slot = if self.wrapper_temps.contains(e) {
                    format!("e{}.value", e)
                } else {
                    format!("e{}", e)
                };
                let expr_ty = self
                    .f
                    .body
                    .exprs
                    .get(*e as usize)
                    .and_then(|ex| self.view.resolve_use_ty(ex.ty).ok());
                Some(format!("{}(&{});", self.free_call(*kind, expr_ty), slot))
            }
        }
    }

    /// The err_frees of a node as statements, optionally EXCLUDING a
    /// consumed operand temp (the `wrap_consume` protocol: the helper
    /// owns its failure-path free of the moved input).
    fn err_frees_of(&self, expr_id: u32, exclude: Option<u32>) -> Vec<String> {
        match self.facts.err_frees.get(&expr_id) {
            Some(set) => set
                .iter()
                .filter(|r| match r {
                    FreeRef::Temp(e, _) => Some(*e) != exclude,
                    _ => true,
                })
                .filter_map(|r| self.free_stmt_of(r))
                .collect(),
            None => Vec::new(),
        }
    }

    /// The one-line trap-check block of a trap-code call:
    /// `{ a2x_trap_code t<n> = <call>; if (t<n> != A2X_TRAP_NONE)
    /// { <frees> return <fwd>(t<n>); } }`.
    fn trap_check(&mut self, call: String, frees: &[String]) {
        let t = self.fresh_temp();
        let frees = if frees.is_empty() {
            String::new()
        } else {
            format!(" {}", frees.join(" "))
        };
        self.out.push(format!(
            "{{ a2x_trap_code {t} = {call}; if ({t} != A2X_TRAP_NONE) {{{frees} return {fwd}({t}); }} }}",
            t = t,
            call = call,
            frees = frees,
            fwd = self.ret_fwd
        ));
    }

    /// Emit a fallible TRAP-CODE call with an out-param value: declare
    /// `e<id>` of `ety`, call with `&e<id>` spliced by the caller, then
    /// the trap check with the node's err frees.
    fn fall_out_pre(&mut self, id: hir::ExprId, ety: &str) -> String {
        let name = format!("e{}", id.0);
        self.out.push(format!("{} {};", ety, name));
        name
    }

    /// Emit a fallible STRUCT-RESULT call (checked i32, str len, user
    /// calls): declare `e<id>` of the result type, call, trap-check.
    /// Returns the `.value` reading expression.
    fn fall_res(&mut self, id: hir::ExprId, rty: &str, call: String) -> Result<String, A2xReject> {
        let name = format!("e{}", id.0);
        // a free schedule referencing this temp frees the VALUE inside
        // the wrapper, never the wrapper itself
        self.wrapper_temps.insert(id.0);
        let frees = self.err_frees_of(id.0, None);
        let frees = if frees.is_empty() {
            String::new()
        } else {
            format!(" {}", frees.join(" "))
        };
        self.out.push(format!(
            "{rty} {name} = {call}; if ({name}.trap != A2X_TRAP_NONE) {{{frees} return {fwd}({name}.trap); }}",
            rty = rty,
            name = name,
            call = call,
            frees = frees,
            fwd = self.ret_fwd
        ));
        Ok(format!("{}.value", name))
    }

    fn block(&mut self, block: hir::BlockId) -> Result<(), A2xReject> {
        let stmts = self.f.body.blocks[block.0 as usize].stmts.clone();
        for (si, stmt) in stmts.iter().enumerate() {
            self.stmt(block.0, si, stmt)?;
        }
        // fall-through end: the scoped deaths of locals defined in this
        // block (exit_frees[(block, None)]) — a trailing terminator
        // carries its own exit key and leaves nothing fall-through-live
        let terminated = matches!(
            stmts.last(),
            Some(hir::Stmt::Return { .. })
                | Some(hir::Stmt::Fail { .. })
                | Some(hir::Stmt::Break { .. })
                | Some(hir::Stmt::Continue { .. })
        );
        if !terminated {
            if let Some(frees) = self.facts.exit_frees.get(&(block.0, None)) {
                for line in self.free_stmts(frees) {
                    self.out.push(line);
                }
            }
        }
        Ok(())
    }

    fn stmt(&mut self, block: u32, si: usize, s: &hir::Stmt) -> Result<(), A2xReject> {
        match s {
            hir::Stmt::Let { local, value } => {
                let ty = self.local_ty(*local)?;
                let cty = coll_c_value_ty(self.view, ty)?;
                // an owned-position literal promotes (a2x_str_from_lit)
                let v = if is_lit(self.f.body, *value) && matches!(ty, Ty::StrOwned) {
                    self.owned_or_plain_child(*value)?
                } else {
                    self.expr(*value)?
                };
                let name = self.local_name_of(*local);
                self.out.push(format!("{} {} = {};", cty, name, v));
                let referenced = self.f.body.exprs.iter().any(|e| {
                    matches!(
                        e.kind,
                        hir::ExprKind::ReadLocal { local: l }
                            | hir::ExprKind::BorrowMut { local: l }
                            if l == *local
                    )
                }) || self.facts.exit_frees.values().any(|fs| {
                    fs.iter()
                        .any(|r| matches!(r, FreeRef::Local(l) if *l == local.0))
                });
                if !referenced {
                    self.out
                        .push(format!("(void){}; /* /W4: unused binding */", name));
                }
                Ok(())
            }
            hir::Stmt::Return { value } => {
                let owned_ret = self
                    .view
                    .resolve_use_ty(self.f.body.exprs[value.0 as usize].ty)
                    .map(|t| matches!(t, Ty::StrOwned))
                    .unwrap_or(false);
                let v = if is_lit(self.f.body, *value) && owned_ret {
                    self.owned_or_plain_child(*value)?
                } else {
                    self.expr(*value)?
                };
                if let Some(frees) = self.facts.exit_frees.get(&(block, Some(si))) {
                    for line in self.free_stmts(frees) {
                        self.out.push(line);
                    }
                }
                self.out.push(format!("return {}({});", self.ret_value, v));
                Ok(())
            }
            hir::Stmt::Assign { place, value } => {
                let p = &self.f.body.places[place.0 as usize];
                let local_ty = self.local_ty(p.local)?;
                let (field_names, target_ty) = match &p.kind {
                    hir::PlaceKind::Local => (Vec::new(), local_ty),
                    hir::PlaceKind::FieldPath(path) => self.resolve_field_names(local_ty, path)?,
                };
                let owned_place = matches!(target_ty, Ty::StrOwned);
                let v = if is_lit(self.f.body, *value) && owned_place {
                    self.owned_or_plain_child(*value)?
                } else {
                    self.expr(*value)?
                };
                if field_names.is_empty() {
                    // the OLD value frees at commit — after the RHS fully
                    // materialized (the replace_frees schedule)
                    if self.facts.replace_frees.contains_key(&(block, si)) {
                        if let Some(kind) = self.owned_kind_of_ty(local_ty) {
                            self.out.push(format!(
                                "{}(&{});",
                                self.free_call(kind, Some(local_ty)),
                                self.local_name_of(p.local)
                            ));
                        }
                    }
                    self.out
                        .push(format!("{} = {};", self.local_name_of(p.local), v));
                } else {
                    let mut target = self.local_read(p.local.0);
                    for name in &field_names {
                        target.push('.');
                        target.push_str(name);
                    }
                    if let Some(kind) = self.owned_kind_of_ty(target_ty) {
                        self.out.push(format!(
                            "{}(&{});",
                            self.free_call(kind, Some(target_ty)),
                            target
                        ));
                    }
                    self.out.push(format!("{} = {};", target, v));
                }
                Ok(())
            }
            hir::Stmt::If { cond, then, els } => {
                let c = self.expr(*cond)?;
                // Materialize into a bool temporary so constant conditions
                // (e.g. `if (true)` / `for (true)`) do not trigger MSVC C4127.
                let t = self.fresh_temp();
                self.out.push(format!("bool {} = (bool)({});", t, c));
                self.out.push(format!("if ({}) {{", t));
                self.block(*then)?;
                if let Some(eb) = els {
                    self.out.push("} else {".to_string());
                    self.block(*eb)?;
                }
                self.out.push("}".to_string());
                Ok(())
            }
            hir::Stmt::Loop { id, body: lb, .. } => {
                self.out.push("for (;;) {".to_string());
                self.loop_stack.push((*id, *lb));
                let lowered = self.block(*lb);
                self.loop_stack.pop();
                lowered?;
                // back-edge: the body block's fall-through scoped deaths
                // were already emitted by `block()`; the cooperative
                // poll's error path re-lists them plus the loop
                // survivors (idempotent frees make the overlap safe —
                // the T-02 freeze)
                if !ace_a2x_core::semantic_view::block_always_terminates(self.f.body, *lb) {
                    let (t, frees) = self.back_edge_poll(*lb);
                    self.out.push(format!(
                        "{{ a2x_trap_code {t} = a2x_coll_poll(); if ({t} != A2X_TRAP_NONE) {{{frees} return {fwd}({t}); }} }}",
                        t = t,
                        frees = frees,
                        fwd = self.ret_fwd
                    ));
                }
                self.out.push("}".to_string());
                Ok(())
            }
            hir::Stmt::Break { .. } => {
                if let Some(frees) = self.facts.exit_frees.get(&(block, Some(si))) {
                    for line in self.free_stmts(frees) {
                        self.out.push(line);
                    }
                }
                self.out.push("break;".to_string());
                Ok(())
            }
            hir::Stmt::Continue { target } => {
                if let Some(frees) = self.facts.exit_frees.get(&(block, Some(si))) {
                    for line in self.free_stmts(frees) {
                        self.out.push(line);
                    }
                }
                // PLAN-1036 (F35): every `continue` IS a back edge — it pays
                // the same 1-WU poll and cancel check the fall-through back
                // edge pays, and its error path frees the same survivors.
                if let Some(lb) = self
                    .loop_stack
                    .iter()
                    .rev()
                    .find(|(id, _)| id == target)
                    .map(|(_, lb)| *lb)
                {
                    let (t, frees) = self.back_edge_poll(lb);
                    self.out.push(format!(
                        "{{ a2x_trap_code {t} = a2x_coll_poll(); if ({t} != A2X_TRAP_NONE) {{{frees} return {fwd}({t}); }} }}",
                        t = t,
                        frees = frees,
                        fwd = self.ret_fwd
                    ));
                }
                self.out.push("continue;".to_string());
                Ok(())
            }
            hir::Stmt::Eval { value } => {
                // side statements and trap checks already emitted inside
                // the lowering; the value (if any) is dropped
                self.expr(*value)?;
                Ok(())
            }
            hir::Stmt::Fail { value } => {
                let msg = self.expr(*value)?;
                let _ = msg;
                if let Some(frees) = self.facts.exit_frees.get(&(block, Some(si))) {
                    for line in self.free_stmts(frees) {
                        self.out.push(line);
                    }
                }
                self.out
                    .push(format!("return {}(A2X_TRAP_LANG_ERROR);", self.ret_fwd));
                Ok(())
            }
            hir::Stmt::Drop { .. } => Err(A2xReject::unsupported_stmt(
                "explicit Drop is outside the collections lowering surface",
            )),
        }
    }

    /// A child in an owned-value slot: owned-producing children lower to
    /// their temps; a literal promotes through `a2x_str_from_lit` into a
    /// named `e<child>` temp exactly where the facts model the pending.
    fn owned_or_plain_child(&mut self, child: hir::ExprId) -> Result<String, A2xReject> {
        if let hir::ExprKind::StrLit { value } = &self.f.body.exprs[child.0 as usize].kind {
            let lit = c_str_lit(value);
            let name = self.fall_out_pre(child, "a2x_str");
            let frees = self.err_frees_of(child.0, None);
            self.trap_check(
                format!(
                    "a2x_str_from_lit({lit}.data, {lit}.len, &{name})",
                    lit = lit,
                    name = name
                ),
                &frees,
            );
            return Ok(name);
        }
        self.expr(child)
    }

    /// A whole-local reference to a list operand (mutable or shared).
    fn list_place(&self, e: hir::ExprId) -> Result<(String, Ty), A2xReject> {
        match &self.f.body.exprs[e.0 as usize].kind {
            hir::ExprKind::ReadLocal { local } => {
                let ty = self.local_ty(*local)?;
                // PLAN-946: a pointer-passed List param IS the operand
                // pointer — pass the name bare (no second `&`).
                if matches!(ty, Ty::List(_))
                    && matches!(
                        self.passes.get(&local.0),
                        Some(ParamPass::MutPtr) | Some(ParamPass::ConstPtr)
                    )
                {
                    return Ok((self.local_name_of(*local), ty));
                }
                Ok((format!("&{}", self.local_name_of(*local)), ty))
            }
            other => Err(A2xReject::unsupported_expr(format!(
                "list operand must be a whole-local read (found `{:?}`)",
                other
            ))),
        }
    }

    fn list_tag_of(&self, ty: Ty) -> Result<String, A2xReject> {
        match ty {
            Ty::List(li) => {
                let elem = self.view.list_elem(li)?;
                Ok(self.seed_ty(elem)?.elem_tag())
            }
            other => Err(A2xReject::unsupported_type(format!(
                "expected list operand, found `{:?}`",
                other
            ))),
        }
    }

    fn elem_ty_of(&self, ty: Ty) -> Result<Ty, A2xReject> {
        match ty {
            Ty::List(li) => self.view.list_elem(li),
            other => Err(A2xReject::unsupported_type(format!(
                "expected list operand, found `{:?}`",
                other
            ))),
        }
    }

    /// A borrowed text operand: owned locals read as `&local`, literals
    /// as a compound-literal view, and checked-view POINTER temps pass
    /// as-is (no promotion — the facts walker does not model a temp
    /// here).
    fn text_operand(&mut self, operand: hir::ExprId) -> Result<String, A2xReject> {
        let o = self.expr(operand)?;
        if self.is_view_pointer_node(operand) {
            return Ok(o);
        }
        Ok(format!("(&{})", o))
    }

    /// PLAN-964 (L-22/FStr): the owned-Str value of a Str-typed expr —
    /// the expr lowering ALREADY unwraps result wrappers (`e<id>.value`
    /// for concat/display temps); plain `a2x_str` locals/literals pass
    /// as-is. Used by concat/eq/ne operands.
    fn str_value_of(&mut self, operand: hir::ExprId) -> Result<String, A2xReject> {
        self.expr(operand)
    }

    fn expr(&mut self, id: hir::ExprId) -> Result<String, A2xReject> {
        let e = self
            .f
            .body
            .exprs
            .get(id.0 as usize)
            .ok_or_else(|| A2xReject::new("a2x.internal", "expr index out of range"))?;
        let kind = e.kind.clone();
        match kind {
            hir::ExprKind::ReadLocal { local } => Ok(self.local_read(local.0)),
            hir::ExprKind::Constant { value } => Ok(value.to_string()),
            // PLAN-972 (T-03): typed scalar constants inline (mirror of
            // the text lane's literal forms).
            hir::ExprKind::NumericConst { ty, bits } => crate::lower::numeric_const_c(ty, bits),
            // PLAN-972 (T-03): the 961 conversion matrix — identity passes
            // through; checked conversions ride the shared helpers
            // (a2x_c_<from>_<to>, now in the collections header).
            hir::ExprKind::Cast { operand, to } => {
                let v = self.expr(operand)?;
                let from = self
                    .view
                    .resolve_use_ty(self.f.body.exprs[operand.0 as usize].ty)?;
                let from_b = crate::lower::c_builtin_of(from)?;
                if from_b == to {
                    return Ok(v);
                }
                let f_name = crate::lower::c_bname(from_b);
                let t_name = crate::lower::c_bname(to);
                let chan = crate::lower::c_result_ty(crate::lower::builtin_ty_of(to)?)?;
                self.fall_res(id, &chan, format!("a2x_c_{f_name}_{t_name}({v})"))
            }
            hir::ExprKind::Binary { op, lhs, rhs, .. } => {
                let l = self.expr(lhs)?;
                let r = self.expr(rhs)?;
                match op {
                    hir::BinOp::AddI32 => {
                        self.fall_res(id, "a2x_result", format!("a2x_add({l}, {r})"))
                    }
                    hir::BinOp::SubI32 => {
                        self.fall_res(id, "a2x_result", format!("a2x_sub({l}, {r})"))
                    }
                    hir::BinOp::MulI32 => {
                        self.fall_res(id, "a2x_result", format!("a2x_mul({l}, {r})"))
                    }
                    hir::BinOp::DivI32 => {
                        self.fall_res(id, "a2x_result", format!("a2x_div({l}, {r})"))
                    }
                    hir::BinOp::RemI32 => {
                        self.fall_res(id, "a2x_result", format!("a2x_rem({l}, {r})"))
                    }
                    hir::BinOp::LtI32 => Ok(format!("({l} < {r})")),
                    hir::BinOp::LeI32 => Ok(format!("({l} <= {r})")),
                    hir::BinOp::GtI32 => Ok(format!("({l} > {r})")),
                    hir::BinOp::GeI32 => Ok(format!("({l} >= {r})")),
                    hir::BinOp::Eq => {
                        let ty = self
                            .view
                            .resolve_use_ty(self.f.body.exprs[lhs.0 as usize].ty)?;
                        if matches!(ty, Ty::StrOwned) {
                            Ok(format!("a2x_str_eq(&{l}, &{r})"))
                        } else {
                            Ok(format!("({l} == {r})"))
                        }
                    }
                    hir::BinOp::Ne => {
                        let ty = self
                            .view
                            .resolve_use_ty(self.f.body.exprs[lhs.0 as usize].ty)?;
                        if matches!(ty, Ty::StrOwned) {
                            Ok(format!("a2x_str_ne(&{l}, &{r})"))
                        } else {
                            Ok(format!("({l} != {r})"))
                        }
                    }
                    // PLAN-961: typed numeric ops via the shared matrix.
                    // PLAN-961: typed numeric ops (comparisons native;
                    // arith on typed fall_res temps).
                    hir::BinOp::Num { op, ty } => {
                        use hir::NumOpKind as K;
                        let bty = ty;
                        let name = crate::lower::c_bname(bty);
                        let is_cmp = matches!(op, K::Lt | K::Le | K::Gt | K::Ge | K::Eq | K::Ne);
                        if is_cmp {
                            let o = match op {
                                K::Lt => "<",
                                K::Le => "<=",
                                K::Gt => ">",
                                K::Ge => ">=",
                                K::Eq => "==",
                                _ => "!=",
                            };
                            return Ok(format!("({l} {o} {r})"));
                        }
                        if matches!(bty, hir::BuiltinType::F32 | hir::BuiltinType::F64) {
                            let chan = if matches!(bty, hir::BuiltinType::F32) {
                                "a2x_result_f32"
                            } else {
                                "a2x_result_f64"
                            };
                            let f: String = match op {
                                K::Add => return Ok(format!("({l} + {r})")),
                                K::Sub => return Ok(format!("({l} - {r})")),
                                K::Mul => return Ok(format!("({l} * {r})")),
                                K::Div => format!("a2x_div_{name}"),
                                K::Rem => format!("a2x_rem_{name}"),
                                _ => {
                                    return Err(A2xReject::unsupported_op(format!(
                                        "float bit op {op:?}"
                                    )))
                                }
                            };
                            return self.fall_res(id, chan, format!("{f}({l}, {r})"));
                        }
                        let t = crate::lower::builtin_ty_of(bty)?;
                        let chan = crate::lower::c_typed_int_op_result_ty(t)?;
                        let dom = crate::lower::c_dom_ty(t)?;
                        let cast = crate::lower::c_ty(t)?;
                        let f = match op {
                            K::Add => format!("a2x_add_{name}"),
                            K::Sub => format!("a2x_sub_{name}"),
                            K::Mul => format!("a2x_mul_{name}"),
                            K::Div => format!("a2x_div_{name}"),
                            K::Rem => format!("a2x_rem_{name}"),
                            K::And => format!("a2x_and_{name}"),
                            K::Or => format!("a2x_or_{name}"),
                            K::Xor => format!("a2x_xor_{name}"),
                            K::Shl => format!("a2x_shl_{name}"),
                            K::Shr => format!("a2x_shr_{name}"),
                            _ => unreachable!(),
                        };
                        let val =
                            self.fall_res(id, chan, format!("{f}(({dom})({l}), ({dom})({r}))"))?;
                        Ok(format!("(({cast})({val}))"))
                    }
                }
            }
            hir::ExprKind::Unary { op, operand } => {
                let o = self.expr(operand)?;
                match op {
                    hir::UnaryOp::NegI32 => {
                        self.fall_res(id, "a2x_result", format!("a2x_neg({o})"))
                    }
                    hir::UnaryOp::NotBool => Ok(format!("!({o})")),
                    // PLAN-961: typed negation (float inline flip; the
                    // operand's range was verified — C unary minus on the
                    // in-range narrow value cannot overflow the width).
                    hir::UnaryOp::NegNumeric(bty) => match bty {
                        hir::BuiltinType::F32
                        | hir::BuiltinType::F64
                        | hir::BuiltinType::I8
                        | hir::BuiltinType::I64 => Ok(format!("(-({}))", o)),
                        other => Err(A2xReject::unsupported_op(format!(
                            "typed negation on {other:?}"
                        ))),
                    },
                }
            }
            hir::ExprKind::Logical { op, lhs, rhs } => {
                // bool operands are pure inline expressions in this
                // domain (comparisons / is-tests / logicals); a
                // side-statement operand would break C short-circuit
                let l = self.expr(lhs)?;
                let r = self.expr(rhs)?;
                Ok(match op {
                    hir::LogicOp::And => format!("({l} && {r})"),
                    hir::LogicOp::Or => format!("({l} || {r})"),
                })
            }
            hir::ExprKind::Call {
                callee,
                eval_args,
                bindings,
            } => {
                let target = callee.0 as usize;
                if self.view.foreign_by_def(target).is_some() {
                    return self.lower_foreign_coll_call(id, target, &eval_args, &bindings);
                }
                let func = if let Some(sym) = self.view.trace_symbol(target) {
                    let suffix = if sym == "hir.test.mark_a" { "a" } else { "b" };
                    format!("a2x_mark_{}", suffix)
                } else if let Some(t) = self.view.fn_by_def(target) {
                    c_fn_name(t.source_name)
                } else if let Some(x) = self.view.external_by_def(target) {
                    c_fn_name(&x.source_name)
                } else {
                    return Err(A2xReject::unsupported_expr("call target not admitted"));
                };
                // PLAN-946: a View-mode List param passes its ADDRESS at
                // the call (the callee takes `a2x_list_*`* and its
                // mutations are visible in the caller).
                let shared_list_param: Vec<bool> = if let Some(t) = self.view.fn_by_def(target) {
                    t.params
                        .iter()
                        .map(|p| p.mode == hir::ParamMode::View && matches!(p.ty, Ty::List(_)))
                        .collect()
                } else if let Some(x) = self.view.external_by_def(target) {
                    x.params
                        .iter()
                        .zip(x.modes.iter())
                        .map(|(ty, m)| *m == hir::ParamMode::View && matches!(ty, Ty::List(_)))
                        .collect()
                } else {
                    Vec::new()
                };
                // PLAN-972 (T-03): str-borrowed callee params take the
                // operand's VIEW form (plain values get &x; pointer params
                // pass through).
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
                // PLAN-972 (T-08): View-mode Record/Variant callee params
                // are ConstPtr (`const a2x_rec_X*` / `const a2x_var_X*`) —
                // the argument passes its ADDRESS, unless it is itself a
                // pointer-passed local of the caller (already the
                // address; passing a user Option/record value by struct
                // previously mismatched the prototype — C4047/C2440).
                let ref_ptr_param: Vec<bool> = if let Some(t) = self.view.fn_by_def(target) {
                    t.params
                        .iter()
                        .map(|p| {
                            p.mode == hir::ParamMode::View
                                && matches!(p.ty, Ty::Record(_) | Ty::Variant(_))
                        })
                        .collect()
                } else {
                    Vec::new()
                };
                let mut args = Vec::new();
                for (i, a) in eval_args.iter().enumerate() {
                    let v = if str_view_param.get(i).copied().unwrap_or(false) {
                        self.text_operand(*a)?
                    } else {
                        self.expr(*a)?
                    };
                    if shared_list_param.get(i).copied().unwrap_or(false) {
                        if v.starts_with('&') {
                            args.push(v);
                        } else {
                            args.push(format!("&{v}"));
                        }
                    } else if ref_ptr_param.get(i).copied().unwrap_or(false) {
                        let already_ptr = v.starts_with('&')
                            || matches!(
                                &self.f.body.exprs[a.0 as usize].kind,
                                hir::ExprKind::ReadLocal { local }
                                    if matches!(
                                        self.passes.get(&local.0),
                                        Some(ParamPass::ConstPtr) | Some(ParamPass::MutPtr)
                                    )
                            );
                        if already_ptr {
                            args.push(v);
                        } else {
                            args.push(format!("&{v}"));
                        }
                    } else {
                        args.push(v);
                    }
                }
                let rty = ret_kind_of(
                    self.view,
                    self.view
                        .resolve_use_ty(self.f.body.exprs[id.0 as usize].ty)?,
                )?
                .c_ret_ty();
                self.fall_res(id, &rty, format!("{}({})", func, args.join(", ")))
            }
            hir::ExprKind::StrLit { value } => {
                // borrowed literal; owned positions promote via the parent
                Ok(c_str_lit(&value))
            }
            hir::ExprKind::TextLen { operand } => {
                let o = self.text_operand(operand)?;
                self.fall_res(id, "a2x_result", format!("a2x_str_len({o})"))
            }
            hir::ExprKind::TextLenBytes { operand } => {
                let o = self.text_operand(operand)?;
                self.fall_res(id, "a2x_result", format!("a2x_str_len_bytes({o})"))
            }
            // PLAN-972 (T-03): the scalar-indexed text/char expression
            // surface (char IS its codepoint; slices are borrowed views).
            hir::ExprKind::TextCharAt { operand, index } => {
                let o = self.text_operand(operand)?;
                let i = self.expr(index)?;
                self.fall_res(id, "a2x_char_result", format!("a2x_str_char_at({o}, {i})"))
            }
            hir::ExprKind::TextSlice {
                operand,
                start,
                end,
            } => {
                let o = self.text_operand(operand)?;
                let a = self.expr(start)?;
                let b = self.expr(end)?;
                self.fall_res(
                    id,
                    "a2x_strv_result",
                    format!("a2x_str_slice({o}, {a}, {b})"),
                )
            }
            hir::ExprKind::TextToOwned { operand } => {
                let o = self.text_operand(operand)?;
                self.fall_res(id, "a2x_stro_result", format!("a2x_str_to_owned({o})"))
            }
            // (TextConcat is handled by the pre-existing FStr arm in
            // expr_rest — the out-param stro_result form.)
            hir::ExprKind::CharLit { scalar } => Ok(format!("(uint32_t){}", scalar)),
            hir::ExprKind::CharToCodepoint { operand } => {
                let o = self.expr(operand)?;
                Ok(format!("((int32_t)({o}))"))
            }
            hir::ExprKind::CharFromCodepoint { operand } => {
                let o = self.expr(operand)?;
                self.fall_res(
                    id,
                    "a2x_char_result",
                    format!("a2x_char_from_codepoint({o})"),
                )
            }
            // PLAN-975 B1: `c.to(Str)` — char materialized as a fresh
            // owned 1-scalar Str (the shared decode/parse primitive).
            hir::ExprKind::TextFromChar { operand } => {
                let o = self.expr(operand)?;
                self.fall_res(id, "a2x_stro_result", format!("a2x_str_from_char({o})"))
            }
            // PLAN-972 (T-03): capture-free closure VALUES — the C function
            // designator IS the closure value (function pointers decay);
            // the indirect call falls through the body's result channel.
            hir::ExprKind::CreateClosure { callee, captures } => {
                if !captures.is_empty() {
                    return Err(A2xReject::unsupported_op(
                        "capturing closures await the C closure-env unit (PLAN-972)",
                    ));
                }
                let f = self
                    .view
                    .fn_by_def(callee.0 as usize)
                    .ok_or_else(|| A2xReject::unsupported_expr("closure callee def not in view"))?;
                Ok(crate::lower::c_fn_name(f.source_name))
            }
            hir::ExprKind::CallClosure { callee, eval_args } => {
                let f = self.expr(callee)?;
                let mut args = Vec::new();
                for a in eval_args {
                    args.push(self.expr(a)?);
                }
                let sig_ty = self.view.resolve_use_ty(e.ty)?;
                let chan = coll_ret_chan_of(self.view, sig_ty)?;
                self.fall_res(id, &chan, format!("{f}({})", args.join(", ")))
            }
            hir::ExprKind::TextClone { operand } => {
                let o = self.expr(operand)?;
                let name = self.fall_out_pre(id, "a2x_str");
                let frees = self.err_frees_of(id.0, None);
                self.trap_check(
                    format!(
                        "a2x_str_clone(({o}).data, ({o}).len, &{name})",
                        o = o,
                        name = name
                    ),
                    &frees,
                );
                Ok(name)
            }
            hir::ExprKind::RecordCtor {
                record,
                eval_args,
                bindings,
            } => {
                // source-order argument temps first (owned/promoted
                // values materialize exactly where the facts model them)
                let mut arg_vals: Vec<String> = Vec::new();
                for a in &eval_args {
                    arg_vals.push(self.owned_or_plain_child(*a)?);
                }
                // ctor charge (fallible; frees = the pending arg temps)
                let frees = self.err_frees_of(id.0, None);
                self.trap_check("a2x_coll_charge_ctor()".to_string(), &frees);
                let rec = self
                    .view
                    .record(record.0)
                    .ok_or_else(|| A2xReject::new("a2x.internal", "record out of range"))?;
                let rname = c_record_name(&rec.name);
                // the ctor value always materializes as a named temp (the
                // facts model it as pending when the record is owned)
                let name = format!("e{}", id.0);
                self.out.push(format!("{} {};", rname, name));
                for b in bindings {
                    let fname = rec
                        .fields
                        .get(b.field as usize)
                        .map(|f| format!("f_{}", sanitize(&f.name)))
                        .ok_or_else(|| {
                            A2xReject::new("a2x.internal", "field index out of range")
                        })?;
                    let v = arg_vals
                        .get(b.arg as usize)
                        .cloned()
                        .unwrap_or_else(|| "0".to_string());
                    self.out.push(format!("{}.{} = {};", name, fname, v));
                }
                Ok(name)
            }
            hir::ExprKind::FieldGet { base, path } => {
                let b = self.expr(base)?;
                // a checked-view base (an owned-element ListGet) is a
                // POINTER temp — deref before the first field hop
                let b = if self.is_view_pointer_node(base) {
                    format!("(*{})", b)
                } else {
                    b
                };
                let base_ty = self
                    .view
                    .resolve_use_ty(self.f.body.exprs[base.0 as usize].ty)?;
                let (names, _) = self.resolve_field_names(base_ty, &path)?;
                let mut place = b;
                for name in names {
                    place.push('.');
                    place.push_str(&name);
                }
                Ok(place)
            }
            hir::ExprKind::BorrowView { base } => {
                let b = self.expr(base)?;
                Ok(format!("&{}", b))
            }
            hir::ExprKind::BorrowMut { local } => {
                // PLAN-946: a pointer-passed List param borrows by name.
                if matches!(self.local_ty(local)?, Ty::List(_))
                    && matches!(
                        self.passes.get(&local.0),
                        Some(ParamPass::MutPtr) | Some(ParamPass::ConstPtr)
                    )
                {
                    return Ok(self.local_name_of(local));
                }
                Ok(format!("&{}", self.local_name_of(local)))
            }
            hir::ExprKind::Move { inner } => self.expr(inner),
            // PLAN-964 (L-22/FStr): the interpolation chain's concat and
            // i32 display ride the C collections Str runtime. The runtime
            // channel is OUT-PARAM + trap-code return (fresh owned buffer
            // written into `&e<id>`), so the emission declares the
            // `a2x_stro_result` temp first, then trap-checks the code —
            // the same shape the literal-promotion path uses.
            hir::ExprKind::TextConcat { lhs, rhs } => {
                let l = self.str_value_of(lhs)?;
                let r = self.str_value_of(rhs)?;
                let name = self.fall_out_pre(id, "a2x_stro_result");
                self.wrapper_temps.insert(id.0);
                let frees = self.err_frees_of(id.0, None);
                self.trap_check(format!("a2x_str_concat(&{l}, &{r}, &{name})"), &frees);
                Ok(format!("{name}.value"))
            }
            hir::ExprKind::TextDisplay { operand } => {
                let ty = self.view.resolve_use_ty(self.f.body.exprs[operand.0 as usize].ty)?;
                if ty == Ty::F32 {
                    return Err(A2xReject::unsupported_expr("C f32 text display"));
                }
                let o = self.expr(operand)?;
                let name = self.fall_out_pre(id, "a2x_stro_result");
                self.wrapper_temps.insert(id.0);
                let frees = self.err_frees_of(id.0, None);
                self.trap_check(format!("a2x_str_display_i32({o}, &{name})"), &frees);
                Ok(format!("{name}.value"))
            }
            hir::ExprKind::ListNew { list } => {
                let elem = self.view.list_elem(list.0)?;
                let tag = self.seed_ty(elem)?.elem_tag();
                let name = self.fall_out_pre(id, &format!("a2x_list_{}", tag));
                let frees = self.err_frees_of(id.0, None);
                self.trap_check(
                    format!("a2x_coll_list_{tag}_new(&{name})", tag = tag, name = name),
                    &frees,
                );
                Ok(name)
            }
            hir::ExprKind::ListLen { list } => {
                let (l, ty) = self.list_place(list)?;
                let tag = self.list_tag_of(ty)?;
                Ok(format!("a2x_coll_list_{}_len({})", tag, l))
            }
            hir::ExprKind::ListPush { list, value } => {
                let (l, ty) = self.list_place(list)?;
                let tag = self.list_tag_of(ty)?;
                let v = self.owned_or_plain_child(value)?;
                let frees = self.err_frees_of(id.0, Some(value.0));
                self.trap_check(
                    format!(
                        "a2x_coll_list_{tag}_push({l}, {v})",
                        tag = tag,
                        l = l,
                        v = v
                    ),
                    &frees,
                );
                Ok("void".to_string())
            }
            hir::ExprKind::ListInsert { list, index, value } => {
                let (l, ty) = self.list_place(list)?;
                let tag = self.list_tag_of(ty)?;
                let i = self.expr(index)?;
                let v = self.owned_or_plain_child(value)?;
                let frees = self.err_frees_of(id.0, Some(value.0));
                self.trap_check(
                    format!(
                        "a2x_coll_list_{tag}_insert({l}, {i}, {v})",
                        tag = tag,
                        l = l,
                        i = i,
                        v = v
                    ),
                    &frees,
                );
                Ok("void".to_string())
            }
            hir::ExprKind::ListSet { list, index, value } => {
                let (l, ty) = self.list_place(list)?;
                let tag = self.list_tag_of(ty)?;
                let i = self.expr(index)?;
                let v = self.owned_or_plain_child(value)?;
                let frees = self.err_frees_of(id.0, Some(value.0));
                self.trap_check(
                    format!(
                        "a2x_coll_list_{tag}_set({l}, {i}, {v})",
                        tag = tag,
                        l = l,
                        i = i,
                        v = v
                    ),
                    &frees,
                );
                Ok("void".to_string())
            }
            hir::ExprKind::ListGet { list, index } => {
                let (l, ty) = self.list_place(list)?;
                let tag = self.list_tag_of(ty)?;
                let elem = self.elem_ty_of(ty)?;
                let i = self.expr(index)?;
                let ety = coll_c_value_ty(self.view, elem)?;
                let frees = self.err_frees_of(id.0, None);
                let name = if self.is_copy(elem) {
                    // Copy element: a checked value OUT (a snapshot copy)
                    let n = self.fall_out_pre(id, &ety);
                    self.trap_check(
                        format!(
                            "a2x_coll_list_{tag}_get({l}, {i}, &{n})",
                            tag = tag,
                            l = l,
                            i = i,
                            n = n
                        ),
                        &frees,
                    );
                    n
                } else {
                    // owned element: the CHECKED VIEW (a const pointer; no
                    // materialization, no clone)
                    let n = self.fall_out_pre(id, &format!("const {}*", ety));
                    self.trap_check(
                        format!(
                            "a2x_coll_list_{tag}_view({l}, {i}, &{n})",
                            tag = tag,
                            l = l,
                            i = i,
                            n = n
                        ),
                        &frees,
                    );
                    n
                };
                Ok(name)
            }
            hir::ExprKind::ListRemove { list, index } => {
                let (l, ty) = self.list_place(list)?;
                let tag = self.list_tag_of(ty)?;
                let elem = self.elem_ty_of(ty)?;
                let i = self.expr(index)?;
                let ety = coll_c_value_ty(self.view, elem)?;
                let name = self.fall_out_pre(id, &ety);
                let frees = self.err_frees_of(id.0, None);
                self.trap_check(
                    format!(
                        "a2x_coll_list_{tag}_remove({l}, {i}, &{name})",
                        tag = tag,
                        l = l,
                        i = i,
                        name = name
                    ),
                    &frees,
                );
                Ok(name)
            }
            hir::ExprKind::ListClear { list } => {
                let (l, ty) = self.list_place(list)?;
                let tag = self.list_tag_of(ty)?;
                self.out
                    .push(format!("a2x_coll_list_{}_clear({});", tag, l));
                Ok("void".to_string())
            }
            hir::ExprKind::ListSameRef { .. } => {
                Err(A2xReject::unsupported_expr("list_same_ref is not part of the C backend"))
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
                    Some(p) => Some(self.owned_or_plain_child(p)?),
                    None => None,
                };
                let frees = self.err_frees_of(id.0, None);
                self.trap_check("a2x_coll_charge_ctor()".to_string(), &frees);
                // the variant value always materializes as a named temp;
                // zero the union then set the ACTIVE arm only (no
                // unguarded inactive-field access ever executes)
                let name = format!("e{}", id.0);
                let vname = c_variant_name(&v.name);
                self.out.push(format!("{} {};", vname, name));
                self.out.push(format!(
                    "memset(&{n}.as, 0, sizeof {n}.as); {n}.disc = {d};",
                    n = name,
                    d = disc
                ));
                if let (Some(pv), Some(_)) = (payload_expr.as_ref(), arm.payload.as_ref()) {
                    self.out
                        .push(format!("{}.as.p_{} = {};", name, sanitize(&arm.name), pv));
                }
                Ok(name)
            }
            hir::ExprKind::VariantGuardTest { root, disc } => {
                let r = self.expr(root)?;
                let r = if self.is_view_pointer_node(root) {
                    format!("(*{})", r)
                } else {
                    r
                };
                Ok(format!("({r}.disc == {})", disc))
            }
            hir::ExprKind::VariantProject { root, disc } => {
                let (vname, aname, pty) = self.variant_arm_of(root, disc)?;
                // the root must be addressable (a whole-local read): the
                // take MOVES the payload out and resets the disc — a
                // wrong arm leaves the root untouched (the caller's
                // error frees still own it). A pointer-passed
                // Record/Variant param local (ConstPtr/MutPtr) IS the
                // address already — taking `&name` would pass the
                // pointer's own address (indirection mismatch). The
                // take resets the disc, so a ConstPtr view needs the
                // explicit cast — the projection itself was
                // verifier-approved (borrow discipline is at the HIR
                // level, not the C qualifier).
                let root_ref = match &self.f.body.exprs[root.0 as usize].kind {
                    hir::ExprKind::ReadLocal { local } => match self.passes.get(&local.0) {
                        Some(ParamPass::ConstPtr) => {
                            let name = self.local_name_of(*local);
                            let ty = coll_c_value_ty(self.view, self.local_ty(*local)?)?;
                            format!("({ty}*)(void*){name}")
                        }
                        Some(ParamPass::MutPtr) => self.local_name_of(*local),
                        _ => format!("&{}", self.local_name_of(*local)),
                    },
                    _ => {
                        return Err(A2xReject::unsupported_expr(
                            "variant projection root must be a whole-local read",
                        ))
                    }
                };
                let ety = coll_c_value_ty(self.view, pty)?;
                let name = self.fall_out_pre(id, &ety);
                let frees = self.err_frees_of(id.0, None);
                self.trap_check(
                    format!(
                        "a2x_coll_take_{v}_{a}({root}, &{name})",
                        v = sanitize(&vname),
                        a = sanitize(&aname),
                        root = root_ref,
                        name = name
                    ),
                    &frees,
                );
                Ok(name)
            }
            other => Err(A2xReject::unsupported_expr(format!(
                "expression kind `{:?}` outside the C collections surface",
                other
            ))),
        }
    }

    fn is_copy(&self, ty: Ty) -> bool {
        matches!(
            ty,
            Ty::I32 | Ty::Bool | Ty::I8 | Ty::U8 | Ty::U32 | Ty::I64 | Ty::U64 | Ty::F32 | Ty::F64
        )
    }

    /// Whether this node's lowered value is a checked-view POINTER temp
    /// (an owned-element ListGet) — consumers must deref once.
    fn is_view_pointer_node(&self, id: hir::ExprId) -> bool {
        match &self.f.body.exprs[id.0 as usize].kind {
            hir::ExprKind::ListGet { list, .. } => {
                matches!(
                    &self.f.body.exprs[list.0 as usize].kind,
                    hir::ExprKind::ReadLocal { .. }
                ) && self
                    .list_place(*list)
                    .ok()
                    .and_then(|(_, ty)| self.elem_ty_of(ty).ok())
                    .is_some_and(|e| !self.is_copy(e))
            }
            _ => false,
        }
    }

    fn variant_arm_of(
        &self,
        root: hir::ExprId,
        disc: u32,
    ) -> Result<(String, String, Ty), A2xReject> {
        let ty = self
            .view
            .resolve_use_ty(self.f.body.exprs[root.0 as usize].ty)?;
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
        let pty = arm.payload.ok_or_else(|| {
            A2xReject::unsupported_expr("unit-arm projection is outside the surface")
        })?;
        Ok((v.name.clone(), arm.name.clone(), pty))
    }
}

/// A C compound-literal borrowed view of a source string literal. Every
/// byte is emitted as `\xHH` (charset-independent; no adjacency hazard
/// because every byte is its own two-digit escape); never NUL-terminated
/// — every operation carries the explicit length. The cast matches the
/// struct member's pointer type exactly (a borrowed literal is
/// read-only; nothing ever writes through it).
fn c_str_lit(value: &str) -> String {
    let mut bytes = String::new();
    for b in value.bytes() {
        bytes.push_str(&format!("\\x{:02x}", b));
    }
    format!(
        "(a2x_str){{(uint8_t*)\"{bytes}\", {len}}}",
        bytes = bytes,
        len = value.len()
    )
}

fn is_lit(body: &hir::Body, id: hir::ExprId) -> bool {
    matches!(body.exprs[id.0 as usize].kind, hir::ExprKind::StrLit { .. })
}

fn emit_a2c_pack_c_field(
    out: &mut Vec<String>,
    free_stmts: &mut Vec<String>,
    ft: &ace_foreign_contract::resource::CFieldType,
    dst_lval: &str,
    src_rval: &str,
    tag: &str,
) {
    use ace_foreign_contract::resource::CFieldType;
    match ft {
        CFieldType::I16 => out.push(format!("{dst_lval} = (int16_t)({src_rval});")),
        CFieldType::U16 => out.push(format!("{dst_lval} = (uint16_t)({src_rval});")),
        CFieldType::RawPtr => out.push(format!("{dst_lval} = (void *)(uintptr_t)({src_rval});")),
        CFieldType::CStr => {
            let sv = format!("_a2c_s_{tag}");
            let cv = format!("_a2c_c_{tag}");
            out.push(format!("char *{cv} = NULL;"));
            out.push(format!(
                "{{ a2x_str {sv} = {src_rval}; {cv} = (char *)malloc({sv}.len + 1); if (!{cv}) ace_foreign_fail(-2147483645); if ({sv}.len > 0 && {sv}.data) memcpy({cv}, {sv}.data, {sv}.len); {cv}[{sv}.len] = '\\0'; }}"
            ));
            out.push(format!("{dst_lval} = {cv};"));
            free_stmts.push(format!("if ({cv}) free({cv});"));
        }
        _ => out.push(format!("{dst_lval} = {src_rval};")),
    }
}

fn emit_a2c_unpack_c_field(
    out: &mut Vec<String>,
    ft: &ace_foreign_contract::resource::CFieldType,
    dst_lval: &str,
    src_rval: &str,
) {
    use ace_foreign_contract::resource::CFieldType;
    match ft {
        CFieldType::I16 => out.push(format!("{dst_lval} = (int32_t)({src_rval});")),
        CFieldType::U16 => out.push(format!("{dst_lval} = (uint32_t)({src_rval});")),
        CFieldType::RawPtr => {
            out.push(format!("{dst_lval} = (uint64_t)(uintptr_t)({src_rval});"))
        }
        CFieldType::CStr => out.push(format!(
            "{{ const char *_acp = {src_rval}; if (a2x_str_from_lit((const uint8_t *)(_acp ? _acp : \"\"), _acp ? strlen(_acp) : 0, &({dst_lval})) != A2X_TRAP_NONE) ace_foreign_fail(-2147483645); }}"
        )),
        _ => out.push(format!("{dst_lval} = {src_rval};")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn owned_str_eq_and_ne_evaluate_fallible_operands_once_and_silence_unused_params() {
        let src = r#"
fn helper(unused int, a Str, b Str) bool {
    let same = (a + "x") == (b + "y")
    let diff = (a + "z") != (b + "w")
    return same && diff
}
fn main() int {
    return 0
}
"#;
        let compiled = ace_core::source::compile_aggregates_source(src, "t.at", &[]).unwrap();
        let view = SemanticView::from_checked(&compiled.checked).unwrap();
        let helper = view.functions().iter().find(|f| f.source_name.ends_with("helper")).unwrap();
        let cfn = lower_coll_fn_c(&view, helper).unwrap();
        let body = cfn.body.join("\n");
        assert!(
            body.contains("(void)l0_unused; /* /W4: unused param */"),
            "expected unused param (void) cast in:\n{body}"
        );
        // Every temp `e<N>` declared by `a2x_stro_result e<N>;` must appear at most once.
        let mut seen = std::collections::HashSet::new();
        for line in &cfn.body {
            if let Some(rest) = line.strip_prefix("a2x_stro_result ") {
                if let Some(name) = rest.split(';').next() {
                    assert!(
                        seen.insert(name.to_string()),
                        "duplicate temp declaration `{name}` in:\n{body}"
                    );
                }
            }
        }
    }

    #[test]
    fn i32_bitwise_and_uses_i64_helper_result_channel() {
        let src = r#"
fn mask_byte(x int) int {
    return x & 255
}
fn main() int {
    return mask_byte(300)
}
"#;
        let compiled = ace_core::source::compile_aggregates_source(src, "t.at", &[]).unwrap();
        let view = SemanticView::from_checked(&compiled.checked).unwrap();
        let f = view
            .functions()
            .iter()
            .find(|f| f.source_name.ends_with("mask_byte"))
            .unwrap();
        let cfn = lower_coll_fn_c(&view, f).unwrap();
        let body = cfn.body.join("\n");
        assert!(
            body.contains("a2x_result_i64 ") && body.contains("a2x_and_i32("),
            "expected a2x_result_i64 channel for a2x_and_i32 in:\n{body}"
        );
    }
}
