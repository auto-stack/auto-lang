//! Explicit integration lane. Prepare the two libraries and consumers with
//! prepare_1403 before running. No test invokes a compiler or linker.
#![cfg(all(
    target_os = "linux",
    target_env = "gnu",
    any(target_arch = "aarch64", target_arch = "x86_64")
))]
#[path = "plan1403/inputs.rs"]
mod inputs;

use ace_av::foreign_source::{load_provider, run_foreign_chain_primed, ForeignSpec};
use ace_av_core::{
    av::CancelFlag,
    contract::{ExecOutcome, Value},
    foreign_exec::{CVal::*, DynamicArg as A, ForeignDispatch as D, ForeignExecError},
};
use ace_foreign_contract::{
    plan::ProviderAbi,
    resource::{CFieldType, ResKind},
};
use std::{fs, path::PathBuf, process::Command};

fn root() -> PathBuf {
    let root = PathBuf::from(
        std::env::var_os("AV_AGG_FIXTURES").expect("run prepare_1403 and set AV_AGG_FIXTURES"),
    )
    .canonicalize()
    .unwrap();
    let meta: serde_json::Value =
        serde_json::from_slice(&fs::read(root.join("fixture.json")).unwrap()).unwrap();
    assert_eq!(
        meta["source"],
        inputs::identity(),
        "stale aggregate fixtures"
    );
    assert_eq!(meta["target"], ProviderAbi::current().unwrap().target());
    let files = meta["files"].as_object().unwrap();
    for key in [
        "./libagg_c.so",
        "out/libagg_r.so",
        "./from_rust",
        "out/from_c",
        "./agg_c.descriptor.json",
        "./agg_r.descriptor.json",
    ] {
        assert!(files.contains_key(key), "missing {key}");
    }
    for (file, digest) in files {
        assert_eq!(
            ace_core::runtime_contract::sha256_hex(&fs::read(root.join(file)).unwrap()),
            *digest,
            "{file}"
        );
    }
    root
}
fn spec(kind: &str) -> ForeignSpec {
    ForeignSpec {
        kind: kind.into(),
        provider: if kind == "c" { "agg_c" } else { "agg_r" }.into(),
        artifact_root: root().to_str().unwrap().into(),
    }
}

#[test]
fn typed_consumers() {
    let dir = root();
    for (path, label) in [("from_rust", "Rust->C"), ("out/from_c", "C->Rust")] {
        let r = Command::new(dir.join(path))
            .env_remove("LD_LIBRARY_PATH")
            .output()
            .unwrap();
        assert!(r.status.success(), "{path} {r:?}");
        assert_eq!(
            String::from_utf8(r.stdout).unwrap().trim(),
            format!("{label} 6")
        );
    }
}

#[test]
fn checked_table_and_layout_identity() {
    for kind in ["c", "rust"] {
        let (a, mut table) = load_provider(&spec(kind)).unwrap();
        let decl = |name: &str| {
            a.source_declarations_ref()
                .iter()
                .find(|d| d.name == name)
                .unwrap()
        };
        let cancel = CancelFlag::new(false);
        let mut changed = decl("bump").clone();
        let sig = changed.function.resource.as_mut().unwrap();
        let ResKind::RecVal(def) = &mut sig.params[0] else {
            panic!()
        };
        def.fields[0].1 = CFieldType::F64;
        sig.validate().unwrap();
        let altered = Struct(vec![F64(1.), U8(2), U8(3)]);
        assert!(
            matches!(table.dispatch_dynamic(&changed,&[A::RecVal(&altered)],&cancel),
            Err(ForeignExecError::Reject(e)) if e.code=="foreign.signature")
        );
        assert!(table
            .dispatch_dynamic(decl("bump"), &[A::I32(0)], &cancel)
            .is_err());
        assert!(table
            .dispatch_dynamic(decl("bump"), &[A::RecVal(&altered)], &cancel)
            .is_err());
        assert_eq!(table.callee_count(), 0);

        let mut check = |name: &str, args: &[A<'_>], expected| {
            assert_eq!(
                table.dispatch_dynamic(decl(name), args, &cancel).unwrap(),
                D::PureRecVal(Struct(expected)),
                "{kind} {name}"
            );
        };
        check(
            "bump",
            &[A::RecVal(&Struct(vec![U8(10), U8(20), U8(30)]))],
            vec![U8(11), U8(22), U8(33)],
        );
        let trio = Struct(vec![F32(1.), F32(2.), F32(4.)]);
        check(
            "rotate",
            &[A::RecVal(&trio), A::F32(1.5)],
            vec![F32(5.5), F32(-0.5), F32(3.)],
        );
        let pair = |x, y| Struct(vec![F64(x), F64(y)]);
        let quad = Struct(vec![pair(1., 2.), pair(4., 8.)]);
        check(
            "swapq",
            &[A::I32(3), A::RecVal(&quad), A::F64(2.5)],
            vec![pair(10.5, 1.), pair(5., 4.)],
        );
        check(
            "mixed",
            &[
                A::RecVal(&Struct(vec![F64(1.25), I64(-7)])),
                A::I64(5),
                A::F64(3.25),
            ],
            vec![F64(4.5), I64(-12)],
        );
        let large = Struct(vec![U64(11), U64(22), U64(33)]);
        check(
            "big",
            &[A::U64(2), A::RecVal(&large), A::U64(5)],
            vec![U64(35), U64(110), U64(18)],
        );
        check(
            "pressure",
            &[
                A::F64(1.),
                A::F64(2.),
                A::F64(3.),
                A::F64(4.),
                A::F64(5.),
                A::F64(6.),
                A::F64(7.),
                A::RecVal(&trio),
                A::F64(8.),
            ],
            vec![F64(29.), F64(34.)],
        );
        assert_eq!(table.callee_count(), 6);
    }
}

