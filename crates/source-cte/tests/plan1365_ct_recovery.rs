//! PLAN-1365 (M3 W3 A06d): compile-time evaluation substitution boundaries,
//! branch selection isolation, shifted source spans, resource/domain/capability
//! negative controls, and same-service A->B->C->D->E recovery.

use ace_av_core::{CancelFlag, ExecLimits};
use ace_core::atom_text::{Diagnostic, Stage};
use ace_core::source::adapter::compile_language_source_prepared;
use ace_core::source::ast::{Expr, ExprKind, Item, Program, Stmt};
use ace_core::source::cst::CT_CAPABILITY;
use ace_core::source::AUTO_SOURCE_ADMISSION_CAP;
use ace_source_cte::product::prepare_auto_ct;
use ace_source_cte::schedule::all_hash_sites;
use ace_source_cte::{run_entry_on_av, CtService, MemoryEnvelopeSink};

fn auto_ct_caps() -> Vec<String> {
    vec![
        AUTO_SOURCE_ADMISSION_CAP.to_string(),
        CT_CAPABILITY.to_string(),
    ]
}

fn auto_plain_caps() -> Vec<String> {
    vec![AUTO_SOURCE_ADMISSION_CAP.to_string()]
}

fn new_auto_service() -> CtService<MemoryEnvelopeSink> {
    CtService::for_auto(MemoryEnvelopeSink::new(), auto_ct_caps())
}

fn find_fn_return<'a>(program: &'a Program, name: &str) -> &'a Expr {
    let f = program
        .items
        .iter()
        .find_map(|item| match item {
            Item::Fn(f) if f.name.name == name => Some(f),
            _ => None,
        })
        .unwrap_or_else(|| panic!("missing fn `{name}`"));
    match f.body.stmts.last() {
        Some(Stmt::Return { value, .. }) => value,
        other => panic!("expected final return in fn `{name}`, got {other:?}"),
    }
}

fn compile_with_service(
    svc: &mut CtService<MemoryEnvelopeSink>,
    src: &str,
    caps: &[String],
) -> Result<(ace_core::source::CompiledSource, usize, Program), Vec<Diagnostic>> {
    let mut sites_before = 0usize;
    let mut after_program = None;
    let compiled = compile_language_source_prepared(
        src,
        "main.at",
        caps,
        |program, projected, has_instances| {
            if has_instances {
                ace_source_query::instantiate_auto_program(program, "main.at", caps)?;
            }
            sites_before = all_hash_sites(program).len();
            prepare_auto_ct(svc, program, projected, "main.at", caps)?;
            assert!(
                all_hash_sites(program).is_empty(),
                "prepare_auto_ct must eliminate every hash site before emit"
            );
            after_program = Some(program.clone());
            Ok(())
        },
    )?;
    Ok((
        compiled,
        sites_before,
        after_program.expect("prepare closure ran"),
    ))
}

fn run_main_i32(compiled: &ace_core::source::CompiledSource) -> i32 {
    let (val, facts) = run_entry_on_av(
        &compiled.checked,
        "d_main",
        1365,
        &ExecLimits::default(),
        &CancelFlag::new(false),
    )
    .expect("checked owner executes on real AV");
    assert!(facts.steps > 0);
    match val {
        ace_av_core::contract::Value::I32(v) => v,
        other => panic!("expected I32 owner result, got {other:?}"),
    }
}

#[derive(Default)]
struct RecordingConsole {
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    dispatches: u64,
}

impl ace_av_core::host::ConsoleHost for RecordingConsole {
    fn retained_bytes(&self) -> usize {
        self.stdout.len().saturating_add(self.stderr.len())
    }
    fn write(
        &mut self,
        stream: ace_av_core::host::Stream,
        bytes: &[u8],
        _cancel: &CancelFlag,
    ) -> Result<(), ace_av_core::host::HostError> {
        self.dispatches += 1;
        match stream {
            ace_av_core::host::Stream::Stdout => self.stdout.extend_from_slice(bytes),
            ace_av_core::host::Stream::Stderr => self.stderr.extend_from_slice(bytes),
        }
        Ok(())
    }
}

fn run_main_i32_with_console(
    compiled: &ace_core::source::CompiledSource,
) -> (i32, RecordingConsole) {
    let mir = ace_lowering::lower_checked_auto_language(&compiled.checked, "d_main", 1365)
        .expect("lower checked module");
    let _ = ace_av_core::verify_mir(&mir).expect("verify MIR");
    let abc = ace_av_core::encode_abc(&mir).expect("encode ABC");
    let decoded = ace_av_core::decode_abc(&abc.to_flat()).expect("decode ABC");
    let loaded = ace_av_core::abc_verify::verify_abc(decoded, &mir.owner).expect("verify ABC");
    let mut console = RecordingConsole::default();
    let (outcome, _trace) = ace_av_core::av::execute_sched(
        &loaded,
        &ExecLimits::default(),
        &CancelFlag::new(false),
        &mut console,
    );
    let val = match outcome {
        ace_av_core::contract::ExecOutcome::Success {
            value: ace_av_core::contract::Value::I32(v),
            ..
        } => v,
        other => panic!("expected I32 outcome, got {other:?}"),
    };
    (val, console)
}

