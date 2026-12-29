//! Versioned, atomic source-file transactions for the default editor
//! (auto-jade PLAN-044).  The generated Rust backend reaches these through
//! `native_std::fs::{versioned_read, versioned_write}`.
//!
//! Envelope layout (always four fields, content is the only multi-line one):
//!   status \n version \n note \n content
//!
//! Design:
//! - A version binds file identity (device + inode on Unix), size, mtime and
//!   the SHA-256 of the complete bytes.  Size/mtime alone are never enough.
//! - New files are staged in the target directory with create_new (O_EXCL),
//!   written completely, synced, closed, re-read and then installed with an
//!   atomic no-replace link.  An existing target is never overwritten.
//! - Replacements stage a same-directory temp file, verify it, re-check the
//!   expected version, then atomically swap temp and target (renameat2
//!   RENAME_EXCHANGE on Linux, ReplaceFileW with a backup on Windows).
//!   The swapped-out file is the exact version
//!   that was replaced; it is checked after the swap.  If an external writer
//!   raced us, the swap is rolled back so the external bytes remain the
//!   target, or both files are preserved and the result is marked unknown.
//! - The old target backup is kept when post-swap read-back or directory sync
//!   is unclear, so the caller can retain the draft and a recovery clue.
//! - Platforms without a supported exchange primitive return `unsupported` for replacement;
//!   the app must offer Save As (exclusive create) and must never truncate.
//!
//! Test-only fault injection is read from `AUTO_JADE_SAVE_FAULT` and
//! `AUTO_JADE_SAVE_PAUSE_BEFORE_SWAP_MS` (documented in tests/default-editor/044).

use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions, Permissions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Clone)]
struct Snapshot {
    status: &'static str,
    version: String,
    bytes: Vec<u8>,
    source: Option<String>,
    permissions: Option<Permissions>,
    note: String,
}

fn one_line(s: &str) -> String {
    s.chars()
        .map(|c| if c == '\n' || c == '\r' { ' ' } else { c })
        .collect()
}

fn envelope(status: &str, version: &str, note: &str, content: &str) -> String {
    format!(
        "{}\n{}\n{}\n{}",
        one_line(status),
        one_line(version),
        one_line(note),
        content
    )
}

fn fault() -> String {
    std::env::var("AUTO_JADE_SAVE_FAULT").unwrap_or_default()
}

fn mtime_ns(meta: &fs::Metadata) -> u128 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .unwrap_or(0)
}

fn identity(meta: &fs::Metadata) -> String {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        format!("{:x}:{:x}", meta.dev(), meta.ino())
    }
    #[cfg(not(unix))]
    {
        format!("m{:x}:{:x}", mtime_ns(meta), meta.len())
    }
}

fn digest_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn version_of(meta: &fs::Metadata, bytes: &[u8]) -> String {
    format!(
        "v1-{}-{}-{}-{}",
        identity(meta),
        meta.len(),
        mtime_ns(meta),
        digest_hex(bytes)
    )
}

fn parent_of(path: &Path) -> PathBuf {
    path.parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
        .to_path_buf()
}

fn is_readonly(perms: &Permissions) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        perms.mode() & 0o222 == 0
    }
    #[cfg(not(unix))]
    {
        perms.readonly()
    }
}

fn sync_parent(path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        let dir = File::open(parent_of(path))?;
        dir.sync_all()
    }
    #[cfg(not(unix))]
    {
        // Directory handles cannot be opened/synced with std on Windows.
        // Staged bytes are flushed before installation and verified after it.
        let _ = path;
        Ok(())
    }
}

