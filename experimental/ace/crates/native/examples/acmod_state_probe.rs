//! PLAN-1165 T-01 probe: one state-root module serving two roots.
//!
//! Builds the given component source as a state-root module
//! (`acmod::build_root`), loads the pair, allocates two roots from the
//! module's own size, runs `init` on both, dispatches on both and reads the
//! first field back through its field entry before releasing both roots.
//!
//! Usage: `ACE_TEXT_RUNTIME_LIB=<lib> acmod_state_probe <app.at> <out-dir>`

use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_native::{acmod, acmod_load};
use std::io::Write;
use std::path::PathBuf;

fn main() {
    let mut args = std::env::args().skip(1);
    let source_path = args
        .next()
        .expect("usage: acmod_state_probe <app.at> <out-dir>");
    let out_dir = PathBuf::from(
        args.next()
            .expect("usage: acmod_state_probe <app.at> <out-dir>"),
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
    println!("module  : {}", product.module_path.display());
    println!("receipt : {}", product.receipt_path.display());
    let receipt = acmod_load::parse_receipt(&product.receipt_json)
        .unwrap_or_else(|e| fail(&format!("receipt: {e}")));
    if receipt.state_mode != acmod_load::STATE_MODE_ROOT {
        fail("receipt is not in root mode");
    }
    let root_state = receipt
        .state
        .as_ref()
        .unwrap_or_else(|| fail("no state block"));
    let module = acmod_load::LoadedModule::load(&product.module_path, &receipt)
        .unwrap_or_else(|e| fail(&format!("load: {e}")));

    // The size entry must agree with the receipt's size.
    let size_entry = module.symbol(&root_state.size_entry).expect("size entry");
    // Safety: the entry's frame is `() -> i32` by contract.
    let reported = unsafe {
        let f: extern "C" fn() -> i32 = std::mem::transmute(size_entry.address());
        f()
    };
    if reported as u32 != root_state.size {
        fail(&format!(
            "size entry {reported} != receipt {}",
            root_state.size
        ));
    }
    println!(
        "root    : size={} align={}",
        root_state.size, root_state.align
    );

    // Two roots, zero-initialized, 8-byte aligned.
    let slots = (root_state.size as usize).div_ceil(8);
    let mut roots = [vec![0u64; slots], vec![0u64; slots]];

    let entry_symbol = |kind: &str, msg: Option<&str>| -> String {
        product
            .entries
            .iter()
            .find(|entry| entry.kind.as_str() == kind && entry.msg.as_deref() == msg)
            .unwrap_or_else(|| fail(&format!("no {kind} entry {msg:?}")))
            .symbol
            .clone()
    };
    for (index, entry) in product.entries.iter().enumerate() {
        if entry.params.first().map(String::as_str) != Some("i64") {
            fail(&format!(
                "entry #{} ({}) does not lead with the state word: {:?}",
                index,
                entry.kind.as_str(),
                entry.params
            ));
        }
    }
    let init = entry_symbol("init", None);
    let inc = entry_symbol("handler", Some("Inc"));
    let count_field = receipt.cell_symbols[0].clone();

    let call_init = |slot: &mut Vec<u64>| -> i32 {
        let symbol = module.symbol(&init).expect("init export");
        // Safety: the init frame is `(i64) -> i32`.
        unsafe {
            let f: extern "C" fn(i64) -> i32 = std::mem::transmute(symbol.address());
            f(slot.as_mut_ptr() as i64)
        }
    };
    let call_inc = |slot: &mut Vec<u64>| -> i32 {
        let symbol = module.symbol(&inc).expect("Inc export");
        // Safety: the handler frame is `(i64) -> i32`.
        unsafe {
            let f: extern "C" fn(i64) -> i32 = std::mem::transmute(symbol.address());
            f(slot.as_mut_ptr() as i64)
        }
    };
    let read_count = |slot: &mut Vec<u64>, cap: i32| -> (i32, i32, i32) {
        let symbol = module.symbol(&count_field).expect("field entry");
        let mut out: i32 = 0;
        let mut status: i32 = 0;
        // Safety: the field frame is `(state, out, cap, status) -> i32`.
        let written = unsafe {
            let f: extern "C" fn(i64, i64, i32, i64) -> i32 = std::mem::transmute(symbol.address());
            f(
                slot.as_mut_ptr() as i64,
                &mut out as *mut i32 as i64,
                cap,
                &mut status as *mut i32 as i64,
            )
        };
        (written, out, status)
    };
    let release = |slot: &mut Vec<u64>| -> i32 {
        let symbol = module
            .symbol(&root_state.release_entry)
            .expect("release export");
        // Safety: the release frame is `(i64) -> i32`.
        unsafe {
            let f: extern "C" fn(i64) -> i32 = std::mem::transmute(symbol.address());
            f(slot.as_mut_ptr() as i64)
        }
    };

    // init on both roots, then the 2:1 interleaving.
    for (index, slot) in roots.iter_mut().enumerate() {
        let status = call_init(slot);
        println!("init[{index}] status={status}");
        let (_, after_init, _) = read_count(slot, 4);
        println!("init[{index}] count={after_init}");
        if status != 0 {
            fail("init returned non-zero");
        }
    }
    let (written, before_a, status) = read_count(&mut roots[0], 4);
    if written != 4 || before_a != 0 || status != 0 {
        fail(&format!(
            "initial read: written={written} value={before_a} status={status}"
        ));
    }
    let s0 = call_inc(&mut roots[0]);
    let s1 = call_inc(&mut roots[0]);
    let s2 = call_inc(&mut roots[1]);
    println!("inc statuses: {s0} {s1} {s2}");
    let (_, a, status_a) = read_count(&mut roots[0], 4);
    let (_, b, status_b) = read_count(&mut roots[1], 4);
    if status_a != 0 || status_b != 0 || a != 2 || b != 1 {
        fail(&format!("two roots: a={a} b={b} (want 2,1)"));
    }
    println!("two roots: a={a} b={b}");

    // A short buffer is the named capacity status, not a silent truncation.
    let (short_written, _, short_status) = read_count(&mut roots[0], 0);
    if short_written != 0 || short_status != -30 {
        fail(&format!(
            "capacity: written={short_written} status={short_status} (want 0,-30)"
        ));
    }
    println!("capacity : status={short_status}");

    // A text leaf through its stateful thunk: `(state, out, cap) -> i32`.
    if let Some(text) = product.entries.iter().find(|e| e.kind.as_str() == "text") {
        let thunk = text.thunk.as_deref().expect("text thunk symbol");
        let symbol = module.symbol(thunk).expect("text thunk");
        let mut buf = vec![0u8; 64];
        // Safety: `(i64, i64, i32) -> i32`.
        let written = unsafe {
            let f: extern "C" fn(i64, i64, i32) -> i32 = std::mem::transmute(symbol.address());
            f(
                roots[0].as_mut_ptr() as i64,
                buf.as_mut_ptr() as i64,
                buf.len() as i32,
            )
        };
        if written < 0 {
            fail(&format!("text thunk refused: {written}"));
        }
        let got = &buf[..written as usize];
        if got != b"Counter" {
            fail(&format!(
                "text thunk read {:?}, want \"Counter\"",
                String::from_utf8_lossy(got)
            ));
        }
        println!("text     : thunk read \"Counter\"");
    }

    // Release is idempotent and zeroes the cells.
    for slot in roots.iter_mut() {
        release(slot);
        release(slot);
    }
    let (_, after, status) = read_count(&mut roots[0], 4);
    if status != 0 || after != 0 {
        fail(&format!("after release: value={after} status={status}"));
    }
    println!("released : value={after}");

    // Named refusals before any machine code: wrong mode, wrong frame and an
    // unresolved state export are all receipt/loader errors, not crashes.
    let root_json: serde_json::Value =
        serde_json::from_str(&product.receipt_json).expect("receipt JSON");
    let refused = |label: &str, result: Result<(), String>, needle: &str| match result {
        Ok(()) => fail(&format!("{label}: accepted, wanted a refusal")),
        Err(message) => {
            if !message.contains(needle) {
                fail(&format!("{label}: `{message}` does not name `{needle}`"));
            }
        }
    };

    let mut wrong_mode = root_json.clone();
    wrong_mode["module"]["state_mode"] = serde_json::Value::String("module".to_string());
    refused(
        "wrong mode",
        acmod_load::parse_receipt(&wrong_mode.to_string())
            .map(|_| ())
            .map_err(|e| e.to_string()),
        "cells[].symbol",
    );

    let mut wrong_frame = root_json.clone();
    wrong_frame["entries"][0]["params"] =
        serde_json::Value::Array(vec![serde_json::Value::String("i32".to_string())]);
    refused(
        "wrong frame",
        acmod_load::parse_receipt(&wrong_frame.to_string())
            .map(|_| ())
            .map_err(|e| e.to_string()),
        "does not lead with the state word",
    );

    let mut unresolved = root_json.clone();
    unresolved["state"]["release_entry"] =
        serde_json::Value::String("acmod.state.release.v9".to_string());
    let unresolved_receipt =
        acmod_load::parse_receipt(&unresolved.to_string()).expect("mutated receipt still parses");
    refused(
        "unresolved export",
        acmod_load::LoadedModule::load(&product.module_path, &unresolved_receipt)
            .map(|_| ())
            .map_err(|e| e.to_string()),
        "does not export",
    );
    println!("refusals: wrong-mode/wrong-frame/unresolved-export named");

    println!("PROBE PASS");
    let _ = std::io::stdout().flush();
}

fn fail(message: &str) -> ! {
    println!("PROBE FAIL: {message}");
    std::process::exit(1)
}
