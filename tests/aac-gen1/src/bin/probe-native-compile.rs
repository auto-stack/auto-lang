//! PLAN-1054 T-02 probe P2: can the AC(mn) native lane lower the WHOLE
//! subject S with the semantic pipeline driver as the entry — i.e. is a
//! native per-generation compile tool possible within the frozen lowering
//! admission, or does the 1053-named wall (core_atom_bound.bind_body
//! closure ownership analysis > 16 MiB) also block the whole-S product?
//!
//! This probe runs on the Gen0 window (in-process assembly + MnDriver),
//! exactly like `prepare-gen1` builds the Gen1 boot exe, with only the
//! entry source swapped (gen1_main.at -> semantic_driver.at). It performs
//! NO caching and reports the named failure verbatim.
//!
//! Usage:
//!   probe-native-compile <scratch-dir>
//! Requires ACE_AAC_COLLECTIONS_LIB.

use std::path::PathBuf;

fn main() {
    let mut args = std::env::args_os().skip(1);
    let root = PathBuf::from(args.next().unwrap_or_default());
    if !root.is_absolute() || args.next().is_some() {
        eprintln!("usage: probe-native-compile <new-absolute-scratch-dir>");
        std::process::exit(2);
    }
    let runtime = PathBuf::from(
        std::env::var_os("ACE_AAC_COLLECTIONS_LIB")
            .unwrap_or_else(|| panic!("set ACE_AAC_COLLECTIONS_LIB")),
    );
    let started = std::time::Instant::now();

    // Whole S + the compile driver as the entry, on the Ac sys/aggregates
    // lane (same assembly as the Gen1 boot build).
    let mut files = ace_aac_gen1_conformance::gen1_modules();
    files.push((
        "main.at".to_owned(),
        ace_aac_gen1_conformance::COMPILE_DRIVER_SOURCE.to_owned(),
    ));
    let product = match ace_aac_host_conformance::sys_product_backend(
        "aac1054-native-compile-probe",
        &files,
        ace_core::source::packages::AssemblyBackend::Ac,
    ) {
        Ok(product) => product,
        Err(err) => {
            println!("PROBE assemble FAILED after {}ms: {err}", started.elapsed().as_millis());
            return;
        }
    };
    let assembled_ms = started.elapsed().as_millis();
    println!("PROBE assembled ok: modules={} in {assembled_ms}ms", files.len());

    let runtime_identity = match ace_native::collections_runtime::file_hash(&runtime) {
        Ok(id) => id,
        Err(err) => {
            println!("PROBE runtime identity FAILED: {err:?}");
            return;
        }
    };
    let link_start = std::time::Instant::now();
    match ace_native::driver::MnDriver::ephemeral().build_hosted_collections_checked(
        &product.compiled.checked,
        "d_main",
        &root.join("build"),
        &runtime,
        &runtime_identity,
        1054,
    ) {
        Ok(built) => {
            println!(
                "PROBE NATIVE LINK OK: exe={} in {}ms (total {}ms)",
                built.exe_path.display(),
                link_start.elapsed().as_millis(),
                started.elapsed().as_millis()
            );
        }
        Err(err) => {
            println!(
                "PROBE native link REFUSED after {}ms (total {}ms): {err:?}",
                link_start.elapsed().as_millis(),
                started.elapsed().as_millis()
            );
        }
    }
}
