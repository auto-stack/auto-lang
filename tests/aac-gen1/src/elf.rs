//! ELF64 AArch64 inspection, static runtime/import auditing, and
//! bounded-determinism metadata normalization for PLAN-1497 (Spark Linux ARM64).
//!
//! Only explicitly named non-code note metadata payloads (`.note.gnu.build-id`)
//! may be zeroed when comparing Gen2 vs Gen3 native ELF64 images; `.text`,
//! `.rodata`, `.data`, relocation tables, symbol tables, and executable
//! `PT_LOAD` segments remain completely unmasked so any semantic, constant, or
//! instruction difference fails determinism at its exact byte offset.

/// ELF64 header constants for little-endian AArch64.
pub const ELF_MAGIC: &[u8; 4] = b"\x7fELF";
pub const ELFCLASS64: u8 = 2;
pub const ELFDATA2LSB: u8 = 1;
pub const EV_CURRENT: u8 = 1;
pub const ET_EXEC: u16 = 2;
pub const ET_DYN: u16 = 3;
pub const EM_AARCH64: u16 = 183;

/// Program header types.
pub const PT_LOAD: u32 = 1;
pub const PT_DYNAMIC: u32 = 2;
pub const PT_INTERP: u32 = 3;

/// Program header permission flag for executable segments.
pub const PF_X: u32 = 0x1;

/// Section header types and flags.
pub const SHT_SYMTAB: u32 = 2;
pub const SHT_STRTAB: u32 = 3;
pub const SHT_NOTE: u32 = 7;
pub const SHT_NOBITS: u32 = 8;
pub const SHT_DYNSYM: u32 = 11;
pub const SHF_EXECINSTR: u64 = 0x4;

/// ELF dynamic entry tags.
const DT_NULL: u64 = 0;
const DT_NEEDED: u64 = 1;

/// GNU Build-ID note type (`NT_GNU_BUILD_ID`).
const NT_GNU_BUILD_ID: u32 = 3;

/// Rust compiler / RACE semantic fallback symbol markers forbidden in any
/// certified AAC native ELF64 image.
pub const FORBIDDEN_SEMANTIC_SYMBOL_SUBSTRINGS: &[&str] = &[
    "ace_core",
    "ace_semantics",
    "ace_syntax_runtime",
    "ace_source_query",
    "ace_lowering",
];

/// Declared Linux AArch64 dynamic loader and OS libc surface permitted ONLY for
/// Gen0-bootstrapped host `Gen1` compiler binaries produced by `rustc`
/// (`prepare-gen1 --mode release`). Self-compiled `Gen2` and `Gen3` images and
/// all Boot images must satisfy strict zero-`PT_INTERP`, zero-`PT_DYNAMIC`
/// static ELF64 auditing via [`verify_declared_elf_runtime`].
pub const DECLARED_LINUX_OS_INTERP: &str = "/lib/ld-linux-aarch64.so.1";
pub const DECLARED_LINUX_OS_NEEDED_PREFIXES: &[&str] = &[
    "libc.so.",
    "libgcc_s.so.",
    "libm.so.",
    "libdl.so.",
    "libpthread.so.",
    "librt.so.",
    "ld-linux-aarch64.so.",
];

/// Audit summary of a validated ELF64 AArch64 runtime surface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElfRuntimeAudit {
    pub e_type: u16,
    pub e_machine: u16,
    pub load_segments: usize,
    pub has_interp: bool,
    pub has_dynamic: bool,
    pub interpreter: Option<String>,
    pub needed_libs: Vec<String>,
    pub symbol_count: usize,
}

/// Metadata fields normalized during bounded ELF64 determinism comparison.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedElfFields {
    pub build_id_sections: usize,
    pub build_id_ranges: Vec<(usize, usize)>,
}

/// Result of bounded metadata normalization over an ELF64 AArch64 image.
#[derive(Debug, Clone)]
pub struct NormalizedElf {
    pub normalized_bytes: Vec<u8>,
    pub normalized_blake3: blake3::Hash,
    pub fields: NormalizedElfFields,
}

#[derive(Debug, Clone, Copy)]
struct ProgramHeader {
    p_type: u32,
    p_flags: u32,
    p_offset: usize,
    p_filesz: usize,
}

#[derive(Debug, Clone, Copy)]
struct SectionHeader {
    sh_name: usize,
    sh_type: u32,
    sh_flags: u64,
    sh_offset: usize,
    sh_size: usize,
    sh_link: usize,
    sh_entsize: usize,
}

struct Elf64Layout {
    e_type: u16,
    e_machine: u16,
    e_shstrndx: usize,
    program_headers: Vec<ProgramHeader>,
    section_headers: Vec<SectionHeader>,
}

fn read_u16(bytes: &[u8], at: usize) -> Result<u16, String> {
    let slice = bytes
        .get(at..at + 2)
        .ok_or_else(|| format!("ELF64 read u16 past EOF at {at:#x}"))?;
    Ok(u16::from_le_bytes(slice.try_into().unwrap()))
}

fn read_u32(bytes: &[u8], at: usize) -> Result<u32, String> {
    let slice = bytes
        .get(at..at + 4)
        .ok_or_else(|| format!("ELF64 read u32 past EOF at {at:#x}"))?;
    Ok(u32::from_le_bytes(slice.try_into().unwrap()))
}

fn read_u64(bytes: &[u8], at: usize) -> Result<u64, String> {
    let slice = bytes
        .get(at..at + 8)
        .ok_or_else(|| format!("ELF64 read u64 past EOF at {at:#x}"))?;
    Ok(u64::from_le_bytes(slice.try_into().unwrap()))
}

