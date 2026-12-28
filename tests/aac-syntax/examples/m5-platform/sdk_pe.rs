//! Distinguish the tool's imports from a Windows compatibility shim that
//! can be present in one loaded-module snapshot and absent in the next.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// Read the normal and delay-load import names of the actual SDK executable.
pub(super) fn imports(image: &[u8]) -> Result<BTreeSet<String>, String> {
    // This bounds the PE header, optional header and section table, and
    // checks the file-backed extent of each nonempty section.
    auto_host_runtime::aace_cli::verify_pe_x64_bytes(image, "SDK tool")
        .map_err(|err| format!("invalid SDK executable: {err:?}"))?;
    let word = |off| u16::from_le_bytes(image[off..off + 2].try_into().unwrap()) as usize;
    let dword = |off| u32::from_le_bytes(image[off..off + 4].try_into().unwrap()) as usize;
    let pe = dword(60);
    let opt = pe + 24;
    let sections = opt + word(pe + 20);
    let count = dword(opt + 108);
    if count < 2 || count > (sections - opt - 112) / 8 {
        return Err("invalid SDK image directory count".into());
    }
    let mapped = |rva: usize| {
        for i in 0..word(pe + 6) {
            let section = sections + 40 * i;
            let start = dword(section + 12);
            let size = dword(section + 16);
            if (start..start + size).contains(&rva) {
                let raw = dword(section + 20);
                return Ok(&image[raw + (rva - start)..raw + size]);
            }
        }
        Err(format!("unmapped SDK import RVA {rva:#x}"))
    };
    let mut names = BTreeSet::new();
    // Directory index, descriptor size, name RVA offset in the descriptor.
    for (index, width, name_offset) in [(1, 20, 12), (13, 32, 4)] {
        if index >= count {
            continue;
        }
        let dir = opt + 112 + index * 8;
        let (rva, size) = (dword(dir), dword(dir + 4));
        if rva == 0 && size == 0 && index == 13 {
            continue;
        }
        let descriptors = mapped(rva)?
            .get(..size)
            .ok_or("truncated SDK import table")?;
        let mut terminated = false;
        for descriptor in descriptors.chunks_exact(width) {
            if descriptor.iter().all(|&v| v == 0) {
                terminated = true;
                break;
            }
            if index == 13 && descriptor[..4] != 1u32.to_le_bytes() {
                return Err("expected RVA-based delay imports".into());
            }
            let name = &descriptor[name_offset..name_offset + 4];
            let bytes = mapped(u32::from_le_bytes(name.try_into().unwrap()) as usize)?;
            let end = bytes
                .iter()
                .position(|&b| b == 0)
                .ok_or("unterminated SDK import")?;
            let name = std::str::from_utf8(&bytes[..end]).map_err(|_| "invalid DLL name")?;
            if name.is_empty() || !name.is_ascii() {
                return Err("empty or non-ASCII SDK import".into());
            }
            names.insert(name.to_ascii_lowercase());
        }
        if !terminated || names.is_empty() {
            return Err("empty or unterminated SDK import table".into());
        }
    }
    Ok(names)
}

pub(super) fn runtime_libraries(
    system: &Path,
    paths: &[PathBuf],
    imports: &BTreeSet<String>,
) -> Result<Vec<String>, String> {
    let mut libs = BTreeSet::new();
    for path in paths {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or("invalid runtime library")?
            .to_ascii_lowercase();
        if !name.ends_with(".dll") {
            continue;
        }
        // Check origin even for OS modules that need not be present every run.
        if !path
            .parent()
            .is_some_and(|dir| dir.as_os_str().eq_ignore_ascii_case(system.as_os_str()))
        {
            return Err(format!("non-system runtime library: {}", path.display()));
        }
        // A system-injected AppCompat shim is not a dependency of this tool.
        // Keep it when the actual image names it, like every other loaded DLL.
        if name != "apphelp.dll" || imports.contains(&name) {
            libs.insert(name);
        }
    }
    if !libs.contains("kernel32.dll") {
        return Err("native runtime snapshot missing kernel32.dll".into());
    }
    Ok(libs.into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v02_windows_shim_is_optional_only_for_system_injection() {
        let tool = std::env::current_exe().unwrap();
        let image = std::fs::read(tool).unwrap();
        let mut declared = imports(&image).unwrap();
        assert!(declared.contains("kernel32.dll"));
        assert!(!declared.contains("apphelp.dll"));
        assert!(imports(&image[..512]).is_err());
        let system = Path::new(r"C:\Windows\System32");
        let mut loaded = vec![system.join("KERNEL32.dll"), system.join("ntdll.dll")];
        let stable = runtime_libraries(system, &loaded, &declared).unwrap();
        assert_eq!(stable, ["kernel32.dll", "ntdll.dll"]);
        loaded.push(system.join("AppHelp.dll"));
        assert_eq!(
            runtime_libraries(system, &loaded, &declared).unwrap(),
            stable
        );
        declared.insert("apphelp.dll".into());
        assert!(runtime_libraries(system, &loaded, &declared)
            .unwrap()
            .contains(&"apphelp.dll".into()));
        declared.remove("apphelp.dll");
        loaded.push(PathBuf::from(r"C:\elsewhere\apphelp.dll"));
        assert!(runtime_libraries(system, &loaded, &declared)
            .unwrap_err()
            .contains("non-system"));
    }
}
