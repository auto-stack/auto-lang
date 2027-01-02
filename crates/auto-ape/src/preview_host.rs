//! Host-side execution adapters for `explorer.preview/v1` native `cdylib` plugins
//! (Design 70 §14): in-process [`NativePreviewCdylib`] and out-of-process
//! [`ServicePreviewClient`] (`ape-service-host`), unified behind [`PreviewDispatcher`].

use crate::host_sdk::ApeHostSdk;
use crate::pkg::Contribution;
use crate::preview::{
    require_preview_runtime_capabilities, resolve_effective_hosting_mode, HostingMode,
};
use crate::store::{Package, PackageStore};
use crate::ui::{validate_ui_node, UiNode};
use crate::Error;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

/// Frozen C ABI version matching `auto-image-preview`.
pub const APE_PREVIEW_CABI_V1: u32 = 1;

/// Maximum serialized request frame size sent to `ape-service-host`.
pub const MAX_SERVICE_REQUEST_BYTES: usize = 256 * 1024;

/// Maximum serialized response frame size received from `ape-service-host` (meta + RGBA8).
pub const MAX_SERVICE_FRAME_BYTES: usize = 20 * 1024 * 1024;

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct PreviewRequestC {
    pub path_ptr: *const u8,
    pub path_len: usize,
    pub asset_handle_ptr: *const u8,
    pub asset_handle_len: usize,
    pub surface: u32,
    pub max_width: u32,
    pub max_height: u32,
    pub max_pixels: u64,
    pub max_bytes: usize,
    pub request_seq: u64,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct PreviewResponseC {
    pub status: i32,
    pub width: u32,
    pub height: u32,
    pub stride: u32,
    pub diagnostic_ptr: *mut u8,
    pub diagnostic_len: usize,
    pub ui_json_ptr: *mut u8,
    pub ui_json_len: usize,
    pub meta_json_ptr: *mut u8,
    pub meta_json_len: usize,
    pub rgba_ptr: *mut u8,
    pub rgba_len: usize,
}

impl Default for PreviewResponseC {
    fn default() -> Self {
        Self {
            status: PreviewStatusCode::InternalError as i32,
            width: 0,
            height: 0,
            stride: 0,
            diagnostic_ptr: std::ptr::null_mut(),
            diagnostic_len: 0,
            ui_json_ptr: std::ptr::null_mut(),
            ui_json_len: 0,
            meta_json_ptr: std::ptr::null_mut(),
            meta_json_len: 0,
            rgba_ptr: std::ptr::null_mut(),
            rgba_len: 0,
        }
    }
}

/// Structured status codes frozen in `ape.preview.cabi/v1`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
#[repr(i32)]
pub enum PreviewStatusCode {
    Ok = 0,
    Cancelled = 1,
    Unsupported = 2,
    Corrupt = 3,
    BudgetExceeded = 4,
    IoError = 5,
    InternalError = 6,
}

impl PreviewStatusCode {
    pub const fn from_i32(value: i32) -> Self {
        match value {
            0 => Self::Ok,
            1 => Self::Cancelled,
            2 => Self::Unsupported,
            3 => Self::Corrupt,
            4 => Self::BudgetExceeded,
            5 => Self::IoError,
            _ => Self::InternalError,
        }
    }
}

/// Target surface requesting the preview rendering.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PreviewSurface {
    Panel,
    QuickView,
}

impl PreviewSurface {
    pub const fn to_u32(self) -> u32 {
        match self {
            Self::Panel => 0,
            Self::QuickView => 1,
        }
    }
}

/// Transport-neutral preview request shared by `cdylib` and `service` modes.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct PreviewRenderRequest {
    pub file_path: String,
    pub asset_handle: String,
    pub surface: PreviewSurface,
    pub max_width: u32,
    pub max_height: u32,
    pub max_pixels: u64,
    pub max_bytes: usize,
    pub request_seq: u64,
}

