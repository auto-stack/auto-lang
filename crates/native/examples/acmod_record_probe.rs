//! PLAN-1165 T-04 probe: a record model cell in the state root.
//!
//! The record's byte image is read back through its field entry; the owned
//! `str` leaf is rewritten and cleared in place, the scalar leaf is updated,
//! and the root release frees the record's owned leaves exactly once (the
//! runtime trace is the evidence: `LIT`/`CLONE` ids pair with `FREE` ids and
//! `FREE-INVALID` never appears).
//!
//! Usage: `ACE_TEXT_RUNTIME_LIB=<lib> acmod_record_probe <app.at> <out-dir>`

use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_native::{acmod, acmod_load};
use std::path::PathBuf;

fn main() {
    let mut args = std::env::args().skip(1);
    let source_path = args
        .next()
        .expect("usage: acmod_record_probe <app.at> <out-dir>");
    let out_dir = PathBuf::from(
        args.next()
            .expect("usage: acmod_record_probe <app.at> <out-dir>"),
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
    let module = acmod_load::LoadedModule::load(&product.module_path, &receipt)
        .unwrap_or_else(|e| fail(&format!("load: {e}")));
    let slots = (state.size as usize).div_ceil(8);
    let mut roots = [vec![0u64; slots], vec![0u64; slots]];

    let cell = &product.cells[0];
    println!(
        "cell     : {} type={} width={}",
        cell.name, cell.spelling, cell.width
    );
    if cell.width < 16 {
        fail(&format!(
            "record width {} is below the User shape",
            cell.width
        ));
    }
    let entry = |kind: &str, msg: Option<&str>| -> String {
        product
            .entries
            .iter()
            .find(|e| e.kind.as_str() == kind && e.msg.as_deref() == msg)
            .unwrap_or_else(|| fail(&format!("no {kind} entry {msg:?}")))
            .symbol
            .clone()
    };
    let init = entry("init", None);
    let call = |symbol: &str, slot: &mut Vec<u64>| -> i32 {
        let s = module.symbol(symbol).expect("entry export");
        // Safety: the exported wrapper frame is `(i64) -> i32`.
        unsafe {
            let f: extern "C" fn(i64) -> i32 = std::mem::transmute(s.address());
            f(slot.as_mut_ptr() as i64)
        }
    };
    let image = |slot: &mut Vec<u64>| -> Vec<u8> {
        let s = module.symbol(&cell.symbol).expect("field entry");
        let mut buf = vec![0u8; 256];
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
            fail(&format!("record read refused ({status}/{written})"));
        }
        buf.truncate(written as usize);
        buf
    };
    // The owned record layout of `Profile { name str, years int }`:
    // name at +0 (ptr i64, len i32 = 12 bytes, align 8), years at +12.
    let name_len = |img: &[u8]| -> i32 { i32::from_le_bytes([img[8], img[9], img[10], img[11]]) };
    let age = |img: &[u8]| -> i32 { i32::from_le_bytes([img[12], img[13], img[14], img[15]]) };

    for slot in roots.iter_mut() {
        let status = call(&init, slot);
        if status != 0 {
            fail(&format!("init returned {status}"));
        }
    }
    let img = image(&mut roots[0]);
    if name_len(&img) != 4 || age(&img) != 0 {
        fail(&format!(
            "initial image: name_len={} age={}",
            name_len(&img),
            age(&img)
        ));
    }
    println!("initial  : name_len=4 age=0");

    let rename = entry("handler", Some("Rename"));
    call(&rename, &mut roots[0]);
    let img = image(&mut roots[0]);
    if name_len(&img) != 9 {
        fail(&format!("after Rename: name_len={}", name_len(&img)));
    }
    if name_len(&image(&mut roots[1])) != 4 {
        fail("the other root changed");
    }
    println!("rename   : a.name_len=9 (b untouched)");

    let grow = entry("handler", Some("Grow"));
    call(&grow, &mut roots[0]);
    if age(&image(&mut roots[0])) != 1 || name_len(&image(&mut roots[0])) != 9 {
        fail("the scalar leaf did not update");
    }
    println!("scalar   : a.years=1 while name_len stays 9");

    let clear = entry("handler", Some("Clear"));
    call(&clear, &mut roots[0]);
    if name_len(&image(&mut roots[0])) != 0 {
        fail("the empty value did not land");
    }
    println!("clear    : a.name_len=0");

    // A failing call first replaces the record, then divides by a runtime
    // zero: the rollback must restore the old record and free the new clone.
    let boom = entry("handler", Some("Boom"));
    let status = call(&boom, &mut roots[0]);
    if status >= 0 {
        fail(&format!("the failing record entry answered {status}"));
    }
    let img = image(&mut roots[0]);
    if name_len(&img) != 0 || age(&img) != 0 {
        fail(&format!(
            "the record rollback did not restore: name_len={} years={}",
            name_len(&img),
            age(&img)
        ));
    }
    println!("record fail: status={status}, cell restored (name_len=0 years=0)");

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
        release(slot);
    }
    let img = image(&mut roots[0]);
    if name_len(&img) != 0 || age(&img) != 0 {
        fail("release did not zero the record cell");
    }
    println!("released : record cell zeroed, release idempotent");
    println!("PROBE PASS");
}

fn fail(message: &str) -> ! {
    println!("PROBE FAIL: {message}");
    std::process::exit(1)
}
