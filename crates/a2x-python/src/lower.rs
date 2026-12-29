//! PLAN-1042: Checked-HIR -> Python lowering across Scalar, RecordText, and
//! Collections families, with deterministic resource cleanup, explicit i32/C-truncation
//! arithmetic semantics, source-order evaluation, and nesting budget guards.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use ace_a2x_core::{A2xReject, FnFacts, FnKind, ParamFacts, SemanticView, Ty};
use ace_core::hir;
use ace_core::py_ops::{PyLiteral, PyOpKind, PyRole};

use crate::ports::default_stdlib_port_catalog;
use crate::runtime::PY_RUNTIME_VERSION;
use crate::seed::sanitize_ident;

/// Structural nesting limit preventing stack overflow on pathological AST/HIR trees.
pub const MAX_STRUCTURE_DEPTH: usize = 64;

/// Sanitize a source identifier into a safe Python identifier fragment.
pub fn sanitize(s: &str) -> String {
    sanitize_ident(s)
}

/// Canonical Python symbol name for a free function.
pub fn py_fn_name(source_name: &str) -> String {
    format!("a2x_fn_{}", sanitize(source_name))
}

/// Canonical Python symbol name for a method.
pub fn py_method_name(source_name: &str) -> String {
    format!("a2x_m_{}", sanitize(source_name))
}

/// Canonical Python tag for a record type.
pub fn py_record_name(name: &str) -> String {
    format!("rec_{}", sanitize(name))
}

/// Canonical Python tag for a variant type.
pub fn py_variant_name(name: &str) -> String {
    format!("var_{}", sanitize(name))
}

fn py_name_of(f: &FnFacts<'_>) -> String {
    match f.kind {
        FnKind::Free => py_fn_name(f.source_name),
        FnKind::Method { .. } => py_method_name(f.source_name),
    }
}

/// One lowered Python function ready for fragment serialization or whole-program printing.
#[derive(Clone, Debug)]
pub struct PyFn {
    pub source_name: String,
    pub name: String,
    pub decl_kind: &'static str,
    pub params: Vec<String>,
    pub result_ty: Ty,
    pub origin: (u32, u32),
    pub body: Vec<String>,
}

/// PLAN-1169: the Python module-level name of a module-scope global
/// (`module.global.get/set:<sym>` resolves to it).
fn global_py_name(sym: &str) -> String {
    format!("a2x_global_{}", sanitize(sym))
}

/// PLAN-1169: the language lane's module-scope globals — every global as a
/// module-level cell, then the entry wrapper that runs the binder's init
/// chain (dependency order) before the author's entry. `None` when the
/// module declares no global.
pub fn language_globals_fragment(
    view: &SemanticView<'_>,
    entry_fn: &str,
) -> Result<Option<String>, A2xReject> {
    let model = view.globals_model()?;
    if model.is_empty() {
        return Ok(None);
    }
    let mut out = String::from("# origin: 0..0 (def `lang_entry`, kind `module-globals`)\n");
    for g in &model {
        out.push_str(&format!(
            "{} = None
",
            global_py_name(&g.symbol)
        ));
    }
    out.push_str("def a2x_fn_lang_entry():\n");
    for sym in view.global_init_fns() {
        let source = view
            .functions()
            .iter()
            .find(|f| f.name == sym)
            .map(|f| f.source_name)
            .unwrap_or(sym);
        out.push_str(&format!(
            "    {}()
",
            py_fn_name(source)
        ));
    }
    out.push_str(&format!("    return {entry_fn}()\n"));
    Ok(Some(out))
}

