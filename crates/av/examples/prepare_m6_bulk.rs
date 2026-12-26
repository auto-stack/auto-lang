//! PLAN-1474 (M6 B2): explicit preparation for Spark Linux ARM64 Rust generated
//! bindings (`rust_auto_import::import_rust_auto_for_crate`), bulk data parity,
//! writable slice rollback/commit, panic isolation (unwind vs abort), and A2R
//! sync Option/Result/RAII handle resource lifecycle.
//!
//! Usage: `prepare_m6_bulk <NEW_OUTPUT_DIR> [TARGET_TRIPLE]`
//! Fails closed if `<NEW_OUTPUT_DIR>` already exists or if the host/target
//! is not Linux AArch64 GNU (`aarch64-unknown-linux-gnu`).

use ace_foreign_contract::{
    manual::ManualManifest,
    plan::{ProviderAbi, LINUX_ARM_TARGET},
    resource::{ResKind, ResOut, ResourceForm},
};
use ace_native::mn_target::TargetDesc;
use auto_bindgen::{
    rust_auto_import::{import_rust_auto_for_crate, RustAutoImportConfig, RustSkipReason},
    rust_import as r,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value as Json};
use std::{
    collections::BTreeMap,
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

const MANIFEST_SCHEMA: &str = "m6.bulk-bindings-fixture/1";
const APPROVAL_SCHEMA: &str = "m6.bulk-bindings-approval/1";

fn run(cmd: &mut Command) {
    eprintln!("{cmd:?}");
    let status = cmd.status().expect("spawn prepare tool");
    assert!(status.success(), "command failed: {cmd:?} ({status})");
}

fn sha256_file(path: &Path) -> String {
    ace_core::runtime_contract::sha256_hex(
        &fs::read(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display())),
    )
}

fn blake3_file(path: &Path) -> String {
    ace_foreign_contract::blake3_hex(
        &fs::read(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display())),
    )
}

fn write_json(path: &Path, value: &Json) {
    let text = serde_json::to_string_pretty(value).expect("serialize json") + "\n";
    fs::write(path, text).unwrap_or_else(|e| panic!("write {}: {e}", path.display()));
}

fn decl_summary(manifest: &ManualManifest) -> (String, Vec<Json>) {
    let mut decls = Vec::with_capacity(manifest.facts.functions.len());
    let mut hasher = blake3::Hasher::new();
    for f in &manifest.facts.functions {
        let name = manifest
            .declarations
            .iter()
            .find(|d| d.symbol == f.symbol)
            .map(|d| d.source_name.as_str())
            .unwrap_or(f.symbol.as_str());
        let mut entry = json!({
            "name": name,
            "symbol": f.symbol,
        });
        if let Some(res) = &f.resource {
            let params: Vec<String> = res.params.iter().map(ResKind::spell).collect();
            let (form, ret) = match &res.form {
                ResourceForm::Pure { ret } => ("pure", ret.spell()),
                ResourceForm::Fallible { out, .. } => (
                    "fallible",
                    out.as_ref().map_or_else(|| "void".into(), ResOut::spell),
                ),
            };
            entry["form"] = json!(form);
            entry["params"] = json!(params);
            entry["ret"] = json!(ret);
            entry["structured_error"] = json!(res.structured_error.map(|s| s.spell()));
            entry["typed_slices"] = json!(res.typed_slices);
            entry["typed_handles"] = json!(res.typed_handles);
            entry["owned_bytes"] = json!(res.owned_bytes);
            entry["repr_c"] = json!(res.repr_c);
        }
        let line = serde_json::to_vec(&entry).expect("serialize decl");
        hasher.update(&line);
        hasher.update(b"\n");
        decls.push(entry);
    }
    (hasher.finalize().to_hex().to_string(), decls)
}

fn rustc_version_line() -> String {
    let out = Command::new("rustc")
        .arg("-vV")
        .output()
        .expect("run rustc -vV");
    assert!(out.status.success(), "rustc -vV failed");
    String::from_utf8(out.stdout)
        .expect("utf8 rustc -vV")
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" | ")
}

