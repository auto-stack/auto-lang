/// File system operations
/// Transpiled from auto-lang/stdlib/auto/file.at + file.rs.at
use std::io::Write as IoWrite;
use std::path::Path;

// ═══════════════════════════════════════════════════════════
// File Read/Write
// ═══════════════════════════════════════════════════════════

/// Final path segment, treating both `/` and `\` as separators.
///
/// PLAN-681 (dual-track parity): mirrors the AutoVM `file_basename` native
/// (`shim_file_basename` — `path.rsplit(['/', '\\']).next()`), so tab titles
/// and derived names agree across VM/a2r for the same `.at` source.
pub fn basename(path: &str) -> String {
    path.rsplit(['/', '\\']).next().unwrap_or("").to_string()
}

/// Recursive directory tree as nested JSON aligned with the TreeView node
/// schema: `{id,label,children,kind,icon,is_leaf,badge}` per node, wrapped in
/// a top-level array. `id` is the path relative to `root` ('/'-separated).
///
/// PLAN-681 (dual-track parity): byte-identical with the AutoVM `fs.tree`
/// native (`shim_fs_tree` / `fs_tree_walk` in vm/native.rs) — same skip list
/// (`.git`/`target`/`build`/`node_modules`/`gen`/`dist`/`__pycache__` and all
/// dotfiles), same ordering (dirs first, then case-insensitive name), same
/// `max_depth` clamp (1..=8, where 1 = root entries only) and same empty
/// result (`[]`). The front side parses this JSON via `json.to_value`, so any
/// shape divergence between the two tracks would fork the app behavior.
pub fn tree(root: &str, max_depth: i32) -> String {
    fn skipped(name: &str) -> bool {
        matches!(
            name,
            ".git" | "target" | "build" | "node_modules" | "gen" | "dist" | "__pycache__"
        ) || name.starts_with('.')
    }

    fn walk(dir: &Path, root: &Path, depth: usize, out: &mut String) {
        let mut entries: Vec<std::fs::DirEntry> = match std::fs::read_dir(dir) {
            Ok(rd) => rd.filter_map(|e| e.ok()).collect(),
            Err(_) => return,
        };
        entries.sort_by_key(|e| {
            let is_dir = e.path().is_dir();
            (!is_dir, e.file_name().to_string_lossy().to_lowercase())
        });
        for entry in entries {
            let name = entry.file_name().to_string_lossy().to_string();
            if skipped(&name) {
                continue;
            }
            let path = entry.path();
            let is_dir = path.is_dir();
            let rel = path
                .strip_prefix(root)
                .map(|p| p.to_string_lossy().replace('\\', "/"))
                .unwrap_or_else(|_| name.clone());
            let id = serde_json::to_string(&rel).unwrap_or_else(|_| "\"\"".into());
            let label = serde_json::to_string(&name).unwrap_or_else(|_| "\"\"".into());
            if !out.is_empty() {
                out.push(',');
            }
            if is_dir && depth > 1 {
                let mut children = String::new();
                walk(&path, root, depth - 1, &mut children);
                out.push_str(&format!(
                    "{{\"id\":{},\"label\":{},\"children\":[{}],\"kind\":\"dir\",\"icon\":\"folder\",\"is_leaf\":false,\"badge\":\"\"}}",
                    id, label, children
                ));
            } else if is_dir {
                out.push_str(&format!(
                    "{{\"id\":{},\"label\":{},\"children\":[],\"kind\":\"dir\",\"icon\":\"folder\",\"is_leaf\":false,\"badge\":\"\"}}",
                    id, label
                ));
            } else {
                out.push_str(&format!(
                    "{{\"id\":{},\"label\":{},\"children\":[],\"kind\":\"file\",\"icon\":\"file-text\",\"is_leaf\":true,\"badge\":\"\"}}",
                    id, label
                ));
            }
        }
    }

    let depth = max_depth.clamp(1, 8) as usize;
    let root_path = Path::new(root);
    let mut buf = String::new();
    if root_path.is_dir() {
        walk(root_path, root_path, depth, &mut buf);
    }
    if buf.is_empty() {
        "[]".to_string()
    } else {
        format!("[{}]", buf)
    }
}

