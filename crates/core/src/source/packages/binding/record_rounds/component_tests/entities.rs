//! Inspect the binder's output before AV can erase the structure.
use super::super::*;
use super::{bind, module};

const MAIN: &str = "use make.Device\nfn main() int { return 1 }";
const MAKE: &str = r#"use parts.Root
#[ct_entity("Device", "Root")]
#[ct_getters("read_{field}")]
#[ct_setters("write_{field}")]
pub type Rule {}"#;
const PARTS: &str = r#"
#[ct_component("base", "")]
pub type Header {
    #[readonly]
    serial int
}
#[ct_component("normal", "")]
pub type State {
    enabled bool
    amount int
    fn score() int { return self.amount }
}
#[ct_component("normal", "amount")]
pub type Left {
    link State
    amount int
    mut fn tick() void { self.amount = self.amount + 2 }
}
#[ct_component("normal", "amount")]
pub type Right {
    data State
    amount int
    mut fn tick() void { self.amount = self.amount * 2 }
}
#[ct_component("normal", "serial")]
pub type Root {
    one Left
    two Right
    serial int
    fn score() int { return self.serial }
}
#[ct_component("normal", "")]
pub type NotReachable { serial int }"#;

fn package(parts: &str) -> Result<BoundPackages, PackageDiagnostic> {
    bind(&[
        module("make", MAKE),
        module("parts", parts),
        module("main", MAIN),
    ])
}

fn record<'a>(bound: &'a BoundPackages, module: &str) -> &'a TypeItem {
    let symbol = type_symbol("app", module, "Device");
    bound
        .program
        .items
        .iter()
        .find_map(|item| match item {
            Item::Type(t) if t.name.name == symbol => Some(t),
            _ => None,
        })
        .expect("entity output")
}

fn reject(parts: &str, code: &str) {
    let e = package(parts).unwrap_err();
    assert_eq!(e.module, "app::make");
    assert_eq!(e.diagnostic.stage, Stage::Bind);
    assert_eq!(e.diagnostic.code, code);
    assert_eq!(e.diagnostic.span.slice(MAKE), "ct_entity");
}

#[test]
fn implicit_base_and_diamond_publish_one_slot_per_owner_and_all_method_origins() {
    let b = package(PARTS).unwrap();
    let t = record(&b, "make");
    let slots: Vec<_> = t
        .fields
        .iter()
        .map(|f| (f.name.name.as_str(), f.readonly))
        .collect();
    assert_eq!(
        slots,
        [("serial", true), ("enabled", false), ("amount", false)]
    );
    let names: Vec<_> = t.methods.iter().map(|m| m.name.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "read_serial",
            "read_enabled",
            "read_amount",
            "write_enabled",
            "write_amount",
            "score",
            "tick"
        ]
    );
    let site = b.segment_start("app::make").unwrap() + MAKE.find("ct_entity").unwrap();
    assert!(t.fields.iter().all(|f| f.span.start == site));
    for method in &t.methods {
        assert_eq!(method.owner.as_ref(), Some(&t.name));
        let key = format!("{}.{}", t.name.name, method.name.name);
        assert!(b.binding_walks.contains(&key));
        assert_eq!(
            b.origins[&key],
            (
                "app".into(),
                "make".into(),
                format!("Device.{}", method.name.name)
            )
        );
    }
    let tick = t.methods.iter().find(|m| m.name.name == "tick").unwrap();
    assert_eq!(tick.span.start, site);
    assert_eq!(tick.body.stmts.len(), 2);
    assert!(tick
        .body
        .stmts
        .iter()
        .all(|s| matches!(s, Stmt::Loop { .. })));
}

