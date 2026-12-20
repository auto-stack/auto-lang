//! PLAN-1270: Cross-build helper to prepare the Linux `py` foreign provider
//! crate (`libpy_bridge.so`) and its `py-build-stamp.txt` / descriptor metadata.

use base64::Engine as _;
use serde_json::json;
use std::path::PathBuf;

fn flag(args: &[String], name: &str) -> String {
    args.windows(2)
        .find(|w| w[0] == name)
        .map(|w| w[1].clone())
        .unwrap_or_else(|| panic!("missing required flag {name}"))
}

fn opt_flag(args: &[String], name: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == name).map(|w| w[1].clone())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    use ace_foreign_contract::plan::ProviderAbi;
    let abi = if args.iter().any(|arg| arg == "--aarch64") {
        ProviderAbi::Aapcs64
    } else {
        ProviderAbi::SysV
    };
    let provider = flag(&args, "--provider");
    let crate_dir = PathBuf::from(flag(&args, "--crate-dir"));
    let provider_root = PathBuf::from(flag(&args, "--provider-root"));
    let rustc_identity = flag(&args, "--rustc-identity");
    let pyo3_path = opt_flag(&args, "--pyo3-path");

    match provider.as_str() {
        "py" | "f0_text" => {
            let (raw_source, crate_name, stamp_name, deps_toml) = if provider == "py" {
                let pyo3_dep = match pyo3_path {
                    Some(p) => {
                        let norm = p.replace('\\', "/");
                        format!("pyo3 = {{ path = \"{norm}\", features = [\"auto-initialize\"] }}")
                    }
                    None => "pyo3 = { version = \"0.29.3\", features = [\"auto-initialize\"] }"
                        .to_string(),
                };
                (
                    include_str!("../../foreign-contract/py/py_bridge_provider.rs"),
                    "py_bridge",
                    "py-build-stamp.txt",
                    deps_toml_with(&pyo3_dep),
                )
            } else {
                (
                    include_str!("../../abi/rustside/f0_text.rs"),
                    "f0_text_provider",
                    "f0-build-stamp.txt",
                    String::new(),
                )
            };
            let provider_source = raw_source.replacen(
                "target=x86_64-pc-windows-msvc",
                &format!("target={}", abi.target()),
                1,
            );
            let manifest =
                auto_bindgen::rust_import::import(&provider_source).unwrap_or_else(|e| {
                    panic!("auto_bindgen import failed: {}: {}", e.code, e.message)
                });
            let shim_source = auto_bindgen::rust_import::generate_shim(&manifest);
            let provider_digest = auto_bindgen::rust_import::provider_digest(&provider_source);
            let shim_digest = auto_bindgen::rust_import::shim_digest(&shim_source);

            let src_dir = crate_dir.join("src");
            std::fs::create_dir_all(&src_dir).expect("create src dir");
            let crate_types = if provider == "py" {
                "[\"cdylib\"]"
            } else {
                "[\"cdylib\", \"staticlib\"]"
            };
            let cargo_toml = format!(
                "[package]\nname = \"{crate_name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n\n[lib]\ncrate-type = {crate_types}\n{deps_toml}"
            );
            std::fs::write(crate_dir.join("Cargo.toml"), cargo_toml).expect("write Cargo.toml");
            let lib_rs = format!("{provider_source}\n\n{shim_source}\n");
            std::fs::write(src_dir.join("lib.rs"), lib_rs).expect("write lib.rs");

            let out_dir = provider_root.join("out");
            std::fs::create_dir_all(&out_dir).expect("create provider out dir");
            let stamp = format!("{provider_digest}\n{shim_digest}\n{rustc_identity}\n");
            std::fs::write(out_dir.join(stamp_name), &stamp).expect("write build stamp");

            let source_b64 =
                base64::engine::general_purpose::STANDARD.encode(provider_source.as_bytes());
            let out_json = json!({
                "provider": provider,
                "provider_digest": provider_digest,
                "shim_digest": shim_digest,
                "rustc_identity": rustc_identity,
                "source_b64": source_b64,
            });
            println!("{}", serde_json::to_string(&out_json).unwrap());
        }
        "parity1093_c" => {
            let raw_header = include_str!("../../foreign-contract/c/parity1093_c/parity1093_c.h");
            let header_source = raw_header.replacen(
                "target=x86_64-pc-windows-msvc",
                &format!("target={}", abi.target()),
                1,
            );
            let header = auto_bindgen::c_import::parse_provider_header_for_target(
                &header_source,
                abi.target(),
            )
            .unwrap_or_else(|e| {
                panic!(
                    "auto_bindgen c_import header failed: {}: {}",
                    e.code, e.message
                )
            });
            let entries =
                auto_bindgen::c_import::parse_annotations(&header_source).unwrap_or_else(|e| {
                    panic!(
                        "auto_bindgen c_import annotations failed: {}: {}",
                        e.code, e.message
                    )
                });
            auto_bindgen::c_import::audit_shapes(&header_source).unwrap_or_else(|e| {
                panic!(
                    "auto_bindgen c_import shape audit failed: {}: {}",
                    e.code, e.message
                )
            });
            let preprocessed: String = header_source
                .lines()
                .map(|l| l.split("//").next().unwrap_or(""))
                .collect::<Vec<_>>()
                .join("\n");
            let decls = auto_bindgen::c_import::parse_declarations(&preprocessed);
            let provider_digest = ace_foreign_contract::blake3_hex(header_source.as_bytes());
            let mut manual = auto_bindgen::c_import::to_manual_manifest(
                "parity1093_c",
                &entries,
                &decls,
                "parity1093-c-provider/1",
                &provider_digest,
            )
            .unwrap_or_else(|e| panic!("to_manual_manifest failed: {}: {}", e.code, e.message));
            // The shared C importer defaults to Win64. The admitted header and
            // the Linux closure must describe the same ABI before serialization.
            manual.target = header.target;
            manual.callconv = abi.callconv().into();
            if let Err(error) = manual.validate() {
                eprintln!("validate Linux C provider ABI: {error}");
                std::process::exit(2);
            }
            let manifest_bytes = serde_json::to_vec(&manual).expect("serialize manual manifest");
            std::fs::create_dir_all(&provider_root).expect("create c provider root");
            let out_json = json!({
                "provider": "parity1093_c",
                "provider_digest": provider_digest,
                "manifest_b64": base64::engine::general_purpose::STANDARD.encode(&manifest_bytes),
                "source_b64": base64::engine::general_purpose::STANDARD.encode(header_source.as_bytes()),
            });
            println!("{}", serde_json::to_string(&out_json).unwrap());
        }
        other => panic!("unsupported provider `{other}`"),
    }
}

fn deps_toml_with(dep_line: &str) -> String {
    format!("\n[dependencies]\n{dep_line}\n")
}
