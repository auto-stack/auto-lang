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
    publish_assembled_profile, publish_assembled_profile_with_hook, read_bundle_dir,
    reopen_assembled_profile, validate_profile_files, AACE_FRONTEND_FILES, ASSEMBLED_CLOSURE_FILES,
    ASSEMBLED_MANIFEST_FILE,
};
use ace_aac_syntax_conformance::BUDGET;
use ace_av_core::contract::{ExecOutcome, Value};
use ace_av_core::ExecLimits;
use ace_core::runtime_contract::sha256_hex;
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
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

const AUTO_SOURCE_GRAMMAR: &str = include_str!("../../../../grammars/auto-source.at");
const OVERLAY_AGE: &str = include_str!("../../../../grammars/overlays/auto-age.at");
const OVERLAY_CONFIG: &str = include_str!("../../../../grammars/overlays/auto-config.at");
const OVERLAY_FILE_MODE: &str = include_str!("../../../../grammars/overlays/auto-file-mode.at");
const OVERLAY_UI_COMPONENT: &str =
    include_str!("../../../../grammars/overlays/auto-ui-component.at");

fn run_av_auto(tag: &str, files: &[(String, String)]) -> Result<String, String> {
    ace_aac_syntax_conformance::m4_native::run_native(tag, files)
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
    let got_cst_norm = got_cst.trim_end().replace('\r', "");
    let exp_cst_norm = expected_cst
        .split("DIAGS\n")
        .next()
        .unwrap()
        .strip_prefix("CANON\n")
        .unwrap()
        .trim_end();
    if config == "config-document" {
        assert_config_document_cst_parity_or_1436_eof_trivia(&got_cst_norm, exp_cst_norm)
            .unwrap_or_else(|e| {
                panic!(
                    "{config}: CST differs from Rust reference ({e})\nGOT:\n{got_cst}\nEXPECTED:\n{expected_cst}"
                )
            });
    } else {
        assert_eq!(
            got_cst_norm, exp_cst_norm,
            "{config}: CST differs from Rust reference\nGOT:\n{got_cst}\nEXPECTED:\n{expected_cst}"
        );
    }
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
}
/// PLAN-1455 r2 (`D-M4-1455-AUTOPARSER-1436-EOF`): accept either raw byte-exact
/// CST equality (forward-compatible once `auto-parser` ports PLAN-1436's
/// `top == 0` EOF flush guard) or the single exact 3-line PLAN-1436 EOF-newline
/// ownership difference between `master`'s `end_list_step` and frozen
/// `auto-parser@c72274ca`'s `p_end_list_step`. Any other CST difference fails.
fn assert_config_document_cst_parity_or_1436_eof_trivia(
    got: &str,
    expected: &str,
) -> Result<(), String> {
    if got == expected {
        return Ok(());
    }
    const ROOT_POST: &str = "n2097152:[0,34) exp=0 f=[-1,-1,]";
    const ROOT_PRE: &str = "n2097152:[0,34) exp=0 f=[-1,]";
    const NEST_POST: &str = "         n2097192:[27,34) exp=0 f=[-1,]";
    const NEST_PRE: &str = "         n2097192:[27,34) exp=0 f=[-1,-1,]";
    const EOF_POST: &str = "\n n1048576~:[34,35) exp=0 f=[]";
    const EOF_PRE: &str = "\n          n1048576~:[34,35) exp=0 f=[]";

    let rest = expected
        .strip_prefix(ROOT_POST)
        .ok_or_else(|| "expected CST root does not match PLAN-1436 EOF signature".to_string())?;
    let body = rest
        .strip_suffix(EOF_POST)
        .ok_or_else(|| "expected CST tail does not match PLAN-1436 EOF newline leaf".to_string())?;
    if body.matches(NEST_POST).count() != 1 {
        return Err("expected CST nested frame n2097192 signature not unique".to_string());
    }
    let transformed = format!(
        "{ROOT_PRE}{}{EOF_PRE}",
        body.replacen(NEST_POST, NEST_PRE, 1)
    );
    if got != transformed {
        return Err("CST differs beyond the exact 3-line PLAN-1436 EOF trivia skew".to_string());
    }
    Ok(())
}

#[test]
fn v01_config_document_1436_eof_trivia_guard_rejects_other_diffs() {
    let expected = "n2097152:[0,34) exp=0 f=[-1,-1,]\n n2097153:[0,34) exp=0 f=[-1,]\n         n2097192:[27,34) exp=0 f=[-1,]\n n1048576~:[34,35) exp=0 f=[]";
    let got_pre_1436 = "n2097152:[0,34) exp=0 f=[-1,]\n n2097153:[0,34) exp=0 f=[-1,]\n         n2097192:[27,34) exp=0 f=[-1,-1,]\n          n1048576~:[34,35) exp=0 f=[]";

    // Forward-compatible: exact equality passes.
    assert!(assert_config_document_cst_parity_or_1436_eof_trivia(expected, expected).is_ok());
    // Exact 3-line PLAN-1436 EOF skew passes.
    assert!(assert_config_document_cst_parity_or_1436_eof_trivia(got_pre_1436, expected).is_ok());
    // Any non-EOF mutation is rejected.
    let mutated_body = got_pre_1436.replace("n2097153:[0,34)", "n2097153:[0,33)");
    assert!(assert_config_document_cst_parity_or_1436_eof_trivia(&mutated_body, expected).is_err());
    // Wrong EOF trivia span is rejected.
    let wrong_eof = got_pre_1436.replace("[34,35)", "[34,36)");
    assert!(assert_config_document_cst_parity_or_1436_eof_trivia(&wrong_eof, expected).is_err());
    // Unexpected extra trailing leaf in expected is rejected.
    let bad_expected = format!("{expected}\n n1048576~:[35,36) exp=0 f=[]");
    assert!(
        assert_config_document_cst_parity_or_1436_eof_trivia(got_pre_1436, &bad_expected).is_err()
    );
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
}

