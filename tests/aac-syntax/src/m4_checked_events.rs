//! PLAN-1430: the checked event driver as a native ACE (Gen1) executable.
//!
//! `m4_checked_events_driver.at` plus the generated `aac` catalog read and
//! the shared AACE semantic modules are compiled by the Gen0 frontend,
//! transpiled by A2R and built by rustc into one native executable
//! (`prepare-m4-checked-events`). The fixed-group runner prepares it with
//! the `aac1430-driver` tool, whose warm step writes the executable and its
//! manifest beside the prepare binary and binds that directory as
//! `AAC1430_NATIVE_DIR`. Tests admit the executable by fingerprint, so a
//! driver built from any other source state is refused.
//!
//! The run phase never compiles the compiler: one test hands the driver a
//! project directory and replays its report.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Instant;

pub const CHECKED_EVENTS_DRIVER: &str = include_str!("../m4_checked_events_driver.at");
pub const CHECKED_EVENTS_DRIVER_EXE: &str = "aac1430-driver";
pub const CHECKED_EVENTS_MANIFEST: &str = "checked-events.manifest";
pub const CHECKED_EVENTS_NATIVE_DIR: &str = "AAC1430_NATIVE_DIR";

const PREPARE_SOURCE: &str = include_str!("bin/prepare-m4-checked-events.rs");

/// The driver closure: the pinned generated `aac` bundle (catalog and
/// semantic frontend), the lane-neutral catalog/position modules, the shared
/// AACE semantic modules through the base MIR/ABC encoder, and the driver.
pub fn checked_events_modules() -> Result<Vec<(String, String)>, String> {
    let files = crate::m4_profiles::fixture_profile_files("aac")
        .map_err(|e| format!("aac fixture: {e}"))?;
    let (_bundle, mut modules) = crate::m4_profiles::assemble_profile_files("aac", &files)
        .map_err(|e| format!("aac assemble: {e}"))?;
    modules.push(("paged_file.at".into(), crate::PAGED_FILE_SOURCE.to_string()));
    modules.push((
        "source_catalog.at".into(),
        include_str!("../../../aac/source/source_catalog.at").into(),
    ));
    modules.push((
        "source_position.at".into(),
        include_str!("../../../aac/source/source_position.at").into(),
    ));
    for (name, source) in [
        (
            "atom_data.at",
            include_str!("../../../aac/support/atom_data.at").to_string(),
        ),
        (
            "core_index.at",
            include_str!("../../../aac/support/core_index.at").into(),
        ),
        (
            "digest.at",
            include_str!("../../../aac/support/digest.at").into(),
        ),
        (
            "declarations.at",
            include_str!("../../../aac/semantics/declarations.at").into(),
        ),
        (
            "binding.at",
            include_str!("../../../aac/semantics/binding.at").into(),
        ),
        (
            "choices.at",
            include_str!("../../../aac/semantics/choices.at").into(),
        ),
        (
            "float_literal.at",
            include_str!("../../../aac/semantics/float_literal.at").into(),
        ),
        (
            "foreign_contract.at",
            include_str!("../../../aac/semantics/foreign_contract.at").into(),
        ),
        (
            "foreign_json.at",
            include_str!("../../../aac/semantics/foreign_json.at").into(),
        ),
        (
            "initializers.at",
            include_str!("../../../aac/semantics/initializers.at").into(),
        ),
        (
            "nominal_layout.at",
            include_str!("../../../aac/semantics/nominal_layout.at").into(),
        ),
        (
            "numeric_literal.at",
            include_str!("../../../aac/semantics/numeric_literal.at").into(),
        ),
        (
            "patterns.at",
            include_str!("../../../aac/semantics/patterns.at").into(),
        ),
        (
            "specs.at",
            include_str!("../../../aac/semantics/specs.at").into(),
        ),
        (
            "typecheck.at",
            include_str!("../../../aac/semantics/typecheck.at").into(),
        ),
        (
            "types.at",
            include_str!("../../../aac/semantics/types.at").into(),
        ),
        (
            "domains.at",
            include_str!("../../../aac/semantics/domains/domains.at").into(),
        ),
        (
            "checked_event.at",
            include_str!("../../../aac/hir/checked_event.at").into(),
        ),
        (
            "core_atom_bound.at",
            include_str!("../../../aac/hir/core_atom_bound.at").into(),
        ),
        (
            "core_globals.at",
            include_str!("../../../aac/hir/core_globals.at").into(),
        ),
        (
            "core_hir.at",
            include_str!("../../../aac/hir/core_hir.at").into(),
        ),
        (
            "core_ops.at",
            include_str!("../../../aac/hir/core_ops.at").into(),
        ),
        (
            "core_records.at",
            include_str!("../../../aac/hir/core_records.at").into(),
        ),
        (
            "base_abc.at",
            include_str!("../../../aac/mir/base_abc.at").into(),
        ),
        (
            "base_ir.at",
            include_str!("../../../aac/mir/base_ir.at").into(),
        ),
        (
            "lower_base.at",
            include_str!("../../../aac/mir/lower_base.at").into(),
        ),
        (
            "verify_base.at",
            include_str!("../../../aac/mir/verify_base.at").into(),
        ),
    ] {
        modules.push((name.to_string(), source));
    }
    modules.push((
        "platform_data.at".into(),
        crate::platform_signatures_source(),
    ));
    modules.push(("hir_schema_data.at".into(), crate::hir_schema_source()));
    modules.push(("main.at".into(), CHECKED_EVENTS_DRIVER.to_string()));
    Ok(modules)
}

