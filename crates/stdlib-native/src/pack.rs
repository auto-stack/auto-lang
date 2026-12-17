use crate::discovery::ResolveTier;
use crate::manifest::{
    read_and_validate_manifest, verify_entry_in_dir, verify_library_binary_target,
    verify_regular_file_no_symlink, NativeLibId, StdlibNativeError, StdlibNativeLibraryEntry,
    StdlibNativeManifest, MANIFEST_FILENAME, MANIFEST_SCHEMA_VERSION, STDLIB_NATIVE_ABI_VERSION,
};
use crate::sha256::sha256_file;
use std::path::{Path, PathBuf};

pub fn build_offline_pack_dir(
    out_root: &Path,
    target_triple: &str,
    toolchain_version: &str,
    libs: &[(NativeLibId, &Path)],
) -> Result<PathBuf, StdlibNativeError> {
    let pack_dir = out_root.join("stdlib-native").join(target_triple);
    std::fs::create_dir_all(&pack_dir)
        .map_err(|e| StdlibNativeError::Io(format!("{}: {e}", pack_dir.display())))?;

    let mut entries = Vec::with_capacity(libs.len());
    for &(id, src_path) in libs {
        let size_bytes = verify_regular_file_no_symlink(src_path)?;
        let filename = id.filename_for_target(target_triple);
        let dst_path = pack_dir.join(filename);
        std::fs::copy(src_path, &dst_path).map_err(|e| {
            StdlibNativeError::Io(format!(
                "copy {} -> {}: {e}",
                src_path.display(),
                dst_path.display()
            ))
        })?;
        let sha = sha256_file(&dst_path)
            .map_err(|e| StdlibNativeError::Io(format!("{}: {e}", dst_path.display())))?;
        entries.push(StdlibNativeLibraryEntry {
            id: id.id_str().to_string(),
            filename: filename.to_string(),
            sha256: sha,
            size_bytes,
            exports_contract: id.exports_contract().to_string(),
        });
    }
    entries.sort_by(|a, b| a.id.cmp(&b.id));

    let manifest = StdlibNativeManifest {
        schema_version: MANIFEST_SCHEMA_VERSION,
        toolchain_version: toolchain_version.to_string(),
        target_triple: target_triple.to_string(),
        abi_version: STDLIB_NATIVE_ABI_VERSION,
        libraries: entries,
    };
    let json = serde_json::to_vec_pretty(&manifest)
        .map_err(|e| StdlibNativeError::Io(format!("serialize manifest: {e}")))?;
    let manifest_path = pack_dir.join(MANIFEST_FILENAME);
    std::fs::write(&manifest_path, json)
        .map_err(|e| StdlibNativeError::Io(format!("{}: {e}", manifest_path.display())))?;

    Ok(pack_dir)
}

pub fn import_offline_pack_dir(
    src_pack_dir: &Path,
    user_cache_root: &Path,
    expected_target: &str,
) -> Result<PathBuf, StdlibNativeError> {
    let src_dir = if src_pack_dir.join(MANIFEST_FILENAME).exists() {
        src_pack_dir.to_path_buf()
    } else {
        src_pack_dir.join("stdlib-native").join(expected_target)
    };
    let manifest_path = src_dir.join(MANIFEST_FILENAME);
    let manifest = read_and_validate_manifest(&manifest_path, expected_target)?;

    // Validate all entries BEFORE touching destination
    for entry in &manifest.libraries {
        let id = match entry.id.as_str() {
            "tls" => NativeLibId::Tls,
            "sqlite" => NativeLibId::Sqlite,
            other => {
                return Err(StdlibNativeError::InvalidManifest(format!(
                    "unknown library id `{other}`"
                )))
            }
        };
        let resolved = verify_entry_in_dir(
            &src_dir,
            entry,
            manifest.abi_version,
            id,
            ResolveTier::UserCache,
        )?;
        verify_library_binary_target(&resolved.path, expected_target)?;
    }

    let parent = user_cache_root
        .join(&manifest.toolchain_version)
        .join("stdlib-native");
    std::fs::create_dir_all(&parent)
        .map_err(|e| StdlibNativeError::Io(format!("{}: {e}", parent.display())))?;

    let stage_dir = parent.join(format!(
        ".tmp-import-{}-{}",
        expected_target,
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&stage_dir);
    std::fs::create_dir_all(&stage_dir)
        .map_err(|e| StdlibNativeError::Io(format!("{}: {e}", stage_dir.display())))?;

    for entry in &manifest.libraries {
        std::fs::copy(
            src_dir.join(&entry.filename),
            stage_dir.join(&entry.filename),
        )
        .map_err(|e| StdlibNativeError::Io(format!("stage {}: {e}", entry.filename)))?;
    }
    std::fs::copy(&manifest_path, stage_dir.join(MANIFEST_FILENAME))
        .map_err(|e| StdlibNativeError::Io(format!("stage manifest: {e}")))?;

    let final_dir = parent.join(expected_target);
    let backup_dir = parent.join(format!(".bak-{}-{}", expected_target, std::process::id()));
    let _ = std::fs::remove_dir_all(&backup_dir);
    let had_old = final_dir.exists();
    if had_old {
        std::fs::rename(&final_dir, &backup_dir)
            .map_err(|e| StdlibNativeError::Io(format!("backup old pack: {e}")))?;
    }
    if let Err(e) = std::fs::rename(&stage_dir, &final_dir) {
        if had_old {
            let _ = std::fs::rename(&backup_dir, &final_dir);
        }
        let _ = std::fs::remove_dir_all(&stage_dir);
        return Err(StdlibNativeError::Io(format!("commit pack: {e}")));
    }
    if had_old {
        let _ = std::fs::remove_dir_all(&backup_dir);
    }
    Ok(final_dir)
}
