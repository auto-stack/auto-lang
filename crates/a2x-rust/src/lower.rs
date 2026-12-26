//! Lower the shared semantic view to a typed Rust program (plan §2:
//! view → structured prepare → Rust provider).
//!
//! Correctness contracts this lowering is responsible for:
//!
//! * **Trap semantics** — every arithmetic op becomes an explicit checked
//!   helper returning `Result<_, AutoTrap>`; `?` propagates. No reliance on
//!   Rust overflow options (debug/release behave identically).
//! * **Source-order, single evaluation of call arguments** — `eval_args`
//!   (source order) are lowered first; every effectful (trap- or
//!   trace-capable) argument is pinned into a temporary `let` BEFORE the
//!   call, then placed per `bindings` (param ← arg). The target never
//!   re-guesses evaluation order from placement.
//! * **Short-circuit laziness** — `&&`/`||` lower to `if`-expressions whose
//!   RHS (including its own temporaries) lives inside the taken branch; an
//!   untaken RHS is never evaluated, temporaries and all.
//! * **Nearest-loop discipline** — Auto break/continue always target the
//!   innermost enclosing loop; the lowering asserts that on the explicit
//!   `LoopId` before emitting plain `break`/`continue`.
//! * **Hygiene** — locals render as `l{idx}_{name}`, functions as
//!   `fn_{name}` (free) / `mt_{Owner}_{name}` (methods), records as
//!   `Rec_{Name}` with `f_{field}` members, temporaries as `t{n}`; runtime
//!   helpers own the reserved `a2x_` prefix. User names can never hijack
//!   or collide.
//!
//! PLAN-902 (AX-B) additions, all behind the record/text/text-record
//! domains (the scalar/core paths keep byte-identical output):
//!
//! * **Nominal records** — `Rec_<Name>` structs, construction by the ctor
//!   binding map in source evaluation order, field-path reads/writes
//!   (value copies for Copy fields, no implicit clone of resource fields).
//! * **Param modes** — view/mut/move legalized per the frozen 881/774
//!   contract: view → shared borrow, mut → exclusive borrow (Rust enforces
//!   the caller-visible write-back and the same-root exclusivity), move →
//!   by-value transfer the callee cleans up.
//! * **Text resources** — owned `Str` maps to the runtime `A2xStr` with
//!   EXPLICIT cleanup exactly where the verifier's `BodyResourcePlan`
//!   schedules it (exit frees, replacement frees); plain Rust lexical Drop
//!   is never relied on. Temporary owned values free immediately after
//!   their single consumer (statement-anchored via pin draining).
//! * **Receiver discipline** — the receiver is `params[0]`; call sites
//!   evaluate it exactly once before explicit args (`eval_args` order).

use ace_a2x_core::{A2xReject, FnFacts, FnKind, SemanticView, Ty};
use ace_core::hir;
use ace_core::source::resolve::VT;
use ace_core::text_resources::BodyResourcePlan;
use std::collections::HashMap;

/// Comparison operators (infallible; operands carry their own `?`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CmpOp {
    Lt,
    Le,
    Gt,
    Ge,
    Eq,
    Ne,
}

impl CmpOp {
    fn rust_str(self) -> &'static str {
        match self {
            CmpOp::Lt => "<",
            CmpOp::Le => "<=",
            CmpOp::Gt => ">",
            CmpOp::Ge => ">=",
            CmpOp::Eq => "==",
            CmpOp::Ne => "!=",
        }
    }
}

/// One emitted Rust statement.
#[derive(Clone, Debug)]
pub enum RStmt {
    Let {
        name: String,
        ty: Ty,
        mutable: bool,
        init: RExpr,
    },
    Assign {
        name: String,
        value: RExpr,
    },
    /// Assign to a field path rooted at a local (PLAN-902): `l0_x.f_a = v`.
    AssignField {
        name: String,
        path: Vec<String>,
        value: RExpr,
    },
    /// Explicit free of an owned buffer at a plan-scheduled point
    /// (PLAN-902): `a2x_str_free(&mut l0_a);` or, for a resource record's
    /// Str field, `a2x_str_free(&mut l1_w.f_inner);` — never lexical Drop.
    Free {
        name: String,
        path: Vec<String>,
    },
    If {
        cond: RExpr,
        then: Vec<RStmt>,
        els: Option<Vec<RStmt>>,
    },
    Loop {
        body: Vec<RStmt>,
    },
    LabeledLoop {
        label: String,
        body: Vec<RStmt>,
    },
    Break,
    LabeledBreak {
        label: String,
    },
    Continue,
    Return {
        value: RExpr,
    },
    // ---- PLAN-904 collections surface (never produced for 902/scalar) ----
    /// Free one named owned slot via the explicit helper call (never
    /// lexical Drop): `call(&mut name);`
    FreeSlot {
        name: String,
        call: String,
    },
    /// Typed let with a raw Rust type string (collections temps and
    /// locals whose types render through the view's list/variant names).
    CollLet {
        name: String,
        ty_str: String,
        mutable: bool,
        init: RExpr,
    },
    /// Evaluate an effectful expression and discard its unit result
    /// (`xs.push(v)` statement form).
    EvalExpr {
        expr: RExpr,
    },
    /// PLAN-968: a verbatim nested `fn` item (scheduler task driver
    /// adapters); rendered inline, hoisted by Rust's item semantics.
    RawFn {
        text: String,
    },
}

/// Statements + tail value of a lazily-evaluated short-circuit side. Used
/// only inside [`RExpr::AndSC`]/[`RExpr::OrSC`] so the RHS temporaries stay
/// inside the taken branch.
#[derive(Clone, Debug)]
pub struct RBlock {
    pub stmts: Vec<RStmt>,
    pub value: RExpr,
}

/// PLAN-1115 (T-02): the closure-literal payload (boxed inside
/// [`RExpr::ClosureLit`] to keep the enum at its frozen width).
#[derive(Clone, Debug)]
pub struct ClosureLitData {
    pub func: String,
    /// The literal's declared parameter list `(name, type text)`.
    pub params: Vec<(String, String)>,
    /// PLAN-1145 T-02: the arguments forwarded to the body fn — the capture
    /// arguments first (the body fn's leading capture params), then one
    /// mode-legalized argument per declared parameter. A `Str`-typed View
    /// parameter must be forwarded as `&str` (`.as_str()` on an owned
    /// value), a record/list View parameter as a borrow; forwarding the
    /// bare binding made the literal's owned parameter type disagree with
    /// the body signature (`expected &str, found A2xStr`).
    pub args: Vec<RExpr>,
}

/// PLAN-1115 (T-03): the protected-region intercept payload.
#[derive(Clone, Debug)]
pub struct WrapInterceptData {
    pub inner: RExpr,
    pub frees: Vec<(String, String)>,
    pub kind: String,
    pub msg: String,
    pub label: String,
}

/// One emitted Rust expression. Rendering (print.rs) appends `?` where a
/// fallible root is consumed as a value (`render_val`); nested fallible
/// operands are pinned into temporaries by the lowering, so call/checked
/// arguments are always side-effect-free here.
#[derive(Clone, Debug)]
pub enum RExpr {
    I32Lit(i32),
    BoolLit(bool),
    /// Borrowed UTF-8 literal (PLAN-902) — a `&'static str` view.
    StrLit(String),
    /// Unicode scalar literal (PLAN-902).
    CharLit(char),
    Local(String),
    /// PLAN-981（D-981-MODULE-GLOBAL-A2R）：读模块级 global 的 static
    /// （`static mut` 读——按值拷贝，unsafe 块内）。
    GlobalRead {
        name: String,
        /// PLAN-1074: a `str` cell read materializes an owned `A2xStr`
        /// (the caller's free schedule owns it).
        owned_clone: bool,
        /// A list cell read materializes a cloned `A2xList<E>`.
        list_clone: bool,
        /// PLAN-1103: a nominal-record global is read as a place
        /// (`&STATIC`) — field reads borrow it and a record value is never
        /// moved out of the static.
        record_read: bool,
    },
    /// PLAN-1103: an EXCLUSIVE place over a module global (a nested list
    /// element write through `_ag_*[i].push(...)`). Lives only in place
    /// position; the call mutates the static directly.
    GlobalPlace {
        name: String,
    },
    /// PLAN-981：写模块级 global 的 static 并产出 0（setter 合同：i32）。
    GlobalWrite {
        name: String,
        value: Box<RExpr>,
        /// PLAN-1074: a `str` cell: free the old buffer before the assignment.
        str_cell: bool,
        /// A list cell: free the old list before the assignment.
        list_cell: bool,
        /// The RHS is a borrowed `Str`; convert it to owned before storing.
        convert_from_borrowed: bool,
    },
    /// Checked arithmetic helper call (`a2x_add`/`a2x_sub`/`a2x_mul`/
    /// `a2x_neg`/`a2x_div`/`a2x_rem`) — fallible.
    Checked {
        func: &'static str,
        args: Vec<RExpr>,
    },
    Cmp {
        op: CmpOp,
        lhs: Box<RExpr>,
        rhs: Box<RExpr>,
    },
    Not(Box<RExpr>),
    /// Lazy `lhs && { rhs-block }` (renders as an if-expression).
    AndSC {
        lhs: Box<RExpr>,
        rhs: Box<RBlock>,
    },
    /// Lazy `lhs || { rhs-block }`.
    OrSC {
        lhs: Box<RExpr>,
        rhs: Box<RBlock>,
    },
    /// Call of a lowered user function — fallible.
    Call {
        func: String,
        args: Vec<RExpr>,
    },
    /// PLAN-972 (T-03): capture-free closure literal — `move |p: t, ...|
    /// func(p, ...)` over the closure body fn (fallible call deferred to
    /// the invocation). PLAN-1115 (T-02): the capture bindings (the body
    /// fn's LEADING arguments; Move = by-value transfer, Borrow =
    /// copy/view of the immutable source) ride the boxed payload — the
    /// enum must NOT grow (its width sizes the depth-guarded lowering
    /// recursion's debug frames; see `p10_rexpr_width_frozen`).
    ClosureLit(Box<ClosureLitData>),
    /// PLAN-972 (T-03): indirect call through a closure value — fallible.
    IndirectCall {
        func: Box<RExpr>,
        args: Vec<RExpr>,
    },
    /// PLAN-1115 (T-03): the protected-region error intercept — on a
    /// LangError the kind local takes 4, the message local takes the
    /// frame's stored error text and control breaks out of the protected
    /// loop (the catch arm reads both); any other trap propagates.
    /// Boxed to keep the enum at its frozen width.
    WrapIntercept(Box<WrapInterceptData>),

    /// Authorized trace intrinsic call — fallible, effectful.
    Trace {
        func: &'static str,
    },
    /// PLAN-1041: platform-operation runtime stub call — plain i32
    /// result (deterministic negative error codes, never a trap), but
    /// EFFECTFUL (OS write) so it pins like Trace.
    PlainCall {
        func: String,
        args: Vec<RExpr>,
    },
    /// AGE graphics host-table service call (fallible token).
    AgeHost(Box<AgeHostCall>),
    // ---- PLAN-902 record/text surface (never produced for scalar/core) ----
    /// Fallible typed text helper (`a2x_str_*`) — allocation/trap carrying.
    StrFn {
        func: String,
        args: Vec<RExpr>,
    },
    /// Full-byte equality/inequality of two text views (pure, no
    /// normalization).
    StrCmp {
        eq: bool,
        lhs: Box<RExpr>,
        rhs: Box<RExpr>,
    },
    /// Borrowed view of a text operand (`x.as_str()` for owned values; a
    /// plain pass-through rendering for already-borrowed operands).
    AsStr {
        val: Box<RExpr>,
        owned: bool,
    },
    /// Record construction: nominal struct with placed field values.
    RecCtor {
        record: String,
        fields: Vec<(String, RExpr)>,
    },
    /// Field-path read through a base place (`base.f_a.f_b`).
    FieldPath {
        base: Box<RExpr>,
        path: Vec<String>,
    },
    /// Shared borrow `&place` (view args, readonly receivers).
    Ref {
        inner: Box<RExpr>,
    },
    /// Exclusive borrow `&mut place` (mut args).
    RefMut {
        inner: Box<RExpr>,
    },
    /// `char` code point as i32 (pure widening).
    CharToI32 {
        inner: Box<RExpr>,
    },
    // ---- PLAN-904 collections surface (never produced for 902/scalar) ----
    /// A fallible operation with its VERIFIER-SCHEDULED error-path frees:
    /// renders as `match (inner) { Ok(v) => v, Err(e) => { frees; return
    /// Err(e) } }` — trap/cancel unwind cleans the frame exactly once.
    Wrap {
        inner: Box<RExpr>,
        frees: Vec<(String, String)>,
    },
    /// Collections runtime helper call (fallible; always under `Wrap`).
    CollCall {
        func: String,
        turbo: Option<String>,
        args: Vec<RExpr>,
    },
    /// `matches!(&root, Variant::Arm(_))` guard test (pure).
    VariantIs {
        variant: String,
        arm: String,
        payload: bool,
        root: Box<RExpr>,
    },
    /// Generated per-arm projection helper call `a2x_coll_take_V_A(root)`
    /// (fallible; under `Wrap`). Moving by value is the static single-
    /// move discipline; the helper's discriminant check is the runtime
    /// defense.
    VariantTake {
        helper: String,
        root: Box<RExpr>,
    },
    /// The unit value (collections Eval statements' discarded result).
    UnitExpr,
    /// Nominal variant construction `A2xv<Name>::<Arm>(payload)` (pure;
    /// the ctor charge precedes it as its own fallible statement).
    VariantCtorExpr {
        variant: String,
        arm: String,
        payload: Option<Box<RExpr>>,
    },
}

/// PLAN-1103: an AGE graphics host-table service call (HostAlgorithm lane).
#[derive(Clone, Debug)]
pub struct AgeHostCall {
    pub symbol: String,
    /// Checked parameter kinds ("i32"/"bool"/"f32"), in call order.
    pub params: Vec<&'static str>,
    pub args: Vec<RExpr>,
}

impl RExpr {
    /// True when this root returns `Result` and needs `?` at a value use.
    /// Trace marks return a plain i32 (frozen native contract) — they are
    /// EFFECTFUL but not fallible.
    pub fn is_fallible_root(&self) -> bool {
        matches!(
            self,
            RExpr::Checked { .. }
                | RExpr::Call { .. }
                | RExpr::StrFn { .. }
                | RExpr::IndirectCall { .. }
                | RExpr::AgeHost(_)
        )
    }

    /// True when the root must be pinned into a temporary before reuse
    /// (traps OR observable effects — single evaluation in source order).
    pub fn needs_pin(&self) -> bool {
        self.is_fallible_root() || matches!(self, RExpr::Trace { .. } | RExpr::PlainCall { .. })
    }

    /// Pretty operator tag for diagnostics/dumps.
    pub fn tag(&self) -> &'static str {
        match self {
            RExpr::I32Lit(_) => "i32",
            RExpr::BoolLit(_) => "bool",
            RExpr::StrLit(_) => "str",
            RExpr::CharLit(_) => "char",
            RExpr::Local(_) => "local",
            RExpr::GlobalRead { .. } => "global-read",
            RExpr::GlobalWrite { .. } => "global-write",
            RExpr::GlobalPlace { .. } => "global-place",
            RExpr::Checked { func, .. } => func,
            RExpr::Cmp { .. } => "cmp",
            RExpr::Not(_) => "not",
            RExpr::AndSC { .. } => "and",
            RExpr::OrSC { .. } => "or",
            RExpr::Call { .. } => "call",
            RExpr::PlainCall { .. } => "plain-call",
            RExpr::AgeHost(_) => "age-host",
            RExpr::Trace { func } => func,
            RExpr::StrFn { .. } => "str-fn",
            RExpr::StrCmp { .. } => "str-cmp",
            RExpr::AsStr { .. } => "as-str",
            RExpr::RecCtor { .. } => "ctor",
            RExpr::FieldPath { .. } => "field",
            RExpr::Ref { .. } => "ref",
            RExpr::RefMut { .. } => "ref-mut",
            RExpr::CharToI32 { .. } => "char-to-i32",
            RExpr::ClosureLit { .. } => "closure-lit",
            RExpr::IndirectCall { .. } => "indirect-call",
            RExpr::WrapIntercept(_) => "wrap-intercept",
            RExpr::Wrap { .. } => "wrap",
            RExpr::CollCall { .. } => "coll-call",
            RExpr::VariantIs { .. } => "variant-is",
            RExpr::VariantTake { .. } => "variant-take",
            RExpr::VariantCtorExpr { .. } => "variant-ctor",
            RExpr::UnitExpr => "unit",
        }
    }
}

