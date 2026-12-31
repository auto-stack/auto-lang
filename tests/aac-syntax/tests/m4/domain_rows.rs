//! PLAN-1429: M4 Config, AGE and AutoUI real role side-table consumer.
//!
//! Covers:
//! - V-01: Config three-dep document and AGE/UI component declarations read
//!   through the real generated 5-column role rows plus the same-generation
//!   10-column AST; exact role names and spans, multi-line msg variants with
//!   zero dropped rows, payload slots, model fields, handler parameters and
//!   no pseudo-roles for ordinary code.
//! - V-02: same-source A -> B -> A legal mapping switch (real `cfg-pair`,
//!   `ui-box` and prefixless `widget_box` rows), only designated consumer rows
//!   change and toggle back restores; same file placed in a second module
//!   keeps project positions and round-trips the original slices.
//! - V-03: mutated row index, role, range, extra duplicate, deleted required
//!   row, wrong generation and bad alignment are rejected before consumption
//!   with named codes and zero partial declarations; valid input replays.

use ace_aac_syntax_conformance::m4_profiles::{
    assemble_custom_bundle, assemble_profile_files, fixture_profile_files,
};
use ace_aac_syntax_conformance::DIGEST_SOURCE;

const DOMAINS_AT: &str = include_str!("../../../../aac/semantics/domains/domains.at");
const DOMAIN_ROWS_AT: &str = include_str!("../../../../aac/semantics/domains/domain_rows.at");

// PLAN-1429 independently generated custom bundles (auto-parser@c72274c).
// Locked `(name, bytes, sha256)` rows; see the plan §9 for the generator
// commands (Config `--domain-map`, UI `--domain-map` and `--dialect`).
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
const CONF_A_GRAMMAR: &str = "auto-source/config-document+auto-config";
const CONF_A_GRAMMAR_ID: &str = "130f7519724d77c03e26d759a74c43c163993b5a13209752c9b50b86a0ed02cd";
const CONF_A_DOMAIN: &str = "90b3c4d025db64549b677d0bee91e7ccfedae23f0dcbb201fdfc11f3a6038f17";
const CONF_A_SOURCE: &str = "6874de7e7efaed38ad32b509ae073ed645355a50d51821ae600faa9a60974ed5";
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
const CONF_B_DOMAIN: &str = "f6ea943467939859c42a4208cc4ce5b580d7bd00205f6bf92aa3280873951213";
const CONF_B_SOURCE: &str = "1cc4410d0e9c37ad0491bdfa5f48c5bcb3ce6e0260749ddfe1008f0cb0909578";
const CUS_A_LOCK: &[(&str, usize, &str)] = &[
    (
        "aace_frontend_rt.at",
        38806,
        "725df89c0e45ad1063c1c95e6d38d5ae300de0ac55f629fc1831b824496d115a",
    ),
    (
        "aace_gen_kinds.at",
        7130,
        "fed7ea9f502d38b4a3b29e90570324e58dfe9f426dfd67a08ad7d8f2a59cd02f",
    ),
    (
        "aace_gen_lexer.at",
        44933,
        "3fe5291e0cb417ecfb49f8b29c40a08a65729adf7a03e6a1cff9bbd91b58f7ea",
    ),
    (
        "aace_gen_parser.at",
        73051,
        "5d3b4dc253fef122c6e78920028cf3d1fb3985f033e98c1814531c509f7f9fe0",
    ),
    (
        "aace_gen_ast.at",
        50539,
        "92b9846643176139d246d3bc10f2e515b061651d07b6d9d2634528a5b4147bec",
    ),
];
const CUS_A_GRAMMAR_ID: &str = "176919ecdc004b8d511c36245df34be4a59308dc6c875e854b35cf6a66549ed8";
const CUS_A_DOMAIN: &str = "69b9bd7d3f61853ca3e490ac4661c04575a52e417846123d5be001a78d4400e0";
const CUS_A_SOURCE: &str = "7f7e72738e44d4691fab3277ab44e67eabf63d2e156773b4d19edc763f78e7aa";
const CUS_B_LOCK: &[(&str, usize, &str)] = &[
    (
        "aace_frontend_rt.at",
        38806,
        "2fc96bd1f62d92a7709ccd1809aa186fde4c9995e2020343be9d09ebaacc0c9c",
    ),
    (
        "aace_gen_kinds.at",
        7130,
        "510ccae4587ae3513d3f835c88747473c25ffa69a14eb800d8069d0d97811d83",
    ),
    (
        "aace_gen_lexer.at",
        44933,
        "8fc220368016525422cd812174d9cf0dded2faedeefcda4241f5199b170e0d49",
    ),
    (
        "aace_gen_parser.at",
        73051,
        "e14839a2c025e0e2ff24818bd6502bb5c7305c0ab66c764946a124d68bdb210d",
    ),
    (
        "aace_gen_ast.at",
        50539,
        "d9c0e8b1e2f0e47db1eca750cf8b12de7a3ee54e32dbade3bff17a92998e4232",
    ),
];
const CUS_B_DOMAIN: &str = "a3e80d0b84aee1719e53760dea9e26b9efbda9eecc46aef1fb20a190dbbc8e37";
const CUS_B_SOURCE: &str = "28794b7c53355ff059b4ba098d863bf4b9f4f31f1ff150536bf7b447ea9a442d";
const UI_COMPONENT_LOCK: &[(&str, usize, &str)] = &[
    (
        "aace_frontend_rt.at",
        38853,
        "36bbaef4b761e71da8abae1bb0876871afe75b94954e74d405b4c19db48c431f",
    ),
    (
        "aace_gen_kinds.at",
        135437,
        "e69f875f71f88cb2afed9ebf2a598cf44e6bbcd1a0828b46f30a2d93469f2245",
    ),
    (
        "aace_gen_lexer.at",
        80385,
        "aa67a237972588c9bc24ea68b7018a8a921cf5b28a5e0202f6b9f21669eeca1b",
    ),
    (
        "aace_gen_parser.at",
        238649,
        "e8e25720fe23325ba36785f85acb0180019dc349ed2b5500aa9fb810304511c6",
    ),
    (
        "aace_gen_ast.at",
        50586,
        "2920ca171326de7b9acbfd8de69a7aeb183237642620d2998ceda6eae3390e68",
    ),
];
const UI_COMPONENT_GRAMMAR: &str = "auto-source/age-component+auto-ui-component";
const UI_COMPONENT_GRAMMAR_ID: &str =
    "e7c37b715a4950595266612d94f0ba0f442004a1f8c7a388587fd7ef58cc38c7";
const UI_COMPONENT_DOMAIN: &str =
    "a4164a6750d6a31e4230468f76d73d90ceb1b9f29d19556798dd38e6d487fa6f";
const UI_COMPONENT_SOURCE: &str =
    "eb6eb8361edafcf1c7bd22f019bb0c409014f25ed6f6d371cba3e8b0669c5408";

