//! Phase 3 (`SP3-A`, `PLAN-1312`): Full-language query fact pages using
//! [`GlobalTypeInterner`] and [`PortableType`] on top of [`ManagedStore`]
//! layer [`FULL_SQ_LAYER`] (`"S1312"`).
//!
//! Scalar SQ-A (`facts.rs` / `store.rs`, layer `"S934"`) remains completely
//! untouched and isolated; this module covers full Auto types (records, enums,
//! lists, tuples, objects, closures, tasks, futures, deferred, extern handles)
//! without process-local `VT`/`LocalRef` handles leaking across pages.

use crate::facts::PortableDiag;
use crate::ident::content_version;
use crate::store::{PageReadError, SQ_CARRIER};
use crate::walk::NodeId;
use ace_artifacts::identity::QueryKey as StoreQueryKey;
use ace_artifacts::store::{ManagedStore, PutRequest};
use ace_core::hir::ObjectKey;
use ace_core::source::ast::Receiver;
use ace_core::source::resolve::{
    FStrPart, LocalRef, RBlock, RExprKind, RStmt, ResolvedArg, ResolvedExpr, ResolvedFn,
    ResolvedProgram, VT,
};
use ace_core::source::type_interner::{GlobalTypeInterner, PortableType, TypeId};
use ace_semantics_contract::{ContentVersion, LogicalId};
use blake3::Hasher;
use std::collections::BTreeMap;
use std::path::Path;

/// Isolated artifact store layer id for full-language SQ pages (separate from `"S934"`).
pub const FULL_SQ_LAYER: &str = "S1312";
/// Root kind for full-language SQ pages pinned in a project.
pub const FULL_SQ_ROOT_KIND: &str = "source-full-sq";
/// Producer identity for full-language SQ pages.
pub const FULL_SQ_PRODUCER: &str = "plan1312/full-sq";
/// Schema identity for full-language SQ pages.
pub const FULL_SQ_SCHEMA: &str = "ac1312/full-sq/v1";
/// Profile identity for full-language SQ pages.
pub const FULL_SQ_PROFILE: &str = "source-sq-full/1";
/// Solver/resolver algorithm identity for full-language SQ pages.
pub const FULL_SQ_ALGO: &str = "ace-resolve-full/1";
/// Domain-separated hash domains for logical id, fn sig, fn body, and query key.
pub const FULL_LOGICAL_DOMAIN: &str = "ac1312/logical/v1";
pub const FULL_SIG_DOMAIN: &str = "ac1312/fn-sig/v1";
pub const FULL_BODY_DOMAIN: &str = "ac1312/fn-body/v1";
pub const FULL_KEY_DOMAIN: &str = "ac1312/query-key/v1";
pub const FULL_TARGET_SEMANTICS: &str = "logical-only/v1";

/// Binary page envelope constants (mismatch rejects, never reinterprets).
pub const FULL_PAGE_MAGIC: &[u8; 6] = b"SQ1312";
pub const FULL_PAGE_CODEC_VERSION: u8 = 1;
pub const MAX_FULL_PAGE_BYTES: usize = 512 * 1024;
const MAX_FULL_COUNT: usize = 65_536;
const MAX_FULL_STR: usize = 16_384;
const MAX_FULL_PALETTE: usize = 16_384;
const MAX_TYPE_BYTES: usize = 65_536;
const MAX_WALK_NODES: usize = 1_000_000;

fn full_hash_parts<'a>(domain: &str, parts: impl IntoIterator<Item = &'a [u8]>) -> String {
    let mut h = Hasher::new();
    h.update(FULL_SQ_PRODUCER.as_bytes());
    h.update(&[0]);
    h.update(domain.as_bytes());
    h.update(&[0]);
    for p in parts {
        h.update(&(p.len() as u64).to_le_bytes());
        h.update(p);
    }
    h.finalize().to_hex().to_string()
}

/// Stable logical id for a full-language function or method owner.
pub fn full_owner_logical(package: &str, module: &str, owner: Option<&str>, name: &str) -> LogicalId {
    let owner_tag = owner.unwrap_or("");
    LogicalId(full_hash_parts(
        FULL_LOGICAL_DOMAIN,
        [
            package.as_bytes(),
            module.as_bytes(),
            owner_tag.as_bytes(),
            name.as_bytes(),
        ],
    ))
}

/// Receiver kind carried on a full-language signature fact.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FullReceiver {
    Free,
    Static,
    View,
    Mut,
}

impl FullReceiver {
    fn from_ast(r: Receiver) -> Self {
        match r {
            Receiver::Free => Self::Free,
            Receiver::Static => Self::Static,
            Receiver::View => Self::View,
            Receiver::Mut => Self::Mut,
        }
    }

    fn tag_byte(self) -> u8 {
        match self {
            Self::Free => 0,
            Self::Static => 1,
            Self::View => 2,
            Self::Mut => 3,
        }
    }
}

/// Portable, content-addressed signature facts for any resolved function/method.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FullFnSigFacts {
    pub name: String,
    pub logical: LogicalId,
    pub sig_version: ContentVersion,
    pub receiver: FullReceiver,
    pub owner: Option<String>,
    pub params: Vec<(TypeId, PortableType)>,
    pub param_modes: Vec<bool>,
    pub result: (TypeId, PortableType),
}

/// One typed expression node in structural walk pre-order.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct FullNodeFact {
    pub id: NodeId,
    pub kind: &'static str,
    pub ty: TypeId,
}

/// One `let`/`var` declaration binding fact keyed by its declaration node.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FullBindingFact {
    pub node: NodeId,
    pub local_index: u32,
    pub name: String,
    pub mutable: bool,
    pub ty: TypeId,
}

/// Complete, self-contained fact page for one resolved full-language body.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FullBodyFacts {
    pub name: String,
    pub logical: LogicalId,
    pub sig_version: ContentVersion,
    pub body_version: ContentVersion,
    pub profile: &'static str,
    pub algo: &'static str,
    pub schema: &'static str,
    pub producer: &'static str,
    pub revision: u64,
    /// Deduplicated portable types referenced by `nodes` and `bindings`, sorted by `TypeId`.
    pub palette: Vec<PortableType>,
    pub nodes: Vec<FullNodeFact>,
    pub bindings: Vec<FullBindingFact>,
    pub diags: Vec<PortableDiag>,
    /// Canonical callee signatures/work keys read by this body.
    pub sig_reads: Vec<String>,
}

impl FullBodyFacts {
    /// Look up the interned [`TypeId`] assigned to `id`.
    pub fn ty_of(&self, id: NodeId) -> Option<TypeId> {
        self.nodes.iter().find(|n| n.id == id).map(|n| n.ty)
    }

    /// Resolve a [`TypeId`] back to its [`PortableType`] from `self.palette`.
    pub fn portable_of(&self, id: TypeId) -> Option<&PortableType> {
        self.palette.iter().find(|p| p.type_id() == id)
    }
}

/// Complete content-addressed query identity for a full-language body page.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FullQueryKey {
    pub logical: LogicalId,
    pub sig_version: ContentVersion,
    pub body_version: ContentVersion,
    pub profile: &'static str,
    pub algo: &'static str,
    pub schema: &'static str,
    pub producer: &'static str,
    pub target: &'static str,
    pub capabilities: Vec<String>,
}

impl FullQueryKey {
    pub fn new(
        logical: LogicalId,
        sig_version: ContentVersion,
        body_version: ContentVersion,
        capabilities: &[String],
    ) -> Self {
        let mut caps = capabilities.to_vec();
        caps.sort();
        caps.dedup();
        Self {
            logical,
            sig_version,
            body_version,
            profile: FULL_SQ_PROFILE,
            algo: FULL_SQ_ALGO,
            schema: FULL_SQ_SCHEMA,
            producer: FULL_SQ_PRODUCER,
            target: FULL_TARGET_SEMANTICS,
            capabilities: caps,
        }
    }

