//! PLAN-967 F0 (T-F0-I): the Rust provider build unit and in-process
//! loader. One build closure (B-01 seed): the frozen annotated provider
//! source and the GENERATED C-compatible shim compile together into a
//! single `cdylib`; the loader resolves the `#[no_mangle]` exports into
//! the AV executor's stub table. No second loader/manifest world — the
//! shared manual manifest and `ForeignStubTable` are the only contracts.

use std::path::{Path, PathBuf};

/// The frozen F0 provider fixture (the annotations ARE the metadata).
/// PLAN-967 T-11: the frozen RICH provider fixture.
pub fn f0_rich_provider_source() -> &'static str {
    include_str!("../rustside/f0_rich.rs")
}

pub fn f0_provider_source() -> &'static str {
    include_str!("../rustside/f0_text.rs")
}

/// PLAN-1007 T-C05: the ROS2 Humble (`rclrs`) Linux provider source.
pub fn ros2_humble_provider_source() -> &'static str {
    include_str!("../rustside/ros2_humble.rs")
}

/// One built provider: the cdylib plus every identity the host needs to
/// admit and load it.
#[derive(Clone)]
pub struct RustProviderBuild {
    pub cdylib: PathBuf,
    /// PLAN-967 T-11 (B-02): the staticlib product of the same build
    /// closure (native-relink distribution form).
    pub staticlib: PathBuf,
    pub manifest: auto_bindgen::rust_import::RustProviderManifest,
    pub shim_source: String,
    pub manual: ace_foreign_contract::manual::ManualManifest,
    pub provider_digest: String,
    pub rustc_identity: String,
}

/// Host Rust target triple for `auto_bindgen::rust_import`.
pub fn host_rust_target() -> &'static str {
    if cfg!(target_os = "linux") {
        auto_bindgen::rust_import::F0_LINUX_TARGET
    } else {
        auto_bindgen::rust_import::F0_TARGET
    }
}

/// Platform dynamic library file name for a `cdylib` crate name.
pub fn cdylib_filename(crate_name: &str) -> String {
    if cfg!(target_os = "linux") {
        format!("lib{crate_name}.so")
    } else {
        format!("{crate_name}.dll")
    }
}

/// Platform static library file name for a `staticlib` crate name.
pub fn staticlib_filename(crate_name: &str) -> String {
    if cfg!(target_os = "linux") {
        format!("lib{crate_name}.a")
    } else {
        format!("{crate_name}.lib")
    }
}

/// Host-targeted copy of [`f0_provider_source`] (`target=x86_64-unknown-linux-gnu` on Linux).
pub fn f0_text_provider_source_for_host() -> String {
    let raw = f0_provider_source();
    if cfg!(target_os = "linux") {
        raw.replace(
            &format!("target={}", auto_bindgen::rust_import::F0_TARGET),
            &format!("target={}", auto_bindgen::rust_import::F0_LINUX_TARGET),
        )
    } else {
        raw.to_string()
    }
}

/// Reconstruct the source-bound description of an existing provider artifact.
/// The consumer verifies the artifact against its selected digest before load.
pub fn describe_rust_provider(
    source: &str,
    rustc_identity: String,
    cdylib: PathBuf,
    staticlib: PathBuf,
) -> Result<RustProviderBuild, String> {
    let target = host_rust_target();
    let manifest = auto_bindgen::rust_import::import(source)
        .map_err(|e| format!("{}: {}", e.code, e.message))?;
    let shim_source = auto_bindgen::rust_import::generate_shim(&manifest);
    let provider_digest = auto_bindgen::rust_import::provider_digest(source);
    let manual = auto_bindgen::rust_import::to_manual_manifest_for_target(
        &manifest,
        "f0-rust-provider/1",
        &provider_digest,
        &auto_bindgen::rust_import::shim_digest(&shim_source),
        target,
    )?;
    Ok(RustProviderBuild {
        cdylib,
        staticlib,
        manifest,
        shim_source,
        manual,
        provider_digest,
        rustc_identity,
    })
}

pub fn rustc_identity(cwd: &Path) -> Result<String, String> {
    let (code, stdout, stderr) = run_rustc(&["--version"], cwd)?;
    if code != 0 {
        return Err(format!("rustc --version failed: {stderr}"));
    }
    Ok(stdout.trim().to_owned())
}

/// Physical facts of a prepared Linux x86_64 ELF64 shared library, read without loading it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ElfCdylibInfo {
    pub exports: Vec<String>,
    pub needed: Vec<String>,
    pub soname: Option<String>,
}

/// Inspect an x86_64 little-endian ELF64 shared object (`ET_DYN`) without loading it.
pub fn inspect_rust_elf_cdylib(bytes: &[u8]) -> Result<ElfCdylibInfo, String> {
    use object::read::elf::{Dyn as _, ElfFile64};
    use object::{Object, ObjectSymbol};

    let file = object::File::parse(bytes).map_err(|err| err.to_string())?;
    if file.format() != object::BinaryFormat::Elf
        || file.architecture() != object::Architecture::X86_64
        || !file.is_little_endian()
        || !file.is_64()
        || file.kind() != object::ObjectKind::Dynamic
    {
        return Err("expected an x86_64 little-endian ELF64 shared object (ET_DYN)".into());
    }

    let mut exports = Vec::new();
    for symbol in file.dynamic_symbols() {
        if !symbol.is_definition() {
            continue;
        }
        let name = symbol.name().map_err(|err| err.to_string())?;
        if !name.is_empty() {
            exports.push(name.to_string());
        }
    }
    exports.sort();
    exports.dedup();

    let elf = ElfFile64::<object::LittleEndian>::parse(bytes).map_err(|err| err.to_string())?;
    let endian = elf.endian();
    let sections = elf.elf_section_table();
    let mut needed = Vec::new();
    let mut soname = None;
    if let Some((dyn_entries, strtab_idx)) = sections
        .dynamic(endian, bytes)
        .map_err(|err| err.to_string())?
    {
        let strings = sections
            .strings(endian, bytes, strtab_idx)
            .map_err(|err| err.to_string())?;
        for entry in dyn_entries {
            if entry.d_tag(endian) == u64::from(object::elf::DT_NULL) {
                break;
            }
            match entry.tag32(endian) {
                Some(object::elf::DT_NEEDED) => {
                    let s = entry
                        .string(endian, strings)
                        .map_err(|err| err.to_string())?;
                    needed.push(String::from_utf8_lossy(s).into_owned());
                }
                Some(object::elf::DT_SONAME) => {
                    let s = entry
                        .string(endian, strings)
                        .map_err(|err| err.to_string())?;
                    soname = Some(String::from_utf8_lossy(s).into_owned());
                }
                _ => {}
            }
        }
    }
    needed.sort();
    needed.dedup();
    Ok(ElfCdylibInfo {
        exports,
        needed,
        soname,
    })
}

/// Physical facts of a prepared Windows/MSVC provider, read without loading it.
#[cfg(windows)]
pub fn inspect_rust_cdylib(bytes: &[u8]) -> Result<(Vec<String>, Vec<String>), String> {
    use object::Object;

    let file = object::File::parse(bytes).map_err(|err| err.to_string())?;
    if file.format() != object::BinaryFormat::Pe
        || file.architecture() != object::Architecture::X86_64
        || !file.is_little_endian()
    {
        return Err("expected an x86_64 Windows provider DLL".into());
    }
    let mut exports = file
        .exports()
        .map_err(|err| err.to_string())?
        .iter()
        .map(|export| String::from_utf8_lossy(export.name()).into_owned())
        .collect::<Vec<_>>();
    exports.sort();
    exports.dedup();
    let mut libraries = file
        .imports()
        .map_err(|err| err.to_string())?
        .iter()
        .map(|import| String::from_utf8_lossy(import.library()).to_ascii_lowercase())
        .collect::<Vec<_>>();
    libraries.sort();
    libraries.dedup();
    Ok((exports, libraries))
}

/// Physical facts of a prepared Linux/glibc provider `.so`, read without loading it.
#[cfg(target_os = "linux")]
pub fn inspect_rust_cdylib(bytes: &[u8]) -> Result<(Vec<String>, Vec<String>), String> {
    let info = inspect_rust_elf_cdylib(bytes)?;
    Ok((info.exports, info.needed))
}

fn run_rustc(args: &[&str], cwd: &Path) -> Result<(i32, String, String), String> {
    let phase = if args == ["--version"] {
        "version"
    } else {
        "build"
    };
    let _stage = ace_artifacts::stages::Stages::with_tail("abi.rustc", phase);
    // PLAN-967 T-11 (V-ABI-CROSS): an explicit second-toolchain override;
    // the default stays the ambient rustc; identity is recorded per build.
    let program = std::env::var("AC741_RUSTC").unwrap_or_else(|_| "rustc".into());
    let mut command = std::process::Command::new(program);
    command.args(args).current_dir(cwd);
    let run = ace_core::link::run_deadlined_typed(
        &mut command,
        std::time::Duration::from_secs(120),
        ace_core::link::CaptureCaps {
            stdout_max: 1 << 20,
            stderr_max: 1 << 20,
        },
        vec![],
    )
    .map_err(|e| format!("rustc spawn: {e:?}"))?;
    Ok((
        run.exit_code.unwrap_or(-1),
        String::from_utf8_lossy(&run.stdout).into_owned(),
        String::from_utf8_lossy(&run.stderr).into_owned(),
    ))
}

/// Build the F0 provider cdylib from the frozen source + the generated
/// shim (one rustc closure). `root` is the caller-owned scratch root
/// (plan-artifacts scope for tests).
pub fn build_f0(root: &Path) -> Result<RustProviderBuild, String> {
    build_source(root, &f0_text_provider_source_for_host())
}

/// Same build closure for a (possibly edited) provider source — the
/// identity/rebind leg rebuilds the unit from new provider bytes.
pub fn build_source(root: &Path, source: &str) -> Result<RustProviderBuild, String> {
    source_provider(root, source, None)
}

/// Load a source-bound prebuilt provider without invoking a compiler or writing build files.
pub fn load_prepared_source(
    root: &Path,
    source: &str,
    rustc_identity: &str,
) -> Result<RustProviderBuild, String> {
    source_provider(root, source, Some(rustc_identity))
}

fn source_provider(
    root: &Path,
    source: &str,
    prepared_rustc: Option<&str>,
) -> Result<RustProviderBuild, String> {
    let crate_dir = root.join("f0-provider-crate");
    let out = root.join("out");
    let mut build = describe_rust_provider(
        source,
        prepared_rustc.unwrap_or_default().to_owned(),
        out.join(cdylib_filename("f0_text_provider")),
        out.join(staticlib_filename("f0_text_provider")),
    )?;
    if prepared_rustc.is_none() {
        let src = crate_dir.join("src");
        std::fs::create_dir_all(&src).map_err(|e| e.to_string())?;
        std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
        std::fs::write(src.join("provider.rs"), source).map_err(|e| e.to_string())?;
        std::fs::write(src.join("shim.rs"), &build.shim_source).map_err(|e| e.to_string())?;
        // The crate root is the FLAT concatenation of the provider source and
        // the generated shim (inner doc comments and items splice legally;
        // `--cap-lints allow` covers the mixed-use lint surface).
        std::fs::write(
            src.join("lib.rs"),
            format!(
                "{}\n// PLAN-967 F0 build unit: provider + generated shim, one closure.\n{}",
                source, build.shim_source
            ),
        )
        .map_err(|e| e.to_string())?;

        build.rustc_identity = rustc_identity(&crate_dir)?;
    }
    // PLAN-980 HELLO：新鲜度缓存——同 (provider digest, shim digest, rustc
    // identity) 且 cdylib/staticlib 在位时跳过 rustc 编译（显式预构建
    // 阶段的测试纪律：测试及其子进程不编译前置）。缓存只认输入身份，不认
    // 时间戳；编辑源（identity/rebind 腿）digest 变化即自然重建。
    let shim_digest = auto_bindgen::rust_import::shim_digest(&build.shim_source);
    let stamp = format!(
        "{}\n{shim_digest}\n{}\n",
        build.provider_digest, build.rustc_identity
    );
    let stamp_path = out.join("f0-build-stamp.txt");
    let cached = stamp_path.is_file()
        && std::fs::read_to_string(&stamp_path)
            .map(|s| s == stamp)
            .unwrap_or(false)
        && build.cdylib.is_file()
        && build.staticlib.is_file();
    if !cached {
        if prepared_rustc.is_some() {
            return Err(format!(
                "prepared Rust provider missing or stale at {}",
                out.display()
            ));
        }
        let combined = cfg!(all(windows, target_env = "msvc"))
            && std::env::var_os("NEXTEST").is_some()
            && std::env::var("AUTO_TEST_DOMAIN").as_deref() == Ok("ace")
            && std::env::var_os("AC741_RUSTC").is_none()
            && std::env::var("ACE_TEST_DUAL_LIBS").as_deref() != Ok("0");
        let compile = |kind: &str| -> Result<(), String> {
            let mut args = vec![
                "--edition",
                "2021",
                "--crate-type",
                kind,
                "--crate-name",
                "f0_text_provider",
                "--cap-lints",
                "allow",
                "src/lib.rs",
                "--out-dir",
                out.to_str().ok_or("non-utf8 out dir")?,
            ];
            if combined {
                args.extend(["--crate-type", "staticlib"]);
            }
            if cfg!(target_os = "linux") && kind == "cdylib" {
                // Only the Linux cdylib has the M2Build receipt size constraint.
                args.extend(["-C", "strip=debuginfo"]);
            }
            let (code, _out, err) = run_rustc(&args, &crate_dir)?;
            if code != 0 {
                let outputs = if combined { "cdylib+staticlib" } else { kind };
                return Err(format!("rustc {outputs} build failed: {err}"));
            }
            Ok(())
        };
        compile("cdylib")?;
        if !combined {
            compile("staticlib")?;
        }
    }
    if !build.cdylib.is_file() {
        return Err(format!("cdylib not produced at {}", build.cdylib.display()));
    }
    if !build.staticlib.is_file() {
        return Err(format!(
            "staticlib not produced at {}",
            build.staticlib.display()
        ));
    }
    if !cached {
        std::fs::write(&stamp_path, &stamp).map_err(|e| e.to_string())?;
    }
    Ok(build)
}

/// The controlled async provider fixture (PLAN-967 T-08).
pub fn f0_async_provider_source() -> &'static str {
    include_str!("../rustside/f0_async.rs")
}

/// Build a RAW cdylib from a provider source (no importer, no manifest —
/// for controlled fixtures whose shape is outside the auto-imported F0
/// domain; bindings/manifests stay auto-derived wherever they exist).
pub fn build_raw_cdylib(root: &Path, source: &str, crate_name: &str) -> Result<PathBuf, String> {
    let dir = root.join(format!("raw-{crate_name}"));
    let src = dir.join("src");
    let out = root.join("out");
    std::fs::create_dir_all(&src).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    std::fs::write(src.join("lib.rs"), source).map_err(|e| e.to_string())?;
    let (code, _o, err) = run_rustc(
        &[
            "--edition",
            "2021",
            "--crate-type",
            "cdylib",
            "--crate-name",
            crate_name,
            "--cap-lints",
            "allow",
            "src/lib.rs",
            "--out-dir",
            out.to_str().ok_or("non-utf8 out dir")?,
        ],
        &dir,
    )?;
    if code != 0 {
        return Err(format!("rustc cdylib build failed: {err}"));
    }
    let dll = out.join(cdylib_filename(crate_name));
    if !dll.is_file() {
        return Err(format!("cdylib not produced at {}", dll.display()));
    }
    Ok(dll)
}

#[cfg(all(target_os = "linux", not(target_env = "musl")))]
mod linux_dl {
    use core::ffi::{c_char, c_int, c_void};
    use std::ffi::{CStr, CString};
    use std::path::Path;

    const RTLD_LOCAL: c_int = 0;
    const RTLD_NOW: c_int = 2;

    extern "C" {
        fn dlopen(filename: *const c_char, flag: c_int) -> *mut c_void;
        fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
        fn dlclose(handle: *mut c_void) -> c_int;
        fn dlerror() -> *const c_char;
    }

    fn take_dlerror() -> String {
        let ptr = unsafe { dlerror() };
        if ptr.is_null() {
            "unknown dlerror".into()
        } else {
            unsafe { CStr::from_ptr(ptr) }
                .to_string_lossy()
                .into_owned()
        }
    }