/// Read text content from a file.
///
/// Returns the file contents on success, or an empty string on error —
/// matching the AutoVM `auto.fs.read_text` / `auto.file.read_text` native
/// (`shim_file_read_text` uses `read_to_string(...).unwrap_or_default()`).
/// Plan 368 (consumer-mode parity): aligning the a2r backend's error
/// convention with the VM's keeps three-way parity well-defined (the `.at`
/// source is written once and must behave identically across VM/a2r/Rust).
pub fn read_to_string(path: impl AsRef<Path>) -> String {
    std::fs::read_to_string(path.as_ref()).unwrap_or_default()
}

/// Read text content from a file (alias).
///
/// See `read_to_string`: returns empty string on error (VM parity).
pub fn read_text(path: impl AsRef<Path>) -> String {
    std::fs::read_to_string(path.as_ref()).unwrap_or_default()
}

/// Read at most `limit` bytes of UTF-8 text starting at byte `offset`,
/// returned as the Plan 673 §5 JSON envelope
/// (`{"text":...,"total":<file byte len>,"next_offset":<bytes>|null}`).
///
/// P670-D1 (dual-track parity): byte-identical with the AutoVM
/// `auto.file.read_text_range` native (`shim_file_read_text_range`) — same
/// serde shape and field order, same EOF/error rules (`next_offset` null
/// ONLY at true EOF so disk-tail short reads are not mistaken for EOF;
/// IO error or invalid UTF-8 → `total:-1` shape). Chunk edges never split
/// a char: a mid-char `offset` walks back to the preceding boundary and the
/// chunk end backs off likewise. Plan 368 parity note applies as well: the
/// `.at` source is written once and must behave identically across
/// VM/a2r/Rust.
///
/// PLAN-687 true chunked IO: the window actually READ from disk is
/// `[offset − 3, min(total, offset + limit + 1))` via `File::seek` +
/// exact-size read (metadata supplies `total` — no whole-file `fs::read`),
/// so a chunked scan costs O(limit) IO, not O(file) per call. Char-boundary
/// back-off walks the same window's continuation bytes (0b10xxxxxx) —
/// equivalent to the previous whole-text `is_char_boundary` walks.
/// **Streaming semantic note**: UTF-8 validation is per-chunk-region now;
/// invalid bytes outside the requested window surface as `total:-1` only
/// when their containing chunk is read (previously the whole file was
/// validated up front).
pub fn read_text_range(path: impl AsRef<Path>, offset: usize, limit: usize) -> String {
    #[derive(serde::Serialize)]
    struct ReadTextRangeOut {
        text: String,
        total: i64,
        next_offset: Option<u64>,
    }
    let ok = |text: String, total: i64, next_offset: Option<u64>| {
        serde_json::to_string(&ReadTextRangeOut {
            text,
            total,
            next_offset,
        })
        .expect("read_text_range envelope serialization cannot fail")
    };
    let err = || ok(String::new(), -1, None);
    if limit == 0 {
        return err();
    }
    use std::io::{Read, Seek, SeekFrom};
    let mut file = match std::fs::File::open(path.as_ref()) {
        Ok(f) => f,
        Err(_) => return err(),
    };
    let total = match file.metadata() {
        Ok(m) => m.len(),
        Err(_) => return err(),
    };
    let start = offset.min(total as usize) as u64;
    if start >= total {
        // offset past end (empty file included): EOF shape, real total.
        return ok(String::new(), total as i64, None);
    }
    let end = (start as usize).saturating_add(limit).min(total as usize) as u64;
    // Read window with boundary margins: 3 bytes before `start` (max UTF-8
    // continuation run) + 1 byte at `end` (to decide whether `end` sits
    // inside a multi-byte char).
    let win_start = start.saturating_sub(3);
    let win_end = (end + 1).min(total);
    let mut win = vec![0u8; (win_end - win_start) as usize];
    if file.seek(SeekFrom::Start(win_start)).is_err() {
        return err();
    }
    if file.read_exact(&mut win).is_err() {
        return err();
    }
    let is_cont = |b: u8| b & 0xC0 == 0x80;
    let mut s = (start - win_start) as usize;
    while s > 0 && is_cont(win[s]) {
        s -= 1;
    }
    let mut e = (end - win_start) as usize;
    if e < win.len() {
        // The byte AT `end` exists (end < total): back `end` off while it
        // points inside a multi-byte char.
        while e > s && is_cont(win[e]) {
            e -= 1;
        }
    }
    let text = match String::from_utf8(win[s..e].to_vec()) {
        Ok(t) => t,
        Err(_) => return err(),
    };
    let end_abs = (e + win_start as usize) as u64;
    let next_offset = if end_abs >= total {
        None
    } else {
        Some(end_abs)
    };
    ok(text, total as i64, next_offset)
}

