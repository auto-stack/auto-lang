//! PLAN-1097 T-03c（Design 67 §4）: the in-module JSON value services
//! (`auto.json.{parse,stringify,has-key,number-f32}.v1`) on the state-root
//! lane. These are PURE value functions — an input value, an output value,
//! no host state — so they live here beside the storage table and run as
//! one call from the generated code, with no host round trip.
//!
//! Behaviour is the checked interpreter's (`av-core::json_value`), item by
//! item: the same grammar, the same budgets (text 1 MiB, depth 256, nodes
//! 65 536), the same number rule (an integer that fits `i32` stays `i32`,
//! everything else is `f64`), insertion-ordered objects with duplicate keys
//! kept, `\uXXXX` without surrogate pairing, compact output with
//! `serde_json`'s escaping. Floats are spelled by `core`'s own `Display`
//! and read by `core`'s own `FromStr` — the same algorithms the
//! interpreter uses, so the bytes agree by construction.
//!
//! Type identity is NOT reconstructed here. A dynamic value is a DYNAMIC
//! node carrying a four-word descriptor that the generated code emits as a
//! constant, and every consumer (`mn_coll_dyn_take`, `mn_coll_object_get`)
//! matches it exactly. The lowering therefore hands this module a
//! `JsonWords` block (the descriptors of `Dyn`, `Object{Dyn}`, `List{Dyn}`
//! and the leaf types) and a type table (record field names/types and list
//! element types, keyed by descriptor): RECORD and LIST nodes store cells
//! in order, not names.

use core::ptr::{null_mut, read, write};
use core::str::FromStr;

use super::{
    ac_rt_own_from_lit, allocate, charge, commit, ev_own, free, grow_object, mn_coll_list_insert,
    mn_coll_list_new, new_node, node, of_kind, owner, poll, precheck, release, status, uncharge,
    Cell, Node, ObjectEntry, INVALID, RESOURCE, SEAM_DATA,
};
use super::{DYNAMIC, DYN_TYPE, LIST, OBJECT, RECORD, TEXT};
use crate::CANCELLED;

/// JSON text budget (1 MiB), the interpreter's `MAX_TEXT_BYTES`.
const MAX_TEXT: usize = 1 << 20;
/// Output nesting budget, the interpreter's `MAX_DEPTH` (its serialiser
/// counts the dynamic wrapper as the first level).
const MAX_DEPTH: usize = 256;
/// Input budget in the interpreter's own units. Its parser says "depth
/// 256", but what it enforces is the erasure of every parsed value into a
/// boxed dynamic value: a container costs TWO depth units (the box and the
/// container), a leaf inside one costs ONE, and the whole document is
/// refused past 256. So 128 nested arrays pass and the 129th is refused,
/// 128 nested objects are refused (their innermost leaf is the 257th unit).
/// This is that accounting, so both lanes accept the same documents.
const MAX_UNITS: usize = 256;
/// Value node budget, the interpreter's `MAX_NODES`.
const MAX_NODES: usize = 65_536;

/// The descriptor words of the value shapes a parsed value can take. Built
/// by the lowering from the module's own type table and placed in read-only
/// data; the runtime only compares against them.
#[repr(C)]
pub struct JsonWords {
    pub dynamic: [u64; 4],
    pub object: [u64; 4],
    pub list: [u64; 4],
    pub text: [u64; 4],
    pub int: [u64; 4],
    pub float: [u64; 4],
    pub float32: [u64; 4],
    pub boolean: [u64; 4],
    pub nil: [u64; 4],
}

const TABLE_MAGIC: u32 = 0x6A54_4231; // "jTB1"
const KIND_RECORD: u64 = 1;
/// Entry layout (little-endian): four descriptor words, kind, count, the
/// byte length of the NUL-terminated names, the byte length of the
/// per-field (or element) descriptors, a reserved word, then the two runs.
const ENTRY_HEAD: usize = 64;

fn rd_u32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

fn rd_u64(b: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(b.get(at..at + 8)?.try_into().ok()?))
}

/// One type-table entry, as the lowering serialised it.
struct TableEntry<'a> {
    kind: u64,
    count: usize,
    names: &'a [u8],
    words: &'a [u8],
}

/// The entry whose descriptor is `words`, or `None` when the table has none
/// (or is not a table).
fn lookup<'a>(table: &'a [u8], words: &[u64; 4]) -> Option<TableEntry<'a>> {
    if table.len() < 8 || rd_u32(table, 0)? != TABLE_MAGIC {
        return None;
    }
    let mut rest = table.get(8..)?;
    for _ in 0..rd_u32(table, 4)? {
        let mut same = true;
        for i in 0..4 {
            same &= rd_u64(rest, i * 8) == Some(words[i]);
        }
        let kind = rd_u64(rest, 32)?;
        let count = rd_u64(rest, 40)? as usize;
        let names_len = rd_u64(rest, 48)? as usize;
        let words_len = rd_u64(rest, 56)? as usize;
        let end = ENTRY_HEAD.checked_add(names_len)?.checked_add(words_len)?;
        let body = rest.get(ENTRY_HEAD..end)?;
        let entry = TableEntry {
            kind,
            count,
            names: &body[..names_len],
            words: &body[names_len..],
        };
        if same {
            return Some(entry);
        }
        rest = rest.get(end..)?;
    }
    None
}

/// The descriptor of field (or element) `index` of an entry.
fn entry_word(entry: &TableEntry<'_>, index: usize) -> Option<[u64; 4]> {
    let at = index.checked_mul(32)?;
    Some([
        rd_u64(entry.words, at)?,
        rd_u64(entry.words, at + 8)?,
        rd_u64(entry.words, at + 16)?,
        rd_u64(entry.words, at + 24)?,
    ])
}

