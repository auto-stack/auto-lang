//! PLAN-1452: shared preparation identities and drivers for the generated
//! frontend seven-family replay.
//!
//! The daily tests consume pre-prepared ABC unit bundles (see
//! `examples/m4-generated-replay.rs`); they never compile an Auto closure.
//! Every closure and driver source lives here so a prepared bundle can be
//! bound back to the exact source identity the test expects.

use crate::m4_profiles::{assemble_profile_files, fixture_profile_files, locked_profile};
use crate::{hir_schema_source, platform_signatures_source, syntax_av_modules};

/// The prepared generated-frontend bundle contains both the syntax
/// observation and the shared binding/typecheck/HIR/ABC pipeline.
pub fn generated_closure_sources(config: &str) -> Result<Vec<(String, String)>, String> {
    let files = fixture_profile_files(config)?;
    let (_bundle, mut mods) = assemble_profile_files(config, &files)?;
    mods.push((
        "atom_data.at".to_string(),
        include_str!("../../../aac/support/atom_data.at").to_string(),
    ));
    mods.push((
        "core_index.at".to_string(),
        include_str!("../../../aac/support/core_index.at").to_string(),
    ));
    mods.push((
        "digest.at".to_string(),
        include_str!("../../../aac/support/digest.at").to_string(),
    ));
    mods.push((
        "binding.at".to_string(),
        include_str!("../../../aac/semantics/binding.at").to_string(),
    ));
    mods.push((
        "choices.at".to_string(),
        include_str!("../../../aac/semantics/choices.at").to_string(),
    ));
    mods.push((
        "float_literal.at".to_string(),
        include_str!("../../../aac/semantics/float_literal.at").to_string(),
    ));
    mods.push((
        "foreign_contract.at".to_string(),
        include_str!("../../../aac/semantics/foreign_contract.at").to_string(),
    ));
    mods.push((
        "foreign_json.at".to_string(),
        include_str!("../../../aac/semantics/foreign_json.at").to_string(),
    ));
    mods.push((
        "initializers.at".to_string(),
        include_str!("../../../aac/semantics/initializers.at").to_string(),
    ));
    mods.push((
        "domains.at".to_string(),
        include_str!("../../../aac/semantics/domains/domains.at").to_string(),
    ));
    mods.push((
        "checked_event.at".to_string(),
        include_str!("../../../aac/hir/checked_event.at").to_string(),
    ));
    mods.push((
        "nominal_layout.at".to_string(),
        include_str!("../../../aac/semantics/nominal_layout.at").to_string(),
    ));
    mods.push((
        "numeric_literal.at".to_string(),
        include_str!("../../../aac/semantics/numeric_literal.at").to_string(),
    ));
    mods.push((
        "patterns.at".to_string(),
        include_str!("../../../aac/semantics/patterns.at").to_string(),
    ));
    mods.push((
        "specs.at".to_string(),
        include_str!("../../../aac/semantics/specs.at").to_string(),
    ));
    mods.push((
        "typecheck.at".to_string(),
        include_str!("../../../aac/semantics/typecheck.at").to_string(),
    ));
    mods.push((
        "types.at".to_string(),
        include_str!("../../../aac/semantics/types.at").to_string(),
    ));
    mods.push((
        "core_atom_bound.at".to_string(),
        include_str!("../../../aac/hir/core_atom_bound.at").to_string(),
    ));
    mods.push((
        "core_globals.at".to_string(),
        include_str!("../../../aac/hir/core_globals.at").to_string(),
    ));
    mods.push((
        "core_hir.at".to_string(),
        include_str!("../../../aac/hir/core_hir.at").to_string(),
    ));
    mods.push((
        "core_ops.at".to_string(),
        include_str!("../../../aac/hir/core_ops.at").to_string(),
    ));
    mods.push((
        "core_records.at".to_string(),
        include_str!("../../../aac/hir/core_records.at").to_string(),
    ));
    mods.push((
        "base_abc.at".to_string(),
        include_str!("../../../aac/mir/base_abc.at").to_string(),
    ));
    mods.push((
        "base_ir.at".to_string(),
        include_str!("../../../aac/mir/base_ir.at").to_string(),
    ));
    mods.push((
        "lower_base.at".to_string(),
        include_str!("../../../aac/mir/lower_base.at").to_string(),
    ));
    mods.push((
        "verify_base.at".to_string(),
        include_str!("../../../aac/mir/verify_base.at").to_string(),
    ));
    mods.push(("hir_schema_data.at".to_string(), hir_schema_source()));
    mods.push(("platform_data.at".to_string(), platform_signatures_source()));
    mods.push(("main.at".to_string(), GENERATED_DRIVER_SOURCE.to_string()));
    for (name, _) in &mods {
        if name.starts_with("syntax_") || name == "source_ast.at" {
            return Err(format!(
                "handwritten frontend module forbidden in generated closure: {name}"
            ));
        }
    }
    Ok(mods)
}

