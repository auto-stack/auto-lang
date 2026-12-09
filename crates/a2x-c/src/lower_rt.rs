//! PLAN-925 CA-B: the HIR → C11 RECORD-TEXT lowering.
//!
//! Mirrors the Rust record-text target's semantic discipline exactly
//! (a2x-rust/src/lower.rs; plan §5.1/§5.2) with the C scalar target's
//! emission style (source-order pins, branch-guarded short-circuit,
//! hygienic names):
//! * **Value/borrow representation** — `str` = `a2x_str_view` (data+len,
//!   never NUL-terminated, `strlen` never called); `Str` = `a2x_str` (one
//!   explicit-free buffer); `char` = `uint32_t`; records = private
//!   `a2x_rec_<Name>` structs (owned `Str` fields by value). View record
//!   params are `const a2x_rec_X*`, mut params `a2x_rec_X*` (writeback is
//!   writing through the pointer), move params by value (callee-owned).
//!   Mut TEXT params are exclusive VIEWS (content view; the verifier
//!   proved exclusivity at the call site — text has no runtime mutation
//!   surface).
//! * **Resource discipline** — every buffer death is the VERIFIER'S plan
//!   (`buffer_frees` at block fall-through/return/break/continue keys,
//!   `replace_frees` after the RHS materialized on assignment); owned
//!   returns keep their buffers (the plan omits them); borrows never
//!   free. View-consumed owned temporaries free immediately after their
//!   consumer (the pending-free drain, before the next pin/statement).
//! * **Snapshot semantics** — Copy values read at evaluation point; a
//!   resource field read is a VIEW of the owner's buffer (no implicit
//!   clone/move); nominal identity is the record table (same-shape
//!   different-owner never mixes).
//! * **Determinism/UB-freedom** — checked i32 in `int64_t` before
//!   narrowing; scalar-indexed UTF-8 walking (negative/out-of-range =
//!   `TextIndex`); checked length arithmetic before allocations; nothing
//!   relies on C argument evaluation order (every call argument pins at
//!   its source-order position).
//!
//! Fragment shape contract (the fileset assembler depends on it): each
//! fragment is `// origin: ...` + its PROTOTYPE line + the definition.

use ace_a2x_core::{A2xReject, FnFacts, FnKind, ParamFacts, SemanticView, Ty};
use ace_core::hir;
use ace_core::text_resources::{BodyResourcePlan, RecordBuffer};
use std::collections::HashMap;

use crate::lower::{c_fn_name, c_method_name, sanitize};

/// Hygienic C struct name of a record type.
pub fn c_record_name(name: &str) -> String {
    format!("a2x_rec_{}", sanitize(name))
}

/// Hygienic C field name.
fn c_field_name(name: &str) -> String {
    format!("f_{}", sanitize(name))
}

fn c_name_of(f: &FnFacts<'_>) -> String {
    match f.kind {
        FnKind::Free => c_fn_name(f.source_name),
        FnKind::Method { .. } => c_method_name(f.source_name),
    }
}

/// The C type of a VALUE of `ty` (locals, fields, move params).
fn c_value_ty(view: &SemanticView<'_>, ty: Ty) -> Result<String, A2xReject> {
    match ty {
        Ty::I32 => Ok("int32_t".into()),
        Ty::Bool => Ok("bool".into()),
        Ty::Char => Ok("uint32_t".into()),
        // PLAN-981（C f32 值通道）：float 局部/参数/返回——纯值拷贝
        //（算子走既有 inline/`a2x_result_f32` helper 面）。
        Ty::F32 => Ok("float".into()),
        Ty::Str => Ok("a2x_str_view".into()),
        Ty::StrOwned => Ok("a2x_str".into()),
        Ty::Record(i) => view
            .record(i)
            .map(|r| c_record_name(&r.name))
            .ok_or_else(|| A2xReject::unsupported_type("unknown record type in value position")),
        other => Err(A2xReject::unsupported_type(format!(
            "the C record-text channel does not serve `{:?}`",
            other
        ))),
    }
}

/// The result-wrapper kind of a function return type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RetKind {
    I32,
    Char,
    StrView,
    StrOwned,
    /// PLAN-981（C f32 值通道）：f32 返回——`a2x_result_f32`（与算子
    /// div/rem 的 wrapper 同一形状；运行时页承载 value/fwd/div/rem）。
    F32,
    Record(String),
}

impl RetKind {
    /// The C return type of a function with this result kind.
    pub fn c_ret_ty(&self) -> String {
        match self {
            RetKind::I32 => "a2x_result".into(),
            RetKind::Char => "a2x_char_result".into(),
            RetKind::StrView => "a2x_strv_result".into(),
            RetKind::StrOwned => "a2x_stro_result".into(),
            RetKind::F32 => "a2x_result_f32".into(),
            RetKind::Record(n) => format!("a2x_res_{}", c_record_name(n)),
        }
    }
    /// The runtime forwarder constructing a trapped result of this kind.
    fn fwd_fn(&self) -> String {
        match self {
            RetKind::I32 => "a2x_fwd_i32".into(),
            RetKind::Char => "a2x_fwd_char".into(),
            RetKind::StrView => "a2x_fwd_strv".into(),
            RetKind::StrOwned => "a2x_fwd_stro".into(),
            RetKind::F32 => "a2x_fwd_f32".into(),
            RetKind::Record(n) => format!("a2x_fwd_{}", c_record_name(n)),
        }
    }
}

fn ret_kind_of(
    view: &SemanticView<'_>,
    ty: Ty,
    console: bool,
) -> Result<RetKind, A2xReject> {
    match ty {
        Ty::Unit if console => Ok(RetKind::I32),
        Ty::I32 | Ty::Bool => Ok(RetKind::I32),
        Ty::Char => Ok(RetKind::Char),
        Ty::Str => Ok(RetKind::StrView),
        Ty::StrOwned => Ok(RetKind::StrOwned),
        Ty::F32 => Ok(RetKind::F32),
        Ty::Record(i) => view
            .record(i)
            .map(|r| RetKind::Record(r.name.clone()))
            .ok_or_else(|| A2xReject::unsupported_type("unknown record result type")),
        other => Err(A2xReject::unsupported_type(format!(
            "result type `{:?}` outside the C record-text channel",
            other
        ))),
    }
}

/// One lowered C record-text function.
#[derive(Clone, Debug)]
pub struct CFnRt {
    pub name: String,
    pub ret: RetKind,
    /// (c type, c name) per parameter, in parameter order.
    pub params: Vec<(String, String)>,
    pub origin: (u32, u32),
    /// The function body statements (indentation-free lines).
    pub body: Vec<String>,
    /// PLAN-939 S06: TOP-LEVEL lines emitted between the origin comment
    /// and the fragment definition (callback trampolines — static helpers
    /// calling this module's own fragment functions).
    pub preface: Vec<String>,
}

/// Render one fragment: origin comment + prototype + definition. The
/// prototype line is the assembler's forward-declaration input.
pub fn print_fragment_rt(f: &CFnRt) -> String {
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
    // PLAN-939 S06: top-level preface lines (callback trampolines) ride
    // AFTER the prototype line — the assembler's forward-declaration input
    // stays the text's second line.
    for line in &f.preface {
        out.push_str(line);
        out.push('\n');
    }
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
    /// By value of the value type (scalars, move records/text).
    Value,
    /// Content view (`a2x_str_view`) — view AND mut text params.
    ContentView,
    /// `const a2x_rec_X*` — view record params (incl. view receivers).
    ConstPtr,
    /// `a2x_rec_X*` — mut record params (writeback through the pointer).
    MutPtr,
}

fn param_pass(mode: hir::ParamMode, ty: Ty) -> ParamPass {
    match (mode, ty) {
        (_, Ty::Str | Ty::StrOwned) if mode != hir::ParamMode::MoveOwn => ParamPass::ContentView,
        (hir::ParamMode::View, Ty::Record(_)) => ParamPass::ConstPtr,
        (hir::ParamMode::MutBorrow, Ty::Record(_)) => ParamPass::MutPtr,
        _ => ParamPass::Value,
    }
}

struct FnLoweringRt<'v, 'a> {
    view: &'v SemanticView<'a>,
    facts: &'v FnFacts<'a>,
    console_grants: Option<&'v [String]>,
    ret: RetKind,
    local_names: HashMap<u32, String>,
    local_tys: HashMap<u32, Ty>,
    local_modes: HashMap<u32, hir::ParamMode>,
    param_passes: HashMap<u32, ParamPass>,
    plan: Option<&'v BodyResourcePlan>,
    pending_frees: Vec<String>,
    out: Vec<String>,
    /// PLAN-939 S06: top-level fragment preface lines (trampolines).
    preface: Vec<String>,
    temp_counter: usize,
    loop_stack: Vec<u32>,
    cur_block: u32,
    cur_stmt: usize,
    /// PLAN-939 T-04: the expression currently being lowered (the
    /// verifier credential-plan lookup key for foreign calls).
    cur_expr: u32,
    depth: usize,
}

impl<'v, 'a> FnLoweringRt<'v, 'a> {
    fn local_name(&self, id: u32) -> Result<&str, A2xReject> {
        self.local_names
            .get(&id)
            .map(|s| s.as_str())
            .ok_or_else(|| A2xReject::new("a2x.internal", "unknown local index"))
    }

    fn local_ty(&self, id: u32) -> Result<Ty, A2xReject> {
        self.local_tys
            .get(&id)
            .copied()
            .ok_or_else(|| A2xReject::new("a2x.internal", "unknown local index"))
    }

    fn fresh_temp(&mut self) -> String {
        let t = format!("t{}", self.temp_counter);
        self.temp_counter += 1;
        t
    }

    /// The pinned-temp C type of a side-effect-free value (used by
    /// lower_pure/lower_view_value; fallible roots carry their own result
    /// wrappers).
    fn pinned_decl_ty(&self, ty: Ty) -> Result<String, A2xReject> {
        match ty {
            Ty::Unit if self.console_grants.is_some() => Ok("int32_t".into()),
            Ty::Str => Ok("a2x_str_view".to_string()),
            Ty::Char => Ok("uint32_t".to_string()),
            Ty::Bool => Ok("bool".to_string()),
            other => c_value_ty(self.view, other),
        }
    }

    /// Emit the trap check of a pinned fallible temp, forwarding the trap
    /// as this FUNCTION's result kind (trap exits free nothing — the
    /// process is terminal on trap, mirroring the Rust `?` discipline).
    fn check_trap(&mut self, t: &str) {
        let fwd = self.ret.fwd_fn();
        self.out.push(format!(
            "if ({}.trap != A2X_TRAP_NONE) {{ return {}({}.trap); }}",
            t, fwd, t
        ));
    }

    /// Emit EVERY pending view-consumer free now (statement boundaries).
    fn drain_frees(&mut self) {
        for name in std::mem::take(&mut self.pending_frees) {
            self.out.push(format!("a2x_str_free(&{});", name));
        }
    }