fn read_snapshot(path: &Path) -> Snapshot {
    let link_meta = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            return Snapshot {
                status: "not-found",
                version: String::new(),
                bytes: Vec::new(),
                source: None,
                permissions: None,
                note: "file does not exist".into(),
            }
        }
        Err(e) => {
            return Snapshot {
                status: "failed",
                version: String::new(),
                bytes: Vec::new(),
                source: None,
                permissions: None,
                note: format!("metadata: {e}"),
            }
        }
    };
    if link_meta.file_type().is_symlink() {
        return Snapshot {
            status: "unsupported",
            version: String::new(),
            bytes: Vec::new(),
            source: None,
            permissions: None,
            note: "symlink target is not supported for versioned save".into(),
        };
    }
    if !link_meta.is_file() {
        return Snapshot {
            status: "unsupported",
            version: String::new(),
            bytes: Vec::new(),
            source: None,
            permissions: None,
            note: "not a regular file".into(),
        };
    }
    let link_id = identity(&link_meta);

    // Retry once if the file changed while it was being read.
    for _ in 0..2 {
        let mut file = match File::open(path) {
            Ok(f) => f,
            Err(e) => {
                return Snapshot {
                    status: "failed",
                    version: String::new(),
                    bytes: Vec::new(),
                    source: None,
                    permissions: None,
                    note: format!("open: {e}"),
                }
            }
        };
        let before = match file.metadata() {
            Ok(m) => m,
            Err(e) => {
                return Snapshot {
                    status: "failed",
                    version: String::new(),
                    bytes: Vec::new(),
                    source: None,
                    permissions: None,
                    note: format!("fstat: {e}"),
                }
            }
        };
        if !before.is_file() || identity(&before) != link_id {
            return Snapshot {
                status: "unsupported",
                version: String::new(),
                bytes: Vec::new(),
                source: None,
                permissions: None,
                note: "path target changed during read".into(),
            };
        }
        let mut bytes = Vec::new();
        if let Err(e) = file.read_to_end(&mut bytes) {
            return Snapshot {
                status: "failed",
                version: String::new(),
                bytes: Vec::new(),
                source: None,
                permissions: None,
                note: format!("read: {e}"),
            };
        }
        let after = match file.metadata() {
            Ok(m) => m,
            Err(e) => {
                return Snapshot {
                    status: "failed",
                    version: String::new(),
                    bytes: Vec::new(),
                    source: None,
                    permissions: None,
                    note: format!("fstat-after: {e}"),
                }
            }
        };
        if before.len() == after.len()
            && mtime_ns(&before) == mtime_ns(&after)
            && identity(&before) == identity(&after)
        {
            let version = version_of(&after, &bytes);
            let perms = Some(after.permissions());
            let source = std::str::from_utf8(&bytes).ok().map(str::to_string);
            if source.is_none() {
                return Snapshot {
                    status: "undecodable",
                    version,
                    bytes,
                    source: None,
                    permissions: perms,
                    note: "file is not UTF-8 text".into(),
                };
            }
            return Snapshot {
                status: "ok",
                version,
                bytes,
                source,
                permissions: perms,
                note: String::new(),
            };
        }
    }
    Snapshot {
        status: "failed",
        version: String::new(),
        bytes: Vec::new(),
        source: None,
        permissions: None,
        note: "file changed while reading".into(),
    }
}

fn temp_path_for(path: &Path) -> PathBuf {
    let parent = parent_of(path);
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("file");
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    parent.join(format!(
        ".{}.jade-save-{}-{}-{}.tmp",
        name,
        std::process::id(),
        now,
        seq
    ))
}