/// Generated-frontend observation + shared semantic pipeline driver. Inputs
/// come from the process environment so the compiled snapshot is reused for
/// every sample.
pub const GENERATED_DRIVER_SOURCE: &str = r#"use app.paged.paged_new
use app.paged.paged_get
use app.paged.paged_len
use app.paged.paged_set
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
use app.profile_identity.n_rules as locked_rules
use app.profile_identity.n_tokens as locked_tokens
use app.profile_identity.n_fields as locked_fields
use app.profile_identity.n_domain_roles as locked_roles
use app.aace_frontend_rt.rt_str_to_paged_bytes
use app.aace_frontend_rt.paged_to_host_checked
use app.aace_frontend_rt.rt_int_to_str
use app.semantic_frontend.frontend_id
use app.semantic_frontend.frontend_grammar_name
use app.semantic_frontend.frontend_domain_map_hash
use app.semantic_frontend.frontend_codec_version
use app.semantic_frontend.frontend_overlay_count
use app.semantic_frontend.frontend_n_domain_roles
use app.semantic_frontend.frontend_n_rules
use app.semantic_frontend.frontend_n_tokens
use app.semantic_frontend.frontend_n_fields
use app.semantic_frontend.frontend_parse_semantic_source
use app.semantic_frontend.frontend_observe_semantic_source
use app.semantic_frontend.frontend_cst_canonical
use app.semantic_frontend.frontend_ast_canonical
use app.semantic_frontend.frontend_render_diagnostics
use app.semantic_frontend.frontend_ast_stride
use app.semantic_tree.parse_semantic_source
use app.semantic_tree.append_source
use app.semantic_tree.add_module_name
use app.semantic_tree.build_child_index
use app.semantic_tree.kind as ast_kind
use app.semantic_tree.start_of
use app.semantic_tree.end_of
use app.semantic_tree.row_count
use app.binding.bind_source
use app.binding.bind_duplicate
use app.binding.bind_unresolved
use app.binding.bind_immutable
use app.binding.bind_budget
use app.binding.bind_arguments
use app.binding.bind_module
use app.binding.bind_private
use app.binding.bind_import_cycle
use app.binding.unsupported_package_path
use app.binding.source_unresolved
use app.binding.operator_ambiguous
use app.binding.argument_missing
use app.binding.argument_duplicate
use app.binding.argument_unknown
use app.typecheck.infer_source
use app.typecheck.type_unknown
use app.typecheck.type_operator
use app.typecheck.type_value
use app.typecheck.type_return
use app.typecheck.type_argument
use app.typecheck.type_member
use app.typecheck.undefined_type
use app.typecheck.operator_unbound
use app.typecheck.operator_method_call
use app.typecheck.numeric_record_mismatch
use app.typecheck.mismatch_list_element
use app.typecheck.mismatch_inference
use app.typecheck.mismatch_explicit
use app.typecheck.mismatch_compare
use app.typecheck.not_callable
use app.typecheck.mismatch_numeric
use app.typecheck.mismatch_option
use app.typecheck.mismatch_closure
use app.typecheck.inference_error
use app.typecheck.mut_conflict_verify
use app.typecheck.view_escape_error
use app.core_hir.checked_core_atom
use std.env.get
use std.time.mono_ms

