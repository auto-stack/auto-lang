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
        "45054443a782166d7a89a1522ed5cccee07ff26dcc3e3eab883d5dc2ca85a977",
    ),
    (
        "aace_gen_kinds.at",
        66939,
        "3a08eec7c179bf760fd2f0ff8faceeaa354fb74372f22c3f80296157912a8493",
    ),
    (
        "aace_gen_lexer.at",
        79976,
        "8dc4ad309f5f12e1581f3236ce6dcdac1322b80543dab966f2d260849a3015bc",
    ),
    (
        "aace_gen_parser.at",
        122938,
        "4a7cfa9b70630e05a4210f3412ae50313fd50165274980a285dbf06fd079a3d9",
    ),
    (
        "aace_gen_ast.at",
        50576,
        "628e59a62f789e9af316afd0fec0d1ac0b3f95cba5a38c45ba403beff118bf8e",
    ),
];
const CONF_B_LOCK: &[(&str, usize, &str)] = &[
    (
        "aace_frontend_rt.at",
        38843,
        "fa4488e92f1235329aa2f0e0fd4ebd6be7d056211406e8f61807b8f1cc6460e3",
    ),
    (
        "aace_gen_kinds.at",
        66941,
        "2b8c3f0e8b3122983f61f35c03b63e7036a4a91ea24639edf4b2d2de39352b34",
    ),
    (
        "aace_gen_lexer.at",
        79976,
        "808604f445054571e87406ea314849538f30ccffd950e6126e3009970a99e162",
    ),
    (
        "aace_gen_parser.at",
        122938,
        "a2cfa3a80a655c3e1c800016db0add3f64d090c77d6cd44f61fd48046c80fd87",
    ),
    (
        "aace_gen_ast.at",
        50576,
        "d759d6f0d485a9694f706ef2b8bb04ccadf7484531f58962454c535c75d0d26f",
    ),
];
const CONF_GRAMMAR: &str = "auto-source/config-document+auto-config";
const CONF_GRAMMAR_ID: &str = "130f7519724d77c03e26d759a74c43c163993b5a13209752c9b50b86a0ed02cd";
const CONF_A_DOMAIN: &str = "90b3c4d025db64549b677d0bee91e7ccfedae23f0dcbb201fdfc11f3a6038f17";
const CONF_A_SOURCE: &str = "6874de7e7efaed38ad32b509ae073ed645355a50d51821ae600faa9a60974ed5";
const CONF_B_DOMAIN: &str = "f6ea943467939859c42a4208cc4ce5b580d7bd00205f6bf92aa3280873951213";
const CONF_B_SOURCE: &str = "1cc4410d0e9c37ad0491bdfa5f48c5bcb3ce6e0260749ddfe1008f0cb0909578";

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
