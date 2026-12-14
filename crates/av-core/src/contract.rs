//! Frozen contract identities, budgets and the outcome taxonomy
//! (PLAN-798 §3/§5.1, frozen by the T-01 `contract-decision.md` gate).
//!
//! These constants are EXPERIMENTAL probe policy for this plan, not a
//! permanent language-syntax ceiling: they bound the limited
//! `av.core-i32/1` profile and its verification/execution admissions.
//! Exceeding a table budget is a *resource* rejection, never an illegal-
//! syntax or unknown-opcode classification.

use std::fmt;
use std::time::Duration;

// ---------------------------------------------------------------------------
// Identities
// ---------------------------------------------------------------------------

/// Logical schema identity of the Typed MIR produced by this probe.
pub const MIR_SCHEMA: &str = "auto.mir.av-probe/1";
/// Wire schema identity of the ABC format emitted/consumed by this probe.
/// /2 (F798-R12-03): the wire carries the unit/module KIND bit
/// (`FLAG_IS_UNIT`) as load-bearing semantics — kind-less /1 artifacts are
/// a different format generation and can never be read as /2 payloads.
pub const ABC_SCHEMA: &str = "auto.abc.av-probe/2";
/// The one execution profile this probe implements.
pub const AV_PROFILE: &str = "av.core-i32/1";
/// Producer identity used in store envelopes and keys (PLAN-798 §5.4).
pub const PRODUCER_ID: &str = "plan798/av-probe";

// ---------------------------------------------------------------------------
// PLAN-820 `av.data/1` identities (contract-decision.md §1, frozen T-01)
// ---------------------------------------------------------------------------

/// Logical schema identity of the data-profile Typed MIR (independent MIR
/// schema: the data type table carries tags the core-i32 schema never had).
pub const MIR_DATA_SCHEMA: &str = "auto.mir.av-data/1";
/// Wire schema identity of the data-profile ABC format. A SEPARATE magic
/// family from `AVAB`: neither generation can be read as the other.
pub const ABC_DATA_SCHEMA: &str = "auto.abc.av-data/1";
/// The data execution profile: wide scalars (i64/u64/f32/f64, data ops only)
/// plus pure-value non-recursive nested records with field places.
pub const AV_DATA_PROFILE: &str = "av.data/1";
/// Producer identity for data-profile units in store envelopes and keys.
pub const DATA_PRODUCER_ID: &str = "plan820/av-data";
/// Wire magic of the data-profile ABC format (`AVAD`).
pub const ABC_DATA_MAGIC: [u8; 4] = *b"AVAD";
/// Wire version of the data-profile ABC format (v1; profile id 2).
pub const ABC_DATA_VERSION: u16 = 1;
/// Numeric profile id carried in the data wire header.
pub const ABC_PROFILE_DATA: u16 = 2;

// ---------------------------------------------------------------------------
// PLAN-821 `av.owned/1` identities (contract-decision.md §1, frozen T-01)
// ---------------------------------------------------------------------------

/// Logical schema identity of the owned-profile Typed MIR.
pub const MIR_OWNED_SCHEMA: &str = "auto.mir.av-owned/1";
/// Wire schema identity of the owned-profile ABC format. Same `AVAD` magic
/// FAMILY as the data profile, but wire VERSION 2 — a different format
/// generation: v1 (data) and v2 (owned) are mutually unreadable (798 r6
/// generation-isolation precedent); a v1 payload in the v2 decoder is a
/// controlled `abc.decode.version` rejection / deterministic stale miss.
pub const ABC_OWNED_SCHEMA: &str = "auto.abc.av-owned/1";
/// The owned execution profile (PLAN-821): char/Str/StrView/MutRef values,
/// owned records, place borrows, move-kill, replace transactions and
/// all-exit cleanup (Design44 §5–7).
pub const AV_OWNED_PROFILE: &str = "av.owned/1";
/// Producer identity for owned-profile units in store envelopes and keys.
pub const OWNED_PRODUCER_ID: &str = "plan821/av-owned";
/// Wire version of the owned-profile ABC format (v2; profile id 3).
pub const ABC_OWNED_VERSION: u16 = 2;
/// Numeric profile id carried in the owned wire header.
pub const ABC_PROFILE_OWNED: u16 = 3;

/// PLAN-821 owned-profile semantic versions — an INDEPENDENT axis from the
/// core-i32 and data tuples (all three profiles' artifacts key separately).
pub const MIR_OWNED_SEMANTICS: MirSemanticsVersion = MirSemanticsVersion(1);
pub const ABC_OWNED_SEMANTICS: AbcSemanticsVersion = AbcSemanticsVersion(1);
pub const AV_OWNED_SEMANTICS: AvSemanticsVersion = AvSemanticsVersion(1);

// ---------------------------------------------------------------------------
// PLAN-822 `av.collections/1` identities (contract-decision.md §1)
// ---------------------------------------------------------------------------

/// Logical schema identity of the collections-profile Typed MIR.
pub const MIR_COLLECTIONS_SCHEMA: &str = "auto.mir.av-collections/1";
/// Wire schema identity of the collections-profile ABC format. Same `AVAD`
/// magic family as data/owned but wire VERSION 3 — a new generation:
/// v1 (data), v2 (owned) and v3 (collections) are mutually unreadable
/// (798 r6 generation-isolation precedent).
pub const ABC_COLLECTIONS_SCHEMA: &str = "auto.abc.av-collections/1";
/// The collections execution profile (PLAN-822): the owned surface
/// (records/Str/places/move-replace) plus typed `List<T>` and nominal
/// variants (Option/Result/finite enums).
pub const AV_COLLECTIONS_PROFILE: &str = "av.collections/1";
/// Producer identity for collections-profile units in store envelopes/keys.
pub const COLLECTIONS_PRODUCER_ID: &str = "plan822/av-collections";
/// Wire version of the collections-profile ABC format (v3; profile id 4).
pub const ABC_COLLECTIONS_VERSION: u16 = 3;
/// Numeric profile id carried in the collections wire header.
pub const ABC_PROFILE_COLLECTIONS: u16 = 4;

/// PLAN-822 collections-profile semantic versions — an INDEPENDENT axis from
/// the three earlier profiles (artifacts key separately; all start at 1).
pub const MIR_COLLECTIONS_SEMANTICS: MirSemanticsVersion = MirSemanticsVersion(1);
pub const ABC_COLLECTIONS_SEMANTICS: AbcSemanticsVersion = AbcSemanticsVersion(1);
pub const AV_COLLECTIONS_SEMANTICS: AvSemanticsVersion = AvSemanticsVersion(1);

// ---------------------------------------------------------------------------
// PLAN-823 `av.closures/1` identities (contract-decision.md r2 §2.2)
// ---------------------------------------------------------------------------

/// Logical schema identity of the closures-profile Typed MIR.
pub const MIR_CLOSURES_SCHEMA: &str = "auto.mir.av-closures/1";
/// Opt-in borrowed text entry with an owned, fixed-element integer result.
pub const TEXT_I32_LIST_ENTRY_CAPABILITY: &str = "av.text-entry.i32-list/1";
/// Opt-in borrowed text entry with an owned string result (PLAN-1239).
pub const TEXT_STR_ENTRY_CAPABILITY: &str = "av.text-entry.str/1";
/// Checked erasure and recovery in the ordinary AV language lowering.
pub const LANGUAGE_VALUES_CAPABILITY: &str = "av.language-values/1";
/// Keep the source collections calling convention when an AGE package uses
/// the dynamic profile to return checked text and records to its host.
pub const SHARED_COLLECTION_ARGS_CAPABILITY: &str = "av.shared-collection-args/1";
/// Wire schema identity of the closures-profile ABC format. Same `AVAD`
/// magic FAMILY, wire VERSION 5 — v4 (dynamic) and v5 (closures) are
/// mutually unreadable format generations (the 798 r6 isolation precedent).
pub const ABC_CLOSURES_SCHEMA: &str = "auto.abc.av-closures/1";
/// The closures execution profile (PLAN-823): typed owned closure
/// environments, checked indirect calls and move / explicit-clone escape
/// captures; subsumes the collections surface.
pub const AV_CLOSURES_PROFILE: &str = "av.closures/1";
/// Producer identity for closures-profile units in store envelopes/keys.
pub const CLOSURES_PRODUCER_ID: &str = "plan823/av-closures";
/// Wire version of the closures-profile ABC format (v5; profile id 6).
pub const ABC_CLOSURES_VERSION: u16 = 5;
/// Numeric profile id carried in the closures wire header.
pub const ABC_PROFILE_CLOSURES: u16 = 6;

