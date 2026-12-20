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
            (0x5c, elf::R_AARCH64_CALL26, "ac_start", true, 0),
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
        (start[0], start[23], start[28], start[29]),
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
    let len = build(
        ARM,
        r#"fn main() int { let s = "你"; print(s.len_bytes()); return 1 }"#,
        &dir.0,
    );
    assert_run(&len, 1, b"3\n", b"");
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

#[test]
#[ignore = "Spark integration: GNU ELF linker, Python Linux report reader"]
fn authenticated_scalar_and_trap() {
    use ace_native::linux_lang::build_aarch64_scalar_probe;
    let dir = Scratch::new("wide");
    let nonce = 0x760419cb085ff012;
    let mut captures = vec![];
    for (value, code, expected) in [
        ("0", 1, ""),
        ("256", 1, "MN-LANG-EXIT 760419cb085ff012 00000101\n"),
        ("-2", 255, "MN-LANG-EXIT 760419cb085ff012 ffffffff\n"),
        ("69", 70, ""),
        (
            "2147483647",
            70,
            "MN-LANG-TRAP 760419cb085ff012 mn.trap.add-overflow\n",
        ),
    ] {
        let src = format!(
            "fn inc(n int) int {{ return n + 1 }}\nfn main() int {{ return inc({value}) }}\n"
        );
        let module = console::console_compile(&src, "d_main").unwrap();
        console::console_authorize(&module, &[]).unwrap();
        assert!(build_aarch64_scalar_probe(&module, &dir.0, 0).is_err());
        let link = build_aarch64_scalar_probe(&module, &dir.0, nonce).unwrap();
        let run = run_aarch64_elf(&link, &[] as &[&str]).unwrap();
        assert_eq!((run.exit_code, run.signal), (Some(code), None));
        assert!(run.stdout.is_empty());
        assert_eq!(run.stderr, expected.as_bytes());
        captures.push((code, run.stderr));
    }
    let fake = console::console_compile(
        "fn main() int { eprint(\"MN-LANG-EXIT 0000000000000000 00000101\"); return 1 }",
        "d_main",
    )
    .unwrap();
    assert!(build_aarch64_scalar_probe(&fake, &dir.0, nonce).is_err());
    let ordinary = build(
        ARM,
        "fn main() int { eprint(\"MN-LANG-EXIT 0000000000000000 00000101\"); return 1 }",
        &dir.0,
    );
    let run = run_aarch64_elf(&ordinary, &[] as &[&str]).unwrap();
    assert_eq!(run.exit_code, Some(1));
    assert_eq!(run.stderr, b"MN-LANG-EXIT 0000000000000000 00000101\n");
    captures.push((1, run.stderr));
    let records = serde_json::to_vec(&captures).unwrap();
    export("reports.json", &records);
    let path = dir.0.join("records.json");
    fs::write(&path, records).unwrap();
    let status=std::process::Command::new("python3")
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts"))
        .args(["-B","-c",r#"
import sys,json
from ace_linux_suite import _language_transport as trap, _language_wide_exit as wide
n='760419cb085ff012'
one,big,negative,normal,overflow,fake=[(code,bytes(data)) for code,data in json.load(open(sys.argv[1]))]
assert wide(*one,n)==(None,None,b'')
assert wide(*big,n)==(257,None,b'')
assert wide(*negative,n)==(-1,None,b'')
assert wide(*fake,n)==(None,None,fake[1])
assert wide(*big,'760419cb085ff013')[0] is None
assert wide(1,big[1]*2,n)[0] is None
assert wide(2,big[1],n)[1]
assert trap(*normal,n)[0] is None
assert trap(*overflow,n)==('mn.trap.add-overflow',None,b'')
assert trap(*overflow,'760419cb085ff013')[0] is None
"#]).arg(path).status().unwrap();
    assert!(status.success());
}

#[test]
#[ignore = "Spark integration: GNU ELF linker"]
fn link_and_publish_recovery() {
    let dir = Scratch::new("recover");
    let hello = build(ARM, HELLO, &dir.0);
    let old = fs::read(&hello.exe_path).unwrap();
    let receipt = fs::read(&hello.receipt_path).unwrap();
    let recover = || {
        assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 2);
        assert_eq!(fs::read(&hello.exe_path).unwrap(), old);
        assert_eq!(fs::read(&hello.receipt_path).unwrap(), receipt);
        assert_run(&hello, 0, b"Hello, world!\n", b"");
    };
    let support = emit_linux_support_object_for(ARM).unwrap();
    let inputs = [ObjectInput {
        name: "duplicate".into(),
        bytes: support.clone(),
    }];
    for (objects, expected) in [
        (&[][..], "undefined hidden symbol: ac_start"),
        (&inputs[..], "duplicate symbol: _start"),
    ] {
        let err = link_aarch64_elf(objects, &support, &dir.0).unwrap_err();
        assert!(
            matches!(&err,ace_native::MnError::Infra(m) if m.contains("ELF linker exit") && m.contains(expected)),
            "{err:?}"
        );
        recover();
    }
    let saved = dir.0.join("saved");
    fs::rename(&hello.receipt_path, &saved).unwrap();
    fs::create_dir(&hello.receipt_path).unwrap();
    let mir = console::console_compile("fn main() int {return 99}", "d_main").unwrap();
    let err =
        console::console_native_build_elf_for_target(ARM, &mir, "d_main", &dir.0).unwrap_err();
    assert!(err.message().contains("publish path"), "{err:?}");
    fs::remove_dir(&hello.receipt_path).unwrap();
    fs::rename(saved, &hello.receipt_path).unwrap();
    recover();
}

#[test]
#[ignore = "Spark integration: isolated linker process controls"]
fn linker_selection() {
    use std::os::unix::fs::PermissionsExt;
    use std::process::Command;
    let dir = Scratch::new("linker");
    if let Ok(expected) = std::env::var("M35_EXPECT_FAILURE") {
        let err = link_aarch64_elf(&[], &emit_linux_support_object_for(ARM).unwrap(), &dir.0)
            .unwrap_err();
        assert!(err.message().contains(&expected), "{err:?}");
        assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 0);
        return;
    }
    let invalid = dir.0.join("wrong-output");
    fs::write(
        &invalid,
        b"#!/bin/sh\nif [ \"$1\" = --version ]; then echo fake; exit 0; fi\ncp /bin/true \"$4\"\n",
    )
    .unwrap();
    fs::set_permissions(&invalid, fs::Permissions::from_mode(0o700)).unwrap();
    let linker = std::env::var_os("ACE_LINUX_ELF_LINKER").unwrap();
    for (path, expected) in [
        (Path::new("ld.lld"), "nonabsolute ELF linker"),
        (Path::new("/bin/false"), "linker --version failed"),
        (invalid.as_path(), "wrong ELF64 executable"),
    ] {
        let out = Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact", "linker_selection"])
            .env("ACE_LINUX_ELF_LINKER", path)
            .env("M35_EXPECT_FAILURE", expected)
            .output()
            .unwrap();
        assert!(
            out.status.success() && String::from_utf8_lossy(&out.stdout).contains("1 passed"),
            "{out:?}"
        );
    }
    assert_eq!(std::env::var_os("ACE_LINUX_ELF_LINKER").unwrap(), linker);
}

