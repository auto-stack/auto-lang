#![cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]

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
    mir.consts.push(MirConst::Str(b"hi".to_vec().into_boxed_slice()));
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
                MirInstr::Const { dst: 0, value: c_hi },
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

