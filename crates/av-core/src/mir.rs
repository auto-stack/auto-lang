//! Typed MIR data model for the `av.core-i32/1` profile (PLAN-798 §5.2).
//!
//! Shape: explicit basic blocks with a UNIQUE terminator each, typed mutable
//! local/temp slots (deliberately NOT SSA), sequential instructions, and a
//! per-function source map. Module-level tables carry types, constants and
//! logical imports (test trace intrinsics).
//!
//! Trust model: [`MirModule`] is UNCHECKED. The only constructor of
//! [`crate::mir_verify::CheckedMir`] is `verify_mir`; mutating checked
//! content is not possible through the public API (the inner module is
//! private), so any rewrite invalidates the credential by construction.
//!
//! Block/slot ids are positional identities within one function — they are
//! not stable cross-revision ids. Persistence goes through the ABC wire
//! codec plus the probe's unit/manifest envelope, never an enum dump.

use crate::contract::{SpanInfo, AV_PROFILE};

/// Index into a module/unit type table.
pub type TypeIdx = u32;
/// Index into a module/unit const table.
pub const NO_CONST: u32 = u32::MAX;
/// Index into a module/unit function table.
pub type FuncIdx = u32;
/// Index into a module/unit import table.
pub type ImportIdx = u32;
/// Slot id within one function.
pub type SlotId = u32;
/// Block id within one function.
pub type BlockId = u32;

/// Logical owner scope of a module or function unit: schema + logical module
/// name. Absolute filesystem paths never enter this identity (PLAN-798
/// §5.3); content-identical units from different projects share cache keys.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct OwnerScope {
    pub schema: String,
    pub module: String,
}

/// A MIR type. The core-i32 profile has exactly two value types plus
/// function signatures for call admission; the data profile (PLAN-820)
/// adds the wide scalars and nominal pure-value records; the owned profile
/// (PLAN-821) adds `char`, owned `Str`, the borrowed `StrView` and the
/// `MutRef` write token.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum MirType {
    I32,
    Bool,
    Fn(FnSig),
    I64,
    U64,
    F32,
    F64,
    /// PLAN-961 numeric surface: the narrow signed/unsigned integers.
    /// `byte`/`uint` are source-level aliases of `U8`/`U32`; `int` stays
    /// the adjudicated `I32` (never Rust's default width).
    I8,
    U8,
    U32,
    /// Nominal record type (PLAN-820): identity is (owner_module, name,
    /// full field list with declaration order and per-field type indices).
    /// Two records of equal width but different owner/name never compare
    /// equal — `MirType`'s derived `PartialEq` IS the frozen type-equivalence
    /// rule applied at every consumption point. In the owned profile a
    /// record whose transitive field closure reaches a RESOURCE LEAF (owned
    /// `Str`, List buffer, Variant payload or closure environment — PLAN-1035
    /// F34) is a RESOURCE record (derived, never input-claimed); copyability
    /// follows the same derivation (Design44 §4.2).
    Record(RecordTypeRef),
    /// Read-only borrow of a record value (PLAN-821 R1-F08, 782 ABI-D
    /// `*const` borrowed record params): the frozen language surface's
    /// plain `p Note` parameter mode. Identity mirrors the record's
    /// nominal identity; NOT owned (no kill at the call, the callee
    /// reads fields as externally-rooted views, writes are rejected).
    RecordView(RecordTypeRef),
    /// Unicode scalar (PLAN-774/821): domain-checked, Copy, never int.
    Char,
    /// Owned UTF-8 buffer (PLAN-774/821): single owner, real allocation.
    Str,
    /// Borrowed read-only view (PLAN-774/821): a value of places/temporaries
    /// and borrow returns; NEVER a record field (`mir.field-borrow`).
    StrView,
    /// Exclusive write-borrow token (PLAN-821 §5.1.3).
    MutRef,
    /// Owned typed list (PLAN-822, `av.collections/1`): `elem` is the
    /// element type index. Identity is the element type alone (lists are
    /// structural, not nominal). The admissible element closure is frozen
    /// by the collections contract-decision §2 (borrowed views, `Fn`, and
    /// List-of-List are rejected at verification).
    List(ListTypeRef),
    /// Fixed-length array (PLAN-1355, Design 82, wire tag 25): `len` is
    /// the fixed element count and `elem` the element type index. Identity
    /// is `(len, elem)` — `[2]int` and `[3]int` are different types, and
    /// no array equals any list. The VALUE is the list's buffer with
    /// capacity == len: it is minted only by ARRAY_NEW and no verified
    /// instruction changes its length.
    Array(ArrayTypeRef),
    /// Nominal variant (PLAN-822): Option/Result/finite enums all lower to
    /// this one shape. `arms` in declaration order carry optional payload
    /// type indices; the arm INDEX is the runtime discriminant.
    Variant(VariantTypeRef),
    /// Index Place/token (PLAN-822 §5.1.3, wire tag 15): a retained
    /// element reference type PARAMETERIZED by its referent list
    /// (F822-R3-01: the element type is bound at typing — LIST_PLACE
    /// mints only over a matching list, PLACE_GET/SET type against the
    /// bound element). The runtime additionally re-validates buffer
    /// identity, structural epoch and element generation at every use —
    /// a stale place traps before any access.
    Place(ListTypeRef),
    /// Owned closure type (PLAN-823, `av.closures/1`): identity is the
    /// callee SIGNATURE (structural, like `Fn`) — but a `Closure` slot is a
    /// DISTINCT type from `Fn`: an old `Fn`-typed slot never accepts an
    /// arbitrary closure (§5.1.1), and only `CALL_CLOSURE` consumes a
    /// `Closure` slot. The captured env layout is bound per callee (the
    /// unique CREATE_CLOSURE site, contract-decision r2 §5).
    Closure(FnSig),
    /// Unit (PLAN-862, wire tag 18 in the entry-unit family only): a
    /// ZERO-WIDTH result type. Legal only as the entry function's result
    /// and as the operand slot of that function's Return — the verifier
    /// owns both rules. Never a parameter, local, place or operator
    /// operand, and never comparable with I32.
    Unit,
    /// The type-erased dynamic type (PLAN-824, wire tag 16): a slot of
    /// this type holds a `Value::Dyn` — a checked DynValue share whose
    /// runtime type is the erased source type. Only the dynamic profile
    /// admits this type; DYN_PACK mints it, DYN_IS/DYN_TAKE consume it.
    Dyn,
    /// PLAN-964 (L-21): the null value type — a zero-width slot holding
    /// `Value::Nil`, distinct from `Unit` (Unit is the no-value RESULT).
    /// No operator consumes it except source-level constant-folded Nil
    /// equality; never a parameter/record field in the M2-A slice.
    Nil,
    /// PLAN-964 (L-16/L-20): a shared mutable string-keyed object cell
    /// (`Value::Object`). `elem` is the entry value type index (homogeneous;
    /// the source resolve freezes it). OBJECT_NEW mints it;
    /// OBJECT_GET/OBJECT_SET consume it. Entries may be nil (`elem=Nil`).
    Object {
        elem: TypeIdx,
    },
    /// PLAN-1307 (`FFI-2B`): nominal opaque foreign handle (`extern type`).
    ExternHandle(ExternHandleRef),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FnSig {
    pub params: Vec<TypeIdx>,
    pub result: TypeIdx,
}

/// One field of a nominal record type, in declaration order.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MirFieldDef {
    pub name: String,
    pub ty: TypeIdx,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RecordTypeRef {
    pub owner_module: String,
    pub name: String,
    pub fields: Vec<MirFieldDef>,
}

/// PLAN-1307 (`FFI-2B`): nominal opaque foreign handle identity (`extern type`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ExternHandleRef {
    pub owner_module: String,
    pub name: String,
}

/// PLAN-822: element type reference of a `List<T>` type.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ListTypeRef {
    pub elem: TypeIdx,
}

/// PLAN-1355: `(len, elem)` of a `MirType::Array`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ArrayTypeRef {
    pub len: u32,
    pub elem: TypeIdx,
}

/// PLAN-822: one arm of a nominal variant type, in declaration order.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct VariantArm {
    pub name: String,
    pub payload: Option<TypeIdx>,
}

/// PLAN-822: nominal variant type identity (owner_module, name, arms).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct VariantTypeRef {
    pub owner_module: String,
    pub name: String,
    pub arms: Vec<VariantArm>,
}