/// The NUL-terminated name `index` of a record entry.
fn entry_name<'a>(entry: &TableEntry<'a>, index: usize) -> Option<&'a [u8]> {
    let mut rest = entry.names;
    for _ in 0..index {
        let nul = rest.iter().position(|&b| b == 0)?;
        rest = &rest[nul + 1..];
    }
    let nul = rest.iter().position(|&b| b == 0)?;
    Some(&rest[..nul])
}

// ---- values ---------------------------------------------------------------

enum Val {
    Null,
    Bool(bool),
    Int(i32),
    Float(f64),
    Float32(f32),
    Text(*mut Node),
    List(*mut Node),
    Object(*mut Node),
    Record(*mut Node),
}

unsafe fn node_bytes<'a>(p: *mut Node) -> &'a [u8] {
    if (*p).data.is_null() || (*p).len == 0 {
        &[]
    } else {
        core::slice::from_raw_parts((*p).data, (*p).len)
    }
}

/// An immediate cell under a descriptor: the leaf types only.
fn scalar(words: &[u64; 4], bits: u64, w: &JsonWords) -> Result<Val, i32> {
    if *words == w.int {
        Ok(Val::Int(bits as u32 as i32))
    } else if *words == w.float {
        Ok(Val::Float(f64::from_bits(bits)))
    } else if *words == w.float32 {
        Ok(Val::Float32(f32::from_bits(bits as u32)))
    } else if *words == w.boolean {
        Ok(Val::Bool(bits != 0))
    } else if *words == w.nil {
        Ok(Val::Null)
    } else {
        Err(DYN_TYPE)
    }
}

/// The value a cell holds. `words` is the descriptor the container recorded
/// for it (`None` for an untyped element of a native list).
unsafe fn value_of(cell: Cell, words: Option<&[u64; 4]>, w: &JsonWords) -> Result<Val, i32> {
    if cell.owned == 1 && cell.bits != 0 {
        let p = node(cell.bits)?;
        return match (*p).kind {
            TEXT => Ok(Val::Text(p)),
            LIST => Ok(Val::List(p)),
            OBJECT => Ok(Val::Object(p)),
            RECORD => Ok(Val::Record(p)),
            DYNAMIC => {
                let own: [u64; 4] = read((*p).data.cast::<[u64; 4]>());
                let inner = (*p).payload;
                if inner.owned == 1 && inner.bits != 0 {
                    value_of(inner, Some(&own), w)
                } else {
                    scalar(&own, inner.bits, w)
                }
            }
            _ => Err(INVALID),
        };
    }
    if cell.owned != 0 {
        return Err(INVALID);
    }
    match words {
        Some(words) => scalar(words, cell.bits, w),
        // An untyped immediate: an `i32` is a zero-extended `u32`; anything
        // wider is an `f64` bit pattern.
        None if cell.bits <= u32::MAX as u64 => Ok(Val::Int(cell.bits as u32 as i32)),
        None => Ok(Val::Float(f64::from_bits(cell.bits))),
    }
}

/// A dynamic handle as its value.
unsafe fn dynamic_value(bits: u64, w: &JsonWords) -> Result<Val, i32> {
    let p = of_kind(bits, DYNAMIC)?;
    value_of(owner(p), None, w)
}

// ---- stringify ------------------------------------------------------------

trait Sink {
    fn put(&mut self, bytes: &[u8]) -> Result<(), i32>;
}

// Capture small desktop projection frames while counting them. On
// overflow, finish counting without writing. Larger rows still use the
// original bounded second pass and the same owned UTF-8 result ABI.
#[cfg(feature = "static-host")]
struct InlineFrame {
    bytes: [u8; 1024],
    len: usize,
}

#[cfg(feature = "static-host")]
impl Sink for InlineFrame {
    fn put(&mut self, bytes: &[u8]) -> Result<(), i32> {
        let end = self.len.checked_add(bytes.len()).ok_or(RESOURCE)?;
        if let Some(dst) = self.bytes.get_mut(self.len..end) {
            dst.copy_from_slice(bytes);
        }
        self.len = end;
        Ok(())
    }
}

struct Counter(usize);

impl Sink for Counter {
    fn put(&mut self, bytes: &[u8]) -> Result<(), i32> {
        self.0 = self.0.checked_add(bytes.len()).ok_or(RESOURCE)?;
        Ok(())
    }
}

struct Writer<'a> {
    out: &'a mut [u8],
    at: usize,
}

impl Sink for Writer<'_> {
    fn put(&mut self, bytes: &[u8]) -> Result<(), i32> {
        let end = self.at.checked_add(bytes.len()).ok_or(RESOURCE)?;
        let Some(dst) = self.out.get_mut(self.at..end) else {
            // The count pass sized this buffer: reaching here is a bug.
            return Err(INVALID);
        };
        dst.copy_from_slice(bytes);
        self.at = end;
        Ok(())
    }
}

struct FmtSink<'a>(&'a mut dyn Sink);

impl core::fmt::Write for FmtSink<'_> {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        self.0.put(s.as_bytes()).map_err(|_| core::fmt::Error)
    }
}

/// Formatted output (the numbers) into a sink. `core`'s float `Display` is
/// the shortest round-tripping decimal — the interpreter's spelling too.
fn put_fmt(out: &mut dyn Sink, args: core::fmt::Arguments<'_>) -> Result<(), i32> {
    let mut sink = FmtSink(out);
    core::fmt::write(&mut sink, args).map_err(|_| INVALID)
}

