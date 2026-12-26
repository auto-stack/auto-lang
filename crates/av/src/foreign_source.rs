//! PLAN-1093: prepared foreign providers on the ordinary language-source
//! worker. The provider cdylib is built ONCE in an explicit prepare lane
//! (test-discipline: daily cases never compile) into a provider closure
//! (`<artifact_root>/<provider>.descriptor.json` + the DLL). The worker
//! derives the manifest from the frozen provider source (pure), verifies
//! the prepared artifact identity (stamp + sha256), loads the DLL
//! in-process and runs the checked Auto source through the shared
//! admitted-foreign front door.

#[cfg(any(windows, all(unix, not(target_env = "musl"))))]
use std::path::{Path, PathBuf};

use ace_av_core::abc::encode_abc;
use ace_av_core::av::{execute_console_foreign, CancelFlag, ExecLimits, ExecTrace};
use ace_av_core::contract::ExecOutcome;
#[cfg(any(windows, all(unix, not(target_env = "musl"))))]
use ace_av_core::foreign_exec::{ForeignCallable, ForeignStub};
use ace_av_core::foreign_exec::ForeignStubTable;
use ace_av_core::mir_verify::MirVerifyError;
use ace_av_core::verify_mir;
use ace_core::source::adapter::compile_language_source_with_foreign;
use serde::Deserialize;
use serde_json::{json, Value as Json};

use crate::console_host::ConsoleCapture;

/// The request `foreign` section (declarative: kind + provider; the
/// prepared closure carries every artifact identity).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ForeignSpec {
    /// `rust` | `c`.
    pub kind: String,
    /// Provider id (`f0_text`, or the C header/provider name).
    pub provider: String,
    /// The prepared artifact root (must exist; the run phase never
    /// compiles — missing/stale artifacts are named preparation failures).
    pub artifact_root: String,
}

/// The prepared provider closure written by the explicit prepare lane
/// (frozen source + built DLL identities). Schema-strict.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProviderDescriptor {
    pub schema: String,
    pub kind: String,
    pub provider: String,
    /// SHA-256 hex of the provider DLL the run binds.
    pub artifact_sha256: String,
    /// The frozen provider source: Rust annotated source (rust) or the
    /// annotated header text (c), base64.
    #[serde(default)]
    pub source_b64: Option<String>,
    /// The C provider implementation unit (c only), base64.
    #[serde(default)]
    pub unit_b64: Option<String>,
    /// The prepared manifest JSON (c only — its derivation needs the
    /// real preprocessor, so the manifest rides the closure), base64.
    #[serde(default)]
    pub manifest_b64: Option<String>,
    /// SHA-256 hex of every staged C project source, keyed by file name
    /// (c only; written by the prepare lane — PLAN-1125 provenance).
    #[serde(default)]
    pub source_sha256: Option<std::collections::BTreeMap<String, String>>,
    /// The rustc identity the prepared Rust build used (stamp axis).
    #[serde(default)]
    pub rustc_identity: Option<String>,
    /// The C provider header digest (blake3 hex, c only).
    #[serde(default)]
    pub provider_digest: Option<String>,
    /// DLL file name; defaults to `<provider>.dll` (C) / `f0_text_provider.dll` (rust).
    #[serde(default)]
    pub dll: Option<String>,
    /// Staticlib file name (rust only; defaults to `f0_text_provider.lib`).
    #[serde(default)]
    pub lib: Option<String>,
    /// Build-stamp file name inside `out/` (rust only; defaults to
    /// `f0-build-stamp.txt`). PLAN-1094: the ordinary AV view shares ONE
    /// provider root across registered providers, so a second rust provider
    /// (the py bridge) carries its own stamp file name.
    #[serde(default)]
    pub stamp: Option<String>,
    /// PLAN-1474: optional external Rust crate name for annotation-free
    /// `rust_auto_import::import_rust_auto_for_crate` derivation.
    #[serde(default)]
    pub crate_name: Option<String>,
    /// Optional target triple for `rust_auto_import` derivation.
    #[serde(default)]
    pub target: Option<String>,
    /// Optional interface version for `rust_auto_import` derivation.
    #[serde(default)]
    pub version: Option<String>,
    /// Optional SHA-256 hex of the prepared static archive (`.a`/`.lib`)
    /// verified before Direct AC / A2R linking.
    #[serde(default)]
    pub static_archive_sha256: Option<String>,
}

pub const DESCRIPTOR_SCHEMA: &str = "plan1093.provider-descriptor/1";

fn diag(code: &str, message: impl Into<String>) -> Json {
    json!({"stage":"admit","code":code,"message":message.into()})
}

#[cfg(windows)]
type LibHandle = windows_sys::Win32::Foundation::HMODULE;

#[cfg(all(unix, not(target_env = "musl")))]
type LibHandle = *mut core::ffi::c_void;

#[cfg(windows)]
fn load_library(path: &Path) -> Result<LibHandle, String> {
    let wide: Vec<u16> = path
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let library =
        unsafe { windows_sys::Win32::System::LibraryLoader::LoadLibraryW(wide.as_ptr()) };
    if library.is_null() {
        return Err(format!("LoadLibraryW failed for {}", path.display()));
    }
    Ok(library)
}

#[cfg(windows)]
fn export_of(
    library: LibHandle,
    name: &str,
) -> Result<*const core::ffi::c_void, String> {
    let bytes: Vec<u8> = name.bytes().chain(std::iter::once(0)).collect();
    unsafe { windows_sys::Win32::System::LibraryLoader::GetProcAddress(library, bytes.as_ptr()) }
        .map(|f| f as *const core::ffi::c_void)
        .ok_or_else(|| format!("export `{name}` missing from the provider DLL"))
}

#[cfg(windows)]
fn free_library(library: LibHandle) {
    unsafe {
        windows_sys::Win32::Foundation::FreeLibrary(library as _);
    }
}

#[cfg(all(unix, not(target_env = "musl")))]
unsafe extern "C" {
    fn dlopen(filename: *const core::ffi::c_char, flags: core::ffi::c_int) -> *mut core::ffi::c_void;
    fn dlsym(
        handle: *mut core::ffi::c_void,
        symbol: *const core::ffi::c_char,
    ) -> *mut core::ffi::c_void;
    fn dlclose(handle: *mut core::ffi::c_void) -> core::ffi::c_int;
    fn dlerror() -> *const core::ffi::c_char;
}

#[cfg(all(unix, not(target_env = "musl")))]
fn load_library(path: &Path) -> Result<LibHandle, String> {
    use std::ffi::{CStr, CString};
    use std::os::unix::ffi::OsStrExt;
    const RTLD_NOW: core::ffi::c_int = 2;
    const RTLD_GLOBAL: core::ffi::c_int = 0x100;
    let c_path = CString::new(path.as_os_str().as_bytes())
        .map_err(|_| format!("invalid provider path {}", path.display()))?;
    let library = unsafe { dlopen(c_path.as_ptr(), RTLD_NOW | RTLD_GLOBAL) };
    if library.is_null() {
        let err = unsafe {
            let p = dlerror();
            if p.is_null() {
                "unknown dlopen error".to_string()
            } else {
                CStr::from_ptr(p).to_string_lossy().into_owned()
            }
        };
        return Err(format!("dlopen failed for {}: {err}", path.display()));
    }
    Ok(library)
}

#[cfg(all(unix, not(target_env = "musl")))]
fn export_of(library: LibHandle, name: &str) -> Result<*const core::ffi::c_void, String> {
    use std::ffi::CString;
    let c_name = CString::new(name).map_err(|_| format!("invalid export `{name}`"))?;
    let sym = unsafe { dlsym(library, c_name.as_ptr()) };
    if sym.is_null() {
        return Err(format!("export `{name}` missing from the provider shared object"));
    }
    Ok(sym as *const core::ffi::c_void)
}