/// Module constants. Bool constants are `true`/`false` only. The wide
/// scalars store their EXACT BIT PATTERN (`to_bits`) — NaN payloads and
/// signed zeros survive const/copy/call/return round trips; the profile
/// has no float arithmetic that could canonicalize them. The owned profile
/// (PLAN-821) adds `char` (one Unicode scalar) and `Str` (UTF-8 bytes);
/// the SAME Str const serves an owned `Str` slot (materializes a fresh
/// allocation) and a `StrView` slot (materializes an immortal static view
/// over the const bytes — PLAN-770's static borrowing source).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum MirConst {
    I32(i32),
    Bool(bool),
    I64(i64),
    U64(u64),
    /// PLAN-961: narrow integers (same exact-value discipline as I64/U64).
    I8(i8),
    U8(u8),
    U32(u32),
    /// f32 payload as raw bits.
    F32Bits(u32),
    /// f64 payload as raw bits.
    F64Bits(u64),
    /// One Unicode scalar (domain-checked: no surrogates, ≤ 0x10FFFF).
    Char(char),
    /// UTF-8 bytes of a string literal (invariant: valid UTF-8).
    Str(Box<[u8]>),
    /// PLAN-964 (L-21): the nil value — zero-width, distinct from `Unit`
    /// (a Const of this kind materializes `Value::Nil`; the MIR verifier
    /// admits it only into a Nil-typed slot).
    Nil,
}

/// Effect classification of an import (mirrors the HIR intrinsic effect).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Effect {
    Observable,
    Pure,
}

/// A logical import: test trace intrinsics in v1. The symbol is the HIR
/// intrinsic symbol (`hir.test.mark_a`), never a host function pointer.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MirImport {
    pub symbol: String,
    pub effect: Effect,
    pub sig: TypeIdx,
    /// r8 env contract: the declared env layout when this import binds a
    /// closure body (`None` for ordinary function imports); link-time
    /// equivalence checks against the target unit's `MirFunction::env`.
    pub env: Option<Vec<TypeIdx>>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SlotKind {
    /// Parameter slot — initialized on frame entry.
    Param,
    /// Named local (`let`/`var`) — initialized by instructions.
    Local,
    /// Compiler temp — initialized by instructions.
    Temp,
}

#[derive(Clone, Debug)]
pub struct MirSlot {
    pub kind: SlotKind,
    pub ty: TypeIdx,
    pub name: Option<String>,
}

/// Binary operations. Arithmetic traps on overflow/div-by-zero/MIN%-1 per
/// the scalar contract; the trap policy is implicit in the profile (frozen
/// by T-01), so it is not carried per instruction.
///
/// PLAN-961 numeric surface: the frozen `*I32` variants (wire subcodes
/// 1..=11) stay untouched so existing artifacts and golden outputs are
/// byte-stable; every OTHER numeric type rides the structural
/// [`BinOp::Num`] form (wire subcode 12). `Num` with `ty == I32` is the
/// ONLY encoding for i32 bit/shift ops (the legacy subcodes never carried
/// them); i32 arithmetic/comparisons keep using the legacy subcodes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BinOp {
    AddI32,
    SubI32,
    MulI32,
    DivI32,
    RemI32,
    LtI32,
    LeI32,
    GtI32,
    GeI32,
    EqI32,
    NeI32,
    /// PLAN-961: typed numeric operation — semantics (checked arithmetic,
    /// IEEE floats, shift bounds, fmod rem) keyed by `(op, ty)` per the
    /// frozen numeric contract (PLAN-961 T-01 §2).
    Num {
        op: NumOp,
        ty: NumTy,
    },
}

/// The op vocabulary of [`BinOp::Num`]. Bit ops and shifts are int-only;
/// float rem is fmod (Rust `%`); comparisons are IEEE for floats.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NumOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    And,
    Or,
    Xor,
    Shl,
    Shr,
    Lt,
    Le,
    Gt,
    Ge,
    Eq,
    Ne,
}

/// The numeric type axis of [`BinOp::Num`]: both operands AND the result
/// (for non-comparison ops) must have exactly this scalar shape — mixed
/// widths require an explicit `Conv` (no implicit promotion, PLAN-961
/// T-01 §2 same-type discipline).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NumTy {
    I8,
    I32,
    U8,
    U32,
    I64,
    U64,
    F32,
    F64,
}

impl NumTy {
    /// Whether this is a float type (IEEE semantics; no bit/shift ops).
    pub fn is_float(self) -> bool {
        matches!(self, NumTy::F32 | NumTy::F64)
    }

    /// The verification shape of this numeric axis (inverse of
    /// `ScalarShape::num_ty` for the numeric members).
    pub fn shape_of(self) -> ScalarShape {
        match self {
            NumTy::I8 => ScalarShape::I8,
            NumTy::I32 => ScalarShape::I32,
            NumTy::U8 => ScalarShape::U8,
            NumTy::U32 => ScalarShape::U32,
            NumTy::I64 => ScalarShape::I64,
            NumTy::U64 => ScalarShape::U64,
            NumTy::F32 => ScalarShape::F32,
            NumTy::F64 => ScalarShape::F64,
        }
    }
}

