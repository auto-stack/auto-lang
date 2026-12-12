//! PLAN-1192 (V-01): hidden object/record values in A2R event modules emit
//! real `a2x_coll_dyn_free` cleanup (no silent `a2x_coll_free_T*<T>` no-op)
//! and release owned `str` / nested container leaves across repeated rounds.

use ace_a2x_rust::{assemble_event_program_module, EventModuleSource, ModuleEntryKind};
use ace_core::source::age_component::ComponentEventProgram;
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package_event_program;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};
use libloading::{Library, Symbol};

const HIDDEN_OBJECT_OWNED_STR: &str = r#"node HiddenOwned {
    msg { Step }
    model {
        var count int = 0
        var board []int = []
    }
    view { button "Step" { onclick: .Step } }
    on {
        .Step -> {
            var i = 0
            for i < 2 {
                var cell = { label: "cell-ok", x: 1, y: 2 }
                .count += cell.x
                i += 1
            }
        }
    }
}"#;

const HIDDEN_OBJECT_SCALAR_DFS: &str = r#"node HiddenScalarDfs {
    msg { Reveal }
    model {
        var visited int = 0
        var board []int = []
    }
    view { button "Reveal" { onclick: .Reveal } }
    on {
        .Reveal -> {
            var i = 0
            for i < 2 {
                var cell = { x: 1, y: 2 }
                .visited += cell.x + cell.y
                i += 1
            }
        }
    }
}"#;

const HIDDEN_OBJECT_EARLY_ERROR: &str = r#"pub type Row {
    label: str,
    x: int,
}

fn sum_rows() int {
    let left = Row { label: "first-owned", x: 1 }
    var right = Row { label: "second-owned", x: 2 }
    if left.x == 1 {
        return left.x + right.x
    }
    return 0
}

node HiddenEarlyError {
    msg { Step }
    model {
        var count int = 0
        var board []int = []
    }
    view { button "Step" { onclick: .Step } }
    on {
        .Step -> {
            .count += sum_rows()
        }
    }
}"#;

fn compile_package(source: &str, name: &str) -> ComponentEventProgram {
    let units = vec![PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: "main".into(),
        source: source.into(),
        provider: None,
    }];
    let caps = vec![
        PACKAGES_CAPABILITY.to_string(),
        "ac.runtime.text.v1".to_string(),
    ];
    let mut checked = compile_age_package_event_program(
        &units,
        "app::main",
        LegacyWidgetAlias::Accept,
        &caps,
        None,
        true,
    )
    .unwrap_or_else(|e| panic!("{name} package compiles: {e:?}"));
    let mut plan = checked
        .checked
        .module_globals()
        .cloned()
        .unwrap_or_default();
    for (index, symbol) in checked.cell_names.iter().enumerate() {
        if !plan.facts.iter().any(|f| &f.symbol == symbol) {
            plan.facts.push(ace_core::verify::GlobalFact {
                symbol: symbol.clone(),
                name: checked
                    .fields
                    .get(index)
                    .map(|f| f.0.clone())
                    .unwrap_or_else(|| symbol.clone()),
                mutable: true,
            });
        }
    }
    checked.checked.set_module_globals(plan);
    ComponentEventProgram {
        checked: checked.checked,
        fields: checked.fields,
        handlers: checked.handlers,
        text_def_ids: checked.text_def_ids,
        scene_values: checked.scene_values,
        batch_values: checked.batch_values,
        init_def_id: "d___age_ev_init".to_string(),
        seed_def_id: "d___age_ev_seed".to_string(),
        cell_names: checked.cell_names,
        text_leaf_count: checked.text_leaf_count,
        list_fields: checked.list_fields,
        absent_handlers: checked.absent_handlers,
        hir_profile: checked.hir_profile,
    }
}

