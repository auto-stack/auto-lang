#![cfg(any(
    all(windows, target_arch = "x86_64", target_env = "msvc"),
    all(target_os = "linux", target_arch = "aarch64", target_env = "gnu")
))]

mod support;

use ace_aac_bridge::{Client, Mode, Outcome, Request, Value};
use ace_av_core::mir::*;
use std::path::Path;
use std::time::Instant;
use support::{fixture, request, scalar_globals};

fn client() -> Client {
    Client::new(Path::new(env!("CARGO_BIN_EXE_ace-aac-bridge"))).unwrap()
}

fn execute(client: &Client, request: &Request, mir: &MirModule) -> (Outcome, Vec<u8>) {
    let bytes = ace_av_core::encode_abc(mir).unwrap().to_flat();
    let (response, bytes) = client.run(request, &bytes).unwrap();
    (response.outcome, bytes)
}

#[test]
fn ct_reverifies_owned_slots_and_recovers() {
    let started = Instant::now();
    let client = client();
    let scalar = fixture(false);
    for id in [1, 3] {
        let (outcome, payload) =
            execute(&client, &request(Mode::CompileTime, &scalar, id), &scalar);
        let Outcome::Value {
            value: Value::I32(7),
            facts,
        } = outcome
        else {
            panic!("wrong scalar result: {outcome:?}");
        };
        assert_eq!(facts.root_frames, 1);
        assert_eq!(facts.steps, 2);
        assert_eq!(facts.live_text, 0);
        assert!(facts.read_set.is_empty());
        assert!(payload.is_empty());
        if id == 1 {
            let mut owned = fixture(true);
            let request = request(Mode::CompileTime, &owned, 2);
            let (outcome, _) = execute(&client, &request, &owned);
            let Outcome::Value {
                value: Value::I32(9),
                facts,
            } = outcome
            else {
                panic!("wrong owned result: {outcome:?}");
            };
            assert_eq!((facts.root_frames, facts.live_text), (1, 0));
            assert!(facts.peak_slot_bytes >= 9);
            owned.funcs[0].blocks[0].instrs[4] = MirInstr::Drop { slot: 63 };
            let (outcome, payload) = execute(&client, &request, &owned);
            let Outcome::Failure { error } = outcome else {
                panic!("invalid owned slot entered AV: {outcome:?}");
            };
            assert_eq!(error.code, "mir.slot-ref");
            assert!(payload.is_empty());
        }
    }
    eprintln!(
        "ct_reverifies_owned_slots_and_recovers {:?}",
        started.elapsed()
    );
}

#[cfg(windows)]
#[test]
fn emits_real_objects_and_rejects_bad_owner_references() {
    let started = Instant::now();
    let client = client();
    let mut owned = fixture(true);
    let (outcome, bytes) = execute(&client, &request(Mode::NativeObjects, &owned, 10), &owned);
    let Outcome::Objects {
        units,
        wrapper,
        entry,
        runtime,
    } = outcome
    else {
        panic!("not a native object response: {outcome:?}");
    };
    assert_eq!(runtime, ace_aac_bridge::NativeRuntime::Text);
    assert_eq!(units.len(), 1);
    assert_eq!(units[0].symbol, entry);
    assert_eq!(wrapper.symbol, ace_native::config::START_SYMBOL);
    assert_eq!(bytes.len(), (units[0].len + wrapper.len) as usize);
    for object in [
        &bytes[..units[0].len as usize],
        &bytes[units[0].len as usize..],
    ] {
        assert_eq!(&object[..2], &0x8664u16.to_le_bytes());
        assert!(u16::from_le_bytes(object[2..4].try_into().unwrap()) > 0);
    }

    let request = request(Mode::NativeObjects, &owned, 11);
    owned.funcs[0].blocks[0].instrs[4] = MirInstr::Drop { slot: 63 };
    let (outcome, payload) = execute(&client, &request, &owned);
    let Outcome::Failure { error } = outcome else {
        panic!("invalid owned slot entered codegen: {outcome:?}");
    };
    assert_eq!(error.code, "mir.slot-ref");
    assert!(payload.is_empty());
    eprintln!(
        "emits_real_objects_and_rejects_bad_owner_references {:?}",
        started.elapsed()
    );
}

#[test]
fn ct_rejects_target_and_host_capability_changes() {
    let started = Instant::now();
    let client = client();
    let mir = fixture(false);
    let mut input = request(Mode::CompileTime, &mir, 20);
    input.domains.target = "x86_64-unknown-linux-gnu".into();
    let (outcome, _) = execute(&client, &input, &mir);
    let Outcome::Failure { error } = outcome else {
        panic!("foreign target was admitted: {outcome:?}");
    };
    assert_eq!(error.code, "bridge.domains");

    input = request(Mode::CompileTime, &mir, 21);
    input.domains.abi = "win32-foreign-width".into();
    let (outcome, _) = execute(&client, &input, &mir);
    assert!(matches!(outcome, Outcome::Failure { error } if error.code == "bridge.domains"));

    input = request(Mode::CompileTime, &mir, 22);
    input.capabilities.push("host.fs/1".into());
    let (outcome, _) = execute(&client, &input, &mir);
    let Outcome::Failure { error } = outcome else {
        panic!("filesystem capability was admitted: {outcome:?}");
    };
    assert_eq!(error.code, "bridge.capability");

    let (outcome, _) = execute(&client, &request(Mode::CompileTime, &mir, 23), &mir);
    assert!(matches!(
        outcome,
        Outcome::Value {
            value: Value::I32(7),
            ..
        }
    ));
    eprintln!(
        "ct_rejects_target_and_host_capability_changes {:?}",
        started.elapsed()
    );
}

#[test]
fn ct_cancellation_has_its_own_terminal_class_and_next_request_runs() {
    let started = Instant::now();
    let client = client();
    let mir = fixture(false);
    let request = request(Mode::CompileTime, &mir, 30);
    let abc = ace_av_core::encode_abc(&mir).unwrap().to_flat();
    let cancel = std::sync::atomic::AtomicBool::new(true);
    let error = client.run_cancellable(&request, &abc, &cancel).unwrap_err();
    assert_eq!(error.kind, ace_aac_bridge::FailureKind::Cancelled);
    assert_eq!(error.code, "bridge.cancelled");

    let mut next = request;
    next.id = [31; 16];
    let (outcome, _) = execute(&client, &next, &mir);
    assert!(matches!(
        outcome,
        Outcome::Value {
            value: Value::I32(7),
            ..
        }
    ));
    eprintln!(
        "ct_cancellation_has_its_own_terminal_class_and_next_request_runs {:?}",
        started.elapsed()
    );
}

#[test]
fn ct_links_initializer_and_rejects_a_missing_global_table() {
    let started = Instant::now();
    let client = client();
    let (mut request, mir) = scalar_globals(Mode::CompileTime);
    let globals = std::mem::take(&mut request.globals);
    let initializers = std::mem::take(&mut request.initializers);
    let (outcome, _) = execute(&client, &request, &mir);
    assert!(matches!(outcome, Outcome::Failure { error } if error.code == "global.reference"));

    request.id = [41; 16];
    request.globals = globals;
    request.initializers = initializers;
    let (outcome, _) = execute(&client, &request, &mir);
    let Outcome::Value {
        value: Value::I32(7),
        facts,
    } = outcome
    else {
        panic!("initializer did not execute: {outcome:?}");
    };
    assert_eq!(facts.root_frames, 2);

    request.id = [42; 16];
    request.initializers[0] = 63;
    let (outcome, _) = execute(&client, &request, &mir);
    assert!(matches!(outcome, Outcome::Failure { error } if error.code == "bridge.initializer"));

    request.id = [43; 16];
    request.initializers[0] = 1;
    let mut reentered = mir.clone();
    reentered.funcs[0].blocks[0].instrs.insert(
        0,
        MirInstr::Call {
            callee: CalleeRef::Func(1),
            dst: 0,
            args: vec![],
        },
    );
    let (outcome, _) = execute(&client, &request, &reentered);
    assert!(
        matches!(outcome, Outcome::Failure { ref error } if error.code == "bridge.initializer-reference"),
        "{outcome:?}"
    );

    request.id = [44; 16];
    let mut wrong_type = mir;
    let bool_ty = wrong_type.intern_type(MirType::Bool);
    wrong_type.funcs[1].slots[1].ty = bool_ty;
    wrong_type.funcs[1].blocks[0].term = Terminator::Return { value: 0 };
    let (outcome, _) = execute(&client, &request, &wrong_type);
    assert!(
        matches!(outcome, Outcome::Failure { ref error } if error.code == "global.result-type"),
        "{outcome:?}"
    );
    eprintln!(
        "ct_links_initializer_and_rejects_a_missing_global_table {:?}",
        started.elapsed()
    );
}