/// `serde_json`'s string escaping: the two short escapes, the five named
/// control escapes, `\u00xx` (lowercase) for the rest of C0, and every other
/// byte — non-ASCII and DEL included — as it is.
fn escaped(bytes: &[u8], out: &mut dyn Sink) -> Result<(), i32> {
    out.put(b"\"")?;
    let mut run = 0usize;
    for (i, &b) in bytes.iter().enumerate() {
        let short: &[u8] = match b {
            b'"' => b"\\\"",
            b'\\' => b"\\\\",
            0x08 => b"\\b",
            0x0C => b"\\f",
            b'\n' => b"\\n",
            b'\r' => b"\\r",
            b'\t' => b"\\t",
            0x00..=0x1F => b"",
            _ => continue,
        };
        if run < i {
            out.put(&bytes[run..i])?;
        }
        if short.is_empty() {
            const HEX: &[u8; 16] = b"0123456789abcdef";
            out.put(b"\\u00")?;
            out.put(&[HEX[(b >> 4) as usize], HEX[(b & 15) as usize]])?;
        } else {
            out.put(short)?;
        }
        run = i + 1;
    }
    if run < bytes.len() {
        out.put(&bytes[run..])?;
    }
    out.put(b"\"")
}

fn serialize(
    val: &Val,
    w: &JsonWords,
    table: &[u8],
    depth: usize,
    out: &mut dyn Sink,
) -> Result<(), i32> {
    if depth > MAX_DEPTH {
        return Err(RESOURCE);
    }
    unsafe {
        if poll(1) != 0 {
            return Err(CANCELLED);
        }
        match val {
            Val::Null => out.put(b"null"),
            Val::Bool(true) => out.put(b"true"),
            Val::Bool(false) => out.put(b"false"),
            Val::Int(v) => put_fmt(out, format_args!("{v}")),
            Val::Float(v) => put_fmt(out, format_args!("{v}")),
            Val::Float32(v) => put_fmt(out, format_args!("{v}")),
            Val::Text(p) => {
                let bytes = node_bytes(*p);
                // The interpreter refuses text that is not UTF-8.
                if core::str::from_utf8(bytes).is_err() {
                    return Err(INVALID);
                }
                escaped(bytes, out)
            }
            Val::List(p) => {
                let p = *p;
                out.put(b"[")?;
                // A type-bound list names its element type in the table; a
                // native list that was never bound leaves its immediates
                // untyped.
                let elem = if (*p).type_bound {
                    lookup(table, &(*p).type_fp).and_then(|e| entry_word(&e, 0))
                } else {
                    None
                };
                let cells = (*p).data.cast::<Cell>();
                for i in 0..(*p).len {
                    if i > 0 {
                        out.put(b",")?;
                    }
                    let item = value_of(read(cells.add(i)), elem.as_ref(), w)?;
                    serialize(&item, w, table, depth + 1, out)?;
                }
                out.put(b"]")
            }
            Val::Object(p) => {
                let p = *p;
                out.put(b"{")?;
                let entries = (*p).data.cast::<ObjectEntry>();
                for i in 0..(*p).len {
                    if i > 0 {
                        out.put(b",")?;
                    }
                    let entry = read(entries.add(i));
                    match entry.tag {
                        1 => escaped(node_bytes(of_kind(entry.key.bits, TEXT)?), out)?,
                        // An integer or boolean key spells as its value does.
                        2 => put_fmt(out, format_args!("\"{}\"", entry.key.bits as u32 as i32))?,
                        _ => out.put(if entry.key.bits != 0 {
                            b"\"true\""
                        } else {
                            b"\"false\""
                        })?,
                    }
                    out.put(b":")?;
                    let item = value_of(entry.value, Some(&entry.value_type), w)?;
                    serialize(&item, w, table, depth + 1, out)?;
                }
                out.put(b"}")
            }
            Val::Record(p) => {
                let p = *p;
                // A record node stores cells in order and carries no names;
                // its bound descriptor is the key into the table. The
                // interpreter refuses a record without its field descriptor
                // the same way.
                if !(*p).type_bound {
                    return Err(INVALID);
                }
                let Some(entry) = lookup(table, &(*p).type_fp) else {
                    return Err(INVALID);
                };
                if entry.kind != KIND_RECORD || entry.count != (*p).len {
                    return Err(INVALID);
                }
                out.put(b"{")?;
                let cells = (*p).data.cast::<Cell>();
                for i in 0..(*p).len {
                    if i > 0 {
                        out.put(b",")?;
                    }
                    escaped(entry_name(&entry, i).ok_or(INVALID)?, out)?;
                    out.put(b":")?;
                    let field = entry_word(&entry, i);
                    let item = value_of(read(cells.add(i)), field.as_ref(), w)?;
                    serialize(&item, w, table, depth + 1, out)?;
                }
                out.put(b"}")
            }
        }
    }
}

// ---- parse ----------------------------------------------------------------

/// A growable work buffer on the arena (unescaping only shrinks, but the
/// raw length is not known before the scan).
struct Scratch {
    ptr: *mut u8,
    len: usize,
    cap: usize,
}

impl Scratch {
    fn new() -> Scratch {
        Scratch {
            ptr: null_mut(),
            len: 0,
            cap: 0,
        }
    }

    fn push(&mut self, byte: u8) -> Result<(), i32> {
        unsafe {
            if self.len == self.cap {
                let cap = self.cap.max(32).checked_mul(2).ok_or(RESOURCE)?;
                precheck(cap - self.cap, cap - self.cap)?;
                let next = allocate(cap, SEAM_DATA)?;
                if self.ptr.is_null() {
                    charge(cap, cap);
                } else {
                    core::ptr::copy_nonoverlapping(self.ptr, next, self.len);
                    free(self.ptr);
                    // The old block is gone: only the growth is still live.
                    charge(cap - self.cap, cap - self.cap);
                }
                self.ptr = next;
                self.cap = cap;
            }
            *self.ptr.add(self.len) = byte;
            self.len += 1;
        }
        Ok(())
    }

