use crate::{
    error::AutoResult,
    parser::Parser,
    trans::{typescript::TypeScriptTrans, Sink, Trans},
};
use std::path::PathBuf;

fn test_a2ts(case: &str) -> AutoResult<()> {
        crate::test_cases::execution_trace::observe(
            || {
                crate::test_cases::execution_trace::legacy_document_identity(
                    env!("CARGO_MANIFEST_DIR"),
                    "a2ts",
                    case,
                )
            },
            || test_a2ts_impl(case),
        )
}

fn test_a2ts_impl(case: &str) -> AutoResult<()> {
    let dir_name = case.rsplit('/').next().unwrap_or(case);
    let parts: Vec<&str> = dir_name.split("_").collect();
    let name = parts[1..].join("_");
    let name = name.as_str();

    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    // PLAN-1062 T-14: payload comes from the migration document.
    let case_dir = d.join(format!("test/a2ts/{}", case));
    let doc = crate::tests::legacy_doc::load_case(&case_dir, name)?;
    let src = doc.source_text().to_string();

    let _scope = crate::scope_manager::ScopeManager::new();
    let mut parser = Parser::from(src.as_str());
    let ast = parser.parse()?;
    let mut sink = Sink::new(name.into());
    let mut trans = TypeScriptTrans::new(name.into());
    trans.trans(ast, &mut sink)?;
    let ts_code = sink.done()?;

    let expected = doc
        .artifact(".expected.ts")
        .map(|b| String::from_utf8_lossy(b).to_string())
        .ok_or_else(|| format!("a2ts case {case}: golden missing from migration doc"))?;

    let ts_string = String::from_utf8_lossy(&ts_code);
    if ts_string != expected {
        // PLAN-1066 T-07[B]/NC-25: scoped diagnostic; the author tree stays
        // byte-identical even on a failing case.
        crate::tests::diag_scope::write_scoped(
            &format!("test/a2ts/{case}/{name}.wrong.ts"),
            &ts_code,
        )?;
        panic!("Output differs from expected (diagnostic went to the scope)", );
    }

    Ok(())
}

#[test]
fn test_a2ts_wait_field_keeps_ordinary_property_access() {
    let source = r#"
type Data { wait int }
type Wrapped { data Data }
fn main() {
    var obj = { wait: 7 }
    obj = { wait: 42 }
    let data = Data { wait: 13 }
    let alias = data
    let wrapped = Wrapped { data: data }
    print(obj.wait)
    print(data.wait)
    print(alias.wait)
    print(wrapped.data.wait)
}
"#;
    let code = Parser::new(source).parse().unwrap();
    let mut sink = Sink::new("wait_field".into());
    TypeScriptTrans::new("wait_field".into())
        .trans(code, &mut sink)
        .unwrap();
    let bytes = sink.done().unwrap();
    let ts = std::str::from_utf8(bytes).unwrap();
    for receiver in ["obj", "data", "alias", "wrapped.data"] {
        assert!(ts.contains(&format!("{receiver}.wait")), "{ts}");
        assert!(!ts.contains(&format!("await {receiver}")), "{ts}");
    }
}

// === 01_basics ===
#[test]
#[ignore]
fn test_01_basics_001_hello() {
    test_a2ts("01_basics/001_hello").unwrap();
}
#[test]
#[ignore]
fn test_01_basics_002_func() {
    test_a2ts("01_basics/002_func").unwrap();
}
#[test]
#[ignore]
fn test_01_basics_003_comments() {
    test_a2ts("01_basics/003_comments").unwrap();
}
#[test]
#[ignore]
fn test_01_basics_004_unary() {
    test_a2ts("01_basics/004_unary").unwrap();
}
#[test]
#[ignore]
fn test_01_basics_005_multi_expr() {
    test_a2ts("01_basics/005_multi_expr").unwrap();
}
#[test]
#[ignore]
fn test_01_basics_006_const() {
    test_a2ts("01_basics/006_const").unwrap();
}
#[test]
#[ignore]
fn test_01_basics_007_nested_call() {
    test_a2ts("01_basics/007_nested_call").unwrap();
}
#[test]
#[ignore]
fn test_01_basics_008_bool_ops() {
    test_a2ts("01_basics/008_bool_ops").unwrap();
}

// === 02_types ===
#[test]
#[ignore]
fn test_02_types_001_struct() {
    test_a2ts("02_types/001_struct").unwrap();
}
#[test]
#[ignore]
fn test_02_types_002_enum() {
    test_a2ts("02_types/002_enum").unwrap();
}
#[test]
#[ignore]
fn test_02_types_003_alias() {
    test_a2ts("02_types/003_alias").unwrap();
}
#[test]
#[ignore]
fn test_02_types_004_type_alias() {
    test_a2ts("02_types/004_type_alias").unwrap();
}
#[test]
#[ignore]
fn test_02_types_005_nested_struct() {
    test_a2ts("02_types/005_nested_struct").unwrap();
}
#[test]
#[ignore]
fn test_02_types_006_enum_simple() {
    test_a2ts("02_types/006_enum_simple").unwrap();
}
#[test]
#[ignore]
fn test_02_types_007_many_fields() {
    test_a2ts("02_types/007_many_fields").unwrap();
}