/// One lowered parameter (PLAN-902 adds the verified ownership mode; the
/// name carries Rust `mut` when the local is an assignment target).
#[derive(Clone, Debug)]
pub struct RustParam {
    pub name: String,
    pub ty: Ty,
    pub mode: hir::ParamMode,
    /// PLAN-946: pre-rendered param type text (the collections path bakes
    /// element-typed `A2xList<E>` here — the fragment printer has no view).
    /// `None` keeps the printer's own rendering byte-identical.
    pub ty_text: Option<String>,
}

/// One nominal record rendered into `generated.rs`.
#[derive(Clone, Debug)]
pub struct RustRecord {
    /// Module type-table index (name resolution for `Ty::Record`).
    pub type_index: u32,
    /// Sanitized Rust struct name (`Rec_Counter`).
    pub name: String,
    /// Sanitized field names in declaration order with their types.
    pub fields: Vec<(String, Ty)>,
    /// Resource records (transitive owned `Str`) derive nothing — clone
    /// and cleanup are explicit; Copy records derive `Clone, Copy`.
    pub resource: bool,
}

/// One nominal variant rendered into `generated.rs` (PLAN-904). Arms are
/// in declaration order; the arm INDEX is the runtime discriminant.
#[derive(Clone, Debug)]
pub struct RustVariant {
    pub type_index: u32,
    /// Sanitized Rust enum name (`A2xv<Token>`).
    pub name: String,
    /// Sanitized arm names in declaration order with payload types.
    pub arms: Vec<(String, Option<Ty>)>,
}

/// One lowered user function. `origin` is the def's byte span in the
/// compiled source (source map v1 — printed as a comment and carried in the
/// manifest so target diagnostics map back to the original `.at`).
#[derive(Clone, Debug)]
pub struct RustFn {
    pub name: String,
    pub params: Vec<RustParam>,
    pub result: Ty,
    pub origin: (u32, u32),
    pub body: Vec<RStmt>,
    /// PLAN-972 (T-03): pre-baked result type text for the types the
    /// PrintCtx cannot resolve alone (List elements, closure sigs); None
    /// keeps the historical rendering.
    pub result_text: Option<String>,
}

/// The whole lowered program (all module functions + entry name).
#[derive(Clone, Debug)]
/// PLAN-981：一条模块级 global 的 static 声明。
pub struct RStatic {
    /// 生成的 Rust static 名（`AGE_GLOBAL_<sym>`）。
    pub name: String,
    /// 目标中性类型。
    pub ty: Ty,
    /// 默认初值文本（init 链在 main 前写真实值）。
    pub init: String,
    /// PLAN-1074: the exact Rust storage type when it differs from `ty`
    /// (a `str` cell stores `A2xStr`, a list cell `A2xList<E>`).
    pub storage: Option<String>,
}

#[derive(Clone, Debug)]
pub struct RustProgram {
    pub functions: Vec<RustFn>,
    /// Rust name of the entry function.
    pub entry: String,
    /// PLAN-981：模块级 global 的 static 声明（const/var 同形 `static mut`，
    /// const-性由语言层已保证；Rust 侧可变性是实现细节）。
    pub statics: Vec<RStatic>,
    /// PLAN-981：init 链（Rust 函数名，依赖序）——生成 main 在入口前执行。
    pub init_fns: Vec<String>,
    /// Distinct trace symbols used (runtime emission input).
    pub marks: Vec<&'static str>,
    /// Nominal record declarations (PLAN-902; empty for scalar/core).
    pub records: Vec<RustRecord>,
    /// Resource-record type ids whose deep-clone helpers must be emitted
    /// (transitively closed in the printer).
    pub clones: Vec<u32>,
    /// Whether any signature needs the elided-all `'a` lifetime
    /// (PLAN-902: any reference parameter or borrowed result).
    pub borrowed: bool,
    /// Nominal variant declarations (PLAN-904; empty for 902/scalar).
    pub variants: Vec<RustVariant>,
    /// Whether this program is a collections-channel program (PLAN-904).
    pub coll: bool,
    /// PLAN-1222: whether this program is a language-channel program.
    pub lang_channel: bool,
    /// PLAN-973: list type-index -> element type (the printer renders
    ///  payloads; populated by the collections lowerer).
    pub list_elems: std::collections::BTreeMap<u32, Ty>,
    /// PLAN-1357: array type-index -> fixed length (the printer renders
    /// `A2xArray<E, N>`).
    pub array_lens: std::collections::BTreeMap<u32, u32>,
    /// PLAN-1474: external handle type-index -> nominal Rust RAII owner type name.
    pub handles: Vec<(u32, String)>,
}

/// Sanitize a source name into Rust-identifier-safe ASCII ([A-Za-z0-9_]).
pub fn sanitize(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for c in name.chars() {
        if c.is_ascii_alphanumeric() || c == '_' {
            out.push(c);
        } else {
            out.push('_');
        }
    }
    out
}

/// Hygienic Rust name of a module function — derived from the SOURCE name
/// only. A module's source names are unique (frontend rule) and STABLE
/// across whole-module and single-body bundles, unlike def-table indices
/// which shift when a fragment bundle carries scaffolds in another order
/// (F-828-R1). The `fn_` prefix can never collide with Rust keywords or
/// the runtime's reserved `a2x_` helpers.
pub fn rust_fn_name(name: &str) -> String {
    let s = sanitize(name);
    if s.is_empty() {
        "fn_".to_string()
    } else {
        format!("fn_{}", s)
    }
}

/// Hygienic Rust name of a type-bound method (PLAN-881/902): methods are
/// owner-qualified (`sm_<Owner>_<name>` → `mt_<Owner>_<name>`), never
/// colliding with free functions (`fn_*`) or the `a2x_` runtime prefix.
pub fn rust_method_name(owner_qualified: &str) -> String {
    let s = sanitize(owner_qualified);
    format!("mt_{}", s)
}

/// Rust struct name of a nominal record type: upper-camel, `Rec`-prefixed
/// (hygienic against keywords and runtime names, warning-free).
pub fn rust_record_name(name: &str) -> String {
    let s = sanitize(name);
    let mut cs = s.chars();
    match cs.next() {
        Some(c) => {
            let first = c.to_ascii_uppercase();
            format!("Rec{}{}", first, cs.as_str())
        }
        None => "Rec".to_string(),
    }
}

/// Rust enum name of a nominal variant type (PLAN-904): upper-camel,
/// `A2xv`-prefixed (hygienic against keywords, records and runtime names).
pub fn rust_variant_name(name: &str) -> String {
    let s = sanitize(name);
    let mut cs = s.chars();
    match cs.next() {
        Some(c) => {
            let first = c.to_ascii_uppercase();
            format!("A2xv{}{}", first, cs.as_str())
        }
        None => "A2xv".to_string(),
    }
}

/// Lower a whole module for the given explicit entry function name.
pub fn lower_functions<'a>(view: &SemanticView<'a>) -> Result<RustProgram, A2xReject> {
    lower_functions_filtered(view, |_| true, false)
}

/// Lower the module's functions with a caller-supplied filter.
///
/// PLAN-1074: the A2R event module skips the package front door's
/// `__age_state_<i>_<field>` view-data selectors when the page's list data is
/// host-projected; those selectors carry `ListNew`/collection values the
/// scalar module lane does not serve. `skip_container_globals` likewise drops
/// the container globals only those selectors read.
pub fn lower_functions_filtered<'a, F>(
    view: &SemanticView<'a>,
    keep: F,
    skip_container_globals: bool,
) -> Result<RustProgram, A2xReject>
where
    F: Fn(&FnFacts<'_>) -> bool,
{
    let mut functions = Vec::new();
    let mut clones: Vec<u32> = Vec::new();
    for f in view.functions() {
        if !keep(f) {
            continue;
        }
        let (rf, used) = lower_fn(view, f)?;
        for c in used {
            if !clones.contains(&c) {
                clones.push(c);
            }
        }
        functions.push(rf);
    }
    let mut marks: Vec<&'static str> = view.trace_symbols().into_iter().collect();
    marks.sort_unstable();
    let records = lower_records(view)?;
    let borrowed = functions
        .iter()
        .any(|f| f.params.iter().any(|p| borrows(p.ty, p.mode)) || borrows_result(f.result));
    // PLAN-981（D-981-MODULE-GLOBAL-A2R）：模块级 global → static 声明。
    // 本切片限定**计算面标量**（i32/bool/各宽数值）——初值取零值字面量，
    // 真实初值由 init 链在 main 前写入；Str/record/容器型 global 具名拒
    // （AGE 资源端口全局的 A2R 面另行联冻，不在本债）。
    let mut statics = Vec::new();
    for g in view.globals_model()? {
        let init = match g.ty {
            Ty::I32 | Ty::I8 | Ty::U8 | Ty::U32 | Ty::I64 | Ty::U64 => "0".to_string(),
            Ty::F32 | Ty::F64 => "0.0".to_string(),
            Ty::Bool => "false".to_string(),
            // PLAN-1074 T-02: a cell holding a model `str` starts empty; the
            // init/seed chain writes the declared value before any read.
            Ty::Str | Ty::StrOwned => "A2xStr::empty()".to_string(),
            // PLAN-1103: AGE resource port globals are nominal records
            // (`Material2D`/`Mesh2D`/`Model3D`); their checked initializers
            // run before any scene read, so a structural zero is safe.
            Ty::Record(id) => match zero_record_init(view, id) {
                Some(text) => text,
                None => {
                    if skip_container_globals {
                        continue;
                    }
                    return Err(A2xReject::unsupported_expr(format!(
                        "module global `{}` has record type `{}` without a zero initializer",
                        g.name,
                        view.ty_name(g.ty)
                    )));
                }
            },
            other => {
                if skip_container_globals {
                    continue;
                }
                return Err(A2xReject::unsupported_expr(format!(
                    "module global `{}` has type `{}` — only compute-surface scalar                      globals lower to Rust statics in this slice (owned/record globals                      are a named boundary)",
                    g.name,
                    other.as_str()
                )));
            }
        };
        statics.push(RStatic {
            name: global_static_name(&g.symbol),
            ty: g.ty,
            init,
            storage: matches!(g.ty, Ty::Record(_)).then(|| {
                rust_record_name(
                    &view
                        .record(match g.ty {
                            Ty::Record(id) => id,
                            _ => unreachable!(),
                        })
                        .map(|r| r.name.clone())
                        .unwrap_or_default(),
                )
            }),
        });
    }
    let init_fns = view
        .global_init_fns()
        .into_iter()
        .map(|n| rust_fn_name(n))
        .collect();
    Ok(RustProgram {
        functions,
        entry: String::new(),
        statics,
        init_fns,
        marks,
        records,
        clones,
        borrowed,
        variants: Vec::new(),
        list_elems: std::collections::BTreeMap::new(),
        array_lens: std::collections::BTreeMap::new(),
        handles: Vec::new(),
        coll: false,
        lang_channel: false,
    })
}

/// PLAN-1103: structural zero for a nominal record static. The checked
/// initializer always writes the authored value before a read, so this is
/// only the Rust static's legal pre-init value. `None` = a field type the
/// module lane cannot zero-initialize here (named rejection by the caller).
pub(crate) fn zero_record_init(view: &SemanticView<'_>, id: u32) -> Option<String> {
    let mut visited = std::collections::BTreeSet::new();
    zero_record_init_inner(view, id, &mut visited)
}

fn zero_record_init_inner(
    view: &SemanticView<'_>,
    id: u32,
    visited: &mut std::collections::BTreeSet<u32>,
) -> Option<String> {
    if !visited.insert(id) {
        return None;
    }
    let record = view.record(id)?;
    let mut fields = String::new();
    for (index, field) in record.fields.iter().enumerate() {
        if index > 0 {
            fields.push_str(", ");
        }
        let value = match field.ty {
            Ty::I32 | Ty::I8 | Ty::U8 | Ty::U32 | Ty::I64 | Ty::U64 => "0".to_string(),
            Ty::F32 | Ty::F64 => "0.0".to_string(),
            Ty::Bool => "false".to_string(),
            Ty::Str | Ty::StrOwned => "A2xStr::empty()".to_string(),
            Ty::Record(inner) => zero_record_init_inner(view, inner, visited)?,
            Ty::List(_) => "A2xList::empty()".to_string(),
            Ty::Dyn | Ty::Nil | Ty::Object(_) => "A2xDyn::Nil".to_string(),
            _ => return None,
        };
        fields.push_str(&format!("f_{}: {value}", sanitize(&field.name)));
    }
    visited.remove(&id);
    Some(format!("{} {{ {fields} }}", rust_record_name(&record.name)))
}

/// PLAN-981：global 符号 → 生成的 Rust static 名。
pub fn global_static_name(symbol: &str) -> String {
    format!("AGE_GLOBAL_{symbol}")
}

/// Lower a whole module and select its entry by explicit source name.
pub fn lower_program<'a>(
    view: &SemanticView<'a>,
    entry_name: &str,
) -> Result<RustProgram, A2xReject> {
    let entry = view.entry(entry_name)?;
    let mut program = if view.functions().iter().any(|function| view.is_package_widget_view(function)) {
        // A package can carry live render exports that are not part of its
        // scalar entry. Keep referenced helpers so the scalar surface still
        // rejects unsupported work reachable through a call or callback.
        let referenced = referenced_function_defs(view);
        let initializers = view.global_init_fns();
        lower_functions_filtered(
            view,
            |function| {
                !view.is_package_widget_view(function)
                    || function.def_index == entry.def_index
                    || referenced.contains(&function.def_index)
                    || initializers.contains(&function.source_name)
            },
            false,
        )?
    } else {
        lower_functions(view)?
    };
    program.entry = rust_fn_name(entry.source_name);
    Ok(program)
}

pub(crate) fn referenced_function_defs(
    view: &SemanticView<'_>,
) -> std::collections::HashSet<usize> {
    view.functions()
        .iter()
        .flat_map(|function| &function.body.exprs)
        .filter_map(|expr| match &expr.kind {
            hir::ExprKind::Call { callee, .. }
            | hir::ExprKind::CreateClosure { callee, .. }
            | hir::ExprKind::CallbackRef { def: callee } => Some(callee.0 as usize),
            _ => None,
        })
        .collect()
}

/// Whether a param of this type+mode passes by reference.
fn borrows(ty: Ty, mode: hir::ParamMode) -> bool {
    match mode {
        hir::ParamMode::MutBorrow => true,
        hir::ParamMode::MoveOwn => false,
        hir::ParamMode::View => matches!(ty, Ty::Str | Ty::StrOwned | Ty::Record(_)),
    }
}

/// Whether a RESULT is borrowed (str results borrow from view params).
fn borrows_result(ty: Ty) -> bool {
    matches!(ty, Ty::Str)
}

pub fn lower_records(view: &SemanticView<'_>) -> Result<Vec<RustRecord>, A2xReject> {
    let mut out = Vec::new();
    for rec in view.records() {
        let fields = rec
            .fields
            .iter()
            .map(|f| (format!("f_{}", sanitize(&f.name)), f.ty))
            .collect();
        out.push(RustRecord {
            type_index: rec.type_index,
            name: rust_record_name(&rec.name),
            fields,
            resource: rec.resource,
        });
    }
    Ok(out)
}

fn lower_fn<'a>(view: &SemanticView<'a>, f: &FnFacts<'a>) -> Result<(RustFn, Vec<u32>), A2xReject> {
    let mut lx = FnLowering::new(view, f)?;
    let body = lx.lower_block(f.body.entry)?;
    let params = lx.rust_params();
    let rf = RustFn {
        name: rust_name_of(f),
        params,
        result: f.result,
        origin: f.origin,
        body,
        result_text: None,
    };
    Ok((rf, std::mem::take(&mut lx.clones)))
}

/// The Rust function name of a def: free functions keep the 892 rule;
/// methods are owner-qualified (the FnFacts source name of a method is
/// already `<Owner>_<name>`).
fn rust_name_of(f: &FnFacts<'_>) -> String {
    match f.kind {
        FnKind::Free => rust_fn_name(f.source_name),
        FnKind::Method { .. } => rust_method_name(f.source_name),
    }
}

struct FnLowering<'v, 'a> {
    view: &'v SemanticView<'a>,
    facts: &'v FnFacts<'a>,
    /// LocalId index → hygienic Rust local name.
    local_names: HashMap<u32, String>,
    /// LocalId index → target-neutral type.
    local_tys: HashMap<u32, Ty>,
    /// LocalId index → param mode (params only).
    local_modes: HashMap<u32, hir::ParamMode>,
    /// Param LocalId indices in signature order.
    param_locals: Vec<u32>,
    /// LocalId indices that need Rust `mut` bindings: whole-local
    /// reassignment targets plus explicitly freed owned locals (PLAN-902).
    /// Field-path writes go through the root's borrow and never rebind.
    assigned: std::collections::BTreeSet<u32>,
    /// The verifier's resource plan for THIS body (text/text-record
    /// domains); cleanup is emitted from it verbatim.
    plan: Option<&'v BodyResourcePlan>,
    /// Resource-record type ids this function deep-clones (the generated
    /// per-record helper set is derived in the printer, transitively).
    clones: Vec<u32>,
    /// View-consumed pinned owned temporaries pending a free. A temp
    /// registers when pinned for a view position; it frees right after
    /// its REAL consumer (the enclosing pin Let / statement anchor that
    /// reads it), never before — anchors drain by scope mark
    /// (`drain_since`) so temps of OUTER consumers-in-flight stay alive
    /// (PLAN-931, D-925-2 closure).
    pending_frees: Vec<String>,
    /// Current block id + statement index (plan exit keys).
    cur_block: u32,
    cur_stmt: usize,
    temp_counter: usize,
    /// LoopId stack of enclosing loops (innermost last).
    loop_stack: Vec<u32>,
    /// Current expression/statement nesting depth (budget guard).
    depth: usize,
}

