//! Explicit integration lane. Prepare the two libraries and consumers with
//! prepare_1405 before running. No test invokes a compiler or linker.
#![cfg(all(
    target_os = "linux",
    target_env = "gnu",
    any(target_arch = "aarch64", target_arch = "x86_64")
))]
#[path = "plan1405/inputs.rs"]
mod inputs;

use ace_av::foreign_source::{
    compile_foreign_program, execute_foreign_program, load_provider, ForeignSpec,
};
use ace_av_core::{
    av::CancelFlag,
    contract::{ExecOutcome, Value},
    foreign_exec::{DynamicArg as A, ForeignDispatch as D, ForeignExecError},
};
use ace_foreign_contract::{plan::ProviderAbi, PortEvent, PortValue};
use std::{fs, path::PathBuf, process::Command};

fn root() -> PathBuf {
    let root = PathBuf::from(
        std::env::var_os("AV_CALLBACK_FIXTURES")
            .expect("run prepare_1405 and set AV_CALLBACK_FIXTURES"),
    )
    .canonicalize()
    .unwrap();
    let meta: serde_json::Value =
        serde_json::from_slice(&fs::read(root.join("fixture.json")).unwrap()).unwrap();
    assert_eq!(
        meta["source"],
        inputs::identity(),
        "stale callback fixtures"
    );
    assert_eq!(meta["target"], ProviderAbi::current().unwrap().target());
    let files = meta["files"].as_object().unwrap();
    for key in [
        "./libcb_c.so",
        "out/libcb_r.so",
        "./from_rust",
        "out/from_c",
        "./cb_c.descriptor.json",
        "./cb_r.descriptor.json",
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
        provider: if kind == "c" { "cb_c" } else { "cb_r" }.into(),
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
            format!("{label} 3")
        );
    }
}

#[test]
fn checked_callbacks_and_close() {
    let _lock = SERIAL.lock().unwrap();
    for (kind, import) in [("c", "use.c cb_c"), ("rust", "use.rs cb_r")] {
        let (admitted, mut table) = load_provider(&spec(kind)).unwrap();
        let src = format!(
            r#"{import}
fn main() int {{
    let a = combine((x f64, y f64) => x * 2.0.to(f64) + y, 1.25.to(f64), 4.0.to(f64))
    if a != 6.5.to(f64) {{ return -1 }}
    let factor = 3
    let w = install((x int) => x * factor, 21)
    if w != 63 {{ return -2 }}
    return twice(18, 2.5.to(f64))
}}
"#
        );
        let caps = [
            "foreign.scalar".into(),
            "foreign.resource".into(),
            "foreign.storable-callback".into(),
            "foreign.async".into(),
        ];
        let compile = |text: &str, caps: &[String]| {
            compile_foreign_program(text, "main.at", "d_main", caps, &admitted)
        };
        for missing in [2, 3] {
            let mut denied = caps.to_vec();
            denied.remove(missing);
            let e = compile(&src, &denied).err().expect("missing capability");
            assert!(e.to_string().contains(&caps[missing]), "{e}");
        }
        assert!(compile(
            &src.replace("(x int) => x * factor", "(x int, y int) => x + y"),
            &caps
        )
        .is_err());
        assert_eq!(table.callee_count(), 0);
        assert!(!table.has_active_callbacks());
        if kind == "c" {
            let sync = compile(
                "use.c cb_c\nfn main() int { return sync_worker((x int) => x + 1, 7) }",
                &caps,
            )
            .unwrap();
            let (out, _) = execute_foreign_program(
                &sync,
                &caps,
                &CancelFlag::new(false),
                &mut Default::default(),
                &mut table,
            )
            .unwrap();
            assert!(
                matches!(
                    out,
                    ExecOutcome::Success {
                        value: Value::I32(i32::MIN),
                        ..
                    }
                ),
                "{out:?}"
            );
            assert_eq!(
                table.callback_last_rejection().unwrap().0,
                "foreign.callback-cross-thread"
            );
            assert!(!table.has_active_callbacks());
        }
        let prog = compile(&src, &caps).unwrap();
        let run = |t: &mut _| {
            let (out, _) = execute_foreign_program(
                &prog,
                &caps,
                &CancelFlag::new(false),
                &mut Default::default(),
                t,
            )
            .unwrap();
            assert!(
                matches!(
                    out,
                    ExecOutcome::Success {
                        value: Value::I32(45),
                        ..
                    }
                ),
                "{kind} {out:?}"
            );
        };
        run(&mut table);
        assert!(table.has_active_callbacks());
        let a = table.last_callback_lease().unwrap();
        let cached = admitted
            .source_declarations_ref()
            .iter()
            .find(|d| d.name == "cached")
            .unwrap();
        let call = |t: &mut ace_av_core::foreign_exec::ForeignStubTable| {
            t.dispatch_dynamic(cached, &[A::I32(9)], &CancelFlag::new(false))
                .unwrap()
        };
        assert_eq!(call(&mut table), D::PureI32(27));
        assert!(table.revoke_callback_lease(a));
        assert_eq!(call(&mut table), D::PureI32(i32::MIN));
        run(&mut table);
        assert!(!table.revoke_callback_lease(a));
        assert_eq!(call(&mut table), D::PureI32(27));
        drop(table);
        let (file, symbol) = if kind == "c" {
            ("libcb_c.so", "cached")
        } else {
            ("out/libcb_r.so", "r_cached")
        };
        let after: unsafe extern "C" fn(i32) -> i32 =
            unsafe { std::mem::transmute(resident(file, symbol)) };
        assert_eq!(unsafe { after(9) }, i32::MIN);
    }
}

