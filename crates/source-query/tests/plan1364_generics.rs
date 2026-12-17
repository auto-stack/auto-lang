//! PLAN-1364 (A06c): composed generic constraints, instance identity, and reuse.
//!
//! The warm/cold face uses the profile instance producer; the exact concrete
//! runtime face is exercised by the AV tests and the three-lane author cases.

use ace_core::source::ast::Program;
use ace_core::source::cst::{
    parse_front_with_caps, FrontBudget, FrontKind, FrontOutcome, FrontRequest, INSTANCES_CAPABILITY,
};
use ace_core::source::SourceProfile;
use ace_source_query::{
    compile_record_product, InstanceHost, InstanceTy, MemoryInstanceSink, ProductCompile,
    SourceQuerySession,
};
use std::collections::BTreeSet;

const PKG: &str = "plan1364";
const MOD: &str = "composition.at";

/// Both records conform to both specs and carry the same field value. The
/// independently bounded T/U slots still change the method selection:
/// choose<Alpha,Beta> = 40 + 2 = 42 and choose<Beta,Alpha> = 43 + 0 = 43.
const ALTERNATING: &str = "\
spec First { fn first() int }
spec Second { fn second() int }
type Alpha as First, Second {
    n int
    fn first() int { return .n }
    fn second() int { return 0 }
}
type Beta as First, Second {
    n int
    fn first() int { return .n + 3 }
    fn second() int { return 2 }
}
fn choose<T has First, U has Second>(a T, b U) int {
    return a.first() + b.second()
}
fn main() int {
    let a = Alpha { n: 40 }
    let b = Beta { n: 40 }
    return choose(a, b) + choose(b, a) + choose(a, b)
}
";

fn caps() -> [String; 1] {
    [INSTANCES_CAPABILITY.to_string()]
}

fn record(src: &str, session: &mut SourceQuerySession) -> Result<ProductCompile, Vec<String>> {
    compile_record_product(src, MOD, &caps(), PKG, MOD, session).map_err(|ds| {
        ds.iter()
            .map(|d| format!("{}: {}", d.code, d.message))
            .collect()
    })
}

fn parse_record(src: &str) -> Program {
    match parse_front_with_caps(
        FrontRequest {
            src,
            profile: SourceProfile::Record,
            kind: FrontKind::WholeModule,
            budget: FrontBudget::WORK_OWNED_64MIB,
        },
        &caps(),
    ) {
        FrontOutcome::Ok(ok) => ok.program,
        other => panic!("record frontend rejected the fixture: {other:?}"),
    }
}

fn ordered_args(instance: &ace_source_query::InstanceRecord) -> Vec<String> {
    instance
        .args
        .iter()
        .map(|arg| match &arg.ty {
            InstanceTy::Record(name) => format!("{}:{name}", arg.param),
            other => format!("{}:{other:?}", arg.param),
        })
        .collect()
}

#[test]
fn plan1364_alternating_multi_bound_instances_survive_warm_cache_and_cold_equal() {
    let mut warm = SourceQuerySession::new(PKG, MOD);
    let cold_a = record(ALTERNATING, &mut SourceQuerySession::new(PKG, MOD))
        .expect("fresh session compiles the alternating fixture");
    assert_eq!(cold_a.instances.len(), 2, "{:?}", cold_a.instances);
    let ab = cold_a
        .instances
        .iter()
        .find(|i| ordered_args(i) == ["T:Alpha", "U:Beta"])
        .expect("T=Alpha U=Beta instance");
    let ba = cold_a
        .instances
        .iter()
        .find(|i| ordered_args(i) == ["T:Beta", "U:Alpha"])
        .expect("T=Beta U=Alpha instance");
    assert_ne!(
        ab.key, ba.key,
        "swapped arguments are distinct implementations"
    );
    assert_ne!(ab.concrete_name, ba.concrete_name);
    assert!(
        ab.concrete_name.contains("Alpha_Beta"),
        "{}",
        ab.concrete_name
    );
    assert!(
        ba.concrete_name.contains("Beta_Alpha"),
        "{}",
        ba.concrete_name
    );
    assert_eq!(ab.logical, ba.logical, "one template, two substitutions");

    let first = record(ALTERNATING, &mut warm).expect("warm A");
    assert_eq!(first.compiled.atom_text, cold_a.compiled.atom_text);
    assert_eq!(
        first
            .instances
            .iter()
            .map(|i| i.key.clone())
            .collect::<Vec<_>>(),
        cold_a
            .instances
            .iter()
            .map(|i| i.key.clone())
            .collect::<Vec<_>>()
    );

    let edited = ALTERNATING.replace("return .n + 3", "return .n + 4");
    assert_ne!(edited, ALTERNATING);
    let b = record(&edited, &mut warm).expect("warm B after a template method edit");
    assert_eq!(b.instances.len(), 2);
    assert_ne!(
        b.compiled.atom_text, cold_a.compiled.atom_text,
        "the concrete Beta method edit reaches the emitted product"
    );

    let second = record(ALTERNATING, &mut warm).expect("warm A again");
    assert_eq!(
        second.compiled.atom_text, cold_a.compiled.atom_text,
        "A->B->A warm state equals the empty-cache product"
    );
    assert_eq!(
        second
            .instances
            .iter()
            .map(|i| i.key.clone())
            .collect::<Vec<_>>(),
        cold_a
            .instances
            .iter()
            .map(|i| i.key.clone())
            .collect::<Vec<_>>()
    );
}

