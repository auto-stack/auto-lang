//! Explicit debug preparation. Arguments: NEW_DIRECTORY TARGET_TRIPLE.
//! Cross preparation consumes the verified aunix_cross.target_env settings.
//! Neither the test nor this build step executes target programs.
#[path = "../tests/plan1398/inputs.rs"]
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
    let win = target == c::C_TARGET;
    let cross = !cfg!(all(target_os = "linux", target_arch = "x86_64")) && target == c::C_LINUX_TARGET;
    fs::create_dir(&root).unwrap();
    env::set_current_dir(root).unwrap();
    fs::create_dir("out").unwrap();
    for (name, text) in inputs::INPUTS {
        fs::write(name, text.replace("TARGET", &target)).unwrap();
    }
    let source = fs::read_to_string("scalar.rs").unwrap();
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
        } else if win {
            "cl".into()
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
    let rust_lib = if win {
        "scalar_r.dll"
    } else {
        "libscalar_r.so"
    };
    let c_lib = if win {
        "scalar_c.dll"
    } else {
        "libscalar_c.so"
    };
    let mut rust_cdylib = rs();
    rust_cdylib.args([
        "--crate-type=cdylib",
        "provider.rs",
        "--crate-name",
        "scalar_r",
        "-o",
        &format!("out/{rust_lib}"),
    ]);
    if !win {
        rust_cdylib.args(["-C", &format!("link-arg=-Wl,-soname,{rust_lib}")]);
    }
    run(&mut rust_cdylib);
    let header = fs::read_to_string("scalar.h").unwrap();
    let entries = c::parse_annotations(&header).unwrap();
    let decls = header
        .lines()
        .filter(|l| !l.starts_with('#') && !l.starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    c::audit_shapes(&decls).unwrap();
    let digest = ace_foreign_contract::blake3_hex(header.as_bytes());
    let mut manual = c::to_manual_manifest(
        "scalar_c",
        &entries,
        &c::parse_declarations(&decls),
        "scalar-c/1",
        &digest,
    )
    .unwrap();
    for (name, opt) in [
        (".", "VERSION=1398"),
        ("v2", "VERSION=2398"),
        ("partial", "PARTIAL"),
        ("missing", "NEEDS"),
    ] {
        if name != "." {
            fs::create_dir(name).unwrap();
        }
        let dll = format!("{name}/{c_lib}");
        if win {
            let mut cmd = cc();
            cmd.args([
                "/nologo",
                "/std:c11",
                "/LD",
                "scalar.c",
                &format!("/D{opt}"),
                "/link",
                &format!("/OUT:{dll}"),
                &format!("/IMPLIB:{name}/scalar_c.lib"),
            ]);
            for f in &manual.facts.functions {
                if name != "partial" || f.symbol != "ninth" {
                    cmd.arg(format!("/EXPORT:{}", f.symbol));
                }
            }
            if name == "missing" {
                fs::write(
                    "dep.c",
                    "__declspec(dllexport) int missing_dependency_1398(void){return 0;}",
                )
                .unwrap();
                run(cc().args(["/nologo", "/LD", "dep.c", "/Fe:dep1398.dll"]));
                cmd.args(["dep1398.lib", "/EXPORT:dependency"]);
            }
            run(&mut cmd);
        } else {
            let mut cmd = cc();
            cmd.args([
                "-shared",
                "-fPIC",
                "scalar.c",
                &format!("-D{opt}"),
                &format!("-Wl,-soname,{c_lib}"),
                "-o",
                &dll,
            ]);
            if name == "missing" {
                fs::write("dep.c", "int missing_dependency_1398(void){return 0;}").unwrap();
                run(cc().args([
                    "-shared",
                    "-fPIC",
                    "dep.c",
                    "-o",
                    "libmissing_dependency_1398.so",
                ]));
                cmd.args(["-L.", "-lmissing_dependency_1398"]);
            }
            run(&mut cmd);
        }
    }
    if win {
        run(cc().args([
            "/nologo",
            "/std:c11",
            "from_c.c",
            "out/scalar_r.dll.lib",
            "/Fe:out/from_c.exe",
        ]));
        run(rs().args(["from_rust.rs", "-L", ".", "-o", "from_rust.exe"]));
    } else {
        run(cc().args([
            "from_c.c",
            "-Lout",
            "-lscalar_r",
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
    }
    fs::remove_file(if win {
        "dep1398.dll"
    } else {
        "libmissing_dependency_1398.so"
    })
    .unwrap();
    manual.target = target.clone();
    manual.callconv = ace_foreign_contract::plan::ProviderAbi::for_target(&target)
        .expect("unsupported target")
        .callconv()
        .into();
    manual.validate().expect("C ABI");
    let sha = |p: &str| ace_core::runtime_contract::sha256_hex(&fs::read(p).unwrap());
    let schema = ace_av::foreign_source::DESCRIPTOR_SCHEMA;
    let descriptor = json!({"schema":schema,"provider":"scalar_c","kind":"c","dll":c_lib,"artifact_sha256":sha(c_lib),
        "source_b64":STANDARD.encode(&header),"manifest_b64":STANDARD.encode(serde_json::to_vec(&manual).unwrap()),"provider_digest":digest});
    fs::write("scalar_c.descriptor.json", descriptor.to_string()).unwrap();
    let descriptor = json!({"schema":schema,"provider":"scalar_r","kind":"rust","dll":rust_lib,"lib":"scalar_r.dll.lib",
        "artifact_sha256":sha(&format!("out/{rust_lib}")),"source_b64":STANDARD.encode(source),"rustc_identity":rustc});
    fs::write("scalar_r.descriptor.json", descriptor.to_string()).unwrap();
    let mut files = std::collections::BTreeMap::new();
    for dir in [".", "out", "partial", "v2", "missing"] {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_file() {
                let name = path.to_str().unwrap().replace('\\', "/");
                files.insert(name.clone(), sha(&name));
            }
        }
    }
    fs::write(
        "fixture.json",
        json!({"target":target,"source":inputs::identity(),"files":files}).to_string(),
    )
    .unwrap();
}
