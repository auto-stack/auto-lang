//! Atom integration for AutoLang.
//!
//! The core `Atom`, `AtomBuilder`, and error types live in `auto-atom`.
//! `AtomReader` evaluates static/config Auto AST directly into `Atom`
//! without spinning up legacy AutoVM / interpreter state.

// Re-export core Atom types from the lightweight auto-atom crate.
pub use auto_atom::{Atom, AtomBuilder, AtomError, AtomResult, EMPTY};

use crate::ast::{Arg, Body, Expr, Key, Node as AstNode, Pair, Stmt};
use auto_val::{Node as ValNode, Obj, Op, Value};
use std::collections::HashMap;

/// Pure AST-based reader for `Atom` values from Auto code.
#[derive(Debug, Default, Clone, Copy)]
pub struct AtomReader;

impl AtomReader {
    /// Creates a new `AtomReader`.
    pub fn new() -> Self {
        Self
    }

    /// Parses Auto code and returns an `Atom`.
    pub fn parse(&mut self, code: impl Into<auto_val::AutoStr>) -> AtomResult<Atom> {
        let code = code.into();
        let mut parser = crate::parser::Parser::from(code.as_str());
        parser.skip_check = true;
        let ast = parser
            .parse()
            .map_err(|e| AtomError::ConversionFailed(format!("Failed to parse code: {e}")))?;

        let mut env: HashMap<String, Value> = HashMap::new();
        let mut top_bindings: Vec<(String, Value)> = Vec::new();
        let mut last = Value::Nil;
        for stmt in &ast.stmts {
            match stmt {
                Stmt::Store(store) => {
                    let val = eval_expr(&store.expr, &mut env)?;
                    let k = store.name.to_string();
                    env.insert(k.clone(), val.clone());
                    if let Some(slot) = top_bindings.iter_mut().find(|(name, _)| name == &k) {
                        slot.1 = val;
                    } else {
                        top_bindings.push((k, val));
                    }
                    last = Value::Nil;
                }
                Stmt::Expr(Expr::Pair(pair)) => {
                    let (k, val) = eval_pair(pair, &mut env)?;
                    env.insert(k.clone(), val.clone());
                    if let Some(slot) = top_bindings.iter_mut().find(|(name, _)| name == &k) {
                        slot.1 = val;
                    } else {
                        top_bindings.push((k, val));
                    }
                    last = Value::Nil;
                }
                Stmt::EmptyLine(_) | Stmt::Comment(_) => {}
                other => {
                    last = eval_stmt(other, &mut env)?;
                }
            }
        }

        if matches!(last, Value::Nil) {
            if top_bindings.is_empty() {
                return Ok(Atom::Empty);
            }
            let mut obj = Obj::new();
            for (k, v) in top_bindings {
                obj.set(k, v);
            }
            return Ok(Atom::Obj(obj));
        }

        value_to_atom(last)
    }

    /// Reads an `Atom` from a file and parses it.
    pub fn read(&mut self, path: impl AsRef<std::path::Path>) -> AtomResult<Atom> {
        let path = path.as_ref();
        let content = std::fs::read_to_string(path).map_err(|e| {
            AtomError::ConversionFailed(format!("Failed to read file {}: {}", path.display(), e))
        })?;
        self.parse(content)
    }
}

fn value_to_atom(value: Value) -> AtomResult<Atom> {
    match value {
        Value::Array(a) => Ok(Atom::Array(a)),
        Value::Obj(o) => Ok(Atom::Obj(*o)),
        other => Atom::new(other),
    }
}

fn eval_stmt(stmt: &Stmt, env: &mut HashMap<String, Value>) -> AtomResult<Value> {
    match stmt {
        Stmt::EmptyLine(_) | Stmt::Comment(_) | Stmt::Use(_) => Ok(Value::Nil),
        Stmt::Expr(Expr::Pair(pair)) => {
            let (k, val) = eval_pair(pair, env)?;
            Ok(Value::pair(k, val))
        }
        Stmt::Expr(expr) => eval_expr(expr, env),
        Stmt::Node(node) => eval_ast_node(node, env).map(Value::node),
        Stmt::Store(store) => {
            let val = eval_expr(&store.expr, env)?;
            env.insert(store.name.to_string(), val);
            Ok(Value::Nil)
        }
        Stmt::Block(body) => eval_body(body, env),
        Stmt::If(if_stmt) => {
            for br in &if_stmt.branches {
                if eval_expr(&br.cond, env)?.to_bool() {
                    return eval_body(&br.body, env);
                }
            }
            match &if_stmt.else_ {
                Some(body) => eval_body(body, env),
                None => Ok(Value::Nil),
            }
        }
        other => Err(AtomError::ConversionFailed(format!(
            "Unsupported statement in AtomReader: {other}"
        ))),
    }
}

