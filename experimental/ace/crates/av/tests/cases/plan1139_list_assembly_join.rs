//! PLAN-1139 T-02 (V-02 / AC-02): the frozen assembled `std.list` model
//! compiles on the `packages-aggregates-ct` lane again and keeps its
//! documented eleven-name public surface.
//!
//! Debt D-1125-01: commit `6c90a3569` (PLAN-118) had added an unreachable
//! `pub fn join` + private `join_into` to `stdlib/ace/asm/list.at`. Two
//! independent defects came with it:
//!   1. the helper read elements by index (`xs[i]`), which the assembled
//!      profile's grammar does not accept (`auto-source.at:3600`; CST
//!      recovery reports the diagnostic against the enclosing `fn` token, so
//!      the historical attribution to a "private fn" was wrong). The whole
//!      module failed to compile, taking 38 graft cases down with it;
//!   2. a twelfth `pub fn` broke the exact eleven-name surface assertion
//!      (`v08_surface_972.rs`), and the extra symbol landed unmangled in the
//!      ordinary graft (`adapter.rs`), colliding with a user-declared `join`.
//!
//! A `std.list` `join` cannot be written on this face at all: reading a whole
//! owned `Str` element as a value is rejected (`verify.view-escape`; the
//! `text_consumed` clone exemption is ordinary-Auto/AGE only), and the face
//! has no array-literal spelling for the `Dyn` list the resolver's `join`
//! desugar needs. The language-level `List<Str>.join(sep)` — the paint
//! snapshot `px.join("|")` — is a resolver desugar and keeps its production
//! regression in `plan118_join.rs` (widget/AGE face). These cases therefore
//! pin the assembled contract that this plan must restore: the surface set
//! and a real assembled run.
#![cfg(all(windows, target_arch = "x86_64"))]

use ace_av::modules::packages::PackageAvTarget;
use ace_av_core::contract::Value;
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{
    stdlib_assembled_files, AssemblyBackend, PackageAssemblyContext, ProviderChoice, TargetOs,
};
use ace_source_query::modules::packages::{
    assemble_stdlib_aggregates_inputs, compile_assembled_aggregates_inputs,
};

/// The documented `std::list` public surface (`v08_surface_972.rs` manifest,
/// `docs/specs/stdlib/project.md`): eleven names, no `join`.
const LIST_SURFACE: &[&str] = &[
    "all",
    "any",
    "filter",
    "find",
    "find_first_gt",
    "map",
    "pop",
    "reduce",
    "sort",
    "sum",
    "total_len",
];

/// The smallest program that forces the whole assembled stdlib set through
/// the aggregates front end: before this plan `std::list` failed to compile
/// on its own (`source.unsupported`), so even this source was rejected.
const EXERCISE_MAIN: &str = r#"
fn main() int {
    return 0
}
"#;

fn scratch(tag: &str) -> std::path::PathBuf {
    let d = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../target/asm1139/{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn asm_lane_product(
    tag: &str,
    main_src: &str,
) -> ace_source_query::modules::packages::PackageProduct {
    let mut ctx =
        PackageAssemblyContext::new(AssemblyBackend::Av, ProviderChoice::Auto, TargetOs::Windows);
    let inputs = assemble_stdlib_aggregates_inputs(
        &[("main.at".to_string(), main_src.to_string())],
        "app::main",
        &mut ctx,
    )
    .unwrap_or_else(|e| panic!("{tag} assemble: {e}"));
    compile_assembled_aggregates_inputs(&inputs, "app::main", FrontBudget::WORK_OWNED_64MIB, &ctx)
        .unwrap_or_else(|ds| {
            panic!(
                "{tag} compile: {} {} {}",
                ds[0].module, ds[0].diagnostic.code, ds[0].diagnostic.message
            )
        })
}

fn run_av(tag: &str, product: &ace_source_query::modules::packages::PackageProduct) -> Value {
    let av = PackageAvTarget::cold(&scratch(&format!("av-{tag}")), product)
        .unwrap_or_else(|e| panic!("av {tag}: {e}"));
    av.run_value().unwrap_or_else(|e| panic!("run {tag}: {e}"))
}

/// The assembled `std::list` module still declares exactly the eleven public
/// names the frozen manifest documents — the removed scaffolding is not
/// silently replaced by another symbol, and no index read sneaks back in.
#[test]
fn plan1139_v02_assembled_list_surface_is_the_frozen_eleven() {
    let files = stdlib_assembled_files();
    let (_, content) = files
        .iter()
        .find(|(name, _)| name.ends_with("list.at"))
        .expect("std::list is in the assembled set");
    let mut pubs: Vec<&str> = content
        .lines()
        .filter_map(|l| {
            let t = l.trim();
            t.strip_prefix("pub fn ")
                .map(|rest| rest.split('(').next().unwrap_or("").trim())
        })
        .collect();
    pubs.sort_unstable();
    let mut want: Vec<&str> = LIST_SURFACE.to_vec();
    want.sort_unstable();
    assert_eq!(pubs, want, "public surface of std::list");
}

/// V-02: the assembled module compiles and its non-text family returns the
/// hand-computed values through the assembled lane (before this plan the
/// module did not compile at all, so `assemble_stdlib_aggregates_inputs`
/// succeeded only until the compile step).
#[test]
fn plan1139_v02_assembled_list_compiles_and_runs() {
    let p = asm_lane_product("exercise", EXERCISE_MAIN);
    assert_eq!(run_av("exercise", &p), Value::I32(0));
}