impl<'v, 'a> FnLowering<'v, 'a> {
    fn new(view: &'v SemanticView<'a>, facts: &'v FnFacts<'a>) -> Result<Self, A2xReject> {
        let mut local_names = HashMap::new();
        let mut local_tys = HashMap::new();
        let mut local_modes = HashMap::new();
        for (idx, local) in facts.body.locals.iter().enumerate() {
            let s = sanitize(&local.name);
            let name = if s.is_empty() {
                format!("l{}", idx)
            } else {
                format!("l{}_{}", idx, s)
            };
            local_names.insert(idx as u32, name);
            local_tys.insert(idx as u32, view.resolve_use_ty(local.ty)?);
            if matches!(local.role, hir::LocalRole::Param) {
                local_modes.insert(idx as u32, local.param_mode);
            }
        }
        let mut param_locals: Vec<(u32, u32)> = facts
            .body
            .locals
            .iter()
            .enumerate()
            .filter(|(_, l)| matches!(l.role, hir::LocalRole::Param))
            .map(|(i, l)| (l.index.unwrap_or(u32::MAX), i as u32))
            .collect();
        param_locals.sort();
        let param_locals: Vec<u32> = param_locals.into_iter().map(|(_, i)| i).collect();
        if param_locals.len() != facts.params.len() {
            return Err(A2xReject::new(
                "a2x.internal",
                "param locals disagree with collected params",
            ));
        }

        // Rust `mut` bindings: whole-local assignment targets (params and
        // vars alike), every local the resource plan FREES (an owned
        // buffer freed by `a2x_str_free(&mut ..)` must be rebindable as
        // mutable) and every exclusively-borrowed local (`&mut l_x` call
        // arguments). Field-path writes also require mutable VALUE roots;
        // borrowed record parameters already provide their reference mode.
        let mut assigned = std::collections::BTreeSet::new();
        collect_assignees(facts, &mut assigned);
        for e in &facts.body.exprs {
            if let hir::ExprKind::BorrowMut { local } = &e.kind {
                assigned.insert(local.0);
            }
        }
        if let Some(bp) = view.body_plan(facts) {
            for frees in bp.exit_frees.values() {
                assigned.extend(frees.iter().copied());
            }
            for bufs in bp.buffer_frees.values() {
                assigned.extend(bufs.iter().map(|b| b.root));
            }
            for bufs in bp.replace_frees.values() {
                assigned.extend(bufs.iter().map(|b| b.root));
            }
        }

        // PLAN-902 T-04: the full surface is legalized — mut text params are
        // exclusive VIEWS (reads + forwarding; reassignment/move-out are
        // verifier-rejected, exclusivity is source-verified per 774 D-04),
        // mut record params borrow exclusively with inherent write-back,
        // resource records own their Str fields with planned field-level
        // cleanup and explicit deep clone.

        let plan = view.body_plan(facts);

        Ok(FnLowering {
            view,
            facts,
            local_names,
            local_tys,
            local_modes,
            param_locals,
            assigned,
            plan,
            clones: Vec::new(),
            pending_frees: Vec::new(),
            cur_block: 0,
            cur_stmt: 0,
            temp_counter: 0,
            loop_stack: Vec::new(),
            depth: 0,
        })
    }

    fn rust_params(&self) -> Vec<RustParam> {
        self.param_locals
            .iter()
            .map(|&id| {
                let mut name = self.local_names[&id].clone();
                if self.assigned.contains(&id) {
                    name = format!("mut {}", name);
                }
                RustParam {
                    name,
                    ty: self.local_tys[&id],
                    mode: *self.local_modes.get(&id).unwrap_or(&hir::ParamMode::View),
                    ty_text: None,
                }
            })
            .collect()
    }

    fn fresh_temp(&mut self) -> String {
        let t = format!("t{}", self.temp_counter);
        self.temp_counter += 1;
        t
    }

    /// Emit the pending view-consumer frees now (statement/block exit
    /// defensive use; with scoped anchors pending is empty between
    /// statements).
    fn drain_frees(&mut self, out: &mut Vec<RStmt>) {
        for name in std::mem::take(&mut self.pending_frees) {
            out.push(RStmt::Free {
                name,
                path: Vec::new(),
            });
        }
    }

    /// Emit the pending frees registered SINCE `mark` — the operand temps
    /// of the consumer that just anchored (a pin Let or statement root).
    /// Temps pending BEFORE the mark belong to an OUTER consumer that has
    /// not run yet (e.g. the first call argument while a later argument
    /// pins) and must stay alive until it does (immediate-after-consumer,
    /// scoped — PLAN-931 / D-925-2).
    fn drain_since(&mut self, mark: usize, out: &mut Vec<RStmt>) {
        let tail: Vec<String> = self.pending_frees.drain(mark..).collect();
        for name in tail {
            out.push(RStmt::Free {
                name,
                path: Vec::new(),
            });
        }
    }

    /// One plan-scheduled buffer free: a plain owned-Str root (empty path)
    /// or a resource record's Str FIELD path. Field ids are declaration
    /// indices resolved to hygienic names through the record table.
    fn buffer_free_stmt(
        &self,
        buf: &ace_core::text_resources::RecordBuffer,
    ) -> Result<RStmt, A2xReject> {
        let name =
            self.local_names.get(&buf.root).cloned().ok_or_else(|| {
                A2xReject::new("a2x.internal", "plan free names an unknown local")
            })?;
        let path = self.field_names_of(self.local_ty(buf.root)?, &buf.path)?;
        Ok(RStmt::Free { name, path })
    }

    /// Emit the UNIFIED buffer schedule (`buffer_frees`) of one plan key.
    fn emit_buffer_frees(
        &self,
        key: (u32, Option<usize>),
        out: &mut Vec<RStmt>,
    ) -> Result<(), A2xReject> {
        if let Some(bp) = self.plan {
            if let Some(bufs) = bp.buffer_frees.get(&key) {
                for b in bufs {
                    out.push(self.buffer_free_stmt(b)?);
                }
            }
        }
        Ok(())
    }

    fn lower_block(&mut self, block_id: hir::BlockId) -> Result<Vec<RStmt>, A2xReject> {
        let block = self
            .facts
            .body
            .blocks
            .get(block_id.0 as usize)
            .ok_or_else(|| A2xReject::new("a2x.internal", "block index out of range"))?;
        let mut out = Vec::new();
        let prev_block = self.cur_block;
        self.cur_block = block_id.0;
        for (idx, stmt) in block.stmts.iter().enumerate() {
            self.cur_stmt = idx;
            self.lower_stmt(stmt, &mut out)?;
        }
        // the block's natural fall-through end: frees only its own lets,
        // and only when the block actually falls through (a trailing
        // terminator statement carries its own exit key).
        let terminated = matches!(
            block.stmts.last(),
            Some(hir::Stmt::Return { .. })
                | Some(hir::Stmt::Break { .. })
                | Some(hir::Stmt::Continue { .. })
        );
        if !terminated {
            self.emit_buffer_frees((self.cur_block, None), &mut out)?;
            self.drain_frees(&mut out);
        }
        self.cur_block = prev_block;
        Ok(out)
    }

    fn lower_stmt(&mut self, s: &hir::Stmt, out: &mut Vec<RStmt>) -> Result<(), A2xReject> {
        match s {
            hir::Stmt::Let { local, value } => {
                let mark = self.pending_frees.len();
                let (v, vty) = self.lower_expr(*value, out)?;
                let name = self.local_name(local.0)?;
                let ty = self.local_ty(local.0)?;
                // a str-binding initialized from an owner-repr value (a Str
                // field read) borrows it — provenance-verified view
                let v = if matches!(ty, Ty::Str) && matches!(vty, Ty::StrOwned) {
                    self.as_str_form(v, vty)
                } else {
                    v
                };
                let mutable = self.assigned.contains(&local.0);
                out.push(RStmt::Let {
                    name,
                    ty,
                    mutable,
                    init: v,
                });
                // the Let IS the consumer of the value's view temps: they
                // free right after it, never before (PLAN-931)
                self.drain_since(mark, out);
            }
            hir::Stmt::Return { value } => {
                // the FROZEN scalar shape renders a fallible return root
                // inline (`return Ok(a2x_add(..)?);`) — self-pinning is
                // reserved for the plan-driven case below (and the
                // view-temp case: frees must execute before the return)
                let mark = self.pending_frees.len();
                let (mut v, vty) = self.lower_expr(*value, out)?;
                // a str result returning an owner-repr value (a Str field
                // read) borrows it — provenance-verified
                if matches!(self.facts.result, Ty::Str) && matches!(vty, Ty::StrOwned) {
                    v = self.as_str_form(v, vty);
                }
                // plan-scheduled exit frees: the return value must be
                // materialized (pinned when it is not a bare local read)
                // BEFORE any freed local dies — the frees render as
                // statements preceding the return.
                let mut value = v;
                let key = (self.cur_block, Some(self.cur_stmt));
                let has_frees = self
                    .plan
                    .and_then(|bp| bp.buffer_frees.get(&key))
                    .is_some_and(|b| !b.is_empty());
                let temp_pending = self.pending_frees.len() > mark;
                if has_frees || temp_pending {
                    let bare = matches!(value, RExpr::Local(_));
                    if !bare {
                        let t = self.fresh_temp();
                        out.push(RStmt::Let {
                            name: t.clone(),
                            ty: vty,
                            mutable: false,
                            init: value.clone(),
                        });
                        value = RExpr::Local(t);
                    }
                    self.emit_buffer_frees(key, out)?;
                    // the materialized value consumed its view temps; their
                    // frees must run before the (unreachable-after) return
                    self.drain_since(mark, out);
                }
                out.push(RStmt::Return { value });
            }
            hir::Stmt::If { cond, then, els } => {
                // anchor the condition fully BEFORE the branches: a pure
                // cond that consumed view temps (e.g. a text compare of
                // pinned operands) materializes into a temp so its temps
                // free before either branch runs (PLAN-931)
                let mark = self.pending_frees.len();
                let (mut c, cty) = self.lower_expr(*cond, out)?;
                if self.pending_frees.len() > mark {
                    if !matches!(c, RExpr::Local(_)) {
                        let t = self.fresh_temp();
                        out.push(RStmt::Let {
                            name: t.clone(),
                            ty: cty,
                            mutable: false,
                            init: c,
                        });
                        c = RExpr::Local(t);
                    }
                    self.drain_since(mark, out);
                }
                let t = self.lower_block(*then)?;
                let e = match els {
                    Some(b) => Some(self.lower_block(*b)?),
                    None => None,
                };
                out.push(RStmt::If {
                    cond: c,
                    then: t,
                    els: e,
                });
            }
            hir::Stmt::Loop { id, body, .. } => {
                self.loop_stack.push(id.0);
                let b = self.lower_block(*body)?;
                self.loop_stack.pop();
                out.push(RStmt::Loop { body: b });
            }
            hir::Stmt::Assign { place, value } => {
                let place = self
                    .facts
                    .body
                    .places
                    .get(place.0 as usize)
                    .ok_or_else(|| A2xReject::new("a2x.internal", "place index out of range"))?;
                let place_ty = self.view.resolve_use_ty(place.ty).unwrap_or(Ty::I32);
                // replacement frees need the RHS MATERIALIZED before the
                // old buffer dies — pin it first (an inline RHS would read
                // the target after the free); otherwise the frozen shape
                // keeps inline assignment (no self-pinning)
                let has_replace = self
                    .plan
                    .and_then(|bp| bp.replace_frees.get(&(self.cur_block, self.cur_stmt)))
                    .is_some_and(|b| !b.is_empty());
                let mark = self.pending_frees.len();
                let (v, vty) = if has_replace {
                    self.lower_move_value(*value, out)?
                } else {
                    self.lower_expr(*value, out)?
                };
                // a str local re-bound from an owner-repr value borrows it
                let v = if matches!(place_ty, Ty::Str) && matches!(vty, Ty::StrOwned) {
                    self.as_str_form(v, vty)
                } else {
                    v
                };
                // replacement frees: the OLD buffer dies only after the
                // RHS fully materialized (894 §5.1) — plain roots and
                // resource-record field paths alike.
                if let Some(bp) = self.plan {
                    if let Some(bufs) = bp.replace_frees.get(&(self.cur_block, self.cur_stmt)) {
                        for b in bufs.clone() {
                            out.push(self.buffer_free_stmt(&b)?);
                        }
                    }
                }
                let name = self.local_name(place.local.0)?;
                match &place.kind {
                    hir::PlaceKind::Local => {
                        out.push(RStmt::Assign { name, value: v });
                        // the assignment consumed the RHS's view temps
                        self.drain_since(mark, out);
                    }
                    hir::PlaceKind::FieldPath(path) => {
                        let path = self.resolve_field_names(place.local.0, path)?;
                        out.push(RStmt::AssignField {
                            name,
                            path,
                            value: v,
                        });
                        self.drain_since(mark, out);
                    }
                }
            }
            hir::Stmt::Break { target } => {
                self.assert_nearest(target.0, "break")?;
                self.emit_buffer_frees((self.cur_block, Some(self.cur_stmt)), out)?;
                self.drain_frees(out);
                out.push(RStmt::Break);
            }
            hir::Stmt::Continue { target } => {
                self.assert_nearest(target.0, "continue")?;
                self.emit_buffer_frees((self.cur_block, Some(self.cur_stmt)), out)?;
                self.drain_frees(out);
                out.push(RStmt::Continue);
            }
            // PLAN-1249: the unit-effect statement on the record/text lane
            // (an AGE handler dropping a call's result). Cold fn — `lower_stmt`
            // sits on the depth-budgeted recursive path.
            hir::Stmt::Eval { value } => self.lower_eval_stmt(*value, out)?,
            other => {
                return Err(A2xReject::unsupported_stmt(format!(
                    "in `{}`: statement kind `{:?}` is outside the compute surface",
                    self.facts.name, other
                )))
            }
        }
        Ok(())
    }

    /// Resolve a field path (declaration indices) into Rust field names by
    /// walking the record table from the root local's type.
    fn resolve_field_names(
        &self,
        root: u32,
        path: &[hir::FieldId],
    ) -> Result<Vec<String>, A2xReject> {
        self.field_names_of(
            self.local_ty(root)?,
            &path.iter().map(|f| f.0).collect::<Vec<u32>>(),
        )
    }

    /// Auto break/continue always target the innermost enclosing loop; a
    /// non-nearest target would mistranslate to Rust's plain break/continue.
    fn assert_nearest(&self, target: u32, what: &str) -> Result<(), A2xReject> {
        match self.loop_stack.last() {
            Some(inner) if *inner == target => Ok(()),
            other => Err(A2xReject::new(
                "a2x.internal",
                format!(
                    "`{}` targets loop #{} but the innermost enclosing loop is {:?}",
                    what, target, other
                ),
            )),
        }
    }

    fn local_name(&self, id: u32) -> Result<String, A2xReject> {
        self.local_names
            .get(&id)
            .cloned()
            .ok_or_else(|| A2xReject::new("a2x.internal", format!("unknown local #{}", id)))
    }

    fn local_ty(&self, id: u32) -> Result<Ty, A2xReject> {
        self.local_tys
            .get(&id)
            .copied()
            .ok_or_else(|| A2xReject::new("a2x.internal", format!("unknown local #{}", id)))
    }

    /// Borrowed-view form of a lowered text operand: owned values render
    /// `.as_str()`, borrowed values pass through.
    fn as_str_form(&self, v: RExpr, ty: Ty) -> RExpr {
        match ty {
            Ty::StrOwned => RExpr::AsStr {
                val: Box::new(v),
                owned: true,
            },
            _ => v,
        }
    }

