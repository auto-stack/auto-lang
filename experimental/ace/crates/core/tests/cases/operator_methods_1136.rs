//! PLAN-1136: binary arithmetic operator methods on the ordinary Auto face.
//!
//! An `ext` block declares `fn `+`(rhs T) R`; the infix `a + b` binds in the
//! shared resolver to the one declared slot for the right operand's static
//! type and lowers as the ordinary instance call `a.<method>(b)`. Builtin
//! arithmetic keeps its binary nodes, and the Python-object left operand
//! keeps its own path (exercised on the AV lane by the shared corpus).

use ace_core::atom_text::{Diagnostic, Stage};
use ace_core::hir::{DefKind, ExprKind, Stmt};
use ace_core::source::compile_language_source;
use ace_core::source::{parse_program_with, SourceProfile};
use ace_core::verify::CheckedModule;

const CAPS: [&str; 1] = ["ac.source.language.av/v1"];

/// A scalar-carrying record with three operator slots: `*` and `+` over
/// another `Tensor`, and `+` over a `float`.
const TENSOR: &str = "\
type Tensor { v float }
ext Tensor {
    fn `*`(rhs Tensor) Tensor { return Tensor { v: .v * rhs.v } }
    fn `+`(rhs float) Tensor { return Tensor { v: .v + rhs } }
    fn `+`(rhs Tensor) Tensor { return Tensor { v: .v + rhs.v } }
}
";

fn compile(src: &str) -> Result<CheckedModule, Vec<Diagnostic>> {
    let caps: Vec<String> = CAPS.iter().map(|c| c.to_string()).collect();
    compile_language_source(src, "main.as", &caps).map(|c| c.checked)
}

/// `main` with two tensors `x1 = 2.0`, `x2 = 3.0` and `var r = <expr>`.
fn main_with(expr: &str) -> String {
    format!(
        "{TENSOR}fn main() int {{\n    var x1 = Tensor {{ v: 2.0 }}\n    var x2 = Tensor {{ v: 3.0 }}\n    var r = {expr}\n    return 0\n}}\n"
    )
}

/// The single diagnostic of a rejected program, with the source text it
/// covers.
fn reject(src: &str) -> (Diagnostic, String) {
    let diags = compile(src).expect_err("the program must be rejected");
    let mut diagnostics = diags.into_iter();
    let diag = diagnostics.next().expect("a diagnostic");
    assert!(
        diagnostics.next().is_none(),
        "expected exactly one diagnostic"
    );
    let text = src[diag.span.start..diag.span.end].to_string();
    (diag, text)
}

/// The body of `main`.
fn main_body(checked: &CheckedModule) -> &ace_core::hir::Body {
    let module = &checked.bundle().modules[0];
    let entry = module
        .defs
        .iter()
        .find_map(|def| match &def.kind {
            DefKind::Function { name, body, .. } if name == "sf_main" => Some(*body),
            _ => None,
        })
        .expect("main");
    &module.bodies[entry.0 as usize]
}

/// Source names of the method and function calls of `main`, in expression
/// order — the owner-qualified name every target derives from the symbol.
fn callee_names(checked: &CheckedModule) -> Vec<String> {
    let module = &checked.bundle().modules[0];
    calls(checked)
        .iter()
        .map(|(_, call)| match &call.kind {
            ExprKind::Call { callee, .. } => module.defs[callee.0 as usize]
                .name_for_diagnostic()
                .to_string(),
            _ => unreachable!("a call"),
        })
        .collect()
}

/// The call expressions of `main` with their expression indexes.
fn calls(checked: &CheckedModule) -> Vec<(usize, ace_core::hir::Expr)> {
    main_body(checked)
        .exprs
        .iter()
        .enumerate()
        .filter(|(_, expr)| matches!(expr.kind, ExprKind::Call { .. }))
        .map(|(index, expr)| (index, expr.clone()))
        .collect()
}

/// The expression an argument value reads through its `BorrowView`.
fn root(body: &ace_core::hir::Body, expr: ace_core::hir::ExprId) -> usize {
    match &body.exprs[expr.0 as usize].kind {
        ExprKind::BorrowView { base } => base.0 as usize,
        _ => expr.0 as usize,
    }
}

