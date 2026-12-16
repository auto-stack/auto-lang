//! PLAN-1362 source-side observations for local scopes and signature
//! completion: distinct bindings keep their source spans, block-local
//! bindings do not leak, conflicting or unanchored inference is a named
//! rejection, and the ordinary Auto entry choice does not change the narrow
//! entry-unit matrix.

use ace_core::atom_text::{Diagnostic, Stage};
use ace_core::hir::{self, DefKind, ExprKind};
use ace_core::source::adapter::{
    auto_language_entry_def_id, SCRIPT_ENTRY_DEF_ID, SCRIPT_ENTRY_NAME,
};
use ace_core::source::{
    compile_language_source, parse_program_with, resolve_with, CompiledSource, SourceProfile,
    AUTO_SOURCE_PROFILE,
};
use std::time::{Duration, Instant};

fn compile(src: &str) -> Result<CompiledSource, Vec<Diagnostic>> {
    compile_language_source(src, "p1362.at", &[])
}

fn bind_error(src: &str) -> Vec<Diagnostic> {
    match compile(src) {
        Ok(_) => panic!("expected a named compile diagnostic"),
        Err(ds) => ds,
    }
}

fn main_body(compiled: &CompiledSource) -> &hir::Body {
    let bundle = compiled.checked.bundle();
    let module = bundle
        .modules
        .iter()
        .find(|m| m.defs.iter().any(|d| d.id_text == "d_main"))
        .expect("module with a declared main");
    let body = module
        .defs
        .iter()
        .find_map(|d| match &d.kind {
            DefKind::Function { body, .. } if d.id_text == "d_main" => Some(*body),
            _ => None,
        })
        .expect("main body");
    &module.bodies[body.0 as usize]
}

const SHADOW_BLOCK: &str = "fn main() int {\n    let x = 40\n    var total = 0\n    {\n        let x = 2\n        total = x\n    }\n    total = total + x\n    return total\n}\n";

const REORDERED_BLOCK: &str = "fn main() int {\n    var total = 0\n    {\n        let x = 2\n        total = x\n    }\n    let x = 40\n    total = total + x\n    return total\n}\n";

/// V-01: the two `x` declarations are distinct locals with their own source
/// ranges; the read inside the block and the read after it select different
/// bindings. The block-local binding never captures the outer reference.
#[test]
fn plan1362_block_shadow_keeps_two_local_identities_and_ranges() {
    let compiled = compile(SHADOW_BLOCK).expect("shadowing block compiles");
    let body = main_body(&compiled);
    let x_locals: Vec<_> = body.locals.iter().filter(|l| l.name == "x").collect();
    assert_eq!(x_locals.len(), 2, "outer and inner x are separate locals");
    assert_ne!(x_locals[0].span, x_locals[1].span);
    let mut shadow_slices: Vec<_> = x_locals
        .iter()
        .map(|local| local.span.slice(SHADOW_BLOCK))
        .collect();
    shadow_slices.sort();
    assert_eq!(
        shadow_slices,
        vec!["x = 2", "x = 40"],
        "each binding keeps its own declaration range"
    );
    let outer_reads = body
        .exprs
        .iter()
        .filter(|e| {
            matches!(&e.kind, ExprKind::ReadLocal { local }
                if body.locals[local.0 as usize].span == x_locals[0].span)
        })
        .count();
    let inner_reads = body
        .exprs
        .iter()
        .filter(|e| {
            matches!(&e.kind, ExprKind::ReadLocal { local }
                if body.locals[local.0 as usize].span == x_locals[1].span)
        })
        .count();
    assert_eq!(outer_reads, 1, "the post-block read uses the outer local");
    assert_eq!(inner_reads, 1, "the in-block read uses the inner local");

    let reordered = compile(REORDERED_BLOCK).expect("reordered declarations compile");
    let reordered_x: Vec<_> = main_body(&reordered)
        .locals
        .iter()
        .filter(|l| l.name == "x")
        .collect();
    assert_eq!(reordered_x.len(), 2);
    assert_ne!(reordered_x[0].span, reordered_x[1].span);
    let mut reordered_slices: Vec<_> = reordered_x
        .iter()
        .map(|local| local.span.slice(REORDERED_BLOCK))
        .collect();
    reordered_slices.sort();
    assert_eq!(reordered_slices, vec!["x = 2", "x = 40"]);
}

