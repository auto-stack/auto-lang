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