const MINI_AGE_LOCK: &[(&str, usize, &str)] = &[
    (
        "aace_frontend_rt.at",
        38805,
        "8c60cad64fd451d6ddb516f55427b4941beb1082ed1feb97d4c64b127b4cff6c",
    ),
    (
        "aace_gen_kinds.at",
        21179,
        "d0ad0c00d1d2cdefa8046dfe471043d19c2da63bb7fdda0f4160cabfc14412ac",
    ),
    (
        "aace_gen_lexer.at",
        51971,
        "5c258a4d4f293a9a44cbe2b3dcfc4f6250f1ef6b533d4fc594b948e95c10623d",
    ),
    (
        "aace_gen_parser.at",
        81979,
        "d3b6b28c86c09dc41d1b4dfe3b81b91d8aa24c343c9b1bf721fce44b4a79b08c",
    ),
    (
        "aace_gen_ast.at",
        50538,
        "d052b352681e3017ec013de35fd667a64eedb794c423df062ab9561bceed9c0a",
    ),
];
const MINI_AGE_GRAMMAR: &str = "mini-age";
const MINI_AGE_GRAMMAR_ID: &str =
    "b3833991fa80b5d29d5dacd8dd566d76a761de7c700f367ac592677f72448e97";
const MINI_AGE_DOMAIN: &str = "d60e6b630aa7b4285aea16c158ff4495975665e81474f0e6141a33dd18f4a500";
const MINI_AGE_SOURCE: &str = "98221b3a1bcd20f0ce839d5b934544ab373c89aa2047000bda80c139a91209a1";

const GENERATED_FILES: [&str; 5] = [
    "aace_frontend_rt.at",
    "aace_gen_kinds.at",
    "aace_gen_lexer.at",
    "aace_gen_parser.at",
    "aace_gen_ast.at",
];

fn read_bundle(label: &str) -> Vec<(String, String)> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/aace-domain-rows")
        .join(label);
    let mut out = Vec::with_capacity(5);
    for name in GENERATED_FILES {
        let raw = std::fs::read(dir.join(name))
            .unwrap_or_else(|e| panic!("read fixture {label}/{name}: {e}"));
        out.push((
            name.to_string(),
            String::from_utf8(raw).expect("fixture module is UTF-8"),
        ));
    }
    out
}

fn custom_bundle(label: &str) -> Vec<(String, String)> {
    let files = read_bundle(label);
    let (grammar, gid, domain, source, lock): (&str, &str, &str, &str, &[(&str, usize, &str)]) =
        match label {
            "conf-a" => (
                CONF_A_GRAMMAR,
                CONF_A_GRAMMAR_ID,
                CONF_A_DOMAIN,
                CONF_A_SOURCE,
                CONF_A_LOCK,
            ),
            "conf-b" => (
                CONF_A_GRAMMAR,
                CONF_A_GRAMMAR_ID,
                CONF_B_DOMAIN,
                CONF_B_SOURCE,
                CONF_B_LOCK,
            ),
            "cus-a" => (
                "custom-ui",
                CUS_A_GRAMMAR_ID,
                CUS_A_DOMAIN,
                CUS_A_SOURCE,
                CUS_A_LOCK,
            ),
            "cus-b" => (
                "custom-ui",
                CUS_A_GRAMMAR_ID,
                CUS_B_DOMAIN,
                CUS_B_SOURCE,
                CUS_B_LOCK,
            ),
            "ui-component" => (
                UI_COMPONENT_GRAMMAR,
                UI_COMPONENT_GRAMMAR_ID,
                UI_COMPONENT_DOMAIN,
                UI_COMPONENT_SOURCE,
                UI_COMPONENT_LOCK,
            ),
            "mini-age" => (
                MINI_AGE_GRAMMAR,
                MINI_AGE_GRAMMAR_ID,
                MINI_AGE_DOMAIN,
                MINI_AGE_SOURCE,
                MINI_AGE_LOCK,
            ),
            other => panic!("unknown custom fixture {other}"),
        };
    let (_, closure) = assemble_custom_bundle(label, &files, lock, grammar, domain, source, gid)
        .unwrap_or_else(|e| panic!("assemble custom fixture {label}: {e}"));
    closure
}

fn run_av_auto_str(tag: &str, files: &[(String, String)]) -> Result<String, String> {
    ace_aac_syntax_conformance::m4_native::run_native(tag, files)
}

fn with_domain_modules(closure: &[(String, String)]) -> Vec<(String, String)> {
    let mut out = closure.to_vec();
    out.push(("digest.at".to_string(), DIGEST_SOURCE.to_string()));
    out.push(("domains.at".to_string(), DOMAINS_AT.to_string()));
    out.push(("domain_rows.at".to_string(), DOMAIN_ROWS_AT.to_string()));
    out
}

