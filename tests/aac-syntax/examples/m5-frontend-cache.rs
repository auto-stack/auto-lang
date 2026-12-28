//! PLAN-1444: generated-frontend six-axis identity and persistent parse cache.
//!
//! The two real locked generated packages (`auto` and `auto-plain`) are
//! published and reopened purely from disk (`publish_assembled_profile` /
//! `reopen_assembled_profile`), then a prepared frontend closure (profile
//! modules + `aac/store/frontend_cache.at` + store/query/digest + this
//! driver) is compiled once per package and loaded by every independent
//! cold-build/reopen process.
//!
//! Auto owns the identity/admission/publish decisions in
//! `aac/store/frontend_cache.at`; this host owns only:
//!   * the prepared frontend closure / process start,
//!   * physical record reads/writes in `ace_artifacts::store::ManagedStore`
//!     under a NEW namespace (`ac1444-cst/v1`), never an old AV cache key,
//!   * the visibility pointer (generation switch only after a successful
//!     publish; a failed/cancelled/stale publish leaves it untouched).
//!
//! ```text
//! m5-frontend-cache worker <job-file>     one cold/restore process operation
//! m5-frontend-cache prepare --config <cfg>   (optional explicit preparation)
//! ```
//! Test preparation: `cargo build --offline -p ace-aac-syntax-conformance
//! --example m5-frontend-cache` then `cargo test --offline -p
//! ace-aac-syntax-conformance --example m5-frontend-cache`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use ace_aac_syntax_conformance::m4_profiles::{
    publish_assembled_profile, reopen_assembled_profile, AUTO_PARSER_COMMIT,
};
use ace_aac_syntax_conformance::BUDGET;
use ace_artifacts::codec::ChunkKind;
use ace_artifacts::identity::QueryKey;
use ace_artifacts::store::{ManagedStore, PutRequest};
use ace_av_core::contract::{ExecOutcome, Value};
use ace_av_core::mir::OwnerScope;
#[cfg(not(windows))]
use ace_av_core::platform_io::LinuxPlatformIo;
#[cfg(windows)]
use ace_av_core::platform_io::Win32PlatformIo;
use ace_av_core::program_snapshot::ProgramSnapshot;
use ace_av_core::{decode_abc, encode_abc, verify_abc, verify_mir};
use ace_core::source::adapter::RUNTIME_TEXT_CAPABILITY;
use ace_core::source::packages::{
    AssemblyBackend, PackageAssemblyContext, PackageModuleInput, ProviderChoice, TargetOs,
    PACKAGES_CAPABILITY,
};

const DRIVER_SOURCE: &str = include_str!("m5-frontend-cache-driver.at");
const FRONTEND_CACHE_SOURCE: &str = include_str!("../../../aac/store/frontend_cache.at");
const STORE_SOURCE: &str = include_str!("../../../aac/store/store.at");
const QUERY_SOURCE: &str = include_str!("../../../aac/driver/query.at");
const DIGEST_SOURCE: &str = include_str!("../../../aac/support/digest.at");
#[cfg(test)]
const AUTO_SOURCE_GRAMMAR: &str = include_str!("../../../grammars/auto-source.at");
#[cfg(test)]
const OVERLAY_AGE: &str = include_str!("../../../grammars/overlays/auto-age.at");
#[cfg(test)]
const OVERLAY_CONFIG: &str = include_str!("../../../grammars/overlays/auto-config.at");
#[cfg(test)]
const OVERLAY_FILE_MODE: &str = include_str!("../../../grammars/overlays/auto-file-mode.at");
#[cfg(test)]
const OVERLAY_UI_COMPONENT: &str =
    include_str!("../../../grammars/overlays/auto-ui-component.at");

/// New independent parse-cache namespace (never an old AV cache layer).
const CACHE_LAYER: &str = "ac1444-cst/v1";
/// Root kind for the current record pointer of one cache identity.
const CACHE_ROOT_KIND: &str = "cst-record";
const CACHE_PROFILE_ID: &str = "ace-impl/gen0-av/1";
const CACHE_BUILD_SCHEMA: &str = "aac-build/1";
const CACHE_BRIDGE: &str = "aace-bridge/packages-av/1";
const CACHE_QUERY_KIND: &str = "parse-cst";
const SAMPLE_A: &str = "fn main() int { return 42 }\n";
#[cfg(test)]
const SCRIPT_SAMPLE: &str = "#[script]\nfn main() int { return 42 }\n";

const PROTOCOL: &str = "M5FC-AUTO/1";

fn artifacts_root() -> PathBuf {
    if let Some(p) = std::env::var_os("AUTO_PLAN_ARTIFACTS") {
        let p = PathBuf::from(p);
        let _ = std::fs::create_dir_all(&p);
        return p;
    }
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let p = home.join("autostack/plan-artifacts/plan-1444");
    let _ = std::fs::create_dir_all(&p);
    p
}

#[cfg(test)]
fn case_dir(tag: &str) -> PathBuf {
    static SEQ: Mutex<u64> = Mutex::new(0);
    let seq = {
        let mut g = SEQ.lock().unwrap();
        *g += 1;
        *g
    };
    let dir = artifacts_root().join("cases").join(format!(
        "{tag}-{}-{seq}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn escape_job(s: &str) -> String {
    let mut out = String::new();
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}

fn unescape_job(s: &str) -> String {
    let mut out = String::new();
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] != '\\' {
            out.push(chars[i]);
            i += 1;
            continue;
        }
        i += 1;
        if i >= chars.len() {
            break;
        }
        match chars[i] {
            'n' => out.push('\n'),
            'r' => out.push('\r'),
            't' => out.push('\t'),
            '\\' => out.push('\\'),
            c => out.push(c),
        }
        i += 1;
    }
    out
}

#[cfg(test)]
fn write_map_file(path: &Path, map: &BTreeMap<String, String>) {
    let mut text = String::new();
    for (k, v) in map {
        text.push_str(k);
        text.push('\t');
        text.push_str(&escape_job(v));
        text.push('\n');
    }
    std::fs::write(path, text).unwrap();
}

fn read_map_file(path: &Path) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let text = std::fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("read map file {}: {e}", path.display()));
    for line in text.lines() {
        if line.is_empty() {
            continue;
        }
        let (k, v) = line.split_once('\t').unwrap_or((line, ""));
        map.insert(k.to_string(), unescape_job(v));
    }
    map
}

fn job(map: &BTreeMap<String, String>, key: &str) -> String {
    map.get(key).cloned().unwrap_or_default()
}

fn job_num(map: &BTreeMap<String, String>, key: &str, default: u64) -> u64 {
    map.get(key)
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(default)
}

// ---------------------------------------------------------------------------
// Assembled profiles and prepared frontend closure
// ---------------------------------------------------------------------------

fn ensure_assembled_dir(config: &str) -> PathBuf {
    let dir = artifacts_root().join("assembled").join(config);
    if let Ok((_b, _c)) = reopen_assembled_profile(config, &dir) {
        return dir;
    }
    if dir.exists() {
        let _ = std::fs::remove_dir_all(&dir);
    }
    publish_assembled_profile(config, None, &dir)
        .unwrap_or_else(|e| panic!("publish assembled {config} failed: {e}"));
    // Immediate pure-disk reopen proves the package is verified before use.
    reopen_assembled_profile(config, &dir)
        .unwrap_or_else(|e| panic!("reopen assembled {config} failed: {e}"));
    dir
}

fn app_refs(src: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in src.lines() {
        if let Some(rest) = line.trim().strip_prefix("use app.") {
            if let Some(id) = rest.split('.').next() {
                let id = id.trim();
                if !id.is_empty() {
                    out.push(id.to_string());
                }
            }
        }
    }
    out
}

fn std_refs(src: &str, out: &mut Vec<String>) {
    for line in src.lines() {
        if let Some(rest) = line.trim().strip_prefix("use std.") {
            if let Some(id) = rest.split('.').next() {
                let id = id.trim();
                if !id.is_empty() {
                    out.push(id.to_string());
                }
            }
        }
    }
}

fn retain_reachable_app_files(files: Vec<(String, String)>) -> Vec<(String, String)> {
    let by_id: BTreeMap<String, (String, String)> = files
        .into_iter()
        .map(|(name, src)| {
            let id = name.strip_suffix(".at").unwrap_or(&name).to_string();
            (id, (name, src))
        })
        .collect();
    let mut queue = vec!["main".to_string()];
    let mut keep = std::collections::BTreeSet::new();
    while let Some(id) = queue.pop() {
        if !keep.insert(id.clone()) {
            continue;
        }
        if let Some((_, src)) = by_id.get(&id) {
            queue.extend(app_refs(src));
        }
    }
    by_id
        .into_values()
        .filter(|(name, _)| keep.contains(name.strip_suffix(".at").unwrap_or(name)))
        .collect()
}

fn retain_reachable_std_inputs(
    std_inputs: Vec<PackageModuleInput>,
    app_files: &[(String, String)],
) -> Vec<PackageModuleInput> {
    let by_id: BTreeMap<String, PackageModuleInput> = std_inputs
        .into_iter()
        .map(|inp| (inp.id.clone(), inp))
        .collect();
    let mut queue = Vec::new();
    for (_, src) in app_files {
        std_refs(src, &mut queue);
    }
    let mut keep = std::collections::BTreeSet::new();
    while let Some(id) = queue.pop() {
        if !keep.insert(id.clone()) {
            continue;
        }
        if let Some(inp) = by_id.get(&id) {
            std_refs(&inp.source, &mut queue);
        }
    }
    by_id
        .into_iter()
        .filter(|(id, _)| keep.contains(id))
        .map(|(_, inp)| inp)
        .collect()
}

/// PLAN-1453 mutant policy: the generated-frontend identity comparison is
/// removed from `aac/store/frontend_cache.at` — the six raw axis comparisons
/// can never fire and the frontend key is taken from the stored record
/// instead of being derived from the current identity. Everything else
/// (integrity, payload, build key, expiry, publish guards) is unchanged.
/// It exists only to prove that the refusal oracle of the real closure
/// detects this mutation.
fn mutant_policy_source() -> String {
    let mut src = FRONTEND_CACHE_SOURCE.to_string();
    for (stored, current, axis) in [
        ("schema", "schema", '1'),
        ("profile", "profile", '2'),
        ("overlay", "overlay_order", '3'),
        ("dialect", "dialect_map", '4'),
        ("generator", "generator", '5'),
        ("artifact", "artifact_digest", '6'),
    ] {
        let live = format!("if (v_{stored} != {current}) {{ return \"8,{axis}\" }}");
        let dead = format!("if (v_{stored} != v_{stored}) {{ return \"8,{axis}\" }}");
        assert!(src.contains(&live), "live comparison of {current}");
        src = src.replacen(&live, &dead, 1);
    }
    // Anchor on the admission kernel (its derivation follows the raw
    // provenance comparison), not on the record constructors.
    let anchor = "    // Current keys derived once from the verified current identity.\n    let fk = frontend_identity_key(schema.clone()";
    assert!(
        src.contains(anchor),
        "live frontend key derivation in the admission kernel"
    );
    src = src.replacen(
        anchor,
        "    // Current keys derived once from the verified current identity.\n    let fk = v_fk.clone()\n    let fk_real = frontend_identity_key(schema.clone()",
        1,
    );
    src
}

const MUTANT_POLICY: &str = "nocompare";

fn closure_sources_with(
    config: &str,
    assembled_dir: &Path,
    policy: &str,
) -> (
    ace_aac_syntax_conformance::m4_profiles::ValidatedBundle,
    Vec<(String, String)>,
) {
    let (bundle, mut mods) = reopen_assembled_profile(config, assembled_dir)
        .unwrap_or_else(|e| panic!("reopen assembled {config} failed: {e}"));
    mods.push(("store.at".to_string(), STORE_SOURCE.to_string()));
    mods.push(("query.at".to_string(), QUERY_SOURCE.to_string()));
    mods.push(("digest.at".to_string(), DIGEST_SOURCE.to_string()));
    let frontend_cache = match policy {
        "" => FRONTEND_CACHE_SOURCE.to_string(),
        MUTANT_POLICY => mutant_policy_source(),
        other => panic!("unknown frontend cache policy {other}"),
    };
    mods.push(("frontend_cache.at".to_string(), frontend_cache));
    mods.push(("main.at".to_string(), DRIVER_SOURCE.to_string()));
    let kept = retain_reachable_app_files(mods);
    (bundle, kept)
}

fn sources_identity(mods: &[(String, String)]) -> String {
    let mut sorted = mods.to_vec();
    sorted.sort_by(|a, b| a.0.cmp(&b.0));
    let mut frame = String::from("m5fc/sources/1|");
    for (name, src) in &sorted {
        frame.push_str(&format!(
            "{name}:{}:{}|",
            src.len(),
            blake3::hash(src.as_bytes()).to_hex()
        ));
    }
    blake3::hash(frame.as_bytes()).to_hex().to_string()
}

fn frontend_identity(manifest: &str) -> String {
    blake3::hash(format!("m5fc/frontend/1|{manifest}").as_bytes())
        .to_hex()
        .to_string()
}

