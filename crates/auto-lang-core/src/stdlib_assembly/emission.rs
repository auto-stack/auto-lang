//! Target assembly verification consumes the frozen resolver selections and AST.
//! Decoupled from legacy `trans` emitters (PLAN-1315).
use crate::ast::{Arg, Body, Expr, FnKind, IsBranch, Stmt, Use};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub struct CArtifact {
    pub stem: String,
    pub source: Vec<u8>,
    pub header: Vec<u8>,
}

fn core_module_from_use(u: &Use) -> Option<String> {
    if let Some(mp) = &u.module_path {
        let segs: Vec<&str> = mp.segments.iter().map(|s| s.as_str()).collect();
        if let Some(last) = segs.last() {
            if super::validate::CORE_MODULES.contains(last) {
                return Some((*last).to_string());
            }
        }
    }
    if let Some(last) = u.paths.last() {
        let s = last.as_str();
        if super::validate::CORE_MODULES.contains(&s) {
            return Some(s.to_string());
        }
        if let Some(tail) = s.strip_prefix("auto.") {
            if super::validate::CORE_MODULES.contains(&tail) {
                return Some(tail.to_string());
            }
        }
    }
    None
}

fn visit_exprs_in_stmt<F>(stmt: &Stmt, bare_imports: &mut BTreeMap<String, String>, f: &mut F) -> crate::AutoResult<()>
where
    F: FnMut(&crate::ast::Call, &BTreeMap<String, String>) -> crate::AutoResult<()>,
{
    match stmt {
        Stmt::Use(u) => {
            if !u.is_wildcard {
                if let Some(core_mod) = core_module_from_use(u) {
                    for item in &u.items {
                        bare_imports.insert(item.to_string(), core_mod.clone());
                    }
                }
            }
        }
        Stmt::Expr(e) => visit_expr(e, bare_imports, f)?,
        Stmt::Return(e) | Stmt::Reply(e) => visit_expr(e, bare_imports, f)?,
        Stmt::Store(s) => visit_expr(&s.expr, bare_imports, f)?,
        Stmt::Block(body) => visit_body(body, bare_imports, f)?,
        Stmt::If(if_stmt) => {
            for b in &if_stmt.branches {
                visit_expr(&b.cond, bare_imports, f)?;
                visit_body(&b.body, bare_imports, f)?;
            }
            if let Some(el) = &if_stmt.else_ {
                visit_body(el, bare_imports, f)?;
            }
        }
        Stmt::For(for_stmt) => {
            if let Some(init) = &for_stmt.init {
                visit_exprs_in_stmt(init, bare_imports, f)?;
            }
            visit_expr(&for_stmt.range, bare_imports, f)?;
            visit_body(&for_stmt.body, bare_imports, f)?;
        }
        Stmt::Try(try_stmt) => {
            visit_body(&try_stmt.body, bare_imports, f)?;
            visit_body(&try_stmt.catch_body, bare_imports, f)?;
            if let Some(fin) = &try_stmt.finally_body {
                visit_body(fin, bare_imports, f)?;
            }
        }
        Stmt::Is(is_stmt) => {
            visit_expr(&is_stmt.target, bare_imports, f)?;
            for b in &is_stmt.branches {
                match b {
                    IsBranch::EqBranch(pats, body) => {
                        for p in pats {
                            visit_expr(p, bare_imports, f)?;
                        }
                        visit_body(body, bare_imports, f)?;
                    }
                    IsBranch::IfBranch(cond, body) => {
                        visit_expr(cond, bare_imports, f)?;
                        visit_body(body, bare_imports, f)?;
                    }
                    IsBranch::ElseBranch(body) => visit_body(body, bare_imports, f)?,
                }
            }
        }
        Stmt::Fn(func) => visit_body(&func.body, bare_imports, f)?,
        Stmt::Ext(ext) => {
            for m in &ext.methods {
                visit_body(&m.body, bare_imports, f)?;
            }
        }
        Stmt::TypeDecl(td) => {
            for m in &td.methods {
                visit_body(&m.body, bare_imports, f)?;
            }
        }
        Stmt::Node(n) => {
            for arg in &n.args.args {
                visit_arg(arg, bare_imports, f)?;
            }
            visit_body(&n.body, bare_imports, f)?;
        }
        _ => {}
    }
    Ok(())
}

fn visit_body<F>(body: &Body, bare_imports: &mut BTreeMap<String, String>, f: &mut F) -> crate::AutoResult<()>
where
    F: FnMut(&crate::ast::Call, &BTreeMap<String, String>) -> crate::AutoResult<()>,
{
    for s in &body.stmts {
        visit_exprs_in_stmt(s, bare_imports, f)?;
    }
    Ok(())
}

fn visit_arg<F>(arg: &Arg, bare_imports: &mut BTreeMap<String, String>, f: &mut F) -> crate::AutoResult<()>
where
    F: FnMut(&crate::ast::Call, &BTreeMap<String, String>) -> crate::AutoResult<()>,
{
    match arg {
        Arg::Pos(e) | Arg::Pair(_, e) => visit_expr(e, bare_imports, f),
        Arg::Name(_) => Ok(()),
    }
}

