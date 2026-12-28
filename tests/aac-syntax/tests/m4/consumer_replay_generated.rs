//! PLAN-1452: real generated-frontend observation, existing compile-entry
//! replay and independent reference comparisons for the seven-family sheet.
//!
//! Daily tests never compile an Auto closure. The pre-test preparation tool
//! `examples/m4-generated-replay.rs` writes:
//! - `native-{generated,handwritten}-<config>/driver`: observation-only native
//!   executables bound to the closure source identity in `MANIFEST`;
//! - `generated-<config>/units.bin`: the generated-frontend observation plus
//!   the shared binding/typecheck/checked-HIR/ABC pipeline (used where the
//!   generated lane runs a complete compile, e.g. ordinary function).
//! Tests fail closed with a named preparation error if a bundle is absent or
//! stale; they never build one on demand.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use ace_aac_syntax_conformance::m4_generated_replay::{
    closure_identity, generated_closure_sources, generated_observer_sources,
    handwritten_closure_sources,
};
use ace_av_core::contract::{ExecOutcome, Value};
#[cfg(not(windows))]
use ace_av_core::platform_io::LinuxPlatformIo;
#[cfg(windows)]
use ace_av_core::platform_io::Win32PlatformIo;
use ace_av_core::program_snapshot::ProgramSnapshot;
use ace_av_core::ExecLimits;
use ace_syntax_runtime::lexer::CompiledScanner;

pub(crate) const GENERATOR_COMMIT: &str = ace_aac_syntax_conformance::m4_profiles::AUTO_PARSER_COMMIT;

const AUTO_SOURCE_GRAMMAR: &str = include_str!("../../../../grammars/auto-source.at");
const OVERLAY_AGE: &str = include_str!("../../../../grammars/overlays/auto-age.at");
const OVERLAY_CONFIG: &str = include_str!("../../../../grammars/overlays/auto-config.at");
const OVERLAY_FILE_MODE: &str = include_str!("../../../../grammars/overlays/auto-file-mode.at");
const OVERLAY_UI_COMPONENT: &str =
    include_str!("../../../../grammars/overlays/auto-ui-component.at");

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

fn replay_root() -> Result<PathBuf, String> {
    if let Some(v) = std::env::var_os("M4_GENERATED_REPLAY_ROOT") {
        let p = PathBuf::from(v);
        if !p.is_absolute() {
            return Err(format!(
                "M4_GENERATED_REPLAY_ROOT must be absolute: {}",
                p.display()
            ));
        }
        return Ok(p);
    }
    let artifacts = std::env::var_os("AUTO_PLAN_ARTIFACTS")
        .map(PathBuf::from)
        .ok_or_else(|| {
            "prepare the replay bundles (examples/m4-generated-replay.rs) and set M4_GENERATED_REPLAY_ROOT or AUTO_PLAN_ARTIFACTS".to_string()
        })?;
    if !artifacts.is_absolute() {
        return Err("AUTO_PLAN_ARTIFACTS must be absolute".into());
    }
    Ok(artifacts.join("generated-replay"))
}

fn read_manifest(dir: &PathBuf, schema: &str, identity_scheme: &str) -> Result<String, String> {
    let manifest = std::fs::read_to_string(dir.join("MANIFEST"))
        .map_err(|e| format!("prepare replay bundle at {}: {e}", dir.display()))?;
    let identity = std::fs::read_to_string(dir.join("IDENTITY"))
        .map_err(|e| format!("read {} IDENTITY: {e}", dir.display()))?
        .trim()
        .to_string();
    let expect = blake3::hash(format!("{identity_scheme}|{manifest}").as_bytes())
        .to_hex()
        .to_string();
    if identity != expect {
        return Err(format!(
            "{}: bundle identity mismatch (manifest hashes to {expect}, IDENTITY={identity})",
            dir.display()
        ));
    }
    let first = manifest.lines().next().unwrap_or("");
    if first != schema {
        return Err(format!(
            "{}: unknown replay schema {first:?}, expected {schema:?}",
            dir.display()
        ));
    }
    Ok(manifest)
}

// ---------------------------------------------------------------------------
// Observation-only native executables (generated and handwritten lanes)
// ---------------------------------------------------------------------------

