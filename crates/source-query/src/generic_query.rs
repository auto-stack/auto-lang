//! Phase 3 (`SP3-B`, `PLAN-1313`): Single-point query-driven generic
//! instantiation (`query_fn_instance` / `query_enum_instance`) and bounded
//! persistence on `ManagedStore` layer [`GENERIC_INST_LAYER`] (`"S1313"`).
//!
//! Keeps scalar `SQ-A` (`"S934"`) and full-body facts (`"S1312"`) isolated.

use crate::ident::content_version;
use crate::instances::{
    instantiate_auto_program_metered, materialize_enum_instance, materialize_instance,
    substitute_annotation, verify_auto_bound,
};
use crate::store::{PageReadError, SQ_CARRIER};
use ace_artifacts::identity::QueryKey as StoreQueryKey;
use ace_artifacts::store::{ManagedStore, PutRequest};
use ace_core::atom_text::{Diagnostic, Span, Stage};
use ace_core::source::ast::{
    Arg, Block, EnumItem, Expr, ExprKind, FnItem, Item, Stmt, TypeAnn, TypeParamKind, TypeRef,
    TypeWord,
};
use ace_core::source::type_interner::{GlobalTypeInterner, PortableType, TypeId};
use ace_semantics_contract::{ContentVersion, LogicalId};
use blake3::Hasher;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Isolated store layer id for generic instantiation pages (separate from `"S934"` & `"S1312"`).
pub const GENERIC_INST_LAYER: &str = "S1313";
pub const GENERIC_INST_ROOT_KIND: &str = "source-generic-inst";
pub const GENERIC_INST_PRODUCER: &str = "plan1313/generic-query";
pub const GENERIC_INST_SCHEMA: &str = "ac1313/generic-inst/v1";
pub const GENERIC_INST_KEY_DOMAIN: &str = "ac1313/generic-instance-key/v1";
pub const GENERIC_TPL_SIG_DOMAIN: &str = "ac1313/generic-tpl-sig/v1";
pub const GENERIC_TPL_BODY_DOMAIN: &str = "ac1313/generic-tpl-body/v1";
pub const GENERIC_LOGICAL_DOMAIN: &str = "ac1313/generic-logical/v1";
pub const GENERIC_PAGE_MAGIC: &[u8; 6] = b"GI1313";
pub const GENERIC_PAGE_CODEC_VERSION: u8 = 1;
pub const MAX_GENERIC_PAGE_BYTES: usize = 256 * 1024;
const MAX_GENERIC_COUNT: usize = 16_384;
const MAX_GENERIC_STR: usize = 8_192;
const MAX_TYPE_BYTES: usize = 65_536;
const MAX_ANN_DEPTH: usize = 64;

fn generic_hash_parts<'a>(domain: &str, parts: impl IntoIterator<Item = &'a [u8]>) -> String {
    let mut h = Hasher::new();
    h.update(GENERIC_INST_PRODUCER.as_bytes());
    h.update(&[0]);
    h.update(domain.as_bytes());
    h.update(&[0]);
    for p in parts {
        h.update(&(p.len() as u64).to_le_bytes());
        h.update(p);
    }
    h.finalize().to_hex().to_string()
}

fn push_len_bytes(out: &mut Vec<u8>, b: &[u8]) {
    out.extend_from_slice(&(b.len() as u64).to_le_bytes());
    out.extend_from_slice(b);
}

fn push_str(out: &mut Vec<u8>, s: &str) {
    push_len_bytes(out, s.as_bytes());
}

/// Logical identity for a generic template (`fn` or `enum`) inside `(package, module)`.
pub fn generic_template_logical(package: &str, module: &str, template: &str) -> LogicalId {
    LogicalId(generic_hash_parts(
        GENERIC_LOGICAL_DOMAIN,
        [package.as_bytes(), module.as_bytes(), template.as_bytes()],
    ))
}

/// Kind of template materialized by a single-point generic query.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GenericInstanceKind {
    Fn,
    Enum,
}

impl GenericInstanceKind {
    fn tag(self) -> u8 {
        match self {
            Self::Fn => 1,
            Self::Enum => 2,
        }
    }

    fn from_tag(tag: u8) -> Result<Self, PageReadError> {
        match tag {
            1 => Ok(Self::Fn),
            2 => Ok(Self::Enum),
            _ => Err(PageReadError::Decode(format!(
                "unknown generic instance kind tag {tag}"
            ))),
        }
    }

    fn as_bytes(self) -> &'static [u8] {
        match self {
            Self::Fn => b"fn",
            Self::Enum => b"enum",
        }
    }
}

/// Content-addressed key for one concrete monomorphization query.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GenericInstanceKey {
    pub kind: GenericInstanceKind,
    pub template_logical: LogicalId,
    pub template_name: String,
    pub type_args: Vec<PortableType>,
    pub const_args: Vec<u32>,
    pub template_sig_version: ContentVersion,
    pub template_body_version: ContentVersion,
}

impl GenericInstanceKey {
    pub fn canonical(&self) -> String {
        let mut type_bytes = Vec::new();
        for ty in &self.type_args {
            let mut single = Vec::new();
            let _ = ty.encode_binary(&mut single, 0);
            push_len_bytes(&mut type_bytes, &single);
        }
        let mut const_bytes = Vec::new();
        for c in &self.const_args {
            const_bytes.extend_from_slice(&c.to_le_bytes());
        }
        generic_hash_parts(
            GENERIC_INST_KEY_DOMAIN,
            [
                self.kind.as_bytes(),
                self.template_logical.as_str().as_bytes(),
                self.template_name.as_bytes(),
                type_bytes.as_slice(),
                const_bytes.as_slice(),
                self.template_sig_version.as_str().as_bytes(),
                self.template_body_version.as_str().as_bytes(),
                GENERIC_INST_SCHEMA.as_bytes(),
            ],
        )
    }
}

