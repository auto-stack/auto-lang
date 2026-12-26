//! PLAN-1463: Spark Linux ARM64 Auto compile-time execution entry (`invoke_ct`)
//! and bridge domain verification.
//!
//! Explicit Spark ELF integration lane. Consumes the prepared S3d archive
//! (`ACE_AAC_COLLECTIONS_LIB`), GNU LLD (`ACE_LINUX_ELF_LINKER`), private
//! staging root (`AUTO_PLAN_ARTIFACTS`), and the real `ace-aac-bridge` binary.
#![cfg(all(target_os = "linux", target_arch = "aarch64", target_env = "gnu"))]

use ace_aac_bridge::{
    Client, Domains, FailureKind, InputIdentity, Mode, Options, Outcome, Request, Response, Value,
};
use ace_aac_host_conformance as host;
use ace_av_core::abc::decode_abc;
use ace_av_core::av::{CancelFlag, ExecLimits};
use ace_av_core::contract::MIR_DATA_SCHEMA;
use ace_av_core::mir::{
    BinOp, FnSig, MirBlock, MirConst, MirFunction, MirInstr, MirModule, MirSlot, MirType,
    OwnerScope, SlotKind, Terminator,
};
use ace_av_core::{encode_abc, execute, verify_abc, ExecOutcome, Value as AvValue};
use ace_native::link_driver::ElfLink;
use ace_native::linux_exec::run_aarch64_elf;
use ace_native::linux_lang::{build_stdlib_ac_linux_for_target, LinuxAcBuildOutcome};
use ace_native::mn_target::TargetDesc;
use serde::de::DeserializeOwned;
use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

const EXPECTED_I32: i32 = 42;
const OWNER_MODULE: &str = "app.main";
const HEADER_BYTES: usize = 44;
const EM_AARCH64: u16 = 183;

const GRAMMAR_PIN: &str = "0102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f20";
const SDK_PIN: &str = "2122232425262728292a2b2c2d2e2f303132333435363738393a3b3c3d3e3f40";
const PASS_PIN: &str = "4142434445464748494a4b4c4d4e4f505152535455565758595a5b5c5d5e5f60";
const DEP_PIN: &str = "6162636465666768696a6b6c6d6e6f707172737475767778797a7b7c7d7e7f80";

const DRIVER_SOURCE: &str = include_str!("m5_spark_ct_entry/driver.at");
const PAGED_FILE_SOURCE: &str = include_str!("../../../aac/support/paged_file.at");
const CLIENT_SOURCE: &str = include_str!("../../../aac/host/bridge/client.at");
const CT_DOMAINS_WIN_SOURCE: &str = include_str!("../../../aac/host/cte-entry/ct_domains_win.at");
const CT_DOMAINS_LNX_SOURCE: &str = include_str!("../../../aac/host/cte-entry/ct_domains_lnx.at");
const INVOKE_SOURCE: &str = include_str!("../../../aac/host/cte-entry/invoke.at");

struct DecodedFrame<T> {
    metadata: T,
    payload: Vec<u8>,
    body_hash: [u8; 32],
}

fn staging_dir() -> tempfile::TempDir {
    let root = std::env::var_os("AUTO_PLAN_ARTIFACTS")
        .expect("set AUTO_PLAN_ARTIFACTS to the plan private staging root");
    tempfile::tempdir_in(root).expect("create staging dir in AUTO_PLAN_ARTIFACTS")
}

fn bridge_path() -> PathBuf {
    let path = PathBuf::from(env!("CARGO_BIN_EXE_ace-aac-bridge"));
    assert!(
        path.is_absolute() && path.is_file(),
        "bridge missing: {path:?}"
    );
    path
}

fn collections_lib_path() -> PathBuf {
    let path = PathBuf::from(
        std::env::var_os("ACE_AAC_COLLECTIONS_LIB")
            .expect("set ACE_AAC_COLLECTIONS_LIB to prepared runtime-dev archive"),
    );
    assert!(
        path.is_absolute() && path.is_file(),
        "collections lib missing: {path:?}"
    );
    path
}

fn assert_aarch64_elf(path: &Path) -> blake3::Hash {
    let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("read ELF {path:?}: {e}"));
    assert!(bytes.len() >= 20, "ELF too short: {path:?}");
    assert_eq!(&bytes[0..4], b"\x7fELF", "not ELF magic: {path:?}");
    assert_eq!(bytes[4], 2, "expected ELFCLASS64: {path:?}");
    assert_eq!(bytes[5], 1, "expected ELFDATA2LSB: {path:?}");
    let e_machine = u16::from_le_bytes([bytes[18], bytes[19]]);
    assert_eq!(
        e_machine, EM_AARCH64,
        "expected EM_AARCH64 (183), got {e_machine} for {path:?}"
    );
    blake3::hash(&bytes)
}

fn parse_hex32(hex: &str) -> [u8; 32] {
    assert_eq!(hex.len(), 64, "expected 64 hex chars: {hex}");
    let mut out = [0u8; 32];
    for i in 0..32 {
        out[i] = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).expect("valid hex byte");
    }
    out
}

/// Build a pure, capability-free, global-free `MirModule::new_data` computing `19 + 23 = 42`
/// under `OwnerScope { schema: MIR_DATA_SCHEMA, module: "app.main" }`.
fn scalar_data_mir() -> (MirModule, OwnerScope, Vec<u8>) {
    let owner = OwnerScope {
        schema: MIR_DATA_SCHEMA.into(),
        module: OWNER_MODULE.into(),
    };
    let mut mir = MirModule::new_data(owner.clone());
    mir.types = vec![
        MirType::I32,
        MirType::Fn(FnSig {
            params: vec![],
            result: 0,
        }),
    ];
    mir.consts = vec![MirConst::I32(19), MirConst::I32(23)];
    mir.funcs.push(MirFunction {
        owner: owner.clone(),
        name: "entry".into(),
        sig: 1,
        slots: vec![
            MirSlot {
                kind: SlotKind::Temp,
                ty: 0,
                name: None,
            },
            MirSlot {
                kind: SlotKind::Temp,
                ty: 0,
                name: None,
            },
            MirSlot {
                kind: SlotKind::Temp,
                ty: 0,
                name: None,
            },
        ],
        blocks: vec![MirBlock {
            instrs: vec![
                MirInstr::Const { dst: 0, value: 0 },
                MirInstr::Const { dst: 1, value: 1 },
                MirInstr::Bin {
                    dst: 2,
                    op: BinOp::AddI32,
                    lhs: 0,
                    rhs: 1,
                },
            ],
            term: Terminator::Return { value: 2 },
        }],
        entry: 0,
        source_snapshot: 0,
        spans: vec![],
        env: None,
    });
    assert!(mir.capabilities.is_empty());
    assert!(mir.globals.is_empty());
    assert!(mir.init.is_empty());
    let abc = encode_abc(&mir).expect("encode scalar data MIR").to_flat();
    (mir, owner, abc)
}

/// Build a pure `MirModule::new_data` returning `bool(true)` for return-type mismatch controls.
fn bool_data_mir() -> (MirModule, OwnerScope, Vec<u8>) {
    let owner = OwnerScope {
        schema: MIR_DATA_SCHEMA.into(),
        module: OWNER_MODULE.into(),
    };
    let mut mir = MirModule::new_data(owner.clone());
    mir.types = vec![
        MirType::Bool,
        MirType::Fn(FnSig {
            params: vec![],
            result: 0,
        }),
    ];
    mir.consts = vec![MirConst::Bool(true)];
    mir.funcs.push(MirFunction {
        owner: owner.clone(),
        name: "entry".into(),
        sig: 1,
        slots: vec![MirSlot {
            kind: SlotKind::Temp,
            ty: 0,
            name: None,
        }],
        blocks: vec![MirBlock {
            instrs: vec![MirInstr::Const { dst: 0, value: 0 }],
            term: Terminator::Return { value: 0 },
        }],
        entry: 0,
        source_snapshot: 0,
        spans: vec![],
        env: None,
    });
    let abc = encode_abc(&mir).expect("encode bool data MIR").to_flat();
    (mir, owner, abc)
}

fn verify_offline_oracle(abc: &[u8], owner: &OwnerScope, expected: AvValue) {
    let decoded = decode_abc(abc).expect("offline decode ABC");
    let loaded = verify_abc(decoded, owner).expect("offline verify ABC");
    let (outcome, trace) = execute(&loaded, &ExecLimits::default(), &CancelFlag::default());
    match outcome {
        ExecOutcome::Success { value, steps } => {
            assert_eq!(value, expected, "offline oracle value mismatch");
            assert!(steps > 0, "offline oracle executed 0 steps");
            assert_eq!(trace.frames_remaining, 0, "offline oracle leaked frames");
        }
        other => panic!("offline oracle failed: {other:?}"),
    }
}

fn reference_request(abc: &[u8], request_path: &Path, remaining_ms: u32) -> Request {
    let path_str = request_path.to_str().expect("UTF-8 request path");
    let path_hash = blake3::hash(path_str.as_bytes());
    let mut id = [0u8; 16];
    id.copy_from_slice(&path_hash.as_bytes()[..16]);
    Request {
        id,
        mode: Mode::CompileTime,
        domains: Domains::spark(Mode::CompileTime).expect("Spark CompileTime domains"),
        inputs: InputIdentity {
            source: *blake3::hash(abc).as_bytes(),
            grammar: parse_hex32(GRAMMAR_PIN),
            passes: parse_hex32(PASS_PIN),
            stdlib: parse_hex32(SDK_PIN),
            dependencies: parse_hex32(DEP_PIN),
        },
        owner: OWNER_MODULE.into(),
        mir_schema: MIR_DATA_SCHEMA.into(),
        options: Options {
            remaining_ms,
            ..Default::default()
        },
        capabilities: vec![],
        external_provider: None,
        globals: vec![],
        initializers: vec![],
    }
}