/// PLAN-823 closures-profile semantic versions — an INDEPENDENT axis (all
/// start at 1; the five profiles' artifacts key separately).
pub const MIR_CLOSURES_SEMANTICS: MirSemanticsVersion = MirSemanticsVersion(1);
pub const ABC_CLOSURES_SEMANTICS: AbcSemanticsVersion = AbcSemanticsVersion(1);
pub const AV_CLOSURES_SEMANTICS: AvSemanticsVersion = AvSemanticsVersion(1);

/// Per-env field-count guard (module table family, aligned with
/// `MAX_RECORD_FIELDS`; contract-decision r2 §4).
pub const MAX_ENV_FIELDS: usize = 1024;
// PLAN-824 `av.dynamic/1` identities (contract-decision.md §6, frozen r2:
// profile id 5 / AVAD v4 — id 4 and v3 were taken by `av.collections/1`)
// ---------------------------------------------------------------------------

/// Logical schema identity of the dynamic-profile Typed MIR.
pub const MIR_DYNAMIC_SCHEMA: &str = "auto.mir.av-dynamic/1";
/// Wire schema identity of the dynamic-profile ABC format (`AVAD` family,
/// wire VERSION 4 — v1/v2/v3/v4 are mutually unreadable generations).
pub const ABC_DYNAMIC_SCHEMA: &str = "auto.abc.av-dynamic/1";
/// The dynamic execution profile (PLAN-824): the collections surface plus
/// the checked type-erasure Dyn container (DYN_PACK/DYN_IS/DYN_TAKE over
/// the whitelisted value closure).
pub const AV_DYNAMIC_PROFILE: &str = "av.dynamic/1";
/// Producer identity for dynamic-profile units in store envelopes/keys.
pub const DYNAMIC_PRODUCER_ID: &str = "plan824/av-dynamic";
/// Wire version of the dynamic-profile ABC format (v4; profile id 5).
pub const ABC_DYNAMIC_VERSION: u16 = 4;
/// PLAN-1355: the ARRAYS generation of the `AVAD` magic family. A module
/// of the collections / closures / dynamic profile whose type table holds
/// an `Array` (or that uses `ARRAY_NEW`) is encoded at this version with
/// its OWN profile id unchanged; every other module keeps its family's
/// version and stays byte-identical. A reader that predates the arrays
/// generation rejects this version as unknown (never reads an array as a
/// list); this build reads both generations and admits the array type tag
/// and opcode only on this one.
pub const ABC_ARRAYS_VERSION: u16 = 6;
/// Numeric profile id carried in the dynamic wire header.
pub const ABC_PROFILE_DYNAMIC: u16 = 5;

/// PLAN-824 dynamic-profile semantic versions — an INDEPENDENT axis (all
/// profiles' artifacts key separately; start at 1).
pub const MIR_DYNAMIC_SEMANTICS: MirSemanticsVersion = MirSemanticsVersion(1);
pub const ABC_DYNAMIC_SEMANTICS: AbcSemanticsVersion = AbcSemanticsVersion(1);
pub const AV_DYNAMIC_SEMANTICS: AvSemanticsVersion = AvSemanticsVersion(1);

/// Single-list element-count guard (collections contract-decision §5).
/// len/cap arithmetic is checked u32→u64 throughout; a breach is a resource
/// rejection (`av.resource.list-elems`), never a syntax classification.
pub const MAX_LIST_ELEMS: usize = 65_536;

// ---------------------------------------------------------------------------
// PLAN-862 `av.entry-unit/1` identities (entry-contract.md §1, frozen T-02)
// ---------------------------------------------------------------------------

/// Logical schema identity of the entry-unit-profile Typed MIR.
pub const MIR_ENTRY_UNIT_SCHEMA: &str = "auto.mir.av-entry-unit/1";
/// Wire schema identity of the entry-unit-profile ABC format. A NEW magic
/// family (`AVAU`, wire version 1): neither the `AVAB` core family nor the
/// `AVAD` v1..v5 generations can be read as it, and vice versa.
pub const ABC_ENTRY_UNIT_SCHEMA: &str = "auto.abc.av-entry-unit/1";
/// The entry-unit execution profile (PLAN-862): the scalar compute surface
/// plus the Unit RESULT channel and the entry-kind contract. No text/record
/// surface (those stay in their own profiles).
pub const AV_ENTRY_UNIT_PROFILE: &str = "av.entry-unit/1";
/// Producer identity for entry-unit-profile units in store envelopes/keys.
pub const ENTRY_UNIT_PRODUCER_ID: &str = "plan862/av-entry-unit";
/// Wire magic of the entry-unit-profile ABC format (`AVAU`).
pub const ABC_ENTRY_UNIT_MAGIC: [u8; 4] = *b"AVAU";
/// Wire version of the entry-unit-profile ABC format (v1 within the new
/// family; profile id 7).
pub const ABC_ENTRY_UNIT_VERSION: u16 = 1;
/// Numeric profile id carried in the entry-unit wire header (1..6 are the
/// core/data/owned/collections/dynamic/closures ids).
pub const ABC_PROFILE_ENTRY_UNIT: u16 = 7;

/// PLAN-862 entry-unit-profile semantic versions — an INDEPENDENT axis (all
/// profiles' artifacts key separately; start at 1).
pub const MIR_ENTRY_UNIT_SEMANTICS: MirSemanticsVersion = MirSemanticsVersion(1);
pub const ABC_ENTRY_UNIT_SEMANTICS: AbcSemanticsVersion = AbcSemanticsVersion(1);
pub const AV_ENTRY_UNIT_SEMANTICS: AvSemanticsVersion = AvSemanticsVersion(1);

/// Per-record field-count guard (module table family; contract-decision §8).
pub const MAX_RECORD_FIELDS: usize = 1024;
/// Field-path depth guard for FIELD_GET/FIELD_SET (u16 domain, explicit cap).
pub const MAX_FIELD_PATH_LEN: usize = 64;

/// Semantic-version tuple carriers. A change in any of these values must
/// invalidate previously persisted artifacts of that stage (probe cache key
/// component; the numeric values are frozen by T-01).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct MirSemanticsVersion(pub u32);
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct AbcSemanticsVersion(pub u32);
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct AvSemanticsVersion(pub u32);

pub const MIR_SEMANTICS: MirSemanticsVersion = MirSemanticsVersion(1);
/// 2 (F798-R12-03): ABC semantics distinguish unit vs complete-module
/// kind; 1 = the kind-less generation whose artifacts must miss/reject.
pub const ABC_SEMANTICS: AbcSemanticsVersion = AbcSemanticsVersion(2);
pub const AV_SEMANTICS: AvSemanticsVersion = AvSemanticsVersion(1);

/// PLAN-820 data-profile semantic versions — an INDEPENDENT axis from the
/// core-i32 tuple above (the two profiles' artifacts key separately; a bump
/// on one axis never invalidates the other). All start at 1.
pub const MIR_DATA_SEMANTICS: MirSemanticsVersion = MirSemanticsVersion(1);
pub const ABC_DATA_SEMANTICS: AbcSemanticsVersion = AbcSemanticsVersion(1);
pub const AV_DATA_SEMANTICS: AvSemanticsVersion = AvSemanticsVersion(1);