    fn bytes(&self) -> &[u8] {
        if self.ptr.is_null() {
            &[]
        } else {
            unsafe { core::slice::from_raw_parts(self.ptr, self.len) }
        }
    }

    /// Release the buffer (the caller has already copied what it needs).
    fn clear(&mut self) {
        unsafe {
            if !self.ptr.is_null() {
                free(self.ptr);
                uncharge(self.cap, self.cap);
            }
        }
        *self = Scratch::new();
    }
}

struct Parser<'a> {
    b: &'a [u8],
    i: usize,
    nodes: usize,
    w: &'a JsonWords,
}

impl<'a> Parser<'a> {
    fn skip_ws(&mut self) {
        while let Some(c) = self.b.get(self.i) {
            match c {
                b' ' | b'\t' | b'\n' | b'\r' => self.i += 1,
                _ => break,
            }
        }
    }

    fn peek(&self) -> Option<u8> {
        self.b.get(self.i).copied()
    }

    fn eat(&mut self, want: u8) -> Result<(), i32> {
        if self.peek() == Some(want) {
            self.i += 1;
            Ok(())
        } else {
            Err(INVALID)
        }
    }

    fn charge(&mut self) -> Result<(), i32> {
        self.nodes += 1;
        if self.nodes > MAX_NODES || self.i > MAX_TEXT {
            return Err(RESOURCE);
        }
        Ok(())
    }

    /// One value as an owned dynamic cell, tagged with its own type's words.
    /// `units` is what the containers above it already spent.
    unsafe fn value(&mut self, units: usize) -> Result<Cell, i32> {
        let cost = if matches!(self.peek(), Some(b'{') | Some(b'[')) {
            2
        } else {
            1
        };
        if units + cost > MAX_UNITS {
            return Err(RESOURCE);
        }
        self.charge()?;
        if poll(1) != 0 {
            return Err(CANCELLED);
        }
        let w = self.w;
        match self.peek() {
            Some(b'{') => {
                let object = self.object(units + 2)?;
                boxed(&w.object, object)
            }
            Some(b'[') => {
                let list = self.array(units + 2)?;
                boxed(&w.list, list)
            }
            Some(b'"') => {
                let mut scratch = Scratch::new();
                let text = self
                    .string(&mut scratch)
                    .and_then(|_| text_node(scratch.bytes()));
                scratch.clear();
                boxed(&w.text, text?)
            }
            Some(b't') => {
                self.literal("true")?;
                boxed(&w.boolean, Cell { bits: 1, owned: 0 })
            }
            Some(b'f') => {
                self.literal("false")?;
                boxed(&w.boolean, Cell { bits: 0, owned: 0 })
            }
            Some(b'n') => {
                self.literal("null")?;
                boxed(&w.nil, Cell { bits: 0, owned: 0 })
            }
            Some(c) if c == b'-' || c.is_ascii_digit() => self.number(),
            _ => Err(INVALID),
        }
    }

    fn literal(&mut self, word: &str) -> Result<(), i32> {
        if self.b[self.i..].starts_with(word.as_bytes()) {
            self.i += word.len();
            Ok(())
        } else {
            Err(INVALID)
        }
    }

