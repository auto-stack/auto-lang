//! PLAN-1477 (M6 B4): Standalone verification for generated frontend (F),
//! semantic tree (T), and neutral query service layering (`ace-source-query`).
//!
//! Covers:
//! * V-01 / AC-01: Strict 9-module reopen and independent Layer F (7 modules,
//!   0 stdlib) & Layer T (8 modules + explicit `std.bytes`, `std.text`)
//!   invocation on both `aac` and `auto-plain`, verifying author byte spans
//!   and direct call targets; negative controls for wrong profile, missing
//!   module, hidden symbol, reverse import, T missing stdlib, and handwritten
//!   `semantic_frontend.at` substitution (zero fallback!).
//! * V-02 / AC-02: Real ordinary-function subset from `real_flow.rs` (`A`
//!   calls `B`; `B` returns `3 -> 4`, AV returns `3 -> 4` while `A`'s
//!   signature dependency stays HIT; `B` signature change; missing `N`
//!   negative read + diagnostics -> adding `N` flips negative read and AV
//!   returns `42`; single-swap same-shape call target proving real F/T facts
//!   consumption; independent cold-build HIR & AV cross-check).
//! * V-03 / AC-03: Real cross-process OS reopen (same request HIT with 0
//!   solver runs vs changed capabilities / changed frontend identity / wrong
//!   owner refusal + warm body edit), cancel & interleaved late-arrival
//!   preserving `last_good` + clean repair, CT/permit non-escalation, and
//!   Cargo/Auto dependency direction & real-caller guards.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use ace_aac_syntax_conformance::m6_ft_adapter::{
    approve_assembled_profile, observe_frontend_sources, observe_tree_sources, run_on_big_stack,
    ApprovedClosure, LayerObservationBatch,
};
use ace_av_core::contract::{ExecOutcome, Value};
use ace_av_core::ExecLimits;
use ace_core::verify::CheckedModule;
use ace_source_query::service::{
    InvalidationReason, QueryService, QueryServiceRequest, QueryServiceResponse,
    ServiceOutcomeKind, ServicePublishIntent, ALIGNED_DIAGNOSTIC_SCHEMA,
};
#[cfg(test)]
use serde_json::json;

const USAGE: &str =
    "usage: m6-query-services --frontend <absolute-aac-dir> --plain <absolute-auto-plain-dir>";

const SRC_B3: &str =
    "fn b() int { return 3 }\nfn a() int { return b() }\nfn main() int { return a() }";
const SRC_B4: &str =
    "fn b() int { return 4 }\nfn a() int { return b() }\nfn main() int { return a() }";
#[cfg(test)]
const SRC_B7: &str =
    "fn b() int { return 7 }\nfn a() int { return b() }\nfn main() int { return a() }";
const SRC_B_SIG_MISMATCH: &str =
    "fn b(x int) int { return x + 4 }\nfn a() int { return b() }\nfn main() int { return a() }";
const SRC_B_SIG_FIXED: &str =
    "fn b(x int) int { return x + 4 }\nfn a() int { return b(10) }\nfn main() int { return a() }";
const SRC_MISSING_N: &str = "fn a() int { return n_missing() }\nfn main() int { return a() }";
const SRC_ADDED_N: &str =
    "fn n_missing() int { return 42 }\nfn a() int { return n_missing() }\nfn main() int { return a() }";
#[cfg(test)]
const SRC_SWAP_B: &str = "fn b() int { return 3 }\nfn c() int { return 9 }\nfn a() int { return b() }\nfn main() int { return a() }";
#[cfg(test)]
const SRC_SWAP_C: &str = "fn b() int { return 3 }\nfn c() int { return 9 }\nfn a() int { return c() }\nfn main() int { return a() }";

/// Execute a verified scalar `CheckedModule` on the real AV executor via
/// `ace_lowering::lower_checked` -> ABC verify -> `FunctionCode::admit_unit`
/// -> `ProgramSnapshot::link` -> `execute_program`.
fn exec_checked_scalar_av(tag: &str, checked: &CheckedModule) -> Result<i32, String> {
    let mir = ace_lowering::lower_checked(checked, "d_main", 1)
        .map_err(|e| format!("lower {tag}: {e:?}"))?;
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
        codes.push(Arc::new(
            ace_av_core::function_code::FunctionCode::admit_unit(loaded, 1)
                .map_err(|e| format!("admit_unit {tag}: {e:?}"))?,
        ));
    }
    let snap = ace_av_core::program_snapshot::ProgramSnapshot::link(codes, "d_main", 1)
        .map_err(|e| format!("link {tag}: {e:?}"))?;
    let (out, _trace) = ace_av_core::execute_program(
        &snap,
        &ExecLimits::default(),
        &ace_av_core::CancelFlag::default(),
    );
    match out {
        ExecOutcome::Success {
            value: Value::I32(v),
            ..
        } => Ok(v),
        other => Err(format!("av exec {tag}: {other:?}")),
    }
}

/// Independent cold build reference (completely outside `QueryService` and
/// `SourceQuerySession`): compiles through `ace_core::source::compile_scalar_source`
/// and runs on AV, returning `(atom_text, i32_value)`.
fn independent_cold_build_av(
    tag: &str,
    src: &str,
    caps: &[String],
) -> Result<(String, i32), String> {
    let compiled = ace_core::source::compile_scalar_source(src, "main.at", caps)
        .map_err(|ds| format!("cold compile {tag}: {ds:?}"))?;
    let val = exec_checked_scalar_av(&format!("cold-{tag}"), &compiled.checked)?;
    Ok((compiled.atom_text, val))
}

#[cfg(test)]
fn copy_dir_files(src: &Path, dst: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dst).map_err(|e| format!("mkdir {}: {e}", dst.display()))?;
    for entry in std::fs::read_dir(src).map_err(|e| format!("read_dir {}: {e}", src.display()))? {
        let entry = entry.map_err(|e| format!("entry: {e}"))?;
        let path = entry.path();
        if entry
            .file_type()
            .map_err(|e| format!("file_type: {e}"))?
            .is_file()
        {
            std::fs::copy(&path, dst.join(entry.file_name()))
                .map_err(|e| format!("copy {}: {e}", path.display()))?;
        }
    }
    Ok(())
}

/// Verify V-01 positive observation: run BOTH Layer F and Layer T in parallel
/// on an approved profile, asserting identical functions, author byte spans,
/// and call targets on `SRC_B3`.
fn verify_v01_positive(config: &str, dir: &Path) -> Result<(ApprovedClosure, String), String> {
    let approved = approve_assembled_profile(config, dir)?;
    let app_f = approved.clone();
    let app_t = approved.clone();
    let hf = std::thread::Builder::new()
        .name(format!("v01-f-{config}"))
        .stack_size(32 * 1024 * 1024)
        .spawn(move || observe_frontend_sources(&app_f, &[("b3", SRC_B3)]))
        .map_err(|e| format!("spawn F: {e}"))?;
    let ht = std::thread::Builder::new()
        .name(format!("v01-t-{config}"))
        .stack_size(32 * 1024 * 1024)
        .spawn(move || observe_tree_sources(&app_t, &[("b3", SRC_B3)]))
        .map_err(|e| format!("spawn T: {e}"))?;
    let batch_f = hf.join().map_err(|_| "F thread panicked".to_string())??;
    let batch_t = ht.join().map_err(|_| "T thread panicked".to_string())??;

    // Layer graph invariants
    assert_eq!(batch_f.graph.app_units.len(), 8);
    assert!(batch_f.graph.std_units.is_empty());
    assert_eq!(batch_t.graph.app_units.len(), 9);
    assert_eq!(batch_t.graph.std_units, vec!["std::bytes", "std::text"]);

    // Identical identity digest for same approved bundle across F and T
    let id_f = batch_f.frontend_identity.identity_digest()?;
    let id_t = batch_t.frontend_identity.identity_digest()?;
    assert_eq!(id_f, id_t, "F and T share the same approved bundle digest");

    // Verify exact author byte spans and direct call targets on both F and T
    let case_f = batch_f.cases.get("b3").ok_or("missing F case b3")?;
    let case_t = batch_t.cases.get("b3").ok_or("missing T case b3")?;
    assert!(case_f.rc > 0 && case_t.rc > 0);
    assert_eq!(
        case_f.facts.functions, case_t.facts.functions,
        "Layer F and Layer T must extract identical author spans and call targets"
    );

    let fns = &case_f.facts.functions;
    let names: Vec<&str> = fns.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, vec!["b", "a", "main"]);

    // Independent hand-calculated author byte slices in SRC_B3
    for f in fns {
        let name_sl = f.name_span.slice(SRC_B3).ok_or("invalid name_span slice")?;
        assert_eq!(name_sl, f.name);
        let item_sl = f.item_span.slice(SRC_B3).ok_or("invalid item_span slice")?;
        assert!(item_sl.starts_with(&format!("fn {}", f.name)));
        let body_sl = f.body_span.slice(SRC_B3).ok_or("invalid body_span slice")?;
        assert!(body_sl.starts_with('{') && body_sl.ends_with('}'));
    }
    assert!(fns[0].direct_calls.is_empty(), "b calls nothing");
    assert_eq!(fns[1].direct_calls.len(), 1, "a calls b");
    assert_eq!(fns[1].direct_calls[0].callee, "b");
    assert_eq!(fns[1].direct_calls[0].callee_span.slice(SRC_B3), Some("b"));
    assert_eq!(fns[1].direct_calls[0].call_span.slice(SRC_B3), Some("b()"));
    assert_eq!(fns[2].direct_calls.len(), 1, "main calls a");
    assert_eq!(fns[2].direct_calls[0].callee, "a");
    assert_eq!(fns[2].direct_calls[0].call_span.slice(SRC_B3), Some("a()"));

    Ok((approved, id_f))
}