    pub(super) fn open(path: &Path) -> Result<*mut c_void, String> {
        let raw = path.to_str().ok_or("non-utf8 path")?;
        if !raw.contains('/') {
            return Err(format!(
                "foreign.load: provider path must include a directory separator (refusing implicit search for `{raw}`)"
            ));
        }
        if !path.is_file() {
            return Err(format!("foreign.load: provider file not found at {raw}"));
        }
        let cpath =
            CString::new(raw).map_err(|_| "foreign.load: provider path contains interior NUL")?;
        unsafe {
            let _ = dlerror();
        }
        let handle = unsafe { dlopen(cpath.as_ptr(), RTLD_NOW | RTLD_LOCAL) };
        if handle.is_null() {
            return Err(format!("dlopen failed for {raw}: {}", take_dlerror()));
        }
        Ok(handle)
    }

    pub(super) fn symbol(handle: *mut c_void, name: &str) -> Option<*const c_void> {
        let Ok(cname) = CString::new(name) else {
            return None;
        };
        let sym = unsafe { dlsym(handle, cname.as_ptr()) };
        if sym.is_null() {
            None
        } else {
            Some(sym as *const c_void)
        }
    }

    pub(super) fn close(handle: *mut c_void) {
        if !handle.is_null() {
            unsafe {
                dlclose(handle);
            }
        }
    }
}

/// A raw loaded library: keeps the OS handle alive; resolves one symbol
/// at a time; dropping frees exactly once.
#[cfg(windows)]
pub struct RawLibrary {
    library: windows_sys::Win32::Foundation::HMODULE,
}

#[cfg(windows)]
impl RawLibrary {
    pub fn load(path: &Path) -> Result<Self, String> {
        let wide: Vec<u16> = path
            .to_str()
            .ok_or("non-utf8 path")?
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let library =
            unsafe { windows_sys::Win32::System::LibraryLoader::LoadLibraryW(wide.as_ptr()) };
        if library.is_null() {
            return Err(format!("LoadLibraryW failed for {}", path.display()));
        }
        Ok(Self { library })
    }

    /// Resolve an exported symbol (raw pointer).
    pub fn symbol(&self, name: &str) -> Option<*const core::ffi::c_void> {
        let bytes: Vec<u8> = name.bytes().chain(std::iter::once(0)).collect();
        let sym = unsafe {
            windows_sys::Win32::System::LibraryLoader::GetProcAddress(self.library, bytes.as_ptr())
        };
        sym.map(|p| p as *const core::ffi::c_void)
    }
}

#[cfg(windows)]
impl Drop for RawLibrary {
    fn drop(&mut self) {
        if !self.library.is_null() {
            unsafe {
                windows_sys::Win32::Foundation::FreeLibrary(self.library as _);
            }
        }
    }
}

/// A raw loaded shared library on Linux/glibc (`dlopen` with `RTLD_NOW | RTLD_LOCAL`).
#[cfg(all(target_os = "linux", not(target_env = "musl")))]
pub struct RawLibrary {
    library: *mut core::ffi::c_void,
}

#[cfg(all(target_os = "linux", not(target_env = "musl")))]
impl RawLibrary {
    pub fn load(path: &Path) -> Result<Self, String> {
        Ok(Self {
            library: linux_dl::open(path)?,
        })
    }

    /// Resolve an exported symbol (raw pointer).
    pub fn symbol(&self, name: &str) -> Option<*const core::ffi::c_void> {
        linux_dl::symbol(self.library, name)
    }
}

#[cfg(all(target_os = "linux", not(target_env = "musl")))]
impl Drop for RawLibrary {
    fn drop(&mut self) {
        linux_dl::close(self.library);
        self.library = core::ptr::null_mut();
    }
}

/// Fail-closed placeholder on musl Linux targets where dynamic `dlopen` is unsupported.
#[cfg(all(target_os = "linux", target_env = "musl"))]
pub struct RawLibrary;

#[cfg(all(target_os = "linux", target_env = "musl"))]
impl RawLibrary {
    pub fn load(_path: &Path) -> Result<Self, String> {
        Err(
            "foreign.load: musl Linux target does not support dynamic provider dlopen; use x86_64-unknown-linux-gnu"
                .into(),
        )
    }

    pub fn symbol(&self, _name: &str) -> Option<*const core::ffi::c_void> {
        None
    }
}

/// The host authority for the F0 provider build (the compile host's
/// current review registry entry; the loaded library backs the symbols).
pub fn f0_authority(
    build: &RustProviderBuild,
    binding_generation: u64,
) -> ace_foreign_contract::manual::HostAuthority {
    ace_foreign_contract::manual::HostAuthority {
        review_id: build.manual.review_id.clone(),
        contract_digest: build.manual.contract_digest().unwrap(),
        provider: build.manual.provider.clone(),
        provider_digest: build.provider_digest.clone(),
        header_digest: build.manual.header_digest.clone(),
        physical_table_digest: build.manual.physical_table_digest.clone(),
        target: build.manual.target.clone(),
        capabilities: build.manual.facts.capabilities.iter().cloned().collect(),
        available_symbols: build
            .manual
            .facts
            .functions
            .iter()
            .map(|f| f.symbol.clone())
            .collect(),
        binding_generation,
    }
}

/// PLAN-967 T-10: the frozen C provider header (the annotations ARE the
/// metadata) and its implementation.
pub fn f0_c_header() -> &'static str {
    include_str!("../cside/f0_c.h")
}
pub fn f0_c_source() -> &'static str {
    include_str!("../cside/f0_c.c")
}

/// One imported C provider: the derived manifest plus the compiled real
/// provider object (cl.exe, observed include closure).
#[cfg(windows)]
pub struct CProvider {
    pub manifest: ace_foreign_contract::manual::ManualManifest,
    pub object: std::path::PathBuf,
    pub include_closure: Vec<std::path::PathBuf>,
    pub provider_digest: String,
    /// the extracted enum constants (standalone bindings for consumers)
    pub constants: Vec<(String, i32)>,
}

/// Import a C provider PROJECT: preprocess `<root>/<name>.h` with the
/// REAL preprocessor, derive the manifest from the annotations + the
/// preprocessed declarations, admit it, and compile `<root>/<name>.c`
/// with cl.exe (returning the observed include closure). Every identity
/// derives from the project files; no hand-written manifest exists.
#[cfg(windows)]
pub fn open_c_provider(root: &Path, name: &str) -> Result<CProvider, String> {
    let header_path = root.join(format!("{name}.h"));
    let source_path = root.join(format!("{name}.c"));
    if !header_path.is_file() {
        return Err(format!(
            "c-import.provider-missing: `use.c {name}` found no header at {}",
            header_path.display()
        ));
    }
    if !source_path.is_file() {
        return Err(format!(
            "c-import.provider-missing: `use.c {name}` found no implementation at {}",
            source_path.display()
        ));
    }
    let raw_header = std::fs::read_to_string(&header_path)
        .map_err(|e| format!("c-import.provider-read: {e}"))?;
    let provider_header = auto_bindgen::c_import::parse_provider_header(&raw_header)
        .map_err(|e| format!("{}: {}", e.code, e.message))?;
    if provider_header.name != name {
        return Err(format!(
            "c-import.provider-name: header declares `{}` but the source imports `{name}`",
            provider_header.name
        ));
    }
    let entries = auto_bindgen::c_import::parse_annotations(&raw_header)
        .map_err(|e| format!("{}: {}", e.code, e.message))?;
    let preprocessed = crate::ctool::preprocess_c(&header_path, root)
        .map_err(|e| format!("c-import.preprocess: {e}"))?;
    auto_bindgen::c_import::audit_shapes(&raw_header)
        .map_err(|e| format!("{}: {}", e.code, e.message))?;
    let decls = auto_bindgen::c_import::parse_declarations(&preprocessed);
    let constants = auto_bindgen::c_import::extract_constants(&decls);
    let inline_shim = auto_bindgen::c_import::generate_inline_shim(&decls, &entries);
    let provider_digest = ace_foreign_contract::blake3_hex(raw_header.as_bytes());
    let manifest = auto_bindgen::c_import::to_manual_manifest(
        name,
        &entries,
        &decls,
        "f0-c-provider/1",
        &provider_digest,
    )
    .map_err(|e| format!("{}: {}", e.code, e.message))?;
    // the REAL provider object (include closure observed by cl itself)
    let build_dir = root.join(format!(".c-build-{name}"));
    std::fs::create_dir_all(&build_dir).map_err(|e| e.to_string())?;
    std::fs::write(build_dir.join(format!("{name}.c")), {
        // compile from a copy beside the header so `#include "f0_c.h"` resolves
        std::fs::read_to_string(&source_path).map_err(|e| e.to_string())?
    })
    .map_err(|e| e.to_string())?;
    std::fs::copy(&header_path, build_dir.join(format!("{name}.h"))).map_err(|e| e.to_string())?;
    // PLAN-967 T-15: the project's OTHER headers/sources (the staged
    // dependency files — e.g. the pinned amalgamation) stage beside the
    // copy too, so the provider's own `#include "sqlite3.h"` resolves
    // in the build dir exactly like in the project dir.
    if let Ok(entries) = std::fs::read_dir(root) {
        for entry in entries.flatten() {
            let file = entry.file_name().to_string_lossy().into_owned();
            if (file.ends_with(".h") || file.ends_with(".c"))
                && file != format!("{name}.h")
                && file != format!("{name}.c")
            {
                let dest = build_dir.join(&*entry.file_name());
                if !dest.is_file() {
                    std::fs::copy(entry.path(), &dest).map_err(|e| e.to_string())?;
                }
            }
        }
    }
    // the generated static-inline shim joins the provider build (one
    // closure: the header bodies are the implementation)
    if let Some(shim) = inline_shim {
        std::fs::write(build_dir.join("inline_shim.c"), shim).map_err(|e| e.to_string())?;
        let shim_obj = build_dir.join("inline_shim.obj");
        crate::ctool::compile_c(&build_dir.join("inline_shim.c"), &build_dir, &shim_obj)
            .map_err(|e| format!("c-import.inline-shim: {e}"))?;
    }
    let obj = build_dir.join(format!("{name}.obj"));
    let include_closure =
        crate::ctool::compile_c_with_deps(&build_dir.join(format!("{name}.c")), &build_dir, &obj)
            .map_err(|e| format!("c-import.compile: {e}"))?;
    Ok(CProvider {
        manifest,
        object: obj,
        include_closure,
        provider_digest,
        constants,
    })
}

/// The C provider's host authority (header digest = provider identity).
#[cfg(windows)]
pub fn c_authority(
    provider: &CProvider,
    binding_generation: u64,
) -> ace_foreign_contract::manual::HostAuthority {
    let m = &provider.manifest;
    ace_foreign_contract::manual::HostAuthority {
        review_id: m.review_id.clone(),
        contract_digest: m.contract_digest().unwrap(),
        provider: m.provider.clone(),
        provider_digest: provider.provider_digest.clone(),
        header_digest: m.header_digest.clone(),
        physical_table_digest: m.physical_table_digest.clone(),
        target: m.target.clone(),
        capabilities: m.facts.capabilities.iter().cloned().collect(),
        available_symbols: m.facts.functions.iter().map(|f| f.symbol.clone()).collect(),
        binding_generation,
    }
}

// ---------------------------------------------------------------------------
// PLAN-967 T-15: pinned REAL libraries (V-15) — serde_json (Rust) and
// SQLite (C). A clean project configures ONLY the dependency (a `dep`
// annotation / the staged amalgamation) and the public use import; the
// binding, shim, manifest and build unit all derive from those bytes.
// ---------------------------------------------------------------------------

/// The frozen REAL-LIBRARY Rust provider (pinned serde_json via its own
/// `dep` annotation).
pub fn f0_json_provider_source() -> &'static str {
    include_str!("../rustside/f0_json.rs")
}

/// PLAN-967 T-05 F1: the frozen INDEPENDENT generic tag-frame provider
/// (receiver/positionals/kwargs over `p967.frame/1`).
pub fn f0_tframe_provider_source() -> &'static str {
    include_str!("../rustside/f0_tframe.rs")
}

// ---- PLAN-1026 T-03: the CPython adapter (py/1, profile py-bridge.v1) ----

/// The annotated py-bridge provider source (the pinned pyo3 dependency
/// rides the `dep` line into the B-01 source build closure).
pub fn py_bridge_provider_source() -> &'static str {
    include_str!("../../foreign-contract/py/py_bridge_provider.rs")
}

/// The T-01-frozen interpreter home (overridable; the only supported
/// CPython for v1 is the 3.14 x64 GIL build installed there).
#[cfg(windows)]
pub fn py_home() -> String {
    std::env::var("AUTO_PYTHON_HOME").unwrap_or_else(|_| "C:/Python314".to_string())
}

/// Ensure `python314.dll` is resolvable when the provider cdylib is
/// loaded (LoadLibraryW searches PATH; the Python home is prepended
/// idempotently before any provider load).
#[cfg(windows)]
pub fn ensure_python_dll_path() {
    let home = py_home();
    let path = std::env::var("PATH").unwrap_or_default();
    let present = path.split(';').any(|p| {
        p.trim_end_matches('\\')
            .eq_ignore_ascii_case(home.trim_end_matches('/'))
    });
    if !present {
        std::env::set_var("PATH", format!("{home};{path}"));
    }
}

/// The prepared py-bridge build: a persistent build root under the OS
/// temp dir keyed by the provider and generated shim bytes,
/// guarded by a lock file so concurrent runners cannot race the unit.
#[cfg(windows)]
pub fn py_bridge_shared_build() -> Result<&'static RustProviderBuild, String> {
    static BUILD: std::sync::OnceLock<Result<RustProviderBuild, String>> =
        std::sync::OnceLock::new();
    BUILD
        .get_or_init(|| {
            let source = py_bridge_provider_source();
            let manifest = auto_bindgen::rust_import::import(source)
                .map_err(|e| format!("{}: {}", e.code, e.message))?;
            let shim_source = auto_bindgen::rust_import::generate_shim(&manifest);
            let provider_digest = auto_bindgen::rust_import::provider_digest(source);
            let shim_digest = auto_bindgen::rust_import::shim_digest(&shim_source);
            let cache_key = auto_bindgen::rust_import::provider_digest(
                &format!("{provider_digest}:{shim_digest}"),
            );
            let root = std::env::temp_dir()
                .join("p1026-py-bridge-unit")
                .join(cache_key);
            std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
            let lock = root.join(".build-lock");
            let stale_after = std::time::Duration::from_secs(600);
            let deadline = std::time::Instant::now() + stale_after;
            loop {
                match std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&lock)
                {
                    Ok(_) => break,
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                        let stale = lock
                            .metadata()
                            .ok()
                            .and_then(|m| m.modified().ok())
                            .map(|t| t.elapsed().unwrap_or_default() > stale_after)
                            .unwrap_or(false);
                        if stale {
                            let _ = std::fs::remove_file(&lock);
                            continue;
                        }
                        if std::time::Instant::now() > deadline {
                            return Err(
                                "py-bridge build lock timeout (another builder stuck?)".into()
                            );
                        }
                        std::thread::sleep(std::time::Duration::from_millis(200));
                    }
                    Err(e) => return Err(e.to_string()),
                }
            }
            // The source-bound path avoids rewriting a DLL another process has loaded.
            let cdylib = root.join("cargo-unit/target/debug/provider_unit.dll");
            let staticlib = root.join("cargo-unit/target/debug/provider_unit.lib");
            let built = if cdylib.is_file() && staticlib.is_file() {
                let manual = auto_bindgen::rust_import::to_manual_manifest(
                    &manifest,
                    "f0-rust-provider/1",
                    &provider_digest,
                    &shim_digest,
                )?;
                let (code, out, _err) = run_rustc(&["--version"], &root)?;
                if code != 0 {
                    return Err("py-bridge fast path: rustc --version failed".into());
                }
                RustProviderBuild {
                    cdylib,
                    staticlib,
                    manifest,
                    shim_source,
                    manual,
                    provider_digest,
                    rustc_identity: out.trim().to_string(),
                }
            } else {
                build_cargo_provider(&root, source)?
            };
            let _ = std::fs::remove_file(&lock);
            Ok(built)
        })
        .as_ref()
        .map_err(|e| e.clone())
}