pub(crate) fn observe_generated_syntax(config: &str, src: &str) -> Result<String, String> {
    run_native_prepared("observer-generated", config, src)
}

pub(crate) fn observe_handwritten(profile: &str, src: &str) -> Result<String, String> {
    run_native_prepared("observer-handwritten", profile, src)
}

fn run_native_prepared(kind: &str, config: &str, src: &str) -> Result<String, String> {
    let dir_tag = match kind {
        "observer-generated" => "generated",
        "observer-handwritten" => "handwritten",
        other => return Err(format!("unknown native observer kind {other}")),
    };
    let dir = replay_root()?.join(format!("native-{dir_tag}-{config}"));
    let manifest = read_manifest(&dir, "m4-1452-replay-native/1", "m4-1452-native/1")?;
    let (mut mkind, mut mconfig, mut mclosure) = (String::new(), String::new(), String::new());
    let (mut driver_len, mut driver_digest) = (0usize, String::new());
    for line in manifest.lines().skip(1) {
        let f: Vec<&str> = line.split('\t').collect();
        match f.first().copied() {
            Some("kind") if f.len() == 2 => mkind = f[1].to_string(),
            Some("config") if f.len() == 2 => mconfig = f[1].to_string(),
            Some("closure") if f.len() == 2 => mclosure = f[1].to_string(),
            Some("driver") if f.len() == 3 => {
                driver_len = f[1].parse().map_err(|_| "bad driver length")?;
                driver_digest = f[2].to_string();
            }
            _ => {
                return Err(format!(
                    "{}: unexpected native manifest line {line:?}",
                    dir.display()
                ))
            }
        }
    }
    if mkind != kind || mconfig != config {
        return Err(format!(
            "prepared native bundle says {mkind}/{mconfig}, expected {kind}/{config}"
        ));
    }
    let expected_mods = match kind {
        "observer-generated" => generated_observer_sources(config)?,
        "observer-handwritten" => handwritten_closure_sources(config)?,
        other => return Err(format!("unknown native observer kind {other}")),
    };
    let expected_closure = closure_identity(&expected_mods);
    if mclosure != expected_closure {
        return Err(format!(
            "prepared native {kind} {config} is stale: closure {mclosure} != current {expected_closure}; re-run examples/m4-generated-replay.rs"
        ));
    }
    let exe = dir.join("driver");
    let bytes = std::fs::read(&exe).map_err(|e| format!("read {}: {e}", exe.display()))?;
    if bytes.len() != driver_len || blake3::hash(&bytes).to_hex().as_str() != driver_digest {
        return Err(format!("{}: driver length/digest mismatch", exe.display()));
    }
    let run = std::process::Command::new(&exe)
        .env("M4_1452_SRC", src)
        .env("A2X_RT_BUDGET", "536870912")
        .output()
        .map_err(|e| format!("spawn {}: {e}", exe.display()))?;
    let speech = format!(
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    if run.status.code() != Some(0) || speech.contains("trap:") {
        return Err(format!(
            "{kind}/{config} native exit {:?}: {}",
            run.status.code(),
            speech.trim()
        ));
    }
    let at = speech
        .find("value:")
        .ok_or_else(|| format!("{kind}/{config} native driver: {}", speech.trim()))?;
    let mut result = speech[at + "value:".len()..].to_string();
    if result.ends_with('\n') {
        result.pop();
        if result.ends_with('\r') {
            result.pop();
        }
    }
    Ok(result)
}

// ---------------------------------------------------------------------------
// Generated-frontend observation + shared semantic pipeline units
// ---------------------------------------------------------------------------

thread_local! {
    static SNAPSHOTS: RefCell<BTreeMap<String, Rc<ProgramSnapshot>>> =
        RefCell::new(BTreeMap::new());
}

fn load_prepared_units(config: &str) -> Result<Rc<ProgramSnapshot>, String> {
    let key = format!("generated-units:{config}");
    if let Some(snap) = SNAPSHOTS.with(|s| s.borrow().get(&key).cloned()) {
        return Ok(snap);
    }
    let dir = replay_root()?.join(format!("generated-{config}"));
    let manifest = read_manifest(&dir, "m4-1452-replay-frontend/1", "m4-1452-frontend/1")?;
    let mut lines = manifest.lines().skip(1);
    if cfg!(windows) && lines.next() != Some("target\twindows") {
        return Err("expected prepared Windows std.env inputs".into());
    }
    let (mut mkind, mut mconfig, mut mclosure, mut mentry) =
        (String::new(), String::new(), String::new(), String::new());
    let (mut bin_len, mut bin_digest) = (0usize, String::new());
    let mut units: Vec<(usize, usize, String, String)> = Vec::new();
    for line in lines {
        let f: Vec<&str> = line.split('\t').collect();
        match f.first().copied() {
            Some("kind") if f.len() == 2 => mkind = f[1].to_string(),
            Some("config") if f.len() == 2 => mconfig = f[1].to_string(),
            Some("closure") if f.len() == 2 => mclosure = f[1].to_string(),
            Some("entry") if f.len() == 2 => mentry = f[1].to_string(),
            Some("bin") if f.len() == 3 => {
                bin_len = f[1].parse().map_err(|_| "bad bin length")?;
                bin_digest = f[2].to_string();
            }
            Some("unit") if f.len() == 5 => units.push((
                f[1].parse().map_err(|_| "bad unit offset")?,
                f[2].parse().map_err(|_| "bad unit length")?,
                f[3].to_string(),
                f[4].to_string(),
            )),
            _ => {
                return Err(format!(
                    "{}: unexpected manifest line {line:?}",
                    dir.display()
                ))
            }
        }
    }
    if mkind != "generated" || mconfig != config {
        return Err(format!(
            "prepared bundle says {mkind}/{mconfig}, expected generated/{config}"
        ));
    }
    let expected_mods = generated_closure_sources(config)?;
    let expected_closure = closure_identity(&expected_mods);
    if mclosure != expected_closure {
        return Err(format!(
            "prepared generated {config} pipeline bundle is stale: closure {mclosure} != current {expected_closure}; re-run examples/m4-generated-replay.rs"
        ));
    }
    let bin = std::fs::read(dir.join("units.bin")).map_err(|e| format!("read units.bin: {e}"))?;
    if bin.len() != bin_len || blake3::hash(&bin).to_hex().as_str() != bin_digest {
        return Err(format!(
            "{}: units.bin length/digest mismatch",
            dir.display()
        ));
    }
    let mut codes = Vec::with_capacity(units.len());
    for (offset, len, schema, module) in &units {
        let bytes = bin
            .get(*offset..offset.saturating_add(*len))
            .ok_or("unit range outside units.bin")?;
        let decoded = ace_av_core::decode_abc(bytes).map_err(|e| format!("decode unit: {e:?}"))?;
        let owner = ace_av_core::mir::OwnerScope {
            schema: schema.clone(),
            module: module.clone(),
        };
        let loaded = ace_av_core::verify_abc(decoded, &owner)
            .map_err(|e| format!("verify unit {module}: {e:?}"))?;
        codes.push(Arc::new(
            ace_av_core::function_code::FunctionCode::admit_unit(loaded, 1)
                .map_err(|e| format!("admit unit {module}: {e:?}"))?,
        ));
    }
    let snapshot = ProgramSnapshot::link(codes, &mentry, 1).map_err(|e| format!("link: {e}"))?;
    let snapshot = Rc::new(snapshot);
    SNAPSHOTS.with(|s| s.borrow_mut().insert(key, snapshot.clone()));
    Ok(snapshot)
}

/// Run the generated-frontend observation AND shared semantic pipeline
/// (`mode` = `"mir"` for Checked MIR/ABC or `"hir"` for the checked document).
pub(crate) fn observe_generated_pipeline(
    config: &str,
    src: &str,
    mode: &str,
) -> Result<String, String> {
    let snapshot = load_prepared_units(config)?;
    let env = BTreeMap::from([
        ("M4_1452_SRC".to_owned(), src.to_owned()),
        ("A2X_RT_BUDGET".to_owned(), "536870912".to_owned()),
        ("M4_1452_HIR".to_owned(), mode.to_owned()),
    ]);
    #[cfg(windows)]
    let _guard = ace_aac_syntax_conformance::windows_driver_env::scoped_environment(&env)?;
    #[cfg(windows)]
    let mut backend = Win32PlatformIo::default();
    #[cfg(not(windows))]
    let mut backend = {
        let mut backend = LinuxPlatformIo::default();
        for (name, value) in env {
            backend
                .env_overrides
                .insert(name.into_bytes(), Some(value.into_bytes()));
        }
        backend
    };
    let grants: Vec<String> = PLATFORM_CAPS.iter().map(|s| (*s).to_string()).collect();
    let limits = ExecLimits {
        max_steps: 2_000_000_000,
        wall: std::time::Duration::from_secs(30),
        max_slot_bytes: 512 * 1024 * 1024,
        ..ExecLimits::default()
    };
    let (out, _trace, _summary) = ace_av_core::av::execute_program_platform(
        &snapshot,
        &limits,
        &ace_av_core::CancelFlag::default(),
        &grants,
        None,
        &mut backend,
    )
    .map_err(|e| format!("generated/{config} ADMISSION {}: {}", e.code, e.message))?;
    match out {
        ExecOutcome::Success {
            value: Value::Str(h),
            ..
        } => String::from_utf8(h.bytes().to_vec())
            .map_err(|e| format!("generated/{config} non-UTF-8 result: {e}")),
        other => Err(format!("generated/{config} unexpected outcome {other:?}")),
    }
}

// ---------------------------------------------------------------------------
// Independent Rust reference parse under the same profile configuration
// ---------------------------------------------------------------------------

struct SliceText<'a>(&'a [u8]);

