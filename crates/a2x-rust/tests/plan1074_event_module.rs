//! PLAN-1074 T-02 (W3): the A2R event module really builds as a Rust cdylib
//! and the exported surface drives the counter trajectory.
//!
//! This is an explicit BUILD-LANE test (it invokes `rustc`), `#[ignore]`d for
//! the daily tier by the 2026-11-14 test ruling: run it manually after the
//! producer changes, then let the auto-ui host cases consume the published
//! module. Output lands in the plan's material dir (never in the repo):
//! `PLAN1074_ARTIFACTS` (default `D:/autostack/plan-artifacts/plan-1074`).

use ace_a2x_rust::{assemble_event_program_module, ModuleEntryKind};
use ace_core::source::age_component::compile_component_event_program_allow_stateless;
use ace_core::source::age_h0::LegacyWidgetAlias;
use libloading::{Library, Symbol};

const COUNTER: &str = r#"node Counter {
    msg { Inc, Dec, Reset }
    model { var count int = 0 }
    view {
        col {
            text "Counter"
            row {
                button "-" { onclick: .Dec }
                button "Reset" { onclick: .Reset }
                button "+" { onclick: .Inc }
            }
        }
    }
    on {
        .Inc -> { .count += 1 }
        .Dec -> { .count -= 1 }
        .Reset -> { .count = 0 }
    }
}"#;

fn scratch() -> std::path::PathBuf {
    let root = std::env::var_os("PLAN1074_ARTIFACTS")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from("D:/autostack/plan-artifacts/plan-1074"));
    let dir = root.join(format!(
        "a2r-module-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn editor_intrinsics_emit_typed_widget_host_imports() {
    let source = r#"node Editor {
    msg { Update }
    model { var result str = "" }
    view { text "Editor" {} }
    on {
        .Update -> {
            let written = code_editor_set_text("probe", "你好")
            if written {
                .result = code_editor_text("probe")
            }
        }
    }
}"#;
    let program = compile_component_event_program_allow_stateless(
        source,
        "editor.at",
        LegacyWidgetAlias::Accept,
        &[
            "ac.runtime.text.v1".to_owned(),
            "widget.editor/1".to_owned(),
        ],
        None,
        true,
    )
    .unwrap();
    let module = assemble_event_program_module(&program, "probe", "probe").unwrap();
    assert!(module.lib_rs.contains("a2r.widget.bind.v1"));
    assert!(module.lib_rs.contains(
        "a2r_widget_call(\"auto.widget.editor.set-text.v1\", &[widget_abi::Arg::text(arg0), widget_abi::Arg::text(arg1)])"
    ));
    assert!(module.lib_rs.contains("a2r_widget_read_text(&text)"));
}

#[test]
fn p035_search_intrinsic_emits_typed_widget_host_import() {
    let source = r#"node SearchProbe {
    msg { Search }
    model { var result str = "" }
    view { text "Search" {} }
    on {
        .Search -> {
            .result = code_editor_search("probe", "{}")
        }
    }
}"#;
    let program = compile_component_event_program_allow_stateless(
        source,
        "search.at",
        LegacyWidgetAlias::Accept,
        &[
            "ac.runtime.text.v1".to_owned(),
            "widget.editor/1".to_owned(),
        ],
        None,
        true,
    )
    .unwrap();
    let module = assemble_event_program_module(&program, "probe", "probe").unwrap();
    assert!(module.lib_rs.contains("a2r.widget.bind.v1"));
    assert!(module.lib_rs.contains(
        "a2r_widget_call(\"auto.widget.editor.search.v1\", &[widget_abi::Arg::text(arg0), widget_abi::Arg::text(arg1)])"
    ));
}

#[test]
fn text_fallback_keeps_the_original_owned_title_available() {
    let source = r#"node TitleProbe {
    model { var out str = "waiting" }
    msg { Write }
    view { text f"${.out}" {} }
    on {
        .Write -> {
            let title str = .out + " title"
            var chosen str = title
            try {
                let d = json.parse("{}")
                chosen = d.title ?? title
            } catch {
                chosen = "parse failed"
            }
            .out = chosen
        }
    }
}"#;
    let program = compile_component_event_program_allow_stateless(
        source,
        "title.at",
        LegacyWidgetAlias::Accept,
        &["ac.runtime.text.v1".to_owned(), "json.value/1".to_owned()],
        None,
        true,
    )
    .unwrap();
    assemble_event_program_module(&program, "probe", "probe").unwrap();
}

