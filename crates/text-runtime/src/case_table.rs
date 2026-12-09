//! PLAN-1170 T-05: the `av.text.case/1` uppercase
//! helper — the PURE half (table + mapping, no `super` dependency, so a host
//! test can include this file verbatim and compare against
//! `char::to_uppercase`). The ABI wrapper is `text_case.rs`.
//!
//! Unicode COVERAGE (exact, not a subset): the FULL Unicode uppercase
//! mapping as implemented by the host toolchain's `char::to_uppercase`
//! (rustc 1.98.0) — the very reference the AV interpreter applies at
//! `av-core/src/av.rs` (`text.chars().flat_map(char::to_uppercase)`).
//! `generated/upper_table.inc` was produced by sweeping every scalar
//! 0..=0x10FFFF and recording each scalar whose uppercase form differs: 1580
//! entries, 102 of them multi-character expansions (ß→SS, ﬀ→FF, ﬃ→FFI,
//! ŉ→ʼN, ǰ→J̌, Greek ΐ → Ϊ́, ...). Every scalar absent from the table maps
//! to itself. There is no ASCII/Latin-1-only shortcut and no corpus special
//! case: the row `av.parity.1088.uppercase-unicode-view` needs ß→SS, é→É,
//! ω→Ω and ﬃ→FFI, all ordinary table rows.

#[path = "generated/upper_table.inc"]
mod table;

// PLAN-1097 T-03d: the lowercase mirror. `av-core/src/av.rs:6910` applies
// `text.to_lowercase()`, i.e. `str::to_lowercase` — per-scalar
// `char::to_lowercase` WITH the language-independent Final_Sigma rule (a
// `Σ` becomes `ς` when preceded by a cased scalar and not followed by one,
// skipping Case_Ignorable runes). Two scalar tables cannot express that, so
// `generated/lower_table.inc` also carries the two derived property sets.
#[path = "generated/lower_table.inc"]
mod lower_table;

#[path = "generated/sigma_tables.inc"]
mod sigma_table;

/// Decode the scalar at byte `at` of a STRICT UTF-8 `text`; `(scalar,
/// width)`, `None` on malformed input (stray continuation, overlong,
/// surrogate, above U+10FFFF, truncated tail).
pub fn next_scalar(text: &[u8], at: usize) -> Option<(u32, usize)> {
    let first = *text.get(at)?;
    let (width, mut cp) = match first {
        0x00..=0x7F => return Some((u32::from(first), 1)),
        0xC2..=0xDF => (2, u32::from(first) & 0x1F),
        0xE0..=0xEF => (3, u32::from(first) & 0x0F),
        0xF0..=0xF4 => (4, u32::from(first) & 0x07),
        // 0x80..=0xC1 (continuation, overlong lead) and 0xF5..=0xFF
        _ => return None,
    };
    for k in 1..width {
        let b = *text.get(at + k)?;
        if b & 0xC0 != 0x80 {
            return None;
        }
        cp = (cp << 6) | u32::from(b & 0x3F);
    }
    match width {
        2 if cp < 0x80 => None,
        3 if cp < 0x800 || (0xD800..=0xDFFF).contains(&cp) => None,
        4 if cp < 0x10000 || cp > 0x10FFFF => None,
        _ => Some((cp, width)),
    }
}

/// The uppercase form of `cp` (its own UTF-8 when unmapped). `scratch`
/// receives a self-mapped scalar; the answer borrows it.
pub fn uppercase(cp: u32, scratch: &mut [u8; 4]) -> &[u8] {
    match table::UPPER.binary_search_by(|(key, _)| key.cmp(&cp)) {
        Ok(index) => table::UPPER[index].1,
        Err(_) => {
            let width = if cp < 0x80 {
                scratch[0] = cp as u8;
                1
            } else if cp < 0x800 {
                scratch[0] = 0xC0 | (cp >> 6) as u8;
                scratch[1] = 0x80 | (cp & 0x3F) as u8;
                2
            } else if cp < 0x10000 {
                scratch[0] = 0xE0 | (cp >> 12) as u8;
                scratch[1] = 0x80 | ((cp >> 6) & 0x3F) as u8;
                scratch[2] = 0x80 | (cp & 0x3F) as u8;
                3
            } else {
                scratch[0] = 0xF0 | (cp >> 18) as u8;
                scratch[1] = 0x80 | ((cp >> 12) & 0x3F) as u8;
                scratch[2] = 0x80 | ((cp >> 6) & 0x3F) as u8;
                scratch[3] = 0x80 | (cp & 0x3F) as u8;
                4
            };
            &scratch[..width]
        }
    }
}

/// Byte length of the uppercase form of strict UTF-8 `text`; `None` on
/// malformed input or a result above the runtime's i32 length domain.
pub fn upper_len(text: &[u8]) -> Option<usize> {
    let mut scratch = [0u8; 4];
    let mut total = 0usize;
    let mut at = 0usize;
    while at < text.len() {
        let (cp, width) = next_scalar(text, at)?;
        at += width;
        total = total.checked_add(uppercase(cp, &mut scratch).len())?;
    }
    if total > i32::MAX as usize {
        return None;
    }
    Some(total)
}

/// Write the uppercase form of strict UTF-8 `text` into `out`; the byte
/// length written, `None` on malformed input (the caller sizes `out` with
/// `upper_len` first, so a short buffer is not an outcome there).
pub fn upper_into(text: &[u8], out: &mut [u8]) -> Option<usize> {
    let mut scratch = [0u8; 4];
    let mut n = 0usize;
    let mut at = 0usize;
    while at < text.len() {
        let (cp, width) = next_scalar(text, at)?;
        at += width;
        let mapped = uppercase(cp, &mut scratch);
        let room = out.get_mut(n..)?;
        if room.len() < mapped.len() {
            return None;
        }
        room[..mapped.len()].copy_from_slice(mapped);
        n += mapped.len();
    }
    Some(n)
}