/// Read the explicitly prepared AV Python provider without building anything.
#[cfg(windows)]
pub fn load_prepared_py_bridge(root: &Path) -> Result<RustProviderBuild, String> {
    fn prepared_error(message: impl std::fmt::Display) -> String {
        format!("foreign.prepared: Python provider: {message}")
    }

    let descriptor = std::fs::read(root.join("py.descriptor.json")).map_err(prepared_error)?;
    let descriptor: serde_json::Value =
        serde_json::from_slice(&descriptor).map_err(prepared_error)?;
    if descriptor["schema"] != "plan1093.provider-descriptor/1"
        || descriptor["kind"] != "rust"
        || descriptor["provider"] != "py"
    {
        return Err(prepared_error("invalid descriptor identity"));
    }
    let rustc_identity = descriptor["rustc_identity"]
        .as_str()
        .filter(|value| !value.is_empty())
        .ok_or_else(|| prepared_error("missing rustc identity"))?;
    let out = root.join("out");
    let build = describe_rust_provider(
        py_bridge_provider_source(),
        rustc_identity.to_string(),
        out.join("py_bridge.dll"),
        out.join("py_bridge.lib"),
    )
    .map_err(prepared_error)?;
    let shim_digest = auto_bindgen::rust_import::shim_digest(&build.shim_source);
    let want_stamp = format!("{}\n{shim_digest}\n{rustc_identity}\n", build.provider_digest);
    let stamp = std::fs::read_to_string(out.join("py-build-stamp.txt")).map_err(prepared_error)?;
    if stamp != want_stamp || !build.staticlib.is_file() {
        return Err(prepared_error("stale or incomplete provider closure"));
    }
    let dll = std::fs::read(&build.cdylib).map_err(prepared_error)?;
    let hash = ace_core::runtime_contract::sha256_hex(&dll);
    if descriptor["artifact_sha256"] != hash.as_str() {
        return Err(prepared_error("DLL digest mismatch"));
    }
    Ok(build)
}

/// Open the py-bridge provider as a foreign session at `generation`
/// (interpreter DLL resolution first, then the shared prepared build).
#[cfg(windows)]
pub fn open_py_bridge_session(generation: u64) -> Result<F0Session, String> {
    ensure_python_dll_path();
    let build = py_bridge_shared_build()?;
    open_session_from_build(build, generation)
}

/// `// auto-ffi dep <name> <spec>` lines are the clean project's whole
/// dependency configuration: the importer ignores them (they are not fn
/// metadata) and the cargo build unit consumes them verbatim. The
/// `(name, version)` projection of every declaration.
pub fn provider_deps(source: &str) -> Vec<(String, String)> {
    provider_dep_specs(source)
        .unwrap_or_default()
        .into_iter()
        .map(|dep| (dep.name, dep.version))
        .collect()
}

/// One `// auto-ffi dep` declaration: `<name> <version-spec>` and the
/// optional inline keys `default-features=<bool>` / `features=<a,b,..>`
/// (PLAN-1123: a crate whose default backend is absent from the offline
/// registry is pinned to the backend that is).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DepSpec {
    pub name: String,
    pub version: String,
    pub default_features: bool,
    pub features: Vec<String>,
}

impl DepSpec {
    fn parse(rest: &str) -> Option<DepSpec> {
        let mut words = rest.split_whitespace();
        let name = words.next()?;
        let version = words.next()?;
        let mut spec = DepSpec {
            name: name.to_string(),
            version: version.to_string(),
            default_features: true,
            features: Vec::new(),
        };
        for word in words {
            match word.strip_prefix("default-features=") {
                Some("true") => spec.default_features = true,
                Some("false") => spec.default_features = false,
                Some(_) => return None,
                None => match word.strip_prefix("features=") {
                    Some(list) if !list.is_empty() => {
                        spec.features.extend(list.split(',').map(str::to_string))
                    }
                    Some(_) => return None,
                    // extra words were never part of a declaration
                    None => {}
                },
            }
        }
        Some(spec)
    }

    /// A declaration that can be written into the generated Cargo.toml
    /// without escaping (the locked lane refuses anything else by name).
    fn valid(&self) -> bool {
        let identifier = |text: &str| {
            !text.is_empty()
                && text.bytes().all(|b| {
                    b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'/' || b == b'+'
                })
        };
        identifier(&self.name)
            && !self.version.is_empty()
            && !self.version.contains(['"', '\\', '\n', '\r'])
            && self.features.iter().all(|feature| identifier(feature))
    }

    /// The Cargo.toml dependency line: the plain form keeps the bytes of a
    /// two-word declaration unchanged.
    fn toml(&self) -> String {
        if self.default_features && self.features.is_empty() {
            return format!("{} = \"{}\"\n", self.name, self.version);
        }
        let mut line = format!("{} = {{ version = \"{}\"", self.name, self.version);
        if !self.default_features {
            line.push_str(", default-features = false");
        }
        if !self.features.is_empty() {
            line.push_str(", features = [");
            line.push_str(
                &self
                    .features
                    .iter()
                    .map(|feature| format!("\"{feature}\""))
                    .collect::<Vec<_>>()
                    .join(", "),
            );
            line.push(']');
        }
        line.push_str(" }\n");
        line
    }
}

/// Every `// auto-ffi dep` declaration of the source, in order. A
/// malformed inline key is the named declaration failure (never a
/// silently narrowed dependency).
pub fn provider_dep_specs(source: &str) -> Result<Vec<DepSpec>, String> {
    let mut deps = Vec::new();
    for line in source.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("// auto-ffi dep ") {
            let spec = DepSpec::parse(rest.trim())
                .filter(DepSpec::valid)
                .ok_or_else(|| format!("invalid Rust dependency declaration: {rest}"))?;
            deps.push(spec);
        }
    }
    Ok(deps)
}

/// Build a provider with REAL pinned dependencies (the B-01 source-mode
/// build closure): a real Cargo unit — Cargo.toml generated from the
/// provider's `dep` annotations, the provider + the GENERATED shim flat
/// in src/, `cargo build --offline`. Both closure products
/// (cdylib + staticlib) come out of the same invocation. A failed
/// dependency resolution (wrong version / missing crate) is a NAMED
/// error carrying cargo's own diagnostics — never a silent tool change.
pub fn build_cargo_provider(
    root: &Path,
    provider_source: &str,
) -> Result<RustProviderBuild, String> {
    build_cargo_provider_with_lock(root, provider_source, None)
}

/// Build the same Cargo unit against an explicit, immutable resolution.
pub fn build_locked_cargo_provider(
    root: &Path,
    provider_source: &str,
    lock: &str,
) -> Result<RustProviderBuild, String> {
    build_cargo_provider_with_lock(root, provider_source, Some(lock))
}

fn build_cargo_provider_with_lock(
    root: &Path,
    provider_source: &str,
    lock: Option<&str>,
) -> Result<RustProviderBuild, String> {
    let target = host_rust_target();
    let manifest = auto_bindgen::rust_import::import(provider_source)
        .map_err(|e| format!("{}: {}", e.code, e.message))?;
    let shim_source = auto_bindgen::rust_import::generate_shim(&manifest);
    let provider_digest = auto_bindgen::rust_import::provider_digest(provider_source);
    let manual = auto_bindgen::rust_import::to_manual_manifest_for_target(
        &manifest,
        "f0-rust-provider/1",
        &provider_digest,
        &auto_bindgen::rust_import::shim_digest(&shim_source),
        target,
    )?;

    let dir = root.join("cargo-unit");
    let src = dir.join("src");
    std::fs::create_dir_all(&src).map_err(|e| e.to_string())?;

    let mut toml = String::from(
        "[package]
name = \"provider_unit\"
version = \"0.1.0\"
edition = \"2021\"

[lib]
crate-type = [\"cdylib\", \"staticlib\"]
path = \"src/lib.rs\"

[dependencies]
",
    );
    let deps =
        provider_dep_specs(provider_source).map_err(|error| format!("f0.cargo-dep: {error}"))?;
    for dep in &deps {
        toml.push_str(&dep.toml());
    }
    // PLAN-1123: the unit stays a standalone package wherever its closure
    // is prepared — under a workspace tree cargo would otherwise adopt the
    // enclosing root and refuse the package as a non-member. Its dependency
    // closure compiles size-optimized INSIDE the dev profile (the unit
    // itself stays unoptimized): M2Build publishes a project's products
    // hex-encoded in one receipt under the artifact store's 8 MiB staging
    // budget, which a debug rustls + ring unit (~3.1 MiB of DLL) cannot
    // cross; at `opt-level = "s"` it is ~1.7 MiB.
    toml.push_str("\n[workspace]\n\n[profile.dev.package.\"*\"]\nopt-level = \"s\"\n");
    if cfg!(target_os = "linux") {
        toml.push_str("\n[profile.dev]\nstrip = \"debuginfo\"\n");
    }
    std::fs::write(dir.join("Cargo.toml"), toml).map_err(|e| e.to_string())?;
    if let Some(lock) = lock {
        std::fs::write(dir.join("Cargo.lock"), lock).map_err(|e| e.to_string())?;
    }
    std::fs::write(
        src.join("lib.rs"),
        format!(
            "{provider_source}\n// PLAN-967 T-15 cargo unit: provider + generated shim, one closure.\n{shim_source}"
        ),
    )
    .map_err(|e| e.to_string())?;

    let (code, _out, err) = run_rustc(&["--version"], &dir)?;
    if code != 0 {
        return Err(format!("rustc --version failed: {err}"));
    }
    let rustc_identity = _out.trim().to_string();

    let mut cmd = std::process::Command::new("cargo");
    // F4 (2026-11-14 discipline): dev profile — no routine release path
    // in the daily lane; the artifacts land under target/debug
    cmd.args(["build", "--offline"])
        .current_dir(&dir)
        .env_remove("CARGO_TARGET_DIR");
    if lock.is_some() {
        cmd.arg("--locked");
        if let Some(compiler) = std::env::var_os("AC741_RUSTC") {
            cmd.env("RUSTC", compiler);
        }
    }
    let run = ace_core::link::run_deadlined_typed(
        &mut cmd,
        std::time::Duration::from_secs(300),
        ace_core::link::CaptureCaps {
            stdout_max: 1 << 20,
            stderr_max: 1 << 20,
        },
        vec![],
    )
    .map_err(|e| format!("f0.cargo-build: cargo spawn: {e:?}"))?;
    if run.exit_code != Some(0) {
        return Err(format!(
            "f0.cargo-build: cargo exited {:?}: {}",
            run.exit_code,
            String::from_utf8_lossy(&run.stderr).trim()
        ));
    }
    let out = dir.join("target/debug");
    let cdylib = out.join(cdylib_filename("provider_unit"));
    if !cdylib.is_file() {
        return Err(format!(
            "f0.cargo-build: cdylib not produced at {}",
            cdylib.display()
        ));
    }
    let staticlib = out.join(staticlib_filename("provider_unit"));
    if !staticlib.is_file() {
        return Err(format!(
            "f0.cargo-build: staticlib not produced at {}",
            staticlib.display()
        ));
    }
    Ok(RustProviderBuild {
        cdylib,
        staticlib,
        manifest,
        shim_source,
        manual,
        provider_digest,
        rustc_identity,
    })
}

// ---- T-15 C side: the pinned REAL SQLite amalgamation ----

/// The frozen REAL-LIBRARY C provider header/implementation (the real
/// sqlite3 open/exec/prepare/step/close line behind view frames).
pub fn p967_sqlite_header() -> &'static str {
    include_str!("../cside/p967_sqlite.h")
}
pub fn p967_sqlite_source() -> &'static str {
    include_str!("../cside/p967_sqlite.c")
}

/// The SQLite version a staged amalgamation declares — a CONTENT read
/// of its own sqlite3.h (`#define SQLITE_VERSION "x.y.z"`).
pub fn sqlite_version_of(sqlite_dir: &Path) -> Result<String, String> {
    let header_path = sqlite_dir.join("sqlite3.h");
    let header = std::fs::read_to_string(&header_path).map_err(|e| {
        format!(
            "f0.sqlite-missing: cannot read {}: {e}",
            header_path.display()
        )
    })?;
    for line in header.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("#define SQLITE_VERSION") {
            let v = rest.trim().trim_matches('"');
            if v.chars().next().is_some_and(|c| c.is_ascii_digit()) {
                return Ok(v.to_string());
            }
        }
    }
    Err("f0.sqlite-missing: sqlite3.h declares no SQLITE_VERSION".into())
}

/// Locate the PINNED SQLite amalgamation by CONTENT: the cargo registry
/// source whose sqlite3.h declares exactly `expected`. Pinning is a
/// content fact, not a directory-name guess.
#[cfg(windows)]
pub fn locate_pinned_sqlite(expected: &str) -> Result<PathBuf, String> {
    let home = std::env::var("USERPROFILE")
        .map_err(|_| "f0.sqlite-missing: no USERPROFILE".to_string())?;
    let src_root = PathBuf::from(&home).join(".cargo/registry/src");
    let mut candidates = Vec::new();
    if let Ok(mirrors) = std::fs::read_dir(&src_root) {
        for mirror in mirrors.flatten() {
            if let Ok(packages) = std::fs::read_dir(mirror.path()) {
                for pkg in packages.flatten() {
                    if pkg
                        .file_name()
                        .to_string_lossy()
                        .starts_with("libsqlite3-sys-")
                    {
                        candidates.push(pkg.path().join("sqlite3"));
                    }
                }
            }
        }
    }
    for dir in &candidates {
        if sqlite_version_of(dir).as_deref() == Ok(expected) {
            return Ok(dir.clone());
        }
    }
    // Offline fallback: if only the .crate archive is present in
    // `.cargo/registry/cache`, extract `sqlite3.c` + `sqlite3.h` from the
    // matching archive into a deterministic temp staging directory so
    // `verify_sqlite_pin` still validates content unchanged.
    let cache_root = PathBuf::from(&home).join(".cargo/registry/cache");
    let stage_dir = std::env::temp_dir().join(format!("ace-sqlite-pin-{expected}"));
    if sqlite_version_of(&stage_dir).as_deref() == Ok(expected)
        && stage_dir.join("sqlite3.c").is_file()
    {
        return Ok(stage_dir);
    }
    let mut cache_crates = Vec::new();
    if let Ok(mirrors) = std::fs::read_dir(&cache_root) {
        for mirror in mirrors.flatten() {
            if let Ok(entries) = std::fs::read_dir(mirror.path()) {
                for entry in entries.flatten() {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    if name.starts_with("libsqlite3-sys-") && name.ends_with(".crate") {
                        cache_crates.push(entry.path());
                    }
                }
            }
        }
    }
    for crate_path in &cache_crates {
        let Some(stem) = crate_path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
        else {
            continue;
        };
        let header_member = format!("{stem}/sqlite3/sqlite3.h");
        let Ok(out) = std::process::Command::new("tar")
            .arg("-xOf")
            .arg(crate_path)
            .arg(&header_member)
            .output()
        else {
            continue;
        };
        if !out.status.success() {
            continue;
        }
        let header_text = String::from_utf8_lossy(&out.stdout);
        let matches_pin = header_text.lines().any(|line| {
            let trimmed = line.trim();
            trimmed.starts_with("#define")
                && trimmed.contains("SQLITE_VERSION")
                && trimmed.contains(&format!("\"{expected}\""))
        });
        if !matches_pin {
            continue;
        }
        let _ = std::fs::create_dir_all(&stage_dir);
        let source_member = format!("{stem}/sqlite3/sqlite3.c");
        let Ok(src_out) = std::process::Command::new("tar")
            .arg("-xOf")
            .arg(crate_path)
            .arg(&source_member)
            .output()
        else {
            continue;
        };
        if src_out.status.success()
            && std::fs::write(stage_dir.join("sqlite3.h"), &out.stdout).is_ok()
            && std::fs::write(stage_dir.join("sqlite3.c"), &src_out.stdout).is_ok()
            && sqlite_version_of(&stage_dir).as_deref() == Ok(expected)
        {
            return Ok(stage_dir);
        }
    }
    Err(format!(
        "f0.sqlite-missing: no SQLite {expected} under {} ({} registry candidates, {} cached crates scanned)",
        src_root.display(),
        candidates.len(),
        cache_crates.len()
    ))
}

/// Verify a staged amalgamation against the declared pin — the
/// wrong-version case is a NAMED rejection, never a silent swap.
pub fn verify_sqlite_pin(sqlite_dir: &Path, expected: &str) -> Result<(), String> {
    let found = sqlite_version_of(sqlite_dir)?;
    if found != expected {
        return Err(format!(
            "f0.sqlite-pin: the project pins sqlite ={expected} but the staged amalgamation declares {found}"
        ));
    }
    Ok(())
}

/// Stage the pinned amalgamation files FLAT beside the provider project
/// (the clean project's configured dependency).
pub fn stage_pinned_sqlite(root: &Path, sqlite_dir: &Path) -> Result<(), String> {
    for f in ["sqlite3.c", "sqlite3.h"] {
        std::fs::copy(sqlite_dir.join(f), root.join(f))
            .map_err(|e| format!("f0.sqlite-missing: stage {f}: {e}"))?;
    }
    Ok(())
}