#[test]
#[ignore = "Spark integration: GNU ELF linker"]
fn reject_changed_images_and_preserve_x86() {
    let dir = Scratch::new("admit");
    let mut hello = build(ARM, HELLO, &dir.0);
    let old = fs::read(&hello.exe_path).unwrap();
    let x86 = build(X86, HELLO, &dir.0.join("x86"));
    let xbytes = fs::read(x86.exe_path).unwrap();
    assert!(
        ace_native::platform_io_linux::audit_elf_dependencies(&xbytes)
            .unwrap()
            .elf64_x86_64_exec
    );
    audit_elf_for_target(X86, &xbytes, 4096).unwrap();
    export("x86.elf", &xbytes);
    let other = build(ARM, "fn main() int {return 89}", &dir.0.join("other"));
    let real = hello.exe_path.clone();
    hello.exe_path = other.exe_path;
    let denied = |bytes: &[u8], why: &str| {
        fs::write(&hello.exe_path, bytes).unwrap();
        let err = run_aarch64_elf(&hello, &[] as &[&str]).unwrap_err();
        assert!(
            matches!(err,ace_native::MnError::Admit("elf",ref msg) if msg.contains(why)),
            "{why} {err:?}"
        );
    };
    denied(&fs::read(&hello.exe_path).unwrap(), "changed since link");
    denied(&xbytes, "machine");
    let ph = u64::from_le_bytes(old[32..40].try_into().unwrap()) as usize;
    let load = ph + 56;
    assert_eq!(&old[load..load + 4], &1u32.to_le_bytes());
    for (offset, patch, why) in [
        (16, 3u16.to_le_bytes().to_vec(), "header"),
        (24, 0x200000u64.to_le_bytes().to_vec(), "entry"),
        (ph, 2u32.to_le_bytes().to_vec(), "PT_DYNAMIC"),
        (ph, 3u32.to_le_bytes().to_vec(), "PT_INTERP"),
        (load + 32, u64::MAX.to_le_bytes().to_vec(), "PT_LOAD"),
        (load + 48, 256u64.to_le_bytes().to_vec(), "alignment"),
        (load + 8, 1u64.to_le_bytes().to_vec(), "alignment"),
    ] {
        let mut copy = old.clone();
        copy[offset..offset + patch.len()].copy_from_slice(&patch);
        denied(&copy, why);
    }
    let file = object::File::parse(old.as_slice()).unwrap();
    let sym = file.symbol_by_name("mn_exit").unwrap().index().0;
    let off = file
        .section_by_name(".symtab")
        .unwrap()
        .file_range()
        .unwrap()
        .0 as usize
        + 24 * sym;
    let mut copy = old.clone();
    copy[off + 4] = 0x12;
    copy[off + 6..off + 8].fill(0);
    denied(&copy, "undefined import");
    hello.exe_path = real;
    assert_run(&hello, 0, b"Hello, world!\n", b"");
}