// ---- PLAN-1097 T-03d: the lowercase half -------------------------------

/// The CAPITAL SIGMA and the two small forms (`Σ`, `ς`, `σ`).
const SIGMA: u32 = 0x03A3;
const FINAL_SIGMA_UTF8: [u8; 2] = [0xCF, 0x82];
const MEDIAL_SIGMA_UTF8: [u8; 2] = [0xCF, 0x83];

fn in_table(table: &[u32], cp: u32) -> bool {
    table.binary_search(&cp).is_ok()
}

/// The lowercase form of `cp` (its own UTF-8 when unmapped), ignoring the
/// Final_Sigma context; `scratch` receives a self-mapped scalar.
pub fn lowercase_one(cp: u32, scratch: &mut [u8; 4]) -> &[u8] {
    match lower_table::LOWER.binary_search_by(|(key, _)| key.cmp(&cp)) {
        Ok(index) => lower_table::LOWER[index].1,
        Err(_) => {
            let width = if cp < 0x80 {
                scratch[0] = cp as u8;
                1
            } else if cp < 0x800 {
                scratch[0] = 0xC0 | (cp >> 6) as u8;
                scratch[1] = 0x80 | (cp & 0x3F) as u8;
                2
            } else if cp < 0x10000 {
                scratch[0] = 0xE0 | (cp >> 12) as u8;
                scratch[1] = 0x80 | ((cp >> 6) & 0x3F) as u8;
                scratch[2] = 0x80 | (cp & 0x3F) as u8;
                3
            } else {
                scratch[0] = 0xF0 | (cp >> 18) as u8;
                scratch[1] = 0x80 | ((cp >> 12) & 0x3F) as u8;
                scratch[2] = 0x80 | ((cp >> 6) & 0x3F) as u8;
                scratch[3] = 0x80 | (cp & 0x3F) as u8;
                4
            };
            &scratch[..width]
        }
    }
}

/// The lowercase form of `cp` under the Final_Sigma rule: a capital sigma
/// is final (`ς`) when a Cased scalar precedes it (with only Case_Ignorable
/// runes in between) and no Cased scalar follows it (`before`) — both halves
/// of the rule, or `AΣΣ` would lowercase its first sigma. Same width either
/// way, so the sizing pass may ignore the distinction.
fn lowercase_at(cp: u32, before: Option<u32>, cased_after: bool, scratch: &mut [u8; 4]) -> &[u8] {
    if cp == SIGMA {
        // Final_Sigma = preceded by Cased (skipping Case_Ignorable) AND NOT
        // followed by Cased (skipping Case_Ignorable).
        let is_final =
            before.is_some_and(|prev| in_table(&sigma_table::CASED, prev)) && !cased_after;
        return if is_final {
            &FINAL_SIGMA_UTF8
        } else {
            &MEDIAL_SIGMA_UTF8
        };
    }
    lowercase_one(cp, scratch)
}

/// Is the next non-Case_Ignorable scalar at or after `at` a Cased one?
/// The forward half of the Final_Sigma rule; a malformed tail answers
/// `false` (the caller's own `next_scalar` pass reports the malformed input).
fn cased_follows(text: &[u8], at: usize) -> bool {
    let mut cursor = at;
    while let Some((cp, width)) = next_scalar(text, cursor) {
        if in_table(&sigma_table::CASE_IGNORABLE, cp) {
            cursor += width;
            continue;
        }
        return in_table(&sigma_table::CASED, cp);
    }
    false
}

/// Byte length of the lowercase form of strict UTF-8 `text`; `None` on
/// malformed input or a result above the runtime's i32 length domain.
pub fn lower_len(text: &[u8]) -> Option<usize> {
    let mut scratch = [0u8; 4];
    let mut total = 0usize;
    let mut at = 0usize;
    while at < text.len() {
        let (cp, width) = next_scalar(text, at)?;
        at += width;
        total = total.checked_add(lowercase_one(cp, &mut scratch).len())?;
    }
    if total > i32::MAX as usize {
        return None;
    }
    Some(total)
}

/// Write the lowercase form of strict UTF-8 `text` into `out`; the byte
/// length written, `None` on malformed input (the caller sizes `out` with
/// `lower_len` first, so a short buffer is not an outcome there).
pub fn lower_into(text: &[u8], out: &mut [u8]) -> Option<usize> {
    let mut scratch = [0u8; 4];
    let mut n = 0usize;
    let mut at = 0usize;
    // The rune before `at`, skipping Case_Ignorable ones — the Final_Sigma
    // "preceded by Cased" test. `None` at the start of the text, and reset
    // to `None` by any non-ignorable, non-cased scalar.
    let mut before: Option<u32> = None;
    while at < text.len() {
        let (cp, width) = next_scalar(text, at)?;
        at += width;
        let mapped = lowercase_at(cp, before, cased_follows(text, at), &mut scratch);
        let room = out.get_mut(n..)?;
        if room.len() < mapped.len() {
            return None;
        }
        room[..mapped.len()].copy_from_slice(mapped);
        n += mapped.len();
        if !in_table(&sigma_table::CASE_IGNORABLE, cp) {
            before = if in_table(&sigma_table::CASED, cp) {
                Some(cp)
            } else {
                None
            };
        }
    }
    Some(n)
}