/// Evaluate the integer expression tree of a `let` in `main` — constants
/// and builtin i32 arithmetic only; anything else is a failure.
fn eval(body: &ace_core::hir::Body, expr: ace_core::hir::ExprId) -> i32 {
    match &body.exprs[expr.0 as usize].kind {
        ExprKind::Constant { value } => *value,
        ExprKind::Binary { op, lhs, rhs, .. } => {
            let (l, r) = (eval(body, *lhs), eval(body, *rhs));
            let op = format!("{op:?}");
            match op.as_str() {
                "MulI32" => l * r,
                "AddI32" => l + r,
                "SubI32" => l - r,
                "DivI32" => l / r,
                other => panic!("unexpected operator {other}"),
            }
        }
        other => panic!("expected a builtin integer expression, found {other:?}"),
    }
}

/// `let` initializers of `main` as `(local index, value expression)`.
fn lets(body: &ace_core::hir::Body) -> Vec<(usize, ace_core::hir::ExprId)> {
    body.blocks[body.entry.0 as usize]
        .stmts
        .iter()
        .filter_map(|stmt| match stmt {
            Stmt::Let { local, value } => Some((local.0 as usize, *value)),
            _ => None,
        })
        .collect()
}

/// V-01: builtin arithmetic is unchanged — the same builtin binary nodes,
/// precedence and left associativity, and no method call anywhere.
#[test]
fn builtin_arithmetic_keeps_its_binary_nodes_and_precedence() {
    let checked = compile(
        "fn main() int {\n    var a = 2 + 3 * 4\n    var b = (2 + 3) * 4\n    var c = 8 / 4 / 2\n    return 0\n}\n",
    )
    .expect("builtin arithmetic compiles");
    let body = main_body(&checked);
    let values: Vec<i32> = lets(body)
        .iter()
        .map(|(_, value)| eval(body, *value))
        .collect();
    assert_eq!(values, [14, 20, 1]);
    assert!(
        callee_names(&checked).is_empty(),
        "builtin arithmetic must not call a method"
    );
    // `a + b` binds as `(a + b)`: the right operand is the `*` node.
    let (_, first) = lets(body)[0];
    let ExprKind::Binary { rhs, .. } = &body.exprs[first.0 as usize].kind else {
        panic!("`2 + 3 * 4` is a binary node");
    };
    assert!(matches!(
        &body.exprs[rhs.0 as usize].kind,
        ExprKind::Binary { op, .. } if format!("{op:?}") == "MulI32"
    ));
}

/// V-02: the infix operators bind to the slot of the right operand's static
/// type; each call takes the receiver first, then the operand.
#[test]
fn infix_operators_bind_to_the_slot_of_the_right_operand_type() {
    let src = main_with("x1 * x2 + 1.0 + x2");
    let checked = compile(&src).expect("operator methods compile");
    assert_eq!(
        callee_names(&checked),
        [
            "sm_Tensor___operator_mul_Tensor",
            "sm_Tensor___operator_add_float",
            "sm_Tensor___operator_add_Tensor",
        ]
    );
    let module = &checked.bundle().modules[0];
    let body = main_body(&checked);
    let calls = calls(&checked);
    // left associativity: ((x1 * x2) + 1.0) + x2 — the receiver of the
    // last `+` is the result of the previous `+`
    let ExprKind::Call {
        callee, eval_args, ..
    } = &calls[2].1.kind
    else {
        unreachable!("a call")
    };
    assert!(matches!(
        &module.defs[callee.0 as usize].kind,
        DefKind::Method { name, .. } if name == "sm_Tensor___operator_add_Tensor"
    ));
    assert_eq!(eval_args.len(), 2);
    assert_eq!(root(body, eval_args[0]), calls[1].0);
}

/// V-01: a record without operator methods keeps its ordinary arithmetic
/// path (no operator diagnostic is invented for it).
#[test]
fn a_record_without_operator_methods_keeps_its_ordinary_path() {
    let diags = compile(
        "type Plain { v int }\nfn main() int {\n    var a = Plain { v: 1 }\n    var b = a + a\n    return 0\n}\n",
    )
    .expect_err("record operands are refused by the ordinary arithmetic rule");
    assert!(
        diags.iter().all(|d| d.code == "source.type-mismatch"),
        "{diags:?}"
    );
}