#[test]
fn file_exchange_preserves_existing_bytes_and_admits_the_next_request() {
    let started = Instant::now();
    let stage = match std::env::var_os("AUTO_PLAN_ARTIFACTS") {
        Some(root) => tempfile::tempdir_in(root).unwrap(),
        None => tempfile::tempdir().unwrap(),
    };
    let request_path = stage.path().join("request-frame");
    let response_path = stage.path().join("response-frame");
    let mir = fixture(false);
    let request = request(Mode::CompileTime, &mir, 45);
    let meta = serde_json::to_vec(&request).unwrap();
    let payload = ace_av_core::encode_abc(&mir).unwrap().to_flat();
    let lengths = [
        (meta.len() as u32).to_le_bytes(),
        (payload.len() as u32).to_le_bytes(),
    ]
    .concat();
    let hash = blake3::hash(&[lengths.as_slice(), &meta, &payload].concat());
    let good = [
        b"AQ01".as_slice(),
        &lengths,
        hash.as_bytes(),
        &meta,
        &payload,
    ]
    .concat();
    let mut bad = good.clone();
    bad[12] ^= 1;
    std::fs::write(&request_path, bad).unwrap();
    std::fs::write(&response_path, b"previous-output").unwrap();
    let client = client();
    assert_eq!(
        client
            .exchange_file(&request_path, &response_path)
            .unwrap_err()
            .code,
        "bridge.stage"
    );
    assert_eq!(std::fs::read(&response_path).unwrap(), b"previous-output");
    std::fs::remove_file(&response_path).unwrap();
    assert_eq!(
        client
            .exchange_file(&request_path, &response_path)
            .unwrap_err()
            .code,
        "bridge.frame-checksum"
    );
    assert!(!response_path.exists());
    assert_eq!(std::fs::read_dir(stage.path()).unwrap().count(), 1);

    let request_bytes = good.len();
    std::fs::write(&request_path, good).unwrap();
    let exchange_started = Instant::now();
    client.exchange_file(&request_path, &response_path).unwrap();
    let exchange_elapsed = exchange_started.elapsed();
    let frame = std::fs::read(&response_path).unwrap();
    assert_eq!(&frame[..4], b"AR01");
    let size = u32::from_le_bytes(frame[4..8].try_into().unwrap()) as usize;
    let response: ace_aac_bridge::Response = serde_json::from_slice(&frame[44..44 + size]).unwrap();
    assert_eq!(response.id, request.id);
    assert_eq!(response.request_hash, *hash.as_bytes());
    assert!(matches!(
        response.outcome,
        Outcome::Value {
            value: Value::I32(7),
            ..
        }
    ));
    assert_eq!(std::fs::read_dir(stage.path()).unwrap().count(), 2);
    stage.close().unwrap();
    eprintln!(
        "file_exchange_preserves_existing_bytes_and_admits_the_next_request {:?} request={request_bytes} B response={} B exchange={exchange_elapsed:?}",
        started.elapsed(), frame.len()
    );
}

#[cfg(windows)]
#[test]
fn native_hosted_collections_admits_declared_platform_imports_and_refuses_host_fs() {
    let started = Instant::now();
    let client = client();
    let platform = ace_av_core::platform_io::lookup_symbol("auto.platform.mem.page_size.v1")
        .expect("page_size spec");
    let mut mir = MirModule::new_closures(OwnerScope {
        schema: ace_av_core::contract::MIR_CLOSURES_SCHEMA.into(),
        module: "test.hosted.collections".into(),
    });
    let t_i32 = mir.intern_type(MirType::I32);
    let t_sig = mir.intern_type(MirType::Fn(FnSig {
        params: Vec::new(),
        result: t_i32,
    }));
    let host_idx = mir.host_imports.len() as u32;
    mir.host_imports.push(MirHostImport {
        category: platform.category.into(),
        symbol: platform.symbol.into(),
        sig: t_sig,
        capability: platform.capability.into(),
        max_call_bytes: platform.max_call_bytes,
    });
    mir.capabilities.push("av.aggregates/1".into());
    mir.capabilities.push(platform.capability.into());
    mir.funcs.push(MirFunction {
        owner: mir.owner.clone(),
        name: "d_main".into(),
        sig: t_sig,
        env: None,
        slots: vec![MirSlot {
            kind: SlotKind::Temp,
            ty: t_i32,
            name: None,
        }],
        blocks: vec![MirBlock {
            instrs: vec![MirInstr::PlatformCall {
                dst: 0,
                host: host_idx,
                args: Vec::new(),
            }],
            term: Terminator::Return { value: 0 },
        }],
        entry: 0,
        source_snapshot: 0,
        spans: Vec::new(),
    });
    mir.entry = 0;

    let (pure_outcome, pure_bytes) =
        execute(&client, &request(Mode::NativeCollections, &mir, 200), &mir);
    assert!(pure_bytes.is_empty());
    let Outcome::Failure { error } = pure_outcome else {
        panic!("expected pure NativeCollections refusal, got {pure_outcome:?}");
    };
    assert_eq!(error.code, "bridge.capability");

    let mut hosted_req = request(Mode::NativeHostedCollections, &mir, 201);
    hosted_req.options.remaining_ms = 10_000;
    let (outcome, payload) = execute(&client, &hosted_req, &mir);
    let Outcome::Objects {
        units,
        runtime: ace_aac_bridge::NativeRuntime::Collections,
        ..
    } = outcome
    else {
        panic!("expected hosted Objects outcome, got {outcome:?}");
    };
    assert!(
        units.iter().any(|u| u.symbol == "mn-platform-shim"),
        "expected mn-platform-shim COFF in units: {units:?}"
    );
    assert!(!payload.is_empty());

    let mut bad_cap_mir = mir.clone();
    bad_cap_mir.capabilities.push("host.fs/1".into());
    let (bad_outcome, bad_bytes) = execute(
        &client,
        &request(Mode::NativeHostedCollections, &bad_cap_mir, 202),
        &bad_cap_mir,
    );
    assert!(bad_bytes.is_empty());
    let Outcome::Failure { error } = bad_outcome else {
        panic!("expected host.fs/1 refusal in NativeHostedCollections, got {bad_outcome:?}");
    };
    assert_eq!(error.code, "bridge.capability");
    assert!(started.elapsed().as_secs_f64() <= 10.0);
    eprintln!(
        "native_hosted_collections_admits_declared_platform_imports_and_refuses_host_fs {:?}",
        started.elapsed()
    );
}

#[cfg(windows)]
#[test]
fn native_objects_respects_short_outer_deadline_and_cancellation() {
    let started = Instant::now();
    let client = client();
    let owned = fixture(true);
    let abc = ace_av_core::encode_abc(&owned).unwrap().to_flat();

    // 1. Short outer deadline (1 ms) on NativeObjects fails cleanly with
    //    FailureKind::Resource ("bridge.deadline") and reaps the child tree.
    let mut short = request(Mode::NativeObjects, &owned, 210);
    short.options.remaining_ms = 1;
    let deadline_err = client.run(&short, &abc).unwrap_err();
    assert_eq!(deadline_err.kind, ace_aac_bridge::FailureKind::Resource);
    assert_eq!(deadline_err.code, "bridge.deadline");

    // 2. Explicit cancellation on NativeObjects fails with FailureKind::Cancelled
    //    ("bridge.cancelled") without poisoning subsequent requests.
    let cancel_req = request(Mode::NativeObjects, &owned, 211);
    let cancel = std::sync::atomic::AtomicBool::new(true);
    let cancel_err = client
        .run_cancellable(&cancel_req, &abc, &cancel)
        .unwrap_err();
    assert_eq!(cancel_err.kind, ace_aac_bridge::FailureKind::Cancelled);
    assert_eq!(cancel_err.code, "bridge.cancelled");

    // 3. Subsequent normal NativeObjects request on the same client succeeds.
    let ok_req = request(Mode::NativeObjects, &owned, 212);
    let (outcome, payload) = execute(&client, &ok_req, &owned);
    let Outcome::Objects { units, runtime, .. } = outcome else {
        panic!("expected NativeObjects recovery after deadline+cancel, got {outcome:?}");
    };
    assert_eq!(runtime, ace_aac_bridge::NativeRuntime::Text);
    assert_eq!(units.len(), 1);
    assert!(!payload.is_empty());
    assert!(started.elapsed().as_secs_f64() <= 10.0);
    eprintln!(
        "native_objects_respects_short_outer_deadline_and_cancellation {:?}",
        started.elapsed()
    );
}

#[cfg(windows)]
#[test]
fn native_collections_admits_text_case_and_lang_nonce_str_entry() {
    let client = client();
    let mut mir = MirModule::new(OwnerScope {
        schema: ace_av_core::contract::MIR_CLOSURES_SCHEMA.into(),
        module: "aac.test.str_entry".into(),
    });
    mir.profile = ace_av_core::contract::AV_CLOSURES_PROFILE.into();
    mir.capabilities = vec![
        ace_av_core::contract::LANGUAGE_VALUES_CAPABILITY.into(),
        ace_av_core::contract::TEXT_CASE_CAPABILITY.into(),
    ];
    let t_str = mir.intern_type(MirType::Str);
    let t_sv = mir.intern_type(MirType::StrView);
    let sig = mir.intern_type(MirType::Fn(FnSig {
        params: vec![],
        result: t_str,
    }));
    let c_hi = mir.consts.len() as u32;
    mir.consts
        .push(MirConst::Str(b"hi".to_vec().into_boxed_slice()));
    mir.funcs.push(MirFunction {
        owner: mir.owner.clone(),
        name: "d_main".into(),
        sig,
        slots: vec![
            MirSlot {
                kind: SlotKind::Local,
                ty: t_sv,
                name: None,
            },
            MirSlot {
                kind: SlotKind::Local,
                ty: t_str,
                name: None,
            },
        ],
        blocks: vec![MirBlock {
            instrs: vec![
                MirInstr::Const {
                    dst: 0,
                    value: c_hi,
                },
                MirInstr::StrUpper { dst: 1, view: 0 },
            ],
            term: Terminator::Return { value: 1 },
        }],
        entry: 0,
        source_snapshot: 0,
        spans: vec![],
        env: None,
    });
    mir.entry = 0;

    // Without lang_nonce, Str entry is rejected at bridge.native-entry.
    let no_nonce = request(Mode::NativeCollections, &mir, 201);
    let (outcome_no, _) = execute(&client, &no_nonce, &mir);
    let Outcome::Failure { error } = outcome_no else {
        panic!("expected Str entry without lang_nonce to fail, got {outcome_no:?}");
    };
    assert_eq!(error.code, "bridge.native-entry");

    // With non-zero lang_nonce, av.text.case/1 + Str entry emits COFF objects.
    let mut with_nonce = request(Mode::NativeCollections, &mir, 202);
    with_nonce.options.lang_nonce = 0x1234_5678_9abc_def1;
    let (outcome_ok, payload) = execute(&client, &with_nonce, &mir);
    let Outcome::Objects {
        units,
        wrapper,
        runtime,
        ..
    } = outcome_ok
    else {
        panic!("expected NativeCollections Objects with lang_nonce, got {outcome_ok:?}");
    };
    assert_eq!(runtime, ace_aac_bridge::NativeRuntime::Collections);
    assert_eq!(units.len(), 1);
    assert!(wrapper.len > 0);
    assert!(!payload.is_empty());
}