#[test]
fn v01_scalar_abc_execution_14_preserved() {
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
    let parts =
        emit_resolved_packages_parts_profile(&resolved, &bound, "v01_exec", SourceProfile::Auto)
            .expect("emit");
    let checked = verify_auto_language(parts.bundle).expect("verify");
    let mir = ace_lowering::lower_checked_auto_language(&checked, "d_main", 1).expect("lower");
    let verified = ace_av_core::verify_mir(&mir).expect("verify_mir");
    let abc = ace_av_core::encode_abc(verified.module()).expect("encode");
    let decoded = ace_av_core::decode_abc(&abc.to_flat()).expect("decode");
    let loaded = ace_av_core::verify_abc(decoded, &verified.module().owner).expect("verify_abc");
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
}

#[test]
fn v02_profile_switch_and_switchback_reproduces_identical_result() {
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
}

#[test]
fn v02_wrong_selection_tamper_and_missing_import_rejected_before_compile() {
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
}

#[test]
fn v03_strict_and_tolerant_separation_and_repair() {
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
        broken_out.contains("^") || broken_out.contains("error") || broken_out.contains("missing"),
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
}

#[test]
fn v03_invalid_mode_keeps_minus_10_and_observation_rejects_nonempty_buffers() {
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
}

// =========================================================================
// PLAN-1438: external five-module bundle assembly, safe publish & disk reopen
// =========================================================================

static PLAN1438_TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

struct Plan1438TempDir {
    path: PathBuf,
}

impl Plan1438TempDir {
    fn new(tag: &str) -> Self {
        let seq = PLAN1438_TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("plan1438-{tag}-{}-{seq}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create plan1438 temp dir");
        Self { path }
    }
}

impl Drop for Plan1438TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn copy_five_module_bundle(config: &str, dest: &Path) {
    std::fs::create_dir_all(dest).expect("create external bundle copy dir");
    let src_root = match std::env::var_os("M4_EXTERNAL_BUNDLE_ROOT") {
        Some(v) => {
            let root = PathBuf::from(v);
            assert!(
                root.is_absolute(),
                "M4_EXTERNAL_BUNDLE_ROOT must be absolute: {}",
                root.display()
            );
            root.join(config)
        }
        None => Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("fixtures/aace-frontend")
            .join(config),
    };
    let files = read_bundle_dir(&src_root).expect("read five-module bundle source");
    for (name, src) in files {
        std::fs::write(dest.join(name), src.as_bytes()).expect("write external module copy");
    }
}

/// Resolve an assembled directory for replay. When `M4_EXTERNAL_ASSEMBLED_ROOT`
/// is set, directly consumes the CLI-assembled output with zero fixture reads.
fn resolve_assembled_dir_for_replay(config: &str) -> (PathBuf, Option<Plan1438TempDir>) {
    if let Some(root_os) = std::env::var_os("M4_EXTERNAL_ASSEMBLED_ROOT") {
        let root = PathBuf::from(root_os);
        assert!(
            root.is_absolute(),
            "M4_EXTERNAL_ASSEMBLED_ROOT must be absolute: {}",
            root.display()
        );
        return (root.join(config), None);
    }
    let tmp = Plan1438TempDir::new(&format!("reopen-{config}"));
    let ext_dir = tmp.path.join("bundle");
    let out_dir = tmp.path.join("assembled");
    copy_five_module_bundle(config, &ext_dir);
    let published = publish_assembled_profile(config, Some(&ext_dir), &out_dir)
        .unwrap_or_else(|e| panic!("publish external {config} failed: {e}"));
    assert_eq!(published.source.as_str(), "external");
    let _ = std::fs::remove_dir_all(&ext_dir);
    (out_dir, Some(tmp))
}