/// V-03: the declaration is admitted only as a readonly instance method
/// with one right-hand operand, inside an `ext` block, for `+ - * /`.
#[test]
fn operator_declarations_are_admitted_in_one_shape_only() {
    let placement = "an operator method is a readonly instance method declared in an `ext` block";
    for (label, src) in [
        (
            "type body",
            "type Tensor { v float\n    fn `+`(rhs float) Tensor { return self }\n}\nfn main() int { return 0 }\n",
        ),
        (
            "free function",
            "fn `+`(rhs int) int { return rhs }\nfn main() int { return 0 }\n",
        ),
        (
            "static",
            "type Tensor { v float }\next Tensor {\n    static fn `+`(rhs int) int { return rhs }\n}\nfn main() int { return 0 }\n",
        ),
        (
            "mutable receiver",
            "type Tensor { v float }\next Tensor {\n    mut fn `+`(rhs int) int { return rhs }\n}\nfn main() int { return 0 }\n",
        ),
    ] {
        let (diag, at) = reject(src);
        assert_eq!((diag.stage, diag.code.as_str()), (Stage::Text, "source.operator-method"), "{label}");
        assert_eq!(diag.message, placement, "{label}");
        assert_eq!(at, "`+`", "{label}");
    }
    let (diag, _) = reject(
        "type Tensor { v float }\next Tensor {\n    fn `+`(rhs int, other int) int { return rhs }\n}\nfn main() int { return 0 }\n",
    );
    assert_eq!(diag.code, "source.operator-method");
    assert_eq!(
        diag.message,
        "an operator method takes exactly one right-hand operand"
    );
    let (diag, at) = reject(
        "type Tensor { v float }\next Tensor {\n    fn `%`(rhs int) int { return rhs }\n}\nfn main() int { return 0 }\n",
    );
    assert_eq!(
        (diag.stage, diag.code.as_str()),
        (Stage::Text, "source.operator-method")
    );
    assert_eq!(at, "`%`");
    // The stems belong to the operator syntax: a plain method cannot take one.
    let (diag, at) = reject(
        "type Tensor { v float }\next Tensor {\n    fn __operator_add_float(rhs float) Tensor { return self }\n}\nfn main() int { return 0 }\n",
    );
    assert_eq!(diag.code, "source.operator-method");
    assert_eq!(at, "__operator_add_float");
}

/// The operator name is Auto-face syntax only: every frozen profile keeps
/// rejecting the backtick at the lexer.
#[test]
fn the_operator_name_is_auto_face_syntax_only() {
    assert!(parse_program_with(TENSOR, SourceProfile::Auto).is_ok());
    for profile in [SourceProfile::Aggregates, SourceProfile::Record] {
        let diag = parse_program_with(TENSOR, profile).expect_err("a frozen profile");
        assert_eq!(
            (diag.stage, diag.code.as_str()),
            (Stage::Text, "source.lex")
        );
    }
}

/// An extension of a non-record type is refused — no operator can be
/// declared on a builtin.
#[test]
fn an_operator_cannot_be_declared_on_a_builtin_type() {
    // a builtin word is not a record name: the `ext` item is outside the face
    let src =
        "ext float {\n    fn `+`(rhs float) float { return rhs }\n}\nfn main() int { return 0 }\n";
    let diags = compile(src).expect_err("an operator on a builtin is refused");
    let at = |d: &Diagnostic| &src[d.span.start..d.span.end];
    assert!(
        diags
            .iter()
            .any(|d| d.stage == Stage::Text && at(d) == "ext"),
        "{diags:?}"
    );
    // the ordinary `ext` of an unknown name is refused the same way
    let src =
        "ext Nope {\n    fn `+`(rhs float) float { return rhs }\n}\nfn main() int { return 0 }\n";
    let diags = compile(src).expect_err("an operator on an unknown type is refused");
    assert!(
        diags
            .iter()
            .any(|d| d.stage == Stage::Text && d.message.contains("unknown type `Nope`")),
        "{diags:?}"
    );
}

/// V-03: an operand type with no slot, an undeclared operator and a dot
/// call are each refused by name at the bind stage.
#[test]
fn unbound_operator_uses_are_refused_by_name() {
    let cases: [(&str, String, &str, &str); 4] = [
        (
            "no slot for the operand type",
            main_with("x1 + 1"),
            "source.operator-unbound",
            "x1 + 1",
        ),
        (
            "undeclared operator",
            main_with("x1 - x2"),
            "source.operator-unbound",
            "x1 - x2",
        ),
        (
            "no extension on a builtin left operand",
            main_with("1.0 + x1"),
            "source.type-mismatch",
            "1.0 + x1",
        ),
        (
            "dot call",
            main_with("x1.__operator_add_float(1.0)"),
            "source.operator-method",
            "__operator_add_float",
        ),
    ];
    for (label, src, code, at) in cases {
        let (diag, text) = reject(&src);
        assert_eq!(diag.stage, Stage::Bind, "{label}");
        assert_eq!(diag.code, code, "{label}");
        assert_eq!(text, at, "{label}");
    }
    let (diag, _) = reject(&main_with("x1 + 1"));
    assert_eq!(
        diag.message,
        "no `+` of `Tensor` takes a right operand of type `i32` (declared for f32, record)"
    );
    let (diag, _) = reject(&main_with("x1 - x2"));
    assert_eq!(diag.message, "operator `-` is not defined for `Tensor`");
}