fn eval_body(body: &Body, env: &mut HashMap<String, Value>) -> AtomResult<Value> {
    let mut last = Value::Nil;
    for stmt in &body.stmts {
        last = eval_stmt(stmt, env)?;
    }
    Ok(last)
}

fn eval_ast_node(ast_node: &AstNode, env: &mut HashMap<String, Value>) -> AtomResult<ValNode> {
    let mut out = ValNode::new(ast_node.name.as_str());
    let id_str = if !ast_node.id.is_empty() {
        ast_node.id.to_string()
    } else {
        ast_node
            .args
            .args
            .first()
            .and_then(|a| match a {
                Arg::Pos(Expr::Str(s)) => Some(s.to_string()),
                Arg::Name(n) => Some(n.to_string()),
                _ => None,
            })
            .unwrap_or_default()
    };
    if !id_str.is_empty() {
        out.id = id_str.into();
    }

    for (arg_n, arg) in ast_node.args.args.iter().enumerate() {
        match arg {
            Arg::Pos(expr) => {
                let v = eval_expr(expr, env)?;
                out.set_prop(format!("_arg{arg_n}"), v);
            }
            Arg::Pair(k, expr) => {
                let v = eval_expr(expr, env)?;
                out.set_prop(k.as_str(), v);
            }
            Arg::Name(name) => {
                out.set_prop(format!("_arg{arg_n}"), Value::str(name.as_str()));
            }
        }
    }

    for stmt in &ast_node.body.stmts {
        match stmt {
            Stmt::Expr(Expr::Pair(pair)) => {
                let (k, v) = eval_pair(pair, env)?;
                out.set_prop(k, v);
            }
            Stmt::Expr(Expr::Node(child)) | Stmt::Node(child) => {
                out.add_kid(eval_ast_node(child, env)?);
            }
            Stmt::Store(store) => {
                let v = eval_expr(&store.expr, env)?;
                env.insert(store.name.to_string(), v);
            }
            Stmt::EmptyLine(_) | Stmt::Comment(_) => {}
            other => {
                let v = eval_stmt(other, env)?;
                if let Value::Node(kid) = v {
                    out.add_kid(*kid);
                }
            }
        }
    }
    Ok(out)
}

fn eval_pair(pair: &Pair, env: &mut HashMap<String, Value>) -> AtomResult<(String, Value)> {
    let val = eval_expr(&pair.value, env)?;
    let key = match &pair.key {
        Key::NamedKey(name) => name.to_string(),
        Key::StrKey(s) => s.to_string(),
        Key::IntKey(i) => i.to_string(),
        Key::BoolKey(b) => b.to_string(),
    };
    Ok((key, val))
}

fn val_to_f64(v: &Value) -> f64 {
    match v {
        Value::Int(i) => *i as f64,
        Value::Uint(u) => *u as f64,
        Value::I64(i) => *i as f64,
        Value::I8(i) => *i as f64,
        Value::U8(u) | Value::Byte(u) => *u as f64,
        Value::USize(u) => *u as f64,
        Value::Float(f) => *f,
        Value::Double(d) => *d,
        Value::Bool(b) => if *b { 1.0 } else { 0.0 },
        _ => 0.0,
    }
}