fn create_temp(path: &Path) -> io::Result<(PathBuf, File)> {
    for _ in 0..32 {
        let tmp = temp_path_for(path);
        match OpenOptions::new().write(true).create_new(true).open(&tmp) {
            Ok(f) => return Ok((tmp, f)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "could not allocate a unique temp name",
    ))
}

fn cleanup_temp(path: &Path) {
    let _ = fs::remove_file(path);
}

struct Staged {
    temp: PathBuf,
    version: String,
}

fn stage_temp(
    target: &Path,
    bytes: &[u8],
    perms: Option<&Permissions>,
    fault_name: &str,
) -> Result<Staged, (&'static str, String)> {
    let (tmp, mut file) =
        create_temp(target).map_err(|e| ("create-temp", format!("create temp: {e}")))?;

    if fault_name == "disk-full" {
        let half = bytes.len() / 2;
        let _ = file.write_all(&bytes[..half]);
        drop(file);
        cleanup_temp(&tmp);
        return Err(("write", "disk-full".to_string()));
    }

    if let Err(e) = file.write_all(bytes) {
        drop(file);
        cleanup_temp(&tmp);
        return Err(("write", format!("write: {e}")));
    }

    if fault_name == "sync" {
        let _ = file.sync_all();
        drop(file);
        cleanup_temp(&tmp);
        return Err(("sync", "sync-failed".to_string()));
    }

    if let Err(e) = file.sync_all() {
        drop(file);
        cleanup_temp(&tmp);
        return Err(("sync", format!("sync: {e}")));
    }
    drop(file);

    if let Some(p) = perms {
        if let Err(e) = fs::set_permissions(&tmp, p.clone()) {
            cleanup_temp(&tmp);
            return Err(("attrs", format!("set permissions: {e}")));
        }
    }

    let staged = match fs::read(&tmp) {
        Ok(b) => b,
        Err(e) => {
            cleanup_temp(&tmp);
            return Err(("verify", format!("read temp: {e}")));
        }
    };
    if staged != bytes {
        cleanup_temp(&tmp);
        return Err(("verify", "temp bytes differ".to_string()));
    }
    if fault_name == "temp-verify" {
        cleanup_temp(&tmp);
        return Err(("verify", "temp-verify-failed".to_string()));
    }

    let meta = match fs::metadata(&tmp) {
        Ok(m) => m,
        Err(e) => {
            cleanup_temp(&tmp);
            return Err(("verify", format!("temp metadata: {e}")));
        }
    };
    let version = version_of(&meta, bytes);
    Ok(Staged { temp: tmp, version })
}

#[derive(Debug)]
enum ExchangeError {
    #[cfg_attr(windows, allow(dead_code))]
    Unsupported,
    Failed(io::Error),
    #[cfg(windows)]
    Recovery(PathBuf),
}

#[cfg(target_os = "linux")]
fn exchange(a: &Path, b: &Path) -> Result<(), ExchangeError> {
    use rustix::fs::{renameat_with, RenameFlags, CWD};
    use rustix::io::Errno;
    match renameat_with(CWD, a, CWD, b, RenameFlags::EXCHANGE) {
        Ok(()) => Ok(()),
        Err(e)
            if matches!(
                e,
                Errno::NOSYS
                    | Errno::INVAL
                    | Errno::NOTSUP
                    | Errno::OPNOTSUPP
                    | Errno::XDEV
            ) =>
        {
            Err(ExchangeError::Unsupported)
        }
        Err(e) => Err(ExchangeError::Failed(io::Error::from_raw_os_error(
            e.raw_os_error(),
        ))),
    }
}

#[cfg(windows)]
fn exchange(staged: &Path, target: &Path) -> Result<(), ExchangeError> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{MoveFileW, ReplaceFileW};

    // Reserve a private name for the displaced version. ReplaceFileW can
    // overwrite its backup, so merely testing that a sibling does not exist
    // would risk clobbering a concurrently created file.
    let workspace = temp_path_for(target);
    fs::create_dir(&workspace).map_err(ExchangeError::Failed)?;
    let backup = workspace.join("previous");
    let wide = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<u16>>();
    let (to, from, prior) = (wide(target), wide(staged), wide(&backup));
    // SAFETY: all three NUL-terminated, borrowed paths outlive the call.
    let replaced = unsafe {
        ReplaceFileW(
            to.as_ptr(),
            from.as_ptr(),
            prior.as_ptr(),
            0,
            std::ptr::null(),
            std::ptr::null(),
        )
    };
    if replaced == 0 {
        let error = io::Error::last_os_error();
        // Partial failure can leave the original at the backup path. Never
        // clean either participant when the outcome cannot be established.
        if !matches!(backup.try_exists(), Ok(false)) || !matches!(target.try_exists(), Ok(true)) {
            return Err(ExchangeError::Recovery(workspace));
        }
        let _ = fs::remove_dir(&workspace);
        return Err(ExchangeError::Failed(error));
    }

    // Restore the common exchange contract: the old bytes now occupy
    // "staged". MoveFileW never overwrites a new entrant at that path.
    // SAFETY: both path buffers remain valid for the duration of the call.
    if unsafe { MoveFileW(prior.as_ptr(), from.as_ptr()) } == 0 {
        return Err(ExchangeError::Recovery(workspace));
    }
    let _ = fs::remove_dir(&workspace);
    Ok(())
}

#[cfg(not(any(target_os = "linux", windows)))]
fn exchange(_a: &Path, _b: &Path) -> Result<(), ExchangeError> {
    Err(ExchangeError::Unsupported)
}