/// Transport-neutral preview result returned by both `cdylib` and `service` adapters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreviewRenderResult {
    pub status: PreviewStatusCode,
    pub diagnostic: Option<String>,
    pub width: u32,
    pub height: u32,
    pub stride: u32,
    pub ui: Option<UiNode>,
    pub meta_json: Option<String>,
    pub rgba: Vec<u8>,
}

/// Wire request envelope sent from [`ServicePreviewClient`] to `ape-service-host`.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ServiceHostRequest {
    pub cdylib_path: String,
    pub preview: PreviewRenderRequest,
}

/// Wire JSON metadata envelope returned before raw RGBA8 bytes from `ape-service-host`.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ServiceHostResponseMeta {
    pub status: PreviewStatusCode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diagnostic: Option<String>,
    pub width: u32,
    pub height: u32,
    pub stride: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ui_json: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meta_json: Option<String>,
}

type AbiVersionFn = unsafe extern "C" fn() -> u32;
type RenderFn = unsafe extern "C" fn(
    *const PreviewRequestC,
    *const AtomicBool,
    *mut PreviewResponseC,
) -> i32;
type FreeFn = unsafe extern "C" fn(*mut PreviewResponseC);

/// Loaded in-process native preview `cdylib` implementing `ape.preview.cabi/v1`.
///
/// Loaded libraries are cached per canonical path for the lifetime of the host
/// process and intentionally **never unloaded** via `FreeLibrary`/`dlclose`
/// (Design 70 §14.5).
pub struct NativePreviewCdylib {
    path: PathBuf,
    abi_version_fn: AbiVersionFn,
    render_fn: RenderFn,
    free_fn: FreeFn,
}

// SAFETY: The frozen C ABI entrypoints are stateless functions backed by a
// permanently resident dynamic library (`std::mem::forget(lib)`).
unsafe impl Send for NativePreviewCdylib {}
unsafe impl Sync for NativePreviewCdylib {}

fn cdylib_cache() -> &'static Mutex<BTreeMap<PathBuf, Arc<NativePreviewCdylib>>> {
    static CACHE: OnceLock<Mutex<BTreeMap<PathBuf, Arc<NativePreviewCdylib>>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(BTreeMap::new()))
}

struct ResponseGuard<'a> {
    resp: &'a mut PreviewResponseC,
    free_fn: FreeFn,
}

impl Drop for ResponseGuard<'_> {
    fn drop(&mut self) {
        unsafe {
            (self.free_fn)(self.resp);
        }
    }
}

