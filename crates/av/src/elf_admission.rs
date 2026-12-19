//! PLAN-1040: the RELOCATABLE-ELF structural admission checker — the ELF
//! counterpart of [`crate::coff_admission`] (PLAN-871 T-06). It reads the
//! object format, including symbol and relocation references. It
//! does not lower, link, or know which backend produced the bytes — so
//! the shared-MIR A09' ELF restore path gets the same structural gate
//! the COFF restore has. A COFF payload offered to an ELF slot (or the
//! reverse) fails here on magic.

/// Why a byte sequence is not an admissible relocatable ELF64 object.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ElfAdmissionError {
    MalformedObject(&'static str),
}

impl std::fmt::Display for ElfAdmissionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ElfAdmissionError::MalformedObject(w) => {
                write!(f, "elf admission: malformed object ({w})")
            }
        }
    }
}

impl std::error::Error for ElfAdmissionError {}

/// Validate bytes as a RELOCATABLE ELF64 x86-64 object (ET_REL, section
/// table present, a non-empty symbol table, no program headers, NOT a
/// linked image) with every claimed window actually fitting the offered
/// bytes.
pub fn check_elf_relocatable(bytes: &[u8]) -> Result<(), ElfAdmissionError> {
    check_elf_unit(bytes, 62, None)
}