#[cfg(target_os = "linux")]
#[test]
fn spark_scalar_objects_and_refusals() {
    use ace_aac_bridge::{Domains, NativeRuntime};
    use ace_native::mn_target::TargetDesc;

    let client = client();
    let mir = fixture(false);
    let mut input = request(Mode::NativeObjects, &mir, 50);
    input.options.lang_nonce = 0xd4;
    let (outcome, bytes) = execute(&client, &input, &mir);
    let Outcome::Objects {
        units,
        wrapper,
        runtime: NativeRuntime::None,
        entry,
    } = outcome
    else {
        panic!("no ARM bundle: {outcome:?}");
    };
    assert!(units.iter().any(|u| u.symbol == entry));
    assert_eq!(wrapper.symbol, "ac_start");
    let mut rest = bytes.as_slice();
    for object in units.iter().chain([&wrapper]) {
        let (unit, tail) = rest.split_at(object.len as usize);
        assert_eq!(blake3::hash(unit).as_bytes(), &object.hash);
        // The support object exports _start, the page slot and the syscall family.
        let export = if object.symbol == "_start" {
            let support =
                ace_native::linux_support::emit_linux_support_object_for(TargetDesc::LINUX_AARCH64)
                    .unwrap();
            assert_eq!(unit, support);
            None
        } else {
            Some(object.symbol.as_str())
        };
        ace_av::elf_admission::check_elf_unit(unit, 183, export)
            .unwrap_or_else(|error| panic!("{}: {error:?}", object.symbol));
        assert!(ace_av::elf_admission::check_elf_unit(unit, 62, None).is_err());
        rest = tail;
    }
    assert!(rest.is_empty());
    assert_eq!(input.domains.target, TargetDesc::LINUX_AARCH64.triple());
    let refuse = |bad: &Request, code: &str| {
        let (outcome, payload) = execute(&client, bad, &mir);
        assert!(
            matches!(&outcome, Outcome::Failure { error } if error.code == code),
            "{outcome:?}"
        );
        assert!(payload.is_empty());
    };
    let mut bad = input.clone();
    bad.domains = Domains::windows(input.mode);
    refuse(&bad, "bridge.domains");
    bad = input.clone();
    bad.mode = Mode::NativeCollections;
    refuse(&bad, "bridge.domains");
    bad = input.clone();
    bad.external_provider = Some([1; 32]);
    refuse(&bad, "bridge.foreign-authority");
    let mut bad_ct = request(Mode::CompileTime, &mir, 59);
    bad_ct.external_provider = Some([1; 32]);
    refuse(&bad_ct, "bridge.foreign-domain");
    let (response, payload) = client.run(&input, b"not an ABC").unwrap();
    assert!(
        matches!(response.outcome, Outcome::Failure { error } if error.kind == ace_aac_bridge::FailureKind::Admission)
    );
    assert!(payload.is_empty());
    assert_eq!(execute(&client, &input, &mir).1, bytes);
}

#[cfg(target_os = "linux")]
#[test]
fn spark_ct_exhausts_fuel_then_recovers() {
    use ace_aac_bridge::FailureKind;
    let client = client();
    let mir = fixture(false);
    let mut looping = mir.clone();
    looping.funcs[0].blocks[0].term = Terminator::Jump { target: 0 };
    let mut input = request(Mode::CompileTime, &looping, 60);
    let (outcome, bytes) = execute(&client, &input, &looping);
    assert!(
        matches!(&outcome, Outcome::Failure { error } if error.kind == FailureKind::Resource
        && error.code == "av.resource.instr-steps"),
        "{outcome:?}"
    );
    assert!(bytes.is_empty());
    input.options.remaining_ms = 0;
    let abc = ace_av_core::encode_abc(&mir).unwrap().to_flat();
    let err = client.run(&input, &abc).unwrap_err();
    assert_eq!(
        (err.kind, err.code.as_str()),
        (FailureKind::Resource, "bridge.deadline")
    );
    let next = request(Mode::CompileTime, &mir, 61);
    let (outcome, bytes) = execute(&client, &next, &mir);
    assert!(
        matches!(outcome, Outcome::Value { value: Value::I32(7), facts } if facts.live_text == 0)
    );
    assert!(bytes.is_empty());
}

#[cfg(target_os = "linux")]
#[test]
fn spark_ct_cancels_a_running_worker_and_reaps_it() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let client = client();
    let mut looping = fixture(false);
    looping.funcs[0].blocks[0].term = Terminator::Jump { target: 0 };
    let input = request(Mode::CompileTime, &looping, 62);
    let abc = ace_av_core::encode_abc(&looping).unwrap().to_flat();
    let cancel = AtomicBool::new(false);
    // Observe only this calling thread's children, even under the Rust harness.
    let children = std::fs::canonicalize("/proc/thread-self/children").unwrap();
    let tool = std::fs::canonicalize(env!("CARGO_BIN_EXE_ace-aac-bridge")).unwrap();
    std::thread::scope(|scope| {
        let watcher = scope.spawn(|| {
            let start = Instant::now();
            while start.elapsed() < std::time::Duration::from_secs(1) {
                let ids = std::fs::read_to_string(&children).unwrap();
                for pid in ids.split_whitespace() {
                    let child = std::path::PathBuf::from("/proc").join(pid);
                    if std::fs::read_link(child.join("exe")).as_ref().ok() == Some(&tool) {
                        cancel.store(true, Ordering::Release);
                        return child;
                    }
                }
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            panic!("did not observe the CT worker");
        });
        let error = client.run_cancellable(&input, &abc, &cancel).unwrap_err();
        assert_eq!(error.kind, ace_aac_bridge::FailureKind::Cancelled);
        assert_eq!(error.code, "bridge.cancelled");
        assert!(!watcher.join().unwrap().exists());
    });
    let scalar = fixture(false);
    let (outcome, _) = execute(&client, &request(Mode::CompileTime, &scalar, 63), &scalar);
    assert!(matches!(
        outcome,
        Outcome::Value {
            value: Value::I32(7),
            ..
        }
    ));
}

