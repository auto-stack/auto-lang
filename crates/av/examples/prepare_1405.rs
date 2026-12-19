//! Explicit debug preparation. Arguments: NEW_DIRECTORY TARGET_TRIPLE.
//! Cross preparation consumes the verified aunix_cross.target_env settings.
//! Neither the test nor this build step executes target programs.
#[path = "../tests/plan1405/inputs.rs"]
mod inputs;

use auto_bindgen::{c_import as c, rust_import as r};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::json;
use std::{env, fs, path::PathBuf, process::Command};

fn run(cmd: &mut Command) {
    eprintln!("{cmd:?}");
    assert!(cmd.status().unwrap().success());
}

fn main() {
    let root = PathBuf::from(env::args_os().nth(1).expect("new output path"));
    let target = env::args().nth(2).expect("target triple");
    assert!(target == c::C_LINUX_TARGET || target == ace_foreign_contract::plan::LINUX_ARM_TARGET);
    let cross = cfg!(target_arch = "aarch64") && target == c::C_LINUX_TARGET;
    fs::create_dir(&root).unwrap();
    env::set_current_dir(root).unwrap();
    fs::create_dir("out").unwrap();
    for (name, text) in inputs::INPUTS {
        fs::write(name, text.replace("TARGET", &target)).unwrap();
    }
    let source = fs::read_to_string("callbacks.rs").unwrap();
    let manifest = r::import(&source).unwrap();
    let shim = r::generate_shim(&manifest);
    let rustc = Command::new("rustc").arg("-vV").output().unwrap();
    assert!(rustc.status.success());
    let rustc = String::from_utf8(rustc.stdout).unwrap();
    assert!(cross || rustc.contains(&format!("host: {target}\n")));
    fs::write("provider.rs", format!("{source}\n{shim}")).unwrap();
    fs::write(
        "out/f0-build-stamp.txt",
        format!(
            "{}\n{}\n{rustc}\n",
            r::provider_digest(&source),
            r::shim_digest(&shim)
        ),
    )
    .unwrap();

    let cc = || {
        Command::new(if cross {
            env::var("CC_x86_64_unknown_linux_gnu").unwrap()
        } else {
            "cc".into()
        })
    };
    let rs = || {
        let mut cmd = Command::new("rustc");
        cmd.args([
            "--edition=2021",
            "--target",
            &target,
            "-C",
            "strip=debuginfo",
        ]);
        if cross {
            let linker = env::var("CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER").unwrap();
            cmd.args(["-C", "linker-flavor=gcc", "-C", &format!("linker={linker}")]);
        }
        cmd
    };
    let rust_lib = "libcb_r.so";
    let c_lib = "libcb_c.so";
    run(rs().args([
        "--crate-type=cdylib",
        "provider.rs",
        "--crate-name",
        "cb_r",
        "-o",
        &format!("out/{rust_lib}"),
    ]));
    let header = fs::read_to_string("callbacks.h").unwrap();
    let entries = c::parse_annotations(&header).unwrap();
    let decls = header
        .lines()
        .filter(|l| !l.starts_with('#') && !l.starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    c::audit_shapes(&decls).unwrap();
    let digest = ace_foreign_contract::blake3_hex(header.as_bytes());
    let mut manual = c::to_manual_manifest(
        "cb_c",
        &entries,
        &c::parse_declarations(&decls),
        "agg-c/1",
        &digest,
    )
    .unwrap();
    run(cc().args(["-shared", "-pthread", "-fPIC", "callbacks.c", "-o", c_lib]));
    run(cc().args([
        "from_c.c",
        "-Lout",
        "-lcb_r",
        "-Wl,-rpath,$ORIGIN",
        "-o",
        "out/from_c",
    ]));
    run(rs().args([
        "from_rust.rs",
        "-L",
        ".",
        "-C",
        "link-arg=-Wl,-rpath,$ORIGIN",
        "-o",
        "from_rust",
    ]));
    manual.target = target.clone();
    manual.callconv = ace_foreign_contract::plan::ProviderAbi::for_target(&target)
        .expect("unsupported target")
        .callconv()
        .into();
    manual.validate().expect("C ABI");
    let sha = |p: &str| ace_core::runtime_contract::sha256_hex(&fs::read(p).unwrap());
    let schema = ace_av::foreign_source::DESCRIPTOR_SCHEMA;
    let descriptor = json!({"schema":schema,"provider":"cb_c","kind":"c","dll":c_lib,"artifact_sha256":sha(c_lib),
        "source_b64":STANDARD.encode(&header),"manifest_b64":STANDARD.encode(serde_json::to_vec(&manual).unwrap()),"provider_digest":digest});
    fs::write("cb_c.descriptor.json", descriptor.to_string()).unwrap();
    let descriptor = json!({"schema":schema,"provider":"cb_r","kind":"rust","dll":rust_lib,"lib":"libcb_r.so",
        "artifact_sha256":sha(&format!("out/{rust_lib}")),"source_b64":STANDARD.encode(source),"rustc_identity":rustc});
    fs::write("cb_r.descriptor.json", descriptor.to_string()).unwrap();
    let mut files = std::collections::BTreeMap::new();
    for dir in [".", "out"] {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_file() {
                let name = path.to_str().unwrap();
                files.insert(name.to_string(), sha(name));
            }
        }
    }
    fs::write(
        "fixture.json",
        json!({"target":target,"source":inputs::identity(),"files":files}).to_string(),
    )
    .unwrap();
}
