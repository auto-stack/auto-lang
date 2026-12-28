//! Multi-object link driver (contract-decision §8/§10): assembles the
//! standard rust-lld input for a closure (per-function COFFs + `ac_start`
//! wrapper + trace support library + kernel32), runs it through the LANDED
//! contained executor (`run_deadlined_captured` — suspended start,
//! kill-on-close job, single deadline, capped raw byte capture) and locates
//! tools via the landed `find_rust_lld` / `find_sdk_um_dir`. The old
//! single-object `link_object_staged` is NOT reused or modified — the
//! multi-object staging here follows the same stage/commit failure
//! semantics:
//!
//! - every failure exit (link error, deadline, publish IO failure) reclaims
//!   EXACTLY the staged files this call created (staged objects, tmp exe,
//!   tmp receipt, backup, and response file) and reports blocked reclaims — never swallows
//!   them;
//! - with an existing output present, a failed publish RESTORES the old
//!   exe byte-identically (backup → place → rollback on any failure);
//! - the committed products of a successful call are the exe + the link
//!   receipt; staged object files are reclaimed on success too (the
//!   canonical objects live in the A09' store).

use crate::config::*;
use crate::gen1_trace as detail;
use crate::MnError;
use ace_core::link::{find_rust_lld, find_sdk_um_dir, run_deadlined_captured, CaptureCaps};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

/// One object to link, under a filesystem-safe staged name.
pub struct ObjectInput {
    pub name: String,
    pub bytes: Vec<u8>,
}

/// The outcome of a contained PE run.
pub struct PeRun {
    pub exit_code: Option<i32>,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    pub exe_path: PathBuf,
}

/// Commit a fully linked (and, for requests, already observed) collections
/// candidate. Both previous products survive every failed placement. Backups
/// are ordinary files under the explicitly supplied output directory.
pub(crate) fn publish_collections(candidate: &PeLink, output: &Path) -> Result<PeLink, MnError> {
    let exe_path = output.join("collections.exe");
    let receipt_path = output.join(".mn-collections-link.txt");
    publish_products(candidate, &exe_path, &receipt_path)
}

/// Same-volume transaction for a caller-selected pair of native products.
/// Candidate paths must be fresh files owned by this request.
pub fn publish_products(
    candidate: &PeLink,
    exe_path: &Path,
    receipt_path: &Path,
) -> Result<PeLink, MnError> {
    publish_products_checked(candidate, exe_path, receipt_path, |_| Ok(()))
}
fn publish_products_checked(
    candidate: &PeLink,
    exe_path: &Path,
    receipt_path: &Path,
    mut before_place: impl FnMut(usize) -> std::io::Result<()>,
) -> Result<PeLink, MnError> {
    let destinations = [exe_path, receipt_path];
    let sources = [
        candidate.exe_path.as_path(),
        candidate.receipt_path.as_path(),
    ];
    let backups = [
        candidate.exe_path.with_extension("old-exe"),
        candidate.receipt_path.with_extension("old-receipt"),
    ];
    // Refuse directories/reparse objects rather than treating them as outputs.
    for path in destinations.iter().chain(sources.iter()) {
        match std::fs::symlink_metadata(path) {
            Ok(meta) if !meta.file_type().is_file() => {
                return Err(MnError::Infra(format!(
                    "publish path is not a regular file: {}",
                    path.display()
                )))
            }
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                return Err(MnError::Infra(format!("publish metadata: {e}")))
            }
            _ => {}
        }
    }
    let mut saved = [false; 2];
    let mut placed = [false; 2];
    let commit = (|| {
        for i in 0..2 {
            if destinations[i].is_file() {
                std::fs::rename(destinations[i], &backups[i])
                    .map_err(|e| format!("backup {}: {e}", destinations[i].display()))?;
                saved[i] = true;
            }
        }
        for i in 0..2 {
            before_place(i).map_err(|e| format!("place product {i}: {e}"))?;
            std::fs::rename(sources[i], destinations[i])
                .map_err(|e| format!("place {}: {e}", destinations[i].display()))?;
            placed[i] = true;
        }
        Ok::<_, String>(())
    })();
    if let Err(error) = commit {
        let mut failures = vec![];
        for i in (0..2).rev() {
            if placed[i] {
                if let Err(e) = std::fs::remove_file(destinations[i]) {
                    failures.push(format!(
                        "remove candidate {}: {e}",
                        destinations[i].display()
                    ));
                }
            }
            if saved[i] {
                if let Err(e) = std::fs::rename(&backups[i], destinations[i]) {
                    failures.push(format!("backup survives at {}: {e}", backups[i].display()));
                }
            }
        }
        return Err(MnError::Infra(format!(
            "collections publish: {error}; rollback: {}",
            if failures.is_empty() {
                "complete".into()
            } else {
                failures.join("; ")
            }
        )));
    }
    for i in 0..2 {
        if saved[i] {
            if let Some(error) = reclaim(&backups[i]) {
                eprintln!("collections committed; backup retained: {error}");
            }
        }
    }
    Ok(PeLink {
        exe_path: exe_path.to_path_buf(),
        receipt_path: receipt_path.to_path_buf(),
    })
}

#[cfg(test)]
mod collections_publication_tests {
    use super::*;
    #[test]
    fn failed_second_placement_restores_both_previous_products() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/plans/attachments/889")
            .join(format!(
                "publish-rollback-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
        std::fs::create_dir_all(&root).unwrap();
        for had_previous in [false, true] {
            let output = root.join(if had_previous { "old" } else { "first" });
            std::fs::create_dir(&output).unwrap();
            let exe = output.join("output.exe");
            let receipt = output.join("output.txt");
            if had_previous {
                std::fs::write(&exe, b"old PE").unwrap();
                std::fs::write(&receipt, b"old receipt").unwrap();
            }
            let candidate = PeLink {
                exe_path: output.join("new.exe"),
                receipt_path: output.join("new.txt"),
            };
            std::fs::write(&candidate.exe_path, b"new PE").unwrap();
            std::fs::write(&candidate.receipt_path, b"new receipt").unwrap();
            let mut actual_second = false;
            let result = publish_products_checked(&candidate, &exe, &receipt, |i| {
                if i == 1 {
                    actual_second = true;
                    assert_eq!(std::fs::read(&exe).unwrap(), b"new PE");
                    Err(std::io::Error::new(
                        std::io::ErrorKind::PermissionDenied,
                        "second placement fault",
                    ))
                } else {
                    Ok(())
                }
            });
            assert!(actual_second && result.is_err());
            if had_previous {
                assert_eq!(std::fs::read(&exe).unwrap(), b"old PE");
                assert_eq!(std::fs::read(&receipt).unwrap(), b"old receipt");
            } else {
                assert!(!exe.exists() && !receipt.exists());
            }
        }
    }
}

fn safe_name(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// The link-stage wall. Frozen at BUILD_BUDGET; the
/// `MN818_TEST_LINK_WALL_MS` seam may only SHORTEN it (deadline-kill
/// counter-controls run in seconds, never weakening the production
/// ceiling). Never set outside tests.
fn link_wall() -> Duration {
    let frozen = BUILD_BUDGET;
    match std::env::var("MN818_TEST_LINK_WALL_MS") {
        Ok(v) => v
            .parse::<u64>()
            .ok()
            .map(|ms| Duration::from_millis(ms))
            .filter(|d| *d < frozen)
            .unwrap_or(frozen),
        Err(_) => frozen,
    }
}

/// Remove one owned staged file; NotFound is success. Returns the blocked
/// report (path + OS error) for the error message — a reclaim failure is
/// real state the caller must see, never swallowed.
fn reclaim(path: &Path) -> Option<String> {
    match std::fs::remove_file(path) {
        Ok(()) => None,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => Some(format!("{} ({e})", path.display())),
    }
}

pub(crate) fn blake3_file(path: &Path, site: &str) -> std::io::Result<String> {
    use auto_tool_execution::file_profile::{digest, Algorithm};
    digest(
        path,
        site,
        Algorithm::Blake3,
        blake3::Hasher::new(),
        |state, bytes| {
            state.update(bytes);
        },
        |state| state.finalize().to_hex().to_string(),
    )
}

/// Tool identities for the A10' key axis: the linker binary and the SDK's
/// kernel32 import library are content-bound (blake3, hex), the SDK um
/// dir by its version path tag. Keep the legacy (path, len) memo outside
/// the prepared tool lease path.
pub fn file_identity(p: &Path) -> Result<String, MnError> {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<HashMap<(PathBuf, u64), String>>> = OnceLock::new();
    if auto_tool_execution::file_profile::lease_candidate(p) {
        return blake3_file(p, module_path!())
            .map_err(|e| MnError::Infra(format!("tool read {}: {e}", p.display())));
    }
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let meta = std::fs::metadata(p)
        .map_err(|e| MnError::Infra(format!("tool identity {}: {e}", p.display())))?;
    let key = (p.to_path_buf(), meta.len());
    if let Some(h) = cache.lock().unwrap().get(&key) {
        return Ok(h.clone());
    }
    let h = blake3_file(p, module_path!())
        .map_err(|e| MnError::Infra(format!("tool read {}: {e}", p.display())))?;
    cache.lock().unwrap().insert(key, h.clone());
    Ok(h)
}

/// Link identities: (lld sha, sdk tag, kernel32 sha). Tool DISCOVERY
/// (rustc sysroot / registry walks — subprocess-priced) is memoized per
/// process for the non-override path; env overrides are re-read on every
/// call (test seams), and content binding still goes through
/// `file_identity`, which re-hashes on any (path, len) change.
pub fn link_identities() -> Result<(String, String, String), MnError> {
    let (lld, sdk) = located_tools()?;
    let lld_sha = file_identity(&lld)?;
    let kernel32 = sdk.join("kernel32.lib");
    let k32_sha = file_identity(&kernel32)?;
    // The um dir's parent carries the SDK version (e.g. Lib/10.0.26100.0).
    let sdk_tag = sdk
        .parent()
        .and_then(|p| p.file_name())
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| sdk.display().to_string());
    Ok((lld_sha, sdk_tag, k32_sha))
}

/// New profiles bind current bytes even after same-length replacements.
/// Only an immutable, handle-verified test tool may reuse a previous digest.
pub fn collections_link_identities() -> Result<(String, String, String), MnError> {
    let (lld, sdk) = located_tools()?;
    let lld_hash = crate::collections_runtime::file_hash(&lld)?;
    let kernel_hash = crate::collections_runtime::file_hash(&sdk.join("kernel32.lib"))?;
    let sdk_tag = sdk
        .parent()
        .and_then(|p| p.file_name())
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| sdk.display().to_string());
    Ok((lld_hash, sdk_tag, kernel_hash))
}

