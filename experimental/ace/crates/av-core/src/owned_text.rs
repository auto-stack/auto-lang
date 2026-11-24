//! Owned-text arena and UTF-8 text operations (PLAN-821, Design44 §4.1/§7).
//!
//! The arena is the OBSERVATION ledger of owned Str buffers: every
//! allocation takes an id (monotonic, creation order), and the final
//! release of a buffer (last `StrHandle` drop) appends a free event with
//! the buffer's id — the V-04 "逆创建序唯一 drop" and V-01 "宿主 release
//! 后 live=0" oracles read these sequences; nothing is reaped.
//!
//! Execution-side helpers here are pure byte/scalar logic (774's UTF-8 /
//! Unicode-scalar-index rules); frame-rooted view resolution lives with
//! the executor (`av.rs`) which owns the frame table.

use crate::contract::{StrHandle, StrView, TrapKind};

/// One allocation-ledger event (pure data; the arena owns the sequences).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AllocEvent {
    pub id: u64,
    pub bytes: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FreeEvent {
    pub id: u64,
    pub bytes: usize,
}

/// The shared ledger core. One instance per execution (created by the
/// executor); handles carry a clone of the `Rc` so host-side releases
/// after `execute` returns still report here.
#[derive(Debug, Default)]
pub struct ArenaCore {
    next_id: u64,
    pub allocs: Vec<AllocEvent>,
    pub frees: Vec<FreeEvent>,
    /// Ids of buffers currently alive (inserted on alloc, removed on the
    /// free report) — `live` is its length.
    live_ids: std::collections::BTreeSet<u64>,
    /// PLAN-821 V-03/V-07 accounting: every ATTEMPT counts (successful or
    /// not); `fault_at` (test-only) fails the Nth attempt BEFORE any
    /// buffer exists — attempt recorded, successful_alloc unchanged.
    pub attempts: u64,
    pub fault_at: Option<u64>,
    /// PLAN-919: optional observer of every free report (the lifecycle
    /// channel orders buffer frees against slot events). `None` in every
    /// path that did not enable observation — zero behavior change.
    pub free_hook: Option<FreeHook>,
}

/// A cloneable free-report observer (`(id, bytes)`); the arena never
/// reads anything back from it.
#[derive(Clone)]
pub struct FreeHook(pub std::rc::Rc<dyn Fn(u64, usize)>);

impl std::fmt::Debug for FreeHook {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("FreeHook(..)")
    }
}

impl ArenaCore {
    /// Report the final release of buffer `id` (called from
    /// `StrHandle::drop` while the payload is still readable).
    pub fn report_free(core: &std::rc::Rc<std::cell::RefCell<Self>>, id: u64, bytes: usize) {
        let hook = {
            let mut g = core.borrow_mut();
            g.frees.push(FreeEvent { id, bytes });
            g.live_ids.remove(&id);
            g.free_hook.clone()
        };
        // The hook runs OUTSIDE the ledger borrow: it only appends to the
        // (separate) lifecycle log, never touches the arena.
        if let Some(h) = hook {
            (h.0)(id, bytes);
        }
    }
}

/// The per-execution owned-text arena handle.
#[derive(Clone, Debug, Default)]
pub struct StrArena {
    core: std::rc::Rc<std::cell::RefCell<ArenaCore>>,
}

impl StrArena {
    pub fn new() -> Self {
        StrArena {
            core: std::rc::Rc::new(std::cell::RefCell::new(ArenaCore::default())),
        }
    }

    /// Allocate one owned buffer; the ledger records the attempt AND the
    /// success (V-07: 预算前拒的申请 attempt=0 在预算层; allocator 故障
    /// 注入 attempt 存在但 successful_alloc=0 由调用层区分).
    pub fn alloc(&self, bytes: &[u8]) -> StrHandle {
        self.try_alloc(bytes)
            .expect("the fault seam is test-only; production arenas never configure it")
    }

    /// Number of owned buffers currently alive.
    pub fn live(&self) -> usize {
        self.core.borrow().live_ids.len()
    }

    /// PLAN-919: install the free-report observer (lifecycle channel).
    pub fn set_free_hook(&self, hook: FreeHook) {
        self.core.borrow_mut().free_hook = Some(hook);
    }

    /// Test-only fault seam (V-03/V-07): fail the Nth allocation ATTEMPT.
    pub fn set_fault_at(&self, n: u64) {
        self.core.borrow_mut().fault_at = Some(n);
    }

