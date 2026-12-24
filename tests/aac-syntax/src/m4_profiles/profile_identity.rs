//! PLAN-1457: the independently buildable profile identity unit.
//!
//! Production of the `app.profile_identity` module and of `manifest.json`
//! used to live inside the assembler next to bundle reading, lock checking,
//! staging and reopening. It is now this one file: it takes the already
//! verified identity facts and renders both outputs from them.
//!
//! Minimal input: [`IdentityFacts`] (plain data, checked by
//! [`IdentityFacts::new`]) plus the five `(name, bytes, sha256)` rows of the
//! verified generated modules. Explicit output: [`IdentityFacts::source`]
//! (the Auto module text) and [`manifest_json`].
//!
//! Physical dependencies: `std` only. No `ace_*` crate, no `include_str!`,
//! no `crate::`/`super::` path, no file or environment access. The unit
//! compiles on its own (`rustc --crate-type lib` on this file); the assembly
//! facade in the parent module delegates here and keeps no second copy.
//! `scripts/aace-module-dependencies.py` refuses any other reference.
//!
//! Readers of the rendered module (each `pub fn` below, all zero-argument):
//! the M4 reopen and replay drivers (`tests/aac-syntax/tests/m4/*`,
//! `src/m4_generated_replay.rs`, `examples/m5-frontend-sdk.rs`) import
//! `app.profile_identity.*` from outside the closure. Nothing inside the
//! closure imports it. Error ownership: an invalid fact is refused here as
//! [`IdentityError`] naming the field; the facade reports it under the
//! profile it was assembling, and an unverifiable identity never reaches a
//! published directory.
//!
//! The rendered text is a locked format (PLAN-1427 / PLAN-1429): the comment
//! header, the function order and the literal spelling are compared
//! byte-for-byte by the tests, so changes need a lock decision, not an edit.

use std::fmt;

/// Number of generated modules an identity is stamped from.
pub const GENERATED_MODULE_COUNT: usize = 5;

/// The closure file the rendered source is published as.
pub const IDENTITY_MODULE_FILE: &str = "profile_identity.at";
/// The closure file the manifest is published as.
pub const MANIFEST_FILE: &str = "manifest.json";

/// Generator identity stamped into every identity module and manifest.
pub const AUTO_PARSER_COMMIT: &str = "c72274ca65aeb6cad5f6ffbe3a600597f8321b4b";
/// Repository path of the grammar the generated modules were produced from.
pub const GRAMMAR_PATH: &str = "grammars/auto-source.at";
/// SHA-256 of that grammar source at the locked commit.
pub const GRAMMAR_SOURCE_SHA256: &str =
    "f5d5b424d6fb98207410b9eab2d0864fd2b5ab8d7f977f0bfdef66fa1a55a988";
pub const CONTRACT_VERSION: u32 = 2;
pub const CODEC_VERSION: u32 = 6;
pub const INTERNAL_PAGE_ELEMS: u32 = 256;
pub const HOST_PAGE_ELEMS: u32 = 32768;
pub const MAX_SOURCE_BYTES: u32 = 524288;

const LOCKED_HEADER: &str =
    "// PLAN-1427 generated profile identity: stamped by assembly from the\n\
     // hash-verified five-module bundle (never edited by hand).\n";
const CUSTOM_HEADER: &str =
    "// PLAN-1429 custom generated bundle identity (stamped by assembly).\n";

/// Grammar counts of a configuration locked in the assembler. Only the
/// locked role has them; a custom bundle carries no independent count lock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GrammarCounts {
    pub n_tokens: u32,
    pub n_rules: u32,
    pub n_fields: u32,
    pub n_scan: u32,
    pub n_pratt: u32,
    pub start_rule: u32,
    pub n_domain_roles: u32,
    pub overlay_count: u32,
}

/// Which locked text shape is rendered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdentityShape {
    /// A repository-locked configuration: the full function set.
    Locked(GrammarCounts),
    /// An independently generated bundle (PLAN-1429): no count functions.
    Custom,
}