/// Capability that admits the closed test-only trace intrinsic set
/// (same string as the HIR front door, `hir.test.trace.v1`).
pub const TRACE_CAPABILITY: &str = "hir.test.trace.v1";
pub const TEXT_SCAN_CAPABILITY: &str = "av.text.scan/1";
pub const TEXT_CASE_CAPABILITY: &str = "av.text.case/1";
pub const GLOBAL_TAKE_CAPABILITY: &str = "av.globals.take/1";

/// PLAN-821: the text runtime capability the text-record source domain
/// derives for resource modules (782: 组合模块派生 `ac.runtime.text.v1`).
/// Admitted ONLY on owned-profile modules at MIR verification.
pub const TEXT_RUNTIME_CAPABILITY: &str = "ac.runtime.text.v1";

/// PLAN-105 T-02（U03 真语料 013）：AGE 组件面（collections 域）的**元素视图**
/// 能力标记——lowering 用它放行 owned 元素整读/字段视图的 place 形状；verify
/// 侧的元素视图裁决由组件面前门（`elem_view`）给出，本能力不改变运行语义。
pub const AGE_ELEM_VIEW_CAPABILITY: &str = "ac.age.elem-view.v1";

// ---------------------------------------------------------------------------
// Frozen budgets (PLAN-798 §3; resource rejection on breach)
// ---------------------------------------------------------------------------

/// Maximum size of one source / HIR / ABC *input* presented to the probe.
pub const MAX_INPUT_BYTES: usize = 4 * 1024 * 1024;
/// Maximum bytes of one encoded ABC presented to the decoder (PLAN-1143:
/// the self-hosted compiler's own ABC crossed the 4 MiB input budget; source
/// and HIR inputs keep `MAX_INPUT_BYTES`).
pub const MAX_ABC_INPUT_BYTES: usize = 8 * 1024 * 1024;
/// Maximum bytes in one codec page (encode flush / decode feed granularity).
pub const MAX_CODEC_PAGE_BYTES: usize = 256 * 1024;
/// Total table entries (types + consts + imports + functions + blocks +
/// slots + instructions) allowed in one MIR/ABC unit before allocation.
pub const MAX_TABLE_ENTRIES: usize = 65_536;
/// Nesting budget enforced at the OLD source/HIR text front door, before the
/// legacy recursive parser runs (probe admission, not a language rule).
pub const MAX_FRONTEND_NESTING: u32 = 128;
/// MIR/ABC verification work-step ceiling per request.
pub const MAX_VERIFY_WORK_STEPS: u64 = 2_000_000;
/// MIR/ABC verification wall ceiling per request.
pub const MAX_VERIFY_WALL: Duration = Duration::from_millis(5_000);
/// AV execution instruction-step ceiling per request.
pub const MAX_AV_INSTR_STEPS: u64 = 1_000_000;
/// AV guest frame ceiling (guest recursion never rides the host stack).
pub const MAX_AV_FRAMES: usize = 1024;
/// AV live slot-data ceiling across all frames.
pub const MAX_AV_SLOT_BYTES: usize = 8 * 1024 * 1024;
/// AV execution wall ceiling per request.
pub const MAX_AV_WALL: Duration = Duration::from_millis(2_000);
/// Instructions between cancellation-flag checks.
pub const CANCEL_CHECK_INTERVAL: u64 = 1024;
/// Test-trace byte ceiling for one execution.
pub const MAX_TRACE_BYTES: usize = 64 * 1024;

/// Slot cell size used for the live-slot-bytes budget accounting.
pub const SLOT_CELL_BYTES: usize = std::mem::size_of::<Value>();

/// Upper bound on the verifier's composite analysis allocations (the
/// definite-initialization bitsets over blocks × slot words, per function),
/// checked BEFORE those structures are allocated (F798-R3-08: a dense
/// 16384-slot/8192-block unit previously allocated ~51.7 MiB of matrices
/// before the work-step budget rejected it). Part of the 16 MiB staging
/// partition of the managed 32 MiB envelope.
pub const MAX_VERIFY_ANALYSIS_BYTES: usize = 16 * 1024 * 1024;
/// PLAN-105 W110（D-105-预算裁定 a）：AGE 组件面的分析预算分档——真实
/// 组件 handler（012 Tick 形）的 ownership root 矩阵随视图/占位槽数二次
/// 增长，16MB 基线档对全组最大 handler 过紧；AGE 面（携带
/// `ac.age.elem-view.v1`）走 64MB 档（~2x 头寸），其余 profile 保持冻结
/// 基线。二次 blowup 门在两档均有效（阈值仍先于分配检查）。
/// PLAN-117（round-38 修订）：029 真语料的最大 handler（GalQuery + 内联
/// GalApply：try + 嵌套循环 + json 值链）的所有权分析估计 ~256MB——组件面
/// 档随真实组件语料上调（64MB 档针对 012 Tick 形；二次 blowup 门两档均
/// 有效，逃逸/分配保护不变）。
pub const MAX_VERIFY_ANALYSIS_BYTES_AGE_COMPONENT: usize = 256 * 1024 * 1024;
/// Upper bound on one decoded module's structural heap estimate, checked
/// at admission before deep verification (wire length is not a working-set
/// proxy; a tiny wire can declare large tables).
/// PLAN-1143 (2026-12-08 ruling): doubled from 16 MiB to 32 MiB to match
/// the 2026-12-06 `MAX_ABC_INPUT_BYTES` increase (4 MiB -> 8 MiB) while
/// preserving the 4x wire-to-decoded ratio.
pub const MAX_DECODED_MODULE_BYTES: usize = 32 * 1024 * 1024;
/// PLAN-1216 Wave 5q: AGE component/package face tier for whole-module
/// `verify_mir` structural heap estimate (mirrors `MAX_VERIFY_ANALYSIS_BYTES_AGE_COMPONENT`
/// for large multi-file apps such as `jade-edit` ~22.5 MiB and `auto-musk`).
/// Non-AGE profiles and per-unit ABC wire decoding stay frozen at `MAX_DECODED_MODULE_BYTES`.
pub const MAX_DECODED_MODULE_BYTES_AGE_COMPONENT: usize = 128 * 1024 * 1024;

// ---------------------------------------------------------------------------
// Values and traps
// ---------------------------------------------------------------------------