fn expected_request_id(request_path: &Path) -> [u8; 16] {
    let h = blake3::hash(request_path.to_str().expect("UTF-8 path").as_bytes());
    let mut id = [0u8; 16];
    id.copy_from_slice(&h.as_bytes()[..16]);
    id
}

fn decode_wire_frame<T: DeserializeOwned>(
    bytes: &[u8],
    expected_magic: &[u8; 4],
) -> DecodedFrame<T> {
    assert!(
        bytes.len() >= HEADER_BYTES,
        "wire frame shorter than 44 B header: {}",
        bytes.len()
    );
    assert_eq!(&bytes[0..4], expected_magic, "wire frame magic mismatch");
    let meta_len = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
    let payload_len = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
    assert_eq!(
        bytes.len(),
        HEADER_BYTES + meta_len + payload_len,
        "wire frame length mismatch"
    );
    let meta = &bytes[HEADER_BYTES..HEADER_BYTES + meta_len];
    let payload = &bytes[HEADER_BYTES + meta_len..];
    let mut hasher = blake3::Hasher::new();
    hasher.update(&(meta_len as u32).to_le_bytes());
    hasher.update(&(payload_len as u32).to_le_bytes());
    hasher.update(meta);
    hasher.update(payload);
    let body_hash = *hasher.finalize().as_bytes();
    assert_eq!(
        &bytes[12..44],
        &body_hash,
        "wire frame BLAKE3 checksum mismatch"
    );
    let metadata: T = serde_json::from_slice(meta).expect("decode frame JSON metadata");
    DecodedFrame {
        metadata,
        payload: payload.to_vec(),
        body_hash,
    }
}

fn encode_ar01_frame(response: &Response, payload: &[u8]) -> Vec<u8> {
    let meta = serde_json::to_vec(response).expect("encode response JSON");
    let mut hasher = blake3::Hasher::new();
    hasher.update(&(meta.len() as u32).to_le_bytes());
    hasher.update(&(payload.len() as u32).to_le_bytes());
    hasher.update(&meta);
    hasher.update(payload);
    let body_hash = *hasher.finalize().as_bytes();
    let mut out = Vec::with_capacity(HEADER_BYTES + meta.len() + payload.len());
    out.extend_from_slice(b"AR01");
    out.extend_from_slice(&(meta.len() as u32).to_le_bytes());
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(&body_hash);
    out.extend_from_slice(&meta);
    out.extend_from_slice(payload);
    out
}

fn build_driver_elf(stage: &Path) -> ElfLink {
    let runtime = collections_lib_path();
    let files = vec![
        ("paged.at".into(), host::PAGED_SOURCE.into()),
        ("paged_file.at".into(), PAGED_FILE_SOURCE.into()),
        ("digest.at".into(), host::DIGEST_SOURCE.into()),
        ("client.at".into(), CLIENT_SOURCE.into()),
        ("ct_domains_win.at".into(), CT_DOMAINS_WIN_SOURCE.into()),
        ("ct_domains_lnx.at".into(), CT_DOMAINS_LNX_SOURCE.into()),
        ("invoke.at".into(), INVOKE_SOURCE.into()),
        ("main.at".into(), DRIVER_SOURCE.into()),
    ];
    let native = host::sys_product_backend(
        "m5-spark-ct-entry",
        &files,
        ace_core::source::packages::AssemblyBackend::Ac,
    )
    .expect("assemble and typecheck Spark CT driver");
    let caps = [
        "platform.mem",
        "platform.file",
        "platform.file.path",
        "platform.env",
        "platform.process",
        "platform.clock",
    ]
    .map(String::from);
    let built = build_stdlib_ac_linux_for_target(
        TargetDesc::LINUX_AARCH64,
        &native.compiled.checked,
        "main",
        &caps,
        &stage.join("link"),
        &stage.join("m5_spark_ct_driver.elf"),
        &runtime,
        1463,
        1463,
    );
    let LinuxAcBuildOutcome::Ready {
        link: Some(link), ..
    } = built
    else {
        panic!("build native Spark CT driver ELF failed: {built:?}");
    };
    let _elf_hash = assert_aarch64_elf(&link.exe_path);
    link
}

fn assert_mn_coll_clean(stderr: &str) {
    let counter = |key: &str| {
        let prefix = format!("MN-COLL {key}=");
        stderr
            .lines()
            .find_map(|line| line.strip_prefix(&prefix))
            .unwrap_or_else(|| panic!("missing MN-COLL {key} in stderr:\n{stderr}"))
            .parse::<u64>()
            .unwrap_or_else(|e| panic!("bad MN-COLL {key}: {e}\n{stderr}"))
    };
    for key in [
        "live",
        "bytes",
        "invalid",
        "arena_live",
        "arena_invalid",
        "text_metadata",
    ] {
        assert_eq!(counter(key), 0, "MN-COLL {key} non-zero:\n{stderr}");
    }
    let allocs = counter("allocs");
    let frees = counter("frees");
    assert_ne!(allocs, 0, "MN-COLL allocs == 0:\n{stderr}");
    assert_eq!(allocs, frees, "MN-COLL allocs != frees:\n{stderr}");
}

fn parse_report(path: &Path) -> BTreeMap<String, String> {
    let text =
        std::fs::read_to_string(path).unwrap_or_else(|e| panic!("read report {path:?}: {e}"));
    let mut map = BTreeMap::new();
    for line in text.lines() {
        if let Some((k, v)) = line.split_once('=') {
            map.insert(k.to_string(), v.to_string());
        }
    }
    map
}

fn write_executable_script(path: &Path, body: &str) {
    std::fs::write(path, body).expect("write helper script");
    let mut perms = std::fs::metadata(path).unwrap().permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(path, perms).unwrap();
}

/// Transparent pass-through observer: copies request and response frames verbatim
/// without modifying a single byte, forwarding all arguments to the real bridge.
fn make_transparent_observer(
    dir: &Path,
    real_bridge: &Path,
    cap_req: &Path,
    cap_resp: &Path,
    invoked_marker: &Path,
) -> PathBuf {
    let script = dir.join("observe_bridge.sh");
    let body = format!(
        "#!/bin/sh\nset -u\nprintf 'invoked\\n' > {marker:?}\nif [ \"$#\" -ge 2 ] && [ -f \"$2\" ]; then cp -- \"$2\" {cap_req:?}; fi\n{bridge:?} \"$@\"\nrc=$?\nif [ \"$#\" -ge 3 ] && [ -f \"$3\" ]; then cp -- \"$3\" {cap_resp:?}; fi\nexit \"$rc\"\n",
        marker = invoked_marker.to_str().unwrap(),
        cap_req = cap_req.to_str().unwrap(),
        bridge = real_bridge.to_str().unwrap(),
        cap_resp = cap_resp.to_str().unwrap(),
    );
    write_executable_script(&script, &body);
    script
}

fn write_driver_cfg(case_dir: &Path, lines: &[&str]) -> String {
    let cfg_path = case_dir.join("c.txt");
    let mut body = lines.join("\n");
    body.push_str("\nEND");
    std::fs::write(&cfg_path, body).expect("write driver cfg");
    let root = PathBuf::from(std::env::var_os("AUTO_PLAN_ARTIFACTS").unwrap());
    let rel = cfg_path
        .strip_prefix(&root)
        .expect("case_dir must live inside AUTO_PLAN_ARTIFACTS")
        .to_str()
        .expect("UTF-8 relative cfg path")
        .to_string();
    assert!(
        rel.len() < 60,
        "relative cfg path must stay <60 bytes: {rel}"
    );
    rel
}

fn run_driver_reference(
    link: &ElfLink,
    case_dir: &Path,
    tool: &Path,
    request_path: &Path,
    response_path: &Path,
    abc_path: &Path,
    request: &Request,
    timeout_ms: i32,
) -> (BTreeMap<String, String>, Option<Vec<u8>>) {
    let meta_path = case_dir.join("metadata.json");
    let frame_out = case_dir.join("frame.ar01");
    let report_out = case_dir.join("report.txt");
    std::fs::write(&meta_path, serde_json::to_string(request).unwrap()).unwrap();
    let timeout_str = timeout_ms.to_string();
    let rel_cfg = write_driver_cfg(
        case_dir,
        &[
            "reference",
            tool.to_str().unwrap(),
            request_path.to_str().unwrap(),
            response_path.to_str().unwrap(),
            abc_path.to_str().unwrap(),
            meta_path.to_str().unwrap(),
            &timeout_str,
            frame_out.to_str().unwrap(),
            report_out.to_str().unwrap(),
        ],
    );
    let run = run_aarch64_elf(link, &[rel_cfg.as_str()]).expect("run reference ELF");
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert_eq!(
        (run.exit_code, run.signal),
        (Some(0), None),
        "driver failed: {stderr}"
    );
    assert!(run.stdout.is_empty(), "unexpected stdout: {:?}", run.stdout);
    assert_mn_coll_clean(&stderr);
    let report = parse_report(&report_out);
    let frame = frame_out
        .exists()
        .then(|| std::fs::read(&frame_out).unwrap());
    (report, frame)
}

