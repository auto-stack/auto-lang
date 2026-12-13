//! ABC wire codec v1 (PLAN-798 §5.2; layout frozen by `contract-decision.md`).
//!
//! A compact, self-describing little-endian byte format for the
//! `av.core-i32/1` profile — NOT a dump of the MIR Rust enums and NOT the
//! interchange format for any future public bytecode ABI. It carries
//! identity (version/profile flags), the module tables, per-function
//! slots/blocks/instructions/terminators, a diagnostics-only source-map
//! sidecar and an FNV-1a trailer.
//!
//! Decoding is pure structure: magic/version/profile/reserved checks,
//! checked length arithmetic, unknown opcode/sub-op rejection, bool
//! legality, index bounds and per-table quotas. Control-flow, initialization
//! and signature admission happen in [`crate::abc_verify`] AFTER decode —
//! an independently produced ABC input never skips verification because it
//! "came from this compiler".
//!
//! Paging: encode flushes ≤256 KiB pages; decode consumes pages. The
//! `AbcBytes` carrier keeps pages so large products stream instead of
//! double-buffering.

use crate::contract::{fnv1a64, ResourceKind};
use crate::mir::*;

// ---------------------------------------------------------------------------
// Wire identities (frozen)
// ---------------------------------------------------------------------------

pub const ABC_MAGIC: &[u8; 4] = b"AVAB";
/// 2 (F798-R12-03): the kind-bit generation. Version 1 artifacts carry no
/// `FLAG_IS_UNIT` and are a DIFFERENT format generation — decoding one as
/// the current wire would silently relabel a kind-less unit payload as a
/// complete module, so version 1 is an unsupported-version rejection, and
/// the cache keys/envelopes carry the /2 schema so old artifacts miss
/// deterministically instead of being read in place.
pub const ABC_VERSION: u16 = 2;
pub const ABC_PROFILE_CORE_I32: u16 = 1;

// PLAN-820 data wire (contract-decision §5): a SEPARATE magic family from
// AVAB. `ABC_DATA_MAGIC`/`ABC_DATA_VERSION`/`ABC_PROFILE_DATA` come from
// `contract`; neither generation decodes as the other.

// opcodes
pub const OP_CONST: u8 = 0x01;
pub const OP_COPY: u8 = 0x02;
pub const OP_BIN: u8 = 0x03;
pub const OP_UN: u8 = 0x04;
pub const OP_CALL: u8 = 0x05;
pub const OP_TRACE: u8 = 0x06;
/// PLAN-863: not admitted by any earlier wire family.
pub const OP_HOST_CALL: u8 = 0x35;
/// PLAN-1039: multi-arg value-returning platform I/O / memory call inside AVHC.
pub const OP_PLATFORM_CALL: u8 = 0x3C;
pub const OP_FOREIGN_CALL: u8 = 0x36;
/// PLAN-939 S06: FOREIGN_CALL + named callback targets (same payload with
/// the callback table between the argument slots and the declaration
/// JSON); 0x36 stays byte-identical for callback-free calls.
// PLAN-939 T-14 (rebase coexistence): 0x3A was CB's first number, but
// PLAN-961 (landed on master during the 939 window) assigned OP_CONV
// 0x3A — duplicate opcode constants silently shadow in the decode
// dispatch (CONV's arm won, desyncing the callback stream). CB moves to
// the next free opcode; stored caches re-encode per run (no persistent
// wire with the old number exists).
pub const OP_FOREIGN_CALL_CB: u8 = 0x3B;
pub const ABC_FOREIGN_MAGIC: [u8; 4] = *b"AVFI";
pub const ABC_FOREIGN_VERSION: u16 = 1;
pub const ABC_PROFILE_FOREIGN: u16 = 9;
pub const ABC_FOREIGN_SCHEMA: &str = "auto.abc.foreign-scalar/1";
// PLAN-964 object/dynamic opcodes (free slots after 0x36/0x3A/0x3B; 0x38/0x39
// are PLAN-960's GLOBAL_GET/SET and must not be reused).
pub const OP_OBJECT_SET: u8 = 0x37;
pub const OP_OBJECT_NEW: u8 = 0x3D;
pub const OP_OBJECT_GET: u8 = 0x3E;
pub const OP_TEXT_DISPLAY: u8 = 0x3F;
pub const OP_FIELD_GET: u8 = 0x07;
pub const OP_FIELD_SET: u8 = 0x08;
pub const OP_AGGREGATE: u8 = 0x09;
// PLAN-821 owned opcodes (avoiding the term ids 0x10..0x12).
pub const OP_CLONE: u8 = 0x0A;
pub const OP_MOVE: u8 = 0x0B;
pub const OP_VIEW: u8 = 0x0C;
pub const OP_MUTREF: u8 = 0x0D;
pub const OP_BORROW_END: u8 = 0x0E;
pub const OP_DROP: u8 = 0x0F;
pub const OP_STR_LEN: u8 = 0x13;
pub const OP_STR_LEN_BYTES: u8 = 0x14;
pub const OP_STR_CHAR_AT: u8 = 0x15;
pub const OP_STR_SLICE: u8 = 0x16;
pub const OP_STR_CONCAT: u8 = 0x17;
pub const OP_STR_TO_OWNED: u8 = 0x18;
/// PLAN-975 B1: `c.to(Str)` char materialization (first free slot
/// after the 0x40..0x4B block).
pub const OP_STR_FROM_CHAR: u8 = 0x4C;
pub const OP_STR_CMP: u8 = 0x19;
pub const OP_CHAR_TO_CODEPOINT: u8 = 0x1A;
pub const OP_CHAR_FROM_CODEPOINT: u8 = 0x1B;
/// R2-F08' write-back machinery (owned only).
pub const OP_FIELD_MOVE: u8 = 0x1C;
// PLAN-822 collections opcodes (contract-decision §3; 0x1D..0x2B).
pub const OP_LIST_NEW: u8 = 0x1D;
pub const OP_LIST_LEN: u8 = 0x1E;
pub const OP_LIST_CAP: u8 = 0x1F;
pub const OP_LIST_GET: u8 = 0x20;
pub const OP_LIST_PUSH: u8 = 0x21;
pub const OP_LIST_INSERT: u8 = 0x22;
pub const OP_LIST_SET: u8 = 0x23;
pub const OP_LIST_REMOVE: u8 = 0x24;
pub const OP_LIST_FIELD_GET: u8 = 0x25;
pub const OP_LIST_FIELD_SET: u8 = 0x26;
/// PLAN-105 W105: non-destructive owned-Str element field view.
pub const OP_LIST_FIELD_VIEW: u8 = 0x57;
/// PLAN-1355: ARRAY_NEW (arrays generation only): `dst: u32`,
/// `array_ty: u32`, `count: u32`, then `count` element slots.
pub const OP_ARRAY_NEW: u8 = 0x5A;
// The original collections-only encoding can still be read. Mixed families
// have always reserved this byte for OBJECT_SET.
const OP_LIST_FIELD_VIEW_COLLECTIONS_V3: u8 = 0x37;
pub const OP_VARIANT_PACK: u8 = 0x27;
pub const OP_VARIANT_DISC: u8 = 0x28;
pub const OP_VARIANT_GUARD: u8 = 0x29;
pub const OP_VARIANT_PROJECT: u8 = 0x2A;
pub const OP_VARIANT_SWITCH: u8 = 0x2B;
// PLAN-822 R2 index-place opcodes (review F822-R2-02).
pub const OP_LIST_PLACE: u8 = 0x2C;
pub const OP_PLACE_GET: u8 = 0x2D;
pub const OP_PLACE_SET: u8 = 0x2E;
// PLAN-823 closure opcodes (contract-decision r2 §2.2 core-owner registry).
pub const OP_CREATE_CLOSURE: u8 = 0x32;
pub const OP_CALL_CLOSURE: u8 = 0x33;
pub const OP_ENV_GET: u8 = 0x34;

/// PLAN-823 T-03: the capture-mode tag inside the v5 CREATE_CLOSURE
/// payload (0=move / 1=clone / 2=borrow / r8 3=move_from_env / PLAN-909
/// 4=shared). The v5 wire version is unchanged: a pre-909 decoder meets
/// tag 4 and rejects the payload by the unknown-tag rule below instead of
/// guessing a meaning.
fn capture_kind_code(k: crate::mir::CaptureKind) -> u8 {
    match k {
        crate::mir::CaptureKind::Move => 0,
        crate::mir::CaptureKind::Clone => 1,
        crate::mir::CaptureKind::Borrow => 2,
        crate::mir::CaptureKind::MoveFromEnv => 3,
        crate::mir::CaptureKind::Shared => 4,
    }
}

/// r8 env contract: the declared env layout on a function record / a
/// closure-binding import (flag + count + type indices).
fn write_env_decl(w: &mut PageWriter, env: &Option<Vec<u32>>) {
    match env {
        None => put_u8(w, 0),
        Some(layout) => {
            put_u8(w, 1);
            put_u8(w, layout.len() as u8);
            for t in layout {
                put_u32(w, *t);
            }
        }
    }
}

fn read_env_decl(
    c: &mut Cursor,
    mut admit: impl FnMut(usize) -> Result<(), AbcDecodeError>,
) -> Result<Option<Vec<u32>>, AbcDecodeError> {
    match c.u8()? {
        0 => Ok(None),
        1 => {
            let n = c.u8()? as usize;
            if n > crate::contract::MAX_ENV_FIELDS {
                return Err(AbcDecodeError::fmt_err(
                    "abc.decode.arity",
                    format!(
                        "env declaration with {} fields, above the frozen {} cap",
                        n,
                        crate::contract::MAX_ENV_FIELDS
                    ),
                ));
            }
            admit(n * std::mem::size_of::<u32>())?;
            let mut v = Vec::with_capacity(n);
            for _ in 0..n {
                v.push(c.u32()?);
            }
            Ok(Some(v))
        }
        other => Err(AbcDecodeError::fmt_err(
            "abc.decode.env-decl",
            format!("unknown env-declaration flag {}", other),
        )),
    }
}

fn encode_callee(w: &mut PageWriter, callee: &crate::mir::CalleeRef) {
    match callee {
        crate::mir::CalleeRef::Func(idx) => {
            put_u8(w, 0);
            put_u32(w, *idx);
        }
        crate::mir::CalleeRef::Import(idx) => {
            put_u8(w, 1);
            put_u32(w, *idx);
        }
    }
}

fn decode_callee(c: &mut Cursor) -> Result<crate::mir::CalleeRef, AbcDecodeError> {
    match c.u8()? {
        0 => Ok(crate::mir::CalleeRef::Func(c.u32()?)),
        1 => Ok(crate::mir::CalleeRef::Import(c.u32()?)),
        other => Err(AbcDecodeError::fmt_err(
            "abc.decode.callee",
            format!("unknown callee discriminant {}", other),
        )),
    }
}

fn decode_capture_kind(b: u8) -> Result<crate::mir::CaptureKind, AbcDecodeError> {
    match b {
        0 => Ok(crate::mir::CaptureKind::Move),
        1 => Ok(crate::mir::CaptureKind::Clone),
        2 => Ok(crate::mir::CaptureKind::Borrow),
        3 => Ok(crate::mir::CaptureKind::MoveFromEnv),
        4 => Ok(crate::mir::CaptureKind::Shared),
        other => Err(AbcDecodeError::fmt_err(
            "abc.decode.arity",
            format!("unknown capture mode tag {}", other),
        )),
    }
}
// PLAN-824 dynamic-profile opcodes (contract-decision §6).
pub const OP_DYN_PACK: u8 = 0x2F;
pub const OP_DYN_IS: u8 = 0x30;
pub const OP_DYN_TAKE: u8 = 0x31;
/// PLAN-960: module global cell read/write.
pub const OP_GLOBAL_GET: u8 = 0x38;
pub const OP_GLOBAL_SET: u8 = 0x39;
pub const OP_STR_FIND: u8 = 0x4E;
pub const OP_STR_TRIM: u8 = 0x4F;
pub const OP_STR_UPPER: u8 = 0x53;
pub const OP_STR_LOWER: u8 = 0x59;
pub const OP_GLOBAL_TAKE: u8 = 0x4D;
pub const TERM_JUMP: u8 = 0x10;
pub const TERM_BRANCH: u8 = 0x11;
pub const TERM_RETURN: u8 = 0x12;
/// PLAN-965: language-level error unwind (`fail`/uncaught `.?`). `0x40` is the
/// next byte after the instruction space (`m2-dynamic` froze `0x3D`/`0x3E`/`0x3F`).
pub const TERM_LANG_FAIL: u8 = 0x40;
pub const TERM_INVOKE: u8 = 0x50;
pub const TERM_LANG_FAIL_AT: u8 = 0x51;
pub const TERM_RAISE: u8 = 0x52;

// PLAN-968: the scheduler operations — additive opcodes on the closures
// wire family (the 965 LANG_FAIL precedent: only the scheduler lowering
// emits them; stored closures-family caches never carry them).
pub const OP_SCHED_SPAWN: u8 = 0x41;
pub const OP_SCHED_SEND: u8 = 0x42;
pub const OP_SCHED_ASK: u8 = 0x43;
pub const OP_SCHED_REPLY: u8 = 0x44;
pub const OP_SCHED_STOP: u8 = 0x45;
pub const OP_SCHED_SLEEP: u8 = 0x46;
pub const OP_SCHED_AWAIT: u8 = 0x47;
pub const OP_SCHED_GO: u8 = 0x48;
pub const OP_SCHED_RECV: u8 = 0x49;
pub const OP_SCHED_PORT: u8 = 0x4A;
pub const OP_SCHED_STOPPING: u8 = 0x4B;
pub const OP_SCHED_FUTURE: u8 = 0x54;
pub const OP_SCHED_DETACH: u8 = 0x55;
pub const OP_SCHED_SINGLETON: u8 = 0x56;
/// PLAN-108（T-03b M1）：组件面 Http 效应调用（`http.client/1`）。
pub const OP_HTTP_CALL: u8 = 0x58;

// sub-ops
pub const BIN_ADD: u8 = 1;
pub const BIN_SUB: u8 = 2;
pub const BIN_MUL: u8 = 3;
pub const BIN_DIV: u8 = 4;
pub const BIN_REM: u8 = 5;
pub const BIN_LT: u8 = 6;
pub const BIN_LE: u8 = 7;
pub const BIN_GT: u8 = 8;
pub const BIN_GE: u8 = 9;
pub const BIN_EQ: u8 = 10;
pub const BIN_NE: u8 = 11;
pub const UN_NEG: u8 = 1;
pub const UN_NOT: u8 = 2;

// types
pub const TY_I32: u8 = 0;
pub const TY_BOOL: u8 = 1;
pub const TY_FN: u8 = 2;
pub const TY_I64: u8 = 3;
pub const TY_U64: u8 = 4;
pub const TY_CHAR: u8 = 8;
pub const TY_STR: u8 = 9;
pub const TY_STRVIEW: u8 = 10;
pub const TY_MUTREF: u8 = 11;
pub const TY_RECORDVIEW: u8 = 12;
pub const TY_F32: u8 = 5;
pub const TY_F64: u8 = 6;
pub const TY_RECORD: u8 = 7;
/// PLAN-822 collections type tags.
pub const TY_LIST: u8 = 13;
pub const TY_VARIANT: u8 = 14;
pub const TY_PLACE: u8 = 15;
/// PLAN-823 closures type tag.
pub const TY_CLOSURE: u8 = 17;
/// PLAN-824 dynamic-profile type tag (the opaque erased Dyn type).
pub const TY_DYN: u8 = 16;
/// PLAN-862: the zero-width Unit RESULT type (entry-unit family only).
pub const TY_UNIT: u8 = 18;
/// PLAN-964: the null value type (dynamic family).
pub const TY_NIL: u8 = 22;
/// PLAN-964: the shared mutable object cell type (dynamic family).
pub const TY_OBJECT: u8 = 23;
/// PLAN-1307 (`FFI-2B`): nominal opaque foreign handle type (collections family).
pub const TY_EXTERN_HANDLE: u8 = 24;
/// PLAN-1355: fixed-length array type tag (arrays generation only):
/// `elem: u32`, `len: u32`.
pub const TY_ARRAY: u8 = 25;

// const tags (data profile adds 2..5)
pub const CONST_I32: u8 = 0;
pub const CONST_BOOL: u8 = 1;
pub const CONST_I64: u8 = 2;
pub const CONST_U64: u8 = 3;
pub const CONST_F32_BITS: u8 = 4;
pub const CONST_CHAR: u8 = 6;
pub const CONST_STR: u8 = 7;
pub const CONST_F64_BITS: u8 = 5;
// PLAN-961 numeric surface: narrow-integer consts (8..=10), the typed
// numeric BIN/UN subcodes (12/3, both followed by op/ty tag bytes), the
// CONV opcode (0x3A, after PLAN-960's 0x38/0x39) and the narrow type
// tags (19..=21, after PLAN-862's TY_UNIT=18).
pub const CONST_I8: u8 = 8;
pub const CONST_U8: u8 = 9;
pub const CONST_U32: u8 = 10;
/// PLAN-964 (L-21): the nil value const (zero-width; tag 11).
pub const CONST_NIL: u8 = 11;
pub const BIN_NUM: u8 = 12;
pub const UN_NEG_T: u8 = 3;
pub const OP_CONV: u8 = 0x3A;
pub const TY_I8: u8 = 19;
pub const TY_U8: u8 = 20;
pub const TY_U32: u8 = 21;

/// Which wire family a codec pass handles. The families share the table
/// and instruction encoding for the common surface; the identity headers,
/// accepted type/const tags, opcodes and the reconstructed module's
/// profile/schema differ. `Core` output is byte-identical to the pre-820
/// codec (V-09 replay).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WireFamily {
    Core,
    Data,
    /// PLAN-821: the owned profile rides the `AVAD` magic FAMILY at wire
    /// version 2 (a separate format generation from v1 — the two decode
    /// paths reject each other's bytes by the version field, 798 r6 rule).
    Owned,
    /// PLAN-822: the collections profile rides the `AVAD` magic FAMILY at
    /// wire version 3 (another separate generation — v1/v2/v3 mutually
    /// reject by the version field).
    Collections,
    /// PLAN-823: the closures profile rides the `AVAD` magic FAMILY at
    /// wire version 5 (another separate generation — v1..v5 mutually
    /// reject by the version field).
    Closures,
    /// PLAN-824: the dynamic profile rides the `AVAD` magic FAMILY at wire
    /// version 4 (v1/v2/v3/v4 are mutually unreadable generations; id 5).
    Dynamic,
    /// PLAN-862: the entry-unit profile rides a NEW magic family (`AVAU`)
    /// at wire version 1 / profile id 7. A separate family, not a version of
    /// `AVAD`: neither generation can be read as the other.
    EntryUnit,
    HostConsole,
    ForeignScalar,
}

impl WireFamily {
    fn magic(&self) -> [u8; 4] {
        match self {
            WireFamily::ForeignScalar => ABC_FOREIGN_MAGIC,
            WireFamily::Core => *ABC_MAGIC,
            WireFamily::Data
            | WireFamily::Owned
            | WireFamily::Collections
            | WireFamily::Closures
            | WireFamily::Dynamic => crate::contract::ABC_DATA_MAGIC,
            // PLAN-862: the entry-unit family has its own magic (`AVAU`).
            WireFamily::EntryUnit => crate::contract::ABC_ENTRY_UNIT_MAGIC,
            WireFamily::HostConsole => crate::contract::ABC_HOST_CONSOLE_MAGIC,
        }
    }
    fn version(&self) -> u16 {
        match self {
            WireFamily::ForeignScalar => ABC_FOREIGN_VERSION,
            WireFamily::Core => ABC_VERSION,
            WireFamily::Data => crate::contract::ABC_DATA_VERSION,
            WireFamily::Owned => crate::contract::ABC_OWNED_VERSION,
            WireFamily::Collections => crate::contract::ABC_COLLECTIONS_VERSION,
            WireFamily::Closures => crate::contract::ABC_CLOSURES_VERSION,
            WireFamily::Dynamic => crate::contract::ABC_DYNAMIC_VERSION,
            WireFamily::EntryUnit => crate::contract::ABC_ENTRY_UNIT_VERSION,
            WireFamily::HostConsole => crate::contract::ABC_HOST_CONSOLE_VERSION,
        }
    }
    fn profile_id(&self) -> u16 {
        match self {
            WireFamily::ForeignScalar => ABC_PROFILE_FOREIGN,
            WireFamily::Core => ABC_PROFILE_CORE_I32,
            WireFamily::Data => crate::contract::ABC_PROFILE_DATA,
            WireFamily::Owned => crate::contract::ABC_PROFILE_OWNED,
            WireFamily::Collections => crate::contract::ABC_PROFILE_COLLECTIONS,
            WireFamily::Closures => crate::contract::ABC_PROFILE_CLOSURES,
            WireFamily::Dynamic => crate::contract::ABC_PROFILE_DYNAMIC,
            WireFamily::EntryUnit => crate::contract::ABC_PROFILE_ENTRY_UNIT,
            WireFamily::HostConsole => crate::contract::ABC_PROFILE_HOST_CONSOLE,
        }
    }
    fn allows_data_tags(&self) -> bool {
        matches!(
            self,
            WireFamily::Data
                | WireFamily::Owned
                | WireFamily::HostConsole
                | WireFamily::Collections
                | WireFamily::Closures
                | WireFamily::Dynamic
        )
    }
    fn allows_owned_tags(&self) -> bool {
        matches!(
            self,
            WireFamily::HostConsole
                | WireFamily::Owned
                | WireFamily::Collections
                | WireFamily::Closures
                | WireFamily::Dynamic
        )
    }
    fn allows_collections_tags(&self) -> bool {
        matches!(
            self,
            WireFamily::Collections | WireFamily::Closures | WireFamily::Dynamic
        )
    }
    fn allows_closures_tags(&self) -> bool {
        matches!(self, WireFamily::Closures)
    }
    fn carries_host_section(&self, has_event_extension: bool) -> bool {
        matches!(self, WireFamily::HostConsole | WireFamily::Closures | WireFamily::Owned)
            || has_event_extension
    }
    fn allows_dynamic_tags(&self) -> bool {
        // PLAN-964: the object/nil dynamic-value surface rides the
        // closures wire family too (the aggregates/closures source domain
        // lowers to the closures profile; the Object/Nil types and the
        // OBJECT_* instructions are admitted there).
        // PLAN-117（B-05 S1b）：Owned 线族放行 Dyn/Nil/Object——组件事件
        // 程序的 json 值链（json.parse → Object/Nil/标量值）。值的 drop
        // 记账（Object cell 引用计数 / Nil 零宽）由执行器既有 per-type
        // 释放路径承载。
        matches!(
            self,
            WireFamily::Dynamic | WireFamily::Closures | WireFamily::Owned
        )
    }
    /// PLAN-862: the Unit type tag and the entry-kind header byte exist
    /// only in the entry-unit family.
    fn allows_unit_tags(&self) -> bool {
        matches!(self, WireFamily::EntryUnit | WireFamily::HostConsole)
    }
}

