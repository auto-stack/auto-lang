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

use std::collections::BTreeMap;

use ace_aac_syntax_conformance::m4_profiles::{
    assemble_custom_bundle, assemble_profile_files, fixture_profile_files,
};
use ace_aac_syntax_conformance::{BUDGET, DIGEST_SOURCE};
use ace_av_core::contract::{ExecOutcome, Value};
use ace_av_core::ExecLimits;
use ace_core::source::adapter::RUNTIME_TEXT_CAPABILITY;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};

const DOMAINS_AT: &str = include_str!("../../../../aac/semantics/domains/domains.at");
const DOMAIN_ROWS_AT: &str = include_str!("../../../../aac/semantics/domains/domain_rows.at");

// PLAN-1429 independently generated custom bundles (auto-parser@2f7175c).
// Locked `(name, bytes, sha256)` rows; see the plan §9 for the generator
// commands (Config `--domain-map`, UI `--domain-map` and `--dialect`).
const CONF_A_LOCK: &[(&str, usize, &str)] = &[
    (
        "aace_frontend_rt.at",
        37697,
        "92fcb8e53d453dad256acb48dc601f6ce7f8f1a91d7f088b7f876454886292b3",
    ),
    (
        "aace_gen_kinds.at",
        66939,
        "37e1d24ca97442ce46b26d08e8bf95fffdeff0c75c9a01ca759abfe924cb8b50",
    ),
    (
        "aace_gen_lexer.at",
        78139,
        "2c50aeab2df7c70a6e7552534f8e492c1d21042d63c92e2285c55cca77c20e15",
    ),
    (
        "aace_gen_parser.at",
        119955,
        "a6258e9f3517fa0baf35cbb58860e89bdffa9d618cc79778ec49c7bf76c6be70",
    ),
    (
        "aace_gen_ast.at",
        33465,
        "b233eb3df37f91ffbaf55c5e9d43ccaa07f7114685d6799aa265daf7503d48e1",
    ),
];
const CONF_A_GRAMMAR: &str = "auto-source/config-document+auto-config";
const CONF_A_GRAMMAR_ID: &str = "130f7519724d77c03e26d759a74c43c163993b5a13209752c9b50b86a0ed02cd";
const CONF_A_DOMAIN: &str = "90b3c4d025db64549b677d0bee91e7ccfedae23f0dcbb201fdfc11f3a6038f17";
const CONF_A_SOURCE: &str = "0f67469954ef6a08469f2f60646da09eed7abca0577d54078f5719f402a57eb4";
const CONF_B_LOCK: &[(&str, usize, &str)] = &[
    (
        "aace_frontend_rt.at",
        37697,
        "28ff427eb5616e550f4dd553113a02515cc12482b0b81925146a6ea0b29b3a1d",
    ),
    (
        "aace_gen_kinds.at",
        66941,
        "68dd611eb14077efa18566a30af201c3a9ff1c545bf6c2a04557f25f6956c2dd",
    ),
    (
        "aace_gen_lexer.at",
        78139,
        "0aa0a2cde10c8060bb145a174dd00d5ddb7fdea127b1709ac2ecdf24304e620b",
    ),
    (
        "aace_gen_parser.at",
        119955,
        "2a46c8ec92acc666ba1487536378632cb332eb272650845f5bf1f7d9798eba3f",
    ),
    (
        "aace_gen_ast.at",
        33465,
        "4a4c714ffcf597c0a0ea252bf53b7af3531856bf47419466a1aad964c9468280",
    ),
];
const CONF_B_DOMAIN: &str = "f6ea943467939859c42a4208cc4ce5b580d7bd00205f6bf92aa3280873951213";
const CONF_B_SOURCE: &str = "2404f24c8e37a0a0d74fa4950d6b6623f40c37a317a6b32cca419c859470c4b4";
const CUS_A_LOCK: &[(&str, usize, &str)] = &[
    (
        "aace_frontend_rt.at",
        37660,
        "6eb63d60d27800fd4c732f586a68d6442cd2ece549d6ce05e6b0234e490ae1f0",
    ),
    (
        "aace_gen_kinds.at",
        7130,
        "0b468c7304976376fb5974ecfa4b927ee208d0c2ec41c155ca368a5ad9104f72",
    ),
    (
        "aace_gen_lexer.at",
        43096,
        "05d3e5009a5253774faa738f5c835609b3ae3c30fb282b75da3d66d1fb5217fb",
    ),
    (
        "aace_gen_parser.at",
        71999,
        "5cfedf09c9e5c012d2cc5102020d25ccbabbee1118c05d018706cc4596d2e5ed",
    ),
    (
        "aace_gen_ast.at",
        33428,
        "10f24b71ecf23efefd2eef31cae5172c7be26ee0ed6ba88a27f45bede065f4db",
    ),
];
const CUS_A_GRAMMAR_ID: &str = "176919ecdc004b8d511c36245df34be4a59308dc6c875e854b35cf6a66549ed8";
const CUS_A_DOMAIN: &str = "69b9bd7d3f61853ca3e490ac4661c04575a52e417846123d5be001a78d4400e0";
const CUS_A_SOURCE: &str = "be57b3b5fcce837529ad7e821489330b39b4b63ca5d65c45ae9139b2af41d3e1";
const CUS_B_LOCK: &[(&str, usize, &str)] = &[
    (
        "aace_frontend_rt.at",
        37660,
        "6f690e8217c40132122106a071f25848d163c2d746693f5be66d087523f15186",
    ),
    (
        "aace_gen_kinds.at",
        7130,
        "3ed1bd84415b7e7e0e1d0c8172fa2438e381c8c35d92f5ebbf243f48143ad69c",
    ),
    (
        "aace_gen_lexer.at",
        43096,
        "49b0cd8e924ca57e877b450a271ff147d3f6f108c0c7a451902e2e3204bbf36a",
    ),
    (
        "aace_gen_parser.at",
        71999,
        "1a476040e3886f2fd394b078087e7797e703bd2616f747e2b4ec1dd0c0bf098d",
    ),
    (
        "aace_gen_ast.at",
        33428,
        "c98ef4f7c7148f3192b8bd030f77385f1a8b5ee00431427848f6123a40972383",
    ),
];
const CUS_B_DOMAIN: &str = "a3e80d0b84aee1719e53760dea9e26b9efbda9eecc46aef1fb20a190dbbc8e37";
const CUS_B_SOURCE: &str = "0f4bb2a08dc14d9dd6efe684edbf3f78aa690f1db7a8c561ca60d3d325362c64";
const UI_COMPONENT_LOCK: &[(&str, usize, &str)] = &[
    (
        "aace_frontend_rt.at",
        37707,
        "12a434a868392ed75af7acc5a5fe5e3964d21d7f5714bd171896eed353c3e5f5",
    ),
    (
        "aace_gen_kinds.at",
        135437,
        "bf6134dd073176a35c1db2385e3c8d141aa75d4dde487b027d78932a85935966",
    ),
    (
        "aace_gen_lexer.at",
        78548,
        "80313298a2a4d76aa5c2d5596635bbfee18f93b963720f777da2b77cccfdb180",
    ),
    (
        "aace_gen_parser.at",
        235734,
        "ca04ca01aa335f317070dcd1abfc5fc587d57cdd2422eec40f45ed5f6915aeee",
    ),
    (
        "aace_gen_ast.at",
        33475,
        "4713fd9c520eeb2b435834208edc9e2b66e32a153996f9ed8f80d9e2ee675c11",
    ),
];
const UI_COMPONENT_GRAMMAR: &str = "auto-source/age-component+auto-ui-component";
const UI_COMPONENT_GRAMMAR_ID: &str =
    "e7c37b715a4950595266612d94f0ba0f442004a1f8c7a388587fd7ef58cc38c7";