impl BinOp {
    pub fn result_is_bool(&self) -> bool {
        match self {
            BinOp::LtI32
            | BinOp::LeI32
            | BinOp::GtI32
            | BinOp::GeI32
            | BinOp::EqI32
            | BinOp::NeI32 => true,
            BinOp::Num { op, .. } => {
                matches!(
                    op,
                    NumOp::Lt | NumOp::Le | NumOp::Gt | NumOp::Ge | NumOp::Eq | NumOp::Ne
                )
            }
            BinOp::AddI32 | BinOp::SubI32 | BinOp::MulI32 | BinOp::DivI32 | BinOp::RemI32 => false,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UnOp {
    NegI32,
    NotBool,
    /// PLAN-961: checked negation for the non-i32 signed integers and the
    /// float sign-flip (0.0 -> -0.0, NaN sign bit flips). `ty` admits only
    /// I8/I64/F32/F64 — unsigned negation is typed away before lowering
    /// and i32 keeps the frozen `NegI32` subcode.
    NegT {
        ty: NumTy,
    },
}

/// Test trace events (PLAN-798 §5.1): observation only, no I/O capability.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TraceEvent {
    MarkA,
    MarkB,
}

#[derive(Clone, Debug)]
pub enum CalleeRef {
    Func(FuncIdx),
    Import(ImportIdx),
}

/// PLAN-960: a module-level global cell (`const` or `var` store). Storage is
/// program-scoped — one cell per linked program generation, initialized by
/// the module init functions in `MirModule::init` order; never persisted.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MirGlobal {
    pub name: String,
    pub ty: TypeIdx,
    pub mutable: bool,
}

#[derive(Clone, Debug)]
pub enum MirInstr {
    /// PLAN-938: a typed external call, never a guest import or console HostCall.
    /// Only the native consumer admits execution with current host authority.
    ForeignCall {
        // Keep foreign metadata out of every scalar instruction's inline
        // footprint. Its heap allocation is charged explicitly below.
        declaration: Box<ace_foreign_contract::manual::SourceDecl>,
        dst: SlotId,
        args: Vec<SlotId>,
        /// PLAN-939 S06: the named callback targets, one per Callback lane
        /// param (lane position within `declaration.params()`, target fn
        /// NAME — the backend emits a static trampoline calling the fn's
        /// own unit symbol; a callback lane contributes NO `args` slot).
        callbacks: Vec<(u16, String)>,
    },
    /// PLAN-968: the scheduler operations (deterministic cooperative task
    /// actor surface; handles/futures are opaque i32 ids at this level).
    ///
    /// Spawn a task chain running `callee` (the synthesized driver fn)
    /// with `args` (spawn initializers); `capacity` is the mailbox bound.
    SchedSpawn {
        callee: u32,
        capacity: u32,
        args: Vec<u32>,
        dst: u32,
        singleton: bool,
    },
    /// Deliver one message to a task mailbox (parks the sender on a full
    /// mailbox — bounded backpressure).
    SchedSend {
        handle: u32,
        msg: u32,
    },
    /// Deliver one message and create a reply port (the future id).
    SchedAsk {
        handle: u32,
        msg: u32,
        dst: u32,
    },
    /// Publish the reply for the current message's ask port.
    SchedReply {
        value: u32,
    },
    /// Request an orderly stop of a task (stop hook, then close).
    SchedStop {
        handle: u32,
    },
    /// Park the chain until the virtual clock advances `ms` milliseconds.
    SchedSleep {
        ms: u32,
    },
    /// Park the chain until the ask future is published; `dst` receives
    /// the reply value.
    SchedAwait {
        future: u32,
        dst: u32,
    },
    /// Fire-and-forget spawn of a plain function chain.
    SchedFuture {
        closure: u32,
        dst: u32,
    },
    SchedDetach {
        future: u32,
    },
    SchedGo {
        callee: u32,
        args: Vec<u32>,
    },
    /// Receive the next message of the current task (parks on an empty
    /// mailbox); `dst` receives the message value.
    SchedRecv {
        dst: u32,
    },
    /// The reply port of the most recently received message (0 = send mode).
    SchedPort {
        dst: u32,
    },
    /// Whether the current task received its stop signal.
    SchedStopping {
        dst: u32,
    },
    /// PLAN-863: a host-table reference, separate from guest Call/Import.
    HostCall {
        host: u32,
        arg: SlotId,
    },
    /// PLAN-1039: multi-arg checked platform I/O & OS memory host call returning an i32 handle/status.
    PlatformCall {
        dst: SlotId,
        host: u32,
        args: Vec<SlotId>,
    },
    /// PLAN-108（T-03b M1）：组件面 UI 异步 HTTP 效应调用
    /// （`http.client/1`；host=host_imports 索引，(Str[,Str])->StrOwned）。
    /// M1=准入+具名 fail-closed（无 provider 时执行器 named Infra）；
    /// M2 由 UI 桥注册 provider（worker 线程派发，桥级异步）。
    HttpCall {
        dst: SlotId,
        host: u32,
        args: Vec<SlotId>,
    },
    /// PLAN-960: read a module global cell into `dst`.
    GlobalGet {
        dst: SlotId,
        global: u32,
    },
    /// Transfer the value from a mutable global and leave its cell empty.
    GlobalTake {
        dst: SlotId,
        global: u32,
    },
    /// PLAN-960: write `src` into a module global cell (the source-level
    /// write yields i32 0 into `dst`).
    GlobalSet {
        dst: SlotId,
        global: u32,
        src: SlotId,
    },
    Const {
        dst: SlotId,
        value: u32,
    },
    Copy {
        dst: SlotId,
        src: SlotId,
    },
    Bin {
        op: BinOp,
        dst: SlotId,
        lhs: SlotId,
        rhs: SlotId,
    },
    Un {
        op: UnOp,
        dst: SlotId,
        operand: SlotId,
    },
    /// PLAN-961: explicit numeric conversion (`as`/`.as(T)`/`.to(T)`).
    /// Source and destination types come from the slot types; the frozen
    /// conversion matrix (sign/zero extension, checked narrowing, checked
    /// float->int, round-to-nearest int->float and f64->f32) is enforced
    /// by `mir_verify` and executed identically on every end.
    Conv {
        dst: SlotId,
        src: SlotId,
    },
    Call {
        callee: CalleeRef,
        dst: SlotId,
        args: Vec<SlotId>,
    },
    Trace {
        event: TraceEvent,
    },
    /// Field-path read (data profile): copies the addressed field value out
    /// of `base` (an rvalue copy — the record itself is untouched). Each
    /// path segment is a declaration-order field index within the record
    /// type of the preceding segment; `verify_mir` checks every segment
    /// against its actual owner and the destination slot against the final
    /// field's type.
    FieldGet {
        dst: SlotId,
        base: SlotId,
        path: Vec<u16>,
    },
    /// Field-path write (data profile): rewrites the addressed field of the
    /// ROOT slot's record value. Pure values are immutable, so the write is
    /// a structural rebuild along the path into a fresh value that is
    /// written back to the root slot. `value` is an already-materialized
    /// slot — the RHS-first materialization of the overlap invariant.
    FieldSet {
        root: SlotId,
        path: Vec<u16>,
        value: SlotId,
    },
    /// Record construction (data profile): builds a fresh record value of
    /// type `record_ty` from `operands` given in DECLARATION-field order.
    /// The adapter/fixture has already evaluated the operands in SOURCE
    /// order; this instruction consumes the mapped slots.
    Aggregate {
        dst: SlotId,
        record_ty: TypeIdx,
        operands: Vec<SlotId>,
    },
    // -- PLAN-821 owned surface (av.owned/1; contract-decision §4) -------
    /// Explicit deep clone (782 `r.clone()` / 770 `s.clone()`): fresh
    /// independent buffers per owned field, scalars by value; empty Str
    /// allocates nothing. `dst` receives the new owner; `src` is unchanged.
    Clone {
        dst: SlotId,
        src: SlotId,
    },
    /// Whole-root ownership transfer (782 `x.move`): `src` must be an
    /// owned value (Str / resource record) that is initialized, not
    /// already moved and free of live borrows; the commit kills `src`
    /// (move-kill). Copyable sources are rejected (`mir.ownership-required`).
    Move {
        dst: SlotId,
        src: SlotId,
    },
    /// Read-only borrow of an owned Str slot (770 `s.to(str)`): `dst`
    /// receives a `StrView` rooted at `src`'s slot. Views have no drop
    /// right; conflicts on the root are conservative (root granularity).
    View {
        dst: SlotId,
        src: SlotId,
    },
    /// Exclusive write-borrow token over a Str/resource-record root slot.
    /// Root-conservative exclusivity: no other token and no root
    /// move/replace while live.
    MutRef {
        dst: SlotId,
        src: SlotId,
    },
    /// End a VIEW or MUTREF token (kind from the token slot's type).
    /// Released roots accept conflicting access again.
    BorrowEnd {
        token: SlotId,
    },
    /// Explicit drop: an initialized owned value cleans up exactly once
    /// (reverse-creation order for its buffers) and the slot becomes
    /// Dropped. Dropping an uninitialized/moved/dropped slot is
    /// `mir.drop-uninit`.
    Drop {
        slot: SlotId,
    },
    /// `s.len()` — Unicode-scalar count of a view (result i32).
    StrLen {
        dst: SlotId,
        view: SlotId,
    },
    /// `s.len_bytes()` — UTF-8 byte length of a view (result i32).
    StrLenBytes {
        dst: SlotId,
        view: SlotId,
    },
    /// `s.char_at(i)` — scalar-indexed access (result char); out of range
    /// traps `av.trap.str-index` at runtime.
    /// Find a substring starting at a scalar index, returning -1 on miss.
    StrFind {
        dst: SlotId,
        text: SlotId,
        pattern: SlotId,
        start: SlotId,
    },
    /// Copy the text after trimming space, tab, LF and CR at its ends.
    StrTrim {
        dst: SlotId,
        view: SlotId,
    },
    /// Unicode uppercase of a borrowed view, materialized as owned text.
    StrUpper {
        dst: SlotId,
        view: SlotId,
    },
    /// Unicode lowercase of a borrowed view, materialized as owned text.
    StrLower {
        dst: SlotId,
        view: SlotId,
    },
    StrCharAt {
        dst: SlotId,
        view: SlotId,
        index: SlotId,
    },
    /// `s.slice(start, end)` — borrowed `[start, end)` scalar subslice of a
    /// view (result StrView sharing the source). Invalid ranges trap.
    StrSlice {
        dst: SlotId,
        view: SlotId,
        start: SlotId,
        end: SlotId,
    },
    /// `a + b` on text — concatenation into a fresh OWNED buffer.
    StrConcat {
        dst: SlotId,
        lhs: SlotId,
        rhs: SlotId,
    },
    /// `s.to(Str)` — owned copy of the viewed range (fresh allocation).
    StrToOwned {
        dst: SlotId,
        view: SlotId,
    },
    /// `c.to(Str)` — char materialized as a fresh OWNED 1-scalar Str
    /// buffer (PLAN-975 B1, the decode/parse substring-materialization
    /// core decision). A `Value::Char` operand always encodes; invalid
    /// scalars were rejected where the char was built.
    StrFromChar {
        dst: SlotId,
        ch: SlotId,
    },
    /// View equality/inequality (782 eq/ne): byte-wise comparison of the
    /// two views' ranges (result Bool).
    StrCmp {
        eq: bool,
        dst: SlotId,
        lhs: SlotId,
        rhs: SlotId,
    },
    /// `c.to_codepoint()` — char to i32 (always succeeds).
    CharToCodepoint {
        dst: SlotId,
        ch: SlotId,
    },
    /// R2-F08' (mut-record write-back machinery): DESTRUCTIVE whole-field
    /// move-out — `dst` receives the addressed field's value (an Rc share
    /// for records); the ROOT slot dies (single-extraction, use-once).
    /// Adapter-internal: lowers 782 `mut` record params' write-back
    /// wrapper. Owned profile only.
    FieldMove {
        dst: SlotId,
        root: SlotId,
        path: Vec<u16>,
    },
    /// `char.from_codepoint(n)` — i32 to char; invalid scalars trap
    /// `av.trap.char-invalid` at runtime (never a verify error, 770).
    CharFromCodepoint {
        dst: SlotId,
        code: SlotId,
    },
    // -- PLAN-822 collections surface (av.collections/1; contract-decision
    // §3; opcodes 0x1D..0x2B) -------------------------------------------
    /// LIST_NEW: an empty list of type `list_ty` with spare capacity `cap`
    /// (checked against `MAX_LIST_ELEMS`; allocation is ledgered).
    ListNew {
        dst: SlotId,
        list_ty: TypeIdx,
        cap: u32,
    },
    /// ARRAY_NEW (PLAN-1355): an array of the ARRAY type `array_ty`,
    /// built from exactly `len` element slots (`len` = the type's length;
    /// a count mismatch is a verification reject). Elements are consumed
    /// in order — an owned element moves in, a Copy element is copied.
    /// This is the only instruction that mints an `Array`-typed slot.
    ArrayNew {
        dst: SlotId,
        array_ty: TypeIdx,
        elems: Vec<SlotId>,
    },
    /// LIST_LEN: element count as i32.
    ListLen {
        dst: SlotId,
        src: SlotId,
    },
    /// LIST_CAP: spare capacity as i32.
    ListCap {
        dst: SlotId,
        src: SlotId,
    },
    /// LIST_GET: copy element `index` out (Copy element types only; owned
    /// elements are read via LIST_REMOVE / LIST_FIELD_GET). Out-of-range
    /// indices trap `av.trap.list-index` BEFORE any buffer access.
    ListGet {
        dst: SlotId,
        base: SlotId,
        index: SlotId,
    },
    /// LIST_PUSH: append `value` (may realloc — epoch bump). Prepare →
    /// capacity/borrow check → commit transfers the source; on failure the
    /// old list and the source slot are unchanged.
    ListPush {
        root: SlotId,
        value: SlotId,
    },
    /// LIST_INSERT: insert `value` at `index ∈ [0, len]`, shifting the tail
    /// (epoch bump; shift is billed per element).
    ListInsert {
        root: SlotId,
        index: SlotId,
        value: SlotId,
    },
    /// LIST_SET: in-place replace of element `index`: the old element is
    /// dropped exactly once and `value` is transferred at commit (LHS
    /// reservation semantics per PLAN-821; index and RHS evaluated once).
    ListSet {
        root: SlotId,
        index: SlotId,
        value: SlotId,
    },
    /// LIST_REMOVE: move element `index` OUT into `dst` (owned transfer),
    /// shifting the tail left (epoch bump). Stale places die with the bump;
    /// recomputed in-range indices read the shifted values.
    ListRemove {
        dst: SlotId,
        root: SlotId,
        index: SlotId,
    },
    /// LIST_FIELD_GET: copy a scalar field of element `index`'s record out
    /// along `path` (declaration-order field indices).
    ListFieldGet {
        dst: SlotId,
        base: SlotId,
        index: SlotId,
        path: Vec<u16>,
    },
    /// LIST_FIELD_VIEW (PLAN-105 W105): NON-destructive borrowed view of an
    /// owned-`Str` field of element `index`'s record along `path` — the
    /// element text read (`xs.get(i).text`, view-loop `text t.text` value
    /// reads) that places cannot serve (places read Copy elements only) and
    /// LIST_REMOVE would mutate. The view borrows the element's text buffer
    /// (`StrViewSrc::Share`); the list buffer identity/epoch guard applies
    /// at the use of the view like every borrowed read. Out-of-range index
    /// traps `av.trap.list-index` BEFORE any access; a non-owned-Str final
    /// field is `mir.field-type` at verification.
    ListFieldView {
        dst: SlotId,
        base: SlotId,
        index: SlotId,
        path: Vec<u16>,
    },
    /// LIST_FIELD_SET: write `value` into a field of element `index`'s
    /// record along `path` (the first-case core: `list[i].inner.text`
    /// replace). RHS is pre-materialized; the old field value is dropped
    /// and the source transferred at commit; the element's generation
    /// bumps (the buffer epoch does NOT).
    ListFieldSet {
        root: SlotId,
        index: SlotId,
        path: Vec<u16>,
        value: SlotId,
    },
    /// VARIANT_PACK: construct arm `disc` of `variant_ty`; a payload arm
    /// requires an initialized source slot (transferred at commit), a
    /// no-payload arm requires `None`.
    VariantPack {
        dst: SlotId,
        variant_ty: TypeIdx,
        disc: u32,
        payload: Option<SlotId>,
    },
    /// VARIANT_DISC: current arm index as i32.
    VariantDisc {
        dst: SlotId,
        src: SlotId,
    },
    /// VARIANT_GUARD: `dst` = Bool (current arm == `disc`). Records the
    /// guard FACT in the verifier's lattice; never traps at runtime.
    VariantGuard {
        dst: SlotId,
        src: SlotId,
        disc: u32,
    },
    /// VARIANT_PROJECT: move the live arm's payload out into `dst` (owned
    /// transfer; the arm enters payload-moved state) — or, for Copy
    /// payloads, read the value leaving the arm intact. Requires a live
    /// guard fact for `disc` on `root`; re-projection of a moved arm is
    /// `mir.variant.payload-moved` (verify) / `av.trap.variant-branch`
    /// (runtime defense).
    VariantProject {
        dst: SlotId,
        root: SlotId,
        disc: u32,
    },
    /// VARIANT_SWITCH: switch `root` to arm `disc`: the pre-materialized
    /// `payload` transfers in at commit, then the previous LIVE arm (if
    /// not payload-moved) is dropped exactly once. All guard facts on the
    /// root die with the switch.
    VariantSwitch {
        root: SlotId,
        disc: u32,
        payload: Option<SlotId>,
    },
    /// LIST_PLACE (PLAN-822 §5.1.3, opcode 0x2C): mint `dst` (a `Place`
    /// slot) as a retained reference to `base[index]`, snapshotting the
    /// buffer id, the STRUCTURAL epoch and the element's per-element
    /// generation at mint time. Out-of-range indices trap
    /// `av.trap.list-index` before any access.
    ListPlace {
        dst: SlotId,
        base: SlotId,
        index: SlotId,
    },
    /// PLACE_GET (opcode 0x2D): read the Copy element value a place
    /// refers to. A place whose buffer id, structural epoch or element
    /// generation no longer matches traps `av.trap.stale-place` BEFORE
    /// any buffer access (structural change after mint, or an in-place
    /// replacement of that element).
    PlaceGet {
        dst: SlotId,
        src: SlotId,
    },
    /// PLACE_SET (opcode 0x2E): replace the element a place refers to
    /// (the same precheck/commit transaction as LIST_SET; the element's
    /// generation bumps at commit, retiring THIS place and any sibling
    /// place minted before the replacement). Stale validation as
    /// PLACE_GET.
    PlaceSet {
        place: SlotId,
        value: SlotId,
    },
    // -- PLAN-823 closure surface (av.closures/1; contract-decision r2 §3) --
    /// CREATE_CLOSURE (opcode 0x32): build the owned closure env from
    /// `captures` in operand order (prepare/commit two-phase — all
    /// fallible clone allocations happen before any source transfer), bind
    /// `callee` + its signature, and publish the `Closure`-typed value to
    /// `dst`. r8 env contract: the callee is a `CalleeRef` (Func in a
    /// whole module, Import in a unit); its DECLARED env layout must equal
    /// the captures' slot types position-by-position; the site-unique
    /// rule stays (whole modules).
    CreateClosure {
        dst: SlotId,
        callee: CalleeRef,
        captures: Vec<CaptureOperand>,
    },
    /// CALL_CLOSURE (opcode 0x33): indirect call through the `Closure`
    /// slot — runtime re-checks the env-store handle (stale handles trap
    /// `av.trap.invalid-handle`), then pushes a fresh frame bound to the
    /// env. `args` must match the closure signature's params.
    CallClosure {
        dst: SlotId,
        closure: SlotId,
        args: Vec<SlotId>,
    },
    /// ENV_GET (opcode 0x34): read ONE field of the CURRENT frame's bound
    /// closure environment (capture-order index). The read is a handle
    /// share — List/Str/Record/Variant values share (interior mutability
    /// of lists is the mutable-env-field path); the env retains ownership.
    /// Legal only inside the unique closure body.
    EnvGet {
        dst: SlotId,
        field: u16,
    },
    /// DYN_PACK (PLAN-824 `av.dynamic/1`, opcode 0x2F): erase the typed
    /// slot `src` into the Dyn slot `dst` — an explicit, checked type
    /// erasure. Verification admits only the whitelisted type closure
    /// (scalars/char/Str/record/List/Variant; Fn, borrows and Places are
    /// rejected at ANY depth); the executor re-checks via the DynValue
    /// pack admission. CLONE semantics (v1 wire): the source stays valid —
    /// ownership of shared payloads follows the last handle drop (the
    /// frozen "pack 须 move 或显式 clone" rule's explicit-clone form; the
    /// guest's CLONE/MOVE remain the value-level controls).
    DynPack {
        dst: SlotId,
        src: SlotId,
    },
    /// DYN_IS (opcode 0x30): runtime type test — `dst: Bool` is true iff
    /// the Dyn in `src` holds a value of the static type `ty` under the
    /// frozen type equivalence. Never traps; never consumes the source.
    DynIs {
        dst: SlotId,
        src: SlotId,
        ty: TypeIdx,
    },
    /// DYN_TAKE (opcode 0x31): checked recovery — on match, `dst` (typed
    /// `ty`) receives the value; on mismatch the instruction TRAPS
    /// `av.trap.dyn-type` (a runtime checked failure, not bad input): the
    /// source Dyn stays intact in its slot, nothing dropped or moved.
    DynTake {
        dst: SlotId,
        src: SlotId,
        ty: TypeIdx,
    },
    // -- PLAN-964 object surface (L-16/L-20, av.dynamic/1 expansion) --
    /// OBJECT_NEW (opcode 0x3D): build a fresh shared mutable object cell
    /// in `dst` (`MirType::Object{elem}`). `keys`/`vals` are parallel
    /// source-order operand lists (keys are owned Str slots; values are
    /// elem-typed slots). Every key must be unique at construction —
    /// a duplicate key is a source-level reject; the runtime re-checks.
    ObjectNew {
        dst: SlotId,
        keys: Vec<SlotId>,
        vals: Vec<SlotId>,
    },
    /// OBJECT_GET (opcode 0x3E): read the entry under `key` (Str slot)
    /// from the object cell in `obj` into the elem-typed `dst`. A missing
    /// key TRAPS `av.dyn.object-missing` (the frozen "缺字段按拒绝合同"
    /// arm — never a silent nil, never an exception state). The stored
    /// entry's kind is re-checked against the declared elem (defense in
    /// depth; the verifier gates the admitted shapes).
    ObjectGet {
        dst: SlotId,
        obj: SlotId,
        key: SlotId,
        elem: TypeIdx,
    },
    /// OBJECT_SET (opcode 0x37): upsert `value` (elem-typed slot) under
    /// `key` (Str slot) in the object cell `obj`. The old entry drops
    /// exactly once at commit. A self/cyclic insertion — the inserted
    /// value reaching the SAME cell (Rc::ptr_eq) — TRAPS
    /// `av.dyn.object-cycle` deterministically (the frozen cycle
    /// strategy: no GC, cycles never form, last-owner release always
    /// fires).
    ObjectSet {
        obj: SlotId,
        key: SlotId,
        value: SlotId,
    },
    // -- PLAN-964 FStr display (L-22; format algorithms belong to 972) --
    /// TEXT_DISPLAY (opcode 0x3F): render an I32 or F32 as an owned decimal Str.
    TextDisplay {
        dst: SlotId,
        src: SlotId,
    },
}

/// One CREATE_CLOSURE capture operand's mode (PLAN-823 T-03, wire tag
/// 0=move / 1=clone / 2=borrow inside the v5 closure opcode; r8 added
/// 3=move_from_env, PLAN-909 added 4=shared — an older decoder rejects
/// an unknown tag outright, never guessing its meaning).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptureKind {
    /// Whole-root MOVE transfer (kills the source slot).
    Move,
    /// Explicit deep CLONE (fresh independent buffers; source untouched).
    Clone,
    /// BORROW capture (§5.1.3): statically-provable non-escaping
    /// synchronous use only — the env field is a SHARE view minted over
    /// the creator's slot; the source is PINNED until the closure drops;
    /// the closure value may never escape its creating function.
    Borrow,
    /// MOVE-FROM-ENV capture (r8/R1-F01, §5.1.4/§5.5): `src` is a FIELD
    /// index of the CURRENT frame's bound env — the DEDICATED transfer
    /// op. The parent field is taken out (moved-out state; re-reading or
    /// re-transferring it in the same body rejects at verify) and lands
    /// in the child env, which alone owns it from commit on.
    MoveFromEnv,
    /// SHARED capture (PLAN-909, wire tag 4): the env field receives a
    /// HANDLE SHARE of the source slot — one more owner of the SAME
    /// buffer, so the creator's slot, every sibling closure and nested
    /// closures read and write one cell. The source slot stays live and
    /// unpinned (no move kill, no borrow discipline); the closure may
    /// escape like an owned capture. Domain-gated at verify to the cell
    /// representation: a `List<T>` whose element is a Copy scalar
    /// (i32/bool/char) — the single-element shared/private cell the
    /// source front materializes. Staging is infallible (a handle clone);
    /// the deep size is charged conservatively per reference like ENV_GET.
    Shared,
}