/// V-03: two visible definitions of one slot are an ambiguity that names a
/// candidate location; the same declaration twice is the ordinary duplicate.
#[test]
fn two_definitions_of_one_slot_are_an_ambiguity() {
    let src = "type Tensor { v float }\ntype Scalar = float\next Tensor {\n    fn `+`(rhs float) Tensor { return self }\n    fn `+`(rhs Scalar) Tensor { return self }\n}\nfn main() int {\n    var x = Tensor { v: 1.0 }\n    var y = x + 2.0\n    return 0\n}\n";
    let (diag, at) = reject(src);
    assert_eq!(
        (diag.stage, diag.code.as_str()),
        (Stage::Bind, "source.operator-ambiguous")
    );
    assert_eq!(
        diag.message,
        "operator `+` of `Tensor` for a right operand of type `f32` is declared more than once"
    );
    assert_eq!(at, "fn `+`(rhs float) Tensor { return self }");

    let src = "type Tensor { v float }\next Tensor {\n    fn `+`(rhs float) Tensor { return self }\n}\next Tensor {\n    fn `+`(rhs float) Tensor { return self }\n}\nfn main() int { return 0 }\n";
    let (diag, at) = reject(src);
    assert_eq!(
        (diag.stage, diag.code.as_str()),
        (Stage::Text, "source.duplicate")
    );
    assert_eq!(
        diag.message,
        "operator method `+` is declared more than once for type `Tensor`"
    );
    assert_eq!(at, "`+`");
}

/// An alias declares its own slot; the binder matches the resolved operand
/// type, so the aliased spelling binds a `float` operand.
#[test]
fn an_alias_declares_a_slot_that_matches_the_resolved_operand_type() {
    let src = "type Tensor { v float }\ntype Scalar = float\next Tensor {\n    fn `+`(rhs Scalar) Tensor { return self }\n}\nfn main() int {\n    var x = Tensor { v: 1.0 }\n    var y = x + 2.0\n    return 0\n}\n";
    let checked = compile(src).expect("the aliased slot compiles");
    assert_eq!(callee_names(&checked), ["sm_Tensor___operator_add_Scalar"]);
}

/// V-02: the bound call takes `x1` as its readonly receiver and `x2` as its
/// readonly operand — the left operand is the receiver.
#[test]
fn the_left_operand_is_the_receiver_of_the_bound_call() {
    let checked = compile(&main_with("x1 * x2")).expect("compiles");
    let body = main_body(&checked);
    let calls = calls(&checked);
    assert_eq!(calls.len(), 1, "one operator call");
    let (_, call) = &calls[0];
    let ExprKind::Call {
        eval_args,
        bindings,
        ..
    } = &call.kind
    else {
        unreachable!("a call")
    };
    assert_eq!(eval_args.len(), 2);
    assert_eq!(bindings.len(), 2);
    assert!(bindings.iter().all(|b| !b.moved), "a readonly call");
    // receiver: `x1` (local 0) viewed; operand: `x2` (local 1) viewed
    let (receiver, operand) = (root(body, eval_args[0]), root(body, eval_args[1]));
    assert_eq!(
        body.exprs[receiver].kind,
        ExprKind::ReadLocal {
            local: ace_core::hir::LocalId(0)
        }
    );
    assert_eq!(
        body.exprs[operand].kind,
        ExprKind::ReadLocal {
            local: ace_core::hir::LocalId(1)
        }
    );
}