/// The SDK include closure a full-CRT C compilation needs, derived from
/// the same discovery as the lib dirs: `<sdk>/Lib/<ver>/um/x64` ->
/// `<sdk>/Include/<ver>/{ucrt,um,shared,winrt,cppwinrt}`.
#[cfg(windows)]
pub fn sdk_include_dirs() -> Vec<PathBuf> {
    let Ok(um) = ace_core::link::find_sdk_um_dir() else {
        return Vec::new();
    };
    // um = <sdk>/Lib/<ver>/um/x64
    let Some(ver_dir) = um.parent().and_then(|u| u.parent()) else {
        return Vec::new();
    };
    let Some(ver) = ver_dir.file_name() else {
        return Vec::new();
    };
    let Some(sdk_root) = ver_dir.parent().and_then(|l| l.parent()) else {
        return Vec::new();
    };
    let inc = sdk_root.join("Include").join(ver);
    ["ucrt", "um", "shared", "winrt", "cppwinrt"]
        .iter()
        .map(|s| inc.join(s))
        .filter(|d| d.is_dir())
        .collect()
}

/// PLAN-967 T-05: compile ONE C source into a reusable object with the
/// full SDK include closure — the pinned amalgamation compiles ONCE and
/// both the provider DLL and the independent oracle link the same
/// object (test-cost: the 9MiB TU dominates the case's wall time).
#[cfg(windows)]
pub fn compile_c_unit(root: &Path, source: &Path) -> Result<PathBuf, String> {
    let dir = root.join("c-units");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let name = source
        .file_stem()
        .ok_or("unit source without a stem")?
        .to_string_lossy()
        .into_owned();
    let obj = dir.join(format!("{name}.obj"));
    let tool = crate::ctool::find_cl().map_err(|e| format!("cl: {e}"))?;
    let msvc_root = tool
        .cl_exe
        .ancestors()
        .nth(4)
        .ok_or("cannot derive MSVC root from cl path")?;
    let mut cmd = std::process::Command::new(&tool.cl_exe);
    // cl writes its intermediates into the CURRENT directory — pin it to
    // the case-scoped dir so concurrent builds never race on shared .obj
    // paths (two parallel cases both wrote failure_runtime.obj into the
    // workspace root before this pin).
    cmd.current_dir(&dir);
    cmd.args(["-nologo", "-c", "-O1"])
        .arg(source)
        .arg(format!(
            "-I{}",
            source.parent().unwrap_or(Path::new(".")).display()
        ))
        .arg(format!("-I{}", msvc_root.join("include").display()))
        .arg(format!("-Fo:{}", obj.display()));
    for inc in sdk_include_dirs() {
        cmd.arg(format!("-I{}", inc.display()));
    }
    let run = ace_core::link::run_deadlined_typed(
        &mut cmd,
        std::time::Duration::from_secs(300),
        ace_core::link::CaptureCaps {
            stdout_max: 1 << 16,
            stderr_max: 1 << 16,
        },
        vec![],
    )
    .map_err(|e| format!("unit cl spawn: {e:?}"))?;
    if run.exit_code != Some(0) {
        return Err(format!(
            "unit cl exited {:?}: {} | {}",
            run.exit_code,
            String::from_utf8_lossy(&run.stdout).trim(),
            String::from_utf8_lossy(&run.stderr).trim()
        ));
    }
    if !obj.is_file() {
        return Err(format!("unit object not produced at {}", obj.display()));
    }
    Ok(obj)
}

/// Build the INDEPENDENT C oracle executable: `main_c` plus the pinned
/// sources, compiled by the same real cl into a standalone exe — a
/// separate process sharing NO FFI machinery with the provider under
/// test (only the pinned library bytes).
#[cfg(windows)]
pub fn build_c_oracle(
    root: &Path,
    main_c: &str,
    extra_sources: &[PathBuf],
) -> Result<PathBuf, String> {
    let dir = root.join("c-oracle");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("oracle_main.c"), main_c).map_err(|e| e.to_string())?;
    for src in extra_sources {
        let name = src.file_name().ok_or("oracle source without a name")?;
        std::fs::copy(src, dir.join(name)).map_err(|e| e.to_string())?;
    }
    let tool = crate::ctool::find_cl().map_err(|e| format!("cl: {e}"))?;
    let msvc_root = tool
        .cl_exe
        .ancestors()
        .nth(4)
        .ok_or("cannot derive MSVC root from cl path")?;
    let exe = dir.join("p967_oracle.exe");
    let mut cmd = std::process::Command::new(&tool.cl_exe);
    // pin the CWD to the case-scoped dir (concurrent-build isolation)
    cmd.current_dir(&dir);
    cmd.args(["-nologo", "-O1"])
        .arg(dir.join("oracle_main.c"))
        .arg(format!("-I{}", dir.display()))
        .arg(format!("-I{}", msvc_root.join("include").display()))
        .arg(format!("-Fe:{}", exe.display()));
    for inc in sdk_include_dirs() {
        cmd.arg(format!("-I{}", inc.display()));
    }
    for src in extra_sources {
        match src.extension().and_then(|e| e.to_str()) {
            // compilation units (.c) compile in place; PREBUILT objects
            // (.obj, the once-compiled amalgamation) stage and link as-is;
            // staged headers resolve through -I
            Some("c") | Some("obj") => {
                let staged = dir.join(src.file_name().ok_or("oracle source without a name")?);
                if src.extension().and_then(|e| e.to_str()) == Some("obj") {
                    std::fs::copy(src, &staged)
                        .map_err(|e| format!("stage oracle unit {}: {e}", staged.display()))?;
                }
                cmd.arg(&staged);
            }
            _ => {}
        }
    }
    cmd.arg("-link")
        .arg(format!("-LIBPATH:{}", msvc_root.join("lib/x64").display()));
    if let Ok(sdk_um) = ace_core::link::find_sdk_um_dir() {
        if let Some(ucrt) = sdk_um
            .parent()
            .and_then(|um| um.parent())
            .map(|lib| lib.join("ucrt/x64"))
        {
            cmd.arg(format!("-LIBPATH:{}", ucrt.display()));
        }
        cmd.arg(format!("-LIBPATH:{}", sdk_um.display()));
    }
    let run = ace_core::link::run_deadlined_typed(
        &mut cmd,
        std::time::Duration::from_secs(180),
        ace_core::link::CaptureCaps {
            stdout_max: 1 << 16,
            stderr_max: 1 << 16,
        },
        vec![],
    )
    .map_err(|e| format!("oracle cl spawn: {e:?}"))?;
    if run.exit_code != Some(0) {
        return Err(format!(
            "oracle cl exited {:?}: {} | {}",
            run.exit_code,
            String::from_utf8_lossy(&run.stdout).trim(),
            String::from_utf8_lossy(&run.stderr).trim()
        ));
    }
    if !exe.is_file() {
        return Err(format!("oracle exe not produced at {}", exe.display()));
    }
    Ok(exe)
}

/// PLAN-967 T-04: locate a REAL second rustc for the V-ABI-CROSS/CACHE
/// legs — any toolchain binary whose `--version` identity DIFFERS from
/// the ambient rustc. The `~/.cargo/bin/rustc.exe` proxy follows the
/// DEFAULT toolchain (usually stable), so a real second compiler lives
/// in the rustup toolchains dir; both locations are probed and the
/// first differing identity wins. A missing second toolchain is None
/// (the caller records a NAMED pending, never a PASS).
#[cfg(windows)]
pub fn locate_second_toolchain() -> Option<PathBuf> {
    let ambient = std::process::Command::new("rustc")
        .arg("--version")
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())?;
    let home = std::env::var("USERPROFILE").ok()?;
    let mut candidates: Vec<PathBuf> = vec![PathBuf::from(&home).join(".cargo/bin/rustc.exe")];
    if let Ok(toolchains) = std::fs::read_dir(PathBuf::from(&home).join(".rustup/toolchains")) {
        for tc in toolchains.flatten() {
            candidates.push(tc.path().join("bin/rustc.exe"));
        }
    }
    for candidate in candidates {
        if let Ok(out) = std::process::Command::new(&candidate)
            .arg("--version")
            .output()
        {
            let id = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if id.starts_with("rustc") && id != ambient {
                return Some(candidate);
            }
        }
    }
    None
}

/// PLAN-967 T-05 F2 (AC-LOAD / V-LOAD): open an FFI provider session
/// whose provider source comes from the DELIVERED 1043 source-suffix
/// assembly — the public `.at` is the Auto adapter, the `.rs.at` suffix
/// is the Rust provider implementation (the same annotated source every
/// lane consumes; no av.rs loader exists). The assembly's own NAMED
/// rejections propagate (missing/duplicate/wrong-suffix candidates);
/// only the Rs layer carries a foreign provider on this lane.
pub fn open_assembled_rs_provider_session(
    root: &Path,
    entry: &str,
    ctx: &mut ace_core::source::packages::PackageAssemblyContext,
    generation: u64,
) -> Result<(F0Session, String), String> {
    use ace_core::source::packages::ProviderKind;
    let files = ace_source_query::modules::packages::discover_provider_sources(root)
        .map_err(|e| format!("load.discovery: {e}"))?;
    let inputs = ace_source_query::modules::packages::assemble_package_inputs(&files, entry, ctx)
        .map_err(|e| format!("load.assembly: {e}"))?;
    let module = entry.rsplit("::").next().unwrap_or(entry);
    let input = inputs
        .iter()
        .find(|i| i.id == module)
        .ok_or_else(|| format!("load.entry-missing: `{module}` is not in the assembled closure"))?;
    let layer = input.provider.as_ref().ok_or_else(|| {
        format!(
            "load.no-provider-impl: `{module}` has no implementation candidate for this configuration"
        )
    })?;
    if layer.kind != ProviderKind::Rs {
        return Err(format!(
            "load.not-rs: `{module}` selected the `{}` implementation; the FFI lane consumes the rs suffix",
            layer.kind.label()
        ));
    }
    // PLAN-985 MIX-07: an assembled provider may carry REAL pinned
    // dependencies (its own `dep` annotations) — route dep-carrying
    // sources through the real-dependency cargo builder; dep-free ones
    // keep the plain rustc path.
    let build = if provider_deps(&layer.source).is_empty() {
        build_source(&root.join("asm-build"), &layer.source)?
    } else {
        build_cargo_provider(&root.join("asm-build"), &layer.source)?
    };
    let session = open_session_from_build(&build, generation)?;
    Ok((session, input.source.clone()))
}

/// The composed `avrs/1` provider header every AV/Rust stdlib fragment
/// composes under (PLAN-1114). Fragments carry only `// auto-ffi fn`/`dep`
/// annotations and Rust bodies; the header exists exactly once in the
/// composed unit.
pub const AVRS_PROVIDER_HEADER: &str =
    "//! auto-ffi provider avrs/1 target=x86_64-pc-windows-msvc profile=avrs-stdlib.v1";

/// PLAN-1114 (IF-ACE-AV-RS-STDLIB/1): the AV/Rust STDLIB session. The
/// assembled closure's EVERY selected Rs layer composes ONE provider unit
/// under [`AVRS_PROVIDER_HEADER`] (module-prefixed fragment fn names keep
/// the composition collision-free; a duplicate name is the named
/// `avrs.duplicate-fn` rejection), built through the same
/// importer/shim/build chain (dep-carrying fragments route through the
/// real-dependency cargo builder) and opened as ONE `F0Session`. The
/// caller receives the assembled inputs (the module closure) and the app
/// source compiles on the ordinary single-module foreign front door.
/// Named rejections: `load.discovery`/`load.assembly`/
/// `load.no-provider-impl` (a closure selecting no rs layer) and the
/// importer/build chain's own codes.
pub fn open_assembled_rs_stdlib_session(
    root: &Path,
    entry: &str,
    ctx: &mut ace_core::source::packages::PackageAssemblyContext,
    generation: u64,
) -> Result<
    (
        F0Session,
        Vec<ace_core::source::packages::PackageModuleInput>,
    ),
    String,
> {
    let (composed, inputs) = compose_avrs_provider(root, entry, ctx)?;
    let build = build_avrs_provider(root, &composed)?;
    let session = open_session_from_build(&build, generation)?;
    Ok((session, inputs))
}

/// PLAN-1114: the composition half — discover + assemble + compose the
/// selected Rs layers under [`AVRS_PROVIDER_HEADER`]. The composed source
/// is the SAME unit the session builds and the M2Build project lane
/// consumes (`ProjectInputs::rust_provider`): one identity from selection
/// to distribution.
pub fn compose_avrs_provider(
    root: &Path,
    entry: &str,
    ctx: &mut ace_core::source::packages::PackageAssemblyContext,
) -> Result<
    (
        String,
        Vec<ace_core::source::packages::PackageModuleInput>,
    ),
    String,
> {
    use ace_core::source::packages::ProviderKind;
    let files = ace_source_query::modules::packages::discover_provider_sources(root)
        .map_err(|e| format!("load.discovery: {e}"))?;
    let inputs = ace_source_query::modules::packages::assemble_package_inputs(&files, entry, ctx)
        .map_err(|e| format!("load.assembly: {e}"))?;
    // Every Rs layer in the closure, ordered by module base — the composed
    // source is a deterministic function of the selected layers (same
    // selection ⇒ same provider digest ⇒ same build identity).
    let mut layers: Vec<(String, String)> = inputs
        .iter()
        .filter_map(|i| {
            i.provider
                .as_ref()
                .filter(|l| l.kind == ProviderKind::Rs)
                .map(|l| (i.id.clone(), l.source.clone()))
        })
        .collect();
    if layers.is_empty() {
        return Err(
            "load.no-provider-impl: the assembled closure selects no rs implementation for this configuration"
                .to_string(),
        );
    }
    layers.sort_by(|a, b| a.0.cmp(&b.0));
    // A duplicated exported fn name across fragments would silently shadow
    // one module's op in the composed unit — reject it by name first.
    let mut exported: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
    for (module, source) in &layers {
        for line in source.lines() {
            let t = line.trim();
            if let Some(rest) = t.strip_prefix("pub fn ") {
                let name = rest.split('(').next().unwrap_or("").trim();
                if !exported.insert(name) {
                    return Err(format!(
                        "avrs.duplicate-fn: module `{module}` re-exports `{name}`; fragment fn names are module-prefixed by contract"
                    ));
                }
            }
        }
    }
    let mut composed = String::from(AVRS_PROVIDER_HEADER);
    composed.push('\n');
    for (_, source) in &layers {
        composed.push_str(source.trim_end());
        composed.push_str("\n\n");
    }
    Ok((composed, inputs))
}

/// PLAN-1114: the build half — the composed source through the same
/// importer/shim/build chain. The build root is keyed by the COMPOSED
/// source digest (selection-stable reuse; a selected-input edit lands in
/// a fresh root), and a dep-carrying unit reuses its cargo artifacts
/// instead of replacing a DLL a live session may still have loaded.
pub fn build_avrs_provider(root: &Path, composed: &str) -> Result<RustProviderBuild, String> {
    let deps = provider_deps(composed);
    let digest = auto_bindgen::rust_import::provider_digest(composed);
    let build_root = root.join(format!("avrs-build-{digest}"));
    std::fs::create_dir_all(&build_root).map_err(|e| format!("avrs.build-root: {e}"))?;
    if deps.is_empty() {
        build_source(&build_root, composed)
    } else {
        let (dir_rel, base) = ("cargo-unit/target/debug", "provider_unit");
        let cdylib = build_root.join(dir_rel).join(cdylib_filename(base));
        let staticlib = build_root.join(dir_rel).join(staticlib_filename(base));
        if cdylib.is_file() && staticlib.is_file() {
            describe_rust_provider(composed, rustc_identity(&build_root)?, cdylib, staticlib)
        } else {
            build_cargo_provider(&build_root, composed)
        }
    }
}

/// PLAN-1123: the repository's delivered AV/Rust stdlib tree.
pub fn delivered_avrs_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../stdlib/ace/avrs")
}

/// PLAN-1123: every Rust-backed module of the delivered tree, by base name
/// in sorted order — the whole AV/Rust stdlib unit a consumer selects.
pub fn delivered_avrs_modules() -> Result<Vec<String>, String> {
    let mut modules: Vec<String> = std::fs::read_dir(delivered_avrs_dir())
        .map_err(|e| format!("avrs.tree: {}", e))?
        .map(|entry| {
            let name = entry
                .map_err(|e| e.to_string())?
                .file_name()
                .to_string_lossy()
                .into_owned();
            Ok(name
                .strip_suffix(".rs.at")
                .filter(|base| !base.is_empty() && !base.contains('.'))
                .map(str::to_string))
        })
        .collect::<Result<Vec<Option<String>>, String>>()?
        .into_iter()
        .flatten()
        .collect();
    if modules.is_empty() {
        return Err(
            "avrs.tree: the delivered AV/Rust stdlib tree carries no Rust layer".to_string(),
        );
    }
    modules.sort();
    Ok(modules)
}

