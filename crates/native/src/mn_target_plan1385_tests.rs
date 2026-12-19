//! PLAN-1385 (M3.5 S3a) · target identity, admission and cache isolation.
//!
//! Every case drives a real entry — the description, the ISA door, the
//! support-object door, the Linux build doors, the unit cache on a real
//! `ManagedStore` — and asserts what tells a failure apart from a pass.
//! A fact about the BUILD (which Cranelift backends were compiled in) is
//! recorded with `eprintln!` and never asserted as a fixed value.

use super::*;
use crate::cache::{self, CoffMeta, LinkManifest};
use crate::config::{
    ELF_UNIT_LAYER, MN_ABI, MN_ABI_LINUX, MN_RUNTIME_TAG, MN_RUNTIME_TAG_LINUX, MN_TARGET,
    MN_TARGET_LINUX, PRODUCER_ID,
};
use crate::mn_target::{
    MnOsTarget, ObjectFormat, TargetArch, TargetLevel, TargetOs, TargetReject, TargetStage,
};
use ace_artifacts::codec::ChunkKind;
use ace_artifacts::identity::QueryKey;
use ace_artifacts::store::{ManagedStore, PutRequest};
use cranelift_codegen::isa::CallConv;
use std::path::{Path, PathBuf};

/// One ordinary Auto source; every real-object case compiles the same text.
const SRC: &str = "fn main() int {\n    print(\"plan1385\\n\")\n    return 42\n}\n";

fn console_units() -> Vec<ace_av_core::mir::MirModule> {
    let mir = crate::console::console_compile(SRC, "d_main").expect("compile");
    crate::console::console_authorize(&mir, &["console.stdout".into()])
        .expect("authorize console.stdout");
    ace_av::cache::split_units(&mir).expect("split units")
}