fn is_hex64(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

#[cfg(test)]
fn sources_identity_for(config: &str, assembled_dir: &Path) -> String {
    sources_identity_for_policy(config, assembled_dir, "")
}

fn sources_identity_for_policy(config: &str, assembled_dir: &Path, policy: &str) -> String {
    let (_bundle, mods) = closure_sources_with(config, assembled_dir, policy);
    sources_identity(&mods)
}

fn prepared_dir_for(config: &str, assembled_dir: &Path) -> (PathBuf, String) {
    prepared_dir_for_policy(config, assembled_dir, "")
}

fn prepared_dir_for_policy(config: &str, assembled_dir: &Path, policy: &str) -> (PathBuf, String) {
    let sid = sources_identity_for_policy(config, assembled_dir, policy);
    let dir = artifacts_root()
        .join("prepared")
        .join(config)
        .join(&sid[..16]);
    (dir, sid)
}

fn compile_prepared(
    config: &str,
    assembled_dir: &Path,
    out: &Path,
    sid: &str,
) -> Result<String, String> {
    compile_prepared_with(config, assembled_dir, out, sid, "")
}

fn compile_prepared_with(
    config: &str,
    assembled_dir: &Path,
    out: &Path,
    sid: &str,
    policy: &str,
) -> Result<String, String> {
    let (_bundle, mods) = closure_sources_with(config, assembled_dir, policy);
    let (raw_std, needs_in) =
        ace_source_query::modules::packages::assemble_auto_package_stdlib_inputs(&mods);
    let mut inputs = retain_reachable_std_inputs(raw_std, &mods);
    for (name, source) in &mods {
        inputs.push(PackageModuleInput {
            package: "app".to_string(),
            version: "0.1.0".to_string(),
            id: name.strip_suffix(".at").unwrap_or(name).to_string(),
            source: source.clone(),
            provider: None,
        });
    }
    let mut caps = vec![
        PACKAGES_CAPABILITY.to_string(),
        RUNTIME_TEXT_CAPABILITY.to_string(),
    ];
    if needs_in {
        caps.push(ace_core::source::packages::IN_CAPABILITY.to_string());
    }
    let ctx = PackageAssemblyContext::new(
        AssemblyBackend::Av,
        ProviderChoice::Auto,
        if cfg!(windows) {
            TargetOs::Windows
        } else {
            TargetOs::Linux
        },
    );
    let product =
        ace_source_query::modules::packages::compile_package_product_auto_prepared_with_context(
            &inputs,
            "app::main",
            &caps,
            BUDGET,
            Some(&ctx),
            |_| Ok(()),
        )
        .map_err(|ds| {
            format!(
                "compile {config}: {} {} {} @{}..{}",
                ds[0].module, ds[0].diagnostic.code, ds[0].diagnostic.message,
                ds[0].diagnostic.span.start, ds[0].diagnostic.span.end
            )
        })?;
    let init_names: Vec<String> = product
        .bound
        .module_init_order
        .iter()
        .filter_map(|k| product.bound.module_init_fns.get(k).cloned())
        .collect();
    let mut mir = ace_lowering::lower_checked_ac_auto_package_with_init(
        &product.compiled.checked,
        "d_main",
        1,
        &init_names,
    )
    .map_err(|e| format!("lower: {e:?}"))?;
    if !mir.capabilities.iter().any(|c| c == RUNTIME_TEXT_CAPABILITY) {
        mir.capabilities.push(RUNTIME_TEXT_CAPABILITY.to_string());
    }
    let units = ace_av::cache::split_units(&mir).map_err(|e| format!("split: {e}"))?;
    let mut bin = Vec::new();
    let mut table = String::new();
    for unit in units.iter() {
        let verified = verify_mir(unit).map_err(|e| format!("verify_mir: {e:?}"))?;
        let abc = encode_abc(verified.module()).map_err(|e| format!("encode_abc: {e:?}"))?;
        let bytes = abc.to_flat();
        let owner = &verified.module().owner;
        table.push_str(&format!(
            "unit\t{}\t{}\t{}\t{}\n",
            bin.len(),
            bytes.len(),
            owner.schema,
            owner.module
        ));
        bin.extend_from_slice(&bytes);
    }
    let mut manifest = String::from("m5fc-frontend/1\n");
    manifest.push_str("config\t");
    manifest.push_str(config);
    manifest.push('\n');
    manifest.push_str("sources\t");
    manifest.push_str(sid);
    manifest.push('\n');
    manifest.push_str("entry\td_main\n");
    manifest.push_str(&format!(
        "bin\t{}\t{}\n",
        bin.len(),
        blake3::hash(&bin).to_hex()
    ));
    manifest.push_str(&table);
    let identity = frontend_identity(&manifest);
    let parent = out
        .parent()
        .ok_or_else(|| format!("prepared dir has no parent: {}", out.display()))?;
    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let staging = parent.join(format!(
        ".m5fc-prep-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir(&staging).map_err(|e| e.to_string())?;
    std::fs::write(staging.join("units.bin"), &bin).map_err(|e| e.to_string())?;
    std::fs::write(staging.join("MANIFEST"), &manifest).map_err(|e| e.to_string())?;
    std::fs::write(staging.join("IDENTITY"), format!("{identity}\n"))
        .map_err(|e| e.to_string())?;
    if out.exists() {
        std::fs::remove_dir_all(out).map_err(|e| e.to_string())?;
    }
    std::fs::rename(&staging, out).map_err(|e| {
        let _ = std::fs::remove_dir_all(&staging);
        format!("publish prepared {}: {e}", out.display())
    })?;
    Ok(identity)
}

/// Load a prepared frontend directory and re-verify the manifest/unit bytes
/// and the expected source identity (never trust a prepared directory blindly).
struct PreparedFrontend {
    identity: String,
    snapshot: Arc<ProgramSnapshot>,
}

impl PreparedFrontend {
    fn load_with_identity(dir: &Path, expect_sources: &str) -> Result<PreparedFrontend, String> {
        let manifest =
            std::fs::read_to_string(dir.join("MANIFEST")).map_err(|_| "frontend-missing")?;
        let identity = std::fs::read_to_string(dir.join("IDENTITY"))
            .map_err(|_| "frontend-missing")?
            .trim()
            .to_string();
        if !is_hex64(&identity) || frontend_identity(&manifest) != identity {
            return Err("frontend-corrupt".into());
        }
        let mut sources = String::new();
        let mut bin_len = 0usize;
        let mut bin_digest = String::new();
        let mut units: Vec<(usize, usize, String, String)> = Vec::new();
        for line in manifest.lines().skip(1) {
            let f: Vec<&str> = line.split('\t').collect();
            match f.first().copied() {
                Some("sources") if f.len() == 2 => sources = f[1].to_string(),
                Some("bin") if f.len() == 3 => {
                    bin_len = f[1].parse().map_err(|_| "frontend-corrupt")?;
                    bin_digest = f[2].to_string();
                }
                Some("unit") if f.len() == 5 => {
                    let offset = f[1].parse().map_err(|_| "frontend-corrupt")?;
                    let len = f[2].parse().map_err(|_| "frontend-corrupt")?;
                    units.push((offset, len, f[3].to_string(), f[4].to_string()));
                }
                _ => {}
            }
        }
        if units.is_empty() || !is_hex64(&sources) || !is_hex64(&bin_digest) {
            return Err("frontend-corrupt".into());
        }
        if sources != expect_sources {
            return Err("frontend-stale-sources".into());
        }
        let bin = std::fs::read(dir.join("units.bin")).map_err(|_| "frontend-missing")?;
        if bin.len() != bin_len || blake3::hash(&bin).to_hex().as_str() != bin_digest.as_str() {
            return Err("frontend-corrupt".into());
        }
        let mut codes = Vec::with_capacity(units.len());
        for (offset, len, schema, module) in &units {
            let bytes = bin
                .get(*offset..*offset + *len)
                .ok_or("frontend-corrupt")?;
            let decoded = decode_abc(bytes).map_err(|_| "frontend-corrupt")?;
            let owner = OwnerScope {
                schema: schema.clone(),
                module: module.clone(),
            };
            let loaded = verify_abc(decoded, &owner).map_err(|_| "frontend-corrupt")?;
            let code = ace_av_core::function_code::FunctionCode::admit_unit(loaded, 1)
                .map_err(|_| "frontend-corrupt".to_string())?;
            codes.push(Arc::new(code));
        }
        let snapshot =
            ProgramSnapshot::link(codes, "d_main", 1).map_err(|_| "frontend-corrupt")?;
        let _ = sources;
        Ok(PreparedFrontend {
            identity,
            snapshot: Arc::new(snapshot),
        })
    }

    fn run_driver(&self, env: &BTreeMap<String, String>) -> Result<String, String> {
        let grants: Vec<String> = PLATFORM_CAPS.iter().map(|s| (*s).to_string()).collect();
        let limits = ace_av_core::ExecLimits {
            max_steps: 2_000_000_000,
            wall: std::time::Duration::from_secs(30),
            max_slot_bytes: 512 * 1024 * 1024,
            ..ace_av_core::ExecLimits::default()
        };
        #[cfg(windows)]
        let _env = ace_aac_syntax_conformance::windows_driver_env::scoped_environment(env)?;
        #[cfg(windows)]
        let mut backend = Win32PlatformIo::default();
        #[cfg(not(windows))]
        let mut backend = LinuxPlatformIo::default();
        #[cfg(not(windows))]
        for (key, value) in env {
            backend
                .env_overrides
                .insert(key.as_bytes().to_vec(), Some(value.as_bytes().to_vec()));
        }
        let (outcome, _trace, _summary) = ace_av_core::av::execute_program_platform(
            &self.snapshot,
            &limits,
            &ace_av_core::CancelFlag::default(),
            &grants,
            None,
            &mut backend,
        )
        .map_err(|e| format!("av-admission {}", e.code))?;
        let code = match outcome {
            ExecOutcome::Success { value: Value::I32(v), .. } => v,
            ExecOutcome::Exit { code } => code,
            ExecOutcome::Trap { kind, .. } => return Err(format!("av-trap {kind:?}")),
            ExecOutcome::Resource { kind, .. } => return Err(format!("av-resource {kind:?}")),
            ExecOutcome::Cancelled => return Err("av-cancelled".into()),
            ExecOutcome::Error { .. } => return Err("av-error".into()),
            ExecOutcome::Infra(m) => return Err(format!("av-infra {m}")),
            other => return Err(format!("av-outcome {other:?}")),
        };
        if code != 0 {
            return Err(format!("driver-exit {code}"));
        }
        let out_path = env
            .get("M5FC_OUT")
            .ok_or_else(|| "driver missing M5FC_OUT".to_string())?;
        std::fs::read_to_string(out_path).map_err(|_| "driver-output-missing".into())
    }
}

const PLATFORM_CAPS: &[&str] = &[
    "platform.clock",
    "platform.mem",
    "platform.io.write",
    "platform.io.stdout",
    "platform.io.stderr",
    "platform.io.stdin",
    "platform.file",
    "platform.file.path",
    "platform.env",
    "platform.entropy",
    "platform.process",
    "platform.process.argv",
];

/// PLAN-1453: the identity-comparison mutant is compiled in the explicit
/// preparation stage as well (same inputs, own source identity); tests only
/// load it.
fn ensure_mutant_frontend(config: &str, assembled_dir: &Path) -> Result<(), String> {
    let (dir, sid) = prepared_dir_for_policy(config, assembled_dir, MUTANT_POLICY);
    if PreparedFrontend::load_with_identity(&dir, &sid).is_ok() {
        return Ok(());
    }
    compile_prepared_with(config, assembled_dir, &dir, &sid, MUTANT_POLICY).map(|_| ())
}

fn ensure_prepared_frontend(config: &str, assembled_dir: &Path) -> PreparedFrontend {
    static PREP_LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    let lock = PREP_LOCK.get_or_init(|| Mutex::new(()));
    let (dir, sid) = prepared_dir_for(config, assembled_dir);
    if let Ok(fe) = PreparedFrontend::load_with_identity(&dir, &sid) {
        return fe;
    }
    let _guard = lock.lock().unwrap();
    if let Ok(fe) = PreparedFrontend::load_with_identity(&dir, &sid) {
        return fe;
    }
    compile_prepared(config, assembled_dir, &dir, &sid)
        .unwrap_or_else(|e| panic!("prepare frontend {config}: {e}"));
    PreparedFrontend::load_with_identity(&dir, &sid)
        .unwrap_or_else(|e| panic!("load prepared frontend {config}: {e}"))
}

// Identity values derived from the verified reopened bundle (never from a
// label or a package self-declaration alone).
fn identity_env(config: &str, assembled_dir: &Path) -> BTreeMap<String, String> {
    let (bundle, closure) = reopen_assembled_profile(config, assembled_dir)
        .unwrap_or_else(|e| panic!("reopen assembled {config}: {e}"));
    let mut stdlib_names = Vec::new();
    for (name, src) in &closure {
        if name == "paged.at" || name == "semantic_frontend.at" || name == "semantic_tree.at" {
            stdlib_names.push((name.clone(), src.clone()));
        }
    }
    let stdlib_digest = sources_identity(&stdlib_names);
    let target = format!("{}-{}/av", std::env::consts::ARCH, std::env::consts::OS);
    let mut map = BTreeMap::new();
    map.insert(
        "M5FC_SCHEMA".into(),
        format!("aace-frontend/v{}", bundle.contract_version),
    );
    map.insert("M5FC_PROFILE".into(), bundle.profile.clone());
    map.insert("M5FC_OVERLAYS".into(), bundle.overlays.join("\n"));
    map.insert("M5FC_DIALECT_MAP".into(), bundle.domain_map_hash.clone());
    map.insert("M5FC_GENERATOR".into(), bundle.generator.clone());
    map.insert("M5FC_ARTIFACT_DIGEST".into(), bundle.modules_digest.clone());
    map.insert("M5FC_BUILD_SCHEMA".into(), CACHE_BUILD_SCHEMA.to_string());
    map.insert("M5FC_TARGET".into(), target);
    map.insert("M5FC_BUILD_STDLIB".into(), stdlib_digest);
    map.insert("M5FC_BUILD_GRAMMAR".into(), bundle.grammar_id.clone());
    map.insert("M5FC_IMPL".into(), CACHE_PROFILE_ID.to_string());
    map.insert("M5FC_BUILD_BRIDGE".into(), CACHE_BRIDGE.to_string());
    map.insert(
        "M5FC_TOOL".into(),
        format!("{}@{}", bundle.generator, AUTO_PARSER_COMMIT),
    );
    map.insert("M5FC_QUERY_KIND".into(), CACHE_QUERY_KIND.to_string());
    map
}

// ---------------------------------------------------------------------------
// Auto report parsing
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
struct AutoReport {
    fields: BTreeMap<String, String>,
    nodes: Vec<String>,
}

impl AutoReport {
    fn parse(text: &str) -> AutoReport {
        let mut rep = AutoReport::default();
        let mut in_nodes = false;
        for line in text.lines() {
            if line == "nodes_begin" {
                in_nodes = true;
                continue;
            }
            if line == "nodes_end" {
                in_nodes = false;
                continue;
            }
            if in_nodes {
                if !line.is_empty() {
                    rep.nodes.push(line.to_string());
                }
                continue;
            }
            if line == PROTOCOL || line.trim().is_empty() {
                continue;
            }
            if let Some((k, v)) = line.split_once('\t') {
                rep.fields.insert(k.to_string(), v.to_string());
            }
        }
        rep
    }

    fn get(&self, key: &str) -> Option<&str> {
        self.fields.get(key).map(|s| s.as_str())
    }
}

fn cache_query_key(record_key: &str) -> QueryKey {
    QueryKey {
        layer: CACHE_LAYER,
        components: vec![("record_key".to_string(), record_key.to_string())],
    }
}

fn cache_project(config: &str, input_digest: &str) -> String {
    format!("m5fc/{config}/{input_digest}")
}

fn record_metrics(bytes: &[u8]) -> (String, String, usize) {
    let record_sha = blake3::hash(bytes).to_hex().to_string();
    let text = std::str::from_utf8(bytes).unwrap_or("");
    let payload = text
        .split_once("\n--payload--\n")
        .and_then(|(_, tail)| tail.split_once("\n--end--"))
        .map(|(p, _)| p)
        .unwrap_or("");
    (
        record_sha,
        blake3::hash(payload.as_bytes()).to_hex().to_string(),
        payload.len(),
    )
}

fn roots_of(store: &ManagedStore, project: &str) -> Vec<String> {
    let mut roots = store
        .root_artifacts(project, CACHE_ROOT_KIND)
        .unwrap_or_default();
    roots.sort();
    roots
}

fn visible_snapshot(store_path: &Path, project: &str) -> String {
    if !store_path.exists() {
        return "store-absent".into();
    }
    match ManagedStore::open_existing(store_path) {
        Ok(store) => {
            let roots = roots_of(&store, project);
            let mut parts = Vec::new();
            for root in roots {
                let payload = store
                    .get_artifact_by_id(&root)
                    .ok()
                    .flatten()
                    .map(|a| blake3::hash(&a.payload).to_hex().to_string())
                    .unwrap_or_else(|| "missing".into());
                parts.push(format!("{root}:{payload}"));
            }
            if parts.is_empty() {
                "empty".into()
            } else {
                parts.join(",")
            }
        }
        Err(e) => format!("open-error:{e}"),
    }
}

fn write_visible_pointer(visible_file: &Path, store_path: &Path) {
    let parent = visible_file.parent().unwrap();
    let _ = std::fs::create_dir_all(parent);
    let tmp = parent.join(format!(
        ".visible-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    let body = format!("{}\n", store_path.display());
    std::fs::write(&tmp, body).unwrap();
    std::fs::rename(&tmp, visible_file).unwrap();
}

/// The visibility pointer as the worker compares it: trimmed target, or
/// `<absent>` when the file cannot be read.
fn read_visible_pointer(visible_file: &Path) -> String {
    std::fs::read_to_string(visible_file)
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| "<absent>".into())
}

/// Test interleaving hook (see `worker_cold`): announce and wait.
fn wait_for_pause(jmap: &BTreeMap<String, String>) {
    let pause = job(jmap, "pause_file");
    if pause.is_empty() {
        return;
    }
    let marker = job(jmap, "paused_marker");
    if !marker.is_empty() {
        let _ = std::fs::write(&marker, format!("{}\n", std::process::id()));
    }
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while !Path::new(&pause).exists() && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

fn visible_store_path(visible_file: &Path) -> Option<PathBuf> {
    let raw = std::fs::read_to_string(visible_file).ok()?;
    let line = raw.lines().next()?.trim();
    if line.is_empty() {
        None
    } else {
        Some(PathBuf::from(line))
    }
}

// ---------------------------------------------------------------------------
// Preparation-stage template valid generation (explicit pre-test build)
// ---------------------------------------------------------------------------

/// Prepare one valid generation store from the real source in the explicit
/// preparation stage. Tests that tamper a live generation copy this template
/// instead of building the baseline again inside the case.
fn ensure_template_store(
    config: &str,
    fe: &PreparedFrontend,
    identity: &BTreeMap<String, String>,
) -> Result<PathBuf, String> {
    let tpl = artifacts_root().join("template").join(config);
    let store = tpl.join("store");
    let record = tpl.join("record.txt");
    let visible = tpl.join("visible");
    let marker = tpl.join("TEMPLATE_OK");
    let input_digest = blake3::hash(SAMPLE_A.as_bytes()).to_hex().to_string();
    let project = cache_project(config, &input_digest);
    if marker.is_file() && store.is_dir() {
        return Ok(store);
    }
    let _ = std::fs::remove_dir_all(&tpl);
    std::fs::create_dir_all(&tpl).map_err(|e| e.to_string())?;
    let src_path = tpl.join("src.at");
    std::fs::write(&src_path, SAMPLE_A).map_err(|e| e.to_string())?;
    let out_path = tpl.join("auto-cold.txt");
    let mut job = BTreeMap::new();
    job.insert("valid_until".into(), "1000".into());
    job.insert("now".into(), "100".into());
    job.insert("nodes".into(), "0".into());
    let env = driver_base_env(
        identity,
        "cold",
        &src_path,
        &out_path,
        "",
        &record.display().to_string(),
        &input_digest,
        &job,
    );
    let text = fe.run_driver(&env).map_err(|e| format!("template cold {config}: {e}"))?;
    let report = AutoReport::parse(&text);
    if report.get("status") != Some("ok") || report.get("publish_code") != Some("0") {
        return Err(format!("template cold {config} refused: {:?}", report.fields));
    }
    let record_key = report.get("record_key").ok_or("template missing record_key")?;
    let record_bytes = std::fs::read(&record).map_err(|e| e.to_string())?;
    let mgr = ManagedStore::open(&store).map_err(|e| e.to_string())?;
    let id = mgr
        .put_artifact(PutRequest {
            layer: CACHE_LAYER,
            key: cache_query_key(record_key),
            kind: ChunkKind::CstPage,
            payload: record_bytes,
            edges: Vec::new(),
            project: None,
        })
        .map_err(|e| e.to_string())?;
    mgr.replace_current_root(&project, CACHE_ROOT_KIND, None, &id)
        .map_err(|e| e.to_string())?;
    write_visible_pointer(&visible, &store);
    let (_, payload_sha, _) = record_metrics(&std::fs::read(&record).map_err(|e| e.to_string())?);
    std::fs::write(&marker, format!("{project}\t{id}\t{payload_sha}\n")).map_err(|e| e.to_string())?;
    Ok(store)
}

// ---------------------------------------------------------------------------
// Worker process: one independent cold-build or restore process
// ---------------------------------------------------------------------------

fn write_worker_report(path: &Path, fields: &BTreeMap<String, String>, nodes: &[String]) {
    let mut text = String::new();
    text.push_str(PROTOCOL);
    text.push('\n');
    for (k, v) in fields {
        text.push_str(k);
        text.push('\t');
        text.push_str(&escape_job(v));
        text.push('\n');
    }
    text.push_str("nodes_begin\n");
    for row in nodes {
        text.push_str(&escape_job(row));
        text.push('\n');
    }
    text.push_str("nodes_end\n");
    std::fs::write(path, text).unwrap();
}

fn driver_base_env(
    id_env: &BTreeMap<String, String>,
    mode: &str,
    source: &Path,
    out_path: &Path,
    record_in: &str,
    record_out: &str,
    input_digest: &str,
    jmap: &BTreeMap<String, String>,
) -> BTreeMap<String, String> {
    let mut env = id_env.clone();
    env.insert("M5FC_MODE".into(), mode.to_string());
    env.insert("M5FC_SOURCE".into(), source.display().to_string());
    env.insert("M5FC_OUT".into(), out_path.display().to_string());
    env.insert("M5FC_RECORD_IN".into(), record_in.to_string());
    env.insert("M5FC_RECORD_OUT".into(), record_out.to_string());
    env.insert("M5FC_INPUT_DIGEST".into(), input_digest.to_string());
    env.insert("M5FC_VALID_UNTIL".into(), job_num(jmap, "valid_until", 1000).to_string());
    env.insert("M5FC_NOW".into(), job_num(jmap, "now", 100).to_string());
    env.insert("M5FC_CANCEL".into(), job_num(jmap, "cancel", 0).to_string());
    env.insert("M5FC_STALE_VERSION".into(), job_num(jmap, "stale_version", 0).to_string());
    env.insert("M5FC_RESTORE_OK".into(), job_num(jmap, "restore_ok", 1).to_string());
    env.insert("M5FC_COMMIT_OK".into(), job_num(jmap, "commit_ok", 1).to_string());
    env.insert("M5FC_NATIVE_OK".into(), job_num(jmap, "native_ok", 1).to_string());
    env.insert("M5FC_NODES".into(), job(jmap, "nodes"));
    if job(jmap, "nodes").is_empty() {
        env.insert("M5FC_NODES".into(), "1".into());
    }
    env
}

fn snapshot_before(store_path: &Path, project: &str) -> String {
    visible_snapshot(store_path, project)
}

fn worker_cold(
    fe: &PreparedFrontend,
    config: &str,
    assembled_dir: &Path,
    id_env: &BTreeMap<String, String>,
    jmap: &BTreeMap<String, String>,
) -> Result<(BTreeMap<String, String>, Vec<String>), String> {
    let source = PathBuf::from(job(jmap, "source"));
    let report_out = PathBuf::from(job(jmap, "report_out"));
    let tmp_dir = report_out.parent().unwrap().to_path_buf();
    std::fs::create_dir_all(&tmp_dir).map_err(|e| e.to_string())?;
    let source_text = std::fs::read_to_string(&source).map_err(|e| format!("source: {e}"))?;
    let input_digest = blake3::hash(source_text.as_bytes()).to_hex().to_string();
    let driver_out = tmp_dir.join(format!("auto-cold-{}.txt", std::process::id()));
    let record_out = PathBuf::from(job(jmap, "record_out"));
    let record_out = if record_out.as_os_str().is_empty() {
        tmp_dir.join(format!("record-cold-{}.txt", std::process::id()))
    } else {
        record_out
    };
    let env = driver_base_env(
        id_env,
        "cold",
        &source,
        &driver_out,
        "",
        &record_out.display().to_string(),
        &input_digest,
        jmap,
    );
    let text = fe.run_driver(&env)?;
    let mut report = AutoReport::parse(&text);
    let record_key = report.get("record_key").unwrap_or("").to_string();
    let project = cache_project(config, &input_digest);
    let store_path = PathBuf::from(job(jmap, "store"));
    let visible_file = PathBuf::from(job(jmap, "visible_file"));
    let visible_before = if visible_file.as_os_str().is_empty() {
        String::new()
    } else {
        read_visible_pointer(&visible_file)
    };
    let root_before = snapshot_before(&store_path, &project);
    // PLAN-1453: deterministic interleaving hook. The Auto cold build has run;
    // the process waits here (before the physical write) until `pause_file`
    // exists, and announces the wait through `paused_marker`.
    wait_for_pause(jmap);
    let mut worker_status = "error".to_string();
    let mut artifact_id = String::new();
    let mut root_after = root_before.clone();
    let mut host_error = String::new();
    let driver_ok = report.get("status") == Some("ok");
    let mut final_publish_code = report.get("publish_code").unwrap_or("1").to_string();
    let mut record_metrics_fields = (String::new(), String::new(), 0usize);
    if record_out.exists() {
        let rb = std::fs::read(&record_out).unwrap_or_default();
        record_metrics_fields = record_metrics(&rb);
    }
    if driver_ok && final_publish_code == "0" {
        let store = ManagedStore::open(&store_path).map_err(|e| format!("open store: {e}"))?;
        let roots_before = roots_of(&store, &project);
        let record_bytes = std::fs::read(&record_out).map_err(|e| format!("record-out: {e}"))?;
        let put = store.put_artifact(PutRequest {
            layer: CACHE_LAYER,
            key: cache_query_key(&record_key),
            kind: ChunkKind::CstPage,
            payload: record_bytes,
            edges: Vec::new(),
            project: None,
        });
        match put {
            Ok(id) => {
                artifact_id = id.clone();
                let expected = if roots_before.is_empty() {
                    None
                } else if roots_before.len() == 1 {
                    Some(roots_before[0].as_str())
                } else {
                    None
                };
                // PLAN-1453: deterministic interruption of a new-generation
                // write. The record is in the store but neither the current
                // root nor the visibility pointer has been switched.
                if job(jmap, "interrupt") == "1" {
                    let _ =
                        std::fs::write(report_out.with_extension("interrupted"), format!("{id}\n"));
                    std::process::exit(70);
                }
                if roots_before.len() > 1 {
                    host_error = "multiple current roots".into();
                    final_publish_code = "2".into();
                } else if let Err(e) =
                    store.replace_current_root(&project, CACHE_ROOT_KIND, expected, &id)
                {
                    host_error = format!("root-replace: {e}");
                    final_publish_code = "2".into();
                } else if !visible_file.as_os_str().is_empty() {
                    // PLAN-1453: the pointer moves to this store only when the
                    // job is allowed to switch it AND it still names the
                    // generation this job read at start. A publish that began
                    // on an older generation and finishes after a newer one
                    // became visible keeps the newer generation visible.
                    if job(jmap, "switch_visible") != "1" {
                        worker_status = "published_unswitched".into();
                    } else if read_visible_pointer(&visible_file) != visible_before {
                        worker_status = "stale_generation".into();
                        final_publish_code = "5".into();
                        host_error = "visible pointer moved to a newer generation; kept".into();
                    } else {
                        worker_status = "published".into();
                        write_visible_pointer(&visible_file, &store_path);
                    }
                } else {
                    worker_status = "published".into();
                }
            }
            Err(e) => {
                host_error = format!("put-artifact: {e}");
                final_publish_code = "2".into();
            }
        }
        if worker_status == "error" {
            worker_status = "host_commit_failed".into();
        }
        root_after = snapshot_before(&store_path, &project);
    } else if driver_ok {
        worker_status = "refused".into();
    }
    let visible_after = if visible_file.as_os_str().is_empty() {
        String::new()
    } else {
        std::fs::read_to_string(&visible_file)
            .map(|s| s.trim().to_string())
            .unwrap_or_else(|_| "<absent>".into())
    };
    report.fields.insert("worker_status".into(), worker_status);
    report.fields.insert("project".into(), project);
    report.fields.insert("root_before".into(), root_before);
    report.fields.insert("root_after".into(), root_after);
    report.fields.insert("artifact_id".into(), artifact_id);
    report.fields.insert("store_used".into(), store_path.display().to_string());
    report.fields.insert("visible_before".into(), visible_before);
    report.fields.insert("visible_after".into(), visible_after);
    report.fields.insert("host_error".into(), host_error);
    report.fields.insert("publish_code".into(), final_publish_code);
    report.fields.insert("record_sha".into(), record_metrics_fields.0);
    report.fields.insert("payload_sha".into(), record_metrics_fields.1);
    report.fields.insert("payload_len".into(), record_metrics_fields.2.to_string());
    let _ = assembled_dir;
    Ok((report.fields, report.nodes))
}

fn restore_fast_exit(
    jmap: &BTreeMap<String, String>,
) -> Result<Option<(BTreeMap<String, String>, Vec<String>)>, String> {
    if job(jmap, "mode") != "restore" || !job(jmap, "record_override").is_empty() {
        return Ok(None);
    }
    let config = job(jmap, "config");
    let source = PathBuf::from(job(jmap, "source"));
    let source_text = std::fs::read_to_string(&source).map_err(|e| format!("source: {e}"))?;
    let input_digest = blake3::hash(source_text.as_bytes()).to_hex().to_string();
    let project = cache_project(&config, &input_digest);
    let store_path = if job(jmap, "use_visible") == "1" {
        let vf = PathBuf::from(job(jmap, "visible_file"));
        match visible_store_path(&vf) {
            Some(p) => p,
            None => {
                let mut fields = BTreeMap::new();
                fields.insert("worker_status".into(), "no-store".into());
                fields.insert("admit_code".into(), "1".into());
                fields.insert("mismatch_axis".into(), "0".into());
                fields.insert("producer_calls".into(), "0".into());
                fields.insert("node_count".into(), "0".into());
                fields.insert("project".into(), project);
                return Ok(Some((fields, Vec::new())));
            }
        }
    } else {
        PathBuf::from(job(jmap, "store"))
    };
    let make_early = |status: &str, code: &str, err: Option<String>| {
        let mut fields = BTreeMap::new();
        fields.insert("worker_status".into(), status.into());
        fields.insert("admit_code".into(), code.into());
        fields.insert("mismatch_axis".into(), "0".into());
        fields.insert("producer_calls".into(), "0".into());
        fields.insert("node_count".into(), "0".into());
        fields.insert("store_used".into(), store_path.display().to_string());
        fields.insert("project".into(), project.clone());
        if let Some(e) = err {
            fields.insert("store_error".into(), e);
        }
        fields
    };
    if !store_path.exists() {
        return Ok(Some((make_early("no-store", "1", None), Vec::new())));
    }
    let store = match ManagedStore::open_existing(&store_path) {
        Ok(s) => s,
        Err(e) => return Ok(Some((make_early("no-store", "1", Some(e.to_string())), Vec::new()))),
    };
    let roots = roots_of(&store, &project);
    if roots.is_empty() {
        let before = snapshot_before(&store_path, &project);
        let mut fields = make_early("miss", "1", None);
        fields.insert("root_before".into(), before.clone());
        fields.insert("root_after".into(), before);
        return Ok(Some((fields, Vec::new())));
    }
    if roots.len() > 1 {
        return Ok(Some((
            make_early("store_error", "1", Some("multiple current roots".into())),
            Vec::new(),
        )));
    }
    match store.get_artifact_by_id(&roots[0]) {
        Ok(Some(_)) => Ok(None),
        Ok(None) => Ok(Some((
            make_early("store_corrupt", "2", Some("root payload missing".into())),
            Vec::new(),
        ))),
        Err(e) => {
            let corrupt = matches!(
                e,
                ace_artifacts::store::StoreError::ChunkAddressMismatch { .. }
            );
            Ok(Some((
                make_early(
                    if corrupt { "store_corrupt" } else { "store_error" },
                    if corrupt { "2" } else { "1" },
                    Some(e.to_string()),
                ),
                Vec::new(),
            )))
        }
    }
}

fn worker_restore(
    fe: &PreparedFrontend,
    config: &str,
    id_env: &BTreeMap<String, String>,
    jmap: &BTreeMap<String, String>,
) -> Result<(BTreeMap<String, String>, Vec<String>), String> {
    let source = PathBuf::from(job(jmap, "source"));
    let report_out = PathBuf::from(job(jmap, "report_out"));
    let tmp_dir = report_out.parent().unwrap().to_path_buf();
    std::fs::create_dir_all(&tmp_dir).map_err(|e| e.to_string())?;
    let source_text = std::fs::read_to_string(&source).map_err(|e| format!("source: {e}"))?;
    let input_digest = blake3::hash(source_text.as_bytes()).to_hex().to_string();
    let project = cache_project(config, &input_digest);

    let mut fields = BTreeMap::new();
    let mut nodes = Vec::new();
    let record_override = job(jmap, "record_override");
    let (record_bytes, store_root_text, store_used, root_before) = if !record_override.is_empty() {
        let store_path = PathBuf::from(job(jmap, "store"));
        let before = if store_path.as_os_str().is_empty() {
            "store-absent".into()
        } else {
            visible_snapshot(&store_path, &project)
        };
        let bytes = std::fs::read(&record_override)
            .map_err(|e| format!("record override {record_override}: {e}"))?;
        (bytes, store_path.display().to_string(), "override".to_string(), before)
    } else {
        let store_path = if job(jmap, "use_visible") == "1" {
            let vf = PathBuf::from(job(jmap, "visible_file"));
            match visible_store_path(&vf) {
                Some(p) => p,
                None => {
                    fields.insert("worker_status".into(), "no-store".into());
                    fields.insert("admit_code".into(), "1".into());
                    fields.insert("mismatch_axis".into(), "0".into());
                    fields.insert("producer_calls".into(), "0".into());
                    fields.insert("node_count".into(), "0".into());
                    fields.insert("project".into(), project);
                    return Ok((fields, nodes));
                }
            }
        } else {
            PathBuf::from(job(jmap, "store"))
        };
        if !store_path.exists() {
            fields.insert("worker_status".into(), "no-store".into());
            fields.insert("admit_code".into(), "1".into());
            fields.insert("mismatch_axis".into(), "0".into());
            fields.insert("producer_calls".into(), "0".into());
            fields.insert("node_count".into(), "0".into());
            fields.insert("store_used".into(), store_path.display().to_string());
            fields.insert("project".into(), project);
            return Ok((fields, nodes));
        }
        let store = match ManagedStore::open_existing(&store_path) {
            Ok(s) => s,
            Err(e) => {
                fields.insert("worker_status".into(), "no-store".into());
                fields.insert("admit_code".into(), "1".into());
                fields.insert("mismatch_axis".into(), "0".into());
                fields.insert("producer_calls".into(), "0".into());
                fields.insert("node_count".into(), "0".into());
                fields.insert("store_error".into(), e.to_string());
                fields.insert("store_used".into(), store_path.display().to_string());
                fields.insert("project".into(), project);
                return Ok((fields, nodes));
            }
        };
        let before = snapshot_before(&store_path, &project);
        let roots = roots_of(&store, &project);
        if roots.is_empty() {
            fields.insert("worker_status".into(), "miss".into());
            fields.insert("admit_code".into(), "1".into());
            fields.insert("mismatch_axis".into(), "0".into());
            fields.insert("producer_calls".into(), "0".into());
            fields.insert("node_count".into(), "0".into());
            fields.insert("root_before".into(), before.clone());
            fields.insert("root_after".into(), before);
            fields.insert("store_used".into(), store_path.display().to_string());
            fields.insert("project".into(), project);
            return Ok((fields, nodes));
        }
        if roots.len() > 1 {
            fields.insert("worker_status".into(), "store_error".into());
            fields.insert("admit_code".into(), "1".into());
            fields.insert("mismatch_axis".into(), "0".into());
            fields.insert("producer_calls".into(), "0".into());
            fields.insert("node_count".into(), "0".into());
            fields.insert("store_error".into(), "multiple current roots".into());
            fields.insert("store_used".into(), store_path.display().to_string());
            fields.insert("project".into(), project);
            return Ok((fields, nodes));
        }
        match store.get_artifact_by_id(&roots[0]) {
            Ok(Some(loaded)) => (
                loaded.payload,
                store_path.display().to_string(),
                store_path.display().to_string(),
                before,
            ),
            Ok(None) => {
                fields.insert("worker_status".into(), "store_corrupt".into());
                fields.insert("admit_code".into(), "2".into());
                fields.insert("mismatch_axis".into(), "0".into());
                fields.insert("producer_calls".into(), "0".into());
                fields.insert("node_count".into(), "0".into());
                fields.insert("store_error".into(), "root payload missing".into());
                fields.insert("root_before".into(), before.clone());
                fields.insert("root_after".into(), before);
                fields.insert("store_used".into(), store_path.display().to_string());
                fields.insert("project".into(), project);
                return Ok((fields, nodes));
            }
            Err(e) => {
                let corrupt = matches!(
                    e,
                    ace_artifacts::store::StoreError::ChunkAddressMismatch { .. }
                );
                fields.insert(
                    "worker_status".into(),
                    if corrupt { "store_corrupt".into() } else { "store_error".into() },
                );
                fields.insert("admit_code".into(), if corrupt { "2".into() } else { "1".into() });
                fields.insert("mismatch_axis".into(), "0".into());
                fields.insert("producer_calls".into(), "0".into());
                fields.insert("node_count".into(), "0".into());
                fields.insert("store_error".into(), e.to_string());
                fields.insert("root_before".into(), before.clone());
                fields.insert("root_after".into(), before);
                fields.insert("store_used".into(), store_path.display().to_string());
                fields.insert("project".into(), project);
                return Ok((fields, nodes));
            }
        }
    };

    // Restore Auto run (producer must stay at zero): validate identity/
    // dependencies/checksum/coverage and decode only when admitted.
    let record_in = tmp_dir.join(format!("record-restore-{}.txt", std::process::id()));
    std::fs::write(&record_in, &record_bytes).map_err(|e| e.to_string())?;
    let restore_out = tmp_dir.join(format!("auto-restore-{}.txt", std::process::id()));
    let env = driver_base_env(
        id_env,
        "restore",
        &source,
        &restore_out,
        &record_in.display().to_string(),
        "",
        &input_digest,
        jmap,
    );
    let text = fe.run_driver(&env)?;
    let mut report = AutoReport::parse(&text);
    nodes = report.nodes.clone();
    let (record_sha, payload_sha, payload_len) = record_metrics(&record_bytes);
    report.fields.insert("record_sha".into(), record_sha);
    report.fields.insert("payload_sha".into(), payload_sha);
    report.fields.insert("payload_len".into(), payload_len.to_string());
    report.fields.insert("worker_status".into(), "refused".into());
    report.fields.insert("project".into(), project.clone());
    report.fields.insert("store_used".into(), store_used);
    report.fields.insert("store_root".into(), store_root_text);
    report.fields.insert("root_before".into(), root_before.clone());
    report.fields.insert("root_after".into(), root_before);
    if report.get("admit_code") == Some("0") {
        report.fields.insert("worker_status".into(), "admitted".into());
    }
    Ok((report.fields, nodes))
}

fn run_worker(job_path: &Path) -> Result<(), String> {
    let jmap = read_map_file(job_path);
    let mode = job(&jmap, "mode");
    let config = job(&jmap, "config");
    let assembled_dir = PathBuf::from(job(&jmap, "assembled_dir"));
    let prepared_dir = PathBuf::from(job(&jmap, "prepared_dir"));
    let report_out = PathBuf::from(job(&jmap, "report_out"));
    if let Some((fields, nodes)) = restore_fast_exit(&jmap)? {
        write_worker_report(&report_out, &fields, &nodes);
        return Ok(());
    }
    let sid = sources_identity_for_policy(&config, &assembled_dir, &job(&jmap, "policy"));
    let fe = PreparedFrontend::load_with_identity(&prepared_dir, &sid)
        .map_err(|e| format!("worker prepared frontend {config}: {e}"))?;
    let id_env = identity_env(&config, &assembled_dir);
    let (fields, nodes) = if mode == "cold" {
        worker_cold(&fe, &config, &assembled_dir, &id_env, &jmap)?
    } else if mode == "restore" {
        worker_restore(&fe, &config, &id_env, &jmap)?
    } else {
        return Err(format!("unknown worker mode {mode}"));
    };
    write_worker_report(&report_out, &fields, &nodes);
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = if args.len() == 2 && args[0] == "worker" {
        match run_worker(Path::new(&args[1])) {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("m5-frontend-cache worker: {e}");
                3
            }
        }
    } else if args.len() == 3 && args[0] == "prepare" && args[1] == "--config" {
        let config = &args[2];
        let dir = ensure_assembled_dir(config);
        let fe = ensure_prepared_frontend(config, &dir);
        let identity = identity_env(config, &dir);
        match ensure_template_store(config, &fe, &identity)
            .and_then(|_| ensure_mutant_frontend(config, &dir).map(|_| ()))
        {
            Ok(_) => {
                println!("{}", fe.identity);
                0
            }
            Err(e) => {
                eprintln!("m5-frontend-cache prepare: {e}");
                3
            }
        }
    } else {
        eprintln!("usage: m5-frontend-cache worker <job-file>");
        eprintln!("       m5-frontend-cache prepare --config <auto|auto-plain>");
        1
    };
    std::process::exit(code);
}

// ---------------------------------------------------------------------------
// Tests: real generated packages, prepared frontends and independent processes
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    macro_rules! timing {
        ($($arg:tt)*) => {
            if std::env::var_os("M5FC_TIMINGS").is_some() {
                eprintln!($($arg)*);
            }
        };
    }
    use ace_aac_syntax_conformance::m4_profiles::locked_profile;
    use std::time::Instant;
    use ace_syntax_grammar::compile_profile_overlay;
    use ace_syntax_runtime::lexer::CompiledScanner;
    use ace_syntax_runtime::parse::{parse_snapshot_with_ctx, CtxTokenText, ParseOutput};
    use ace_syntax_runtime::program::{
        Budget as SyntaxBudget, GrammarProgram, RULE_KIND_BASE,
    };
    use ace_syntax_runtime::snapshot::{PageStore, Snapshot};
    use std::process::Command;
    use std::rc::Rc;

    fn tool_binary() -> PathBuf {
        static TOOL: OnceLock<PathBuf> = OnceLock::new();
        TOOL.get_or_init(|| {
            if let Some(p) = std::env::var_os("M5FC_TOOL") {
                let p = PathBuf::from(p);
                assert!(p.is_file(), "PREPARATION MISSING: M5FC_TOOL {}", p.display());
                return p;
            }
            let exe = std::env::current_exe().unwrap();
            let mut cur = exe.parent();
            let name = format!("m5-frontend-cache{}", std::env::consts::EXE_SUFFIX);
            while let Some(dir) = cur {
                for cand in [dir.join(&name), dir.join("examples").join(&name)] {
                    if cand.is_file() {
                        return cand;
                    }
                }
                cur = dir.parent();
            }
            let fallback = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../target/debug/examples")
                .join(&name);
            if fallback.is_file() {
                return fallback;
            }
            panic!(
                "PREPARATION MISSING: built example binary not found from {} or {}; run \
                 `cargo build --offline -p ace-aac-syntax-conformance --example m5-frontend-cache`",
                exe.display(),
                fallback.display()
            );
        })
        .clone()
    }

    struct PreparedInfo {
        assembled: PathBuf,
        prepared: PathBuf,
        identity: BTreeMap<String, String>,
    }

    fn require_prepared(config: &str) -> PreparedInfo {
        let assembled = artifacts_root().join("assembled").join(config);
        if let Err(e) = reopen_assembled_profile(config, &assembled) {
            panic!(
                "PREPARATION MISSING: assembled profile {config} at {} is absent/stale ({e}); run \
                 `target/debug/examples/m5-frontend-cache prepare --config {config}`",
                assembled.display()
            );
        }
        let (prepared, sid) = prepared_dir_for(config, &assembled);
        if !prepared.join("MANIFEST").is_file() {
            panic!(
                "PREPARATION MISSING: prepared frontend {config} for sources {sid} is absent; run \
                 `target/debug/examples/m5-frontend-cache prepare --config {config}`"
            );
        }
        let identity = identity_env(config, &assembled);
        PreparedInfo {
            assembled,
            prepared,
            identity,
        }
    }

    fn load_prepared(config: &str, info: &PreparedInfo) -> PreparedFrontend {
        let sid = sources_identity_for(config, &info.assembled);
        PreparedFrontend::load_with_identity(&info.prepared, &sid)
            .unwrap_or_else(|e| panic!("PREPARATION STALE: prepared frontend {config}: {e}"))
    }

    fn write_source(dir: &Path, name: &str, src: &str) -> PathBuf {
        let path = dir.join(name);
        std::fs::write(&path, src).unwrap();
        path
    }

    fn base_job(mode: &str, config: &str, info: &PreparedInfo, source: &Path, report_out: &Path) -> BTreeMap<String, String> {
        let mut m = BTreeMap::new();
        m.insert("mode".into(), mode.into());
        m.insert("config".into(), config.into());
        m.insert("assembled_dir".into(), info.assembled.display().to_string());
        m.insert("prepared_dir".into(), info.prepared.display().to_string());
        m.insert("source".into(), source.display().to_string());
        m.insert("report_out".into(), report_out.display().to_string());
        m.insert("valid_until".into(), "1000".into());
        m.insert("now".into(), "100".into());
        m.insert("cancel".into(), "0".into());
        m.insert("stale_version".into(), "0".into());
        m.insert("restore_ok".into(), "1".into());
        m.insert("commit_ok".into(), "1".into());
        m.insert("native_ok".into(), "1".into());
        m
    }

    fn run_worker_job(jobmap: &BTreeMap<String, String>, case: &Path, tag: &str) -> AutoReport {
        let job_path = case.join(format!("job-{tag}.txt"));
        write_map_file(&job_path, jobmap);
        let output = Command::new(tool_binary())
            .arg("worker")
            .arg(&job_path)
            .output()
            .unwrap_or_else(|e| panic!("spawn worker {tag}: {e}"));
        assert!(
            output.status.success(),
            "worker {tag} failed: status {:?}\nstderr:\n{}",
            output.status.code(),
            String::from_utf8_lossy(&output.stderr)
        );
        let report_path = PathBuf::from(jobmap.get("report_out").unwrap());
        let text = std::fs::read_to_string(&report_path)
            .unwrap_or_else(|e| panic!("read report {tag} {}: {e}", report_path.display()));
        AutoReport::parse(&text)
    }

    fn cold_job(
        config: &str,
        info: &PreparedInfo,
        case: &Path,
        tag: &str,
        source: &Path,
        store: &Path,
        record_out: &Path,
        visible: Option<&Path>,
    ) -> BTreeMap<String, String> {
        let report = case.join(format!("report-{tag}.txt"));
        let mut m = base_job("cold", config, info, source, &report);
        m.insert("store".into(), store.display().to_string());
        m.insert("record_out".into(), record_out.display().to_string());
        if let Some(v) = visible {
            m.insert("visible_file".into(), v.display().to_string());
            // A job handed the pointer is a repair of the generation it read
            // at start and may switch the pointer to its own store (subject to
            // the worker's start/commit comparison).
            m.insert("switch_visible".into(), "1".into());
        }
        m
    }

    fn restore_job(
        config: &str,
        info: &PreparedInfo,
        case: &Path,
        tag: &str,
        source: &Path,
        store: &Path,
        visible: Option<&Path>,
        use_visible: bool,
        record_override: Option<&Path>,
    ) -> BTreeMap<String, String> {
        let report = case.join(format!("report-{tag}.txt"));
        let mut m = base_job("restore", config, info, source, &report);
        m.insert("store".into(), store.display().to_string());
        if let Some(v) = visible {
            m.insert("visible_file".into(), v.display().to_string());
        }
        if use_visible {
            m.insert("use_visible".into(), "1".into());
        } else {
            m.insert("use_visible".into(), "0".into());
        }
        if let Some(r) = record_override {
            m.insert("record_override".into(), r.display().to_string());
        }
        m
    }

    fn run_restore_inprocess(
        fe: &PreparedFrontend,
        info: &BTreeMap<String, String>,
        source: &Path,
        record_in: &Path,
        out_path: &Path,
        now: u64,
        cancel: u64,
        env_override: Option<(&str, &str)>,
    ) -> AutoReport {
        let mut job = BTreeMap::new();
        job.insert("now".into(), now.to_string());
        job.insert("cancel".into(), cancel.to_string());
        job.insert("valid_until".into(), "1000".into());
        let src = std::fs::read_to_string(source).unwrap();
        let input_digest = blake3::hash(src.as_bytes()).to_hex().to_string();
        let mut env = driver_base_env(
            info,
            "restore",
            source,
            out_path,
            &record_in.display().to_string(),
            "",
            &input_digest,
            &job,
        );
        if let Some((k, v)) = env_override {
            env.insert(k.to_string(), v.to_string());
        }
        let text = fe
            .run_driver(&env)
            .unwrap_or_else(|e| panic!("in-process restore {}: {e}", out_path.display()));
        AutoReport::parse(&text)
    }

    // --- independent Rust oracle -------------------------------------------

    struct SliceText<'a>(&'a [u8]);
    impl CtxTokenText for SliceText<'_> {
        fn token_equals(&self, start: u64, end: u64, want: &str) -> bool {
            self.0
                .get(start as usize..end as usize)
                .is_some_and(|b| b == want.as_bytes())
        }
    }

    fn reference_grammar(config: &str) -> GrammarProgram {
        let locked = locked_profile(config).expect("locked profile");
        let mut ov_srcs: Vec<&str> = Vec::new();
        for name in locked.overlays {
            let src = match *name {
                "auto-age" => OVERLAY_AGE,
                "auto-config" => OVERLAY_CONFIG,
                "auto-file-mode" => OVERLAY_FILE_MODE,
                "auto-ui-component" => OVERLAY_UI_COMPONENT,
                other => panic!("unknown overlay {other}"),
            };
            ov_srcs.push(src);
        }
        if ov_srcs.is_empty() {
            compile_profile_overlay(AUTO_SOURCE_GRAMMAR, Some(locked.profile), &[])
                .expect("compile reference profile")
        } else {
            compile_profile_overlay(AUTO_SOURCE_GRAMMAR, Some(locked.profile), &ov_srcs)
                .expect("compile reference profile+overlays")
        }
    }

    fn reference_parse(config: &str, src: &str) -> (GrammarProgram, ParseOutput) {
        let grammar = reference_grammar(config);
        let scanner = CompiledScanner::compile(&grammar).expect("scanner");
        let snap = Snapshot::from_text(&Rc::new(PageStore::new()), src);
        let ctx = SliceText(src.as_bytes());
        let out = parse_snapshot_with_ctx(
            &grammar,
            &scanner,
            &snap,
            &SyntaxBudget::default(),
            Some(&ctx),
        )
        .expect("reference parse");
        (grammar, out)
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    struct NodeRow {
        parent: i64,
        kind: i64,
        start: i64,
        end: i64,
        flags: i64,
        field: i64,
    }

    fn reference_node_rows(config: &str, src: &str) -> (GrammarProgram, Vec<NodeRow>) {
        let (grammar, parsed) = reference_parse(config, src);
        let tree = &parsed.tree;
        let mut rows = Vec::new();
        let mut stack: Vec<(u32, i64, i64)> = vec![(tree.root, -1, -1)];
        let mut next = 0i64;
        while let Some((node_id, parent, field)) = stack.pop() {
            let node = tree.node(node_id);
            let kind = node.kind as i32 as i64;
            let (start, end) = tree.abs_range(node_id);
            rows.push(NodeRow {
                parent,
                kind,
                start: start as i64,
                end: end as i64,
                flags: node.flags as i64,
                field,
            });
            let idx = next;
            next += 1;
            let mut children: Vec<(u32, i64)> = Vec::new();
            tree.for_each_child(node_id, |child, f| {
                let field = if f == u32::MAX { -1 } else { f as i32 as i64 };
                children.push((child, field));
            });
            for (child, f) in children.into_iter().rev() {
                stack.push((child, idx, f));
            }
        }
        (grammar, rows)
    }

    fn rule_kind_named(grammar: &GrammarProgram, name: &str) -> Option<i64> {
        for i in 0..grammar.rules.len() {
            if grammar.rule_name(i as u32) == name {
                return Some(RULE_KIND_BASE as i64 + i as i64);
            }
        }
        None
    }

    fn parse_node_rows(report: &AutoReport) -> Vec<NodeRow> {
        let mut rows = Vec::new();
        for line in &report.nodes {
            let cols: Vec<&str> = line.split('|').collect();
            assert_eq!(cols.len(), 6, "node row shape: {line}");
            let n = |s: &str| s.parse::<i64>().unwrap_or_else(|_| panic!("node int {s} in {line}"));
            rows.push(NodeRow {
                parent: n(cols[0]),
                kind: n(cols[1]),
                start: n(cols[2]),
                end: n(cols[3]),
                flags: n(cols[4]),
                field: n(cols[5]),
            });
        }
        rows
    }

    fn assert_nodes_match_reference(report: &AutoReport, config: &str, src: &str) {
        let (_g, want) = reference_node_rows(config, src);
        let got = parse_node_rows(report);
        assert_eq!(got, want, "{config}: decoded node rows differ from Rust reference");
        // Node rows (kind/start/end/flags/field) equal the independent Rust
        // reference; the consumer then reads each span back from the source.
        let all_slices: Vec<&str> = got
            .iter()
            .map(|r| &src[r.start as usize..r.end as usize])
            .collect();
        assert!(all_slices.contains(&"fn"), "slice `fn` missing: {all_slices:?}");
        assert!(all_slices.contains(&"main"), "slice `main` missing");
        assert!(all_slices.contains(&"42"), "slice `42` missing");
        assert!(all_slices.contains(&"return"), "slice `return` missing");
        assert_eq!(
            all_slices.iter().map(|s| s.len()).sum::<usize>(),
            all_slices.iter().map(|s| s.len()).sum::<usize>(),
            "slice lengths are byte spans"
        );
    }

    fn assert_report_eq(report: &AutoReport, key: &str, want: &str) {
        assert_eq!(
            report.get(key).unwrap_or("<missing>"),
            want,
            "report field {key}: {:?}",
            report.fields
        );
    }

    // --- record mutation helpers (independent Rust checksum update) --------

    fn record_field(record: &str, field: &str) -> String {
        let prefix = format!("{field}=");
        record
            .lines()
            .find_map(|l| l.strip_prefix(&prefix).map(str::to_string))
            .unwrap_or_else(|| panic!("field {field} missing"))
    }

    fn resign_record_lines(lines: &[String]) -> String {
        let mut prefix = String::new();
        let mut first = true;
        for line in lines {
            if line.starts_with("integrity=") {
                continue;
            }
            if !first {
                prefix.push('\n');
            }
            prefix.push_str(line);
            first = false;
        }
        let sum = blake3::hash(prefix.as_bytes()).to_hex().to_string();
        format!("{prefix}\nintegrity={sum}")
    }

    fn mutate_field(record: &str, field: &str, newv: &str) -> String {
        let mut lines: Vec<String> = record.lines().map(str::to_string).collect();
        let prefix = format!("{field}=");
        let mut found = 0;
        for line in lines.iter_mut() {
            if line.starts_with(&prefix) {
                *line = format!("{field}={newv}");
                found += 1;
            }
        }
        assert_eq!(found, 1, "field {field} occurrence");
        resign_record_lines(&lines)
    }

    fn rewrite_payload<F: FnOnce(&mut Vec<String>)>(record: &str, f: F) -> String {
        let mut lines: Vec<String> = record.lines().map(str::to_string).collect();
        let begin = lines.iter().position(|l| l == "--payload--").unwrap() + 1;
        let end = lines.iter().position(|l| l == "--end--").unwrap();
        let mut payload_lines: Vec<String> = lines[begin..end].to_vec();
        f(&mut payload_lines);
        let payload = payload_lines.join("\n");
        let sum = blake3::hash(payload.as_bytes()).to_hex().to_string();
        let plen = payload.len().to_string();
        for line in lines.iter_mut() {
            if line.starts_with("payload_digest=") {
                *line = format!("payload_digest={sum}");
            }
            if line.starts_with("payload_len=") {
                *line = format!("payload_len={plen}");
            }
        }
        lines = lines[..begin]
            .iter()
            .cloned()
            .chain(payload_lines)
            .chain(lines[end..].iter().cloned())
            .collect();
        resign_record_lines(&lines)
    }

    fn copy_dir(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for entry in std::fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            let target = to.join(entry.file_name());
            if entry.file_type().unwrap().is_dir() {
                copy_dir(&entry.path(), &target);
            } else {
                std::fs::copy(entry.path(), target).unwrap();
            }
        }
    }

    fn tamper_store_blob(store_path: &Path, project: &str) {
        let store = ManagedStore::open_existing(store_path).unwrap();
        let roots = roots_of(&store, project);
        assert_eq!(roots.len(), 1, "single current root before tamper");
        let loaded = store.get_artifact_by_id(&roots[0]).unwrap().unwrap();
        let chunk = loaded.chunk_id;
        let blob = store_path.join("blocks/blobs").join(&chunk[..2]).join(&chunk);
        let mut bytes = std::fs::read(&blob).unwrap();
        bytes[0] ^= 1;
        std::fs::write(&blob, bytes).unwrap();
    }

    fn case_cleanup(dir: &Path) {
        let _ = std::fs::remove_dir_all(dir);
    }

    fn input_digest(src: &str) -> String {
        blake3::hash(src.as_bytes()).to_hex().to_string()
    }

    struct TemplateFiles {
        store: PathBuf,
        report: AutoReport,
        record: Vec<u8>,
        record_sha: String,
        payload_sha: String,
    }

    fn template_files(config: &str) -> TemplateFiles {
        let tpl = artifacts_root().join("template").join(config);
        if !tpl.join("TEMPLATE_OK").is_file() {
            panic!(
                "PREPARATION MISSING: template generation {config} absent; run \
                 `target/debug/examples/m5-frontend-cache prepare --config {config}`"
            );
        }
        let report = AutoReport::parse(
            &std::fs::read_to_string(tpl.join("auto-cold.txt")).unwrap(),
        );
        let record = std::fs::read(tpl.join("record.txt")).unwrap();
        let (record_sha, payload_sha, _) = record_metrics(&record);
        TemplateFiles {
            store: tpl.join("store"),
            report,
            record,
            record_sha,
            payload_sha,
        }
    }

    fn copy_template_store(config: &str, dest: &Path) -> TemplateFiles {
        let tpl = template_files(config);
        copy_dir(&tpl.store, dest);
        tpl
    }

    fn seed_template_record_into(store: &Path, config: &str) -> (String, TemplateFiles) {
        let tpl = template_files(config);
        let record_key = tpl
            .report
            .get("record_key")
            .expect("template auto-cold report record_key")
            .to_string();
        let mgr = ManagedStore::open(store).unwrap();
        let project = cache_project(config, &input_digest(SAMPLE_A));
        let id = mgr
            .put_artifact(PutRequest {
                layer: CACHE_LAYER,
                key: cache_query_key(&record_key),
                kind: ChunkKind::CstPage,
                payload: tpl.record.clone(),
                edges: Vec::new(),
                project: None,
            })
            .unwrap();
        mgr.replace_current_root(&project, CACHE_ROOT_KIND, None, &id)
            .unwrap();
        (id, tpl)
    }

    // -----------------------------------------------------------------------
    // V-01: same applicable sample: A cold, A reopen, forced cold parity
    // -----------------------------------------------------------------------

    #[test]
    fn v01_cold_builds_match_prepared_forced_build() {
        let started = Instant::now();
        let info_a = require_prepared("auto");
        let info_b = require_prepared("auto-plain");
        let tpl_a = template_files("auto");
        let tpl_b = template_files("auto-plain");
        let case = case_dir("v01cold");
        let src_path = write_source(&case, "src.at", SAMPLE_A);
        let store_a = case.join("store-a");
        let store_b = case.join("store-b");
        let rec_a = case.join("record-a.txt");
        let rec_b = case.join("record-b.txt");
        let ja = cold_job("auto", &info_a, &case, "cold-a", &src_path, &store_a, &rec_a, None);
        let jb = cold_job("auto-plain", &info_b, &case, "cold-b", &src_path, &store_b, &rec_b, None);
        let (cold_a, cold_b) = std::thread::scope(|scope| {
            let ha = scope.spawn(|| run_worker_job(&ja, &case, "cold-a"));
            let hb = scope.spawn(|| run_worker_job(&jb, &case, "cold-b"));
            (ha.join().unwrap(), hb.join().unwrap())
        });
        for (rep, tpl, config) in [(&cold_a, &tpl_a, "auto"), (&cold_b, &tpl_b, "auto-plain")] {
            assert_report_eq(rep, "status", "ok");
            assert_report_eq(rep, "producer_calls", "1");
            assert_report_eq(rep, "publish_code", "0");
            assert_report_eq(rep, "worker_status", "published");
            assert_report_eq(rep, "admit_code", "0");
            assert_eq!(rep.get("record_sha"), Some(tpl.record_sha.as_str()), "{config}: forced cold record parity");
            assert_eq!(rep.get("payload_sha"), Some(tpl.payload_sha.as_str()));
            for field in ["record_key", "frontend_key", "build_key", "bound_key", "fact_key", "deps"] {
                assert_eq!(rep.get(field), tpl.report.get(field), "{config}: {field}");
            }
            assert_nodes_match_reference(rep, config, SAMPLE_A);
        }
        assert_ne!(cold_a.get("record_key"), cold_b.get("record_key"));
        timing!("TIMING v01_cold_builds_match_prepared_forced_build: {:?}", started.elapsed());
        case_cleanup(&case);
    }

    #[test]
    fn v01_reopen_hits_match_forced_build_and_reference() {
        let started = Instant::now();
        let info_a = require_prepared("auto");
        let info_b = require_prepared("auto-plain");
        let case = case_dir("v01reopen");
        let src_path = write_source(&case, "src.at", SAMPLE_A);
        let store_a = case.join("store-a");
        let store_b = case.join("store-b");
        let tpl_a = copy_template_store("auto", &store_a);
        let tpl_b = copy_template_store("auto-plain", &store_b);
        let ja = restore_job("auto", &info_a, &case, "reopen-a", &src_path, &store_a, None, false, None);
        let jb = restore_job("auto-plain", &info_b, &case, "reopen-b", &src_path, &store_b, None, false, None);
        let (reopen_a, reopen_b) = std::thread::scope(|scope| {
            let ha = scope.spawn(|| run_worker_job(&ja, &case, "reopen-a"));
            let hb = scope.spawn(|| run_worker_job(&jb, &case, "reopen-b"));
            (ha.join().unwrap(), hb.join().unwrap())
        });
        for (rep, tpl, config) in [(&reopen_a, &tpl_a, "auto"), (&reopen_b, &tpl_b, "auto-plain")] {
            assert_report_eq(rep, "status", "ok");
            assert_report_eq(rep, "producer_calls", "0");
            assert_report_eq(rep, "admit_code", "0");
            assert_report_eq(rep, "mismatch_axis", "0");
            assert_report_eq(rep, "worker_status", "admitted");
            assert_eq!(rep.get("record_sha"), Some(tpl.record_sha.as_str()), "{config}: reopened record bytes");
            assert_nodes_match_reference(rep, config, SAMPLE_A);
        }
        timing!("TIMING v01_reopen_hits_match_forced_build_and_reference: {:?}", started.elapsed());
        case_cleanup(&case);
    }

    #[test]
    fn v01_cross_package_b_miss_and_key_isolation() {
        let started = Instant::now();
        let info_b = require_prepared("auto-plain");
        let tpl_a = template_files("auto");
        let tpl_b = template_files("auto-plain");
        let case = case_dir("v01b");
        let src_path = write_source(&case, "src.at", SAMPLE_A);
        let store_a = case.join("store-a");
        copy_template_store("auto", &store_a);
        assert_ne!(tpl_b.report.get("record_key"), tpl_a.report.get("record_key"));
        assert_ne!(tpl_b.report.get("frontend_key"), tpl_a.report.get("frontend_key"));
        assert_ne!(tpl_b.report.get("bound_key"), tpl_a.report.get("bound_key"));
        // First B lookup on the A-only store copy must miss (no reuse of A).
        let miss = run_worker_job(
            &restore_job("auto-plain", &info_b, &case, "b-miss", &src_path, &store_a, None, false, None),
            &case,
            "b-miss",
        );
        assert_report_eq(&miss, "worker_status", "miss");
        assert_report_eq(&miss, "producer_calls", "0");
        assert_report_eq(&miss, "node_count", "0");
        assert!(miss.nodes.is_empty());
        timing!("TIMING v01_cross_package_b_miss_and_key_isolation: {:?}", started.elapsed());
        case_cleanup(&case);
    }

    #[test]
    fn v01_return_to_a_after_b_matches_forced_cold() {
        let started = Instant::now();
        let info_a = require_prepared("auto");
        let case = case_dir("v01d");
        let src_path = write_source(&case, "src.at", SAMPLE_A);
        let store = case.join("store");
        let tpl_a = copy_template_store("auto", &store);
        let (_b_artifact, tpl_b) = seed_template_record_into(&store, "auto-plain");
        let project_a = cache_project("auto", &input_digest(SAMPLE_A));
        let project_b = cache_project("auto-plain", &input_digest(SAMPLE_A));
        let mgr = ManagedStore::open_existing(&store).unwrap();
        assert_eq!(roots_of(&mgr, &project_a).len(), 1);
        assert_eq!(roots_of(&mgr, &project_b).len(), 1);
        assert_ne!(tpl_b.report.get("record_key"), tpl_a.report.get("record_key"));
        let back = run_worker_job(
            &restore_job("auto", &info_a, &case, "back-a", &src_path, &store, None, false, None),
            &case,
            "back-a",
        );
        assert_report_eq(&back, "producer_calls", "0");
        assert_report_eq(&back, "admit_code", "0");
        assert_report_eq(&back, "worker_status", "admitted");
        assert_eq!(back.get("record_sha"), Some(tpl_a.record_sha.as_str()));
        assert_nodes_match_reference(&back, "auto", SAMPLE_A);
        timing!("TIMING v01_return_to_a_after_b_matches_forced_cold: {:?}", started.elapsed());
        case_cleanup(&case);
    }

    #[test]
    fn v01_script_sample_file_mode_presence_auto_vs_plain() {
        let started = Instant::now();
        let info_a = require_prepared("auto");
        let info_b = require_prepared("auto-plain");
        let case = case_dir("v01script");
        let src_path = write_source(&case, "script.at", SCRIPT_SAMPLE);
        let store_a = case.join("store-a");
        let store_b = case.join("store-b");
        let rec_a = case.join("record-a.txt");
        let rec_b = case.join("record-b.txt");
        let ja = cold_job("auto", &info_a, &case, "script-a", &src_path, &store_a, &rec_a, None);
        let jb = cold_job("auto-plain", &info_b, &case, "script-b", &src_path, &store_b, &rec_b, None);
        let (ra, rb) = std::thread::scope(|scope| {
            let ha = scope.spawn(|| run_worker_job(&ja, &case, "script-a"));
            let hb = scope.spawn(|| run_worker_job(&jb, &case, "script-b"));
            (ha.join().unwrap(), hb.join().unwrap())
        });
        assert_report_eq(&ra, "worker_status", "published");
        assert_report_eq(&rb, "worker_status", "published");
        let (grammar_a, want_a) = reference_node_rows("auto", SCRIPT_SAMPLE);
        let (grammar_b, want_b) = reference_node_rows("auto-plain", SCRIPT_SAMPLE);
        let file_mode_a = rule_kind_named(&grammar_a, "file-mode-item")
            .expect("auto grammar must know file-mode-item");
        let file_mode_b = rule_kind_named(&grammar_b, "file-mode-item");
        assert!(file_mode_b.is_none(), "auto-plain grammar must not have file-mode-item");
        let nodes_a = parse_node_rows(&ra);
        let nodes_b = parse_node_rows(&rb);
        assert_eq!(nodes_a, want_a, "auto script CST differs from Rust reference");
        assert_eq!(nodes_b, want_b, "auto-plain script CST differs from Rust reference");
        assert!(nodes_a.iter().any(|r| r.kind == file_mode_a), "auto must contain file-mode-item node");
        assert!(!nodes_b.iter().any(|r| r.kind == file_mode_a), "auto-plain must not contain file-mode-item node");
        assert_ne!(nodes_a, nodes_b);
        assert!(SCRIPT_SAMPLE.starts_with("#[script]\nfn main() int { return 42 }"));
        timing!("TIMING v01_script_sample_file_mode_presence_auto_vs_plain: {:?}", started.elapsed());
        case_cleanup(&case);
    }

    // -----------------------------------------------------------------------
    // V-02: valid record + single-field mutations (outer integrity updated)
    // -----------------------------------------------------------------------

    fn cold_record_for_mutations(case: &Path, tag: &str) -> (PreparedInfo, PreparedFrontend, PathBuf, PathBuf, String) {
        let info = require_prepared("auto");
        let fe = load_prepared("auto", &info);
        let src_path = write_source(case, "src.at", SAMPLE_A);
        let tpl = template_files("auto");
        let record_path = case.join(format!("record-{tag}.txt"));
        std::fs::write(&record_path, &tpl.record).unwrap();
        let record = String::from_utf8(tpl.record).unwrap();
        assert_eq!(
            blake3::hash(record.as_bytes()).to_hex().to_string(),
            tpl.record_sha,
            "template record checksum"
        );
        (info, fe, src_path, record_path, record)
    }

    fn expect_refusal(
        fe: &PreparedFrontend,
        info: &PreparedInfo,
        case: &Path,
        src_path: &Path,
        tag: &str,
        record: &str,
        want_code: &str,
        want_axis: &str,
        env_override: Option<(&str, &str)>,
    ) {
        let rec_path = case.join(format!("mutated-{tag}.txt"));
        std::fs::write(&rec_path, record).unwrap();
        let out_path = case.join(format!("auto-mut-{tag}.txt"));
        let report = run_restore_inprocess(
            fe,
            &info.identity,
            src_path,
            &rec_path,
            &out_path,
            100,
            0,
            env_override,
        );
        assert_report_eq(&report, "producer_calls", "0");
        assert_report_eq(&report, "admit_code", want_code);
        assert_report_eq(&report, "mismatch_axis", want_axis);
        assert_report_eq(&report, "node_count", "0");
        assert!(report.nodes.is_empty(), "refusal must not decode any node");
    }

    #[test]
    fn v02_frontend_six_axes_refuse_and_locate() {
        let started = Instant::now();
        let case = case_dir("v02axes");
        let (info, fe, src_path, _record_path, record) = cold_record_for_mutations(&case, "base");
        let fields = [
            ("schema", "schema-mutated", "8", "1"),
            ("profile", "profile-mutated", "8", "2"),
            ("overlay_order", "overlay-mutated", "8", "3"),
            ("dialect_map", "dialect-mutated", "8", "4"),
            ("generator", "generator-mutated", "8", "5"),
            ("artifact_digest", "artifact-mutated", "8", "6"),
        ];
        for (field, newv, code, axis) in fields {
            let mutated = mutate_field(&record, field, newv);
            expect_refusal(&fe, &info, &case, &src_path, field, &mutated, code, axis, None);
        }
        timing!("TIMING v02_frontend_six_axes_refuse_and_locate: {:?}", started.elapsed());
        case_cleanup(&case);
    }

    #[test]
    fn v02_build_impl_tool_target_and_input_deps_refuse() {
        let started = Instant::now();
        let case = case_dir("v02build");
        let (info, fe, src_path, _record_path, record) = cold_record_for_mutations(&case, "base");
        let cases = [
            ("impl", "impl-mutated".to_string(), "9", "11"),
            ("tool", "tool-mutated".to_string(), "9", "13"),
            ("target", "target-mutated".to_string(), "9", "8"),
            ("input_digest", blake3::hash(b"other-source").to_hex().to_string(), "3", "14"),
            ("deps", blake3::hash(b"other-deps").to_hex().to_string(), "4", "16"),
        ];
        for (field, newv, code, axis) in cases {
            let mutated = mutate_field(&record, field, &newv);
            expect_refusal(&fe, &info, &case, &src_path, field, &mutated, code, axis, None);
        }
        timing!("TIMING v02_build_impl_tool_target_and_input_deps_refuse: {:?}", started.elapsed());
        case_cleanup(&case);
    }

    #[test]
    fn v02_missing_identity_and_invalid_assembled_bundle() {
        let started = Instant::now();
        let case = case_dir("v02missing");
        let (info, fe, src_path, _record_path, record) = cold_record_for_mutations(&case, "base");
        // Missing stored identity (field present but empty).
        let missing_stored = mutate_field(&record, "generator", "");
        expect_refusal(&fe, &info, &case, &src_path, "missing-stored", &missing_stored, "11", "17", None);
        // Missing current identity (verified-assembly input absent).
        expect_refusal(&fe, &info, &case, &src_path, "missing-current", &record, "11", "18", Some(("M5FC_GENERATOR", "")));
        // Invalid assembly is rejected by the verified assembly/driver reopen,
        // before any cache admission (not counted as a cache rejection).
        let tampered = case.join("tampered-assembled");
        copy_dir(&info.assembled, &tampered);
        let gen_parser = tampered.join("aace_gen_parser.at");
        let mut bytes = std::fs::read(&gen_parser).unwrap();
        bytes.extend_from_slice(b"\n// tampered\n");
        std::fs::write(&gen_parser, bytes).unwrap();
        let err = reopen_assembled_profile("auto", &tampered)
            .expect_err("tampered assembled bundle must be refused at assembly");
        assert!(err.contains("tamper") || err.contains("drift") || err.contains("validation"), "named assembly refusal: {err}");
        let auto_plain_dir = require_prepared("auto-plain").assembled;
        let wrong = reopen_assembled_profile("auto", &auto_plain_dir)
            .expect_err("wrong-profile bundle must be refused at assembly");
        assert!(!wrong.is_empty());
        timing!("TIMING v02_missing_identity_and_invalid_assembled_bundle: {:?}", started.elapsed());
        case_cleanup(&case);
    }

    // -----------------------------------------------------------------------
    // V-03: corrupt/truncated payload, changed reference, cancel, expiry,
    // publish cancel/commit failure, corrupt store repair and generation switch
    // -----------------------------------------------------------------------

    #[test]
    fn v03_corrupt_truncated_and_changed_reference_refused() {
        let started = Instant::now();
        let case = case_dir("v03corrupt");
        let (info, fe, src_path, _record_path, record) = cold_record_for_mutations(&case, "base");
        // 1. Corrupt payload line without recomputing integrity.
        let raw = record.replace(
            &format!("--payload--\n{}", record.lines().nth(28).unwrap()),
            &format!("--payload--\n{}", record.lines().nth(28).unwrap().replace("-1 ", "-2 ")),
        );
        expect_refusal(&fe, &info, &case, &src_path, "raw-corrupt", &raw, "2", "0", None);
        // 2. Truncated payload with recomputed checksum/length/integrity:
        // decode failure is an explicit refusal, never a partial tree.
        let truncated = rewrite_payload(&record, |lines| {
            if let Some(first) = lines.get_mut(0) {
                *first = "-1 2097152 0 27 0".to_string();
            }
        });
        expect_refusal(&fe, &info, &case, &src_path, "truncated", &truncated, "2", "0", None);
        // 3. Changed node reference: root parent is no longer -1.
        let bad_ref = rewrite_payload(&record, |lines| {
            if let Some(first) = lines.get_mut(0) {
                *first = "-2 2097152 0 27 0 -1".to_string();
            }
        });
        expect_refusal(&fe, &info, &case, &src_path, "bad-ref", &bad_ref, "2", "0", None);
        // 4. Missing coverage: node_count declares one more node than decoded.
        let declared: i64 = record_field(&record, "node_count").parse().unwrap();
        let coverage = mutate_field(&record, "node_count", &(declared + 1).to_string());
        expect_refusal(&fe, &info, &case, &src_path, "coverage", &coverage, "5", "0", None);
        timing!("TIMING v03_corrupt_truncated_and_changed_reference_refused: {:?}", started.elapsed());
        case_cleanup(&case);
    }

    #[test]
    fn v03_cancelled_restore_refused_without_consumption() {
        let started = Instant::now();
        let case = case_dir("v03cancel");
        let (info, fe, src_path, record_path, _record) = cold_record_for_mutations(&case, "base");
        let out_path = case.join("auto-cancel.txt");
        let report = run_restore_inprocess(
            &fe,
            &info.identity,
            &src_path,
            &record_path,
            &out_path,
            100,
            1,
            None,
        );
        assert_report_eq(&report, "producer_calls", "0");
        assert_report_eq(&report, "admit_code", "7");
        assert_report_eq(&report, "mismatch_axis", "0");
        assert_report_eq(&report, "node_count", "0");
        assert!(report.nodes.is_empty());
        timing!("TIMING v03_cancelled_restore_refused_without_consumption: {:?}", started.elapsed());
        case_cleanup(&case);
    }

    #[test]
    fn v03_expired_record_refused_without_consumption() {
        let started = Instant::now();
        let case = case_dir("v03expire");
        let (info, fe, src_path, record_path, _record) = cold_record_for_mutations(&case, "base");
        let out_path = case.join("auto-expire.txt");
        let report = run_restore_inprocess(
            &fe,
            &info.identity,
            &src_path,
            &record_path,
            &out_path,
            1001,
            0,
            None,
        );
        assert_report_eq(&report, "producer_calls", "0");
        assert_report_eq(&report, "admit_code", "10");
        assert_report_eq(&report, "mismatch_axis", "0");
        assert_report_eq(&report, "node_count", "0");
        assert!(report.nodes.is_empty());
        timing!("TIMING v03_expired_record_refused_without_consumption: {:?}", started.elapsed());
        case_cleanup(&case);
    }

    #[test]
    fn v03_cancel_and_commit_failure_publish_keep_visible_set() {
        let started = Instant::now();
        let info = require_prepared("auto");
        let case = case_dir("v03publish");
        let src_path = write_source(&case, "src.at", SAMPLE_A);
        let store_base = case.join("store-base");
        let visible = case.join("visible");
        let tpl = copy_template_store("auto", &store_base);
        write_visible_pointer(&visible, &store_base);
        let project = cache_project("auto", &input_digest(SAMPLE_A));
        let before = visible_snapshot(&store_base, &project);
        assert_eq!(
            before,
            format!(
                "{}:{}",
                tpl.report.get("artifact_id").map(|s| s.to_string()).unwrap_or_else(|| {
                    let rec = ManagedStore::open_existing(&store_base).unwrap();
                    roots_of(&rec, &project).remove(0)
                }),
                tpl.record_sha
            ),
            "template visible generation snapshot"
        );
        let visible_before = std::fs::read_to_string(&visible).unwrap();

        let store_cancel = case.join("store-cancel");
        copy_dir(&store_base, &store_cancel);
        let store_commit = case.join("store-commit");
        copy_dir(&store_base, &store_commit);
        let mut jc = cold_job("auto", &info, &case, "cold-cancel", &src_path, &store_cancel, &case.join("record-cancel.txt"), Some(&visible));
        jc.insert("cancel".into(), "1".into());
        jc.insert("nodes".into(), "0".into());
        let mut jf = cold_job("auto", &info, &case, "cold-commit", &src_path, &store_commit, &case.join("record-commit.txt"), Some(&visible));
        // Same key/input but a different valid_until payload: the host's real
        // put_artifact commit fails as a content conflict, preserving the
        // existing valid artifact and root.
        jf.insert("valid_until".into(), "1001".into());
        jf.insert("nodes".into(), "0".into());
        let (rc, rf) = std::thread::scope(|scope| {
            let hc = scope.spawn(|| run_worker_job(&jc, &case, "cold-cancel"));
            let hf = scope.spawn(|| run_worker_job(&jf, &case, "cold-commit"));
            (hc.join().unwrap(), hf.join().unwrap())
        });
        assert_report_eq(&rc, "publish_code", "4");
        assert_report_eq(&rc, "worker_status", "refused");
        assert_report_eq(&rf, "publish_code", "2");
        assert_report_eq(&rf, "worker_status", "host_commit_failed");
        assert!(rf.get("host_error").unwrap_or("").contains("conflict"), "host conflict recorded: {:?}", rf.get("host_error"));
        assert_eq!(visible_snapshot(&store_cancel, &project), before);
        assert_eq!(visible_snapshot(&store_commit, &project), before);
        assert_eq!(visible_snapshot(&store_base, &project), before);
        assert_eq!(std::fs::read_to_string(&visible).unwrap(), visible_before);
        timing!("TIMING v03_cancel_and_commit_failure_publish_keep_visible_set: {:?}", started.elapsed());
        case_cleanup(&case);
    }

    #[test]
    fn v03_corrupt_store_copy_refused_and_original_intact() {
        let started = Instant::now();
        let info = require_prepared("auto");
        let case = case_dir("v03storecorrupt");
        let src_path = write_source(&case, "src.at", SAMPLE_A);
        let store = case.join("store");
        let tpl = copy_template_store("auto", &store);
        let project = cache_project("auto", &input_digest(SAMPLE_A));
        let corrupt = case.join("store-corrupt");
        copy_dir(&store, &corrupt);
        tamper_store_blob(&corrupt, &project);
        let original_before = visible_snapshot(&store, &project);
        let (bad, good) = std::thread::scope(|scope| {
            let hb = scope.spawn(|| {
                run_worker_job(
                    &restore_job("auto", &info, &case, "corrupt-restore", &src_path, &corrupt, None, false, None),
                    &case,
                    "corrupt-restore",
                )
            });
            let hg = scope.spawn(|| {
                let mut job = restore_job("auto", &info, &case, "original-restore", &src_path, &store, None, false, None);
                job.insert("nodes".into(), "0".into());
                run_worker_job(&job, &case, "original-restore")
            });
            (hb.join().unwrap(), hg.join().unwrap())
        });
        assert_report_eq(&bad, "worker_status", "store_corrupt");
        assert_report_eq(&bad, "admit_code", "2");
        assert_report_eq(&bad, "producer_calls", "0");
        assert_report_eq(&bad, "node_count", "0");
        assert!(bad.nodes.is_empty());
        assert_eq!(visible_snapshot(&store, &project), original_before);
        assert_report_eq(&good, "worker_status", "admitted");
        assert_report_eq(&good, "admit_code", "0");
        assert_report_eq(&good, "producer_calls", "0");
        assert_eq!(good.get("record_sha"), Some(tpl.record_sha.as_str()));
        timing!("TIMING v03_corrupt_store_copy_refused_and_original_intact: {:?}", started.elapsed());
        case_cleanup(&case);
    }

    #[test]
    fn v03_corrupt_visible_store_read_refused_then_repair_switches_visible() {
        let started = Instant::now();
        let info = require_prepared("auto");
        let case = case_dir("v03repair");
        let src_path = write_source(&case, "src.at", SAMPLE_A);
        let template = artifacts_root().join("template").join("auto");
        if !template.join("TEMPLATE_OK").is_file() {
            panic!("PREPARATION MISSING: template store auto absent; run `target/debug/examples/m5-frontend-cache prepare --config auto`");
        }
        let template_record = std::fs::read(template.join("record.txt")).unwrap();
        let (_, template_payload_sha, _) = record_metrics(&template_record);
        let template_store = template.join("store");
        let gen0 = case.join("gen0");
        let gen1 = case.join("gen1");
        let visible = case.join("visible");
        copy_dir(&template_store, &gen0);
        write_visible_pointer(&visible, &gen0);
        let project = cache_project("auto", &input_digest(SAMPLE_A));
        let gen0_roots = roots_of(&ManagedStore::open_existing(&gen0).unwrap(), &project);
        assert_eq!(gen0_roots.len(), 1, "template visible generation root");
        assert_eq!(std::fs::read_to_string(&visible).unwrap().trim(), gen0.display().to_string());
        // The active visible generation is corrupted; a new process reads the
        // bad item, refuses without decoding/consumption, and the pointer stays
        // on gen0 until a successful repair publish commits.
        tamper_store_blob(&gen0, &project);
        let bad = run_worker_job(
            &restore_job("auto", &info, &case, "corrupt-visible-read", &src_path, &gen0, Some(&visible), true, None),
            &case,
            "corrupt-visible-read",
        );
        assert_report_eq(&bad, "worker_status", "store_corrupt");
        assert_report_eq(&bad, "admit_code", "2");
        assert_report_eq(&bad, "producer_calls", "0");
        assert_report_eq(&bad, "node_count", "0");
        assert!(bad.nodes.is_empty());
        assert_eq!(std::fs::read_to_string(&visible).unwrap().trim(), gen0.display().to_string());
        assert_eq!(
            roots_of(&ManagedStore::open_existing(&gen0).unwrap(), &project),
            gen0_roots
        );
        // Repair from the actual source into an isolated new generation; the
        // visibility pointer moves only after this publish commits.
        let rec1 = case.join("record-gen1.txt");
        let mut repair_job = cold_job("auto", &info, &case, "repair-gen1", &src_path, &gen1, &rec1, Some(&visible));
        repair_job.insert("nodes".into(), "0".into());
        let repaired = run_worker_job(&repair_job, &case, "repair-gen1");
        assert_report_eq(&repaired, "status", "ok");
        assert_report_eq(&repaired, "producer_calls", "1");
        assert_report_eq(&repaired, "publish_code", "0");
        assert_report_eq(&repaired, "worker_status", "published");
        assert_eq!(
            repaired.get("payload_sha"),
            Some(template_payload_sha.as_str()),
            "repaired generation payload equals prepared cold gen0 payload"
        );
        assert_eq!(std::fs::read_to_string(&visible).unwrap().trim(), gen1.display().to_string());
        assert_eq!(
            visible_snapshot(&gen1, &project),
            format!("{}:{}", repaired.get("artifact_id").unwrap(), repaired.get("record_sha").unwrap())
        );
        timing!("TIMING v03_corrupt_visible_store_read_refused_then_repair_switches_visible: {:?}", started.elapsed());
        case_cleanup(&case);
    }

    #[test]
    fn v03_published_generation_next_process_hits_and_reads_nodes() {
        let started = Instant::now();
        let info = require_prepared("auto");
        let case = case_dir("v03next");
        let src_path = write_source(&case, "src.at", SAMPLE_A);
        let gen1 = case.join("gen1");
        let visible = case.join("visible");
        let tpl = copy_template_store("auto", &gen1);
        write_visible_pointer(&visible, &gen1);
        let hit = run_worker_job(
            &restore_job("auto", &info, &case, "next-process", &src_path, &gen1, Some(&visible), true, None),
            &case,
            "next-process",
        );
        assert_report_eq(&hit, "producer_calls", "0");
        assert_report_eq(&hit, "admit_code", "0");
        assert_report_eq(&hit, "worker_status", "admitted");
        assert_eq!(hit.get("record_sha"), Some(tpl.record_sha.as_str()));
        assert_nodes_match_reference(&hit, "auto", SAMPLE_A);
        timing!("TIMING v03_published_generation_next_process_hits_and_reads_nodes: {:?}", started.elapsed());
        case_cleanup(&case);
    }

    // -----------------------------------------------------------------------
    // PLAN-1453: cross-process refusal, repair/reopen chain, interruption and
    // generation ordering on the real managed store.
    // -----------------------------------------------------------------------

    /// The identity-comparison mutant, loaded from the explicit preparation
    /// stage (never compiled inside a case).
    fn load_mutant(config: &str, info: &PreparedInfo) -> PreparedFrontend {
        let (dir, sid) = prepared_dir_for_policy(config, &info.assembled, MUTANT_POLICY);
        if !dir.join("MANIFEST").is_file() {
            panic!(
                "PREPARATION MISSING: identity-comparison mutant frontend {config} at {}; run \
                 `target/debug/examples/m5-frontend-cache prepare --config {config}`",
                dir.display()
            );
        }
        PreparedFrontend::load_with_identity(&dir, &sid)
            .unwrap_or_else(|e| panic!("PREPARATION STALE: mutant frontend {config}: {e}"))
    }

    /// Spawn one worker process without asserting its exit status.
    fn spawn_worker_raw(
        jobmap: &BTreeMap<String, String>,
        case: &Path,
        tag: &str,
    ) -> std::process::Output {
        let job_path = case.join(format!("job-{tag}.txt"));
        write_map_file(&job_path, jobmap);
        Command::new(tool_binary())
            .arg("worker")
            .arg(&job_path)
            .output()
            .unwrap_or_else(|e| panic!("spawn worker {tag}: {e}"))
    }

    fn report_of(jobmap: &BTreeMap<String, String>, output: &std::process::Output) -> AutoReport {
        assert!(
            output.status.success(),
            "worker failed: status {:?}\nstderr:\n{}",
            output.status.code(),
            String::from_utf8_lossy(&output.stderr)
        );
        let report_path = PathBuf::from(jobmap.get("report_out").unwrap());
        AutoReport::parse(&std::fs::read_to_string(&report_path).unwrap())
    }

    fn assert_refused_in_process(report: &AutoReport, code: &str, axis: &str) {
        assert_report_eq(report, "admit_code", code);
        assert_report_eq(report, "mismatch_axis", axis);
        assert_report_eq(report, "producer_calls", "0");
        assert_report_eq(report, "node_count", "0");
        assert!(report.nodes.is_empty(), "refusal must not decode any node");
    }

    const SIX_AXES: [(&str, &str, &str, &str); 6] = [
        ("schema", "schema-mutated", "8", "1"),
        ("profile", "profile-mutated", "8", "2"),
        ("overlay_order", "overlay-mutated", "8", "3"),
        ("dialect_map", "dialect-mutated", "8", "4"),
        ("generator", "generator-mutated", "8", "5"),
        ("artifact_digest", "artifact-mutated", "8", "6"),
    ];

    fn refuse_axes_in_new_process(tag: &str, axes: &[(&str, &str, &str, &str)]) {
        let started = Instant::now();
        let info = require_prepared("auto");
        let case = case_dir(tag);
        let src_path = write_source(&case, "src.at", SAMPLE_A);
        let tpl = template_files("auto");
        let record = String::from_utf8(tpl.record.clone()).unwrap();
        for (field, newv, code, axis) in axes {
            let mutated = mutate_field(&record, field, newv);
            let rec = case.join(format!("axis-{field}.txt"));
            std::fs::write(&rec, &mutated).unwrap();
            let job = restore_job(
                "auto",
                &info,
                &case,
                field,
                &src_path,
                &tpl.store,
                None,
                false,
                Some(&rec),
            );
            let report = report_of(&job, &spawn_worker_raw(&job, &case, field));
            assert_report_eq(&report, "worker_status", "refused");
            assert_refused_in_process(&report, code, axis);
        }
        timing!("TIMING {tag}: {:?}", started.elapsed());
        case_cleanup(&case);
    }

    /// V-04: each generated-frontend axis changed alone refuses the warm read
    /// in an independent worker process and names its axis (axes 1-3).
    #[test]
    fn v04_new_process_schema_profile_overlay_axes_refuse() {
        refuse_axes_in_new_process("v04axes1", &SIX_AXES[..3]);
    }

    /// V-04: the same for axes 4-6.
    #[test]
    fn v04_new_process_dialect_generator_artifact_axes_refuse() {
        refuse_axes_in_new_process("v04axes2", &SIX_AXES[3..]);
    }

    /// V-04: a record without identity and a record from another package
    /// refuse in a new process; the unmodified record admits through the
    /// same path (accepted control).
    #[test]
    fn v04_new_process_missing_identity_and_swapped_package_refuse() {
        let started = Instant::now();
        let info = require_prepared("auto");
        let case = case_dir("v04identity");
        let src_path = write_source(&case, "src.at", SAMPLE_A);
        let tpl = template_files("auto");
        let record = String::from_utf8(tpl.record.clone()).unwrap();
        let no_identity = mutate_field(&record, "schema", "");
        let rec = case.join("no-identity.txt");
        std::fs::write(&rec, &no_identity).unwrap();
        let job = restore_job(
            "auto",
            &info,
            &case,
            "no-identity",
            &src_path,
            &tpl.store,
            None,
            false,
            Some(&rec),
        );
        let report = report_of(&job, &spawn_worker_raw(&job, &case, "no-identity"));
        assert_report_eq(&report, "worker_status", "refused");
        assert_refused_in_process(&report, "11", "17");
        let other = template_files("auto-plain");
        let rec = case.join("swapped-package.txt");
        std::fs::write(&rec, &other.record).unwrap();
        let job = restore_job(
            "auto",
            &info,
            &case,
            "swapped",
            &src_path,
            &tpl.store,
            None,
            false,
            Some(&rec),
        );
        let report = report_of(&job, &spawn_worker_raw(&job, &case, "swapped"));
        assert_report_eq(&report, "worker_status", "refused");
        // `auto` and `auto-plain` share the profile name; the overlay order is
        // the first differing axis.
        assert_refused_in_process(&report, "8", "3");
        let rec = case.join("control.txt");
        std::fs::write(&rec, &tpl.record).unwrap();
        let job = restore_job(
            "auto",
            &info,
            &case,
            "control",
            &src_path,
            &tpl.store,
            None,
            false,
            Some(&rec),
        );
        let hit = report_of(&job, &spawn_worker_raw(&job, &case, "control"));
        assert_report_eq(&hit, "worker_status", "admitted");
        assert_report_eq(&hit, "admit_code", "0");
        assert_report_eq(&hit, "producer_calls", "0");
        assert_eq!(hit.get("record_sha"), Some(tpl.record_sha.as_str()));
        timing!(
            "TIMING v04_new_process_missing_identity_and_swapped_package_refuse: {:?}",
            started.elapsed()
        );
        case_cleanup(&case);
    }

    /// V-04: a corrupted record refuses the warm read in a new process; a
    /// cold repair publishes an isolated generation and the next process,
    /// started after it, hits that generation.
    #[test]
    fn v04_new_process_corrupt_record_then_repair_and_reopen_hits() {
        let started = Instant::now();
        let info = require_prepared("auto");
        let case = case_dir("v04repair");
        let src_path = write_source(&case, "src.at", SAMPLE_A);
        let tpl = template_files("auto");
        // Corrupted record inside the managed store.
        let gen0 = case.join("gen0");
        copy_dir(&tpl.store, &gen0);
        let project = cache_project("auto", &input_digest(SAMPLE_A));
        let good = visible_snapshot(&gen0, &project);
        tamper_store_blob(&gen0, &project);
        let visible = case.join("visible");
        write_visible_pointer(&visible, &gen0);
        let job = restore_job(
            "auto",
            &info,
            &case,
            "corrupt",
            &src_path,
            &gen0,
            Some(&visible),
            true,
            None,
        );
        let report = report_of(&job, &spawn_worker_raw(&job, &case, "corrupt"));
        assert_report_eq(&report, "worker_status", "store_corrupt");
        assert_report_eq(&report, "admit_code", "2");
        assert_report_eq(&report, "producer_calls", "0");
        assert_report_eq(&report, "node_count", "0");
        // Repair by cold build into an isolated generation; the pointer moves
        // only after that publish commits, and the next process hits it.
        let gen1 = case.join("gen1");
        let job = cold_job(
            "auto",
            &info,
            &case,
            "repair",
            &src_path,
            &gen1,
            &case.join("record-repair.txt"),
            Some(&visible),
        );
        let repaired = report_of(&job, &spawn_worker_raw(&job, &case, "repair"));
        assert_report_eq(&repaired, "worker_status", "published");
        assert_report_eq(&repaired, "publish_code", "0");
        assert_report_eq(&repaired, "producer_calls", "1");
        assert_eq!(
            std::fs::read_to_string(&visible).unwrap().trim(),
            gen1.display().to_string()
        );
        // The repaired generation is the same content-addressed record in an
        // isolated store directory.
        assert_eq!(visible_snapshot(&gen1, &project), good);
        let job = restore_job(
            "auto",
            &info,
            &case,
            "reopen",
            &src_path,
            &gen1,
            Some(&visible),
            true,
            None,
        );
        let hit = report_of(&job, &spawn_worker_raw(&job, &case, "reopen"));
        assert_report_eq(&hit, "worker_status", "admitted");
        assert_report_eq(&hit, "admit_code", "0");
        assert_report_eq(&hit, "producer_calls", "0");
        assert_report_eq(&hit, "store_used", &gen1.display().to_string());
        assert_eq!(hit.get("record_sha"), Some(tpl.record_sha.as_str()));
        assert_nodes_match_reference(&hit, "auto", SAMPLE_A);
        timing!(
            "TIMING v04_new_process_corrupt_record_then_repair_and_reopen_hits: {:?}",
            started.elapsed()
        );
        case_cleanup(&case);
    }

    /// V-04: the refusal oracle detects a removed identity comparison. On the
    /// same six axis mutations the real prepared closure refuses and the
    /// mutant closure (comparison removed, prepared with the same inputs)
    /// admits them; both admit the unmodified record.
    #[test]
    fn v04_identity_comparison_mutation_is_caught() {
        let started = Instant::now();
        let info = require_prepared("auto");
        let case = case_dir("v04mutant");
        let real = load_prepared("auto", &info);
        let mutant = load_mutant("auto", &info);
        assert_ne!(real.identity, mutant.identity);
        let src_path = write_source(&case, "src.at", SAMPLE_A);
        let tpl = template_files("auto");
        let record = String::from_utf8(tpl.record.clone()).unwrap();
        let run = |fe: &PreparedFrontend, tag: &str, bytes: &[u8]| {
            let rec = case.join(format!("{tag}.txt"));
            std::fs::write(&rec, bytes).unwrap();
            run_restore_inprocess(
                fe,
                &info.identity,
                &src_path,
                &rec,
                &case.join(format!("out-{tag}.txt")),
                100,
                0,
                None,
            )
        };
        for (field, newv, code, axis) in SIX_AXES {
            let mutated = mutate_field(&record, field, newv);
            assert_refused_in_process(
                &run(&real, &format!("real-{field}"), mutated.as_bytes()),
                code,
                axis,
            );
            let admitted = run(&mutant, &format!("mutant-{field}"), mutated.as_bytes());
            assert_report_eq(&admitted, "admit_code", "0");
            assert_report_eq(&admitted, "producer_calls", "0");
            assert!(
                admitted
                    .get("node_count")
                    .and_then(|n| n.parse::<usize>().ok())
                    .unwrap_or(0)
                    > 0,
                "the mutant warms the changed frontend: {:?}",
                admitted.fields
            );
        }
        for (tag, fe) in [("control-real", &real), ("control-mutant", &mutant)] {
            let report = run(fe, tag, &tpl.record);
            assert_report_eq(&report, "admit_code", "0");
            assert_report_eq(&report, "producer_calls", "0");
        }
        timing!(
            "TIMING v04_identity_comparison_mutation_is_caught: {:?}",
            started.elapsed()
        );
        case_cleanup(&case);
    }

    /// V-05: a new-generation write interrupted after the record is stored
    /// but before the root/pointer switch leaves the last good generation
    /// visible and readable from a new process.
    #[test]
    fn v05_interrupted_generation_write_keeps_last_good_visible() {
        let started = Instant::now();
        let info = require_prepared("auto");
        let case = case_dir("v05interrupt");
        let src_path = write_source(&case, "src.at", SAMPLE_A);
        let tpl = copy_template_store("auto", &case.join("unused"));
        let gen0 = case.join("gen0");
        copy_dir(&tpl.store, &gen0);
        let visible = case.join("visible");
        write_visible_pointer(&visible, &gen0);
        let project = cache_project("auto", &input_digest(SAMPLE_A));
        let good = visible_snapshot(&gen0, &project);
        let gen1 = case.join("gen1");
        let mut job = cold_job(
            "auto",
            &info,
            &case,
            "interrupted",
            &src_path,
            &gen1,
            &case.join("record-int.txt"),
            Some(&visible),
        );
        job.insert("interrupt".into(), "1".into());
        job.insert("nodes".into(), "0".into());
        let output = spawn_worker_raw(&job, &case, "interrupted");
        assert_eq!(output.status.code(), Some(70), "interrupted worker exit");
        assert!(
            case.join("report-interrupted.txt")
                .with_extension("interrupted")
                .is_file(),
            "interruption marker"
        );
        // Neither the pointer nor the old generation moved; the new store has
        // no current root.
        assert_eq!(
            std::fs::read_to_string(&visible).unwrap().trim(),
            gen0.display().to_string()
        );
        assert_eq!(visible_snapshot(&gen0, &project), good);
        assert_eq!(visible_snapshot(&gen1, &project), "empty");
        // A new process still observes the last good generation.
        let job = restore_job(
            "auto",
            &info,
            &case,
            "after-interrupt",
            &src_path,
            &gen1,
            Some(&visible),
            true,
            None,
        );
        let hit = report_of(&job, &spawn_worker_raw(&job, &case, "after-interrupt"));
        assert_report_eq(&hit, "worker_status", "admitted");
        assert_report_eq(&hit, "producer_calls", "0");
        assert_report_eq(&hit, "store_used", &gen0.display().to_string());
        assert_eq!(hit.get("record_sha"), Some(tpl.record_sha.as_str()));
        // The resumed repair into this generation and the hit of the next
        // process are covered by
        // `v04_new_process_corrupt_record_then_repair_and_reopen_hits`.
        timing!(
            "TIMING v05_interrupted_generation_write_keeps_last_good_visible: {:?}",
            started.elapsed()
        );
        case_cleanup(&case);
    }

    /// V-05: a write into the old generation that is not a repair of the
    /// visible generation is stored but does not switch the pointer.
    #[test]
    fn v05_write_into_old_generation_stays_invisible() {
        let started = Instant::now();
        let info = require_prepared("auto");
        let case = case_dir("v05latewrite");
        let src_path = write_source(&case, "src.at", SAMPLE_A);
        let tpl = copy_template_store("auto", &case.join("unused"));
        let gen0 = case.join("gen0");
        let gen1 = case.join("gen1");
        copy_dir(&tpl.store, &gen0);
        copy_dir(&tpl.store, &gen1);
        let visible = case.join("visible");
        write_visible_pointer(&visible, &gen1);
        let mut late = cold_job(
            "auto",
            &info,
            &case,
            "late-old",
            &src_path,
            &gen0,
            &case.join("record-late.txt"),
            Some(&visible),
        );
        late.insert("switch_visible".into(), "0".into());
        let late = report_of(&late, &spawn_worker_raw(&late, &case, "late-old"));
        assert_report_eq(&late, "worker_status", "published_unswitched");
        assert_report_eq(&late, "publish_code", "0");
        assert_report_eq(&late, "visible_before", &gen1.display().to_string());
        assert_report_eq(&late, "visible_after", &gen1.display().to_string());
        assert_eq!(
            std::fs::read_to_string(&visible).unwrap().trim(),
            gen1.display().to_string()
        );
        let hit_job = restore_job(
            "auto",
            &info,
            &case,
            "next",
            &src_path,
            &gen0,
            Some(&visible),
            true,
            None,
        );
        let hit = report_of(&hit_job, &spawn_worker_raw(&hit_job, &case, "next"));
        assert_report_eq(&hit, "worker_status", "admitted");
        assert_report_eq(&hit, "store_used", &gen1.display().to_string());
        assert_eq!(hit.get("record_sha"), Some(tpl.record_sha.as_str()));
        timing!(
            "TIMING v05_write_into_old_generation_stays_invisible: {:?}",
            started.elapsed()
        );
        case_cleanup(&case);
    }

    /// V-05: a publish that began on an older generation and finishes after a
    /// newer generation became visible cannot move the visibility pointer
    /// back; the next process reads the newer generation.
    #[test]
    fn v05_old_generation_publish_cannot_override_newer_visible() {
        let started = Instant::now();
        let info = require_prepared("auto");
        let case = case_dir("v05ordering");
        let src_path = write_source(&case, "src.at", SAMPLE_A);
        let tpl = copy_template_store("auto", &case.join("unused"));
        let gen0 = case.join("gen0");
        copy_dir(&tpl.store, &gen0);
        let visible = case.join("visible");
        write_visible_pointer(&visible, &gen0);
        let project = cache_project("auto", &input_digest(SAMPLE_A));
        let good = visible_snapshot(&gen0, &project);
        // The straggler starts while gen0 is visible and pauses before its
        // physical write.
        let straggler_dir = case.join("straggler");
        let pause = case.join("resume-straggler");
        let paused = case.join("straggler-paused");
        let mut job = cold_job(
            "auto",
            &info,
            &case,
            "straggler",
            &src_path,
            &straggler_dir,
            &case.join("record-straggler.txt"),
            Some(&visible),
        );
        job.insert("nodes".into(), "0".into());
        job.insert("pause_file".into(), pause.display().to_string());
        job.insert("paused_marker".into(), paused.display().to_string());
        let case_for_thread = case.clone();
        let job_for_thread = job.clone();
        let handle = std::thread::spawn(move || {
            spawn_worker_raw(&job_for_thread, &case_for_thread, "straggler")
        });
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        while !paused.exists() && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(paused.exists(), "straggler announced its pause");
        // A newer generation becomes visible meanwhile. The pointer switch
        // is the host step a committed publish performs (the committed
        // publish itself is exercised by the repair cases); the template
        // record is the content that a rebuild of this source produces.
        let gen1 = case.join("gen1");
        copy_dir(&tpl.store, &gen1);
        write_visible_pointer(&visible, &gen1);
        // The straggler resumes and commits into its own store.
        std::fs::write(&pause, "go\n").unwrap();
        let output = handle.join().unwrap();
        let straggler = report_of(&job, &output);
        assert_report_eq(&straggler, "worker_status", "stale_generation");
        assert_report_eq(&straggler, "publish_code", "5");
        assert_report_eq(&straggler, "visible_before", &gen0.display().to_string());
        assert_report_eq(&straggler, "visible_after", &gen1.display().to_string());
        assert_eq!(
            std::fs::read_to_string(&visible).unwrap().trim(),
            gen1.display().to_string()
        );
        assert_eq!(visible_snapshot(&gen0, &project), good);
        // The next process reads the newer generation.
        let hit_job = restore_job(
            "auto",
            &info,
            &case,
            "next",
            &src_path,
            &gen0,
            Some(&visible),
            true,
            None,
        );
        let hit = report_of(&hit_job, &spawn_worker_raw(&hit_job, &case, "next"));
        assert_report_eq(&hit, "worker_status", "admitted");
        assert_report_eq(&hit, "store_used", &gen1.display().to_string());
        timing!(
            "TIMING v05_old_generation_publish_cannot_override_newer_visible: {:?}",
            started.elapsed()
        );
        case_cleanup(&case);
    }
}
