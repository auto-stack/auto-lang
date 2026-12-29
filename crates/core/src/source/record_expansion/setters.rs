//! Synthesize ordinary mutable instance methods for writable output fields.
use super::render;
use crate::atom_text::{Diagnostic, Span, Stage};
use crate::source::ast::{
    AssignTarget, Block, Expr, ExprKind, FnItem, Ident, Param, ParamMode, Receiver, Stmt, TypeAnn,
    TypeItem, TypeRef, TypeWord,
};
use std::collections::BTreeSet;

pub(super) fn generate(
    record: &mut TypeItem,
    output_name: &str,
    template: &str,
    span: Span,
) -> Result<(), Diagnostic> {
    if record.fields.iter().all(|f| f.readonly) {
        // Validate the template even when there are no setters to emit.
        render(template, output_name, Some(("x", 0)), span)?;
        return Ok(());
    }

    let mut reserved: BTreeSet<_> = record
        .fields
        .iter()
        .map(|f| f.name.name.clone())
        .chain(record.methods.iter().map(|m| m.name.name.clone()))
        .collect();
    let mut methods = Vec::new();
    for (index, field) in record.fields.iter().enumerate() {
        if field.readonly {
            continue;
        }
        let name = render(template, output_name, Some((&field.name.name, index)), span)?;
        if !reserved.insert(name.clone()) {
            return Err(Diagnostic::new(
                Stage::Bind,
                "source.cte.duplicate",
                format!("ct_setters would duplicate member `{name}`"),
                span,
            ));
        }

        let param = Ident {
            name: "value".into(),
            span,
        };
        let assign = Stmt::Assign {
            target: AssignTarget {
                base: Ident {
                    name: "self".into(),
                    span,
                },
                path: vec![Ident {
                    name: field.name.name.clone(),
                    span,
                }],
            },
            value: Expr {
                kind: ExprKind::Var(param.clone()),
                span,
            },
            span,
        };
        methods.push(FnItem {
            name: Ident { name, span },
            type_params: Vec::new(),
            params: vec![Param {
                name: param,
                ty: field.ty.clone(),
                mode: ParamMode::Default,
                default: None,
                span,
            }],
            ret: TypeAnn {
                kind: TypeRef::Builtin(TypeWord::Void),
                span,
            },
            owner: Some(record.name.clone()),
            receiver: Receiver::Mut,
            body: Block {
                stmts: vec![assign],
                span,
            },
            span,
            script: false,
            proto: false,
            test_attribute: None,
        });
    }
    // No partial publication if a later setter collides or fails to render.
    record.methods.extend(methods);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source::ast::{Item, Program};
    use crate::source::parser::parse_auto_program_for_instances;
    use crate::source::record_expansion::{expand, getters};
    use crate::source::META_CAPABILITY;

    fn record(program: &Program, name: &str) -> TypeItem {
        program
            .items
            .iter()
            .find_map(|item| match item {
                Item::Type(t) if t.name.name == name => Some(t.clone()),
                _ => None,
            })
            .expect("record")
    }

    #[test]
    fn setters_preserve_indices_types_and_write_the_projected_field() {
        let src = r#"
type Payload { key int }
#[ct_fields("{type}Row", "r_{field}")]
#[ct_setters("set_{index}_{field}")]
type Sample {
    #[readonly]
    weight int
    payload Payload
    active bool
}
"#;
        let (mut program, _, metadata) = parse_auto_program_for_instances(src).unwrap();
        expand(&mut program, &metadata, &[META_CAPABILITY.to_owned()]).unwrap();
        assert!(record(&program, "Sample").methods.is_empty());
        let row = record(&program, "SampleRow");
        assert_eq!(row.methods.len(), 2);
        assert!(matches!(&row.fields[1].ty.kind, TypeRef::Record(id) if id.name == "Payload"));
        for (index, method) in row.methods.iter().enumerate() {
            let field = &row.fields[index + 1];
            assert_eq!(
                method.name.name,
                ["set_1_r_payload", "set_2_r_active"][index]
            );
            assert_eq!(method.receiver, Receiver::Mut);
            assert_eq!(method.owner.as_ref(), Some(&row.name));
            assert_eq!(method.ret.kind, TypeRef::Builtin(TypeWord::Void));
            let [param] = method.params.as_slice() else {
                panic!("expected one parameter");
            };
            assert_eq!(param.ty, field.ty);
            assert_eq!(param.mode, ParamMode::Default);
            assert!(param.default.is_none());
            let [Stmt::Assign {
                target,
                value,
                span,
            }] = method.body.stmts.as_slice()
            else {
                panic!("expected a single assignment");
            };
            assert_eq!(target.base.name, "self");
            assert_eq!(target.path.len(), 1);
            assert_eq!(target.path[0].name, field.name.name);
            assert!(matches!(&value.kind, ExprKind::Var(id) if id == &param.name));
            assert_eq!(method.span.slice(src), "ct_setters");
            for generated in [
                *span,
                param.span,
                target.path[0].span,
                value.span,
                method.ret.span,
            ] {
                assert_eq!(generated, method.span);
            }
        }
    }

    #[test]
    fn conflicts_preserve_existing_getters_without_partial_setters() {
        let src = "type Point { x int\n y int }";
        let (program, _, _) = parse_auto_program_for_instances(src).unwrap();
        let mut row = record(&program, "Point");
        let span = row.name.span;
        getters::generate(&mut row, "Point", "read_{field}", span).unwrap();
        for template in ["{field}", "read_{field}", "fixed"] {
            let err = generate(&mut row, "Point", template, span).unwrap_err();
            assert_eq!(err.code, "source.cte.duplicate");
            assert_eq!(err.span, span);
            assert_eq!(row.methods.len(), 2);
            assert_eq!(row.methods[0].name.name, "read_x");
            assert_eq!(row.methods[1].name.name, "read_y");
        }
    }

    #[test]
    fn no_writable_fields_still_requires_a_valid_setter_template() {
        let src = "type Empty {}\ntype Frozen {\n    #[readonly]\n    weight int\n}";
        let (program, _, _) = parse_auto_program_for_instances(src).unwrap();
        for name in ["Empty", "Frozen"] {
            let mut row = record(&program, name);
            let span = row.name.span;
            generate(&mut row, name, "set_{field}", span).unwrap();
            let err = generate(&mut row, name, "set_{missing}", span).unwrap_err();
            assert_eq!(err.code, "source.cte.name");
            assert_eq!(err.span, span);
            assert!(row.methods.is_empty());
        }
    }
}