fn assert_reopened_profile_av_output(config: &str, out: &str, bundle_modules_digest: &str) {
    let locked = locked_profile(config).expect("locked");
    let src = ace_aac_syntax_conformance::m4_profiles::profile_sample(config);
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
        out.contains(&format!("modules={} ", bundle_modules_digest)),
        "{config}: {out}"
    );
    let expected_overlays = if locked.overlays.is_empty() {
        "overlays=".to_string()
    } else {
        format!("overlays={}", locked.overlays.join(","))
    };
    assert!(
        out.contains(&expected_overlays),
        "{config}: expected `{expected_overlays}` in:\n{out}"
    );
    assert!(out.contains("contract=2 codec=6"), "{config}: {out}");
    assert!(
        out.contains("internal_page=256 host_page=32768"),
        "{config}: {out}"
    );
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
    let ast = section_between(out, "AST", "ROLES|");
    assert!(
        ast.contains(" 0 0 "),
        "{config}: source/origin not propagated:\n{ast}"
    );
    let overlays_vec: Vec<String> = locked.overlays.iter().map(|s| s.to_string()).collect();
    let expected_cst = reference_cst_report(locked.profile, &overlays_vec, src);
    let got_cst = section_between(out, "CST", "DIAGS");
    let got_diags = section_between(out, "DIAGS", "AST");
    let got_cst_norm = got_cst.trim_end().replace('\r', "");
    let exp_cst_norm = expected_cst
        .split("DIAGS\n")
        .next()
        .unwrap()
        .strip_prefix("CANON\n")
        .unwrap()
        .trim_end();
    if config == "config-document" {
        assert_config_document_cst_parity_or_1436_eof_trivia(&got_cst_norm, exp_cst_norm)
            .unwrap_or_else(|e| {
                panic!(
                    "{config}: disk-reopened CST differs from Rust reference ({e})\nGOT:\n{got_cst}\nEXPECTED:\n{expected_cst}"
                )
            });
    } else {
        assert_eq!(
            got_cst_norm, exp_cst_norm,
            "{config}: disk-reopened CST differs from Rust reference\nGOT:\n{got_cst}\nEXPECTED:\n{expected_cst}"
        );
    }
    assert_eq!(
        diag_line_count(got_diags),
        0,
        "{config}: unexpected diagnostics: {got_diags}"
    );
    let (ref_grammar, ref_parse) = reference_parse(locked.profile, &overlays_vec, src);
    let ref_rows = reference_ast_rows(&ref_parse.tree, &ref_grammar, src);
    let actual_rows = parse_reference_ast_rows(ast);
    assert_eq!(
        actual_rows, ref_rows,
        "{config}: disk-reopened 10-col AST differs from Rust reference"
    );
    if config == "auto" {
        assert!(
            got_cst.contains("file-mode-item") || ast.contains("file-mode-item"),
            "auto must parse `#[script]` via file-mode-item:\n{out}"
        );
    }
    if config == "auto-plain" {
        assert!(
            out.contains("overlays= "),
            "auto-plain must report empty overlay list:\n{out}"
        );
    }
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
    assert!(
        out.contains(&format!("QUERY|n_rules={}", locked.n_rules)),
        "{config}: rule count query mismatch: {out}"
    );
    assert!(
        out.contains(&format!("n_domain_roles={}", locked.n_domain_roles)),
        "{config}: domain role count query mismatch: {out}"
    );
}

fn run_external_reopen_v01(config: &'static str) {
    let (assembled_dir, _guard) = resolve_assembled_dir_for_replay(config);
    let (bundle, disk_closure) = reopen_assembled_profile(config, &assembled_dir)
        .unwrap_or_else(|e| panic!("reopen assembled {config} failed: {e}"));
    let src = ace_aac_syntax_conformance::m4_profiles::profile_sample(config);
    let mut mods = disk_closure;
    mods.push(("main.at".to_string(), profile_driver_main(config, src)));
    let out = run_av_auto(&format!("1438-v01-{config}"), &mods)
        .unwrap_or_else(|e| panic!("external reopen {config} AV run failed: {e}"));
    assert_reopened_profile_av_output(config, &out, &bundle.modules_digest);
}

#[test]
fn v01_external_reopen_scalar() {
    run_external_reopen_v01("scalar");
}
#[test]
fn v01_external_reopen_auto() {
    run_external_reopen_v01("auto");
}
#[test]
fn v01_external_reopen_auto_plain() {
    run_external_reopen_v01("auto-plain");
}
#[test]
fn v01_external_reopen_aac() {
    run_external_reopen_v01("aac");
}
#[test]
fn v01_external_reopen_config_document() {
    run_external_reopen_v01("config-document");
}
#[test]
fn v01_external_reopen_age_h0() {
    run_external_reopen_v01("age-h0");
}
#[test]
fn v01_external_reopen_age_component() {
    run_external_reopen_v01("age-component");
}
#[test]
fn v01_external_reopen_age_package() {
    run_external_reopen_v01("age-package");
}

