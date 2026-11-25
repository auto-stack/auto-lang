//! PE32+ inspection and bounded-determinism metadata normalization for
//! PLAN-1054 T-04/T-09.
//!
//! Only explicitly named COFF/Debug/CodeView-RSDS metadata fields may be
//! zeroed when comparing Gen2 vs Gen3 native PE images; code, read-only
//! constants, data sections, import tables, and PDB path strings remain
//! unmasked so any semantic or instruction difference fails determinism.

/// Declared Windows OS runtime import surface for standalone AAC native PEs.
pub const DECLARED_OS_IMPORT_PREFIXES: &[&str] = &[
    "KERNEL32",
    "NTDLL",
    "BCRYPT",
    "MSVCRT",
    "VCRUNTIME",
    "API-MS-WIN-",
];

/// Metadata fields normalized during bounded PE determinism comparison.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedPeFields {
    pub coff_timestamp: bool,
    pub optional_checksum: bool,
    pub debug_timestamps: usize,
    pub rsds_guids_and_ages: usize,
}

/// Result of bounded metadata normalization over a PE32+ image.
#[derive(Debug, Clone)]
pub struct NormalizedPe {
    pub normalized_bytes: Vec<u8>,
    pub normalized_blake3: blake3::Hash,
    pub fields: NormalizedPeFields,
}

struct PeLayout {
    pe_off: usize,
    opt_off: usize,
    dd_off: usize,
    num_sections: usize,
    sec_off: usize,
}

fn read_le(bytes: &[u8], at: usize, n: usize) -> Result<u64, String> {
    let slice = bytes
        .get(at..at + n)
        .ok_or_else(|| format!("PE read past EOF at {at}"))?;
    Ok(match n {
        2 => u16::from_le_bytes(slice.try_into().unwrap()) as u64,
        4 => u32::from_le_bytes(slice.try_into().unwrap()) as u64,
        _ => unreachable!("unsupported LE width {n}"),
    })
}

fn parse_pe32_plus(bytes: &[u8]) -> Result<PeLayout, String> {
    if read_le(bytes, 0, 2)? != 0x5A4D {
        return Err("not an MZ executable".into());
    }
    let pe_off = read_le(bytes, 0x3C, 4)? as usize;
    if bytes.get(pe_off..pe_off + 4) != Some(b"PE\0\0") {
        return Err("no PE signature".into());
    }
    let opt_off = pe_off + 24;
    let magic = read_le(bytes, opt_off, 2)?;
    if magic != 0x20B {
        return Err(format!("expected PE32+ (x64), magic {magic:#x}"));
    }
    let num_sections = read_le(bytes, pe_off + 6, 2)? as usize;
    let opt_size = read_le(bytes, pe_off + 20, 2)? as usize;
    let dd_off = opt_off + 112;
    let sec_off = opt_off + opt_size;
    if sec_off + num_sections * 40 > bytes.len() {
        return Err("PE section headers extend past EOF".into());
    }
    Ok(PeLayout {
        pe_off,
        opt_off,
        dd_off,
        num_sections,
        sec_off,
    })
}

fn rva_to_offset(bytes: &[u8], layout: &PeLayout, rva: usize) -> Result<usize, String> {
    for i in 0..layout.num_sections {
        let s = layout.sec_off + i * 40;
        let virt_addr = read_le(bytes, s + 12, 4)? as usize;
        let raw_size = read_le(bytes, s + 16, 4)? as usize;
        let raw_ptr = read_le(bytes, s + 20, 4)? as usize;
        let span = raw_size.max(read_le(bytes, s + 8, 4)? as usize);
        if rva >= virt_addr && rva < virt_addr + span {
            let off = raw_ptr + (rva - virt_addr);
            if off < bytes.len() {
                return Ok(off);
            }
        }
    }
    Err(format!("RVA {rva:#x} not mapped by any section"))
}

/// Walk the PE32+ import directory and return the uppercased imported DLL names.
pub fn imported_dlls(bytes: &[u8]) -> Result<Vec<String>, String> {
    let layout = parse_pe32_plus(bytes)?;
    let import_rva = read_le(bytes, layout.dd_off + 8, 4)? as usize;
    let import_size = read_le(bytes, layout.dd_off + 12, 4)? as usize;
    if import_rva == 0 || import_size == 0 {
        return Ok(vec![]);
    }
    let mut names = Vec::new();
    let mut desc = import_rva;
    // Bound the walk: one descriptor is 20 bytes, names are NUL-terminated.
    for _ in 0..64 {
        let off = rva_to_offset(bytes, &layout, desc)?;
        let name_rva = read_le(bytes, off + 12, 4)? as usize;
        let _original_first_thunk = read_le(bytes, off, 4)? as usize;
        if name_rva == 0 {
            break;
        }
        let name_off = rva_to_offset(bytes, &layout, name_rva)?;
        let end = bytes[name_off..]
            .iter()
            .position(|b| *b == 0)
            .ok_or("unterminated DLL name")?;
        let name = String::from_utf8_bytes_lossy(&bytes[name_off..name_off + end]).to_uppercase();
        names.push(name);
        desc += 20;
    }
    Ok(names)
}