const UI_COMPONENT_DOMAIN: &str =
    "a4164a6750d6a31e4230468f76d73d90ceb1b9f29d19556798dd38e6d487fa6f";
const UI_COMPONENT_SOURCE: &str =
    "2ca0d9c4536179e42e2cb65c76d7ffb7dbf219093f5805366bb827bfff294372";

const MINI_AGE_LOCK: &[(&str, usize, &str)] = &[
    (
        "aace_frontend_rt.at",
        37659,
        "93ad389efb4218378c05e8c8499d95212d16ca31f3ef2be6c55d8412edd361fe",
    ),
    (
        "aace_gen_kinds.at",
        21179,
        "dd82199c10bf10af76cee2e6e51e7f48626c219c2f2ddae7e4c3f9f1bf175d7f",
    ),
    (
        "aace_gen_lexer.at",
        50134,
        "8ef50b3af637a0fdbd6eb72b6eaadc1d7f351d2ffa0cc89d8d52bd96d7f61ff5",
    ),
    (
        "aace_gen_parser.at",
        80926,
        "403e5168a4b2ebc2a6ef501933292651accad9dc2905cf799f5eb0b0bcd6937f",
    ),
    (
        "aace_gen_ast.at",
        33427,
        "67f2e43fcf1d5f608ecaac5dabf2b3dc8be46604d6e84b3f72bf40671e49a005",
    ),
];
const MINI_AGE_GRAMMAR: &str = "mini-age";
const MINI_AGE_GRAMMAR_ID: &str =
    "b3833991fa80b5d29d5dacd8dd566d76a761de7c700f367ac592677f72448e97";