#[test]
#[ignore = "explicit build lane: invokes rustc; daily tier consumes the published module"]
fn plan1074_event_module_builds_and_loads() {
    let program = compile_component_event_program_allow_stateless(
        COUNTER,
        "counter.at",
        LegacyWidgetAlias::Accept,
        &["ac.runtime.text.v1".to_string()],
        None,
        true,
    )
    .expect("counter event program compiles");
    let module =
        assemble_event_program_module(&program, "probe", "probe").expect("module assembles");
    eprintln!("entries: {:?}", module.entries);
    eprintln!("cells: {:?}", module.cells);
    let dir = scratch();
    let lib_rs = dir.join("lib.rs");
    std::fs::write(&lib_rs, &module.lib_rs).expect("write lib.rs");
    let dll = dir.join("a2r_probe.dll");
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

    unsafe {
        let lib = Library::new(&dll).expect("load cdylib");
        let init: Symbol<extern "C" fn() -> i32> = lib.get(b"a2r.init.v1").unwrap();
        let seed: Symbol<extern "C" fn(i32) -> i32> = lib.get(b"a2r.seed.v1").unwrap();
        let inc: Symbol<extern "C" fn() -> i32> = lib.get(b"a2r.call.2.v1").unwrap();
        let reset: Symbol<extern "C" fn() -> i32> = lib.get(b"a2r.call.4.v1").unwrap();
        let count: Symbol<extern "C" fn() -> i64> = lib.get(b"a2r.cell.0.v1").unwrap();
        let text: Symbol<extern "C" fn(*mut u8, i32) -> i32> = lib.get(b"a2r.text.5.v1").unwrap();
        assert_eq!(init(), 0, "init status");
        assert_eq!(count(), 0, "initial count");
        assert_eq!(inc(), 0, "inc status");
        assert_eq!(count(), 1, "after Inc");
        assert_eq!(inc(), 0, "inc status");
        assert_eq!(count(), 2, "after Inc");
        assert_eq!(reset(), 0, "reset status");
        assert_eq!(count(), 0, "after Reset");
        assert_eq!(seed(7), 0, "seed status");
        assert_eq!(count(), 7, "after seed");
        let mut buf = [0u8; 32];
        let len = text(buf.as_mut_ptr(), buf.len() as i32);
        assert_eq!(len, 7, "text length");
        assert_eq!(&buf[..7], b"Counter");
    }
    assert!(module
        .entries
        .iter()
        .any(|e| e.kind == ModuleEntryKind::Init && e.symbol == "a2r.init.v1"));
    eprintln!("module dir: {}", dir.display());
}