/// PLAN-1123: the composed source of the WHOLE delivered AV/Rust stdlib
/// unit (every Rust-backed layer under [`AVRS_PROVIDER_HEADER`]).
pub fn delivered_avrs_provider() -> Result<String, String> {
    let modules = delivered_avrs_modules()?;
    let names: Vec<&str> = modules.iter().map(String::as_str).collect();
    compose_delivered_avrs(&names)
}

/// The delivered stdlib unit's closure directory inside the provider root.
pub const AVRS_STDLIB_CLOSURE_DIR: &str = "avrs-stdlib";

/// PLAN-1123: the provider root of the explicit prepare step — the root the
/// harness forwards (`ACE_AVRS_TLS_PROVIDER_ROOT`), else the directory the
/// running executable was built into (where `prepare-avrs-tls` writes).
pub fn prepared_provider_root() -> Result<PathBuf, String> {
    match std::env::var_os("ACE_AVRS_TLS_PROVIDER_ROOT") {
        Some(root) => Ok(PathBuf::from(root)),
        None => {
            let directory = std::env::current_exe()
                .map_err(|e| format!("prepared.root: {e}"))?
                .parent()
                .map(Path::to_path_buf)
                .ok_or_else(|| {
                    "prepared.root: the running executable has no parent directory".to_string()
                })?;
            // a test executable runs from `<profile>/deps`; a tool from `<profile>`
            let profile = |directory: &Path| {
                (directory.file_name().is_some_and(|name| name == "deps"))
                    .then(|| directory.parent().map(Path::to_path_buf))
                    .flatten()
            };
            Ok(profile(&directory).unwrap_or(directory))
        }
    }
}

/// The secure-transport selection's closure directory inside the provider
/// root: the `tls` layer with the `str` byte face its callers compare
/// response bytes with (a project that needs only the secure transport
/// selects two layers instead of the whole unit).
pub const AVRS_TLS_CLOSURE_DIR: &str = "avrs-tls";

/// PLAN-1123: verify a PREPARED closure of one delivered selection against
/// the delivered sources (never builds). The named `prepared.*` failure
/// names the prepare step to run.
fn prepared_selection(
    directory: &str,
    modules: &[&str],
) -> Result<(ProviderClosure, String), String> {
    let source = compose_delivered_avrs(modules)?;
    let root = prepared_provider_root()?.join(directory);
    verify_provider_closure(&root, &source).map(|closure| (closure, source))
}

/// The PREPARED closure of the whole delivered AV/Rust stdlib unit.
pub fn prepared_avrs_closure() -> Result<(ProviderClosure, String), String> {
    prepared_selection(
        AVRS_STDLIB_CLOSURE_DIR,
        &delivered_avrs_modules()?
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
    )
}

/// The layers of the secure-transport selection.
pub const AVRS_TLS_SELECTION: [&str; 2] = ["str", "tls"];

/// The PREPARED closure of the secure-transport selection
/// ([`AVRS_TLS_SELECTION`]).
pub fn prepared_avrs_tls_closure() -> Result<(ProviderClosure, String), String> {
    prepared_selection(AVRS_TLS_CLOSURE_DIR, &AVRS_TLS_SELECTION)
}

/// PLAN-1123: open a session on the prepared closure of the whole delivered
/// AV/Rust stdlib unit (never builds).
pub fn open_prepared_avrs_session(generation: u64) -> Result<F0Session, String> {
    let (closure, source) = prepared_avrs_closure()?;
    let build = prepared_provider_build(&closure, &source)?;
    open_session_from_build(&build, generation)
}

/// PLAN-1123: compose the DELIVERED AV/Rust stdlib layers of one selection
/// (module base names) under [`AVRS_PROVIDER_HEADER`] — the composition
/// [`compose_avrs_provider`] performs on a staged closure, taken straight
/// from the repository tree so the prepare step and every consumer share
/// one spelling of the selected sources.
pub fn compose_delivered_avrs(modules: &[&str]) -> Result<String, String> {
    use ace_core::source::packages::{
        AssemblyBackend, PackageAssemblyContext, ProviderChoice, ProviderKind, TargetOs,
    };
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|passed| passed.as_nanos())
        .unwrap_or(0);
    let scratch =
        std::env::temp_dir().join(format!("ace-avrs-compose-{}-{unique}", std::process::id()));
    std::fs::create_dir_all(&scratch).map_err(|e| format!("avrs.stage: {e}"))?;
    struct Cleanup(PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let _cleanup = Cleanup(scratch.clone());
    let stage_error = |error: std::io::Error| format!("avrs.stage: {error}");
    for module in modules {
        for name in [format!("{module}.at"), format!("{module}.rs.at")] {
            let bytes = std::fs::read(delivered_avrs_dir().join(&name)).map_err(stage_error)?;
            std::fs::write(scratch.join(name), bytes).map_err(stage_error)?;
        }
    }
    // the entry module's public source (the flat-dir assembly requires it)
    std::fs::write(scratch.join("main.at"), "fn main() int { return 0 }\n").map_err(stage_error)?;
    let mut ctx = PackageAssemblyContext::new(
        AssemblyBackend::Av,
        ProviderChoice::Kind(ProviderKind::Rs),
        TargetOs::Windows,
    );
    compose_avrs_provider(&scratch, "app::main", &mut ctx).map(|(composed, _)| composed)
}

/// PLAN-1219 T-04: compose the delivered `stdlib/ace/avrs/` Rust modules under
/// a target-parameterized `auto-ffi provider` header (for Linux cross-target
/// verification without altering Windows [`AVRS_PROVIDER_HEADER`]).
pub fn compose_delivered_avrs_for_target(modules: &[&str], target: &str) -> Result<String, String> {
    let composed = compose_delivered_avrs(modules)?;
    let expected = AVRS_PROVIDER_HEADER.replace("x86_64-pc-windows-msvc", target);
    Ok(composed.replacen(AVRS_PROVIDER_HEADER, &expected, 1))
}

/// PLAN-1123: a PREPARED provider closure — one composed provider source
/// with its built cargo unit. The explicit prepare step
/// ([`prepare_provider_closure`]) writes it; a daily lane only verifies and
/// opens it ([`verify_provider_closure`]) and never compiles.
#[derive(Clone, Debug)]
pub struct ProviderClosure {
    pub root: PathBuf,
    pub provider_digest: String,
    pub shim_digest: String,
    pub rustc_identity: String,
    /// The immutable resolution of a dep-carrying unit (`None` when the
    /// provider declares no dependency).
    pub lock: Option<String>,
}

pub const PROVIDER_CLOSURE_SCHEMA: &str = "ace-abi/provider-closure/1";

/// What a closure binds: the provider and generated-shim digests, the
/// toolchain, the dependency resolution and the artifact bytes.
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct ClosureRecord {
    schema: String,
    provider_digest: String,
    shim_digest: String,
    rustc_identity: String,
    dependency_lock_sha256: Option<String>,
    cdylib_sha256: String,
    staticlib_sha256: String,
    staticlib_len: u64,
}

fn closure_paths(root: &Path) -> (PathBuf, PathBuf, PathBuf, PathBuf) {
    let products = root.join("cargo-unit/target/debug");
    (
        root.join("closure.json"),
        products.join(cdylib_filename("provider_unit")),
        products.join(staticlib_filename("provider_unit")),
        root.join("cargo-unit/Cargo.lock"),
    )
}

fn sha256_file(path: &Path) -> Option<String> {
    std::fs::read(path)
        .ok()
        .map(|bytes| ace_core::runtime_contract::sha256_hex(&bytes))
}

/// Verify a prepared closure against the CURRENT provider source. Never
/// builds: a missing closure is `prepared.missing`, one that no longer
/// matches its source, shim, toolchain or resolution is `prepared.stale`,
/// and an artifact that differs from the record is `prepared.corrupt`.
pub fn verify_provider_closure(
    root: &Path,
    provider_source: &str,
) -> Result<ProviderClosure, String> {
    let (record_path, cdylib, staticlib, lock_path) = closure_paths(root);
    let prepare_again = "run the prepare step again";
    let record: ClosureRecord = match std::fs::read(&record_path) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map_err(|e| format!("prepared.corrupt: provider closure record at {} is unreadable ({e}); {prepare_again}", record_path.display()))?,
        Err(error) => {
            return Err(format!(
                "prepared.missing: no provider closure at {} ({error}); run the prepare step for this provider first",
                root.display()
            ))
        }
    };
    if record.schema != PROVIDER_CLOSURE_SCHEMA {
        return Err(format!(
            "prepared.schema: provider closure at {} declares `{}`, this host reads `{PROVIDER_CLOSURE_SCHEMA}`; {prepare_again}",
            root.display(),
            record.schema
        ));
    }
    let manifest = auto_bindgen::rust_import::import(provider_source)
        .map_err(|e| format!("{}: {}", e.code, e.message))?;
    let shim_source = auto_bindgen::rust_import::generate_shim(&manifest);
    let provider_digest = auto_bindgen::rust_import::provider_digest(provider_source);
    let shim_digest = auto_bindgen::rust_import::shim_digest(&shim_source);
    let stale = |what: &str| {
        format!(
            "prepared.stale: the provider closure at {} no longer matches the current {what}; {prepare_again}",
            root.display()
        )
    };
    if record.provider_digest != provider_digest {
        return Err(stale("provider source"));
    }
    if record.shim_digest != shim_digest {
        return Err(stale("generated shim"));
    }
    let rustc_identity = rustc_identity(&root)?;
    if record.rustc_identity != rustc_identity {
        return Err(stale("rustc toolchain"));
    }
    let dep_carrying = !provider_dep_specs(provider_source)?.is_empty();
    let lock = match (record.dependency_lock_sha256.as_deref(), dep_carrying) {
        (None, false) => None,
        (Some(expected), true) => {
            let text = std::fs::read_to_string(&lock_path)
                .ok()
                .filter(|text| ace_core::runtime_contract::sha256_hex(text.as_bytes()) == expected)
                .ok_or_else(|| stale("dependency resolution"))?;
            Some(text)
        }
        _ => return Err(stale("dependency declaration")),
    };
    // The cdylib is the artifact that executes: its bytes are hashed on
    // every verification. The staticlib (the native-relink product, ~100 MiB
    // of debug archive) is bound by presence and length here; its digest in
    // the record is what the prepare step's read-back pinned.
    if sha256_file(&cdylib).as_ref() != Some(&record.cdylib_sha256) {
        return Err(format!(
            "prepared.corrupt: provider artifact {} differs from the closure record; {prepare_again}",
            cdylib.display()
        ));
    }
    let staticlib_len = std::fs::metadata(&staticlib)
        .map_err(|_| {
            format!(
                "prepared.corrupt: provider artifact {} is missing; {prepare_again}",
                staticlib.display()
            )
        })?
        .len();
    if staticlib_len != record.staticlib_len {
        return Err(format!(
            "prepared.corrupt: provider artifact {} differs from the closure record; {prepare_again}",
            staticlib.display()
        ));
    }
    Ok(ProviderClosure {
        root: root.to_path_buf(),
        provider_digest,
        shim_digest,
        rustc_identity,
        lock,
    })
}

/// The build description of a verified closure (the consumer re-derives
/// the manifest from the source it verified against).
pub fn prepared_provider_build(
    closure: &ProviderClosure,
    provider_source: &str,
) -> Result<RustProviderBuild, String> {
    let (_, cdylib, staticlib, _) = closure_paths(&closure.root);
    describe_rust_provider(
        provider_source,
        closure.rustc_identity.clone(),
        cdylib,
        staticlib,
    )
}

/// Open a session on a PREPARED provider closure. Never compiles: the
/// closure is verified against `provider_source` first, so a missing or
/// stale preparation is the named `prepared.*` failure.
pub fn open_prepared_provider_session(
    root: &Path,
    provider_source: &str,
    generation: u64,
) -> Result<F0Session, String> {
    let closure = verify_provider_closure(root, provider_source)?;
    let build = prepared_provider_build(&closure, provider_source)?;
    open_session_from_build(&build, generation)
}

/// The explicit prepare step: build the provider closure at `root` unless
/// a closure there already matches the source, toolchain and artifacts.
/// A dep-carrying unit reuses its earlier resolution under `--locked` and
/// resolves again only when that resolution no longer satisfies the
/// declarations.
pub fn prepare_provider_closure(
    root: &Path,
    provider_source: &str,
) -> Result<ProviderClosure, String> {
    if let Ok(closure) = verify_provider_closure(root, provider_source) {
        return Ok(closure);
    }
    let deps =
        provider_dep_specs(provider_source).map_err(|error| format!("f0.cargo-dep: {error}"))?;
    std::fs::create_dir_all(root).map_err(|e| format!("prepared.root: {e}"))?;
    let (_, _, _, lock_path) = closure_paths(root);
    let build = if deps.is_empty() {
        build_source(root, provider_source)?
    } else {
        match std::fs::read_to_string(&lock_path) {
            Ok(earlier) => build_cargo_provider_with_lock(root, provider_source, Some(&earlier))
                .or_else(|_| {
                    let _ = std::fs::remove_file(&lock_path);
                    build_cargo_provider(root, provider_source)
                })?,
            Err(_) => build_cargo_provider(root, provider_source)?,
        }
    };
    let lock = if deps.is_empty() {
        None
    } else {
        Some(std::fs::read_to_string(&lock_path).map_err(|e| format!("prepared.lock: {e}"))?)
    };
    let record = ClosureRecord {
        schema: PROVIDER_CLOSURE_SCHEMA.to_string(),
        provider_digest: build.provider_digest.clone(),
        shim_digest: auto_bindgen::rust_import::shim_digest(&build.shim_source),
        rustc_identity: build.rustc_identity.clone(),
        dependency_lock_sha256: lock
            .as_ref()
            .map(|text| ace_core::runtime_contract::sha256_hex(text.as_bytes())),
        cdylib_sha256: sha256_file(&build.cdylib).ok_or_else(|| {
            format!(
                "prepared.artifact: {} is unreadable",
                build.cdylib.display()
            )
        })?,
        staticlib_sha256: sha256_file(&build.staticlib).ok_or_else(|| {
            format!(
                "prepared.artifact: {} is unreadable",
                build.staticlib.display()
            )
        })?,
        staticlib_len: std::fs::metadata(&build.staticlib)
            .map_err(|_| {
                format!(
                    "prepared.artifact: {} is unreadable",
                    build.staticlib.display()
                )
            })?
            .len(),
    };
    std::fs::create_dir_all(root).map_err(|e| format!("prepared.root: {e}"))?;
    std::fs::write(
        closure_paths(root).0,
        serde_json::to_vec_pretty(&record).map_err(|e| e.to_string())?,
    )
    .map_err(|e| format!("prepared.record: {e}"))?;
    // the read-back is the proof: the closure opens exactly as a consumer sees it
    verify_provider_closure(root, provider_source)
}

/// PLAN-967 T-09: PROJECT-level provider resolution for the `use.rs`
/// frontdoor. The source's `use.rs <provider>` names a PROJECT file
/// `<root>/<provider>.rs`; the binding, shim, build unit and manifest
/// are all DERIVED from that file at open time (no hand-written manifest
/// exists anywhere in the project — V-09's "delete the manifest" check
/// is vacuously satisfied by construction and asserted by the caller).
/// Named rejections: missing provider file, importer-domain violations.
pub fn open_project_session(
    project_root: &Path,
    provider_name: &str,
    generation: u64,
) -> Result<F0Session, String> {
    if provider_name.is_empty()
        || !provider_name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    {
        return Err(format!(
            "rust-import.provider-name: `{provider_name}` is not a project provider spelling [a-z0-9_]+"
        ));
    }
    let provider_path = project_root.join(format!("{provider_name}.rs"));
    if !provider_path.is_file() {
        return Err(format!(
            "rust-import.provider-missing: `use.rs {provider_name}` found no project provider at {}",
            provider_path.display()
        ));
    }
    let source = std::fs::read_to_string(&provider_path).map_err(|e| {
        format!(
            "rust-import.provider-read: {}: {e}",
            provider_path.display()
        )
    })?;
    let build = build_source(
        &project_root.join(format!(".f0-build-{provider_name}-{generation}")),
        &source,
    )?;
    open_session_from_build(&build, generation)
}

/// PLAN-967 T-12 (V-COVERAGE AV-C): build the C provider as a REAL DLL
/// (cl /LD with an export .def listing the manifest symbols) so the AV
/// stub table can load and dispatch it exactly like the Rust lane.
#[cfg(windows)]
pub fn build_c_dll(provider: &CProvider, root: &Path) -> Result<std::path::PathBuf, String> {
    build_c_dll_with(provider, root, &[], &[])
}