/// One CREATE_CLOSURE capture operand: the mode plus the source slot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaptureOperand {
    pub kind: CaptureKind,
    pub src: SlotId,
}

#[derive(Clone, Debug)]
pub enum Terminator {
    Jump {
        target: BlockId,
    },
    Branch {
        cond: SlotId,
        then: BlockId,
        else_: BlockId,
    },
    Return {
        value: SlotId,
    },
    /// Select the successor of the last fallible guest operation. The normal
    /// edge has its result; the exceptional edge has the language-error message.
    Invoke {
        normal: BlockId,
        unwind: BlockId,
        message: SlotId,
    },
    /// Deliver an explicit failure to a handler in the current activation.
    Raise {
        message: SlotId,
        target: BlockId,
        destination: SlotId,
        source: (u32, u32),
    },
    /// Language-level error unwind (`fail(msg)` / uncaught `.?`).
    LangFail {
        message: SlotId,
        /// Source bytes of the original failure expression, for ordinary Auto.
        source: Option<(u32, u32)>,
    },
}

impl Terminator {
    pub(crate) fn successors(&self) -> Vec<BlockId> {
        match *self {
            Self::Jump { target } | Self::Raise { target, .. } => vec![target],
            Self::Branch { then, else_, .. } if then == else_ => vec![then],
            Self::Branch { then, else_, .. } => vec![then, else_],
            Self::Invoke { normal, unwind, .. } => vec![normal, unwind],
            Self::Return { .. } | Self::LangFail { .. } => Vec::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct MirBlock {
    pub instrs: Vec<MirInstr>,
    pub term: Terminator,
}

impl MirBlock {
    pub(crate) fn invoke_result_slot(&self) -> Option<SlotId> {
        match self.instrs.last()? {
            MirInstr::Call { dst, .. }
            | MirInstr::CallClosure { dst, .. }
            | MirInstr::ListGet { dst, .. }
            | MirInstr::ListPlace { dst, .. }
            | MirInstr::ObjectGet { dst, .. }
            | MirInstr::ForeignCall { dst, .. }
            | MirInstr::PlatformCall { dst, .. }
            | MirInstr::HttpCall { dst, .. }
            | MirInstr::SchedAwait { dst, .. } => Some(*dst),
            _ => None,
        }
    }
}

/// One function body in MIR. `spans` maps FLAT instruction indices
/// (block-major order: block 0 instrs, block 1 instrs, …) to source info;
/// entries are sorted by `instr` and are diagnostics-only.
#[derive(Clone, Debug)]
pub struct MirFunction {
    pub owner: OwnerScope,
    pub name: String,
    pub sig: TypeIdx,
    pub slots: Vec<MirSlot>,
    pub blocks: Vec<MirBlock>,
    pub entry: BlockId,
    /// Source snapshot fingerprint this function was lowered from.
    pub source_snapshot: u64,
    pub spans: Vec<(u32, SpanInfo)>,
    /// r8 env contract: `Some(layout)` marks a CLOSURE BODY and declares
    /// its env field types in capture order (ENV_GET types against THIS,
    /// so a body UNIT verifies standalone); `None` = ordinary function.
    pub env: Option<Vec<TypeIdx>>,
}

impl MirFunction {
    /// Flat instruction count (spans key domain).
    pub fn flat_instr_count(&self) -> u32 {
        self.blocks.iter().map(|b| b.instrs.len() as u32).sum()
    }

    /// Flat index of the first instruction of `block`.
    pub fn block_base(&self, block: BlockId) -> u32 {
        self.blocks[..block as usize]
            .iter()
            .map(|b| b.instrs.len() as u32)
            .sum()
    }
}

/// PLAN-862: the wire-visible entry KIND. It must agree with the entry
/// function's signature (Int <=> result i32, Unit <=> result Unit); the
/// verifier rejects a mismatch in BOTH directions and never guesses from
/// the signature. The SOURCE form (a declared `fn main` vs a script) is not
/// carried on the wire: a script with an i32 tail and `fn main() int` are
/// the same program shape (entry-contract.md §9.1).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EntryKind {
    Int,
    Unit,
}

impl EntryKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            EntryKind::Int => "int",
            EntryKind::Unit => "unit",
        }
    }
}