/// Write text content to a file, returns true on success
pub fn write(path: &str, content: &str) -> bool {
    std::fs::write(path, content).is_ok()
}

/// Write text content to a file (alias), returns 0 on success, -1 on failure
pub fn write_text(path: &str, content: &str) -> i32 {
    if std::fs::write(path, content).is_ok() {
        0
    } else {
        -1
    }
}

/// Read file contents as bytes
pub fn read_bytes(path: &str) -> Vec<u8> {
    std::fs::read(path).unwrap_or_default()
}

pub fn read_int_bytes(path: &str) -> Vec<i64> {
    read_bytes(path).into_iter().map(i64::from).collect()
}

pub fn copy_int(src: &str, dst: &str) -> i64 {
    copy(src, dst) as i64
}

pub fn write_int_bytes(path: &str, bytes: &[i64]) -> i64 {
    let bytes: Vec<u8> = bytes.iter().map(|byte| *byte as u8).collect();
    i64::from(write_bytes(path, &bytes))
}

/// Write bytes to a file, returns 0 on success, -1 on failure
pub fn write_bytes(path: &str, bytes: &[u8]) -> i32 {
    if std::fs::write(path, bytes).is_ok() {
        0
    } else {
        -1
    }
}

// ═══════════════════════════════════════════════════════════
// File Management
// ═══════════════════════════════════════════════════════════

pub fn exists(path: &str) -> bool {
    Path::new(path).exists()
}

pub fn delete(path: &str) -> i32 {
    if std::fs::remove_file(path).is_ok() {
        0
    } else {
        -1
    }
}

pub fn copy(src: &str, dst: &str) -> i32 {
    if std::fs::copy(src, dst).is_ok() {
        0
    } else {
        -1
    }
}

pub fn size(path: &str) -> i64 {
    std::fs::metadata(path)
        .map(|m| m.len() as i64)
        .unwrap_or(-1)
}

// ═══════════════════════════════════════════════════════════
// Directory Operations
// ═══════════════════════════════════════════════════════════

pub fn create_dir(path: &str) -> i32 {
    if std::fs::create_dir_all(path).is_ok() {
        0
    } else {
        -1
    }
}

/// List direct child file names (non-recursive; dotfiles skipped; sorted).
/// Plan 742 D9 (NOTES-001 r4 T-12): receipt/journal enumeration for the
/// Phase-1 JSON -> SQLite upgrade import — the smallest read-only API.
pub fn dir_names(path: &str) -> Vec<String> {
    let mut names: Vec<String> = match std::fs::read_dir(path) {
        Ok(rd) => rd
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().to_string())
            .filter(|n| !n.starts_with('.'))
            .collect(),
        Err(_) => return Vec::new(),
    };
    names.sort();
    names
}

pub fn is_dir(path: &str) -> bool {
    Path::new(path).is_dir()
}

/// Resolve canonical absolute path, returning empty string on error.
/// Mirrors `av_backend::host::canonical_file_path`.
pub fn canonical(path: &str) -> String {
    let Ok(resolved) = Path::new(path).canonicalize() else {
        return String::new();
    };
    let text = resolved.to_string_lossy();
    #[cfg(windows)]
    {
        if let Some(unc) = text.strip_prefix(r"\\?\UNC\") {
            return format!(r"\\{unc}");
        }
        if let Some(dos) = text.strip_prefix(r"\\?\") {
            if dos.as_bytes().get(1) == Some(&b':') {
                return dos.to_owned();
            }
        }
    }
    text.into_owned()
}

