use super::expand;
use crate::source::ast::{Item, Program, TypeItem, TypeRef, TypeWord};
use crate::source::parser::parse_auto_program_for_instances;
use crate::source::META_CAPABILITY;

fn record<'a>(program: &'a Program, name: &str) -> &'a TypeItem {
    program
        .items
        .iter()
        .find_map(|item| match item {
            Item::Type(ty) if ty.name.name == name => Some(ty),
            _ => None,
        })
        .unwrap_or_else(|| panic!("missing record {name}"))
}

fn names(ty: &TypeItem) -> Vec<&str> {
    ty.fields.iter().map(|f| f.name.name.as_str()).collect()
}

#[test]
fn each_round_reads_the_previous_record_in_declaration_order() {
    let src = r#"
#[ct_fields("{type}Row", "c{index}_{field}", "Wire{type}", "w_{field}", "{type}Copy", "{type}_{field}")]
type Sample {
    #[readonly]
    weight int
    active bool
    fn get() int { return .weight }
}
"#;
    let (mut program, _, metadata) = parse_auto_program_for_instances(src).unwrap();
    expand(&mut program, &metadata, &[META_CAPABILITY.to_owned()]).unwrap();

    let source = record(&program, "Sample");
    assert_eq!(names(source), ["weight", "active"]);
    assert_eq!(source.methods.len(), 1);
    let row = record(&program, "SampleRow");
    let wire = record(&program, "WireSampleRow");
    let copy = record(&program, "WireSampleRowCopy");
    assert_eq!(names(row), ["c0_weight", "c1_active"]);
    assert_eq!(names(wire), ["w_c0_weight", "w_c1_active"]);
    assert_eq!(
        names(copy),
        ["WireSampleRow_w_c0_weight", "WireSampleRow_w_c1_active"]
    );
    for ty in [row, wire, copy] {
        assert!(ty.methods.is_empty());
        assert_eq!(ty.fields[0].ty.kind, TypeRef::Builtin(TypeWord::Int));
        assert!(ty.fields[0].readonly);
        assert_eq!(ty.fields[1].ty.kind, TypeRef::Builtin(TypeWord::Bool));
        assert!(!ty.fields[1].readonly);
    }
}

#[test]
fn annotations_in_one_unit_keep_their_own_templates_and_fields() {
    let src = r#"
#[ct_fields("{type}View", "v_{field}")]
type Point { x int }
#[ct_fields("Raw{type}", "r{index}_{field}")]
type Flag { ready bool }
"#;
    let (mut program, _, metadata) = parse_auto_program_for_instances(src).unwrap();
    expand(&mut program, &metadata, &[META_CAPABILITY.to_owned()]).unwrap();
    assert_eq!(program.items.len(), 4);
    assert_eq!(names(record(&program, "PointView")), ["v_x"]);
    assert_eq!(names(record(&program, "RawFlag")), ["r0_ready"]);
}

#[test]
fn a_late_collision_with_a_source_type_rolls_back_all_annotations() {
    let src = r#"
#[ct_fields("{type}View", "v_{field}")]
type Label { code int }
#[ct_fields("{type}Row", "r_{field}", "Taken", "t_{field}")]
type Flag { ready bool }
type Taken { key int }
"#;
    let (mut program, _, metadata) = parse_auto_program_for_instances(src).unwrap();
    let err = expand(&mut program, &metadata, &[META_CAPABILITY.to_owned()]).unwrap_err();
    assert!(err.span.start < err.span.end && err.span.end <= src.len());
    assert_eq!(program.items.len(), 3);
    assert_eq!(names(record(&program, "Label")), ["code"]);
    assert_eq!(names(record(&program, "Flag")), ["ready"]);
    assert_eq!(names(record(&program, "Taken")), ["key"]);
}

#[test]
fn a_request_without_meta_capability_is_rejected_at_the_source() {
    let src = r#"
#[ct_fields("{type}View", "v_{field}")]
type Point { x int }
"#;
    let (mut program, _, metadata) = parse_auto_program_for_instances(src).unwrap();
    let err = expand(&mut program, &metadata, &[]).unwrap_err();
    assert!(err.span.start < err.span.end && err.span.end <= src.len());
    assert_eq!(program.items.len(), 1);
}

#[test]
fn ordinary_records_do_not_need_capabilities_or_generate_items() {
    let src = "type Plain { code int }";
    let (mut program, _, metadata) = parse_auto_program_for_instances(src).unwrap();
    expand(&mut program, &metadata, &[]).unwrap();
    assert_eq!(program.items.len(), 1);
    assert_eq!(names(record(&program, "Plain")), ["code"]);
}

#[test]
fn program_only_bridge_cannot_silently_drop_a_request() {
    use crate::source::{parser::parse_program_with, SourceProfile};
    let src = r#"#[ct_fields("Row", "{field}")]
type Point { x int }"#;
    let err = parse_program_with(src, SourceProfile::Auto).unwrap_err();
    assert_eq!(err.code, "source.attribute-position");
    assert_eq!(&src[err.span.start..err.span.end], "ct_fields");
}

#[test]
fn reserves_names_removed_by_projection() {
    for decl in ["type Taken = int", "type Taken<T> { x T }"] {
        let src = format!("{decl}\n#[ct_fields(\"Taken\", \"{{field}}\")]\ntype Point {{ x int }}");
        let (mut program, _, metadata) = parse_auto_program_for_instances(&src).unwrap();
        let err = expand(&mut program, &metadata, &[META_CAPABILITY.to_owned()]).unwrap_err();
        assert_eq!(err.code, "source.cte.duplicate");
    }
}

#[test]
fn source_budgets_are_inclusive_and_shared_by_annotations() {
    for (count, width, pass) in [(64, 32, true), (65, 1, false), (64, 33, false)] {
        let mut src = String::new();
        for n in 0..count {
            src.push_str(&format!(
                "#[ct_fields(\"{{type}}Out\", \"v{{index}}\")]\ntype T{n} {{\n"
            ));
            for i in 0..width {
                src.push_str(&format!("    column{i} int\n"));
            }
            src.push_str("}\n");
        }
        let (mut program, _, metadata) = parse_auto_program_for_instances(&src).unwrap();
        let result = expand(&mut program, &metadata, &[META_CAPABILITY.to_owned()]);
        if pass {
            result.unwrap();
            assert_eq!(program.items.len(), count * 2);
            let last = &record(&program, "T63Out").fields[31];
            assert_eq!(last.name.name, "v31");
            assert_eq!(&src[last.name.span.start..last.name.span.end], "column31");
        } else {
            assert_eq!(result.unwrap_err().code, "source.cte.budget");
            assert_eq!(program.items.len(), count);
        }
    }
}