#[cfg(all(unix, not(target_env = "musl")))]
fn free_library(library: LibHandle) {
    if !library.is_null() {
        unsafe {
            let _ = dlclose(library);
        }
    }
}

#[cfg(any(windows, all(unix, not(target_env = "musl"))))]
fn provider_read_error(path: &Path, err: std::io::Error) -> Json {
    let code = if err.kind() == std::io::ErrorKind::NotFound {
        "foreign.prepared"
    } else {
        "foreign.artifact"
    };
    diag(code, format!("read artifact {}: {err}", path.display()))
}

#[cfg(any(windows, all(unix, not(target_env = "musl"))))]
fn b64_bytes(value: &str, code: &str) -> Result<Vec<u8>, Json> {
    use base64::Engine as _;
    base64::engine::general_purpose::STANDARD
        .decode(value)
        .map_err(|e| diag(code, format!("{e}")))
}

/// Check the closure for both native linking and in-process loading. An
/// invalid path is a bad artifact even when its destination does not exist.
#[cfg(any(windows, all(unix, not(target_env = "musl"))))]
fn verify_provider_artifact(
    dir: &Path,
    name: &str,
    digest: &str,
) -> Result<(PathBuf, Vec<u8>), Json> {
    use std::path::Component;
    if Path::new(name)
        .components()
        .any(|part| !matches!(part, Component::Normal(_) | Component::CurDir))
    {
        return Err(diag(
            "foreign.artifact",
            format!("provider outside prepared directory: {name}"),
        ));
    }
    let path = dir.join(name);
    let path = path
        .canonicalize()
        .map_err(|e| provider_read_error(&path, e))?;
    let root = dir
        .canonicalize()
        .map_err(|e| diag("foreign.artifact", e.to_string()))?;
    if !path.starts_with(root) {
        return Err(diag(
            "foreign.artifact",
            "provider outside prepared directory",
        ));
    }
    let bytes = std::fs::read(&path).map_err(|e| provider_read_error(&path, e))?;
    let actual = ace_core::runtime_contract::sha256_hex(&bytes);
    if actual != digest {
        return Err(diag(
            "foreign.artifact",
            format!("prepared provider dll sha {actual} != declared {digest}"),
        ));
    }
    Ok((path, bytes))
}

/// Only in-process providers must match the host ABI. Check the same bytes
/// as the digest and pass an absolute path to the loader (no name search).
#[cfg(any(windows, all(unix, not(target_env = "musl"))))]
fn provider_image(dir: &Path, name: &str, digest: &str) -> Result<PathBuf, Json> {
    let (path, bytes) = verify_provider_artifact(dir, name, digest)?;
    if let Some(machine) = process_abi()?.elf_machine() {
        if bytes.len() < 64
            || !bytes.starts_with(b"\x7fELF\x02\x01\x01")
            || bytes[16..18] != 3u16.to_le_bytes()
            || bytes[18..20] != machine.to_le_bytes()
        {
            return Err(diag(
                "foreign.target",
                format!(
                    "expected ELF64 LE ET_DYN machine {machine} for {}",
                    path.display()
                ),
            ));
        }
    }
    Ok(path)
}

#[cfg(any(windows, all(unix, not(target_env = "musl"))))]
fn process_abi() -> Result<ace_foreign_contract::plan::ProviderAbi, Json> {
    ace_foreign_contract::plan::ProviderAbi::current().ok_or_else(|| {
        diag(
            "foreign.platform",
            "unsupported dynamic provider process ABI",
        )
    })
}

/// Resolve the prepared closure for the declared provider.
#[cfg(any(windows, all(unix, not(target_env = "musl"))))]
pub fn load_provider(
    spec: &ForeignSpec,
) -> Result<(ace_foreign_contract::manual::AdmittedForeign, ForeignStubTable), Json> {
    if spec.provider.is_empty() || spec.provider.contains(['/', '\\', ':']) {
        return Err(diag("foreign.prepared", "invalid provider name"));
    }
    let root = Path::new(&spec.artifact_root);
    let descriptor = root.join(format!("{}.descriptor.json", spec.provider));
    let bytes = std::fs::read(&descriptor).map_err(|e| {
        diag(
            "foreign.prepared",
            format!(
                "prepared provider closure missing at {}: {e} (run the prepare lane)",
                descriptor.display()
            ),
        )
    })?;
    let descriptor: ProviderDescriptor = serde_json::from_slice(&bytes)
        .map_err(|e| diag("foreign.prepared", format!("bad provider descriptor: {e}")))?;
    if descriptor.schema != DESCRIPTOR_SCHEMA {
        return Err(diag(
            "foreign.prepared",
            format!("expected {DESCRIPTOR_SCHEMA}, got {}", descriptor.schema),
        ));
    }
    if descriptor.kind != spec.kind || descriptor.provider != spec.provider {
        return Err(diag(
            "foreign.prepared",
            format!(
                "provider descriptor identity mismatch: declared {} {} but closure holds {} {}",
                spec.kind, spec.provider, descriptor.kind, descriptor.provider
            ),
        ));
    }
    match descriptor.kind.as_str() {
        "rust" => load_prepared_rust(&descriptor, root),
        "c" => load_prepared_c(&descriptor, root),
        other => Err(diag("foreign.kind", format!("unknown provider kind {other:?}"))),
    }
}

/// PLAN-1164 T-04: prepared foreign provider artifacts for direct native AC
/// linking (`rust-lld` consumes `import_lib`; the linked PE loads `runtime_dll`
/// staged beside the executable under `runtime_dll_name`). No compilation happens here.
#[cfg(any(windows, all(target_os = "linux", target_env = "gnu")))]
#[derive(Debug, Clone)]
pub struct NativeProviderArtifacts {
    pub admitted: ace_foreign_contract::manual::AdmittedForeign,
    pub import_lib: PathBuf,
    pub runtime_dll: PathBuf,
    pub runtime_dll_name: String,
}

