//! PLAN-1040 ELF-03 Windows leg for the same source as the Linux twin.

#[test]
fn elf03_windows_twin_real_pe() {
    use ace_native::console::{console_authorize, console_compile, console_native_build};

    let dir = std::env::temp_dir().join(format!("mn-elf1040-win-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let mir = console_compile(include_str!("elf03_twin.at"), "d_main").expect("compile");
    let grants = ["platform.io.stdout".into(), "platform.io.write".into()];
    console_authorize(&mir, &grants).expect("authorize");
    let pe = console_native_build(&mir, "d_main", &dir).expect("build PE");
    let run = std::process::Command::new(&pe.exe_path)
        .output()
        .expect("run PE");
    let bytes = std::fs::read(&pe.exe_path).unwrap();
    std::fs::remove_dir_all(dir).unwrap();
    assert_eq!(run.status.code(), Some(7));
    assert_eq!(run.stdout, b"twin\n");
    assert!(run.stderr.is_empty());
    assert!(bytes.starts_with(b"MZ"));
}
