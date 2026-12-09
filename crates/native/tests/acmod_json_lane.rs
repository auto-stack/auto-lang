//! PLAN-1097 T-03c (Design 67 §4): the in-module JSON value services on the
//! state-root lane.
//!
//! `json.parse` / `json.stringify` / `json.has_key` are pure value
//! functions: the collections runtime serves them inside the module, like
//! the storage table, with no host round trip. The behaviour contract is the
//! checked interpreter's (`ace_av_core::json_value`), so the hard evidence
//! here is BYTE PARITY: the same input goes through the interpreter's
//! `dispatch` in this process and through the whole lowering + machine-code
//! path, and the two outputs must be equal.
//!
//! Preparation (never inside a case): the text runtime library
//! (`ACE_TEXT_RUNTIME_LIB`) and the in-process collections runtime
//! (`ACE_COLLECTIONS_RUNTIME_INPROCESS_LIB`), both prepared by
//! `cargo t ace-native`.

#![cfg(windows)]

use ace_av_core::contract::{ListHandle, StrHandle, Value};
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::packages::PackageModuleInput;
use ace_native::{acmod, acmod_load};

/// The page-side shapes under test. Every function is a package-module
/// function, the way the real pages call them.
const PACKAGE: &str = r#"
pub type Row {
    id str
    n int
    ratio float
    on bool
}

pub fn round(text str) Str {
    return json.stringify(json.parse(text))
}

pub fn name_of(text str) Str {
    let v = json.parse(text)
    return v.name
}

pub fn age_of(text str) int {
    let v = json.parse(text)
    return v.age
}

pub fn ok_of(text str) bool {
    let v = json.parse(text)
    return v.ok
}

pub fn key_exists(text str, key str) bool {
    let v = json.parse(text)
    return json.has_key(v, key)
}

/// A record reaches `stringify` as a fresh construction (the shared
/// verifier's erasable closure: a record PARAMETER is a borrowed view and
/// is refused — the same rule the real pages go through).
pub fn list_id(xs List<str>) List<str> {
    return xs
}

pub fn has_after_a_drop(text str, key str) bool {
    let xs List<str> = ["a"]
    let ys List<str> = list_id(xs)
    let v = json.parse(text)
    return json.has_key(v, key)
}

pub fn enc_row() Str {
    let item Row = Row { id: "a", n: 7, ratio: 0.5, on: true }
    return json.stringify(item)
}

pub fn enc_list() Str {
    let xs List<int> = [1, 2, 3]
    return json.stringify(xs)
}

pub fn enc_f32() Str {
    let a float = 0.1
    let b float = 16777217.0
    return json.stringify(a) + "," + json.stringify(b)
}

pub fn enc_f32_neg() Str {
    let a float = -0.0
    let b float = 1.0
    return json.stringify(a) + "," + json.stringify(b)
}
/// A text grown in a loop: every turn frees the previous `s`. This is the
/// shape of D-1097-17 (the state root's deferred-free queue is sized per
/// call from the text-leaf count, and a recycled text local has no bound).
pub fn grow(steps int) Str {
    var s str = "abcdefghijklmnopqrstuvwxyz0123456789"
    var i int = 0
    while i < steps {
        s = s + "a"
        i = i + 1
    }
    return s
}

pub fn loop_round(steps int) Str {
    return json.stringify(json.parse(json.stringify(grow(steps))))
}

/// `{BIG}` is a literal of 36 x 2^13 bytes (288 KiB), substituted by the
/// test: no loop, so no recycled text on the way to a large output.
pub fn big_round() Str {
    return json.stringify(json.parse(json.stringify("{BIG}")))
}

pub fn big_list() Str {
    let s str = "{BIG}"
    let xs List<str> = [s, s, s, s]
    return json.stringify(xs)
}

/// Four of them: 1_179_676 bytes of text, past the 1 MiB input budget.
pub fn too_big() Str {
    let s str = "{BIG}"
    let xs List<str> = [s, s, s, s]
    return json.stringify(json.parse(json.stringify(xs)))
}
"#;

const UNIT: &str = "abcdefghijklmnopqrstuvwxyz0123456789";
/// 36 x 2^13 = 294_912 bytes.
const BIG_LEN: usize = 36 << 13;

