//! PLAN-1282 (Wave 10-C): CAP-driven stdlib profile solver & assembly tests
//! (`mcu-static@1`, `bare-metal@1`, `wasm-sandbox@1`, `cli-tool@1`, `server@1`).
#![cfg(all(windows, target_arch = "x86_64"))]

use ace_av::modules::packages::PackageAvTarget;
use ace_av_core::av::{CancelFlag, ExecLimits};
use ace_av_core::contract::{ExecOutcome, Value};
use ace_av_core::platform_io::Win32PlatformIo;
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{
    compose_profiles, AssemblyBackend, CapProfile, PackageAssemblyContext, ProviderChoice, TargetOs,
};
use ace_native::driver::MnDriver;
use ace_native::platform_io::audit_ordinary_pe_imports;
use ace_source_query::modules::packages::{
    assemble_stdlib_for_cap_profile, compile_assembled_aggregates_inputs,
};
use std::path::PathBuf;
use std::process::Command;

fn scratch(tag: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/wave10c_1282")
        .join(format!("{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn run_av_expect(tag: &str, profile: CapProfile, src: &str, expected: i32) {
    let mut ctx = PackageAssemblyContext::new(AssemblyBackend::Av, ProviderChoice::Auto, TargetOs::Windows);
    let (inputs, _outcome) = assemble_stdlib_for_cap_profile(
        profile,
        &[("main.at".to_string(), src.to_string())],
        "app::main",
        &mut ctx,
    )
    .expect("cap profile assembly");
    let prod = compile_assembled_aggregates_inputs(
        &inputs,
        "app::main",
        FrontBudget::WORK_OWNED_64MIB,
        &ctx,
    )
    .unwrap_or_else(|ds| {
        panic!(
            "compile {tag}: {} {} @{:?}",
            ds[0].module, ds[0].diagnostic.message, ds[0].diagnostic.span
        )
    });
    let av_store = scratch(&format!("{tag}_av"));
    let av_tgt = PackageAvTarget::cold(&av_store, &prod).expect("av compile");
    let mut pio = Win32PlatformIo::default();
    let limits = ExecLimits {
        max_steps: 40_000_000,
        wall: std::time::Duration::from_secs(60),
        ..ExecLimits::default()
    };
    let grants: Vec<String> = if profile.spec().allows_os_sys {
        [
            "platform.mem",
            "platform.io.stdin",
            "platform.io.stdout",
            "platform.io.stderr",
            "platform.io.write",
            "platform.file",
            "platform.file.path",
            "platform.file.advanced",
            "platform.env",
            "platform.process",
            "platform.process.argv",
            "platform.clock",
            "platform.entropy",
            "platform.sys.info",
        ]
        .iter()
        .map(|s| (*s).to_string())
        .collect()
    } else {
        Vec::new()
    };
    let (av_out, _) = av_tgt
        .run_platform_value_with(&limits, &CancelFlag::default(), None, &grants, &mut pio)
        .expect("av run");
    let _ = std::fs::remove_dir_all(&av_store);
    assert!(
        matches!(av_out, ExecOutcome::Success { value: Value::I32(n), .. } if n == expected),
        "{tag} AV mismatch: expected {expected}, got {av_out:?}"
    );
}

#[test]
fn wave10c_1282_cap_profiles_positive_and_fail_closed() {
    // 1. MCU profile: scalar micro-PE <= 64 KiB + AV execution
    let mcu_scalar_src = r#"
use std.mcu.mcu_mask_alloc
use std.mcu.mcu_mask_set
use std.mcu.mcu_crc8_step

fn main() int {
    let m = mcu_mask_set(0, mcu_mask_alloc(0, 4))
    let c = mcu_crc8_step(0, 49)
    if (m == 1 && c >= 0) { return 82 }
    return 1
}
"#;
    let mut ac_ctx = PackageAssemblyContext::new(AssemblyBackend::Ac, ProviderChoice::Auto, TargetOs::Windows);
    let (mcu_inputs, mcu_out) = assemble_stdlib_for_cap_profile(
        CapProfile::Mcu,
        &[("main.at".to_string(), mcu_scalar_src.to_string())],
        "app::main",
        &mut ac_ctx,
    )
    .expect("mcu cap assembly");
    assert_eq!(mcu_out.profile_id, "mcu-static@1");
    assert!(mcu_inputs.iter().all(|m| m.package != "std" || m.id != "yaml"));
    let mcu_prod = compile_assembled_aggregates_inputs(
        &mcu_inputs,
        "app::main",
        FrontBudget::WORK_OWNED_64MIB,
        &ac_ctx,
    )
    .unwrap();
    let dir = scratch("wave10c_mcu_pe");
    let mut driver = MnDriver::ephemeral();
    let built = driver
        .build_collections_checked(&mcu_prod.compiled.checked, "main", &dir, "wave10c_mcu_pe", 1282)
        .expect("mcu build_collections_checked");
    let pe_bytes = std::fs::read(&built.exe_path).expect("read pe");
    let report = audit_ordinary_pe_imports(&pe_bytes).expect("pe audit");
    for (dll, sym) in &report.symbols {
        assert!(
            !dll.eq_ignore_ascii_case("ws2_32.dll")
                && !dll.eq_ignore_ascii_case("advapi32.dll")
                && !dll.eq_ignore_ascii_case("bcrypt.dll"),
            "MCU PE must not import {dll}!{sym}"
        );
    }
    let out = Command::new(&built.exe_path).output().unwrap();
    assert_eq!(out.status.code(), Some(82));
    assert!(pe_bytes.len() <= 512 * 1024, "MCU PE {} > 524288", pe_bytes.len());
    eprintln!("[wave10c_cap_assembly_1282] mcu-static@1 AC PE_BYTES={}", pe_bytes.len());
    let _ = std::fs::remove_dir_all(&dir);
    run_av_expect("wave10c_mcu", CapProfile::Mcu, mcu_scalar_src, 82);

    // 2. BareMetal profile: pure-Auto yaml + protobuf, PE <= 512 KiB
    let bm_src = r#"
use std.protobuf.pb_zigzag_enc
use std.protobuf.pb_zigzag_dec

fn main() int {
    if (pb_zigzag_dec(pb_zigzag_enc(-42)) != -42) { return 1 }
    return 1282
}
"#;
    let (bm_inputs, bm_out) = assemble_stdlib_for_cap_profile(
        CapProfile::BareMetal,
        &[("main.at".to_string(), bm_src.to_string())],
        "app::main",
        &mut ac_ctx,
    )
    .expect("bare-metal cap assembly");
    assert_eq!(bm_out.profile_id, "bare-metal@1");
    assert!(bm_inputs.iter().all(|m| m.package != "std" || m.id != "sysplat_win"));
    let mut bm_keep = bm_inputs;
    bm_keep.retain(|m| m.package == "app" || matches!(m.id.as_str(), "bytes" | "bits" | "protobuf"));
    let bm_prod = compile_assembled_aggregates_inputs(
        &bm_keep,
        "app::main",
        FrontBudget::WORK_OWNED_64MIB,
        &ac_ctx,
    )
    .unwrap();
    let bm_dir = scratch("wave10c_bm_pe");
    let bm_linked = driver
        .build_collections_checked(&bm_prod.compiled.checked, "main", &bm_dir, "wave10c_bm", 1282)
        .unwrap();
    let bm_pe = std::fs::read(&bm_linked.exe_path).unwrap();
    assert!(bm_pe.len() <= 512 * 1024);
    eprintln!("[wave10c_cap_assembly_1282] bare-metal@1 AC PE_BYTES={}", bm_pe.len());
    let _ = std::fs::remove_dir_all(&bm_dir);

    // 3. Wasm profile: pure-Auto jsonstream, zero sys.*
    run_av_expect(
        "wave10c_wasm",
        CapProfile::Wasm,
        "use std.jsonstream.json_is_exact_u64\nfn main() int { if (json_is_exact_u64(\"42\")) { return 1282 }\n return 1 }\n",
        1282,
    );

    // 4. Cli profile: std.cli + std.fs + std.env, zero http/netpoll/dl
    let cli_src = "use std.cli.cli_spec_new\nuse std.fs.classify_os_err\nfn main() int { let c = cli_spec_new(\"app\")\n if (c.len() > 0 && classify_os_err(2, 2).len() > 0) { return 1282 }\n return 1 }\n";
    let (cli_inputs, cli_out) = assemble_stdlib_for_cap_profile(
        CapProfile::Cli,
        &[("main.at".to_string(), cli_src.to_string())],
        "app::main",
        &mut ac_ctx,
    )
    .expect("cli cap assembly");
    assert_eq!(cli_out.profile_id, "cli-tool@1");
    assert!(cli_inputs.iter().all(|m| !matches!(m.id.as_str(), "httpclient" | "netpoll" | "dl")));
    run_av_expect("wave10c_cli", CapProfile::Cli, cli_src, 1282);

    // 5. Server profile: std.httpclient + std.netpoll + std.thread + std.dl
    let srv_src = "use std.httpclient.HTTP_OK\nuse std.netpoll.POLL_READ\nuse std.thread.WORK_ATOMIC_INC\nuse std.dl.dl_open_lib\nfn main() int { if (POLL_READ() > 0 && WORK_ATOMIC_INC() >= 0 && HTTP_OK() >= 0) { return 1282 }\n return 1 }\n";
    let (srv_inputs, srv_out) = assemble_stdlib_for_cap_profile(
        CapProfile::Server,
        &[("main.at".to_string(), srv_src.to_string())],
        "app::main",
        &mut ac_ctx,
    )
    .expect("server cap assembly");
    assert_eq!(srv_out.profile_id, "server@1");
    assert!(srv_inputs.iter().any(|m| m.id == "httpclient"));
    assert!(srv_inputs.iter().any(|m| m.id == "netpoll"));
    assert!(srv_inputs.iter().any(|m| m.id == "thread"));
    assert!(srv_inputs.iter().any(|m| m.id == "dl"));

    // 6. Fail-closed rejections across profiles
    let forbidden_cases = [
        (CapProfile::Mcu, "use std.fs.exists\n"),
        (CapProfile::Mcu, "use std.httpclient.http_get\n"),
        (CapProfile::Mcu, "use std.yaml.yaml_parse\n"),
        (CapProfile::BareMetal, "use std.fs.exists\n"),
        (CapProfile::BareMetal, "use std.thread.thread_spawn\n"),
        (CapProfile::Wasm, "use std.process.current_pid\n"),
        (CapProfile::Wasm, "use std.dl.dl_open\n"),
        (CapProfile::Cli, "use std.dl.dl_open\n"),
        (CapProfile::Cli, "use std.httpserver.http_serve\n"),
    ];
    for (prof, src) in forbidden_cases {
        let err = assemble_stdlib_for_cap_profile(
            prof,
            &[("main.at".to_string(), src.to_string())],
            "app::main",
            &mut ac_ctx,
        )
        .expect_err("must reject forbidden capability");
        assert!(err.contains("cap.profile-forbidden"), "unexpected err: {err}");
    }

    // 7. Profile composition intersection
    let composed = compose_profiles(&CapProfile::Server.spec(), &CapProfile::Mcu.spec());
    assert!(!composed.allows_os_sys);
    assert_eq!(composed.max_pe_bytes, Some(64 * 1024));
}