/// Render a single function fragment with its deterministic origin header comment.
pub fn print_fragment(f: &PyFn) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "# origin: {}..{} (def `{}`, kind `{}`)\n",
        f.origin.0, f.origin.1, f.name, f.decl_kind
    ));
    out.push_str(&format!("def {}({}):\n", f.name, f.params.join(", ")));
    if f.body.is_empty() {
        out.push_str("    return None\n");
    } else {
        for line in &f.body {
            out.push_str("    ");
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

/// Lower every Scalar-family function in `fns`.
pub fn lower_functions_py<'a>(
    view: &SemanticView<'a>,
    fns: &[&FnFacts<'a>],
) -> Result<Vec<PyFn>, A2xReject> {
    let mut out = Vec::with_capacity(fns.len());
    for f in fns {
        out.push(lower_single_fn(view, f, LowerFamily::Scalar, false)?);
    }
    Ok(out)
}

/// Lower ONE RecordText-family function to [`PyFn`].
pub fn lower_rt_fn_py(view: &SemanticView<'_>, facts: &FnFacts<'_>) -> Result<PyFn, A2xReject> {
    lower_single_fn(view, facts, LowerFamily::RecordText, false)
}

/// Lower ONE Collections-family function to [`PyFn`].
pub fn lower_collections_fn_py(
    view: &SemanticView<'_>,
    facts: &FnFacts<'_>,
) -> Result<PyFn, A2xReject> {
    lower_single_fn(view, facts, LowerFamily::Collections, false)
}

/// PLAN-1169: lower ONE ordinary-language function to [`PyFn`] — the
/// Collections surface WITH the language channel enabled (the A2R lane's
/// `lower_language_program` twin): protected regions intercept the language
/// error slot and `fail` raises the catchable `LangError`.
pub fn lower_language_fn_py(
    view: &SemanticView<'_>,
    facts: &FnFacts<'_>,
) -> Result<PyFn, A2xReject> {
    lower_single_fn(view, facts, LowerFamily::Collections, true)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LowerFamily {
    Scalar,
    RecordText,
    Collections,
}

impl LowerFamily {
    fn decl_kind(self) -> &'static str {
        match self {
            LowerFamily::Scalar => "scalar",
            LowerFamily::RecordText => "record-text",
            LowerFamily::Collections => "collections",
        }
    }
}

/// The locals of one function that hold a Python OBJECT, by the resolver's
/// own rule (PLAN-1026): a binding whose value is a Python object — the
/// result of one of the object lanes, or another such local — carries the
/// py-op domain discipline. The resolver keeps this in a set of its own that
/// the checked body does not carry (an object is an i32-shaped handle in the
/// HIR), so it is read off the body here: a `Let` initializer or an
/// `Assign` value that is an object lane call, or a read of a local already
/// known to be one, makes the local an object. The pass repeats until nothing
/// is added, so the order of the statements does not matter.
///
/// PLAN-1129 review R-11: the operand lookup needs this to tell an Auto
/// value from a Python object under a unary node.
fn py_object_locals(view: &SemanticView<'_>, facts: &FnFacts<'_>) -> BTreeSet<u32> {
    let object_lane = |expr: hir::ExprId, objects: &BTreeSet<u32>| match &facts.body.exprs
        [expr.0 as usize]
        .kind
    {
        hir::ExprKind::Call { callee, .. } => {
            view.foreign_by_def(callee.0 as usize).is_some_and(|d| {
                d.provider == ace_core::py_ops::PY_PROVIDER
                    && PyOpKind::from_decl_name(&d.name).is_some_and(|k| k.yields_object())
            })
        }
        hir::ExprKind::ReadLocal { local } => objects.contains(&local.0),
        _ => false,
    };
    let mut objects = BTreeSet::<u32>::new();
    let mut grew = true;
    while grew {
        grew = false;
        for block in &facts.body.blocks {
            for stmt in &block.stmts {
                let (local, value) = match stmt {
                    hir::Stmt::Let { local, value } => (local.0, *value),
                    hir::Stmt::Assign { place, value } => {
                        match facts.body.places.get(place.0 as usize) {
                            Some(place) if place.kind == hir::PlaceKind::Local => {
                                (place.local.0, *value)
                            }
                            _ => continue,
                        }
                    }
                    _ => continue,
                };
                if object_lane(value, &objects) && objects.insert(local) {
                    grew = true;
                }
            }
        }
    }
    objects
}

/// PLAN-1169: the capture modes of the closure literal(s) that target
/// `def_index`, in the body's Capture-local order (the A2R lane's lookup).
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

/// PLAN-1169: the scalar domain of a shared (var-cell write-through)
/// capture — the cell contract never shares an owned aggregate.
fn is_cell_scalar(ty: Ty) -> bool {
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

/// The Python cell name of a module.global SET accessor, when `def_index`
/// is one.
fn written_global_cell(view: &SemanticView<'_>, def_index: usize) -> Option<String> {
    if let Some(sym) = view.global_take(def_index) {
        // a take marks the cell moved — it writes the cell too
        return Some(global_py_name(sym));
    }
    let (sym, is_set) = view.global_accessor(def_index)?;
    is_set.then(|| global_py_name(sym))
}

fn lower_single_fn(
    view: &SemanticView<'_>,
    facts: &FnFacts<'_>,
    family: LowerFamily,
    lang_channel: bool,
) -> Result<PyFn, A2xReject> {
    // PLAN-1169: the locals a closure in THIS body captures by shared
    // write-through are one-element cells (`name[0]` is the value).
    let mut cell_locals: std::collections::HashSet<u32> = std::collections::HashSet::new();
    for e in &facts.body.exprs {
        if let hir::ExprKind::CreateClosure { captures, .. } = &e.kind {
            for c in captures {
                if matches!(c.mode, hir::CaptureMode::Shared) {
                    cell_locals.insert(c.local.0);
                }
            }
        }
    }
    // PLAN-967 (A2PY ctypes leg): the frozen F0/rich domain bridges —
    // validate_view already shape-checked every declaration; wider
    // shapes keep the named rejection there.

    let mut local_names = HashMap::new();
    let mut params = Vec::new();
    let mut param_locals: Vec<(u32, &hir::LocalDef)> = facts
        .body
        .locals
        .iter()
        .enumerate()
        .filter(|(_, l)| matches!(l.role, hir::LocalRole::Param))
        .map(|(i, l)| (i as u32, l))
        .collect();
    param_locals.sort_by_key(|(_, l)| l.index.unwrap_or(u32::MAX));

    for (p, (idx, l)) in facts.params.iter().zip(param_locals.iter()) {
        validate_family_param_ty(view, p.ty, family, lang_channel)?;
        let pname = format!("p{idx}_{}", sanitize(&l.name));
        params.push(pname.clone());
        local_names.insert(*idx, pname);
    }
    // PLAN-1169: on the language channel a closure body's CAPTURE locals
    // are its leading parameters (the A2R lane's shape); the enclosing
    // literal binds them at creation. The product channels keep their
    // frozen capture-free closure contract.
    if lang_channel {
        let mut capture_locals: Vec<(u32, &hir::LocalDef)> = facts
            .body
            .locals
            .iter()
            .enumerate()
            .filter(|(_, l)| matches!(l.role, hir::LocalRole::Capture))
            .map(|(i, l)| (i as u32, l))
            .collect();
        capture_locals.sort_by_key(|(_, l)| l.index.unwrap_or(u32::MAX));
        let modes = capture_modes_for(view, facts.def_index, capture_locals.len());
        // the captures LEAD the signature (index order), ahead of the call
        let mut capture_params = Vec::with_capacity(capture_locals.len());
        for (i, (idx, l)) in capture_locals.iter().enumerate() {
            let cname = format!("p{idx}_{}", sanitize(&l.name));
            capture_params.push(cname.clone());
            local_names.insert(*idx, cname);
            if matches!(
                modes.as_ref().and_then(|m| m.get(i)).copied(),
                Some(hir::CaptureMode::Shared)
            ) {
                if !is_cell_scalar(view.resolve_use_ty(l.ty).unwrap_or(Ty::Unit)) {
                    return Err(A2xReject::unsupported_op(format!(
                        "shared (var-cell write-through) capture of `{}` is outside the scalar cell domain",
                        l.name
                    )));
                }
                // the body's Capture parameter IS the enclosing cell
                cell_locals.insert(*idx);
            }
        }
        params = capture_params.into_iter().chain(params).collect();
    }
    validate_family_ret_ty(view, facts.result, family, lang_channel)?;

    let mut ctx = PyLowerCtx {
        view,
        facts,
        family,
        lang_channel,
        local_names,
        owned_locals: HashMap::new(),
        py_locals: py_object_locals(view, facts),
        out: Vec::new(),
        indent: 0,
        temp_counter: 0,
        loop_stack: Vec::new(),
        depth: 0,
        moves: MovePath::default(),
        cell_locals,
    };

    // PLAN-1169: a function that WRITES a module-scope global must declare
    // the cell `global` (Python binds an assigned name locally otherwise).
    let written_globals: std::collections::BTreeSet<String> = facts
        .body
        .exprs
        .iter()
        .filter_map(|x| match &x.kind {
            hir::ExprKind::Call { callee, .. } => written_global_cell(view, callee.0 as usize),
            _ => None,
        })
        .collect();
    let written_globals: Vec<String> = written_globals.into_iter().collect();
    if !written_globals.is_empty() {
        ctx.emit_line(&format!("global {}", written_globals.join(", ")));
    }

    for (idx, local) in facts.body.locals.iter().enumerate() {
        let uid = idx as u32;
        if ctx.local_names.contains_key(&uid) {
            continue;
        }
        let lname = format!("l{idx}_{}", sanitize(&local.name));
        ctx.local_names.insert(uid, lname.clone());
        let lty = view.resolve_use_ty(local.ty).unwrap_or(Ty::I32);
        // a generator state-field unwrap temp (`__gen_r*` / `__gen_v*`) is
        // an ALIAS of the iterator record's field here (the state is a
        // dict and the payload is read in place): the record owns it, so
        // this frame's sweep must never free it
        let state_alias = local.name.starts_with("__gen_");
        if is_owned_ty(lty) && !state_alias {
            ctx.owned_locals.insert(uid, lty);
        }
        ctx.emit_line(&format!("{lname} = None"));
    }
    for (p, (idx, _)) in facts.params.iter().zip(param_locals.iter()) {
        if p.mode == hir::ParamMode::MoveOwn && is_owned_ty(p.ty) {
            ctx.owned_locals.insert(*idx, p.ty);
        }
    }

    // PLAN-1169: the sweep list is settled AFTER the body — a `let` that
    // only aliases a live local/parameter (a pattern scrutinee, a spec
    // receiver) gives up the ownership its type suggested up front.
    let wrap_cleanup = !ctx.owned_locals.is_empty();
    if wrap_cleanup {
        ctx.emit_line(if ctx.lang_channel {
            "a2x_ret_owned_skip = frozenset()"
        } else {
            "a2x_ret_owned_skip = None"
        });
        ctx.emit_line("try:");
        ctx.indent += 1;
    }

    ctx.lower_block(facts.body.entry)?;

    if matches!(facts.result, Ty::Unit) {
        ctx.emit_line("return None");
    } else {
        ctx.emit_line("raise A2xTrap('Invariant', 'missing explicit return in function body')");
    }

    if wrap_cleanup {
        ctx.indent -= 1;
        ctx.emit_line("finally:");
        ctx.indent += 1;
        let owned_cleanup_list = ctx.collect_owned_cleanup_order();
        if lang_channel && !written_globals.is_empty() && !owned_cleanup_list.is_empty() {
            // a value this frame moved INTO a module global is owned by the
            // cell now — the sweep must not free what a local still aliases
            ctx.emit_line(&format!(
                "a2x_ret_owned_skip = a2x_ret_owned_skip | a2x_ret_keep({})",
                written_globals.join(", ")
            ));
        }
        if owned_cleanup_list.is_empty() {
            // every candidate turned out to be a view binding
            ctx.emit_line("pass");
        }
        for (lname, lty) in owned_cleanup_list {
            let free_stmt = ctx.free_expr(&lname, lty);
            ctx.emit_line(&format!("{}", ctx.sweep_condition(&lname)));
            ctx.indent += 1;
            ctx.emit_line(&free_stmt);
            ctx.indent -= 1;
        }
        ctx.indent -= 1;
    }

    Ok(PyFn {
        source_name: facts.source_name.to_string(),
        name: py_name_of(facts),
        decl_kind: family.decl_kind(),
        params,
        result_ty: facts.result,
        origin: facts.origin,
        body: ctx.out,
    })
}

fn is_owned_ty(ty: Ty) -> bool {
    matches!(
        ty,
        Ty::StrOwned | Ty::Record(_) | Ty::Variant(_) | Ty::List(_) | Ty::Array(_)
    )
}

fn validate_family_param_ty(
    view: &SemanticView<'_>,
    ty: Ty,
    family: LowerFamily,
    lang_channel: bool,
) -> Result<(), A2xReject> {
    // PLAN-1169: the language channel admits the dynamic family
    if lang_channel && matches!(ty, Ty::Dyn | Ty::Object(_) | Ty::Nil | Ty::Closure(_)) {
        return Ok(());
    }
    match (family, ty) {
        (
            LowerFamily::Scalar,
            Ty::I32 | Ty::Bool | Ty::I8 | Ty::U8 | Ty::U32 | Ty::I64 | Ty::U64 | Ty::F32 | Ty::F64,
        ) => Ok(()),
        (
            LowerFamily::RecordText,
            Ty::I32 | Ty::Bool | Ty::Char | Ty::Str | Ty::StrOwned | Ty::Record(_),
        ) => Ok(()),
        (
            LowerFamily::Collections,
            Ty::I32
            | Ty::Bool
            // PLAN-972 (T-03): the assembled stdlib surface — char, typed
            // scalars, closure values (Python functions are first-class).
            | Ty::Char
            | Ty::I8
            | Ty::U8
            | Ty::U32
            | Ty::I64
            | Ty::U64
            | Ty::F32
            | Ty::F64
            | Ty::Closure(_)
            | Ty::Str
            | Ty::StrOwned
            | Ty::Record(_)
            | Ty::Variant(_)
            | Ty::List(_)
            | Ty::Array(_),
        ) => Ok(()),
        _ => Err(A2xReject::unsupported_type(format!(
            "parameter type `{ty:?}` is outside Python {family:?} domain (view records: {})",
            view.records().len()
        ))),
    }
}

fn validate_family_ret_ty(
    _view: &SemanticView<'_>,
    ty: Ty,
    family: LowerFamily,
    lang_channel: bool,
) -> Result<(), A2xReject> {
    // PLAN-1169: the language channel admits the dynamic family
    if lang_channel && matches!(ty, Ty::Dyn | Ty::Object(_) | Ty::Nil | Ty::Closure(_)) {
        return Ok(());
    }
    match (family, ty) {
        (_, Ty::Unit) => Ok(()),
        (
            LowerFamily::Scalar,
            Ty::I32 | Ty::Bool | Ty::I8 | Ty::U8 | Ty::U32 | Ty::I64 | Ty::U64 | Ty::F32 | Ty::F64,
        ) => Ok(()),
        (
            LowerFamily::RecordText,
            Ty::I32 | Ty::Bool | Ty::Char | Ty::Str | Ty::StrOwned | Ty::Record(_),
        ) => Ok(()),
        (
            LowerFamily::Collections,
            Ty::I32
            | Ty::Bool
            // PLAN-972 (T-03/T-09): typed scalar + list returns; floats
            // join with the double family.
            | Ty::Char
            | Ty::I8
            | Ty::U8
            | Ty::U32
            | Ty::I64
            | Ty::U64
            | Ty::F32
            | Ty::F64
            | Ty::Str
            | Ty::StrOwned
            | Ty::Record(_)
            | Ty::Variant(_)
            | Ty::List(_)
            | Ty::Array(_),
        ) => Ok(()),
        _ => Err(A2xReject::unsupported_type(format!(
            "return type `{ty:?}` is outside Python {family:?} domain"
        ))),
    }
}

fn py_bytes_literal(bytes: &[u8]) -> String {
    let mut out = String::from("b\"");
    for &b in bytes {
        match b {
            b'\\' => out.push_str("\\\\"),
            b'"' => out.push_str("\\\""),
            b'\n' => out.push_str("\\n"),
            b'\r' => out.push_str("\\r"),
            b'\t' => out.push_str("\\t"),
            0x20..=0x7e => out.push(b as char),
            other => out.push_str(&format!("\\x{other:02x}")),
        }
    }
    out.push('"');
    out
}

/// A Python `str` literal for a helper argument (module/member/kwarg name).
fn py_text_arg(s: &str) -> String {
    let mut out = String::from("\"");
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) > 0xffff => out.push_str(&format!("\\U{:08x}", c as u32)),
            c if (c as u32) < 0x20 || (c as u32) > 0x7e => {
                out.push_str(&format!("\\u{:04x}", c as u32))
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// PLAN-1107 T-03: one compile-time literal operand of a Python operation,
/// in Python's value representation at the foreign boundary.
fn py_literal_text(lit: &PyLiteral) -> String {
    match lit {
        PyLiteral::None => "None".to_string(),
        PyLiteral::Int(v) => format!("{v}"),
        PyLiteral::Bool(b) => if *b { "True" } else { "False" }.to_string(),
        PyLiteral::Text(t) => py_text_arg(t),
        PyLiteral::Float(f) => {
            if f.is_finite() {
                format!("{f:?}")
            } else if f.is_nan() {
                "float(\"nan\")".to_string()
            } else if *f > 0.0 {
                "float(\"inf\")".to_string()
            } else {
                "float(\"-inf\")".to_string()
            }
        }
    }
}

/// PLAN-1107 T-03: the console print lane helper for one
/// `auto.console.<print|eprint>.<ty>.v1` symbol.
fn console_print_helper(symbol: &str) -> Option<&'static str> {
    let (stream, ty) = if let Some(rest) = symbol.strip_prefix("auto.console.print.") {
        ("print", rest)
    } else if let Some(rest) = symbol.strip_prefix("auto.console.eprint.") {
        ("eprint", rest)
    } else {
        return None;
    };
    let name = match (stream, ty) {
        ("print", "i32.v1") => "a2x_console_print_i32",
        ("print", "bool.v1") => "a2x_console_print_bool",
        ("print", "f64.v1") => "a2x_console_print_f64",
        ("print", "f32.v1") => "a2x_console_print_f32",
        ("print", "str.v1") => "a2x_console_print_str",
        ("print", "char.v1") => "a2x_console_print_char",
        ("eprint", "i32.v1") => "a2x_console_eprint_i32",
        ("eprint", "bool.v1") => "a2x_console_eprint_bool",
        ("eprint", "f64.v1") => "a2x_console_eprint_f64",
        ("eprint", "f32.v1") => "a2x_console_eprint_f32",
        ("eprint", "str.v1") => "a2x_console_eprint_str",
        ("eprint", "char.v1") => "a2x_console_eprint_char",
        _ => return None,
    };
    Some(name)
}

/// A root is dead at a join if ANY reaching arm moved it. Only a write
/// on EVERY reaching arm shields a loop read from the previous iteration.
#[derive(Clone, Default)]
struct MovePath {
    moved: BTreeSet<u32>,
    written: BTreeSet<u32>,
    terminated: bool,
}

impl MovePath {
    fn unreachable() -> Self {
        Self {
            terminated: true,
            ..Self::default()
        }
    }

    fn finish(&mut self) -> Self {
        std::mem::replace(self, Self::unreachable())
    }

    fn join(&mut self, other: Self) {
        if self.terminated {
            *self = other;
        } else if !other.terminated {
            self.moved.extend(other.moved);
            self.written.retain(|id| other.written.contains(id));
        }
    }
}

struct MoveLoop {
    id: u32,
    outer_writes: BTreeSet<u32>,
    reads_before_write: BTreeMap<u32, (u32, u32)>,
    back: MovePath,
    exits: MovePath,
    protected: bool,
}

struct PyLowerCtx<'v, 'a> {
    view: &'v SemanticView<'a>,
    facts: &'v FnFacts<'a>,
    family: LowerFamily,
    /// PLAN-1169: the LANGUAGE channel flag — the cross-frame error slot
    /// (`a2x_lang_fail` / the protected-region intercept) exists only on the
    /// language lane; the product channels keep their frozen shapes.
    lang_channel: bool,
    local_names: HashMap<u32, String>,
    owned_locals: HashMap<u32, Ty>,
    /// The locals that hold a Python OBJECT (see [`py_object_locals`]).
    py_locals: BTreeSet<u32>,
    out: Vec<String>,
    indent: usize,
    temp_counter: usize,
    loop_stack: Vec<MoveLoop>,
    depth: usize,
    moves: MovePath,
    /// PLAN-1169: locals a closure captures by shared write-through — each
    /// is a one-element cell, `name[0]` is the value.
    cell_locals: std::collections::HashSet<u32>,
}

impl<'v, 'a> PyLowerCtx<'v, 'a> {
    fn emit_line(&mut self, line: &str) {
        if self.indent == 0 {
            self.out.push(line.to_string());
        } else {
            self.out
                .push(format!("{}{}", "    ".repeat(self.indent), line));
        }
    }

    fn fresh_temp(&mut self) -> String {
        let t = format!("t{}", self.temp_counter);
        self.temp_counter += 1;
        t
    }

    fn revive(&mut self, id: u32) {
        self.moves.moved.remove(&id);
        if !self.loop_stack.is_empty() {
            self.moves.written.insert(id);
        }
    }

    fn note_read(&mut self, id: u32, span: (u32, u32)) {
        if self.moves.terminated || self.moves.written.contains(&id) {
            return;
        }
        for frame in self.loop_stack.iter_mut().rev() {
            frame.reads_before_write.entry(id).or_insert(span);
            if frame.outer_writes.contains(&id) {
                break;
            }
        }
    }

    fn finish_loop(&mut self) -> Result<(), A2xReject> {
        let mut frame = self
            .loop_stack
            .pop()
            .ok_or_else(|| A2xReject::new("a2x.internal", "missing loop ownership state"))?;
        frame.back.join(self.moves.finish());
        // For each root a path can only preserve the entry bit, set it
        // (move) or clear it (whole write). One back-edge union therefore
        // closes the loop without lowering or emitting the body twice.
        if !frame.back.terminated {
            for id in frame.back.moved {
                if let Some(&(start, end)) = frame.reads_before_write.get(&id) {
                    return Err(A2xReject::unsupported_expr(format!(
                        "use-after-move: the root `{}` moved on a loop back edge (read at {start}..{end})",
                        self.local_name(id)?
                    )));
                }
                if !frame.exits.written.contains(&id) {
                    frame.exits.moved.insert(id);
                }
            }
        }
        frame.exits.written.extend(frame.outer_writes);
        self.moves = frame.exits;
        Ok(())
    }

    /// A READ of a local on the language channel: a moved-from root is
    /// dead here (mir.use-after-move's lane form), and a shared-capture
    /// cell is read through its slot.
    fn read_local(&mut self, id: u32, span: (u32, u32)) -> Result<String, A2xReject> {
        self.note_read(id, span);
        if !self.moves.terminated && self.moves.moved.contains(&id) {
            return Err(A2xReject::unsupported_expr(format!(
                "use-after-move: the root `{}` moved at its `.move` site and is dead here (read at {}..{})",
                self.local_name(id)?,
                span.0,
                span.1
            )));
        }
        // a VIEW of a root that moved after the view was taken is dead with
        // it (AV: mir.mut-conflict — a view and a move of one root cannot
        // both stand; the A2R lane names the later read here)
        if let Some(root) = self.let_view_root(hir::LocalId(id)) {
            self.note_read(root.0, span);
            if !self.moves.terminated && self.moves.moved.contains(&root.0) {
                return Err(A2xReject::unsupported_expr(format!(
                    "use-after-move: the view `{}` of root `{}` is dead here (the root moved at its `.move` site; mut-conflict read at {}..{})",
                    self.local_name(id)?,
                    self.local_name(root.0)?,
                    span.0,
                    span.1
                )));
            }
        }
        let name = self.local_name(id)?.to_string();
        if self.cell_locals.contains(&id) {
            return Ok(format!("{name}[0]"));
        }
        Ok(name)
    }

    /// The root local of a `str`-view binding, when the binding views a
    /// local (the A2R lane's `let_view_root`).
    fn let_view_root(&self, local: hir::LocalId) -> Option<hir::LocalId> {
        for block in &self.facts.body.blocks {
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
                let operand = match &self.facts.body.exprs[value.0 as usize].kind {
                    hir::ExprKind::TextToBorrowed { operand }
                    | hir::ExprKind::TextSlice { operand, .. }
                    | hir::ExprKind::BorrowView { base: operand } => Some(*operand),
                    _ => None,
                }?;
                if let hir::ExprKind::ReadLocal { local: root } =
                    &self.facts.body.exprs[operand.0 as usize].kind
                {
                    return Some(*root);
                }
                return None;
            }
        }
        None
    }

    /// Whether the local is read at or after `from` in source order.
    fn local_read_again(&self, id: u32, from: u32) -> bool {
        self.facts.body.exprs.iter().any(|x| {
            x.span.start as u32 >= from
                && matches!(
                    &x.kind,
                    hir::ExprKind::ReadLocal { local } if local.0 == id
                )
        })
    }

    /// The guard of one sweep free: the value must be present and must not
    /// be exempt as (part of) the returned value.
    fn sweep_condition(&self, value: &str) -> String {
        if self.lang_channel {
            format!("if {value} is not None and id({value}) not in a2x_ret_owned_skip:")
        } else {
            format!("if {value} is not None and {value} is not a2x_ret_owned_skip:")
        }
    }

    /// The expression that yields an OWNED copy of a module-global cell
    /// read: text and lists clone, anything else passes as read.
    fn owned_global_read(&self, cell: &str, global_ty: Option<Ty>) -> Result<String, A2xReject> {
        Ok(match global_ty {
            Some(Ty::StrOwned) => format!("a2x_str_clone({cell})"),
            Some(Ty::List(list_id) | Ty::Array(list_id)) => {
                let tag = self.list_elem_tag(self.view.list_elem(list_id)?);
                format!("a2x_py_list_clone_{tag}({cell})")
            }
            _ => cell.to_string(),
        })
    }

    fn local_name(&self, id: u32) -> Result<&str, A2xReject> {
        self.local_names
            .get(&id)
            .map(String::as_str)
            .ok_or_else(|| A2xReject::new("a2x.internal", "unknown local index"))
    }

    fn enter_depth(&mut self) -> Result<(), A2xReject> {
        self.depth += 1;
        if self.depth > MAX_STRUCTURE_DEPTH {
            return Err(A2xReject::new(
                "a2py.depth-budget",
                format!("expression/statement nesting exceeded {MAX_STRUCTURE_DEPTH}"),
            ));
        }
        Ok(())
    }

    fn exit_depth(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }

    fn collect_owned_cleanup_order(&self) -> Vec<(String, Ty)> {
        let mut ids: Vec<u32> = self.owned_locals.keys().copied().collect();
        ids.sort_unstable();
        ids.reverse();
        ids.into_iter()
            .filter_map(|id| {
                let name = self.local_names.get(&id)?.clone();
                let ty = *self.owned_locals.get(&id)?;
                Some((name, ty))
            })
            .collect()
    }

    fn free_expr(&self, expr: &str, ty: Ty) -> String {
        match ty {
            Ty::StrOwned => format!("a2x_str_free({expr})"),
            Ty::Record(r) => {
                let rname = self
                    .view
                    .record(r)
                    .map(|rec| sanitize(&rec.name))
                    .unwrap_or_else(|| format!("r{r}"));
                format!("a2x_py_rec_free_{rname}({expr})")
            }
            Ty::Variant(v) => {
                let vname = self
                    .view
                    .variant(v)
                    .map(|var| sanitize(&var.name))
                    .unwrap_or_else(|| format!("v{v}"));
                format!("a2x_py_var_free_{vname}({expr})")
            }
            Ty::List(elem_id) | Ty::Array(elem_id) => {
                let tag = self
                    .view
                    .list_elem(elem_id)
                    .ok()
                    .map(|et| self.list_elem_tag(et))
                    .unwrap_or_else(|| "i32".to_string());
                format!("a2x_py_list_free_{tag}({expr})")
            }
            _ => format!("None  # non-owned {expr}"),
        }
    }

    fn list_elem_tag(&self, elem_ty: Ty) -> String {
        match elem_ty {
            Ty::I32 => "i32".into(),
            Ty::Bool => "bool".into(),
            Ty::StrOwned => "str".into(),
            Ty::Record(r) => {
                let rname = self
                    .view
                    .record(r)
                    .map(|rec| sanitize(&rec.name))
                    .unwrap_or_else(|| format!("r{r}"));
                format!("rec_{rname}")
            }
            Ty::Variant(v) => {
                let vname = self
                    .view
                    .variant(v)
                    .map(|var| sanitize(&var.name))
                    .unwrap_or_else(|| format!("v{v}"));
                format!("var_{vname}")
            }
            Ty::List(sub) | Ty::Array(sub) => {
                let tag = self
                    .view
                    .list_elem(sub)
                    .ok()
                    .map(|et| self.list_elem_tag(et))
                    .unwrap_or_else(|| "i32".into());
                format!("list_{tag}")
            }
            Ty::Dyn | Ty::Object(_) | Ty::Nil => "dyn".into(),
            // PLAN-1169: mirrors `SeedCollTy::elem_tag` for the pass-through
            // slots so a list helper never borrows another type's name.
            Ty::Char => "char".into(),
            Ty::Str => "str".into(),
            Ty::Closure(_) => "fn".into(),
            Ty::I8 => "i8".into(),
            Ty::U8 => "u8".into(),
            Ty::U32 => "u32".into(),
            Ty::I64 => "i64".into(),
            Ty::U64 => "u64".into(),
            Ty::F32 => "f32".into(),
            Ty::F64 => "f64".into(),
            _ => "i32".into(),
        }
    }

    fn expr_ty(&self, id: hir::ExprId) -> Result<Ty, A2xReject> {
        let e = self
            .facts
            .body
            .exprs
            .get(id.0 as usize)
            .ok_or_else(|| A2xReject::new("a2x.internal", "expr index out of range"))?;
        self.view
            .resolve_use_ty(e.ty)
            .map_err(|_| A2xReject::unsupported_type("unresolvable expr type"))
    }

    fn promote_if_owned_lit(
        &mut self,
        id: hir::ExprId,
        target_ty: Ty,
    ) -> Result<String, A2xReject> {
        let e = self
            .facts
            .body
            .exprs
            .get(id.0 as usize)
            .ok_or_else(|| A2xReject::new("a2x.internal", "expr index out of range"))?
            .clone();
        if matches!(target_ty, Ty::StrOwned) {
            if let hir::ExprKind::StrLit { value } = &e.kind {
                let t = self.fresh_temp();
                let lit = py_bytes_literal(value.as_bytes());
                self.emit_line(&format!("{t} = a2x_str_from_lit({lit})"));
                return Ok(t);
            }
        }
        self.lower_expr(id)
    }

    fn lower_block(&mut self, block_id: hir::BlockId) -> Result<(), A2xReject> {
        self.enter_depth()?;
        let stmts = self
            .facts
            .body
            .blocks
            .get(block_id.0 as usize)
            .ok_or_else(|| A2xReject::new("a2x.internal", "block index out of range"))?
            .stmts
            .clone();
        for s in &stmts {
            self.lower_stmt(s)?;
        }
        self.exit_depth();
        Ok(())
    }

    fn lower_stmt(&mut self, stmt: &hir::Stmt) -> Result<(), A2xReject> {
        self.enter_depth()?;
        let res = self.lower_stmt_inner(stmt);
        self.exit_depth();
        res
    }

    /// PLAN-1107 T-03: lower ONE shared-checked Python operation to native
    /// Python. The operation identity and its operand slots come from the
    /// shared `py_ops` plan (the same facts every target receives); the AV
    /// `p967.frame/1` encodings in the body are never decoded and never
    /// emitted. `Ok(None)` means "not a Python operation".
    fn try_lower_py_op(&mut self, id: hir::ExprId) -> Result<Option<String>, A2xReject> {
        let Some(plan) = self.view.py_ops() else {
            return Ok(None);
        };
        let e = self
            .facts
            .body
            .exprs
            .get(id.0 as usize)
            .ok_or_else(|| A2xReject::new("a2x.internal", "expr index out of range"))?;
        let start = e.span.start as u32;
        let exact = (e.span.start as u32, e.span.end as u32);
        let find = |kind: PyOpKind| {
            plan.find_exact(kind, exact)
                .or_else(|| plan.find(kind, start))
        };
        let op = |fact: &ace_core::py_ops::PyOpFact, helper: &str, args: &str| {
            let (start, end) = fact.span;
            format!("a2x_py_op({start}, {end}, {helper}, {args})")
        };
        // `.to(float)`: the F32 lane is `Cast(bits-pair intrinsic)`; the F64
        // lane's OUTER node is the bits-pair intrinsic itself. Both are ONE
        // native extraction.
        if let Some(fact) = find(PyOpKind::ToFloat) {
            let outer = match &e.kind {
                hir::ExprKind::Cast {
                    to: hir::BuiltinType::F32 | hir::BuiltinType::F64,
                    ..
                } => Some(true),
                hir::ExprKind::Call { callee, .. } => {
                    Some(self.view.py_symbol(callee.0 as usize) == Some("__py_f64_bits"))
                }
                _ => None,
            };
            if outer == Some(true) {
                let recv = self.py_operand(fact, PyRole::Receiver)?;
                let t = self.fresh_temp();
                let call = op(fact, "a2x_py_to_f64", &recv);
                let call = match &e.kind {
                    hir::ExprKind::Cast {
                        to: hir::BuiltinType::F32,
                        ..
                    } => format!("a2x_cast_f32({call})"),
                    _ => call,
                };
                self.emit_line(&format!("{t} = {call}"));
                return Ok(Some(t));
            }
        }
        // `.to(str)`: the AV staged-text intrinsic is the outer node.
        if let Some(fact) = find(PyOpKind::ToText) {
            if let hir::ExprKind::Call { callee, .. } = &e.kind {
                if self.view.py_symbol(callee.0 as usize) == Some("__py_staged_text") {
                    let recv = self.py_operand(fact, PyRole::Receiver)?;
                    let t = self.fresh_temp();
                    let call = op(fact, "a2x_py_to_str", &recv);
                    self.emit_line(&format!("{t} = a2x_str_from_lit({call})"));
                    return Ok(Some(t));
                }
            }
        }
        let hir::ExprKind::Call { callee, .. } = &e.kind else {
            return Ok(None);
        };
        let Some(decl) = self.view.foreign_by_def(callee.0 as usize) else {
            return Ok(None);
        };
        if decl.provider != ace_core::py_ops::PY_PROVIDER {
            return Ok(None);
        }
        let kind = PyOpKind::from_decl_name(&decl.name).ok_or_else(|| {
            A2xReject::new(
                "a2py.py-op",
                format!(
                    "`{}` is a provider lane, not a source operation (its extraction is lowered through the outer fact)",
                    decl.name
                ),
            )
        })?;
        // The frontend's own `with` desugar synthesizes its context-manager
        // operations (`__enter__`, `__exit__`, the suppression `py_to_bool`)
        // at ONE span — the statement's — so neither the span-keyed fact
        // lookup nor a span-keyed operand lookup can tell them apart (and
        // the suppression test has no fact at all). Those sites are lowered
        // structurally off the checked body.
        if let Some(call) = self.py_with_desugar(id, kind, exact)? {
            let t = self.fresh_temp();
            self.emit_line(&format!("{t} = {call}"));
            return Ok(Some(t));
        }
        let Some(fact) = find(kind) else {
            // name the facts the plan DID record around the call: a missing
            // fact is a planner gap, and the neighbours say which
            let nearby: Vec<String> = plan
                .of_kind(kind)
                .filter(|f| f.span.0.abs_diff(start) <= 64)
                .map(|f| format!("{:?}", f.span))
                .collect();
            return Err(A2xReject::new(
                "a2py.py-op",
                format!(
                    "no shared py-op fact for `{}` at span {start} (nearby {kind:?} facts: {nearby:?})",
                    decl.name
                ),
            ));
        };
        let t = self.fresh_temp();
        let call = match kind {
            PyOpKind::Import => op(
                fact,
                "a2x_py_import",
                &format!(
                    "{}, {}",
                    py_text_arg(&fact.module),
                    py_text_arg(&fact.member)
                ),
            ),
            PyOpKind::Call => {
                let recv = self.py_operand(fact, PyRole::Receiver)?;
                let mut args = Vec::new();
                let mut slot = 0u32;
                while let Some(op) = fact
                    .operands
                    .iter()
                    .find(|o| matches!(&o.role, PyRole::Positional(i) if *i == slot))
                {
                    args.push(self.py_operand_slot(op)?);
                    slot += 1;
                }
                let mut kwargs = Vec::new();
                for op in &fact.operands {
                    if let PyRole::Kwarg(name) = &op.role {
                        kwargs.push(format!(
                            "{}: {}",
                            py_text_arg(name),
                            self.py_operand_slot(op)?
                        ));
                    }
                }
                let member = if fact.member.is_empty() {
                    "None".to_string()
                } else {
                    py_text_arg(&fact.member)
                };
                op(
                    fact,
                    "a2x_py_call",
                    &format!(
                        "{recv}, {member}, [{}], {{{}}}",
                        args.join(", "),
                        kwargs.join(", ")
                    ),
                )
            }
            PyOpKind::GetAttr => op(
                fact,
                "a2x_py_getattr",
                &format!(
                    "{}, {}",
                    self.py_operand(fact, PyRole::Receiver)?,
                    py_text_arg(&fact.member)
                ),
            ),
            PyOpKind::GetItem => {
                let recv = self.py_operand(fact, PyRole::Receiver)?;
                let key = if fact.operands.iter().any(|o| o.role == PyRole::SliceSlot(0)) {
                    let start = self.py_operand(fact, PyRole::SliceSlot(0))?;
                    let stop = self.py_operand(fact, PyRole::SliceSlot(1))?;
                    let step = self.py_operand(fact, PyRole::SliceSlot(2))?;
                    format!("slice({start}, {stop}, {step})")
                } else {
                    self.py_operand(fact, PyRole::Positional(0))?
                };
                op(fact, "a2x_py_getitem", &format!("{recv}, {key}"))
            }
            PyOpKind::BinOp => op(
                fact,
                "a2x_py_binop",
                &format!(
                    "{}, {}, {}",
                    py_text_arg(&fact.member),
                    self.py_operand(fact, PyRole::Receiver)?,
                    self.py_operand(fact, PyRole::Positional(0))?
                ),
            ),
            PyOpKind::ToFloat => op(
                fact,
                "a2x_py_to_f64",
                &self.py_operand(fact, PyRole::Receiver)?,
            ),
            PyOpKind::ToInt => {
                let call = op(
                    fact,
                    "a2x_py_to_i32",
                    &self.py_operand(fact, PyRole::Receiver)?,
                );
                format!("a2x_check_i32({call})")
            }
            PyOpKind::ToBool => op(
                fact,
                "a2x_py_to_bool",
                &self.py_operand(fact, PyRole::Receiver)?,
            ),
            PyOpKind::ToText => op(
                fact,
                "a2x_py_to_str",
                &self.py_operand(fact, PyRole::Receiver)?,
            ),
        };
        self.emit_line(&format!("{t} = {call}"));
        Ok(Some(t))
    }

    /// PLAN-1169: lower one synthesized context-manager operation of the
    /// `with` desugar, or `None` when `e` is not one. The desugar's
    /// operations all carry the statement's span: `__enter__`, the normal
    /// `__exit__` (three nil arguments) and the error `__exit__` (the saved
    /// error text, passed as a clone), plus the `py_to_bool` suppression
    /// test on the error exit. Their identity is read off the checked body:
    /// the member name is the frame's `t <len>` text piece, the error exit
    /// is the exit call that carries the text clone, and the context
    /// manager is the Python-object local read at that span.
    fn py_with_desugar(
        &mut self,
        id: hir::ExprId,
        kind: PyOpKind,
        span: (u32, u32),
    ) -> Result<Option<String>, A2xReject> {
        if !matches!(kind, PyOpKind::Call | PyOpKind::ToBool) {
            return Ok(None);
        }
        // the Python call sites sharing this span
        let mut sites: Vec<hir::ExprId> = Vec::new();
        for (i, x) in self.facts.body.exprs.iter().enumerate() {
            if (x.span.start as u32, x.span.end as u32) != span {
                continue;
            }
            if let hir::ExprKind::Call { callee, .. } = &x.kind {
                let is_call = self
                    .view
                    .foreign_by_def(callee.0 as usize)
                    .is_some_and(|d| d.name == "py_call");
                if is_call {
                    sites.push(hir::ExprId(i as u32));
                }
            }
        }
        // fewer than two calls: an ordinary source operation (its facts are
        // unambiguous); the suppression test alone is not a desugar either
        if sites.len() < 2 {
            return Ok(None);
        }
        let mut shape: Vec<(String, bool)> = Vec::new();
        for id in &sites {
            let mut lits: Vec<String> = Vec::new();
            let mut clone = false;
            self.py_frame_pieces(*id, &mut lits, &mut clone);
            // the frame's member piece: `t <len>\n<member>\n` (inside one
            // frame text piece, after the receiver header)
            let member = lits
                .iter()
                .filter_map(|l| {
                    let rest = l
                        .strip_prefix('t')
                        .or_else(|| l.split_once("\nt ").map(|(_, r)| r))?;
                    rest.split_once('\n')
                        .map(|(_, m)| m.split('\n').next().unwrap_or("").to_string())
                })
                .find(|m| !m.is_empty())
                .unwrap_or_default();
            shape.push((member.clone(), clone));
        }
        let (site_start, site_end) = (span.0, span.1);
        if kind == PyOpKind::ToBool {
            // the suppression test reads the ERROR exit (the exit call that
            // carries the text clone) — the one the frontend emitted it
            // after: the nearest error-exit site preceding the test
            let Some(idx) = sites
                .iter()
                .zip(&shape)
                .filter(|(s, (m, clone))| **s < id && m == "__exit__" && *clone)
                .map(|(s, _)| *s)
                .last()
                .and_then(|last| sites.iter().position(|s| *s == last))
            else {
                return Ok(None);
            };
            let recv = self.lower_expr(sites[idx])?;
            return Ok(Some(format!(
                "a2x_py_op({site_start}, {site_end}, a2x_py_to_bool, {recv})"
            )));
        }
        let Some(idx) = sites.iter().position(|s| *s == id) else {
            return Ok(None);
        };
        let (member, is_err_exit) = &shape[idx];
        if member != "__enter__" && member != "__exit__" {
            return Ok(None);
        }
        // the context manager: the Python-object local read at this span
        let recv_id = self.py_with_cm_local(span, sites[0]);
        let Some(recv_id) = recv_id else {
            return Ok(None);
        };
        let recv = self.lower_expr(recv_id)?;
        let args = if member == "__enter__" {
            "[]".to_string()
        } else if *is_err_exit {
            // the saved error text: the exit call's text clone
            let clone_id = self.py_with_text_clone(sites[idx]);
            let Some(clone_id) = clone_id else {
                return Ok(None);
            };
            let text = self.lower_expr(clone_id)?;
            match self.expr_ty(clone_id) {
                Ok(Ty::Str | Ty::StrOwned) => format!("[a2x_py_text({text})]"),
                _ => format!("[{text}]"),
            }
        } else {
            "[None, None, None]".to_string()
        };
        Ok(Some(format!(
            "a2x_py_op({site_start}, {site_end}, a2x_py_call, {recv}, {member:?}, {args}, {{}})"
        )))
    }

    /// Collect the frame text pieces under a synthesized call (and note a
    /// text clone: the error exit's argument).
    fn py_frame_pieces(&self, id: hir::ExprId, lits: &mut Vec<String>, clone: &mut bool) {
        let Some(x) = self.facts.body.exprs.get(id.0 as usize) else {
            return;
        };
        match &x.kind {
            hir::ExprKind::StrLit { value } => lits.push(value.clone()),
            hir::ExprKind::TextClone { operand } => {
                *clone = true;
                self.py_frame_pieces(*operand, lits, clone);
            }
            hir::ExprKind::TextToBorrowed { operand } | hir::ExprKind::Move { inner: operand } => {
                self.py_frame_pieces(*operand, lits, clone)
            }
            hir::ExprKind::TextConcat { lhs, rhs } => {
                self.py_frame_pieces(*lhs, lits, clone);
                self.py_frame_pieces(*rhs, lits, clone);
            }
            hir::ExprKind::Call { eval_args, .. } => {
                for a in eval_args {
                    self.py_frame_pieces(*a, lits, clone);
                }
            }
            _ => {}
        }
    }

    /// The Python-object local read that is the `with` statement's context
    /// manager (the read the synthesized calls' frames start from).
    fn py_with_cm_local(&self, span: (u32, u32), _first: hir::ExprId) -> Option<hir::ExprId> {
        for (i, x) in self.facts.body.exprs.iter().enumerate() {
            if (x.span.start as u32, x.span.end as u32) == span {
                if let hir::ExprKind::ReadLocal { local } = &x.kind {
                    if self.py_locals.contains(&local.0) {
                        return Some(hir::ExprId(i as u32));
                    }
                }
            }
        }
        None
    }

    /// The text clone under a synthesized call (the error exit's argument).
    fn py_with_text_clone(&self, site: hir::ExprId) -> Option<hir::ExprId> {
        let mut found = None;
        self.py_with_clone_walk(site, &mut found);
        found
    }

    fn py_with_clone_walk(&self, id: hir::ExprId, found: &mut Option<hir::ExprId>) {
        let Some(x) = self.facts.body.exprs.get(id.0 as usize) else {
            return;
        };
        match &x.kind {
            hir::ExprKind::TextClone { .. } => *found = Some(id),
            hir::ExprKind::TextToBorrowed { operand } | hir::ExprKind::Move { inner: operand } => {
                self.py_with_clone_walk(*operand, found)
            }
            hir::ExprKind::TextConcat { lhs, rhs } => {
                self.py_with_clone_walk(*lhs, found);
                self.py_with_clone_walk(*rhs, found);
            }
            hir::ExprKind::Call { eval_args, .. } => {
                for a in eval_args {
                    self.py_with_clone_walk(*a, found);
                }
            }
            _ => {}
        }
    }

    /// The value of one operand slot: the compile-time literal the fact
    /// carries, or the checked expression at that span (lowered normally, so
    /// nested Python operations recurse through the same path).
    fn py_operand(
        &mut self,
        fact: &ace_core::py_ops::PyOpFact,
        role: PyRole,
    ) -> Result<String, A2xReject> {
        let op = fact
            .operands
            .iter()
            .find(|o| o.role == role)
            .ok_or_else(|| {
                A2xReject::new(
                    "a2py.py-op",
                    format!(
                        "operation `{}` lacks the `{}` slot",
                        fact.op.as_str(),
                        role.as_str()
                    ),
                )
            })?;
        self.py_operand_slot(op)
    }

    fn py_operand_slot(&mut self, op: &ace_core::py_ops::PyOperand) -> Result<String, A2xReject> {
        if let Some(lit) = &op.literal {
            return Ok(py_literal_text(lit));
        }
        let id = self.py_find_value(op.span).ok_or_else(|| {
            A2xReject::new(
                "a2py.py-op",
                format!(
                    "operand span {}..{} has no checked expression",
                    op.span.0, op.span.1
                ),
            )
        })?;
        let text = self.lower_expr(id)?;
        // PLAN-1129: the value AND its representation cross together. An
        // `f32` operand reaches Python as its exact widening and an Auto
        // text value as the Python `str` it holds — stated here at the
        // boundary, whatever produced the value (a local read, a call, an
        // expression), never as a remembered literal.
        match self.expr_ty(id) {
            Ok(Ty::F32) => Ok(format!("a2x_f32_round({text})")),
            Ok(Ty::Str | Ty::StrOwned) => Ok(format!("a2x_py_text({text})")),
            _ => Ok(text),
        }
    }

    /// Whether the checked expression is a Python OBJECT: the result of an
    /// object lane, or a read of a local that holds one. This is the
    /// resolver's `py_is_object`, read off the checked body.
    fn py_is_object_expr(&self, id: hir::ExprId) -> bool {
        match &self.facts.body.exprs[id.0 as usize].kind {
            hir::ExprKind::Call { callee, .. } => self
                .view
                .foreign_by_def(callee.0 as usize)
                .is_some_and(|d| {
                    d.provider == ace_core::py_ops::PY_PROVIDER
                        && PyOpKind::from_decl_name(&d.name).is_some_and(|k| k.yields_object())
                }),
            hir::ExprKind::ReadLocal { local } => self.py_locals.contains(&local.0),
            _ => false,
        }
    }

    /// The first expression under a run of unary nodes: `- -o` and `-o`
    /// both bottom out at `o`, `- -rate` at `rate`.
    fn py_unary_bottom(&self, mut id: hir::ExprId) -> hir::ExprId {
        while let hir::ExprKind::Unary { operand, .. } = self.facts.body.exprs[id.0 as usize].kind {
            id = operand;
        }
        id
    }

    /// The checked VALUE expression at exactly `span`. Frame-construction
    /// nodes (display/concat/borrow, the AV encoding intrinsics and every
    /// py-lane frame helper) are not values and are skipped; a py-op call
    /// outranks a local read, which outranks a literal.
    ///
    /// An Auto unary value outranks other nodes at its span. Among several
    /// unary candidates the last is outermost, because the checked body
    /// lists children before parents. The source binder rejects unary minus
    /// on a Python object before this lookup (PLAN-1133).
    fn py_find_value(&self, span: (u32, u32)) -> Option<hir::ExprId> {
        let mut best: Option<(u8, hir::ExprId)> = None;
        let mut unary: Option<hir::ExprId> = None;
        for (i, x) in self.facts.body.exprs.iter().enumerate() {
            if (x.span.start as u32, x.span.end as u32) != span {
                continue;
            }
            if let hir::ExprKind::Unary { .. } = x.kind {
                let id = hir::ExprId(i as u32);
                if !self.py_is_object_expr(self.py_unary_bottom(id)) {
                    unary = Some(id);
                }
            }
            let rank = match &x.kind {
                hir::ExprKind::TextDisplay { .. }
                | hir::ExprKind::TextConcat { .. }
                | hir::ExprKind::TextToBorrowed { .. } => continue,
                hir::ExprKind::Call { callee, .. } => {
                    if self.view.py_symbol(callee.0 as usize).is_some() {
                        continue; // AV encoding intrinsic
                    }
                    if let Some(f) = self.view.fn_by_def(callee.0 as usize) {
                        // A frame helper shares its argument's span (the
                        // resolver anchors it there); it is never the value.
                        if crate::provider::is_py_lane_helper(f.name) {
                            continue;
                        }
                    }
                    if self
                        .view
                        .foreign_by_def(callee.0 as usize)
                        .is_some_and(|d| d.provider == ace_core::py_ops::PY_PROVIDER)
                    {
                        0
                    } else {
                        3
                    }
                }
                hir::ExprKind::ReadLocal { .. } => 1,
                hir::ExprKind::Constant { .. }
                | hir::ExprKind::NumericConst { .. }
                | hir::ExprKind::StrLit { .. } => 2,
                _ => 3,
            };
            if best.map(|(r, _)| rank < r).unwrap_or(true) {
                best = Some((rank, hir::ExprId(i as u32)));
            }
        }
        unary.or_else(|| best.map(|(_, id)| id))
    }

    fn replace_owned(&mut self, name: &str, rhs: &str, ty: Ty) {
        let old = self.fresh_temp();
        let free = self.free_expr(&old, ty);
        self.emit_line(&format!("{old} = {name}"));
        self.emit_line(&format!("{name} = {rhs}"));
        self.emit_line(&format!("if {old} is not None and {old} is not {name}:"));
        self.indent += 1;
        self.emit_line(&free);
        self.indent -= 1;
    }

    fn lower_stmt_inner(&mut self, stmt: &hir::Stmt) -> Result<(), A2xReject> {
        match stmt {
            hir::Stmt::Let { local, value } => {
                let lty = self
                    .facts
                    .body
                    .locals
                    .get(local.0 as usize)
                    .and_then(|l| self.view.resolve_use_ty(l.ty).ok())
                    .unwrap_or(Ty::I32);
                let v = self.promote_if_owned_lit(*value, lty)?;
                let lname = self.local_name(local.0)?.to_string();
                // A binding that merely aliases a live local or parameter
                // holds a VIEW: the owner keeps the release duty (otherwise
                // the sweep at this frame's exit would free the caller's
                // object). An explicit `move` keeps ownership here because
                // the source local is reset to `None` by the move itself.
                let view_kind = match &self.facts.body.exprs[value.0 as usize].kind {
                    hir::ExprKind::ReadLocal { .. }
                    | hir::ExprKind::BorrowMut { .. }
                    | hir::ExprKind::BorrowView { .. }
                    | hir::ExprKind::FieldGet { .. }
                    | hir::ExprKind::TextToBorrowed { .. } => true,
                    // the language lane's arm read is a view (see below)
                    hir::ExprKind::VariantProject { .. } => self.lang_channel,
                    _ => false,
                };
                if view_kind {
                    self.owned_locals.remove(&local.0);
                }
                if self.cell_locals.contains(&local.0) {
                    self.emit_line(&format!("{lname} = [{v}]"));
                } else if !self.loop_stack.is_empty()
                    && !view_kind
                    && self.owned_locals.contains_key(&local.0)
                    && matches!(lty, Ty::Record(_))
                    && matches!(
                        self.facts.body.exprs[value.0 as usize].kind,
                        hir::ExprKind::RecordCtor { .. } | hir::ExprKind::Call { .. }
                    )
                {
                    // A loop reuses the same Python binding on each iteration.
                    // The final sweep can release only its last record; lists may be
                    // aliased into outer variables and are released on replacement/exit.
                    self.replace_owned(&lname, &v, lty);
                } else {
                    self.emit_line(&format!("{lname} = {v}"));
                }
                self.revive(local.0);
                Ok(())
            }
            hir::Stmt::Assign { place, value } => {
                let place = self
                    .facts
                    .body
                    .places
                    .get(place.0 as usize)
                    .ok_or_else(|| A2xReject::new("a2x.internal", "place index out of range"))?
                    .clone();
                let target_ty = self
                    .owned_locals
                    .get(&place.local.0)
                    .copied()
                    .unwrap_or(Ty::I32);
                let rhs = self.promote_if_owned_lit(*value, target_ty)?;
                let base_name = self.local_name(place.local.0)?.to_string();
                match &place.kind {
                    hir::PlaceKind::Local => {
                        // a write revives a moved-from root
                        self.revive(place.local.0);
                        if self.cell_locals.contains(&place.local.0) {
                            self.emit_line(&format!("{base_name}[0] = {rhs}"));
                        } else if let Some(&lty) = self.owned_locals.get(&place.local.0) {
                            self.replace_owned(&base_name, &rhs, lty);
                        } else {
                            self.emit_line(&format!("{base_name} = {rhs}"));
                        }
                        Ok(())
                    }
                    hir::PlaceKind::FieldPath(path) => {
                        if matches!(self.family, LowerFamily::Scalar) {
                            return Err(A2xReject::unsupported_place(
                                "field-path assignment is outside Python Scalar domain",
                            ));
                        }
                        let span = (place.span.start as u32, place.span.end as u32);
                        let base_expr = self.read_local(place.local.0, span)?;
                        let access = self.field_path_expr(&base_expr, place.local.0, path)?;
                        self.emit_line(&format!("{access} = {rhs}"));
                        Ok(())
                    }
                }
            }
            hir::Stmt::Return { value } => {
                if self.lang_channel {
                    // PLAN-1169: a `str` VIEW of a frame-local cannot cross
                    // the return boundary (AV: mir.borrow-escape; the A2R
                    // lane names it here). A view rooted in a param/capture
                    // still returns legally.
                    if let hir::ExprKind::ReadLocal { local } =
                        &self.facts.body.exprs[value.0 as usize].kind
                    {
                        if let Some(d) = self.facts.body.locals.get(local.0 as usize) {
                            let is_view = matches!(self.view.resolve_use_ty(d.ty), Ok(Ty::Str));
                            let frame_role = |x: &hir::LocalDef| {
                                !matches!(x.role, hir::LocalRole::Param | hir::LocalRole::Capture)
                            };
                            if is_view
                                && frame_role(d)
                                && self
                                    .let_view_root(*local)
                                    .and_then(|root| self.facts.body.locals.get(root.0 as usize))
                                    .is_some_and(frame_role)
                            {
                                return Err(A2xReject::unsupported_expr(format!(
                                    "borrow-escape: a `str` view of local `{}` cannot cross the return boundary",
                                    d.name
                                )));
                            }
                        }
                    }
                }
                let rty = self.expr_ty(*value)?;
                let v = self.promote_if_owned_lit(*value, rty)?;
                // The returned value is exempt from the `finally` sweep by
                // IDENTITY: a borrowed view or a block-value expression can
                // be the very object an owned local holds (PLAN-1169), and
                // freeing it would empty the entry's observed result.
                let rt = self.fresh_temp();
                self.emit_line(&format!("{rt} = {v}"));
                if !self.owned_locals.is_empty() {
                    // the language lane exempts the returned value AND every
                    // owned node reachable from it (a yielded string inside
                    // its result variant is still owned by a local here)
                    self.emit_line(&format!(
                        "a2x_ret_owned_skip = {}",
                        if self.lang_channel {
                            format!("a2x_ret_keep({rt})")
                        } else {
                            rt.clone()
                        }
                    ));
                }
                self.emit_line(&format!("return {rt}"));
                self.moves.terminated = true;
                Ok(())
            }
            hir::Stmt::If { cond, then, els } => {
                let c = self.lower_expr(*cond)?;
                let entry = self.moves.clone();
                let ct = self.fresh_temp();
                self.emit_line(&format!("{ct} = bool({c})"));
                self.emit_line(&format!("if {ct}:"));
                self.indent += 1;
                self.lower_block(*then)?;
                if self.facts.body.blocks[then.0 as usize].stmts.is_empty() {
                    self.emit_line("pass");
                }
                self.indent -= 1;
                // An absent else reaches the join with the condition's
                // output state. A returning arm has no successor here.
                let then_end = std::mem::replace(&mut self.moves, entry);
                if let Some(eb) = els {
                    self.emit_line("else:");
                    self.indent += 1;
                    self.lower_block(*eb)?;
                    if self.facts.body.blocks[eb.0 as usize].stmts.is_empty() {
                        self.emit_line("pass");
                    }
                    self.indent -= 1;
                }
                self.moves.join(then_end);
                Ok(())
            }
            hir::Stmt::Loop { id, body, unwind } => {
                let unwind = unwind.filter(|_| self.view.py_ops().is_some() || self.lang_channel);
                if unwind.is_some() {
                    self.emit_line("try:");
                    self.indent += 1;
                }
                let outer_writes = std::mem::take(&mut self.moves.written);
                self.loop_stack.push(MoveLoop {
                    id: id.0,
                    outer_writes,
                    reads_before_write: BTreeMap::new(),
                    back: MovePath::unreachable(),
                    exits: if unwind.is_some() {
                        self.moves.clone()
                    } else {
                        MovePath::unreachable()
                    },
                    protected: unwind.is_some(),
                });
                self.emit_line("while True:");
                self.indent += 1;
                self.lower_block(*body)?;
                if matches!(self.family, LowerFamily::Collections) {
                    self.emit_line("a2x_coll_poll()");
                }
                if self.facts.body.blocks[body.0 as usize].stmts.is_empty()
                    && !matches!(self.family, LowerFamily::Collections)
                {
                    self.emit_line("pass");
                }
                self.indent -= 1;
                self.finish_loop()?;
                if let Some(unwind) = unwind {
                    self.indent -= 1;
                    let error = self.fresh_temp();
                    // the script lane's protected regions catch BOTH the
                    // Python errors and the language `fail` (PLAN-1169: a
                    // `fail` inside a `with` reaches `__exit__` as the
                    // language error it is)
                    let caught = if self.lang_channel {
                        "A2xTrap"
                    } else {
                        "(A2xPythonError, A2xTrap)"
                    };
                    self.emit_line(&format!("except {caught} as {error}:"));
                    self.indent += 1;
                    let kind = self.local_name(unwind.kind.0)?.to_string();
                    let message = self.local_name(unwind.message.0)?.to_string();
                    let old = self.fresh_temp();
                    self.emit_line(&format!("{old} = {message}"));
                    if self.lang_channel {
                        // the protected region catches EVERY language trap
                        // (index/bounds/`fail` alike): kind 4 + the trap's
                        // own message, then the resolver's catch arm runs.
                        self.emit_line(&format!("{message} = a2x_lang_catch({error})"));
                    } else {
                        self.emit_line(&format!("{message} = a2x_py_intercept({error})"));
                    }
                    self.emit_line(&format!("if {old} is not None:"));
                    self.indent += 1;
                    self.emit_line(&format!("a2x_str_free({old})"));
                    self.indent -= 1;
                    self.emit_line(&format!("{kind} = 4"));
                    self.indent -= 1;
                }
                Ok(())
            }
            hir::Stmt::Break { target } => {
                let edge = self.moves.finish();
                self.nearest_loop(target.0, "break")?.exits.join(edge);
                self.emit_line("break");
                Ok(())
            }
            hir::Stmt::Continue { target } => {
                let edge = self.moves.finish();
                self.nearest_loop(target.0, "continue")?.back.join(edge);
                self.emit_line("continue");
                Ok(())
            }
            hir::Stmt::Eval { value } => {
                let _ = self.lower_expr(*value)?;
                Ok(())
            }
            hir::Stmt::Fail { value } => {
                let msg = self.lower_expr(*value)?;
                if self.lang_channel {
                    self.emit_line(&format!("a2x_lang_fail({msg})"));
                } else if self.view.py_ops().is_some() {
                    self.emit_line(&format!("a2x_py_fail({msg})"));
                } else {
                    self.emit_line(&format!("raise RuntimeError({msg})"));
                }
                let edge = self.moves.finish();
                if let Some(frame) = self.loop_stack.iter_mut().rev().find(|f| f.protected) {
                    frame.exits.join(edge);
                }
                Ok(())
            }
            hir::Stmt::Drop { local } => {
                // PLAN-1169: an explicit drop releases the owned local now
                // (the scheduled `finally` sweep sees `None` and skips it).
                let lname = self.local_name(local.0)?.to_string();
                let lty = self.owned_locals.get(&local.0).copied().unwrap_or(Ty::I32);
                let old = self.fresh_temp();
                let free_stmt = self.free_expr(&old, lty);
                self.emit_line(&format!("{old} = {lname}"));
                self.emit_line(&format!("{lname} = None"));
                self.emit_line(&format!("{}", self.sweep_condition(&old)));
                self.indent += 1;
                self.emit_line(&free_stmt);
                self.indent -= 1;
                Ok(())
            }
        }
    }

    fn nearest_loop(&mut self, target: u32, what: &str) -> Result<&mut MoveLoop, A2xReject> {
        match self.loop_stack.last_mut() {
            Some(top) if top.id == target => Ok(top),
            _ => Err(A2xReject::new(
                "a2x.internal",
                format!("{what} target is not the nearest enclosing loop"),
            )),
        }
    }

    fn field_path_expr(
        &self,
        base_name: &str,
        local_id: u32,
        path: &[hir::FieldId],
    ) -> Result<String, A2xReject> {
        let local = self
            .facts
            .body
            .locals
            .get(local_id as usize)
            .ok_or_else(|| A2xReject::new("a2x.internal", "local index out of range"))?;
        let mut cur_ty = self
            .view
            .resolve_use_ty(local.ty)
            .map_err(|_| A2xReject::unsupported_type("unresolvable field-path base type"))?;
        let mut expr = base_name.to_string();
        for field_idx in path {
            let rec_idx = match cur_ty {
                Ty::Record(r) => r,
                other => {
                    return Err(A2xReject::unsupported_place(format!(
                        "field access on non-record `{other:?}`"
                    )))
                }
            };
            let rec = self
                .view
                .record(rec_idx)
                .ok_or_else(|| A2xReject::new("a2x.internal", "unknown record index"))?;
            let field = rec
                .fields
                .get(field_idx.0 as usize)
                .ok_or_else(|| A2xReject::new("a2x.internal", "field index out of range"))?;
            expr = format!("{expr}['{}']", sanitize(&field.name));
            cur_ty = field.ty;
        }
        Ok(expr)
    }

    /// The operand of a list operation. A whole-local (or `&mut` local)
    /// read is the local's own handle; any other list-typed expression
    /// (a nested place such as `m[0]`, a field path, a borrowed view) lowers
    /// to the expression that yields the SAME shared buffer — PLAN-1169: the
    /// element write then mutates the real element in place.
    fn list_operand(&mut self, e: hir::ExprId) -> Result<String, A2xReject> {
        let expr = self
            .facts
            .body
            .exprs
            .get(e.0 as usize)
            .ok_or_else(|| A2xReject::new("a2x.internal", "list expr out of range"))?
            .clone();
        let expr_span = (expr.span.start as u32, expr.span.end as u32);
        match &expr.kind {
            hir::ExprKind::ReadLocal { local } => self.read_local(local.0, expr_span),
            hir::ExprKind::BorrowMut { local } => self.read_local(local.0, expr_span),
            _ => self.lower_expr(e),
        }
    }

    fn lower_expr(&mut self, id: hir::ExprId) -> Result<String, A2xReject> {
        self.enter_depth()?;
        let res = self.lower_expr_inner(id);
        self.exit_depth();
        res
    }

    fn lower_expr_inner(&mut self, id: hir::ExprId) -> Result<String, A2xReject> {
        let e = self
            .facts
            .body
            .exprs
            .get(id.0 as usize)
            .ok_or_else(|| A2xReject::new("a2x.internal", "expr index out of range"))?
            .clone();
        // PLAN-1107 T-03: a shared-checked Python operation lowers to native
        // Python from the py_ops facts — the AV frame encodings never reach
        // this target.
        if let Some(out) = self.try_lower_py_op(id)? {
            return Ok(out);
        }
        let expr_span = (e.span.start as u32, e.span.end as u32);
        match &e.kind {
            hir::ExprKind::ReadLocal { local } => self.read_local(local.0, expr_span),
            hir::ExprKind::Unit => Ok("None".to_string()),
            hir::ExprKind::CharLit { scalar } => Ok(format!("{scalar}")),
            hir::ExprKind::Constant { value } => {
                let ety = self.view.resolve_use_ty(e.ty).unwrap_or(Ty::I32);
                Ok(match ety {
                    Ty::Bool => if *value != 0 { "True" } else { "False" }.to_string(),
                    _ => format!("{value}"),
                })
            }
            hir::ExprKind::NumericConst { ty, bits } => Ok(match ty {
                hir::BuiltinType::I8 => format!("{}", *bits as u8 as i8),
                hir::BuiltinType::I32 => format!("{}", *bits as i32),
                hir::BuiltinType::U8 => format!("{}", *bits as u8),
                hir::BuiltinType::U32 => format!("{}", *bits as u32),
                hir::BuiltinType::I64 => format!("{}", *bits as i64),
                hir::BuiltinType::U64 => format!("{bits}"),
                hir::BuiltinType::F32 => format!("a2x_f32_bits({})", *bits as u32),
                hir::BuiltinType::F64 => format!("a2x_f64_bits({bits})"),
                other => {
                    return Err(A2xReject::unsupported_type(format!(
                        "{other:?} is not a Python numeric literal"
                    )))
                }
            }),
            hir::ExprKind::Cast { operand, to } => {
                let v = self.lower_expr(*operand)?;
                let t = self.fresh_temp();
                let call = match to {
                    hir::BuiltinType::I8 => format!("a2x_check_range({v}, -128, 127)"),
                    hir::BuiltinType::I32 => format!("a2x_check_i32({v})"),
                    hir::BuiltinType::U8 => format!("a2x_check_range({v}, 0, 255)"),
                    hir::BuiltinType::U32 => format!("a2x_check_range({v}, 0, 4294967295)"),
                    hir::BuiltinType::I64 => format!("int({v})"),
                    hir::BuiltinType::U64 => {
                        format!("a2x_check_range({v}, 0, 18446744073709551615)")
                    }
                    hir::BuiltinType::F32 => format!("a2x_cast_f32({v})"),
                    hir::BuiltinType::F64 => format!("float({v})"),
                    hir::BuiltinType::Bool => format!("bool({v})"),
                    other => {
                        return Err(A2xReject::unsupported_type(format!(
                            "unsupported cast target `{other:?}`"
                        )))
                    }
                };
                self.emit_line(&format!("{t} = {call}"));
                Ok(t)
            }
            hir::ExprKind::Binary { op, lhs, rhs, .. } => {
                let l = self.lower_expr(*lhs)?;
                let r = self.lower_expr(*rhs)?;
                let t = self.fresh_temp();
                match op {
                    hir::BinOp::AddI32 => self.emit_line(&format!("{t} = a2x_add({l}, {r})")),
                    hir::BinOp::SubI32 => self.emit_line(&format!("{t} = a2x_sub({l}, {r})")),
                    hir::BinOp::MulI32 => self.emit_line(&format!("{t} = a2x_mul({l}, {r})")),
                    hir::BinOp::DivI32 => self.emit_line(&format!("{t} = a2x_div({l}, {r})")),
                    hir::BinOp::RemI32 => self.emit_line(&format!("{t} = a2x_rem({l}, {r})")),
                    hir::BinOp::LtI32 => self.emit_line(&format!("{t} = ({l} < {r})")),
                    hir::BinOp::LeI32 => self.emit_line(&format!("{t} = ({l} <= {r})")),
                    hir::BinOp::GtI32 => self.emit_line(&format!("{t} = ({l} > {r})")),
                    hir::BinOp::GeI32 => self.emit_line(&format!("{t} = ({l} >= {r})")),
                    hir::BinOp::Eq | hir::BinOp::Ne => {
                        let lhs_ty = self.expr_ty(*lhs).unwrap_or(Ty::I32);
                        let is_text = matches!(lhs_ty, Ty::Str | Ty::StrOwned);
                        // PLAN-1169: dynamic-family equality — nil, dyn and
                        // object operands compare through the tagged comparator
                        let is_dyn = matches!(lhs_ty, Ty::Dyn | Ty::Object(_) | Ty::Nil);
                        let (eq, ne) = if is_dyn {
                            ("a2x_dyn_eq", "a2x_dyn_ne")
                        } else {
                            ("a2x_str_eq", "a2x_str_ne")
                        };
                        if is_text || is_dyn {
                            if *op == hir::BinOp::Eq {
                                self.emit_line(&format!("{t} = {eq}({l}, {r})"));
                            } else {
                                self.emit_line(&format!("{t} = {ne}({l}, {r})"));
                            }
                        } else if *op == hir::BinOp::Eq {
                            self.emit_line(&format!("{t} = ({l} == {r})"));
                        } else {
                            self.emit_line(&format!("{t} = ({l} != {r})"));
                        }
                    }
                    hir::BinOp::Num { op: nop, ty } => {
                        let expr = self.lower_num_bin(*nop, *ty, &l, &r)?;
                        self.emit_line(&format!("{t} = {expr}"));
                    }
                }
                Ok(t)
            }
            hir::ExprKind::Unary { op, operand } => {
                let o = self.lower_expr(*operand)?;
                let t = self.fresh_temp();
                match op {
                    hir::UnaryOp::NegI32 => self.emit_line(&format!("{t} = a2x_neg({o})")),
                    hir::UnaryOp::NotBool => self.emit_line(&format!("{t} = (not bool({o}))")),
                    hir::UnaryOp::NegNumeric(bty) => match bty {
                        hir::BuiltinType::F32 | hir::BuiltinType::F64 => {
                            self.emit_line(&format!("{t} = -({o})"));
                        }
                        hir::BuiltinType::I8 => {
                            self.emit_line(&format!("{t} = a2x_check_range(-({o}), -128, 127)"));
                        }
                        hir::BuiltinType::I64 => {
                            self.emit_line(&format!(
                                "{t} = a2x_check_range(-({o}), -9223372036854775808, 9223372036854775807)"
                            ));
                        }
                        other => {
                            return Err(A2xReject::unsupported_op(format!(
                                "typed negation on {other:?}"
                            )))
                        }
                    },
                }
                Ok(t)
            }
            hir::ExprKind::Logical { op, lhs, rhs } => {
                let l = self.lower_expr(*lhs)?;
                let t = self.fresh_temp();
                self.emit_line(&format!("{t} = bool({l})"));
                let guard = match op {
                    hir::LogicOp::And => format!("if {t}:"),
                    hir::LogicOp::Or => format!("if not {t}:"),
                };
                self.emit_line(&guard);
                self.indent += 1;
                let r = self.lower_expr(*rhs)?;
                self.emit_line(&format!("{t} = bool({r})"));
                self.indent -= 1;
                Ok(t)
            }
            hir::ExprKind::TextDisplay { operand } => {
                let o = self.lower_expr(*operand)?;
                let oty = self.view.resolve_use_ty(e.ty).unwrap_or(Ty::I32);
                let ity = self.expr_ty(*operand).unwrap_or(Ty::I32);
                if let Ty::Variant(vi) = ity {
                    // PLAN-1169: the `?int` display — `Some` renders its
                    // payload, `None` renders `None` (the A2R lane's helper).
                    let arms = &self
                        .view
                        .variant(vi)
                        .ok_or_else(|| A2xReject::new("a2x.internal", "unknown display variant"))?
                        .arms;
                    let is_option = arms.len() == 2
                        && arms[0].name == "Some"
                        && arms[1].name == "None"
                        && matches!(arms[0].payload, Some(Ty::I32))
                        && arms[1].payload.is_none();
                    if !is_option {
                        return Err(A2xReject::unsupported_op(format!(
                            "text display of variant `{}` awaits its display helper",
                            vi
                        )));
                    }
                    let t = self.fresh_temp();
                    self.emit_line(&format!("{t} = a2x_display_option({o})"));
                    return Ok(t);
                }
                let helper = match ity {
                    Ty::F32 => "a2x_display_f32",
                    Ty::F64 => "a2x_display_f64",
                    _ => "a2x_display_i32",
                };
                let _ = oty;
                let t = self.fresh_temp();
                self.emit_line(&format!("{t} = {helper}({o})"));
                Ok(t)
            }
            hir::ExprKind::RecordClone { base, .. } => {
                let r = self.lower_expr(*base)?;
                let t = self.fresh_temp();
                // the clone goes through the TYPE's own helper, so a record
                // with handle semantics (a generator iterator) copies as
                // the handle it is instead of a structural deep copy
                let base_ty = self.expr_ty(*base)?;
                let function = match base_ty {
                    Ty::Record(record) => self
                        .view
                        .record(record)
                        .map(|rec| format!("a2x_py_rec_clone_{}", sanitize(&rec.name)))
                        .unwrap_or_else(|| "a2x_deep_clone".to_string()),
                    other if is_owned_ty(other) && !matches!(other, Ty::List(_) | Ty::Array(_)) => {
                        return Err(A2xReject::unsupported_type(format!(
                            "Python record clone does not serve {other:?}"
                        )));
                    }
                    _ => "a2x_deep_clone".to_string(),
                };
                self.emit_line(&format!("{t} = {function}({r})"));
                Ok(t)
            }
            hir::ExprKind::Call {
                callee,
                eval_args,
                bindings,
            } => {
                let call_ty = self.view.resolve_use_ty(e.ty).unwrap_or(Ty::I32);
                self.lower_call(callee.0 as usize, eval_args, bindings, call_ty)
            }
            // PLAN-972 (T-03): capture-free closure VALUES — the literal is
            // a Python lambda over the body fn; capturing closures stay a
            // named rejection (Python closures could capture, but the
            // cross-end contract keeps them uniformly closed for now).
            hir::ExprKind::CreateClosure { callee, captures } => {
                let f = self
                    .view
                    .fn_by_def(callee.0 as usize)
                    .ok_or_else(|| A2xReject::unsupported_expr("closure callee def not in view"))?;
                let params: Vec<String> = (0..f.params.len()).map(|i| format!("p{i}")).collect();
                if captures.is_empty() {
                    let t = self.fresh_temp();
                    self.emit_line(&format!(
                        "{t} = lambda {ps}: {fn_name}({ps})",
                        ps = params.join(", "),
                        fn_name = py_fn_name(f.source_name)
                    ));
                    return Ok(t);
                }
                if !self.lang_channel {
                    return Err(A2xReject::unsupported_op(
                        "capturing closures await the a2py closure-env unit (PLAN-972)",
                    ));
                }
                // PLAN-1169: the literal binds the captured ENCLOSING locals
                // (by value: Move transfers, Borrow copies) ahead of the
                // call arguments — the body fn declares them as leading
                // parameters in index order. A shared (var-cell
                // write-through) capture lends the CELL itself (the body's
                // Capture parameter is that cell).
                let mut bound: Vec<String> = Vec::with_capacity(captures.len());
                for c in captures {
                    // a `move` capture transfers the owned local to the
                    // closure value — this frame's sweep no longer owns it
                    if matches!(c.mode, hir::CaptureMode::Move) {
                        self.owned_locals.remove(&c.local.0);
                    }
                    let cty = self
                        .facts
                        .body
                        .locals
                        .get(c.local.0 as usize)
                        .and_then(|l| self.view.resolve_use_ty(l.ty).ok())
                        .unwrap_or(Ty::Unit);
                    if matches!(c.mode, hir::CaptureMode::Shared) && !is_cell_scalar(cty) {
                        return Err(A2xReject::unsupported_op(format!(
                            "shared (var-cell write-through) capture of `{}` is outside the scalar cell domain",
                            cty.as_str()
                        )));
                    }
                    bound.push(self.local_name(c.local.0)?.to_string());
                }
                let t = self.fresh_temp();
                self.emit_line(&format!(
                    "{t} = lambda {ps}: {fn_name}({args})",
                    ps = params.join(", "),
                    fn_name = py_fn_name(f.source_name),
                    args = bound
                        .iter()
                        .chain(params.iter())
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
                Ok(t)
            }
            hir::ExprKind::CallClosure { callee, eval_args } => {
                let f = self.lower_expr(*callee)?;
                let mut args = Vec::with_capacity(eval_args.len());
                for a in eval_args {
                    args.push(self.lower_expr(*a)?);
                }
                let t = self.fresh_temp();
                self.emit_line(&format!("{t} = {f}({})", args.join(", ")));
                Ok(t)
            }
            hir::ExprKind::StrLit { value } => Ok(py_bytes_literal(value.as_bytes())),
            hir::ExprKind::TextLen { operand } => {
                let s = self.lower_expr(*operand)?;
                let t = self.fresh_temp();
                self.emit_line(&format!("{t} = a2x_str_len({s})"));
                Ok(t)
            }
            hir::ExprKind::TextLenBytes { operand } => {
                let s = self.lower_expr(*operand)?;
                let t = self.fresh_temp();
                self.emit_line(&format!("{t} = a2x_str_len_bytes({s})"));
                Ok(t)
            }
            hir::ExprKind::TextCharAt { operand, index } => {
                let s = self.lower_expr(*operand)?;
                let i = self.lower_expr(*index)?;
                let t = self.fresh_temp();
                self.emit_line(&format!("{t} = a2x_str_char_at({s}, {i})"));
                Ok(t)
            }
            hir::ExprKind::TextSlice {
                operand,
                start,
                end,
            } => {
                let s = self.lower_expr(*operand)?;
                let st = self.lower_expr(*start)?;
                let en = self.lower_expr(*end)?;
                let t = self.fresh_temp();
                self.emit_line(&format!("{t} = a2x_str_slice({s}, {st}, {en})"));
                Ok(t)
            }
            hir::ExprKind::TextClone { operand } | hir::ExprKind::TextToOwned { operand } => {
                let o = self.lower_expr(*operand)?;
                let t = self.fresh_temp();
                self.emit_line(&format!("{t} = a2x_str_clone({o})"));
                Ok(t)
            }
            hir::ExprKind::OwnedClone { operand } => {
                let ty = self.expr_ty(*operand)?;
                let function = match ty {
                    Ty::StrOwned => "a2x_str_clone".to_string(),
                    Ty::List(list) | Ty::Array(list) => {
                        let tag = self.list_elem_tag(self.view.list_elem(list)?);
                        format!("a2x_py_list_clone_{tag}")
                    }
                    Ty::Record(record) => {
                        let record = self.view.record(record).ok_or_else(|| {
                            A2xReject::new("a2x.internal", "unknown owned-clone record")
                        })?;
                        format!("a2x_py_rec_clone_{}", sanitize(&record.name))
                    }
                    Ty::Variant(variant) => {
                        let variant = self.view.variant(variant).ok_or_else(|| {
                            A2xReject::new("a2x.internal", "unknown owned-clone variant")
                        })?;
                        format!("a2x_py_var_clone_{}", sanitize(&variant.name))
                    }
                    other => {
                        return Err(A2xReject::unsupported_type(format!(
                            "Python owned clone does not serve {other:?}"
                        )));
                    }
                };
                let value = self.lower_expr(*operand)?;
                let temp = self.fresh_temp();
                self.emit_line(&format!("{temp} = {function}({value})"));
                Ok(temp)
            }
            hir::ExprKind::TextToBorrowed { operand } => {
                let o = self.lower_expr(*operand)?;
                let t = self.fresh_temp();
                self.emit_line(&format!("{t} = a2x_str_to_borrowed({o})"));
                Ok(t)
            }
            hir::ExprKind::CharToCodepoint { operand } => {
                let o = self.lower_expr(*operand)?;
                let t = self.fresh_temp();
                self.emit_line(&format!("{t} = a2x_char_to_codepoint({o})"));
                Ok(t)
            }
            hir::ExprKind::CharFromCodepoint { operand } => {
                let o = self.lower_expr(*operand)?;
                let t = self.fresh_temp();
                self.emit_line(&format!("{t} = a2x_char_from_codepoint({o})"));
                Ok(t)
            }
            // PLAN-975 B1: `c.to(Str)` — char materialized as a fresh
            // owned 1-scalar Str (the shared decode/parse primitive).
            hir::ExprKind::TextFromChar { operand } => {
                let o = self.lower_expr(*operand)?;
                let t = self.fresh_temp();
                self.emit_line(&format!("{t} = a2x_str_from_char({o})"));
                Ok(t)
            }
            hir::ExprKind::TextConcat { lhs, rhs } => {
                let l = self.lower_expr(*lhs)?;
                let r = self.lower_expr(*rhs)?;
                let t = self.fresh_temp();
                self.emit_line(&format!("{t} = a2x_str_concat({l}, {r})"));
                Ok(t)
            }
            hir::ExprKind::RecordCtor {
                record,
                eval_args,
                bindings,
            } => {
                if matches!(self.family, LowerFamily::Scalar) {
                    return Err(A2xReject::unsupported_expr(
                        "record constructor requires RecordText or Collections family",
                    ));
                }
                let rec = self
                    .view
                    .record(record.0)
                    .ok_or_else(|| A2xReject::new("a2x.internal", "unknown record index"))?
                    .clone();
                let mut arg_vals = Vec::with_capacity(eval_args.len());
                for &arg_id in eval_args {
                    arg_vals.push(self.lower_expr(arg_id)?);
                }
                let t = self.fresh_temp();
                self.emit_line(&format!("{t} = {{}}"));
                let mut disarmed_locals: Vec<u32> = Vec::new();
                for b in bindings {
                    let fdef = rec.fields.get(b.field as usize).ok_or_else(|| {
                        A2xReject::new("a2x.internal", "field index out of range")
                    })?;
                    let val = arg_vals
                        .get(b.arg as usize)
                        .cloned()
                        .ok_or_else(|| A2xReject::new("a2x.internal", "arg index out of range"))?;
                    let final_val = if matches!(fdef.ty, Ty::StrOwned) {
                        format!("a2x_str_from_lit({val}) if isinstance({val}, bytes) else {val}")
                    } else {
                        val
                    };
                    self.emit_line(&format!("{t}['{}'] = {final_val}", sanitize(&fdef.name)));
                    // PLAN-1466: RecordCtor takes ownership of resource-typed field locals;
                    // disarm the source local so function-exit cleanup does not clear/free
                    // the buffer that now lives inside the constructed record.
                    if let Some(&arg_id) = eval_args.get(b.arg as usize) {
                        if let hir::ExprKind::ReadLocal { local } =
                            &self.facts.body.exprs[arg_id.0 as usize].kind
                        {
                            if self.owned_locals.contains_key(&local.0) {
                                disarmed_locals.push(local.0);
                            }
                        }
                    }
                }
                for lid in disarmed_locals {
                    let lname = self.local_name(lid)?.to_string();
                    self.emit_line(&format!("{lname} = None"));
                    self.moves.moved.insert(lid);
                }
                Ok(t)
            }
            hir::ExprKind::FieldGet { base, path } => {
                if matches!(self.family, LowerFamily::Scalar) {
                    return Err(A2xReject::unsupported_expr(
                        "field read requires RecordText or Collections family",
                    ));
                }
                let mut cur_ty = self.expr_ty(*base)?;
                let mut expr = self.lower_expr(*base)?;
                for fid in path {
                    let rec_idx = match cur_ty {
                        Ty::Record(r) => r,
                        other => {
                            return Err(A2xReject::unsupported_expr(format!(
                                "field read base has non-record type `{other:?}`"
                            )))
                        }
                    };
                    let rec = self
                        .view
                        .record(rec_idx)
                        .ok_or_else(|| A2xReject::new("a2x.internal", "unknown record index"))?;
                    let fdef = rec.fields.get(fid.0 as usize).ok_or_else(|| {
                        A2xReject::new("a2x.internal", "field index out of range")
                    })?;
                    expr = format!("{expr}['{}']", sanitize(&fdef.name));
                    cur_ty = fdef.ty;
                }
                let t = self.fresh_temp();
                self.emit_line(&format!("{t} = {expr}"));
                Ok(t)
            }
            hir::ExprKind::BorrowView { base } => self.lower_expr(*base),
            hir::ExprKind::BorrowMut { local } => {
                let expr_span = (e.span.start as u32, e.span.end as u32);
                self.read_local(local.0, expr_span)
            }
            hir::ExprKind::Move { inner } => {
                let inner_e = self.lower_expr(*inner)?;
                if let hir::ExprKind::ReadLocal { local } =
                    &self.facts.body.exprs[inner.0 as usize].kind
                {
                    if self.owned_locals.contains_key(&local.0) {
                        let lname = self.local_name(local.0)?.to_string();
                        let t = self.fresh_temp();
                        let src_ty = self.owned_locals.get(&local.0).copied();
                        let src_is_list = matches!(src_ty, Some(Ty::List(_) | Ty::Array(_)));
                        if self.lang_channel
                            && !src_is_list
                            && self.local_read_again(local.0, e.span.end as u32)
                        {
                            // PLAN-1169: the source stays live in the
                            // author's program (it is read again) — hand
                            // over an independent copy instead of a kill.
                            // A list transfer stays a real move (the A2R
                            // lane's rule): a later read is the lane's
                            // named use-after-move. A record copies through
                            // its own helper (a generator iterator is a
                            // handle: the copy shares the generator frame).
                            let clone_fn = match src_ty {
                                Some(Ty::Record(record)) => self.view.record(record).map_or_else(
                                    || "a2x_deep_clone".to_string(),
                                    |rec| format!("a2x_py_rec_clone_{}", sanitize(&rec.name)),
                                ),
                                _ => "a2x_deep_clone".to_string(),
                            };
                            self.emit_line(&format!("{t} = {clone_fn}({inner_e})"));
                            return Ok(t);
                        }
                        self.emit_line(&format!("{t} = {inner_e}"));
                        self.emit_line(&format!("{lname} = None"));
                        self.moves.moved.insert(local.0);
                        return Ok(t);
                    }
                }
                Ok(inner_e)
            }
            hir::ExprKind::ListNew { .. } => {
                let t = self.fresh_temp();
                self.emit_line(&format!("{t} = a2x_list_new()"));
                Ok(t)
            }
            hir::ExprKind::ArrayNew { elems, .. } => {
                let mut vs = Vec::with_capacity(elems.len());
                for &el in elems {
                    vs.push(self.lower_expr(el)?);
                }
                let t = self.fresh_temp();
                self.emit_line(&format!("{t} = a2x_array_new([{}])", vs.join(", ")));
                Ok(t)
            }
            hir::ExprKind::ListLen { list } => {
                let l = self.list_operand(*list)?;
                let t = self.fresh_temp();
                self.emit_line(&format!("{t} = a2x_list_len({l})"));
                Ok(t)
            }
            hir::ExprKind::ListPush { list, value } => {
                let l = self.list_operand(*list)?;
                let v = self.lower_expr(*value)?;
                self.emit_line(&format!("a2x_list_push({l}, {v})"));
                Ok("None".to_string())
            }
            hir::ExprKind::ListInsert { list, index, value } => {
                let l = self.list_operand(*list)?;
                let i = self.lower_expr(*index)?;
                let v = self.lower_expr(*value)?;
                self.emit_line(&format!("a2x_list_insert({l}, {i}, {v})"));
                Ok("None".to_string())
            }
            hir::ExprKind::ListSet { list, index, value } => {
                let l = self.list_operand(*list)?;
                let i = self.lower_expr(*index)?;
                let v = self.lower_expr(*value)?;
                self.emit_line(&format!("a2x_list_set({l}, {i}, {v})"));
                Ok("None".to_string())
            }
            hir::ExprKind::ListGet { list, index } => {
                let l = self.list_operand(*list)?;
                let i = self.lower_expr(*index)?;
                let t = self.fresh_temp();
                self.emit_line(&format!("{t} = a2x_list_get({l}, {i})"));
                Ok(t)
            }
            hir::ExprKind::ListRemove { list, index } => {
                let l = self.list_operand(*list)?;
                let i = self.lower_expr(*index)?;
                let t = self.fresh_temp();
                self.emit_line(&format!("{t} = a2x_list_remove({l}, {i})"));
                Ok(t)
            }
            hir::ExprKind::ListClear { list } => {
                let l = self.list_operand(*list)?;
                self.emit_line(&format!("a2x_list_clear({l})"));
                Ok("None".to_string())
            }
            hir::ExprKind::ListSameRef { lhs, rhs } => {
                let l = self.lower_expr(*lhs)?;
                let r = self.lower_expr(*rhs)?;
                let t = self.fresh_temp();
                self.emit_line(&format!("{t} = ({l} is {r})"));
                Ok(t)
            }
            hir::ExprKind::VariantCtor {
                variant: _,
                disc,
                payload,
            } => {
                let p = match payload {
                    Some(pe) => self.lower_expr(*pe)?,
                    None => "None".to_string(),
                };
                let t = self.fresh_temp();
                self.emit_line(&format!("{t} = A2xVariant({disc}, {p})"));
                Ok(t)
            }
            hir::ExprKind::VariantGuardTest { root, disc } => {
                let r = self.lower_expr(*root)?;
                let t = self.fresh_temp();
                self.emit_line(&format!("{t} = ({r}.tag == {disc})"));
                Ok(t)
            }
            hir::ExprKind::VariantProject { root, disc } => {
                let r = self.lower_expr(*root)?;
                let t = self.fresh_temp();
                // PLAN-1169: the language lane's arm read is a view — the
                // scrutinee stays live for the next test and for its owner
                if self.lang_channel {
                    self.emit_line(&format!("{t} = a2x_variant_view({r}, {disc})"));
                } else {
                    self.emit_line(&format!("{t} = a2x_variant_project({r}, {disc})"));
                }
                Ok(t)
            }
            // ---- PLAN-1169: the ordinary dynamic surface -----------------
            hir::ExprKind::NilLit => Ok("None".to_string()),
            hir::ExprKind::DynCast { operand, test_nil } => {
                let o = self.lower_expr(*operand)?;
                let from = self.expr_ty(*operand).unwrap_or(Ty::Dyn);
                let to = self.view.resolve_use_ty(e.ty).unwrap_or(Ty::Dyn);
                let dynamic = |ty: Ty| matches!(ty, Ty::Dyn | Ty::Object(_) | Ty::Nil);
                if *test_nil {
                    let t = self.fresh_temp();
                    self.emit_line(&format!("{t} = a2x_dyn_is_nil({o})"));
                    return Ok(t);
                }
                if dynamic(from) && dynamic(to) {
                    // already the dynamic representation
                    return Ok(o);
                }
                if dynamic(to) {
                    // T -> Dyn: a dynamic value IS its Python value
                    return Ok(o);
                }
                // Dyn -> T: the checked recover (a mismatch traps DynType)
                let func = match to {
                    Ty::I32 => "a2x_dyn_as_int",
                    Ty::Bool => "a2x_dyn_as_bool",
                    Ty::Char => "a2x_dyn_as_char",
                    Ty::StrOwned | Ty::Str => "a2x_dyn_as_str",
                    other => {
                        return Err(A2xReject::unsupported_op(format!(
                            "dyn recover to `{}` awaits the dyn-conversion unit",
                            other.as_str()
                        )))
                    }
                };
                let t = self.fresh_temp();
                self.emit_line(&format!("{t} = {func}({o})"));
                Ok(t)
            }
            hir::ExprKind::ObjectCtor {
                eval_args, keys, ..
            } => {
                // source-order entry values (each kept as its own value),
                // then the shared object under TAGGED keys
                let mut vals = Vec::new();
                for a in eval_args {
                    vals.push(self.lower_expr(*a)?);
                }
                let t = self.fresh_temp();
                self.emit_line(&format!("{t} = {{}}"));
                for (k, v) in keys.iter().zip(vals.into_iter()) {
                    let key = match k {
                        hir::ObjectKey::Text(text) => py_bytes_literal(text.as_bytes()),
                        hir::ObjectKey::Int(i) => format!("{i}"),
                        hir::ObjectKey::Bool(b) => if *b { "True" } else { "False" }.to_string(),
                    };
                    self.emit_line(&format!("a2x_obj_init({t}, {key}, {v})"));
                }
                Ok(t)
            }
            hir::ExprKind::ObjectGet { base, key } => {
                let b = self.lower_expr(*base)?;
                let k = self.lower_expr(*key)?;
                let t = self.fresh_temp();
                self.emit_line(&format!("{t} = a2x_obj_get({b}, {k})"));
                Ok(t)
            }
            hir::ExprKind::ObjectSet { base, key, value } => {
                let b = self.lower_expr(*base)?;
                let k = self.lower_expr(*key)?;
                let v = self.lower_expr(*value)?;
                self.emit_line(&format!("a2x_obj_set({b}, {k}, {v})"));
                Ok("None".to_string())
            }
            other => Err(A2xReject::unsupported_expr(format!(
                "Python lowering does not serve expression `{other:?}` in {:?}",
                self.family
            ))),
        }
    }

    fn lower_num_bin(
        &self,
        op: hir::NumOpKind,
        ty: hir::BuiltinType,
        l: &str,
        r: &str,
    ) -> Result<String, A2xReject> {
        use hir::NumOpKind as K;
        let is_float = matches!(ty, hir::BuiltinType::F32 | hir::BuiltinType::F64);
        // PLAN-1129: an f32 result is rounded at EVERY step (the rule the
        // TypeScript target already keeps). Python floats are doubles, so
        // without this an `f32`-typed value would silently carry double
        // precision and reach a Python call as a number Auto never held.
        let round = |expr: String| {
            if ty == hir::BuiltinType::F32 {
                format!("a2x_f32_round({expr})")
            } else {
                expr
            }
        };
        match (op, is_float) {
            (K::Add, true) => Ok(round(format!("({l} + {r})"))),
            (K::Sub, true) => Ok(round(format!("({l} - {r})"))),
            (K::Mul, true) => Ok(round(format!("({l} * {r})"))),
            (K::Div, true) => Ok(round(format!("a2x_fdiv({l}, {r})"))),
            (K::Lt, _) => Ok(format!("({l} < {r})")),
            (K::Le, _) => Ok(format!("({l} <= {r})")),
            (K::Gt, _) => Ok(format!("({l} > {r})")),
            (K::Ge, _) => Ok(format!("({l} >= {r})")),
            (K::Eq, _) => Ok(format!("({l} == {r})")),
            (K::Ne, _) => Ok(format!("({l} != {r})")),
            (K::Add, false) => self.checked_int_expr(ty, &format!("({l} + {r})")),
            (K::Sub, false) => self.checked_int_expr(ty, &format!("({l} - {r})")),
            (K::Mul, false) => self.checked_int_expr(ty, &format!("({l} * {r})")),
            (K::Div, false) => self.checked_int_expr(ty, &format!("a2x_c_trunc_div({l}, {r})")),
            (K::Rem, false) => self.checked_int_expr(ty, &format!("a2x_c_trunc_rem({l}, {r})")),
            (K::And, false) => self.checked_int_expr(ty, &format!("({l} & {r})")),
            (K::Or, false) => self.checked_int_expr(ty, &format!("({l} | {r})")),
            (K::Xor, false) => self.checked_int_expr(ty, &format!("({l} ^ {r})")),
            (K::Shl, false) => self.shift_int_expr(ty, l, r, true),
            (K::Shr, false) => self.shift_int_expr(ty, l, r, false),
            other => Err(A2xReject::unsupported_op(format!(
                "numeric op {other:?} on {ty:?}"
            ))),
        }
    }

    fn checked_int_expr(&self, ty: hir::BuiltinType, expr: &str) -> Result<String, A2xReject> {
        let (lo, hi) = int_bounds(ty)?;
        Ok(format!("a2x_check_range({expr}, {lo}, {hi})"))
    }

    fn shift_int_expr(
        &self,
        ty: hir::BuiltinType,
        l: &str,
        r: &str,
        left: bool,
    ) -> Result<String, A2xReject> {
        let width = match ty {
            hir::BuiltinType::I8 | hir::BuiltinType::U8 => 8,
            hir::BuiltinType::I32 | hir::BuiltinType::U32 => 32,
            hir::BuiltinType::I64 | hir::BuiltinType::U64 => 64,
            _ => return Err(A2xReject::unsupported_type("shift requires integer type")),
        };
        let fn_name = if left { "a2x_shl" } else { "a2x_shr" };
        let (lo, hi) = int_bounds(ty)?;
        Ok(format!(
            "a2x_check_range({fn_name}({l}, {r}, {width}), {lo}, {hi})"
        ))
    }

    fn lower_call(
        &mut self,
        target_id: usize,
        eval_args: &[hir::ExprId],
        bindings: &[hir::CallBinding],
        call_ty: Ty,
    ) -> Result<String, A2xReject> {
        // Source-order evaluation first: evaluate all arguments into temps before placement.
        let mut slots = Vec::with_capacity(eval_args.len());
        for &arg in eval_args {
            slots.push(self.lower_expr(arg)?);
        }

        if let Some(port_id) = self.resolve_stdlib_port_id(target_id) {
            return self.emit_port_call(&port_id, &slots, bindings);
        }
        // PLAN-1041: a platform-operation intrinsic maps to its runtime
        // port by symbol (auto.platform.io.write_some_slice.v1 ->
        // io.write_some_slice); deterministic negative codes, never traps.
        if let Some(sym) = self.view.platform_symbol(target_id) {
            let port_id = platform_port_id(sym)?;
            return self.emit_port_call(&port_id, &slots, bindings);
        }
        // PLAN-1169: a module-scope global accessor is a read/write of the
        // module-level cell (admitted only with the binder's facts plan).
        if let Some((sym, is_set)) = self.view.global_accessor(target_id) {
            let name = global_py_name(sym);
            let global_ty = self
                .view
                .globals_model()?
                .into_iter()
                .find(|g| g.symbol == sym)
                .map(|g| g.ty);
            if is_set {
                let value = eval_args.first().copied().ok_or_else(|| {
                    A2xReject::new(
                        "a2x.internal",
                        "module.global.set call without exactly one argument",
                    )
                })?;
                if eval_args.len() != 1 {
                    return Err(A2xReject::new(
                        "a2x.internal",
                        "module.global.set call without exactly one argument",
                    ));
                }
                // the argument was already evaluated in source order (never twice)
                let slot = slots[0].clone();
                let v = if matches!(global_ty, Some(Ty::StrOwned))
                    && matches!(
                        self.facts.body.exprs[value.0 as usize].kind,
                        hir::ExprKind::StrLit { .. }
                    ) {
                    format!("a2x_str_from_lit({slot})")
                } else {
                    slot
                };
                self.emit_line(&format!("{name} = {v}"));
                // the setter yields 0 (the compute lane's shape)
                return Ok("0".to_string());
            }
            if !slots.is_empty() {
                return Err(A2xReject::new(
                    "a2x.internal",
                    "module.global.get call carries arguments",
                ));
            }
            // a read hands out an OWNED value: text and lists clone, a
            // record passes as the shared aggregate
            let cell = self.fresh_temp();
            self.emit_line(&format!("{cell} = a2x_global_read({name})"));
            let t = self.fresh_temp();
            self.emit_line(&format!(
                "{t} = {}",
                self.owned_global_read(&cell, global_ty)?
            ));
            return Ok(t);
        }
        // PLAN-1169: `move` out of a module global — the take hands out an
        // owned value and marks the cell; the read side of a moved global
        // traps (AV: `av.trap.global-moved`).
        if let Some(sym) = self.view.global_take(target_id) {
            if !slots.is_empty() {
                return Err(A2xReject::new(
                    "a2x.internal",
                    "module.global.take call carries arguments",
                ));
            }
            let name = global_py_name(sym);
            let global_ty = self
                .view
                .globals_model()?
                .into_iter()
                .find(|g| g.symbol == sym)
                .map(|g| g.ty);
            let cell = self.fresh_temp();
            self.emit_line(&format!("{cell} = a2x_global_read({name})"));
            self.emit_line(&format!("{name} = A2X_GLOBAL_MOVED"));
            let t = self.fresh_temp();
            self.emit_line(&format!(
                "{t} = {}",
                self.owned_global_read(&cell, global_ty)?
            ));
            return Ok(t);
        }
        // PLAN-1169: the checked text-scan intrinsics (the assembled
        // stdlib's text helpers) map to the runtime's scalar-index helpers;
        // text operands pass as views (owned or borrowed alike).
        if let Some(sym) = self.view.text_scan_symbol(target_id) {
            let helper = match sym {
                "__ace_text_find" => "a2x_str_find",
                "__ace_text_trim" => "a2x_str_trim",
                "__ace_text_trim_len" => "a2x_str_trim_len",
                "__ace_text_lower" => "a2x_str_lower",
                _ => "a2x_str_upper",
            };
            let t = self.fresh_temp();
            self.emit_line(&format!("{t} = {helper}({})", slots.join(", ")));
            return Ok(t);
        }
        // PLAN-1169: a scheduler-surface intrinsic maps to the appended
        // scheduler runtime (call shape for call shape the A2R lane's own).
        if let Some(sym) = self.view.sched_symbol(target_id) {
            // (the console print spellings are sched symbols too; they take
            // the language console lanes right below)
            if self.lang_channel && console_print_helper(sym).is_none() {
                return self.lower_sched_call(sym, target_id, call_ty, eval_args, &slots);
            }
        }
        // PLAN-1107 T-03: the language console print lanes
        // (`auto.console.print|eprint.<ty>.v1`, shared with every other
        // target's console) lower to the runtime's formatting helpers.
        if let Some(sym) = self.view.sched_symbol(target_id) {
            if let Some(helper) = console_print_helper(sym) {
                if slots.len() != 1 {
                    return Err(A2xReject::new(
                        "a2x.internal",
                        format!("console lane `{sym}` carries one value argument"),
                    ));
                }
                let t = self.fresh_temp();
                self.emit_line(&format!("{t} = {helper}({})", slots[0]));
                return Ok(t);
            }
        }

        // PLAN-967 (A2PY ctypes leg): a foreign callee bridges through
        // the generated ctypes wrapper.
        if let Some(decl) = self.view.foreign_by_def(target_id) {
            let lanes: Vec<ace_foreign_contract::ResKind> = decl
                .resource()
                .map(|r| r.params.clone())
                .unwrap_or_default();
            let mut placed = Vec::new();
            for (arg, lane) in eval_args.iter().zip(lanes.iter()) {
                let s = self.lower_expr(*arg)?;
                if matches!(lane, ace_foreign_contract::ResKind::ViewText) {
                    // ctypes c_char_p takes the BYTES of the view
                    placed.push(format!("{s}"));
                } else {
                    placed.push(s);
                }
            }
            let t = self.fresh_temp();
            self.emit_line(&format!(
                "{t} = a2x_foreign_{}({})",
                decl.name,
                placed.join(", ")
            ));
            return Ok(t);
        }

        // An authorized trace intrinsic is a zero-argument fallible call.
        if let Some(sym) = self.view.trace_symbol(target_id) {
            if !eval_args.is_empty() {
                return Err(A2xReject::new(
                    "a2x.internal",
                    "trace intrinsic call carries arguments",
                ));
            }
            let func = match sym {
                "hir.test.mark_a" => "a2x_mark_a",
                _ => "a2x_mark_b",
            };
            let t = self.fresh_temp();
            self.emit_line(&format!("{t} = {func}()"));
            return Ok(t);
        }

        let (py_target, target_params) = if let Some(target_fn) = self.view.fn_by_def(target_id) {
            (py_name_of(target_fn), target_fn.params.clone())
        } else if let Some(ext) = self.view.external_by_def(target_id) {
            let n = match ext.kind {
                FnKind::Free => py_fn_name(&ext.source_name),
                FnKind::Method { .. } => py_method_name(&ext.source_name),
            };
            let params = ext
                .params
                .iter()
                .map(|ty| ParamFacts {
                    name: String::new(),
                    ty: *ty,
                    mode: hir::ParamMode::View,
                })
                .collect();
            (n, params)
        } else {
            return Err(A2xReject::unsupported_expr(format!(
                "call target def #{target_id} (`{}`) is not an admitted Python function",
                self.view.def_name_for_diagnostic(target_id).unwrap_or("?")
            )));
        };

        let placed = place_args(&slots, bindings, target_params.len())?;
        let t = self.fresh_temp();
        self.emit_line(&format!("{t} = {py_target}({})", placed.join(", ")));
        Ok(t)
    }

    /// PLAN-1169: lower one scheduler-surface intrinsic onto the appended
    /// scheduler runtime. The call shapes mirror the A2R lane's own
    /// lowering; the adapters are inline lambdas over the same value
    /// wrap/unwrap helpers.
    #[allow(clippy::too_many_arguments)]
    fn lower_sched_call(
        &mut self,
        symbol: &str,
        def_id: usize,
        ty: Ty,
        eval_args: &[hir::ExprId],
        slots: &[String],
    ) -> Result<String, A2xReject> {
        let Some(Ok((sig_params, _sig_result))) = self.view.sched_sig_types(def_id) else {
            return Err(A2xReject::new(
                "a2x.internal",
                format!("scheduler intrinsic `{symbol}` lacks its fn-type seam"),
            ));
        };
        // A message operand enters the mailbox as a scheduler value.
        let wrap_val = |slot: &str, t: &Ty| -> String {
            match t {
                Ty::Bool => format!("a2x_v_b({slot})"),
                Ty::Str | Ty::StrOwned => format!("a2x_v_s({slot})"),
                Ty::Unit => format!("a2x_v_unit({slot})"),
                // an enum message crosses as the variant value itself (the
                // handler's `is` pattern reads its tag and payload)
                Ty::Variant(_) => slot.to_string(),
                Ty::I64 | Ty::U64 | Ty::U32 | Ty::I8 | Ty::U8 => format!("a2x_v_i64({slot})"),
                _ => format!("a2x_v_i({slot})"),
            }
        };
        // A delivered scheduler value leaves as the declared type.
        let unwrap_val = |expr: String, t: &Ty| -> String {
            match t {
                Ty::Bool => format!("a2x_un_b({expr})"),
                Ty::Str | Ty::StrOwned => format!("a2x_un_s({expr})"),
                Ty::Unit => format!("a2x_un_unit({expr})"),
                Ty::Variant(_) => expr,
                Ty::I64 | Ty::U64 | Ty::U32 | Ty::I8 | Ty::U8 => {
                    format!("a2x_un_i64({expr})")
                }
                _ => format!("a2x_un_i({expr})"),
            }
        };
        let rest = symbol.strip_prefix("__sched_").unwrap_or(symbol);
        let call = if rest == "sleep" || rest == "stop" {
            format!("a2x_sched_{rest}({})", slots.join(", "))
        } else if rest.starts_with("send_") {
            format!(
                "a2x_sched_send({}, {})",
                slots[0],
                wrap_val(&slots[1], &sig_params[1])
            )
        } else if rest.starts_with("ask_") {
            format!(
                "a2x_sched_ask({}, {})",
                slots[0],
                wrap_val(&slots[1], &sig_params[1])
            )
        } else if rest.starts_with("reply_") {
            format!("a2x_sched_reply({})", wrap_val(&slots[0], &sig_params[0]))
        } else if rest.starts_with("await_deferred_") {
            // checked BEFORE the plain `await_` prefix (sign discriminates)
            unwrap_val(format!("a2x_sched_await_any({})", slots[0]), &ty)
        } else if rest.starts_with("await_") {
            unwrap_val(format!("a2x_sched_await({})", slots[0]), &ty)
        } else if rest.starts_with("recv_") {
            unwrap_val("a2x_sched_recv()".to_string(), &ty)
        } else if rest.starts_with("port_") {
            let port = "a2x_sched_port()";
            if matches!(ty, Ty::Bool) {
                format!("bool({port})")
            } else {
                port.to_string()
            }
        } else if rest.starts_with("stopping_") {
            "a2x_sched_stopping()".to_string()
        } else if let Some(task) = rest
            .strip_prefix("singleton_")
            .or_else(|| rest.strip_prefix("spawn_"))
        {
            let singleton = rest.starts_with("singleton_");
            // the task driver takes the field initializers as its own parameters
            let mut driver_args = Vec::new();
            for k in 2..eval_args.len() {
                driver_args.push(unwrap_val(format!("a[{}]", k - 2), &sig_params[k]));
            }
            let driver = format!(
                "{}({})",
                py_fn_name(&format!("__task_{task}")),
                driver_args.join(", ")
            );
            let mut vals = Vec::new();
            for k in 2..slots.len() {
                vals.push(wrap_val(&slots[k], &sig_params[k]));
            }
            if singleton {
                let name = match &self.facts.body.exprs[eval_args[0].0 as usize].kind {
                    hir::ExprKind::StrLit { value } => py_text_arg(value),
                    _ => format!("a2x_py_text({})", slots[0]),
                };
                format!(
                    "a2x_sched_singleton({name}, {}, [{}], lambda a: {driver})",
                    slots[1],
                    vals.join(", ")
                )
            } else {
                format!(
                    "a2x_sched_spawn({}, [{}], lambda a: {driver})",
                    slots[1],
                    vals.join(", ")
                )
            }
        } else if let Some(tail) = rest.strip_prefix("go_") {
            let name = tail.split_once('_').map(|(_, n)| n).unwrap_or("");
            let callee = self
                .view
                .functions()
                .iter()
                .find(|f| f.name == format!("__go_{name}") || f.source_name == name)
                .map(|f| py_fn_name(f.source_name))
                .unwrap_or_else(|| py_fn_name(name));
            let mut vals = Vec::new();
            let mut driver_args = Vec::new();
            for k in 1..slots.len() {
                vals.push(wrap_val(&slots[k], &sig_params[k]));
                driver_args.push(unwrap_val(format!("a[{}]", k - 1), &sig_params[k]));
            }
            format!(
                "a2x_sched_go([{}], lambda a: {callee}({}))",
                vals.join(", "),
                driver_args.join(", ")
            )
        } else if rest.starts_with("future_") {
            // an async block's lazy future: the zero-argument thunk is a
            // literal closure; its captures ride the adapter's env
            let Some(thunk) = self.facts.body.exprs.get(eval_args[0].0 as usize) else {
                return Err(A2xReject::new(
                    "a2x.internal",
                    "future thunk expr out of range",
                ));
            };
            let hir::ExprKind::CreateClosure { callee, captures } = &thunk.kind else {
                return Err(A2xReject::unsupported_expr(format!(
                    "`{symbol}` requires a literal async body"
                )));
            };
            let f = self
                .view
                .fn_by_def(callee.0 as usize)
                .ok_or_else(|| A2xReject::new("a2x.internal", "future thunk def not in view"))?;
            let mut env_vals = Vec::new();
            let mut thunk_args = Vec::new();
            for (k, c) in captures.iter().enumerate() {
                let cty = self
                    .facts
                    .body
                    .locals
                    .get(c.local.0 as usize)
                    .and_then(|l| self.view.resolve_use_ty(l.ty).ok())
                    .unwrap_or(Ty::Unit);
                match c.mode {
                    hir::CaptureMode::Move => {
                        // the env takes the value: an owned local dies here
                        // (a Copy scalar written inside the body is a
                        // private copy — the source binding stays live)
                        if !is_cell_scalar(cty) {
                            self.owned_locals.remove(&c.local.0);
                        }
                    }
                    hir::CaptureMode::Borrow => match cty {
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
                                "borrow capture of `{}` in an async body awaits the closure-env unit",
                                other.as_str()
                            )));
                        }
                    },
                    hir::CaptureMode::Shared => {
                        return Err(A2xReject::unsupported_op(
                            "shared (var-cell write-through) captures in an async body await the closure-env unit",
                        ));
                    }
                }
                let span = (
                    self.facts.body.exprs[eval_args[0].0 as usize].span.start as u32,
                    self.facts.body.exprs[eval_args[0].0 as usize].span.end as u32,
                );
                let source = self.read_local(c.local.0, span)?;
                env_vals.push(wrap_val(&source, &cty));
                thunk_args.push(unwrap_val(format!("a[{k}]"), &cty));
            }
            let result_wrap = match f.result {
                Ty::I32 => "a2x_v_i",
                Ty::Bool => "a2x_v_b",
                Ty::Str | Ty::StrOwned => "a2x_v_s",
                Ty::Unit => "a2x_v_unit",
                // the 64-bit-typed integer results ride the mailbox's int
                // lane (the same narrowing the A2R lane's `a2x_v_i64` does)
                Ty::I64 | Ty::U64 | Ty::U32 | Ty::I8 | Ty::U8 => "a2x_v_i64",
                other => {
                    return Err(A2xReject::unsupported_type(format!(
                        "an async body returning `{}` is outside the scheduler value domain",
                        other.as_str()
                    )));
                }
            };
            format!(
                "a2x_sched_future_lazy(lambda a: {result_wrap}({}({})), [{}])",
                py_fn_name(f.source_name),
                thunk_args.join(", "),
                env_vals.join(", ")
            )
        } else if rest == "detach" {
            format!("a2x_sched_detach({})", slots[0])
        } else {
            return Err(A2xReject::unsupported_expr(format!(
                "scheduler intrinsic `{symbol}` is outside the a2py support domain"
            )));
        };
        let t = self.fresh_temp();
        self.emit_line(&format!("{t} = {call}"));
        Ok(t)
    }

    /// Emit an `a2x_port_call` for a resolved port id (shared by the
    /// stdlib-port path and the PLAN-1041 platform-intrinsic path).
    fn emit_port_call(
        &mut self,
        port_id: &str,
        slots: &[String],
        bindings: &[hir::CallBinding],
    ) -> Result<String, A2xReject> {
        let catalog = default_stdlib_port_catalog(PY_RUNTIME_VERSION);
        let spec = catalog
            .ports
            .iter()
            .find(|p| p.operation_id == port_id)
            .ok_or_else(|| A2xReject::new("a2py.port", format!("missing port `{port_id}`")))?;
        let modes: Vec<String> = spec
            .params
            .iter()
            .map(|p| format!("'{}'", p.direction.as_str()))
            .collect();
        let modes_tuple = if modes.len() == 1 {
            format!("({},)", modes[0])
        } else {
            format!("({})", modes.join(", "))
        };
        let arg_list = place_args(slots, bindings, slots.len())?;
        let extra = if arg_list.is_empty() {
            String::new()
        } else {
            format!(", {}", arg_list.join(", "))
        };
        let t = self.fresh_temp();
        let semver = spec.semantic_version;
        self.emit_line(&format!(
            "{t} = a2x_port_call('{port_id}', {semver}, {modes_tuple}, f'{{A2X_PY_RUNTIME_VERSION}}@{{A2X_PY_RUNTIME_BODY_SHA256}}'{extra})"
        ));
        Ok(t)
    }

    fn resolve_stdlib_port_id(&self, target_id: usize) -> Option<String> {
        let name = if let Some(ext) = self.view.external_by_def(target_id) {
            ext.source_name.as_str()
        } else {
            return None;
        };
        let normalized = name.replace("::", ".");
        let catalog = default_stdlib_port_catalog(PY_RUNTIME_VERSION);
        let canonical: BTreeSet<&str> = catalog.ports.iter().map(|p| p.operation_id).collect();
        if canonical.contains(normalized.as_str()) {
            return Some(normalized);
        }
        if let Some(stripped) = normalized.strip_prefix("std.") {
            if canonical.contains(stripped) {
                return Some(stripped.to_string());
            }
        }
        match normalized.as_str() {
            "std.text.byte_len" | "text.byte_len" => Some("text.byte_length".to_string()),
            "std.text.owned" | "text.owned" => Some("text.clone".to_string()),
            "std.math.square" | "math.square" => Some("math.private_square".to_string()),
            "std.math.cube" | "math.cube" => Some("math.private_cube".to_string()),
            "std.console.say" | "console.say" | "say" => Some("console.say".to_string()),
            "std.io.read_line" | "io.read_line" => Some("io.read_line".to_string()),
            "std.io.read_line_opt" | "io.read_line_opt" => Some("io.read_line_opt".to_string()),
            _ => None,
        }
    }
}

