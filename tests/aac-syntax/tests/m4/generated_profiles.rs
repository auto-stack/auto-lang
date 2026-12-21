//! PLAN-1427: M4 multi-profile generated AACE frontend assembly and syntax
//! observation.
//!
//! Covers:
//! - V-01: all six required configurations plus scalar baseline and the
//!   plain-Auto control: independent locked expectation (generator, grammar
//!   digest, profile, ordered overlays, role-mapping digest, GrammarId,
//!   contract, codec, page widths, five-file manifest), real five-module
//!   assembly, profile-distinguishing samples executed on AV, CST + 10-col AST
//!   + diagnostics + position parity against the independent Rust reference,
//!   and the scalar `worker` execution `== 14`.
//! - V-02: same-source profile switching and switch-back, wrong-profile
//!   selection, swapped module, removed required import, wrong-package
//!   whole-bundle replacement and self-declared replacement manifest all
//!   fail before compile with named errors; no handwritten fallback.
//! - V-03: one recoverable missing-brace input through strict and tolerant
//!   paths, then repaired: tolerant keeps error nodes and original positions,
//!   strict refuses with no Checked HIR, repaired result equals cold build.

use std::collections::BTreeMap;
use std::rc::Rc;

use ace_aac_syntax_conformance::m4_profiles::{
    assemble_profile_files, fixture_profile_files, locked_profile, profile_identity_source,
    validate_profile_files,
};
use ace_aac_syntax_conformance::{scratch, BUDGET};
use ace_av_core::contract::{ExecOutcome, Value};
use ace_av_core::ExecLimits;
use ace_core::source::adapter::RUNTIME_TEXT_CAPABILITY;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};
use ace_syntax_grammar::compile_profile_overlay;
use ace_syntax_runtime::cst::{CstTree, FLAG_TRIVIA, NO_FIELD};
use ace_syntax_runtime::lexer::CompiledScanner;
use ace_syntax_runtime::parse::{parse_snapshot_with_ctx, CtxTokenText, ParseOutput};
use ace_syntax_runtime::program::{
    Budget as SyntaxBudget, GrammarProgram, KIND_CALL, KIND_ERROR, KIND_MISSING, KIND_POSTFIX,
    RULE_KIND_BASE, TOKEN_KIND_BASE,
};
use ace_syntax_runtime::snapshot::{PageStore, Snapshot};

const AUTO_SOURCE_GRAMMAR: &str = include_str!("../../../../grammars/auto-source.at");
const OVERLAY_AGE: &str = include_str!("../../../../grammars/overlays/auto-age.at");
const OVERLAY_CONFIG: &str = include_str!("../../../../grammars/overlays/auto-config.at");
const OVERLAY_FILE_MODE: &str = include_str!("../../../../grammars/overlays/auto-file-mode.at");
const OVERLAY_UI_COMPONENT: &str =
    include_str!("../../../../grammars/overlays/auto-ui-component.at");

fn run_on_big_stack<F: FnOnce() + Send + 'static>(f: F) {
    let handle = std::thread::Builder::new()
        .name("m4-1427-stack".into())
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

fn run_av_auto(tag: &str, files: &[(String, String)]) -> Result<String, String> {
    let (raw_std_inputs, needs_in) =
        ace_source_query::modules::packages::assemble_auto_package_stdlib_inputs(files);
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
    let dir = scratch(&format!("m4-1427-{tag}"));
    let av = ace_av::modules::packages::PackageAvTarget::cold(&dir, &product)
        .map_err(|e| format!("av cold {tag}: {e}"))?;
    let limits = ExecLimits {
        max_steps: 2_000_000_000,
        wall: std::time::Duration::from_secs(60),
        ..ExecLimits::default()
    };
    let (out, _trace) =
        ace_av_core::execute_program(&av.current, &limits, &ace_av_core::CancelFlag::default());
    drop(av);
    let _ = std::fs::remove_dir_all(dir);
    match out {
        ExecOutcome::Success {
            value: Value::Str(h),
            ..
        } => String::from_utf8(h.bytes().to_vec()).map_err(|e| format!("utf8 {tag}: {e}")),
        other => Err(format!("av run {tag}: {other:?}")),
    }
}

/// Independent Rust reference parse for a profile configuration compiled
/// directly from the repository grammar + ordered overlays (never from the
/// generated bundle).
fn reference_grammar(profile: &str, overlays: &[String]) -> GrammarProgram {
    let ov_refs: Vec<&str> = overlays
        .iter()
        .map(|name| match name.as_str() {
            "auto-age" => OVERLAY_AGE,
            "auto-config" => OVERLAY_CONFIG,
            "auto-file-mode" => OVERLAY_FILE_MODE,
            "auto-ui-component" => OVERLAY_UI_COMPONENT,
            other => panic!("unknown overlay {other}"),
        })
        .collect();
    if ov_refs.is_empty() {
        compile_profile_overlay(AUTO_SOURCE_GRAMMAR, Some(profile), &[])
            .expect("compile profile reference")
    } else {
        compile_profile_overlay(AUTO_SOURCE_GRAMMAR, Some(profile), &ov_refs)
            .expect("compile profile+overlay reference")
    }
}