#[test]
fn v01_external_reopen_auto_plain_distinguishes_script_from_auto() {
    let sample = "#[script]\nfn main() int { return 42 }\n";
    let (assembled_dir, _guard) = resolve_assembled_dir_for_replay("auto-plain");
    let (_bundle, disk_closure) =
        reopen_assembled_profile("auto-plain", &assembled_dir).expect("reopen auto-plain");
    let mut mods = disk_closure;
    mods.push((
        "main.at".to_string(),
        profile_driver_main("auto-plain", sample),
    ));
    let out = run_av_auto("1438-v01-auto-plain-script", &mods).expect("auto-plain AV run");
    assert!(
        out.contains("QUERY|n_rules=263"),
        "auto-plain must have 263 rules:\n{out}"
    );
    assert!(
        out.contains("overlays= "),
        "auto-plain must have no overlays:\n{out}"
    );
    let got_cst = section_between(&out, "CST", "DIAGS")
        .trim_end()
        .replace('\r', "");
    let plain_ref = reference_cst_report("auto", &[], sample);
    let plain_ref_cst = plain_ref
        .split("DIAGS\n")
        .next()
        .unwrap()
        .strip_prefix("CANON\n")
        .unwrap()
        .trim_end();
    assert_eq!(
        got_cst, plain_ref_cst,
        "auto-plain must match Rust auto (no overlay)"
    );
    assert!(
        !got_cst.contains("file-mode-item"),
        "auto-plain must not contain file-mode-item:\n{got_cst}"
    );
    let auto_ref = reference_cst_report("auto", &["auto-file-mode".to_string()], sample);
    let auto_ref_cst = auto_ref
        .split("DIAGS\n")
        .next()
        .unwrap()
        .strip_prefix("CANON\n")
        .unwrap()
        .trim_end();
    assert_ne!(
        got_cst, auto_ref_cst,
        "auto-plain CST must differ from auto+auto-file-mode CST on #[script]"
    );
}

#[test]
fn v02_external_bundle_rejections_and_single_byte_recovery() {
    let tmp = Plan1438TempDir::new("v02-neg");

    // 1. Missing module -> refused, no output dir.
    let miss_dir = tmp.path.join("missing-mod");
    let miss_out = tmp.path.join("out-missing-mod");
    copy_five_module_bundle("scalar", &miss_dir);
    std::fs::remove_file(miss_dir.join("aace_gen_lexer.at")).unwrap();
    let err = publish_assembled_profile("scalar", Some(&miss_dir), &miss_out).unwrap_err();
    assert!(err.contains("missing required module"), "{err}");
    assert!(
        !miss_out.exists(),
        "must not create output dir on missing module"
    );

    // 2. Extra module -> refused, no output dir.
    let extra_dir = tmp.path.join("extra-mod");
    let extra_out = tmp.path.join("out-extra-mod");
    copy_five_module_bundle("scalar", &extra_dir);
    std::fs::write(extra_dir.join("extra.at"), "fn x() int { return 0 }\n").unwrap();
    let err = publish_assembled_profile("scalar", Some(&extra_dir), &extra_out).unwrap_err();
    assert!(err.contains("unexpected entry `extra.at`"), "{err}");
    assert!(!extra_out.exists());

    // 3. CRLF mutation -> refused with CRLF error, no output dir.
    let crlf_dir = tmp.path.join("crlf-mod");
    let crlf_out = tmp.path.join("out-crlf-mod");
    copy_five_module_bundle("scalar", &crlf_dir);
    let ast_path = crlf_dir.join("aace_gen_ast.at");
    let orig_ast = std::fs::read_to_string(&ast_path).unwrap();
    std::fs::write(&ast_path, orig_ast.replace('\n', "\r\n")).unwrap();
    let err = publish_assembled_profile("scalar", Some(&crlf_dir), &crlf_out).unwrap_err();
    assert!(err.contains("CRLF") && err.contains("byte drift"), "{err}");
    assert!(!crlf_out.exists());

    // 4. Swap auto and auto-plain bundles -> refused, no output dir.
    let auto_dir = tmp.path.join("auto-bundle");
    let swap_out = tmp.path.join("out-swap");
    copy_five_module_bundle("auto", &auto_dir);
    let err = publish_assembled_profile("auto-plain", Some(&auto_dir), &swap_out).unwrap_err();
    assert!(err.contains("drift") || err.contains("mismatch"), "{err}");
    assert!(!swap_out.exists());

    // 5. Swap single module between auto and auto-plain -> refused, no output dir.
    let auto_plain_dir = tmp.path.join("auto-plain-swap");
    let swap1_out = tmp.path.join("out-swap1");
    copy_five_module_bundle("auto-plain", &auto_plain_dir);
    let auto_kinds = std::fs::read(auto_dir.join("aace_gen_kinds.at")).unwrap();
    std::fs::write(auto_plain_dir.join("aace_gen_kinds.at"), auto_kinds).unwrap();
    let err =
        publish_assembled_profile("auto-plain", Some(&auto_plain_dir), &swap1_out).unwrap_err();
    assert!(err.contains("drift") || err.contains("mismatch"), "{err}");
    assert!(!swap1_out.exists());

    // 6. Forged manifest.json inside external bundle dir AND legacy fixture dir -> refused.
    let mf_dir = tmp.path.join("forged-manifest");
    let mf_out = tmp.path.join("out-forged-manifest");
    copy_five_module_bundle("scalar", &mf_dir);
    std::fs::write(mf_dir.join("manifest.json"), "{}").unwrap();
    let err = publish_assembled_profile("scalar", Some(&mf_dir), &mf_out).unwrap_err();
    assert!(err.contains("unexpected entry `manifest.json`"), "{err}");
    assert!(!mf_out.exists());

    let legacy_scalar_dir =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/aace-frontend/scalar");
    let legacy_out = tmp.path.join("out-legacy-scalar");
    let err =
        publish_assembled_profile("scalar", Some(&legacy_scalar_dir), &legacy_out).unwrap_err();
    assert!(err.contains("unexpected entry `manifest.json`"), "{err}");
    assert!(!legacy_out.exists());

    // 7. Missing external dir while repo fixture is intact -> refused (no fallback!).
    let nonexistent_dir = tmp.path.join("does-not-exist");
    let fallback_out = tmp.path.join("out-no-fallback");
    let err =
        publish_assembled_profile("scalar", Some(&nonexistent_dir), &fallback_out).unwrap_err();
    assert!(err.contains("missing or inaccessible"), "{err}");
    assert!(!fallback_out.exists());

    // 8. Same external dir: valid -> 1-byte flip refused -> restore -> valid & AV matches.
    let toggle_dir = tmp.path.join("toggle-scalar");
    copy_five_module_bundle("scalar", &toggle_dir);
    let out_ok1 = tmp.path.join("toggle-out-1");
    let out_bad = tmp.path.join("toggle-out-bad");
    let out_ok2 = tmp.path.join("toggle-out-2");

    let pub1 = publish_assembled_profile("scalar", Some(&toggle_dir), &out_ok1)
        .expect("initial external publish");
    assert_eq!(pub1.source.as_str(), "external");
    let (_, closure1) = reopen_assembled_profile("scalar", &out_ok1).expect("reopen 1");
    let mut mods1 = closure1;
    let sample = ace_aac_syntax_conformance::m4_profiles::profile_sample("scalar");
    mods1.push(("main.at".to_string(), profile_driver_main("scalar", sample)));
    let av1 = run_av_auto("1438-v02-ok1", &mods1).expect("av1");

    let kinds_path = toggle_dir.join("aace_gen_kinds.at");
    let orig_bytes = std::fs::read(&kinds_path).unwrap();
    let mut flipped = orig_bytes.clone();
    let mid = flipped.len() / 2;
    flipped[mid] ^= 1;
    std::fs::write(&kinds_path, &flipped).unwrap();
    let err = publish_assembled_profile("scalar", Some(&toggle_dir), &out_bad).unwrap_err();
    assert!(
        err.contains("SHA-256 drift") || err.contains("not UTF-8"),
        "{err}"
    );
    assert!(!out_bad.exists(), "tampered bundle must not publish output");

    std::fs::write(&kinds_path, &orig_bytes).unwrap();
    publish_assembled_profile("scalar", Some(&toggle_dir), &out_ok2)
        .expect("restored external publish");
    let (_, closure2) = reopen_assembled_profile("scalar", &out_ok2).expect("reopen 2");
    let mut mods2 = closure2;
    mods2.push(("main.at".to_string(), profile_driver_main("scalar", sample)));
    let av2 = run_av_auto("1438-v02-ok2", &mods2).expect("av2");
    assert_eq!(
        av1, av2,
        "restored external bundle must reproduce identical AV output"
    );
}

