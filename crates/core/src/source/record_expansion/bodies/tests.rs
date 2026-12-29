use super::*;
use crate::source::ast::Item;
use crate::source::parser::parse_auto_program_for_instances;

fn records() -> (TypeItem, TypeItem, Span) {
    let text = r#"
type Reading {
    n int
    fn adjust(offset int) int { return self.n - offset }
    mut fn grow(x int) void { self.n = self.n + x }
    mut fn scale(k int) { self.n = self.n * k }
    mut fn reset() void { self.n = 0 }
}
type ResultRow {
    cell int
}
"#;
    let (program, _, _) = parse_auto_program_for_instances(text).unwrap();
    let [Item::Type(input), Item::Type(output)] = program.items.as_slice() else {
        panic!("two records expected");
    };
    (
        input.clone(),
        output.clone(),
        Span {
            start: 501,
            end: 511,
        },
    )
}

#[test]
fn rewrites_instance_reads_and_keeps_only_the_chosen_method() {
    let (input, mut output, span) = records();
    generate(&input, &mut output, "evaluate", &["adjust".into()], span).unwrap();
    let [method] = output.methods.as_slice() else {
        panic!("expected one view")
    };
    assert_eq!(method.receiver, Receiver::View);
    assert!(int(&method.ret));
    assert_eq!(method.owner.as_ref(), Some(&output.name));
    assert_eq!(method.name.name, "evaluate");
    let [Stmt::Return { value, .. }] = method.body.stmts.as_slice() else {
        panic!("return")
    };
    let ExprKind::Binary {
        op: BinOp::Sub,
        lhs,
        rhs,
    } = &value.kind
    else {
        panic!("subtract")
    };
    let ExprKind::Field { base, name } = &lhs.kind else {
        panic!("field")
    };
    assert!(matches!(&base.kind, ExprKind::Var(id) if id.name == "self"));
    assert_eq!(name.name, "cell");
    assert_eq!(name.span, span);
    assert!(matches!(&rhs.kind, ExprKind::Var(id) if id == &method.params[0].name));
    assert_eq!(input.methods[0].params[0].name.name, "offset");
}

#[test]
fn combines_writes_in_request_order_and_rebinds_a_second_projection() {
    let (input, mut output, span) = records();
    generate(
        &input,
        &mut output,
        "step",
        &["scale".into(), "grow".into()],
        span,
    )
    .unwrap();
    let mut next = output.clone();
    next.name.name = "Wire".into();
    next.fields[0].name.name = "p0".into();
    next.methods.clear();
    let next_span = Span {
        start: 901,
        end: 911,
    };
    generate(&output, &mut next, "step", &["step".into()], next_span).unwrap();
    let method = &next.methods[0];
    assert_eq!(method.owner.as_ref(), Some(&next.name));
    assert_eq!(method.receiver, Receiver::Mut);
    assert_eq!(method.ret.kind, TypeRef::Builtin(TypeWord::Void));
    assert_eq!(method.params.len(), 1);
    assert_eq!(method.body.stmts.len(), 2);
    for (stmt, expected) in method.body.stmts.iter().zip([BinOp::Mul, BinOp::Add]) {
        let Stmt::Assign {
            target,
            value,
            span,
        } = stmt
        else {
            panic!("assignment")
        };
        assert_eq!(*span, next_span);
        assert_eq!(target.base.name, "self");
        assert_eq!(target.path[0].name, "p0");
        let ExprKind::Binary { op, lhs, rhs } = &value.kind else {
            panic!("binary")
        };
        assert_eq!(*op, expected);
        assert!(matches!(&lhs.kind, ExprKind::Field { name, .. } if name == &target.path[0]));
        assert!(matches!(&rhs.kind, ExprKind::Var(id) if id == &method.params[0].name));
    }
}

#[test]
fn a_late_invalid_source_or_collision_cannot_publish_partial_writes() {
    let (mut input, mut output, span) = records();
    for (name, second, code) in [
        ("step", "reset", "source.cte.method"),
        ("step", "grow", "source.cte.duplicate"),
        ("cell", "scale", "source.cte.duplicate"),
        ("step", "{type}", "source.cte.name"),
        ("step", "absent", "source.cte.method"),
    ] {
        let err = generate(
            &input,
            &mut output,
            name,
            &["grow".into(), second.into()],
            span,
        )
        .unwrap_err();
        assert_eq!(err.code, code);
        assert_eq!(err.span, span);
        assert!(output.methods.is_empty());
    }
    input.methods.push(input.methods[1].clone());
    let err = generate(&input, &mut output, "step", &["grow".into()], span).unwrap_err();
    assert_eq!(err.code, "source.cte.method");
    assert!(output.methods.is_empty());
}

#[test]
fn node_budget_is_shared_across_selected_methods() {
    let (mut input, mut output, span) = records();
    // Each of the two methods contributes 16 statements with three expression nodes each.
    for method in &mut input.methods[1..3] {
        method.body.stmts = vec![method.body.stmts[0].clone(); 16];
    }
    let inputs = ["grow".into(), "scale".into()];
    generate(&input, &mut output, "fits", &inputs, span).unwrap();
    assert_eq!(output.methods[0].body.stmts.len(), 32);
    let extra = input.methods[1].body.stmts[0].clone();
    input.methods[2].body.stmts.push(extra);
    let err = generate(&input, &mut output, "overflow", &inputs, span).unwrap_err();
    assert_eq!(err.code, "source.cte.budget");
    assert_eq!(err.span, span);
    assert_eq!(output.methods.len(), 1);
}
