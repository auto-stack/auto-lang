//! PLAN-1391. Run the real-link integration cases explicitly with --include-ignored.
#![cfg(all(target_os = "linux", target_arch = "aarch64"))]

use ace_native::{linux_support::emit_linux_support_object_for, mn_target::TargetDesc};
use cranelift_object::object::{
    self, elf, Object, ObjectSection, ObjectSymbol, RelocationFlags, RelocationTarget,
};
use std::{fs, path::PathBuf};

const ARM: TargetDesc = TargetDesc::LINUX_AARCH64;

fn export(name: &str, bytes: &[u8]) {
    if let Some(path) = std::env::var_os("M35_ELF_OUT") {
        let dir = PathBuf::from(path);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(name), bytes).unwrap();
    }
}

#[test]
fn support_symbols_and_relocations() {
    let bytes = emit_linux_support_object_for(ARM).unwrap();
    ace_av::elf_admission::check_elf_unit(&bytes, 183, None).unwrap();
    let file = object::File::parse(bytes.as_slice()).unwrap();
    let text = file.section_by_name(".text").unwrap();
    assert_eq!(text.align(), 8);
    let slot = file.symbol_by_name("mn_pagesz").unwrap();
    assert!(slot.is_definition() && slot.is_global() && slot.size() == 8);
    let bss = file
        .section_by_index(slot.section_index().unwrap())
        .unwrap();
    assert_eq!((bss.name().unwrap(), bss.align()), (".bss", 8));
    let mut refs = vec![];
    for (pos, r) in text.relocations() {
        let RelocationTarget::Symbol(index) = r.target() else {
            panic!()
        };
        let sym = file.symbol_by_index(index).unwrap();
        let RelocationFlags::Elf { r_type } = r.flags() else {
            panic!()
        };
        refs.push((
            pos,
            r_type,
            sym.name().unwrap(),
            sym.is_undefined(),
            r.addend(),
        ));
    }
    refs.sort();
    assert_eq!(
        refs,
        [
            (0x58, elf::R_AARCH64_CALL26, "ac_start", true, 0),
            (0x70, elf::R_AARCH64_ABS64, "mn_pagesz", false, 0)
        ]
    );
    let words = |name: &str| {
        let sym = file.symbol_by_name(name).unwrap();
        assert!(sym.is_global() && sym.is_definition() && sym.address() % 4 == 0);
        text.data_range(sym.address(), sym.size())
            .unwrap()
            .unwrap()
            .chunks_exact(4)
            .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
            .collect::<Vec<_>>()
    };
    let start = words("_start");
    assert_eq!(
        (start[0], start[22], start[28], start[29]),
        (0x910003e9, 0x94000000, 0, 0)
    );
    assert_eq!(words("mn_exit"), [0xd2800bc8, 0xd4000001, 0xd4200000]);
    let shifts = [
        0xaa0103e0, 0xaa0203e1, 0xaa0303e2, 0xaa0403e3, 0xaa0503e4, 0xaa0603e5,
    ];
    for n in 1..=6 {
        let ops = words(&format!("mn_syscall{n}"));
        assert_eq!(ops[0], 0xaa0003e8);
        assert_eq!(ops[1..=n], shifts[..n]);
        assert_eq!(ops[n + 1..], [0xd4000001, 0xd65f03c0]);
    }
    export("support.o", &bytes);
}
