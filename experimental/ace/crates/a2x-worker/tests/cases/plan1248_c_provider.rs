//! PLAN-1248 T-03/T-04: End-to-end `use.c` C provider support on the A2R
//! `a2x-worker` `run-language` lane, plus fail-closed negative controls.

use base64::Engine as _;
use std::path::{Path, PathBuf};
use std::process::Command;

const LANG_CAP: &str = "ac.source.language.av/v1";

fn sha256_hex(bytes: &[u8]) -> String {
    ace_core::runtime_contract::sha256_hex(bytes)
}

fn prepare_parity1093_c(root: &Path) {
    use ace_abi::rust_provider::{
        build_c_dll_with, c_authority, compile_c_unit, open_c_provider, sdk_include_dirs,
    };
    let project_src = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../foreign-contract/c/parity1093_c");
    let stage = root.join("c-src");
    std::fs::create_dir_all(&stage).unwrap();
    let mut source_sha256 = serde_json::Map::new();
    for file in ["parity1093_c.h", "parity1093_c.c", "parity1093_c_impl.c"] {
        let bytes = std::fs::read(project_src.join(file)).unwrap();
        source_sha256.insert(file.to_string(), serde_json::json!(sha256_hex(&bytes)));
        std::fs::write(stage.join(file), &bytes).unwrap();
    }
    let provider = open_c_provider(&stage, "parity1093_c").expect("open_c_provider");
    let obj = compile_c_unit(root, &stage.join("parity1093_c_impl.c")).expect("compile_c_unit");
    let extra_includes = sdk_include_dirs();
    let dll = build_c_dll_with(&provider, root, &[obj], &extra_includes).expect("build_c_dll_with");
    let staged_dll = root.join("parity1093_c_provider.dll");
    std::fs::copy(&dll, &staged_dll).unwrap();
    let import_lib = dll.with_extension("lib");
    let staged_lib = root.join("parity1093_c_provider.lib");
    std::fs::copy(&import_lib, &staged_lib).unwrap();
    let authority = c_authority(&provider, 1);
    let _ = provider.manifest.clone().admit(&authority).expect("admit");
    let manifest_bytes = serde_json::to_vec(&provider.manifest).unwrap();
    let header_text = std::fs::read_to_string(stage.join("parity1093_c.h")).unwrap();
    let unit_text = std::fs::read_to_string(stage.join("parity1093_c.c")).unwrap();
    let descriptor = serde_json::json!({
        "schema": "plan1093.provider-descriptor/1",
        "kind": "c",
        "provider": "parity1093_c",
        "artifact_sha256": sha256_hex(&std::fs::read(&staged_dll).unwrap()),
        "source_b64": base64::engine::general_purpose::STANDARD.encode(header_text.as_bytes()),
        "unit_b64": base64::engine::general_purpose::STANDARD.encode(unit_text.as_bytes()),
        "manifest_b64": base64::engine::general_purpose::STANDARD.encode(&manifest_bytes),
        "provider_digest": provider.provider_digest,
        "dll": "parity1093_c_provider.dll",
        "lib": "parity1093_c_provider.lib",
        "source_sha256": source_sha256,
    });
    std::fs::write(
        root.join("parity1093_c.descriptor.json"),
        serde_json::to_vec(&descriptor).unwrap(),
    )
    .unwrap();
}

