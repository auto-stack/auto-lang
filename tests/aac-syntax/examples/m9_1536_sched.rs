//! Explicitly prepare the source-bound Spark observer. The replay only runs the printed path.
use ace_aac_syntax_conformance::{
    m4_native, m4_profiles, platform_signatures_source, DIGEST_SOURCE,
};

fn main() -> Result<(), String> {
    let (_, mut files) = m4_profiles::assemble_default_aace_frontend()?;
    files.extend([
        ("platform_data.at".into(), platform_signatures_source()),
        ("digest.at".into(), DIGEST_SOURCE.into()),
        (
            "binding.at".into(),
            include_str!("../../../aac/semantics/binding.at").into(),
        ),
        (
            "desugar_sched.at".into(),
            include_str!("../../../aac/semantics/desugar_sched.at").into(),
        ),
        (
            "main.at".into(),
            include_str!("../../m9/product/1536/scheduler.at").into(),
        ),
    ]);
    m4_profiles::assert_strict_handwritten_isolation(&files)?;
    let program = m4_native::native_program("m9-1536-sched", &files)?;
    println!("{}", program.exe.display());
    Ok(())
}
