//! PLAN-1194 (T-03 / T-05): Package-level `Map<str, V>` synthesis.
//!
//! Collects every `Map<K, V>` type reference in a bound package program,
//! validates string keys (`str` / `Str`), canonicalizes value types, rewrites
//! `Map<str, V>` annotations and `Map.new()` / `Map<str, V>.new()` calls into
//! concrete synthesized `__std_Map_<mangled_V>` records, and appends one
//! pure-Auto record definition per distinct value type.

use std::collections::{BTreeMap, BTreeSet};

use crate::atom_text::{Diagnostic, Span, Stage};

use super::ast::{
    AggArmBody, Block, ClosureBody, Expr, ExprKind, Ident, Item, Program, Stmt, TypeAnn, TypeRef,
    TypeWord,
};

#[derive(Clone, Debug)]
struct MapSpec {
    mangled_name: String,
    stored_ty: String,
    param_ty: String,
    is_str_val: bool,
    is_copy_scalar: bool,
    is_list_val: bool,
}

fn is_str_word(w: TypeWord) -> bool {
    matches!(w, TypeWord::Str | TypeWord::StrOwned)
}

fn type_word_name(w: TypeWord) -> &'static str {
    match w {
        TypeWord::Int => "int",
        TypeWord::I32 => "i32",
        TypeWord::Bool => "bool",
        TypeWord::Str => "str",
        TypeWord::StrOwned => "Str",
        TypeWord::Char => "char",
        TypeWord::Void => "void",
        TypeWord::I8 => "i8",
        TypeWord::U8 => "u8",
        TypeWord::Byte => "byte",
        TypeWord::Uint => "uint",
        TypeWord::U32 => "u32",
        TypeWord::I64 => "i64",
        TypeWord::U64 => "u64",
        TypeWord::Float => "float",
        TypeWord::Double => "double",
        TypeWord::F64 => "f64",
    }
}

fn is_copy_scalar_word(w: TypeWord) -> bool {
    matches!(
        w,
        TypeWord::Int
            | TypeWord::I32
            | TypeWord::Bool
            | TypeWord::Char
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
    )
}

fn canonicalize_val_type(ann: &TypeAnn) -> Result<(String, String, String, bool, bool, bool), Diagnostic> {
    match &ann.kind {
        TypeRef::Builtin(w) if is_str_word(*w) => Ok((
            "Str".into(),
            "Str".into(),
            "str".into(),
            true,
            false,
            false,
        )),
        TypeRef::Builtin(w) => {
            let s = type_word_name(*w).to_string();
            Ok((s.clone(), s.clone(), s, false, is_copy_scalar_word(*w), false))
        }
        TypeRef::Record(id) => Ok((
            format!("R_{}", id.name),
            id.name.clone(),
            id.name.clone(),
            false,
            false,
            false,
        )),
        TypeRef::Generic { name, args } if name.name == "List" && args.len() == 1 => {
            let (em, es, _, _, _, _) = canonicalize_val_type(&args[0])?;
            let ty_str = format!("List<{es}>");
            Ok((
                format!("List_{em}"),
                ty_str.clone(),
                ty_str,
                false,
                false,
                true,
            ))
        }
        TypeRef::Optional(inner) => {
            let (im, is_ty, _, _, _, _) = canonicalize_val_type(inner)?;
            let ty_str = format!("?{is_ty}");
            Ok((
                format!("Opt_{im}"),
                ty_str.clone(),
                ty_str,
                false,
                false,
                false,
            ))
        }
        _ => Err(Diagnostic::new(
            Stage::Bind,
            "source.map-val-type",
            "unsupported Map value type",
            ann.span,
        )),
    }
}

fn arg_expr_mut(arg: &mut super::ast::Arg) -> &mut Expr {
    match arg {
        super::ast::Arg::Pos(e)
        | super::ast::Arg::MovePos(e)
        | super::ast::Arg::Named { value: e, .. } => e,
    }
}

fn register_map_spec(
    args: &[TypeAnn],
    span: Span,
    specs: &mut BTreeMap<String, MapSpec>,
) -> Result<String, Diagnostic> {
    if args.len() != 2 {
        return Err(Diagnostic::new(
            Stage::Bind,
            "source.map-arity",
            format!("Map expects 2 type arguments (key, value), found {}", args.len()),
            span,
        ));
    }
    let key_ok = matches!(&args[0].kind, TypeRef::Builtin(w) if is_str_word(*w));
    if !key_ok {
        return Err(Diagnostic::new(
            Stage::Bind,
            "source.map-key-type",
            "Map keys must be `str` or `Str`",
            args[0].span,
        ));
    }
    let (mangle_v, stored_ty, param_ty, is_str_val, is_copy_scalar, is_list_val) =
        canonicalize_val_type(&args[1])?;
    let mangled_name = format!("__std_Map_{mangle_v}");
    specs.entry(mangled_name.clone()).or_insert_with(|| MapSpec {
        mangled_name: mangled_name.clone(),
        stored_ty,
        param_ty,
        is_str_val,
        is_copy_scalar,
        is_list_val,
    });
    Ok(mangled_name)
}