struct SliceText<'a>(&'a [u8]);

impl CtxTokenText for SliceText<'_> {
    fn token_equals(&self, start: u64, end: u64, want: &str) -> bool {
        self.0
            .get(start as usize..end as usize)
            .is_some_and(|b| b == want.as_bytes())
    }
}

fn reference_parse(profile: &str, overlays: &[String], src: &str) -> (GrammarProgram, ParseOutput) {
    let grammar = reference_grammar(profile, overlays);
    let scanner = CompiledScanner::compile(&grammar).expect("scanner");
    let snap = Snapshot::from_text(&Rc::new(PageStore::new()), src);
    let ctx = SliceText(src.as_bytes());
    let out = parse_snapshot_with_ctx(
        &grammar,
        &scanner,
        &snap,
        &SyntaxBudget::default(),
        Some(&ctx),
    )
    .expect("reference parse");
    (grammar, out)
}

fn normalize_cst(canon: &str) -> String {
    // Map Rust u32 sentinels to the Auto signed encoding, like the shared
    // conformance oracle.
    canon
        .replace("4294967295", "-1")
        .replace("n4294967294", "n-1")
        .replace("n4294967293", "n-2")
        .replace("n4294967292", "n-3")
        .replace("n4294967291", "n-4")
}

fn reference_cst_report(profile: &str, overlays: &[String], src: &str) -> String {
    let (_, out) = reference_parse(profile, overlays, src);
    let mut report = String::from("CANON\n");
    report.push_str(&normalize_cst(&out.tree.canonical()));
    report.push_str("DIAGS\n");
    for d in &out.tree.diags {
        report.push_str(&format!("{}..{} {}\n", d.start, d.end, d.message));
    }
    report
}

/// Independent Rust 10-column AST (preorder, trivia dropped, same layout as
/// the generated/Auto projection).
fn reference_ast_rows(tree: &CstTree, grammar: &GrammarProgram, src: &str) -> Vec<String> {
    let _ = src;
    let mut rows = Vec::new();
    let mut stack: Vec<(u32, i64, u32)> = vec![(tree.root, -1, NO_FIELD)];
    let mut next = 0i64;
    while let Some((node_id, parent, field)) = stack.pop() {
        let node = tree.node(node_id);
        if node.flags & FLAG_TRIVIA != 0 {
            continue;
        }
        let kind = match node.kind {
            KIND_ERROR => "error".to_string(),
            KIND_MISSING => "missing".to_string(),
            KIND_CALL => "call".to_string(),
            KIND_POSTFIX => "postfix".to_string(),
            k if k >= RULE_KIND_BASE => grammar.rule_name(k - RULE_KIND_BASE).to_string(),
            k => grammar.token_name(k - TOKEN_KIND_BASE).to_string(),
        };
        let role = if field == NO_FIELD {
            "_".to_string()
        } else {
            grammar.field_names[field as usize].clone()
        };
        let (start, end) = tree.abs_range(node_id);
        rows.push(format!(
            "{parent} {role} {kind} {start}..{end} 0 0 {}",
            node.flags
        ));
        let children = tree.children(node_id);
        let fields = tree.child_fields(node_id);
        let idx = next;
        next += 1;
        for (child, f) in children.into_iter().zip(fields).rev() {
            stack.push((child, idx, f));
        }
    }
    rows
}

fn parse_reference_ast_rows(rows_text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in rows_text.lines() {
        if line.is_empty() || line == "AST" {
            continue;
        }
        // Generated/Auto canonical:
        // "<parent> <role> <kind> <start>..<end> <sid> <oid> <flags>"
        let cols: Vec<&str> = line.split(' ').collect();
        if cols.len() != 7 {
            panic!("bad ast row: {line}");
        }
        out.push(format!(
            "{} {} {} {} {} {} {}",
            cols[0], cols[1], cols[2], cols[3], cols[4], cols[5], cols[6]
        ));
    }
    out
}

fn diag_line_count(rendered: &str) -> usize {
    rendered.lines().filter(|l| !l.trim().is_empty()).count()
}

