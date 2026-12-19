//! PLAN-018 Wave 1 conformance tests: core declarations and type-system projections
//! across default, `autoparser-frontend`, and `autoparser-shadow-diff` feature modes.

use ace_core::source::ast::{Item, TypeRef, TypeWord};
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

fn first_diag_tuple(outcome: &FrontOutcome) -> (String, String, String) {
    match outcome {
        FrontOutcome::Diag(ds) => {
            let d = ds.first().expect("at least one diagnostic");
            (d.stage.as_str().to_string(), d.code.clone(), d.message.clone())
        }
        other => panic!("expected diagnostic, got {other:?}"),
    }
}

#[test]
fn p018_w1_type_annotations_and_aliases() {
    let src = concat!(
        "type Alias = List<int>\n",
        "type Pair<T> {\n",
        "    a T\n",
        "    opt ?int\n",
        "    err !int\n",
        "    arr [4]int\n",
        "    xs []str\n",
        "    cb fn(int) -> bool\n",
        "    tup (int, bool)\n",
        "}\n",
        "fn use_alias(x Alias) int { return 1 }\n",
        "fn main() int { return 0 }\n",
    );
    // Just verify parsing succeeds cleanly (type-checking happens in resolve/verify).
    match parse_auto(src) {
        FrontOutcome::Ok(ok) => {
            assert!(ok.program.items.iter().any(|it| matches!(it, Item::Fn(f) if f.name.name == "use_alias")));
            let use_alias = ok
                .program
                .items
                .iter()
                .find_map(|it| match it {
                    Item::Fn(f) if f.name.name == "use_alias" => Some(f),
                    _ => None,
                })
                .expect("use_alias fn");
            assert!(
                matches!(&use_alias.params[0].ty.kind, TypeRef::Generic { name, args } if name.name == "List" && args.len() == 1 && matches!(args[0].kind, TypeRef::Builtin(TypeWord::Int))),
                "alias should expand to List<int>, got {:?}",
                use_alias.params[0].ty.kind
            );
        }
        other => panic!("expected Ok for Wave 1 type annotations & alias, got {other:?}"),
    }
}

#[test]
fn p018_w1_specs_exts_and_operator_diagnostics() {
    let src = concat!(
        "spec Show {\n",
        "    fn show() int\n",
        "}\n",
        "type Box as Show {\n",
        "    v int\n",
        "}\n",
        "ext Box {\n",
        "    fn show() int { return self.v }\n",
        "    fn `+`(rhs Box) Box { return Box { v: self.v + rhs.v } }\n",
        "}\n",
        "fn main() int { return 0 }\n",
    );
    match parse_auto(src) {
        FrontOutcome::Ok(ok) => {
            let box_ty = ok
                .program
                .items
                .iter()
                .find_map(|it| match it {
                    Item::Type(t) if t.name.name == "Box" => Some(t),
                    _ => None,
                })
                .expect("Box type");
            assert!(box_ty.methods.iter().any(|m| m.name.name == "show"));
            assert!(box_ty
                .methods
                .iter()
                .any(|m| m.name.name.starts_with("__operator_add")));
        }
        other => panic!("expected Ok for spec/ext/operator, got {other:?}"),
    }

    // Reserved operator prefix rejected.
    let bad_reserved = "fn __operator_foo(x int) int { return x }\n";
    let (stage, code, _) = first_diag_tuple(&parse_auto(bad_reserved));
    assert_eq!(stage, "text");
    assert_eq!(code, "source.operator-method");

    // Prototype without return type rejected.
    let bad_proto = "fn proto_fn();\n";
    let (stage, code, _) = first_diag_tuple(&parse_auto(bad_proto));
    assert_eq!(stage, "text");
    assert_eq!(code, "source.unsupported");
}

#[test]
fn p018_w1_with_attribute_params_and_defaults() {
    let src = concat!(
        "spec Eq {\n",
        "    fn eq(other int) bool\n",
        "}\n",
        "#[with(T as Eq)]\n",
        "fn id(x T, n int = 7) T { return x }\n",
        "fn proto_ok(x int) int;\n",
        "fn proto_ok(x int) int { return x }\n",
        "fn main() int { return proto_ok(1) }\n",
    );
    match parse_auto(src) {
        FrontOutcome::Ok(ok) => {
            let has_proto = ok
                .program
                .items
                .iter()
                .any(|it| matches!(it, Item::Fn(f) if f.name.name == "proto_ok" && f.proto));
            assert!(has_proto, "expected proto_ok prototype item");
            let id_fn = ok
                .program
                .items
                .iter()
                .find_map(|it| match it {
                    Item::Fn(f) if f.name.name == "id" => Some(f),
                    _ => None,
                })
                .expect("id fn");
            assert_eq!(id_fn.type_params.len(), 1);
            assert_eq!(id_fn.type_params[0].name.name, "T");
            assert_eq!(
                id_fn.type_params[0].bound.as_ref().map(|b| b.name.as_str()),
                Some("Eq")
            );
            assert!(id_fn.params[1].default.is_some());
        }
        other => panic!("expected Ok for #[with]/defaults/proto, got {other:?}"),
    }
}

#[cfg(any(feature = "autoparser-frontend", feature = "autoparser-shadow-diff"))]
#[test]
fn p018_w1_static_hit_matches_wave1_bundle() {
    let g = ace_core::source::cst::profile_grammar(SourceProfile::Auto).expect("auto grammar");
    assert_eq!(
        g.program().identity.grammar_id.0,
        ace_frontend_autoparser::WAVE1_GRAMMAR_ID
    );
    let kinds = ace_frontend_autoparser::Wave1Kinds::from_program(g.program());
    assert!(kinds.static_hit, "Wave1Kinds must take static hit on auto+auto-file-mode");
    assert_eq!(
        ace_frontend_autoparser::classify_decl_kind(kinds.spec_item.unwrap()),
        ace_frontend_autoparser::HostDeclKind::SpecDecl
    );
    assert_eq!(
        ace_frontend_autoparser::classify_decl_kind(kinds.ext_item.unwrap()),
        ace_frontend_autoparser::HostDeclKind::ExtDecl
    );
}
