//! Emit a closed, value-based registry using ordinary record AST only.
//! Stable IDs select a payload by equality, never by position in the input.
use super::{error, registry::Entry};
use crate::atom_text::{Diagnostic, Span};
use crate::source::ast::{
    AssignTarget, BinOp, Block, Expr, ExprKind, FieldDecl, FnItem, Ident, NamedCtorField, Param,
    ParamMode, Receiver, Stmt, TypeAnn, TypeItem, TypeRef, TypeWord,
};

struct Emit {
    owner: Ident,
    span: Span,
}

impl Emit {
    fn ident(&self, name: &str) -> Ident {
        Ident {
            name: name.to_owned(),
            span: self.span,
        }
    }

    fn ann(&self, kind: TypeRef) -> TypeAnn {
        TypeAnn {
            kind,
            span: self.span,
        }
    }

    fn expr(&self, kind: ExprKind) -> Expr {
        Expr {
            kind,
            span: self.span,
        }
    }

    fn var(&self, name: &str) -> Expr {
        self.expr(ExprKind::Var(self.ident(name)))
    }

    fn read(&self, name: &str) -> Expr {
        self.expr(ExprKind::Field {
            base: Box::new(self.var("self")),
            name: self.ident(name),
        })
    }

    fn write(&self, name: &str, value: Expr) -> Stmt {
        Stmt::Assign {
            target: AssignTarget {
                base: self.ident("self"),
                path: vec![self.ident(name)],
            },
            value,
            span: self.span,
        }
    }

    fn ret(&self, value: Expr) -> Stmt {
        Stmt::Return {
            value,
            span: self.span,
        }
    }

    fn if_eq(&self, lhs: Expr, rhs: Expr, stmts: Vec<Stmt>) -> Stmt {
        Stmt::If {
            cond: self.expr(ExprKind::Binary {
                op: BinOp::Eq,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            }),
            then: Block {
                stmts,
                span: self.span,
            },
            els: None,
            span: self.span,
        }
    }

    fn field(&self, name: &str, kind: TypeRef, readonly: bool) -> FieldDecl {
        FieldDecl {
            name: self.ident(name),
            ty: self.ann(kind),
            readonly,
            span: self.span,
        }
    }

    fn init(&self, name: &str, value: Expr) -> NamedCtorField {
        NamedCtorField {
            name: self.ident(name),
            value,
            span: self.span,
        }
    }

    fn ctor(&self, ty: &Ident, fields: Vec<NamedCtorField>) -> Expr {
        self.expr(ExprKind::CtorNamed {
            ty: self.ident(&ty.name),
            args: vec![],
            fields,
        })
    }

    fn zero(&self, record: &TypeItem) -> Result<Expr, Diagnostic> {
        let mut fields = Vec::new();
        for field in &record.fields {
            let value = match field.ty.kind {
                TypeRef::Builtin(TypeWord::Int | TypeWord::I32) => ExprKind::IntLit(0),
                TypeRef::Builtin(TypeWord::Bool) => ExprKind::BoolLit(false),
                _ => {
                    return Err(error(
                        "source.cte.registry",
                        "registry payloads require int or bool fields",
                        self.span,
                    ))
                }
            };
            fields.push(self.init(&field.name.name, self.expr(value)));
        }
        Ok(self.ctor(&record.name, fields))
    }

    fn method(
        &self,
        name: &str,
        receiver: Receiver,
        param: Option<(&str, TypeWord)>,
        result: TypeRef,
        stmts: Vec<Stmt>,
    ) -> FnItem {
        let span = self.span;
        let params = param
            .into_iter()
            .map(|(name, word)| Param {
                name: self.ident(name),
                ty: self.ann(TypeRef::Builtin(word)),
                mode: ParamMode::Default,
                default: None,
                span,
            })
            .collect();
        FnItem {
            name: self.ident(name),
            owner: Some(self.owner.clone()),
            receiver,
            params,
            ret: self.ann(result),
            body: Block { stmts, span },
            type_params: vec![],
            proto: false,
            script: false,
            test_attribute: None,
            span,
        }
    }