/// PLAN-1164 T-04: verify a prepared foreign provider closure and return its
/// `AdmittedForeign` contract plus static import-lib / runtime DLL paths for
/// direct native AC linking. Reuses the exact AV descriptor/stamp/SHA checks
/// without loading the library into the worker process. A GNU Linux build
/// host can therefore prepare a different architecture's static link inputs.
#[cfg(any(windows, all(target_os = "linux", target_env = "gnu")))]
pub fn load_provider_for_native(spec: &ForeignSpec) -> Result<NativeProviderArtifacts, Json> {
    let root = Path::new(&spec.artifact_root);
    let descriptor_path = root.join(format!("{}.descriptor.json", spec.provider));
    let bytes = std::fs::read(&descriptor_path).map_err(|e| {
        diag(
            "foreign.prepared",
            format!(
                "prepared provider closure missing at {}: {e} (run the prepare lane)",
                descriptor_path.display()
            ),
        )
    })?;
    let descriptor: ProviderDescriptor = serde_json::from_slice(&bytes)
        .map_err(|e| diag("foreign.prepared", format!("bad provider descriptor: {e}")))?;
    if descriptor.schema != DESCRIPTOR_SCHEMA {
        return Err(diag(
            "foreign.prepared",
            format!("expected {DESCRIPTOR_SCHEMA}, got {}", descriptor.schema),
        ));
    }
    if descriptor.kind != spec.kind || descriptor.provider != spec.provider {
        return Err(diag(
            "foreign.prepared",
            format!(
                "provider descriptor identity mismatch: declared {} {} but closure holds {} {}",
                spec.kind, spec.provider, descriptor.kind, descriptor.provider
            ),
        ));
    }
    match descriptor.kind.as_str() {
        "rust" => {
            let source_bytes = descriptor
                .source_b64
                .as_deref()
                .ok_or_else(|| diag("foreign.prepared", "rust provider closure lacks its source"))?;
            let provider_source = String::from_utf8(b64_bytes(source_bytes, "foreign.source")?)
                .map_err(|e| diag("foreign.source", format!("{e}")))?;
            let (manifest, shim_source, manual, provider_digest, shim_digest) =
                if let Some(crate_name) = descriptor.crate_name.as_deref() {
                    let mut cfg =
                        auto_bindgen::rust_auto_import::RustAutoImportConfig::new(&descriptor.provider);
                    if let Some(v) = &descriptor.version {
                        cfg.version = v.clone();
                    }
                    if let Some(t) = &descriptor.target {
                        cfg.target = t.clone();
                    }
                    let imported = auto_bindgen::rust_auto_import::import_rust_auto_for_crate(
                        &provider_source,
                        crate_name,
                        &cfg,
                    )
                    .map_err(|e| diag("foreign.import", format!("{}: {}", e.code, e.message)))?;
                    let provider_digest = auto_bindgen::rust_import::provider_digest(&provider_source);
                    let shim_digest = auto_bindgen::rust_import::shim_digest(&imported.shim_source);
                    (
                        imported.manifest,
                        imported.shim_source,
                        imported.manual,
                        provider_digest,
                        shim_digest,
                    )
                } else {
                    let manifest = auto_bindgen::rust_import::import(&provider_source)
                        .map_err(|e| diag("foreign.import", format!("{}: {}", e.code, e.message)))?;
                    let shim_source = auto_bindgen::rust_import::generate_shim(&manifest);
                    let provider_digest = auto_bindgen::rust_import::provider_digest(&provider_source);
                    let shim_digest = auto_bindgen::rust_import::shim_digest(&shim_source);
                    let expected = match manifest.target.as_str() {
                        auto_bindgen::rust_import::F0_LINUX_TARGET => {
                            auto_bindgen::rust_import::F0_LINUX_TARGET
                        }
                        ace_foreign_contract::plan::LINUX_ARM_TARGET => {
                            ace_foreign_contract::plan::LINUX_ARM_TARGET
                        }
                        _ => auto_bindgen::rust_import::F0_TARGET,
                    };
                    let manual = auto_bindgen::rust_import::to_manual_manifest_for_target(
                        &manifest,
                        "f0-rust-provider/1",
                        &provider_digest,
                        &shim_digest,
                        expected,
                    )
                    .map_err(|e| diag("foreign.manifest", e))?;
                    (manifest, shim_source, manual, provider_digest, shim_digest)
                };
            let _ = &shim_source;
            let rustc_identity = descriptor.rustc_identity.as_deref().ok_or_else(|| {
                diag(
                    "foreign.prepared",
                    "rust provider closure lacks a rustc identity",
                )
            })?;
            let dll_name = descriptor
                .dll
                .clone()
                .unwrap_or_else(|| "f0_text_provider.dll".to_string());
            let lib_name = descriptor
                .lib
                .clone()
                .unwrap_or_else(|| "f0_text_provider.lib".to_string());
            let stamp_name = descriptor
                .stamp
                .clone()
                .unwrap_or_else(|| "f0-build-stamp.txt".to_string());
            let out = root.join("out");
            let stamp_path = out.join(&stamp_name);
            let stamp = format!("{provider_digest}\n{shim_digest}\n{rustc_identity}\n");
            let dll = out.join(&dll_name);
            let dll_import_lib = out.join(format!("{dll_name}.lib"));
            let lib = if dll_import_lib.is_file() {
                dll_import_lib
            } else {
                out.join(&lib_name)
            };
            let prepared = stamp_path.is_file()
                && std::fs::read_to_string(&stamp_path)
                    .map(|s| s == stamp)
                    .unwrap_or(false)
                && dll.is_file()
                && lib.is_file();
            if !prepared {
                return Err(diag(
                    "foreign.prepared",
                    format!(
                        "prepared Rust provider missing or stale at {} (run the prepare lane)",
                        out.display()
                    ),
                ));
            }
            verify_provider_artifact(&out, &dll_name, &descriptor.artifact_sha256)?;
            if let Some(expected_lib_sha) = descriptor.static_archive_sha256.as_deref() {
                let lib_file = lib
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(&lib_name);
                verify_provider_artifact(&out, lib_file, expected_lib_sha)?;
            }
            let authority = ace_foreign_contract::manual::HostAuthority {
                review_id: manual.review_id.clone(),
                contract_digest: manual
                    .contract_digest()
                    .map_err(|e| diag("foreign.manifest", e))?,
                provider: manual.provider.clone(),
                provider_digest,
                header_digest: manual.header_digest.clone(),
                physical_table_digest: manual.physical_table_digest.clone(),
                target: manual.target.clone(),
                capabilities: manual.facts.capabilities.iter().cloned().collect(),
                available_symbols: manifest.functions.iter().map(|f| f.export.clone()).collect(),
                binding_generation: 1,
            };
            let admitted = manual
                .admit(&authority)
                .map_err(|e| diag("foreign.admit", e))?;
            Ok(NativeProviderArtifacts {
                admitted,
                import_lib: lib,
                runtime_dll: dll,
                runtime_dll_name: dll_name,
            })
        }
        "c" => {
            let manifest_b64 = descriptor
                .manifest_b64
                .as_deref()
                .ok_or_else(|| diag("foreign.prepared", "c provider closure lacks its manifest"))?;
            let manifest: ace_foreign_contract::manual::ManualManifest =
                serde_json::from_slice(&b64_bytes(manifest_b64, "foreign.manifest")?)
                    .map_err(|e| diag("foreign.manifest", format!("{e}")))?;
            if manifest.provider != descriptor.provider {
                return Err(diag(
                    "foreign.identity",
                    format!(
                        "prepared C manifest declares provider `{}` but the closure is `{}`",
                        manifest.provider, descriptor.provider
                    ),
                ));
            }
            let dll_name = descriptor
                .dll
                .clone()
                .unwrap_or_else(|| format!("{}.dll", descriptor.provider));
            let dll = PathBuf::from(root).join(&dll_name);
            verify_provider_artifact(root, &dll_name, &descriptor.artifact_sha256)?;
            let lib_name = descriptor
                .lib
                .clone()
                .unwrap_or_else(|| format!("{}.lib", descriptor.provider));
            let lib = PathBuf::from(root).join(&lib_name);
            if !lib.is_file() {
                return Err(diag(
                    "foreign.prepared",
                    format!(
                        "prepared C provider import library missing at {} (run the prepare lane)",
                        lib.display()
                    ),
                ));
            }
            let provider_digest = descriptor
                .provider_digest
                .clone()
                .ok_or_else(|| diag("foreign.prepared", "c provider closure lacks a header digest"))?;
            let header = descriptor
                .source_b64
                .as_deref()
                .ok_or_else(|| diag("foreign.prepared", "c provider closure lacks its header source"))?;
            let header_source = b64_bytes(header, "foreign.source")?;
            if ace_foreign_contract::blake3_hex(&header_source) != provider_digest {
                return Err(diag(
                    "foreign.identity",
                    format!(
                        "prepared C header source hashes to {} but the closure declares {provider_digest}",
                        ace_foreign_contract::blake3_hex(&header_source)
                    ),
                ));
            }
            let authority = ace_foreign_contract::manual::HostAuthority {
                review_id: manifest.review_id.clone(),
                contract_digest: manifest
                    .contract_digest()
                    .map_err(|e| diag("foreign.manifest", e))?,
                provider: manifest.provider.clone(),
                provider_digest,
                header_digest: manifest.header_digest.clone(),
                physical_table_digest: manifest.physical_table_digest.clone(),
                target: manifest.target.clone(),
                capabilities: manifest.facts.capabilities.iter().cloned().collect(),
                available_symbols: manifest.facts.functions.iter().map(|f| f.symbol.clone()).collect(),
                binding_generation: 1,
            };
            let admitted = manifest
                .admit(&authority)
                .map_err(|e| diag("foreign.admit", e))?;
            Ok(NativeProviderArtifacts {
                admitted,
                import_lib: lib,
                runtime_dll: dll,
                runtime_dll_name: format!("{}_provider.dll", descriptor.provider),
            })
        }
        other => Err(diag("foreign.kind", format!("unknown provider kind {other:?}"))),
    }
}