/// The same build lane for a `str`/`bool` model: owned string cells free the
/// old buffer before a write, the getter copies the current bytes, and the
/// seed entry crosses a borrowed string pair and preserves a 64-bit cell.
#[test]
#[ignore = "explicit build lane: invokes rustc; daily tier consumes the published module"]
fn plan1074_event_module_str_bool_cells() {
    use ace_a2x_rust::assemble_event_program_module;
    use ace_core::source::age_component::compile_component_event_program_allow_stateless;
    use ace_core::source::age_h0::LegacyWidgetAlias;
    use libloading::{Library, Symbol};

    const SRC: &str = r#"node C {
    msg { Set }
    model {
        var count int = 0
        var name str = "Auto"
        var dark bool = false
        var stamp i64 = 0
        var items []int = []
    }
    view { text "x" }
    on {
        .Set -> { .name = "S"; .dark = !.dark; .count = 1 }
    }
}"#;
    let program = compile_component_event_program_allow_stateless(
        SRC,
        "c.at",
        LegacyWidgetAlias::Accept,
        &["ac.runtime.text.v1".to_string()],
        None,
        true,
    )
    .expect("str/bool/i64 event program compiles");
    let module = assemble_event_program_module(&program, "probe", "probe").expect("module");
    assert_eq!(module.cells.len(), 4);
    assert!(module.cells.iter().any(|c| c.name == "name" && c.str_cell));
    let cell_symbol = |name: &str| {
        module
            .cells
            .iter()
            .find(|c| c.name == name)
            .unwrap()
            .symbol
            .as_bytes()
    };
    let dir = scratch();
    let lib_rs = dir.join("lib.rs");
    std::fs::write(&lib_rs, &module.lib_rs).expect("write lib.rs");
    let dll = dir.join("a2r_probe_str.dll");
    let out = std::process::Command::new("rustc")
        .args(["--edition", "2021", "--crate-type", "cdylib", "-o"])
        .arg(&dll)
        .arg(&lib_rs)
        .current_dir(&dir)
        .output()
        .expect("spawn rustc");
    assert!(
        out.status.success(),
        "rustc failed:
{}",
        String::from_utf8_lossy(&out.stderr)
    );
    unsafe {
        let lib = Library::new(&dll).expect("load cdylib");
        let init: Symbol<extern "C" fn() -> i32> = lib.get(b"a2r.init.v1").unwrap();
        let seed: Symbol<extern "C" fn(i32, i64, i32, i32, i64) -> i32> =
            lib.get(b"a2r.seed.v1").unwrap();
        let set: Symbol<extern "C" fn() -> i32> = lib.get(b"a2r.call.2.v1").unwrap();
        let count: Symbol<extern "C" fn() -> i64> = lib.get(cell_symbol("count")).unwrap();
        let name: Symbol<extern "C" fn(*mut u8, i32) -> i32> =
            lib.get(cell_symbol("name")).unwrap();
        let dark: Symbol<extern "C" fn() -> i64> = lib.get(cell_symbol("dark")).unwrap();
        let stamp: Symbol<extern "C" fn() -> i64> = lib.get(cell_symbol("stamp")).unwrap();
        let mut buf = [0u8; 64];
        assert_eq!(init(), 0, "init status");
        assert_eq!(count(), 0, "initial count");
        assert_eq!(dark(), 0, "initial dark");
        let n = name(buf.as_mut_ptr(), buf.len() as i32);
        assert_eq!(&buf[..n as usize], b"Auto", "initial name");
        assert_eq!(set(), 0, "set status");
        assert_eq!(count(), 1, "count after Set");
        assert_eq!(dark(), 1, "dark toggled");
        let n = name(buf.as_mut_ptr(), buf.len() as i32);
        assert_eq!(&buf[..n as usize], b"S", "name after Set");
        let replacement = "Zed";
        assert_eq!(
            seed(
                5,
                replacement.as_ptr() as i64,
                replacement.len() as i32,
                1,
                -5_000_000_000,
            ),
            0,
            "seed status"
        );
        assert_eq!(count(), 5, "count seeded");
        assert_eq!(dark(), 1, "dark seeded");
        assert_eq!(stamp(), -5_000_000_000, "i64 stamp seeded");
        let n = name(buf.as_mut_ptr(), buf.len() as i32);
        assert_eq!(&buf[..n as usize], b"Zed", "name seeded");
    }
    eprintln!("module dir: {}", dir.display());
}

/// PLAN-1190 (W3 A2R, 012-clock): `storage.get` / `storage.set` and a
/// package empty-text-list local assigned into a `[]str` model field assemble
/// cleanly onto the A2R module runtime without `a2x.unsupported-expr`.
#[test]
fn plan1190_storage_and_dyn_text_list_assemble_on_a2r() {
    const SRC: &str = r#"
widget ClockProbe {
    msg { Save, Load }
    model {
        var alarm str = ""
        var rows []str = []
    }
    view { text "probe" {} }
    on {
        .Save -> {
            storage.set("clock.alarms.0", "07:30")
            var next []str = []
            next.push("Beijing")
            .rows = next
        }
        .Load -> {
            .alarm = storage.get("clock.alarms.0")
        }
    }
}
"#;
    let units = vec![ace_core::source::packages::PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: "app".into(),
        source: SRC.into(),
        provider: None,
    }];
    let caps = vec![
        "ac.runtime.text.v1".to_string(),
        "json.value/1".to_string(),
        ace_core::source::packages::PACKAGES_CAPABILITY.to_string(),
    ];
    let mut checked = ace_core::source::age_package::compile_age_package_event_program(
        &units,
        "app::app",
        LegacyWidgetAlias::Accept,
        &caps,
        None,
        true,
    )
    .expect("clock probe compiles");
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
    let program = ace_core::source::age_component::ComponentEventProgram {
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
    };
    let emitted = assemble_event_program_module(&program, "s1190", "s1190")
        .expect("storage and dyn-text list lower on A2R");
    assert!(emitted.lib_rs.contains("a2x_widget_storage_get("));
    assert!(emitted.lib_rs.contains("a2x_widget_storage_set("));
    assert!(emitted.lib_rs.contains("a2x_coll_list_dyn_to_str("));
}