    /// Lower one expression, appending any pinning preludes to `out`.
    /// Returns the value expression and its type. Effectful subexpressions
    /// (fallible roots) are pinned into temporaries at their source-order
    /// position — EXCEPT inside a short-circuit RHS, whose preludes land in
    /// that side's own lazy block.
    /// PLAN-1074: the module-global accessor branch lives outside the hot
    /// recursive `lower_expr_inner` frame — its locals must not inflate the
    /// depth-budgeted call frame (500-deep fixtures flip on a few extra
    /// bytes).
    /// PLAN-1249: lower one checked text-scan intrinsic call to its runtime
    /// helper. Scalar results (`find`/`trim_len`) ride the fallible-call form;
    /// Lives outside the recursive `lower_expr` frame on purpose so deep
    /// expression trees do not overflow the stack in debug builds.
    #[inline(never)]
    fn lower_foreign_call_expr(
        &mut self,
        target_id: usize,
        eval_args: &[hir::ExprId],
        out: &mut Vec<RStmt>,
    ) -> Result<(RExpr, Ty), A2xReject> {
        let decl = self
            .view
            .foreign_by_def(target_id)
            .cloned()
            .ok_or_else(|| A2xReject::new("a2x.internal", "missing foreign declaration"))?;
        let wrapper = format!("a2x_foreign_{}", decl.name);
        let lanes: Vec<ace_foreign_contract::ResKind> = decl
            .resource()
            .map(|r| r.params.clone())
            .unwrap_or_default();
        let mut args = Vec::new();
        for (arg_idx, lane) in eval_args.iter().zip(lanes.iter()) {
            let (expr, ty) = self.lower_expr(*arg_idx, out)?;
            let expr = match lane {
                ace_foreign_contract::ResKind::ViewText => match ty {
                    Ty::StrOwned => RExpr::AsStr {
                        val: Box::new(expr),
                        owned: true,
                    },
                    _ => expr,
                },
                ace_foreign_contract::ResKind::ViewBytes
                | ace_foreign_contract::ResKind::TypedSlice {
                    role: ace_foreign_contract::resource::ViewRole::Const,
                    ..
                } => RExpr::CollCall {
                    func: "a2x_coll_list_as_slice".into(),
                    turbo: None,
                    args: vec![RExpr::Ref {
                        inner: Box::new(expr),
                    }],
                },
                ace_foreign_contract::ResKind::TypedSlice { .. } => RExpr::CollCall {
                    func: "a2x_coll_list_as_mut_slice".into(),
                    turbo: None,
                    args: vec![RExpr::RefMut {
                        inner: Box::new(expr),
                    }],
                },
                _ => expr,
            };
            args.push(expr);
        }
        let wide = decl.resource().is_some_and(|r| r.wide_scalars);
        let ret_ty = match decl.resource().map(|r| &r.form) {
            Some(ace_foreign_contract::ResourceForm::Pure { ret }) => {
                foreign_res_out_ty(ret, wide)
            }
            Some(ace_foreign_contract::ResourceForm::Fallible { out: Some(o), .. }) => {
                foreign_res_out_ty(o, wide)
            }
            _ => Ty::I32,
        };
        Ok((
            RExpr::Call {
                func: wrapper,
                args,
            },
            ret_ty,
        ))
    }