/// Prepared providers require either Windows LoadLibrary or Linux glibc dlopen.
#[cfg(not(any(windows, all(unix, not(target_env = "musl")))))]
pub fn load_provider(
    _spec: &ForeignSpec,
) -> Result<(ace_foreign_contract::manual::AdmittedForeign, ForeignStubTable), Json> {
    Err(diag(
        "foreign.platform",
        "prepared foreign providers require the Windows DLL loader or Linux glibc dlopen",
    ))
}

/// Derive the Rust provider manifest from the frozen source (pure) and
/// load the PREPARED cdylib (stamp + sha verified; no compiler here).
#[cfg(any(windows, all(unix, not(target_env = "musl"))))]
fn load_prepared_rust(
    descriptor: &ProviderDescriptor,
    root: &Path,
) -> Result<(ace_foreign_contract::manual::AdmittedForeign, ForeignStubTable), Json> {
    let source_bytes = descriptor
        .source_b64
        .as_deref()
        .ok_or_else(|| diag("foreign.prepared", "rust provider closure lacks its source"))?;
    let provider_source =
        String::from_utf8(b64_bytes(source_bytes, "foreign.source")?)
            .map_err(|e| diag("foreign.source", format!("{e}")))?;
    let expected_target = process_abi()?.target();
    let (manifest, manual, provider_digest, shim_digest) =
        if let Some(crate_name) = descriptor.crate_name.as_deref() {
            let mut cfg =
                auto_bindgen::rust_auto_import::RustAutoImportConfig::new(&descriptor.provider);
            if let Some(v) = &descriptor.version {
                cfg.version = v.clone();
            }
            cfg.target = descriptor
                .target
                .clone()
                .unwrap_or_else(|| expected_target.to_string());
            if cfg.target != expected_target {
                return Err(diag(
                    "foreign.manifest",
                    format!(
                        "provider target `{}` does not match host `{expected_target}`",
                        cfg.target
                    ),
                ));
            }
            let imported = auto_bindgen::rust_auto_import::import_rust_auto_for_crate(
                &provider_source,
                crate_name,
                &cfg,
            )
            .map_err(|e| diag("foreign.import", format!("{}: {}", e.code, e.message)))?;
            let provider_digest = auto_bindgen::rust_import::provider_digest(&provider_source);
            let shim_digest = auto_bindgen::rust_import::shim_digest(&imported.shim_source);
            (
                imported.manifest,
                imported.manual,
                provider_digest,
                shim_digest,
            )
        } else {
            let manifest = auto_bindgen::rust_import::import(&provider_source)
                .map_err(|e| diag("foreign.import", format!("{}: {}", e.code, e.message)))?;
            if manifest.target != expected_target {
                return Err(diag(
                    "foreign.manifest",
                    format!(
                        "provider target `{}` does not match host `{expected_target}`",
                        manifest.target
                    ),
                ));
            }
            let shim_source = auto_bindgen::rust_import::generate_shim(&manifest);
            let provider_digest = auto_bindgen::rust_import::provider_digest(&provider_source);
            let shim_digest = auto_bindgen::rust_import::shim_digest(&shim_source);
            let manual = auto_bindgen::rust_import::to_manual_manifest_for_target(
                &manifest,
                "f0-rust-provider/1",
                &provider_digest,
                &shim_digest,
                expected_target,
            )
            .map_err(|e| diag("foreign.manifest", e))?;
            (manifest, manual, provider_digest, shim_digest)
        };
    let rustc_identity = descriptor.rustc_identity.as_deref().ok_or_else(|| {
        diag(
            "foreign.prepared",
            "rust provider closure lacks a rustc identity",
        )
    })?;
    let dll_name = descriptor.dll.clone().unwrap_or_else(|| {
        if cfg!(windows) {
            "f0_text_provider.dll"
        } else {
            "libf0_text_provider.so"
        }
        .to_string()
    });
    #[cfg_attr(not(windows), allow(unused_variables))]
    let lib_name = descriptor
        .lib
        .clone()
        .unwrap_or_else(|| "f0_text_provider.lib".to_string());
    let stamp_name = descriptor
        .stamp
        .clone()
        .unwrap_or_else(|| "f0-build-stamp.txt".to_string());
    let out = root.join("out");
    let stamp_path = out.join(&stamp_name);
    let stamp = format!("{provider_digest}\n{shim_digest}\n{rustc_identity}\n");
    #[cfg(windows)]
    let has_import_lib = out.join(&lib_name).is_file();
    #[cfg(not(windows))]
    let has_import_lib = true;
    let prepared = stamp_path.is_file()
        && std::fs::read_to_string(&stamp_path)
            .map(|s| s == stamp)
            .unwrap_or(false)
        && out.join(&dll_name).is_file()
        && has_import_lib;
    if !prepared {
        return Err(diag(
            "foreign.prepared",
            format!(
                "prepared Rust provider missing or stale at {} (run the prepare lane)",
                out.display()
            ),
        ));
    }
    if manifest.provider != descriptor.provider {
        return Err(diag(
            "foreign.identity",
            "Rust source provider identity mismatch",
        ));
    }
    let dll = provider_image(&out, &dll_name, &descriptor.artifact_sha256)?;
    let authority = ace_foreign_contract::manual::HostAuthority {
        review_id: manual.review_id.clone(),
        contract_digest: manual
            .contract_digest()
            .map_err(|e| diag("foreign.manifest", e))?,
        provider: manual.provider.clone(),
        provider_digest,
        header_digest: manual.header_digest.clone(),
        physical_table_digest: manual.physical_table_digest.clone(),
        target: manual.target.clone(),
        capabilities: manual.facts.capabilities.iter().cloned().collect(),
        available_symbols: manifest
            .functions
            .iter()
            .map(|f| f.export.clone())
            .collect(),
        binding_generation: 1,
    };
    let admitted = manual
        .clone()
        .admit(&authority)
        .map_err(|e| diag("foreign.admit", e))?;
    let library = load_library(&dll).map_err(diag_wrap("foreign.load"))?;
    let lease = std::sync::Arc::new(PreparedLibrary(library));
    let mut table = ForeignStubTable::new(1);
    table.pin_code_image(lease.clone());
    unsafe { bind_rust_exports(library, &manifest, &manual, 1, &mut table) }
        .map_err(diag_wrap("foreign.load"))?;
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    if manual.facts.functions.iter().any(|f| {
        use ace_foreign_contract::resource::{CallbackMode, ResKind};
        f.resource.as_ref().is_some_and(|sig| {
            sig.params.iter().any(
                |p| matches!(p, ResKind::GeneralCallback(cb) if cb.mode == CallbackMode::Storable),
            )
        })
    }) {
        // Generated async Rust shims complete inline. Only a storable
        // callback can outlive this table.
        pin_background(lease);
    }
    Ok((admitted, table))
}

#[cfg(any(windows, all(unix, not(target_env = "musl"))))]
#[derive(Debug)]
struct PreparedLibrary(LibHandle);

