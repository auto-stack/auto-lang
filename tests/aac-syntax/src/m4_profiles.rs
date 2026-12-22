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

pub const AACE_FRONTEND_FILES: [&str; 5] = [
    "aace_frontend_rt.at",
    "aace_gen_kinds.at",
    "aace_gen_lexer.at",
    "aace_gen_parser.at",
    "aace_gen_ast.at",
];

pub const AUTO_PARSER_COMMIT: &str = "288c0bc47c159399c80f51381b3cd1f3eb1642dd";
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
        bytes: 37669,
        sha256: "94bf714dd03151e3651a03f21bfd6cb4a4646c380eacfde9fc1eb1acedef31d6",
    },
    LockedModule {
        name: "aace_gen_ast.at",
        bytes: 33437,
        sha256: "2ef6484909c52b38b387a8c7260c20a319d025801653ddd654eb3c1e89b0c607",
    },
    LockedModule {
        name: "aace_gen_kinds.at",
        bytes: 42717,
        sha256: "982523b6e4236c6637defa310341ff6b66c07bbb47e40bc62559d351432b4d0f",
    },
    LockedModule {
        name: "aace_gen_lexer.at",
        bytes: 77712,
        sha256: "8c32d1eb694e660919e717ddaea72a05d65c20b250bb751639d18025e564e1d6",
    },
    LockedModule {
        name: "aace_gen_parser.at",
        bytes: 86400,
        sha256: "3b1065bc0564e9bfa8f2dea6704c7ef241e54d72107650216e1d26a4ce9760b3",
    },
];
const AUTO_FILES: &[LockedModule] = &[
    LockedModule {
        name: "aace_frontend_rt.at",
        bytes: 37692,
        sha256: "ec26d0139c102c754b95a1b248ba7c7ddbc7d27e292212c0f51f439f51ef2dbf",
    },
    LockedModule {
        name: "aace_gen_ast.at",
        bytes: 33460,
        sha256: "b8dfe7e960687f7b7d57986ae3f15f9263ff5d46e3c0821bd7111971ed5f0f4b",
    },
    LockedModule {
        name: "aace_gen_kinds.at",
        bytes: 160362,
        sha256: "165dc42074254374a279d9413717ee57504c10d02b919362d5088b35a607e277",
    },
    LockedModule {
        name: "aace_gen_lexer.at",
        bytes: 83524,
        sha256: "a5fe4952facfed4b80e4425e0455149bb5d8f7033617371882868f62fc1f061e",
    },
    LockedModule {
        name: "aace_gen_parser.at",
        bytes: 258997,
        sha256: "2a6c854615fe8cb62e82244f3aa3c0665264f4179c96214aeb3da792025afb0b",
    },
];
const AUTO_PLAIN_FILES: &[LockedModule] = &[
    LockedModule {
        name: "aace_frontend_rt.at",
        bytes: 37667,
        sha256: "76dc544056d06097719c6878c1d57c27b03bc561824a7d65e3d95730c38c5aef",
    },
    LockedModule {
        name: "aace_gen_ast.at",
        bytes: 33435,
        sha256: "0c1515a6346bf7ce06fd207336f81c5c0b846ed4ebb9e0bd834f988fc5a67c5e",
    },
    LockedModule {
        name: "aace_gen_kinds.at",
        bytes: 155696,
        sha256: "beb3e4502b166699282d03e5c40cf8b4179ddac78449d6ed5472bba922b2e90f",
    },
    LockedModule {
        name: "aace_gen_lexer.at",
        bytes: 83499,
        sha256: "bf5e8d6655345f7768d0286c5148245991687609279045d6213685ed4b68f195",
    },
    LockedModule {
        name: "aace_gen_parser.at",
        bytes: 256756,
        sha256: "41035f1236eb5abf77609bc598355ed103d7390227ab482b109f025c0d73d6e4",
    },
];
const AAC_FILES: &[LockedModule] = &[
    LockedModule {
        name: "aace_frontend_rt.at",
        bytes: 37666,
        sha256: "81a55520904a77bcc110bdf4677792b7b016437da858f45b4eb967e42b58e42e",
    },
    LockedModule {
        name: "aace_gen_ast.at",
        bytes: 33434,
        sha256: "901ac00b0898b6fbecef2c8ae20164a976c058443587d50ddc4a3c632622eff8",
    },
    LockedModule {
        name: "aace_gen_kinds.at",
        bytes: 251736,
        sha256: "581549f7edd9399ed594667f7451e2404cc0c52f084ab20e11c557368d34e3fa",
    },
    LockedModule {
        name: "aace_gen_lexer.at",
        bytes: 85416,
        sha256: "88b21f44625e12cc0dc26d6d80974338c1cb701371c7580e2626053f05fc8e28",
    },
    LockedModule {
        name: "aace_gen_parser.at",
        bytes: 472390,
        sha256: "fc43a5beabcd2e54a1cbffb724f3dfffa00179d1884005bdef163dc53ec3213d",
    },
];
const CONFIG_FILES: &[LockedModule] = &[
    LockedModule {
        name: "aace_frontend_rt.at",
        bytes: 37697,
        sha256: "16d6f6cf718694b07b1dcbe7d806469738d60b85cc63c7fb1b54e7e0e15401ef",
    },
    LockedModule {
        name: "aace_gen_ast.at",
        bytes: 33465,
        sha256: "3f41a37ddc3a183610042aed666ce59853cf5fe4beeaa6247ce6b2b0590d1ba2",
    },
    LockedModule {
        name: "aace_gen_kinds.at",
        bytes: 66938,
        sha256: "f774adc5c766b096d64f1d5f8db9584b9bc4370bee5e1a3d7768ad0bda9c809e",
    },
    LockedModule {
        name: "aace_gen_lexer.at",
        bytes: 78139,
        sha256: "ed452348f0f9b91c4565ef9513880e26b7549c0c5fa374347a2961daded72787",
    },
    LockedModule {
        name: "aace_gen_parser.at",
        bytes: 119955,
        sha256: "ccb41457181dc1cd763e42792cee1c4654b3b27013168edb657936fd43f68c57",
    },
];
const AGE_H0_FILES: &[LockedModule] = &[
    LockedModule {
        name: "aace_frontend_rt.at",
        bytes: 37682,
        sha256: "dca407146ec198b39bf81f02aef4f7b402ecbaf05dcf7e96dbd5dca0da53bce6",
    },
    LockedModule {
        name: "aace_gen_ast.at",
        bytes: 33450,
        sha256: "dcb5d73041b3cadcddab72c7beefd48850ba1a2a688075a890832beed6fadaa6",
    },
    LockedModule {
        name: "aace_gen_kinds.at",
        bytes: 51687,
        sha256: "d9893c808fdea9f23cc1ac32c90d52b7b825206b893a78abe814beb3cff59720",
    },
    LockedModule {
        name: "aace_gen_lexer.at",
        bytes: 77725,
        sha256: "b033fd5271e77c332cbe407ea44330e7f3eef89aa0d5950a525123ffe252cbe4",
    },
    LockedModule {
        name: "aace_gen_parser.at",
        bytes: 101107,
        sha256: "745ce633c10ff269fcfa827d6ac91ca134051082a0faaaaeaf9620cb7fe5a06b",
    },
];
const AGE_COMPONENT_FILES: &[LockedModule] = &[
    LockedModule {
        name: "aace_frontend_rt.at",
        bytes: 37707,
        sha256: "43411b39211e380c76250c55a88b6f282dc6211d5648527c673f0fc3b8c0643d",
    },
    LockedModule {
        name: "aace_gen_ast.at",
        bytes: 33475,
        sha256: "a77e349f96f19a066bae23823db29659b66b2c09218266bed2010e4619ea325b",
    },
    LockedModule {
        name: "aace_gen_kinds.at",
        bytes: 134865,
        sha256: "f8d6b5011879c1691a8398fa9247f7923640587631dbf63cc820386175a10a16",
    },
    LockedModule {
        name: "aace_gen_lexer.at",
        bytes: 78548,
        sha256: "d2f7d583da7edf6d0f77f142e5cfe6c4d779570396bbf8b155c6c58a7ecf7bac",
    },
    LockedModule {
        name: "aace_gen_parser.at",
        bytes: 235734,
        sha256: "6af185115add98b543bedc2797de2fc4715aa614f5a0c18f86595bd5175e640f",
    },
];
const AGE_PACKAGE_FILES: &[LockedModule] = &[
    LockedModule {
        name: "aace_frontend_rt.at",
        bytes: 37705,
        sha256: "fcac723f9be51f69b0fe0a78cee26c42fd1192974a10dcbbea697f1d4c381228",
    },
    LockedModule {
        name: "aace_gen_ast.at",
        bytes: 33473,
        sha256: "00674bb5cfc6a87f4c32ed5532ef1e0c471d169e284c87c3e225210da0a3f480",
    },
    LockedModule {
        name: "aace_gen_kinds.at",
        bytes: 187338,
        sha256: "cd844994282466de74666d6129b82307642b773b0092c28a6d6ea42dd6d6e826",
    },
    LockedModule {
        name: "aace_gen_lexer.at",
        bytes: 80905,
        sha256: "c6d5a92001014f129553e9317c517adf40c177a0e4ef57bdd01e579f4bd3ea5b",
    },
    LockedModule {
        name: "aace_gen_parser.at",
        bytes: 289149,
        sha256: "9399b8f981d3603ff31923832edcf5202046f3858ee156f0e514dbd6e0b7b046",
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
        source_hash: "e44f0323e286392c6026a512b37ec4eb9a31bf7907642455b0b2e9b96981ede3",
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
        source_hash: "e3bb217e5581e3c1f30c81975fcc04aec219b66ed12b4be9295b8e807a5cfea1",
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
        source_hash: "8dd7f3795800297c5552f650d5a328f2957c2239c595291be98d63e51f70dded",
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
        source_hash: "50478061d51401f467dfcb8d39da6f365fe81504748bd9a692a1dd717dfa23aa",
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
        source_hash: "4f7b33ed04dd75346cb0397563585025c3cab428ed737bb2cce6e44341ff44bf",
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
        source_hash: "082a5d54166d3d97bc6f4aadb53165a35c2a0b8b1aa9305281393a6c589f6e4b",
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
        source_hash: "2b211c30feb17ee3f8d9e14c292de4b8f7610fbdc28f81dc77ac8d20ceaa0eac",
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
        source_hash: "770b902518546a0d1dcf3dd44b52d6d7514cb702dec34aab6759c12e6ecb9f65",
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
    // Per-file bytes and SHA-256 against the locked manifest.
    for expected in locked.files {
        let (_, src) = files
            .iter()
            .find(|(n, _)| n == expected.name)
            .ok_or_else(|| format!("missing locked module `{}`", expected.name))?;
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
