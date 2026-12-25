//! PLAN-1427: multi-profile generated AACE frontend assembly.
//!
//! The caller-locked expectation for every required configuration is frozen
//! here: generator banner, grammar source digest, profile, ordered overlays,
//! role-mapping (domain) digest, GrammarId, contract, codec, page widths and
//! the exact five-file manifest (name, bytes, SHA-256).
//!
//! Assembly validates the actual five generated modules against that
//! independent expectation BEFORE any compile: missing file, wrong
//! generation, duplicate/extra file, per-file byte drift, inconsistent
//! banners, swapped modules or a self-declared replacement manifest are all
//! refused with a named error. Only verified bytes enter the closure, and
//! the verified actual identity is stamped into the `app.profile_identity`
//! module readable from Auto and from test drivers.
//!
//! Zero handwritten `syntax_*.at` or `source_ast.at` modules enter the
//! profile closure. Nothing is flattened, re-generated or hand-edited.

use ace_core::runtime_contract::sha256_hex;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

pub const AACE_FRONTEND_FILES: [&str; 5] = [
    "aace_frontend_rt.at",
    "aace_gen_kinds.at",
    "aace_gen_lexer.at",
    "aace_gen_parser.at",
    "aace_gen_ast.at",
];

/// PLAN-1438: exact nine-module closure emitted by assembly alongside `manifest.json`.
pub const ASSEMBLED_CLOSURE_FILES: [&str; 9] = [
    "paged.at",
    "aace_frontend_rt.at",
    "aace_gen_kinds.at",
    "aace_gen_lexer.at",
    "aace_gen_parser.at",
    "aace_gen_ast.at",
    "profile_identity.at",
    "semantic_frontend.at",
    "semantic_tree.at",
];

pub const ASSEMBLED_MANIFEST_FILE: &str = "manifest.json";

static STAGING_SEQ: AtomicU64 = AtomicU64::new(0);

pub const AUTO_PARSER_COMMIT: &str = "c72274ca65aeb6cad5f6ffbe3a600597f8321b4b";
pub const GRAMMAR_PATH: &str = "grammars/auto-source.at";
pub const GRAMMAR_SOURCE_SHA256: &str =
    "f5d5b424d6fb98207410b9eab2d0864fd2b5ab8d7f977f0bfdef66fa1a55a988";
pub const CONTRACT_VERSION: u32 = 2;
pub const CODEC_VERSION: u32 = 6;
pub const INTERNAL_PAGE_ELEMS: u32 = 256;
pub const HOST_PAGE_ELEMS: u32 = 32768;
pub const MAX_SOURCE_BYTES: u32 = 524288;

pub struct LockedModule {
    pub name: &'static str,
    pub bytes: usize,
    pub sha256: &'static str,
}

pub struct LockedProfile {
    pub config: &'static str,
    pub profile: &'static str,
    pub overlays: &'static [&'static str],
    pub generator: &'static str,
    pub grammar_name: &'static str,
    pub grammar_id: &'static str,
    pub source_hash: &'static str,
    pub domain_map_hash: &'static str,
    pub n_tokens: u32,
    pub n_rules: u32,
    pub n_fields: u32,
    pub n_scan: u32,
    pub n_pratt: u32,
    pub start_rule: u32,
    pub n_domain_roles: u32,
    pub overlay_count: u32,
    pub files: &'static [LockedModule],
}