    /// Allocation attempts so far (successful or faulted).
    pub fn attempts(&self) -> u64 {
        self.core.borrow().attempts
    }

    /// Successful allocations so far.
    pub fn successful_allocs(&self) -> usize {
        self.core.borrow().allocs.len()
    }

    /// Fallible allocation: the Nth attempt (when configured) fails with
    /// the attempt number — no buffer, no ledger entry, nothing
    /// half-committed (V-03: attempt exists, successful_alloc unchanged).
    pub fn try_alloc(&self, bytes: &[u8]) -> Result<StrHandle, u64> {
        self.try_alloc_from(bytes.len(), || bytes.to_vec().into_boxed_slice())
    }

    pub(crate) fn try_alloc_boxed(&self, bytes: Box<[u8]>) -> Result<StrHandle, u64> {
        self.try_alloc_from(bytes.len(), || bytes)
    }

    fn try_alloc_from(
        &self,
        len: usize,
        make_bytes: impl FnOnce() -> Box<[u8]>,
    ) -> Result<StrHandle, u64> {
        let mut g = self.core.borrow_mut();
        g.attempts += 1;
        if g.fault_at == Some(g.attempts) {
            return Err(g.attempts);
        }
        let id = g.next_id;
        g.next_id += 1;
        g.allocs.push(AllocEvent {
            id,
            bytes: len,
        });
        g.live_ids.insert(id);
        let core = std::rc::Rc::clone(&self.core);
        drop(g);
        Ok(StrHandle::attached(id, make_bytes(), core))
    }

    /// PLAN-822: fallible LIST buffer allocation over the same ledger
    /// (the attempt/fault/success accounting is shared with Str; `bytes`
    /// records the element count).
    /// F822-R13-01: split open — `list_alloc_attempt` reserves the
    /// fault seam BEFORE any elements change hands (on an injected fault
    /// the caller keeps ownership, so the collected elements release
    /// through the explicit cleanup worklist instead of the recursive
    /// drop glue inside this module's call frame); `alloc_list_after_
    /// attempt` is the post-attempt mint.
    pub fn list_alloc_attempt(&self) -> Result<(), u64> {
        let mut g = self.core.borrow_mut();
        g.attempts += 1;
        if g.fault_at == Some(g.attempts) {
            return Err(g.attempts);
        }
        Ok(())
    }

    /// The post-attempt mint — `list_alloc_attempt` already said Ok.
    pub fn alloc_list_after_attempt(
        &self,
        elems: Vec<crate::contract::Value>,
        reserve_cap: usize,
    ) -> crate::contract::ListHandle {
        let mut g = self.core.borrow_mut();
        let id = g.next_id;
        g.next_id += 1;
        g.allocs.push(AllocEvent {
            id,
            bytes: elems.len(),
        });
        g.live_ids.insert(id);
        let core = std::rc::Rc::clone(&self.core);
        drop(g);
        let handle = crate::contract::ListHandle::attached(id, elems, core);
        {
            let mut buf = handle.rc.borrow_mut();
            buf.cap = buf.cap.max(reserve_cap as u32);
        }
        handle
    }

    pub fn try_alloc_list(
        &self,
        elems: Vec<crate::contract::Value>,
        reserve_cap: usize,
    ) -> Result<crate::contract::ListHandle, u64> {
        self.list_alloc_attempt()?;
        Ok(self.alloc_list_after_attempt(elems, reserve_cap))
    }

    /// The full allocation event sequence (creation order).
    pub fn alloc_events(&self) -> Vec<AllocEvent> {
        self.core.borrow().allocs.clone()
    }

    /// The full free event sequence (release order — the LIFO oracle).
    pub fn free_events(&self) -> Vec<FreeEvent> {
        self.core.borrow().frees.clone()
    }
}

// ---------------------------------------------------------------------------
// UTF-8 / Unicode-scalar rules (774 frozen semantics)
// ---------------------------------------------------------------------------

/// Decode the scalar values of a UTF-8 byte slice (`char_at`/`len` domain
/// is Unicode scalars, never bytes/graphemes). Iterative, no host recursion.
pub fn scalars(bytes: &[u8]) -> Vec<char> {
    std::str::from_utf8(bytes)
        .map(|s| s.chars().collect())
        .unwrap_or_default()
}