/// An UNCHECKED MIR module (or single-function unit when `funcs.len() == 1`
/// and `is_unit` is set — units address callees through imports only).
#[derive(Clone, Debug)]
pub struct MirModule {
    pub profile: String,
    pub owner: OwnerScope,
    pub is_unit: bool,
    /// PLAN-862: the entry kind, present only in the entry-unit profile
    /// (every earlier profile derives its contract from profile and
    /// leaves this None — their wire bytes are unchanged).
    pub entry_kind: Option<EntryKind>,
    pub types: Vec<MirType>,
    pub consts: Vec<MirConst>,
    pub imports: Vec<MirImport>,
    pub host_imports: Vec<MirHostImport>,
    pub funcs: Vec<MirFunction>,
    pub entry: FuncIdx,
    /// Document-level capabilities this unit requires (e.g. trace).
    pub capabilities: Vec<String>,
    /// PLAN-960: module global cells referenced by this module/unit.
    pub globals: Vec<MirGlobal>,
    /// PLAN-960: module init functions in dependency order (each runs once
    /// per linked program generation before the entry).
    pub init: Vec<FuncIdx>,
}

impl MirModule {
    /// 验证分析预算**按面分档**。
    ///
    /// PLAN-105 W110（D-105-预算裁定 a）：AGE 组件面（携带
    /// `ac.age.elem-view.v1`）的 ownership root 矩阵随视图/占位槽数二次增长，
    /// 真实组件 handler（012 Tick 形）在 16MB 基线档过紧；该面走
    /// [`crate::contract::MAX_VERIFY_ANALYSIS_BYTES_AGE_COMPONENT`]。PLAN-117
    /// （round-38）按 029 真语料的最大 handler（GalQuery + 内联 GalApply）
    /// 上调该档。其余 profile 保持冻结基线
    /// [`crate::contract::MAX_VERIFY_ANALYSIS_BYTES`]；二次 blowup 门在两档
    /// 均有效（阈值仍先于分配检查）。
    ///
    /// PLAN-1156（D-1135-11）：AGE **包面**的动态线（携带
    /// `av.shared-collection-args/1`，仅 `lower_checked_age_package` 挂载）
    /// 内联的是同一批 handler，但带 `av.language-values/1` 时有意不挂元素
    /// 视图标记（两套能力集互斥），此前因此落回 16MB 基线档——同一 029
    /// handler 的估计 ~33.7MB 在组件面档内、在基线档外。该线同样走 AGE 档。
    pub(crate) fn is_age_face(&self) -> bool {
        self.capabilities.iter().any(|c| {
            c == crate::contract::AGE_ELEM_VIEW_CAPABILITY
                || c == crate::contract::SHARED_COLLECTION_ARGS_CAPABILITY
        })
    }