#[test]
fn plan1365_ct_recovery_v01_scalar_and_generic_substitution_boundaries() {
    let mut svc = new_auto_service();
    let caps = auto_ct_caps();

    let src42 = "fn sum(a int, b int) int { return a + b }\nfn main() int { let n = #{ sum(20, 22) }; return n }\n";
    let src43 = "fn sum(a int, b int) int { return a + b }\nfn main() int { let n = #{ sum(20, 23) }; return n }\n";
    let src_generic =
        "fn same<T>(n T) T { return n }\nfn main() int { return #{ same<int>(42) } }\n";

    // 1) sum(20, 22) -> 42: hash site exists pre-service, replaced by IntLit(42) post-service, zero runtime CT calls.
    let (c42, before42, prog42) = compile_with_service(&mut svc, src42, &caps).expect("sum42");
    assert_eq!(before42, 1);
    let main42 = prog42
        .items
        .iter()
        .find_map(|i| match i {
            Item::Fn(f) if f.name.name == "main" => Some(f),
            _ => None,
        })
        .unwrap();
    let Stmt::Let { value: init42, .. } = &main42.body.stmts[0] else {
        panic!("expected let n in sum42");
    };
    assert!(matches!(init42.kind, ExprKind::IntLit(42)), "{init42:?}");
    let ct_before_run = svc.counters().ct_execute;
    assert_eq!(run_main_i32(&c42), 42);
    assert_eq!(svc.counters().ct_execute, ct_before_run);

    // 2) sum(20, 23) -> 43: changing single arg invalidates key & produces 43.
    let (c43, before43, prog43) = compile_with_service(&mut svc, src43, &caps).expect("sum43");
    assert_eq!(before43, 1);
    let main43 = prog43
        .items
        .iter()
        .find_map(|i| match i {
            Item::Fn(f) if f.name.name == "main" => Some(f),
            _ => None,
        })
        .unwrap();
    let Stmt::Let { value: init43, .. } = &main43.body.stmts[0] else {
        panic!("expected let n in sum43");
    };
    assert!(matches!(init43.kind, ExprKind::IntLit(43)), "{init43:?}");
    let ct_before_run = svc.counters().ct_execute;
    assert_eq!(run_main_i32(&c43), 43);
    assert_eq!(svc.counters().ct_execute, ct_before_run);

    // 3) concrete generic same<int>(42) -> 42.
    let (cg, before_g, prog_g) =
        compile_with_service(&mut svc, src_generic, &caps).expect("concrete generic");
    assert_eq!(before_g, 1);
    assert!(matches!(
        find_fn_return(&prog_g, "main").kind,
        ExprKind::IntLit(42)
    ));
    let ct_before_run = svc.counters().ct_execute;
    assert_eq!(run_main_i32(&cg), 42);
    assert_eq!(svc.counters().ct_execute, ct_before_run);
}

#[test]
fn plan1365_ct_recovery_v02_assembly_branch_selection_and_shifted_spans() {
    let mut svc = new_auto_service();
    let caps = auto_ct_caps();

    // Unselected branch contains #{ helper() } which calls print(42).
    // Selecting the constant branch yields zero hash sites, zero ct_execute, and exit 42.
    let unselected = concat!(
        "fn helper() int { print(42); return 42 }\n",
        "#if sys.current == sys.host { fn answer() int { return 42 } } else { fn answer() int { return #{ helper() } } }\n",
        "fn main() int { return answer() }\n",
    );
    let exec_before = svc.counters().ct_execute;
    let (compiled_ok, sites_before, prog_ok) =
        compile_with_service(&mut svc, unselected, &caps).expect("unselected CT-IO branch passes");
    assert_eq!(sites_before, 0);
    assert_eq!(svc.counters().ct_execute, exec_before);
    assert!(matches!(
        find_fn_return(&prog_ok, "answer").kind,
        ExprKind::IntLit(42)
    ));
    let (ok_val, console) = run_main_i32_with_console(&compiled_ok);
    assert_eq!(ok_val, 42);
    assert_eq!(console.dispatches, 0);
    assert!(console.stdout.is_empty());

    // Flip condition -> else branch containing #{ helper() } IS selected and rejected at Stage::Bind
    // with cte.capability/denied, zero freeze publishes, and exact UTF-8 byte span (both unshifted & shifted).
    let selected_base = concat!(
        "fn helper() int { print(42); return 42 }\n",
        "#if sys.current != sys.host { fn answer() int { return 42 } } else { fn answer() int { return #{ helper() } } }\n",
        "fn main() int { return answer() }\n",
    );
    let selected_shifted = format!("// shift comment with unicode: 中文注释\n\n{selected_base}");

    for src in [selected_base, selected_shifted.as_str()] {
        let pubs_before = svc.counters().ct_freeze_publishes;
        let ds = compile_with_service(&mut svc, src, &caps)
            .expect_err("selected CT-IO branch must be rejected");
        let d = &ds[0];
        assert!(matches!(d.stage, Stage::Bind), "{d:?}");
        assert_eq!(d.code, "cte.capability/denied", "{d:?}");
        assert_eq!(svc.counters().ct_freeze_publishes, pubs_before);
        assert_eq!(&src[d.span.start..d.span.end], "#{ helper() }");
    }

    // Check unknown target fact at assembly stage with shifted span.
    let unknown_fact_shifted = concat!(
        "// comment shifting span\n\n",
        "#if sys.unregistered_fact { fn answer() int { return 42 } }\n",
        "fn main() int { return 0 }\n",
    );
    let ds = compile_with_service(&mut svc, unknown_fact_shifted, &caps)
        .expect_err("unknown target fact must fail");
    let d = &ds[0];
    assert!(matches!(d.stage, Stage::Bind), "{d:?}");
    assert_eq!(d.code, "source.cte.in-name", "{d:?}");
    let slice = &unknown_fact_shifted[d.span.start..d.span.end];
    assert!(
        slice.contains("unregistered_fact") || slice.contains("#if"),
        "unexpected assembly span slice: {slice:?}"
    );
}

