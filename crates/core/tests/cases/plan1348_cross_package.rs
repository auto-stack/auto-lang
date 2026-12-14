//! PLAN-1348 (Phase D, V-04): fixed lengths cross a package boundary. A
//! caller in one package may pass a `[2]int` to an exported `[2]int` parameter,
//! but neither a `[3]int` nor a dynamic `[]int`; the check is the same whichever
//! module the binder visits first, so an unchanged caller is rejected after the
//! exported length changes until it is changed to match.

use ace_core::source::adapter::resolve_auto_package;
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{bind_packages_auto, PackageModuleInput, PACKAGES_CAPABILITY};

const LANG_CAP: &str = "ac.source.language.av/v1";

fn unit(id: &str, source: &str) -> PackageModuleInput {
    PackageModuleInput {
        package: "auto".into(),
        id: id.into(),
        version: "0".into(),
        source: source.into(),
        provider: None,
    }
}

fn first_code(modules: &[PackageModuleInput]) -> Option<String> {
    let caps = [LANG_CAP.to_string(), PACKAGES_CAPABILITY.to_string()];
    let bound = bind_packages_auto(modules, "auto::main", &caps, FrontBudget::WORK_OWNED_64MIB);
    let Ok(bound) = bound else {
        return Some("bind".into());
    };
    let resolved = resolve_auto_package(&bound.program, &caps);
    let Ok(resolved) = resolved else {
        return Some("resolve".into());
    };
    ace_core::source::typecheck_with(&resolved, ace_core::source::SourceProfile::Auto)
        .err()
        .and_then(|ds| ds.first().map(|d| d.code.clone()))
}

fn lib(len: &str) -> String {
    format!("pub fn take(x [{len}]int) int {{\n    return x[0] + x[1]\n}}")
}

fn app(expr: &str) -> String {
    format!(
        "use lib.take\nfn main() int {{\n    var a [2]int = [10, 20]\n    return take({expr})\n}}"
    )
}

#[test]
fn same_length_across_packages_is_accepted_in_either_module_order() {
    let modules = [unit("lib", &lib("2")), unit("main", &app("a"))];
    assert_eq!(first_code(&modules), None);
    let reversed = [modules[1].clone(), modules[0].clone()];
    assert_eq!(first_code(&reversed), None);
}

#[test]
fn other_lengths_are_rejected_across_packages() {
    for (name, len, source) in [
        ("longer export", "3", app("a")),
        ("dynamic export", "", app("a")),
        (
            "dynamic argument",
            "2",
            app("xs").replace(
                "    return take(xs)",
                "    var xs []int = [1, 2]
    return take(xs)",
            ),
        ),
    ] {
        let modules = [unit("lib", &lib(len)), unit("main", &source)];
        let code = first_code(&modules);
        assert!(
            code.as_deref().is_some_and(|c| c.starts_with("source.")),
            "{name}: expected a source diagnostic, got {code:?}"
        );
    }
}

/// The stale-caller leg: only the export changed 2 -> 3. The caller is
/// rejected; after it is changed to match, the same inputs pass.
#[test]
fn exported_length_change_rejects_the_old_caller_until_it_matches() {
    let stale = [unit("lib", &lib("3")), unit("main", &app("a"))];
    assert!(
        first_code(&stale).is_some(),
        "stale caller must be rejected"
    );

    let synced_main = app("a").replace("var a [2]int = [10, 20]", "var a [3]int = [10, 20, 30]");
    let synced = [unit("lib", &lib("3")), unit("main", &synced_main)];
    assert_eq!(first_code(&synced), None);
}