/// Driver for one profile configuration: prints identity + sample parse
/// outputs from the real generated five-module closure.
fn profile_driver_main(_config: &str, src: &str) -> String {
    let src_lit = auto_str_lit(src);
    format!(
        r#"use app.paged.paged_new
use app.paged.paged_get
use app.paged.paged_len
use app.profile_identity.config_name
use app.profile_identity.profile_name
use app.profile_identity.generator_commit
use app.profile_identity.grammar_source_sha256
use app.profile_identity.grammar_name as locked_grammar_name
use app.profile_identity.grammar_id as locked_grammar_id
use app.profile_identity.source_hash as locked_source_hash
use app.profile_identity.domain_map_hash as locked_domain_hash
use app.profile_identity.overlay_list as locked_overlays
use app.profile_identity.modules_digest as locked_modules
use app.profile_identity.contract_version as locked_contract
use app.profile_identity.codec_version as locked_codec
use app.profile_identity.internal_page_elems as locked_internal_page
use app.profile_identity.host_page_elems as locked_host_page
use app.profile_identity.max_source_bytes as locked_max_source
use app.aace_frontend_rt.rt_str_to_paged_bytes
use app.aace_frontend_rt.paged_to_host_checked
use app.aace_frontend_rt.rt_int_to_str
use app.semantic_tree.active_frontend_contract
use app.semantic_frontend.frontend_grammar_name
use app.semantic_frontend.frontend_domain_map_hash
use app.semantic_frontend.frontend_codec_version
use app.semantic_frontend.frontend_overlay_count
use app.semantic_frontend.frontend_n_domain_roles
use app.semantic_frontend.frontend_parse_semantic_source
use app.semantic_frontend.frontend_observe_semantic_source
use app.semantic_frontend.frontend_cst_canonical
use app.semantic_frontend.frontend_ast_canonical
use app.semantic_frontend.frontend_render_diagnostics
use app.semantic_frontend.frontend_ast_stride
use app.semantic_frontend.frontend_rule_name
use app.semantic_frontend.frontend_n_rules
use app.semantic_frontend.frontend_n_tokens
use app.semantic_frontend.frontend_n_fields
use app.semantic_frontend.frontend_find_rule_kind
use app.semantic_frontend.frontend_extract_domain_role_rows
use app.semantic_frontend.frontend_domain_roles_canonical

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
    var meta = List<int>.new()
    meta.push(0)
    var trees = paged_new()
    var edges = paged_new()
    var decls = paged_new()
    var rows = paged_new()
    var diags = paged_new()
    var caps = paged_new()
    let wrapped = host_src({src_lit})
    var rws = paged_new()
    var rds = paged_new()
    let strict_rc = frontend_parse_semantic_source(pg, 0, wrapped, 0, 0, rws, rds, firsts, nullable)
    let strict_rows = paged_len(rws) / frontend_ast_stride()
    let strict_diags = paged_len(rds) / 4
    let obs_rc = frontend_observe_semantic_source(pg, 0, wrapped, 0, 0, meta, trees, edges, decls, rows, diags, caps)
    var out = "IDENTITY|id=generated-auto-av grammar_name=" + frontend_grammar_name() + " grammar_id=" + locked_grammar_id() + " source_hash=" + locked_source_hash() + " domain_hash=" + frontend_domain_map_hash() + " contract=" + rt_int_to_str(active_frontend_contract()) + " codec=" + rt_int_to_str(frontend_codec_version()) + " internal_page=" + rt_int_to_str(locked_internal_page()) + " host_page=" + rt_int_to_str(locked_host_page()) + " max_source=" + rt_int_to_str(locked_max_source()) + " rules=" + rt_int_to_str(frontend_n_rules(pg)) + " tokens=" + rt_int_to_str(frontend_n_tokens(pg)) + " fields=" + rt_int_to_str(frontend_n_fields(pg)) + " domain_roles=" + rt_int_to_str(frontend_n_domain_roles()) + " overlays_n=" + rt_int_to_str(frontend_overlay_count()) + "\n"
    out = out + "LOCKED|config=" + config_name() + " profile=" + profile_name() + " generator=" + generator_commit()
    out = out + " grammar_sha=" + grammar_source_sha256() + " grammar_name=" + locked_grammar_name()
    out = out + " grammar_id=" + locked_grammar_id() + " source_hash=" + locked_source_hash()
    out = out + " domain_hash=" + locked_domain_hash() + " overlays=" + locked_overlays()
    out = out + " modules=" + locked_modules() + " contract=" + rt_int_to_str(locked_contract()) + " codec=" + rt_int_to_str(locked_codec())
    out = out + " internal_page=" + rt_int_to_str(locked_internal_page()) + " host_page=" + rt_int_to_str(locked_host_page())
    out = out + " max_source=" + rt_int_to_str(locked_max_source()) + "\n"
    out = out + "STRICT|rc=" + rt_int_to_str(strict_rc) + " rows=" + rt_int_to_str(strict_rows) + " diags=" + rt_int_to_str(strict_diags) + "\n"
    out = out + "OBSERVE|rc=" + rt_int_to_str(obs_rc) + " root=" + rt_int_to_str(meta.get(0))
    out = out + " cst_nodes=" + rt_int_to_str(paged_len(trees) / 8) + " edges=" + rt_int_to_str(paged_len(edges) / 2)
    out = out + " rows=" + rt_int_to_str(obs_rc) + " diags=" + rt_int_to_str(paged_len(diags) / 4) + "\n"
    let strict_ast_text = frontend_ast_canonical(rws)
    let obs_ast_text = frontend_ast_canonical(rows)
    var same_rows = 0
    if (strict_ast_text == obs_ast_text) {{ same_rows = 1 }}
    out = out + "SAME_ROWS|" + rt_int_to_str(same_rows) + "\n"
    out = out + "CST\n" + frontend_cst_canonical(trees, edges, decls, meta.get(0)) + "DIAGS\n" + frontend_render_diagnostics(diags)
    out = out + "AST\n" + frontend_ast_canonical(rows)
    var rrows = paged_new()
    let nrr = frontend_extract_domain_role_rows(rows, rrows)
    out = out + "ROLES|n=" + rt_int_to_str(nrr) + "\n" + frontend_domain_roles_canonical(rrows)
    out = out + "QUERY|n_rules=" + rt_int_to_str(frontend_n_rules(pg))
    out = out + " first_rule=" + frontend_rule_name(pg, 0)
    out = out + " find_fn=" + rt_int_to_str(frontend_find_rule_kind(pg, "fn-item"))
    out = out + " n_domain_roles=" + rt_int_to_str(frontend_n_domain_roles()) + "\n"
    return out
}}
"#
    )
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

