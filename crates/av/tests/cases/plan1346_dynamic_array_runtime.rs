//! PLAN-1346: the dynamic-array spelling `[]T` on AV — the runtime side of
//! the type identity pinned in `ace-core` (`plan1346_dynamic_array_type.rs`).
//! The same source is run under the bracket spelling and its `List`-only
//! twin: the answer, the ownership verdict and the arena ledger (every owned
//! buffer released, nothing live at exit) must agree. The ordinary package
//! closure (`bind_packages_auto` → `compile_package_product_auto`) carries
//! the cross-module cases; the component scenario carries the AGE controls.

use ace_av::age_component::{
    ComponentInitials, ComponentScenario, LegacyWidgetAlias, ScenarioOp,
    compile_component_scenario_with_initials, observe_component_states,
};
use ace_av::modules::packages::PackageAvTarget;
use ace_av_core::abc_verify::LoadedModule;
use ace_av_core::av::{CancelFlag, ExecLimits, ExecTrace};
use ace_av_core::contract::{ExecOutcome, Value};
use ace_core::source::compile_language_source;
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::PackageModuleInput;
use ace_lowering::lower_checked_auto_language;
use ace_source_query::modules::packages::compile_package_product_auto;

// ---- single-module harness ----------------------------------------------

fn lower(src: &str) -> Result<LoadedModule, String> {
    let checked = compile_language_source(src, "p1346.at", &[])
        .map_err(|ds| format!("{ds:?}"))?
        .checked;
    let mir =
        lower_checked_auto_language(&checked, "d_main", 0x1346).map_err(|ds| format!("{ds:?}"))?;
    ace_av_core::mir_verify::verify_mir(&mir).map_err(|e| format!("{e:?}"))?;
    let wire = ace_av_core::abc::encode_abc(&mir).map_err(|e| format!("{e:?}"))?;
    ace_av_core::abc_verify::verify_abc_bytes(&wire.to_flat(), &mir.owner)
        .map_err(|e| format!("{e:?}"))
}

fn allocations(trace: &ExecTrace) -> usize {
    trace.arena.as_ref().map_or(0, |a| a.alloc_events().len())
}

fn releases(trace: &ExecTrace) -> usize {
    trace.arena.as_ref().map_or(0, |a| a.free_events().len())
}

fn live(trace: &ExecTrace) -> usize {
    trace.arena.as_ref().map_or(0, |a| a.live())
}

fn run_released(src: &str, tag: &str) -> (i32, usize) {
    let module = lower(src).unwrap_or_else(|e| panic!("{tag}: admission failed: {e}"));
    let (outcome, trace) =
        ace_av_core::av::execute_observed(&module, &ExecLimits::default(), &CancelFlag::new(false));
    let value = match outcome {
        ExecOutcome::Success { value, .. } => value,
        other => panic!("{tag}: expected success, got {other:?}"),
    };
    let Value::I32(v) = value else {
        panic!("{tag}: expected an i32, got {value:?}")
    };
    assert_eq!(trace.frames_remaining, 0, "{tag}: no residue frame");
    let arena = trace.arena.expect("owned arena");
    let mut allocs: Vec<_> = arena.alloc_events().iter().map(|e| e.id).collect();
    let mut frees: Vec<_> = arena.free_events().iter().map(|e| e.id).collect();
    allocs.sort_unstable();
    frees.sort_unstable();
    assert!(!allocs.is_empty(), "{tag}: the lists own real buffers");
    assert_eq!(allocs, frees, "{tag}: every allocation is released");
    assert_eq!(arena.live(), 0, "{tag}: the arena is empty at the end");
    (v, allocs.len())
}

// ---- V-02: rows of unequal lengths, both spellings ----------------------

const ROWS_HEAD: &str =
    "fn main() int {\n var rows ROWS_TY = []\n var row ROW_TY = []\n var empty EMPTY_TY = []\n";