#[allow(clippy::too_many_arguments)]
fn run_driver_invoke_ct(
    link: &ElfLink,
    case_dir: &Path,
    tool: &Path,
    request_path: &Path,
    response_path: &Path,
    abc_path: &Path,
    source_pin: &str,
    grammar_pin: &str,
    sdk_pin: &str,
    pass_pin: &str,
    dep_pin: &str,
    expected: &str,
    budget_ms: i32,
) -> (BTreeMap<String, String>, Option<Vec<u8>>) {
    let frame_out = case_dir.join("frame.ar01");
    let report_out = case_dir.join("report.txt");
    let budget_str = budget_ms.to_string();
    let rel_cfg = write_driver_cfg(
        case_dir,
        &[
            "invoke_ct",
            tool.to_str().unwrap(),
            request_path.to_str().unwrap(),
            response_path.to_str().unwrap(),
            abc_path.to_str().unwrap(),
            source_pin,
            grammar_pin,
            sdk_pin,
            pass_pin,
            dep_pin,
            expected,
            &budget_str,
            frame_out.to_str().unwrap(),
            report_out.to_str().unwrap(),
        ],
    );
    let run = run_aarch64_elf(link, &[rel_cfg.as_str()]).expect("run invoke_ct ELF");
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert_eq!(
        (run.exit_code, run.signal),
        (Some(0), None),
        "driver failed: {stderr}"
    );
    assert!(run.stdout.is_empty(), "unexpected stdout: {:?}", run.stdout);
    assert_mn_coll_clean(&stderr);
    let report = parse_report(&report_out);
    let frame = frame_out
        .exists()
        .then(|| std::fs::read(&frame_out).unwrap());
    (report, frame)
}

#[test]
fn v01_reference_ct_and_mir_identity_distinction() {
    let started = Instant::now();
    let stage = staging_dir();
    let bridge = bridge_path();
    let bridge_hash = assert_aarch64_elf(&bridge);
    let link = build_driver_elf(stage.path());

    let (_mir, owner, abc) = scalar_data_mir();
    verify_offline_oracle(&abc, &owner, AvValue::I32(EXPECTED_I32));
    let abc_path = stage.path().join("scalar.abc");
    std::fs::write(&abc_path, &abc).unwrap();

    // 1) Direct real bridge on Reference path (explicit Domains::spark(CompileTime)).
    let direct_dir = stage.path().join("ref-direct");
    std::fs::create_dir(&direct_dir).unwrap();
    let req_path = direct_dir.join("输入 request.bin");
    let resp_path = direct_dir.join("输出 response.bin");
    let req = reference_request(&abc, &req_path, 5000);
    let (report, frame_bytes) = run_driver_reference(
        &link,
        &direct_dir,
        &bridge,
        &req_path,
        &resp_path,
        &abc_path,
        &req,
        5000,
    );
    assert_eq!(
        report["exchange_status"], "0",
        "direct reference exchange failed: {report:?}"
    );
    assert_eq!(
        report["ct_i32_status"], "0",
        "direct reference ct_i32 failed: {report:?}"
    );
    assert_eq!(report["ct_i32_value"], EXPECTED_I32.to_string());
    assert!(
        !req_path.exists() && !resp_path.exists(),
        "reference left exchange files behind"
    );
    let resp_frame: DecodedFrame<Response> = decode_wire_frame(
        frame_bytes.as_deref().expect("reference AR01 frame"),
        b"AR01",
    );
    assert_eq!(resp_frame.metadata.id, req.id);
    assert!(resp_frame.payload.is_empty());
    assert!(matches!(
        resp_frame.metadata.outcome,
        Outcome::Value {
            value: Value::I32(EXPECTED_I32),
            ..
        }
    ));

    // 2) Transparent observer pass-through on Reference path: verify AQ01/AR01 wire correlation.
    let obs_dir = stage.path().join("ref-observed");
    std::fs::create_dir(&obs_dir).unwrap();
    let cap_req = obs_dir.join("captured.aq01");
    let cap_resp = obs_dir.join("captured.ar01");
    let marker = obs_dir.join("invoked.flag");
    let observer = make_transparent_observer(&obs_dir, &bridge, &cap_req, &cap_resp, &marker);
    let obs_req_path = obs_dir.join("request.bin");
    let obs_resp_path = obs_dir.join("response.bin");
    let obs_req = reference_request(&abc, &obs_req_path, 5000);
    let (obs_report, obs_frame) = run_driver_reference(
        &link,
        &obs_dir,
        &observer,
        &obs_req_path,
        &obs_resp_path,
        &abc_path,
        &obs_req,
        5000,
    );
    assert_eq!(obs_report["exchange_status"], "0");
    assert_eq!(obs_report["ct_i32_value"], EXPECTED_I32.to_string());
    assert!(marker.exists(), "observer was not invoked");
    assert!(!obs_req_path.exists() && !obs_resp_path.exists());
    let aq01: DecodedFrame<Request> = decode_wire_frame(&std::fs::read(&cap_req).unwrap(), b"AQ01");
    let ar01: DecodedFrame<Response> =
        decode_wire_frame(&std::fs::read(&cap_resp).unwrap(), b"AR01");
    assert_eq!(
        obs_frame.as_deref().unwrap(),
        std::fs::read(&cap_resp).unwrap().as_slice()
    );
    assert_eq!(aq01.metadata, obs_req);
    assert_eq!(aq01.payload, abc);
    assert_eq!(ar01.metadata.id, aq01.metadata.id);
    assert_eq!(ar01.metadata.request_hash, aq01.body_hash);

    // 3) Identity refusal: empty owner must fail with bridge.mir-identity (NOT bridge.domains).
    let empty_owner_dir = stage.path().join("ref-empty-owner");
    std::fs::create_dir(&empty_owner_dir).unwrap();
    let eo_req_path = empty_owner_dir.join("request.bin");
    let eo_resp_path = empty_owner_dir.join("response.bin");
    let mut eo_req = reference_request(&abc, &eo_req_path, 5000);
    eo_req.owner.clear();
    let (eo_report, eo_frame) = run_driver_reference(
        &link,
        &empty_owner_dir,
        &bridge,
        &eo_req_path,
        &eo_resp_path,
        &abc_path,
        &eo_req,
        5000,
    );
    assert_eq!(eo_report["exchange_status"], "0");
    assert_eq!(eo_report["ct_i32_status"], "-6");
    assert!(!eo_req_path.exists() && !eo_resp_path.exists());
    let eo_ar01: DecodedFrame<Response> = decode_wire_frame(eo_frame.as_deref().unwrap(), b"AR01");
    match eo_ar01.metadata.outcome {
        Outcome::Failure { error } => {
            assert_eq!(error.kind, FailureKind::Admission);
            assert_ne!(
                error.code, "bridge.domains",
                "corrupt ABC must pass domain admission and fail at ABC decode, got: {error:?}"
            );
            assert_eq!(error.code, "bridge.mir-identity");
        }
        other => panic!("expected bridge.mir-identity for empty owner, got {other:?}"),
    }

    // 4) Identity refusal: mismatched mir_schema must fail with bridge.mir-identity.
    let bad_schema_dir = stage.path().join("ref-bad-schema");
    std::fs::create_dir(&bad_schema_dir).unwrap();
    let bs_req_path = bad_schema_dir.join("request.bin");
    let bs_resp_path = bad_schema_dir.join("response.bin");
    let mut bs_req = reference_request(&abc, &bs_req_path, 5000);
    bs_req.mir_schema = ace_av_core::contract::MIR_SCHEMA.into();
    let (bs_report, bs_frame) = run_driver_reference(
        &link,
        &bad_schema_dir,
        &bridge,
        &bs_req_path,
        &bs_resp_path,
        &abc_path,
        &bs_req,
        5000,
    );
    assert_eq!(bs_report["exchange_status"], "0");
    assert_eq!(bs_report["ct_i32_status"], "-6");
    assert!(!bs_req_path.exists() && !bs_resp_path.exists());
    let bs_ar01: DecodedFrame<Response> = decode_wire_frame(bs_frame.as_deref().unwrap(), b"AR01");
    match bs_ar01.metadata.outcome {
        Outcome::Failure { error } => {
            assert_eq!(error.kind, FailureKind::Admission);
            assert_ne!(
                error.code, "bridge.domains",
                "corrupt ABC must pass domain admission and fail at ABC decode, got: {error:?}"
            );
            assert_eq!(error.code, "bridge.mir-identity");
        }
        other => panic!("expected bridge.mir-identity for schema mismatch, got {other:?}"),
    }

    eprintln!(
        "V-01 PASS bridge={} abc_blake3={} expected={} elapsed={:.3}s",
        bridge_hash.to_hex(),
        blake3::hash(&abc).to_hex(),
        EXPECTED_I32,
        started.elapsed().as_secs_f64()
    );
    stage.close().unwrap();
}

