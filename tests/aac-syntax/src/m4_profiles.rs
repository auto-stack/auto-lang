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
//!
//! PLAN-1457: the identity production (the `app.profile_identity` module
//! text and `manifest.json`) moved to the child module
//! [`profile_identity`], which builds on `std` alone. This file keeps the
//! Rust facade ([`profile_identity_source`], [`custom_identity_source`],
//! [`manifest_json`]) and delegates; it holds no second copy of the format.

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

pub const ASSEMBLED_MANIFEST_FILE: &str = MANIFEST_FILE;

static STAGING_SEQ: AtomicU64 = AtomicU64::new(0);

pub mod profile_identity;

use profile_identity::{GrammarCounts, IdentityFacts, IdentityShape, ManifestFile};
pub use profile_identity::{
    AUTO_PARSER_COMMIT, CODEC_VERSION, CONTRACT_VERSION, GENERATED_MODULE_COUNT, GRAMMAR_PATH,
    GRAMMAR_SOURCE_SHA256, HOST_PAGE_ELEMS, IDENTITY_MODULE_FILE, INTERNAL_PAGE_ELEMS,
    MANIFEST_FILE, MAX_SOURCE_BYTES,
};

// The identity unit stamps `module_count()` from its own constant; the
// assembler's manifest must describe exactly that many generated modules.
const _: () = assert!(AACE_FRONTEND_FILES.len() == profile_identity::GENERATED_MODULE_COUNT);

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
        bytes: 38820,
        sha256: "d0d8b9172701e55ae4e50d0c956024f6f8570a41183c671432ae4b8d87224aee",
    },
    LockedModule {
        name: "aace_gen_kinds.at",
        bytes: 42717,
        sha256: "1ca978fc81c7dfb1b566115b251fcf5d0287890483d786b8909ab37a0ae84d8c",
    },
    LockedModule {
        name: "aace_gen_lexer.at",
        bytes: 79549,
        sha256: "de7a96b4e18b5d4803de09a6220fb8cc849ca845ff23bee16492f12fd4898532",
    },
    LockedModule {
        name: "aace_gen_parser.at",
        bytes: 90868,
        sha256: "9e5f3b06db91c3eb021b9e446f4c75cbf1e880fbf3400a1ed417d1e04c278d66",
    },
    LockedModule {
        name: "aace_gen_ast.at",
        bytes: 50548,
        sha256: "762c0bb2ef99499c26457087607eb854a5001358607c099d88b757b8798090b7",
    },
];
const AUTO_FILES: &[LockedModule] = &[
    LockedModule {
        name: "aace_frontend_rt.at",
        bytes: 38843,
        sha256: "4f2c2ba3b702166d18b9b7bb1b12a4c8482b519a6ac577358da2198e35387c02",
    },
    LockedModule {
        name: "aace_gen_kinds.at",
        bytes: 160362,
        sha256: "be7eb55c6f57e4546cd49d3cb291cf83c4e05d8ade8bfbafa97f5a47088c424f",
    },
    LockedModule {
        name: "aace_gen_lexer.at",
        bytes: 85361,
        sha256: "bd0ec077b538c3818a5be2be9a994eaa7d68b838dd9ce0abe33cf1d1c628a291",
    },
    LockedModule {
        name: "aace_gen_parser.at",
        bytes: 263534,
        sha256: "59263bad5b07e7a7299c1a2bf4dc0c039b9973f1a1631fae0663a682c5e6eaa5",
    },
    LockedModule {
        name: "aace_gen_ast.at",
        bytes: 50571,
        sha256: "99f623b5175d1a40fb148eff6da7c42915631d1a2a46ba2e87ae9eb353d44169",
    },
];
const AUTO_PLAIN_FILES: &[LockedModule] = &[
    LockedModule {
        name: "aace_frontend_rt.at",
        bytes: 38818,
        sha256: "49b6469845aa91b76b253031a835269b5aa423c0003069d64da91754ec444408",
    },
    LockedModule {
        name: "aace_gen_kinds.at",
        bytes: 155696,
        sha256: "4150b043a295e6d9092c5b546a3d23961fec60659a3c841d3750ad96f2d8c135",
    },
    LockedModule {
        name: "aace_gen_lexer.at",
        bytes: 85336,
        sha256: "e6170906a5fd2525472ab7c022e6b87464ba09598756a3a5d185f8c44cc8c9ae",
    },
    LockedModule {
        name: "aace_gen_parser.at",
        bytes: 261293,
        sha256: "ecd377cd924fb8f1e7e06334b70b7ef7bafbf0bb2e2ad19fb653701c5ae19083",
    },
    LockedModule {
        name: "aace_gen_ast.at",
        bytes: 50546,
        sha256: "cf3fe50d3dcbd3067b9dfe5e9434c0cfdf4dc785d542ab7e148ee6dfa179fe56",
    },
];
const AAC_FILES: &[LockedModule] = &[
    LockedModule {
        name: "aace_frontend_rt.at",
        bytes: 38817,
        sha256: "8997822767fea54732f9f4ecc18990a89a8ca207b35289f22621095c70fc0b3a",
    },
    LockedModule {
        name: "aace_gen_kinds.at",
        bytes: 253594,
        sha256: "df02c9375bd85eb4cf66aa786a537ce7879e7d34ac482e1c520ca44348210f26",
    },
    LockedModule {
        name: "aace_gen_lexer.at",
        bytes: 87253,
        sha256: "b848cd8274d3e014be724f4e3b5f0fb9265472da2daa9320aa2e498acf4c3efd",
    },
    LockedModule {
        name: "aace_gen_parser.at",
        bytes: 478699,
        sha256: "9cc03e57d238e66fddcce93c75bae6ab7cbbae7b7f12de8e65cc5213cf3f726d",
    },
    LockedModule {
        name: "aace_gen_ast.at",
        bytes: 50545,
        sha256: "c03c214ba9a2ba41ffd8a8bcce2e79ddf8ca7354be1677e5a87231addaffc86e",
    },
];
const CONFIG_FILES: &[LockedModule] = &[
    LockedModule {
        name: "aace_frontend_rt.at",
        bytes: 38848,
        sha256: "cbdf05cb2022fc703c3a3a525c76d27f3dfd9d91cb509b9cbb226d0afca1aeba",
    },
    LockedModule {
        name: "aace_gen_kinds.at",
        bytes: 66938,
        sha256: "1a57eea50716e023dd9db8a09f1b8e8183ea821ec578bda922c9bc6d5cacd016",
    },
    LockedModule {
        name: "aace_gen_lexer.at",
        bytes: 79976,
        sha256: "9be21c56008e3735cfd5a45faf7700213436777e73af12e1cafbed44732a27e1",
    },
    LockedModule {
        name: "aace_gen_parser.at",
        bytes: 124457,
        sha256: "cd9f18df6bb683ab0cb8ecad19e402a9c2aeffefb4908c164f3dadd12791fad1",
    },
    LockedModule {
        name: "aace_gen_ast.at",
        bytes: 50576,
        sha256: "44e4976e8d4ad51c26fc882547dcb972e3215918bb6197773d315504d7644c6f",
    },
];
const AGE_H0_FILES: &[LockedModule] = &[
    LockedModule {
        name: "aace_frontend_rt.at",
        bytes: 38833,
        sha256: "4d8f596602e484aad424250ba8c925a5944c1794902f2720fd5430b792e48dee",
    },
    LockedModule {
        name: "aace_gen_kinds.at",
        bytes: 51687,
        sha256: "b3d6c01f10fbba0b785580ea743663cb7514007285e0d57a6ce92cd0a26b5f66",
    },
    LockedModule {
        name: "aace_gen_lexer.at",
        bytes: 79562,
        sha256: "6899bc396f53de03432ca6f4799d7c445c8ba761d2a6a66fa9f093f1e7a87395",
    },
    LockedModule {
        name: "aace_gen_parser.at",
        bytes: 105575,
        sha256: "c2ba9c15a553cbdcf3268c3e3afb519c65b01ce6d75bf24576aa09f7cdbf7823",
    },
    LockedModule {
        name: "aace_gen_ast.at",
        bytes: 50561,
        sha256: "44fc0a3e3cac5293d84409dbdf71bc666dd411628cb37ccfe79888cb79f7fc56",
    },
];
const AGE_COMPONENT_FILES: &[LockedModule] = &[
    LockedModule {
        name: "aace_frontend_rt.at",
        bytes: 38858,
        sha256: "dce83a8538cbffb1a5d8b44417974122606b74ad2f670efb8e707cd5c04d7b74",
    },
    LockedModule {
        name: "aace_gen_kinds.at",
        bytes: 134865,
        sha256: "bd4104cd165093b4c44b73514f96b8b6baaf76969cdedb1036a0b4161424316b",
    },
    LockedModule {
        name: "aace_gen_lexer.at",
        bytes: 80385,
        sha256: "ba3ba55c73ebb8541a85a388280dca1940a170463ee527e4bf73fa21be907408",
    },
    LockedModule {
        name: "aace_gen_parser.at",
        bytes: 240168,
        sha256: "a0d900f4c4c4782c6417b6f4739e64fcc063dababdfdc9cd40ffa48e6697edbb",
    },
    LockedModule {
        name: "aace_gen_ast.at",
        bytes: 50586,
        sha256: "7ea6103afac3959b12e60186ca1fef789cd71c381d7c66b5ebb5edc9a2b79e27",
    },
];
const AGE_PACKAGE_FILES: &[LockedModule] = &[
    LockedModule {
        name: "aace_frontend_rt.at",
        bytes: 38856,
        sha256: "a5f6bb2f65a1326bcce4a44729651075662f394c5c9eeb25551115a9a4c1dd06",
    },
    LockedModule {
        name: "aace_gen_kinds.at",
        bytes: 188372,
        sha256: "446d89238203c555469f1b63469bdf14e34e2363d40c35da93d37be97cab9d32",
    },
    LockedModule {
        name: "aace_gen_lexer.at",
        bytes: 82742,
        sha256: "a66195ce679a8991b404b18fbf93349e204fac6c91baea2939d350aa99dfa642",
    },
    LockedModule {
        name: "aace_gen_parser.at",
        bytes: 294548,
        sha256: "a33e43f43649bd8a0568d2765ac1c17d60a7141612d4ba2438b337324da8b9ab",
    },
    LockedModule {
        name: "aace_gen_ast.at",
        bytes: 50584,
        sha256: "2f0cc823ae0b70cb7305377a489ee8f7b034f601921067ee6ca902b2d012c07c",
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
        source_hash: "213446623a6cf10116ca61e418a9d64e2623c762ab6277c4397cfa5f73d814a0",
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
        source_hash: "520bb9dd0244ce8039a9ea82507f8c618e2b5d1314591cd46fd1aa3c59c6de7d",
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
        source_hash: "65b30b1ac9c6b2c2336c5c8139c8713533c17d1d0aefce883481ce28b37314c0",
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
        grammar_id: "281b2a67c3e787674b14daa71485a168dac590ea673e988f306eb9a9e847c23b",
        source_hash: "da211596ac7310d34d66f029a12bc394fc2b150ca66bc96169804e2fe3eb7888",
        domain_map_hash: "e66c6a1ea648ccd272eed7c04dce20b1b1197cba9a3556d7d2c0972b64007766",
        n_tokens: 125,
        n_rules: 488,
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
        source_hash: "84b9d348ea166681bbe4cc69ffbd73d2a1cb99968cc7c5034c0adc0ec102cf0d",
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
        source_hash: "ec3349ccd3afe4c2aed2f79fe1ad73dd4f5869328e15c0092bdbc73233222711",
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
        source_hash: "ad03abbc36eada7fba0d9e7cdeb6f5d17067022ee36d305a0bafcbf1c3b36231",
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
        grammar_id: "4de5c31a9b94c798f3374d0cb2097ffca56ddcdb3a5e15b2877d021cb61866bc",
        source_hash: "4a6c319278b34e4d136a5df03773ed391c0caf1eb9e1da864a826646bb0e8c83",
        domain_map_hash: "93fa82874025464203ee5afd5ff4fe66f202cdf42aea48b3e8993f66645dc6ce",
        n_tokens: 106,
        n_rules: 323,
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

/// Verified identity facts of a validated bundle in the given shape. The
/// only place the assembler hands identity data to the identity unit.
fn identity_facts(
    bundle: &ValidatedBundle,
    shape: IdentityShape,
) -> Result<IdentityFacts, profile_identity::IdentityError> {
    IdentityFacts::new(
        &bundle.config,
        &bundle.profile,
        bundle.overlays.clone(),
        &bundle.generator,
        &bundle.grammar_name,
        &bundle.grammar_id,
        &bundle.source_hash,
        &bundle.domain_map_hash,
        bundle.contract_version,
        bundle.codec_version,
        &bundle.modules_digest,
        shape,
    )
}

fn locked_counts(bundle: &ValidatedBundle) -> Result<GrammarCounts, String> {
    let locked = locked_profile(&bundle.config).ok_or_else(|| {
        format!(
            "identity of `{}` has no locked configuration; only a locked profile may use the locked shape",
            bundle.config
        )
    })?;
    Ok(GrammarCounts {
        n_tokens: locked.n_tokens,
        n_rules: locked.n_rules,
        n_fields: locked.n_fields,
        n_scan: locked.n_scan,
        n_pratt: locked.n_pratt,
        start_rule: locked.start_rule,
        n_domain_roles: locked.n_domain_roles,
        overlay_count: locked.overlay_count,
    })
}

fn rendered(
    bundle: &ValidatedBundle,
    shape: IdentityShape,
) -> Result<String, profile_identity::IdentityError> {
    identity_facts(bundle, shape).map(|facts| facts.source())
}

fn refused(config: &str, error: profile_identity::IdentityError) -> String {
    format!("profile `{config}` {}", error)
}

/// Stamp the verified actual identity into the `app.profile_identity` module
/// (locked configuration shape). Delegates to [`profile_identity`]; the
/// bundle must already be validated against its lock.
pub fn profile_identity_source(bundle: &ValidatedBundle) -> String {
    locked_identity_source(bundle).expect("validated bundle has a locked configuration")
}

/// Same as [`profile_identity_source`], reporting an unstampable identity
/// instead of panicking so assembly can refuse it.
pub fn locked_identity_source(bundle: &ValidatedBundle) -> Result<String, String> {
    let shape = IdentityShape::Locked(locked_counts(bundle)?);
    rendered(bundle, shape).map_err(|e| refused(&bundle.config, e))
}

/// PLAN-1429: identity module for an independently generated custom bundle
/// (custom shape, no count functions). Delegates to [`profile_identity`].
pub fn custom_identity_source(bundle: &ValidatedBundle) -> String {
    custom_identity_source_checked(bundle).expect("validated custom bundle")
}

/// Same as [`custom_identity_source`], reporting an unstampable identity as
/// an error.
pub fn custom_identity_source_checked(bundle: &ValidatedBundle) -> Result<String, String> {
    rendered(bundle, IdentityShape::Custom).map_err(|e| refused(&bundle.config, e))
}

fn manifest_files(bundle: &ValidatedBundle) -> Vec<ManifestFile> {
    bundle
        .files
        .iter()
        .map(|(name, src)| ManifestFile {
            name: name.clone(),
            bytes: src.len(),
            sha256: sha256_file_bytes(src.as_bytes()),
        })
        .collect()
}

/// JSON manifest of the validated actual identity (for replay receipts).
/// Delegates to [`profile_identity::manifest_json`].
pub fn manifest_json(bundle: &ValidatedBundle) -> String {
    // The manifest does not depend on the shape; only shape-independent
    // facts are read here, so the custom shape is a valid neutral carrier.
    identity_facts(bundle, IdentityShape::Custom)
        .map(|facts| profile_identity::manifest_json(&facts, &manifest_files(bundle)))
        .unwrap_or_else(|e| panic!("{}", refused(&bundle.config, e)))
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
    let identity = locked_identity_source(&bundle)?;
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
    out.push((IDENTITY_MODULE_FILE.to_string(), identity));
    out.push((
        "semantic_frontend.at".to_string(),
        include_str!("../aace_generated_frontend.at").to_string(),
    ));
    out.push((
        "semantic_tree.at".to_string(),
        include_str!("../../../aac/semantics/semantic_tree.at").to_string(),
    ));
    assert_strict_handwritten_isolation(&out)?;
    Ok((bundle, out))
}

fn ace_aac_syntax_conformance_paged() -> String {
    include_str!("../../../aac/support/paged.at").to_string()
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
        IDENTITY_MODULE_FILE.to_string(),
        custom_identity_source_checked(&bundle)?,
    ));
    out.push((
        "semantic_frontend.at".to_string(),
        include_str!("../aace_generated_frontend.at").to_string(),
    ));
    out.push((
        "semantic_tree.at".to_string(),
        include_str!("../../../aac/semantics/semantic_tree.at").to_string(),
    ));
    assert_strict_handwritten_isolation(&out)?;
    Ok((bundle, out))
}