const SCALAR_FILES: &[LockedModule] = &[
    LockedModule {
        name: "aace_frontend_rt.at",
        bytes: 38815,
        sha256: "4d88ea95e16852bccf312ee92ff4da90ea2a9653fcbe20efe936f348024d7b1b",
    },
    LockedModule {
        name: "aace_gen_kinds.at",
        bytes: 42717,
        sha256: "a503abecf670af1af9facc33eaa4791a7396dbf967cc7ddc90af8b76b4f089b7",
    },
    LockedModule {
        name: "aace_gen_lexer.at",
        bytes: 79549,
        sha256: "c4eefe0a8a8a35ed1216b014a33e28258c6d82689828aad62ba199817db528bc",
    },
    LockedModule {
        name: "aace_gen_parser.at",
        bytes: 86400,
        sha256: "962f7e4435b42489bbf2793b138c622fc584de69fe53b319f76cf926103ee029",
    },
    LockedModule {
        name: "aace_gen_ast.at",
        bytes: 50548,
        sha256: "8c055cd1f1fbecd9b12d021ad24885d88618113c9cf34d69673c2422aafdda59",
    },
];
const AUTO_FILES: &[LockedModule] = &[
    LockedModule {
        name: "aace_frontend_rt.at",
        bytes: 38838,
        sha256: "9f33dfa08c283c6e5e61abe62d3a0ac5760474b7d9caa36c3fc3857340dfe86a",
    },
    LockedModule {
        name: "aace_gen_kinds.at",
        bytes: 160362,
        sha256: "863eff682769ef1b19b3f1316b4116efd8c52bb824e97b377c0a05840083d167",
    },
    LockedModule {
        name: "aace_gen_lexer.at",
        bytes: 85361,
        sha256: "d9839f85fb73698c6de9c4d0c2b464364b148593d49180682ee85eb1786af9bf",
    },
    LockedModule {
        name: "aace_gen_parser.at",
        bytes: 258997,
        sha256: "a11c65a877f99bbe8b558d66131dc7b12da27139e7beea462b0cb03976401101",
    },
    LockedModule {
        name: "aace_gen_ast.at",
        bytes: 50571,
        sha256: "f955eee8a7e3265ee9c95383718327c667e925e31d557d93687ebc5904f864a0",
    },
];
const AUTO_PLAIN_FILES: &[LockedModule] = &[
    LockedModule {
        name: "aace_frontend_rt.at",
        bytes: 38813,
        sha256: "02183e4142fa54278c5cca2376ddc026a656d35abcfb4c86ea1bd44ee6ee89f9",
    },
    LockedModule {
        name: "aace_gen_kinds.at",
        bytes: 155696,
        sha256: "92ed7bde16ed92150f034bf41e4fe9431fe4f06dd7055e3313b26689895f9f0f",
    },
    LockedModule {
        name: "aace_gen_lexer.at",
        bytes: 85336,
        sha256: "896d98186e628ee503152fb2a359d8027f651d56b73c4531f16ee25f5f3f9a3d",
    },
    LockedModule {
        name: "aace_gen_parser.at",
        bytes: 256756,
        sha256: "85f38eb1d75a602829661f679fc8d5ea208d81806e6da440004146230467e36c",
    },
    LockedModule {
        name: "aace_gen_ast.at",
        bytes: 50546,
        sha256: "1d50c38d0f38e1ac1f682638305741947232f19821f3f5bbec63d9042de03ef0",
    },
];
const AAC_FILES: &[LockedModule] = &[
    LockedModule {
        name: "aace_frontend_rt.at",
        bytes: 38812,
        sha256: "91d374f65298bae8245b11ef192845b01e356a22c69226f129740da37671ee0f",
    },
    LockedModule {
        name: "aace_gen_kinds.at",
        bytes: 251736,
        sha256: "338a74395e3000f6eee0163e22e386227d589bdbfad1bb1e38a868397f5babbb",
    },
    LockedModule {
        name: "aace_gen_lexer.at",
        bytes: 87253,
        sha256: "9f57d81fc8443a52486456a1ba57c7196e814db062b62ff6bd074cd1e986ef8c",
    },
    LockedModule {
        name: "aace_gen_parser.at",
        bytes: 472390,
        sha256: "aea2a00f1532079d80fa5b1f06bd9bce80d638675eab318b3fe72c492bb9a971",
    },
    LockedModule {
        name: "aace_gen_ast.at",
        bytes: 50545,
        sha256: "572d4ed8e13da2c1193b904cfc48628ab4b24c4f44f8ce939d9e6fb56a1fb396",
    },
];
const CONFIG_FILES: &[LockedModule] = &[
    LockedModule {
        name: "aace_frontend_rt.at",
        bytes: 38843,
        sha256: "5491f93b2aa482826022846e0d2c136166c8e34cad336a73e5f9e63a890ec74d",
    },
    LockedModule {
        name: "aace_gen_kinds.at",
        bytes: 66938,
        sha256: "a6859c5e4c7969e1ce467acb24160474240411e75afdfe02058b8fce7abe06af",
    },
    LockedModule {
        name: "aace_gen_lexer.at",
        bytes: 79976,
        sha256: "64c76f92a98c862ad497178f33c7926ae17334980e5fe4c472fcd9060deb3709",
    },
    LockedModule {
        name: "aace_gen_parser.at",
        bytes: 119955,
        sha256: "025a6a67e8487435eb7649aa70d33d3101fdfa87f8032da8c29c72c12f1a55ce",
    },
    LockedModule {
        name: "aace_gen_ast.at",
        bytes: 50576,
        sha256: "bbac959bfe28576acf1ab1d75f7b2e00c3b311c27603c408a53db592c28fbe79",
    },
];
const AGE_H0_FILES: &[LockedModule] = &[
    LockedModule {
        name: "aace_frontend_rt.at",
        bytes: 38828,
        sha256: "e9be5349a32a9755a7595774b342d0c2d374a4818fe6ae606cc51e77ec136686",
    },
    LockedModule {
        name: "aace_gen_kinds.at",
        bytes: 51687,
        sha256: "16f785cb723650369bae9a475c329b2090865f3db1a4dd83d09aa04a1a43d41d",
    },
    LockedModule {
        name: "aace_gen_lexer.at",
        bytes: 79562,
        sha256: "0d7f08042b30b1f82269736ca4352fb5e6d954a37731c4da1b1cbfba602f7cf0",
    },
    LockedModule {
        name: "aace_gen_parser.at",
        bytes: 101107,
        sha256: "86ee75c102bc0f42349019de5c78efcebc38491ae885667fc4128a5bfc3079c8",
    },
    LockedModule {
        name: "aace_gen_ast.at",
        bytes: 50561,
        sha256: "2640229f2f39421ab00ed5ce3bf0da4729f331c5635ef4ac979754e8ffbe46de",
    },
];
const AGE_COMPONENT_FILES: &[LockedModule] = &[
    LockedModule {
        name: "aace_frontend_rt.at",
        bytes: 38853,
        sha256: "a195e23bf0a8960a84f57ed7e9948e3de718e2f3d79fbcb25d942cdb2b9c87c0",
    },
    LockedModule {
        name: "aace_gen_kinds.at",
        bytes: 134865,
        sha256: "bc517b78c90afc92d1bc6231ed26acee5b3b7e7348e1b2b9ee12c4c17dd5d7bb",
    },
    LockedModule {
        name: "aace_gen_lexer.at",
        bytes: 80385,
        sha256: "d0dd44cbd3ce7e5a1e1551b82633ec7bde4c0a1b525ea5b1e1b1386c42633a0a",
    },
    LockedModule {
        name: "aace_gen_parser.at",
        bytes: 235734,
        sha256: "3621d327a581f148ee051ea790d36b8651d6605fb8d3626cde4e4a898c1c841e",
    },
    LockedModule {
        name: "aace_gen_ast.at",
        bytes: 50586,
        sha256: "461d119e6cf081d720d928024a58ff30a99c42840838b1115812eac69fe47ab4",
    },
];
const AGE_PACKAGE_FILES: &[LockedModule] = &[
    LockedModule {
        name: "aace_frontend_rt.at",
        bytes: 38851,
        sha256: "b63a8f9cedc2fc03c161368a9584ea18d0f22181bd7bc50a34fa9c8f10f84721",
    },
    LockedModule {
        name: "aace_gen_kinds.at",
        bytes: 187338,
        sha256: "e2a2da839ac2dc22bc098c8ab886ebe544e299eddafe73a2aec60f6907434bd0",
    },
    LockedModule {
        name: "aace_gen_lexer.at",
        bytes: 82742,
        sha256: "4add17f8f9435a3cd5c532ac1fe8d7da69426eb7659d91fda5a252330f460e59",
    },
    LockedModule {
        name: "aace_gen_parser.at",
        bytes: 289149,
        sha256: "ebb145dd4a2ac2cc624e2111217a71dd12ec50632de49f6e1631aca9bb3f3fe2",
    },
    LockedModule {
        name: "aace_gen_ast.at",
        bytes: 50584,
        sha256: "7859b4d5f5586762efbe4eab38a3f0aaba7694d3a8ced59e0e2611db01dfdcf8",
    },
];

