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

use ace_native::{
    console, link_driver::ElfLink, linux_exec::run_aarch64_elf,
    platform_io_linux::audit_elf_for_target,
};
use std::path::Path;
const X86: TargetDesc = TargetDesc::LINUX_X86_64;
const HELLO: &str = include_str!("cases/linux_hello.at");
const STREAMS: &str = r#"
fn main() int {
    print("你好 wörld\n")
    print("a\0b\n")
    eprint("err!\n")
    return 42
}
"#;

struct Scratch(PathBuf);
impl Scratch {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("spark-1391-{tag}-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn build(target: TargetDesc, src: &str, dir: &Path) -> ElfLink {
    let mir = console::console_compile(src, "d_main").unwrap();
    console::console_authorize(&mir, &["console.stdout".into(), "console.stderr".into()]).unwrap();
    console::console_native_build_elf_for_target(target, &mir, "d_main", dir).unwrap()
}

fn assert_run(link: &ElfLink, code: i32, out: &[u8], err: &[u8]) {
    let run = run_aarch64_elf(link, &[] as &[&str]).unwrap();
    assert_eq!((run.signal, run.exit_code), (None, Some(code)));
    assert_eq!(run.stdout, out);
    assert_eq!(run.stderr, err);
}

#[test]
#[ignore = "Spark integration: GNU ELF linker"]
fn hello_and_1040_streams() {
    let dir = Scratch::new("hello");
    let hello = build(ARM, HELLO, &dir.0);
    assert_run(&hello, 0, b"Hello, world!\n", b"");
    let bytes = fs::read(&hello.exe_path).unwrap();
    assert!(
        !ace_native::platform_io_linux::audit_elf_dependencies(&bytes)
            .unwrap()
            .elf64_x86_64_exec
    );
    assert!(audit_elf_for_target(X86, &bytes, 4096).is_err());
    export("hello.elf", &bytes);
    export("hello.txt", &fs::read(hello.receipt_path).unwrap());
    let streams = build(ARM, STREAMS, &dir.0);
    assert_run(
        &streams,
        42,
        "你好 wörld\n\na\0b\n\n".as_bytes(),
        b"err!\n\n",
    );
    let call = build(
        ARM,
        "fn helper(v int) int { return v * 3 }\nfn main() int { return helper(14) }\n",
        &dir.0,
    );
    assert_run(&call, 42, b"", b"");
}

use ace_native::link_driver::{link_aarch64_elf, ObjectInput};

fn abi_object(name: &str) -> Vec<u8> {
    let dir = std::env::var_os("M35_ABI_DIR")
        .expect("prepare cases/spark_abi_1391.s as described in Plan 1391");
    fs::read(PathBuf::from(dir).join(name)).unwrap()
}

#[test]
#[ignore = "Spark integration: prepared assembly observers and GNU ELF linker"]
fn stack_pages_syscalls_and_return() {
    let dir = Scratch::new("abi");
    let page = rustix::param::page_size();
    let data = dir.0.join("pages");
    let mut pages = vec![0u8; page * 2];
    pages[page..page + 2].copy_from_slice(b"AB");
    fs::write(&data, pages).unwrap();
    let mut support = ObjectInput {
        name: "support".into(),
        bytes: emit_linux_support_object_for(ARM).unwrap(),
    };
    let link =
        link_aarch64_elf(std::slice::from_ref(&support), &abi_object("abi.o"), &dir.0).unwrap();
    let run = run_aarch64_elf(&link, &[data]).unwrap();
    assert_eq!((run.exit_code, run.signal), (Some(70), None));
    assert_eq!(run.stdout, page.to_le_bytes());
    assert!(run.stderr.is_empty());
    export("pages.bin", &run.stdout);
    // _start may share the suffix of ac_start in the ELF string table.
    // Locate the name through the symbol table, keeping all instructions intact.
    let file = object::File::parse(support.bytes.as_slice()).unwrap();
    let entry = file.symbol_by_name("_start").unwrap().index().0;
    let (off, _) = file
        .section_by_name(".symtab")
        .unwrap()
        .file_range()
        .unwrap();
    let (names, _) = file
        .section_by_name(".strtab")
        .unwrap()
        .file_range()
        .unwrap();
    let name = off as usize + 24 * entry;
    let idx = u32::from_le_bytes(support.bytes[name..name + 4].try_into().unwrap()) as usize;
    let start = names as usize + idx;
    // Rename both labels when they share storage. ac_begin is the observer alias.
    support.bytes[start..start + 6].copy_from_slice(b"_begin");
    let fixture = link_aarch64_elf(&[support], &abi_object("synthetic.o"), &dir.0).unwrap();
    for (args, want) in [
        (vec![], vec![]),
        (vec!["invalid"], vec![]),
        (vec!["valid", "alt"], 16384u64.to_le_bytes().to_vec()),
    ] {
        let run = run_aarch64_elf(&fixture, &args).unwrap();
        assert_eq!((run.exit_code, run.signal), (Some(70), None));
        assert_eq!(run.stdout, want);
        assert!(run.stderr.is_empty());
    }
}

#[test]
fn wrong_machine_before_staging() {
    let dir = Scratch::new("mix");
    let bad = ObjectInput {
        name: "x86".into(),
        bytes: emit_linux_support_object_for(X86).unwrap(),
    };
    let err =
        link_aarch64_elf(&[bad], &emit_linux_support_object_for(ARM).unwrap(), &dir.0).unwrap_err();
    assert!(
        matches!(err,ace_native::MnError::Admit("elf", ref why) if why.contains("x86") && why.contains("machine")),
        "{err:?}"
    );
    assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 0);
}
