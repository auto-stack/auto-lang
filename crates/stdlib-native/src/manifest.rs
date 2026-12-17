use crate::discovery::{ResolveTier, ResolvedNativeLib};
use crate::sha256::sha256_file;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::path::{Path, PathBuf};

pub const MANIFEST_SCHEMA_VERSION: u32 = 1;
pub const STDLIB_NATIVE_ABI_VERSION: u32 = 1;
pub const DEFAULT_TOOLCHAIN_VERSION: &str = "0.6.0";
pub const MANIFEST_FILENAME: &str = "manifest.json";
pub const APP_SIBLING_MANIFEST_FILENAME: &str = "stdlib-native.manifest.json";
pub const ENV_STDLIB_NATIVE_DIR: &str = "AUTO_STDLIB_NATIVE_DIR";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NativeLibId {
    Tls,
    Sqlite,
}

impl NativeLibId {
    pub fn id_str(self) -> &'static str {
        match self {
            NativeLibId::Tls => "tls",
            NativeLibId::Sqlite => "sqlite",
        }
    }

    pub fn exports_contract(self) -> &'static str {
        match self {
            NativeLibId::Tls => "ace.tls.stream/1",
            NativeLibId::Sqlite => "ace.sqlite.cabi/1",
        }
    }

    pub fn filename_for_target(self, target_triple: &str) -> &'static str {
        if target_triple.contains("windows") {
            match self {
                NativeLibId::Tls => "ace_tls_stream_provider.dll",
                NativeLibId::Sqlite => "ace_std_sqlite.dll",
            }
        } else if target_triple.contains("apple-darwin") {
            match self {
                NativeLibId::Tls => "libace_tls_stream_provider.dylib",
                NativeLibId::Sqlite => "libace_std_sqlite.dylib",
            }
        } else {
            match self {
                NativeLibId::Tls => "libace_tls_stream_provider.so",
                NativeLibId::Sqlite => "libace_std_sqlite.so",
            }
        }
    }
}

pub fn host_target_triple() -> &'static str {
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        "x86_64-pc-windows-msvc"
    }
    #[cfg(all(target_os = "windows", target_arch = "aarch64"))]
    {
        "aarch64-pc-windows-msvc"
    }
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        "x86_64-unknown-linux-musl"
    }
    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    {
        "aarch64-unknown-linux-musl"
    }
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        "aarch64-apple-darwin"
    }
    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    {
        "x86_64-apple-darwin"
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StdlibNativeManifest {
    pub schema_version: u32,
    pub toolchain_version: String,
    pub target_triple: String,
    pub abi_version: u32,
    pub libraries: Vec<StdlibNativeLibraryEntry>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StdlibNativeLibraryEntry {
    pub id: String,
    pub filename: String,
    pub sha256: String,
    pub size_bytes: u64,
    pub exports_contract: String,
}

#[derive(Debug)]
pub enum StdlibNativeError {
    NotFound {
        id: NativeLibId,
        target: String,
        searched: Vec<PathBuf>,
    },
    InvalidManifest(String),
    TargetMismatch {
        expected: String,
        found: String,
    },
    AbiMismatch {
        expected: u32,
        found: u32,
    },
    UnsafeFilename(String),
    SymlinkForbidden(PathBuf),
    SizeMismatch {
        path: PathBuf,
        expected: u64,
        actual: u64,
    },
    ChecksumMismatch {
        path: PathBuf,
        expected: String,
        actual: String,
    },
    OverrideInvalid(String),
    Io(String),
}

impl fmt::Display for StdlibNativeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StdlibNativeError::NotFound {
                id,
                target,
                searched,
            } => write!(
                f,
                "stdlib-native.not-found: library `{}` for `{target}` not found (searched {} locations)",
                id.id_str(),
                searched.len()
            ),
            StdlibNativeError::InvalidManifest(msg) => {
                write!(f, "stdlib-native.invalid-manifest: {msg}")
            }
            StdlibNativeError::TargetMismatch { expected, found } => {
                write!(f, "stdlib-native.target-mismatch: expected `{expected}`, got `{found}`")
            }
            StdlibNativeError::AbiMismatch { expected, found } => {
                write!(f, "stdlib-native.abi-mismatch: expected ABI v{expected}, got v{found}")
            }
            StdlibNativeError::UnsafeFilename(name) => {
                write!(f, "stdlib-native.unsafe-filename: `{name}`")
            }
            StdlibNativeError::SymlinkForbidden(path) => {
                write!(f, "stdlib-native.symlink-forbidden: {}", path.display())
            }
            StdlibNativeError::SizeMismatch {
                path,
                expected,
                actual,
            } => write!(
                f,
                "stdlib-native.size-mismatch: {} expected {expected} B, got {actual} B",
                path.display()
            ),
            StdlibNativeError::ChecksumMismatch {
                path,
                expected,
                actual,
            } => write!(
                f,
                "stdlib-native.checksum-mismatch: {} expected {expected}, got {actual}",
                path.display()
            ),
            StdlibNativeError::OverrideInvalid(msg) => {
                write!(f, "stdlib-native.override-invalid: {msg}")
            }
            StdlibNativeError::Io(msg) => write!(f, "stdlib-native.io: {msg}"),
        }
    }
}

impl std::error::Error for StdlibNativeError {}

pub fn validate_safe_filename(name: &str) -> Result<(), StdlibNativeError> {
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.contains('/')
        || name.contains('\\')
        || name.contains("..")
        || name.contains(':')
        || name.contains('\0')
    {
        return Err(StdlibNativeError::UnsafeFilename(name.to_string()));
    }
    Ok(())
}