fn rewrite_type_ann(
    ann: &mut TypeAnn,
    specs: &mut BTreeMap<String, MapSpec>,
    user_shadows_map: bool,
) -> Result<(), Diagnostic> {
    match &mut ann.kind {
        TypeRef::Generic { name, args } if name.name == "Map" && !user_shadows_map => {
            for a in args.iter_mut() {
                rewrite_type_ann(a, specs, user_shadows_map)?;
            }
            let mangled = register_map_spec(args, ann.span, specs)?;
            ann.kind = TypeRef::Record(Ident {
                name: mangled,
                span: name.span,
            });
            Ok(())
        }
        TypeRef::Generic { args, .. } | TypeRef::Tuple(args) => {
            for a in args.iter_mut() {
                rewrite_type_ann(a, specs, user_shadows_map)?;
            }
            Ok(())
        }
        TypeRef::Optional(inner) | TypeRef::ResultBang(inner) | TypeRef::Stream(inner) => {
            rewrite_type_ann(inner, specs, user_shadows_map)
        }
        TypeRef::Function { params, result } => {
            for p in params.iter_mut() {
                rewrite_type_ann(p, specs, user_shadows_map)?;
            }
            rewrite_type_ann(result, specs, user_shadows_map)
        }
        _ => Ok(()),
    }
}

struct Env<'a> {
    fns: &'a BTreeMap<String, (Vec<TypeAnn>, TypeAnn)>,
    records: &'a BTreeMap<String, Vec<(String, TypeAnn)>>,
    methods: &'a BTreeMap<(String, String), (Vec<TypeAnn>, TypeAnn)>,
    locals: Vec<BTreeMap<String, TypeAnn>>,
    cur_ret: Option<TypeAnn>,
    cur_self_ty: Option<String>,
    specs: &'a mut BTreeMap<String, MapSpec>,
    user_shadows_map: bool,
}

impl<'a> Env<'a> {
    fn push_scope(&mut self) {
        self.locals.push(BTreeMap::new());
    }
    fn pop_scope(&mut self) {
        self.locals.pop();
    }
    fn bind_local(&mut self, name: &str, ty: TypeAnn) {
        if let Some(top) = self.locals.last_mut() {
            top.insert(name.to_string(), ty);
        }
    }
    fn lookup_local(&self, name: &str) -> Option<&TypeAnn> {
        for scope in self.locals.iter().rev() {
            if let Some(t) = scope.get(name) {
                return Some(t);
            }
        }
        None
    }

    fn map_target_name(ty: &TypeAnn) -> Option<String> {
        match &ty.kind {
            TypeRef::Record(id) if id.name.starts_with("__std_Map_") => Some(id.name.clone()),
            _ => None,
        }
    }

    fn rewrite_block(&mut self, block: &mut Block) -> Result<(), Diagnostic> {
        self.push_scope();
        for stmt in &mut block.stmts {
            self.rewrite_stmt(stmt)?;
        }
        self.pop_scope();
        Ok(())
    }