#[test]
fn plan1248_a2r_use_c_provider_end_to_end_and_negative_controls() {
    let base = std::env::temp_dir().join(format!(
        "plan1248_c_prov_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let _ = std::fs::remove_dir_all(&base);
    let root = base.join("provider");
    std::fs::create_dir_all(&root).unwrap();
    prepare_parity1093_c(&root);

    let worker = env!("CARGO_BIN_EXE_a2x-worker");
    let run_dir = base.join("run_ok");
    std::fs::create_dir_all(&run_dir).unwrap();
    let req = serde_json::json!({
        "op": "run-language",
        "recipe": "ac-a2r/hir-language-run-v1",
        "source_text": "use.c parity1093_c\nfn main() int { return c_strlen(\"hello\") }",
        "out_dir": run_dir,
        "profile": "language",
        "entry": "main",
        "caps": [LANG_CAP, "foreign.scalar", "foreign.resource"],
        "nonce": "0".repeat(64),
        "foreign": {
            "kind": "c",
            "provider": "parity1093_c",
            "artifact_root": root,
        },
    });
    let out = Command::new(worker)
        .arg(serde_json::to_string(&req).unwrap())
        .output()
        .expect("spawn a2x-worker");
    assert!(
        out.status.success(),
        "C provider run failed: {} {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let resp: serde_json::Value =
        serde_json::from_str(String::from_utf8_lossy(&out.stdout).trim()).unwrap();
    assert_eq!(resp["status"], "ok", "{resp:?}");
    assert_eq!(resp["stdout"], "value:5", "{resp:?}");

    // Negative control 1: unsupported kind "zig" -> a2x.foreign-kind
    let neg_kind_dir = base.join("neg_kind");
    std::fs::create_dir_all(&neg_kind_dir).unwrap();
    let mut neg_kind = req.clone();
    neg_kind["out_dir"] = serde_json::json!(neg_kind_dir);
    neg_kind["foreign"]["kind"] = serde_json::json!("zig");
    let out_kind = Command::new(worker)
        .arg(serde_json::to_string(&neg_kind).unwrap())
        .output()
        .expect("spawn worker neg_kind");
    assert!(!out_kind.status.success());
    let msg_kind = format!(
        "{}{}",
        String::from_utf8_lossy(&out_kind.stdout),
        String::from_utf8_lossy(&out_kind.stderr)
    );
    assert!(msg_kind.contains("a2x.foreign-kind"), "got: {msg_kind}");

    // Negative control 2: tampered C DLL SHA-256 -> a2x.foreign-artifact
    let desc_path = root.join("parity1093_c.descriptor.json");
    let mut desc: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&desc_path).unwrap()).unwrap();
    desc["artifact_sha256"] = serde_json::json!("0".repeat(64));
    std::fs::write(&desc_path, serde_json::to_vec(&desc).unwrap()).unwrap();

    let neg_sha_dir = base.join("neg_sha");
    std::fs::create_dir_all(&neg_sha_dir).unwrap();
    let mut neg_sha = req;
    neg_sha["out_dir"] = serde_json::json!(neg_sha_dir);
    let out_sha = Command::new(worker)
        .arg(serde_json::to_string(&neg_sha).unwrap())
        .output()
        .expect("spawn worker neg_sha");
    assert!(!out_sha.status.success());
    let msg_sha = format!(
        "{}{}",
        String::from_utf8_lossy(&out_sha.stdout),
        String::from_utf8_lossy(&out_sha.stderr)
    );
    assert!(msg_sha.contains("a2x.foreign-artifact"), "got: {msg_sha}");

    // Restore valid descriptor and verify A2PY `run-py` lane with `use.c parity1093_c` (PLAN-1250)
    prepare_parity1093_c(&root);
    let py_dir = base.join("run_py_ok");
    std::fs::create_dir_all(&py_dir).unwrap();
    let py_req = serde_json::json!({
        "op": "run-py",
        "recipe": "ac-a2py/hir-language-run-v1",
        "source_text": "use.c parity1093_c\nfn main() int { return c_strlen(\"hello\") }",
        "out_dir": py_dir,
        "profile": "language",
        "entry": "main",
        "caps": [LANG_CAP, "foreign.scalar", "foreign.resource"],
        "nonce": "0".repeat(64),
        "foreign": {
            "kind": "c",
            "provider": "parity1093_c",
            "artifact_root": root,
        },
    });
    let out_py = Command::new(worker)
        .arg(serde_json::to_string(&py_req).unwrap())
        .output()
        .expect("spawn a2x-worker run-py");
    assert!(
        out_py.status.success(),
        "A2PY C provider run failed: {} {}",
        String::from_utf8_lossy(&out_py.stdout),
        String::from_utf8_lossy(&out_py.stderr)
    );
    let py_resp: serde_json::Value =
        serde_json::from_str(String::from_utf8_lossy(&out_py.stdout).trim()).unwrap();
    assert_eq!(py_resp["status"], "ok", "{py_resp:?}");
    assert_eq!(py_resp["stdout"].as_str().unwrap().trim(), "value:5", "{py_resp:?}");

    // Negative control on A2PY `run-py`: tampered DLL SHA -> a2x.foreign-artifact
    let mut py_desc: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&desc_path).unwrap()).unwrap();
    py_desc["artifact_sha256"] = serde_json::json!("0".repeat(64));
    std::fs::write(&desc_path, serde_json::to_vec(&py_desc).unwrap()).unwrap();
    let py_neg_dir = base.join("run_py_neg");
    std::fs::create_dir_all(&py_neg_dir).unwrap();
    let mut py_neg = py_req;
    py_neg["out_dir"] = serde_json::json!(py_neg_dir);
    let out_py_neg = Command::new(worker)
        .arg(serde_json::to_string(&py_neg).unwrap())
        .output()
        .expect("spawn worker py_neg");
    assert!(!out_py_neg.status.success());
    let msg_py_neg = format!(
        "{}{}",
        String::from_utf8_lossy(&out_py_neg.stdout),
        String::from_utf8_lossy(&out_py_neg.stderr)
    );
    assert!(msg_py_neg.contains("a2x.foreign-artifact"), "got: {msg_py_neg}");

    let _ = std::fs::remove_dir_all(&base);
}
