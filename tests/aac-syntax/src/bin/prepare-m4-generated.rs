//! PLAN-1423 (F-01): explicit verification runner for the full generated-frontend
//! pipeline on AV:
//!   5 unmodified pinned generated modules (`fixtures/aace-frontend/scalar/*.at`)
//!   -> `aace_generated_frontend.at` (`app.semantic_frontend`)
//!   -> 26 shared real AACE modules (`semantic_tree` -> `binding` -> `typecheck`
//!      -> `core_hir` -> `lower_base` -> `base_abc`)
//!   -> Checked HIR + 280-byte ABC -> `ace_av_core` decode/verify/execute == 14
//!   -> broken source `ERROR source.syntax 0 0..32` (no Checked HIR / no ABC)
//!
//! Zero handwritten `syntax_*.at` or `source_ast.at` files enter this closure.

use ace_aac_syntax_conformance::{
    hir_schema_source, platform_signatures_source, BUDGET, PAGED_SOURCE,
};
use ace_av_core::contract::{ExecOutcome, Value};
use ace_av_core::platform_io::CapturePlatformIo;
use ace_av_core::ExecLimits;
use ace_core::source::adapter::RUNTIME_TEXT_CAPABILITY;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};
use ace_source_query::modules::packages::{
    assemble_auto_package_stdlib_inputs, compile_package_product_auto,
};
use std::path::PathBuf;

const PLATFORM_CAPS: &[&str] = &[
    "platform.clock",
    "platform.mem",
    "platform.io.write",
    "platform.io.stdout",
    "platform.io.stderr",
    "platform.io.stdin",
    "platform.file",
    "platform.file.path",
    "platform.env",
    "platform.entropy",
    "platform.process",
    "platform.process.argv",
];

fn generated_closure_files() -> Vec<(String, String)> {
    let mut files: Vec<(String, String)> = vec![
        ("paged.at".into(), PAGED_SOURCE.into()),
        (
            "aace_frontend_rt.at".into(),
            include_str!("../../fixtures/aace-frontend/scalar/aace_frontend_rt.at").into(),
        ),
        (
            "aace_gen_kinds.at".into(),
            include_str!("../../fixtures/aace-frontend/scalar/aace_gen_kinds.at").into(),
        ),
        (
            "aace_gen_lexer.at".into(),
            include_str!("../../fixtures/aace-frontend/scalar/aace_gen_lexer.at").into(),
        ),
        (
            "aace_gen_parser.at".into(),
            include_str!("../../fixtures/aace-frontend/scalar/aace_gen_parser.at").into(),
        ),
        (
            "aace_gen_ast.at".into(),
            include_str!("../../fixtures/aace-frontend/scalar/aace_gen_ast.at").into(),
        ),
        (
            "semantic_frontend.at".into(),
            include_str!("../../aace_generated_frontend.at").into(),
        ),
        (
            "semantic_tree.at".into(),
            include_str!("../../../../aac/semantics/semantic_tree.at").into(),
        ),
        (
            "atom_data.at".into(),
            include_str!("../../../../aac/support/atom_data.at").into(),
        ),
        (
            "core_index.at".into(),
            include_str!("../../../../aac/support/core_index.at").into(),
        ),
        (
            "digest.at".into(),
            include_str!("../../../../aac/support/digest.at").into(),
        ),
        (
            "binding.at".into(),
            include_str!("../../../../aac/semantics/binding.at").into(),
        ),
        (
            "choices.at".into(),
            include_str!("../../../../aac/semantics/choices.at").into(),
        ),
        (
            "float_literal.at".into(),
            include_str!("../../../../aac/semantics/float_literal.at").into(),
        ),
        (
            "foreign_contract.at".into(),
            include_str!("../../../../aac/semantics/foreign_contract.at").into(),
        ),
        (
            "foreign_json.at".into(),
            include_str!("../../../../aac/semantics/foreign_json.at").into(),
        ),
        (
            "initializers.at".into(),
            include_str!("../../../../aac/semantics/initializers.at").into(),
        ),
        (
            "domains.at".into(),
            include_str!("../../../../aac/semantics/domains/domains.at").into(),
        ),
        (
            "checked_event.at".into(),
            include_str!("../../../../aac/hir/checked_event.at").into(),
        ),
        (
            "nominal_layout.at".into(),
            include_str!("../../../../aac/semantics/nominal_layout.at").into(),
        ),
        (
            "numeric_literal.at".into(),
            include_str!("../../../../aac/semantics/numeric_literal.at").into(),
        ),
        (
            "patterns.at".into(),
            include_str!("../../../../aac/semantics/patterns.at").into(),
        ),
        (
            "specs.at".into(),
            include_str!("../../../../aac/semantics/specs.at").into(),
        ),
        (
            "typecheck.at".into(),
            include_str!("../../../../aac/semantics/typecheck.at").into(),
        ),
        (
            "types.at".into(),
            include_str!("../../../../aac/semantics/types.at").into(),
        ),
        (
            "core_atom_bound.at".into(),
            include_str!("../../../../aac/hir/core_atom_bound.at").into(),
        ),
        (
            "core_globals.at".into(),
            include_str!("../../../../aac/hir/core_globals.at").into(),
        ),
        (
            "core_hir.at".into(),
            include_str!("../../../../aac/hir/core_hir.at").into(),
        ),
        (
            "core_ops.at".into(),
            include_str!("../../../../aac/hir/core_ops.at").into(),
        ),
        (
            "core_records.at".into(),
            include_str!("../../../../aac/hir/core_records.at").into(),
        ),
        (
            "base_abc.at".into(),
            include_str!("../../../../aac/mir/base_abc.at").into(),
        ),
        (
            "base_ir.at".into(),
            include_str!("../../../../aac/mir/base_ir.at").into(),
        ),
        (
            "lower_base.at".into(),
            include_str!("../../../../aac/mir/lower_base.at").into(),
        ),
        (
            "verify_base.at".into(),
            include_str!("../../../../aac/mir/verify_base.at").into(),
        ),
        ("hir_schema_data.at".into(), hir_schema_source()),
        ("platform_data.at".into(), platform_signatures_source()),
        (
            "main.at".into(),
            include_str!("../../m4_generated_driver.at").into(),
        ),
    ];
    for (name, _) in &files {
        assert!(
            !name.starts_with("syntax_") && name != "source_ast.at",
            "handwritten frontend module forbidden in generated closure: {name}"
        );
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));
    files
}