fn conflict_envelope(snap: &Snapshot, note: &str) -> String {
    match snap.status {
        "not-found" => envelope("missing", "", "target file is missing", ""),
        "undecodable" => envelope(
            "conflict-binary",
            &snap.version,
            "external file is not UTF-8 text",
            "",
        ),
        "unsupported" => envelope("unsupported", "", &snap.note, ""),
        "failed" => envelope("failed", "", &snap.note, ""),
        _ => envelope(
            "conflict",
            &snap.version,
            note,
            snap.source.as_deref().unwrap_or(""),
        ),
    }
}

fn pause_before_swap() {
    if let Ok(raw) = std::env::var("AUTO_JADE_SAVE_PAUSE_BEFORE_SWAP_MS") {
        if let Ok(ms) = raw.parse::<u64>() {
            if ms > 0 {
                std::thread::sleep(std::time::Duration::from_millis(ms));
            }
        }
    }
}

fn write_create(path: &Path, content: &str, fault_name: &str) -> String {
    let parent = parent_of(path);
    if !parent.is_dir() {
        return envelope("failed", "", "parent-directory-missing", "");
    }

    let existing = read_snapshot(path);
    match existing.status {
        "ok" | "undecodable" => {
            return envelope(
                "exists",
                &existing.version,
                "target exists; exclusive create refused",
                existing.source.as_deref().unwrap_or(""),
            )
        }
        "unsupported" => return envelope("unsupported", "", &existing.note, ""),
        "failed" => return envelope("failed", "", &existing.note, ""),
        _ => {}
    }

    let bytes = content.as_bytes();
    let staged = match stage_temp(path, bytes, None, fault_name) {
        Ok(s) => s,
        Err((stage, note)) => return envelope("failed", "", &format!("{stage}:{note}"), ""),
    };
    let tmp = staged.temp;

    if fault_name == "abort-after-temp" {
        std::process::abort();
    }
    if fault_name == "before-install" {
        cleanup_temp(&tmp);
        return envelope("failed", "", "replace-before-install", "");
    }

    match fs::hard_link(&tmp, path) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            cleanup_temp(&tmp);
            let cur = read_snapshot(path);
            return conflict_envelope(&cur, "target appeared; exclusive create refused");
        }
        Err(e) => {
            if matches!(
                e.kind(),
                io::ErrorKind::PermissionDenied | io::ErrorKind::Unsupported
            ) {
                cleanup_temp(&tmp);
                return envelope(
                    "unsupported",
                    "",
                    &format!("exclusive install unavailable: {e}"),
                    "",
                );
            }
            cleanup_temp(&tmp);
            return envelope("failed", "", &format!("install: {e}"), "");
        }
    }

    if fault_name == "abort-after-install" {
        std::process::abort();
    }

    if fault_name == "readback" {
        return envelope(
            "unknown",
            "",
            &format!("readback-failed; recovery: {}", tmp.display()),
            "",
        );
    }

    let target = read_snapshot(path);
    if target.status != "ok" || target.bytes != bytes {
        return envelope(
            "unknown",
            &target.version,
            &format!("readback-failed; recovery: {}", tmp.display()),
            "",
        );
    }
    if fault_name == "dir-sync" {
        return envelope(
            "unknown",
            &target.version,
            &format!("directory-sync-failed; recovery: {}", tmp.display()),
            "",
        );
    }
    if let Err(e) = sync_parent(path) {
        return envelope(
            "unknown",
            &target.version,
            &format!("directory-sync-failed: {e}; recovery: {}", tmp.display()),
            "",
        );
    }

    if fault_name == "cleanup" {
        return envelope(
            "saved",
            &target.version,
            &format!("cleanup-failed: {close}", close = tmp.display()),
            "",
        );
    }
    if fs::remove_file(&tmp).is_err() {
        return envelope(
            "saved",
            &target.version,
            &format!("cleanup-failed: {}", tmp.display()),
            "",
        );
    }
    let _ = sync_parent(path);
    envelope("saved", &target.version, "", "")
}