// Acquire no new image. Release the probe's reference before invoking a
// retained pointer. Only the production background lease keeps it alive.
fn resident(file: &str, name: &str) -> *mut libc::c_void {
    let path = std::ffi::CString::new(root().join(file).as_os_str().as_encoded_bytes()).unwrap();
    let name = std::ffi::CString::new(name).unwrap();
    unsafe {
        let h = libc::dlopen(path.as_ptr(), libc::RTLD_NOLOAD | libc::RTLD_NOW);
        assert!(!h.is_null(), "premature unload: {file}");
        let p = libc::dlsym(h, name.as_ptr());
        assert!(!p.is_null());
        assert_eq!(libc::dlclose(h), 0);
        p
    }
}

use std::{
    sync::{atomic::Ordering, Arc, Mutex},
    thread,
    time::{Duration, Instant},
};
static SERIAL: Mutex<()> = Mutex::new(());

#[test]
fn async_terminals() {
    use PortEvent::*;
    let _lock = SERIAL.lock().unwrap();
    let (a, mut t) = load_provider(&spec("c")).unwrap();
    let decl = a
        .source_declarations_ref()
        .iter()
        .find(|d| d.name == "delayed")
        .unwrap();
    let ports = t.completion_ports();
    ports.enable_observation();
    let flag = CancelFlag::new(false);
    let call = |mode, x| [A::I32(mode), A::I32(x)];
    for (mode, want) in [
        (0, D::Fallible(-7, 0)),
        (1, D::Fallible(-7, 0)),
        (3, D::Fallible(0, 44)),
    ] {
        assert_eq!(
            t.dispatch_dynamic(decl, &call(mode, 22), &flag).unwrap(),
            want
        );
        let e = ports.take_events();
        assert_eq!(
            e.iter().filter(|v| matches!(v, Released { .. })).count(),
            1,
            "{e:?}"
        );
        assert_eq!(
            e.iter().filter(|v| matches!(v, Published { .. })).count(),
            usize::from(mode != 0),
            "{e:?}"
        );
    }
    let ready: unsafe extern "C" fn() -> i32 =
        unsafe { std::mem::transmute(resident("libcb_c.so", "is_ready")) };
    let start = Instant::now();
    let r = t.dispatch_dynamic_with_muts_bounded(
        decl,
        &call(2, 11),
        &flag,
        start,
        Duration::from_millis(15),
    );
    assert!(matches!(r, Err(ForeignExecError::Wall)), "{r:?}");
    assert!(start.elapsed() >= Duration::from_millis(15));
    assert_eq!(unsafe { ready() }, 1);
    let events = ports.take_events();
    assert!(
        matches!(&events[..],[Registered{port:a,..},Cancelled{port:b},Released{port:c}] if a==b && b==c),
        "{events:?}"
    );
    let wait_ready = move || {
        let start = Instant::now();
        while unsafe { ready() } == 0 {
            assert!(start.elapsed() < Duration::from_secs(2));
            thread::yield_now();
        }
    };
    assert_eq!(
        t.dispatch_dynamic(decl, &call(4, 22), &flag).unwrap(),
        D::Fallible(0, 44)
    );
    let e = ports.take_events();
    assert!(
        matches!(
            &e[..],
            [
                Registered { port:b,.. },
                LateDropped {
                    value: PortValue::I32(999),
                    port:a
                },
                Published {
                    value: PortValue::I32(44),
                    port:c
                },
                Released { port:d }
            ] if a != b && b == c && c == d
        ),
        "{e:?}"
    );
    thread::scope(|s| {
        s.spawn(|| {
            wait_ready();
            flag.store(true, Ordering::Release);
        });
        let r = t.dispatch_dynamic_with_muts_bounded(
            decl,
            &call(2, 11),
            &flag,
            Instant::now(),
            Duration::from_secs(3),
        );
        assert!(matches!(r, Err(ForeignExecError::Cancelled)), "{r:?}");
    });
    let weak = Arc::downgrade(&ports);
    drop(t);
    drop(ports);
    assert!(
        weak.upgrade().is_some(),
        "registration must retain the cancellation byte"
    );
    let late: unsafe extern "C" fn() -> i32 =
        unsafe { std::mem::transmute(resident("libcb_c.so", "release_job")) };
    assert_eq!(thread::spawn(move || unsafe { late() }).join().unwrap(), 1);
    assert!(
        weak.upgrade().is_none(),
        "late completion must retire the last owner"
    );
}