/// A value of the limited profiles. `bool` is not an arbitrary integer: it
/// keeps its own kind end to end. The data profile (PLAN-820) adds the wide
/// scalars `i64`/`u64`/`f32`/`f64` — floats keep their exact bit pattern
/// end to end (no arithmetic exists in this profile, so NaN payloads and
/// signed zeros are never canonicalized) — and immutable pure-value records
/// (shared by `Rc`; structural immutability makes a shallow clone
/// observationally equal to a deep copy).
///
/// The owned profile (PLAN-821, Design44 §4.1/§7) adds `char`, owned `Str`
/// buffers (`StrHandle` — an owning handle, NEVER `Copy`; cloning
/// duplicates the handle = one more owner), read-only `StrView` borrows
/// (frame/slot-rooted or static-const-rooted; a view never owns) and
/// `MutRef` exclusive write tokens. `Rust Copy` is not derived for owned
/// resources by construction (the handle's Drop reports the final release
/// to the arena).
///
/// `PartialEq`/`Eq` are BIT-EXACT for floats (`to_bits`): two NaNs with the
/// same payload are equal, `0.0 != -0.0`. Str compares by BYTES (the
/// allocation id is not identity). The type is `Clone` but not `Copy`
/// since the record/str variants own shared data.
#[derive(Clone, Debug)]
pub enum Value {
    I32(i32),
    /// PLAN-862: the unit value — a zero-width result with no payload. It is
    /// NOT `I32(0)`: the two are different payloads and never compare equal,
    /// never mix in operators and never substitute for each other.
    Unit,
    Bool(bool),
    I64(i64),
    U64(u64),
    F32(f32),
    F64(f64),
    /// PLAN-961 numeric surface: narrow integers — exact values, same
    /// discipline as the wide scalars (no channel-riding phantoms).
    I8(i8),
    U8(u8),
    U32(u32),
    Record(std::rc::Rc<RecordValue>),
    /// Unicode scalar (PLAN-774): domain-checked (no surrogates, ≤0x10FFFF)
    /// end to end; never implicitly an integer.
    Char(char),
    /// Owned UTF-8 buffer behind an owning handle.
    Str(StrHandle),
    /// Borrowed read-only view: a (frame, slot, generation) root plus a
    /// Unicode-scalar range, or a static view over a const's bytes. A view
    /// has NO drop right and never owns.
    StrView(StrView),
    /// Exclusive write-borrow token over a root slot (PLAN-821 §5.1.3).
    /// Not copyable (exclusivity); released by BORROW_END or frame exit.
    MutRef(MutRefV),
    /// Owned typed list (PLAN-822, `av.collections/1`): an owning handle to
    /// a [`ListBuf`]. NEVER `Copy`; cloning duplicates the handle = one more
    /// owner (shared buffer, same epoch). Structural changes (realloc /
    /// element shift) bump the buffer epoch; stale places must not touch the
    /// new buffer.
    List(ListHandle),
    /// Nominal variant value (PLAN-822): Option/Result/finite enums. `disc`
    /// is the arm index; `payload` is the live arm's payload (no-payload
    /// arms carry `None`). A payload-moved arm (after VARIANT_PROJECT of an
    /// owned payload) also carries `None` — verification keeps those states
    /// apart; the runtime re-check is defense in depth.
    Variant(VariantValue),
    /// Index Place/token (PLAN-822, §5.1.3): a retained reference to ONE
    /// list element — its root (frame, slot), the buffer identity and
    /// STRUCTURAL epoch at mint time, the element index, and the element's
    /// per-element generation at mint time. Structural changes (realloc /
    /// element shift) bump the epoch; in-place element replacement bumps
    /// the element generation — a stale place read/write traps
    /// `av.trap.stale-place` BEFORE any buffer access (defense in depth;
    /// verification gates the admitted shapes).
    Place(ListPlaceV),
    /// Runtime closure reference (PLAN-823, `av.closures/1`): binds the
    /// concrete callee, its signature type-table entry, the environment-
    /// store handle and the binding generation. Copyable METADATA — the
    /// env payload lives in the executor's per-execution env store, so
    /// dropping the reference value itself never frees an env (release is
    /// the executor's Drop/frame-exit path; the store outlives frames).
    Closure(ClosureRefV),
    /// Type-erased dynamic value (PLAN-824, `av.dynamic/1`): an owning
    /// share of a checked [`crate::dynamic::DynValue`] — the whitelist-
    /// clean (value, DynType) pair whose only constructors are
    /// `DynValue::pack` and the portable decoder. Cloning bumps the share
    /// (like every handle); the DYN instructions are the only in-guest
    /// minting path (verification gates the erased closure).
    Dyn(std::rc::Rc<crate::dynamic::DynValue>),
    /// PLAN-964 (L-21): the null value — a zero-width payload distinct
    /// from `Unit` (Unit is the no-value RESULT; Nil is the null VALUE).
    /// Never mixed in operators; `==`/`!=` over Nil pairs is the only
    /// admitted use.
    Nil,
    /// PLAN-964 (L-16/L-20): a shared mutable string-keyed object cell.
    /// Cloning the value clones the CELL REFERENCE (alias — writes through
    /// one alias are visible through every alias); the buffer frees at the
    /// last reference (Rc). Cyclic self-insertion is rejected
    /// deterministically at `ObjectSet` (`av.dyn.object-cycle`), so the
    /// last-owner release always fires — no GC.
    Object(std::rc::Rc<std::cell::RefCell<ObjectData>>),
    /// PLAN-964 (INT-1026/IF-VAL): a neutral external value/callable
    /// reference — an owning share of a provider-owned cell with
    /// retain/drop hooks (retain = clone, drop = last-reference release,
    /// exactly once). Never portable-freezable while live. The provider
    /// identity/kind facts mirror `ace-foreign-contract`'s
    /// `ResKind::Handle{provider}` shape; no PyO3 / second resource
    /// ledger is implied.
    External(std::rc::Rc<std::cell::RefCell<ExternalCell>>),
}

/// The key domain of an Auto object. The tag participates in equality, so
/// e.g. 1, true, and "1" are different keys.
#[derive(Clone, Debug)]
pub enum ObjectKey {
    Text(StrHandle),
    Int(i32),
    Bool(bool),
}

impl PartialEq for ObjectKey {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Text(a), Self::Text(b)) => a.bytes() == b.bytes(),
            (Self::Int(a), Self::Int(b)) => a == b,
            (Self::Bool(a), Self::Bool(b)) => a == b,
            _ => false,
        }
    }
}

impl Eq for ObjectKey {}

impl std::hash::Hash for ObjectKey {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::mem::discriminant(self).hash(state);
        match self {
            Self::Text(text) => text.bytes().hash(state),
            Self::Int(value) => value.hash(state),
            Self::Bool(value) => value.hash(state),
        }
    }
}

impl ObjectKey {
    pub(crate) fn from_value(value: Value) -> Option<Self> {
        match value {
            Value::Str(value) => Some(Self::Text(value)),
            Value::I32(value) => Some(Self::Int(value)),
            Value::Bool(value) => Some(Self::Bool(value)),
            _ => None,
        }
    }

    pub(crate) fn text_bytes(&self) -> Option<&[u8]> {
        match self {
            Self::Text(text) => Some(text.bytes()),
            _ => None,
        }
    }

    pub(crate) fn detached(self) -> Self {
        match self {
            Self::Text(text) => Self::Text(StrHandle::detached(text.bytes().into())),
            other => other,
        }
    }
}

/// Shared object payload, with entries in insertion order.
#[derive(Clone, Debug)]
pub struct ObjectData {
    pub entries: Vec<(ObjectKey, Value)>,
}

/// One PLAN-964 external cell (INT-1026/IF-VAL): provider identity, kind
/// label, an opaque token payload and the last-drop hook. The cell is
/// shared and mutable (aliases observe writes); the `drop_hook` fires
/// exactly once when the LAST reference drops. (Deliberately not
/// `#[derive(Debug)]` — the hook is a closure; the manual impl shows the
/// provider identity only.)
pub struct ExternalCell {
    pub provider: String,
    pub kind: u32,
    pub token: u64,
    pub drop_hook: Option<std::rc::Rc<dyn Fn()>>,
}

impl std::fmt::Debug for ExternalCell {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ExternalCell")
            .field("provider", &self.provider)
            .field("kind", &self.kind)
            .field("token", &self.token)
            .field("drop_hook", &self.drop_hook.is_some())
            .finish()
    }
}

/// PLAN-964 (INT-1026): the last-reference release fires the provider's
/// drop hook exactly once — the retain/drop protocol's release arm.
impl Drop for ExternalCell {
    fn drop(&mut self) {
        if let Some(hook) = self.drop_hook.take() {
            hook();
        }
    }
}

/// The `Value::Closure` payload (PLAN-823 §5.1.1): the closure identity —
/// callee function, signature TYPE-table entry, env-store handle and the
/// binding generation (V-03/V-04 handle domains; handles are monotonic
/// per execution, never reused).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClosureRefV {
    pub func: u32,
    pub sig: u32,
    pub env: u64,
    pub gen: u64,
}

/// The `Value::Place` payload: (frame, slot) root + buffer identity +
/// structural epoch + element index + element generation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListPlaceV {
    pub frame: u32,
    pub slot: u32,
    pub buf_id: u64,
    pub epoch: u64,
    pub index: u32,
    pub elem_gen: u32,
}

/// One pure-value record: the owning type-table index plus the field values
/// in DECLARATION order. Constructed only by AGGREGATE/FIELD_SET rebuilds;
/// never mutated in place. An uninitialized record SLOT (def-before-use is
/// forbidden by the definite-initialization analysis) holds a placeholder
/// with an empty field list — same never-observed guarantee as the i32/bool
/// typed zero, and structurally distinct from any admitted record value.
#[derive(Clone, Debug)]
pub struct RecordValue {
    pub ty: u32,
    pub fields: Vec<Value>,
}

