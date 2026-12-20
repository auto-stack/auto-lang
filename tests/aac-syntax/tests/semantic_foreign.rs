#![cfg(windows)]

use ace_aac_syntax_conformance::{run_foreign_type_case, run_semantic_foreign_case};
use std::{fs, path::PathBuf};

const RICH_BOOL: &str = "use.rs f0_rich\nfn main() bool { return rich_is_longer(\"hello\", 4) }";
const RICH_FALLIBLE: &str = "use.rs f0_rich\nfn main() int { return rich_find(\"hello\", 111) }";

fn prepared_page(fixture: &str) -> (Vec<u8>, String) {
    let root = PathBuf::from(
        std::env::var_os("AAC1047_FOREIGN_FIXTURE").expect("prepare the 967 foreign fixtures"),
    )
    .join(fixture);
    let page = fs::read(root.join("source-declarations.json")).expect("normalized 967 SourceDecls");
    let authority = fs::read_to_string(root.join("authority.blake3"))
        .expect("independently prepared authority");
    assert_eq!(authority.trim(), blake3::hash(&page).to_hex().as_str());
    (page, authority.trim().to_owned())
}

fn check_admission(source: &str, page: &[u8], authority: &str, calls: &[&str]) {
    // The source facts retain one deferred declaration per import. With the
    // same authorized page the whole-module verifier can resolve those calls.
    let facts = run_foreign_type_case(source, page, authority).expect("foreign type facts");
    assert!(facts.starts_with("aac.type-report/1\n"), "{facts}");
    assert!(!facts.contains("hir("), "{facts}");
    let pending = facts.lines().filter(|line| line.starts_with("PENDING 4 "));
    let imports = source.lines().filter(|line| line.starts_with("use."));
    assert_eq!(pending.count(), imports.count(), "{facts}");

    let hir = run_semantic_foreign_case(source, page, authority).expect("checked foreign HIR");
    assert!(hir.starts_with("hir(schema: "), "{hir}");
    assert!(hir.contains("name: \"main\"; body:"), "{hir}");
    assert!(!hir.contains("PENDING "), "{hir}");

    // These fixtures admit every provider in page order. An fd indexes its
    // signature (result, arity, parameter lanes), not its declaration number.
    let entries: Vec<serde_json::Value> = serde_json::from_slice(page).unwrap();
    let mut offset = 0;
    let mut expected = Vec::new();
    for entry in entries {
        if calls.contains(&entry["name"].as_str().unwrap()) {
            expected.push(offset);
        }
        offset += 2 + entry["function"]["resource"]["params"]
            .as_array()
            .unwrap()
            .len();
    }
    assert_eq!(expected.len(), calls.len(), "missing fixture for {calls:?}");
    let mut actual: Vec<usize> = hir
        .lines()
        .filter_map(|line| line.split_once("callee: \"fd"))
        .map(|(_, tail)| tail.split_once('"').unwrap().0.parse().unwrap())
        .collect();
    actual.sort_unstable();
    assert_eq!(actual, expected, "{calls:?}: {hir}");
}

#[test]
fn checks_source_calls_before_whole_hir_admission() {
    let (page, authority) = prepared_page("");
    let run =
        |source: &str| run_semantic_foreign_case(source, &page, &authority).expect("Auto frontend");
    check_admission(RICH_BOOL, &page, &authority, &["rich_is_longer"]);
    check_admission(RICH_FALLIBLE, &page, &authority, &["rich_find"]);
    let wrong_arg = RICH_BOOL.replace(", 4)", ", true)");
    let start = wrong_arg.find("true").unwrap();
    assert_eq!(
        run(wrong_arg.as_str()),
        format!("ERROR type.argument 0 {start}..{}\n", start + 4)
    );
    let wrong_result = RICH_BOOL.replace("() bool", "() int");
    let start = wrong_result.find("rich_is_longer").unwrap();
    let end = wrong_result.find(") }").unwrap() + 1;
    assert_eq!(
        run(wrong_result.as_str()),
        format!("ERROR type.return 0 {start}..{end}\n")
    );
}