fn host_src(s Str) List<List<int>> {
    let internal = rt_str_to_paged_bytes(s)
    var host = paged_new()
    let _n = paged_to_host_checked(internal, host)
    return host
}

fn hex_nibble(n int) Str {
    let table = "0123456789abcdef"
    return table.slice(n, n + 1).clone()
}

fn paged_to_hex(p List<List<int>>) Str {
    let n = paged_len(p)
    var out = ""
    var i = 0
    for (i < n) {
        let b = paged_get(p, i)
        out = out + hex_nibble((b / 16) % 16) + hex_nibble(b % 16)
        i = i + 1
    }
    return out
}

fn error_span(ast List<List<int>>, errors List<int>) Str {
    if (errors.len() == 0) { return "row=- span=- kind=-" }
    let row = errors.get(0)
    if (row < 0 || row >= row_count(ast)) { return "row=" + rt_int_to_str(row) + " span=- kind=-" }
    return "row=" + rt_int_to_str(row) + " span=" + rt_int_to_str(start_of(ast, row)) + ".." + rt_int_to_str(end_of(ast, row)) + " kind=" + ast_kind(List<int>.new(), ast, row)
}

fn diagnostic_name(code int) Str {
    if (code == bind_duplicate()) { return "bind.duplicate" }
    if (code == bind_unresolved()) { return "bind.unresolved" }
    if (code == source_unresolved()) { return "source.unresolved" }
    if (code == bind_immutable()) { return "verify.immutable-write" }
    if (code == bind_budget()) { return "resource.semantic" }
    if (code == bind_arguments()) { return "bind.arguments" }
    if (code == argument_missing() || code == argument_duplicate() || code == argument_unknown()) { return "source.argument" }
    if (code == bind_private()) { return "source.module-private" }
    if (code == bind_module()) { return "source.module-missing" }
    if (code == bind_import_cycle()) { return "source.module-cycle" }
    if (code == unsupported_package_path()) { return "source.unsupported" }
    if (code == operator_ambiguous()) { return "source.operator-ambiguous" }
    if (code == type_unknown()) { return "type.unresolved" }
    if (code == type_operator()) { return "type.operator" }
    if (code == type_value()) { return "type.value" }
    if (code == type_return()) { return "type.return" }
    if (code == type_argument()) { return "type.argument" }
    if (code == type_member()) { return "type.member" }
    if (code == undefined_type()) { return "type.unresolved" }
    if (code == operator_unbound() || code == operator_method_call() || code == numeric_record_mismatch()) { return "source.type-mismatch" }
    if (code == mismatch_list_element() || code == mismatch_explicit() || code == mismatch_compare() || code == mismatch_numeric() || code == mismatch_option() || code == mismatch_closure()) { return "source.type-mismatch" }
    if (code == mismatch_inference()) { return "type-mismatch" }
    if (code == not_callable()) { return "source.not-callable" }
    if (code == inference_error()) { return "type.argument" }
    if (code == mut_conflict_verify()) { return "verify.mut-conflict" }
    if (code == view_escape_error()) { return "source.view-escape" }
    return "stage" + rt_int_to_str(code)
}

