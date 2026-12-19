//! PLAN-018 Wave 2 conformance & deep-nesting stress tests:
//! typed/radix/float/signed-MIN literals, unary/binary/bitwise/`??` operators,
//! postfix chains, `is` pattern matching, and 260-level deep nesting.

use ace_core::source::ast::{ExprKind, Item, MatchPattern, Stmt, TypeWord};
use ace_core::source::cst::{parse_front, FrontBudget, FrontKind, FrontOutcome, FrontRequest};
use ace_core::source::SourceProfile;

fn parse_auto(src: &str) -> FrontOutcome {
    parse_front(FrontRequest {
        src,
        profile: SourceProfile::Auto,
        kind: FrontKind::WholeModule,
        budget: FrontBudget::WORK_OWNED_64MIB,
    })
}

fn first_diag_code(outcome: &FrontOutcome) -> (String, String) {
    match outcome {
        FrontOutcome::Diag(ds) => {
            let d = ds.first().expect("at least one diagnostic");
            (d.stage.as_str().to_string(), d.code.clone())
        }
        other => panic!("expected diagnostic, got {other:?}"),
    }
}

#[test]
fn p018_w2_typed_radix_float_and_signed_min_literals() {
    let src = concat!(
        "fn main() int {\n",
        "    let a i64 = -9223372036854775808i64\n",
        "    let b i8 = -128i8\n",
        "    let c u8 = 0xFFu8\n",
        "    let d u32 = 0b1010u32\n",
        "    let e f32 = 3.14f32\n",
        "    let f f64 = 2.5f64\n",
        "    return 0\n",
        "}\n",
    );
    match parse_auto(src) {
        FrontOutcome::Ok(ok) => {
            let Item::Fn(main) = &ok.program.items[0] else {
                panic!("expected fn main");
            };
            assert!(matches!(
                &main.body.stmts[0],
                Stmt::Let { value, .. } if matches!(value.kind, ExprKind::TypedLit { ty: TypeWord::I64, bits: 0x8000_0000_0000_0000 })
            ));
            assert!(matches!(
                &main.body.stmts[1],
                Stmt::Let { value, .. } if matches!(value.kind, ExprKind::TypedLit { ty: TypeWord::I8, bits: 0x80 })
            ));
            assert!(matches!(
                &main.body.stmts[2],
                Stmt::Let { value, .. } if matches!(value.kind, ExprKind::TypedLit { ty: TypeWord::U8, bits: 0xFF })
            ));
            assert!(matches!(
                &main.body.stmts[3],
                Stmt::Let { value, .. } if matches!(value.kind, ExprKind::TypedLit { ty: TypeWord::U32, bits: 0b1010 })
            ));
            assert!(matches!(
                &main.body.stmts[4],
                Stmt::Let { value, .. } if matches!(value.kind, ExprKind::TypedLit { ty: TypeWord::Float, .. })
            ));
            assert!(matches!(
                &main.body.stmts[5],
                Stmt::Let { value, .. } if matches!(value.kind, ExprKind::TypedLit { ty: TypeWord::Double, .. })
            ));
        }
        other => panic!("expected Ok for typed literals, got {other:?}"),
    }

    // Negative controls: unsigned negative & i32 overflow
    let (s1, c1) = first_diag_code(&parse_auto("fn main() int { let x u8 = -1u8\n return 0 }\n"));
    assert_eq!((s1.as_str(), c1.as_str()), ("text", "source.literal-range"));
    let (s2, c2) = first_diag_code(&parse_auto("fn main() int { return 99999999999 }\n"));
    assert_eq!((s2.as_str(), c2.as_str()), ("text", "source.literal-range"));
}