    fn rewrite_stmt(&mut self, stmt: &mut Stmt) -> Result<(), Diagnostic> {
        match stmt {
            Stmt::ExprStmt { value, .. } => self.rewrite_expr(value, None),
            Stmt::Let {
                name, ann, value, ..
            } => {
                if let Some(a) = ann.as_mut() {
                    rewrite_type_ann(a, self.specs, self.user_shadows_map)?;
                }
                self.rewrite_expr(value, ann.as_ref())?;
                if let Some(a) = ann.as_ref() {
                    self.bind_local(&name.name, a.clone());
                } else if let Some(inferred) = self.infer_expr_ty(value) {
                    self.bind_local(&name.name, inferred);
                }
                Ok(())
            }
            Stmt::VarUninit { name, ann, .. } => {
                rewrite_type_ann(ann, self.specs, self.user_shadows_map)?;
                self.bind_local(&name.name, ann.clone());
                Ok(())
            }
            Stmt::Assign { target, value, .. } => {
                let expected = self.resolve_assign_target_ty(target);
                self.rewrite_expr(value, expected.as_ref())
            }
            Stmt::IndexAssign(ia) => {
                self.rewrite_expr(&mut ia.index, None)?;
                self.rewrite_expr(&mut ia.value, None)
            }
            Stmt::PlaceAssign(pa) => {
                for step in &mut pa.steps {
                    if let super::ast::PlaceStep::Index(ix) = step {
                        self.rewrite_expr(ix, None)?;
                    }
                }
                self.rewrite_expr(&mut pa.value, None)
            }
            Stmt::LetDestruct { value, .. } => self.rewrite_expr(value, None),
            Stmt::Hold { body, .. } => self.rewrite_block(body),
            Stmt::Return { value, .. } => {
                let ret = self.cur_ret.clone();
                self.rewrite_expr(value, ret.as_ref())
            }
            Stmt::If {
                cond, then, els, ..
            } => {
                self.rewrite_expr(cond, None)?;
                self.rewrite_block(then)?;
                if let Some(e) = els {
                    self.rewrite_block(e)?;
                }
                Ok(())
            }
            Stmt::While { cond, body, .. } => {
                self.rewrite_expr(cond, None)?;
                self.rewrite_block(body)
            }
            Stmt::Loop { body, .. } => self.rewrite_block(body),
            Stmt::ForIn { iter, body, .. } => {
                self.rewrite_expr(iter, None)?;
                self.rewrite_block(body)
            }
            Stmt::IsMatch { arms, .. } => {
                for arm in arms {
                    self.rewrite_block(&mut arm.body)?;
                }
                Ok(())
            }
            Stmt::AggIsMatch {
                scrutinee, arms, ..
            } => {
                self.rewrite_expr(scrutinee, None)?;
                for arm in arms {
                    match &mut arm.body {
                        AggArmBody::Block(b) => self.rewrite_block(b)?,
                        AggArmBody::Expr(e) => self.rewrite_expr(e, None)?,
                    }
                }
                Ok(())
            }
            Stmt::Try {
                body,
                catch,
                finally,
                ..
            } => {
                self.rewrite_block(body)?;
                if let Some(c) = catch {
                    self.rewrite_block(&mut c.body)?;
                }
                if let Some(f) = finally {
                    self.rewrite_block(f)?;
                }
                Ok(())
            }
            Stmt::With { expr, body, .. } => {
                self.rewrite_expr(expr, None)?;
                self.rewrite_block(body)
            }
            Stmt::Yield { value, .. } => self.rewrite_expr(value, None),
            Stmt::NestedFn { item } => {
                for p in &mut item.params {
                    rewrite_type_ann(&mut p.ty, self.specs, self.user_shadows_map)?;
                }
                rewrite_type_ann(&mut item.ret, self.specs, self.user_shadows_map)?;
                self.rewrite_block(&mut item.body)
            }
            Stmt::Break { .. }
            | Stmt::Continue { .. }
            | Stmt::HashIf { .. }
            | Stmt::HashFor { .. }
            | Stmt::HashIs { .. } => Ok(()),
        }
    }

    fn resolve_assign_target_ty(&self, target: &super::ast::AssignTarget) -> Option<TypeAnn> {
        let mut cur = if target.base.name == "self" {
            let self_ty = self.cur_self_ty.as_ref()?;
            TypeAnn {
                kind: TypeRef::Record(Ident {
                    name: self_ty.clone(),
                    span: target.base.span,
                }),
                span: target.base.span,
            }
        } else {
            self.lookup_local(&target.base.name)?.clone()
        };
        for seg in &target.path {
            let TypeRef::Record(rec_id) = &cur.kind else {
                return None;
            };
            let fields = self.records.get(&rec_id.name)?;
            let (_, fty) = fields.iter().find(|(n, _)| n == &seg.name)?;
            cur = fty.clone();
        }
        Some(cur)
    }

    fn infer_expr_ty(&self, expr: &Expr) -> Option<TypeAnn> {
        match &expr.kind {
            ExprKind::Var(id) => self.lookup_local(&id.name).cloned(),
            ExprKind::CtorNamed { ty, .. } => Some(TypeAnn {
                kind: TypeRef::Record(ty.clone()),
                span: expr.span,
            }),
            ExprKind::Call { callee, .. } => self.fns.get(&callee.name).map(|(_, r)| r.clone()),
            ExprKind::MethodCall { recv, name, .. } => {
                if let ExprKind::Var(id) = &recv.kind {
                    if id.name.starts_with("__std_Map_") && name.name == "new" {
                        return Some(TypeAnn {
                            kind: TypeRef::Record(id.clone()),
                            span: expr.span,
                        });
                    }
                }
                let rty = self.infer_expr_ty(recv)?;
                if let TypeRef::Record(id) = &rty.kind {
                    if let Some((_, ret)) = self.methods.get(&(id.name.clone(), name.name.clone()))
                    {
                        return Some(ret.clone());
                    }
                }
                None
            }
            _ => None,
        }
    }