#[test]
fn v02_real_invoke_ct_entry_end_to_end() {
    let started = Instant::now();
    let stage = staging_dir();
    let bridge = bridge_path();
    let bridge_hash = assert_aarch64_elf(&bridge);
    let link = build_driver_elf(stage.path());

    let (_mir, owner, abc) = scalar_data_mir();
    verify_offline_oracle(&abc, &owner, AvValue::I32(EXPECTED_I32));
    let source_pin = blake3::hash(&abc).to_hex().to_string();
    let abc_path = stage.path().join("scalar.abc");
    std::fs::write(&abc_path, &abc).unwrap();

    // 1) Transparent observer pass-through on real `invoke_ct` to record exact AQ01 & AR01 frames.
    let obs_dir = stage.path().join("invoke-observed");
    std::fs::create_dir(&obs_dir).unwrap();
    let cap_req = obs_dir.join("captured.aq01");
    let cap_resp = obs_dir.join("captured.ar01");
    let marker = obs_dir.join("invoked.flag");
    let observer = make_transparent_observer(&obs_dir, &bridge, &cap_req, &cap_resp, &marker);
    let req_path = obs_dir.join("输入 invoke_req.bin");
    let resp_path = obs_dir.join("输出 invoke_resp.bin");

    let (obs_report, obs_frame) = run_driver_invoke_ct(
        &link,
        &obs_dir,
        &observer,
        &req_path,
        &resp_path,
        &abc_path,
        &source_pin,
        GRAMMAR_PIN,
        SDK_PIN,
        PASS_PIN,
        DEP_PIN,
        "int",
        5000,
    );
    assert!(
        marker.exists(),
        "invoke_ct did not reach the bridge process"
    );
    assert!(
        !req_path.exists() && !resp_path.exists(),
        "invoke_ct left exchange files behind"
    );
    let aq01: DecodedFrame<Request> = decode_wire_frame(&std::fs::read(&cap_req).unwrap(), b"AQ01");
    let ar01: DecodedFrame<Response> =
        decode_wire_frame(&std::fs::read(&cap_resp).unwrap(), b"AR01");
    assert_eq!(
        obs_frame.as_deref().unwrap(),
        std::fs::read(&cap_resp).unwrap().as_slice()
    );

    // Always verify non-domain fields and wire correlation so any failure is unambiguously attributed.
    assert_eq!(aq01.metadata.id, expected_request_id(&req_path));
    assert_eq!(aq01.metadata.mode, Mode::CompileTime);
    assert_eq!(aq01.metadata.owner, OWNER_MODULE);
    assert_eq!(aq01.metadata.mir_schema, MIR_DATA_SCHEMA);
    assert_eq!(aq01.metadata.inputs.source, *blake3::hash(&abc).as_bytes());
    assert_eq!(aq01.metadata.inputs.grammar, parse_hex32(GRAMMAR_PIN));
    assert_eq!(aq01.metadata.inputs.stdlib, parse_hex32(SDK_PIN));
    assert_eq!(aq01.metadata.inputs.passes, parse_hex32(PASS_PIN));
    assert_eq!(aq01.metadata.inputs.dependencies, parse_hex32(DEP_PIN));
    assert!(aq01.metadata.capabilities.is_empty());
    assert!(aq01.metadata.globals.is_empty());
    assert!(aq01.metadata.initializers.is_empty());
    assert_eq!(aq01.payload, abc);
    assert_eq!(ar01.metadata.id, aq01.metadata.id);
    assert_eq!(ar01.metadata.request_hash, aq01.body_hash);

    // 2) Direct connection to real `ace-aac-bridge` (no proxy).
    let direct_dir = stage.path().join("invoke-direct");
    std::fs::create_dir(&direct_dir).unwrap();
    let d_req = direct_dir.join("request.bin");
    let d_resp = direct_dir.join("response.bin");
    let (direct_report, direct_frame) = run_driver_invoke_ct(
        &link,
        &direct_dir,
        &bridge,
        &d_req,
        &d_resp,
        &abc_path,
        &source_pin,
        GRAMMAR_PIN,
        SDK_PIN,
        PASS_PIN,
        DEP_PIN,
        "int",
        5000,
    );
    assert!(
        !d_req.exists() && !d_resp.exists(),
        "direct invoke_ct left exchange files behind"
    );
    let direct_ar01: DecodedFrame<Response> =
        decode_wire_frame(direct_frame.as_deref().expect("direct AR01 frame"), b"AR01");
    assert_eq!(direct_ar01.metadata.id, expected_request_id(&d_req));
    assert_eq!(obs_report["ct_status"], direct_report["ct_status"]);

    eprintln!(
        "V-02 OBSERVED bridge={} ct_status={} aq01_domains={:?} aq01_hash={} outcome={:?} elapsed={:.3}s",
        bridge_hash.to_hex(),
        obs_report["ct_status"],
        aq01.metadata.domains,
        blake3::Hash::from(aq01.body_hash).to_hex(),
        ar01.metadata.outcome,
        started.elapsed().as_secs_f64()
    );

    assert_eq!(
        obs_report["ct_status"], "0",
        "real invoke_ct failed (observed domains={:?}, outcome={:?})",
        aq01.metadata.domains, ar01.metadata.outcome
    );
    assert_eq!(
        aq01.metadata.domains,
        Domains::spark(Mode::CompileTime).unwrap(),
        "invoke_ct did not emit Spark CompileTime domains"
    );
    assert!(matches!(
        ar01.metadata.outcome,
        Outcome::Value {
            value: Value::I32(EXPECTED_I32),
            ..
        }
    ));
    assert!(matches!(
        direct_ar01.metadata.outcome,
        Outcome::Value {
            value: Value::I32(EXPECTED_I32),
            ..
        }
    ));

    // 3) Also verify explicit `i32` lane alias via direct bridge.
    let i32_dir = stage.path().join("invoke-i32");
    std::fs::create_dir(&i32_dir).unwrap();
    let i_req = i32_dir.join("request.bin");
    let i_resp = i32_dir.join("response.bin");
    let (i32_report, i32_frame) = run_driver_invoke_ct(
        &link,
        &i32_dir,
        &bridge,
        &i_req,
        &i_resp,
        &abc_path,
        &source_pin,
        GRAMMAR_PIN,
        SDK_PIN,
        PASS_PIN,
        DEP_PIN,
        "i32",
        5000,
    );
    assert_eq!(i32_report["ct_status"], "0");
    assert!(!i_req.exists() && !i_resp.exists());
    let i32_ar01: DecodedFrame<Response> =
        decode_wire_frame(i32_frame.as_deref().unwrap(), b"AR01");
    assert!(matches!(
        i32_ar01.metadata.outcome,
        Outcome::Value {
            value: Value::I32(EXPECTED_I32),
            ..
        }
    ));

    stage.close().unwrap();
}

#[test]
fn v02_distinguishes_bridge_failure_frame_from_transport_error() {
    let started = Instant::now();
    let stage = staging_dir();
    let bridge = bridge_path();
    let link = build_driver_elf(stage.path());

    // 1) Corrupt ABC sent to real bridge -> bridge returns exit 0 with valid AR01 Outcome::Failure
    //    -> invoke_ct MUST return CtResult.status == 1 with non-empty verified AR01 frame.
    let bad_abc = b"NOT-VALID-ABC-PAYLOAD".to_vec();
    let bad_pin = blake3::hash(&bad_abc).to_hex().to_string();
    let bad_abc_path = stage.path().join("bad.abc");
    std::fs::write(&bad_abc_path, &bad_abc).unwrap();

    let fail_dir = stage.path().join("failure-frame");
    std::fs::create_dir(&fail_dir).unwrap();
    let f_req = fail_dir.join("request.bin");
    let f_resp = fail_dir.join("response.bin");
    let (f_report, f_frame) = run_driver_invoke_ct(
        &link,
        &fail_dir,
        &bridge,
        &f_req,
        &f_resp,
        &bad_abc_path,
        &bad_pin,
        GRAMMAR_PIN,
        SDK_PIN,
        PASS_PIN,
        DEP_PIN,
        "int",
        5000,
    );
    assert_eq!(
        f_report["ct_status"], "1",
        "expected status=1 failure frame: {f_report:?}"
    );
    assert!(!f_req.exists() && !f_resp.exists());
    let ar01: DecodedFrame<Response> =
        decode_wire_frame(f_frame.as_deref().expect("AR01 failure frame"), b"AR01");
    assert_eq!(ar01.metadata.id, expected_request_id(&f_req));
    let Outcome::Failure { error } = ar01.metadata.outcome else {
        panic!("expected Outcome::Failure, got {:?}", ar01.metadata.outcome);
    };
    assert_eq!(error.kind, FailureKind::Admission);
    assert_ne!(
        error.code, "bridge.domains",
        "corrupt ABC must pass domain admission and fail at ABC decode, got: {error:?}"
    );

    // 2) Missing bridge binary -> transport error (exit 127), empty frame, request cleaned up.
    let miss_dir = stage.path().join("transport-missing");
    std::fs::create_dir(&miss_dir).unwrap();
    let m_req = miss_dir.join("request.bin");
    let m_resp = miss_dir.join("response.bin");
    let missing_tool = miss_dir.join("nonexistent-bridge-tool");
    let (m_report, m_frame) = run_driver_invoke_ct(
        &link,
        &miss_dir,
        &missing_tool,
        &m_req,
        &m_resp,
        &bad_abc_path,
        &bad_pin,
        GRAMMAR_PIN,
        SDK_PIN,
        PASS_PIN,
        DEP_PIN,
        "int",
        5000,
    );
    assert_eq!(
        m_report["ct_status"], "127",
        "missing tool should be transport 127: {m_report:?}"
    );
    assert_eq!(m_report["frame_len"], "0");
    assert!(m_frame.is_none());
    assert!(!m_req.exists() && !m_resp.exists());

    // 3) Bridge supervisor exit 5 (tool failure) -> transport error (status == 5), empty frame.
    let exit5_dir = stage.path().join("transport-exit5");
    std::fs::create_dir(&exit5_dir).unwrap();
    let exit5_tool = exit5_dir.join("exit5_tool.sh");
    write_executable_script(&exit5_tool, "#!/bin/sh\nexit 5\n");
    let e_req = exit5_dir.join("request.bin");
    let e_resp = exit5_dir.join("response.bin");
    let (e_report, e_frame) = run_driver_invoke_ct(
        &link,
        &exit5_dir,
        &exit5_tool,
        &e_req,
        &e_resp,
        &bad_abc_path,
        &bad_pin,
        GRAMMAR_PIN,
        SDK_PIN,
        PASS_PIN,
        DEP_PIN,
        "int",
        5000,
    );
    assert_eq!(
        e_report["ct_status"], "5",
        "exit-5 tool should be transport 5: {e_report:?}"
    );
    assert_eq!(e_report["frame_len"], "0");
    assert!(e_frame.is_none());
    assert!(!e_req.exists() && !e_resp.exists());

    eprintln!(
        "V-02 FAILURE-VS-TRANSPORT PASS failure_code={} missing=127 tool_exit=5 elapsed={:.3}s",
        error.code,
        started.elapsed().as_secs_f64()
    );
    stage.close().unwrap();
}