// flags
pub const FLAG_SOURCE_SIDECAR: u16 = 1;
/// F798-R11-02: the artifact KIND travels on the wire — a single-function
/// WHOLE MODULE and a re-verifiable UNIT are different categories with
/// different admission contracts (a unit addresses callees through
/// imports; a module may call its own functions directly). Decoding must
/// not GUESS the kind from the function count.
pub const FLAG_IS_UNIT: u16 = 2;

/// Codec error taxonomy. `Resource` = frozen budget breach (e.g. page size,
/// table quota); `Format` = every structural violation (truncation, unknown
/// version/opcode, illegal bool, index out of range, checksum mismatch).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AbcDecodeError {
    Format { code: String, message: String },
    Resource { kind: ResourceKind, message: String },
}

impl AbcDecodeError {
    fn fmt_err(code: &str, message: String) -> Self {
        AbcDecodeError::Format {
            code: code.to_string(),
            message,
        }
    }

    pub fn code(&self) -> String {
        match self {
            AbcDecodeError::Format { code, .. } => code.clone(),
            AbcDecodeError::Resource { kind, .. } => kind.code().to_string(),
        }
    }
}

/// Encoded ABC: identity + pages + total length.
#[derive(Clone, Debug)]
pub struct AbcBytes {
    pub version: u16,
    pub profile: u16,
    pub pages: Vec<Vec<u8>>,
    pub total_len: usize,
    /// FNV-1a over the full byte stream (trailer excluded; stored in the
    /// trailer itself).
    pub checksum: u64,
}

impl AbcBytes {
    pub fn to_flat(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.total_len);
        for p in &self.pages {
            out.extend_from_slice(p);
        }
        out
    }
}

// ---------------------------------------------------------------------------
// Encode
// ---------------------------------------------------------------------------

struct PageWriter {
    pages: Vec<Vec<u8>>,
    cur: Vec<u8>,
    checksum: u64,
    total: usize,
    expected: Option<usize>,
    failure: Option<AbcDecodeError>,
}

impl PageWriter {
    fn new(expected: Option<usize>) -> Result<Self, AbcDecodeError> {
        let mut pages = Vec::new();
        if let Some(size) = expected {
            pages
                .try_reserve_exact(size.div_ceil(crate::contract::MAX_CODEC_PAGE_BYTES) + 1)
                .map_err(|e| encode_allocation(e.to_string()))?;
        }
        Ok(PageWriter {
            pages,
            cur: Vec::new(),
            // Standard FNV-1a offset basis so decode_abc's fnv1a64 agrees.
            checksum: 0xcbf2_9ce4_8422_2325,
            total: 0,
            expected,
            failure: None,
        })
    }

    fn push(&mut self, bytes: &[u8]) {
        if self.failure.is_some() {
            return;
        }
        if self.expected.is_none() {
            self.count(bytes.len());
            return;
        }
        for b in bytes {
            if self.cur.capacity() == 0 {
                let remaining = self.expected.unwrap().saturating_sub(self.total);
                if remaining == 0 {
                    self.failure = Some(encode_allocation("encoder outgrew its preflight".into()));
                    return;
                }
                if let Err(e) = self
                    .cur
                    .try_reserve_exact(remaining.min(crate::contract::MAX_CODEC_PAGE_BYTES))
                {
                    self.failure = Some(encode_allocation(e.to_string()));
                    return;
                }
            }
            if self.total + self.cur.len() >= self.expected.unwrap() {
                self.failure = Some(encode_allocation("encoder outgrew its preflight".into()));
                return;
            }
            self.cur.push(*b);
            if self.cur.len() >= crate::contract::MAX_CODEC_PAGE_BYTES {
                let page = std::mem::take(&mut self.cur);
                self.absorb(&page);
                self.pages.push(page);
            }
        }
    }

    fn count(&mut self, bytes: usize) {
        self.total = self.total.saturating_add(bytes);
        if self.total.saturating_add(8) > crate::contract::MAX_ABC_INPUT_BYTES {
            self.failure = Some(AbcDecodeError::Resource {
                kind: ResourceKind::InputTooLarge,
                message: "encoded ABC exceeds its original decode input limit".into(),
            });
        }
    }

    fn status(&self) -> Result<(), AbcDecodeError> {
        self.failure.clone().map_or(Ok(()), Err)
    }

    /// Update running checksum/total for a completed page.
    fn absorb(&mut self, page: &[u8]) {
        self.checksum = fnv1a64_cont(self.checksum, page);
        self.total += page.len();
    }

    fn finish(mut self, family: WireFamily) -> Result<AbcBytes, AbcDecodeError> {
        self.status()?;
        if !self.cur.is_empty() {
            let page = std::mem::take(&mut self.cur);
            self.absorb(&page);
            self.pages.push(page);
        }
        if self.expected.is_some_and(|n| n != self.total) {
            return Err(encode_allocation(
                "encoder did not fill its preflight".into(),
            ));
        }
        Ok(AbcBytes {
            version: family.version(),
            profile: family.profile_id(),
            pages: self.pages,
            total_len: self.total,
            checksum: self.checksum,
        })
    }
}

fn encode_allocation(message: String) -> AbcDecodeError {
    AbcDecodeError::Resource {
        kind: ResourceKind::CodecPage,
        message,
    }
}

