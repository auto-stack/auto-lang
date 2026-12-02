//! PLAN-1172 (AC-HOST B layer): the host service table of a state-root
//! module.
//!
//! A module that touches a host service binds a table per instance
//! (`acmod.host.bind.v1`); an immediate service crosses it in one call, a
//! suspendable one ends the attempt with `1` and replays from the entry
//! once the host has the result. The host here is a test table with a
//! journal, the same shape the AutoUI engine injects.
//!
//! Preparation (never inside a case): the text runtime
//! (`ACE_TEXT_RUNTIME_LIB`) and the in-process collections runtime
//! (`ACE_COLLECTIONS_RUNTIME_INPROCESS_LIB`, `collections-runtime-inprocess`).

#![cfg(windows)]

use std::collections::BTreeMap;
use std::sync::Mutex;

use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::packages::PackageModuleInput;
use ace_native::acmod_host::{HostArg, HostFrame, HostTable, SERVICES};
use ace_native::{acmod, acmod_host, acmod_load};

const IMMEDIATE: &str = r#"
node HostProbe {
    msg { Line, Twice }
    model { var n int = 0 }
    view { col { text "probe" } }
    on {
        .Line -> { .n = code_editor_cursor_line("ed") + 1 }
        .Twice -> { .n = code_editor_cursor_line("ed") + code_editor_cursor_col("ed") }
    }
}
"#;

const PLAIN: &str = r#"
node Plain {
    msg { Go }
    model { var n int = 0 }
    view { col { text "plain" } }
    on { .Go -> { .n = .n + 1 } }
}
"#;

const FETCH: &str = r#"
node FetchProbe {
    msg { Fetch, Post }
    model { var s str = "" }
    view { col { text "fetch" } }
    on {
        .Fetch -> { .s = Http.get("auto:back:/probe") }
        .Post -> { .s = Http.post("auto:back:/probe", "body") }
    }
}
"#;

/// One dispatch that changes list, storage and scalar state BEFORE its
/// pending call: a suspended attempt must leave all three untouched, and
/// the replay must apply each change exactly once.
const TX: &str = r#"
widget TxProbe {
    msg { Go, Peek, Reset }
    model {
        var rows []str = ["seed"]
        var n int = 0
        var saved str = ""
        var note str = ""
    }
    view { col { text "tx" } }
    on {
        .Go -> {
            .rows.push("x")
            storage.set("tx", "v")
            .n = .n + 1
            .saved = Http.get("auto:back:/tx")
        }
        .Peek -> { .note = storage.get("tx") }
        .Reset -> { .rows = ["seed"] }
    }
}
"#;

/// Two root cells naming one list (review r2 R-15c): after `.b = .a`, `b`
/// holds a borrowed handle to `a`'s node.
const ALIAS: &str = r#"
widget AliasProbe {
    msg { Alias, Go }
    model {
        var a []str = ["p", "q"]
        var b []str = ["r"]
        var s str = ""
    }
    view { col { text "alias" } }
    on {
        .Alias -> { .b = .a }
        .Go -> {
            .a.push("x")
            .s = Http.get("auto:back:/alias")
        }
    }
}
"#;

/// An in-place element replace before the pending call (review r2 R-15b).
const SET: &str = r#"
widget SetProbe {
    msg { Go }
    model {
        var rows []str = ["seed"]
        var s str = ""
    }
    view { col { text "set" } }
    on {
        .Go -> {
            .rows[0] = "new"
            .s = Http.get("auto:back:/set")
        }
    }
}
"#;

/// A list cell in a module that names no host service.
const PLAIN_LIST: &str = r#"
widget PlainList {
    msg { Go }
    model { var rows []int = [1, 2] }
    view { col { text "list" } }
    on { .Go -> { .rows = [3, 4] } }
}
"#;

/// A text leaf and a model initializer that reach a pending call: neither
/// has a replay path.
const LEAF_HTTP: &str = r#"
pub fn title() Str {
    return Http.get("auto:back:/title")
}

widget LeafProbe {
    msg { Go }
    model { var n int = 0 }
    view { col { text title() } }
    on { .Go -> { .n = 1 } }
}
"#;

const SEED_HTTP: &str = r#"
pub fn title() Str {
    return Http.get("auto:back:/title")
}

widget SeedProbe {
    msg { Go }
    model {
        var s str = title()
        var n int = 0
    }
    view { col { text "seed" } }
    on { .Go -> { .n = 1 } }
}
"#;

const INIT_HTTP: &str = r#"
node InitHttp {
    msg { Init, Go }
    model { var s str = "" }
    view { col { text "init" } }
    on {
        .Init -> { .s = Http.get("auto:back:/init") }
        .Go -> { .s = "go" }
    }
}
"#;