#[test]
fn a2r_http_and_json_intrinsics_assemble_cleanly() {
    const SRC: &str = r#"
widget HttpJsonProbe {
    msg { Fetch }
    model {
        var out str = ""
        var count int = 0
        var has_key bool = false
    }
    view { text "probe" {} }
    on {
        .Fetch -> {
            let doc = Http.get_json("/api/items")
            .has_key = json.has_key(doc, "name")
            let obj = json.parse("{\"n\":7,\"label\":\"ok\"}")
            .count = json.object_i32("{\"n\":7}", "n", 0)
            .out = json.object_text("{\"label\":\"ok\"}", "label", "")
            let posted = Http.post_json("/api/items", json.stringify(obj))
            let deleted = Http.delete("/api/items/1")
            if .has_key && deleted != "" {
                .out = posted
            }
        }
    }
}
"#;
    let units = vec![ace_core::source::packages::PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: "app".into(),
        source: SRC.into(),
        provider: None,
    }];
    let caps = vec![
        "ac.runtime.text.v1".to_string(),
        "http.client/1".to_string(),
        "json.value/1".to_string(),
        ace_core::source::packages::PACKAGES_CAPABILITY.to_string(),
    ];
    let mut checked = ace_core::source::age_package::compile_age_package_event_program(
        &units,
        "app::app",
        LegacyWidgetAlias::Accept,
        &caps,
        None,
        true,
    )
    .expect("http+json probe compiles");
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
    let program = ace_core::source::age_component::ComponentEventProgram {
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
    };
    let emitted = assemble_event_program_module(&program, "s_http_json", "s_http_json")
        .expect("http and json intrinsics lower cleanly on A2R");
    assert!(emitted.lib_rs.contains("a2r.http.bind.v1"));
    assert!(emitted.lib_rs.contains("a2x_widget_http_get_json("));
    assert!(emitted.lib_rs.contains("a2x_widget_http_send("));
    assert!(emitted.lib_rs.contains("a2x_widget_http_delete("));
    assert!(emitted.lib_rs.contains("a2x_json_parse("));
    assert!(emitted.lib_rs.contains("a2x_json_stringify("));
    assert!(emitted.lib_rs.contains("a2x_json_has_key("));
    assert!(emitted.lib_rs.contains("a2x_json_object_i32("));
    assert!(emitted.lib_rs.contains("a2x_json_object_text("));
}

#[test]
fn a2r_dyn_unpack_list_and_typed_list_lower_cleanly() {
    const SRC: &str = r#"
widget DynListProbe {
    msg { Load }
    model {
        var total int = 0
        var count int = 0
    }
    view { text "probe" {} }
    on {
        .Load -> {
            let rows List = json.parse("[10, 20, 30]")
            .count = rows.len()
            let nums []int = json.parse("[10, 20, 30]")
            var acc int = 0
            for n in nums {
                acc = acc + n
            }
            .total = acc
        }
    }
}
"#;
    let units = vec![ace_core::source::packages::PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: "app".into(),
        source: SRC.into(),
        provider: None,
    }];
    let caps = vec![
        "ac.runtime.text.v1".to_string(),
        "json.value/1".to_string(),
        ace_core::source::packages::PACKAGES_CAPABILITY.to_string(),
    ];
    let mut checked = ace_core::source::age_package::compile_age_package_event_program(
        &units,
        "app::app",
        LegacyWidgetAlias::Accept,
        &caps,
        None,
        true,
    )
    .expect("dyn list probe compiles");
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
    let program = ace_core::source::age_component::ComponentEventProgram {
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
    };
    let emitted = assemble_event_program_module(&program, "s_dyn_list", "s_dyn_list")
        .expect("dyn -> list lowers cleanly on A2R");
    assert!(emitted.lib_rs.contains("a2x_dyn_unpack_list("));
    assert!(emitted.lib_rs.contains("a2x_dyn_unpack_list_i32("));
}

