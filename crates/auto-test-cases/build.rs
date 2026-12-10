use std::fs;

fn main() {
    println!("cargo:rerun-if-env-changed=RUSTC");
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".to_string());
    let identity = std::process::Command::new(&rustc)
        .arg("-vV")
        .output()
        .map(|o| {
            let mut text = String::from_utf8_lossy(&o.stdout).trim().to_string();
            text.push('\n');
            text
        })
        .unwrap_or_else(|e| format!("unavailable: {e}\n"));
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    fs::write(out.join("build_toolchain.txt"), identity).expect("write build_toolchain.txt");
}
