//! PLAN-1398. Run prepare_1398 first and set AV_SCALAR_FIXTURES to its output.
#![cfg(any(all(target_os = "linux", target_env = "gnu"), windows))]
#[path = "plan1398/inputs.rs"]
mod inputs;

use ace_av::foreign_source::{load_provider, ForeignSpec};
use ace_av_core::av::CancelFlag;
use ace_av_core::foreign_exec::{
    DynamicArg as A, ForeignDispatch as D, ForeignExecError, ForeignScalarValue as V,
    ForeignStubTable,
};
use ace_foreign_contract::manual::AdmittedForeign;
use serde_json::Value as Json;
use std::{fs, path::PathBuf, process::Command};

fn root() -> PathBuf {
    let root = PathBuf::from(
        std::env::var_os("AV_SCALAR_FIXTURES").expect("prepare_1398 and set AV_SCALAR_FIXTURES"),
    )
    .canonicalize()
    .unwrap();
    let meta: Json =
        serde_json::from_slice(&fs::read(root.join("fixture.json")).expect("missing fixture.json"))
            .unwrap();
    assert_eq!(meta["source"], inputs::identity(), "stale fixture");
    assert_eq!(
        meta["target"],
        ace_foreign_contract::plan::ProviderAbi::current()
            .unwrap()
            .target()
    );
    for (file, sha) in meta["files"].as_object().unwrap() {
        assert_eq!(
            format!(
                "{:x}",
                <sha2::Sha256 as sha2::Digest>::digest(fs::read(root.join(file)).unwrap())
            ),
            *sha,
            "{file}"
        );
    }
    root
}
fn spec(kind: &str) -> ForeignSpec {
    ForeignSpec {
        kind: kind.into(),
        provider: if kind == "c" { "scalar_c" } else { "scalar_r" }.into(),
        artifact_root: root().to_str().unwrap().into(),
    }
}
#[test]
fn typed_consumers() {
    for (path, label) in [("out/from_c", "C->Rust"), ("from_rust", "Rust->C")] {
        let exe = root().join(format!("{path}{}", std::env::consts::EXE_SUFFIX));
        let output = Command::new(&exe).output().unwrap();
        assert!(output.status.success(), "{exe:?} {output:?}");
        assert_eq!(
            String::from_utf8(output.stdout).unwrap().trim(),
            format!("{label} 146.25 151.25 153.25 285 1496 506 bits=7")
        );
    }
}
struct Provider(AdmittedForeign, ForeignStubTable);
impl Provider {
    fn load(s: &ForeignSpec) -> Self {
        let (a, t) = load_provider(s).unwrap();
        Self(a, t)
    }
    fn call(&mut self, name: &str, args: &[A<'_>]) -> Result<D, ForeignExecError> {
        let decl = self
            .0
            .source_declarations_ref()
            .iter()
            .find(|d| d.name == name)
            .unwrap();
        self.1.dispatch_dynamic(decl, args, &CancelFlag::new(false))
    }
    fn check(&mut self, name: &str, args: &[A<'_>], want: D) {
        assert_eq!(self.call(name, args).unwrap(), want, "{name}");
    }
}
#[test]
fn scalar_vectors() {
    for kind in ["c", "rust"] {
        let mut p = Provider::load(&spec(kind));
        for (e, g, want) in [
            (5.5, 7.25, 146.25),
            (6.5, 7.25, 151.25),
            (5.5, 8.25, 153.25),
        ] {
            p.check(
                "mix",
                &[
                    A::I64(1),
                    A::F32(2.5),
                    A::U32(3),
                    A::F64(4.25),
                    A::F32(e),
                    A::U64(6),
                    A::F64(g),
                ],
                D::PureWide(V::F64(want)),
            );
        }
        p.check(
            "ninth",
            &(1..=9).map(|i| A::F32(i as f32)).collect::<Vec<_>>(),
            D::PureWide(V::F32(285.)),
        );
        p.check(
            "spill",
            &[
                A::U64(1),
                A::U64(2),
                A::U64(3),
                A::U64(4),
                A::U64(5),
                A::U64(6),
                A::U64(7),
                A::F64(15.),
                A::U64(8),
                A::U64(9),
                A::F32(16.),
                A::U64(10),
                A::U64(11),
                A::U64(12),
                A::U64(13),
                A::U64(14),
            ],
            D::PureWide(V::U64(1496)),
        );
        p.check(
            "fps",
            &[
                A::F64(1.),
                A::F64(2.),
                A::F64(3.),
                A::F64(4.),
                A::F64(5.),
                A::F64(6.),
                A::F64(7.),
                A::F64(8.),
                A::F32(9.),
                A::U64(11),
                A::F64(10.),
            ],
            D::PureWide(V::F64(506.)),
        );
        let bits = [
            0xfffffffe00000001,
            0x40200000,
            3,
            0x4011000000000000,
            0x80000000,
            0x200000001,
            0x401d000000000000,
        ];
        for (i, want) in bits.into_iter().enumerate() {
            p.check(
                "lane",
                &[
                    A::I64(-8589934591),
                    A::F32(2.5),
                    A::U32(3),
                    A::F64(4.25),
                    A::F32(-0.),
                    A::U64(8589934593),
                    A::F64(7.25),
                    A::U32(i as u32),
                ],
                D::PureWide(V::U64(want)),
            );
        }
    }
}

#[test]
fn scalar_returns_and_limits() {
    use ace_av_core::foreign_exec::is_dynamic_admissible;
    use ace_foreign_contract::resource::{ResKind, ResOut, ResourceForm};
    for kind in ["c", "rust"] {
        let mut p = Provider::load(&spec(kind));
        p.check("version", &[], D::PureI32(1398));
        p.check("bits", &[A::U32(u32::MAX)], D::PureWide(V::U32(u32::MAX)));
        p.check("negate", &[A::I32(-123)], D::PureI32(123));
        p.check(
            "high",
            &[A::I64(-8589934591)],
            D::PureWide(V::I64(-8589934591)),
        );
        for b in [true, false] {
            p.check("truth", &[A::Bool(b)], D::PureBool(!b));
        }
        p.check("glyph", &[A::Char(0x1f680)], D::PureWide(V::Char('🚀')));
        let before = p.1.callee_count();
        for (name, arg, code) in [
            ("glyph", A::Char(0xd800), "foreign.char"),
            ("single", A::I32(1), "foreign.lane"),
        ] {
            let err = p.call(name, &[arg]).unwrap_err();
            assert!(
                matches!(&err,ForeignExecError::Reject(r) if r.code==code),
                "{err:?}"
            );
        }
        assert_eq!(p.1.callee_count(), before);
        if kind == "c" {
            assert!(
                matches!(p.call("invalid",&[]),Err(ForeignExecError::Reject(r)) if r.code=="foreign.char")
            );
        }
        for n in [0., -0., -1.25] {
            let D::PureWide(V::F32(x)) = p.call("single", &[A::F32(n as f32)]).unwrap() else {
                panic!("single")
            };
            let D::PureWide(V::F64(y)) = p.call("dbl", &[A::F64(n)]).unwrap() else {
                panic!("dbl")
            };
            assert_eq!(x.to_bits(), (n as f32).to_bits());
            assert_eq!(y.to_bits(), n.to_bits());
        }
        p.check("touch", &[A::U64(1 << 34)], D::PureWide(V::Unit));
        p.check("count", &[], D::PureWide(V::U64(1 << 34)));
        for (e, status, want) in [(5., 0, V::F64(15.)), (-1., -1, V::Unit)] {
            p.check(
                "checked",
                &[A::F64(1.), A::F64(2.), A::F64(3.), A::F64(4.), A::F64(e)],
                D::FallibleWide(status, want),
            );
        }
        let mut max =
            p.0.source_declarations_ref()
                .iter()
                .find(|d| d.name == "spill")
                .unwrap()
                .resource()
                .unwrap()
                .clone();
        assert!(is_dynamic_admissible(&max));
        max.params.push(ResKind::I32);
        assert!(!is_dynamic_admissible(&max));
        max.params.pop();
        max.form = ResourceForm::Fallible {
            ctx: None,
            out: Some(ResOut::U64),
        };
        assert!(!is_dynamic_admissible(&max));
        max.params.pop();
        assert!(is_dynamic_admissible(&max));
        max.wide_scalars = false;
        assert!(!is_dynamic_admissible(&max));
    }
}

#[test]
fn checked_source() {
    use ace_av::foreign_source::run_foreign_chain_primed;
    use ace_av_core::contract::{ExecOutcome, Value};
    for (kind, import) in [("c", "use.c scalar_c"), ("rust", "use.rs scalar_r")] {
        let s = spec(kind);
        let src = format!(
            r#"{import}
fn main() int {{
    let x = mix(1.to(i64), 2.5.to(f32), 3.to(u32), 4.25.to(f64), 5.5.to(f32), 6.to(u64), 7.25.to(f64))
    if x != 146.25.to(f64) {{ return -1 }}
    return version()
}}
"#
        );
        let run = |text: &str, caps: &[String]| {
            run_foreign_chain_primed(None, text, "main.at", caps, &s, &mut Default::default())
                .unwrap()
        };
        let caps = ["foreign.scalar".into(), "foreign.resource".into()];
        let (result, _) = run(&src, &caps).unwrap();
        assert!(
            matches!(
                result,
                ExecOutcome::Success {
                    value: Value::I32(1398),
                    ..
                }
            ),
            "{result:?}"
        );
        assert!(run(&src.replace("version()", "version(1)"), &caps).is_err());
        assert!(run(&src, &[]).is_err());
    }
}

// Observe loader references without keeping another dlopen handle alive.
fn mapped(path: &std::path::Path) -> bool {
    #[cfg(target_os = "linux")]
    {
        fs::read_to_string("/proc/self/maps")
            .unwrap()
            .lines()
            .any(|s| s.ends_with(path.to_str().unwrap()))
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        let wide = path
            .as_os_str()
            .encode_wide()
            .chain([0])
            .collect::<Vec<_>>();
        // SAFETY: live, NUL-terminated full path. Only query presence, never free or use the handle.
        unsafe {
            !windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(wide.as_ptr()).is_null()
        }
    }
}

#[test]
fn load_rejections_and_reload() {
    let base = spec("c");
    let src = PathBuf::from(&base.artifact_root);
    let desc = "scalar_c.descriptor.json";
    let template: Json = serde_json::from_slice(&fs::read(src.join(desc)).unwrap()).unwrap();
    let name = template["dll"].as_str().unwrap();
    let dir = std::env::temp_dir().join(format!("scalar-1398-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let dir = dir.canonicalize().unwrap();
    let s = ForeignSpec {
        artifact_root: dir.to_str().unwrap().into(),
        ..base
    };
    let path = dir.join(name);
    let install = |folder: &str| {
        let mut d = template.clone();
        fs::copy(src.join(folder).join(name), &path).unwrap();
        d["artifact_sha256"] =
            ace_core::runtime_contract::sha256_hex(&fs::read(&path).unwrap()).into();
        fs::write(dir.join(desc), d.to_string()).unwrap();
        d
    };
    let reject = |d: Json, code: &str, detail: &str| {
        fs::write(dir.join(desc), d.to_string()).unwrap();
        let error = load_provider(&s).err().expect("must reject");
        assert_eq!(error["code"], code, "{error}");
        assert!(
            error["message"].as_str().unwrap().contains(detail),
            "{error}"
        );
        assert!(!mapped(&path), "leaked provider on {error}");
    };
    let mut d = install(".");
    let mut unknown = s.clone();
    unknown.kind = "unknown".to_string();
    d["kind"] = "unknown".into();
    fs::write(dir.join(desc), d.to_string()).unwrap();
    assert_eq!(
        load_provider(&unknown).err().unwrap()["code"],
        "foreign.kind"
    );
    assert!(!mapped(&path));
    let mut d = template.clone();
    d["provider"] = "unknown".into();
    reject(d, "foreign.prepared", "identity");
    let mut d = template.clone();
    d["artifact_sha256"] = "0".repeat(64).into();
    reject(d, "foreign.artifact", "sha");
    let mut d = template.clone();
    d["dll"] = "../other.so".into();
    reject(d, "foreign.artifact", "other.so");
    #[cfg(target_os = "linux")]
    {
        use base64::{engine::general_purpose::STANDARD, Engine};
        let mut d = template.clone();
        let mut manual: Json = serde_json::from_slice(
            &STANDARD
                .decode(d["manifest_b64"].as_str().unwrap())
                .unwrap(),
        )
        .unwrap();
        manual["target"] = "x86_64-pc-windows-msvc".into();
        manual["callconv"] = "windows-x64".into();
        d["manifest_b64"] = STANDARD.encode(manual.to_string()).into();
        reject(d, "foreign.manifest", "does not match host");
        let mut bytes = fs::read(&path).unwrap();
        bytes[18..20].copy_from_slice(
            &if cfg!(target_arch = "aarch64") {
                62u16
            } else {
                183
            }
            .to_le_bytes(),
        );
        fs::write(&path, &bytes).unwrap();
        let mut d = template.clone();
        d["artifact_sha256"] = ace_core::runtime_contract::sha256_hex(&bytes).into();
        reject(d, "foreign.target", "machine");
    }
    reject(install("partial"), "foreign.load", "ninth");
    reject(
        install("missing"),
        "foreign.load",
        if cfg!(windows) {
            "LoadLibrary"
        } else {
            "missing_dependency_1398"
        },
    );
    install(".");
    let mut a = Provider::load(&s);
    a.check("count", &[], D::PureWide(V::U64(0)));
    let mut b = Provider::load(&s);
    assert!(mapped(&path));
    a.check("version", &[], D::PureI32(1398));
    a.check("touch", &[A::U64(7)], D::PureWide(V::Unit));
    drop(a);
    assert!(mapped(&path));
    b.check("count", &[], D::PureWide(V::U64(7)));
    drop(b);
    assert!(!mapped(&path));
    install("v2");
    let mut v2 = Provider::load(&s);
    v2.check("version", &[], D::PureI32(2398));
    v2.check("count", &[], D::PureWide(V::U64(0)));
    drop(v2);
    assert!(!mapped(&path));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn process_abi_matches_native() {
    use ace_foreign_contract::plan::ProviderAbi as Abi;
    use ace_native::mn_target::TargetDesc as Target;
    for (target, abi, external) in [
        (Target::WINDOWS_X86_64, Abi::Win64, "win64"),
        (Target::LINUX_X86_64, Abi::SysV, "sysv"),
        (Target::LINUX_AARCH64, Abi::Aapcs64, "aapcs64"),
    ] {
        assert_eq!(Abi::for_target(target.triple()), Some(abi));
        assert_eq!(abi.target(), target.triple());
        assert_eq!(target.external_c_abi(), external);
        if abi != Abi::Win64 {
            assert_eq!(abi.elf_machine(), Some(target.elf_machine()));
        }
    }
    // A new triple alone must never admit old Win64-only prototypes.
    use base64::{engine::general_purpose::STANDARD, Engine};
    let d: Json =
        serde_json::from_slice(&fs::read(root().join("scalar_c.descriptor.json")).unwrap())
            .unwrap();
    let mut m: ace_foreign_contract::manual::ManualManifest = serde_json::from_slice(
        &STANDARD
            .decode(d["manifest_b64"].as_str().unwrap())
            .unwrap(),
    )
    .unwrap();
    m.target = Abi::Aapcs64.target().into();
    m.callconv = Abi::Aapcs64.callconv().into();
    m.validate().unwrap();
    let sig = m.facts.functions[0].resource.as_mut().unwrap();
    sig.params[0] = ace_foreign_contract::resource::ResKind::ViewText;
    sig.validate().unwrap();
    m.validate().unwrap();
    let sig = m.facts.functions[0].resource.as_mut().unwrap();
    sig.noescape = true;
    sig.params[0] = ace_foreign_contract::resource::ResKind::Callback { ctx: false };
    sig.validate().unwrap();
    assert!(m.validate().unwrap_err().contains("AAPCS64"));
    assert_eq!(Abi::for_target("x86_64-unknown-linux-musl"), None);
    let expected = if cfg!(windows) {
        Abi::Win64
    } else if cfg!(target_arch = "aarch64") {
        Abi::Aapcs64
    } else {
        Abi::SysV
    };
    assert_eq!(Abi::current(), Some(expected));
}

#[test]
fn rust_stamp_and_image_lifetime() {
    let mut s = spec("rust");
    let src = PathBuf::from(&s.artifact_root);
    let desc = "scalar_r.descriptor.json";
    let mut d: Json = serde_json::from_slice(&fs::read(src.join(desc)).unwrap()).unwrap();
    let dir = std::env::temp_dir().join(format!("scalar-rust-1398-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let dir = dir.canonicalize().unwrap();
    fs::create_dir(dir.join("out")).unwrap();
    s.artifact_root = dir.to_str().unwrap().into();
    let image = PathBuf::from("out").join(d["dll"].as_str().unwrap());
    let path = dir.join(&image);
    fs::copy(src.join(&image), &path).unwrap();
    #[cfg(windows)]
    fs::copy(
        src.join("out/scalar_r.dll.lib"),
        dir.join("out/scalar_r.dll.lib"),
    )
    .unwrap();
    fs::write(dir.join(desc), d.to_string()).unwrap();
    assert_eq!(load_provider(&s).err().unwrap()["code"], "foreign.prepared");
    assert!(!mapped(&path));
    let stamp = "out/f0-build-stamp.txt";
    fs::copy(src.join(stamp), dir.join(stamp)).unwrap();
    d["artifact_sha256"] = "0".repeat(64).into();
    fs::write(dir.join(desc), d.to_string()).unwrap();
    assert_eq!(load_provider(&s).err().unwrap()["code"], "foreign.artifact");
    assert!(!mapped(&path));
    fs::copy(src.join(desc), dir.join(desc)).unwrap();
    let mut p = Provider::load(&s);
    assert!(mapped(&path));
    p.check("version", &[], D::PureI32(1398));
    drop(p);
    assert!(!mapped(&path));
    fs::remove_dir_all(dir).unwrap();
}