    fn number(&mut self) -> Result<Cell, i32> {
        let start = self.i;
        if self.peek() == Some(b'-') {
            self.i += 1;
        }
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.i += 1;
        }
        let mut is_float = false;
        if self.peek() == Some(b'.') {
            is_float = true;
            self.i += 1;
            while self.peek().is_some_and(|c| c.is_ascii_digit()) {
                self.i += 1;
            }
        }
        if matches!(self.peek(), Some(b'e') | Some(b'E')) {
            is_float = true;
            self.i += 1;
            if matches!(self.peek(), Some(b'+') | Some(b'-')) {
                self.i += 1;
            }
            while self.peek().is_some_and(|c| c.is_ascii_digit()) {
                self.i += 1;
            }
        }
        let text = core::str::from_utf8(&self.b[start..self.i]).map_err(|_| INVALID)?;
        let w = self.w;
        unsafe {
            if !is_float {
                if let Ok(v) = text.parse::<i32>() {
                    return boxed(
                        &w.int,
                        Cell {
                            bits: v as u32 as u64,
                            owned: 0,
                        },
                    );
                }
            }
            let v = f64::from_str(text).map_err(|_| INVALID)?;
            boxed(
                &w.float,
                Cell {
                    bits: v.to_bits(),
                    owned: 0,
                },
            )
        }
    }

    fn string(&mut self, scratch: &mut Scratch) -> Result<(), i32> {
        self.eat(b'"')?;
        loop {
            let Some(c) = self.peek() else {
                return Err(INVALID);
            };
            self.i += 1;
            match c {
                b'"' => return Ok(()),
                b'\\' => {
                    let Some(esc) = self.peek() else {
                        return Err(INVALID);
                    };
                    self.i += 1;
                    match esc {
                        b'"' => scratch.push(b'"')?,
                        b'\\' => scratch.push(b'\\')?,
                        b'/' => scratch.push(b'/')?,
                        b'b' => scratch.push(0x08)?,
                        b'f' => scratch.push(0x0C)?,
                        b'n' => scratch.push(b'\n')?,
                        b'r' => scratch.push(b'\r')?,
                        b't' => scratch.push(b'\t')?,
                        b'u' => {
                            // No surrogate pairing (the interpreter's S1b
                            // boundary): a unit that is not a scalar becomes
                            // the replacement character.
                            let cp = self.hex4()? as u32;
                            let ch = char::from_u32(cp).unwrap_or(char::REPLACEMENT_CHARACTER);
                            let mut buf = [0u8; 4];
                            for b in ch.encode_utf8(&mut buf).as_bytes() {
                                scratch.push(*b)?;
                            }
                        }
                        _ => return Err(INVALID),
                    }
                }
                other => scratch.push(other)?,
            }
        }
    }

    fn hex4(&mut self) -> Result<u16, i32> {
        let Some(digits) = self.b.get(self.i..self.i + 4) else {
            return Err(INVALID);
        };
        let text = core::str::from_utf8(digits).map_err(|_| INVALID)?;
        let v = u16::from_str_radix(text, 16).map_err(|_| INVALID)?;
        self.i += 4;
        Ok(v)
    }

    /// Append one entry to a fresh object: insertion order, duplicates kept
    /// (the interpreter keeps them too, and its lookup takes the first).
    /// The entry takes both owner cells.
    unsafe fn entry(&self, object: *mut Node, key: Cell, value: Cell) -> Result<(), i32> {
        if (*object).len == (*object).cap {
            grow_object(object)?;
        }
        write(
            (*object).data.cast::<ObjectEntry>().add((*object).len),
            ObjectEntry {
                key,
                value,
                tag: 1,
                value_type: self.w.dynamic,
            },
        );
        (*object).len += 1;
        Ok(())
    }

    unsafe fn object(&mut self, units: usize) -> Result<Cell, i32> {
        self.eat(b'{')?;
        let object = new_node(OBJECT, 0, 0)?;
        let inner = (|| -> Result<(), i32> {
            self.skip_ws();
            if self.peek() == Some(b'}') {
                self.i += 1;
                return Ok(());
            }
            loop {
                self.skip_ws();
                let mut scratch = Scratch::new();
                let key = self
                    .string(&mut scratch)
                    .and_then(|_| text_node(scratch.bytes()));
                scratch.clear();
                let key = key?;
                let rest = (|| -> Result<(), i32> {
                    self.skip_ws();
                    self.eat(b':')?;
                    self.skip_ws();
                    // The entry takes both owners; nothing is retained twice.
                    let value = self.value(units)?;
                    self.entry(object, key, value)
                })();
                if let Err(code) = rest {
                    release(key);
                    return Err(code);
                }
                self.skip_ws();
                match self.peek() {
                    Some(b',') => self.i += 1,
                    Some(b'}') => {
                        self.i += 1;
                        return Ok(());
                    }
                    _ => return Err(INVALID),
                }
            }
        })();
        if let Err(code) = inner {
            release(owner(object));
            return Err(code);
        }
        Ok(owner(object))
    }

    unsafe fn array(&mut self, units: usize) -> Result<Cell, i32> {
        self.eat(b'[')?;
        let mut list = Cell { bits: 0, owned: 0 };
        let opened = mn_coll_list_new(&mut list, 0);
        if opened != 0 {
            return Err(opened);
        }
        let bits = list.bits;
        let inner = (|| -> Result<(), i32> {
            self.skip_ws();
            if self.peek() == Some(b']') {
                self.i += 1;
                return Ok(());
            }
            loop {
                self.skip_ws();
                let mut value = self.value(units)?;
                let len = (*of_kind(bits, LIST)?).len as i32;
                let pushed = mn_coll_list_insert(bits, len, &mut value);
                if pushed != 0 {
                    release(value);
                    return Err(pushed);
                }
                self.skip_ws();
                match self.peek() {
                    Some(b',') => self.i += 1,
                    Some(b']') => {
                        self.i += 1;
                        return Ok(());
                    }
                    _ => return Err(INVALID),
                }
            }
        })();
        if let Err(code) = inner {
            release(list);
            return Err(code);
        }
        Ok(list)
    }
}

/// A dynamic node tagged `words` around `payload` (the caller's owner cell
/// transfers in; `mn_coll_dyn_pack` mints the same shape).
unsafe fn boxed(words: &[u64; 4], payload: Cell) -> Result<Cell, i32> {
    let node = new_node(DYNAMIC, 0, 16)?;
    write((*node).data.cast::<[u64; 4]>(), *words);
    (*node).payload = payload;
    Ok(owner(node))
}

/// An owned text node over `bytes` (`mn_coll_literal`'s shape).
unsafe fn text_node(bytes: &[u8]) -> Result<Cell, i32> {
    let p = new_node(TEXT, 0, bytes.len())?;
    let mut actual = 0;
    let data = ac_rt_own_from_lit(bytes.as_ptr(), bytes.len() as i32, &mut actual);
    if actual < 0 {
        release(owner(p));
        return Err(if actual == ac_text_runtime::ERR_CANCELLED {
            CANCELLED
        } else {
            RESOURCE
        });
    }
    (*p).data = data;
    (*p).len = actual as usize;
    Ok(owner(p))
}

// ---- entries --------------------------------------------------------------

/// `mn_json_parse(src, len, dst, words) -> i32`.
///
/// `dst` receives one owned dynamic value; on any failure `dst` keeps what it
/// held and every node built on the way is released.
#[no_mangle]
pub unsafe extern "system" fn mn_json_parse(
    src: *const u8,
    len: i32,
    dst: *mut Cell,
    words: *const JsonWords,
) -> i32 {
    status((|| {
        if len < 0 || words.is_null() {
            return Err(INVALID);
        }
        let bytes: &[u8] = if len == 0 {
            &[]
        } else {
            if src.is_null() {
                return Err(INVALID);
            }
            core::slice::from_raw_parts(src, len as usize)
        };
        if bytes.len() > MAX_TEXT {
            return Err(RESOURCE);
        }
        let mut parser = Parser {
            b: bytes,
            i: 0,
            nodes: 0,
            w: &*words,
        };
        parser.skip_ws();
        let value = parser.value(0)?;
        parser.skip_ws();
        if parser.i != bytes.len() {
            release(value);
            return Err(INVALID);
        }
        commit(dst, value);
        ev_own(dst, false);
        Ok(())
    })())
}

