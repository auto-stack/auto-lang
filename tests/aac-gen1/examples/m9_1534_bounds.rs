//! Prepare an instrumented Gen1 driver to observe the production instance pass.
//! Same explicit Gen0 assembly and A2R emission path as PLAN-1533. No SDK tools
//! or files from the other plan are required.
use ace_aac_gen1_conformance::{gen1_compile_modules, COMPILE_DRIVER_SOURCE};
use ace_core::source::packages::{
    AssemblyBackend, PackageAssemblyContext, ProviderChoice, TargetOs,
};
use ace_source_query::modules::packages::{
    assemble_stdlib_sys_inputs, assembled_aggregates_caps,
    compile_package_product_auto_prepared_with_context,
};
use std::{env, fs, path::PathBuf};

const TRACE: &str = include_str!("../../m9/product/1534/trace.at");

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = PathBuf::from(env::args_os().nth(1).ok_or("missing output directory")?);
    if !out.is_absolute() || out.exists() {
        return Err("expected a new absolute output directory".into());
    }
    let mut modules = gen1_compile_modules();
    let source = COMPILE_DRIVER_SOURCE;
    let call = source
        .lines()
        .find(|s| s.contains("let status = run_instance_pass("))
        .ok_or("missing instance pass")?;
    let observed = call
        .replace("run_instance_pass(", "run_instance_pass_with_origins(")
        .replace("paged_len(roots), fuel", "paged_len(roots), origins, fuel");
    let observe = format!(
        r#"    var origins = paged_new()
    let budget = to_int(get("AAC1534_FUEL"))
    is budget {{
        Some(value) -> {{ fuel.set(0, value) }}
        None -> {{}}
    }}
    let available = fuel.get(0)
{observed}
    if (!trace_bound_sites(status, origins, bases, available - fuel.get(0))) {{ return "ERROR os.write\n" }}"#
    );
    let mut driver = source
        .replace(
            "use app.instances_expand.run_instance_pass\n",
            "use app.instances_expand.run_instance_pass_with_origins\n",
        )
        .replace(call, &observe);
    driver.push('\n');
    driver.push_str(TRACE);
    modules.push(("main.at".into(), driver));
    let mut ctx =
        PackageAssemblyContext::new(AssemblyBackend::A2R, ProviderChoice::Auto, TargetOs::Linux);
    let inputs = assemble_stdlib_sys_inputs(&modules, "app::main", &mut ctx)
        .map_err(|e| format!("assembly: {e}"))?;
    let product = compile_package_product_auto_prepared_with_context(
        &inputs,
        "app::main",
        &assembled_aggregates_caps(),
        ace_aac_syntax_conformance::BUDGET,
        Some(&ctx),
        |_| Ok(()),
    )
    .map_err(|errors| {
        let error = &errors[0];
        format!(
            "{} {} {} @{}..{}",
            error.module,
            error.diagnostic.code,
            error.diagnostic.message,
            error.diagnostic.span.start,
            error.diagnostic.span.end
        )
    })?;
    let view = ace_a2x_rust::SemanticView::from_checked(&product.compiled.checked)
        .map_err(|e| format!("checked view: {e:?}"))?;
    let program = ace_a2x_rust::lower_language_program(&view, "main")
        .map_err(|e| format!("lowering: {e:?}"))?;
    let config = ace_a2x_rust::canonical_execution_config("debug", 67_108_864, None, false, false);
    let generated = ace_a2x_rust::assemble_language_file_set(
        &view,
        &program,
        &product.compiled.input_hash,
        &product.compiled.input_hash,
        &config,
        "main",
    );
    fs::create_dir(&out)?;
    for (path, src) in &generated.files {
        fs::write(out.join(path), src)?;
    }
    println!(
        "compiler fingerprint {}",
        ace_aac_gen1_conformance::compile_fingerprint()
    );
    Ok(())
}