fn auto_str_lit(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

// Shared Auto preamble: hosts one or two sources, parses them through the
// generated adapter, appends them to the project arena and calls the real
// role-row consumer. All outputs are newline records; rejected runs carry no
// DECL lines.
fn consumer_driver(src_a: &str, src_b: &str, expected_hash: &str) -> String {
    format!(
        r#"use app.aace_frontend_rt.rt_int_to_str
use app.aace_frontend_rt.rt_str_to_paged_bytes
use app.aace_frontend_rt.paged_to_host_checked
use app.paged.paged_new
use app.paged.paged_len
use app.paged.paged_push
use app.paged.paged_get
use app.semantic_tree.parse_semantic_source
use app.semantic_tree.append_source
use app.semantic_tree.add_module_name
use app.semantic_tree.row_count
use app.semantic_tree.domain_map_hash
use app.semantic_tree.domain_role_count
use app.semantic_tree.domain_role_name
use app.semantic_tree.extract_domain_role_rows
use app.semantic_tree.module_name_at
use app.semantic_tree.source_id
use app.semantic_tree.span_text
use app.domain_rows.domain_rows_from_ast
use app.domain_rows.domain_rows_report
use app.domain_rows.domain_rows_stride

fn host_src(s Str) List<List<int>> {{
    let internal = rt_str_to_paged_bytes(s)
    var host = paged_new()
    let _n = paged_to_host_checked(internal, host)
    return host
}}

fn main() Str {{
    var pg = List<int>.new()
    var firsts = paged_new()
    var nullable = paged_new()
    var project_src = paged_new()
    var project_ast = paged_new()
    var bases = paged_new()
    var roots = paged_new()
    var mods = paged_new()

    var rows0 = paged_new()
    var diag0 = paged_new()
    let host0 = host_src({src_a})
    let rc0 = parse_semantic_source(pg, 0, host0, 0, 0, rows0, diag0, firsts, nullable)
    add_module_name(mods, "m0")
    var ok0 = 1
    if (!append_source(host0, rows0, project_src, project_ast, bases, roots)) {{ ok0 = 0 }}

    var rc1 = 0
    var ok1 = 1
    if ({has_b} == 1) {{
        var rows1 = paged_new()
        var diag1 = paged_new()
        let host1 = host_src({src_b})
        rc1 = parse_semantic_source(pg, 0, host1, 1, 0, rows1, diag1, firsts, nullable)
        add_module_name(mods, "m1")
        if (!append_source(host1, rows1, project_src, project_ast, bases, roots)) {{ ok1 = 0 }}
    }}

    var decls = List<Str>.new()
    var errs = List<Str>.new()
    let dr = domain_rows_from_ast(pg, project_ast, project_src, mods, bases, roots, {expected}, decls, errs)
    var out = "PARSE|rc0=" + rt_int_to_str(rc0) + " rc1=" + rt_int_to_str(rc1) + " ok0=" + rt_int_to_str(ok0) + " ok1=" + rt_int_to_str(ok1) + " rows=" + rt_int_to_str(row_count(project_ast)) + " hash=" + domain_map_hash() + " nroles=" + rt_int_to_str(domain_role_count()) + "\n"
    var edetail = "-"
    if (errs.len() > 1) {{ edetail = errs.get(0) + ":" + errs.get(1) }}
    out = out + "DR|rc=" + rt_int_to_str(dr) + " decls=" + rt_int_to_str(decls.len()) + " errs=" + rt_int_to_str(errs.len()) + " detail=" + edetail + "\n"
    out = out + domain_rows_report(decls)

    var dict = ""
    var di = 0
    for (di < domain_role_count()) {{
        if (di > 0) {{ dict = dict + "," }}
        dict = dict + domain_role_name(di)
        di = di + 1
    }}
    out = out + "DICT|" + dict + "\n"

    var rrows = paged_new()
    let nrr = extract_domain_role_rows(project_ast, rrows)
    out = out + "RROWS|n=" + rt_int_to_str(nrr) + "\n"
    var ri = 0
    var rraw = ""
    for (ri < nrr) {{
        let b = ri * domain_rows_stride()
        rraw = rraw + "R " + rt_int_to_str(paged_get(rrows, b)) + " " + rt_int_to_str(paged_get(rrows, b + 1)) + " " + rt_int_to_str(paged_get(rrows, b + 2)) + " " + rt_int_to_str(paged_get(rrows, b + 3)) + " " + rt_int_to_str(paged_get(rrows, b + 4)) + "\n"
        ri = ri + 1
    }}
    out = out + rraw
    // Projected-buffer slices: the exact bytes of each role row inside the
    // concatenated project source, keyed by module name and project range.
    var ri2 = 0
    var proj = ""
    for (ri2 < nrr) {{
        let b2 = ri2 * domain_rows_stride()
        let row2 = paged_get(rrows, b2)
        let st2 = paged_get(rrows, b2 + 3)
        let en2 = paged_get(rrows, b2 + 4)
        let sid2 = source_id(project_ast, row2)
        proj = proj + "PROJ row=" + rt_int_to_str(row2) + " module=" + module_name_at(mods, sid2) + " project=" + rt_int_to_str(st2) + ".." + rt_int_to_str(en2) + " text=" + span_text(project_src, st2, en2) + "\n"
        ri2 = ri2 + 1
    }}
    out = out + proj
    return out
}}
"#,
        src_a = auto_str_lit(src_a),
        src_b = auto_str_lit(src_b),
        has_b = if src_b.is_empty() { 0 } else { 1 },
        expected = auto_str_lit(expected_hash)
    )
}

fn run_consumer(
    bundle: &[(String, String)],
    src_a: &str,
    src_b: &str,
    expected: &str,
    tag: &str,
) -> String {
    let mut mods = with_domain_modules(bundle);
    mods.push((
        "main.at".to_string(),
        consumer_driver(src_a, src_b, expected),
    ));
    run_av_auto_str(tag, &mods).unwrap_or_else(|e| panic!("{tag}: {e}"))
}

/// Extract the projected-buffer slice text for a role row emitted as
/// `PROJ row=<r> module=<m> project=<a>..<b> text=<slice>` (single-line rows).
fn proj_text<'a>(out: &'a str, row: u32) -> &'a str {
    let prefix = format!("PROJ row={row} ");
    for line in out.lines() {
        if let Some(rest) = line.strip_prefix(&prefix) {
            if let Some((_, text)) = rest.split_once(" text=") {
                return text;
            }
        }
    }
    ""
}

fn section<'a>(out: &'a str, start: &str, end: &str) -> &'a str {
    let Some((_, tail)) = out.split_once(start) else {
        return "";
    };
    match tail.split_once(end) {
        Some((head, _)) => head,
        None => tail,
    }
}

// ---------------------------------------------------------------------------
// V-01: Config three-dep document
// ---------------------------------------------------------------------------

const CONFIG_THREE_DEP: &str = "name: \"fixture-deps\"\ndep bps {\n    path: \"../../packages/blueprints\"\n}\ndep \"stylekit\" {\n    path: \"../stylekit\"\n}\ndep(\"kernel\") {\n    port: \"msvc/x64\"\n}\n";

#[test]
fn v01_config_three_dep_role_rows_and_projection() {
    let bundle = fixture_profile_files("config-document").expect("locked config-document bundle");
    let (_, closure) = assemble_profile_files("config-document", &bundle).expect("assemble");
    let out = run_consumer(
        &closure,
        CONFIG_THREE_DEP,
        "",
        "a9e57b94e18b54b84b1860c06aaf8f683465d4883050efe04e6ccb4ea9d7c3f9",
        "1429-v01-config",
    );
    println!("{out}");
    assert!(
        out.contains("PARSE|rc0=86 rc1=0 ok0=1 ok1=1 rows=86 "),
        "{out}"
    );
    assert!(out.contains("DR|rc=0 decls=15 errs=0 "), "{out}");
    // Exact 5-column rows: document item + three dep nodes + four pairs
    // (top-level name pair and three nested pairs) = 8 rows.
    let rrows = out.split("RROWS|").nth(1).unwrap_or("");
    for expected in [
        "R 3 2097245 0 0 152\n",
        "R 5 2097228 6 0 20\n",
        "R 16 2097232 4 21 70\n",
        "R 25 2097228 6 35 68\n",
        "R 37 2097232 4 71 113\n",
        "R 46 2097228 6 92 111\n",
        "R 58 2097232 4 114 152\n",
        "R 75 2097228 6 134 150\n",
    ] {
        assert!(
            rrows.contains(expected),
            "missing role row {expected:?}:\n{out}"
        );
    }
    // Projected declarations carry domain names and roles.
    let decls = section(&out, "DR|", "DICT|");
    assert_eq!(decls.matches("DECL role=cfg-node ").count(), 3, "{out}");
    assert_eq!(decls.matches("DECL role=cfg-pair ").count(), 4, "{out}");
    assert_eq!(decls.matches("DECL role=").count(), 8, "{out}");
    assert_eq!(decls.matches("DECL role=cfg-document ").count(), 1, "{out}");
    assert!(
        out.contains("CFG-NODE row=16 name=dep id_kind=ident id=bps id_span=25..28"),
        "{out}"
    );
    assert!(
        out.contains("CFG-NODE row=37 name=dep id_kind=str-lit id=\"stylekit\" id_span=75..85"),
        "{out}"
    );
    assert!(
        out.contains("CFG-NODE row=58 name=dep id_kind=args id=\"kernel\" id_span=118..126"),
        "{out}"
    );
    assert!(
        out.contains("CFG-PAIR row=5 key=name value=\"fixture-deps\" value_kind=cfg-pair-value"),
        "{out}"
    );
    assert!(out.contains("CFG-PAIR row=25 key=path value=\"../../packages/blueprints\" value_kind=cfg-pair-value"), "{out}");
    assert!(
        out.contains("CFG-PAIR row=46 key=path value=\"../stylekit\" value_kind=cfg-pair-value"),
        "{out}"
    );
    assert!(
        out.contains("CFG-PAIR row=75 key=port value=\"msvc/x64\" value_kind=cfg-pair-value"),
        "{out}"
    );
    // Original file positions are preserved (module m0, file offsets).
    assert!(
        out.contains(
            "role=cfg-node kind=cfg-node row=16 module=m0 file=21..70 project=21..70 line=2 "
        ),
        "{out}"
    );
    assert!(
        out.contains(
            "role=cfg-pair kind=cfg-pair row=75 module=m0 file=134..150 project=134..150 line=9 "
        ),
        "{out}"
    );
    assert!(out.contains("DICT|cfg-document,cfg-for,cfg-if,cfg-json-document,cfg-node,cfg-object-block,cfg-pair,cfg-value-node,cfg-var"), "{out}");
}

