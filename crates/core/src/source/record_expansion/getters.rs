//! Build ordinary read-only instance methods directly on the output record.
use super::render;
use crate::atom_text::{Diagnostic, Span, Stage};
use crate::source::ast::{Block, Expr, ExprKind, FnItem, Ident, Receiver, Stmt, TypeItem};
use std::collections::BTreeSet;

pub(super) fn generate(
    record: &mut TypeItem,
    output_name: &str,
    template: &str,
    span: Span,
) -> Result<(), Diagnostic> {
    if record.fields.is_empty() {
        // An empty input must not hide a malformed template.
        render(template, output_name, Some(("x", 0)), span)?;
        return Ok(());
    }

    let mut reserved: BTreeSet<_> = record
        .fields
        .iter()
        .map(|f| f.name.name.clone())
        .chain(record.methods.iter().map(|m| m.name.name.clone()))
        .collect();
    let mut methods = Vec::with_capacity(record.fields.len());
    for (index, field) in record.fields.iter().enumerate() {
        let name = render(template, output_name, Some((&field.name.name, index)), span)?;
        if !reserved.insert(name.clone()) {
            return Err(Diagnostic::new(
                Stage::Bind,
                "source.cte.duplicate",
                format!("ct_getters would duplicate member `{name}`"),
                span,
            ));
        }

        let receiver = Expr {
            kind: ExprKind::Var(Ident {
                name: "self".into(),
                span,
            }),
            span,
        };
        let value = Expr {
            kind: ExprKind::Field {
                base: Box::new(receiver),
                name: Ident {
                    name: field.name.name.clone(),
                    span,
                },
            },
            span,
        };
        methods.push(FnItem {
            name: Ident { name, span },
            type_params: Vec::new(),
            params: Vec::new(),
            // Use the resolved field and owner identities even when template
            // rendering uses a shorter, module-local name.
            ret: field.ty.clone(),
            owner: Some(record.name.clone()),
            receiver: Receiver::View,
            body: Block {
                stmts: vec![Stmt::Return { value, span }],
                span,
            },
            span,
            script: false,
            proto: false,
            test_attribute: None,
        });
    }
    // A collision in the last field must not publish earlier methods.
    record.methods.extend(methods);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source::ast::{Item, Program, TypeRef};
    use crate::source::parser::parse_auto_program_for_instances;
    use crate::source::record_expansion::expand;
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
    fn generated_views_read_the_corresponding_output_fields() {
        let src = r#"
type Payload { key int }
#[ct_fields("{type}Row", "r_{field}")]
#[ct_getters("get_{field}")]
type Envelope {
    left int
    right int
    payload Payload
}
"#;
        let (mut program, _, metadata) = parse_auto_program_for_instances(src).unwrap();
        expand(&mut program, &metadata, &[META_CAPABILITY.to_owned()]).unwrap();
        assert!(record(&program, "Envelope").methods.is_empty());
        let row = record(&program, "EnvelopeRow");
        assert_eq!(row.methods.len(), 3);
        assert_eq!(row.fields.len(), 3);
        assert!(matches!(&row.fields[2].ty.kind, TypeRef::Record(id) if id.name == "Payload"));
        for ((field, method), expected) in
            row.fields
                .iter()
                .zip(&row.methods)
                .zip(["r_left", "r_right", "r_payload"])
        {
            assert_eq!(field.name.name, expected);
            assert_eq!(method.name.name, format!("get_{expected}"));
            assert_eq!(method.owner.as_ref(), Some(&row.name));
            assert_eq!(method.receiver, Receiver::View);
            assert!(method.params.is_empty() && method.type_params.is_empty());
            assert_eq!(method.ret, field.ty);
            let [Stmt::Return { value, span }] = method.body.stmts.as_slice() else {
                panic!("expected a single return");
            };
            let ExprKind::Field { base, name } = &value.kind else {
                panic!("expected a field read");
            };
            assert_eq!(name.name, expected);
            assert!(matches!(&base.kind, ExprKind::Var(id) if id.name == "self"));
            assert_eq!(method.span, *span);
            assert_eq!(method.span, value.span);
            assert_eq!(method.span, base.span);
            assert_eq!(method.span.slice(src), "ct_getters");
        }
    }

    #[test]
    fn rendered_names_do_not_replace_qualified_owner_or_return_types() {
        let src = "type Payload { key int }\ntype Row { detail Payload }";
        let (program, _, _) = parse_auto_program_for_instances(src).unwrap();
        let mut row = record(&program, "Row");
        row.name.name = "pkg::target::Row".into();
        let TypeRef::Record(id) = &mut row.fields[0].ty.kind else {
            panic!("expected a nominal field");
        };
        id.name = "pkg::source::Payload".into();
        let span = Span {
            start: 500,
            end: 510,
        };
        generate(&mut row, "Row", "{type}_{index}_{field}", span).unwrap();
        let getter = &row.methods[0];
        assert_eq!(getter.name.name, "Row_0_detail");
        assert_eq!(getter.name.span, span);
        assert_eq!(getter.body.span, span);
        assert_eq!(getter.owner.as_ref(), Some(&row.name));
        assert_eq!(getter.ret, row.fields[0].ty);
    }

    #[test]
    fn duplicate_member_does_not_publish_partial_methods() {
        let src = "type Point { x int\n y int\n fn read_y() int { return .y } }";
        let (program, _, _) = parse_auto_program_for_instances(src).unwrap();
        let mut row = record(&program, "Point");
        let span = row.name.span;
        for template in ["{field}", "fixed", "read_{field}"] {
            let err = generate(&mut row, "Point", template, span).unwrap_err();
            assert_eq!(err.code, "source.cte.duplicate");
            assert_eq!(err.span, span);
            assert_eq!(row.methods.len(), 1);
            assert_eq!(row.methods[0].name.name, "read_y");
        }
    }

    #[test]
    fn empty_input_still_checks_the_getter_template() {
        let src = r#"
#[ct_getters("get_{missing}")]
#[ct_fields("{type}Row", "r_{field}")]
type Empty {}
"#;
        let (mut program, _, metadata) = parse_auto_program_for_instances(src).unwrap();
        let err = expand(&mut program, &metadata, &[META_CAPABILITY.to_owned()]).unwrap_err();
        assert_eq!(err.code, "source.cte.name");
        assert_eq!(err.span.slice(src), "ct_getters");
        assert_eq!(program.items.len(), 1);
    }
}
