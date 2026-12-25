//! PLAN-1451: generator version verification and same-version relock.
//!
//! V-04: on the relocked scalar generated bundle (auto-parser@c72274c), the
//! incremental lexer diagnostics keep untouched prefix errors, drop deleted
//! errors, report new errors in the rescanned segment and shift untouched
//! suffix errors by the byte delta; every case matches a clean cold parse and
//! out-of-range edit headers are refused without a trap. Host semantic output
//! matches the internal entry and the host publish boundary leaves no partial
//! output.

use ace_aac_syntax_conformance::m4_native::run_native;
use ace_aac_syntax_conformance::m4_profiles::{assemble_profile_files, fixture_profile_files};

fn lit(s: &str) -> String {
    format!("{s:?}")
}

/// Build the payload format consumed by `aace_incremental_diag_report`:
/// `e_start|e_end|ins_len|old_len\n<old bytes><inserted bytes>`.
fn payload(old: &str, start: usize, end: usize, ins: &str) -> String {
    format!("{start}|{end}|{}|{}\n{old}{ins}", ins.len(), old.len())
}

fn section<'a>(report: &'a str, name: &str) -> &'a str {
    let marker = format!("=== {name} ===\n");
    let rest = report
        .split_once(&marker)
        .unwrap_or_else(|| panic!("missing section {name} in {report}"))
        .1;
    match rest.split_once("=== ") {
        Some((body, _)) => body,
        None => rest,
    }
}

fn fresh_and_inc(report: &str) -> (&str, &str) {
    let (_, rest) = report
        .split_once("\nFRESH\n")
        .unwrap_or_else(|| panic!("missing FRESH in {report}"));
    let (fresh, inc) = rest
        .split_once("INC\n")
        .unwrap_or_else(|| panic!("missing INC in {report}"));
    (fresh.trim_end(), inc.trim_end())
}

fn main_driver(cases: &[(&str, &str)], headers: &[&str], host_src: &str) -> String {
    let mut out = String::new();
    out.push_str("use app.aace_gen_ast.aace_incremental_diag_report\n");
    out.push_str("use app.aace_gen_ast.aace_incremental_report\n");
    out.push_str("use app.aace_gen_ast.aace_host_semantic_dump\n");
    out.push_str("use app.aace_gen_ast.aace_host_publish_neg\n");
    out.push_str("fn main() Str {\n");
    out.push_str("    var s = \"\"\n");
    for (name, payload) in cases {
        out.push_str(&format!(
            "    s = s + \"=== {name} ===\\n\" + aace_incremental_diag_report({})\n",
            lit(payload)
        ));
    }
    for (idx, payload) in headers.iter().enumerate() {
        out.push_str(&format!(
            "    s = s + \"=== H{idx} ===\\n\" + aace_incremental_report({})\n",
            lit(payload)
        ));
    }
    out.push_str(&format!(
        "    s = s + \"=== HOST ===\\n\" + aace_host_semantic_dump({})\n",
        lit(host_src)
    ));
    out.push_str("    s = s + \"=== PUB_BAD_CAPS ===\\n\" + aace_host_publish_neg(\"bad_caps\")\n");
    out.push_str("    s = s + \"=== PUB_BAD_ROWS ===\\n\" + aace_host_publish_neg(\"bad_rows\")\n");
    out.push_str(
        "    s = s + \"=== PUB_PRE ===\\n\" + aace_host_publish_neg(\"prepopulated_rows\")\n",
    );
    out.push_str("    return s\n}\n");
    out
}