/// `mn_json_stringify(bits, table, table_len, out_ptr, out_len, words) -> i32`.
///
/// `0`: `*out_ptr/*out_len` hold a fresh owned text buffer (the `str`
/// owner's). `RESOURCE`: over the hosted budget. Any other negative status:
/// not a value. On every failure both out parameters are untouched — the
/// output is counted before anything is allocated, so there is never a
/// partial write and never a temporary to reclaim.
#[no_mangle]
pub unsafe extern "system" fn mn_json_stringify(
    bits: u64,
    table: *const u8,
    table_len: u32,
    out_ptr: *mut u64,
    out_len: *mut i32,
    words: *const JsonWords,
) -> i32 {
    status((|| {
        if table_len == 0 || table.is_null() || words.is_null() {
            return Err(INVALID);
        }
        let table = core::slice::from_raw_parts(table, table_len as usize);
        let w = &*words;
        let value = dynamic_value(bits, w)?;
        let mut count = Counter(0);
        serialize(&value, w, table, 1, &mut count)?;
        if count.0 > i32::MAX as usize {
            return Err(RESOURCE);
        }
        // The output is bounded by the hosted instance's own budget.
        precheck(count.0, count.0)?;
        if count.0 == 0 {
            write(out_ptr, 0u64);
            write(out_len, 0i32);
            return Ok(());
        }
        let buffer = allocate(count.0, SEAM_DATA)?;
        charge(count.0, count.0);
        let second = {
            let out = core::slice::from_raw_parts_mut(buffer, count.0);
            let mut writer = Writer { out, at: 0 };
            serialize(&value, w, table, 1, &mut writer)
        };
        if let Err(code) = second {
            free(buffer);
            uncharge(count.0, count.0);
            return Err(code);
        }
        let mut actual = 0;
        let data = ac_rt_own_from_lit(buffer, count.0 as i32, &mut actual);
        free(buffer);
        uncharge(count.0, count.0);
        if actual < 0 {
            return Err(if actual == ac_text_runtime::ERR_CANCELLED {
                CANCELLED
            } else {
                RESOURCE
            });
        }
        write(out_ptr, data as u64);
        write(out_len, actual);
        Ok(())
    })())
}

/// PLAN-1175 (V-01): serialize a runtime `Cell` (a `List<Dyn>` or `List<Object>`
/// element) into an owned UTF-8 JSON string via `ac_rt_own_from_lit`.
/// Unknown/bad descriptors or non-JSON values return a negative status.
#[no_mangle]
pub unsafe extern "system" fn mn_json_stringify_cell(
    cell: *const Cell,
    table: *const u8,
    table_len: u32,
    out_ptr: *mut u64,
    out_len: *mut i32,
    words: *const JsonWords,
) -> i32 {
    status((|| {
        if cell.is_null() || table_len == 0 || table.is_null() || words.is_null() {
            return Err(INVALID);
        }
        let table = core::slice::from_raw_parts(table, table_len as usize);
        let w = &*words;
        let value = value_of(read(cell), None, w)?;
        #[cfg(feature = "static-host")]
        let mut frame = InlineFrame { bytes: [0; 1024], len: 0 };
        #[cfg(feature = "static-host")]
        let count = {
            serialize(&value, w, table, 1, &mut frame)?;
            Counter(frame.len)
        };
        #[cfg(not(feature = "static-host"))]
        let count = {
            let mut count = Counter(0);
            serialize(&value, w, table, 1, &mut count)?;
            count
        };
        if count.0 > i32::MAX as usize {
            return Err(RESOURCE);
        }
        precheck(count.0, count.0)?;
        if count.0 == 0 {
            write(out_ptr, 0u64);
            write(out_len, 0i32);
            return Ok(());
        }
        #[cfg(feature = "static-host")]
        let captured = frame.bytes.get(..count.0);
        #[cfg(not(feature = "static-host"))]
        let captured: Option<&[u8]> = None;
        let mut actual = 0;
        let data = if let Some(bytes) = captured {
            ac_rt_own_from_lit(bytes.as_ptr(), count.0 as i32, &mut actual)
        } else {
            let buffer = allocate(count.0, SEAM_DATA)?;
            charge(count.0, count.0);
            let second = {
                let out = core::slice::from_raw_parts_mut(buffer, count.0);
                let mut writer = Writer { out, at: 0 };
                serialize(&value, w, table, 1, &mut writer)
            };
            if let Err(code) = second {
                free(buffer);
                uncharge(count.0, count.0);
                return Err(code);
            }
            let data = ac_rt_own_from_lit(buffer, count.0 as i32, &mut actual);
            free(buffer);
            uncharge(count.0, count.0);
            data
        };
        if actual < 0 {
            return Err(if actual == ac_text_runtime::ERR_CANCELLED {
                CANCELLED
            } else {
                RESOURCE
            });
        }
        write(out_ptr, data as u64);
        write(out_len, actual);
        Ok(())
    })())
}