    pub fn verify_analysis_budget(&self) -> usize {
        if self.is_age_face() {
            crate::contract::MAX_VERIFY_ANALYSIS_BYTES_AGE_COMPONENT
        } else {
            crate::contract::MAX_VERIFY_ANALYSIS_BYTES
        }
    }

    pub fn decoded_module_budget(&self) -> usize {
        if self.is_age_face() {
            crate::contract::MAX_DECODED_MODULE_BYTES_AGE_COMPONENT
        } else {
            crate::contract::MAX_DECODED_MODULE_BYTES
        }
    }

    pub fn new(owner: OwnerScope) -> Self {
        MirModule {
            profile: AV_PROFILE.to_string(),
            owner,
            is_unit: false,
            entry_kind: None,
            types: Vec::new(),
            consts: Vec::new(),
            imports: Vec::new(),
            host_imports: Vec::new(),
            funcs: Vec::new(),
            entry: 0,
            capabilities: Vec::new(),
            globals: Vec::new(),
            init: Vec::new(),
        }
    }

    pub fn unit(owner: OwnerScope) -> Self {
        let mut m = MirModule::new(owner);
        m.is_unit = true;
        m
    }

    /// A data-profile module (`av.data/1`, PLAN-820). The profile string —
    /// not the owner — is what `verify_mir` gates feature sets on.
    pub fn new_data(owner: OwnerScope) -> Self {
        let mut m = MirModule::new(owner);
        m.profile = crate::contract::AV_DATA_PROFILE.to_string();
        m
    }

    /// A data-profile single-function unit.
    pub fn data_unit(owner: OwnerScope) -> Self {
        let mut m = MirModule::new_data(owner);
        m.is_unit = true;
        m
    }

    /// An owned-profile module (`av.owned/1`, PLAN-821).
    pub fn new_owned(owner: OwnerScope) -> Self {
        let mut m = MirModule::new(owner);
        m.profile = crate::contract::AV_OWNED_PROFILE.to_string();
        m
    }

    /// An owned-profile single-function unit.
    pub fn owned_unit(owner: OwnerScope) -> Self {
        let mut m = MirModule::new_owned(owner);
        m.is_unit = true;
        m
    }

    /// A collections-profile module (`av.collections/1`, PLAN-822). The
    /// collections profile SUBSUMES the owned feature set and adds the
    /// List/Variant surface.
    pub fn new_collections(owner: OwnerScope) -> Self {
        let mut m = MirModule::new(owner);
        m.profile = crate::contract::AV_COLLECTIONS_PROFILE.to_string();
        m
    }

    /// A collections-profile single-function unit.
    pub fn collections_unit(owner: OwnerScope) -> Self {
        let mut m = MirModule::new_collections(owner);
        m.is_unit = true;
        m
    }

    /// A dynamic-profile module (`av.dynamic/1`, PLAN-824). The dynamic
    /// profile SUBSUMES the collections feature set and adds the
    /// checked-erasure Dyn surface.
    pub fn new_dynamic(owner: OwnerScope) -> Self {
        let mut m = MirModule::new(owner);
        m.profile = crate::contract::AV_DYNAMIC_PROFILE.to_string();
        m
    }

    /// A dynamic-profile single-function unit.
    pub fn dynamic_unit(owner: OwnerScope) -> Self {
        let mut m = MirModule::new_dynamic(owner);
        m.is_unit = true;
        m
    }

    /// An entry-unit-profile module (v.entry-unit/1, PLAN-862): the
    /// scalar surface plus the Unit RESULT channel and the entry-kind
    /// contract. ntry_kind is filled by the lowering from the entry
    /// function's signature.
    pub fn new_entry_unit(owner: OwnerScope) -> Self {
        let mut m = MirModule::new(owner);
        m.profile = crate::contract::AV_ENTRY_UNIT_PROFILE.to_string();
        m.entry_kind = Some(EntryKind::Int);
        m
    }

    /// Whether this module declares the entry-unit profile (PLAN-862).
    pub fn is_entry_unit_profile(&self) -> bool {
        self.profile == crate::contract::AV_ENTRY_UNIT_PROFILE
    }

    /// Whether this module declares the data profile.
    pub fn new_host_console(owner: OwnerScope) -> Self {
        let mut m = Self::new(owner);
        m.profile = crate::contract::AV_HOST_CONSOLE_PROFILE.into();
        m.entry_kind = Some(EntryKind::Int);
        m
    }
    pub fn is_host_console_profile(&self) -> bool {
        self.profile == crate::contract::AV_HOST_CONSOLE_PROFILE
    }
    pub fn is_data_profile(&self) -> bool {
        self.profile == crate::contract::AV_DATA_PROFILE
    }
    /// PLAN-982（983 文本面）：本模块是否声明了**受检文本入口**能力
    /// （`ac.runtime.text.v1`）。这是"入口可以收借用 `str`"的唯一开关——通用
    /// `execute_entry` 与 `AceRequest.args` 的契约不受影响。
    pub fn has_text_entry_capability(&self) -> bool {
        self.capabilities.iter().any(|c| c == "ac.runtime.text.v1")
    }

    /// Whether this module declares the owned profile (PLAN-821). The
    /// owned profile SUBSUMES the data feature set (wide-scalar data ops
    /// and FIELD_*/AGGREGATE) and adds the owned surface.
    pub fn is_owned_profile(&self) -> bool {
        self.profile == crate::contract::AV_OWNED_PROFILE
    }

    /// Whether this module declares the collections profile (PLAN-822).
    /// The collections profile SUBSUMES the owned feature set.
    pub fn is_collections_profile(&self) -> bool {
        self.profile == crate::contract::AV_COLLECTIONS_PROFILE
    }