/// The shared payload of one owned Str buffer. `id` is the arena allocation
/// identity (event-ledger key); `bytes` is the UTF-8 content (invariant:
/// valid UTF-8 — construction goes through `from_utf8`/`String` only).
#[derive(Debug)]
pub struct StrBuf {
    pub id: u64,
    pub bytes: Box<[u8]>,
    error_origin: Option<LanguageErrorOrigin>,
    /// PLAN-1132: the buffer's reusable scalar-scan state (travels with the
    /// payload, so every view sharing this buffer continues the same walk).
    scan: crate::owned_text::TextScan,
}

/// Owning handle to an [`StrBuf`] (the `Value::Str` payload). Cloning adds
/// one owner; the LAST handle's drop reports the free to the arena when one
/// is attached (`hook` is `None` for placeholders — the never-read typed
/// zeros — and for out-of-execution copies, e.g. test fixtures, where no
/// ledger exists).
#[derive(Debug)]
pub struct StrHandle {
    pub rc: std::rc::Rc<StrBuf>,
    hook: Option<std::rc::Rc<std::cell::RefCell<crate::owned_text::ArenaCore>>>,
}

impl StrHandle {
    /// A handle with NO arena hook (placeholder / out-of-execution value).
    pub fn detached(bytes: Box<[u8]>) -> Self {
        StrHandle {
            rc: std::rc::Rc::new(StrBuf {
                id: 0,
                bytes,
                error_origin: None,
                scan: crate::owned_text::TextScan::new(),
            }),
            hook: None,
        }
    }
    /// A LEDGERED handle: the arena mints the id and receives the final
    /// release report (only the arena constructs these).
    pub fn attached(
        id: u64,
        bytes: Box<[u8]>,
        hook: std::rc::Rc<std::cell::RefCell<crate::owned_text::ArenaCore>>,
    ) -> Self {
        StrHandle {
            rc: std::rc::Rc::new(StrBuf {
                id,
                bytes,
                error_origin: None,
                scan: crate::owned_text::TextScan::new(),
            }),
            hook: Some(hook),
        }
    }
    pub fn bytes(&self) -> &[u8] {
        &self.rc.bytes
    }
    /// PLAN-1132: the buffer's scalar-scan state, for [`crate::owned_text::TextScan::seek`].
    pub fn scan(&self) -> &crate::owned_text::TextScan {
        &self.rc.scan
    }
    pub(crate) fn set_error_origin(&mut self, origin: LanguageErrorOrigin) {
        std::rc::Rc::get_mut(&mut self.rc)
            .expect("fresh error message handle")
            .error_origin = Some(origin);
    }

    pub(crate) fn error_origin(&self) -> Option<LanguageErrorOrigin> {
        self.rc.error_origin
    }

    /// PLAN-919: a LEDGERED handle (minted by the arena) vs a detached
    /// placeholder / out-of-execution value. Only attached handles are
    /// lifecycle owners.
    pub fn is_attached(&self) -> bool {
        self.hook.is_some()
    }
}

impl Clone for StrHandle {
    fn clone(&self) -> Self {
        StrHandle {
            rc: std::rc::Rc::clone(&self.rc),
            hook: self.hook.clone(),
        }
    }
}

impl Drop for StrHandle {
    fn drop(&mut self) {
        // Exactly-one-strong-ref (this handle) ⇒ this drop is the final
        // release: report the free event while the payload is still alive.
        if let Some(hook) = self.hook.take() {
            if std::rc::Rc::strong_count(&self.rc) == 1 {
                crate::owned_text::ArenaCore::report_free(&hook, self.rc.id, self.rc.bytes.len());
            }
        }
    }
}

/// Borrowed view source (774 SNAPSHOT semantics, source-text.md: "旧构
/// 造的 view 读作陈旧"): a view SHARES the buffer it was created from —
/// a later replace of the owning place leaves the view reading the OLD
/// bytes (the share keeps them alive); it never roots at a mutable place.
/// Static views reference a module constant's bytes (immortal literals).
#[derive(Clone, Debug)]
pub enum StrViewSrc {
    /// An Rc share of the buffer this view was minted over. The share is
    /// NOT ownership: the view has no drop right, and the buffer's free
    /// event fires only when the LAST reference (owner or view) goes.
    Share(StrHandle),
    /// Backed by a module constant's bytes (a literal borrowing source:
    /// immortal). F821-R1-03: the view carries the RESOLVED bytes of the
    /// OWNING unit's constant — a bare const INDEX resolves against the
    /// wrong table when the view crosses function-unit boundaries (each
    /// unit has an independent const index domain).
    Static { buf: std::rc::Rc<StaticText> },
}

/// PLAN-1132: a module constant's resolved literal bytes with their
/// reusable scalar-scan state (same role as the owned `StrBuf`'s).
#[derive(Debug)]
pub struct StaticText {
    bytes: Box<[u8]>,
    scan: crate::owned_text::TextScan,
}

impl StaticText {
    pub fn new(bytes: Box<[u8]>) -> Self {
        StaticText {
            bytes,
            scan: crate::owned_text::TextScan::new(),
        }
    }

    /// The literal's scalar-scan state, for [`crate::owned_text::TextScan::seek`].
    pub fn scan(&self) -> &crate::owned_text::TextScan {
        &self.scan
    }
}

/// Compared by content, as the bare byte buffers were.
impl PartialEq for StaticText {
    fn eq(&self, other: &Self) -> bool {
        self.bytes == other.bytes
    }
}
impl Eq for StaticText {}

impl std::ops::Deref for StaticText {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        &self.bytes
    }
}

/// The `Value::StrView` payload: source + Unicode-scalar range `[start, end)`.
#[derive(Clone, Debug)]
pub struct StrView {
    pub src: StrViewSrc,
    pub start: u32,
    pub end: u32,
}

impl PartialEq for StrView {
    fn eq(&self, other: &Self) -> bool {
        let bytes_eq = match (&self.src, &other.src) {
            (StrViewSrc::Share(a), StrViewSrc::Share(b)) => a.bytes() == b.bytes(),
            (StrViewSrc::Static { buf: a }, StrViewSrc::Static { buf: b }) => a == b,
            _ => false,
        };
        bytes_eq && self.start == other.start && self.end == other.end
    }
}
impl Eq for StrView {}

/// The `Value::MutRef` payload: exclusive token over (frame, slot) at a
/// generation. Invariants are enforced by the verifier's borrow analysis;
/// the runtime re-checks the generation at use (V-05 defense in depth).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MutRefV {
    pub frame: u32,
    pub slot: u32,
    pub gen: u64,
}

/// The shared payload of one owned list buffer (PLAN-822). `id` is the
/// arena allocation identity (event-ledger key); `epoch` bumps on every
/// STRUCTURAL change (realloc, element insert/remove shift) so stale
/// places can be detected; `cap` is the spare capacity in slots;
/// `elems` are the element values in index order.
#[derive(Clone, Debug)]
pub struct ListBuf {
    pub id: u64,
    pub epoch: u64,
    pub cap: u32,
    /// PLAN-1355: `true` when this buffer backs a fixed-length ARRAY.
    /// `mir_verify` already rejects every size-changing instruction on an
    /// array-typed slot; the interpreter's structural ops re-check this
    /// flag as defense in depth.
    pub fixed: bool,
    pub elems: Vec<Value>,
    /// Per-element replacement generations (PLAN-822 §4): position i's
    /// generation bumps on every in-place replacement of that element
    /// (LIST_SET / LIST_FIELD_SET / PLACE_SET); structural shifts carry
    /// the generations WITH their elements. A retained place compares
    /// its mint-time generation against the current one.
    pub elem_gens: Vec<u32>,
}

