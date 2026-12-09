//! PLAN-1170 T-03: dev-only MIR dump of the ordinary-language lane.
//!
//! usage: `cargo run -p ace-native --example language_mir_dump -- <source.at>`
//! Runs the same frontend + shared language lowering the language arm uses
//! and prints the lowered Typed MIR (Debug), so the Invoke/Raise/LangFail
//! shapes a corpus row produces can be read directly. Never executes a PE.
use std::fs;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let source = fs::read_to_string(&args[1])?;
    let caps = ["ac.source.language.av/v1".to_string()];
    let compiled = ace_core::source::adapter::compile_language_source_with_metadata(
        &source,
        "main.at",
        &caps,
        |program, _, has_instances| {
            if has_instances {
                ace_source_query::instantiate_auto_program(program, "main.at", &caps)?;
            }
            Ok(())
        },
    )
    .map_err(|ds| format!("frontend: {ds:?}"))?
    .0;
    let mir = ace_lowering::lower_checked_auto_language(&compiled.checked, "d_main", 0)
        .map_err(|e| format!("lowering: {e:?}"))?;
    println!("{mir:#?}");
    Ok(())
}