/// Optional cross-process DISK memo for tool DISCOVERY (path hints only —
/// content binding still goes through `file_identity`, which re-hashes per
/// process). Set by short-lived worker processes that share a store root;
/// env overrides always win and are re-read per call.
static TOOL_DISK_MEMO: std::sync::Mutex<Option<std::path::PathBuf>> = std::sync::Mutex::new(None);

pub fn set_tool_disk_memo(path: std::path::PathBuf) {
    *TOOL_DISK_MEMO.lock().unwrap() = Some(path);
}

fn read_tool_disk_memo() -> Option<(std::path::PathBuf, std::path::PathBuf)> {
    let guard = TOOL_DISK_MEMO.lock().unwrap();
    let path = guard.as_ref()?;
    let text = std::fs::read_to_string(path).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    let lld = std::path::PathBuf::from(v.get("lld")?.as_str()?);
    let sdk = std::path::PathBuf::from(v.get("sdk_um")?.as_str()?);
    if lld.is_file() && sdk.join("kernel32.lib").is_file() {
        Some((lld, sdk))
    } else {
        None
    }
}

fn write_tool_disk_memo(lld: &std::path::Path, sdk: &std::path::Path) {
    let guard = TOOL_DISK_MEMO.lock().unwrap();
    if let Some(path) = guard.as_ref() {
        let v = serde_json::json!({
            "lld": lld.display().to_string(),
            "sdk_um": sdk.display().to_string(),
        });
        let _ = std::fs::write(path, v.to_string());
    }
}

/// Resolve (rust-lld, SDK um dir): env overrides per call (the
/// sleeping-linker/timeout seams stay injectable), then the disk memo,
/// then the process-memoized default discovery (which seeds the disk memo
/// for the next short-lived process).
fn located_tools() -> Result<(std::path::PathBuf, std::path::PathBuf), MnError> {
    fn memoized_default() -> Result<(std::path::PathBuf, std::path::PathBuf), MnError> {
        use std::sync::OnceLock;
        static MEMO: OnceLock<Result<(std::path::PathBuf, std::path::PathBuf), String>> =
            OnceLock::new();
        MEMO.get_or_init(|| {
            let lld = find_rust_lld().map_err(|d| d.message.clone())?;
            let sdk = find_sdk_um_dir().map_err(|d| d.message.clone())?;
            Ok((lld, sdk))
        })
        .clone()
        .map_err(MnError::Infra)
    }
    let env_lld = std::env::var("AC741_RUST_LLD")
        .ok()
        .filter(|p| std::path::Path::new(p).is_file())
        .map(std::path::PathBuf::from);
    let env_sdk = std::env::var("AC741_SDK_UM_LIB")
        .ok()
        .filter(|d| std::path::Path::new(d).join("kernel32.lib").is_file())
        .map(std::path::PathBuf::from);
    if let (Some(lld), Some(sdk)) = (&env_lld, &env_sdk) {
        return Ok((lld.clone(), sdk.clone()));
    }
    let discovered = match read_tool_disk_memo() {
        Some(pair) => pair,
        None => {
            let pair = memoized_default()?;
            write_tool_disk_memo(&pair.0, &pair.1);
            pair
        }
    };
    Ok((
        env_lld.unwrap_or(discovered.0),
        env_sdk.unwrap_or(discovered.1),
    ))
}

pub fn link_and_run(
    objects: &[ObjectInput],
    entry_wrapper: &[u8],
    entry_symbol: &str,
    workdir: &Path,
    support_libs: &[PathBuf],
    link_receipt_extra: &str,
) -> Result<PeRun, MnError> {
    let linked = link_only(
        objects,
        entry_wrapper,
        entry_symbol,
        workdir,
        support_libs,
        link_receipt_extra,
    )?;
    run_pe(
        &linked.exe_path,
        RUN_BUDGET,
        CaptureCaps {
            stdout_max: STREAM_CAP,
            stderr_max: STREAM_CAP,
        },
    )
}

/// The committed products of a successful [`link_only`] call: the published
/// exe and the link receipt next to it. Staged inputs are already
/// reclaimed — these are the only files this call leaves behind.
pub struct PeLink {
    pub exe_path: PathBuf,
    pub receipt_path: PathBuf,
}

#[cfg(windows)]
fn windows_link_needs_response(command: &Command) -> bool {
    use std::os::windows::ffi::OsStrExt;

    // Quoting can at most double the UTF-16 length of each argument.
    // Keep space for the executable and terminating NUL in CreateProcessW.
    let quote_bound = |arg: &std::ffi::OsStr| arg.encode_wide().count().saturating_mul(2) + 3;
    let bound = command
        .get_args()
        .map(quote_bound)
        .fold(quote_bound(command.get_program()), usize::saturating_add);
    bound >= 32_767
}

#[cfg(windows)]
fn quote_coff_response_arg(argument: &str, out: &mut String) {
    out.push('"');
    let mut slashes = 0;
    for ch in argument.chars() {
        if ch == '\\' {
            slashes += 1;
            continue;
        }
        let escaped = if ch == '"' { slashes * 2 + 1 } else { slashes };
        out.extend(std::iter::repeat_n('\\', escaped));
        out.push(ch);
        slashes = 0;
    }
    out.extend(std::iter::repeat_n('\\', slashes * 2));
    out.push_str("\"\n");
}

#[cfg(windows)]
fn coff_response_arguments(command: &Command) -> std::io::Result<String> {
    let mut body = String::new();
    // Keep the dispatcher arguments (`-flavor link`) on the command line.
    for arg in command.get_args().skip(2) {
        let arg = arg.to_str().ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "link argument is not Unicode",
            )
        })?;
        quote_coff_response_arg(arg, &mut body);
    }
    Ok(body)
}

#[cfg(all(test, windows))]
mod coff_response_tests {
    use super::*;