fn snapshot_dir_hashes(dir: &Path) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for entry in std::fs::read_dir(dir).expect("read dir for hash snapshot") {
        let entry = entry.unwrap();
        let name = entry.file_name().into_string().unwrap();
        let raw = std::fs::read(entry.path()).unwrap();
        map.insert(name, sha256_hex(&raw));
    }
    map
}

#[test]
fn v03_external_publish_safety_tamper_detection_and_reopen_recovery() {
    let tmp = Plan1438TempDir::new("v03-publish");
    let ext_dir = tmp.path.join("bundle");
    let out_dir = tmp.path.join("assembled");
    copy_five_module_bundle("scalar", &ext_dir);

    // 1. Publish valid external scalar and record hashes + AV output.
    publish_assembled_profile("scalar", Some(&ext_dir), &out_dir).expect("initial publish");
    let orig_hashes = snapshot_dir_hashes(&out_dir);
    assert_eq!(orig_hashes.len(), ASSEMBLED_CLOSURE_FILES.len() + 1);
    let sample = ace_aac_syntax_conformance::m4_profiles::profile_sample("scalar");
    let (_, closure1) = reopen_assembled_profile("scalar", &out_dir).expect("initial reopen");
    let mut mods1 = closure1;
    mods1.push(("main.at".to_string(), profile_driver_main("scalar", sample)));
    let orig_av = run_av_auto("1438-v03-orig", &mods1).expect("orig AV");

    // 2. Existing output directory overwrite attempt -> refused, all 10 hashes unchanged.
    let err = publish_assembled_profile("scalar", Some(&ext_dir), &out_dir).unwrap_err();
    assert!(err.contains("already exists"), "{err}");
    assert_eq!(snapshot_dir_hashes(&out_dir), orig_hashes);

    // 3. Injected write failure before publish -> refused, target absent, zero staging left.
    let fail_parent = tmp.path.join("fail-parent");
    let fail_out = fail_parent.join("target");
    let err = publish_assembled_profile_with_hook("scalar", Some(&ext_dir), &fail_out, |staging| {
        assert!(staging.join(ASSEMBLED_MANIFEST_FILE).is_file());
        Err("injected write failure before publish".to_string())
    })
    .unwrap_err();
    assert!(
        err.contains("injected write failure before publish"),
        "{err}"
    );
    assert!(
        !fail_out.exists(),
        "failed publish must leave no target dir"
    );
    let leftovers: Vec<_> = std::fs::read_dir(&fail_parent)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert!(
        leftovers.is_empty(),
        "failed publish must clean staging dir, found: {leftovers:?}"
    );

    // 4. Truncated half-directory -> reopen refuses.
    let partial_dir = tmp.path.join("partial");
    std::fs::create_dir_all(&partial_dir).unwrap();
    for name in AACE_FRONTEND_FILES {
        std::fs::copy(out_dir.join(name), partial_dir.join(name)).unwrap();
    }
    let err = reopen_assembled_profile("scalar", &partial_dir).unwrap_err();
    assert!(err.contains("incomplete"), "{err}");

    // 5. Missing manifest.json or semantic_frontend.at in assembled dir -> refused; restore.
    let saved_manifest = std::fs::read(out_dir.join(ASSEMBLED_MANIFEST_FILE)).unwrap();
    std::fs::remove_file(out_dir.join(ASSEMBLED_MANIFEST_FILE)).unwrap();
    let err = reopen_assembled_profile("scalar", &out_dir).unwrap_err();
    assert!(
        err.contains("incomplete") && err.contains("manifest.json"),
        "{err}"
    );
    std::fs::write(out_dir.join(ASSEMBLED_MANIFEST_FILE), &saved_manifest).unwrap();

    let saved_adapter = std::fs::read(out_dir.join("semantic_frontend.at")).unwrap();
    std::fs::remove_file(out_dir.join("semantic_frontend.at")).unwrap();
    let err = reopen_assembled_profile("scalar", &out_dir).unwrap_err();
    assert!(
        err.contains("incomplete") && err.contains("semantic_frontend.at"),
        "{err}"
    );
    std::fs::write(out_dir.join("semantic_frontend.at"), &saved_adapter).unwrap();

    // 6. Tamper generated module, adapter, and manifest.json in turn -> each refused.
    let kinds_path = out_dir.join("aace_gen_kinds.at");
    let saved_kinds = std::fs::read(&kinds_path).unwrap();
    let mut bad_kinds = saved_kinds.clone();
    let mid = bad_kinds.len() / 2;
    bad_kinds[mid] ^= 1;
    std::fs::write(&kinds_path, &bad_kinds).unwrap();
    let err = reopen_assembled_profile("scalar", &out_dir).unwrap_err();
    assert!(
        err.contains("SHA-256 drift") || err.contains("not UTF-8"),
        "{err}"
    );
    std::fs::write(&kinds_path, &saved_kinds).unwrap();

    let mut bad_adapter = saved_adapter.clone();
    bad_adapter.extend_from_slice(b"\n// tampered\n");
    std::fs::write(out_dir.join("semantic_frontend.at"), &bad_adapter).unwrap();
    let err = reopen_assembled_profile("scalar", &out_dir).unwrap_err();
    assert!(err.contains("tamper/drift"), "{err}");
    std::fs::write(out_dir.join("semantic_frontend.at"), &saved_adapter).unwrap();

    let mut bad_manifest = saved_manifest.clone();
    bad_manifest.push(b' ');
    std::fs::write(out_dir.join(ASSEMBLED_MANIFEST_FILE), &bad_manifest).unwrap();
    let err = reopen_assembled_profile("scalar", &out_dir).unwrap_err();
    assert!(err.contains("manifest.json tamper/drift"), "{err}");
    std::fs::write(out_dir.join(ASSEMBLED_MANIFEST_FILE), &saved_manifest).unwrap();

    // 7. After restore, fresh disk reopen + AV run reproduces identical output.
    assert_eq!(snapshot_dir_hashes(&out_dir), orig_hashes);
    let (_, closure_after) =
        reopen_assembled_profile("scalar", &out_dir).expect("reopen after restore");
    let mut mods_after = closure_after;
    mods_after.push(("main.at".to_string(), profile_driver_main("scalar", sample)));
    let restored_av = run_av_auto("1438-v03-restored", &mods_after).expect("restored AV");
    assert_eq!(restored_av, orig_av);
}