const MINI_AGE_DOMAIN: &str = "d60e6b630aa7b4285aea16c158ff4495975665e81474f0e6141a33dd18f4a500";
const MINI_AGE_SOURCE: &str = "5863ced6b3889e0431fef6927a60275167b03306072a7caa4f41e23659f6d9ed";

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

fn run_on_big_stack<F: FnOnce() + Send + 'static>(f: F) {
    let handle = std::thread::Builder::new()
        .name("m4-1429-stack".into())
        .stack_size(32 * 1024 * 1024)
        .spawn(f)
        .expect("spawn big-stack test thread");
    handle.join().expect("big-stack test thread panicked");
}

fn retain_reachable_std_inputs(
    std_inputs: Vec<PackageModuleInput>,
    app_files: &[(String, String)],
) -> Vec<PackageModuleInput> {
    let mut by_id: BTreeMap<String, PackageModuleInput> = BTreeMap::new();
    for inp in std_inputs {
        by_id.insert(inp.id.clone(), inp);
    }
    let collect_std_refs = |src: &str, out: &mut Vec<String>| {
        for line in src.lines() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("use std.") {
                if let Some(id) = rest.split('.').next() {
                    let clean = id.trim();
                    if !clean.is_empty() {
                        out.push(clean.to_string());
                    }
                }
            }
        }
    };
    let mut queue = Vec::new();
    for (_, src) in app_files {
        collect_std_refs(src, &mut queue);
    }
    let mut keep = std::collections::BTreeSet::new();
    while let Some(id) = queue.pop() {
        if !keep.insert(id.clone()) {
            continue;
        }
        if let Some(inp) = by_id.get(&id) {
            collect_std_refs(&inp.source, &mut queue);
        }
    }
    by_id
        .into_iter()
        .filter(|(id, _)| keep.contains(id))
        .map(|(_, inp)| inp)
        .collect()
}