pub const M4_LOCKED_PROFILES: [LockedProfile; 8] = [
    LockedProfile {
        config: "scalar",
        profile: "scalar",
        overlays: &[],
        generator: "auto-parser 0.1.0",
        grammar_name: "auto-source/scalar",
        grammar_id: "c6105d6196fe36b4b8e7113bfedfb5a24858ddb9376787f3bc62d935dfaa00c4",
        source_hash: "b6e489cc603b196cc961dea18e52f4b5d66254330de72a5289e54e43d68fd069",
        domain_map_hash: "74fddb96231c3a883efb69e030dfac6efbbf313aa8d5e24a5eb02fc0014f73fb",
        n_tokens: 95,
        n_rules: 40,
        n_fields: 17,
        n_scan: 95,
        n_pratt: 1,
        start_rule: 0,
        n_domain_roles: 0,
        overlay_count: 0,
        files: SCALAR_FILES,
    },
    LockedProfile {
        config: "auto",
        profile: "auto",
        overlays: &["auto-file-mode"],
        generator: "auto-parser 0.1.0",
        grammar_name: "auto-source/auto+auto-file-mode",
        grammar_id: "f4c22ff542915db2c71e2da1ac938f602d318a338abead45ab8a05b86b97b5e6",
        source_hash: "7d7d2de1940858e006ee9268738c1245987c5819cfe114e4f37bbdab1be41e25",
        domain_map_hash: "bcaa81046d5553438e94b0733b56d4c2f220d8ec7d12034e7766ccae74f7f1c3",
        n_tokens: 119,
        n_rules: 266,
        n_fields: 134,
        n_scan: 119,
        n_pratt: 3,
        start_rule: 0,
        n_domain_roles: 3,
        overlay_count: 1,
        files: AUTO_FILES,
    },
    LockedProfile {
        config: "auto-plain",
        profile: "auto",
        overlays: &[],
        generator: "auto-parser 0.1.0",
        grammar_name: "auto-source/auto",
        grammar_id: "edab9c303a9c6c78e46345bcaef6dd5e16516749b3017ce931360070988e3bab",
        source_hash: "e731fb700d249e68f98296575b8abad0bd09b263bb13cc763a3c90f0072aa80b",
        domain_map_hash: "bcaa81046d5553438e94b0733b56d4c2f220d8ec7d12034e7766ccae74f7f1c3",
        n_tokens: 119,
        n_rules: 263,
        n_fields: 134,
        n_scan: 119,
        n_pratt: 3,
        start_rule: 0,
        n_domain_roles: 3,
        overlay_count: 0,
        files: AUTO_PLAIN_FILES,
    },
    LockedProfile {
        config: "aac",
        profile: "aac",
        overlays: &[],
        generator: "auto-parser 0.1.0",
        grammar_name: "auto-source/aac",
        grammar_id: "63e783c054cfc519564587354801cc297f32a3656bbeb301c45070849769ca8f",
        source_hash: "2bce6a20c3999195e3c16af52f6e2c59ed3cda8bee840634764c9b4ab2915a72",
        domain_map_hash: "e66c6a1ea648ccd272eed7c04dce20b1b1197cba9a3556d7d2c0972b64007766",
        n_tokens: 125,
        n_rules: 485,
        n_fields: 182,
        n_scan: 125,
        n_pratt: 6,
        start_rule: 0,
        n_domain_roles: 11,
        overlay_count: 0,
        files: AAC_FILES,
    },
    LockedProfile {
        config: "config-document",
        profile: "config-document",
        overlays: &["auto-config"],
        generator: "auto-parser 0.1.0",
        grammar_name: "auto-source/config-document+auto-config",
        grammar_id: "130f7519724d77c03e26d759a74c43c163993b5a13209752c9b50b86a0ed02cd",
        source_hash: "c52ce5c314e89653cfdfdc5995e9b75ee32ee263ffece18065c6cbd11ffffa69",
        domain_map_hash: "a9e57b94e18b54b84b1860c06aaf8f683465d4883050efe04e6ccb4ea9d7c3f9",
        n_tokens: 97,
        n_rules: 94,
        n_fields: 37,
        n_scan: 97,
        n_pratt: 2,
        start_rule: 0,
        n_domain_roles: 9,
        overlay_count: 1,
        files: CONFIG_FILES,
    },
    LockedProfile {
        config: "age-h0",
        profile: "age-h0",
        overlays: &["auto-age"],
        generator: "auto-parser 0.1.0",
        grammar_name: "auto-source/age-h0+auto-age",
        grammar_id: "15b9c30ebc84dbdd495912b9388cac6d4376d358ed83360e5886b1ccb9f604c8",
        source_hash: "f9043844002dd5471015a785e3bebd6483a448cb3e9c703c7d52bd9c02150200",
        domain_map_hash: "819c511e8add1b9982cf8d1e460711adb3f68b0595d96ab04fbf8e79c4735304",
        n_tokens: 95,
        n_rules: 62,
        n_fields: 29,
        n_scan: 95,
        n_pratt: 2,
        start_rule: 0,
        n_domain_roles: 4,
        overlay_count: 1,
        files: AGE_H0_FILES,
    },
    LockedProfile {
        config: "age-component",
        profile: "age-component",
        overlays: &["auto-ui-component"],
        generator: "auto-parser 0.1.0",
        grammar_name: "auto-source/age-component+auto-ui-component",
        grammar_id: "e7c37b715a4950595266612d94f0ba0f442004a1f8c7a388587fd7ef58cc38c7",
        source_hash: "a5b594c2ebfd8d5bc1995a892d40a8660bee365a10de8b783f1db69061ee8657",
        domain_map_hash: "cbf77b6dd8bd66156c4530c4e2f45d742f5c7ee31b10110faf03d0e9dfbf7e0c",
        n_tokens: 99,
        n_rules: 235,
        n_fields: 88,
        n_scan: 99,
        n_pratt: 2,
        start_rule: 0,
        n_domain_roles: 10,
        overlay_count: 1,
        files: AGE_COMPONENT_FILES,
    },
    LockedProfile {
        config: "age-package",
        profile: "age-package",
        overlays: &["auto-ui-component"],
        generator: "auto-parser 0.1.0",
        grammar_name: "auto-source/age-package+auto-ui-component",
        grammar_id: "1a2e1a2b4fff6232cd67b340a7589366fdd715b562c8cddaa233c5ed3ffcb8b0",
        source_hash: "eb1ace3e0b5409b2b47945ffe32861bfdea4383861794347bcbba66029a2a23d",
        domain_map_hash: "93fa82874025464203ee5afd5ff4fe66f202cdf42aea48b3e8993f66645dc6ce",
        n_tokens: 106,
        n_rules: 321,
        n_fields: 122,
        n_scan: 106,
        n_pratt: 2,
        start_rule: 0,
        n_domain_roles: 12,
        overlay_count: 1,
        files: AGE_PACKAGE_FILES,
    },
];

pub fn locked_profile(config: &str) -> Option<&'static LockedProfile> {
    M4_LOCKED_PROFILES.iter().find(|p| p.config == config)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedBundle {
    pub config: String,
    pub profile: String,
    pub overlays: Vec<String>,
    pub generator: String,
    pub grammar_name: String,
    pub grammar_id: String,
    pub source_hash: String,
    pub domain_map_hash: String,
    pub contract_version: u32,
    pub codec_version: u32,
    pub modules_digest: String,
    pub files: Vec<(String, String)>,
}

fn sha256_file_bytes(bytes: &[u8]) -> String {
    sha256_hex(bytes)
}

pub fn modules_digest(files: &[(String, String)]) -> String {
    let mut ordered: Vec<&(String, String)> = files.iter().collect();
    ordered.sort_by(|a, b| a.0.cmp(&b.0));
    let mut buf: Vec<u8> = Vec::new();
    for (name, src) in ordered {
        buf.extend_from_slice(name.as_bytes());
        buf.push(0);
        buf.extend_from_slice(&(src.len() as u64).to_le_bytes());
        buf.push(0);
        buf.extend_from_slice(src.as_bytes());
        buf.push(0);
    }
    sha256_file_bytes(&buf)
}

struct Banner {
    generator: String,
    file_name: String,
    contract_version: u32,
    grammar_name: String,
    codec_version: u32,
    grammar_id: String,
    overlays: String,
    domain_map_hash: String,
    source_hash: String,
}

fn parse_banner(src: &str) -> Result<Banner, String> {
    let mut lines = src.lines();
    let l0 = lines.next().ok_or("empty generated file")?;
    let l1 = lines.next().ok_or("missing banner line 1")?;
    let l2 = lines.next().ok_or("missing banner line 2")?;
    let gen = l0
        .strip_prefix("// @generated by ")
        .and_then(|r| r.strip_suffix(" --target aace-frontend"))
        .ok_or_else(|| format!("bad generator banner: {l0}"))?;
    let f1 = l1.strip_prefix("// ").ok_or("bad banner line 1")?;
    let mut file_name = None;
    let mut contract_version = None;
    let mut grammar_name = None;
    let mut codec_version = None;
    for part in f1.split_whitespace() {
        let Some((k, v)) = part.split_once('=') else {
            if let Some(rest) = part.strip_prefix("file=") {
                file_name = Some(rest.to_string());
            }
            continue;
        };
        match k {
            "file" => file_name = Some(v.to_string()),
            "contract" => {
                contract_version = v
                    .strip_prefix("aace-frontend/v")
                    .and_then(|n| n.parse::<u32>().ok());
            }
            "grammar" => grammar_name = Some(v.to_string()),
            "codec" => {
                codec_version = v.strip_prefix('v').and_then(|n| n.parse::<u32>().ok());
            }
            _ => {}
        }
    }
    let f2 = l2.strip_prefix("// ").ok_or("bad banner line 2")?;
    let mut grammar_id = None;
    let mut overlays = None;
    let mut domain_map_hash = None;
    let mut source_hash = None;
    for part in f2.split_whitespace() {
        if let Some((k, v)) = part.split_once('=') {
            match k {
                "grammar_id" => grammar_id = Some(v.to_string()),
                "overlays" => {
                    overlays = Some(v.trim_start_matches('[').trim_end_matches(']').to_string())
                }
                "domain_hash" => domain_map_hash = Some(v.to_string()),
                "source_hash" => source_hash = Some(v.to_string()),
                _ => {}
            }
        }
    }
    Ok(Banner {
        generator: gen.to_string(),
        file_name: file_name.ok_or("banner missing file name")?,
        contract_version: contract_version.ok_or("banner missing contract version")?,
        grammar_name: grammar_name.ok_or("banner missing grammar name")?,
        codec_version: codec_version.ok_or("banner missing codec version")?,
        grammar_id: grammar_id.ok_or("banner missing grammar_id")?,
        overlays: overlays.ok_or("banner missing overlays")?,
        domain_map_hash: domain_map_hash.ok_or("banner missing domain_hash")?,
        source_hash: source_hash.ok_or("banner missing source_hash")?,
    })
}

