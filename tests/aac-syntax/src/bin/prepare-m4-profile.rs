//! PLAN-1427: replayable multi-profile AACE frontend assembly command.
//!
//! Usage: `prepare-m4-profile <config> <new-absolute-output-dir>`
//!   config ∈ scalar | auto | auto-plain | aac | config-document |
//!            age-h0 | age-component | age-package
//!
//! Validates the caller-locked five generated modules against the
//! independent expectation (generator banner, grammar source digest, profile,
//! ordered overlays, role-mapping digest, GrammarId, contract, codec, page
//! widths and five-file manifest), then writes the verified bundle plus the
//! assembly-stamped `profile_identity.at`, `semantic_frontend.at`,
//! `semantic_tree.at`, `paged.at` and `manifest.json` for downstream
//! consumers (1428/1429/1431). Never edits generated files and never falls
//! back to handwritten syntax tables.

use ace_aac_syntax_conformance::m4_profiles::{
    assemble_profile_files, fixture_profile_files, manifest_json,
};
use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let config = args
        .next()
        .and_then(|s| s.into_string().ok())
        .ok_or("usage: prepare-m4-profile <config> <new-absolute-output-dir>")?;
    let root = PathBuf::from(args.next().ok_or("pass a new absolute output dir")?);
    if !root.is_absolute() || args.next().is_some() {
        return Err("expected <config> and one new absolute output directory".into());
    }
    let files = fixture_profile_files(&config)
        .map_err(|e| format!("profile `{config}` fixture validation failed: {e}"))?;
    let (bundle, closure) = assemble_profile_files(&config, &files)
        .map_err(|e| format!("profile `{config}` assembly failed: {e}"))?;
    std::fs::create_dir_all(&root)?;
    for (name, src) in &closure {
        std::fs::write(root.join(name), src.as_bytes())?;
    }
    std::fs::write(root.join("manifest.json"), manifest_json(&bundle))?;
    println!(
        "ASSEMBLED {} profile={} grammar_id={} source_hash={} domain_hash={} overlays={} modules={} files={}",
        bundle.config,
        bundle.profile,
        bundle.grammar_id,
        bundle.source_hash,
        bundle.domain_map_hash,
        if bundle.overlays.is_empty() { "none".to_string() } else { bundle.overlays.join(",") },
        bundle.modules_digest,
        closure.len()
    );
    Ok(())
}