/// Verify V-01 negative controls BEFORE entering `QueryService`:
/// wrong profile, missing module, handwritten frontend substitution,
/// hidden symbol, reverse import, T missing stdlib, and unapproved identity.
#[cfg(test)]
fn verify_v01_negatives(
    config: &str,
    dir: &Path,
    other_dir: &Path,
    scratch_root: &Path,
) -> Result<usize, String> {
    use ace_aac_syntax_conformance::m6_ft_adapter::{
        bind_layer_checked, check_layer_direction_rules, render_frontend_query_driver,
        render_tree_query_driver, select_modules_in_memory, CANONICAL_HANDWRITTEN_FRONTEND,
        FRONTEND_CLOSURE_MODULES, TREE_CLOSURE_MODULES, TREE_STD_DEPS,
    };
    use ace_source_query::service::FrontendIdentityBinding;
    let mut checked = 0usize;

    // 1. Wrong profile (open other_dir as config)
    if approve_assembled_profile(config, other_dir).is_ok() {
        return Err(format!(
            "wrong-profile reopen unexpectedly passed for `{config}`"
        ));
    }
    checked += 1;

    // 2. Missing module on disk (delete aace_gen_parser.at)
    let d_missing = scratch_root.join(format!("neg-missing-{config}"));
    let _ = std::fs::remove_dir_all(&d_missing);
    copy_dir_files(dir, &d_missing)?;
    std::fs::remove_file(d_missing.join("aace_gen_parser.at")).map_err(|e| e.to_string())?;
    let err = approve_assembled_profile(config, &d_missing)
        .expect_err("missing aace_gen_parser.at must be refused");
    if !err.contains("aace_gen_parser.at") {
        return Err(format!("missing module refusal did not name file: {err}"));
    }
    let _ = std::fs::remove_dir_all(&d_missing);
    checked += 1;

    // 3. Substitute handwritten `aac/semantics/semantic_frontend.at` (zero fallback!)
    let d_hw = scratch_root.join(format!("neg-hw-{config}"));
    let _ = std::fs::remove_dir_all(&d_hw);
    copy_dir_files(dir, &d_hw)?;
    std::fs::write(
        d_hw.join("semantic_frontend.at"),
        CANONICAL_HANDWRITTEN_FRONTEND.as_bytes(),
    )
    .map_err(|e| e.to_string())?;
    let err = approve_assembled_profile(config, &d_hw)
        .expect_err("handwritten semantic_frontend.at substitution must be refused");
    if !err.contains("semantic_frontend.at") {
        return Err(format!(
            "handwritten substitution refusal did not name semantic_frontend.at: {err}"
        ));
    }
    let _ = std::fs::remove_dir_all(&d_hw);
    checked += 1;

    // Approve valid closure for in-memory layer boundary negative controls
    let approved = approve_assembled_profile(config, dir)?;
    let f_driver = render_frontend_query_driver(&[("b3", SRC_B3)]);
    let t_driver = render_tree_query_driver(&[("b3", SRC_B3)]);

    // 4. Missing required module in Layer F (`aace_gen_parser.at`)
    let mut f_missing = select_modules_in_memory(&approved, &FRONTEND_CLOSURE_MODULES)?;
    f_missing.retain(|(n, _)| n != "aace_gen_parser.at");
    let err = bind_layer_checked("F", &f_missing, &f_driver, &[])
        .expect_err("F missing aace_gen_parser must fail");
    if !err.contains("aace_gen_parser") {
        return Err(format!("F missing module did not pinpoint target: {err}"));
    }
    checked += 1;

    // 5. Hidden entry symbol in Layer F (`parse_cst_for_semantics`) and Layer T (`frontend_parse_semantic_source`)
    let mut f_hidden = select_modules_in_memory(&approved, &FRONTEND_CLOSURE_MODULES)?;
    for (n, s) in &mut f_hidden {
        if n == "aace_gen_ast.at" {
            *s = s.replacen(
                "pub fn parse_cst_for_semantics(",
                "fn parse_cst_for_semantics(",
                1,
            );
        }
    }
    let err = bind_layer_checked("F", &f_hidden, &f_driver, &[])
        .expect_err("F hidden parse_cst_for_semantics must fail");
    if !err.contains("parse_cst_for_semantics") {
        return Err(format!("F hidden symbol did not pinpoint symbol: {err}"));
    }
    checked += 1;

    let mut t_hidden = select_modules_in_memory(&approved, &TREE_CLOSURE_MODULES)?;
    for (n, s) in &mut t_hidden {
        if n == "semantic_frontend.at" {
            *s = s.replacen(
                "pub fn frontend_parse_semantic_source(",
                "fn frontend_parse_semantic_source(",
                1,
            );
        }
    }
    let err = bind_layer_checked("T", &t_hidden, &t_driver, &TREE_STD_DEPS)
        .expect_err("T hidden frontend_parse_semantic_source must fail");
    if !err.contains("frontend_parse_semantic_source") {
        return Err(format!("T hidden symbol did not pinpoint symbol: {err}"));
    }
    checked += 1;

    // 6. Reverse import (`semantic_frontend -> semantic_tree`) in F and T
    let mut f_rev = select_modules_in_memory(&approved, &FRONTEND_CLOSURE_MODULES)?;
    for (n, s) in &mut f_rev {
        if n == "semantic_frontend.at" {
            *s = format!("use app.semantic_tree.row_count\n{s}");
        }
    }
    if check_layer_direction_rules("F", &f_rev, &[]).is_ok() {
        return Err("reverse import in F was not rejected".into());
    }
    if bind_layer_checked("F", &f_rev, &f_driver, &[]).is_ok() {
        return Err("reverse import in F passed bind_layer_checked".into());
    }
    checked += 1;

    let mut t_rev = select_modules_in_memory(&approved, &TREE_CLOSURE_MODULES)?;
    for (n, s) in &mut t_rev {
        if n == "semantic_frontend.at" {
            *s = format!("use app.semantic_tree.row_count\n{s}");
        }
    }
    if check_layer_direction_rules("T", &t_rev, &TREE_STD_DEPS).is_ok() {
        return Err("reverse import in T was not rejected".into());
    }
    checked += 1;

    // 7. Layer T missing std.bytes and missing std.text
    let t_clean = select_modules_in_memory(&approved, &TREE_CLOSURE_MODULES)?;
    let err_b = bind_layer_checked("T", &t_clean, &t_driver, &["text"])
        .expect_err("T missing std.bytes must fail");
    if !err_b.contains("bytes") {
        return Err(format!(
            "T missing std.bytes did not pinpoint bytes: {err_b}"
        ));
    }
    let err_t = bind_layer_checked("T", &t_clean, &t_driver, &["bytes"])
        .expect_err("T missing std.text must fail");
    if !err_t.contains("text") {
        return Err(format!("T missing std.text did not pinpoint text: {err_t}"));
    }
    checked += 2;

    // 8. Unapproved / handwritten frontend identity refused by QueryService BEFORE solving
    let mut svc = QueryService::new("app", "main");
    let bad_fe = FrontendIdentityBinding {
        config: config.to_string(),
        profile: approved.bundle.profile.clone(),
        layer: "F".to_string(),
        frontend_id: "handwritten-syntax-machine".to_string(),
        grammar_name: approved.bundle.grammar_name.clone(),
        grammar_id: approved.bundle.grammar_id.clone(),
        source_hash: approved.bundle.source_hash.clone(),
        domain_map_hash: approved.bundle.domain_map_hash.clone(),
        modules_digest: approved.bundle.modules_digest.clone(),
        contract_version: approved.bundle.contract_version,
        codec_version: approved.bundle.codec_version,
    };
    let dummy_facts = ace_source_query::service::FrontendSourceFacts {
        layer: "F".to_string(),
        source_sha256: ace_core::runtime_contract::sha256_hex(SRC_B3.as_bytes()),
        row_count: 1,
        functions: Vec::new(),
        syntax_diagnostics: Vec::new(),
    };
    let bad_req = QueryServiceRequest::module_facts(
        "unapproved-fe",
        1,
        "app",
        "main",
        "main.at",
        1,
        SRC_B3,
        bad_fe,
        dummy_facts,
        vec![],
    );
    let (resp, prod) = svc.execute_scalar_product(&bad_req, None);
    if resp.outcome != ServiceOutcomeKind::Refused
        || prod.is_some()
        || resp.counters.solver_runs != 0
        || resp.error_code.as_deref() != Some("query.invalid-frontend-identity")
    {
        return Err(format!(
            "unapproved frontend identity was not refused: {resp:?}"
        ));
    }
    checked += 1;

    Ok(checked)
}

