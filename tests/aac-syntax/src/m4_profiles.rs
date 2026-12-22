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

pub const AUTO_PARSER_COMMIT: &str = "2f7175cc5a991e90c59af199207451ae7d5a09db";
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
        bytes: 22191,
        sha256: "6774796128eb49be70c7fe69d080bd84c631b7681e30e4a63060d1f0b0eefe03",
    },
    LockedModule {
        name: "aace_gen_ast.at",
        bytes: 29384,
        sha256: "9f896cff3daee70927aa8eea3a864588c72d8fcc527fa76ef974ac56552a904d",
    },
    LockedModule {
        name: "aace_gen_kinds.at",
        bytes: 42679,
        sha256: "f04f13c7e0bd24846f4c6929c8d0ad1b9ec9dcf2409284de4b9a3e3dd916ac6e",
    },
    LockedModule {
        name: "aace_gen_lexer.at",
        bytes: 77712,
        sha256: "d0215bd781a364ff1d04924fa69398989f9ced549b9dc58431bbdbffd5e893e3",
    },
    LockedModule {
        name: "aace_gen_parser.at",
        bytes: 86400,
        sha256: "a448eae4ee47a3639de4e96db0355e2e20e5a1d1d84dae01422e0d22de08855b",
    },
];
const AUTO_FILES: &[LockedModule] = &[
    LockedModule {
        name: "aace_frontend_rt.at",
        bytes: 22214,
        sha256: "4a5720bc356a002abda7af6031d0637377b1820e591e2349931985e2569a4cda",
    },
    LockedModule {
        name: "aace_gen_ast.at",
        bytes: 29407,
        sha256: "5909be81d265b98c8a9f524db200d00e68fd48589eb487f0d7ecdd262d939cb7",
    },
    LockedModule {
        name: "aace_gen_kinds.at",
        bytes: 160324,
        sha256: "35ce876418f9b82537475f7f67cb048505956a4f937765f5deb5ed6e8e10b762",
    },
    LockedModule {
        name: "aace_gen_lexer.at",
        bytes: 83524,
        sha256: "d8ea558a6402878be4678127d6bdb7ea279c793da2a8fbcb3b83d37285b59f5d",
    },
    LockedModule {
        name: "aace_gen_parser.at",
        bytes: 258997,
        sha256: "c1bac44f0311d0891ed565d92c03819533e1f38e6e76b2aec047ffdb84a7b851",
    },
];
const AUTO_PLAIN_FILES: &[LockedModule] = &[
    LockedModule {
        name: "aace_frontend_rt.at",
        bytes: 22189,
        sha256: "0e8151405999b1b70aba5b1d92110598c7dec42cccfcd61f96a90c53ce6c6629",
    },
    LockedModule {
        name: "aace_gen_ast.at",
        bytes: 29382,
        sha256: "d06a7fc6101b0ebdf7b378c729fca77d0b367de0c4dd5005e0ee6fc21f91c097",
    },
    LockedModule {
        name: "aace_gen_kinds.at",
        bytes: 155658,
        sha256: "81b6183541806fa6e31bfab676fcb7b9d344209e9d8fc605cce69e633ac609dc",
    },
    LockedModule {
        name: "aace_gen_lexer.at",
        bytes: 83499,
        sha256: "c5323cf901330b17777d9c44fcc29b88e6ad33a25397d59d71ee224d5f720d65",
    },
    LockedModule {
        name: "aace_gen_parser.at",
        bytes: 256756,
        sha256: "ee171e6d3bd4169156bc18a40567fce160dd735717f74a9dd1a4370815dd89ce",
    },
];
const AAC_FILES: &[LockedModule] = &[
    LockedModule {
        name: "aace_frontend_rt.at",
        bytes: 22188,
        sha256: "c66f5d075f3aedf274d0f9bf321516b1318ec422653c156bdba00571339c186e",
    },
    LockedModule {
        name: "aace_gen_ast.at",
        bytes: 29381,
        sha256: "c7059b86a3f98b3bd6f3ea80a1e40d8a39dc5c7950d9ca4270ba2c07fcd4765b",
    },
    LockedModule {
        name: "aace_gen_kinds.at",
        bytes: 251698,
        sha256: "ea611f5f70171dce2cf1208ea78e5f0dd7251d631b4dbca9cc5ec707c444602d",
    },
    LockedModule {
        name: "aace_gen_lexer.at",
        bytes: 85416,
        sha256: "7a1e333b25a6b285e5c0a85ab28bcb5fb92274337d393819bd944d13437e7c41",
    },
    LockedModule {
        name: "aace_gen_parser.at",
        bytes: 472390,
        sha256: "4d1c31c1921de774363d826a0a87905f594a3b0b2709e8713c6b6a18133d395b",
    },
];
const CONFIG_FILES: &[LockedModule] = &[
    LockedModule {
        name: "aace_frontend_rt.at",
        bytes: 22219,
        sha256: "29cd099d16e0dbf18d83f467c27420010c808415f7f654e1c63946235c4bfbcf",
    },
    LockedModule {
        name: "aace_gen_ast.at",
        bytes: 29412,
        sha256: "d8a7c5f8ca1c28898f3112440015fd20c5cd87017fefac8511314ed7fecab0bd",
    },
    LockedModule {
        name: "aace_gen_kinds.at",
        bytes: 66900,
        sha256: "b60fb29b6759761cc79006f47fbf4dad1e56acde31000f2f1f523f93dfc41fc3",
    },
    LockedModule {
        name: "aace_gen_lexer.at",
        bytes: 78139,
        sha256: "57fd7a332f754bd3770e30990761faaa17af4bfadb4886f29a911b3c7dba9991",
    },
    LockedModule {
        name: "aace_gen_parser.at",
        bytes: 119955,
        sha256: "b97e861d9d9f3387df42f4338fcf29ff12fa5ae1429700e366398ce871f22459",
    },
];
const AGE_H0_FILES: &[LockedModule] = &[
    LockedModule {
        name: "aace_frontend_rt.at",
        bytes: 22204,
        sha256: "b8b6c6912d7cf6cf76699212e439d9e132c9470cfa746be31aa7742bf7420814",
    },
    LockedModule {
        name: "aace_gen_ast.at",
        bytes: 29397,
        sha256: "f717cc54a306ee8f8369715d7a4e71c6ab5cd47dce733c8c01a80d48331d44d9",
    },
    LockedModule {
        name: "aace_gen_kinds.at",
        bytes: 51649,
        sha256: "0bf7347d2d317c00603862c6144ceb929d4f602a15a85fcded65786602e52fd1",
    },
    LockedModule {
        name: "aace_gen_lexer.at",
        bytes: 77725,
        sha256: "02a0222458297e1cfff85e9b76ba839c0d891edb8a640750fd9f552bdb63e18f",
    },
    LockedModule {
        name: "aace_gen_parser.at",
        bytes: 101107,
        sha256: "c7513ce6aec724a1ac473ffeb9ba1f57c556433b7b73881ffb78cb76a0982b05",
    },
];
const AGE_COMPONENT_FILES: &[LockedModule] = &[
    LockedModule {
        name: "aace_frontend_rt.at",
        bytes: 22229,
        sha256: "d23b5dfadd3281eef967b6fae769c4c5c61ae39bdc053f92ae95e21b53cbe6f4",
    },
    LockedModule {
        name: "aace_gen_ast.at",
        bytes: 29422,
        sha256: "910d649f865c5cd9dfc53738967d05aa2d161f17ca18089988d5dcafc30b5214",
    },
    LockedModule {
        name: "aace_gen_kinds.at",
        bytes: 134827,
        sha256: "a6dc9e3a8be57a2253e3b6743759185552a170fdda7d02014e1c501f694211bb",
    },
    LockedModule {
        name: "aace_gen_lexer.at",
        bytes: 78548,
        sha256: "8b4872e10584e132a7056e9a0401051fe60c33399442be3576366ed59e7a8a30",
    },
    LockedModule {
        name: "aace_gen_parser.at",
        bytes: 235734,
        sha256: "d2a75015cb8ce4d628d103fb4b8e6ed84fd1843fea7cfa95b98549880a5897eb",
    },
];
const AGE_PACKAGE_FILES: &[LockedModule] = &[
    LockedModule {
        name: "aace_frontend_rt.at",
        bytes: 22227,
        sha256: "cea9ec81453e1f1bfb810065350e63610fe28b6ea8776927eed747710fd7e8a0",
    },
    LockedModule {
        name: "aace_gen_ast.at",
        bytes: 29420,
        sha256: "4ab9b669d417d5e1b9b9bf50648af72e94898ec6f73e19b5dcdda23a38109d6c",
    },
    LockedModule {
        name: "aace_gen_kinds.at",
        bytes: 187300,
        sha256: "395e16ab2565898c6820a6da92f08bdef9b16b208c046b8da59a47c0c44ad32d",
    },
    LockedModule {
        name: "aace_gen_lexer.at",
        bytes: 80905,
        sha256: "39c4ab5a10da05ab5b1c0d3c82fa27566eeacbe31e437a418dfd0af87419fa6b",
    },
    LockedModule {
        name: "aace_gen_parser.at",
        bytes: 289149,
        sha256: "de5817c4d9a3c566d8c67d14307c90fd9140ec1d32bc0cd0fd664b9ecc46d0cd",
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
        source_hash: "3fddc1cd5cdc9893421116549c4b2a510a5da62a398aaeb6b5c9273021cd9008",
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
        source_hash: "f8d2f63a6da7a7e0a0c030be2fd15ffc2b759b97cee3a2842151e6f678c46707",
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
        source_hash: "e4d16f72b75879f84e72b6e8e61b5212d026fffd93bae8aef61ccf23b712a31b",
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
        source_hash: "b27454d0549af2095f662735c9e3c03cbb7591a328dd49ef898a33dbd3f7b523",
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
        source_hash: "7153d50bf5b7ff2fd69fa054d7f2d7c69705893985a13d0c62fd178fd31a579e",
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
        source_hash: "4780a8d11b075379a609e200fba1226350f48856f3d9654e05c944c923fec04f",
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
        source_hash: "73643a5e5cda482571f1c29475f0ebe7a50fb362f45f7c12eb4d39dba938973f",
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
        source_hash: "a42d2c5f7b4e1d3bfff9f34f77096df144689546f79b1df7e55191b1e0719e63",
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