fn fnv1a64_cont(seed: u64, bytes: &[u8]) -> u64 {
    let mut h = seed;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

fn put_u16(w: &mut PageWriter, v: u16) {
    w.push(&v.to_le_bytes());
}
fn put_u32(w: &mut PageWriter, v: u32) {
    w.push(&v.to_le_bytes());
}
fn put_i32(w: &mut PageWriter, v: i32) {
    w.push(&v.to_le_bytes());
}
fn put_u8(w: &mut PageWriter, v: u8) {
    w.push(&[v]);
}

fn bin_op_code(op: BinOp) -> u8 {
    match op {
        BinOp::AddI32 => BIN_ADD,
        BinOp::SubI32 => BIN_SUB,
        BinOp::MulI32 => BIN_MUL,
        BinOp::DivI32 => BIN_DIV,
        BinOp::RemI32 => BIN_REM,
        BinOp::LtI32 => BIN_LT,
        BinOp::LeI32 => BIN_LE,
        BinOp::GtI32 => BIN_GT,
        BinOp::GeI32 => BIN_GE,
        BinOp::EqI32 => BIN_EQ,
        BinOp::NeI32 => BIN_NE,
        // PLAN-961: the typed numeric form carries its op/ty as two extra
        // tag bytes after the subcode (see `encode_function`/decode).
        BinOp::Num { .. } => BIN_NUM,
    }
}

/// PLAN-961: the `NumOp` tag byte following `BIN_NUM` (declaration order).
fn num_op_code(op: NumOp) -> u8 {
    match op {
        NumOp::Add => 1,
        NumOp::Sub => 2,
        NumOp::Mul => 3,
        NumOp::Div => 4,
        NumOp::Rem => 5,
        NumOp::And => 6,
        NumOp::Or => 7,
        NumOp::Xor => 8,
        NumOp::Shl => 9,
        NumOp::Shr => 10,
        NumOp::Lt => 11,
        NumOp::Le => 12,
        NumOp::Gt => 13,
        NumOp::Ge => 14,
        NumOp::Eq => 15,
        NumOp::Ne => 16,
    }
}

fn num_op_of(code: u8) -> Option<NumOp> {
    Some(match code {
        1 => NumOp::Add,
        2 => NumOp::Sub,
        3 => NumOp::Mul,
        4 => NumOp::Div,
        5 => NumOp::Rem,
        6 => NumOp::And,
        7 => NumOp::Or,
        8 => NumOp::Xor,
        9 => NumOp::Shl,
        10 => NumOp::Shr,
        11 => NumOp::Lt,
        12 => NumOp::Le,
        13 => NumOp::Gt,
        14 => NumOp::Ge,
        15 => NumOp::Eq,
        16 => NumOp::Ne,
        _ => return None,
    })
}

/// PLAN-961: the `NumTy` tag byte (declaration order).
fn num_ty_code(ty: NumTy) -> u8 {
    match ty {
        NumTy::I8 => 1,
        NumTy::I32 => 2,
        NumTy::U8 => 3,
        NumTy::U32 => 4,
        NumTy::I64 => 5,
        NumTy::U64 => 6,
        NumTy::F32 => 7,
        NumTy::F64 => 8,
    }
}

fn num_ty_of(code: u8) -> Option<NumTy> {
    Some(match code {
        1 => NumTy::I8,
        2 => NumTy::I32,
        3 => NumTy::U8,
        4 => NumTy::U32,
        5 => NumTy::I64,
        6 => NumTy::U64,
        7 => NumTy::F32,
        8 => NumTy::F64,
        _ => return None,
    })
}

fn un_op_code(op: UnOp) -> u8 {
    match op {
        UnOp::NegI32 => UN_NEG,
        UnOp::NotBool => UN_NOT,
        // PLAN-961: typed negation carries its ty as one extra tag byte.
        UnOp::NegT { .. } => UN_NEG_T,
    }
}

/// Encode an unchecked MIR module to paged ABC bytes. The module must be
/// structurally encodable (slot/block/arg counts within wire field widths);
/// encoding performs width checks but NOT semantic verification. The wire
/// family follows the module's declared profile: `av.core-i32/1` → AVAB,
/// `av.data/1` → AVAD (data-only types/consts/opcodes must not appear in a
/// core-profile module — that mismatch is an encode rejection).
pub fn encode_abc(m: &MirModule) -> Result<AbcBytes, AbcDecodeError> {
    encode_abc_reserved(m, |_| Ok(()))
}

/// Reserve the codec's owned buffers before materializing them. The callback
/// first covers preflight diagnostics, then paged/flat coexistence. It must
/// keep that reservation alive through the caller's to_flat/ownership handoff.
pub fn encode_abc_reserved(
    m: &MirModule,
    reserve: impl FnMut(usize) -> Result<(), AbcDecodeError>,
) -> Result<AbcBytes, AbcDecodeError> {
    encode_abc_reserved_with_output(m, reserve, |_| Ok(()))
}

/// Reserve the actual wire product separately from the live-memory peak.
/// Counting preflight discovers its exact byte length before any page payload
/// allocation. Flat copies of these same bytes are not a second product.
pub fn encode_abc_reserved_with_output(
    m: &MirModule,
    mut reserve: impl FnMut(usize) -> Result<(), AbcDecodeError>,
    mut reserve_output: impl FnMut(usize) -> Result<(), AbcDecodeError>,
) -> Result<AbcBytes, AbcDecodeError> {
    reserve(encode_preflight_scratch(m))?;
    let measured = encode_abc_mode(m, None)?;
    let size = measured.total_len;
    reserve_output(size)?;
    let page_count = (size - 8).div_ceil(crate::contract::MAX_CODEC_PAGE_BYTES) + 1;
    let peak = size
        .saturating_mul(2)
        .saturating_add(page_count.saturating_mul(std::mem::size_of::<Vec<u8>>()))
        .saturating_add(std::mem::size_of::<AbcBytes>() + 4096);
    reserve(peak)?;
    let encoded = encode_abc_mode(m, Some(size - 8))?;
    if encoded.total_len != size {
        return Err(encode_allocation("encoder changed after preflight".into()));
    }
    Ok(encoded)
}

/// Only borrowed names can be copied by preflight diagnostics; ordinary
/// instructions, constants, spans and effects are scanned without cloning.
/// Include formatter old/new buffer overlap and the one-function validation
/// set. Charging the whole MIR again here would reject legal large units.
fn encode_preflight_scratch(m: &MirModule) -> usize {
    let mut largest = m.profile.len();
    let mut name = |text: &str| largest = largest.max(text.len());
    for capability in &m.capabilities {
        name(capability);
    }
    for import in &m.imports {
        name(&import.symbol);
    }
    for ty in &m.types {
        match ty {
            MirType::Record(record) | MirType::RecordView(record) => {
                name(&record.name);
                name(&record.owner_module);
                for field in &record.fields {
                    name(&field.name);
                }
            }
            MirType::Variant(variant) => {
                name(&variant.name);
                name(&variant.owner_module);
                for arm in &variant.arms {
                    name(&arm.name);
                }
            }
            _ => {}
        }
    }
    for function in &m.funcs {
        name(&function.name);
        for block in &function.blocks {
            for instruction in &block.instrs {
                if let MirInstr::ForeignCall { declaration, .. } = instruction {
                    name(&declaration.function.symbol);
                }
            }
        }
    }
    largest.saturating_mul(3).saturating_add(4096)
}

/// PLAN-117（round-25 ⑤）：029 真形同一 handler 混用 `Http.get_json`（http
/// 族）与 `json.parse`（json 族）——组件事件程序的 host import 闭合于
/// **http ∪ json 两族并集**即放行（不再是全 http 或全 json 的二选一）。
/// 取代 PLAN-108 的全 http 窄开口与 S1b 的全 json 窄开口（语义并集不变）。
fn all_event_host_imports(m: &MirModule) -> bool {
    !m.host_imports.is_empty()
        && m.host_imports.iter().all(|h| event_host_symbol(&h.symbol))
}

fn event_host_symbol(symbol: &str) -> bool {
    crate::http_client::is_http_symbol(symbol) || crate::json_value::is_json_symbol(symbol)
        || symbol == crate::widget_identity::SYMBOL
        || symbol == crate::math_value::SYMBOL
        || crate::widget_host::is_widget_host_symbol(symbol)
        || symbol.starts_with("auto.console.")
}

fn dynamic_event_host_capabilities(capabilities: &[String]) -> bool {
    capabilities.iter().any(|cap| cap == crate::contract::SHARED_COLLECTION_ARGS_CAPABILITY)
        && capabilities.iter().any(|cap| {
            cap == crate::http_client::CATEGORY_HTTP || cap == crate::json_value::CATEGORY
                || cap == crate::widget_identity::CAPABILITY
                || cap == crate::math_value::CAPABILITY
                || cap == crate::contract::AGE_ELEM_VIEW_CAPABILITY
                || crate::widget_host::is_widget_host_capability(cap)
        })
}

/// PLAN-1355: does this module carry a fixed-length array? Such a module
/// is written in the arrays generation; all others keep their bytes.
pub fn module_uses_arrays(m: &MirModule) -> bool {
    m.types.iter().any(|t| matches!(t, MirType::Array(_)))
        || m.funcs.iter().any(|f| {
            f.blocks.iter().any(|b| {
                b.instrs
                    .iter()
                    .any(|i| matches!(i, MirInstr::ArrayNew { .. }))
            })
        })
}

fn encode_abc_mode(m: &MirModule, expected: Option<usize>) -> Result<AbcBytes, AbcDecodeError> {
    let family = match m.profile.as_str() {
        crate::contract::AV_PROFILE
            if m.funcs.iter().any(|f| {
                f.blocks.iter().any(|b| {
                    b.instrs
                        .iter()
                        .any(|i| matches!(i, MirInstr::ForeignCall { .. }))
                })
            }) =>
        {
            WireFamily::ForeignScalar
        }
        crate::contract::AV_PROFILE => WireFamily::Core,
        crate::contract::AV_DATA_PROFILE => WireFamily::Data,
        crate::contract::AV_OWNED_PROFILE => WireFamily::Owned,
        crate::contract::AV_COLLECTIONS_PROFILE => WireFamily::Collections,
        crate::contract::AV_CLOSURES_PROFILE => WireFamily::Closures,
        crate::contract::AV_DYNAMIC_PROFILE => WireFamily::Dynamic,
        crate::contract::AV_ENTRY_UNIT_PROFILE => WireFamily::EntryUnit,
        crate::contract::AV_HOST_CONSOLE_PROFILE => WireFamily::HostConsole,
        other => {
            return Err(AbcDecodeError::fmt_err(
                "abc.encode.profile",
                format!("module profile `{}` has no wire family", other),
            ))
        }
    };
    // PLAN-117（round-26）：Owned 线族的 List 指令门标记（元素视图面能力）。
    let elem_view_owned = family == WireFamily::Owned
        && m.capabilities
            .iter()
            .any(|c| c == crate::contract::AGE_ELEM_VIEW_CAPABILITY);
    // PLAN-117（round-41）：Collections 线族的同款标记（json 值链的
    // Dyn/Object/Nil 类型行、DYN 指令与 PlatformCall）。
    let elem_view_collections = family == WireFamily::Collections
        && m.capabilities
            .iter()
            .any(|c| c == crate::contract::AGE_ELEM_VIEW_CAPABILITY);
    let dynamic_event_hosts = family == WireFamily::Dynamic
        && dynamic_event_host_capabilities(&m.capabilities)
        && all_event_host_imports(m);
    let host_section = family.carries_host_section(elem_view_collections || dynamic_event_hosts);
    if (!m.host_imports.is_empty()
        && family != WireFamily::HostConsole
        // PLAN-968: scheduler-surface modules (closures family) carry
        // console host imports for task-handler stdout observation.
        && family != WireFamily::Closures
        // PLAN-108（T-03b M1）：组件事件程序（Owned 线族）携带 Http 效应
        // host import（全部=http 族符号才放行；其余 host import 门不变）。
        // PLAN-117（round-25 ⑤）：真形混用 http+json 两族——并集闭合放行。
        // PLAN-117（round-41 ②）：collections 线族（元素视图面场景道）同
        // 放行 http ∪ json 混合族（与 Owned 门同一并集口径）。
        && !(family == WireFamily::Owned && all_event_host_imports(m))
        && !(elem_view_collections && all_event_host_imports(m))
        && !dynamic_event_hosts)
        || m.host_imports.len() > crate::platform_io::MAX_TOTAL_HOST_IMPORTS
    {
        return Err(AbcDecodeError::fmt_err(
            "abc.encode.host-section",
            "host imports require AVHC and bounded declarations".into(),
        ));
    }
    // PLAN-1355: a module that carries a fixed-length array is written in
    // the arrays generation (same magic, same profile id, version 6); every
    // other module keeps its family's version and its bytes.
    let wire_version = if module_uses_arrays(m) {
        if !matches!(
            family,
            WireFamily::Collections | WireFamily::Closures | WireFamily::Dynamic
        ) {
            return Err(AbcDecodeError::fmt_err(
                "abc.encode.profile",
                "fixed-length arrays exist only in the collections-profile generation".to_string(),
            ));
        }
        crate::contract::ABC_ARRAYS_VERSION
    } else {
        family.version()
    };
    let mut w = PageWriter::new(expected)?;
    // Header.
    let magic = family.magic();
    w.push(&magic);
    put_u16(&mut w, wire_version);
    put_u16(&mut w, family.profile_id());
    let has_sidecar = m
        .funcs
        .iter()
        .any(|f| !f.spans.is_empty() || f.source_snapshot != 0);
    let mut flags = 0u16;
    if has_sidecar {
        flags |= FLAG_SOURCE_SIDECAR;
    }
    if m.is_unit {
        flags |= FLAG_IS_UNIT;
    }
    put_u16(&mut w, flags);
    put_u16(&mut w, 0); // reserved
                        // PLAN-862: the entry-unit family carries its entry KIND in the header
                        // (the earlier families have no such byte — their layout is unchanged).
    if family.allows_unit_tags() {
        let kind = match m.entry_kind {
            Some(crate::mir::EntryKind::Int) => 0u8,
            Some(crate::mir::EntryKind::Unit) => 1u8,
            None => return Err(AbcDecodeError::fmt_err(
                "abc.encode.entry-kind",
                "the entry-unit family requires an entry kind; a kind-less module is not encodable"
                    .to_string(),
            )),
        };
        put_u8(&mut w, kind);
    }
    put_u32(&mut w, m.types.len() as u32);
    put_u32(&mut w, m.consts.len() as u32);
    put_u32(&mut w, m.imports.len() as u32);
    put_u32(&mut w, m.funcs.len() as u32);
    put_u32(&mut w, m.entry);
    // Module capabilities (e.g. the test trace capability gating Trace
    // instructions) — admission data, carried in the header.
    if m.capabilities.len() > u16::MAX as usize {
        return Err(AbcDecodeError::fmt_err(
            "abc.encode.capabilities",
            "too many capabilities".to_string(),
        ));
    }
    put_u16(&mut w, m.capabilities.len() as u16);
    for c in &m.capabilities {
        let b = c.as_bytes();
        if b.len() > u16::MAX as usize {
            return Err(AbcDecodeError::fmt_err(
                "abc.encode.capabilities",
                format!("capability `{}` exceeds wire width", c),
            ));
        }
        put_u16(&mut w, b.len() as u16);
        w.push(b);
    }

    // The Collections element-view extension carries the section even with no imports.
    if host_section {
        w.push(b"HOST");
        put_u16(&mut w, m.host_imports.len() as u16);
        for h in &m.host_imports {
            for field in [&h.category, &h.symbol, &h.capability] {
                if field.len() > 128 {
                    return Err(AbcDecodeError::fmt_err(
                        "abc.encode.host-section",
                        "host field exceeds 128 bytes".into(),
                    ));
                }
                put_u16(&mut w, field.len() as u16);
                w.push(field.as_bytes());
            }
            put_u32(&mut w, h.sig);
            put_u32(&mut w, h.max_call_bytes);
        }
    }
    // Types.
    for t in &m.types {
        match t {
            MirType::I32 => put_u8(&mut w, TY_I32),
            MirType::Bool => put_u8(&mut w, TY_BOOL),
            MirType::Fn(sig) => {
                put_u8(&mut w, TY_FN);
                put_u32(&mut w, sig.params.len() as u32);
                for p in &sig.params {
                    put_u32(&mut w, *p);
                }
                put_u32(&mut w, sig.result);
            }
            // PLAN-823: the Closure tag carries its signature exactly like
            // Fn (the tag alone distinguishes the generations).
            // PLAN-862: the zero-width Unit type, entry-unit family only.
            // PLAN-964: the closures family carries Unit as a closure's
            // RESULT type (unit-result lambda bodies) — the header's entry
            // kind byte stays entry-unit-only, so the gate here is the
            // type tag alone.
            MirType::Unit => {
                let dynamic_console = family == WireFamily::Dynamic
                    && m
                        .host_imports
                        .iter()
                        .any(|h| h.symbol.starts_with("auto.console."));
                if !family.allows_unit_tags() && family != WireFamily::Closures && !dynamic_console {
                    return Err(AbcDecodeError::fmt_err(
                        "abc.encode.profile",
                        "Unit type in a non-entry-unit-profile module".to_string(),
                    ));
                }
                put_u8(&mut w, TY_UNIT);
            }
            MirType::Closure(sig) => {
                if !family.allows_closures_tags() {
                    return Err(AbcDecodeError::fmt_err(
                        "abc.encode.profile",
                        "Closure type in a non-closures-profile module".to_string(),
                    ));
                }
                put_u8(&mut w, TY_CLOSURE);
                put_u32(&mut w, sig.params.len() as u32);
                for p in &sig.params {
                    put_u32(&mut w, *p);
                }
                put_u32(&mut w, sig.result);
            }
            MirType::I64 => {
                if !family.allows_data_tags() {
                    return Err(AbcDecodeError::fmt_err(
                        "abc.encode.profile",
                        "i64 type in a core-profile module".to_string(),
                    ));
                }
                put_u8(&mut w, TY_I64);
            }
            MirType::U64 => {
                if !family.allows_data_tags() {
                    return Err(AbcDecodeError::fmt_err(
                        "abc.encode.profile",
                        "u64 type in a core-profile module".to_string(),
                    ));
                }
                put_u8(&mut w, TY_U64);
            }
            MirType::F32 => {
                if !family.allows_data_tags() {
                    return Err(AbcDecodeError::fmt_err(
                        "abc.encode.profile",
                        "f32 type in a core-profile module".to_string(),
                    ));
                }
                put_u8(&mut w, TY_F32);
            }
            MirType::F64 => {
                if !family.allows_data_tags() {
                    return Err(AbcDecodeError::fmt_err(
                        "abc.encode.profile",
                        "f64 type in a core-profile module".to_string(),
                    ));
                }
                put_u8(&mut w, TY_F64);
            }
            // PLAN-961 numeric surface: the narrow integers ride the same
            // data-family gate as the wide scalars.
            MirType::I8 => {
                if !family.allows_data_tags() {
                    return Err(AbcDecodeError::fmt_err(
                        "abc.encode.profile",
                        "i8 type in a core-profile module".to_string(),
                    ));
                }
                put_u8(&mut w, TY_I8);
            }
            MirType::U8 => {
                if !family.allows_data_tags() {
                    return Err(AbcDecodeError::fmt_err(
                        "abc.encode.profile",
                        "u8 type in a core-profile module".to_string(),
                    ));
                }
                put_u8(&mut w, TY_U8);
            }
            MirType::U32 => {
                if !family.allows_data_tags() {
                    return Err(AbcDecodeError::fmt_err(
                        "abc.encode.profile",
                        "u32 type in a core-profile module".to_string(),
                    ));
                }
                put_u8(&mut w, TY_U32);
            }
            MirType::Char => {
                if !family.allows_owned_tags() {
                    return Err(AbcDecodeError::fmt_err(
                        "abc.encode.profile",
                        "char type in a non-owned-profile module".to_string(),
                    ));
                }
                put_u8(&mut w, TY_CHAR);
            }
            MirType::Str => {
                if !family.allows_owned_tags() {
                    return Err(AbcDecodeError::fmt_err(
                        "abc.encode.profile",
                        "Str type in a non-owned-profile module".to_string(),
                    ));
                }
                put_u8(&mut w, TY_STR);
            }
            MirType::StrView => {
                if !family.allows_owned_tags() {
                    return Err(AbcDecodeError::fmt_err(
                        "abc.encode.profile",
                        "StrView type in a non-owned-profile module".to_string(),
                    ));
                }
                put_u8(&mut w, TY_STRVIEW);
            }
            MirType::MutRef => {
                if !family.allows_owned_tags() {
                    return Err(AbcDecodeError::fmt_err(
                        "abc.encode.profile",
                        "MutRef type in a non-owned-profile module".to_string(),
                    ));
                }
                put_u8(&mut w, TY_MUTREF);
            }
            MirType::Record(r) => {
                if !family.allows_data_tags() {
                    return Err(AbcDecodeError::fmt_err(
                        "abc.encode.profile",
                        "record type in a core-profile module".to_string(),
                    ));
                }
                let owner_b = r.owner_module.as_bytes();
                let name_b = r.name.as_bytes();
                if owner_b.len() > u16::MAX as usize || name_b.len() > u16::MAX as usize {
                    return Err(AbcDecodeError::fmt_err(
                        "abc.encode.record-identity",
                        format!("record `{}` identity exceeds wire width", r.name),
                    ));
                }
                if r.fields.len() > u16::MAX as usize {
                    return Err(AbcDecodeError::fmt_err(
                        "abc.encode.record-fields",
                        format!("record `{}` has too many fields for the wire", r.name),
                    ));
                }
                put_u8(&mut w, TY_RECORD);
                put_u16(&mut w, owner_b.len() as u16);
                w.push(owner_b);
                put_u16(&mut w, name_b.len() as u16);
                w.push(name_b);
                put_u16(&mut w, r.fields.len() as u16);
                for f in &r.fields {
                    let fb = f.name.as_bytes();
                    if fb.len() > u16::MAX as usize {
                        return Err(AbcDecodeError::fmt_err(
                            "abc.encode.record-field",
                            format!("record field `{}` exceeds wire width", f.name),
                        ));
                    }
                    put_u16(&mut w, fb.len() as u16);
                    w.push(fb);
                    put_u32(&mut w, f.ty);
                }
            }
            // PLAN-821 R1-F08: a borrowed record view - owned profile only,
            // same nominal payload as Record under its own tag.
            MirType::RecordView(r) => {
                if !family.allows_owned_tags() {
                    return Err(AbcDecodeError::fmt_err(
                        "abc.encode.profile",
                        "record-view type in a non-owned-profile module".to_string(),
                    ));
                }
                let owner_b = r.owner_module.as_bytes();
                let name_b = r.name.as_bytes();
                if owner_b.len() > u16::MAX as usize || name_b.len() > u16::MAX as usize {
                    return Err(AbcDecodeError::fmt_err(
                        "abc.encode.record-identity",
                        format!("record-view `{}` identity exceeds wire width", r.name),
                    ));
                }
                if r.fields.len() > u16::MAX as usize {
                    return Err(AbcDecodeError::fmt_err(
                        "abc.encode.record-arity",
                        format!("record-view `{}` exceeds wire field width", r.name),
                    ));
                }
                put_u8(&mut w, TY_RECORDVIEW);
                put_u16(&mut w, owner_b.len() as u16);
                w.push(owner_b);
                put_u16(&mut w, name_b.len() as u16);
                w.push(name_b);
                put_u16(&mut w, r.fields.len() as u16);
                for f in &r.fields {
                    let fb = f.name.as_bytes();
                    put_u16(&mut w, fb.len() as u16);
                    w.push(fb);
                    put_u32(&mut w, f.ty);
                }
            }
            // PLAN-822: collections-only types.
            // PLAN-117（round-26）：组件**事件道**（Owned 线族）携带元素视图
            // 面标记时放行 List 类型（view-data 初值 `[]` 物化 = List(Dyn)）；
            // 既有线族门不变。
            MirType::List(l) => {
                let elem_view_owned = family == WireFamily::Owned
                    && m.capabilities
                        .iter()
                        .any(|c| c == crate::contract::AGE_ELEM_VIEW_CAPABILITY);
                if !family.allows_collections_tags() && !elem_view_owned {
                    return Err(AbcDecodeError::fmt_err(
                        "abc.encode.profile",
                        "list type in a non-collections-profile module".to_string(),
                    ));
                }
                put_u8(&mut w, TY_LIST);
                put_u32(&mut w, l.elem);
            }
            // PLAN-1355: reachable only in the arrays generation (a module
            // holding an Array is encoded at `ABC_ARRAYS_VERSION`).
            MirType::Array(a) => {
                put_u8(&mut w, TY_ARRAY);
                put_u32(&mut w, a.elem);
                put_u32(&mut w, a.len);
            }
            MirType::Variant(v) => {
                if !family.allows_collections_tags() {
                    return Err(AbcDecodeError::fmt_err(
                        "abc.encode.profile",
                        "variant type in a non-collections-profile module".to_string(),
                    ));
                }
                let owner_b = v.owner_module.as_bytes();
                let name_b = v.name.as_bytes();
                if owner_b.len() > u16::MAX as usize || name_b.len() > u16::MAX as usize {
                    return Err(AbcDecodeError::fmt_err(
                        "abc.encode.variant-identity",
                        format!("variant `{}` identity exceeds wire width", v.name),
                    ));
                }
                if v.arms.len() > u16::MAX as usize {
                    return Err(AbcDecodeError::fmt_err(
                        "abc.encode.variant-arms",
                        format!("variant `{}` has too many arms for the wire", v.name),
                    ));
                }
                put_u8(&mut w, TY_VARIANT);
                put_u16(&mut w, owner_b.len() as u16);
                w.push(owner_b);
                put_u16(&mut w, name_b.len() as u16);
                w.push(name_b);
                put_u16(&mut w, v.arms.len() as u16);
                for a in &v.arms {
                    let ab = a.name.as_bytes();
                    if ab.len() > u16::MAX as usize {
                        return Err(AbcDecodeError::fmt_err(
                            "abc.encode.variant-arm",
                            format!("variant arm `{}` exceeds wire width", a.name),
                        ));
                    }
                    put_u16(&mut w, ab.len() as u16);
                    w.push(ab);
                    match a.payload {
                        Some(t) => {
                            put_u8(&mut w, 1);
                            put_u32(&mut w, t);
                        }
                        None => put_u8(&mut w, 0),
                    }
                }
            }
            MirType::Place(l) => {
                if !family.allows_collections_tags() {
                    return Err(AbcDecodeError::fmt_err(
                        "abc.encode.profile",
                        "place type in a non-collections-profile module".to_string(),
                    ));
                }
                put_u8(&mut w, TY_PLACE);
                put_u32(&mut w, l.elem);
            }
            MirType::Dyn => {
                if !family.allows_dynamic_tags() && !elem_view_collections {
                    return Err(AbcDecodeError::fmt_err(
                        "abc.encode.profile",
                        "the erased Dyn type in a non-dynamic-profile module".to_string(),
                    ));
                }
                put_u8(&mut w, TY_DYN);
            }
            MirType::Nil => {
                if !family.allows_dynamic_tags() && !elem_view_collections {
                    return Err(AbcDecodeError::fmt_err(
                        "abc.encode.profile",
                        "the nil type in a non-dynamic-profile module".to_string(),
                    ));
                }
                put_u8(&mut w, TY_NIL);
            }
            MirType::Object { elem } => {
                if !family.allows_dynamic_tags() && !elem_view_collections {
                    return Err(AbcDecodeError::fmt_err(
                        "abc.encode.profile",
                        "the object type in a non-dynamic-profile module".to_string(),
                    ));
                }
                put_u8(&mut w, TY_OBJECT);
                put_u32(&mut w, *elem);
            }
            MirType::ExternHandle(eh) => {
                if !family.allows_collections_tags() {
                    return Err(AbcDecodeError::fmt_err(
                        "abc.encode.profile",
                        "extern_handle type in a non-collections-profile module".to_string(),
                    ));
                }
                let owner_b = eh.owner_module.as_bytes();
                let name_b = eh.name.as_bytes();
                if owner_b.len() > u16::MAX as usize || name_b.len() > u16::MAX as usize {
                    return Err(AbcDecodeError::fmt_err(
                        "abc.encode.extern-handle-identity",
                        format!("extern handle `{}` identity exceeds wire width", eh.name),
                    ));
                }
                put_u8(&mut w, TY_EXTERN_HANDLE);
                put_u16(&mut w, owner_b.len() as u16);
                w.push(owner_b);
                put_u16(&mut w, name_b.len() as u16);
                w.push(name_b);
            }
        }
    }
    // Consts.
    for c in &m.consts {
        match c {
            MirConst::I32(v) => {
                put_u8(&mut w, CONST_I32);
                put_i32(&mut w, *v);
            }
            MirConst::Bool(b) => {
                put_u8(&mut w, CONST_BOOL);
                put_u8(&mut w, *b as u8);
            }
            MirConst::I64(v) => {
                if !family.allows_data_tags() {
                    return Err(AbcDecodeError::fmt_err(
                        "abc.encode.profile",
                        "i64 constant in a core-profile module".to_string(),
                    ));
                }
                put_u8(&mut w, CONST_I64);
                w.push(&v.to_le_bytes());
            }
            MirConst::U64(v) => {
                if !family.allows_data_tags() {
                    return Err(AbcDecodeError::fmt_err(
                        "abc.encode.profile",
                        "u64 constant in a core-profile module".to_string(),
                    ));
                }
                put_u8(&mut w, CONST_U64);
                w.push(&v.to_le_bytes());
            }
            MirConst::F32Bits(bits) => {
                if !family.allows_data_tags() {
                    return Err(AbcDecodeError::fmt_err(
                        "abc.encode.profile",
                        "f32 constant in a core-profile module".to_string(),
                    ));
                }
                put_u8(&mut w, CONST_F32_BITS);
                w.push(&bits.to_le_bytes());
            }
            MirConst::Char(c) => {
                if !family.allows_owned_tags() {
                    return Err(AbcDecodeError::fmt_err(
                        "abc.encode.profile",
                        "char constant in a non-owned-profile module".to_string(),
                    ));
                }
                put_u8(&mut w, CONST_CHAR);
                put_u32(&mut w, *c as u32);
            }
            MirConst::Str(bytes) => {
                if !family.allows_owned_tags() {
                    return Err(AbcDecodeError::fmt_err(
                        "abc.encode.profile",
                        "Str constant in a non-owned-profile module".to_string(),
                    ));
                }
                if bytes.len() > u32::MAX as usize {
                    return Err(AbcDecodeError::fmt_err(
                        "abc.encode.const-length",
                        "string constant exceeds wire width".to_string(),
                    ));
                }
                put_u8(&mut w, CONST_STR);
                put_u32(&mut w, bytes.len() as u32);
                w.push(bytes);
            }
            MirConst::F64Bits(bits) => {
                if !family.allows_data_tags() {
                    return Err(AbcDecodeError::fmt_err(
                        "abc.encode.profile",
                        "f64 constant in a core-profile module".to_string(),
                    ));
                }
                put_u8(&mut w, CONST_F64_BITS);
                w.push(&bits.to_le_bytes());
            }
            // PLAN-961 numeric surface: narrow-integer consts.
            MirConst::I8(v) => {
                if !family.allows_data_tags() {
                    return Err(AbcDecodeError::fmt_err(
                        "abc.encode.profile",
                        "i8 constant in a core-profile module".to_string(),
                    ));
                }
                put_u8(&mut w, CONST_I8);
                w.push(&[*v as u8]);
            }
            MirConst::U8(v) => {
                if !family.allows_data_tags() {
                    return Err(AbcDecodeError::fmt_err(
                        "abc.encode.profile",
                        "u8 constant in a core-profile module".to_string(),
                    ));
                }
                put_u8(&mut w, CONST_U8);
                w.push(&[*v]);
            }
            MirConst::U32(v) => {
                if !family.allows_data_tags() {
                    return Err(AbcDecodeError::fmt_err(
                        "abc.encode.profile",
                        "u32 constant in a core-profile module".to_string(),
                    ));
                }
                put_u8(&mut w, CONST_U32);
                w.push(&v.to_le_bytes());
            }
            MirConst::Nil => {
                put_u8(&mut w, CONST_NIL);
            }
        }
    }
    // Imports.
    for imp in &m.imports {
        let sym = imp.symbol.as_bytes();
        if sym.len() > u16::MAX as usize {
            return Err(AbcDecodeError::fmt_err(
                "abc.encode.symbol-length",
                format!("import symbol `{}` exceeds wire width", imp.symbol),
            ));
        }
        put_u16(&mut w, sym.len() as u16);
        w.push(sym);
        put_u8(
            &mut w,
            match imp.effect {
                Effect::Observable => 0,
                Effect::Pure => 1,
            },
        );
        put_u32(&mut w, imp.sig);
        // r8 env declarations ride ONLY the closures generation: every
        // other family's record format is frozen (a released wire
        // generation never changes in place — stale-store artifacts of
        // the same version must keep decoding).
        if family == WireFamily::Closures {
            write_env_decl(&mut w, &imp.env);
        } else if imp.env.is_some() {
            return Err(AbcDecodeError::fmt_err(
                "abc.encode.profile",
                "env declaration on an import outside the closures profile".to_string(),
            ));
        }
    }
    // Functions.
    for f in &m.funcs {
        let name = f.name.as_bytes();
        if name.len() > u16::MAX as usize {
            return Err(AbcDecodeError::fmt_err(
                "abc.encode.name-length",
                format!("function name `{}` exceeds wire width", f.name),
            ));
        }
        put_u32(&mut w, f.sig);
        put_u16(&mut w, name.len() as u16);
        w.push(name);
        put_u32(&mut w, f.slots.len() as u32);
        for s in &f.slots {
            put_u8(
                &mut w,
                match s.kind {
                    SlotKind::Param => 0,
                    SlotKind::Local => 1,
                    SlotKind::Temp => 2,
                },
            );
            put_u32(&mut w, s.ty);
        }
        put_u32(&mut w, f.entry);
        put_u32(&mut w, f.blocks.len() as u32);
        for b in &f.blocks {
            put_u32(&mut w, b.instrs.len() as u32);
            for instr in &b.instrs {
                match instr {
                    MirInstr::ForeignCall {
                        declaration,
                        dst,
                        args,
                        callbacks,
                    } => {
                        // PLAN-939: the OWNED family also carries foreign
                        // calls (resource foreign in text-record units);
                        // the declaration encoding is unchanged. S06: a
                        // call WITH named callback targets encodes under
                        // the CB opcode; a callback-free call keeps the
                        // byte-identical 0x36 form.
                        // PLAN-1026: the CLOSURES family also carries
                        // foreign calls (the py training lane — the
                        // py-bridge adapter's frame ops in aggregates
                        // units); the declaration encoding is unchanged.
                        if !matches!(
                            family,
                            WireFamily::ForeignScalar | WireFamily::Owned | WireFamily::Closures
                        ) || args.len() > 255
                            || callbacks.len() > 16
                        {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.foreign",
                                "foreign calls require the AVFI scalar/owned family and bounded arity"
                                    .into(),
                            ));
                        }
                        for (lane, name) in callbacks {
                            if (*lane as usize) >= declaration.arity()
                                || name.is_empty()
                                || name.len() > 64
                                || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                            {
                                return Err(AbcDecodeError::fmt_err(
                                    "abc.encode.foreign-callback",
                                    "callback lane target is outside the reviewed surface".into(),
                                ));
                            }
                        }
                        w.status()?;
                        declaration
                            .validate()
                            .map_err(|e| AbcDecodeError::fmt_err("abc.encode.foreign", e))?;
                        let size = ace_foreign_contract::codec::json_size(
                            declaration,
                            ace_foreign_contract::codec::MAX_CODEC_BYTES,
                        )
                        .map_err(|e| {
                            AbcDecodeError::fmt_err("abc.encode.foreign-budget", e.to_string())
                        })?;
                        put_u8(
                            &mut w,
                            if callbacks.is_empty() {
                                OP_FOREIGN_CALL
                            } else {
                                OP_FOREIGN_CALL_CB
                            },
                        );
                        put_u32(&mut w, *dst);
                        put_u8(&mut w, args.len() as u8);
                        for arg in args {
                            put_u32(&mut w, *arg);
                        }
                        if !callbacks.is_empty() {
                            put_u8(&mut w, callbacks.len() as u8);
                            for (lane, name) in callbacks {
                                put_u16(&mut w, *lane);
                                put_u8(&mut w, name.len() as u8);
                                w.push(name.as_bytes());
                            }
                        }
                        put_u32(&mut w, size as u32);
                        if expected.is_none() {
                            w.count(size);
                        } else {
                            let bytes = ace_foreign_contract::codec::encode_json_bounded(
                                declaration,
                                ace_foreign_contract::codec::MAX_CODEC_BYTES,
                            )
                            .map_err(|e| {
                                AbcDecodeError::fmt_err("abc.encode.foreign-budget", e.to_string())
                            })?;
                            w.push(&bytes);
                        }
                    }
                    MirInstr::HostCall { host, arg } => {
                        // PLAN-968: scheduler modules (closures family) carry
                        // the same console HostCall seam.
                        // PLAN-984: dynamic widget modules with a HOST section
                        // also carry `auto.console.*` (`print(...)`) calls.
                        if family != WireFamily::HostConsole
                            && family != WireFamily::Closures
                            && !(family == WireFamily::Dynamic && host_section)
                        {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "host call in a legacy family".into(),
                            ));
                        }
                        put_u8(&mut w, OP_HOST_CALL);
                        put_u32(&mut w, *host);
                        put_u32(&mut w, *arg);
                    }
                    MirInstr::HttpCall { dst, host, args } => {
                        // PLAN-108（T-03b M1）：Http 效应接线（组件事件程序
                        // 车道；新 opcode 无 legacy 兼容约束，arity ≤ 8）。
                        if args.len() > 8 {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.http-arity",
                                "http call arity exceeds wire limit".into(),
                            ));
                        }
                        put_u8(&mut w, OP_HTTP_CALL);
                        put_u32(&mut w, *dst);
                        put_u32(&mut w, *host);
                        put_u8(&mut w, args.len() as u8);
                        for a in args {
                            put_u32(&mut w, *a);
                        }
                    }
                    MirInstr::PlatformCall { dst, host, args } => {
                        // PLAN-973: the closures family (packages-aggregates
                        // lane, std system-library modules) rides the same
                        // platform-call seam as AVHC.
                        // PLAN-117（B-05 S1b）：Owned 线族的 json 值原语走同
                        // 一 PlatformCall 截面（host section 已按 json 族
                        // 放行；arity 界不变）。
                        // PLAN-117（round-41）：collections 线族同放行
                        //（json 原语 PlatformCall 随内联体进入）。
                        if !host_section || args.len() > 8 {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "platform call requires AVHC and bounded arity".into(),
                            ));
                        }
                        put_u8(&mut w, OP_PLATFORM_CALL);
                        put_u32(&mut w, *dst);
                        put_u32(&mut w, *host);
                        put_u8(&mut w, args.len() as u8);
                        for a in args {
                            put_u32(&mut w, *a);
                        }
                    }
                    MirInstr::GlobalGet { dst, global } => {
                        put_u8(&mut w, OP_GLOBAL_GET);
                        put_u32(&mut w, *dst);
                        put_u32(&mut w, *global);
                    }
                    MirInstr::GlobalTake { dst, global } => {
                        put_u8(&mut w, OP_GLOBAL_TAKE);
                        put_u32(&mut w, *dst);
                        put_u32(&mut w, *global);
                    }
                    MirInstr::GlobalSet { dst, global, src } => {
                        put_u8(&mut w, OP_GLOBAL_SET);
                        put_u32(&mut w, *dst);
                        put_u32(&mut w, *global);
                        put_u32(&mut w, *src);
                    }
                    MirInstr::Const { dst, value } => {
                        put_u8(&mut w, OP_CONST);
                        put_u32(&mut w, *dst);
                        put_u32(&mut w, *value);
                    }
                    MirInstr::Copy { dst, src } => {
                        put_u8(&mut w, OP_COPY);
                        put_u32(&mut w, *dst);
                        put_u32(&mut w, *src);
                    }
                    MirInstr::Bin { op, dst, lhs, rhs } => {
                        if matches!(op, BinOp::Num { .. }) && !family.allows_data_tags() {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "typed numeric binary op in a core-profile module".to_string(),
                            ));
                        }
                        put_u8(&mut w, OP_BIN);
                        put_u8(&mut w, bin_op_code(*op));
                        if let BinOp::Num { op: nop, ty } = op {
                            put_u8(&mut w, num_op_code(*nop));
                            put_u8(&mut w, num_ty_code(*ty));
                        }
                        put_u32(&mut w, *dst);
                        put_u32(&mut w, *lhs);
                        put_u32(&mut w, *rhs);
                    }
                    MirInstr::Un { op, dst, operand } => {
                        if matches!(op, UnOp::NegT { .. }) && !family.allows_data_tags() {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "typed negation in a core-profile module".to_string(),
                            ));
                        }
                        put_u8(&mut w, OP_UN);
                        put_u8(&mut w, un_op_code(*op));
                        if let UnOp::NegT { ty } = op {
                            put_u8(&mut w, num_ty_code(*ty));
                        }
                        put_u32(&mut w, *dst);
                        put_u32(&mut w, *operand);
                    }
                    MirInstr::Conv { dst, src } => {
                        if !family.allows_data_tags() {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "numeric conversion in a core-profile module".to_string(),
                            ));
                        }
                        put_u8(&mut w, OP_CONV);
                        put_u32(&mut w, *dst);
                        put_u32(&mut w, *src);
                    }
                    MirInstr::SchedSpawn {
                        callee,
                        capacity,
                        args,
                        dst,
                        singleton,
                    } => {
                        if args.len() > u8::MAX as usize {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.arity",
                                format!("sched spawn with {} args exceeds wire width", args.len()),
                            ));
                        }
                        put_u8(
                            &mut w,
                            if *singleton {
                                OP_SCHED_SINGLETON
                            } else {
                                OP_SCHED_SPAWN
                            },
                        );
                        put_u32(&mut w, *callee);
                        put_u32(&mut w, *capacity);
                        put_u8(&mut w, args.len() as u8);
                        for a in args {
                            put_u32(&mut w, *a);
                        }
                        put_u32(&mut w, *dst);
                    }
                    MirInstr::SchedSend { handle, msg } => {
                        put_u8(&mut w, OP_SCHED_SEND);
                        put_u32(&mut w, *handle);
                        put_u32(&mut w, *msg);
                    }
                    MirInstr::SchedAsk { handle, msg, dst } => {
                        put_u8(&mut w, OP_SCHED_ASK);
                        put_u32(&mut w, *handle);
                        put_u32(&mut w, *msg);
                        put_u32(&mut w, *dst);
                    }
                    MirInstr::SchedReply { value } => {
                        put_u8(&mut w, OP_SCHED_REPLY);
                        put_u32(&mut w, *value);
                    }
                    MirInstr::SchedStop { handle } => {
                        put_u8(&mut w, OP_SCHED_STOP);
                        put_u32(&mut w, *handle);
                    }
                    MirInstr::SchedSleep { ms } => {
                        put_u8(&mut w, OP_SCHED_SLEEP);
                        put_u32(&mut w, *ms);
                    }
                    MirInstr::SchedAwait { future, dst } => {
                        put_u8(&mut w, OP_SCHED_AWAIT);
                        put_u32(&mut w, *future);
                        put_u32(&mut w, *dst);
                    }
                    MirInstr::SchedFuture { closure, dst } => {
                        put_u8(&mut w, OP_SCHED_FUTURE);
                        put_u32(&mut w, *closure);
                        put_u32(&mut w, *dst);
                    }
                    MirInstr::SchedDetach { future } => {
                        put_u8(&mut w, OP_SCHED_DETACH);
                        put_u32(&mut w, *future);
                    }
                    MirInstr::SchedGo { callee, args } => {
                        if args.len() > u8::MAX as usize {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.arity",
                                format!("sched go with {} args exceeds wire width", args.len()),
                            ));
                        }
                        put_u8(&mut w, OP_SCHED_GO);
                        put_u32(&mut w, *callee);
                        put_u8(&mut w, args.len() as u8);
                        for a in args {
                            put_u32(&mut w, *a);
                        }
                    }
                    MirInstr::SchedRecv { dst } => {
                        put_u8(&mut w, OP_SCHED_RECV);
                        put_u32(&mut w, *dst);
                    }
                    MirInstr::SchedPort { dst } => {
                        put_u8(&mut w, OP_SCHED_PORT);
                        put_u32(&mut w, *dst);
                    }
                    MirInstr::SchedStopping { dst } => {
                        put_u8(&mut w, OP_SCHED_STOPPING);
                        put_u32(&mut w, *dst);
                    }
                    MirInstr::Call { callee, dst, args } => {
                        if args.len() > u8::MAX as usize {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.arity",
                                format!("call with {} args exceeds wire width", args.len()),
                            ));
                        }
                        put_u8(&mut w, OP_CALL);
                        match callee {
                            CalleeRef::Func(idx) => {
                                put_u8(&mut w, 0);
                                put_u32(&mut w, *idx);
                            }
                            CalleeRef::Import(idx) => {
                                put_u8(&mut w, 1);
                                put_u32(&mut w, *idx);
                            }
                        }
                        put_u32(&mut w, *dst);
                        put_u8(&mut w, args.len() as u8);
                        for a in args {
                            put_u32(&mut w, *a);
                        }
                    }
                    MirInstr::Clone { dst, src } => {
                        if !family.allows_owned_tags() {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "CLONE in a non-owned-profile module".to_string(),
                            ));
                        }
                        put_u8(&mut w, OP_CLONE);
                        put_u32(&mut w, *dst);
                        put_u32(&mut w, *src);
                    }
                    MirInstr::Move { dst, src } => {
                        if !family.allows_owned_tags() {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "MOVE in a non-owned-profile module".to_string(),
                            ));
                        }
                        put_u8(&mut w, OP_MOVE);
                        put_u32(&mut w, *dst);
                        put_u32(&mut w, *src);
                    }
                    MirInstr::View { dst, src } => {
                        if !family.allows_owned_tags() {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "VIEW in a non-owned-profile module".to_string(),
                            ));
                        }
                        put_u8(&mut w, OP_VIEW);
                        put_u32(&mut w, *dst);
                        put_u32(&mut w, *src);
                    }
                    MirInstr::MutRef { dst, src } => {
                        if !family.allows_owned_tags() {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "MUTREF in a non-owned-profile module".to_string(),
                            ));
                        }
                        put_u8(&mut w, OP_MUTREF);
                        put_u32(&mut w, *dst);
                        put_u32(&mut w, *src);
                    }
                    MirInstr::BorrowEnd { token } => {
                        if !family.allows_owned_tags() {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "BORROW_END in a non-owned-profile module".to_string(),
                            ));
                        }
                        put_u8(&mut w, OP_BORROW_END);
                        put_u32(&mut w, *token);
                    }
                    MirInstr::Drop { slot } => {
                        if !family.allows_owned_tags() {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "DROP in a non-owned-profile module".to_string(),
                            ));
                        }
                        put_u8(&mut w, OP_DROP);
                        put_u32(&mut w, *slot);
                    }
                    MirInstr::StrLen { dst, view } => {
                        if !family.allows_owned_tags() {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "str operations in a non-owned-profile module".to_string(),
                            ));
                        }
                        put_u8(&mut w, OP_STR_LEN);
                        put_u32(&mut w, *dst);
                        put_u32(&mut w, *view);
                    }
                    MirInstr::StrLenBytes { dst, view } => {
                        if !family.allows_owned_tags() {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "str operations in a non-owned-profile module".to_string(),
                            ));
                        }
                        put_u8(&mut w, OP_STR_LEN_BYTES);
                        put_u32(&mut w, *dst);
                        put_u32(&mut w, *view);
                    }
                    MirInstr::StrFind {
                        dst,
                        text,
                        pattern,
                        start,
                    } => {
                        if !family.allows_owned_tags() {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "text scan in a non-owned profile".into(),
                            ));
                        }
                        put_u8(&mut w, OP_STR_FIND);
                        for slot in [dst, text, pattern, start] {
                            put_u32(&mut w, *slot);
                        }
                    }
                    MirInstr::StrTrim { dst, view } => {
                        if !family.allows_owned_tags() {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "text scan in a non-owned profile".into(),
                            ));
                        }
                        put_u8(&mut w, OP_STR_TRIM);
                        put_u32(&mut w, *dst);
                        put_u32(&mut w, *view);
                    }
                    MirInstr::StrUpper { dst, view } | MirInstr::StrLower { dst, view } => {
                        if !family.allows_owned_tags() {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "text conversion in a non-owned profile".into(),
                            ));
                        }
                        let opcode = if matches!(instr, MirInstr::StrLower { .. }) {
                            OP_STR_LOWER
                        } else {
                            OP_STR_UPPER
                        };
                        put_u8(&mut w, opcode);
                        put_u32(&mut w, *dst);
                        put_u32(&mut w, *view);
                    }
                    MirInstr::StrCharAt { dst, view, index } => {
                        if !family.allows_owned_tags() {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "str operations in a non-owned-profile module".to_string(),
                            ));
                        }
                        put_u8(&mut w, OP_STR_CHAR_AT);
                        put_u32(&mut w, *dst);
                        put_u32(&mut w, *view);
                        put_u32(&mut w, *index);
                    }
                    MirInstr::StrSlice {
                        dst,
                        view,
                        start,
                        end,
                    } => {
                        if !family.allows_owned_tags() {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "str operations in a non-owned-profile module".to_string(),
                            ));
                        }
                        put_u8(&mut w, OP_STR_SLICE);
                        put_u32(&mut w, *dst);
                        put_u32(&mut w, *view);
                        put_u32(&mut w, *start);
                        put_u32(&mut w, *end);
                    }
                    MirInstr::StrConcat { dst, lhs, rhs } => {
                        if !family.allows_owned_tags() {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "str operations in a non-owned-profile module".to_string(),
                            ));
                        }
                        put_u8(&mut w, OP_STR_CONCAT);
                        put_u32(&mut w, *dst);
                        put_u32(&mut w, *lhs);
                        put_u32(&mut w, *rhs);
                    }
                    MirInstr::StrToOwned { dst, view } => {
                        if !family.allows_owned_tags() {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "str operations in a non-owned-profile module".to_string(),
                            ));
                        }
                        put_u8(&mut w, OP_STR_TO_OWNED);
                        put_u32(&mut w, *dst);
                        put_u32(&mut w, *view);
                    }
                    MirInstr::StrFromChar { dst, ch } => {
                        if !family.allows_owned_tags() {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "str operations in a non-owned-profile module".to_string(),
                            ));
                        }
                        put_u8(&mut w, OP_STR_FROM_CHAR);
                        put_u32(&mut w, *dst);
                        put_u32(&mut w, *ch);
                    }
                    MirInstr::StrCmp { eq, dst, lhs, rhs } => {
                        if !family.allows_owned_tags() {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "str operations in a non-owned-profile module".to_string(),
                            ));
                        }
                        put_u8(&mut w, OP_STR_CMP);
                        put_u8(&mut w, if *eq { 1 } else { 2 });
                        put_u32(&mut w, *dst);
                        put_u32(&mut w, *lhs);
                        put_u32(&mut w, *rhs);
                    }
                    MirInstr::CharToCodepoint { dst, ch } => {
                        if !family.allows_owned_tags() {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "char conversions in a non-owned-profile module".to_string(),
                            ));
                        }
                        put_u8(&mut w, OP_CHAR_TO_CODEPOINT);
                        put_u32(&mut w, *dst);
                        put_u32(&mut w, *ch);
                    }
                    MirInstr::CharFromCodepoint { dst, code } => {
                        if !family.allows_owned_tags() {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "char conversions in a non-owned-profile module".to_string(),
                            ));
                        }
                        put_u8(&mut w, OP_CHAR_FROM_CODEPOINT);
                        put_u32(&mut w, *dst);
                        put_u32(&mut w, *code);
                    }
                    MirInstr::FieldMove { dst, root, path } => {
                        if !family.allows_owned_tags() {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "field-move in a non-owned-profile module".to_string(),
                            ));
                        }
                        put_u8(&mut w, OP_FIELD_MOVE);
                        put_u32(&mut w, *dst);
                        put_u32(&mut w, *root);
                        put_u16(&mut w, path.len() as u16);
                        for seg in path {
                            put_u16(&mut w, *seg);
                        }
                    }
                    // PLAN-822 collections instructions (collections
                    // generation only).
                    // PLAN-1355: ARRAY_NEW — arrays generation only.
                    MirInstr::ArrayNew {
                        dst,
                        array_ty,
                        elems,
                    } => {
                        if !family.allows_collections_tags() {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "fixed-length arrays exist only in the collections-profile generation"
                                    .to_string(),
                            ));
                        }
                        put_u8(&mut w, OP_ARRAY_NEW);
                        put_u32(&mut w, *dst);
                        put_u32(&mut w, *array_ty);
                        put_u32(&mut w, elems.len() as u32);
                        for e in elems {
                            put_u32(&mut w, *e);
                        }
                    }
                    MirInstr::ListNew { dst, list_ty, cap } => {
                        if !family.allows_collections_tags() && !elem_view_owned {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "list operations in a non-collections-profile module".to_string(),
                            ));
                        }
                        put_u8(&mut w, OP_LIST_NEW);
                        put_u32(&mut w, *dst);
                        put_u32(&mut w, *list_ty);
                        put_u32(&mut w, *cap);
                    }
                    MirInstr::ListLen { dst, src } => {
                        if !family.allows_collections_tags() && !elem_view_owned {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "list operations in a non-collections-profile module".to_string(),
                            ));
                        }
                        put_u8(&mut w, OP_LIST_LEN);
                        put_u32(&mut w, *dst);
                        put_u32(&mut w, *src);
                    }
                    MirInstr::ListCap { dst, src } => {
                        if !family.allows_collections_tags() && !elem_view_owned {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "list operations in a non-collections-profile module".to_string(),
                            ));
                        }
                        put_u8(&mut w, OP_LIST_CAP);
                        put_u32(&mut w, *dst);
                        put_u32(&mut w, *src);
                    }
                    MirInstr::ListGet { dst, base, index } => {
                        if !family.allows_collections_tags() && !elem_view_owned {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "list operations in a non-collections-profile module".to_string(),
                            ));
                        }
                        put_u8(&mut w, OP_LIST_GET);
                        put_u32(&mut w, *dst);
                        put_u32(&mut w, *base);
                        put_u32(&mut w, *index);
                    }
                    MirInstr::ListPush { root, value } => {
                        if !family.allows_collections_tags() && !elem_view_owned {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "list operations in a non-collections-profile module".to_string(),
                            ));
                        }
                        put_u8(&mut w, OP_LIST_PUSH);
                        put_u32(&mut w, *root);
                        put_u32(&mut w, *value);
                    }
                    MirInstr::ListInsert { root, index, value } => {
                        if !family.allows_collections_tags() && !elem_view_owned {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "list operations in a non-collections-profile module".to_string(),
                            ));
                        }
                        put_u8(&mut w, OP_LIST_INSERT);
                        put_u32(&mut w, *root);
                        put_u32(&mut w, *index);
                        put_u32(&mut w, *value);
                    }
                    MirInstr::ListSet { root, index, value } => {
                        if !family.allows_collections_tags() && !elem_view_owned {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "list operations in a non-collections-profile module".to_string(),
                            ));
                        }
                        put_u8(&mut w, OP_LIST_SET);
                        put_u32(&mut w, *root);
                        put_u32(&mut w, *index);
                        put_u32(&mut w, *value);
                    }
                    MirInstr::ListRemove { dst, root, index } => {
                        if !family.allows_collections_tags() && !elem_view_owned {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "list operations in a non-collections-profile module".to_string(),
                            ));
                        }
                        put_u8(&mut w, OP_LIST_REMOVE);
                        put_u32(&mut w, *dst);
                        put_u32(&mut w, *root);
                        put_u32(&mut w, *index);
                    }
                    MirInstr::ListFieldGet {
                        dst,
                        base,
                        index,
                        path,
                    } => {
                        if !family.allows_collections_tags() && !elem_view_owned {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "list operations in a non-collections-profile module".to_string(),
                            ));
                        }
                        put_u8(&mut w, OP_LIST_FIELD_GET);
                        put_u32(&mut w, *dst);
                        put_u32(&mut w, *base);
                        put_u32(&mut w, *index);
                        put_u16(&mut w, path.len() as u16);
                        for seg in path {
                            put_u16(&mut w, *seg);
                        }
                    }
                    MirInstr::ListFieldView {
                        dst,
                        base,
                        index,
                        path,
                    } => {
                        if !family.allows_collections_tags() && !elem_view_owned {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "list operations in a non-collections-profile module".to_string(),
                            ));
                        }
                        put_u8(&mut w, OP_LIST_FIELD_VIEW);
                        put_u32(&mut w, *dst);
                        put_u32(&mut w, *base);
                        put_u32(&mut w, *index);
                        put_u16(&mut w, path.len() as u16);
                        for seg in path {
                            put_u16(&mut w, *seg);
                        }
                    }
                    MirInstr::ListFieldSet {
                        root,
                        index,
                        path,
                        value,
                    } => {
                        if !family.allows_collections_tags() && !elem_view_owned {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "list operations in a non-collections-profile module".to_string(),
                            ));
                        }
                        put_u8(&mut w, OP_LIST_FIELD_SET);
                        put_u32(&mut w, *root);
                        put_u32(&mut w, *index);
                        put_u16(&mut w, path.len() as u16);
                        for seg in path {
                            put_u16(&mut w, *seg);
                        }
                        put_u32(&mut w, *value);
                    }
                    MirInstr::VariantPack {
                        dst,
                        variant_ty,
                        disc,
                        payload,
                    } => {
                        if !family.allows_collections_tags() {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "variant operations in a non-collections-profile module"
                                    .to_string(),
                            ));
                        }
                        put_u8(&mut w, OP_VARIANT_PACK);
                        put_u32(&mut w, *dst);
                        put_u32(&mut w, *variant_ty);
                        put_u32(&mut w, *disc);
                        match payload {
                            Some(p) => {
                                put_u8(&mut w, 1);
                                put_u32(&mut w, *p);
                            }
                            None => put_u8(&mut w, 0),
                        }
                    }
                    MirInstr::VariantDisc { dst, src } => {
                        if !family.allows_collections_tags() {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "variant operations in a non-collections-profile module"
                                    .to_string(),
                            ));
                        }
                        put_u8(&mut w, OP_VARIANT_DISC);
                        put_u32(&mut w, *dst);
                        put_u32(&mut w, *src);
                    }
                    MirInstr::VariantGuard { dst, src, disc } => {
                        if !family.allows_collections_tags() {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "variant operations in a non-collections-profile module"
                                    .to_string(),
                            ));
                        }
                        put_u8(&mut w, OP_VARIANT_GUARD);
                        put_u32(&mut w, *dst);
                        put_u32(&mut w, *src);
                        put_u32(&mut w, *disc);
                    }
                    MirInstr::VariantProject { dst, root, disc } => {
                        if !family.allows_collections_tags() {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "variant operations in a non-collections-profile module"
                                    .to_string(),
                            ));
                        }
                        put_u8(&mut w, OP_VARIANT_PROJECT);
                        put_u32(&mut w, *dst);
                        put_u32(&mut w, *root);
                        put_u32(&mut w, *disc);
                    }
                    MirInstr::VariantSwitch {
                        root,
                        disc,
                        payload,
                    } => {
                        if !family.allows_collections_tags() {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "variant operations in a non-collections-profile module"
                                    .to_string(),
                            ));
                        }
                        put_u8(&mut w, OP_VARIANT_SWITCH);
                        put_u32(&mut w, *root);
                        put_u32(&mut w, *disc);
                        match payload {
                            Some(p) => {
                                put_u8(&mut w, 1);
                                put_u32(&mut w, *p);
                            }
                            None => put_u8(&mut w, 0),
                        }
                    }
                    MirInstr::ListPlace { dst, base, index } => {
                        if !family.allows_collections_tags() && !elem_view_owned {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "place operations in a non-collections-profile module".to_string(),
                            ));
                        }
                        put_u8(&mut w, OP_LIST_PLACE);
                        put_u32(&mut w, *dst);
                        put_u32(&mut w, *base);
                        put_u32(&mut w, *index);
                    }
                    MirInstr::PlaceGet { dst, src } => {
                        if !family.allows_collections_tags() {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "place operations in a non-collections-profile module".to_string(),
                            ));
                        }
                        put_u8(&mut w, OP_PLACE_GET);
                        put_u32(&mut w, *dst);
                        put_u32(&mut w, *src);
                    }
                    MirInstr::PlaceSet { place, value } => {
                        if !family.allows_collections_tags() {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "place operations in a non-collections-profile module".to_string(),
                            ));
                        }
                        put_u8(&mut w, OP_PLACE_SET);
                        put_u32(&mut w, *place);
                        put_u32(&mut w, *value);
                    }
                    // -- PLAN-823 closure opcodes --------------------------
                    MirInstr::CreateClosure {
                        dst,
                        callee,
                        captures,
                    } => {
                        if !family.allows_closures_tags() {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "closure operations in a non-closures-profile module".to_string(),
                            ));
                        }
                        if captures.len() > u8::MAX as usize {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.arity",
                                format!(
                                    "create-closure with {} captures exceeds wire width",
                                    captures.len()
                                ),
                            ));
                        }
                        put_u8(&mut w, OP_CREATE_CLOSURE);
                        put_u32(&mut w, *dst);
                        encode_callee(&mut w, callee);
                        put_u8(&mut w, captures.len() as u8);
                        for c in captures {
                            put_u8(&mut w, capture_kind_code(c.kind));
                            put_u32(&mut w, c.src);
                        }
                    }
                    MirInstr::CallClosure { dst, closure, args } => {
                        if !family.allows_closures_tags() {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "closure operations in a non-closures-profile module".to_string(),
                            ));
                        }
                        if args.len() > u8::MAX as usize {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.arity",
                                format!("call-closure with {} args exceeds wire width", args.len()),
                            ));
                        }
                        put_u8(&mut w, OP_CALL_CLOSURE);
                        put_u32(&mut w, *dst);
                        put_u32(&mut w, *closure);
                        put_u8(&mut w, args.len() as u8);
                        for a in args {
                            put_u32(&mut w, *a);
                        }
                    }
                    MirInstr::EnvGet { dst, field } => {
                        if !family.allows_closures_tags() {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "closure operations in a non-closures-profile module".to_string(),
                            ));
                        }
                        put_u8(&mut w, OP_ENV_GET);
                        put_u32(&mut w, *dst);
                        put_u16(&mut w, *field);
                    }
                    // -- PLAN-824 dynamic surface (encode) -----------------
                    MirInstr::DynPack { dst, src } => {
                        if !family.allows_dynamic_tags() && !elem_view_collections {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "DYN operations in a non-dynamic-profile module".to_string(),
                            ));
                        }
                        put_u8(&mut w, OP_DYN_PACK);
                        put_u32(&mut w, *dst);
                        put_u32(&mut w, *src);
                    }
                    MirInstr::DynIs { dst, src, ty } => {
                        if !family.allows_dynamic_tags() && !elem_view_collections {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "DYN operations in a non-dynamic-profile module".to_string(),
                            ));
                        }
                        put_u8(&mut w, OP_DYN_IS);
                        put_u32(&mut w, *dst);
                        put_u32(&mut w, *src);
                        put_u32(&mut w, *ty);
                    }
                    MirInstr::DynTake { dst, src, ty } => {
                        if !family.allows_dynamic_tags() && !elem_view_collections {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "DYN operations in a non-dynamic-profile module".to_string(),
                            ));
                        }
                        put_u8(&mut w, OP_DYN_TAKE);
                        put_u32(&mut w, *dst);
                        put_u32(&mut w, *src);
                        put_u32(&mut w, *ty);
                    }
                    // -- PLAN-964 object/dynamic surface (encode) -----------
                    MirInstr::ObjectNew { dst, keys, vals } => {
                        if !family.allows_dynamic_tags() && !elem_view_collections {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "OBJECT operations in a non-dynamic-profile module".to_string(),
                            ));
                        }
                        if keys.len() != vals.len() {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.shape",
                                "OBJECT_NEW key/value count mismatch".to_string(),
                            ));
                        }
                        put_u8(&mut w, OP_OBJECT_NEW);
                        put_u32(&mut w, *dst);
                        put_u16(&mut w, keys.len() as u16);
                        for k in keys {
                            put_u32(&mut w, *k);
                        }
                        for v in vals {
                            put_u32(&mut w, *v);
                        }
                    }
                    MirInstr::ObjectGet {
                        dst,
                        obj,
                        key,
                        elem,
                    } => {
                        if !family.allows_dynamic_tags() && !elem_view_collections {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "OBJECT operations in a non-dynamic-profile module".to_string(),
                            ));
                        }
                        put_u8(&mut w, OP_OBJECT_GET);
                        put_u32(&mut w, *dst);
                        put_u32(&mut w, *obj);
                        put_u32(&mut w, *key);
                        put_u32(&mut w, *elem);
                    }
                    MirInstr::ObjectSet { obj, key, value } => {
                        if !family.allows_dynamic_tags() && !elem_view_collections {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "OBJECT operations in a non-dynamic-profile module".to_string(),
                            ));
                        }
                        put_u8(&mut w, OP_OBJECT_SET);
                        put_u32(&mut w, *obj);
                        put_u32(&mut w, *key);
                        put_u32(&mut w, *value);
                    }
                    MirInstr::TextDisplay { dst, src } => {
                        if !family.allows_data_tags() {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "TEXT_DISPLAY in a non-data-profile module".to_string(),
                            ));
                        }
                        put_u8(&mut w, OP_TEXT_DISPLAY);
                        put_u32(&mut w, *dst);
                        put_u32(&mut w, *src);
                    }
                    MirInstr::Trace { event } => {
                        put_u8(&mut w, OP_TRACE);
                        put_u8(
                            &mut w,
                            match event {
                                TraceEvent::MarkA => 1,
                                TraceEvent::MarkB => 2,
                            },
                        );
                    }
                    MirInstr::FieldGet { dst, base, path } => {
                        if !family.allows_data_tags() {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "FIELD_GET in a core-profile module".to_string(),
                            ));
                        }
                        put_u8(&mut w, OP_FIELD_GET);
                        put_u32(&mut w, *dst);
                        put_u32(&mut w, *base);
                        put_u16(&mut w, path.len() as u16);
                        for seg in path {
                            put_u16(&mut w, *seg);
                        }
                    }
                    MirInstr::FieldSet { root, path, value } => {
                        if !family.allows_data_tags() {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "FIELD_SET in a core-profile module".to_string(),
                            ));
                        }
                        put_u8(&mut w, OP_FIELD_SET);
                        put_u32(&mut w, *root);
                        put_u16(&mut w, path.len() as u16);
                        for seg in path {
                            put_u16(&mut w, *seg);
                        }
                        put_u32(&mut w, *value);
                    }
                    MirInstr::Aggregate {
                        dst,
                        record_ty,
                        operands,
                    } => {
                        if !family.allows_data_tags() {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.profile",
                                "AGGREGATE in a core-profile module".to_string(),
                            ));
                        }
                        if operands.len() > u16::MAX as usize {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.encode.arity",
                                format!(
                                    "aggregate with {} operands exceeds wire width",
                                    operands.len()
                                ),
                            ));
                        }
                        put_u8(&mut w, OP_AGGREGATE);
                        put_u32(&mut w, *dst);
                        put_u32(&mut w, *record_ty);
                        put_u16(&mut w, operands.len() as u16);
                        for o in operands {
                            put_u32(&mut w, *o);
                        }
                    }
                }
            }
            match &b.term {
                Terminator::Jump { target } => {
                    put_u8(&mut w, TERM_JUMP);
                    put_u32(&mut w, *target);
                }
                Terminator::Branch { cond, then, else_ } => {
                    put_u8(&mut w, TERM_BRANCH);
                    put_u32(&mut w, *cond);
                    put_u32(&mut w, *then);
                    put_u32(&mut w, *else_);
                }
                Terminator::Return { value } => {
                    put_u8(&mut w, TERM_RETURN);
                    put_u32(&mut w, *value);
                }
                Terminator::Invoke {
                    normal,
                    unwind,
                    message,
                } => {
                    put_u8(&mut w, TERM_INVOKE);
                    put_u32(&mut w, *normal);
                    put_u32(&mut w, *unwind);
                    put_u32(&mut w, *message);
                }
                Terminator::Raise {
                    message,
                    target,
                    destination,
                    source: (start, end),
                } => {
                    put_u8(&mut w, TERM_RAISE);
                    put_u32(&mut w, *message);
                    put_u32(&mut w, *target);
                    put_u32(&mut w, *destination);
                    put_u32(&mut w, *start);
                    put_u32(&mut w, *end);
                }
                Terminator::LangFail { message, source } => {
                    let tag = if source.is_some() {
                        TERM_LANG_FAIL_AT
                    } else {
                        TERM_LANG_FAIL
                    };
                    put_u8(&mut w, tag);
                    put_u32(&mut w, *message);
                    if let Some((start, end)) = source {
                        put_u32(&mut w, *start);
                        put_u32(&mut w, *end);
                    }
                }
            }
        }
        // r8 env contract: each function record closes with its declared
        // env layout (read right after the blocks in the decoder) —
        // closures generation only; other families' formats are frozen.
        if family == WireFamily::Closures {
            write_env_decl(&mut w, &f.env);
        } else if f.env.is_some() {
            return Err(AbcDecodeError::fmt_err(
                "abc.encode.profile",
                format!(
                    "function `{}` declares an env outside the closures profile",
                    f.name
                ),
            ));
        }
    }
    // Source-map sidecar (diagnostics only; logical identity, no paths).
    if has_sidecar {
        w.status()?;
        let sc_len = m
            .funcs
            .iter()
            .try_fold(0usize, |size, f| {
                size.checked_add(12)?
                    .checked_add(f.spans.len().checked_mul(16)?)
            })
            .filter(|size| *size <= u32::MAX as usize)
            .ok_or_else(|| {
                AbcDecodeError::fmt_err(
                    "abc.encode.sidecar-length",
                    "source sidecar exceeds wire width".into(),
                )
            })?;
        put_u32(&mut w, sc_len as u32);
        for f in &m.funcs {
            w.push(&f.source_snapshot.to_le_bytes());
            put_u32(&mut w, f.spans.len() as u32);
            for (instr, sp) in &f.spans {
                put_u32(&mut w, *instr);
                put_u32(&mut w, sp.func);
                put_u32(&mut w, sp.start);
                put_u32(&mut w, sp.end);
            }
        }
    }
    // Trailer checksum.
    let mut out = w.finish(family)?;
    // PLAN-1355: the arrays generation overrides the family's version.
    out.version = wire_version;
    // Trailer rides as one final page (≤ 8 bytes, page budget trivially ok).
    out.total_len += 8;
    if expected.is_some() {
        out.pages.push(out.checksum.to_le_bytes().to_vec());
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Decode
// ---------------------------------------------------------------------------

/// Decoded ABC: the reconstructed (unchecked) MIR module plus identity.
#[derive(Debug)]
pub struct DecodedAbc {
    pub version: u16,
    pub profile: u16,
    pub module: MirModule,
}

struct Cursor<'a> {
    data: &'a [u8],
    pos: usize,
    steps: u64,
}

impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], AbcDecodeError> {
        self.steps += 1;
        if self.steps > crate::contract::MAX_VERIFY_WORK_STEPS {
            return Err(AbcDecodeError::Resource {
                kind: ResourceKind::VerifySteps,
                message: "decode exceeded the work-step budget".to_string(),
            });
        }
        let end = self.pos.checked_add(n).ok_or_else(|| {
            AbcDecodeError::fmt_err(
                "abc.decode.length-overflow",
                "length arithmetic overflow".to_string(),
            )
        })?;
        if end > self.data.len() {
            return Err(AbcDecodeError::fmt_err(
                "abc.decode.truncated",
                format!(
                    "need {} bytes at offset {}, stream has {}",
                    n,
                    self.pos,
                    self.data.len()
                ),
            ));
        }
        let s = &self.data[self.pos..end];
        self.pos = end;
        Ok(s)
    }

    fn u8(&mut self) -> Result<u8, AbcDecodeError> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, AbcDecodeError> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }
    fn u32(&mut self) -> Result<u32, AbcDecodeError> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn u64(&mut self) -> Result<u64, AbcDecodeError> {
        let b = self.take(8)?;
        Ok(u64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }
    fn i32(&mut self) -> Result<i32, AbcDecodeError> {
        Ok(self.u32()? as i32)
    }
}