/// Persisted immutable query fact page for one generic instance (`"S1313"`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GenericInstancePage {
    pub canonical_key: String,
    pub kind: GenericInstanceKind,
    pub template_logical: LogicalId,
    pub template_name: String,
    pub concrete_name: String,
    pub type_args: Vec<PortableType>,
    pub const_args: Vec<u32>,
    pub template_sig_version: ContentVersion,
    pub template_body_version: ContentVersion,
    pub palette: Vec<PortableType>,
    pub nested_demands: Vec<String>,
    pub producer: &'static str,
    pub schema: &'static str,
}

/// Result returned by [`GenericQuerySession::query_fn_instance`] /
/// [`GenericQuerySession::query_enum_instance`].
#[derive(Clone, Debug)]
pub struct GenericInstanceAnswer {
    pub page: GenericInstancePage,
    pub fn_item: Option<FnItem>,
    pub enum_item: Option<EnumItem>,
}

/// Cache / store hit accounting for metered query sessions.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GenericQueryCounters {
    pub hits: usize,
    pub misses: usize,
    pub store_hits: usize,
}

/// Map a source [`TypeAnn`] to a content-addressed [`PortableType`].
pub fn portable_type_of_ann(ann: &TypeAnn) -> Result<PortableType, String> {
    portable_of_ann_depth(ann, 0)
}

fn portable_of_ann_depth(ann: &TypeAnn, depth: usize) -> Result<PortableType, String> {
    if depth > MAX_ANN_DEPTH {
        return Err("type annotation exceeds max nesting depth".into());
    }
    Ok(match &ann.kind {
        TypeRef::Builtin(w) => match w {
            TypeWord::Int | TypeWord::I32 => PortableType::I32,
            TypeWord::Bool => PortableType::Bool,
            TypeWord::Str => PortableType::Str,
            TypeWord::StrOwned => PortableType::StrOwned,
            TypeWord::Char => PortableType::Char,
            TypeWord::Void => PortableType::Unit,
            TypeWord::I8 => PortableType::I8,
            TypeWord::U8 | TypeWord::Byte => PortableType::U8,
            TypeWord::Uint | TypeWord::U32 => PortableType::U32,
            TypeWord::I64 => PortableType::I64,
            TypeWord::U64 => PortableType::U64,
            TypeWord::Float => PortableType::F32,
            TypeWord::Double | TypeWord::F64 => PortableType::F64,
        },
        TypeRef::Record(id) => PortableType::Rec {
            name: id.name.clone(),
        },
        TypeRef::Generic { name, args } => {
            if name.name == "List" && args.len() == 1 {
                PortableType::List(Box::new(portable_of_ann_depth(&args[0], depth + 1)?))
            } else if name.name == "Map" && args.len() == 2 {
                PortableType::Object(Box::new(portable_of_ann_depth(&args[1], depth + 1)?))
            } else {
                let mut arg_strs = Vec::with_capacity(args.len());
                for a in args {
                    arg_strs.push(format!("{:?}", portable_of_ann_depth(a, depth + 1)?));
                }
                PortableType::Rec {
                    name: format!("{}<{}>", name.name, arg_strs.join(",")),
                }
            }
        }
        // PLAN-1348: the portable summary carries the element only (the
        // written length is not part of the portable type model).
        TypeRef::FixedArr { elem, .. } => PortableType::List(Box::new(portable_of_ann_depth(
            elem,
            depth + 1,
        )?)),
        TypeRef::Tuple(elems) => {
            let mut out = Vec::with_capacity(elems.len());
            for el in elems {
                out.push(portable_of_ann_depth(el, depth + 1)?);
            }
            PortableType::Tuple(out)
        }
        TypeRef::Function { params, result } => {
            let mut p_out = Vec::with_capacity(params.len());
            for p in params {
                p_out.push(portable_of_ann_depth(p, depth + 1)?);
            }
            PortableType::Function {
                params: p_out,
                result: Box::new(portable_of_ann_depth(result, depth + 1)?),
            }
        }
        TypeRef::Optional(inner) => PortableType::Variant {
            name: format!("Option<{:?}>", portable_of_ann_depth(inner, depth + 1)?),
        },
        TypeRef::ResultBang(inner) => PortableType::Variant {
            name: format!("Result<{:?},Str>", portable_of_ann_depth(inner, depth + 1)?),
        },
        TypeRef::Stream(inner) => PortableType::TaskRef(Box::new(portable_of_ann_depth(
            inner,
            depth + 1,
        )?)),
        TypeRef::TyVar(id) => PortableType::Rec {
            name: format!("$var:{}", id.name),
        },
        TypeRef::Inferred => PortableType::Dyn,
    })
}

fn canonical_type_ann(ann: &TypeAnn, out: &mut Vec<u8>) {
    match portable_type_of_ann(ann) {
        Ok(p) => {
            let _ = p.encode_binary(out, 0);
        }
        Err(_) => push_str(out, "<deep>"),
    }
}

fn arg_expr(a: &Arg) -> &Expr {
    match a {
        Arg::Pos(ex) | Arg::MovePos(ex) | Arg::Named { value: ex, .. } => ex,
    }
}