// ---------------------------------------------------------------------------
// V-01: AGE/UI component declarations (multi-line msg variants, payloads,
// model field, handler params) and no pseudo-roles for ordinary code
// ---------------------------------------------------------------------------

const UI_COUNTER_SRC: &str = "fn helper(x int) int {\n    return x + 1\n}\nnode Counter {\n    msg Msg {\n        Add(int)\n        Sub(int)\n        Reset\n    }\n    on {\n        .Add(delta) -> {\n            .count += delta\n        }\n        .Sub(step) -> {\n            .count -= step\n        }\n    }\n    model {\n        count int = 0\n    }\n    view {\n        text \"c\" {}\n    }\n}\n";

#[test]
fn v01_ui_component_multiline_msg_role_rows_and_projection() {
    let closure = custom_bundle("ui-component");
    let out = run_consumer(
        &closure,
        UI_COUNTER_SRC,
        "",
        UI_COMPONENT_DOMAIN,
        "1429-v01-ui",
    );
    println!("{out}");
    assert!(
        out.contains("DR|rc=0 "),
        "consumer rejected valid UI component:\n{out}"
    );
    let decls = section(&out, "DR|", "DICT|");
    // Every role-mapped row projects: node, head/body/members, msg,
    // variants (all three newline-separated), payload, on, handlers,
    // params, model, field, view, view-item, text.
    for role in [
        "age-node",
        "age-node-head",
        "age-node-body",
        "age-node-member",
        "age-msg",
        "age-msg-variant",
        "age-payload",
        "age-on",
        "age-handler",
        "age-param",
        "age-model",
        "age-field",
        "age-view",
        "age-view-item",
        "age-text",
    ] {
        assert!(
            decls.contains(&format!("DECL role={role} ")),
            "missing projected role {role}:\n{out}"
        );
    }
    // All three newline-separated msg variants are read (zero dropped).
    assert_eq!(decls.matches("COMPONENT-VARIANT ").count(), 3, "{out}");
    assert!(decls.contains("COMPONENT-VARIANT row=44 name=Add"), "{out}");
    assert!(decls.contains("COMPONENT-VARIANT row=52 name=Sub"), "{out}");
    assert!(
        decls.contains("COMPONENT-VARIANT row=60 name=Reset"),
        "{out}"
    );
    // Payload slots belong to their variants.
    assert!(
        decls.contains("COMPONENT-PAYLOAD row=48 variant=Add type=int"),
        "{out}"
    );
    assert!(
        decls.contains("COMPONENT-PAYLOAD row=56 variant=Sub type=int"),
        "{out}"
    );
    // Message + variant counts: one named msg block, three variants.
    assert_eq!(decls.matches("COMPONENT-MSG ").count(), 1, "{out}");
    assert!(decls.contains("COMPONENT-MSG row=39 name=Msg"), "{out}");
    // Model field and handler parameter declarations read back.
    assert!(
        decls.contains("COMPONENT-FIELD row=118 name=count ty=int init=0"),
        "{out}"
    );
    assert!(
        decls.contains("COMPONENT-HANDLER row=67 msg=Add params=delta anns=-"),
        "{out}"
    );
    assert!(
        decls.contains("COMPONENT-HANDLER row=90 msg=Sub params=step anns=-"),
        "{out}"
    );
    assert!(
        decls.contains("COMPONENT-NODE row=32 name=Counter"),
        "{out}"
    );
    // Ordinary function nodes never receive a pseudo role.
    assert!(
        !decls.contains("kind=fn-item"),
        "ordinary fn-item must not be classified:\n{out}"
    );
    assert!(
        !decls.contains("role=ident"),
        "ordinary identifiers must not be classified:\n{out}"
    );
}

// ---------------------------------------------------------------------------
// V-02: same-source A -> B -> A legal mapping switch
// ---------------------------------------------------------------------------

#[test]
fn v02_config_mapping_a_assigns_designated_role_and_leaves_others() {
    let closure_a = custom_bundle("conf-a");
    // Mapping A maps cfg-pair -> cfg-entry; cfg-node and cfg-document
    // keep their roles. Ordinary expression nodes stay unclassified.
    let out_a = run_consumer(
        &closure_a,
        CONFIG_THREE_DEP,
        "",
        CONF_A_DOMAIN,
        "1429-v02-cfg-a",
    );
    let decls_a = section(&out_a, "DR|", "DICT|");
    assert!(out_a.contains("DR|rc=0 "), "{out_a}");
    assert!(decls_a.contains("role=cfg-entry kind=cfg-pair"), "{out_a}");
    assert!(!decls_a.contains("role=cfg-setting"), "{out_a}");
    assert!(decls_a.contains("role=cfg-node kind=cfg-node"), "{out_a}");
    assert!(
        decls_a.contains("role=cfg-document kind=cfg-document-item"),
        "{out_a}"
    );
    assert!(!decls_a.contains("kind=fn-item"), "{out_a}");
    // Only the 8 mapped rows are classified (4 pairs, 3 nodes, 1 doc item).
    let raw = out_a.split("RROWS|").nth(1).unwrap_or("");
    let rows: Vec<&str> = raw.lines().filter(|l| l.starts_with("R ")).collect();
    assert_eq!(rows.len(), 8, "{out_a}");
    // Projected-buffer round trip on the top-level pair.
    assert_eq!(proj_text(&out_a, 5), "name: \"fixture-deps\"", "{out_a}");
}