/// Parent directory path, or empty string if none.
pub fn parent(path: &str) -> String {
    Path::new(path)
        .parent()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Join two path segments using OS path rules.
pub fn join(base: &str, child: &str) -> String {
    Path::new(base).join(child).to_string_lossy().into_owned()
}

/// Direct child entry names (including dotfiles, sorted) as a JSON array string.
/// Returns `"[]"` for an empty directory and `""` on error.
pub fn read_dir(path: &str) -> String {
    let Ok(entries) = std::fs::read_dir(path) else {
        return String::new();
    };
    let mut names: Vec<String> = entries
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    serde_json::to_string(&names).unwrap_or_default()
}

/// File size in bytes as `i64` (0 on error), matching `av_backend::host` `fs.metadata` contract.
pub fn metadata(path: &str) -> i64 {
    std::fs::metadata(path)
        .map(|m| m.len() as i64)
        .unwrap_or(0)
}

/// Modification timestamp in Unix epoch seconds (`0` on error or pre-epoch).
pub fn mtime(path: &str) -> i64 {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs().min(i64::MAX as u64) as i64)
        .unwrap_or(0)
}

/// Stable OS file instance identity for a regular file, distinguishing
/// delete-and-recreate even when content bytes and mtime are identical.
/// Returns an empty string for empty/NUL paths, missing entries, or directories.
pub fn file_identity(path: &str) -> String {
    if path.is_empty() || path.contains('\0') {
        return String::new();
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        #[repr(C)]
        struct FileTime {
            low: u32,
            high: u32,
        }
        #[repr(C)]
        struct ByHandleFileInformation {
            file_attributes: u32,
            creation_time: FileTime,
            last_access_time: FileTime,
            last_write_time: FileTime,
            volume_serial_number: u32,
            file_size_high: u32,
            file_size_low: u32,
            number_of_links: u32,
            file_index_high: u32,
            file_index_low: u32,
        }
        extern "system" {
            fn CreateFileW(
                lp_file_name: *const u16,
                dw_desired_access: u32,
                dw_share_mode: u32,
                lp_security_attributes: *mut std::ffi::c_void,
                dw_creation_disposition: u32,
                dw_flags_and_attributes: u32,
                h_template_file: isize,
            ) -> isize;
            fn GetFileInformationByHandle(
                h_file: isize,
                lp_file_information: *mut ByHandleFileInformation,
            ) -> i32;
            fn CloseHandle(h_object: isize) -> i32;
        }
        const INVALID_HANDLE_VALUE: isize = -1;
        const FILE_SHARE_READ_WRITE_DELETE: u32 = 0x7;
        const OPEN_EXISTING: u32 = 3;
        const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
        const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x10;

        let wide: Vec<u16> = Path::new(path)
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let handle = unsafe {
            CreateFileW(
                wide.as_ptr(),
                0,
                FILE_SHARE_READ_WRITE_DELETE,
                std::ptr::null_mut(),
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS,
                0,
            )
        };
        if handle == INVALID_HANDLE_VALUE || handle == 0 {
            return String::new();
        }
        let mut info = std::mem::MaybeUninit::<ByHandleFileInformation>::zeroed();
        let ok = unsafe { GetFileInformationByHandle(handle, info.as_mut_ptr()) };
        unsafe {
            CloseHandle(handle);
        }
        if ok == 0 {
            return String::new();
        }
        let info = unsafe { info.assume_init() };
        if (info.file_attributes & FILE_ATTRIBUTE_DIRECTORY) != 0 {
            return String::new();
        }
        let size64 = ((info.file_size_high as u64) << 32) | (info.file_size_low as u64);
        format!(
            "win:{:x}:{:x}:{:x}:{:x}:{:x}:{:x}:{:x}:{:x}",
            info.volume_serial_number,
            info.file_index_high,
            info.file_index_low,
            info.creation_time.high,
            info.creation_time.low,
            info.last_write_time.high,
            info.last_write_time.low,
            size64,
        )
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let Ok(m) = std::fs::metadata(path) else {
            return String::new();
        };
        if !m.is_file() {
            return String::new();
        }
        format!(
            "unix:{:x}:{:x}:{:x}:{:x}:{:x}:{:x}:{:x}",
            m.dev(),
            m.ino(),
            m.ctime(),
            m.ctime_nsec(),
            m.mtime(),
            m.mtime_nsec(),
            m.size(),
        )
    }
    #[cfg(not(any(windows, unix)))]
    {
        String::new()
    }
}

