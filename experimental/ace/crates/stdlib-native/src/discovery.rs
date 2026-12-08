use crate::manifest::{
    verify_manifest_library, verify_regular_file_no_symlink, NativeLibId,
    StdlibNativeError, StdlibNativeLibraryEntry, StdlibNativeManifest,
    APP_SIBLING_MANIFEST_FILENAME, DEFAULT_TOOLCHAIN_VERSION, ENV_STDLIB_NATIVE_DIR,
    MANIFEST_FILENAME, MANIFEST_SCHEMA_VERSION, STDLIB_NATIVE_ABI_VERSION,
};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResolveTier {
    AppSibling,
    OverrideEnv,
    UserCache,
    CompilerInstall,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedNativeLib {
    pub id: NativeLibId,
    pub path: PathBuf,
    pub sha256: String,
    pub abi_version: u32,
    pub tier: ResolveTier,
}

#[derive(Clone, Debug)]
pub struct ResolveContext {
    pub app_exe_dir: Option<PathBuf>,
    pub override_dir: Option<PathBuf>,
    pub user_cache_root: Option<PathBuf>,
    pub compiler_install_dir: Option<PathBuf>,
    pub toolchain_version: String,
    pub target_triple: String,
}

impl ResolveContext {
    pub fn from_host_env() -> Self {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf));
        let override_dir = std::env::var_os(ENV_STDLIB_NATIVE_DIR)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from);
        let user_cache_root = std::env::var_os("USERPROFILE")
            .or_else(|| std::env::var_os("HOME"))
            .filter(|v| !v.is_empty())
            .map(|h| PathBuf::from(h).join(".auto").join("toolchains"));
        Self {
            app_exe_dir: exe_dir.clone(),
            override_dir,
            user_cache_root,
            compiler_install_dir: exe_dir,
            toolchain_version: DEFAULT_TOOLCHAIN_VERSION.to_string(),
            target_triple: crate::manifest::host_target_triple().to_string(),
        }
    }
}

pub fn resolve_library(
    id: NativeLibId,
    ctx: &ResolveContext,
) -> Result<ResolvedNativeLib, StdlibNativeError> {
    let mut searched = Vec::new();

    // Tier 1: AppSibling (manifest-verified only; bare un-manifested files are not trusted)
    if let Some(app_dir) = &ctx.app_exe_dir {
        let sibling_manifest = app_dir.join(APP_SIBLING_MANIFEST_FILENAME);
        searched.push(sibling_manifest.clone());
        if sibling_manifest.exists() {
            return verify_manifest_library(
                app_dir,
                APP_SIBLING_MANIFEST_FILENAME,
                id,
                &ctx.target_triple,
                ResolveTier::AppSibling,
            );
        }
        let nested = app_dir.join("stdlib-native").join(&ctx.target_triple);
        let nested_manifest = nested.join(MANIFEST_FILENAME);
        searched.push(nested_manifest.clone());
        if nested_manifest.exists() {
            return verify_manifest_library(
                &nested,
                MANIFEST_FILENAME,
                id,
                &ctx.target_triple,
                ResolveTier::AppSibling,
            );
        }
    }

    // Tier 2: OverrideEnv (fail-closed when set!)
    if let Some(ov) = &ctx.override_dir {
        let direct_manifest = ov.join(MANIFEST_FILENAME);
        searched.push(direct_manifest.clone());
        if direct_manifest.exists() {
            return verify_manifest_library(
                ov,
                MANIFEST_FILENAME,
                id,
                &ctx.target_triple,
                ResolveTier::OverrideEnv,
            );
        }
        let nested = ov.join("stdlib-native").join(&ctx.target_triple);
        let nested_manifest = nested.join(MANIFEST_FILENAME);
        searched.push(nested_manifest.clone());
        if nested_manifest.exists() {
            return verify_manifest_library(
                &nested,
                MANIFEST_FILENAME,
                id,
                &ctx.target_triple,
                ResolveTier::OverrideEnv,
            );
        }
        return Err(StdlibNativeError::OverrideInvalid(format!(
            "no valid {} under {}",
            MANIFEST_FILENAME,
            ov.display()
        )));
    }

    // Tier 3: UserCache
    if let Some(cache_root) = &ctx.user_cache_root {
        let pack_dir = cache_root
            .join(&ctx.toolchain_version)
            .join("stdlib-native")
            .join(&ctx.target_triple);
        let manifest_path = pack_dir.join(MANIFEST_FILENAME);
        searched.push(manifest_path.clone());
        if manifest_path.exists() {
            return verify_manifest_library(
                &pack_dir,
                MANIFEST_FILENAME,
                id,
                &ctx.target_triple,
                ResolveTier::UserCache,
            );
        }
    }

    // Tier 4: CompilerInstall
    if let Some(install_dir) = &ctx.compiler_install_dir {
        let pack_dir = install_dir.join("stdlib-native").join(&ctx.target_triple);
        let manifest_path = pack_dir.join(MANIFEST_FILENAME);
        searched.push(manifest_path.clone());
        if manifest_path.exists() {
            return verify_manifest_library(
                &pack_dir,
                MANIFEST_FILENAME,
                id,
                &ctx.target_triple,
                ResolveTier::CompilerInstall,
            );
        }
    }

    Err(StdlibNativeError::NotFound {
        id,
        target: ctx.target_triple.clone(),
        searched,
    })
}