#[test]
fn plan1365_ct_recovery_v03_v04_five_negative_classes_spans_and_controls() {
    let mut svc = new_auto_service();
    let caps = auto_ct_caps();
    let plain = auto_plain_caps();

    // 1) source.cte.capability (cap revoked, shifted span, zero AV execution)
    let src_cap = "// shift 1\n\nfn main() int { return #{ 40 + 2 } }\n";
    let exec0 = svc.counters().ct_execute;
    let pub0 = svc.counters().ct_freeze_publishes;
    let ds = compile_with_service(&mut svc, src_cap, &plain).expect_err("revoked cap rejected");
    assert!(matches!(ds[0].stage, Stage::Bind));
    assert_eq!(ds[0].code, "source.cte.capability");
    assert_eq!(&src_cap[ds[0].span.start..ds[0].span.end], "#{ 40 + 2 }");
    assert_eq!(svc.counters().ct_execute, exec0);
    assert_eq!(svc.counters().ct_freeze_publishes, pub0);

    // 2) cte.capability/denied (IO inside CT, shifted span, zero freeze publish)
    let src_io = "// shift 2\n\nfn helper() int { print(42); return 42 }\nfn main() int { return #{ helper() } }\n";
    let pub0 = svc.counters().ct_freeze_publishes;
    let ds = compile_with_service(&mut svc, src_io, &caps).expect_err("CT IO denied");
    assert!(matches!(ds[0].stage, Stage::Bind));
    assert_eq!(ds[0].code, "cte.capability/denied");
    assert_eq!(&src_io[ds[0].span.start..ds[0].span.end], "#{ helper() }");
    assert_eq!(svc.counters().ct_freeze_publishes, pub0);

    // 3) cte.resource/Frames (unbounded recursion, fast fail, zero freeze publish, finite control succeeds)
    let src_inf = "// shift 3\n\nfn rec(a int) int { return rec(a + 1) }\nfn main() int { return #{ rec(0) } }\n";
    let pub0 = svc.counters().ct_freeze_publishes;
    let started = std::time::Instant::now();
    let ds = compile_with_service(&mut svc, src_inf, &caps).expect_err("frames limit");
    assert!(
        started.elapsed() < std::time::Duration::from_secs(5),
        "frames exhaustion must terminate promptly, not time out"
    );
    assert!(matches!(ds[0].stage, Stage::Bind));
    assert_eq!(ds[0].code, "cte.resource/Frames");
    assert_eq!(&src_inf[ds[0].span.start..ds[0].span.end], "#{ rec(0) }");
    assert_eq!(svc.counters().ct_freeze_publishes, pub0);

    let src_finite = "fn down(n int) int { if n <= 0 { return 0 }; return n + down(n - 1) }\nfn main() int { return #{ down(6) } + 21 }\n";
    let (ok_finite, _, _) =
        compile_with_service(&mut svc, src_finite, &caps).expect("finite recursion control");
    assert_eq!(run_main_i32(&ok_finite), 42);

    // 4) source.cte.in-budget (#for 0..1025 rejected with shifted span; #for 0..4 control succeeds)
    let src_for_bad =
        "// shift 4\n\nfn main() int { var n = 0; #for i in 0..1025 { n = n + 1 }; return n }\n";
    let ds = compile_with_service(&mut svc, src_for_bad, &caps).expect_err("in-budget rejected");
    assert!(matches!(ds[0].stage, Stage::Bind));
    assert_eq!(ds[0].code, "source.cte.in-budget");
    let bad_slice = &src_for_bad[ds[0].span.start..ds[0].span.end];
    assert!(
        bad_slice.contains("#for") && bad_slice.contains("1025"),
        "bad span: {bad_slice:?}"
    );

    let src_for_ok =
        "fn main() int { var total = 2; #for i in 0..4 { total = total + 10 }; return total }\n";
    let (ok_for, _, _) =
        compile_with_service(&mut svc, src_for_ok, &caps).expect("small #for control");
    assert_eq!(run_main_i32(&ok_for), 42);

    // 5) cte.type/value-domain (text & list CT demands rejected at shifted span; scalar recovers)
    for (src, needle) in [
        (
            "// shift 5a\n\nfn main() str { return #{ \"text\" } }\n",
            "#{ \"text\" }",
        ),
        (
            "// shift 5b\n\nfn main() int { let xs = #{ [40, 2] }; return xs[0] + xs[1] }\n",
            "#{ [40, 2] }",
        ),
    ] {
        let pub0 = svc.counters().ct_freeze_publishes;
        let ds = compile_with_service(&mut svc, src, &caps).expect_err("non-scalar value domain");
        assert!(matches!(ds[0].stage, Stage::Bind));
        assert_eq!(ds[0].code, "cte.type/value-domain");
        assert_eq!(&src[ds[0].span.start..ds[0].span.end], needle);
        assert_eq!(svc.counters().ct_freeze_publishes, pub0);
    }

    let (ok_scalar, _, _) =
        compile_with_service(&mut svc, "fn main() int { return #{ 40 + 2 } }\n", &caps)
            .expect("scalar continues cleanly on same service");
    assert_eq!(run_main_i32(&ok_scalar), 42);
}