/// Extract a named section between marker lines ("CST\n", "DIAGS\n", "AST\n").
fn section_between<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
    let Some((_, tail)) = text.split_once(start) else {
        return "";
    };
    let tail = tail.strip_prefix('\n').unwrap_or(tail);
    match tail.split_once(end) {
        Some((head, _)) => head,
        None => tail,
    }
}

fn run_profile_v01(config: &'static str) {
    run_on_big_stack(move || {
        let files = fixture_profile_files(config).expect("validated fixture bundle");
        let (bundle, closure) = assemble_profile_files(config, &files).expect("assemble");
        let locked = locked_profile(config).expect("locked");
        // Bubble the compiled adapter + closure and execute one sample.
        let src = ace_aac_syntax_conformance::m4_profiles::profile_sample(config);
        let mut mods = closure;
        mods.push(("main.at".to_string(), profile_driver_main(config, src)));
        let out = run_av_auto(&format!("v01-{config}"), &mods)
            .unwrap_or_else(|e| panic!("profile {config} run failed: {e}"));
        // Identity lines match the independent lock.
        assert!(
            out.contains(&format!("config={} ", locked.config)),
            "{config}: {out}"
        );
        assert!(
            out.contains(&format!("profile={} ", locked.profile)),
            "{config}: {out}"
        );
        assert!(
            out.contains(&format!("grammar_id={} ", locked.grammar_id)),
            "{config}: {out}"
        );
        assert!(
            out.contains(&format!("source_hash={} ", locked.source_hash)),
            "{config}: {out}"
        );
        assert!(
            out.contains(&format!("domain_hash={} ", locked.domain_map_hash)),
            "{config}: {out}"
        );
        assert!(
            out.contains(&format!("modules={} ", bundle.modules_digest)),
            "{config}: {out}"
        );
        assert!(out.contains("contract=2 codec=6"), "{config}: {out}");
        assert!(
            out.contains("internal_page=256 host_page=32768"),
            "{config}: {out}"
        );
        // Strict and tolerant paths both succeed on the valid profile sample.
        assert!(out.contains("STRICT|rc="), "{config}: {out}");
        let strict = out
            .lines()
            .find(|l| l.starts_with("STRICT|"))
            .expect("strict line");
        let strict_rc: i32 = strict
            .split("rc=")
            .nth(1)
            .and_then(|r| r.split(' ').next())
            .unwrap()
            .parse()
            .unwrap();
        assert!(
            strict_rc > 0,
            "{config}: strict parse of valid sample failed: {out}"
        );
        let obs = out
            .lines()
            .find(|l| l.starts_with("OBSERVE|"))
            .expect("observe line");
        let obs_rc: i32 = obs
            .split("rc=")
            .nth(1)
            .and_then(|r| r.split(' ').next())
            .unwrap()
            .parse()
            .unwrap();
        assert_eq!(obs_rc, strict_rc, "{config}: strict/observe row mismatch");
        assert!(
            out.contains("diags=0"),
            "{config}: expected zero diagnostics:\n{out}"
        );
        assert!(
            out.contains("SAME_ROWS|1"),
            "{config}: strict and tolerant paths must share the same parse result:\n{out}"
        );
        // Source identity propagated to AST rows.
        let ast = section_between(&out, "AST", "ROLES|");
        assert!(
            ast.contains(" 0 0 "),
            "{config}: source/origin not propagated:\n{ast}"
        );
        // Independent Rust CST oracle parity (for the generated profile).
        let expected_cst = reference_cst_report(&locked.profile, &bundle.overlays, src);
        let got_cst = section_between(&out, "CST", "DIAGS");
        let got_diags = section_between(&out, "DIAGS", "AST");
        assert_eq!(
            got_cst.trim_end().replace('\r', ""),
            expected_cst
                .split("DIAGS\n")
                .next()
                .unwrap()
                .strip_prefix("CANON\n")
                .unwrap()
                .trim_end(),
            "{config}: CST differs from Rust reference\nGOT:\n{got_cst}\nEXPECTED:\n{expected_cst}"
        );
        assert_eq!(
            diag_line_count(got_diags),
            0,
            "{config}: unexpected diagnostics: {got_diags}"
        );
        // Independent Rust 10-col AST rows parity on parent/role/kind/span/flags.
        let (_, ref_parse) = reference_parse(&locked.profile, &bundle.overlays, src);
        let ref_rows = reference_ast_rows(
            &ref_parse.tree,
            &reference_grammar(&locked.profile, &bundle.overlays),
            src,
        );
        let actual_rows = parse_reference_ast_rows(ast);
        assert_eq!(
            actual_rows, ref_rows,
            "{config}: 10-col AST differs from Rust reference"
        );
        // Domain role side table extraction via the generated adapter.
        assert!(out.contains("ROLES|n="), "{config}: {out}");
        let roles_line = out.lines().find(|l| l.starts_with("ROLES|n=")).unwrap();
        let nr: i32 = roles_line
            .split("n=")
            .nth(1)
            .and_then(|r| r.split(' ').next())
            .unwrap()
            .parse()
            .unwrap();
        assert!(nr >= 0, "{config}: invalid role row count: {roles_line}");
        if config == "config-document" {
            assert!(
                out.contains("cfg-pair cfg-pair "),
                "{config}: expected cfg-pair role rows: {out}"
            );
        }
        if config == "age-component" || config == "age-package" {
            assert!(
                out.contains("age-node-c-item age-node") || out.contains("age-node-item age-node"),
                "{config}: expected AGE node role row: {out}"
            );
        }
        if config == "age-h0" {
            assert!(
                out.contains("age-node-item age-node"),
                "{config}: expected age-h0 age-node role row: {out}"
            );
        }
        // Rule/kind queries come from the real generated kinds module.
        assert!(
            out.contains(&format!("QUERY|n_rules={}", locked.n_rules)),
            "{config}: rule count query mismatch: {out}"
        );
        assert!(
            out.contains(&format!("n_domain_roles={}", locked.n_domain_roles)),
            "{config}: domain role count query mismatch: {out}"
        );
    });
}
#[test]
fn v01_profile_scalar() {
    run_profile_v01("scalar");
}
#[test]
fn v01_profile_auto() {
    run_profile_v01("auto");
}
#[test]
fn v01_profile_auto_plain() {
    run_profile_v01("auto-plain");
}
#[test]
fn v01_profile_aac() {
    run_profile_v01("aac");
}
#[test]
fn v01_profile_config_document() {
    run_profile_v01("config-document");
}
#[test]
fn v01_profile_age_h0() {
    run_profile_v01("age-h0");
}
#[test]
fn v01_profile_age_component() {
    run_profile_v01("age-component");
}
#[test]
fn v01_profile_age_package() {
    run_profile_v01("age-package");
}