/// V-01: removing the outer declaration leaves the post-block read pointing
/// at an out-of-scope name; the diagnostic is that original reference, not
/// the unrelated inner declaration.
#[test]
fn plan1362_deleted_outer_binding_reports_the_original_reference() {
    let src = "fn main() int {\n    var total = 0\n    {\n        let x = 2\n        total = x\n    }\n    total = total + x\n    return total\n}\n";
    let ds = bind_error(src);
    let first = &ds[0];
    assert_eq!(first.stage, Stage::Bind);
    assert_eq!(first.code, "source.undefined");
    assert_eq!(first.span.slice(src), "x");
    assert_eq!(
        first.span.start,
        src.rfind("+ x").expect("post-block x") + 2,
        "the error belongs to the reference that lost its only definition"
    );
}

/// V-02: nested calls complete from argument constraints, and the same
/// program with explicit annotations has the same accepted shape.
#[test]
fn plan1362_nested_untyped_calls_and_explicit_control_compile() {
    let inferred = "fn add(a, b) { a + b }\nfn main() int { return add(add(10, 12), 20) }\n";
    let explicit =
        "fn add(a int, b int) int { a + b }\nfn main() int { return add(add(10, 12), 20) }\n";
    compile(inferred).expect("nested untyped call completes");
    compile(explicit).expect("explicit control compiles");
}

/// V-02: the first parameter conflict is reported at the first conflicting
/// call expression; the declaration itself is not the error site.
#[test]
fn plan1362_conflicting_call_sites_pin_first_bad_site() {
    let src = "fn add(a, b) { a + b }\nfn main() int {\n    let x = add(1, 2)\n    let y = add(true, false)\n    return x\n}\n";
    let ds = bind_error(src);
    let first = &ds[0];
    assert_eq!(first.stage, Stage::Bind);
    assert_eq!(first.code, "source.inference");
    assert_eq!(first.span.slice(src), "add(true, false)");
    assert!(
        first.message.contains("conflicting argument types"),
        "{}",
        first.message
    );
}

/// V-02: opposite return paths conflict even though only the `true` arm is
/// taken at run time. The first diagnostic belongs to the untyped signature.
#[test]
fn plan1362_conflicting_return_paths_are_rejected_at_compile_time() {
    let src = "fn choose(flag bool) {\n    if flag {\n        return 42\n    } else {\n        return true\n    }\n}\nfn main() int { return choose(true) }\n";
    let ds = bind_error(src);
    let first = &ds[0];
    assert_eq!(first.stage, Stage::Bind);
    assert_eq!(first.code, "source.inference");
    assert_eq!(first.span.slice(src), "choose");
    assert!(
        first.message.contains("conflicting return types"),
        "{}",
        first.message
    );
    assert!(
        first.message.contains("bInt") && first.message.contains("bBool"),
        "the diagnostic names both concrete types: {}",
        first.message
    );
}

/// V-02: an untyped parameter with no call-site constraint names that
/// parameter in the source and never falls back to a default type.
#[test]
fn plan1362_unconstrained_parameter_names_its_source_site() {
    let src = "fn lonely(a, b) { a + b }\nfn main() int { return 5 }\n";
    let ds = bind_error(src);
    let first = &ds[0];
    assert_eq!(first.stage, Stage::Bind);
    assert_eq!(first.code, "source.inference");
    assert_eq!(first.span.slice(src), "a");
    assert!(first.message.contains("parameter `a`"), "{}", first.message);
}

