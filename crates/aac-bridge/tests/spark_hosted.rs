//! Explicit integration lane. Consumes the prepared S3d archive and GNU LLD.
#![cfg(all(target_os = "linux", target_arch = "aarch64", target_env = "gnu"))]

mod support;
use ace_aac_bridge::Mode;
use ace_aac_host_conformance as host;
use ace_native::linux_lang::{build_stdlib_ac_linux_for_target, LinuxAcBuildOutcome};
use ace_native::mn_target::TargetDesc;

#[test]
fn auto_elf_exchanges_ct_and_releases_files() {
    let mir = support::fixture(false);
    exchange(support::request(Mode::CompileTime, &mir, 11), mir);
}

#[test]
fn auto_elf_executes_ct_initializer() {
    let (request, mir) = support::scalar_globals(Mode::CompileTime);
    exchange(request, mir);
}

fn exchange(mut request: ace_aac_bridge::Request, mir: ace_av_core::mir::MirModule) {
    let root = std::env::var_os("AUTO_PLAN_ARTIFACTS").expect("private staging root");
    let stage = tempfile::tempdir_in(root).unwrap();
    let dir = stage.path();
    let input = dir.join("输入 request.bin");
    let output = dir.join("输出 response.bin");
    let runtime = std::path::PathBuf::from(std::env::var_os("ACE_AAC_COLLECTIONS_LIB").unwrap());
    let bridge = env!("CARGO_BIN_EXE_ace-aac-bridge");
    let abc = ace_av_core::encode_abc(&mir).unwrap().to_flat();
    request.inputs.source = *blake3::hash(&abc).as_bytes();
    let metadata = serde_json::to_string(&request).unwrap();
    let mut main = String::from(
        r#"
use app.client.exchange
use app.client.ct_i32
use app.paged.paged_from_flat
fn main() int {
    let abc = List<int>.new()
"#,
    );
    for octet in abc {
        main.push_str(&format!("    abc.push({octet})\n"));
    }
    main.push_str(&format!(
        r#"
    let data = paged_from_flat(abc)
    let response = exchange({bridge:?}, {input:?}, {output:?}, {metadata:?}, data, 5000, 65536)
    let value = ct_i32(response.move)
    if (value.status != 0) {{ return 80 }}
    return value.value
}}
"#
    ));
    let files = vec![
        ("paged.at".into(), host::PAGED_SOURCE.into()),
        (
            "paged_file.at".into(),
            include_str!("../../../aac/support/paged_file.at").into(),
        ),
        ("digest.at".into(), host::DIGEST_SOURCE.into()),
        (
            "client.at".into(),
            include_str!("../../../aac/host/bridge/client.at").into(),
        ),
        ("main.at".into(), main),
    ];
    let native = host::sys_product_backend(
        "spark-ct",
        &files,
        ace_core::source::packages::AssemblyBackend::Ac,
    )
    .unwrap();
    let caps = [
        "platform.mem",
        "platform.file",
        "platform.file.path",
        "platform.process",
    ]
    .map(String::from);
    let built = build_stdlib_ac_linux_for_target(
        TargetDesc::LINUX_AARCH64,
        &native.compiled.checked,
        "main",
        &caps,
        &dir.join("link"),
        &dir.join("client.elf"),
        &runtime,
        1051,
        11,
    );
    let LinuxAcBuildOutcome::Ready {
        link: Some(link), ..
    } = built
    else {
        panic!("build native Auto client: {built:?}");
    };
    let run = ace_native::linux_exec::run_aarch64_elf(&link, &[] as &[&str]).unwrap();
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert_eq!((run.exit_code, run.signal), (Some(7), None), "{stderr}");
    assert!(run.stdout.is_empty());
    let counter = |key: &str| {
        let prefix = format!("MN-COLL {key}=");
        stderr
            .lines()
            .find_map(|line| line.strip_prefix(&prefix))
            .unwrap_or_else(|| panic!("missing {key}: {stderr}"))
            .parse::<u64>()
            .unwrap()
    };
    for key in [
        "live",
        "bytes",
        "invalid",
        "arena_live",
        "arena_invalid",
        "text_metadata",
    ] {
        assert_eq!(counter(key), 0, "{key}: {stderr}");
    }
    assert_ne!(counter("allocs"), 0);
    assert_eq!(counter("allocs"), counter("frees"));
    assert!(!input.exists() && !output.exists());
    stage.close().unwrap();
}