const PROGRAM: &str = r#"
type Small3 { a u8; b u8; c u8 }
type Trio { x f32; y f32; z f32 }
type Pair { a f64; b f64 }
type Quad { lo Pair; hi Pair }
type Mix { x f64; n i64 }
type Large { a u64; b u64; c u64 }
fn main() int {
    let s = bump(Small3(10.to(u8), 20.to(u8), 30.to(u8)))
    if s.a != 11.to(u8) || s.b != 22.to(u8) || s.c != 33.to(u8) { return -1 }
    let t = Trio(1.0.to(f32), 2.0.to(f32), 4.0.to(f32))
    let r = rotate(t, 1.5.to(f32))
    if r.x != 5.5.to(f32) || r.y != (-0.5).to(f32) || r.z != 3.0.to(f32) { return -2 }
    let q = swapq(3, Quad(Pair(1.0.to(f64), 2.0.to(f64)), Pair(4.0.to(f64), 8.0.to(f64))), 2.5.to(f64))
    if q.lo.a != 10.5.to(f64) || q.lo.b != 1.0.to(f64) || q.hi.a != 5.0.to(f64) || q.hi.b != 4.0.to(f64) { return -3 }
    let m = mixed(Mix(1.25.to(f64), (-7).to(i64)), 5.to(i64), 3.25.to(f64))
    if m.x != 4.5.to(f64) || m.n != (-12).to(i64) { return -4 }
    let l = big(2.to(u64), Large(11.to(u64),22.to(u64),33.to(u64)),5.to(u64))
    if l.a != 35.to(u64) || l.b != 110.to(u64) || l.c != 18.to(u64) { return -5 }
    let p = pressure(1.0.to(f64),2.0.to(f64),3.0.to(f64),4.0.to(f64),5.0.to(f64),6.0.to(f64),7.0.to(f64),t,8.0.to(f64))
    if p.a != 29.0.to(f64) || p.b != 34.0.to(f64) { return -6 }
    return 1403
}
"#;

#[test]
fn checked_source() {
    for (kind, import) in [("c", "use.c agg_c"), ("rust", "use.rs agg_r")] {
        let spec = spec(kind);
        let src = format!("{import}\n{PROGRAM}");
        let run = |text: &str, caps: &[String]| {
            run_foreign_chain_primed(None, text, "main.at", caps, &spec, &mut Default::default())
                .unwrap()
        };
        let caps = ["foreign.scalar".into(), "foreign.resource".into()];
        let (out, _) = run(&src, &caps).unwrap();
        assert!(
            matches!(
                out,
                ExecOutcome::Success {
                    value: Value::I32(1403),
                    ..
                }
            ),
            "{kind} {out:?}"
        );
        assert!(run(&src.replace("rotate(t,", "rotate(s,"), &caps).is_err());
        assert!(run(&src, &[]).is_err());
    }
}