/// Verify V-02 leg A: A calls B, B returns 3 -> 4 (body-only edit),
/// verifying cold solve, warm repeat HIT, body-only recompute (+1 solver run),
/// A's signature dependency staying HIT, JSON roundtrip, and AV execution
/// matching independent cold builds.
fn verify_v02_body_edit(batch: &LayerObservationBatch) -> Result<(), String> {
    let mut svc = QueryService::new("app", "main");
    let fe = batch.frontend_identity.clone();
    let get_facts = |k: &str| -> Result<_, String> {
        batch
            .cases
            .get(k)
            .map(|c| c.facts.clone())
            .ok_or_else(|| format!("missing F/T observation `{k}`"))
    };

    // 1. Cold compile: A calls B, B returns 3 -> solver_runs == 3, AV == 3 == cold build
    let req1 = QueryServiceRequest::module_facts(
        "v02-b3-cold",
        1,
        "app",
        "main",
        "main.at",
        1,
        SRC_B3,
        fe.clone(),
        get_facts("b3")?,
        vec![],
    );
    let (r1, p1) = svc.execute_scalar_product(&req1, None);
    assert_eq!(r1.outcome, ServiceOutcomeKind::Facts);
    assert_eq!(r1.diagnostic_schema, ALIGNED_DIAGNOSTIC_SCHEMA);
    assert!(!r1.grants_execution_permit && !r1.ct_executed);
    assert_eq!(r1.counters.solver_runs, 3);
    assert_eq!(r1.counters.body_hits, 0);
    let p1 = p1.ok_or("v02 b3 missing product")?;
    let v1 = exec_checked_scalar_av("v02-b3", &p1.compiled.checked)?;
    let (cold1_hir, cold1_val) = independent_cold_build_av("v02-b3", SRC_B3, &[])?;
    assert_eq!(v1, 3);
    assert_eq!(v1, cold1_val);
    assert_eq!(p1.compiled.atom_text, cold1_hir);

    // Verify canonical JSON roundtrip (no Rust AST layout exposed)
    let wire_req = serde_json::to_vec(&req1).map_err(|e| e.to_string())?;
    let wire_resp = serde_json::to_vec(&r1).map_err(|e| e.to_string())?;
    let rt_req: QueryServiceRequest =
        serde_json::from_slice(&wire_req).map_err(|e| e.to_string())?;
    let rt_resp: QueryServiceResponse =
        serde_json::from_slice(&wire_resp).map_err(|e| e.to_string())?;
    assert_eq!(rt_req, req1);
    assert_eq!(rt_resp, r1);

    // 2. Identical repeat -> warm HIT (0 new solver runs, +3 body hits)
    let req1_warm = QueryServiceRequest::module_facts(
        "v02-b3-warm",
        2,
        "app",
        "main",
        "main.at",
        1,
        SRC_B3,
        fe.clone(),
        get_facts("b3")?,
        vec![],
    );
    let (r1w, p1w) = svc.execute_scalar_product(&req1_warm, None);
    assert_eq!(r1w.outcome, ServiceOutcomeKind::Facts);
    assert!(p1w.is_some());
    assert_eq!(r1w.counters.solver_runs, 3);
    assert_eq!(r1w.counters.body_hits, 3);
    assert!(r1w.owners.iter().all(|o| o.sig_hit && o.body_hit));

    // 3. Body-only edit of B (3 -> 4): ONLY B re-solves (+1 solver_run),
    //    A's signature dependency on B stays HIT, AV returns 4 == independent cold build
    let req2 = QueryServiceRequest::module_facts(
        "v02-b4-body-edit",
        3,
        "app",
        "main",
        "main.at",
        2,
        SRC_B4,
        fe,
        get_facts("b4")?,
        vec![],
    );
    let (r2, p2) = svc.execute_scalar_product(&req2, None);
    assert_eq!(r2.outcome, ServiceOutcomeKind::Facts);
    assert_eq!(r2.counters.solver_runs, 4, "body edit must solve ONLY b");
    assert_eq!(r2.counters.body_hits, 5, "a and main must stay warm HIT");
    let b2 = r2.owners.iter().find(|o| o.owner == "b").unwrap();
    let a2 = r2.owners.iter().find(|o| o.owner == "a").unwrap();
    let m2 = r2.owners.iter().find(|o| o.owner == "main").unwrap();
    assert_eq!(b2.invalidation, InvalidationReason::BodyChanged);
    assert!(!b2.body_hit);
    assert!(a2.sig_hit && a2.body_hit && a2.invalidation == InvalidationReason::Hit);
    assert!(m2.sig_hit && m2.body_hit && m2.invalidation == InvalidationReason::Hit);
    assert!(
        a2.positive_reads
            .iter()
            .any(|(dep, ver)| dep == "b" && ver == &b2.sig_version),
        "A must positively bind B's signature version"
    );
    let p2 = p2.ok_or("v02 b4 missing product")?;
    let v2 = exec_checked_scalar_av("v02-b4", &p2.compiled.checked)?;
    let (cold2_hir, cold2_val) = independent_cold_build_av("v02-b4", SRC_B4, &[])?;
    assert_eq!(v2, 4);
    assert_eq!(v2, cold2_val);
    assert_eq!(p2.compiled.atom_text, cold2_hir);
    Ok(())
}