    fn rewrite_expr(&mut self, expr: &mut Expr, expected: Option<&TypeAnn>) -> Result<(), Diagnostic> {
        // Handle `Map<K, V>.new()`
        if let ExprKind::MethodCall {
            recv, name, args, ..
        } = &mut expr.kind
        {
            if name.name == "new" && args.is_empty() && !self.user_shadows_map {
                if let ExprKind::GenericType {
                    name: gname,
                    args: targs,
                } = &mut recv.kind
                {
                    if gname.name == "Map" {
                        for a in targs.iter_mut() {
                            rewrite_type_ann(a, self.specs, self.user_shadows_map)?;
                        }
                        let mangled = register_map_spec(targs, recv.span, self.specs)?;
                        recv.kind = TypeRef::Record(Ident {
                            name: mangled.clone(),
                            span: gname.span,
                        })
                        .into_var_expr(gname.span);
                        return Ok(());
                    }
                }
                if let ExprKind::Var(id) = &mut recv.kind {
                    if id.name == "Map" {
                        let Some(mangled) = expected.and_then(Self::map_target_name) else {
                            return Err(Diagnostic::new(
                                Stage::Bind,
                                "source.map-type-inference",
                                "cannot infer Map value type for `Map.new()`; add an explicit type annotation like `var m Map<str, str> = Map.new()`",
                                expr.span,
                            ));
                        };
                        id.name = mangled;
                        return Ok(());
                    }
                }
            }
        }

        match &mut expr.kind {
            ExprKind::TupleLit(items) => {
                let exp_elems = match expected.map(|t| &t.kind) {
                    Some(TypeRef::Tuple(es)) => Some(es.as_slice()),
                    _ => None,
                };
                for (i, item) in items.iter_mut().enumerate() {
                    self.rewrite_expr(item, exp_elems.and_then(|es| es.get(i)))?;
                }
                Ok(())
            }
            ExprKind::ArrayLit(items) => {
                for item in items {
                    self.rewrite_expr(item, None)?;
                }
                Ok(())
            }
            ExprKind::ArrayConditionalElem { cond, value } => {
                self.rewrite_expr(cond, None)?;
                self.rewrite_expr(value, None)
            }
            ExprKind::Index { base, index } => {
                self.rewrite_expr(base, None)?;
                self.rewrite_expr(index, None)
            }
            ExprKind::PySlice { base, bounds } => {
                self.rewrite_expr(base, None)?;
                for b in bounds.iter_mut().flatten() {
                    self.rewrite_expr(b, None)?;
                }
                Ok(())
            }
            ExprKind::ObjectLit { fields } => {
                for f in fields {
                    self.rewrite_expr(&mut f.value, None)?;
                }
                Ok(())
            }
            ExprKind::TextDisplay(inner)
            | ExprKind::Await(inner)
            | ExprKind::Go(inner)
            | ExprKind::Unary { operand: inner, .. }
            | ExprKind::HashExpr { expr: inner }
            | ExprKind::Propagate { inner } => self.rewrite_expr(inner, None),
            ExprKind::UnwrapOr { inner, fallback } => {
                self.rewrite_expr(inner, None)?;
                self.rewrite_expr(fallback, expected)
            }
            ExprKind::Range { start, end, .. } => {
                self.rewrite_expr(start, None)?;
                self.rewrite_expr(end, None)
            }
            ExprKind::If {
                cond,
                then,
                else_chain,
                els,
                ..
            } => {
                self.rewrite_expr(cond, None)?;
                self.rewrite_expr(then, expected)?;
                for (c, v) in else_chain {
                    self.rewrite_expr(c, None)?;
                    self.rewrite_expr(v, expected)?;
                }
                if let Some(e) = els {
                    self.rewrite_expr(e, expected)?;
                }
                Ok(())
            }
            ExprKind::Method { recv, args, .. } => {
                self.rewrite_expr(recv, None)?;
                for a in args {
                    self.rewrite_expr(arg_expr_mut(a), None)?;
                }
                Ok(())
            }
            ExprKind::Call { callee, args } => {
                if callee.name == "Some" && args.len() == 1 {
                    let inner_exp = match expected.map(|t| &t.kind) {
                        Some(TypeRef::Optional(inner)) => Some(inner.as_ref()),
                        _ => None,
                    };
                    return self.rewrite_expr(arg_expr_mut(&mut args[0]), inner_exp);
                }
                let param_tys: Vec<TypeAnn> = if let Some((ps, _)) = self.fns.get(&callee.name) {
                    ps.clone()
                } else if let Some(fields) = self.records.get(&callee.name) {
                    fields.iter().map(|(_, ty)| ty.clone()).collect()
                } else {
                    Vec::new()
                };
                for (i, a) in args.iter_mut().enumerate() {
                    self.rewrite_expr(arg_expr_mut(a), param_tys.get(i))?;
                }
                Ok(())
            }
            ExprKind::ConstCall {
                types,
                args,
                ..
            } => {
                for t in types {
                    rewrite_type_ann(t, self.specs, self.user_shadows_map)?;
                }
                for a in args {
                    self.rewrite_expr(arg_expr_mut(a), None)?;
                }
                Ok(())
            }
            ExprKind::CallValue { callee, args } => {
                self.rewrite_expr(callee, None)?;
                for a in args {
                    self.rewrite_expr(arg_expr_mut(a), None)?;
                }
                Ok(())
            }
            ExprKind::Binary { lhs, rhs, .. } => {
                self.rewrite_expr(lhs, None)?;
                self.rewrite_expr(rhs, None)
            }
            ExprKind::CtorNamed { ty, args, fields } => {
                for a in args {
                    rewrite_type_ann(a, self.specs, self.user_shadows_map)?;
                }
                let rec_fields = self.records.get(&ty.name).cloned();
                for f in fields {
                    let f_exp = rec_fields
                        .as_ref()
                        .and_then(|fs| fs.iter().find(|(n, _)| n == &f.name.name))
                        .map(|(_, t)| t);
                    self.rewrite_expr(&mut f.value, f_exp)?;
                }
                Ok(())
            }
            ExprKind::Field { base, .. } => self.rewrite_expr(base, None),
            ExprKind::MethodCall {
                recv,
                name,
                args,
                instance,
            } => {
                self.rewrite_expr(recv, None)?;
                if let Some(inst) = instance {
                    for t in &mut inst.types {
                        rewrite_type_ann(t, self.specs, self.user_shadows_map)?;
                    }
                }
                let recv_ty = self.infer_expr_ty(recv);
                let param_tys = match recv_ty.as_ref().map(|t| &t.kind) {
                    Some(TypeRef::Record(id)) => self
                        .methods
                        .get(&(id.name.clone(), name.name.clone()))
                        .map(|(ps, _)| ps.clone())
                        .unwrap_or_default(),
                    _ => Vec::new(),
                };
                for (i, a) in args.iter_mut().enumerate() {
                    self.rewrite_expr(arg_expr_mut(a), param_tys.get(i))?;
                }
                Ok(())
            }
            ExprKind::GenericType { name, args } => {
                for a in args.iter_mut() {
                    rewrite_type_ann(a, self.specs, self.user_shadows_map)?;
                }
                if name.name == "Map" && !self.user_shadows_map {
                    let _ = register_map_spec(args, expr.span, self.specs)?;
                }
                Ok(())
            }
            ExprKind::Closure {
                params,
                result,
                body,
                ..
            } => {
                for p in params.iter_mut() {
                    rewrite_type_ann(&mut p.ty, self.specs, self.user_shadows_map)?;
                }
                if let Some(r) = result.as_mut() {
                    rewrite_type_ann(r, self.specs, self.user_shadows_map)?;
                }
                self.push_scope();
                for p in params {
                    self.bind_local(&p.name.name, p.ty.clone());
                }
                match body.as_mut() {
                    ClosureBody::Expr(e) => self.rewrite_expr(e, result.as_ref())?,
                    ClosureBody::Block(b) => {
                        for s in &mut b.stmts {
                            self.rewrite_stmt(s)?;
                        }
                    }
                }
                self.pop_scope();
                Ok(())
            }
            ExprKind::IsExpr { scrutinee, arms } => {
                self.rewrite_expr(scrutinee, None)?;
                for arm in arms {
                    match &mut arm.body {
                        AggArmBody::Block(b) => self.rewrite_block(b)?,
                        AggArmBody::Expr(e) => self.rewrite_expr(e, expected)?,
                    }
                }
                Ok(())
            }
            ExprKind::GridLit { rows, .. } => {
                for row in rows {
                    for e in row {
                        self.rewrite_expr(e, None)?;
                    }
                }
                Ok(())
            }
            ExprKind::IntLit(_)
            | ExprKind::NilLit
            | ExprKind::TypedLit { .. }
            | ExprKind::BoolLit(_)
            | ExprKind::Var(_)
            | ExprKind::StrLit(_)
            | ExprKind::CharLit(_)
            | ExprKind::TypeWordArg(_)
            | ExprKind::ViewArg { .. }
            | ExprKind::MutArg { .. } => Ok(()),
        }
    }
}

