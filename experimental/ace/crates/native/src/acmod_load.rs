//! PLAN-1097 T-02: receipt-bound loading of a loadable module (`ac.mod/1`).
//!
//! The receipt IS the module's identity. A host never resolves an export by
//! guesswork: it reads the receipt, checks the module bytes against the
//! receipt's fingerprint and the PE export table against the symbols the
//! receipt names, and only then loads. Every disagreement is the one named
//! rejection `acmod.module.mismatch` (an import outside the frozen link set
//! is `acmod.module.import`) — raised BEFORE any entry is called, so a
//! mismatched module never produces a UI effect.
//!
//! What this module does NOT do: dispatch an event, own an instance or
//! release a state root. Those are the host backend's duties (PLAN-1161).

use crate::{acmod, MnError};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// The only DLLs a loadable module may import (the frozen link set:
/// `link_dll` links kernel32 + bcrypt and nothing else).
pub const IMPORT_ALLOWLIST: [&str; 2] = ["KERNEL32.dll", "BCRYPT.dll"];

pub fn mismatch(what: impl Into<String>) -> MnError {
    MnError::Unsupported("acmod.module.mismatch", what.into())
}

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The parts of a `.acmod.json` receipt a loader binds to.
#[derive(Clone, Debug)]
pub struct Receipt {
    pub module_sha256: String,
    /// Every symbol the module must export: the entries, then the cells.
    pub entry_symbols: Vec<String>,
    pub cell_symbols: Vec<String>,
}