/// The verified identity facts of one assembled profile. Every field is an
/// input; nothing is looked up from a lock, a file or the environment here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdentityFacts {
    pub config: String,
    pub profile: String,
    /// Ordered overlay names; empty means no overlay.
    pub overlays: Vec<String>,
    pub generator: String,
    pub grammar_name: String,
    pub grammar_id: String,
    pub source_hash: String,
    pub domain_map_hash: String,
    pub contract_version: u32,
    pub codec_version: u32,
    /// Digest of the verified five generated modules (computed by the
    /// assembler, which owns the digest definition).
    pub modules_digest: String,
    pub shape: IdentityShape,
}

/// A fact that does not describe a publishable identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdentityError {
    pub field: &'static str,
    pub reason: String,
}

impl fmt::Display for IdentityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "profile identity field `{}`: {}",
            self.field, self.reason
        )
    }
}

fn is_hex64(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit())
}

impl IdentityFacts {
    /// Refuse facts that cannot be stamped. Refusal happens before any
    /// rendering or publishing, so an unverified identity has no output.
    pub fn new(
        config: &str,
        profile: &str,
        overlays: Vec<String>,
        generator: &str,
        grammar_name: &str,
        grammar_id: &str,
        source_hash: &str,
        domain_map_hash: &str,
        contract_version: u32,
        codec_version: u32,
        modules_digest: &str,
        shape: IdentityShape,
    ) -> Result<Self, IdentityError> {
        let bad = |field: &'static str, reason: &str| IdentityError {
            field,
            reason: reason.to_string(),
        };
        for (field, value) in [
            ("config", config),
            ("profile", profile),
            ("generator", generator),
            ("grammar_name", grammar_name),
        ] {
            if value.is_empty() {
                return Err(bad(field, "empty"));
            }
        }
        for (field, value) in [
            ("grammar_id", grammar_id),
            ("source_hash", source_hash),
            ("domain_map_hash", domain_map_hash),
            ("modules_digest", modules_digest),
        ] {
            if !is_hex64(value) {
                return Err(bad(field, "expected 64 hex digits"));
            }
        }
        if contract_version != CONTRACT_VERSION {
            return Err(bad(
                "contract_version",
                &format!("{contract_version} != locked {CONTRACT_VERSION}"),
            ));
        }
        if codec_version != CODEC_VERSION {
            return Err(bad(
                "codec_version",
                &format!("{codec_version} != locked {CODEC_VERSION}"),
            ));
        }
        for overlay in &overlays {
            if overlay.is_empty() || overlay.contains(',') {
                return Err(bad("overlays", "overlay name is empty or contains `,`"));
            }
        }
        if let IdentityShape::Locked(counts) = shape {
            if counts.overlay_count as usize != overlays.len() {
                return Err(bad(
                    "overlays",
                    &format!(
                        "{} overlay(s) but locked count {}",
                        overlays.len(),
                        counts.overlay_count
                    ),
                ));
            }
        }
        Ok(Self {
            config: config.to_string(),
            profile: profile.to_string(),
            overlays,
            generator: generator.to_string(),
            grammar_name: grammar_name.to_string(),
            grammar_id: grammar_id.to_string(),
            source_hash: source_hash.to_string(),
            domain_map_hash: domain_map_hash.to_string(),
            contract_version,
            codec_version,
            modules_digest: modules_digest.to_string(),
            shape,
        })
    }

    /// `overlay_list()` text: comma-joined names, empty when none.
    pub fn overlay_list(&self) -> String {
        self.overlays.join(",")
    }

    /// Function names of the rendered module, in render order. Readers and
    /// the dependency check compare against this list.
    pub fn function_names(&self) -> &'static [&'static str] {
        match self.shape {
            IdentityShape::Locked(_) => &[
                "config_name",
                "profile_name",
                "generator_commit",
                "generator_banner",
                "grammar_source_sha256",
                "grammar_name",
                "grammar_id",
                "source_hash",
                "domain_map_hash",
                "overlay_list",
                "modules_digest",
                "module_count",
                "contract_version",
                "codec_version",
                "internal_page_elems",
                "host_page_elems",
                "max_source_bytes",
                "n_tokens",
                "n_rules",
                "n_fields",
                "n_scan",
                "n_pratt",
                "start_rule",
                "n_domain_roles",
                "overlay_count",
            ],
            IdentityShape::Custom => &[
                "config_name",
                "profile_name",
                "generator_commit",
                "generator_banner",
                "grammar_source_sha256",
                "grammar_name",
                "grammar_id",
                "source_hash",
                "domain_map_hash",
                "overlay_list",
                "modules_digest",
                "module_count",
                "contract_version",
                "codec_version",
                "internal_page_elems",
                "host_page_elems",
                "max_source_bytes",
            ],
        }
    }

    /// Render the `app.profile_identity` module text.
    pub fn source(&self) -> String {
        fn line(out: &mut String, name: &str, ty: &str, value: &str) {
            out.push_str("pub fn ");
            out.push_str(name);
            out.push_str("() ");
            out.push_str(ty);
            out.push_str(" { return ");
            out.push_str(value);
            out.push_str(" }\n");
        }
        let lit = |value: &str| auto_lit(value);
        let mut out = String::new();
        out.push_str(match self.shape {
            IdentityShape::Locked(_) => LOCKED_HEADER,
            IdentityShape::Custom => CUSTOM_HEADER,
        });
        line(&mut out, "config_name", "Str", &lit(&self.config));
        line(&mut out, "profile_name", "Str", &lit(&self.profile));
        line(
            &mut out,
            "generator_commit",
            "Str",
            &lit(AUTO_PARSER_COMMIT),
        );
        line(&mut out, "generator_banner", "Str", &lit(&self.generator));
        line(
            &mut out,
            "grammar_source_sha256",
            "Str",
            &lit(GRAMMAR_SOURCE_SHA256),
        );
        line(&mut out, "grammar_name", "Str", &lit(&self.grammar_name));
        line(&mut out, "grammar_id", "Str", &lit(&self.grammar_id));
        line(&mut out, "source_hash", "Str", &lit(&self.source_hash));
        line(
            &mut out,
            "domain_map_hash",
            "Str",
            &lit(&self.domain_map_hash),
        );
        line(&mut out, "overlay_list", "Str", &lit(&self.overlay_list()));
        line(
            &mut out,
            "modules_digest",
            "Str",
            &lit(&self.modules_digest),
        );
        line(
            &mut out,
            "module_count",
            "int",
            &GENERATED_MODULE_COUNT.to_string(),
        );
        line(
            &mut out,
            "contract_version",
            "int",
            &self.contract_version.to_string(),
        );
        line(
            &mut out,
            "codec_version",
            "int",
            &self.codec_version.to_string(),
        );
        line(
            &mut out,
            "internal_page_elems",
            "int",
            &INTERNAL_PAGE_ELEMS.to_string(),
        );
        line(
            &mut out,
            "host_page_elems",
            "int",
            &HOST_PAGE_ELEMS.to_string(),
        );
        line(
            &mut out,
            "max_source_bytes",
            "int",
            &MAX_SOURCE_BYTES.to_string(),
        );
        if let IdentityShape::Locked(c) = self.shape {
            line(&mut out, "n_tokens", "int", &c.n_tokens.to_string());
            line(&mut out, "n_rules", "int", &c.n_rules.to_string());
            line(&mut out, "n_fields", "int", &c.n_fields.to_string());
            line(&mut out, "n_scan", "int", &c.n_scan.to_string());
            line(&mut out, "n_pratt", "int", &c.n_pratt.to_string());
            line(&mut out, "start_rule", "int", &c.start_rule.to_string());
            line(
                &mut out,
                "n_domain_roles",
                "int",
                &c.n_domain_roles.to_string(),
            );
            line(
                &mut out,
                "overlay_count",
                "int",
                &c.overlay_count.to_string(),
            );
        }
        out
    }
}