fn rows_program(rows: &str, row: &str, empty: &str) -> String {
    ROWS_HEAD
        .replace("ROWS_TY", rows)
        .replace("ROW_TY", row)
        .replace("EMPTY_TY", empty)
        + " rows.push([1, 2].move)\n rows.push([7].move)\n rows.push(empty.move)\n row.push(3)\n rows.push(row.move)\n return rows.len() * 1000 + rows[0].len() * 100 + rows[1][0] * 10 + rows[3][0]\n}\n"
}

#[test]
fn plan1346_v02_rows_of_unequal_lengths_agree_with_the_list_twin() {
    let bracket = rows_program("[][]int", "[]int", "[]int");
    let lists = rows_program("List<List<int>>", "List<int>", "List<int>");
    let (a, allocs_a) = run_released(&bracket, "bracket");
    let (b, allocs_b) = run_released(&lists, "list");
    // three rows (2, 1 and 0 long) plus a pushed 3-long row: 4000 + 200 + 70 + 3.
    assert_eq!(
        (a, allocs_a),
        (4273, allocs_b),
        "bracket {a}/{allocs_a}, list {b}/{allocs_b}"
    );
}

/// An empty typed outer list takes a literal row and a row from a local.
#[test]
fn plan1346_v02_empty_outer_list_takes_rows() {
    let (v, _) = run_released(
        "fn main() int { var rows [][]int = []\n rows.push([1, 2].move)\n rows.push([7].move)\n return rows.len() * 100 + rows[0].len() * 10 + rows[1][0] }\n",
        "empty-outer",
    );
    // two rows: 2 * 100 + 2 * 10 + 7.
    assert_eq!(v, 227);
}

// ---- V-07: deep copy of a nested bracket list ---------------------------

#[test]
fn plan1346_v07_copy_of_a_nested_bracket_list_is_deep() {
    let bracket = "fn main() int { var xs [][]int = []; var source []int = [42]; xs.push(source.move); var ys = xs.to_array(); var item = ys.remove(0); item.set(0, 0); return xs[0][0] }";
    let lists = "fn main() int { let xs = List<List<int>>.new(); let source = List<int>.new([42]); xs.push(source.move); var ys = xs.to_array(); var item = ys.remove(0); item.set(0, 0); return xs[0][0] }";
    let (a, _) = run_released(bracket, "bracket copy");
    let (b, _) = run_released(lists, "list copy");
    assert_eq!((a, b), (42, 42));
}

// ---- V-05 / V-08: ownership ---------------------------------------------

/// A record carrying a `[]int` field moves into the callee; reading it
/// afterwards is the `mir.use-after-move`, as for `List<int>`.
#[test]
fn plan1346_v05_v08_move_then_read_is_rejected_for_both_spellings() {
    for field in ["[]int", "List<int>"] {
        let src = format!(
            "type Res {{ tags {field} }}\nfn sink(move r Res) int {{ return r.tags.len() }}\nfn main() int {{\n var r Res = Res {{ tags: [1, 2] }}\n let n = sink(r.move)\n return n + r.tags.len()\n}}\n"
        );
        let err = lower(&src).expect_err("use after the explicit move must be rejected");
        assert!(err.contains("mir.use-after-move"), "{field}: {err}");
    }
}

/// The legal transfer runs, answers the callee's result and releases every
/// buffer exactly once for both spellings.
#[test]
fn plan1346_v05_v08_legal_move_releases_for_both_spellings() {
    let mut ledger = Vec::new();
    for field in ["[]int", "List<int>"] {
        let src = format!(
            "type Res {{ tags {field} }}\nfn sink(move r Res) int {{ return r.tags.len() }}\nfn main() int {{\n var r Res = Res {{ tags: [1, 2] }}\n let n = sink(r.move)\n return n\n}}\n"
        );
        let (v, allocs) = run_released(&src, "legal move");
        assert_eq!(v, 2);
        ledger.push(allocs);
    }
    assert_eq!(
        ledger[0], ledger[1],
        "the two spellings allocate the same buffers"
    );
}