    pub fn canonical(&self) -> String {
        let base = [
            b"full-infer-body".as_slice(),
            self.logical.as_str().as_bytes(),
            self.sig_version.as_str().as_bytes(),
            self.body_version.as_str().as_bytes(),
            self.profile.as_bytes(),
            self.algo.as_bytes(),
            self.schema.as_bytes(),
            self.producer.as_bytes(),
            self.target.as_bytes(),
        ];
        full_hash_parts(
            FULL_KEY_DOMAIN,
            base.into_iter()
                .chain(self.capabilities.iter().map(|c| c.as_bytes())),
        )
    }
}

fn owner_name_of_fn(prog: &ResolvedProgram, f: &ResolvedFn) -> Option<String> {
    if let Some(ri) = f.owner_rec {
        return prog.records.get(ri).map(|r| r.name.clone());
    }
    if let Some(vi) = f.owner_var {
        return prog.variants.get(vi).map(|v| v.name.clone());
    }
    None
}

fn fn_work_key(prog: &ResolvedProgram, fn_index: usize) -> Result<String, String> {
    let f = prog
        .fns
        .get(fn_index)
        .ok_or_else(|| format!("callee fn_index {fn_index} out of range"))?;
    Ok(match owner_name_of_fn(prog, f) {
        Some(owner) => format!("{owner}::{}", f.name),
        None => f.name.clone(),
    })
}

fn push_len_bytes(out: &mut Vec<u8>, bytes: &[u8]) {
    out.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
    out.extend_from_slice(bytes);
}

fn push_str(out: &mut Vec<u8>, s: &str) {
    push_len_bytes(out, s.as_bytes());
}

fn push_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn push_vt(
    out: &mut Vec<u8>,
    vt: VT,
    prog: &ResolvedProgram,
    interner: &mut GlobalTypeInterner,
    used_types: &mut BTreeMap<TypeId, PortableType>,
) -> Result<TypeId, String> {
    let portable = GlobalTypeInterner::portable_of_vt(vt, prog)?;
    let tid = interner.intern(portable.clone());
    let mut tmp = Vec::new();
    portable.encode_binary(&mut tmp, 0)?;
    push_len_bytes(out, &tmp);
    used_types.entry(tid).or_insert(portable);
    Ok(tid)
}

/// Produce span-free, content-addressed signature facts for `prog.fns[fn_index]`.
pub fn produce_full_fn_sig(
    package: &str,
    module: &str,
    prog: &ResolvedProgram,
    fn_index: usize,
    interner: &mut GlobalTypeInterner,
) -> Result<FullFnSigFacts, String> {
    let f = prog
        .fns
        .get(fn_index)
        .ok_or_else(|| format!("fn_index {fn_index} out of range"))?;
    let owner = owner_name_of_fn(prog, f);
    let logical = full_owner_logical(package, module, owner.as_deref(), &f.name);
    let receiver = FullReceiver::from_ast(f.receiver);

    let mut canon = Vec::new();
    push_str(&mut canon, &f.name);
    canon.push(receiver.tag_byte());
    match &owner {
        Some(o) => {
            canon.push(1);
            push_str(&mut canon, o);
        }
        None => canon.push(0),
    }

    let mut dummy = BTreeMap::new();
    let mut params = Vec::with_capacity(f.params.len());
    push_u32(&mut canon, f.params.len() as u32);
    for (idx, &vt) in f.params.iter().enumerate() {
        let p_mode = f.param_modes.get(idx).copied().unwrap_or(false);
        canon.push(u8::from(p_mode));
        if let Some(pname) = f.param_names.get(idx) {
            canon.push(1);
            push_str(&mut canon, pname);
        } else {
            canon.push(0);
        }
        let portable = GlobalTypeInterner::portable_of_vt(vt, prog)?;
        let tid = interner.intern(portable.clone());
        let mut tmp = Vec::new();
        portable.encode_binary(&mut tmp, 0)?;
        push_len_bytes(&mut canon, &tmp);
        dummy.entry(tid).or_insert_with(|| portable.clone());
        params.push((tid, portable));
    }

    let res_portable = GlobalTypeInterner::portable_of_vt(f.result, prog)?;
    let res_tid = interner.intern(res_portable.clone());
    let mut res_tmp = Vec::new();
    res_portable.encode_binary(&mut res_tmp, 0)?;
    push_len_bytes(&mut canon, &res_tmp);

    let sig_version = content_version(FULL_SIG_DOMAIN, &canon);
    Ok(FullFnSigFacts {
        name: match &owner {
            Some(o) => format!("{o}::{}", f.name),
            None => f.name.clone(),
        },
        logical,
        sig_version,
        receiver,
        owner,
        params,
        param_modes: f.param_modes.clone(),
        result: (res_tid, res_portable),
    })
}