    /// A closures-profile module (`av.closures/1`, PLAN-823). The
    /// closures profile SUBSUMES the collections feature set and adds the
    /// closure surface (owned envs, checked indirect calls, capture
    /// prepare/commit).
    pub fn new_closures(owner: OwnerScope) -> Self {
        let mut m = MirModule::new(owner);
        m.profile = crate::contract::AV_CLOSURES_PROFILE.to_string();
        m
    }

    /// A closures-profile single-function unit.
    pub fn closures_unit(owner: OwnerScope) -> Self {
        let mut m = MirModule::new_closures(owner);
        m.is_unit = true;
        m
    }

    /// Whether this module declares the closures profile (PLAN-823). The
    /// closures profile SUBSUMES the collections feature set.
    pub fn is_closures_profile(&self) -> bool {
        self.profile == crate::contract::AV_CLOSURES_PROFILE
    }

    /// Whether this module declares the dynamic profile (PLAN-824). The
    /// dynamic profile SUBSUMES the collections feature set.
    pub fn is_dynamic_profile(&self) -> bool {
        self.profile == crate::contract::AV_DYNAMIC_PROFILE
    }

    pub fn shares_collection_arguments(&self) -> bool {
        self.is_collections_profile()
            || self.is_closures_profile()
            || (self.is_dynamic_profile()
                && self.capabilities.iter().any(|cap| cap == crate::contract::SHARED_COLLECTION_ARGS_CAPABILITY))
    }

    /// Resolve a type to its scalar shape for verification (`None` = Fn,
    /// Record, or the owned profile's Char/Str/StrView/MutRef — the latter
    /// have their own typing arms and never ride ScalarShape).
    pub fn type_shape(&self, idx: TypeIdx) -> Option<ScalarShape> {
        match self.types.get(idx as usize)? {
            MirType::I32 => Some(ScalarShape::I32),
            MirType::Bool => Some(ScalarShape::Bool),
            MirType::I64 => Some(ScalarShape::I64),
            MirType::U64 => Some(ScalarShape::U64),
            MirType::F32 => Some(ScalarShape::F32),
            MirType::F64 => Some(ScalarShape::F64),
            MirType::I8 => Some(ScalarShape::I8),
            MirType::U8 => Some(ScalarShape::U8),
            MirType::U32 => Some(ScalarShape::U32),
            MirType::Unit
            | MirType::Fn(_)
            | MirType::Record(_)
            | MirType::RecordView(_)
            | MirType::Char
            | MirType::Str
            | MirType::StrView
            | MirType::MutRef
            | MirType::List(_)
            | MirType::Array(_)
            | MirType::Variant(_)
            | MirType::Place(_)
            | MirType::Closure(_)
            | MirType::Dyn
            | MirType::Nil
            | MirType::Object { .. }
            | MirType::ExternHandle(_) => None,
        }
    }

    /// Walk a field path from a record type index, returning the type the
    /// path ends at (or `None` when a segment's owner record lacks the
    /// field index). Shared by verification and layout derivation.
    pub fn resolve_field_path(&self, mut ty: TypeIdx, path: &[u16]) -> Option<(TypeIdx, TypeIdx)> {
        // (final type index, immediate owner record type index)
        let mut owner = ty;
        for seg in path {
            match self.types.get(ty as usize)? {
                MirType::Record(r) | MirType::RecordView(r) => {
                    // R1-F08: a borrowed record view resolves fields exactly
                    // like its record (reads only; writes are typed away).
                    let f = r.fields.get(*seg as usize)?;
                    owner = ty;
                    ty = f.ty;
                }
                _ => return None,
            }
        }
        Some((ty, owner))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ScalarShape {
    I32,
    Bool,
    I64,
    U64,
    F32,
    F64,
    /// PLAN-961 numeric surface narrow shapes.
    I8,
    U8,
    U32,
}

impl ScalarShape {
    /// The [`NumTy`] axis for `BinOp::Num`/`UnOp::NegT` admission.
    pub fn num_ty(self) -> Option<NumTy> {
        match self {
            ScalarShape::I32 => Some(NumTy::I32),
            ScalarShape::I8 => Some(NumTy::I8),
            ScalarShape::U8 => Some(NumTy::U8),
            ScalarShape::U32 => Some(NumTy::U32),
            ScalarShape::I64 => Some(NumTy::I64),
            ScalarShape::U64 => Some(NumTy::U64),
            ScalarShape::F32 => Some(NumTy::F32),
            ScalarShape::F64 => Some(NumTy::F64),
            ScalarShape::Bool => None,
        }
    }
}

impl MirInstr {
    /// Whether THIS instruction can raise a language trap at runtime
    /// (F798-R8-02 shared classifier): every Bin (overflow / div / rem
    /// traps) and the unary MIN negation. Diagnostics-provenance
    /// requirements (sidecar coverage on restore) key off this set, so it
    /// must list the full trap-capable instruction family of the frozen
    /// profile — never just one shape.
    pub fn can_trap(&self) -> bool {
        match self {
            MirInstr::Bin { .. } => true,
            // PLAN-961: typed negation (checked signed MIN, float never
            // traps but rides the same family) and the checked conversion
            // matrix (narrowing / float->int / f64->f32 overflow).
            MirInstr::Un {
                op: UnOp::NegI32 | UnOp::NegT { .. },
                ..
            } => true,
            MirInstr::Conv { .. } => true,
            // PLAN-822: index traps and the runtime variant defense.
            MirInstr::ListGet { .. }
            | MirInstr::ListSet { .. }
            | MirInstr::ListInsert { .. }
            | MirInstr::ListRemove { .. }
            | MirInstr::ListFieldGet { .. }
            | MirInstr::ListFieldSet { .. }
            | MirInstr::VariantProject { .. }
            | MirInstr::ListPlace { .. }
            | MirInstr::PlaceGet { .. }
            | MirInstr::PlaceSet { .. } => true,
            _ => false,
        }
    }
}

/// Marker consumed by builders to avoid accidentally treating an unchecked
/// module as verified (the Checked credential lives in
/// [`crate::mir_verify::CheckedMir`]).
pub struct MirModuleUncheckedMarker;

impl MirModuleUncheckedMarker {
    pub fn note() -> &'static str {
        "MirModule is unchecked; only verify_mir produces a CheckedMir"
    }
}

/// Interning helpers shared by the HIR adapter and unit assembly.
impl MirModule {
    pub fn intern_type(&mut self, t: MirType) -> TypeIdx {
        if let Some(i) = self.types.iter().position(|x| *x == t) {
            return i as TypeIdx;
        }
        self.types.push(t);
        (self.types.len() - 1) as TypeIdx
    }

    pub fn intern_const(&mut self, c: MirConst) -> u32 {
        if let Some(i) = self.consts.iter().position(|x| *x == c) {
            return i as u32;
        }
        self.consts.push(c);
        self.consts.len() as u32 - 1
    }

    pub fn intern_import(&mut self, imp: MirImport) -> ImportIdx {
        if let Some(i) = self.imports.iter().position(|x| *x == imp) {
            return i as ImportIdx;
        }
        self.imports.push(imp);
        self.imports.len() as ImportIdx - 1
    }

    pub fn sig_of(&self, idx: TypeIdx) -> Option<&FnSig> {
        match self.types.get(idx as usize)? {
            MirType::Fn(s) => Some(s),
            _ => None,
        }
    }

    /// Total table-entry count (reporting helper; the FROZEN budget is
    /// enforced per table family — see mir_verify and contract-decision §6).
    pub fn table_entries(&self) -> usize {
        self.types.len()
            + self.consts.len()
            + self.imports.len()
            + self.host_imports.len()
            + self.funcs.len()
            + self
                .funcs
                .iter()
                .map(|f| f.slots.len() + f.blocks.len() + f.flat_instr_count() as usize)
                .sum::<usize>()
    }