/// A borrowed read before the move and the List rules at push sites.
#[test]
fn plan1346_v05_borrow_then_move_keeps_the_list_rules() {
    let src = "fn main() int {\n var xs []int = [5, 6]\n let n = xs.len()\n var ys List<int> = xs.move\n return n * 10 + ys[1]\n}\n";
    assert_eq!(run_released(src, "borrow then move").0, 26);
}

// ---- V-04: cross-module signatures --------------------------------------

fn module(id: &str, source: &str) -> PackageModuleInput {
    PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: id.into(),
        source: source.into(),
        provider: None,
    }
}

fn compile(
    inputs: &[PackageModuleInput],
) -> Result<
    ace_source_query::modules::packages::PackageProduct,
    Vec<ace_core::source::packages::PackageDiagnostic>,
> {
    let caps = vec![
        ace_core::source::packages::PACKAGES_CAPABILITY.to_string(),
        ace_core::source::AUTO_SOURCE_ADMISSION_CAP.to_string(),
    ];
    compile_package_product_auto(inputs, "app::main", &caps, FrontBudget::WORK_OWNED_64MIB)
}

/// `"Ok"` or `stage:code` of the first package diagnostic.
fn first_diag(inputs: &[PackageModuleInput]) -> String {
    match compile(inputs) {
        Ok(_) => "Ok".to_string(),
        Err(ds) => format!("{:?}:{}", ds[0].diagnostic.stage, ds[0].diagnostic.code),
    }
}

