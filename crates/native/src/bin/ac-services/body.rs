//! Native service bodies. Register numbers below are local to one activation.
//! Branches, calls and loop edges lower to machine code. The host supplies
//! operations on Auto values and platform facilities, never source evaluation.
use super::*;
use serde_json::{json, Value};
pub type Slot = u32;
pub type Label = usize;
pub const NONE: u32 = u32::MAX;
#[derive(Debug)]
pub enum Inst {
    Mark(Label),
    Jump(Label),
    If(Slot, Label, Label),
    Return(Slot),
    Call {
        out: Slot,
        key: String,
        args: Vec<Slot>,
        catch: Option<Label>,
    },
    Literal(Slot, u32),
    Copy(Slot, Slot),
    Error(Slot),
}
#[derive(Default)]
pub struct Program {
    pub functions: BTreeMap<String, (usize, Vec<String>)>,
    pub literals: Vec<Value>,
    indices: BTreeMap<String, u32>,
    pub aliases: BTreeMap<String, String>,
    pub imports: BTreeMap<String, std::collections::BTreeSet<usize>>,
}
pub struct Body<'a> {
    pub code: Vec<Inst>,
    pub slots: u32,
    next_label: usize,
    vars: BTreeMap<String, u32>,
    module: &'a str,
    prog: &'a mut Program,
    loops: Vec<(Label, Label)>,
    catch: Option<Label>,
    ended: bool,
}
type R<T> = std::result::Result<T, String>;
fn arg_expr(a: &Arg) -> R<&Expr> {
    match a {
        Arg::Pos(x) => Ok(x),
        _ => Err("expected positional service argument".into()),
    }
}
impl<'a> Body<'a> {
    pub fn build(prog: &'a mut Program, module: &'a str, f: &FnItem) -> R<(u32, Vec<Inst>)> {
        let mut b = Self {
            code: vec![],
            slots: 0,
            next_label: 0,
            vars: BTreeMap::new(),
            module,
            prog,
            loops: vec![],
            catch: None,
            ended: false,
        };
        for p in &f.params {
            if p.mode != ParamMode::Default || p.default.is_some() {
                return Err("unsupported parameter mode or default".into());
            }
            let n = b.alloc();
            b.vars.insert(p.name.name.clone(), n);
        }
        b.block(&f.body, true)?;
        if !b.ended {
            b.code.push(Inst::Return(NONE));
        }
        Ok((b.slots, b.code))
    }
    fn alloc(&mut self) -> Slot {
        let n = self.slots;
        self.slots += 1;
        n
    }
    fn label(&mut self) -> Label {
        let n = self.next_label;
        self.next_label += 1;
        n
    }
    fn mark(&mut self, l: Label) {
        if !self.ended {
            self.jump(l)
        }
        self.code.push(Inst::Mark(l));
        self.ended = false
    }
    fn jump(&mut self, l: Label) {
        if !self.ended {
            self.code.push(Inst::Jump(l));
            self.ended = true
        }
    }
    fn branch(&mut self, s: Slot, t: Label, f: Label) {
        self.code.push(Inst::If(s, t, f));
        self.ended = true
    }
    fn get(&self, x: &str) -> R<Slot> {
        self.vars
            .get(x)
            .copied()
            .ok_or_else(|| format!("unbound name {x}"))
    }
    fn lit(&mut self, x: Value) -> Slot {
        let k = x.to_string();
        let idx = *self.prog.indices.entry(k).or_insert_with(|| {
            let i = self.prog.literals.len();
            self.prog.literals.push(x);
            i as u32
        });
        let out = self.alloc();
        self.code.push(Inst::Literal(out, idx));
        out
    }
    fn call(&mut self, k: &str, a: Vec<Slot>) -> R<Slot> {
        let out = self.alloc();
        if let Some((_, p)) = self.prog.functions.get(k) {
            if p.len() != a.len() {
                return Err(format!("{k} takes {} arguments, got {}", p.len(), a.len()));
            }
        } else {
            self.prog
                .imports
                .entry(k.to_string())
                .or_default()
                .insert(a.len());
        }
        self.code.push(Inst::Call {
            out,
            key: k.into(),
            args: a,
            catch: self.catch,
        });
        Ok(out)
    }
    fn expr(&mut self, e: &Expr) -> R<Slot> {
        use ExprKind as E;
        match &e.kind {
            E::Var(x) => self.get(&x.name),
            E::StrLit(s) => Ok(self.lit(json!(s))),
            E::BoolLit(v) => Ok(self.lit(json!(v))),
            E::IntLit(v) => Ok(self.lit(json!(v))),
            E::TypedLit {
                ty: TypeWord::Int,
                bits,
            } => Ok(self.lit(json!(*bits as i64))),
            E::NilLit => Ok(self.lit(Value::Null)),
            E::Unary { op, operand } => {
                let s = self.expr(operand)?;
                self.call(&format!("op.{op:?}"), vec![s])
            }
            E::Binary {
                op: op @ (BinOp::And | BinOp::Or),
                lhs,
                rhs,
            } => {
                let a = self.expr(lhs)?;
                let result = self.alloc();
                self.code.push(Inst::Copy(result, a));
                let (next, done) = (self.label(), self.label());
                if *op == BinOp::And {
                    self.branch(a, next, done)
                } else {
                    self.branch(a, done, next)
                }
                self.mark(next);
                let b = self.expr(rhs)?;
                self.code.push(Inst::Copy(result, b));
                self.mark(done);
                Ok(result)
            }
            E::Binary { op, lhs, rhs } => {
                let a = self.expr(lhs)?;
                let b = self.expr(rhs)?;
                self.call(&format!("op.{op:?}"), vec![a, b])
            }
            E::Index { base, index } => {
                let a = self.expr(base)?;
                let i = self.expr(index)?;
                self.call("op.index", vec![a, i])
            }
            E::Field { base, name } => {
                let a = self.expr(base)?;
                let k = self.lit(json!(name.name));
                self.call("op.field", vec![a, k])
            }
            E::ArrayLit(v) | E::TupleLit(v) => {
                let a = self.lit(json!([]));
                for x in v {
                    let b = self.expr(x)?;
                    self.call("method.push", vec![a, b])?;
                }
                Ok(a)
            }
            E::ObjectLit { fields } => {
                let a = self.lit(json!({}));
                for x in fields {
                    let k = self.lit(json!(x.key.text().ok_or("non-text object key")?));
                    let b = self.expr(&x.value)?;
                    self.call("op.set", vec![a, k, b])?;
                }
                Ok(a)
            }
            E::CtorNamed { fields, .. } => {
                let a = self.lit(json!({}));
                for x in fields {
                    let k = self.lit(json!(x.name.name));
                    let b = self.expr(&x.value)?;
                    self.call("op.set", vec![a, k, b])?;
                }
                Ok(a)
            }
            E::Call { callee, args } => {
                let name = format!("{}.{}", self.module, callee.name);
                let target = if self.prog.functions.contains_key(&name) {
                    name
                } else {
                    self.prog.aliases.get(&name).unwrap_or(&callee.name).clone()
                };
                let a = args
                    .iter()
                    .map(|x| self.expr(arg_expr(x)?))
                    .collect::<R<Vec<_>>>()?;
                self.call(&target, a)
            }
            E::MethodCall {
                recv, name, args, ..
            }
            | E::Method { recv, name, args } => {
                let mut a = vec![];
                let target = match &recv.kind {
                    E::Var(v) if !self.vars.contains_key(&v.name) => {
                        format!("{}.{}", v.name, name.name)
                    }
                    E::GenericType { name: v, .. } => format!("{}.{}", v.name, name.name),
                    _ => {
                        a.push(self.expr(recv)?);
                        format!("method.{}", name.name)
                    }
                };
                for arg in args {
                    a.push(self.expr(arg_expr(arg)?)?);
                }
                self.call(&target, a)
            }
            _ => Err(format!("unsupported expression at {:?}", e.span)),
        }
    }
    fn block(&mut self, block: &Block, return_tail: bool) -> R<()> {
        let env = self.vars.clone();
        for (index, st) in block.stmts.iter().enumerate() {
            let tail = return_tail && index + 1 == block.stmts.len();
            if self.ended {
                break;
            }
            match st {
                Stmt::Let { name, value, .. } => {
                    let a = self.expr(value)?;
                    let v = self.alloc();
                    self.code.push(Inst::Copy(v, a));
                    self.vars.insert(name.name.clone(), v);
                }
                Stmt::Assign { target, value, .. } => {
                    let v = self.get(&target.base.name)?;
                    let rhs = self.expr(value)?;
                    match target.path.as_slice() {
                        [] => self.code.push(Inst::Copy(v, rhs)),
                        [field] => {
                            let k = self.lit(json!(field.name));
                            self.call("op.set", vec![v, k, rhs])?;
                        }
                        _ => return Err("nested record write".into()),
                    }
                }
                Stmt::IndexAssign(x) => {
                    let v = self.get(&x.base.name)?;
                    let k = self.expr(&x.index)?;
                    let rhs = self.expr(&x.value)?;
                    self.call("op.set", vec![v, k, rhs])?;
                }
                Stmt::PlaceAssign(x) if x.op == PlaceOp::Set => {
                    let mut a = vec![self.get(&x.base.name)?];
                    for step in &x.steps {
                        a.push(match step {
                            PlaceStep::Index(v) => self.expr(v)?,
                            PlaceStep::Field(id) => self.lit(json!(id.name)),
                        })
                    }
                    a.push(self.expr(&x.value)?);
                    self.call("op.set", a)?;
                }
                Stmt::ExprStmt { value, .. } => {
                    let v = self.expr(value)?;
                    if tail {
                        self.code.push(Inst::Return(v));
                        self.ended = true;
                    }
                }
                Stmt::Return { value, .. } => {
                    let v = self.expr(value)?;
                    self.code.push(Inst::Return(v));
                    self.ended = true
                }
                Stmt::If {
                    cond, then, els, ..
                } => {
                    let (yes, no, done) = (self.label(), self.label(), self.label());
                    let c = self.expr(cond)?;
                    self.branch(c, yes, no);
                    self.mark(yes);
                    self.block(then, tail)?;
                    self.jump(done);
                    self.mark(no);
                    if let Some(arm) = els {
                        self.block(arm, tail)?
                    }
                    self.mark(done);
                }
                Stmt::Try {
                    body,
                    catch,
                    finally: None,
                    ..
                } => {
                    let (fail, done) = (self.label(), self.label());
                    let prior = self.catch.replace(fail);
                    self.block(body, tail)?;
                    self.catch = prior;
                    self.jump(done);
                    self.mark(fail);
                    let error = self.alloc();
                    self.code.push(Inst::Error(error));
                    if let Some(c) = catch {
                        let saved = self.vars.clone();
                        if let Some(id) = &c.bind {
                            self.vars.insert(id.name.clone(), error);
                        }
                        self.block(&c.body, tail)?;
                        self.vars = saved;
                    }
                    self.mark(done);
                }
                Stmt::While { cond, body, .. } => {
                    let (head, start, done) = (self.label(), self.label(), self.label());
                    self.mark(head);
                    let c = self.expr(cond)?;
                    self.branch(c, start, done);
                    self.mark(start);
                    self.loops.push((head, done));
                    self.block(body, false)?;
                    self.loops.pop();
                    self.jump(head);
                    self.mark(done)
                }
                Stmt::ForIn {
                    var,
                    value: None,
                    iter,
                    body,
                    ..
                } => {
                    let list = self.expr(iter)?;
                    let len = self.call("method.len", vec![list])?;
                    let idx = self.lit(json!(0));
                    let one = self.lit(json!(1));
                    let (head, start, step, done) =
                        (self.label(), self.label(), self.label(), self.label());
                    self.mark(head);
                    let test = self.call("op.Lt", vec![idx, len])?;
                    self.branch(test, start, done);
                    self.mark(start);
                    let val = self.call("op.index", vec![list, idx])?;
                    let saved = self.vars.clone();
                    self.vars.insert(var.name.clone(), val);
                    self.loops.push((step, done));
                    self.block(body, false)?;
                    self.loops.pop();
                    self.vars = saved;
                    self.mark(step);
                    let n = self.call("op.Add", vec![idx, one])?;
                    self.code.push(Inst::Copy(idx, n));
                    self.jump(head);
                    self.mark(done);
                }
                Stmt::Break { .. } => self.jump(self.loops.last().ok_or("break outside loop")?.1),
                Stmt::Continue { .. } => {
                    self.jump(self.loops.last().ok_or("continue outside loop")?.0)
                }
                _ => {
                    return Err(format!(
                        "unsupported statement {:?}",
                        std::mem::discriminant(st)
                    ))
                }
            }
        }
        self.vars = env;
        Ok(())
    }
}