impl NativePreviewCdylib {
    /// Loads (or retrieves from the process-wide cache) a `cdylib` and verifies
    /// `ape_preview_abi_version() == APE_PREVIEW_CABI_V1`.
    pub fn load(path: &Path) -> Result<Arc<Self>, Error> {
        let canonical = fs::canonicalize(path)?;
        let mut cache = cdylib_cache()
            .lock()
            .map_err(|_| Error::Conflict("native cdylib cache poisoned".into()))?;
        if let Some(existing) = cache.get(&canonical) {
            return Ok(Arc::clone(existing));
        }

        let (abi_version_fn, render_fn, free_fn) = unsafe {
            let lib = libloading::Library::new(&canonical)
                .map_err(|err| Error::Compatibility(format!("cdylib load failed: {err}")))?;
            let abi_version_fn: AbiVersionFn = *lib
                .get::<AbiVersionFn>(b"ape_preview_abi_version\0")
                .map_err(|err| {
                    Error::Compatibility(format!("missing ape_preview_abi_version: {err}"))
                })?;
            let version = abi_version_fn();
            if version != APE_PREVIEW_CABI_V1 {
                return Err(Error::Compatibility(format!(
                    "incompatible ape.preview.cabi version {version}, expected {APE_PREVIEW_CABI_V1}"
                )));
            }
            let render_fn: RenderFn = *lib
                .get::<RenderFn>(b"ape_preview_render\0")
                .map_err(|err| Error::Compatibility(format!("missing ape_preview_render: {err}")))?;
            let free_fn: FreeFn = *lib
                .get::<FreeFn>(b"ape_preview_response_free\0")
                .map_err(|err| {
                    Error::Compatibility(format!("missing ape_preview_response_free: {err}"))
                })?;
            // Intentionally keep the Rust cdylib mapped for process lifetime.
            std::mem::forget(lib);
            (abi_version_fn, render_fn, free_fn)
        };

        let loaded = Arc::new(Self {
            path: canonical.clone(),
            abi_version_fn,
            render_fn,
            free_fn,
        });
        cache.insert(canonical, Arc::clone(&loaded));
        Ok(loaded)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn abi_version(&self) -> u32 {
        unsafe { (self.abi_version_fn)() }
    }

    /// Executes one preview request via the frozen C ABI and validates outputs.
    pub fn render(
        &self,
        req: &PreviewRenderRequest,
        cancel: Option<&AtomicBool>,
    ) -> Result<PreviewRenderResult, Error> {
        let c_req = PreviewRequestC {
            path_ptr: req.file_path.as_ptr(),
            path_len: req.file_path.len(),
            asset_handle_ptr: req.asset_handle.as_ptr(),
            asset_handle_len: req.asset_handle.len(),
            surface: req.surface.to_u32(),
            max_width: req.max_width,
            max_height: req.max_height,
            max_pixels: req.max_pixels,
            max_bytes: req.max_bytes,
            request_seq: req.request_seq,
        };
        let cancel_ptr = cancel
            .map(|c| c as *const AtomicBool)
            .unwrap_or(std::ptr::null());

        let mut raw_resp = PreviewResponseC::default();
        let ret = unsafe { (self.render_fn)(&c_req, cancel_ptr, &mut raw_resp) };
        let guard = ResponseGuard {
            resp: &mut raw_resp,
            free_fn: self.free_fn,
        };
        let status = PreviewStatusCode::from_i32(if ret != 0 { ret } else { guard.resp.status });
        let diagnostic = unsafe { copy_opt_utf8(guard.resp.diagnostic_ptr, guard.resp.diagnostic_len)? };
        let ui_json = unsafe { copy_opt_utf8(guard.resp.ui_json_ptr, guard.resp.ui_json_len)? };
        let meta_json = unsafe { copy_opt_utf8(guard.resp.meta_json_ptr, guard.resp.meta_json_len)? };
        let rgba = unsafe { copy_opt_bytes(guard.resp.rgba_ptr, guard.resp.rgba_len, req.max_bytes)? };

        let ui = if status == PreviewStatusCode::Ok {
            validate_rgba_layout(
                guard.resp.width,
                guard.resp.height,
                guard.resp.stride,
                rgba.len(),
                req,
            )?;
            let Some(json_str) = ui_json else {
                return Err(Error::Resource("preview cdylib returned ok without ui_json".into()));
            };
            let node: UiNode = serde_json::from_str(&json_str)
                .map_err(|err| Error::Resource(format!("invalid preview ui_json: {err}")))?;
            validate_ui_node(&node)?;
            Some(node)
        } else {
            None
        };

        Ok(PreviewRenderResult {
            status,
            diagnostic,
            width: guard.resp.width,
            height: guard.resp.height,
            stride: guard.resp.stride,
            ui,
            meta_json,
            rgba,
        })
    }
}

fn validate_rgba_layout(
    width: u32,
    height: u32,
    stride: u32,
    rgba_len: usize,
    req: &PreviewRenderRequest,
) -> Result<(), Error> {
    if width == 0 || height == 0 {
        if rgba_len != 0 {
            return Err(Error::Resource(
                "preview returned non-empty rgba buffer for zero-sized image".into(),
            ));
        }
        return Ok(());
    }
    if width > req.max_width || height > req.max_height {
        return Err(Error::Budget("preview output dimensions"));
    }
    let pixels = (width as u64)
        .checked_mul(height as u64)
        .ok_or(Error::Budget("preview output pixel count overflow"))?;
    if pixels > req.max_pixels {
        return Err(Error::Budget("preview output pixel count"));
    }
    let min_stride = width
        .checked_mul(4)
        .ok_or(Error::Resource("preview output stride overflow".into()))?;
    if stride < min_stride {
        return Err(Error::Resource(format!(
            "preview output stride {stride} smaller than width*4 ({min_stride})"
        )));
    }
    let expected = (stride as usize)
        .checked_mul(height as usize)
        .ok_or(Error::Resource("preview output buffer size overflow".into()))?;
    if expected != rgba_len {
        return Err(Error::Resource(format!(
            "preview output rgba length {rgba_len} != stride*height ({expected})"
        )));
    }
    if rgba_len > req.max_bytes {
        return Err(Error::Budget("preview output rgba bytes"));
    }
    Ok(())
}

unsafe fn copy_opt_bytes(ptr: *const u8, len: usize, max_bytes: usize) -> Result<Vec<u8>, Error> {
    if len == 0 {
        return Ok(Vec::new());
    }
    if ptr.is_null() {
        return Err(Error::Resource(
            "null pointer with non-zero length from preview cdylib".into(),
        ));
    }
    let cap = max_bytes.min(isize::MAX as usize);
    if len > cap {
        return Err(Error::Budget("preview output rgba bytes"));
    }
    Ok(std::slice::from_raw_parts(ptr, len).to_vec())
}

unsafe fn copy_opt_utf8(ptr: *const u8, len: usize) -> Result<Option<String>, Error> {
    if len == 0 {
        return Ok(None);
    }
    if ptr.is_null() {
        return Err(Error::Resource(
            "null pointer with non-zero length from preview cdylib".into(),
        ));
    }
    let cap = crate::ui::MAX_EDITOR_TAB_VIEW_BYTES.min(isize::MAX as usize);
    if len > cap {
        return Err(Error::Budget("preview output metadata bytes"));
    }
    let slice = std::slice::from_raw_parts(ptr, len);
    let s = std::str::from_utf8(slice)
        .map_err(|err| Error::Resource(format!("invalid UTF-8 from preview cdylib: {err}")))?;
    Ok(Some(s.to_string()))
}

/// Out-of-process preview client launching `ape-service-host` over bounded stdio frames.
#[derive(Clone, Debug)]
pub struct ServicePreviewClient {
    host_bin: PathBuf,
}

impl ServicePreviewClient {
    pub fn new(host_bin: impl Into<PathBuf>) -> Self {
        Self {
            host_bin: host_bin.into(),
        }
    }

