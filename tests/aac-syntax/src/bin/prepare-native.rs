use std::path::PathBuf;
use std::process::Command;

use ace_a2x_rust::RustTargetProvider;
use ace_a2x_store::modules::packages::PackageA2xTarget;
use ace_aac_syntax_conformance::{
    native_fingerprint, native_syntax_modules, semantic_fingerprint, semantic_modules, BUDGET,
    DRIVER_EXE, DRIVER_MANIFEST, NATIVE_DRIVER_SOURCE, SEMANTIC_DRIVER_EXE, SEMANTIC_DRIVER_SOURCE,
};
use ace_core::source::adapter::RUNTIME_TEXT_CAPABILITY;
use ace_core::source::packages::{
    AssemblyBackend, PackageAssemblyContext, PackageModuleInput, ProviderChoice, TargetOs,
    IN_CAPABILITY, PACKAGES_CAPABILITY,
};
use ace_source_query::modules::packages::{
    assemble_auto_package_stdlib_inputs, assemble_stdlib_sys_inputs,
    compile_assembled_aggregates_inputs, compile_package_product_auto,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let root = PathBuf::from(args.next().ok_or("pass a new preparation directory")?);
    let mode = args.next();
    if !root.is_absolute() || args.next().is_some() {
        return Err("expected an absolute preparation directory and optional mode".into());
    }
    let semantic = match mode.as_deref().and_then(std::ffi::OsStr::to_str) {
        None if mode.is_none() => false,
        Some("semantic") => true,
        #[cfg(all(windows, feature = "aac-ct-bootstrap"))]
        Some("ct") => {
            let exe = ace_aac_syntax_conformance::prepare_ct_bootstrap(&root)?;
            println!("{}", exe.display());
            return Ok(());
        }
        _ => return Err("expected optional semantic or enabled CT driver mode".into()),
    };
    let (mut files, source, executable, store_key) = if semantic {
        (
            semantic_modules(),
            SEMANTIC_DRIVER_SOURCE,
            SEMANTIC_DRIVER_EXE,
            "aac1047-native",
        )
    } else {
        (
            native_syntax_modules(),
            NATIVE_DRIVER_SOURCE,
            DRIVER_EXE,
            "aac1046-native",
        )
    };
    std::fs::create_dir(&root)?;
    let generated = root.join("generated");
    std::fs::create_dir(&generated)?;
    files.push(("main.at".to_owned(), source.to_owned()));
    let entry = "app::main";
    let product = if semantic {
        let (raw_std, needs_in) = assemble_auto_package_stdlib_inputs(&files);
        let mut by_id: std::collections::BTreeMap<String, PackageModuleInput> =
            std::collections::BTreeMap::new();
        for inp in raw_std {
            by_id.insert(inp.id.clone(), inp);
        }
        let collect = |src: &str, out: &mut Vec<String>| {
            for line in src.lines() {
                let trimmed = line.trim();
                if let Some(rest) = trimmed.strip_prefix("use std.") {
                    if let Some(id) = rest.split('.').next() {
                        let id = id.trim();
                        if !id.is_empty() {
                            out.push(id.to_string());
                        }
                    }
                }
            }
        };
        let mut queue = Vec::new();
        for (_, src) in &files {
            collect(src, &mut queue);
        }
        let mut keep = std::collections::BTreeSet::new();
        while let Some(id) = queue.pop() {
            if !keep.insert(id.clone()) {
                continue;
            }
            if let Some(inp) = by_id.get(&id) {
                collect(&inp.source, &mut queue);
            }
        }
        let mut inputs: Vec<PackageModuleInput> = by_id
            .into_values()
            .filter(|inp| keep.contains(&inp.id))
            .collect();
        for (name, src) in &files {
            inputs.push(PackageModuleInput {
                package: "app".into(),
                version: "0.1.0".into(),
                id: name.strip_suffix(".at").unwrap_or(name).to_string(),
                source: src.clone(),
                provider: None,
            });
        }
        let mut caps = vec![
            PACKAGES_CAPABILITY.to_string(),
            RUNTIME_TEXT_CAPABILITY.to_string(),
        ];
        if needs_in {
            caps.push(IN_CAPABILITY.to_string());
        }
        compile_package_product_auto(&inputs, entry, &caps, BUDGET)
            .map_err(|diagnostics| format!("compile AAC semantic driver: {diagnostics:?}"))?
    } else {
        let target_os = if cfg!(windows) {
            TargetOs::Windows
        } else {
            TargetOs::Linux
        };
        let mut context =
            PackageAssemblyContext::new(AssemblyBackend::A2R, ProviderChoice::Auto, target_os);
        let inputs = assemble_stdlib_sys_inputs(&files, entry, &mut context)?;
        if std::env::var_os("AAC_DUMP_PACKAGE_SOURCE").is_some() {
            let mut dump = String::new();
            for input in &inputs {
                dump.push_str(&format!("// ===== module {} {}\n", input.package, input.id));
                dump.push_str(&input.source);
                dump.push_str("\n");
            }
            std::fs::write(root.join("package_source.txt"), dump)?;
        }
        compile_assembled_aggregates_inputs(&inputs, entry, BUDGET, &context)
            .map_err(|diagnostics| format!("compile AAC driver: {diagnostics:?}"))?
    };
    if semantic {
        let view = ace_a2x_rust::SemanticView::from_checked(&product.compiled.checked)
            .map_err(|err| format!("emit AAC semantic view: {err:?}"))?;
        let program = ace_a2x_rust::lower_coll::lower_language_program(&view, "main")
            .map_err(|err| format!("emit AAC semantic lower: {err:?}"))?;
        let config =
            ace_a2x_rust::canonical_execution_config("debug", 67_108_864, None, false, false);
        let fileset = ace_a2x_rust::assemble_language_file_set(
            &view,
            &program,
            &product.compiled.input_hash,
            "1500",
            &config,
            "main",
        );
        for (path, source) in &fileset.files {
            std::fs::write(generated.join(path), source)?;
        }
    } else {
        // The driver's own fragments fill one store namespace. The paged front
        // end (PLAN-1054 T-10) and the collections lane (PLAN-1068 T-16) together
        // outgrew the former 16 MiB, so the build store allows 64 MiB.
        let target = PackageA2xTarget::cold_aggregates(
            &root.join("store"),
            store_key,
            "app",
            64 << 20,
            RustTargetProvider::v1(),
            &product,
        )
        .map_err(|err| format!("emit AAC driver: {err:?}"))?;
        for (path, source) in &target.current.files {
            std::fs::write(generated.join(path), source)?;
        }
    }

    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let exe = root.join(executable);
    let mut rustc_cmd = Command::new(&rustc);
    rustc_cmd.args(["--edition", "2021"]);
    if cfg!(windows) {
        rustc_cmd.args(["-C", "link-arg=/STACK:16777216"]);
    }
    let output = rustc_cmd
        .arg("main.rs")
        .arg("-o")
        .arg(&exe)
        .current_dir(&generated)
        .output()?;
    std::fs::write(root.join("rustc.log"), &output.stderr)?;
    if !output.status.success() {
        return Err(format!("driver rustc failed: {}", output.status).into());
    }
    let tool = Command::new(&rustc).arg("-vV").output()?;
    if !tool.status.success() {
        return Err(format!("read rustc identity: {}", tool.status).into());
    }
    let manifest = format!(
        "{}\n{}\n{}",
        if semantic {
            semantic_fingerprint()
        } else {
            native_fingerprint()
        },
        blake3::hash(&std::fs::read(&exe)?),
        String::from_utf8(tool.stdout)?,
    );
    std::fs::write(root.join(DRIVER_MANIFEST), manifest)?;
    println!("{}", exe.display());
    Ok(())
}