trait IntoVarExpr {
    fn into_var_expr(self, span: Span) -> ExprKind;
}

impl IntoVarExpr for TypeRef {
    fn into_var_expr(self, span: Span) -> ExprKind {
        match self {
            TypeRef::Record(id) => ExprKind::Var(Ident {
                name: id.name,
                span,
            }),
            _ => unreachable!(),
        }
    }
}

fn generate_map_record_source(spec: &MapSpec) -> String {
    let name = &spec.mangled_name;
    let stored = &spec.stored_ty;
    let param = &spec.param_ty;
    let store_expr = if spec.is_str_val {
        "v.to(Str)"
    } else if spec.is_copy_scalar {
        "v"
    } else if spec.is_list_val {
        "__nv.move"
    } else {
        "v.move"
    };
    let forward_v = if spec.is_str_val || spec.is_copy_scalar || spec.is_list_val {
        "v"
    } else {
        "v.move"
    };
    let default_expr = if spec.is_str_val {
        "fallback.to(Str)"
    } else if spec.is_copy_scalar {
        "fallback"
    } else {
        "fallback.clone()"
    };
    let clone_v_prelude = if spec.is_list_val {
        "        var __nv List<Str> = List<Str>.new()\n        var __m = 0\n        for __m < v.len() {\n            __nv.push(v.get(__m).clone())\n            __m = __m + 1\n        }\n"
    } else {
        ""
    };
    let read_expr = if spec.is_copy_scalar {
        ".vals.get(__i)"
    } else {
        ".vals.get(__i).clone()"
    };
    let (get_body, get_or_body) = if spec.is_list_val {
        (
            "        if __i < 0 { return None }\n        var __xs List<Str> = List<Str>.new()\n        var __m = 0\n        for __m < .vals.get(__i).len() {\n            __xs.push(.vals.get(__i).get(__m).clone())\n            __m = __m + 1\n        }\n        return Some(__xs)".to_string(),
            "        if __i < 0 {\n            var __fb List<Str> = List<Str>.new()\n            var __fm = 0\n            for __fm < fallback.len() {\n                __fb.push(fallback.get(__fm).clone())\n                __fm = __fm + 1\n            }\n            return __fb\n        }\n        var __xs List<Str> = List<Str>.new()\n        var __m = 0\n        for __m < .vals.get(__i).len() {\n            __xs.push(.vals.get(__i).get(__m).clone())\n            __m = __m + 1\n        }\n        return __xs".to_string(),
        )
    } else if !spec.is_str_val && !spec.is_copy_scalar {
        (
            format!(
                "        if __i < 0 {{ return None }}\n        let __out {stored} = {read_expr}\n        return Some(__out)"
            ),
            format!(
                "        if __i < 0 {{ return {default_expr} }}\n        let __out {stored} = {read_expr}\n        return __out"
            ),
        )
    } else {
        (
            format!("        if __i < 0 {{ return None }}\n        return Some({read_expr})"),
            format!("        if __i < 0 {{ return {default_expr} }}\n        return {read_expr}"),
        )
    };
    format!(
        r#"type {name} {{
    keys List<Str>
    vals List<{stored}>

    static fn new() {name} {{
        return {name} {{ keys: List<Str>.new(), vals: List<{stored}>.new() }}
    }}

    mut fn set(k str, v {param}) void {{
{clone_v_prelude}        let __k Str = k.to(Str)
        var __i = -1
        var __n = 0
        for __n < .keys.len() {{
            if __i < 0 {{
                if .keys.get(__n) == __k {{ __i = __n }}
            }}
            __n = __n + 1
        }}
        if __i >= 0 {{
            .vals.set(__i, {store_expr})
        }} else {{
            .keys.push(__k.move)
            .vals.push({store_expr})
        }}
    }}

    mut fn insert(k str, v {param}) void {{
        self.set(k, {forward_v})
    }}

    fn get(k str) ?{stored} {{
        let __k Str = k.to(Str)
        var __i = -1
        var __n = 0
        for __n < .keys.len() {{
            if __i < 0 {{
                if .keys.get(__n) == __k {{ __i = __n }}
            }}
            __n = __n + 1
        }}
{get_body}
    }}

    fn get_or(k str, fallback {param}) {stored} {{
        let __k Str = k.to(Str)
        var __i = -1
        var __n = 0
        for __n < .keys.len() {{
            if __i < 0 {{
                if .keys.get(__n) == __k {{ __i = __n }}
            }}
            __n = __n + 1
        }}
{get_or_body}
    }}

    fn contains(k str) bool {{
        let __k Str = k.to(Str)
        var __i = -1
        var __n = 0
        for __n < .keys.len() {{
            if __i < 0 {{
                if .keys.get(__n) == __k {{ __i = __n }}
            }}
            __n = __n + 1
        }}
        return __i >= 0
    }}

    mut fn remove(k str) bool {{
        let __k Str = k.to(Str)
        var __i = -1
        var __n = 0
        for __n < .keys.len() {{
            if __i < 0 {{
                if .keys.get(__n) == __k {{ __i = __n }}
            }}
            __n = __n + 1
        }}
        if __i < 0 {{ return false }}
        .keys.remove(__i)
        .vals.remove(__i)
        return true
    }}

    mut fn clear() void {{
        .keys.clear()
        .vals.clear()
    }}

    fn len() int {{
        return .keys.len()
    }}

    fn size() int {{
        return .keys.len()
    }}

    fn keys() List<Str> {{
        var out = List<Str>.new()
        var __n = 0
        for __n < .keys.len() {{
            out.push(.keys.get(__n).clone())
            __n = __n + 1
        }}
        return out
    }}
}}
"#
    )
}

