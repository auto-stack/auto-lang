//! PLAN-1475 (M6 B3): Minimal standalone Rust host consumer depending ONLY on
//! neutral `auto-host-runtime` (zero `ace-core`, zero `auto-lang-ace-host`,
//! zero `ace-av`, zero test crates).
//!
//! Demonstrates how downstream hosts (LSP, AGE, Component, PLAN-1478, UI-294/
//! 295/296) consume the shared `M5PS/1` persistent session client, opaque
//! handles (`SessionHandle`, `PendingCheck`, `ResultHold`), read-only identity
//! and invalidation signal, last-owner release, and `M4PC/1` single-shot
//! parity check.
//!
//! Usage:
//! ```bash
//! M5PS_TOOL=... M5PS_FRONTEND=... M4PC_TOOL=... M4PC_FRONTEND=... \
//!   cargo run --offline --locked -p auto-host-runtime --example m6_session_consumer
//! ```

use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use auto_host_runtime::service_diagnostic::{PublishIntent, ServiceTerminalKind};
use auto_host_runtime::service_session::{
    CheckOutcome, M4pcClient, PreparedM4pcFrontend, PreparedM5psFrontend, ReleaseOutcome,
    ServiceSessionClient, ServiceSessionConfig, SessionProjectSnapshot, SessionSourceFile,
    CONFIG_ORDINARY,
};

const MAIN_GOOD: &str = "use ws.util.hello\nfn main() int { return hello() }\n";
const UTIL_BAD: &str = "pub fn hello() int { return nosuch }\n";
const UTIL_GOOD: &str = "pub fn hello() int { return 1 }\n";

fn env_path(key: &str) -> Result<PathBuf, String> {
    let val = std::env::var(key).map_err(|_| format!("PREPARATION MISSING: `{key}` is unset"))?;
    if val.is_empty() {
        return Err(format!("PREPARATION MISSING: `{key}` is empty"));
    }
    Ok(PathBuf::from(val))
}

fn scratch_dir(tag: &str) -> Result<PathBuf, String> {
    let root = std::env::var_os("AUTO_PLAN_ARTIFACTS")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = root.join(format!("m6-consumer-{tag}-{}-{stamp}", std::process::id()));
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("create scratch `{}`: {e}", dir.display()))?;
    Ok(dir)
}