/// Check the target agreed by the producer and consumer, never a machine
/// selected by the object itself. A cached function must also define the
/// expected global symbol. This validates structure, not arbitrary opcodes.
pub fn check_elf_unit(
    bytes: &[u8],
    machine: u16,
    expected_export: Option<&str>,
) -> Result<(), ElfAdmissionError> {
    const SECTION_HEADER_SIZE: u64 = 64;
    const SHT_PROGBITS: u32 = 1;
    const SHT_STRTAB: u32 = 3;
    const SHT_RELA: u32 = 4;
    const SHT_REL: u32 = 9;
    const EM_AARCH64: u16 = 183;
    const SHF_EXECINSTR: u64 = 4;
    const ENTRY: u64 = 24; // Both Elf64_Sym and Elf64_Rela.
    const SHT_SYMTAB: u32 = 2;
    const SHT_NOBITS: u32 = 8;
    const ET_REL: u16 = 1;
    const EM_X86_64: u16 = 62;
    const err: fn(&'static str) -> ElfAdmissionError = ElfAdmissionError::MalformedObject;

    if (bytes.len() as u64) < 64 {
        return Err(err("shorter than an ELF64 header"));
    }
    if !(bytes[0] == 0x7F && bytes[1] == b'E' && bytes[2] == b'L' && bytes[3] == b'F') {
        return Err(err("ELF magic missing (not an ELF object)"));
    }
    if bytes[4] != 2 {
        return Err(err("ELFCLASS32 — object must be ELF64"));
    }
    if bytes[5] != 1 {
        return Err(err("not little-endian"));
    }
    let u16_at = |o: usize| u16::from_le_bytes([bytes[o], bytes[o + 1]]);
    let u32_at =
        |o: usize| u32::from_le_bytes([bytes[o], bytes[o + 1], bytes[o + 2], bytes[o + 3]]);
    let u64_at = |o: usize| {
        u64::from_le_bytes([
            bytes[o],
            bytes[o + 1],
            bytes[o + 2],
            bytes[o + 3],
            bytes[o + 4],
            bytes[o + 5],
            bytes[o + 6],
            bytes[o + 7],
        ])
    };
    let e_type = u16_at(16);
    if e_type != ET_REL {
        return Err(match e_type {
            2 => err("ET_EXEC image bytes are not a relocatable object"),
            3 => err("ET_DYN image bytes are not a relocatable object"),
            _ => err("e_type is not ET_REL"),
        });
    }
    if !matches!(machine, EM_X86_64 | EM_AARCH64) || u16_at(18) != machine {
        return Err(err("unexpected ELF machine"));
    }
    if bytes[6] != 1 || u32_at(20) != 1 || u16_at(52) != 64 || u16_at(58) != 64 {
        return Err(err("invalid ELF version or header size"));
    }
    if u16_at(56) != 0 {
        return Err(err("program headers present — object form required"));
    }
    let shoff = u64_at(40);
    let shnum = u16_at(60) as u64;
    if shoff < 64 || shnum == 0 || shoff % 8 != 0 {
        return Err(err("no section table — not a linkable object"));
    }
    let len = bytes.len() as u64;
    let sections_end = shoff.saturating_add(shnum.saturating_mul(SECTION_HEADER_SIZE));
    if sections_end > len {
        return Err(err("section table overruns the object"));
    }
    let section = |index: u64| -> Result<usize, ElfAdmissionError> {
        if index == 0 || index >= shnum {
            return Err(err("invalid section index"));
        }
        Ok((shoff + index * SECTION_HEADER_SIZE) as usize)
    };
    let link = |sh| section(u32_at(sh + 40) as u64);
    let mut symtab = None;
    // Bound the second pass even if many headers alias the same data.
    let mut relocation_budget = len;
    for si in 1..shnum {
        let sh = section(si)?;
        let ty = u32_at(sh + 4);
        let off = u64_at(sh + 24);
        let size = u64_at(sh + 32);
        if ty != SHT_NOBITS && (off > len || size > len - off) {
            return Err(err("section raw-data window overruns the object"));
        }
        let align = u64_at(sh + 48);
        if align > 1 && (!align.is_power_of_two() || (ty != SHT_NOBITS && off % align != 0)) {
            return Err(err("invalid section alignment"));
        }
        if machine == EM_AARCH64
            && u64_at(sh + 8) & SHF_EXECINSTR != 0
            && (ty != SHT_PROGBITS || size % 4 != 0 || off % 4 != 0 || u64_at(sh + 48) < 4)
        {
            return Err(err("misaligned AArch64 code section"));
        }
        if matches!(ty, SHT_RELA | SHT_SYMTAB) && (u64_at(sh + 56) != ENTRY || size % ENTRY != 0) {
            return Err(err("invalid symbol or relocation entry size"));
        }
        if ty == SHT_RELA {
            relocation_budget = relocation_budget
                .checked_sub(size)
                .ok_or(err("aggregate relocation windows exceed the object"))?;
        }
        if ty == SHT_REL {
            return Err(err(
                "implicit-addend relocations are not emitted by this lane",
            ));
        }
        if ty == SHT_SYMTAB && (size == 0 || symtab.replace(sh).is_some()) {
            return Err(err("empty or ambiguous symbol table"));
        }
    }
    // The full section windows above are validated before dereferencing
    // any entry, independent of the order in which sections were emitted.
    let symtab = symtab.ok_or(err("no symbol table — not a linkable object"))?;
    let string_table = |sh: usize| {
        if u32_at(sh + 4) != SHT_STRTAB {
            return Err(err("invalid string table type"));
        }
        let start = u64_at(sh + 24) as usize;
        let table = &bytes[start..start + u64_at(sh + 32) as usize];
        if table.first() != Some(&0) || table.last() != Some(&0) {
            return Err(err("unterminated string table"));
        }
        Ok(table)
    };
    let names = string_table(link(symtab)?)?;
    let name_index = u16_at(62);
    let section_names = if name_index == 0 {
        // SHN_UNDEF is valid only for sections without names.
        None
    } else {
        Some(string_table(section(name_index as u64)?)?)
    };
    let count = u64_at(symtab + 32) / ENTRY;
    let sym_at = |i| (u64_at(symtab + 24) + i * ENTRY) as usize;
    let mut found = false;
    for i in 1..count {
        let sym = sym_at(i);
        let name = names
            .get(u32_at(sym) as usize..)
            .filter(|name| !name.is_empty())
            .ok_or(err("invalid symbol name offset"))?;
        let kind = bytes[sym + 4];
        let index = u16_at(sym + 6);
        if index == 0 || index == 0xfff1 {
            // SHN_UNDEF / SHN_ABS (file symbol)
            continue;
        }
        let sh = section(index as u64)?;
        let value = u64_at(sym + 8);
        let size = u64_at(sym + 16);
        let extent = u64_at(sh + 32);
        if value > extent || size > extent - value {
            return Err(err("symbol exceeds section"));
        }
        if kind == 0x12 {
            // STB_GLOBAL | STT_FUNC
            if size == 0
                || u32_at(sh + 4) != SHT_PROGBITS
                || u64_at(sh + 8) & SHF_EXECINSTR == 0
                || (machine == EM_AARCH64 && (value % 4 != 0 || size % 4 != 0))
            {
                return Err(err("invalid function definition"));
            }
            if let Some(export) = expected_export {
                if found
                    || !name
                        .strip_prefix(export.as_bytes())
                        .is_some_and(|tail| tail.first() == Some(&0))
                {
                    return Err(err("unexpected unit export"));
                }
                found = true;
            }
        }
    }
    if expected_export.is_some() && !found {
        return Err(err("missing unit export"));
    }
    for si in 1..shnum {
        let sh = section(si)?;
        let name_offset = u32_at(sh) as usize;
        if name_offset != 0 && !section_names.is_some_and(|table| name_offset < table.len()) {
            return Err(err("invalid section name offset"));
        }
        if u32_at(sh + 4) != SHT_RELA {
            continue;
        }
        let target = section(u32_at(sh + 44) as u64)?;
        if link(sh)? != symtab || u32_at(target + 4) != SHT_PROGBITS {
            return Err(err("invalid relocation section links"));
        }
        let size = u64_at(target + 32);
        let start = u64_at(sh + 24);
        for i in 0..u64_at(sh + 32) / ENTRY {
            let r = (start + i * ENTRY) as usize;
            let pos = u64_at(r);
            let reference = u32_at(r + 12) as u64;
            if reference == 0 || reference >= count || bytes[sym_at(reference) + 4] & 15 == 4 {
                return Err(err("invalid relocation symbol"));
            }
            // The non-PIC console unit refers to the symbol itself,
            // never an interior address. Keep generic x86 addends intact.
            if expected_export.is_some() && machine == EM_AARCH64 && u64_at(r + 16) != 0 {
                return Err(err("unexpected AArch64 unit relocation addend"));
            }
            let kind = u32_at(r + 8);
            let width = match (machine, kind) {
                (EM_X86_64, 1) => 8,                   // 64
                (EM_X86_64, 2 | 4 | 9 | 10 | 11) => 4, // PC32, PLT32, GOTPCREL, 32, 32S
                (EM_AARCH64, 257) => 8,                // ABS64, including inline literals
                (EM_AARCH64, 283) => 4,                // CALL26
                _ => return Err(err("unsupported relocation for target")),
            };
            if pos > size || width > size - pos {
                return Err(err("relocation exceeds target section"));
            }
            if machine == EM_AARCH64 {
                let code = u64_at(target + 8) & SHF_EXECINSTR != 0;
                if code && pos % 4 != 0 {
                    return Err(err("misaligned AArch64 text relocation"));
                }
                // CALL26 patches the immediate of a BL instruction. A literal
                // pool entry relabeled as a direct call is not such a site.
                if kind == 283
                    && (!code || u32_at((u64_at(target + 24) + pos) as usize) >> 26 != 0b100101)
                {
                    return Err(err("invalid AArch64 CALL26 site"));
                }
            }
        }
    }
    Ok(())
}