    /// Emit the pending frees registered SINCE `mark` — the operands of
    /// the consumer that just pinned. Temps pending before the mark
    /// belong to an OUTER consumer that has not run yet (e.g. the first
    /// argument of a call while a later argument allocates) and must
    /// stay alive until it does (immediate-after-consumer, scoped).
    fn drain_since(&mut self, mark: usize) {
        let tail: Vec<String> = self.pending_frees.drain(mark..).collect();
        for name in tail {
            self.out.push(format!("a2x_str_free(&{});", name));
        }
    }

    /// Borrowed-view form of a text operand: owned values wrap
    /// `a2x_str_view_of(&x)`, views pass through.
    fn as_view_form(&self, v: String, ty: Ty) -> String {
        match ty {
            Ty::StrOwned => format!("a2x_str_view_of(&{})", v),
            _ => v,
        }
    }

    /// The reading expression of a local (pointer params deref).
    fn local_read(&self, id: u32) -> Result<String, A2xReject> {
        let name = self.local_name(id)?.to_string();
        match self.param_passes.get(&id) {
            Some(ParamPass::ConstPtr) | Some(ParamPass::MutPtr) => Ok(format!("(*{})", name)),
            _ => Ok(name),
        }
    }

    /// Field names of a path rooted at a type; returns the names and the
    /// final field's DECLARED type (the representation truth: a Str field
    /// reads as a view but lives as an owner place).
    fn field_names_of(&self, root_ty: Ty, path: &[u32]) -> Result<(Vec<String>, Ty), A2xReject> {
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
            names.push(c_field_name(&fld.name));
            cur = fld.ty;
        }
        Ok((names, cur))
    }

    /// One plan-scheduled buffer free statement.
    fn buffer_free_stmt(&self, buf: &RecordBuffer) -> Result<String, A2xReject> {
        let root_read = self.local_read(buf.root)?;
        let (names, _) = self.field_names_of(self.local_ty(buf.root)?, &buf.path)?;
        let mut place = root_read;
        for n in &names {
            place.push('.');
            place.push_str(n);
        }
        Ok(format!("a2x_str_free(&{});", place))
    }

    /// Emit the unified buffer schedule of one plan key.
    fn emit_buffer_frees(&mut self, key: (u32, Option<usize>)) -> Result<(), A2xReject> {
        if let Some(bp) = self.plan {
            if let Some(bufs) = bp.buffer_frees.get(&key) {
                let stmts: Vec<String> = bufs
                    .iter()
                    .map(|b| self.buffer_free_stmt(b))
                    .collect::<Result<_, _>>()?;
                for s in stmts {
                    self.out.push(s);
                }
            }
        }
        Ok(())
    }

    fn has_buffer_frees(&self, key: (u32, Option<usize>)) -> bool {
        self.plan
            .and_then(|bp| bp.buffer_frees.get(&key))
            .is_some_and(|b| !b.is_empty())
    }

    fn lower_block(&mut self, block_id: hir::BlockId) -> Result<(), A2xReject> {
        let block = self
            .facts
            .body
            .blocks
            .get(block_id.0 as usize)
            .ok_or_else(|| A2xReject::new("a2x.internal", "block index out of range"))?;
        let prev_block = self.cur_block;
        self.cur_block = block_id.0;
        for (idx, stmt) in block.stmts.iter().enumerate() {
            self.cur_stmt = idx;
            self.lower_stmt(stmt)?;
        }
        // fall-through end: frees only when the block actually falls
        // through (a trailing terminator carries its own exit key)
        let terminated = matches!(
            block.stmts.last(),
            Some(hir::Stmt::Return { .. })
                | Some(hir::Stmt::Break { .. })
                | Some(hir::Stmt::Continue { .. })
        );
        if !terminated {
            self.emit_buffer_frees((self.cur_block, None))?;
            self.drain_frees();
        }
        self.cur_block = prev_block;
        Ok(())
    }

    fn lower_stmt(&mut self, s: &hir::Stmt) -> Result<(), A2xReject> {
        match s {
            hir::Stmt::Let { local, value } => {
                let (v, vty) = self.lower_move_value(*value)?;
                let name = self.local_read(local.0)?;
                let ty = self.local_ty(local.0)?;
                // a str binding initialized from an owner-repr value (a
                // Str field read) borrows it — provenance-verified view
                let v = if matches!(ty, Ty::Str) && matches!(vty, Ty::StrOwned) {
                    self.as_view_form(v, vty)
                } else {
                    v
                };
                self.drain_frees();
                self.out.push(format!("{} = {};", name, v));
            }
            hir::Stmt::Eval { value } if self.console_grants.is_some() => {
                let (value, _) = self.lower_expr(*value)?;
                self.out.push(format!("(void)({value});"));
                self.drain_frees();
            }
            hir::Stmt::Return { value } => {
                let (mut v, vty) = self.lower_move_value(*value)?;
                let result_ty = self.facts.result;
                // a str result returning an owner-repr value borrows it
                if matches!(result_ty, Ty::Str) && matches!(vty, Ty::StrOwned) {
                    v = self.as_view_form(v, vty);
                }
                // plan-scheduled exit frees: the value materializes
                // BEFORE any freed local dies
                let key = (self.cur_block, Some(self.cur_stmt));
                let mut value = v;
                if self.has_buffer_frees(key) {
                    let bare = self.is_bare_place(&value);
                    if !bare {
                        let t = self.pin_value(value, vty)?;
                        value = t;
                    }
                    self.emit_buffer_frees(key)?;
                }
                self.drain_frees();
                self.out
                    .push(format!("return {};", self.return_value(value, result_ty)?));
            }
            hir::Stmt::If { cond, then, els } => {
                let (c, _) = self.lower_pure(*cond)?;
                let t = self.fresh_temp();
                self.drain_frees();
                self.out.push(format!("bool {} = (bool)({});", t, c));
                self.out.push(format!("if ({}) {{", t));
                self.lower_block(*then)?;
                if let Some(eb) = els {
                    self.out.push("} else {".to_string());
                    self.lower_block(*eb)?;
                }
                self.out.push("}".to_string());
            }
            hir::Stmt::Loop { id, body, .. } => {
                self.loop_stack.push(id.0);
                self.out.push("for (;;) {".to_string());
                self.lower_block(*body)?;
                self.out.push("}".to_string());
                self.loop_stack.pop();
            }
            hir::Stmt::Assign { place, value } => {
                let place = self
                    .facts
                    .body
                    .places
                    .get(place.0 as usize)
                    .ok_or_else(|| A2xReject::new("a2x.internal", "place index out of range"))?;
                let place_ty = self.view.resolve_use_ty(place.ty).unwrap_or(Ty::I32);
                // the RHS is MATERIALIZED (fallible roots pin) before
                // any old buffer dies below — an inline RHS would read
                // the target after the free
                let (v, vty) = self.lower_move_value(*value)?;
                let v = if matches!(place_ty, Ty::Str) && matches!(vty, Ty::StrOwned) {
                    self.as_view_form(v, vty)
                } else {
                    v
                };
                // the OLD buffer dies only after the RHS fully
                // materialized (894 §5.1)
                if let Some(bp) = self.plan {
                    if let Some(bufs) = bp.replace_frees.get(&(self.cur_block, self.cur_stmt)) {
                        let stmts: Vec<String> = bufs
                            .iter()
                            .map(|b| self.buffer_free_stmt(b))
                            .collect::<Result<_, _>>()?;
                        for s in stmts {
                            self.out.push(s);
                        }
                    }
                }
                let mut target = self.local_read(place.local.0)?;
                match &place.kind {
                    hir::PlaceKind::Local => {}
                    hir::PlaceKind::FieldPath(path) => {
                        let ids: Vec<u32> = path.iter().map(|f| f.0).collect();
                        let (names, _) =
                            self.field_names_of(self.local_ty(place.local.0)?, &ids)?;
                        for n in &names {
                            target.push('.');
                            target.push_str(n);
                        }
                    }
                }
                self.drain_frees();
                self.out.push(format!("{} = {};", target, v));
            }
            hir::Stmt::Break { target } => {
                self.assert_nearest(target.0, "break")?;
                self.emit_buffer_frees((self.cur_block, Some(self.cur_stmt)))?;
                self.drain_frees();
                self.out.push("break;".to_string());
            }
            hir::Stmt::Continue { target } => {
                self.assert_nearest(target.0, "continue")?;
                self.emit_buffer_frees((self.cur_block, Some(self.cur_stmt)))?;
                self.drain_frees();
                self.out.push("continue;".to_string());
            }
            other => {
                return Err(A2xReject::unsupported_stmt(format!(
                    "in `{}`: statement kind `{:?}` is outside the C record-text surface",
                    self.facts.name, other
                )))
            }
        }
        Ok(())
    }

    fn assert_nearest(&self, target: u32, what: &str) -> Result<(), A2xReject> {
        match self.loop_stack.last() {
            Some(top) if *top == target => Ok(()),
            _ => Err(A2xReject::new(
                "a2x.internal",
                format!("{} target is not the nearest loop", what),
            )),
        }
    }

    /// Whether an expression is a bare local read (safe to return/assign
    /// without pinning).
    fn is_bare_place(&self, expr: &str) -> bool {
        // local reads render as `lN_name`, `(*lN_name)`, or a field-path
        // rooted there — all side-effect-free lvalues; only call/checked
        // results (tN.value forms) need pinning
        !expr.contains(".value") && !expr.starts_with("a2x_")
    }

    /// Pin a side-effect-free value expression into a fresh typed temp
    /// (used for return/assign materialization before frees).
    fn pin_value(&mut self, expr: String, ty: Ty) -> Result<String, A2xReject> {
        let t = self.fresh_temp();
        let cty = match ty {
            Ty::Str => "a2x_str_view".to_string(),
            other => c_value_ty(self.view, other)?,
        };
        self.out.push(format!("{} {} = {};", cty, t, expr));
        Ok(t)
    }

    /// Render the final return payload for the function's result type.
    fn return_value(&self, expr: String, ty: Ty) -> Result<String, A2xReject> {
        match (&self.ret, ty) {
            (RetKind::I32, Ty::Unit) if self.console_grants.is_some() => {
                Ok("a2x_value(0)".into())
            }
            (RetKind::I32, Ty::I32) => Ok(format!("a2x_value({})", expr)),
            (RetKind::I32, Ty::Bool) => Ok(format!("a2x_value((int32_t)({}))", expr)),
            (RetKind::Char, Ty::Char) => Ok(format!("a2x_char_value({})", expr)),
            (RetKind::StrView, Ty::Str) => Ok(format!("a2x_strv_value({})", expr)),
            (RetKind::StrOwned, Ty::StrOwned) => Ok(format!("a2x_stro_value({})", expr)),
            (RetKind::F32, Ty::F32) => Ok(format!("a2x_f32_value({})", expr)),
            (RetKind::Record(n), Ty::Record(_)) => {
                Ok(format!("a2x_{}_value({})", c_record_name(n), expr))
            }
            (k, t) => Err(A2xReject::new(
                "a2x.internal",
                format!("return kind {:?} cannot carry value type `{:?}`", k, t),
            )),
        }
    }

    /// C literal text of a string value (octal escapes — exactly three
    /// digits, unambiguous against following characters; never strlen'd).
    fn c_str_lit(value: &str) -> String {
        let mut out = String::with_capacity(value.len() + 2);
        out.push('"');
        for &b in value.as_bytes() {
            let c = b as char;
            if (0x20..0x7f).contains(&b) && c != '"' && c != '\\' {
                out.push(c);
            } else {
                out.push_str(&format!("\\{:03o}", b));
            }
        }
        out.push('"');
        out
    }

    /// PLAN-939: lower ONE resource foreign call in the text-record C
    /// family. The provider prototype is emitted from the resource sig;
    /// record views cross through an explicit cast to the provider-side
    /// nominal type (hand-audited header + manifest field closure + core
    /// nominal-shape check are the layout guarantee); Mut/Out records
    /// cross an a2x-typed SHADOW struct committed back only past the
    /// success guard (V-04 — the failure transport never reaches the
    /// commit); wide results check-narrow with the named status (V-15).
    fn lower_foreign_resource_call(
        &mut self,
        declaration: &ace_foreign_contract::manual::SourceDecl,
        eval_args: &[hir::ExprId],
        bindings: &[hir::CallBinding],
    ) -> Result<(String, Ty), A2xReject> {
        use ace_foreign_contract::resource::{ResKind, ResOut, ResourceForm, ViewRole};
        declaration
            .validate()
            .map_err(|e| A2xReject::new("a2c.foreign-contract", e))?;
        let res = declaration
            .resource()
            .ok_or_else(|| {
                A2xReject::new(
                    "a2c.foreign-contract",
                    "text-record foreign requires a resource signature",
                )
            })?
            .clone();
        let mut evaluated: Vec<(String, Ty)> = Vec::with_capacity(eval_args.len());
        // PLAN-939 T-04 (§5.2): the callback lanes and their NAMED
        // targets come from the verifier's UNIQUE credential plan — the
        // consumer never re-derives ownership facts. A single-body
        // FRAGMENT view carries no module plan and falls back to the HIR
        // walk (identical input; emission-only re-read).
        let plan_rows = self
            .view
            .foreign_call_credential(self.facts.body_index, self.cur_expr);
        // T-04 strictness: every RESOURCE foreign call carries its
        // verifier credential rows (module plan or this view's own
        // single-body credential) — a missing row is an invariant
        // violation, never a silent fallback to re-derivation.
        let plan_rows = plan_rows.ok_or_else(|| {
            A2xReject::new(
                "a2c.internal",
                "resource foreign call has no verifier credential rows",
            )
        })?;
        let mut callback_targets: Vec<(usize, String)> = Vec::new();
        {
            let cred = plan_rows;
            for (lane, def) in &cred.callbacks {
                let lane_u = *lane as usize;
                if !matches!(res.params.get(lane_u), Some(ResKind::Callback { .. })) {
                    return Err(A2xReject::new(
                        "a2c.foreign-callback",
                        "the verifier plan names a callback lane the sig does not",
                    ));
                }
                // PLAN-939 T-09: after a BODY EDIT the re-published
                // function's fragment view carries the target as an
                // EXTERNAL (signature-only scaffold) — the source name
                // resolves through either table.
                let name = self
                    .view
                    .fn_by_def(*def as usize)
                    .map(|f| f.source_name)
                    .or_else(|| {
                        self.view
                            .external_by_def(*def as usize)
                            .map(|x| x.source_name.as_str())
                    })
                    .ok_or_else(|| {
                        A2xReject::new(
                            "a2c.internal",
                            "plan callback target def is not a source fn",
                        )
                    })?
                    .to_string();
                callback_targets.push((lane_u, name));
            }
        }
        // S06: a CallbackRef argument carries NO value — its named target
        // rides the verifier plan (strict: rows are present for every
        // resource call); the lane's marshaling emits the static
        // trampoline from the fragment preface.
        for arg in eval_args {
            if let hir::ExprKind::CallbackRef { .. } = self.facts.body.exprs[arg.0 as usize].kind {
                {
                    let cred = plan_rows;
                    // consistency (defense in depth): every CallbackRef
                    // argument is covered by the verifier plan's rows.
                    let covered = bindings.iter().find(|b| b.arg == arg.0).is_some_and(|b| {
                        cred.callbacks
                            .iter()
                            .any(|(pl, _)| *pl as usize == b.param as usize)
                    });
                    if !covered {
                        return Err(A2xReject::new(
                            "a2c.internal",
                            "callback argument is not covered by the verifier plan",
                        ));
                    }
                }
                evaluated.push((String::new(), Ty::I32));
            } else {
                let (v, t) = self.lower_pure(*arg)?;
                evaluated.push((v, t));
            }
        }
        let mut placed: Vec<Option<(String, Ty)>> = vec![None; res.params.len()];
        for b in bindings {
            let arg = evaluated.get(b.arg as usize).cloned().ok_or_else(|| {
                A2xReject::new(
                    "a2c.foreign-binding",
                    "foreign argument binding out of range",
                )
            })?;
            if let Some(slot) = placed.get_mut(b.param as usize) {
                *slot = Some(arg);
            }
        }
        let mut arguments: Vec<String> = Vec::new();
        self.out
            .push(crate::foreign::resource_prototype(declaration));
        self.out
            .push("extern void ace_foreign_fail(int32_t status);".into());
        if let Some(symbol) = &declaration.context_symbol {
            self.out.push(format!("extern unsigned char {symbol};"));
            arguments.push(format!("(void *)&{symbol}"));
        }
        struct RecShadow {
            orig_ptr: String,
            shadow: String,
        }
        let mut shadows: Vec<RecShadow> = Vec::new();
        for (i, p) in res.params.iter().enumerate() {
            let Some((value, vty)) = placed[i].clone() else {
                return Err(A2xReject::new(
                    "a2c.foreign-binding",
                    "missing foreign argument",
                ));
            };
            match p {
                ResKind::I32 => {
                    let after_cb =
                        i > 0 && matches!(res.params[i - 1], ResKind::Callback { ctx: true });
                    if after_cb {
                        arguments.push(format!("(long long)({value})"));
                    } else {
                        arguments.push(value);
                    }
                }
                ResKind::U32 => arguments.push(format!("(uint32_t)({value})")),
                ResKind::I64 => arguments.push(format!("(long long)({value})")),
                ResKind::U64 => arguments.push(format!("(unsigned long long)({value})")),
                ResKind::F32 => arguments.push(format!("(float)({value})")),
                ResKind::F64 => arguments.push(format!("(double)({value})")),
                ResKind::Char => arguments.push(format!("(uint32_t)({value})")),
                ResKind::Bool => {
                    self.out.push(format!(
                        "if ((uint32_t)({value}) > 1u) ace_foreign_fail(INT32_MIN + 1);"
                    ));
                    arguments.push(format!("(uint8_t)({value})"));
                }
                ResKind::ViewText | ResKind::ViewBytes => {
                    if !matches!(vty, Ty::Str | Ty::StrOwned) {
                        return Err(A2xReject::new(
                            "a2c.foreign-binding",
                            "text/bytes view lane requires a str/bytes argument",
                        ));
                    }
                    arguments.push(format!("(const uint8_t *)({value}).data"));
                    arguments.push(format!("(uint64_t)({value}).len"));
                }
                ResKind::OutBytes => {
                    return Err(A2xReject::new(
                        "a2c.foreign-binding",
                        "checked out-bytes borrow belongs to the AV host frame",
                    ));
                }
                ResKind::Rec { rec, role, .. } => {
                    let Ty::Record(ri) = vty else {
                        return Err(A2xReject::new(
                            "a2c.foreign-binding",
                            "record view lane requires a record argument",
                        ));
                    };
                    let a2x_name =
                        self.view
                            .record(ri)
                            .map(|r| r.name.clone())
                            .ok_or_else(|| {
                                A2xReject::new("a2x.internal", "unknown record type index")
                            })?;
                    let a2x_cty = c_record_name(&a2x_name);
                    let pt = rec.clone();
                    match role {
                        ViewRole::Const => {
                            arguments.push(format!("(const {pt} *)&({value})"));
                        }
                        ViewRole::Mut | ViewRole::Out => {
                            let shadow = self.fresh_temp();
                            self.out.push(format!("{a2x_cty} {shadow};"));
                            if *role == ViewRole::Mut {
                                self.out.push(format!("{shadow} = *({value});"));
                            } else {
                                self.out
                                    .push(format!("memset(&{shadow}, 0, sizeof({shadow}));"));
                            }
                            arguments.push(format!("({pt} *)&{shadow}"));
                            shadows.push(RecShadow {
                                orig_ptr: value,
                                shadow,
                            });
                        }
                    }
                }
                ResKind::RecVal(def) => {
                    let Ty::Record(ri) = vty else {
                        return Err(A2xReject::new(
                            "a2c.foreign-binding",
                            "record value lane requires a record argument",
                        ));
                    };
                    let rec_decl = self.view.record(ri).ok_or_else(|| {
                        A2xReject::new("a2x.internal", "unknown record type index")
                    })?;
                    let c_arg = self.fresh_temp();
                    self.out.push(format!("{} {c_arg} = {{0}};", def.name));
                    for (fi, f) in rec_decl.fields.iter().enumerate() {
                        if let Some((cname, _)) = def.fields.get(fi) {
                            let fname = c_field_name(&f.name);
                            self.out.push(format!("{c_arg}.{cname} = ({value}).{fname};"));
                        }
                    }
                    arguments.push(c_arg);
                }
                ResKind::RecPtr { def, role } => {
                    let Ty::Record(ri) = vty else {
                        return Err(A2xReject::new(
                            "a2c.foreign-binding",
                            "record pointer lane requires a record argument",
                        ));
                    };
                    let rec_decl = self.view.record(ri).ok_or_else(|| {
                        A2xReject::new("a2x.internal", "unknown record type index")
                    })?;
                    let sh = self.fresh_temp();
                    self.out.push(format!("{} {sh} = {{0}};", def.name));
                    match role {
                        ViewRole::Const => {
                            for (fi, f) in rec_decl.fields.iter().enumerate() {
                                if let Some((cname, _)) = def.fields.get(fi) {
                                    let fname = c_field_name(&f.name);
                                    self.out.push(format!("{sh}.{cname} = ({value}).{fname};"));
                                }
                            }
                            arguments.push(format!("&{sh}"));
                        }
                        ViewRole::Mut | ViewRole::Out => {
                            if *role == ViewRole::Mut {
                                for (fi, f) in rec_decl.fields.iter().enumerate() {
                                    if let Some((cname, _)) = def.fields.get(fi) {
                                        let fname = c_field_name(&f.name);
                                        self.out
                                            .push(format!("{sh}.{cname} = (*({value})).{fname};"));
                                    }
                                }
                            }
                            arguments.push(format!("&{sh}"));
                            for (fi, f) in rec_decl.fields.iter().enumerate() {
                                if let Some((cname, _)) = def.fields.get(fi) {
                                    let fname = c_field_name(&f.name);
                                    shadows.push(RecShadow {
                                        orig_ptr: format!("&((*({value})).{fname})"),
                                        shadow: format!("{sh}.{cname}"),
                                    });
                                }
                            }
                        }
                    }
                }
                ResKind::CEnum(def) => arguments.push(format!("({})({value})", def.name)),
                ResKind::Handle { .. } | ResKind::TypedHandle { .. } => {
                    arguments.push(format!("(long long)({value})"));
                }
                ResKind::RawPtr { mutable, .. } => {
                    let pty = if *mutable { "void *" } else { "const void *" };
                    arguments.push(format!("({pty})(uintptr_t)({value})"));
                }
                ResKind::BufViewI64
                | ResKind::TypedSlice { .. }
                | ResKind::GeneralCallback(_) => {
                    return Err(A2xReject::new(
                        "a2c.foreign-binding",
                        "typed slice/general callback resource lane requires collections profile",
                    ));
                }
                ResKind::Callback { .. } => {
                    // PLAN-939 S06: the named target's STATIC trampoline —
                    // checked i64 domain (violation = the `callback.domain`
                    // transport −2147483645), narrowed i32 call of this
                    // module's own fragment fn; a trapped body routes the
                    // `callback.trap` transport −2147483644 (a callback
                    // failure NEVER becomes a success sentinel).
                    let (_, name) =
                        callback_targets
                            .iter()
                            .find(|(l, _)| *l == i)
                            .ok_or_else(|| {
                                A2xReject::new(
                                    "a2c.foreign-callback",
                                    "callback lane has no named target",
                                )
                            })?;
                    let tramp = format!("a2x_cb_tramp_{}", crate::lower::sanitize(name));
                    let callee = c_fn_name(name);
                    if !self.preface.iter().any(|l| l.contains(&tramp)) {
                        self.preface.push(format!(
                            "static long long {tramp}(long long ctx, long long item) {{\n\
                             \x20   if (ctx < INT32_MIN || ctx > INT32_MAX || item < INT32_MIN || item > INT32_MAX) {{\n\
                             \x20       ace_foreign_fail(-2147483645);\n\
                             \x20   }}\n\
                             \x20   a2x_result r = {callee}((int32_t)ctx, (int32_t)item);\n\
                             \x20   if (r.trap != A2X_TRAP_NONE) {{\n\
                             \x20       ace_foreign_fail(-2147483644);\n\
                             \x20   }}\n\
                             \x20   return (long long)r.value;\n\
                             }}"
                        ));
                    }
                    arguments.push(tramp);
                }
            }
        }
        let result = self.fresh_temp();
        let wide_narrow = |out: &mut Vec<String>, temp: &str, unsigned: bool| -> String {
            if unsigned {
                out.push(format!(
                    "if ((unsigned long long)({temp}) > 0x7fffffffLL) ace_foreign_fail(-2147483646);"
                ));
            } else {
                out.push(format!(
                    "if (({temp}) < INT32_MIN || ({temp}) > INT32_MAX) ace_foreign_fail(-2147483646);"
                ));
            }
            format!("(int32_t)({temp})")
        };
        let ret_ty_resolved = if res.async_completion {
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
            self.out
                .push(format!("if ({submit} != 0) ace_foreign_fail({submit});"));
            let raw_val = self.fresh_temp();
            self.out.push(format!("long long {raw_val} = 0;"));
            let ast = self.fresh_temp();
            self.out.push(format!(
                "int32_t {ast} = a2x_async_slot_wait(&{slot}, &{raw_val});"
            ));
            self.out
                .push(format!("if ({ast} != 0) ace_foreign_fail({ast});"));
            for sh in &shadows {
                self.out
                    .push(format!("*({}) = {};", sh.orig_ptr, sh.shadow));
            }
            let out_lane = match &res.form {
                ResourceForm::Pure { ret } => Some(ret),
                ResourceForm::Fallible { out, .. } => out.as_ref(),
            };
            match out_lane {
                None => {
                    self.out.push(format!("int32_t {result} = 0;"));
                    (result, Ty::I32)
                }
                Some(ResOut::I32) => {
                    self.out
                        .push(format!("int32_t {result} = (int32_t)({raw_val});"));
                    (result, Ty::I32)
                }
                Some(ResOut::Bool) => {
                    self.out
                        .push(format!("bool {result} = ({raw_val} != 0);"));
                    (result, Ty::Bool)
                }
                Some(ResOut::F32) if res.wide_scalars => {
                    self.out.push(format!(
                        "uint32_t {result}_bits = (uint32_t){raw_val}; float {result}; memcpy(&{result}, &{result}_bits, 4);"
                    ));
                    (result, Ty::F32)
                }
                Some(ResOut::Char) if res.wide_scalars => {
                    self.out
                        .push(format!("uint32_t {result} = (uint32_t)({raw_val});"));
                    (result, Ty::Char)
                }
                Some(ResOut::I64 | ResOut::U64 | ResOut::Handle { .. }) if !res.wide_scalars => {
                    let n = wide_narrow(
                        &mut self.out,
                        &raw_val,
                        matches!(out_lane, Some(ResOut::U64)),
                    );
                    self.out.push(format!("int32_t {result} = {n};"));
                    (result, Ty::I32)
                }
                Some(ResOut::Void) if res.wide_scalars => {
                    self.out.push(format!("int32_t {result} = 0;"));
                    (result, Ty::I32)
                }
                _ => {
                    self.out
                        .push(format!("int32_t {result} = (int32_t)({raw_val});"));
                    (result, Ty::I32)
                }
            }
        } else {
            let narrow = match &res.form {
                ResourceForm::Pure { ret } => match ret {
                    ResOut::I32 => {
                        self.out.push(format!(
                            "int32_t {result} = {}({});",
                            declaration.function.symbol,
                            arguments.join(", ")
                        ));
                        for sh in &shadows {
                            self.out
                                .push(format!("*({}) = {};", sh.orig_ptr, sh.shadow));
                        }
                        None
                    }
                    ResOut::Bool => {
                        self.out.push(format!(
                            "uint8_t {result} = {}({});",
                            declaration.function.symbol,
                            arguments.join(", ")
                        ));
                        self.out.push(format!(
                            "if ((uint32_t)({result}) > 1u) ace_foreign_fail(INT32_MIN + 1);"
                        ));
                        for sh in &shadows {
                            self.out
                                .push(format!("*({}) = {};", sh.orig_ptr, sh.shadow));
                        }
                        None
                    }
                    ResOut::F32 if res.wide_scalars => {
                        self.out.push(format!(
                            "float {result} = {}({});",
                            declaration.function.symbol,
                            arguments.join(", ")
                        ));
                        return Ok((result, Ty::F32));
                    }
                    ResOut::Char if res.wide_scalars => {
                        self.out.push(format!(
                            "uint32_t {result} = {}({});",
                            declaration.function.symbol,
                            arguments.join(", ")
                        ));
                        return Ok((result, Ty::Char));
                    }
                    ResOut::OwnedStr => {
                        let ob = self.fresh_temp();
                        self.out.push(format!("AceOwnedBuf {ob} = {{0}};"));
                        arguments.push(format!("&{ob}"));
                        self.out.push(format!(
                            "{}({});",
                            declaration.function.symbol,
                            arguments.join(", ")
                        ));
                        let sr = self.fresh_temp();
                        self.out.push(format!(
                            "a2x_stro_result {sr} = a2x_str_clone((a2x_str_view){{ {ob}.ptr, (size_t){ob}.len }});"
                        ));
                        self.out.push(format!(
                            "if ({ob}.drop_fn) {ob}.drop_fn({ob}.ptr, {ob}.len, {ob}.cap);"
                        ));
                        self.out.push(format!(
                            "if ({sr}.trap != A2X_TRAP_NONE) return {f}({sr}.trap);",
                            f = self.ret.fwd_fn()
                        ));
                        self.out.push(format!("a2x_str {result} = {sr}.value;"));
                        return Ok((result, Ty::StrOwned));
                    }
                    ResOut::I64 | ResOut::Handle { .. } => {
                        self.out.push(format!(
                            "long long {result} = {}({});",
                            declaration.function.symbol,
                            arguments.join(", ")
                        ));
                        Some((result.clone(), false))
                    }
                    ResOut::U64 => {
                        self.out.push(format!(
                            "unsigned long long {result} = {}({});",
                            declaration.function.symbol,
                            arguments.join(", ")
                        ));
                        Some((result.clone(), true))
                    }
                    ResOut::U32
                    | ResOut::F32
                    | ResOut::F64
                    | ResOut::Char
                    | ResOut::Void
                    | ResOut::OwnedBytes
                    | ResOut::RecVal(_)
                    | ResOut::CEnum(_)
                    | ResOut::TypedHandle(_) => {
                        return Err(A2xReject::new(
                            "a2c.foreign-contract",
                            "wide scalar return is outside C record-text contract",
                        ));
                    }
                },
                ResourceForm::Fallible { out: lane, .. } => {
                    let Some(lane) = lane else {
                        return Err(A2xReject::new(
                            "a2c.foreign-contract",
                            "resource fallible entry without a value out",
                        ));
                    };
                    let decl_c = match lane {
                        ResOut::I32 => "int32_t",
                        ResOut::Bool => "uint8_t",
                        ResOut::F32 if res.wide_scalars => "float",
                        ResOut::Char if res.wide_scalars => "uint32_t",
                        ResOut::OwnedStr => "AceOwnedBuf",
                        ResOut::I64 | ResOut::Handle { .. } => "long long",
                        ResOut::U64 => "unsigned long long",
                        ResOut::U32
                        | ResOut::F32
                        | ResOut::F64
                        | ResOut::Char
                        | ResOut::Void
                        | ResOut::OwnedBytes
                        | ResOut::RecVal(_)
                        | ResOut::CEnum(_)
                        | ResOut::TypedHandle(_) => {
                            return Err(A2xReject::new(
                                "a2c.foreign-contract",
                                "wide scalar out is outside C record-text contract",
                            ));
                        }
                    };
                    self.out.push(format!("{decl_c} {result};"));
                    arguments.push(format!("&{result}"));
                    let status = self.fresh_temp();
                    self.out.push(format!(
                        "int32_t {status} = {}({});",
                        declaration.function.symbol,
                        arguments.join(", ")
                    ));
                    self.out
                        .push(format!("if ({status} != 0) ace_foreign_fail({status});"));
                    for sh in &shadows {
                        self.out
                            .push(format!("*({}) = {};", sh.orig_ptr, sh.shadow));
                    }
                    match lane {
                        ResOut::I32 => None,
                        ResOut::Bool => {
                            self.out.push(format!(
                                "if ((uint32_t)({result}) > 1u) ace_foreign_fail(INT32_MIN + 1);"
                            ));
                            None
                        }
                        ResOut::F32 if res.wide_scalars => return Ok((result, Ty::F32)),
                        ResOut::Char if res.wide_scalars => return Ok((result, Ty::Char)),
                        ResOut::OwnedStr => {
                            let sr = self.fresh_temp();
                            let sv = self.fresh_temp();
                            self.out.push(format!(
                                "a2x_stro_result {sr} = a2x_str_clone((a2x_str_view){{ {result}.ptr, (size_t){result}.len }});"
                            ));
                            self.out.push(format!(
                                "if ({result}.drop_fn) {result}.drop_fn({result}.ptr, {result}.len, {result}.cap);"
                            ));
                            self.out.push(format!(
                                "if ({sr}.trap != A2X_TRAP_NONE) return {f}({sr}.trap);",
                                f = self.ret.fwd_fn()
                            ));
                            self.out.push(format!("a2x_str {sv} = {sr}.value;"));
                            return Ok((sv, Ty::StrOwned));
                        }
                        ResOut::I64 | ResOut::Handle { .. } => Some((result.clone(), false)),
                        ResOut::U64 => Some((result.clone(), true)),
                        _ => unreachable!(),
                    }
                }
            };
            match narrow {
                None => (result, Ty::I32),
                Some((temp, unsigned)) => (wide_narrow(&mut self.out, &temp, unsigned), Ty::I32),
            }
        };
        Ok(ret_ty_resolved)
    }

    fn str_view_lit(value: &str) -> String {
        format!(
            "(a2x_str_view){{ (const uint8_t*){}, {}u }}",
            Self::c_str_lit(value),
            value.len()
        )
    }

    /// Lower one expression; appends pinning statements to `out`. Returns
    /// the value expression and its (representation) type.
    fn lower_expr(&mut self, id: hir::ExprId) -> Result<(String, Ty), A2xReject> {
        self.cur_expr = id.0;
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
        let e = self
            .facts
            .body
            .exprs
            .get(id.0 as usize)
            .ok_or_else(|| A2xReject::new("a2x.internal", "expr index out of range"))?;
        let ty = self.view.resolve_use_ty(e.ty)?;
        let r = self.lower_expr_kind(&e.kind, ty);
        self.depth -= 1;
        r
    }

    fn lower_expr_kind(&mut self, kind: &hir::ExprKind, ty: Ty) -> Result<(String, Ty), A2xReject> {
        match kind {
            hir::ExprKind::Unit if self.console_grants.is_some() => Ok(("0".into(), Ty::Unit)),
            hir::ExprKind::ReadLocal { local } => {
                let lty = self.local_ty(local.0)?;
                // text view/mut params pass CONTENT (a2x_str_view at the
                // ABI) — their reads are already content views
                let is_content_param = matches!(lty, Ty::Str | Ty::StrOwned)
                    && matches!(
                        self.facts.body.locals[local.0 as usize].role,
                        hir::LocalRole::Param
                    )
                    && *self
                        .local_modes
                        .get(&local.0)
                        .unwrap_or(&hir::ParamMode::View)
                        != hir::ParamMode::MoveOwn;
                let lty = if is_content_param { Ty::Str } else { lty };
                Ok((self.local_read(local.0)?, lty))
            }
            hir::ExprKind::Constant { value } => {
                if *value == i32::MIN {
                    Ok(("(int32_t)(-2147483647 - 1)".to_string(), Ty::I32))
                } else {
                    Ok((format!("(int32_t){}", value), Ty::I32))
                }
            }
            hir::ExprKind::StrLit { value } => match ty {
                // owned promotion context (AP-4): an allocation
                Ty::StrOwned => {
                    let t = self.fresh_temp();
                    self.out.push(format!(
                        "a2x_stro_result {} = a2x_str_from_lit({});",
                        t,
                        Self::str_view_lit(value)
                    ));
                    self.check_trap(&t);
                    Ok((format!("{}.value", t), Ty::StrOwned))
                }
                Ty::Str => Ok((Self::str_view_lit(value), Ty::Str)),
                other => Err(A2xReject::unsupported_type(format!(
                    "string literal typed `{:?}`",
                    other
                ))),
            },
            hir::ExprKind::CharLit { scalar } => Ok((format!("(uint32_t){}", scalar), Ty::Char)),
            hir::ExprKind::Binary { op, lhs, rhs, .. } => {
                let lt = self
                    .view
                    .resolve_use_ty(self.facts.body.exprs[lhs.0 as usize].ty)?;
                // text equality: full bytes, no normalization (pure; the
                // verifier admits only same-family text operands)
                if matches!(op, hir::BinOp::Eq | hir::BinOp::Ne) && lt.is_text() {
                    // the comparison is the CONSUMER of its view operands:
                    // materialize it, then free the operand temps
                    let mark = self.pending_frees.len();
                    let (l, lvt) = self.lower_view_value(*lhs)?;
                    let (r, rvt) = self.lower_view_value(*rhs)?;
                    let func = if matches!(op, hir::BinOp::Eq) {
                        "a2x_str_eq"
                    } else {
                        "a2x_str_ne"
                    };
                    let t = self.fresh_temp();
                    self.out.push(format!(
                        "bool {} = {}({}, {});",
                        t,
                        func,
                        self.as_view_form(l, lvt),
                        self.as_view_form(r, rvt)
                    ));
                    self.drain_since(mark);
                    return Ok((t, Ty::Bool));
                }
                let (l, _) = self.lower_pure(*lhs)?;
                let (r, _) = self.lower_pure(*rhs)?;
                match op {
                    hir::BinOp::AddI32
                    | hir::BinOp::SubI32
                    | hir::BinOp::MulI32
                    | hir::BinOp::DivI32
                    | hir::BinOp::RemI32 => {
                        let func = match op {
                            hir::BinOp::AddI32 => "a2x_add",
                            hir::BinOp::SubI32 => "a2x_sub",
                            hir::BinOp::MulI32 => "a2x_mul",
                            hir::BinOp::DivI32 => "a2x_div",
                            _ => "a2x_rem",
                        };
                        let t = self.fresh_temp();
                        self.out
                            .push(format!("a2x_result {} = {}({}, {});", t, func, l, r));
                        self.check_trap(&t);
                        Ok((format!("{}.value", t), Ty::I32))
                    }
                    hir::BinOp::LtI32
                    | hir::BinOp::LeI32
                    | hir::BinOp::GtI32
                    | hir::BinOp::GeI32
                    | hir::BinOp::Eq
                    | hir::BinOp::Ne => {
                        let o = match op {
                            hir::BinOp::LtI32 => "<",
                            hir::BinOp::LeI32 => "<=",
                            hir::BinOp::GtI32 => ">",
                            hir::BinOp::GeI32 => ">=",
                            hir::BinOp::Eq => "==",
                            _ => "!=",
                        };
                        Ok((format!("(({}) {} ({}))", l, o, r), Ty::Bool))
                    }
                    // PLAN-961: typed numeric ops via the shared matrix.
                    // PLAN-961: typed numeric ops via the shared matrix.
                    hir::BinOp::Num { op, ty } => {
                        use hir::NumOpKind as K;
                        let bty = *ty;
                        let name = crate::lower::c_bname(bty);
                        let out_ty = crate::lower::builtin_ty_of(bty)?;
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
                            return Ok((format!("(({}) {} ({}))", l, o, r), Ty::Bool));
                        }
                        if matches!(bty, hir::BuiltinType::F32 | hir::BuiltinType::F64) {
                            let chan = if matches!(bty, hir::BuiltinType::F32) {
                                "a2x_result_f32"
                            } else {
                                "a2x_result_f64"
                            };
                            let f: String = match op {
                                K::Add => return Ok((format!("(({}) + ({}))", l, r), out_ty)),
                                K::Sub => return Ok((format!("(({}) - ({}))", l, r), out_ty)),
                                K::Mul => return Ok((format!("(({}) * ({}))", l, r), out_ty)),
                                K::Div => format!("a2x_div_{name}"),
                                K::Rem => format!("a2x_rem_{name}"),
                                _ => {
                                    return Err(A2xReject::unsupported_op(format!(
                                        "float bit op {op:?}"
                                    )))
                                }
                            };
                            let t = self.fresh_temp();
                            self.out.push(format!("{chan} {t} = {f}({l}, {r});"));
                            self.check_trap(&t);
                            return Ok((format!("{t}.value"), out_ty));
                        }
                        let chan = crate::lower::c_typed_int_op_result_ty(out_ty)?;
                        let dom = crate::lower::c_dom_ty(out_ty)?;
                        let cast = crate::lower::c_ty(out_ty)?;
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
                        let t = self.fresh_temp();
                        self.out
                            .push(format!("{chan} {t} = {f}(({dom})({l}), ({dom})({r}));"));
                        self.check_trap(&t);
                        Ok((format!("(({cast})({t}.value))"), out_ty))
                    }
                }
            }
            hir::ExprKind::Unary { op, operand } => {
                let (o, _) = self.lower_pure(*operand)?;
                match op {
                    hir::UnaryOp::NegI32 => {
                        let t = self.fresh_temp();
                        self.out.push(format!("a2x_result {} = a2x_neg({});", t, o));
                        self.check_trap(&t);
                        Ok((format!("{}.value", t), Ty::I32))
                    }
                    hir::UnaryOp::NotBool => Ok((format!("(!({}))", o), Ty::Bool)),
                    // PLAN-961: typed negation (float inline; signed
                    // via the checked helper pinned on a typed temp).
                    hir::UnaryOp::NegNumeric(bty) => {
                        let out_ty = crate::lower::builtin_ty_of(*bty)?;
                        if matches!(bty, hir::BuiltinType::F32 | hir::BuiltinType::F64) {
                            return Ok((format!("(-({}))", o), out_ty));
                        }
                        let name = match bty {
                            hir::BuiltinType::I8 => "a2x_neg_i8",
                            hir::BuiltinType::I64 => "a2x_neg_i64",
                            other => {
                                return Err(A2xReject::unsupported_op(format!(
                                    "typed negation on {other:?}"
                                )))
                            }
                        };
                        let t = self.fresh_temp();
                        self.out
                            .push(format!("a2x_result_i64 {t} = {name}((int64_t){o});"));
                        self.check_trap(&t);
                        Ok((format!("{t}.value"), out_ty))
                    }
                }
            }
            hir::ExprKind::Logical { op, lhs, rhs } => {
                // LHS always evaluates; the RHS's statements live inside
                // the guard so an untaken side never runs (short-circuit)
                let (l, _) = self.lower_pure(*lhs)?;
                let mut side = FnLoweringRt {
                    view: self.view,
                    facts: self.facts,
                    console_grants: self.console_grants,
                    ret: self.ret.clone(),
                    local_names: clone_map(&self.local_names),
                    local_tys: self.local_tys.clone(),
                    local_modes: self.local_modes.clone(),
                    param_passes: self.param_passes.clone(),
                    plan: self.plan,
                    pending_frees: Vec::new(),
                    out: Vec::new(),
                    preface: Vec::new(),
                    temp_counter: self.temp_counter,
                    loop_stack: self.loop_stack.clone(),
                    cur_block: self.cur_block,
                    cur_stmt: self.cur_stmt,
                    cur_expr: self.cur_expr,
                    depth: self.depth,
                };
                let (r, _) = side.lower_pure(*rhs)?;
                let side_stmts = side.out;
                let side_pending = side.pending_frees;
                self.temp_counter = side.temp_counter;
                let t = self.fresh_temp();
                self.out.push(format!("bool {} = (bool)({});", t, l));
                let guard = match op {
                    hir::LogicOp::And => format!("if ({}) {{", t),
                    hir::LogicOp::Or => format!("if (!{}) {{", t),
                };
                self.out.push(guard);
                for s in &side_stmts {
                    self.out.push(format!("    {}", s));
                }
                for name in side_pending {
                    self.out.push(format!("    a2x_str_free(&{});", name));
                }
                self.out.push(format!("{} = (bool)({});", t, r));
                self.out.push("}".to_string());
                Ok((t, Ty::Bool))
            }
            hir::ExprKind::Call {
                callee,
                eval_args,
                bindings,
            } => {
                let target_id = callee.0 as usize;
                if let Some(grants) = self.console_grants {
                    if let Some(symbol) = self.view.sched_symbol(target_id) {
                        return self.lower_console_call(symbol, eval_args, ty, grants);
                    }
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
                    let t = self.fresh_temp();
                    self.out.push(format!("int32_t {} = {}();", t, func));
                    return Ok((t, Ty::I32));
                }
                // PLAN-1041: a platform-operation intrinsic maps to its
                // runtime stub (a2x_io_* / a2x_mem_* in the appended
                // platform runtime); str params pass content views.
                if let Some(sym) = self.view.platform_symbol(target_id) {
                    let op = ace_core::source::platform_io::PLATFORM_SOURCE_OPS
                        .iter()
                        .find(|o| o.symbol == sym)
                        .ok_or_else(|| {
                            A2xReject::unsupported_expr(format!(
                                "platform operation `{sym}` has no C stub"
                            ))
                        })?;
                    let func = format!("a2x_{}", op.callee);
                    let mut args = Vec::with_capacity(eval_args.len());
                    for (i, &a) in eval_args.iter().enumerate() {
                        let pty = op
                            .params
                            .get(i)
                            .copied()
                            .unwrap_or(ace_core::source::resolve::VT::I32);
                        if matches!(pty, ace_core::source::resolve::VT::Str) {
                            let (v, aty) = self.lower_view_value(a)?;
                            args.push(self.as_view_form(v, aty));
                        } else {
                            let (v, _) = self.lower_pure(a)?;
                            args.push(v);
                        }
                    }
                    let t = self.fresh_temp();
                    self.out
                        .push(format!("int32_t {} = {}({});", t, func, args.join(", ")));
                    return Ok((t, Ty::I32));
                }
                // PLAN-981（A2C 宿主面）：AGE gfx 宿主 op → C 宿主 extern
                // （`a2x_gfx_<callee>`，点分改下划线；宿主实现/链接归 C 宿主
                // ——AC 车道 1068/T-04。声明页随运行时头追加，见
                // `rt_runtime::write_gfx_host_declarations`）。标量结果 op 全量；
                // 端口 record 3 op（segment/sweep/image2d.png）的 C 侧 record
                // 返回 stub 属端口 ABI 的 C 腿，本刀具名拒（不伪造 record）。
                if let Some(sym) = self.view.gfx_symbol(target_id) {
                    let op =
                        ace_core::source::age_resources::gfx_by_symbol(sym).ok_or_else(|| {
                            A2xReject::unsupported_expr(format!(
                                "gfx host op `{sym}` is not in the checked service table"
                            ))
                        })?;
                    // 端口 record 结果：**具名 out 指针 ABI**（按 `AGE_PORT_FIELDS`
                    // 声明序逐字段；宿主无需 C record typedef——与 AV 的字段序
                    // 契约同源）。宿主状态 0=成功，非 0=fault 码（生成侧折叠为
                    // typed `A2X_TRAP_RESOURCE`，零效果）。
                    let port_fields: &[(&str, &str)] = match op.result {
                        ace_core::source::age_resources::AgeGfxResult::Port(port) => {
                            ace_core::source::age_resources::AGE_PORT_FIELDS
                                .iter()
                                .find(|(p, _)| *p == port)
                                .map(|(_, fs)| fs)
                                .ok_or_else(|| {
                                    A2xReject::unsupported_expr(format!(
                                        "gfx host op `{sym}` returns unknown port `{port}`"
                                    ))
                                })?
                        }
                        _ => &[],
                    };
                    if eval_args.len() != op.params.len() {
                        return Err(A2xReject::new(
                            "a2x.internal",
                            format!(
                                "gfx host call `{sym}` carries {} arguments, the checked \
                                 signature has {}",
                                eval_args.len(),
                                op.params.len()
                            ),
                        ));
                    }
                    let func = format!("a2x_gfx_{}", op.callee.replace('.', "_"));
                    let mut args = Vec::with_capacity(eval_args.len());
                    for (i, &a) in eval_args.iter().enumerate() {
                        match op.params[i] {
                            ace_core::source::age_resources::AgeGfxParam::Scalar(
                                ace_core::source::resolve::VT::Str,
                            ) => {
                                let (v, aty) = self.lower_view_value(a)?;
                                args.push(self.as_view_form(v, aty));
                            }
                            ace_core::source::age_resources::AgeGfxParam::Scalar(_) => {
                                let (v, _) = self.lower_pure(a)?;
                                args.push(v);
                            }
                            ace_core::source::age_resources::AgeGfxParam::Port(_) => {
                                return Err(A2xReject::unsupported_expr(format!(
                                    "gfx host call `{sym}` takes a port reference parameter; \
                                     host-op port parameters are outside the C lane"
                                )));
                            }
                        }
                    }
                    // 端口 record 结果（标量结果沿下方原路径）。
                    if let ace_core::source::age_resources::AgeGfxResult::Port(port) = op.result {
                        let cr = c_record_name(port);
                        // 字段 out 槽：声明序具名指针，**槽名带唯一计数**
                        //（同一函数内两次查询不重名）。标量字段（f32/i32/bool）
                        // 直填；**owned-Str 端口字段**（Image2D.sha256）经
                        // `a2x_stro_result` 包装——宿主用运行时 str helper 构造
                        // owned 缓冲、调用侧核 wrapper trap 后**移动**进 record
                        // 字段（record free 负责释放；022 内容身份语义）。
                        let uid = self.temp_counter;
                        self.temp_counter += 1;
                        let slot = |fname: &str| format!("s_{}_{}", fname, uid);
                        let mut field_slots: Vec<(&str, &str)> = Vec::new();
                        let mut str_slots: Vec<&str> = Vec::new();
                        for (fname, fty) in port_fields {
                            let sname = slot(fname);
                            let decl = match *fty {
                                "f32" => format!("float {sname};"),
                                "i32" => format!("int32_t {sname};"),
                                "bool" => format!("bool {sname};"),
                                "Str" => {
                                    str_slots.push(fname);
                                    format!("a2x_stro_result {sname};")
                                }
                                other => {
                                    return Err(A2xReject::unsupported_op(format!(
                                        "`{sym}`'s port field `{fname}` has type `{other}`; \
                                         the named out-slot ABI carries scalar and owned-Str \
                                         fields only"
                                    )))
                                }
                            };
                            self.out.push(decl);
                            args.push(format!("&{sname}"));
                            field_slots.push((fname, fty));
                        }
                        // 期望类型 = 调用槽的名义 record（HIR 类型表索引）。
                        let rec_ty = match ty {
                            Ty::Record(idx) => Ty::Record(idx),
                            other => {
                                return Err(A2xReject::new(
                                    "a2x.internal",
                                    format!(
                                        "gfx port-record call `{sym}` sits in a `{}` slot; \
                                         the nominal port record is required",
                                        other.as_str()
                                    ),
                                ))
                            }
                        };
                        let t = self.fresh_temp();
                        let st = self.fresh_temp();
                        let mut ok_fill = String::new();
                        for (fname, fty) in &field_slots {
                            let cfield = format!("f_{}", crate::lower::sanitize(fname));
                            let sname = slot(fname);
                            if *fty == "Str" {
                                // owned-Str：wrapper 的值**移动**进 record 字段
                                //（record free 释放；宿主不再拥有）。
                                ok_fill.push_str(&format!("{t}.value.{cfield} = {sname}.value;\n"));
                            } else {
                                ok_fill.push_str(&format!("{t}.value.{cfield} = {sname};\n"));
                            }
                        }
                        // owned-Str wrapper 的 trap 在成功分支内逐字段核
                        //（声明序）：任一 trap ⇒ 整个 record 折叠 fwd（record
                        // 尚未提交任何字段——零效果）。
                        let mut fill_body = format!("{ok_fill}    {t}.trap = A2X_TRAP_NONE;\n");
                        for fname in str_slots.iter().rev() {
                            let sname = slot(fname);
                            fill_body = format!(
                                "if ({sname}.trap != A2X_TRAP_NONE) {{\n\
                                 \x20   {t} = a2x_fwd_{cr}({sname}.trap);\n\
                                 }} else {{\n{fill_body}\
                                 \x20   }}\n"
                            );
                        }
                        self.out.push(format!(
                            "int32_t {st} = {func}({args});\n\
                             a2x_res_{cr} {t};\n\
                             if ({st} != 0) {{\n\
                             \x20   {t} = a2x_fwd_{cr}(A2X_TRAP_RESOURCE);\n\
                             }} else {{\n{fill_body}\
                             \x20   }}\n",
                            args = args.join(", ")
                        ));
                        self.check_trap(&t);
                        return Ok((format!("{t}.value"), rec_ty));
                    }
                    let (ctype, rty) = match op.result {
                        ace_core::source::age_resources::AgeGfxResult::Scalar(
                            ace_core::source::resolve::VT::I32,
                        ) => ("int32_t", Ty::I32),
                        ace_core::source::age_resources::AgeGfxResult::Scalar(
                            ace_core::source::resolve::VT::F32,
                        ) => ("float", Ty::F32),
                        ace_core::source::age_resources::AgeGfxResult::Scalar(
                            ace_core::source::resolve::VT::Bool,
                        ) => ("bool", Ty::Bool),
                        _ => {
                            return Err(A2xReject::unsupported_op(format!(
                                "gfx host op `{sym}` result kind is outside the C scalar channel"
                            )))
                        }
                    };
                    let t = self.fresh_temp();
                    self.out
                        .push(format!("{ctype} {t} = {func}({});", args.join(", ")));
                    return Ok((t, rty));
                }
                // PLAN-939: a RESOURCE foreign call (text-record domain) —
                // resource-sig admission plus the frozen lane conversions
                // (V-01/V-04/V-15).
                if let Some(declaration) = self.view.foreign_by_def(target_id).cloned() {
                    return self.lower_foreign_resource_call(&declaration, eval_args, bindings);
                }
                let (c_name, target_params, result_ty) =
                    if let Some(t) = self.view.fn_by_def(target_id) {
                        (c_name_of(t), t.params.clone(), t.result)
                    } else if let Some(x) = self.view.external_by_def(target_id) {
                        let n = match x.kind {
                            FnKind::Free => c_fn_name(&x.source_name),
                            FnKind::Method { .. } => c_method_name(&x.source_name),
                        };
                        (
                            n,
                            x.params
                                .iter()
                                .map(|ty| ParamFacts {
                                    name: String::new(),
                                    ty: *ty,
                                    mode: hir::ParamMode::View,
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
                // source-order pinning of EVERY argument, mode-aware; the
                // view-consumed owned temps of THESE arguments free right
                // after this call (scoped: outer pending temps stay)
                let mark = self.pending_frees.len();
                let n = target_params.len();
                let mode_of_arg = |arg_idx: u32| -> hir::ParamMode {
                    bindings
                        .iter()
                        .find(|b| b.arg == arg_idx)
                        .and_then(|b| target_params.get(b.param as usize))
                        .map(|p| p.mode)
                        .unwrap_or(hir::ParamMode::View)
                };
                let mut slots: Vec<(String, Ty)> = Vec::with_capacity(eval_args.len());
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
                        self.lower_view_value(arg)?
                    } else {
                        self.lower_pure(arg)?
                    };
                    slots.push((v, aty));
                }
                let mut placed: Vec<Option<(String, Ty)>> = vec![None; n];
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
                    args.push(self.legalize_arg(
                        raw,
                        aty,
                        target_params[i].mode,
                        target_params[i].ty,
                    ));
                }
                let args = args.join(", ");
                let callee_ret =
                    ret_kind_of(self.view, result_ty, self.console_grants.is_some())?;
                let t = self.fresh_temp();
                self.out.push(format!(
                    "{} {} = {}({});",
                    callee_ret.c_ret_ty(),
                    t,
                    c_name,
                    args
                ));
                self.check_trap(&t);
                self.drain_since(mark);
                Ok((format!("{}.value", t), result_ty))
            }
            // ---- text operations (fallible roots pin) ----
            hir::ExprKind::TextLen { operand } => {
                let mark = self.pending_frees.len();
                let (v, vt) = self.lower_view_value(*operand)?;
                self.one_arg_result(
                    mark,
                    "a2x_str_len",
                    &[self.as_view_form(v, vt)],
                    Ty::I32,
                    "a2x_result",
                )
            }
            hir::ExprKind::TextLenBytes { operand } => {
                let mark = self.pending_frees.len();
                let (v, vt) = self.lower_view_value(*operand)?;
                self.one_arg_result(
                    mark,
                    "a2x_str_len_bytes",
                    &[self.as_view_form(v, vt)],
                    Ty::I32,
                    "a2x_result",
                )
            }
            hir::ExprKind::TextCharAt { operand, index } => {
                let mark = self.pending_frees.len();
                let (v, vt) = self.lower_view_value(*operand)?;
                let (i, _) = self.lower_pure(*index)?;
                self.one_arg_result(
                    mark,
                    "a2x_str_char_at",
                    &[self.as_view_form(v, vt), i],
                    Ty::Char,
                    "a2x_char_result",
                )
            }
            hir::ExprKind::TextSlice {
                operand,
                start,
                end,
            } => {
                let mark = self.pending_frees.len();
                let (v, vt) = self.lower_view_value(*operand)?;
                let (s, _) = self.lower_pure(*start)?;
                let (e, _) = self.lower_pure(*end)?;
                self.one_arg_result(
                    mark,
                    "a2x_str_slice",
                    &[self.as_view_form(v, vt), s, e],
                    Ty::Str,
                    "a2x_strv_result",
                )
            }
            hir::ExprKind::TextConcat { lhs, rhs } => {
                let mark = self.pending_frees.len();
                let (l, lt) = self.lower_view_value(*lhs)?;
                let (r, rt) = self.lower_view_value(*rhs)?;
                self.one_arg_result(
                    mark,
                    "a2x_str_concat",
                    &[self.as_view_form(l, lt), self.as_view_form(r, rt)],
                    Ty::StrOwned,
                    "a2x_stro_result",
                )
            }
            hir::ExprKind::TextClone { operand } => {
                let mark = self.pending_frees.len();
                let (v, vt) = self.lower_view_value(*operand)?;
                self.one_arg_result(
                    mark,
                    "a2x_str_clone",
                    &[self.as_view_form(v, vt)],
                    Ty::StrOwned,
                    "a2x_stro_result",
                )
            }
            // PLAN-964 (L-22/FStr): I32 → decimal owned Str.
            hir::ExprKind::TextDisplay { operand } => {
                let mark = self.pending_frees.len();
                let (v, ty) = self.lower_pure(*operand)?;
                if ty == Ty::F32 {
                    return Err(A2xReject::unsupported_expr("C f32 text display"));
                }
                self.one_arg_result(
                    mark,
                    "a2x_str_display_i32",
                    &[v],
                    Ty::StrOwned,
                    "a2x_stro_result",
                )
            }
            hir::ExprKind::TextToOwned { operand } => {
                let mark = self.pending_frees.len();
                let (v, vt) = self.lower_view_value(*operand)?;
                self.one_arg_result(
                    mark,
                    "a2x_str_to_owned",
                    &[self.as_view_form(v, vt)],
                    Ty::StrOwned,
                    "a2x_stro_result",
                )
            }
            hir::ExprKind::TextToBorrowed { operand } => {
                let (v, vt) = self.lower_view_value(*operand)?;
                Ok((self.as_view_form(v, vt), Ty::Str))
            }
            hir::ExprKind::CharToCodepoint { operand } => {
                let (v, _) = self.lower_pure(*operand)?;
                Ok((format!("a2x_char_to_codepoint({})", v), Ty::I32))
            }
            hir::ExprKind::CharFromCodepoint { operand } => {
                let mark = self.pending_frees.len();
                let (v, _) = self.lower_pure(*operand)?;
                self.one_arg_result(
                    mark,
                    "a2x_char_from_codepoint",
                    &[v],
                    Ty::Char,
                    "a2x_char_result",
                )
            }
            // PLAN-975 B1: `c.to(Str)` — char materialized as a fresh
            // owned 1-scalar Str (the shared decode/parse primitive).
            hir::ExprKind::TextFromChar { operand } => {
                let mark = self.pending_frees.len();
                let (v, _) = self.lower_pure(*operand)?;
                self.one_arg_result(
                    mark,
                    "a2x_str_from_char",
                    &[v],
                    Ty::StrOwned,
                    "a2x_stro_result",
                )
            }
            // ---- record operations ----
            // PLAN-981（A2C f32 常量腿，2026-11-18 用户裁定）：类型化数值常量
            // ——按位构造器（`a2x_f32_bits(<bits>u)`；NaN payload/-0.0 逐位存活），
            // 与 scalar 车道（lower.rs `numeric_const_c`）同一拼写；float 字面量
            // 恒经此臂。helper 由运行时页承载（`RT_NUMCONST_C`）。
            hir::ExprKind::NumericConst { ty: bty, bits } => {
                let text = crate::lower::numeric_const_c(*bty, *bits)?;
                let out_ty = crate::lower::builtin_ty_of(*bty)?;
                Ok((text, out_ty))
            }
            hir::ExprKind::RecordCtor {
                record,
                eval_args,
                bindings,
            } => {
                let rec = self
                    .view
                    .record(record.0)
                    .ok_or_else(|| A2xReject::new("a2x.internal", "unknown record type in ctor"))?;
                // source-order evaluation (pins), then placement by
                // field in declaration order
                let mut slots: Vec<String> = Vec::with_capacity(eval_args.len());
                for &a in eval_args {
                    let (v, _) = self.lower_pure(a)?;
                    slots.push(v);
                }
                let mut fields: Vec<Option<(String, String)>> = vec![None; rec.fields.len()];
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
                    fields[f] = Some((c_field_name(&rec.fields[f].name), v));
                }
                let t = self.fresh_temp();
                self.out
                    .push(format!("{} {};", c_record_name(&rec.name), t));
                for (i, f) in fields.into_iter().enumerate() {
                    let (fname, v) = f.ok_or_else(|| {
                        A2xReject::new("a2x.internal", format!("ctor field #{} left unbound", i))
                    })?;
                    self.out.push(format!("{}.{} = {};", t, fname, v));
                }
                Ok((t, ty))
            }
            hir::ExprKind::FieldGet { base, path } => {
                let (b, _) = self.lower_pure(*base)?;
                let root_ty = self
                    .view
                    .resolve_use_ty(self.facts.body.exprs[base.0 as usize].ty)?;
                let ids: Vec<u32> = path.iter().map(|f| f.0).collect();
                let (names, field_ty) = self.field_names_of(root_ty, &ids)?;
                let mut place = b;
                for n in &names {
                    place.push('.');
                    place.push_str(n);
                }
                // a Str field reads as a view but renders as an owner
                // place — consumers convert by representation
                Ok((place, field_ty))
            }
            hir::ExprKind::BorrowView { base } => {
                let (b, _) = self.lower_pure(*base)?;
                Ok((format!("&({})", b), ty))
            }
            hir::ExprKind::BorrowMut { local } => {
                let name = self.local_read(local.0)?;
                Ok((format!("&({})", name), ty))
            }
            hir::ExprKind::Move { inner } => {
                // whole-root ownership transfer: the C struct/owner copy
                // IS the transfer; the source dies here (verifier-enforced
                // — the wrapper must wrap a whole-local read)
                let inner_expr = self
                    .facts
                    .body
                    .exprs
                    .get(inner.0 as usize)
                    .ok_or_else(|| A2xReject::new("a2x.internal", "expr index out of range"))?;
                if !matches!(inner_expr.kind, hir::ExprKind::ReadLocal { .. }) {
                    return Err(A2xReject::unsupported_expr(
                        "`.move` wrapper must wrap a whole-local read",
                    ));
                }
                self.lower_expr(*inner)
            }
            hir::ExprKind::RecordClone { record, base } => {
                // explicit DEEP clone (PLAN-782): per-record generated
                // helper, fallible (Resource)
                let rec = self.view.record(record.0).ok_or_else(|| {
                    A2xReject::new("a2x.internal", "unknown record type in RecordClone")
                })?;
                let mark = self.pending_frees.len();
                let (b, _) = self.lower_view_value(*base)?;
                let helper = format!("a2x_rt_clone_{}", c_record_name(&rec.name));
                let t = self.fresh_temp();
                self.out.push(format!(
                    "a2x_res_{} {} = {}(&({}));",
                    c_record_name(&rec.name),
                    t,
                    helper,
                    b
                ));
                self.check_trap(&t);
                self.drain_since(mark);
                Ok((format!("{}.value", t), Ty::Record(record.0)))
            }
            other => Err(A2xReject::unsupported_expr(format!(
                "in `{}`: expression kind `{:?}` is outside the C record-text surface",
                self.facts.name, other
            ))),
        }
    }

    /// Pin a fresh `<wrapper> t = <func>(<args>);` + trap check, then
    /// free the view-consumed operand temps registered since `mark`.
    fn one_arg_result(
        &mut self,
        mark: usize,
        func: &str,
        args: &[String],
        ty: Ty,
        wrapper: &str,
    ) -> Result<(String, Ty), A2xReject> {
        let t = self.fresh_temp();
        self.out.push(format!(
            "{} {} = {}({});",
            wrapper,
            t,
            func,
            args.join(", ")
        ));
        self.check_trap(&t);
        self.drain_since(mark);
        Ok((format!("{}.value", t), ty))
    }

    /// Legalize a placed call argument against its target param's mode.
    fn legalize_arg(&self, raw: String, aty: Ty, mode: hir::ParamMode, pty: Ty) -> String {
        match (mode, pty) {
            // text view AND mut-text params take CONTENT views
            (_, Ty::Str | Ty::StrOwned) if mode != hir::ParamMode::MoveOwn => {
                self.as_view_form(raw, aty)
            }
            (hir::ParamMode::View, Ty::Record(_)) => {
                if raw.starts_with('&') {
                    raw
                } else {
                    format!("&({})", raw)
                }
            }
            (hir::ParamMode::MutBorrow, Ty::Record(_)) => {
                if raw.starts_with('&') {
                    raw
                } else {
                    format!("&({})", raw)
                }
            }
            _ => raw,
        }
    }

    fn lower_console_call(
        &mut self,
        symbol: &str,
        args: &[hir::ExprId],
        result: Ty,
        grants: &[String],
    ) -> Result<(String, Ty), A2xReject> {
        use ace_core::source::{console, resolve::VT};

        let (operand, capability) = console::signature(symbol).ok_or_else(|| {
            A2xReject::unsupported_op(format!("unsupported C language intrinsic {symbol}"))
        })?;
        if !grants.iter().any(|grant| grant == capability) {
            return Err(A2xReject::new(
                "host.unauthorized",
                format!("{capability} required for {symbol}"),
            ));
        }
        let [arg] = args else {
            return Err(A2xReject::unsupported_expr("console calls require one argument"));
        };
        let writer = match operand {
            VT::Str => "a2x_console_text",
            VT::I32 => "a2x_console_i32",
            VT::Bool => "a2x_console_bool",
            VT::Char => "a2x_console_char",
            _ => {
                return Err(A2xReject::unsupported_op(format!(
                    "unsupported C console operand for {symbol}"
                )))
            }
        };
        let stream = if capability == console::STDOUT {
            "stdout"
        } else {
            "stderr"
        };
        let mark = self.pending_frees.len();
        let (value, ty) = self.lower_view_value(*arg)?;
        let value = self.as_view_form(value, ty);
        let temp = self.fresh_temp();
        self.out
            .push(format!("a2x_result {temp} = {writer}({stream}, {value});"));
        self.check_trap(&temp);
        self.drain_since(mark);
        Ok((format!("{temp}.value"), result))
    }

    /// Lower + pin a side-effect-free value (fallible roots pin at their
    /// source-order position; pure roots pass through).
    fn lower_pure(&mut self, id: hir::ExprId) -> Result<(String, Ty), A2xReject> {
        let (v, ty) = self.lower_expr(id)?;
        if self.needs_pin(&v) {
            let t = self.fresh_temp();
            let cty = self.pinned_decl_ty(ty)?;
            self.out.push(format!("{} {} = {};", cty, t, v));
            Ok((t, ty))
        } else {
            Ok((v, ty))
        }
    }

    /// Like [`lower_pure`] for OWNING positions (let/assign/return/move
    /// args): a pinned owned temporary transfers ownership onward (no
    /// pending free).
    fn lower_move_value(&mut self, id: hir::ExprId) -> Result<(String, Ty), A2xReject> {
        self.lower_pure(id)
    }

    /// Like [`lower_pure`] for VIEW positions (len/concat/eq operands,
    /// view args): an owned pinned temporary is consumed as a view, so it
    /// frees right after its consumer.
    fn lower_view_value(&mut self, id: hir::ExprId) -> Result<(String, Ty), A2xReject> {
        let (v, ty) = self.lower_expr(id)?;
        if self.needs_pin(&v) {
            let t = self.fresh_temp();
            let cty = self.pinned_decl_ty(ty)?;
            self.out.push(format!("{} {} = {};", cty, t, v));
            if matches!(ty, Ty::StrOwned) {
                self.pending_frees.push(t.clone());
            }
            Ok((t, ty))
        } else {
            Ok((v, ty))
        }
    }

    /// Whether a lowered expression is a pinned fallible root (`tN.value`)
    /// needing a side-effect-free local before reuse (marks already pin in
    /// their call branch; pure views/cmp/literals pass through).
    fn needs_pin(&self, v: &str) -> bool {
        v.contains(".value")
    }
}