/// PLAN-1500 (M7 B1): default AACE frontend profile configuration.
pub const DEFAULT_AACE_FRONTEND_CONFIG: &str = "aac";

/// PLAN-1500 (M7 B1): the four handwritten syntax machine files retained on disk
/// solely for RACE/reference comparison until M8.5-E physical retirement, and
/// strictly excluded from every AACE default generated frontend closure.
pub const HANDWRITTEN_ISOLATED_SYNTAX_FILES: [&str; 4] = [
    "syntax_program.at",
    "syntax_lexer.at",
    "syntax_parse.at",
    "syntax_grammar_data.at",
];

const HANDWRITTEN_ISOLATED_IMPORTS: [&str; 5] = [
    "use app.syntax_program",
    "use app.syntax_lexer",
    "use app.syntax_parse",
    "use app.syntax_grammar_data",
    "use app.syntax_frontend",
];

/// PLAN-1500 (M7 B1) Strict Handwritten Isolation Gate:
/// verifies that an assembled AACE frontend closure contains:
///   1. All five required generated modules (`AACE_FRONTEND_FILES`),
///   2. ZERO of the four handwritten syntax machine files (`syntax_{program,lexer,parse,grammar_data}.at`)
///      and ZERO `syntax_frontend.at` legacy wrapper, and
///   3. ZERO imports of any handwritten syntax module anywhere in the closure.
/// Fails closed with a named `ERR_HANDWRITTEN_ISOLATION` error; never falls back silently.
pub fn assert_strict_handwritten_isolation(closure: &[(String, String)]) -> Result<(), String> {
    for required in AACE_FRONTEND_FILES {
        if !closure.iter().any(|(name, _)| name == required) {
            return Err(format!(
                "ERR_HANDWRITTEN_ISOLATION: missing required generated module `{required}` in AACE default closure"
            ));
        }
    }
    for (name, src) in closure {
        if HANDWRITTEN_ISOLATED_SYNTAX_FILES.contains(&name.as_str())
            || name == "syntax_frontend.at"
        {
            return Err(format!(
                "ERR_HANDWRITTEN_ISOLATION: forbidden handwritten syntax file `{name}` entered AACE default closure"
            ));
        }
        for line in src.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with("//") {
                continue;
            }
            for forbidden in HANDWRITTEN_ISOLATED_IMPORTS {
                if trimmed.starts_with(forbidden) {
                    return Err(format!(
                        "ERR_HANDWRITTEN_ISOLATION: closure module `{name}` imports forbidden handwritten module (`{trimmed}`)"
                    ));
                }
            }
        }
    }
    Ok(())
}