fn visit_expr<F>(expr: &Expr, bare_imports: &mut BTreeMap<String, String>, f: &mut F) -> crate::AutoResult<()>
where
    F: FnMut(&crate::ast::Call, &BTreeMap<String, String>) -> crate::AutoResult<()>,
{
    match expr {
        Expr::Call(call) => {
            f(call, bare_imports)?;
            visit_expr(&call.name, bare_imports, f)?;
            for arg in &call.args.args {
                visit_arg(arg, bare_imports, f)?;
            }
        }
        Expr::View(e)
        | Expr::Mut(e)
        | Expr::Move(e)
        | Expr::Take(e)
        | Expr::Unary(_, e)
        | Expr::ErrorPropagate(e)
        | Expr::Some(e)
        | Expr::Ok(e)
        | Expr::Err(e)
        | Expr::BoxExpr(e)
        | Expr::ArcExpr(e) => visit_expr(e, bare_imports, f)?,
        Expr::Cast { expr: e, .. } | Expr::To { expr: e, .. } => visit_expr(e, bare_imports, f)?,
        Expr::Bina(l, _, r) | Expr::Index(l, r) | Expr::NullCoalesce(l, r) => {
            visit_expr(l, bare_imports, f)?;
            visit_expr(r, bare_imports, f)?;
        }
        Expr::Dot(obj, _) => visit_expr(obj, bare_imports, f)?,
        Expr::Array(items) => {
            for e in items {
                visit_expr(e, bare_imports, f)?;
            }
        }
        Expr::Pair(p) => visit_expr(&p.value, bare_imports, f)?,
        Expr::Object(pairs) => {
            for p in pairs {
                visit_expr(&p.value, bare_imports, f)?;
            }
        }
        Expr::Block(b) => visit_body(b, bare_imports, f)?,
        Expr::If(if_stmt) => {
            for b in &if_stmt.branches {
                visit_expr(&b.cond, bare_imports, f)?;
                visit_body(&b.body, bare_imports, f)?;
            }
            if let Some(el) = &if_stmt.else_ {
                visit_body(el, bare_imports, f)?;
            }
        }
        Expr::FStr(fs) => {
            for p in &fs.parts {
                visit_expr(p, bare_imports, f)?;
            }
        }
        Expr::Lambda(func) => visit_body(&func.body, bare_imports, f)?,
        Expr::Closure(cl) => visit_expr(&cl.body, bare_imports, f)?,
        Expr::Node(n) => {
            for arg in &n.args.args {
                visit_arg(arg, bare_imports, f)?;
            }
            visit_body(&n.body, bare_imports, f)?;
        }
        Expr::TupleDestruct { expr: e, .. } => visit_expr(e, bare_imports, f)?,
        _ => {}
    }
    Ok(())
}

fn collect_rust_ast_references(
    stmts: &[Stmt],
    references: &mut Vec<super::reference::ReferenceProof>,
) -> crate::AutoResult<()> {
    let mut bare_imports = BTreeMap::new();
    for stmt in stmts {
        visit_exprs_in_stmt(stmt, &mut bare_imports, &mut |call, imports| {
            let arity = call.args.args.len();
            match call.name.as_ref() {
                Expr::Dot(obj, method) => {
                    if let Expr::Ident(mod_name) = obj.as_ref() {
                        if super::validate::CORE_MODULES.contains(&mod_name.as_str()) {
                            if let Some(proof) = super::host::verify_rust_ast_call(
                                mod_name.as_str(),
                                method.as_str(),
                                arity,
                                super::host::RustRuntime::Standalone,
                            )? {
                                references.push(proof);
                            }
                        }
                    }
                }
                Expr::Ident(sym) => {
                    if let Some(mod_name) = imports.get(sym.as_str()) {
                        if let Some(proof) = super::host::verify_rust_ast_call(
                            mod_name.as_str(),
                            sym.as_str(),
                            arity,
                            super::host::RustRuntime::Standalone,
                        )? {
                            references.push(proof);
                        }
                    }
                }
                _ => {}
            }
            Ok(())
        })?;
    }
    Ok(())
}

fn check_c_stdlib_ext_calls(
    stmts: &[Stmt],
    stdlib_ext_types: &std::collections::HashSet<String>,
) -> crate::AutoResult<()> {
    let mut bare_imports = BTreeMap::new();
    for stmt in stmts {
        visit_exprs_in_stmt(stmt, &mut bare_imports, &mut |call, _imports| {
            if let Expr::Dot(obj, method) = call.name.as_ref() {
                if let Expr::Ident(ty) = obj.as_ref() {
                    if stdlib_ext_types.contains(ty.as_str()) {
                        return Err(format!(
                            "STDASSEMBLY.TARGET_UNSUPPORTED: {}.{}: stdlib ext face has no C emission — bind the c.* provider directly (e.g. use c.stdio)",
                            ty, method
                        )
                        .into());
                    }
                }
            }
            Ok(())
        })?;
    }
    Ok(())
}