fn fingerprint_part(hash: &mut blake3::Hasher, value: &[u8]) {
    hash.update(&(value.len() as u64).to_le_bytes());
    hash.update(value);
}

/// Identity of everything the executable is built from: the closure, the
/// assembled standard library, the host platform tag, the prepare tool and
/// the locked dependency set.
pub fn checked_events_fingerprint() -> Result<blake3::Hash, String> {
    use ace_core::source::packages::{stdlib_assembled_files, stdlib_sys_files};

    let mut hash = blake3::Hasher::new();
    for (name, source) in checked_events_modules()? {
        fingerprint_part(&mut hash, name.as_bytes());
        fingerprint_part(&mut hash, source.as_bytes());
    }
    for (name, source) in stdlib_assembled_files()
        .into_iter()
        .chain(stdlib_sys_files())
    {
        fingerprint_part(&mut hash, name.as_bytes());
        fingerprint_part(&mut hash, source.as_bytes());
    }
    let platform_tag = if cfg!(all(
        target_os = "linux",
        target_arch = "aarch64",
        target_env = "gnu"
    )) {
        "linux-aarch64/a2r/dev/stack-16777216/v1"
    } else {
        "windows-x64/a2r/dev/stack-16777216/v1"
    };
    for source in [
        platform_tag,
        PREPARE_SOURCE,
        include_str!("../../../Cargo.lock"),
    ] {
        fingerprint_part(&mut hash, source.as_bytes());
    }
    Ok(hash.finalize())
}

/// The manifest the prepare tool writes beside the executable.
pub fn checked_events_manifest(executable: &[u8]) -> Result<String, String> {
    Ok(format!(
        "{}\n{}\n",
        checked_events_fingerprint()?.to_hex(),
        blake3::hash(executable).to_hex()
    ))
}

static ADMITTED: OnceLock<Result<PathBuf, String>> = OnceLock::new();

/// The prepared driver executable: `AAC1430_NATIVE_DIR` must name the
/// directory the `aac1430-driver` tool prepared, its manifest must state
/// the fingerprint of the current sources and the executable must hash to
/// the manifest's second line.
pub fn checked_events_driver() -> Result<PathBuf, String> {
    ADMITTED
        .get_or_init(|| {
            let root = std::env::var_os(CHECKED_EVENTS_NATIVE_DIR)
                .map(PathBuf::from)
                .ok_or_else(|| {
                    format!(
                        "prepare the checked event driver (cargo t ace-aac-frontend, or \
                         prepare-m4-checked-events warm) and set {CHECKED_EVENTS_NATIVE_DIR}"
                    )
                })?;
            if !root.is_absolute() {
                return Err(format!("{CHECKED_EVENTS_NATIVE_DIR} must be absolute"));
            }
            let text = std::fs::read_to_string(root.join(CHECKED_EVENTS_MANIFEST))
                .map_err(|err| format!("read the checked event driver manifest: {err}"))?;
            let mut fields = text.lines();
            let expected = checked_events_fingerprint()?.to_hex();
            if fields.next() != Some(expected.as_str()) {
                return Err("the prepared checked event driver is stale".into());
            }
            let exe = root.join(CHECKED_EVENTS_DRIVER_EXE);
            let bytes = std::fs::read(&exe)
                .map_err(|err| format!("read the checked event driver: {err}"))?;
            if fields.next() != Some(blake3::hash(&bytes).to_hex().as_str()) {
                return Err("the checked event driver digest differs from its preparation".into());
            }
            Ok(exe)
        })
        .as_deref()
        .map(Path::to_path_buf)
        .map_err(Clone::clone)
}

/// Run the prepared driver over one project directory and return its report
/// with the wall seconds of the run.
pub fn run_checked_events_driver(
    dir: &Path,
    inventory: &str,
    probes: &str,
) -> Result<(String, f64), String> {
    let exe = checked_events_driver()?;
    let report_path = crate::scratch("m4-1430-report").join("report.txt");
    let started = Instant::now();
    let run = std::process::Command::new(exe)
        .env("A2X_RT_BUDGET", "536870912")
        .env("AAC1430_DIR", dir)
        .env("AAC1430_INVENTORY", inventory)
        .env("AAC1430_PROBES", probes)
        .env("AAC1430_OUT", &report_path)
        .output()
        .map_err(|err| format!("run the checked event driver: {err}"))?;
    let elapsed = started.elapsed().as_secs_f64();
    // The native wrapper reports a trap on its output and still exits 0.
    let speech = format!(
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    if run.status.code() != Some(0) || speech.contains("trap:") {
        return Err(format!(
            "checked event driver exit {:?}: {}",
            run.status.code(),
            speech.trim()
        ));
    }
    let report = std::fs::read_to_string(&report_path)
        .map_err(|err| format!("read the checked event report ({speech}): {err}"))?;
    Ok((report, elapsed))
}