#[test]
fn rust_async_result_and_rejection() {
    let (a, mut t) = load_provider(&spec("rust")).unwrap();
    let d = a
        .source_declarations_ref()
        .iter()
        .find(|d| d.name == "checked")
        .unwrap();
    for (n, want) in [(22, D::Fallible(0, 44)), (-1, D::Fallible(-7, 0))] {
        assert_eq!(
            t.dispatch_dynamic(d, &[A::I32(n)], &CancelFlag::new(false))
                .unwrap(),
            want
        );
    }
    let bad = inputs::RUST
        .replace("TARGET", ProviderAbi::current().unwrap().target())
        .replace(
            "twice(x: i32, factor: f64) -> i32",
            "twice(x: i32, factor: f64) -> f64",
        )
        .replace("r.twice form=pure ret=i32", "r.twice form=pure ret=f64");
    assert_eq!(
        auto_bindgen::rust_import::import(&bad).unwrap_err().code,
        "rust-import.async"
    );
}

// Drive the production port exports through the actual provider ABI. This
// consumer needs pthreads and deliberately makes no direct AC linkage claim.
const INVALID: i32 = -23;
#[path = "../../collections-runtime/src/async_port.rs"]
mod async_port;

#[test]
fn c_submission_to_posix_port() {
    use async_port::*;
    let _lock = SERIAL.lock().unwrap();
    let (_admitted, _table) = load_provider(&spec("c")).unwrap();
    type Done = unsafe extern "C" fn(u64, i32, i64);
    type Submit = unsafe extern "C" fn(i32, i32, Done, u64, *const u8) -> i32;
    let submit: Submit = unsafe { std::mem::transmute(resident("libcb_c.so", "delayed")) };
    let release: unsafe extern "C" fn() -> i32 =
        unsafe { std::mem::transmute(resident("libcb_c.so", "release_job")) };
    unsafe {
        let done: Done = std::mem::transmute(ace_async_port_done_fn());
        let late = ace_async_port_late_dropped_count();
        let open = || {
            let id = ace_async_port_open();
            assert_ne!(id, 0);
            assert_eq!(
                submit(2, 11, done, id, ace_async_port_cancel_flag_ptr(id)),
                0
            );
            id
        };
        let (mut status, mut value) = (-1, -1);
        let a = open();
        let worker = thread::spawn(move || release());
        assert_eq!(ace_async_port_wait(a, 2000, &mut status, &mut value), 0);
        assert_eq!(worker.join().unwrap(), 0);
        assert_eq!((status, value), (0, 999));
        let b = open();
        assert_eq!(
            ace_async_port_wait(b, 0, &mut status, &mut value),
            -2147483641
        );
        assert_eq!(ace_async_port_free_count(), 255);
        assert_eq!(thread::spawn(move || release()).join().unwrap(), 1);
        assert_eq!(ace_async_port_free_count(), 256);
        assert_eq!(ace_async_port_late_dropped_count(), late + 3);
    }
}