/// PLAN-1175 (V-02, D-1097-25): render a displayable `Dyn` leaf (text, int,
/// float, f32, bool) to an owned UTF-8 `Str` matching AV `MirInstr::TextDisplay`
/// (raw text without JSON quotes; non-displayable aggregates / null / bad
/// descriptors fail with `DYN_TYPE`, never masked as an integer default).
#[no_mangle]
pub unsafe extern "system" fn mn_json_display(
    bits: u64,
    out_ptr: *mut u64,
    out_len: *mut i32,
    words: *const JsonWords,
) -> i32 {
    use core::fmt::Write as _;
    struct StackBuf {
        buf: [u8; 64],
        len: usize,
    }
    impl core::fmt::Write for StackBuf {
        fn write_str(&mut self, s: &str) -> core::fmt::Result {
            let b = s.as_bytes();
            if self.len + b.len() > self.buf.len() {
                return Err(core::fmt::Error);
            }
            self.buf[self.len..self.len + b.len()].copy_from_slice(b);
            self.len += b.len();
            Ok(())
        }
    }
    status((|| {
        if words.is_null() {
            return Err(INVALID);
        }
        let w = &*words;
        let value = dynamic_value(bits, w)?;
        let mut stack = StackBuf {
            buf: [0u8; 64],
            len: 0,
        };
        let bytes: &[u8] = match value {
            Val::Text(p) => node_bytes(p),
            Val::Int(v) => {
                let _ = write!(&mut stack, "{v}");
                &stack.buf[..stack.len]
            }
            Val::Bool(v) => {
                if v {
                    b"true"
                } else {
                    b"false"
                }
            }
            Val::Float32(v) => {
                let _ = write!(&mut stack, "{v}");
                &stack.buf[..stack.len]
            }
            Val::Float(v) => {
                if v.is_finite() && v == (v as i64 as f64) && v.abs() < 1e15 {
                    let _ = write!(&mut stack, "{}", v as i64);
                } else {
                    let _ = write!(&mut stack, "{v}");
                }
                &stack.buf[..stack.len]
            }
            Val::Null | Val::List(_) | Val::Object(_) | Val::Record(_) => return Err(DYN_TYPE),
        };
        if bytes.len() > MAX_TEXT {
            return Err(RESOURCE);
        }
        let mut actual = 0;
        let data = ac_rt_own_from_lit(bytes.as_ptr(), bytes.len() as i32, &mut actual);
        if actual < 0 {
            return Err(if actual == ac_text_runtime::ERR_CANCELLED {
                CANCELLED
            } else {
                RESOURCE
            });
        }
        write(out_ptr, data as u64);
        write(out_len, actual);
        Ok(())
    })())
}

/// `mn_json_has_key(bits, key, words) -> i32`: `1` or `0`; a negative status
/// when the arguments are not a dynamic value and a dynamic text. A dynamic
/// object is checked in place; a dynamic JSON **text** is parsed first (the
/// VM dialect's `json.has_key(json.stringify(obj), key)` — PLAN-1190 041).
/// A dynamic value that is neither answers `0`, as the interpreter's `false`.
#[no_mangle]
pub unsafe extern "system" fn mn_json_has_key(
    bits: u64,
    key: u64,
    words: *const JsonWords,
) -> i32 {
    let Ok(key) = of_kind(key, DYNAMIC) else {
        return INVALID;
    };
    let Ok(key) = of_kind((*key).payload.bits, TEXT) else {
        return INVALID;
    };
    let key = node_bytes(key);
    let Ok(node) = of_kind(bits, DYNAMIC) else {
        return INVALID;
    };
    let inner = (*node).payload;
    let (object, parsed) = if let Ok(object) = of_kind(inner.bits, OBJECT) {
        (object, None)
    } else if let Ok(text) = of_kind(inner.bits, TEXT) {
        if words.is_null() {
            return INVALID;
        }
        let bytes = node_bytes(text);
        let mut parser = Parser {
            b: bytes,
            i: 0,
            nodes: 0,
            w: &*words,
        };
        parser.skip_ws();
        let Ok(value) = parser.value(0) else {
            return 0;
        };
        parser.skip_ws();
        let parsed_node = match of_kind(value.bits, DYNAMIC) {
            Ok(parsed_node) => parsed_node,
            Err(_) => {
                release(value);
                return 0;
            }
        };
        let parsed_inner = (*parsed_node).payload;
        match of_kind(parsed_inner.bits, OBJECT) {
            Ok(object) => (object, Some(value)),
            Err(_) => {
                release(value);
                return 0;
            }
        }
    } else {
        return 0;
    };
    let entries = (*object).data.cast::<ObjectEntry>();
    let mut found = 0;
    for index in 0..(*object).len {
        if poll(1) != 0 {
            found = CANCELLED;
            break;
        }
        let entry = read(entries.add(index));
        if entry.tag == 1 {
            let Ok(stored) = of_kind(entry.key.bits, TEXT) else {
                found = INVALID;
                break;
            };
            if node_bytes(stored) == key {
                found = 1;
                break;
            }
        }
    }
    if let Some(value) = parsed {
        release(value);
    }
    found
}

/// PLAN-1190 (W2 041 dock-layout): parse JSON text into one dynamic value.
/// `None` keeps every failure a fallback answer at the call site.
unsafe fn parse_dynamic_text(bytes: &[u8], words: &JsonWords) -> Option<Cell> {
    if bytes.len() > MAX_TEXT {
        return None;
    }
    let mut parser = Parser {
        b: bytes,
        i: 0,
        nodes: 0,
        w: words,
    };
    parser.skip_ws();
    let value = parser.value(0).ok()?;
    parser.skip_ws();
    if parser.i != bytes.len() {
        release(value);
        return None;
    }
    Some(value)
}

unsafe fn object_field(value: Cell, key: &[u8]) -> Option<Cell> {
    let node = of_kind(value.bits, DYNAMIC).ok()?;
    let inner = (*node).payload;
    let object = of_kind(inner.bits, OBJECT).ok()?;
    let entries = (*object).data.cast::<ObjectEntry>();
    for index in 0..(*object).len {
        let entry = read(entries.add(index));
        if entry.tag == 1 {
            let stored = of_kind(entry.key.bits, TEXT).ok()?;
            if node_bytes(stored) == key {
                return Some(entry.value);
            }
        }
    }
    None
}