/// Parse a receipt. A receipt of another ABI is a mismatch, never a
/// best-effort read.
pub fn parse_receipt(json: &str) -> Result<Receipt, MnError> {
    let value: serde_json::Value =
        serde_json::from_str(json).map_err(|e| mismatch(format!("receipt is not JSON: {e}")))?;
    let abi = value.get("abi").and_then(|v| v.as_str()).unwrap_or("");
    if abi != acmod::ACMOD_ABI {
        return Err(mismatch(format!(
            "receipt abi `{abi}` is not `{}`",
            acmod::ACMOD_ABI
        )));
    }
    let string_list = |key: &str, field: &str| -> Result<Vec<String>, MnError> {
        value
            .get(key)
            .and_then(|v| v.as_array())
            .ok_or_else(|| mismatch(format!("receipt `{key}` is missing")))?
            .iter()
            .map(|row| {
                row.get(field)
                    .and_then(|v| v.as_str())
                    .map(str::to_string)
                    .ok_or_else(|| mismatch(format!("receipt `{key}[].{field}` is missing")))
            })
            .collect()
    };
    Ok(Receipt {
        module_sha256: value
            .get("module")
            .and_then(|m| m.get("sha256"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_ascii_lowercase(),
        entry_symbols: string_list("entries", "symbol")?,
        cell_symbols: string_list("cells", "symbol")?,
    })
}

impl Receipt {
    pub fn symbols(&self) -> BTreeSet<String> {
        self.entry_symbols
            .iter()
            .chain(&self.cell_symbols)
            .cloned()
            .collect()
    }
}

/// Check the module bytes against the receipt: fingerprint, export set and
/// import set. Pure — nothing is loaded.
pub fn verify(receipt: &Receipt, dll_bytes: &[u8]) -> Result<(), MnError> {
    let actual = sha256_hex(dll_bytes);
    if receipt.module_sha256.is_empty() || receipt.module_sha256 != actual {
        return Err(mismatch(format!(
            "module sha256 {actual} is not the receipt's {}",
            receipt.module_sha256
        )));
    }
    let pe = PeView::parse(dll_bytes)?;
    let exported: BTreeSet<String> = pe.exports()?.into_iter().collect();
    let expected = receipt.symbols();
    let missing: Vec<&String> = expected.difference(&exported).collect();
    if !missing.is_empty() {
        return Err(mismatch(format!(
            "module does not export {} receipt symbol(s): {}",
            missing.len(),
            missing
                .iter()
                .map(|s| s.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        )));
    }
    let extra: Vec<&String> = exported.difference(&expected).collect();
    if !extra.is_empty() {
        return Err(mismatch(format!(
            "module exports {} symbol(s) the receipt does not name: {}",
            extra.len(),
            extra
                .iter()
                .map(|s| s.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        )));
    }
    for dll in pe.import_dlls()? {
        if !IMPORT_ALLOWLIST
            .iter()
            .any(|allowed| allowed.eq_ignore_ascii_case(&dll))
        {
            return Err(MnError::Unsupported(
                "acmod.module.import",
                format!("module imports `{dll}`, outside the frozen link set"),
            ));
        }
    }
    Ok(())
}

/// A loaded module. Dropping it unloads the library; there is no other way
/// to release it, so no entry can be called through a stale handle.
#[cfg(windows)]
pub struct LoadedModule {
    handle: windows_sys::Win32::Foundation::HMODULE,
    _path: PathBuf,
}

#[cfg(windows)]
impl LoadedModule {
    /// Verify `dll_path` against `receipt`, then load it and resolve every
    /// symbol the receipt names.
    pub fn load(dll_path: &Path, receipt: &Receipt) -> Result<Self, MnError> {
        use windows_sys::Win32::System::LibraryLoader::{
            GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR,
            LOAD_LIBRARY_SEARCH_SYSTEM32,
        };
        let bytes = std::fs::read(dll_path)
            .map_err(|e| MnError::Infra(format!("read {}: {e}", dll_path.display())))?;
        verify(receipt, &bytes)?;
        let wide: Vec<u16> = dll_path
            .as_os_str()
            .to_str()
            .ok_or_else(|| mismatch("module path is not UTF-16 encodable"))?
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        // The module's own directory (never the process CWD) + System32:
        // the import set is audited above, so the loader only ever resolves
        // kernel32/bcrypt, from the system.
        let handle = unsafe {
            LoadLibraryExW(
                wide.as_ptr(),
                std::ptr::null_mut(),
                LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
            )
        };
        if handle.is_null() {
            return Err(mismatch(format!(
                "LoadLibraryExW refused {}: {}",
                dll_path.display(),
                std::io::Error::last_os_error()
            )));
        }
        let loaded = Self {
            handle,
            _path: dll_path.to_path_buf(),
        };
        for symbol in receipt.symbols() {
            let name = std::ffi::CString::new(symbol.as_str())
                .map_err(|_| mismatch(format!("symbol `{symbol}` is not a C string")))?;
            // Safety: `handle` is live for `loaded`'s lifetime; the name is a
            // valid NUL-terminated string.
            let resolved = unsafe { GetProcAddress(handle, name.as_ptr() as *const u8) };
            if resolved.is_none() {
                return Err(mismatch(format!(
                    "module does not resolve exported symbol `{}`",
                    name.to_string_lossy()
                )));
            }
        }
        Ok(loaded)
    }

    /// Address of one exported symbol. A symbol the receipt does not name
    /// is a mismatch: the host can only reach what the receipt binds.
    pub fn symbol(&self, name: &str) -> Result<*const (), MnError> {
        use windows_sys::Win32::System::LibraryLoader::GetProcAddress;
        let name = std::ffi::CString::new(name)
            .map_err(|_| mismatch(format!("symbol `{name}` is not a C string")))?;
        // Safety: `handle` is live for `self`'s lifetime; the name is a
        // valid NUL-terminated string.
        let export = unsafe { GetProcAddress(self.handle, name.as_ptr() as *const u8) };
        let Some(export) = export else {
            return Err(mismatch(format!(
                "module does not export `{}`",
                name.to_string_lossy()
            )));
        };
        // The export is mapped for as long as `self` lives; the caller only
        // borrows the address through `self`.
        Ok(export as *const ())
    }
}

#[cfg(windows)]
impl Drop for LoadedModule {
    fn drop(&mut self) {
        use windows_sys::Win32::Foundation::FreeLibrary;
        // Safety: `handle` came from one successful `LoadLibraryExW` and is
        // released exactly once, here. No caller can hold an entry address
        // past this point: `symbol` only lends it through `&self`.
        unsafe { FreeLibrary(self.handle) };
    }
}

/// Read-only view of a PE32(+) image: enough to enumerate the export names
/// and the imported DLL names.
struct PeView<'a> {
    bytes: &'a [u8],
    data_dir: usize,
    num_sections: usize,
    sections: usize,
}

impl<'a> PeView<'a> {
    fn parse(bytes: &'a [u8]) -> Result<Self, MnError> {
        let u16_at = |off: usize| -> Result<u16, MnError> {
            let b = bytes
                .get(off..off + 2)
                .ok_or_else(|| mismatch("truncated PE image"))?;
            Ok(u16::from_le_bytes([b[0], b[1]]))
        };
        let u32_at = |off: usize| -> Result<u32, MnError> {
            let b = bytes
                .get(off..off + 4)
                .ok_or_else(|| mismatch("truncated PE image"))?;
            Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        };
        if u16_at(0)? != 0x5A4D {
            return Err(mismatch("not a PE image (no MZ signature)"));
        }
        let pe = u32_at(0x3C)? as usize;
        if u32_at(pe)? != 0x0000_4550 {
            return Err(mismatch("bad PE signature"));
        }
        let num_sections = u16_at(pe + 6)? as usize;
        let opt_size = u16_at(pe + 20)? as usize;
        let opt = pe + 24;
        let data_dir = match u16_at(opt)? {
            0x10B => opt + 96,
            0x20B => opt + 112,
            other => {
                return Err(mismatch(format!(
                    "unknown optional header magic {other:#x}"
                )))
            }
        };
        Ok(Self {
            bytes,
            data_dir,
            num_sections,
            sections: opt + opt_size,
        })
    }

    fn u32(&self, off: usize) -> Result<u32, MnError> {
        let b = self
            .bytes
            .get(off..off + 4)
            .ok_or_else(|| mismatch("truncated PE image"))?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    /// File offset of an RVA through the section table.
    fn offset_of(&self, rva: usize) -> Result<usize, MnError> {
        for index in 0..self.num_sections {
            let section = self.sections + index * 40;
            let vaddr = self.u32(section + 12)? as usize;
            let raw_size = self.u32(section + 16)? as usize;
            let raw_ptr = self.u32(section + 20)? as usize;
            if rva >= vaddr && rva < vaddr + raw_size.max(1) {
                return Ok(rva - vaddr + raw_ptr);
            }
        }
        Err(mismatch(format!("rva {rva:#x} is in no section")))
    }

    fn c_string(&self, rva: usize) -> Result<String, MnError> {
        let start = self.offset_of(rva)?;
        let rest = self
            .bytes
            .get(start..)
            .ok_or_else(|| mismatch("truncated PE string"))?;
        let end = rest
            .iter()
            .position(|&b| b == 0)
            .ok_or_else(|| mismatch("unterminated PE string"))?;
        Ok(String::from_utf8_lossy(&rest[..end]).into_owned())
    }

    /// Sorted names of the export directory (data directory 0).
    pub fn exports(&self) -> Result<Vec<String>, MnError> {
        let export_rva = self.u32(self.data_dir)? as usize;
        if export_rva == 0 {
            return Ok(Vec::new());
        }
        let dir = self.offset_of(export_rva)?;
        let count = self.u32(dir + 24)? as usize;
        let names_rva = self.u32(dir + 32)? as usize;
        let names = self.offset_of(names_rva)?;
        let mut out = Vec::with_capacity(count);
        for index in 0..count {
            out.push(self.c_string(self.u32(names + index * 4)? as usize)?);
        }
        out.sort();
        Ok(out)
    }

    /// Names of the imported DLLs (data directory 1).
    pub fn import_dlls(&self) -> Result<Vec<String>, MnError> {
        let import_rva = self.u32(self.data_dir + 8)? as usize;
        if import_rva == 0 {
            return Ok(Vec::new());
        }
        let mut out = Vec::new();
        let mut cursor = self.offset_of(import_rva)?;
        while self.u32(cursor)? != 0 {
            out.push(self.c_string(self.u32(cursor + 12)? as usize)?);
            cursor += 20;
        }
        Ok(out)
    }
}

/// The exported symbols and imported DLLs of a module image on disk — the
/// evidence surface a receipt audit reads.
pub fn inspect(dll_path: &Path) -> Result<(Vec<String>, Vec<String>), MnError> {
    let bytes = std::fs::read(dll_path)
        .map_err(|e| MnError::Infra(format!("read {}: {e}", dll_path.display())))?;
    let pe = PeView::parse(&bytes)?;
    Ok((pe.exports()?, pe.import_dlls()?))
}