// === 03_control_flow ===
#[test]
#[ignore]
fn test_03_control_flow_001_if() {
    test_a2ts("03_control_flow/001_if").unwrap();
}
#[test]
#[ignore]
fn test_03_control_flow_002_for() {
    test_a2ts("03_control_flow/002_for").unwrap();
}
#[test]
#[ignore]
fn test_03_control_flow_003_while() {
    test_a2ts("03_control_flow/003_while").unwrap();
}
#[test]
#[ignore]
fn test_03_control_flow_004_nested_if() {
    test_a2ts("03_control_flow/004_nested_if").unwrap();
}
#[test]
#[ignore]
fn test_03_control_flow_005_loop() {
    test_a2ts("03_control_flow/005_loop").unwrap();
}
#[test]
#[ignore]
fn test_03_control_flow_006_blocks() {
    test_a2ts("03_control_flow/006_blocks").unwrap();
}
#[test]
#[ignore]
fn test_03_control_flow_007_async_fn() {
    test_a2ts("03_control_flow/007_async_fn").unwrap();
}
#[test]
#[ignore]
fn test_03_control_flow_008_await_expr() {
    test_a2ts("03_control_flow/008_await_expr").unwrap();
}
#[test]
#[ignore]
fn test_03_control_flow_009_promise_return() {
    test_a2ts("03_control_flow/009_promise_return").unwrap();
}
#[test]
#[ignore]
fn test_03_control_flow_010_while_loop() {
    test_a2ts("03_control_flow/010_while_loop").unwrap();
}
#[test]
#[ignore]
fn test_03_control_flow_011_nested_loops() {
    test_a2ts("03_control_flow/011_nested_loops").unwrap();
}

// === 04_strings ===
#[test]
#[ignore]
fn test_04_strings_002_fstring_nested() {
    test_a2ts("04_strings/002_fstring_nested").unwrap();
}
#[test]
#[ignore]
fn test_04_strings_003_fstring_multi() {
    test_a2ts("04_strings/003_fstring_multi").unwrap();
}
#[test]
#[ignore]
fn test_04_strings_004_fstring_edge() {
    test_a2ts("04_strings/004_fstring_edge").unwrap();
}
#[test]
#[ignore]
fn test_04_strings_005_str_split() {
    test_a2ts("04_strings/005_str_split").unwrap();
}
#[test]
#[ignore]
fn test_04_strings_006_str_replace() {
    test_a2ts("04_strings/006_str_replace").unwrap();
}
#[test]
#[ignore]
fn test_04_strings_007_str_case() {
    test_a2ts("04_strings/007_str_case").unwrap();
}
#[test]
#[ignore]
fn test_04_strings_008_str_find() {
    test_a2ts("04_strings/008_str_find").unwrap();
}

// === 05_expressions ===
#[test]
#[ignore]
fn test_05_expressions_001_object() {
    test_a2ts("05_expressions/001_object").unwrap();
}
#[test]
#[ignore]
fn test_05_expressions_002_composition() {
    test_a2ts("05_expressions/002_composition").unwrap();
}
#[test]
#[ignore]
fn test_05_expressions_003_range_expr() {
    test_a2ts("05_expressions/003_range_expr").unwrap();
}
#[test]
#[ignore]
fn test_05_expressions_004_ternary() {
    test_a2ts("05_expressions/004_ternary").unwrap();
}
#[test]
#[ignore]
fn test_05_expressions_005_composition() {
    test_a2ts("05_expressions/005_composition").unwrap();
}
#[test]
#[ignore]
fn test_05_expressions_006_index() {
    test_a2ts("05_expressions/006_index").unwrap();
}
#[test]
#[ignore]
fn test_05_expressions_007_cast() {
    test_a2ts("05_expressions/007_cast").unwrap();
}