enum WalkTask<'a> {
    Tag(&'static str),
    Str(&'a str),
    U32(u32),
    U64(u64),
    Vt(VT),
    Block(&'a RBlock),
    Stmt(&'a RStmt),
    Expr(&'a ResolvedExpr),
    Arg(&'a ResolvedArg),
    Local(LocalRef),
    Path(&'a [(usize, usize)]),
}

fn local_name_of(f: &ResolvedFn, l: LocalRef) -> String {
    f.locals
        .get(l.0)
        .map(|d| d.name.clone())
        .unwrap_or_else(|| format!("_l{}", l.0))
}

fn field_names_of(prog: &ResolvedProgram, ri: usize, fi: usize) -> (String, String) {
    let rec = prog
        .records
        .get(ri)
        .map(|r| r.name.clone())
        .unwrap_or_else(|| format!("rec#{ri}"));
    let fld = prog
        .records
        .get(ri)
        .and_then(|r| r.fields.get(fi))
        .map(|f| f.name.clone())
        .unwrap_or_else(|| format!("fld#{fi}"));
    (rec, fld)
}

const FULL_NODE_KINDS: &[&str] = &[
    "stmt.let",
    "stmt.assign",
    "stmt.return",
    "stmt.if",
    "stmt.while",
    "stmt.loop",
    "stmt.break",
    "stmt.continue",
    "stmt.expr",
    "stmt.end_view",
    "stmt.fail",
    "expr.int",
    "expr.typed_lit",
    "expr.bool",
    "expr.str",
    "expr.char",
    "expr.method",
    "expr.move",
    "expr.type_word",
    "expr.local",
    "expr.callback",
    "expr.unit",
    "expr.call",
    "expr.call_closure",
    "expr.create_closure",
    "expr.intrinsic",
    "expr.global_get",
    "expr.global_set",
    "expr.hash",
    "expr.meta_query",
    "expr.binary",
    "expr.unary",
    "expr.if",
    "expr.ctor_pos",
    "expr.ctor_named",
    "expr.field_get",
    "expr.method_call",
    "expr.borrow_mut",
    "expr.record_clone",
    "expr.owned_clone",
    "expr.tuple_lit",
    "expr.tuple_get",
    "expr.list_new",
    "expr.list_len",
    "expr.list_push",
    "expr.list_insert",
    "expr.list_get",
    "expr.list_set",
    "expr.list_remove",
    "expr.list_clear",
    "expr.list_field_get",
    "expr.elem_view",
    "expr.object_ctor",
    "expr.object_get",
    "expr.object_set",
    "expr.nil",
    "expr.dyn_cast",
    "expr.text_display",
    "expr.fstr",
    "expr.variant_ctor",
    "expr.ctor_unknown",
    "expr.variant_guard",
    "expr.variant_project",
];

fn full_kind_index(k: &str) -> Result<u8, PageReadError> {
    FULL_NODE_KINDS
        .iter()
        .position(|&entry| entry == k)
        .and_then(|i| u8::try_from(i).ok())
        .ok_or_else(|| PageReadError::Decode(format!("unknown full node kind `{k}`")))
}

fn full_kind_of(tag: u8) -> Result<&'static str, PageReadError> {
    FULL_NODE_KINDS
        .get(tag as usize)
        .copied()
        .ok_or_else(|| PageReadError::Decode(format!("unknown full node kind tag {tag}")))
}

fn expr_kind_tag(k: &RExprKind) -> &'static str {
    match k {
        RExprKind::IntLit(_) => "expr.int",
        RExprKind::TypedLit { .. } => "expr.typed_lit",
        RExprKind::BoolLit(_) => "expr.bool",
        RExprKind::StrLit(_) => "expr.str",
        RExprKind::CharLit(_) => "expr.char",
        RExprKind::Method { .. } => "expr.method",
        RExprKind::Move { .. } => "expr.move",
        RExprKind::TypeWord(_) => "expr.type_word",
        RExprKind::ReadLocal(_) => "expr.local",
        RExprKind::CallbackRef { .. } => "expr.callback",
        RExprKind::Unit => "expr.unit",
        RExprKind::CallFn { .. } => "expr.call",
        RExprKind::CallClosure { .. } => "expr.call_closure",
        RExprKind::CreateClosure { .. } => "expr.create_closure",
        RExprKind::CallIntrinsic { .. } => "expr.intrinsic",
        RExprKind::CallGlobalGet { .. } => "expr.global_get",
        RExprKind::CallGlobalSet { .. } => "expr.global_set",
        RExprKind::HashExpr { .. } => "expr.hash",
        RExprKind::MetaQuery { .. } => "expr.meta_query",
        RExprKind::Binary { .. } => "expr.binary",
        RExprKind::Unary { .. } => "expr.unary",
        RExprKind::If { .. } => "expr.if",
        RExprKind::CtorPos { .. } => "expr.ctor_pos",
        RExprKind::CtorNamed { .. } => "expr.ctor_named",
        RExprKind::FieldGet { .. } => "expr.field_get",
        RExprKind::MethodCall { .. } => "expr.method_call",
        RExprKind::BorrowMut { .. } => "expr.borrow_mut",
        RExprKind::RecordClone { .. } => "expr.record_clone",
        RExprKind::OwnedClone { .. } => "expr.owned_clone",
        RExprKind::TupleLit { .. } => "expr.tuple_lit",
        RExprKind::TupleGet { .. } => "expr.tuple_get",
        RExprKind::ListNew { .. } | RExprKind::ArrayNew { .. } => "expr.list_new",
        RExprKind::ListLen { .. } => "expr.list_len",
        RExprKind::ListPush { .. } => "expr.list_push",
        RExprKind::ListInsert { .. } => "expr.list_insert",
        RExprKind::ListGet { .. } => "expr.list_get",
        RExprKind::ListSet { .. } => "expr.list_set",
        RExprKind::ListRemove { .. } => "expr.list_remove",
        RExprKind::ListClear { .. } => "expr.list_clear",
        RExprKind::ListSameRef { .. } => "expr.list_same_ref",
        RExprKind::ListFieldGet { .. } => "expr.list_field_get",
        RExprKind::ElemView { .. } => "expr.elem_view",
        RExprKind::ObjectCtor { .. } => "expr.object_ctor",
        RExprKind::ObjectGet { .. } => "expr.object_get",
        RExprKind::ObjectSet { .. } => "expr.object_set",
        RExprKind::NilLit => "expr.nil",
        RExprKind::DynCast { .. } => "expr.dyn_cast",
        RExprKind::TextDisplay { .. } => "expr.text_display",
        RExprKind::FStr { .. } => "expr.fstr",
        RExprKind::VariantCtor { .. } => "expr.variant_ctor",
        RExprKind::CtorUnknown { .. } => "expr.ctor_unknown",
        RExprKind::VariantGuardTest { .. } => "expr.variant_guard",
        RExprKind::VariantProject { .. } => "expr.variant_project",
    }
}

/// Produce a self-contained [`FullBodyFacts`] page for `prog.fns[fn_index]`.
///
/// The traversal uses an explicit work stack so arbitrarily deep chains do not
/// overflow the call stack, emits a span-free `body_version` stable across
/// whitespace/comment edits, and interns every type via `interner`.
pub fn produce_full_body_facts(
    package: &str,
    module: &str,
    prog: &ResolvedProgram,
    fn_index: usize,
    revision: u64,
    interner: &mut GlobalTypeInterner,
) -> Result<FullBodyFacts, String> {
    let f = prog
        .fns
        .get(fn_index)
        .ok_or_else(|| format!("fn_index {fn_index} out of range"))?;
    let sig = produce_full_fn_sig(package, module, prog, fn_index, interner)?;

    let mut nodes: Vec<FullNodeFact> = Vec::new();
    let mut bindings: Vec<FullBindingFact> = Vec::new();
    let mut used_types: BTreeMap<TypeId, PortableType> = BTreeMap::new();
    let mut sig_reads: Vec<String> = Vec::new();
    let mut canon: Vec<u8> = Vec::new();
    let mut next_node_id: u32 = 0;

    let mut alloc_node = || -> Result<NodeId, String> {
        let id = next_node_id;
        if id as usize >= MAX_WALK_NODES {
            return Err(format!("body exceeds MAX_WALK_NODES ({MAX_WALK_NODES})"));
        }
        next_node_id += 1;
        Ok(NodeId(id))
    };

    // Include param declarations in canonical bytes so param type/mode shifts always bump cleanly.
    push_str(&mut canon, "params");
    for (idx, p) in f.params.iter().enumerate() {
        let tid = push_vt(&mut canon, *p, prog, interner, &mut used_types)?;
        let _ = tid;
        let pname = f.param_names.get(idx).map(|s| s.as_str()).unwrap_or("");
        push_str(&mut canon, pname);
    }

    let mut stack: Vec<WalkTask<'_>> = vec![WalkTask::Block(&f.body)];
    while let Some(task) = stack.pop() {
        match task {
            WalkTask::Tag(t) => push_str(&mut canon, t),
            WalkTask::Str(s) => push_str(&mut canon, s),
            WalkTask::U32(v) => push_u32(&mut canon, v),
            WalkTask::U64(v) => canon.extend_from_slice(&v.to_le_bytes()),
            WalkTask::Vt(vt) => {
                let _ = push_vt(&mut canon, vt, prog, interner, &mut used_types)?;
            }
            WalkTask::Local(l) => {
                push_u32(&mut canon, l.0 as u32);
                let name = local_name_of(f, l);
                push_str(&mut canon, &name);
            }
            WalkTask::Path(path) => {
                push_u32(&mut canon, path.len() as u32);
                for &(ri, fi) in path {
                    let (rname, fname) = field_names_of(prog, ri, fi);
                    push_str(&mut canon, &rname);
                    push_str(&mut canon, &fname);
                }
            }
            WalkTask::Arg(a) => {
                canon.push(u8::from(a.moved));
                if let Some(n) = &a.name {
                    canon.push(1);
                    push_str(&mut canon, &n.name);
                } else {
                    canon.push(0);
                }
                stack.push(WalkTask::Expr(&a.value));
            }
            WalkTask::Block(b) => {
                push_str(&mut canon, "block");
                push_u32(&mut canon, b.stmts.len() as u32);
                for s in b.stmts.iter().rev() {
                    stack.push(WalkTask::Stmt(s));
                }
            }
            WalkTask::Stmt(s) => {
                let nid = alloc_node()?;
                match s {
                    RStmt::Let { local, value, .. } => {
                        push_str(&mut canon, "stmt.let");
                        let decl = f.locals.get(local.0);
                        let name = local_name_of(f, *local);
                        let mutable = decl.map(|d| d.mutable).unwrap_or(false);
                        let local_vt = decl.map(|d| d.vt).unwrap_or(value.vt);
                        let tid = push_vt(&mut canon, local_vt, prog, interner, &mut used_types)?;
                        canon.push(u8::from(mutable));
                        push_str(&mut canon, &name);
                        bindings.push(FullBindingFact {
                            node: nid,
                            local_index: local.0 as u32,
                            name,
                            mutable,
                            ty: tid,
                        });
                        stack.push(WalkTask::Expr(value));
                    }
                    RStmt::Assign {
                        local, path, value, ..
                    } => {
                        push_str(&mut canon, "stmt.assign");
                        stack.push(WalkTask::Expr(value));
                        stack.push(WalkTask::Path(path));
                        stack.push(WalkTask::Local(*local));
                    }
                    RStmt::Return { value, .. } => {
                        push_str(&mut canon, "stmt.return");
                        stack.push(WalkTask::Expr(value));
                    }
                    RStmt::If {
                        cond, then, els, ..
                    } => {
                        push_str(&mut canon, "stmt.if");
                        canon.push(u8::from(els.is_some()));
                        if let Some(e) = els {
                            stack.push(WalkTask::Block(e));
                        }
                        stack.push(WalkTask::Block(then));
                        stack.push(WalkTask::Expr(cond));
                    }
                    RStmt::While {
                        cond, body, target, ..
                    } => {
                        push_str(&mut canon, "stmt.while");
                        push_u32(&mut canon, target.0 as u32);
                        stack.push(WalkTask::Block(body));
                        stack.push(WalkTask::Expr(cond));
                    }
                    RStmt::Loop {
                        body,
                        target,
                        unwind,
                        ..
                    } => {
                        push_str(&mut canon, "stmt.loop");
                        push_u32(&mut canon, target.0 as u32);
                        if let Some((a, b)) = unwind {
                            canon.push(1);
                            stack.push(WalkTask::Local(*b));
                            stack.push(WalkTask::Local(*a));
                        } else {
                            canon.push(0);
                        }
                        stack.push(WalkTask::Block(body));
                    }
                    RStmt::Break { target, .. } => {
                        push_str(&mut canon, "stmt.break");
                        match target {
                            Some(t) => {
                                canon.push(1);
                                push_u32(&mut canon, t.0 as u32);
                            }
                            None => canon.push(0),
                        }
                    }
                    RStmt::Continue { target, .. } => {
                        push_str(&mut canon, "stmt.continue");
                        match target {
                            Some(t) => {
                                canon.push(1);
                                push_u32(&mut canon, t.0 as u32);
                            }
                            None => canon.push(0),
                        }
                    }
                    RStmt::ExprStmt { value, .. } => {
                        push_str(&mut canon, "stmt.expr");
                        stack.push(WalkTask::Expr(value));
                    }
                    RStmt::EndView { local, .. } => {
                        push_str(&mut canon, "stmt.end_view");
                        stack.push(WalkTask::Local(*local));
                    }
                    RStmt::Fail { value, .. } => {
                        push_str(&mut canon, "stmt.fail");
                        stack.push(WalkTask::Expr(value));
                    }
                }
            }
            WalkTask::Expr(e) => {
                let nid = alloc_node()?;
                let kind = expr_kind_tag(&e.kind);
                push_str(&mut canon, kind);
                let tid = push_vt(&mut canon, e.vt, prog, interner, &mut used_types)?;
                nodes.push(FullNodeFact {
                    id: nid,
                    kind,
                    ty: tid,
                });
                match &e.kind {
                    RExprKind::IntLit(v) => canon.extend_from_slice(&v.to_le_bytes()),
                    RExprKind::TypedLit { vt, bits } => {
                        stack.push(WalkTask::U64(*bits));
                        stack.push(WalkTask::Vt(*vt));
                    }
                    RExprKind::BoolLit(b) => canon.push(u8::from(*b)),
                    RExprKind::StrLit(s) => push_str(&mut canon, s),
                    RExprKind::CharLit(c) => push_u32(&mut canon, *c),
                    RExprKind::Method {
                        recv,
                        method,
                        to,
                        args,
                    } => {
                        let mtag = format!("{method:?}");
                        push_str(&mut canon, &mtag);
                        if let Some(t) = to {
                            canon.push(1);
                            stack.push(WalkTask::Vt(*t));
                        } else {
                            canon.push(0);
                        }
                        push_u32(&mut canon, args.len() as u32);
                        for a in args.iter().rev() {
                            stack.push(WalkTask::Arg(a));
                        }
                        stack.push(WalkTask::Expr(recv));
                    }
                    RExprKind::Move { inner }
                    | RExprKind::HashExpr { inner }
                    | RExprKind::RecordClone { base: inner }
                    | RExprKind::OwnedClone { operand: inner }
                    | RExprKind::ListLen { list: inner }
                    | RExprKind::ListClear { list: inner }
                    | RExprKind::TextDisplay { operand: inner } => {
                        stack.push(WalkTask::Expr(inner));
                    }
                    RExprKind::TypeWord(tw) => {
                        let tag = format!("{tw:?}");
                        push_str(&mut canon, &tag);
                    }
                    RExprKind::ReadLocal(l) | RExprKind::BorrowMut { local: l } => {
                        stack.push(WalkTask::Local(*l));
                    }
                    RExprKind::CallbackRef { fn_index: ci } => {
                        let key = fn_work_key(prog, *ci)?;
                        sig_reads.push(key.clone());
                        push_str(&mut canon, &key);
                    }
                    RExprKind::Unit | RExprKind::NilLit => {}
                    RExprKind::CallFn { fn_index: ci, args } => {
                        let key = fn_work_key(prog, *ci)?;
                        sig_reads.push(key.clone());
                        push_str(&mut canon, &key);
                        push_u32(&mut canon, args.len() as u32);
                        for a in args.iter().rev() {
                            stack.push(WalkTask::Arg(a));
                        }
                    }
                    RExprKind::CallClosure { callee, args } => {
                        push_u32(&mut canon, args.len() as u32);
                        for a in args.iter().rev() {
                            stack.push(WalkTask::Arg(a));
                        }
                        stack.push(WalkTask::Expr(callee));
                    }
                    RExprKind::CreateClosure { callee, captures } => {
                        push_str(&mut canon, callee);
                        push_u32(&mut canon, captures.len() as u32);
                        for (loc, mode) in captures.iter().rev() {
                            let mstr = format!("{mode:?}");
                            stack.push(WalkTask::Local(*loc));
                            push_str(&mut canon, &mstr);
                        }
                    }
                    RExprKind::CallIntrinsic { symbol, args } => {
                        push_str(&mut canon, symbol);
                        push_u32(&mut canon, args.len() as u32);
                        for a in args.iter().rev() {
                            stack.push(WalkTask::Expr(a));
                        }
                    }
                    RExprKind::CallGlobalGet { global, take } => {
                        push_str(&mut canon, global);
                        canon.push(u8::from(*take));
                    }
                    RExprKind::CallGlobalSet {
                        global,
                        value,
                        declared,
                    } => {
                        push_str(&mut canon, global);
                        stack.push(WalkTask::Expr(value));
                        stack.push(WalkTask::Vt(*declared));
                    }
                    RExprKind::MetaQuery {
                        op,
                        type_name,
                        field,
                    } => {
                        push_str(&mut canon, op);
                        push_str(&mut canon, type_name);
                        if let Some(fld) = field {
                            canon.push(1);
                            push_str(&mut canon, fld);
                        } else {
                            canon.push(0);
                        }
                    }
                    RExprKind::Binary { op, lhs, rhs } => {
                        let otag = format!("{op:?}");
                        push_str(&mut canon, &otag);
                        stack.push(WalkTask::Expr(rhs));
                        stack.push(WalkTask::Expr(lhs));
                    }
                    RExprKind::Unary { op, operand } => {
                        let otag = format!("{op:?}");
                        push_str(&mut canon, &otag);
                        stack.push(WalkTask::Expr(operand));
                    }
                    RExprKind::If {
                        cond,
                        then,
                        else_chain,
                        els,
                    } => {
                        push_u32(&mut canon, else_chain.len() as u32);
                        canon.push(u8::from(els.is_some()));
                        if let Some(e) = els {
                            stack.push(WalkTask::Expr(e));
                        }
                        for (c, v) in else_chain.iter().rev() {
                            stack.push(WalkTask::Expr(v));
                            stack.push(WalkTask::Expr(c));
                        }
                        stack.push(WalkTask::Expr(then));
                        stack.push(WalkTask::Expr(cond));
                    }
                    RExprKind::CtorPos { rec, args } => {
                        let rname = prog
                            .records
                            .get(*rec)
                            .map(|r| r.name.as_str())
                            .unwrap_or("?");
                        push_str(&mut canon, rname);
                        push_u32(&mut canon, args.len() as u32);
                        for a in args.iter().rev() {
                            stack.push(WalkTask::Arg(a));
                        }
                    }
                    RExprKind::CtorNamed { rec, fields } => {
                        let rname = prog
                            .records
                            .get(*rec)
                            .map(|r| r.name.as_str())
                            .unwrap_or("?");
                        push_str(&mut canon, rname);
                        push_u32(&mut canon, fields.len() as u32);
                        for (fname, val) in fields.iter().rev() {
                            stack.push(WalkTask::Expr(val));
                            stack.push(WalkTask::Str(fname));
                        }
                    }
                    RExprKind::FieldGet { base, path } => {
                        stack.push(WalkTask::Path(path));
                        stack.push(WalkTask::Expr(base));
                    }
                    RExprKind::MethodCall {
                        fn_index: ci,
                        recv,
                        args,
                    } => {
                        let key = fn_work_key(prog, *ci)?;
                        sig_reads.push(key.clone());
                        push_str(&mut canon, &key);
                        canon.push(u8::from(recv.is_some()));
                        push_u32(&mut canon, args.len() as u32);
                        for a in args.iter().rev() {
                            stack.push(WalkTask::Arg(a));
                        }
                        if let Some(r) = recv {
                            stack.push(WalkTask::Expr(r));
                        }
                    }
                    RExprKind::TupleLit { elems } => {
                        push_u32(&mut canon, elems.len() as u32);
                        for el in elems.iter().rev() {
                            stack.push(WalkTask::Expr(el));
                        }
                    }
                    RExprKind::TupleGet { base, index } => {
                        push_u32(&mut canon, *index as u32);
                        stack.push(WalkTask::Expr(base));
                    }
                    RExprKind::ListNew { list } | RExprKind::ArrayNew { array: list, .. } => {
                        stack.push(WalkTask::Vt(VT::List(*list)));
                    }
                    RExprKind::ListPush { list, value } => {
                        stack.push(WalkTask::Expr(value));
                        stack.push(WalkTask::Expr(list));
                    }
                    RExprKind::ListInsert { list, index, value }
                    | RExprKind::ListSet { list, index, value } => {
                        stack.push(WalkTask::Expr(value));
                        stack.push(WalkTask::Expr(index));
                        stack.push(WalkTask::Expr(list));
                    }
                    RExprKind::ListGet { list, index }
                    | RExprKind::ListRemove { list, index }
                    | RExprKind::ListSameRef {
                        lhs: list,
                        rhs: index,
                    } => {
                        stack.push(WalkTask::Expr(index));
                        stack.push(WalkTask::Expr(list));
                    }
                    RExprKind::ListFieldGet { list, index, path }
                    | RExprKind::ElemView { list, index, path } => {
                        stack.push(WalkTask::Path(path));
                        stack.push(WalkTask::Expr(index));
                        stack.push(WalkTask::Expr(list));
                    }
                    RExprKind::ObjectCtor { keys, args } => {
                        push_u32(&mut canon, keys.len() as u32);
                        for k in keys {
                            match k {
                                ObjectKey::Text(s) => {
                                    canon.push(1);
                                    push_str(&mut canon, s);
                                }
                                ObjectKey::Int(i) => {
                                    canon.push(2);
                                    canon.extend_from_slice(&i.to_le_bytes());
                                }
                                ObjectKey::Bool(b) => {
                                    canon.push(3);
                                    canon.push(u8::from(*b));
                                }
                            }
                        }
                        push_u32(&mut canon, args.len() as u32);
                        for a in args.iter().rev() {
                            stack.push(WalkTask::Expr(a));
                        }
                    }
                    RExprKind::ObjectGet { base, key } => {
                        stack.push(WalkTask::Expr(key));
                        stack.push(WalkTask::Expr(base));
                    }
                    RExprKind::ObjectSet { base, key, value } => {
                        stack.push(WalkTask::Expr(value));
                        stack.push(WalkTask::Expr(key));
                        stack.push(WalkTask::Expr(base));
                    }
                    RExprKind::DynCast { operand, test_nil } => {
                        canon.push(u8::from(*test_nil));
                        stack.push(WalkTask::Expr(operand));
                    }
                    RExprKind::FStr { parts } => {
                        push_u32(&mut canon, parts.len() as u32);
                        for part in parts.iter().rev() {
                            match part {
                                FStrPart::Text(x) => {
                                    stack.push(WalkTask::Expr(x));
                                    stack.push(WalkTask::Tag("text"));
                                }
                                FStrPart::Expr(x) => {
                                    stack.push(WalkTask::Expr(x));
                                    stack.push(WalkTask::Tag("expr"));
                                }
                            }
                        }
                    }
                    RExprKind::VariantCtor {
                        variant,
                        disc,
                        payload,
                    } => {
                        let vname = prog
                            .variants
                            .get(*variant)
                            .map(|v| v.name.as_str())
                            .unwrap_or("?");
                        push_str(&mut canon, vname);
                        push_u32(&mut canon, *disc);
                        canon.push(u8::from(payload.is_some()));
                        if let Some(p) = payload {
                            stack.push(WalkTask::Expr(p));
                        }
                    }
                    RExprKind::CtorUnknown { name, payload } => {
                        push_str(&mut canon, name);
                        canon.push(u8::from(payload.is_some()));
                        if let Some(p) = payload {
                            stack.push(WalkTask::Expr(p));
                        }
                    }
                    RExprKind::VariantGuardTest {
                        local,
                        variant,
                        disc,
                    }
                    | RExprKind::VariantProject {
                        local,
                        variant,
                        disc,
                    } => {
                        let vname = prog
                            .variants
                            .get(*variant)
                            .map(|v| v.name.as_str())
                            .unwrap_or("?");
                        push_str(&mut canon, vname);
                        push_u32(&mut canon, *disc);
                        stack.push(WalkTask::Local(*local));
                    }
                }
            }
        }
    }

    sig_reads.sort();
    sig_reads.dedup();
    let palette: Vec<PortableType> = used_types.into_values().collect();
    let body_version = content_version(FULL_BODY_DOMAIN, &canon);

    Ok(FullBodyFacts {
        name: sig.name,
        logical: sig.logical,
        sig_version: sig.sig_version,
        body_version,
        profile: FULL_SQ_PROFILE,
        algo: FULL_SQ_ALGO,
        schema: FULL_SQ_SCHEMA,
        producer: FULL_SQ_PRODUCER,
        revision,
        palette,
        nodes,
        bindings,
        diags: Vec::new(),
        sig_reads,
    })
}

// -- Bounded binary codec & ManagedFullSink (layer "S1312") ---------------

struct Writer {
    out: Vec<u8>,
}

impl Writer {
    fn bytes(&mut self, b: &[u8]) -> Result<(), PageReadError> {
        if self.out.len() + b.len() > MAX_FULL_PAGE_BYTES {
            return Err(PageReadError::Decode(
                "full page exceeds the byte cap".into(),
            ));
        }
        self.out.extend_from_slice(b);
        Ok(())
    }

    fn u8(&mut self, v: u8) -> Result<(), PageReadError> {
        self.bytes(&[v])
    }

    fn u32(&mut self, v: u32) -> Result<(), PageReadError> {
        self.bytes(&v.to_le_bytes())
    }

    fn u64(&mut self, v: u64) -> Result<(), PageReadError> {
        self.bytes(&v.to_le_bytes())
    }

    fn s(&mut self, s: &str) -> Result<(), PageReadError> {
        if s.len() > MAX_FULL_STR {
            return Err(PageReadError::Decode(
                "full page string exceeds cap".into(),
            ));
        }
        self.u32(s.len() as u32)?;
        self.bytes(s.as_bytes())
    }

    fn type_bytes(&mut self, ty: &PortableType) -> Result<(), PageReadError> {
        let mut buf = Vec::new();
        ty.encode_binary(&mut buf, 0)
            .map_err(PageReadError::Decode)?;
        if buf.len() > MAX_TYPE_BYTES {
            return Err(PageReadError::Decode(
                "encoded portable type exceeds cap".into(),
            ));
        }
        self.u32(buf.len() as u32)?;
        self.bytes(&buf)
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, at: 0 }
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], PageReadError> {
        let end = self
            .at
            .checked_add(n)
            .ok_or_else(|| PageReadError::Decode("offset overflow".into()))?;
        let slice = self
            .bytes
            .get(self.at..end)
            .ok_or_else(|| PageReadError::Decode("truncated full page".into()))?;
        self.at = end;
        Ok(slice)
    }

    fn u8(&mut self) -> Result<u8, PageReadError> {
        Ok(self.take(1)?[0])
    }

    fn u32(&mut self) -> Result<u32, PageReadError> {
        let s = self.take(4)?;
        Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }

    fn u64(&mut self) -> Result<u64, PageReadError> {
        let s = self.take(8)?;
        Ok(u64::from_le_bytes([
            s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7],
        ]))
    }

    fn count(&mut self, max: usize, label: &str) -> Result<usize, PageReadError> {
        let n = self.u32()? as usize;
        if n > max {
            return Err(PageReadError::Decode(format!(
                "{label} count {n} exceeds cap {max}"
            )));
        }
        Ok(n)
    }

    fn s(&mut self) -> Result<String, PageReadError> {
        let n = self.count(MAX_FULL_STR, "string")?;
        let raw = self.take(n)?;
        std::str::from_utf8(raw)
            .map(|s| s.to_owned())
            .map_err(|_| PageReadError::Decode("invalid utf-8 in full page".into()))
    }

    fn portable_type(&mut self) -> Result<PortableType, PageReadError> {
        let n = self.count(MAX_TYPE_BYTES, "portable_type")?;
        let raw = self.take(n)?;
        let mut cursor = 0;
        let ty = PortableType::decode_binary(raw, &mut cursor, 0).map_err(PageReadError::Decode)?;
        if cursor != raw.len() {
            return Err(PageReadError::Decode(
                "trailing bytes inside portable type frame".into(),
            ));
        }
        Ok(ty)
    }
}

/// Encode a full-language fact page into bounded canonical binary form.
pub fn encode_full_page(
    key: &FullQueryKey,
    facts: &FullBodyFacts,
) -> Result<Vec<u8>, PageReadError> {
    if facts.producer != FULL_SQ_PRODUCER
        || facts.schema != FULL_SQ_SCHEMA
        || facts.profile != FULL_SQ_PROFILE
        || facts.algo != FULL_SQ_ALGO
    {
        return Err(PageReadError::Envelope {
            found: facts.producer.to_string(),
        });
    }
    for n in [
        facts.nodes.len(),
        facts.bindings.len(),
        facts.diags.len(),
        facts.sig_reads.len(),
    ] {
        if n > MAX_FULL_COUNT {
            return Err(PageReadError::Decode(
                "full page entry count exceeds cap".into(),
            ));
        }
    }
    if facts.palette.len() > MAX_FULL_PALETTE {
        return Err(PageReadError::Decode("palette count exceeds cap".into()));
    }

    let mut w = Writer { out: Vec::new() };
    w.bytes(FULL_PAGE_MAGIC)?;
    w.u8(FULL_PAGE_CODEC_VERSION)?;
    w.s(&key.canonical())?;
    w.s(FULL_SQ_PRODUCER)?;
    w.s(FULL_SQ_SCHEMA)?;
    w.s(FULL_SQ_PROFILE)?;
    w.s(FULL_SQ_ALGO)?;
    w.s(&facts.name)?;
    w.s(facts.logical.as_str())?;
    w.s(facts.sig_version.as_str())?;
    w.s(facts.body_version.as_str())?;
    w.u64(facts.revision)?;

    w.u32(facts.palette.len() as u32)?;
    for p in &facts.palette {
        w.u64(p.type_id().0)?;
        w.type_bytes(p)?;
    }

    w.u32(facts.nodes.len() as u32)?;
    for n in &facts.nodes {
        w.u32(n.id.0)?;
        w.u8(full_kind_index(n.kind)?)?;
        w.u64(n.ty.0)?;
    }

    w.u32(facts.bindings.len() as u32)?;
    for b in &facts.bindings {
        w.u32(b.node.0)?;
        w.u32(b.local_index)?;
        w.s(&b.name)?;
        w.u8(u8::from(b.mutable))?;
        w.u64(b.ty.0)?;
    }

    w.u32(facts.diags.len() as u32)?;
    for d in &facts.diags {
        w.s(&d.code)?;
        match d.node {
            Some(id) => {
                w.u8(1)?;
                w.u32(id.0)?;
            }
            None => w.u8(0)?,
        }
        w.s(&d.message)?;
    }

    w.u32(facts.sig_reads.len() as u32)?;
    for s in &facts.sig_reads {
        w.s(s)?;
    }

    Ok(w.out)
}

/// Decode and admit a full-language fact page, checking envelope, bounds,
/// palette `TypeId`s, and node/binding palette membership.
pub fn decode_full_page(bytes: &[u8]) -> Result<(String, FullBodyFacts), PageReadError> {
    if bytes.len() > MAX_FULL_PAGE_BYTES {
        return Err(PageReadError::Decode("full page exceeds byte cap".into()));
    }
    let mut r = Reader::new(bytes);
    if r.take(FULL_PAGE_MAGIC.len())? != FULL_PAGE_MAGIC {
        return Err(PageReadError::Decode("bad full page magic".into()));
    }
    let version = r.u8()?;
    if version != FULL_PAGE_CODEC_VERSION {
        return Err(PageReadError::Decode(format!(
            "full codec version {version} is not {FULL_PAGE_CODEC_VERSION}"
        )));
    }
    let key_canonical = r.s()?;
    let producer = r.s()?;
    if producer != FULL_SQ_PRODUCER {
        return Err(PageReadError::Envelope { found: producer });
    }
    let schema = r.s()?;
    if schema != FULL_SQ_SCHEMA {
        return Err(PageReadError::Envelope { found: schema });
    }
    let profile = r.s()?;
    if profile != FULL_SQ_PROFILE {
        return Err(PageReadError::Envelope { found: profile });
    }
    let algo = r.s()?;
    if algo != FULL_SQ_ALGO {
        return Err(PageReadError::Envelope { found: algo });
    }

    let name = r.s()?;
    let logical = LogicalId(r.s()?);
    let sig_version = ContentVersion(r.s()?);
    let body_version = ContentVersion(r.s()?);
    let revision = r.u64()?;

    let p_len = r.count(MAX_FULL_PALETTE, "palette")?;
    let mut palette = Vec::with_capacity(p_len);
    let mut interner = GlobalTypeInterner::new();
    for _ in 0..p_len {
        let claimed = TypeId(r.u64()?);
        let ptype = r.portable_type()?;
        let derived = interner.intern(ptype.clone());
        if claimed != derived {
            return Err(PageReadError::Decode(format!(
                "tampered palette TypeId: claimed {:016x}, derived {:016x}",
                claimed.0, derived.0
            )));
        }
        palette.push(ptype);
    }

    let n_len = r.count(MAX_FULL_COUNT, "node")?;
    let mut nodes = Vec::with_capacity(n_len);
    for _ in 0..n_len {
        let id = NodeId(r.u32()?);
        let kind = full_kind_of(r.u8()?)?;
        let ty = TypeId(r.u64()?);
        if interner.get(ty).is_none() {
            return Err(PageReadError::Decode(format!(
                "node {:?} references TypeId {:016x} absent from palette",
                id, ty.0
            )));
        }
        nodes.push(FullNodeFact { id, kind, ty });
    }

    let b_len = r.count(MAX_FULL_COUNT, "binding")?;
    let mut bindings = Vec::with_capacity(b_len);
    for _ in 0..b_len {
        let node = NodeId(r.u32()?);
        let local_index = r.u32()?;
        let bname = r.s()?;
        let mutable = match r.u8()? {
            0 => false,
            1 => true,
            tag => return Err(PageReadError::Decode(format!("bad mut tag {tag}"))),
        };
        let ty = TypeId(r.u64()?);
        if interner.get(ty).is_none() {
            return Err(PageReadError::Decode(format!(
                "binding `{bname}` references TypeId {:016x} absent from palette",
                ty.0
            )));
        }
        bindings.push(FullBindingFact {
            node,
            local_index,
            name: bname,
            mutable,
            ty,
        });
    }

    let d_len = r.count(MAX_FULL_COUNT, "diag")?;
    let mut diags = Vec::with_capacity(d_len);
    for _ in 0..d_len {
        let code = r.s()?;
        let node = match r.u8()? {
            0 => None,
            1 => Some(NodeId(r.u32()?)),
            tag => return Err(PageReadError::Decode(format!("bad diag tag {tag}"))),
        };
        let message = r.s()?;
        diags.push(PortableDiag {
            code,
            node,
            message,
        });
    }

    let sr_len = r.count(MAX_FULL_COUNT, "sig_reads")?;
    let mut sig_reads = Vec::with_capacity(sr_len);
    for _ in 0..sr_len {
        sig_reads.push(r.s()?);
    }

    if r.at != bytes.len() {
        return Err(PageReadError::Decode(
            "trailing bytes in full fact page".into(),
        ));
    }

    Ok((
        key_canonical,
        FullBodyFacts {
            name,
            logical,
            sig_version,
            body_version,
            profile: FULL_SQ_PROFILE,
            algo: FULL_SQ_ALGO,
            schema: FULL_SQ_SCHEMA,
            producer: FULL_SQ_PRODUCER,
            revision,
            palette,
            nodes,
            bindings,
            diags,
            sig_reads,
        },
    ))
}

/// Build the `ace-artifacts` store key under [`FULL_SQ_LAYER`] (`"S1312"`).
pub fn store_full_key(key: &FullQueryKey) -> StoreQueryKey {
    StoreQueryKey {
        layer: FULL_SQ_LAYER,
        components: vec![("sq-full-key".to_string(), key.canonical())],
    }
}

/// [`ManagedStore`] adapter for full-language fact pages on layer `"S1312"`.
pub struct ManagedFullSink {
    store: ManagedStore,
    project: Option<String>,
}

impl ManagedFullSink {
    pub fn open(
        root: &Path,
        project: Option<&str>,
    ) -> Result<Self, ace_artifacts::store::StoreError> {
        Ok(Self {
            store: ManagedStore::open(root)?,
            project: project.map(|s| s.to_string()),
        })
    }

    pub fn from_store(store: ManagedStore, project: Option<&str>) -> Self {
        Self {
            store,
            project: project.map(|s| s.to_string()),
        }
    }

    pub fn store(&self) -> &ManagedStore {
        &self.store
    }

    pub fn put(&mut self, key: &FullQueryKey, facts: &FullBodyFacts) -> Result<String, String> {
        let sk = store_full_key(key);
        if let Ok(Some(existing)) = self.store.get_artifact(FULL_SQ_LAYER, &sk) {
            if let Ok((_, page)) = decode_full_page(&existing.payload) {
                if full_facts_eq_mod_revision(&page, facts) {
                    if let Some(project) = &self.project {
                        self.store
                            .register_root(project, &existing.artifact_id, FULL_SQ_ROOT_KIND)
                            .map_err(|e| e.to_string())?;
                    }
                    return Ok(existing.artifact_id);
                }
            }
        }
        let payload = encode_full_page(key, facts).map_err(|e| e.to_string())?;
        let req = PutRequest {
            layer: FULL_SQ_LAYER,
            key: sk,
            kind: SQ_CARRIER,
            payload,
            edges: Vec::new(),
            project: self.project.clone(),
        };
        let art = self.store.put_artifact(req).map_err(|e| e.to_string())?;
        if let Some(project) = &self.project {
            self.store
                .register_root(project, &art, FULL_SQ_ROOT_KIND)
                .map_err(|e| e.to_string())?;
        }
        Ok(art)
    }

    pub fn get_by_key(&self, key: &FullQueryKey) -> Result<Option<FullBodyFacts>, PageReadError> {
        let sk = store_full_key(key);
        let loaded = self
            .store
            .get_artifact(FULL_SQ_LAYER, &sk)
            .map_err(|e| PageReadError::Store(e.to_string()))?;
        match loaded {
            None => Ok(None),
            Some(a) => {
                let (page_key, facts) = decode_full_page(&a.payload)?;
                if page_key != key.canonical() {
                    return Err(PageReadError::KeyMismatch {
                        expected: key.canonical(),
                        found: page_key,
                    });
                }
                Ok(Some(facts))
            }
        }
    }

    pub fn get_checked(
        &self,
        artifact: &str,
        expected: &FullQueryKey,
    ) -> Result<FullBodyFacts, PageReadError> {
        let loaded = self
            .store
            .get_artifact_by_id(artifact)
            .map_err(|e| PageReadError::Store(e.to_string()))?
            .ok_or(PageReadError::Missing)?;
        let (page_key, facts) = decode_full_page(&loaded.payload)?;
        if page_key != expected.canonical() {
            return Err(PageReadError::KeyMismatch {
                expected: expected.canonical(),
                found: page_key,
            });
        }
        Ok(facts)
    }
}

fn full_facts_eq_mod_revision(a: &FullBodyFacts, b: &FullBodyFacts) -> bool {
    a.name == b.name
        && a.logical == b.logical
        && a.sig_version == b.sig_version
        && a.body_version == b.body_version
        && a.profile == b.profile
        && a.algo == b.algo
        && a.schema == b.schema
        && a.producer == b.producer
        && a.palette == b.palette
        && a.nodes == b.nodes
        && a.bindings == b.bindings
        && a.diags == b.diags
        && a.sig_reads == b.sig_reads
}

#[cfg(test)]
mod tests {
    use super::*;
    use ace_core::source::{parse_program_with, resolve_with, SourceProfile};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static DIR_SEQ: AtomicU64 = AtomicU64::new(0);

    fn temp_store_dir(tag: &str) -> PathBuf {
        let n = DIR_SEQ.fetch_add(1, Ordering::Relaxed);
        let p = std::env::temp_dir().join(format!(
            "ace_s1312_{tag}_{}_{}",
            std::process::id(),
            n
        ));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).expect("create temp store dir");
        p
    }

    fn resolve_auto(src: &str) -> ResolvedProgram {
        let caps = vec!["ac.source.language.av/v1".to_string()];
        let prog = parse_program_with(src, SourceProfile::Auto).expect("parse full auto");
        resolve_with(&prog, &caps, SourceProfile::Auto).expect("resolve full auto")
    }

    const RICH_AUTO: &str = r#"
enum Maybe {
    None
    Some(int)
}

type Pair {
    a int
    b str
}

ext Pair {
    fn sum(n int) int {
        return .a + n
    }
}

fn helper(x int) int {
    return x * 2
}

fn main() int {
    let xs = List<int>.new()
    xs.push(10)
    let p = Pair(3, "hi")
    let (base, flag) = (p.sum(helper(4)), true)
    var f = (k int) => { return k + base }
    let m = Maybe.Some(f(1))
    if !flag {
        return 0
    }
    is m {
        Maybe.Some(v) -> return v + xs.get(0)
        Maybe.None -> return 0
    }
}
"#;

    #[test]
    fn full_facts_covers_rich_auto_types_and_palette() {
        let prog = resolve_auto(RICH_AUTO);
        let main_idx = prog
            .fns
            .iter()
            .position(|f| f.name == "main")
            .expect("main fn");
        let sum_idx = prog
            .fns
            .iter()
            .position(|f| f.name == "sum")
            .expect("sum method");

        let mut interner = GlobalTypeInterner::new();
        let sum_sig = produce_full_fn_sig("app", "main", &prog, sum_idx, &mut interner)
            .expect("sum sig");
        assert_eq!(sum_sig.owner.as_deref(), Some("Pair"));
        assert_eq!(sum_sig.receiver, FullReceiver::View);

        let main_facts =
            produce_full_body_facts("app", "main", &prog, main_idx, 1, &mut interner)
                .expect("main body facts");
        assert!(!main_facts.nodes.is_empty());
        assert!(!main_facts.bindings.is_empty());
        assert!(main_facts
            .sig_reads
            .iter()
            .any(|s| s == "helper"));
        assert!(main_facts
            .sig_reads
            .iter()
            .any(|s| s == "Pair::sum"));

        for n in &main_facts.nodes {
            assert!(
                main_facts.portable_of(n.ty).is_some(),
                "node {:?} type missing from palette",
                n.id
            );
        }
        for b in &main_facts.bindings {
            assert!(
                main_facts.portable_of(b.ty).is_some(),
                "binding `{}` type missing from palette",
                b.name
            );
        }
        assert!(main_facts
            .palette
            .iter()
            .any(|p| matches!(p, PortableType::Rec { name } if name == "Pair")));
        assert!(main_facts
            .palette
            .iter()
            .any(|p| matches!(p, PortableType::List(_))));
        assert!(main_facts
            .palette
            .iter()
            .any(|p| matches!(p, PortableType::Tuple(_))));
        assert!(main_facts
            .palette
            .iter()
            .any(|p| matches!(p, PortableType::Variant { name } if name == "Maybe")));
    }

    #[test]
    fn whitespace_and_comment_drift_preserves_full_keys_and_versions() {
        let a = "fn calc(x int) int {\n    let y = x + 1\n    return y\n}\nfn main() int { return calc(1) }\n";
        let b = "// leading comment\n\nfn   calc( x   int )   int {\n  // inline comment\n  let y = x + 1\n  return   y\n}\nfn main() int { return calc(1) }\n";
        let pa = resolve_auto(a);
        let pb = resolve_auto(b);
        let mut ia = GlobalTypeInterner::new();
        let mut ib = GlobalTypeInterner::new();
        let fa = produce_full_body_facts("pkg", "mod", &pa, 0, 1, &mut ia).unwrap();
        let fb = produce_full_body_facts("pkg", "mod", &pb, 0, 99, &mut ib).unwrap();
        assert_eq!(fa.logical, fb.logical);
        assert_eq!(fa.sig_version, fb.sig_version);
        assert_eq!(fa.body_version, fb.body_version);
        assert_eq!(fa.palette, fb.palette);
        assert_eq!(fa.nodes, fb.nodes);
        assert_eq!(fa.bindings, fb.bindings);
        let ka = FullQueryKey::new(fa.logical.clone(), fa.sig_version.clone(), fa.body_version.clone(), &[]);
        let kb = FullQueryKey::new(fb.logical.clone(), fb.sig_version.clone(), fb.body_version.clone(), &[]);
        assert_eq!(ka.canonical(), kb.canonical());
    }

    #[test]
    fn body_edit_keeps_sig_version_warm_while_sig_edit_flips_it() {
        let s1 = "fn leaf(x int) int { return x + 1 }\nfn caller() int { return leaf(2) }\nfn main() int { return caller() }\n";
        let s2 = "fn leaf(x int) int { return x + 2 }\nfn caller() int { return leaf(2) }\nfn main() int { return caller() }\n";
        let s3 = "fn leaf(x i64) i64 { return x }\nfn caller() int { return 0 }\nfn main() int { return caller() }\n";
        let p1 = resolve_auto(s1);
        let p2 = resolve_auto(s2);
        let p3 = resolve_auto(s3);
        let mut interner = GlobalTypeInterner::new();
        let sig1 = produce_full_fn_sig("pkg", "m", &p1, 0, &mut interner).unwrap();
        let sig2 = produce_full_fn_sig("pkg", "m", &p2, 0, &mut interner).unwrap();
        let sig3 = produce_full_fn_sig("pkg", "m", &p3, 0, &mut interner).unwrap();
        assert_eq!(sig1.sig_version, sig2.sig_version);
        assert_ne!(sig1.sig_version, sig3.sig_version);

        let caller1 = produce_full_body_facts("pkg", "m", &p1, 1, 1, &mut interner).unwrap();
        let caller2 = produce_full_body_facts("pkg", "m", &p2, 1, 2, &mut interner).unwrap();
        assert_eq!(caller1.body_version, caller2.body_version);
    }

    #[test]
    fn managed_full_sink_roundtrip_tamper_and_isolation_from_s934() {
        let dir = temp_store_dir("roundtrip");
        let prog = resolve_auto(RICH_AUTO);
        let main_idx = prog.fns.iter().position(|f| f.name == "main").unwrap();
        let mut interner = GlobalTypeInterner::new();
        let facts = produce_full_body_facts("app", "main", &prog, main_idx, 1, &mut interner).unwrap();
        let key = FullQueryKey::new(
            facts.logical.clone(),
            facts.sig_version.clone(),
            facts.body_version.clone(),
            &[],
        );

        let art_id = {
            let mut sink = ManagedFullSink::open(&dir, Some("proj-1312")).expect("open sink");
            let id = sink.put(&key, &facts).expect("put page");
            // Idempotent republish with different revision reuses artifact id.
            let mut facts_r2 = facts.clone();
            facts_r2.revision = 42;
            let id2 = sink.put(&key, &facts_r2).expect("republish page");
            assert_eq!(id, id2);
            id
        };

        let sink2 = ManagedFullSink::open(&dir, Some("proj-1312")).expect("reopen sink");
        let loaded = sink2
            .get_by_key(&key)
            .expect("get_by_key")
            .expect("present in S1312");
        assert_eq!(loaded.nodes, facts.nodes);
        assert_eq!(loaded.palette, facts.palette);

        let checked = sink2.get_checked(&art_id, &key).expect("get_checked");
        assert_eq!(checked.bindings, facts.bindings);

        // Wrong query key rejects cleanly.
        let wrong_key = FullQueryKey::new(
            facts.logical.clone(),
            ContentVersion("different-sig".into()),
            facts.body_version.clone(),
            &[],
        );
        assert!(matches!(
            sink2.get_checked(&art_id, &wrong_key),
            Err(PageReadError::KeyMismatch { .. })
        ));

        // Corrupt & truncated payloads reject cleanly.
        let raw = encode_full_page(&key, &facts).expect("encode");
        assert!(decode_full_page(&raw[..raw.len() / 2]).is_err());
        let mut flipped = raw.clone();
        let last = flipped.len() - 1;
        flipped[last] ^= 0xff;
        assert!(decode_full_page(&flipped).is_err());

        // Isolation from scalar S934 layer.
        assert!(sink2
            .store()
            .get_artifact(crate::store::SQ_LAYER, &store_full_key(&key))
            .expect("query S934")
            .is_none());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