/// `mn_json_object_i32(src, len, key, klen, fallback, words) -> i32`: the
/// integer field of a JSON object, or `fallback` (the VM dialect's
/// `json.object_i32(raw, key, fallback)`).
#[no_mangle]
pub unsafe extern "system" fn mn_json_object_i32(
    src: *const u8,
    len: i32,
    key: *const u8,
    klen: i32,
    fallback: i32,
    words: *const JsonWords,
) -> i32 {
    if len < 0 || klen < 0 || words.is_null() {
        return fallback;
    }
    let bytes: &[u8] = if len == 0 {
        &[]
    } else {
        if src.is_null() {
            return fallback;
        }
        core::slice::from_raw_parts(src, len as usize)
    };
    let key: &[u8] = if klen == 0 {
        &[]
    } else {
        if key.is_null() {
            return fallback;
        }
        core::slice::from_raw_parts(key, klen as usize)
    };
    let Some(parsed) = parse_dynamic_text(bytes, &*words) else {
        return fallback;
    };
    let mut answer = fallback;
    if let Some(field) = object_field(parsed, key) {
        if let Ok(node) = of_kind(field.bits, DYNAMIC) {
            let inner = (*node).payload;
            if inner.owned == 0 {
                let w = &*words;
                if read((*node).data.cast::<[u64; 4]>()) == w.int {
                    answer = inner.bits as u32 as i32;
                }
            }
        }
    }
    release(parsed);
    answer
}

/// `mn_json_object_text(src, len, key, klen, fb, fblen, out_ptr, out_len,
/// words) -> i32`: the text field of a JSON object materialized as one owned
/// buffer (a fresh allocation), or the fallback text copied the same way.
#[no_mangle]
pub unsafe extern "system" fn mn_json_object_text(
    src: *const u8,
    len: i32,
    key: *const u8,
    klen: i32,
    fb: *const u8,
    fblen: i32,
    out_ptr: *mut u64,
    out_len: *mut i32,
    words: *const JsonWords,
) -> i32 {
    status((|| {
        if len < 0 || klen < 0 || fblen < 0 || words.is_null() {
            return Err(INVALID);
        }
        let slice = |ptr: *const u8, n: i32| -> Result<&[u8], i32> {
            if n == 0 {
                Ok(&[])
            } else if ptr.is_null() {
                Err(INVALID)
            } else {
                Ok(core::slice::from_raw_parts(ptr, n as usize))
            }
        };
        let bytes = slice(src, len)?;
        let key = slice(key, klen)?;
        let fallback = slice(fb, fblen)?;
        let mut parsed = None;
        let mut chosen: Option<&[u8]> = None;
        if let Some(value) = parse_dynamic_text(bytes, &*words) {
            parsed = Some(value);
            if let Some(field) = object_field(value, key) {
                if let Ok(node) = of_kind(field.bits, DYNAMIC) {
                    let inner = (*node).payload;
                    if let Ok(text) = of_kind(inner.bits, TEXT) {
                        chosen = Some(node_bytes(text));
                    }
                }
            }
        }
        let chosen = chosen.unwrap_or(fallback);
        let mut actual = 0;
        let data = ac_rt_own_from_lit(chosen.as_ptr(), chosen.len() as i32, &mut actual);
        if let Some(value) = parsed {
            release(value);
        }
        if actual < 0 {
            return Err(if actual == ac_text_runtime::ERR_CANCELLED {
                CANCELLED
            } else {
                RESOURCE
            });
        }
        write(out_ptr, data as u64);
        write(out_len, actual);
        Ok(())
    })())
}

/// `mn_json_number_f32(bits, out, words) -> i32`: a finite `f32` out of a
/// numeric dynamic value; anything else is a named refusal.
#[no_mangle]
pub unsafe extern "system" fn mn_json_number_f32(
    bits: u64,
    out: *mut f32,
    words: *const JsonWords,
) -> i32 {
    if words.is_null() {
        return INVALID;
    }
    status((|| {
        let value = dynamic_value(bits, &*words)?;
        let v = match value {
            Val::Int(v) => v as f32,
            Val::Float32(v) => v,
            Val::Float(v) => v as f32,
            _ => return Err(INVALID),
        };
        if !v.is_finite() {
            return Err(INVALID);
        }
        write(out, v);
        Ok(())
    })())
}

#[cfg(all(test, feature = "static-host"))]
mod frame_tests {
    use super::*;

    #[test]
    fn captures_exact_fit_and_counts_whole_overflow() {
        let mut frame = InlineFrame { bytes: [0; 1024], len: 0 };
        frame.put(&[42; 1023]).unwrap();
        frame.put(b"!").unwrap();
        assert_eq!(frame.len, 1024);
        assert_eq!(frame.bytes[1023], b'!');
        frame.put(b"overflow").unwrap();
        frame.put(b"tail").unwrap();
        assert_eq!(frame.len, 1036);
        assert_eq!(frame.bytes[1023], b'!');
        assert!(frame.bytes.get(..frame.len).is_none());
    }

    #[test]
    fn inline_escaping_matches_bounded_writer() {
        let mut frame = InlineFrame { bytes: [0; 1024], len: 0 };
        let mut data = [0; 128];
        let mut writer = Writer { out: &mut data, at: 0 };
        let text = "a中文🧭\n\r\t\0\\\"";
        escaped(text.as_bytes(), &mut frame).unwrap();
        escaped(text.as_bytes(), &mut writer).unwrap();
        assert_eq!(&frame.bytes[..frame.len], &writer.out[..writer.at]);
    }
}