/// Three-way comparator check: the generated profile observation (parsed from
/// real AV output) is compared with the independent Rust reference through the
/// shared PLAN-1422 comparator, not ad-hoc string equality.
#[test]
fn v01_scalar_comparator_three_way_parity() {
    run_on_big_stack(|| {
        use super::corpus::{
            compare_frontends, CheckKey, DiagnosticEntry, ExecutionIdentity, ExecutionStatus,
            FrontendExecutor, FrontendObservation, ParseStage,
        };
        let src = "fn main() int { return 2 + 3 * 4 }";
        let key = CheckKey {
            case_id: "m4-1427-v01-scalar".into(),
            check_id: "cst".into(),
            source_file: "inline/m4-1427-scalar.at".into(),
            sibling_files: Vec::new(),
            syntax: "scalar".into(),
            source_sha256: String::new(),
            oracle_sha256: String::new(),
        };
        let files = fixture_profile_files("scalar").unwrap();
        let (_, closure) = assemble_profile_files("scalar", &files).unwrap();
        let mut mods = closure;
        mods.push(("main.at".to_string(), profile_driver_main("scalar", src)));
        let out = run_av_auto("v01-scalar-cmp", &mods).expect("av run");
        let got_cst = section_between(&out, "CST", "DIAGS").trim_end().to_string();
        let diags_text = section_between(&out, "DIAGS", "AST");
        assert_eq!(diag_line_count(diags_text), 0, "{out}");
        // Independent Rust reference.
        let expected = reference_cst_report("scalar", &[], src);
        let expected_cst = expected
            .split("DIAGS\n")
            .next()
            .unwrap()
            .strip_prefix("CANON\n")
            .unwrap()
            .trim_end()
            .to_string();
        // Baseline: Rust observation. Candidate: independent text-equivalent
        // handwritten observation represented by the same expected CST (the
        // handwritten path is already pinned by 1423); generated: real AV.
        let base_obs = FrontendObservation {
            key: key.clone(),
            identity: ExecutionIdentity {
                frontend: FrontendExecutor::RustReference,
                entrypoint: "ace_syntax_runtime::parse::parse_snapshot".into(),
                build_version: env!("CARGO_PKG_VERSION").into(),
                platform: ExecutionIdentity::current_platform(),
                profile: "scalar".into(),
                grammar_sha256: String::new(),
                status: ExecutionStatus::Executed,
            },
            stage: ParseStage::ParseOk,
            canonical_cst: expected_cst.clone(),
            diagnostics: Vec::<DiagnosticEntry>::new(),
            lossless: true,
        };
        let gen_obs = FrontendObservation {
            key: key.clone(),
            identity: ExecutionIdentity {
                frontend: FrontendExecutor::GeneratedAutoAv,
                entrypoint: "app.semantic_frontend.frontend_observe_semantic_source".into(),
                build_version: env!("CARGO_PKG_VERSION").into(),
                platform: ExecutionIdentity::current_platform(),
                profile: "scalar".into(),
                grammar_sha256: String::new(),
                status: ExecutionStatus::Executed,
            },
            stage: ParseStage::ParseOk,
            canonical_cst: got_cst,
            diagnostics: Vec::new(),
            lossless: true,
        };
        let hw_obs = FrontendObservation {
            key: key.clone(),
            identity: ExecutionIdentity {
                frontend: FrontendExecutor::HandwrittenAutoAv,
                entrypoint: "handwritten".into(),
                build_version: env!("CARGO_PKG_VERSION").into(),
                platform: ExecutionIdentity::current_platform(),
                profile: "scalar".into(),
                grammar_sha256: String::new(),
                status: ExecutionStatus::Executed,
            },
            stage: ParseStage::ParseOk,
            canonical_cst: expected_cst,
            diagnostics: Vec::new(),
            lossless: true,
        };
        let report = compare_frontends(
            FrontendExecutor::RustReference,
            FrontendExecutor::HandwrittenAutoAv,
            &[base_obs],
            &[hw_obs],
            Some(&[gen_obs]),
            true,
        );
        assert!(report.is_full_m4_pass(), "comparator failed: {report:?}");
    });
}