#[test]
fn v02_config_mapping_b_assigns_designated_role_and_leaves_others() {
    let closure_b = custom_bundle("conf-b");
    // Mapping B maps the same rule `cfg-pair` -> `cfg-setting`; everything
    // else stays identical, so B differs from A only on the designated rows.
    let out_b = run_consumer(
        &closure_b,
        CONFIG_THREE_DEP,
        "",
        CONF_B_DOMAIN,
        "1429-v02-cfg-b",
    );
    let decls_b = section(&out_b, "DR|", "DICT|");
    assert!(out_b.contains("DR|rc=0 "), "{out_b}");
    assert!(
        decls_b.contains("role=cfg-setting kind=cfg-pair"),
        "{out_b}"
    );
    assert!(!decls_b.contains("role=cfg-entry"), "{out_b}");
    assert!(decls_b.contains("role=cfg-node kind=cfg-node"), "{out_b}");
    assert!(
        decls_b.contains("role=cfg-document kind=cfg-document-item"),
        "{out_b}"
    );
    let raw = out_b.split("RROWS|").nth(1).unwrap_or("");
    let rows: Vec<&str> = raw.lines().filter(|l| l.starts_with("R ")).collect();
    assert_eq!(rows.len(), 8, "{out_b}");
}

#[test]
fn v02_config_mapping_toggle_back_restores_a() {
    let closure_a = custom_bundle("conf-a");
    let out_a = run_consumer(
        &closure_a,
        CONFIG_THREE_DEP,
        "",
        CONF_A_DOMAIN,
        "1429-v02-cfg-a",
    );
    let out_a_back = run_consumer(
        &closure_a,
        CONFIG_THREE_DEP,
        "",
        CONF_A_DOMAIN,
        "1429-v02-cfg-a2",
    );
    assert_eq!(
        out_a, out_a_back,
        "A replayed must reproduce identical output"
    );
    assert!(out_a.contains("DR|rc=0 "), "{out_a}");
}

#[test]
fn v02_prefixless_custom_ui_mapping_a_vs_b() {
    let closure_a = custom_bundle("cus-a");
    let closure_b = custom_bundle("cus-b");
    let src = "box Card {}\nlbl Panel {}\nfn keep {}\n";
    let out_a = run_consumer(&closure_a, src, "", CUS_A_DOMAIN, "1429-v02-cus-a");
    let out_b = run_consumer(&closure_b, src, "", CUS_B_DOMAIN, "1429-v02-cus-b");
    let decls_a = section(&out_a, "DR|", "DICT|");
    let decls_b = section(&out_b, "DR|", "DICT|");
    assert_ne!(
        decls_a, decls_b,
        "prefixless widget_box role must change under B"
    );
    assert!(decls_a.contains("role=ui-panel kind=ui-box"), "{out_a}");
    assert!(decls_a.contains("role=panel-v1 kind=widget_box"), "{out_a}");
    assert!(decls_b.contains("role=panel-v2 kind=widget_box"), "{out_b}");
    assert!(
        decls_b.contains("role=ui-panel kind=ui-box"),
        "unchanged ui-box role must stay:\n{out_b}"
    );
    assert!(!decls_b.contains("role=panel-v1"), "{out_b}");
    // Ordinary fn-item never becomes a role row; no prefix guessing.
    assert!(!decls_a.contains("fn-item"), "{out_a}");
    assert!(!decls_a.contains("role=panel-v2"), "{out_a}");
}

#[test]
fn v02_prefixless_custom_ui_toggle_back_and_second_module() {
    let closure_a = custom_bundle("cus-a");
    let src = "box Card {}\nlbl Panel {}\nfn keep {}\n";
    let out_a = run_consumer(&closure_a, src, "", CUS_A_DOMAIN, "1429-v02-cus-a");
    let out_a_back = run_consumer(&closure_a, src, "", CUS_A_DOMAIN, "1429-v02-cus-a2");
    assert_eq!(
        out_a, out_a_back,
        "A replayed must reproduce identical output"
    );
    // Second module: same generation, second source placed after module 0,
    // using the SAME node names and roles in both modules (no cross-module
    // name/role collision). Project positions shift while file-relative
    // positions and the projected-buffer slices keep the original bytes.
    let m0 = "box Card {}\nlbl Panel {}\n";
    let m1 = "box Card {}\nlbl Panel {}\n";
    let out2 = run_consumer(&closure_a, m0, m1, CUS_A_DOMAIN, "1429-v02-second-mod");
    assert!(
        out2.contains("PARSE|rc0=13 rc1=13 ok0=1 ok1=1 rows=26 "),
        "{out2}"
    );
    let decls2 = section(&out2, "DR|", "DICT|");
    assert!(
        decls2.contains("role=ui-panel kind=ui-box row=2 module=m0 file=0..11 project=0..11 "),
        "{out2}"
    );
    assert!(
        decls2.contains("role=ui-panel kind=ui-box row=15 module=m1 file=0..11 project=25..36 "),
        "{out2}"
    );
    assert!(
        decls2
            .contains("role=panel-v1 kind=widget_box row=8 module=m0 file=12..24 project=12..24 "),
        "{out2}"
    );
    assert!(
        decls2
            .contains("role=panel-v1 kind=widget_box row=21 module=m1 file=12..24 project=37..49 "),
        "{out2}"
    );
    // Same names/roles in both modules must not bleed across modules:
    // exactly two nodes and two panels, each with its own module + position.
    assert_eq!(
        decls2.matches("role=ui-panel kind=ui-box ").count(),
        2,
        "{out2}"
    );
    assert_eq!(
        decls2.matches("role=panel-v1 kind=widget_box ").count(),
        2,
        "{out2}"
    );
    // True projected-buffer round-trip: slice the concatenated project
    // source at each role row's project range and compare to the original.
    assert_eq!(proj_text(&out2, 2), "box Card {}", "{out2}");
    assert_eq!(proj_text(&out2, 15), "box Card {}", "{out2}");
    assert_eq!(proj_text(&out2, 8), "lbl Panel {}", "{out2}");
    assert_eq!(proj_text(&out2, 21), "lbl Panel {}", "{out2}");
    assert_eq!(
        proj_text(&out2, 15),
        &m1[0..11],
        "module 1 first node slice"
    );
    assert_eq!(proj_text(&out2, 21), &m1[12..24], "module 1 panel slice");
    assert_eq!(m0, m1);
}

