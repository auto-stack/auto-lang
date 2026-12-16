//! PLAN-1362: the A2R language view selects the ordinary Auto entry by role.
//! A top-level script beside a declared `fn main` is the entry; the declared
//! function remains an ordinary i32 callable with its original source name.

use ace_a2x_core::{SemanticView, Ty};
use ace_core::source::adapter::SCRIPT_ENTRY_NAME;
use ace_core::source::compile_language_source;

const COEXIST: &str = "fn main() int {\n    print(\"declared\")\n    return 7\n}\nprint(\"script\")\nlet n = main()\nprint(n)\nn * 6\n";
const DECLARED_ONLY: &str = "fn main() int { return 42 }\n";

#[test]
fn plan1362_a2r_language_entry_selects_coexisting_script_role() {
    let compiled = compile_language_source(COEXIST, "plan1362.at", &[])
        .unwrap_or_else(|ds| panic!("compile failed: {ds:?}"));
    let view = SemanticView::from_checked(&compiled.checked).expect("language semantic view");
    let entry = view
        .entry_language("main")
        .expect("main is the logical entry role");
    assert_eq!(
        entry.source_name, SCRIPT_ENTRY_NAME,
        "the A2R entry is the script, not the declared main"
    );
    assert_eq!(
        entry.result,
        Ty::I32,
        "the script tail preserves its int result type"
    );
    let declared = view
        .functions()
        .iter()
        .find(|f| f.source_name == "main")
        .expect("declared main remains an ordinary function in the view");
    assert_eq!(declared.result, Ty::I32);

    let compiled = compile_language_source(DECLARED_ONLY, "plan1362.at", &[])
        .unwrap_or_else(|ds| panic!("compile failed: {ds:?}"));
    let only_view = SemanticView::from_checked(&compiled.checked).expect("language semantic view");
    let only_entry = only_view
        .entry_language("main")
        .expect("declared-only main");
    assert_eq!(
        only_entry.source_name, "main",
        "a declaration-only module retains the original main entry"
    );
}