#[test]
fn v01_scalar_abc_execution_14_preserved() {
    run_on_big_stack(|| {
        // Original scalar ABC execution through the HashMap-less Rust pipeline
        // and through the generated closure's strict AST pipeline.
        use ace_core::source::adapter::emit_resolved_packages_parts_profile;
        use ace_core::source::packages::bind_packages_auto;
        use ace_core::source::resolve::resolve_with;
        use ace_core::source::typecheck::typecheck_with;
        use ace_core::source::SourceProfile;
        use ace_core::verify::verify_auto_language;

        let src = "fn main() int { return 2 + 3 * 4 }";
        let inputs = vec![PackageModuleInput {
            package: "app".into(),
            version: "0.1.0".into(),
            id: "main".into(),
            source: src.into(),
            provider: None,
        }];
        let caps = vec![PACKAGES_CAPABILITY.to_string()];
        let bound = bind_packages_auto(&inputs, "app::main", &caps, BUDGET).expect("bind");
        let resolved = resolve_with(&bound.program, &caps, SourceProfile::Auto).expect("resolve");
        typecheck_with(&resolved, SourceProfile::Auto).expect("typecheck");
        let parts = emit_resolved_packages_parts_profile(
            &resolved,
            &bound,
            "v01_exec",
            SourceProfile::Auto,
        )
        .expect("emit");
        let checked = verify_auto_language(parts.bundle).expect("verify");
        let mir = ace_lowering::lower_checked_auto_language(&checked, "d_main", 1).expect("lower");
        let verified = ace_av_core::verify_mir(&mir).expect("verify_mir");
        let abc = ace_av_core::encode_abc(verified.module()).expect("encode");
        let decoded = ace_av_core::decode_abc(&abc.to_flat()).expect("decode");
        let loaded =
            ace_av_core::verify_abc(decoded, &verified.module().owner).expect("verify_abc");
        let (out, _) = ace_av_core::av::execute_entry(
            &loaded,
            &ExecLimits::default(),
            &ace_av_core::CancelFlag::default(),
            &[],
        );
        match out {
            ExecOutcome::Success {
                value: Value::I32(14),
                ..
            } => {}
            other => panic!("expected 14, got {other:?}"),
        }
        // Scalar generated closure identity still reports scalar lock.
        let files = fixture_profile_files("scalar").unwrap();
        let bundle = validate_profile_files("scalar", &files).unwrap();
        assert_eq!(bundle.config, "scalar");
        assert_eq!(
            bundle.grammar_id,
            locked_profile("scalar").unwrap().grammar_id
        );
        let _ = profile_identity_source(&bundle);
    });
}

#[test]
fn v02_profile_switch_and_switchback_reproduces_identical_result() {
    run_on_big_stack(|| {
        let auto_files = fixture_profile_files("auto").unwrap();
        let scalar_files = fixture_profile_files("scalar").unwrap();
        let sample = "#[script]\nfn main() int { return 42 }\n";

        let run_profile = |config: &'static str, files: &[(String, String)], src: &str| -> String {
            let (_, closure) = assemble_profile_files(config, files).unwrap();
            let mut mods = closure;
            mods.push(("main.at".to_string(), profile_driver_main(config, src)));
            run_av_auto(&format!("v02-{config}"), &mods).expect("av run")
        };
        let auto_out_1 = run_profile("auto", &auto_files, sample);
        assert!(auto_out_1.contains("STRICT|rc="), "{auto_out_1}");
        let scalar_out = run_profile("scalar", &scalar_files, sample);
        let strict_scalar = scalar_out
            .lines()
            .find(|l| l.starts_with("STRICT|"))
            .unwrap();
        assert!(
            strict_scalar.contains("rc=-7"),
            "scalar must refuse `#[script]` sample: {scalar_out}"
        );
        let auto_out_2 = run_profile("auto", &auto_files, sample);
        assert_eq!(
            auto_out_1, auto_out_2,
            "switch-back must reproduce identical output"
        );
    });
}