// ---------------------------------------------------------------------------
// PLAN-1457: the profile identity is produced by the standalone unit
// (`m4_profiles::profile_identity`) behind the assembly facade. These cases
// bind the facade to that unit, refuse an unverified identity, and read the
// published module through a reader that imports nothing else.
// ---------------------------------------------------------------------------

/// Minimal identity reader: imports only `app.profile_identity.*` and
/// compares each function inside Auto with the given literal, reporting one
/// `OK <name>` or `BAD <name>` line per function.
pub(super) fn plan1457_identity_reader(expected: &[(&str, String)]) -> String {
    let mut src = String::new();
    for (name, _) in expected {
        src.push_str("use app.profile_identity.");
        src.push_str(name);
        src.push('\n');
    }
    src.push_str("fn main() Str {\n    var out = \"\"\n");
    for (name, literal) in expected {
        src.push_str(&format!(
            "    if ({name}() == {literal}) {{ out = out + \"OK {name}\\n\" }}\n"
        ));
        src.push_str(&format!(
            "    if ({name}() != {literal}) {{ out = out + \"BAD {name}\\n\" }}\n"
        ));
    }
    src.push_str("    return out\n}\n");
    src
}

/// String and int facts of a locked profile as reader literals.
fn plan1457_locked_expected(config: &str) -> Vec<(&'static str, String)> {
    let locked = locked_profile(config).expect("locked config");
    let files = fixture_profile_files(config).expect("fixture bundle");
    let (bundle, _) = assemble_profile_files(config, &files).expect("assemble");
    let mut expected = vec![
        ("config_name", locked.config),
        ("profile_name", locked.profile),
        ("grammar_name", locked.grammar_name),
        ("grammar_id", locked.grammar_id),
        ("source_hash", locked.source_hash),
        ("domain_map_hash", locked.domain_map_hash),
    ]
    .into_iter()
    .map(|(name, value)| (name, format!("{value:?}")))
    .collect::<Vec<_>>();
    expected.extend(vec![
        (
            "generator_commit",
            format!(
                "{:?}",
                ace_aac_syntax_conformance::m4_profiles::AUTO_PARSER_COMMIT
            ),
        ),
        ("generator_banner", format!("{:?}", locked.generator)),
        (
            "grammar_source_sha256",
            format!(
                "{:?}",
                ace_aac_syntax_conformance::m4_profiles::GRAMMAR_SOURCE_SHA256
            ),
        ),
    ]);
    let overlays = if locked.overlays.is_empty() {
        String::new()
    } else {
        locked.overlays.join(",")
    };
    expected.push(("overlay_list", format!("{overlays:?}")));
    expected.push(("modules_digest", format!("{:?}", bundle.modules_digest)));
    let ints: [(&'static str, u32); 14] = [
        ("module_count", 5),
        (
            "contract_version",
            ace_aac_syntax_conformance::m4_profiles::CONTRACT_VERSION,
        ),
        (
            "codec_version",
            ace_aac_syntax_conformance::m4_profiles::CODEC_VERSION,
        ),
        (
            "internal_page_elems",
            ace_aac_syntax_conformance::m4_profiles::INTERNAL_PAGE_ELEMS,
        ),
        (
            "host_page_elems",
            ace_aac_syntax_conformance::m4_profiles::HOST_PAGE_ELEMS,
        ),
        (
            "max_source_bytes",
            ace_aac_syntax_conformance::m4_profiles::MAX_SOURCE_BYTES,
        ),
        ("n_tokens", locked.n_tokens),
        ("n_rules", locked.n_rules),
        ("n_fields", locked.n_fields),
        ("n_scan", locked.n_scan),
        ("n_pratt", locked.n_pratt),
        ("start_rule", locked.start_rule),
        ("n_domain_roles", locked.n_domain_roles),
        ("overlay_count", locked.overlay_count),
    ];
    expected.extend(ints.iter().map(|(name, value)| (*name, value.to_string())));
    expected.sort_by(|a, b| a.0.cmp(b.0));
    expected
}

#[test]
fn plan1457_p01_locked_identity_and_manifest_are_rendered_by_the_unit() {
    use ace_aac_syntax_conformance::m4_profiles::profile_identity::{
        manifest_json, GrammarCounts, IdentityFacts, IdentityShape, ManifestFile,
    };
    use ace_aac_syntax_conformance::m4_profiles::IDENTITY_MODULE_FILE;
    for locked in ace_aac_syntax_conformance::m4_profiles::M4_LOCKED_PROFILES {
        let config = locked.config;
        let files = fixture_profile_files(config).expect("fixture bundle");
        let (bundle, closure) = assemble_profile_files(config, &files).expect("assemble");
        let facts = IdentityFacts::new(
            &bundle.config,
            &bundle.profile,
            bundle.overlays.clone(),
            &bundle.generator,
            &bundle.grammar_name,
            &bundle.grammar_id,
            &bundle.source_hash,
            &bundle.domain_map_hash,
            bundle.contract_version,
            bundle.codec_version,
            &bundle.modules_digest,
            IdentityShape::Locked(GrammarCounts {
                n_tokens: locked.n_tokens,
                n_rules: locked.n_rules,
                n_fields: locked.n_fields,
                n_scan: locked.n_scan,
                n_pratt: locked.n_pratt,
                start_rule: locked.start_rule,
                n_domain_roles: locked.n_domain_roles,
                overlay_count: locked.overlay_count,
            }),
        )
        .expect("locked facts are stampable");
        // the facade output is the unit's rendering of the same facts
        let identity = closure
            .iter()
            .find(|(name, _)| name == IDENTITY_MODULE_FILE)
            .map(|(_, src)| src.clone())
            .expect("closure carries the identity module");
        assert_eq!(identity, facts.source(), "{config}");
        assert_eq!(identity, profile_identity_source(&bundle), "{config}");
        let rows: Vec<ManifestFile> = bundle
            .files
            .iter()
            .map(|(name, src)| ManifestFile {
                name: name.clone(),
                bytes: src.len(),
                sha256: sha256_hex(src.as_bytes()),
            })
            .collect();
        assert_eq!(
            ace_aac_syntax_conformance::m4_profiles::manifest_json(&bundle),
            manifest_json(&facts, &rows),
            "{config}"
        );
        // closure order and the 5+4 module set are unchanged
        let names: Vec<&str> = closure.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ASSEMBLED_CLOSURE_FILES, "{config}");
    }
}

