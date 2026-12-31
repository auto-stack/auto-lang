//! Explicitly prepare the source-bound suspension-facts observer exercising
//! `aac/semantics/resources/resources.at` directly with the generated AACE frontend.
use ace_aac_syntax_conformance::{m4_native, m4_profiles, semantic_modules};

fn main() -> Result<(), String> {
    let mut files = semantic_modules();
    files.retain(|(name, _)| name != "main.at" && name != "semantic_driver.at");
    files.push((
        "main.at".into(),
        include_str!("../../m9/product/1536/facts.at").into(),
    ));
    m4_profiles::assert_strict_handwritten_isolation(&files)?;
    let program = m4_native::native_program("m9-1536-facts", &files)?;
    println!("{}", program.exe.display());
    Ok(())
}