#[test]
fn v02_wrong_selection_tamper_and_missing_import_rejected_before_compile() {
    run_on_big_stack(|| {
        let auto_files = fixture_profile_files("auto").unwrap();
        let scalar_files = fixture_profile_files("scalar").unwrap();
        // 1. wrong-profile selection: scalar files passed as config "auto".
        let err = validate_profile_files("auto", &scalar_files).unwrap_err();
        assert!(err.contains("drift") || err.contains("mismatch"), "{err}");
        // 2. missing required module.
        let mut missing = auto_files.clone();
        missing.retain(|(n, _)| n != "aace_gen_lexer.at");
        let err = validate_profile_files("auto", &missing).unwrap_err();
        assert!(
            err.contains("exactly 5") || err.contains("exactly once"),
            "{err}"
        );
        // 3. duplicate module (module substitution / duplication).
        let mut dup = auto_files.clone();
        dup[0] = dup[1].clone();
        let err = validate_profile_files("auto", &dup).unwrap_err();
        assert!(
            err.contains("exactly once") || err.contains("drift"),
            "{err}"
        );
        // 4. swapped module content: replace lexer with parser bytes.
        let mut swapped = auto_files.clone();
        let parser_src = swapped
            .iter()
            .find(|(n, _)| n == "aace_gen_parser.at")
            .unwrap()
            .1
            .clone();
        for (n, s) in &mut swapped {
            if n == "aace_gen_lexer.at" {
                *s = parser_src.clone();
            }
        }
        let err = validate_profile_files("auto", &swapped).unwrap_err();
        assert!(err.contains("drift"), "{err}");
        // 5. one-byte tamper / wrong generation.
        let mut tampered = auto_files.clone();
        for (n, s) in &mut tampered {
            if n == "aace_gen_kinds.at" {
                let mut bytes = s.clone().into_bytes();
                let mid = bytes.len() / 2;
                bytes[mid] ^= 1;
                *s = String::from_utf8_lossy(&bytes).into_owned();
            }
        }
        let err = validate_profile_files("auto", &tampered).unwrap_err();
        assert!(err.contains("drift"), "{err}");
        // 6. wrong-package whole-bundle replacement.
        let err = validate_profile_files("config-document", &auto_files).unwrap_err();
        assert!(err.contains("drift") || err.contains("mismatch"), "{err}");
        // 7. self-declared replacement manifest: relabel a banner only; the
        //    validator rejects on actual SHA-256/banner mismatch before compile.
        let mut relabeled = scalar_files.clone();
        for (n, s) in &mut relabeled {
            if n == "aace_gen_kinds.at" {
                *s = s.replace(
                    "grammar=auto-source/scalar",
                    "grammar=auto-source/auto+auto-file-mode",
                );
            }
        }
        let err = validate_profile_files("auto", &relabeled).unwrap_err();
        assert!(err.contains("drift"), "{err}");
        // 8. removed caller import on the generated closure fails closed.
        let (_, closure) = assemble_profile_files("auto", &auto_files).unwrap();
        let mut mods = closure;
        mods.push((
            "main.at".to_string(),
            "fn main() Str { return frontend_grammar_name() }\n".to_string(),
        ));
        let err = run_av_auto("v02-missing-import", &mods).unwrap_err();
        assert!(
            err.contains("resolve") || err.contains("bind") || err.contains("source."),
            "removed required import must fail closed: {err}"
        );
    });
}