fn package_source() -> String {
    PACKAGE.replace("{BIG}", &UNIT.repeat(1 << 13))
}

const ENTRY: &str = r#"
use jsonpkg.jsonpkg: round, name_of, age_of, ok_of, key_exists, has_after_a_drop, enc_row, enc_list, enc_f32, enc_f32_neg, loop_round, big_round,
    big_list, too_big

node Demo {
    msg { Round(str), Pair(str), Name(str), Age(str), Ok(str), Has(str, str), HasAfterDrop(str, str), Row, List, F32, F32Neg, LoopRound(int), BigRound, BigList, TooBig }
    model {
        var out str = "seed"
        var out2 str = "seed2"
        var n int = 0
        var flag bool = false
    }
    view {
        col {
            text "probe"
        }
    }
    on {
        .Round(t) -> { .out = round(t) }
        .Pair(t) -> {
            .out = round(t)
            .out2 = round(t)
        }
        .Name(t) -> { .out = name_of(t) }
        .Age(t) -> { .n = age_of(t) }
        .Ok(t) -> { .flag = ok_of(t) }
        .Has(t, k) -> { .flag = key_exists(t, k) }
        .HasAfterDrop(t, k) -> { .flag = has_after_a_drop(t, k) }
        .Row -> { .out = enc_row() }
        .List -> { .out = enc_list() }
        .F32 -> { .out = enc_f32() }
        .F32Neg -> { .out = enc_f32_neg() }
        .LoopRound(i) -> { .out = loop_round(i) }
        .BigRound -> { .out = big_round() }
        .BigList -> { .out = big_list() }
        .TooBig -> { .out = too_big() }
    }
}
"#;

const CAPS: [&str; 3] = [
    "ac.runtime.text.v1",
    "json.value/1",
    ace_core::source::packages::PACKAGES_CAPABILITY,
];

fn libs() -> Vec<std::path::PathBuf> {
    let text = std::env::var("ACE_TEXT_RUNTIME_LIB").unwrap_or_else(|_| {
        panic!(
            "ACE_TEXT_RUNTIME_LIB is not set: prepare the `text-runtime` tool (cargo t ace-native)"
        )
    });
    let collections = std::env::var("ACE_COLLECTIONS_RUNTIME_INPROCESS_LIB")
        .expect("the in-process collections runtime (cargo t ace-native)");
    vec![
        std::path::PathBuf::from(text),
        std::path::PathBuf::from(collections),
    ]
}

/// Model cells, by name: the event lane adds hidden cells to the root, so
/// the receipt's order is not the model's.
const OUT: &str = "out";
const N: &str = "n";
const FLAG: &str = "flag";

struct Rooted {
    product: acmod::AcmodProduct,
    receipt: acmod_load::Receipt,
    module: Option<acmod_load::LoadedModule>,
    root: Vec<u64>,
}