fn run_av_auto_str(tag: &str, files: &[(String, String)]) -> Result<String, String> {
    let (raw_std_inputs, needs_in) =
        ace_source_query::modules::packages::assemble_auto_package_stdlib_inputs(files);
    if std::env::var("M4_1429_STDSIZE").is_ok() {
        for inp in &raw_std_inputs {
            eprintln!("STD {} {}", inp.id, inp.source.len());
        }
    }
    let mut inputs = retain_reachable_std_inputs(raw_std_inputs, files);
    for (name, source) in files {
        inputs.push(PackageModuleInput {
            package: "app".to_string(),
            version: "0.1.0".to_string(),
            id: name.strip_suffix(".at").unwrap_or(name).to_string(),
            source: source.clone(),
            provider: None,
        });
    }
    let mut caps = vec![
        PACKAGES_CAPABILITY.to_string(),
        RUNTIME_TEXT_CAPABILITY.to_string(),
    ];
    if needs_in {
        caps.push(ace_core::source::packages::IN_CAPABILITY.to_string());
    }
    let product = ace_source_query::modules::packages::compile_package_product_auto(
        &inputs,
        "app::main",
        &caps,
        BUDGET,
    )
    .map_err(|ds| {
        format!(
            "{tag} compile: {} {} {} @{}..{}",
            ds[0].module,
            ds[0].diagnostic.code,
            ds[0].diagnostic.message,
            ds[0].diagnostic.span.start,
            ds[0].diagnostic.span.end
        )
    })?;
    let init_names: Vec<String> = product
        .bound
        .module_init_order
        .iter()
        .filter_map(|k| product.bound.module_init_fns.get(k).cloned())
        .collect();
    let entry = "d_main";
    let mut mir = ace_lowering::lower_checked_ac_auto_package_with_init(
        &product.compiled.checked,
        entry,
        1,
        &init_names,
    )
    .map_err(|e| format!("lower {tag}: {e:?}"))?;
    if !mir
        .capabilities
        .iter()
        .any(|c| c == RUNTIME_TEXT_CAPABILITY)
    {
        mir.capabilities.push(RUNTIME_TEXT_CAPABILITY.to_string());
    }
    let units = ace_av::cache::split_units(&mir).map_err(|e| format!("split {tag}: {e}"))?;
    let mut codes = Vec::with_capacity(units.len());
    for unit in units {
        let verified =
            ace_av_core::verify_mir(&unit).map_err(|e| format!("verify_mir {tag}: {e:?}"))?;
        let abc = ace_av_core::encode_abc(verified.module())
            .map_err(|e| format!("encode_abc {tag}: {e:?}"))?;
        let decoded = ace_av_core::decode_abc(&abc.to_flat())
            .map_err(|e| format!("decode_abc {tag}: {e:?}"))?;
        let loaded = ace_av_core::verify_abc(decoded, &verified.module().owner)
            .map_err(|e| format!("verify_abc {tag}: {e:?}"))?;
        codes.push(std::sync::Arc::new(
            ace_av_core::function_code::FunctionCode::admit_unit(loaded, 1)
                .map_err(|e| format!("admit_unit {tag}: {e:?}"))?,
        ));
    }
    let snap = ace_av_core::program_snapshot::ProgramSnapshot::link(codes, entry, 1)
        .map_err(|e| format!("link {tag}: {e:?}"))?;
    let t_link = std::time::Instant::now();
    let max_steps: u64 = std::env::var("M4_1429_MAX_STEPS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(2_000_000_000);
    let limits = ExecLimits {
        max_steps,
        wall: std::time::Duration::from_secs(120),
        ..ExecLimits::default()
    };
    let (out, _trace) = {
        let mut backend = ace_av_core::platform_io::CapturePlatformIo::default();
        let granted: Vec<String> = [
            "platform.clock",
            "platform.mem",
            "platform.io.write",
            "platform.io.stdout",
            "platform.io.stderr",
            "platform.io.stdin",
            "platform.file",
            "platform.file.path",
            "platform.env",
            "platform.entropy",
            "platform.process",
            "platform.process.argv",
        ]
        .into_iter()
        .map(String::from)
        .collect();
        let (o, t, _) = ace_av_core::av::execute_program_platform(
            &snap,
            &limits,
            &ace_av_core::CancelFlag::default(),
            &granted,
            None,
            &mut backend,
        )
        .map_err(|e| format!("platform {tag}: {}: {}", e.code, e.message))?;
        if std::env::var("M4_1429_TIMING").is_ok() {
            eprintln!("TIMING {tag} exec={:?}", t_link.elapsed());
        }
        (o, t)
    };
    match out {
        ExecOutcome::Success {
            value: Value::Str(h),
            ..
        } => String::from_utf8(h.bytes().to_vec()).map_err(|e| format!("utf8 {tag}: {e}")),
        other => Err(format!("av run {tag}: {other:?}")),
    }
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
    run_on_big_stack(|| {
        let bundle =
            fixture_profile_files("config-document").expect("locked config-document bundle");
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
            out.contains(
                "CFG-PAIR row=5 key=name value=\"fixture-deps\" value_kind=cfg-pair-value"
            ),
            "{out}"
        );
        assert!(out.contains("CFG-PAIR row=25 key=path value=\"../../packages/blueprints\" value_kind=cfg-pair-value"), "{out}");
        assert!(
            out.contains(
                "CFG-PAIR row=46 key=path value=\"../stylekit\" value_kind=cfg-pair-value"
            ),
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
        assert!(out.contains("role=cfg-pair kind=cfg-pair row=75 module=m0 file=134..150 project=134..150 line=9 "), "{out}");
        assert!(out.contains("DICT|cfg-document,cfg-for,cfg-if,cfg-json-document,cfg-node,cfg-object-block,cfg-pair,cfg-value-node,cfg-var"), "{out}");
    });
}

// ---------------------------------------------------------------------------
// V-01: AGE/UI component declarations (multi-line msg variants, payloads,
// model field, handler params) and no pseudo-roles for ordinary code
// ---------------------------------------------------------------------------

const UI_COUNTER_SRC: &str = "fn helper(x int) int {\n    return x + 1\n}\nnode Counter {\n    msg Msg {\n        Add(int)\n        Sub(int)\n        Reset\n    }\n    on {\n        .Add(delta) -> {\n            .count += delta\n        }\n        .Sub(step) -> {\n            .count -= step\n        }\n    }\n    model {\n        count int = 0\n    }\n    view {\n        text \"c\" {}\n    }\n}\n";

#[test]
fn v01_ui_component_multiline_msg_role_rows_and_projection() {
    run_on_big_stack(|| {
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
    });
}

// ---------------------------------------------------------------------------
// V-02: same-source A -> B -> A legal mapping switch
// ---------------------------------------------------------------------------

#[test]
fn v02_config_mapping_a_assigns_designated_role_and_leaves_others() {
    run_on_big_stack(|| {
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
    });
}

#[test]
fn v02_config_mapping_b_assigns_designated_role_and_leaves_others() {
    run_on_big_stack(|| {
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
    });
}

#[test]
fn v02_config_mapping_toggle_back_restores_a() {
    run_on_big_stack(|| {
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
    });
}

#[test]
fn v02_prefixless_custom_ui_mapping_a_vs_b() {
    run_on_big_stack(|| {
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
    });
}

#[test]
fn v02_prefixless_custom_ui_toggle_back_and_second_module() {
    run_on_big_stack(|| {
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
            decls2
                .contains("role=ui-panel kind=ui-box row=15 module=m1 file=0..11 project=25..36 "),
            "{out2}"
        );
        assert!(
            decls2.contains(
                "role=panel-v1 kind=widget_box row=8 module=m0 file=12..24 project=12..24 "
            ),
            "{out2}"
        );
        assert!(
            decls2.contains(
                "role=panel-v1 kind=widget_box row=21 module=m1 file=12..24 project=37..49 "
            ),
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
    });
}

#[test]
fn v02_incomplete_byte_bases_refused_before_consumption() {
    run_on_big_stack(|| {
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
    });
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
    run_on_big_stack(|| {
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
    });
}

#[test]
fn v03b_duplicate_missing_and_wrong_generation_rejected() {
    run_on_big_stack(|| {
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
    });
}

#[test]
fn v03c_bad_alignment_rejected_and_valid_input_replays() {
    run_on_big_stack(|| {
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
    });
}

// ---------------------------------------------------------------------------
// V-02: `--dialect` generated bundle (mini-age dialect-schema/2) consumes
// real node/model/field/on/view role rows through the same consumer
// ---------------------------------------------------------------------------

#[test]
fn v02_dialect_generated_bundle_consumes_real_role_rows() {
    run_on_big_stack(|| {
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
    });
}