/// One verified generated module as listed in `manifest.json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestFile {
    pub name: String,
    pub bytes: usize,
    pub sha256: String,
}

/// `manifest.json` of the identity, for replay receipts. The rows are the
/// verified generated modules in the caller's order.
pub fn manifest_json(facts: &IdentityFacts, files: &[ManifestFile]) -> String {
    let mut rows = String::new();
    for (index, file) in files.iter().enumerate() {
        if index > 0 {
            rows.push_str(",\n");
        }
        rows.push_str(&format!(
            "    {{\"name\": \"{}\", \"bytes\": {}, \"sha256\": \"{}\"}}",
            file.name, file.bytes, file.sha256
        ));
    }
    format!(
        "{{\n  \"schema\": \"m4-aace-frontend-assembled/1\",\n  \"config\": \"{}\",\n  \"profile\": \"{}\",\n  \"overlays\": [{}],\n  \"generator\": \"{}\",\n  \"auto_parser_commit\": \"{}\",\n  \"grammar_path\": \"{}\",\n  \"grammar_source_sha256\": \"{}\",\n  \"grammar_name\": \"{}\",\n  \"grammar_id\": \"{}\",\n  \"source_hash\": \"{}\",\n  \"domain_map_hash\": \"{}\",\n  \"contract_version\": {},\n  \"codec_version\": {},\n  \"internal_page_elems\": {},\n  \"host_page_elems\": {},\n  \"max_source_bytes\": {},\n  \"modules_digest\": \"{}\",\n  \"files\": [\n{}\n  ]\n}}\n",
        facts.config,
        facts.profile,
        facts
            .overlays
            .iter()
            .map(|o| format!("\"{o}\""))
            .collect::<Vec<_>>()
            .join(", "),
        facts.generator,
        AUTO_PARSER_COMMIT,
        GRAMMAR_PATH,
        GRAMMAR_SOURCE_SHA256,
        facts.grammar_name,
        facts.grammar_id,
        facts.source_hash,
        facts.domain_map_hash,
        facts.contract_version,
        facts.codec_version,
        INTERNAL_PAGE_ELEMS,
        HOST_PAGE_ELEMS,
        MAX_SOURCE_BYTES,
        facts.modules_digest,
        rows
    )
}

