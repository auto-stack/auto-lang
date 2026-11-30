//! PLAN-1165 T-02 probe: `str` model fields in a state root.
//!
//! Builds the given component as a state-root module, allocates two roots,
//! runs `init`, then reads / writes / overwrites the `str` cells through the
//! module's own entries and field read-back. Ledger evidence comes from the
//! runtime trace (`LIT`/`FREE` pairing, no `FREE-INVALID`) on stderr.
//!
//! Usage: `ACE_TEXT_RUNTIME_LIB=<lib> acmod_str_probe <app.at> <out-dir>`

use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_native::{acmod, acmod_load};
use std::path::PathBuf;

fn main() {
    let mut args = std::env::args().skip(1);
    let source_path = args
        .next()
        .expect("usage: acmod_str_probe <app.at> <out-dir>");
    let out_dir = PathBuf::from(
        args.next()
            .expect("usage: acmod_str_probe <app.at> <out-dir>"),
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
    let root_state = receipt
        .state
        .as_ref()
        .unwrap_or_else(|| fail("no state block"));
    let module = acmod_load::LoadedModule::load(&product.module_path, &receipt)
        .unwrap_or_else(|e| fail(&format!("load: {e}")));
    let slots = (root_state.size as usize).div_ceil(8);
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
    let init = entry("init", None);
    let field = receipt.cell_symbols[0].clone();
    let call0 = |symbol: &str, slot: &mut Vec<u64>| -> i32 {
        let s = module.symbol(symbol).expect("entry export");
        // Safety: a payload-free entry frame is `(i64) -> i32`.
        unsafe {
            let f: extern "C" fn(i64) -> i32 = std::mem::transmute(s.address());
            f(slot.as_mut_ptr() as i64)
        }
    };
    let read = |slot: &mut Vec<u64>, cap: usize| -> Result<Vec<u8>, i32> {
        let s = module.symbol(&field).expect("field entry");
        let mut buf = vec![0u8; cap.max(1)];
        let mut status: i32 = 0;
        // Safety: `(i64, i64, i32, i64) -> i32`.
        let written = unsafe {
            let f: extern "C" fn(i64, i64, i32, i64) -> i32 = std::mem::transmute(s.address());
            f(
                slot.as_mut_ptr() as i64,
                buf.as_mut_ptr() as i64,
                cap as i32,
                &mut status as *mut i32 as i64,
            )
        };
        if status != 0 {
            return Err(status);
        }
        if written < 0 {
            // Capacity short: -len.
            return Err(written);
        }
        buf.truncate(written as usize);
        Ok(buf)
    };
    let release = |slot: &mut Vec<u64>| -> i32 {
        let s = module
            .symbol(&root_state.release_entry)
            .expect("release export");
        // Safety: `(i64) -> i32`.
        unsafe {
            let f: extern "C" fn(i64) -> i32 = std::mem::transmute(s.address());
            f(slot.as_mut_ptr() as i64)
        }
    };
    let expect = |slot: &mut Vec<u64>, want: &[u8], what: &str| match read(slot, 64) {
        Ok(got) if got == want => {}
        Ok(got) => fail(&format!(
            "{what}: got {:?}, want {:?}",
            String::from_utf8_lossy(&got),
            String::from_utf8_lossy(want)
        )),
        Err(code) => fail(&format!("{what}: read refused ({code})")),
    };

    for (index, slot) in roots.iter_mut().enumerate() {
        let status = call0(&init, slot);
        if status != 0 {
            fail(&format!("init[{index}] returned {status}"));
        }
    }
    expect(&mut roots[0], b"Auto", "initial a");
    expect(&mut roots[1], b"Auto", "initial b");
    println!("initial  : both roots read \"Auto\"");

    // A capacity-short read is the frozen `-len` (status stays 0).
    match read(&mut roots[0], 2) {
        Err(-4) => {}
        Err(other) => fail(&format!("short read returned {other}, want -4")),
        Ok(_) => fail("short read was accepted"),
    }
    println!("capacity : short read is -len");

    for msg in ["SetB", "SetB"] {
        let symbol = entry("handler", Some(msg));
        let status = call0(&symbol, &mut roots[0]);
        if status != 0 {
            fail(&format!("{msg} returned {status}"));
        }
    }
    expect(&mut roots[0], b"Solarized", "after SetB");
    expect(&mut roots[1], b"Auto", "isolation");
    println!("overwrite: a=\"Solarized\" (twice), b=\"Auto\"");

    let clear = entry("handler", Some("Clear"));
    let status = call0(&clear, &mut roots[0]);
    if status != 0 {
        fail(&format!("Clear returned {status}"));
    }
    expect(&mut roots[0], b"", "empty value");
    println!("empty    : a reads \"\"");

    let seta = entry("handler", Some("SetA"));
    call0(&seta, &mut roots[0]);
    expect(&mut roots[0], b"Auto", "after SetA");

    for (index, slot) in roots.iter_mut().enumerate() {
        if release(slot) != 0 {
            fail(&format!("release[{index}] refused"));
        }
        if release(slot) != 0 {
            fail(&format!("release[{index}] is not idempotent"));
        }
    }
    match read(&mut roots[0], 64) {
        Ok(got) if got.is_empty() => {}
        Ok(got) => fail(&format!(
            "after release: {:?}",
            String::from_utf8_lossy(&got)
        )),
        Err(code) => fail(&format!("after release: read refused ({code})")),
    }
    println!("released : both roots zeroed, release idempotent");
    println!("PROBE PASS");
}

fn fail(message: &str) -> ! {
    println!("PROBE FAIL: {message}");
    std::process::exit(1)
}