/// PLAN-967 T-15: the DLL build with EXTRA compilation units and
/// include dirs — the real-library lane stages the pinned amalgamation
/// (sqlite3.c compiles as its own TU beside the provider) and needs the
/// full SDK include closure (the amalgamation uses CRT + windows
/// headers; the freestanding provider object never did).
#[cfg(windows)]
pub fn build_c_dll_with(
    provider: &CProvider,
    root: &Path,
    extra_sources: &[PathBuf],
    extra_includes: &[PathBuf],
) -> Result<std::path::PathBuf, String> {
    let dir = root.join("c-dll");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    for src in extra_sources {
        let name = src.file_name().ok_or("extra source without a name")?;
        std::fs::copy(src, dir.join(name))
            .map_err(|e| format!("stage extra {}: {e}", name.to_string_lossy()))?;
    }
    std::fs::copy(
        &provider
            .object
            .with_file_name(format!("{}.c", provider.manifest.provider)),
        dir.join("provider.c"),
    )
    .or_else(|_| {
        // the source lives in the build dir beside the object
        std::fs::copy(
            &provider
                .object
                .with_file_name(format!("{}.c", provider.manifest.provider)),
            dir.join("provider.c"),
        )
    })
    .map_err(|e| format!("stage provider.c: {e}"))?;
    std::fs::copy(
        &provider
            .object
            .with_file_name(format!("{}.h", provider.manifest.provider)),
        dir.join(format!("{}.h", provider.manifest.provider)),
    )
    .map_err(|e| format!("stage provider.h: {e}"))?;
    let dll_name = format!("{}_provider", provider.manifest.provider);
    let dll_name = format!("{dll_name}");
    let mut exports = std::collections::BTreeSet::<String>::new();
    for f in &provider.manifest.facts.functions {
        exports.insert(f.symbol.clone());
        if let Some(sig) = &f.resource {
            for p in &sig.params {
                if let ace_foreign_contract::resource::ResKind::TypedHandle { def, .. } = p {
                    if let Some(ds) = &def.drop_symbol {
                        exports.insert(ds.clone());
                    }
                }
            }
            match &sig.form {
                ace_foreign_contract::resource::ResourceForm::Pure {
                    ret: ace_foreign_contract::resource::ResOut::TypedHandle(def),
                }
                | ace_foreign_contract::resource::ResourceForm::Fallible {
                    out: Some(ace_foreign_contract::resource::ResOut::TypedHandle(def)),
                    ..
                } => {
                    if let Some(ds) = &def.drop_symbol {
                        exports.insert(ds.clone());
                    }
                }
                _ => {}
            }
        }
    }
    let mut def = format!("LIBRARY {dll_name}\nEXPORTS\n");
    for sym in exports {
        def.push_str(&format!("  {sym}\n"));
    }
    def.push_str("  ace_foreign_fail\n");
    std::fs::write(dir.join("exports.def"), def).map_err(|e| e.to_string())?;
    let dll = dir.join(format!("{dll_name}.dll"));
    // cl /LD compiles AND links the DLL in one invocation
    let tool = crate::ctool::find_cl().map_err(|e| format!("cl: {e}"))?;
    // the MSVC include dir (same derivation as the compile path — cl /LD
    // has no ambient INCLUDE in this environment)
    let msvc_root = tool
        .cl_exe
        .ancestors()
        .nth(4)
        .ok_or("cannot derive MSVC root from cl path")?;
    let msvc_include = msvc_root.join("include");
    // the generated static-inline shim and the CRT-free failure runtime
    // join the DLL build (one closure — the exported symbols must resolve)
    if let Some(shim) = provider.object.with_file_name("inline_shim.c").to_str() {
        if std::path::Path::new(shim).is_file() {
            std::fs::copy(shim, dir.join("inline_shim.c")).map_err(|e| e.to_string())?;
        }
    }
    std::fs::write(
        dir.join("failure_runtime.c"),
        "void ace_foreign_fail(int status);
__declspec(dllimport) void __stdcall ExitProcess(unsigned int code);
void ace_foreign_fail(int status) { (void)status; ExitProcess(70); }
",
    )
    .map_err(|e| e.to_string())?;
    let mut cmd = std::process::Command::new(&tool.cl_exe);
    // pin the CWD to the case-scoped dir: cl writes intermediates
    // (failure_runtime.obj & friends) into its current directory, so two
    // concurrent DLL builds in one test binary raced on a SHARED path in
    // the workspace root (observed: C1083 permission denied).
    cmd.current_dir(&dir);
    // the CRT link paths: MSVC lib/x64 (LIBCMT) + the SDK ucrt lib
    cmd.args(["-nologo", "-LD"])
        .arg(format!("-I{}", msvc_include.display()))
        .arg(dir.join("provider.c"))
        .arg(dir.join("failure_runtime.c"))
        .arg(format!("-Fe:{}", dll.display()))
        .arg(format!("-I{}", dir.display()));
    // the generated static-inline shim joins only when one exists
    if dir.join("inline_shim.c").is_file() {
        cmd.arg(dir.join("inline_shim.c"));
    }
    // T-15: the real-library extra units + their include closure
    for inc in extra_includes {
        cmd.arg(format!("-I{}", inc.display()));
    }
    for src in extra_sources {
        match src.extension().and_then(|e| e.to_str()) {
            // compilation units (.c) compile in place; PREBUILT objects
            // (.obj, e.g. the once-compiled amalgamation) stage and link
            // as-is; headers staged beside them resolve through -I
            Some("c") => {
                let staged = dir.join(src.file_name().ok_or("extra source without a name")?);
                cmd.arg(&staged);
            }
            Some("obj") => {
                let staged = dir.join(src.file_name().ok_or("extra source without a name")?);
                std::fs::copy(src, &staged)
                    .map_err(|e| format!("stage extra {}: {e}", staged.display()))?;
                cmd.arg(&staged);
            }
            _ => {}
        }
    }
    cmd.arg("-link")
        .arg(format!("-DEF:{}", dir.join("exports.def").display()))
        .arg(format!("-LIBPATH:{}", msvc_root.join("lib/x64").display()));
    if let Some(sdk_um) = ace_core::link::find_sdk_um_dir().ok() {
        // <sdk>/Lib/<ver>/um/x64 -> sibling ucrt/x64 (two parents up)
        if let Some(ucrt) = sdk_um
            .parent()
            .and_then(|um| um.parent())
            .map(|lib| lib.join("ucrt/x64"))
        {
            cmd.arg(format!("-LIBPATH:{}", ucrt.display()));
        }
        cmd.arg(format!("-LIBPATH:{}", sdk_um.display()));
    }
    // the amalgamation TU is big — the real-library build gets a wider
    // deadline than the freestanding provider objects
    let deadline = if extra_sources.is_empty() {
        std::time::Duration::from_secs(60)
    } else {
        std::time::Duration::from_secs(300)
    };
    let run = ace_core::link::run_deadlined_typed(
        &mut cmd,
        deadline,
        ace_core::link::CaptureCaps {
            stdout_max: 1 << 16,
            stderr_max: 1 << 16,
        },
        vec![],
    )
    .map_err(|e| format!("cl /LD spawn: {e:?}"))?;
    if run.exit_code != Some(0) {
        return Err(format!(
            "cl /LD exited {:?}: {} | {}",
            run.exit_code,
            String::from_utf8_lossy(&run.stdout).trim(),
            String::from_utf8_lossy(&run.stderr).trim()
        ));
    }
    if !dll.is_file() {
        return Err(format!("DLL not produced at {}", dll.display()));
    }
    Ok(dll)
}

/// PLAN-967 T-02 composition: one OPEN foreign session = build → admit →
/// load → bind, holding every identity piece alive together. Consumers
/// (969/E0 and later A2X lanes) drive `session` and never re-assemble
/// the pieces themselves.
pub struct F0Session {
    pub build: RustProviderBuild,
    pub admitted: ace_foreign_contract::manual::AdmittedForeign,
    pub session: ace_av_core::foreign_exec::ForeignSession,
    /// Keeps the cdylib (and its exports) alive for the session's life;
    /// dropping the session drops it exactly once (原方 destroy 一次).
    pub provider: LoadedRustProvider,
}

/// Open the frozen F0 provider as a session at generation 1.
pub fn open_f0_session(root: &Path) -> Result<F0Session, String> {
    let build = build_f0(root)?;
    open_session_from_build(&build, 1)
}

/// Re-open (or rebind) from an already-built provider unit at `generation`.
pub fn open_session_from_build(
    build: &RustProviderBuild,
    generation: u64,
) -> Result<F0Session, String> {
    open_session(build, generation, false)
}

/// Open a relocated provider with the SDK directory and System32 as the
/// only search roots for dependent DLLs.
pub fn open_sdk_session_from_build(
    build: &RustProviderBuild,
    generation: u64,
) -> Result<F0Session, String> {
    open_session(build, generation, true)
}

fn open_session(
    build: &RustProviderBuild,
    generation: u64,
    sdk_local: bool,
) -> Result<F0Session, String> {
    let admitted = build
        .manual
        .clone()
        .admit(&f0_authority(build, generation))
        .map_err(|e| format!("admit: {e}"))?;
    let mut provider = load_provider(build, generation, sdk_local)?;
    let mut session = ace_av_core::foreign_exec::ForeignSession::new();
    session.adopt(std::mem::replace(
        &mut provider.table,
        ace_av_core::foreign_exec::ForeignStubTable::new(generation),
    ));
    Ok(F0Session {
        build: build.clone(),
        admitted,
        provider,
        session,
    })
}

/// A loaded provider: keeps the OS library alive and owns the stub table
/// built from its exports. Dropping frees the library.
pub struct LoadedRustProvider {
    pub table: ace_av_core::foreign_exec::ForeignStubTable,
    _library: std::sync::Arc<RustLibrary>,
}

#[cfg(windows)]
#[derive(Debug)]
struct RustLibrary(windows_sys::Win32::Foundation::HMODULE);

#[cfg(windows)]
unsafe impl Send for RustLibrary {}
#[cfg(windows)]
unsafe impl Sync for RustLibrary {}

#[cfg(windows)]
impl Drop for RustLibrary {
    fn drop(&mut self) {
        unsafe { windows_sys::Win32::Foundation::FreeLibrary(self.0 as _) };
    }
}

#[cfg(all(target_os = "linux", not(target_env = "musl")))]
#[derive(Debug)]
struct RustLibrary(*mut core::ffi::c_void);

#[cfg(all(target_os = "linux", not(target_env = "musl")))]
unsafe impl Send for RustLibrary {}
#[cfg(all(target_os = "linux", not(target_env = "musl")))]
unsafe impl Sync for RustLibrary {}

#[cfg(all(target_os = "linux", not(target_env = "musl")))]
impl Drop for RustLibrary {
    fn drop(&mut self) {
        linux_dl::close(self.0);
        self.0 = core::ptr::null_mut();
    }
}

#[cfg(all(target_os = "linux", target_env = "musl"))]
#[derive(Debug)]
struct RustLibrary;

/// Symbol lookup callback for an in-process static Rust F0 provider
/// (no OS dynamic library / no `dlopen`; identical manifest & stub checks).
pub type InprocSymbolResolver =
    std::sync::Arc<dyn Fn(&str) -> Option<*const core::ffi::c_void> + Send + Sync>;

/// Build a checked `ForeignStubTable` from an in-process static provider.
pub fn load_inproc(
    build: &RustProviderBuild,
    generation: u64,
    resolver: &InprocSymbolResolver,
) -> Result<ace_av_core::foreign_exec::ForeignStubTable, String> {
    let mut table = ace_av_core::foreign_exec::ForeignStubTable::new(generation);
    unsafe {
        ace_av::foreign_source::bind_rust_exports_with(
            |name| resolver(name).ok_or_else(|| format!("missing in-process export `{name}`")),
            &build.manifest,
            &build.manual,
            generation,
            &mut table,
        )?;
    }
    Ok(table)
}

/// Load the built cdylib in-process and resolve its exports into the AV
/// stub table at `generation`.
pub fn load(build: &RustProviderBuild, generation: u64) -> Result<LoadedRustProvider, String> {
    load_provider(build, generation, false)
}

#[cfg(windows)]
fn load_provider(
    build: &RustProviderBuild,
    generation: u64,
    sdk_local: bool,
) -> Result<LoadedRustProvider, String> {
    use windows_sys::Win32::System::LibraryLoader::{
        LoadLibraryExW, LoadLibraryW, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR,
        LOAD_LIBRARY_SEARCH_SYSTEM32,
    };
    let path = build
        .cdylib
        .to_str()
        .ok_or("non-utf8 cdylib path")?
        .to_string();
    let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    let library = unsafe {
        if sdk_local {
            LoadLibraryExW(
                wide.as_ptr(),
                std::ptr::null_mut(),
                LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
            )
        } else {
            LoadLibraryW(wide.as_ptr())
        }
    };
    if library.is_null() {
        return Err(format!(
            "LoadLibraryW failed for {}",
            build.cdylib.display()
        ));
    }
    let mut loaded = LoadedRustProvider {
        table: ace_av_core::foreign_exec::ForeignStubTable::new(generation),
        _library: std::sync::Arc::new(RustLibrary(library)),
    };
    loaded.table.pin_code_image(loaded._library.clone());
    unsafe {
        ace_av::foreign_source::bind_rust_exports(
            library,
            &build.manifest,
            &build.manual,
            generation,
            &mut loaded.table,
        )?;
    }
    Ok(loaded)
}

#[cfg(all(target_os = "linux", not(target_env = "musl")))]
fn load_provider(
    build: &RustProviderBuild,
    generation: u64,
    _sdk_local: bool,
) -> Result<LoadedRustProvider, String> {
    let library = linux_dl::open(&build.cdylib)?;
    let mut loaded = LoadedRustProvider {
        table: ace_av_core::foreign_exec::ForeignStubTable::new(generation),
        _library: std::sync::Arc::new(RustLibrary(library)),
    };
    loaded.table.pin_code_image(loaded._library.clone());
    unsafe {
        ace_av::foreign_source::bind_rust_exports(
            library,
            &build.manifest,
            &build.manual,
            generation,
            &mut loaded.table,
        )?;
    }
    Ok(loaded)
}

#[cfg(all(target_os = "linux", target_env = "musl"))]
fn load_provider(
    _build: &RustProviderBuild,
    _generation: u64,
    _sdk_local: bool,
) -> Result<LoadedRustProvider, String> {
    Err(
        "foreign.load: musl Linux target does not support dynamic provider dlopen; use x86_64-unknown-linux-gnu"
            .into(),
    )
}

// ---------------------------------------------------------------------------
// PLAN-1219 T-03: AV/C stdlib (`stdlib/ace/avc/*.c.at`) composer & session
// ---------------------------------------------------------------------------

/// The composed `avc/1` C provider header for Windows (`x86_64-pc-windows-msvc`).
pub const AVC_PROVIDER_HEADER: &str =
    "// auto-ffi-c provider avc/1 target=x86_64-pc-windows-msvc";

/// Repository's delivered AV/C stdlib directory (`stdlib/ace/avc`).
pub fn delivered_avc_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../stdlib/ace/avc")
}

/// Sorted list of delivered AV/C stdlib module base names (having `<mod>.c.at`).
pub fn delivered_avc_modules() -> Result<Vec<String>, String> {
    let mut modules = Vec::new();
    let rd = std::fs::read_dir(delivered_avc_dir())
        .map_err(|e| format!("avc.dir: {e}"))?;
    for entry in rd {
        let entry = entry.map_err(|e| format!("avc.dir: {e}"))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if let Some(base) = name.strip_suffix(".c.at") {
            modules.push(base.to_string());
        }
    }
    modules.sort();
    Ok(modules)
}

/// Composed C provider sources split into freestanding header, forwarding TU,
/// and portable OS implementation TU.
pub struct ComposedAvcProvider {
    pub header: String,
    pub forwarder: String,
    pub impl_source: String,
}