    /// Resolves `ape-service-host` next to the current executable.
    pub fn adjacent_default() -> Result<Self, Error> {
        let exe = std::env::current_exe()?;
        let dir = exe
            .parent()
            .ok_or_else(|| Error::Io(std::io::Error::other("missing current exe parent")))?;
        let name = if cfg!(windows) {
            "ape-service-host.exe"
        } else {
            "ape-service-host"
        };
        Ok(Self::new(dir.join(name)))
    }

    /// Executes a preview request out-of-process using the exact same staged `cdylib`.
    pub fn render(
        &self,
        cdylib_path: &Path,
        req: &PreviewRenderRequest,
        cancel: Option<&AtomicBool>,
        timeout: Duration,
    ) -> Result<PreviewRenderResult, Error> {
        if cancel.is_some_and(|c| c.load(Ordering::Acquire)) {
            return Ok(PreviewRenderResult {
                status: PreviewStatusCode::Cancelled,
                diagnostic: Some("preview cancelled".into()),
                width: 0,
                height: 0,
                stride: 0,
                ui: None,
                meta_json: None,
                rgba: Vec::new(),
            });
        }
        let wire_req = ServiceHostRequest {
            cdylib_path: cdylib_path.to_string_lossy().into_owned(),
            preview: req.clone(),
        };
        let req_bytes =
            serde_json::to_vec(&wire_req).map_err(|err| Error::Manifest(err.to_string()))?;
        if req_bytes.len() > MAX_SERVICE_REQUEST_BYTES {
            return Err(Error::Budget("service preview request bytes"));
        }

        let mut child = Command::new(&self.host_bin)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|err| Error::Io(std::io::Error::new(err.kind(), format!("spawn ape-service-host failed: {err}"))))?;