fn decode_hex(s: &str) -> Vec<u8> {
    assert!(s.len() % 2 == 0, "odd hex len");
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex byte"))
        .collect()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let root = PathBuf::from(args.next().ok_or("pass a new absolute output dir")?);
    if !root.is_absolute() || args.next().is_some() {
        return Err("expected one absolute output directory".into());
    }
    std::fs::create_dir_all(&root)?;

    let files = generated_closure_files();
    let (mut inputs, needs_in) = assemble_auto_package_stdlib_inputs(&files);
    for (name, source) in &files {
        inputs.push(PackageModuleInput {
            package: "app".to_string(),
            version: "0.1.0".to_string(),
            id: name.strip_suffix(".at").unwrap_or(name).to_string(),
            source: source.clone(),
            provider: None,
        });
    }
    let mut caps = vec![
        PACKAGES_CAPABILITY.to_string(),
        RUNTIME_TEXT_CAPABILITY.to_string(),
    ];
    if needs_in {
        caps.push(ace_core::source::packages::IN_CAPABILITY.to_string());
    }
    let product =
        compile_package_product_auto(&inputs, "app::main", &caps, BUDGET).map_err(|ds| {
            format!(
                "compile generated semantic driver: {} {} {} @{}..{}",
                ds[0].module,
                ds[0].diagnostic.code,
                ds[0].diagnostic.message,
                ds[0].diagnostic.span.start,
                ds[0].diagnostic.span.end
            )
        })?;
    let av = ace_av::modules::packages::PackageAvTarget::cold(&root.join("store"), &product)
        .map_err(|e| format!("av cold: {e}"))?;
    let limits = ExecLimits {
        max_steps: 2_000_000_000,
        wall: std::time::Duration::from_secs(120),
        ..ExecLimits::default()
    };
    let granted: Vec<String> = PLATFORM_CAPS.iter().map(|s| (*s).to_string()).collect();
    let mut backend = CapturePlatformIo::default();
    let (out, _trace, _) = ace_av_core::av::execute_program_platform(
        &av.current,
        &limits,
        &ace_av_core::CancelFlag::default(),
        &granted,
        None,
        &mut backend,
    )
    .map_err(|e| format!("platform: {}: {}", e.code, e.message))?;
    let report = match out {
        ExecOutcome::Success {
            value: Value::Str(h),
            ..
        } => String::from_utf8(h.bytes().to_vec())?,
        other => return Err(format!("unexpected AV outcome: {other:?}").into()),
    };
    std::fs::write(root.join("report.txt"), &report)?;
    println!("{report}");

    let (_, after_hir) = report
        .split_once("===OK_HIR===\n")
        .ok_or("missing OK_HIR")?;
    let (ok_hir, after_mir) = after_hir
        .split_once("===OK_MIR===\n")
        .ok_or("missing OK_MIR")?;
    let (ok_mir, bad) = after_mir.split_once("===BAD===\n").ok_or("missing BAD")?;
    std::fs::write(root.join("ok.hir"), ok_hir)?;
    std::fs::write(root.join("bad.out"), bad)?;
    let hex_line = ok_mir
        .lines()
        .find_map(|l| l.strip_prefix("ABC_HEX="))
        .ok_or("missing ABC_HEX")?;
    let abc_bytes = decode_hex(hex_line);
    std::fs::write(root.join("ok.abc"), &abc_bytes)?;
    let mir_header: String = ok_mir
        .lines()
        .filter(|l| !l.starts_with("ABC_HEX="))
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    std::fs::write(root.join("ok.mir"), &mir_header)?;

    // Decode, verify, and execute the generated frontend's emitted ABC -> must equal 14!
    let decoded_abc =
        ace_av_core::decode_abc(&abc_bytes).map_err(|e| format!("decode emitted abc: {e:?}"))?;
    let owner = ace_av_core::mir::OwnerScope {
        schema: "auto.mir.av-data/1".into(),
        module: decoded_abc.module.owner.module.clone(),
    };
    let loaded_abc = ace_av_core::verify_abc(decoded_abc, &owner)
        .map_err(|e| format!("verify emitted abc: {e:?}"))?;
    let (exec_out, _) = ace_av_core::av::execute_entry(
        &loaded_abc,
        &ExecLimits::default(),
        &ace_av_core::CancelFlag::default(),
        &[],
    );
    match exec_out {
        ExecOutcome::Success {
            value: Value::I32(14),
            ..
        } => {
            let receipt = format!(
                "module_count={}\nabc_bytes={}\nabc_blake3={}\nexec_result=14\nbad={}",
                files.len(),
                abc_bytes.len(),
                blake3::hash(&abc_bytes),
                bad
            );
            std::fs::write(root.join("receipt.txt"), &receipt)?;
            println!("GENERATED_PIPELINE_EXEC_14_OK\n{receipt}");
            Ok(())
        }
        other => Err(format!("expected emitted ABC to return i32 14, got {other:?}").into()),
    }
}