#[test]
fn same_simple_name_in_two_modules_keeps_distinct_identities_and_stable_indices() {
    let x = r#"#[ct_component("normal", "")]
pub type Part { left int }"#;
    let y = x.replace("left", "right");
    for roots in [r#""A", "Z""#, r#""Z", "A""#] {
        let rule = format!(
            r#"use x.Part as Z
use y.Part as A
#[ct_entity("Device", {roots})]
#[ct_getters("slot_{{index}}_{{field}}")]
pub type Rule {{}}"#
        );
        let b = bind(&[
            module("main", MAIN),
            module("y", &y),
            module("make", &rule),
            module("x", x),
        ])
        .unwrap();
        let t = record(&b, "make");
        let methods: Vec<_> = t.methods.iter().map(|m| m.name.name.as_str()).collect();
        assert_eq!(methods, ["slot_0_left", "slot_1_right"]);
    }
}

#[test]
fn ownership_fails_before_emitting_accessors_or_partial_methods() {
    reject(
        &PARTS.replacen("serial int", "enabled int", 1),
        "source.cte.duplicate",
    );
    reject(
        &PARTS.replace("link State\n    amount int", "link State\n    amount bool"),
        "source.cte.ownership",
    );
    reject(
        &PARTS.replace(
            "enabled bool\n    amount int",
            "enabled bool\n    #[readonly]\n    amount int",
        ),
        "source.cte.method",
    );
}

#[test]
fn cycle_through_an_implicit_base_is_diagnosed_at_the_entity() {
    reject(
        &PARTS.replace("pub type Header {", "pub type Header { owner Root\n"),
        "source.cte.cycle",
    );
}

#[test]
fn support_vertices_count_toward_the_reachable_limit() {
    let mut parts = String::new();
    for i in 0..8 {
        parts.push_str(&format!(
            "#[ct_component(\"normal\", \"\")]\npub type Link{i} {{}}\n"
        ));
    }
    parts.push_str("#[ct_component(\"normal\", \"\")]\npub type Root { value int\n");
    for i in 0..7 {
        parts.push_str(&format!("d{i} Link{i}\n"));
    }
    let b = package(&(parts.clone() + "}")).unwrap();
    assert_eq!(record(&b, "make").fields.len(), 1);
    reject(&(parts + "d7 Link7\n}"), "source.cte.budget");
}

#[test]
fn entity_and_following_projections_share_one_round_limit() {
    for count in [7, 8] {
        let mut inputs = vec![
            module("main", MAIN),
            module("make", MAKE),
            module("parts", PARTS),
        ];
        let mut prev = "make".to_string();
        for i in 0..count {
            let id = format!("next{i}");
            let source = format!(
                r#"use {prev}.Device as Original
#[ct_from("Original", "Device", "{{field}}")]
pub type CopyRule {{}}"#
            );
            inputs.push(module(&id, &source));
            prev = id;
        }
        let r = bind(&inputs);
        if count == 7 {
            let b = r.unwrap();
            assert_eq!(record(&b, &prev).fields.len(), 3);
        } else {
            let err = r.unwrap_err();
            assert_eq!(err.module, "app::next7");
            assert_eq!(err.diagnostic.code, "source.cte.budget");
            assert_eq!(
                err.diagnostic.span.slice(&inputs.last().unwrap().source),
                "ct_from"
            );
        }
    }
}

/// A second package may register a base with exactly the same field name.
/// Its declaration is bound, but it cannot become an owner in this entity.
#[test]
fn implicit_bases_cannot_cross_package_boundaries() {
    let mut foreign = module(
        "parts",
        r#"#[ct_component("base", "")]
pub type External { serial int }"#,
    );
    foreign.package = "other".into();
    let b = bind(&[
        module("main", MAIN),
        module("parts", PARTS),
        module("make", MAKE),
        foreign,
    ])
    .unwrap();
    assert!(b
        .type_origins
        .contains_key(&type_symbol("other", "parts", "External")));
    let device = record(&b, "make");
    assert_eq!(device.fields.len(), 3);
    let serial = device
        .fields
        .iter()
        .find(|f| f.name.name == "serial")
        .unwrap();
    assert!(serial.readonly);
}