fn pipeline(src Str, host List<List<int>>) Str {
    var pg = List<int>.new()
    var firsts = paged_new()
    var nullable = paged_new()
    var rows = paged_new()
    var diag = paged_new()
    let parsed = parse_semantic_source(pg, 0, host, 0, 0, rows, diag, firsts, nullable)
    if (parsed == -10) { return "PIPE|stage=parse|code=frontend.contract|rc=-10|row=-|span=-|kind=-\n" }
    if (parsed == -9) { return "PIPE|stage=parse|code=frontend.layout|rc=-9|row=-|span=-|kind=-\n" }
    if (parsed == -3) { return "PIPE|stage=parse|code=resource.source|rc=-3|row=-|span=-|kind=-\n" }
    if (parsed == -4) { return "PIPE|stage=parse|code=source.utf8|rc=-4|row=-|span=-|kind=-\n" }
    if (parsed == -7) {
        var span = "-"
        if (paged_len(diag) >= 3) {
            span = rt_int_to_str(paged_get(diag, 1)) + ".." + rt_int_to_str(paged_get(diag, 2))
        }
        return "PIPE|stage=parse|code=source.syntax|rc=-7|row=-|span=" + span + "|kind=-\n"
    }
    if (parsed < 0) { return "PIPE|stage=parse|code=frontend.projection|rc=" + rt_int_to_str(parsed) + "|row=-|span=-|kind=-\n" }
    var proj_src = paged_new()
    var proj_ast = paged_new()
    var bases = paged_new()
    var roots = paged_new()
    var modules = paged_new()
    add_module_name(modules, "app.main")
    if (!append_source(host, rows, proj_src, proj_ast, bases, roots)) {
        return "PIPE|stage=project|code=resource.source|rc=0|row=-|span=-|kind=-\n"
    }
    var links = paged_new()
    if (!build_child_index(proj_ast, links)) {
        return "PIPE|stage=project|code=resource.ast|rc=0|row=-|span=-|kind=-\n"
    }
    var decls = paged_new()
    var uses = paged_new()
    var mappings = paged_new()
    var note = List<Str>.new()
    var errors = List<int>.new()
    var fuel = List<int>.new()
    fuel.push(8000000)
    let started = mono_ms()
    if (started < 0i64) { return "PIPE|stage=clock|code=os.clock|rc=0|row=-|span=-|kind=-\n" }
    let deadline = started + 5000i64 + paged_len(proj_src).to(i64) * 64i64
    var foreign_names = paged_new()
    let b = bind_source(pg, proj_ast, links, proj_src, modules, roots, false, foreign_names, decls, uses, mappings, note, errors, fuel, deadline)
    if (b != 0) {
        let code = diagnostic_name(b)
        return "PIPE|stage=bind|code=" + code + "|rc=" + rt_int_to_str(b) + "|" + error_span(proj_ast, errors) + "\n"
    }
    var facts = paged_new()
    var types = paged_new()
    var foreign_sigs = paged_new()
    var foreign_layouts = paged_new()
    let t = infer_source(pg, proj_ast, links, proj_src, decls, uses, mappings, foreign_sigs, foreign_layouts, facts, types, errors, fuel, deadline)
    if (t != 0) {
        let code = diagnostic_name(t)
        return "PIPE|stage=typecheck|code=" + code + "|rc=" + rt_int_to_str(t) + "|" + error_span(proj_ast, errors) + "\n"
    }
    var layouts = paged_new()
    var abc = paged_new()
    var globals_out = List<Str>.new()
    var control = 4
    if (get("M4_1452_HIR") == "hir") { control = 0 }
    let doc = checked_core_atom(pg, proj_ast, links, proj_src, roots, modules, decls, uses, mappings, facts, types, layouts, fuel, deadline, errors, control, abc, "main", globals_out)
    if (doc.len() == 0) {
        var ec = 0
        var code = "hir.error"
        if (errors.len() > 1) { ec = errors.get(1) }
        if (ec != 0) { code = diagnostic_name(ec) }
        return "PIPE|stage=hir|code=" + code + "|rc=" + rt_int_to_str(ec) + "|" + error_span(proj_ast, errors) + "\n"
    }
    var out = "PIPE|stage=ok|code=ok|rc=0|row=-|span=-|kind=-\n"
    out = out + "HIR_BEGIN\n" + doc + "HIR_END\n"
    if (control == 4) { out = out + "ABC_HEX=" + paged_to_hex(abc) + "\n" }
    return out
}

