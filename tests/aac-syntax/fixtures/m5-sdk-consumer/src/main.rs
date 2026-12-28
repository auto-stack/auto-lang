//! PLAN-1442: minimal offline M5 SDK consumer (standard library only).
//!
//! The consumer is copied from the delivered SDK template into a blank
//! directory, built with an empty Cargo home/target and no dependencies, then
//! started as a fresh process. It never links the compiler or generated
//! frontend. It verifies the installed tool and closure against an externally
//! supplied trusted delivery manifest BEFORE starting the installed tool,
//! passes a runtime source file to that tool, and prints the tool's real
//! structural/diagnostic result.
//!
//! Usage:
//!   m5-sdk-consumer --install-root <dir> [--version <name>] --trusted <file> --source <file>
//!   m5-sdk-consumer --install-root <dir> [--version <name>] --trusted <file> --verify-only
//!   m5-sdk-consumer --install-root <dir> --trusted <file> --source <file> --cache <dir> [--interrupt <stage>]
//!
//! Without `--version`, `<install-root>/active` names the installed version directory
//! (`A`, `B`...). `--version <candidate>` selects a sibling version only for this process
//! (used to preflight a candidate while the current `active` version stays usable).
//! No repository path, Cargo cache, user configuration, PATH lookup or old install is
//! consulted as a fallback.
//!
//! PLAN-1459: with `--cache <dir>` the installed tool consults the offline
//! parse cache first (the real PLAN-1444 entry inside the delivered tool) and
//! the consumer checks the cache result contract: an admitted record reports
//! `producer_calls=0` and its node rows must equal the independently derived
//! expected rows; a refused/missing record is rebuilt by the real producer;
//! an input with diagnostics is never cached. `--interrupt <stage>` is the
//! verification hook that stops the tool at a named point of the publish
//! sequence (the process exits 70, as a power loss would).

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(windows)]
const TOOL_REL: &str = "tool/ace-aac-frontend-sdk.exe";
#[cfg(not(windows))]
const TOOL_REL: &str = "tool/ace-aac-frontend-sdk";
const CLOSURE_REL: &str = "closure";
const MANIFEST_REL: &str = "manifest.m5sdk";
const SDK_SCHEMA: &str = "m5-aace-frontend-sdk/1";
const SDK_VERSION: &str = "m5-sdk/1";
const SUPPORTED_TOOL_VERSION: &str = "m5-sdk-tool/1";

#[derive(Clone, Debug)]
struct FileEntry {
    name: String,
    bytes: u64,
    sha256: String,
}

#[derive(Clone, Debug)]
struct Manifest {
    schema: String,
    sdk_version: String,
    config: String,
    profile: String,
    overlays: String,
    tool_version: String,
    tool_path: String,
    tool_bytes: u64,
    tool_sha256: String,
    runtime_host: String,
    target: String,
    runtime_libraries: Vec<String>,
    closure_path: String,
    closure_files: Vec<FileEntry>,
}

fn put_unique(map: &mut BTreeMap<String, String>, key: &str, val: &str) -> Result<(), String> {
    if val.is_empty() {
        return Err(format!("manifest: empty value for `{key}`"));
    }
    if map.insert(key.to_string(), val.to_string()).is_some() {
        return Err(format!("manifest: duplicate key `{key}`"));
    }
    Ok(())
}

fn parse_u64(val: &str, what: &str) -> Result<u64, String> {
    if val.is_empty() || !val.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!(
            "manifest: invalid unsigned integer for {what}: `{val}`"
        ));
    }
    val.parse::<u64>()
        .map_err(|_| format!("manifest: invalid unsigned integer for {what}: `{val}`"))
}