/// PLAN-1500 (M7 B1): assemble the default AACE frontend from the locked generated
/// five-module bundle (`DEFAULT_AACE_FRONTEND_CONFIG` = `"aac"`). Enforces strict
/// version/digest validation and the Strict Handwritten Isolation Gate, failing closed
/// with zero fallback to handwritten syntax files.
pub fn assemble_default_aace_frontend() -> Result<(ValidatedBundle, Vec<(String, String)>), String>
{
    let files = fixture_profile_files(DEFAULT_AACE_FRONTEND_CONFIG)?;
    assemble_default_aace_frontend_from_files(&files)
}

/// PLAN-1500 (M7 B1): assemble the default AACE frontend from caller-supplied
/// generated module files, enforcing strict contract/codec/version/SHA-256 checks
/// and the Strict Handwritten Isolation Gate (fail-closed, zero handwritten fallback).
pub fn assemble_default_aace_frontend_from_files(
    files: &[(String, String)],
) -> Result<(ValidatedBundle, Vec<(String, String)>), String> {
    let (bundle, closure) = assemble_profile_files(DEFAULT_AACE_FRONTEND_CONFIG, files)?;
    assert_strict_handwritten_isolation(&closure)?;
    Ok((bundle, closure))
}

/// PLAN-1500 (M7 B1): reusable file-based observe driver for prebuilt profile closures
/// (`prepare_m7_frontend_closures.rs` -> `m7_generated_frontend_default.rs`, zero implicit builds).
pub const M7_PROFILE_DRIVER_SOURCE: &str = r#"use app.paged.paged_new
use app.aace_frontend_rt.rt_str_to_paged_bytes
use app.aace_frontend_rt.paged_to_host_checked
use app.aace_frontend_rt.rt_int_to_str
use app.semantic_frontend.frontend_id
use app.semantic_frontend.frontend_grammar_name
use app.semantic_frontend.frontend_observe_semantic_source
use app.semantic_frontend.frontend_cst_canonical
use app.semantic_frontend.frontend_ast_canonical
use app.semantic_frontend.frontend_render_diagnostics
use std.env.get
use std.file.read_text
use std.file.write_text

