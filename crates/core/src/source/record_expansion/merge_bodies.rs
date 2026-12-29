//! Lower selected instance methods into one ordinary Auto method. Each mutable
//! body gets a single-pass loop so a bare return leaves just that component.
use super::error;
use crate::atom_text::{Diagnostic, Span};
use crate::source::ast::{
    AssignTarget, BinOp, Block, Expr, ExprKind, FnItem, Ident, Param, ParamMode, Receiver, Stmt,
    TypeAnn, TypeItem, TypeRef, TypeWord,
};
use crate::source::infer::is_bare_return;

#[cfg(test)]
mod tests;

fn invalid(span: Span) -> Diagnostic {
    error("source.cte.method", "ct_merge requires closed integer methods with compatible fields and structured local control flow", span)
}

fn budget(span: Span) -> Diagnostic {
    error(
        "source.cte.budget",
        "ct_merge exceeds 256 nodes or 32 levels of block or expression nesting",
        span,
    )
}

fn ident(name: &str, span: Span) -> Ident {
    Ident {
        name: name.to_owned(),
        span,
    }
}

fn ty(word: TypeWord, span: Span) -> TypeAnn {
    TypeAnn {
        kind: TypeRef::Builtin(word),
        span,
    }
}

fn scalar(ann: &TypeAnn) -> Option<TypeWord> {
    match ann.kind {
        TypeRef::Builtin(TypeWord::Int | TypeWord::I32) => Some(TypeWord::Int),
        TypeRef::Builtin(TypeWord::Bool) => Some(TypeWord::Bool),
        _ => None,
    }
}

struct Local {
    source: String,
    name: Ident,
    mutable: bool,
    kind: TypeWord,
}

struct Projection<'a> {
    layout: &'a TypeItem,
    target: &'a TypeItem,
    source: &'a TypeItem,
    receiver: Receiver,
    span: Span,
    locals: Vec<Local>,
    remaining: &'a mut usize,
}

impl Projection<'_> {
    fn charge(&mut self) -> Result<(), Diagnostic> {
        *self.remaining = self
            .remaining
            .checked_sub(1)
            .ok_or_else(|| budget(self.span))?;
        Ok(())
    }

    fn local(&self, id: &Ident) -> Result<&Local, Diagnostic> {
        self.locals
            .iter()
            .rev()
            .find(|l| l.source == id.name)
            .ok_or_else(|| invalid(self.span))
    }

    fn field(&self, id: &Ident, write: bool) -> Result<Ident, Diagnostic> {
        // Component field order is independent of the shared layout's order.
        let mut matches = self.source.fields.iter().filter(|f| f.name.name == id.name);
        let mut slots = self
            .layout
            .fields
            .iter()
            .enumerate()
            .filter(|(_, f)| f.name.name == id.name);
        let bad = || invalid(self.span);
        let source = matches.next().ok_or_else(bad)?;
        let (index, layout) = slots.next().ok_or_else(bad)?;
        let target = self.target.fields.get(index).ok_or_else(bad)?;
        if matches.next().is_some()
            || slots.next().is_some()
            || [source, layout, target]
                .iter()
                .any(|f| scalar(&f.ty) != Some(TypeWord::Int) || (write && f.readonly))
        {
            return Err(bad());
        }
        Ok(ident(&target.name.name, self.span))
    }

    // Reconstruct rather than clone, charging a direct field read as one leaf.
    fn expr(&mut self, src: &Expr, depth: usize) -> Result<(Expr, TypeWord), Diagnostic> {
        use ExprKind::*;
        let span = self.span;
        if depth > 32 {
            return Err(budget(span));
        }
        self.charge()?;
        let (kind, word) = match &src.kind {
            IntLit(n) => (IntLit(*n), TypeWord::Int),
            BoolLit(b) => (BoolLit(*b), TypeWord::Bool),
            Var(id) => {
                let local = self.local(id)?;
                (Var(local.name.clone()), local.kind)
            }
            Field { base, name } if matches!(&base.kind, Var(id) if id.name == "self") => (
                Field {
                    base: Box::new(Expr {
                        kind: Var(ident("self", span)),
                        span,
                    }),
                    name: self.field(name, false)?,
                },
                TypeWord::Int,
            ),
            Binary { op, lhs, rhs } => {
                let word = match op {
                    BinOp::Add | BinOp::Sub | BinOp::Mul => TypeWord::Int,
                    BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                        TypeWord::Bool
                    }
                    _ => return Err(invalid(span)),
                };
                let (lhs, a) = self.expr(lhs, depth + 1)?;
                let (rhs, b) = self.expr(rhs, depth + 1)?;
                if a != TypeWord::Int || b != TypeWord::Int {
                    return Err(invalid(span));
                }
                (
                    Binary {
                        op: *op,
                        lhs: Box::new(lhs),
                        rhs: Box::new(rhs),
                    },
                    word,
                )
            }
            _ => return Err(invalid(span)),
        };
        Ok((Expr { kind, span }, word))
    }

    fn target(&self, place: &AssignTarget) -> Result<(AssignTarget, TypeWord), Diagnostic> {
        match place.path.as_slice() {
            [] => {
                let local = self.local(&place.base)?;
                if !local.mutable {
                    return Err(invalid(self.span));
                }
                Ok((
                    AssignTarget {
                        base: local.name.clone(),
                        path: vec![],
                    },
                    local.kind,
                ))
            }
            [field] if place.base.name == "self" && self.receiver == Receiver::Mut => Ok((
                AssignTarget {
                    base: ident("self", self.span),
                    path: vec![self.field(field, true)?],
                },
                TypeWord::Int,
            )),
            _ => Err(invalid(self.span)),
        }
    }

    // The second result means every path exits. A branch scope is restored
    // before visiting its sibling, so neither side can capture the other's locals.
    fn block(&mut self, src: &Block, depth: usize) -> Result<(Block, bool), Diagnostic> {
        let span = self.span;
        if depth > 32 {
            return Err(budget(span));
        }
        let first = self.locals.len();
        let mut exits = false;
        let mut stmts = Vec::new();
        for stmt in &src.stmts {
            if exits {
                return Err(invalid(span));
            }
            self.charge()?;
            stmts.push(match stmt {
                Stmt::Let {
                    name,
                    mutable,
                    value,
                    ann,
                    ..
                } => {
                    let (value, word) = self.expr(value, 1)?;
                    if name.name == "self"
                        || self.locals[first..].iter().any(|l| l.source == name.name)
                        || ann.as_ref().is_some_and(|ann| scalar(ann) != Some(word))
                    {
                        return Err(invalid(span));
                    }
                    // The shared remaining budget strictly decreases across components.
                    let fresh = ident(&format!("__ace_merge_{}", *self.remaining), span);
                    self.locals.push(Local {
                        source: name.name.clone(),
                        name: fresh.clone(),
                        mutable: *mutable,
                        kind: word,
                    });
                    Stmt::Let {
                        kw: span,
                        name: fresh,
                        ann: Some(ty(word, span)),
                        mutable: *mutable,
                        value,
                        span,
                    }
                }
                Stmt::Assign { target, value, .. } => {
                    let (target, word) = self.target(target)?;
                    let (value, actual) = self.expr(value, 1)?;
                    if actual != word {
                        return Err(invalid(span));
                    }
                    Stmt::Assign {
                        target,
                        value,
                        span,
                    }
                }
                Stmt::If {
                    cond, then, els, ..
                } => {
                    let (cond, word) = self.expr(cond, 1)?;
                    if word != TypeWord::Bool {
                        return Err(invalid(span));
                    }
                    let (then, then_exits) = self.block(then, depth + 1)?;
                    let els = if let Some(els) = els {
                        let (other, else_exits) = self.block(els, depth + 1)?;
                        exits = then_exits && else_exits;
                        Some(other)
                    } else {
                        None
                    };
                    Stmt::If {
                        cond,
                        then,
                        els,
                        span,
                    }
                }
                Stmt::Return { value, .. } => {
                    exits = true;
                    match self.receiver {
                        Receiver::Mut if is_bare_return(value) => Stmt::Break { span },
                        Receiver::View => {
                            let (value, word) = self.expr(value, 1)?;
                            if word != TypeWord::Int {
                                return Err(invalid(span));
                            }
                            Stmt::Return { value, span }
                        }
                        _ => return Err(invalid(span)),
                    }
                }
                // Input loops and breaks cannot capture the synthetic exit.
                _ => return Err(invalid(span)),
            });
        }
        self.locals.truncate(first);
        Ok((Block { stmts, span }, exits))
    }
}