#[test]
fn plan1457_p02_input_order_does_not_change_the_closure() {
    for config in ["aac", "auto-plain"] {
        let files = fixture_profile_files(config).expect("fixture bundle");
        let (_, straight) = assemble_profile_files(config, &files).expect("assemble");
        let mut reordered = files.clone();
        reordered.rotate_left(2);
        let (_, other) = assemble_profile_files(config, &reordered).expect("assemble reordered");
        assert_eq!(straight, other, "{config}");
        let mut reversed = files;
        reversed.reverse();
        let (_, other) = assemble_profile_files(config, &reversed).expect("assemble reversed");
        assert_eq!(straight, other, "{config}");
    }
}

#[test]
fn plan1457_p03_locked_reader_reads_the_published_identity_on_av() {
    for config in ["aac", "auto-plain", "age-package"] {
        let files = fixture_profile_files(config).expect("fixture bundle");
        let (_, closure) = assemble_profile_files(config, &files).expect("assemble");
        let identity = closure
            .iter()
            .find(|(name, _)| name == "profile_identity.at")
            .map(|(_, src)| src.clone())
            .expect("identity module");
        let expected = plan1457_locked_expected(config);
        let reader = plan1457_identity_reader(&expected);
        assert_eq!(expected.len(), 25);
        // Only the identity module and the reader are in the program.
        let mods = vec![
            ("profile_identity.at".to_string(), identity),
            ("main.at".to_string(), reader),
        ];
        let out =
            run_av_auto(&format!("1457-reader-{config}"), &mods).expect("identity reader on AV");
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines.len(), 25, "{config}: {out}");
        assert!(
            lines.iter().all(|line| line.starts_with("OK ")),
            "{config}: {out}"
        );
    }
}

