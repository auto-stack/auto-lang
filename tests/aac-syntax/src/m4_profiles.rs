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

pub const AUTO_PARSER_COMMIT: &str = "8125b5ca075bf4913bee00faca9d03229c7bea1f";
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
        sha256: "376578dc507bbff150bfc578a4479d2153803837cfa31eeb2b9fd2f7dfde9083",
    },
    LockedModule {
        name: "aace_gen_ast.at",
        bytes: 44383,
        sha256: "14301ae0d55aac63f9c51f6d0c3a7cc882997dc3479e75004e76063e3f7eb85b",
    },
    LockedModule {
        name: "aace_gen_kinds.at",
        bytes: 42717,
        sha256: "9b67a799220311045e346528aacbbfdcbf8d5bc6804602a9da2be2f857508722",
    },
    LockedModule {
        name: "aace_gen_lexer.at",
        bytes: 77712,
        sha256: "e396e97e98b516e8bf3c49c1da317a5c77e1454ccd14fb96c2cb9ceb39ecc84c",
    },
    LockedModule {
        name: "aace_gen_parser.at",
        bytes: 86400,
        sha256: "43d56d7704786a741a56d908544c99e938eab8f0ade923bdc064ff1600d54c44",
    },
];
const AUTO_FILES: &[LockedModule] = &[
    LockedModule {
        name: "aace_frontend_rt.at",
        bytes: 38838,
        sha256: "fe9449d76702ff3f3429070753b18a2966e7e41a0294fe2d0e4470295f67d8b7",
    },
    LockedModule {
        name: "aace_gen_ast.at",
        bytes: 44406,
        sha256: "2b29b6120a191154c4d23e500c6a62cacf0ef5e4a5180bd85800e7a5f05a789e",
    },
    LockedModule {
        name: "aace_gen_kinds.at",
        bytes: 160362,
        sha256: "c42d257d653274d3f7111b119b3ca4661343c37fa81dd02311e7f11dcefac564",
    },
    LockedModule {
        name: "aace_gen_lexer.at",
        bytes: 83524,
        sha256: "a6defddcd179ced2f395986a7a08afaa4d300f22af3cf833c909b02cfe9273dd",
    },
    LockedModule {
        name: "aace_gen_parser.at",
        bytes: 258997,
        sha256: "8452ccda45bad594c6f2d8177c6ea9b9329ae31cab50915945a5e7a2adc7c441",
    },
];
const AUTO_PLAIN_FILES: &[LockedModule] = &[
    LockedModule {
        name: "aace_frontend_rt.at",
        bytes: 38813,
        sha256: "a0805563046a2d562ac094a035a71215339f4a7f0e9d13ea9b8ed8b06dd7ed3d",
    },
    LockedModule {
        name: "aace_gen_ast.at",
        bytes: 44381,
        sha256: "053ace8520764168fe928a989f2f768fc8d0bd3f95cfee23c4a84a42c141aecb",
    },
    LockedModule {
        name: "aace_gen_kinds.at",
        bytes: 155696,
        sha256: "0f80cd6a403aeda2bfa5f93a5e090d45087e8d24a31ca8017bdb663f77061e94",
    },
    LockedModule {
        name: "aace_gen_lexer.at",
        bytes: 83499,
        sha256: "bbb86547da260656f33594ce6d1408c2e2bc9a9c63b23e46fedbbf6c0cb5c453",
    },
    LockedModule {
        name: "aace_gen_parser.at",
        bytes: 256756,
        sha256: "f0b791f94820c0bc04d4b8a9d5491e454d6ed81a8886872a45b314d6b7065326",
    },
];
const AAC_FILES: &[LockedModule] = &[
    LockedModule {
        name: "aace_frontend_rt.at",
        bytes: 38812,
        sha256: "b187594168d181bcb6b6df7b08a6958745766b357fab68defa33b92035337e22",
    },
    LockedModule {
        name: "aace_gen_ast.at",
        bytes: 44380,
        sha256: "94cde216f229ea396a4604f2456172c59fa636d1195ed16d484a9dd45762c3af",
    },
    LockedModule {
        name: "aace_gen_kinds.at",
        bytes: 251736,
        sha256: "e5842632ac1b45d03b138e585e0273d299027d2aef4a295af296f5441c64eca2",
    },
    LockedModule {
        name: "aace_gen_lexer.at",
        bytes: 85416,
        sha256: "4d8c5a7cbe03b4410f6d83d79042f52d7cf02cd04852e693b1eaf273c9b38664",
    },
    LockedModule {
        name: "aace_gen_parser.at",
        bytes: 472390,
        sha256: "5158892817ec825450641efa416bf77ade53436ab9edf67b0f4c0bcafaeb1bfe",
    },
];
const CONFIG_FILES: &[LockedModule] = &[
    LockedModule {
        name: "aace_frontend_rt.at",
        bytes: 38843,
        sha256: "4b3368016dbf3a3eb280856d236104366d2d95839ef3496194320ed4d6c30e59",
    },
    LockedModule {
        name: "aace_gen_ast.at",
        bytes: 44411,
        sha256: "2a903357f7e4b8ba08540528ea0bce8b55268d877b1235270b5c964126394129",
    },
    LockedModule {
        name: "aace_gen_kinds.at",
        bytes: 66938,
        sha256: "5516405810f85d14a7b2393444507c8b16b9e2e8d2fe83d3f084d0a500039261",
    },
    LockedModule {
        name: "aace_gen_lexer.at",
        bytes: 78139,
        sha256: "66e9b6ad75269aa13374e3cfb68405a7dd8963f213793e7d54369be62e49d4e7",
    },
    LockedModule {
        name: "aace_gen_parser.at",
        bytes: 119955,
        sha256: "281417a538a67ab96e9b45ecd20c11b863279e99de9575442155edb8c4a8327f",
    },
];
const AGE_H0_FILES: &[LockedModule] = &[
    LockedModule {
        name: "aace_frontend_rt.at",
        bytes: 38828,
        sha256: "461d5d03c3f6cfc97b96bb640a30d0800138c7305e8b7a90e1a0974da6495ca4",
    },
    LockedModule {
        name: "aace_gen_ast.at",
        bytes: 44396,
        sha256: "738212db1e8535a20fa18bb060dd5b0b9b46f4ec2dce4f384e7300eb470657ce",
    },
    LockedModule {
        name: "aace_gen_kinds.at",
        bytes: 51687,
        sha256: "b691a9d25ddde16ec71ee2025e0ac5ae0e2c5710bfe8d5630d2750cb32382e58",
    },
    LockedModule {
        name: "aace_gen_lexer.at",
        bytes: 77725,
        sha256: "b0376ebb127bcda16b5b73fc6688cd04acc11bf4ef6bc3202ac96fa6f4a01104",
    },
    LockedModule {
        name: "aace_gen_parser.at",
        bytes: 101107,
        sha256: "1a117eb1405ad6ed7d545578eb37cd57c089172020cb2b279e88a77712218061",
    },
];
const AGE_COMPONENT_FILES: &[LockedModule] = &[
    LockedModule {
        name: "aace_frontend_rt.at",
        bytes: 38853,
        sha256: "dfa2f85c692977acb49f55faf7390335bf240cb0337c0683548da68ca09eb2e8",
    },
    LockedModule {
        name: "aace_gen_ast.at",
        bytes: 44421,
        sha256: "07b7c5181e471707039b7b1542b0d71d41c481729987777fea5ba619e7c4122c",
    },
    LockedModule {
        name: "aace_gen_kinds.at",
        bytes: 134865,
        sha256: "2eb96b3bdf47ef20c4bd6c7cb3f9d3d4f55422540d817f61a710de4ef3185c06",
    },
    LockedModule {
        name: "aace_gen_lexer.at",
        bytes: 78548,
        sha256: "87ac136a3a564ab82bfbbfcec5076434a7291111aefc26373895d57d27375223",
    },
    LockedModule {
        name: "aace_gen_parser.at",
        bytes: 235734,
        sha256: "010bd20e14a55c8344f66d5d94d8f529789fca1cf5758980aff1de276fe1c782",
    },
];
const AGE_PACKAGE_FILES: &[LockedModule] = &[
    LockedModule {
        name: "aace_frontend_rt.at",
        bytes: 38851,
        sha256: "bba431f4894f1b43ab5acc7189cd9dc756245e3f150e04312aa643840ab3d319",
    },
    LockedModule {
        name: "aace_gen_ast.at",
        bytes: 44419,
        sha256: "d436252e18f0807f8170d3ee4cb1e1a125973f066dad5184cc558ed34ebb1f6c",
    },
    LockedModule {
        name: "aace_gen_kinds.at",
        bytes: 187338,
        sha256: "77fd9bb33fb298fab9559bdbbb1c8c05f134fad4570f52da0498e86ca55f9836",
    },
    LockedModule {
        name: "aace_gen_lexer.at",
        bytes: 80905,
        sha256: "d0ac94c9ef8b7a5c9a6781469ccf526ae4d4bf878336dac950620cf1e20e3ca8",
    },
    LockedModule {
        name: "aace_gen_parser.at",
        bytes: 289149,
        sha256: "514fbd2466f64bd1fd0baa6f67112a50c6c2072d88fc5f4d81637b3c94ee0a36",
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
        source_hash: "f0bd9c04bd7bebda586968ed2957b08c139727a36199539c77a01e9d7cb44e05",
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
        source_hash: "6b2dfa5e2e64b2de6578159d7f30b3f441275566d10e73c6cd1d22b6f017911f",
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
        source_hash: "92871528c850ce0c038dba7ae54f6e55cad1313ae86e0d01211feec2ddcabc9e",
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
        source_hash: "b8a732539a1d167b3ef8fcf1d17dd94fe5e1f8dd7ea855d7a0879f70d49c9799",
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
        source_hash: "2d81a26cb5aa9ccf8e8ef690fe8dcfc3801fe997d4c00f0af4690bc4646e5fe6",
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
        source_hash: "a5cd0d44528f3f72f642eb7233327d91cf31fd93f615dc69071bc8e943ee2eda",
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
        source_hash: "d1eeea27844c0b12ead3011518f33aa5ca61604cd0b41f4305087a7b9b107fda",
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
        source_hash: "e14e6eedc4c013dde5452896756f1cd84bd4c88d3c4d97fbc36ddfc600161c94",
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