fn extract_kinds_int(src: &str, name: &str) -> Result<u32, String> {
    let needle = format!("pub fn {name}() int {{ return ");
    for line in src.lines() {
        if let Some(rest) = line.strip_prefix(&needle) {
            if let Some(num) = rest.strip_suffix(" }") {
                return num
                    .parse::<u32>()
                    .map_err(|e| format!("bad lock value for {name}: {e}"));
            }
        }
    }
    Err(format!("generated kinds missing lock function `{name}`"))
}

fn extract_kinds_str(src: &str, name: &str) -> Result<String, String> {
    let needle = format!("pub fn {name}() Str {{ return \"");
    for line in src.lines() {
        if let Some(rest) = line.strip_prefix(&needle) {
            if let Some(val) = rest.strip_suffix("\" }") {
                return Ok(val.to_string());
            }
        }
    }
    Err(format!("generated kinds missing lock function `{name}`"))
}

/// Validate an actual five-module bundle for `config` against the frozen
/// independent expectation. Rejects missing/extra/duplicate/drifted files,
/// wrong generator, wrong profile/overlay order/domain digest/grammar id,
/// contract/codec drift and count drift BEFORE any compile.
pub fn validate_profile_files(
    config: &str,
    files: &[(String, String)],
) -> Result<ValidatedBundle, String> {
    let locked = locked_profile(config).ok_or_else(|| {
        format!(
            "unknown profile config `{config}` (expected one of {})",
            M4_LOCKED_PROFILES
                .iter()
                .map(|p| p.config)
                .collect::<Vec<_>>()
                .join(", ")
        )
    })?;
    // Exact five-file set, no duplicates or extras.
    if files.len() != AACE_FRONTEND_FILES.len() {
        return Err(format!(
            "profile `{config}` requires exactly 5 generated modules, got {}: {:?}",
            files.len(),
            files.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>()
        ));
    }
    for name in AACE_FRONTEND_FILES {
        let count = files.iter().filter(|(n, _)| n == name).count();
        if count != 1 {
            return Err(format!(
                "profile `{config}` module `{name}` must appear exactly once, found {count}"
            ));
        }
    }
    for (name, _) in files {
        if !AACE_FRONTEND_FILES.contains(&name.as_str()) {
            return Err(format!("profile `{config}` unexpected module `{name}`"));
        }
    }
    // Per-file line endings, bytes and SHA-256 against the locked manifest.
    for expected in locked.files {
        let (_, src) = files
            .iter()
            .find(|(n, _)| n == expected.name)
            .ok_or_else(|| format!("missing locked module `{}`", expected.name))?;
        if src.as_bytes().contains(&b'\r') {
            return Err(format!(
                "profile `{config}` module `{}` CRLF byte drift: expected LF-only ({} bytes, got {})",
                expected.name,
                expected.bytes,
                src.len()
            ));
        }
        if src.len() != expected.bytes {
            return Err(format!(
                "profile `{config}` module `{}` byte drift: expected {} bytes, got {}",
                expected.name,
                expected.bytes,
                src.len()
            ));
        }
        let actual_sha = sha256_file_bytes(src.as_bytes());
        if actual_sha != expected.sha256 {
            return Err(format!(
                "profile `{config}` module `{}` SHA-256 drift: expected {}, got {}",
                expected.name, expected.sha256, actual_sha
            ));
        }
    }
    // Banners must be coherent across all five modules and match the lock.
    let expected_overlays = if locked.overlays.is_empty() {
        "none".to_string()
    } else {
        locked.overlays.join(",")
    };
    let mut validated_files = Vec::with_capacity(5);
    for name in AACE_FRONTEND_FILES {
        let (_, src) = files
            .iter()
            .find(|(n, _)| n == name)
            .expect("checked above");
        let b =
            parse_banner(src).map_err(|e| format!("profile `{config}` module `{name}`: {e}"))?;
        if b.file_name != name {
            return Err(format!(
                "profile `{config}` module `{name}` self-declares file `{}` (swapped/replaced module)",
                b.file_name
            ));
        }
        if b.generator != locked.generator {
            return Err(format!(
                "profile `{config}` module `{name}` wrong generator `{}` (expected `{}`)",
                b.generator, locked.generator
            ));
        }
        if b.contract_version != CONTRACT_VERSION {
            return Err(format!(
                "profile `{config}` module `{name}` contract v{} != locked v{}",
                b.contract_version, CONTRACT_VERSION
            ));
        }
        if b.codec_version != CODEC_VERSION {
            return Err(format!(
                "profile `{config}` module `{name}` codec v{} != locked v{}",
                b.codec_version, CODEC_VERSION
            ));
        }
        if b.grammar_name != locked.grammar_name {
            return Err(format!(
                "profile `{config}` module `{name}` grammar `{}` != locked `{}`",
                b.grammar_name, locked.grammar_name
            ));
        }
        if b.grammar_id != locked.grammar_id {
            return Err(format!(
                "profile `{config}` module `{name}` GrammarId mismatch: got {}, expected {}",
                b.grammar_id, locked.grammar_id
            ));
        }
        if b.overlays != expected_overlays {
            return Err(format!(
                "profile `{config}` module `{name}` overlay order/list `{}` != locked `{}`",
                b.overlays, expected_overlays
            ));
        }
        if b.domain_map_hash != locked.domain_map_hash {
            return Err(format!(
                "profile `{config}` module `{name}` role-mapping digest mismatch: got {}, expected {}",
                b.domain_map_hash, locked.domain_map_hash
            ));
        }
        if b.source_hash != locked.source_hash {
            return Err(format!(
                "profile `{config}` module `{name}` source hash mismatch: got {}, expected {}",
                b.source_hash, locked.source_hash
            ));
        }
        validated_files.push((name.to_string(), src.clone()));
    }
    // The kinds module must expose the locked grammar/count/domain values.
    let kinds = files
        .iter()
        .find(|(n, _)| n == "aace_gen_kinds.at")
        .map(|(_, s)| s.as_str())
        .unwrap();
    let checks: [(&str, u32); 8] = [
        ("n_tokens", locked.n_tokens),
        ("n_rules", locked.n_rules),
        ("n_fields", locked.n_fields),
        ("n_scan", locked.n_scan),
        ("n_pratt", locked.n_pratt),
        ("start_rule", locked.start_rule),
        ("n_domain_roles", locked.n_domain_roles),
        ("overlay_count", locked.overlay_count),
    ];
    for (name, expected) in checks {
        let actual = extract_kinds_int(kinds, name)?;
        if actual != expected {
            return Err(format!(
                "profile `{config}` kinds `{name}` = {actual} != locked {expected}"
            ));
        }
    }
    let gname = extract_kinds_str(kinds, "grammar_name")?;
    if gname != locked.grammar_name {
        return Err(format!(
            "profile `{config}` kinds grammar_name `{gname}` != locked `{}`",
            locked.grammar_name
        ));
    }
    let dm = extract_kinds_str(kinds, "domain_map_hash")?;
    if dm != locked.domain_map_hash {
        return Err(format!(
            "profile `{config}` kinds domain_map_hash `{dm}` != locked `{}`",
            locked.domain_map_hash
        ));
    }
    // Generator grammar source binding: repository grammar must hash to the lock.
    let grammar_src = include_str!("../../../grammars/auto-source.at");
    let grammar_sha = sha256_file_bytes(grammar_src.as_bytes());
    if grammar_sha != GRAMMAR_SOURCE_SHA256 {
        return Err(format!(
            "repository grammar source drifted: {grammar_sha} != locked {GRAMMAR_SOURCE_SHA256}"
        ));
    }
    Ok(ValidatedBundle {
        config: config.to_string(),
        profile: locked.profile.to_string(),
        overlays: locked.overlays.iter().map(|s| s.to_string()).collect(),
        generator: locked.generator.to_string(),
        grammar_name: locked.grammar_name.to_string(),
        grammar_id: locked.grammar_id.to_string(),
        source_hash: locked.source_hash.to_string(),
        domain_map_hash: locked.domain_map_hash.to_string(),
        contract_version: CONTRACT_VERSION,
        codec_version: CODEC_VERSION,
        modules_digest: modules_digest(&validated_files),
        files: validated_files,
    })
}