fn read_cstr(table: &[u8], offset: usize) -> Option<String> {
    let tail = table.get(offset..)?;
    let end = tail.iter().position(|b| *b == 0)?;
    Some(String::from_utf8_lossy(&tail[..end]).into_owned())
}

fn parse_elf64_aarch64(bytes: &[u8]) -> Result<Elf64Layout, String> {
    if bytes.len() < 64 {
        return Err(format!(
            "truncated ELF64 header ({} bytes < 64)",
            bytes.len()
        ));
    }
    if &bytes[0..4] != ELF_MAGIC {
        return Err("not an ELF executable (missing \\x7fELF magic)".into());
    }
    if bytes[4] != ELFCLASS64 {
        return Err(format!(
            "expected ELF64 (EI_CLASS=2), found EI_CLASS={}",
            bytes[4]
        ));
    }
    if bytes[5] != ELFDATA2LSB {
        return Err(format!(
            "expected little-endian ELF (EI_DATA=1), found EI_DATA={}",
            bytes[5]
        ));
    }
    if bytes[6] != EV_CURRENT {
        return Err(format!(
            "unexpected ELF ident version {} (expected 1)",
            bytes[6]
        ));
    }
    let e_type = read_u16(bytes, 16)?;
    if e_type != ET_EXEC && e_type != ET_DYN {
        return Err(format!(
            "expected ELF executable type ET_EXEC (2) or ET_DYN (3), found {e_type}"
        ));
    }
    let e_machine = read_u16(bytes, 18)?;
    if e_machine != EM_AARCH64 {
        return Err(format!(
            "expected AArch64 (e_machine={EM_AARCH64}), found e_machine={e_machine}"
        ));
    }
    let e_version = read_u32(bytes, 20)?;
    if e_version != 1 {
        return Err(format!("unexpected ELF header version {e_version}"));
    }
    let e_phoff = usize::try_from(read_u64(bytes, 32)?).map_err(|_| "e_phoff overflow")?;
    let e_shoff = usize::try_from(read_u64(bytes, 40)?).map_err(|_| "e_shoff overflow")?;
    let e_ehsize = read_u16(bytes, 52)? as usize;
    if e_ehsize < 64 || e_ehsize > bytes.len() {
        return Err(format!("invalid ELF64 header size {e_ehsize}"));
    }
    let e_phentsize = read_u16(bytes, 54)? as usize;
    let e_phnum = read_u16(bytes, 56)? as usize;
    let e_shentsize = read_u16(bytes, 58)? as usize;
    let e_shnum = read_u16(bytes, 60)? as usize;
    let e_shstrndx = read_u16(bytes, 62)? as usize;

    if e_phnum == 0 {
        return Err("ELF64 image has no program headers".into());
    }
    if e_phentsize < 56 {
        return Err(format!(
            "invalid ELF64 program header entry size {e_phentsize}"
        ));
    }
    let ph_end = e_phoff
        .checked_add(
            e_phentsize
                .checked_mul(e_phnum)
                .ok_or("program header table size overflow")?,
        )
        .ok_or("program header table end overflow")?;
    if e_phoff < 64 || ph_end > bytes.len() {
        return Err("ELF64 program header table extends past EOF".into());
    }

    let mut program_headers = Vec::with_capacity(e_phnum);
    let mut non_empty_load = 0usize;
    for i in 0..e_phnum {
        let off = e_phoff + i * e_phentsize;
        let p_type = read_u32(bytes, off)?;
        let p_flags = read_u32(bytes, off + 4)?;
        let p_offset =
            usize::try_from(read_u64(bytes, off + 8)?).map_err(|_| "p_offset overflow")?;
        let p_filesz =
            usize::try_from(read_u64(bytes, off + 32)?).map_err(|_| "p_filesz overflow")?;
        if p_type == PT_LOAD {
            let seg_end = p_offset
                .checked_add(p_filesz)
                .ok_or("PT_LOAD segment range overflow")?;
            if seg_end > bytes.len() {
                return Err(format!("PT_LOAD segment #{i} extends past EOF"));
            }
            if p_filesz > 0 {
                non_empty_load += 1;
            }
        }
        program_headers.push(ProgramHeader {
            p_type,
            p_flags,
            p_offset,
            p_filesz,
        });
    }
    if non_empty_load == 0 {
        return Err("ELF64 image has no non-empty PT_LOAD segment".into());
    }

    let mut section_headers = Vec::with_capacity(e_shnum);
    if e_shnum > 0 {
        if e_shentsize < 64 {
            return Err(format!(
                "invalid ELF64 section header entry size {e_shentsize}"
            ));
        }
        let sh_end = e_shoff
            .checked_add(
                e_shentsize
                    .checked_mul(e_shnum)
                    .ok_or("section header table size overflow")?,
            )
            .ok_or("section header table end overflow")?;
        if e_shoff == 0 || sh_end > bytes.len() {
            return Err("ELF64 section header table extends past EOF".into());
        }
        for i in 0..e_shnum {
            let off = e_shoff + i * e_shentsize;
            let sh_name = read_u32(bytes, off)? as usize;
            let sh_type = read_u32(bytes, off + 4)?;
            let sh_flags = read_u64(bytes, off + 8)?;
            let sh_offset =
                usize::try_from(read_u64(bytes, off + 24)?).map_err(|_| "sh_offset overflow")?;
            let sh_size =
                usize::try_from(read_u64(bytes, off + 32)?).map_err(|_| "sh_size overflow")?;
            let sh_link = read_u32(bytes, off + 40)? as usize;
            let sh_entsize =
                usize::try_from(read_u64(bytes, off + 56)?).map_err(|_| "sh_entsize overflow")?;
            if sh_type != SHT_NOBITS {
                let sec_end = sh_offset
                    .checked_add(sh_size)
                    .ok_or("section byte range overflow")?;
                if sec_end > bytes.len() {
                    return Err(format!("ELF64 section #{i} extends past EOF"));
                }
            }
            section_headers.push(SectionHeader {
                sh_name,
                sh_type,
                sh_flags,
                sh_offset,
                sh_size,
                sh_link,
                sh_entsize,
            });
        }
    }

    Ok(Elf64Layout {
        e_type,
        e_machine,
        e_shstrndx,
        program_headers,
        section_headers,
    })
}