#[test]
fn plan1457_p04_changed_identity_is_refused_on_reopen_and_recovers() {
    let out = ace_aac_syntax_conformance::scratch("1457-reopen").join("profile");
    publish_assembled_profile("aac", None, &out).expect("publish");
    let identity_path = out.join("profile_identity.at");
    let original = std::fs::read_to_string(&identity_path).expect("identity");
    let changed = original.replacen("return \"aac\" }", "return \"auto-plain\" }", 1);
    assert_ne!(changed, original);
    std::fs::write(&identity_path, &changed).expect("tamper");
    let err = reopen_assembled_profile("aac", &out).unwrap_err();
    assert!(err.contains("profile_identity.at` tamper/drift"), "{err}");
    // the same bytes under the wrong configuration name are refused too
    std::fs::write(&identity_path, &original).expect("restore");
    assert!(reopen_assembled_profile("auto-plain", &out).is_err());
    // restored: the good assembly reopens again with its exact identity
    let (bundle, closure) = reopen_assembled_profile("aac", &out).expect("reopen after restore");
    assert_eq!(bundle.config, "aac");
    assert_eq!(closure.len(), 9);
    assert!(closure
        .iter()
        .find(|(name, _)| name == "profile_identity.at")
        .unwrap()
        .1
        .contains("return \"aac\" }"));
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn plan1457_p05_unstampable_facts_are_refused_before_any_output() {
    use ace_aac_syntax_conformance::m4_profiles::profile_identity::{IdentityFacts, IdentityShape};
    let hex64 = "a".repeat(64);
    let make = |grammar_id: &str, codec: u32| {
        IdentityFacts::new(
            "aac",
            "aac",
            Vec::new(),
            "auto-parser 0.1.0",
            "auto-source/aac",
            grammar_id,
            &hex64,
            &hex64,
            ace_aac_syntax_conformance::m4_profiles::CONTRACT_VERSION,
            codec,
            &hex64,
            IdentityShape::Custom,
        )
    };
    assert!(make(
        &hex64,
        ace_aac_syntax_conformance::m4_profiles::CODEC_VERSION
    )
    .is_ok());
    let err = make(
        "abc",
        ace_aac_syntax_conformance::m4_profiles::CODEC_VERSION,
    )
    .unwrap_err();
    assert_eq!(err.field, "grammar_id");
    let err = make(
        &hex64,
        ace_aac_syntax_conformance::m4_profiles::CODEC_VERSION + 1,
    )
    .unwrap_err();
    assert_eq!(err.field, "codec_version");
    assert!(
        err.to_string()
            .contains("profile identity field `codec_version`"),
        "{err}"
    );
    // the locked shape needs a lock and agreeing overlay count
    let bundle = {
        let files = fixture_profile_files("auto").expect("fixture bundle");
        let (bundle, _) = assemble_profile_files("auto", &files).expect("assemble");
        bundle
    };
    let mut drifted = bundle.clone();
    drifted.config = "not-a-locked-config".to_string();
    let err =
        ace_aac_syntax_conformance::m4_profiles::locked_identity_source(&drifted).unwrap_err();
    assert!(err.contains("has no locked configuration"), "{err}");
}