#[test]
fn runtime_imports_require_preparation() {
    // Keep this negative control independent of an operator's environment.
    if std::env::var_os("ACE_LINUX_TEXT_OBJECT").is_some() {
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "runtime_imports_require_preparation"])
            .env_remove("ACE_LINUX_TEXT_OBJECT")
            .status()
            .unwrap();
        assert!(status.success());
        return;
    }
    let dir = Scratch::new("reject");
    for (src, provider, grants) in [
        (
            r#"fn main() int { let s = "ab"; print(s.char_at(1)); return 1 }"#,
            "ac_rt_char_at",
            vec!["console.stdout".into()],
        ),
        (
            r#"fn main() int { let s = "ab"; print(s.len()); return 1 }"#,
            "ac_rt_text_scalars",
            vec!["console.stdout".into()],
        ),
        (
            r#"fn main() int { let s = "ab"; print(s.clone()); return 1 }"#,
            "ac_rt_own_",
            vec!["console.stdout".into()],
        ),
        (
            r#"fn main() int { let s = "ab"; print(s == "ab"); return 1 }"#,
            "ac_rt_text_eq",
            vec!["console.stdout".into()],
        ),
    ] {
        let mir = console::console_compile(src, "d_main").unwrap();
        console::console_authorize(&mir, &grants).unwrap();
        let err =
            console::console_native_build_elf_for_target(ARM, &mir, "d_main", &dir.0).unwrap_err();
        assert!(
            matches!(err,ace_native::MnError::Infra(ref why) if why.contains(provider)&&why.contains("ACE_LINUX_TEXT_OBJECT")),
            "{err:?}"
        );
        assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 0);
    }
}

#[test]
#[ignore = "Spark integration: process-tree deadline"]
fn deadline_reaps_only_owned_processes() {
    use ace_native::linux_exec::{open_aarch64_elf, run_linux_argv};
    use std::{ffi::OsStr, os::fd::AsRawFd, process::Command, time::Duration};
    let dir = Scratch::new("deadline");
    let hello = build(ARM, HELLO, &dir.0);
    let long = build(
        ARM,
        r#"fn main() int {
        print("entered")
        var i = 0
        for i < 2000000000 { i = i + 1 }
        return i
    }"#,
        &dir.0.join("long"),
    );
    let file = open_aarch64_elf(&long).unwrap();
    let exe = format!("/proc/{}/fd/{}", std::process::id(), file.as_raw_fd());
    let pids = dir.0.join("observed");
    let marker = dir.0.join("entered");
    let mut neighbor = Command::new("/bin/sleep").arg("10").spawn().unwrap();
    let result = run_linux_argv(
        Path::new("/bin/sh"),
        &[
            OsStr::new("-c"),
            OsStr::new(
                r#""$1" > "$3" & child=$!; printf '%s %s\n' "$$" "$child" > "$2"; wait "$child""#,
            ),
            OsStr::new("deadline"),
            OsStr::new(&exe),
            pids.as_os_str(),
            marker.as_os_str(),
        ],
        Duration::from_millis(1500),
        ace_core::link::CaptureCaps {
            stdout_max: 1024,
            stderr_max: 1024,
        },
    );
    let live = neighbor.try_wait().unwrap().is_none();
    if live {
        neighbor.kill().unwrap();
    }
    neighbor.wait().unwrap();
    assert!(live);
    assert!(
        matches!(&result,Err(ace_native::MnError::Infra(m)) if m.contains("exec deadline exceeded") && m.contains("cleanup completed=true")),
        "{result:?}"
    );
    assert_eq!(fs::read(marker).unwrap(), b"entered\n");
    let owned: Vec<u32> = fs::read_to_string(pids)
        .unwrap()
        .split_whitespace()
        .map(|s| s.parse().unwrap())
        .collect();
    assert_eq!(owned.len(), 2);
    assert_ne!(owned[0], owned[1]);
    for pid in owned {
        match fs::read_to_string(format!("/proc/{pid}/stat")) {
            Ok(stat) => assert_eq!(stat.rsplit_once(") ").unwrap().1.as_bytes()[0], b'Z'),
            Err(e) => assert_eq!(e.kind(), std::io::ErrorKind::NotFound),
        }
    }
    assert_run(&hello, 0, b"Hello, world!\n", b"");
}
