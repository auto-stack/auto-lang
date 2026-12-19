//! PLAN-937 CA-D1: the backend-free foreign-interface contract.
//!
//! This crate owns the NEUTRAL half of the CA-D1 bridge — the half that is
//! consumed identically by two real consumers that must stay independent:
//!
//! * the **797 native ABI side** (`ace-abi`): Cranelift machine-code
//!   emission/admission reading the same physical projection it always
//!   did, now expressible from these facts;
//! * the **A2C C side** (`ace-a2x-c`): a thin public wrapper/export layer
//!   whose generated C carries exactly the physical form spelled here.
//!
//! What lives here (937 plan §2/§5.1):
//! * [`lane`] — the LOGICAL public scalar lanes plus their PHYSICAL
//!   projection per lane, including the bool/char lane decisions and the
//!   explicit no-f32 rule;
//! * [`facts`] — logical Interface Facts: nominal identity + content
//!   version, per-function logical signature forms, effects, the explicit
//!   error model (status table), capabilities, and the FACTS SOURCE
//!   (typed candidate vs checked source) — the identity separation the
//!   plan pins (a typed candidate is not a checked-source export);
//! * [`typed`] — explicit typed-declaration candidates: validation and
//!   normalization rules (pure requires recorded totality evidence;
//!   ordinary checked arithmetic is fallible), plus per-VALUE pre-call
//!   validation (bool 0/1, char = Unicode scalar value, finite-domain
//!   rules for the frozen fixtures);
//! * [`plan`] — the target/domain PHYSICAL plan projection (Windows x64
//!   register/stack classification spelled per parameter);
//! * [`codec`] — strict versioned codecs (`deny_unknown_fields`, wrong
//!   format rejected, bounded size) so persisted bridge artifacts decode
//!   fail-closed.
//!
//! What deliberately does NOT live here (937 plan §1 non-goals / §5.5):
//! no Auto-source foreign IMPORT model (938), no resource/callback/handle
//! bridge (939), no descriptor/3 wire change (the 797 descriptor stays
//! owned by `ace-abi`; T-03 asserts this projection is CONSISTENT with
//! it, it does not replace it), and no process, store, or tool access —
//! this crate is a pure model library.
//!
//! Private-vs-public boundary pinned in module docs of [`lane`]: the
//! internal mn/A2C private ABI (bool = I32 lane, text = ptr+len pair)
//! is a DIFFERENT domain and is never aliased onto these public lanes.

pub mod aggregate;
pub mod codec;
pub mod event_host;
pub mod facts;
pub mod lane;
pub mod manual;
pub mod plan;
pub mod port;
pub mod py_ops;
pub mod resource;
pub mod typed;
pub mod view;
pub mod work;

pub use event_host::{
    validate_event_host_ctx, AceEventHostCtx, SubOverflowPolicy, DISPOSITION_DROP_LATE,
    DISPOSITION_INVALID_CTX, DISPOSITION_PUBLISH, DISPOSITION_UNKNOWN_PORT,
    DISPOSITION_VIEW_REJECTED, EVENT_HOST_ABI_FORMAT, EVENT_HOST_MAGIC, EVENT_HOST_VERSION,
    EVENT_KIND_I32, EVENT_KIND_STATUS, EVENT_KIND_UNIT, EVENT_KIND_VIEW, SUB_PUSH_CLOSED,
    SUB_PUSH_DROPPED_CANCELLED, SUB_PUSH_DROPPED_NEWEST, SUB_PUSH_ENQUEUED,
    SUB_PUSH_EVICTED_OLDEST, SUB_PUSH_INVALID_CTX, SUB_PUSH_UNKNOWN, SUB_PUSH_VIEW_REJECTED,
    SUB_QUEUE_FORMAT,
};

pub use facts::{
    Completion, ErrorModel, FactsSource, FnFact, FnForm, InterfaceFacts, FACTS_FORMAT,
};
pub use lane::{LaneKind, LaneValue, PhysLane};
pub use plan::{PhysFn, PhysForm, PhysParam, PhysRet, PhysicalPlan, SlotClass, PLAN_FORMAT};
pub use port::{completion_disposition, CompletionDisposition, PortEvent, PortValue, PORT_FORMAT};
pub use resource::{
    FieldKind, ResKind, ResOut, ResourceForm, ResourceSig, SliceElem, ViewRole, ASYNC_FFI_CAP,
    RESOURCE_CAP, RESOURCE_SIG_FORMAT, STORABLE_CALLBACK_CAP, UNSAFE_RAW_PTR_CAP,
};
pub use typed::{TotalityEvidence, TypedBodyFamily, TypedDecl, TypedDecls, TYPED_DECLS_FORMAT};
pub use view::{
    check_index_bounds, check_residency_budget, check_slice_bounds, check_view_access, ForeignView,
    ViewEvent, ViewReleaseFn, ViewReleaseReason, ViewResidencyBudget, DEFAULT_MAX_LIVE_VIEWS,
    DEFAULT_MAX_VIEW_RESIDENT_BYTES, VIEW_FORMAT,
};

/// blake3, hex-encoded — the digest form shared with the 797 probe's
/// semref/descriptor fingerprints (same 64-char shape).
pub fn blake3_hex(bytes: &[u8]) -> String {
    let mut h = blake3::Hasher::new();
    h.update(bytes);
    h.finalize().to_hex().to_string()
}