fn main() Str {
    let src = get("M4_1452_SRC")
    let host = host_src(src.clone())
    var pg = List<int>.new()
    var firsts = paged_new()
    var nullable = paged_new()
    var rws = paged_new()
    var rds = paged_new()
    let strict_rc = frontend_parse_semantic_source(pg, 0, host, 0, 0, rws, rds, firsts, nullable)
    var meta = List<int>.new()
    meta.push(0)
    var trees = paged_new()
    var edges = paged_new()
    var decls = paged_new()
    var rows = paged_new()
    var diags = paged_new()
    var caps = paged_new()
    let obs_rc = frontend_observe_semantic_source(pg, 0, host, 0, 0, meta, trees, edges, decls, rows, diags, caps)
    var out = "IDENTITY|frontend=" + frontend_id() + " config=" + config_name() + " profile=" + profile_name() + " generator=" + generator_commit() + " grammar_name=" + locked_grammar_name() + " grammar_id=" + locked_grammar_id() + " source_hash=" + locked_source_hash() + " domain_hash=" + locked_domain_hash() + " modules=" + locked_modules() + " overlays=" + locked_overlays() + " contract=" + rt_int_to_str(locked_contract()) + " codec=" + rt_int_to_str(locked_codec()) + " rules=" + rt_int_to_str(locked_rules()) + " tokens=" + rt_int_to_str(locked_tokens()) + " fields=" + rt_int_to_str(locked_fields()) + " roles=" + rt_int_to_str(locked_roles()) + "\n"
    out = out + "OBSERVER|grammar_name=" + frontend_grammar_name() + " domain_hash=" + frontend_domain_map_hash() + " codec=" + rt_int_to_str(frontend_codec_version()) + " overlays=" + rt_int_to_str(frontend_overlay_count()) + " roles=" + rt_int_to_str(frontend_n_domain_roles()) + " rules=" + rt_int_to_str(frontend_n_rules(pg)) + " tokens=" + rt_int_to_str(frontend_n_tokens(pg)) + " fields=" + rt_int_to_str(frontend_n_fields(pg)) + "\n"
    out = out + "STRICT|rc=" + rt_int_to_str(strict_rc) + " rows=" + rt_int_to_str(paged_len(rws) / frontend_ast_stride()) + " diags=" + rt_int_to_str(paged_len(rds) / 4) + "\n"
    out = out + "OBSERVE|rc=" + rt_int_to_str(obs_rc) + " root=" + rt_int_to_str(meta.get(0)) + " cst_nodes=" + rt_int_to_str(paged_len(trees) / 8) + " edges=" + rt_int_to_str(paged_len(edges) / 2) + " rows=" + rt_int_to_str(obs_rc) + " diags=" + rt_int_to_str(paged_len(diags) / 4) + " caps=" + rt_int_to_str(paged_len(caps) / 3) + "\n"
    var ci = 0
    for (ci < paged_len(caps) / 3) {
        out = out + "CAP " + rt_int_to_str(ci) + " " + rt_int_to_str(paged_get(caps, ci * 3)) + " " + rt_int_to_str(paged_get(caps, ci * 3 + 1)) + " " + rt_int_to_str(paged_get(caps, ci * 3 + 2)) + "\n"
        ci = ci + 1
    }
    out = out + "CST\n" + frontend_cst_canonical(trees, edges, decls, meta.get(0)) + "DIAGS\n" + frontend_render_diagnostics(diags) + "AST\n" + frontend_ast_canonical(rows)
    if (get("M4_1452_PIPE") != "0") {
        out = out + pipeline(src, host)
    }
    return out
}
"#;