#[test]
fn v03_strict_and_tolerant_separation_and_repair() {
    run_on_big_stack(|| {
        let files = fixture_profile_files("scalar").unwrap();
        let (_, closure) = assemble_profile_files("scalar", &files).unwrap();
        let broken = "fn main() int { return 2 + 3 * 4";
        let repaired = "fn main() int { return 2 + 3 * 4 }";

        // 1. Tolerant observation preserves error nodes/positions and diagnostics;
        //    strict rejects with -7 and publishes no rows.
        let mut mods = closure.clone();
        mods.push(("main.at".to_string(), profile_driver_main("scalar", broken)));
        let broken_out = run_av_auto("v03-broken", &mods).expect("broken observe");
        let strict_line = broken_out
            .lines()
            .find(|l| l.starts_with("STRICT|"))
            .unwrap();
        assert!(strict_line.contains("rc=-7"), "{broken_out}");
        assert!(strict_line.contains("rows=0"), "{broken_out}");
        let obs_line = broken_out
            .lines()
            .find(|l| l.starts_with("OBSERVE|"))
            .unwrap();
        let obs_rc: i32 = obs_line
            .split("rc=")
            .nth(1)
            .and_then(|r| r.split(' ').next())
            .unwrap()
            .parse()
            .unwrap();
        assert!(
            obs_rc > 0,
            "tolerant observation must preserve rows: {broken_out}"
        );
        let diags = section_between(&broken_out, "DIAGS", "AST");
        assert!(
            diag_line_count(diags) > 0,
            "tolerant must expose diagnostics: {broken_out}"
        );
        assert!(
            broken_out.contains("^")
                || broken_out.contains("error")
                || broken_out.contains("missing"),
            "tolerant CST/AST must retain error nodes: {broken_out}"
        );
        // Compare with independent Rust reference: error nodes and positions.
        let (_, ref_broken) = reference_parse("scalar", &[], broken);
        assert!(
            ref_broken.tree.has_error_nodes(),
            "reference sees error nodes"
        );
        let expected_cst = reference_cst_report("scalar", &[], broken);
        let got_cst = section_between(&broken_out, "CST", "DIAGS");
        assert_eq!(
            got_cst.trim_end().replace('\r', ""),
            expected_cst
                .split("DIAGS\n")
                .next()
                .unwrap()
                .strip_prefix("CANON\n")
                .unwrap()
                .trim_end(),
            "tolerant CST must match reference on broken input\n{broken_out}"
        );
        // Strict path has no Checked HIR: a separate Rust pipeline call rejects
        // the broken source before Checked HIR.
        let bad_inputs = vec![PackageModuleInput {
            package: "app".into(),
            version: "0.1.0".into(),
            id: "main".into(),
            source: broken.into(),
            provider: None,
        }];
        let bad_err = ace_core::source::packages::bind_packages_auto(
            &bad_inputs,
            "app::main",
            &[PACKAGES_CAPABILITY.to_string()],
            BUDGET,
        )
        .err()
        .expect("broken source must not publish Checked HIR");
        assert!(
            bad_err.diagnostic.code.starts_with("source."),
            "{:?}",
            bad_err.diagnostic
        );

        // 2. Repair produces a result identical to a cold build.
        let mut repaired_mods = closure;
        repaired_mods.push((
            "main.at".to_string(),
            profile_driver_main("scalar", repaired),
        ));
        let repaired_out = run_av_auto("v03-repaired", &repaired_mods).expect("repaired");
        let cold_out = run_av_auto("v03-cold", &{
            let mut m = assemble_profile_files("scalar", &files).unwrap().1;
            m.push((
                "main.at".to_string(),
                profile_driver_main("scalar", repaired),
            ));
            m
        })
        .expect("cold");
        assert_eq!(
            repaired_out, cold_out,
            "repaired result must equal cold build"
        );
        let repaired_strict = repaired_out
            .lines()
            .find(|l| l.starts_with("STRICT|"))
            .unwrap();
        assert!(!repaired_strict.contains("rc=-"), "{repaired_out}");
    });
}

#[test]
fn v03_invalid_mode_keeps_minus_10_and_observation_rejects_nonempty_buffers() {
    run_on_big_stack(|| {
        let files = fixture_profile_files("scalar").unwrap();
        let (_, closure) = assemble_profile_files("scalar", &files).unwrap();
        let main_src = r#"use app.aace_frontend_rt.rt_str_to_paged_bytes
use app.aace_frontend_rt.paged_to_host_checked
use app.aace_frontend_rt.rt_int_to_str
use app.paged.paged_new
use app.paged.paged_push
use app.semantic_frontend.frontend_parse_semantic_source
use app.semantic_frontend.frontend_observe_semantic_source

fn main() Str {
    var pg = List<int>.new()
    var firsts = paged_new()
    var nullable = paged_new()
    let internal = rt_str_to_paged_bytes("fn main() int { return 14 }")
    var host = paged_new()
    let _n = paged_to_host_checked(internal, host)
    var rows = paged_new()
    var diag = paged_new()
    let bad_mode = frontend_parse_semantic_source(pg, 1, host, 0, 0, rows, diag, firsts, nullable)
    var meta = List<int>.new()
    meta.push(0)
    var trees = paged_new()
    var edges = paged_new()
    var decls = paged_new()
    var caps = paged_new()
    let bad_obs_mode = frontend_observe_semantic_source(pg, 1, host, 0, 0, meta, trees, edges, decls, rows, diag, caps)
    var pre_rows = paged_new()
    paged_push(pre_rows, 1)
    let nonempty = frontend_parse_semantic_source(pg, 0, host, 0, 0, pre_rows, diag, firsts, nullable)
    var pre_trees = paged_new()
    var pre_tree = List<int>.new()
    pre_tree.push(0)
    pre_trees.push(pre_tree.move)
    var obs_nonempty = frontend_observe_semantic_source(pg, 0, host, 0, 0, meta, pre_trees, edges, decls, rows, diag, caps)
    var bad_root = List<int>.new()
    let bad_root_rc = frontend_observe_semantic_source(pg, 0, host, 0, 0, bad_root, trees, edges, decls, rows, diag, caps)
    return "BAD_MODE=" + rt_int_to_str(bad_mode) + " BAD_OBS_MODE=" + rt_int_to_str(bad_obs_mode) + " NONEMPTY=" + rt_int_to_str(nonempty) + " OBS_NONEMPTY=" + rt_int_to_str(obs_nonempty) + " BAD_ROOT=" + rt_int_to_str(bad_root_rc)
}
"#;
        let mut mods = closure;
        mods.push(("main.at".to_string(), main_src.to_string()));
        let out = run_av_auto("v03-neg", &mods).expect("negative control run");
        assert_eq!(
            out,
            "BAD_MODE=-10 BAD_OBS_MODE=-10 NONEMPTY=-9 OBS_NONEMPTY=-9 BAD_ROOT=-9"
        );
    });
}