fn section_bytes<'a>(bytes: &'a [u8], sh: &SectionHeader) -> Result<&'a [u8], String> {
    let end = sh
        .sh_offset
        .checked_add(sh.sh_size)
        .ok_or("section range overflow")?;
    bytes
        .get(sh.sh_offset..end)
        .ok_or_else(|| "section range out of bounds".into())
}

fn scan_forbidden_symbols(bytes: &[u8], layout: &Elf64Layout) -> Result<usize, String> {
    let mut symbol_count = 0usize;
    for sh in &layout.section_headers {
        if sh.sh_type != SHT_SYMTAB && sh.sh_type != SHT_DYNSYM {
            continue;
        }
        if sh.sh_entsize < 24 || sh.sh_size % sh.sh_entsize != 0 {
            return Err(format!(
                "malformed ELF64 symbol table (entsize={}, size={})",
                sh.sh_entsize, sh.sh_size
            ));
        }
        let strtab = layout
            .section_headers
            .get(sh.sh_link)
            .filter(|st| st.sh_type == SHT_STRTAB)
            .map(|st| section_bytes(bytes, st))
            .transpose()?
            .unwrap_or(&[]);
        let symtab = section_bytes(bytes, sh)?;
        for off in (0..symtab.len()).step_by(sh.sh_entsize) {
            let st_name = u32::from_le_bytes(symtab[off..off + 4].try_into().unwrap()) as usize;
            symbol_count += 1;
            if st_name == 0 {
                continue;
            }
            if let Some(name) = read_cstr(strtab, st_name) {
                for forbidden in FORBIDDEN_SEMANTIC_SYMBOL_SUBSTRINGS {
                    if name.contains(forbidden) {
                        return Err(format!(
                            "forbidden Rust/RACE semantic fallback symbol `{name}` (matched `{forbidden}`)"
                        ));
                    }
                }
            }
        }
    }
    Ok(symbol_count)
}

fn extract_interpreter(bytes: &[u8], ph: &ProgramHeader) -> Result<String, String> {
    let end = ph
        .p_offset
        .checked_add(ph.p_filesz)
        .ok_or("PT_INTERP range overflow")?;
    let slice = bytes
        .get(ph.p_offset..end)
        .ok_or("PT_INTERP extends past EOF")?;
    let nul = slice.iter().position(|b| *b == 0).unwrap_or(slice.len());
    Ok(String::from_utf8_lossy(&slice[..nul]).into_owned())
}

fn extract_dt_needed(
    bytes: &[u8],
    layout: &Elf64Layout,
    dyn_ph: &ProgramHeader,
) -> Result<Vec<String>, String> {
    let end = dyn_ph
        .p_offset
        .checked_add(dyn_ph.p_filesz)
        .ok_or("PT_DYNAMIC range overflow")?;
    let dyn_bytes = bytes
        .get(dyn_ph.p_offset..end)
        .ok_or("PT_DYNAMIC extends past EOF")?;
    // Resolve .dynstr via SHT_DYNSYM -> sh_link or section named ".dynstr".
    let shstrtab = layout
        .section_headers
        .get(layout.e_shstrndx)
        .filter(|st| st.sh_type == SHT_STRTAB)
        .map(|st| section_bytes(bytes, st))
        .transpose()?
        .unwrap_or(&[]);
    let dynstr = layout
        .section_headers
        .iter()
        .find(|sh| sh.sh_type == SHT_DYNSYM)
        .and_then(|sh| layout.section_headers.get(sh.sh_link))
        .filter(|st| st.sh_type == SHT_STRTAB)
        .or_else(|| {
            layout.section_headers.iter().find(|sh| {
                sh.sh_type == SHT_STRTAB
                    && read_cstr(shstrtab, sh.sh_name).as_deref() == Some(".dynstr")
            })
        })
        .map(|st| section_bytes(bytes, st))
        .transpose()?
        .ok_or("PT_DYNAMIC present without readable .dynstr section")?;

    let mut needed = Vec::new();
    for off in (0..dyn_bytes.len()).step_by(16) {
        if off + 16 > dyn_bytes.len() {
            break;
        }
        let d_tag = u64::from_le_bytes(dyn_bytes[off..off + 8].try_into().unwrap());
        let d_val = u64::from_le_bytes(dyn_bytes[off + 8..off + 16].try_into().unwrap());
        if d_tag == DT_NULL {
            break;
        }
        if d_tag == DT_NEEDED {
            let name_off = usize::try_from(d_val).map_err(|_| "DT_NEEDED offset overflow")?;
            let lib = read_cstr(dynstr, name_off)
                .ok_or_else(|| format!("DT_NEEDED string offset {name_off:#x} out of .dynstr"))?;
            needed.push(lib);
        }
    }
    Ok(needed)
}