impl ace_syntax_runtime::parse::CtxTokenText for SliceText<'_> {
    fn token_equals(&self, start: u64, end: u64, want: &str) -> bool {
        self.0
            .get(start as usize..end as usize)
            .is_some_and(|b| b == want.as_bytes())
    }
}

thread_local! {
    static REFERENCE_GRAMMARS: RefCell<BTreeMap<String, Rc<(ace_syntax_runtime::program::GrammarProgram, ace_syntax_runtime::lexer::CompiledScanner)>>> =
        RefCell::new(BTreeMap::new());
}

/// Rust reference canonical CST and diagnostics under the locked profile
/// configuration (never from a generated bundle). Known sentinel encoding is
/// normalized by `normalize_reference_cst`; the caller compares lines and
/// records any remaining difference.
pub(crate) fn reference_report(config: &str, src: &str) -> Result<(String, Vec<String>), String> {
    use ace_aac_syntax_conformance::m4_profiles::locked_profile;
    use ace_syntax_grammar::compile_profile_overlay;
    use ace_syntax_runtime::parse::parse_snapshot_with_ctx;
    use ace_syntax_runtime::program::Budget as SyntaxBudget;
    use ace_syntax_runtime::snapshot::{PageStore, Snapshot};

    let grammar_and_scanner: Rc<(ace_syntax_runtime::program::GrammarProgram, CompiledScanner)> =
        REFERENCE_GRAMMARS.with(|cache| -> Result<_, String> {
            let mut cache = cache.borrow_mut();
            if let Some(existing) = cache.get(config) {
                return Ok(existing.clone());
            }
            let locked =
                locked_profile(config).ok_or_else(|| format!("unknown config {config}"))?;
            let overlap_refs: Vec<&str> = locked
                .overlays
                .iter()
                .map(|name| match *name {
                    "auto-age" => OVERLAY_AGE,
                    "auto-config" => OVERLAY_CONFIG,
                    "auto-file-mode" => OVERLAY_FILE_MODE,
                    "auto-ui-component" => OVERLAY_UI_COMPONENT,
                    other => panic!("unknown overlay {other}"),
                })
                .collect();
            let grammar = if overlap_refs.is_empty() {
                compile_profile_overlay(AUTO_SOURCE_GRAMMAR, Some(locked.profile), &[])
            } else {
                compile_profile_overlay(AUTO_SOURCE_GRAMMAR, Some(locked.profile), &overlap_refs)
            }
            .map_err(|e| format!("reference compile {config}: {e:?}"))?;
            let scanner =
                CompiledScanner::compile(&grammar).map_err(|e| format!("scanner: {e}"))?;
            let rc = Rc::new((grammar, scanner));
            cache.insert(config.to_string(), rc.clone());
            Ok(rc)
        })?;
    let (grammar, scanner) = grammar_and_scanner.as_ref();
    let snap = Snapshot::from_text(&Rc::new(PageStore::new()), src);
    let ctx = SliceText(src.as_bytes());
    let out = parse_snapshot_with_ctx(
        grammar,
        scanner,
        &snap,
        &SyntaxBudget::default(),
        Some(&ctx),
    )
    .map_err(|e| format!("reference parse {config}: {e}"))?;
    let diags = out
        .tree
        .diags
        .iter()
        .map(|d| format!("{}..{} {}", d.start, d.end, d.message))
        .collect();
    Ok((normalize_reference_cst(&out.tree.canonical()), diags))
}