#[test]
fn v04_incremental_diagnostics_bounds_and_host_output_on_relocked_bundle() {
    let started = std::time::Instant::now();
    let files = fixture_profile_files("scalar").expect("validated scalar relock");
    let (bundle, closure) = assemble_profile_files("scalar", &files).expect("assemble");
    assert_eq!(bundle.source_hash.len(), 64);
    assert!(bundle
        .files
        .iter()
        .any(|(_, src)| src.contains("aace_incremental_diag_report")));
    // Use only the five validated generated modules plus the driver; the
    // profile closure's extra adapter modules are not needed here.
    let mut mods: Vec<(String, String)> = files;
    let _ = closure;

    let add_old = "fn f0() int { return 0 }\nfn f1() int { return 1 }\nfn f2() int { return 2 }\nfn f3() int { return 3 }\n";
    let add_pos = add_old.find("return 1").expect("return 1");
    let add_case = payload(add_old, add_pos, add_pos + 8, "return @");

    let retain_old = "fn f0() int { return 0 }\n@\nfn f1() int { return 1 }\nfn f2() int { return 2 }\nfn f3() int { return 3 }\n";
    let retain_at = retain_old.find('@').expect("@");
    let retain_pos = retain_old.find("return 2").expect("return 2");
    let retain_case = payload(retain_old, retain_pos, retain_pos + 8, "return 3");

    let shift_old = "fn f0() int { return 0 }\nfn f1() int { return 1 }\nfn f2() int { return 2 }\n@\nfn f3() int { return 3 }\n";
    let shift_at = shift_old.find('@').expect("@");
    let shift_pos = shift_old.find("return 0").expect("return 0");
    let shift_case = payload(shift_old, shift_pos, shift_pos + 8, "return 10");

    let delete_old = "fn f0() int { return 0 }\n@\nfn f1() int { return 1 }\nfn f2() int { return 2 }\nfn f3() int { return 3 }\n";
    let delete_at = delete_old.find('@').expect("@");
    let delete_case = payload(delete_old, delete_at, delete_at + 1, "");

    let old = "fn f() int { return 1 }\n";
    let bounds_over = format!("2147483648|1|0|{}\n{old}", old.len());
    let bounds_end = format!("0|{}|0|{}\n{old}", old.len() + 1, old.len());
    let bounds_len = format!("0|1|0|{}\n{old}", old.len() - 1);
    let headers = [
        bounds_over.as_str(),
        bounds_end.as_str(),
        bounds_len.as_str(),
    ];

    let host_src = "fn f0() int { return 0 }\n";
    mods.push((
        "main.at".to_string(),
        main_driver(
            &[
                ("ADD", &add_case),
                ("RETAIN", &retain_case),
                ("SHIFT", &shift_case),
                ("DELETE", &delete_case),
            ],
            &headers,
            host_src,
        ),
    ));
    let report = run_native("plan1451-v04-incremental", &mods)
        .unwrap_or_else(|e| panic!("relocked scalar incremental driver failed: {e}"));

    for name in ["ADD", "RETAIN", "SHIFT", "DELETE"] {
        let body = section(&report, name);
        assert!(body.contains("MATCH 1"), "{name}: match failed: {body}");
        let (fresh, inc) = fresh_and_inc(body);
        assert_eq!(
            fresh.trim_end(),
            inc.trim_end(),
            "{name}: incremental diagnostics != cold"
        );
    }
    // New error in the rescanned segment is reported at the inserted byte.
    let (fresh_add, _) = fresh_and_inc(section(&report, "ADD"));
    let lex_at = add_pos + "return ".len();
    assert!(
        fresh_add.contains(&format!("LEX {lex_at}..{}", lex_at + 1)),
        "ADD: {fresh_add}"
    );
    // Untouched prefix error is retained at its original byte range.
    assert!(
        section(&report, "RETAIN").contains(&format!("LEX {retain_at}..{}", retain_at + 1)),
        "RETAIN: {}",
        section(&report, "RETAIN")
    );
    // Untouched suffix error shifts by the +1 byte insertion delta.
    assert!(
        section(&report, "SHIFT").contains(&format!("LEX {}..{}", shift_at + 1, shift_at + 2)),
        "SHIFT: {}",
        section(&report, "SHIFT")
    );
    // Removed error disappears from both fresh and incremental diagnostics.
    let (fresh_del, _) = fresh_and_inc(section(&report, "DELETE"));
    assert!(!fresh_del.contains("LEX "), "DELETE: {fresh_del}");

    for idx in 0..3 {
        let body = section(&report, &format!("H{idx}"));
        assert!(
            body.starts_with("BAD_BOUNDS"),
            "H{idx}: expected BAD_BOUNDS, got {body}"
        );
    }
    // Host output matches the internal entry element-for-element on 32768 hosts.
    let host = section(&report, "HOST");
    assert!(host.starts_with("DUMP "), "HOST: {host}");
    assert!(host.contains("same=111"), "HOST mismatch: {host}");
    assert!(host.contains("layout=0,0,0"), "HOST layout: {host}");
    // Invalid internal pages and pre-populated outputs are refused with no
    // partial publication; errors return -1 and leave outputs unchanged.
    let bad_caps = section(&report, "PUB_BAD_CAPS");
    assert!(bad_caps.starts_with("PUB -1 ROWS 0 CAPS 0"), "{bad_caps}");
    let bad_rows = section(&report, "PUB_BAD_ROWS");
    assert!(bad_rows.starts_with("PUB -1 ROWS 0 CAPS 0"), "{bad_rows}");
    let pre = section(&report, "PUB_PRE");
    assert!(pre.starts_with("PUB -1 ROWS 1 CAPS 0"), "{pre}");

    println!(
        "PLAN-1451 V-04 incremental diagnostics/bounds/host: PASS ({:.3}s)",
        started.elapsed().as_secs_f64()
    );
}