/// Rename/move a file or directory; returns `true` on success.
pub fn rename(src: &str, dst: &str) -> bool {
    std::fs::rename(src, dst).is_ok()
}

/// Recursively copy a file or directory (refusing symlinks at any level); returns `true` on success.
pub fn copy_recursive(src: &str, dst: &str) -> bool {
    fn rec(src: &Path, dst: &Path) -> std::io::Result<()> {
        let meta = std::fs::symlink_metadata(src)?;
        if meta.file_type().is_symlink() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "refusing to copy symlink recursively",
            ));
        }
        if meta.is_dir() {
            std::fs::create_dir_all(dst)?;
            for e in std::fs::read_dir(src)? {
                let e = e?;
                let file_type = e.file_type()?;
                if file_type.is_symlink() {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::InvalidInput,
                        "refusing to copy symlink recursively",
                    ));
                }
                rec(&e.path(), &dst.join(e.file_name()))?;
            }
            Ok(())
        } else {
            std::fs::copy(src, dst).map(|_| ())
        }
    }
    rec(Path::new(src), Path::new(dst)).is_ok()
}

/// Remove an empty directory; returns `true` on success.
pub fn remove_dir(path: &str) -> bool {
    std::fs::remove_dir(path).is_ok()
}

/// Recursively remove a directory (refusing if the target itself is a symlink).
pub fn remove_dir_all(path: &str) -> bool {
    let target = Path::new(path);
    match std::fs::symlink_metadata(target) {
        Ok(meta) if meta.file_type().is_symlink() => false,
        Ok(meta) if meta.is_dir() => std::fs::remove_dir_all(target).is_ok(),
        _ => false,
    }
}

pub fn append_text(path: &str, content: &str) -> i32 {
    match std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        Ok(mut f) => {
            if f.write_all(content.as_bytes()).is_ok() {
                0
            } else {
                -1
            }
        }
        Err(_) => -1,
    }
}

/// Alias: mkdir_all → create_dir_all
pub fn mkdir_all(path: &str) -> i32 {
    create_dir(path)
}

#[cfg(test)]
mod read_text_range_687_tests {
    use super::read_text_range;

    fn envelope_text(env: &str) -> String {
        let v: serde_json::Value = serde_json::from_str(env).unwrap();
        v["text"].as_str().unwrap().to_string()
    }
    fn envelope_next(env: &str) -> Option<u64> {
        let v: serde_json::Value = serde_json::from_str(env).unwrap();
        v["next_offset"].as_u64()
    }

    /// PLAN-687 AC-2: true chunked IO — multi-block scan reassembles the
    /// original file exactly (8 MB temp file, 3 MB blocks).
    #[test]
    fn multi_block_scan_reassembles_file() {
        let dir = std::env::temp_dir().join("a2r_std_rtr_687");
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("big.txt");
        let unit = "0123456789abcdefghijklmnopqrstuvwxyz你好世界\n"; // ASCII + CJK mix
        let target = 8 * 1024 * 1024;
        let mut content = String::with_capacity(target + unit.len());
        while content.len() < target {
            content.push_str(unit);
        }
        std::fs::write(&p, content.as_bytes()).unwrap();
        let mut got = String::new();
        let mut off: usize = 0;
        loop {
            let env = read_text_range(&p, off, 3 * 1024 * 1024);
            got.push_str(&envelope_text(&env));
            match envelope_next(&env) {
                None => break,
                Some(n) => off = n as usize,
            }
        }
        assert_eq!(got.len(), content.len());
        assert_eq!(got, content);
        std::fs::remove_file(&p).ok();
    }