/// Synthesizes concrete `__std_Map_<V>` records for all `Map<str, V>` uses in
/// `program`, returning `(synthesized_type_names, generated_source)`.
pub fn synthesize_package_maps(
    program: &mut Program,
    source_base: usize,
) -> Result<(Vec<String>, String), Vec<Diagnostic>> {
    let user_shadows_map = program.items.iter().any(|item| match item {
        Item::Type(t) => t.name.name == "Map" || t.name.name.ends_with("_Map"),
        Item::Enum(e) => e.name.name == "Map" || e.name.name.ends_with("_Map"),
        _ => false,
    });

    let mut specs: BTreeMap<String, MapSpec> = BTreeMap::new();
    let mut diags = Vec::new();

    // Pass 1: Rewrite all `Map<K, V>` type annotations in items.
    for item in &mut program.items {
        match item {
            Item::Type(t) => {
                for f in &mut t.fields {
                    if let Err(d) = rewrite_type_ann(&mut f.ty, &mut specs, user_shadows_map) {
                        diags.push(d);
                    }
                }
                for m in &mut t.methods {
                    for p in &mut m.params {
                        if let Err(d) = rewrite_type_ann(&mut p.ty, &mut specs, user_shadows_map) {
                            diags.push(d);
                        }
                    }
                    if let Err(d) = rewrite_type_ann(&mut m.ret, &mut specs, user_shadows_map) {
                        diags.push(d);
                    }
                }
            }
            Item::Fn(f) => {
                for p in &mut f.params {
                    if let Err(d) = rewrite_type_ann(&mut p.ty, &mut specs, user_shadows_map) {
                        diags.push(d);
                    }
                }
                if let Err(d) = rewrite_type_ann(&mut f.ret, &mut specs, user_shadows_map) {
                    diags.push(d);
                }
            }
            Item::Const(c) => {
                if let Err(d) = rewrite_type_ann(&mut c.ty, &mut specs, user_shadows_map) {
                    diags.push(d);
                }
            }
            Item::Store(s) => {
                if let Err(d) = rewrite_type_ann(&mut s.ty, &mut specs, user_shadows_map) {
                    diags.push(d);
                }
            }
            Item::Enum(e) => {
                for arm in &mut e.arms {
                    if let Some(p) = arm.payload.as_mut() {
                        if let Err(d) = rewrite_type_ann(p, &mut specs, user_shadows_map) {
                            diags.push(d);
                        }
                    }
                    for (_, fty) in &mut arm.fields {
                        if let Err(d) = rewrite_type_ann(fty, &mut specs, user_shadows_map) {
                            diags.push(d);
                        }
                    }
                }
                for m in &mut e.methods {
                    for p in &mut m.params {
                        if let Err(d) = rewrite_type_ann(&mut p.ty, &mut specs, user_shadows_map) {
                            diags.push(d);
                        }
                    }
                    if let Err(d) = rewrite_type_ann(&mut m.ret, &mut specs, user_shadows_map) {
                        diags.push(d);
                    }
                }
            }
            _ => {}
        }
    }
    if !diags.is_empty() {
        return Err(diags);
    }

    // Build signature tables after type annotations are rewritten.
    let mut fns: BTreeMap<String, (Vec<TypeAnn>, TypeAnn)> = BTreeMap::new();
    let mut records: BTreeMap<String, Vec<(String, TypeAnn)>> = BTreeMap::new();
    let mut methods: BTreeMap<(String, String), (Vec<TypeAnn>, TypeAnn)> = BTreeMap::new();
    for item in &program.items {
        match item {
            Item::Fn(f) => {
                fns.insert(
                    f.name.name.clone(),
                    (f.params.iter().map(|p| p.ty.clone()).collect(), f.ret.clone()),
                );
            }
            Item::Type(t) => {
                records.insert(
                    t.name.name.clone(),
                    t.fields
                        .iter()
                        .map(|f| (f.name.name.clone(), f.ty.clone()))
                        .collect(),
                );
                for m in &t.methods {
                    methods.insert(
                        (t.name.name.clone(), m.name.name.clone()),
                        (m.params.iter().map(|p| p.ty.clone()).collect(), m.ret.clone()),
                    );
                }
            }
            _ => {}
        }
    }

    // Pass 2: Rewrite bodies (`Map.new()`, `Map<K, V>.new()`, nested `let` annotations).
    let items = std::mem::take(&mut program.items);
    let mut new_items = Vec::with_capacity(items.len());
    for mut item in items {
        match &mut item {
            Item::Fn(f) => {
                let mut env = Env {
                    fns: &fns,
                    records: &records,
                    methods: &methods,
                    locals: vec![BTreeMap::new()],
                    cur_ret: Some(f.ret.clone()),
                    cur_self_ty: None,
                    specs: &mut specs,
                    user_shadows_map,
                };
                for p in &f.params {
                    env.bind_local(&p.name.name, p.ty.clone());
                }
                if let Err(d) = env.rewrite_block(&mut f.body) {
                    diags.push(d);
                }
            }
            Item::Type(t) => {
                let tname = t.name.name.clone();
                for m in &mut t.methods {
                    let mut env = Env {
                        fns: &fns,
                        records: &records,
                        methods: &methods,
                        locals: vec![BTreeMap::new()],
                        cur_ret: Some(m.ret.clone()),
                        cur_self_ty: Some(tname.clone()),
                        specs: &mut specs,
                        user_shadows_map,
                    };
                    for p in &m.params {
                        env.bind_local(&p.name.name, p.ty.clone());
                    }
                    if let Err(d) = env.rewrite_block(&mut m.body) {
                        diags.push(d);
                    }
                }
            }
            Item::Const(c) => {
                let mut env = Env {
                    fns: &fns,
                    records: &records,
                    methods: &methods,
                    locals: vec![BTreeMap::new()],
                    cur_ret: None,
                    cur_self_ty: None,
                    specs: &mut specs,
                    user_shadows_map,
                };
                if let Err(d) = env.rewrite_expr(&mut c.value, Some(&c.ty)) {
                    diags.push(d);
                }
            }
            Item::Store(s) => {
                let mut env = Env {
                    fns: &fns,
                    records: &records,
                    methods: &methods,
                    locals: vec![BTreeMap::new()],
                    cur_ret: None,
                    cur_self_ty: None,
                    specs: &mut specs,
                    user_shadows_map,
                };
                if let Err(d) = env.rewrite_expr(&mut s.value, Some(&s.ty)) {
                    diags.push(d);
                }
            }
            _ => {}
        }
        new_items.push(item);
    }
    program.items = new_items;
    if !diags.is_empty() {
        return Err(diags);
    }

    if specs.is_empty() {
        return Ok((Vec::new(), String::new()));
    }

    let mut generated = String::new();
    let mut names = Vec::new();
    for (name, spec) in &specs {
        names.push(name.clone());
        generated.push_str(&generate_map_record_source(spec));
        generated.push('\n');
    }

    let parsed = super::cst::parse_packages_front_auto(
        &generated,
        super::cst::FrontBudget::WORK_OWNED_64MIB,
    )?;
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for item in &parsed.program.items {
        if let Item::Type(mut record) = item.clone() {
            if seen.insert(record.name.name.clone()) {
                super::cst::shift_type_item(&mut record, source_base);
                program.items.push(Item::Type(record));
            }
        }
    }
    Ok((names, generated))
}