/// Strictly audit a static ELF64 little-endian AArch64 executable:
/// - Rejects non-ELF64 / wrong endian / wrong `e_machine` (`EM_AARCH64` required)
/// - Rejects ANY `PT_INTERP` or `PT_DYNAMIC` program header (zero dynamic dependencies)
/// - Scans `.symtab`/`.dynsym` and rejects any forbidden Rust compiler / RACE
///   semantic fallback symbols (`ace_core`, `ace_semantics`, `ace_syntax_runtime`, ...).
pub fn verify_declared_elf_runtime(bytes: &[u8]) -> Result<ElfRuntimeAudit, String> {
    let layout = parse_elf64_aarch64(bytes)?;
    let mut load_segments = 0usize;
    for ph in &layout.program_headers {
        match ph.p_type {
            PT_LOAD => load_segments += 1,
            PT_INTERP => {
                let interp = extract_interpreter(bytes, ph).unwrap_or_else(|_| "<invalid>".into());
                return Err(format!(
                    "PT_INTERP `{interp}` present — strict static zero-dynamic-dependency ELF64 AArch64 required"
                ));
            }
            PT_DYNAMIC => {
                return Err(
                    "PT_DYNAMIC present — strict static zero-dynamic-dependency ELF64 AArch64 required"
                        .into(),
                );
            }
            _ => {}
        }
    }
    let symbol_count = scan_forbidden_symbols(bytes, &layout)?;
    Ok(ElfRuntimeAudit {
        e_type: layout.e_type,
        e_machine: layout.e_machine,
        load_segments,
        has_interp: false,
        has_dynamic: false,
        interpreter: None,
        needed_libs: Vec::new(),
        symbol_count,
    })
}

/// Alias matching PLAN-1497 §5 naming (`verify_static_aarch64_elf`).
pub fn verify_static_aarch64_elf(bytes: &[u8]) -> Result<ElfRuntimeAudit, String> {
    verify_declared_elf_runtime(bytes)
}

/// Audit a Gen0-bootstrapped host `Gen1` compiler ELF64 AArch64 image.
///
/// If the image is fully static (zero `PT_INTERP` / `PT_DYNAMIC`), it passes
/// through [`verify_declared_elf_runtime`]. If it is dynamically linked by
/// host `rustc` (`prepare-gen1 --mode release`), it MUST declare only the
/// standard Linux AArch64 loader (`/lib/ld-linux-aarch64.so.1`) and OS C
/// runtime libraries (`libc.so.*`, `libgcc_s.so.*`, `libm.so.*`, ...), and
/// contain zero forbidden Rust compiler / RACE semantic fallback symbols.
pub fn verify_declared_gen0_host_elf_runtime(bytes: &[u8]) -> Result<ElfRuntimeAudit, String> {
    let layout = parse_elf64_aarch64(bytes)?;
    let mut load_segments = 0usize;
    let mut interp_ph: Option<ProgramHeader> = None;
    let mut dynamic_ph: Option<ProgramHeader> = None;
    for ph in &layout.program_headers {
        match ph.p_type {
            PT_LOAD => load_segments += 1,
            PT_INTERP => interp_ph = Some(*ph),
            PT_DYNAMIC => dynamic_ph = Some(*ph),
            _ => {}
        }
    }
    if interp_ph.is_none() && dynamic_ph.is_none() {
        return verify_declared_elf_runtime(bytes);
    }
    let interpreter = match interp_ph {
        Some(ph) => {
            let interp = extract_interpreter(bytes, &ph)?;
            if interp != DECLARED_LINUX_OS_INTERP {
                return Err(format!(
                    "unexpected PT_INTERP `{interp}` (expected `{DECLARED_LINUX_OS_INTERP}`)"
                ));
            }
            Some(interp)
        }
        None => None,
    };
    let needed_libs = match dynamic_ph {
        Some(ph) => {
            let needed = extract_dt_needed(bytes, &layout, &ph)?;
            let unexpected: Vec<&String> = needed
                .iter()
                .filter(|lib| {
                    !DECLARED_LINUX_OS_NEEDED_PREFIXES
                        .iter()
                        .any(|prefix| lib.starts_with(prefix))
                })
                .collect();
            if !unexpected.is_empty() {
                return Err(format!(
                    "unexpected DT_NEEDED libraries outside declared Linux OS runtime surface: {unexpected:?} (all: {needed:?})"
                ));
            }
            needed
        }
        None => Vec::new(),
    };
    let symbol_count = scan_forbidden_symbols(bytes, &layout)?;
    Ok(ElfRuntimeAudit {
        e_type: layout.e_type,
        e_machine: layout.e_machine,
        load_segments,
        has_interp: interp_ph.is_some(),
        has_dynamic: dynamic_ph.is_some(),
        interpreter,
        needed_libs,
        symbol_count,
    })
}

fn align_up_4(n: usize) -> Result<usize, String> {
    n.checked_add(3)
        .map(|v| v & !3)
        .ok_or_else(|| "note alignment overflow".into())
}