/// Resolve `[start, end)` scalar indices onto `bytes` to a byte range.
/// `None` = out-of-domain (negative-shaped values are rejected by
/// verification as i32 args; runtime bounds are checked here): `end > len`
/// or `start > end` is a runtime `av.trap.str-index`.
pub fn scalar_range_to_bytes(
    bytes: &[u8],
    start: i32,
    end: i32,
) -> Result<(usize, usize), TrapKind> {
    let chars = scalars(bytes);
    let n = chars.len() as i32;
    if start < 0 || end < 0 || end > n || start > end {
        return Err(TrapKind::StrIndex);
    }
    let mut byte_start = 0usize;
    for (i, c) in chars.iter().enumerate() {
        if i as i32 == start {
            break;
        }
        byte_start += c.len_utf8();
    }
    let mut byte_end = byte_start;
    for (i, c) in chars.iter().enumerate().skip(start as usize) {
        if i as i32 == end {
            break;
        }
        byte_end += c.len_utf8();
    }
    Ok((byte_start, byte_end))
}

/// The scalar at index `i` (Unicode-scalar indexing, 774: `A中😀` = 0/1/2).
pub fn char_at(bytes: &[u8], index: i32) -> Result<char, TrapKind> {
    let chars = scalars(bytes);
    if index < 0 || index as usize >= chars.len() {
        return Err(TrapKind::StrIndex);
    }
    Ok(chars[index as usize])
}

/// The number of Unicode scalars in `bytes` (0 for invalid UTF-8) — the
/// same domain as [`scalars`], without materializing it.
pub fn scalar_len(bytes: &[u8]) -> usize {
    std::str::from_utf8(bytes).map_or(0, |s| s.chars().count())
}

