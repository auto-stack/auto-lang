//! Emit a test-only copy of the generated frontend driver with expansion
//! observations. Build this explicitly, separately from SDK integration tests.
//! The shipped compiler has neither the trace channel nor a modified worksheet.
use ace_aac_gen1_conformance::{gen1_compile_modules, COMPILE_DRIVER_SOURCE};
use ace_av_core::mir::{CalleeRef, MirInstr, MirType, SlotKind};
use ace_core::source::packages::{
    AssemblyBackend, PackageAssemblyContext, ProviderChoice, TargetOs,
};
use ace_source_query::modules::packages::{
    assemble_stdlib_sys_inputs, assembled_aggregates_caps,
    compile_package_product_auto_prepared_with_context,
};
use serde_json::json;
use std::{env, fs, path::PathBuf};

const TRACE: &str = include_str!("../../m9/product/1533/trace.at");

fn before(driver: &mut String, anchor: &str, observation: &str) {
    assert_eq!(driver.matches(anchor).count(), 1, "driver anchor: {anchor}");
    driver.insert_str(driver.find(anchor).unwrap(), observation);
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args_os().skip(1);
    let arg = args
        .next()
        .ok_or("expected fresh output path or --abc <file>")?;
    if arg == "--abc" {
        let abc = fs::read(args.next().ok_or("missing ABC")?)?;
        return inspect(&abc);
    }
    let out = PathBuf::from(arg);
    if !out.is_absolute() || out.exists() {
        return Err("expected fresh absolute output path".into());
    }
    let mut modules = gen1_compile_modules();
    let mut driver = format!("use app.semantic_tree.role\n{COMPILE_DRIVER_SOURCE}\n{TRACE}");
    before(
        &mut driver,
        "    let worksheet = get(\"AAC1048_WORKSHEET\")",
        r#"    if (!trace_expansion(pg, ast, src, constant_uses, inst_texts, inst_meta)) { return "ERROR os.write\n" }
"#,
    );
    before(
        &mut driver,
        "    if (paged_len(new_roots) == 0) { return \"ERROR instance.arity\\n\" }",
        r#"    if (!trace_reparsed(pg, new_src, new_ast)) { return "ERROR os.write\n" }
"#,
    );
    before(
        &mut driver,
        "    let promoted = promote_module_script(pg, ast, links, src, declarations, errors)",
        r#"    if (!before_rewrite && !trace_bound(pg, src, ast, uses)) { return "ERROR os.write\n" }
"#,
    );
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

// Use the repository decoder for wire layout. The AAV and native checks
// execute these same bytes through the SDK, independently of this summary.
fn inspect(bytes: &[u8]) -> Result<(), Box<dyn std::error::Error>> {
    let m = ace_av_core::decode_abc(bytes)
        .map_err(|e| format!("ABC: {e:?}"))?
        .module;
    let types: Vec<_> = m
        .types
        .iter()
        .map(|ty| match ty {
            MirType::Record(r) => json!(["record", r.owner_module, r.name]),
            MirType::RecordView(r) => json!(["view", r.owner_module, r.name]),
            _ => json!(["other"]),
        })
        .collect();
    let mut functions = Vec::new();
    for f in &m.funcs {
        let Some(MirType::Fn(signature)) = m.types.get(f.sig as usize) else {
            return Err("expected function signature".into());
        };
        let slots: Vec<_> = f.slots.iter().map(|s| s.ty).collect();
        let params: Vec<_> = f
            .slots
            .iter()
            .filter(|s| s.kind == SlotKind::Param)
            .map(|s| s.ty)
            .collect();
        if signature.params != params || !slots.starts_with(&params) {
            return Err("formal signature/slot mismatch".into());
        }
        let ops: Vec<_> = f
            .blocks
            .iter()
            .flat_map(|b| &b.instrs)
            .map(|op| match op {
                MirInstr::Call {
                    callee: CalleeRef::Func(index),
                    dst,
                    args,
                } => json!(["call", dst, index, args]),
                MirInstr::Copy { dst, src } => json!(["copy", dst, src]),
                MirInstr::Clone { dst, src } => json!(["clone", dst, src]),
                MirInstr::Move { dst, src } => json!(["move", dst, src]),
                MirInstr::Aggregate { dst, operands, .. } => json!(["aggregate", dst, operands]),
                _ => json!(["other"]),
            })
            .collect();
        functions.push(json!({"name":f.name,"params":params,"slots":slots,"ops":ops}));
    }
    println!(
        "{}",
        json!({"entry":m.entry,"types":types,"functions":functions})
    );
    Ok(())
}