    /// PLAN-687 AC-2 streaming note: UTF-8 validation is per-chunk-region —
    /// invalid bytes in block 2 don't poison block 1's read, and surface as
    /// the total:-1 error shape only when their containing chunk is read.
    #[test]
    fn invalid_utf8_validated_per_chunk_region() {
        let dir = std::env::temp_dir().join("a2r_std_rtr_687");
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("bad.txt");
        // Block 1 (8 valid bytes) + invalid 0xFF at byte 8.
        std::fs::write(&p, b"abcdefgh\xFFij").unwrap();
        let first = read_text_range(&p, 0, 8);
        assert_eq!(envelope_text(&first), "abcdefgh");
        assert_eq!(envelope_next(&first), Some(8));
        let second = read_text_range(&p, 8, 8);
        let v: serde_json::Value = serde_json::from_str(&second).unwrap();
        assert_eq!(v["total"], serde_json::json!(-1));
        std::fs::remove_file(&p).ok();
    }
}

#[cfg(test)]
mod plan1413_fs_tests {
    use super::*;

    fn unique_temp_dir(label: &str) -> std::path::PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("plan1413_{label}_{}_{nanos}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn v02_read_dir_dotfiles_unicode_case_and_missing_distinction() {
        let root = unique_temp_dir("readdir");
        let empty = root.join("empty");
        std::fs::create_dir_all(&empty).unwrap();
        assert_eq!(read_dir(empty.to_str().unwrap()), "[]");
        assert_eq!(read_dir(root.join("missing").to_str().unwrap()), "");

        let entries_dir = root.join("items");
        std::fs::create_dir_all(&entries_dir).unwrap();
        std::fs::write(entries_dir.join(".hidden"), "h").unwrap();
        std::fs::write(entries_dir.join("中文 文件.txt"), "hello world").unwrap();
        std::fs::write(entries_dir.join("Case.txt"), "upper").unwrap();
        #[cfg(not(windows))]
        std::fs::write(entries_dir.join("case.txt"), "lower").unwrap();
        #[cfg(windows)]
        std::fs::write(entries_dir.join("lower.txt"), "lower").unwrap();

        let raw = read_dir(entries_dir.to_str().unwrap());
        let parsed: Vec<String> = serde_json::from_str(&raw).unwrap();
        assert!(parsed.contains(&".hidden".to_string()), "{parsed:?}");
        assert!(parsed.contains(&"中文 文件.txt".to_string()), "{parsed:?}");
        assert!(parsed.contains(&"Case.txt".to_string()), "{parsed:?}");
        #[cfg(not(windows))]
        assert!(parsed.contains(&"case.txt".to_string()), "{parsed:?}");
        #[cfg(windows)]
        assert!(parsed.contains(&"lower.txt".to_string()), "{parsed:?}");

        let joined = join(entries_dir.to_str().unwrap(), "中文 文件.txt");
        assert_eq!(metadata(&joined), 11);
        assert!(mtime(&joined) > 0);
        assert_eq!(parent(&joined), entries_dir.to_str().unwrap());
        assert!(!canonical(&joined).is_empty());
        assert!(canonical(root.join("missing").to_str().unwrap()).is_empty());

        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn v02_lifecycle_rename_copy_remove_and_symlink_guards() {
        let root = unique_temp_dir("lifecycle");
        let src_dir = root.join("src");
        let dst_dir = root.join("dst");
        let external_dir = root.join("external_target");
        std::fs::create_dir_all(&src_dir).unwrap();
        std::fs::create_dir_all(&external_dir).unwrap();
        let ext_file = external_dir.join("keep.txt");
        std::fs::write(&ext_file, "do-not-delete").unwrap();

        let f1 = src_dir.join("a.txt");
        assert!(write(f1.to_str().unwrap(), &"x".repeat(9000)));
        let head = read_text_range(f1.to_str().unwrap(), 0, 8192);
        let v: serde_json::Value = serde_json::from_str(&head).unwrap();
        assert_eq!(v["text"].as_str().unwrap().len(), 8192);
        assert_eq!(v["total"].as_i64().unwrap(), 9000);

        let f2 = src_dir.join("b.txt");
        assert!(rename(f1.to_str().unwrap(), f2.to_str().unwrap()));
        assert!(!exists(f1.to_str().unwrap()));
        assert!(exists(f2.to_str().unwrap()));

        assert!(copy_recursive(src_dir.to_str().unwrap(), dst_dir.to_str().unwrap()));
        assert!(exists(dst_dir.join("b.txt").to_str().unwrap()));
        // Non-empty directory must not be removed by single-layer remove_dir.
        assert!(!remove_dir(dst_dir.to_str().unwrap()));
        assert!(exists(dst_dir.to_str().unwrap()));

        #[cfg(unix)]
        {
            let link_path = root.join("ext_link");
            std::os::unix::fs::symlink(&external_dir, &link_path).unwrap();
            assert!(!remove_dir_all(link_path.to_str().unwrap()));
            let top_dir_dst = root.join("top_dir_sym_dst");
            assert!(!copy_recursive(link_path.to_str().unwrap(), top_dir_dst.to_str().unwrap()));
            assert!(!exists(top_dir_dst.to_str().unwrap()));
            assert_eq!(std::fs::read_to_string(&ext_file).unwrap(), "do-not-delete");

            let file_link = root.join("ext_file_link");
            std::os::unix::fs::symlink(&ext_file, &file_link).unwrap();
            let top_file_dst = root.join("top_file_sym_dst");
            assert!(!copy_recursive(file_link.to_str().unwrap(), top_file_dst.to_str().unwrap()));
            assert!(!exists(top_file_dst.to_str().unwrap()));
            std::fs::remove_file(&file_link).ok();

            let bad_src = root.join("with_link");
            std::fs::create_dir_all(&bad_src).unwrap();
            std::os::unix::fs::symlink(&ext_file, bad_src.join("sym.txt")).unwrap();
            assert!(!copy_recursive(
                bad_src.to_str().unwrap(),
                root.join("bad_dst").to_str().unwrap()
            ));
            std::fs::remove_file(&link_path).ok();
        }

        assert!(remove_dir_all(dst_dir.to_str().unwrap()));
        assert!(!exists(dst_dir.to_str().unwrap()));
        assert_eq!(delete(f2.to_str().unwrap()), 0);
        assert!(remove_dir(src_dir.to_str().unwrap()));
        assert_eq!(std::fs::read_to_string(&ext_file).unwrap(), "do-not-delete");

        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn file_identity_distinguishes_same_bytes_same_mtime_recreate() {
        let root = unique_temp_dir("file_identity");
        let file = root.join("doc.ad");
        let bytes = b"# Title\nbody\n";
        std::fs::write(&file, bytes).unwrap();

        let id1 = file_identity(file.to_str().unwrap());
        let id2 = file_identity(file.to_str().unwrap());
        assert!(!id1.is_empty(), "identity must be non-empty for regular file");
        assert_eq!(id1, id2, "unchanged file must keep identical identity");
        assert_eq!(file_identity(root.to_str().unwrap()), "");
        assert_eq!(file_identity(root.join("missing.ad").to_str().unwrap()), "");
        assert_eq!(file_identity(""), "");

        let mtime = std::fs::metadata(&file).unwrap().modified().unwrap();
        std::fs::remove_file(&file).unwrap();
        std::fs::write(&file, bytes).unwrap();
        std::fs::File::options()
            .write(true)
            .open(&file)
            .unwrap()
            .set_modified(mtime)
            .unwrap();

        let id3 = file_identity(file.to_str().unwrap());
        assert!(!id3.is_empty());
        assert_ne!(
            id1, id3,
            "delete+recreate with identical bytes and mtime must change identity"
        );

        std::fs::remove_dir_all(&root).ok();
    }
}