#[test]
fn v03_single_variable_domain_and_abi_refusals() {
    let started = Instant::now();
    let stage = staging_dir();
    let bridge = bridge_path();
    let link = build_driver_elf(stage.path());

    let (_mir, _owner, abc) = scalar_data_mir();
    let abc_path = stage.path().join("scalar.abc");
    std::fs::write(&abc_path, &abc).unwrap();

    type Mutator = (&'static str, fn(&mut Domains));
    let mutations: [Mutator; 5] = [
        ("bad-build", |d| d.build = "x86_64-pc-windows-msvc".into()),
        ("bad-host", |d| d.host = "x86_64-pc-windows-msvc".into()),
        ("bad-target", |d| d.target = "x86_64-pc-windows-msvc".into()),
        ("bad-abi", |d| d.abi = "aapcs64/priv-i32-bool-v1".into()),
        ("bad-execution", |d| d.execution = "native-object".into()),
    ];

    for (label, mutate) in mutations {
        let dir = stage.path().join(label);
        std::fs::create_dir(&dir).unwrap();
        let req_path = dir.join("request.bin");
        let resp_path = dir.join("response.bin");
        let mut req = reference_request(&abc, &req_path, 5000);
        mutate(&mut req.domains);
        let (report, frame) = run_driver_reference(
            &link, &dir, &bridge, &req_path, &resp_path, &abc_path, &req, 5000,
        );
        assert_eq!(
            report["exchange_status"], "0",
            "{label}: expected AR01 frame"
        );
        assert_eq!(
            report["ct_i32_status"], "-6",
            "{label}: ct_i32 must reject failure frame"
        );
        assert!(
            !req_path.exists() && !resp_path.exists(),
            "{label}: files leaked"
        );
        let ar01: DecodedFrame<Response> = decode_wire_frame(frame.as_deref().unwrap(), b"AR01");
        assert_eq!(ar01.metadata.id, req.id, "{label}: id mismatch");
        match ar01.metadata.outcome {
            Outcome::Failure { error } => {
                assert_eq!(error.kind, FailureKind::Admission, "{label}");
                assert_eq!(error.code, "bridge.domains", "{label}: wrong error code");
            }
            other => panic!("{label}: expected bridge.domains failure, got {other:?}"),
        }
    }

    eprintln!(
        "V-03 SINGLE-VAR DOMAIN/ABI PASS 5/5 bridge.domains elapsed={:.3}s",
        started.elapsed().as_secs_f64()
    );
    stage.close().unwrap();
}

#[test]
fn v03_response_correlation_and_reference_type_refusals() {
    let started = Instant::now();
    let stage = staging_dir();
    let bridge = bridge_path();
    let link = build_driver_elf(stage.path());

    let (_mir, _owner, abc) = scalar_data_mir();
    let abc_path = stage.path().join("scalar.abc");
    std::fs::write(&abc_path, &abc).unwrap();

    // Obtain a genuine Response from the real bridge to construct exact re-signed tampering controls.
    let client = Client::new(&bridge).unwrap();
    let base_dir = stage.path().join("tamper-base");
    std::fs::create_dir(&base_dir).unwrap();
    let base_req_path = base_dir.join("request.bin");
    let base_req = reference_request(&abc, &base_req_path, 5000);
    let (genuine_response, genuine_payload) = client.run(&base_req, &abc).unwrap();
    assert!(matches!(
        genuine_response.outcome,
        Outcome::Value {
            value: Value::I32(EXPECTED_I32),
            ..
        }
    ));

    // 1) Mutate response.id and re-sign valid BLAKE3 checksum -> client must reject with -4.
    let mut bad_id_resp = genuine_response.clone();
    bad_id_resp.id[0] ^= 0xff;
    let bad_id_bytes = encode_ar01_frame(&bad_id_resp, &genuine_payload);

    // 2) Mutate response.request_hash and re-sign valid BLAKE3 checksum -> client must reject with -4.
    let mut bad_hash_resp = genuine_response.clone();
    bad_hash_resp.request_hash[0] ^= 0xff;
    let bad_hash_bytes = encode_ar01_frame(&bad_hash_resp, &genuine_payload);

    // 3) Corrupt one byte of checksum without re-signing -> client must reject with -4.
    let mut bad_sum_bytes = encode_ar01_frame(&genuine_response, &genuine_payload);
    bad_sum_bytes[12] ^= 0xff;

    for (label, tampered) in [
        ("tamper-id", bad_id_bytes),
        ("tamper-request-hash", bad_hash_bytes),
        ("tamper-checksum", bad_sum_bytes),
    ] {
        let dir = stage.path().join(label);
        std::fs::create_dir(&dir).unwrap();
        let req_path = dir.join("request.bin");
        let resp_path = dir.join("response.bin");
        let fake_ar01 = dir.join("tampered.ar01");
        std::fs::write(&fake_ar01, &tampered).unwrap();
        let tamper_tool = dir.join("tamper_bridge.sh");
        write_executable_script(
            &tamper_tool,
            &format!(
                "#!/bin/sh\ncp -- {src:?} \"$3\"\nexit 0\n",
                src = fake_ar01.to_str().unwrap()
            ),
        );
        let req = base_req.clone();
        let (report, frame) = run_driver_reference(
            &link,
            &dir,
            &tamper_tool,
            &req_path,
            &resp_path,
            &abc_path,
            &req,
            5000,
        );
        assert_eq!(
            report["exchange_status"], "-4",
            "{label}: expected -4 correlation/checksum refusal: {report:?}"
        );
        assert_eq!(
            report["frame_len"], "0",
            "{label}: rejected frame must not be returned"
        );
        assert!(frame.is_none());
        assert!(
            !req_path.exists() && !resp_path.exists(),
            "{label}: files leaked"
        );
    }

    // 4) Return-type mismatch on Reference path: valid bool MIR returns Value::Bool(true),
    //    Auto `ct_i32` must reject with status == -6.
    let (_bmir, bowner, babc) = bool_data_mir();
    verify_offline_oracle(&babc, &bowner, AvValue::Bool(true));
    let babc_path = stage.path().join("bool.abc");
    std::fs::write(&babc_path, &babc).unwrap();

    let bdir = stage.path().join("ref-bool-to-i32");
    std::fs::create_dir(&bdir).unwrap();
    let breq_path = bdir.join("request.bin");
    let bresp_path = bdir.join("response.bin");
    let breq = reference_request(&babc, &breq_path, 5000);
    let (breport, bframe) = run_driver_reference(
        &link,
        &bdir,
        &bridge,
        &breq_path,
        &bresp_path,
        &babc_path,
        &breq,
        5000,
    );
    assert_eq!(breport["exchange_status"], "0");
    assert_eq!(
        breport["ct_i32_status"], "-6",
        "ct_i32 must reject Value::Bool"
    );
    assert!(!breq_path.exists() && !bresp_path.exists());
    let bar01: DecodedFrame<Response> = decode_wire_frame(bframe.as_deref().unwrap(), b"AR01");
    assert!(matches!(
        bar01.metadata.outcome,
        Outcome::Value {
            value: Value::Bool(true),
            ..
        }
    ));

    eprintln!(
        "V-03 CORRELATION+TYPE PASS 4/4 elapsed={:.3}s",
        started.elapsed().as_secs_f64()
    );
    stage.close().unwrap();
}

#[test]
fn v03_invoke_ct_return_type_mismatch_refused() {
    let started = Instant::now();
    let stage = staging_dir();
    let bridge = bridge_path();
    let link = build_driver_elf(stage.path());

    let (_mir, owner, abc) = scalar_data_mir();
    verify_offline_oracle(&abc, &owner, AvValue::I32(EXPECTED_I32));
    let source_pin = blake3::hash(&abc).to_hex().to_string();
    let abc_path = stage.path().join("scalar.abc");
    std::fs::write(&abc_path, &abc).unwrap();

    let dir = stage.path().join("invoke-type-mismatch");
    std::fs::create_dir(&dir).unwrap();
    let req_path = dir.join("request.bin");
    let resp_path = dir.join("response.bin");
    // Ask `invoke_ct` for `bool` when the MIR evaluates to `i32(42)`.
    // Bridge succeeds with Value::I32(42), and `invoke_ct` must refuse with status == -6.
    let (report, frame) = run_driver_invoke_ct(
        &link,
        &dir,
        &bridge,
        &req_path,
        &resp_path,
        &abc_path,
        &source_pin,
        GRAMMAR_PIN,
        SDK_PIN,
        PASS_PIN,
        DEP_PIN,
        "bool",
        5000,
    );
    assert!(!req_path.exists() && !resp_path.exists(), "files leaked");
    eprintln!(
        "V-03 INVOKE_CT TYPE-MISMATCH OBSERVED ct_status={} frame_len={} elapsed={:.3}s",
        report["ct_status"],
        report["frame_len"],
        started.elapsed().as_secs_f64()
    );
    assert_eq!(
        report["ct_status"], "-6",
        "invoke_ct must reject return-type mismatch (i32 vs expected bool): {report:?}"
    );
    assert_eq!(report["frame_len"], "0");
    assert!(frame.is_none());
    stage.close().unwrap();
}

#[test]
fn v03_invoke_ct_local_guards_and_file_collision_controls() {
    let started = Instant::now();
    let stage = staging_dir();
    let bridge = bridge_path();
    let link = build_driver_elf(stage.path());

    let (_mir, _owner, abc) = scalar_data_mir();
    let source_pin = blake3::hash(&abc).to_hex().to_string();
    let abc_path = stage.path().join("scalar.abc");
    std::fs::write(&abc_path, &abc).unwrap();

    // Sentinel tool that MUST NOT be invoked by any local guard or collision refusal.
    let guard_marker = stage.path().join("bridge_should_not_run.flag");
    let guard_tool = stage.path().join("guard_tool.sh");
    write_executable_script(
        &guard_tool,
        &format!(
            "#!/bin/sh\nprintf 'unexpected\\n' > {m:?}\nexit 99\n",
            m = guard_marker.to_str().unwrap()
        ),
    );

    // 1) Expired deadline (0 ms and -50 ms) and over-budget deadline (10001 ms) -> status == -3.
    for (label, budget) in [
        ("deadline-zero", 0),
        ("deadline-past", -50),
        ("deadline-over-10000", 10050),
    ] {
        let dir = stage.path().join(label);
        std::fs::create_dir(&dir).unwrap();
        let req_path = dir.join("request.bin");
        let resp_path = dir.join("response.bin");
        let (report, frame) = run_driver_invoke_ct(
            &link,
            &dir,
            &guard_tool,
            &req_path,
            &resp_path,
            &abc_path,
            &source_pin,
            GRAMMAR_PIN,
            SDK_PIN,
            PASS_PIN,
            DEP_PIN,
            "int",
            budget,
        );
        assert_eq!(report["ct_status"], "-3", "{label}: {report:?}");
        assert_eq!(report["frame_len"], "0");
        assert!(frame.is_none());
        assert!(
            !guard_marker.exists(),
            "{label}: bridge should not have been spawned"
        );
        assert!(!req_path.exists() && !resp_path.exists());
    }

    // 2) 64-character pins containing illegal non-hex chars (and wrong length) -> status == -6.
    let bad_pin_start = format!("g{}", &source_pin[1..]);
    let bad_pin_end = format!("{}z", &GRAMMAR_PIN[..63]);
    let bad_pin_mid = format!("{}_{}", &SDK_PIN[..31], &SDK_PIN[32..]);
    assert_eq!(bad_pin_start.len(), 64);
    assert_eq!(bad_pin_end.len(), 64);
    assert_eq!(bad_pin_mid.len(), 64);
    let short_pin = &DEP_PIN[..63];

    let pin_cases = [
        (
            "bad-source-pin-64",
            bad_pin_start.as_str(),
            GRAMMAR_PIN,
            SDK_PIN,
            PASS_PIN,
            DEP_PIN,
            "int",
        ),
        (
            "bad-grammar-pin-64",
            source_pin.as_str(),
            bad_pin_end.as_str(),
            SDK_PIN,
            PASS_PIN,
            DEP_PIN,
            "int",
        ),
        (
            "bad-sdk-pin-64",
            source_pin.as_str(),
            GRAMMAR_PIN,
            bad_pin_mid.as_str(),
            PASS_PIN,
            DEP_PIN,
            "int",
        ),
        (
            "bad-dep-pin-63",
            source_pin.as_str(),
            GRAMMAR_PIN,
            SDK_PIN,
            PASS_PIN,
            short_pin,
            "int",
        ),
        (
            "bad-expected-str",
            source_pin.as_str(),
            GRAMMAR_PIN,
            SDK_PIN,
            PASS_PIN,
            DEP_PIN,
            "str",
        ),
        (
            "bad-expected-empty",
            source_pin.as_str(),
            GRAMMAR_PIN,
            SDK_PIN,
            PASS_PIN,
            DEP_PIN,
            "",
        ),
    ];
    for (label, sp, gp, sdkp, pp, dp, expected) in pin_cases {
        let dir = stage.path().join(label);
        std::fs::create_dir(&dir).unwrap();
        let req_path = dir.join("request.bin");
        let resp_path = dir.join("response.bin");
        let (report, frame) = run_driver_invoke_ct(
            &link,
            &dir,
            &guard_tool,
            &req_path,
            &resp_path,
            &abc_path,
            sp,
            gp,
            sdkp,
            pp,
            dp,
            expected,
            5000,
        );
        assert_eq!(report["ct_status"], "-6", "{label}: {report:?}");
        assert_eq!(report["frame_len"], "0");
        assert!(frame.is_none());
        assert!(
            !guard_marker.exists(),
            "{label}: bridge should not have been spawned"
        );
        assert!(!req_path.exists() && !resp_path.exists());
    }

    // 3) Pre-existing request_path collision: status == -2, sentinel preserved, not deleted.
    {
        let dir = stage.path().join("collision-request");
        std::fs::create_dir(&dir).unwrap();
        let req_path = dir.join("request.bin");
        let resp_path = dir.join("response.bin");
        let sentinel = b"SENTINEL-REQUEST-DO-NOT-OVERWRITE-OR-DELETE";
        std::fs::write(&req_path, sentinel).unwrap();
        let (report, frame) = run_driver_invoke_ct(
            &link,
            &dir,
            &guard_tool,
            &req_path,
            &resp_path,
            &abc_path,
            &source_pin,
            GRAMMAR_PIN,
            SDK_PIN,
            PASS_PIN,
            DEP_PIN,
            "int",
            5000,
        );
        assert_eq!(report["ct_status"], "-2", "request collision: {report:?}");
        assert_eq!(report["frame_len"], "0");
        assert!(frame.is_none());
        assert!(!guard_marker.exists(), "collision spawned bridge");
        assert_eq!(
            std::fs::read(&req_path).unwrap(),
            sentinel,
            "request sentinel altered/deleted"
        );
        assert!(!resp_path.exists());
    }

    // 4) Pre-existing response_path collision: status == -2, sentinel preserved, not deleted.
    {
        let dir = stage.path().join("collision-response");
        std::fs::create_dir(&dir).unwrap();
        let req_path = dir.join("request.bin");
        let resp_path = dir.join("response.bin");
        let sentinel = b"SENTINEL-RESPONSE-DO-NOT-OVERWRITE-OR-DELETE";
        std::fs::write(&resp_path, sentinel).unwrap();
        let (report, frame) = run_driver_invoke_ct(
            &link,
            &dir,
            &guard_tool,
            &req_path,
            &resp_path,
            &abc_path,
            &source_pin,
            GRAMMAR_PIN,
            SDK_PIN,
            PASS_PIN,
            DEP_PIN,
            "int",
            5000,
        );
        assert_eq!(report["ct_status"], "-2", "response collision: {report:?}");
        assert_eq!(report["frame_len"], "0");
        assert!(frame.is_none());
        assert!(!guard_marker.exists(), "collision spawned bridge");
        assert!(!req_path.exists());
        assert_eq!(
            std::fs::read(&resp_path).unwrap(),
            sentinel,
            "response sentinel altered/deleted"
        );
    }

    // 5) Direct `ace-aac-bridge --exchange` response_path collision: exits 2, sentinel preserved.
    {
        let dir = stage.path().join("bridge-collision-response");
        std::fs::create_dir(&dir).unwrap();
        let req_path = dir.join("request.bin");
        let resp_path = dir.join("response.bin");
        let sentinel = b"SENTINEL-DIRECT-BRIDGE-RESPONSE";
        std::fs::write(&req_path, b"dummy").unwrap();
        std::fs::write(&resp_path, sentinel).unwrap();
        let out = Command::new(&bridge)
            .args([
                "--exchange",
                req_path.to_str().unwrap(),
                resp_path.to_str().unwrap(),
            ])
            .output()
            .expect("run bridge collision check");
        assert_eq!(
            out.status.code(),
            Some(2),
            "bridge collision exit: {:?}",
            out.status
        );
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            stderr.contains("bridge.stage"),
            "unexpected stderr: {stderr}"
        );
        assert_eq!(
            std::fs::read(&resp_path).unwrap(),
            sentinel,
            "bridge altered sentinel"
        );
    }

    eprintln!(
        "V-03 LOCAL-GUARDS+COLLISIONS PASS 12/12 elapsed={:.3}s",
        started.elapsed().as_secs_f64()
    );
    stage.close().unwrap();
}