/// Handwritten-frontend closure for one profile: the existing syntax modules
/// plus a thin environment-driven `parse_case` driver.
pub fn handwritten_closure_sources(profile: &str) -> Result<Vec<(String, String)>, String> {
    let mut files = syntax_av_modules();
    files.retain(|(name, _)| name != "paged_file.at" && name != "source_catalog.at");
    files.push((
        "main.at".to_string(),
        format!(
            r#"use app.syntax_smoke.parse_case
use std.env.get
fn main() Str {{
    let src = get("M4_1452_SRC")
    return parse_case({profile:?}, src)
}}
"#,
            profile = profile
        ),
    ));
    Ok(files)
}

/// Content identity of one closure (names, lengths and contents in name
/// order). Both the preparation example and tests compute it.
pub fn closure_identity(mods: &[(String, String)]) -> String {
    let mut sorted: Vec<(String, String)> = mods.to_vec();
    sorted.sort_by(|a, b| a.0.cmp(&b.0));
    let mut frame = String::from("m4-1452-closure/1|");
    for (name, src) in &sorted {
        frame.push_str(&format!(
            "{name}:{}:{}|",
            src.len(),
            blake3::hash(src.as_bytes()).to_hex()
        ));
    }
    blake3::hash(frame.as_bytes()).to_hex().to_string()
}

/// Observation-only generated-frontend closure (no shared semantic pipeline):
/// the assembled profile bundle plus the same `frontend_observe_semantic_source`
/// driver, suitable for a prebuilt native executable consumed by tests.
pub fn generated_observer_sources(config: &str) -> Result<Vec<(String, String)>, String> {
    let files = fixture_profile_files(config)?;
    let (_bundle, mut mods) = assemble_profile_files(config, &files)?;
    mods.push(("main.at".to_string(), OBSERVER_DRIVER_SOURCE.to_string()));
    for (name, _) in &mods {
        if name.starts_with("syntax_") || name == "source_ast.at" {
            return Err(format!(
                "handwritten frontend module forbidden in generated observer closure: {name}"
            ));
        }
    }
    Ok(mods)
}

/// Observation-only driver: identity, strict/tolerant observation, captures,
/// CST, diagnostics and ten-column AST for the source in `M4_1452_SRC`.
pub const OBSERVER_DRIVER_SOURCE: &str = r#"use app.paged.paged_new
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
use app.profile_identity.n_rules as locked_rules
use app.profile_identity.n_tokens as locked_tokens
use app.profile_identity.n_fields as locked_fields
use app.profile_identity.n_domain_roles as locked_roles
use app.aace_frontend_rt.rt_str_to_paged_bytes
use app.aace_frontend_rt.paged_to_host_checked
use app.aace_frontend_rt.rt_int_to_str
use app.semantic_frontend.frontend_id
use app.semantic_frontend.frontend_grammar_name
use app.semantic_frontend.frontend_domain_map_hash
use app.semantic_frontend.frontend_codec_version
use app.semantic_frontend.frontend_overlay_count
use app.semantic_frontend.frontend_n_domain_roles
use app.semantic_frontend.frontend_n_rules
use app.semantic_frontend.frontend_n_tokens
use app.semantic_frontend.frontend_n_fields
use app.semantic_frontend.frontend_parse_semantic_source
use app.semantic_frontend.frontend_observe_semantic_source
use app.semantic_frontend.frontend_cst_canonical
use app.semantic_frontend.frontend_ast_canonical
use app.semantic_frontend.frontend_render_diagnostics
use app.semantic_frontend.frontend_ast_stride
use std.env.get

fn host_src(s Str) List<List<int>> {
    let internal = rt_str_to_paged_bytes(s)
    var host = paged_new()
    let _n = paged_to_host_checked(internal, host)
    return host
}