impl Rooted {
    /// Build, LINK and LOAD. The load runs the import audit: the module must
    /// still import nothing but the system pair, whatever the runtime needs
    /// for `core`'s float formatting and parsing.
    fn build() -> Self {
        let dir = std::env::temp_dir().join(format!("acmod-json-lane-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let units = vec![
            PackageModuleInput {
                package: "jsonpkg".to_string(),
                version: "0.1.0".to_string(),
                id: "jsonpkg".to_string(),
                source: package_source(),
                provider: None,
            },
            PackageModuleInput {
                package: "app".to_string(),
                version: "1.0.0".to_string(),
                id: "app".to_string(),
                source: ENTRY.to_string(),
                provider: None,
            },
        ];
        let product = acmod::build_root_package(
            &units,
            "app::app",
            LegacyWidgetAlias::Accept,
            &CAPS.iter().map(|c| c.to_string()).collect::<Vec<_>>(),
            &dir,
            &libs(),
        )
        .unwrap_or_else(|e| panic!("the JSON package builds and links: {e}"));
        let receipt = acmod_load::parse_receipt(&product.receipt_json).expect("receipt");
        let module = acmod_load::LoadedModule::load(&product.module_path, &receipt)
            .unwrap_or_else(|e| panic!("load (the import audit runs here): {e}"));
        let size = receipt.state.as_ref().expect("root mode").size as usize;
        let mut rooted = Self {
            product,
            receipt,
            module: Some(module),
            root: vec![0u64; size.div_ceil(8)],
        };
        rooted.init();
        rooted
    }

    fn entry_symbol(&self, kind: &str, msg: Option<&str>) -> (String, Vec<String>) {
        let entry = self
            .product
            .entries
            .iter()
            .find(|e| e.kind.as_str() == kind && e.msg.as_deref() == msg)
            .unwrap_or_else(|| panic!("entry {kind} {msg:?}"));
        (entry.symbol.clone(), entry.params.clone())
    }

    fn init(&mut self) {
        let status = self.call(&self.entry_symbol("init", None));
        assert_eq!(status, 0, "init");
    }

    /// One dispatch of an entry whose frame is `(state) -> i32`.
    fn call(&mut self, entry: &(String, Vec<String>)) -> i32 {
        // The receipt names the state root itself as the first carrier.
        assert_eq!(entry.1.len(), 1, "a payload-less entry: {:?}", entry.1);
        let module = self.module.as_ref().expect("module");
        let symbol = module.symbol(&entry.0).expect("entry export");
        // Safety: the wrapper frame is `(i64) -> i32`.
        unsafe {
            let f: extern "C" fn(i64) -> i32 = std::mem::transmute(symbol.address());
            f(self.root.as_mut_ptr() as i64)
        }
    }

    /// One dispatch of an entry whose payload is a single borrowed `str`:
    /// the frame is `(state, ptr, len) -> i32`.
    fn call_text(&mut self, msg: &str, text: &str) -> i32 {
        let entry = self.entry_symbol("handler", Some(msg));
        assert_eq!(
            entry.1.len(),
            3,
            "a str payload is `(state, ptr, len)`: {:?}",
            entry.1
        );
        let module = self.module.as_ref().expect("module");
        let symbol = module.symbol(&entry.0).expect("entry export");
        // Safety: `(i64, i64, i32) -> i32`; `text` outlives the call.
        unsafe {
            let f: extern "C" fn(i64, i64, i32) -> i32 = std::mem::transmute(symbol.address());
            f(
                self.root.as_mut_ptr() as i64,
                text.as_ptr() as i64,
                text.len() as i32,
            )
        }
    }

    /// One dispatch of an entry whose payload is two borrowed `str`s.
    fn call_text2(&mut self, msg: &str, first: &str, second: &str) -> i32 {
        let entry = self.entry_symbol("handler", Some(msg));
        assert_eq!(entry.1.len(), 5, "two str payloads: {:?}", entry.1);
        let module = self.module.as_ref().expect("module");
        let symbol = module.symbol(&entry.0).expect("entry export");
        // Safety: `(i64, i64, i32, i64, i32) -> i32`.
        unsafe {
            let f: extern "C" fn(i64, i64, i32, i64, i32) -> i32 =
                std::mem::transmute(symbol.address());
            f(
                self.root.as_mut_ptr() as i64,
                first.as_ptr() as i64,
                first.len() as i32,
                second.as_ptr() as i64,
                second.len() as i32,
            )
        }
    }

    /// One dispatch of an entry whose payload is a single `int`.
    fn call_int(&mut self, msg: &str, value: i32) -> i32 {
        let entry = self.entry_symbol("handler", Some(msg));
        assert_eq!(entry.1.len(), 2, "an int payload: {:?}", entry.1);
        let module = self.module.as_ref().expect("module");
        let symbol = module.symbol(&entry.0).expect("entry export");
        // Safety: `(i64, i32) -> i32`.
        unsafe {
            let f: extern "C" fn(i64, i32) -> i32 = std::mem::transmute(symbol.address());
            f(self.root.as_mut_ptr() as i64, value)
        }
    }

    fn cell_index(&self, name: &str) -> usize {
        self.product
            .cells
            .iter()
            .position(|c| c.name == name)
            .unwrap_or_else(|| panic!("cell {name:?}"))
    }

    /// A scalar cell's machine word (at most 8 bytes).
    fn word_cell(&mut self, name: &str) -> Vec<u8> {
        let index = self.cell_index(name);
        let mut buf = vec![0u8; 8];
        let written = self.read_cell(index, &mut buf);
        assert!(written > 0, "cell {name:?} is a scalar");
        buf.truncate(written as usize);
        buf
    }

    /// A text cell's bytes. A short buffer answers `-len`, so probe.
    fn cell(&mut self, name: &str) -> Vec<u8> {
        let index = self.cell_index(name);
        let mut probe = [0u8; 0];
        let first = self.read_cell(index, &mut probe);
        if first >= 0 {
            return Vec::new();
        }
        let mut buf = vec![0u8; (-first) as usize];
        let written = self.read_cell(index, &mut buf);
        assert_eq!(written as usize, buf.len(), "field read written");
        buf
    }

    /// One state-cell read: `(root, buf, cap, status) -> written`.
    fn read_cell(&mut self, index: usize, buf: &mut [u8]) -> i32 {
        let module = self.module.as_ref().expect("module");
        let symbol = module
            .symbol(&self.receipt.cell_symbols[index])
            .expect("field entry");
        let mut status: i32 = 0;
        // Safety: `(i64, i64, i32, i64) -> i32`.
        let written = unsafe {
            let f: extern "C" fn(i64, i64, i32, i64) -> i32 = std::mem::transmute(symbol.address());
            f(
                self.root.as_mut_ptr() as i64,
                buf.as_mut_ptr() as i64,
                buf.len() as i32,
                &mut status as *mut i32 as i64,
            )
        };
        assert_eq!(status, 0, "field read status");
        written
    }

    fn out(&mut self) -> Vec<u8> {
        self.cell(OUT)
    }

    fn int_cell(&mut self, name: &str) -> i32 {
        i32::from_le_bytes(self.word_cell(name)[..4].try_into().expect("i32"))
    }

    fn release(&mut self) -> i32 {
        let state = self.receipt.state.clone().expect("state");
        let module = self.module.as_ref().expect("module");
        let symbol = module.symbol(&state.release_entry).expect("release");
        // Safety: `(i64) -> i32`.
        unsafe {
            let f: extern "C" fn(i64) -> i32 = std::mem::transmute(symbol.address());
            f(self.root.as_mut_ptr() as i64)
        }
    }
}

impl Drop for Rooted {
    fn drop(&mut self) {
        drop(self.module.take());
        if let Some(dir) = self.product.module_path.parent() {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

// ---- the interpreter's answers --------------------------------------------

fn owned(text: &str) -> Value {
    Value::Str(StrHandle::detached(
        text.as_bytes().to_vec().into_boxed_slice(),
    ))
}

fn text_bytes(value: &Value) -> Vec<u8> {
    match value {
        Value::Str(text) => text.bytes().to_vec(),
        other => panic!("expected text, got {other:?}"),
    }
}

fn av_stringify(value: Value) -> Vec<u8> {
    text_bytes(
        &ace_av_core::json_value::dispatch("auto.json.stringify.v1", &[value])
            .expect("the interpreter stringifies"),
    )
}

fn av_round(text: &str) -> Vec<u8> {
    let parsed = ace_av_core::json_value::dispatch("auto.json.parse.v1", &[owned(text)])
        .unwrap_or_else(|e| panic!("the interpreter parses {text:?}: {e:?}"));
    av_stringify(parsed)
}

fn joined(parts: &[Vec<u8>]) -> Vec<u8> {
    parts
        .iter()
        .flat_map(|p| p.iter().copied().chain([b',']))
        .collect::<Vec<u8>>()
        .strip_suffix(b",")
        .map(<[u8]>::to_vec)
        .expect("comma separated")
}

// ---- the cases ------------------------------------------------------------

/// The regression for a lowering panic the page census found: `mn_coll_drop`
/// returns nothing, and the runtime reference is cached per symbol, so a
/// `has_key` that boxes its text key after the same function has already
/// declared that void drop must use the void form (`lower.rs` indexed a
/// status out of an empty result and the compiler panicked on a real page).
#[test]
fn has_key_with_a_text_key_lowers_after_a_void_drop_in_the_same_function() {
    let mut rooted = Rooted::build();
    for (key, want) in [("a", 1), ("z", 0)] {
        assert_eq!(rooted.call_text2("HasAfterDrop", "{\"a\":1}", key), 0);
        assert_eq!(rooted.int_cell(FLAG), want, "has_key({key:?}) after a drop");
    }
    assert_eq!(rooted.release(), 0);
}

/// The grammar, the number rule, the float spelling and the escaping, all
/// against the interpreter's own bytes.
#[test]
fn parse_then_stringify_is_byte_identical_to_the_interpreter() {
    let corpus = [
        "{}",
        "[]",
        "null",
        "true",
        "false",
        "0",
        "-0",
        "2147483647",
        "-2147483648",
        // Past `i32`: both keep them as `f64`.
        "2147483648",
        "-2147483649",
        "9007199254740993",
        "-0.0",
        "0.1",
        "1.5",
        "2.0",
        "1e308",
        "5e-324",
        "1e-400",
        "1E+2",
        // Where `f32` and `f64` precision differ, the parsed `f64` keeps its
        // own digits.
        "0.30000000000000004",
        "3.4028234663852886e38",
        "1.0000000000000002",
        "1.7976931348623157e308",
        "2.2250738585072014e-308",
        "\"\"",
        "\"a\"",
        "\"a\\\"b\\\\c\\n\\u0001\\u00e9\\u007f\"",
        "\"héllo → 漢字\"",
        " { \"a\" : 1 , \"b\" : [ true, null, \"x\" ] } ",
        "{\"a\":{\"b\":{\"c\":[1,[2,[3]]]}}}",
        "{\"dup\":1,\"dup\":2}",
        "  [ 1 , 2 ]  ",
        "[[[]],{}]",
    ];
    for text in corpus {
        let mut rooted = Rooted::build();
        let status = rooted.call_text("Round", text);
        assert_eq!(status, 0, "round trip of {text:?} dispatches");
        assert_eq!(rooted.out(), av_round(text), "round trip of {text:?}");
        assert_eq!(rooted.release(), 0);
    }
}

#[test]
fn parsed_leaves_read_back_typed() {
    let mut rooted = Rooted::build();
    let doc = "{\"name\":\"Auto\",\"age\":41,\"temp\":36.5,\"ok\":true}";
    assert_eq!(rooted.call_text("Name", doc), 0);
    assert_eq!(rooted.out(), b"Auto");
    assert_eq!(rooted.call_text("Age", doc), 0);
    assert_eq!(rooted.int_cell(N), 41);
    assert_eq!(rooted.call_text("Ok", doc), 0);
    assert_eq!(rooted.int_cell(FLAG), 1);
    assert_eq!(rooted.call_text("Ok", "{\"ok\":false}"), 0);
    assert_eq!(rooted.int_cell(FLAG), 0);
    assert_eq!(rooted.release(), 0);
}

#[test]
fn has_key_answers_like_the_interpreter() {
    let mut rooted = Rooted::build();
    let doc = "{\"a\":1,\"b\":null}";
    for (key, want) in [("a", 1), ("b", 1), ("c", 0)] {
        assert_eq!(rooted.call_text2("Has", doc, key), 0);
        assert_eq!(rooted.int_cell(FLAG), want, "has_key({key:?})");
    }
    // A dynamic value that is not an object answers `false`.
    assert_eq!(rooted.call_text2("Has", "[1,2]", "length"), 0);
    assert_eq!(rooted.int_cell(FLAG), 0);
    assert_eq!(rooted.release(), 0);
}

#[test]
fn native_values_stringify_like_the_interpreter() {
    // A record's field names come from the module's type table.
    let mut rooted = Rooted::build();
    let entry = rooted.entry_symbol("handler", Some("Row"));
    assert_eq!(rooted.call(&entry), 0);
    assert_eq!(
        rooted.out(),
        &b"{\"id\":\"a\",\"n\":7,\"ratio\":0.5,\"on\":true}"[..]
    );

    let entry = rooted.entry_symbol("handler", Some("List"));
    assert_eq!(rooted.call(&entry), 0);
    assert_eq!(
        rooted.out(),
        av_stringify(Value::List(ListHandle::detached(vec![
            Value::I32(1),
            Value::I32(2),
            Value::I32(3)
        ])))
    );

    // An `f32` spells by its own shortest decimal (the package face has no
    // `f64`; the interpreter's `f64` spelling is covered by the round trips).
    let entry = rooted.entry_symbol("handler", Some("F32"));
    assert_eq!(rooted.call(&entry), 0);
    assert_eq!(
        rooted.out(),
        joined(&[
            av_stringify(Value::F32(0.1)),
            av_stringify(Value::F32(16777217.0))
        ])
    );
    let entry = rooted.entry_symbol("handler", Some("F32Neg"));
    assert_eq!(rooted.call(&entry), 0);
    assert_eq!(
        rooted.out(),
        joined(&[
            av_stringify(Value::F32(-0.0)),
            av_stringify(Value::F32(1.0))
        ])
    );
    assert_eq!(rooted.release(), 0);
}

/// The output is sized by the runtime: it crosses the 4 KiB a fixed caller
/// buffer would have capped at, and crosses 1 MiB.
#[test]
fn stringify_output_crosses_4k_and_1m() {
    let text = UNIT.repeat(1 << 13);
    assert_eq!(text.len(), BIG_LEN);
    let mut rooted = Rooted::build();
    let entry = rooted.entry_symbol("handler", Some("BigRound"));
    assert_eq!(rooted.call(&entry), 0, "a 288 KiB round trip");
    assert_eq!(rooted.out(), av_stringify(owned(&text)));
    // Four of them: 1_179_676 bytes of output, past the 1 MiB text budget
    // that bounds only `parse`.
    let entry = rooted.entry_symbol("handler", Some("BigList"));
    assert_eq!(rooted.call(&entry), 0, "a 1.15 MiB output");
    let item = owned(&text);
    let want = av_stringify(Value::List(ListHandle::detached(vec![
        item.clone(),
        item.clone(),
        item.clone(),
        item,
    ])));
    assert!(want.len() > 1 << 20);
    assert_eq!(rooted.out(), want);
    assert_eq!(rooted.release(), 0);
}

/// PLAN-1225 (T-03, closing D-1097-17): a handler that grows a text in a loop
/// frees intra-epoch temporaries immediately without consuming deferred-free
/// queue slots, so `LoopRound(256)` succeeds cleanly and releases everything.
#[test]
fn a_loop_that_grows_text_completes_without_overflowing_the_deferred_free_queue() {
    let mut rooted = Rooted::build();
    let status = rooted.call_int("LoopRound", 256);
    assert_eq!(status, 0, "D-1097-17 closed: intra-epoch temporaries release immediately");
    let expected = format!("\"{}{}\"", UNIT, "a".repeat(256));
    assert_eq!(rooted.out(), expected.as_bytes());
    assert_eq!(rooted.release(), 0);
}

/// Past the text budget the handler fails with a negative status and the
/// root keeps its last committed value: no partial output, no state change.
#[test]
fn an_over_budget_parse_fails_without_touching_the_root() {
    let mut rooted = Rooted::build();
    let entry = rooted.entry_symbol("handler", Some("BigRound"));
    assert_eq!(rooted.call(&entry), 0, "288 KiB is in budget");
    let committed = rooted.out();
    assert_eq!(committed.len(), BIG_LEN + 2);
    // The large text built on the way is a temporary of the failed call.
    let entry = rooted.entry_symbol("handler", Some("TooBig"));
    assert!(rooted.call(&entry) < 0, "the over-budget call fails");
    assert_eq!(
        rooted.out(),
        committed,
        "the root still holds the last commit"
    );
    // The instance is still usable afterwards.
    let entry = rooted.entry_symbol("handler", Some("BigRound"));
    assert_eq!(rooted.call(&entry), 0);
    assert_eq!(rooted.release(), 0);
}

#[test]
fn a_malformed_document_fails_without_touching_the_root() {
    let mut rooted = Rooted::build();
    assert_eq!(rooted.call_text("Round", "{\"a\":1}"), 0);
    let committed = rooted.out();
    for bad in [
        "{\"a\":1} x",
        "{\"a\":",
        "\"\\q\"",
        "[1,]",
        "tru",
        "{\"a\":1e}",
    ] {
        assert!(rooted.call_text("Round", bad) < 0, "{bad:?} is refused");
        assert_eq!(rooted.out(), committed, "{bad:?} left no partial output");
    }
    // The instance is still usable afterwards.
    assert_eq!(rooted.call_text("Round", "{\"a\":2}"), 0);
    assert_eq!(rooted.out(), b"{\"a\":2}");
    assert_eq!(rooted.release(), 0);
}

/// Both lanes bound nesting the same way. The interpreter's parser says
/// "depth 256" but enforces the erasure of every parsed value: a container
/// costs two units (the box and the container), a leaf inside one costs one,
/// and the document is refused past 256. So 128 nested arrays pass and the
/// 129th is refused. Each shape is checked against the interpreter's own
/// `dispatch` first, then against the module.
///
/// The boundary is exercised with arrays only: every object level carries a
/// key, a parsed key is a text node, and every text buffer released during a
/// dispatch is deferred into the state root's queue (D-1097-17) — an object
/// nested deep enough to reach this boundary overflows that queue at the
/// sweep before the depth rule can be observed.
#[test]
fn a_document_nested_past_the_depth_budget_is_refused() {
    let arrays = |n: usize| format!("{}{}", "[".repeat(n), "]".repeat(n));
    let arrays_leaf = |n: usize| format!("{}1{}", "[".repeat(n), "]".repeat(n));
    let mut rooted = Rooted::build();
    for (name, text) in [
        ("arrays 127", arrays(127)),
        ("arrays 128", arrays(128)),
        ("arrays 129", arrays(129)),
        ("arrays with a leaf 127", arrays_leaf(127)),
        ("arrays with a leaf 128", arrays_leaf(128)),
    ] {
        let accepted = ace_av_core::json_value::dispatch("auto.json.parse.v1", &[owned(&text)])
            .map(av_stringify)
            .ok();
        let status = rooted.call_text("Round", &text);
        match accepted {
            Some(want) => {
                assert_eq!(
                    status, 0,
                    "{name}: the interpreter accepts, so must the module"
                );
                assert_eq!(rooted.out(), want, "{name}");
            }
            None => assert!(
                status < 0,
                "{name}: the interpreter refuses, so must the module"
            ),
        }
    }
    assert_eq!(rooted.release(), 0);
}

/// PLAN-1225 (T-03, closing D-1097-17): parsed JSON strings are intra-epoch
/// allocations (`id > EPOCH_START_ID`), so freeing them during/after parse
/// does not consume deferred-free queue slots and `deep` succeeds cleanly.
#[test]
fn a_parsed_document_with_many_strings_completes_without_overflowing_the_queue() {
    let shallow = format!("{}1{}", "{\"a\":".repeat(4), "}".repeat(4));
    let deep = format!("{}1{}", "{\"a\":".repeat(120), "}".repeat(120));
    for text in [&shallow, &deep] {
        assert!(
            ace_av_core::json_value::dispatch("auto.json.parse.v1", &[owned(text)]).is_ok(),
            "the interpreter accepts both"
        );
    }
    let mut rooted = Rooted::build();
    assert_eq!(
        rooted.call_text("Round", &shallow),
        0,
        "four strings are in budget"
    );
    assert_eq!(rooted.out(), av_round(&shallow));
    assert_eq!(
        rooted.call_text("Round", &deep),
        0,
        "D-1097-17 closed: intra-epoch parsed strings do not overflow the queue"
    );
    assert_eq!(rooted.out(), av_round(&deep));
    assert_eq!(rooted.release(), 0);
}

/// Negative control for D-1097-17: pre-epoch allocations (`e.id <= EPOCH_START_ID`)
/// freed during an epoch still go through the deferred-free queue so rollback can
/// restore them; when pre-epoch frees exceed `H_QCAP`, the epoch is poisoned,
/// returns `-31` (`ERR_QUEUE_FULL`), and rolls back state cleanly.
#[test]
fn pre_epoch_deferred_free_overflow_still_returns_err_queue_full_and_rolls_back() {
    let mut rooted = Rooted::build();
    // Populate both `out` and `out2` with pre-epoch buffers.
    assert_eq!(rooted.call_text("Pair", "{\"a\":1}"), 0);
    let committed = av_round("{\"a\":1}");
    assert_eq!(rooted.out(), committed);
    // Cap H_QCAP (header offset 16 = word 2) to 1 so freeing both pre-epoch
    // cells in one dispatch overflows the deferred-free queue.
    rooted.root[2] = 1;
    assert_eq!(
        rooted.call_text("Pair", "{\"b\":2}"),
        -31,
        "exceeding H_QCAP with pre-epoch frees must still return ERR_QUEUE_FULL"
    );
    assert_eq!(rooted.out(), committed, "failed dispatch must roll back state");
    assert_eq!(rooted.release(), 0);
}