    /// owned-text results ride the string-fn form. String operands pass as
    /// views. Lives outside the recursive `lower_expr` frame on purpose.
    #[inline(never)]
    fn lower_text_scan_call(
        &mut self,
        sym: &'static str,
        eval_args: &[hir::ExprId],
        out: &mut Vec<RStmt>,
        ty: Ty,
    ) -> Result<(RExpr, Ty), A2xReject> {
        let func: &'static str = match sym {
            "__ace_text_find" => "a2x_str_find",
            "__ace_text_trim" => "a2x_str_trim",
            "__ace_text_trim_len" => "a2x_str_trim_len",
            "__ace_text_lower" => "a2x_str_lower",
            _ => "a2x_str_upper",
        };
        let mut args = Vec::new();
        for arg in eval_args.iter() {
            let (v, vty) = self.lower_expr(*arg, out)?;
            args.push(self.as_str_form(v, vty));
        }
        let value = match sym {
            "__ace_text_find" | "__ace_text_trim_len" => RExpr::Checked { func, args },
            _ => RExpr::StrFn {
                func: func.to_string(),
                args,
            },
        };
        Ok((value, ty))
    }

    /// PLAN-1249: the unit-effect statement — evaluate for the effect and
    /// drop the value (same shape as the collections lowerer's arm); the
    /// value's view temps free right after it.
    #[inline(never)]
    fn lower_eval_stmt(
        &mut self,
        value: hir::ExprId,
        out: &mut Vec<RStmt>,
    ) -> Result<(), A2xReject> {
        let mark = self.pending_frees.len();
        let (v, vty) = self.lower_expr(value, out)?;
        // The AGE front door already refuses a non-unit expression statement,
        // so an owned result cannot get here from source; the lowerer still
        // refuses it by name rather than dropping an owned buffer untracked
        // (the runtime's allocation budget would never be released).
        if matches!(
            vty,
            Ty::StrOwned | Ty::Record(_) | Ty::List(_) | Ty::Variant(_)
        ) {
            return Err(A2xReject::unsupported_stmt(format!(
                "in `{}`: a unit-effect statement must not discard an owned value ({})",
                self.facts.name,
                vty.as_str()
            )));
        }
        if !matches!(v, RExpr::UnitExpr) {
            out.push(RStmt::EvalExpr { expr: v });
        }
        self.drain_since(mark, out);
        Ok(())
    }

    #[inline(never)]
    fn lower_global_accessor(
        &mut self,
        sym: &str,
        is_set: bool,
        eval_args: &[hir::ExprId],
        out: &mut Vec<RStmt>,
    ) -> Result<(RExpr, Ty), A2xReject> {
        let name = global_static_name(sym);
        if is_set {
            let value = eval_args.first().copied().ok_or_else(|| {
                A2xReject::new(
                    "a2x.internal",
                    "module.global.set call without exactly one argument",
                )
            })?;
            let (v, rhs_ty) = self.lower_expr(value, out)?;
            let global_ty = self
                .view
                .globals_model()?
                .into_iter()
                .find(|g| g.symbol == sym)
                .map(|g| g.ty);
            let str_cell = matches!(global_ty, Some(Ty::Str | Ty::StrOwned));
            let list_cell = matches!(global_ty, Some(Ty::List(_)));
            let convert_from_borrowed = matches!(rhs_ty, Ty::Str);
            // PLAN-1103: a resource port global stores the record BY VALUE.
            // The checked assignment may carry the constructor as a borrow
            // view (`BorrowView(RecordCtor)`); the static owns the value.
            let v = if matches!(global_ty, Some(Ty::Record(_))) {
                match v {
                    RExpr::Ref { inner } => *inner,
                    other => other,
                }
            } else {
                v
            };
            return Ok((
                RExpr::GlobalWrite {
                    name,
                    value: Box::new(v),
                    str_cell,
                    list_cell,
                    convert_from_borrowed,
                },
                Ty::I32,
            ));
        }
        if !eval_args.is_empty() {
            return Err(A2xReject::new(
                "a2x.internal",
                "module.global.get call carries arguments",
            ));
        }
        let ty = self
            .view
            .globals_model()?
            .into_iter()
            .find(|g| g.symbol == sym)
            .map(|g| g.ty)
            .ok_or_else(|| {
                A2xReject::new(
                    "a2x.internal",
                    format!("module.global `{sym}` model missing"),
                )
            })?;
        // A `str` cell is stored owned; the read materializes an owned
        // `A2xStr` (the caller's free schedule owns it), so the reported type
        // is `StrOwned` even though the accessor signature spells `Str`.
        let owned_clone = matches!(ty, Ty::Str | Ty::StrOwned);
        let list_clone = matches!(ty, Ty::List(_));
        let ret_ty = if owned_clone { Ty::StrOwned } else { ty };
        Ok((
            RExpr::GlobalRead {
                name,
                owned_clone,
                list_clone,
                record_read: matches!(ty, Ty::Record(_)),
            },
            ret_ty,
        ))
    }

    /// PLAN-1103: lower an admitted AGE resource/value-constructor call.
    ///
    /// Pure constructors (`material2d.color`, `mesh2d.*`, `frame2d.at`)
    /// become nominal record values. Host-identity constructors
    /// (`model3d.glb`, the tilemap/scene asset loaders, `image2d.png`) go
    /// through the bound host table: the guest carries no IO.
    fn lower_age_resource_call(
        &mut self,
        symbol: &str,
        eval_args: &[hir::ExprId],
        out: &mut Vec<RStmt>,
    ) -> Result<(RExpr, Ty), A2xReject> {
        if let Some(op) = self.view.age_resource_op(symbol) {
            if op.params.iter().any(|p| matches!(p, VT::Str)) {
                return self.lower_age_host_resource(op, eval_args, out);
            }
            let fields = self.port_fields(op.result_port)?;
            let mut lowered = Vec::with_capacity(eval_args.len());
            for &arg in eval_args {
                let (expr, ty) = self.lower_expr(arg, out)?;
                lowered.push(expr);
                if !matches!(ty, Ty::F32) {
                    return Err(A2xReject::unsupported_expr(format!(
                        "`{}` takes float components, got `{}`",
                        op.callee,
                        ty.as_str()
                    )));
                }
            }
            let values: Vec<RExpr> = if op.callee == "mesh2d.circle" && lowered.len() == 1 {
                // PLAN-1103: the checked port record carries (w, h); a circle's
                // diameter fills both. Pin the single argument so an effectful
                // component expression evaluates once.
                let d = lowered.pop().unwrap();
                let temp = if d.needs_pin() {
                    let name = self.fresh_temp();
                    out.push(RStmt::Let {
                        name: name.clone(),
                        ty: Ty::F32,
                        mutable: false,
                        init: d,
                    });
                    RExpr::Local(name)
                } else {
                    d
                };
                vec![temp.clone(), temp]
            } else {
                if lowered.len() != fields.len() {
                    return Err(A2xReject::unsupported_expr(format!(
                        "`{}` takes {} component(s), got {}",
                        op.callee,
                        fields.len(),
                        lowered.len()
                    )));
                }
                lowered
            };
            let index = self.port_record_index(op.result_port).ok_or_else(|| {
                A2xReject::unsupported_expr(format!(
                    "AGE port `{}` has no checked nominal record",
                    op.result_port
                ))
            })?;
            let record = rust_record_name(
                &self
                    .view
                    .record(index)
                    .map(|r| r.name.clone())
                    .unwrap_or_else(|| op.result_port.to_string()),
            );
            let ty = Ty::Record(self.port_record_index(op.result_port).unwrap());
            let fields: Vec<(String, RExpr)> = fields
                .iter()
                .map(|f| format!("f_{}", sanitize(f)))
                .zip(values)
                .collect();
            return Ok((RExpr::RecCtor { record, fields }, ty));
        }
        if let Some(op) = self.view.age_gfx_op(symbol) {
            if op.lane == ace_core::source::age_resources::AgeGfxLane::HostAlgorithm {
                let mut lowered = Vec::with_capacity(eval_args.len());
                let mut params = Vec::with_capacity(eval_args.len());
                let mut temps_to_free = Vec::new();
                for (&arg, param) in eval_args.iter().zip(op.params) {
                    let kind = match param {
                        ace_core::source::age_resources::AgeGfxParam::Scalar(VT::I32) => "i32",
                        ace_core::source::age_resources::AgeGfxParam::Scalar(VT::Bool) => "bool",
                        ace_core::source::age_resources::AgeGfxParam::Scalar(VT::F32) => "f32",
                        ace_core::source::age_resources::AgeGfxParam::Scalar(VT::Str) => "str",
                        _ => {
                            return Err(A2xReject::unsupported_op(format!(
                                "AGE host operation `{}` carries an unsupported parameter",
                                op.callee
                            )))
                        }
                    };
                    params.push(kind);
                    let (expr, ty) = self.lower_expr(arg, out)?;
                    let expr = if kind == "str" {
                        match ty {
                            Ty::StrOwned => {
                                let bound = if matches!(expr, RExpr::Local(_)) {
                                    expr
                                } else {
                                    let tmp = self.fresh_temp();
                                    out.push(RStmt::Let {
                                        name: tmp.clone(),
                                        ty: Ty::StrOwned,
                                        mutable: true,
                                        init: expr,
                                    });
                                    temps_to_free.push(tmp.clone());
                                    RExpr::Local(tmp)
                                };
                                RExpr::AsStr {
                                    val: Box::new(bound),
                                    owned: true,
                                }
                            }
                            Ty::Str => expr,
                            other => {
                                return Err(A2xReject::unsupported_expr(format!(
                                    "`{}` expects a text argument, got `{}`",
                                    op.callee,
                                    other.as_str()
                                )))
                            }
                        }
                    } else {
                        expr
                    };
                    lowered.push(expr);
                }
                let call = RExpr::AgeHost(Box::new(AgeHostCall {
                    symbol: op.symbol.to_string(),
                    params,
                    args: lowered,
                }));
                let token = self.fresh_temp();
                out.push(RStmt::Let {
                    name: token.clone(),
                    ty: Ty::I64,
                    mutable: false,
                    init: call,
                });
                for tmp in temps_to_free {
                    out.push(RStmt::Free {
                        name: tmp,
                        path: Vec::new(),
                    });
                }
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
                    ace_core::source::age_resources::AgeGfxResult::Scalar(ty) => {
                        let (kind, ty) = match ty {
                            VT::I32 => ("i32", Ty::I32),
                            VT::Bool => ("bool", Ty::Bool),
                            VT::F32 => ("f32", Ty::F32),
                            _ => {
                                return Err(A2xReject::unsupported_op(format!(
                                    "AGE host operation `{}` has an unsupported result",
                                    op.callee
                                )))
                            }
                        };
                        if kind == "bool" {
                            return Ok((
                                RExpr::Cmp {
                                    op: CmpOp::Ne,
                                    lhs: Box::new(getter("i32", 0)),
                                    rhs: Box::new(RExpr::I32Lit(0)),
                                },
                                Ty::Bool,
                            ));
                        }
                        return Ok((getter(kind, 0), ty));
                    }
                    ace_core::source::age_resources::AgeGfxResult::Port(port) => {
                        let index = self.port_record_index(port).ok_or_else(|| {
                            A2xReject::unsupported_op(format!(
                                "AGE port `{port}` has no checked nominal record"
                            ))
                        })?;
                        let record = rust_record_name(
                            &self
                                .view
                                .record(index)
                                .map(|r| r.name.clone())
                                .unwrap_or_else(|| port.to_string()),
                        );
                        let fields = ace_core::source::age_resources::AGE_PORT_FIELDS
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
                        return Ok((
                            RExpr::RecCtor {
                                record,
                                fields: init,
                            },
                            Ty::Record(index),
                        ));
                    }
                }
            }
            if op.lane == ace_core::source::age_resources::AgeGfxLane::HostIdentity {
                let port = match op.result {
                    ace_core::source::age_resources::AgeGfxResult::Port(port) => port,
                    ace_core::source::age_resources::AgeGfxResult::Scalar(_) => {
                        return Err(A2xReject::unsupported_op(format!(
                            "host-identity operation `{}` has a scalar result",
                            op.callee
                        )))
                    }
                };
                return self.lower_age_host_identity(op.symbol, op.callee, port, eval_args, out);
            }
            if op.lane != ace_core::source::age_resources::AgeGfxLane::ValueCtor {
                return Err(A2xReject::unsupported_op(format!(
                    "AGE host operation `{}` needs the host-table lane, which this slice does \
                     not emit",
                    op.callee
                )));
            }
            let port = match op.result {
                ace_core::source::age_resources::AgeGfxResult::Port(port) => port,
                ace_core::source::age_resources::AgeGfxResult::Scalar(_) => {
                    return Err(A2xReject::unsupported_op(format!(
                        "value constructor `{}` has a scalar result",
                        op.callee
                    )))
                }
            };
            let fields = self.port_fields(port)?;
            let mut lowered = Vec::with_capacity(eval_args.len());
            for &arg in eval_args {
                let (expr, ty) = self.lower_expr(arg, out)?;
                // PLAN-1193: `frame2d.at(atlas, ...)` reads a package-global
                // `Image2D` by borrow (`unsafe { &AGE_GLOBAL_... }`); deep-clone
                // it into an owned field value so the static keeps ownership.
                let expr = match (expr, ty) {
                    (
                        expr @ (RExpr::GlobalRead {
                            record_read: true, ..
                        }
                        | RExpr::Ref { .. }),
                        Ty::Record(arg_rec_id),
                    ) => {
                        let rec = self.view.record(arg_rec_id).ok_or_else(|| {
                            A2xReject::new("a2x.internal", "unknown record type in ValueCtor arg")
                        })?;
                        if !self.clones.contains(&arg_rec_id) {
                            self.clones.push(arg_rec_id);
                        }
                        let borrowed = match expr {
                            RExpr::Ref { inner }
                                if matches!(
                                    inner.as_ref(),
                                    RExpr::GlobalRead {
                                        record_read: true, ..
                                    }
                                ) =>
                            {
                                *inner
                            }
                            other => other,
                        };
                        RExpr::StrFn {
                            func: format!("a2x_rt_clone_{}", rust_record_name(&rec.name)),
                            args: vec![borrowed],
                        }
                    }
                    (expr, _) => expr,
                };
                lowered.push((expr, ty));
            }
            if lowered.len() != fields.len() {
                return Err(A2xReject::unsupported_expr(format!(
                    "`{}` takes {} component(s), got {}",
                    op.callee,
                    fields.len(),
                    lowered.len()
                )));
            }
            let index = self.port_record_index(port).ok_or_else(|| {
                A2xReject::unsupported_expr(format!(
                    "AGE port `{port}` has no checked nominal record"
                ))
            })?;
            let record = rust_record_name(
                &self
                    .view
                    .record(index)
                    .map(|r| r.name.clone())
                    .unwrap_or_else(|| port.to_string()),
            );
            let fields: Vec<(String, RExpr)> = fields
                .iter()
                .map(|f| format!("f_{}", sanitize(f)))
                .zip(lowered.into_iter().map(|(e, _)| e))
                .collect();
            return Ok((RExpr::RecCtor { record, fields }, Ty::Record(index)));
        }
        Err(A2xReject::unsupported_expr(format!(
            "resource intrinsic `{symbol}` is not an AGE declaration"
        )))
    }

    fn port_fields(&self, port: &str) -> Result<Vec<&'static str>, A2xReject> {
        ace_core::source::age_resources::AGE_PORT_FIELDS
            .iter()
            .find(|(name, _)| *name == port)
            .map(|(_, fields)| fields.iter().map(|(f, _)| *f).collect())
            .ok_or_else(|| {
                A2xReject::unsupported_expr(format!("AGE port `{port}` has no field table"))
            })
    }

    fn port_record_index(&self, port: &str) -> Option<u32> {
        self.view
            .records()
            .iter()
            .find(|record| record.name == port)
            .map(|record| record.type_index)
    }

    fn lower_age_host_resource(
        &mut self,
        op: &'static ace_core::source::age_resources::AgeResourceOp,
        eval_args: &[hir::ExprId],
        out: &mut Vec<RStmt>,
    ) -> Result<(RExpr, Ty), A2xReject> {
        self.lower_age_host_identity(op.symbol, op.callee, op.result_port, eval_args, out)
    }

    fn lower_age_host_identity(
        &mut self,
        symbol: &str,
        callee: &str,
        result_port: &str,
        eval_args: &[hir::ExprId],
        out: &mut Vec<RStmt>,
    ) -> Result<(RExpr, Ty), A2xReject> {
        let func = match symbol {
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
        let path = eval_args
            .first()
            .copied()
            .ok_or_else(|| A2xReject::unsupported_expr(format!("`{callee}` takes a path")))?;
        let (path, ty) = self.lower_expr(path, out)?;
        let path = match ty {
            Ty::StrOwned => {
                let bound = if matches!(path, RExpr::Local(_)) {
                    path
                } else {
                    let tmp = self.fresh_temp();
                    out.push(RStmt::Let {
                        name: tmp.clone(),
                        ty: Ty::StrOwned,
                        mutable: false,
                        init: path,
                    });
                    RExpr::Local(tmp)
                };
                RExpr::AsStr {
                    val: Box::new(bound),
                    owned: true,
                }
            }
            Ty::Str => path,
            other => {
                return Err(A2xReject::unsupported_expr(format!(
                    "`{callee}` takes a text path, got `{}`",
                    other.as_str()
                )))
            }
        };
        let index = self.port_record_index(result_port).ok_or_else(|| {
            A2xReject::unsupported_expr(format!(
                "AGE port `{result_port}` has no checked nominal record"
            ))
        })?;
        Ok((
            RExpr::StrFn {
                func: func.to_string(),
                args: vec![path],
            },
            Ty::Record(index),
        ))
    }

    fn lower_expr(
        &mut self,
        id: hir::ExprId,
        out: &mut Vec<RStmt>,
    ) -> Result<(RExpr, Ty), A2xReject> {
        self.depth += 1;
        if self.depth > ace_a2x_core::MAX_STRUCTURE_DEPTH {
            self.depth -= 1;
            return Err(A2xReject::new(
                "a2x.too-deep",
                format!(
                    "function `{}` lowers deeper than the frozen budget {}",
                    self.facts.source_name,
                    ace_a2x_core::MAX_STRUCTURE_DEPTH
                ),
            ));
        }
        let r = self.lower_expr_inner(id, out);
        self.depth -= 1;
        r
    }

    fn lower_expr_inner(
        &mut self,
        id: hir::ExprId,
        out: &mut Vec<RStmt>,
    ) -> Result<(RExpr, Ty), A2xReject> {
        let e = self
            .facts
            .body
            .exprs
            .get(id.0 as usize)
            .ok_or_else(|| A2xReject::new("a2x.internal", "expr index out of range"))?;
        let ty = self.view.resolve_use_ty(e.ty)?;
        match &e.kind {
            hir::ExprKind::ReadLocal { local } => {
                let ty = self.local_ty(local.0)?;
                // text view/mut params pass CONTENT (`&'a str` at the
                // ABI) — their reads are already content views, never
                // owner values, so consumers must not wrap `.as_str()`
                let is_content_param = matches!(ty, Ty::Str | Ty::StrOwned)
                    && matches!(
                        self.facts.body.locals[local.0 as usize].role,
                        hir::LocalRole::Param
                    )
                    && *self
                        .local_modes
                        .get(&local.0)
                        .unwrap_or(&hir::ParamMode::View)
                        != hir::ParamMode::MoveOwn;
                let ty = if is_content_param { Ty::Str } else { ty };
                Ok((RExpr::Local(self.local_name(local.0)?), ty))
            }
            hir::ExprKind::Constant { value } => Ok((RExpr::I32Lit(*value), Ty::I32)),
            // PLAN-961: typed numeric constant — bit-exact payload.
            hir::ExprKind::NumericConst { ty: bty, bits } => {
                let t = builtin_ty(*bty)?;
                let lit = num_lit(*bty, *bits)?;
                Ok((lit, t))
            }
            // PLAN-961: conversion through the frozen matrix helper.
            hir::ExprKind::Cast { operand, to } => {
                let (v, from) = self.lower_expr(*operand, out)?;
                let from_b = ty_builtin(from).ok_or_else(|| {
                    A2xReject::unsupported_type(format!(
                        "in `{}`: cast source {from:?} is not a numeric builtin",
                        self.facts.name
                    ))
                })?;
                if from_b == *to && from == builtin_ty(*to)? {
                    return Ok((v, from));
                }
                let func = conv_helper(from_b, *to)?;
                Ok((
                    RExpr::Checked {
                        func,
                        args: vec![v],
                    },
                    builtin_ty(*to)?,
                ))
            }
            hir::ExprKind::StrLit { value } => match ty {
                // owned promotion context (AP-4): an allocation
                Ty::StrOwned => Ok((
                    RExpr::StrFn {
                        func: "a2x_str_from_lit".to_string(),
                        args: vec![RExpr::StrLit(value.clone())],
                    },
                    Ty::StrOwned,
                )),
                Ty::Str => Ok((RExpr::StrLit(value.clone()), Ty::Str)),
                other => Err(A2xReject::unsupported_type(format!(
                    "string literal typed `{}`",
                    other.as_str()
                ))),
            },
            hir::ExprKind::CharLit { scalar } => {
                let c = char::from_u32(*scalar).ok_or_else(|| {
                    A2xReject::new("a2x.internal", "invalid scalar in checked CharLit")
                })?;
                Ok((RExpr::CharLit(c), Ty::Char))
            }
            hir::ExprKind::Binary { op, lhs, rhs, .. } => {
                let lt = self
                    .view
                    .resolve_use_ty(self.facts.body.exprs[lhs.0 as usize].ty)?;
                let rt = self
                    .view
                    .resolve_use_ty(self.facts.body.exprs[rhs.0 as usize].ty)?;
                // text equality: full bytes, no normalization (pure)
                if matches!(op, hir::BinOp::Eq | hir::BinOp::Ne) && lt.is_text() {
                    let (l, _) = self.lower_view_value(*lhs, out)?;
                    let (r, _) = self.lower_view_value(*rhs, out)?;
                    let l = self.as_str_form(l, lt);
                    let r = self.as_str_form(r, rt);
                    return Ok((
                        RExpr::StrCmp {
                            eq: matches!(op, hir::BinOp::Eq),
                            lhs: Box::new(l),
                            rhs: Box::new(r),
                        },
                        Ty::Bool,
                    ));
                }
                let (l, _) = self.lower_pure(*lhs, out)?;
                let (r, _) = self.lower_pure(*rhs, out)?;
                match op {
                    hir::BinOp::AddI32 => Ok((arith("a2x_add", l, r), Ty::I32)),
                    hir::BinOp::SubI32 => Ok((arith("a2x_sub", l, r), Ty::I32)),
                    hir::BinOp::MulI32 => Ok((arith("a2x_mul", l, r), Ty::I32)),
                    hir::BinOp::DivI32 => Ok((arith("a2x_div", l, r), Ty::I32)),
                    hir::BinOp::RemI32 => Ok((arith("a2x_rem", l, r), Ty::I32)),
                    hir::BinOp::LtI32 => Ok((cmp(CmpOp::Lt, l, r), Ty::Bool)),
                    hir::BinOp::LeI32 => Ok((cmp(CmpOp::Le, l, r), Ty::Bool)),
                    hir::BinOp::GtI32 => Ok((cmp(CmpOp::Gt, l, r), Ty::Bool)),
                    hir::BinOp::GeI32 => Ok((cmp(CmpOp::Ge, l, r), Ty::Bool)),
                    hir::BinOp::Eq => Ok((cmp(CmpOp::Eq, l, r), Ty::Bool)),
                    hir::BinOp::Ne => Ok((cmp(CmpOp::Ne, l, r), Ty::Bool)),
                    hir::BinOp::Num { op, ty } => self.num_bin(*op, *ty, l, r),
                }
            }
            hir::ExprKind::Unary { op, operand } => {
                let (o, _) = self.lower_pure(*operand, out)?;
                match op {
                    hir::UnaryOp::NegI32 => Ok((
                        RExpr::Checked {
                            func: "a2x_neg",
                            args: vec![o],
                        },
                        Ty::I32,
                    )),
                    hir::UnaryOp::NotBool => Ok((RExpr::Not(Box::new(o)), Ty::Bool)),
                    // PLAN-961: typed negation (signed checked / float
                    // sign flip; unsigned was rejected at bind).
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
                        Ok((
                            RExpr::Checked {
                                func,
                                args: vec![o],
                            },
                            builtin_ty(*bty)?,
                        ))
                    }
                }
            }
            hir::ExprKind::Logical { op, lhs, rhs } => {
                // LHS always evaluates: its preludes go to the outer stream.
                let (l, _) = self.lower_pure(*lhs, out)?;
                // RHS is lazy: its preludes AND its view-temp frees live
                // inside the side block, scoped by the entry mark so the
                // side never takes an OUTER consumer's temps and an
                // untaken side allocates/frees nothing (PLAN-931).
                let mark = self.pending_frees.len();
                let mut side = Vec::new();
                let (mut r, rty) = self.lower_pure(*rhs, &mut side)?;
                if self.pending_frees.len() > mark {
                    // the side's value is the block tail expression: pin it
                    // so its operand temps free INSIDE the block, after
                    // their real consumer
                    let t = self.fresh_temp();
                    side.push(RStmt::Let {
                        name: t.clone(),
                        ty: rty,
                        mutable: false,
                        init: r,
                    });
                    r = RExpr::Local(t);
                    self.drain_since(mark, &mut side);
                }
                let block = RBlock {
                    stmts: side,
                    value: r,
                };
                match op {
                    hir::LogicOp::And => Ok((
                        RExpr::AndSC {
                            lhs: Box::new(l),
                            rhs: Box::new(block),
                        },
                        Ty::Bool,
                    )),
                    hir::LogicOp::Or => Ok((
                        RExpr::OrSC {
                            lhs: Box::new(l),
                            rhs: Box::new(block),
                        },
                        Ty::Bool,
                    )),
                }
            }
            hir::ExprKind::Call {
                callee,
                eval_args,
                bindings,
            } => {
                let target_id = callee.0 as usize;
                // PLAN-1249: the checked text-scan intrinsics map to the
                // record/text runtime's scan helpers (the same table the
                // collections lowerer has used since PLAN-1115 T-05). They
                // ride the trace-def list, so this must precede the
                // argument-free trace-mark arm below. Kept in a cold fn: this
                // is the depth-budgeted recursive frame.
                if let Some(sym) = self.view.text_scan_symbol(target_id) {
                    return self.lower_text_scan_call(sym, eval_args, out, ty);
                }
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
                    return Ok((RExpr::Trace { func }, Ty::I32));
                }
                // PLAN-967 (AXR0): a foreign callee bridges through the
                // generated wrapper (same shim exports; A2xResult shape).
                if let Some(decl) = self.view.foreign_by_def(target_id) {
                    if decl.is_event() && !self.view.has_sched_ops() {
                        return Err(A2xReject::new(
                            "a2r.foreign-unsupported",
                            format!(
                                "foreign event entry `{}` requires a scheduler module",
                                decl.name
                            ),
                        ));
                    }
                    return self.lower_foreign_call_expr(target_id, &eval_args, out);
                }
                // PLAN-1103: AGE resource/value constructors on the package
                // lane — pure constructors become nominal record values; the
                // host-identity ops go through the bound host table.
                if let Some(sym) = self.view.resource_symbol(target_id) {
                    let sym = sym.to_string();
                    return self.lower_age_resource_call(&sym, eval_args, out);
                }
                // PLAN-1041: a platform-operation intrinsic maps to its
                // runtime stub (a2x_io_* / a2x_mem_* in the appended
                // platform runtime); str params lower as views, ints pure.
                if let Some(sym) = self.view.platform_symbol(target_id) {
                    return self.lower_platform_call(sym, eval_args, out);
                }
                // PLAN-968: the scheduler surface's intrinsics map to the
                // appended scheduler runtime (threads + bounded channels,
                // the same observable semantics as the AV lane).
                if let Some(sym) = self.view.sched_symbol(target_id) {
                    return self.lower_sched_call(sym, target_id, eval_args, out);
                }
                // PLAN-981（D-981-MODULE-GLOBAL-A2R）：module.global 访问器 →
                // static 读/写（放行以 facts plan 在场为前提，见视图）。
                if let Some((sym, is_set)) = self.view.global_accessor(target_id) {
                    let sym = sym.to_string();
                    return self.lower_global_accessor(&sym, is_set, eval_args, out);
                }
                // AGE graphics host service (HostAlgorithm/HostIdentity).
                if let Some(sym) = self.view.gfx_symbol(target_id) {
                    let sym = sym.to_string();
                    let (expr, ty) = self.lower_age_resource_call(&sym, eval_args, out)?;
                    return Ok((expr, ty));
                }
                // PLAN-1190 (W3 A2R): widget-host storage and clock intrinsics.
                if let Some(sym) = self.view.widget_host_symbol(target_id) {
                    let sym = sym.to_string();
                    return self.lower_widget_host_call(&sym, eval_args, out);
                }
                // Internal function/method or fragment external.
                let (rust_name, target_params, result_ty) =
                    if let Some(t) = self.view.fn_by_def(target_id) {
                        (rust_name_of(t), t.params.clone(), t.result)
                    } else if let Some(x) = self.view.external_by_def(target_id) {
                        // PLAN-931: fragment externals carry their VERIFIED
                        // param modes (a callee mode change is a dependency
                        // change, not a rendering detail) — consume the
                        // checked facts, never a default View
                        (
                            match x.kind {
                                FnKind::Free => rust_fn_name(&x.source_name),
                                FnKind::Method { .. } => rust_method_name(&x.source_name),
                            },
                            x.params
                                .iter()
                                .zip(x.modes.iter())
                                .map(|(ty, mode)| ace_a2x_core::ParamFacts {
                                    name: String::new(),
                                    ty: *ty,
                                    mode: *mode,
                                })
                                .collect(),
                            x.result,
                        )
                    } else {
                        return Err(A2xReject::unsupported_expr(format!(
                            "call target def #{} is not an admitted function",
                            target_id
                        )));
                    };
                // Source order first: EVERY argument pins at its
                // source-order position (single evaluation, effects before
                // placement) — owning args pin as owning values, view args
                // of owned text as view-consumed temporaries.
                let n = target_params.len();
                let mode_of_arg = |arg_idx: u32| -> hir::ParamMode {
                    bindings
                        .iter()
                        .find(|b| b.arg == arg_idx)
                        .and_then(|b| target_params.get(b.param as usize))
                        .map(|p| p.mode)
                        .unwrap_or(hir::ParamMode::View)
                };
                let mut slots: Vec<(RExpr, Ty)> = Vec::with_capacity(eval_args.len());
                for (i, &arg) in eval_args.iter().enumerate() {
                    let mode = mode_of_arg(i as u32);
                    let pty = bindings
                        .iter()
                        .find(|b| b.arg == i as u32)
                        .and_then(|b| target_params.get(b.param as usize))
                        .map(|p| p.ty)
                        .unwrap_or(Ty::I32);
                    let view_owned =
                        matches!(mode, hir::ParamMode::View | hir::ParamMode::MutBorrow)
                            && matches!(pty, Ty::StrOwned);
                    let (v, aty) = if view_owned {
                        self.lower_view_value(arg, out)?
                    } else {
                        self.lower_pure(arg, out)?
                    };
                    slots.push((v, aty));
                }
                // Placement by the binding map, in param order, legalized
                // per the target param's mode and the argument's type.
                let mut placed: Vec<Option<(RExpr, Ty)>> = vec![None; n];
                for b in bindings {
                    let arg = slots.get(b.arg as usize).cloned().ok_or_else(|| {
                        A2xReject::new("a2x.internal", "binding arg index out of range")
                    })?;
                    let p = b.param as usize;
                    if p >= n {
                        return Err(A2xReject::new(
                            "a2x.internal",
                            "binding param index out of range",
                        ));
                    }
                    if placed[p].is_some() {
                        return Err(A2xReject::new("a2x.internal", "duplicate param binding"));
                    }
                    placed[p] = Some(arg);
                }
                let mut args = Vec::with_capacity(n);
                for (i, p) in placed.into_iter().enumerate() {
                    let (raw, aty) = p.ok_or_else(|| {
                        A2xReject::new(
                            "a2x.internal",
                            format!(
                                "param #{} of call target def #{} left unbound",
                                i, target_id
                            ),
                        )
                    })?;
                    let mode = target_params[i].mode;
                    let pty = target_params[i].ty;
                    args.push(self.legalize_arg(raw, aty, mode, pty));
                }
                Ok((
                    RExpr::Call {
                        func: rust_name,
                        args,
                    },
                    result_ty,
                ))
            }
            // ---- PLAN-902 text operations ----
            hir::ExprKind::TextLen { operand } => {
                let (v, vt) = self.lower_view_value(*operand, out)?;
                Ok((
                    RExpr::StrFn {
                        func: "a2x_str_len".to_string(),
                        args: vec![self.as_str_form(v, vt)],
                    },
                    Ty::I32,
                ))
            }
            hir::ExprKind::TextLenBytes { operand } => {
                let (v, vt) = self.lower_view_value(*operand, out)?;
                Ok((
                    RExpr::StrFn {
                        func: "a2x_str_len_bytes".to_string(),
                        args: vec![self.as_str_form(v, vt)],
                    },
                    Ty::I32,
                ))
            }
            hir::ExprKind::TextCharAt { operand, index } => {
                let (v, vt) = self.lower_view_value(*operand, out)?;
                let (i, _) = self.lower_pure(*index, out)?;
                Ok((
                    RExpr::StrFn {
                        func: "a2x_str_char_at".to_string(),
                        args: vec![self.as_str_form(v, vt), i],
                    },
                    Ty::Char,
                ))
            }
            hir::ExprKind::TextSlice {
                operand,
                start,
                end,
            } => {
                let (v, vt) = self.lower_view_value(*operand, out)?;
                let (s, _) = self.lower_pure(*start, out)?;
                let (e, _) = self.lower_pure(*end, out)?;
                Ok((
                    RExpr::StrFn {
                        func: "a2x_str_slice".to_string(),
                        args: vec![self.as_str_form(v, vt), s, e],
                    },
                    Ty::Str,
                ))
            }
            hir::ExprKind::TextConcat { lhs, rhs } => {
                let (l, lt) = self.lower_view_value(*lhs, out)?;
                let (r, rt) = self.lower_view_value(*rhs, out)?;
                Ok((
                    RExpr::StrFn {
                        func: "a2x_str_concat".to_string(),
                        args: vec![self.as_str_form(l, lt), self.as_str_form(r, rt)],
                    },
                    Ty::StrOwned,
                ))
            }
            hir::ExprKind::TextClone { operand } => {
                let (v, vt) = self.lower_view_value(*operand, out)?;
                Ok((
                    RExpr::StrFn {
                        func: "a2x_str_clone".to_string(),
                        args: vec![self.as_str_form(v, vt)],
                    },
                    Ty::StrOwned,
                ))
            }
            // PLAN-964 (L-22/FStr): I32 → decimal owned Str.
            hir::ExprKind::TextDisplay { operand } => {
                let (v, ty) = self.lower_pure(*operand, out)?;
                let func = match ty {
                    Ty::Bool => "a2x_str_display_bool",
                    Ty::I32 => "a2x_str_display_i32",
                    Ty::F32 => "a2x_str_display_f32",
                    Ty::F64 => "a2x_str_display_f64",
                    other => {
                        return Err(A2xReject::unsupported_expr(format!(
                            "text display of `{}` is not wired on the Rust lane",
                            other.as_str()
                        )))
                    }
                };
                Ok((
                    RExpr::StrFn {
                        func: func.to_string(),
                        args: vec![v],
                    },
                    Ty::StrOwned,
                ))
            }
            hir::ExprKind::TextToOwned { operand } => {
                let (v, vt) = self.lower_view_value(*operand, out)?;
                Ok((
                    RExpr::StrFn {
                        func: "a2x_str_to_owned".to_string(),
                        args: vec![self.as_str_form(v, vt)],
                    },
                    Ty::StrOwned,
                ))
            }
            hir::ExprKind::TextToBorrowed { operand } => {
                let (v, vt) = self.lower_view_value(*operand, out)?;
                Ok((self.as_str_form(v, vt), Ty::Str))
            }
            hir::ExprKind::CharToCodepoint { operand } => {
                let (v, _) = self.lower_pure(*operand, out)?;
                Ok((RExpr::CharToI32 { inner: Box::new(v) }, Ty::I32))
            }
            hir::ExprKind::CharFromCodepoint { operand } => {
                let (v, _) = self.lower_pure(*operand, out)?;
                Ok((
                    RExpr::StrFn {
                        func: "a2x_char_from_codepoint".to_string(),
                        args: vec![v],
                    },
                    Ty::Char,
                ))
            }
            // PLAN-975 B1: `c.to(Str)` — char materialized as a fresh
            // owned 1-scalar Str (the shared decode/parse primitive).
            hir::ExprKind::TextFromChar { operand } => {
                let (v, _) = self.lower_pure(*operand, out)?;
                Ok((
                    RExpr::StrFn {
                        func: "a2x_str_from_char".to_string(),
                        args: vec![v],
                    },
                    Ty::StrOwned,
                ))
            }
            // ---- PLAN-902 record operations ----
            hir::ExprKind::RecordCtor {
                record,
                eval_args,
                bindings,
            } => {
                let rec = self.view.record(record.0).ok_or_else(|| {
                    A2xReject::new("a2x.internal", "unknown record type in RecordCtor")
                })?;
                // source-order evaluation (pins), then placement
                let mut slots: Vec<RExpr> = Vec::with_capacity(eval_args.len());
                for &a in eval_args {
                    let (v, _) = self.lower_pure(a, out)?;
                    slots.push(v);
                }
                let mut fields: Vec<Option<(String, RExpr)>> = vec![None; rec.fields.len()];
                for b in bindings {
                    let v = slots.get(b.arg as usize).cloned().ok_or_else(|| {
                        A2xReject::new("a2x.internal", "ctor arg index out of range")
                    })?;
                    let f = b.field as usize;
                    if f >= rec.fields.len() {
                        return Err(A2xReject::new("a2x.internal", "ctor field out of range"));
                    }
                    if fields[f].is_some() {
                        return Err(A2xReject::new("a2x.internal", "duplicate ctor binding"));
                    }
                    fields[f] = Some((format!("f_{}", sanitize(&rec.fields[f].name)), v));
                }
                let mut placed = Vec::with_capacity(fields.len());
                for (i, f) in fields.into_iter().enumerate() {
                    placed.push(f.ok_or_else(|| {
                        A2xReject::new("a2x.internal", format!("ctor field #{} left unbound", i))
                    })?);
                }
                Ok((
                    RExpr::RecCtor {
                        record: rust_record_name(&rec.name),
                        fields: placed,
                    },
                    ty,
                ))
            }
            hir::ExprKind::FieldGet { base, path } => {
                let (b, _) = self.lower_pure(*base, out)?;
                let root_ty = self
                    .view
                    .resolve_use_ty(self.facts.body.exprs[base.0 as usize].ty)?;
                let ids: Vec<u32> = path.iter().map(|f| f.0).collect();
                let names = self.field_names_of(root_ty, &ids)?;
                // the returned type is the FIELD's declared type (the Rust
                // REPRESENTATION truth): a Str field reads as a view but
                // renders as an owner place (`l_w.f_inner: A2xStr`), so
                // consumers convert by representation, not by view type
                let mut field_ty = ty;
                let mut cur = root_ty;
                for fid in &ids {
                    let Ty::Record(tid) = cur else { break };
                    let Some(rec) = self.view.record(tid) else {
                        break;
                    };
                    match rec.fields.get(*fid as usize) {
                        Some(f) => {
                            field_ty = f.ty;
                            cur = f.ty;
                        }
                        None => break,
                    }
                }
                Ok((
                    RExpr::FieldPath {
                        base: Box::new(b),
                        path: names,
                    },
                    field_ty,
                ))
            }
            hir::ExprKind::BorrowView { base } => {
                let (v, _) = self.lower_pure(*base, out)?;
                Ok((RExpr::Ref { inner: Box::new(v) }, ty))
            }
            hir::ExprKind::BorrowMut { local } => {
                let name = self.local_name(local.0)?;
                Ok((
                    RExpr::RefMut {
                        inner: Box::new(RExpr::Local(name)),
                    },
                    ty,
                ))
            }
            hir::ExprKind::Move { inner } => {
                // whole-root ownership transfer: the Rust move IS the
                // transfer; the source dies here (verifier-enforced).
                let (v, t) = self.lower_expr(*inner, out)?;
                if !matches!(v, RExpr::Local(_)) {
                    return Err(A2xReject::unsupported_expr(
                        "`.move` wrapper must wrap a whole-local read",
                    ));
                }
                Ok((v, t))
            }
            hir::ExprKind::RecordClone { record, base } => {
                // explicit DEEP clone (PLAN-782): one allocation per
                // non-empty owned Str field, scalars copied — emitted as a
                // per-record generated helper (fallible: Resource).
                let rec = self.view.record(record.0).ok_or_else(|| {
                    A2xReject::new("a2x.internal", "unknown record type in RecordClone")
                })?;
                if !self.clones.contains(&record.0) {
                    self.clones.push(record.0);
                }
                let (b, bty) = self.lower_view_value(*base, out)?;
                let b = match bty {
                    Ty::Record(_) => RExpr::Ref { inner: Box::new(b) },
                    _ => RExpr::Ref { inner: Box::new(b) },
                };
                Ok((
                    RExpr::StrFn {
                        func: format!("a2x_rt_clone_{}", rust_record_name(&rec.name)),
                        args: vec![b],
                    },
                    Ty::Record(record.0),
                ))
            }
            other => Err(A2xReject::unsupported_expr(format!(
                "in `{}`: expression kind `{:?}` is outside the compute surface",
                self.facts.name, other
            ))),
        }
    }

    /// Legalize a placed call argument against its target param's mode and
    /// the argument's own type. Text view/mut params take content views
    /// (`&str`); MOVE text params take the owned value itself — the Rust
    /// move IS the ownership transfer (the callee cleans it at its exits;
    /// PLAN-931: never force an owned move arg down to a content view);
    /// record views borrow the place; record mut params take the
    /// exclusive borrow; move params take the value (Rust move).
    fn legalize_arg(&self, raw: RExpr, aty: Ty, mode: hir::ParamMode, pty: Ty) -> RExpr {
        match (mode, pty) {
            // move text params: the owned argument transfers BY VALUE
            (hir::ParamMode::MoveOwn, Ty::Str | Ty::StrOwned) => raw,
            // text view AND mut-text params borrow CONTENT: mut text is an
            // exclusive view whose exclusivity the verifier already proved
            // at the call sites (774 D-04) — no runtime mutation surface
            // exists for text, so a shared view is observationally complete
            (_, Ty::Str | Ty::StrOwned) => match aty {
                Ty::StrOwned => RExpr::AsStr {
                    val: Box::new(raw),
                    owned: true,
                },
                _ => raw,
            },
            (hir::ParamMode::View, Ty::Record(_)) => match raw {
                RExpr::Ref { .. } => raw,
                other => RExpr::Ref {
                    inner: Box::new(other),
                },
            },
            (hir::ParamMode::MutBorrow, Ty::Record(_)) => match raw {
                RExpr::RefMut { .. } | RExpr::Ref { .. } => raw,
                other => RExpr::RefMut {
                    inner: Box::new(other),
                },
            },
            _ => raw,
        }
    }

    /// Field names of a path rooted at an expression type (reads); the
    /// path is declaration indices (HIR FieldId payloads or plan paths).
    fn field_names_of(&self, root_ty: Ty, path: &[u32]) -> Result<Vec<String>, A2xReject> {
        let mut names = Vec::with_capacity(path.len());
        let mut cur = root_ty;
        for fid in path {
            let Ty::Record(tid) = cur else {
                return Err(A2xReject::new(
                    "a2x.internal",
                    "field path traverses a non-record type",
                ));
            };
            let rec = self
                .view
                .record(tid)
                .ok_or_else(|| A2xReject::new("a2x.internal", "unknown record type"))?;
            let fld = rec
                .fields
                .get(*fid as usize)
                .ok_or_else(|| A2xReject::new("a2x.internal", "field index out of range"))?;
            names.push(format!("f_{}", sanitize(&fld.name)));
            cur = fld.ty;
        }
        Ok(names)
    }

    /// Lower a subexpression and pin its effectful root into a temporary so
    /// the caller receives a side-effect-free value (source-order, exactly
    /// once). Pure roots pass through unchanged. The pin Let is the REAL
    /// consumer of any view temps this value's operands registered since
    /// the entry mark: they free right after it; temps of outer
    /// consumers-in-flight stay alive.
    /// PLAN-1041: lower a platform-operation intrinsic call to its Rust
    /// runtime stub. Arg kinds come from the shared source-op table.
    /// PLAN-968: lower one scheduler-surface intrinsic call to the
    /// appended scheduler runtime (threads + bounded channels — the same
    /// observable semantics as the AV lane: FIFO mailboxes, bounded
    /// backpressure, ask/reply futures, sleeps, orderly stop drain).
    #[allow(clippy::too_many_lines)]
    fn lower_sched_call(
        &mut self,
        symbol: &str,
        def_id: usize,
        eval_args: &[hir::ExprId],
        out: &mut Vec<RStmt>,
    ) -> Result<(RExpr, Ty), A2xReject> {
        use ace_a2x_core::Ty as VTy;

        // Console print spellings (scheduler modules): println!/eprintln!
        // through runtime helpers.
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
                (false, "str.v1") => "a2x_eprint_str",
                (false, "i32.v1") => "a2x_eprint_i32",
                (false, "bool.v1") => "a2x_eprint_bool",
                _ => {
                    return Err(A2xReject::unsupported_expr(format!(
                        "console intrinsic `{symbol}` is outside the scheduler surface"
                    )))
                }
            };
            let (arg, _ty) = self.lower_expr(eval_args[0], out)?;
            return Ok((
                RExpr::PlainCall {
                    func: helper.to_string(),
                    args: vec![arg],
                },
                VTy::Unit,
            ));
        }

        let Some(Ok((sig_params, _sig_result))) = self.view.sched_sig_types(def_id) else {
            return Err(A2xReject::new(
                "a2x.internal",
                format!("scheduler intrinsic `{symbol}` lacks its fn-type seam"),
            ));
        };

        // Lower the call arguments (source order).
        let mut args = Vec::with_capacity(eval_args.len());
        for a in eval_args {
            let (e, _t) = self.lower_expr(*a, out)?;
            args.push(e);
        }
        let wrap = |e: RExpr, ty: &VTy| -> RExpr {
            let f = match ty {
                VTy::I32 => "a2x_v_i",
                VTy::Bool => "a2x_v_b",
                VTy::Str | VTy::StrOwned => "a2x_v_s",
                _ => "a2x_v_i",
            };
            RExpr::PlainCall {
                func: f.to_string(),
                args: vec![e],
            }
        };
        let unwrap = |e: RExpr, ty: &VTy| -> RExpr {
            let f = match ty {
                VTy::I32 => "a2x_un_i",
                VTy::Bool => "a2x_un_b",
                VTy::Str | VTy::StrOwned => "a2x_un_s",
                VTy::Unit => "a2x_un_unit",
                _ => "a2x_un_i",
            };
            RExpr::PlainCall {
                func: f.to_string(),
                args: vec![e],
            }
        };
        let rest = symbol.strip_prefix("__sched_").unwrap_or(symbol);

        if rest == "sleep" || rest == "stop" {
            return Ok((
                RExpr::PlainCall {
                    func: format!("a2x_sched_{rest}"),
                    args,
                },
                VTy::I32,
            ));
        }
        if rest.starts_with("send_") {
            let m = wrap(args[1].clone(), &sig_params[1]);
            return Ok((
                RExpr::PlainCall {
                    func: "a2x_sched_send".to_string(),
                    args: vec![args[0].clone(), m],
                },
                VTy::I32,
            ));
        }
        if rest.starts_with("ask_") {
            let m = wrap(args[1].clone(), &sig_params[1]);
            return Ok((
                RExpr::PlainCall {
                    func: "a2x_sched_ask".to_string(),
                    args: vec![args[0].clone(), m],
                },
                VTy::I32,
            ));
        }
        if rest.starts_with("reply_") {
            let v = wrap(args[0].clone(), &sig_params[0]);
            return Ok((
                RExpr::PlainCall {
                    func: "a2x_sched_reply".to_string(),
                    args: vec![v],
                },
                VTy::I32,
            ));
        }
        if rest.starts_with("await_") {
            // result type = the task's reply type (the import seam's
            // declared result).
            let unwrapped = unwrap(
                RExpr::PlainCall {
                    func: "a2x_sched_await".to_string(),
                    args: vec![args[0].clone()],
                },
                &self.view.sched_sig_types(def_id).unwrap().unwrap().1,
            );
            let ty = self.view.sched_sig_types(def_id).unwrap().unwrap().1;
            return Ok((unwrapped, ty));
        }
        if rest.starts_with("recv_") {
            let ty = self.view.sched_sig_types(def_id).unwrap().unwrap().1;
            let unwrapped = unwrap(
                RExpr::PlainCall {
                    func: "a2x_sched_recv".to_string(),
                    args: Vec::new(),
                },
                &ty,
            );
            return Ok((unwrapped, ty));
        }
        if rest.starts_with("port_") {
            return Ok((
                RExpr::PlainCall {
                    func: "a2x_sched_port".to_string(),
                    args: Vec::new(),
                },
                VTy::I32,
            ));
        }
        if rest.starts_with("stopping_") {
            return Ok((
                RExpr::PlainCall {
                    func: "a2x_sched_stopping".to_string(),
                    args: Vec::new(),
                },
                VTy::Bool,
            ));
        }
        if let Some(t) = rest.strip_prefix("spawn_") {
            // args: [name-str, capacity, inits...]; the driver fn runs on
            // the task thread through a synthesized adapter.
            let cap = args[1].clone();
            let mut vals = Vec::new();
            for (k, a) in args[2..].iter().enumerate() {
                vals.push(wrap(a.clone(), &sig_params[2 + k]));
            }
            let driver_call = format!("__sched_task_adapter_{t}");
            out.push(RStmt::RawFn {
                text: self.sched_task_adapter_fn(t, &sig_params[2..]),
            });
            return Ok((
                RExpr::PlainCall {
                    func: "a2x_sched_spawn".to_string(),
                    args: vec![
                        cap,
                        RExpr::PlainCall {
                            func: "a2x_sched_vec".to_string(),
                            args: vals,
                        },
                        RExpr::Local(driver_call),
                    ],
                },
                VTy::I32,
            ));
        }
        if let Some(rest2) = rest.strip_prefix("go_") {
            // go_<fn-index>_<name>: args [name-str, fn args...]
            let name = rest2.splitn(2, '_').nth(1).unwrap_or("").to_string();
            let mut vals = Vec::new();
            for (k, a) in args[1..].iter().enumerate() {
                vals.push(wrap(a.clone(), &sig_params[1 + k]));
            }
            let adapter = format!("__sched_go_adapter_{name}");
            out.push(RStmt::RawFn {
                text: self.sched_go_adapter_fn(&name, &sig_params[1..]),
            });
            return Ok((
                RExpr::PlainCall {
                    func: "a2x_sched_go".to_string(),
                    args: vec![
                        RExpr::PlainCall {
                            func: "a2x_sched_vec".to_string(),
                            args: vals,
                        },
                        RExpr::Local(adapter),
                    ],
                },
                VTy::I32,
            ));
        }
        Err(A2xReject::unsupported_expr(format!(
            "scheduler intrinsic `{symbol}` is outside the a2r support domain"
        )))
    }

    /// PLAN-968: the synthesized `fn(Vec<SchedValue>)` adapter that runs a
    /// task's driver with typed initializers.
    fn sched_task_adapter_fn(&self, task: &str, field_tys: &[ace_a2x_core::Ty]) -> String {
        let driver = format!("__task_{task}");
        let mut body = String::new();
        body.push_str(&format!(
            "fn __sched_task_adapter_{task}(a: ::std::vec::Vec<a2x_runtime::SchedValue>) {{\n"
        ));
        if field_tys.is_empty() {
            body.push_str(&format!("    let _ = a;\n    let _ = {driver}();\n"));
        } else {
            let mut call = format!("{driver}(");
            for (k, t) in field_tys.iter().enumerate() {
                let un = match t {
                    ace_a2x_core::Ty::Bool => "a2x_un_b",
                    ace_a2x_core::Ty::Str | ace_a2x_core::Ty::StrOwned => "a2x_un_s",
                    _ => "a2x_un_i",
                };
                if k > 0 {
                    call.push_str(", ");
                }
                call.push_str(&format!("{un}(a[{k}].clone())"));
            }
            call.push(')');
            body.push_str(&format!("    let _ = {call};\n"));
        }
        body.push_str("}\n");
        body
    }

    /// PLAN-968: the synthesized `fn(Vec<SchedValue>)` adapter for a `go`
    /// call (fire-and-forget fn run).
    fn sched_go_adapter_fn(&self, name: &str, param_tys: &[ace_a2x_core::Ty]) -> String {
        let mut body = String::new();
        body.push_str(&format!(
            "fn __sched_go_adapter_{name}(a: ::std::vec::Vec<a2x_runtime::SchedValue>) {{\n"
        ));
        if param_tys.is_empty() {
            body.push_str(&format!("    let _ = a;\n    let _ = {name}();\n"));
        } else {
            let mut call = format!("{name}(");
            for (k, t) in param_tys.iter().enumerate() {
                let un = match t {
                    ace_a2x_core::Ty::Bool => "a2x_un_b",
                    ace_a2x_core::Ty::Str | ace_a2x_core::Ty::StrOwned => "a2x_un_s",
                    _ => "a2x_un_i",
                };
                if k > 0 {
                    call.push_str(", ");
                }
                call.push_str(&format!("{un}(a[{k}].clone())"));
            }
            call.push(')');
            body.push_str(&format!("    let _ = {call};\n"));
        }
        body.push_str("}\n");
        body
    }

    fn lower_platform_call(
        &mut self,
        symbol: &str,
        eval_args: &[hir::ExprId],
        out: &mut Vec<RStmt>,
    ) -> Result<(RExpr, Ty), A2xReject> {
        use ace_core::source::platform_io as pio;
        use ace_core::source::resolve::VT;
        // The symbol is auto.platform.<family>.<callee>.v1 — the shared
        // table is the single source of truth for the callee spelling.
        let op = pio::PLATFORM_SOURCE_OPS
            .iter()
            .find(|o| o.symbol == symbol)
            .ok_or_else(|| {
                A2xReject::unsupported_expr(format!(
                    "platform operation `{symbol}` has no runtime stub"
                ))
            })?;
        let func = platform_rt_fn_name(op.callee);
        let mut args = Vec::with_capacity(eval_args.len());
        for (i, &a) in eval_args.iter().enumerate() {
            let pty = op.params.get(i).copied().unwrap_or(VT::I32);
            if matches!(pty, VT::Str) {
                let (v, vt) = self.lower_view_value(a, out)?;
                args.push(self.as_str_form(v, vt));
            } else {
                let (v, _) = self.lower_pure(a, out)?;
                args.push(v);
            }
        }
        Ok((RExpr::PlainCall { func, args }, Ty::I32))
    }

    /// PLAN-1190 (W3 A2R): lower `storage.get` / `storage.set` / `Time.now_sec`
    /// onto the module's widget-host runtime helpers.
    fn lower_widget_host_call(
        &mut self,
        symbol: &str,
        eval_args: &[hir::ExprId],
        out: &mut Vec<RStmt>,
    ) -> Result<(RExpr, Ty), A2xReject> {
        if let Some(op) = crate::module::widget_import(symbol) {
            use ace_core::source::resolve::VT;
            let mut args = Vec::new();
            for (arg, ty) in eval_args.iter().zip(op.params) {
                let (value, found) = self.lower_view_value(*arg, out)?;
                args.push(if *ty == VT::Str {
                    self.as_str_form(value, found)
                } else {
                    value
                });
            }
            let ret = match op.result {
                VT::Unit => Ty::Unit,
                VT::I32 => Ty::I32,
                VT::I64 => Ty::I64,
                VT::Bool => Ty::Bool,
                VT::StrOwned => Ty::StrOwned,
                _ => {
                    return Err(A2xReject::unsupported_op(format!(
                        "unsupported A2R widget output for {symbol}"
                    )));
                }
            };
            return Ok((
                RExpr::Call {
                    func: crate::module::widget_import_name(symbol),
                    args,
                },
                ret,
            ));
        }
        match symbol {
            "auto.widget.storage.get.v1" => {
                if eval_args.len() != 1 {
                    return Err(A2xReject::unsupported_expr(format!(
                        "`storage.get` expects 1 argument, got {}",
                        eval_args.len()
                    )));
                }
                let (k, kt) = self.lower_view_value(eval_args[0], out)?;
                let key = self.as_str_form(k, kt);
                Ok((
                    RExpr::Call {
                        func: "a2x_widget_storage_get".to_string(),
                        args: vec![key],
                    },
                    Ty::StrOwned,
                ))
            }
            "auto.widget.storage.set.v1" => {
                if eval_args.len() != 2 {
                    return Err(A2xReject::unsupported_expr(format!(
                        "`storage.set` expects 2 arguments, got {}",
                        eval_args.len()
                    )));
                }
                let (k, kt) = self.lower_view_value(eval_args[0], out)?;
                let key = self.as_str_form(k, kt);
                let (v, vt) = self.lower_view_value(eval_args[1], out)?;
                let val = self.as_str_form(v, vt);
                Ok((
                    RExpr::Call {
                        func: "a2x_widget_storage_set".to_string(),
                        args: vec![key, val],
                    },
                    Ty::Unit,
                ))
            }
            "auto.widget.time.now-sec.v1" => Ok((
                RExpr::Call {
                    func: "a2x_widget_time_now_sec".to_string(),
                    args: Vec::new(),
                },
                Ty::I32,
            )),
            "auto.widget.clipboard.set-text.v1" => {
                if eval_args.len() != 1 {
                    return Err(A2xReject::unsupported_expr(format!(
                        "`clipboard.set_text` expects 1 argument, got {}",
                        eval_args.len()
                    )));
                }
                let (t, tt) = self.lower_view_value(eval_args[0], out)?;
                let text = self.as_str_form(t, tt);
                Ok((
                    RExpr::Call {
                        func: "a2x_widget_clipboard_set_text".to_string(),
                        args: vec![text],
                    },
                    Ty::Bool,
                ))
            }
            "auto.http.get.v1" | "auto.http.delete.v1" => {
                if eval_args.len() != 1 {
                    return Err(A2xReject::unsupported_expr(format!(
                        "`{symbol}` expects 1 argument, got {}",
                        eval_args.len()
                    )));
                }
                let (u, ut) = self.lower_view_value(eval_args[0], out)?;
                let url = self.as_str_form(u, ut);
                let func = if symbol == "auto.http.get.v1" {
                    "a2x_widget_http_get"
                } else {
                    "a2x_widget_http_delete"
                };
                Ok((
                    RExpr::Call {
                        func: func.to_string(),
                        args: vec![url],
                    },
                    Ty::StrOwned,
                ))
            }
            "auto.http.post.v1"
            | "auto.http.post-json.v1"
            | "auto.http.put.v1"
            | "auto.http.put-json.v1"
            | "auto.http.patch.v1"
            | "auto.http.patch-json.v1" => {
                if eval_args.len() != 2 {
                    return Err(A2xReject::unsupported_expr(format!(
                        "`{symbol}` expects 2 arguments, got {}",
                        eval_args.len()
                    )));
                }
                let (u, ut) = self.lower_view_value(eval_args[0], out)?;
                let url = self.as_str_form(u, ut);
                let (b, bt) = self.lower_view_value(eval_args[1], out)?;
                let body = self.as_str_form(b, bt);
                Ok((
                    RExpr::Call {
                        func: "a2x_widget_http_send".to_string(),
                        args: vec![RExpr::StrLit(symbol.to_string()), url, body],
                    },
                    Ty::StrOwned,
                ))
            }
            "auto.json.object-i32.v1" => {
                if eval_args.len() != 3 {
                    return Err(A2xReject::unsupported_expr(format!(
                        "`json.object_i32` expects 3 arguments, got {}",
                        eval_args.len()
                    )));
                }
                let (r, rt) = self.lower_view_value(eval_args[0], out)?;
                let raw = self.as_str_form(r, rt);
                let (k, kt) = self.lower_view_value(eval_args[1], out)?;
                let key = self.as_str_form(k, kt);
                let (fb, _) = self.lower_pure(eval_args[2], out)?;
                Ok((
                    RExpr::Call {
                        func: "a2x_json_object_i32".to_string(),
                        args: vec![raw, key, fb],
                    },
                    Ty::I32,
                ))
            }
            "auto.json.object-text.v1" => {
                if eval_args.len() != 3 {
                    return Err(A2xReject::unsupported_expr(format!(
                        "`json.object_text` expects 3 arguments, got {}",
                        eval_args.len()
                    )));
                }
                let (r, rt) = self.lower_view_value(eval_args[0], out)?;
                let raw = self.as_str_form(r, rt);
                let (k, kt) = self.lower_view_value(eval_args[1], out)?;
                let key = self.as_str_form(k, kt);
                let (f, ft) = self.lower_view_value(eval_args[2], out)?;
                let fb = self.as_str_form(f, ft);
                Ok((
                    RExpr::Call {
                        func: "a2x_json_object_text".to_string(),
                        args: vec![raw, key, fb],
                    },
                    Ty::StrOwned,
                ))
            }
            other => Err(A2xReject::unsupported_expr(format!(
                "widget host intrinsic `{other}` is outside the A2R runtime surface"
            ))),
        }
    }

    fn lower_pure(
        &mut self,
        id: hir::ExprId,
        out: &mut Vec<RStmt>,
    ) -> Result<(RExpr, Ty), A2xReject> {
        let mark = self.pending_frees.len();
        let (v, ty) = self.lower_expr(id, out)?;
        if v.needs_pin() {
            let t = self.fresh_temp();
            out.push(RStmt::Let {
                name: t.clone(),
                ty,
                mutable: false,
                init: v,
            });
            self.drain_since(mark, out);
            Ok((RExpr::Local(t), ty))
        } else {
            Ok((v, ty))
        }
    }

    /// Like [`lower_pure`] for OWNING positions (let/assign/return/move
    /// args): an owned pinned temporary transfers its ownership onward, so
    /// it is NOT registered for a free; its operand temps free right after
    /// the pin like [`lower_pure`].
    fn lower_move_value(
        &mut self,
        id: hir::ExprId,
        out: &mut Vec<RStmt>,
    ) -> Result<(RExpr, Ty), A2xReject> {
        let mark = self.pending_frees.len();
        let (v, ty) = self.lower_expr(id, out)?;
        if v.needs_pin() {
            let t = self.fresh_temp();
            out.push(RStmt::Let {
                name: t.clone(),
                ty,
                mutable: false,
                init: v,
            });
            self.drain_since(mark, out);
            Ok((RExpr::Local(t), ty))
        } else {
            Ok((v, ty))
        }
    }

    /// Like [`lower_pure`] for VIEW positions (len/concat/eq operands,
    /// view args): an owned pinned temporary is consumed as a view, so it
    /// registers here and frees right after its REAL consumer — the
    /// ENCLOSING anchor that reads it (outer pin Let or statement root),
    /// never at a sibling operand's pin.
    fn lower_view_value(
        &mut self,
        id: hir::ExprId,
        out: &mut Vec<RStmt>,
    ) -> Result<(RExpr, Ty), A2xReject> {
        let mark = self.pending_frees.len();
        let (v, ty) = self.lower_expr(id, out)?;
        if v.needs_pin() {
            let t = self.fresh_temp();
            // mut: an owned temp is later freed through `a2x_str_free(&mut ..)`
            let owned_text = matches!(ty, Ty::StrOwned);
            out.push(RStmt::Let {
                name: t.clone(),
                ty,
                mutable: owned_text,
                init: v,
            });
            // the pin Let consumed this value's own operand temps
            self.drain_since(mark, out);
            if owned_text {
                self.pending_frees.push(t.clone());
            }
            Ok((RExpr::Local(t), ty))
        } else {
            Ok((v, ty))
        }
    }
}