    /// Deterministic structural heap estimate (bytes) of this module as it
    /// lives in memory — the staging/hot partition accounting primitive.
    /// Wire length is NOT a working-set proxy (F798-R3-08): decoded clones,
    /// slot/block tables and span maps are real allocations the ledger must
    /// cover. The estimate uses `len()` (not capacity) so it is stable
    /// across allocator behavior; it deliberately OVER-counts fixed
    /// per-allocation headers, never under-counts the payload bytes.
    pub fn heap_estimate(&self) -> usize {
        const STR: usize = std::mem::size_of::<String>(); // 24
        const VEC: usize = std::mem::size_of::<usize>() * 3; // 24
        let host_bytes = self
            .host_imports
            .iter()
            .map(|h| {
                std::mem::size_of::<MirHostImport>()
                    + h.category.len()
                    + h.symbol.len()
                    + h.capability.len()
            })
            .sum::<usize>();
        let mut b = host_bytes
            + std::mem::size_of::<MirModule>()
            + self.profile.len()
            + self.owner.schema.len()
            + self.owner.module.len()
            + STR * 3
            + self
                .capabilities
                .iter()
                .map(|c| c.len() + STR)
                .sum::<usize>()
            + VEC * 4;
        b += self
            .types
            .iter()
            .map(|t| match t {
                MirType::I32
                | MirType::Bool
                | MirType::I64
                | MirType::U64
                | MirType::F32
                | MirType::F64
                | MirType::I8
                | MirType::U8
                | MirType::U32
                | MirType::Char
                | MirType::Str
                | MirType::StrView
                // PLAN-862: Unit is a zero-payload inline enum case.
                | MirType::Unit
                | MirType::MutRef => 0, // inline enum, table vec counted below
                MirType::Fn(s) => s.params.len() * std::mem::size_of::<TypeIdx>() + VEC,
                // PLAN-822: List carries one element index inline; Variant
                // owns its arm table (names + payload indices); Place is
                // an inline capability type.
                MirType::List(_) | MirType::Array(_) | MirType::Place(_) => 0,
                // PLAN-823: a Closure owns its signature's param vec (like Fn).
                MirType::Closure(s) => s.params.len() * std::mem::size_of::<TypeIdx>() + VEC,
                // PLAN-824: the erased Dyn type is an inline capability
                // type (no table payload).
                MirType::Dyn => 0,
                // PLAN-964: Nil is a zero-payload inline case; Object owns
                // one inline element type index (like List/Place).
                MirType::Nil => 0,
                MirType::Object { .. } => 0,
                MirType::ExternHandle(eh) => eh.owner_module.len() + eh.name.len() + STR * 2,
                MirType::Variant(v) => {
                    v.owner_module.len()
                        + v.name.len()
                        + STR * 2
                        + v.arms.len() * std::mem::size_of::<VariantArm>()
                        + v.arms.iter().map(|a| a.name.len() + STR).sum::<usize>()
                        + VEC
                }
                // R4-F09: a RecordView OWNS its RecordTypeRef — the owner/
                // name strings and the field table (names + type indices)
                // are real heap payloads it directly carries, exactly like
                // a Record (the old inline-zero branch under-counted a
                // 3MB field-name payload to zero).
                MirType::Record(r) | MirType::RecordView(r) => {
                    r.owner_module.len()
                        + r.name.len()
                        + STR * 2
                        + r.fields.len()
                            * (std::mem::size_of::<TypeIdx>() + std::mem::size_of::<MirFieldDef>())
                        + r.fields.iter().map(|f| f.name.len() + STR).sum::<usize>()
                        + VEC
                }
            })
            .sum::<usize>()
            + self.types.len() * std::mem::size_of::<MirType>()
            + VEC;
        b += self.consts.len() * std::mem::size_of::<MirConst>()
            + VEC
            + self
                .consts
                .iter()
                .map(|c| match c {
                    MirConst::Str(bytes) => bytes.len(),
                    _ => 0,
                })
                .sum::<usize>();
        b += self
            .imports
            .iter()
            .map(|i| i.symbol.len() + STR)
            .sum::<usize>()
            + self.imports.len() * std::mem::size_of::<MirImport>()
            + VEC;
        b += self.funcs.len() * std::mem::size_of::<MirFunction>() + VEC;
        for f in &self.funcs {
            b += f.name.len() + STR;
            b += f
                .slots
                .iter()
                .map(|s| s.name.as_ref().map_or(0, |n| n.len() + STR))
                .sum::<usize>()
                + f.slots.len() * std::mem::size_of::<MirSlot>()
                + VEC;
            b += f.blocks.len() * std::mem::size_of::<MirBlock>() + VEC;
            for blk in &f.blocks {
                for instr in &blk.instrs {
                    match instr {
                        MirInstr::ForeignCall {
                            declaration, args, ..
                        } => {
                            b += args.len() * std::mem::size_of::<SlotId>() + VEC;
                            b += std::mem::size_of::<ace_foreign_contract::manual::SourceDecl>()
                                + declaration.heap_bytes();
                        }
                        MirInstr::SchedSpawn { args, .. } | MirInstr::SchedGo { args, .. } => {
                            b += args.len() * std::mem::size_of::<SlotId>() + VEC;
                        }
                        MirInstr::Call { args, .. } | MirInstr::PlatformCall { args, .. } => {
                            b += args.len() * std::mem::size_of::<SlotId>() + VEC
                        }
                        MirInstr::Aggregate { operands, .. } => {
                            b += operands.len() * std::mem::size_of::<SlotId>() + VEC
                        }
                        MirInstr::FieldGet { path, .. }
                        | MirInstr::FieldSet { path, .. }
                        | MirInstr::FieldMove { path, .. }
                        | MirInstr::ListFieldGet { path, .. }
                        | MirInstr::ListFieldSet { path, .. } => {
                            b += path.len() * std::mem::size_of::<u16>() + VEC
                        }
                        MirInstr::CallClosure { args, .. } => {
                            b += args.len() * std::mem::size_of::<SlotId>() + VEC
                        }
                        MirInstr::CreateClosure { captures, .. } => {
                            b += captures.len() * std::mem::size_of::<CaptureOperand>() + VEC
                        }
                        _ => {}
                    }
                }
                b += blk.instrs.len() * std::mem::size_of::<MirInstr>() + VEC;
            }
            b += f.spans.len() * std::mem::size_of::<(u32, SpanInfo)>() + VEC;
            if let Some(env) = &f.env {
                b += env.len() * std::mem::size_of::<TypeIdx>() + VEC;
            }
        }
        b
    }
}

/// Portable declaration only: no pointer, provider, handle or current grant.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MirHostImport {
    pub category: String,
    pub symbol: String,
    pub sig: TypeIdx,
    pub capability: String,
    pub max_call_bytes: u32,
}

#[cfg(test)]
mod verify_budget_tier_tests {
    use super::{MirModule, OwnerScope};
    use crate::contract::{
        AGE_ELEM_VIEW_CAPABILITY, MAX_DECODED_MODULE_BYTES,
        MAX_DECODED_MODULE_BYTES_AGE_COMPONENT, MAX_VERIFY_ANALYSIS_BYTES,
        MAX_VERIFY_ANALYSIS_BYTES_AGE_COMPONENT, SHARED_COLLECTION_ARGS_CAPABILITY,
    };

    fn module(caps: &[&str]) -> MirModule {
        let mut module = MirModule::new_dynamic(OwnerScope {
            schema: "test".into(),
            module: "p1156".into(),
        });
        module.capabilities = caps.iter().map(|c| c.to_string()).collect();
        module
    }

    /// The baseline tier stays frozen for every other profile.
    #[test]
    fn baseline_tier_is_the_frozen_16_mib() {
        assert_eq!(module(&[]).verify_analysis_budget(), MAX_VERIFY_ANALYSIS_BYTES);
        assert_eq!(
            module(&["av.aggregates/1"]).verify_analysis_budget(),
            MAX_VERIFY_ANALYSIS_BYTES
        );
        assert_eq!(module(&[]).decoded_module_budget(), MAX_DECODED_MODULE_BYTES);
        assert_eq!(
            module(&["av.aggregates/1"]).decoded_module_budget(),
            MAX_DECODED_MODULE_BYTES
        );
    }

    /// PLAN-1156 (D-1135-11): the AGE package dynamic line carries
    /// `av.shared-collection-args/1` instead of the element-view marker and
    /// inlines the same handlers, so it takes the AGE tier.
    #[test]
    fn age_faces_take_the_age_tier() {
        assert_eq!(
            module(&[AGE_ELEM_VIEW_CAPABILITY]).verify_analysis_budget(),
            MAX_VERIFY_ANALYSIS_BYTES_AGE_COMPONENT
        );
        assert_eq!(
            module(&["av.language-values/1", SHARED_COLLECTION_ARGS_CAPABILITY])
                .verify_analysis_budget(),
            MAX_VERIFY_ANALYSIS_BYTES_AGE_COMPONENT
        );
        assert_eq!(
            module(&[AGE_ELEM_VIEW_CAPABILITY]).decoded_module_budget(),
            MAX_DECODED_MODULE_BYTES_AGE_COMPONENT
        );
        assert_eq!(
            module(&["av.language-values/1", SHARED_COLLECTION_ARGS_CAPABILITY])
                .decoded_module_budget(),
            MAX_DECODED_MODULE_BYTES_AGE_COMPONENT
        );
    }
}
