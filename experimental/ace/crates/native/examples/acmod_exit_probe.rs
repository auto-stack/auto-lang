//! PLAN-1165 T-03 probe: a failing entry returns a named status.
//!
//! One instance takes a failing call (integer division by a runtime zero):
//! the entry answers a negative status, the root stays at its last commit,
//! the next call on the same instance still works, the other instance is
//! untouched and the host process keeps running. The module imports no
//! `ExitProcess` (the loader's forbidden-import audit would refuse it).
//!
//! Usage: `ACE_TEXT_RUNTIME_LIB=<lib> acmod_exit_probe <app.at> <out-dir>`

use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_native::{acmod, acmod_load};
use std::path::PathBuf;

fn main() {
    let mut args = std::env::args().skip(1);
    let source_path = args
        .next()
        .expect("usage: acmod_exit_probe <app.at> <out-dir>");
    let out_dir = PathBuf::from(
        args.next()
            .expect("usage: acmod_exit_probe <app.at> <out-dir>"),
    );
    let src = std::fs::read_to_string(&source_path).expect("read source");
    let runtime = std::env::var_os("ACE_TEXT_RUNTIME_LIB")
        .expect("ACE_TEXT_RUNTIME_LIB is not set: prepare the text runtime");
    let capabilities = ["ac.runtime.text.v1".to_string(), "json.value/1".to_string()];
    let product = acmod::build_root(
        &src,
        &source_path,
        LegacyWidgetAlias::Accept,
        &capabilities,
        &out_dir,
        &[PathBuf::from(runtime)],
    )
    .unwrap_or_else(|e| fail(&format!("build_root: {e}")));
    let receipt = acmod_load::parse_receipt(&product.receipt_json)
        .unwrap_or_else(|e| fail(&format!("receipt: {e}")));
    let state = receipt
        .state
        .as_ref()
        .unwrap_or_else(|| fail("no state block"));
    // The import audit is part of `build_root` (verify refuses ExitProcess);
    // re-read the image so the evidence names the real import set.
    let summary = acmod_load::inspect(&product.module_path)
        .unwrap_or_else(|e| fail(&format!("inspect: {e}")));
    for name in &summary.imports {
        if acmod_load::FORBIDDEN_IMPORTS.contains(&name.as_str()) {
            fail(&format!("module imports {name}"));
        }
    }
    println!("imports  : {:?}", summary.imports);

    let module = acmod_load::LoadedModule::load(&product.module_path, &receipt)
        .unwrap_or_else(|e| fail(&format!("load: {e}")));
    let slots = (state.size as usize).div_ceil(8);
    let mut roots = [vec![0u64; slots], vec![0u64; slots]];
    let entry = |kind: &str, msg: Option<&str>| -> String {
        product
            .entries
            .iter()
            .find(|e| e.kind.as_str() == kind && e.msg.as_deref() == msg)
            .unwrap_or_else(|| fail(&format!("no {kind} entry {msg:?}")))
            .symbol
            .clone()
    };
    let call = |symbol: &str, slot: &mut Vec<u64>| -> i32 {
        let s = module.symbol(symbol).expect("entry export");
        // Safety: the exported wrapper frame is `(i64) -> i32`.
        unsafe {
            let f: extern "C" fn(i64) -> i32 = std::mem::transmute(s.address());
            f(slot.as_mut_ptr() as i64)
        }
    };
    let cell_symbol = |name: &str| -> String {
        product
            .cells
            .iter()
            .find(|c| c.name == name)
            .unwrap_or_else(|| fail(&format!("no cell {name}")))
            .symbol
            .clone()
    };
    let count = cell_symbol("count");
    let name_cell = cell_symbol("name");
    let read_text = |slot: &mut Vec<u64>| -> Vec<u8> {
        let s = module.symbol(&name_cell).expect("field entry");
        let mut buf = vec![0u8; 64];
        let mut status: i32 = 0;
        // Safety: `(i64, i64, i32, i64) -> i32`.
        let written = unsafe {
            let f: extern "C" fn(i64, i64, i32, i64) -> i32 = std::mem::transmute(s.address());
            f(
                slot.as_mut_ptr() as i64,
                buf.as_mut_ptr() as i64,
                buf.len() as i32,
                &mut status as *mut i32 as i64,
            )
        };
        if status != 0 || written < 0 {
            fail(&format!("text read refused ({status}/{written})"));
        }
        buf.truncate(written as usize);
        buf
    };
    let read = |slot: &mut Vec<u64>| -> i32 {
        let s = module.symbol(&count).expect("field entry");
        let mut out: i32 = 0;
        let mut status: i32 = 0;
        // Safety: `(i64, i64, i32, i64) -> i32`.
        unsafe {
            let f: extern "C" fn(i64, i64, i32, i64) -> i32 = std::mem::transmute(s.address());
            let _ = f(
                slot.as_mut_ptr() as i64,
                &mut out as *mut i32 as i64,
                4,
                &mut status as *mut i32 as i64,
            );
        }
        out
    };

    let init = entry("init", None);
    for slot in roots.iter_mut() {
        if call(&init, slot) != 0 {
            fail("init returned non-zero");
        }
    }
    let inc = entry("handler", Some("Inc"));
    let boom = entry("handler", Some("Boom"));
    call(&inc, &mut roots[0]);
    call(&inc, &mut roots[0]);
    if read(&mut roots[0]) != 2 || read(&mut roots[1]) != 0 {
        fail("the 2:0 setup did not hold");
    }
    println!("setup    : a=2 b=0");

    let set = entry("handler", Some("Set"));
    call(&set, &mut roots[0]);
    if read_text(&mut roots[0]) != b"Solarized" {
        fail("the Set entry did not land");
    }
    println!("owned    : a.name=\"Solarized\"");

    let failed = call(&boom, &mut roots[0]);
    if failed >= 0 {
        fail(&format!(
            "the failing entry answered {failed}, want negative"
        ));
    }
    println!("failed   : status={failed}");
    if read(&mut roots[0]) != 2 {
        fail("the failing call did not leave the root at its last commit");
    }
    println!("rollback : a still 2 (last commit)");
    if read_text(&mut roots[0]) != b"Solarized" {
        fail("the rollback did not restore the owned cell");
    }
    println!("owned    : a.name still \"Solarized\" (old value restored, new clone freed)");

    let again = call(&inc, &mut roots[0]);
    if again != 0 || read(&mut roots[0]) != 3 {
        fail(&format!("the instance did not survive: status={again}"));
    }
    let other = call(&inc, &mut roots[1]);
    if other != 0 || read(&mut roots[1]) != 1 {
        fail(&format!("the other instance was disturbed: status={other}"));
    }
    println!("alive    : a=3 b=1 (host process still running)");

    let release = |slot: &mut Vec<u64>| -> i32 {
        let s = module.symbol(&state.release_entry).expect("release export");
        // Safety: `(i64) -> i32`.
        unsafe {
            let f: extern "C" fn(i64) -> i32 = std::mem::transmute(s.address());
            f(slot.as_mut_ptr() as i64)
        }
    };
    for slot in roots.iter_mut() {
        release(slot);
    }
    println!("PROBE PASS");
}

fn fail(message: &str) -> ! {
    println!("PROBE FAIL: {message}");
    std::process::exit(1)
}
