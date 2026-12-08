#[cfg(windows)]
fn main() {
    std::process::exit(ace_abi::worker::serve());
}

#[cfg(not(windows))]
fn main() {
    eprintln!("abi-worker is only supported on Windows");
    std::process::exit(1);
}