/// Auto string literal for the identity values.
fn auto_lit(s: &str) -> String {
    let mut out = String::from("\"");
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const ZERO: GrammarCounts = GrammarCounts {
        n_tokens: 0,
        n_rules: 0,
        n_fields: 0,
        n_scan: 0,
        n_pratt: 0,
        start_rule: 0,
        n_domain_roles: 0,
        overlay_count: 0,
    };

    fn facts(shape: IdentityShape, overlays: Vec<String>) -> IdentityFacts {
        IdentityFacts::new(
            "aac",
            "aac",
            overlays,
            "auto-parser 0.1.0",
            "auto-source/aac",
            &"a".repeat(64),
            &"b".repeat(64),
            &"c".repeat(64),
            CONTRACT_VERSION,
            CODEC_VERSION,
            &"d".repeat(64),
            shape,
        )
        .expect("valid facts")
    }

    fn render(facts: &IdentityFacts) -> Vec<String> {
        facts
            .source()
            .lines()
            .filter(|line| line.starts_with("pub fn "))
            .map(|line| {
                line.strip_prefix("pub fn ")
                    .and_then(|r| r.strip_suffix(" }"))
                    .unwrap_or(line)
                    .to_string()
            })
            .collect()
    }

    #[test]
    fn locked_render_lists_every_function_in_order() {
        let facts = facts(IdentityShape::Locked(ZERO), Vec::new());
        let lines = render(&facts);
        let rendered: Vec<&str> = lines
            .iter()
            .map(|line| line.split('(').next().unwrap())
            .collect();
        assert_eq!(rendered, facts.function_names());
        assert_eq!(facts.function_names().len(), 25);
        assert!(facts.source().starts_with(
            "// PLAN-1427 generated profile identity: stamped by assembly from the\n\
             // hash-verified five-module bundle (never edited by hand).\n"
        ));
    }

    #[test]
    fn custom_render_has_no_count_functions() {
        let facts = facts(IdentityShape::Custom, Vec::new());
        let lines = render(&facts);
        let rendered: Vec<&str> = lines
            .iter()
            .map(|line| line.split('(').next().unwrap())
            .collect();
        assert_eq!(rendered, facts.function_names());
        assert_eq!(facts.function_names().len(), 17);
        assert!(facts.source().starts_with(CUSTOM_HEADER));
        assert!(!facts.source().contains("n_rules"));
    }

    #[test]
    fn counts_and_overlays_come_from_the_input() {
        let mut counts = ZERO;
        counts.n_rules = 485;
        counts.overlay_count = 1;
        let facts = facts(
            IdentityShape::Locked(counts),
            vec!["auto-file-mode".to_string()],
        );
        assert!(facts
            .source()
            .contains("pub fn n_rules() int { return 485 }\n"));
        assert!(facts
            .source()
            .contains("pub fn overlay_list() Str { return \"auto-file-mode\" }\n"));
        assert!(facts
            .source()
            .contains("pub fn overlay_count() int { return 1 }\n"));
    }

    #[test]
    fn literals_are_escaped() {
        assert_eq!(auto_lit("a\"b\\c\n\r\t"), "\"a\\\"b\\\\c\\n\\r\\t\"");
    }

    #[test]
    fn invalid_facts_are_refused_before_rendering() {
        let base = facts(IdentityShape::Locked(ZERO), Vec::new());
        let mut short = base.clone();
        short.grammar_id = "abc".to_string();
        assert_eq!(
            IdentityFacts::new(
                &short.config,
                &short.profile,
                short.overlays.clone(),
                &short.generator,
                &short.grammar_name,
                &short.grammar_id,
                &short.source_hash,
                &short.domain_map_hash,
                short.contract_version,
                short.codec_version,
                &short.modules_digest,
                short.shape,
            )
            .unwrap_err()
            .field,
            "grammar_id"
        );
        let mut empty = base.clone();
        empty.generator.clear();
        assert!(IdentityFacts::new(
            &empty.config,
            &empty.profile,
            empty.overlays.clone(),
            &empty.generator,
            &empty.grammar_name,
            &empty.grammar_id,
            &empty.source_hash,
            &empty.domain_map_hash,
            empty.contract_version,
            empty.codec_version,
            &empty.modules_digest,
            empty.shape,
        )
        .is_err());
        let mut mismatch = base.clone();
        mismatch.shape = IdentityShape::Locked(GrammarCounts {
            overlay_count: 2,
            ..ZERO
        });
        assert!(IdentityFacts::new(
            &mismatch.config,
            &mismatch.profile,
            vec!["one".to_string()],
            &mismatch.generator,
            &mismatch.grammar_name,
            &mismatch.grammar_id,
            &mismatch.source_hash,
            &mismatch.domain_map_hash,
            mismatch.contract_version,
            mismatch.codec_version,
            &mismatch.modules_digest,
            mismatch.shape,
        )
        .is_err());
        let mut drift = base;
        drift.codec_version += 1;
        assert!(IdentityFacts::new(
            &drift.config,
            &drift.profile,
            drift.overlays,
            &drift.generator,
            &drift.grammar_name,
            &drift.grammar_id,
            &drift.source_hash,
            &drift.domain_map_hash,
            drift.contract_version,
            drift.codec_version,
            &drift.modules_digest,
            drift.shape,
        )
        .is_err());
        assert_eq!(
            IdentityError {
                field: "config",
                reason: "empty".to_string()
            }
            .to_string(),
            "profile identity field `config`: empty"
        );
    }

    #[test]
    fn manifest_lists_the_rows_in_the_given_order() {
        let facts = facts(IdentityShape::Locked(ZERO), Vec::new());
        let files = [
            ManifestFile {
                name: "b.at".to_string(),
                bytes: 2,
                sha256: "x".to_string(),
            },
            ManifestFile {
                name: "a.at".to_string(),
                bytes: 1,
                sha256: "y".to_string(),
            },
        ];
        let text = manifest_json(&facts, &files);
        assert!(text.starts_with("{\n  \"schema\": \"m4-aace-frontend-assembled/1\",\n"));
        assert!(
            text.contains("\"b.at\", \"bytes\": 2, \"sha256\": \"x\"},\n    {\"name\": \"a.at\"")
        );
        assert!(
            text.contains("\"auto_parser_commit\": \"c72274ca65aeb6cad5f6ffbe3a600597f8321b4b\"")
        );
        assert!(text.ends_with("]\n}\n"));
    }
}