/// Verify V-02 leg B: signature change of B (mismatch diagnostic preserving
/// `last_good`, then fixed caller returning 14 with `main` staying HIT) and
/// missing name N (negative read + diagnostic -> adding N flips negative read
/// and AV returns 42 == independent cold build).
fn verify_v02_sig_and_missing_n(
    sig_batch: &LayerObservationBatch,
    neg_batch: &LayerObservationBatch,
) -> Result<(), String> {
    let mut svc = QueryService::new("app", "main");
    let fe = sig_batch.frontend_identity.clone();
    let get_sig = |k: &str| -> Result<_, String> {
        sig_batch
            .cases
            .get(k)
            .map(|c| c.facts.clone())
            .ok_or_else(|| format!("missing sig observation `{k}`"))
    };
    let get_neg = |k: &str| -> Result<_, String> {
        neg_batch
            .cases
            .get(k)
            .map(|c| c.facts.clone())
            .ok_or_else(|| format!("missing neg observation `{k}`"))
    };

    // 1. Seed baseline `SRC_B3`
    let req1 = QueryServiceRequest::module_facts(
        "v02-seed-b3",
        1,
        "app",
        "main",
        "main.at",
        1,
        SRC_B3,
        fe.clone(),
        get_sig("b3")?,
        vec![],
    );
    let (r1, p1) = svc.execute_scalar_product(&req1, None);
    assert_eq!(r1.outcome, ServiceOutcomeKind::Facts);
    assert!(p1.is_some());
    let b1 = r1.owners.iter().find(|o| o.owner == "b").unwrap();

    // 2. Signature change of B without updating caller A -> real diagnostic,
    //    last_good remains gen 1
    let req2_bad = QueryServiceRequest::module_facts(
        "v02-bsig-mismatch",
        2,
        "app",
        "main",
        "main.at",
        2,
        SRC_B_SIG_MISMATCH,
        fe.clone(),
        get_sig("bsig_mismatch")?,
        vec![],
    );
    let (r2b, p2b) = svc.execute_scalar_product(&req2_bad, None);
    assert_eq!(r2b.outcome, ServiceOutcomeKind::Diagnostics);
    assert_eq!(r2b.publish_intent, ServicePublishIntent::PublishDiagnostics);
    assert!(p2b.is_none());
    assert!(!r2b.diagnostics.is_empty());
    assert_eq!(svc.last_good().unwrap().generation, 1);

    // 3. Update caller A to pass argument to new B(x int) -> b & a re-solve,
    //    main stays warm HIT, AV returns 14 == independent cold build
    let req3_ok = QueryServiceRequest::module_facts(
        "v02-bsig-fixed",
        3,
        "app",
        "main",
        "main.at",
        3,
        SRC_B_SIG_FIXED,
        fe.clone(),
        get_sig("bsig_fixed")?,
        vec![],
    );
    let (r3, p3) = svc.execute_scalar_product(&req3_ok, None);
    assert_eq!(r3.outcome, ServiceOutcomeKind::Facts);
    let b3 = r3.owners.iter().find(|o| o.owner == "b").unwrap();
    let a3 = r3.owners.iter().find(|o| o.owner == "a").unwrap();
    let m3 = r3.owners.iter().find(|o| o.owner == "main").unwrap();
    assert_ne!(b3.sig_version, b1.sig_version, "B signature axis must move");
    assert!(!b3.body_hit && !a3.body_hit);
    assert!(
        m3.sig_hit && m3.body_hit,
        "main stays HIT when A's sig is unchanged"
    );
    let p3 = p3.ok_or("v02 bsig_fixed missing product")?;
    let v3 = exec_checked_scalar_av("v02-bsig", &p3.compiled.checked)?;
    let (cold3_hir, cold3_val) = independent_cold_build_av("v02-bsig", SRC_B_SIG_FIXED, &[])?;
    assert_eq!(v3, 14);
    assert_eq!(v3, cold3_val);
    assert_eq!(p3.compiled.atom_text, cold3_hir);

    // 4. Missing name N: F/T observed call to `n_missing`, QueryService records
    //    real negative read + language diagnostic, preserves last_good (gen 3)
    let req4_miss = QueryServiceRequest::module_facts(
        "v02-missing-n",
        4,
        "app",
        "main",
        "main.at",
        4,
        SRC_MISSING_N,
        fe.clone(),
        get_neg("missing_n")?,
        vec![],
    );
    let (r4m, p4m) = svc.execute_scalar_product(&req4_miss, None);
    assert_eq!(r4m.outcome, ServiceOutcomeKind::Diagnostics);
    assert!(p4m.is_none());
    assert!(!r4m.diagnostics.is_empty());
    assert!(
        r4m.owners.iter().any(|o| o.owner == "a"
            && o.negative_reads
                .iter()
                .any(|n| n.domain == "fn" && n.name == "n_missing")),
        "missing-name query must expose real negative read on `n_missing`: {:?}",
        r4m.owners
    );
    assert_eq!(svc.last_good().unwrap().generation, 3);

    // 5. Add missing N returning 42: negative read flips, A re-solves, AV == 42 == cold build
    let req4_add = QueryServiceRequest::module_facts(
        "v02-added-n",
        5,
        "app",
        "main",
        "main.at",
        5,
        SRC_ADDED_N,
        fe,
        get_neg("added_n")?,
        vec![],
    );
    let (r4, p4) = svc.execute_scalar_product(&req4_add, None);
    assert_eq!(r4.outcome, ServiceOutcomeKind::Facts);
    let a4 = r4.owners.iter().find(|o| o.owner == "a").unwrap();
    assert_eq!(
        a4.invalidation,
        InvalidationReason::NegativeFlipped,
        "adding missing N must report NegativeFlipped for caller A"
    );
    let p4 = p4.ok_or("v02 added_n missing product")?;
    let v4 = exec_checked_scalar_av("v02-added-n", &p4.compiled.checked)?;
    let (cold4_hir, cold4_val) = independent_cold_build_av("v02-added-n", SRC_ADDED_N, &[])?;
    assert_eq!(v4, 42);
    assert_eq!(v4, cold4_val);
    assert_eq!(p4.compiled.atom_text, cold4_hir);

    Ok(())
}

fn observe_v02_sig_and_neg_parallel(
    approved: &ApprovedClosure,
) -> Result<(LayerObservationBatch, LayerObservationBatch), String> {
    let a1 = approved.clone();
    let a2 = approved.clone();
    let h1 = std::thread::Builder::new()
        .name(format!("v02-sig-{}", approved.config))
        .stack_size(32 * 1024 * 1024)
        .spawn(move || {
            observe_frontend_sources(
                &a1,
                &[
                    ("b3", SRC_B3),
                    ("bsig_mismatch", SRC_B_SIG_MISMATCH),
                    ("bsig_fixed", SRC_B_SIG_FIXED),
                ],
            )
        })
        .map_err(|e| format!("spawn v02-sig: {e}"))?;
    let h2 = std::thread::Builder::new()
        .name(format!("v02-neg-{}", approved.config))
        .stack_size(32 * 1024 * 1024)
        .spawn(move || {
            observe_frontend_sources(
                &a2,
                &[("missing_n", SRC_MISSING_N), ("added_n", SRC_ADDED_N)],
            )
        })
        .map_err(|e| format!("spawn v02-neg: {e}"))?;
    let b1 = h1.join().map_err(|_| "v02-sig panicked".to_string())??;
    let b2 = h2.join().map_err(|_| "v02-neg panicked".to_string())??;
    Ok((b1, b2))
}

#[cfg(test)]
#[derive(Debug, Clone)]
struct ReopenChildInput {
    package: String,
    module: String,
    project: String,
    store_dir: String,
    read_only: bool,
    request: QueryServiceRequest,
}

#[cfg(test)]
impl ReopenChildInput {
    fn to_json_bytes(&self) -> Result<Vec<u8>, String> {
        let req_val = serde_json::to_value(&self.request).map_err(|e| e.to_string())?;
        let val = json!({
            "package": self.package,
            "module": self.module,
            "project": self.project,
            "store_dir": self.store_dir,
            "read_only": self.read_only,
            "request": req_val,
        });
        serde_json::to_vec_pretty(&val).map_err(|e| e.to_string())
    }

    fn from_json_bytes(bytes: &[u8]) -> Result<Self, String> {
        let val: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        Ok(Self {
            package: val["package"]
                .as_str()
                .ok_or("missing package")?
                .to_string(),
            module: val["module"].as_str().ok_or("missing module")?.to_string(),
            project: val["project"]
                .as_str()
                .ok_or("missing project")?
                .to_string(),
            store_dir: val["store_dir"]
                .as_str()
                .ok_or("missing store_dir")?
                .to_string(),
            read_only: val["read_only"].as_bool().ok_or("missing read_only")?,
            request: serde_json::from_value(val["request"].clone()).map_err(|e| e.to_string())?,
        })
    }
}

#[cfg(test)]
#[derive(Debug, Clone)]
struct ReopenChildOutput {
    child_pid: u32,
    response: QueryServiceResponse,
    av_value: Option<i32>,
    atom_text: Option<String>,
}

#[cfg(test)]
impl ReopenChildOutput {
    fn to_json_bytes(&self) -> Result<Vec<u8>, String> {
        let resp_val = serde_json::to_value(&self.response).map_err(|e| e.to_string())?;
        let val = json!({
            "child_pid": self.child_pid,
            "response": resp_val,
            "av_value": self.av_value,
            "atom_text": self.atom_text,
        });
        serde_json::to_vec_pretty(&val).map_err(|e| e.to_string())
    }

    fn from_json_bytes(bytes: &[u8]) -> Result<Self, String> {
        let val: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        Ok(Self {
            child_pid: val["child_pid"].as_u64().ok_or("missing child_pid")? as u32,
            response: serde_json::from_value(val["response"].clone()).map_err(|e| e.to_string())?,
            av_value: val["av_value"].as_i64().map(|v| v as i32),
            atom_text: val["atom_text"].as_str().map(|s| s.to_string()),
        })
    }
}