fn compile_and_check_dll(source: &str, name: &str, extra_probe: &str) -> (EventModuleSource, std::path::PathBuf) {
    let program = compile_package(source, name);
    let module =
        assemble_event_program_module(&program, name, name).expect("A2R module assembles");
    assert!(
        !module.lib_rs.contains("a2x_coll_free_T"),
        "generated lib.rs must not contain generic no-op a2x_coll_free_T*:\n{}",
        module.lib_rs
    );
    assert!(
        module.lib_rs.contains("a2x_coll_dyn_free"),
        "generated lib.rs should emit real a2x_coll_dyn_free calls"
    );

    let root = std::env::var_os("PLAN1192_ARTIFACTS")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from("D:/autostack/plan-artifacts/plan-1192"));
    let dir = root.join(format!(
        "v01-{name}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let lib_rs = dir.join("lib.rs");
    let mut full = module.lib_rs.clone();
    full.push_str(extra_probe);
    std::fs::write(&lib_rs, &full).expect("write lib.rs");
    let dll = dir.join(format!("{name}.dll"));
    let out = std::process::Command::new("rustc")
        .args(["--edition", "2021", "--crate-type", "cdylib", "-o"])
        .arg(&dll)
        .arg(&lib_rs)
        .current_dir(&dir)
        .output()
        .expect("spawn rustc");
    assert!(
        out.status.success(),
        "rustc failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    (module, dll)
}

#[test]
fn p1192_hidden_object_with_owned_str_and_scalar_dfs_lower_without_noop() {
    for (src, name) in [
        (HIDDEN_OBJECT_OWNED_STR, "owned_str"),
        (HIDDEN_OBJECT_SCALAR_DFS, "scalar_dfs"),
    ] {
        let program = compile_package(src, name);
        let module =
            assemble_event_program_module(&program, name, name).expect("A2R module assembles");
        assert!(
            !module.lib_rs.contains("a2x_coll_free_T"),
            "{name}: must not emit a2x_coll_free_T*"
        );
        assert!(
            module.lib_rs.contains("a2x_coll_dyn_free"),
            "{name}: must emit a2x_coll_dyn_free"
        );
    }
}

#[test]
#[ignore = "explicit build lane: invokes rustc"]
fn p1192_hidden_object_owned_str_releases_live_bytes_across_rounds() {
    let probe = r#"
#[export_name = "test.live_str_bytes"]
pub extern "C" fn test_live_str_bytes() -> i64 {
    a2x_coll_live_str_bytes()
}
"#;
    let (module, dll) = compile_and_check_dll(HIDDEN_OBJECT_OWNED_STR, "hidden_owned", probe);
    let step_sym = module
        .entries
        .iter()
        .find(|e| e.kind == ModuleEntryKind::Handler)
        .expect("handler entry")
        .symbol
        .clone();
    let count_sym = module
        .cells
        .iter()
        .find(|c| c.name == "count")
        .expect("count cell")
        .symbol
        .clone();
    unsafe {
        let lib = Library::new(&dll).expect("load cdylib");
        let init: Symbol<extern "C" fn() -> i32> = lib.get(b"a2r.init.v1").unwrap();
        let step: Symbol<extern "C" fn() -> i32> = lib.get(step_sym.as_bytes()).unwrap();
        let count: Symbol<extern "C" fn() -> i64> = lib.get(count_sym.as_bytes()).unwrap();
        let live_str: Symbol<extern "C" fn() -> i64> = lib.get(b"test.live_str_bytes").unwrap();

        assert_eq!(init(), 0);
        for round in 1..=5 {
            assert_eq!(step(), 0);
            assert_eq!(count(), round * 2);
            assert_eq!(
                live_str(),
                0,
                "owned str inside hidden object must be released at end of round {round}"
            );
        }
    }
    let _ = std::fs::remove_dir_all(dll.parent().unwrap());
}

#[test]
#[ignore = "explicit build lane: invokes rustc"]
fn p1192_hidden_object_scalar_dfs_runs_multiple_rounds() {
    let (module, dll) = compile_and_check_dll(HIDDEN_OBJECT_SCALAR_DFS, "hidden_dfs", "");
    let reveal_sym = module
        .entries
        .iter()
        .find(|e| e.kind == ModuleEntryKind::Handler)
        .expect("handler entry")
        .symbol
        .clone();
    let visited_sym = module
        .cells
        .iter()
        .find(|c| c.name == "visited")
        .expect("visited cell")
        .symbol
        .clone();
    unsafe {
        let lib = Library::new(&dll).expect("load cdylib");
        let init: Symbol<extern "C" fn() -> i32> = lib.get(b"a2r.init.v1").unwrap();
        let reveal: Symbol<extern "C" fn() -> i32> = lib.get(reveal_sym.as_bytes()).unwrap();
        let visited: Symbol<extern "C" fn() -> i64> = lib.get(visited_sym.as_bytes()).unwrap();

        assert_eq!(init(), 0);
        assert_eq!(reveal(), 0);
        assert_eq!(visited(), 6);
        assert_eq!(reveal(), 0);
        assert_eq!(visited(), 12);
    }
    let _ = std::fs::remove_dir_all(dll.parent().unwrap());
}

#[test]
#[ignore = "explicit build lane: invokes rustc"]
fn p1328_error_return_releases_the_already_moved_record_field() {
    let probe = r#"
#[export_name = "test.fail_second_alloc"]
pub extern "C" fn test_fail_second_alloc() {
    coll_with(|state| state.fault_alloc = state.alloc_count + 2);
}
#[export_name = "test.live_str_bytes"]
pub extern "C" fn test_live_str_bytes() -> i64 {
    a2x_coll_live_str_bytes()
}
"#;
    let (module, dll) = compile_and_check_dll(HIDDEN_OBJECT_EARLY_ERROR, "early_error", probe);
    let handler = module
        .entries
        .iter()
        .find(|entry| entry.kind == ModuleEntryKind::Handler)
        .expect("handler entry");
    let cell = module
        .cells
        .iter()
        .find(|cell| cell.name == "count")
        .expect("count cell");
    unsafe {
        let lib = Library::new(&dll).expect("load cdylib");
        let init: Symbol<extern "C" fn() -> i32> = lib.get(b"a2r.init.v1").unwrap();
        let step: Symbol<extern "C" fn() -> i32> = lib.get(handler.symbol.as_bytes()).unwrap();
        let count: Symbol<extern "C" fn() -> i64> = lib.get(cell.symbol.as_bytes()).unwrap();
        let fault: Symbol<extern "C" fn()> = lib.get(b"test.fail_second_alloc").unwrap();
        let live_str: Symbol<extern "C" fn() -> i64> = lib.get(b"test.live_str_bytes").unwrap();

        assert_eq!(init(), 0);
        fault();
        assert_eq!(step(), -1);
        assert_eq!(count(), 0, "the failing handler must not commit");
        assert_eq!(
            live_str(),
            0,
            "the first record's label must be released on the failing path"
        );
        assert_eq!(step(), 0);
        assert_eq!(count(), 3);
        assert_eq!(live_str(), 0);
    }
    let _ = std::fs::remove_dir_all(dll.parent().unwrap());
}