/// Owning handle to a [`ListBuf`] (the `Value::List` payload). Cloning adds
/// one owner; the LAST handle's drop reports the free to the arena when one
/// is attached (`hook` is `None` for placeholders and out-of-execution
/// copies, mirroring `StrHandle`).
#[derive(Debug)]
pub struct ListHandle {
    pub rc: std::rc::Rc<std::cell::RefCell<ListBuf>>,
    hook: Option<std::rc::Rc<std::cell::RefCell<crate::owned_text::ArenaCore>>>,
}

impl ListHandle {
    /// A handle with NO arena hook (placeholder / out-of-execution value).
    pub fn detached(elems: Vec<Value>) -> Self {
        let gens = vec![0u32; elems.len()];
        ListHandle {
            rc: std::rc::Rc::new(std::cell::RefCell::new(ListBuf {
                id: 0,
                epoch: 0,
                cap: elems.len() as u32,
                fixed: false,
                elems,
                elem_gens: gens,
            })),
            hook: None,
        }
    }
    /// A LEDGERED handle: the arena mints the id and receives the final
    /// release report (only the arena constructs these).
    pub fn attached(
        id: u64,
        elems: Vec<Value>,
        hook: std::rc::Rc<std::cell::RefCell<crate::owned_text::ArenaCore>>,
    ) -> Self {
        let gens = vec![0u32; elems.len()];
        ListHandle {
            rc: std::rc::Rc::new(std::cell::RefCell::new(ListBuf {
                id,
                epoch: 0,
                cap: elems.len() as u32,
                fixed: false,
                elems,
                elem_gens: gens,
            })),
            hook: Some(hook),
        }
    }
    pub fn len(&self) -> usize {
        self.rc.borrow().elems.len()
    }

    /// Buffer identity (the `ListBuf::id` the arena allocated): two handles
    /// alias ONE buffer iff their ids are equal. PLAN-909 clone memo — a
    /// closure-clone root must copy a shared cell exactly once and re-share
    /// the copy, preserving the original graph's internal sharing shape.
    pub fn buf_id(&self) -> u64 {
        self.rc.borrow().id
    }
    /// PLAN-919: a LEDGERED handle vs a detached placeholder (see
    /// [`StrHandle::is_attached`]).
    pub fn is_attached(&self) -> bool {
        self.hook.is_some()
    }
}

impl Clone for ListHandle {
    fn clone(&self) -> Self {
        ListHandle {
            rc: std::rc::Rc::clone(&self.rc),
            hook: self.hook.clone(),
        }
    }
}

impl Drop for ListHandle {
    fn drop(&mut self) {
        // Exactly-one-strong-ref (this handle) ⇒ this drop is the final
        // release: report the free event while the payload is still alive.
        if let Some(hook) = self.hook.take() {
            if std::rc::Rc::strong_count(&self.rc) == 1 {
                let (id, elem_count) = {
                    let b = self.rc.borrow();
                    (b.id, b.elems.len())
                };
                crate::owned_text::ArenaCore::report_free(&hook, id, elem_count);
            }
        }
    }
}

/// The `Value::Variant` payload: nominal type-table index, live arm index,
/// and the live arm's payload (no-payload arms carry `None`). The payload
/// rides an `Rc` (F822-R10-01): a Value clone must be a SHALLOW handle
/// bump for every supported kind — nested Variant snapshot trees are the
/// deep-clone visitor's job, never derived-Clone recursion.
#[derive(Clone, Debug)]
pub struct VariantValue {
    pub ty: u32,
    pub disc: u32,
    pub payload: Option<std::rc::Rc<Value>>,
}

impl PartialEq for Value {
    fn eq(&self, other: &Self) -> bool {
        use Value::*;
        match (self, other) {
            (I32(a), I32(b)) => a == b,
            (Bool(a), Bool(b)) => a == b,
            (I64(a), I64(b)) => a == b,
            (U64(a), U64(b)) => a == b,
            // PLAN-961 numeric surface: exact-value equality.
            (I8(a), I8(b)) => a == b,
            (U8(a), U8(b)) => a == b,
            (U32(a), U32(b)) => a == b,
            (F32(a), F32(b)) => a.to_bits() == b.to_bits(),
            (F64(a), F64(b)) => a.to_bits() == b.to_bits(),
            (Record(a), Record(b)) => {
                // Nominal identity first (same type index), then fields.
                a.ty == b.ty && a.fields == b.fields
            }
            // Str compares BY CONTENT (the allocation id is not identity):
            // two independently cloned buffers of equal bytes are equal.
            (Str(a), Str(b)) => a.bytes() == b.bytes(),
            (Char(a), Char(b)) => a == b,
            (StrView(a), StrView(b)) => a == b,
            (MutRef(a), MutRef(b)) => a == b,
            // List compares BY CONTENT element-wise (the allocation id and
            // epoch are not identity), mirroring the Str rule.
            (List(a), List(b)) => {
                let (ra, rb) = (a.rc.borrow(), b.rc.borrow());
                ra.elems == rb.elems
            }
            (Variant(a), Variant(b)) => a.ty == b.ty && a.disc == b.disc && a.payload == b.payload,
            (Place(a), Place(b)) => a == b,
            (Closure(a), Closure(b)) => a == b,
            // Dyn compares by the container's own (value, type) equality —
            // content identity, never the Rc pointer.
            (Dyn(a), Dyn(b)) => a == b,
            (Nil, Nil) => true,
            // Object compares BY CONTENT entry-wise (keys + values); the
            // cell reference is not identity — two aliases of one cell
            // compare equal to a deep copy of equal entries.
            (Object(a), Object(b)) => {
                let (ra, rb) = (a.borrow(), b.borrow());
                ra.entries.len() == rb.entries.len()
                    && ra
                        .entries
                        .iter()
                        .zip(rb.entries.iter())
                        .all(|((ka, va), (kb, vb))| ka == kb && va == vb)
            }
            // External compares by provider identity + token — same cell
            // through different aliases compares equal (content identity
            // is the cell itself, not a byte snapshot).
            (External(a), External(b)) => {
                let (ra, rb) = (a.borrow(), b.borrow());
                ra.provider == rb.provider && ra.kind == rb.kind && ra.token == rb.token
            }
            _ => false,
        }
    }
}
impl Eq for Value {}