// Check the real static producer on Spark without executing an x64 binary.
#[test]
fn sysv_async_object() {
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
            "cb_c",
            &entries,
            &c::parse_declarations(&decls),
            "cb-c/1",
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
    let src = "use.c cb_c\nfn main() int { return twice(18, 2.5.to(f64)) }";
    let compile = |env| {
        let mut session = ace_source_query::SourceQuerySession::new("cb", "main");
        let (_, units) = ace_native::foreign_lower::compile_source_units(
            src,
            "main.at",
            &[
                "foreign.scalar".into(),
                "foreign.resource".into(),
                "foreign.async".into(),
                "foreign.storable-callback".into(),
            ],
            env,
            &mut session,
        )
        .unwrap();
        assert!(!units.is_empty());
        units
    };
    let units = compile(&admitted);
    let arm_units = compile(&arm);
    let wrong =
        ace_native::emit::emit_language_foreign_unit_elf_with(&arm_units[0], Some(&arm), false);
    assert!(
        matches!(
            &wrong,
            Err(ace_native::MnError::Unsupported("foreign.target", _))
        ),
        "wrong-target emission: {:?}",
        wrong.map(|obj| obj.bytes.len())
    );
    let mut bytes = Vec::new();
    for unit in units {
        let obj =
            ace_native::emit::emit_language_foreign_unit_elf_with(&unit, Some(&admitted), false)
                .unwrap();
        assert_eq!(&obj.bytes[..4], b"\x7fELF");
        assert_eq!(&obj.bytes[18..20], &62u16.to_le_bytes());
        bytes.extend(obj.bytes);
    }
    for name in [
        "twice",
        "ace_async_port_open",
        "ace_async_port_done_fn",
        "ace_async_port_cancel_flag_ptr",
        "ace_async_port_abort_submit",
        "ace_async_port_wait",
    ] {
        assert!(
            bytes.split(|b| *b == 0).any(|s| s == name.as_bytes()),
            "{name}"
        );
    }
}

