//! Windows x64 static package. The link inventory is the commit point: a
//! reader of an earlier manifest must never see partly overwritten objects.
use super::{sha256_hex, MnError, ObjectInput, SCRATCH_SEQ};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::atomic::Ordering,
};

fn error(e: impl std::fmt::Display) -> MnError {
    MnError::Infra(format!("static package: {e}"))
}

fn check_library(bytes: &[u8], storage: bool) -> Result<[String; 3], MnError> {
    // Archive linker member #1 lists the public symbols as terminated names.
    // Do not accidentally accept a freestanding library with a second CRT.
    if bytes.get(..8) != Some(b"!<arch>\n") || bytes.get(8) != Some(&b'/') {
        return Err(error("expected an MSVC static library"));
    }
    let size = bytes
        .get(56..66)
        .and_then(|s| std::str::from_utf8(s).ok())
        .and_then(|s| s.trim().parse::<usize>().ok())
        .ok_or_else(|| error("bad archive index"))?;
    let index = bytes
        .get(68..)
        .and_then(|b| b.get(..size))
        .ok_or_else(|| error("short archive index"))?;
    // The member starts with a big-endian count and one file offset per
    // symbol. The first name immediately follows the last offset.
    let count = index
        .first_chunk::<4>()
        .map(|n| u32::from_be_bytes(*n) as usize)
        .ok_or_else(|| error("missing archive symbol count"))?;
    let names = count
        .checked_mul(4)
        .and_then(|bytes| index[4..].get(bytes..))
        .ok_or_else(|| error("bad archive symbol count"))?;
    let has = |name: &[u8]| names.split(|&b| b == 0).take(count).any(|s| s == name);
    if !has(b"ac_rt_static_host_v1") || (storage && !has(b"ac_rt_storage_version")) {
        return Err(error(
            "rebuild runtime support libraries with feature static-host",
        ));
    }
    let prefix = if has(b"ac_rt_context_enter") {
        "ac_rt_context_"
    } else {
        "ac_rt_text_context_"
    };
    let exports = ["enter", "leave", "drop"].map(|name| format!("{prefix}{name}"));
    if !has(b"ac_rt_context_state")
        || (storage && prefix != "ac_rt_context_")
        || !exports.iter().all(|name| has(name.as_bytes()))
    {
        return Err(error("missing multi-root runtime context exports"));
    }
    Ok(exports)
}