#[test]
fn v04_target_os_selection_preserves_windows_and_selects_spark() {
    use ace_core::source::packages::{
        AssemblyBackend, PackageAssemblyContext, ProviderChoice, TargetOs,
    };
    use ace_source_query::modules::packages::{
        assemble_stdlib_sys_inputs, compile_assembled_aggregates_inputs,
    };

    let started = Instant::now();
    let expected_win = format!(
        "\"domains\":{}",
        serde_json::to_string(&Domains::windows(Mode::CompileTime)).unwrap()
    );
    let expected_lnx = format!(
        "\"domains\":{}",
        serde_json::to_string(&Domains::spark(Mode::CompileTime).unwrap()).unwrap()
    );
    assert!(
        CT_DOMAINS_WIN_SOURCE.contains(&expected_win.replace('"', "\\\"")),
        "ct_domains_win.at drifted from Domains::windows(CompileTime)"
    );
    assert!(
        CT_DOMAINS_LNX_SOURCE.contains(&expected_lnx.replace('"', "\\\"")),
        "ct_domains_lnx.at drifted from Domains::spark(CompileTime)"
    );

    let compile_with =
        |target: TargetOs, include_win: bool, include_lnx: bool| -> Result<(), String> {
            let mut files = vec![
                ("paged.at".into(), host::PAGED_SOURCE.into()),
                ("paged_file.at".into(), PAGED_FILE_SOURCE.into()),
                ("digest.at".into(), host::DIGEST_SOURCE.into()),
                ("client.at".into(), CLIENT_SOURCE.into()),
                ("invoke.at".into(), INVOKE_SOURCE.into()),
                ("main.at".into(), DRIVER_SOURCE.into()),
            ];
            if include_win {
                files.push(("ct_domains_win.at".into(), CT_DOMAINS_WIN_SOURCE.into()));
            }
            if include_lnx {
                files.push(("ct_domains_lnx.at".into(), CT_DOMAINS_LNX_SOURCE.into()));
            }
            let mut ctx =
                PackageAssemblyContext::new(AssemblyBackend::Ac, ProviderChoice::Auto, target);
            let inputs = assemble_stdlib_sys_inputs(&files, "app::main", &mut ctx)
                .map_err(|e| format!("assemble: {e}"))?;
            compile_assembled_aggregates_inputs(&inputs, "app::main", host::BUDGET, &ctx)
                .map(|_| ())
                .map_err(|ds| format!("{}: {}", ds[0].module, ds[0].diagnostic.code))
        };

    // Windows selects ONLY ct_domains_win.at and refuses to fall back to Linux.
    compile_with(TargetOs::Windows, true, false)
        .expect("Windows target must compile invoke.at with ct_domains_win.at alone");
    assert!(
        compile_with(TargetOs::Windows, false, true).is_err(),
        "Windows target must fail closed without ct_domains_win.at"
    );

    // Linux (Spark) selects ONLY ct_domains_lnx.at and refuses to fall back to Windows.
    compile_with(TargetOs::Linux, false, true)
        .expect("Linux target must compile invoke.at with ct_domains_lnx.at alone");
    assert!(
        compile_with(TargetOs::Linux, true, false).is_err(),
        "Linux target must fail closed without ct_domains_lnx.at"
    );

    // Unsupported target fails closed even when both domain modules are supplied.
    assert!(
        compile_with(TargetOs::Macos, true, true).is_err(),
        "Mac target must fail closed instead of picking Windows or Linux CT domains"
    );

    eprintln!(
        "V-04 TARGET-OS SELECTION PASS win+lnx+fail-closed elapsed={:.3}s",
        started.elapsed().as_secs_f64()
    );
}