/// Read a generated bundle directory from disk (only the five fixed names).
pub fn read_bundle_dir(dir: &std::path::Path) -> Result<Vec<(String, String)>, String> {
    let mut files = Vec::with_capacity(5);
    for name in AACE_FRONTEND_FILES {
        let path = dir.join(name);
        let raw = std::fs::read(&path)
            .map_err(|e| format!("read generated module {}: {e}", path.display()))?;
        let src = String::from_utf8(raw)
            .map_err(|e| format!("generated module {} is not UTF-8: {e}", path.display()))?;
        files.push((name.to_string(), src));
    }
    Ok(files)
}

/// Load and validate the locked fixture bundle for `config`.
pub fn fixture_profile_files(config: &str) -> Result<Vec<(String, String)>, String> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/aace-frontend")
        .join(config);
    let files = read_bundle_dir(&dir)?;
    validate_profile_files(config, &files)?;
    Ok(files)
}

/// PLAN-1438: read an external five-module directory strictly.
/// Rejects relative paths, missing directories, symlinks, subdirectories,
/// non-regular files, missing required modules, and any extra entry
/// (including an embedded `manifest.json`). Never falls back to repo fixtures.
pub fn read_external_bundle_dir(dir: &Path) -> Result<Vec<(String, String)>, String> {
    if !dir.is_absolute() {
        return Err(format!(
            "external bundle dir must be absolute: {}",
            dir.display()
        ));
    }
    let meta = std::fs::symlink_metadata(dir).map_err(|e| {
        format!(
            "external bundle dir missing or inaccessible {}: {e}",
            dir.display()
        )
    })?;
    if meta.file_type().is_symlink() {
        return Err(format!(
            "external bundle dir must not be a symlink: {}",
            dir.display()
        ));
    }
    if !meta.file_type().is_dir() {
        return Err(format!(
            "external bundle path is not a directory: {}",
            dir.display()
        ));
    }
    let mut found: Vec<(String, String)> = Vec::with_capacity(AACE_FRONTEND_FILES.len());
    let entries = std::fs::read_dir(dir)
        .map_err(|e| format!("read external bundle dir {}: {e}", dir.display()))?;
    for entry in entries {
        let entry =
            entry.map_err(|e| format!("enumerate external bundle dir {}: {e}", dir.display()))?;
        let ft = entry
            .file_type()
            .map_err(|e| format!("stat external bundle entry {}: {e}", entry.path().display()))?;
        let name = entry.file_name().into_string().map_err(|_| {
            format!(
                "external bundle entry name is not valid UTF-8 in {}",
                dir.display()
            )
        })?;
        if !ft.is_file() {
            return Err(format!(
                "external bundle entry `{name}` is not a regular file in {}",
                dir.display()
            ));
        }
        if !AACE_FRONTEND_FILES.contains(&name.as_str()) {
            return Err(format!(
                "external bundle unexpected entry `{name}` in {}",
                dir.display()
            ));
        }
        if found.iter().any(|(n, _)| n == &name) {
            return Err(format!(
                "external bundle duplicate module `{name}` in {}",
                dir.display()
            ));
        }
        let path = entry.path();
        let raw = std::fs::read(&path)
            .map_err(|e| format!("read external bundle module {}: {e}", path.display()))?;
        let src = String::from_utf8(raw).map_err(|e| {
            format!(
                "external bundle module {} is not UTF-8: {e}",
                path.display()
            )
        })?;
        found.push((name, src));
    }
    let mut missing = Vec::new();
    let mut ordered = Vec::with_capacity(AACE_FRONTEND_FILES.len());
    for req in AACE_FRONTEND_FILES {
        if let Some(idx) = found.iter().position(|(n, _)| n == req) {
            ordered.push(found.swap_remove(idx));
        } else {
            missing.push(req);
        }
    }
    if !missing.is_empty() {
        return Err(format!(
            "external bundle missing required module(s) [{}] in {}",
            missing.join(", "),
            dir.display()
        ));
    }
    Ok(ordered)
}