pub(super) fn publish(
    out: &Path,
    stem: &str,
    objects: &[ObjectInput],
    libs: &[PathBuf],
    receipt: &str,
) -> Result<(PathBuf, PathBuf, String), MnError> {
    let mut data: Value = serde_json::from_str(receipt).map_err(error)?;
    let fields = data["cells"]
        .as_array()
        .ok_or_else(|| error("missing cells"))?
        .len();
    data.as_object_mut()
        .ok_or_else(|| error("expected root package"))?
        .remove("module");
    data["abi"] = json!("ac.static/1");
    data["state"]["dirty_entry"] = json!(crate::acmod_state::STATE_DIRTY_SYMBOL);
    data["state"]["dirty_bytes"] = json!(fields.div_ceil(8));
    let storage = data.get("storage_exports").is_some();
    if storage {
        data["storage_exports"]
            .as_array_mut()
            .ok_or_else(|| error("bad storage ABI"))?
            .push(json!("ac_rt_storage_version"));
    }
    // The collections library already contains the text implementation.
    let [sdk] = libs else {
        return Err(error("expected one resolved runtime library"));
    };
    let runtime = fs::read(sdk).map_err(error)?;
    data["context_exports"] = json!(check_library(&runtime, storage)?);
    let mut parts = Vec::new();
    for (i, obj) in objects.iter().enumerate() {
        if obj.bytes.get(..2) != Some(b"\x64\x86") {
            return Err(error(format!("expected AMD64 COFF for {}", obj.name)));
        }
        parts.push((
            format!("u{i:05}.obj"),
            obj.bytes.as_slice(),
            sha256_hex(&obj.bytes),
        ));
    }
    let sdk_hash = sha256_hex(&runtime);
    if !data["build"]["support_sha256"]
        .as_array()
        .is_some_and(|v| v.iter().any(|h| h == &sdk_hash))
    {
        return Err(error("runtime changed while compiling"));
    }
    parts.push(("runtime.lib".to_owned(), runtime.as_slice(), sdk_hash));
    let id = sha256_hex(
        parts
            .iter()
            .flat_map(|p| p.2.bytes())
            .collect::<Vec<_>>()
            .as_slice(),
    );
    let dir = format!("{stem}.acstatic-{}", &id[..24]);
    let mut paths = Vec::new();
    let mut hashes = BTreeMap::new();
    for (name, _, hash) in &parts {
        let rel = format!("{dir}/{name}");
        paths.push(rel.clone());
        hashes.insert(rel, hash);
    }
    let libraries = paths.split_off(objects.len());
    data["link"] =
        json!({"format":"coff-x86_64","objects":paths,"libraries":libraries,"sha256":hashes});
    let text = serde_json::to_string_pretty(&data).map_err(error)?;
    fs::create_dir_all(out).map_err(error)?;
    let manifest = out.join(format!("{stem}.acstatic.json"));
    let target = out.join(&dir);
    let ticket = format!(
        ".acstatic-{}-{}",
        std::process::id(),
        SCRATCH_SEQ.fetch_add(1, Ordering::Relaxed)
    );
    let tmp = out.join(&ticket);
    let pending = out.join(format!("{ticket}.json"));
    fs::create_dir(&tmp).map_err(error)?;
    let result = (|| -> Result<(), MnError> {
        if !target.exists() {
            for (name, bytes, _) in &parts {
                fs::write(tmp.join(name), bytes).map_err(error)?;
            }
            if let Err(e) = fs::rename(&tmp, &target) {
                if !target.exists() {
                    return Err(error(e));
                }
            }
        }
        // Reusing a content-addressed directory also verifies it is intact.
        if tmp.exists() {
            for (name, _, hash) in &parts {
                if &sha256_hex(&fs::read(target.join(name)).map_err(error)?) != hash {
                    return Err(error(format!("damaged link input {name}")));
                }
            }
        }
        fs::write(&pending, &text).map_err(error)?;
        fs::rename(&pending, &manifest).map_err(error)?;
        Ok(())
    })();
    let _ = fs::remove_file(&pending);
    let _ = fs::remove_dir_all(&tmp);
    result?;
    Ok((target, manifest, text))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn index(names: &[&str]) -> Vec<u8> {
        let mut index = (names.len() as u32).to_be_bytes().to_vec();
        index.resize(index.len() + names.len() * 4, 1);
        for name in names {
            index.extend(name.bytes());
            index.push(0);
        }
        let mut bytes = b"!<arch>\n/".to_vec();
        bytes.resize(56, b' ');
        bytes.extend(format!("{:<10}`\n", index.len()).bytes());
        bytes.extend(index);
        bytes
    }

    #[test]
    fn static_archive_must_declare_host_abi_and_requested_services() {
        let freestanding = index(&["memcpy", "ac_rt_trace_ops"]);
        assert!(check_library(&freestanding, false).is_err());
        assert!(check_library(&index(&["ac_rt_static_host_v1"]), false).is_err());
        let text = index(&[
            "ac_rt_static_host_v1",
            "ac_rt_context_state",
            "ac_rt_text_context_enter",
            "ac_rt_text_context_leave",
            "ac_rt_text_context_drop",
        ]);
        assert!(check_library(&text, false).is_ok());
        assert!(check_library(&text, true).is_err());
        let sdk = index(&[
            "ac_rt_static_host_v1",
            "ac_rt_storage_version",
            "ac_rt_context_state",
            "ac_rt_context_enter",
            "ac_rt_context_leave",
            "ac_rt_context_drop",
        ]);
        assert!(check_library(&sdk, true).is_ok());
        assert!(check_library(&sdk[..sdk.len() - 1], true).is_err());
    }

    #[test]
    fn ignores_strings_outside_the_archive_symbol_table() {
        let mut sdk = index(&["prefix_ac_rt_static_host_v1"]);
        sdk.extend(b"ac_rt_static_host_v1\0");
        assert!(check_library(&sdk, false).is_err());
        sdk[68..72].copy_from_slice(&u32::MAX.to_be_bytes());
        assert!(check_library(&sdk, false).is_err());
    }
}