fn canonical_block_bytes(block: &Block) -> Vec<u8> {
    // Emit span-free AST summary via explicit work stack so deep chains never stack-overflow.
    enum Piece<'a> {
        Block(&'a Block),
        Stmt(&'a Stmt),
        Expr(&'a Expr),
    }
    let mut out = Vec::new();
    let mut stack: Vec<Piece<'_>> = vec![Piece::Block(block)];
    while let Some(piece) = stack.pop() {
        match piece {
            Piece::Block(b) => {
                push_str(&mut out, "block");
                out.extend_from_slice(&(b.stmts.len() as u32).to_le_bytes());
                for s in b.stmts.iter().rev() {
                    stack.push(Piece::Stmt(s));
                }
            }
            Piece::Stmt(s) => match s {
                Stmt::Let {
                    mutable,
                    name,
                    ann,
                    value,
                    ..
                } => {
                    push_str(&mut out, "let");
                    out.push(u8::from(*mutable));
                    push_str(&mut out, &name.name);
                    if let Some(t) = ann {
                        out.push(1);
                        canonical_type_ann(t, &mut out);
                    } else {
                        out.push(0);
                    }
                    stack.push(Piece::Expr(value));
                }
                Stmt::Assign { target, value, .. } => {
                    push_str(&mut out, "assign");
                    push_str(&mut out, &target.base.name);
                    for p in &target.path {
                        push_str(&mut out, &p.name);
                    }
                    stack.push(Piece::Expr(value));
                }
                Stmt::Return { value, .. } => {
                    push_str(&mut out, "ret");
                    stack.push(Piece::Expr(value));
                }
                Stmt::ExprStmt { value, .. } => {
                    push_str(&mut out, "expr");
                    stack.push(Piece::Expr(value));
                }
                Stmt::If {
                    cond, then, els, ..
                } => {
                    push_str(&mut out, "if");
                    if let Some(e) = els {
                        stack.push(Piece::Block(e));
                    }
                    stack.push(Piece::Block(then));
                    stack.push(Piece::Expr(cond));
                }
                Stmt::While { cond, body, .. } => {
                    push_str(&mut out, "while");
                    stack.push(Piece::Block(body));
                    stack.push(Piece::Expr(cond));
                }
                Stmt::Loop { body, .. } => {
                    push_str(&mut out, "loop");
                    stack.push(Piece::Block(body));
                }
                Stmt::ForIn {
                    var, iter, body, ..
                } => {
                    push_str(&mut out, "for_in");
                    push_str(&mut out, &var.name);
                    stack.push(Piece::Block(body));
                    stack.push(Piece::Expr(iter));
                }
                _ => push_str(&mut out, &format!("stmt:{:?}", std::mem::discriminant(s))),
            },
            Piece::Expr(e) => match &e.kind {
                ExprKind::IntLit(v) => {
                    push_str(&mut out, "int");
                    out.extend_from_slice(&v.to_le_bytes());
                }
                ExprKind::BoolLit(b) => {
                    push_str(&mut out, "bool");
                    out.push(u8::from(*b));
                }
                ExprKind::StrLit(s) => {
                    push_str(&mut out, "str");
                    push_str(&mut out, s);
                }
                ExprKind::Var(id) => {
                    push_str(&mut out, "var");
                    push_str(&mut out, &id.name);
                }
                ExprKind::Call { callee, args } => {
                    push_str(&mut out, "call");
                    push_str(&mut out, &callee.name);
                    for a in args.iter().rev() {
                        stack.push(Piece::Expr(arg_expr(a)));
                    }
                }
                ExprKind::ConstCall {
                    callee,
                    types,
                    consts: _,
                    args,
                } => {
                    push_str(&mut out, "const_call");
                    push_str(&mut out, &callee.name);
                    for t in types {
                        canonical_type_ann(t, &mut out);
                    }
                    for a in args.iter().rev() {
                        stack.push(Piece::Expr(arg_expr(a)));
                    }
                }
                ExprKind::Binary { op, lhs, rhs } => {
                    push_str(&mut out, &format!("bin:{op:?}"));
                    stack.push(Piece::Expr(rhs));
                    stack.push(Piece::Expr(lhs));
                }
                _ => push_str(&mut out, &format!("expr:{:?}", std::mem::discriminant(&e.kind))),
            },
        }
    }
    out
}

fn fn_template_versions(f: &FnItem) -> (ContentVersion, ContentVersion) {
    let mut sig = Vec::new();
    push_str(&mut sig, &f.name.name);
    sig.extend_from_slice(&(f.type_params.len() as u32).to_le_bytes());
    for tp in &f.type_params {
        push_str(&mut sig, &tp.name.name);
        sig.push(match tp.kind {
            TypeParamKind::Type => 0,
            TypeParamKind::Const => 1,
        });
        if let Some(b) = &tp.bound {
            push_str(&mut sig, &b.name);
        }
    }
    for p in &f.params {
        push_str(&mut sig, &p.name.name);
        canonical_type_ann(&p.ty, &mut sig);
    }
    canonical_type_ann(&f.ret, &mut sig);
    let sig_ver = content_version(GENERIC_TPL_SIG_DOMAIN, &sig);
    let body_bytes = canonical_block_bytes(&f.body);
    let body_ver = content_version(GENERIC_TPL_BODY_DOMAIN, &body_bytes);
    (sig_ver, body_ver)
}

fn enum_template_versions(e: &EnumItem) -> (ContentVersion, ContentVersion) {
    let mut sig = Vec::new();
    push_str(&mut sig, &e.name.name);
    for tp in &e.type_params {
        push_str(&mut sig, &tp.name.name);
    }
    let mut body = Vec::new();
    for arm in &e.arms {
        push_str(&mut body, &arm.name.name);
        for (fname, fty) in &arm.fields {
            push_str(&mut body, &fname.name);
            canonical_type_ann(fty, &mut body);
        }
    }
    for m in &e.methods {
        let (ms, mb) = fn_template_versions(m);
        push_str(&mut body, ms.as_str());
        push_str(&mut body, mb.as_str());
    }
    (
        content_version(GENERIC_TPL_SIG_DOMAIN, &sig),
        content_version(GENERIC_TPL_BODY_DOMAIN, &body),
    )
}

/// Collect direct template call targets referenced syntactically inside a concrete `Block`.
fn collect_nested_demands(
    block: &Block,
    known_fn_templates: &BTreeSet<String>,
    known_enum_templates: &BTreeSet<String>,
) -> Vec<String> {
    let mut out = BTreeSet::new();
    let mut stack: Vec<&Block> = vec![block];
    while let Some(b) = stack.pop() {
        for s in &b.stmts {
            let mut expr_stack: Vec<&Expr> = Vec::new();
            match s {
                Stmt::Let { value, .. } => expr_stack.push(value),
                Stmt::Assign { value, .. } => expr_stack.push(value),
                Stmt::Return { value, .. } => expr_stack.push(value),
                Stmt::ExprStmt { value, .. } => expr_stack.push(value),
                Stmt::If {
                    cond, then, els, ..
                } => {
                    expr_stack.push(cond);
                    stack.push(then);
                    if let Some(eb) = els {
                        stack.push(eb);
                    }
                }
                Stmt::While { cond, body, .. } => {
                    expr_stack.push(cond);
                    stack.push(body);
                }
                Stmt::Loop { body, .. } => stack.push(body),
                Stmt::ForIn { iter, body, .. } => {
                    expr_stack.push(iter);
                    stack.push(body);
                }
                _ => {}
            }
            while let Some(ex) = expr_stack.pop() {
                match &ex.kind {
                    ExprKind::Call { callee, args }
                    | ExprKind::ConstCall { callee, args, .. } => {
                        if known_fn_templates.contains(&callee.name) {
                            out.insert(callee.name.clone());
                        }
                        for a in args {
                            expr_stack.push(arg_expr(a));
                        }
                    }
                    ExprKind::MethodCall { recv, args, .. } => {
                        expr_stack.push(recv);
                        for a in args {
                            expr_stack.push(arg_expr(a));
                        }
                    }
                    ExprKind::GenericType { name, .. } => {
                        if known_enum_templates.contains(&name.name) {
                            out.insert(name.name.clone());
                        }
                    }
                    ExprKind::Binary { lhs, rhs, .. } => {
                        expr_stack.push(lhs);
                        expr_stack.push(rhs);
                    }
                    ExprKind::Unary { operand, .. } | ExprKind::Field { base: operand, .. } => {
                        expr_stack.push(operand);
                    }
                    ExprKind::Var(id) => {
                        if known_enum_templates.contains(&id.name) {
                            out.insert(id.name.clone());
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    out.into_iter().collect()
}

// -- Bounded binary codec & ManagedGenericInstanceSink (layer "S1313") ----

struct Writer {
    out: Vec<u8>,
}

impl Writer {
    fn bytes(&mut self, b: &[u8]) -> Result<(), PageReadError> {
        if self.out.len() + b.len() > MAX_GENERIC_PAGE_BYTES {
            return Err(PageReadError::Decode(
                "generic instance page exceeds byte cap".into(),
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
        if s.len() > MAX_GENERIC_STR {
            return Err(PageReadError::Decode(
                "generic instance page string exceeds cap".into(),
            ));
        }
        self.u32(s.len() as u32)?;
        self.bytes(s.as_bytes())
    }

    fn ptype(&mut self, ty: &PortableType) -> Result<(), PageReadError> {
        let mut raw = Vec::new();
        ty.encode_binary(&mut raw, 0)
            .map_err(PageReadError::Decode)?;
        if raw.len() > MAX_TYPE_BYTES {
            return Err(PageReadError::Decode(
                "generic instance portable type exceeds cap".into(),
            ));
        }
        self.u32(raw.len() as u32)?;
        self.bytes(&raw)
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
            .ok_or_else(|| PageReadError::Decode("truncated generic page".into()))?;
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
        let n = self.count(MAX_GENERIC_STR, "string")?;
        let raw = self.take(n)?;
        std::str::from_utf8(raw)
            .map(|s| s.to_owned())
            .map_err(|_| PageReadError::Decode("invalid utf-8 in generic page".into()))
    }

    fn ptype(&mut self) -> Result<PortableType, PageReadError> {
        let n = self.count(MAX_TYPE_BYTES, "portable_type")?;
        let raw = self.take(n)?;
        let mut cursor = 0;
        let ty = PortableType::decode_binary(raw, &mut cursor, 0).map_err(PageReadError::Decode)?;
        if cursor != raw.len() {
            return Err(PageReadError::Decode(
                "trailing bytes in generic portable type".into(),
            ));
        }
        Ok(ty)
    }
}

/// Encode one generic instantiation page into bounded canonical bytes.
pub fn encode_generic_instance_page(
    key: &GenericInstanceKey,
    page: &GenericInstancePage,
) -> Result<Vec<u8>, PageReadError> {
    if page.producer != GENERIC_INST_PRODUCER || page.schema != GENERIC_INST_SCHEMA {
        return Err(PageReadError::Envelope {
            found: page.producer.to_string(),
        });
    }
    let mut w = Writer { out: Vec::new() };
    w.bytes(GENERIC_PAGE_MAGIC)?;
    w.u8(GENERIC_PAGE_CODEC_VERSION)?;
    w.s(&key.canonical())?;
    w.s(GENERIC_INST_PRODUCER)?;
    w.s(GENERIC_INST_SCHEMA)?;
    w.u8(page.kind.tag())?;
    w.s(page.template_logical.as_str())?;
    w.s(&page.template_name)?;
    w.s(&page.concrete_name)?;
    w.s(page.template_sig_version.as_str())?;
    w.s(page.template_body_version.as_str())?;

    w.u32(page.type_args.len() as u32)?;
    for t in &page.type_args {
        w.ptype(t)?;
    }
    w.u32(page.const_args.len() as u32)?;
    for c in &page.const_args {
        w.u32(*c)?;
    }
    w.u32(page.palette.len() as u32)?;
    for t in &page.palette {
        w.u64(t.type_id().0)?;
        w.ptype(t)?;
    }
    w.u32(page.nested_demands.len() as u32)?;
    for d in &page.nested_demands {
        w.s(d)?;
    }
    Ok(w.out)
}

/// Decode and admit one generic instantiation page with strict envelope/bounds/TypeId checks.
pub fn decode_generic_instance_page(bytes: &[u8]) -> Result<GenericInstancePage, PageReadError> {
    if bytes.len() > MAX_GENERIC_PAGE_BYTES {
        return Err(PageReadError::Decode(
            "generic instance page exceeds byte cap".into(),
        ));
    }
    let mut r = Reader::new(bytes);
    if r.take(GENERIC_PAGE_MAGIC.len())? != GENERIC_PAGE_MAGIC {
        return Err(PageReadError::Decode("bad generic page magic".into()));
    }
    let version = r.u8()?;
    if version != GENERIC_PAGE_CODEC_VERSION {
        return Err(PageReadError::Decode(format!(
            "generic codec version {version} is not {GENERIC_PAGE_CODEC_VERSION}"
        )));
    }
    let canonical_key = r.s()?;
    let producer = r.s()?;
    if producer != GENERIC_INST_PRODUCER {
        return Err(PageReadError::Envelope { found: producer });
    }
    let schema = r.s()?;
    if schema != GENERIC_INST_SCHEMA {
        return Err(PageReadError::Envelope { found: schema });
    }
    let kind = GenericInstanceKind::from_tag(r.u8()?)?;
    let template_logical = LogicalId(r.s()?);
    let template_name = r.s()?;
    let concrete_name = r.s()?;
    let template_sig_version = ContentVersion(r.s()?);
    let template_body_version = ContentVersion(r.s()?);

    let ta_len = r.count(MAX_GENERIC_COUNT, "type_args")?;
    let mut type_args = Vec::with_capacity(ta_len);
    for _ in 0..ta_len {
        type_args.push(r.ptype()?);
    }
    let ca_len = r.count(MAX_GENERIC_COUNT, "const_args")?;
    let mut const_args = Vec::with_capacity(ca_len);
    for _ in 0..ca_len {
        const_args.push(r.u32()?);
    }
    let pal_len = r.count(MAX_GENERIC_COUNT, "palette")?;
    let mut palette = Vec::with_capacity(pal_len);
    let mut interner = GlobalTypeInterner::new();
    for _ in 0..pal_len {
        let claimed = TypeId(r.u64()?);
        let ptype = r.ptype()?;
        let derived = interner.intern(ptype.clone());
        if claimed != derived {
            return Err(PageReadError::Decode(format!(
                "tampered palette TypeId: claimed {:016x}, derived {:016x}",
                claimed.0, derived.0
            )));
        }
        palette.push(ptype);
    }
    let nd_len = r.count(MAX_GENERIC_COUNT, "nested_demands")?;
    let mut nested_demands = Vec::with_capacity(nd_len);
    for _ in 0..nd_len {
        nested_demands.push(r.s()?);
    }
    if r.at != bytes.len() {
        return Err(PageReadError::Decode(
            "trailing bytes in generic instance page".into(),
        ));
    }

    Ok(GenericInstancePage {
        canonical_key,
        kind,
        template_logical,
        template_name,
        concrete_name,
        type_args,
        const_args,
        template_sig_version,
        template_body_version,
        palette,
        nested_demands,
        producer: GENERIC_INST_PRODUCER,
        schema: GENERIC_INST_SCHEMA,
    })
}

pub fn store_generic_instance_key(key: &GenericInstanceKey) -> StoreQueryKey {
    StoreQueryKey {
        layer: GENERIC_INST_LAYER,
        components: vec![("generic-inst-key".to_string(), key.canonical())],
    }
}

/// [`ManagedStore`] adapter for generic instantiation pages on layer `"S1313"`.
pub struct ManagedGenericInstanceSink {
    store: ManagedStore,
    project: Option<String>,
}

impl ManagedGenericInstanceSink {
    pub fn open(
        root: &Path,
        project: Option<&str>,
    ) -> Result<Self, ace_artifacts::store::StoreError> {
        Ok(Self {
            store: ManagedStore::open(root)?,
            project: project.map(|s| s.to_string()),
        })
    }

    pub fn store(&self) -> &ManagedStore {
        &self.store
    }

    pub fn put(
        &mut self,
        key: &GenericInstanceKey,
        page: &GenericInstancePage,
    ) -> Result<String, String> {
        let sk = store_generic_instance_key(key);
        if let Ok(Some(existing)) = self.store.get_artifact(GENERIC_INST_LAYER, &sk) {
            if let Ok(decoded) = decode_generic_instance_page(&existing.payload) {
                if decoded == *page {
                    if let Some(project) = &self.project {
                        self.store
                            .register_root(project, &existing.artifact_id, GENERIC_INST_ROOT_KIND)
                            .map_err(|e| e.to_string())?;
                    }
                    return Ok(existing.artifact_id);
                }
            }
        }
        let payload = encode_generic_instance_page(key, page).map_err(|e| e.to_string())?;
        let req = PutRequest {
            layer: GENERIC_INST_LAYER,
            key: sk,
            kind: SQ_CARRIER,
            payload,
            edges: Vec::new(),
            project: self.project.clone(),
        };
        let art = self.store.put_artifact(req).map_err(|e| e.to_string())?;
        if let Some(project) = &self.project {
            self.store
                .register_root(project, &art, GENERIC_INST_ROOT_KIND)
                .map_err(|e| e.to_string())?;
        }
        Ok(art)
    }

    pub fn get_by_key(
        &self,
        key: &GenericInstanceKey,
    ) -> Result<Option<GenericInstancePage>, PageReadError> {
        let sk = store_generic_instance_key(key);
        let loaded = self
            .store
            .get_artifact(GENERIC_INST_LAYER, &sk)
            .map_err(|e| PageReadError::Store(e.to_string()))?;
        match loaded {
            None => Ok(None),
            Some(a) => {
                let page = decode_generic_instance_page(&a.payload)?;
                if page.canonical_key != key.canonical() {
                    return Err(PageReadError::KeyMismatch {
                        expected: key.canonical(),
                        found: page.canonical_key,
                    });
                }
                Ok(Some(page))
            }
        }
    }

    pub fn get_checked(
        &self,
        artifact: &str,
        expected: &GenericInstanceKey,
    ) -> Result<GenericInstancePage, PageReadError> {
        let loaded = self
            .store
            .get_artifact_by_id(artifact)
            .map_err(|e| PageReadError::Store(e.to_string()))?
            .ok_or(PageReadError::Missing)?;
        let page = decode_generic_instance_page(&loaded.payload)?;
        if page.canonical_key != expected.canonical() {
            return Err(PageReadError::KeyMismatch {
                expected: expected.canonical(),
                found: page.canonical_key,
            });
        }
        Ok(page)
    }
}

/// Demand-driven single-point generic template instantiation session.
pub struct GenericQuerySession {
    package: String,
    module: String,
    fn_templates: BTreeMap<String, FnItem>,
    enum_templates: BTreeMap<String, EnumItem>,
    memo: BTreeMap<String, GenericInstanceAnswer>,
    counters: GenericQueryCounters,
    sink: Option<ManagedGenericInstanceSink>,
}

impl GenericQuerySession {
    pub fn from_program(
        package: impl Into<String>,
        module: impl Into<String>,
        program: &ace_core::source::ast::Program,
    ) -> Self {
        let mut fn_templates = BTreeMap::new();
        let mut enum_templates = BTreeMap::new();
        for item in &program.items {
            match item {
                Item::Fn(f) if !f.type_params.is_empty() => {
                    fn_templates.insert(f.name.name.clone(), f.clone());
                }
                Item::Enum(e) if !e.type_params.is_empty() => {
                    enum_templates.insert(e.name.name.clone(), e.clone());
                }
                Item::Type(t) => {
                    for m in &t.methods {
                        if !m.type_params.is_empty() {
                            fn_templates
                                .insert(format!("{}.{}", t.name.name, m.name.name), m.clone());
                        }
                    }
                }
                _ => {}
            }
        }
        Self {
            package: package.into(),
            module: module.into(),
            fn_templates,
            enum_templates,
            memo: BTreeMap::new(),
            counters: GenericQueryCounters::default(),
            sink: None,
        }
    }

    pub fn with_sink(mut self, sink: ManagedGenericInstanceSink) -> Self {
        self.sink = Some(sink);
        self
    }

    pub fn counters(&self) -> &GenericQueryCounters {
        &self.counters
    }

    /// Query a single concrete function monomorphization (`template_name<type_args, const_args>`).
    pub fn query_fn_instance(
        &mut self,
        template_name: &str,
        type_args: &[(String, TypeAnn)],
        const_args: &[u32],
        program_items: &[Item],
    ) -> Result<GenericInstanceAnswer, Vec<Diagnostic>> {
        let template = self
            .fn_templates
            .get(template_name)
            .cloned()
            .ok_or_else(|| {
                vec![Diagnostic::new(
                    Stage::Bind,
                    "source.instances-unknown-template",
                    format!("unknown generic function template `{template_name}`"),
                    Span { start: 0, end: 0 },
                )]
            })?;

        let arg_map: BTreeMap<String, TypeAnn> = type_args.iter().cloned().collect();
        let mut consts = Vec::new();
        let mut const_iter = const_args.iter();
        let mut portable_args = Vec::new();
        for tp in &template.type_params {
            match tp.kind {
                TypeParamKind::Const => {
                    let v = *const_iter.next().ok_or_else(|| {
                        vec![Diagnostic::new(
                            Stage::Bind,
                            "type-arity-mismatch",
                            format!("missing const argument `{}` for `{template_name}`", tp.name.name),
                            template.name.span,
                        )]
                    })?;
                    consts.push(crate::instances::InstanceConstArg {
                        param: tp.name.name.clone(),
                        value: v,
                    });
                }
                TypeParamKind::Type => {
                    let ann = arg_map.get(&tp.name.name).ok_or_else(|| {
                        vec![Diagnostic::new(
                            Stage::Bind,
                            "type-arity-mismatch",
                            format!("missing type argument `{}` for `{template_name}`", tp.name.name),
                            template.name.span,
                        )]
                    })?;
                    verify_auto_bound(
                        program_items,
                        template_name,
                        tp,
                        ann,
                        template.name.span,
                    )?;
                    let portable = portable_type_of_ann(ann).map_err(|msg| {
                        vec![Diagnostic::new(
                            Stage::Bind,
                            "source.instances-unsupported",
                            msg,
                            ann.span,
                        )]
                    })?;
                    portable_args.push(portable);
                }
            }
        }

        let (sig_ver, body_ver) = fn_template_versions(&template);
        let logical = generic_template_logical(&self.package, &self.module, template_name);
        let key = GenericInstanceKey {
            kind: GenericInstanceKind::Fn,
            template_logical: logical.clone(),
            template_name: template_name.to_string(),
            type_args: portable_args.clone(),
            const_args: const_args.to_vec(),
            template_sig_version: sig_ver.clone(),
            template_body_version: body_ver.clone(),
        };
        let canonical = key.canonical();
        if let Some(hit) = self.memo.get(&canonical) {
            self.counters.hits += 1;
            return Ok(hit.clone());
        }

        let concrete_name = format!("{}_{}", template.name.name, &canonical[..16]);
        let concrete = materialize_instance(
            &template,
            &|ann| {
                substitute_annotation(ann, &|id| {
                    arg_map.get(&id.name).map(|ty| ty.kind.clone())
                })
            },
            &consts,
            &concrete_name,
        );

        let fn_names: BTreeSet<String> = self.fn_templates.keys().cloned().collect();
        let enum_names: BTreeSet<String> = self.enum_templates.keys().cloned().collect();
        let nested_demands = collect_nested_demands(&concrete.body, &fn_names, &enum_names);

        let mut palette_map = BTreeMap::new();
        for p in &portable_args {
            palette_map.entry(p.type_id()).or_insert_with(|| p.clone());
        }
        let palette: Vec<PortableType> = palette_map.into_values().collect();

        if let Some(sink) = &self.sink {
            if let Ok(Some(stored)) = sink.get_by_key(&key) {
                self.counters.store_hits += 1;
                let ans = GenericInstanceAnswer {
                    page: stored,
                    fn_item: Some(concrete),
                    enum_item: None,
                };
                self.memo.insert(canonical, ans.clone());
                return Ok(ans);
            }
        }

        self.counters.misses += 1;
        let page = GenericInstancePage {
            canonical_key: canonical.clone(),
            kind: GenericInstanceKind::Fn,
            template_logical: logical,
            template_name: template_name.to_string(),
            concrete_name,
            type_args: portable_args,
            const_args: const_args.to_vec(),
            template_sig_version: sig_ver,
            template_body_version: body_ver,
            palette,
            nested_demands,
            producer: GENERIC_INST_PRODUCER,
            schema: GENERIC_INST_SCHEMA,
        };
        if let Some(sink) = &mut self.sink {
            let _ = sink.put(&key, &page);
        }
        let ans = GenericInstanceAnswer {
            page,
            fn_item: Some(concrete),
            enum_item: None,
        };
        self.memo.insert(canonical, ans.clone());
        Ok(ans)
    }

    /// Query a single concrete enum monomorphization (`template_name<type_args>`).
    pub fn query_enum_instance(
        &mut self,
        template_name: &str,
        type_args: &[(String, TypeAnn)],
        program_items: &[Item],
    ) -> Result<GenericInstanceAnswer, Vec<Diagnostic>> {
        let template = self
            .enum_templates
            .get(template_name)
            .cloned()
            .ok_or_else(|| {
                vec![Diagnostic::new(
                    Stage::Bind,
                    "source.instances-unknown-template",
                    format!("unknown generic enum template `{template_name}`"),
                    Span { start: 0, end: 0 },
                )]
            })?;

        let arg_map: BTreeMap<String, TypeAnn> = type_args.iter().cloned().collect();
        let mut portable_args = Vec::new();
        for tp in &template.type_params {
            let ann = arg_map.get(&tp.name.name).ok_or_else(|| {
                vec![Diagnostic::new(
                    Stage::Bind,
                    "type-arity-mismatch",
                    format!("missing type argument `{}` for `{template_name}`", tp.name.name),
                    template.name.span,
                )]
            })?;
            verify_auto_bound(program_items, template_name, tp, ann, template.name.span)?;
            let portable = portable_type_of_ann(ann).map_err(|msg| {
                vec![Diagnostic::new(
                    Stage::Bind,
                    "source.instances-unsupported",
                    msg,
                    ann.span,
                )]
            })?;
            portable_args.push(portable);
        }

        let (sig_ver, body_ver) = enum_template_versions(&template);
        let logical = generic_template_logical(&self.package, &self.module, template_name);
        let key = GenericInstanceKey {
            kind: GenericInstanceKind::Enum,
            template_logical: logical.clone(),
            template_name: template_name.to_string(),
            type_args: portable_args.clone(),
            const_args: Vec::new(),
            template_sig_version: sig_ver.clone(),
            template_body_version: body_ver.clone(),
        };
        let canonical = key.canonical();
        if let Some(hit) = self.memo.get(&canonical) {
            self.counters.hits += 1;
            return Ok(hit.clone());
        }

        let concrete_name = format!("{}_{}", template.name.name, &canonical[..16]);
        let concrete = materialize_enum_instance(&template, &concrete_name, &arg_map);

        let mut palette_map = BTreeMap::new();
        for p in &portable_args {
            palette_map.entry(p.type_id()).or_insert_with(|| p.clone());
        }
        let palette: Vec<PortableType> = palette_map.into_values().collect();

        if let Some(sink) = &self.sink {
            if let Ok(Some(stored)) = sink.get_by_key(&key) {
                self.counters.store_hits += 1;
                let ans = GenericInstanceAnswer {
                    page: stored,
                    fn_item: None,
                    enum_item: Some(concrete),
                };
                self.memo.insert(canonical, ans.clone());
                return Ok(ans);
            }
        }

        self.counters.misses += 1;
        let page = GenericInstancePage {
            canonical_key: canonical.clone(),
            kind: GenericInstanceKind::Enum,
            template_logical: logical,
            template_name: template_name.to_string(),
            concrete_name,
            type_args: portable_args,
            const_args: Vec::new(),
            template_sig_version: sig_ver,
            template_body_version: body_ver,
            palette,
            nested_demands: Vec::new(),
            producer: GENERIC_INST_PRODUCER,
            schema: GENERIC_INST_SCHEMA,
        };
        if let Some(sink) = &mut self.sink {
            let _ = sink.put(&key, &page);
        }
        let ans = GenericInstanceAnswer {
            page,
            fn_item: None,
            enum_item: Some(concrete),
        };
        self.memo.insert(canonical, ans.clone());
        Ok(ans)
    }
}

/// Expose metered worklist execution for callers verifying bounded body walks.
pub fn run_auto_instantiation_with_metrics(
    program: &mut ace_core::source::ast::Program,
    module_path: &str,
    capabilities: &[String],
) -> Result<crate::instances::AutoInstanceMetrics, Vec<Diagnostic>> {
    instantiate_auto_program_metered(program, module_path, capabilities)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ace_core::source::{parse_program_with, SourceProfile};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static DIR_SEQ: AtomicU64 = AtomicU64::new(0);

    fn temp_store_dir(tag: &str) -> PathBuf {
        let n = DIR_SEQ.fetch_add(1, Ordering::Relaxed);
        let p = std::env::temp_dir().join(format!(
            "ace_s1313_{tag}_{}_{}",
            std::process::id(),
            n
        ));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).expect("create temp store dir");
        p
    }

    fn int_ann() -> TypeAnn {
        TypeAnn {
            kind: TypeRef::Builtin(TypeWord::Int),
            span: Span { start: 0, end: 0 },
        }
    }

    #[test]
    fn single_point_query_cache_hit_store_roundtrip_and_isolation() {
        let src = r#"
enum Boxed<T> {
    Empty
    Full(T)
}

fn id<T>(x T) T { return x }
fn wrap<T>(x T) T { return id(x) }
fn main() int {
    let b = Boxed.Full(wrap(42))
    is b {
        Boxed.Full(v) -> return v
        Boxed.Empty -> return 0
    }
}
"#;
        let prog = parse_program_with(src, SourceProfile::Auto).expect("parse");
        let dir = temp_store_dir("roundtrip");
        let sink = ManagedGenericInstanceSink::open(&dir, Some("proj-1313")).expect("open sink");
        let mut session = GenericQuerySession::from_program("app", "main", &prog).with_sink(sink);

        let a1 = session
            .query_fn_instance("wrap", &[("T".into(), int_ann())], &[], &prog.items)
            .expect("query wrap<int>");
        assert_eq!(session.counters().misses, 1);
        assert_eq!(session.counters().hits, 0);
        assert_eq!(a1.page.nested_demands, vec!["id".to_string()]);
        assert_eq!(a1.fn_item.as_ref().unwrap().name.name, a1.page.concrete_name);

        let a2 = session
            .query_fn_instance("wrap", &[("T".into(), int_ann())], &[], &prog.items)
            .expect("repeat query wrap<int>");
        assert_eq!(a1.page.canonical_key, a2.page.canonical_key);
        assert_eq!(session.counters().hits, 1);
        assert_eq!(session.counters().misses, 1);

        let e1 = session
            .query_enum_instance("Boxed", &[("T".into(), int_ann())], &prog.items)
            .expect("query Boxed<int>");
        assert_eq!(e1.enum_item.as_ref().unwrap().name.name, e1.page.concrete_name);

        // Fresh session recovers from S1313 ManagedStore without a miss.
        let sink2 = ManagedGenericInstanceSink::open(&dir, Some("proj-1313")).expect("reopen sink");
        let mut session2 =
            GenericQuerySession::from_program("app", "main", &prog).with_sink(sink2);
        let a3 = session2
            .query_fn_instance("wrap", &[("T".into(), int_ann())], &[], &prog.items)
            .expect("warm S1313 hit");
        assert_eq!(session2.counters().store_hits, 1);
        assert_eq!(session2.counters().misses, 0);
        assert_eq!(a3.page.concrete_name, a1.page.concrete_name);

        // Truncated/corrupted payload and wrong query key reject cleanly.
        let wrong_key = GenericInstanceKey {
            kind: GenericInstanceKind::Fn,
            template_logical: generic_template_logical("app", "main", "other"),
            template_name: "other".into(),
            type_args: vec![PortableType::I32],
            const_args: Vec::new(),
            template_sig_version: ContentVersion("sig".into()),
            template_body_version: ContentVersion("body".into()),
        };
        let encoded = encode_generic_instance_page(&wrong_key, &a1.page).expect("encode");
        assert!(decode_generic_instance_page(&encoded[..encoded.len() / 2]).is_err());
        let mut corrupted = encoded.clone();
        let last = corrupted.len() - 1;
        corrupted[last] ^= 0xff;
        assert!(decode_generic_instance_page(&corrupted).is_err());

        // Isolation from S934 / S1312 layers.
        let sink3 = ManagedGenericInstanceSink::open(&dir, Some("proj-1313")).expect("open sink3");
        let sk = store_generic_instance_key(&wrong_key);
        assert!(sink3
            .store()
            .get_artifact(crate::store::SQ_LAYER, &sk)
            .expect("query S934")
            .is_none());
        assert!(sink3
            .store()
            .get_artifact(crate::full_facts::FULL_SQ_LAYER, &sk)
            .expect("query S1312")
            .is_none());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dirty_owner_worklist_skips_untouched_siblings_on_subsequent_rounds() {
        let mut src = String::from(
            "fn id<T>(x T) T { return x }\n\
             fn wrap<T>(x T) T { return id(x) }\n",
        );
        for i in 0..20 {
            src.push_str(&format!("fn sibling_{i}() int {{ return {i} }}\n"));
        }
        src.push_str("fn main() int { return wrap(42) }\n");

        let mut prog = parse_program_with(&src, SourceProfile::Auto).expect("parse");
        let caps = ["ac.source.language.av/v1".to_string()];
        let metrics = instantiate_auto_program_metered(&mut prog, "chained.at", &caps)
            .expect("metered instantiation");

        // At least 3 discovery rounds: (1) wrap in main, (2) id in wrap_int, (3) fixpoint clean check.
        assert!(metrics.rounds >= 3, "expected >= 3 rounds, got {:?}", metrics);
        // Round 1 walks the 21 initial concrete bodies; Rounds 2 & 3 only walk dirty callers/instances (~2 each),
        // strictly far below full-program re-resolution `21 * rounds`.
        assert!(
            metrics.bodies_walked < 21 * metrics.rounds,
            "dirty worklist must skip untouched siblings on Round 2+: {:?}",
            metrics
        );
        assert!(metrics.instances_created >= 2);
        let resolved = ace_core::source::resolve_with(&prog, &caps, SourceProfile::Auto)
            .expect("resolved concrete program after dirty-owner instantiation");
        assert!(resolved.fns.iter().any(|f| f.name == "main"));
    }
}