fn is_hex64(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn check_sha(val: &str, what: &str) -> Result<(), String> {
    if !is_hex64(val) {
        return Err(format!("manifest: invalid SHA-256 for {what}: `{val}`"));
    }
    Ok(())
}

fn parse_manifest(text: &str) -> Result<Manifest, String> {
    let mut lines = text.lines();
    if lines.next() != Some("M5SDK-MANIFEST 1") {
        return Err("manifest: missing `M5SDK-MANIFEST 1` header".into());
    }
    let mut keys: BTreeMap<String, String> = BTreeMap::new();
    let mut libraries: Vec<String> = Vec::new();
    let mut closure_files: Vec<FileEntry> = Vec::new();
    let mut template_files: Vec<(String, u64, String)> = Vec::new();
    let mut seen_lines = 0usize;

    for (index, line) in lines.enumerate() {
        let line_no = index + 2;
        if line.is_empty() {
            continue;
        }
        let (key, value) = line
            .split_once(' ')
            .ok_or_else(|| format!("manifest line {line_no}: missing value separator"))?;
        if value.is_empty() || value.starts_with(' ') || value.ends_with(' ') {
            return Err(format!(
                "manifest line {line_no}: malformed value for `{key}`"
            ));
        }
        seen_lines += 1;
        match key {
            "runtime_library" => {
                if value.split_whitespace().count() != 1 {
                    return Err(format!(
                        "manifest line {line_no}: malformed runtime_library"
                    ));
                }
                libraries.push(value.to_string());
            }
            "closure_file" => {
                let cols: Vec<&str> = value.split_whitespace().collect();
                if cols.len() != 3 {
                    return Err(format!("manifest line {line_no}: malformed closure_file"));
                }
                check_sha(cols[2], "closure_file")?;
                if closure_files.iter().any(|e| e.name == cols[0]) {
                    return Err(format!(
                        "manifest line {line_no}: duplicate closure_file `{}`",
                        cols[0]
                    ));
                }
                closure_files.push(FileEntry {
                    name: cols[0].to_string(),
                    bytes: parse_u64(cols[1], "closure_file bytes")?,
                    sha256: cols[2].to_string(),
                });
            }
            "template_file" => {
                let cols: Vec<&str> = value.split_whitespace().collect();
                if cols.len() != 4 {
                    return Err(format!("manifest line {line_no}: malformed template_file"));
                }
                let _mode = u32::from_str_radix(cols[1], 8)
                    .map_err(|_| format!("manifest line {line_no}: malformed template mode"))?;
                check_sha(cols[3], "template_file")?;
                let bytes = parse_u64(cols[2], "template_file bytes")?;
                if template_files.iter().any(|(n, _, _)| n == cols[0]) {
                    return Err(format!(
                        "manifest line {line_no}: duplicate template_file `{}`",
                        cols[0]
                    ));
                }
                template_files.push((cols[0].to_string(), bytes, cols[3].to_string()));
            }
            "schema"
            | "sdk_version"
            | "config"
            | "profile"
            | "overlays"
            | "grammar_name"
            | "grammar_id"
            | "source_hash"
            | "domain_map_hash"
            | "modules_digest"
            | "generator"
            | "generator_commit"
            | "generator_lock_sha256"
            | "grammar_path"
            | "grammar_source_sha256"
            | "contract_version"
            | "codec_version"
            | "tool_version"
            | "tool_path"
            | "tool_bytes"
            | "tool_sha256"
            | "build_host"
            | "build_rustc"
            | "tool_source_commit"
            | "tool_lock_sha256"
            | "runtime_host"
            | "target"
            | "closure_path"
            | "closure_tree_sha256"
            | "template_path"
            | "template_tree_sha256"
            | "delivery_readme_sha256"
            | "delivery_readme_bytes" => {
                put_unique(&mut keys, key, value)?;
            }
            other => return Err(format!("manifest line {line_no}: unknown key `{other}`")),
        }
    }
    if seen_lines == 0 {
        return Err("manifest: no fields".into());
    }

    let required = [
        "schema",
        "sdk_version",
        "config",
        "profile",
        "overlays",
        "grammar_name",
        "grammar_id",
        "source_hash",
        "domain_map_hash",
        "modules_digest",
        "generator",
        "generator_commit",
        "generator_lock_sha256",
        "grammar_path",
        "grammar_source_sha256",
        "contract_version",
        "codec_version",
        "tool_version",
        "tool_path",
        "tool_bytes",
        "tool_sha256",
        "build_host",
        "build_rustc",
        "tool_source_commit",
        "tool_lock_sha256",
        "runtime_host",
        "target",
        "closure_path",
        "closure_tree_sha256",
        "template_path",
        "template_tree_sha256",
        "delivery_readme_sha256",
        "delivery_readme_bytes",
    ];
    for key in required {
        if !keys.contains_key(key) {
            return Err(format!("manifest: missing required key `{key}`"));
        }
    }
    if closure_files.is_empty() {
        return Err("manifest: no closure_file entries".into());
    }
    if template_files.is_empty() {
        return Err("manifest: no template_file entries".into());
    }
    for key in [
        "generator_lock_sha256",
        "grammar_source_sha256",
        "tool_lock_sha256",
        "tool_sha256",
        "closure_tree_sha256",
        "template_tree_sha256",
        "delivery_readme_sha256",
    ] {
        check_sha(keys.get(key).map(String::as_str).unwrap_or(""), key)?;
    }
    for key in [
        "grammar_id",
        "source_hash",
        "domain_map_hash",
        "modules_digest",
    ] {
        check_sha(keys.get(key).map(String::as_str).unwrap_or(""), key)?;
    }

    Ok(Manifest {
        schema: keys.remove("schema").unwrap(),
        sdk_version: keys.remove("sdk_version").unwrap(),
        config: keys.remove("config").unwrap(),
        profile: keys.remove("profile").unwrap(),
        overlays: keys.remove("overlays").unwrap(),
        tool_version: keys.remove("tool_version").unwrap(),
        tool_path: keys.remove("tool_path").unwrap(),
        tool_bytes: parse_u64(keys.get("tool_bytes").unwrap(), "tool_bytes")?,
        tool_sha256: keys.remove("tool_sha256").unwrap(),
        runtime_host: keys.remove("runtime_host").unwrap(),
        target: keys.remove("target").unwrap(),
        runtime_libraries: libraries,
        closure_path: keys.remove("closure_path").unwrap(),
        closure_files,
    })
}

// ---------------------------------------------------------------------------
// SHA-256 (standard library only)
// ---------------------------------------------------------------------------

fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = Vec::with_capacity(data.len() + 72);
    msg.extend_from_slice(data);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let mut a = h[0];
        let mut b = h[1];
        let mut c = h[2];
        let mut d = h[3];
        let mut e = h[4];
        let mut f = h[5];
        let mut g = h[6];
        let mut hh = h[7];
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

fn sha256_hex(data: &[u8]) -> String {
    let digest = sha256(data);
    let mut out = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(out, "{b:02x}");
    }
    out
}