/// Decode flat ABC bytes (pages already concatenated) into an unchecked
/// module. Structure-only: identity checks, checked arithmetic, quotas,
/// unknown version/opcode rejection, bool legality, index bounds.
pub fn decode_abc(bytes: &[u8]) -> Result<DecodedAbc, AbcDecodeError> {
    decode_abc_limited(bytes, crate::contract::MAX_DECODED_MODULE_BYTES)
}

/// A composing host can tighten the original decode partition to its remaining
/// live allowance. Wire input and table limits remain unchanged.
pub fn decode_abc_limited(bytes: &[u8], maximum: usize) -> Result<DecodedAbc, AbcDecodeError> {
    let maximum = maximum.min(crate::contract::MAX_DECODED_MODULE_BYTES);
    if bytes.len() > crate::contract::MAX_ABC_INPUT_BYTES {
        return Err(AbcDecodeError::Resource {
            kind: ResourceKind::InputTooLarge,
            message: format!(
                "ABC input {} exceeds {}",
                bytes.len(),
                crate::contract::MAX_INPUT_BYTES
            ),
        });
    }
    if bytes.len() < 4 + 2 + 2 + 2 + 2 + 5 * 4 + 8 {
        return Err(AbcDecodeError::fmt_err(
            "abc.decode.truncated",
            "header shorter than its fixed layout".to_string(),
        ));
    }
    // Trailer checksum over everything before the last 8 bytes.
    let body_len = bytes.len() - 8;
    let want = u64::from_le_bytes(bytes[body_len..].try_into().expect("8 bytes"));
    let got = fnv1a64(&bytes[..body_len]);
    if want != got {
        return Err(AbcDecodeError::fmt_err(
            "abc.decode.checksum",
            format!(
                "trailer checksum mismatch: stored {:016x}, computed {:016x}",
                want, got
            ),
        ));
    }
    let mut c = Cursor {
        data: &bytes[..body_len],
        pos: 0,
        steps: 0,
    };
    let magic = c.take(4)?;
    // PLAN-1355: the arrays generation rides the `AVAD` magic family at
    // version 6 with the module's own profile id.
    let mut arrays_gen = false;
    let family = if magic == ABC_FOREIGN_MAGIC {
        WireFamily::ForeignScalar
    } else if magic == ABC_MAGIC {
        WireFamily::Core
    } else if magic == crate::contract::ABC_HOST_CONSOLE_MAGIC {
        WireFamily::HostConsole
    } else if magic == crate::contract::ABC_ENTRY_UNIT_MAGIC {
        // PLAN-862: a SEPARATE magic family (AVAU), not an AVAD version.
        WireFamily::EntryUnit
    } else if magic == crate::contract::ABC_DATA_MAGIC {
        // Same magic family, DIFFERENT format generations: the version
        // field (below) selects v1=data / v2=owned / v3=collections /
        // v4=dynamic / v5=closures; a payload of another generation in this build's
        // reader is a controlled `abc.decode.version` rejection (798 r6
        // generation isolation; never read as the other generation's
        // semantics).
        let ver = bytes.get(4..6).map(|v| u16::from_le_bytes([v[0], v[1]]));
        let pid = bytes.get(6..8).map(|v| u16::from_le_bytes([v[0], v[1]]));
        if ver == Some(crate::contract::ABC_ARRAYS_VERSION) {
            arrays_gen = true;
            match pid {
                Some(crate::contract::ABC_PROFILE_COLLECTIONS) => WireFamily::Collections,
                Some(crate::contract::ABC_PROFILE_CLOSURES) => WireFamily::Closures,
                Some(crate::contract::ABC_PROFILE_DYNAMIC) => WireFamily::Dynamic,
                // Any other profile id at this version is rejected below.
                _ => WireFamily::Data,
            }
        } else if ver == Some(crate::contract::ABC_OWNED_VERSION) {
            WireFamily::Owned
        } else if ver == Some(crate::contract::ABC_COLLECTIONS_VERSION) {
            WireFamily::Collections
        } else if bytes.get(4..6).map(|v| u16::from_le_bytes([v[0], v[1]]))
            == Some(crate::contract::ABC_CLOSURES_VERSION)
        {
            WireFamily::Closures
        } else if ver == Some(crate::contract::ABC_DYNAMIC_VERSION) {
            WireFamily::Dynamic
        } else {
            WireFamily::Data
        }
    } else {
        return Err(AbcDecodeError::fmt_err(
            "abc.decode.magic",
            "neither an AVAB nor an AVAD stream".to_string(),
        ));
    };
    let version = c.u16()?;
    if version != family.version() && !(arrays_gen && version == crate::contract::ABC_ARRAYS_VERSION)
    {
        return Err(AbcDecodeError::fmt_err(
            "abc.decode.version",
            format!(
                "unknown {} wire version {} (this build accepts {})",
                if family == WireFamily::Core {
                    "AVAB"
                } else {
                    "AVAD"
                },
                version,
                family.version()
            ),
        ));
    }
    let profile = c.u16()?;
    if profile != family.profile_id() {
        return Err(AbcDecodeError::fmt_err(
            "abc.decode.profile",
            format!(
                "unknown ABC profile id {} (this wire family accepts {})",
                profile,
                family.profile_id()
            ),
        ));
    }
    let flags = c.u16()?;
    if flags & !(FLAG_SOURCE_SIDECAR | FLAG_IS_UNIT) != 0 {
        return Err(AbcDecodeError::fmt_err(
            "abc.decode.flags",
            format!("unknown flag bits {:x}", flags),
        ));
    }
    let reserved = c.u16()?;
    if reserved != 0 {
        return Err(AbcDecodeError::fmt_err(
            "abc.decode.reserved",
            "reserved field must be zero".to_string(),
        ));
    }
    // PLAN-862: the entry-unit family carries the entry KIND byte here.
    let mut entry_kind: Option<crate::mir::EntryKind> = None;
    if family.allows_unit_tags() {
        entry_kind = match c.u8()? {
            0 => Some(crate::mir::EntryKind::Int),
            1 => Some(crate::mir::EntryKind::Unit),
            other => {
                return Err(AbcDecodeError::fmt_err(
                    "abc.decode.entry-kind",
                    format!("unknown entry kind {other} (this build accepts int/unit)"),
                ))
            }
        };
    }
    let n_types = c.u32()? as usize;
    let n_consts = c.u32()? as usize;
    let n_imports = c.u32()? as usize;
    let n_funcs = c.u32()? as usize;
    let entry = c.u32()?;
    let n_caps = c.u16()? as usize;
    // Quota: counts alone are bounded by the frozen table budget (checked
    // again post-assembly by the verifier; checked HERE before allocation).
    if n_types
        .saturating_add(n_consts)
        .saturating_add(n_imports)
        .saturating_add(n_funcs)
        > crate::contract::MAX_TABLE_ENTRIES
    {
        return Err(AbcDecodeError::Resource {
            kind: ResourceKind::TableEntries,
            message: format!(
                "header table counts exceed {}",
                crate::contract::MAX_TABLE_ENTRIES
            ),
        });
    }
    // F798-R6-05: cumulative decode-memory guard, checked BEFORE each
    // table's allocation. The whole-module heap estimate accumulates as
    // tables decode (module tables, per-function slot/block/instruction
    // tables, strings, spans); crossing the frozen decode partition budget
    // rejects as `av.resource.decode-memory` — decode itself must never
    // finish (let alone hand out) an over-budget object. Per-element
    // estimates mirror `MirModule::heap_estimate` semantics.
    let mut decoded_est: usize = 0;
    {
        let est_vec_overhead = std::mem::size_of::<usize>() * 3;
        decoded_est += std::mem::size_of::<MirModule>()
            + std::mem::size_of::<String>() * 3
            + n_caps * std::mem::size_of::<String>()
            + est_vec_overhead * 5
            + n_types * (std::mem::size_of::<MirType>() + 4)
            + n_consts * std::mem::size_of::<MirConst>()
            + n_imports
                .saturating_mul(std::mem::size_of::<MirImport>() + std::mem::size_of::<String>())
            + n_funcs.saturating_mul(
                std::mem::size_of::<MirFunction>()
                    + std::mem::size_of::<String>()
                    + est_vec_overhead,
            );
    }
    if decoded_est > maximum {
        return Err(AbcDecodeError::Resource {
            kind: ResourceKind::DecodeMemory,
            message: format!(
                "header alone estimates {} decoded bytes, above the frozen {} budget",
                decoded_est, maximum
            ),
        });
    }
    macro_rules! decode_mem {
        ($add:expr, $what:expr) => {{
            decoded_est = decoded_est.saturating_add($add);
            if decoded_est > maximum {
                return Err(AbcDecodeError::Resource {
                    kind: ResourceKind::DecodeMemory,
                    message: format!(
                        "decoding {} pushes the decoded-heap estimate to {} bytes, above the frozen {} budget",
                        $what,
                        decoded_est,
                        maximum
                    ),
                });
            }
        }};
    }

    let mut capabilities = Vec::with_capacity(n_caps);

    for _ in 0..n_caps {
        let n = c.u16()? as usize;
        decode_mem!(n, "a capability string");
        let cb = c.take(n)?.to_vec();
        capabilities.push(String::from_utf8(cb).map_err(|_| {
            AbcDecodeError::fmt_err(
                "abc.decode.capability-utf8",
                "capability is not UTF-8".to_string(),
            )
        })?);
    }
    let mut host_imports = Vec::new();
    // Dynamic packages without host imports keep the existing wire layout.
    let dynamic_event_hosts = family == WireFamily::Dynamic
        && dynamic_event_host_capabilities(&capabilities)
        && c.data[c.pos..].starts_with(b"HOST");
    let elem_view_collections = family == WireFamily::Collections
        && capabilities
            .iter()
            .any(|c| c == crate::contract::AGE_ELEM_VIEW_CAPABILITY);
    let host_section = family.carries_host_section(elem_view_collections || dynamic_event_hosts);
    if host_section {
        if c.take(4)? != b"HOST" {
            return Err(AbcDecodeError::fmt_err(
                "abc.decode.host-section",
                "missing host-import section".into(),
            ));
        }
        let n = c.u16()? as usize;
        if n > crate::platform_io::MAX_TOTAL_HOST_IMPORTS {
            return Err(AbcDecodeError::fmt_err(
                "abc.decode.host-section",
                "too many host imports".into(),
            ));
        }
        decode_mem!(
            n * std::mem::size_of::<MirHostImport>(),
            "host import records"
        );
        host_imports.reserve_exact(n);
        for _ in 0..n {
            let mut fields = [String::new(), String::new(), String::new()];
            for field in &mut fields {
                let len = c.u16()? as usize;
                if len > 128 {
                    return Err(AbcDecodeError::fmt_err(
                        "abc.decode.host-section",
                        "host field exceeds 128 bytes".into(),
                    ));
                }
                decode_mem!(len, "a host import field");
                *field = std::str::from_utf8(c.take(len)?)
                    .map_err(|_| {
                        AbcDecodeError::fmt_err(
                            "abc.decode.host-section",
                            "invalid host field UTF-8".into(),
                        )
                    })?
                    .to_string();
            }
            let [category, symbol, capability] = fields;
            host_imports.push(MirHostImport {
                category,
                symbol,
                capability,
                sig: c.u32()?,
                max_call_bytes: c.u32()?,
            });
        }
        if dynamic_event_hosts
            && (host_imports.is_empty() || !host_imports.iter().all(|h| event_host_symbol(&h.symbol)))
        {
            return Err(AbcDecodeError::fmt_err(
                "abc.decode.host-section",
                "dynamic event imports must belong to the HTTP or JSON contracts".into(),
            ));
        }
    }
    let owner_schema = match family {
        WireFamily::ForeignScalar => ABC_FOREIGN_SCHEMA,
        WireFamily::Core => crate::contract::ABC_SCHEMA,
        WireFamily::Data => crate::contract::ABC_DATA_SCHEMA,
        WireFamily::Owned => crate::contract::ABC_OWNED_SCHEMA,
        WireFamily::Collections => crate::contract::ABC_COLLECTIONS_SCHEMA,
        WireFamily::Closures => crate::contract::ABC_CLOSURES_SCHEMA,
        WireFamily::Dynamic => crate::contract::ABC_DYNAMIC_SCHEMA,
        WireFamily::EntryUnit => crate::contract::ABC_ENTRY_UNIT_SCHEMA,
        WireFamily::HostConsole => crate::contract::ABC_HOST_CONSOLE_SCHEMA,
    };
    decode_mem!(
        (n_funcs + 1) * owner_schema.len() + 128,
        "owner and profile strings"
    );
    let mut module = MirModule {
        host_imports,
        // PLAN-960: global cells and init order live on the linked program
        // snapshot, never on the wire.
        globals: Vec::new(),
        init: Vec::new(),
        profile: match family {
            WireFamily::Core | WireFamily::ForeignScalar => crate::contract::AV_PROFILE.to_string(),
            WireFamily::Data => crate::contract::AV_DATA_PROFILE.to_string(),
            WireFamily::Owned => crate::contract::AV_OWNED_PROFILE.to_string(),
            WireFamily::Collections => crate::contract::AV_COLLECTIONS_PROFILE.to_string(),
            WireFamily::Closures => crate::contract::AV_CLOSURES_PROFILE.to_string(),
            WireFamily::Dynamic => crate::contract::AV_DYNAMIC_PROFILE.to_string(),
            // PLAN-862: the entry-unit family (new magic, wire v1).
            WireFamily::EntryUnit => crate::contract::AV_ENTRY_UNIT_PROFILE.to_string(),
            WireFamily::HostConsole => crate::contract::AV_HOST_CONSOLE_PROFILE.to_string(),
        },
        // PLAN-862: filled from the wire header for the entry-unit family
        // and None for every earlier generation (their bytes carry no
        // kind; their contract is the profile itself).
        entry_kind,
        owner: OwnerScope {
            schema: owner_schema.into(),
            module: String::new(),
        },
        // F798-R11-02: the kind is read from the WIRE flag, never
        // inferred from the function count — a single-function whole
        // module (direct self/mutual calls allowed) round-trips as a
        // module, and a split unit stays a unit.
        is_unit: flags & FLAG_IS_UNIT != 0,
        types: Vec::with_capacity(n_types),
        consts: Vec::with_capacity(n_consts),
        imports: Vec::with_capacity(n_imports),
        funcs: Vec::with_capacity(n_funcs),
        entry,
        capabilities,
    };
    // NOTE: owner identity is envelope-level (probe cache); the wire carries
    // structural content. The probe re-stamps owner before verify.

    // PLAN-117（round-26）：Owned 线族的 List 类型门标记（capabilities 已入
    // module——类型表解码前取布尔）。
    let elem_view_owned =
        family == WireFamily::Owned
            && module
                .capabilities
                .iter()
                .any(|c| c == crate::contract::AGE_ELEM_VIEW_CAPABILITY);

    // Types.
    for _ in 0..n_types {
        let tag = c.u8()?;
        match tag {
            TY_I32 => module.types.push(MirType::I32),
            TY_BOOL => module.types.push(MirType::Bool),
            TY_FN => {
                let n = c.u32()? as usize;
                if n > u8::MAX as usize {
                    return Err(AbcDecodeError::fmt_err(
                        "abc.decode.sig-arity",
                        format!("signature arity {} exceeds wire width", n),
                    ));
                }
                decode_mem!(n * 4 + 24, "a signature parameter table");
                let mut params = Vec::with_capacity(n);
                for _ in 0..n {
                    params.push(c.u32()?);
                }
                let result = c.u32()?;
                module.types.push(MirType::Fn(FnSig { params, result }));
            }
            TY_CHAR if family.allows_owned_tags() => module.types.push(MirType::Char),
            // PLAN-117（round-41）：f32 类型行（collections 面经 uses_f32
            // 发射；PLAN-981 f32 面——文本/集合 descriptor 均已收录）。
            TY_F32 if family.allows_owned_tags() => module.types.push(MirType::F32),
            TY_STR if family.allows_owned_tags() => module.types.push(MirType::Str),
            TY_STRVIEW if family.allows_owned_tags() => module.types.push(MirType::StrView),
            TY_MUTREF if family.allows_owned_tags() => module.types.push(MirType::MutRef),
            TY_I64 if family.allows_data_tags() => module.types.push(MirType::I64),
            TY_U64 if family.allows_data_tags() => module.types.push(MirType::U64),
            TY_F32 if family.allows_data_tags() => module.types.push(MirType::F32),
            // PLAN-961 numeric surface: narrow-integer type tags.
            TY_I8 if family.allows_data_tags() => module.types.push(MirType::I8),
            TY_U8 if family.allows_data_tags() => module.types.push(MirType::U8),
            TY_U32 if family.allows_data_tags() => module.types.push(MirType::U32),
            TY_F64 if family.allows_data_tags() => module.types.push(MirType::F64),
            TY_RECORD if family.allows_data_tags() => {
                let olen = c.u16()? as usize;
                decode_mem!(olen + 24, "a record owner module");
                let owner_b = c.take(olen)?.to_vec();
                let owner_module = String::from_utf8(owner_b).map_err(|_| {
                    AbcDecodeError::fmt_err(
                        "abc.decode.record-utf8",
                        "record owner module is not UTF-8".to_string(),
                    )
                })?;
                let nlen = c.u16()? as usize;
                decode_mem!(nlen + 24, "a record name");
                let name_b = c.take(nlen)?.to_vec();
                let name = String::from_utf8(name_b).map_err(|_| {
                    AbcDecodeError::fmt_err(
                        "abc.decode.record-utf8",
                        "record name is not UTF-8".to_string(),
                    )
                })?;
                let nfields = c.u16()? as usize;
                decode_mem!(
                    nfields * (std::mem::size_of::<MirFieldDef>() + 8) + 24,
                    "a record field table"
                );
                let mut fields = Vec::with_capacity(nfields);
                for _ in 0..nfields {
                    let flen = c.u16()? as usize;
                    // R4-F09: mirror `MirModule::heap_estimate` — every
                    // field-name String is a real decoded heap payload.
                    decode_mem!(flen + 24, "a record field name");
                    let fb = c.take(flen)?.to_vec();
                    let fname = String::from_utf8(fb).map_err(|_| {
                        AbcDecodeError::fmt_err(
                            "abc.decode.record-utf8",
                            "record field name is not UTF-8".to_string(),
                        )
                    })?;
                    let fty = c.u32()?;
                    fields.push(MirFieldDef {
                        name: fname,
                        ty: fty,
                    });
                }
                module.types.push(MirType::Record(RecordTypeRef {
                    owner_module,
                    name,
                    fields,
                }));
            }
            TY_RECORDVIEW if family.allows_owned_tags() => {
                // R4-F09: a RecordView owns its WHOLE RecordTypeRef — the
                // decode-memory guard charges the same per-element payload
                // as the record branch and as `MirModule::heap_estimate`
                // (the old branch allocated owner/name/field strings with
                // zero charge).
                let olen = c.u16()? as usize;
                decode_mem!(olen + 24, "a record-view owner module");
                let ob = c.take(olen)?.to_vec();
                let owner_module = String::from_utf8(ob).map_err(|_| {
                    AbcDecodeError::fmt_err(
                        "abc.decode.record-utf8",
                        "record-view owner is not UTF-8".to_string(),
                    )
                })?;
                let nlen = c.u16()? as usize;
                decode_mem!(nlen + 24, "a record-view name");
                let nb = c.take(nlen)?.to_vec();
                let name = String::from_utf8(nb).map_err(|_| {
                    AbcDecodeError::fmt_err(
                        "abc.decode.record-utf8",
                        "record-view name is not UTF-8".to_string(),
                    )
                })?;
                let nfields = c.u16()? as usize;
                decode_mem!(
                    nfields * (std::mem::size_of::<MirFieldDef>() + 8) + 24,
                    "a record-view field table"
                );
                let mut fields = Vec::with_capacity(nfields);
                for _ in 0..nfields {
                    let flen = c.u16()? as usize;
                    decode_mem!(flen + 24, "a record-view field name");
                    let fb = c.take(flen)?.to_vec();
                    let fname = String::from_utf8(fb).map_err(|_| {
                        AbcDecodeError::fmt_err(
                            "abc.decode.record-utf8",
                            "record field name is not UTF-8".to_string(),
                        )
                    })?;
                    let fty = c.u32()?;
                    fields.push(MirFieldDef {
                        name: fname,
                        ty: fty,
                    });
                }
                module.types.push(MirType::RecordView(RecordTypeRef {
                    owner_module,
                    name,
                    fields,
                }));
            }
            // PLAN-822: collections-only type tags.
            // PLAN-117（round-26）：Owned 线族 + 元素视图面标记放行（事件道
            // view-data 集合初值；capabilities 先于类型表解码，可核）。
            TY_LIST if family.allows_collections_tags() || elem_view_owned => {
                let elem = c.u32()?;
                module.types.push(MirType::List(ListTypeRef { elem }));
            }
            // PLAN-1355: the array type tag exists only in the arrays
            // generation; elsewhere it falls to the unknown-tag reject.
            TY_ARRAY if arrays_gen => {
                let elem = c.u32()?;
                let len = c.u32()?;
                module
                    .types
                    .push(MirType::Array(crate::mir::ArrayTypeRef { len, elem }));
            }
            TY_VARIANT if family.allows_collections_tags() => {
                let olen = c.u16()? as usize;
                decode_mem!(olen + 24, "a variant owner module");
                let ob = c.take(olen)?.to_vec();
                let owner_module = String::from_utf8(ob).map_err(|_| {
                    AbcDecodeError::fmt_err(
                        "abc.decode.variant-utf8",
                        "variant owner is not UTF-8".to_string(),
                    )
                })?;
                let nlen = c.u16()? as usize;
                decode_mem!(nlen + 24, "a variant name");
                let nb = c.take(nlen)?.to_vec();
                let name = String::from_utf8(nb).map_err(|_| {
                    AbcDecodeError::fmt_err(
                        "abc.decode.variant-utf8",
                        "variant name is not UTF-8".to_string(),
                    )
                })?;
                let narms = c.u16()? as usize;
                decode_mem!(
                    narms * (std::mem::size_of::<VariantArm>() + 8) + 24,
                    "a variant arm table"
                );
                let mut arms = Vec::with_capacity(narms);
                for _ in 0..narms {
                    let alen = c.u16()? as usize;
                    decode_mem!(alen + 24, "a variant arm name");
                    let ab = c.take(alen)?.to_vec();
                    let aname = String::from_utf8(ab).map_err(|_| {
                        AbcDecodeError::fmt_err(
                            "abc.decode.variant-utf8",
                            "variant arm name is not UTF-8".to_string(),
                        )
                    })?;
                    let has_payload = c.u8()?;
                    let payload = match has_payload {
                        0 => None,
                        1 => Some(c.u32()?),
                        other => {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.decode.variant-payload",
                                format!("variant arm payload byte {} is not 0/1", other),
                            ));
                        }
                    };
                    arms.push(VariantArm {
                        name: aname,
                        payload,
                    });
                }
                module.types.push(MirType::Variant(VariantTypeRef {
                    owner_module,
                    name,
                    arms,
                }));
            }
            // PLAN-822 R2/R3: the retained-element-reference capability
            // type, parameterized by its referent element.
            TY_PLACE if family.allows_collections_tags() => {
                let elem = c.u32()?;
                module.types.push(MirType::Place(ListTypeRef { elem }));
            }
            // PLAN-823: the closure type carries its signature (like Fn);
            // the tag exists only in the closures generation.
            TY_CLOSURE if family.allows_closures_tags() => {
                let n = c.u32()? as usize;
                if n > u8::MAX as usize {
                    return Err(AbcDecodeError::fmt_err(
                        "abc.decode.arity",
                        format!("closure signature with {} params exceeds wire width", n),
                    ));
                }
                decode_mem!(
                    n * std::mem::size_of::<TypeIdx>(),
                    "closure signature parameters"
                );
                let mut params = Vec::with_capacity(n);
                for _ in 0..n {
                    params.push(c.u32()?);
                }
                let result = c.u32()?;
                module
                    .types
                    .push(MirType::Closure(FnSig { params, result }));
            }
            // PLAN-824: the opaque erased Dyn type (no operands — the
            // runtime type lives in the value, not the type table).
            // PLAN-117（round-41）：元素视图面（collections 场景道）的
            // Dyn/Object/Nil 类型行——capabilities 已在此前入 module。
            TY_DYN if family.allows_dynamic_tags()
                || (family == WireFamily::Collections
                    && module
                        .capabilities
                        .iter()
                        .any(|c| c == crate::contract::AGE_ELEM_VIEW_CAPABILITY)) =>
            {
                module.types.push(MirType::Dyn);
            }
            // PLAN-862: the zero-width Unit RESULT type (no operands).
            // PLAN-964: the closures family carries Unit as a closure's
            // RESULT type too (see the encode-side gate).
            // PLAN-984: dynamic widget modules with `auto.console.*` imports
            // carry Unit as the console print result type (verified in mir_verify).
            TY_UNIT
                if family.allows_unit_tags()
                    || family == WireFamily::Closures
                    || (family == WireFamily::Dynamic
                        && module
                            .host_imports
                            .iter()
                            .any(|h| h.symbol.starts_with("auto.console."))) =>
            {
                module.types.push(MirType::Unit);
            }
            // PLAN-964: the null value type (no operands).
            TY_NIL if family.allows_dynamic_tags()
                || (family == WireFamily::Collections
                    && module.capabilities.iter().any(|c| c == crate::contract::AGE_ELEM_VIEW_CAPABILITY)) => {
                module.types.push(MirType::Nil);
            }
            // PLAN-964: the shared mutable object cell type — `elem` is the
            // entry value type index (homogeneous).
            TY_OBJECT if family.allows_dynamic_tags()
                || (family == WireFamily::Collections
                    && module.capabilities.iter().any(|c| c == crate::contract::AGE_ELEM_VIEW_CAPABILITY)) => {
                let elem = c.u32()?;
                module.types.push(MirType::Object { elem });
            }
            TY_EXTERN_HANDLE if family.allows_collections_tags() => {
                let olen = c.u16()? as usize;
                decode_mem!(olen + 24, "an extern handle owner");
                let ob = c.take(olen)?.to_vec();
                let owner_module = String::from_utf8(ob).map_err(|_| {
                    AbcDecodeError::fmt_err(
                        "abc.decode.extern-handle-utf8",
                        "extern handle owner is not UTF-8".to_string(),
                    )
                })?;
                let nlen = c.u16()? as usize;
                decode_mem!(nlen + 24, "an extern handle name");
                let nb = c.take(nlen)?.to_vec();
                let name = String::from_utf8(nb).map_err(|_| {
                    AbcDecodeError::fmt_err(
                        "abc.decode.extern-handle-utf8",
                        "extern handle name is not UTF-8".to_string(),
                    )
                })?;
                module
                    .types
                    .push(MirType::ExternHandle(crate::mir::ExternHandleRef {
                        owner_module,
                        name,
                    }));
            }
            other => {
                return Err(AbcDecodeError::fmt_err(
                    "abc.decode.type-tag",
                    format!("unknown type tag {}", other),
                ));
            }
        }
    }
    // Consts.
    for _ in 0..n_consts {
        let tag = c.u8()?;
        match tag {
            CONST_I32 => module.consts.push(MirConst::I32(c.i32()?)),
            CONST_BOOL => {
                let b = c.u8()?;
                if b > 1 {
                    return Err(AbcDecodeError::fmt_err(
                        "abc.decode.bool",
                        format!("boolean constant byte {} is not 0/1", b),
                    ));
                }
                module.consts.push(MirConst::Bool(b == 1));
            }
            CONST_I64 if family.allows_data_tags() => {
                let v = c.u64()?;
                module.consts.push(MirConst::I64(v as i64));
            }
            CONST_U64 if family.allows_data_tags() => {
                module.consts.push(MirConst::U64(c.u64()?));
            }
            CONST_F32_BITS if family.allows_data_tags() => {
                let bits = c.u32()?;
                module.consts.push(MirConst::F32Bits(bits));
            }
            CONST_F64_BITS if family.allows_data_tags() => {
                let bits = c.u64()?;
                module.consts.push(MirConst::F64Bits(bits));
            }
            // PLAN-961 numeric surface: narrow-integer consts.
            CONST_I8 if family.allows_data_tags() => {
                let v = c.u8()?;
                module.consts.push(MirConst::I8(v as i8));
            }
            CONST_U8 if family.allows_data_tags() => {
                let v = c.u8()?;
                module.consts.push(MirConst::U8(v));
            }
            CONST_U32 if family.allows_data_tags() => {
                let v = c.u32()?;
                module.consts.push(MirConst::U32(v));
            }
            // PLAN-964 (L-21): the nil const (zero-payload tag).
            CONST_NIL => module.consts.push(MirConst::Nil),
            CONST_CHAR if family.allows_owned_tags() => {
                let code = c.u32()?;
                let ch = char::from_u32(code).ok_or_else(|| {
                    AbcDecodeError::fmt_err(
                        "abc.decode.char-domain",
                        format!("char constant code point {code:#x} is not a Unicode scalar"),
                    )
                })?;
                module.consts.push(MirConst::Char(ch));
            }
            CONST_STR if family.allows_owned_tags() => {
                let n = c.u32()? as usize;
                decode_mem!(n, "a string constant payload");
                let b = c.take(n)?.to_vec().into_boxed_slice();
                // Decode-side UTF-8 admission (contract-decision §3): an
                // invalid byte sequence is a STRUCTURAL rejection.
                std::str::from_utf8(&b).map_err(|_| {
                    AbcDecodeError::fmt_err(
                        "abc.decode.str-utf8",
                        "string constant is not valid UTF-8".to_string(),
                    )
                })?;
                module.consts.push(MirConst::Str(b));
            }
            other => {
                return Err(AbcDecodeError::fmt_err(
                    "abc.decode.const-tag",
                    format!("unknown const tag {}", other),
                ));
            }
        }
    }
    // Imports.
    for _ in 0..n_imports {
        let n = c.u16()? as usize;
        decode_mem!(n + 24, "an import symbol");
        let sym_bytes = c.take(n)?.to_vec();
        let symbol = String::from_utf8(sym_bytes).map_err(|_| {
            AbcDecodeError::fmt_err(
                "abc.decode.symbol-utf8",
                "import symbol is not UTF-8".to_string(),
            )
        })?;
        let eff = c.u8()?;
        let effect = match eff {
            0 => Effect::Observable,
            1 => Effect::Pure,
            other => {
                return Err(AbcDecodeError::fmt_err(
                    "abc.decode.effect",
                    format!("unknown effect byte {}", other),
                ));
            }
        };
        let sig = c.u32()?;
        let env = if family == WireFamily::Closures {
            read_env_decl(&mut c, |bytes| {
                decode_mem!(bytes, "a closure environment");
                Ok(())
            })?
        } else {
            None
        };
        module.imports.push(MirImport {
            symbol,
            effect,
            sig,
            env,
        });
    }
    // Functions.
    let sidecar_needed = flags & FLAG_SOURCE_SIDECAR != 0;
    // Per-TABLE-FAMILY probe (plan §3 r2): module tables were checked in
    // the header; each FUNCTION's slot/block/instruction table is checked
    // at its own boundary — never accumulated across the whole module.
    let mut fn_probe: usize;
    for _ in 0..n_funcs {
        let sig = c.u32()?;
        let nlen = c.u16()? as usize;
        decode_mem!(nlen + 24, "a function name");
        let name_bytes = c.take(nlen)?.to_vec();
        let name = String::from_utf8(name_bytes).map_err(|_| {
            AbcDecodeError::fmt_err(
                "abc.decode.name-utf8",
                "function name is not UTF-8".to_string(),
            )
        })?;
        let nslots = c.u32()? as usize;
        fn_probe = nslots;
        decode_mem!(nslots * std::mem::size_of::<MirSlot>() + 24, "a slot table");
        let mut slots = Vec::with_capacity(nslots);
        for _ in 0..nslots {
            let k = c.u8()?;
            let kind = match k {
                0 => SlotKind::Param,
                1 => SlotKind::Local,
                2 => SlotKind::Temp,
                other => {
                    return Err(AbcDecodeError::fmt_err(
                        "abc.decode.slot-kind",
                        format!("unknown slot kind {}", other),
                    ));
                }
            };
            let ty = c.u32()?;
            slots.push(MirSlot {
                kind,
                ty,
                name: None,
            });
        }
        let entry_block = c.u32()?;
        let nblocks = c.u32()? as usize;
        fn_probe += nblocks;
        decode_mem!(
            nblocks * (std::mem::size_of::<MirBlock>() + 24),
            "a block table"
        );
        let mut blocks = Vec::with_capacity(nblocks);
        for _ in 0..nblocks {
            let ninstrs = c.u32()? as usize;
            fn_probe += ninstrs;
            decode_mem!(
                ninstrs * std::mem::size_of::<MirInstr>() + 24,
                "an instruction table"
            );
            if fn_probe > crate::contract::MAX_TABLE_ENTRIES {
                return Err(AbcDecodeError::Resource {
                    kind: ResourceKind::TableEntries,
                    message: format!(
                        "function `{}` table entries {} exceed the frozen budget {}",
                        name,
                        fn_probe,
                        crate::contract::MAX_TABLE_ENTRIES
                    ),
                });
            }
            let mut instrs = Vec::with_capacity(ninstrs);
            // PLAN-117（round-41）：decode 侧元素视图标记（Collections 线族
            // 场景道——DYN/OBJECT 指令；capabilities 已入 module）。
            let elem_view_dyn = family == WireFamily::Collections
                && module
                    .capabilities
                    .iter()
                    .any(|c| c == crate::contract::AGE_ELEM_VIEW_CAPABILITY);
            for _ in 0..ninstrs {
                let op = c.u8()?;
                let instr = match op {
                    OP_CONST => {
                        let dst = c.u32()?;
                        let value = c.u32()?;
                        MirInstr::Const { dst, value }
                    }
                    OP_COPY => {
                        let dst = c.u32()?;
                        let src = c.u32()?;
                        MirInstr::Copy { dst, src }
                    }
                    OP_BIN => {
                        let sub = c.u8()?;
                        let op = match sub {
                            BIN_ADD => BinOp::AddI32,
                            BIN_SUB => BinOp::SubI32,
                            BIN_MUL => BinOp::MulI32,
                            BIN_DIV => BinOp::DivI32,
                            BIN_REM => BinOp::RemI32,
                            BIN_LT => BinOp::LtI32,
                            BIN_LE => BinOp::LeI32,
                            BIN_GT => BinOp::GtI32,
                            BIN_GE => BinOp::GeI32,
                            BIN_EQ => BinOp::EqI32,
                            BIN_NE => BinOp::NeI32,
                            // PLAN-961: typed numeric op — two extra tag
                            // bytes (op, ty); data-family modules only.
                            BIN_NUM if family.allows_data_tags() => {
                                let nop = num_op_of(c.u8()?).ok_or_else(|| {
                                    AbcDecodeError::fmt_err(
                                        "abc.decode.bin-numop",
                                        "unknown numeric op tag".to_string(),
                                    )
                                })?;
                                let ty = num_ty_of(c.u8()?).ok_or_else(|| {
                                    AbcDecodeError::fmt_err(
                                        "abc.decode.bin-numty",
                                        "unknown numeric type tag".to_string(),
                                    )
                                })?;
                                BinOp::Num { op: nop, ty }
                            }
                            other => {
                                return Err(AbcDecodeError::fmt_err(
                                    "abc.decode.bin-subop",
                                    format!("unknown binary sub-opcode {}", other),
                                ));
                            }
                        };
                        let dst = c.u32()?;
                        let lhs = c.u32()?;
                        let rhs = c.u32()?;
                        MirInstr::Bin { op, dst, lhs, rhs }
                    }
                    OP_UN => {
                        let sub = c.u8()?;
                        let op = match sub {
                            UN_NEG => UnOp::NegI32,
                            UN_NOT => UnOp::NotBool,
                            // PLAN-961: typed negation — one extra ty tag
                            // byte; data-family modules only.
                            UN_NEG_T if family.allows_data_tags() => {
                                let ty = num_ty_of(c.u8()?).ok_or_else(|| {
                                    AbcDecodeError::fmt_err(
                                        "abc.decode.un-numty",
                                        "unknown numeric type tag".to_string(),
                                    )
                                })?;
                                UnOp::NegT { ty }
                            }
                            other => {
                                return Err(AbcDecodeError::fmt_err(
                                    "abc.decode.un-subop",
                                    format!("unknown unary sub-opcode {}", other),
                                ));
                            }
                        };
                        let dst = c.u32()?;
                        let operand = c.u32()?;
                        MirInstr::Un { op, dst, operand }
                    }
                    OP_CONV if family.allows_data_tags() => {
                        let dst = c.u32()?;
                        let src = c.u32()?;
                        MirInstr::Conv { dst, src }
                    }
                    OP_SCHED_SPAWN | OP_SCHED_SINGLETON if family == WireFamily::Closures => {
                        let callee = c.u32()?;
                        let capacity = c.u32()?;
                        let nargs = c.u8()? as usize;
                        decode_mem!(nargs * std::mem::size_of::<SlotId>(), "sched spawn args");
                        let mut args = Vec::with_capacity(nargs);
                        for _ in 0..nargs {
                            args.push(c.u32()?);
                        }
                        let dst = c.u32()?;
                        MirInstr::SchedSpawn {
                            callee,
                            capacity,
                            args,
                            dst,
                            singleton: op == OP_SCHED_SINGLETON,
                        }
                    }
                    OP_SCHED_SEND if family == WireFamily::Closures => {
                        let handle = c.u32()?;
                        let msg = c.u32()?;
                        MirInstr::SchedSend { handle, msg }
                    }
                    OP_SCHED_ASK if family == WireFamily::Closures => {
                        let handle = c.u32()?;
                        let msg = c.u32()?;
                        let dst = c.u32()?;
                        MirInstr::SchedAsk { handle, msg, dst }
                    }
                    OP_SCHED_REPLY if family == WireFamily::Closures => {
                        let value = c.u32()?;
                        MirInstr::SchedReply { value }
                    }
                    OP_SCHED_STOP if family == WireFamily::Closures => {
                        let handle = c.u32()?;
                        MirInstr::SchedStop { handle }
                    }
                    OP_SCHED_SLEEP if family == WireFamily::Closures => {
                        let ms = c.u32()?;
                        MirInstr::SchedSleep { ms }
                    }
                    OP_SCHED_AWAIT if family == WireFamily::Closures => {
                        let future = c.u32()?;
                        let dst = c.u32()?;
                        MirInstr::SchedAwait { future, dst }
                    }
                    OP_SCHED_FUTURE if family == WireFamily::Closures => MirInstr::SchedFuture {
                        closure: c.u32()?,
                        dst: c.u32()?,
                    },
                    OP_SCHED_DETACH if family == WireFamily::Closures => {
                        MirInstr::SchedDetach { future: c.u32()? }
                    }
                    OP_SCHED_GO if family == WireFamily::Closures => {
                        let callee = c.u32()?;
                        let nargs = c.u8()? as usize;
                        decode_mem!(nargs * std::mem::size_of::<SlotId>(), "sched go args");
                        let mut args = Vec::with_capacity(nargs);
                        for _ in 0..nargs {
                            args.push(c.u32()?);
                        }
                        MirInstr::SchedGo { callee, args }
                    }
                    OP_SCHED_RECV if family == WireFamily::Closures => {
                        let dst = c.u32()?;
                        MirInstr::SchedRecv { dst }
                    }
                    OP_SCHED_PORT if family == WireFamily::Closures => {
                        let dst = c.u32()?;
                        MirInstr::SchedPort { dst }
                    }
                    OP_SCHED_STOPPING if family == WireFamily::Closures => {
                        let dst = c.u32()?;
                        MirInstr::SchedStopping { dst }
                    }
                    OP_CALL => {
                        let ck = c.u8()?;
                        let callee = match ck {
                            0 => CalleeRef::Func(c.u32()?),
                            1 => CalleeRef::Import(c.u32()?),
                            other => {
                                return Err(AbcDecodeError::fmt_err(
                                    "abc.decode.callee-kind",
                                    format!("unknown callee kind {}", other),
                                ));
                            }
                        };
                        let dst = c.u32()?;
                        let nargs = c.u8()? as usize;
                        decode_mem!(nargs * std::mem::size_of::<SlotId>(), "call arguments");
                        let mut args = Vec::with_capacity(nargs);
                        for _ in 0..nargs {
                            args.push(c.u32()?);
                        }
                        MirInstr::Call { callee, dst, args }
                    }
                    OP_GLOBAL_GET => MirInstr::GlobalGet {
                        dst: c.u32()?,
                        global: c.u32()?,
                    },
                    OP_GLOBAL_TAKE => MirInstr::GlobalTake {
                        dst: c.u32()?,
                        global: c.u32()?,
                    },
                    OP_GLOBAL_SET => MirInstr::GlobalSet {
                        dst: c.u32()?,
                        global: c.u32()?,
                        src: c.u32()?,
                    },
                    OP_FOREIGN_CALL | OP_FOREIGN_CALL_CB => {
                        // PLAN-1026: the CLOSURES family carries foreign
                        // calls (py training lane) — same gate as encode.
                        if !matches!(
                            family,
                            WireFamily::ForeignScalar | WireFamily::Owned | WireFamily::Closures
                        ) {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.decode.foreign-profile",
                                "foreign opcode outside AVFI/owned".into(),
                            ));
                        }
                        let dst = c.u32()?;
                        let count = c.u8()? as usize;
                        decode_mem!(
                            count * std::mem::size_of::<SlotId>() + 24,
                            "foreign argument slots"
                        );
                        let mut args = Vec::with_capacity(count);
                        for _ in 0..count {
                            args.push(c.u32()?);
                        }
                        // PLAN-939 S06: the CB opcode's named callback
                        // table rides between the argument slots and the
                        // declaration JSON.
                        let mut callbacks = Vec::new();
                        if op == OP_FOREIGN_CALL_CB {
                            let cbs = c.u8()? as usize;
                            if cbs > 16 {
                                return Err(AbcDecodeError::fmt_err(
                                    "abc.decode.foreign-callback",
                                    "foreign callback table too large".into(),
                                ));
                            }
                            decode_mem!(cbs * 80, "foreign callback targets");
                            for _ in 0..cbs {
                                let lane = c.u16()?;
                                let nlen = c.u8()? as usize;
                                if nlen == 0 || nlen > 64 {
                                    return Err(AbcDecodeError::fmt_err(
                                        "abc.decode.foreign-callback",
                                        "foreign callback target name out of range".into(),
                                    ));
                                }
                                let name_bytes = c.take(nlen)?;
                                let name = std::str::from_utf8(name_bytes)
                                    .map_err(|_| {
                                        AbcDecodeError::fmt_err(
                                            "abc.decode.foreign-callback",
                                            "foreign callback target name is not UTF-8".into(),
                                        )
                                    })?
                                    .to_string();
                                callbacks.push((lane, name));
                            }
                        }
                        let len = c.u32()? as usize;
                        if len > ace_foreign_contract::codec::MAX_CODEC_BYTES {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.decode.foreign-budget",
                                "foreign declaration too large".into(),
                            ));
                        }
                        let bytes = c.take(len)?;
                        let allocation =
                            ace_foreign_contract::codec::metadata_json_allocation(bytes, maximum)
                                .map_err(|e| match e {
                                ace_foreign_contract::codec::AllocationError::Budget(message) => {
                                    AbcDecodeError::Resource {
                                        kind: ResourceKind::DecodeMemory,
                                        message,
                                    }
                                }
                                ace_foreign_contract::codec::AllocationError::Decode(message) => {
                                    AbcDecodeError::fmt_err("abc.decode.foreign", message)
                                }
                            })?;
                        let temporary = allocation
                            .total()
                            .unwrap_or(usize::MAX)
                            .saturating_add(len.saturating_mul(2))
                            .saturating_add(std::mem::size_of::<
                                ace_foreign_contract::manual::SourceDecl,
                            >());
                        if decoded_est.saturating_add(temporary) > maximum {
                            return Err(AbcDecodeError::Resource { kind: ResourceKind::DecodeMemory,
                                message: "foreign declaration decode/model/scratch exceeds the remaining decoded module budget".into() });
                        }
                        let declaration: ace_foreign_contract::manual::SourceDecl =
                            serde_json::from_slice(bytes).map_err(|e| {
                                AbcDecodeError::fmt_err("abc.decode.foreign", e.to_string())
                            })?;
                        declaration
                            .validate()
                            .map_err(|e| AbcDecodeError::fmt_err("abc.decode.foreign", e))?;
                        decode_mem!(
                            std::mem::size_of::<ace_foreign_contract::manual::SourceDecl>()
                                + declaration.heap_bytes(),
                            "a boxed foreign declaration"
                        );
                        for (lane, name) in &callbacks {
                            let params = declaration
                                .resource()
                                .map(|r| r.params.as_slice())
                                .unwrap_or_default();
                            if (*lane as usize) >= params.len()
                                || !matches!(
                                    params[*lane as usize],
                                    ace_foreign_contract::resource::ResKind::Callback { .. }
                                )
                                || name.is_empty()
                                || name.len() > 64
                                || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                            {
                                return Err(AbcDecodeError::fmt_err(
                                    "abc.decode.foreign-callback",
                                    "callback lane target is outside the reviewed surface".into(),
                                ));
                            }
                        }
                        MirInstr::ForeignCall {
                            declaration: Box::new(declaration),
                            dst,
                            args,
                            callbacks,
                        }
                    }
                    OP_HOST_CALL => {
                        // PLAN-968: scheduler modules (closures family)
                        // carry the console HostCall seam too.
                        // PLAN-984: dynamic widget modules with a HOST section
                        // carry `auto.console.*` (`print(...)`) calls.
                        if family != WireFamily::HostConsole
                            && family != WireFamily::Closures
                            && !(family == WireFamily::Dynamic && host_section)
                        {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.decode.profile",
                                "host opcode in a legacy family".into(),
                            ));
                        }
                        MirInstr::HostCall {
                            host: c.u32()?,
                            arg: c.u32()?,
                        }
                    }
                    OP_PLATFORM_CALL => {
                        // PLAN-973: the closures family rides the same
                        // platform-call seam (packages std system library).
                        // PLAN-117（B-05 S1b）：Owned 线族 json 值原语同截面。
                        // PLAN-117（round-41）：collections 线族同放行
                        //（json 原语 PlatformCall 随内联体进入）。
                        if !host_section {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.decode.profile",
                                "platform opcode in a legacy family".into(),
                            ));
                        }
                        let dst = c.u32()?;
                        let host = c.u32()?;
                        let argc = c.u8()? as usize;
                        if argc > 8 {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.decode.platform-arity",
                                "platform call arity exceeds wire limit".into(),
                            ));
                        }
                        let mut args = Vec::with_capacity(argc);
                        for _ in 0..argc {
                            args.push(c.u32()?);
                        }
                        MirInstr::PlatformCall { dst, host, args }
                    }
                    OP_HTTP_CALL => {
                        // PLAN-108（T-03b M1）：Http 效应接线解码。
                        let dst = c.u32()?;
                        let host = c.u32()?;
                        let argc = c.u8()? as usize;
                        if argc > 8 {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.decode.http-arity",
                                "http call arity exceeds wire limit".into(),
                            ));
                        }
                        let mut args = Vec::with_capacity(argc);
                        for _ in 0..argc {
                            args.push(c.u32()?);
                        }
                        MirInstr::HttpCall { dst, host, args }
                    }
                    OP_TRACE => {
                        let ev = c.u8()?;
                        let event = match ev {
                            1 => TraceEvent::MarkA,
                            2 => TraceEvent::MarkB,
                            other => {
                                return Err(AbcDecodeError::fmt_err(
                                    "abc.decode.trace-event",
                                    format!("unknown trace event {}", other),
                                ));
                            }
                        };
                        MirInstr::Trace { event }
                    }
                    OP_FIELD_GET if family.allows_data_tags() => {
                        let dst = c.u32()?;
                        let base = c.u32()?;
                        let plen = c.u16()? as usize;
                        decode_mem!(plen * 2 + 24, "a field path");
                        let mut path = Vec::with_capacity(plen);
                        for _ in 0..plen {
                            path.push(c.u16()?);
                        }
                        MirInstr::FieldGet { dst, base, path }
                    }
                    OP_FIELD_SET if family.allows_data_tags() => {
                        let root = c.u32()?;
                        let plen = c.u16()? as usize;
                        decode_mem!(plen * 2 + 24, "a field path");
                        let mut path = Vec::with_capacity(plen);
                        for _ in 0..plen {
                            path.push(c.u16()?);
                        }
                        let value = c.u32()?;
                        MirInstr::FieldSet { root, path, value }
                    }
                    OP_AGGREGATE if family.allows_data_tags() => {
                        let dst = c.u32()?;
                        let record_ty = c.u32()?;
                        let nops = c.u16()? as usize;
                        decode_mem!(nops * 4 + 24, "an aggregate operand table");
                        let mut operands = Vec::with_capacity(nops);
                        for _ in 0..nops {
                            operands.push(c.u32()?);
                        }
                        MirInstr::Aggregate {
                            dst,
                            record_ty,
                            operands,
                        }
                    }
                    OP_CLONE if family.allows_owned_tags() => {
                        let dst = c.u32()?;
                        let src = c.u32()?;
                        MirInstr::Clone { dst, src }
                    }
                    OP_MOVE if family.allows_owned_tags() => {
                        let dst = c.u32()?;
                        let src = c.u32()?;
                        MirInstr::Move { dst, src }
                    }
                    OP_VIEW if family.allows_owned_tags() => {
                        let dst = c.u32()?;
                        let src = c.u32()?;
                        MirInstr::View { dst, src }
                    }
                    OP_MUTREF if family.allows_owned_tags() => {
                        let dst = c.u32()?;
                        let src = c.u32()?;
                        MirInstr::MutRef { dst, src }
                    }
                    OP_BORROW_END if family.allows_owned_tags() => {
                        let token = c.u32()?;
                        MirInstr::BorrowEnd { token }
                    }
                    OP_DROP if family.allows_owned_tags() => {
                        let slot = c.u32()?;
                        MirInstr::Drop { slot }
                    }
                    OP_STR_LEN if family.allows_owned_tags() => {
                        let dst = c.u32()?;
                        let view = c.u32()?;
                        MirInstr::StrLen { dst, view }
                    }
                    OP_STR_LEN_BYTES if family.allows_owned_tags() => {
                        let dst = c.u32()?;
                        let view = c.u32()?;
                        MirInstr::StrLenBytes { dst, view }
                    }
                    OP_STR_FIND if family.allows_owned_tags() => MirInstr::StrFind {
                        dst: c.u32()?,
                        text: c.u32()?,
                        pattern: c.u32()?,
                        start: c.u32()?,
                    },
                    OP_STR_TRIM if family.allows_owned_tags() => MirInstr::StrTrim {
                        dst: c.u32()?,
                        view: c.u32()?,
                    },
                    OP_STR_UPPER if family.allows_owned_tags() => MirInstr::StrUpper {
                        dst: c.u32()?,
                        view: c.u32()?,
                    },
                    OP_STR_LOWER if family.allows_owned_tags() => MirInstr::StrLower {
                        dst: c.u32()?,
                        view: c.u32()?,
                    },
                    OP_STR_CHAR_AT if family.allows_owned_tags() => {
                        let dst = c.u32()?;
                        let view = c.u32()?;
                        let index = c.u32()?;
                        MirInstr::StrCharAt { dst, view, index }
                    }
                    OP_STR_SLICE if family.allows_owned_tags() => {
                        let dst = c.u32()?;
                        let view = c.u32()?;
                        let start = c.u32()?;
                        let end = c.u32()?;
                        MirInstr::StrSlice {
                            dst,
                            view,
                            start,
                            end,
                        }
                    }
                    OP_STR_CONCAT if family.allows_owned_tags() => {
                        let dst = c.u32()?;
                        let lhs = c.u32()?;
                        let rhs = c.u32()?;
                        MirInstr::StrConcat { dst, lhs, rhs }
                    }
                    OP_STR_TO_OWNED if family.allows_owned_tags() => {
                        let dst = c.u32()?;
                        let view = c.u32()?;
                        MirInstr::StrToOwned { dst, view }
                    }
                    OP_STR_FROM_CHAR if family.allows_owned_tags() => {
                        let dst = c.u32()?;
                        let ch = c.u32()?;
                        MirInstr::StrFromChar { dst, ch }
                    }
                    OP_STR_CMP if family.allows_owned_tags() => {
                        let sub = c.u8()?;
                        let eq = match sub {
                            1 => true,
                            2 => false,
                            other => {
                                return Err(AbcDecodeError::fmt_err(
                                    "abc.decode.str-cmp-sub",
                                    format!("unknown str-cmp subcode {}", other),
                                ))
                            }
                        };
                        let dst = c.u32()?;
                        let lhs = c.u32()?;
                        let rhs = c.u32()?;
                        MirInstr::StrCmp { eq, dst, lhs, rhs }
                    }
                    OP_CHAR_TO_CODEPOINT if family.allows_owned_tags() => {
                        let dst = c.u32()?;
                        let ch = c.u32()?;
                        MirInstr::CharToCodepoint { dst, ch }
                    }
                    OP_CHAR_FROM_CODEPOINT if family.allows_owned_tags() => {
                        let dst = c.u32()?;
                        let code = c.u32()?;
                        MirInstr::CharFromCodepoint { dst, code }
                    }
                    OP_FIELD_MOVE if family.allows_owned_tags() => {
                        let dst = c.u32()?;
                        let root = c.u32()?;
                        let n = c.u16()? as usize;
                        decode_mem!(n * 2 + 12, "a field-move path");
                        let mut path = Vec::with_capacity(n);
                        for _ in 0..n {
                            path.push(c.u16()?);
                        }
                        MirInstr::FieldMove { dst, root, path }
                    }
                    // PLAN-822 collections opcodes.
                    // PLAN-1355: arrays generation only.
                    OP_ARRAY_NEW if arrays_gen => {
                        let dst = c.u32()?;
                        let array_ty = c.u32()?;
                        let count = c.u32()?;
                        if count as usize > crate::contract::MAX_LIST_ELEMS {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.decode.array-new",
                                format!("array-new element count {} above the frozen guard", count),
                            ));
                        }
                        let mut elems = Vec::with_capacity(count as usize);
                        for _ in 0..count {
                            elems.push(c.u32()?);
                        }
                        MirInstr::ArrayNew {
                            dst,
                            array_ty,
                            elems,
                        }
                    }
                    OP_LIST_NEW if family.allows_collections_tags() || elem_view_owned => {
                        let dst = c.u32()?;
                        let list_ty = c.u32()?;
                        let cap = c.u32()?;
                        MirInstr::ListNew { dst, list_ty, cap }
                    }
                    OP_LIST_LEN if family.allows_collections_tags() || elem_view_owned => {
                        let dst = c.u32()?;
                        let src = c.u32()?;
                        MirInstr::ListLen { dst, src }
                    }
                    OP_LIST_CAP if family.allows_collections_tags() || elem_view_owned => {
                        let dst = c.u32()?;
                        let src = c.u32()?;
                        MirInstr::ListCap { dst, src }
                    }
                    OP_LIST_GET if family.allows_collections_tags() || elem_view_owned => {
                        let dst = c.u32()?;
                        let base = c.u32()?;
                        let index = c.u32()?;
                        MirInstr::ListGet { dst, base, index }
                    }
                    OP_LIST_PUSH if family.allows_collections_tags() || elem_view_owned => {
                        let root = c.u32()?;
                        let value = c.u32()?;
                        MirInstr::ListPush { root, value }
                    }
                    OP_LIST_INSERT if family.allows_collections_tags() || elem_view_owned => {
                        let root = c.u32()?;
                        let index = c.u32()?;
                        let value = c.u32()?;
                        MirInstr::ListInsert { root, index, value }
                    }
                    OP_LIST_SET if family.allows_collections_tags() || elem_view_owned => {
                        let root = c.u32()?;
                        let index = c.u32()?;
                        let value = c.u32()?;
                        MirInstr::ListSet { root, index, value }
                    }
                    OP_LIST_REMOVE if family.allows_collections_tags() || elem_view_owned => {
                        let dst = c.u32()?;
                        let root = c.u32()?;
                        let index = c.u32()?;
                        MirInstr::ListRemove { dst, root, index }
                    }
                    OP_LIST_FIELD_GET if family.allows_collections_tags() => {
                        let dst = c.u32()?;
                        let base = c.u32()?;
                        let index = c.u32()?;
                        let n = c.u16()? as usize;
                        decode_mem!(n * 2 + 12, "a list-field-get path");
                        let mut path = Vec::with_capacity(n);
                        for _ in 0..n {
                            path.push(c.u16()?);
                        }
                        MirInstr::ListFieldGet {
                            dst,
                            base,
                            index,
                            path,
                        }
                    }
                    op if (op == OP_LIST_FIELD_VIEW && family.allows_collections_tags())
                        || (op == OP_LIST_FIELD_VIEW_COLLECTIONS_V3
                            && family == WireFamily::Collections) =>
                    {
                        let dst = c.u32()?;
                        let base = c.u32()?;
                        let index = c.u32()?;
                        let n = c.u16()? as usize;
                        decode_mem!(n * 2 + 12, "a list-field-view path");
                        let mut path = Vec::with_capacity(n);
                        for _ in 0..n {
                            path.push(c.u16()?);
                        }
                        MirInstr::ListFieldView {
                            dst,
                            base,
                            index,
                            path,
                        }
                    }
                    OP_LIST_FIELD_SET if family.allows_collections_tags() => {
                        let root = c.u32()?;
                        let index = c.u32()?;
                        let n = c.u16()? as usize;
                        decode_mem!(n * 2 + 12, "a list-field-set path");
                        let mut path = Vec::with_capacity(n);
                        for _ in 0..n {
                            path.push(c.u16()?);
                        }
                        let value = c.u32()?;
                        MirInstr::ListFieldSet {
                            root,
                            index,
                            path,
                            value,
                        }
                    }
                    OP_VARIANT_PACK if family.allows_collections_tags() => {
                        let dst = c.u32()?;
                        let variant_ty = c.u32()?;
                        let disc = c.u32()?;
                        let has = c.u8()?;
                        let payload = match has {
                            0 => None,
                            1 => Some(c.u32()?),
                            other => {
                                return Err(AbcDecodeError::fmt_err(
                                    "abc.decode.variant-payload-slot",
                                    format!("variant payload byte {} is not 0/1", other),
                                ));
                            }
                        };
                        MirInstr::VariantPack {
                            dst,
                            variant_ty,
                            disc,
                            payload,
                        }
                    }
                    OP_VARIANT_DISC if family.allows_collections_tags() => {
                        let dst = c.u32()?;
                        let src = c.u32()?;
                        MirInstr::VariantDisc { dst, src }
                    }
                    OP_VARIANT_GUARD if family.allows_collections_tags() => {
                        let dst = c.u32()?;
                        let src = c.u32()?;
                        let disc = c.u32()?;
                        MirInstr::VariantGuard { dst, src, disc }
                    }
                    OP_VARIANT_PROJECT if family.allows_collections_tags() => {
                        let dst = c.u32()?;
                        let root = c.u32()?;
                        let disc = c.u32()?;
                        MirInstr::VariantProject { dst, root, disc }
                    }
                    OP_VARIANT_SWITCH if family.allows_collections_tags() => {
                        let root = c.u32()?;
                        let disc = c.u32()?;
                        let has = c.u8()?;
                        let payload = match has {
                            0 => None,
                            1 => Some(c.u32()?),
                            other => {
                                return Err(AbcDecodeError::fmt_err(
                                    "abc.decode.variant-payload-slot",
                                    format!("variant payload byte {} is not 0/1", other),
                                ));
                            }
                        };
                        MirInstr::VariantSwitch {
                            root,
                            disc,
                            payload,
                        }
                    }
                    OP_LIST_PLACE if family.allows_collections_tags() || elem_view_owned => {
                        let dst = c.u32()?;
                        let base = c.u32()?;
                        let index = c.u32()?;
                        MirInstr::ListPlace { dst, base, index }
                    }
                    OP_PLACE_GET if family.allows_collections_tags() => {
                        let dst = c.u32()?;
                        let src = c.u32()?;
                        MirInstr::PlaceGet { dst, src }
                    }
                    OP_PLACE_SET if family.allows_collections_tags() => {
                        let place = c.u32()?;
                        let value = c.u32()?;
                        MirInstr::PlaceSet { place, value }
                    }
                    // -- PLAN-823 closure opcodes --------------------------
                    OP_CREATE_CLOSURE if family.allows_closures_tags() => {
                        let dst = c.u32()?;
                        let callee = decode_callee(&mut c)?;
                        let n = c.u8()? as usize;
                        if n > crate::contract::MAX_ENV_FIELDS {
                            return Err(AbcDecodeError::fmt_err(
                                "abc.decode.arity",
                                format!(
                                    "create-closure declares {} captures, above the frozen {} cap",
                                    n,
                                    crate::contract::MAX_ENV_FIELDS
                                ),
                            ));
                        }
                        decode_mem!(
                            n * std::mem::size_of::<crate::mir::CaptureOperand>(),
                            "closure captures"
                        );
                        let mut captures = Vec::with_capacity(n);
                        for _ in 0..n {
                            let kind_byte = c.u8()?;
                            let src = c.u32()?;
                            captures.push(crate::mir::CaptureOperand {
                                kind: decode_capture_kind(kind_byte)?,
                                src,
                            });
                        }
                        MirInstr::CreateClosure {
                            dst,
                            callee,
                            captures,
                        }
                    }
                    OP_CALL_CLOSURE if family.allows_closures_tags() => {
                        let dst = c.u32()?;
                        let closure = c.u32()?;
                        let n = c.u8()? as usize;
                        decode_mem!(n * std::mem::size_of::<SlotId>(), "closure arguments");
                        let mut args = Vec::with_capacity(n);
                        for _ in 0..n {
                            args.push(c.u32()?);
                        }
                        MirInstr::CallClosure { dst, closure, args }
                    }
                    OP_ENV_GET if family.allows_closures_tags() => {
                        let dst = c.u32()?;
                        let field = c.u16()?;
                        MirInstr::EnvGet { dst, field }
                    }
                    // -- PLAN-824 dynamic surface (decode) -----------------
                    OP_DYN_PACK if family.allows_dynamic_tags() || elem_view_dyn => {
                        let dst = c.u32()?;
                        let src = c.u32()?;
                        MirInstr::DynPack { dst, src }
                    }
                    OP_DYN_IS if family.allows_dynamic_tags() || elem_view_dyn => {
                        let dst = c.u32()?;
                        let src = c.u32()?;
                        let ty = c.u32()?;
                        MirInstr::DynIs { dst, src, ty }
                    }
                    OP_DYN_TAKE if family.allows_dynamic_tags() || elem_view_dyn => {
                        let dst = c.u32()?;
                        let src = c.u32()?;
                        let ty = c.u32()?;
                        MirInstr::DynTake { dst, src, ty }
                    }
                    OP_OBJECT_NEW if family.allows_dynamic_tags() || elem_view_dyn => {
                        let dst = c.u32()?;
                        let n = c.u16()? as usize;
                        decode_mem!(
                            n.checked_mul(std::mem::size_of::<u32>())
                                .and_then(|k| k.checked_mul(2))
                                .unwrap_or(usize::MAX),
                            "OBJECT_NEW key/value slots"
                        );
                        let mut keys = Vec::with_capacity(n);
                        for _ in 0..n {
                            keys.push(c.u32()?);
                        }
                        let mut vals = Vec::with_capacity(n);
                        for _ in 0..n {
                            vals.push(c.u32()?);
                        }
                        MirInstr::ObjectNew { dst, keys, vals }
                    }
                    OP_OBJECT_GET if family.allows_dynamic_tags() || elem_view_dyn => {
                        let dst = c.u32()?;
                        let obj = c.u32()?;
                        let key = c.u32()?;
                        let elem = c.u32()?;
                        MirInstr::ObjectGet {
                            dst,
                            obj,
                            key,
                            elem,
                        }
                    }
                    OP_OBJECT_SET if family.allows_dynamic_tags() || elem_view_dyn => {
                        let obj = c.u32()?;
                        let key = c.u32()?;
                        let value = c.u32()?;
                        MirInstr::ObjectSet { obj, key, value }
                    }
                    OP_TEXT_DISPLAY if family.allows_data_tags() => {
                        let dst = c.u32()?;
                        let src = c.u32()?;
                        MirInstr::TextDisplay { dst, src }
                    }
                    other => {
                        return Err(AbcDecodeError::fmt_err(
                            "abc.decode.opcode",
                            format!("unknown opcode {:#04x}", other),
                        ));
                    }
                };
                instrs.push(instr);
            }
            let t = c.u8()?;
            let term = match t {
                TERM_JUMP => Terminator::Jump { target: c.u32()? },
                TERM_BRANCH => {
                    let cond = c.u32()?;
                    let then = c.u32()?;
                    let else_ = c.u32()?;
                    Terminator::Branch { cond, then, else_ }
                }
                TERM_RETURN => Terminator::Return { value: c.u32()? },
                TERM_LANG_FAIL => Terminator::LangFail {
                    message: c.u32()?,
                    source: None,
                },
                TERM_LANG_FAIL_AT => Terminator::LangFail {
                    message: c.u32()?,
                    source: Some((c.u32()?, c.u32()?)),
                },
                TERM_RAISE => Terminator::Raise {
                    message: c.u32()?,
                    target: c.u32()?,
                    destination: c.u32()?,
                    source: (c.u32()?, c.u32()?),
                },
                TERM_INVOKE => Terminator::Invoke {
                    normal: c.u32()?,
                    unwind: c.u32()?,
                    message: c.u32()?,
                },
                other => {
                    return Err(AbcDecodeError::fmt_err(
                        "abc.decode.term-opcode",
                        format!("unknown terminator opcode {:#04x}", other),
                    ));
                }
            };
            blocks.push(MirBlock { instrs, term });
        }
        let env = if family == WireFamily::Closures {
            read_env_decl(&mut c, |bytes| {
                decode_mem!(bytes, "a closure environment");
                Ok(())
            })?
        } else {
            None
        };
        module.funcs.push(MirFunction {
            owner: module.owner.clone(),
            name,
            sig,
            slots,
            blocks,
            entry: entry_block,
            source_snapshot: 0,
            spans: Vec::new(),
            env,
        });
    }
    // Sidecar.
    if sidecar_needed {
        let sc_len = c.u32()? as usize;
        let sc = c.take(sc_len)?;
        let mut sc_cur = Cursor {
            data: sc,
            pos: 0,
            steps: 0,
        };
        for function in &mut module.funcs {
            function.source_snapshot = sc_cur.u64()?;
            let nspans = sc_cur.u32()? as usize;
            decode_mem!(
                nspans * std::mem::size_of::<(u32, crate::contract::SpanInfo)>() + 24,
                "a span table"
            );
            let mut spans = Vec::with_capacity(nspans);
            for _ in 0..nspans {
                let instr = sc_cur.u32()?;
                let func = sc_cur.u32()?;
                let start = sc_cur.u32()?;
                let end = sc_cur.u32()?;
                spans.push((instr, crate::contract::SpanInfo { func, start, end }));
            }
            function.spans = spans;
        }
        if sc_cur.pos != sc_cur.data.len() {
            return Err(AbcDecodeError::fmt_err(
                "abc.decode.sidecar-trailing-bytes",
                "trailing bytes inside the source sidecar".into(),
            ));
        }
    }
    if c.pos != c.data.len() {
        return Err(AbcDecodeError::fmt_err(
            "abc.decode.trailing-bytes",
            format!(
                "{} trailing bytes after the declared layout",
                c.data.len() - c.pos
            ),
        ));
    }
    Ok(DecodedAbc {
        version,
        profile,
        module,
    })
}