        if let Some(mut stdin) = child.stdin.take() {
            let len_prefix = (req_bytes.len() as u32).to_le_bytes();
            let _ = stdin.write_all(&len_prefix);
            let _ = stdin.write_all(&req_bytes);
            let _ = stdin.flush();
        }

        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| Error::Resource("ape-service-host missing stdout pipe".into()))?;
        let stderr = child.stderr.take();
        let (tx, rx) = std::sync::mpsc::channel();
        let reader = thread::spawn(move || {
            let frame = read_service_response_frame(stdout);
            let err_text = stderr
                .map(|s| {
                    let mut buf = Vec::new();
                    let _ = s.take(4096).read_to_end(&mut buf);
                    String::from_utf8_lossy(&buf).into_owned()
                })
                .unwrap_or_default();
            let _ = tx.send((frame, err_text));
        });

        let deadline = Instant::now() + timeout;
        let received = loop {
            if cancel.is_some_and(|c| c.load(Ordering::Acquire)) {
                kill_process_tree(&mut child);
                return Ok(PreviewRenderResult {
                    status: PreviewStatusCode::Cancelled,
                    diagnostic: Some("preview cancelled".into()),
                    width: 0,
                    height: 0,
                    stride: 0,
                    ui: None,
                    meta_json: None,
                    rgba: Vec::new(),
                });
            }
            let now = Instant::now();
            if now >= deadline {
                kill_process_tree(&mut child);
                return Err(Error::Budget("service preview timeout"));
            }
            let slice = (deadline - now).min(Duration::from_millis(20));
            match rx.recv_timeout(slice) {
                Ok(val) => break val,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                    kill_process_tree(&mut child);
                    return Err(Error::Resource("ape-service-host reader disconnected".into()));
                }
            }
        };

        let exit = child.wait()?;
        let _ = reader.join();
        let (frame_res, err_text) = received;
        if !exit.success() {
            let detail = err_text.trim();
            return Err(Error::Resource(if detail.is_empty() {
                format!("ape-service-host exited with {exit}")
            } else {
                format!("ape-service-host exited with {exit}: {detail}")
            }));
        }
        let (meta, rgba) = frame_res?;
        if rgba.len() > req.max_bytes {
            return Err(Error::Budget("service preview rgba bytes"));
        }
        let ui = if meta.status == PreviewStatusCode::Ok {
            validate_rgba_layout(meta.width, meta.height, meta.stride, rgba.len(), req)?;
            let Some(ui_json) = meta.ui_json else {
                return Err(Error::Resource(
                    "ape-service-host returned ok without ui_json".into(),
                ));
            };
            if ui_json.len() > crate::ui::MAX_EDITOR_TAB_VIEW_BYTES {
                return Err(Error::Budget("service preview ui_json bytes"));
            }
            let node: UiNode = serde_json::from_str(&ui_json)
                .map_err(|err| Error::Resource(format!("invalid service ui_json: {err}")))?;
            validate_ui_node(&node)?;
            Some(node)
        } else {
            None
        };

        Ok(PreviewRenderResult {
            status: meta.status,
            diagnostic: meta.diagnostic,
            width: meta.width,
            height: meta.height,
            stride: meta.stride,
            ui,
            meta_json: meta.meta_json,
            rgba,
        })
    }
}

fn kill_process_tree(child: &mut std::process::Child) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let pid = child.id().to_string();
        let _ = Command::new("taskkill")
            .args(["/T", "/F", "/PID", &pid])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .status();
    }
    let _ = child.kill();
    let _ = child.wait();
}