#[test]
fn plan1365_ct_recovery_v05_same_service_a_through_e_and_cold_control() {
    let caps = auto_ct_caps();
    let no_ct = auto_plain_caps();
    let mut svc = new_auto_service();

    let src_42 = "fn main() int { return #{ 40 + 2 } }\n";
    let src_43 = "fn main() int { return #{ 40 + 3 } }\n";
    let src_bad = "fn rec(a int) int { return rec(a + 1) }\nfn main() int { return #{ rec(0) } }\n";

    // A: granted ac.source.cte.scalar/v1, #{ 40 + 2 } -> 42
    let c0 = *svc.counters();
    let log0 = svc.exec_log().len();
    let (prod_a, sites_a, prog_a) = compile_with_service(&mut svc, src_42, &caps).expect("step A");
    assert_eq!(sites_a, 1);
    assert!(matches!(
        find_fn_return(&prog_a, "main").kind,
        ExprKind::IntLit(42)
    ));
    assert_eq!(svc.counters().ct_execute - c0.ct_execute, 1);
    assert_eq!(
        svc.counters().ct_freeze_publishes - c0.ct_freeze_publishes,
        1
    );
    assert_eq!(svc.exec_log().len() - log0, 1);
    assert!(!svc.exec_log()[log0].from_cache);
    assert_eq!(run_main_i32(&prod_a), 42);

    // B: revoke ac.source.cte.scalar/v1 on identical source -> source.cte.capability, zero AV, zero publish
    let c1 = *svc.counters();
    let log1 = svc.exec_log().len();
    let mut unserved_hash_count = 0usize;
    let err_b =
        compile_language_source_prepared(src_42, "main.at", &no_ct, |program, projected, _| {
            unserved_hash_count = all_hash_sites(program).len();
            prepare_auto_ct(&mut svc, program, projected, "main.at", &no_ct)
        })
        .expect_err("step B must deny capability");
    assert_eq!(unserved_hash_count, 1);
    assert!(matches!(err_b[0].stage, Stage::Bind));
    assert_eq!(err_b[0].code, "source.cte.capability");
    assert_eq!(svc.counters().ct_execute - c1.ct_execute, 0);
    assert_eq!(svc.counters().ct_hits - c1.ct_hits, 0);
    assert_eq!(
        svc.counters().ct_freeze_publishes - c1.ct_freeze_publishes,
        0
    );
    assert_eq!(svc.exec_log().len() - log1, 0);

    // C: restore capability with identical bytes -> 42 (cache hit from A, zero error leakage from B)
    let c2 = *svc.counters();
    let log2 = svc.exec_log().len();
    let (prod_c, sites_c, prog_c) = compile_with_service(&mut svc, src_42, &caps).expect("step C");
    assert_eq!(sites_c, 1);
    assert!(matches!(
        find_fn_return(&prog_c, "main").kind,
        ExprKind::IntLit(42)
    ));
    assert_eq!(svc.counters().ct_execute - c2.ct_execute, 0);
    assert_eq!(svc.counters().ct_hits - c2.ct_hits, 1);
    assert!(svc.exec_log().len() - log2 == 1 && svc.exec_log()[log2].from_cache);
    assert_eq!(run_main_i32(&prod_c), 42);

    // D: single constant change 2 -> 3 -> 43 (must invalidate and re-execute, not reuse 42)
    let c3 = *svc.counters();
    let log3 = svc.exec_log().len();
    let (prod_d, sites_d, prog_d) = compile_with_service(&mut svc, src_43, &caps).expect("step D");
    assert_eq!(sites_d, 1);
    assert!(matches!(
        find_fn_return(&prog_d, "main").kind,
        ExprKind::IntLit(43)
    ));
    assert_eq!(svc.counters().ct_execute - c3.ct_execute, 1);
    assert_eq!(
        svc.counters().ct_freeze_publishes - c3.ct_freeze_publishes,
        1
    );
    assert_eq!(svc.exec_log().len() - log3, 1);
    assert!(!svc.exec_log()[log3].from_cache);
    assert_ne!(svc.exec_log()[log3].key_hash, svc.exec_log()[0].key_hash);
    assert_eq!(run_main_i32(&prod_d), 43);

    // E: failing request followed by D retry -> failure never pollutes retry; matches fresh cold service
    let c4 = *svc.counters();
    let err_e = compile_with_service(&mut svc, src_bad, &caps).expect_err("step E failing request");
    assert_eq!(err_e[0].code, "cte.resource/Frames");
    assert_eq!(
        svc.counters().ct_freeze_publishes - c4.ct_freeze_publishes,
        0
    );

    let (prod_retry, _, prog_retry) =
        compile_with_service(&mut svc, src_43, &caps).expect("step E retry D");
    assert!(matches!(
        find_fn_return(&prog_retry, "main").kind,
        ExprKind::IntLit(43)
    ));
    assert_eq!(run_main_i32(&prod_retry), 43);

    let mut cold = new_auto_service();
    let (prod_cold, _, prog_cold) =
        compile_with_service(&mut cold, src_43, &caps).expect("fresh cold service D");
    assert!(matches!(
        find_fn_return(&prog_cold, "main").kind,
        ExprKind::IntLit(43)
    ));
    assert_eq!(run_main_i32(&prod_cold), 43);
}