fn collect_relative_files(root: &Path, current: &Path, out: &mut BTreeMap<String, String>) {
    let mut entries: Vec<PathBuf> = fs::read_dir(current)
        .expect("read_dir")
        .map(|e| e.expect("dir entry").path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            collect_relative_files(root, &path, out);
        } else if path.is_file() {
            let rel = path
                .strip_prefix(root)
                .expect("strip_prefix")
                .to_string_lossy()
                .replace('\\', "/");
            if rel == "manifest.json" || rel == "approval.json" {
                continue;
            }
            out.insert(rel, sha256_file(&path));
        }
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let root = PathBuf::from(
        args.get(1)
            .expect("usage: prepare_m6_bulk <NEW_OUTPUT_DIR> [TARGET]"),
    );
    let target = args
        .get(2)
        .cloned()
        .unwrap_or_else(|| LINUX_ARM_TARGET.to_string());

    assert!(
        cfg!(all(target_os = "linux", target_arch = "aarch64")),
        "prepare_m6_bulk must run natively on Linux AArch64 host"
    );
    assert_eq!(
        target, LINUX_ARM_TARGET,
        "prepare_m6_bulk requires target {LINUX_ARM_TARGET}, got {target}"
    );
    assert!(
        !root.exists(),
        "output directory {} already exists; pass a fresh path",
        root.display()
    );

    let abi = ProviderAbi::for_target(&target).expect("supported AAPCS64 target");
    assert_eq!(abi, ProviderAbi::Aapcs64);

    let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root");
    let fixture_src = repo_root.join("crates/av/tests/m6_bulk");
    let crate_src_path = fixture_src.join("m6_bulk_provider/src/lib.rs");
    let crate_toml_path = fixture_src.join("m6_bulk_provider/Cargo.toml");
    let res_src_path = fixture_src.join("m6_resource_provider/src/lib.rs");
    let res_toml_path = fixture_src.join("m6_resource_provider/Cargo.toml");
    let control_src_path = fixture_src.join("direct_control.rs");
    let lock_path = repo_root.join("Cargo.lock");

    let provider_source =
        fs::read_to_string(&crate_src_path).expect("read m6_bulk_provider/src/lib.rs");
    let provider_toml =
        fs::read_to_string(&crate_toml_path).expect("read m6_bulk_provider/Cargo.toml");
    let resource_source =
        fs::read_to_string(&res_src_path).expect("read m6_resource_provider/src/lib.rs");
    let resource_toml =
        fs::read_to_string(&res_toml_path).expect("read m6_resource_provider/Cargo.toml");
    let control_source = fs::read_to_string(&control_src_path).expect("read direct_control.rs");
    let cargo_lock_sha256 = sha256_file(&lock_path);
    let rustc_identity = rustc_version_line();

    // Create isolated output tree; all build intermediates live under <root>/build-target.
    for rel in [
        "sources/m6_bulk_provider/src",
        "sources/m6_resource_provider/src",
        "build-target/unwind",
        "build-target/abort",
        "generated/gen1",
        "generated/gen2",
        "providers/m6_bulk/out",
        "providers/m6_bulk_abort/out",
        "providers/m6_resource/out",
        "negative/swapped/out",
        "negative/stale/out",
        "consumers",
    ] {
        fs::create_dir_all(root.join(rel)).expect("mkdir");
    }

    fs::write(
        root.join("sources/m6_bulk_provider/Cargo.toml"),
        &provider_toml,
    )
    .expect("write Cargo.toml");
    fs::write(
        root.join("sources/m6_bulk_provider/src/lib.rs"),
        &provider_source,
    )
    .expect("write lib.rs");
    fs::write(
        root.join("sources/m6_resource_provider/Cargo.toml"),
        &resource_toml,
    )
    .expect("write resource Cargo.toml");
    fs::write(
        root.join("sources/m6_resource_provider/src/lib.rs"),
        &resource_source,
    )
    .expect("write resource lib.rs");
    fs::write(root.join("sources/direct_control.rs"), &control_source)
        .expect("write direct_control.rs");

    // 1. Deterministic double generation via import_rust_auto_for_crate (allow_unsafe = false).
    let mut cfg = RustAutoImportConfig::new("m6_bulk");
    cfg.version = "1.0".to_string();
    cfg.target = target.clone();
    cfg.allow_unsafe = false;

    let out1 = import_rust_auto_for_crate(&provider_source, "m6_bulk_provider", &cfg)
        .expect("rust_auto_import gen 1");
    let out2 = import_rust_auto_for_crate(&provider_source, "m6_bulk_provider", &cfg)
        .expect("rust_auto_import gen 2");

    let manifest1_json = serde_json::to_string_pretty(&out1.manifest).expect("manifest1");
    let manifest2_json = serde_json::to_string_pretty(&out2.manifest).expect("manifest2");
    let manual1_json = serde_json::to_string_pretty(&out1.manual).expect("manual1");
    let manual2_json = serde_json::to_string_pretty(&out2.manual).expect("manual2");
    let report1_json = serde_json::to_string_pretty(&out1.report).expect("report1");
    let report2_json = serde_json::to_string_pretty(&out2.report).expect("report2");

    assert_eq!(
        out1.shim_source, out2.shim_source,
        "shim_source must be deterministic"
    );
    assert_eq!(
        manifest1_json, manifest2_json,
        "manifest must be deterministic"
    );
    assert_eq!(
        manual1_json, manual2_json,
        "manual manifest must be deterministic"
    );
    assert_eq!(report1_json, report2_json, "report must be deterministic");
    out1.manual
        .validate()
        .expect("validate generated manual manifest");

    // Verify named rejections for unknown/unsafe shapes (allow_unsafe stays false).
    for (name, expected_kind) in [
        ("skipped_generic", "Generic"),
        ("skipped_unsafe", "UnsafeFn"),
        ("skipped_raw_ptr", "UnsafeRawPtr"),
        ("skipped_tuple", "UnsupportedReturnType"),
    ] {
        let skipped = out1
            .report
            .skipped
            .iter()
            .find(|s| s.name == name)
            .unwrap_or_else(|| panic!("expected `{name}` to be skipped"));
        let ok = match (&skipped.reason, expected_kind) {
            (RustSkipReason::Generic, "Generic") => true,
            (RustSkipReason::UnsafeFn, "UnsafeFn") => true,
            (RustSkipReason::UnsafeRawPtr(_), "UnsafeRawPtr") => true,
            (RustSkipReason::UnsupportedReturnType(_), "UnsupportedReturnType") => true,
            _ => false,
        };
        assert!(
            ok,
            "unexpected skip reason for `{name}`: {:?}",
            skipped.reason
        );
    }

    fs::write(root.join("generated/gen1/shim.rs"), &out1.shim_source).expect("write gen1 shim");
    fs::write(root.join("generated/gen1/manifest.json"), &manifest1_json)
        .expect("write gen1 manifest");
    fs::write(root.join("generated/gen1/manual.json"), &manual1_json).expect("write gen1 manual");
    fs::write(root.join("generated/gen1/report.json"), &report1_json).expect("write gen1 report");
    fs::write(root.join("generated/gen2/shim.rs"), &out2.shim_source).expect("write gen2 shim");
    fs::write(root.join("generated/gen2/manifest.json"), &manifest2_json)
        .expect("write gen2 manifest");
    fs::write(root.join("generated/gen2/manual.json"), &manual2_json).expect("write gen2 manual");
    fs::write(root.join("generated/gen2/report.json"), &report2_json).expect("write gen2 report");

    let p_digest = r::provider_digest(&provider_source);
    let s_digest = r::shim_digest(&out1.shim_source);
    let (decls_b3, decls) = decl_summary(&out1.manual);

    // 2. Compile unmodified m6_bulk_provider rlib in unwind & abort modes under build-target/.
    let lib_rs = root.join("sources/m6_bulk_provider/src/lib.rs");
    let rlib_unwind = root.join("build-target/unwind/libm6_bulk_provider.rlib");
    let rlib_abort = root.join("build-target/abort/libm6_bulk_provider.rlib");

    run(Command::new("rustc").args([
        "--edition=2021",
        "--target",
        target.as_str(),
        "-O",
        "-C",
        "panic=unwind",
        "--crate-type=rlib",
        "--crate-name",
        "m6_bulk_provider",
        lib_rs.to_str().unwrap(),
        "-o",
        rlib_unwind.to_str().unwrap(),
    ]));

    run(Command::new("rustc").args([
        "--edition=2021",
        "--target",
        target.as_str(),
        "-O",
        "-C",
        "panic=abort",
        "-C",
        "strip=debuginfo",
        "--crate-type=rlib",
        "--crate-name",
        "m6_bulk_provider",
        lib_rs.to_str().unwrap(),
        "-o",
        rlib_abort.to_str().unwrap(),
    ]));

    // 3. Compile unmodified generated shim.rs into:
    //    - libm6_bulk.so (panic=unwind cdylib, for AV + unwind panic isolation)
    //    - libm6_bulk.a (panic=abort staticlib, for Direct AC freestanding static ELF)
    //    - libm6_bulk_a2r.a (panic=unwind staticlib, for A2R + unwind panic isolation)
    let shim_rs = root.join("providers/m6_bulk/shim.rs");
    fs::write(&shim_rs, &out1.shim_source).expect("write providers/m6_bulk/shim.rs");

    let so_path = root.join("providers/m6_bulk/out/libm6_bulk.so");
    let a_ac_path = root.join("providers/m6_bulk/out/libm6_bulk.a");
    let a_a2r_path = root.join("providers/m6_bulk/out/libm6_bulk_a2r.a");

    run(Command::new("rustc").args([
        "--edition=2021",
        "--target",
        target.as_str(),
        "-O",
        "-C",
        "panic=unwind",
        "--crate-type=cdylib",
        "--crate-name",
        "m6_bulk",
        "--extern",
        &format!("m6_bulk_provider={}", rlib_unwind.display()),
        "-L",
        &format!("dependency={}", root.join("build-target/unwind").display()),
        shim_rs.to_str().unwrap(),
        "-o",
        so_path.to_str().unwrap(),
    ]));

    run(Command::new("rustc").args([
        "--edition=2021",
        "--target",
        target.as_str(),
        "-O",
        "-C",
        "panic=abort",
        "-C",
        "strip=debuginfo",
        "--crate-type=staticlib",
        "--crate-name",
        "m6_bulk",
        "--extern",
        &format!("m6_bulk_provider={}", rlib_abort.display()),
        "-L",
        &format!("dependency={}", root.join("build-target/abort").display()),
        shim_rs.to_str().unwrap(),
        "-o",
        a_ac_path.to_str().unwrap(),
    ]));
    TargetDesc::LINUX_AARCH64
        .require_runtime_library(&a_ac_path)
        .expect("verify m6_bulk staticlib for Direct AC");

    run(Command::new("rustc").args([
        "--edition=2021",
        "--target",
        target.as_str(),
        "-O",
        "-C",
        "panic=unwind",
        "--crate-type=staticlib",
        "--crate-name",
        "m6_bulk_a2r",
        "--extern",
        &format!("m6_bulk_provider={}", rlib_unwind.display()),
        "-L",
        &format!("dependency={}", root.join("build-target/unwind").display()),
        shim_rs.to_str().unwrap(),
        "-o",
        a_a2r_path.to_str().unwrap(),
    ]));
    TargetDesc::LINUX_AARCH64
        .require_runtime_library(&a_a2r_path)
        .expect("verify m6_bulk_a2r staticlib for A2R");

    let stamp_text = format!("{p_digest}\n{s_digest}\n{rustc_identity}\n");
    fs::write(
        root.join("providers/m6_bulk/out/f0-build-stamp.txt"),
        &stamp_text,
    )
    .expect("write stamp");

    let dll_sha = sha256_file(&so_path);
    let ac_lib_sha = sha256_file(&a_ac_path);
    let ac_lib_b3 = blake3_file(&a_ac_path);
    let a2r_lib_sha = sha256_file(&a_a2r_path);

    let schema = ace_av::foreign_source::DESCRIPTOR_SCHEMA;
    let desc = json!({
        "schema": schema,
        "provider": "m6_bulk",
        "kind": "rust",
        "crate_name": "m6_bulk_provider",
        "target": target,
        "version": "1.0",
        "dll": "libm6_bulk.so",
        "lib": "libm6_bulk.a",
        "stamp": "f0-build-stamp.txt",
        "artifact_sha256": dll_sha,
        "static_archive_sha256": ac_lib_sha,
        "source_b64": STANDARD.encode(provider_source.as_bytes()),
        "rustc_identity": rustc_identity,
    });
    let desc_path = root.join("providers/m6_bulk/m6_bulk.descriptor.json");
    write_json(&desc_path, &desc);
    let desc_sha = sha256_file(&desc_path);

    // 4. Abort-control provider (panic=abort cdylib) for V-02 isolated process termination proof.
    let abort_so_path = root.join("providers/m6_bulk_abort/out/libm6_bulk_abort.so");
    run(Command::new("rustc").args([
        "--edition=2021",
        "--target",
        target.as_str(),
        "-O",
        "-C",
        "panic=abort",
        "--crate-type=cdylib",
        "--crate-name",
        "m6_bulk_abort",
        "--extern",
        &format!("m6_bulk_provider={}", rlib_abort.display()),
        "-L",
        &format!("dependency={}", root.join("build-target/abort").display()),
        shim_rs.to_str().unwrap(),
        "-o",
        abort_so_path.to_str().unwrap(),
    ]));
    fs::copy(
        &a_ac_path,
        root.join("providers/m6_bulk_abort/out/libm6_bulk_abort.a"),
    )
    .expect("copy abort staticlib");
    fs::write(
        root.join("providers/m6_bulk_abort/out/f0-build-stamp.txt"),
        &stamp_text,
    )
    .expect("write abort stamp");
    let abort_dll_sha = sha256_file(&abort_so_path);
    let abort_desc = json!({
        "schema": schema,
        "provider": "m6_bulk",
        "kind": "rust",
        "crate_name": "m6_bulk_provider",
        "target": target,
        "version": "1.0",
        "dll": "libm6_bulk_abort.so",
        "lib": "libm6_bulk_abort.a",
        "stamp": "f0-build-stamp.txt",
        "artifact_sha256": abort_dll_sha,
        "static_archive_sha256": ac_lib_sha,
        "source_b64": STANDARD.encode(provider_source.as_bytes()),
        "rustc_identity": rustc_identity,
    });
    let abort_desc_path = root.join("providers/m6_bulk_abort/m6_bulk.descriptor.json");
    write_json(&abort_desc_path, &abort_desc);

    // 5. Negative controls:
    //    (a) swapped library: valid descriptor/stamp, different .so bytes on disk
    let swapped_src = root.join("negative/swapped/dummy.rs");
    fs::write(
        &swapped_src,
        "#[no_mangle] pub extern \"C\" fn dummy_swapped() -> i32 { 0 }\n",
    )
    .expect("write dummy.rs");
    let swapped_so = root.join("negative/swapped/out/libm6_bulk.so");
    run(Command::new("rustc").args([
        "--edition=2021",
        "--target",
        target.as_str(),
        "-O",
        "--crate-type=cdylib",
        "--crate-name",
        "m6_bulk_swapped",
        swapped_src.to_str().unwrap(),
        "-o",
        swapped_so.to_str().unwrap(),
    ]));
    fs::copy(&a_ac_path, root.join("negative/swapped/out/libm6_bulk.a")).expect("copy a");
    fs::write(
        root.join("negative/swapped/out/f0-build-stamp.txt"),
        &stamp_text,
    )
    .expect("write swapped stamp");
    write_json(
        &root.join("negative/swapped/m6_bulk.descriptor.json"),
        &desc,
    );

    //    (b) stale declaration: valid .so/.a/stamp, mutated source_b64 in descriptor
    fs::copy(&so_path, root.join("negative/stale/out/libm6_bulk.so")).expect("copy so");
    fs::copy(&a_ac_path, root.join("negative/stale/out/libm6_bulk.a")).expect("copy a");
    fs::write(
        root.join("negative/stale/out/f0-build-stamp.txt"),
        &stamp_text,
    )
    .expect("write stale stamp");
    let stale_source = format!("{provider_source}\n// stale declaration drift marker\n");
    let mut stale_desc = desc.clone();
    stale_desc["source_b64"] = json!(STANDARD.encode(stale_source.as_bytes()));
    write_json(
        &root.join("negative/stale/m6_bulk.descriptor.json"),
        &stale_desc,
    );

    // 6. Resource provider (m6_resource_provider -> m6_resource) for V-03 Option/Result/RAII handles.
    let mut rcfg = RustAutoImportConfig::new("m6_resource");
    rcfg.version = "1.0".to_string();
    rcfg.target = target.clone();
    rcfg.allow_unsafe = false;
    let rout1 = import_rust_auto_for_crate(&resource_source, "m6_resource_provider", &rcfg)
        .expect("rust_auto_import m6_resource gen 1");
    let rout2 = import_rust_auto_for_crate(&resource_source, "m6_resource_provider", &rcfg)
        .expect("rust_auto_import m6_resource gen 2");
    assert_eq!(
        rout1.shim_source, rout2.shim_source,
        "m6_resource shim deterministic"
    );
    rout1
        .manual
        .validate()
        .expect("validate m6_resource manual");

    let res_lib_rs = root.join("sources/m6_resource_provider/src/lib.rs");
    let res_rlib_unwind = root.join("build-target/unwind/libm6_resource_provider.rlib");
    run(Command::new("rustc").args([
        "--edition=2021",
        "--target",
        target.as_str(),
        "-O",
        "-C",
        "panic=unwind",
        "--crate-type=rlib",
        "--crate-name",
        "m6_resource_provider",
        res_lib_rs.to_str().unwrap(),
        "-o",
        res_rlib_unwind.to_str().unwrap(),
    ]));
    let res_shim_rs = root.join("providers/m6_resource/shim.rs");
    fs::write(&res_shim_rs, &rout1.shim_source).expect("write m6_resource shim.rs");
    let res_so_path = root.join("providers/m6_resource/out/libm6_resource.so");
    let res_a_path = root.join("providers/m6_resource/out/libm6_resource.a");
    run(Command::new("rustc").args([
        "--edition=2021",
        "--target",
        target.as_str(),
        "-O",
        "-C",
        "panic=unwind",
        "--crate-type=cdylib",
        "--crate-name",
        "m6_resource",
        "--extern",
        &format!("m6_resource_provider={}", res_rlib_unwind.display()),
        "-L",
        &format!("dependency={}", root.join("build-target/unwind").display()),
        res_shim_rs.to_str().unwrap(),
        "-o",
        res_so_path.to_str().unwrap(),
    ]));
    run(Command::new("rustc").args([
        "--edition=2021",
        "--target",
        target.as_str(),
        "-O",
        "-C",
        "panic=unwind",
        "--crate-type=staticlib",
        "--crate-name",
        "m6_resource",
        "--extern",
        &format!("m6_resource_provider={}", res_rlib_unwind.display()),
        "-L",
        &format!("dependency={}", root.join("build-target/unwind").display()),
        res_shim_rs.to_str().unwrap(),
        "-o",
        res_a_path.to_str().unwrap(),
    ]));
    let rp_digest = r::provider_digest(&resource_source);
    let rs_digest = r::shim_digest(&rout1.shim_source);
    fs::write(
        root.join("providers/m6_resource/out/f0-build-stamp.txt"),
        format!("{rp_digest}\n{rs_digest}\n{rustc_identity}\n"),
    )
    .expect("write m6_resource stamp");
    let res_dll_sha = sha256_file(&res_so_path);
    let res_lib_sha = sha256_file(&res_a_path);
    let res_desc = json!({
        "schema": schema,
        "provider": "m6_resource",
        "kind": "rust",
        "crate_name": "m6_resource_provider",
        "target": target,
        "version": "1.0",
        "dll": "libm6_resource.so",
        "lib": "libm6_resource.a",
        "stamp": "f0-build-stamp.txt",
        "artifact_sha256": res_dll_sha,
        "static_archive_sha256": res_lib_sha,
        "source_b64": STANDARD.encode(resource_source.as_bytes()),
        "rustc_identity": rustc_identity,
    });
    let res_desc_path = root.join("providers/m6_resource/m6_resource.descriptor.json");
    write_json(&res_desc_path, &res_desc);
    let res_desc_sha = sha256_file(&res_desc_path);
    let (res_decls_b3, res_decls) = decl_summary(&rout1.manual);

    // 7. Direct Rust control executable (calling unmodified m6_bulk_provider + m6_resource_provider directly).
    let control_exe = root.join("consumers/direct_rust");
    run(Command::new("rustc").args([
        "--edition=2021",
        "--target",
        target.as_str(),
        "-O",
        "--extern",
        &format!("m6_bulk_provider={}", rlib_unwind.display()),
        "--extern",
        &format!("m6_resource_provider={}", res_rlib_unwind.display()),
        "-L",
        &format!("dependency={}", root.join("build-target/unwind").display()),
        root.join("sources/direct_control.rs").to_str().unwrap(),
        "-o",
        control_exe.to_str().unwrap(),
    ]));

    let mut files = BTreeMap::new();
    collect_relative_files(&root, &root, &mut files);

    let manifest = json!({
        "schema": MANIFEST_SCHEMA,
        "target": target,
        "abi": abi.callconv(),
        "rustc_identity": rustc_identity,
        "cargo_lock_sha256": cargo_lock_sha256,
        "generation_command": "cargo run --offline --locked -p ace-av --example prepare_m6_bulk -- <NEW_OUTPUT_DIR>",
        "determinism": {
            "gen1_shim_sha256": sha256_file(&root.join("generated/gen1/shim.rs")),
            "gen2_shim_sha256": sha256_file(&root.join("generated/gen2/shim.rs")),
            "gen1_manual_sha256": sha256_file(&root.join("generated/gen1/manual.json")),
            "gen2_manual_sha256": sha256_file(&root.join("generated/gen2/manual.json")),
            "gen1_manifest_sha256": sha256_file(&root.join("generated/gen1/manifest.json")),
            "gen2_manifest_sha256": sha256_file(&root.join("generated/gen2/manifest.json")),
            "gen1_report_sha256": sha256_file(&root.join("generated/gen1/report.json")),
            "gen2_report_sha256": sha256_file(&root.join("generated/gen2/report.json")),
            "identical": true,
            "imported_count": out1.report.imported.len(),
            "skipped_count": out1.report.skipped.len(),
            "skipped": out1.report.skipped,
        },
        "provider": {
            "name": "m6_bulk",
            "crate_name": "m6_bulk_provider",
            "provider_digest": p_digest,
            "shim_digest": s_digest,
            "decls_blake3": decls_b3,
            "declarations": decls,
            "descriptor": "providers/m6_bulk/m6_bulk.descriptor.json",
            "descriptor_sha256": desc_sha,
            "dll": "providers/m6_bulk/out/libm6_bulk.so",
            "dll_sha256": dll_sha,
            "static_archive": "providers/m6_bulk/out/libm6_bulk.a",
            "static_archive_sha256": ac_lib_sha,
            "static_archive_blake3": ac_lib_b3,
            "a2r_static_archive": "providers/m6_bulk/out/libm6_bulk_a2r.a",
            "a2r_static_archive_sha256": a2r_lib_sha,
            "abort_descriptor": "providers/m6_bulk_abort/m6_bulk.descriptor.json",
            "abort_dll": "providers/m6_bulk_abort/out/libm6_bulk_abort.so",
            "abort_dll_sha256": abort_dll_sha,
        },
        "resource_provider": {
            "name": "m6_resource",
            "crate_name": "m6_resource_provider",
            "provider_digest": rp_digest,
            "shim_digest": rs_digest,
            "decls_blake3": res_decls_b3,
            "declarations": res_decls,
            "descriptor": "providers/m6_resource/m6_resource.descriptor.json",
            "descriptor_sha256": res_desc_sha,
            "dll": "providers/m6_resource/out/libm6_resource.so",
            "dll_sha256": res_dll_sha,
            "static_archive": "providers/m6_resource/out/libm6_resource.a",
            "static_archive_sha256": res_lib_sha,
        },
        "negative": {
            "swapped_descriptor": "negative/swapped/m6_bulk.descriptor.json",
            "stale_descriptor": "negative/stale/m6_bulk.descriptor.json",
        },
        "controls": {
            "direct_rust": "consumers/direct_rust",
        },
        "files": files,
    });
    let approval = json!({
        "schema": APPROVAL_SCHEMA,
        "target": target,
        "abi": abi.callconv(),
        "cargo_lock_sha256": cargo_lock_sha256,
        "provider": {
            "name": "m6_bulk",
            "descriptor_sha256": desc_sha,
            "dll_sha256": dll_sha,
            "static_archive_sha256": ac_lib_sha,
            "static_archive_blake3": ac_lib_b3,
            "a2r_static_archive_sha256": a2r_lib_sha,
            "decls_blake3": decls_b3,
        },
    });
    write_json(&root.join("manifest.json"), &manifest);
    write_json(&root.join("approval.json"), &approval);
    eprintln!("prepared m6_bulk fixture at {}", root.display());
}