#[test]
fn p1480_v01_av_cancel_scope_bounded_wait_and_inflight_cancel() {
    let _lock = SERIAL.lock().unwrap();
    let (admitted, mut table) = load_provider(&spec("c")).unwrap();
    let caps = [
        "foreign.scalar".into(),
        "foreign.resource".into(),
        "foreign.storable-callback".into(),
        "foreign.async".into(),
    ];
    let compile = |src: &str| compile_foreign_program(src, "main.at", "d_main", &caps, &admitted);

    // 1. Unlimited, DEADLINE_NONE, huge deadline (never negative), and sibling isolation -> 45
    let ok_src = r#"use.c cb_c
fn main() int {
    let a = twice(18, 2.5.to(f64))
    if a != 45 { return -1 }
    var tree = scope_tree_new()
    let root = scope_root(tree, 999999999, 2)
    if deadline_remaining_ms(999999999, 2, 0, 0) != 2000000000 { return -2 }
    let sib_a = scope_child(tree, root, 5000, 0)
    let sib_b = scope_child(tree, root, 5000, 0)
    let _ca = scope_cancel(tree, sib_a, -77)
    let hr = scope_enter_async(tree, root, 0, 0, 0)
    let hb = scope_enter_async(tree, sib_b, 0, 0, hr)
    let b = twice(18, 2.5.to(f64))
    let _eb = async_scope_exit(hb)
    let _er = async_scope_exit(hr)
    return b
}
"#;
    let prog_ok = compile(ok_src).unwrap();
    let (out, _) = execute_foreign_program(
        &prog_ok,
        &caps,
        &CancelFlag::new(false),
        &mut Default::default(),
        &mut table,
    )
    .unwrap();
    assert!(
        matches!(
            out,
            ExecOutcome::Success {
                value: Value::I32(45),
                ..
            }
        ),
        "{out:?}"
    );
    assert_eq!(table.callee_count(), 2);
    assert_eq!(table.async_scopes().live_scope_count(), 0);

    // 2. Pre-submit cancelled (-18) and zero deadline (-11) -> 0 additional external calls!
    let pre_can_src = r#"use.c cb_c
fn main() int {
    var tree = scope_tree_new()
    let sc = scope_root(tree, 5000, 0)
    let _c = scope_cancel(tree, sc, CANCEL_ERR_CANCELLED())
    let h = scope_enter_async(tree, sc, 0, 0, 0)
    let v = twice(18, 2.5.to(f64))
    let _x = async_scope_exit(h)
    return v
}
"#;
    let calls_before = table.callee_count();
    let prog_pre_can = compile(pre_can_src).unwrap();
    let (out_can, _) = execute_foreign_program(
        &prog_pre_can,
        &caps,
        &CancelFlag::new(false),
        &mut Default::default(),
        &mut table,
    )
    .unwrap();
    assert!(matches!(out_can, ExecOutcome::Cancelled), "{out_can:?}");
    assert_eq!(table.callee_count(), calls_before);
    assert_eq!(table.async_scopes().last_status(), -18);
    table.async_scopes().close_all();

    let zero_dl_src = r#"use.c cb_c
fn main() int {
    var tree = scope_tree_new()
    let sc = scope_root(tree, 0, 0)
    let h = scope_enter_async(tree, sc, 0, 0, 0)
    let v = twice(18, 2.5.to(f64))
    let _x = async_scope_exit(h)
    return v
}
"#;
    let prog_zero = compile(zero_dl_src).unwrap();
    let (out_zero, _) = execute_foreign_program(
        &prog_zero,
        &caps,
        &CancelFlag::new(false),
        &mut Default::default(),
        &mut table,
    )
    .unwrap();
    assert!(
        matches!(
            out_zero,
            ExecOutcome::Resource {
                kind: ace_av_core::contract::ResourceKind::ExecutionWall,
                ..
            }
        ),
        "{out_zero:?}"
    );
    assert_eq!(table.callee_count(), calls_before);
    assert_eq!(table.async_scopes().last_status(), -11);
    table.async_scopes().close_all();

    // 3. Parent earlier deadline (15ms) beats child (5000ms) on real delayed(2, 0).
    let ready: unsafe extern "C" fn() -> i32 =
        unsafe { std::mem::transmute(resident("libcb_c.so", "is_ready")) };
    let release: unsafe extern "C" fn() -> i32 =
        unsafe { std::mem::transmute(resident("libcb_c.so", "release_job")) };
    let parent_dl_src = r#"use.c cb_c
fn main() int {
    var tree = scope_tree_new()
    let p = scope_root(tree, 15, 0)
    let c = scope_child(tree, p, 5000, 0)
    let hp = scope_enter_async(tree, p, 0, 0, 0)
    let hc = scope_enter_async(tree, c, 0, 0, hp)
    let v = delayed(2, 0)
    let _xc = async_scope_exit(hc)
    let _xp = async_scope_exit(hp)
    return v
}
"#;
    let prog_pdl = compile(parent_dl_src).unwrap();
    let t0 = Instant::now();
    let (out_pdl, _) = execute_foreign_program(
        &prog_pdl,
        &caps,
        &CancelFlag::new(false),
        &mut Default::default(),
        &mut table,
    )
    .unwrap();
    assert!(
        matches!(
            out_pdl,
            ExecOutcome::Resource {
                kind: ace_av_core::contract::ResourceKind::ExecutionWall,
                ..
            }
        ),
        "{out_pdl:?}"
    );
    assert!(t0.elapsed() >= Duration::from_millis(14));
    assert!(t0.elapsed() < Duration::from_secs(2));
    assert_eq!(table.async_scopes().last_status(), -11);
    assert_eq!(unsafe { ready() }, 1);
    assert_eq!(unsafe { release() }, 1);
    table.async_scopes().close_all();

    // 4. In-flight independent cancellation via shared AsyncScopeTable after observing accepted!
    let inflight_src = r#"use.c cb_c
fn main() int {
    var tree = scope_tree_new()
    let p = scope_root(tree, 5000, 0)
    let c = scope_child(tree, p, 5000, 0)
    let hp = scope_enter_async(tree, p, 0, 0, 0)
    let hc = scope_enter_async(tree, c, 0, 0, hp)
    let v = delayed(2, 0)
    let _xc = async_scope_exit(hc)
    let _xp = async_scope_exit(hp)
    return v
}
"#;
    let prog_inf = compile(inflight_src).unwrap();
    let scopes = table.async_scopes();
    let scopes_bg = scopes.clone();
    let canceller = thread::spawn(move || {
        let start = Instant::now();
        while unsafe { ready() } == 0 {
            assert!(start.elapsed() < Duration::from_secs(2));
            thread::yield_now();
        }
        let active_h = scopes_bg.active_handle();
        assert!(active_h > 0);
        assert_eq!(scopes_bg.cancel(active_h, -18), 0);
    });
    let ct0 = Instant::now();
    let (out_inf, _) = execute_foreign_program(
        &prog_inf,
        &caps,
        &CancelFlag::new(false),
        &mut Default::default(),
        &mut table,
    )
    .unwrap();
    canceller.join().unwrap();
    assert!(matches!(out_inf, ExecOutcome::Cancelled), "{out_inf:?}");
    assert!(ct0.elapsed() < Duration::from_secs(2));
    assert_eq!(scopes.last_status(), -18);
    assert_eq!(unsafe { release() }, 1);
    scopes.close_all();
    assert_eq!(scopes.live_scope_count(), 0);
}