#[test]
fn plan1364_withdrawn_second_bound_is_rejected_after_warm_success() {
    let mut session = SourceQuerySession::new(PKG, MOD);
    record(ALTERNATING, &mut session).expect("cold valid compile");
    let withdrawn = ALTERNATING.replace("type Beta as First, Second {", "type Beta as First {");
    assert_ne!(withdrawn, ALTERNATING);
    let error = record(&withdrawn, &mut session)
        .err()
        .unwrap_or_else(|| panic!("Beta lost Second; a cached Beta instance must not be reused"));
    assert!(
        error.iter().any(|d| d.contains("source.instances-bound")),
        "expected a bound rejection, got {error:#?}"
    );
    assert!(
        error
            .iter()
            .any(|d| d.contains("does not satisfy `Second`")),
        "the failing independent bound must be named: {error:#?}"
    );

    let again =
        record(ALTERNATING, &mut session).expect("valid source still compiles after rejection");
    let fresh = record(ALTERNATING, &mut SourceQuerySession::new(PKG, MOD))
        .expect("cold reference after rejection");
    assert_eq!(again.compiled.atom_text, fresh.compiled.atom_text);
}

#[test]
fn plan1364_package_keys_isolate_same_template_and_swapped_arguments() {
    let mut host = InstanceHost::new(MemoryInstanceSink::default());
    let prog = parse_record(ALTERNATING);
    let candidate_a = host
        .prepare_set(&prog, "pkg-a", MOD, &caps())
        .expect("package A candidate");
    assert_eq!(candidate_a.instances.len(), 2);
    let keys_a: BTreeSet<_> = candidate_a
        .instances
        .iter()
        .map(|i| i.key.clone())
        .collect();
    let logical_a: BTreeSet<_> = candidate_a
        .instances
        .iter()
        .map(|i| i.logical.clone())
        .collect();
    assert_eq!(keys_a.len(), 2, "swapped arguments have distinct keys");
    host.commit(candidate_a, &prog, "pkg-a", MOD, &caps(), None)
        .expect("commit package A");

    let candidate_b = host
        .prepare_set(&prog, "pkg-b", MOD, &caps())
        .expect("package B candidate");
    assert_eq!(candidate_b.instances.len(), 2);
    let keys_b: BTreeSet<_> = candidate_b
        .instances
        .iter()
        .map(|i| i.key.clone())
        .collect();
    let logical_b: BTreeSet<_> = candidate_b
        .instances
        .iter()
        .map(|i| i.logical.clone())
        .collect();
    assert!(
        keys_a.is_disjoint(&keys_b),
        "package identity separates complete keys"
    );
    assert!(
        logical_a.is_disjoint(&logical_b),
        "package identity separates logical instance domains"
    );
    host.commit(candidate_b, &prog, "pkg-b", MOD, &caps(), None)
        .expect("commit package B after package A");
    assert_eq!(host.revision(), 2);
    assert_eq!(host.current().expect("installed B").instances.len(), 2);

    // A page from package A cannot be accepted as a package-B identity: the
    // complete keys differ, while both package sets retain their own members.
    let current_keys: BTreeSet<_> = host
        .current()
        .unwrap()
        .instances
        .iter()
        .map(|i| i.key.clone())
        .collect();
    assert!(current_keys.is_disjoint(&keys_a));
}