impl Value {
    pub fn type_name(&self) -> &'static str {
        match self {
            Value::I32(_) => "i32",
            // PLAN-862: the unit value is its own kind — never "i32".
            Value::Unit => "unit",
            Value::Bool(_) => "bool",
            Value::I64(_) => "i64",
            Value::U64(_) => "u64",
            Value::F32(_) => "f32",
            Value::F64(_) => "f64",
            // PLAN-961 numeric surface.
            Value::I8(_) => "i8",
            Value::U8(_) => "u8",
            Value::U32(_) => "u32",
            Value::Record(_) => "record",
            Value::Char(_) => "char",
            Value::Str(_) => "Str",
            Value::StrView(_) => "str",
            Value::MutRef(_) => "mut-ref",
            Value::List(_) => "list",
            Value::Variant(_) => "variant",
            Value::Place(_) => "place",
            Value::Closure(_) => "closure",
            Value::Dyn(_) => "dyn",
            Value::Nil => "nil",
            Value::Object(_) => "object",
            Value::External(_) => "external",
        }
    }

    pub fn as_i32(&self) -> Option<i32> {
        match self {
            Value::I32(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(v) => Some(*v),
            _ => None,
        }
    }

    /// PLAN-964: take an owned Str handle out of a `Value::Str` (the
    /// object-cell key path — the caller has already checked the kind).
    pub fn expect_owned_str(self) -> StrHandle {
        match self {
            Value::Str(h) => h,
            other => panic!("expect_owned_str on {}", other.type_name()),
        }
    }

    /// Deterministic deep data-size estimate (bytes) used by the live
    /// slot-data budget: every value cell counts `size_of::<Value>()`;
    /// record levels add their `Vec` header; owned Str buffers count their
    /// byte payload (PLAN-821 §8: 槽+聚合+buffer 合计). Shared `Rc`s are
    /// counted PER REFERENCE — conservative over-counting, never
    /// under-counting (contract-decision §6). `visited` counts every
    /// traversed record node AND field (the frozen "deep_size 按字段计"
    /// fuel rule) — scalar-only programs never enter the record branch and
    /// keep their exact historic step counts.
    /// F822-R12-01: EXPLICIT worklist over OWNED shallow snapshots (Value
    /// clones are Rc/handle bumps for every supported kind) — the frozen
    /// domain admits arbitrarily deep acyclic Variant/Record nesting with
    /// no language depth cap, so the metering walk must not ride the host
    /// stack (same explicit-traversal invariant as cleanup/order-key
    /// discovery). The increment scheme mirrors the historical recursive
    /// one exactly — one node visit per Record/Str/List/Variant item and
    /// one edge visit per pushed field/element/payload — so `visited` and
    /// byte totals are bit-identical to the recursive walk and every
    /// pinned step count is preserved. The dropped snapshots never reach
    /// the last reference (the source still holds each), so no free event
    /// can fire here.
    pub fn deep_size(&self, visited: &mut u64) -> usize {
        self.deep_size_capped(visited, usize::MAX)
            .expect("a saturating byte count fits usize")
    }

    pub(crate) fn deep_size_capped(&self, visited: &mut u64, limit: usize) -> Option<usize> {
        let cell_bytes = std::mem::size_of::<Value>();
        let mut total = 0usize;
        let mut stack: Vec<Value> = vec![self.clone()];
        while let Some(x) = stack.pop() {
            let mut b = std::mem::size_of::<Value>();
            match &x {
                Value::Record(r) => {
                    *visited += 1;
                    b += std::mem::size_of::<Vec<Value>>(); // Vec header (len-based)
                    for f in r.fields.iter() {
                        *visited += 1; // the field edge
                        stack.push(f.clone());
                    }
                }
                Value::Str(s) => {
                    *visited += 1;
                    b += s.bytes().len();
                }
                // PLAN-822: every element is counted individually (the frozen
                // per-element fuel rule — a list never hides its data volume
                // behind one cheap instruction).
                Value::List(l) => {
                    *visited += 1;
                    b += std::mem::size_of::<Vec<Value>>();
                    let buf = l.rc.borrow();
                    for e in buf.elems.iter() {
                        *visited += 1; // the element edge
                        stack.push(e.clone());
                    }
                }
                Value::Variant(v) => {
                    *visited += 1;
                    if let Some(p) = v.payload.as_ref() {
                        *visited += 1; // the payload edge
                        stack.push(p.as_ref().clone());
                    }
                }
                // PLAN-824: a Dyn slot's data volume is its inner value's
                // PLUS the carried type-descriptor tree (F-824-R1-03: a
                // resolved descriptor is real slot-resident data — the
                // shared value-data line counts it, megabytes cannot hide
                // behind "bookkeeping").
                Value::Dyn(d) => {
                    *visited += 1;
                    b += dyn_type_bytes(d.ty(), visited);
                    stack.push(d.as_value().clone());
                }
                // PLAN-964: an object cell counts its entries (key bytes +
                // value cells + Vec header) — the shared buffer is charged
                // PER REFERENCE (conservative over-count, same rule as
                // every other shared form).
                Value::Object(o) => {
                    *visited += 1;
                    b += std::mem::size_of::<Vec<Value>>();
                    let cell = o.borrow();
                    for (k, v) in cell.entries.iter() {
                        *visited += 1; // the entry edge
                        b += k.text_bytes().map_or(0, <[u8]>::len);
                        stack.push(v.clone());
                    }
                }
                // PLAN-964: an external cell charges the reference's fixed
                // envelope (the provider payload is out of the AV ledger).
                Value::External(_) => {
                    *visited += 1;
                    b += std::mem::size_of::<u64>();
                }
                _ => {}
            }
            total = total.saturating_add(b);
            if total.saturating_add(stack.len().saturating_mul(cell_bytes)) > limit {
                return None;
            }
        }
        Some(total)
    }
}

/// Structural byte estimate of one `DynType` tree: a node cell plus its
/// name payloads per node (same conservative cost model as `deep_size`;
/// explicit worklist — the type depth is bounded at construction, but the
/// walk keeps the module's no-host-stack-recursion discipline).
fn dyn_type_bytes(ty: &crate::dynamic::DynType, visited: &mut u64) -> usize {
    use crate::dynamic::{DynArm, DynField, DynType};
    let mut total = 0usize;
    let mut stack: Vec<&DynType> = vec![ty];
    while let Some(t) = stack.pop() {
        *visited += 1;
        total += std::mem::size_of::<DynType>();
        match t {
            DynType::Record {
                owner,
                name,
                fields,
            } => {
                total += owner.len() + name.len();
                for DynField { name, ty } in fields {
                    *visited += 1;
                    // The embedded DynType cell is counted when visited.
                    total = total.saturating_add(name.len()).saturating_add(
                        std::mem::size_of::<DynField>() - std::mem::size_of::<DynType>(),
                    );
                    stack.push(ty);
                }
            }
            DynType::Variant { owner, name, arms } => {
                total += owner.len() + name.len();
                for DynArm { name, payload } in arms {
                    *visited += 1;
                    total = total.saturating_add(name.len()).saturating_add(
                        std::mem::size_of::<DynArm>() - std::mem::size_of::<DynType>(),
                    );
                    if let Some(p) = payload {
                        stack.push(p);
                    } else {
                        // A payload-less arm still occupies its inline option.
                        total = total.saturating_add(std::mem::size_of::<DynType>());
                    }
                }
            }
            DynType::List(elem) => stack.push(elem),
            DynType::Handle { owner, name } => {
                total = total.saturating_add(owner.len()).saturating_add(name.len());
            }
            _ => {}
        }
    }
    total
}

/// Language traps of the scalar contract (i32 arithmetic). These are
/// *runtime* outcomes; a trap on an unexecuted branch must stay latent —
/// it is never folded into a compile-time rejection. PLAN-821 adds the
/// text-domain traps (770/782 runtime-failure semantics as AV traps).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TrapKind {
    /// add/sub/mul signed overflow (trap policy is implicit in the profile).
    IntOverflow,
    /// `x / 0`.
    DivByZero,
    /// `MIN / -1`.
    DivOverflow,
    /// `MIN % -1` (traps per the scalar contract, unlike host `%`).
    RemOverflow,
    /// `char_at` index / `slice` range outside the view (782 ABI −10
    /// mirrored as an AV trap; negative/reversed/`end > len` all here).
    StrIndex,
    /// `char.from_codepoint(n)` with an invalid Unicode scalar
    /// (`text.invalid-scalar`, 770).
    CharInvalid,
    /// A frame/slot-rooted view or mut token used after its root's
    /// generation moved (V-05 defense in depth — verification should
    /// prevent this for admitted programs).
    InvalidHandle,
    /// PLAN-967 F0: a fallible foreign call returned a named negative
    /// status — a checked guest failure. The naming table stays with the
    /// declaration's error model (the manifest is the authority).
    ForeignStatus,
    /// PLAN-824: `DYN_TAKE` of a dynamic value whose runtime type differs
    /// from the instruction's expected type — a RUNTIME CHECKED failure
    /// (not bad input): the source Dyn stays intact in its slot, nothing
    /// is dropped or half-moved.
    DynTypeMismatch,
    /// PLAN-822: list index outside `[0, len)` (or insert outside
    /// `[0, len]`); negative indices land here too. Checked BEFORE any
    /// buffer access.
    ListIndex,
    /// PLAN-822: a place/token minted at an older list epoch used after a
    /// structural change (realloc / element shift) bumped the epoch.
    StalePlace,
    /// PLAN-822: variant payload projected from the wrong arm or from a
    /// payload-moved arm at runtime (defense in depth — static guard
    /// analysis should prevent this for admitted programs).
    VariantBranch,
    /// PLAN-961: shift amount negative (signed) or >= the value's bit
    /// width — checked BEFORE any shift executes on every end.
    ShiftOutOfRange,
    /// PLAN-961: float->int conversion with NaN, ±Inf, or a truncated
    /// value outside the destination range (checked, never host-UB).
    FloatToInt,
    /// PLAN-961: f64->f32 conversion of a finite value whose rounded
    /// result exceeds the f32 range (never silently ±Inf).
    FloatOverflow,
    /// PLAN-964: OBJECT_GET of a missing key — the frozen "缺字段按拒绝
    /// 合同" arm (never a silent nil, never an exception state).
    ObjectMissing,
    /// PLAN-964: OBJECT_SET inserting a value that reaches the SAME cell
    /// (self/cyclic insertion) — the deterministic cycle strategy: cycles
    /// never form, no GC, the last-owner release always fires.
    ObjectCycle,
    /// PLAN-964: OBJECT_NEW with a duplicate key (defense in depth; the
    /// source front rejects duplicates first).
    ObjectDuplicate,
    /// A module store has been moved out and has not been assigned again.
    GlobalMoved,
}