/// Compose `stdlib/ace/avc/<mod>.c.at` modules into `avc.h`, `avc.c`, and
/// `avc_impl.c` for `target` (rejecting duplicate exported symbols).
pub fn compose_avc_provider(
    modules: &[&str],
    target: &str,
) -> Result<ComposedAvcProvider, String> {
    let mut header = format!(
        "// auto-ffi-c provider avc/1 target={target}\n\
         typedef unsigned char uint8_t;\n\
         typedef unsigned long long uint64_t;\n\
         typedef int int32_t;\n\
         typedef unsigned char bool;\n\
         typedef uint8_t ace_byte_t;\n\
         #ifndef ACE_OWNED_BUF_DEFINED\n\
         #define ACE_OWNED_BUF_DEFINED\n\
         typedef struct AceOwnedBuf {{\n\
             uint8_t* ptr;\n\
             uint64_t len;\n\
             uint64_t cap;\n\
             void (*drop)(uint8_t*, uint64_t, uint64_t);\n\
         }} AceOwnedBuf;\n\
         #endif\n\n"
    );
    let mut forwarder = String::from("#include \"avc.h\"\n\n");
    let mut impl_source = String::from(
        "#ifndef _WIN32\n\
         #define _POSIX_C_SOURCE 200809L\n\
         #endif\n\
         #include <stddef.h>\n\
         #include <stdint.h>\n\
         #include <stdio.h>\n\
         #include <stdlib.h>\n\
         #include <string.h>\n\
         #ifdef _WIN32\n\
         #define WIN32_LEAN_AND_MEAN\n\
         #include <windows.h>\n\
         #else\n\
         #include <errno.h>\n\
         #include <fcntl.h>\n\
         #include <sys/stat.h>\n\
         #include <time.h>\n\
         #include <unistd.h>\n\
         #endif\n\n\
         typedef unsigned char bool;\n\n\
         typedef uint8_t ace_byte_t;\n\
         #ifndef ACE_OWNED_BUF_DEFINED\n\
         #define ACE_OWNED_BUF_DEFINED\n\
         typedef struct AceOwnedBuf {\n\
             uint8_t* ptr;\n\
             uint64_t len;\n\
             uint64_t cap;\n\
             void (*drop)(uint8_t*, uint64_t, uint64_t);\n\
         } AceOwnedBuf;\n\
         #endif\n\n\
         static int avc_copy_cstr(const uint8_t* data, uint64_t len, char* out, size_t cap) {\n\
             if (!data && len > 0) return -1;\n\
             if (len == 0) return -2;\n\
             if (len >= cap) return -9;\n\
             for (uint64_t i = 0; i < len; ++i) {\n\
                 if (data[i] == 0) return -7;\n\
                 out[i] = (char)data[i];\n\
             }\n\
             out[len] = '\\0';\n\
             return 0;\n\
         }\n\n\
         static int avc_copy_env_name(const uint8_t* data, uint64_t len, char* out, size_t cap) {\n\
             int rc = avc_copy_cstr(data, len, out, cap);\n\
             if (rc != 0) return rc;\n\
             for (uint64_t i = 0; i < len; ++i) {\n\
                 if (out[i] == '=') return -7;\n\
             }\n\
             return 0;\n\
         }\n\n",
    );

    let mut exported = std::collections::BTreeSet::new();
    for module in modules {
        let path = delivered_avc_dir().join(format!("{module}.c.at"));
        let raw = std::fs::read_to_string(&path)
            .map_err(|e| format!("avc.read `{module}`: {e}"))?;
        let (_, after_hdr) = raw
            .split_once("// --- HEADER ---")
            .ok_or_else(|| format!("avc.format `{module}` missing `// --- HEADER ---`"))?;
        let (hdr_part, impl_part) = after_hdr
            .split_once("// --- IMPL ---")
            .ok_or_else(|| format!("avc.format `{module}` missing `// --- IMPL ---`"))?;

        for line in hdr_part.lines() {
            let t = line.trim();
            if let Some(rest) = t.strip_prefix("// auto-ffi-c fn ") {
                let fn_name = rest.split_whitespace().next().unwrap_or("").to_string();
                if !fn_name.is_empty() && !exported.insert(fn_name.clone()) {
                    return Err(format!(
                        "avc.duplicate-fn: module `{module}` re-exports `{fn_name}`"
                    ));
                }
            }
            if !t.is_empty() && !t.starts_with("//") && !t.contains("__avc_") {
                if let Some(sig) = t.strip_suffix(';') {
                    if let Some(open) = sig.find('(') {
                        let head = sig[..open].trim();
                        if let Some((ret_ty, fn_name)) = head.rsplit_once(' ') {
                            let params_str = sig[open + 1..sig.rfind(')').unwrap_or(sig.len())].trim();
                            let call_args: Vec<&str> = if params_str.is_empty() || params_str == "void" {
                                Vec::new()
                            } else {
                                params_str
                                    .split(',')
                                    .filter_map(|p| {
                                        p.split_whitespace()
                                            .last()
                                            .map(|n| n.trim_start_matches('*'))
                                    })
                                    .collect()
                            };
                            if ret_ty == "void" {
                                forwarder.push_str(&format!(
                                    "void {fn_name}({params_str}) {{\n    __{fn_name}_impl({});\n}}\n",
                                    call_args.join(", ")
                                ));
                            } else {
                                forwarder.push_str(&format!(
                                    "{ret_ty} {fn_name}({params_str}) {{\n    return __{fn_name}_impl({});\n}}\n",
                                    call_args.join(", ")
                                ));
                            }
                        }
                    }
                }
            }
        }
        header.push_str(hdr_part.trim());
        header.push_str("\n\n");
        impl_source.push_str(impl_part.trim());
        impl_source.push_str("\n\n");
    }

    Ok(ComposedAvcProvider {
        header,
        forwarder,
        impl_source,
    })
}

/// Live AV/C stdlib session: compiled C provider DLL + admitted manifest +
/// populated `ForeignStubTable`.
#[cfg(windows)]
pub struct AvcSession {
    pub provider: CProvider,
    pub dll: PathBuf,
    _library: RawLibrary,
    pub admitted: ace_foreign_contract::manual::AdmittedForeign,
    pub table: ace_av_core::foreign_exec::ForeignStubTable,
}

/// Compose, compile (`cl /EP` + `cl /LD`), load, and bind the delivered
/// `stdlib/ace/avc/` modules into a live AV `ForeignStubTable`.
#[cfg(windows)]
pub fn open_delivered_avc_session(
    root: &Path,
    modules: &[&str],
    generation: u64,
) -> Result<AvcSession, String> {
    use ace_av_core::foreign_exec::{ForeignCallable, ForeignStub, ForeignStubTable};
    use ace_foreign_contract::resource::{ResKind, ResOut, ResourceForm};

    let composed = compose_avc_provider(modules, auto_bindgen::c_import::C_TARGET)?;
    let proj = root.join("avc-proj");
    std::fs::create_dir_all(&proj).map_err(|e| format!("avc.stage: {e}"))?;
    std::fs::write(proj.join("avc.h"), &composed.header).map_err(|e| format!("avc.stage: {e}"))?;
    std::fs::write(proj.join("avc.c"), &composed.forwarder).map_err(|e| format!("avc.stage: {e}"))?;
    let impl_path = proj.join("avc_impl.c");
    std::fs::write(&impl_path, &composed.impl_source).map_err(|e| format!("avc.stage: {e}"))?;

    let provider = open_c_provider(&proj, "avc")?;
    let dll = build_c_dll_with(&provider, root, &[impl_path], &sdk_include_dirs())?;
    let library = RawLibrary::load(&dll)?;
    let authority = c_authority(&provider, generation);
    let admitted = provider
        .manifest
        .clone()
        .admit(&authority)
        .map_err(|e| format!("avc.admit: {e:?}"))?;
    let mut table = ForeignStubTable::new(generation);

    for decl in admitted.source_declarations_ref() {
        if let Some(res) = decl.resource() {
            for p in &res.params {
                if let ResKind::TypedHandle { def, .. } = p {
                    if let Some(ds) = &def.drop_symbol {
                        let dptr = library
                            .symbol(ds)
                            .ok_or_else(|| format!("avc.export-missing: `{ds}`"))?;
                        table.register_symbol(&provider.manifest.provider, ds, dptr as usize);
                    }
                }
            }
            match &res.form {
                ResourceForm::Pure {
                    ret: ResOut::TypedHandle(def),
                }
                | ResourceForm::Fallible {
                    out: Some(ResOut::TypedHandle(def)),
                    ..
                } => {
                    if let Some(ds) = &def.drop_symbol {
                        let dptr = library
                            .symbol(ds)
                            .ok_or_else(|| format!("avc.export-missing: `{ds}`"))?;
                        table.register_symbol(&provider.manifest.provider, ds, dptr as usize);
                    }
                }
                _ => {}
            }
        }
        let symbol = decl.function.symbol.as_str();
        let ptr = library
            .symbol(symbol)
            .ok_or_else(|| format!("avc.export-missing: `{symbol}`"))?;
        let Some(res) = decl.resource() else {
            return Err(format!("avc.resource-missing: `{symbol}`"));
        };
        let callable = match (res.params.as_slice(), &res.form) {
            ([ResKind::ViewText], ResourceForm::Pure { ret: ResOut::I32 }) => unsafe {
                ForeignCallable::PureI32(std::mem::transmute::<
                    *const core::ffi::c_void,
                    unsafe extern "C" fn(*const u8, u64) -> i32,
                >(ptr))
            },
            ([ResKind::ViewText], ResourceForm::Pure { ret: ResOut::Bool }) => unsafe {
                ForeignCallable::PureBool(std::mem::transmute::<
                    *const core::ffi::c_void,
                    unsafe extern "C" fn(*const u8, u64) -> u8,
                >(ptr))
            },
            ([ResKind::ViewText, ResKind::I32], ResourceForm::Pure { ret: ResOut::I32 }) => unsafe {
                ForeignCallable::ViewI32ToI32(std::mem::transmute::<
                    *const core::ffi::c_void,
                    unsafe extern "C" fn(*const u8, u64, i32) -> i32,
                >(ptr))
            },
            ([ResKind::ViewText, ResKind::I32, ResKind::I32], ResourceForm::Pure { ret: ResOut::I32 }) => unsafe {
                ForeignCallable::ViewI32I32ToI32(std::mem::transmute::<
                    *const core::ffi::c_void,
                    unsafe extern "C" fn(*const u8, u64, i32, i32) -> i32,
                >(ptr))
            },
            ([ResKind::ViewText], ResourceForm::Fallible { out: None | Some(ResOut::I32), .. }) => unsafe {
                ForeignCallable::FallibleOutI32(std::mem::transmute::<
                    *const core::ffi::c_void,
                    unsafe extern "C" fn(*const u8, u64, *mut i32) -> i32,
                >(ptr))
            },
            ([ResKind::ViewText, ResKind::OutBytes], ResourceForm::Pure { ret: ResOut::I32 }) => unsafe {
                ForeignCallable::ViewOutBytesToI32(std::mem::transmute::<
                    *const core::ffi::c_void,
                    unsafe extern "C" fn(*const u8, u64, *mut u8, u64) -> i32,
                >(ptr))
            },
            _ if ace_av_core::foreign_exec::is_dynamic_admissible(res) => {
                ForeignCallable::Dynamic(ace_av_core::foreign_exec::DynamicCallable {
                    addr: ptr as usize,
                    sig_hash: ace_av_core::foreign_exec::resource_sig_hash(res),
                })
            }
            other => {
                return Err(format!("avc.unsupported-shape `{symbol}`: {other:?}"));
            }
        };
        table
            .insert(ForeignStub {
                provider: decl.provider.clone(),
                symbol: decl.function.symbol.clone(),
                content_version: decl.content_version.clone(),
                generation,
                callable,
                frame: false,
            })
            .map_err(|e| format!("avc.stub: {e:?}"))?;
    }

    Ok(AvcSession {
        provider,
        dll,
        _library: library,
        admitted,
        table,
    })
}

#[cfg(test)]
mod elf_inspect_1007_tests {
    use super::*;

    fn push_shdr(
        buf: &mut Vec<u8>,
        sh_name: u32,
        sh_type: u32,
        sh_offset: u64,
        sh_size: u64,
        sh_link: u32,
        sh_info: u32,
        sh_entsize: u64,
    ) {
        buf.extend_from_slice(&sh_name.to_le_bytes());
        buf.extend_from_slice(&sh_type.to_le_bytes());
        buf.extend_from_slice(&0u64.to_le_bytes()); // sh_flags
        buf.extend_from_slice(&0u64.to_le_bytes()); // sh_addr
        buf.extend_from_slice(&sh_offset.to_le_bytes());
        buf.extend_from_slice(&sh_size.to_le_bytes());
        buf.extend_from_slice(&sh_link.to_le_bytes());
        buf.extend_from_slice(&sh_info.to_le_bytes());
        buf.extend_from_slice(&8u64.to_le_bytes()); // sh_addralign
        buf.extend_from_slice(&sh_entsize.to_le_bytes());
    }

    fn build_synthetic_elf64(
        e_type: u16,
        e_machine: u16,
        exports: &[&str],
        needed: &[&str],
        soname: Option<&str>,
    ) -> Vec<u8> {
        let mut dynstr = vec![0u8];
        let mut push_str = |s: &str| -> u32 {
            let off = dynstr.len() as u32;
            dynstr.extend_from_slice(s.as_bytes());
            dynstr.push(0);
            off
        };

        let mut dynsym = vec![0u8; 24]; // STN_UNDEF
        for name in exports {
            let off = push_str(name);
            dynsym.extend_from_slice(&off.to_le_bytes()); // st_name
            dynsym.push(0x12); // st_info: STB_GLOBAL | STT_FUNC
            dynsym.push(0); // st_other
            dynsym.extend_from_slice(&1u16.to_le_bytes()); // st_shndx (defined)
            dynsym.extend_from_slice(&0u64.to_le_bytes()); // st_value
            dynsym.extend_from_slice(&16u64.to_le_bytes()); // st_size
        }

        let mut dynamic = Vec::new();
        for lib in needed {
            let off = u64::from(push_str(lib));
            dynamic.extend_from_slice(&u64::from(object::elf::DT_NEEDED).to_le_bytes());
            dynamic.extend_from_slice(&off.to_le_bytes());
        }
        if let Some(so) = soname {
            let off = u64::from(push_str(so));
            dynamic.extend_from_slice(&u64::from(object::elf::DT_SONAME).to_le_bytes());
            dynamic.extend_from_slice(&off.to_le_bytes());
        }
        dynamic.extend_from_slice(&u64::from(object::elf::DT_NULL).to_le_bytes());
        dynamic.extend_from_slice(&0u64.to_le_bytes());

        let mut shstrtab = vec![0u8];
        let mut push_sh = |s: &str| -> u32 {
            let off = shstrtab.len() as u32;
            shstrtab.extend_from_slice(s.as_bytes());
            shstrtab.push(0);
            off
        };
        let n_dynstr = push_sh(".dynstr");
        let n_dynsym = push_sh(".dynsym");
        let n_dynamic = push_sh(".dynamic");
        let n_shstrtab = push_sh(".shstrtab");

        let mut out = vec![0u8; 64];
        let dynstr_off = out.len() as u64;
        out.extend_from_slice(&dynstr);
        while out.len() % 8 != 0 {
            out.push(0);
        }
        let dynsym_off = out.len() as u64;
        out.extend_from_slice(&dynsym);
        let dynamic_off = out.len() as u64;
        out.extend_from_slice(&dynamic);
        let shstr_off = out.len() as u64;
        out.extend_from_slice(&shstrtab);
        while out.len() % 8 != 0 {
            out.push(0);
        }
        let shoff = out.len() as u64;

        // Sections 0..4
        push_shdr(&mut out, 0, 0, 0, 0, 0, 0, 0);
        push_shdr(
            &mut out,
            n_dynstr,
            3,
            dynstr_off,
            dynstr.len() as u64,
            0,
            0,
            0,
        );
        push_shdr(
            &mut out,
            n_dynsym,
            11,
            dynsym_off,
            dynsym.len() as u64,
            1,
            1,
            24,
        );
        push_shdr(
            &mut out,
            n_dynamic,
            6,
            dynamic_off,
            dynamic.len() as u64,
            1,
            0,
            16,
        );
        push_shdr(
            &mut out,
            n_shstrtab,
            3,
            shstr_off,
            shstrtab.len() as u64,
            0,
            0,
            0,
        );

        // ELF64 header
        out[0..4].copy_from_slice(b"\x7fELF");
        out[4] = 2; // ELFCLASS64
        out[5] = 1; // ELFDATA2LSB
        out[6] = 1; // EV_CURRENT
        out[16..18].copy_from_slice(&e_type.to_le_bytes());
        out[18..20].copy_from_slice(&e_machine.to_le_bytes());
        out[20..24].copy_from_slice(&1u32.to_le_bytes());
        out[40..48].copy_from_slice(&shoff.to_le_bytes());
        out[52..54].copy_from_slice(&64u16.to_le_bytes());
        out[58..60].copy_from_slice(&64u16.to_le_bytes());
        out[60..62].copy_from_slice(&5u16.to_le_bytes());
        out[62..64].copy_from_slice(&4u16.to_le_bytes());
        out
    }