fn temp_dir(tag: &str) -> PathBuf {
    static SEQ: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!(
        "plan1385-{tag}-{}-{}",
        std::process::id(),
        SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn elf_machine(bytes: &[u8]) -> u16 {
    u16::from_le_bytes([bytes[18], bytes[19]])
}

/// A GNU `ar` archive of `(name, body)` members — the shape of a staticlib.
fn archive(members: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = b"!<arch>\n".to_vec();
    for (name, body) in members {
        let header = format!(
            "{name:<16}{:<12}{:<6}{:<6}{:<8}{:<10}`\n",
            "",
            "",
            "",
            "",
            body.len()
        );
        assert_eq!(header.len(), 60, "ar member header is 60 bytes");
        out.extend_from_slice(header.as_bytes());
        out.extend_from_slice(body);
        if body.len() % 2 == 1 {
            out.push(b'\n');
        }
    }
    out
}

fn write(path: &Path, bytes: &[u8]) {
    std::fs::write(path, bytes).expect("write file");
}

/// The refusal of a result whose product type is not `Debug` (an ISA is a
/// trait object): never turns an unexpected product into a formatted value.
fn refused<T>(result: Result<T, crate::MnError>) -> crate::MnError {
    match result {
        Ok(_) => panic!("expected a refusal, got a product"),
        Err(err) => err,
    }
}

// ---- V-01 · the two delivered targets keep their contract -----------------

#[test]
fn plan1385_v01_legacy_targets_keep_their_frozen_fields_and_map_exactly() {
    // The published identity constants, pinned as literals.
    assert_eq!(MN_TARGET, "x86_64-pc-windows-msvc");
    assert_eq!(MN_ABI, "msvc-x64/priv-i32-bool-v1");
    assert_eq!(MN_RUNTIME_TAG, "trace=hir.test.trace.v1,trapexit=70");
    assert_eq!(MN_TARGET_LINUX, "x86_64-unknown-linux-gnu");
    assert_eq!(MN_ABI_LINUX, "sysv-x64/priv-i32-bool-v1");
    assert_eq!(
        MN_RUNTIME_TAG_LINUX,
        "trace=hir.test.trace.v1,trapexit=70,exit=exit_group-raw"
    );
    // The legacy enum stays closed: a target that is not delivered never
    // enters it, so the old `== LinuxGnu` branches can never meet it.
    assert_eq!(MnOsTarget::ALL, [MnOsTarget::WinMsvc, MnOsTarget::LinuxGnu]);

    let pins = [
        (
            MnOsTarget::WinMsvc,
            TargetDesc::WINDOWS_X86_64,
            "x86_64-pc-windows-msvc",
            "msvc-x64/priv-i32-bool-v1",
            "trace=hir.test.trace.v1,trapexit=70",
            CallConv::WindowsFastcall,
            "ExitProcess",
            crate::config::START_SYMBOL,
            ObjectFormat::Coff,
            "win64",
        ),
        (
            MnOsTarget::LinuxGnu,
            TargetDesc::LINUX_X86_64,
            "x86_64-unknown-linux-gnu",
            "sysv-x64/priv-i32-bool-v1",
            "trace=hir.test.trace.v1,trapexit=70,exit=exit_group-raw",
            CallConv::SystemV,
            "mn_exit",
            crate::config::LINUX_START_TRAMPOLINE,
            ObjectFormat::Elf,
            "sysv",
        ),
    ];
    for (legacy, desc, triple, abi, runtime, conv, exit, entry, format, external) in pins {
        // The legacy accessors are what they were.
        assert_eq!(legacy.triple(), triple);
        assert_eq!(legacy.abi_tag(), abi);
        assert_eq!(legacy.runtime_tag(), runtime);
        assert_eq!(legacy.call_conv(), conv);
        assert_eq!(legacy.exit_import(), exit);
        assert_eq!(legacy.link_entry(), entry);
        assert_eq!(legacy.is_elf(), format == ObjectFormat::Elf);
        // …and the description is exactly that target, from either side.
        assert_eq!(TargetDesc::for_target(legacy), desc);
        assert_eq!(legacy.desc(), desc);
        assert_eq!(desc.legacy(), Some(legacy));
        assert_eq!(TargetDesc::parse(legacy.triple()), Ok(desc));
        assert_eq!(desc.triple(), triple);
        assert_eq!(desc.abi_tag(), abi);
        assert_eq!(desc.runtime_tag(), runtime);
        assert_eq!(desc.object_format(), format);
        assert_eq!(desc.external_c_abi(), external);
        assert_eq!(desc.arch(), TargetArch::X86_64);
        assert_eq!(desc.elf_machine(), 62);
        assert_eq!(desc.coff_machine(), 0x8664);
        assert_eq!(desc.isa_feature(), "x86");
        for stage in [
            TargetStage::Objects,
            TargetStage::Executable,
            TargetStage::Runtime,
        ] {
            assert_eq!(desc.level(stage), TargetLevel::Delivered);
            assert_eq!(desc.require(stage), Ok(()));
        }
    }
    assert_eq!(TargetDesc::ALL.len(), 3);
}

#[test]
fn plan1385_v01_legacy_isa_doors_and_real_objects_are_unchanged() {
    use cranelift_codegen::settings::OptLevel;
    for (legacy, desc) in [
        (MnOsTarget::WinMsvc, TargetDesc::WINDOWS_X86_64),
        (MnOsTarget::LinuxGnu, TargetDesc::LINUX_X86_64),
    ] {
        let want: Triple = legacy.triple().parse().unwrap();
        // The real ISA doors: legacy and description agree, flags are the
        // frozen contract pair, and Cranelift's own default convention for
        // the triple is the one the legacy target names.
        let via_legacy = crate::emit::make_isa_for(legacy).expect("legacy ISA door");
        let via_desc = crate::emit::make_isa_for_target(desc).expect("description ISA door");
        for isa in [&via_legacy, &via_desc] {
            assert_eq!(isa.triple(), &want);
            assert_eq!(isa.flags().opt_level(), OptLevel::None);
            assert!(!isa.flags().is_pic());
            assert_eq!(isa.frontend_config().default_call_conv, legacy.call_conv());
        }
    }
    let speed = crate::emit::make_isa_speed().expect("speed ISA door");
    assert_eq!(speed.flags().opt_level(), OptLevel::Speed);
    assert_eq!(
        speed.triple(),
        &"x86_64-pc-windows-msvc".parse::<Triple>().unwrap()
    );

    // The real object emitters still produce each target's machine code.
    let units = console_units();
    let unit = &units[0];
    let coff = crate::emit::emit_console_unit_coff(unit).expect("COFF unit");
    assert_eq!(
        u16::from_le_bytes([coff.bytes[0], coff.bytes[1]]),
        0x8664,
        "COFF x86-64 machine"
    );
    let elf = crate::emit::emit_console_unit_elf(unit).expect("ELF unit");
    assert!(elf.bytes.starts_with(b"\x7fELF"));
    assert_eq!(elf_machine(&elf.bytes), 62, "EM_X86_64");
    assert_ne!(elf.bytes, coff.bytes, "ELF and COFF units differ");
    // The support-object door: the description path is the legacy path.
    let legacy = crate::linux_support::emit_linux_support_object().expect("legacy support object");
    let described = crate::linux_support::emit_linux_support_object_for(TargetDesc::LINUX_X86_64)
        .expect("described support object");
    assert_eq!(legacy, described);
    assert_eq!(elf_machine(&legacy), 62, "support object is EM_X86_64");
}

/// One unit of the ordinary-language lane — the unit kind the Windows
/// driver actually caches (`incremental.rs` / `driver.rs`: a lowered
/// language module, `split_units`, `emit_language_unit_coff_with`).
fn language_units() -> Vec<ace_av_core::mir::MirModule> {
    let src = "fn main() int { return 42 }";
    let checked =
        crate::driver::compile_language(src, "mn.at", &[]).expect("compile language source");
    let module =
        ace_lowering::lower_checked_auto_language(checked.checked(), "d_main", 7).expect("lower");
    ace_av::cache::split_units(&module).expect("split units")
}

#[test]
fn plan1385_v01_windows_unit_lane_still_round_trips_its_product() {
    let units = language_units();
    let unit = &units[0];
    let coff = crate::emit::emit_language_unit_coff_with(unit, false).expect("COFF unit");
    assert_eq!(
        u16::from_le_bytes([coff.bytes[0], coff.bytes[1]]),
        0x8664,
        "COFF x86-64 machine"
    );
    let meta = CoffMeta::for_unit(unit, cache::unit_fp_for(unit)).expect("COFF meta");
    assert_eq!(meta.target, MN_TARGET);
    assert_eq!(meta.abi, MN_ABI);
    assert_eq!(meta.runtime, MN_RUNTIME_TAG);
    // A COFF target has no ELF unit meta.
    let err =
        CoffMeta::for_unit_elf_target(unit, "plan1385-coff".into(), TargetDesc::WINDOWS_X86_64)
            .unwrap_err();
    assert!(
        matches!(err, crate::MnError::Unsupported("target", _)),
        "{err:?}"
    );

    let dir = temp_dir("coff-lane");
    {
        let store = ManagedStore::open(&dir).expect("open store");
        assert!(cache::get_unit_coff(&store, &meta)
            .expect("cold lookup")
            .is_none());
        cache::put_unit_coff(&store, Some("plan1385"), &meta, &coff.bytes).expect("put");
    }
    {
        let store = ManagedStore::open_existing(&dir).expect("reopen store");
        assert_eq!(
            cache::get_unit_coff(&store, &meta)
                .expect("warm lookup")
                .as_deref(),
            Some(&coff.bytes[..])
        );
    }
    std::fs::remove_dir_all(dir).expect("cleanup");
}

// ---- V-02 · the third target is identified, distinct, and refused ---------

#[test]
fn plan1385_v02_aarch64_is_identified_and_distinct() {
    let arm = TargetDesc::parse("aarch64-unknown-linux-gnu").expect("admitted");
    assert_eq!(arm, TargetDesc::LINUX_AARCH64);
    assert_eq!(arm.triple(), "aarch64-unknown-linux-gnu");
    assert_eq!(arm.triple(), crate::config::MN_TARGET_LINUX_AARCH64);
    assert_eq!(arm.arch(), TargetArch::Aarch64);
    assert_eq!(arm.os(), TargetOs::Linux);
    assert_eq!(arm.object_format(), ObjectFormat::Elf);
    assert_eq!(arm.elf_machine(), 183, "EM_AARCH64");
    assert_eq!(arm.coff_machine(), 0xAA64);
    assert_eq!(arm.isa_feature(), "arm64");
    // External C ABI and mn-private carriers are listed apart.
    assert_eq!(arm.external_c_abi(), "aapcs64");
    assert_eq!(arm.abi_tag(), crate::config::MN_ABI_LINUX_AARCH64);
    assert_eq!(arm.abi_tag(), "aapcs64/priv-i32-bool-v1");
    assert_eq!(
        arm.runtime_tag(),
        crate::config::MN_RUNTIME_TAG_LINUX_AARCH64
    );
    // It is not a legacy target: no fallback lane exists for it.
    assert_eq!(arm.legacy(), None);
    for stage in [
        TargetStage::Objects,
        TargetStage::Executable,
        TargetStage::Runtime,
    ] {
        assert_eq!(arm.level(stage), TargetLevel::IdentifiedOnly);
    }
    // Every pair of admitted targets differs in identity and CPU/format.
    for pair in [
        (TargetDesc::WINDOWS_X86_64, TargetDesc::LINUX_X86_64),
        (TargetDesc::WINDOWS_X86_64, arm),
        (TargetDesc::LINUX_X86_64, arm),
    ] {
        let identity = |t: TargetDesc| (t.triple(), t.abi_tag(), t.runtime_tag());
        assert_ne!(identity(pair.0), identity(pair.1));
        assert!(
            pair.0.elf_machine() != pair.1.elf_machine()
                || pair.0.object_format() != pair.1.object_format()
        );
    }
    // Same OS and external-ABI family as x86-64 Linux is NOT the same
    // external calling rule, and "Linux" is not "x86".
    assert_eq!(arm.os(), TargetDesc::LINUX_X86_64.os());
    assert_eq!(
        arm.object_format(),
        TargetDesc::LINUX_X86_64.object_format()
    );
    assert_ne!(
        arm.external_c_abi(),
        TargetDesc::LINUX_X86_64.external_c_abi()
    );
    assert_ne!(arm.elf_machine(), TargetDesc::LINUX_X86_64.elf_machine());
}

#[test]
fn plan1385_v02_undelivered_stages_are_refused_by_triple_and_stage() {
    let arm = TargetDesc::LINUX_AARCH64;
    for stage in [
        TargetStage::Objects,
        TargetStage::Executable,
        TargetStage::Runtime,
    ] {
        let (what, route) = stage.handoff();
        let err = arm.require(stage).unwrap_err();
        assert!(
            matches!(&err, crate::MnError::Unsupported("target", m)
                if m.contains(arm.triple()) && m.contains(what) && m.contains(route)),
            "{err:?}"
        );
        assert_eq!(err.code(), "mn.unsupported.target");
    }
}

#[test]
fn plan1385_v02_unknown_or_malformed_requests_are_refused_by_name() {
    let long = format!("x86_64-{}-linux-gnu", "a".repeat(50));
    assert!(long.len() > 64);
    let cases: &[(&str, TargetReject)] = &[
        ("", TargetReject::HostDefault(String::new())),
        ("host", TargetReject::HostDefault("host".into())),
        ("default", TargetReject::HostDefault("default".into())),
        ("native", TargetReject::HostDefault("native".into())),
        ("local", TargetReject::HostDefault("local".into())),
        // Truncated triples never pick up a default for the missing fields.
        ("x86_64", TargetReject::Malformed(String::new())),
        ("x86_64-pc", TargetReject::Malformed(String::new())),
        ("x86_64-pc-windows", TargetReject::Malformed(String::new())),
        (
            "x86_64--windows-msvc",
            TargetReject::Malformed(String::new()),
        ),
        ("x86_64-pc-windows-", TargetReject::Malformed(String::new())),
        (
            "x86_64-apple-darwin",
            TargetReject::Malformed(String::new()),
        ),
        (
            "x86_64-pc-windows-msvc-debug",
            TargetReject::Malformed(String::new()),
        ),
        (
            " x86_64-pc-windows-msvc",
            TargetReject::Malformed(String::new()),
        ),
        (
            "x86_64-pc-windows-msvc\n",
            TargetReject::Malformed(String::new()),
        ),
        (long.as_str(), TargetReject::Malformed(String::new())),
        (
            "x86_64-pc-windows-msvc\u{00e9}",
            TargetReject::Malformed(String::new()),
        ),
        // A CPU this backend cannot describe.
        (
            "X86_64-PC-WINDOWS-MSVC",
            TargetReject::UnknownArchitecture(String::new()),
        ),
        (
            "riscv64-unknown-linux-gnu",
            TargetReject::UnknownArchitecture(String::new()),
        ),
        (
            "arm-unknown-linux-gnueabihf",
            TargetReject::UnknownArchitecture(String::new()),
        ),
        // A known CPU under an OS/environment that is not admitted.
        (
            "x86_64-unknown-linux-musl",
            TargetReject::NotAdmitted {
                triple: String::new(),
            },
        ),
        (
            "aarch64-unknown-linux-musl",
            TargetReject::NotAdmitted {
                triple: String::new(),
            },
        ),
        (
            "aarch64-pc-windows-msvc",
            TargetReject::NotAdmitted {
                triple: String::new(),
            },
        ),
        (
            "x86_64-pc-windows-gnu",
            TargetReject::NotAdmitted {
                triple: String::new(),
            },
        ),
        (
            "aarch64-unknown-linux-gnu.2.42",
            TargetReject::NotAdmitted {
                triple: String::new(),
            },
        ),
    ];
    for (request, kind) in cases {
        let got = TargetDesc::parse(request).unwrap_err();
        assert_eq!(
            std::mem::discriminant(&got),
            std::mem::discriminant(kind),
            "{request:?}"
        );
        let message = got.message();
        assert!(message.contains(request.trim()), "{request:?} -> {message}");
        let err = got.into_error();
        assert!(matches!(&err, crate::MnError::Unsupported("target", m) if m == &message));
        assert_eq!(err.code(), "mn.unsupported.target");
        // The `TryFrom` door refuses the same way.
        assert!(TargetDesc::try_from(*request).is_err());
    }
    // None of them became a delivered target by another name.
    assert_eq!(
        TargetDesc::parse("x86_64-pc-windows-msvc"),
        Ok(TargetDesc::WINDOWS_X86_64)
    );
    assert_eq!(
        TargetDesc::parse("x86_64-unknown-linux-gnu"),
        Ok(TargetDesc::LINUX_X86_64)
    );
}

#[test]
fn plan1385_v02_emission_doors_refuse_aarch64_before_any_isa_or_object() {
    let arm = TargetDesc::LINUX_AARCH64;
    // ISA door: the capability refuses before a backend is even asked.
    let err = refused(crate::emit::make_isa_for_target(arm));
    assert!(
        matches!(&err, crate::MnError::Unsupported("target", m) if m.contains("object emission")),
        "{err:?}"
    );
    // Support-object door: the x86-64 stubs are never relabeled.
    let err = crate::linux_support::emit_linux_support_object_for(arm).unwrap_err();
    assert!(
        matches!(&err, crate::MnError::Unsupported("target", m) if m.contains("startup")),
        "{err:?}"
    );
    // Console ELF door: refused with nothing staged in the workdir.
    let mir = crate::console::console_compile(SRC, "d_main").expect("compile");
    let dir = temp_dir("arm-console-door");
    let err =
        crate::console::console_native_build_elf_for_target(arm, &mir, "d_main", &dir).unwrap_err();
    assert!(
        matches!(&err, crate::MnError::Unsupported("target", m) if m.contains(arm.triple())),
        "{err:?}"
    );
    assert_eq!(
        std::fs::read_dir(&dir).expect("workdir").count(),
        0,
        "nothing staged"
    );
    std::fs::remove_dir_all(dir).expect("cleanup");
}

#[test]
fn plan1385_v02_linux_build_doors_refuse_aarch64_without_outputs() {
    use crate::linux_lang::{
        build_direct_ac_linux_for_target, build_direct_ac_linux_project_for_target,
        LinuxAcBuildOutcome,
    };
    let arm = TargetDesc::LINUX_AARCH64;
    // The x86-64 Linux runtime offered to an AArch64 request: refused by the
    // target first, before the library is even opened.
    let dir = temp_dir("arm-build-doors");
    let out = dir.join("out.elf");
    write(&out, b"previous-good-product");
    let missing = dir.join("not-there.a");
    let before = std::fs::read_dir(&dir).expect("workdir").count();
    let outcome = build_direct_ac_linux_for_target(
        arm,
        "ac/mir-native-language-v1",
        SRC,
        "mn.at",
        "d_main",
        &[],
        &dir,
        &out,
        &missing,
        &missing,
        None,
        None,
        &[],
        0,
    );
    let LinuxAcBuildOutcome::Error { code, message } = outcome else {
        panic!("expected Error, got {outcome:?}")
    };
    assert_eq!(code, "mn.unsupported.target");
    assert!(message.contains(arm.triple()), "{message}");
    let mut files = std::collections::BTreeMap::new();
    files.insert("mn.at".to_string(), SRC.to_string());
    let outcome = build_direct_ac_linux_project_for_target(
        arm,
        "mn.at",
        files,
        "d_main",
        &[],
        &dir,
        &out,
        &missing,
        &missing,
        None,
        0,
    );
    let LinuxAcBuildOutcome::Error { code, message } = outcome else {
        panic!("expected Error, got {outcome:?}")
    };
    assert_eq!(code, "mn.unsupported.target");
    assert!(message.contains(arm.triple()), "{message}");
    // No output, no overwrite of the previous good product, nothing staged.
    assert_eq!(std::fs::read(&out).unwrap(), b"previous-good-product");
    assert_eq!(std::fs::read_dir(&dir).expect("workdir").count(), before);
    std::fs::remove_dir_all(dir).expect("cleanup");
}

/// Delivered is not thereby admitted everywhere: the Windows target has its
/// own PE lane, and every Linux door refuses it by name — a request for it
/// is never built as a Linux product.
#[test]
fn plan1385_v02_linux_doors_refuse_the_delivered_windows_target() {
    use crate::linux_lang::{
        build_direct_ac_linux_for_target, build_direct_ac_linux_project_for_target,
        LinuxAcBuildOutcome,
    };
    let windows = TargetDesc::WINDOWS_X86_64;
    assert_eq!(windows.require(TargetStage::Executable), Ok(()));
    assert!(windows.require_linux_door().is_err());
    // Startup support object door.
    let err = crate::linux_support::emit_linux_support_object_for(windows).unwrap_err();
    assert!(
        matches!(&err, crate::MnError::Unsupported("target", m) if m.contains(windows.triple())),
        "{err:?}"
    );
    // Console ELF door: nothing staged.
    let mir = crate::console::console_compile(SRC, "d_main").expect("compile");
    let dir = temp_dir("windows-linux-doors");
    let err = crate::console::console_native_build_elf_for_target(windows, &mir, "d_main", &dir)
        .unwrap_err();
    assert!(
        matches!(&err, crate::MnError::Unsupported("target", m) if m.contains(windows.triple())),
        "{err:?}"
    );
    assert_eq!(
        std::fs::read_dir(&dir).expect("workdir").count(),
        0,
        "nothing staged"
    );
    // The Linux build doors, with a runtime library that is genuine for
    // Linux x86-64: refused by the door before the library is opened.
    let support = crate::linux_support::emit_linux_support_object().expect("support object");
    let lib = dir.join("libx86.a");
    write(&lib, &archive(&[("member.o", support.as_slice())]));
    // (The library is genuine for Linux x86-64 — the same CPU, another
    // object format: the Windows target does not link it.)
    assert_eq!(
        TargetDesc::LINUX_X86_64.require_runtime_library(&lib),
        Ok(())
    );
    assert!(windows.require_runtime_library(&lib).is_err());
    let out = dir.join("out.elf");
    write(&out, b"previous-good-product");
    let outcome = build_direct_ac_linux_for_target(
        windows,
        "ac/mir-native-language-v1",
        SRC,
        "mn.at",
        "d_main",
        &[],
        &dir,
        &out,
        &lib,
        &lib,
        None,
        None,
        &[],
        0,
    );
    let LinuxAcBuildOutcome::Error { code, message } = outcome else {
        panic!("expected Error, got {outcome:?}")
    };
    assert_eq!(code, "mn.unsupported.target");
    assert!(message.contains("Windows PE target"), "{message}");
    let mut files = std::collections::BTreeMap::new();
    files.insert("mn.at".to_string(), SRC.to_string());
    let outcome = build_direct_ac_linux_project_for_target(
        windows,
        "mn.at",
        files,
        "d_main",
        &[],
        &dir,
        &out,
        &lib,
        &lib,
        None,
        0,
    );
    let LinuxAcBuildOutcome::Error { code, .. } = outcome else {
        panic!("expected Error, got {outcome:?}")
    };
    assert_eq!(code, "mn.unsupported.target");
    assert_eq!(std::fs::read(&out).unwrap(), b"previous-good-product");
    std::fs::remove_dir_all(dir).expect("cleanup");
}

#[test]
fn plan1385_v02_x86_linux_request_passes_the_gate_into_the_legacy_pipeline() {
    use crate::linux_lang::{
        build_direct_ac_linux_for_target, build_direct_ac_linux_with_foreign, LinuxAcBuildOutcome,
    };
    // A genuine x86-64 runtime library, assembled from real x86-64 object
    // code so the admission has something true to admit.
    let support = crate::linux_support::emit_linux_support_object().expect("support object");
    let dir = temp_dir("x86-door");
    let lib = dir.join("libx86.a");
    write(
        &lib,
        &archive(&[("/", &[0u8; 4][..]), ("member.o", support.as_slice())]),
    );
    let out = dir.join("out.elf");
    // This source is rejected by the shared lowering (the entry is missing):
    // the outcome comes from the real pipeline, past the target gate, and
    // needs no linker.
    let src = "fn helper() int { return 1 }";
    let legacy = build_direct_ac_linux_with_foreign(
        "ac/mir-native-language-v1",
        src,
        "mn.at",
        "d_main",
        &[],
        &dir,
        &out,
        &lib,
        &lib,
        None,
        None,
        &[],
        0,
    );
    let LinuxAcBuildOutcome::Diagnosed { code, .. } = &legacy else {
        panic!("legacy door must reach the lowering, got {legacy:?}")
    };
    assert_eq!(code, "mn.unsupported.adapter");
    let gated = build_direct_ac_linux_for_target(
        TargetDesc::LINUX_X86_64,
        "ac/mir-native-language-v1",
        src,
        "mn.at",
        "d_main",
        &[],
        &dir,
        &out,
        &lib,
        &lib,
        None,
        None,
        &[],
        0,
    );
    // `TargetDesc::LINUX_X86_64` IS the legacy door.
    assert_eq!(format!("{gated:?}"), format!("{legacy:?}"));
    assert!(!out.exists(), "a diagnosed build publishes nothing");
    std::fs::remove_dir_all(dir).expect("cleanup");
}

// ---- V-04 · a runtime library of another machine is refused before use ----

#[test]
fn plan1385_v04_runtime_library_admission_refuses_foreign_machines() {
    use crate::MnError;
    let x86 = TargetDesc::LINUX_X86_64;
    let arm = TargetDesc::LINUX_AARCH64;
    let dir = temp_dir("runtime-libs");
    let support = crate::linux_support::emit_linux_support_object().expect("support object");
    let units = console_units();
    let unit = &units[0];
    let coff = crate::emit::emit_console_unit_coff(unit).expect("COFF unit");
    let mut arm_object = support.clone();
    arm_object[18..20].copy_from_slice(&183u16.to_le_bytes());

    let genuine = dir.join("libx86.a");
    write(
        &genuine,
        &archive(&[
            ("/", &[0u8; 4][..]),
            ("lib.rmeta", &b"rust\0\0\0\0meta\0"[..]),
            ("member.o", support.as_slice()),
        ]),
    );
    assert_eq!(x86.require_runtime_library(&genuine), Ok(()));

    // Same archive, one member of another machine.
    let foreign = dir.join("libarm-member.a");
    write(
        &foreign,
        &archive(&[
            ("member.o", support.as_slice()),
            ("other.o", arm_object.as_slice()),
        ]),
    );
    let err = x86.require_runtime_library(&foreign).unwrap_err();
    assert!(
        matches!(&err, MnError::Unsupported("target-runtime", m)
            if m.contains("other.o") && m.contains("ELF machine 183 (AArch64)") && m.contains(x86.triple())),
        "{err:?}"
    );
    // The whole library of another machine.
    let all_foreign = dir.join("libarm.a");
    write(
        &all_foreign,
        &archive(&[("member.o", arm_object.as_slice())]),
    );
    assert!(matches!(
        x86.require_runtime_library(&all_foreign),
        Err(MnError::Unsupported("target-runtime", _))
    ));
    // A Windows library handed to a Linux target.
    let windows = dir.join("libwindows.lib");
    write(&windows, &archive(&[("member.obj", coff.bytes.as_slice())]));
    let err = x86.require_runtime_library(&windows).unwrap_err();
    assert!(
        matches!(&err, MnError::Unsupported("target-runtime", m) if m.contains("COFF machine 0x8664")),
        "{err:?}"
    );
    // An archive with no object code at all, and a file that is no archive.
    let empty = dir.join("libempty.a");
    write(
        &empty,
        &archive(&[
            ("/", &[0u8; 4][..]),
            ("lib.rmeta", &b"rust\0\0\0\0meta\0"[..]),
        ]),
    );
    assert!(matches!(
        x86.require_runtime_library(&empty),
        Err(MnError::Unsupported("target-runtime", _))
    ));
    let not_archive = dir.join("libmz.lib");
    write(&not_archive, b"MZ\x90\x00not an archive");
    assert!(matches!(
        x86.require_runtime_library(&not_archive),
        Err(MnError::Unsupported("target-runtime", _))
    ));
    // A missing library is a preparation failure, named.
    let err = x86
        .require_runtime_library(&dir.join("missing.a"))
        .unwrap_err();
    assert!(
        matches!(&err, MnError::Infra(m) if m.contains("PREPARATION_REQUIRED")),
        "{err:?}"
    );

    // The Windows target keeps its own rule: COFF members only.
    assert_eq!(
        TargetDesc::WINDOWS_X86_64.require_runtime_library(&windows),
        Ok(())
    );
    assert!(matches!(
        TargetDesc::WINDOWS_X86_64.require_runtime_library(&genuine),
        Err(MnError::Unsupported("target-runtime", _))
    ));

    // An identified-only runtime is refused by the target before the file is
    // opened — even for the genuine x86-64 library, even for a missing path.
    for path in [&genuine, &dir.join("missing.a")] {
        let err = arm.require_runtime_library(path).unwrap_err();
        assert!(
            matches!(&err, MnError::Unsupported("target", m) if m.contains("runtime")),
            "{err:?}"
        );
    }
    std::fs::remove_dir_all(dir).expect("cleanup");
}

// ---- V-05 · selection follows the target; the build only supplies a backend

#[test]
fn plan1385_v05_target_selection_is_independent_of_the_build_host() {
    // The descriptions are literals of the target, whatever the host is.
    let host = if cfg!(target_arch = "aarch64") {
        "aarch64"
    } else if cfg!(target_arch = "x86_64") {
        "x86_64"
    } else {
        "other"
    };
    eprintln!("plan1385: build host arch = {host}");
    for (legacy, triple) in [
        (MnOsTarget::WinMsvc, "x86_64-pc-windows-msvc"),
        (MnOsTarget::LinuxGnu, "x86_64-unknown-linux-gnu"),
    ] {
        assert_eq!(legacy.triple(), triple);
        assert_eq!(legacy.desc().triple(), triple);
        assert_eq!(legacy.desc().elf_machine(), 62);
        assert_eq!(legacy.desc().isa_feature(), "x86");
    }
    assert_eq!(TargetDesc::LINUX_AARCH64.elf_machine(), 183);
    // The kernel boundary follows the target, from the PLAN-1382 single source.
    use ace_av_core::platform_io::{linux_sysno, linux_sysno_aarch64};
    let x86 = TargetDesc::LINUX_X86_64
        .linux_syscalls()
        .expect("Linux x86-64 table");
    assert_eq!(x86.write, linux_sysno::WRITE);
    assert_eq!(x86.write, 1);
    assert_eq!(x86.mmap, linux_sysno::MMAP);
    assert_eq!(x86.munmap, linux_sysno::MUNMAP);
    assert_eq!(x86.openat, linux_sysno::OPENAT);
    assert_eq!(x86.close, linux_sysno::CLOSE);
    assert_eq!(x86.exit_group, linux_sysno::EXIT_GROUP);
    let aarch64 = TargetDesc::LINUX_AARCH64
        .linux_syscalls()
        .expect("Linux AArch64 table");
    assert_eq!(aarch64.write, linux_sysno_aarch64::WRITE);
    assert_eq!(aarch64.mmap, linux_sysno_aarch64::MMAP);
    assert_eq!(aarch64.munmap, linux_sysno_aarch64::MUNMAP);
    assert_eq!(aarch64.openat, linux_sysno_aarch64::OPENAT);
    assert_eq!(aarch64.close, linux_sysno_aarch64::CLOSE);
    assert_eq!(aarch64.exit_group, linux_sysno_aarch64::EXIT_GROUP);
    assert_ne!(x86, aarch64, "the two Linux targets do not share a table");
    assert_eq!(TargetDesc::WINDOWS_X86_64.linux_syscalls(), None);
}

#[test]
fn plan1385_v05_backend_availability_is_a_build_fact_not_a_permission() {
    use crate::MnError;
    for target in TargetDesc::ALL {
        eprintln!(
            "plan1385: cranelift backend `{}` for `{}` compiled into this build: {}",
            target.isa_feature(),
            target.triple(),
            target.isa_backend_compiled_in()
        );
    }
    // A delivered target: the ISA is the target's own or a named diagnosis.
    for target in [TargetDesc::WINDOWS_X86_64, TargetDesc::LINUX_X86_64] {
        let want: Triple = target.triple().parse().unwrap();
        match target.isa_builder() {
            Ok(builder) => {
                assert_eq!(builder.triple(), &want);
                assert!(target.isa_backend_compiled_in());
            }
            Err(MnError::Unsupported("target-isa", m)) => {
                assert!(!target.isa_backend_compiled_in());
                assert!(
                    m.contains(target.triple()) && m.contains(target.isa_feature()),
                    "{m}"
                );
            }
            Err(other) => panic!("unexpected ISA door refusal for {target:?}: {other:?}"),
        }
    }
    // The identified-only target is refused by the capability whether or
    // not this build happens to carry its backend.
    let arm = TargetDesc::LINUX_AARCH64;
    let err = refused(arm.isa_builder());
    assert!(matches!(err, MnError::Unsupported("target", _)), "{err:?}");
    assert_eq!(refused(arm.isa_builder()).code(), "mn.unsupported.target");

    // A missing backend is diagnosed by triple and feature, never replaced.
    let triple: Triple = TargetDesc::LINUX_X86_64.triple().parse().unwrap();
    let err = refused(isa_builder_with(
        TargetDesc::LINUX_X86_64,
        triple.clone(),
        |_| Err(LookupError::SupportDisabled),
    ));
    assert!(
        matches!(&err, MnError::Unsupported("target-isa", m)
            if m.contains("x86_64-unknown-linux-gnu") && m.contains("`x86`") && m.contains("object emission")),
        "{err:?}"
    );
    let err = refused(isa_builder_with(TargetDesc::LINUX_X86_64, triple, |_| {
        Err(LookupError::Unsupported)
    }));
    assert!(
        matches!(&err, MnError::Unsupported("target-isa", m) if m.contains("no backend")),
        "{err:?}"
    );
    // With a backend present the delivered target's builder is the target's.
    let want: Triple = TargetDesc::LINUX_X86_64.triple().parse().unwrap();
    let honest = isa_builder_with(
        TargetDesc::LINUX_X86_64,
        want.clone(),
        cranelift_codegen::isa::lookup,
    )
    .expect("a present backend serves the delivered target");
    assert_eq!(honest.triple(), &want);
}

// ---- V-03 · the same source, x86 A → AArch64 B → x86 A --------------------

fn without_target_axes(key: &QueryKey) -> Vec<(String, String)> {
    key.components
        .iter()
        .filter(|(name, _)| !matches!(name.as_str(), "abi" | "target" | "runtime"))
        .cloned()
        .collect()
}

#[test]
fn plan1385_v03_same_source_x86_a_arm_b_x86_a_keeps_a_and_never_shares_b() {
    let units = console_units();
    let unit = &units[0];
    let object = crate::emit::emit_console_unit_elf(unit).expect("x86-64 ELF unit");
    assert_eq!(elf_machine(&object.bytes), 62);
    // The target-independent front-end fact of this unit (probe identity).
    let fp = format!("plan1385-{}", object.bytes.len());
    let a =
        CoffMeta::for_unit_elf_target(unit, fp.clone(), TargetDesc::LINUX_X86_64).expect("A meta");
    let b =
        CoffMeta::for_unit_elf_target(unit, fp.clone(), TargetDesc::LINUX_AARCH64).expect("B meta");
    // `for_unit_elf` is the A meta, exactly.
    assert_eq!(CoffMeta::for_unit_elf(unit, fp.clone()).unwrap(), a);
    // Front-end facts are shared; the three target axes are not.
    for shared in [&a.owner, &b.owner] {
        assert_eq!(shared, &unit.owner);
    }
    assert_eq!(
        (a.unit.as_str(), a.symbol.as_str(), a.fp.as_str()),
        (b.unit.as_str(), b.symbol.as_str(), b.fp.as_str())
    );
    assert_ne!(
        (a.target.as_str(), a.abi.as_str(), a.runtime.as_str()),
        (b.target.as_str(), b.abi.as_str(), b.runtime.as_str())
    );
    let cold_a = cache::elf_unit_key(&a);
    let key_b = cache::elf_unit_key(&b);
    assert_ne!(cold_a, key_b, "target-dependent keys differ");
    assert_eq!(
        without_target_axes(&cold_a),
        without_target_axes(&key_b),
        "only the target axes differ"
    );
    assert_eq!(cold_a.layer, "A09E");

    let dir = temp_dir("aba");
    // ---- cold: A is produced under its key ------------------------------
    {
        let store = ManagedStore::open(&dir).expect("open store");
        assert!(store
            .get_artifact(ELF_UNIT_LAYER.id, &cold_a)
            .expect("cold read")
            .is_none());
        cache::put_unit_elf(&store, Some("plan1385"), &a, &object.bytes).expect("put A");
        // ---- B asks: refused, and A is not B --------------------------------
        let err = cache::put_unit_elf(&store, Some("plan1385"), &b, &object.bytes).unwrap_err();
        assert!(
            matches!(&err, crate::MnError::Admit("target", m) if m.contains(TargetDesc::LINUX_AARCH64.triple())),
            "{err:?}"
        );
        assert!(
            store
                .get_artifact(ELF_UNIT_LAYER.id, &key_b)
                .expect("B slot")
                .is_none(),
            "nothing stored under B"
        );
        let err = cache::get_unit_elf(&store, &b).unwrap_err();
        assert!(matches!(err, crate::MnError::Admit("target", _)), "{err:?}");
        // ---- A again: same key, same bytes ----------------------------------
        assert_eq!(cache::elf_unit_key(&a), cold_a);
        assert_eq!(
            cache::get_unit_elf(&store, &a)
                .expect("restore A")
                .as_deref(),
            Some(&object.bytes[..])
        );
    }
    // ---- warm: a fresh handle recomputes the key and restores A ----------
    {
        let store = ManagedStore::open_existing(&dir).expect("reopen store");
        assert_eq!(cache::elf_unit_key(&a), cold_a, "recovery key == cold key");
        assert_eq!(
            cache::get_unit_elf(&store, &a).expect("warm A").as_deref(),
            Some(&object.bytes[..])
        );
        assert!(store
            .get_artifact(ELF_UNIT_LAYER.id, &key_b)
            .expect("B slot")
            .is_none());
        assert!(matches!(
            cache::get_unit_elf(&store, &b),
            Err(crate::MnError::Admit("target", _))
        ));
        // The Windows lane of the same unit never sees the ELF product.
        let w = CoffMeta::for_unit(unit, fp.clone()).expect("Windows meta");
        assert!(cache::get_unit_coff(&store, &w)
            .expect("Windows lookup")
            .is_none());
        assert_ne!(cache::coff_unit_key(&w).layer, cold_a.layer);
    }
    std::fs::remove_dir_all(dir).expect("cleanup");
}

// ---- V-04 · swapped copies are refused before consumption ------------------

/// A hand-built `mn-elf 1` envelope for `meta`: the genuine axes unless a
/// line is swapped. Built by hand on purpose — it must not share the
/// product's writer with the control it is the negative of.
fn elf_envelope(meta: &CoffMeta, body: &[u8], swapped: &[(&str, &str)]) -> Vec<u8> {
    let line = |k: &str| -> String {
        if let Some((_, value)) = swapped.iter().find(|(name, _)| *name == k) {
            return (*value).to_string();
        }
        match k {
            "schema" => crate::config::ELF_UNIT_SCHEMA.into(),
            "producer" => PRODUCER_ID.into(),
            "owner" => format!("{}|{}", meta.owner.schema, meta.owner.module),
            "unit" => meta.unit.clone(),
            "symbol" => meta.symbol.clone(),
            "fp" => meta.fp.clone(),
            "abi" => meta.abi.clone(),
            "target" => meta.target.clone(),
            "flags" => meta.flags.clone(),
            "backend" => meta.backend.clone(),
            "runtime" => meta.runtime.clone(),
            "mir-schema" => meta.mir_schema.clone(),
            "mir-semantics" => meta.mir_semantics.clone(),
            _ => unreachable!("axis {k}"),
        }
    };
    let mut text = String::from("mn-elf 1\n");
    for k in [
        "schema",
        "producer",
        "owner",
        "unit",
        "symbol",
        "fp",
        "abi",
        "target",
        "flags",
        "backend",
        "runtime",
        "mir-schema",
        "mir-semantics",
    ] {
        text.push_str(&format!("{k} {}\n", line(k)));
    }
    text.push_str(&format!(
        "sha256 {}\nlen {}\npages 1\n\n",
        cache::content_hash(body),
        body.len()
    ));
    let mut payload = text.into_bytes();
    payload.extend_from_slice(body);
    payload
}

#[test]
fn plan1385_v04_swapped_copies_are_refused_before_consumption_and_the_original_survives() {
    use crate::MnError;
    let units = console_units();
    let unit = &units[0];
    let object = crate::emit::emit_console_unit_elf(unit).expect("x86-64 ELF unit");
    let coff = crate::emit::emit_console_unit_coff(unit).expect("COFF unit");
    let arm = TargetDesc::LINUX_AARCH64;
    let mut arm_object = object.bytes.clone();
    arm_object[18..20].copy_from_slice(&183u16.to_le_bytes());
    let mut flipped = object.bytes.clone();
    let last = flipped.len() - 1;
    flipped[last] ^= 0x01;

    let dir = temp_dir("swapped");
    let store = ManagedStore::open(&dir).expect("open store");
    // The original: unit 0 under its genuine identity.
    let a = CoffMeta::for_unit_elf(unit, "plan1385-original".into()).expect("A meta");
    cache::put_unit_elf(&store, Some("plan1385"), &a, &object.bytes).expect("put A");
    // Each copy below gets its own isolated slot of this store — its own
    // genuine key, by way of `fp` — so the store's key-conflict guard is
    // never what stops a read.
    let slot = |tag: &str| {
        CoffMeta::for_unit_elf(unit, format!("plan1385-copy-{tag}")).expect("slot meta")
    };
    let store_raw = |meta: &CoffMeta, payload: Vec<u8>| {
        store
            .put_artifact(PutRequest {
                layer: ELF_UNIT_LAYER.id,
                key: cache::elf_unit_key(meta),
                kind: ChunkKind::LayoutData,
                payload,
                edges: vec![],
                project: Some("plan1385-copy".into()),
            })
            .expect("store copy");
    };

    // Positive control: a hand-built envelope of a genuine identity restores,
    // so every refusal below is attributable to what was swapped.
    let plain = slot("plain");
    store_raw(&plain, elf_envelope(&plain, &object.bytes, &[]));
    assert_eq!(
        cache::get_unit_elf(&store, &plain)
            .expect("hand-built genuine envelope restores")
            .as_deref(),
        Some(&object.bytes[..])
    );

    // ---- the envelope lies about one or all target axes --------------------
    let axis_copies: [(&str, &str, &[(&str, &str)]); 4] = [
        ("target", "target", &[("target", arm.triple())][..]),
        ("abi", "abi", &[("abi", arm.abi_tag())][..]),
        ("runtime", "runtime", &[("runtime", MN_RUNTIME_TAG)][..]),
        (
            // The admission compares the header axes in file order, and
            // `abi` precedes `target`: the first differing axis is reported.
            "all-axes",
            "abi",
            &[
                ("target", arm.triple()),
                ("abi", arm.abi_tag()),
                ("runtime", arm.runtime_tag()),
            ][..],
        ),
    ];
    for (tag, axis, swapped) in axis_copies {
        let copy = slot(tag);
        store_raw(&copy, elf_envelope(&copy, &object.bytes, swapped));
        let err =
            cache::get_unit_elf(&store, &copy).expect_err("a swapped envelope is never restored");
        assert!(
            matches!(&err, MnError::Admit(k, _) if *k == axis),
            "{tag}: {err:?}"
        );
    }

    // ---- the envelope is self-consistent; the object inside is not --------
    let inner_copies: [(&str, &[u8]); 2] =
        [("arm-machine", &arm_object), ("coff-inside", &coff.bytes)];
    for (tag, body) in inner_copies {
        let copy = slot(tag);
        store_raw(&copy, elf_envelope(&copy, body, &[]));
        let err =
            cache::get_unit_elf(&store, &copy).expect_err("a swapped object is never restored");
        assert!(matches!(&err, MnError::Admit("elf", _)), "{tag}: {err:?}");
    }
    // A stale digest: the header keeps the digest of the ORIGINAL object
    // while the body is the flipped copy.
    let stale = slot("stale-digest");
    let genuine_envelope = elf_envelope(&stale, &object.bytes, &[]);
    let header_len = genuine_envelope.len() - object.bytes.len();
    let mut stale_payload = genuine_envelope[..header_len].to_vec();
    stale_payload.extend_from_slice(&flipped);
    store_raw(&stale, stale_payload);
    let err = cache::get_unit_elf(&store, &stale).expect_err("a stale digest is never restored");
    assert!(matches!(err, MnError::Admit("sha256", _)), "{err:?}");

    // ---- the REQUEST lies: the x86-64 triple with another target's ABI and
    // runtime tag. Its slot holds a fully self-consistent artifact (the
    // header claims exactly the lying axes, the digest is right, a genuine
    // x86-64 object is inside) — only the lane admission can refuse it,
    // and it does so before the store is read.
    let mut lying = a.clone();
    lying.fp = "plan1385-copy-lying".into();
    lying.abi = MN_ABI.into();
    lying.runtime = MN_RUNTIME_TAG.into();
    store_raw(&lying, elf_envelope(&lying, &object.bytes, &[]));
    let err = cache::get_unit_elf(&store, &lying).expect_err("lying axes are never consumed");
    assert!(matches!(err, MnError::Admit("target", _)), "{err:?}");
    let err = cache::put_unit_elf(&store, Some("plan1385"), &lying, &object.bytes).unwrap_err();
    assert!(matches!(err, MnError::Admit("target", _)), "{err:?}");

    // ---- the x86-64 object filed under B's key, the whole envelope claiming
    // B: the slot is occupied, and B still cannot consume it.
    let b = CoffMeta::for_unit_elf_target(unit, "plan1385-copy-b".into(), arm).expect("B meta");
    store_raw(&b, elf_envelope(&b, &object.bytes, &[]));
    assert!(store
        .get_artifact(ELF_UNIT_LAYER.id, &cache::elf_unit_key(&b))
        .expect("B slot")
        .is_some());
    let err = cache::get_unit_elf(&store, &b).expect_err("B never consumes an x86-64 object");
    assert!(matches!(err, MnError::Admit("target", _)), "{err:?}");

    // ---- the original survived every refusal above ------------------------
    assert_eq!(
        cache::get_unit_elf(&store, &a)
            .expect("the original still restores")
            .as_deref(),
        Some(&object.bytes[..])
    );
    drop(store);
    std::fs::remove_dir_all(dir).expect("cleanup");
}

/// A minimal well-formed static ELF64 executable image: the header only (no
/// program or section headers), so the audit reads the machine it declares.
fn elf_exec_image(machine: u16) -> Vec<u8> {
    let mut image = vec![0u8; 64];
    image[..4].copy_from_slice(b"\x7fELF");
    image[4] = 2; // ELFCLASS64
    image[5] = 1; // little-endian
    image[6] = 1; // EV_CURRENT
    image[16..18].copy_from_slice(&2u16.to_le_bytes()); // ET_EXEC
    image[18..20].copy_from_slice(&machine.to_le_bytes());
    image[20..24].copy_from_slice(&1u32.to_le_bytes());
    image[52..54].copy_from_slice(&64u16.to_le_bytes()); // e_ehsize
    image[54..56].copy_from_slice(&56u16.to_le_bytes()); // e_phentsize
    image[58..60].copy_from_slice(&64u16.to_le_bytes()); // e_shentsize
    image
}

#[test]
fn plan1385_v04_declared_target_never_overrides_the_actual_file() {
    use crate::MnError;
    let dir = temp_dir("audit");
    let genuine = dir.join("genuine.elf");
    write(&genuine, &elf_exec_image(62));
    let arm_copy = dir.join("arm-headed.elf");
    write(&arm_copy, &elf_exec_image(183));
    // The audit reports what the bytes are.
    let audit = |path: &Path| {
        crate::platform_io_linux::audit_elf_dependencies(&std::fs::read(path).expect("read"))
            .expect("audit")
    };
    assert!(audit(&genuine).elf64_x86_64_exec);
    assert!(!audit(&arm_copy).elf64_x86_64_exec);

    // The real publish gate: a wrong-machine copy is refused and the
    // previous good product stays byte for byte.
    let out = dir.join("out.elf");
    write(&out, b"previous-good-product");
    let err = crate::linux_lang::publish_and_audit(&arm_copy, &out).unwrap_err();
    assert!(
        matches!(&err, MnError::Infra(m) if m.contains("ELF dependency audit failed")),
        "{err:?}"
    );
    assert_eq!(std::fs::read(&out).unwrap(), b"previous-good-product");
    crate::linux_lang::publish_and_audit(&genuine, &out).expect("the x86-64 image publishes");
    assert_eq!(std::fs::read(&out).unwrap(), elf_exec_image(62));

    // The A10 manifest: one that declares another target under the Windows
    // key is refused by the Windows admission — a declaration does not make
    // the product that target.
    let owner = console_units()[0].owner.clone();
    let store = ManagedStore::open(&dir.join("store")).expect("open store");
    let manifest = |entry: &str, target: &str| LinkManifest {
        owner: owner.clone(),
        entry: entry.into(),
        entry_symbol: crate::config::START_SYMBOL.into(),
        abi: MN_ABI.into(),
        target: target.into(),
        units: vec![],
        lld_sha: "lld".into(),
        sdk_tag: "sdk".into(),
        kernel32_sha: "k32".into(),
        trace_lib_sha: None,
        text_lib_sha: None,
    };
    let lookup = |entry: &str| {
        cache::get_link_manifest_for(&store, &owner, entry, &[], "lld,sdk,k32,none", None)
    };
    cache::put_link_manifest(&store, Some("plan1385"), &manifest("d_main", MN_TARGET))
        .expect("store Windows manifest");
    assert!(lookup("d_main")
        .expect("Windows manifest admitted")
        .is_some());
    // Another entry name gives the lying manifest a key of its own, so the
    // refusal below is the admission's and not the store's conflict guard.
    cache::put_link_manifest(
        &store,
        Some("plan1385"),
        &manifest("other_main", MN_TARGET_LINUX),
    )
    .expect("store a manifest declaring the Linux target");
    let err = lookup("other_main").expect_err("a manifest declaring another target is refused");
    assert!(matches!(err, MnError::Admit("manifest", _)), "{err:?}");
    drop(store);
    std::fs::remove_dir_all(dir).expect("cleanup");
}

// ---- explicit replays (never part of a daily union) ------------------------

/// Cross-links a REAL x86-64 static product (rust-lld on Windows,
/// `ACE_LINUX_ELF_LINKER` on Linux) and drives the publish gate with its
/// AArch64-headed copy.
#[test]
#[ignore = "explicit replay: links a real ELF (rust-lld on Windows, ACE_LINUX_ELF_LINKER on Linux)"]
fn plan1385_v04_real_linked_elf_audit_and_publish_explicit() {
    use crate::MnError;
    let mir =
        crate::console::console_compile(include_str!("../tests/cases/elf03_twin.at"), "d_main")
            .expect("compile");
    crate::console::console_authorize(
        &mir,
        &["platform.io.stdout".into(), "platform.io.write".into()],
    )
    .expect("authorize");
    let dir = temp_dir("real-elf");
    // The x86-64 request goes through the target-checked console door.
    let linked = crate::console::console_native_build_elf_for_target(
        TargetDesc::LINUX_X86_64,
        &mir,
        "d_main",
        &dir,
    )
    .expect("cross-link the x86-64 product");
    let bytes = std::fs::read(&linked.exe_path).expect("read product");
    assert!(bytes.starts_with(b"\x7fELF"));
    assert_eq!(elf_machine(&bytes), 62);
    let report = crate::platform_io_linux::audit_elf_dependencies(&bytes).expect("audit");
    assert!(report.elf64_x86_64_exec);
    assert!(report.interpreter.is_none() && !report.has_dynamic);
    assert!(report.undefined_symbols.is_empty());
    // The AArch64 request never stages a single object.
    let arm_dir = dir.join("arm");
    std::fs::create_dir_all(&arm_dir).expect("arm workdir");
    let err = crate::console::console_native_build_elf_for_target(
        TargetDesc::LINUX_AARCH64,
        &mir,
        "d_main",
        &arm_dir,
    )
    .unwrap_err();
    assert!(matches!(err, MnError::Unsupported("target", _)), "{err:?}");
    assert_eq!(std::fs::read_dir(&arm_dir).expect("arm workdir").count(), 0);
    // The wrong-machine copy of the REAL product is refused; the previous
    // product stays; the genuine product replaces it.
    let mut copy = bytes.clone();
    copy[18..20].copy_from_slice(&183u16.to_le_bytes());
    let copy_path = dir.join("arm-headed.elf");
    write(&copy_path, &copy);
    let out = dir.join("out.elf");
    write(&out, b"previous-good-product");
    let err = crate::linux_lang::publish_and_audit(&copy_path, &out).unwrap_err();
    assert!(
        matches!(&err, MnError::Infra(m) if m.contains("ELF dependency audit failed")),
        "{err:?}"
    );
    assert_eq!(std::fs::read(&out).unwrap(), b"previous-good-product");
    crate::linux_lang::publish_and_audit(&linked.exe_path, &out)
        .expect("the real product publishes");
    assert_eq!(std::fs::read(&out).unwrap(), bytes);
    std::fs::remove_dir_all(dir).expect("cleanup");
}

/// AC-01 "old products stay consumable": restores a unit that the BASELINE
/// revision (before PLAN-1385) stored, through the current restore path, and
/// compares the key component by component with the one the baseline computed.
#[test]
#[ignore = "explicit replay: needs PLAN1385_LEGACY_STORE and PLAN1385_LEGACY_RECORD from the baseline probe"]
fn plan1385_v01_legacy_store_artifact_is_consumed_explicit() {
    let store_dir = PathBuf::from(
        std::env::var_os("PLAN1385_LEGACY_STORE")
            .expect("PLAN1385_LEGACY_STORE: the store the baseline revision wrote"),
    );
    let record = std::fs::read_to_string(
        std::env::var_os("PLAN1385_LEGACY_RECORD")
            .expect("PLAN1385_LEGACY_RECORD: the baseline revision's record"),
    )
    .expect("read record");
    let field = |k: &str| -> String {
        record
            .lines()
            .find_map(|line| line.strip_prefix(&format!("{k} ")))
            .unwrap_or_else(|| panic!("record lacks `{k}`"))
            .to_string()
    };
    let unit = console_units()
        .into_iter()
        .find(|u| u.funcs[0].name == field("unit"))
        .expect("the recorded unit");
    let meta = CoffMeta::for_unit_elf(&unit, field("fp")).expect("meta");
    let key = cache::elf_unit_key(&meta);
    let rendered = || {
        key.components
            .iter()
            .map(|(name, value)| format!("{name}={value}"))
            .collect::<Vec<_>>()
            .join(";")
    };
    assert_eq!(key.layer, field("layer"));
    assert_eq!(
        rendered(),
        field("key"),
        "the recovery key is the baseline key"
    );
    let store = ManagedStore::open_existing(&store_dir).expect("open the legacy store");
    let restored = cache::get_unit_elf(&store, &meta)
        .expect("restore the legacy artifact")
        .expect("hit");
    assert_eq!(cache::content_hash(&restored), field("blake3"));
    assert_eq!(restored.len().to_string(), field("len"));
    let fresh = crate::emit::emit_console_unit_elf(&unit).expect("re-emit");
    eprintln!(
        "plan1385: legacy blake3 {} / re-emitted blake3 {} ({} bytes)",
        field("blake3"),
        cache::content_hash(&fresh.bytes),
        fresh.bytes.len()
    );
}