#[derive(Default)]
struct V05RecordingConsole {
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    dispatches: u64,
}

impl ace_av_core::host::ConsoleHost for V05RecordingConsole {
    fn retained_bytes(&self) -> usize {
        self.stdout.len().saturating_add(self.stderr.len())
    }
    fn write(
        &mut self,
        stream: ace_av_core::host::Stream,
        bytes: &[u8],
        _cancel: &CancelFlag,
    ) -> Result<(), ace_av_core::host::HostError> {
        self.dispatches += 1;
        match stream {
            ace_av_core::host::Stream::Stdout => self.stdout.extend_from_slice(bytes),
            ace_av_core::host::Stream::Stderr => self.stderr.extend_from_slice(bytes),
        }
        Ok(())
    }
}

fn build_v05_ar_archive(member_name: &str, member_bytes: &[u8]) -> Vec<u8> {
    let mut out = b"!<arch>\n".to_vec();
    let header = format!(
        "{:<16}{:<12}{:<6}{:<6}{:<8}{:<10}`\n",
        member_name,
        "0",
        "0",
        "0",
        "100644",
        member_bytes.len()
    );
    assert_eq!(header.len(), 60);
    out.extend_from_slice(header.as_bytes());
    out.extend_from_slice(member_bytes);
    if member_bytes.len() % 2 == 1 {
        out.push(b'\n');
    }
    out
}