// Check the real static producer on Spark without executing an x64 binary.
#[test]
fn sysv_native_object() {
    use ace_foreign_contract::manual::HostAuthority;
    use auto_bindgen::c_import as c;
    let environment = |abi: ProviderAbi| {
        let header = inputs::HEADER.replace("TARGET", abi.target());
        let digest = ace_foreign_contract::blake3_hex(header.as_bytes());
        let entries = c::parse_annotations(&header).unwrap();
        let decls = header
            .lines()
            .filter(|l| !l.starts_with('#') && !l.starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        let mut m = c::to_manual_manifest(
            "agg_c",
            &entries,
            &c::parse_declarations(&decls),
            "agg-c/1",
            &digest,
        )
        .unwrap();
        m.target = abi.target().into();
        m.callconv = abi.callconv().into();
        let auth = HostAuthority {
            review_id: m.review_id.clone(),
            contract_digest: m.contract_digest().unwrap(),
            provider: m.provider.clone(),
            provider_digest: digest,
            header_digest: m.header_digest.clone(),
            physical_table_digest: m.physical_table_digest.clone(),
            target: m.target.clone(),
            capabilities: m.facts.capabilities.iter().cloned().collect(),
            available_symbols: m.facts.functions.iter().map(|f| f.symbol.clone()).collect(),
            binding_generation: 1,
        };
        m.admit(&auth).unwrap()
    };
    let admitted = environment(ProviderAbi::SysV);
    let arm = environment(ProviderAbi::Aapcs64);
    let src = format!("use.c agg_c\n{PROGRAM}");
    let mut session = ace_source_query::SourceQuerySession::new("agg", "main");
    let (_, units) = ace_native::foreign_lower::compile_source_units(
        &src,
        "main.at",
        &["foreign.scalar".into(), "foreign.resource".into()],
        &admitted,
        &mut session,
    )
    .unwrap();
    assert!(!units.is_empty());
    assert!(matches!(
        ace_native::emit::emit_language_foreign_unit_elf_with(&units[0], Some(&arm), false),
        Err(ace_native::MnError::Unsupported("foreign.target", _))
    ));
    let mut bytes = Vec::new();
    for unit in units {
        let obj =
            ace_native::emit::emit_language_foreign_unit_elf_with(&unit, Some(&admitted), false)
                .unwrap();
        assert_eq!(&obj.bytes[..4], b"\x7fELF");
        assert_eq!(&obj.bytes[18..20], &62u16.to_le_bytes());
        bytes.extend(obj.bytes);
    }
    for name in ["bump", "rotate", "swapq", "mixed", "big", "pressure"] {
        assert!(
            bytes.windows(name.len()).any(|s| s == name.as_bytes()),
            "{name}"
        );
    }
}

#[test]
fn aapcs64_native_object() {
    use ace_foreign_contract::manual::HostAuthority;
    use auto_bindgen::c_import as c;
    let environment = |abi: ProviderAbi| {
        let header = inputs::HEADER.replace("TARGET", abi.target());
        let digest = ace_foreign_contract::blake3_hex(header.as_bytes());
        let entries = c::parse_annotations(&header).unwrap();
        let decls = header
            .lines()
            .filter(|l| !l.starts_with('#') && !l.starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        let mut m = c::to_manual_manifest(
            "agg_c",
            &entries,
            &c::parse_declarations(&decls),
            "agg-c/1",
            &digest,
        )
        .unwrap();
        m.target = abi.target().into();
        m.callconv = abi.callconv().into();
        let auth = HostAuthority {
            review_id: m.review_id.clone(),
            contract_digest: m.contract_digest().unwrap(),
            provider: m.provider.clone(),
            provider_digest: digest,
            header_digest: m.header_digest.clone(),
            physical_table_digest: m.physical_table_digest.clone(),
            target: m.target.clone(),
            capabilities: m.facts.capabilities.iter().cloned().collect(),
            available_symbols: m.facts.functions.iter().map(|f| f.symbol.clone()).collect(),
            binding_generation: 1,
        };
        m.admit(&auth).unwrap()
    };
    let arm = environment(ProviderAbi::Aapcs64);
    let sysv = environment(ProviderAbi::SysV);
    let src = format!("use.c agg_c\n{PROGRAM}");
    let mut session = ace_source_query::SourceQuerySession::new("agg", "main");
    let (_, units) = ace_native::foreign_lower::compile_source_units(
        &src,
        "main.at",
        &["foreign.scalar".into(), "foreign.resource".into()],
        &arm,
        &mut session,
    )
    .unwrap();
    assert!(!units.is_empty());
    assert!(matches!(
        ace_native::emit::emit_arm_language_foreign_unit_elf_with(&units[0], Some(&sysv), false),
        Err(ace_native::MnError::Unsupported("foreign.target", _))
    ));
    let mut bytes = Vec::new();
    for unit in units {
        let obj =
            ace_native::emit::emit_arm_language_foreign_unit_elf_with(&unit, Some(&arm), false)
                .unwrap();
        assert_eq!(&obj.bytes[..4], b"\x7fELF");
        assert_eq!(&obj.bytes[18..20], &183u16.to_le_bytes());
        bytes.extend(obj.bytes);
    }
    for name in ["bump", "rotate", "swapq", "mixed", "big", "pressure"] {
        assert!(
            bytes.windows(name.len()).any(|s| s == name.as_bytes()),
            "{name}"
        );
    }
}