#[test]
fn v02_incomplete_byte_bases_refused_before_consumption() {
    let closure_a = custom_bundle("cus-a");
    let mut mods = with_domain_modules(&closure_a);
    mods.push((
        "main.at".to_string(),
        r#"use app.aace_frontend_rt.rt_str_to_paged_bytes
use app.aace_frontend_rt.paged_to_host_checked
use app.paged.paged_new
use app.paged.paged_push
use app.semantic_tree.parse_semantic_source
use app.semantic_tree.append_source
use app.semantic_tree.add_module_name
use app.semantic_tree.domain_map_hash
use app.domain_rows.domain_rows_from_ast
use std.conv.from_int
fn main() Str {
var pg = List<int>.new()
var firsts = paged_new()
var nullable = paged_new()
var host = paged_new()
let _n = paged_to_host_checked(rt_str_to_paged_bytes("box Card {}
"), host)
var rows = paged_new()
var diag = paged_new()
let rc = parse_semantic_source(pg, 0, host, 0, 0, rows, diag, firsts, nullable)
var src = paged_new(); var ast = paged_new(); var bases = paged_new(); var roots = paged_new(); var mods = paged_new()
add_module_name(mods, "m0")
let ok = append_source(host, rows, src, ast, bases, roots)
var bad_bases = paged_new(); paged_push(bad_bases, 0); paged_push(bad_bases, 1)
var decls = List<Str>.new(); var errs = List<Str>.new()
let dr = domain_rows_from_ast(pg, ast, src, mods, bad_bases, roots, domain_map_hash(), decls, errs)
return "rc=" + from_int(rc) + " dr=" + from_int(dr) + " decls=" + from_int(decls.len()) + " err=" + errs.get(0)
}
"#.to_string(),
    ));
    let bad = run_av_auto_str("1429-v02-bad-config", &mods).expect("bad config run");
    assert!(
        bad.contains("dr=-6 decls=0 err=domain.rows.source"),
        "{bad}"
    );
}

// ---------------------------------------------------------------------------
// V-03: mutated rows, wrong generation, missing/duplicate rows rejected
// before consumption with zero partial declarations
// ---------------------------------------------------------------------------

fn mutation_driver(src: &str, expected_hash: &str, stage: i32) -> String {
    format!(
        r#"use app.aace_frontend_rt.rt_int_to_str
use app.aace_frontend_rt.rt_str_to_paged_bytes
use app.aace_frontend_rt.paged_to_host_checked
use app.paged.paged_new
use app.paged.paged_len
use app.paged.paged_push
use app.paged.paged_get
use app.paged.paged_set
use app.semantic_tree.parse_semantic_source
use app.semantic_tree.append_source
use app.semantic_tree.add_module_name
use app.semantic_tree.extract_domain_role_rows
use app.domain_rows.domain_rows_project
use app.domain_rows.domain_rows_validate

fn host_src(s Str) List<List<int>> {{
    let internal = rt_str_to_paged_bytes(s)
    var host = paged_new()
    let _n = paged_to_host_checked(internal, host)
    return host
}}

fn b2i(b bool) int {{
    if (b) {{ return 1 }}
    return 0
}}

fn main() Str {{
    var pg = List<int>.new()
    var firsts = paged_new()
    var nullable = paged_new()
    var src = paged_new()
    var ast = paged_new()
    var bases = paged_new()
    var roots = paged_new()
    var mods = paged_new()
    let host = host_src({src})
    var rows = paged_new()
    var diag = paged_new()
    let rc = parse_semantic_source(pg, 0, host, 0, 0, rows, diag, firsts, nullable)
    add_module_name(mods, "m0")
    let ok = append_source(host, rows, src, ast, bases, roots)
    var rrows = paged_new()
    let nr = extract_domain_role_rows(ast, rrows)
    var out = "BASE|rc=" + rt_int_to_str(rc) + " n=" + rt_int_to_str(nr) + "\n"
    var decls = List<Str>.new()
    var errs = List<Str>.new()
    let v0 = domain_rows_project(pg, ast, src, rrows, mods, bases, roots, {expected}, decls, errs)
    out = out + "ORIG|v=" + rt_int_to_str(v0) + " decls=" + rt_int_to_str(decls.len()) + " errs=" + rt_int_to_str(errs.len()) + "\n"
    // Public validation-only entry: accepts the valid rows and rejects the
    // same mutated rows the projection path rejects (no declarations here).
    var verrs = List<Str>.new()
    let vv = domain_rows_validate(pg, ast, src, rrows, mods, bases, roots, {expected}, verrs)
    out = out + "VALIDATE|v=" + rt_int_to_str(vv) + " errs=" + rt_int_to_str(verrs.len()) + "\n"

    if ({gate} == 0) {{ return out }}
    // M1: change the row index of the first role row.
    var m1 = paged_new()
    var i = 0
    for (i < paged_len(rrows)) {{ paged_push(m1, paged_get(rrows, i)); i = i + 1 }}
    paged_set(m1, 0, paged_get(rrows, 0) + 1)
    var d1 = List<Str>.new(); var e1 = List<Str>.new()
    let v1 = domain_rows_project(pg, ast, src, m1, mods, bases, roots, {expected}, d1, e1)
    out = out + "M1|v=" + rt_int_to_str(v1) + " decls=" + rt_int_to_str(d1.len()) + " err=" + e1.get(0) + " changed=" + rt_int_to_str(b2i(paged_get(m1, 0) != paged_get(rrows, 0))) + "\n"
    var ve1 = List<Str>.new()
    let vm1 = domain_rows_validate(pg, ast, src, m1, mods, bases, roots, {expected}, ve1)
    out = out + "M1V|v=" + rt_int_to_str(vm1) + " err=" + ve1.get(0) + "\n"
    if ({gate} == 1) {{ return out }}

    // M2: change the role id of the first role row.
    var m2 = paged_new()
    i = 0
    for (i < paged_len(rrows)) {{ paged_push(m2, paged_get(rrows, i)); i = i + 1 }}
    paged_set(m2, 2, paged_get(rrows, 2) + 1)
    var d2 = List<Str>.new(); var e2 = List<Str>.new()
    let v2 = domain_rows_project(pg, ast, src, m2, mods, bases, roots, {expected}, d2, e2)
    out = out + "M2|v=" + rt_int_to_str(v2) + " decls=" + rt_int_to_str(d2.len()) + " err=" + e2.get(0) + " changed=" + rt_int_to_str(b2i(paged_get(m2, 2) != paged_get(rrows, 2))) + "\n"
    if ({gate} == 2) {{ return out }}

    // M3: change the start byte of the first role row.
    var m3 = paged_new()
    i = 0
    for (i < paged_len(rrows)) {{ paged_push(m3, paged_get(rrows, i)); i = i + 1 }}
    paged_set(m3, 3, paged_get(rrows, 3) + 1)
    var d3 = List<Str>.new(); var e3 = List<Str>.new()
    let v3 = domain_rows_project(pg, ast, src, m3, mods, bases, roots, {expected}, d3, e3)
    out = out + "M3|v=" + rt_int_to_str(v3) + " decls=" + rt_int_to_str(d3.len()) + " err=" + e3.get(0) + " changed=" + rt_int_to_str(b2i(paged_get(m3, 3) != paged_get(rrows, 3))) + "\n"
    if ({gate} == 3) {{ return out }}

    // M4: append a duplicate of the first role row.
    var m4 = paged_new()
    i = 0
    for (i < paged_len(rrows)) {{ paged_push(m4, paged_get(rrows, i)); i = i + 1 }}
    paged_push(m4, paged_get(rrows, 0))
    paged_push(m4, paged_get(rrows, 1))
    paged_push(m4, paged_get(rrows, 2))
    paged_push(m4, paged_get(rrows, 3))
    paged_push(m4, paged_get(rrows, 4))
    var d4 = List<Str>.new(); var e4 = List<Str>.new()
    let v4 = domain_rows_project(pg, ast, src, m4, mods, bases, roots, {expected}, d4, e4)
    out = out + "M4|v=" + rt_int_to_str(v4) + " decls=" + rt_int_to_str(d4.len()) + " err=" + e4.get(0) + " changed=" + rt_int_to_str(b2i(paged_len(m4) != paged_len(rrows))) + "\n"
    if ({gate} == 4) {{ return out }}

    // M5: delete a required role row (drop one five-column pair).
    var m5 = paged_new()
    var cut = 5
    i = 0
    for (i < paged_len(rrows)) {{
        if (i < cut || i >= cut + 5) {{ paged_push(m5, paged_get(rrows, i)) }}
        i = i + 1
    }}
    var d5 = List<Str>.new(); var e5 = List<Str>.new()
    let v5 = domain_rows_project(pg, ast, src, m5, mods, bases, roots, {expected}, d5, e5)
    out = out + "M5|v=" + rt_int_to_str(v5) + " decls=" + rt_int_to_str(d5.len()) + " err=" + e5.get(0) + " changed=" + rt_int_to_str(b2i(paged_len(m5) != paged_len(rrows))) + "\n"
    if ({gate} == 5) {{ return out }}

    // M6: wrong generation digest (same-shape previous generation).
    var d6 = List<Str>.new(); var e6 = List<Str>.new()
    let v6 = domain_rows_project(pg, ast, src, rrows, mods, bases, roots, "0000000000000000000000000000000000000000000000000000000000000000", d6, e6)
    out = out + "M6|v=" + rt_int_to_str(v6) + " decls=" + rt_int_to_str(d6.len()) + " err=" + e6.get(0) + "\n"
    if ({gate} == 6) {{ return out }}

    // M7: bad five-column alignment (truncate one trailing element).
    var m7 = paged_new()
    i = 0
    for (i < paged_len(rrows) - 1) {{ paged_push(m7, paged_get(rrows, i)); i = i + 1 }}
    var d7 = List<Str>.new(); var e7 = List<Str>.new()
    let v7 = domain_rows_project(pg, ast, src, m7, mods, bases, roots, {expected}, d7, e7)
    out = out + "M7|v=" + rt_int_to_str(v7) + " decls=" + rt_int_to_str(d7.len()) + " err=" + e7.get(0) + " changed=" + rt_int_to_str(b2i(paged_len(m7) != paged_len(rrows))) + "\n"
    if ({gate} == 7) {{ return out }}

    // M8: replay the original valid input after all mutations.
    var d8 = List<Str>.new(); var e8 = List<Str>.new()
    let v8 = domain_rows_project(pg, ast, src, rrows, mods, bases, roots, {expected}, d8, e8)
    out = out + "REPLAY|v=" + rt_int_to_str(v8) + " decls=" + rt_int_to_str(d8.len()) + " same=" + rt_int_to_str(b2i(d8.len() == decls.len())) + "\n"
    return out
}}
"#,
        src = auto_str_lit(src),
        expected = auto_str_lit(expected_hash),
        gate = stage
    )
}

#[test]
fn v03a_mutated_row_role_and_range_rejected() {
    let closure = custom_bundle("cus-a");
    let mut mods = with_domain_modules(&closure);
    mods.push((
        "main.at".to_string(),
        mutation_driver("box Card {}\nlbl Panel {}\n", CUS_A_DOMAIN, 3),
    ));
    let out = run_av_auto_str("1429-v03a-mutate", &mods).expect("mutation driver");
    println!("{out}");
    assert!(out.contains("BASE|rc=13 n=2"), "viable base parse:\n{out}");
    assert!(out.contains("ORIG|v=0 "), "{out}");
    assert!(out.contains("VALIDATE|v=0 errs=0\n"), "{out}");
    assert!(
        out.contains("M1|v=-3 decls=0 err=domain.rows.kind changed=1"),
        "{out}"
    );
    assert!(out.contains("M1V|v=-3 err=domain.rows.kind"), "{out}");
    assert!(
        out.contains("M2|v=-4 decls=0 err=domain.rows.role changed=1"),
        "{out}"
    );
    assert!(
        out.contains("M3|v=-5 decls=0 err=domain.rows.range changed=1"),
        "{out}"
    );
}

#[test]
fn v03b_duplicate_missing_and_wrong_generation_rejected() {
    let closure = custom_bundle("cus-a");
    let mut mods = with_domain_modules(&closure);
    mods.push((
        "main.at".to_string(),
        mutation_driver("box Card {}\nlbl Panel {}\n", CUS_A_DOMAIN, 6),
    ));
    let out = run_av_auto_str("1429-v03b-mutate", &mods).expect("mutation driver");
    println!("{out}");
    assert!(
        out.contains("M4|v=-8 decls=0 err=domain.rows.duplicate changed=1"),
        "{out}"
    );
    assert!(
        out.contains("M5|v=-9 decls=0 err=domain.rows.missing changed=1"),
        "{out}"
    );
    assert!(
        out.contains("M6|v=-7 decls=0 err=domain.rows.generation"),
        "{out}"
    );
}

#[test]
fn v03c_bad_alignment_rejected_and_valid_input_replays() {
    let closure = custom_bundle("cus-a");
    let mut mods = with_domain_modules(&closure);
    mods.push((
        "main.at".to_string(),
        mutation_driver("box Card {}\nlbl Panel {}\n", CUS_A_DOMAIN, 8),
    ));
    let out = run_av_auto_str("1429-v03c-mutate", &mods).expect("mutation driver");
    println!("{out}");
    assert!(
        out.contains("M7|v=-1 decls=0 err=domain.rows.layout changed=1"),
        "{out}"
    );
    assert!(
        out.contains("REPLAY|v=0 "),
        "original valid input must replay:\n{out}"
    );
    assert!(out.contains("same=1"), "{out}");
}

// ---------------------------------------------------------------------------
// V-02: `--dialect` generated bundle (mini-age dialect-schema/2) consumes
// real node/model/field/on/view role rows through the same consumer
// ---------------------------------------------------------------------------

#[test]
fn v02_dialect_generated_bundle_consumes_real_role_rows() {
    let closure = custom_bundle("mini-age");
    let src = "node Counter {\n    model {\n        count: int = 10;\n    }\n    on inc(delta: int) -> int {\n        count = count + delta;\n        return count;\n    }\n    view total = count * 2;\n}\n";
    let out = run_consumer(&closure, src, "", MINI_AGE_DOMAIN, "1429-v02-dialect");
    println!("{out}");
    assert!(
        out.contains("DR|rc=0 "),
        "dialect bundle consumer rejected valid source:\n{out}"
    );
    assert!(out.contains("DICT|field,model,node,on,view\n"), "{out}");
    let decls = section(&out, "DR|", "DICT|");
    assert!(decls.contains("DECL role=node kind=node-decl "), "{out}");
    assert!(decls.contains("DECL role=model kind=model-block "), "{out}");
    assert!(decls.contains("DECL role=field kind=model-field "), "{out}");
    assert!(decls.contains("DECL role=on kind=handler-decl "), "{out}");
    assert!(decls.contains("DECL role=view kind=view-decl "), "{out}");
    // Names read back through the role side table.
    assert!(decls.contains("ROLE-NAME role=node row="), "{out}");
    // Ordinary function nodes never receive a dialect role.
    assert!(
        !decls.contains("kind=fn-decl"),
        "ordinary fn-decl must not be classified:\n{out}"
    );
    // Ordinary role rows are still produced for real dialect rows.
    let rrows = out.split("RROWS|").nth(1).unwrap_or("");
    assert!(rrows.contains("R "), "{out}");
}

/// PLAN-1432: the Config family's real entry for the consumer replay sheet.
/// Runs the frozen independent sample `label` (`conf-a` / `conf-b`) through
/// the same generated-frontend consumer as the mapping tests and returns
/// the whole consumer output together with the projected text of the
/// top-level `cfg-pair` (the structure read-back).
pub(crate) fn config_readback(label: &str) -> (String, String) {
    let (bundle, domain) = match label {
        "conf-a" => (custom_bundle("conf-a"), CONF_A_DOMAIN),
        "conf-b" => (custom_bundle("conf-b"), CONF_B_DOMAIN),
        other => panic!("unknown Config sample {other}"),
    };
    let out = run_consumer(
        &bundle,
        CONFIG_THREE_DEP,
        "",
        domain,
        &format!("1432-cfg-{label}"),
    );
    let projected = proj_text(&out, 5).to_string();
    (out, projected)
}

// ---------------------------------------------------------------------------
// PLAN-1457: the custom role reads its identity through the same standalone
// unit. The identity bytes are pinned to the pre-split rendering; a reader
// that imports only `app.profile_identity` reads it on the AV.
// ---------------------------------------------------------------------------

#[test]
fn plan1457_c01_custom_identity_bytes_are_pinned_to_the_pre_split_rendering() {
    // SHA-256 of `profile_identity.at` as rendered by the assembler (updated for
    // PLAN-1508 `AUTO_PARSER_COMMIT = 58dfaa8437e86ce0dab69cc2ab81883684975d03`
    // and AGE setup/trailing-comma grammar sync `1075b9291e`/`3f06ce1e1e`
    // `GRAMMAR_SOURCE_SHA256 = e9b142d0f4cd9ad55e511b8a08ec8f8882843a96ca6e4160fb10ef8547eb5dc3`).
    let pinned: [(&str, &str); 6] = [
        (
            "conf-a",
            "82185a677c6f43c050f84a822fe086247e70b4c1a13a22d58e8f2783b1907e01",
        ),
        (
            "conf-b",
            "f664795fefae7b89598c76a8991d5ddbf67d3cef67dcb5111b42a91ee0582c98",
        ),
        (
            "cus-a",
            "6e39f684c8da793b6f3f43d1216576df9e2fb2b81ad27a830f3325a64fa5a47b",
        ),
        (
            "cus-b",
            "6b716e809e5efd739504479c79578f1e7a5c5a4b93bce57bec471f90bcc307b2",
        ),
        (
            "ui-component",
            "ebf88d3252c76c2fe5af16fe57a670768a9ad2bcca75d3461849d6bbc6e7014e",
        ),
        (
            "mini-age",
            "84f7046b571e3d86eef21acabb7457c25f16ab2768ac349355d8fb559a1d7d93",
        ),
    ];
    for (label, expected) in pinned {
        let closure = custom_bundle(label);
        let identity = closure
            .iter()
            .find(|(name, _)| name == "profile_identity.at")
            .map(|(_, src)| src.clone())
            .unwrap_or_else(|| panic!("{label}: no identity module"));
        let got = ace_core::runtime_contract::sha256_hex(identity.as_bytes());
        assert_eq!(
            got, expected,
            "{label}: custom identity drifted from the pinned rendering"
        );
        assert!(identity
            .starts_with("// PLAN-1429 custom generated bundle identity (stamped by assembly).\n"));
        assert!(
            !identity.contains("n_rules"),
            "{label}: custom shape has no counts"
        );
    }
}

#[test]
fn plan1457_c02_custom_reader_reads_the_custom_identity_on_av() {
    use ace_aac_syntax_conformance::m4_profiles::{
        custom_identity_source, validate_custom_bundle, AUTO_PARSER_COMMIT, CODEC_VERSION,
        CONTRACT_VERSION, GRAMMAR_SOURCE_SHA256, HOST_PAGE_ELEMS, INTERNAL_PAGE_ELEMS,
        MAX_SOURCE_BYTES,
    };
    // (label, grammar name, grammar id, domain digest, source hash)
    let cases: [(&str, &str, &str, &str, &str); 2] = [
        (
            "cus-a",
            "custom-ui",
            CUS_A_GRAMMAR_ID,
            CUS_A_DOMAIN,
            CUS_A_SOURCE,
        ),
        (
            "conf-a",
            CONF_A_GRAMMAR,
            CONF_A_GRAMMAR_ID,
            CONF_A_DOMAIN,
            CONF_A_SOURCE,
        ),
    ];
    for (label, grammar, gid, domain, source) in cases {
        let files = read_bundle(label);
        let lock: &[(&str, usize, &str)] = match label {
            "cus-a" => CUS_A_LOCK,
            _ => CONF_A_LOCK,
        };
        let bundle = validate_custom_bundle(label, &files, lock, grammar, domain, source, gid)
            .unwrap_or_else(|e| panic!("{label}: {e}"));
        let identity = custom_identity_source(&bundle);
        let lit = |s: &str| format!("{s:?}");
        let mut expected: Vec<(&'static str, String)> = vec![
            ("config_name", lit(label)),
            ("profile_name", lit(label)),
            ("generator_commit", lit(AUTO_PARSER_COMMIT)),
            ("generator_banner", lit(&bundle.generator)),
            ("grammar_source_sha256", lit(GRAMMAR_SOURCE_SHA256)),
            ("grammar_name", lit(grammar)),
            ("grammar_id", lit(gid)),
            ("source_hash", lit(source)),
            ("domain_map_hash", lit(domain)),
            ("modules_digest", lit(&bundle.modules_digest)),
            ("module_count", "5".to_string()),
            ("contract_version", CONTRACT_VERSION.to_string()),
            ("codec_version", CODEC_VERSION.to_string()),
            ("internal_page_elems", INTERNAL_PAGE_ELEMS.to_string()),
            ("host_page_elems", HOST_PAGE_ELEMS.to_string()),
            ("max_source_bytes", MAX_SOURCE_BYTES.to_string()),
        ];
        // overlay_list is read but compared against the banner list
        let overlays = bundle.overlays.join(",");
        expected.push(("overlay_list", lit(&overlays)));
        expected.sort_by(|a, b| a.0.cmp(b.0));
        let reader = super::generated_profiles::plan1457_identity_reader(&expected);
        let mods = vec![
            ("profile_identity.at".to_string(), identity),
            ("main.at".to_string(), reader),
        ];
        let out = run_av_auto_str(&format!("1457-custom-reader-{label}"), &mods)
            .unwrap_or_else(|e| panic!("{label}: {e}"));
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines.len(), 17, "{label}: {out}");
        assert!(
            lines.iter().all(|line| line.starts_with("OK ")),
            "{label}: {out}"
        );
    }
}