fn eval_expr(expr: &Expr, env: &mut HashMap<String, Value>) -> AtomResult<Value> {
    match expr {
        Expr::Nil | Expr::Null | Expr::None => Ok(Value::Nil),
        Expr::Bool(b) => Ok(Value::Bool(*b)),
        Expr::Int(i) => Ok(Value::Int(*i)),
        Expr::I8(i) => Ok(Value::Int(*i as i32)),
        Expr::U8(u) | Expr::Byte(u) => Ok(Value::Int(*u as i32)),
        Expr::Uint(u) => Ok(Value::Uint(*u)),
        Expr::I64(i) => Ok(Value::I64(*i)),
        Expr::U64(u) => Ok(Value::I64(*u as i64)),
        Expr::Float(f, _) => Ok(Value::Float(*f)),
        Expr::Double(d, _) => Ok(Value::Double(*d)),
        Expr::Char(c) => Ok(Value::Char(*c)),
        Expr::Str(s) | Expr::CStr(s) => Ok(Value::Str(s.clone())),
        Expr::Ident(name) | Expr::GenName(name) => Ok(env
            .get(name.as_str())
            .cloned()
            .unwrap_or_else(|| Value::Str(name.clone()))),
        Expr::Array(items) => {
            let mut arr = auto_val::Array::new();
            for item in items {
                arr.push(eval_expr(item, env)?);
            }
            Ok(Value::Array(arr))
        }
        Expr::Object(pairs) => {
            let mut obj = Obj::new();
            for p in pairs {
                let (k, v) = eval_pair(p, env)?;
                obj.set(k, v);
            }
            Ok(Value::obj(obj))
        }
        Expr::Pair(pair) => {
            let (k, v) = eval_pair(pair, env)?;
            Ok(Value::pair(k, v))
        }
        Expr::Node(node) => eval_ast_node(node, env).map(Value::node),
        Expr::Block(body) => eval_body(body, env),
        Expr::Unary(op, inner) => {
            let v = eval_expr(inner, env)?;
            match op {
                Op::Sub => Ok(match v {
                    Value::Int(i) => Value::Int(-i),
                    Value::I64(i) => Value::I64(-i),
                    Value::Float(f) => Value::Float(-f),
                    Value::Double(d) => Value::Double(-d),
                    other => auto_val::sub(Value::Int(0), other),
                }),
                Op::Not | Op::Bang => Ok(Value::Bool(!v.to_bool())),
                other => Err(AtomError::ConversionFailed(format!(
                    "Unsupported unary op {other:?} in AtomReader"
                ))),
            }
        }
        Expr::Bina(lhs, op, rhs) => {
            let l = eval_expr(lhs, env)?;
            let r = eval_expr(rhs, env)?;
            Ok(match op {
                Op::Add => auto_val::add(l, r),
                Op::Sub => auto_val::sub(l, r),
                Op::Mul => auto_val::mul(l, r),
                Op::Div => auto_val::div(l, r),
                Op::Mod => auto_val::mod_(l, r),
                Op::Eq => Value::Bool(l == r),
                Op::Neq => Value::Bool(l != r),
                Op::Lt => Value::Bool(val_to_f64(&l) < val_to_f64(&r)),
                Op::Le => Value::Bool(val_to_f64(&l) <= val_to_f64(&r)),
                Op::Gt => Value::Bool(val_to_f64(&l) > val_to_f64(&r)),
                Op::Ge => Value::Bool(val_to_f64(&l) >= val_to_f64(&r)),
                Op::And => Value::Bool(l.to_bool() && r.to_bool()),
                Op::Or => Value::Bool(l.to_bool() || r.to_bool()),
                other => {
                    return Err(AtomError::ConversionFailed(format!(
                        "Unsupported binary op {other:?} in AtomReader"
                    )))
                }
            })
        }
        Expr::If(if_stmt) => {
            for br in &if_stmt.branches {
                if eval_expr(&br.cond, env)?.to_bool() {
                    return eval_body(&br.body, env);
                }
            }
            match &if_stmt.else_ {
                Some(body) => eval_body(body, env),
                None => Ok(Value::Nil),
            }
        }
        other => Err(AtomError::ConversionFailed(format!(
            "Unsupported expression in AtomReader: {other}"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atom_reader_parses_object_with_let_bindings() {
        let mut reader = AtomReader::new();
        let code = r#"
let name = "Alice"
let age = 30
{name: name, age: age}
"#;
        let atom = reader.parse(code).expect("parse object with lets");
        let Atom::Obj(obj) = atom else {
            panic!("expected Obj, got {atom:?}");
        };
        assert_eq!(obj.get("name"), Some(Value::Str("Alice".into())));
        assert_eq!(obj.get("age"), Some(Value::Int(30)));
    }

    #[test]
    fn atom_reader_parses_node_and_array() {
        let mut reader = AtomReader::new();
        let atom = reader
            .parse(
                r#"
config {
    version: "1.0"
    count: 2 + 3
    database {
        port: 5432
    }
}
"#,
            )
            .expect("parse nested node");
        let Atom::Node(node) = atom else {
            panic!("expected Node, got {atom:?}");
        };
        assert_eq!(node.name.as_str(), "config");
        assert_eq!(node.get_prop_of("version"), Value::Str("1.0".into()));
        assert_eq!(node.get_prop_of("count"), Value::Int(5));
        assert!(node
            .kids_iter()
            .any(|(_, k)| matches!(k, auto_val::Kid::Node(n) if n.name.as_str() == "database")));
    }
}