// A loaded dynamic library reference may be held and freed on any worker thread.
#[cfg(any(windows, all(unix, not(target_env = "musl"))))]
unsafe impl Send for PreparedLibrary {}
#[cfg(any(windows, all(unix, not(target_env = "musl"))))]
unsafe impl Sync for PreparedLibrary {}

#[cfg(any(windows, all(unix, not(target_env = "musl"))))]
impl Drop for PreparedLibrary {
    fn drop(&mut self) {
        free_library(self.0);
    }
}

/// Populate the checked Rust provider table from a generated shim.
///
/// # Safety
/// `library` must be the pinned image built from the checked `manifest` and
/// its generated C shim. The table must keep that image leased through the
/// lifetime of every bound entry.
#[cfg(any(windows, all(unix, not(target_env = "musl"))))]
pub unsafe fn bind_rust_exports(
    library: LibHandle,
    manifest: &auto_bindgen::rust_import::RustProviderManifest,
    manual: &ace_foreign_contract::manual::ManualManifest,
    generation: u64,
    table: &mut ForeignStubTable,
) -> Result<(), String> {
    bind_rust_exports_with(
        |name| export_of(library, name),
        manifest,
        manual,
        generation,
        table,
    )
}

/// Populate the checked Rust provider table using an arbitrary symbol resolver
/// (either `dlsym`/`GetProcAddress` for a loaded cdylib or an in-process
/// static symbol lookup).
pub unsafe fn bind_rust_exports_with<F>(
    mut resolve: F,
    manifest: &auto_bindgen::rust_import::RustProviderManifest,
    manual: &ace_foreign_contract::manual::ManualManifest,
    generation: u64,
    table: &mut ForeignStubTable,
) -> Result<(), String>
where
    F: FnMut(&str) -> Result<*const core::ffi::c_void, String>,
{
    bind_rust_panic_flag_with(&mut resolve, table)?;
    for f in &manifest.functions {
        let sym = resolve(&f.export)?;
        // PLAN-967 T-11: mixed view+scalar frames select their callable
        // by the PARAM SHAPE + form (view first, then i32 lanes).
        let view_first = matches!(
            f.params.first(),
            Some(auto_bindgen::rust_import::RustParam::ViewUtf8)
                | Some(auto_bindgen::rust_import::RustParam::FrameCall)
        );
        let has_out_bytes = f
            .params
            .iter()
            .any(|p| matches!(p, auto_bindgen::rust_import::RustParam::OutBytes));
        let only_out_bytes = f.params.len() == 1 && has_out_bytes;
        let scalars = f
            .params
            .iter()
            .filter(|p| matches!(p, auto_bindgen::rust_import::RustParam::I32))
            .count();
        use auto_bindgen::rust_import::{RustCompletion, RustFnForm, RustParam};
        let callable = if matches!(
            f.completion,
            Some(RustCompletion::Event | RustCompletion::EventUnit | RustCompletion::EventView)
        ) {
            // PLAN-1007 C01: a provider-completed job. The export only
            // starts it; the provider completes the port from its thread.
            if f.params.first() != Some(&RustParam::EventCtx)
                || f.params.get(1) != Some(&RustParam::EventPort)
                || f.form != RustFnForm::PureI32
                || f.owned.is_some()
                || f.frame.is_some()
            {
                return Err(format!(
                    "foreign.signature: invalid Rust event export {}",
                    f.export
                ));
            }
            ace_av_core::foreign_exec::ForeignCallable::Event {
                start: unsafe {
                    std::mem::transmute::<_, ace_av_core::foreign_exec::EventStartFn>(sym)
                },
            }
        } else if let Some(mode) = f.completion {
            if f.params != [RustParam::I32]
                || f.form != RustFnForm::PureI32
                || f.owned.is_some()
                || f.frame.is_some()
            {
                return Err(format!(
                    "foreign.signature: invalid Rust completion export {}",
                    f.export
                ));
            }
            ace_av_core::foreign_exec::ForeignCallable::Completion {
                call: unsafe {
                    std::mem::transmute::<_, ace_av_core::foreign_exec::CompletionI32Fn>(sym)
                },
                asynchronous: mode == RustCompletion::Async,
            }
        } else if f.params.contains(&RustParam::Callback) {
            if f.params != [RustParam::Callback, RustParam::I32, RustParam::I32]
                || f.form != RustFnForm::PureI32
                || f.owned.is_some()
                || f.frame.is_some()
            {
                return Err(format!(
                    "foreign.signature: invalid Rust callback export {}",
                    f.export
                ));
            }
            ace_av_core::foreign_exec::ForeignCallable::Callback(unsafe {
                std::mem::transmute::<_, ace_av_core::foreign_exec::CallbackI32Fn>(sym)
            })
        } else if let Some(owned) = &f.owned {
            use ace_av_core::foreign_exec::{ForeignCallable, OwnedCall, OwnedHandleFn, OwnedOpen};
            use auto_bindgen::rust_import::RustOwnedRole;

            let (class, close) = manifest
                .owned_close(&owned.type_name)
                .ok_or_else(|| format!("missing close export for {}", owned.type_name))?;
            let close = resolve(close)?;
            // Every export was generated from the importer-checked Rust
            // signature; its physical C function type is fixed by the role.
            let close: OwnedHandleFn = unsafe { std::mem::transmute(close) };
            let operation = match owned.role {
                RustOwnedRole::OpenText => OwnedCall::Open {
                    start: OwnedOpen::Text(unsafe { std::mem::transmute(sym) }),
                    close,
                    class,
                },
                RustOwnedRole::OpenI32 => OwnedCall::Open {
                    start: OwnedOpen::I32(unsafe { std::mem::transmute(sym) }),
                    close,
                    class,
                },
                RustOwnedRole::OpenUnit => OwnedCall::Open {
                    start: OwnedOpen::Unit(unsafe { std::mem::transmute(sym) }),
                    close,
                    class,
                },
                RustOwnedRole::Borrow => OwnedCall::Borrow {
                    call: unsafe { std::mem::transmute(sym) },
                    class,
                },
                RustOwnedRole::Close => OwnedCall::Close { call: close, class },
            };
            ForeignCallable::Owned(operation)
        } else {
            let views = f
                .params
                .iter()
                .filter(|p| matches!(p, RustParam::ViewUtf8))
                .count();
            let frame_call = f.params.contains(&RustParam::FrameCall);
            let only_legacy_params = f.params.iter().all(|p| {
                matches!(
                    p,
                    RustParam::ViewUtf8
                        | RustParam::FrameCall
                        | RustParam::I32
                        | RustParam::Bool
                        | RustParam::OutBytes
                )
            });
            let mut matched_sig = manual
                .facts
                .functions
                .iter()
                .find(|mf| mf.symbol == f.export)
                .and_then(|mf| mf.resource.as_ref());
            let has_ffi2b = matched_sig
                .as_ref()
                .is_some_and(|s| {
                    s.typed_handles
                        || s.structured_error.is_some()
                        || s.general_callbacks
                        || s.typed_slices
                        || s.async_completion
                });
            let legacy_leading_scalars =
                !has_ffi2b && only_legacy_params && ((views == 1 && view_first) || frame_call);
            match &f.form {
                auto_bindgen::rust_import::RustFnForm::PureI32
                    if view_first && has_out_bytes && scalars == 0 && f.params.len() == 2 =>
                unsafe {
                    ace_av_core::foreign_exec::ForeignCallable::ViewOutBytesToI32(
                        std::mem::transmute::<
                            _,
                            unsafe extern "C" fn(*const u8, u64, *mut u8, u64) -> i32,
                        >(sym),
                    )
                },
                auto_bindgen::rust_import::RustFnForm::PureI32 if only_out_bytes => unsafe {
                    ace_av_core::foreign_exec::ForeignCallable::OutBytesToI32(
                        std::mem::transmute::<_, unsafe extern "C" fn(*mut u8, u64) -> i32>(sym),
                    )
                },
                auto_bindgen::rust_import::RustFnForm::PureI32
                    if legacy_leading_scalars && !has_out_bytes && scalars == 2 =>
                unsafe {
                    ace_av_core::foreign_exec::ForeignCallable::ViewI32I32ToI32(
                        std::mem::transmute::<
                            _,
                            unsafe extern "C" fn(*const u8, u64, i32, i32) -> i32,
                        >(sym),
                    )
                },
                auto_bindgen::rust_import::RustFnForm::PureI32
                    if legacy_leading_scalars && !has_out_bytes && scalars == 1 =>
                unsafe {
                    ace_av_core::foreign_exec::ForeignCallable::ViewI32ToI32(
                        std::mem::transmute::<
                            _,
                            unsafe extern "C" fn(*const u8, u64, i32) -> i32,
                        >(sym),
                    )
                },
                auto_bindgen::rust_import::RustFnForm::PureI32
                    if legacy_leading_scalars && !has_out_bytes && scalars == 0 && f.params.len() == 1 =>
                unsafe {
                    ace_av_core::foreign_exec::ForeignCallable::PureI32(std::mem::transmute::<
                        _,
                        unsafe extern "C" fn(*const u8, u64) -> i32,
                    >(sym))
                },
                auto_bindgen::rust_import::RustFnForm::PureBool
                    if legacy_leading_scalars && !has_out_bytes && scalars == 1 =>
                unsafe {
                    ace_av_core::foreign_exec::ForeignCallable::ViewI32ToBool(
                        std::mem::transmute::<_, unsafe extern "C" fn(*const u8, u64, i32) -> u8>(
                            sym,
                        ),
                    )
                },
                auto_bindgen::rust_import::RustFnForm::PureBool
                    if legacy_leading_scalars && !has_out_bytes && scalars == 0 && f.params.len() == 1 =>
                unsafe {
                    ace_av_core::foreign_exec::ForeignCallable::PureBool(std::mem::transmute::<
                        _,
                        unsafe extern "C" fn(*const u8, u64) -> u8,
                    >(sym))
                },
                auto_bindgen::rust_import::RustFnForm::FallibleI32 { .. }
                    if legacy_leading_scalars && !has_out_bytes && scalars == 1 =>
                unsafe {
                    ace_av_core::foreign_exec::ForeignCallable::ViewI32FallibleI32(
                        std::mem::transmute::<
                            _,
                            unsafe extern "C" fn(*const u8, u64, i32, *mut i32) -> i32,
                        >(sym),
                    )
                },
                auto_bindgen::rust_import::RustFnForm::FallibleI32 { .. }
                    if legacy_leading_scalars && !has_out_bytes && scalars == 0 && f.params.len() == 1 =>
                unsafe {
                    ace_av_core::foreign_exec::ForeignCallable::FallibleOutI32(
                        std::mem::transmute::<
                            _,
                            unsafe extern "C" fn(*const u8, u64, *mut i32) -> i32,
                        >(sym),
                    )
                },
                _ => {
                    let Some(sig) = matched_sig.take() else {
                        return Err(format!("foreign.signature: missing ResourceSig for {}", f.export));
                    };
                    if !ace_av_core::foreign_exec::is_dynamic_admissible(sig) {
                        return Err(format!(
                            "foreign.unsupported-shape: `{}` has signature outside dynamic dispatch domain",
                            f.export
                        ));
                    }
                    ace_av_core::foreign_exec::ForeignCallable::Dynamic(
                        ace_av_core::foreign_exec::DynamicCallable {
                            addr: sym as usize,
                            sig_hash: ace_av_core::foreign_exec::resource_sig_hash(sig),
                        },
                    )
                }
            }
        };
        table
            .insert(ace_av_core::foreign_exec::ForeignStub {
                provider: manifest.provider.clone(),
                symbol: f.export.clone(),
                content_version: manual.facts.content_version.clone(),
                generation,
                callable,
                frame: f.frame.is_some(),
            })
            .map_err(|e| e.to_string())?;
    }
    let manifest_exports: std::collections::BTreeSet<&str> = manifest
        .functions
        .iter()
        .map(|f| f.export.as_str())
        .collect();
    for fact in &manual.facts.functions {
        if manifest_exports.contains(fact.symbol.as_str()) {
            continue;
        }
        let sym = resolve(&fact.symbol)?;
        let Some(sig) = fact.resource.as_ref() else {
            return Err(format!(
                "foreign.signature: missing ResourceSig for {}",
                fact.symbol
            ));
        };
        if !ace_av_core::foreign_exec::is_dynamic_admissible(sig) {
            return Err(format!(
                "foreign.unsupported-shape: `{}` has signature outside dynamic dispatch domain",
                fact.symbol
            ));
        }
        table
            .insert(ace_av_core::foreign_exec::ForeignStub {
                provider: manual.provider.clone(),
                symbol: fact.symbol.clone(),
                content_version: manual.facts.content_version.clone(),
                generation,
                callable: ace_av_core::foreign_exec::ForeignCallable::Dynamic(
                    ace_av_core::foreign_exec::DynamicCallable {
                        addr: sym as usize,
                        sig_hash: ace_av_core::foreign_exec::resource_sig_hash(sig),
                    },
                ),
                frame: false,
            })
            .map_err(|e| e.to_string())?;
    }
    register_handle_drop_symbols_with(&mut resolve, &manual.provider, manual, table)?;
    Ok(())
}