// ---- PLAN-961 numeric emission helpers ----------------------------------

/// The a2x Ty of a numeric builtin.
pub(super) fn builtin_ty(b: hir::BuiltinType) -> Result<Ty, A2xReject> {
    Ok(match b {
        hir::BuiltinType::I32 => Ty::I32,
        hir::BuiltinType::I8 => Ty::I8,
        hir::BuiltinType::U8 => Ty::U8,
        hir::BuiltinType::U32 => Ty::U32,
        hir::BuiltinType::I64 => Ty::I64,
        hir::BuiltinType::U64 => Ty::U64,
        hir::BuiltinType::F32 => Ty::F32,
        hir::BuiltinType::F64 => Ty::F64,
        other => {
            return Err(A2xReject::unsupported_type(format!(
                "{other:?} is not a numeric builtin"
            )))
        }
    })
}

/// The numeric builtin of an a2x Ty (None for non-numerics).
pub(super) fn ty_builtin(t: Ty) -> Option<hir::BuiltinType> {
    Some(match t {
        Ty::I32 => hir::BuiltinType::I32,
        Ty::I8 => hir::BuiltinType::I8,
        Ty::U8 => hir::BuiltinType::U8,
        Ty::U32 => hir::BuiltinType::U32,
        Ty::I64 => hir::BuiltinType::I64,
        Ty::U64 => hir::BuiltinType::U64,
        Ty::F32 => hir::BuiltinType::F32,
        Ty::F64 => hir::BuiltinType::F64,
        _ => return None,
    })
}