/// Normalize an ELF64 AArch64 image for bounded Gen2/Gen3 determinism checks.
///
/// Zeroes ONLY the descriptor payload of explicitly named non-executable
/// `.note.gnu.build-id` (`SHT_NOTE`, `GNU`, `NT_GNU_BUILD_ID = 3`) sections if
/// present, verifying that the masked range does not overlap any executable
/// `PT_LOAD` segment. NEVER touches `.text`, `.rodata`, `.data`, `.rela.*`,
/// `.symtab`, `.strtab`, or executable segments.
pub fn normalize_elf_for_determinism(bytes: &[u8]) -> Result<NormalizedElf, String> {
    let layout = parse_elf64_aarch64(bytes)?;
    let mut out = bytes.to_vec();
    let mut build_id_sections = 0usize;
    let mut build_id_ranges = Vec::new();

    if !layout.section_headers.is_empty() && layout.e_shstrndx < layout.section_headers.len() {
        let shstrtab_hdr = &layout.section_headers[layout.e_shstrndx];
        if shstrtab_hdr.sh_type == SHT_STRTAB {
            let shstrtab = section_bytes(bytes, shstrtab_hdr)?;
            for sh in &layout.section_headers {
                if sh.sh_type != SHT_NOTE || (sh.sh_flags & SHF_EXECINSTR) != 0 {
                    continue;
                }
                if read_cstr(shstrtab, sh.sh_name).as_deref() != Some(".note.gnu.build-id") {
                    continue;
                }
                let sec_start = sh.sh_offset;
                let sec_end = sec_start
                    .checked_add(sh.sh_size)
                    .ok_or("build-id section end overflow")?;
                // Never touch any range overlapping an executable PT_LOAD segment.
                for ph in &layout.program_headers {
                    if ph.p_type == PT_LOAD && (ph.p_flags & PF_X) != 0 {
                        let seg_start = ph.p_offset;
                        let seg_end = seg_start.saturating_add(ph.p_filesz);
                        if sec_start < seg_end && seg_start < sec_end {
                            return Err(
                                ".note.gnu.build-id overlaps an executable PT_LOAD segment; refusing to mask"
                                    .into(),
                            );
                        }
                    }
                }
                // Parse standard ELF64 GNU build-id note: namesz(4) + descsz(4) + type(4) + name + desc.
                if sh.sh_size < 12 {
                    return Err("truncated .note.gnu.build-id header".into());
                }
                let namesz = read_u32(bytes, sec_start)? as usize;
                let descsz = read_u32(bytes, sec_start + 4)? as usize;
                let n_type = read_u32(bytes, sec_start + 8)?;
                if n_type != NT_GNU_BUILD_ID {
                    return Err(format!(
                        ".note.gnu.build-id has unexpected note type {n_type} (expected {NT_GNU_BUILD_ID})"
                    ));
                }
                let name_start = sec_start + 12;
                let name_end = name_start
                    .checked_add(namesz)
                    .ok_or("build-id name overflow")?;
                let desc_start = sec_start + 12 + align_up_4(namesz)?;
                let desc_end = desc_start
                    .checked_add(descsz)
                    .ok_or("build-id desc overflow")?;
                if name_end > sec_end || desc_end > sec_end {
                    return Err(".note.gnu.build-id note extends past section".into());
                }
                if bytes.get(name_start..name_end) != Some(b"GNU\0") {
                    return Err(".note.gnu.build-id note name is not GNU\\0".into());
                }
                out[desc_start..desc_end].fill(0);
                build_id_sections += 1;
                build_id_ranges.push((desc_start, desc_end));
            }
        }
    }

    let normalized_blake3 = blake3::hash(&out);
    Ok(NormalizedElf {
        normalized_bytes: out,
        normalized_blake3,
        fields: NormalizedElfFields {
            build_id_sections,
            build_id_ranges,
        },
    })
}

/// Find the first byte offset where two ELF buffers differ.
pub fn first_diff_offset(a: &[u8], b: &[u8]) -> Option<usize> {
    a.iter()
        .zip(b.iter())
        .position(|(x, y)| x != y)
        .or_else(|| (a.len() != b.len()).then(|| a.len().min(b.len())))
}

#[cfg(test)]
pub(crate) mod test_support {
    use super::*;