#[cfg(all(target_os = "linux", target_arch = "aarch64", target_env = "gnu"))]
fn build_ar_archive(member_name: &str, member_bytes: &[u8]) -> Vec<u8> {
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

#[cfg(all(target_os = "linux", target_arch = "aarch64", target_env = "gnu"))]
#[test]
fn spark_foreign_native_objects_and_ct_refusal() {
    use ace_aac_bridge::{ForeignConfig, NativeRuntime};
    use ace_foreign_contract::manual::{HostAuthority, ManualDecl, ManualManifest, SOURCE_CAP};
    use ace_foreign_contract::plan::ProviderAbi;
    use ace_foreign_contract::resource::{
        ResKind, ResOut, ResourceForm, ResourceSig, RESOURCE_CAP, RESOURCE_SIG_FORMAT,
    };
    use ace_foreign_contract::{
        FactsSource, FnFact, FnForm, InterfaceFacts, LaneKind, FACTS_FORMAT,
    };
    use ace_native::mn_target::TargetDesc;
    use std::collections::BTreeSet;

    let tmp = tempfile::tempdir().unwrap();
    let arm_obj =
        ace_native::linux_support::emit_linux_support_object_for(TargetDesc::LINUX_AARCH64)
            .unwrap();
    let x64_obj =
        ace_native::linux_support::emit_linux_support_object_for(TargetDesc::LINUX_X86_64).unwrap();
    let arm_archive = build_ar_archive("provider_arm64.o", &arm_obj);
    let x64_archive = build_ar_archive("provider_x64.o", &x64_obj);

    let arm_lib = tmp.path().join("libprov_arm64.a");
    let x64_lib = tmp.path().join("libprov_x64.a");
    std::fs::write(&arm_lib, &arm_archive).unwrap();
    std::fs::write(&x64_lib, &x64_archive).unwrap();

    let manifest = ManualManifest {
        schema: "ace.foreign.manual/2".into(),
        review_id: "review/spark-bridge-foreign-v1".into(),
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
                id: "manual/review/spark-bridge-foreign-v1".into(),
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
    let contract_digest = manifest.contract_digest().unwrap();
    let provider_digest = "c".repeat(64);
    let host_auth = HostAuthority {
        review_id: manifest.review_id.clone(),
        contract_digest: contract_digest.clone(),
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

    let owner = OwnerScope {
        schema: ace_av_core::contract::MIR_OWNED_SCHEMA.into(),
        module: "spark.foreign".into(),
    };
    let mut mir = MirModule::new_owned(owner.clone());
    mir.capabilities.push(SOURCE_CAP.into());
    mir.capabilities.push(RESOURCE_CAP.into());
    let i32_ty = mir.intern_type(MirType::I32);
    let sig = mir.intern_type(MirType::Fn(FnSig {
        params: vec![],
        result: i32_ty,
    }));
    mir.consts.push(MirConst::I32(4));
    mir.consts.push(MirConst::I32(5));
    mir.funcs.push(MirFunction {
        owner: owner.clone(),
        name: "main".into(),
        sig,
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

    let write_cfg = |name: &str, lib: &std::path::Path, lib_bytes: &[u8], m: &ManualManifest| {
        let cfg = ForeignConfig {
            library: lib.canonicalize().unwrap(),
            library_hash: *blake3::hash(lib_bytes).as_bytes(),
            contract_digest: m.contract_digest().unwrap(),
            provider_digest: provider_digest.clone(),
            exports: BTreeSet::from(["spark_add_v1".to_string()]),
            manifest: m.clone(),
        };
        let path = tmp.path().join(name);
        let bytes = serde_json::to_vec(&cfg).unwrap();
        let hash = *blake3::hash(&bytes).as_bytes();
        std::fs::write(&path, &bytes).unwrap();
        (path, hash)
    };

    // 1. Valid AArch64 native foreign objects emit ELF64 AArch64 units + wrapper.
    let (arm_cfg, arm_hash) = write_cfg("arm.json", &arm_lib, &arm_archive, &manifest);
    let arm_client = client().with_foreign_provider(&arm_cfg, arm_hash).unwrap();
    let mut req = request(Mode::NativeObjects, &mir, 70);
    req.external_provider = Some(arm_hash);
    req.options.lang_nonce = 70;
    let (outcome, bytes) = execute(&arm_client, &req, &mir);
    let Outcome::Objects {
        units,
        wrapper,
        runtime,
        ..
    } = outcome
    else {
        panic!("expected Objects, got {outcome:?}");
    };
    assert_eq!(runtime, NativeRuntime::None);
    assert_eq!(wrapper.symbol, "ac_start");
    let mut rest = bytes.as_slice();
    for object in units.iter().chain([&wrapper]) {
        let (unit, tail) = rest.split_at(object.len as usize);
        assert_eq!(blake3::hash(unit).as_bytes(), &object.hash);
        ace_av::elf_admission::check_elf_unit(unit, 183, None)
            .unwrap_or_else(|e| panic!("{}: {e:?}", object.symbol));
        rest = tail;
    }
    assert!(rest.is_empty());

    // 2. CompileTime mode with the same valid permit is strictly refused (0 external CT calls).
    let mut ct_req = request(Mode::CompileTime, &mir, 71);
    ct_req.external_provider = Some(arm_hash);
    let (ct_out, ct_payload) = execute(&arm_client, &ct_req, &mir);
    assert!(
        matches!(&ct_out, Outcome::Failure { error } if error.code == "bridge.foreign-domain"),
        "{ct_out:?}"
    );
    assert!(ct_payload.is_empty());

    // 3. Wrong-machine (EM_X86_64) static archive with valid hash is refused at bridge.foreign-library-machine.
    let (x64_cfg, x64_hash) = write_cfg("x64.json", &x64_lib, &x64_archive, &manifest);
    let x64_client = client().with_foreign_provider(&x64_cfg, x64_hash).unwrap();
    let mut x64_req = request(Mode::NativeObjects, &mir, 72);
    x64_req.external_provider = Some(x64_hash);
    x64_req.options.lang_nonce = 72;
    let (x64_out, x64_payload) = execute(&x64_client, &x64_req, &mir);
    assert!(
        matches!(&x64_out, Outcome::Failure { error } if error.code == "bridge.foreign-library-machine"),
        "{x64_out:?}"
    );
    assert!(x64_payload.is_empty());

    // 4. Same-name archive swap after ForeignConfig freeze is refused at bridge.foreign-library-identity.
    let mut swapped = arm_archive.clone();
    swapped.extend_from_slice(b"TAMPERED");
    std::fs::write(&arm_lib, &swapped).unwrap();
    let (tamper_out, tamper_payload) = execute(&arm_client, &req, &mir);
    assert!(
        matches!(&tamper_out, Outcome::Failure { error } if error.code == "bridge.foreign-library-identity"),
        "{tamper_out:?}"
    );
    assert!(tamper_payload.is_empty());

    // 5. Wrong host target in manifest is refused at bridge.foreign-host-domain.
    let mut win_manifest = manifest.clone();
    win_manifest.target = ace_foreign_contract::plan::TARGET.into();
    win_manifest.callconv = "windows-x64".into();
    let (win_cfg, win_hash) = write_cfg("win.json", &arm_lib, &swapped, &win_manifest);
    let win_client = client().with_foreign_provider(&win_cfg, win_hash).unwrap();
    let mut win_req = request(Mode::NativeObjects, &mir, 73);
    win_req.external_provider = Some(win_hash);
    win_req.options.lang_nonce = 73;
    let (win_out, _) = execute(&win_client, &win_req, &mir);
    assert!(
        matches!(&win_out, Outcome::Failure { error } if error.code == "bridge.foreign-host-domain"),
        "{win_out:?}"
    );

    // 6. Recovery: restoring valid AArch64 archive yields byte-identical ELF64 objects.
    std::fs::write(&arm_lib, &arm_archive).unwrap();
    let (recovered_out, recovered_bytes) = execute(&arm_client, &req, &mir);
    assert!(
        matches!(recovered_out, Outcome::Objects { .. }),
        "{recovered_out:?}"
    );
    assert_eq!(recovered_bytes, bytes);
}

#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
fn collections_fixture_two_units() -> MirModule {
    let owner = OwnerScope {
        schema: ace_av_core::contract::MIR_COLLECTIONS_SCHEMA.into(),
        module: "plan1521.coll".into(),
    };
    let mut mir = MirModule::new_collections(owner.clone());
    let i32_ty = mir.intern_type(MirType::I32);
    let list_ty = mir.intern_type(MirType::List(ListTypeRef { elem: i32_ty }));
    let fn_sig = mir.intern_type(MirType::Fn(FnSig {
        params: vec![],
        result: i32_ty,
    }));
    let c40 = mir.consts.len() as u32;
    mir.consts.push(MirConst::I32(40));
    let c2 = mir.consts.len() as u32;
    mir.consts.push(MirConst::I32(2));

    // Unit 0: helper() -> int (uses List<int> push + len + value)
    mir.funcs.push(MirFunction {
        owner: owner.clone(),
        name: "helper".into(),
        sig: fn_sig,
        slots: vec![
            MirSlot {
                kind: SlotKind::Temp,
                ty: list_ty,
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
            MirSlot {
                kind: SlotKind::Temp,
                ty: i32_ty,
                name: None,
            },
        ],
        blocks: vec![MirBlock {
            instrs: vec![
                MirInstr::ListNew {
                    dst: 0,
                    list_ty,
                    cap: 0,
                },
                MirInstr::Const { dst: 1, value: c40 },
                MirInstr::ListPush { root: 0, value: 1 },
                MirInstr::ListLen { dst: 2, src: 0 },
                MirInstr::Bin {
                    dst: 3,
                    op: BinOp::AddI32,
                    lhs: 1,
                    rhs: 2,
                },
                MirInstr::Drop { slot: 0 },
            ],
            term: Terminator::Return { value: 3 },
        }],
        entry: 0,
        source_snapshot: 0,
        spans: vec![],
        env: None,
    });
    // Unit 1: main() -> int (calls helper() and adds 1)
    mir.funcs.push(MirFunction {
        owner,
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
                MirInstr::Call {
                    dst: 0,
                    callee: CalleeRef::Func(0),
                    args: vec![],
                },
                MirInstr::Const { dst: 1, value: c2 },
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
    mir.entry = 1;
    mir
}

#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
#[test]
fn spark_experiment_codegen_hosted_and_ordinary_collections_v01() {
    use ace_aac_bridge::experiment::{
        COLLECTIONS_ABI, EXPERIMENT_CONFIG_SCHEMA, MIR_RULES_OFF, SPARK_TARGET,
    };
    use ace_aac_bridge::{blake3_file_hex, ExperimentConfig, FaultInject, FaultKind};

    let started = Instant::now();
    let bridge_path = Path::new(env!("CARGO_BIN_EXE_ace-aac-bridge"));
    let bridge_b3 = blake3_file_hex(bridge_path).unwrap();
    let cli = Client::new(bridge_path).unwrap();
    let mir = collections_fixture_two_units();
    let abc = ace_av_core::encode_abc(&mir).unwrap().to_flat();
    let tmp = tempfile::tempdir().unwrap();

    for (mode, default_opt) in [
        (Mode::NativeHostedCollections, "speed"),
        (Mode::NativeCollections, "none"),
    ] {
        let mut base_req = request(
            mode,
            &mir,
            if mode == Mode::NativeHostedCollections {
                81
            } else {
                82
            },
        );
        base_req.options.remaining_ms = 5000;
        let (default_resp, default_bytes) = cli.run(&base_req, &abc).unwrap();
        assert!(matches!(default_resp.outcome, Outcome::Objects { .. }));

        // 1. Explicit same-value config must match unmodified default worker byte-for-byte.
        let same_cfg = ExperimentConfig {
            schema: EXPERIMENT_CONFIG_SCHEMA.into(),
            purpose: "bridge-conformance-v01".into(),
            target: SPARK_TARGET.into(),
            abi: COLLECTIONS_ABI.into(),
            mode,
            opt_level: default_opt.into(),
            regalloc_algorithm: "backtracking".into(),
            mir_rules_version: MIR_RULES_OFF.into(),
            bridge_blake3: bridge_b3.clone(),
            tool_digest: "conformance-tool-v1".into(),
            runtime_blake3: "none".into(),
            fault_inject: None,
            fn_cache: None,
            parallel_threads: None,
        };
        let tag = if mode == Mode::NativeHostedCollections {
            "hosted"
        } else {
            "ordinary"
        };
        let cfg_p = tmp.path().join(format!("{tag}-same.cfg.json"));
        let wit_p = tmp.path().join(format!("{tag}-same.wit.json"));
        let cfg_h = same_cfg.write_noclobber(&cfg_p).unwrap();
        let (exp_resp, exp_bytes, wit) = cli
            .run_experiment(&base_req, &abc, &cfg_p, cfg_h, &wit_p)
            .unwrap();
        assert_eq!(
            exp_resp, default_resp,
            "{tag}: same-value response mismatch"
        );
        assert_eq!(
            exp_bytes, default_bytes,
            "{tag}: same-value object bytes mismatch"
        );
        assert_eq!(wit.collection_units.len(), 2);
        assert_eq!(wit.readback.as_ref().unwrap().isa_reads, 2);
        assert!(
            wit.non_applicable_objects
                .iter()
                .any(|o| o.role == "linux_support"),
            "non-applicable linux_support must be listed separately"
        );
        let isa = wit.isa_identity.as_ref().unwrap();
        assert_eq!(isa.opt_level, default_opt);
        assert_eq!(isa.regalloc_algorithm, "backtracking");
        assert_eq!(isa.flags["is_pic"], "false");
        assert_eq!(isa.flags["enable_verifier"], "true");

        // 2. Single-factor variations: opt_level flip & regalloc_algorithm flip.
        let other_opt = if default_opt == "speed" {
            "none"
        } else {
            "speed"
        };
        for (label, opt, algo) in [
            ("opt-flip", other_opt, "backtracking"),
            ("regalloc-flip", default_opt, "single_pass"),
        ] {
            let mut cfg = same_cfg.clone();
            cfg.opt_level = opt.into();
            cfg.regalloc_algorithm = algo.into();
            let cp = tmp.path().join(format!("{tag}-{label}.cfg.json"));
            let wp = tmp.path().join(format!("{tag}-{label}.wit.json"));
            let ch = cfg.write_noclobber(&cp).unwrap();
            let (resp, bytes, w) = cli.run_experiment(&base_req, &abc, &cp, ch, &wp).unwrap();
            assert!(matches!(resp.outcome, Outcome::Objects { .. }));
            assert!(!bytes.is_empty());
            let wi = w.isa_identity.as_ref().unwrap();
            assert_eq!(wi.opt_level, opt);
            assert_eq!(wi.regalloc_algorithm, algo);
            assert_eq!(w.readback.as_ref().unwrap().isa_reads, 2);
        }

        // 3. Deliberate 1st-unit opt_level and regalloc mismatches caught at exact index=0.
        for (label, kind, expected_needle) in [
            ("fault-opt", FaultKind::OptLevel, "index=0 opt_level:"),
            (
                "fault-regalloc",
                FaultKind::RegallocAlgorithm,
                "index=0 regalloc_algorithm:",
            ),
        ] {
            let mut cfg = same_cfg.clone();
            cfg.fault_inject = Some(FaultInject {
                unit_index: 0,
                kind,
            });
            let cp = tmp.path().join(format!("{tag}-{label}.cfg.json"));
            let wp = tmp.path().join(format!("{tag}-{label}.wit.json"));
            let ch = cfg.write_noclobber(&cp).unwrap();
            let (resp, bytes, w) = cli.run_experiment(&base_req, &abc, &cp, ch, &wp).unwrap();
            assert!(bytes.is_empty(), "{tag}/{label} must publish zero objects");
            let Outcome::Failure { error } = resp.outcome else {
                panic!("{tag}/{label} unexpectedly succeeded");
            };
            assert_eq!(error.code, "mn.admit.isa");
            assert!(
                error.message.contains(expected_needle),
                "{tag}/{label}: got `{}`",
                error.message
            );
            assert_eq!(w.status, "failure");
            assert!(w.collection_units.is_empty());
        }

        // 4. Normal unmodified entrypoint remains untouched after faults.
        let (after_resp, after_bytes) = cli.run(&base_req, &abc).unwrap();
        assert_eq!(after_resp, default_resp);
        assert_eq!(after_bytes, default_bytes);
    }
    eprintln!(
        "spark_experiment_codegen_hosted_and_ordinary_collections_v01 {:?}",
        started.elapsed()
    );
}

#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
#[test]
fn spark_experiment_negative_controls_v02() {
    use ace_aac_bridge::experiment::{
        COLLECTIONS_ABI, EXPERIMENT_CONFIG_SCHEMA, MIR_RULES_OFF, SPARK_TARGET,
    };
    use ace_aac_bridge::{
        accept_response_bytes, blake3_file_hex, verify_experiment_response, ExperimentConfig,
        Response,
    };

    let started = Instant::now();
    let bridge_path = Path::new(env!("CARGO_BIN_EXE_ace-aac-bridge"));
    let bridge_b3 = blake3_file_hex(bridge_path).unwrap();
    let cli = Client::new(bridge_path).unwrap();
    let mir = collections_fixture_two_units();
    let abc = ace_av_core::encode_abc(&mir).unwrap().to_flat();
    let tmp = tempfile::tempdir().unwrap();

    let mut req_a = request(Mode::NativeHostedCollections, &mir, 91);
    req_a.options.remaining_ms = 5000;
    let mut req_b = req_a.clone();
    req_b.id = [92; 16];

    let cfg_a = ExperimentConfig {
        schema: EXPERIMENT_CONFIG_SCHEMA.into(),
        purpose: "bridge-conformance-v02".into(),
        target: SPARK_TARGET.into(),
        abi: COLLECTIONS_ABI.into(),
        mode: Mode::NativeHostedCollections,
        opt_level: "speed".into(),
        regalloc_algorithm: "backtracking".into(),
        mir_rules_version: MIR_RULES_OFF.into(),
        bridge_blake3: bridge_b3.clone(),
        tool_digest: "sdk-a".into(),
        runtime_blake3: "rt-a".into(),
        fault_inject: None,
        fn_cache: None,
        parallel_threads: None,
    };
    let mut cfg_b = cfg_a.clone();
    cfg_b.opt_level = "none".into();

    let ca_p = tmp.path().join("a.cfg.json");
    let wa_p = tmp.path().join("a.wit.json");
    let cb_p = tmp.path().join("b.cfg.json");
    let wb_p = tmp.path().join("b.wit.json");
    let ca_h = cfg_a.write_noclobber(&ca_p).unwrap();
    let cb_h = cfg_b.write_noclobber(&cb_p).unwrap();

    let (resp_a, pay_a, _wa) = cli
        .run_experiment(&req_a, &abc, &ca_p, ca_h, &wa_p)
        .unwrap();
    let (resp_b, pay_b, _wb) = cli
        .run_experiment(&req_b, &abc, &cb_p, cb_h, &wb_p)
        .unwrap();

    // 1. Swapped internally-valid replies must fail verification before link.
    let err_swap = verify_experiment_response(
        &req_a,
        resp_a.request_hash,
        &abc,
        &resp_b,
        &pay_b,
        &cfg_a,
        ca_h,
        &wa_p,
    )
    .unwrap_err();
    assert_eq!(err_swap.code, "bridge.response-identity");

    // Even if we force resp_b to carry req_a's id + request_hash, witness catches swapped object bytes!
    let mut forged = resp_b.clone();
    forged.id = req_a.id;
    forged.request_hash = resp_a.request_hash;
    let err_forged = verify_experiment_response(
        &req_a,
        resp_a.request_hash,
        &abc,
        &forged,
        &pay_b,
        &cfg_a,
        ca_h,
        &wa_p,
    )
    .unwrap_err();
    assert_eq!(err_forged.code, "bridge.experiment-witness-units");

    // 2. Alter AR01 id alone (with valid recomputed AR01 frame checksum) -> rejected.
    let encode_ar01 = |r: &Response, p: &[u8]| -> Vec<u8> {
        let meta = serde_json::to_vec(r).unwrap();
        let mut h = blake3::Hasher::new();
        h.update(&(meta.len() as u32).to_le_bytes());
        h.update(&(p.len() as u32).to_le_bytes());
        h.update(&meta);
        h.update(p);
        let digest = *h.finalize().as_bytes();
        let mut out = Vec::with_capacity(44 + meta.len() + p.len());
        out.extend_from_slice(b"AR01");
        out.extend_from_slice(&(meta.len() as u32).to_le_bytes());
        out.extend_from_slice(&(p.len() as u32).to_le_bytes());
        out.extend_from_slice(&digest);
        out.extend_from_slice(&meta);
        out.extend_from_slice(p);
        out
    };
    let mut bad_id = resp_a.clone();
    bad_id.id[0] ^= 0xff;
    let err_id = accept_response_bytes(&req_a, resp_a.request_hash, &encode_ar01(&bad_id, &pay_a))
        .unwrap_err();
    assert_eq!(err_id.code, "bridge.response-identity");

    // 3. Alter AR01 request_hash alone (with valid recomputed AR01 checksum) -> rejected.
    let mut bad_hash = resp_a.clone();
    bad_hash.request_hash[0] ^= 0xff;
    let err_hash =
        accept_response_bytes(&req_a, resp_a.request_hash, &encode_ar01(&bad_hash, &pay_a))
            .unwrap_err();
    assert_eq!(err_hash.code, "bridge.response-identity");

    // 4. Altered tool_digest / SDK / runtime / opt_level declaration rejected.
    let mut wrong_sdk = cfg_a.clone();
    wrong_sdk.tool_digest = "sdk-other".into();
    assert_eq!(
        verify_experiment_response(
            &req_a,
            resp_a.request_hash,
            &abc,
            &resp_a,
            &pay_a,
            &wrong_sdk,
            ca_h,
            &wa_p
        )
        .unwrap_err()
        .code,
        "bridge.experiment-witness-identity"
    );

    // 5. Scalar / CT request sent to `--worker-experiment` is rejected fail-closed.
    let scalar_mir = fixture(false);
    let scalar_abc = ace_av_core::encode_abc(&scalar_mir).unwrap().to_flat();
    let mut scalar_req = request(Mode::NativeObjects, &scalar_mir, 93);
    scalar_req.options.lang_nonce = 93;
    let ws_p = tmp.path().join("scalar.wit.json");
    let (s_resp, s_pay, s_wit) = cli
        .run_experiment(&scalar_req, &scalar_abc, &ca_p, ca_h, &ws_p)
        .unwrap();
    assert!(s_pay.is_empty());
    assert!(matches!(
        s_resp.outcome,
        Outcome::Failure { ref error } if error.code == "bridge.experiment-mode"
    ));
    assert_eq!(s_wit.status, "failure");

    // 6. Disallowed opt_level / regalloc / mir_rules_version rejected before spawning.
    let mut bad_opt = cfg_a.clone();
    bad_opt.opt_level = "speed_and_size".into();
    assert_eq!(
        bad_opt.validate().unwrap_err().code,
        "bridge.experiment-config"
    );
    let mut bad_mir = cfg_a.clone();
    bad_mir.mir_rules_version = "r1".into();
    assert_eq!(
        bad_mir.validate().unwrap_err().code,
        "bridge.experiment-config"
    );

    // 7. Switching A -> B -> A yields byte-identical A objects.
    let wa2_p = tmp.path().join("a2.wit.json");
    let (resp_a2, pay_a2, _) = cli
        .run_experiment(&req_a, &abc, &ca_p, ca_h, &wa2_p)
        .unwrap();
    assert_eq!(resp_a2, resp_a);
    assert_eq!(pay_a2, pay_a);

    eprintln!(
        "spark_experiment_negative_controls_v02 {:?}",
        started.elapsed()
    );
}

#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
#[test]
fn spark_emission_reuse_original_path_v02_v03() {
    let started = Instant::now();
    let bridge_path = Path::new(env!("CARGO_BIN_EXE_ace-aac-bridge"));
    let cli = Client::new(bridge_path).unwrap();
    let mir = collections_fixture_two_units();
    let abc = ace_av_core::encode_abc(&mir).unwrap().to_flat();

    // 1. Hosted & ordinary collections emit deterministic AArch64 ELF64 (e_machine == 183)
    //    with byte-identical objects across repeated requests with identical nonce.
    for (mode, nonce) in [
        (Mode::NativeHostedCollections, 181),
        (Mode::NativeCollections, 182),
    ] {
        let mut req = request(mode, &mir, nonce);
        req.options.remaining_ms = 5000;
        let (r1, p1) = cli.run(&req, &abc).unwrap();
        let (r2, p2) = cli.run(&req, &abc).unwrap();
        assert_eq!(r1.outcome, r2.outcome);
        assert_eq!(p1, p2);
        let Outcome::Objects {
            ref units,
            ref wrapper,
            ..
        } = r1.outcome
        else {
            panic!("expected Objects outcome for {mode:?}");
        };
        assert!(units.len() >= 2);
        let mut off = 0usize;
        for obj in units.iter().chain(std::iter::once(wrapper)) {
            let end = off + obj.len as usize;
            let elf = &p1[off..end];
            assert_eq!(&elf[0..4], b"\x7fELF", "object {} not ELF", obj.symbol);
            let e_machine = u16::from_le_bytes([elf[18], elf[19]]);
            assert_eq!(
                e_machine, 183,
                "object {} e_machine != EM_AARCH64",
                obj.symbol
            );
            off = end;
        }
        assert_eq!(off, p1.len());
    }

    // 2. Capability mismatch must fail closed with `bridge.capability` and zero payload.
    let mut bad_cap = request(Mode::NativeCollections, &mir, 183);
    bad_cap.capabilities.push("platform.fs.read".into());
    let (cap_resp, cap_pay) = cli.run(&bad_cap, &abc).unwrap();
    assert!(cap_pay.is_empty());
    assert!(matches!(
        cap_resp.outcome,
        Outcome::Failure { ref error } if error.code == "bridge.capability"
    ));

    // 3. Truncated/corrupt ABC failure followed by valid request recovers cleanly.
    let mut bad_abc_req = request(Mode::NativeHostedCollections, &mir, 184);
    bad_abc_req.options.remaining_ms = 5000;
    let (bad_resp, bad_pay) = cli.run(&bad_abc_req, &abc[..abc.len() / 2]).unwrap();
    assert!(bad_pay.is_empty());
    assert!(matches!(bad_resp.outcome, Outcome::Failure { .. }));

    let mut ok_after = request(Mode::NativeHostedCollections, &mir, 185);
    ok_after.options.remaining_ms = 5000;
    let (ok_resp, ok_pay) = cli.run(&ok_after, &abc).unwrap();
    assert!(matches!(ok_resp.outcome, Outcome::Objects { .. }));
    assert!(!ok_pay.is_empty());

    eprintln!(
        "spark_emission_reuse_original_path_v02_v03 {:?}",
        started.elapsed()
    );
}

#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
#[test]
fn spark_fn_cache_v01_v02_v03_hits_invalidation_tamper_recovery() {
    use ace_aac_bridge::experiment::{
        COLLECTIONS_ABI, EXPERIMENT_CONFIG_SCHEMA, MIR_RULES_OFF, SPARK_TARGET,
    };
    use ace_aac_bridge::{
        blake3_file_hex, ExperimentConfig, FnCacheConfig, DEFAULT_FN_CACHE_MAX_BYTES,
    };

    let started = Instant::now();
    let bridge_path = Path::new(env!("CARGO_BIN_EXE_ace-aac-bridge"));
    let bridge_b3 = blake3_file_hex(bridge_path).unwrap();
    let cli = Client::new(bridge_path).unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let cache_dir = tmp.path().join("fn-cache");

    let mir_42 = collections_fixture_two_units();
    let abc_42 = ace_av_core::encode_abc(&mir_42).unwrap().to_flat();
    let mut mir_43 = mir_42.clone();
    // Mutate only helper's constant (second function body), leaving `main` untouched.
    if let Some(ace_av_core::mir::MirConst::I32(v)) = mir_43.consts.get_mut(0) {
        *v += 1;
    } else {
        mir_43.consts.push(ace_av_core::mir::MirConst::I32(999));
    }
    let abc_43 = ace_av_core::encode_abc(&mir_43).unwrap().to_flat();

    let make_cfg = |opt: &str, mode: Mode, forbid_emit: bool, max_bytes: u64| ExperimentConfig {
        schema: EXPERIMENT_CONFIG_SCHEMA.into(),
        purpose: "plan-1486-conformance".into(),
        target: SPARK_TARGET.into(),
        abi: COLLECTIONS_ABI.into(),
        mode,
        opt_level: opt.into(),
        regalloc_algorithm: "backtracking".into(),
        mir_rules_version: MIR_RULES_OFF.into(),
        bridge_blake3: bridge_b3.clone(),
        tool_digest: "tool-1486".into(),
        runtime_blake3: "rt-1486".into(),
        fault_inject: None,
        fn_cache: Some(FnCacheConfig {
            cache_dir: cache_dir.to_string_lossy().into_owned(),
            max_bytes,
            forbid_emit,
        }),
        parallel_threads: None,
    };

    // Baseline cold without fn_cache (0 cache reads, 0 cache writes)
    let mut req_cold = request(Mode::NativeHostedCollections, &mir_42, 190);
    req_cold.options.remaining_ms = 5000;
    let (resp_cold, pay_cold) = cli.run(&req_cold, &abc_42).unwrap();
    assert!(
        !cache_dir.exists(),
        "default worker must not touch fn_cache"
    );

    // 1. V-01 Cold fill: 2 misses, 2 emitted, 2 published, byte-identical to default worker!
    let cfg_fill = make_cfg(
        "speed",
        Mode::NativeHostedCollections,
        false,
        DEFAULT_FN_CACHE_MAX_BYTES,
    );
    let cp1 = tmp.path().join("c1.json");
    let wp1 = tmp.path().join("w1.json");
    let ch1 = cfg_fill.write_noclobber(&cp1).unwrap();
    let (r1, p1, w1) = cli
        .run_experiment(&req_cold, &abc_42, &cp1, ch1, &wp1)
        .unwrap();
    assert_eq!(r1.outcome, resp_cold.outcome);
    assert_eq!(p1, pay_cold);
    let fc1 = w1.fn_cache.as_ref().unwrap();
    assert_eq!(
        (
            fc1.total_units,
            fc1.hits,
            fc1.misses,
            fc1.emitted_units,
            fc1.published
        ),
        (2, 0, 2, 2, 2)
    );
    assert_eq!(w1.readback.as_ref().unwrap().isa_reads, 2);

    // 2. V-01 Warm reopen with forbid_emit=true: 2 hits, 0 emitted, byte-identical!
    let cfg_hot = make_cfg(
        "speed",
        Mode::NativeHostedCollections,
        true,
        DEFAULT_FN_CACHE_MAX_BYTES,
    );
    let cp2 = tmp.path().join("c2.json");
    let wp2 = tmp.path().join("w2.json");
    let ch2 = cfg_hot.write_noclobber(&cp2).unwrap();
    let (r2, p2, w2) = cli
        .run_experiment(&req_cold, &abc_42, &cp2, ch2, &wp2)
        .unwrap();
    assert_eq!(r2.outcome, resp_cold.outcome);
    assert_eq!(p2, pay_cold);
    let fc2 = w2.fn_cache.as_ref().unwrap();
    assert_eq!(
        (
            fc2.total_units,
            fc2.hits,
            fc2.misses,
            fc2.emitted_units,
            fc2.published
        ),
        (2, 2, 0, 0, 0)
    );
    assert_eq!(w2.readback.as_ref().unwrap().isa_reads, 0);

    // 3. V-01 Negative control: forbid_emit=true MUST reject a miss (mutated ABC)!
    let mut req_43 = request(Mode::NativeHostedCollections, &mir_43, 191);
    req_43.options.remaining_ms = 5000;
    let cp3_forbid = tmp.path().join("c3-forbid.json");
    let wp3_forbid = tmp.path().join("w3-forbid.json");
    let ch3_forbid = cfg_hot.write_noclobber(&cp3_forbid).unwrap();
    let (r3f, p3f, w3f) = cli
        .run_experiment(&req_43, &abc_43, &cp3_forbid, ch3_forbid, &wp3_forbid)
        .unwrap();
    assert!(p3f.is_empty());
    assert!(
        matches!(r3f.outcome, Outcome::Failure { ref error } if error.code == "bridge.fn-cache-forbid-emit")
    );
    assert_eq!(w3f.status, "failure");

    // 4. V-02 Different opt_level (`none`) invalidates cleanly (0 false hits, 2 emitted).
    let cfg_none = make_cfg(
        "none",
        Mode::NativeHostedCollections,
        false,
        DEFAULT_FN_CACHE_MAX_BYTES,
    );
    let cp4 = tmp.path().join("c4.json");
    let wp4 = tmp.path().join("w4.json");
    let ch4 = cfg_none.write_noclobber(&cp4).unwrap();
    let (_, _, w4) = cli
        .run_experiment(&req_cold, &abc_42, &cp4, ch4, &wp4)
        .unwrap();
    let fc4 = w4.fn_cache.as_ref().unwrap();
    assert_eq!((fc4.hits, fc4.misses, fc4.emitted_units), (0, 2, 2));

    // 5. V-03 Tamper a cached .elf entry -> refused & quarantined, rebuilt cold, byte-identical to cold, next reopen hits!
    let mut tampered_any = false;
    for shard in std::fs::read_dir(cache_dir.join("entries"))
        .unwrap()
        .flatten()
    {
        for f in std::fs::read_dir(shard.path()).unwrap().flatten() {
            if f.path().extension().and_then(|s| s.to_str()) == Some("elf") {
                let mut raw = std::fs::read(f.path()).unwrap();
                raw[18] ^= 0xff;
                std::fs::write(f.path(), &raw).unwrap();
                tampered_any = true;
            }
        }
    }
    assert!(tampered_any);
    let cp5 = tmp.path().join("c5.json");
    let wp5 = tmp.path().join("w5.json");
    let ch5 = cfg_fill.write_noclobber(&cp5).unwrap();
    let (r5, p5, w5) = cli
        .run_experiment(&req_cold, &abc_42, &cp5, ch5, &wp5)
        .unwrap();
    assert_eq!(r5.outcome, resp_cold.outcome);
    assert_eq!(p5, pay_cold, "tampered cache entry must never be consumed");
    let fc5 = w5.fn_cache.as_ref().unwrap();
    assert_eq!(
        (fc5.corrupt_refused, fc5.hits, fc5.misses, fc5.emitted_units),
        (2, 0, 2, 2)
    );

    // Reopen after recovery with forbid_emit=true -> 2 hits, 0 emitted!
    let cp6 = tmp.path().join("c6.json");
    let wp6 = tmp.path().join("w6.json");
    let ch6 = cfg_hot.write_noclobber(&cp6).unwrap();
    let (r6, p6, w6) = cli
        .run_experiment(&req_cold, &abc_42, &cp6, ch6, &wp6)
        .unwrap();
    assert_eq!(r6.outcome, resp_cold.outcome);
    assert_eq!(p6, pay_cold);
    let fc6 = w6.fn_cache.as_ref().unwrap();
    assert_eq!(
        (fc6.corrupt_refused, fc6.hits, fc6.misses, fc6.emitted_units),
        (0, 2, 0, 0)
    );

    eprintln!(
        "spark_fn_cache_v01_v02_v03_hits_invalidation_tamper_recovery {:?}",
        started.elapsed()
    );
}

#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
#[test]
fn spark_residency_v02_v03_admission_cancel_and_recovery() {
    use ace_aac_bridge::experiment::{
        COLLECTIONS_ABI, EXPERIMENT_CONFIG_SCHEMA, MIR_RULES_OFF, SPARK_TARGET,
    };
    use ace_aac_bridge::{
        blake3_file_hex, ExperimentConfig, FailureKind, FaultInject, FaultKind, FnCacheConfig,
        DEFAULT_FN_CACHE_MAX_BYTES,
    };
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    let started = Instant::now();
    let bridge_path = Path::new(env!("CARGO_BIN_EXE_ace-aac-bridge"));
    let bridge_b3 = blake3_file_hex(bridge_path).unwrap();
    let cli = Client::new(bridge_path).unwrap();
    let tmp = tempfile::tempdir().unwrap();

    // 1. V-03: Last-unit admission failure emits ZERO objects (unit 0 valid, last unit rejected).
    let mut bad_last = collections_fixture_two_units();
    let str_ty = bad_last.intern_type(MirType::Str);
    let bad_place = bad_last.intern_type(MirType::Place(ListTypeRef { elem: str_ty }));
    bad_last.funcs[1].slots.push(MirSlot {
        kind: SlotKind::Temp,
        ty: bad_place,
        name: None,
    });
    let bad_abc = ace_av_core::encode_abc(&bad_last).unwrap().to_flat();
    let mut bad_req = request(Mode::NativeHostedCollections, &bad_last, 201);
    bad_req.options.remaining_ms = 5000;
    let cfg_plain = ExperimentConfig {
        schema: EXPERIMENT_CONFIG_SCHEMA.into(),
        purpose: "plan-1488-v03-last-unit-admit".into(),
        target: SPARK_TARGET.into(),
        abi: COLLECTIONS_ABI.into(),
        mode: Mode::NativeHostedCollections,
        opt_level: "speed".into(),
        regalloc_algorithm: "backtracking".into(),
        mir_rules_version: MIR_RULES_OFF.into(),
        bridge_blake3: bridge_b3.clone(),
        tool_digest: "residency-v03".into(),
        runtime_blake3: "none".into(),
        fault_inject: None,
        fn_cache: None,
        parallel_threads: None,
    };
    let cp_bad = tmp.path().join("bad-last.cfg.json");
    let wp_bad = tmp.path().join("bad-last.wit.json");
    let ch_bad = cfg_plain.write_noclobber(&cp_bad).unwrap();
    let (bad_resp, bad_pay, bad_wit) = cli
        .run_experiment(&bad_req, &bad_abc, &cp_bad, ch_bad, &wp_bad)
        .unwrap();
    assert!(
        bad_pay.is_empty(),
        "last-unit admission failure must emit zero payload"
    );
    assert!(matches!(
        bad_resp.outcome,
        Outcome::Failure { ref error }
            if error.kind == FailureKind::Admission && error.code == "mn.unsupported.place"
    ));
    assert_eq!(bad_wit.status, "failure");
    assert!(bad_wit.collection_units.is_empty());
    assert!(bad_wit.readback.is_none());

    // 2. V-03: Mid-emission failure (unit 1 fails after unit 0 emits) leaves zero partial output
    //    and next valid request succeeds cleanly.
    let good_mir = collections_fixture_two_units();
    let good_abc = ace_av_core::encode_abc(&good_mir).unwrap().to_flat();
    let mut good_req = request(Mode::NativeHostedCollections, &good_mir, 202);
    good_req.options.remaining_ms = 5000;
    let (base_resp, base_pay) = cli.run(&good_req, &good_abc).unwrap();
    assert!(matches!(base_resp.outcome, Outcome::Objects { .. }));

    let mut cfg_mid = cfg_plain.clone();
    cfg_mid.fault_inject = Some(FaultInject {
        unit_index: 1,
        kind: FaultKind::OptLevel,
    });
    let cp_mid = tmp.path().join("mid-fail.cfg.json");
    let wp_mid = tmp.path().join("mid-fail.wit.json");
    let ch_mid = cfg_mid.write_noclobber(&cp_mid).unwrap();
    let (mid_resp, mid_pay, mid_wit) = cli
        .run_experiment(&good_req, &good_abc, &cp_mid, ch_mid, &wp_mid)
        .unwrap();
    assert!(mid_pay.is_empty());
    assert!(matches!(
        mid_resp.outcome,
        Outcome::Failure { ref error } if error.code == "mn.admit.isa" && error.message.contains("index=1")
    ));
    assert_eq!(mid_wit.status, "failure");
    assert!(mid_wit.collection_units.is_empty());

    // 3. V-03: Client::run_cancellable cancels an active multi-unit collections worker,
    //    reaps the process tree, and leaves subsequent valid requests unaffected.
    let mut big_mir = collections_fixture_two_units();
    let helper_template = big_mir.funcs[0].clone();
    for idx in 0..80 {
        let mut f = helper_template.clone();
        f.name = format!("helper_{idx}");
        big_mir.funcs.push(f);
    }
    let big_abc = ace_av_core::encode_abc(&big_mir).unwrap().to_flat();
    let mut big_req = request(Mode::NativeHostedCollections, &big_mir, 203);
    big_req.options.remaining_ms = 10_000;
    let cancel = Arc::new(AtomicBool::new(false));
    let cancel_bg = Arc::clone(&cancel);
    let trigger = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(25));
        cancel_bg.store(true, Ordering::SeqCst);
    });
    let cancel_err = cli
        .run_cancellable(&big_req, &big_abc, &cancel)
        .unwrap_err();
    trigger.join().unwrap();
    assert_eq!(cancel_err.kind, FailureKind::Cancelled);
    assert_eq!(cancel_err.code, "bridge.cancelled");

    // 4. Recovery & PLAN-1486 fn_cache compatibility after early-release refactor:
    //    cold fill -> warm forbid_emit -> default worker all byte-identical.
    let cache_dir = tmp.path().join("fn-cache");
    let mut cfg_fill = cfg_plain.clone();
    cfg_fill.fn_cache = Some(FnCacheConfig {
        cache_dir: cache_dir.to_string_lossy().into_owned(),
        max_bytes: DEFAULT_FN_CACHE_MAX_BYTES,
        forbid_emit: false,
    });
    let mut cfg_warm = cfg_fill.clone();
    cfg_warm.fn_cache.as_mut().unwrap().forbid_emit = true;
    let cp_f = tmp.path().join("fill.cfg.json");
    let wp_f = tmp.path().join("fill.wit.json");
    let ch_f = cfg_fill.write_noclobber(&cp_f).unwrap();
    let (rf, pf, wf) = cli
        .run_experiment(&good_req, &good_abc, &cp_f, ch_f, &wp_f)
        .unwrap();
    assert_eq!(rf.outcome, base_resp.outcome);
    assert_eq!(pf, base_pay);
    assert_eq!(wf.fn_cache.as_ref().unwrap().emitted_units, 2);

    let cp_w = tmp.path().join("warm.cfg.json");
    let wp_w = tmp.path().join("warm.wit.json");
    let ch_w = cfg_warm.write_noclobber(&cp_w).unwrap();
    let (rw, pw, ww) = cli
        .run_experiment(&good_req, &good_abc, &cp_w, ch_w, &wp_w)
        .unwrap();
    assert_eq!(rw.outcome, base_resp.outcome);
    assert_eq!(pw, base_pay);
    let fcw = ww.fn_cache.as_ref().unwrap();
    assert_eq!((fcw.hits, fcw.emitted_units), (2, 0));

    let (after_resp, after_pay) = cli.run(&good_req, &good_abc).unwrap();
    assert_eq!(after_resp.outcome, base_resp.outcome);
    assert_eq!(after_pay, base_pay);

    eprintln!(
        "spark_residency_v02_v03_admission_cancel_and_recovery {:?}",
        started.elapsed()
    );
}

#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
#[test]
fn spark_parallel_emission_v01_v02_v03_parity_cache_fault_cancel() {
    use ace_aac_bridge::experiment::{
        COLLECTIONS_ABI, EXPERIMENT_CONFIG_SCHEMA, MIR_RULES_OFF, SPARK_TARGET,
    };
    use ace_aac_bridge::{
        blake3_file_hex, ExperimentConfig, FaultInject, FaultKind, FnCacheConfig,
        DEFAULT_FN_CACHE_MAX_BYTES, DEFAULT_MAX_IN_FLIGHT_UNITS,
    };

    let started = Instant::now();
    let bridge_path = Path::new(env!("CARGO_BIN_EXE_ace-aac-bridge"));
    let bridge_b3 = blake3_file_hex(bridge_path).unwrap();
    let cli = Client::new(bridge_path).unwrap();
    let tmp = tempfile::tempdir().unwrap();

    // Build a 24-unit hosted-collections closure so N=2 and N=4 genuinely overlap.
    let mut mir = collections_fixture_two_units();
    let helper_tpl = mir.funcs[0].clone();
    for idx in 0..22 {
        let mut f = helper_tpl.clone();
        f.name = format!("par_helper_{idx}");
        mir.funcs.push(f);
    }
    let abc = ace_av_core::encode_abc(&mir).unwrap().to_flat();
    let mut req = request(Mode::NativeHostedCollections, &mir, 211);
    req.options.remaining_ms = 10_000;

    // 1. Default unmodified serial worker baseline.
    let (def_resp, def_pay) = cli.run(&req, &abc).unwrap();
    assert!(matches!(def_resp.outcome, Outcome::Objects { .. }));

    let make_cfg = |threads: Option<usize>,
                    fc: Option<FnCacheConfig>,
                    fault: Option<FaultInject>| ExperimentConfig {
        schema: EXPERIMENT_CONFIG_SCHEMA.into(),
        purpose: "plan-1489-conformance".into(),
        target: SPARK_TARGET.into(),
        abi: COLLECTIONS_ABI.into(),
        mode: Mode::NativeHostedCollections,
        opt_level: "speed".into(),
        regalloc_algorithm: "backtracking".into(),
        mir_rules_version: MIR_RULES_OFF.into(),
        bridge_blake3: bridge_b3.clone(),
        tool_digest: "parallel-v01".into(),
        runtime_blake3: "none".into(),
        fault_inject: fault,
        fn_cache: fc,
        parallel_threads: threads,
    };

    // Disallowed thread counts must be rejected fail-closed at config validation.
    for bad_t in [0, 3, 5, 8] {
        let bad = make_cfg(Some(bad_t), None, None);
        assert_eq!(bad.validate().unwrap_err().code, "bridge.experiment-config");
    }

    // 2. V-01: direct serial (None), same-scheduler N=1, N=2, and N=4 must all be
    //    100% byte-identical to default worker; N=2 and N=4 observe concurrency >= 2!
    for (tag, threads) in [
        ("serial-direct", None),
        ("sched-1", Some(1)),
        ("par-2", Some(2)),
        ("par-4", Some(4)),
    ] {
        let cfg = make_cfg(threads, None, None);
        let cp = tmp.path().join(format!("{tag}.cfg.json"));
        let wp = tmp.path().join(format!("{tag}.wit.json"));
        let ch = cfg.write_noclobber(&cp).unwrap();
        let (resp, pay, wit) = cli.run_experiment(&req, &abc, &cp, ch, &wp).unwrap();
        assert_eq!(resp, def_resp, "{tag}: response mismatch");
        assert_eq!(pay, def_pay, "{tag}: payload bytes mismatch");
        assert_eq!(wit.collection_units.len(), 24);
        assert_eq!(wit.readback.as_ref().unwrap().isa_reads, 24);
        if let Some(t) = threads {
            let pw = wit.parallel.as_ref().expect("expected parallel witness");
            assert_eq!(pw.threads, t);
            assert_eq!(pw.dispatched_units, 24);
            assert_eq!(pw.skipped_cache_hits, 0);
            assert!(pw.peak_in_flight_units <= DEFAULT_MAX_IN_FLIGHT_UNITS);
            if t >= 2 {
                assert!(
                    pw.observed_max_concurrency >= 2,
                    "{tag}: expected observed_max_concurrency >= 2, got {}",
                    pw.observed_max_concurrency
                );
            }
        } else {
            assert!(wit.parallel.is_none());
        }
    }

    // 3. V-01 + PLAN-1486 fn_cache: N=4 cold fill -> N=4 warm forbid_emit (0 dispatched, 24 skipped).
    let cache_dir = tmp.path().join("par-fn-cache");
    let cfg_fill = make_cfg(
        Some(4),
        Some(FnCacheConfig {
            cache_dir: cache_dir.to_string_lossy().into_owned(),
            max_bytes: DEFAULT_FN_CACHE_MAX_BYTES,
            forbid_emit: false,
        }),
        None,
    );
    let cp_f = tmp.path().join("par-fill.cfg.json");
    let wp_f = tmp.path().join("par-fill.wit.json");
    let ch_f = cfg_fill.write_noclobber(&cp_f).unwrap();
    let (rf, pf, wf) = cli.run_experiment(&req, &abc, &cp_f, ch_f, &wp_f).unwrap();
    assert_eq!(rf, def_resp);
    assert_eq!(pf, def_pay);
    assert_eq!(wf.parallel.as_ref().unwrap().dispatched_units, 24);
    assert_eq!(wf.parallel.as_ref().unwrap().skipped_cache_hits, 0);

    let cfg_warm = make_cfg(
        Some(4),
        Some(FnCacheConfig {
            cache_dir: cache_dir.to_string_lossy().into_owned(),
            max_bytes: DEFAULT_FN_CACHE_MAX_BYTES,
            forbid_emit: true,
        }),
        None,
    );
    let cp_w = tmp.path().join("par-warm.cfg.json");
    let wp_w = tmp.path().join("par-warm.wit.json");
    let ch_w = cfg_warm.write_noclobber(&cp_w).unwrap();
    let (rw, pw_bytes, ww) = cli.run_experiment(&req, &abc, &cp_w, ch_w, &wp_w).unwrap();
    assert_eq!(rw, def_resp);
    assert_eq!(pw_bytes, def_pay);
    assert_eq!(ww.parallel.as_ref().unwrap().dispatched_units, 0);
    assert_eq!(ww.parallel.as_ref().unwrap().skipped_cache_hits, 24);
    assert_eq!(ww.readback.as_ref().unwrap().isa_reads, 0);

    // 4. V-03: Fault injection at unit index 5 under N=4 fails closed with exact index=5,
    //    empty payload, zero partial artifacts, and next valid request recovers cleanly.
    let cfg_fault = make_cfg(
        Some(4),
        None,
        Some(FaultInject {
            unit_index: 5,
            kind: FaultKind::OptLevel,
        }),
    );
    let cp_flt = tmp.path().join("par-fault.cfg.json");
    let wp_flt = tmp.path().join("par-fault.wit.json");
    let ch_flt = cfg_fault.write_noclobber(&cp_flt).unwrap();
    let (r_flt, p_flt, w_flt) = cli
        .run_experiment(&req, &abc, &cp_flt, ch_flt, &wp_flt)
        .unwrap();
    assert!(p_flt.is_empty());
    assert!(matches!(
        r_flt.outcome,
        Outcome::Failure { ref error }
            if error.code == "mn.admit.isa" && error.message.contains("index=5")
    ));
    assert_eq!(w_flt.status, "failure");
    assert!(w_flt.collection_units.is_empty());

    // 5. V-03: External cancellation and short deadline on an active N=4 parallel worker
    //    must reap the process tree, leave zero ok witness, and allow clean fresh retry.
    {
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::Arc;

        let mut big_mir = collections_fixture_two_units();
        let tpl = big_mir.funcs[0].clone();
        for idx in 0..80 {
            let mut f = tpl.clone();
            f.name = format!("par_cancel_helper_{idx}");
            big_mir.funcs.push(f);
        }
        let big_abc = ace_av_core::encode_abc(&big_mir).unwrap().to_flat();
        let mut big_req = request(Mode::NativeHostedCollections, &big_mir, 212);
        big_req.options.remaining_ms = 10_000;

        let cfg_p4 = make_cfg(Some(4), None, None);
        let cp_c = tmp.path().join("par-cancel.cfg.json");
        let wp_c = tmp.path().join("par-cancel.wit.json");
        let ch_c = cfg_p4.write_noclobber(&cp_c).unwrap();
        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_bg = Arc::clone(&cancel);
        let trigger = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(25));
            cancel_bg.store(true, Ordering::SeqCst);
        });
        let cancel_err = cli
            .run_experiment_cancellable(&big_req, &big_abc, &cp_c, ch_c, &wp_c, &cancel)
            .unwrap_err();
        trigger.join().unwrap();
        assert_eq!(cancel_err.kind, ace_aac_bridge::FailureKind::Cancelled);
        assert_eq!(cancel_err.code, "bridge.cancelled");
        assert!(
            !wp_c.exists(),
            "cancelled parallel worker must not leave an ok witness"
        );

        // Short wall deadline on active N=4 worker -> Resource / bridge.deadline + tree reaped.
        let mut dl_req = big_req.clone();
        dl_req.id = [213; 16];
        dl_req.options.remaining_ms = 15;
        let wp_dl = tmp.path().join("par-deadline.wit.json");
        let dl_err = cli
            .run_experiment(&dl_req, &big_abc, &cp_c, ch_c, &wp_dl)
            .unwrap_err();
        assert_eq!(dl_err.kind, ace_aac_bridge::FailureKind::Resource);
        assert_eq!(dl_err.code, "bridge.deadline");
        assert!(
            !wp_dl.exists(),
            "deadline-reaped parallel worker must not leave an ok witness"
        );

        // Fresh retry with N=4 succeeds byte-identically to default serial!
        let wp_ok = tmp.path().join("par-after-cancel.wit.json");
        let (r_ok, p_ok, w_ok) = cli.run_experiment(&req, &abc, &cp_c, ch_c, &wp_ok).unwrap();
        assert_eq!(r_ok, def_resp);
        assert_eq!(p_ok, def_pay);
        assert_eq!(w_ok.status, "ok");
    }

    // Subsequent default serial request succeeds byte-identically.
    let (after_resp, after_pay) = cli.run(&req, &abc).unwrap();
    assert_eq!(after_resp, def_resp);
    assert_eq!(after_pay, def_pay);

    eprintln!(
        "spark_parallel_emission_v01_v02_v03_parity_cache_fault_cancel {:?}",
        started.elapsed()
    );
}