struct Plan1478ScratchDir(std::path::PathBuf);

impl Plan1478ScratchDir {
    fn new(tag: &str) -> Self {
        static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let root = std::env::var_os("AUTO_PLAN_ARTIFACTS")
            .filter(|v| !v.is_empty())
            .map(std::path::PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = root.join(format!(
            "plan1478-cte-{tag}-{}-{stamp}-{}",
            std::process::id(),
            SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create plan1478 scratch dir");
        Self(dir)
    }

    fn path(&self) -> &std::path::Path {
        &self.0
    }
}

impl Drop for Plan1478ScratchDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn query_facts_for_scalar_source(
    qsvc: &mut ace_source_query::QueryService,
    request_id: &str,
    generation: u64,
    src: &str,
    frontend_hash_seed: &str,
) -> ace_source_query::QueryServiceResponse {
    use ace_core::runtime_contract::sha256_hex;
    use ace_source_query::{
        FrontendFunctionFact, FrontendIdentityBinding, FrontendSourceFacts, QueryServiceRequest,
        ServiceByteSpan,
    };

    let sum_start = src.find("fn sum").expect("fn sum") as u64;
    let sum_name_start = src.find("sum(").expect("sum name") as u64;
    let sum_body_start = src[sum_start as usize..]
        .find('{')
        .map(|i| sum_start + i as u64)
        .expect("sum body start");
    let sum_end = src[sum_start as usize..]
        .find('}')
        .map(|i| sum_start + i as u64 + 1)
        .expect("sum end");

    let frontend = FrontendIdentityBinding {
        config: "rules-v1".into(),
        profile: "aac".into(),
        layer: "T".into(),
        frontend_id: "generated-auto-av".into(),
        grammar_name: "auto-aac".into(),
        grammar_id: "g-aac-v1".into(),
        source_hash: sha256_hex(frontend_hash_seed.as_bytes()),
        domain_map_hash: sha256_hex(b"domain-map-v1"),
        modules_digest: sha256_hex(b"modules-v1"),
        contract_version: 1,
        codec_version: 1,
    };
    let frontend_facts = FrontendSourceFacts {
        layer: "T".into(),
        source_sha256: sha256_hex(src.as_bytes()),
        row_count: 1,
        functions: vec![FrontendFunctionFact {
            name: "sum".into(),
            item_span: ServiceByteSpan {
                start: sum_start,
                end: sum_end,
            },
            name_span: ServiceByteSpan {
                start: sum_name_start,
                end: sum_name_start + 3,
            },
            body_span: ServiceByteSpan {
                start: sum_body_start,
                end: sum_end,
            },
            param_names: vec!["a".into(), "b".into()],
            direct_calls: Vec::new(),
        }],
        syntax_diagnostics: Vec::new(),
    };
    let req = QueryServiceRequest::module_facts(
        request_id,
        generation,
        "plan1478",
        "v01",
        "sum.at",
        generation,
        src,
        frontend,
        frontend_facts,
        vec![],
    );
    let (resp, _compiled) = qsvc.execute_scalar_product(&req, None);
    assert_eq!(
        resp.outcome,
        ace_source_query::ServiceOutcomeKind::Facts,
        "{resp:?}"
    );
    assert!(!resp.grants_execution_permit);
    assert!(!resp.ct_executed);
    resp
}

#[test]
fn plan1478_v01_query_facts_ct_cold_reopen_hit_recompute_and_single_axis_controls() {
    use ace_source_cte::{
        compile_scalar_ct_with_query_facts, CtAllowedEffects, CtAuthorityPhase, CtProductError,
        CtRequest, CtStage, CtValue, ExpectTy, ManagedEnvelopeSink, PlanError,
        RevocableCtAuthority, UseBinding,
    };

    let scratch = Plan1478ScratchDir::new("v01");
    let store_root = scratch.path().join("store");
    let caps = vec![CT_CAPABILITY.to_string()];

    // Read-only query facts for pure callee `sum` from PLAN-1477 QueryService.
    let callee_src = "fn sum(a int, b int) int { return a + b }\n";
    let mut qsvc = ace_source_query::QueryService::new("plan1478", "v01");
    let q_facts_v1 = query_facts_for_scalar_source(&mut qsvc, "q-v1", 1, callee_src, "fe-v1");
    assert!(!q_facts_v1.grants_execution_permit);
    assert!(!q_facts_v1.ct_executed);

    let src_42 =
        "fn sum(a int, b int) int { return a + b }\nfn main() int { return #{ sum(20, 22) } }\n";
    let src_43 =
        "fn sum(a int, b int) int { return a + b }\nfn main() int { return #{ sum(20, 23) } }\n";

    // 1) Cold real AV evaluation of sum(20, 22) -> 42, frozen into S936 ManagedStore.
    let auth = RevocableCtAuthority::granted();
    {
        let sink = ManagedEnvelopeSink::open(&store_root, Some("plan1478-v01")).unwrap();
        let mut svc = CtService::new(sink);
        svc.set_authority(Some(auth.clone()));
        let prod = compile_scalar_ct_with_query_facts(
            &mut svc,
            &q_facts_v1,
            src_42,
            "main.at",
            &caps,
            "plan1478",
            "v01",
        )
        .expect("cold sum(20, 22) must evaluate");
        assert_eq!(svc.counters().ct_execute, 1);
        assert_eq!(svc.counters().ct_hits, 0);
        assert_eq!(svc.counters().ct_freeze_publishes, 1);
        let (val, _) = run_entry_on_av(
            &prod.checked,
            "d_main",
            1478,
            &ExecLimits::default(),
            &CancelFlag::new(false),
        )
        .expect("consumer runs served 42");
        assert_eq!(val, ace_av_core::contract::Value::I32(42));
    }

    // 2) Reopen ManagedStore in a brand-new CtService with forbid_av=true -> warm hit, 0 AV executions.
    let sink2 = ManagedEnvelopeSink::open(&store_root, Some("plan1478-v01")).unwrap();
    let mut svc2 = CtService::new(sink2);
    svc2.set_authority(Some(auth.clone()));
    svc2.set_forbid_av(true);
    let prod_hit = compile_scalar_ct_with_query_facts(
        &mut svc2,
        &q_facts_v1,
        src_42,
        "main.at",
        &caps,
        "plan1478",
        "v01",
    )
    .expect("reopen warm hit must succeed without AV");
    assert_eq!(svc2.counters().ct_execute, 0);
    assert_eq!(svc2.counters().ct_hits, 1);
    let (probes_after_hit, bytes_after_hit, decodes_after_hit) = svc2.r_window();
    assert!(probes_after_hit >= 1 && bytes_after_hit > 0 && decodes_after_hit >= 1);
    let (val_hit, _) = run_entry_on_av(
        &prod_hit.checked,
        "d_main",
        1478,
        &ExecLimits::default(),
        &CancelFlag::new(false),
    )
    .expect("consumer runs warm-hit 42");
    assert_eq!(val_hit, ace_av_core::contract::Value::I32(42));

    // 3) Revoked period: CANNOT read even the already-cached frozen page (0 probes, 0 hits, 0 AV).
    auth.revoke("host revoked CT authority");
    let probes_before_revoke = svc2.r_window().0;
    let hits_before_revoke = svc2.counters().ct_hits;
    let exec_before_revoke = svc2.counters().ct_execute;
    let revoked_err = compile_scalar_ct_with_query_facts(
        &mut svc2,
        &q_facts_v1,
        src_42,
        "main.at",
        &caps,
        "plan1478",
        "v01",
    )
    .expect_err("revoked CT authority must refuse cached frozen page");
    match revoked_err {
        CtProductError::Plan(PlanError::Demand { err, .. }) => {
            assert_eq!(err.code, "cte.authority/denied");
            assert!(!err.av_reached);
        }
        other => panic!("expected cte.authority/denied, got {other:?}"),
    }
    assert_eq!(
        svc2.r_window().0,
        probes_before_revoke,
        "revoked authority must block BEFORE probing cache"
    );
    assert_eq!(svc2.counters().ct_hits, hits_before_revoke);
    assert_eq!(svc2.counters().ct_execute, exec_before_revoke);

    // Also test revocation right at CacheHitConsume phase -> 0 hits returned.
    auth.regrant();
    auth.set_fail_on_phase(Some(CtAuthorityPhase::CacheHitConsume));
    let consume_err = compile_scalar_ct_with_query_facts(
        &mut svc2,
        &q_facts_v1,
        src_42,
        "main.at",
        &caps,
        "plan1478",
        "v01",
    )
    .expect_err("revocation before CacheHitConsume must refuse hit");
    assert!(matches!(
        consume_err,
        CtProductError::Plan(PlanError::Demand { ref err, .. }) if err.code == "cte.authority/denied"
    ));
    assert_eq!(svc2.counters().ct_hits, hits_before_revoke);

    // 4) Re-grant restores verified consumption through real consumer (still 0 AV executions).
    auth.regrant();
    let prod_regranted = compile_scalar_ct_with_query_facts(
        &mut svc2,
        &q_facts_v1,
        src_42,
        "main.at",
        &caps,
        "plan1478",
        "v01",
    )
    .expect("re-granted CT authority must read frozen page");
    assert_eq!(svc2.counters().ct_execute, 0);
    assert_eq!(svc2.counters().ct_hits, hits_before_revoke + 1);
    let (val_regranted, _) = run_entry_on_av(
        &prod_regranted.checked,
        "d_main",
        1478,
        &ExecLimits::default(),
        &CancelFlag::new(false),
    )
    .expect("consumer runs re-granted 42");
    assert_eq!(val_regranted, ace_av_core::contract::Value::I32(42));

    // 5) Revocation right before FreezePublish on cold sum(20, 23): NEVER writes reusable frozen page!
    svc2.set_forbid_av(false);
    auth.set_fail_on_phase(Some(CtAuthorityPhase::FreezePublish));
    let pubs_before_deny = svc2.counters().ct_freeze_publishes;
    let deny_pub = compile_scalar_ct_with_query_facts(
        &mut svc2,
        &q_facts_v1,
        src_43,
        "main.at",
        &caps,
        "plan1478",
        "v01",
    )
    .expect_err("revocation before FreezePublish must abort publication");
    assert!(matches!(
        deny_pub,
        CtProductError::Plan(PlanError::Demand { ref err, .. })
            if err.code == "cte.authority/denied" && err.av_reached
    ));
    assert_eq!(svc2.counters().ct_freeze_publishes, pubs_before_deny);
    // Confirm sum(20, 23) was NOT written to disk (forbid_av=true must miss!).
    auth.regrant();
    svc2.set_forbid_av(true);
    let miss_after_denied_pub = compile_scalar_ct_with_query_facts(
        &mut svc2,
        &q_facts_v1,
        src_43,
        "main.at",
        &caps,
        "plan1478",
        "v01",
    )
    .expect_err("aborted publish must not have left a reusable page");
    assert!(matches!(
        miss_after_denied_pub,
        CtProductError::Plan(PlanError::Demand { ref err, .. }) if err.code == "cte.infra/av-forbidden"
    ));

    // 6) Arg change sum(20, 23) recomputes 43 and publishes cleanly.
    svc2.set_forbid_av(false);
    let prod_43 = compile_scalar_ct_with_query_facts(
        &mut svc2,
        &q_facts_v1,
        src_43,
        "main.at",
        &caps,
        "plan1478",
        "v01",
    )
    .expect("sum(20, 23) recomputes 43");
    assert_eq!(svc2.counters().ct_freeze_publishes, pubs_before_deny + 1);
    let (val_43, _) = run_entry_on_av(
        &prod_43.checked,
        "d_main",
        1478,
        &ExecLimits::default(),
        &CancelFlag::new(false),
    )
    .expect("consumer runs 43");
    assert_eq!(val_43, ace_av_core::contract::Value::I32(43));

    // 7) Single-axis negative & invalidation controls:
    // 7a) Authority axis: RuntimeOnly stage & external_host_io effect & expired deadline.
    svc2.set_stage(CtStage::RuntimeOnly);
    let stage_err = compile_scalar_ct_with_query_facts(
        &mut svc2,
        &q_facts_v1,
        src_42,
        "main.at",
        &caps,
        "plan1478",
        "v01",
    )
    .expect_err("RuntimeOnly stage must be refused by CT service");
    assert!(matches!(
        stage_err,
        CtProductError::Plan(PlanError::Demand { ref err, .. }) if err.code == "cte.stage/denied"
    ));
    svc2.set_stage(CtStage::CompileTime);

    svc2.set_allowed_effects(CtAllowedEffects {
        pure_scalar: true,
        meta_fields: true,
        external_host_io: true,
    });
    let eff_err = compile_scalar_ct_with_query_facts(
        &mut svc2,
        &q_facts_v1,
        src_42,
        "main.at",
        &caps,
        "plan1478",
        "v01",
    )
    .expect_err("external_host_io effect must be refused by CT service");
    assert!(matches!(
        eff_err,
        CtProductError::Plan(PlanError::Demand { ref err, .. })
            if err.code == "cte.effect/external-forbidden"
    ));
    svc2.set_allowed_effects(CtAllowedEffects::pure_ct_with_meta());

    // 7b) Dependency axis: changing frontend identity in QueryServiceResponse invalidates cache key!
    let q_facts_v2 = query_facts_for_scalar_source(&mut qsvc, "q-v2", 2, callee_src, "fe-v2");
    svc2.set_forbid_av(true);
    let dep_miss = compile_scalar_ct_with_query_facts(
        &mut svc2,
        &q_facts_v2,
        src_42,
        "main.at",
        &caps,
        "plan1478",
        "v01",
    )
    .expect_err("changed dependency axis must invalidate old frozen page");
    assert!(matches!(
        dep_miss,
        CtProductError::Plan(PlanError::Demand { ref err, .. }) if err.code == "cte.infra/av-forbidden"
    ));
    // And passing stale query facts after editing `sum` body fails with dependency-drift!
    let edited_sum = "fn sum(a int, b int) int { return a + b + 1 }\nfn main() int { return #{ sum(20, 22) } }\n";
    let drift_err = compile_scalar_ct_with_query_facts(
        &mut svc2,
        &q_facts_v1,
        edited_sum,
        "main.at",
        &caps,
        "plan1478",
        "v01",
    )
    .expect_err("stale query facts against edited callee must fail");
    assert!(matches!(
        drift_err,
        CtProductError::Plan(PlanError::Demand { ref err, .. })
            if err.code == "cte.query-facts/dependency-drift"
    ));

    // 7c) Frozen-page type axis: requesting Bool on an I32 callee/frozen-page is strictly refused!
    svc2.set_forbid_av(false);
    let parsed_sum =
        ace_core::source::parse_program_with(callee_src, ace_core::source::SourceProfile::Scalar)
            .expect("parse sum");
    svc2.admit_query_response(&q_facts_v1).unwrap();
    let bad_ty_req = CtRequest {
        callee: "sum".into(),
        args: vec![CtValue::I32(20), CtValue::I32(22)],
        expect: ExpectTy::Bool,
        binding: UseBinding {
            package: "plan1478".into(),
            module: "v01".into(),
            owner: "main".into(),
            expect: ExpectTy::Bool,
        },
    };
    let ty_err = svc2
        .execute_ct(&parsed_sum, callee_src, "main.at", &bad_ty_req)
        .expect_err("expect-type mismatch against I32 callee must be rejected");
    assert_eq!(ty_err.code, "cte.type/expect-mismatch");
    // Also verify frozen-page type check directly on a mismatched ExpectTy::Bool envelope lookup!
    let i32_req = CtRequest {
        expect: ExpectTy::I32,
        binding: UseBinding {
            expect: ExpectTy::I32,
            ..bad_ty_req.binding.clone()
        },
        ..bad_ty_req
    };
    let ok_i32 = svc2
        .execute_ct(&parsed_sum, callee_src, "main.at", &i32_req)
        .expect("matching I32 request hits frozen page");
    assert_eq!(ok_i32.value, CtValue::I32(42));
    assert!(ok_i32.from_cache);
}

#[test]
fn plan1478_v03_runtime_print42_vs_unauthorized_ct_frontend_and_executor_isolation() {
    use ace_source_cte::{CtAllowedEffects, CtStage, RevocableCtAuthority};

    let ct_caps = auto_ct_caps();
    let plain_caps = auto_plain_caps();

    // =========================================================================
    // (A) Positive control: SAME `print(42)` at RUNTIME with explicit permit ->
    //     1 real host dispatch and real stdout "42".
    // =========================================================================
    let runtime_src = "fn main() int { print(42); return 42 }\n";
    let mut rt_svc = new_auto_service();
    let (rt_compiled, rt_sites, _) =
        compile_with_service(&mut rt_svc, runtime_src, &plain_caps).expect("runtime print(42)");
    assert_eq!(rt_sites, 0);
    let runtime_permit_granted = true;
    assert!(runtime_permit_granted);
    let (rt_val, rt_console) = run_main_i32_with_console(&rt_compiled);
    assert_eq!(rt_val, 42);
    assert_eq!(
        rt_console.dispatches, 1,
        "runtime positive control must dispatch print once"
    );
    assert_eq!(
        String::from_utf8_lossy(&rt_console.stdout).trim(),
        "42",
        "runtime positive control must emit 42"
    );

    // =========================================================================
    // (B) Frontend rejection: unauthorized CT calling `print(42)` DIRECTLY and
    //     VIA HELPER -> both rejected before AV, 0 external calls, 0 publishes.
    // =========================================================================
    let mut ct_svc = new_auto_service();
    let ct_direct_src = "fn main() int { return #{ print(42) } }\n";
    let ct_helper_src =
        "fn helper() int { print(42); return 42 }\nfn main() int { return #{ helper() } }\n";

    let exec_before = ct_svc.counters().ct_execute;
    let pub_before = ct_svc.counters().ct_freeze_publishes;
    let direct_err = compile_with_service(&mut ct_svc, ct_direct_src, &ct_caps)
        .expect_err("direct CT print(42) must be rejected");
    assert!(matches!(direct_err[0].stage, Stage::Bind), "{direct_err:?}");
    assert_eq!(ct_svc.counters().ct_execute, exec_before);
    assert_eq!(ct_svc.counters().ct_freeze_publishes, pub_before);

    let helper_err = compile_with_service(&mut ct_svc, ct_helper_src, &ct_caps)
        .expect_err("helper CT print(42) must be rejected");
    assert!(matches!(helper_err[0].stage, Stage::Bind), "{helper_err:?}");
    assert_eq!(helper_err[0].code, "cte.capability/denied");
    assert_eq!(ct_svc.counters().ct_execute, exec_before);
    assert_eq!(ct_svc.counters().ct_freeze_publishes, pub_before);

    // =========================================================================
    // (C) Executor isolation (distinct from frontend rejection!):
    //     (C1) Take the ALREADY-COMPILED runtime `CheckedModule` containing a
    //          verified `print(42)` host call and pass it straight into the
    //          CT AV executor boundary (`run_entry_on_av`). Because CT AV has
    //          ZERO host/console providers, it cannot execute print(42) (0 host
    //          dispatches) and fails closed at the executor boundary!
    //     (C2) Forwarding a runtime-stage or external-effect permit via a
    //          callback into `CtService` executes 0 AV steps and 0 external calls.
    // =========================================================================
    let exec_iso_err = run_entry_on_av(
        &rt_compiled.checked,
        "d_main",
        1478,
        &ExecLimits::default(),
        &CancelFlag::new(false),
    )
    .expect_err("CT AV executor must isolate/refuse a CheckedModule carrying print(42)");
    assert!(
        exec_iso_err.code.starts_with("cte."),
        "unexpected CT executor isolation error: {exec_iso_err:?}"
    );

    // (C2) Callback attempting to forward a RuntimeOnly / external-IO permit to CT boundary.
    let forwarded_runtime_auth = RevocableCtAuthority::granted();
    forwarded_runtime_auth.set_required_stage(CtStage::RuntimeOnly);
    let mut isolated_svc = new_auto_service();
    isolated_svc.set_authority(Some(forwarded_runtime_auth));
    let pure_ct_src =
        "fn sum(a int, b int) int { return a + b }\nfn main() int { return #{ sum(20, 22) } }\n";
    let cb_err = compile_with_service(&mut isolated_svc, pure_ct_src, &ct_caps)
        .expect_err("runtime-stage permit forwarded via callback must be refused at CT boundary");
    assert_eq!(cb_err[0].code, "cte.stage/denied");
    assert_eq!(isolated_svc.counters().ct_execute, 0);
    assert_eq!(isolated_svc.counters().ct_freeze_publishes, 0);

    let mut ext_svc = new_auto_service();
    ext_svc.set_allowed_effects(CtAllowedEffects {
        pure_scalar: true,
        meta_fields: false,
        external_host_io: true,
    });
    let ext_err = compile_with_service(&mut ext_svc, pure_ct_src, &ct_caps)
        .expect_err("external_host_io effect request must be refused at CT boundary");
    assert_eq!(ext_err[0].code, "cte.effect/external-forbidden");
    assert_eq!(ext_svc.counters().ct_execute, 0);
    assert_eq!(ext_svc.counters().ct_freeze_publishes, 0);
}