    fn lifecycle(
        &self,
        name: &str,
        next_active: Option<bool>,
        entries: &[(&Entry, &TypeItem)],
    ) -> Result<FnItem, Diagnostic> {
        let span = self.span;
        let mut dispatch = Vec::new();
        for (entry, record) in entries {
            let mut body = Vec::new();
            if let Some(active) = next_active {
                body.push(self.write("active", self.expr(ExprKind::BoolLit(active))));
            }
            if let Some(hook) = record.methods.iter().find(|m| m.name.name == name) {
                if hook.receiver != Receiver::Mut
                    || !hook.params.is_empty()
                    || !hook.type_params.is_empty()
                    || hook.ret.kind != TypeRef::Builtin(TypeWord::Void)
                {
                    return Err(error(
                        "source.cte.method",
                        &format!(
                            "{}.{} must be a zero-argument mut void hook",
                            record.name.name, name
                        ),
                        span,
                    ));
                }
                // Record fields read by value. Give the mutable call its own
                // local receiver, then persist the updated payload in the slot.
                let field = format!("data_{}", entry.names[0]);
                body.push(Stmt::Let {
                    kw: span,
                    name: self.ident("item"),
                    ann: Some(self.ann(TypeRef::Record(self.ident(&record.name.name)))),
                    mutable: true,
                    value: self.read(&field),
                    span,
                });
                body.push(Stmt::ExprStmt {
                    value: self.expr(ExprKind::MethodCall {
                        recv: Box::new(self.var("item")),
                        name: self.ident(name),
                        args: vec![],
                        instance: None,
                    }),
                    span,
                });
                body.push(self.write(&field, self.var("item")));
            }
            if !body.is_empty() {
                dispatch.push(self.if_eq(
                    self.read("kind"),
                    self.expr(ExprKind::IntLit(entry.id)),
                    body,
                ));
            }
        }
        let mut stmts = Vec::new();
        if !dispatch.is_empty() {
            // add requires an inactive slot; both update and remove need an active one.
            let required = self.expr(ExprKind::BoolLit(next_active != Some(true)));
            stmts.push(self.if_eq(self.read("active"), required, dispatch));
        }
        Ok(self.method(
            name,
            Receiver::Mut,
            None,
            TypeRef::Builtin(TypeWord::Void),
            stmts,
        ))
    }
}

pub(super) fn generate(
    target: &mut TypeItem,
    entries: &[(&Entry, &TypeItem)],
    span: Span,
) -> Result<(), Diagnostic> {
    use TypeRef::Builtin;
    let e = Emit {
        owner: Ident {
            name: target.name.name.clone(),
            span,
        },
        span,
    };
    let int = |v| e.expr(ExprKind::IntLit(v));
    let boolean = |v| e.expr(ExprKind::BoolLit(v));
    let mut fields = vec![
        e.field("kind", Builtin(TypeWord::Int), true),
        e.field("active", Builtin(TypeWord::Bool), false),
    ];
    let mut values = vec![
        e.init("kind", e.var("selected")),
        e.init("active", boolean(false)),
    ];
    let mut by_name = Vec::new();
    let mut registered = Vec::new();
    let mut create = vec![Stmt::Let {
        kw: span,
        name: e.ident("selected"),
        ann: Some(e.ann(Builtin(TypeWord::Int))),
        mutable: true,
        value: int(-1),
        span,
    }];
    for (entry, record) in entries {
        let field = format!("data_{}", entry.names[0]);
        fields.push(e.field(&field, TypeRef::Record(e.ident(&record.name.name)), false));
        values.push(e.init(&field, e.zero(record)?));
        for name in &entry.names {
            by_name.push(e.if_eq(
                e.var("name"),
                e.expr(ExprKind::StrLit(name.clone())),
                vec![e.ret(int(entry.id))],
            ));
        }
        registered.push(e.if_eq(e.var("id"), int(entry.id), vec![e.ret(boolean(true))]));
        create.push(e.if_eq(
            e.var("id"),
            int(entry.id),
            vec![Stmt::Assign {
                target: AssignTarget {
                    base: e.ident("selected"),
                    path: vec![],
                },
                value: e.var("id"),
                span,
            }],
        ));
    }
    by_name.push(e.ret(int(-1)));
    registered.push(e.ret(boolean(false)));
    create.push(e.ret(e.ctor(&target.name, values)));
    let id = Some(("id", TypeWord::Int));
    let methods = vec![
        e.method(
            "id_for",
            Receiver::Static,
            Some(("name", TypeWord::Str)),
            Builtin(TypeWord::Int),
            by_name,
        ),
        e.method(
            "registered",
            Receiver::Static,
            id,
            Builtin(TypeWord::Bool),
            registered,
        ),
        e.method(
            "create",
            Receiver::Static,
            id,
            TypeRef::Record(e.ident(&target.name.name)),
            create,
        ),
        e.method(
            "class_id",
            Receiver::View,
            None,
            Builtin(TypeWord::Int),
            vec![e.ret(e.read("kind"))],
        ),
        e.method(
            "is_added",
            Receiver::View,
            None,
            Builtin(TypeWord::Bool),
            vec![e.ret(e.read("active"))],
        ),
        e.lifecycle("add", Some(true), entries)?,
        e.lifecycle("update", None, entries)?,
        e.lifecycle("remove", Some(false), entries)?,
    ];
    target.fields = fields;
    target.methods = methods;
    Ok(())
}