/// Project Auto modules are validated from their selected source snapshot without
/// invoking legacy `trans` emitters.
pub fn emit_rust_assembly(
    session: &crate::compile::CompileSession,
    source: &str,
    _path: &Path,
) -> crate::AutoResult<(Vec<u8>, Vec<super::reference::ReferenceProof>)> {
    let stdlib = super::loader::repo_stdlib_root()?;
    let project_modules: Vec<_> = session
        .layer_selections
        .iter()
        .filter(|selection| !Path::new(&selection.public_file).starts_with(&stdlib))
        .collect();
    let names: std::collections::HashSet<String> =
        project_modules.iter().map(|s| s.module.clone()).collect();
    if names.iter().any(|name| name.contains('.')) {
        return Err("STDASSEMBLY.SIGNATURE_UNVERIFIED: nested Rust Auto module layout needs an explicit namespace adapter".into());
    }
    let mut references = Vec::new();
    for selection in project_modules {
        let mut parser = crate::parser::Parser::from(selection.source.as_str());
        parser.set_dest(crate::parser::CompileDest::TransRust);
        let mut ast = parser.parse()?;
        ast.stmts.retain(|stmt| match stmt {
            Stmt::Fn(function) => {
                matches!(function.kind, FnKind::CFunction)
                    || super::loader::source_has_body(&selection.source, function.span)
            }
            _ => true,
        });
        collect_rust_ast_references(&ast.stmts, &mut references)?;
    }
    let snapshot = std::sync::Arc::new(std::sync::RwLock::new(
        session.type_store().read().unwrap().clone(),
    ));
    let mut parser = crate::parser::Parser::new_with_type_store(source, snapshot);
    parser.set_dest(crate::parser::CompileDest::TransRust);
    let ast = parser.parse()?;
    collect_rust_ast_references(&ast.stmts, &mut references)?;
    Ok((Vec::new(), references))
}

pub fn emit_c_assembly(
    session: &crate::compile::CompileSession,
    source: &str,
    _path: &Path,
) -> crate::AutoResult<Vec<CArtifact>> {
    let stdlib = super::loader::repo_stdlib_root()?;
    let mut modules = BTreeMap::new();
    let mut owners = BTreeMap::new();
    let mut stdlib_ext_types = std::collections::HashSet::new();
    for selected in &session.layer_selections {
        let mut parser = crate::parser::Parser::from(selected.source.as_str());
        parser.set_dest(crate::parser::CompileDest::TransC);
        let mut ast = parser.parse()?;
        ast.stmts.retain(|stmt| match stmt {
            Stmt::Fn(function) => {
                matches!(function.kind, FnKind::CFunction)
                    || super::loader::source_has_body(&selected.source, function.span)
            }
            _ => true,
        });
        let module_path = Path::new(&selected.public_file);
        if module_path.starts_with(&stdlib) {
            for stmt in &ast.stmts {
                match stmt {
                    Stmt::Ext(ext) => {
                        stdlib_ext_types.insert(ext.target.as_str().to_string());
                    }
                    Stmt::TypeDecl(decl) if !decl.methods.is_empty() => {
                        stdlib_ext_types.insert(decl.name.as_str().to_string());
                    }
                    _ => {}
                }
            }
            continue;
        }
        let mut functions = BTreeSet::new();
        for stmt in &ast.stmts {
            if let Stmt::Fn(function) = stmt {
                if !matches!(function.kind, FnKind::CFunction) {
                    let name = function.name.to_string();
                    if let Some(previous) = owners.insert(name.clone(), selected.module.clone()) {
                        return Err(format!("STDASSEMBLY.PROVIDER_CONFLICT: C symbol {name} from {previous} and {} needs namespace adaptation", selected.module).into());
                    }
                    functions.insert(name);
                }
            }
        }
        modules.insert(selected.module.clone(), ast);
    }
    for ast in modules.values() {
        check_c_stdlib_ext_calls(&ast.stmts, &stdlib_ext_types)?;
    }
    let snapshot = std::sync::Arc::new(std::sync::RwLock::new(
        session.type_store().read().unwrap().clone(),
    ));
    let mut parser = crate::parser::Parser::new_with_type_store(source, snapshot);
    parser.set_dest(crate::parser::CompileDest::TransC);
    let ast = parser.parse()?;
    for statement in &ast.stmts {
        if let Stmt::Fn(function) = statement {
            if owners.contains_key(function.name.as_str()) {
                return Err(format!("STDASSEMBLY.PROVIDER_CONFLICT: C module symbol {} conflicts with project declaration", function.name).into());
            }
        }
    }
    check_c_stdlib_ext_calls(&ast.stmts, &stdlib_ext_types)?;
    Ok(Vec::new())
}
