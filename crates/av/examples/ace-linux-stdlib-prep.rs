//! PLAN-1063: Windows-side preparation tool for the Linux stdlib validation
//! bundle (`ace-linux-bundle/4`). Compiles each stdlib case with `TargetOs::Linux`
//! for AC Direct (static Linux x86-64 ELF64), A2R (Rust source for musl
//! cross-compile), A2PY (Python source), A2C (C source when requested), and
//! records AV source/caps for `av-worker stdlib-run` on Aunix.

use ace_a2x_c::CTargetProvider;
use ace_a2x_python::PythonTargetProvider;
use ace_a2x_rust::RustTargetProvider;
use ace_a2x_store::modules::packages::PackageA2xTarget;
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{
    AssemblyBackend, PackageAssemblyContext, PackageModuleInput, ProviderChoice, TargetOs,
    PACKAGES_CAPABILITY,
};
use ace_native::linux_lang::{
    build_stdlib_ac_linux, build_stdlib_ac_linux_for_target, LinuxAcBuildOutcome,
};
use ace_native::mn_target::TargetDesc;
use ace_source_query::modules::packages::{
    assemble_stdlib_aggregates_inputs, assemble_stdlib_sys_inputs, assembled_aggregates_caps,
    compile_assembled_aggregates_inputs, compile_package_product,
    compile_package_product_auto_prepared_with_context, PackageProduct,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::PathBuf;

#[derive(Deserialize)]
struct SpecDoc {
    cases: Vec<SpecCase>,
}

#[derive(Deserialize)]
struct SpecCase {
    id: String,
    bucket: String,
    #[serde(default = "default_mode")]
    mode: String,
    source: String,
    #[serde(default = "default_entry")]
    entry: String,
    #[serde(default)]
    caps: Vec<String>,
    backends: Vec<String>,
    expect: serde_json::Value,
    #[serde(default)]
    peer: Option<serde_json::Value>,
}

fn default_mode() -> String {
    "sys".to_string()
}

fn default_entry() -> String {
    "main".to_string()
}

#[derive(Serialize)]
struct PrepManifest {
    schema: &'static str,
    rows: Vec<PrepRow>,
}

#[derive(Serialize)]
struct PrepRow {
    id: String,
    bucket: String,
    mode: String,
    backend: String,
    entry: String,
    caps: Vec<String>,
    source_text: String,
    source_sha256: String,
    expect: serde_json::Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    peer: Option<serde_json::Value>,
    status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    artifact: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    emit_dir: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    detail: Option<String>,
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    format!("{:x}", h.finalize())
}

fn compile_linux_product(
    backend: AssemblyBackend,
    mode: &str,
    source: &str,
) -> Result<PackageProduct, String> {
    let mut app_files = vec![("main.at".to_string(), source.to_string())];
    if source.contains("use app.json.") {
        app_files.push((
            "json.at".to_string(),
            include_str!("../../../stdlib/ace/std/json.at").to_string(),
        ));
    }
    if source.contains("use app.csv.") {
        app_files.push((
            "csv.at".to_string(),
            include_str!("../../../stdlib/ace/std/csv.at").to_string(),
        ));
    }
    if source.contains("use app.redis.") {
        app_files.push((
            "redis.at".to_string(),
            include_str!("../../../stdlib/ace/std/redis.at").to_string(),
        ));
    }
    let mut ctx = PackageAssemblyContext::new(backend, ProviderChoice::Auto, TargetOs::Linux);
    let compiled = if mode == "pkg-std" || mode == "auto-std" {
        let inputs: Vec<PackageModuleInput> = app_files
            .iter()
            .map(|(name, content)| PackageModuleInput {
                package: "app".into(),
                version: "1.0.0".into(),
                id: name.trim_end_matches(".at").into(),
                source: content.clone(),
                provider: None,
            })
            .collect();
        if mode == "auto-std" {
            compile_package_product_auto_prepared_with_context(
                &inputs,
                "app::main",
                &[PACKAGES_CAPABILITY.to_string()],
                FrontBudget::WORK_OWNED_64MIB,
                Some(&ctx),
                |_| Ok(()),
            )
        } else {
            compile_package_product(
                &inputs,
                "app::main",
                &[PACKAGES_CAPABILITY.to_string()],
                FrontBudget::WORK_OWNED_64MIB,
            )
        }
    } else {
        let inputs = match mode {
            "aggregates" => assemble_stdlib_aggregates_inputs(&app_files, "app::main", &mut ctx)?,
            _ => assemble_stdlib_sys_inputs(&app_files, "app::main", &mut ctx)?,
        };
        compile_assembled_aggregates_inputs(
            &inputs,
            "app::main",
            FrontBudget::WORK_OWNED_64MIB,
            &ctx,
        )
    };
    compiled.map_err(|diags| {
        diags
            .iter()
            .map(|d| {
                format!(
                    "{}: {} {}",
                    d.module, d.diagnostic.code, d.diagnostic.message
                )
            })
            .collect::<Vec<_>>()
            .join("; ")
    })
}

fn flag(args: &[String], name: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == name).map(|w| w[1].clone())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let spec_path = PathBuf::from(flag(&args, "--spec").expect("--spec required"));
    let out_dir = PathBuf::from(flag(&args, "--out").expect("--out required"));
    let coll_lib =
        PathBuf::from(flag(&args, "--collections-lib").expect("--collections-lib required"));
    let work_dir = PathBuf::from(flag(&args, "--work").expect("--work required"));

    std::fs::create_dir_all(&out_dir).expect("create out_dir");
    std::fs::create_dir_all(&work_dir).expect("create work_dir");

    let spec_bytes = std::fs::read(&spec_path).expect("read spec");
    let spec: SpecDoc = serde_json::from_slice(&spec_bytes).expect("parse spec json");

    let mut rows = Vec::new();
    for (idx, case) in spec.cases.iter().enumerate() {
        let src_sha = sha256_hex(case.source.as_bytes());
        let a2x_entry = if case.entry == "main" {
            "d_main".to_string()
        } else {
            case.entry.clone()
        };

        for backend_name in &case.backends {
            match backend_name.as_str() {
                "av" => {
                    rows.push(PrepRow {
                        id: case.id.clone(),
                        bucket: case.bucket.clone(),
                        mode: case.mode.clone(),
                        backend: "av".into(),
                        entry: a2x_entry.clone(),
                        caps: case.caps.clone(),
                        source_text: case.source.clone(),
                        source_sha256: src_sha.clone(),
                        expect: case.expect.clone(),
                        peer: case.peer.clone(),
                        status: "ready".into(),
                        artifact: None,
                        emit_dir: None,
                        detail: None,
                    });
                }
                "ac-direct" => {
                    let rel_elf = format!("stdlib/{}-ac.elf", case.id);
                    let abs_elf = out_dir.join(&rel_elf);
                    let wdir = work_dir.join(format!("{idx:03}-{}-ac", case.id));
                    let _ = std::fs::remove_dir_all(&wdir);
                    std::fs::create_dir_all(&wdir).expect("create ac workdir");
                    match compile_linux_product(AssemblyBackend::Ac, &case.mode, &case.source) {
                        Ok(prod) => {
                            let outcome = if args.iter().any(|arg| arg == "--aarch64") {
                                build_stdlib_ac_linux_for_target(
                                    TargetDesc::LINUX_AARCH64,
                                    &prod.compiled.checked,
                                    &case.entry,
                                    &case.caps,
                                    &wdir,
                                    &abs_elf,
                                    &coll_lib,
                                    1063 + idx as u64,
                                    1063 + idx as u64,
                                )
                            } else {
                                build_stdlib_ac_linux(
                                    &prod.compiled.checked,
                                    &case.entry,
                                    &case.caps,
                                    &wdir,
                                    &abs_elf,
                                    &coll_lib,
                                    1063 + idx as u64,
                                    1063 + idx as u64,
                                )
                            };
                            match outcome {
                                LinuxAcBuildOutcome::Ready { .. } => rows.push(PrepRow {
                                    id: case.id.clone(),
                                    bucket: case.bucket.clone(),
                                    mode: case.mode.clone(),
                                    backend: "ac-direct".into(),
                                    entry: case.entry.clone(),
                                    caps: case.caps.clone(),
                                    source_text: case.source.clone(),
                                    source_sha256: src_sha.clone(),
                                    expect: case.expect.clone(),
                                    peer: case.peer.clone(),
                                    status: "ready".into(),
                                    artifact: Some(rel_elf),
                                    emit_dir: None,
                                    detail: None,
                                }),
                                LinuxAcBuildOutcome::Diagnosed { code, message, .. }
                                | LinuxAcBuildOutcome::Error { code, message } => {
                                    rows.push(PrepRow {
                                        id: case.id.clone(),
                                        bucket: case.bucket.clone(),
                                        mode: case.mode.clone(),
                                        backend: "ac-direct".into(),
                                        entry: case.entry.clone(),
                                        caps: case.caps.clone(),
                                        source_text: case.source.clone(),
                                        source_sha256: src_sha.clone(),
                                        expect: case.expect.clone(),
                                        peer: case.peer.clone(),
                                        status: "error".into(),
                                        artifact: None,
                                        emit_dir: None,
                                        detail: Some(format!("{code}: {message}")),
                                    });
                                }
                            }
                        }
                        Err(e) => rows.push(PrepRow {
                            id: case.id.clone(),
                            bucket: case.bucket.clone(),
                            mode: case.mode.clone(),
                            backend: "ac-direct".into(),
                            entry: case.entry.clone(),
                            caps: case.caps.clone(),
                            source_text: case.source.clone(),
                            source_sha256: src_sha.clone(),
                            expect: case.expect.clone(),
                            peer: case.peer.clone(),
                            status: "error".into(),
                            artifact: None,
                            emit_dir: None,
                            detail: Some(e),
                        }),
                    }
                }
                "a2r" => {
                    let store = work_dir.join(format!("{idx:03}-{}-a2r-store", case.id));
                    let emit_dir = work_dir.join(format!("{idx:03}-{}-a2r-src", case.id));
                    let _ = std::fs::remove_dir_all(&store);
                    let _ = std::fs::remove_dir_all(&emit_dir);
                    std::fs::create_dir_all(&emit_dir).expect("create a2r emit_dir");
                    match compile_linux_product(AssemblyBackend::A2R, &case.mode, &case.source) {
                        Ok(prod) => {
                            match PackageA2xTarget::cold_aggregates(
                                &store,
                                "stdlib1063",
                                "app",
                                64 << 20,
                                RustTargetProvider::v1(),
                                &prod,
                            ) {
                                Ok(target) => {
                                    for (rel, body) in &target.current.files {
                                        let dest = emit_dir.join(rel);
                                        if let Some(p) = dest.parent() {
                                            std::fs::create_dir_all(p).expect("mkdir");
                                        }
                                        std::fs::write(&dest, body).expect("write rs");
                                    }
                                    rows.push(PrepRow {
                                        id: case.id.clone(),
                                        bucket: case.bucket.clone(),
                                        mode: case.mode.clone(),
                                        backend: "a2r".into(),
                                        entry: a2x_entry.clone(),
                                        caps: case.caps.clone(),
                                        source_text: case.source.clone(),
                                        source_sha256: src_sha.clone(),
                                        expect: case.expect.clone(),
                                        peer: case.peer.clone(),
                                        status: "emit_ready".into(),
                                        artifact: Some(format!("stdlib/{}-a2r.elf", case.id)),
                                        emit_dir: Some(emit_dir.display().to_string()),
                                        detail: None,
                                    });
                                }
                                Err(e) => rows.push(PrepRow {
                                    id: case.id.clone(),
                                    bucket: case.bucket.clone(),
                                    mode: case.mode.clone(),
                                    backend: "a2r".into(),
                                    entry: a2x_entry.clone(),
                                    caps: case.caps.clone(),
                                    source_text: case.source.clone(),
                                    source_sha256: src_sha.clone(),
                                    expect: case.expect.clone(),
                                    peer: case.peer.clone(),
                                    status: "error".into(),
                                    artifact: None,
                                    emit_dir: None,
                                    detail: Some(e),
                                }),
                            }
                        }
                        Err(e) => rows.push(PrepRow {
                            id: case.id.clone(),
                            bucket: case.bucket.clone(),
                            mode: case.mode.clone(),
                            backend: "a2r".into(),
                            entry: a2x_entry.clone(),
                            caps: case.caps.clone(),
                            source_text: case.source.clone(),
                            source_sha256: src_sha.clone(),
                            expect: case.expect.clone(),
                            peer: case.peer.clone(),
                            status: "error".into(),
                            artifact: None,
                            emit_dir: None,
                            detail: Some(e),
                        }),
                    }
                }
                "a2py" => {
                    let store = work_dir.join(format!("{idx:03}-{}-a2py-store", case.id));
                    let rel_dir = format!("stdlib/{}-a2py", case.id);
                    let abs_dir = out_dir.join(&rel_dir);
                    std::fs::create_dir_all(&abs_dir).expect("mkdir");
                    let _ = std::fs::remove_dir_all(&store);
                    match compile_linux_product(AssemblyBackend::A2Py, &case.mode, &case.source) {
                        Ok(prod) => {
                            match PackageA2xTarget::cold_aggregates(
                                &store,
                                "stdlib1063",
                                "app",
                                64 << 20,
                                PythonTargetProvider,
                                &prod,
                            ) {
                                Ok(target) => {
                                    let mut entry_py = None;
                                    for (rel, body) in &target.current.files {
                                        let dest = abs_dir.join(rel);
                                        if let Some(p) = dest.parent() {
                                            std::fs::create_dir_all(p).expect("mkdir");
                                        }
                                        std::fs::write(&dest, body).expect("write py");
                                        if rel == "a2x_main.py"
                                            || rel == "main.py"
                                            || rel == "app.py"
                                        {
                                            entry_py = Some(format!("{rel_dir}/{rel}"));
                                        } else if entry_py.is_none() && rel.ends_with(".py") {
                                            entry_py = Some(format!("{rel_dir}/{rel}"));
                                        }
                                    }
                                    rows.push(PrepRow {
                                        id: case.id.clone(),
                                        bucket: case.bucket.clone(),
                                        mode: case.mode.clone(),
                                        backend: "a2py".into(),
                                        entry: a2x_entry.clone(),
                                        caps: case.caps.clone(),
                                        source_text: case.source.clone(),
                                        source_sha256: src_sha.clone(),
                                        expect: case.expect.clone(),
                                        peer: case.peer.clone(),
                                        status: "ready".into(),
                                        artifact: entry_py,
                                        emit_dir: None,
                                        detail: None,
                                    });
                                }
                                Err(e) => rows.push(PrepRow {
                                    id: case.id.clone(),
                                    bucket: case.bucket.clone(),
                                    mode: case.mode.clone(),
                                    backend: "a2py".into(),
                                    entry: a2x_entry.clone(),
                                    caps: case.caps.clone(),
                                    source_text: case.source.clone(),
                                    source_sha256: src_sha.clone(),
                                    expect: case.expect.clone(),
                                    peer: case.peer.clone(),
                                    status: "error".into(),
                                    artifact: None,
                                    emit_dir: None,
                                    detail: Some(e),
                                }),
                            }
                        }
                        Err(e) => rows.push(PrepRow {
                            id: case.id.clone(),
                            bucket: case.bucket.clone(),
                            mode: case.mode.clone(),
                            backend: "a2py".into(),
                            entry: a2x_entry.clone(),
                            caps: case.caps.clone(),
                            source_text: case.source.clone(),
                            source_sha256: src_sha.clone(),
                            expect: case.expect.clone(),
                            peer: case.peer.clone(),
                            status: "error".into(),
                            artifact: None,
                            emit_dir: None,
                            detail: Some(e),
                        }),
                    }
                }
                "a2c" => {
                    let store = work_dir.join(format!("{idx:03}-{}-a2c-store", case.id));
                    let emit_dir = work_dir.join(format!("{idx:03}-{}-a2c-src", case.id));
                    let _ = std::fs::remove_dir_all(&store);
                    let _ = std::fs::remove_dir_all(&emit_dir);
                    std::fs::create_dir_all(&emit_dir).expect("create a2c emit_dir");
                    match compile_linux_product(AssemblyBackend::A2C, &case.mode, &case.source) {
                        Ok(prod) => {
                            match PackageA2xTarget::cold_aggregates(
                                &store,
                                "stdlib1063",
                                "app",
                                64 << 20,
                                CTargetProvider::v1(),
                                &prod,
                            ) {
                                Ok(target) => {
                                    for (rel, body) in &target.current.files {
                                        let dest = emit_dir.join(rel);
                                        if let Some(p) = dest.parent() {
                                            std::fs::create_dir_all(p).expect("mkdir");
                                        }
                                        std::fs::write(&dest, body).expect("write c");
                                    }
                                    rows.push(PrepRow {
                                        id: case.id.clone(),
                                        bucket: case.bucket.clone(),
                                        mode: case.mode.clone(),
                                        backend: "a2c".into(),
                                        entry: a2x_entry.clone(),
                                        caps: case.caps.clone(),
                                        source_text: case.source.clone(),
                                        source_sha256: src_sha.clone(),
                                        expect: case.expect.clone(),
                                        peer: case.peer.clone(),
                                        status: "emit_ready".into(),
                                        artifact: Some(format!("stdlib/{}-a2c.elf", case.id)),
                                        emit_dir: Some(emit_dir.display().to_string()),
                                        detail: None,
                                    });
                                }
                                Err(e) => rows.push(PrepRow {
                                    id: case.id.clone(),
                                    bucket: case.bucket.clone(),
                                    mode: case.mode.clone(),
                                    backend: "a2c".into(),
                                    entry: a2x_entry.clone(),
                                    caps: case.caps.clone(),
                                    source_text: case.source.clone(),
                                    source_sha256: src_sha.clone(),
                                    expect: case.expect.clone(),
                                    peer: case.peer.clone(),
                                    status: "error".into(),
                                    artifact: None,
                                    emit_dir: None,
                                    detail: Some(e),
                                }),
                            }
                        }
                        Err(e) => rows.push(PrepRow {
                            id: case.id.clone(),
                            bucket: case.bucket.clone(),
                            mode: case.mode.clone(),
                            backend: "a2c".into(),
                            entry: a2x_entry.clone(),
                            caps: case.caps.clone(),
                            source_text: case.source.clone(),
                            source_sha256: src_sha.clone(),
                            expect: case.expect.clone(),
                            peer: case.peer.clone(),
                            status: "error".into(),
                            artifact: None,
                            emit_dir: None,
                            detail: Some(e),
                        }),
                    }
                }
                other => panic!("unsupported backend `{other}` in stdlib spec"),
            }
        }
    }

    let manifest = PrepManifest {
        schema: "ace-linux-stdlib-prep/1",
        rows,
    };
    std::fs::write(
        work_dir.join("stdlib-prep-manifest.json"),
        serde_json::to_string_pretty(&manifest).unwrap(),
    )
    .expect("write stdlib-prep-manifest.json");
}