fn run_package(tag: &str, inputs: &[PackageModuleInput]) -> (Value, usize, usize, usize) {
    let product = compile(inputs).unwrap_or_else(|ds| {
        panic!(
            "package compile failed: {}",
            ds.iter()
                .take(4)
                .map(|d| format!(
                    "{}:{:?}:{}: {}",
                    d.module, d.diagnostic.stage, d.diagnostic.code, d.diagnostic.message
                ))
                .collect::<Vec<_>>()
                .join(" | ")
        )
    });
    // The store must close before its directory goes (Windows keeps open
    // handles): the target is dropped, then the directory is removed.
    let dir = std::env::temp_dir().join(format!("plan1346-pkg-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let run = {
        let target = PackageAvTarget::cold(&dir, &product).expect("PackageAvTarget::cold");
        ace_av_core::execute_program(
            &target.current,
            &ExecLimits::default(),
            &CancelFlag::new(false),
        )
    };
    let _ = std::fs::remove_dir_all(&dir);
    let (outcome, trace) = run;
    let value = match outcome {
        ExecOutcome::Success { value, .. } => value,
        other => panic!("{tag}: expected package success, got {other:?}"),
    };
    (value, allocations(&trace), releases(&trace), live(&trace))
}

fn lib(nested: &str, row: &str, elem: &str) -> String {
    format!(
        "pub fn make(n int) {nested} {{\n    var r {nested} = []\n    var i = 0\n    for i < n {{\n        var row {row} = []\n        row.push({elem})\n        r.push(row.move)\n        i = i + 1\n    }}\n    return r\n}}\npub fn total(xs {row}) int {{\n    var t = 0\n    for v in xs {{ t = t + v }}\n    return t\n}}\n",
        nested = nested,
        row = row,
        elem = elem,
    )
}

fn app(nested: &str) -> String {
    format!(
        concat!(
            "use app.lib.make\n",
            "use app.lib.total\n",
            "fn main() int {{\n",
            "    var m {nested} = make(3)\n",
            "    m[0].push(7)\n",
            "    var own []int = [4, 5]\n",
            "    var r = total(own)\n",
            "    return r + m[2][0] + m.len() + m[0].len()\n",
            "}}\n"
        ),
        nested = nested
    )
}

const SPELLINGS: [&str; 4] = ["[][]int", "List<List<int>>", "[]List<int>", "List<[]int>"];

/// Every callee/caller spelling pair of the two-dimensional type binds,
/// answers 34 (`total([4, 5])` sums to 9, the last row reads 20, three rows,
/// the first grew to 2) and leaves the arena empty.
#[test]
fn plan1346_v04_cross_module_spellings_interchange() {
    let mut ledger = Vec::new();
    for callee in SPELLINGS {
        for caller in SPELLINGS {
            let inputs = [
                module("main", &app(caller)),
                module("lib", &lib(callee, "[]int", "i * 10")),
            ];
            assert_eq!(
                first_diag(&inputs),
                "Ok",
                "callee {callee} / caller {caller}"
            );
            let (value, a, r, l) = run_package("v04", &inputs);
            assert_eq!(value, Value::I32(34), "callee {callee} / caller {caller}");
            assert_eq!((a, l), (r, 0), "callee {callee} / caller {caller}");
            ledger.push(a);
        }
    }
    assert!(ledger.windows(2).all(|w| w[0] == w[1]), "{ledger:?}");
}

/// A callee answering `[][]bool` does not initialize a `[][]int`, and a
/// `List<List<bool>>` callee does not initialize a `List<List<int>>` — the
/// verdict is on the element, whichever spelling each side wrote.
#[test]
fn plan1346_v04_cross_module_inner_mismatch_rejects() {
    for (bad, caller) in [
        ("[][]bool", "[][]int"),
        ("[][]bool", "List<List<int>>"),
        ("List<List<bool>>", "List<[]int>"),
    ] {
        let row = if bad.starts_with("[]") {
            "[]bool"
        } else {
            "List<bool>"
        };
        let inputs = [
            module("main", &app(caller)),
            module("lib", &lib(bad, row, "true")),
        ];
        let d = first_diag(&inputs);
        assert!(
            d.ends_with("source.type-mismatch"),
            "{bad} -> {caller}: {d}"
        );
    }
}

// ---- AGE controls --------------------------------------------------------

fn component(src: &str) -> Vec<(String, String)> {
    let caps = vec!["ac.runtime.text.v1".to_string()];
    let scenario = ComponentScenario {
        instances: 1,
        ops: vec![ScenarioOp::Send {
            instance: 0,
            msg: "M".to_string(),
        }],
    };
    let initials = ComponentInitials {
        per_instance: vec![Vec::new()],
    };
    let compiled = compile_component_scenario_with_initials(
        src,
        "p1346.at",
        LegacyWidgetAlias::Accept,
        &caps,
        &scenario,
        None,
        &initials,
    )
    .expect("component compiles");
    let states = observe_component_states(&compiled).expect("states observe");
    states
        .per_instance
        .first()
        .map(|f| {
            f.iter()
                .map(|(k, v)| (k.clone(), format!("{v:?}")))
                .collect()
        })
        .unwrap_or_default()
}

/// The component with the `[]Todo` list, a `[12]int` field initialized from
/// `days`, and the handler that counts them.
fn todo_src(days: &str) -> String {
    let source = "type Todo {\n    id: int\n    text: str\n    done: bool\n}\nwidget App {\n    msg { M }\n    model { var todos []Todo = []\n var days [12]int = DAYS_HERE\n var n int = 0 }\n    view { text .n {} }\n    on {\n        .M -> {\n            .todos.push(Todo { id: 1, text: \"abc\", done: false })\n            .todos.push(Todo { id: 2, text: \"d\", done: true })\n            .n = .todos.len() * 100 + .days.len() + .todos[0].text.len()\n        }\n    }\n}\n";;
    source.replace("DAYS_HERE", days)
}

/// The first diagnostic (`code: message`) of a component that is refused.
fn component_err(src: &str) -> String {
    let caps = vec!["ac.runtime.text.v1".to_string()];
    let scenario = ComponentScenario {
        instances: 1,
        ops: vec![ScenarioOp::Send {
            instance: 0,
            msg: "M".to_string(),
        }],
    };
    let initials = ComponentInitials {
        per_instance: vec![Vec::new()],
    };
    match compile_component_scenario_with_initials(
        src,
        "p1346.at",
        LegacyWidgetAlias::Accept,
        &caps,
        &scenario,
        None,
        &initials,
    ) {
        Ok(_) => panic!("expected the component to be refused: {src}"),
        Err(ds) => format!("{}: {}", ds[0].code, ds[0].message),
    }
}

/// `[]Todo` model state keeps growing through the handler. The
/// length-prefixed field is a fixed-length array (Design 82): its initializer
/// must carry the declared length, and a short one is refused by name.
#[test]
fn plan1346_v01_v06_age_list_state_grows_and_fixed_field_keeps_its_length() {
    let short = component_err(&todo_src("[31, 28]"));
    assert!(short.contains("source.array-length"), "{short}");
    let todo = todo_src("[31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]");
    let fields = component(&todo);
    let n = fields
        .iter()
        .find(|(k, _)| k == "n")
        .map(|(_, v)| v.clone())
        .unwrap_or_default();
    // 2 todos * 100 + the 12 declared day values + the 3 characters of "abc".
    assert!(n.contains("215"), "todos grew and days read: {fields:?}");
}

// ---- V-06: the `build_gcand` parameter shape, spellings crossed ----------

/// Four nested-list parameters and two integers, every parameter written
/// in a different spelling, answering a nested list: the bracket and the
/// `List` program run the same and release the same buffers (the AAC
/// `syntax_smoke.at` `build_gcand` shape — the AAC source itself is not
/// rewritten).
#[test]
fn plan1346_v06_gcand_parameter_shape_twin_agrees() {
    let bracket = "fn build(decls [][]int, t1 []List<int>, ef1 List<[]int>, toks1 List<List<int>>, start int, end int) List<List<int>> {\n var out [][]int = []\n out.push([start].move)\n out.push([end].move)\n return out\n}\nfn main() int {\n var a []List<int> = []\n var b List<[]int> = []\n var c [][]int = []\n var d List<List<int>> = []\n var r []List<int> = build(a, b, c, d, 3, 4)\n return r.len() * 10 + r[0][0] + r[1][0]\n}\n";
    let lists = "fn build(decls List<List<int>>, t1 List<List<int>>, ef1 List<List<int>>, toks1 List<List<int>>, start int, end int) List<List<int>> {\n var out List<List<int>> = []\n out.push([start].move)\n out.push([end].move)\n return out\n}\nfn main() int {\n var a List<List<int>> = []\n var b List<List<int>> = []\n var c List<List<int>> = []\n var d List<List<int>> = []\n var r List<List<int>> = build(a, b, c, d, 3, 4)\n return r.len() * 10 + r[0][0] + r[1][0]\n}\n";
    let (a, allocs_a) = run_released(bracket, "gcand bracket");
    let (b, allocs_b) = run_released(lists, "gcand list");
    assert_eq!((a, allocs_a), (27, allocs_b));
}

// ---- V-09: `[]u8` and `[]byte` are the same element type -----------------

/// A `[]u8` value initializes a `[]byte` parameter and the other way round;
/// 0, 255, 128 and an empty byte list read back as unsigned.
#[test]
fn plan1346_v09_u8_and_byte_spellings_cross() {
    let src = "fn sum(b []byte) int {\n var t = 0\n for v in b { t = t + v.to(int) }\n return t\n}\nfn echo(b []u8) []byte {\n var out []byte = []\n for v in b { out.push(v) }\n return out\n}\nfn main() int {\n var data []u8 = [0u8, 255u8, 128u8]\n var empty []byte = []\n var back List<byte> = echo(data)\n return sum(data) * 100 + sum(back) + empty.len() + back[0].to(int)\n}\n";
    assert_eq!(run_released(src, "u8/byte").0, 383 * 100 + 383);
}