// ---------------------------------------------------------------------------
// Receiver checks
// ---------------------------------------------------------------------------

struct Reject {
    code: &'static str,
    detail: String,
}

fn reject<T>(code: &'static str, detail: impl Into<String>) -> Result<T, Reject> {
    Err(Reject {
        code,
        detail: detail.into(),
    })
}

fn read_regular(path: &Path, label: &str, missing_code: &'static str) -> Result<Vec<u8>, Reject> {
    let meta = match std::fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) => {
            return reject(
                missing_code,
                format!("{label} missing/unreadable {}: {e}", path.display()),
            )
        }
    };
    if is_link(&meta) {
        return reject(
            missing_code,
            format!("{label} must not be a symlink: {}", path.display()),
        );
    }
    if !meta.file_type().is_file() {
        return reject(
            missing_code,
            format!("{label} is not a regular file: {}", path.display()),
        );
    }
    std::fs::read(path).map_err(|e| Reject {
        code: missing_code,
        detail: format!("{label} unreadable {}: {e}", path.display()),
    })
}

fn current_target() -> String {
    let arch = std::env::consts::ARCH;
    let os = std::env::consts::OS;
    let env = if cfg!(target_env = "gnu") {
        "gnu"
    } else if cfg!(target_env = "musl") {
        "musl"
    } else if cfg!(target_env = "msvc") {
        "msvc"
    } else {
        "unknown"
    };
    let vendor = if cfg!(windows) { "pc" } else { "unknown" };
    format!("{arch}-{vendor}-{os}-{env}")
}

fn is_link(meta: &std::fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        meta.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    meta.file_type().is_symlink()
}

#[cfg(windows)]
fn library_present(name: &str) -> bool {
    use std::os::windows::ffi::OsStringExt;
    #[link(name = "kernel32")]
    extern "system" {
        fn GetSystemDirectoryW(dir: *mut u16, len: u32) -> u32;
    }
    if !name.ends_with(".dll")
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    {
        return false;
    }
    let mut buf = vec![0u16; 32768];
    // SAFETY: buf is writable for the supplied count of UTF-16 code units.
    let n = unsafe { GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
    if n == 0 || n >= buf.len() {
        return false;
    }
    let dir = PathBuf::from(std::ffi::OsString::from_wide(&buf[..n]));
    dir.join(name).is_file()
}

#[cfg(not(windows))]
fn library_present(name: &str) -> bool {
    if name.is_empty() || name.contains('/') || name.contains('\\') || name == "." || name == ".." {
        return false;
    }
    let mut dirs: Vec<PathBuf> = Vec::new();
    // The installed tool is started with a cleared environment (`env_clear()`),
    // so receiver preflight must not accept a library visible only via
    // `LD_LIBRARY_PATH`; use the same standard loader directories the tool
    // will actually resolve.
    let arch_lib = match std::env::consts::ARCH {
        "aarch64" => Some("/lib/aarch64-linux-gnu"),
        "x86_64" => Some("/lib/x86_64-linux-gnu"),
        _ => None,
    };
    if let Some(dir) = arch_lib {
        dirs.push(PathBuf::from(dir));
        dirs.push(PathBuf::from(dir.replace("/lib/", "/usr/lib/")));
    }
    for dir in ["/lib", "/usr/lib", "/lib64", "/usr/lib64", "/usr/local/lib"] {
        dirs.push(PathBuf::from(dir));
    }
    dirs.into_iter().any(|dir| {
        let p = dir.join(name);
        std::fs::symlink_metadata(&p)
            .map(|m| m.file_type().is_file() || m.file_type().is_symlink())
            .unwrap_or(false)
            && std::fs::metadata(&p).map(|m| m.is_file()).unwrap_or(false)
    })
}

fn safe_active_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s != "."
        && s != ".."
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_' || b == b'-')
}