#[cfg(test)]
fn run_reopen_child_from_env() -> Result<(), String> {
    let req_path = std::env::var("M6_REOPEN_REQ_JSON").map_err(|_| "missing M6_REOPEN_REQ_JSON")?;
    let resp_path =
        std::env::var("M6_REOPEN_RESP_JSON").map_err(|_| "missing M6_REOPEN_RESP_JSON")?;
    let raw = std::fs::read(&req_path).map_err(|e| format!("read {req_path}: {e}"))?;
    let input = ReopenChildInput::from_json_bytes(&raw)?;
    let mut svc = QueryService::open_persisted(
        &input.package,
        &input.module,
        Path::new(&input.store_dir),
        &input.project,
    )?;
    let (response, product) = if input.read_only {
        svc.reopen_read_only(&input.request)
    } else {
        svc.execute_scalar_product(&input.request, None)
    };
    let (av_value, atom_text) = match product {
        Some(p) => {
            let v = exec_checked_scalar_av("child-reopen", &p.compiled.checked)?;
            (Some(v), Some(p.compiled.atom_text))
        }
        None => (None, None),
    };
    let out = ReopenChildOutput {
        child_pid: std::process::id(),
        response,
        av_value,
        atom_text,
    };
    let bytes = out.to_json_bytes()?;
    std::fs::write(&resp_path, bytes).map_err(|e| format!("write {resp_path}: {e}"))?;
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        eprintln!("{USAGE}");
        std::process::exit(2);
    }
    let mut frontend_dir: Option<PathBuf> = None;
    let mut plain_dir: Option<PathBuf> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--frontend" if i + 1 < args.len() => {
                frontend_dir = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--plain" if i + 1 < args.len() => {
                plain_dir = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            other => {
                eprintln!("m6-query-services: unknown argument `{other}`; {USAGE}");
                std::process::exit(2);
            }
        }
    }
    let (Some(aac_dir), Some(plain_dir)) = (frontend_dir, plain_dir) else {
        eprintln!("m6-query-services: missing --frontend or --plain; {USAGE}");
        std::process::exit(2);
    };
    let res = run_on_big_stack("m6-query-services-cli", move || {
        let start = Instant::now();
        let (_, id_aac) = verify_v01_positive("aac", &aac_dir)?;
        let (app_plain, id_plain) = verify_v01_positive("auto-plain", &plain_dir)?;
        if id_aac == id_plain {
            return Err("aac and auto-plain produced identical frontend identity digests".into());
        }
        let body_batch = observe_tree_sources(&app_plain, &[("b3", SRC_B3), ("b4", SRC_B4)])?;
        verify_v02_body_edit(&body_batch)?;
        let (sig_batch, neg_batch) = observe_v02_sig_and_neg_parallel(&app_plain)?;
        verify_v02_sig_and_missing_n(&sig_batch, &neg_batch)?;
        println!(
            "M6-QUERY-SERVICES PASS aac_id={} plain_id={} total={:.3}s",
            &id_aac[..12],
            &id_plain[..12],
            start.elapsed().as_secs_f64()
        );
        Ok(())
    });
    if let Err(err) = res {
        eprintln!("m6-query-services FAILED: {err}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ace_aac_syntax_conformance::m4_profiles::publish_assembled_profile;
    use ace_aac_syntax_conformance::m6_ft_adapter::{check_layer_direction_rules, TREE_STD_DEPS};
    use ace_aac_syntax_conformance::scratch;
    use ace_source_query::service::{
        bound_query_key, FrontendIdentityBinding, SERVICE_REOPEN_RECORD_FILE,
    };
    use std::sync::atomic::AtomicBool;
    use std::sync::OnceLock;

    struct TestDirs {
        root: PathBuf,
        aac: PathBuf,
        plain: PathBuf,
        owned: bool,
    }

    impl Drop for TestDirs {
        fn drop(&mut self) {
            if self.owned {
                let _ = std::fs::remove_dir_all(&self.root);
            }
        }
    }

    fn prepared_dirs() -> &'static TestDirs {
        static DIRS: OnceLock<TestDirs> = OnceLock::new();
        DIRS.get_or_init(|| {
            if let (Some(a), Some(p)) = (
                std::env::var_os("M5_SEMANTIC_MODULES_AAC_DIR"),
                std::env::var_os("M5_SEMANTIC_MODULES_PLAIN_DIR"),
            ) {
                return TestDirs {
                    root: scratch("m6-qs-env"),
                    aac: PathBuf::from(a),
                    plain: PathBuf::from(p),
                    owned: true,
                };
            }
            let root = scratch("m6-qs-test");
            let aac = root.join("aac");
            let plain = root.join("auto-plain");
            publish_assembled_profile("aac", None, &aac).expect("publish aac");
            publish_assembled_profile("auto-plain", None, &plain).expect("publish auto-plain");
            TestDirs {
                root,
                aac,
                plain,
                owned: true,
            }
        })
    }

    fn spawn_reopen_child(
        work_dir: &Path,
        tag: &str,
        input: &ReopenChildInput,
    ) -> ReopenChildOutput {
        let req_path = work_dir.join(format!("child-req-{tag}.json"));
        let resp_path = work_dir.join(format!("child-resp-{tag}.json"));
        std::fs::write(
            &req_path,
            input.to_json_bytes().expect("encode child input"),
        )
        .expect("write child req");
        let exe = std::env::current_exe().expect("current_exe");
        let status = std::process::Command::new(&exe)
            .arg("--exact")
            .arg("tests::v03_cross_process_reopen_worker")
            .arg("--nocapture")
            .env("M6_CROSS_PROC_REOPEN", "1")
            .env("M6_REOPEN_REQ_JSON", &req_path)
            .env("M6_REOPEN_RESP_JSON", &resp_path)
            .status()
            .expect("spawn child reopen process");
        assert!(
            status.success(),
            "child reopen `{tag}` failed with status {status:?}"
        );
        let raw = std::fs::read(&resp_path).expect("read child resp");
        let out = ReopenChildOutput::from_json_bytes(&raw).expect("decode child resp");
        assert_ne!(
            out.child_pid,
            std::process::id(),
            "child reopen must execute in a separate OS process"
        );
        out
    }

    #[test]
    fn v01_ft_reopen_and_observations_aac() {
        let dirs = prepared_dirs();
        let aac = dirs.aac.clone();
        run_on_big_stack("m6-v01-aac", move || {
            let (_approved, id) = verify_v01_positive("aac", &aac)?;
            assert_eq!(id.len(), 64);
            Ok(())
        })
        .expect("v01 aac");
    }

    #[test]
    fn v01_ft_reopen_and_observations_auto_plain() {
        let dirs = prepared_dirs();
        let plain = dirs.plain.clone();
        let aac = dirs.aac.clone();
        run_on_big_stack("m6-v01-plain", move || {
            let (_approved, id_plain) = verify_v01_positive("auto-plain", &plain)?;
            let app_aac = approve_assembled_profile("aac", &aac)?;
            let id_aac = app_aac.frontend_identity("F")?.identity_digest()?;
            assert_ne!(
                id_plain, id_aac,
                "aac and auto-plain must carry distinct approved frontend identities"
            );
            Ok(())
        })
        .expect("v01 auto-plain");
    }

    #[test]
    fn v01_negative_assemblies_aac() {
        let dirs = prepared_dirs();
        let aac = dirs.aac.clone();
        let plain = dirs.plain.clone();
        let root = dirs.root.clone();
        run_on_big_stack("m6-v01-neg-aac", move || {
            let count = verify_v01_negatives("aac", &aac, &plain, &root)?;
            assert_eq!(count, 11);
            Ok(())
        })
        .expect("v01 negatives aac");
    }

    #[test]
    fn v01_negative_assemblies_auto_plain() {
        let dirs = prepared_dirs();
        let aac = dirs.aac.clone();
        let plain = dirs.plain.clone();
        let root = dirs.root.clone();
        run_on_big_stack("m6-v01-neg-plain", move || {
            let count = verify_v01_negatives("auto-plain", &plain, &aac, &root)?;
            assert_eq!(count, 11);
            Ok(())
        })
        .expect("v01 negatives auto-plain");
    }

    #[test]
    fn v02_body_edit_and_av_aac() {
        let dirs = prepared_dirs();
        let aac = dirs.aac.clone();
        run_on_big_stack("m6-v02-body-aac", move || {
            let approved = approve_assembled_profile("aac", &aac)?;
            let batch = observe_tree_sources(&approved, &[("b3", SRC_B3), ("b4", SRC_B4)])?;
            verify_v02_body_edit(&batch)
        })
        .expect("v02 body edit aac (Layer T)");
    }

    #[test]
    fn v02_body_edit_and_av_auto_plain() {
        let dirs = prepared_dirs();
        let plain = dirs.plain.clone();
        run_on_big_stack("m6-v02-body-plain", move || {
            let approved = approve_assembled_profile("auto-plain", &plain)?;
            let batch = observe_tree_sources(&approved, &[("b3", SRC_B3), ("b4", SRC_B4)])?;
            verify_v02_body_edit(&batch)
        })
        .expect("v02 body edit auto-plain (Layer T)");
    }

    #[test]
    fn v02_sig_edit_and_missing_n_aac() {
        let dirs = prepared_dirs();
        let aac = dirs.aac.clone();
        run_on_big_stack("m6-v02-sig-aac", move || {
            let approved = approve_assembled_profile("aac", &aac)?;
            let (sig_batch, neg_batch) = observe_v02_sig_and_neg_parallel(&approved)?;
            verify_v02_sig_and_missing_n(&sig_batch, &neg_batch)
        })
        .expect("v02 sig+missing_n aac (Layer F)");
    }

    #[test]
    fn v02_sig_edit_and_missing_n_auto_plain() {
        let dirs = prepared_dirs();
        let plain = dirs.plain.clone();
        run_on_big_stack("m6-v02-sig-plain", move || {
            let approved = approve_assembled_profile("auto-plain", &plain)?;
            let (sig_batch, neg_batch) = observe_v02_sig_and_neg_parallel(&approved)?;
            verify_v02_sig_and_missing_n(&sig_batch, &neg_batch)
        })
        .expect("v02 sig+missing_n auto-plain (Layer F)");
    }

    #[test]
    fn v02_single_swap_same_shape_call_target_proves_ft_consumption() {
        let dirs = prepared_dirs();
        let plain = dirs.plain.clone();
        run_on_big_stack("m6-v02-swap", move || {
            let approved = approve_assembled_profile("auto-plain", &plain)?;
            let batch = observe_frontend_sources(
                &approved,
                &[("call_b", SRC_SWAP_B), ("call_c", SRC_SWAP_C)],
            )?;
            let fe = batch.frontend_identity.clone();
            let facts_b = batch.cases.get("call_b").unwrap().facts.clone();
            let facts_c = batch.cases.get("call_c").unwrap().facts.clone();

            let mut svc = QueryService::new("app", "main");

            // 1. Real F facts for `a() -> b()`: AV returns 3 == cold build
            let req_b = QueryServiceRequest::module_facts(
                "swap-b",
                1,
                "app",
                "main",
                "main.at",
                1,
                SRC_SWAP_B,
                fe.clone(),
                facts_b.clone(),
                vec![],
            );
            let (rb, pb) = svc.execute_scalar_product(&req_b, None);
            assert_eq!(rb.outcome, ServiceOutcomeKind::Facts);
            let pb = pb.expect("call_b product");
            let vb = exec_checked_scalar_av("swap-b", &pb.compiled.checked)?;
            let (cold_b_hir, cold_b_val) = independent_cold_build_av("swap-b", SRC_SWAP_B, &[])?;
            assert_eq!(vb, 3);
            assert_eq!(vb, cold_b_val);
            assert_eq!(pb.compiled.atom_text, cold_b_hir);
            let a_rec_b = rb.owners.iter().find(|o| o.owner == "a").unwrap();
            assert!(a_rec_b.positive_reads.iter().any(|(d, _)| d == "b"));
            assert!(!a_rec_b.positive_reads.iter().any(|(d, _)| d == "c"));

            // 2. Negative control A: swap ONLY `a`'s F/T call target "b" -> "c" (same signature!)
            let mut tampered = facts_b.clone();
            for f in &mut tampered.functions {
                if f.name == "a" {
                    f.direct_calls[0].callee = "c".to_string();
                }
            }
            let req_tamper = QueryServiceRequest::module_facts(
                "swap-tamper",
                2,
                "app",
                "main",
                "main.at",
                1,
                SRC_SWAP_B,
                fe.clone(),
                tampered,
                vec![],
            );
            let (rt, pt) = svc.execute_scalar_product(&req_tamper, None);
            assert_eq!(rt.outcome, ServiceOutcomeKind::Refused);
            assert!(pt.is_none());
            assert_eq!(
                rt.error_code.as_deref(),
                Some("query.frontend-fact-mismatch")
            );
            assert_eq!(svc.last_good().unwrap().request_id, "swap-b");

            // 3. Negative control B: new source (`a -> c`) paired with stale F/T facts (`a -> b`)
            let req_stale_ft = QueryServiceRequest::module_facts(
                "swap-stale-ft",
                3,
                "app",
                "main",
                "main.at",
                2,
                SRC_SWAP_C,
                fe.clone(),
                facts_b,
                vec![],
            );
            let (rs, ps) = svc.execute_scalar_product(&req_stale_ft, None);
            assert_eq!(rs.outcome, ServiceOutcomeKind::Refused);
            assert!(ps.is_none());
            assert_eq!(
                rs.error_code.as_deref(),
                Some("query.frontend-fact-mismatch")
            );

            // 4. Real F facts for `a() -> c()`: ONLY `a` re-solves (+1 solver run),
            //    b/c/main stay HIT, positive reads switch to `c`, AV == 9 == cold build
            let solves_before = svc.counters().solver_runs;
            let req_c = QueryServiceRequest::module_facts(
                "swap-c",
                4,
                "app",
                "main",
                "main.at",
                2,
                SRC_SWAP_C,
                fe,
                facts_c,
                vec![],
            );
            let (rc, pc) = svc.execute_scalar_product(&req_c, None);
            assert_eq!(rc.outcome, ServiceOutcomeKind::Facts);
            assert_eq!(
                rc.counters.solver_runs - solves_before,
                1,
                "only caller `a` changed body; b, c, main must stay HIT"
            );
            let a_rec_c = rc.owners.iter().find(|o| o.owner == "a").unwrap();
            assert!(!a_rec_c.body_hit);
            assert!(a_rec_c.positive_reads.iter().any(|(d, _)| d == "c"));
            assert!(!a_rec_c.positive_reads.iter().any(|(d, _)| d == "b"));
            for unchanged in ["b", "c", "main"] {
                let u = rc.owners.iter().find(|o| o.owner == unchanged).unwrap();
                assert!(u.sig_hit && u.body_hit, "`{unchanged}` must stay HIT");
            }
            let pc = pc.expect("call_c product");
            let vc = exec_checked_scalar_av("swap-c", &pc.compiled.checked)?;
            let (cold_c_hir, cold_c_val) = independent_cold_build_av("swap-c", SRC_SWAP_C, &[])?;
            assert_eq!(vc, 9);
            assert_eq!(vc, cold_c_val);
            assert_eq!(pc.compiled.atom_text, cold_c_hir);
            Ok(())
        })
        .expect("v02 single-swap same-shape call target");
    }

    #[test]
    fn v03_cross_process_reopen_and_identity_invalidation() {
        let dirs = prepared_dirs();
        let plain = dirs.plain.clone();
        let aac = dirs.aac.clone();
        run_on_big_stack("m6-v03-reopen", move || {
            let app_plain = approve_assembled_profile("auto-plain", &plain)?;
            let app_aac = approve_assembled_profile("aac", &aac)?;
            let batch = observe_frontend_sources(&app_plain, &[("b3", SRC_B3), ("b4", SRC_B4)])?;
            let fe_plain = batch.frontend_identity.clone();
            let fe_aac = app_aac.frontend_identity("F")?;
            let facts_b3 = batch.cases.get("b3").unwrap().facts.clone();
            let facts_b4 = batch.cases.get("b4").unwrap().facts.clone();

            let work = scratch("m6-v03-xproc");
            let store_dir = work.join("store");
            std::fs::create_dir_all(&store_dir).map_err(|e| e.to_string())?;

            // Parent process seeds persisted S934 pages + reopen manifest
            {
                let mut svc = QueryService::open_persisted("app", "main", &store_dir, "p1477")?;
                let req = QueryServiceRequest::module_facts(
                    "parent-seed",
                    1,
                    "app",
                    "main",
                    "main.at",
                    1,
                    SRC_B3,
                    fe_plain.clone(),
                    facts_b3.clone(),
                    vec![],
                );
                let (resp, prod) = svc.execute_scalar_product(&req, None);
                assert_eq!(resp.outcome, ServiceOutcomeKind::Facts);
                assert_eq!(resp.counters.solver_runs, 3);
                let v = exec_checked_scalar_av("parent-b3", &prod.unwrap().compiled.checked)?;
                assert_eq!(v, 3);
            }

            // Child 1: Same request in a separate OS process -> read-only HIT (0 solver runs!)
            let req_same = QueryServiceRequest::module_facts(
                "child-same",
                2,
                "app",
                "main",
                "main.at",
                1,
                SRC_B3,
                fe_plain.clone(),
                facts_b3.clone(),
                vec![],
            );
            let out_same = spawn_reopen_child(
                &work,
                "same",
                &ReopenChildInput {
                    package: "app".into(),
                    module: "main".into(),
                    project: "p1477".into(),
                    store_dir: store_dir.display().to_string(),
                    read_only: true,
                    request: req_same,
                },
            );
            assert_eq!(out_same.response.outcome, ServiceOutcomeKind::Facts);
            assert_eq!(
                out_same.response.invalidation_summary,
                InvalidationReason::RestoredHit
            );
            assert_eq!(out_same.response.counters.solver_runs, 0);
            assert_eq!(out_same.response.counters.restored_hits, 3);
            assert!(!out_same.response.grants_execution_permit && !out_same.response.ct_executed);
            let (cold_hir, cold_val) = independent_cold_build_av("xproc-b3", SRC_B3, &[])?;
            assert_eq!(out_same.av_value, Some(cold_val));
            assert_eq!(out_same.atom_text.as_deref(), Some(cold_hir.as_str()));

            // Child 2: Changed capabilities -> read-only REFUSED (CapabilitiesChanged)
            let req_caps = QueryServiceRequest::module_facts(
                "child-caps",
                3,
                "app",
                "main",
                "main.at",
                1,
                SRC_B3,
                fe_plain.clone(),
                facts_b3.clone(),
                vec!["ac.runtime.text.v1".to_string()],
            );
            let out_caps = spawn_reopen_child(
                &work,
                "caps",
                &ReopenChildInput {
                    package: "app".into(),
                    module: "main".into(),
                    project: "p1477".into(),
                    store_dir: store_dir.display().to_string(),
                    read_only: true,
                    request: req_caps,
                },
            );
            assert_eq!(out_caps.response.outcome, ServiceOutcomeKind::Refused);
            assert_eq!(
                out_caps.response.invalidation_summary,
                InvalidationReason::CapabilitiesChanged
            );
            assert_eq!(out_caps.response.counters.restored_hits, 0);
            assert!(out_caps.av_value.is_none());

            // Child 3: Changed frontend identity (auto-plain -> aac) -> REFUSED
            let req_fe = QueryServiceRequest::module_facts(
                "child-fe",
                4,
                "app",
                "main",
                "main.at",
                1,
                SRC_B3,
                fe_aac,
                facts_b3.clone(),
                vec![],
            );
            let out_fe = spawn_reopen_child(
                &work,
                "fe",
                &ReopenChildInput {
                    package: "app".into(),
                    module: "main".into(),
                    project: "p1477".into(),
                    store_dir: store_dir.display().to_string(),
                    read_only: true,
                    request: req_fe,
                },
            );
            assert_eq!(out_fe.response.outcome, ServiceOutcomeKind::Refused);
            assert_eq!(
                out_fe.response.invalidation_summary,
                InvalidationReason::FrontendIdentityChanged
            );
            assert_eq!(out_fe.response.counters.restored_hits, 0);

            // Child 4: Wrong logical owner (`expected_owner = Some("ghost")`) -> REFUSED
            let mut req_owner = QueryServiceRequest::module_facts(
                "child-owner",
                5,
                "app",
                "main",
                "main.at",
                1,
                SRC_B3,
                fe_plain.clone(),
                facts_b3,
                vec![],
            );
            req_owner.expected_owner = Some("ghost".to_string());
            let out_owner = spawn_reopen_child(
                &work,
                "owner",
                &ReopenChildInput {
                    package: "app".into(),
                    module: "main".into(),
                    project: "p1477".into(),
                    store_dir: store_dir.display().to_string(),
                    read_only: true,
                    request: req_owner,
                },
            );
            assert_eq!(out_owner.response.outcome, ServiceOutcomeKind::Refused);
            assert_eq!(
                out_owner.response.invalidation_summary,
                InvalidationReason::OwnerMismatch
            );

            // Child 5: Body-only edit (`b: 3 -> 4`) in a fresh OS process reuses a & main
            //          from disk (2 restored hits) and solves ONLY b (1 solver run)!
            let req_b4 = QueryServiceRequest::module_facts(
                "child-b4",
                6,
                "app",
                "main",
                "main.at",
                2,
                SRC_B4,
                fe_plain,
                facts_b4,
                vec![],
            );
            let out_b4 = spawn_reopen_child(
                &work,
                "b4",
                &ReopenChildInput {
                    package: "app".into(),
                    module: "main".into(),
                    project: "p1477".into(),
                    store_dir: store_dir.display().to_string(),
                    read_only: false,
                    request: req_b4,
                },
            );
            assert_eq!(out_b4.response.outcome, ServiceOutcomeKind::Facts);
            assert_eq!(
                out_b4.response.counters.solver_runs, 1,
                "reopened body-only edit must solve ONLY `b`"
            );
            assert_eq!(out_b4.response.counters.restored_hits, 2);
            let (cold4_hir, cold4_val) = independent_cold_build_av("xproc-b4", SRC_B4, &[])?;
            assert_eq!(out_b4.av_value, Some(cold4_val));
            assert_eq!(out_b4.atom_text.as_deref(), Some(cold4_hir.as_str()));

            let _ = std::fs::remove_dir_all(&work);
            Ok(())
        })
        .expect("v03 cross-process reopen");
    }

    #[test]
    fn v03_cancel_late_arrival_and_recovery() {
        let dirs = prepared_dirs();
        let plain = dirs.plain.clone();
        run_on_big_stack("m6-v03-cancel", move || {
            let app_plain = approve_assembled_profile("auto-plain", &plain)?;
            let batch = observe_frontend_sources(
                &app_plain,
                &[("b3", SRC_B3), ("b4", SRC_B4), ("b7", SRC_B7)],
            )?;
            let fe = batch.frontend_identity.clone();
            let facts_b3 = batch.cases.get("b3").unwrap().facts.clone();
            let facts_b4 = batch.cases.get("b4").unwrap().facts.clone();
            let facts_b7 = batch.cases.get("b7").unwrap().facts.clone();

            let work = scratch("m6-v03-cancel");
            let store_dir = work.join("store");
            std::fs::create_dir_all(&store_dir).map_err(|e| e.to_string())?;
            let mut svc = QueryService::open_persisted("app", "main", &store_dir, "p1477")?;

            // 1. Seed gen=1 (b=3, AV == 3)
            let req1 = QueryServiceRequest::module_facts(
                "gen1-b3",
                1,
                "app",
                "main",
                "main.at",
                1,
                SRC_B3,
                fe.clone(),
                facts_b3.clone(),
                vec![],
            );
            let (r1, p1) = svc.execute_scalar_product(&req1, None);
            assert_eq!(r1.outcome, ServiceOutcomeKind::Facts);
            assert_eq!(
                exec_checked_scalar_av("c-b3", &p1.unwrap().compiled.checked)?,
                3
            );
            let page_b_gen1 = svc.last_good_page("b").unwrap().clone();

            // 2. Cancel before commit: prepare gen=2 (b=4), cancel flag = true
            let req2 = QueryServiceRequest::module_facts(
                "gen2-cancelled",
                2,
                "app",
                "main",
                "main.at",
                2,
                SRC_B4,
                fe.clone(),
                facts_b4.clone(),
                vec![],
            );
            let cand_cancel = svc
                .prepare_scalar_product(&req2, None)
                .expect("prepare before cancel");
            let cancel_flag = AtomicBool::new(true);
            let (rcan, pcan) = svc.commit_prepared(cand_cancel, Some(&cancel_flag));
            assert_eq!(rcan.outcome, ServiceOutcomeKind::Refused);
            assert_eq!(rcan.invalidation_summary, InvalidationReason::Cancelled);
            assert_eq!(rcan.publish_intent, ServicePublishIntent::RetainLastGood);
            assert!(pcan.is_none());
            assert_eq!(svc.last_good().unwrap().generation, 1);
            assert_eq!(svc.last_good_page("b").unwrap(), &page_b_gen1);

            // 3. Pre-cancelled execute also leaves gen=1 untouched
            let (rcan2, pcan2) =
                svc.execute_scalar_product(&req2, Some(Arc::new(AtomicBool::new(true))));
            assert_eq!(rcan2.outcome, ServiceOutcomeKind::Refused);
            assert_eq!(rcan2.invalidation_summary, InvalidationReason::Cancelled);
            assert!(pcan2.is_none());
            assert_eq!(svc.last_good().unwrap().generation, 1);

            // 4. Interleaved late arrival: prepare A at base=1, publish B at gen=2 (b=7),
            //    then late A arrives and MUST be rejected with StaleGeneration
            let cand_late = svc
                .prepare_scalar_product(&req2, None)
                .expect("prepare late candidate");
            let req_win = QueryServiceRequest::module_facts(
                "gen2-b7-winner",
                2,
                "app",
                "main",
                "main.at",
                3,
                SRC_B7,
                fe.clone(),
                facts_b7,
                vec![],
            );
            let (rwin, pwin) = svc.execute_scalar_product(&req_win, None);
            assert_eq!(rwin.outcome, ServiceOutcomeKind::Facts);
            assert_eq!(
                exec_checked_scalar_av("c-b7", &pwin.unwrap().compiled.checked)?,
                7
            );

            let (rlate, plate) = svc.commit_prepared(cand_late, None);
            assert_eq!(rlate.outcome, ServiceOutcomeKind::Refused);
            assert_eq!(
                rlate.invalidation_summary,
                InvalidationReason::StaleGeneration
            );
            assert_eq!(rlate.publish_intent, ServicePublishIntent::RetainLastGood);
            assert!(plate.is_none());
            assert_eq!(svc.last_good().unwrap().request_id, "gen2-b7-winner");

            // 5. Recovery / repair: submit fresh gen=3 (b=4) -> commits cleanly, AV == 4,
            //    and read-only reopen from disk verifies persisted gen=3 == 4!
            let req3 = QueryServiceRequest::module_facts(
                "gen3-b4-repair",
                3,
                "app",
                "main",
                "main.at",
                4,
                SRC_B4,
                fe.clone(),
                facts_b4.clone(),
                vec![],
            );
            let (r3, p3) = svc.execute_scalar_product(&req3, None);
            assert_eq!(r3.outcome, ServiceOutcomeKind::Facts);
            assert_eq!(
                exec_checked_scalar_av("c-b4", &p3.unwrap().compiled.checked)?,
                4
            );
            assert_eq!(svc.last_published_generation(), 3);

            let mut reopened = QueryService::open_persisted("app", "main", &store_dir, "p1477")?;
            let (r_ro, p_ro) = reopened.reopen_read_only(&req3);
            assert_eq!(r_ro.outcome, ServiceOutcomeKind::Facts);
            assert_eq!(r_ro.counters.solver_runs, 0);
            assert_eq!(
                exec_checked_scalar_av("c-b4-ro", &p_ro.unwrap().compiled.checked)?,
                4
            );

            // Also confirm stale gen=1 request against gen=3 service is dropped immediately
            let (r_stale_old, p_stale_old) = svc.execute_scalar_product(&req1, None);
            assert_eq!(r_stale_old.outcome, ServiceOutcomeKind::Refused);
            assert_eq!(
                r_stale_old.invalidation_summary,
                InvalidationReason::StaleGeneration
            );
            assert!(p_stale_old.is_none());

            let _ = std::fs::remove_dir_all(&work);
            Ok(())
        })
        .expect("v03 cancel late arrival and recovery");
    }

    #[test]
    fn v03_dependency_direction_and_real_caller_guard() {
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(|p| p.parent())
            .expect("repo root");

        // 1. Cargo L03 guard: `crates/source-query/Cargo.toml` must never depend upward
        let sq_cargo = std::fs::read_to_string(repo_root.join("crates/source-query/Cargo.toml"))
            .expect("read source-query Cargo.toml");
        for forbidden in [
            "ace-source-cte",
            "ace-av",
            "ace-native",
            "ace-lowering",
            "ace-abi",
            "ace-a2x-",
            "auto-host-runtime",
        ] {
            let deps_section = sq_cargo
                .split("[dependencies]")
                .nth(1)
                .unwrap_or("")
                .split("[dev-dependencies]")
                .next()
                .unwrap_or("");
            assert!(
                !deps_section
                    .lines()
                    .any(|l| l.trim_start().starts_with(forbidden)),
                "L03 violation: source-query Cargo.toml depends on `{forbidden}`"
            );
        }

        // 2. Real caller checks: `m5-semantic-modules/harness.rs` and this file both
        //    consume the extracted `m6_ft_adapter`!
        let harness_src = std::fs::read_to_string(
            repo_root.join("tests/aac-syntax/examples/m5-semantic-modules/harness.rs"),
        )
        .expect("read harness.rs");
        assert!(
            harness_src.contains("ace_aac_syntax_conformance::m6_ft_adapter"),
            "m5-semantic-modules/harness.rs must reuse m6_ft_adapter"
        );

        // 3. Auto reverse-edge check on synthetic reverse import
        let fake_rev = vec![(
            "semantic_frontend.at".to_string(),
            "use app.semantic_tree.row_count\n".to_string(),
        )];
        assert!(
            check_layer_direction_rules("F", &fake_rev, &[]).is_err(),
            "reverse edge semantic_frontend -> semantic_tree must be rejected"
        );
        let fake_id = vec![(
            "semantic_tree.at".to_string(),
            "use app.profile_identity.grammar_id\n".to_string(),
        )];
        assert!(
            check_layer_direction_rules("T", &fake_id, &TREE_STD_DEPS).is_err(),
            "closure module importing profile_identity must be rejected"
        );

        // 4. `bound_query_key` fail-closed empty frontend digest & distinctness
        let prog =
            ace_core::source::parse_program_with(SRC_B3, ace_core::source::SourceProfile::Scalar)
                .expect("parse");
        let sess = ace_source_query::SourceQuerySession::new("app", "main");
        let k = sess.body_key(&prog, "a").expect("key");
        assert_eq!(
            bound_query_key(&k, ""),
            "",
            "empty frontend id fails closed"
        );
        assert_ne!(
            bound_query_key(&k, "fe-aac"),
            bound_query_key(&k, "fe-plain"),
            "distinct frontends must produce distinct bound query keys"
        );
    }

    #[test]
    fn v03_cross_process_reopen_worker() {
        if std::env::var("M6_CROSS_PROC_REOPEN").ok().as_deref() == Some("1") {
            run_reopen_child_from_env().expect("child reopen execution");
            return;
        }
        // Standalone test when invoked directly by `cargo test`: verify persisted
        // checksum tamper detection (`CorruptStore`) and clean refusal without panic.
        let work = scratch("m6-v03-corrupt");
        let store_dir = work.join("store");
        std::fs::create_dir_all(&store_dir).expect("mkdir");
        let manifest_path = store_dir.join(SERVICE_REOPEN_RECORD_FILE);
        std::fs::write(
            &manifest_path,
            b"{\"payload_blake3\":\"0000\",\"manifest\":{}}",
        )
        .expect("write corrupt manifest");

        let fe = FrontendIdentityBinding {
            config: "auto-plain".into(),
            profile: "auto".into(),
            layer: "F".into(),
            frontend_id: "generated-auto-av".into(),
            grammar_name: "auto-source/auto".into(),
            grammar_id: "gid-test".into(),
            source_hash: "sh-test".into(),
            domain_map_hash: "dmh-test".into(),
            modules_digest: "md-test".into(),
            contract_version: 2,
            codec_version: 6,
        };
        let facts = ace_source_query::service::FrontendSourceFacts {
            layer: "F".into(),
            source_sha256: ace_core::runtime_contract::sha256_hex(SRC_B3.as_bytes()),
            row_count: 1,
            functions: Vec::new(),
            syntax_diagnostics: Vec::new(),
        };
        let req = QueryServiceRequest::module_facts(
            "corrupt-check",
            1,
            "app",
            "main",
            "main.at",
            1,
            SRC_B3,
            fe,
            facts,
            vec![],
        );
        let mut svc =
            QueryService::open_persisted("app", "main", &store_dir, "p1477").expect("open");
        let (resp, prod) = svc.reopen_read_only(&req);
        assert_eq!(resp.outcome, ServiceOutcomeKind::Refused);
        assert_eq!(resp.invalidation_summary, InvalidationReason::CorruptStore);
        assert!(prod.is_none());
        let _ = std::fs::remove_dir_all(&work);
    }
}