    #[test]
    fn encodes_windows_arguments_for_an_overlong_coff_link() {
        let mut command = Command::new("rust-lld");
        command.args(["-flavor", "link", r"/out:D:\组合 产物\test.exe"]);
        assert!(!windows_link_needs_response(&command));
        assert_eq!(
            coff_response_arguments(&command).unwrap(),
            "\"/out:D:\\组合 产物\\test.exe\"\n",
        );
        command.arg("embedded\"quote").arg("ends in\\");
        command.args(std::iter::repeat_n(r"D:\组合 产物\object.o", 2_000));
        assert!(windows_link_needs_response(&command));
        let response = coff_response_arguments(&command).unwrap();
        let mut lines = response.lines();
        assert_eq!(lines.next(), Some(r#""/out:D:\组合 产物\test.exe""#));
        assert_eq!(lines.next(), Some(r#""embedded\"quote""#));
        assert_eq!(lines.next(), Some(r#""ends in\\""#));
        assert!(lines.all(|line| line == r#""D:\组合 产物\object.o""#));
        assert_eq!(response.lines().count(), 2_003);
    }
}

/// Link WITHOUT running (PLAN-871 T-04): the same stage/commit/rollback
/// discipline as [`link_and_run`], stopping after the receipt is published.
/// Consumers that must stay in charge of execution (the ac-case worker's
/// budgeted/capped run leg, the `ac-native build` CLI) use this; a run
/// failure therefore can never look like a build failure.
pub fn link_only(
    objects: &[ObjectInput],
    entry_wrapper: &[u8],
    entry_symbol: &str,
    workdir: &Path,
    support_libs: &[PathBuf],
    link_receipt_extra: &str,
) -> Result<PeLink, MnError> {
    link_only_with_net(
        objects,
        entry_wrapper,
        entry_symbol,
        workdir,
        support_libs,
        link_receipt_extra,
        false,
    )
}

/// PLAN-1180 T-02 (D-1147-04 ruling (a)): `ws2_32.lib` is passed to `rust-lld`
/// ONLY when `link_ws2_32` is true (an explicitly authorized, net-reachable
/// ordinary AC build). Default and file-only builds never link `ws2_32.lib`.
pub fn link_only_with_net(
    objects: &[ObjectInput],
    entry_wrapper: &[u8],
    entry_symbol: &str,
    workdir: &Path,
    support_libs: &[PathBuf],
    link_receipt_extra: &str,
    link_ws2_32: bool,
) -> Result<PeLink, MnError> {
    link_only_impl(
        objects,
        entry_wrapper,
        entry_symbol,
        workdir,
        support_libs,
        link_receipt_extra,
        link_ws2_32,
        None,
    )
}

/// PE stack for compiler images only. Gen2 and the recovered HIR checker
/// have deep call chains on Win64. The ordinary application default is unchanged.
pub const COMPILER_STACK_RESERVE: u64 = 32 * 1024 * 1024;

/// [`link_only`] with an explicit `/stack:<reserve>` (bytes) on the link line.
pub fn link_only_with_stack(
    objects: &[ObjectInput],
    entry_wrapper: &[u8],
    entry_symbol: &str,
    workdir: &Path,
    support_libs: &[PathBuf],
    link_receipt_extra: &str,
    stack_reserve: u64,
) -> Result<PeLink, MnError> {
    link_only_impl(
        objects,
        entry_wrapper,
        entry_symbol,
        workdir,
        support_libs,
        &format!("{link_receipt_extra}stack-reserve-bytes: {stack_reserve}"),
        false,
        Some(stack_reserve),
    )
}

fn link_only_impl(
    objects: &[ObjectInput],
    entry_wrapper: &[u8],
    entry_symbol: &str,
    workdir: &Path,
    support_libs: &[PathBuf],
    link_receipt_extra: &str,
    link_ws2_32: bool,
    stack_reserve: Option<u64>,
) -> Result<PeLink, MnError> {
    let total: usize = objects.iter().map(|o| o.bytes.len()).sum::<usize>() + entry_wrapper.len();
    if total > MAX_LINK_INPUT_BYTES {
        return Err(MnError::Resource(
            "link-input",
            format!("link inputs total {total} bytes, above the frozen cap"),
        ));
    }
    std::fs::create_dir_all(workdir)
        .map_err(|e| MnError::Infra(format!("create {}: {e}", workdir.display())))?;
    let tag = std::process::id();
    // ---- stage: owned files of THIS call ------------------------------
    // Content-stable reuse (PLAN-818 T-11/R1): an object file whose staged
    // bytes are already on disk (same length AND content hash) is NOT
    // rewritten — warm incremental rounds only restage the units that
    // changed plus the wrapper. Cold paths stage everything (no files
    // exist yet); the byte comparison is exact, not a heuristic.
    let mut owned: Vec<PathBuf> = Vec::new();
    // A runtime (support) library link also carries the tiny CRT/EH stub
    // so rust-lld can resolve the no_std runtime libs' std-object metadata
    // symbols (`_fltused`, `__CxxFrameHandler3`) without any CRT DLL —
    // the PE keeps its frozen kernel32-only import set (freeze §5).
    let stub: Option<Vec<u8>> = if support_libs.is_empty() {
        None
    } else {
        Some(crate::emit::emit_crt_stub_coff()?)
    };
    let stub_path: Option<PathBuf> = match stub {
        Some(bytes) => {
            let p = workdir.join(format!("mn8-crt-stub-{tag}.obj"));
            let unchanged = std::fs::metadata(&p)
                .map(|m| m.len() == bytes.len() as u64)
                .unwrap_or(false)
                && std::fs::read(&p).map(|prev| prev == bytes).unwrap_or(false);
            if !unchanged {
                std::fs::write(&p, &bytes)
                    .map_err(|e| MnError::Infra(format!("stage stub {}: {e}", p.display())))?;
            }
            owned.push(p.clone());
            Some(p)
        }
        None => None,
    };
    let mut stage: Vec<PathBuf> = Vec::with_capacity(objects.len() + 2);
    stage.push(workdir.join(format!("{:02}-{}.obj", 0, safe_name("mn8-ac-start"))));
    let wrapper_path = stage[0].clone();
    let unchanged = std::fs::metadata(&wrapper_path)
        .map(|m| m.len() == entry_wrapper.len() as u64)
        .unwrap_or(false)
        && std::fs::read(&wrapper_path)
            .map(|prev| prev == entry_wrapper)
            .unwrap_or(false);
    if !unchanged {
        std::fs::write(&wrapper_path, entry_wrapper).map_err(|e| {
            MnError::Infra(format!("stage wrapper {}: {e}", wrapper_path.display()))
        })?;
    }
    owned.push(wrapper_path.clone());
    for (i, o) in objects.iter().enumerate() {
        let p = workdir.join(format!("{:02}-{}.obj", i + 1, safe_name(&o.name)));
        let unchanged = std::fs::metadata(&p)
            .map(|m| m.len() == o.bytes.len() as u64)
            .unwrap_or(false)
            && std::fs::read(&p)
                .map(|prev| prev == o.bytes)
                .unwrap_or(false);
        if !unchanged {
            std::fs::write(&p, &o.bytes)
                .map_err(|e| MnError::Infra(format!("stage {}: {e}", p.display())))?;
        }
        owned.push(p.clone());
        stage.push(p);
    }
    if let Some(p) = stub_path {
        stage.push(p);
    }
    // Reclaim every owned staged file; return the composed failure with
    // the blocked-reclaim report appended.
    let fail = |mut err: MnError, mut owned: Vec<PathBuf>| -> MnError {
        let mut blocked = Vec::new();
        for p in owned.drain(..) {
            if let Some(b) = reclaim(&p) {
                blocked.push(b);
            }
        }
        if !blocked.is_empty() {
            let msg = format!(
                "{}; staged files NOT reclaimed (release the blocking handles, then remove): {}",
                err.message(),
                blocked.join(", ")
            );
            err = match err {
                MnError::Infra(_) => MnError::Infra(msg),
                other => other,
            };
        }
        err
    };

    let (lld, sdk) = located_tools()?;
    let tmp_exe = workdir.join(format!(".tmp-mn8-exe-{tag}"));
    owned.push(tmp_exe.clone());
    let tmp_receipt = workdir.join(format!(".tmp-mn8-link-{tag}.txt"));
    owned.push(tmp_receipt.clone());
    let exe_path = workdir.join(format!("mn8-out-{tag}.exe"));
    let receipt_path = workdir.join(".mn-link.txt");
    let backup = workdir.join(format!(".tmp-mn8-old-{tag}.exe"));

    let mut cmd = Command::new(&lld);
    cmd.args(["-flavor", "link", "/nologo"]);
    cmd.arg(format!("/entry:{entry_symbol}"));
    cmd.arg("/subsystem:console");
    cmd.arg(format!("/out:{}", tmp_exe.display()));
    if let Some(bytes) = stack_reserve {
        // A bootstrap fixed point compares the raw PE, including its COFF timestamp.
        cmd.arg("/timestamp:0").arg(format!("/stack:{bytes}"));
    }
    for obj in &stage {
        cmd.arg(obj.display().to_string());
    }
    cmd.arg(format!("/libpath:{}", sdk.display()));
    cmd.arg("kernel32.lib");
    // PLAN-1065: the sys973 entropy entry (BCryptGenRandom) resolves from
    // bcrypt.lib — the only extra system import lib; unreferenced links
    // pull in no bcrypt.dll import.
    cmd.arg("bcrypt.lib");
    // PLAN-1180 T-02: ws2_32.lib is admitted ONLY on authorized net builds.
    if link_ws2_32 {
        cmd.arg("ws2_32.lib");
    }
    // PLAN-870: the link line carries every support library (the trace
    // lib, the text runtime lib) in the given order.
    for lib in support_libs {
        cmd.arg(lib.display().to_string());
    }
    #[cfg(windows)]
    if windows_link_needs_response(&cmd) {
        use std::io::Write;

        let body = match coff_response_arguments(&cmd) {
            Ok(body) => body,
            Err(e) => {
                return Err(fail(
                    MnError::Infra(format!("encode COFF response: {e}")),
                    owned,
                ))
            }
        };
        let response = workdir.join(format!(".tmp-mn8-args-{tag}.rsp"));
        let mut file = match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&response)
        {
            Ok(file) => file,
            Err(e) => {
                return Err(fail(
                    MnError::Infra(format!("stage COFF response: {e}")),
                    owned,
                ))
            }
        };
        owned.push(response.clone());
        let written = file.write_all(body.as_bytes());
        drop(file);
        if let Err(e) = written {
            return Err(fail(
                MnError::Infra(format!("write COFF response: {e}")),
                owned,
            ));
        }
        let mut indirect = std::ffi::OsString::from("@");
        indirect.push(response);
        cmd = Command::new(&lld);
        cmd.args(["-flavor", "link"]).arg(indirect);
    }
    let linked = match run_deadlined_captured(
        &mut cmd,
        link_wall(),
        CaptureCaps {
            stdout_max: STREAM_CAP,
            stderr_max: STREAM_CAP,
        },
    ) {
        Ok(r) => r,
        // Deadline/containment/spawn: the tree is already killed and
        // reaped by the executor; reclaim staging, report.
        Err(e) => return Err(fail(MnError::Infra(format!("rust-lld: {e:?}")), owned)),
    };
    if linked.exit_code != Some(0) {
        return Err(fail(
            MnError::Infra(format!(
                "rust-lld exit {:?}: {}",
                linked.exit_code,
                String::from_utf8_lossy(&linked.stderr).trim()
            )),
            owned,
        ));
    }

    // ---- publish: stage receipt → backup old → place → drop backup -----
    let receipt = format!(
        "PLAN-818 link receipt\nlinker: {}\nentry: {}\nobjs: {}\n{}\n",
        lld.display(),
        entry_symbol,
        stage.len(),
        link_receipt_extra,
    );
    if let Err(e) = std::fs::write(&tmp_receipt, receipt) {
        return Err(fail(MnError::Infra(format!("stage receipt: {e}")), owned));
    }
    // A final path occupied by a DIRECTORY is user property: never backed
    // up, never deleted — the place step fails on it (MoveFileEx cannot
    // replace a directory) and the failure exit reports it.
    let had_old = exe_path.is_file();
    if had_old {
        if let Err(e) = std::fs::rename(&exe_path, &backup) {
            return Err(fail(
                MnError::Infra(format!("backup old output: {e}")),
                owned,
            ));
        }
        owned.push(backup.clone());
    }
    // Place the new exe; on failure restore the old one byte-identically.
    if let Err(e) = std::fs::rename(&tmp_exe, &exe_path) {
        let mut restore_note = String::new();
        if had_old {
            match std::fs::rename(&backup, &exe_path) {
                Ok(()) => {
                    owned.retain(|p| p != &backup);
                }
                Err(re) => {
                    restore_note = format!(
                        "; old output backup survives at {} ({re})",
                        backup.display()
                    )
                }
            }
        }
        return Err(fail(
            MnError::Infra(format!("publish staged exe: {e}{restore_note}")),
            owned,
        ));
    }
    owned.retain(|p| p != &tmp_exe);
    // Place the receipt; on failure roll the exe back to the old output.
    if let Err(e) = std::fs::rename(&tmp_receipt, &receipt_path) {
        // Roll the just-placed exe back to the backup (or remove it when
        // there was no old output) so the previous artifacts survive.
        let rollback_note = if had_old {
            let _ = std::fs::rename(&backup, &exe_path);
            owned.retain(|p| p != &backup);
            "; old output restored"
        } else {
            let _ = std::fs::remove_file(&exe_path);
            "; new output removed (no previous output)"
        };
        return Err(fail(
            MnError::Infra(format!("publish receipt: {e}{rollback_note}")),
            owned,
        ));
    }
    owned.retain(|p| p != &tmp_receipt);
    if had_old {
        // Committed: drop the backup.
        if let Some(b) = reclaim(&backup) {
            // The commit is complete; a blocked backup removal is reported
            // but does not un-publish a correct output.
            eprintln!("mn8 link: backup not reclaimed after commit: {b}");
        }
        owned.retain(|p| p != &backup);
    }
    // Success: staged objects were inputs, not products — reclaim them.
    for p in &owned {
        if let Some(blocked) = reclaim(p) {
            eprintln!("mn8 link: staged input not reclaimed after commit: {blocked}");
        }
    }
    owned.clear();

    Ok(PeLink {
        exe_path,
        receipt_path,
    })
}

/// PLAN-1097 T-02: link a loadable PE module (`/DLL`) from staged COFF
/// objects and export exactly the listed symbols.
///
/// Differences from [`link_only`], all deliberate: no `/entry` (the module
/// has no process entry), no entry wrapper, no receipt — the product's
/// identity travels in the module receipt the caller writes. `/NOENTRY`
/// keeps `DllMain`-less linkage legal, and the export list is explicit so
/// the host resolves exactly the entries the receipt names. Imports stay
/// the frozen set (kernel32 + bcrypt); a support library adds @feat.00 /
/// EH metadata through the CRT stub, exactly as the exe lane does.
pub fn link_dll(
    objects: &[ObjectInput],
    exports: &[String],
    out_path: &Path,
    workdir: &Path,
    support_libs: &[PathBuf],
) -> Result<PathBuf, MnError> {
    let total: usize = objects.iter().map(|o| o.bytes.len()).sum::<usize>();
    if total > MAX_LINK_INPUT_BYTES {
        return Err(MnError::Resource(
            "link-input",
            format!("link inputs total {total} bytes, above the frozen cap"),
        ));
    }
    if exports.is_empty() {
        return Err(MnError::Unsupported(
            "module-exports",
            "a loadable module needs at least one exported entry".into(),
        ));
    }
    std::fs::create_dir_all(workdir)
        .map_err(|e| MnError::Infra(format!("create {}: {e}", workdir.display())))?;
    let tag = std::process::id();
    let mut owned: Vec<PathBuf> = Vec::new();
    let stub_path = if support_libs.is_empty() {
        None
    } else {
        let bytes = crate::emit::emit_crt_stub_coff()?;
        let p = workdir.join(format!("mn8-mod-stub-{tag}.obj"));
        std::fs::write(&p, &bytes)
            .map_err(|e| MnError::Infra(format!("stage stub {}: {e}", p.display())))?;
        owned.push(p.clone());
        Some(p)
    };
    let mut stage: Vec<PathBuf> = Vec::with_capacity(objects.len() + 1);
    for (i, o) in objects.iter().enumerate() {
        let p = workdir.join(format!("{i:02}-{tag}-{}.obj", safe_name(&o.name)));
        std::fs::write(&p, &o.bytes)
            .map_err(|e| MnError::Infra(format!("stage {}: {e}", p.display())))?;
        owned.push(p.clone());
        stage.push(p);
    }
    if let Some(p) = stub_path {
        stage.push(p);
    }

    let (lld, sdk) = located_tools()?;
    let tmp_dll = workdir.join(format!(".tmp-mn8-mod-{tag}.dll"));
    owned.push(tmp_dll.clone());

    let mut cmd = Command::new(&lld);
    cmd.args(["-flavor", "link", "/nologo"]);
    // `/noimplib`: a host reaches the module through `GetProcAddress`
    // against the receipt, never through an import library, and the default
    // `/implib` would drop a `.lib` beside the published module.
    cmd.args(["/dll", "/noentry", "/noimplib"]);
    cmd.arg(format!("/out:{}", tmp_dll.display()));
    for obj in &stage {
        cmd.arg(obj.display().to_string());
    }
    cmd.arg(format!("/libpath:{}", sdk.display()));
    cmd.arg("kernel32.lib");
    cmd.arg("bcrypt.lib");
    for lib in support_libs {
        cmd.arg(lib.display().to_string());
    }
    for symbol in exports {
        cmd.arg(format!("/export:{symbol}"));
    }

    // A too-long command line goes through a response file, exactly as
    // `link_only` does (Windows-only helpers, same guard as there).
    #[cfg(windows)]
    let mut cmd = cmd;
    #[cfg(windows)]
    if windows_link_needs_response(&cmd) {
        let body = coff_response_arguments(&cmd)
            .map_err(|e| MnError::Infra(format!("encode link response file: {e}")))?;
        let indirect = workdir.join(format!(".tmp-mn8-mod-{tag}.rsp"));
        std::fs::write(&indirect, body)
            .map_err(|e| MnError::Infra(format!("write link response file: {e}")))?;
        owned.push(indirect.clone());
        let mut indirect_cmd = Command::new(&lld);
        indirect_cmd
            .args(["-flavor", "link"])
            .arg(format!("@{}", indirect.display()));
        cmd = indirect_cmd;
    }
    let output = cmd
        .output()
        .map_err(|e| MnError::Infra(format!("run rust-lld: {e}")));
    let output = output?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        for p in owned.drain(..) {
            let _ = reclaim(&p);
        }
        return Err(MnError::Infra(format!(
            "module link failed ({}): {}",
            output.status,
            stderr.trim()
        )));
    }
    if let Some(parent) = out_path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| MnError::Infra(format!("create {}: {e}", parent.display())))?;
    }
    // Publish atomically: the module either exists complete or not at all.
    std::fs::rename(&tmp_dll, out_path)
        .map_err(|e| MnError::Infra(format!("publish {}: {e}", out_path.display())))?;
    if let Some(pos) = owned.iter().position(|p| p == &tmp_dll) {
        owned.remove(pos);
    }
    for p in owned.drain(..) {
        let _ = reclaim(&p);
    }
    Ok(out_path.to_path_buf())
}

/// Contained run of an already-published PE (PLAN-871 T-04): single
/// deadline, kill-on-close job, capped raw capture — the ONLY way this
/// crate executes a product binary. A crash/timeout is INFRA, never a
/// language trap, and the published evidence from the link stays put.
pub fn run_pe(exe_path: &Path, budget: Duration, caps: CaptureCaps) -> Result<PeRun, MnError> {
    let mut run_cmd = Command::new(exe_path);
    let run = match run_deadlined_captured(&mut run_cmd, budget, caps) {
        Ok(r) => r,
        // A native crash/timeout is INFRA, never a language trap.
        Err(e) => return Err(MnError::Infra(format!("run {}: {e:?}", exe_path.display()))),
    };
    Ok(PeRun {
        exit_code: run.exit_code,
        stdout: run.stdout,
        stderr: run.stderr,
        exe_path: exe_path.to_path_buf(),
    })
}

// ---- PLAN-1040: the Linux ELF link lane ---------------------------------

/// The committed products of a successful `link_elf` call (same shape
/// and publish/rollback discipline as `PeLink`, ELF flavor).
#[derive(Debug)]
pub struct ElfLink {
    pub exe_path: PathBuf,
    pub receipt_path: PathBuf,
    /// Captured before publishing. Never trust a mutable adjacent receipt at launch.
    arm_digest: Option<blake3::Hash>,
}

impl ElfLink {
    /// Link-time identity for an admitted AArch64 executable.
    pub fn arm_digest(&self) -> Option<blake3::Hash> {
        self.arm_digest
    }
}

fn check_elf_input_budget(objects: &[ObjectInput], entry_wrapper: &[u8]) -> Result<(), MnError> {
    let total: usize = objects.iter().map(|o| o.bytes.len()).sum::<usize>() + entry_wrapper.len();
    if total > MAX_LINK_INPUT_BYTES {
        return Err(MnError::Resource(
            "link-input",
            format!("link inputs total {total} bytes, above the frozen cap"),
        ));
    }
    Ok(())
}

/// Freestanding door. Keep the no-runtime invariant for scalar probes.
pub fn link_aarch64_elf(
    objects: &[ObjectInput],
    wrapper: &[u8],
    workdir: &Path,
) -> Result<ElfLink, MnError> {
    link_arm(objects, wrapper, workdir, ArmRuntime::None)
}

/// Checked Spark AArch64 static ELF link for hosted collections products
/// (PLAN-1497 Gen2/Gen3 Boot and Compiler images). Links with `-static`,
/// `--gc-sections`, and `--build-id=none` against the admitted collections
/// runtime archive and audits the final ELF64 AArch64 image before publish.
pub fn link_aarch64_hosted_elf(
    objects: &[ObjectInput],
    wrapper: &[u8],
    workdir: &Path,
    runtime_archive: &Path,
    output: &Path,
) -> Result<ElfLink, MnError> {
    link_arm(
        objects,
        wrapper,
        workdir,
        ArmRuntime::Language {
            archive: runtime_archive,
            output,
            extra_libs: &[],
            allow_multiple_definition: false,
        },
    )
}

/// Checked Spark AArch64 ELF link with optional runtime archive (e.g. text runtime)
/// and explicit foreign static provider archives. All archives are verified for
/// ELF64 AArch64 relocatable members before staging or linking.
pub fn link_aarch64_elf_with_foreign(
    objects: &[ObjectInput],
    wrapper: &[u8],
    workdir: &Path,
    runtime_archive: Option<&Path>,
    extra_libs: &[PathBuf],
) -> Result<ElfLink, MnError> {
    link_arm(
        objects,
        wrapper,
        workdir,
        ArmRuntime::Foreign {
            archive: runtime_archive,
            extra_libs,
        },
    )
}

pub(crate) enum ArmRuntime<'a> {
    None,
    Console,
    Language {
        archive: &'a Path,
        output: &'a Path,
        extra_libs: &'a [PathBuf],
        allow_multiple_definition: bool,
    },
    Foreign {
        archive: Option<&'a Path>,
        extra_libs: &'a [PathBuf],
    },
}

fn is_arm_runtime_import(name: &str) -> bool {
    name.starts_with("ac_rt_")
        || name.starts_with("mn_coll_")
        || name.starts_with("mn_sched_")
        || name.starts_with("ace_async_port_")
        || name.starts_with("ace_foreign_")
}

fn is_reserved_runtime_export(name: &str) -> bool {
    name.starts_with("ac_rt_")
        || name.starts_with("mn_coll_")
        || name.starts_with("mn_sched_")
        || name.starts_with("ace_async_port_")
        || name.starts_with("ace_foreign_cstr_")
}

fn is_forbidden_zero_crt_runtime_import(name: &str) -> bool {
    name.starts_with("pthread_") || matches!(name, "clock_gettime" | "__libc_start_main" | "dlopen")
}

struct ArchiveMemberSyms {
    defs: Vec<String>,
    undefs: Vec<String>,
}

fn reachable_member_indices(
    members: &[ArchiveMemberSyms],
    initial_undefs: &std::collections::BTreeSet<String>,
    follow_mangled_rust: bool,
) -> Vec<usize> {
    let mut needed = initial_undefs.clone();
    let mut picked = vec![false; members.len()];
    let mut changed = true;
    while changed {
        changed = false;
        for (idx, m) in members.iter().enumerate() {
            if picked[idx] {
                continue;
            }
            if m.defs.iter().any(|d| needed.contains(d)) {
                picked[idx] = true;
                changed = true;
                for u in &m.undefs {
                    if follow_mangled_rust || (!u.starts_with("_RN") && !u.starts_with("_ZN")) {
                        needed.insert(u.clone());
                    }
                }
            }
        }
    }
    picked
        .into_iter()
        .enumerate()
        .filter_map(|(i, p)| p.then_some(i))
        .collect()
}

pub(crate) fn link_arm(
    objects: &[ObjectInput],
    wrapper: &[u8],
    workdir: &Path,
    runtime: ArmRuntime<'_>,
) -> Result<ElfLink, MnError> {
    use cranelift_object::object::{File, Object, ObjectSymbol};
    let mut imports = std::collections::BTreeSet::<String>::new();
    let mut object_defs = std::collections::BTreeSet::<String>::new();
    let mut object_undefs = std::collections::BTreeSet::<String>::new();
    let target = crate::mn_target::TargetDesc::LINUX_AARCH64;
    target.require_linux_door()?;
    check_elf_input_budget(objects, wrapper)?;
    let mut details = String::new();

    for (name, bytes) in std::iter::once(("ac_start", wrapper)).chain(
        objects
            .iter()
            .map(|o| (o.name.as_str(), o.bytes.as_slice())),
    ) {
        let _admit = detail::stage("object_admit");
        detail::count("link_inputs", 1);
        detail::count("link_input_bytes", bytes.len());
        ace_av::elf_admission::check_elf_unit(bytes, target.elf_machine(), None)
            .map_err(|e| MnError::Admit("elf", format!("input {name}: {e}")))?;
        // MIR instructions can acquire runtime imports in lowering
        // (e.g. text equality, async completion ports, foreign failure exit,
        // and implicit ownership cleanup). Actual undefined symbols are
        // authoritative for this gate.
        let file = File::parse(bytes).map_err(|e| MnError::Admit("elf", e.to_string()))?;
        for sym in file.symbols() {
            let sym_name = sym
                .name()
                .map_err(|e| MnError::Admit("elf", e.to_string()))?;
            if sym.is_definition() && sym.is_global() && !sym_name.is_empty() {
                object_defs.insert(sym_name.to_owned());
            } else if sym.is_undefined() && !sym_name.is_empty() {
                object_undefs.insert(sym_name.to_owned());
                if is_arm_runtime_import(sym_name) {
                    imports.insert(sym_name.to_owned());
                }
            }
        }
        details.push_str(&format!("input {name:?} blake3={}\n", blake3::hash(bytes)));
    }
    for def in &object_defs {
        object_undefs.remove(def);
    }

    // Resolve implicit text operations too. Check and stage the same bytes so
    // replacing a prepared archive cannot change what the linker consumes.
    let missing = |name: &str| {
        MnError::Unsupported(
            "target-runtime",
            format!("{}: no admitted definition of {name}", target.triple()),
        )
    };
    let (path, output, extra_paths, allow_multiple_definition) = match runtime {
        ArmRuntime::Language {
            archive,
            output: dest,
            extra_libs,
            allow_multiple_definition,
        } => (
            Some(archive.to_owned()),
            Some(dest),
            extra_libs,
            allow_multiple_definition,
        ),
        ArmRuntime::Foreign {
            archive,
            extra_libs,
        } => (archive.map(Path::to_owned), None, extra_libs, true),
        ArmRuntime::Console if !imports.is_empty() => {
            if let Some(name) = imports.iter().find(|name| !name.starts_with("ac_rt_")) {
                return Err(missing(name));
            }
            let path = std::env::var_os("ACE_LINUX_TEXT_OBJECT")
                .map(PathBuf::from)
                .filter(|p| p.is_absolute() && p.is_file())
                .ok_or_else(|| {
                    MnError::Infra(format!(
                        "PREPARATION_REQUIRED: ACE_LINUX_TEXT_OBJECT for {} imports {imports:?}",
                        target.triple()
                    ))
                })?;
            (Some(path), None, &[][..], false)
        }
        _ => (None, None, &[][..], false),
    };
    let mut total = objects.iter().map(|o| o.bytes.len()).sum::<usize>() + wrapper.len();
    let archive = if let Some(path) = path {
        let _archive = detail::stage("runtime_admit");
        target.require(crate::mn_target::TargetStage::Runtime)?;
        let bytes = std::fs::read(&path)
            .map_err(|e| MnError::Infra(format!("runtime {}: {e}", path.display())))?;
        detail::count("runtime_bytes", bytes.len());
        total = total.saturating_add(bytes.len());
        if total > MAX_LINK_INPUT_BYTES {
            return Err(MnError::Resource(
                "link-input",
                format!("ARM link including runtime: {total} bytes above cap"),
            ));
        }
        let mut runtime_members = Vec::new();
        let mut runtime_all_defs = std::collections::BTreeSet::<String>::new();
        target.check_runtime_members(&path, &bytes, |body| {
            // ar members are only two-byte aligned. object reads native ELF64 words.
            let aligned = body.to_vec();
            let member = File::parse(aligned.as_slice())
                .map_err(|e| MnError::Admit("elf", format!("runtime member: {e}")))?;
            if member.kind() != cranelift_object::object::ObjectKind::Relocatable
                || !member.is_64()
                || !member.is_little_endian()
            {
                return Err(MnError::Admit(
                    "elf",
                    "expected ELF64 LE runtime object".into(),
                ));
            }
            let mut defs = Vec::new();
            let mut undefs = Vec::new();
            for sym in member.symbols() {
                let Ok(name) = sym.name() else {
                    continue;
                };
                if name.is_empty() {
                    continue;
                }
                if sym.is_definition() && sym.is_global() {
                    runtime_all_defs.insert(name.to_owned());
                    defs.push(name.to_owned());
                    if sym.kind() == cranelift_object::object::SymbolKind::Text {
                        imports.remove(name);
                    }
                } else if sym.is_undefined() {
                    undefs.push(name.to_owned());
                }
            }
            runtime_members.push(ArchiveMemberSyms { defs, undefs });
            Ok(())
        })?;
        for idx in reachable_member_indices(&runtime_members, &object_undefs, true) {
            for sym in &runtime_members[idx].undefs {
                if !runtime_all_defs.contains(sym) && is_forbidden_zero_crt_runtime_import(sym) {
                    return Err(MnError::Unsupported(
                        "target-runtime",
                        format!(
                            "{}: runtime archive {} requires forbidden libc/pthread symbol `{sym}` in zero-CRT static link",
                            target.triple(),
                            path.display()
                        ),
                    ));
                }
            }
        }
        details.push_str(&format!("runtime blake3={}\n", blake3::hash(&bytes)));
        Some(bytes)
    } else {
        None
    };
    let mut extra_archives = Vec::with_capacity(extra_paths.len());
    for extra_path in extra_paths {
        target.require(crate::mn_target::TargetStage::Runtime)?;
        let bytes = std::fs::read(extra_path)
            .map_err(|e| MnError::Infra(format!("extra archive {}: {e}", extra_path.display())))?;
        total = total.saturating_add(bytes.len());
        if total > MAX_LINK_INPUT_BYTES {
            return Err(MnError::Resource(
                "link-input",
                format!("ARM link including extra archive: {total} bytes above cap"),
            ));
        }
        let mut extra_members = Vec::new();
        let mut extra_all_defs = std::collections::BTreeSet::<String>::new();
        target.check_runtime_members(extra_path, &bytes, |body| {
            let aligned = body.to_vec();
            let member = File::parse(aligned.as_slice())
                .map_err(|e| MnError::Admit("elf", format!("extra archive member: {e}")))?;
            if member.kind() != cranelift_object::object::ObjectKind::Relocatable
                || !member.is_64()
                || !member.is_little_endian()
            {
                return Err(MnError::Admit(
                    "elf",
                    "expected ELF64 LE extra archive object".into(),
                ));
            }
            let mut defs = Vec::new();
            let mut undefs = Vec::new();
            for sym in member.symbols() {
                let Ok(name) = sym.name() else {
                    continue;
                };
                if name.is_empty() {
                    continue;
                }
                if sym.is_definition() && sym.is_global() {
                    if is_reserved_runtime_export(name) {
                        return Err(MnError::Unsupported(
                            "target-runtime",
                            format!(
                                "{}: external archive {} defines reserved runtime symbol `{name}`; refusing runtime impersonation",
                                target.triple(),
                                extra_path.display()
                            ),
                        ));
                    }
                    extra_all_defs.insert(name.to_owned());
                    defs.push(name.to_owned());
                } else if sym.is_undefined() {
                    undefs.push(name.to_owned());
                }
            }
            extra_members.push(ArchiveMemberSyms { defs, undefs });
            Ok(())
        })?;
        for idx in reachable_member_indices(&extra_members, &object_undefs, false) {
            for sym in &extra_members[idx].undefs {
                if !extra_all_defs.contains(sym) && sym.starts_with("pthread_") {
                    return Err(MnError::Unsupported(
                        "target-runtime",
                        format!(
                            "{}: static provider archive {} requires pthread symbol `{sym}`, which is unsupported in zero-CRT static ELFs",
                            target.triple(),
                            extra_path.display()
                        ),
                    ));
                }
            }
        }
        details.push_str(&format!("extra blake3={}\n", blake3::hash(&bytes)));
        extra_archives.push(bytes);
    }
    if let Some(name) = imports.first() {
        return Err(missing(name));
    }

    // A new private staging area prevents a failed or concurrent attempt
    // from reusing another round's files. Do not delete a surviving backup.
    std::fs::create_dir_all(workdir).map_err(|e| MnError::Infra(format!("ELF directory: {e}")))?;
    let stage = workdir.join(format!(".arm-link-{}", std::process::id()));
    std::fs::create_dir(&stage)
        .map_err(|e| MnError::Infra(format!("ELF stage {}: {e}", stage.display())))?;
    let mut libs = Vec::new();
    let result = (|| {
        if let Some(bytes) = archive {
            let _runtime = detail::stage("runtime_write");
            let p = stage.join("runtime.a");
            std::fs::write(&p, bytes).map_err(|e| MnError::Infra(format!("stage runtime: {e}")))?;
            libs.push(p);
        }
        for (idx, bytes) in extra_archives.into_iter().enumerate() {
            let p = stage.join(format!("extra-{idx}.a"));
            std::fs::write(&p, bytes)
                .map_err(|e| MnError::Infra(format!("stage extra archive: {e}")))?;
            libs.push(p);
        }
        link_elf_inner(
            objects,
            wrapper,
            LINUX_START_TRAMPOLINE,
            &stage,
            &libs,
            if output.is_some() {
                "plan1404-linux-language"
            } else if !extra_paths.is_empty() {
                "plan1472-linux-foreign"
            } else {
                "plan1391-linux-console"
            },
            allow_multiple_definition,
            Some((target, workdir, &details, output)),
        )
    })();
    // A remaining archive also fails the non-recursive stage cleanup below.
    for path in libs {
        let _ = std::fs::remove_file(path);
    }
    if let Err(e) = std::fs::remove_dir(&stage) {
        let status = result
            .err()
            .map_or_else(|| "published".into(), |err| err.message());
        return Err(MnError::Infra(format!(
            "{status}; ELF cleanup {}: {e}",
            stage.display()
        )));
    }
    result
}

/// Link ELF64 objects into a static, interpreter-free Linux executable
/// with the SAME stage/commit/rollback discipline as `link_only`:
/// content-stable object staging, backup of the previous output,
/// byte-identical rollback on any publish failure, staged-input
/// reclamation on every failure path. The linker is the same rust-lld
/// binary (identity-hashed into receipts) driven in its GNU-ld flavor —
/// no SDK, no import libraries, no CRT startup files.
pub fn link_elf(
    objects: &[ObjectInput],
    entry_wrapper: &[u8],
    entry_symbol: &str,
    workdir: &Path,
    link_receipt_extra: &str,
) -> Result<ElfLink, MnError> {
    link_elf_with_libs(
        objects,
        entry_wrapper,
        entry_symbol,
        workdir,
        &[],
        link_receipt_extra,
    )
}

/// PLAN-1041: the ELF link with support libraries (the musl text runtime
/// staticlib for `ac_rt_char_at` & friends when the console lane carries
/// real text ops).
pub fn link_elf_with_libs(
    objects: &[ObjectInput],
    entry_wrapper: &[u8],
    entry_symbol: &str,
    workdir: &Path,
    support_libs: &[PathBuf],
    link_receipt_extra: &str,
) -> Result<ElfLink, MnError> {
    link_elf_with_libs_opts(
        objects,
        entry_wrapper,
        entry_symbol,
        workdir,
        support_libs,
        link_receipt_extra,
        false,
    )
}

/// `link_elf_with_libs` with optional `--allow-multiple-definition` for linking
/// `std` Rust foreign staticlibs alongside the freestanding `no_std` text runtime.
pub fn link_elf_with_libs_opts(
    objects: &[ObjectInput],
    entry_wrapper: &[u8],
    entry_symbol: &str,
    workdir: &Path,
    support_libs: &[PathBuf],
    link_receipt_extra: &str,
    allow_multiple_definition: bool,
) -> Result<ElfLink, MnError> {
    link_elf_inner(
        objects,
        entry_wrapper,
        entry_symbol,
        workdir,
        support_libs,
        link_receipt_extra,
        allow_multiple_definition,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
fn link_elf_inner(
    objects: &[ObjectInput],
    entry_wrapper: &[u8],
    entry_symbol: &str,
    workdir: &Path,
    support_libs: &[PathBuf],
    link_receipt_extra: &str,
    allow_multiple_definition: bool,
    checked: Option<(crate::mn_target::TargetDesc, &Path, &str, Option<&Path>)>,
) -> Result<ElfLink, MnError> {
    let mut details = String::new();
    if let Some((_, _, inputs, _)) = checked {
        details = inputs.to_owned();
    } else {
        check_elf_input_budget(objects, entry_wrapper)?;
    }
    std::fs::create_dir_all(workdir)
        .map_err(|e| MnError::Infra(format!("create {}: {e}", workdir.display())))?;
    let tag = std::process::id();
    let mut owned: Vec<PathBuf> = Vec::new();
    let fail = |mut err: MnError, mut owned: Vec<PathBuf>| -> MnError {
        let mut blocked = Vec::new();
        for p in owned.drain(..) {
            if let Some(b) = reclaim(&p) {
                blocked.push(b);
            }
        }
        if !blocked.is_empty() {
            let msg = format!(
                "{}; staged files NOT reclaimed (release the blocking handles, then remove): {}",
                err.message(),
                blocked.join(", ")
            );
            err = match err {
                MnError::Infra(_) => MnError::Infra(msg),
                other => other,
            };
        }
        err
    };

    let first = if checked.is_some() {
        "ac_start"
    } else {
        "mn-linux-support"
    };
    let stage = std::iter::once((first.to_string(), entry_wrapper))
        .chain(objects.iter().map(|o| (o.name.clone(), o.bytes.as_slice())))
        .enumerate()
        .map(|(i, (name, bytes))| {
            let p = workdir.join(format!("{:02}-{}.o", i, safe_name(&name)));
            owned.push(p.clone());
            let unchanged = std::fs::metadata(&p)
                .map(|m| m.len() == bytes.len() as u64)
                .unwrap_or(false)
                && std::fs::read(&p).map(|prev| prev == bytes).unwrap_or(false);
            if !unchanged {
                let _write = detail::stage("object_write");
                std::fs::write(&p, bytes)
                    .map_err(|e| MnError::Infra(format!("stage {}: {e}", p.display())))?;
                detail::count("object_writes", 1);
                detail::count("object_write_bytes", bytes.len());
            }
            Ok(p)
        })
        .collect::<Result<Vec<_>, MnError>>();
    let stage = match stage {
        Ok(stage) => stage,
        Err(err) => return Err(fail(err, owned)),
    };
    // Native Linux uses the admitted GNU-style linker directly. A Windows
    // cross-link uses the rust-lld driver without probing the Windows SDK.
    let (lld, generic_driver) = match std::env::var_os("ACE_LINUX_ELF_LINKER") {
        Some(path) => (PathBuf::from(path), false),
        None if cfg!(target_os = "linux") => {
            return Err(fail(
                MnError::Infra("PREPARATION_REQUIRED: ACE_LINUX_ELF_LINKER is unset".into()),
                owned,
            ));
        }
        None => match find_rust_lld() {
            Ok(path) => (path, true),
            Err(error) => return Err(fail(MnError::Infra(error.message), owned)),
        },
    };
    if !lld.is_absolute() || !lld.is_file() {
        return Err(fail(
            MnError::Infra(format!(
                "missing or nonabsolute ELF linker: {}",
                lld.display()
            )),
            owned,
        ));
    }
    let tmp_exe = workdir.join(format!(".tmp-mn8-elf-{tag}"));
    owned.push(tmp_exe.clone());
    let tmp_receipt = workdir.join(format!(".tmp-mn8-elf-link-{tag}.txt"));
    owned.push(tmp_receipt.clone());
    let output = checked.map_or(workdir, |(_, path, ..)| path);
    let exe_path = if let Some((_, _, _, Some(dest))) = checked {
        if let Some(parent) = dest.parent() {
            if let Err(e) = std::fs::create_dir_all(parent) {
                return Err(fail(MnError::Infra(format!("ELF destination: {e}")), owned));
            }
        }
        if dest.file_name() == Some(std::ffi::OsStr::new(".mn-link.txt")) {
            return Err(fail(
                MnError::Infra("ELF destination conflicts with receipt".into()),
                owned,
            ));
        }
        dest.to_owned()
    } else {
        output.join(format!("mn8-elf-out-{tag}.elf"))
    };
    let receipt_path = output.join(".mn-link.txt");
    let backup = workdir.join(format!(".tmp-mn8-old-elf-{tag}.elf"));

    let mut cmd = Command::new(&lld);
    if generic_driver {
        cmd.args(["-flavor", "ld"]);
    }
    cmd.arg(format!("--entry={entry_symbol}"));
    if checked.is_some() {
        cmd.arg("-static");
        cmd.arg("--build-id=none");
        if !support_libs.is_empty() {
            cmd.arg("--gc-sections");
        }
    }
    if allow_multiple_definition {
        cmd.arg("--allow-multiple-definition");
    }
    cmd.arg("-o").arg(&tmp_exe).args(&stage);
    if support_libs.len() > 1 {
        cmd.arg("--start-group")
            .args(support_libs)
            .arg("--end-group");
    } else {
        cmd.args(support_libs);
    }
    let caps = CaptureCaps {
        stdout_max: STREAM_CAP,
        stderr_max: STREAM_CAP,
    };
    if let Some((target, ..)) = checked {
        details.push_str(&format!(
            "target={} argv={:?}\n",
            target.triple(),
            cmd.get_args().collect::<Vec<_>>()
        ));
        #[cfg(target_os = "linux")]
        {
            let _version = detail::stage("linker_version");
            let version = match crate::linux_exec::run_linux_argv(
                &lld,
                &["--version"],
                link_wall(),
                CaptureCaps {
                    stdout_max: STREAM_CAP,
                    stderr_max: STREAM_CAP,
                },
            ) {
                Ok(run) if run.exit_code == Some(0) => run.stdout,
                Ok(run) => {
                    return Err(fail(
                        MnError::Infra(format!(
                            "ELF linker --version failed: {:?}, signal {:?}",
                            run.exit_code, run.signal
                        )),
                        owned,
                    ))
                }
                Err(err) => return Err(fail(err, owned)),
            };
            details.push_str(&format!(
                "version={}\n",
                String::from_utf8_lossy(&version).trim()
            ));
        }
    }
    let link_timer = detail::stage("linker_execute");
    #[cfg(target_os = "linux")]
    let launched = crate::linux_exec::run_linux_argv(
        &lld,
        &cmd.get_args().collect::<Vec<_>>(),
        link_wall(),
        caps,
    )
    .and_then(|run| match run.signal {
        Some(signal) => Err(MnError::Infra(format!("ELF linker signal {signal}"))),
        None => Ok((run.exit_code, run.stderr)),
    });
    #[cfg(not(target_os = "linux"))]
    let launched = run_deadlined_captured(&mut cmd, link_wall(), caps)
        .map(|run| (run.exit_code, run.stderr))
        .map_err(|error| MnError::Infra(format!("ELF linker: {error:?}")));
    drop(link_timer);
    let (exit, stderr) = match launched {
        Ok(output) => output,
        Err(error) => return Err(fail(error, owned)),
    };
    if exit != Some(0) {
        return Err(fail(
            MnError::Infra(format!(
                "ELF linker exit {exit:?}: {}",
                String::from_utf8_lossy(&stderr).trim()
            )),
            owned,
        ));
    }

    let arm_digest = if let Some((target, ..)) = checked {
        let _audit = detail::stage("elf_audit");
        let bytes = match read_console_image(&tmp_exe) {
            Ok(bytes) => bytes,
            Err(err) => return Err(fail(err, owned)),
        };
        #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
        let page = rustix::param::page_size() as u64;
        #[cfg(not(all(target_os = "linux", target_arch = "aarch64")))]
        let page = 4096; // Cross-link minimum only. Execution rechecks the actual host.
        let entry = match crate::platform_io_linux::audit_elf_for_target(target, &bytes, page) {
            Ok(entry) => entry,
            Err(err) => return Err(fail(err, owned)),
        };
        let hash = blake3::hash(&bytes);
        details.push_str(&format!(
            "entry={entry:#x} page={page} image blake3={hash}\n"
        ));
        Some(hash)
    } else {
        None
    };

    // ---- publish: stage receipt -> backup old -> place -> drop backup -----
    let _publish = detail::stage("link_publish");
    let receipt = format!(
        "PLAN-1040 elf link receipt\nlinker: {}\nentry: {}\nobjs: {}\n{}\n{details}",
        lld.display(),
        entry_symbol,
        stage.len(),
        link_receipt_extra,
    );
    if let Err(e) = std::fs::write(&tmp_receipt, receipt) {
        return Err(fail(MnError::Infra(format!("stage receipt: {e}")), owned));
    }
    if checked.is_some() {
        let candidate = PeLink {
            exe_path: tmp_exe,
            receipt_path: tmp_receipt,
        };
        for p in &stage {
            if let Some(msg) = reclaim(p) {
                return Err(fail(
                    MnError::Infra(format!("ELF input cleanup: {msg}")),
                    owned,
                ));
            }
        }
        if let Err(err) = publish_products(&candidate, &exe_path, &receipt_path) {
            return Err(fail(err, owned));
        }
        return Ok(ElfLink {
            exe_path,
            receipt_path,
            arm_digest,
        });
    }
    let had_old = exe_path.is_file();
    if had_old {
        if let Err(e) = std::fs::rename(&exe_path, &backup) {
            return Err(fail(
                MnError::Infra(format!("backup old output: {e}")),
                owned,
            ));
        }
        owned.push(backup.clone());
    }
    if let Err(e) = std::fs::rename(&tmp_exe, &exe_path) {
        let mut restore_note = String::new();
        if had_old {
            match std::fs::rename(&backup, &exe_path) {
                Ok(()) => {
                    owned.retain(|p| p != &backup);
                }
                Err(re) => {
                    restore_note = format!(
                        "; old output backup survives at {} ({re})",
                        backup.display()
                    )
                }
            }
        }
        return Err(fail(
            MnError::Infra(format!("publish staged exe: {e}{restore_note}")),
            owned,
        ));
    }
    owned.retain(|p| p != &tmp_exe);
    if let Err(e) = std::fs::rename(&tmp_receipt, &receipt_path) {
        let rollback_note = if had_old {
            let _ = std::fs::rename(&backup, &exe_path);
            owned.retain(|p| p != &backup);
            "; old output restored"
        } else {
            let _ = std::fs::remove_file(&exe_path);
            "; new output removed (no previous output)"
        };
        return Err(fail(
            MnError::Infra(format!("publish receipt: {e}{rollback_note}")),
            owned,
        ));
    }
    owned.retain(|p| p != &tmp_receipt);
    if had_old {
        if let Some(b) = reclaim(&backup) {
            eprintln!("mn8 elf link: backup not reclaimed after commit: {b}");
        }
        owned.retain(|p| p != &backup);
    }
    for p in &stage {
        let _ = reclaim(p);
    }
    owned.clear();

    Ok(ElfLink {
        arm_digest,
        exe_path,
        receipt_path,
    })
}

/// Reject special files and bound reads of the staged and published product.
pub(crate) fn read_console_image(path: &Path) -> Result<Vec<u8>, MnError> {
    use std::io::Read;
    let io = |e| MnError::Infra(format!("ELF image {}: {e}", path.display()));
    let meta = std::fs::symlink_metadata(path).map_err(io)?;
    if !meta.is_file() {
        return Err(MnError::Admit("elf", "expected a regular file".into()));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if meta.permissions().mode() & 0o100 == 0 {
            return Err(MnError::Admit("elf", "not executable".into()));
        }
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(io)?
        .take(MAX_LINK_INPUT_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(io)?;
    if bytes.len() > MAX_LINK_INPUT_BYTES {
        return Err(MnError::Resource("elf", "oversized ELF image".into()));
    }
    Ok(bytes)
}