    #[test]
    fn elf_inspector_extracts_exports_needed_and_soname() {
        let so = build_synthetic_elf64(
            object::elf::ET_DYN,
            object::elf::EM_X86_64,
            &["z_sym", "a_sym", "a_sym"],
            &["libm.so.6", "libc.so.6", "libc.so.6"],
            Some("libprovider.so.1"),
        );
        let info = inspect_rust_elf_cdylib(&so).expect("valid ELF64 SO");
        assert_eq!(info.exports, vec!["a_sym", "z_sym"]);
        assert_eq!(info.needed, vec!["libc.so.6", "libm.so.6"]);
        assert_eq!(info.soname.as_deref(), Some("libprovider.so.1"));
    }

    #[test]
    fn elf_inspector_rejects_wrong_arch_kind_and_corrupt_bytes() {
        let aarch64 = build_synthetic_elf64(
            object::elf::ET_DYN,
            object::elf::EM_AARCH64,
            &["a_sym"],
            &["libc.so.6"],
            None,
        );
        assert!(inspect_rust_elf_cdylib(&aarch64)
            .unwrap_err()
            .contains("ELF64"));

        let rel = build_synthetic_elf64(
            object::elf::ET_REL,
            object::elf::EM_X86_64,
            &["a_sym"],
            &[],
            None,
        );
        assert!(inspect_rust_elf_cdylib(&rel)
            .unwrap_err()
            .contains("ET_DYN"));

        assert!(inspect_rust_elf_cdylib(b"MZ\x90\x00not_elf").is_err());
        assert!(inspect_rust_elf_cdylib(&[0x7f, b'E', b'L', b'F', 2]).is_err());
    }

    #[test]
    fn ros2_humble_imports_as_linux_manifest_and_rejects_tampered_shape() {
        let src = ros2_humble_provider_source();
        let manifest = auto_bindgen::rust_import::import(src).expect("ros2_humble source imports");
        assert_eq!(manifest.provider, "ros2_humble");
        assert_eq!(manifest.target, auto_bindgen::rust_import::F0_LINUX_TARGET);
        let deps = provider_dep_specs(src).expect("parse ros2_humble deps");
        let dep_names: Vec<&str> = deps.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(dep_names, vec!["rclrs", "ros-env", "async-std"]);
        let digest = auto_bindgen::rust_import::provider_digest(src);
        let shim = auto_bindgen::rust_import::generate_shim(&manifest);
        let shim_dg = auto_bindgen::rust_import::shim_digest(&shim);
        let manual = auto_bindgen::rust_import::to_manual_manifest_for_target(
            &manifest,
            "f0-rust-provider/1",
            &digest,
            &shim_dg,
            auto_bindgen::rust_import::F0_LINUX_TARGET,
        )
        .expect("ros2_humble admits under Linux target");
        assert!(manual.facts.functions.len() >= 10);

        let tampered = src.replacen(
            "// auto-ffi fn ros_add_two_ints symbol=ros2.add_two_ints.v1 form=complete_event",
            "// auto-ffi fn ros_add_two_ints symbol=ros2.add_two_ints.v1 form=pure ret=i32",
            1,
        );
        assert!(
            auto_bindgen::rust_import::import(&tampered).is_err(),
            "tampered event-host signature under pure form must fail loudly"
        );
    }
}

// ---------------------------------------------------------------------------
// PLAN-1308 (`FFI-2C`): Annotation-free C header & external Rust crate import
// ---------------------------------------------------------------------------

/// Result of importing an unmodified C header + C implementation sources/objects.
#[cfg(windows)]
pub struct CAutoProvider {
    pub provider: CProvider,
    pub shim_source: Option<PathBuf>,
    pub shim_object: Option<PathBuf>,
    pub extra_objects: Vec<PathBuf>,
    pub report: auto_bindgen::c_auto_import::CAutoImportReport,
}

/// Preprocess an unmodified C header, automatically extract declarations/shims
/// via `auto_bindgen::c_auto_import`, and compile any `.c` units + shim `.c`.
#[cfg(windows)]
pub fn open_c_provider_auto(
    root: &Path,
    header_path: &Path,
    c_inputs: &[PathBuf],
    extra_includes: &[PathBuf],
    config: &auto_bindgen::c_auto_import::CAutoImportConfig,
) -> Result<CAutoProvider, String> {
    if !header_path.is_file() {
        return Err(format!(
            "c-auto.header-missing: header not found at {}",
            header_path.display()
        ));
    }
    let header_dir = header_path.parent().unwrap_or(root);
    let header_name = header_path
        .file_name()
        .ok_or("header path without file name")?
        .to_string_lossy()
        .into_owned();
    let preprocessed = crate::ctool::preprocess_c_with_includes(header_path, header_dir, extra_includes)
        .map_err(|e| format!("c-auto.preprocess: {e}"))?;
    let output = auto_bindgen::c_auto_import::import_c_auto(&preprocessed, &header_name, config)
        .map_err(|e| format!("{}: {}", e.code, e.message))?;

    let build_dir = root.join(format!(".c-auto-build-{}", config.provider));
    std::fs::create_dir_all(&build_dir).map_err(|e| e.to_string())?;

    let mut include_chain = Vec::with_capacity(extra_includes.len() + 1);
    include_chain.push(header_dir.to_path_buf());
    include_chain.extend(extra_includes.iter().cloned());

    let mut compiled_objs = Vec::new();
    for input in c_inputs {
        if !input.is_file() {
            return Err(format!(
                "c-auto.input-missing: C input not found at {}",
                input.display()
            ));
        }
        if input.extension().and_then(|e| e.to_str()) == Some("obj") {
            compiled_objs.push(input.clone());
        } else {
            let stem = input
                .file_stem()
                .ok_or("C source without stem")?
                .to_string_lossy();
            let obj_path = build_dir.join(format!("{stem}.obj"));
            crate::ctool::compile_c_with_includes(input, header_dir, extra_includes, &obj_path)
                .map_err(|e| format!("c-auto.compile `{}`: {e}", input.display()))?;
            compiled_objs.push(obj_path);
        }
    }

    let (shim_source_path, shim_object_path) = if let Some(shim_src) = &output.shim_source {
        let sp = build_dir.join("auto_cshim.c");
        std::fs::write(&sp, shim_src).map_err(|e| e.to_string())?;
        let so = build_dir.join("auto_cshim.obj");
        crate::ctool::compile_c_with_includes(&sp, header_dir, extra_includes, &so)
            .map_err(|e| format!("c-auto.shim-compile: {e}"))?;
        (Some(sp), Some(so))
    } else {
        (None, None)
    };

    let primary_obj = shim_object_path
        .clone()
        .or_else(|| compiled_objs.first().cloned())
        .ok_or("c-auto.missing-object: at least one C source, object, or shim is required")?;

    let mut extra_objects = Vec::new();
    for obj in compiled_objs {
        if obj != primary_obj {
            extra_objects.push(obj);
        }
    }

    let provider_digest = ace_foreign_contract::blake3_hex(preprocessed.as_bytes());
    Ok(CAutoProvider {
        provider: CProvider {
            manifest: output.manifest,
            object: primary_obj,
            include_closure: include_chain,
            provider_digest,
            constants: output.constants,
        },
        shim_source: shim_source_path,
        shim_object: shim_object_path,
        extra_objects,
        report: output.report,
    })
}

/// Link an auto-imported C provider (primary object + extra objects + shim) into a Win64 DLL
/// exporting every admitted function symbol and handle drop symbol.
#[cfg(windows)]
pub fn build_c_auto_dll(
    auto: &CAutoProvider,
    root: &Path,
    extra_includes: &[PathBuf],
) -> Result<PathBuf, String> {
    let dir = root.join(format!("c-auto-dll-{}", auto.provider.manifest.provider));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let dll_name = format!("{}_auto_provider", auto.provider.manifest.provider);

    let mut exports = std::collections::BTreeSet::<String>::new();
    for f in &auto.provider.manifest.facts.functions {
        exports.insert(f.symbol.clone());
        if let Some(sig) = &f.resource {
            for p in &sig.params {
                if let ace_foreign_contract::resource::ResKind::TypedHandle { def, .. } = p {
                    if let Some(ds) = &def.drop_symbol {
                        exports.insert(ds.clone());
                    }
                }
            }
            match &sig.form {
                ace_foreign_contract::resource::ResourceForm::Pure {
                    ret: ace_foreign_contract::resource::ResOut::TypedHandle(def),
                }
                | ace_foreign_contract::resource::ResourceForm::Fallible {
                    out: Some(ace_foreign_contract::resource::ResOut::TypedHandle(def)),
                    ..
                } => {
                    if let Some(ds) = &def.drop_symbol {
                        exports.insert(ds.clone());
                    }
                }
                _ => {}
            }
        }
    }

    let mut def = format!("LIBRARY {dll_name}\nEXPORTS\n");
    for sym in exports {
        def.push_str(&format!("  {sym}\n"));
    }
    def.push_str("  ace_foreign_fail\n");
    std::fs::write(dir.join("exports.def"), def).map_err(|e| e.to_string())?;

    let fail_c = dir.join("failure_runtime.c");
    std::fs::write(
        &fail_c,
        "void ace_foreign_fail(int status);\n\
         __declspec(dllimport) void __stdcall ExitProcess(unsigned int code);\n\
         void ace_foreign_fail(int status) { (void)status; ExitProcess(70); }\n",
    )
    .map_err(|e| e.to_string())?;
    let fail_obj = dir.join("failure_runtime.obj");
    crate::ctool::compile_c(&fail_c, &dir, &fail_obj)
        .map_err(|e| format!("c-auto.failure-rt: {e}"))?;

    let tool = crate::ctool::find_cl().map_err(|e| format!("cl: {e}"))?;
    let msvc_root = tool
        .cl_exe
        .ancestors()
        .nth(4)
        .ok_or("cannot derive MSVC root from cl path")?;
    let msvc_include = msvc_root.join("include");
    let dll = dir.join(format!("{dll_name}.dll"));

    let mut cmd = std::process::Command::new(&tool.cl_exe);
    cmd.current_dir(&dir);
    cmd.args(["-nologo", "-LD"])
        .arg(format!("-I{}", msvc_include.display()))
        .arg(&auto.provider.object)
        .arg(&fail_obj);
    for inc in extra_includes {
        cmd.arg(format!("-I{}", inc.display()));
    }
    for extra in &auto.extra_objects {
        cmd.arg(extra);
    }
    if let Some(shim_obj) = &auto.shim_object {
        if *shim_obj != auto.provider.object {
            cmd.arg(shim_obj);
        }
    }
    cmd.arg(format!("-Fe:{}", dll.display()))
        .arg("-link")
        .arg("kernel32.lib")
        .arg("libcmt.lib")
        .arg(format!("-DEF:{}", dir.join("exports.def").display()))
        .arg(format!("-LIBPATH:{}", msvc_root.join("lib/x64").display()));
    if let Ok(sdk_um) = ace_core::link::find_sdk_um_dir() {
        if let Some(ucrt) = sdk_um
            .parent()
            .and_then(|um| um.parent())
            .map(|lib| lib.join("ucrt/x64"))
        {
            cmd.arg(format!("-LIBPATH:{}", ucrt.display()));
        }
        cmd.arg(format!("-LIBPATH:{}", sdk_um.display()));
    }

    let run = ace_core::link::run_deadlined_typed(
        &mut cmd,
        std::time::Duration::from_secs(300),
        ace_core::link::CaptureCaps {
            stdout_max: 1 << 16,
            stderr_max: 1 << 16,
        },
        vec![],
    )
    .map_err(|e| format!("cl /LD spawn: {e:?}"))?;
    if run.exit_code != Some(0) {
        return Err(format!(
            "cl /LD failed ({:?}) for {}:\n{}\n{}",
            run.exit_code,
            dll.display(),
            String::from_utf8_lossy(&run.stdout).trim(),
            String::from_utf8_lossy(&run.stderr).trim()
        ));
    }
    if !dll.is_file() {
        return Err(format!("DLL not produced at {}", dll.display()));
    }
    Ok(dll)
}

fn parse_cargo_pkg_meta(cargo_toml: &str) -> (Option<String>, Option<String>) {
    let mut in_pkg = false;
    let mut name = None;
    let mut version = None;
    for raw in cargo_toml.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            in_pkg = line == "[package]";
            continue;
        }
        if !in_pkg {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim();
            let val = v.trim().trim_matches('"').trim_matches('\'');
            if key == "name" && !val.is_empty() {
                name = Some(val.replace('-', "_"));
            } else if key == "version" && !val.is_empty() {
                version = Some(val.to_string());
            }
        }
    }
    (name, version)
}

/// Automatically import an unmodified standalone Rust crate (`Cargo.toml` + `src/lib.rs`),
/// compile it as `--crate-type=rlib`, and compile the generated `cdylib`+`staticlib` shim crate.
pub fn open_rust_crate_auto(
    root: &Path,
    crate_dir: &Path,
    config: &auto_bindgen::rust_auto_import::RustAutoImportConfig,
) -> Result<(RustProviderBuild, auto_bindgen::rust_auto_import::RustAutoImportReport), String> {
    let cargo_toml_path = crate_dir.join("Cargo.toml");
    let lib_rs_path = crate_dir.join("src/lib.rs");
    if !cargo_toml_path.is_file() {
        return Err(format!(
            "rust-auto.crate-missing: Cargo.toml not found at {}",
            cargo_toml_path.display()
        ));
    }
    if !lib_rs_path.is_file() {
        return Err(format!(
            "rust-auto.lib-missing: src/lib.rs not found at {}",
            lib_rs_path.display()
        ));
    }
    let cargo_toml = std::fs::read_to_string(&cargo_toml_path)
        .map_err(|e| format!("rust-auto.read Cargo.toml: {e}"))?;
    let lib_rs = std::fs::read_to_string(&lib_rs_path)
        .map_err(|e| format!("rust-auto.read src/lib.rs: {e}"))?;
    let (pkg_name_opt, pkg_ver_opt) = parse_cargo_pkg_meta(&cargo_toml);
    let crate_name = pkg_name_opt.unwrap_or_else(|| config.provider.replace('-', "_"));

    let mut eff_config = config.clone();
    if let Some(ver) = pkg_ver_opt {
        if eff_config.version == "1.0" {
            eff_config.version = ver;
        }
    }

    let output = auto_bindgen::rust_auto_import::import_rust_auto_for_crate(
        &lib_rs,
        &crate_name,
        &eff_config,
    )
    .map_err(|e| format!("{}: {}", e.code, e.message))?;

    let build_dir = root.join(format!("rust-auto-{}", eff_config.provider));
    let out_dir = build_dir.join("out");
    std::fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;

    let rustc_id = rustc_identity(root)?;
    let rlib_path = out_dir.join(format!("lib{crate_name}.rlib"));
    let (code, stdout, stderr) = run_rustc(
        &[
            "--edition",
            "2021",
            "--crate-type=rlib",
            "--crate-name",
            &crate_name,
            lib_rs_path.to_str().ok_or("non-utf8 lib.rs path")?,
            "-o",
            rlib_path.to_str().ok_or("non-utf8 rlib path")?,
        ],
        &build_dir,
    )?;
    if code != 0 {
        return Err(format!(
            "rust-auto.rustc-rlib failed ({code}):\n{stdout}\n{stderr}"
        ));
    }

    let shim_path = build_dir.join("shim.rs");
    std::fs::write(&shim_path, &output.shim_source).map_err(|e| e.to_string())?;

    let shim_crate = format!("{}_auto_shim", eff_config.provider);
    let cdylib = out_dir.join(format!("{shim_crate}.dll"));
    let staticlib = out_dir.join(format!("{shim_crate}.lib"));
    let extern_arg = format!("{crate_name}={}", rlib_path.to_str().ok_or("non-utf8 rlib")?);
    let lib_dep = format!("dependency={}", out_dir.to_str().ok_or("non-utf8 out dir")?);

    let (code, stdout, stderr) = run_rustc(
        &[
            "--edition",
            "2021",
            "--crate-type=cdylib",
            "--crate-type=staticlib",
            "--crate-name",
            &shim_crate,
            "--extern",
            &extern_arg,
            "-L",
            &lib_dep,
            "--out-dir",
            out_dir.to_str().ok_or("non-utf8 out dir")?,
            shim_path.to_str().ok_or("non-utf8 shim.rs path")?,
        ],
        &build_dir,
    )?;
    if code != 0 {
        return Err(format!(
            "rust-auto.rustc-cdylib failed ({code}):\n{stdout}\n{stderr}"
        ));
    }
    if !cdylib.is_file() {
        return Err(format!(
            "rust-auto.cdylib-missing: expected {}",
            cdylib.display()
        ));
    }

    let build = RustProviderBuild {
        cdylib,
        staticlib,
        manifest: output.manifest,
        shim_source: output.shim_source,
        manual: output.manual,
        provider_digest: auto_bindgen::rust_import::provider_digest(&lib_rs),
        rustc_identity: rustc_id,
    };
    Ok((build, output.report))
}