/// A frozen profile has no operator methods: a method whose name merely
/// looks like one stays an ordinary method there, callable by its name.
#[test]
fn frozen_profiles_keep_operator_looking_names_ordinary() {
    use ace_core::source::compile_record_source;
    let src = "type Heap { ptr int\n    fn __operator_add(by int) int { return .ptr + by }\n}\next Heap {\n    fn __operator_sub(by int) int { return .ptr - by }\n}\nfn main() int {\n    let h Heap = Heap { ptr: 40 }\n    return h.__operator_add(2) - h.__operator_sub(1)\n}\n";
    let compiled =
        compile_record_source(src, "rec.at", &[]).expect("ordinary methods on the record profile");
    assert!(
        compiled.atom_text.contains("__operator_add"),
        "{}",
        compiled.atom_text
    );
    // the Auto face keeps the stems for the operator syntax
    let diags = compile(src).expect_err("the stems are reserved on the Auto face");
    assert!(
        diags.iter().any(|d| d.code == "source.operator-method"),
        "{diags:?}"
    );
    // A frozen profile's duplicate keeps its ordinary wording: the name is not
    // an operator there, so the message must not call it one.
    let dup = "type Heap { ptr int }\next Heap {\n    fn __operator_add(by int) int { return .ptr + by }\n}\next Heap {\n    fn __operator_add(by int) int { return .ptr }\n}\nfn main() int { return 0 }\n";
    let diags = compile_record_source(dup, "rec.at", &[]).expect_err("a duplicate method");
    let diag = diags
        .iter()
        .find(|d| d.code == "source.duplicate")
        .unwrap_or_else(|| panic!("{diags:?}"));
    assert_eq!(
        diag.message,
        "`fn __operator_add` is declared more than once for type `Heap`"
    );
}

/// V-03: a nested `fn` item is not an `ext` member, so an operator name there
/// takes the named placement refusal — the backtick spelling never reaches the
/// generated Atom text (which would fail to re-bind).
#[test]
fn a_nested_function_cannot_declare_an_operator_method() {
    let (diag, at) =
        reject("fn main() int {\n    fn `+`(rhs int) int { return rhs }\n    return 0\n}\n");
    assert_eq!(
        (diag.stage, diag.code.as_str()),
        (Stage::Text, "source.operator-method")
    );
    assert_eq!(
        diag.message,
        "an operator method is a readonly instance method declared in an `ext` block"
    );
    assert_eq!(at, "`+`");
}

/// The right operand is named by its declared builtin word or nominal record
/// name; every other annotation kind is refused by name, so a slot's identity
/// never depends on the annotation's shape or byte position.
#[test]
fn the_operand_annotation_is_a_builtin_or_a_record() {
    for (label, operand) in [
        ("generic", "List<int>"),
        ("tuple", "(int, int)"),
        ("closure", "fn(int) int"),
        ("omitted", ""),
    ] {
        let src = format!(
            "type Tensor {{ v float }}\next Tensor {{\n    fn `+`(rhs {operand}) Tensor {{ return self }}\n}}\nfn main() int {{ return 0 }}\n"
        );
        let (diag, at) = reject(&src);
        assert_eq!(
            (diag.stage, diag.code.as_str()),
            (Stage::Text, "source.operator-method"),
            "{label}"
        );
        assert_eq!(
            diag.message, "an operator method's right operand is a builtin type or a record type",
            "{label}"
        );
        assert_eq!(at, "`+`", "{label}");
    }
}

/// The reserved stems are refused at every declaration site — spec members and
/// prototypes included — so no route can claim a name and then bind as a slot.
#[test]
fn reserved_operator_names_are_refused_at_every_declaration_site() {
    let reserved = "names starting with `__operator_` belong to operator methods (write `fn `+`(rhs T) R` in an `ext` block)";
    for (label, src) in [
        (
            "spec member",
            "spec Arith { fn __operator_add_float(rhs float) Tensor { return self } }\ntype Tensor as Arith { v float }\nfn main() int { return 0 }\n",
        ),
        (
            "prototype",
            "type Tensor { v float }\nfn __operator_add_float(rhs float) Tensor;\nfn main() int { return 0 }\n",
        ),
    ] {
        let (diag, at) = reject(src);
        assert_eq!(
            (diag.stage, diag.code.as_str()),
            (Stage::Text, "source.operator-method"),
            "{label}"
        );
        assert_eq!(diag.message, reserved, "{label}");
        assert_eq!(at, "__operator_add_float", "{label}");
    }
}

/// A type-qualified name is refused like the dot call: the operator is the only
/// entry, on the value and on the type name alike.
#[test]
fn an_operator_method_is_not_reachable_by_its_type_name() {
    let src = main_with("Tensor.__operator_add_float(1.0)");
    let diags = compile(&src).expect_err("an operator method is not a static method");
    let diag = diags
        .iter()
        .find(|d| d.code == "source.operator-method")
        .unwrap_or_else(|| panic!("{diags:?}"));
    assert_eq!(diag.stage, Stage::Bind);
    assert_eq!(
        diag.message,
        "operator method `+` is called by its operator (`a + b`), not by name"
    );
}