#[test]
fn p1480_v02_callback_reentrancy_cross_session_ct_and_separate_accounting() {
    let _lock = SERIAL.lock().unwrap();
    let (admitted_c, mut table_a) = load_provider(&spec("c")).unwrap();
    let (_admitted_c2, mut table_b) = load_provider(&spec("c")).unwrap();
    assert!(table_a.has_pinned_code_image());
    assert!(ace_av::foreign_source::resident_background_image_count() >= 1);

    let full_caps = [
        "foreign.scalar".into(),
        "foreign.resource".into(),
        "foreign.storable-callback".into(),
        "foreign.async".into(),
    ];
    let src = r#"use.c cb_c
fn main() int {
    let factor = 3
    let w = install((x int) => x * factor, 21)
    if w != 63 { return -1 }
    let r = combine((a f64, b f64) => a * 2.0.to(f64) + b, 1.25.to(f64), 4.0.to(f64))
    if r != 6.5.to(f64) { return -2 }
    return w
}
"#;
    // Negative control 1: removing STORABLE_CALLBACK_CAP rejects at compile time -> 0 external calls.
    let no_storable = [
        "foreign.scalar".into(),
        "foreign.resource".into(),
        "foreign.async".into(),
    ];
    let err_no_cap = compile_foreign_program(src, "main.at", "d_main", &no_storable, &admitted_c)
        .err()
        .expect("missing storable callback cap must fail");
    assert!(
        err_no_cap.to_string().contains("foreign.storable-callback"),
        "{err_no_cap}"
    );
    assert_eq!(table_a.callee_count(), 0);

    // Positive: authorized cross-thread callback (63) + sync callback (6.5).
    let prog = compile_foreign_program(src, "main.at", "d_main", &full_caps, &admitted_c).unwrap();
    let (out, _) = execute_foreign_program(
        &prog,
        &full_caps,
        &CancelFlag::new(false),
        &mut Default::default(),
        &mut table_a,
    )
    .unwrap();
    assert!(
        matches!(
            out,
            ExecOutcome::Success {
                value: Value::I32(63),
                ..
            }
        ),
        "{out:?}"
    );
    let acct_a = table_a.callback_accounting();
    assert_eq!(acct_a.active_leases, 1);
    assert_eq!(acct_a.live_snapshots, 1);
    assert_eq!(acct_a.in_flight_calls, 0);
    let lease_a = table_a.last_callback_lease().unwrap();

    // Positive reentrancy through real `libcb_c.so`: `combine` invokes trampoline 1,
    // which re-enters `libcb_c.so`'s `cached(7)` (invoking the storable snapshot
    // callback on trampoline 2 -> 21) without holding `callback_bridge` registry lock!
    {
        use ace_av_core::callback_bridge::{
            register_lease, revoke_lease_for_session, BridgedArg, LiveAvHookGuard, Win64RawRet,
        };
        use ace_av_core::contract::ClosureRefV;
        use ace_foreign_contract::resource::{CallbackMode, CallbackSig, CallbackVal};

        type CachedFn = unsafe extern "C" fn(i32) -> i32;
        type BinaryFn = extern "C" fn(f64, f64) -> f64;
        type CombineFn = unsafe extern "C" fn(BinaryFn, f64, f64) -> f64;

        let c_cached: CachedFn = unsafe { std::mem::transmute(resident("libcb_c.so", "cached")) };
        let c_combine: CombineFn =
            unsafe { std::mem::transmute(resident("libcb_c.so", "combine")) };

        fn reentrant_c_hook(
            ctx: *mut (),
            _cref: ClosureRefV,
            sig: &CallbackSig,
            args: &[BridgedArg],
        ) -> Result<Win64RawRet, (String, String)> {
            if sig.mode == CallbackMode::Storable {
                return Err((
                    "foreign.callback-expired".into(),
                    "callback closure environment is no longer valid".into(),
                ));
            }
            let c_cached: CachedFn = unsafe { std::mem::transmute(ctx) };
            let [BridgedArg::F64(a), BridgedArg::F64(b)] = args else {
                return Err(("test".into(), "bad args".into()));
            };
            let nested = unsafe { c_cached(7) };
            let total = (nested as f64) + *a + *b;
            Ok(Win64RawRet {
                gp: 0,
                xmm: total.to_bits(),
            })
        }

        let reent_sig = CallbackSig {
            params: vec![CallbackVal::F64, CallbackVal::F64],
            ret: CallbackVal::F64,
            userdata_pos: None,
            mode: CallbackMode::Sync,
        };
        let reent_lease = register_lease(
            table_a.session_id(),
            table_a.generation(),
            reent_sig,
            ClosureRefV {
                func: 0,
                sig: 0,
                env: 0,
                gen: 1,
            },
            None,
        )
        .unwrap();
        let _hook = LiveAvHookGuard::push(c_cached as *mut (), reentrant_c_hook);
        let tramp: BinaryFn = unsafe { std::mem::transmute(reent_lease.fn_ptr) };
        let got = unsafe { c_combine(tramp, 1.5, 2.5) };
        assert!(
            (got - 25.0).abs() < 1e-9,
            "reentrant combine+cached got {got}"
        );
        assert!(revoke_lease_for_session(
            table_a.session_id(),
            reent_lease.token
        ));
        assert_eq!(table_a.callback_accounting().in_flight_calls, 0);
        assert_eq!(table_a.callback_accounting().active_leases, 1);
    }

    // Negative control 2: cross-session revoke blocked (table_b cannot revoke table_a's lease!).
    assert!(!table_b.revoke_callback_lease(lease_a));
    assert_eq!(table_a.callback_accounting().active_leases, 1);

    // Negative control 3: unauthorized CT execution (empty/CT-only capabilities) rejects before dispatch -> 0 calls!
    let ct_caps: Vec<String> = vec![];
    let ct_res = execute_foreign_program(
        &prog,
        &ct_caps,
        &CancelFlag::new(false),
        &mut Default::default(),
        &mut table_b,
    );
    assert!(ct_res.is_err(), "unauthorized CT execution must reject");
    assert_eq!(table_b.callee_count(), 0);
    assert_eq!(table_b.callback_accounting().active_leases, 0);

    // Negative control 4: switched/bumped generation session rejects before dispatch -> 0 calls!
    table_b.advance_generation();
    let gen_err = execute_foreign_program(
        &prog,
        &full_caps,
        &CancelFlag::new(false),
        &mut Default::default(),
        &mut table_b,
    )
    .err()
    .expect("switched generation must reject before dispatch");
    assert!(
        gen_err.to_string().contains("generation 2"),
        "expected switched generation rejection, got {gen_err}"
    );
    assert_eq!(table_b.callee_count(), 0);
    assert_eq!(table_b.callback_accounting().active_leases, 0);

    // Generation bump & close on table_a retires per-session leases cleanly while
    // resident background image remains accounted separately.
    let img_count_before_drop = ace_av::foreign_source::resident_background_image_count();
    table_a.advance_generation();
    assert_eq!(table_a.callback_accounting().active_leases, 0);
    assert_eq!(table_a.callback_accounting().live_snapshots, 0);
    drop(table_a);
    drop(table_b);
    assert_eq!(
        ace_av::foreign_source::resident_background_image_count(),
        img_count_before_drop
    );
}