struct Preflight {
    sdk_root: PathBuf,
    tool_display: PathBuf,
    trusted_path: PathBuf,
    manifest: Manifest,
    active: String,
}

fn preflight(
    install_root: &Path,
    trusted_path: &Path,
    version_override: Option<&str>,
) -> Result<Preflight, Reject> {
    if !trusted_path.is_absolute() {
        return reject(
            "trusted-not-absolute",
            format!(
                "trusted manifest path must be absolute: {}",
                trusted_path.display()
            ),
        );
    }
    let active = if let Some(v) = version_override {
        if !safe_active_name(v) {
            return reject("active-invalid", format!("unsafe version name `{v}`"));
        }
        v.to_string()
    } else {
        let active_raw = read_regular(
            &install_root.join("active"),
            "active selector",
            "active-missing",
        )?;
        let a = String::from_utf8(active_raw)
            .map_err(|_| Reject {
                code: "active-invalid",
                detail: "active selector is not UTF-8".into(),
            })?
            .trim()
            .to_string();
        if !safe_active_name(&a) {
            return reject(
                "active-invalid",
                format!("unsafe active version name `{a}`"),
            );
        }
        a
    };
    let sdk_display_root = install_root.join(&active);
    let sdk_meta = match std::fs::symlink_metadata(&sdk_display_root) {
        Ok(m) => m,
        Err(e) => {
            return reject(
                "sdk-root-missing",
                format!(
                    "installed SDK root missing {}: {e}",
                    sdk_display_root.display()
                ),
            )
        }
    };
    if is_link(&sdk_meta) || !sdk_meta.file_type().is_dir() {
        return reject(
            "sdk-root-invalid",
            format!(
                "installed SDK root must be a real directory: {}",
                sdk_display_root.display()
            ),
        );
    }
    let sdk_root = std::fs::canonicalize(&sdk_display_root).map_err(|e| Reject {
        code: "sdk-root-invalid",
        detail: format!("canonicalize SDK root {}: {e}", sdk_display_root.display()),
    })?;
    let trusted = read_regular(trusted_path, "trusted manifest", "manifest-mismatch")?;
    let trusted_canon = std::fs::canonicalize(trusted_path).map_err(|e| Reject {
        code: "trusted-missing",
        detail: format!(
            "canonicalize trusted manifest {}: {e}",
            trusted_path.display()
        ),
    })?;
    if trusted_canon.starts_with(&sdk_root) {
        return reject(
            "trusted-inside-sdk",
            format!(
                "trusted manifest must be delivered outside the SDK package: {}",
                trusted_path.display()
            ),
        );
    }

    let package_manifest_bytes = read_regular(
        &sdk_root.join(MANIFEST_REL),
        "package manifest",
        "manifest-mismatch",
    )?;
    if package_manifest_bytes != trusted {
        return reject(
            "manifest-mismatch",
            "package manifest bytes differ from the independently delivered trusted manifest",
        );
    }
    let trusted_text = std::str::from_utf8(&trusted).map_err(|_| Reject {
        code: "manifest-mismatch",
        detail: "trusted manifest is not UTF-8".into(),
    })?;
    let manifest = parse_manifest(trusted_text).map_err(|e| Reject {
        code: "manifest-mismatch",
        detail: e,
    })?;

    if manifest.schema != SDK_SCHEMA {
        return reject(
            "manifest-mismatch",
            format!("unsupported manifest schema `{}`", manifest.schema),
        );
    }
    if manifest.sdk_version != SDK_VERSION {
        return reject(
            "manifest-mismatch",
            format!("unsupported SDK version `{}`", manifest.sdk_version),
        );
    }
    if manifest.tool_version != SUPPORTED_TOOL_VERSION {
        return reject(
            "unsupported-tool-version",
            format!("unsupported tool version `{}`", manifest.tool_version),
        );
    }
    if manifest.tool_path != TOOL_REL {
        return reject(
            "manifest-mismatch",
            format!("unexpected tool path `{}`", manifest.tool_path),
        );
    }
    if manifest.closure_path != CLOSURE_REL {
        return reject(
            "manifest-mismatch",
            format!("unexpected closure path `{}`", manifest.closure_path),
        );
    }

    let actual_host = format!("{}/{}", std::env::consts::OS, std::env::consts::ARCH);
    if manifest.runtime_host != actual_host {
        return reject(
            "host-mismatch",
            format!(
                "SDK runtime host `{}` does not match this host `{actual_host}`",
                manifest.runtime_host
            ),
        );
    }
    let actual_target = current_target();
    if manifest.target != actual_target {
        return reject(
            "host-mismatch",
            format!(
                "SDK target `{}` does not match this target `{actual_target}`",
                manifest.target
            ),
        );
    }

    let mut missing_libs = Vec::new();
    for lib in &manifest.runtime_libraries {
        if !library_present(lib) {
            missing_libs.push(lib.clone());
        }
    }
    if !missing_libs.is_empty() {
        return reject(
            "missing-runtime-dependency",
            format!(
                "missing required runtime library file(s): {}",
                missing_libs.join(", ")
            ),
        );
    }

    let tool_display = install_root.join(&active).join(TOOL_REL);
    let tool_path = sdk_root.join(TOOL_REL);
    #[cfg(windows)]
    {
        let dir = sdk_root.join("tool");
        if !std::fs::symlink_metadata(&dir).is_ok_and(|m| m.is_dir() && !is_link(&m))
            || !std::fs::read_dir(&dir).is_ok_and(|mut entries| {
                entries
                    .next()
                    .is_some_and(|entry| entry.is_ok_and(|e| e.path() == tool_path))
                    && entries.next().is_none()
            })
        {
            return reject("tool-missing", "expected an isolated native tool directory");
        }
    }
    let tool_bytes = read_regular(&tool_path, "installed tool", "tool-missing")?;
    let actual_tool_sha = sha256_hex(&tool_bytes);
    if tool_bytes.len() as u64 != manifest.tool_bytes || actual_tool_sha != manifest.tool_sha256 {
        return reject(
            "tool-sha-mismatch",
            format!(
                "tool content mismatch: expected {} bytes ({}) got {} bytes ({})",
                manifest.tool_bytes,
                manifest.tool_sha256,
                tool_bytes.len(),
                actual_tool_sha
            ),
        );
    }

    let closure_dir = sdk_root.join(&manifest.closure_path);
    let closure_meta = match std::fs::symlink_metadata(&closure_dir) {
        Ok(m) => m,
        Err(e) => {
            return reject(
                "closure-missing",
                format!("closure directory missing {}: {e}", closure_dir.display()),
            )
        }
    };
    if is_link(&closure_meta) || !closure_meta.file_type().is_dir() {
        return reject(
            "closure-missing",
            format!(
                "closure path must be a real directory: {}",
                closure_dir.display()
            ),
        );
    }
    let mut actual_entries: Vec<String> = Vec::new();
    let iter = std::fs::read_dir(&closure_dir).map_err(|e| Reject {
        code: "closure-missing",
        detail: format!("read closure dir {}: {e}", closure_dir.display()),
    })?;
    for entry in iter {
        let entry = entry.map_err(|e| Reject {
            code: "closure-invalid",
            detail: format!("enumerate closure dir: {e}"),
        })?;
        let ft = entry.file_type().map_err(|e| Reject {
            code: "closure-invalid",
            detail: format!("stat closure entry: {e}"),
        })?;
        if !ft.is_file() {
            return reject(
                "closure-module-invalid",
                format!(
                    "closure entry `{}` is not a regular file",
                    entry.file_name().to_string_lossy()
                ),
            );
        }
        let name = entry.file_name().into_string().map_err(|_| Reject {
            code: "closure-module-invalid",
            detail: "closure entry name is not UTF-8".into(),
        })?;
        actual_entries.push(name);
    }
    actual_entries.sort();
    let mut expected_names: Vec<String> = manifest
        .closure_files
        .iter()
        .map(|e| e.name.clone())
        .collect();
    expected_names.sort();
    if actual_entries != expected_names {
        let missing: Vec<&String> = expected_names
            .iter()
            .filter(|n| !actual_entries.iter().any(|a| a == *n))
            .collect();
        let extra: Vec<&String> = actual_entries
            .iter()
            .filter(|n| !expected_names.iter().any(|e| e == *n))
            .collect();
        return reject(
            "closure-entry-mismatch",
            format!(
                "closure file set differs: missing=[{}] extra=[{}]",
                missing
                    .iter()
                    .map(|s| s.as_str())
                    .collect::<Vec<_>>()
                    .join(", "),
                extra
                    .iter()
                    .map(|s| s.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        );
    }
    for expected in &manifest.closure_files {
        let path = closure_dir.join(&expected.name);
        let raw = read_regular(
            &path,
            &format!("closure module `{}`", expected.name),
            "closure-module-missing",
        )?;
        let sha = sha256_hex(&raw);
        if raw.len() as u64 != expected.bytes || sha != expected.sha256 {
            return reject(
                "closure-sha-mismatch",
                format!(
                    "closure module `{}` mismatch: expected {} bytes ({}) got {} bytes ({})",
                    expected.name,
                    expected.bytes,
                    expected.sha256,
                    raw.len(),
                    sha
                ),
            );
        }
    }

    Ok(Preflight {
        sdk_root,
        tool_display,
        trusted_path: trusted_canon,
        manifest,
        active,
    })
}

fn run_tool(
    tool: &Path,
    args: &[&OsStr],
    tool_env: &[(&str, String)],
) -> std::io::Result<std::process::Output> {
    let mut cmd = Command::new(tool);
    cmd.env_clear();
    for (key, value) in tool_env {
        cmd.env(key, value);
    }
    cmd.args(args).output()
}

fn print_tool_failure(label: &str, output: &std::process::Output, code: &'static str) -> Reject {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    Reject {
        code,
        detail: format!(
            "{label} failed (exit {:?})\n--- tool stdout ---\n{}\n--- tool stderr ---\n{}",
            output.status.code(),
            stdout.trim_end(),
            stderr.trim_end()
        ),
    }
}

fn main() {
    let code = run();
    if let Err(rej) = code {
        eprintln!("CONSUMER|rejected|{}|{}", rej.code, rej.detail);
        std::process::exit(2);
    }
}

fn run() -> Result<(), Reject> {
    let mut install_root: Option<PathBuf> = None;
    let mut trusted: Option<PathBuf> = None;
    let mut source: Option<PathBuf> = None;
    let mut version: Option<String> = None;
    let mut verify_only = false;
    let mut cache: Option<PathBuf> = None;
    let mut interrupt: Option<String> = None;
    let mut args = std::env::args_os().skip(1);
    while let Some(raw) = args.next() {
        let arg = raw.into_string().map_err(|_| Reject {
            code: "usage",
            detail: "non-UTF-8 argument".into(),
        })?;
        match arg.as_str() {
            "--install-root" => {
                let val = args.next().ok_or_else(|| Reject {
                    code: "usage",
                    detail: "--install-root requires a directory".into(),
                })?;
                if install_root.is_some() {
                    return reject("usage", "duplicate --install-root");
                }
                install_root = Some(PathBuf::from(val));
            }
            "--trusted" => {
                let val = args.next().ok_or_else(|| Reject {
                    code: "usage",
                    detail: "--trusted requires a file".into(),
                })?;
                if trusted.is_some() {
                    return reject("usage", "duplicate --trusted");
                }
                trusted = Some(PathBuf::from(val));
            }
            "--source" => {
                let val = args.next().ok_or_else(|| Reject {
                    code: "usage",
                    detail: "--source requires a file".into(),
                })?;
                if source.is_some() {
                    return reject("usage", "duplicate --source");
                }
                source = Some(PathBuf::from(val));
            }
            "--version" => {
                let val = args.next().ok_or_else(|| Reject {
                    code: "usage",
                    detail: "--version requires a version name".into(),
                })?;
                let token = val.into_string().map_err(|_| Reject {
                    code: "usage",
                    detail: "--version is not UTF-8".into(),
                })?;
                if !safe_active_name(&token) {
                    return reject("active-invalid", format!("unsafe version name `{token}`"));
                }
                if version.is_some() {
                    return reject("usage", "duplicate --version");
                }
                version = Some(token);
            }
            "--cache" => {
                let val = args.next().ok_or_else(|| Reject {
                    code: "usage",
                    detail: "--cache requires a directory".into(),
                })?;
                if cache.is_some() {
                    return reject("usage", "duplicate --cache");
                }
                cache = Some(PathBuf::from(val));
            }
            "--interrupt" => {
                let val = args.next().ok_or_else(|| Reject {
                    code: "usage",
                    detail: "--interrupt requires a stage name".into(),
                })?;
                let token = val.into_string().map_err(|_| Reject {
                    code: "usage",
                    detail: "--interrupt is not UTF-8".into(),
                })?;
                // Only the two documented publish-sequence points are accepted.
                if token != "after-record" && token != "after-root" {
                    return reject("usage", format!("unknown interrupt stage `{token}`"));
                }
                if interrupt.is_some() {
                    return reject("usage", "duplicate --interrupt");
                }
                interrupt = Some(token);
            }
            "--verify-only" => {
                if verify_only {
                    return reject("usage", "duplicate --verify-only");
                }
                verify_only = true;
            }
            other => {
                return reject("usage", format!("unknown argument `{other}`"));
            }
        }
    }
    let install_root = install_root.ok_or_else(|| Reject {
        code: "usage",
        detail: "missing --install-root".into(),
    })?;
    let trusted = trusted.ok_or_else(|| Reject {
        code: "usage",
        detail: "missing --trusted".into(),
    })?;
    if verify_only && source.is_some() {
        return reject("usage", "--verify-only does not accept --source");
    }
    if !verify_only && source.is_none() {
        return reject("usage", "--source is required unless --verify-only is set");
    }
    if verify_only && (cache.is_some() || interrupt.is_some()) {
        return reject("usage", "--verify-only does not accept --cache/--interrupt");
    }
    if interrupt.is_some() && cache.is_none() {
        return reject("usage", "--interrupt requires --cache");
    }
    if let Some(dir) = &cache {
        if !dir.is_absolute() {
            return reject(
                "cache-not-absolute",
                format!("cache dir must be absolute: {}", dir.display()),
            );
        }
    }

    let p = preflight(&install_root, &trusted, version.as_deref())?;
    let sdk_arg = p.sdk_root.as_os_str();
    let trusted_arg = p.trusted_path.as_os_str();
    let tool_env: Vec<(&str, String)> = interrupt
        .as_deref()
        .map(|stage| vec![("M5SDK_INTERRUPT", stage.to_string())])
        .unwrap_or_default();
    if verify_only {
        let output = run_tool(
            &p.tool_display,
            &[
                OsStr::new("verify"),
                OsStr::new("--sdk"),
                sdk_arg,
                OsStr::new("--trusted"),
                trusted_arg,
            ],
            &tool_env,
        )
        .map_err(|e| Reject {
            code: "tool-missing",
            detail: format!("start installed tool {}: {e}", p.tool_display.display()),
        })?;
        if !output.status.success() {
            return Err(print_tool_failure(
                "installed tool verify",
                &output,
                "tool-failed",
            ));
        }
        let stdout = String::from_utf8_lossy(&output.stdout);
        if !stdout.contains("M5SDK|verify|status=ok") {
            return Err(print_tool_failure(
                "installed tool verify",
                &output,
                "tool-output-invalid",
            ));
        }
        print!("{}", stdout);
        if !stdout.ends_with('\n') {
            println!();
        }
        println!(
            "CONSUMER|preflight-ok|active={}|config={}|profile={}|tool={}",
            p.active,
            p.manifest.config,
            p.manifest.profile,
            p.tool_display.display()
        );
        return Ok(());
    }

    let source = source.unwrap();
    let source_abs = if source.is_absolute() {
        source
    } else {
        std::env::current_dir()
            .map_err(|e| Reject {
                code: "source-invalid",
                detail: format!("current dir: {e}"),
            })?
            .join(source)
    };
    let mut tool_args = vec![
        OsStr::new("parse"),
        OsStr::new("--sdk"),
        sdk_arg,
        OsStr::new("--trusted"),
        trusted_arg,
        OsStr::new("--source"),
        source_abs.as_os_str(),
    ];
    let cache_os = cache.as_ref().map(|d| d.as_os_str().to_os_string());
    if let Some(dir) = &cache_os {
        tool_args.push(OsStr::new("--cache"));
        tool_args.push(dir);
    }
    let output = run_tool(&p.tool_display, &tool_args, &tool_env).map_err(|e| Reject {
        code: "tool-missing",
        detail: format!("start installed tool {}: {e}", p.tool_display.display()),
    })?;
    if !output.status.success() {
        return Err(print_tool_failure(
            "installed tool parse",
            &output,
            "tool-failed",
        ));
    }
    let stdout = String::from_utf8(output.stdout).map_err(|_| Reject {
        code: "tool-output-invalid",
        detail: "installed tool stdout is not UTF-8".into(),
    })?;
    if let Some(dir) = &cache {
        return check_cache_output(&stdout, &p, &source_abs, dir);
    }
    let driver_overlays = if p.manifest.overlays == "none" {
        ""
    } else {
        p.manifest.overlays.as_str()
    };
    let required = [
        "M5SDK|parse|status=ok".to_string(),
        "IDENTITY|id=generated-auto-av".to_string(),
        format!(
            "LOCKED|config={} profile={} ",
            p.manifest.config, p.manifest.profile
        ),
        format!("overlays={driver_overlays}"),
        "STRICT|rc=".to_string(),
        "OBSERVE|rc=".to_string(),
        "CST\n".to_string(),
        "DIAGS\n".to_string(),
        "AST\n".to_string(),
    ];
    for needle in &required {
        if !stdout.contains(needle) {
            return Err(Reject {
                code: "tool-output-invalid",
                detail: format!("installed tool output missing `{}`", needle.escape_debug()),
            });
        }
    }
    print!("{}", stdout);
    if !stdout.ends_with('\n') {
        println!();
    }
    println!(
        "CONSUMER|ok|active={}|config={}|profile={}|tool={}|source={}",
        p.active,
        p.manifest.config,
        p.manifest.profile,
        p.tool_display.display(),
        source_abs.display()
    );
    Ok(())
}

/// Field value of `key=` inside one `|`-separated tool line.
fn line_field<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let prefix = format!("{key}=");
    line.split('|')
        .find_map(|part| part.strip_prefix(prefix.as_str()))
}