/// Load a prepared C provider closure (manifest JSON + DLL) and map its
/// entries onto the AV stub table. The physical param shapes live in the
/// resource signature; the frozen domain admits the ViewText scalar pair.
#[cfg(any(windows, all(unix, not(target_env = "musl"))))]
fn load_prepared_c(
    descriptor: &ProviderDescriptor,
    root: &Path,
) -> Result<(ace_foreign_contract::manual::AdmittedForeign, ForeignStubTable), Json> {
    let manifest_b64 = descriptor
        .manifest_b64
        .as_deref()
        .ok_or_else(|| diag("foreign.prepared", "c provider closure lacks its manifest"))?;
    let manifest: ace_foreign_contract::manual::ManualManifest =
        serde_json::from_slice(&b64_bytes(manifest_b64, "foreign.manifest")?)
            .map_err(|e| diag("foreign.manifest", format!("{e}")))?;
    if manifest.provider != descriptor.provider {
        return Err(diag(
            "foreign.identity",
            format!(
                "prepared C manifest declares provider `{}` but the closure is `{}`",
                manifest.provider, descriptor.provider
            ),
        ));
    }
    let dll_name = descriptor.dll.clone().unwrap_or_else(|| {
        if cfg!(windows) {
            format!("{}.dll", descriptor.provider)
        } else {
            format!("lib{}.so", descriptor.provider)
        }
    });
    let dll = provider_image(root, &dll_name, &descriptor.artifact_sha256)?;
    let provider_digest = descriptor
        .provider_digest
        .clone()
        .ok_or_else(|| diag("foreign.prepared", "c provider closure lacks a header digest"))?;
    // PLAN-1125: the admitted header digest is bound to the closure's own
    // frozen header source — a descriptor cannot vouch for a digest that
    // another header produced.
    let header = descriptor
        .source_b64
        .as_deref()
        .ok_or_else(|| diag("foreign.prepared", "c provider closure lacks its header source"))?;
    let header_source = b64_bytes(header, "foreign.source")?;
    if ace_foreign_contract::blake3_hex(&header_source) != provider_digest {
        return Err(diag(
            "foreign.identity",
            format!(
                "prepared C header source hashes to {} but the closure declares {provider_digest}",
                ace_foreign_contract::blake3_hex(&header_source)
            ),
        ));
    }
    let header_text = std::str::from_utf8(&header_source)
        .map_err(|e| diag("foreign.source", format!("header is not utf-8: {e}")))?;
    let expected_target = process_abi()?.target();
    let parsed_header =
        auto_bindgen::c_import::parse_provider_header_for_target(header_text, expected_target)
            .map_err(|e| diag("foreign.manifest", format!("{}: {}", e.code, e.message)))?;
    if parsed_header.name != descriptor.provider {
        return Err(diag(
            "foreign.identity",
            "C header provider identity mismatch",
        ));
    }
    if manifest.target != expected_target {
        return Err(diag(
            "foreign.manifest",
            format!(
                "provider target `{}` does not match host `{expected_target}`",
                manifest.target
            ),
        ));
    }
    let authority = ace_foreign_contract::manual::HostAuthority {
        review_id: manifest.review_id.clone(),
        contract_digest: manifest
            .contract_digest()
            .map_err(|e| diag("foreign.manifest", e))?,
        provider: manifest.provider.clone(),
        provider_digest,
        header_digest: manifest.header_digest.clone(),
        physical_table_digest: manifest.physical_table_digest.clone(),
        target: manifest.target.clone(),
        capabilities: manifest.facts.capabilities.iter().cloned().collect(),
        available_symbols: manifest.facts.functions.iter().map(|f| f.symbol.clone()).collect(),
        binding_generation: 1,
    };
    let admitted = manifest
        .clone()
        .admit(&authority)
        .map_err(|e| diag("foreign.admit", e))?;
    let library = load_library(&dll).map_err(diag_wrap("foreign.load"))?;
    let lease = std::sync::Arc::new(PreparedLibrary(library));
    let mut table = ForeignStubTable::new(1);
    table.pin_code_image(lease.clone());
    for f in &manifest.facts.functions {
        let sig = f.resource.as_ref().ok_or_else(|| {
            diag(
                "foreign.unsupported-shape",
                format!("{} lacks a resource signature", f.symbol),
            )
        })?;
        let callable = match (&sig.params[..], &sig.form) {
            (
                [ace_foreign_contract::resource::ResKind::ViewText],
                ace_foreign_contract::resource::ResourceForm::Pure {
                    ret: ace_foreign_contract::resource::ResOut::I32,
                },
            ) => unsafe {
                ForeignCallable::PureI32(std::mem::transmute::<
                    _,
                    unsafe extern "C" fn(*const u8, u64) -> i32,
                >(
                    export_of(library, &f.symbol).map_err(diag_wrap("foreign.load"))?,
                ))
            },
            (
                [ace_foreign_contract::resource::ResKind::ViewText],
                ace_foreign_contract::resource::ResourceForm::Pure {
                    ret: ace_foreign_contract::resource::ResOut::Bool,
                },
            ) => unsafe {
                ForeignCallable::PureBool(std::mem::transmute::<
                    _,
                    unsafe extern "C" fn(*const u8, u64) -> u8,
                >(
                    export_of(library, &f.symbol).map_err(diag_wrap("foreign.load"))?,
                ))
            },
            _ if ace_av_core::foreign_exec::is_dynamic_admissible(sig) => {
                let ptr = export_of(library, &f.symbol).map_err(diag_wrap("foreign.load"))?;
                ForeignCallable::Dynamic(ace_av_core::foreign_exec::DynamicCallable {
                    addr: ptr as usize,
                    sig_hash: ace_av_core::foreign_exec::resource_sig_hash(sig),
                })
            }
            _ => {
                return Err(diag(
                    "foreign.unsupported-shape",
                    format!(
                        "the C entry `{}` carries a shape outside the frozen ordinary-AV domain (params {:?})",
                        f.symbol, sig.params
                    ),
                ));
            }
        };
        table
            .insert(ForeignStub {
                provider: manifest.provider.clone(),
                symbol: f.symbol.clone(),
                content_version: manifest.facts.content_version.clone(),
                generation: 1,
                callable,
                frame: false,
            })
            .map_err(|e| diag("foreign.load", e.to_string()))?;
    }
    if let Err(e) = register_handle_drop_symbols_with(
        &mut |name| export_of(library, name),
        &manifest.provider,
        &manifest,
        &mut table,
    ) {
        return Err(diag("foreign.load", e));
    }
    if manifest.facts.functions.iter().any(|f| {
        f.resource
            .as_ref()
            .is_some_and(|sig| sig.async_completion || sig.general_callbacks)
    }) {
        pin_background(lease);
    }
    Ok((admitted, table))
}