/// Two client shapes of the `back.api` family. `code` is a deferred (`~T`)
/// function the handler awaits — the callee answers an `int`, so its
/// suspension travels as the status word. `title` is a plain text-returning
/// helper (no status channel): its suspension travels through the root
/// flag, and the caller must not adopt the zero value.
const AWAIT: &str = r#"
pub fn code() ~int {
    let wire = Http.get("auto:back:/code")
    return wire.len()
}

pub fn title() Str {
    return Http.get("auto:back:/title")
}

widget AwaitProbe {
    msg { Load, Double, Plain }
    model {
        var n int = 0
        var s str = ""
    }
    view { col { text "await" } }
    on {
        .Load -> { .n = code().await }
        .Double -> { .n = code().await + code().await }
        .Plain -> { .s = title() }
    }
}
"#;

fn libs() -> Option<(String, String)> {
    let text = std::env::var("ACE_TEXT_RUNTIME_LIB").ok()?;
    let collections = std::env::var("ACE_COLLECTIONS_RUNTIME_INPROCESS_LIB").ok()?;
    Some((text, collections))
}

fn skip_if_unprepared() -> bool {
    if libs().is_none() {
        eprintln!("SKIP: ACE_TEXT_RUNTIME_LIB / ACE_COLLECTIONS_RUNTIME_INPROCESS_LIB are not set");
        return true;
    }
    false
}

fn caps() -> Vec<String> {
    vec![
        "ac.runtime.text.v1".to_string(),
        "json.value/1".to_string(),
        "http.client/1".to_string(),
        "widget.editor/1".to_string(),
        "widget.host/1".to_string(),
        // The page bridge the AutoUI host grants.
        "ac.source.page-only-type-bridge/1".to_string(),
        ace_core::source::packages::PACKAGES_CAPABILITY.to_string(),
    ]
}

/// The test host: what the table answered and what it holds.
#[derive(Default)]
struct Host {
    /// The dispatch the next entry call belongs to (the host sets it).
    dispatch: u64,
    /// Journals: (dispatch, sequence number) → the answer of that call.
    journal: BTreeMap<(u64, u64), i32>,
    /// Every call the table saw, in order: (service, seq, first text arg).
    calls: Vec<(u32, u32, String)>,
    /// Text results by sequence number.
    results: BTreeMap<(u64, u64), String>,
    lines: i32,
    cols: i32,
}

static HOST: Mutex<Option<Host>> = Mutex::new(None);
/// The host state above is process-global (the module's table callback reads
/// it, and a lane's drop clears it), so the cases must not overlap; under
/// plain `cargo test` they share one process, unlike nextest's per-test one.
static SERIAL: Mutex<()> = Mutex::new(());

