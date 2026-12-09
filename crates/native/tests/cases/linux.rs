#[path = "console_out_linux_1041.rs"]
mod console_out_linux_1041;
#[path = "linux_elf_1040.rs"]
mod linux_elf_1040;

fn av_runner() -> std::path::PathBuf {
    let path = std::env::var_os("ACE_LINUX_AV_RUNNER")
        .map(std::path::PathBuf::from)
        .expect("PREPARATION_REQUIRED: set ACE_LINUX_AV_RUNNER to the admitted bundle runner");
    assert!(
        path.is_absolute() && path.is_file(),
        "PREPARATION_REQUIRED: missing or nonabsolute AV runner: {}",
        path.display()
    );
    path
}
