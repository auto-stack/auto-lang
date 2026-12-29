use super::*;
use crate::source::META_CAPABILITY;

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
        &[PACKAGES_CAPABILITY.into(), META_CAPABILITY.into()],
        FrontBudget::WORK_OWNED_64MIB,
    )
}

fn record<'a>(bound: &'a BoundPackages, symbol: &str) -> &'a TypeItem {
    bound
        .program
        .items
        .iter()
        .find_map(|item| match item {
            Item::Type(t) if t.name.name == symbol => Some(t),
            _ => None,
        })
        .unwrap_or_else(|| panic!("missing type {symbol}"))
}

#[test]
fn imported_outputs_keep_their_field_identity_and_get_local_method_origins() {
    // The second module's own Payload must not capture the source annotation.
    let source = r#"
pub type Payload { key int }
#[ct_fields("{type}Row", "r_{field}")]
#[ct_getters("get_{field}")]
pub type Reading {
    #[readonly]
    payload Payload
}
"#;
    let wire = r#"
use z_measure.ReadingRow as Input

type Payload { unrelated bool }
#[ct_from("Input", "{type}Wire", "w_{field}")]
#[ct_getters("read_{field}")]
pub type WireRule {}
"#;
    let main = r#"
use z_measure.Payload
use a_wire.InputWire as Packet
fn main() int {
    let packet = Packet { w_r_payload: Payload { key: 7 } }
    return packet.read_w_r_payload().key
}
"#;
    let inputs = [
        module("a_wire", wire),
        module("main", main),
        module("z_measure", source),
    ];
    let bound = bind(&inputs).unwrap();
    let source_type = type_symbol("app", "z_measure", "Payload");
    let seed = record(&bound, &type_symbol("app", "z_measure", "Reading"));
    let original = &seed.fields[0];
    assert!(matches!(&original.ty.kind, TypeRef::Record(id) if id.name == source_type));
    let start = bound.segment_start("app::z_measure").unwrap();
    assert_eq!(
        original.name.span.start,
        start + source.find("payload Payload").unwrap()
    );

    for (owner, name, field, method, text) in [
        (
            "z_measure",
            "ReadingRow",
            "r_payload",
            "get_r_payload",
            source,
        ),
        (
            "a_wire",
            "InputWire",
            "w_r_payload",
            "read_w_r_payload",
            wire,
        ),
    ] {
        let symbol = type_symbol("app", owner, name);
        let out = record(&bound, &symbol);
        assert_eq!(
            bound.type_origins[&symbol],
            ("app".into(), owner.into(), name.into())
        );
        assert_eq!(out.fields.len(), 1);
        assert_eq!(out.fields[0].name.name, field);
        assert_eq!(out.fields[0].ty, original.ty);
        assert_eq!(out.fields[0].name.span, original.name.span);
        assert!(out.fields[0].readonly);
        assert_eq!(out.methods.len(), 1);
        let getter = &out.methods[0];
        assert_eq!(getter.owner.as_ref().unwrap().name, symbol);
        assert_eq!(getter.name.name, method);
        assert_eq!(getter.receiver, Receiver::View);
        assert_eq!(getter.ret, original.ty);
        let key = format!("{symbol}.{method}");
        assert!(bound.binding_walks.contains(&key));
        assert_eq!(
            bound.origins[&key],
            ("app".into(), owner.into(), format!("{name}.{method}"))
        );
        let offset = bound.segment_start(&format!("app::{owner}")).unwrap();
        assert_eq!(getter.span.start, offset + text.find("ct_getters").unwrap());
    }
}

#[test]
fn package_authorization_does_not_grant_field_metadata() {
    let source = r#"#[ct_fields("{type}Row", "{field}")]
pub type Reading { value int }"#;
    let inputs = [
        module("main", "use data.ReadingRow\nfn main() int { return 1 }"),
        module("data", source),
    ];
    let err = bind_packages_auto(
        &inputs,
        "app::main",
        &[PACKAGES_CAPABILITY.into()],
        FrontBudget::WORK_OWNED_64MIB,
    )
    .unwrap_err();
    assert_eq!(err.module, "app::data");
    assert_eq!(err.diagnostic.stage, Stage::Bind);
    assert_eq!(err.diagnostic.code, "source.cte.meta-capability");
    assert_eq!(err.diagnostic.span.slice(source), "ct_fields");
}

#[test]
fn private_transform_cannot_reexport_a_public_input() {
    let main = "use wire.Packet\nfn main() int { return 1 }";
    let wire = r#"use data.Reading
#[ct_from("Reading", "Packet", "{field}")]
type WireRule {}"#;
    let err = bind(&[
        module("wire", wire),
        module("main", main),
        module("data", "pub type Reading { value int }"),
    ])
    .unwrap_err();
    assert_eq!(err.module, "app::main");
    assert_eq!(err.diagnostic.stage, Stage::Bind);
    assert_eq!(err.diagnostic.code, "source.module-private");
    assert!(err.diagnostic.span.slice(main).contains("Packet"));
}

#[test]
fn imported_round_counts_towards_the_eight_round_limit() {
    let rule = r#""{type}X", "{field}""#;
    let main = "use wire.Packet\nfn main() int { return 1 }";
    for local_depth in [7, 8] {
        let source = format!(
            "#[ct_fields({})]\npub type Reading {{ value int }}",
            vec![rule; local_depth].join(", ")
        );
        let wire = format!(
            "use data.Reading{} as Input\n#[ct_from(\"Input\", \"Packet\", \"{{field}}\")]\npub type WireRule {{}}",
            "X".repeat(local_depth)
        );
        let result = bind(&[
            module("main", main),
            module("wire", &wire),
            module("data", &source),
        ]);
        if local_depth == 7 {
            let bound = result.unwrap();
            let out = record(&bound, &type_symbol("app", "wire", "Packet"));
            assert_eq!(out.fields[0].name.name, "value");
        } else {
            let err = result.unwrap_err();
            assert_eq!(err.module, "app::wire");
            assert_eq!(err.diagnostic.stage, Stage::Bind);
            assert_eq!(err.diagnostic.code, "source.cte.budget");
            assert_eq!(err.diagnostic.span.slice(&wire), "ct_from");
        }
    }
}