fn run_minimal_consumer() -> Result<(), String> {
    let m5ps_tool = env_path("M5PS_TOOL")?;
    let m5ps_fe_dir = env_path("M5PS_FRONTEND")?;
    let m4pc_tool = env_path("M4PC_TOOL")?;
    let m4pc_fe_dir = env_path("M4PC_FRONTEND")?;

    let m5ps_fe =
        PreparedM5psFrontend::load(&m5ps_fe_dir, CONFIG_ORDINARY).map_err(|e| e.to_string())?;
    let m4pc_fe =
        PreparedM4pcFrontend::load(&m4pc_fe_dir, CONFIG_ORDINARY).map_err(|e| e.to_string())?;

    let scratch = scratch_dir("cli")?;
    let snaps = scratch.join("snaps");
    std::fs::create_dir_all(&snaps).map_err(|e| e.to_string())?;

    let cfg = ServiceSessionConfig::new(&m5ps_tool, m5ps_fe, &snaps).map_err(|e| e.to_string())?;
    let mut client = ServiceSessionClient::spawn(cfg).map_err(|e| e.to_string())?;
    let conn_id = client.identity();
    let inv = client.invalidation();
    if !inv.is_valid() {
        return Err("fresh connection invalidation signal must be valid".into());
    }

    let mut session = client
        .open_session("neutral-consumer")
        .map_err(|e| e.to_string())?;

    // 1. Bad check: compare persistent M5PS/1 vs single-shot M4PC/1.
    let bad_snap = SessionProjectSnapshot::new(
        "neutral-bad-1",
        "ws",
        "main.at",
        CONFIG_ORDINARY,
        vec![
            SessionSourceFile::new("main.at", 1, 1, MAIN_GOOD),
            SessionSourceFile::new("util.at", 1, 1, UTIL_BAD),
        ],
    );
    let m4_bad = M4pcClient::check_once(
        &m4pc_tool,
        &m4pc_fe,
        &snaps,
        &bad_snap,
        Duration::from_secs(10),
    )
    .map_err(|e| e.to_string())?;
    let m5_bad = match client
        .check(&mut session, &bad_snap)
        .map_err(|e| e.to_string())?
    {
        CheckOutcome::Published(p) => p,
        CheckOutcome::Refused(r) => return Err(format!("expected published bad diag, got {r:?}")),
    };
    let m4_proj = m4_bad
        .projection
        .as_ref()
        .ok_or_else(|| "M4PC/1 missing projection".to_string())?;
    if m4_proj.located.len() != 1 || m5_bad.per_file_diags["util.at"].len() != 1 {
        return Err("M4PC/1 vs M5PS/1 diag count mismatch".into());
    }
    let u16_range = m5_bad.per_file_diags["util.at"][0].utf16;
    if (
        u16_range.start.line,
        u16_range.start.col,
        u16_range.end.line,
        u16_range.end.col,
    ) != (0, 28, 0, 34)
    {
        return Err(format!("unexpected UTF-16 range: {u16_range:?}"));
    }

    // 2. Hold bad diagnostic with two local owners, then repair and clear.
    let hold_a = client.hold(&session).map_err(|e| e.to_string())?;
    let hold_b = hold_a.clone();

    let good_snap = SessionProjectSnapshot::new(
        "neutral-good-2",
        "ws",
        "main.at",
        CONFIG_ORDINARY,
        vec![
            SessionSourceFile::new("main.at", 1, 1, MAIN_GOOD),
            SessionSourceFile::new("util.at", 2, 1, UTIL_GOOD),
        ],
    );
    let m5_good = match client
        .check(&mut session, &good_snap)
        .map_err(|e| e.to_string())?
    {
        CheckOutcome::Published(p) => p,
        CheckOutcome::Refused(r) => return Err(format!("expected clean clear, got {r:?}")),
    };
    if m5_good.envelope.terminal != ServiceTerminalKind::Success
        || m5_good.envelope.publish_intent != PublishIntent::PublishCleanClear
        || !session.publication().visible["util.at"].is_empty()
    {
        return Err("repair did not atomically clear util.at".into());
    }

    // 3. Close session, still read historical hold, then last-owner release.
    client
        .close_session(&mut session)
        .map_err(|e| e.to_string())?;
    let hist = client.read_hold(&hold_a).map_err(|e| e.to_string())?;
    if hist.diagnostics.len() != 1 || hist.diagnostics[0].slice.as_deref() != Some("nosuch") {
        return Err("historical hold read after close did not preserve diagnostic".into());
    }
    match hold_a.release().map_err(|e| e.to_string())? {
        ReleaseOutcome::LocalOwnerReleased {
            remaining_local_owners: 1,
        } => {}
        other => return Err(format!("expected LocalOwnerReleased(1), got {other:?}")),
    }
    match hold_b.release().map_err(|e| e.to_string())? {
        ReleaseOutcome::RemoteReleased { .. } => {}
        other => return Err(format!("expected RemoteReleased, got {other:?}")),
    }

    let final_stats = client.stats().map_err(|e| e.to_string())?;
    if !final_stats.is_zero_resources() {
        return Err(format!("non-zero final stats: {final_stats:?}"));
    }
    let report = client.shutdown();
    let _ = std::fs::remove_dir_all(&scratch);
    if report.exit_code != Some(0) || inv.is_valid() {
        return Err(format!("unexpected shutdown state: {report:?}"));
    }
    println!(
        "m6_session_consumer: ok conn_gen={} impl={} ops={} checks={} sent={}B recv={}B confirmed_releases={} confirmed_closes={}",
        conn_id.connection_gen,
        conn_id.impl_choice,
        report.remote_ops_sent,
        report.remote_checks_executed,
        report.bytes_sent,
        report.bytes_received,
        report.confirmed_remote_releases,
        report.confirmed_remote_closes,
    );
    Ok(())
}

fn main() {
    if let Err(err) = run_minimal_consumer() {
        eprintln!("m6_session_consumer: {err}");
        std::process::exit(3);
    }
}
