//! PLAN-1427 / PLAN-1438: replayable multi-profile AACE frontend assembly command.
//!
//! Usage:
//!   `prepare-m4-profile <config> <new-absolute-output-dir>`
//!   `prepare-m4-profile <config> <new-absolute-output-dir> --bundle <absolute-bundle-dir>`
//!   config ∈ scalar | auto | auto-plain | aac | config-document |
//!            age-h0 | age-component | age-package
//!
//! Validates the five generated modules against the independent expectation
//! (generator banner, grammar source digest, profile, ordered overlays,
//! role-mapping digest, GrammarId, contract, codec, page widths and five-file
//! manifest), then atomically publishes the verified closure plus the
//! assembly-stamped `profile_identity.at`, `semantic_frontend.at`,
//! `semantic_tree.at`, `paged.at` and `manifest.json` for downstream
//! consumers (1428/1429/1431/1438). Never edits generated files, never
//! overwrites an existing output directory, never falls back from `--bundle`
//! to repository fixtures, and never falls back to handwritten syntax tables.

use ace_aac_syntax_conformance::m4_profiles::publish_assembled_profile;
use std::path::PathBuf;

const USAGE: &str =
    "usage: prepare-m4-profile <config> <new-absolute-output-dir> [--bundle <absolute-bundle-dir>]";

fn parse_args() -> Result<(String, PathBuf, Option<PathBuf>), String> {
    let mut positionals: Vec<String> = Vec::new();
    let mut bundle_dir: Option<PathBuf> = None;
    let mut args = std::env::args_os().skip(1);
    while let Some(raw) = args.next() {
        let s = raw
            .into_string()
            .map_err(|_| format!("non-UTF-8 argument; {USAGE}"))?;
        if s == "--bundle" {
            if bundle_dir.is_some() {
                return Err(format!("duplicate `--bundle` flag; {USAGE}"));
            }
            let val = args
                .next()
                .ok_or_else(|| format!("missing directory after `--bundle`; {USAGE}"))?;
            let val_s = val
                .into_string()
                .map_err(|_| format!("non-UTF-8 `--bundle` directory; {USAGE}"))?;
            if val_s.starts_with('-') {
                return Err(format!(
                    "expected directory after `--bundle`, got flag `{val_s}`; {USAGE}"
                ));
            }
            let p = PathBuf::from(val_s);
            if !p.is_absolute() {
                return Err(format!(
                    "`--bundle` directory must be absolute: {}",
                    p.display()
                ));
            }
            bundle_dir = Some(p);
        } else if s.starts_with('-') {
            return Err(format!("unknown flag `{s}`; {USAGE}"));
        } else {
            positionals.push(s);
        }
    }
    if positionals.len() != 2 {
        return Err(format!(
            "expected <config> and one new absolute output directory, got {} positional argument(s); {USAGE}",
            positionals.len()
        ));
    }
    let config = positionals.remove(0);
    let out_dir = PathBuf::from(positionals.remove(0));
    if !out_dir.is_absolute() {
        return Err(format!(
            "output directory must be absolute: {}",
            out_dir.display()
        ));
    }
    Ok((config, out_dir, bundle_dir))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (config, out_dir, bundle_dir) = parse_args()?;
    let published =
        publish_assembled_profile(&config, bundle_dir.as_deref(), &out_dir).map_err(|e| {
            format!(
                "profile `{config}` ({}) failed: {e}",
                published_label(bundle_dir.is_some())
            )
        })?;
    let bundle = &published.bundle;
    println!(
        "ASSEMBLED {} profile={} grammar_id={} source_hash={} domain_hash={} overlays={} modules={} files={} source={}",
        bundle.config,
        bundle.profile,
        bundle.grammar_id,
        bundle.source_hash,
        bundle.domain_map_hash,
        if bundle.overlays.is_empty() { "none".to_string() } else { bundle.overlays.join(",") },
        bundle.modules_digest,
        published.file_count,
        published.source.as_str()
    );
    Ok(())
}

fn published_label(is_external: bool) -> &'static str {
    if is_external {
        "external"
    } else {
        "fixture"
    }
}