impl TrapKind {
    pub fn code(&self) -> &'static str {
        match self {
            TrapKind::IntOverflow => "av.trap.int-overflow",
            TrapKind::DivByZero => "av.trap.div-by-zero",
            TrapKind::DivOverflow => "av.trap.div-overflow",
            TrapKind::RemOverflow => "av.trap.rem-overflow",
            TrapKind::StrIndex => "av.trap.str-index",
            TrapKind::CharInvalid => "av.trap.char-invalid",
            TrapKind::InvalidHandle => "av.trap.invalid-handle",
            TrapKind::ForeignStatus => "av.trap.foreign-status",
            TrapKind::DynTypeMismatch => "av.trap.dyn-type",
            TrapKind::ListIndex => "av.trap.list-index",
            TrapKind::StalePlace => "av.trap.stale-place",
            TrapKind::VariantBranch => "av.trap.variant-branch",
            TrapKind::ShiftOutOfRange => "av.trap.shift-out-of-range",
            TrapKind::FloatToInt => "av.trap.float-to-int",
            TrapKind::FloatOverflow => "av.trap.float-overflow",
            TrapKind::ObjectMissing => "av.dyn.object-missing",
            TrapKind::ObjectCycle => "av.dyn.object-cycle",
            TrapKind::ObjectDuplicate => "av.dyn.object-duplicate",
            TrapKind::GlobalMoved => "av.trap.global-moved",
        }
    }
}

/// Resource-limit classification (distinct from language traps and from
/// infrastructure failures). Host stack overflows and process kills are
/// never valid members of this taxonomy.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ResourceKind {
    /// PLAN-863: bounded console bytes, never truncated success.
    ConsoleOutput,
    InputTooLarge,
    CodecPage,
    TableEntries,
    VerifySteps,
    VerifyWall,
    InstrSteps,
    Frames,
    SlotBytes,
    ExecutionWall,
    TraceBytes,
    /// Composite analysis allocations (init-dataflow bitsets etc.).
    VerifyMemory,
    /// Decoded module structural heap estimate.
    DecodeMemory,
    /// PLAN-822: single-list element count over `MAX_LIST_ELEMS`.
    ListElems,
    /// PLAN-824: a Dyn type operand's DAG→tree expansion exceeded the
    /// frozen dyn node ceiling (`av.resource.dyn-nodes` — the same stop
    /// family as the value-tree node budgets in `dynamic`/`portable`).
    DynTypeNodes,
    /// PLAN-919: the bounded lifecycle observation log reached its cap —
    /// a named refusal, never a silently truncated event stream.
    LifecycleEvents,
}

impl ResourceKind {
    pub fn code(&self) -> &'static str {
        match self {
            ResourceKind::ConsoleOutput => "resource.console-output",
            ResourceKind::InputTooLarge => "av.resource.input-size",
            ResourceKind::CodecPage => "av.resource.codec-page",
            ResourceKind::TableEntries => "av.resource.table-entries",
            ResourceKind::VerifySteps => "av.resource.verify-steps",
            ResourceKind::VerifyWall => "av.resource.verify-wall",
            ResourceKind::InstrSteps => "av.resource.instr-steps",
            ResourceKind::Frames => "av.resource.frames",
            ResourceKind::SlotBytes => "av.resource.slot-bytes",
            ResourceKind::ExecutionWall => "av.resource.execution-wall",
            ResourceKind::TraceBytes => "av.resource.trace-bytes",
            ResourceKind::VerifyMemory => "av.resource.verify-memory",
            ResourceKind::DecodeMemory => "av.resource.decode-memory",
            ResourceKind::ListElems => "av.resource.list-elems",
            ResourceKind::DynTypeNodes => "av.resource.dyn-nodes",
            ResourceKind::LifecycleEvents => "av.resource.lifecycle-events",
        }
    }
}

/// Outcome taxonomy of one AV execution (success value / language trap /
/// resource / cancellation / infra are distinct states; unsupported and the
/// two admission rejections happen before execution starts).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExecOutcome {
    Success {
        value: Value,
        steps: u64,
    },
    Trap {
        kind: TrapKind,
        span: Option<SpanInfo>,
    },
    Resource {
        kind: ResourceKind,
        message: String,
    },
    Cancelled,
    /// Language-level uncaught error (`fail(msg)` / uncaught `.?` / `rethrow`),
    /// distinct from low-level runtime `Trap` / `Resource` / `Cancelled` / `Infra`.
    Error {
        message: String,
        span: Option<SpanInfo>,
    },
    /// Executor-internal failure (budget bookkeeping etc.) — never used to
    /// absorb a language trap or a resource classification.
    Infra(String),
    /// PLAN-973: the guest requested its own termination via the
    /// `proc_exit` platform op (Process.exit parity). A NORMAL terminal
    /// state carrying the requested exit code — never kills the AV host;
    /// native lowers to `ExitProcess`/`exit_group`.
    Exit {
        code: i32,
    },
}

/// Source-mapping record attached to traps and diagnostics: the owning
/// function plus a byte span into that function's source snapshot.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SpanInfo {
    pub func: u32,
    pub start: u32,
    pub end: u32,
}

/// Classification and original operation site of a handled language error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LanguageErrorOrigin {
    pub kind: LanguageErrorKind,
    pub span: Option<SpanInfo>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LanguageErrorKind {
    Explicit,
    ListIndex,
    Http,
    Python(u8),
}

impl fmt::Display for SpanInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "func#{}:{}..{}", self.func, self.start, self.end)
    }
}

/// FNV-1a 64-bit — the content-fingerprint primitive used by the codec
/// trailer, envelopes and unit keys. A change detector, not cryptography.
pub fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// FNV-1a 64-bit over several parts (domain-separated by hashing lengths).
pub fn fnv1a64_parts(parts: &[&[u8]]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for p in parts {
        h ^= p.len() as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
        for b in *p {
            h ^= *b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    h
}

// PLAN-863: an independent wire/profile family; AVAD and AVAU remain frozen.
pub const MIR_HOST_CONSOLE_SCHEMA: &str = "auto.mir.av-host-console/1";
pub const ABC_HOST_CONSOLE_SCHEMA: &str = "auto.abc.av-host-console/1";
pub const AV_HOST_CONSOLE_PROFILE: &str = "av.host-console/1";
pub const HOST_CONSOLE_PRODUCER_ID: &str = "plan863/av-host-console";
pub const ABC_HOST_CONSOLE_MAGIC: [u8; 4] = *b"AVHC";
pub const ABC_HOST_CONSOLE_VERSION: u16 = 1;
pub const ABC_PROFILE_HOST_CONSOLE: u16 = 8;
pub const MIR_HOST_CONSOLE_SEMANTICS: MirSemanticsVersion = MirSemanticsVersion(1);
pub const ABC_HOST_CONSOLE_SEMANTICS: AbcSemanticsVersion = AbcSemanticsVersion(1);
pub const AV_HOST_CONSOLE_SEMANTICS: AvSemanticsVersion = AvSemanticsVersion(1);