const CONF_A_LOCK: &[(&str, usize, &str)] = &[
    (
        "aace_frontend_rt.at",
        38843,
        "3556762b4cd333ebf1a37b91ef5579b5a2b15e0d3243b0501209386d760bace6",
    ),
    (
        "aace_gen_kinds.at",
        66939,
        "0324998aabb665686f7c6eb7d38177d6dd9c25de1f85d5545bcbc2048cd90c8c",
    ),
    (
        "aace_gen_lexer.at",
        79976,
        "68ee103a044303f3e18e70d3a80bc157c43a7a2a72b4d0f00443e2e7fc6c9375",
    ),
    (
        "aace_gen_parser.at",
        119955,
        "fbff751dded3e75a3aa27ce62a047d192f88979550ed25d0e86663f52a61b5fe",
    ),
    (
        "aace_gen_ast.at",
        50576,
        "d3df2e2c9cd0ae2cff0912462c14de48b941ca07f140eab9efbd73108a8dba70",
    ),
];
const CONF_B_LOCK: &[(&str, usize, &str)] = &[
    (
        "aace_frontend_rt.at",
        38843,
        "c84bfd7c49fce64d4710e0618baa236a6636a75bd6189b4f2fe507440f090307",
    ),
    (
        "aace_gen_kinds.at",
        66941,
        "3bd648a94f0e82d0da02ee075ba95470d45adeed9a8c662de0128d955dba4d23",
    ),
    (
        "aace_gen_lexer.at",
        79976,
        "9febca2a951cc890d2be971e08f1a0449b01566972e30a6c5a3070336cac3874",
    ),
    (
        "aace_gen_parser.at",
        119955,
        "c56b7f2aa866b77186a8cf8581ba6ae4eb9d271ac60ddd7bc5c4ec86e7ebd4c3",
    ),
    (
        "aace_gen_ast.at",
        50576,
        "f2a3f827ca0298274dfe6fd8e626ae8200ef81fa46e8619e06d3dd48ba7887e0",
    ),
];
const CONF_GRAMMAR: &str = "auto-source/config-document+auto-config";
const CONF_GRAMMAR_ID: &str = "130f7519724d77c03e26d759a74c43c163993b5a13209752c9b50b86a0ed02cd";
const CONF_A_DOMAIN: &str = "90b3c4d025db64549b677d0bee91e7ccfedae23f0dcbb201fdfc11f3a6038f17";
const CONF_A_SOURCE: &str = "ae05d28db19cc6f327d04798c2cacba6b61c47c4a9e77c045a5ce0cdc90c1441";
const CONF_B_DOMAIN: &str = "f6ea943467939859c42a4208cc4ce5b580d7bd00205f6bf92aa3280873951213";
const CONF_B_SOURCE: &str = "59da158ff4f0febd325230e9bb6fa749ff9b880e7ad3610bbb5ba92249fc8ed5";

