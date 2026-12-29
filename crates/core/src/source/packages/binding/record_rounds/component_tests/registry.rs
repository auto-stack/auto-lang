//! Check generated identities and method origins before runtime lowering.
use super::super::*;
use super::{bind, module};
use crate::source::ast::{Receiver, TypeRef};

const REG: &str = r#"use z.First as Primary
use z.Second
#[ct_registry("Slot", "3=a 9=b 7=gone", "Second", "b beta", "Primary", "a alpha")]
pub type Rule {}"#;
const TYPES: &str = r#"use parts.Signal
use parts.Light
#[ct_entity("First", "Signal")]
pub type A {}
#[ct_entity("Second", "Light")]
pub type B {}"#;
const PARTS: &str = r#"#[ct_component("normal", "")]
pub type Signal {
    counter int
    mut fn update() void { self.counter = self.counter + 1 }
}
#[ct_component("normal", "")]
pub type Light {
    #[readonly]
    visible bool
}"#;

fn package(reg: &str, types: &str, parts: &str) -> Result<BoundPackages, PackageDiagnostic> {
    bind(&[
        module("a", reg),
        module(
            "main",
            "use a.Slot\nfn main() int { return Slot.id_for(\"a\") }",
        ),
        module("z", types),
        module("parts", parts),
    ])
}

fn reject(reg: &str, types: &str, parts: &str, code: &str) {
    let e = package(reg, types, parts).unwrap_err();
    assert_eq!(e.module, "app::a");
    assert_eq!(e.diagnostic.stage, Stage::Bind);
    assert_eq!(e.diagnostic.code, code);
    assert_eq!(e.diagnostic.span.slice(reg), "ct_registry");
}

#[test]
fn reversed_aliases_use_id_order_and_nominal_generated_payloads() {
    let b = package(REG, TYPES, PARTS).unwrap();
    let symbol = type_symbol("app", "a", "Slot");
    let t = b
        .program
        .items
        .iter()
        .find_map(|item| match item {
            Item::Type(t) if t.name.name == symbol => Some(t),
            _ => None,
        })
        .unwrap();
    let site = b.segment_start("app::a").unwrap() + REG.find("ct_registry").unwrap();
    assert_eq!(
        t.fields
            .iter()
            .map(|f| (f.name.name.as_str(), f.readonly))
            .collect::<Vec<_>>(),
        [
            ("kind", true),
            ("active", false),
            ("data_a", false),
            ("data_b", false)
        ]
    );
    assert!(t.fields.iter().all(|f| f.span.start == site));
    for (field, name) in t.fields[2..].iter().zip(["First", "Second"]) {
        let TypeRef::Record(ty) = &field.ty.kind else {
            panic!("record expected")
        };
        assert_eq!(ty.name, type_symbol("app", "z", name));
    }
    let expected = [
        ("id_for", Receiver::Static, 1),
        ("registered", Receiver::Static, 1),
        ("create", Receiver::Static, 1),
        ("class_id", Receiver::View, 0),
        ("is_added", Receiver::View, 0),
        ("add", Receiver::Mut, 0),
        ("update", Receiver::Mut, 0),
        ("remove", Receiver::Mut, 0),
    ];
    assert_eq!(t.methods.len(), expected.len());
    for (m, (name, receiver, arity)) in t.methods.iter().zip(expected) {
        assert_eq!(m.name.name, name);
        assert_eq!(m.params.len(), arity);
        assert_eq!(m.receiver, receiver);
        assert_eq!(m.owner.as_ref().unwrap().name, symbol);
        assert_eq!(m.span.start, site);
        let key = format!("{symbol}.{name}");
        assert!(b.binding_walks.contains(&key));
        assert_eq!(
            b.origins[&key],
            ("app".into(), "a".into(), format!("Slot.{name}"))
        );
    }
    assert!(matches!(&t.methods[2].ret.kind, TypeRef::Record(ty) if ty.name == symbol));
}

#[test]
fn a_matching_record_is_not_an_entity() {
    let fake = TYPES.replace(
        "#[ct_entity(\"Second\", \"Light\")]\npub type B {}",
        "pub type Second { visible bool }",
    );
    reject(REG, &fake, PARTS, "source.cte.registry");
    let projection = TYPES.replace(
        "ct_entity(\"Second\", \"Light\")",
        "ct_from(\"Light\", \"Second\", \"{field}\")",
    );
    reject(REG, &projection, PARTS, "source.cte.registry");
}

#[test]
fn a_repeated_target_cannot_get_a_second_id() {
    let reg = REG.replace("\"Second\"", "\"Primary\"");
    reject(&reg, TYPES, PARTS, "source.cte.duplicate");
}

#[test]
fn duplicate_ids_retired_keys_and_aliases_are_reserved() {
    for (from, to) in [
        ("7=gone", "3=gone"),
        ("7=gone", "7=b"),
        ("beta", "gone"),
        ("beta", "alpha"),
        ("beta", "a"),
    ] {
        reject(&REG.replace(from, to), TYPES, PARTS, "source.cte.duplicate");
    }
}

#[test]
fn invalid_history_and_absent_primary_report_the_registry_site() {
    for history in [
        "",
        "3=a",
        "3=a 09=b",
        "3=a +9=b",
        "3=a 256=b",
        "3=a 9=b 1=x-y",
    ] {
        reject(
            &REG.replace("3=a 9=b 7=gone", history),
            TYPES,
            PARTS,
            "source.cte.registry",
        );
    }
}

#[test]
fn method_policy_checks_the_resolved_entity() {
    let parts = PARTS.replace(
        "mut fn update() void { self.counter = self.counter + 1 }",
        "fn update() int { return self.counter }",
    );
    reject(REG, TYPES, &parts, "source.cte.method");
}

#[test]
fn alias_count_and_prefixed_name_budgets_are_checked_before_emission() {
    let exact = REG.replace("beta", &"b".repeat(123));
    package(&exact, TYPES, PARTS).unwrap();
    for aliases in [
        "b".repeat(124),
        "one two three four five six seven eight".to_owned(),
    ] {
        reject(
            &REG.replace("beta", &aliases),
            TYPES,
            PARTS,
            "source.cte.budget",
        );
    }
}