// === 06_pattern_matching ===
#[test]
#[ignore]
fn test_06_pattern_matching_001_hetero_enum() {
    test_a2ts("06_pattern_matching/001_hetero_enum").unwrap();
}
#[test]
#[ignore]
fn test_06_pattern_matching_002_switch_guards() {
    test_a2ts("06_pattern_matching/002_switch_guards").unwrap();
}
#[test]
#[ignore]
fn test_06_pattern_matching_003_wildcard() {
    test_a2ts("06_pattern_matching/003_wildcard").unwrap();
}
#[test]
#[ignore]
fn test_06_pattern_matching_004_nested_destructure() {
    test_a2ts("06_pattern_matching/004_nested_destructure").unwrap();
}
#[test]
#[ignore]
fn test_06_pattern_matching_005_multi_pattern() {
    test_a2ts("06_pattern_matching/005_multi_pattern").unwrap();
}
#[test]
#[ignore]
fn test_06_pattern_matching_006_enum_match() {
    test_a2ts("06_pattern_matching/006_enum_match").unwrap();
}
#[test]
#[ignore]
fn test_06_pattern_matching_007_option_match() {
    test_a2ts("06_pattern_matching/007_option_match").unwrap();
}
#[test]
#[ignore]
fn test_06_pattern_matching_008_literal_match() {
    test_a2ts("06_pattern_matching/008_literal_match").unwrap();
}

// === 07_ownership ===
#[test]
#[ignore]
fn test_07_ownership_001_union() {
    test_a2ts("07_ownership/001_union").unwrap();
}

// === 08_generics ===
#[test]
#[ignore]
fn test_08_generics_001_generic_fn() {
    test_a2ts("08_generics/001_generic_fn").unwrap();
}
#[test]
#[ignore]
fn test_08_generics_002_generic_extends() {
    test_a2ts("08_generics/002_generic_extends").unwrap();
}
#[test]
#[ignore]
fn test_08_generics_003_generic_struct() {
    test_a2ts("08_generics/003_generic_struct").unwrap();
}
#[test]
#[ignore]
fn test_08_generics_004_multi_param() {
    test_a2ts("08_generics/004_multi_param").unwrap();
}

// === 09_option_result ===
#[test]
#[ignore]
fn test_09_option_result_001_closure() {
    test_a2ts("09_option_result/001_closure").unwrap();
}
#[test]
#[ignore]
fn test_09_option_result_002_option_basic() {
    test_a2ts("09_option_result/002_option_basic").unwrap();
}
#[test]
#[ignore]
fn test_09_option_result_003_null_coalesce() {
    test_a2ts("09_option_result/003_null_coalesce").unwrap();
}
#[test]
#[ignore]
fn test_09_option_result_004_result_ok_err() {
    test_a2ts("09_option_result/004_result_ok_err").unwrap();
}
#[test]
#[ignore]
fn test_09_option_result_005_option_pattern() {
    test_a2ts("09_option_result/005_option_pattern").unwrap();
}
#[test]
#[ignore]
fn test_09_option_result_006_is_some() {
    test_a2ts("09_option_result/006_is_some").unwrap();
}
#[test]
#[ignore]
fn test_09_option_result_007_is_none() {
    test_a2ts("09_option_result/007_is_none").unwrap();
}
#[test]
#[ignore]
fn test_09_option_result_008_unwrap() {
    test_a2ts("09_option_result/008_unwrap").unwrap();
}
#[test]
#[ignore]
fn test_09_option_result_009_or_else() {
    test_a2ts("09_option_result/009_or_else").unwrap();
}
#[test]
#[ignore]
fn test_09_option_result_010_option_map() {
    test_a2ts("09_option_result/010_option_map").unwrap();
}
#[test]
#[ignore]
fn test_09_option_result_011_filter() {
    test_a2ts("09_option_result/011_filter").unwrap();
}

// === 10_collections ===
#[test]
#[ignore]
fn test_10_collections_001_array_basic() {
    test_a2ts("10_collections/001_array_basic").unwrap();
}
#[test]
#[ignore]
fn test_10_collections_002_array_methods() {
    test_a2ts("10_collections/002_array_methods").unwrap();
}
#[test]
#[ignore]
fn test_10_collections_003_map_type() {
    test_a2ts("10_collections/003_map_type").unwrap();
}
#[test]
#[ignore]
fn test_10_collections_004_set_type() {
    test_a2ts("10_collections/004_set_type").unwrap();
}
#[test]
#[ignore]
fn test_10_collections_005_object_literal() {
    test_a2ts("10_collections/005_object_literal").unwrap();
}

// === 11_methods ===
#[test]
#[ignore]
fn test_11_methods_001_method() {
    test_a2ts("11_methods/001_method").unwrap();
}
#[test]
#[ignore]
fn test_11_methods_002_struct_methods() {
    test_a2ts("11_methods/002_struct_methods").unwrap();
}
#[test]
#[ignore]
fn test_11_methods_003_ext() {
    test_a2ts("11_methods/003_ext").unwrap();
}
#[test]
#[ignore]
fn test_11_methods_004_static_method() {
    test_a2ts("11_methods/004_static_method").unwrap();
}
#[test]
#[ignore]
fn test_11_methods_005_method_params() {
    test_a2ts("11_methods/005_method_params").unwrap();
}

