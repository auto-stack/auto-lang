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
/// seed entry crosses a borrowed string pair.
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
    .expect("str/bool event program compiles");
    let module = assemble_event_program_module(&program, "probe", "probe").expect("module");
    assert_eq!(module.cells.len(), 3);
    assert!(module.cells.iter().any(|c| c.name == "name" && c.str_cell));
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
        let seed: Symbol<extern "C" fn(i32, i64, i32, i32) -> i32> =
            lib.get(b"a2r.seed.v1").unwrap();
        let set: Symbol<extern "C" fn() -> i32> = lib.get(b"a2r.call.2.v1").unwrap();
        let count: Symbol<extern "C" fn() -> i64> = lib.get(b"a2r.cell.0.v1").unwrap();
        let name: Symbol<extern "C" fn(*mut u8, i32) -> i32> = lib.get(b"a2r.str.1.v1").unwrap();
        let dark: Symbol<extern "C" fn() -> i64> = lib.get(b"a2r.cell.2.v1").unwrap();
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
            seed(5, replacement.as_ptr() as i64, replacement.len() as i32, 1),
            0,
            "seed status"
        );
        assert_eq!(count(), 5, "count seeded");
        assert_eq!(dark(), 1, "dark seeded");
        let n = name(buf.as_mut_ptr(), buf.len() as i32);
        assert_eq!(&buf[..n as usize], b"Zed", "name seeded");
    }
    eprintln!("module dir: {}", dir.display());
}
