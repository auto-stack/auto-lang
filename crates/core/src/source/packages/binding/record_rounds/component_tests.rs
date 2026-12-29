mod entities;
mod registry;

use super::*;
use crate::source::{META_CAPABILITY, METHOD_CAPABILITY};

const ENTRY: &str = "use a.Packet\nfn main() int { return 1 }";
const LAYOUT: &str = "pub type Layout { amount int }";

fn module(id: &str, source: &str) -> PackageModuleInput {
    PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: id.into(),
        source: source.into(),
        provider: None,
    }
}

fn bind(inputs: &[PackageModuleInput]) -> Result<BoundPackages, PackageDiagnostic> {
    bind_packages_auto(
        inputs,
        "app::main",
        &[
            PACKAGES_CAPABILITY.into(),
            META_CAPABILITY.into(),
            METHOD_CAPABILITY.into(),
        ],
        FrontBudget::WORK_OWNED_64MIB,
    )
}

fn assert_component_error(err: PackageDiagnostic, key: &str, code: &str, source: &str) {
    assert_eq!(err.module, key);
    assert_eq!(err.diagnostic.stage, Stage::Bind);
    assert_eq!(err.diagnostic.code, code);
    assert_eq!(err.diagnostic.span.slice(source), "ct_merge");
}

#[test]
fn generated_component_is_ready_before_its_consumer_and_uses_local_origins() {
    // The layout is immediately ready, but the component is also a ct_from
    // output, sorted after its consumer. Its alias overlaps a builtin.
    let source = r#"use base.Layout
#[ct_from("Layout", "Part", "{field}")]
#[ct_getters("measure")]
pub type PartRule {}"#;
    let consumer = r#"use base.Layout
use z.Part as Iter
#[ct_from("Layout", "Packet", "out_{field}")]
#[ct_merge("read_amount", "measure", "Iter", "0", "normal", "")]
pub type PacketRule {}"#;
    let bound = bind(&[
        module("a", consumer),
        module("main", ENTRY),
        module("base", LAYOUT),
        module("z", source),
    ])
    .unwrap();
    let owner = type_symbol("app", "a", "Packet");
    let key = format!("{owner}.read_amount");
    assert_eq!(
        bound.origins[&key],
        ("app".into(), "a".into(), "Packet.read_amount".into())
    );
    assert!(bound.binding_walks.contains(&key));
    let out = bound
        .program
        .items
        .iter()
        .find_map(|item| match item {
            Item::Type(t) if t.name.name == owner => Some(t),
            _ => None,
        })
        .unwrap();
    let [method] = out.methods.as_slice() else {
        panic!("expected one merged method")
    };
    assert_eq!(method.owner.as_ref(), Some(&out.name));
    assert_eq!(method.name.name, "read_amount");
    assert_eq!(
        method.span.start,
        bound.segment_start("app::a").unwrap() + consumer.find("ct_merge").unwrap()
    );
    assert_eq!(out.fields[0].name.name, "out_amount");
}

#[test]
fn layout_may_participate_once_but_aliases_cannot_duplicate_it() {
    let source = "pub type Layout { amount int; fn measure() int { return self.amount } }";
    let consumer = r#"use base.Layout
#[ct_from("Layout", "Packet", "{field}")]
#[ct_merge("read_amount", "measure", "Layout", "0", "normal", "")]
pub type PacketRule {}"#;
    let check = |text| {
        bind(&[
            module("main", ENTRY),
            module("base", source),
            module("a", text),
        ])
    };
    check(consumer).unwrap();
    let bad = format!(
        "use base.Layout as Other\n{}",
        consumer.replace(
            r#""Layout", "0", "normal", """#,
            r#""Layout", "0", "normal", "", "Other", "1", "normal", """#,
        )
    );
    assert_component_error(
        check(&bad).unwrap_err(),
        "app::a",
        "source.cte.duplicate",
        &bad,
    );
}

#[test]
fn local_type_cannot_substitute_for_an_explicitly_imported_component() {
    let consumer = r#"use base.Layout
type LocalPart { amount int; fn measure() int { return self.amount } }
#[ct_from("Layout", "Packet", "{field}")]
#[ct_merge("read_amount", "measure", "LocalPart", "0", "normal", "")]
pub type PacketRule {}"#;
    let err = bind(&[
        module("base", LAYOUT),
        module("a", consumer),
        module("main", ENTRY),
    ])
    .unwrap_err();
    assert_component_error(err, "app::a", "source.cte.component", consumer);
}

#[test]
fn component_path_alone_can_exhaust_the_round_budget() {
    for depth in [7, 8] {
        let pair = r#""{type}X", "{field}""#;
        let part = format!(
            "#[ct_fields({})]\n#[ct_getters(\"measure\")]\npub type Part {{ amount int }}",
            vec![pair; depth].join(", ")
        );
        let consumer = format!(
            r#"use base.Layout
use z.Part{} as Input
#[ct_from("Layout", "Packet", "{{field}}")]
#[ct_merge("read_amount", "measure", "Input", "0", "normal", "")]
pub type PacketRule {{}}"#,
            "X".repeat(depth)
        );
        let result = bind(&[
            module("base", LAYOUT),
            module("a", &consumer),
            module("z", &part),
            module("main", ENTRY),
        ]);
        if depth == 7 {
            result.unwrap();
        } else {
            assert_component_error(
                result.unwrap_err(),
                "app::a",
                "source.cte.budget",
                &consumer,
            );
        }
    }
}

#[test]
fn component_cycle_reports_a_participant_not_a_downstream_consumer() {
    let dependent = r#"use b.First
#[ct_from("First", "Packet", "{field}")]
pub type PacketRule {}"#;
    let first = r#"use base.Layout
use c.Second
#[ct_from("Layout", "First", "{field}")]
#[ct_merge("measure", "measure", "Second", "0", "normal", "")]
pub type FirstRule {}"#;
    let second = r#"use base.Layout
use b.First
#[ct_from("Layout", "Second", "{field}")]
#[ct_merge("measure", "measure", "First", "0", "normal", "")]
pub type SecondRule {}"#;
    let err = bind(&[
        module("main", ENTRY),
        module("base", LAYOUT),
        module("a", dependent),
        module("b", first),
        module("c", second),
    ])
    .unwrap_err();
    assert_component_error(err, "app::b", "source.cte.cycle", first);
}
