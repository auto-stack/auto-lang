//! Project selected existing method bodies into the new field layout.
//! No call, captured variable or arbitrary source fragment crosses the boundary.
use super::{error, render};
use crate::atom_text::{Diagnostic, Span};
use crate::source::ast::{
    AssignTarget, BinOp, Block, Expr, ExprKind, FnItem, Ident, Param, ParamMode, Receiver, Stmt,
    TypeAnn, TypeItem, TypeRef, TypeWord,
};
use std::collections::BTreeSet;

#[cfg(test)]
mod tests;

fn invalid(span: Span) -> Diagnostic {
    error(
        "source.cte.method",
        "ct_methods expects a single int view or compatible direct-writing void instance methods",
        span,
    )
}

fn budget(span: Span) -> Diagnostic {
    error(
        "source.cte.budget",
        "ct_methods exceeds 8 inputs, 128 nodes or expression depth 32",
        span,
    )
}

fn duplicate(span: Span) -> Diagnostic {
    error(
        "source.cte.duplicate",
        "duplicate ct_methods input or generated member",
        span,
    )
}

fn identifier(name: &str, span: Span) -> Result<(), Diagnostic> {
    if name.contains('{') {
        return Err(error(
            "source.cte.name",
            "ct_methods expects literal identifiers",
            span,
        ));
    }
    render(name, "", None, span).map(|_| ())
}

fn int(ty: &TypeAnn) -> bool {
    matches!(ty.kind, TypeRef::Builtin(TypeWord::Int | TypeWord::I32))
}

struct Projection<'a> {
    source: &'a TypeItem,
    target: &'a TypeItem,
    span: Span,
    remaining: usize,
}

impl Projection<'_> {
    fn ident(&self, name: &str) -> Ident {
        Ident {
            name: name.to_owned(),
            span: self.span,
        }
    }

    fn charge(&mut self) -> Result<(), Diagnostic> {
        self.remaining = self
            .remaining
            .checked_sub(1)
            .ok_or_else(|| budget(self.span))?;
        Ok(())
    }

    fn field(&self, name: &Ident, write: bool) -> Result<Ident, Diagnostic> {
        let mut pairs = self
            .source
            .fields
            .iter()
            .zip(&self.target.fields)
            .filter(|(f, _)| f.name.name == name.name);
        let Some((from, to)) = pairs.next() else {
            return Err(invalid(self.span));
        };
        if pairs.next().is_some()
            || !int(&from.ty)
            || !int(&to.ty)
            || (write && (from.readonly || to.readonly))
        {
            return Err(invalid(self.span));
        }
        Ok(self.ident(&to.name.name))
    }

    // A direct field read counts as one leaf. Validate before copying to keep
    // the budget effective even for a very large or unsupported input tree.
    fn expr(&mut self, expr: &Expr, param: Option<&str>, depth: usize) -> Result<Expr, Diagnostic> {
        let span = self.span;
        if depth > 32 {
            return Err(budget(span));
        }
        self.charge()?;
        let kind = match &expr.kind {
            ExprKind::IntLit(n) => ExprKind::IntLit(*n),
            ExprKind::Var(id) if param == Some(id.name.as_str()) => {
                ExprKind::Var(self.ident("value"))
            }
            ExprKind::Field { base, name } if matches!(&base.kind, ExprKind::Var(id) if id.name == "self") => {
                ExprKind::Field {
                    base: Box::new(Expr {
                        kind: ExprKind::Var(self.ident("self")),
                        span,
                    }),
                    name: self.field(name, false)?,
                }
            }
            ExprKind::Binary { op, lhs, rhs }
                if matches!(op, BinOp::Add | BinOp::Sub | BinOp::Mul) =>
            {
                ExprKind::Binary {
                    op: *op,
                    lhs: Box::new(self.expr(lhs, param, depth + 1)?),
                    rhs: Box::new(self.expr(rhs, param, depth + 1)?),
                }
            }
            _ => return Err(invalid(span)),
        };
        Ok(Expr { kind, span })
    }

    fn statement(
        &mut self,
        stmt: &Stmt,
        receiver: Receiver,
        param: Option<&str>,
    ) -> Result<Stmt, Diagnostic> {
        let span = self.span;
        self.charge()?;
        match stmt {
            Stmt::Return { value, .. } if receiver == Receiver::View => Ok(Stmt::Return {
                value: self.expr(value, param, 1)?,
                span,
            }),
            Stmt::Assign { target, value, .. }
                if receiver == Receiver::Mut && target.base.name == "self" =>
            {
                let [field] = target.path.as_slice() else {
                    return Err(invalid(span));
                };
                Ok(Stmt::Assign {
                    target: AssignTarget {
                        base: self.ident("self"),
                        path: vec![self.field(field, true)?],
                    },
                    value: self.expr(value, param, 1)?,
                    span,
                })
            }
            _ => Err(invalid(span)),
        }
    }
}