fn main() Str {
    let src = get("M4_1452_SRC")
    let host = host_src(src)
    var pg = List<int>.new()
    var firsts = paged_new()
    var nullable = paged_new()
    var rws = paged_new()
    var rds = paged_new()
    let strict_rc = frontend_parse_semantic_source(pg, 0, host, 0, 0, rws, rds, firsts, nullable)
    var meta = List<int>.new()
    meta.push(0)
    var trees = paged_new()
    var edges = paged_new()
    var decls = paged_new()
    var rows = paged_new()
    var diags = paged_new()
    var caps = paged_new()
    let obs_rc = frontend_observe_semantic_source(pg, 0, host, 0, 0, meta, trees, edges, decls, rows, diags, caps)
    var out = "IDENTITY|frontend=" + frontend_id() + " config=" + config_name() + " profile=" + profile_name() + " generator=" + generator_commit() + " grammar_name=" + locked_grammar_name() + " grammar_id=" + locked_grammar_id() + " source_hash=" + locked_source_hash() + " domain_hash=" + locked_domain_hash() + " modules=" + locked_modules() + " overlays=" + locked_overlays() + " contract=" + rt_int_to_str(locked_contract()) + " codec=" + rt_int_to_str(locked_codec()) + " rules=" + rt_int_to_str(locked_rules()) + " tokens=" + rt_int_to_str(locked_tokens()) + " fields=" + rt_int_to_str(locked_fields()) + " roles=" + rt_int_to_str(locked_roles()) + "\n"
    out = out + "OBSERVER|grammar_name=" + frontend_grammar_name() + " domain_hash=" + frontend_domain_map_hash() + " codec=" + rt_int_to_str(frontend_codec_version()) + " overlays=" + rt_int_to_str(frontend_overlay_count()) + " roles=" + rt_int_to_str(frontend_n_domain_roles()) + " rules=" + rt_int_to_str(frontend_n_rules(pg)) + " tokens=" + rt_int_to_str(frontend_n_tokens(pg)) + " fields=" + rt_int_to_str(frontend_n_fields(pg)) + "\n"
    out = out + "STRICT|rc=" + rt_int_to_str(strict_rc) + " rows=" + rt_int_to_str(paged_len(rws) / frontend_ast_stride()) + " diags=" + rt_int_to_str(paged_len(rds) / 4) + "\n"
    out = out + "OBSERVE|rc=" + rt_int_to_str(obs_rc) + " root=" + rt_int_to_str(meta.get(0)) + " cst_nodes=" + rt_int_to_str(paged_len(trees) / 8) + " edges=" + rt_int_to_str(paged_len(edges) / 2) + " rows=" + rt_int_to_str(obs_rc) + " diags=" + rt_int_to_str(paged_len(diags) / 4) + " caps=" + rt_int_to_str(paged_len(caps) / 3) + "\n"
    var ci = 0
    for (ci < paged_len(caps) / 3) {
        out = out + "CAP " + rt_int_to_str(ci) + " " + rt_int_to_str(paged_get(caps, ci * 3)) + " " + rt_int_to_str(paged_get(caps, ci * 3 + 1)) + " " + rt_int_to_str(paged_get(caps, ci * 3 + 2)) + "\n"
        ci = ci + 1
    }
    out = out + "CST\n" + frontend_cst_canonical(trees, edges, decls, meta.get(0)) + "DIAGS\n" + frontend_render_diagnostics(diags) + "AST\n" + frontend_ast_canonical(rows)
    return out
}
"#;

/// Locked config fields that must appear in a prepared generated bundle.
pub fn locked_generated_fields(config: &str) -> Result<Vec<&'static str>, String> {
    let p = locked_profile(config).ok_or_else(|| format!("unknown profile config {config}"))?;
    Ok(vec![
        p.config,
        p.profile,
        p.grammar_id,
        p.source_hash,
        p.domain_map_hash,
        p.generator,
    ])
}