/// Bit-exact typed literal rendering (MIN spellings never via a wider
/// type; floats render via raw-bit transmutes so NaN payloads and -0.0
/// survive verbatim).
pub(super) fn num_lit(b: hir::BuiltinType, bits: u64) -> Result<RExpr, A2xReject> {
    Ok(match b {
        hir::BuiltinType::I8 => RExpr::Checked {
            func: "a2x_lit_i8",
            args: vec![RExpr::I32Lit(bits as i8 as i32)],
        },
        hir::BuiltinType::I32 => RExpr::I32Lit(bits as i32),
        hir::BuiltinType::U8 => RExpr::Checked {
            func: "a2x_lit_u8",
            args: vec![RExpr::I32Lit(bits as u8 as i32)],
        },
        hir::BuiltinType::U32 => RExpr::Checked {
            func: "a2x_lit_u32",
            args: vec![RExpr::I32Lit(bits as u32 as i32)],
        },
        hir::BuiltinType::I64 => RExpr::Checked {
            func: "a2x_lit_i64",
            args: vec![
                RExpr::I32Lit(bits as i32),
                RExpr::I32Lit((bits >> 32) as i32),
            ],
        },
        hir::BuiltinType::U64 => RExpr::Checked {
            func: "a2x_lit_u64",
            args: vec![
                RExpr::I32Lit(bits as u32 as i32),
                RExpr::I32Lit((bits >> 32) as u32 as i32),
            ],
        },
        hir::BuiltinType::F32 => RExpr::Checked {
            func: "a2x_lit_f32",
            args: vec![RExpr::I32Lit(bits as u32 as i32)],
        },
        hir::BuiltinType::F64 => RExpr::Checked {
            func: "a2x_lit_f64",
            args: vec![
                RExpr::I32Lit(bits as u32 as i32),
                RExpr::I32Lit((bits >> 32) as u32 as i32),
            ],
        },
        other => {
            return Err(A2xReject::unsupported_type(format!(
                "{other:?} is not a numeric builtin"
            )))
        }
    })
}