fn dyn_share_list_module_source() -> String {
    const SRC: &str = r#"
widget DynShareProbe {
    msg { Run }
    model {
        var out str = ""
        var count int = 0
        var items List = []
    }
    view { text "probe" {} }
    on {
        .Run -> {
            let dyn_val = json.parse("{\"k\":42}")
            let copy_a = dyn_val
            let copy_b = dyn_val
            .out = f"{dyn_val}"
            .out = dyn_val.k.str()
            .out = .count.str()
            .out = "value: " + dyn_val.k
            var acc List = []
            acc.push(copy_a)
            acc.push(copy_b)
            acc.push(acc[0])
            let extras []int = [1, 2, 3]
            var summary List = []
            if .count >= 0 {
                summary.push({ name: "g", members: extras })
            }
            .count = extras.len() + acc.len() + summary.len()
            .items = summary
        }
    }
}
"#;
    let units = vec![ace_core::source::packages::PackageModuleInput {
        package: "app".into(),
        version: "1.0.0".into(),
        id: "app".into(),
        source: SRC.into(),
        provider: None,
    }];
    let caps = vec![
        "ac.runtime.text.v1".to_string(),
        "json.value/1".to_string(),
        ace_core::source::packages::PACKAGES_CAPABILITY.to_string(),
    ];
    let mut checked = ace_core::source::age_package::compile_age_package_event_program(
        &units,
        "app::app",
        LegacyWidgetAlias::Accept,
        &caps,
        None,
        true,
    )
    .expect("dyn share probe compiles");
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
    let program = ace_core::source::age_component::ComponentEventProgram {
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
    };
    let emitted = assemble_event_program_module(&program, "s_dyn_share", "s_dyn_share")
        .expect("dyn share, list push, object ctor, and display lower cleanly on A2R");
    emitted.lib_rs
}

#[test]
fn a2r_dyn_share_list_push_object_ctor_and_display() {
    let source = dyn_share_list_module_source();
    let (_, handler) = source
        .split_once("fn fn___age_ev_on_Run(")
        .expect("Run handler");
    let (handler, _) = handler.split_once("\n}").expect("end of Run handler");
    for call in ["a2x_str_display_dyn(&e", "a2x_str_display_i32("] {
        let display = handler
            .lines()
            .find(|line| line.contains(call))
            .expect("display helper call");
        assert!(display.trim_end().ends_with(")?;"), "{display}");
    }
    assert!(handler.contains("a2x_dyn_share("));
    assert!(handler.contains("a2x_dyn_clone("));
}

