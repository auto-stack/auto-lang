//! PLAN-1167 T-01b: a component whose model carries a `List` cell builds as a
//! state-root module.
//!
//! The list cell is the collections runtime's `Cell { bits, owned }` image in
//! the root; the element shapes are the ones the host read-back can describe
//! (scalar, owned `str`, record). Preparation (never inside a case): the text
//! runtime (`ACE_TEXT_RUNTIME_LIB`) and the in-process collections runtime
//! (`ACE_COLLECTIONS_RUNTIME_INPROCESS_LIB`, the `collections-runtime-inprocess`
//! tool: the in-process variant whose fatal abort traps instead of exiting).

#![cfg(windows)]

use ace_core::source::age_h0::LegacyWidgetAlias;

fn libs() -> Option<(String, String)> {
    let text = std::env::var("ACE_TEXT_RUNTIME_LIB").ok()?;
    let collections = std::env::var("ACE_COLLECTIONS_RUNTIME_INPROCESS_LIB").ok()?;
    Some((text, collections))
}

fn build(source: &str, name: &str) -> Result<ace_native::acmod::AcmodProduct, String> {
    let Some((text, collections)) = libs() else {
        return Err("prepared runtimes are not set".to_string());
    };
    let dir = std::env::temp_dir().join(format!(
        "acmod-list-cell-{}-{name}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    ace_native::acmod::build_root(
        source,
        &format!("{name}.at"),
        LegacyWidgetAlias::Accept,
        &["ac.runtime.text.v1".to_string(), "json.value/1".to_string()],
        &dir,
        &[std::path::PathBuf::from(text), std::path::PathBuf::from(collections)],
    )
    .map_err(|error| format!("{error}"))
}

fn cells(product: &ace_native::acmod::AcmodProduct) -> Vec<(String, String, u32)> {
    product
        .cells
        .iter()
        .map(|cell| (cell.name.clone(), cell.spelling.clone(), cell.width))
        .collect()
}

fn skip_if_unprepared() -> bool {
    if libs().is_none() {
        eprintln!(
            "SKIP: ACE_TEXT_RUNTIME_LIB / ACE_COLLECTIONS_RUNTIME_INPROCESS_LIB are not set"
        );
        return true;
    }
    false
}

/// A scalar-element list (`[]int`) builds and takes the 16-byte Cell image.
#[test]
fn a_scalar_list_cell_builds() {
    if skip_if_unprepared() {
        return;
    }
    const SOURCE: &str = r#"
node ListCell {
    msg { Tick }
    model {
        var rows []int = [1, 2]
        var n int = 0
    }
    view { col { text "probe" } }
    on { .Tick -> { .n = .n + 1 } }
}
"#;
    let product = build(SOURCE, "list_int").expect("scalar list cell builds");
    let cells = cells(&product);
    assert!(
        cells.iter().any(|(name, spelling, width)| name == "rows"
            && spelling == "[]int"
            && *width == 16),
        "{cells:?}"
    );
}

/// An owned `str` element list (`[]str`, the 012 shape) builds: elements filled
/// as TEXT nodes through `mn_coll_literal`.
#[test]
fn a_str_element_list_cell_builds() {
    if skip_if_unprepared() {
        return;
    }
    const SOURCE: &str = r#"
node ListCell {
    msg { Tick }
    model {
        var cities []str = ["Beijing", "London", "Paris"]
        var n int = 0
    }
    view { col { text "probe" } }
    on { .Tick -> { .n = .n + 1 } }
}
"#;
    let product = build(SOURCE, "list_str").expect("str element list cell builds");
    assert!(
        cells(&product)
            .iter()
            .any(|(name, spelling, width)| name == "cities" && spelling == "[]str" && *width == 16),
        "{:?}",
        cells(&product)
    );
}

/// A record element list (`[]Row`, the 024 shape) builds: elements filled as
/// RECORD nodes (`mn_coll_record_new` + `mn_coll_record_put`).
#[test]
fn a_record_element_list_cell_builds() {
    if skip_if_unprepared() {
        return;
    }
    const SOURCE: &str = r#"
type Row {
    m str
    desktop int
    mobile int
}

node ListCell {
    msg { Tick }
    model {
        var seed []Row = [Row { m: "Jan", desktop: 186, mobile: 80 }]
        var n int = 0
    }
    view { col { text "probe" } }
    on { .Tick -> { .n = .n + 1 } }
}
"#;
    let product = build(SOURCE, "list_record").expect("record element list cell builds");
    assert!(
        cells(&product)
            .iter()
            .any(|(name, spelling, width)| name == "seed" && spelling == "[]Row" && *width == 16),
        "{:?}",
        cells(&product)
    );
}


/// A state-root lane over a list-cell module, with both prepared runtimes.
struct ListLane {
    product: ace_native::acmod::AcmodProduct,
    receipt: ace_native::acmod_load::Receipt,
    module: Option<ace_native::acmod_load::LoadedModule>,
}

impl ListLane {
    fn build(source: &str, stem: &str) -> Self {
        let (text, collections) = libs().expect("prepared runtimes");
        let dir = std::env::temp_dir().join(format!("list-cell-lane-{}-{stem}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let product = ace_native::acmod::build_root(
            source,
            &format!("{stem}.at"),
            LegacyWidgetAlias::Accept,
            &[
                "ac.runtime.text.v1".to_string(),
                "json.value/1".to_string(),
                // D-1167-02: the front door emits a borrowed element view
                // (`ListFieldView`) only under this capability.
                "ac.age.elem-view.v1".to_string(),
            ],
            &dir,
            &[
                std::path::PathBuf::from(text),
                std::path::PathBuf::from(collections),
            ],
        )
        .unwrap_or_else(|e| panic!("build_root {stem}: {e}"));
        let receipt = ace_native::acmod_load::parse_receipt(&product.receipt_json)
            .unwrap_or_else(|e| panic!("receipt {stem}: {e}"));
        let module = ace_native::acmod_load::LoadedModule::load(&product.module_path, &receipt)
            .unwrap_or_else(|e| panic!("load {stem}: {e}"));
        Self {
            product,
            receipt,
            module: Some(module),
        }
    }

    fn root(&self) -> Vec<u64> {
        let state = self.receipt.state.as_ref().expect("state block");
        vec![0u64; (state.size as usize).div_ceil(8)]
    }

    fn call(&self, symbol: &str, root: &mut Vec<u64>) -> i32 {
        let s = self
            .module
            .as_ref()
            .expect("loaded")
            .symbol(symbol)
            .expect("export");
        unsafe {
            let f: extern "C" fn(i64) -> i32 = std::mem::transmute(s.address());
            f(root.as_mut_ptr() as i64)
        }
    }

    fn init(&self, root: &mut Vec<u64>) -> i32 {
        let init = self
            .product
            .entries
            .iter()
            .find(|e| e.kind.as_str() == "init")
            .expect("init entry")
            .symbol
            .clone();
        self.call(&init, root)
    }

    /// The list cell's length frame: `(state, out, cap, status) -> i32`.
    fn len(&self, ordinal: usize, root: &mut Vec<u64>) -> i32 {
        let symbol = &self.receipt.cell_symbols[ordinal];
        let s = self
            .module
            .as_ref()
            .expect("loaded")
            .symbol(symbol)
            .expect("field export");
        let mut value: i32 = -1;
        let mut status: i32 = 0;
        let written = unsafe {
            let f: extern "C" fn(i64, i64, i32, i64) -> i32 = std::mem::transmute(s.address());
            f(
                root.as_mut_ptr() as i64,
                &mut value as *mut i32 as i64,
                4,
                &mut status as *mut i32 as i64,
            )
        };
        assert_eq!(status, 0, "length status");
        assert_eq!(written, 4, "length frame writes an i32");
        value
    }

    /// Call one handler by its message.
    fn call_msg(&self, msg: &str, root: &mut Vec<u64>) -> i32 {
        let symbol = self
            .product
            .entries
            .iter()
            .find(|e| e.msg.as_deref() == Some(msg))
            .unwrap_or_else(|| panic!("no {msg} entry"))
            .symbol
            .clone();
        let s = self
            .module
            .as_ref()
            .expect("loaded")
            .symbol(&symbol)
            .expect("handler export");
        unsafe {
            let f: extern "C" fn(i64) -> i32 = std::mem::transmute(s.address());
            f(root.as_mut_ptr() as i64)
        }
    }

    /// Read a `str` cell through its field frame.
    fn read_str(&self, ordinal: usize, root: &mut Vec<u64>) -> String {
        let symbol = &self.receipt.cell_symbols[ordinal];
        let s = self
            .module
            .as_ref()
            .expect("loaded")
            .symbol(symbol)
            .expect("field export");
        let mut status: i32 = 0;
        // Safety: the export address is valid for the module's lifetime.
        let address = unsafe { s.address() };
        let needed = unsafe {
            let f: extern "C" fn(i64, i64, i32, i64) -> i32 = std::mem::transmute(address);
            f(
                root.as_mut_ptr() as i64,
                0,
                0,
                &mut status as *mut i32 as i64,
            )
        };
        assert_eq!(status, 0, "str field status");
        let len = (-needed).max(0) as usize;
        let mut buf = vec![0u8; len];
        if len > 0 {
            let written = unsafe {
                let f: extern "C" fn(i64, i64, i32, i64) -> i32 = std::mem::transmute(address);
                f(
                    root.as_mut_ptr() as i64,
                    buf.as_mut_ptr() as i64,
                    len as i32,
                    &mut status as *mut i32 as i64,
                )
            };
            assert_eq!(status, 0, "str field status");
            assert_eq!(written, len as i32);
        }
        String::from_utf8(buf).expect("utf8")
    }

    /// `acmod.state.release`: free every live owned cell, zero the root.
    fn release(&self, root: &mut Vec<u64>) -> i32 {
        let state = self.receipt.state.as_ref().expect("state block");
        let s = self
            .module
            .as_ref()
            .expect("loaded")
            .symbol(&state.release_entry)
            .expect("release export");
        // Safety: the release frame is `(state) -> i32`.
        unsafe {
            let f: extern "C" fn(i64) -> i32 = std::mem::transmute(s.address());
            f(root.as_mut_ptr() as i64)
        }
    }

    /// Read an i32 cell through its field frame.
    fn read_int(&self, ordinal: usize, root: &mut Vec<u64>) -> i32 {
        let symbol = &self.receipt.cell_symbols[ordinal];
        let s = self
            .module
            .as_ref()
            .expect("loaded")
            .symbol(symbol)
            .expect("field export");
        let mut word: i32 = 0;
        let mut status: i32 = 0;
        let written = unsafe {
            let f: extern "C" fn(i64, i64, i32, i64) -> i32 = std::mem::transmute(s.address());
            f(
                root.as_mut_ptr() as i64,
                &mut word as *mut i32 as i64,
                4,
                &mut status as *mut i32 as i64,
            )
        };
        assert_eq!((written, status), (4, 0), "int field frame");
        word
    }

    /// The per-element frame: `(state, index, out, cap, status) -> i32`.
    fn elem(&self, ordinal: usize, index: i32, root: &mut Vec<u64>, cap: usize) -> Result<Vec<u8>, i32> {
        let symbol = format!("acmod.list.{ordinal}.elem.v1");
        let s = self
            .module
            .as_ref()
            .expect("loaded")
            .symbol(&symbol)
            .expect("element export");
        let mut buf = vec![0u8; cap.max(1)];
        let mut status: i32 = 0;
        let written = unsafe {
            let f: extern "C" fn(i64, i32, i64, i32, i64) -> i32 = std::mem::transmute(s.address());
            f(
                root.as_mut_ptr() as i64,
                index,
                buf.as_mut_ptr() as i64,
                cap as i32,
                &mut status as *mut i32 as i64,
            )
        };
        if status != 0 {
            return Err(status);
        }
        if written < 0 {
            return Err(written);
        }
        buf.truncate(written as usize);
        Ok(buf)
    }
}

impl Drop for ListLane {
    fn drop(&mut self) {
        drop(self.module.take());
        if let Some(dir) = self.product.module_path.parent() {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

const INT_LIST_READ: &str = r#"
node ListCell {
    msg { Tick }
    model {
        var rows []int = [7, 8]
        var n int = 0
    }
    view { col { text "probe" } }
    on { .Tick -> { .n = .n + 1 } }
}
"#;

const STR_LIST_READ: &str = r#"
node ListCell {
    msg { Tick }
    model {
        var cities []str = ["Bei", "Jing"]
        var n int = 0
    }
    view { col { text "probe" } }
    on { .Tick -> { .n = .n + 1 } }
}
"#;

/// T-02: a scalar list cell reads its length and elements back.
#[test]
fn a_scalar_list_cell_reads_back() {
    if skip_if_unprepared() {
        return;
    }
    let lane = ListLane::build(INT_LIST_READ, "list_read_int");
    let mut root = lane.root();
    assert_eq!(lane.init(&mut root), 0, "init");
    assert_eq!(lane.len(0, &mut root), 2, "two elements");
    let first = lane.elem(0, 0, &mut root, 4).expect("element 0");
    assert_eq!(i32::from_le_bytes([first[0], first[1], first[2], first[3]]), 7);
    let second = lane.elem(0, 1, &mut root, 4).expect("element 1");
    assert_eq!(i32::from_le_bytes([second[0], second[1], second[2], second[3]]), 8);
    // Out of range is the runtime's index status, never a silent read.
    assert!(lane.elem(0, 2, &mut root, 4).is_err());
}

/// T-02: a `str` element list reads its length and UTF-8 bytes back.
#[test]
fn a_str_element_list_cell_reads_back() {
    if skip_if_unprepared() {
        return;
    }
    let lane = ListLane::build(STR_LIST_READ, "list_read_str");
    let mut root = lane.root();
    assert_eq!(lane.init(&mut root), 0, "init");
    assert_eq!(lane.len(0, &mut root), 2, "two elements");
    // A zero-capacity probe answers -len (status 0).
    assert_eq!(lane.elem(0, 0, &mut root, 0), Err(-3));
    let first = lane.elem(0, 0, &mut root, 8).expect("element 0");
    assert_eq!(first, b"Bei");
    let second = lane.elem(0, 1, &mut root, 8).expect("element 1");
    assert_eq!(second, b"Jing");
}


const PLACE_SOURCE: &str = r#"
node PlaceProbe {
    msg { Write }
    model {
        var rows []int = [1, 2]
        var n int = 0
    }
    view { col { text "probe" } }
    on {
        .Write -> { .rows[0] = 9 }
    }
}
"#;

/// T-03: a list write (`rows[0] = 9`, the list-place / list-set chain) lowers
/// on the state root and the module builds.
#[test]
fn a_list_element_write_builds() {
    if skip_if_unprepared() {
        return;
    }
    let product = build(PLACE_SOURCE, "list_place").expect("list element write builds");
    assert!(
        cells(&product)
            .iter()
            .any(|(name, spelling, width)| name == "rows" && spelling == "[]int" && *width == 16),
        "{:?}",
        cells(&product)
    );
}


const PLACE_WRITE_READ: &str = r#"
node PlaceProbe {
    msg { WriteThenRead, Read }
    model {
        var rows []int = [1, 2]
        var out int = 0
    }
    view { col { text "probe" } }
    on {
        .WriteThenRead -> {
            .rows[0] = 9
            .out = .rows[0]
        }
        .Read -> { .out = .rows[0] }
    }
}
"#;

/// D-1167-01: a list element write is visible to a read in the same call.
#[test]
fn a_list_write_then_read_in_one_call_sees_the_value() {
    if skip_if_unprepared() {
        return;
    }
    let lane = ListLane::build(PLACE_WRITE_READ, "place_same_call");
    let mut root = lane.root();
    assert_eq!(lane.init(&mut root), 0, "init");
    assert_eq!(lane.call_msg("WriteThenRead", &mut root), 0);
    assert_eq!(lane.read_int(1, &mut root), 9, "`.out` after the read");
    let elem0 = lane.elem(0, 0, &mut root, 4).expect("element 0");
    assert_eq!(i32::from_le_bytes([elem0[0], elem0[1], elem0[2], elem0[3]]), 9);
}

/// D-1167-01: the write survives the call (the root keeps the node); a later
/// call reads the stored element.
#[test]
fn a_list_write_survives_the_call_for_a_later_read() {
    if skip_if_unprepared() {
        return;
    }
    let lane = ListLane::build(PLACE_WRITE_READ, "place_cross_call");
    let mut root = lane.root();
    assert_eq!(lane.init(&mut root), 0, "init");
    assert_eq!(lane.call_msg("WriteThenRead", &mut root), 0);
    assert_eq!(lane.call_msg("Read", &mut root), 0, "cross-call read");
    assert_eq!(lane.read_int(1, &mut root), 9);
    let elem0 = lane.elem(0, 0, &mut root, 4).expect("element 0");
    assert_eq!(i32::from_le_bytes([elem0[0], elem0[1], elem0[2], elem0[3]]), 9);
}


const RECORD_LIST_READ: &str = r#"
type Row {
    m str
    desktop int
    mobile int
}

node ListCell {
    msg { Tick }
    model {
        var seed []Row = [Row { m: "Jan", desktop: 186, mobile: 80 }]
        var n int = 0
    }
    view { col { text "probe" } }
    on { .Tick -> { .n = .n + 1 } }
}
"#;

/// T-02b: a record element list reads back field by field — the probe answers
/// `-needed`, the fill writes the record image (scalars at their MIR offsets)
/// followed by each `str` as (u32 LE length, UTF-8 bytes).
#[test]
fn a_record_element_list_reads_back() {
    if skip_if_unprepared() {
        return;
    }
    let lane = ListLane::build(RECORD_LIST_READ, "list_read_record");
    let mut root = lane.root();
    assert_eq!(lane.init(&mut root), 0, "init");
    assert_eq!(lane.len(0, &mut root), 1, "one element");
    // Row: `m` str at 0 (12 bytes: ptr + len), `desktop` at 12, `mobile` at
    // 16 -> record_size 24; needed = 24 + 4 + len("Jan").
    let needed = 24 + 4 + 3;
    assert_eq!(lane.elem(0, 0, &mut root, 0), Err(-needed), "probe answers -needed");
    let packed = lane.elem(0, 0, &mut root, needed as usize).expect("element 0");
    assert_eq!(packed.len(), needed as usize);
    assert_eq!(
        i32::from_le_bytes(packed[12..16].try_into().unwrap()),
        186,
        "desktop at its MIR offset"
    );
    assert_eq!(
        i32::from_le_bytes(packed[16..20].try_into().unwrap()),
        80,
        "mobile at its MIR offset"
    );
    assert_eq!(
        u32::from_le_bytes(packed[24..28].try_into().unwrap()),
        3,
        "str length word"
    );
    assert_eq!(&packed[28..], b"Jan", "str bytes after the image");
}

/// PLAN-1190 (D-1173-02 / D-1175-01): a record element with a nested `[]str`
/// field builds (015 `Note.tags` / 028 `PaletteItemsRow.keywords`), and the
/// nested list answers `(u32 LE length, JSON UTF-8)` in the trailing section.
#[test]
fn a_record_element_with_a_nested_list_field_reads_back_as_json() {
    if skip_if_unprepared() {
        return;
    }
    let lane = ListLane::build(NESTED_LIST_RECORD, "list_read_nested");
    let mut root = lane.root();
    assert_eq!(lane.init(&mut root), 0, "init");
    assert_eq!(lane.len(0, &mut root), 2, "two elements");
    // Note: `title` str, `tags` []str, `pinned` bool. After the record image
    // the trailing section is title (4 + 3) then tags (4 + JSON bytes), in
    // declaration order.
    let json = br#"["work","home"]"#;
    let mut tail = vec![3, 0, 0, 0];
    tail.extend_from_slice(b"key");
    tail.extend_from_slice(&(json.len() as u32).to_le_bytes());
    tail.extend_from_slice(json);
    let Err(probe) = lane.elem(0, 0, &mut root, 0) else {
        panic!("the probe answers -needed");
    };
    let needed = (-probe) as usize;
    assert!(needed > tail.len(), "a record image precedes the trailing section: {needed}");
    let packed = lane.elem(0, 0, &mut root, needed).expect("element 0");
    assert_eq!(packed.len(), needed, "the fill answers the probed size");
    assert_eq!(&packed[needed - tail.len()..], &tail[..], "title then the nested list JSON");
    assert_eq!(
        packed[needed - tail.len() + 7..needed - tail.len() + 11],
        (json.len() as u32).to_le_bytes(),
        "nested list length word"
    );
    // The probe released its buffer: a full read on the same root answers the
    // same bytes again.
    let again = lane.elem(0, 0, &mut root, needed as usize).expect("element 0 again");
    assert_eq!(again, packed, "stable read-back");
    // The second element's nested list is the empty literal: it builds (the
    // front door types `tags: []` as the field's `[]str`) and answers `[]`.
    let empty_tail = vec![4, 0, 0, 0, b'n', b'o', b'n', b'e', 2, 0, 0, 0, b'[', b']'];
    let Err(probe) = lane.elem(0, 1, &mut root, 0) else {
        panic!("the probe answers -needed");
    };
    let needed = (-probe) as usize;
    let packed = lane.elem(0, 1, &mut root, needed).expect("element 1");
    assert!(packed.len() > empty_tail.len(), "{packed:?}");
    assert_eq!(&packed[needed - empty_tail.len()..], &empty_tail[..]);
}

const NESTED_LIST_RECORD: &str = r#"
type Note {
    title str
    tags []str
    pinned bool
}

node ListCell {
    msg { Tick }
    model {
        var notes []Note = [Note { title: "key", tags: ["work", "home"], pinned: true }, Note { title: "none", tags: [], pinned: false }]
        var n int = 0
    }
    view { col { text "probe" } }
    on { .Tick -> { .n = .n + 1 } }
}
"#;


const VIEW_SOURCE: &str = r#"
node ViewProbe {
    msg { Copy }
    model {
        var rows []str = ["Bei", "Jing"]
        var out str = ""
    }
    view { col { text "probe" } }
    on {
        .Copy -> { .out = .rows[1] }
    }
}
"#;

/// D-1167-02: `rows[i]` on a `[]str` cell is a borrowed element view
/// (`ListFieldView`, empty path); it copies out through `StrToOwned`.
#[test]
fn a_text_element_view_copies_out() {
    if skip_if_unprepared() {
        return;
    }
    let lane = ListLane::build(VIEW_SOURCE, "elem_view");
    let mut root = lane.root();
    assert_eq!(lane.init(&mut root), 0, "init");
    assert_eq!(lane.call_msg("Copy", &mut root), 0, "rows[1] view");
    assert_eq!(lane.read_str(1, &mut root), "Jing", "the view copied out");
}


const ROLLBACK_SOURCE: &str = r#"
node RollbackProbe {
    msg { Reset, Boom }
    model {
        var rows []int = [1, 2]
        var zero int = 0
        var n int = 0
    }
    view { col { text "probe" } }
    on {
        .Reset -> { .rows = [7, 8] }
        .Boom -> {
            .rows = [9]
            .n = .n / .zero
        }
    }
}
"#;

/// AC-03: a failing call's list write is rolled back — the epoch restores the
/// cell image, the superseded node is released through the deferred queue, and
/// the NEW node allocated inside the failed call never becomes the cell's
/// value (a write-then-fail leaves the previous list readable).
#[test]
fn a_failed_call_rolls_the_list_back() {
    if skip_if_unprepared() {
        return;
    }
    let lane = ListLane::build(ROLLBACK_SOURCE, "list_rollback");
    let mut root = lane.root();
    assert_eq!(lane.init(&mut root), 0, "init");
    assert_eq!(lane.len(0, &mut root), 2, "the declared two elements");
    assert_eq!(lane.call_msg("Reset", &mut root), 0, "a rewrite commits");
    let first = lane.elem(0, 0, &mut root, 4).expect("element 0");
    assert_eq!(
        i32::from_le_bytes([first[0], first[1], first[2], first[3]]),
        7,
        "the committed rewrite"
    );
    // The write lands, then the divide by zero fails the call: rollback.
    assert!(lane.call_msg("Boom", &mut root) < 0, "the failing call");
    assert_eq!(lane.len(0, &mut root), 2, "the pre-failure list is back");
    let first = lane.elem(0, 0, &mut root, 4).expect("element 0 after rollback");
    assert_eq!(
        i32::from_le_bytes([first[0], first[1], first[2], first[3]]),
        7,
        "the rolled-back write is gone"
    );
    assert_eq!(
 lane.release(&mut root),
        0,
        "release after a rollback still succeeds"
    );
}