/// PLAN-1459 cache result contract for one cache-aware parse.
fn check_cache_output(
    stdout: &str,
    p: &Preflight,
    source_abs: &Path,
    cache_dir: &Path,
) -> Result<(), Reject> {
    let invalid = |what: &str| Reject {
        code: "tool-output-invalid",
        detail: format!("installed tool cache output missing/invalid: {what}"),
    };
    let cache_line = stdout
        .lines()
        .find(|l| l.starts_with("CACHE|"))
        .ok_or_else(|| invalid("CACHE line"))?
        .to_string();
    let parse_line = stdout
        .lines()
        .find(|l| l.starts_with("M5SDK|parse|"))
        .ok_or_else(|| invalid("M5SDK|parse line"))?
        .to_string();
    if !stdout.contains("M5SDK|verify|status=ok") || !parse_line.contains("status=ok") {
        return Err(invalid("verify/parse status"));
    }
    if !cache_line.contains("status=ok|") {
        return Err(invalid("CACHE status"));
    }
    if !line_field(&cache_line, "visible").is_some() {
        return Err(invalid("visible generation"));
    }
    let action = line_field(&cache_line, "action").ok_or_else(|| invalid("action"))?;
    let producer_calls: u64 = line_field(&cache_line, "producer_calls")
        .ok_or_else(|| invalid("producer_calls"))?
        .parse()
        .map_err(|_| invalid("producer_calls"))?;
    let hit = line_field(&cache_line, "hit").ok_or_else(|| invalid("hit"))?;
    let label = line_field(&parse_line, "cache").ok_or_else(|| invalid("cache label"))?;
    // The hit must come from the real admission: code 0 and no producer call.
    if (hit == "1") != (label == "hit") || (hit == "1" && producer_calls != 0) {
        return Err(invalid("hit/producer_calls agreement"));
    }
    if hit == "1" && line_field(&cache_line, "admit_code") != Some("0") {
        return Err(invalid("admit_code of an admitted record"));
    }
    if hit == "0" && producer_calls != 1 {
        return Err(invalid("producer_calls of a rebuilt record"));
    }
    let node_count;
    if action != "direct" {
        let node_count_field: usize = line_field(&cache_line, "node_count")
            .ok_or_else(|| invalid("node_count"))?
            .parse()
            .map_err(|_| invalid("node_count"))?;
        let mut rows = 0usize;
        let mut in_nodes = false;
        let mut seen_end = false;
        for line in stdout.lines() {
            if line == "NODES" && !in_nodes {
                in_nodes = true;
                continue;
            }
            if in_nodes && line == "ENDNODES" {
                seen_end = true;
                break;
            }
            if in_nodes {
                // `parent|kind|start|end|flags|field`, integers only.
                let mut cols = line.split('|');
                let ok = (0..6).all(|_| cols.next().is_some_and(|c| c.parse::<i64>().is_ok()))
                    && cols.next().is_none();
                if !ok {
                    return Err(invalid("node row shape"));
                }
                rows += 1;
            }
        }
        if !seen_end || rows != node_count_field || rows == 0 {
            return Err(invalid("node rows vs node_count"));
        }
        node_count = rows;
    } else {
        // Diagnostic input: the direct parse result must carry the usual blocks.
        for needle in ["CST\n", "DIAGS\n", "AST\n", "STRICT|rc=-"] {
            if !stdout.contains(needle) {
                return Err(invalid("direct parse sections"));
            }
        }
        node_count = 0;
    }
    print!("{stdout}");
    if !stdout.ends_with('\n') {
        println!();
    }
    println!(
        "CONSUMER|ok|active={}|config={}|profile={}|tool={}|source={}|cache={}|node_count={}|cache_dir={}",
        p.active,
        p.manifest.config,
        p.manifest.profile,
        p.tool_display.display(),
        source_abs.display(),
        label,
        node_count,
        cache_dir.display()
    );
    Ok(())
}