// A worker returns through provider code after the final callback. Without
// a join fence, keep one process reference per image after successful binding.
// The table still releases handles, ports and leases at session close.
#[cfg(any(windows, all(unix, not(target_env = "musl"))))]
static BACKGROUND_PROVIDER_IMAGES: std::sync::LazyLock<
    std::sync::Mutex<std::collections::HashMap<usize, std::sync::Arc<PreparedLibrary>>>,
> = std::sync::LazyLock::new(std::sync::Mutex::default);

#[cfg(any(windows, all(unix, not(target_env = "musl"))))]
fn pin_background(lease: std::sync::Arc<PreparedLibrary>) {
    BACKGROUND_PROVIDER_IMAGES
        .lock()
        .expect("provider leases")
        .entry(lease.0 as usize)
        .or_insert(lease);
}

/// PLAN-1480: Process-resident background provider image count, explicitly
/// accounted separately from per-session / per-call callback leases.
#[cfg(any(windows, all(unix, not(target_env = "musl"))))]
pub fn resident_background_image_count() -> usize {
    BACKGROUND_PROVIDER_IMAGES
        .lock()
        .expect("provider leases")
        .len()
}

#[cfg(any(windows, all(unix, not(target_env = "musl"))))]
fn diag_wrap(code: &'static str) -> impl Fn(String) -> Json {
    move |message| diag(code, message)
}

/// Resolve and register every unique handle `drop_symbol` from `manual` into `table`.
fn register_handle_drop_symbols_with<F>(
    resolve: &mut F,
    provider: &str,
    manual: &ace_foreign_contract::manual::ManualManifest,
    table: &mut ForeignStubTable,
) -> Result<(), String>
where
    F: FnMut(&str) -> Result<*const core::ffi::c_void, String>,
{
    use ace_foreign_contract::resource::{ResKind, ResOut, ResourceForm};
    let mut syms = std::collections::BTreeSet::<String>::new();
    for f in &manual.facts.functions {
        let Some(sig) = &f.resource else {
            continue;
        };
        for p in &sig.params {
            if let ResKind::TypedHandle { def, .. } = p {
                if let Some(ds) = &def.drop_symbol {
                    syms.insert(ds.clone());
                }
            }
        }
        match &sig.form {
            ResourceForm::Pure {
                ret: ResOut::TypedHandle(def),
            }
            | ResourceForm::Fallible {
                out: Some(ResOut::TypedHandle(def)),
                ..
            } => {
                if let Some(ds) = &def.drop_symbol {
                    syms.insert(ds.clone());
                }
            }
            _ => {}
        }
    }
    for sym in syms {
        let ptr = resolve(&sym)?;
        table.register_symbol(provider, sym, ptr as usize);
    }
    Ok(())
}