// === 12_specs ===
#[test]
#[ignore]
fn test_12_specs_001_basic_spec() {
    test_a2ts("12_specs/001_basic_spec").unwrap();
}
#[test]
#[ignore]
fn test_12_specs_002_spec() {
    test_a2ts("12_specs/002_spec").unwrap();
}
#[test]
#[ignore]
fn test_12_specs_003_spec_generic() {
    test_a2ts("12_specs/003_spec_generic").unwrap();
}

// === 13_delegation ===
#[test]
#[ignore]
fn test_13_delegation_001_delegation() {
    test_a2ts("13_delegation/001_delegation").unwrap();
}
#[test]
#[ignore]
fn test_13_delegation_002_delegation_fn() {
    test_a2ts("13_delegation/002_delegation_fn").unwrap();
}

// === 14_modules ===
#[test]
#[ignore]
fn test_14_modules_001_basic_import() {
    test_a2ts("14_modules/001_basic_import").unwrap();
}
#[test]
#[ignore]
fn test_14_modules_002_named_import() {
    test_a2ts("14_modules/002_named_import").unwrap();
}
#[test]
#[ignore]
fn test_14_modules_003_export_fn() {
    test_a2ts("14_modules/003_export_fn").unwrap();
}

// === 15_type_conversion ===
#[test]
#[ignore]
fn test_15_type_conversion_001_cast() {
    test_a2ts("15_type_conversion/001_cast").unwrap();
}
#[test]
#[ignore]
fn test_15_type_conversion_002_to() {
    test_a2ts("15_type_conversion/002_to").unwrap();
}

// === 18_ts_interop ===
#[test]
#[ignore]
fn test_18_ts_interop_001_for_each() {
    test_a2ts("18_ts_interop/001_for_each").unwrap();
}

// ============================================================================
// Inline-source regression tests (AutoDown Phase 0 findings)
// ============================================================================

fn transpile_inline(name: &str, src: &str) -> String {
    let _scope = crate::scope_manager::ScopeManager::new();
    let mut parser = Parser::from(src);
    let ast = parser.parse().expect("parse failed");
    let mut sink = Sink::new(name.into());
    let mut trans = TypeScriptTrans::new(name.into());
    trans.trans(ast, &mut sink).expect("trans failed");
    let bytes = sink.done().expect("sink failed");
    String::from_utf8_lossy(&bytes).into_owned()
}

/// `List<int?>` must map to `(number | null)[]`, not `number | null[]`
/// (the latter means "number OR array-of-null").
#[test]
fn test_nullable_list_element_is_parenthesized() {
    let out = transpile_inline(
        "nullable_list",
        "fn first(xs List<int?>) int? {\n    return xs[0]\n}\n",
    );
    assert!(out.contains("(number | null)[]"), "output:\n{}", out);
    assert!(!out.contains("number | null[]"), "output:\n{}", out);
}

/// Top-level functions and type declarations get `export` so the emitted
/// module is usable as a library.
#[test]
fn test_top_level_decls_are_exported() {
    let out = transpile_inline(
        "export_decls",
        "type P {\n    x int\n}\n\nfn make() int {\n    return 1\n}\n",
    );
    assert!(out.contains("export class P"), "output:\n{}", out);
    assert!(out.contains("export function make("), "output:\n{}", out);
}

/// The user-defined `main` function is emitted and called, but NOT exported.
#[test]
fn test_main_is_not_exported() {
    let out = transpile_inline(
        "main_not_exported",
        "fn helper() int {\n    return 1\n}\n\nfn main() {\n    print(helper())\n}\n",
    );
    assert!(out.contains("function main()"), "output:\n{}", out);
    assert!(!out.contains("export function main"), "output:\n{}", out);
    assert!(out.contains("main();"), "output:\n{}", out);
}

/// Top-level `const` stays at module scope (not swallowed into a synthesized
/// `main()` where other functions cannot see it), and no empty `main()`
/// trailer is emitted when there are no top-level statements.
#[test]
fn test_top_level_const_stays_at_top_level() {
    let out = transpile_inline(
        "top_const",
        "const BASE int = 2\n\nfn double(x int) int {\n    return x * BASE\n}\n",
    );
    assert!(out.contains("const BASE: number = 2;"), "output:\n{}", out);
    assert!(out.contains("return x * BASE;"), "output:\n{}", out);
    // No top-level statements -> no synthesized main() wrapper or call.
    assert!(!out.contains("function main"), "output:\n{}", out);
    assert!(!out.contains("main();"), "output:\n{}", out);
}

/// Top-level statements still get wrapped in a synthesized main() that is
/// called (existing behavior preserved).
#[test]
fn test_main_synthesis_for_top_level_statements() {
    let out = transpile_inline("synth_main", "print(\"hi\")\n");
    assert!(out.contains("function main(): void"), "output:\n{}", out);
    assert!(out.contains("main();"), "output:\n{}", out);
}