fn write_replace(
    path: &Path,
    expected: &str,
    content: &str,
    fault_name: &str,
) -> String {
    let cur = read_snapshot(path);
    match cur.status {
        "ok" => {}
        "not-found" | "undecodable" | "unsupported" | "failed" => {
            return conflict_envelope(&cur, "disk version changed before save")
        }
        _ => return envelope("failed", "", "snapshot", ""),
    }
    if expected.is_empty() {
        return conflict_envelope(&cur, "expected version required for replace");
    }
    if cur.version != expected {
        return conflict_envelope(&cur, "disk version changed");
    }
    let bytes = content.as_bytes();
    if cur.bytes == bytes {
        return envelope("no-change", &cur.version, "", "");
    }
    if let Some(p) = &cur.permissions {
        if is_readonly(p) {
            return envelope("failed", "", "readonly", "");
        }
    }

    let staged = match stage_temp(path, bytes, cur.permissions.as_ref(), fault_name) {
        Ok(s) => s,
        Err((stage, note)) => return envelope("failed", "", &format!("{stage}:{note}"), ""),
    };
    let tmp = staged.temp;
    let new_version = staged.version;

    if fault_name == "abort-after-temp" {
        std::process::abort();
    }

    // Commit-time recheck.  The exchange below is the last window; its
    // swapped-out file is checked after the swap in case a writer raced us.
    let recheck = read_snapshot(path);
    if recheck.status != "ok" || recheck.version != expected {
        cleanup_temp(&tmp);
        return conflict_envelope(&recheck, "disk version changed before commit");
    }

    pause_before_swap();

    if fault_name == "before-swap" {
        cleanup_temp(&tmp);
        return envelope("failed", "", "replace-before-swap", "");
    }
    if fault_name == "abort-before-swap" {
        std::process::abort();
    }

    match exchange(&tmp, path) {
        Ok(()) => {}
        Err(ExchangeError::Unsupported) => {
            cleanup_temp(&tmp);
            return envelope(
                "unsupported",
                "",
                "atomic conditional replace is not available on this platform/filesystem",
                "",
            );
        }
        #[cfg(windows)]
        Err(ExchangeError::Recovery(dir)) => {
            return envelope(
                "conflict-unknown",
                "",
                &format!(
                    "exchange-uncertain; recovery: {}; staged: {}",
                    dir.display(),
                    tmp.display()
                ),
                "",
            );
        }
        Err(ExchangeError::Failed(e)) => {
            cleanup_temp(&tmp);
            return envelope("failed", "", &format!("replace: {e}"), "");
        }
    }

    if fault_name == "abort-after-swap" {
        std::process::abort();
    }

    // `tmp` now holds the exact file that was replaced at the instant of the
    // swap.  It must still be the expected version, or another writer won.
    let swapped = read_snapshot(&tmp);
    if swapped.status != "ok" || swapped.version != expected {
        // Never overwrite a newer external version.  Only swap back if the
        // target is still the new version we installed.
        let installed = read_snapshot(path);
        if installed.status == "ok" && installed.version == new_version {
            match exchange(&tmp, path) {
                Ok(()) => {
                    // A second writer could have arrived during rollback. Only
                    // discard our own staged version, never the writer's bytes.
                    let displaced = read_snapshot(&tmp);
                    if displaced.status != "ok" || displaced.version != new_version {
                        return envelope(
                            "conflict-unknown",
                            "",
                            &format!("rollback-race; recovery: {}", tmp.display()),
                            "",
                        );
                    }
                    cleanup_temp(&tmp);
                    let _ = sync_parent(path);
                    let restored = read_snapshot(path);
                    return conflict_envelope(&restored, "external write raced commit; restored");
                }
                #[cfg(windows)]
                Err(ExchangeError::Recovery(dir)) => {
                    return envelope(
                        "conflict-unknown",
                        "",
                        &format!(
                            "rollback-uncertain; recovery: {}; staged: {}",
                            dir.display(),
                            tmp.display()
                        ),
                        "",
                    );
                }
                Err(_) => {
                    let observed = read_snapshot(path);
                    return envelope(
                        "conflict-unknown",
                        &observed.version,
                        &format!(
                            "race-rollback-failed; recovery: {}",
                            tmp.display()
                        ),
                        observed.source.as_deref().unwrap_or(""),
                    );
                }
            }
        }
        return envelope(
            "conflict-unknown",
            &installed.version,
            &format!("race-preserved; recovery: {}", tmp.display()),
            installed.source.as_deref().unwrap_or(""),
        );
    }

    if fault_name == "readback" {
        return envelope(
            "unknown",
            "",
            &format!("readback-failed; backup: {}", tmp.display()),
            "",
        );
    }

    let installed = read_snapshot(path);
    if installed.status != "ok" || installed.version != new_version || installed.bytes != bytes {
        return envelope(
            "unknown",
            &installed.version,
            &format!("readback-mismatch; backup: {}", tmp.display()),
            "",
        );
    }

    if fault_name == "dir-sync" {
        return envelope(
            "unknown",
            &installed.version,
            &format!("directory-sync-failed; backup: {}", tmp.display()),
            "",
        );
    }
    if let Err(e) = sync_parent(path) {
        return envelope(
            "unknown",
            &installed.version,
            &format!("directory-sync-failed: {e}; backup: {}", tmp.display()),
            "",
        );
    }

    if fault_name == "cleanup" {
        return envelope(
            "saved",
            &installed.version,
            &format!("cleanup-failed: {}", tmp.display()),
            "",
        );
    }
    if fs::remove_file(&tmp).is_err() {
        return envelope(
            "saved",
            &installed.version,
            &format!("cleanup-failed: {}", tmp.display()),
            "",
        );
    }
    let _ = sync_parent(path);
    envelope("saved", &installed.version, "", "")
}

