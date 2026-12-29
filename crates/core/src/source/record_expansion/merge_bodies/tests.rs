use super::*;
use crate::source::ast::Item;
use crate::source::parser::parse_auto_program_for_instances;

fn fixture() -> (TypeItem, TypeItem, TypeItem, TypeItem, Span) {
    let src = r#"
type Layout { bias int; n int }
type Row { r_bias int; r_n int }
type Left {
    n int
    bias int
    mut fn step(delta int) void {
        let value = self.bias + delta
        if value < 0 { return }
        self.n = value
    }
    fn score(x int) int {
        if x > 0 { return self.n }
        return self.bias
    }
}
type Right {
    n int
    mut fn step(factor int) void {
        var value = factor
        value = value + 1
        self.n = value
    }
}
"#;
    let (program, _, _) = parse_auto_program_for_instances(src).unwrap();
    let [Item::Type(layout), Item::Type(row), Item::Type(a), Item::Type(b)] =
        program.items.as_slice()
    else {
        panic!("four record declarations")
    };
    (
        layout.clone(),
        row.clone(),
        a.clone(),
        b.clone(),
        Span {
            start: 901,
            end: 909,
        },
    )
}

#[test]
fn rebases_fields_and_scopes_bare_returns_to_one_component() {
    let (layout, mut row, a, b, span) = fixture();
    generate(
        &layout,
        &mut row,
        "apply",
        &[(&a, &a.methods[0]), (&b, &b.methods[0])],
        span,
    )
    .unwrap();
    let f = &row.methods[0];
    assert_eq!(f.span, span);
    assert_eq!(f.owner.as_ref(), Some(&row.name));
    let [Stmt::Loop { body: first, .. }, Stmt::Loop { body: second, .. }] = f.body.stmts.as_slice()
    else {
        panic!("two isolated bodies")
    };
    let [Stmt::Let { name: x, value, .. }, Stmt::If { then, .. }, Stmt::Assign {
        target,
        value: read,
        ..
    }, Stmt::Break { .. }] = first.stmts.as_slice()
    else {
        panic!("scoped write")
    };
    assert!(matches!(then.stmts.as_slice(), [Stmt::Break { .. }]));
    assert_eq!(target.path[0].name, "r_n");
    assert!(matches!(&read.kind,ExprKind::Var(v) if v==x));
    let ExprKind::Binary { lhs, rhs, .. } = &value.kind else {
        panic!("sum")
    };
    assert!(matches!(&lhs.kind,ExprKind::Field{name,..} if name.name=="r_bias"));
    assert!(matches!(&rhs.kind,ExprKind::Var(v) if v==&f.params[0].name));
    let [Stmt::Let {
        name: y,
        value,
        mutable: true,
        ..
    }, Stmt::Assign { target, .. }, Stmt::Assign { value: read, .. }, Stmt::Break { .. }] =
        second.stmts.as_slice()
    else {
        panic!("mutable local")
    };
    assert_ne!(x, y);
    assert_ne!(x, &f.params[0].name);
    assert_eq!(&target.base, y);
    assert!(target.path.is_empty());
    assert!(matches!(&read.kind,ExprKind::Var(v) if v==y));
    assert!(matches!(&value.kind,ExprKind::Var(v) if v==&f.params[0].name));
}

#[test]
fn value_returns_do_not_become_component_exits() {
    let (layout, mut row, a, _, span) = fixture();
    generate(&layout, &mut row, "total", &[(&a, &a.methods[1])], span).unwrap();
    let f = &row.methods[0];
    assert_eq!(f.receiver, Receiver::View);
    let [Stmt::If { then, .. }, Stmt::Return { value, .. }] = f.body.stmts.as_slice() else {
        panic!("retained returns")
    };
    assert!(matches!(then.stmts.as_slice(), [Stmt::Return { .. }]));
    assert!(matches!(&value.kind,ExprKind::Field{name,..} if name.name=="r_bias"));
}

#[test]
fn bad_write_or_capture_cannot_publish_a_partial_merge() {
    let (mut layout, mut row, a, mut b, span) = fixture();
    let reject = |layout: &TypeItem, row: &mut TypeItem, b: &TypeItem| {
        let e = generate(
            layout,
            row,
            "apply",
            &[(&a, &a.methods[0]), (b, &b.methods[0])],
            span,
        )
        .unwrap_err();
        assert_eq!(e.code, "source.cte.method");
        assert_eq!(e.span, span);
        assert!(row.methods.is_empty());
    };
    layout.fields[1].readonly = true;
    reject(&layout, &mut row, &b);
    layout.fields[1].readonly = false;
    b.fields[0].readonly = true;
    reject(&layout, &mut row, &b);
    b.fields[0].readonly = false;
    // The second component may not refer to the first component's value.
    b.methods[0].body.stmts.drain(0..2);
    reject(&layout, &mut row, &b);
}

#[test]
fn budget_includes_generated_loop_and_fallthrough_exit() {
    let (layout, mut row, _, mut b, span) = fixture();
    let src = b.methods[0].body.stmts[2].clone();
    let Stmt::Assign { target, .. } = src else {
        panic!("write")
    };
    let write = Stmt::Assign {
        target,
        value: Expr {
            kind: ExprKind::IntLit(1),
            span,
        },
        span,
    };
    b.methods[0].body.stmts = vec![write.clone(); 127];
    generate(&layout, &mut row, "fits", &[(&b, &b.methods[0])], span).unwrap();
    b.methods[0].body.stmts.push(write);
    let e = generate(&layout, &mut row, "overflow", &[(&b, &b.methods[0])], span).unwrap_err();
    assert_eq!(e.code, "source.cte.budget");
    assert_eq!(e.span, span);
    assert_eq!(row.methods.len(), 1);
}