pub(crate) fn normalize_reference_cst(canon: &str) -> String {
    canon
        .replace("4294967295", "-1")
        .replace("n4294967294", "n-1")
        .replace("n4294967293", "n-2")
        .replace("n4294967292", "n-3")
        .replace("n4294967291", "n-4")
}

// ---------------------------------------------------------------------------
// Shared text section helpers
// ---------------------------------------------------------------------------

pub(crate) fn field<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let needle = format!("{key}=");
    let start = line.find(&needle)? + needle.len();
    let rest = &line[start..];
    let end = rest.find(|c: char| c.is_whitespace()).unwrap_or(rest.len());
    Some(&rest[..end])
}

pub(crate) fn generated_cst(out: &str) -> &str {
    out.split_once("CST\n")
        .and_then(|(_, rest)| rest.split_once("DIAGS\n"))
        .map(|(cst, _)| cst)
        .unwrap_or("")
}

pub(crate) fn generated_diags(out: &str) -> Vec<String> {
    out.split_once("DIAGS\n")
        .and_then(|(_, rest)| rest.split_once("AST\n"))
        .map(|(diags, _)| {
            diags
                .lines()
                .filter(|l| !l.trim().is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

pub(crate) fn generated_ast(out: &str) -> &str {
    out.split_once("AST\n").map(|(_, ast)| ast).unwrap_or("")
}

pub(crate) fn line_diff(a: &str, b: &str) -> (usize, String) {
    let al: Vec<&str> = a.lines().collect();
    let bl: Vec<&str> = b.lines().collect();
    let mut n = 0;
    let mut first = String::new();
    for i in 0..al.len().max(bl.len()) {
        let l = al.get(i).copied().unwrap_or("<none>");
        let r = bl.get(i).copied().unwrap_or("<none>");
        if l != r {
            n += 1;
            if first.is_empty() {
                let cut = |s: &str| s.chars().take(140).collect::<String>();
                first = format!("line {i}: a={:?} b={:?}", cut(l), cut(r));
            }
        }
    }
    (n, first)
}

pub(crate) fn pipe_line(out: &str) -> &str {
    out.lines().find(|l| l.starts_with("PIPE|")).unwrap_or("")
}

pub(crate) fn abc_hex(out: &str) -> Option<String> {
    out.lines()
        .find_map(|l| l.strip_prefix("ABC_HEX="))
        .map(str::to_string)
}

pub(crate) fn hir_document(out: &str) -> Option<&str> {
    out.split_once("HIR_BEGIN\n")
        .and_then(|(_, rest)| rest.split_once("HIR_END\n"))
        .map(|(doc, _)| doc)
}

/// `CAP <index> <node> <start> <end>` rows -> `(node, start, end)`.
pub(crate) fn parse_capture_lines(out: &str) -> Vec<(usize, usize, usize)> {
    out.lines()
        .filter(|l| l.starts_with("CAP "))
        .filter_map(|l| {
            let p: Vec<&str> = l.split_whitespace().collect();
            if p.len() == 5 {
                Some((p[2].parse().ok()?, p[3].parse().ok()?, p[4].parse().ok()?))
            } else {
                None
            }
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Existing Gen1 compile entry (`AAC1053_GEN1_DIR`) and ABC execution
// ---------------------------------------------------------------------------

pub(crate) struct Gen1Outcome {
    pub report: String,
    pub abc: Vec<u8>,
    pub manifest_first_line: String,
}

pub(crate) fn run_gen1_project(src: &str) -> Result<Gen1Outcome, String> {
    let exe = ace_aac_syntax_conformance::m4_checked_events::compile_entry()?;
    let gen1_dir = PathBuf::from(
        std::env::var_os(ace_aac_syntax_conformance::m4_checked_events::GEN1_DIR).ok_or_else(
            || "set AAC1053_GEN1_DIR to the prepared Gen1 compiler directory".to_string(),
        )?,
    );
    let manifest_first_line = std::fs::read_to_string(gen1_dir.join("compile.manifest"))
        .map_err(|e| format!("read compile.manifest: {e}"))?
        .lines()
        .next()
        .unwrap_or("")
        .to_string();
    let dir = ace_aac_syntax_conformance::scratch("m4-1452-gen1-project");
    std::fs::write(dir.join("main.at"), src).map_err(|e| format!("write main.at: {e}"))?;
    let report_path = dir.join("report.txt");
    let abc_path = dir.join("out.abc");
    let run = std::process::Command::new(&exe)
        .current_dir(&dir)
        .env("AAC1047_PROJECT", &dir)
        .env("AAC1047_PACKAGE", "app")
        .env("AAC1047_INVENTORY", "main")
        .env("AAC1047_TYPED", "1")
        .env("AAC1047_HIR", "mir")
        .env("AAC1047_OUTPUT", &report_path)
        .env("AAC1055_ABC", &abc_path)
        .env("AAC1047_STEPS", "8000000")
        .env("A2X_RT_BUDGET", "536870912")
        .output()
        .map_err(|e| format!("run Gen1 compile entry: {e}"))?;
    let speech = format!(
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    if run.status.code() != Some(0) || speech.contains("trap:") {
        let _ = std::fs::remove_dir_all(&dir);
        return Err(format!(
            "Gen1 compile entry exited {:?}: {}",
            run.status.code(),
            speech.trim()
        ));
    }
    let report = std::fs::read_to_string(&report_path)
        .map_err(|e| format!("read Gen1 report ({speech}): {e}"))?;
    let abc = std::fs::read(&abc_path).unwrap_or_default();
    let _ = std::fs::remove_dir_all(&dir);
    Ok(Gen1Outcome {
        report,
        abc,
        manifest_first_line,
    })
}

fn execute_loaded(loaded: &ace_av_core::abc_verify::LoadedModule) -> Result<i32, String> {
    let limits = ExecLimits {
        max_steps: 200_000_000,
        wall: std::time::Duration::from_secs(30),
        ..ExecLimits::default()
    };
    let (out, _) =
        ace_av_core::av::execute_entry(loaded, &limits, &ace_av_core::CancelFlag::default(), &[]);
    match out {
        ExecOutcome::Success {
            value: Value::I32(v),
            ..
        } => Ok(v),
        other => Err(format!("unexpected ABC execution outcome: {other:?}")),
    }
}

pub(crate) fn execute_abc_bytes(abc: &[u8]) -> Result<i32, String> {
    let decoded = ace_av_core::decode_abc(abc).map_err(|e| format!("decode ABC: {e:?}"))?;
    let owner = decoded.module.owner.clone();
    let owner = ace_av_core::mir::OwnerScope {
        schema: owner
            .schema
            .strip_prefix("auto.abc.")
            .map(|rest| format!("auto.mir.{rest}"))
            .unwrap_or(owner.schema),
        module: owner.module,
    };
    let loaded =
        ace_av_core::verify_abc(decoded, &owner).map_err(|e| format!("verify ABC: {e:?}"))?;
    execute_loaded(&loaded)
}

pub(crate) fn execute_abc_hex(hex: &str) -> Result<i32, String> {
    if hex.len() % 2 != 0 {
        return Err("odd ABC hex length".into());
    }
    let bytes: Vec<u8> = (0..hex.len() / 2)
        .map(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).map_err(|e| e.to_string()))
        .collect::<Result<_, _>>()?;
    execute_abc_bytes(&bytes)
}