/// Encodes a response frame for `ape-service-host` stdout:
/// `[4B LE total_len][4B LE meta_len][meta_json][rgba]`.
pub fn encode_service_response_frame(
    meta: &ServiceHostResponseMeta,
    rgba: &[u8],
) -> Result<Vec<u8>, Error> {
    let meta_bytes = serde_json::to_vec(meta).map_err(|err| Error::Resource(err.to_string()))?;
    let total_len = 4usize
        .checked_add(meta_bytes.len())
        .and_then(|n| n.checked_add(rgba.len()))
        .ok_or(Error::Budget("service preview frame bytes"))?;
    if total_len > MAX_SERVICE_FRAME_BYTES {
        return Err(Error::Budget("service preview frame bytes"));
    }
    let mut out = Vec::with_capacity(4 + total_len);
    out.extend_from_slice(&(total_len as u32).to_le_bytes());
    out.extend_from_slice(&(meta_bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(&meta_bytes);
    out.extend_from_slice(rgba);
    Ok(out)
}

fn read_service_response_frame<R: Read>(
    mut reader: R,
) -> Result<(ServiceHostResponseMeta, Vec<u8>), Error> {
    let mut total_buf = [0u8; 4];
    reader.read_exact(&mut total_buf).map_err(|err| {
        Error::Resource(format!("failed reading ape-service-host frame length: {err}"))
    })?;
    let total_len = u32::from_le_bytes(total_buf) as usize;
    if total_len < 4 || total_len > MAX_SERVICE_FRAME_BYTES {
        return Err(Error::Budget("service preview frame bytes"));
    }
    let mut payload = vec![0u8; total_len];
    reader.read_exact(&mut payload).map_err(|err| {
        Error::Resource(format!("truncated ape-service-host response frame: {err}"))
    })?;
    let meta_len = u32::from_le_bytes(payload[..4].try_into().unwrap()) as usize;
    if meta_len > payload.len() - 4 {
        return Err(Error::Resource("corrupt ape-service-host meta length".into()));
    }
    let meta: ServiceHostResponseMeta = serde_json::from_slice(&payload[4..4 + meta_len])
        .map_err(|err| Error::Resource(format!("invalid service response meta: {err}")))?;
    let rgba = payload[4 + meta_len..].to_vec();
    Ok((meta, rgba))
}

/// Unified APE preview dispatcher switching seamlessly between `cdylib` and `service`
/// modes on the exact same verified package artifact.
pub struct PreviewDispatcher;

impl PreviewDispatcher {
    /// Extracts, SHA-256-verifies, and atomically stages the target platform `cdylib`
    /// under `<store_root>/cache/<sha256>/<filename>`.
    pub fn stage_native_cdylib_artifact(
        store: &PackageStore,
        pkg: &Package,
        contrib: &Contribution,
        target_triple: &str,
    ) -> Result<PathBuf, Error> {
        let (manifest, bytes) = store.read_native_cdylib_artifact(pkg, contrib, target_triple)?;
        let entry = manifest.artifact_for_target(target_triple).ok_or_else(|| {
            Error::Compatibility(format!(
                "native_cdylib plugin {} has no artifact for target {target_triple}",
                pkg.id()
            ))
        })?;
        let filename = Path::new(&entry.file)
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or_else(|| Error::Manifest("invalid native artifact filename".into()))?;
        let stage_dir = store.root().join("cache").join(&entry.sha256);
        let stage_path = stage_dir.join(filename);
        if stage_path.is_file() {
            if let Ok(file) = fs::File::open(&stage_path) {
                let mut existing = Vec::new();
                let limit = crate::preview::MAX_NATIVE_CDYLIB_BYTES as u64;
                if file.take(limit + 1).read_to_end(&mut existing).is_ok()
                    && existing.len() <= crate::preview::MAX_NATIVE_CDYLIB_BYTES
                {
                    let actual = format!("{:x}", Sha256::digest(&existing));
                    if actual == entry.sha256 {
                        return Ok(stage_path);
                    }
                }
            }
        }
        fs::create_dir_all(&stage_dir)?;
        crate::store::atomic_write(&stage_path, &bytes)?;
        Ok(stage_path)
    }

    /// Resolves effective hosting mode, checks capabilities, stages the verified `cdylib`,
    /// and dispatches to either [`NativePreviewCdylib`] or [`ServicePreviewClient`].
    #[allow(clippy::too_many_arguments)]
    pub fn render_preview(
        sdk: &ApeHostSdk,
        pkg: &Package,
        contrib: &Contribution,
        target_triple: &str,
        req: &PreviewRenderRequest,
        hosting_override: Option<HostingMode>,
        trust_allows_inproc_cdylib: bool,
        service_host_bin: Option<&Path>,
        cancel: Option<&AtomicBool>,
        timeout: Duration,
    ) -> Result<(HostingMode, PreviewRenderResult), Error> {
        let granted: BTreeSet<String> = pkg.permissions().iter().cloned().collect();
        require_preview_runtime_capabilities(&granted, contrib.payload)?;
        let mode = resolve_effective_hosting_mode(
            pkg.state_model(),
            pkg.hosting(),
            hosting_override,
            trust_allows_inproc_cdylib,
        )?;
        let staged = Self::stage_native_cdylib_artifact(sdk.store(), pkg, contrib, target_triple)?;
        let result = match mode {
            HostingMode::Cdylib => NativePreviewCdylib::load(&staged)?.render(req, cancel)?,
            HostingMode::Service => {
                let client = match service_host_bin {
                    Some(bin) => ServicePreviewClient::new(bin),
                    None => ServicePreviewClient::adjacent_default()?,
                };
                client.render(&staged, req, cancel, timeout)?
            }
            other => {
                return Err(Error::Compatibility(format!(
                    "PreviewDispatcher does not execute native_cdylib in mode `{}`",
                    other.as_str()
                )));
            }
        };
        Ok((mode, result))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_req() -> PreviewRenderRequest {
        PreviewRenderRequest {
            file_path: "sample.png".into(),
            asset_handle: "/api/preview/asset/abc123def456".into(),
            surface: PreviewSurface::Panel,
            max_width: 64,
            max_height: 64,
            max_pixels: 4096,
            max_bytes: 16384,
            request_seq: 1,
        }
    }

    #[test]
    fn validate_rgba_layout_accepts_valid_and_rejects_mismatch_or_overflow() {
        let req = sample_req();
        assert!(validate_rgba_layout(2, 2, 8, 16, &req).is_ok());
        assert!(validate_rgba_layout(0, 0, 0, 0, &req).is_ok());
        assert!(validate_rgba_layout(0, 0, 0, 4, &req).is_err());
        assert!(validate_rgba_layout(2, 2, 4, 8, &req).is_err());
        assert!(validate_rgba_layout(2, 2, 8, 12, &req).is_err());
        assert!(validate_rgba_layout(65, 1, 260, 260, &req).is_err());
        assert!(validate_rgba_layout(u32::MAX, 2, u32::MAX, 0, &req).is_err());
    }

    #[test]
    fn copy_opt_rejects_null_with_nonzero_len() {
        unsafe {
            assert!(copy_opt_bytes(std::ptr::null(), 0, 16).unwrap().is_empty());
            assert!(copy_opt_bytes(std::ptr::null(), 4, 16).is_err());
            assert!(copy_opt_utf8(std::ptr::null(), 0).unwrap().is_none());
            assert!(copy_opt_utf8(std::ptr::null(), 4).is_err());
        }
    }

    #[test]
    fn read_service_response_frame_rejects_meta_len_past_payload() {
        let mut frame = Vec::new();
        frame.extend_from_slice(&8u32.to_le_bytes()); // total_len
        frame.extend_from_slice(&u32::MAX.to_le_bytes()); // bogus meta_len
        frame.extend_from_slice(&0u32.to_le_bytes());
        assert!(read_service_response_frame(frame.as_slice()).is_err());
    }
}