thread_local! {
    /// Observation counter: bytes stepped by every [`TextScan::seek`] on this
    /// thread (read with [`scan_bytes_walked`]). Like the arena ledger it
    /// only reports; nothing branches on it.
    static SCAN_BYTES_WALKED: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Bytes stepped by all storage-cursor seeks on this thread since the last
/// [`reset_scan_walked`].
pub fn scan_bytes_walked() -> u64 {
    SCAN_BYTES_WALKED.with(std::cell::Cell::get)
}

/// Zero the seek observation counter.
pub fn reset_scan_walked() {
    SCAN_BYTES_WALKED.with(|c| c.set(0));
}

/// PLAN-1132: the reusable scalar→byte traversal state of ONE text storage
/// (owned `StrBuf` and a constant's static bytes). It holds the last
/// boundary a seek landed on, so a forward read pays only the distance from
/// the previous one instead of re-decoding the whole text; a backward read
/// restarts from the top. Fixed size, no allocation, dies with the storage
/// (never charged: it is not an arena buffer), and valid only while the
/// storage bytes are unchanged — both storages are immutable after mint.
#[derive(Debug)]
pub struct TextScan {
    /// `(scalar index, byte offset)` of the last boundary visited.
    cursor: std::cell::Cell<(u32, u32)>,
    /// Lazily cached UTF-8 validity of the storage bytes.
    utf8: std::cell::Cell<Option<bool>>,
    /// Lazily cached `(scalar count, byte length)` at the end of the text.
    len: std::cell::Cell<Option<(u32, u32)>>,
}

impl Default for TextScan {
    fn default() -> Self {
        Self::new()
    }
}

impl TextScan {
    pub const fn new() -> Self {
        TextScan {
            cursor: std::cell::Cell::new((0, 0)),
            utf8: std::cell::Cell::new(None),
            len: std::cell::Cell::new(None),
        }
    }

    fn valid_utf8(&self, bytes: &[u8]) -> bool {
        if self.utf8.get().is_none() {
            self.utf8.set(Some(std::str::from_utf8(bytes).is_ok()));
        }
        self.utf8.get() == Some(true)
    }

    /// The scalar count of `bytes` (`None` for invalid UTF-8), decoded at
    /// most once per storage.
    pub fn scalar_len(&self, bytes: &[u8]) -> Option<u32> {
        if !self.valid_utf8(bytes) {
            return None;
        }
        Some(self.end_of(bytes).0)
    }

    /// `end_of` with the validity check already done: walk to the byte end
    /// once and remember it (a backward seek may move the cursor off it).
    fn end_of(&self, bytes: &[u8]) -> (u32, u32) {
        if let Some(end) = self.len.get() {
            return end;
        }
        let mut byte = self.cursor.get().1 as usize;
        let mut scalar = self.cursor.get().0;
        while let Some(&b) = bytes.get(byte) {
            byte += scalar_width(b);
            scalar += 1;
        }
        self.len.set(Some((scalar, bytes.len() as u32)));
        (scalar, bytes.len() as u32)
    }

    /// Byte offset of scalar boundary `index` (`index` may equal the
    /// scalar count, giving the byte length). `None` when the storage is
    /// not valid UTF-8 or `index` is past the end — the caller then keeps
    /// the legacy helper for its exact diagnostic.
    pub fn seek(&self, bytes: &[u8], index: u32) -> Option<usize> {
        if !self.valid_utf8(bytes) {
            return None;
        }
        let (cursor_scalar, cursor_byte) = self.cursor.get();
        // A backward read pays the shorter of the two distances: stepping
        // back from the cursor (adjacent windows overlap by a scalar or
        // two) or restarting from the top.
        let (mut scalar, mut byte, backward) = if index >= cursor_scalar {
            (cursor_scalar, cursor_byte as usize, false)
        } else if cursor_scalar - index <= index {
            (cursor_scalar, cursor_byte as usize, true)
        } else {
            (0, 0, false)
        };
        let from = byte;
        if backward {
            while scalar > index {
                let mut lead = byte - 1;
                while bytes[lead] & 0xC0 == 0x80 {
                    lead -= 1;
                }
                byte = lead;
                scalar -= 1;
            }
        } else {
            while scalar < index {
                match bytes.get(byte) {
                    Some(&b) => byte += scalar_width(b),
                    None => break,
                }
                scalar += 1;
            }
        }
        SCAN_BYTES_WALKED.with(|c| c.set(c.get() + byte.abs_diff(from) as u64));
        self.cursor.set((scalar, byte as u32));
        // Valid UTF-8 always lands on the byte end; a shorter walk ran out
        // of scalars, which `end_of` then remembers.
        if scalar < index {
            self.len.set(Some((scalar, bytes.len() as u32)));
            return None;
        }
        Some(byte)
    }
}

/// The UTF-8 encoded width of a scalar from its lead byte (1 for every
/// continuation byte, which the walk never lands on in valid UTF-8).
fn scalar_width(lead: u8) -> usize {
    match lead {
        0x00..=0x7F => 1,
        0xC0..=0xDF => 2,
        0xE0..=0xEF => 3,
        _ => 4,
    }
}

/// Materialize the byte slice a view denotes over `bytes`. The scalar
/// range is re-projected here so a stored view is just (source, range).
pub fn view_bytes<'a>(bytes: &'a [u8], view: &StrView) -> Result<&'a [u8], TrapKind> {
    let (s, e) = scalar_range_to_bytes(bytes, view.start as i32, view.end as i32)?;
    Ok(&bytes[s..e])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arena_records_lifo_release() {
        let a = StrArena::new();
        let h1 = a.alloc(b"auto");
        let h2 = a.alloc(b"lang");
        assert_eq!(a.live(), 2);
        drop(h2);
        drop(h1);
        assert_eq!(a.live(), 0);
        assert_eq!(
            a.free_events(),
            vec![FreeEvent { id: 1, bytes: 4 }, FreeEvent { id: 0, bytes: 4 },]
        );
    }

    #[test]
    fn shared_handle_releases_once_at_last_owner() {
        let a = StrArena::new();
        let h = a.alloc(b"x");
        let shared = h.clone();
        drop(h);
        assert_eq!(a.live(), 1, "one owner still alive");
        drop(shared);
        assert_eq!(a.live(), 0);
    }

    #[test]
    fn scalar_rules_follow() {
        // "A中😀": len=3 scalars, len_bytes=8; slice [1,3) = "中😀".
        let bytes = "A中😀".as_bytes();
        assert_eq!(scalars(bytes).len(), 3);
        assert_eq!(bytes.len(), 8);
        assert_eq!(char_at(bytes, 1), Ok('中'));
        let (s, e) = scalar_range_to_bytes(bytes, 1, 3).unwrap();
        assert_eq!(&bytes[s..e], "中😀".as_bytes());
        assert!(scalar_range_to_bytes(bytes, 0, 4).is_err());
        assert!(scalar_range_to_bytes(bytes, 2, 1).is_err());
        // Composed scalar: e + U+0301 = 2 scalars (not a grapheme merge).
        assert_eq!(scalars("e\u{0301}".as_bytes()).len(), 2);
        assert_eq!(scalar_len("e\u{0301}".as_bytes()), 2);
        assert_eq!(scalar_len(b"\xff"), 0, "invalid UTF-8 has no scalars");
    }

    /// Every boundary of each text, reached from every other boundary in
    /// both directions — against `str`'s own boundary table.
    #[test]
    fn text_scan_seek_lands_on_str_boundaries_from_any_cursor() {
        for text in [
            "",
            "a",
            "ab",
            "A中😀e\u{301}",
            "中文字节中文字节",
            "😀😀😀",
            "e\u{301}e\u{301}",
        ] {
            let bytes = text.as_bytes();
            let scan = TextScan::new();
            let table: Vec<usize> = std::str::from_utf8(bytes)
                .unwrap()
                .char_indices()
                .map(|(offset, _)| offset)
                .chain(std::iter::once(bytes.len()))
                .collect();
            let count = table.len() - 1;
            assert_eq!(scan.scalar_len(bytes), Some(count as u32), "{text:?}");
            for cursor in 0..=count {
                for target in 0..=count {
                    assert_eq!(
                        scan.seek(bytes, cursor as u32),
                        Some(table[cursor]),
                        "{text:?} @{cursor}"
                    );
                    assert_eq!(
                        scan.seek(bytes, target as u32),
                        Some(table[target]),
                        "{text:?} {cursor}->{target}"
                    );
                }
            }
            assert_eq!(
                scan.seek(bytes, count as u32),
                Some(bytes.len()),
                "{text:?} end"
            );
            assert_eq!(
                scan.seek(bytes, count as u32 + 1),
                None,
                "{text:?} past end"
            );
            assert_eq!(scan.seek(bytes, u32::MAX), None, "{text:?} far past end");
        }
    }

    #[test]
    fn text_scan_state_belongs_to_one_storage_and_reports_its_steps() {
        // Same content, two owners: each walks its own cursor. A read pays
        // the shorter way round — one byte forward to restart is cheaper
        // than seven bytes back.
        let first = crate::contract::StrHandle::detached(Box::from("A中😀e".as_bytes()));
        let second = crate::contract::StrHandle::detached(Box::from("A中😀e".as_bytes()));
        reset_scan_walked();
        assert_eq!(first.scan().seek(first.bytes(), 3), Some(8), "A 中 😀");
        assert_eq!(first.scan().seek(first.bytes(), 1), Some(1));
        assert_eq!(
            scan_bytes_walked(),
            8 + 1,
            "forward 8 bytes, then a 1-byte restart"
        );
        assert_eq!(second.scan().seek(second.bytes(), 1), Some(1));
        assert_eq!(
            scan_bytes_walked(),
            8 + 1 + 1,
            "the other owner steps its own byte"
        );
        // An adjacent window steps back the short way: one scalar, 3 bytes.
        let long = crate::contract::StrHandle::detached(Box::from("中文字节中文字节".as_bytes()));
        assert_eq!(long.scan().seek(long.bytes(), 5), Some(15));
        reset_scan_walked();
        assert_eq!(
            long.scan().seek(long.bytes(), 4),
            Some(12),
            "one scalar back"
        );
        assert_eq!(scan_bytes_walked(), 3, "stepped back, not restarted");
        assert_eq!(long.scan().seek(long.bytes(), 6), Some(18));
        assert_eq!(scan_bytes_walked(), 3 + 6, "then on two scalars");
        // Far back, a restart is the shorter way again.
        reset_scan_walked();
        assert_eq!(long.scan().seek(long.bytes(), 1), Some(3));
        assert_eq!(scan_bytes_walked(), 3, "restarted from the top");
        reset_scan_walked();
        assert_eq!(scan_bytes_walked(), 0);
    }

    #[test]
    fn text_scan_refuses_invalid_utf8_storage() {
        let scan = TextScan::new();
        let bytes = b"A\xff\xfe";
        assert_eq!(scan.seek(bytes, 0), None);
        assert_eq!(scan.seek(bytes, 1), None);
        assert_eq!(scan.scalar_len(bytes), None);
        // The verdict is cached: a later valid text on the same state is
        // not re-admitted.
        assert_eq!(scan.seek("A中".as_bytes(), 1), None);
    }
}