fn host_src(s Str) List<List<int>> {
    let internal = rt_str_to_paged_bytes(s)
    var host = paged_new()
    let _n = paged_to_host_checked(internal, host)
    return host
}

fn main() int {
    let sample_path = get("M7_SAMPLE_FILE")
    let out_path = get("M7_OUT_FILE")
    let text = read_text(sample_path)
    var pg = List<int>.new()
    var meta = List<int>.new()
    meta.push(0)
    var trees = paged_new()
    var edges = paged_new()
    var decls = paged_new()
    var rows = paged_new()
    var diags = paged_new()
    var caps = paged_new()
    let src = host_src(text)
    let rc = frontend_observe_semantic_source(pg, 0, src, 0, 0, meta, trees, edges, decls, rows, diags, caps)
    let report = "FRONTEND=" + frontend_id() + "\nGRAMMAR=" + frontend_grammar_name() + "\nRC=" + rt_int_to_str(rc) + "\nCST\n" + frontend_cst_canonical(trees, edges, decls, meta.get(0)) + "DIAGS\n" + frontend_render_diagnostics(diags) + "AST\n" + frontend_ast_canonical(rows)
    return write_text(out_path, report)
}
"#;

/// Deterministic content digest over an assembled `(module_name, source)` closure.
pub fn closure_modules_sha256(closure: &[(String, String)]) -> String {
    let mut buf = Vec::new();
    for (name, src) in closure {
        buf.extend_from_slice(name.as_bytes());
        buf.push(0);
        buf.extend_from_slice(src.as_bytes());
        buf.push(0);
    }
    sha256_hex(&buf)
}

/// Assemble a strictly isolated generated profile closure with `M7_PROFILE_DRIVER_SOURCE`.
pub fn m7_profile_driver_closure(config: &str) -> Result<Vec<(String, String)>, String> {
    let files = fixture_profile_files(config)?;
    let (_bundle, mut closure) = assemble_profile_files(config, &files)?;
    assert_strict_handwritten_isolation(&closure)?;
    closure.push(("main.at".to_string(), M7_PROFILE_DRIVER_SOURCE.to_string()));
    assert_strict_handwritten_isolation(&closure)?;
    Ok(closure)
}

/// Assemble the real switched default AACE semantic compiler closure (`semantic_modules()`
/// + `SEMANTIC_DRIVER_SOURCE`) with strict handwritten isolation verified.
pub fn m7_semantic_default_closure() -> Result<Vec<(String, String)>, String> {
    let mut closure = crate::semantic_modules();
    closure.push((
        "main.at".to_string(),
        crate::SEMANTIC_DRIVER_SOURCE.to_string(),
    ));
    assert_strict_handwritten_isolation(&closure)?;
    Ok(closure)
}