pub fn verify_regular_file_no_symlink(path: &Path) -> Result<u64, StdlibNativeError> {
    let meta = std::fs::symlink_metadata(path)
        .map_err(|e| StdlibNativeError::Io(format!("{}: {e}", path.display())))?;
    if meta.file_type().is_symlink() || !meta.file_type().is_file() {
        return Err(StdlibNativeError::SymlinkForbidden(path.to_path_buf()));
    }
    Ok(meta.len())
}

pub fn read_and_validate_manifest(
    manifest_path: &Path,
    expected_target: &str,
) -> Result<StdlibNativeManifest, StdlibNativeError> {
    verify_regular_file_no_symlink(manifest_path)?;
    let bytes = std::fs::read(manifest_path)
        .map_err(|e| StdlibNativeError::Io(format!("{}: {e}", manifest_path.display())))?;
    let manifest: StdlibNativeManifest = serde_json::from_slice(&bytes).map_err(|e| {
        StdlibNativeError::InvalidManifest(format!("{}: {e}", manifest_path.display()))
    })?;
    if manifest.schema_version != MANIFEST_SCHEMA_VERSION {
        return Err(StdlibNativeError::InvalidManifest(format!(
            "unsupported schema_version {}",
            manifest.schema_version
        )));
    }
    if manifest.target_triple != expected_target {
        return Err(StdlibNativeError::TargetMismatch {
            expected: expected_target.to_string(),
            found: manifest.target_triple,
        });
    }
    if manifest.abi_version != STDLIB_NATIVE_ABI_VERSION {
        return Err(StdlibNativeError::AbiMismatch {
            expected: STDLIB_NATIVE_ABI_VERSION,
            found: manifest.abi_version,
        });
    }
    Ok(manifest)
}

pub fn verify_entry_in_dir(
    pack_dir: &Path,
    entry: &StdlibNativeLibraryEntry,
    abi_version: u32,
    id: NativeLibId,
    tier: ResolveTier,
) -> Result<ResolvedNativeLib, StdlibNativeError> {
    validate_safe_filename(&entry.filename)?;
    let lib_path = pack_dir.join(&entry.filename);
    let actual_size = verify_regular_file_no_symlink(&lib_path)?;
    if actual_size != entry.size_bytes {
        return Err(StdlibNativeError::SizeMismatch {
            path: lib_path,
            expected: entry.size_bytes,
            actual: actual_size,
        });
    }
    let actual_sha = sha256_file(&lib_path)
        .map_err(|e| StdlibNativeError::Io(format!("{}: {e}", lib_path.display())))?;
    if !actual_sha.eq_ignore_ascii_case(&entry.sha256) {
        return Err(StdlibNativeError::ChecksumMismatch {
            path: lib_path,
            expected: entry.sha256.clone(),
            actual: actual_sha,
        });
    }
    Ok(ResolvedNativeLib {
        id,
        path: lib_path,
        sha256: actual_sha,
        abi_version,
        tier,
    })
}

pub fn verify_library_binary_target(
    lib_path: &Path,
    expected_target: &str,
) -> Result<(), StdlibNativeError> {
    use std::io::Read;
    let mut header = [0u8; 20];
    let mut file = std::fs::File::open(lib_path)
        .map_err(|e| StdlibNativeError::Io(format!("{}: {e}", lib_path.display())))?;
    let n = file
        .read(&mut header)
        .map_err(|e| StdlibNativeError::Io(format!("{}: {e}", lib_path.display())))?;
    let h = &header[..n];
    if expected_target.contains("linux") {
        if h.starts_with(b"MZ") {
            return Err(StdlibNativeError::TargetMismatch {
                expected: expected_target.to_string(),
                found: "windows-pe".to_string(),
            });
        }
        if h.starts_with(b"\x7fELF") {
            if h.len() < 20 || h[4] != 2 || h[5] != 1 {
                return Err(StdlibNativeError::TargetMismatch {
                    expected: expected_target.to_string(),
                    found: "non-elf64-le".to_string(),
                });
            }
            let machine = u16::from_le_bytes([h[18], h[19]]);
            let expected_machine = if expected_target.starts_with("aarch64-") {
                Some(183u16)
            } else if expected_target.starts_with("x86_64-") {
                Some(62u16)
            } else {
                None
            };
            if let Some(exp) = expected_machine {
                if machine != exp {
                    return Err(StdlibNativeError::TargetMismatch {
                        expected: expected_target.to_string(),
                        found: format!("elf-machine-{machine}"),
                    });
                }
            }
        }
    } else if expected_target.contains("windows") && h.starts_with(b"\x7fELF") {
        return Err(StdlibNativeError::TargetMismatch {
            expected: expected_target.to_string(),
            found: "linux-elf".to_string(),
        });
    }
    Ok(())
}

pub fn verify_manifest_library(
    pack_dir: &Path,
    manifest_name: &str,
    id: NativeLibId,
    expected_target: &str,
    tier: ResolveTier,
) -> Result<ResolvedNativeLib, StdlibNativeError> {
    let manifest_path = pack_dir.join(manifest_name);
    let manifest = read_and_validate_manifest(&manifest_path, expected_target)?;
    let entry = manifest
        .libraries
        .iter()
        .find(|e| e.id == id.id_str())
        .ok_or_else(|| {
            StdlibNativeError::InvalidManifest(format!(
                "{} missing library entry `{}`",
                manifest_path.display(),
                id.id_str()
            ))
        })?;
    if entry.exports_contract != id.exports_contract() {
        return Err(StdlibNativeError::InvalidManifest(format!(
            "contract mismatch for `{}`: expected `{}`, got `{}`",
            id.id_str(),
            id.exports_contract(),
            entry.exports_contract
        )));
    }
    let resolved = verify_entry_in_dir(pack_dir, entry, manifest.abi_version, id, tier)?;
    verify_library_binary_target(&resolved.path, expected_target)?;
    Ok(resolved)
}
