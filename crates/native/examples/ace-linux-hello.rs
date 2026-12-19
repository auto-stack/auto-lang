//! Materialize the shared console program as AV wire bytes and a linked AC ELF.

use ace_native::console::{
    console_authorize, console_compile, console_native_build_elf_for_target,
};
use ace_native::mn_target::TargetDesc;
use std::path::PathBuf;

fn main() {
    let mut args = std::env::args_os().skip(1);
    let source = PathBuf::from(args.next().expect("Auto source path"));
    let output = PathBuf::from(args.next().expect("output directory"));
    let target = match args.next() {
        None => TargetDesc::LINUX_X86_64,
        Some(arg) if arg == "--aarch64" => TargetDesc::LINUX_AARCH64,
        _ => panic!("expected source and output paths followed by optional --aarch64"),
    };
    assert!(args.next().is_none());

    let text = std::fs::read_to_string(source).expect("read Auto source");
    let entry = "d_main";
    let grants = ["console.stdout".to_owned()];
    let program = ace_av::console_host::compile(&text, entry).expect("prepare the AV wire");
    std::fs::write(output.join("hello.abc"), program.wire()).expect("write AV wire");
    std::fs::write(output.join("av-owner.txt"), &program.reference.owner).expect("write AV owner");

    let mir = console_compile(&text, entry).expect("prepare the AC MIR");
    console_authorize(&mir, &grants).expect("authorize the AC console");
    let linked =
        console_native_build_elf_for_target(target, &mir, entry, &output).expect("link the AC ELF");
    std::fs::rename(linked.exe_path, output.join("hello-ac.elf")).expect("publish AC ELF");
}