pub fn read_envelope(path: &str) -> String {
    if path.is_empty() {
        return envelope("not-found", "", "empty path", "");
    }
    let snap = read_snapshot(Path::new(path));
    match snap.status {
        "ok" => envelope("ok", &snap.version, "", snap.source.as_deref().unwrap_or("")),
        "undecodable" => envelope("undecodable", &snap.version, &snap.note, ""),
        "not-found" => envelope("not-found", "", &snap.note, ""),
        "unsupported" => envelope("unsupported", "", &snap.note, ""),
        _ => envelope("failed", "", &snap.note, ""),
    }
}

pub fn write_envelope(
    path: &str,
    expected_version: &str,
    content: &str,
    mode: &str,
) -> String {
    if path.is_empty() {
        return envelope("failed", "", "empty path", "");
    }
    let fault_name = fault();
    match mode {
        "create" => write_create(Path::new(path), content, &fault_name),
        "replace" => write_replace(Path::new(path), expected_version, content, &fault_name),
        _ => envelope("failed", "", "invalid mode", ""),
    }
}

#[cfg(all(test, windows))]
mod windows_tests {
    use super::*;

    #[test]
    fn replace_detects_stale_versions_and_keeps_utf8_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("中文.ad");
        let name = path.to_str().unwrap();
        assert!(write_envelope(name, "", "原文", "create").starts_with("saved\n"));
        let expected = read_snapshot(&path).version;
        let next = "编辑 📗\r\n";
        assert!(write_envelope(name, &expected, next, "replace").starts_with("saved\n"));
        assert_eq!(fs::read(&path).unwrap(), next.as_bytes());
        assert!(write_envelope(name, &expected, "stale", "replace").starts_with("conflict\n"));
        assert_eq!(fs::read(&path).unwrap(), next.as_bytes());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn uncertain_readback_keeps_the_previous_version() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("example.ad");
        fs::write(&path, "first").unwrap();
        let expected = read_snapshot(&path).version;
        let result = write_replace(&path, &expected, "second", "readback");
        assert!(result.starts_with("unknown\n"));
        let backup = result
            .lines()
            .nth(2)
            .unwrap()
            .strip_prefix("readback-failed; backup: ")
            .unwrap();
        assert_eq!(fs::read(backup).unwrap(), b"first");
        assert_eq!(fs::read(path).unwrap(), b"second");
    }

    #[test]
    fn rollback_restores_the_exact_displaced_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("example.ad");
        let staged = dir.path().join("staged");
        fs::write(&path, "external").unwrap();
        fs::write(&staged, "ours").unwrap();
        let original = read_snapshot(&path);
        let new = read_snapshot(&staged);
        exchange(&staged, &path).unwrap();
        assert_eq!(read_snapshot(&staged).version, original.version);
        assert_eq!(read_snapshot(&path).version, new.version);
        exchange(&staged, &path).unwrap();
        assert_eq!(read_snapshot(&path).version, original.version);
        assert_eq!(read_snapshot(&staged).version, new.version);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
    }
}