trait Utf8LossyHelper {
    fn from_utf8_bytes_lossy(slice: &[u8]) -> String;
}

impl Utf8LossyHelper for String {
    fn from_utf8_bytes_lossy(slice: &[u8]) -> String {
        String::from_utf8_lossy(slice).into_owned()
    }
}

/// Verify that a PE32+ image imports only the declared Windows OS DLL surface.
pub fn verify_declared_runtime_imports(bytes: &[u8]) -> Result<Vec<String>, String> {
    let imports = imported_dlls(bytes)?;
    if imports.is_empty() {
        return Err("PE image declares no runtime imports".into());
    }
    let unexpected: Vec<String> = imports
        .iter()
        .filter(|name| !DECLARED_OS_IMPORT_PREFIXES.iter().any(|p| name.starts_with(p)))
        .cloned()
        .collect();
    if !unexpected.is_empty() {
        return Err(format!(
            "unexpected imports outside declared OS runtime surface: {unexpected:?} (all: {imports:?})"
        ));
    }
    Ok(imports)
}

/// Normalize a PE32+ image for bounded Gen2/Gen3 determinism checks.
///
/// Zeroes ONLY:
/// - COFF header `TimeDateStamp` (`pe_off + 8..+12`)
/// - Optional header `CheckSum` (`opt_off + 64..+68`)
/// - Debug directory `TimeDateStamp` (`entry + 4..+8`)
/// - CodeView `RSDS` 16-byte GUID and 4-byte Age (`rsds + 4..+24`), leaving
///   the `RSDS` tag and PDB path bytes untouched.
pub fn normalize_pe_for_determinism(bytes: &[u8]) -> Result<NormalizedPe, String> {
    let layout = parse_pe32_plus(bytes)?;
    let mut out = bytes.to_vec();

    // 1. COFF TimeDateStamp.
    let coff_ts = layout.pe_off + 8;
    out.get_mut(coff_ts..coff_ts + 4)
        .ok_or("COFF TimeDateStamp out of bounds")?
        .fill(0);

    // 2. OptionalHeader CheckSum.
    let checksum_off = layout.opt_off + 64;
    out.get_mut(checksum_off..checksum_off + 4)
        .ok_or("OptionalHeader CheckSum out of bounds")?
        .fill(0);

    // 3. DataDirectory[6] = IMAGE_DIRECTORY_ENTRY_DEBUG (8 bytes per dir entry).
    let mut debug_timestamps = 0usize;
    let mut rsds_guids_and_ages = 0usize;
    let num_rvas = read_le(bytes, layout.opt_off + 108, 4)? as usize;
    if num_rvas > 6 {
        let debug_rva = read_le(bytes, layout.dd_off + 6 * 8, 4)? as usize;
        let debug_size = read_le(bytes, layout.dd_off + 6 * 8 + 4, 4)? as usize;
        if debug_rva != 0 && debug_size >= 28 {
            let dir_off = rva_to_offset(bytes, &layout, debug_rva)?;
            let count = (debug_size / 28).min(32);
            for i in 0..count {
                let entry_off = dir_off + i * 28;
                if entry_off + 28 > out.len() {
                    return Err("debug directory entry extends past EOF".into());
                }
                // Debug directory entry TimeDateStamp at +4..+8.
                out[entry_off + 4..entry_off + 8].fill(0);
                debug_timestamps += 1;

                let dbg_type = read_le(bytes, entry_off + 12, 4)? as u32;
                let size_of_data = read_le(bytes, entry_off + 16, 4)? as usize;
                let ptr_to_raw = read_le(bytes, entry_off + 24, 4)? as usize;
                // IMAGE_DEBUG_TYPE_CODEVIEW = 2, RSDS header = "RSDS" (4) + GUID (16) + Age (4) + PDB\0.
                if dbg_type == 2 && ptr_to_raw != 0 && size_of_data >= 24 {
                    if let Some(cv) = out.get_mut(ptr_to_raw..ptr_to_raw + 24) {
                        if &cv[..4] == b"RSDS" {
                            cv[4..24].fill(0);
                            rsds_guids_and_ages += 1;
                        }
                    }
                }
            }
        }
    }

    let normalized_blake3 = blake3::hash(&out);
    Ok(NormalizedPe {
        normalized_bytes: out,
        normalized_blake3,
        fields: NormalizedPeFields {
            coff_timestamp: true,
            optional_checksum: true,
            debug_timestamps,
            rsds_guids_and_ages,
        },
    })
}

/// Find the first byte offset where two normalized PE buffers differ.
pub fn first_diff_offset(a: &[u8], b: &[u8]) -> Option<usize> {
    a.iter()
        .zip(b.iter())
        .position(|(x, y)| x != y)
        .or_else(|| (a.len() != b.len()).then(|| a.len().min(b.len())))
}