/// PLAN-1041: map a platform-operation symbol to its runtime port id
/// (`auto.platform.io.write_some_slice.v1` -> `io.write_some_slice`).
/// Unknown platform symbols are named rejects, never silent fallbacks.
pub(crate) fn platform_port_id(symbol: &str) -> Result<String, A2xReject> {
    let tail = symbol.strip_prefix("auto.platform.").ok_or_else(|| {
        A2xReject::new("a2x.internal", format!("not a platform symbol: {symbol}"))
    })?;
    let op = tail.strip_suffix(".v1").unwrap_or(tail);
    let port = match op {
        "io.stdout" => "io.stdout",
        "io.stderr" => "io.stderr",
        "io.stdin" => "io.stdin",
        "io.stdin_read_some" => "io.stdin_read_some",
        "io.console_kind" => "io.console_kind",
        "io.write_some" => "io.write_some",
        "io.write_some_slice" => "io.write_some_slice",
        "io.console_write16" => "io.console_write16",
        "io.last_error" => "io.last_error",
        "mem.alloc" => "mem.alloc",
        // PLAN-1147 T-04: the region length of a mem handle.
        "mem.logical_len" => "mem.logical_len",
        // PLAN-1147 T-05: TCP ports (host is a text parameter; see ports.rs).
        "net.tcp_connect" => "net.tcp_connect",
        "net.tcp_write_some" => "net.tcp_write_some",
        "net.tcp_write_region" => "net.tcp_write_region",
        "net.tcp_read_into" => "net.tcp_read_into",
        "net.tcp_read_into_deadline" => "net.tcp_read_into_deadline",
        "net.tcp_write_region_deadline" => "net.tcp_write_region_deadline",
        "net.tcp_close" => "net.tcp_close",
        "net.tcp_listen" => "net.tcp_listen",
        "net.tcp_local_port" => "net.tcp_local_port",
        "net.tcp_accept" => "net.tcp_accept",
        "net.tcp_listener_close" => "net.tcp_listener_close",
        "net.poll_ready" => "net.poll_ready",
        "net.tls_connect" => "net.tls_connect",
        "net.tls_write_region_deadline" => "net.tls_write_region_deadline",
        "net.tls_read_into_deadline" => "net.tls_read_into_deadline",
        "net.tls_cancel" => "net.tls_cancel",
        "net.tls_close" => "net.tls_close",
        // PLAN-1147 T-07 + PLAN-1180 T-03: publish, deadline I/O, staging register.
        "file.publish_w16" => "file.publish_w16",
        "file.read_some_deadline" => "file.read_some_deadline",
        "file.write_some_deadline" => "file.write_some_deadline",
        "file.stage_register_w16" => "file.stage_register_w16",
        // PLAN-1147 T-06: the transfer budget.
        "transfer.begin" => "transfer.begin",
        "transfer.end" => "transfer.end",
        "transfer.stat" => "transfer.stat",
        "mem.write_u8" => "mem.write_u8",
        "mem.read_u8" => "mem.read_u8",
        "mem.free" => "mem.free",
        // PLAN-1147 T-03: byte-buffer state / generation-checked ranges.
        "mem.buf_stat" => "mem.buf_stat",
        "mem.buf_set_len" => "mem.buf_set_len",
        "mem.buf_set_pos" => "mem.buf_set_pos",
        "mem.buf_epoch" => "mem.buf_epoch",
        "mem.buf_reset" => "mem.buf_reset",
        "mem.view_check" => "mem.view_check",
        "mem.view_read_u8" => "mem.view_read_u8",
        "mem.view_write_u8" => "mem.view_write_u8",
        // PLAN-973 system-resource families (python target runtime)
        "file.open_w16" => "file.open_w16",
        "file.open_bytes" => "file.open_bytes",
        "file.read_some" => "file.read_some",
        "file.write_some" => "file.write_some",
        "file.seek" => "file.seek",
        "file.tell" => "file.tell",
        "file.hi" => "file.hi",
        "file.size" => "file.size",
        "file.mtime_ms" => "file.mtime_ms",
        "file.flush" => "file.flush",
        "file.close" => "file.close",
        "file.path_attrs_w16" => "file.path_attrs_w16",
        "file.path_attrs_bytes" => "file.path_attrs_bytes",
        "file.delete_w16" => "file.delete_w16",
        "file.delete_bytes" => "file.delete_bytes",
        "file.dir_create_w16" => "file.dir_create_w16",
        "file.dir_create_bytes" => "file.dir_create_bytes",
        "file.dir_delete_w16" => "file.dir_delete_w16",
        "file.dir_delete_bytes" => "file.dir_delete_bytes",
        "file.replace_w16" => "file.replace_w16",
        "file.replace_bytes" => "file.replace_bytes",
        "file.canonical_w16" => "file.canonical_w16",
        "file.canonical_bytes" => "file.canonical_bytes",
        "file.dir_open_w16" => "file.dir_open_w16",
        "file.dir_next_w16" => "file.dir_next_w16",
        "file.dir_close" => "file.dir_close",
        "file.dir_open_bytes" => "file.dir_open_bytes",
        "file.dir_fill_bytes" => "file.dir_fill_bytes",
        "env.get_w16" => "env.get_w16",
        "env.set_w16" => "env.set_w16",
        "env.remove_w16" => "env.remove_w16",
        "env.get_bytes" => "env.get_bytes",
        "clock.unix_ms" => "clock.unix_ms",
        "clock.mono_ms" => "clock.mono_ms",
        "clock.hi" => "clock.hi",
        "clock.sleep_ms" => "clock.sleep_ms",
        "entropy.rand_fill" => "entropy.rand_fill",
        "process.spawn_w16" => "process.spawn_w16",
        "process.spawn_bytes" => "process.spawn_bytes",
        "process.spawn_in_dir_w16" => "process.spawn_in_dir_w16",
        "process.spawn_in_dir_bytes" => "process.spawn_in_dir_bytes",
        "process.pipe_read" => "process.pipe_read",
        "process.wait" => "process.wait",
        "process.release" => "process.release",
        "process.exit" => "process.exit",
        "process.cmdline_w16" => "process.cmdline_w16",
        "process.run_argv_w16" => "process.run_argv_w16",
        "process.cmdline_fill_bytes" => "process.cmdline_fill_bytes",
        "process.cwd_w16" => "process.cwd_w16",
        "process.cwd_bytes" => "process.cwd_bytes",
        "process.chdir_w16" => "process.chdir_w16",
        "process.chdir_bytes" => "process.chdir_bytes",
        "process.spawn_piped_w16" => "process.spawn_piped_w16",
        "process.spawn_piped_bytes" => "process.spawn_piped_bytes",
        "process.pipe_write" => "process.pipe_write",
        "process.pipe_close" => "process.pipe_close",
        "process.try_wait" => "process.try_wait",
        "process.kill" => "process.kill",
        "signal.install" => "signal.install",
        "signal.poll" => "signal.poll",
        "signal.raise_self" => "signal.raise_self",
        "tty.is_tty" => "tty.is_tty",
        "tty.size" => "tty.size",
        "tty.set_raw" => "tty.set_raw",
        // PLAN-1255 T-02: remaining 47 ops for 157/157 PLATFORM_SOURCE_OPS parity.
        "mem.page_size" => "mem.page_size",
        "mem.alloc_granularity" => "mem.alloc_granularity",
        "mem.mapped_len" => "mem.mapped_len",
        "mem.borrow" => "mem.borrow",
        "mem.unborrow" => "mem.unborrow",
        "probe.openat" => "probe.openat",
        "probe.write_fd" => "probe.write_fd",
        "probe.close" => "probe.close",
        "thread.query" => "thread.query",
        "thread.park_timeout" => "thread.park_timeout",
        "thread.unpark" => "thread.unpark",
        "thread.spawn_work" => "thread.spawn_work",
        "thread.join" => "thread.join",
        "thread.is_finished" => "thread.is_finished",
        "thread.release" => "thread.release",
        "atomic.new" => "atomic.new",
        "atomic.load" => "atomic.load",
        "atomic.store" => "atomic.store",
        "atomic.swap" => "atomic.swap",
        "atomic.cas" => "atomic.cas",
        "atomic.fetch_add" => "atomic.fetch_add",
        "atomic.wait" => "atomic.wait",
        "atomic.wake" => "atomic.wake",
        "atomic.release" => "atomic.release",
        "net.udp_bind" => "net.udp_bind",
        "net.udp_send_to" => "net.udp_send_to",
        "net.udp_recv_from" => "net.udp_recv_from",
        "net.udp_ctrl" => "net.udp_ctrl",
        "net.ipc_open" => "net.ipc_open",
        "net.ipc_accept" => "net.ipc_accept",
        "net.ipc_io" => "net.ipc_io",
        "net.dns_resolve" => "net.dns_resolve",
        "net.sock_opt" => "net.sock_opt",
        "net.tls_srv_open" => "net.tls_srv_open",
        "net.tls_srv_io" => "net.tls_srv_io",
        "file.link_op" => "file.link_op",
        "file.attr_op" => "file.attr_op",
        "file.lock_op" => "file.lock_op",
        "file.mmap_open" => "file.mmap_open",
        "file.mmap_ctrl" => "file.mmap_ctrl",
        "file.watch_op" => "file.watch_op",
        "sys.info_str" => "sys.info_str",
        "sys.info_i32" => "sys.info_i32",
        "dl.open" => "dl.open",
        "dl.sym" => "dl.sym",
        "dl.call" => "dl.call",
        "dl.close" => "dl.close",
        "sqlite.open" => "sqlite.open",
        "sqlite.close" => "sqlite.close",
        "sqlite.exec" => "sqlite.exec",
        "sqlite.prepare" => "sqlite.prepare",
        "sqlite.bind_int" => "sqlite.bind_int",
        "sqlite.bind_text" => "sqlite.bind_text",
        "sqlite.bind_null" => "sqlite.bind_null",
        "sqlite.step" => "sqlite.step",
        "sqlite.column_count" => "sqlite.column_count",
        "sqlite.column_type" => "sqlite.column_type",
        "sqlite.column_int" => "sqlite.column_int",
        "sqlite.column_text_into" => "sqlite.column_text_into",
        "sqlite.reset" => "sqlite.reset",
        "sqlite.finalize" => "sqlite.finalize",
        "sqlite.last_error_into" => "sqlite.last_error_into",
        other => {
            return Err(A2xReject::unsupported_expr(format!(
                "platform operation `{other}` has no python port"
            )))
        }
    };
    Ok(port.to_string())
}