#[test]
fn rejects_substituted_physical_layout_and_unknown_provider() {
    let (page, authority) = prepared_page("");
    let mut changed: serde_json::Value = serde_json::from_slice(&page).unwrap();
    changed[0]["physical_table_digest"] = serde_json::Value::String("0".repeat(64));
    let altered = serde_json::to_vec(&changed).unwrap();
    assert_eq!(
        run_semantic_foreign_case(RICH_BOOL, &altered, &authority).expect("Auto frontend"),
        "ERROR foreign.authority 0 7..14\n"
    );
    let unknown = RICH_BOOL.replace("f0_rich", "unknown");
    assert_eq!(
        run_semantic_foreign_case(&unknown, &page, &authority).expect("Auto frontend"),
        "ERROR foreign.provider 0 7..14\n"
    );
}

#[test]
fn checks_c_provider_handle_credentials_and_callback_targets() {
    let (page, authority) = prepared_page("c-provider");
    let run =
        |source: &str| run_semantic_foreign_case(source, &page, &authority).expect("Auto frontend");
    let handle_flow = concat!(
        "use.c f0_c\nfn main() int {\n",
        "    let h int = f0c_counter_create(7)\n",
        "    let v int = f0c_counter_get(h)\n",
        "    let d int = f0c_counter_destroy(h)\n",
        "    return v + d\n}",
    );
    let callback = concat!(
        "use.c f0_c\n",
        "fn adjust(ctx int, item int) int { return ctx + item }\n",
        "fn main() int { return f0c_apply(adjust, 1, 2, 3) }\n",
    );
    check_admission(
        handle_flow,
        &page,
        &authority,
        &[
            "f0c_counter_create",
            "f0c_counter_get",
            "f0c_counter_destroy",
        ],
    );
    check_admission(callback, &page, &authority, &["f0c_apply"]);

    let unissued = handle_flow.replace("f0c_counter_create(7)", "7");
    let site = unissued.find("get(h)").unwrap() + "get(".len();
    assert_eq!(
        run(&unissued),
        format!("ERROR foreign.handle-owner 0 {site}..{}\n", site + 1)
    );

    let misdeclared = callback
        .replace("item int", "item bool")
        .replace("ctx + item", "ctx");
    let site = misdeclared.find("apply(adjust").unwrap() + "apply(".len();
    assert_eq!(
        run(&misdeclared),
        format!("ERROR type.argument 0 {site}..{}\n", site + "adjust".len())
    );
    let indirect = callback.replace(
        "return f0c_apply(adjust",
        "let selected = adjust\n return f0c_apply(selected",
    );
    let site = indirect.find("apply(selected").unwrap() + "apply(".len();
    assert_eq!(
        run(&indirect),
        format!(
            "ERROR foreign.callback-target 0 {site}..{}\n",
            site + "selected".len()
        )
    );
}

#[test]
fn compares_c_record_name_field_order_and_lane_types() {
    let (page, authority) = prepared_page("c-provider");
    let run =
        |source: &str| run_semantic_foreign_case(source, &page, &authority).expect("Auto frontend");
    let source = concat!(
        "use.c f0_c\n",
        "type f0c_point { x int; y int }\n",
        "fn main() int {\n",
        "    let p f0c_point = f0c_point(3, 4)\n",
        "    return f0c_point_sum(p)\n}",
    );
    check_admission(source, &page, &authority, &["f0c_point_sum"]);
    for candidate in [
        source.replace("x int; y int", "y int; x int"),
        source.replace("x int; y int", "x bool; y int"),
        source
            .replace(" f0c_point ", " my_point ")
            .replace("f0c_point(", "my_point("),
    ] {
        let site = candidate.find("f0c_point_sum").unwrap();
        assert_eq!(
            run(&candidate),
            format!(
                "ERROR foreign.layout 0 {site}..{}\n",
                site + "f0c_point_sum".len()
            )
        );
    }
}

#[test]
fn keeps_credentials_distinct_between_admitted_c_providers() {
    let (page, authority) = prepared_page("c-alternate");
    let source = concat!(
        "use.c f0_c\nuse.c f0_alternate\n",
        "fn main() int {\n",
        "    let h int = alternative_counter_create(7)\n",
        "    return alternative_counter_get(h)\n}",
    );
    let run =
        |source: &str| run_semantic_foreign_case(source, &page, &authority).expect("Auto frontend");
    check_admission(
        source,
        &page,
        &authority,
        &["alternative_counter_create", "alternative_counter_get"],
    );
    let foreign = source.replace("alternative_counter_create(", "f0c_counter_create(");
    let site = foreign.find("get(h)").unwrap() + "get(".len();
    assert_eq!(
        run(&foreign),
        format!("ERROR foreign.handle-owner 0 {site}..{}\n", site + 1)
    );
}
