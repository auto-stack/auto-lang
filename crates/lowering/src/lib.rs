//! auto-mir-lower — PLAN-868 extraction of the HIR→Typed MIR lowering.
//!
//! Owner of the single `HIR → Typed MIR` lowering implementation consumed by
//! the av probe (worker/session hosts), `ac-mir-native` (MIR→CLIF native
//! cross-check) and the CTE probe. Extracted verbatim from
//! `ac-av-probe/probe/src/hir_adapter.rs` (PLAN-798 §5.1/§5.2) as a pure
//! move: function signatures, module paths and semantics are unchanged.
//!
//! Dependency red line: this crate depends only on `auto-ac-prototype`
//! (HIR/verify front door) and `auto-av-core` (Typed MIR model/verifier).
//! It must never depend on probe host types (worker/session/cache), so the
//! execution core stays free of front-end pollution and no consumer can
//! grow a private lowering copy without forking this crate.
//!
//! Lowering contract identity: [`MIR_LOWERING_VERSION`] is the semantic
//! version of this lowering contract; consumers report it verbatim on the
//! `mir-lowering` report identity axis so "the lowering changed" stays
//! distinguishable from "a consumer crate version changed".

pub mod hir_adapter;

// Flatten the module at the crate root: consumers spell
// `ace_lowering::lower_checked` — the crate IS the lowering.
pub use hir_adapter::*;

/// Semantic contract version of the HIR→Typed MIR lowering. Bump ONLY when
/// lowering semantics change (mapping rules, admitted domains, error
/// taxonomy); pure refactors and consumer-side moves keep it frozen.
/// v2 (PLAN-881): record/text-record type-bound static/view methods lower
/// as ordinary MIR functions (`m.<Owner>.<name>` identity) in the
/// av.data/1 + av.owned/1 whole-module and single-function surfaces —
/// the previously rejected `lower.method` rows become admitted.
/// v3 (PLAN-863): independent console HIR -> typed host references, with no change to existing domain mappings.
/// v4 (PLAN-894): text-domain admission extension — text eq/ne lowers to
/// `StrCmp` over view operands (owned operands view first, BIN stays
/// scalar-only) and `TextConcat` operands view-coerce; plus the owned-Str
/// local full-root replacement (`var` targets, §5.1) rides the existing
/// owned local-assign `Move` mapping.
/// v5 (PLAN-1026): console host-import admission in the collection family
/// widens from "sched intrinsics present" to "sched intrinsics present OR
/// any foreign def present" — a foreign-carrying closures module (the py
/// training lane) may now admit `auto.console.*` imports that previously
/// fell to the `lower.intrinsic` rejection; the `__py_f64_bits` /
/// `__py_staged_text` reconstruction intrinsics lower at their call sites
/// (no `CalleeRef`). (F32/F64 interning in this domain predates this
/// change — it landed with the AGE numeric type-table work — so the new
/// float console lanes reuse it rather than adding it.)
/// v6 (PLAN-1163 T-03): the single-function closures unit admits referenced
/// INTRINSIC defs — each referenced intrinsic declares its host import
/// (console/platform/config/json/shell by the same symbol table the
/// whole-module path uses) instead of rejecting the module with
/// `lower.function-kind`; scheduler intrinsics stay a named rejection.
/// v7 (PLAN-1372): mut-record arguments reuse the caller's actual slot and
/// the result wrapper's write-back fields carry their positional index
/// (`wb_p<index>`), so language-error unwinds can restore the caller slot.
pub const MIR_LOWERING_VERSION: &str = "7";
/// Ordinary Auto lowering identity, including the checked error edges.
/// v10 (PLAN-1163 T-03): the Nil-only face declares the
/// `av.language-values/1` capability (the native dynamic value lane's
/// admission), alongside the Dyn face it already covered.
/// v11 (PLAN-1372): mut-record write-back survives language-error unwinds
/// (the caller slot is restored from the callee's final mut parameter).
pub const AUTO_LANGUAGE_MIR_LOWERING_VERSION: &str = "11";