/// V-04: a return-only cycle has no concrete anchor. It ends with named
/// diagnostics inside a bounded compile (no default `int`, no execution).
#[test]
fn plan1362_unanchored_return_cycle_is_rejected_with_a_bounded_budget() {
    let src =
        "fn left() { return right() }\nfn right() { return left() }\nfn main() int { return 0 }\n";
    let started = Instant::now();
    let ds = bind_error(src);
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "the failed inference pass must finish within the per-case budget"
    );
    assert!(
        ds.iter()
            .any(|d| d.stage == Stage::Bind && d.code == "source.inference"),
        "the cycle must carry a named inference diagnostic: {ds:?}"
    );
    assert!(
        ds.iter().any(|d| d.message.contains("`left`")),
        "the diagnostic names the first unanchored function: {ds:?}"
    );
    assert!(
        ds.iter().all(|d| d.code != "source.type-mismatch"),
        "the cycle is not silently defaulted and only fails later: {ds:?}"
    );
}

/// V-04: a concrete tail in the chain anchors return inference, and a
/// recursive call to an already constrained parameter propagates too.
#[test]
fn plan1362_return_chains_with_a_concrete_anchor_compile() {
    let chain =
        "fn left() { return right() }\nfn right() { return 42 }\nfn main() int { return left() }\n";
    compile(chain).expect("left/right chain is anchored by right's concrete int tail");

    let self_recursive = "fn fact(n) {\n    if n <= 1 { return 1 }\n    return n * fact(n - 1)\n}\nfn main() int { return fact(5) }\n";
    compile(self_recursive).expect("self recursion with a concrete base is inferable");

    let mutual = "fn is_even(n) {\n    if n == 0 { return true }\n    return is_odd(n - 1)\n}\nfn is_odd(n) {\n    if n == 0 { return false }\n    return is_even(n - 1)\n}\nfn main() int {\n    if is_even(6) { return 42 }\n    return 0\n}\n";
    compile(mutual).expect("mutual recursion with concrete bases is inferable");
}

/// V-05: the ordinary Auto entry chooses the script role when a top-level
/// statement sequence and a declared `main` coexist; declaration-only still
/// uses `main`.
#[test]
fn plan1362_ordinary_auto_entry_role_is_selected_without_renaming_main() {
    let src = "fn main() int { return 7 }\nlet answer = 6\nanswer * 7\n";
    let compiled = compile(src).expect("coexisting script and main compile");
    assert_eq!(compiled.profile, AUTO_SOURCE_PROFILE);
    assert_eq!(
        auto_language_entry_def_id(&compiled.checked),
        SCRIPT_ENTRY_DEF_ID
    );
    let bundle = compiled.checked.bundle();
    let ids: Vec<_> = bundle.modules[0]
        .defs
        .iter()
        .filter_map(|d| match &d.kind {
            DefKind::Function { .. } => Some(d.id_text.as_str()),
            _ => None,
        })
        .collect();
    assert!(
        ids.contains(&"d_main"),
        "the declared function keeps its identity: {ids:?}"
    );
    assert!(
        ids.contains(&SCRIPT_ENTRY_DEF_ID),
        "the script entry has its reserved identity: {ids:?}"
    );
    let def = bundle.modules[0]
        .defs
        .iter()
        .find(|d| d.id_text == SCRIPT_ENTRY_DEF_ID)
        .expect("script def id is present");
    assert!(
        matches!(&def.kind, DefKind::Function { name, .. } if name.ends_with(SCRIPT_ENTRY_NAME)),
        "the script def carries the reserved entry symbol: {:?}",
        def.kind
    );

    let declared_only =
        compile("fn main() int { return 42 }\n").expect("declared-only main compiles");
    assert_eq!(auto_language_entry_def_id(&declared_only.checked), "d_main");
}

/// V-05: the narrow entry-unit profile keeps its original matrix. The
/// coexist shape that normal Auto now accepts is still explicitly ambiguous.
#[test]
fn plan1362_entry_unit_coexistence_remains_ambiguous() {
    let src = "fn main() int { return 0 }\nlet a = 1\n";
    let program = parse_program_with(src, SourceProfile::EntryUnit).expect("entry-unit parse");
    let ds = match resolve_with(&program, &[], SourceProfile::EntryUnit) {
        Ok(_) => panic!("entry-unit must reject a declared main beside top-level statements"),
        Err(ds) => ds,
    };
    assert!(
        ds.iter()
            .any(|d| d.stage == Stage::Bind && d.code == "source.entry-ambiguous"),
        "entry-unit keeps its named ambiguity: {ds:?}"
    );
}