    /// Build a synthetic ELF64 little-endian AArch64 executable image for unit
    /// tests (pure in-memory, zero external tools).
    ///
    /// Layout:
    /// - ELF64 header at `0x000..0x040`
    /// - Program headers at `0x040` (`PT_LOAD` for `.text`, `PT_LOAD` for `.rodata`/notes, plus optional `PT_INTERP` / `PT_DYNAMIC`)
    /// - `.text` payload at `0x200` (non-executable data lives in the second `PT_LOAD` at `0x300`)
    /// - `.rodata` payload at `0x300`
    /// - optional `.note.gnu.build-id` at `0x340`
    /// - optional `.symtab` + `.strtab` + `.shstrtab` + section headers after `0x380`
    #[derive(Clone)]
    pub struct SyntheticElfSpec<'a> {
        pub e_machine: u16,
        pub e_type: u16,
        pub text_bytes: &'a [u8],
        pub rodata_bytes: &'a [u8],
        pub build_id: Option<&'a [u8]>,
        pub interp: Option<&'a str>,
        pub needed_libs: &'a [&'a str],
        pub symbols: &'a [&'a str],
    }

    impl<'a> Default for SyntheticElfSpec<'a> {
        fn default() -> Self {
            Self {
                e_machine: EM_AARCH64,
                e_type: ET_EXEC,
                text_bytes: &[0xc0, 0x03, 0x5f, 0xd6], // aarch64 `ret`
                rodata_bytes: &[0x42, 0x00, 0x00, 0x00],
                build_id: None,
                interp: None,
                needed_libs: &[],
                symbols: &["_start", "ac_start"],
            }
        }
    }

    pub fn build_synthetic_elf64(spec: &SyntheticElfSpec<'_>) -> Vec<u8> {
        let mut buf = vec![0u8; 0x380];

        // Program headers: 2 PT_LOAD + optional PT_INTERP + optional PT_DYNAMIC.
        let mut ph_entries: Vec<(u32, u32, u64, u64, u64, u64, u64)> = Vec::new();
        // Segment 0: RX PT_LOAD covering .text at file 0x200..0x240.
        let text_off = 0x200usize;
        let text_len = spec.text_bytes.len().min(0x40);
        buf[text_off..text_off + text_len].copy_from_slice(&spec.text_bytes[..text_len]);
        ph_entries.push((
            PT_LOAD,
            PF_X | 0x4,
            text_off as u64,
            0x400200,
            0x400200,
            0x40,
            0x40,
        ));

        // Segment 1: R PT_LOAD covering .rodata at 0x300..0x340 and optional build-id at 0x340..0x380.
        let rodata_off = 0x300usize;
        let rodata_len = spec.rodata_bytes.len().min(0x40);
        buf[rodata_off..rodata_off + rodata_len].copy_from_slice(&spec.rodata_bytes[..rodata_len]);
        ph_entries.push((
            PT_LOAD,
            0x4,
            rodata_off as u64,
            0x410300,
            0x410300,
            0x80,
            0x80,
        ));

        // Optional build-id note at 0x340.
        let build_id_off = 0x340usize;
        let mut build_id_size = 0usize;
        if let Some(id) = spec.build_id {
            let namesz = 4u32;
            let descsz = id.len() as u32;
            buf[build_id_off..build_id_off + 4].copy_from_slice(&namesz.to_le_bytes());
            buf[build_id_off + 4..build_id_off + 8].copy_from_slice(&descsz.to_le_bytes());
            buf[build_id_off + 8..build_id_off + 12]
                .copy_from_slice(&NT_GNU_BUILD_ID.to_le_bytes());
            buf[build_id_off + 12..build_id_off + 16].copy_from_slice(b"GNU\0");
            buf[build_id_off + 16..build_id_off + 16 + id.len()].copy_from_slice(id);
            build_id_size = 16 + id.len();
        }

        // Optional PT_INTERP payload appended after 0x380.
        if let Some(interp) = spec.interp {
            let off = buf.len();
            buf.extend_from_slice(interp.as_bytes());
            buf.push(0);
            let len = interp.len() + 1;
            ph_entries.push((
                PT_INTERP, 0x4, off as u64, 0x420000, 0x420000, len as u64, len as u64,
            ));
        }

        // Optional .dynstr + PT_DYNAMIC payload.
        let mut dynstr_loc: Option<(usize, usize)> = None;
        if !spec.needed_libs.is_empty() {
            let dynstr_off = buf.len();
            let mut dynstr = vec![0u8];
            let mut name_offsets = Vec::new();
            for lib in spec.needed_libs {
                name_offsets.push(dynstr.len() as u64);
                dynstr.extend_from_slice(lib.as_bytes());
                dynstr.push(0);
            }
            buf.extend_from_slice(&dynstr);
            dynstr_loc = Some((dynstr_off, dynstr.len()));

            while buf.len() % 8 != 0 {
                buf.push(0);
            }
            let dyn_off = buf.len();
            for name_off in name_offsets {
                buf.extend_from_slice(&DT_NEEDED.to_le_bytes());
                buf.extend_from_slice(&name_off.to_le_bytes());
            }
            buf.extend_from_slice(&DT_NULL.to_le_bytes());
            buf.extend_from_slice(&0u64.to_le_bytes());
            let dyn_len = buf.len() - dyn_off;
            ph_entries.push((
                PT_DYNAMIC,
                0x6,
                dyn_off as u64,
                0x430000,
                0x430000,
                dyn_len as u64,
                dyn_len as u64,
            ));
        }

        // Build .strtab and .symtab.
        let strtab_off = buf.len();
        let mut strtab = vec![0u8];
        let mut sym_name_offs = Vec::new();
        for sym in spec.symbols {
            sym_name_offs.push(strtab.len() as u32);
            strtab.extend_from_slice(sym.as_bytes());
            strtab.push(0);
        }
        buf.extend_from_slice(&strtab);
        let strtab_len = strtab.len();

        while buf.len() % 8 != 0 {
            buf.push(0);
        }
        let symtab_off = buf.len();
        // Null symbol #0 (24 bytes) + one symbol per name.
        buf.extend_from_slice(&[0u8; 24]);
        for name_off in sym_name_offs {
            let mut entry = [0u8; 24];
            entry[0..4].copy_from_slice(&name_off.to_le_bytes());
            entry[4] = 0x12; // STB_GLOBAL | STT_FUNC
            entry[6..8].copy_from_slice(&1u16.to_le_bytes()); // section 1 (.text)
            buf.extend_from_slice(&entry);
        }
        let symtab_len = buf.len() - symtab_off;

        // Build .shstrtab.
        let shstrtab_off = buf.len();
        let mut shstrtab = vec![0u8];
        let mut add_shname = |name: &str| -> u32 {
            let off = shstrtab.len() as u32;
            shstrtab.extend_from_slice(name.as_bytes());
            shstrtab.push(0);
            off
        };
        let n_text = add_shname(".text");
        let n_rodata = add_shname(".rodata");
        let n_build_id = add_shname(".note.gnu.build-id");
        let n_strtab = add_shname(".strtab");
        let n_symtab = add_shname(".symtab");
        let n_dynstr = add_shname(".dynstr");
        let n_shstrtab = add_shname(".shstrtab");
        buf.extend_from_slice(&shstrtab);
        let shstrtab_len = shstrtab.len();

        while buf.len() % 8 != 0 {
            buf.push(0);
        }
        let shoff = buf.len();

        // Helper to emit a 64-byte Elf64_Shdr.
        let mut sections: Vec<[u8; 64]> = Vec::new();
        let make_shdr = |name: u32,
                         ty: u32,
                         flags: u64,
                         off: usize,
                         size: usize,
                         link: u32,
                         entsize: u64|
         -> [u8; 64] {
            let mut s = [0u8; 64];
            s[0..4].copy_from_slice(&name.to_le_bytes());
            s[4..8].copy_from_slice(&ty.to_le_bytes());
            s[8..16].copy_from_slice(&flags.to_le_bytes());
            s[24..32].copy_from_slice(&(off as u64).to_le_bytes());
            s[32..40].copy_from_slice(&(size as u64).to_le_bytes());
            s[40..44].copy_from_slice(&link.to_le_bytes());
            s[56..64].copy_from_slice(&entsize.to_le_bytes());
            s
        };
        // 0: SHT_NULL
        sections.push([0u8; 64]);
        // 1: .text
        sections.push(make_shdr(
            n_text,
            1,
            SHF_EXECINSTR | 0x2,
            text_off,
            0x40,
            0,
            0,
        ));
        // 2: .rodata
        sections.push(make_shdr(n_rodata, 1, 0x2, rodata_off, 0x40, 0, 0));
        // 3: optional .note.gnu.build-id
        if build_id_size > 0 {
            sections.push(make_shdr(
                n_build_id,
                SHT_NOTE,
                0x2,
                build_id_off,
                build_id_size,
                0,
                0,
            ));
        }
        // strtab + symtab
        let strtab_idx = sections.len() as u32;
        sections.push(make_shdr(
            n_strtab, SHT_STRTAB, 0, strtab_off, strtab_len, 0, 0,
        ));
        sections.push(make_shdr(
            n_symtab, SHT_SYMTAB, 0, symtab_off, symtab_len, strtab_idx, 24,
        ));
        if let Some((doff, dlen)) = dynstr_loc {
            sections.push(make_shdr(n_dynstr, SHT_STRTAB, 0x2, doff, dlen, 0, 0));
        }
        let shstrtab_idx = sections.len() as u16;
        sections.push(make_shdr(
            n_shstrtab,
            SHT_STRTAB,
            0,
            shstrtab_off,
            shstrtab_len,
            0,
            0,
        ));
        for s in &sections {
            buf.extend_from_slice(s);
        }

        // Write program headers at 0x40 (max 5 fit cleanly before 0x200: 5 * 56 = 280 < 448).
        assert!(64 + ph_entries.len() * 56 <= text_off);
        for (idx, (p_type, p_flags, p_offset, p_vaddr, p_paddr, p_filesz, p_memsz)) in
            ph_entries.iter().enumerate()
        {
            let off = 64 + idx * 56;
            buf[off..off + 4].copy_from_slice(&p_type.to_le_bytes());
            buf[off + 4..off + 8].copy_from_slice(&p_flags.to_le_bytes());
            buf[off + 8..off + 16].copy_from_slice(&p_offset.to_le_bytes());
            buf[off + 16..off + 24].copy_from_slice(&p_vaddr.to_le_bytes());
            buf[off + 24..off + 32].copy_from_slice(&p_paddr.to_le_bytes());
            buf[off + 32..off + 40].copy_from_slice(&p_filesz.to_le_bytes());
            buf[off + 40..off + 48].copy_from_slice(&p_memsz.to_le_bytes());
            buf[off + 48..off + 56].copy_from_slice(&0x10000u64.to_le_bytes());
        }

        // Write ELF64 header at 0x00..0x40.
        buf[0..4].copy_from_slice(ELF_MAGIC);
        buf[4] = ELFCLASS64;
        buf[5] = ELFDATA2LSB;
        buf[6] = EV_CURRENT;
        buf[16..18].copy_from_slice(&spec.e_type.to_le_bytes());
        buf[18..20].copy_from_slice(&spec.e_machine.to_le_bytes());
        buf[20..24].copy_from_slice(&1u32.to_le_bytes());
        buf[24..32].copy_from_slice(&0x400200u64.to_le_bytes()); // e_entry
        buf[32..40].copy_from_slice(&64u64.to_le_bytes()); // e_phoff
        buf[40..48].copy_from_slice(&(shoff as u64).to_le_bytes()); // e_shoff
        buf[52..54].copy_from_slice(&64u16.to_le_bytes()); // e_ehsize
        buf[54..56].copy_from_slice(&56u16.to_le_bytes()); // e_phentsize
        buf[56..58].copy_from_slice(&(ph_entries.len() as u16).to_le_bytes());
        buf[58..60].copy_from_slice(&64u16.to_le_bytes()); // e_shentsize
        buf[60..62].copy_from_slice(&(sections.len() as u16).to_le_bytes());
        buf[62..64].copy_from_slice(&shstrtab_idx.to_le_bytes());

        buf
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::{build_synthetic_elf64, SyntheticElfSpec};
    use super::*;

    #[test]
    fn valid_static_aarch64_elf_passes_audit_and_determinism() {
        let elf = build_synthetic_elf64(&SyntheticElfSpec::default());
        let audit = verify_declared_elf_runtime(&elf).expect("valid static ELF64 AArch64 passes");
        assert_eq!(audit.e_type, ET_EXEC);
        assert_eq!(audit.e_machine, EM_AARCH64);
        assert_eq!(audit.load_segments, 2);
        assert!(!audit.has_interp);
        assert!(!audit.has_dynamic);
        assert!(audit.needed_libs.is_empty());
        assert_eq!(audit.symbol_count, 3); // null + _start + ac_start

        let norm = normalize_elf_for_determinism(&elf).expect("normalize static ELF64");
        assert_eq!(norm.fields.build_id_sections, 0);
        assert_eq!(norm.normalized_bytes, elf);
        assert_eq!(first_diff_offset(&norm.normalized_bytes, &elf), None);
    }

    #[test]
    fn wrong_machine_class_or_endian_rejected() {
        // EM_X86_64 = 62
        let x86 = build_synthetic_elf64(&SyntheticElfSpec {
            e_machine: 62,
            ..Default::default()
        });
        let err = verify_declared_elf_runtime(&x86).unwrap_err();
        assert!(err.contains("e_machine=62"), "{err}");

        // Wrong class (ELFCLASS32 = 1)
        let mut elf32 = build_synthetic_elf64(&SyntheticElfSpec::default());
        elf32[4] = 1;
        let err = verify_declared_elf_runtime(&elf32).unwrap_err();
        assert!(err.contains("EI_CLASS=1"), "{err}");

        // Wrong endian (ELFDATA2MSB = 2)
        let mut be = build_synthetic_elf64(&SyntheticElfSpec::default());
        be[5] = 2;
        let err = verify_declared_elf_runtime(&be).unwrap_err();
        assert!(err.contains("EI_DATA=2"), "{err}");

        // Non-ELF (PE MZ header)
        let pe = b"MZ\x90\x00".repeat(20);
        let err = verify_declared_elf_runtime(&pe).unwrap_err();
        assert!(err.contains("not an ELF"), "{err}");
    }

    #[test]
    fn pt_interp_injected_rejected() {
        let elf = build_synthetic_elf64(&SyntheticElfSpec {
            interp: Some("/lib/ld-linux-aarch64.so.1"),
            ..Default::default()
        });
        let err = verify_declared_elf_runtime(&elf).unwrap_err();
        assert!(err.contains("PT_INTERP"), "{err}");
        assert!(err.contains("/lib/ld-linux-aarch64.so.1"), "{err}");
    }

    #[test]
    fn pt_dynamic_injected_rejected() {
        let elf = build_synthetic_elf64(&SyntheticElfSpec {
            needed_libs: &["libc.so.6"],
            ..Default::default()
        });
        let err = verify_declared_elf_runtime(&elf).unwrap_err();
        assert!(err.contains("PT_DYNAMIC"), "{err}");
    }

    #[test]
    fn forbidden_rust_semantic_symbol_rejected() {
        for sym in [
            "_ZN8ace_core6source5parse17h0123456789abcdefE",
            "ace_semantics_check_module",
            "ace_syntax_runtime_lex",
        ] {
            let elf = build_synthetic_elf64(&SyntheticElfSpec {
                symbols: &["_start", sym],
                ..Default::default()
            });
            let err = verify_declared_elf_runtime(&elf).unwrap_err();
            assert!(err.contains("forbidden Rust/RACE"), "{sym}: {err}");
        }
    }

    #[test]
    fn one_byte_text_mutation_detected_at_exact_offset() {
        let elf_a = build_synthetic_elf64(&SyntheticElfSpec::default());
        let mut elf_b = elf_a.clone();
        // .text starts at file offset 0x200; mutate byte 0x202.
        elf_b[0x202] ^= 0x01;
        let norm_a = normalize_elf_for_determinism(&elf_a).unwrap();
        let norm_b = normalize_elf_for_determinism(&elf_b).unwrap();
        assert_ne!(norm_a.normalized_blake3, norm_b.normalized_blake3);
        assert_eq!(
            first_diff_offset(&norm_a.normalized_bytes, &norm_b.normalized_bytes),
            Some(0x202)
        );
    }

    #[test]
    fn build_id_note_normalized_while_preserving_text_and_rodata() {
        let id_a = [0x11u8; 20];
        let id_b = [0x22u8; 20];
        let elf_a = build_synthetic_elf64(&SyntheticElfSpec {
            build_id: Some(&id_a),
            ..Default::default()
        });
        let elf_b = build_synthetic_elf64(&SyntheticElfSpec {
            build_id: Some(&id_b),
            ..Default::default()
        });
        // Raw bytes differ at build-id descriptor offset (0x340 + 16 = 0x350).
        assert_eq!(first_diff_offset(&elf_a, &elf_b), Some(0x350));

        let norm_a = normalize_elf_for_determinism(&elf_a).unwrap();
        let norm_b = normalize_elf_for_determinism(&elf_b).unwrap();
        assert_eq!(norm_a.fields.build_id_sections, 1);
        assert_eq!(norm_a.fields.build_id_ranges, vec![(0x350, 0x350 + 20)]);
        assert_eq!(norm_a.normalized_blake3, norm_b.normalized_blake3);
        assert_eq!(
            first_diff_offset(&norm_a.normalized_bytes, &norm_b.normalized_bytes),
            None
        );

        // Mutating 1 byte in .rodata (0x300) is NOT masked by build-id normalization.
        let mut elf_rodata = elf_b.clone();
        elf_rodata[0x300] ^= 0xFF;
        let norm_rodata = normalize_elf_for_determinism(&elf_rodata).unwrap();
        assert_ne!(norm_a.normalized_blake3, norm_rodata.normalized_blake3);
        assert_eq!(
            first_diff_offset(&norm_a.normalized_bytes, &norm_rodata.normalized_bytes),
            Some(0x300)
        );
    }

    #[test]
    fn gen0_host_elf_accepts_declared_glibc_and_rejects_undeclared_so() {
        let host_ok = build_synthetic_elf64(&SyntheticElfSpec {
            e_type: ET_DYN,
            interp: Some(DECLARED_LINUX_OS_INTERP),
            needed_libs: &["libgcc_s.so.1", "libc.so.6", "libm.so.6"],
            ..Default::default()
        });
        let audit =
            verify_declared_gen0_host_elf_runtime(&host_ok).expect("declared Linux glibc passes");
        assert!(audit.has_interp);
        assert!(audit.has_dynamic);
        assert_eq!(
            audit.needed_libs,
            vec!["libgcc_s.so.1", "libc.so.6", "libm.so.6"]
        );

        let host_bad = build_synthetic_elf64(&SyntheticElfSpec {
            e_type: ET_DYN,
            interp: Some(DECLARED_LINUX_OS_INTERP),
            needed_libs: &["libc.so.6", "libace_core.so"],
            ..Default::default()
        });
        let err = verify_declared_gen0_host_elf_runtime(&host_bad).unwrap_err();
        assert!(err.contains("libace_core.so"), "{err}");
    }
}