#[test]
fn v05_plan1478_ct_executor_isolation_foreign_domain_and_console_host_refusal() {
    use ace_aac_bridge::{ForeignConfig, NativeRuntime};
    use ace_core::source::adapter::compile_language_source_prepared;
    use ace_core::source::AUTO_SOURCE_ADMISSION_CAP;
    use ace_foreign_contract::manual::{HostAuthority, ManualDecl, ManualManifest, SOURCE_CAP};
    use ace_foreign_contract::plan::ProviderAbi;
    use ace_foreign_contract::resource::{
        ResKind, ResOut, ResourceForm, ResourceSig, RESOURCE_CAP, RESOURCE_SIG_FORMAT,
    };
    use ace_foreign_contract::{
        FactsSource, FnFact, FnForm, InterfaceFacts, LaneKind, FACTS_FORMAT,
    };
    use std::collections::BTreeSet;

    let started = Instant::now();
    let stage = staging_dir();
    let bridge = bridge_path();

    // =========================================================================
    // 1) Runtime positive control vs Bridge CT executor isolation for `print(42)`
    // =========================================================================
    let runtime_src = "fn main() int { print(42); return 42 }\n";
    let plain_caps = vec![AUTO_SOURCE_ADMISSION_CAP.to_string()];
    let compiled = compile_language_source_prepared(
        runtime_src,
        "print42.at",
        &plain_caps,
        |_program, _projected, _has_instances| Ok(()),
    )
    .expect("compile runtime print(42)");
    let print_mir = ace_lowering::lower_checked_auto_language(&compiled.checked, "d_main", 1478)
        .expect("lower runtime print(42)");
    let _ = ace_av_core::verify_mir(&print_mir).expect("verify print(42) MIR");
    let print_abc = encode_abc(&print_mir)
        .expect("encode print(42) ABC")
        .to_flat();

    // Positive control: runtime AV with explicit console host dispatches print(42) ONCE.
    let decoded = decode_abc(&print_abc).expect("decode print(42) ABC");
    let loaded = verify_abc(decoded, &print_mir.owner).expect("verify print(42) ABC");
    let mut console = V05RecordingConsole::default();
    let (rt_outcome, _) = ace_av_core::av::execute_sched(
        &loaded,
        &ExecLimits::default(),
        &CancelFlag::default(),
        &mut console,
    );
    assert!(matches!(
        rt_outcome,
        ExecOutcome::Success {
            value: AvValue::I32(42),
            ..
        }
    ));
    assert_eq!(console.dispatches, 1);
    assert_eq!(String::from_utf8_lossy(&console.stdout).trim(), "42");

    // Executor isolation at real `ace-aac-bridge` CompileTime boundary:
    // passing the exact verified `print(42)` ABC (with its declared capabilities)
    // into Mode::CompileTime MUST be refused before execution (0 host calls).
    let base_client = Client::new(&bridge).expect("bridge client");
    let mut ct_print_req = reference_request(&print_abc, &stage.path().join("print_ct.req"), 5000);
    ct_print_req.owner = print_mir.owner.module.clone();
    ct_print_req.mir_schema = print_mir.owner.schema.clone();
    ct_print_req.capabilities = print_mir.capabilities.clone();
    let (ct_print_resp, ct_print_payload) = base_client
        .run(&ct_print_req, &print_abc)
        .expect("bridge exchange for print(42) CT isolation");
    assert!(ct_print_payload.is_empty());
    match ct_print_resp.outcome {
        Outcome::Failure { error } => {
            assert_eq!(error.kind, FailureKind::Admission);
            assert!(
                error.code == "bridge.capability" || error.code.starts_with("bridge."),
                "unexpected CT print(42) executor refusal: {error:?}"
            );
        }
        other => panic!("bridge CT must refuse print(42) host-console ABC, got {other:?}"),
    }

    // =========================================================================
    // 2) Valid Spark native foreign provider sent into Bridge CompileTime ->
    //    strictly refused with `bridge.foreign-domain` (0 external calls),
    //    while same provider succeeds in `Mode::NativeObjects`.
    // =========================================================================
    let arm_obj =
        ace_native::linux_support::emit_linux_support_object_for(TargetDesc::LINUX_AARCH64)
            .expect("emit arm64 support obj");
    let arm_archive = build_v05_ar_archive("provider_arm64.o", &arm_obj);
    let arm_lib = stage.path().join("libprov_p1478_arm64.a");
    std::fs::write(&arm_lib, &arm_archive).unwrap();

    let manifest = ManualManifest {
        schema: "ace.foreign.manual/2".into(),
        review_id: "review/plan1478-spark-foreign-v1".into(),
        provider: "spark_c_add".into(),
        header_digest: "a".repeat(64),
        physical_table_digest: "b".repeat(64),
        target: TargetDesc::LINUX_AARCH64.triple().into(),
        profile: ace_foreign_contract::plan::PROFILE.into(),
        callconv: ProviderAbi::Aapcs64.callconv().into(),
        direction: "source-import".into(),
        facts: InterfaceFacts {
            format: FACTS_FORMAT.into(),
            logical: "c/spark_c_add".into(),
            content_version: "v1".into(),
            source: FactsSource::Typed {
                id: "manual/review/plan1478-spark-foreign-v1".into(),
            },
            functions: vec![FnFact {
                completion: None,
                symbol: "spark_add_v1".into(),
                form: FnForm::Pure {
                    params: vec![LaneKind::I32, LaneKind::I32],
                    ret: LaneKind::I32,
                },
                error_model: None,
                semantic_ref: None,
                resource: Some(ResourceSig {
                    format: RESOURCE_SIG_FORMAT.into(),
                    params: vec![ResKind::I32, ResKind::I32],
                    form: ResourceForm::Pure { ret: ResOut::I32 },
                    atomic: false,
                    noescape: false,
                    typed_peer: false,
                    wide_scalars: false,
                    owned_bytes: false,
                    repr_c: false,
                    typed_handles: false,
                    structured_error: None,
                    general_callbacks: false,
                    typed_slices: false,
                    async_completion: false,
                }),
            }],
            effects: vec!["pure:spark_add_v1".into()],
            capabilities: vec![SOURCE_CAP.into(), RESOURCE_CAP.into()],
        },
        declarations: vec![ManualDecl {
            context_symbol: None,
            source_name: "spark_add".into(),
            symbol: "spark_add_v1".into(),
        }],
    };
    let provider_digest = "c".repeat(64);
    let host_auth = HostAuthority {
        review_id: manifest.review_id.clone(),
        contract_digest: manifest.contract_digest().unwrap(),
        provider: manifest.provider.clone(),
        provider_digest: provider_digest.clone(),
        header_digest: manifest.header_digest.clone(),
        physical_table_digest: manifest.physical_table_digest.clone(),
        target: manifest.target.clone(),
        capabilities: [SOURCE_CAP.into(), RESOURCE_CAP.into()]
            .into_iter()
            .collect(),
        available_symbols: ["spark_add_v1".into()].into_iter().collect(),
        binding_generation: 1,
    };
    let admitted = manifest.clone().admit(&host_auth).unwrap();
    let source_decl = admitted.source_declarations_ref()[0].clone();

    let foreign_owner = OwnerScope {
        schema: ace_av_core::contract::MIR_OWNED_SCHEMA.into(),
        module: "spark.foreign.p1478".into(),
    };
    let mut foreign_mir = MirModule::new_owned(foreign_owner.clone());
    foreign_mir.capabilities.push(SOURCE_CAP.into());
    foreign_mir.capabilities.push(RESOURCE_CAP.into());
    let i32_ty = foreign_mir.intern_type(MirType::I32);
    let fn_sig = foreign_mir.intern_type(MirType::Fn(FnSig {
        params: vec![],
        result: i32_ty,
    }));
    foreign_mir.consts.push(MirConst::I32(4));
    foreign_mir.consts.push(MirConst::I32(5));
    foreign_mir.funcs.push(MirFunction {
        owner: foreign_owner.clone(),
        name: "main".into(),
        sig: fn_sig,
        slots: vec![
            MirSlot {
                kind: SlotKind::Temp,
                ty: i32_ty,
                name: None,
            },
            MirSlot {
                kind: SlotKind::Temp,
                ty: i32_ty,
                name: None,
            },
            MirSlot {
                kind: SlotKind::Temp,
                ty: i32_ty,
                name: None,
            },
        ],
        blocks: vec![MirBlock {
            instrs: vec![
                MirInstr::Const { dst: 0, value: 0 },
                MirInstr::Const { dst: 1, value: 1 },
                MirInstr::ForeignCall {
                    dst: 2,
                    declaration: Box::new(source_decl),
                    args: vec![0, 1],
                    callbacks: vec![],
                },
            ],
            term: Terminator::Return { value: 2 },
        }],
        entry: 0,
        source_snapshot: 0,
        spans: vec![],
        env: None,
    });
    let foreign_abc = encode_abc(&foreign_mir)
        .expect("encode foreign MIR")
        .to_flat();

    let cfg = ForeignConfig {
        library: arm_lib.canonicalize().unwrap(),
        library_hash: *blake3::hash(&arm_archive).as_bytes(),
        contract_digest: manifest.contract_digest().unwrap(),
        provider_digest,
        exports: BTreeSet::from(["spark_add_v1".to_string()]),
        manifest,
    };
    let cfg_path = stage.path().join("p1478_arm_foreign.json");
    let cfg_bytes = serde_json::to_vec(&cfg).unwrap();
    let cfg_hash = *blake3::hash(&cfg_bytes).as_bytes();
    std::fs::write(&cfg_path, &cfg_bytes).unwrap();

    let foreign_client = Client::new(&bridge)
        .unwrap()
        .with_foreign_provider(&cfg_path, cfg_hash)
        .unwrap();

    // 2a) Positive native control: valid provider emits ELF64 AArch64 objects.
    let mut native_req = Request {
        id: [0x14; 16],
        mode: Mode::NativeObjects,
        domains: Domains::spark(Mode::NativeObjects).unwrap(),
        inputs: InputIdentity {
            source: *blake3::hash(&foreign_abc).as_bytes(),
            grammar: parse_hex32(GRAMMAR_PIN),
            passes: parse_hex32(PASS_PIN),
            stdlib: parse_hex32(SDK_PIN),
            dependencies: parse_hex32(DEP_PIN),
        },
        owner: foreign_owner.module.clone(),
        mir_schema: foreign_owner.schema.clone(),
        options: Options {
            remaining_ms: 5000,
            lang_nonce: 1478,
            ..Default::default()
        },
        capabilities: foreign_mir.capabilities.clone(),
        external_provider: Some(cfg_hash),
        globals: vec![],
        initializers: vec![],
    };
    let (native_resp, native_payload) = foreign_client.run(&native_req, &foreign_abc).unwrap();
    assert!(
        matches!(
            native_resp.outcome,
            Outcome::Objects {
                runtime: NativeRuntime::None,
                ..
            }
        ),
        "native foreign positive control failed: {:?}",
        native_resp.outcome
    );
    assert!(!native_payload.is_empty());

    // 2b) CT isolation with the SAME valid native provider: MUST fail with `bridge.foreign-domain`.
    let ct_foreign_req = Request {
        id: [0x15; 16],
        mode: Mode::CompileTime,
        domains: Domains::spark(Mode::CompileTime).unwrap(),
        options: Options {
            remaining_ms: 5000,
            ..Default::default()
        },
        ..native_req.clone()
    };
    let (ct_foreign_resp, ct_foreign_payload) =
        foreign_client.run(&ct_foreign_req, &foreign_abc).unwrap();
    assert!(ct_foreign_payload.is_empty());
    match ct_foreign_resp.outcome {
        Outcome::Failure { error } => {
            assert_eq!(error.kind, FailureKind::Admission);
            assert_eq!(error.code, "bridge.foreign-domain");
        }
        other => panic!("expected bridge.foreign-domain for CT foreign provider, got {other:?}"),
    }

    // 2c) Smuggling foreign MIR into CompileTime without `external_provider` also fails closed.
    native_req.mode = Mode::CompileTime;
    native_req.domains = Domains::spark(Mode::CompileTime).unwrap();
    native_req.external_provider = None;
    let (smuggle_resp, smuggle_payload) = base_client.run(&native_req, &foreign_abc).unwrap();
    assert!(smuggle_payload.is_empty());
    match smuggle_resp.outcome {
        Outcome::Failure { error } => {
            assert_eq!(error.kind, FailureKind::Admission);
            assert_eq!(error.code, "bridge.capability");
        }
        other => panic!("expected bridge.capability for smuggled foreign MIR in CT, got {other:?}"),
    }

    // =========================================================================
    // 3) Independent pure scalar CT replay on the same bridge returns I32(42)
    // =========================================================================
    let (_mir, owner, scalar_abc) = scalar_data_mir();
    verify_offline_oracle(&scalar_abc, &owner, AvValue::I32(EXPECTED_I32));
    let scalar_req = reference_request(&scalar_abc, &stage.path().join("scalar_replay.req"), 5000);
    let (scalar_resp, scalar_payload) = base_client.run(&scalar_req, &scalar_abc).unwrap();
    assert!(scalar_payload.is_empty());
    assert!(matches!(
        scalar_resp.outcome,
        Outcome::Value {
            value: Value::I32(EXPECTED_I32),
            ..
        }
    ));

    eprintln!(
        "V-05 PLAN-1478 CT ISOLATION PASS print_rt_dispatches=1 foreign_ct=bridge.foreign-domain scalar_ct=42 elapsed={:.3}s",
        started.elapsed().as_secs_f64()
    );
    stage.close().unwrap();
}