pub(super) fn generate(
    source: &TypeItem,
    target: &mut TypeItem,
    output: &str,
    inputs: &[String],
    span: Span,
) -> Result<(), Diagnostic> {
    identifier(output, span)?;
    if inputs.len() > 8 {
        return Err(budget(span));
    }
    if target.fields.iter().any(|f| f.name.name == output)
        || target.methods.iter().any(|m| m.name.name == output)
    {
        return Err(duplicate(span));
    }
    let mut project = Projection {
        source,
        target,
        span,
        remaining: 128,
    };
    let mut seen = BTreeSet::new();
    for input in inputs {
        identifier(input, span)?;
        if !seen.insert(input) {
            return Err(duplicate(span));
        }
    }
    let mut signature = None;
    let mut stmts = Vec::new();
    for input in inputs {
        let mut matches = source.methods.iter().filter(|m| m.name.name == *input);
        let Some(method) = matches.next() else {
            return Err(invalid(span));
        };
        if matches.next().is_some()
            || !method.type_params.is_empty()
            || method.proto
            || method.script
            || method.test_attribute.is_some()
            || method.body.stmts.is_empty()
            || method.owner.as_ref().map(|id| &id.name) != Some(&source.name.name)
        {
            return Err(invalid(span));
        }
        let param = match method.params.as_slice() {
            [] => None,
            [p] if p.mode == ParamMode::Default
                && p.default.is_none()
                && int(&p.ty)
                && p.name.name != "self" =>
            {
                Some(p.name.name.as_str())
            }
            _ => return Err(invalid(span)),
        };
        match method.receiver {
            Receiver::View
                if int(&method.ret) && inputs.len() == 1 && method.body.stmts.len() == 1 => {}
            // An omitted return annotation is still Inferred before binding.
            // Only a nonempty sequence of assignments can pass statement().
            Receiver::Mut
                if matches!(
                    method.ret.kind,
                    TypeRef::Builtin(TypeWord::Void) | TypeRef::Inferred
                ) => {}
            _ => return Err(invalid(span)),
        }
        let current = (method.receiver, param.is_some());
        if signature.get_or_insert(current) != &current {
            return Err(invalid(span));
        }
        for stmt in &method.body.stmts {
            stmts.push(project.statement(stmt, method.receiver, param)?);
        }
    }
    let (receiver, argument) = signature.ok_or_else(|| invalid(span))?;
    let ty = |word| TypeAnn {
        kind: TypeRef::Builtin(word),
        span,
    };
    let params = if argument {
        vec![Param {
            name: project.ident("value"),
            ty: ty(TypeWord::Int),
            mode: ParamMode::Default,
            default: None,
            span,
        }]
    } else {
        Vec::new()
    };
    let method = FnItem {
        name: project.ident(output),
        owner: Some(target.name.clone()),
        receiver,
        params,
        ret: ty(if receiver == Receiver::View {
            TypeWord::Int
        } else {
            TypeWord::Void
        }),
        body: Block { stmts, span },
        span,
        type_params: Vec::new(),
        script: false,
        proto: false,
        test_attribute: None,
    };
    target.methods.push(method);
    Ok(())
}