pub fn stage_for_app_output(
    id: NativeLibId,
    ctx: &ResolveContext,
    app_output_dir: &Path,
) -> Result<ResolvedNativeLib, StdlibNativeError> {
    let resolved = resolve_library(id, ctx)?;
    std::fs::create_dir_all(app_output_dir)
        .map_err(|e| StdlibNativeError::Io(format!("{}: {e}", app_output_dir.display())))?;
    let filename = id.filename_for_target(&ctx.target_triple);
    let dst_lib = app_output_dir.join(filename);
    let size_bytes = verify_regular_file_no_symlink(&resolved.path)?;
    std::fs::copy(&resolved.path, &dst_lib).map_err(|e| {
        StdlibNativeError::Io(format!(
            "copy {} -> {}: {e}",
            resolved.path.display(),
            dst_lib.display()
        ))
    })?;

    let manifest_path = app_output_dir.join(APP_SIBLING_MANIFEST_FILENAME);
    let mut libraries = if manifest_path.exists() {
        let existing = crate::manifest::read_and_validate_manifest(&manifest_path, &ctx.target_triple)?;
        existing.libraries
    } else {
        Vec::new()
    };
    libraries.retain(|e| e.id != id.id_str());
    libraries.push(StdlibNativeLibraryEntry {
        id: id.id_str().to_string(),
        filename: filename.to_string(),
        sha256: resolved.sha256.clone(),
        size_bytes,
        exports_contract: id.exports_contract().to_string(),
    });
    libraries.sort_by(|a, b| a.id.cmp(&b.id));

    let manifest = StdlibNativeManifest {
        schema_version: MANIFEST_SCHEMA_VERSION,
        toolchain_version: ctx.toolchain_version.clone(),
        target_triple: ctx.target_triple.clone(),
        abi_version: STDLIB_NATIVE_ABI_VERSION,
        libraries,
    };
    let json = serde_json::to_vec_pretty(&manifest)
        .map_err(|e| StdlibNativeError::Io(format!("serialize manifest: {e}")))?;
    std::fs::write(&manifest_path, json)
        .map_err(|e| StdlibNativeError::Io(format!("{}: {e}", manifest_path.display())))?;

    verify_manifest_library(
        app_output_dir,
        APP_SIBLING_MANIFEST_FILENAME,
        id,
        &ctx.target_triple,
        ResolveTier::AppSibling,
    )
}