fn read_role_bundle(label: &str) -> Vec<(String, String)> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/aace-domain-rows")
        .join(label);
    [
        "aace_frontend_rt.at",
        "aace_gen_kinds.at",
        "aace_gen_lexer.at",
        "aace_gen_parser.at",
        "aace_gen_ast.at",
    ]
    .into_iter()
    .map(|name| {
        (
            name.to_string(),
            std::fs::read_to_string(dir.join(name)).unwrap(),
        )
    })
    .collect()
}

#[test]
fn v02_role_bundles_reject_swapped_mapping_old_module_and_forged_identity() {
    use ace_aac_syntax_conformance::m4_profiles::validate_custom_bundle;

    let a = read_role_bundle("conf-a");
    let b = read_role_bundle("conf-b");
    // Same GrammarId does not make two mappings interchangeable: conf-a and
    // conf-b share the grammar identity but carry distinct domain/source hashes.
    assert!(a[2].1.contains(&format!("grammar_id={CONF_GRAMMAR_ID}")));
    assert!(b[2].1.contains(&format!("grammar_id={CONF_GRAMMAR_ID}")));
    let err = validate_custom_bundle(
        "conf-b-under-a-lock",
        &b,
        CONF_A_LOCK,
        CONF_GRAMMAR,
        CONF_A_DOMAIN,
        CONF_A_SOURCE,
        CONF_GRAMMAR_ID,
    )
    .expect_err("conf-b must not pass as conf-a despite equal GrammarId");
    assert!(
        err.contains("SHA-256 drift")
            || err.contains("domain digest")
            || err.contains("source hash"),
        "{err}"
    );
    // Swap one old/different module (config-document kinds) into conf-a:
    // same GrammarId, different bytes -> refused before compile.
    let mut config_doc = fixture_profile_files("config-document").expect("config-document lock");
    let kinds = config_doc
        .iter_mut()
        .find(|(name, _)| name == "aace_gen_kinds.at")
        .expect("kinds")
        .1
        .clone();
    let mut swapped = a.clone();
    swapped
        .iter_mut()
        .find(|(name, _)| name == "aace_gen_kinds.at")
        .expect("kinds")
        .1 = kinds;
    let err = validate_custom_bundle(
        "conf-a-with-foreign-kinds",
        &swapped,
        CONF_A_LOCK,
        CONF_GRAMMAR,
        CONF_A_DOMAIN,
        CONF_A_SOURCE,
        CONF_GRAMMAR_ID,
    )
    .expect_err("a module from another bundle must be refused even with same GrammarId");
    assert!(
        err.contains("SHA-256 drift") || err.contains("byte drift"),
        "{err}"
    );
    // Valid conf-a and conf-b still pass their own locks (control).
    validate_custom_bundle(
        "conf-a",
        &a,
        CONF_A_LOCK,
        CONF_GRAMMAR,
        CONF_A_DOMAIN,
        CONF_A_SOURCE,
        CONF_GRAMMAR_ID,
    )
    .expect("conf-a control");
    validate_custom_bundle(
        "conf-b",
        &b,
        CONF_B_LOCK,
        CONF_GRAMMAR,
        CONF_B_DOMAIN,
        CONF_B_SOURCE,
        CONF_GRAMMAR_ID,
    )
    .expect("conf-b control");
    println!("PLAN-1451 V-02 swapped mapping/module forgery: PASS");
}