/// The frozen conversion helper name (checked matrix).
pub(super) fn conv_helper(
    from: hir::BuiltinType,
    to: hir::BuiltinType,
) -> Result<&'static str, A2xReject> {
    use hir::BuiltinType as B;
    Ok(match (from, to) {
        (B::I8, B::I32) => "a2x_c_i8_i32",
        (B::I8, B::I64) => "a2x_c_i8_i64",
        (B::I32, B::I8) => "a2x_c_i32_i8",
        (B::I32, B::I64) => "a2x_c_i32_i64",
        (B::I32, B::U8) => "a2x_c_i32_u8",
        (B::I32, B::U32) => "a2x_c_i32_u32",
        (B::I32, B::U64) => "a2x_c_i32_u64",
        (B::I64, B::I8) => "a2x_c_i64_i8",
        (B::I64, B::I32) => "a2x_c_i64_i32",
        (B::I64, B::U8) => "a2x_c_i64_u8",
        (B::I64, B::U32) => "a2x_c_i64_u32",
        (B::I64, B::U64) => "a2x_c_i64_u64",
        (B::U8, B::I32) => "a2x_c_u8_i32",
        (B::U8, B::I64) => "a2x_c_u8_i64",
        // PLAN-1115 (T-05): the widening remainder (never trap).
        (B::U8, B::U32) => "a2x_c_u8_u32",
        (B::U8, B::U64) => "a2x_c_u8_u64",
        (B::U32, B::U64) => "a2x_c_u32_u64",
        (B::I8, B::U8) => "a2x_c_i8_u8",
        (B::I8, B::U32) => "a2x_c_i8_u32",
        (B::I8, B::U64) => "a2x_c_i8_u64",
        (B::U32, B::I32) => "a2x_c_u32_i32",
        (B::U32, B::I64) => "a2x_c_u32_i64",
        (B::U32, B::U8) => "a2x_c_u32_u8",
        (B::U64, B::I64) => "a2x_c_u64_i64",
        (B::U64, B::U32) => "a2x_c_u64_u32",
        (B::U64, B::U8) => "a2x_c_u64_u8",
        (B::I8, B::F32) => "a2x_c_i8_f32",
        (B::I8, B::F64) => "a2x_c_i8_f64",
        (B::I32, B::F32) => "a2x_c_i32_f32",
        (B::I32, B::F64) => "a2x_c_i32_f64",
        (B::I64, B::F32) => "a2x_c_i64_f32",
        (B::I64, B::F64) => "a2x_c_i64_f64",
        (B::U8, B::F32) => "a2x_c_u8_f32",
        (B::U8, B::F64) => "a2x_c_u8_f64",
        (B::U32, B::F32) => "a2x_c_u32_f32",
        (B::U32, B::F64) => "a2x_c_u32_f64",
        (B::U64, B::F32) => "a2x_c_u64_f32",
        (B::U64, B::F64) => "a2x_c_u64_f64",
        (B::F32, B::I8) => "a2x_c_f32_i8",
        (B::F32, B::I32) => "a2x_c_f32_i32",
        (B::F32, B::I64) => "a2x_c_f32_i64",
        (B::F32, B::U8) => "a2x_c_f32_u8",
        (B::F32, B::U32) => "a2x_c_f32_u32",
        (B::F64, B::I8) => "a2x_c_f64_i8",
        (B::F64, B::I32) => "a2x_c_f64_i32",
        (B::F64, B::I64) => "a2x_c_f64_i64",
        (B::F64, B::U8) => "a2x_c_f64_u8",
        (B::F64, B::U32) => "a2x_c_f64_u32",
        (B::F64, B::U64) => "a2x_c_f64_u64",
        (B::F32, B::F64) => "a2x_c_f32_f64",
        (B::F64, B::F32) => "a2x_c_f64_f32",
        (a, b) => {
            return Err(A2xReject::unsupported_op(format!(
                "conversion {a:?} -> {b:?} is outside the frozen matrix"
            )))
        }
    })
}

impl<'v, 'a> FnLowering<'v, 'a> {
    /// Typed numeric binary op → checked helper / comparison.
    pub(super) fn num_bin(
        &mut self,
        op: hir::NumOpKind,
        ty: hir::BuiltinType,
        l: RExpr,
        r: RExpr,
    ) -> Result<(RExpr, Ty), A2xReject> {
        num_bin_expr(op, ty, l, r)
    }
}

/// Shared typed-numeric binary emission (both lowering families).
pub(super) fn num_bin_expr(
    op: hir::NumOpKind,
    ty: hir::BuiltinType,
    l: RExpr,
    r: RExpr,
) -> Result<(RExpr, Ty), A2xReject> {
    use hir::NumOpKind as K;
    let out_ty = builtin_ty(ty)?;
    let is_cmp = matches!(op, K::Lt | K::Le | K::Gt | K::Ge | K::Eq | K::Ne);
    let res_ty = if is_cmp { Ty::Bool } else { out_ty };
    if ty.is_float() {
        if is_cmp {
            let c = match op {
                K::Lt => CmpOp::Lt,
                K::Le => CmpOp::Le,
                K::Gt => CmpOp::Gt,
                K::Ge => CmpOp::Ge,
                K::Eq => CmpOp::Eq,
                _ => CmpOp::Ne,
            };
            // Float comparisons use Rust's native IEEE operators (the
            // arith helper-name match below has no compare cases — a
            // compare previously fell into it and rejected as "float op
            // Eq"; PLAN-972 T-09).
            return Ok((cmp(c, l, r), Ty::Bool));
        }
        let f: &'static str = match (op, is_float32(ty)) {
            (K::Add, true) => "a2x_add_f32",
            (K::Add, false) => "a2x_add_f64",
            (K::Sub, true) => "a2x_sub_f32",
            (K::Sub, false) => "a2x_sub_f64",
            (K::Mul, true) => "a2x_mul_f32",
            (K::Mul, false) => "a2x_mul_f64",
            (K::Div, true) => "a2x_div_f32",
            (K::Div, false) => "a2x_div_f64",
            (K::Rem, true) => "a2x_rem_f32",
            (K::Rem, false) => "a2x_rem_f64",
            _ => return Err(A2xReject::unsupported_op(format!("float op {op:?}"))),
        };
        // Float arith is infallible except div — uniform Checked
        // helpers keep the fallible-root discipline.
        return Ok((
            RExpr::Checked {
                func: f,
                args: vec![l, r],
            },
            res_ty,
        ));
    }
    if is_cmp {
        let c = match op {
            K::Lt => CmpOp::Lt,
            K::Le => CmpOp::Le,
            K::Gt => CmpOp::Gt,
            K::Ge => CmpOp::Ge,
            K::Eq => CmpOp::Eq,
            _ => CmpOp::Ne,
        };
        // Rust's native operators are already width/signedness-correct.
        return Ok((cmp(c, l, r), Ty::Bool));
    }
    let f = int_helper(op, ty)?;
    Ok((
        RExpr::Checked {
            func: f,
            args: vec![l, r],
        },
        res_ty,
    ))
}

fn is_float32(b: hir::BuiltinType) -> bool {
    matches!(b, hir::BuiltinType::F32)
}

fn int_helper(op: hir::NumOpKind, ty: hir::BuiltinType) -> Result<&'static str, A2xReject> {
    use hir::BuiltinType as B;
    use hir::NumOpKind as K;
    Ok(match (op, ty) {
        (K::Add, B::I8) => "a2x_add_i8",
        (K::Sub, B::I8) => "a2x_sub_i8",
        (K::Mul, B::I8) => "a2x_mul_i8",
        (K::Div, B::I8) => "a2x_div_i8",
        (K::Rem, B::I8) => "a2x_rem_i8",
        (K::Add, B::U8) => "a2x_add_u8",
        (K::Sub, B::U8) => "a2x_sub_u8",
        (K::Mul, B::U8) => "a2x_mul_u8",
        (K::Div, B::U8) => "a2x_div_u8",
        (K::Rem, B::U8) => "a2x_rem_u8",
        (K::Add, B::U32) => "a2x_add_u32",
        (K::Sub, B::U32) => "a2x_sub_u32",
        (K::Mul, B::U32) => "a2x_mul_u32",
        (K::Div, B::U32) => "a2x_div_u32",
        (K::Rem, B::U32) => "a2x_rem_u32",
        (K::Add, B::I64) => "a2x_add_i64",
        (K::Sub, B::I64) => "a2x_sub_i64",
        (K::Mul, B::I64) => "a2x_mul_i64",
        (K::Div, B::I64) => "a2x_div_i64",
        (K::Rem, B::I64) => "a2x_rem_i64",
        (K::Add, B::U64) => "a2x_add_u64",
        (K::Sub, B::U64) => "a2x_sub_u64",
        (K::Mul, B::U64) => "a2x_mul_u64",
        (K::Div, B::U64) => "a2x_div_u64",
        (K::Rem, B::U64) => "a2x_rem_u64",
        // i32 legacy ops keep the frozen subcodes; only bit/shift ride
        // the numeric helpers for i32.
        (K::And, B::I32) => "a2x_and_i32",
        (K::Or, B::I32) => "a2x_or_i32",
        (K::Xor, B::I32) => "a2x_xor_i32",
        (K::Shl, B::I32) => "a2x_shl_i32",
        (K::Shr, B::I32) => "a2x_shr_i32",
        (K::And, B::I8) => "a2x_and_i8",
        (K::Or, B::I8) => "a2x_or_i8",
        (K::Xor, B::I8) => "a2x_xor_i8",
        (K::Shl, B::I8) => "a2x_shl_i8",
        (K::Shr, B::I8) => "a2x_shr_i8",
        (K::And, B::U8) => "a2x_and_u8",
        (K::Or, B::U8) => "a2x_or_u8",
        (K::Xor, B::U8) => "a2x_xor_u8",
        (K::Shl, B::U8) => "a2x_shl_u8",
        (K::Shr, B::U8) => "a2x_shr_u8",
        (K::And, B::U32) => "a2x_and_u32",
        (K::Or, B::U32) => "a2x_or_u32",
        (K::Xor, B::U32) => "a2x_xor_u32",
        (K::Shl, B::U32) => "a2x_shl_u32",
        (K::Shr, B::U32) => "a2x_shr_u32",
        (K::And, B::I64) => "a2x_and_i64",
        (K::Or, B::I64) => "a2x_or_i64",
        (K::Xor, B::I64) => "a2x_xor_i64",
        (K::Shl, B::I64) => "a2x_shl_i64",
        (K::Shr, B::I64) => "a2x_shr_i64",
        (K::And, B::U64) => "a2x_and_u64",
        (K::Or, B::U64) => "a2x_or_u64",
        (K::Xor, B::U64) => "a2x_xor_u64",
        (K::Shl, B::U64) => "a2x_shl_u64",
        (K::Shr, B::U64) => "a2x_shr_u64",
        (op, ty) => {
            return Err(A2xReject::unsupported_op(format!(
                "integer op {op:?} on {ty:?}"
            )))
        }
    })
}

fn arith(func: &'static str, l: RExpr, r: RExpr) -> RExpr {
    RExpr::Checked {
        func,
        args: vec![l, r],
    }
}

fn cmp(op: CmpOp, l: RExpr, r: RExpr) -> RExpr {
    RExpr::Cmp {
        op,
        lhs: Box::new(l),
        rhs: Box::new(r),
    }
}

/// Collect assignment roots that need a mutable Rust binding. A field write
/// mutates a value local (or an owned move parameter), but writes through an
/// already-borrowed record parameter without rebinding that reference.
fn collect_assignees(f: &FnFacts<'_>, into: &mut std::collections::BTreeSet<u32>) {
    for block in &f.body.blocks {
        for stmt in &block.stmts {
            if let hir::Stmt::Assign { place, .. } = stmt {
                if let Some(p) = f.body.places.get(place.0 as usize) {
                    let needs_mut = match &p.kind {
                        hir::PlaceKind::Local => true,
                        hir::PlaceKind::FieldPath(_) => {
                            f.body.locals.get(p.local.0 as usize).is_some_and(|local| {
                                local.role != hir::LocalRole::Param
                                    || local.param_mode == hir::ParamMode::MoveOwn
                            })
                        }
                    };
                    if needs_mut {
                        into.insert(p.local.0);
                    }
                }
            }
        }
    }
}

pub(super) fn cmp_rust_str(op: CmpOp) -> &'static str {
    op.rust_str()
}

/// PLAN-1041: runtime stub name for a platform-op callee (shared table
/// spelling -> a2x runtime fn).
fn platform_rt_fn_name(callee: &str) -> String {
    format!("a2x_{callee}")
}

pub(crate) fn foreign_res_out_ty(
    out: &ace_foreign_contract::resource::ResOut,
    wide: bool,
) -> Ty {
    use ace_foreign_contract::resource::ResOut;
    match out {
        ResOut::Bool => Ty::Bool,
        ResOut::U32 if wide => Ty::U32,
        ResOut::I64 if wide => Ty::I64,
        ResOut::U64 if wide => Ty::U64,
        ResOut::F32 if wide => Ty::F32,
        ResOut::F64 if wide => Ty::F64,
        ResOut::Char if wide => Ty::Char,
        ResOut::Void if wide => Ty::Unit,
        ResOut::OwnedStr => Ty::StrOwned,
        ResOut::TypedHandle(_) => Ty::I64,
        ResOut::CEnum(def) => {
            if def.unsigned {
                Ty::U32
            } else {
                Ty::I32
            }
        }
        _ => Ty::I32,
    }
}