/// PLAN-1438: load and independently validate an external five-module bundle.
/// Never falls back to repository fixtures on error.
pub fn external_profile_files(config: &str, dir: &Path) -> Result<Vec<(String, String)>, String> {
    let files = read_external_bundle_dir(dir)?;
    validate_profile_files(config, &files)?;
    Ok(files)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BundleSource {
    Fixture,
    External,
}

impl BundleSource {
    pub fn as_str(self) -> &'static str {
        match self {
            BundleSource::Fixture => "fixture",
            BundleSource::External => "external",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublishedProfile {
    pub source: BundleSource,
    pub bundle: ValidatedBundle,
    pub file_count: usize,
}

struct StagingGuard {
    path: PathBuf,
    armed: bool,
}

impl StagingGuard {
    fn new(path: PathBuf) -> Self {
        Self { path, armed: true }
    }

    fn disarm(&mut self) {
        self.armed = false;
    }
}

impl Drop for StagingGuard {
    fn drop(&mut self) {
        if self.armed {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }
}

fn ensure_absent(path: &Path, label: &str) -> Result<(), String> {
    match std::fs::symlink_metadata(path) {
        Ok(_) => Err(format!("{label} already exists: {}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("stat {label} {}: {e}", path.display())),
    }
}

fn create_staging_dir(parent: &Path, file_name: &str) -> Result<PathBuf, String> {
    let pid = std::process::id();
    for _ in 0..1024 {
        let seq = STAGING_SEQ.fetch_add(1, Ordering::Relaxed);
        let candidate = parent.join(format!(
            ".prepare-m4-profile-staging-{file_name}-{pid}-{seq}"
        ));
        match std::fs::create_dir(&candidate) {
            Ok(()) => return Ok(candidate),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("create staging dir {}: {e}", candidate.display())),
        }
    }
    Err(format!(
        "exhausted staging dir attempts under {}",
        parent.display()
    ))
}

fn write_new_synced(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| format!("create {}: {e}", path.display()))?;
    f.write_all(bytes)
        .map_err(|e| format!("write {}: {e}", path.display()))?;
    f.sync_all()
        .map_err(|e| format!("sync {}: {e}", path.display()))?;
    Ok(())
}

/// PLAN-1438: validate and atomically publish an assembled profile directory.
/// When `bundle_dir` is `Some`, validates strictly from disk and never falls
/// back to repo fixtures. Refuses to overwrite any existing `out_dir`.
pub fn publish_assembled_profile(
    config: &str,
    bundle_dir: Option<&Path>,
    out_dir: &Path,
) -> Result<PublishedProfile, String> {
    publish_assembled_profile_with_hook(config, bundle_dir, out_dir, |_| Ok(()))
}

/// PLAN-1438: same as [`publish_assembled_profile`], invoking `before_publish`
/// on the populated hidden staging directory right before atomic rename.
pub fn publish_assembled_profile_with_hook<F>(
    config: &str,
    bundle_dir: Option<&Path>,
    out_dir: &Path,
    before_publish: F,
) -> Result<PublishedProfile, String>
where
    F: FnOnce(&Path) -> Result<(), String>,
{
    if !out_dir.is_absolute() {
        return Err(format!(
            "output dir must be absolute: {}",
            out_dir.display()
        ));
    }
    let parent = out_dir
        .parent()
        .ok_or_else(|| format!("output dir has no parent directory: {}", out_dir.display()))?;
    let file_name = out_dir
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or_else(|| format!("output dir has invalid final name: {}", out_dir.display()))?;

    ensure_absent(out_dir, "output directory")?;

    let (source, files) = match bundle_dir {
        Some(dir) => (BundleSource::External, external_profile_files(config, dir)?),
        None => (BundleSource::Fixture, fixture_profile_files(config)?),
    };
    let (bundle, closure) = assemble_profile_files(config, &files)
        .map_err(|e| format!("profile `{config}` assembly failed: {e}"))?;
    let manifest = manifest_json(&bundle);
    let file_count = closure.len();

    std::fs::create_dir_all(parent)
        .map_err(|e| format!("create output parent {}: {e}", parent.display()))?;
    ensure_absent(out_dir, "output directory")?;

    let staging = create_staging_dir(parent, file_name)?;
    let mut guard = StagingGuard::new(staging.clone());

    for (name, src) in &closure {
        write_new_synced(&staging.join(name), src.as_bytes())?;
    }
    write_new_synced(&staging.join(ASSEMBLED_MANIFEST_FILE), manifest.as_bytes())?;

    before_publish(&staging)?;
    ensure_absent(out_dir, "output directory")?;

    std::fs::rename(&staging, out_dir).map_err(|e| {
        format!(
            "publish assembled output {} -> {}: {e}",
            staging.display(),
            out_dir.display()
        )
    })?;
    guard.disarm();

    Ok(PublishedProfile {
        source,
        bundle,
        file_count,
    })
}

/// PLAN-1438: reopen an assembled profile directory purely from disk.
/// Requires the exact 10 regular files (9 closure modules + `manifest.json`),
/// re-validates the 5 generated modules against the independent lock, and
/// checks the remaining 4 modules plus `manifest.json` byte-for-byte/SHA-256.
/// Returns the exact disk-read closure strings. Never calls fixture readers.
pub fn reopen_assembled_profile(
    expected_config: &str,
    assembled_dir: &Path,
) -> Result<(ValidatedBundle, Vec<(String, String)>), String> {
    if !assembled_dir.is_absolute() {
        return Err(format!(
            "assembled dir must be absolute: {}",
            assembled_dir.display()
        ));
    }
    let meta = std::fs::symlink_metadata(assembled_dir).map_err(|e| {
        format!(
            "assembled dir missing or inaccessible {}: {e}",
            assembled_dir.display()
        )
    })?;
    if meta.file_type().is_symlink() {
        return Err(format!(
            "assembled dir must not be a symlink: {}",
            assembled_dir.display()
        ));
    }
    if !meta.file_type().is_dir() {
        return Err(format!(
            "assembled path is not a directory: {}",
            assembled_dir.display()
        ));
    }

    let mut disk_entries: Vec<(String, String)> =
        Vec::with_capacity(ASSEMBLED_CLOSURE_FILES.len() + 1);
    let entries = std::fs::read_dir(assembled_dir)
        .map_err(|e| format!("read assembled dir {}: {e}", assembled_dir.display()))?;
    for entry in entries {
        let entry = entry
            .map_err(|e| format!("enumerate assembled dir {}: {e}", assembled_dir.display()))?;
        let ft = entry
            .file_type()
            .map_err(|e| format!("stat assembled entry {}: {e}", entry.path().display()))?;
        let name = entry.file_name().into_string().map_err(|_| {
            format!(
                "assembled entry name is not valid UTF-8 in {}",
                assembled_dir.display()
            )
        })?;
        if !ft.is_file() {
            return Err(format!(
                "assembled entry `{name}` is not a regular file in {}",
                assembled_dir.display()
            ));
        }
        let is_expected =
            name == ASSEMBLED_MANIFEST_FILE || ASSEMBLED_CLOSURE_FILES.contains(&name.as_str());
        if !is_expected {
            return Err(format!(
                "assembled dir unexpected entry `{name}` in {}",
                assembled_dir.display()
            ));
        }
        if disk_entries.iter().any(|(n, _)| n == &name) {
            return Err(format!(
                "assembled dir duplicate entry `{name}` in {}",
                assembled_dir.display()
            ));
        }
        let path = entry.path();
        let raw = std::fs::read(&path)
            .map_err(|e| format!("read assembled file {}: {e}", path.display()))?;
        let src = String::from_utf8(raw)
            .map_err(|e| format!("assembled file {} is not UTF-8: {e}", path.display()))?;
        disk_entries.push((name, src));
    }

    let mut missing = Vec::new();
    for req in ASSEMBLED_CLOSURE_FILES {
        if !disk_entries.iter().any(|(n, _)| n == req) {
            missing.push(req);
        }
    }
    if !disk_entries
        .iter()
        .any(|(n, _)| n == ASSEMBLED_MANIFEST_FILE)
    {
        missing.push(ASSEMBLED_MANIFEST_FILE);
    }
    if !missing.is_empty() {
        return Err(format!(
            "assembled dir incomplete; missing [{}] in {}",
            missing.join(", "),
            assembled_dir.display()
        ));
    }

    let find_disk = |name: &str| -> &str {
        disk_entries
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, s)| s.as_str())
            .expect("checked present above")
    };

    let gen5_from_disk: Vec<(String, String)> = AACE_FRONTEND_FILES
        .iter()
        .map(|name| ((*name).to_string(), find_disk(name).to_string()))
        .collect();
    let (bundle, expected_closure) = assemble_profile_files(expected_config, &gen5_from_disk)
        .map_err(|e| {
            format!("assembled `{expected_config}` generated module validation failed: {e}")
        })?;

    for (name, expected_src) in &expected_closure {
        if AACE_FRONTEND_FILES.contains(&name.as_str()) {
            continue;
        }
        let actual_src = find_disk(name);
        let expected_sha = sha256_file_bytes(expected_src.as_bytes());
        let actual_sha = sha256_file_bytes(actual_src.as_bytes());
        if actual_src.len() != expected_src.len() || actual_sha != expected_sha {
            return Err(format!(
                "assembled `{expected_config}` module `{name}` tamper/drift: expected {} bytes ({expected_sha}), got {} bytes ({actual_sha})",
                expected_src.len(),
                actual_src.len()
            ));
        }
    }

    let expected_manifest = manifest_json(&bundle);
    let actual_manifest = find_disk(ASSEMBLED_MANIFEST_FILE);
    let expected_m_sha = sha256_file_bytes(expected_manifest.as_bytes());
    let actual_m_sha = sha256_file_bytes(actual_manifest.as_bytes());
    if actual_manifest.len() != expected_manifest.len() || actual_m_sha != expected_m_sha {
        return Err(format!(
            "assembled `{expected_config}` manifest.json tamper/drift: expected {} bytes ({expected_m_sha}), got {} bytes ({actual_m_sha})",
            expected_manifest.len(),
            actual_manifest.len()
        ));
    }

    let disk_closure = ASSEMBLED_CLOSURE_FILES
        .iter()
        .map(|name| ((*name).to_string(), find_disk(name).to_string()))
        .collect();
    Ok((bundle, disk_closure))
}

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

/// Stamp the verified actual identity into the `app.profile_identity` module.
pub fn profile_identity_source(bundle: &ValidatedBundle) -> String {
    let locked = locked_profile(&bundle.config).expect("validated config has a lock");
    let overlays = bundle.overlays.join(",");
    format!(
        "// PLAN-1427 generated profile identity: stamped by assembly from the\n\
// hash-verified five-module bundle (never edited by hand).\n\
pub fn config_name() Str {{ return {} }}\n\
pub fn profile_name() Str {{ return {} }}\n\
pub fn generator_commit() Str {{ return {} }}\n\
pub fn generator_banner() Str {{ return {} }}\n\
pub fn grammar_source_sha256() Str {{ return {} }}\n\
pub fn grammar_name() Str {{ return {} }}\n\
pub fn grammar_id() Str {{ return {} }}\n\
pub fn source_hash() Str {{ return {} }}\n\
pub fn domain_map_hash() Str {{ return {} }}\n\
pub fn overlay_list() Str {{ return {} }}\n\
pub fn modules_digest() Str {{ return {} }}\n\
pub fn module_count() int {{ return 5 }}\n\
pub fn contract_version() int {{ return {} }}\n\
pub fn codec_version() int {{ return {} }}\n\
pub fn internal_page_elems() int {{ return {} }}\n\
pub fn host_page_elems() int {{ return {} }}\n\
pub fn max_source_bytes() int {{ return {} }}\n\
pub fn n_tokens() int {{ return {} }}\n\
pub fn n_rules() int {{ return {} }}\n\
pub fn n_fields() int {{ return {} }}\n\
pub fn n_scan() int {{ return {} }}\n\
pub fn n_pratt() int {{ return {} }}\n\
pub fn start_rule() int {{ return {} }}\n\
pub fn n_domain_roles() int {{ return {} }}\n\
pub fn overlay_count() int {{ return {} }}\n",
        auto_lit(&bundle.config),
        auto_lit(&bundle.profile),
        auto_lit(AUTO_PARSER_COMMIT),
        auto_lit(&bundle.generator),
        auto_lit(GRAMMAR_SOURCE_SHA256),
        auto_lit(&bundle.grammar_name),
        auto_lit(&bundle.grammar_id),
        auto_lit(&bundle.source_hash),
        auto_lit(&bundle.domain_map_hash),
        auto_lit(&overlays),
        auto_lit(&bundle.modules_digest),
        bundle.contract_version,
        bundle.codec_version,
        INTERNAL_PAGE_ELEMS,
        HOST_PAGE_ELEMS,
        MAX_SOURCE_BYTES,
        locked.n_tokens,
        locked.n_rules,
        locked.n_fields,
        locked.n_scan,
        locked.n_pratt,
        locked.start_rule,
        locked.n_domain_roles,
        locked.overlay_count,
    )
}

/// PLAN-1429: identity module for an independently generated custom bundle.
pub fn custom_identity_source(bundle: &ValidatedBundle) -> String {
    let overlays = bundle.overlays.join(",");
    format!(
        "// PLAN-1429 custom generated bundle identity (stamped by assembly).
pub fn config_name() Str {{ return {} }}
pub fn profile_name() Str {{ return {} }}
pub fn generator_commit() Str {{ return {} }}
pub fn generator_banner() Str {{ return {} }}
pub fn grammar_source_sha256() Str {{ return {} }}
pub fn grammar_name() Str {{ return {} }}
pub fn grammar_id() Str {{ return {} }}
pub fn source_hash() Str {{ return {} }}
pub fn domain_map_hash() Str {{ return {} }}
pub fn overlay_list() Str {{ return {} }}
pub fn modules_digest() Str {{ return {} }}
pub fn module_count() int {{ return 5 }}
pub fn contract_version() int {{ return {} }}
pub fn codec_version() int {{ return {} }}
pub fn internal_page_elems() int {{ return {} }}
pub fn host_page_elems() int {{ return {} }}
pub fn max_source_bytes() int {{ return {} }}
",
        auto_lit(&bundle.config),
        auto_lit(&bundle.profile),
        auto_lit(AUTO_PARSER_COMMIT),
        auto_lit(&bundle.generator),
        auto_lit(GRAMMAR_SOURCE_SHA256),
        auto_lit(&bundle.grammar_name),
        auto_lit(&bundle.grammar_id),
        auto_lit(&bundle.source_hash),
        auto_lit(&bundle.domain_map_hash),
        auto_lit(&overlays),
        auto_lit(&bundle.modules_digest),
        bundle.contract_version,
        bundle.codec_version,
        INTERNAL_PAGE_ELEMS,
        HOST_PAGE_ELEMS,
        MAX_SOURCE_BYTES,
    )
}

/// Assemble the profile closure (without `main.at`): paged storage, the five
/// validated generated modules, the assembly-stamped `profile_identity`
/// module, the generated adapter under `semantic_frontend`, and
/// `semantic_tree`. Zero handwritten syntax tables.
pub fn assemble_profile_files(
    config: &str,
    files: &[(String, String)],
) -> Result<(ValidatedBundle, Vec<(String, String)>), String> {
    let bundle = validate_profile_files(config, files)?;
    let mut out = Vec::new();
    out.push(("paged.at".to_string(), ace_aac_syntax_conformance_paged()));
    for name in AACE_FRONTEND_FILES {
        let src = bundle
            .files
            .iter()
            .find(|(n, _)| n == name)
            .expect("validated bundle has all files")
            .1
            .clone();
        out.push((name.to_string(), src));
    }
    out.push((
        "profile_identity.at".to_string(),
        profile_identity_source(&bundle),
    ));
    out.push((
        "semantic_frontend.at".to_string(),
        include_str!("../aace_generated_frontend.at").to_string(),
    ));
    out.push((
        "semantic_tree.at".to_string(),
        include_str!("../../../aac/semantics/semantic_tree.at").to_string(),
    ));
    Ok((bundle, out))
}

fn ace_aac_syntax_conformance_paged() -> String {
    include_str!("../../../aac/support/paged.at").to_string()
}

/// JSON manifest of the validated actual identity (for replay receipts).
pub fn manifest_json(bundle: &ValidatedBundle) -> String {
    let mut files = String::new();
    for (i, (name, src)) in bundle.files.iter().enumerate() {
        if i > 0 {
            files.push_str(",\n");
        }
        files.push_str(&format!(
            "    {{\"name\": \"{}\", \"bytes\": {}, \"sha256\": \"{}\"}}",
            name,
            src.len(),
            sha256_file_bytes(src.as_bytes())
        ));
    }
    format!(
        "{{\n  \"schema\": \"m4-aace-frontend-assembled/1\",\n  \"config\": \"{}\",\n  \"profile\": \"{}\",\n  \"overlays\": [{}],\n  \"generator\": \"{}\",\n  \"auto_parser_commit\": \"{}\",\n  \"grammar_path\": \"{}\",\n  \"grammar_source_sha256\": \"{}\",\n  \"grammar_name\": \"{}\",\n  \"grammar_id\": \"{}\",\n  \"source_hash\": \"{}\",\n  \"domain_map_hash\": \"{}\",\n  \"contract_version\": {},\n  \"codec_version\": {},\n  \"internal_page_elems\": {},\n  \"host_page_elems\": {},\n  \"max_source_bytes\": {},\n  \"modules_digest\": \"{}\",\n  \"files\": [\n{}\n  ]\n}}\n",
        bundle.config,
        bundle.profile,
        bundle.overlays.iter().map(|o| format!("\"{o}\"")).collect::<Vec<_>>().join(", "),
        bundle.generator,
        AUTO_PARSER_COMMIT,
        GRAMMAR_PATH,
        GRAMMAR_SOURCE_SHA256,
        bundle.grammar_name,
        bundle.grammar_id,
        bundle.source_hash,
        bundle.domain_map_hash,
        bundle.contract_version,
        bundle.codec_version,
        INTERNAL_PAGE_ELEMS,
        HOST_PAGE_ELEMS,
        MAX_SOURCE_BYTES,
        bundle.modules_digest,
        files
    )
}

/// The distinguishing sample each profile configuration must parse cleanly.
/// Wrong-profile selection is detected because the sample is rejected or
/// classified differently by the generated module of another configuration.
pub fn profile_sample(config: &str) -> &'static str {
    match config {
        "scalar" => "fn main() int { return 14 }\n",
        "auto" => "#[script]\nfn main() int { return 42 }\n",
        "auto-plain" => "#[inline]\nfn main() int { return 42 }\n",
        "aac" => "pub spec fn x() int\nfn main() int { return 1 }\n",
        "config-document" => "name: \"auto-calc\"\nversion: \"0.1.0\"\n",
        "age-h0" => "node Counter {\n    view {\n        text \"hi\" {}\n    }\n}\n",
        "age-component" => "node Counter {\n    msg Msg {\n        Add(int)\n    }\n    on {\n        .Add(delta) -> {\n            .count += delta\n        }\n    }\n    model {\n        count int = 0\n    }\n    view {\n        text \"c\" {}\n    }\n}\n",
        "age-package" => "pub fn helper() int { return 7 }\nnode Box {\n    model {\n        count int = 0\n    }\n    view {\n        text \"x\" {}\n    }\n}\n",
        _ => panic!("unknown profile config {config}"),
    }
}

/// PLAN-1429: assemble an independently-generated five-module bundle (custom
/// `--domain-map` or `--dialect` output) after verifying its five-module
/// manifest against a caller-supplied lock and coherent banners.
///
/// The caller passes the locked five `(name, bytes, sha256)` rows, the
/// expected grammar name, domain digest and source hash. Banner coherence
/// across all five files is required before any compile.
pub fn validate_custom_bundle(
    label: &str,
    files: &[(String, String)],
    files_lock: &[(&str, usize, &str)],
    expected_grammar_name: &str,
    expected_domain_map_hash: &str,
    expected_source_hash: &str,
    expected_grammar_id: &str,
) -> Result<ValidatedBundle, String> {
    if files.len() != AACE_FRONTEND_FILES.len() {
        return Err(format!(
            "bundle `{label}` requires exactly 5 generated modules, got {}",
            files.len()
        ));
    }
    for name in AACE_FRONTEND_FILES {
        let count = files.iter().filter(|(n, _)| n == name).count();
        if count != 1 {
            return Err(format!(
                "bundle `{label}` module `{name}` must appear exactly once, found {count}"
            ));
        }
    }
    for (name, _) in files {
        if !AACE_FRONTEND_FILES.contains(&name.as_str()) {
            return Err(format!("bundle `{label}` unexpected module `{name}`"));
        }
    }
    for (name, bytes, sha) in files_lock {
        let (_, src) = files
            .iter()
            .find(|(n, _)| n == name)
            .ok_or_else(|| format!("bundle `{label}` missing locked module `{name}`"))?;
        if src.len() != *bytes {
            return Err(format!(
                "bundle `{label}` module `{name}` byte drift: expected {bytes}, got {}",
                src.len()
            ));
        }
        let actual = sha256_hex(src.as_bytes());
        if actual != *sha {
            return Err(format!(
                "bundle `{label}` module `{name}` SHA-256 drift: expected {sha}, got {actual}"
            ));
        }
    }
    // Every banner must agree with the lock and with each other.
    let mut validated = Vec::with_capacity(5);
    let mut overlays: Option<String> = None;
    for name in AACE_FRONTEND_FILES {
        let (_, src) = files
            .iter()
            .find(|(n, _)| n == name)
            .expect("checked above");
        let b = parse_banner(src).map_err(|e| format!("bundle `{label}` module `{name}`: {e}"))?;
        if b.file_name != name {
            return Err(format!(
                "bundle `{label}` module `{name}` self-declares file `{}`",
                b.file_name
            ));
        }
        if b.contract_version != CONTRACT_VERSION || b.codec_version != CODEC_VERSION {
            return Err(format!(
                "bundle `{label}` module `{name}` contract/codec drift"
            ));
        }
        if b.grammar_name != expected_grammar_name {
            return Err(format!(
                "bundle `{label}` module `{name}` grammar `{}` != expected `{expected_grammar_name}`",
                b.grammar_name
            ));
        }
        if b.grammar_id != expected_grammar_id {
            return Err(format!(
                "bundle `{label}` module `{name}` GrammarId {} != expected {expected_grammar_id}",
                b.grammar_id
            ));
        }
        if b.domain_map_hash != expected_domain_map_hash {
            return Err(format!(
                "bundle `{label}` module `{name}` domain digest {} != expected {expected_domain_map_hash}",
                b.domain_map_hash
            ));
        }
        if b.source_hash != expected_source_hash {
            return Err(format!(
                "bundle `{label}` module `{name}` source hash {} != expected {expected_source_hash}",
                b.source_hash
            ));
        }
        match &overlays {
            None => overlays = Some(b.overlays.clone()),
            Some(first) if *first != b.overlays => {
                return Err(format!(
                    "bundle `{label}` module `{name}` overlay list `{}` disagrees with `{first}`",
                    b.overlays
                ));
            }
            _ => {}
        }
        validated.push((name.to_string(), src.clone()));
    }
    let overlay_list: Vec<String> = match overlays.as_deref() {
        None | Some("none") | Some("") => Vec::new(),
        Some(s) => s.split(',').map(|x| x.to_string()).collect(),
    };
    // Grammar/count queries must come from the same generated module.
    let kinds = files
        .iter()
        .find(|(n, _)| n == "aace_gen_kinds.at")
        .map(|(_, s)| s.as_str())
        .unwrap();
    let gname = extract_kinds_str(kinds, "grammar_name")?;
    if gname != expected_grammar_name {
        return Err(format!(
            "bundle `{label}` kinds grammar_name `{gname}` != expected `{expected_grammar_name}`"
        ));
    }
    let dm = extract_kinds_str(kinds, "domain_map_hash")?;
    if dm != expected_domain_map_hash {
        return Err(format!(
            "bundle `{label}` kinds domain_map_hash `{dm}` != expected `{expected_domain_map_hash}`"
        ));
    }
    let n_roles = extract_kinds_int(kinds, "n_domain_roles")?;
    if n_roles == 0 {
        return Err(format!("bundle `{label}` kinds declares no domain roles"));
    }
    let _ = extract_kinds_int(kinds, "n_rules")?;
    let _ = extract_kinds_int(kinds, "n_tokens")?;
    let _ = extract_kinds_int(kinds, "n_fields")?;
    let _ = extract_kinds_int(kinds, "n_scan")?;
    let _ = extract_kinds_int(kinds, "n_pratt")?;
    let _ = extract_kinds_int(kinds, "start_rule")?;
    let _ = extract_kinds_int(kinds, "overlay_count")?;
    Ok(ValidatedBundle {
        config: label.to_string(),
        profile: label.to_string(),
        overlays: overlay_list,
        generator: "auto-parser 0.1.0".to_string(),
        grammar_name: expected_grammar_name.to_string(),
        grammar_id: expected_grammar_id.to_string(),
        source_hash: expected_source_hash.to_string(),
        domain_map_hash: expected_domain_map_hash.to_string(),
        contract_version: CONTRACT_VERSION,
        codec_version: CODEC_VERSION,
        modules_digest: modules_digest(&validated),
        files: validated,
    })
}

/// Assemble a validated custom five-module bundle (PLAN-1429): paged storage,
/// five verified generated modules, identity module, generated adapter and
/// `semantic_tree`. No handwritten syntax tables enter the closure.
pub fn assemble_custom_bundle(
    label: &str,
    files: &[(String, String)],
    files_lock: &[(&str, usize, &str)],
    expected_grammar_name: &str,
    expected_domain_map_hash: &str,
    expected_source_hash: &str,
    expected_grammar_id: &str,
) -> Result<(ValidatedBundle, Vec<(String, String)>), String> {
    let bundle = validate_custom_bundle(
        label,
        files,
        files_lock,
        expected_grammar_name,
        expected_domain_map_hash,
        expected_source_hash,
        expected_grammar_id,
    )?;
    let mut out = Vec::new();
    out.push(("paged.at".to_string(), ace_aac_syntax_conformance_paged()));
    for name in AACE_FRONTEND_FILES {
        let src = bundle
            .files
            .iter()
            .find(|(n, _)| n == name)
            .expect("validated bundle has all files")
            .1
            .clone();
        out.push((name.to_string(), src));
    }
    out.push((
        "profile_identity.at".to_string(),
        custom_identity_source(&bundle),
    ));
    out.push((
        "semantic_frontend.at".to_string(),
        include_str!("../aace_generated_frontend.at").to_string(),
    ));
    out.push((
        "semantic_tree.at".to_string(),
        include_str!("../../../aac/semantics/semantic_tree.at").to_string(),
    ));
    Ok((bundle, out))
}