fn int_bounds(ty: hir::BuiltinType) -> Result<(&'static str, &'static str), A2xReject> {
    Ok(match ty {
        hir::BuiltinType::I8 => ("-128", "127"),
        hir::BuiltinType::I32 => ("-2147483648", "2147483647"),
        hir::BuiltinType::U8 => ("0", "255"),
        hir::BuiltinType::U32 => ("0", "4294967295"),
        hir::BuiltinType::I64 => ("-9223372036854775808", "9223372036854775807"),
        hir::BuiltinType::U64 => ("0", "18446744073709551615"),
        other => {
            return Err(A2xReject::unsupported_type(format!(
                "{other:?} has no checked integer bounds"
            )))
        }
    })
}

fn place_args(
    slots: &[String],
    bindings: &[hir::CallBinding],
    param_len: usize,
) -> Result<Vec<String>, A2xReject> {
    let mut placed: Vec<Option<String>> = vec![None; param_len];
    for b in bindings {
        let arg = slots
            .get(b.arg as usize)
            .cloned()
            .ok_or_else(|| A2xReject::new("a2x.internal", "binding arg index out of range"))?;
        let p = b.param as usize;
        if p >= param_len {
            return Err(A2xReject::new(
                "a2x.internal",
                "binding param index out of range",
            ));
        }
        placed[p] = Some(arg);
    }
    Ok(placed
        .into_iter()
        .map(|slot| slot.unwrap_or_else(|| "None".to_string()))
        .collect())
}