fn clone_map(m: &HashMap<u32, String>) -> HashMap<u32, String> {
    m.iter().map(|(k, v)| (*k, v.clone())).collect()
}

/// 生成 C 文本中 `name` 是否作为**完整标识符**出现（避免 `l1_b` 命中
/// `l1_b2`）。用于判定具体化后是否留有幻影形参。
pub(crate) fn uses_c_ident(text: &str, name: &str) -> bool {
    let bytes = text.as_bytes();
    let nb = name.as_bytes();
    if nb.is_empty() {
        return false;
    }
    let mut start = 0usize;
    while let Some(pos) = text[start..].find(name) {
        let at = start + pos;
        let before_ok = at == 0 || !is_c_ident_byte(bytes[at - 1]);
        let end = at + nb.len();
        let after_ok = end >= bytes.len() || !is_c_ident_byte(bytes[end]);
        if before_ok && after_ok {
            return true;
        }
        start = at + nb.len();
    }
    false
}

fn is_c_ident_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// Lower ONE record-text function of the view to its [`CFnRt`].
pub fn lower_fn_rt(view: &SemanticView<'_>, facts: &FnFacts<'_>) -> Result<CFnRt, A2xReject> {
    lower_fn_rt_with_console(view, facts, None)
}

pub(crate) fn lower_fn_rt_with_console(
    view: &SemanticView<'_>,
    facts: &FnFacts<'_>,
    console_grants: Option<&[String]>,
) -> Result<CFnRt, A2xReject> {
    let mut local_names = HashMap::new();
    for (idx, local) in facts.body.locals.iter().enumerate() {
        let s = sanitize(&local.name);
        let name = if s.is_empty() {
            format!("l{}", idx)
        } else {
            format!("l{}_{}", idx, s)
        };
        local_names.insert(idx as u32, name);
    }
    let mut local_tys = HashMap::new();
    for (idx, local) in facts.body.locals.iter().enumerate() {
        local_tys.insert(idx as u32, view.resolve_use_ty(local.ty)?);
    }
    // parameter locals in parameter order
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
    // the i-th param local pairs with facts.params[i] (both in parameter
    // order — no name matching)
    let mut local_modes = HashMap::new();
    for (i, &id) in param_locals.iter().enumerate() {
        local_modes.insert(id, facts.params[i].mode);
    }
    let mut params = Vec::with_capacity(param_locals.len());
    let mut param_passes = HashMap::new();
    for (i, &id) in param_locals.iter().enumerate() {
        let p = &facts.params[i];
        let pass = param_pass(p.mode, p.ty);
        let cty = match pass {
            ParamPass::Value => c_value_ty(view, p.ty)?,
            ParamPass::ContentView => "a2x_str_view".to_string(),
            ParamPass::ConstPtr => format!("const {}*", c_value_ty(view, p.ty)?),
            ParamPass::MutPtr => format!("{}*", c_value_ty(view, p.ty)?),
        };
        params.push((cty, local_names[&id].clone()));
        param_passes.insert(id, pass);
    }
    let ret = ret_kind_of(view, facts.result, console_grants.is_some())?;
    let plan = view.body_plan(facts);
    let mut lowering = FnLoweringRt {
        view,
        facts,
        console_grants,
        ret: ret.clone(),
        local_names,
        local_tys,
        local_modes,
        param_passes,
        plan,
        pending_frees: Vec::new(),
        out: Vec::new(),
        preface: Vec::new(),
        temp_counter: 0,
        loop_stack: Vec::new(),
        cur_block: 0,
        cur_stmt: 0,
        cur_expr: 0,
        depth: 0,
    };
    // declarations for every non-param local, in index order
    for (idx, local) in facts.body.locals.iter().enumerate() {
        if matches!(local.role, hir::LocalRole::Param) {
            continue;
        }
        let ty = view.resolve_use_ty(local.ty)?;
        let cty = match ty {
            Ty::Str => "a2x_str_view".to_string(),
            Ty::Unit if console_grants.is_some() => "int32_t".into(),
            other => c_value_ty(view, other)?,
        };
        lowering
            .out
            .push(format!("{} {};", cty, lowering.local_names[&(idx as u32)]));
    }
    lowering.lower_block(hir::BlockId(0))?;
    // /W4 /WX：泛型具体化后可能留下**幻影参数**（只由类型参数 U 占位的
    // 形参在具体体里未被读取）。生成 C 必须显式消费形参，否则 cl 以
    // C4100 视为错误——与既有 `(void)r; /* /W4: ... */` 同一处理方式，
    // 不改用户可观察行为，也不放宽告警门。
    let decl_count = lowering.out.len();
    let mut voids = Vec::new();
    {
        let mut text = lowering.out.join("\n");
        text.push('\n');
        text.push_str(&lowering.preface.join("\n"));
        for (_cty, name) in &params {
            if !uses_c_ident(&text, name) {
                voids.push(format!(
                    "    (void){name}; /* /W4: parameter unused after instantiation */"
                ));
            }
        }
    }
    if !voids.is_empty() {
        let tail = lowering.out.split_off(decl_count);
        lowering.out.extend(voids);
        lowering.out.extend(tail);
    }
    Ok(CFnRt {
        name: c_name_of(facts),
        ret,
        params,
        origin: facts.origin,
        body: lowering.out,
        preface: lowering.preface,
    })
}

/// Lower every record-text function of a produce batch (def order in the
/// caller's hands — the session assembles by `def_index`).
pub fn lower_functions_rt<'a>(
    view: &SemanticView<'a>,
    fns: &[&FnFacts<'a>],
) -> Result<Vec<CFnRt>, A2xReject> {
    let mut out = Vec::with_capacity(fns.len());
    for f in fns {
        out.push(lower_fn_rt(view, f)?);
    }
    Ok(out)
}