#[test]
fn p018_w2_ops_postfix_and_agg_patterns() {
    let src = concat!(
        "enum Shape { Pair(int, int), Empty }\n",
        "fn classify(x int, s Shape) int {\n",
        "    let y = (x & 7) | (x ^ 3) ?? 0\n",
        "    is s {\n",
        "        Shape.Pair(a, b) -> return a + b + y\n",
        "        Empty -> return -1\n",
        "        _ -> return 0\n",
        "    }\n",
        "}\n",
        "fn main() int { return classify(1, Shape.Empty) }\n",
    );
    match parse_auto(src) {
        FrontOutcome::Ok(ok) => {
            let classify = ok
                .program
                .items
                .iter()
                .find_map(|it| match it {
                    Item::Fn(f) if f.name.name == "classify" => Some(f),
                    _ => None,
                })
                .expect("classify fn");
            let has_pair_arm = classify.body.stmts.iter().any(|st| {
                matches!(st, Stmt::AggIsMatch { arms, .. } if arms.iter().any(|a| matches!(&a.pat, MatchPattern::Variant { qual: Some(q), name, bindings } if q.name == "Shape" && name.name == "Pair" && bindings.len() == 2)))
            });
            assert!(has_pair_arm, "expected qualified Shape.Pair(a, b) match arm");
        }
        other => panic!("expected Ok for ops/postfix/patterns, got {other:?}"),
    }

    // String & negative int patterns + overflow negative control
    let str_pat = "fn f(s str) int {\n is s {\n \"hi\\n\" -> return 1\n -5 -> return 2\n else -> return 0\n }\n}\nfn main() int { return 0 }\n";
    match parse_auto(str_pat) {
        FrontOutcome::Ok(_) => {}
        other => panic!("expected Ok for str/neg int pattern, got {other:?}"),
    }
    let bad_pat = "fn f(x int) int {\n is x {\n 99999999999 -> return 1\n else -> return 0\n }\n}\nfn main() int { return 0 }\n";
    let (stage, code) = first_diag_code(&parse_auto(bad_pat));
    assert_eq!((stage.as_str(), code.as_str()), ("text", "source.literal-range"));
}

#[test]
fn p018_w2_deep_nesting_260_levels_no_stack_overflow() {
    const DEPTH: usize = 260;

    // 1. 260 nested parenthesized expressions
    let paren_src = format!(
        "fn main() int {{ return {}1{} }}\n",
        "(".repeat(DEPTH),
        ")".repeat(DEPTH)
    );
    assert!(
        matches!(parse_auto(&paren_src), FrontOutcome::Ok(_)),
        "260 nested parens must parse & project without stack overflow"
    );

    // 2. 260 chained unary minus
    let unary_src = format!("fn main() int {{ return {}1 }}\n", "-".repeat(DEPTH));
    assert!(
        matches!(parse_auto(&unary_src), FrontOutcome::Ok(_)),
        "260 chained unary ops must parse & project without stack overflow"
    );

    // 3. 260 chained binary additions
    let add_chain = std::iter::repeat("1").take(DEPTH + 1).collect::<Vec<_>>().join(" + ");
    let bin_src = format!("fn main() int {{ return {add_chain} }}\n");
    assert!(
        matches!(parse_auto(&bin_src), FrontOutcome::Ok(_)),
        "260 chained binary ops must parse & project without stack overflow"
    );

    // 4. 260 nested `if true { ... }` blocks
    let if_src = format!(
        "fn main() int {{\n{}return 1{}\n}}\n",
        "if true { ".repeat(DEPTH),
        " }".repeat(DEPTH)
    );
    assert!(
        matches!(parse_auto(&if_src), FrontOutcome::Ok(_)),
        "260 nested if blocks must parse & project without stack overflow"
    );
}

#[cfg(feature = "autoparser-shadow-diff")]
#[test]
fn p018_w2_shadow_diff_negative_controls_fail_closed() {
    use ace_core::atom_text::Span;
    use ace_core::source::ast::{CtExpr, Expr};
    use ace_frontend_autoparser::shadow_diff::{
        compare_ct_expr, compare_expr, compare_match_pattern, compare_typed_lit_result,
    };

    let sp = Span { start: 0, end: 2 };
    assert_eq!(
        compare_expr(
            "lit",
            &Expr { kind: ExprKind::IntLit(1), span: sp },
            &Expr { kind: ExprKind::IntLit(2), span: sp },
        )
        .unwrap_err()
        .field,
        "expr"
    );
    assert_eq!(
        compare_match_pattern("pat", &MatchPattern::IntLit(1), &MatchPattern::Else)
            .unwrap_err()
            .field,
        "match_pattern"
    );
    assert_eq!(
        compare_ct_expr("ct", &CtExpr::Bool(true), &CtExpr::Bool(false))
            .unwrap_err()
            .field,
        "ct_expr"
    );
    assert_eq!(
        compare_typed_lit_result("tl", &Ok(ExprKind::IntLit(0)), &Err("err".into()))
            .unwrap_err()
            .field,
        "typed_lit"
    );
}