#[test]
#[ignore = "explicit build lane: invokes rustc on the generated dynamic module"]
fn a2r_dyn_share_list_push_object_ctor_and_display_compile_with_rustc() {
    let source = dyn_share_list_module_source();
    let dir = scratch();
    let rs_path = dir.join("lib.rs");
    let rmeta_path = dir.join("libdyn_share.rmeta");
    std::fs::write(&rs_path, source).expect("write generated rust module");
    let out = std::process::Command::new("rustc")
        .args([
            "--edition",
            "2021",
            "--crate-type",
            "cdylib",
            "--emit=metadata",
            "-A",
            "warnings",
            "-o",
        ])
        .arg(&rmeta_path)
        .arg(&rs_path)
        .output()
        .expect("invoke rustc");
    let _ = std::fs::remove_file(&rs_path);
    let _ = std::fs::remove_file(&rmeta_path);
    let _ = std::fs::remove_dir(dir);
    assert!(
        out.status.success(),
        "generated rust module failed rustc:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn record_seed_and_pack_module() -> ace_a2x_rust::EventModuleSource {
    let source = r#"
type Label {
    text Str
    active bool
}
type Row {
    label Label
    values List<int>
}
node RecordProbe {
    model {
        var count int = 0
        var row Row = Row { label: Label { text: "original", active: false }, values: [1] }
        var result str = ""
    }
    msg { Save }
    view { text "Rows" {} }
    on {
        .Save -> {
            let rebuilt Row = json.parse(json.stringify(.row))
            .result = json.stringify(rebuilt)
            .count = .row.values.len()
        }
    }
}
"#;
    let program = ace_core::source::age_component::compile_component_event_program_root(
        source,
        "seed_record.at",
        LegacyWidgetAlias::Accept,
        &["ac.runtime.text.v1".to_owned(), "json.value/1".to_owned()],
        None,
        true,
    )
    .expect("checked record fixture");
    assemble_event_program_module(&program, "record-seed", "record-seed")
        .expect("assemble record seed and dynamic pack")
}

#[test]
fn record_seed_and_pack_emit_checked_layout() {
    let module = record_seed_and_pack_module();
    let seed = module
        .entries
        .iter()
        .find(|entry| entry.kind == ModuleEntryKind::Seed)
        .expect("seed export");
    assert_eq!(seed.params, ["i32", "i64", "i32", "i64", "i32"]);
    assert!(module.lib_rs.contains("fn a2x_dyn_pack_RecRow("));
    assert!(module.lib_rs.contains("fn a2x_dyn_pack_RecLabel("));
    assert!(module.lib_rs.contains("a2x_dyn_unpack_list_with(value"));
}

#[test]
#[ignore = "explicit build lane: builds and loads the generated record seed cdylib"]
fn record_seed_and_pack_round_trip() {
    let module = record_seed_and_pack_module();
    let dir = scratch();
    let source = dir.join("lib.rs");
    let binary = dir.join(format!("record_seed{}", std::env::consts::DLL_SUFFIX));
    std::fs::write(&source, module.lib_rs).expect("write generated source");
    let out = std::process::Command::new("rustc")
        .args(["--edition=2021", "--crate-type=cdylib", "-A", "warnings", "-o"])
        .arg(&binary)
        .arg(&source)
        .output()
        .expect("invoke rustc");
    assert!(
        out.status.success(),
        "generated record module failed rustc:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );

    unsafe {
        let lib = Library::new(&binary).expect("open record module");
        let init: Symbol<extern "C" fn() -> i32> = lib.get(b"a2r.init.v1").unwrap();
        let seed: Symbol<extern "C" fn(i32, i64, i32, i64, i32) -> i32> =
            lib.get(b"a2r.seed.v1").unwrap();
        let save = module
            .entries
            .iter()
            .find(|entry| entry.msg.as_deref() == Some("Save"))
            .unwrap();
        let save: Symbol<extern "C" fn() -> i32> = lib.get(save.symbol.as_bytes()).unwrap();
        let count = module.cells.iter().find(|cell| cell.name == "count").unwrap();
        let count: Symbol<extern "C" fn() -> i64> = lib.get(count.symbol.as_bytes()).unwrap();
        let result = module.cells.iter().find(|cell| cell.name == "result").unwrap();
        let result: Symbol<extern "C" fn(*mut u8, i32) -> i32> =
            lib.get(result.symbol.as_bytes()).unwrap();
        assert_eq!(init(), 0);

        let payload = r#"{"label":{"text":"中文","active":true},"values":[7,9]}"#;
        assert_eq!(seed(17, payload.as_ptr() as i64, payload.len() as i32, 0, 0), 0);
        let bad = r#"{"label":{"text":"wrong","active":0},"values":[3]}"#;
        assert_eq!(seed(99, bad.as_ptr() as i64, bad.len() as i32, 0, 0), -1);
        assert_eq!(count(), 17, "malformed record must leave scalar seeds intact");
        assert_eq!(save(), 0);
        assert_eq!(count(), 2, "packing must preserve the source record and its list");
        let mut buf = [0u8; 256];
        let size = result(buf.as_mut_ptr(), buf.len() as i32) as usize;
        assert_eq!(
            std::str::from_utf8(&buf[..size]).unwrap(),
            r#"{"label":{"active":true,"text":"中文"},"values":[7,9]}"#
        );
    }
    for output in std::fs::read_dir(&dir).unwrap() {
        std::fs::remove_file(output.unwrap().path()).unwrap();
    }
    std::fs::remove_dir(dir).unwrap();
}

#[test]
fn checked_document_ops_emit_typed_widget_host_imports() {
    let source = r#"node Docs {
    msg { Update }
    model { var result str = "" }
    view { text "Docs" {} }
    on {
        .Update -> {
            let opened = code_editor_document_open("doc", "meta")
            if opened {
                .result = code_editor_document_load("doc", "load")
                .result = code_editor_document_save("doc", "save")
                .result = code_editor_document_state("doc")
                .result = code_editor_disk_stamp("doc.at")
                .result = code_editor_apply_edits("doc", "edits")
                .result = code_editor_draft("doc", "draft")
                let closed = code_editor_document_close("doc")
            }
        }
    }
}"#;
    let program = compile_component_event_program_allow_stateless(
        source,
        "docs.at",
        LegacyWidgetAlias::Accept,
        &[
            "ac.runtime.text.v1".to_owned(),
            "widget.editor/1".to_owned(),
        ],
        None,
        true,
    )
    .expect("M5 document program compiles");
    let module = assemble_event_program_module(&program, "probe", "probe").unwrap();
    for symbol in [
        "auto.widget.editor.document-open.v1",
        "auto.widget.editor.document-close.v1",
        "auto.widget.editor.document-load.v1",
        "auto.widget.editor.document-save.v1",
        "auto.widget.editor.document-state.v1",
        "auto.widget.editor.disk-stamp.v1",
        "auto.widget.editor.apply-edits.v1",
        "auto.widget.editor.draft.v1",
    ] {
        assert!(
            module.lib_rs.contains(symbol),
            "A2R module must import checked op {symbol}"
        );
    }
}

#[test]
fn event_handler_only_loads_and_writes_touched_fields() {
    let source = r#"node MultiField {
    msg { IncA, ResetB }
    model {
        var a int = 1
        var b int = 2
        var c str = "stay"
    }
    view { text "MultiField" {} }
    on {
        .IncA -> { .a = .a + 1 }
        .ResetB -> { .b = 0 }
    }
}"#;
    let program = compile_component_event_program_allow_stateless(
        source,
        "multi.at",
        LegacyWidgetAlias::Accept,
        &["ac.runtime.text.v1".to_owned()],
        None,
        true,
    )
    .expect("multi-field program compiles");
    let module = assemble_event_program_module(&program, "multi", "multi").unwrap();
    let (_, inc_a) = module
        .lib_rs
        .split_once("fn fn___age_ev_on_IncA(")
        .expect("IncA handler");
    let (inc_a, _) = inc_a.split_once("\n}").expect("end of IncA handler");
    assert!(inc_a.contains("AGE_GLOBAL___age_ev_g_a"));
    assert!(
        !inc_a.contains("AGE_GLOBAL___age_ev_g_b"),
        "IncA must not touch untouched field b:\n{inc_a}"
    );
    assert!(
        !inc_a.contains("AGE_GLOBAL___age_ev_g_c"),
        "IncA must not touch untouched field c:\n{inc_a}"
    );

    let (_, reset_b) = module
        .lib_rs
        .split_once("fn fn___age_ev_on_ResetB(")
        .expect("ResetB handler");
    let (reset_b, _) = reset_b.split_once("\n}").expect("end of ResetB handler");
    assert!(reset_b.contains("AGE_GLOBAL___age_ev_g_b"));
    assert!(!reset_b.contains("AGE_GLOBAL___age_ev_g_a"));
    assert!(!reset_b.contains("AGE_GLOBAL___age_ev_g_c"));

    let (_, init) = module
        .lib_rs
        .split_once("fn fn___age_ev_init(")
        .expect("init fn");
    let (init, _) = init.split_once("\n}").expect("end of init fn");
    for field in ["a", "b", "c"] {
        assert!(
            init.contains(&format!("AGE_GLOBAL___age_ev_g_{field}")),
            "init must still initialize field {field}"
        );
    }
}