/// Selection has already validated the signatures and the output name.
/// Keep the target unchanged until every selected body has succeeded.
pub(super) fn generate(
    layout: &TypeItem,
    target: &mut TypeItem,
    output: &str,
    selected: &[(&TypeItem, &FnItem)],
    span: Span,
) -> Result<(), Diagnostic> {
    let (_, first) = selected.first().ok_or_else(|| invalid(span))?;
    let receiver = first.receiver;
    let mut remaining = 256;
    let mut stmts = Vec::new();
    for &(source, method) in selected {
        let mut project = Projection {
            layout,
            target,
            source,
            receiver,
            span,
            locals: Vec::new(),
            remaining: &mut remaining,
        };
        if let Some(p) = method.params.first() {
            project.locals.push(Local {
                source: p.name.name.clone(),
                name: ident("value", span),
                mutable: false,
                kind: TypeWord::Int,
            });
        }
        let (mut body, exits) = project.block(&method.body, 1)?;
        match receiver {
            Receiver::Mut => {
                project.charge()?;
                if !exits {
                    project.charge()?;
                    body.stmts.push(Stmt::Break { span });
                }
                stmts.push(Stmt::Loop { body, span });
            }
            Receiver::View if exits && selected.len() == 1 => stmts.append(&mut body.stmts),
            _ => return Err(invalid(span)),
        }
    }
    let params = first
        .params
        .iter()
        .map(|_| Param {
            name: ident("value", span),
            ty: ty(TypeWord::Int, span),
            mode: ParamMode::Default,
            default: None,
            span,
        })
        .collect();
    target.methods.push(FnItem {
        name: ident(output, span),
        owner: Some(target.name.clone()),
        receiver,
        params,
        ret: ty(
            if receiver == Receiver::Mut {
                TypeWord::Void
            } else {
                TypeWord::Int
            },
            span,
        ),
        body: Block { stmts, span },
        type_params: Vec::new(),
        proto: false,
        script: false,
        test_attribute: None,
        span,
    });
    Ok(())
}