/// The F0 panic-flag export a generated Rust shim always provides.
fn bind_rust_panic_flag_with<F>(resolve: &mut F, table: &mut ForeignStubTable) -> Result<(), String>
where
    F: FnMut(&str) -> Result<*const core::ffi::c_void, String>,
{
    let flag_sym = resolve("f0_panic_flag")?;
    let flag_fn: unsafe extern "C" fn() -> *mut u32 = unsafe { std::mem::transmute(flag_sym) };
    table.set_panic_flag(unsafe { flag_fn() });
    Ok(())
}

/// The foreign-capable ordinary chain: shared Auto front door with an
/// admitted provider → closures lowering → MIR verify → ABC foreign
/// admission → AV execute with console capture and per-run stub checks.
pub fn run_foreign_chain(
    source: &str,
    path: &str,
    caps: &[String],
    foreign: &ForeignSpec,
    capture: &mut ConsoleCapture,
) -> Result<(ExecOutcome, ExecTrace), Json> {
    match run_foreign_chain_primed(None, source, path, caps, foreign, capture) {
        // An unprimed chain has no side program, so the outer layer cannot fail.
        Ok(result) => result,
        Err(preparation) => unreachable!("unprimed chain has no preparation: {preparation}"),
    }
}

/// A side program of a primed chain (PLAN-1148): `(path, source)` run on the
/// SAME provider session as the case, its console output discarded.
pub type SideProgram = (&'static str, String);

/// The foreign-capable ordinary chain with optional side programs on the
/// provider session (PLAN-1148).
///
/// The provider closure is loaded by this chain and released when it returns
/// (`PreparedLibrary` is dropped with the stub table), so a separate
/// chain can never prepare the interpreter for another one: a declared import
/// fixture has to be installed on the case's own session.
/// `insert` runs before the case, `release` after it on every outcome.
///
/// The outer `Err` is a NAMED preparation/release failure (the case did not
/// run, or its run cannot be trusted); the inner `Result` is the case's own.
pub fn run_foreign_chain_primed(
    sides: Option<(&SideProgram, &SideProgram)>,
    source: &str,
    path: &str,
    caps: &[String],
    foreign: &ForeignSpec,
    capture: &mut ConsoleCapture,
) -> Result<Result<(ExecOutcome, ExecTrace), Json>, String> {
    // PLAN-1094: the py bridge is an ordinary-AV provider like any other,
    // but its failures stage the Python exception lanes — the runtime must
    // attach the error observers so a failed py op unwinds as a
    // `LanguageErrorKind::Python(class)` language error (catchable).
    let (admitted, mut table) = match load_provider(foreign) {
        Ok(loaded) => loaded,
        Err(error) => return Ok(Err(error)),
    };
    if foreign.provider == "py" {
        if let Err(e) = table.bind_python_error_observers(&admitted) {
            return Ok(Err(diag(
                "foreign.py-observer",
                format!("{}: {}", e.code, e.message),
            )));
        }
    }
    let run_side = |side: &SideProgram,
                    table: &mut ForeignStubTable,
                    capture: &mut ConsoleCapture|
     -> Result<(), String> {
        let (side_path, side_source) = side;
        let program = compile_foreign_program(side_source, side_path, "d_main", caps, &admitted)
            .map_err(|e| format!("{}: {}", e["stage"], e["message"]))?;
        match execute_foreign_program(&program, caps, &CancelFlag::new(false), capture, table) {
            Ok((ExecOutcome::Success { .. }, _)) => Ok(()),
            Ok((other, _)) => Err(format!("did not succeed: {other:?}")),
            Err(error) => Err(format!("{}: {}", error["code"], error["message"])),
        }
    };
    if let Some((insert, _)) = &sides {
        let mut discarded = ConsoleCapture::default();
        run_side(insert, &mut table, &mut discarded)?;
    }
    let program = compile_foreign_program(source, path, "d_main", caps, &admitted);
    let result = match program {
        Ok(program) => {
            execute_foreign_program(&program, caps, &CancelFlag::new(false), capture, &mut table)
        }
        Err(error) => Err(error),
    };
    if let Some((_, release)) = &sides {
        let mut discarded = ConsoleCapture::default();
        run_side(release, &mut table, &mut discarded)?;
    }
    Ok(result)
}

/// Portable output of the ordinary foreign front door.
pub struct ForeignProgram {
    pub owner: ace_av_core::mir::OwnerScope,
    pub abc: Vec<u8>,
}

pub fn compile_foreign_program(
    source: &str,
    path: &str,
    entry: &str,
    caps: &[String],
    admitted: &ace_foreign_contract::manual::AdmittedForeign,
) -> Result<ForeignProgram, Json> {
    let compiled =
        compile_language_source_with_foreign(source, path, caps, admitted).map_err(|ds| {
            let d = &ds[0];
            json!({
                "stage": format!("{:?}", d.stage).to_lowercase(),
                "code": d.code, "message": d.message,
                "path": path, "span": {"start": d.span.start, "end": d.span.end}
            })
        })?;
    let mir = ace_lowering::lower_checked_auto_language(&compiled.checked, entry, 0)
        .map_err(|e| json!({"stage":"lower","code":"lower","message":format!("{e:?}")}))?;
    verify_mir(&mir).map_err(|error| {
        let mut diagnostic = json!({
            "stage": "verify",
            "code": error.code(),
            "message": format!("{error:?}"),
        });
        if let MirVerifyError::Invalid {
            span: Some(span), ..
        }
        | MirVerifyError::Unsupported {
            span: Some(span), ..
        } = error
        {
            diagnostic["path"] = json!(path);
            diagnostic["span"] = json!({"start": span.start, "end": span.end});
        }
        diagnostic
    })?;
    super::language_source_worker::authorize_console_calls(&mir, caps, path)?;
    let abc = encode_abc(&mir)
        .map_err(|e| json!({"stage":"encode","code":"abc","message":format!("{e:?}")}))?;
    Ok(ForeignProgram {
        owner: mir.owner,
        abc: abc.to_flat(),
    })
}

/// Re-admit the portable program against the current session and grants.
pub fn execute_foreign_program(
    program: &ForeignProgram,
    caps: &[String],
    cancel: &CancelFlag,
    capture: &mut ConsoleCapture,
    table: &mut ForeignStubTable,
) -> Result<(ExecOutcome, ExecTrace), Json> {
    let decoded = ace_av_core::abc::decode_abc(&program.abc)
        .map_err(|e| json!({"stage":"admit","code":"abc","message":format!("{e:?}")}))?;
    let loaded = ace_av_core::abc_verify::verify_abc_foreign(decoded, &program.owner, table)
        .map_err(|e| json!({"stage":"admit","code":"abc","message":e.to_string()}))?;
    let declarations = loaded
        .module()
        .funcs
        .iter()
        .flat_map(|function| &function.blocks)
        .flat_map(|block| &block.instrs)
        .filter_map(|instr| match instr {
            ace_av_core::mir::MirInstr::ForeignCall { declaration, .. } => Some(declaration),
            _ => None,
        });
    for declaration in declarations {
        let missing = std::iter::once(ace_foreign_contract::manual::SOURCE_CAP)
            .chain(declaration.capabilities.iter().map(String::as_str))
            .find(|need| !caps.iter().any(|granted| granted.as_str() == *need));
        if let Some(missing) = missing {
            return Err(diag(
                "source.foreign-capability",
                format!("current foreign grant {missing} is required"),
            ));
        }
    }
    let grants: Vec<_> = caps
        .iter()
        .filter(|cap| {
            matches!(
                cap.as_str(),
                ace_av_core::host::STDOUT | ace_av_core::host::STDERR
            )
        })
        .cloned()
        .collect();
    execute_console_foreign(
        &loaded,
        &ExecLimits::default(),
        cancel,
        &grants,
        capture,
        table,
    )
    .map_err(|e| json!({"stage":"run","code":e.code,"message":e.message}))
}