thread_local! {
    // Result text must outlive the call that borrowed it.
    static HOST_RESULTS: std::cell::RefCell<Vec<String>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

unsafe extern "system" fn table_call(
    _ctx: i64,
    service: u32,
    seq: u32,
    frame: *mut HostFrame,
) -> i32 {
    let frame = &mut *frame;
    let text = |arg: &HostArg| -> String {
        if arg.kind == 1 && arg.b != 0 {
            String::from_utf8_lossy(std::slice::from_raw_parts(
                arg.a as *const u8,
                arg.b as usize,
            ))
            .into_owned()
        } else {
            String::new()
        }
    };
    let first = text(&frame.args[0]);
    let mut guard = HOST.lock().unwrap();
    let host = guard.as_mut().expect("host installed");
    host.calls.push((service, seq, first));
    // An immediate service answers from the host's own state.
    match SERVICES[service as usize].symbol {
        "auto.widget.editor.cursor-line.v1" => {
            frame.out.kind = 2;
            frame.out.a = host.lines as u64;
            return 0;
        }
        "auto.widget.editor.cursor-col.v1" => {
            frame.out.kind = 2;
            frame.out.a = host.cols as u64;
            return 0;
        }
        _ => {}
    }
    // A suspendable service: the first time it is pending, later attempts
    // read the journal.
    let key = (host.dispatch, u64::from(seq));
    match host.journal.get(&key) {
        Some(0) => {
            let result = host.results.get(&key).cloned().unwrap_or_default();
            frame.out.kind = 1;
            frame.out.a = result.as_ptr() as u64;
            frame.out.b = result.len() as u64;
            HOST_RESULTS.with(|r| r.borrow_mut().push(result));
            0
        }
        Some(code) => *code,
        None => {
            host.journal.insert(key, acmod_host::HOST_PENDING);
            acmod_host::HOST_PENDING
        }
    }
}

fn with_host<R>(f: impl FnOnce(&mut Host) -> R) -> R {
    f(HOST.lock().unwrap().as_mut().expect("host installed"))
}

struct Lane {
    product: acmod::AcmodProduct,
    receipt: acmod_load::Receipt,
    module: Option<acmod_load::LoadedModule>,
    root: Vec<u64>,
    table: Box<HostTable>,
    /// The message of the dispatch still in flight, if any: the next
    /// call of it is the replay.
    in_flight: Option<String>,
}

impl Lane {
    fn build(source: &str, stem: &str) -> Result<Self, String> {
        // The package lane, as the pages reach the root builder: a `node`
        // with a list cell flips the single-source lane to the `Auto`
        // profile, where the host primitives are not admitted.
        let units = vec![PackageModuleInput {
            package: "app".to_string(),
            version: "1.0.0".to_string(),
            id: "app".to_string(),
            source: source.to_string(),
            provider: None,
        }];
        Self::build_units(&units, stem)
    }

    fn build_units(units: &[PackageModuleInput], stem: &str) -> Result<Self, String> {
        let (text, collections) = libs().expect("prepared runtimes");
        let dir =
            std::env::temp_dir().join(format!("acmod-host-lane-{}-{stem}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let product = acmod::build_root_package(
            units,
            "app::app",
            LegacyWidgetAlias::Accept,
            &caps(),
            &dir,
            &[
                std::path::PathBuf::from(text),
                std::path::PathBuf::from(collections),
            ],
        )
        .map_err(|e| format!("{e:?}"))?;
        let receipt = acmod_load::parse_receipt(&product.receipt_json)
            .map_err(|e| format!("receipt {stem}: {e:?}"))?;
        let module = acmod_load::LoadedModule::load(&product.module_path, &receipt)
            .map_err(|e| format!("load {stem}: {e:?}"))?;
        let state = receipt.state.as_ref().ok_or("state block")?;
        let root = vec![0u64; (state.size as usize).div_ceil(8)];
        *HOST.lock().unwrap() = Some(Host::default());
        Ok(Self {
            product,
            receipt,
            module: Some(module),
            root,
            table: Box::new(HostTable::new(
                acmod_host::LEGACY_SERVICE_COUNT,
                0,
                table_call,
            )),
            in_flight: None,
        })
    }

    fn built(source: &str, stem: &str) -> Self {
        Lane::build(source, stem).unwrap_or_else(|e| panic!("build {stem}: {e}"))
    }

    /// Safety: the export is only used while the module is loaded.
    unsafe fn symbol(&self, name: &str) -> *const () {
        self.module
            .as_ref()
            .expect("loaded")
            .symbol(name)
            .expect("export")
            .address()
    }

    fn call_symbol(&mut self, symbol: &str) -> i32 {
        let address = unsafe { self.symbol(symbol) };
        // Safety: a root-mode entry frame is `(state, payload…) -> i32`;
        // the probes here carry no payload.
        unsafe {
            let f: extern "C" fn(i64) -> i32 = std::mem::transmute(address);
            f(self.root.as_mut_ptr() as i64)
        }
    }

    fn entry(&self, msg: &str) -> String {
        self.product
            .entries
            .iter()
            .find(|e| e.msg.as_deref() == Some(msg))
            .unwrap_or_else(|| panic!("no {msg} entry"))
            .symbol
            .clone()
    }

    fn init(&mut self) -> i32 {
        let symbol = self
            .product
            .entries
            .iter()
            .find(|e| e.kind.as_str() == "init")
            .expect("init entry")
            .symbol
            .clone();
        self.call_symbol(&symbol)
    }

    /// Dispatch `msg` outside the journaled dispatch: the in-flight one
    /// and its journal are left alone.
    fn probe(&mut self, msg: &str) -> i32 {
        let symbol = self.entry(msg);
        self.call_symbol(&symbol)
    }

    /// Dispatch `msg`: a new dispatch, or the replay of the in-flight one.
    fn call(&mut self, msg: &str) -> i32 {
        if self.in_flight.as_deref() != Some(msg) {
            with_host(|h| h.dispatch += 1);
        }
        self.in_flight = None;
        let symbol = self.entry(msg);
        let status = self.call_symbol(&symbol);
        if status == acmod_host::SUSPENDED {
            self.in_flight = Some(msg.to_string());
        }
        status
    }

    /// Bind through the module's own export with the given table shape.
    fn bind_with(&mut self, table: &HostTable) -> i32 {
        let address = unsafe { self.symbol(acmod_host::BIND_SYMBOL) };
        unsafe {
            let f: extern "C" fn(i64, i64) -> i32 = std::mem::transmute(address);
            f(
                self.root.as_mut_ptr() as i64,
                table as *const HostTable as i64,
            )
        }
    }

    fn bind(&mut self) -> i32 {
        // Safety: the table lives as long as the lane.
        let table = &*self.table as *const HostTable;
        self.bind_with(unsafe { &*table })
    }

    fn cell(&self, name: &str) -> usize {
        self.product
            .cells
            .iter()
            .position(|c| c.name == name)
            .unwrap_or_else(|| panic!("no cell {name}"))
    }

    /// The field frame `(state, out, cap, status) -> i32` of one cell.
    fn field(&mut self, name: &str, out: *mut u8, cap: i32, status: &mut i32) -> i32 {
        let address = unsafe { self.symbol(&self.receipt.cell_symbols[self.cell(name)]) };
        unsafe {
            let f: extern "C" fn(i64, i64, i32, i64) -> i32 = std::mem::transmute(address);
            f(
                self.root.as_mut_ptr() as i64,
                out as i64,
                cap,
                status as *mut i32 as i64,
            )
        }
    }

    fn read_int(&mut self, name: &str) -> i64 {
        let mut status = 0;
        let mut out = 0u64;
        let written = self.field(name, &mut out as *mut u64 as *mut u8, 8, &mut status);
        assert_eq!(status, 0, "{name} status");
        assert_eq!(written, 4, "{name} width");
        out as u32 as i64
    }

    fn read_str(&mut self, name: &str) -> String {
        let mut status = 0;
        let needed = self.field(name, std::ptr::null_mut(), 0, &mut status);
        assert_eq!(status, 0, "{name} status");
        let len = (-needed).max(0) as usize;
        let mut buf = vec![0u8; len];
        if len > 0 {
            let written = self.field(name, buf.as_mut_ptr(), len as i32, &mut status);
            assert_eq!(written, len as i32, "{name} text");
        }
        String::from_utf8(buf).expect("utf8")
    }

    /// One `str` element of a list cell, through its element frame
    /// `(state, index, out, cap, status) -> i32`.
    fn elem(&mut self, name: &str, index: i32) -> String {
        let ordinal = self.product.cells[self.cell(name)].ordinal as u32;
        let address = unsafe { self.symbol(&ace_native::acmod_state::list_elem_symbol(ordinal)) };
        let mut status = 0;
        // Safety: the element frame of a `str` element copies its text.
        unsafe {
            let f: extern "C" fn(i64, i32, i64, i32, i64) -> i32 = std::mem::transmute(address);
            let needed = f(
                self.root.as_mut_ptr() as i64,
                index,
                0,
                0,
                &mut status as *mut i32 as i64,
            );
            assert_eq!(status, 0, "{name}[{index}] status");
            let len = (-needed).max(0) as usize;
            let mut buf = vec![0u8; len];
            if len > 0 {
                let written = f(
                    self.root.as_mut_ptr() as i64,
                    index,
                    buf.as_mut_ptr() as i64,
                    len as i32,
                    &mut status as *mut i32 as i64,
                );
                assert_eq!(written, len as i32, "{name}[{index}] text");
            }
            String::from_utf8(buf).expect("utf8")
        }
    }

    /// A list cell's field frame writes its element count as an `i32`.
    fn list_len(&mut self, name: &str) -> i32 {
        self.read_int(name) as i32
    }
}

impl Drop for Lane {
    fn drop(&mut self) {
        drop(self.module.take());
        *HOST.lock().unwrap() = None;
        if let Some(dir) = self.product.module_path.parent() {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

/// A module with a host service declares it in its receipt, refuses every
/// call while unbound, and answers an immediate service through the bound
/// table (V-01 positive and unbound control).
#[test]
fn an_immediate_service_crosses_the_bound_table() {
    if skip_if_unprepared() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut lane = Lane::built(IMMEDIATE, "immediate");
    let host = lane.receipt.host.as_ref().expect("host binding");
    assert_eq!(host.bind_entry, acmod_host::BIND_SYMBOL);
    assert_eq!(host.table_abi, "ac.host.table/1");
    assert_eq!(host.suspend_status, 1);
    let symbols: Vec<&str> = host.services.iter().map(|s| s.symbol.as_str()).collect();
    assert_eq!(
        symbols,
        [
            "auto.widget.editor.cursor-line.v1",
            "auto.widget.editor.cursor-col.v1"
        ]
    );
    assert!(host.services.iter().all(|s| !s.suspend));
    assert_eq!(lane.init(), 0, "init");
    assert_eq!(lane.call("Line"), acmod_host::ST_UNBOUND, "unbound");
    assert_eq!(lane.read_int("n"), 0, "no state change while unbound");
    assert!(
        with_host(|h| h.calls.is_empty()),
        "no host effect while unbound"
    );
    with_host(|h| h.lines = 41);
    assert_eq!(lane.bind(), 0, "bind");
    assert_eq!(lane.call("Line"), 0);
    assert_eq!(lane.read_int("n"), 42);
    with_host(|h| {
        h.lines = 7;
        h.cols = 3;
    });
    assert_eq!(lane.call("Twice"), 0);
    assert_eq!(lane.read_int("n"), 10);
    // Every call takes the next sequence number of its own attempt.
    let line = acmod_host::service_id("auto.widget.editor.cursor-line.v1").unwrap();
    let col = acmod_host::service_id("auto.widget.editor.cursor-col.v1").unwrap();
    assert_eq!(
        with_host(|h| h.calls.clone()),
        vec![
            (line, 1, "ed".to_string()),
            (line, 1, "ed".to_string()),
            (col, 2, "ed".to_string()),
        ]
    );
}

/// The bind export checks the table's shape and binds once per instance.
#[test]
fn bind_refuses_a_foreign_table_and_a_second_binding() {
    if skip_if_unprepared() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut lane = Lane::built(IMMEDIATE, "bind_shape");
    assert_eq!(lane.init(), 0);
    let mut wrong_abi = HostTable::new(acmod_host::LEGACY_SERVICE_COUNT, 0, table_call);
    wrong_abi.abi = 2;
    assert_eq!(lane.bind_with(&wrong_abi), acmod_host::ST_FRAME);
    let mut short = HostTable::new(acmod_host::LEGACY_SERVICE_COUNT, 0, table_call);
    short.count = 3;
    assert_eq!(lane.bind_with(&short), acmod_host::ST_FRAME);
    let mut no_call = HostTable::new(acmod_host::LEGACY_SERVICE_COUNT, 0, table_call);
    no_call.call = None;
    assert_eq!(lane.bind_with(&no_call), acmod_host::ST_FRAME);
    assert_eq!(lane.call("Line"), acmod_host::ST_UNBOUND, "still unbound");
    assert_eq!(lane.bind(), 0);
    assert_eq!(lane.bind(), acmod_host::ST_ALREADY_BOUND);
    with_host(|h| h.lines = 5);
    assert_eq!(lane.call("Line"), 0, "the first binding stays in force");
    assert_eq!(lane.read_int("n"), 6);
}

/// A suspendable service ends the attempt with `1`; the host's result is
/// served on the replay and the state commits once.
#[test]
fn a_pending_call_suspends_the_attempt_and_the_replay_commits() {
    if skip_if_unprepared() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut lane = Lane::built(FETCH, "fetch");
    assert!(lane
        .receipt
        .host
        .as_ref()
        .unwrap()
        .services
        .iter()
        .all(|s| s.suspend));
    assert_eq!(lane.init(), 0);
    assert_eq!(lane.bind(), 0);
    let get = acmod_host::service_id("auto.http.get.v1").unwrap();
    let post = acmod_host::service_id("auto.http.post.v1").unwrap();
    assert_eq!(lane.call("Fetch"), acmod_host::SUSPENDED, "suspended");
    assert_eq!(lane.read_str("s"), "", "nothing adopted while pending");
    assert_eq!(
        with_host(|h| h.calls.clone()),
        vec![(get, 1, "auto:back:/probe".to_string())]
    );
    // The host settles the request; the replay reads the journal.
    with_host(|h| {
        h.journal.insert((1, 1), 0);
        h.results.insert((1, 1), "snapshot".to_string());
    });
    assert_eq!(lane.call("Fetch"), 0, "replay commits");
    assert_eq!(lane.read_str("s"), "snapshot");
    assert_eq!(
        with_host(|h| h.calls.len()),
        2,
        "the replay asked the journal"
    );
    // A fresh dispatch starts its own journal.
    assert_eq!(lane.call("Post"), acmod_host::SUSPENDED);
    assert_eq!(
        with_host(|h| h.calls.last().cloned()),
        Some((post, 1, "auto:back:/probe".to_string()))
    );
    // A settled failure reaches the handler as its named status.
    with_host(|h| {
        h.journal.insert((2, 1), acmod_host::ST_DENIED);
    });
    assert_eq!(lane.call("Post"), acmod_host::ST_DENIED);
    assert_eq!(
        lane.read_str("s"),
        "snapshot",
        "a failed attempt changes nothing"
    );
}

/// An `Init` message handler is an ordinary entry: it may suspend, and
/// the replay commits once (the pages load their data in `on Init`).
#[test]
fn an_init_message_handler_can_suspend_and_replay() {
    if skip_if_unprepared() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut lane = Lane::built(INIT_HTTP, "init_http");
    assert_eq!(lane.init(), 0, "root initializer");
    assert_eq!(lane.bind(), 0);
    assert_eq!(lane.call("Init"), acmod_host::SUSPENDED, "Init suspends");
    with_host(|h| {
        h.journal.insert((1, 1), 0);
        h.results.insert((1, 1), "boot".to_string());
    });
    assert_eq!(lane.call("Init"), 0, "the replay commits");
    assert_eq!(lane.read_str("s"), "boot");
    assert_eq!(lane.call("Go"), 0);
    assert_eq!(lane.read_str("s"), "go");
}

/// A suspended attempt leaves list, storage and scalar state untouched;
/// the replay applies each change exactly once.
#[test]
fn a_suspended_attempt_rolls_back_lists_storage_and_scalars() {
    if skip_if_unprepared() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut lane = Lane::built(TX, "tx");
    assert_eq!(lane.init(), 0);
    assert_eq!(lane.bind(), 0);
    assert_eq!(lane.call("Go"), acmod_host::SUSPENDED);
    assert_eq!(lane.list_len("rows"), 1, "the push was rolled back");
    assert_eq!(lane.read_int("n"), 0);
    assert_eq!(lane.read_str("saved"), "");
    // The storage write was staged with the attempt and dropped with it: a
    // separate dispatch reads the key as absent.
    assert_eq!(lane.probe("Peek"), 0, "Peek");
    assert_eq!(
        lane.read_str("note"),
        "",
        "storage.set was not applied by the suspended attempt"
    );
    with_host(|h| {
        h.journal.insert((1, 1), 0);
        h.results.insert((1, 1), "done".to_string());
    });
    assert_eq!(lane.call("Go"), 0, "replay commits");
    assert_eq!(lane.list_len("rows"), 2, "applied exactly once");
    assert_eq!(lane.read_int("n"), 1);
    assert_eq!(lane.read_str("saved"), "done");
    assert_eq!(lane.probe("Peek"), 0);
    assert_eq!(
        lane.read_str("note"),
        "v",
        "the replay applied the write once"
    );
}

/// PLAN-1178: a hidden per-dispatch queue (`__age_p_hidden_outbound`) and an
/// owned text cell beside a suspendable call. The attempt queues an outbound
/// entry and overwrites the text, then parks on HTTP: both must read back as
/// before the attempt, and the replay commits each exactly once.
const HIDDEN: &str = r#"
widget HiddenProbe {
    msg { Out(str), Go }
    model {
        var a str = "init"
        var saved str = ""
    }
    view { col { text "hidden" } }
    on {
        .Go -> {
            .a = "pending"
            .Out("queued")
            .saved = Http.get("auto:back:/hidden")
        }
    }
}
"#;

#[test]
fn a_suspended_attempt_restores_the_hidden_queue_and_text_then_commits_once() {
    if skip_if_unprepared() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut lane = Lane::built(HIDDEN, "hidden");
    assert_eq!(lane.init(), 0);
    assert_eq!(lane.bind(), 0);
    assert_eq!(lane.call("Go"), acmod_host::SUSPENDED);
    assert_eq!(
        lane.list_len("__age_p_hidden_outbound"),
        0,
        "the queued outbound entry was rolled back with the attempt"
    );
    assert_eq!(lane.read_str("a"), "init", "text restored");
    assert_eq!(lane.read_str("saved"), "", "nothing adopted while pending");
    with_host(|h| {
        h.journal.insert((1, 1), 0);
        h.results.insert((1, 1), "done".to_string());
    });
    assert_eq!(lane.call("Go"), 0, "replay commits");
    assert_eq!(lane.list_len("__age_p_hidden_outbound"), 2);
    assert_eq!(lane.elem("__age_p_hidden_outbound", 0), "Out");
    assert_eq!(lane.elem("__age_p_hidden_outbound", 1), "queued");
    assert_eq!(lane.read_str("a"), "pending");
    assert_eq!(lane.read_str("saved"), "done");
}

/// R-08 (review r1): a module with list cells but no host service declares
/// no host binding and replaces its list as before. (Which drop the
/// lowering picks is `lower::list_drop_symbol`, unit-tested; the runtime
/// is linked statically, so the symbol is not visible in the module bytes.
/// The byte-for-byte comparison against master is a one-off record in the
/// Plan.)
#[test]
fn a_module_with_lists_but_no_host_service_declares_no_binding() {
    if skip_if_unprepared() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut lane = Lane::built(PLAIN_LIST, "plain_list");
    assert!(lane.receipt.host.is_none());
    assert!(!lane.receipt.symbols().contains(acmod_host::BIND_SYMBOL));
    assert_eq!(lane.init(), 0);
    assert_eq!(lane.call("Go"), 0, "the list is replaced as before");
    assert_eq!(lane.list_len("rows"), 2);
}

/// R-05b (review r1): the entries without a replay path are refused when
/// they build, by name — never inside a handler.
#[test]
fn a_text_leaf_and_an_initializer_cannot_reach_a_pending_call() {
    if skip_if_unprepared() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let leaf = Lane::build(LEAF_HTTP, "leaf_http")
        .err()
        .expect("the leaf is refused");
    assert!(leaf.contains("ac.host.suspend-in-text-leaf"), "{leaf}");
    let seed = Lane::build(SEED_HTTP, "seed_http")
        .err()
        .expect("the initializer is refused");
    assert!(
        seed.contains("ac.host.suspend-in-init") || seed.contains("ac.host.suspend-in-seed"),
        "{seed}"
    );
}

/// A module without a host service keeps its exact receipt: no binding,
/// no bind export, no host effect.
#[test]
fn a_module_without_host_services_is_unchanged() {
    if skip_if_unprepared() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut lane = Lane::built(PLAIN, "plain");
    assert!(lane.receipt.host.is_none());
    assert!(!lane.receipt.symbols().contains(acmod_host::BIND_SYMBOL));
    assert_eq!(lane.init(), 0);
    assert_eq!(lane.call("Go"), 0);
    assert_eq!(lane.read_int("n"), 1);
    assert!(with_host(|h| h.calls.is_empty()));
}

/// An explicit `await` of a deferred client and a call into a text-returning
/// helper: both suspend through the callee, the caller adopts nothing, and
/// each replay commits.
#[test]
fn an_await_and_a_text_helper_suspend_through_the_callee() {
    if skip_if_unprepared() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut lane = Lane::built(AWAIT, "await");
    let services: Vec<&str> = lane
        .receipt
        .host
        .as_ref()
        .expect("host binding")
        .services
        .iter()
        .map(|s| s.symbol.as_str())
        .collect();
    assert_eq!(services, ["auto.http.get.v1"]);
    assert_eq!(lane.init(), 0);
    assert_eq!(lane.bind(), 0);
    let get = acmod_host::service_id("auto.http.get.v1").unwrap();

    // The awaited deferred client.
    assert_eq!(lane.call("Load"), acmod_host::SUSPENDED);
    assert_eq!(lane.read_int("n"), 0, "nothing adopted while pending");
    with_host(|h| {
        h.journal.insert((1, 1), 0);
        h.results.insert((1, 1), "12345".to_string());
    });
    assert_eq!(lane.call("Load"), 0, "the replay commits");
    assert_eq!(
        lane.read_int("n"),
        5,
        "the awaited value reached the handler"
    );

    // Two awaits in one expression: two sequence numbers, two suspensions.
    assert_eq!(lane.call("Double"), acmod_host::SUSPENDED);
    with_host(|h| {
        h.journal.insert((2, 1), 0);
        h.results.insert((2, 1), "a".to_string());
    });
    assert_eq!(
        lane.call("Double"),
        acmod_host::SUSPENDED,
        "the second await is new"
    );
    assert_eq!(lane.read_int("n"), 5, "still the last committed value");
    with_host(|h| {
        h.journal.insert((2, 2), 0);
        h.results.insert((2, 2), "cde".to_string());
    });
    assert_eq!(lane.call("Double"), 0);
    assert_eq!(lane.read_int("n"), 4, "1 + 3 from the two awaited values");
    let issued = with_host(|h| h.calls.len());
    assert_eq!(
        with_host(|h| h.calls.iter().all(|(service, _, _)| *service == get)),
        true
    );
    // Load: 2 (pending, replayed); Double: 1 + 2 + 2 across three attempts.
    assert_eq!(issued, 7, "every call of every attempt asks the journal");

    // The text-returning helper has no status channel: the flag carries
    // the suspension and the handler adopts nothing.
    assert_eq!(lane.call("Plain"), acmod_host::SUSPENDED);
    assert_eq!(
        lane.read_str("s"),
        "",
        "the helper's zero value was not adopted"
    );
    with_host(|h| {
        h.journal.insert((3, 1), 0);
        h.results.insert((3, 1), "title".to_string());
    });
    assert_eq!(lane.call("Plain"), 0);
    assert_eq!(lane.read_str("s"), "title");
}

/// Review r2 R-15c: two root cells name one list. A suspended attempt that
/// changed it must restore BOTH cells to the entry-time list, and the
/// alias must survive as a valid handle (a restore that gave the owning
/// cell a fresh clone and the borrowing cell its old node would leave a
/// dangling handle here).
#[test]
fn a_suspended_attempt_restores_two_cells_naming_one_list() {
    if skip_if_unprepared() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut lane = Lane::built(ALIAS, "alias");
    assert_eq!(lane.init(), 0);
    assert_eq!(lane.bind(), 0);
    assert_eq!(lane.call("Alias"), 0, ".b = .a commits");
    assert_eq!((lane.list_len("a"), lane.list_len("b")), (2, 2));
    assert_eq!(lane.call("Go"), acmod_host::SUSPENDED);
    assert_eq!(lane.list_len("a"), 2, "the push was rolled back");
    assert_eq!(
        lane.list_len("b"),
        2,
        "the borrowing cell is a valid handle"
    );
    assert_eq!(lane.elem("b", 0), "p");
    assert_eq!(lane.elem("b", 1), "q");
    with_host(|h| {
        h.journal.insert((2, 1), 0);
        h.results.insert((2, 1), "done".to_string());
    });
    assert_eq!(lane.call("Go"), 0, "the replay commits");
    assert_eq!(lane.list_len("a"), 3);
    assert_eq!(lane.list_len("b"), 3, "still one list");
    assert_eq!(lane.elem("b", 2), "x");
}

/// Review r2 R-15b: an element replaced in place before the pending call.
/// The rollback restores the entry-time text and leaves nothing dangling.
#[test]
fn an_in_place_element_replace_before_a_pending_call_is_rolled_back() {
    if skip_if_unprepared() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut lane = Lane::built(SET, "set");
    assert_eq!(lane.init(), 0);
    assert_eq!(lane.bind(), 0);
    assert_eq!(lane.elem("rows", 0), "seed");
    assert_eq!(lane.call("Go"), acmod_host::SUSPENDED);
    assert_eq!(lane.elem("rows", 0), "seed", "the replace was rolled back");
    with_host(|h| {
        h.journal.insert((1, 1), 0);
        h.results.insert((1, 1), "done".to_string());
    });
    assert_eq!(lane.call("Go"), 0, "the replay commits");
    assert_eq!(lane.elem("rows", 0), "new");
}

/// PLAN-1173 (V-01/V-02 native PE): a multi-unit `back::api` + `store` + `app`
/// page with both a bare awaited statement (`create_card(...).await`) and an
/// awaited value read (`latest_title().await`).
/// - Suspends on the bare awaited statement without committing `.status`.
/// - Replays after the first journaled answer and suspends on the second await.
/// - Commits once when the second answer arrives.
/// - A failing host reply (`ST_HOST_FAILURE`) rolls back and never publishes
///   the pending optimistic status.
#[test]
fn a_package_derived_page_suspends_on_explicit_await_and_bare_await_stmt() {
    if skip_if_unprepared() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let back_api = r#"
pub fn create_card(title str) ~Str {
    return Http.post_json("auto:back:/api/cards", title)
}

pub fn latest_title() ~Str {
    return Http.get("auto:back:/api/cards/latest")
}
"#;
    let store = r#"
use back.api: create_card, latest_title

store BoardStore {
    model {
        var latest str = "(empty)"
        var commits int = 0
    }
    msg { Add }
    on {
        .Add -> {
            .latest = "(saving)"
            create_card("draft").await
            .latest = latest_title().await
            .commits = .commits + 1
        }
    }
}
"#;
    let app = r#"
use board_store: BoardStore
use back.api: create_card, latest_title

widget App {
    msg { Add }
    model {
        var ready bool = true
    }
    view { text "board" {} }
    on {
        .Add -> { store.Add() }
    }
}
"#;
    let units = vec![
        PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "app".into(),
            source: app.into(),
            provider: None,
        },
        PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "board_store".into(),
            source: store.into(),
            provider: None,
        },
        PackageModuleInput {
            package: "back".into(),
            version: "1.0.0".into(),
            id: "api".into(),
            source: back_api.into(),
            provider: None,
        },
    ];
    let mut lane = Lane::build_units(&units, "p1173-pkg-await").expect("build package module");
    assert_eq!(lane.init(), 0);
    assert_eq!(lane.bind(), 0);
    assert_eq!(lane.read_str("st_latest"), "(empty)");
    assert_eq!(lane.read_int("st_commits"), 0);

    // 1) First attempt suspends at the bare awaited `create_card("draft").await`.
    assert_eq!(lane.call("Add"), acmod_host::SUSPENDED);
    assert_eq!(
        lane.read_str("st_latest"),
        "(empty)",
        "optimistic write rolled back while pending"
    );
    assert_eq!(lane.read_int("st_commits"), 0);

    // Journal the bare statement reply; replay reaches `latest_title().await` and suspends.
    with_host(|h| {
        h.journal.insert((1, 1), 0);
        h.results.insert((1, 1), "ok".to_string());
    });
    assert_eq!(lane.call("Add"), acmod_host::SUSPENDED);
    assert_eq!(
        lane.read_str("st_latest"),
        "(empty)",
        "still rolled back until the second await settles"
    );

    // Journal the second reply; replay commits once.
    with_host(|h| {
        h.journal.insert((1, 2), 0);
        h.results.insert((1, 2), "card-alpha".to_string());
    });
    assert_eq!(lane.call("Add"), 0);
    assert_eq!(lane.read_str("st_latest"), "card-alpha");
    assert_eq!(lane.read_int("st_commits"), 1);

    // 2) Negative control: an error reply on a fresh dispatch never publishes
    // "(saving)" or increments `st_commits`.
    assert_eq!(lane.call("Add"), acmod_host::SUSPENDED);
    with_host(|h| {
        h.journal.insert((2, 1), acmod_host::ST_HOST_FAILURE);
    });
    let status = lane.call("Add");
    assert!(status < 0, "error reply must fail the dispatch: {status}");
    assert_eq!(
        lane.read_str("st_latest"),
        "card-alpha",
        "previous committed value survives a failed await"
    );
    assert_eq!(lane.read_int("st_commits"), 1);
}