#[cfg(test)]
mod decode_budget_tests {
    use super::*;
    use crate::contract::MIR_SCHEMA;

    fn owner() -> OwnerScope {
        OwnerScope {
            schema: MIR_SCHEMA.to_string(),
            module: "m".to_string(),
        }
    }

    /// F798-R6-05 replay: a compact wire (≪ 4 MiB) of 60 functions × 6000
    /// empty blocks decodes to >16 MiB of structure — decode itself must
    /// refuse (cumulative pre-allocation guard), never hand out the
    /// over-budget object.
    #[test]
    fn abc_decode_expansion_rejected_before_allocation() {
        let mut m = MirModule::new(owner());
        let ti = m.intern_type(MirType::I32);
        let sig = m.intern_type(MirType::Fn(FnSig {
            params: vec![],
            result: ti,
        }));
        for i in 0..60 {
            m.funcs.push(MirFunction {
                owner: owner(),
                name: format!("f{i}"),
                sig,
                slots: vec![],
                blocks: vec![
                    MirBlock {
                        instrs: vec![],
                        term: Terminator::Jump { target: 0 },
                    };
                    6000
                ],
                entry: 0,
                source_snapshot: 0,
                spans: vec![],
                env: None,
            });
        }
        m.entry = 0;
        let wire = encode_abc(&m).expect("encode");
        let flat = wire.to_flat();
        assert!(
            flat.len() < 4 * 1024 * 1024,
            "the adversarial wire stays under the input cap ({} bytes)",
            flat.len()
        );
        let err = decode_abc(&flat).expect_err("decode must refuse the over-budget object");
        assert_eq!(
            err.code(),
            "av.resource.decode-memory",
            "got {:?}",
            err.code()
        );
    }
}
