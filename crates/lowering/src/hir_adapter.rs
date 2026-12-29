//! Checked HIR → Typed MIR lowering (PLAN-798 §5.1/§5.2).
//!
//! Consumes an `ace_core::verify::CheckedModule` of the Scalar (or
//! Core subset) domain and produces an UNCHECKED `MirModule`; the result
//! must still pass `verify_mir` — the adapter grants nothing.
//!
//! Mapping rules (frozen by contract-decision.md):
//! - HIR locals → typed slots (params lead in signature order); one slot
//!   per `LocalId` (shadowing creates new HIR locals).
//! - HIR's structured block tree (If/Loop child blocks) flattens into
//!   explicit MIR basic blocks; scalar `for` is already HIR-expanded into
//!   Loop/If/Break by the front end, so it needs no special case here.
//! - Expressions evaluate into temp slots in SOURCE order; call arguments
//!   evaluate in `eval_args` order then map through `bindings` into
//!   parameter order — never re-ordered by the binding table.
//! - Lazy `Logical` lowers to branch-based short-circuit with a bool result
//!   slot defined in BOTH arms (verify's intersection init covers the join).
//! - `hir.test.mark_a`/`mark_b` intrinsics map to AV trace events; per the
//!   landed native contract (`test-support/marks.rs`) their i32 results are
//!   1 and 2. `true`/`false` literals arrive HIR-expanded as `0<1`/`0<0`,
//!   so HIR constants are i32-only here.
//!
//! Statement walking is iterative (explicit task stack — HIR block nesting
//! is unbounded); expression evaluation recurses with a depth ceiling — the
//! REAL expression-construction resource budget of this adapter (PLAN-999
//! T-04: the source front door no longer pre-rejects deep chains with a
//! 128 proxy), rejecting deeper trees with a controlled `mir.lower.depth`
//! resource error.

use ace_av_core::contract::SpanInfo;
use ace_av_core::mir::*;
use ace_core::hir;
use ace_core::verify::CheckedModule;
use std::collections::{BTreeMap, BTreeSet};

/// Adapter rejection taxonomy (mirrors the core taxonomy).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AdapterError {
    Unsupported { code: String, message: String },
    Invalid { code: String, message: String },
    Resource { code: String, message: String },
}

impl AdapterError {
    fn uns(code: &str, message: String) -> Self {
        AdapterError::Unsupported {
            code: code.to_string(),
            message,
        }
    }
    fn inv(code: &str, message: String) -> Self {
        AdapterError::Invalid {
            code: code.to_string(),
            message,
        }
    }
    fn resource(message: String) -> Self {
        Self::Resource {
            code: "lower.resource".into(),
            message,
        }
    }
    pub fn code(&self) -> String {
        match self {
            AdapterError::Unsupported { code, .. }
            | AdapterError::Invalid { code, .. }
            | AdapterError::Resource { code, .. } => code.clone(),
        }
    }
}

/// Expression-evaluation recursion ceiling. The source front door is 128;
/// anything deeper reaching this adapter is a hand-made bundle.
const MAX_EXPR_DEPTH: u32 = 512;


/// PLAN-881: the MIR-level name of a type-bound method —
/// `m.<RecordName>.<MethodName>`, derived from the NOMINAL owner, never
/// from the def-table position (the HIR def id `d_f<fi>_<name>` is
/// fi-indexed and churns on unrelated declaration insertion/reorder).
/// Source identifiers cannot contain `.`, so the mapping is injective
/// against free functions' `d_<name>` and against every other method —
/// two same-named methods on different records, or a method sharing a
/// name with a free function, can never collide.
/// PLAN-110：grafted 文本扫描内建（`text.at` 的 trim/find/case）是否出现。
fn has_text_scan<'a>(mut kinds: impl Iterator<Item = &'a hir::DefKind>) -> bool {
    kinds.any(|kind| {
        matches!(
            kind,
            hir::DefKind::Intrinsic { symbol, .. }
                if ace_core::source::adapter::text_scan_signature(symbol).is_some()
        )
    })
}

/// PLAN-110：出现文本扫描内建的模块声明 `av.text.scan/1`（面无关，各 profile 同一条）。
fn add_text_scan_capability(capabilities: &mut Vec<String>, scan: bool) {
    let cap = ace_av_core::contract::TEXT_SCAN_CAPABILITY;
    if scan && !capabilities.iter().any(|value| value == cap) {
        capabilities.push(cap.to_owned());
    }
}

/// The required capability list plus the text-scan capability the HIR actually uses.
/// PLAN-1163 (T-03): the checked module's MIR capability list — the one
/// source the whole-module lowering seeds units with. Public so the
/// native language lane can seed its per-function units identically
/// (console/1 and text-scan requirements included).
pub fn base_capabilities(checked: &CheckedModule) -> Vec<String> {
    let scan = checked
        .bundle()
        .modules
        .iter()
        .any(|module| has_text_scan(module.defs.iter().map(|def| &def.kind)));
    let mut capabilities = checked.required_capabilities().to_vec();
    add_text_scan_capability(&mut capabilities, scan);
    capabilities
}

fn method_mir_name_reserved(
    module: &hir::Module,
    record: hir::TypeId,
    method_name: &str,
    metadata: &mut Option<UnitMetadata<'_>>,
) -> Result<String, AdapterError> {
    let rec_name = module
        .types
        .get(record.0 as usize)
        .map(|t| t.id_text.strip_prefix("t_rec_").unwrap_or(&t.id_text))
        .ok_or_else(|| {
            AdapterError::inv(
                "lower.method-owner",
                format!("method `{method_name}` references a missing owner type"),
            )
        })?;
    metadata_text(&["m.", rec_name, ".", method_name], metadata)
}

/// PLAN-881: the MIR-level name of any function-or-method def — free
/// functions keep their def id (`d_<name>`); methods take the
/// owner-based [`method_mir_name_reserved`]. This is the unit/import identity the
/// whole split/link/cache chain keys on.
///
/// A method's BARE name is recovered from its fi-indexed def id
/// (`d_f<fi>_<name>` — the digits end at the first `_`, the rest is the
/// identifier, underscores included): the HIR `name` field holds the
/// emitter's internal symbol (`sm_<Rec>_<name>`), which cannot be split
/// unambiguously.
pub fn mir_name_of_def(module: &hir::Module, di: usize) -> Result<String, AdapterError> {
    mir_name_of_def_reserved(module, di, &mut None)
}

fn mir_name_of_def_reserved(
    module: &hir::Module,
    di: usize,
    metadata: &mut Option<UnitMetadata<'_>>,
) -> Result<String, AdapterError> {
    match &module.defs[di].kind {
        hir::DefKind::Method { record, .. } => {
            let id = &module.defs[di].id_text;
            // PLAN-871 T-05: hand-authored HIR documents declare methods with
            // PLAIN ids (`method d_new … { name: "new" }`), while the source
            // adapter emits the fi-indexed `d_f<fi>_<name>` form. Both are
            // legal HIR input, so the bare name is recovered from whichever
            // id shape is present; only then does the owner-based method
            // identity apply (m.<Owner>.<name>).
            fn fi_shaped(id: &str) -> Option<&str> {
                let rest = id.strip_prefix("d_f")?;
                let digits = rest.chars().take_while(|c| c.is_ascii_digit()).count();
                if digits == 0 {
                    return None;
                }
                rest[digits..].strip_prefix('_').filter(|s| !s.is_empty())
            }
            let bare = fi_shaped(id)
                .or_else(|| id.strip_prefix("d_").filter(|s| !s.is_empty()))
                .ok_or_else(|| {
                    AdapterError::inv(
                        "lower.method-owner",
                        format!("method def id `{id}` is neither `d_f<fi>_<name>` nor `d_<name>`"),
                    )
                })?;
            method_mir_name_reserved(module, *record, bare, metadata)
        }
        _ => metadata_text(&[&module.defs[di].id_text], metadata),
    }
}

/// Lower a checked scalar/core module to an unchecked MIR module with
/// `entry_name` selected as the entry (zero-param i32 per the frozen entry
/// contract — enforced by `verify_mir`, not here).
pub fn lower_checked(
    checked: &CheckedModule,
    entry_name: &str,
    source_snapshot: u64,
) -> Result<MirModule, AdapterError> {
    // PLAN-862: the entry-unit domain lowers through THIS scalar path — the
    // compute surface is identical, the additions are the Unit result type
    // and the entry-kind declaration.
    let entry_unit = match checked.domain() {
        hir::HirDomain::Scalar | hir::HirDomain::Core => false,
        hir::HirDomain::EntryUnit => true,
        other => {
            return Err(AdapterError::uns(
                "lower.domain",
                format!(
                    "HIR domain `{}` is outside the av.core-i32/1 / av.entry-unit/1 profiles",
                    other.as_str()
                ),
            ));
        }
    };
    if checked.bundle().modules.len() != 1 {
        return Err(AdapterError::uns(
            "lower.modules",
            format!(
                "expected exactly one module, found {} (multi-module lowering is future work)",
                checked.bundle().modules.len()
            ),
        ));
    }
    let module = &checked.bundle().modules[0];
    let owner = OwnerScope {
        schema: if entry_unit {
            ace_av_core::contract::MIR_ENTRY_UNIT_SCHEMA.to_string()
        } else {
            ace_av_core::contract::MIR_SCHEMA.to_string()
        },
        module: module.id_text.clone(),
    };
    let mut out = if entry_unit {
        MirModule::new_entry_unit(owner)
    } else {
        MirModule::new(owner)
    };
    out.capabilities = base_capabilities(checked);

    // Pass 1: scan defs — intern imports and fix function indices before any
    // body lowers (calls may reference later defs).
    let mut def_map: BTreeMap<u32, CalleeRef> = BTreeMap::new();
    let mut fn_order: Vec<(u32, hir::TypeId, hir::BodyId, String)> = Vec::new();
    let mut next_fn_idx: u32 = 0;
    for (di, d) in module.defs.iter().enumerate() {
        match &d.kind {
            hir::DefKind::Foreign { .. } => continue,
            hir::DefKind::Function { ty, body, .. } => {
                def_map.insert(di as u32, CalleeRef::Func(next_fn_idx));
                next_fn_idx += 1;
                // MIR units are named by the def id (the entry contract's
                // textual id, e.g. `d_main`); the declared name is a
                // frontend-internal symbol.
                fn_order.push((di as u32, *ty, *body, d.id_text.clone()));
            }
            hir::DefKind::Method { .. } => {
                return Err(AdapterError::uns(
                    "lower.method",
                    "type-bound methods belong to the record domain, outside the av profile"
                        .to_string(),
                ));
            }
            hir::DefKind::Intrinsic { symbol, effect, ty } => {
                if symbol != "hir.test.mark_a" && symbol != "hir.test.mark_b" {
                    // PLAN-968: scheduler intrinsics ride the same import
                    // seam; the call sites rewrite them to SCHED ops.
                    // Console spellings become host imports in scheduler
                    // modules (task-handler stdout).
                    if symbol.starts_with("__sched_") {
                        // accepted below via the shared import path
                    } else if symbol.starts_with("auto.platform.") {
                        // PLAN-973: system-library platform primitives on
                        // the packages-aggregates lane — the frozen op
                        // table owns signature/capability; call sites
                        // lower to PlatformCall.
                        let h = ace_av_core::platform_io::declaration(
                            symbol,
                            owned_fn_sig_for_def(
                                module,
                                di as u32,
                                *ty,
                                &mut out,
                                &BTreeMap::new(),
                            )?,
                        )
                        .map_err(|e| AdapterError::inv(e.code, e.message))?;
                        out.host_imports.push(h);
                        // The call sites find the platform import by
                        // symbol; the def itself needs no CalleeRef.
                        continue;
                    } else if symbol.starts_with("auto.console.")
                        && module.defs.iter().any(|d| {
                            matches!(&d.kind, hir::DefKind::Intrinsic { symbol: s, .. }
                                if s.starts_with("__sched_"))
                        })
                    {
                        let h = ace_av_core::host::declaration(
                            symbol,
                            owned_fn_sig_for_def(
                                module,
                                di as u32,
                                *ty,
                                &mut out,
                                &BTreeMap::new(),
                            )?,
                        )
                        .map_err(|e| AdapterError::inv(e.code, e.message))?;
                        out.host_imports.push(h);
                        // The call sites find the host import by symbol;
                        // the def itself needs no CalleeRef.
                        continue;
                    } else {
                        return Err(AdapterError::uns(
                            "lower.intrinsic",
                            format!("intrinsic `{}` is not in the av profile", symbol),
                        ));
                    }
                }
                let sig = fn_type_index(
                    *ty,
                    module,
                    &mut out,
                    false,
                    &mut std::collections::BTreeMap::new(),
                    &mut std::collections::BTreeSet::new(),
                )?;
                let idx = out.intern_import(MirImport {
                    symbol: symbol.clone(),
                    effect: match effect {
                        hir::Effect::Observable => Effect::Observable,
                        hir::Effect::Pure => Effect::Pure,
                    },
                    sig,
                    env: None,
                });
                def_map.insert(di as u32, CalleeRef::Import(idx));
            }
        }
    }

    // Pass 2: lower bodies.
    let mut entry_idx: Option<u32> = None;
    for (di, ty, body_id, name) in fn_order {
        let sig = fn_type_index(
            ty,
            module,
            &mut out,
            false,
            &mut BTreeMap::new(),
            &mut std::collections::BTreeSet::new(),
        )?;
        if name == entry_name {
            entry_idx = Some(out.funcs.len() as u32);
        }
        let mir_fn = lower_function(
            module,
            &mut out,
            di,
            body_id,
            sig,
            source_snapshot,
            &def_map,
            name.clone(),
            false,
            false,
            &BTreeMap::new(),
        )?;
        out.funcs.push(mir_fn);
    }
    let entry = entry_idx.ok_or_else(|| {
        AdapterError::inv(
            "lower.entry",
            format!("no function named `{}` in module", entry_name),
        )
    })?;
    out.entry = entry;
    // PLAN-862: the entry KIND is read off the entry function's verified
    // signature (the source frontend already rejected every ambiguous
    // form). The wire carries the kind and `verify_mir` re-checks it against
    // this same signature — a hand-edited kind is a controlled rejection.
    if entry_unit {
        let entry_sig = out
            .sig_of(out.funcs[entry as usize].sig)
            .cloned()
            .ok_or_else(|| {
                AdapterError::inv(
                    "lower.entry-sig",
                    "the entry does not reference a function type".to_string(),
                )
            })?;
        out.entry_kind = Some(match out.types.get(entry_sig.result as usize) {
            Some(ace_av_core::mir::MirType::Unit) => ace_av_core::mir::EntryKind::Unit,
            _ => ace_av_core::mir::EntryKind::Int,
        });
    }
    Ok(out)
}

/// Lower a CHECKED record-domain module to an unchecked data-profile
/// (`av.data/1`) MIR module (PLAN-820, contract-decision §7). The surface:
/// free functions (type-bound methods incl. `static fn` are explicitly
/// unsupported in this first cut), i32/bool arithmetic, nominal records
/// with named/positional construction (source-order evaluation, then the
/// binding map projects into declaration order for AGGREGATE), field-path
/// reads (rvalue copies) and writes (root-local structural rebuild), whole
/// record copies (let/assign/param/return), and free-function calls with
/// record params/results. The result must still pass `verify_mir` — the
/// adapter grants nothing; wide scalars never appear here (the record
/// source front door has no wide-scalar syntax).
pub fn lower_checked_data(
    checked: &CheckedModule,
    entry_name: &str,
    source_snapshot: u64,
) -> Result<MirModule, AdapterError> {
    match checked.domain() {
        hir::HirDomain::Record => {}
        other => {
            return Err(AdapterError::uns(
                "lower.domain",
                format!(
                    "HIR domain `{}` is outside the av.data/1 profile (expected record)",
                    other.as_str()
                ),
            ));
        }
    }
    if checked.bundle().modules.len() != 1 {
        return Err(AdapterError::uns(
            "lower.modules",
            format!(
                "expected exactly one module, found {}",
                checked.bundle().modules.len()
            ),
        ));
    }
    let module = &checked.bundle().modules[0];
    let owner = OwnerScope {
        schema: ace_av_core::contract::MIR_DATA_SCHEMA.to_string(),
        module: module.id_text.clone(),
    };
    let mut out = MirModule::new_data(owner);
    out.capabilities = base_capabilities(checked);

    // Pass 1: defs — intrinsics/imports and function indices first.
    let mut def_map: BTreeMap<u32, CalleeRef> = BTreeMap::new();
    let mut fn_order: Vec<(u32, hir::TypeId, hir::BodyId, String)> = Vec::new();
    let mut next_fn_idx: u32 = 0;
    for (di, d) in module.defs.iter().enumerate() {
        match &d.kind {
            hir::DefKind::Foreign { .. } => continue,
            hir::DefKind::Function { ty, body, .. } => {
                def_map.insert(di as u32, CalleeRef::Func(next_fn_idx));
                next_fn_idx += 1;
                fn_order.push((di as u32, *ty, *body, d.id_text.clone()));
            }
            // PLAN-881: record-domain methods lower as ordinary MIR
            // functions — a view method's receiver is ALREADY the HIR
            // signature's params[0] (a read-only record view) and a
            // static method carries no receiver, so the call structure
            // needs no second runtime. The owner-based `m.<Rec>.<name>`
            // keeps unit/cache identity stable under def reordering.
            hir::DefKind::Method { ty, body, .. } => {
                def_map.insert(di as u32, CalleeRef::Func(next_fn_idx));
                next_fn_idx += 1;
                fn_order.push((di as u32, *ty, *body, mir_name_of_def(module, di)?));
            }
            hir::DefKind::Intrinsic { symbol, effect, ty } => {
                if symbol != "hir.test.mark_a" && symbol != "hir.test.mark_b" {
                    // PLAN-968: scheduler intrinsics ride the same import
                    // seam; the call sites rewrite them to SCHED ops.
                    // Console spellings become host imports in scheduler
                    // modules (task-handler stdout).
                    if symbol.starts_with("__sched_") {
                        // accepted below via the shared import path
                    } else if symbol.starts_with("auto.console.")
                        && module.defs.iter().any(|d| {
                            matches!(&d.kind, hir::DefKind::Intrinsic { symbol: s, .. }
                                if s.starts_with("__sched_"))
                        })
                    {
                        let h = ace_av_core::host::declaration(
                            symbol,
                            owned_fn_sig_for_def(
                                module,
                                di as u32,
                                *ty,
                                &mut out,
                                &BTreeMap::new(),
                            )?,
                        )
                        .map_err(|e| AdapterError::inv(e.code, e.message))?;
                        out.host_imports.push(h);
                        // The call sites find the host import by symbol;
                        // the def itself needs no CalleeRef.
                        continue;
                    } else {
                        return Err(AdapterError::uns(
                            "lower.intrinsic",
                            format!("intrinsic `{}` is not in the av profile", symbol),
                        ));
                    }
                }
                let sig = fn_type_index(
                    *ty,
                    module,
                    &mut out,
                    true,
                    &mut BTreeMap::new(),
                    &mut std::collections::BTreeSet::new(),
                )?;
                let idx = out.intern_import(MirImport {
                    symbol: symbol.clone(),
                    effect: match effect {
                        hir::Effect::Observable => Effect::Observable,
                        hir::Effect::Pure => Effect::Pure,
                    },
                    sig,
                    env: None,
                });
                def_map.insert(di as u32, CalleeRef::Import(idx));
            }
        }
    }

    // Pass 2: lower bodies with the data surface (PLAN-881 V-09:
    // mut-record params wrap the result in the by-value t_MutRet ABI).
    let mut entry_idx: Option<u32> = None;
    for (di, ty, body_id, name) in fn_order {
        let sig = data_fn_sig_for_def(module, di, ty, &mut out, &BTreeMap::new())?;
        if name == entry_name {
            entry_idx = Some(out.funcs.len() as u32);
        }
        let mir_fn = lower_function(
            module,
            &mut out,
            di,
            body_id,
            sig,
            source_snapshot,
            &def_map,
            name.clone(),
            true,
            false,
            &BTreeMap::new(),
        )?;
        out.funcs.push(mir_fn);
    }
    let entry = entry_idx.ok_or_else(|| {
        AdapterError::inv(
            "lower.entry",
            format!("no function named `{}` in module", entry_name),
        )
    })?;
    out.entry = entry;
    Ok(out)
}

/// PLAN-821: lower a CHECKED text-record (or text) bundle to the
/// `av.owned/1` profile (contract-decision §7). The source path keeps its
/// 774/782 `verify.*` diagnostics at the front door — this adapter only
/// consumes the checked module; `verify_mir` re-admits everything (typed
/// fixtures share that single trust path).
/// Sentinel slot for unit-typed expression results (PLAN-864): the
/// collections surface's effect statements produce no value slot (Unit is
/// never a profile-4 operand). Consumers never read this sentinel — HIR
/// verify rejects unit values in every consuming position.
pub const NO_SLOT: SlotId = u32::MAX;

/// PLAN-864: the entry-unit surface's lowering for unit-typed bodies
/// returns a Unit-typed temp; the collections surface never materializes
/// one — `eval` statements discard. (Documented convention; no runtime
/// unit slots exist in profile 4.)
pub fn lower_checked_collections(
    checked: &CheckedModule,
    entry_name: &str,
    source_snapshot: u64,
) -> Result<MirModule, AdapterError> {
    lower_checked_collection_family(checked, entry_name, source_snapshot, false, false, false, &[])
}

/// PLAN-105 T-02（U03 真语料 013）：AGE 组件面的 collections lowering 变体——
/// 追加 `ac.age.elem-view.v1` 能力标记，放行「owned 元素整读/字段视图」的
/// place lowering（verify 侧已按 ElemView 裁决；此处只是让 lowering 与该
/// 裁决一致）。
pub fn lower_checked_collections_age_component(
    checked: &CheckedModule,
    entry_name: &str,
    source_snapshot: u64,
) -> Result<MirModule, AdapterError> {
    lower_checked_collection_family(
        checked,
        entry_name,
        source_snapshot,
        false,
        false,
        false,
        &[AGE_ELEM_VIEW_CAPABILITY],
    )
}

/// AGE 组件面元素视图能力标记（与 `av.collections/1` 组合使用）。
pub use ace_av_core::contract::AGE_ELEM_VIEW_CAPABILITY;

/// PLAN-865: lower a checked source-closures bundle to the frozen
/// av.closures/1 MIR profile. The instruction set and execution contract
/// remain the existing 823 closure contract.
pub fn lower_checked_closures(
    checked: &CheckedModule,
    entry_name: &str,
    source_snapshot: u64,
) -> Result<MirModule, AdapterError> {
    lower_checked_collection_family(checked, entry_name, source_snapshot, true, false, false, &[])
}

/// Lower checked ordinary Auto through the av.closures/1 wire family.
/// Record methods become ordinary functions under the owner-qualified
/// `m.<Rec>.<name>` unit, and additional instructions carry capabilities.
pub fn lower_checked_auto_language(
    checked: &CheckedModule,
    entry_name: &str,
    source_snapshot: u64,
) -> Result<MirModule, AdapterError> {
    lower_checked_collection_family(checked, entry_name, source_snapshot, true, true, false, &[])
}

fn is_age_graphics_import(symbol: &str, ac_file_identity: bool) -> bool {
    use ace_core::source::age_resources;

    age_resources::gfx_by_symbol(symbol).is_some()
        || (age_resources::by_symbol(symbol).is_some()
            && (ac_file_identity || symbol != age_resources::MODEL3D_GLB_SYMBOL))
}

fn lower_checked_collection_family(
    checked: &CheckedModule,
    entry_name: &str,
    source_snapshot: u64,
    closures_profile: bool,
    auto_language: bool,
    ac_file_identity: bool,
    extra_caps: &[&str],
) -> Result<MirModule, AdapterError> {
    match (checked.domain(), closures_profile) {
        (hir::HirDomain::Collections, false) | (hir::HirDomain::Closures, true) => {}
        other => {
            return Err(AdapterError::uns(
                "lower.domain",
                format!(
                    "HIR domain `{}` does not match the requested collections-family lowering",
                    other.0.as_str()
                ),
            ));
        }
    }
    if checked.bundle().modules.len() != 1 {
        return Err(AdapterError::uns(
            "lower.modules",
            format!(
                "expected exactly one module, found {}",
                checked.bundle().modules.len()
            ),
        ));
    }
    let module = &checked.bundle().modules[0];
    let owner = OwnerScope {
        schema: if closures_profile {
            ace_av_core::contract::MIR_CLOSURES_SCHEMA.to_string()
        } else {
            ace_av_core::contract::MIR_COLLECTIONS_SCHEMA.to_string()
        },
        module: module.id_text.clone(),
    };
    let mut out = if closures_profile {
        MirModule::new_closures(owner)
    } else {
        MirModule::new_collections(owner)
    };
    out.capabilities = base_capabilities(checked);
    for c in extra_caps {
        out.capabilities.push((*c).to_string());
    }
    // PLAN-1163 (T-03): the language-values capability also rides the
    // Nil-only face (the ordinary `null` value) — the native dynamic
    // value lane's suspension admission needs it, and Nil-only modules
    // otherwise carry no dynamic cell at all.
    if auto_language
        && module
            .types
            .iter()
            .any(|t| matches!(t.kind, hir::TypeKind::Dyn | hir::TypeKind::Nil))
    {
        out.capabilities
            .push(ace_av_core::contract::LANGUAGE_VALUES_CAPABILITY.to_owned());
    }
    // PLAN-110：按模块自身的 HIR 实况补文本扫描能力（上面先写了 required 清单）。
    add_text_scan_capability(&mut out.capabilities, has_text_scan(module.defs.iter().map(|def| &def.kind)));

    let mut def_map: BTreeMap<u32, CalleeRef> = BTreeMap::new();
    let mut fn_order: Vec<(u32, hir::TypeId, hir::BodyId, String)> = Vec::new();
    let mut next_fn_idx: u32 = 0;
    for (di, d) in module.defs.iter().enumerate() {
        match &d.kind {
            hir::DefKind::Foreign { .. } => continue,
            hir::DefKind::Function { ty, body, .. } => {
                def_map.insert(di as u32, CalleeRef::Func(next_fn_idx));
                next_fn_idx += 1;
                fn_order.push((di as u32, *ty, *body, d.id_text.clone()));
            }
            // PLAN-1080 (D-02): the ordinary Auto language face carries the
            // record-domain method shapes — methods lower as ordinary MIR
            // functions under the owner-based `m.<Rec>.<name>` unit name
            // (same rule `lower_checked_data` freezes for PLAN-881); the
            // frozen narrow collections-family profiles keep the rejection.
            hir::DefKind::Method { ty, body, .. } if auto_language => {
                def_map.insert(di as u32, CalleeRef::Func(next_fn_idx));
                next_fn_idx += 1;
                fn_order.push((di as u32, *ty, *body, mir_name_of_def(module, di)?));
            }
            hir::DefKind::Method { .. } => {
                return Err(AdapterError::uns(
                    "lower.method",
                    "type-bound methods are outside the av.collections/1 surface".to_string(),
                ));
            }
            hir::DefKind::Intrinsic { symbol, effect, ty } => {
                // PLAN-968: the scheduler intrinsics ride the collections-
                // family def path as imports; console spellings become
                // host imports (task-handler stdout). Everything else
                // keeps the historical rejection.
                // PLAN-1026: the py encoding intrinsics (the reconstruction
                // pair and the PLAN-1129 bit-pattern readers) — the call
                // sites emit their MIR directly; no CalleeRef.
                // PLAN-110：AGE 包面同样派生文本能力（grafted `text.at` 的函数体在
                // 消费单元里出现 `__ace_text_*` 内建时也要声明 `av.text.scan/1`）。
                if ace_core::source::adapter::text_scan_signature(symbol).is_some() {
                    let cap = if matches!(symbol.as_str(), "__ace_text_upper" | "__ace_text_lower") {
                        ace_av_core::contract::TEXT_CASE_CAPABILITY
                    } else {
                        ace_av_core::contract::TEXT_SCAN_CAPABILITY
                    };
                    if !out.capabilities.iter().any(|value| value == cap) {
                        out.capabilities.push(cap.into());
                    }
                    continue;
                }
                if ace_core::py_ops::is_py_lane_intrinsic(symbol) {
                    continue;
                }
                // PLAN-117（round-35）：`module.global.` cell 访问器在
                // collections 域同样放行——AGE 场景道的状态函数读全局 cell
                //（与 owned 面 PLAN-960 同一逻辑导入机制）。
                if (auto_language || !closures_profile)
                    && (symbol.starts_with("module.global.")
                        || matches!(symbol.as_str(), "hir.test.mark_a" | "hir.test.mark_b"))
                {
                    let sig = collections_fn_sig_for_def(module, di as u32, *ty, &mut out)?;
                    let idx = out.intern_import(MirImport {
                        symbol: symbol.clone(),
                        effect: match effect {
                            hir::Effect::Observable => Effect::Observable,
                            hir::Effect::Pure => Effect::Pure,
                        },
                        sig,
                        env: None,
                    });
                    def_map.insert(di as u32, CalleeRef::Import(idx));
                } else if auto_language && is_age_graphics_import(symbol, false) {
                    // Checked AGE aggregates share the constructor and
                    // metered host call lowering of the text-record family.
                    let sig = collections_fn_sig_for_def(module, di as u32, *ty, &mut out)?;
                    let import = out.intern_import(MirImport {
                        symbol: symbol.clone(),
                        effect: match effect {
                            hir::Effect::Observable => Effect::Observable,
                            hir::Effect::Pure => Effect::Pure,
                        },
                        sig,
                        env: None,
                    });
                    def_map.insert(di as u32, CalleeRef::Import(import));
                } else if ace_av_core::http_client::is_http_symbol(symbol) {
                    // PLAN-117（round-35 ②）：PLAN-1106 增量入口把 handler 体
                    // 内联进场景 state fn——http 效应随体进入 collections
                    // 车道。准入 = http 目录声明（与 owned 面同一 admission
                    // 表）；执行语义由调用侧 http 车道持有（collections
                    // 车道无 provider 时按既有 938 不变式具名 fail-closed）。
                    let sig = collections_fn_sig_for_def(module, di as u32, *ty, &mut out)?;
                    let h = ace_av_core::http_client::declaration(symbol, sig)
                        .map_err(|e| AdapterError::inv(e.code, e.message))?;
                    out.host_imports.push(h);
                    def_map.insert(di as u32, CalleeRef::Import(out.imports.len() as u32));
                    out.imports.push(MirImport {
                        symbol: symbol.clone(),
                        effect: Effect::Observable,
                        sig,
                        env: None,
                    });
                    if !out.capabilities.iter().any(|value| value == "http.client/1") {
                        out.capabilities.push("http.client/1".into());
                    }
                } else if ace_av_core::json_value::is_json_symbol(symbol)
                    || symbol == ace_av_core::widget_identity::SYMBOL
                    || symbol == ace_av_core::math_value::SYMBOL
                    || ace_av_core::widget_host::is_widget_host_symbol(symbol)
                    || ace_av_core::shell_host::is_shell_symbol(symbol)
                {
                    // PLAN-117（round-35 ②）：json 值原语随内联体进入
                    // collections 车道——同 http：目录声明 + PlatformCall
                    // 归入 json 族 host imports（线族门已按 json 族放行）。
                    let (h, sig) = if symbol == ace_av_core::widget_identity::SYMBOL {
                        let sig = collections_fn_sig_for_def(module, di as u32, *ty, &mut out)?;
                        (ace_av_core::widget_identity::declaration(sig), sig)
                    } else if symbol == ace_av_core::math_value::SYMBOL {
                        let sig = collections_fn_sig_for_def(module, di as u32, *ty, &mut out)?;
                        (ace_av_core::math_value::declaration(sig), sig)
                    } else if ace_av_core::widget_host::is_widget_host_symbol(symbol) {
                        let sig = widget_host_fn_sig_for_def(module, *ty, &mut out, false)?;
                        let h = ace_av_core::widget_host::declaration(symbol, sig)
                            .map_err(|e| AdapterError::inv(e.code, e.message))?;
                        (h, sig)
                    } else if ace_av_core::shell_host::is_shell_symbol(symbol) {
                        // PLAN-1150：Shell 宿主内建同律（collections 表下的签名）。
                        let sig = widget_host_fn_sig_for_def(module, *ty, &mut out, false)?;
                        let h = ace_av_core::shell_host::declaration(symbol, sig)
                            .map_err(|e| AdapterError::inv(e.code, e.message))?;
                        (h, sig)
                    } else {
                        let sig = collections_fn_sig_for_def(module, di as u32, *ty, &mut out)?;
                        let h = ace_av_core::json_value::declaration(symbol, sig)
                            .map_err(|e| AdapterError::inv(e.code, e.message))?;
                        (h, sig)
                    };
                    if !out.capabilities.contains(&h.capability) {
                        out.capabilities.push(h.capability.clone());
                    }
                    out.host_imports.push(h);
                    def_map.insert(di as u32, CalleeRef::Import(out.imports.len() as u32));
                    out.imports.push(MirImport {
                        symbol: symbol.clone(),
                        effect: Effect::Observable,
                        sig,
                        env: None,
                    });
                } else if ac_file_identity
                    && (ace_core::source::age_resources::by_symbol(symbol).is_some()
                        || ace_core::source::age_resources::gfx_by_symbol(symbol).is_some())
                {
                    let sig = collections_fn_sig_for_def(module, di as u32, *ty, &mut out)?;
                    let index = out.intern_import(MirImport {
                        symbol: symbol.clone(),
                        effect: match effect {
                            hir::Effect::Observable => Effect::Observable,
                            hir::Effect::Pure => Effect::Pure,
                        },
                        sig,
                        env: None,
                    });
                    def_map.insert(di as u32, CalleeRef::Import(index));
                } else if symbol.starts_with("__sched_") {
                    let sig = collections_fn_sig_for_def(module, di as u32, *ty, &mut out)?;
                    let idx = out.intern_import(MirImport {
                        symbol: symbol.clone(),
                        effect: match effect {
                            hir::Effect::Observable => Effect::Observable,
                            hir::Effect::Pure => Effect::Pure,
                        },
                        sig,
                        env: None,
                    });
                    def_map.insert(di as u32, CalleeRef::Import(idx));
                } else if symbol.starts_with("auto.console.") {
                    // PLAN-968/1026 historically admitted console print
                    // intrinsics for the scheduler/py lanes only; PLAN-982
                    // (Q-982-2 step 2) makes the collections-family admission
                    // general — the sys script lane's plain aggregates app
                    // faces carry print/eprint/say. The host-import
                    // declaration carries the stream capability and run-time
                    // admission stays the authority.
                    let sig =
                        owned_fn_sig_for_def(module, di as u32, *ty, &mut out, &BTreeMap::new())?;
                    let h = ace_av_core::host::declaration(symbol, sig)
                        .map_err(|e| AdapterError::inv(e.code, e.message))?;
                    out.host_imports.push(h);
                    // The console call sites find the host import by
                    // symbol; no CalleeRef entry is needed.
                } else if symbol.starts_with("auto.platform.") {
                    // PLAN-973: system-library platform primitives on the
                    // packages-aggregates lane — the frozen op table owns
                    // the signature/capability contract; call sites lower
                    // to PlatformCall via the host-import-by-symbol path.
                    let h = ace_av_core::platform_io::declaration(
                        symbol,
                        owned_fn_sig_for_def(module, di as u32, *ty, &mut out, &BTreeMap::new())?,
                    )
                    .map_err(|e| AdapterError::inv(e.code, e.message))?;
                    out.host_imports.push(h);
                    // The call sites find the platform import by symbol;
                    // no CalleeRef entry is needed.
                } else {
                    return Err(AdapterError::uns(
                        "lower.intrinsic",
                        format!(
                            "intrinsics are outside the av.collections/1 surface: {symbol}"
                        ),
                    ));
                }
            }
        }
    }

    let mut entry_idx: Option<u32> = None;
    let entry_ids = [entry_name.to_string(), format!("d_{entry_name}")];
    for (di, ty, body_id, name) in fn_order {
        // Collections functions: zero-param i32 (the frozen entry contract);
        // ordinary signatures map through the collections type tables.
        let sig = collections_fn_sig_for_def(module, di, ty, &mut out)?;
        if entry_ids.contains(&name) {
            entry_idx = Some(out.funcs.len() as u32);
        }
        let mir_fn = lower_function_with_emission(
            module,
            &mut out,
            di,
            body_id,
            sig,
            source_snapshot,
            &def_map,
            name.clone(),
            false,
            true,
            &BTreeMap::new(),
            &ModuleScanFacts,
            None,
            auto_language,
            false,
        )?;
        out.funcs.push(mir_fn);
    }
    let entry = entry_idx.ok_or_else(|| {
        AdapterError::inv(
            "lower.entry",
            format!("no function named `{}` in module", entry_name),
        )
    })?;
    out.entry = entry;
    Ok(out)
}

/// PLAN-864: lower ONE function of a checked collections bundle into a
/// self-contained collections single-function unit (the 828-style session
/// seam; callees ride `fn:<name>` imports exactly as the owned units do).
pub fn lower_function_collections_unit(
    bundle: &hir::Bundle,
    def_id_text: &str,
    capabilities: &[String],
    source_snapshot: u64,
) -> Result<MirModule, AdapterError> {
    match bundle.domain {
        hir::HirDomain::Collections => {}
        other => {
            return Err(AdapterError::uns(
                "lower.domain",
                format!(
                    "HIR domain `{}` is outside the av.collections/1 profile",
                    other.as_str()
                ),
            ));
        }
    }
    if bundle.modules.len() != 1 {
        return Err(AdapterError::uns(
            "lower.modules",
            format!(
                "expected exactly one module, found {}",
                bundle.modules.len()
            ),
        ));
    }
    let module = &bundle.modules[0];
    let owner = OwnerScope {
        schema: ace_av_core::contract::MIR_COLLECTIONS_SCHEMA.to_string(),
        module: module.id_text.clone(),
    };
    let mut out = MirModule::collections_unit(owner);
    out.capabilities = capabilities.to_vec();

    let mut def_map: BTreeMap<u32, CalleeRef> = BTreeMap::new();
    let mut target: Option<(u32, hir::TypeId, hir::BodyId)> = None;
    let referenced_defs: BTreeSet<u32> = module
        .defs
        .iter()
        .find(|d| d.id_text == def_id_text)
        .and_then(|d| d.kind.fn_body())
        .and_then(|id| module.bodies.get(id.0 as usize))
        .map(|body| {
            body.exprs
                .iter()
                .filter_map(|e| {
                    if let hir::ExprKind::Call { callee, .. } = e.kind {
                        Some(callee.0)
                    } else {
                        None
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    for (di, d) in module.defs.iter().enumerate() {
        if let hir::DefKind::Function { ty, body, .. } = &d.kind {
            if d.id_text == def_id_text {
                // A self call is a real function import too. The old dummy
                // sentinel was indexed by call lowering and panicked. Avoid
                // adding unused imports to already-valid nonrecursive units.
                let recursive = referenced_defs.contains(&(di as u32));
                let import = if recursive {
                    let index = out.imports.len() as u32;
                    let sig = collections_fn_sig_for_def(module, di as u32, *ty, &mut out)?;
                    out.intern_import(MirImport {
                        symbol: format!("fn:{}", d.id_text),
                        effect: Effect::Pure,
                        sig,
                        env: None,
                    });
                    index
                } else {
                    next_import_dummy()
                };
                def_map.insert(di as u32, CalleeRef::Import(import));
                target = Some((di as u32, *ty, *body));
            } else if referenced_defs.contains(&(di as u32)) {
                let import_idx = out.imports.len() as u32;
                let sig_ty = collections_fn_sig_for_def(module, di as u32, *ty, &mut out)?;
                out.intern_import(MirImport {
                    symbol: format!("fn:{}", d.id_text),
                    effect: Effect::Pure,
                    sig: sig_ty,
                    env: None,
                });
                def_map.insert(di as u32, CalleeRef::Import(import_idx));
            }
        }
    }
    let Some((di, ty, body_id)) = target else {
        return Err(AdapterError::inv(
            "lower.entry",
            format!("no function named `{}` in module", def_id_text),
        ));
    };
    // The unit's import for the target itself resolves to func 0 after
    // linking — units lower with the target as Import(fn:<name>) and the
    // snapshot link binds it (F-828-R1-03).
    let sig = collections_fn_sig_for_def(module, di, ty, &mut out)?;
    let name = module.defs[di as usize].id_text.clone();
    let mir_fn = lower_function(
        module,
        &mut out,
        di,
        body_id,
        sig,
        source_snapshot,
        &def_map,
        name,
        false,
        true,
        &BTreeMap::new(),
    )?;
    out.funcs.push(mir_fn);
    out.entry = 0;
    Ok(out)
}

/// PLAN-865: lower one checked closure-source function to a standalone
/// closures-profile unit. Referenced functions are imports so the existing
/// ClosuresUpdateSession can carry and revise units independently; synthetic
/// closure bodies declare the same environment layout as their creator
/// imports. Unreferenced definitions are deliberately omitted from the unit's
/// import/type tables so their edits cannot invalidate this unit.
pub fn lower_function_closures_unit(
    bundle: &hir::Bundle,
    def_id_text: &str,
    capabilities: &[String],
    source_snapshot: u64,
) -> Result<MirModule, AdapterError> {
    lower_function_closures_unit_with(
        bundle,
        def_id_text,
        capabilities,
        source_snapshot,
        &ModuleScanFacts,
        false,
    )
}

/// PLAN-912 §5.2: lower ONE closures unit from a verifier-minted
/// single-function credential. The document (`bundle`) carries the target
/// body plus body-less scaffolds; every closure fact the body cannot see —
/// its own environment layout and cell flags, each creation site's callee
/// environment and operand kinds — comes from the credential's
/// [`ClosureBodyFacts`](ace_core::verify::ClosureBodyFacts), never from a scan
/// of other bodies. The credential must be FOR `def_id_text` (owner/domain
/// mismatch is a named rejection) and the lowered mapping is byte-identical
/// to the whole-module derivation for the same facts (no
/// `MIR_LOWERING_VERSION` bump: same rules, verified source).
pub fn lower_function_closures_unit_checked(
    bundle: &hir::Bundle,
    credential: &ace_core::verify::CheckedFunction,
    capabilities: &[String],
    source_snapshot: u64,
) -> Result<MirModule, AdapterError> {
    let checked = validate_checked_unit(bundle, credential, false)?;
    lower_function_closures_unit_with(
        bundle,
        credential.def_id_text(),
        capabilities,
        source_snapshot,
        &checked,
        false,
    )
}

/// Phase 3 (`SP3-A`, `PLAN-1312`): lower ONE checked Ordinary Auto unit
/// (free function or record/enum method) using a verifier-minted credential
/// (`verify_auto_language_function` / `verify_foreign_auto_language_function`).
pub fn lower_function_auto_unit_checked(
    bundle: &hir::Bundle,
    credential: &ace_core::verify::CheckedFunction,
    capabilities: &[String],
    source_snapshot: u64,
) -> Result<MirModule, AdapterError> {
    let checked = validate_checked_unit(bundle, credential, true)?;
    lower_function_closures_unit_with(
        bundle,
        credential.def_id_text(),
        capabilities,
        source_snapshot,
        &checked,
        true,
    )
}

/// Phase 3 (`SP3-A`, `PLAN-1312`): lower ONE checked AGE Auto/package unit
/// using a verifier-minted credential (`verify_auto_language_age_function`).
/// Applies the `av.dynamic/1` envelope matching [`lower_checked_age_package`].
pub fn lower_function_age_unit_checked(
    bundle: &hir::Bundle,
    credential: &ace_core::verify::CheckedFunction,
    capabilities: &[String],
    source_snapshot: u64,
) -> Result<MirModule, AdapterError> {
    let mut out = lower_function_auto_unit_checked(bundle, credential, capabilities, source_snapshot)?;
    out.owner.schema = ace_av_core::contract::MIR_DYNAMIC_SCHEMA.to_string();
    out.profile = ace_av_core::contract::AV_DYNAMIC_PROFILE.to_string();
    if !out
        .capabilities
        .iter()
        .any(|c| c == ace_av_core::contract::SHARED_COLLECTION_ARGS_CAPABILITY)
    {
        out.capabilities
            .push(ace_av_core::contract::SHARED_COLLECTION_ARGS_CAPABILITY.into());
    }
    if !out
        .capabilities
        .iter()
        .any(|c| c == ace_av_core::contract::LANGUAGE_VALUES_CAPABILITY)
        && !out.capabilities.iter().any(|c| c == AGE_ELEM_VIEW_CAPABILITY)
    {
        out.capabilities.push(AGE_ELEM_VIEW_CAPABILITY.into());
    }
    for function in &mut out.funcs {
        function.owner.schema.clone_from(&out.owner.schema);
    }
    Ok(out)
}

fn validate_checked_unit<'a>(
    bundle: &'a hir::Bundle,
    credential: &'a ace_core::verify::CheckedFunction,
    allow_methods: bool,
) -> Result<CheckedClosureFacts<'a>, AdapterError> {
    if credential.domain() != hir::HirDomain::Closures {
        return Err(AdapterError::uns(
            "lower.domain",
            format!(
                "credential domain `{}` is outside the av.closures/1 profile",
                credential.domain().as_str()
            ),
        ));
    }
    let Some(facts) = credential.closure_facts() else {
        return Err(AdapterError::inv(
            "lower.closure-facts",
            format!(
                "credential for `{}` carries no closure facts; use a closures/auto single-function verifier credential",
                credential.def_id_text()
            ),
        ));
    };
    let module = bundle.modules.first().ok_or_else(|| {
        AdapterError::uns("lower.modules", "expected exactly one module".to_string())
    })?;
    if module.id_text != credential.owner() {
        return Err(AdapterError::inv(
            "lower.closure-facts",
            format!(
                "credential owner `{}` is not this document's module `{}`",
                credential.owner(),
                module.id_text
            ),
        ));
    }
    let target = module
        .defs
        .iter()
        .find(|d| d.id_text == credential.def_id_text())
        .ok_or_else(|| {
            AdapterError::inv(
                "lower.entry",
                format!("no function named `{}` in module", credential.def_id_text()),
            )
        })?;
    let body_opt = match &target.kind {
        hir::DefKind::Function { body, .. } => Some(*body),
        hir::DefKind::Method { body, .. } if allow_methods => Some(*body),
        _ => None,
    };
    if let Some(body) = body_opt {
        let doc_body = module.bodies.get(body.0 as usize).ok_or_else(|| {
            AdapterError::inv("lower.body-ref", format!("body {} out of range", body.0))
        })?;
        if ace_core::collections_facts::body_content_digest(doc_body) != credential.body_digest() {
            return Err(AdapterError::inv(
                "lower.closure-facts",
                format!(
                    "document body of `{}` differs from the credential's verified body",
                    credential.def_id_text()
                ),
            ));
        }
    }
    Ok(CheckedClosureFacts {
        facts,
        target: credential.def_id_text().to_string(),
    })
}

/// One environment field as lowering consumes it (PLAN-912): HIR type, body
/// writability and the cell flag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EnvFieldFact {
    pub ty: hir::TypeUse,
    pub mutable: bool,
    pub cell: bool,
}

/// PLAN-912 §5.2: the closure facts lowering needs about a def — whether it
/// is a closure body and, if so, its environment fields in capture-index
/// order. The provider decides the trust model: [`ModuleScanFacts`] derives
/// them from the whole checked module (the cold truth path; every body is
/// real), [`CheckedClosureFacts`] reads them from a verifier-minted
/// single-function credential (a scoped document cannot see other bodies).
/// Lowering never computes them a third way.
pub trait ClosureFacts {
    fn env_of(
        &self,
        module: &hir::Module,
        def_index: u32,
    ) -> Result<Option<Vec<EnvFieldFact>>, AdapterError>;
}

// Diagnostics are confined to the caller's synchronous lowering pass. This
// layer does not depend on the native driver, a serializer, or process flags.
type ScanObserver = fn(&'static str, std::time::Duration, usize, usize);
thread_local! {
    static SCAN: std::cell::Cell<Option<ScanObserver>> = const { std::cell::Cell::new(None) };
}

/// Observe closure adapter scans on this thread only. The last two
/// arguments count visited definitions (or bodies) and expressions.
#[doc(hidden)]
pub fn observe_closure_scans<T>(observer: ScanObserver, work: impl FnOnce() -> T) -> T {
    struct Reset(Option<ScanObserver>);
    impl Drop for Reset {
        fn drop(&mut self) {
            SCAN.set(self.0);
        }
    }
    let _reset = Reset(SCAN.replace(Some(observer)));
    work()
}

#[inline]
fn scan_start() -> Option<(ScanObserver, std::time::Instant)> {
    SCAN.get().map(|record| (record, std::time::Instant::now()))
}

/// Whole-module derivation (PLAN-865/909 rules, unchanged): a def is a
/// closure body iff some body creates it; fields are its Capture locals in
/// index order; a field is a cell iff the (site-unique) creating site
/// captured it `Shared`, or `Move` with the body local declared mutable.
pub struct ModuleScanFacts;

impl ClosureFacts for ModuleScanFacts {
    fn env_of(
        &self,
        module: &hir::Module,
        def_index: u32,
    ) -> Result<Option<Vec<EnvFieldFact>>, AdapterError> {
        let scan = scan_start();
        let mut bodies = module.bodies.iter();
        let mut tail = 0;
        let site = bodies.find_map(|other| {
            let mut exprs = other.exprs.iter();
            let hit = exprs.find_map(|expr| match &expr.kind {
                hir::ExprKind::CreateClosure { callee, captures } if callee.0 == def_index => {
                    Some(captures)
                }
                _ => None,
            });
            if hit.is_some() {
                tail = exprs.len();
            }
            hit
        });
        if let Some((record, start)) = scan {
            // Use the iterators' actual stopping point. Keep the diagnostic
            // prefix sum out of both the scan time and the hot inner loop.
            let elapsed = start.elapsed();
            let n = module.bodies.len() - bodies.len();
            let expressions = module.bodies[..n]
                .iter()
                .map(|b| b.exprs.len())
                .sum::<usize>()
                - tail;
            record("env_scan", elapsed, n, expressions);
        }
        let Some(site) = site else {
            return Ok(None);
        };
        let def = module.defs.get(def_index as usize).ok_or_else(|| {
            AdapterError::inv(
                "lower.callee",
                format!("callee def {def_index} out of range"),
            )
        })?;
        let hir::DefKind::Function { body, .. } = &def.kind else {
            return Err(AdapterError::uns(
                "lower.function-kind",
                "closures source units currently require free functions only".to_string(),
            ));
        };
        let body = module.bodies.get(body.0 as usize).ok_or_else(|| {
            AdapterError::inv(
                "lower.body-ref",
                format!("closure body {} out of range", body.0),
            )
        })?;
        let mut captures: Vec<&hir::LocalDef> = body
            .locals
            .iter()
            .filter(|local| local.role == hir::LocalRole::Capture)
            .collect();
        captures.sort_by_key(|local| local.index);
        Ok(Some(
            captures
                .iter()
                .enumerate()
                .map(|(field, local)| EnvFieldFact {
                    ty: local.ty,
                    mutable: local.mutable,
                    // PLAN-964: an Object capture is the Rc share itself —
                    // never cell-wrapped (the object IS the shared cell).
                    cell: match site.get(field).map(|c| c.mode) {
                        Some(hir::CaptureMode::Shared) => true,
                        Some(hir::CaptureMode::Move) => {
                            local.mutable
                                && !matches!(
                                    local.ty,
                                    hir::TypeUse::Ref(tid)
                                        if matches!(
                                            module.types.get(tid.0 as usize).map(|t| &t.kind),
                                            Some(
                                                hir::TypeKind::Object { .. }
                                                | hir::TypeKind::ExternHandle { .. }
                                            )
                                        )
                                )
                        }
                        _ => false,
                    },
                })
                .collect(),
        ))
    }
}

/// Credential-backed facts (PLAN-912): the target's own env from
/// `facts.env`, a referenced callee's env from the creation site recorded in
/// `facts.sites`. Any other def is not a closure body as far as this unit
/// is concerned (the verifier already rejected direct calls to lambdas).
pub struct CheckedClosureFacts<'a> {
    pub facts: &'a ace_core::verify::ClosureBodyFacts,
    pub target: String,
}

impl ClosureFacts for CheckedClosureFacts<'_> {
    fn env_of(
        &self,
        module: &hir::Module,
        def_index: u32,
    ) -> Result<Option<Vec<EnvFieldFact>>, AdapterError> {
        let Some(def) = module.defs.get(def_index as usize) else {
            return Err(AdapterError::inv(
                "lower.callee",
                format!("callee def {def_index} out of range"),
            ));
        };
        let fields = if def.id_text == self.target {
            self.facts.env.as_ref()
        } else {
            self.facts
                .sites
                .iter()
                .find(|s| s.callee == def.id_text)
                .map(|s| &s.callee_env)
        };
        Ok(fields.map(|env| {
            env.iter()
                .map(|f| EnvFieldFact {
                    ty: f.ty,
                    mutable: f.mutable,
                    cell: f.cell,
                })
                .collect()
        }))
    }
}

/// PLAN-1170 (T-04): lower ONE `DefKind::Function` OR `DefKind::Method` def
/// of a checked module to a closures-profile unit — the native language
/// lane's per-function path. Additive over [`lower_function_closures_unit`]:
/// a method target lowers as an ordinary function under the owner-qualified
/// [`mir_name_of_def`] name (the whole-module language path's PLAN-1080
/// rule) and a referenced method binds as a `fn:<m.<Rec>.<name>>` import.
/// Function targets and every frozen caller keep byte-identical output
/// and the frozen credential path (`language = false`). `Ok(None)` = the def is
/// neither kind.
pub fn lower_def_closures_unit(
    bundle: &hir::Bundle,
    def_id_text: &str,
    capabilities: &[String],
    source_snapshot: u64,
) -> Result<Option<MirModule>, AdapterError> {
    let module = bundle.modules.first();
    let lowerable = module.is_some_and(|module| {
        module.defs.iter().any(|def| {
            def.id_text == def_id_text
                && matches!(
                    def.kind,
                    hir::DefKind::Function { .. } | hir::DefKind::Method { .. }
                )
        })
    });
    if !lowerable {
        return Ok(None);
    }
    lower_function_closures_unit_with(
        bundle,
        def_id_text,
        capabilities,
        source_snapshot,
        &ModuleScanFacts,
        true,
    )
    .map(Some)
}

fn lower_function_closures_unit_with(
    bundle: &hir::Bundle,
    def_id_text: &str,
    capabilities: &[String],
    source_snapshot: u64,
    facts: &dyn ClosureFacts,
    language: bool,
) -> Result<MirModule, AdapterError> {
    if bundle.domain != hir::HirDomain::Closures {
        return Err(AdapterError::uns(
            "lower.domain",
            format!(
                "HIR domain `{}` is outside the av.closures/1 profile",
                bundle.domain.as_str()
            ),
        ));
    }
    if bundle.modules.len() != 1 {
        return Err(AdapterError::uns(
            "lower.modules",
            format!(
                "expected exactly one module, found {}",
                bundle.modules.len()
            ),
        ));
    }
    let module = &bundle.modules[0];
    let owner = OwnerScope {
        schema: ace_av_core::contract::MIR_CLOSURES_SCHEMA.to_string(),
        module: module.id_text.clone(),
    };
    let mut out = MirModule::closures_unit(owner);
    out.capabilities = capabilities.to_vec();
    if language
        && module
            .types
            .iter()
            .any(|t| matches!(t.kind, hir::TypeKind::Dyn | hir::TypeKind::Nil))
        && !out
            .capabilities
            .iter()
            .any(|c| c == ace_av_core::contract::LANGUAGE_VALUES_CAPABILITY)
    {
        out.capabilities
            .push(ace_av_core::contract::LANGUAGE_VALUES_CAPABILITY.to_owned());
    }

    // PLAN-1163 (T-03): the ordinary-language bundle declares its
    // externals (print/… intrinsics) as module defs. The unit lowering
    // only needs the definitions its body actually references, and an
    // Intrinsic becomes a host import (the call site's host path handles
    // it) — so the whole-module scan admits functions and intrinsics,
    // while every other kind keeps the frozen rejection.
    let scan = scan_start();
    for (pos, def) in module.defs.iter().enumerate() {
        match def.kind {
            hir::DefKind::Function { .. } | hir::DefKind::Intrinsic { .. } => {}
            // PLAN-1170 (T-04): record language are ordinary units on the
            // language lane (the whole-module path's PLAN-1080 rule).
            hir::DefKind::Method { .. } | hir::DefKind::Foreign { .. } if language => {}
            _ => {
                if let Some((record, start)) = scan {
                    record("def_scan", start.elapsed(), pos + 1, 0);
                }
                return Err(AdapterError::uns(
                    "lower.function-kind",
                    "closures source units currently require free functions only".to_string(),
                ));
            }
        }
    }
    if let Some((record, start)) = scan {
        record("def_scan", start.elapsed(), module.defs.len(), 0);
    }
    let lookup = scan_start();
    let target = module
        .defs
        .iter()
        .enumerate()
        .find(|(_, def)| def.id_text == def_id_text);
    if let Some((record, start)) = lookup {
        let visits = target.map_or(module.defs.len(), |(i, _)| i + 1);
        record("def_lookup", start.elapsed(), visits, 0);
    }
    let Some((di, target_def)) = target else {
        return Err(AdapterError::inv(
            "lower.entry",
            format!("no function named `{}` in module", def_id_text),
        ));
    };
    let (ty, body, target_name) = match &target_def.kind {
        hir::DefKind::Function { ty, body, .. } => (*ty, *body, target_def.id_text.clone()),
        // PLAN-1170 (T-04): a method unit carries the owner-qualified
        // `m.<Rec>.<name>` name its callers import.
        hir::DefKind::Method { ty, body, .. } if language => {
            (*ty, *body, mir_name_of_def(module, di)?)
        }
        hir::DefKind::Method { .. } => {
            return Err(AdapterError::uns(
                "lower.function-kind",
                "closures source units currently require free functions only".to_string(),
            ))
        }
        _ => unreachable!("the function-kind check above covers every definition"),
    };
    let target_sig = collections_fn_sig_for_def(module, di as u32, ty, &mut out)?;
    let target_body = module.bodies.get(body.0 as usize).ok_or_else(|| {
        AdapterError::inv("lower.body-ref", format!("body {} out of range", body.0))
    })?;

    let mut referenced_defs = BTreeSet::new();
    for expr in &target_body.exprs {
        match &expr.kind {
            hir::ExprKind::Call { callee, .. } | hir::ExprKind::CreateClosure { callee, .. } => {
                referenced_defs.insert(callee.0);
            }
            _ => {}
        }
    }
    let mut def_map = BTreeMap::new();
    for def_index in referenced_defs {
        let def = module.defs.get(def_index as usize).ok_or_else(|| {
            AdapterError::inv(
                "lower.callee",
                format!("callee def {} out of range", def_index),
            )
        })?;
        match &def.kind {
            hir::DefKind::Function { ty, body, .. } => {
                let sig = collections_fn_sig_for_def(module, def_index, *ty, &mut out)?;
                let env = closures_env_for_def(module, def_index, *body, &mut out, facts)?;
                let import = out.intern_import(MirImport {
                    symbol: format!("fn:{}", def.id_text),
                    effect: Effect::Pure,
                    sig,
                    env,
                });
                def_map.insert(def_index, CalleeRef::Import(import));
            }
            // PLAN-1170 (T-04): a referenced method binds as a `fn:` import
            // under the same owner-qualified name its unit exports. A
            // method is never a closure body (no body creates it), so the
            // env declaration is `None` by the shared fact provider.
            hir::DefKind::Method { ty, body, .. } if language => {
                let sig = collections_fn_sig_for_def(module, def_index, *ty, &mut out)?;
                let env = closures_env_for_def(module, def_index, *body, &mut out, facts)?;
                let import = out.intern_import(MirImport {
                    symbol: format!("fn:{}", mir_name_of_def(module, def_index as usize)?),
                    effect: Effect::Pure,
                    sig,
                    env,
                });
                def_map.insert(def_index, CalleeRef::Import(import));
            }
            // PLAN-1163 (T-03): a referenced intrinsic becomes a host
            // import declaration — the call site's host path (HostCall /
            // PlatformCall) resolves it by symbol; no CalleeRef entry.
            // PLAN-1170 (T-04): on the language lane the text-scan
            // intrinsics lower to their own MIR at the call site
            // (`StrFind`/`StrTrim`/… — the whole-module path's rule); no
            // CalleeRef, no host declaration. The frozen callers
            // (`language = false`) keep the named host-table rejection.
            hir::DefKind::Foreign { .. } if language => {}
            hir::DefKind::Intrinsic { symbol, effect, ty } => {
                if let Some(_) = language
                    .then(|| ace_core::source::adapter::text_scan_signature(symbol))
                    .flatten()
                {
                    let cap = if matches!(symbol.as_str(), "__ace_text_upper" | "__ace_text_lower") {
                        ace_av_core::contract::TEXT_CASE_CAPABILITY
                    } else {
                        ace_av_core::contract::TEXT_SCAN_CAPABILITY
                    };
                    if !out.capabilities.iter().any(|value| value == cap) {
                        out.capabilities.push(cap.into());
                    }
                } else if language && ace_core::py_ops::is_py_lane_intrinsic(symbol) {
                } else if language
                    && (symbol.starts_with("module.global.")
                        || matches!(symbol.as_str(), "hir.test.mark_a" | "hir.test.mark_b"))
                {
                    let sig = collections_fn_sig_for_def(module, def_index, *ty, &mut out)?;
                    let idx = out.intern_import(MirImport {
                        symbol: symbol.clone(),
                        effect: match effect {
                            hir::Effect::Observable => Effect::Observable,
                            hir::Effect::Pure => Effect::Pure,
                        },
                        sig,
                        env: None,
                    });
                    def_map.insert(def_index, CalleeRef::Import(idx));
                } else {
                    closures_unit_declare_intrinsic(module, def_index, *ty, symbol, &mut out)?;
                }
            }
            _ => {
                return Err(AdapterError::uns(
                    "lower.function-kind",
                    "closures source units currently require free functions only".to_string(),
                ))
            }
        }
    }
    let function = lower_function_with_emission(
        module,
        &mut out,
        di as u32,
        body,
        target_sig,
        source_snapshot,
        &def_map,
        target_name,
        false,
        true,
        &BTreeMap::new(),
        facts,
        None,
        language,
        false,
    )?;
    out.funcs.push(function);
    out.entry = 0;
    Ok(out)
}

/// PLAN-1163 (T-03): the host-import declaration one referenced intrinsic
/// needs in a closures unit. Only the host-table spellings the call site
/// resolves by symbol are admitted; anything else stays a named rejection.
fn closures_unit_declare_intrinsic(
    module: &hir::Module,
    def_index: u32,
    ty: hir::TypeId,
    symbol: &str,
    out: &mut MirModule,
) -> Result<(), AdapterError> {
    if symbol.starts_with("auto.console.") {
        let sig = owned_fn_sig_for_def(module, def_index, ty, out, &BTreeMap::new())?;
        let h = ace_av_core::host::declaration(symbol, sig)
            .map_err(|e| AdapterError::inv(e.code, e.message))?;
        out.host_imports.push(h);
        return Ok(());
    }
    if symbol == ace_av_core::math_value::SYMBOL {
        let sig = owned_fn_sig_for_def(module, def_index, ty, out, &BTreeMap::new())?;
        out.host_imports.push(ace_av_core::math_value::declaration(sig));
        return Ok(());
    }
    if symbol.starts_with("auto.platform.")
        || ace_av_core::config_document::is_config_symbol(symbol)
        || ace_av_core::json_value::is_json_symbol(symbol)
        || symbol == ace_av_core::widget_identity::SYMBOL
        || ace_av_core::widget_host::is_widget_host_symbol(symbol)
        || ace_av_core::shell_host::is_shell_symbol(symbol)
    {
        let sig = owned_fn_sig_for_def(module, def_index, ty, out, &BTreeMap::new())?;
        let h = ace_av_core::platform_io::declaration(symbol, sig)
            .map_err(|e| AdapterError::inv(e.code, e.message))?;
        out.host_imports.push(h);
        return Ok(());
    }
    if symbol.starts_with("__sched_") {
        // The scheduler intrinsics are rewritten into SCHED_* operations at
        // call sites on the scheduler lane (PLAN-1067); the closures unit
        // lane keeps its named rejection until T-04 decides the wiring.
        return Err(AdapterError::uns(
            "lower.intrinsic",
            format!(
                "scheduler intrinsic `{symbol}` needs the native scheduler route, which this module cannot take (it carries closures or try/catch)"
            ),
        ));
    }
    Err(AdapterError::uns(
        "lower.intrinsic",
        format!("intrinsic `{symbol}` is outside the closures unit host table"),
    ))
}

/// The `fn:` import environment declaration of a referenced def: `None` for
/// a plain function, the env layout (cell fields as their List
/// representation) for a closure body. The fact provider is the ONE source
/// — the import declaration, the body's slot types and the creator's operand
/// shapes can never disagree.
fn closures_env_for_def(
    module: &hir::Module,
    def_index: u32,
    _body_id: hir::BodyId,
    out: &mut MirModule,
    facts: &dyn ClosureFacts,
) -> Result<Option<Vec<TypeIdx>>, AdapterError> {
    let Some(fields) = facts.env_of(module, def_index)? else {
        return Ok(None);
    };
    let mut memo = BTreeMap::new();
    let mut visiting = std::collections::BTreeSet::new();
    let env = fields
        .iter()
        .map(|field| {
            let ty = collections_type_idx_of(&field.ty, module, out, &mut memo, &mut visiting)?;
            // PLAN-909: a cell field is declared as its List representation.
            if field.cell {
                Ok(out.intern_type(MirType::List(ace_av_core::mir::ListTypeRef { elem: ty })))
            } else {
                Ok(ty)
            }
        })
        .collect::<Result<Vec<_>, AdapterError>>()?;
    Ok(Some(env))
}

fn next_import_dummy() -> ImportIdx {
    // placeholder index replaced by the real intern position below
    u32::MAX
}

/// Lower a widget-host intrinsic signature while keeping Unit-returning ops as `I32` in MIR
/// so collections/dynamic profiles never intern `MirType::Unit`.
fn widget_host_fn_sig_for_def(
    m: &hir::Module,
    ty: hir::TypeId,
    out: &mut MirModule,
    owned_lane: bool,
) -> Result<TypeIdx, AdapterError> {
    let Some(td) = m.types.get(ty.0 as usize) else {
        return Err(AdapterError::inv(
            "lower.type-ref",
            format!("widget host signature type {} out of range", ty.0),
        ));
    };
    let hir::TypeKind::Function(sig) = &td.kind else {
        return Err(AdapterError::inv(
            "lower.type-ref",
            "widget host signature is not a function type".to_string(),
        ));
    };
    let mut memo = BTreeMap::new();
    let mut visiting = std::collections::BTreeSet::new();
    let mut params = Vec::with_capacity(sig.params.len());
    for p in &sig.params {
        let idx = if owned_lane {
            owned_type_idx_of(p, m, out, &mut memo, &mut visiting)?
        } else {
            collections_type_idx_of(p, m, out, &mut memo, &mut visiting)?
        };
        params.push(idx);
    }
    let result = if matches!(sig.result, hir::TypeUse::Builtin(hir::BuiltinType::Unit)) {
        out.intern_type(MirType::I32)
    } else if owned_lane {
        owned_type_idx_of(&sig.result, m, out, &mut memo, &mut visiting)?
    } else {
        collections_type_idx_of(&sig.result, m, out, &mut memo, &mut visiting)?
    };
    Ok(out.intern_type(MirType::Fn(FnSig { params, result })))
}

/// PLAN-864: function signature type under the collections type tables.
fn collections_fn_sig_for_def(
    m: &hir::Module,
    def_index: u32,
    ty: hir::TypeId,
    out: &mut MirModule,
) -> Result<TypeIdx, AdapterError> {
    let Some(td) = m.types.get(ty.0 as usize) else {
        return Err(AdapterError::inv(
            "lower.type-ref",
            format!("def {} signature type out of range", def_index),
        ));
    };
    let hir::TypeKind::Function(sig) = &td.kind else {
        return Err(AdapterError::inv(
            "lower.type-ref",
            format!("def {} signature is not a function type", def_index),
        ));
    };
    let mut memo = BTreeMap::new();
    let mut visiting = std::collections::BTreeSet::new();
    let mut params = Vec::with_capacity(sig.params.len());
    let modes: Vec<_> = m
        .defs
        .get(def_index as usize)
        .and_then(|d| match d.kind {
            hir::DefKind::Function { body, .. } | hir::DefKind::Method { body, .. } => {
                m.bodies.get(body.0 as usize)
            }
            _ => None,
        })
        .map(|body| {
            body.locals
                .iter()
                .filter(|local| local.role == hir::LocalRole::Param)
                .map(|local| local.param_mode)
                .collect()
        })
        .unwrap_or_default();
    let mut param_mir_tys = Vec::with_capacity(sig.params.len());
    for (index, p) in sig.params.iter().enumerate() {
        let base = collections_type_idx_of(p, m, out, &mut memo, &mut visiting)?;
        param_mir_tys.push(base);
        // Match lower_function's existing param slot mapping. A plain
        // record parameter borrows, on both whole and per-function entries.
        let ty = match (
            modes.get(index).copied().unwrap_or(hir::ParamMode::View),
            out.types.get(base as usize),
        ) {
            (hir::ParamMode::View, Some(MirType::Record(record))) => {
                out.intern_type(MirType::RecordView(record.clone()))
            }
            _ => base,
        };
        params.push(ty);
    }
    let result = collections_type_idx_of(&sig.result, m, out, &mut memo, &mut visiting)?;
    let mut fields = Vec::new();
    // Unit has no storage and must never appear as a record field.
    if !matches!(out.types.get(result as usize), Some(MirType::Unit)) {
        fields.push(MirFieldDef {
            name: "f0".into(),
            ty: result,
        });
    }
    let mut has_mut_record = false;
    for (pi, (m_mode, base_ty)) in modes.iter().zip(param_mir_tys.iter()).enumerate() {
        if *m_mode != hir::ParamMode::MutBorrow {
            continue;
        }
        if matches!(out.types.get(*base_ty as usize), Some(MirType::Record(_))) {
            has_mut_record = true;
            fields.push(MirFieldDef {
                // The exception write-back path pairs every wb field with
                // the caller's actual argument at this positional index.
                name: format!("wb_p{pi}"),
                ty: *base_ty,
            });
        }
    }
    if !has_mut_record {
        return Ok(out.intern_type(MirType::Fn(FnSig { params, result })));
    }
    let wrapper = out.intern_type(MirType::Record(RecordTypeRef {
        owner_module: m.id_text.clone(),
        name: format!(
            "t_MutRet_{}",
            mir_name_of_def(m, def_index as usize)
                .map(|n| n.strip_prefix("d_").unwrap_or(&n).to_string())
                .unwrap_or_else(|_| "fn".into())
        ),
        fields,
    }));
    Ok(out.intern_type(MirType::Fn(FnSig {
        params,
        result: wrapper,
    })))
}

/// PLAN-960: the global cell index for `name` in `out` (registered on first
/// reference; the cell type is the accessor's declared value type).
/// PLAN-981 B-W1（IF-981-PROOF-AV）：全局 cell 的**拥有**类型——record 值经
/// 借用视图进入 setter（verify 的记录实参纪律），cell 恒存 owned record：
/// `RecordView(r)` 归一到 `Record(r)`（运行时同构；读出侧 dst 由访问子
/// 签名裁定 owned/view）。
fn global_cell_ty(out: &mut MirModule, ty: TypeIdx) -> TypeIdx {
    if let Some(MirType::RecordView(r)) = out.types.get(ty as usize).cloned() {
        out.intern_type(MirType::Record(r))
    } else {
        ty
    }
}

fn global_cell_index(out: &mut MirModule, name: &str, ty: TypeIdx) -> u32 {
    if let Some(i) = out.globals.iter().position(|g| g.name == name) {
        return i as u32;
    }
    out.globals.push(ace_av_core::mir::MirGlobal {
        name: name.to_string(),
        ty,
        mutable: true,
    });
    (out.globals.len() - 1) as u32
}

/// PLAN-960: owned-domain lowering with the module init functions recorded
/// (by function name, dependency order) so the linked program runs them
/// once per generation before the entry.
pub fn lower_checked_owned_with_init(
    checked: &CheckedModule,
    entry_name: &str,
    source_snapshot: u64,
    init_names: &[String],
) -> Result<MirModule, AdapterError> {
    let mut out = lower_checked_owned(checked, entry_name, source_snapshot)?;
    append_init_chain(&mut out, init_names)?;
    Ok(out)
}

/// Lower the AC state-root package with its file-identity host imports.
pub fn lower_checked_ac_package_with_init(
    checked: &CheckedModule,
    entry_name: &str,
    source_snapshot: u64,
    init_names: &[String],
) -> Result<MirModule, AdapterError> {
    let mut out = lower_checked_owned_module(checked, entry_name, source_snapshot, false, true)?;
    append_init_chain(&mut out, init_names)?;
    Ok(out)
}

/// PLAN-946（T-02）：aggregates packages 线的 AV 降落——closures-superset
/// 家族域（与 `lower_checked_closures` 同域，962 aggregates 经此家族）+
/// 包模块 init 链（镜像 `lower_checked_owned_with_init` 的拼装）。
pub fn lower_checked_closures_with_init(
    checked: &CheckedModule,
    entry_name: &str,
    source_snapshot: u64,
    init_names: &[String],
) -> Result<MirModule, AdapterError> {
    let mut out = lower_checked_closures(checked, entry_name, source_snapshot)?;
    append_init_chain(&mut out, init_names)?;
    Ok(out)
}

pub fn lower_checked_auto_language_with_init(
    checked: &CheckedModule,
    entry_name: &str,
    source_snapshot: u64,
    init_names: &[String],
) -> Result<MirModule, AdapterError> {
    let mut out = lower_checked_auto_language(checked, entry_name, source_snapshot)?;
    append_init_chain(&mut out, init_names)?;
    Ok(out)
}

/// Lower a checked AC package that combines file identities with ordinary Auto values.
pub fn lower_checked_ac_auto_package_with_init(
    checked: &CheckedModule,
    entry_name: &str,
    source_snapshot: u64,
    init_names: &[String],
) -> Result<MirModule, AdapterError> {
    let mut out =
        lower_checked_collection_family(checked, entry_name, source_snapshot, true, true, true, &[])?;
    append_init_chain(&mut out, init_names)?;
    Ok(out)
}

fn append_init_chain(out: &mut MirModule, init_names: &[String]) -> Result<(), AdapterError> {
    for name in init_names {
        let idx = out
            .funcs
            .iter()
            .position(|f| f.name == *name)
            .ok_or_else(|| {
                AdapterError::inv("lower.init", format!("init function `{name}` missing"))
            })?;
        out.init.push(idx as u32);
    }
    Ok(())
}

fn append_checked_module_inits(
    checked: &CheckedModule,
    out: &mut MirModule,
) -> Result<(), AdapterError> {
    if let Some(plan) = checked.module_globals() {
        let init_names: Vec<String> = plan
            .init_fns
            .iter()
            .map(|s| format!("d_{s}"))
            .filter(|name| out.funcs.iter().any(|f| f.name == *name))
            .collect();
        append_init_chain(out, &init_names)?;
    }
    Ok(())
}

pub fn lower_checked_owned(
    checked: &CheckedModule,
    entry_name: &str,
    source_snapshot: u64,
) -> Result<MirModule, AdapterError> {
    lower_checked_owned_module(checked, entry_name, source_snapshot, false, false)
}

/// Lower an already checked AGE package with its authored text display surface.
pub fn lower_checked_age_package(
    checked: &CheckedModule,
    entry_name: &str,
    source_snapshot: u64,
) -> Result<MirModule, AdapterError> {
    if checked.domain() == hir::HirDomain::Closures
        && checked.required_capabilities().iter().any(|cap| cap == "av.aggregates/1")
    {
        // The dynamic wire contract supports collection instructions together
        // with the owned-text result used by the package's view observations.
        // Its MIR and ABC admission still check the entire result.
        let mut out = lower_checked_auto_language(checked, entry_name, source_snapshot)?;
        out.owner.schema = ace_av_core::contract::MIR_DYNAMIC_SCHEMA.to_string();
        out.profile = ace_av_core::contract::AV_DYNAMIC_PROFILE.to_string();
        out.capabilities.push(ace_av_core::contract::SHARED_COLLECTION_ARGS_CAPABILITY.into());
        // PLAN-131 T-20：AGE 包面的 MIR 带上元素视图标记——该面的 HIR 已按
        // 元素视图裁决（`verify_auto_language_age_elem_view`），MIR verify 据此
        // 同样放行 bool 文本显示（与组件面 owned 面的 T-16 分支同一契约）。
        // 带 `av.language-values/1` 的动态模块不加：元素视图面与值面在 MIR 准入
        // 里是两套能力集，同挂会让值面能力落成 `mir.capability-unknown`
        // （`age_package_bare_list_preserves_dynamic_records_through_av` 实证）。
        // 动态 AGE 包面的 bool 显示仍停在 `mir.text-display`，是具名边界。
        if !out
            .capabilities
            .iter()
            .any(|c| c == ace_av_core::contract::LANGUAGE_VALUES_CAPABILITY)
        {
            out.capabilities.push(AGE_ELEM_VIEW_CAPABILITY.into());
        }
        for function in &mut out.funcs {
            function.owner.schema.clone_from(&out.owner.schema);
        }
        append_checked_module_inits(checked, &mut out)?;
        return Ok(out);
    }
    if checked.domain() != hir::HirDomain::TextRecord {
        return Err(AdapterError::uns(
            "lower.domain",
            "AGE package lowering requires checked text-record HIR".into(),
        ));
    }
    let mut out = lower_checked_owned_module(checked, entry_name, source_snapshot, true, false)?;
    append_checked_module_inits(checked, &mut out)?;
    Ok(out)
}

fn lower_checked_owned_module(
    checked: &CheckedModule,
    entry_name: &str,
    source_snapshot: u64,
    age_text_display: bool,
    ac_file_identity: bool,
) -> Result<MirModule, AdapterError> {
    // This public shared entry also admits console HIR. Keep its source-entry
    // policy here so callers cannot bypass it via the owned/text front door.
    // PLAN-982：配置文档的入口是物化的 `__cfg_document`（不是 main）——该面
    // 只允许它自己的入口名；console 面见下：具名入口选择（982 组合入口）。
    #[allow(dead_code)]
    let has_config_intrinsics = checked.bundle().modules.iter().any(|m| {
        m.defs.iter().any(|d| {
            matches!(&d.kind, hir::DefKind::Intrinsic { symbol, .. }
                if ace_av_core::config_document::is_config_symbol(symbol))
        })
    });
    // PLAN-982（983 组合入口，用户裁定 2026-11-18）：host-console 面放行**具名
    // 入口选择**（`d_<fn>`）——服务引擎按 `#[api]` 路由把该路由的 handler 选为
    // 入口（借 `str` 形参 ⇒ 文本实参通道）。入口**形状**合同不由本层把守：
    // MIR 验证的 entry-sig（`ac.runtime.text.v1` + 全 `StrView` 形参）与 AV 根帧
    // 准入共同持有；选一个不存在/形状不符的 fn ⇒ 下游具名拒绝。
    match checked.domain() {
        hir::HirDomain::TextRecord
        | hir::HirDomain::Text
        | hir::HirDomain::HostConsole
        // PLAN-117（round-26）：组件**事件道**的 collections 域文档（view-data
        // 初值 `[]` 物化 + 集合方法面的 029 真形）同走 av.owned 降落——LIST_*
        // 指令的 owned-profile 准入由 mir_verify 的 collections/json 面门与
        // wire 的类型标签门持有（逐层放行，非本层把守）。
        | hir::HirDomain::Collections => {}
        other => {
            return Err(AdapterError::uns(
                "lower.domain",
                format!(
                    "HIR domain `{}` is outside the av.owned/1 profile (expected text-record)",
                    other.as_str()
                ),
            ));
        }
    }
    if checked.bundle().modules.len() != 1 {
        return Err(AdapterError::uns(
            "lower.modules",
            format!(
                "expected exactly one module, found {}",
                checked.bundle().modules.len()
            ),
        ));
    }
    let module = &checked.bundle().modules[0];
    let owner = OwnerScope {
        schema: if checked.domain() == hir::HirDomain::HostConsole {
            ace_av_core::contract::MIR_HOST_CONSOLE_SCHEMA
        } else {
            ace_av_core::contract::MIR_OWNED_SCHEMA
        }
        .to_string(),
        module: module.id_text.clone(),
    };
    let mut out = if checked.domain() == hir::HirDomain::HostConsole {
        MirModule::new_host_console(owner)
    } else {
        MirModule::new_owned(owner)
    };
    out.capabilities = base_capabilities(checked);
    // PLAN-117（round-26）：collections 域事件文档盖**元素视图面标记**——
    // LIST_* 表达式臂与线族 List 类型标签的 owned-profile 准入门按它放行
    // （复用 PLAN-105 既有标记：同一语义=AGE 组件面集合形状在 owned 车道；
    // mir_verify 已知集已含它）。
    if checked.domain() == hir::HirDomain::Collections
        && !out.capabilities.iter().any(|c| c == AGE_ELEM_VIEW_CAPABILITY)
    {
        out.capabilities.push(AGE_ELEM_VIEW_CAPABILITY.to_string());
    }

    let mut def_map: BTreeMap<u32, CalleeRef> = BTreeMap::new();
    let mut fn_order: Vec<(u32, hir::TypeId, hir::BodyId, String)> = Vec::new();
    let mut next_fn_idx: u32 = 0;
    for (di, d) in module.defs.iter().enumerate() {
        match &d.kind {
            hir::DefKind::Foreign { .. } => continue,
            hir::DefKind::Function { ty, body, .. } => {
                def_map.insert(di as u32, CalleeRef::Func(next_fn_idx));
                next_fn_idx += 1;
                fn_order.push((di as u32, *ty, *body, d.id_text.clone()));
            }
            // PLAN-881: text-record methods ride the same shared lowering
            // as av.data (owner-based `m.<Rec>.<name>` identity; the view
            // receiver is the HIR signature's params[0]).
            hir::DefKind::Method { ty, body, .. } => {
                def_map.insert(di as u32, CalleeRef::Func(next_fn_idx));
                next_fn_idx += 1;
                fn_order.push((di as u32, *ty, *body, mir_name_of_def(module, di)?));
            }
            hir::DefKind::Intrinsic { symbol, ty, .. }
                if checked.domain() == hir::HirDomain::HostConsole =>
            {
                let sig = owned_fn_sig_for_def(module, di as u32, *ty, &mut out, &BTreeMap::new())?;
                let h = if ace_av_core::platform_io::is_platform_symbol(symbol) {
                    ace_av_core::platform_io::declaration(symbol, sig)
                } else if ace_av_core::config_document::is_config_symbol(symbol) {
                    // PLAN-982（B-CONFIG-I）：配置文档原语声明（类别/签名/预算
                    // 由 av-core 目录给出；调用点仍是 PlatformCall）。
                    ace_av_core::config_document::declaration(symbol, sig)
                } else {
                    ace_av_core::host::declaration(symbol, sig)
                }
                .map_err(|e| AdapterError::inv(e.code, e.message))?;
                out.host_imports.push(h);
            }
            // PLAN-960: module global accessors are logical imports (symbol +
            // signature); the call site lowers them to GlobalGet/GlobalSet
            // over the module's global cell table.
            hir::DefKind::Intrinsic { symbol, effect, ty }
                if symbol.starts_with("module.global.") =>
            {
                let sig = owned_fn_sig_for_def(module, di as u32, *ty, &mut out, &BTreeMap::new())?;
                def_map.insert(di as u32, CalleeRef::Import(out.imports.len() as u32));
                out.imports.push(MirImport {
                    symbol: symbol.clone(),
                    effect: match effect {
                        hir::Effect::Observable => ace_av_core::mir::Effect::Observable,
                        hir::Effect::Pure => ace_av_core::mir::Effect::Pure,
                    },
                    sig,
                    env: None,
                });
            }
            // PLAN-108（T-03b M1）：组件面 Http 效应族（`http.client/1`）——
            // host import 准入（av-core 目录 owns admission；调用点 lower 成
            // HttpCall；无 provider 时执行器具名 fail-closed）。
            hir::DefKind::Intrinsic { symbol, ty, .. }
                if ace_av_core::http_client::is_http_symbol(symbol) =>
            {
                let sig = owned_fn_sig_for_def(module, di as u32, *ty, &mut out, &BTreeMap::new())?;
                let h = ace_av_core::http_client::declaration(symbol, sig)
                    .map_err(|e| AdapterError::inv(e.code, e.message))?;
                out.host_imports.push(h);
            }
            // PLAN-117（B-05 S1b）：json 值原语声明（类别/签名/预算由 av-core
            // json_value 目录给出；调用点走 PlatformCall，与 config 同通道）。
            hir::DefKind::Intrinsic { symbol, ty, .. }
                if symbol == ace_av_core::widget_identity::SYMBOL =>
            {
                let sig = owned_fn_sig_for_def(module, di as u32, *ty, &mut out, &BTreeMap::new())?;
                out.host_imports.push(ace_av_core::widget_identity::declaration(sig));
            }
            hir::DefKind::Intrinsic { symbol, ty, .. }
                if symbol == ace_av_core::math_value::SYMBOL =>
            {
                let sig = owned_fn_sig_for_def(module, di as u32, *ty, &mut out, &BTreeMap::new())?;
                out.host_imports.push(ace_av_core::math_value::declaration(sig));
            }
            hir::DefKind::Intrinsic { symbol, ty, .. }
                if ace_av_core::widget_host::is_widget_host_symbol(symbol) =>
            {
                let sig = widget_host_fn_sig_for_def(module, *ty, &mut out, true)?;
                let h = ace_av_core::widget_host::declaration(symbol, sig)
                    .map_err(|e| AdapterError::inv(e.code, e.message))?;
                out.host_imports.push(h);
            }
            hir::DefKind::Intrinsic { symbol, ty, .. }
                if ace_av_core::json_value::is_json_symbol(symbol) =>
            {
                let sig = owned_fn_sig_for_def(module, di as u32, *ty, &mut out, &BTreeMap::new())?;
                let h = ace_av_core::json_value::declaration(symbol, sig)
                    .map_err(|e| AdapterError::inv(e.code, e.message))?;
                out.host_imports.push(h);
            }
            // PLAN-1150：Shell 宿主内建同 json 值原语的声明路径——签名取
            // 目录给出的精确参数与结果类型（parse → Dyn 槽），归入 host imports。
            // Unit 结果按控件内建的既有惯例记为 I32（调用点的语句槽是 I32）。
            hir::DefKind::Intrinsic { symbol, ty, .. }
                if ace_av_core::shell_host::is_shell_symbol(symbol) =>
            {
                let sig = widget_host_fn_sig_for_def(module, *ty, &mut out, true)?;
                let h = ace_av_core::shell_host::declaration(symbol, sig)
                    .map_err(|e| AdapterError::inv(e.code, e.message))?;
                out.host_imports.push(h);
            }
            // PLAN-981 B-W1（IF-981-PROOF-AV）：AGE typed 端口**构造器**是纯值
            // 构造（`material2d.color(r,g,b,a)` = 端口 record 的字段实参）——
            // 按声明准入为 import，调用点 lower 成 Aggregate；`model3d.glb`
            // 的身份由 AC 状态根的受控文件宿主提供。
            hir::DefKind::Intrinsic { symbol, effect, ty }
                if is_age_graphics_import(symbol, ac_file_identity) =>
            {
                let sig = owned_fn_sig_for_def(module, di as u32, *ty, &mut out, &BTreeMap::new())?;
                def_map.insert(di as u32, CalleeRef::Import(out.imports.len() as u32));
                out.imports.push(MirImport {
                    symbol: symbol.clone(),
                    effect: match effect {
                        hir::Effect::Observable => ace_av_core::mir::Effect::Observable,
                        hir::Effect::Pure => ace_av_core::mir::Effect::Pure,
                    },
                    sig,
                    env: None,
                });
            }
            hir::DefKind::Intrinsic { symbol, .. }
                if ace_core::source::adapter::text_scan_signature(symbol).is_some() =>
            {
                // Lowered directly to `MirInstr::StrFind` / `StrTrim` / `StrUpper` / `StrLower` at call sites.
            }
            hir::DefKind::Intrinsic { .. } => {
                return Err(AdapterError::uns(
                    "lower.intrinsic",
                    "intrinsics are outside the av.owned/1 first cut".to_string(),
                ));
            }
        }
    }

    let mut entry_idx: Option<u32> = None;
    for (di, ty, body_id, name) in fn_order {
        // R1-F08: mode-aware — borrowed record params type as RecordView.
        let sig = owned_fn_sig_for_def(module, di, ty, &mut out, &BTreeMap::new())?;
        if name == entry_name {
            entry_idx = Some(out.funcs.len() as u32);
        }
        let mir_fn = lower_function_with_emission(
            module,
            &mut out,
            di,
            body_id,
            sig,
            source_snapshot,
            &def_map,
            name.clone(),
            true,
            true,
            &BTreeMap::new(),
            &ModuleScanFacts,
            None,
            false,
            age_text_display,
        )?;
        out.funcs.push(mir_fn);
    }
    let entry = entry_idx.ok_or_else(|| {
        AdapterError::inv(
            "lower.entry",
            format!("no function named `{}` in module", entry_name),
        )
    })?;
    out.entry = entry;
    if out.is_host_console_profile() {
        let sig = out.sig_of(out.funcs[entry as usize].sig).ok_or_else(|| {
            AdapterError::inv("lower.entry", "missing console entry signature".into())
        })?;
        out.entry_kind = Some(
            if out.types.get(sig.result as usize) == Some(&MirType::Unit) {
                ace_av_core::mir::EntryKind::Unit
            } else {
                ace_av_core::mir::EntryKind::Int
            },
        );
    }
    Ok(out)
}

/// Lower ONE function of a checked text-record bundle into a self-contained
/// OWNED single-function unit (PLAN-821 T-09 seam; the 828 snapshot link
/// resolves the `fn:<name>` imports exactly as the data units do).
pub fn lower_function_owned_unit(
    bundle: &hir::Bundle,
    def_id_text: &str,
    capabilities: &[String],
    source_snapshot: u64,
) -> Result<MirModule, AdapterError> {
    lower_function_owned_unit_with_modes(
        bundle,
        def_id_text,
        capabilities,
        source_snapshot,
        &BTreeMap::new(),
    )
}

/// PLAN-939: the owned per-function entry with a staging-admission
/// callback. The owned walker has no pre-allocation hook (unlike the
/// scalar unit path's UnitMetadata), so the callback receives a
/// conservative POST-build bound (instructions/slots the module actually
/// holds) — an admission ceiling, not a pre-block; T-09's per-body owned
/// caching threads the true pre-reserve.
pub fn lower_function_owned_unit_reserved(
    bundle: &hir::Bundle,
    def_id_text: &str,
    capabilities: &[String],
    source_snapshot: u64,
    reserve: &mut dyn FnMut(usize) -> Result<(), String>,
) -> Result<MirModule, AdapterError> {
    let mir = lower_function_owned_unit_with_modes(
        bundle,
        def_id_text,
        capabilities,
        source_snapshot,
        &BTreeMap::new(),
    )?;
    let mut bytes = std::mem::size_of::<MirModule>();
    for f in &mir.funcs {
        bytes = bytes
            .checked_add(f.slots.len() * 16)
            .ok_or_else(|| AdapterError::resource("unit staging capacity overflow".into()))?;
        for b in &f.blocks {
            bytes = bytes
                .checked_add(b.instrs.len() * 64)
                .ok_or_else(|| AdapterError::resource("unit staging capacity overflow".into()))?;
        }
    }
    for _ in &mir.types {
        bytes = bytes
            .checked_add(std::mem::size_of::<MirType>() * 2)
            .ok_or_else(|| AdapterError::resource("unit staging capacity overflow".into()))?;
    }
    reserve(bytes).map_err(|e| AdapterError::resource(e))?;
    Ok(mir)
}

/// R3-F07: [`lower_function_owned_unit`] with RETAINED param-mode facts
/// for BODY-LESS scaffold defs. A D828 single-function document binds the
/// unchanged functions as body-less scaffolds — their MUT-record param
/// modes (the t_MutRet wrapper ABI) are not expressible in the document's
/// type section, so the session supplies the retained interface facts
/// keyed by def id. A body present in the document always wins.
pub fn lower_function_owned_unit_with_modes(
    bundle: &hir::Bundle,
    def_id_text: &str,
    capabilities: &[String],
    source_snapshot: u64,
    mode_overrides: &BTreeMap<String, Vec<hir::ParamMode>>,
) -> Result<MirModule, AdapterError> {
    match bundle.domain {
        hir::HirDomain::TextRecord | hir::HirDomain::Text => {}
        other => {
            return Err(AdapterError::uns(
                "lower.domain",
                format!(
                    "HIR domain `{}` is outside the av.owned/1 profile",
                    other.as_str()
                ),
            ));
        }
    }
    if bundle.modules.len() != 1 {
        return Err(AdapterError::uns(
            "lower.modules",
            format!(
                "expected exactly one module, found {}",
                bundle.modules.len()
            ),
        ));
    }
    let module = &bundle.modules[0];
    let owner = OwnerScope {
        schema: ace_av_core::contract::MIR_OWNED_SCHEMA.to_string(),
        module: module.id_text.clone(),
    };
    let mut out = MirModule::owned_unit(owner);
    out.capabilities = capabilities.to_vec();

    let mut def_map: BTreeMap<u32, CalleeRef> = BTreeMap::new();
    let mut target: Option<(u32, hir::TypeId, hir::BodyId)> = None;
    for (di, d) in module.defs.iter().enumerate() {
        match &d.kind {
            hir::DefKind::Foreign { .. } => continue,
            hir::DefKind::Function { ty, body, .. } => {
                // R1-F08: mode-aware — the import's sig must equal the
                // callee's own emission (borrowed record params =
                // RecordView), or the snapshot link would part them.
                let sig = owned_fn_sig_for_def(module, di as u32, *ty, &mut out, mode_overrides)?;
                let imp = out.intern_import(MirImport {
                    symbol: format!("fn:{}", d.id_text),
                    effect: Effect::Pure,
                    sig,
                    env: None,
                });
                def_map.insert(di as u32, CalleeRef::Import(imp));
                if d.id_text == def_id_text {
                    target = Some((di as u32, *ty, *body));
                }
            }
            // PLAN-881: methods import under the owner-based `fn:m.<Rec>.<n>`
            // symbol (stable identity); the target is still selected by its
            // HIR def id — a transient handle the session re-resolves.
            hir::DefKind::Method { ty, body, .. } => {
                let sig = owned_fn_sig_for_def(module, di as u32, *ty, &mut out, mode_overrides)?;
                let imp = out.intern_import(MirImport {
                    symbol: format!("fn:{}", mir_name_of_def(module, di)?),
                    effect: Effect::Pure,
                    sig,
                    env: None,
                });
                def_map.insert(di as u32, CalleeRef::Import(imp));
                if d.id_text == def_id_text {
                    target = Some((di as u32, *ty, *body));
                }
            }
            hir::DefKind::Intrinsic { symbol, .. }
                if ace_core::source::adapter::text_scan_signature(symbol).is_some() =>
            {
                // Lowered directly to `MirInstr::StrFind` / `StrTrim` / `StrUpper` / `StrLower` at call sites.
            }
            hir::DefKind::Intrinsic { .. } => {
                return Err(AdapterError::uns(
                    "lower.intrinsic",
                    "intrinsics are outside the av.owned/1 first cut".to_string(),
                ));
            }
        }
    }
    let (di, ty, body_id) = target.ok_or_else(|| {
        AdapterError::inv(
            "lower.target",
            format!("no function def `{def_id_text}` in module"),
        )
    })?;
    let sig = owned_fn_sig_for_def(module, di, ty, &mut out, mode_overrides)?;
    let mir_fn = lower_function(
        module,
        &mut out,
        di,
        body_id,
        sig,
        source_snapshot,
        &def_map,
        mir_name_of_def(module, di as usize)?,
        true,
        true,
        mode_overrides,
    )?;
    out.funcs.push(mir_fn);
    out.entry = 0;
    Ok(out)
}

/// Re-verify the entry gate for an owned module: entry params scalar/char,
/// result may be owned (the verifier owns the full contract; this is the
/// driver's diagnostic seam).
pub fn owned_entry_ok(mir: &MirModule) -> bool {
    let Some(f) = mir.funcs.get(mir.entry as usize) else {
        return false;
    };
    let Some(sig) = mir.sig_of(f.sig) else {
        return false;
    };
    let ok_ty = |t: u32| -> bool {
        matches!(
            mir.types.get(t as usize),
            Some(MirType::I32)
                | Some(MirType::Bool)
                | Some(MirType::I64)
                | Some(MirType::U64)
                | Some(MirType::F32)
                | Some(MirType::F64)
                | Some(MirType::Char)
                | Some(MirType::Str)
                | Some(MirType::Record(_))
        )
    };
    sig.params.iter().all(|p| {
        matches!(
            mir.types.get(*p as usize),
            Some(MirType::I32)
                | Some(MirType::Bool)
                | Some(MirType::I64)
                | Some(MirType::U64)
                | Some(MirType::F32)
                | Some(MirType::F64)
                | Some(MirType::Char)
                // PLAN-982：受检文本入口（`ac.runtime.text.v1`）允许借用 `StrView`
                // 形参；其它模块保持原契约。
                | Some(MirType::StrView)
        ) && (mir.has_text_entry_capability()
            || !sig
                .params
                .iter()
                .any(|p| matches!(mir.types.get(*p as usize), Some(MirType::StrView))))
    }) && ok_ty(sig.result)
}

/// Lower ONE function of a bound bundle directly into a self-contained
/// single-function MIR unit (PLAN-828 T-01). Cross-function callees become
/// `fn:<name>` unit imports with the callee's signature (the same shape
/// `split_units` produces from a whole-module lower); intrinsics map to
/// imports exactly as in [`lower_checked`]. The bundle's OTHER bodies are
/// never read — the caller passes a per-function bundle where only
/// `def_id_text`'s body is real — and the result must still pass
/// `verify_mir`; this adapter grants nothing.
pub fn lower_function_unit(
    bundle: &hir::Bundle,
    def_id_text: &str,
    capabilities: &[String],
    source_snapshot: u64,
) -> Result<MirModule, AdapterError> {
    lower_function_unit_impl(
        bundle,
        def_id_text,
        capabilities,
        source_snapshot,
        false,
        &BTreeMap::new(),
        None,
        false,
    )
}

/// The same unit lowering with pre-allocation admission for the emitted
/// instruction/span/block/slot/constant arrays, call arguments, foreign
/// declaration ownership and traversal indices. The callback
/// receives their combined live capacity, including old/new buffers while
/// growing and all three slot arrays during the final merge. Traversal fees
/// are released after their owners drop; the caller retains the remaining
/// ticket through the returned MIR's last use. Other module tables and
/// profile-specific workspace retain their admission obligations.
pub fn lower_function_unit_with_emission_reservation(
    bundle: &hir::Bundle,
    def_id_text: &str,
    capabilities: &[String],
    source_snapshot: u64,
    reserve: &mut dyn FnMut(usize) -> Result<(), String>,
) -> Result<MirModule, AdapterError> {
    lower_function_unit_impl(
        bundle,
        def_id_text,
        capabilities,
        source_snapshot,
        false,
        &BTreeMap::new(),
        Some(reserve),
        false,
    )
}

/// The scalar unit composition with both module metadata and function
/// emission admitted before ownership/allocation. It uses the same type,
/// import and function algorithms as the unreserved unit entry.
pub fn lower_function_unit_reserved(
    bundle: &hir::Bundle,
    def_id_text: &str,
    capabilities: &[String],
    source_snapshot: u64,
    reserve: &mut dyn FnMut(usize) -> Result<(), String>,
) -> Result<MirModule, AdapterError> {
    lower_function_unit_impl(
        bundle,
        def_id_text,
        capabilities,
        source_snapshot,
        false,
        &BTreeMap::new(),
        Some(reserve),
        true,
    )
}

/// PLAN-820 T-09: the record-domain variant — one function of a checked
/// record bundle into a self-contained DATA-profile unit (`av.data/1`,
/// AVAD codec). Cross-function callees ride the same `fn:<name>` import
/// convention; the 828 snapshot link resolves them with signature checks.
pub fn lower_function_data_unit(
    bundle: &hir::Bundle,
    def_id_text: &str,
    capabilities: &[String],
    source_snapshot: u64,
) -> Result<MirModule, AdapterError> {
    lower_function_unit_impl(
        bundle,
        def_id_text,
        capabilities,
        source_snapshot,
        true,
        &BTreeMap::new(),
        None,
        false,
    )
}

/// PLAN-881 V-09: the data unit entry with RETAINED param-mode facts for
/// BODY-LESS scaffold defs (a single-method document's siblings cannot
/// express mut-record modes in its type section — the session supplies
/// them, mirroring the owned `lower_function_owned_unit_with_modes`).
pub fn lower_function_data_unit_with_modes(
    bundle: &hir::Bundle,
    def_id_text: &str,
    capabilities: &[String],
    source_snapshot: u64,
    mode_overrides: &BTreeMap<String, Vec<hir::ParamMode>>,
) -> Result<MirModule, AdapterError> {
    lower_function_unit_impl(
        bundle,
        def_id_text,
        capabilities,
        source_snapshot,
        true,
        mode_overrides,
        None,
        false,
    )
}

fn lower_function_unit_impl(
    bundle: &hir::Bundle,
    def_id_text: &str,
    capabilities: &[String],
    source_snapshot: u64,
    data: bool,
    mode_overrides: &BTreeMap<String, Vec<hir::ParamMode>>,
    mut emission_reserve: Option<&mut dyn FnMut(usize) -> Result<(), String>>,
    reserve_unit_metadata: bool,
) -> Result<MirModule, AdapterError> {
    match bundle.domain {
        hir::HirDomain::Scalar | hir::HirDomain::Core if !data => {}
        hir::HirDomain::Record if data => {}
        other => {
            return Err(AdapterError::uns(
                "lower.domain",
                format!(
                    "HIR domain `{}` is outside the {} profile",
                    other.as_str(),
                    if data { "av.data/1" } else { "av.core-i32/1" }
                ),
            ));
        }
    }
    if bundle.modules.len() != 1 {
        return Err(AdapterError::uns(
            "lower.modules",
            format!(
                "expected exactly one module, found {}",
                bundle.modules.len()
            ),
        ));
    }
    let module = &bundle.modules[0];
    let mut metadata = if reserve_unit_metadata {
        emission_reserve.take().map(|reserve| UnitMetadata {
            bytes: 0,
            map_bytes: 0,
            function_bytes: 0,
            reserve,
        })
    } else {
        None
    };
    if let Some(metadata) = metadata.as_mut() {
        // Both module and final function own a schema/module pair. Reserve
        // those two owners before the first clone, plus the profile/caps.
        let schema = if data {
            ace_av_core::contract::MIR_DATA_SCHEMA
        } else {
            ace_av_core::contract::MIR_SCHEMA
        };
        let profile = if data {
            ace_av_core::contract::AV_DATA_PROFILE
        } else {
            ace_av_core::contract::AV_PROFILE
        };
        let overflow = || AdapterError::resource("unit identity capacity overflow".into());
        let identity = schema
            .len()
            .checked_add(module.id_text.len())
            .and_then(|n| n.checked_mul(2))
            .and_then(|n| n.checked_add(profile.len()))
            .ok_or_else(overflow)?;
        let caps = capabilities
            .len()
            .checked_mul(std::mem::size_of::<String>())
            .ok_or_else(overflow)?;
        let bytes = capabilities.iter().try_fold(
            identity.checked_add(caps).ok_or_else(overflow)?,
            |n, cap| n.checked_add(cap.len()).ok_or_else(overflow),
        )?;
        metadata.add(bytes)?;
    }

    let owner = if data {
        OwnerScope {
            schema: ace_av_core::contract::MIR_DATA_SCHEMA.to_string(),
            module: module.id_text.clone(),
        }
    } else {
        OwnerScope {
            schema: ace_av_core::contract::MIR_SCHEMA.to_string(),
            module: module.id_text.clone(),
        }
    };
    let mut out = if data {
        MirModule::data_unit(owner)
    } else {
        MirModule::unit(owner)
    };
    out.capabilities = capabilities.to_vec();

    // Def map: the target lowers into the unit's own func 0; every other
    // function def is an unresolved `fn:<name>` import with its signature,
    // and intrinsics import as in the whole-module path.
    let mut def_map: BTreeMap<u32, CalleeRef> = BTreeMap::new();
    let mut target: Option<(u32, hir::TypeId, hir::BodyId)> = None;
    for (di, d) in module.defs.iter().enumerate() {
        match &d.kind {
            hir::DefKind::Foreign { .. } => continue,
            hir::DefKind::Function { ty, body, .. } => {
                if d.id_text == def_id_text {
                    // Self-recursion also rides the unit's import
                    // convention (F-828-R1-03): a unit is verifiable only
                    // when EVERY callee — itself included — is an import;
                    // the snapshot link resolves `fn:<self>` back to this
                    // unit with a signature check.
                    let self_sig = if data {
                        data_fn_sig_for_def(module, di as u32, *ty, &mut out, mode_overrides)?
                    } else {
                        fn_type_index_ext_reserved(
                            *ty,
                            module,
                            &mut out,
                            data,
                            false,
                            &mut std::collections::BTreeMap::new(),
                            &mut std::collections::BTreeSet::new(),
                            &mut metadata,
                        )?
                    };
                    let imp = intern_import_reserved(
                        &mut out,
                        MirImport {
                            symbol: metadata_text(&["fn:", &d.id_text], &mut metadata)?,
                            effect: Effect::Pure,
                            sig: self_sig,
                            env: None,
                        },
                        &mut metadata,
                    )?;
                    if let Some(metadata) = metadata.as_mut() {
                        metadata.map_entry()?;
                    }
                    def_map.insert(di as u32, CalleeRef::Import(imp));
                    target = Some((di as u32, *ty, *body));
                } else {
                    let sig = if data {
                        data_fn_sig_for_def(module, di as u32, *ty, &mut out, mode_overrides)?
                    } else {
                        fn_type_index_ext_reserved(
                            *ty,
                            module,
                            &mut out,
                            data,
                            false,
                            &mut std::collections::BTreeMap::new(),
                            &mut std::collections::BTreeSet::new(),
                            &mut metadata,
                        )?
                    };
                    let idx = intern_import_reserved(
                        &mut out,
                        MirImport {
                            symbol: metadata_text(&["fn:", &d.id_text], &mut metadata)?,
                            effect: Effect::Pure,
                            sig,
                            env: None,
                        },
                        &mut metadata,
                    )?;
                    if let Some(metadata) = metadata.as_mut() {
                        metadata.map_entry()?;
                    }
                    def_map.insert(di as u32, CalleeRef::Import(idx));
                }
            }
            // PLAN-881: methods are unit citizens with the owner-based
            // `fn:m.<Rec>.<name>` import identity; the target is still
            // selected by HIR def id (a transient handle).
            hir::DefKind::Method { ty, body, .. } => {
                let method_name = mir_name_of_def_reserved(module, di, &mut metadata)?;
                let symbol = metadata_text(&["fn:", &method_name], &mut metadata)?;
                let temporary = method_name.capacity();
                drop(method_name);
                if let Some(metadata) = metadata.as_mut() {
                    metadata.release(temporary)?;
                }
                let sig = if data {
                    data_fn_sig_for_def(module, di as u32, *ty, &mut out, mode_overrides)?
                } else {
                    fn_type_index_ext_reserved(
                        *ty,
                        module,
                        &mut out,
                        data,
                        false,
                        &mut std::collections::BTreeMap::new(),
                        &mut std::collections::BTreeSet::new(),
                        &mut metadata,
                    )?
                };
                let idx = intern_import_reserved(
                    &mut out,
                    MirImport {
                        symbol,
                        effect: Effect::Pure,
                        sig,
                        env: None,
                    },
                    &mut metadata,
                )?;
                if let Some(metadata) = metadata.as_mut() {
                    metadata.map_entry()?;
                }
                def_map.insert(di as u32, CalleeRef::Import(idx));
                if d.id_text == def_id_text {
                    target = Some((di as u32, *ty, *body));
                }
            }
            hir::DefKind::Intrinsic { symbol, effect, ty } => {
                if symbol != "hir.test.mark_a" && symbol != "hir.test.mark_b" {
                    // PLAN-968: scheduler intrinsics ride this reserved
                    // import seam like the trace marks.
                    if !symbol.starts_with("__sched_") {
                        return Err(AdapterError::uns(
                            "lower.intrinsic",
                            format!("intrinsic `{symbol}` is not in the av profile"),
                        ));
                    }
                }
                let sig = fn_type_index_ext_reserved(
                    *ty,
                    module,
                    &mut out,
                    data,
                    false,
                    &mut std::collections::BTreeMap::new(),
                    &mut std::collections::BTreeSet::new(),
                    &mut metadata,
                )?;
                let idx = intern_import_reserved(
                    &mut out,
                    MirImport {
                        symbol: metadata_text(&[symbol], &mut metadata)?,
                        effect: match effect {
                            hir::Effect::Observable => Effect::Observable,
                            hir::Effect::Pure => Effect::Pure,
                        },
                        sig,
                        env: None,
                    },
                    &mut metadata,
                )?;
                if let Some(metadata) = metadata.as_mut() {
                    metadata.map_entry()?;
                }
                def_map.insert(di as u32, CalleeRef::Import(idx));
            }
        }
    }
    let (di, ty, body_id) = target.ok_or_else(|| {
        AdapterError::inv(
            "lower.target",
            format!("no function def `{def_id_text}` in module"),
        )
    })?;
    let sig = if data {
        data_fn_sig_for_def(module, di, ty, &mut out, mode_overrides)?
    } else {
        fn_type_index_ext_reserved(
            ty,
            module,
            &mut out,
            data,
            false,
            &mut BTreeMap::new(),
            &mut std::collections::BTreeSet::new(),
            &mut metadata,
        )?
    };
    if metadata.is_some() {
        intern_type_reserved(&mut out, MirType::I32, 0, &mut metadata)?;
        intern_type_reserved(&mut out, MirType::Bool, 0, &mut metadata)?;
    }
    let name = mir_name_of_def_reserved(module, di as usize, &mut metadata)?;
    let admitted = metadata.is_some() || emission_reserve.is_some();
    let mut function_bytes = 0;
    let mut reserve_function = |bytes| {
        function_bytes = bytes;
        if let Some(metadata) = metadata.as_mut() {
            let total = metadata
                .bytes
                .checked_add(bytes)
                .ok_or("unit/function capacity overflow")?;
            (metadata.reserve)(total)
        } else if let Some(reserve) = emission_reserve.as_mut() {
            reserve(bytes)
        } else {
            Ok(())
        }
    };
    let function_port: Option<&mut dyn FnMut(usize) -> Result<(), String>> = if admitted {
        Some(&mut reserve_function)
    } else {
        None
    };
    let mir_fn = lower_function_with_emission(
        module,
        &mut out,
        di,
        body_id,
        sig,
        source_snapshot,
        &def_map,
        name,
        data,
        false,
        mode_overrides,
        &ModuleScanFacts,
        function_port,
        false,
        false,
    )?;
    drop(reserve_function);
    drop(def_map);
    if let Some(metadata) = metadata.as_mut() {
        metadata.function_bytes = function_bytes;
        metadata.release(metadata.map_bytes)?;
        metadata.map_bytes = 0;
        metadata.grow(&mut out.funcs)?;
    }
    out.funcs.push(mir_fn);
    out.entry = 0;
    Ok(out)
}

fn scalar_shape_of_use(u: &hir::TypeUse, m: &hir::Module) -> Result<ScalarShape, AdapterError> {
    let s = match u {
        hir::TypeUse::Builtin(b) => match b {
            hir::BuiltinType::I32 => Some(ScalarShape::I32),
            hir::BuiltinType::Bool => Some(ScalarShape::Bool),
            _ => None,
        },
        hir::TypeUse::Ref(tid) => match m.types.get(tid.0 as usize).map(|t| &t.kind) {
            Some(hir::TypeKind::I32) => Some(ScalarShape::I32),
            Some(hir::TypeKind::Bool) => Some(ScalarShape::Bool),
            _ => None,
        },
    };
    s.ok_or_else(|| {
        AdapterError::uns(
            "lower.type-use",
            format!("type use {:?} is not an i32/bool scalar", u),
        )
    })
}

fn scalar_type_idx_of(
    u: &hir::TypeUse,
    m: &hir::Module,
    out: &mut MirModule,
) -> Result<TypeIdx, AdapterError> {
    scalar_type_idx_of_reserved(u, m, out, &mut None)
}

fn scalar_type_idx_of_reserved(
    u: &hir::TypeUse,
    m: &hir::Module,
    out: &mut MirModule,
    metadata: &mut Option<UnitMetadata<'_>>,
) -> Result<TypeIdx, AdapterError> {
    // PLAN-862: Unit is the entry-unit profile's zero-width RESULT type. It
    // is NOT a scalar shape (it has no runtime width), so it maps before the
    // scalar-shape lookup; the verifier owns its placement.
    if matches!(u, hir::TypeUse::Builtin(hir::BuiltinType::Unit)) {
        return intern_type_reserved(out, MirType::Unit, 0, metadata);
    }
    match scalar_shape_of_use(u, m)? {
        ScalarShape::I32 => intern_type_reserved(out, MirType::I32, 0, metadata),
        ScalarShape::Bool => intern_type_reserved(out, MirType::Bool, 0, metadata),
        // Unreachable via HIR: the source front doors expose no
        // wide-scalar syntax (defense for hand-made bundles).
        _ => Err(AdapterError::uns(
            "lower.type-use",
            "wide scalars exist only in typed fixtures, not source".to_string(),
        )),
    }
}

/// Map an HIR type use to a data-profile MIR type index: the six-scalar
/// surface never appears in record-domain HIR beyond i32/bool (the source
/// front door has no wide-scalar syntax), and nominal records map with
/// their full field lists (owner = the HIR module id). Record interning
/// recurses through the HIR type table with a memo + visiting set —
/// `verify_record` guarantees acyclicity; the visiting set is defensive.
fn data_type_idx_of(
    u: &hir::TypeUse,
    m: &hir::Module,
    out: &mut MirModule,
    memo: &mut std::collections::BTreeMap<hir::TypeId, TypeIdx>,
    visiting: &mut std::collections::BTreeSet<hir::TypeId>,
) -> Result<TypeIdx, AdapterError> {
    match u {
        hir::TypeUse::Builtin(hir::BuiltinType::I32) => Ok(out.intern_type(MirType::I32)),
        hir::TypeUse::Builtin(hir::BuiltinType::Bool) => Ok(out.intern_type(MirType::Bool)),
        hir::TypeUse::Builtin(other) => Err(AdapterError::uns(
            "lower.type-use",
            format!("builtin type {:?} is outside the av.data/1 profile", other),
        )),
        hir::TypeUse::Ref(tid) => {
            if let Some(idx) = memo.get(tid) {
                return Ok(*idx);
            }
            if !visiting.insert(*tid) {
                return Err(AdapterError::inv(
                    "mir.type-cycle",
                    format!("record type id {} participates in a type cycle", tid.0),
                ));
            }
            let td = m.types.get(tid.0 as usize).ok_or_else(|| {
                AdapterError::inv("lower.type-ref", format!("type id {} out of range", tid.0))
            })?;
            let mapped = match &td.kind {
                hir::TypeKind::I32 => Ok(out.intern_type(MirType::I32)),
                hir::TypeKind::Bool => Ok(out.intern_type(MirType::Bool)),
                // Named text kinds (PLAN-770 type-table entries): `str`,
                // `Str`, `char` arrive as Ref uses in the text-record domain.
                hir::TypeKind::Str => Ok(out.intern_type(MirType::StrView)),
                hir::TypeKind::StrOwned => Ok(out.intern_type(MirType::Str)),
                hir::TypeKind::Char => Ok(out.intern_type(MirType::Char)),
                hir::TypeKind::Record(shape) => {
                    let mut fields = Vec::with_capacity(shape.fields.len());
                    let mut err = None;
                    for f in &shape.fields {
                        match data_type_idx_of(&f.ty, m, out, memo, visiting) {
                            Ok(t) => fields.push(MirFieldDef {
                                name: f.name.clone(),
                                ty: t,
                            }),
                            Err(e) => {
                                err = Some(e);
                                break;
                            }
                        }
                    }
                    err.map_or_else(
                        || {
                            Ok(out.intern_type(MirType::Record(RecordTypeRef {
                                owner_module: m.id_text.clone(),
                                name: td.id_text.clone(),
                                fields,
                            })))
                        },
                        Err,
                    )
                }
                other => Err(AdapterError::uns(
                    "lower.type-use",
                    format!("type kind {:?} is outside the av.data/1 profile", other),
                )),
            };
            visiting.remove(tid);
            let idx = mapped?;
            memo.insert(*tid, idx);
            Ok(idx)
        }
    }
}

fn fn_type_index(
    ty: hir::TypeId,
    m: &hir::Module,
    out: &mut MirModule,
    data: bool,
    memo: &mut std::collections::BTreeMap<hir::TypeId, TypeIdx>,
    visiting: &mut std::collections::BTreeSet<hir::TypeId>,
) -> Result<TypeIdx, AdapterError> {
    fn_type_index_ext(ty, m, out, data, false, memo, visiting)
}

/// R1-F08: the OWNED signature of a text-record function, carrying each
/// param's PARAM MODE: a View-mode RECORD param types as `RecordView`
/// (782 ABI-D `*const` — read-only borrow, no caller kill, externally
/// rooted field views); MoveOwn keeps the owned record; MutBorrow on a
/// record stays a CONTROLLED rejection (ABI-E `*mut` write-back is
/// beyond the frozen MIR expressiveness — pending an explicit contract
/// revision, not silently wrong semantics).
fn owned_fn_sig_for_def(
    module: &hir::Module,
    def_index: u32,
    ty: hir::TypeId,
    out: &mut MirModule,
    mode_overrides: &BTreeMap<String, Vec<hir::ParamMode>>,
) -> Result<TypeIdx, AdapterError> {
    let td = module.types.get(ty.0 as usize).ok_or_else(|| {
        AdapterError::inv("lower.type-ref", format!("type id {} out of range", ty.0))
    })?;
    let hir_sig = match &td.kind {
        hir::TypeKind::Function(sig) => sig,
        _ => {
            return Err(AdapterError::inv(
                "lower.fn-type",
                format!("type `{}` is not a function type", td.id_text),
            ))
        }
    };
    // The param locals lead the callee body's local table in signature
    // order (HIR verify invariant, same one lower_function relies on).
    // R3-F07: a BODY-LESS scaffold def (D828 single-function document)
    // carries no body table — the modes then come from the RETAINED
    // interface facts (the document's type section cannot express them).
    let def_id_text = module
        .defs
        .get(def_index as usize)
        .map(|d| d.id_text.clone())
        .unwrap_or_default();
    let param_modes: Vec<hir::ParamMode> = module
        .defs
        .get(def_index as usize)
        .and_then(|d| match &d.kind {
            // PLAN-881: methods keep their explicit param modes too — a
            // view receiver is params[0] (mode View), but a mut/move
            // EXPLICIT param must not decay to the default borrow.
            hir::DefKind::Function { body, .. } | hir::DefKind::Method { body, .. } => {
                if body.0 == u32::MAX {
                    None
                } else {
                    module.bodies.get(body.0 as usize).map(|b| {
                        b.locals
                            .iter()
                            .filter(|l| l.role == hir::LocalRole::Param)
                            .map(|l| l.param_mode)
                            .collect()
                    })
                }
            }
            _ => None,
        })
        .or_else(|| mode_overrides.get(&def_id_text).cloned())
        .unwrap_or_default();
    let mut memo = std::collections::BTreeMap::new();
    let mut visiting = std::collections::BTreeSet::new();
    let mut params = Vec::with_capacity(hir_sig.params.len());
    for (pi, p) in hir_sig.params.iter().enumerate() {
        let base = owned_type_idx_of(p, module, out, &mut memo, &mut visiting)?;
        let mode = param_modes.get(pi).copied().unwrap_or(hir::ParamMode::View);
        let mapped = match (mode, out.types.get(base as usize)) {
            (hir::ParamMode::View, Some(MirType::Record(r))) => {
                // A plain record param is a READ-ONLY borrow (782 default).
                out.intern_type(MirType::RecordView(r.clone()))
            }
            // R2-F08': a MUT record param is an exclusive write-back
            // borrow (782 ABI-E) — encoded as MOVE-IN + wrapper-result
            // write-back: the caller moves the whole local in, the callee
            // returns (source result, final mut params) in a t_MutRet
            // wrapper, the caller extracts and writes back.
            (hir::ParamMode::MutBorrow, Some(MirType::Record(_))) => base,
            _ => base,
        };
        params.push(mapped);
    }
    let result = owned_type_idx_of(&hir_sig.result, module, out, &mut memo, &mut visiting)?;
    // Any mut RECORD param wraps the result (both sides derive from this
    // builder, so caller/callee signatures agree).
    let has_mut_record = param_modes.iter().zip(hir_sig.params.iter()).any(|(m, p)| {
        *m == hir::ParamMode::MutBorrow
            && matches!(
                owned_type_idx_of(p, module, out, &mut memo, &mut visiting)
                    .ok()
                    .and_then(|i| out.types.get(i as usize).cloned()),
                Some(MirType::Record(_))
            )
    });
    if !has_mut_record {
        return Ok(out.intern_type(MirType::Fn(FnSig { params, result })));
    }
    let mut fields = vec![MirFieldDef {
        name: "f0".into(),
        ty: result,
    }];
    for (pi, (m, p)) in param_modes.iter().zip(hir_sig.params.iter()).enumerate() {
        if *m != hir::ParamMode::MutBorrow {
            continue;
        }
        let ty = owned_type_idx_of(p, module, out, &mut memo, &mut visiting)?;
        if matches!(out.types.get(ty as usize), Some(MirType::Record(_))) {
            fields.push(MirFieldDef {
                // The exception write-back path pairs every wb field with
                // the caller's actual argument at this positional index.
                name: format!("wb_p{pi}"),
                ty,
            });
        }
    }
    let wrapper = out.intern_type(MirType::Record(RecordTypeRef {
        owner_module: module.id_text.clone(),
        // PLAN-881: methods name the wrapper after their owner-based MIR
        // identity (not the fi-indexed def id) so unrelated declaration
        // shifts cannot churn the unit's type-table fingerprint.
        name: format!(
            "t_MutRet_{}",
            mir_name_of_def(module, def_index as usize)
                .map(|n| n.strip_prefix("d_").unwrap_or(&n).to_string())
                .unwrap_or_else(|_| "fn".into())
        ),
        fields,
    }));
    Ok(out.intern_type(MirType::Fn(FnSig {
        params,
        result: wrapper,
    })))
}

/// PLAN-881 (V-09): the DATA-profile signature of a def — wraps the
/// result in a `t_MutRet_<fn>` record when the def carries MUT-RECORD
/// params (the by-value write-back ABI: records are pure values here, so
/// the borrow temp and write-back are plain COPIES; exclusivity is the
/// source-level `verify.mut-conflict` contract). Mode facts come from
/// the body's param locals; body-less scaffolds fall back to the
/// retained `mode_overrides` (the 828 single-document convention).
fn data_fn_sig_for_def(
    module: &hir::Module,
    def_index: u32,
    ty: hir::TypeId,
    out: &mut MirModule,
    mode_overrides: &BTreeMap<String, Vec<hir::ParamMode>>,
) -> Result<TypeIdx, AdapterError> {
    let base = fn_type_index(
        ty,
        module,
        out,
        true,
        &mut BTreeMap::new(),
        &mut std::collections::BTreeSet::new(),
    )?;
    let def_id_text = module
        .defs
        .get(def_index as usize)
        .map(|d| d.id_text.clone())
        .unwrap_or_default();
    let modes: Vec<hir::ParamMode> = module
        .defs
        .get(def_index as usize)
        .and_then(|d| match &d.kind {
            hir::DefKind::Function { body, .. } | hir::DefKind::Method { body, .. } => {
                if body.0 == u32::MAX {
                    None
                } else {
                    module.bodies.get(body.0 as usize).map(|b| {
                        b.locals
                            .iter()
                            .filter(|l| l.role == hir::LocalRole::Param)
                            .map(|l| l.param_mode)
                            .collect()
                    })
                }
            }
            _ => None,
        })
        .or_else(|| mode_overrides.get(&def_id_text).cloned())
        .unwrap_or_default();
    // Which params are mut RECORDS: the base sig's param types tell the
    // record-ness; the modes tell which are MutBorrow.
    let Some(MirType::Fn(sig)) = out.types.get(base as usize).cloned() else {
        return Ok(base);
    };
    let mut has_mut = false;
    let mut fields = vec![MirFieldDef {
        name: "f0".into(),
        ty: sig.result,
    }];
    for (pi, (m, pt)) in modes.iter().zip(sig.params.iter()).enumerate() {
        if *m != hir::ParamMode::MutBorrow {
            continue;
        }
        if matches!(out.types.get(*pt as usize), Some(MirType::Record(_))) {
            has_mut = true;
            fields.push(MirFieldDef {
                // The exception write-back path pairs every wb field with
                // the caller's actual argument at this positional index.
                name: format!("wb_p{pi}"),
                ty: *pt,
            });
        }
    }
    if !has_mut {
        return Ok(base);
    }
    let wrapper = out.intern_type(MirType::Record(RecordTypeRef {
        owner_module: module.id_text.clone(),
        name: format!(
            "t_MutRet_{}",
            mir_name_of_def(module, def_index as usize)
                .map(|n| n.strip_prefix("d_").unwrap_or(&n).to_string())
                .unwrap_or_else(|_| "fn".into())
        ),
        fields,
    }));
    Ok(out.intern_type(MirType::Fn(FnSig {
        params: sig.params,
        result: wrapper,
    })))
}

fn fn_type_index_ext(
    ty: hir::TypeId,
    m: &hir::Module,
    out: &mut MirModule,
    data: bool,
    owned: bool,
    memo: &mut std::collections::BTreeMap<hir::TypeId, TypeIdx>,
    visiting: &mut std::collections::BTreeSet<hir::TypeId>,
) -> Result<TypeIdx, AdapterError> {
    fn_type_index_ext_reserved(ty, m, out, data, owned, memo, visiting, &mut None)
}

fn fn_type_index_ext_reserved(
    ty: hir::TypeId,
    m: &hir::Module,
    out: &mut MirModule,
    data: bool,
    owned: bool,
    memo: &mut std::collections::BTreeMap<hir::TypeId, TypeIdx>,
    visiting: &mut std::collections::BTreeSet<hir::TypeId>,
    metadata: &mut Option<UnitMetadata<'_>>,
) -> Result<TypeIdx, AdapterError> {
    let td = m.types.get(ty.0 as usize).ok_or_else(|| {
        AdapterError::inv("lower.type-ref", format!("type id {} out of range", ty.0))
    })?;
    match &td.kind {
        hir::TypeKind::Function(sig) | hir::TypeKind::Closure(sig) => {
            let mut params = metadata_vec(sig.params.len(), metadata)?;
            for p in &sig.params {
                params.push(if owned {
                    owned_type_idx_of(p, m, out, memo, visiting)?
                } else if data {
                    type_idx_of_use(p, m, out, data, memo, visiting)?
                } else {
                    scalar_type_idx_of_reserved(p, m, out, metadata)?
                });
            }
            let result = if owned {
                owned_type_idx_of(&sig.result, m, out, memo, visiting)?
            } else if data {
                type_idx_of_use(&sig.result, m, out, data, memo, visiting)?
            } else {
                scalar_type_idx_of_reserved(&sig.result, m, out, metadata)?
            };
            let payload = params.capacity() * std::mem::size_of::<TypeIdx>();
            let mir_sig = FnSig { params, result };
            let mir_ty = if matches!(td.kind, hir::TypeKind::Closure(_)) {
                MirType::Closure(mir_sig)
            } else {
                MirType::Fn(mir_sig)
            };
            intern_type_reserved(out, mir_ty, payload, metadata)
        }
        _ => Err(AdapterError::inv(
            "lower.fn-type",
            format!("type `{}` is not a function type", td.id_text),
        )),
    }
}

/// Unified HIR→MIR type mapping: the scalar path (core-i32 lowering) keeps
/// the historic i32/bool-only surface; the data path additionally maps
/// nominal records with full field lists.
fn type_idx_of_use(
    u: &hir::TypeUse,
    m: &hir::Module,
    out: &mut MirModule,
    data: bool,
    memo: &mut std::collections::BTreeMap<hir::TypeId, TypeIdx>,
    visiting: &mut std::collections::BTreeSet<hir::TypeId>,
) -> Result<TypeIdx, AdapterError> {
    if data {
        data_type_idx_of(u, m, out, memo, visiting)
    } else {
        scalar_type_idx_of(u, m, out)
    }
}

/// PLAN-821 owned-profile type mapping: the 782 field surface (i32/bool/
/// char/Str/nested records; `str` views appear only as value/param/return
/// kinds, never fields) maps onto the owned MIR kinds. Owned lowering
/// never sees wide scalars from source (the text-record front door has no
/// wide-scalar syntax).
/// PLAN-864: whether `eid` is a `ListGet` expression; returns its
/// (list, index) operand ids for the fusion checks.
fn list_get_root(body: &hir::Body, eid: hir::ExprId) -> Option<hir::ExprKind> {
    match &body.exprs.get(eid.0 as usize)?.kind {
        hir::ExprKind::ListGet { list, index } => Some(hir::ExprKind::ListGet {
            list: *list,
            index: *index,
        }),
        _ => None,
    }
}

/// PLAN-864 / PLAN-1035 (F34): resource reachability over the HIR type table
/// (the lowering-side twin of `ownership::record_reaches_resource`). Leaves:
/// owned `Str` (with borrowed `str` kept conservative), `List`, `Variant`,
/// closure/function environment and object cell; records recurse through
/// their fields.
fn hir_record_reaches_resource(m: &hir::Module, root: hir::TypeId) -> bool {
    let mut stack = vec![root.0];
    let mut seen = std::collections::BTreeSet::new();
    while let Some(i) = stack.pop() {
        if !seen.insert(i) {
            continue;
        }
        match m.types.get(i as usize).map(|t| &t.kind) {
            Some(hir::TypeKind::StrOwned)
            | Some(hir::TypeKind::Str)
            | Some(hir::TypeKind::List { .. })
            | Some(hir::TypeKind::Array { .. })
            | Some(hir::TypeKind::Variant { .. })
            | Some(hir::TypeKind::Closure(_))
            | Some(hir::TypeKind::Function(_))
            | Some(hir::TypeKind::Object { .. })
            | Some(hir::TypeKind::ExternHandle { .. }) => return true,
            Some(hir::TypeKind::Record(shape)) => {
                for f in &shape.fields {
                    match f.ty {
                        hir::TypeUse::Ref(t2) => stack.push(t2.0),
                        hir::TypeUse::Builtin(hir::BuiltinType::StrOwned) => return true,
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    false
}

/// PLAN-864: the collections-profile type mapping — the owned surface
/// plus List/Variant type-table entries (HIR TypeKind::List/Variant map to
/// `MirType::List(ListTypeRef)` / `MirType::Variant(VariantTypeRef)` with
/// nominal owner+name identity, exactly the 822 fixture shapes).
/// PLAN-962 (T-08): whether record `tid` transitively reaches ITSELF
/// through at least one OPAQUE edge (a List/Box element hop) — the legal
/// explicit-indirection recursion. Direct record-record field cycles
/// return false (they keep the historical mir.type-cycle rejection).
fn record_reaches_self_through_opaque(m: &hir::Module, tid: hir::TypeId) -> bool {
    fn reach(
        m: &hir::Module,
        from: hir::TypeId,
        target: hir::TypeId,
        through_opaque: bool,
        seen: &mut std::collections::BTreeSet<hir::TypeId>,
    ) -> bool {
        if from == target && through_opaque {
            return true;
        }
        if !seen.insert(from) {
            return false;
        }
        let Some(td) = m.types.get(from.0 as usize) else {
            return false;
        };
        match &td.kind {
            hir::TypeKind::Record(shape) => {
                for f in &shape.fields {
                    if let hir::TypeUse::Ref(fid) = &f.ty {
                        if reach(m, *fid, target, through_opaque, seen) {
                            return true;
                        }
                    }
                }
                false
            }
            hir::TypeKind::List { elem } | hir::TypeKind::Array { elem, .. } => match elem {
                hir::TypeUse::Ref(eid) => reach(m, *eid, target, true, seen),
                _ => false,
            },
            _ => false,
        }
    }
    let mut seen = std::collections::BTreeSet::new();
    seen.insert(tid);
    let Some(td) = m.types.get(tid.0 as usize) else {
        return false;
    };
    let hir::TypeKind::Record(shape) = &td.kind else {
        return false;
    };
    for f in &shape.fields {
        if let hir::TypeUse::Ref(fid) = &f.ty {
            if reach(m, *fid, tid, false, &mut seen) {
                return true;
            }
        }
    }
    false
}

/// PLAN-105 W105：RECORD FIELD 位的 plain `str` 落 **owned Str**——MIR 契约
/// 禁 view-kind 记录字段（`mir.field-borrow`；owned Str 字段合法），表达式
/// 位读取时由 `View{src}` 出借视图。仅覆盖字段位（表达式位 str 仍映射
/// StrView——AGE 文本叶的视图语义不变）；嵌套记录经 Record 臂递归自然生效。
fn collections_record_field_type_idx(
    u: &hir::TypeUse,
    m: &hir::Module,
    out: &mut MirModule,
    memo: &mut std::collections::BTreeMap<hir::TypeId, TypeIdx>,
    visiting: &mut std::collections::BTreeSet<hir::TypeId>,
) -> Result<TypeIdx, AdapterError> {
    let plain_str = match u {
        hir::TypeUse::Builtin(hir::BuiltinType::StrSlice) => true,
        hir::TypeUse::Ref(tid) => matches!(
            m.types.get(tid.0 as usize).map(|t| &t.kind),
            Some(hir::TypeKind::Str)
        ),
        _ => false,
    };
    let idx = collections_type_idx_of(u, m, out, memo, visiting)?;
    if plain_str {
        return Ok(out.intern_type(MirType::Str));
    }
    Ok(idx)
}

fn collections_type_idx_of(
    u: &hir::TypeUse,
    m: &hir::Module,
    out: &mut MirModule,
    memo: &mut std::collections::BTreeMap<hir::TypeId, TypeIdx>,
    visiting: &mut std::collections::BTreeSet<hir::TypeId>,
) -> Result<TypeIdx, AdapterError> {
    match u {
        hir::TypeUse::Builtin(b) => match b {
            hir::BuiltinType::I32 => Ok(out.intern_type(MirType::I32)),
            hir::BuiltinType::Bool => Ok(out.intern_type(MirType::Bool)),
            hir::BuiltinType::StrOwned => Ok(out.intern_type(MirType::Str)),
            hir::BuiltinType::StrSlice => Ok(out.intern_type(MirType::StrView)),
            // PLAN-909:  joins the CLOSURES surface (shared cell
            // value domain int/bool/char, SEM-04 / V-03).
            hir::BuiltinType::Char if out.is_closures_profile() => {
                Ok(out.intern_type(MirType::Char))
            }
            // PLAN-864: unit-typed expressions are intercepted before type
            // mapping (the effect arms return NO_SLOT); reaching here means
            // a unit value would materialize — an internal violation.
            // PLAN-964: a unit-RESULT closure (block lambda whose body is an
            // effect statement) is the closures profile's own Unit.
            hir::BuiltinType::Unit if out.is_closures_profile() => {
                Ok(out.intern_type(MirType::Unit))
            }
            hir::BuiltinType::Unit => Err(AdapterError::inv(
                "lower.type-use",
                "a unit type would materialize in the collections profile (effect statements discard)".to_string(),
            )),
            // PLAN-961: the numeric builtins intern 1:1 (the numeric source
            // profile rides this lowering family).
            hir::BuiltinType::I8 => Ok(out.intern_type(MirType::I8)),
            hir::BuiltinType::U8 => Ok(out.intern_type(MirType::U8)),
            hir::BuiltinType::U32 => Ok(out.intern_type(MirType::U32)),
            hir::BuiltinType::I64 => Ok(out.intern_type(MirType::I64)),
            hir::BuiltinType::U64 => Ok(out.intern_type(MirType::U64)),
            hir::BuiltinType::F32 => Ok(out.intern_type(MirType::F32)),
            hir::BuiltinType::F64 => Ok(out.intern_type(MirType::F64)),
            other => Err(AdapterError::uns(
                "lower.type-use",
                format!("builtin type {other:?} is outside the av.collections/1 source surface"),
            )),
        },
        hir::TypeUse::Ref(tid) => {
            if let Some(idx) = memo.get(tid) {
                return Ok(*idx);
            }
            let td = m.types.get(tid.0 as usize).ok_or_else(|| {
                AdapterError::inv("lower.type-ref", format!("type id {} out of range", tid.0))
            })?;
            if !visiting.insert(*tid) {
                // When lowering starts at List<Node>, Node reserves its
                // nominal index before resolving its own List<Node> field.
                // Complete the list's opaque edge using that index.
                if let hir::TypeKind::List { elem: hir::TypeUse::Ref(element) } = &td.kind {
                    if let Some(&elem) = memo.get(element) {
                        return Ok(out.intern_type(MirType::List(ListTypeRef { elem })));
                    }
                }
                return Err(AdapterError::inv(
                    "mir.type-cycle",
                    format!("type id {} participates in a type cycle", tid.0),
                ));
            }
            let mapped = match &td.kind {
                hir::TypeKind::I32 => Ok(out.intern_type(MirType::I32)),
                hir::TypeKind::Bool => Ok(out.intern_type(MirType::Bool)),
                hir::TypeKind::StrOwned => Ok(out.intern_type(MirType::Str)),
                hir::TypeKind::Str => Ok(out.intern_type(MirType::StrView)),
                // PLAN-909:  joins the CLOSURES surface (the shared
                // cell value domain is int/bool/char, SEM-04 / V-03).
                hir::TypeKind::Char if out.is_closures_profile() => {
                    Ok(out.intern_type(MirType::Char))
                }
                hir::TypeKind::Record(shape) => {
                    // PLAN-962 (T-08): NAME-CANONICAL convergence — HIR
                    // type names are unique per module, so a COMPLETED
                    // Record entry with this owner+name is this HIR type's
                    // canonical MIR index regardless of which walker
                    // interned it first (for every walker the plain dedup
                    // path returns that same entry, so this lookup changes
                    // nothing for existing programs).
                    if let Some(found) = out.types.iter().position(|t| {
                        matches!(t, MirType::Record(r)
                            if r.owner_module == m.id_text
                                && r.name == td.id_text
                                && !r.fields.is_empty())
                    }) {
                        let found = found as TypeIdx;
                        memo.insert(*tid, found);
                        return Ok(found);
                    }
                    // PLAN-962 (T-08): the OPAQUE-RECURSIVE shape (a record
                    // reaching itself only through a List/Box edge — the
                    // legal explicit indirection) takes a two-phase path:
                    // reserve the slot and memoize the tid BEFORE the fields
                    // intern, then walk the fields with a visiting scope
                    // from which only THIS record was removed (the opaque
                    // edge cannot recurse into our inline layout, so seeing
                    // ourselves through it resolves via the memo). Every
                    // other shape keeps the ORIGINAL path byte-for-byte —
                    // the MIR type-table order of all non-recursive modules
                    // is unchanged.
                    if record_reaches_self_through_opaque(m, *tid) {
                        let reserved = out.types.len() as TypeIdx;
                        out.types.push(MirType::Record(RecordTypeRef {
                            owner_module: m.id_text.clone(),
                            name: td.id_text.clone(),
                            fields: Vec::new(),
                        }));
                        memo.insert(*tid, reserved);
                        let mut fields_visiting = visiting.clone();
                        fields_visiting.remove(tid);
                        let mut fields = Vec::with_capacity(shape.fields.len());
                        let mut err = None;
                        for f in &shape.fields {
                            match collections_record_field_type_idx(
                                &f.ty,
                                m,
                                out,
                                memo,
                                &mut fields_visiting,
                            ) {
                                Ok(t) => fields.push(MirFieldDef {
                                    name: f.name.clone(),
                                    ty: t,
                                }),
                                Err(e) => {
                                    err = Some(e);
                                    break;
                                }
                            }
                        }
                        return err.map_or_else(
                            || {
                                out.types[reserved as usize] =
                                    MirType::Record(RecordTypeRef {
                                        owner_module: m.id_text.clone(),
                                        name: td.id_text.clone(),
                                        fields,
                                    });
                                Ok(reserved)
                            },
                            Err,
                        );
                    }
                    let mut fields = Vec::with_capacity(shape.fields.len());
                    let mut err = None;
                    for f in &shape.fields {
                        match collections_record_field_type_idx(&f.ty, m, out, memo, visiting) {
                            Ok(t) => fields.push(MirFieldDef {
                                name: f.name.clone(),
                                ty: t,
                            }),
                            Err(e) => {
                                err = Some(e);
                                break;
                            }
                        }
                    }
                    err.map_or_else(
                        || {
                            Ok(out.intern_type(MirType::Record(RecordTypeRef {
                                owner_module: m.id_text.clone(),
                                name: td.id_text.clone(),
                                fields,
                            })))
                        },
                        Err,
                    )
                }
                hir::TypeKind::Array { len, elem } => {
                    let e = collections_type_idx_of(elem, m, out, memo, visiting)?;
                    Ok(out.intern_type(MirType::Array(ace_av_core::mir::ArrayTypeRef {
                        len: *len,
                        elem: e,
                    })))
                }
                hir::TypeKind::List { elem } => {
                    // PLAN-105 W108：列表**元素位**的 plain `str` 落 owned Str——
                    // 列表是 owned 容器，借视图不可作元素（`mir.type.list-elem`
                    // 具名拒）；表达式位 str 的视图语义不变。012 的
                    // `var rows []str = []`（handler 局部列表）由此入域。
                    let plain_str_elem = match elem {
                        hir::TypeUse::Builtin(hir::BuiltinType::StrSlice) => true,
                        hir::TypeUse::Ref(tid) => matches!(
                            m.types.get(tid.0 as usize).map(|t| &t.kind),
                            Some(hir::TypeKind::Str)
                        ),
                        _ => false,
                    };
                    let e = collections_type_idx_of(elem, m, out, memo, visiting)?;
                    let e = if plain_str_elem {
                        out.intern_type(MirType::Str)
                    } else {
                        e
                    };
                    Ok(out.intern_type(MirType::List(ListTypeRef { elem: e })))
                }
                hir::TypeKind::Variant { arms } => {
                    let mut mir_arms = Vec::with_capacity(arms.len());
                    let mut err = None;
                    for a in arms {
                        match &a.payload {
                            Some(p) => match collections_type_idx_of(p, m, out, memo, visiting) {
                                Ok(t) => mir_arms.push(VariantArm {
                                    name: a.name.clone(),
                                    payload: Some(t),
                                }),
                                Err(e) => {
                                    err = Some(e);
                                    break;
                                }
                            },
                            None => mir_arms.push(VariantArm {
                                name: a.name.clone(),
                                payload: None,
                            }),
                        }
                    }
                    err.map_or_else(
                        || {
                            Ok(out.intern_type(MirType::Variant(VariantTypeRef {
                                owner_module: m.id_text.clone(),
                                name: td.id_text.clone(),
                                arms: mir_arms,
                            })))
                        },
                        Err,
                    )
                }
                hir::TypeKind::Closure(sig) => {
                    let mut params = Vec::with_capacity(sig.params.len());
                    for param in &sig.params {
                        let ty = collections_type_idx_of(param, m, out, memo, visiting)?;
                        // A function value has the same readonly record
                        // parameters as the definition it points at.
                        let ty = match out.types.get(ty as usize).cloned() {
                            Some(MirType::Record(record)) => out.intern_type(MirType::RecordView(record)),
                            _ => ty,
                        };
                        params.push(ty);
                    }
                    let result = collections_type_idx_of(
                        &sig.result,
                        m,
                        out,
                        memo,
                        visiting,
                    )?;
                    Ok(out.intern_type(MirType::Closure(FnSig { params, result })))
                }
                // PLAN-961: numeric type-table entries intern 1:1.
                hir::TypeKind::I8 => Ok(out.intern_type(MirType::I8)),
                hir::TypeKind::U8 => Ok(out.intern_type(MirType::U8)),
                hir::TypeKind::U32 => Ok(out.intern_type(MirType::U32)),
                hir::TypeKind::I64 => Ok(out.intern_type(MirType::I64)),
                hir::TypeKind::U64 => Ok(out.intern_type(MirType::U64)),
                hir::TypeKind::F32 => Ok(out.intern_type(MirType::F32)),
                hir::TypeKind::F64 => Ok(out.intern_type(MirType::F64)),
                // PLAN-964 (L-21/L-16): nil maps to the zero-width Nil
                // type; an object maps structurally by its elem (the
                // shared cell is the MIR Object shape).
                hir::TypeKind::Nil => Ok(out.intern_type(MirType::Nil)),
                hir::TypeKind::Dyn => Ok(out.intern_type(MirType::Dyn)),
                hir::TypeKind::Object { elem } => {
                    let e = collections_type_idx_of(elem, m, out, memo, visiting)?;
                    Ok(out.intern_type(MirType::Object { elem: e }))
                }
                hir::TypeKind::ExternHandle { name } => {
                    Ok(out.intern_type(MirType::ExternHandle(ExternHandleRef {
                        owner_module: m.id_text.clone(),
                        name: name.clone(),
                    })))
                }
                other => Err(AdapterError::uns(
                    "lower.type-use",
                    format!("type kind {:?} is outside the av.collections/1 source surface", other),
                )),
            };
            visiting.remove(tid);
            let idx = mapped?;
            memo.insert(*tid, idx);
            Ok(idx)
        }
    }
}

fn owned_type_idx_of(
    u: &hir::TypeUse,
    m: &hir::Module,
    out: &mut MirModule,
    memo: &mut std::collections::BTreeMap<hir::TypeId, TypeIdx>,
    visiting: &mut std::collections::BTreeSet<hir::TypeId>,
) -> Result<TypeIdx, AdapterError> {
    match u {
        hir::TypeUse::Builtin(b) => match b {
            hir::BuiltinType::I32 => Ok(out.intern_type(MirType::I32)),
            // PLAN-961 numeric surface: 1:1 builtin→MIR type intern.
            hir::BuiltinType::I8 => Ok(out.intern_type(MirType::I8)),
            hir::BuiltinType::U8 => Ok(out.intern_type(MirType::U8)),
            hir::BuiltinType::U32 => Ok(out.intern_type(MirType::U32)),
            hir::BuiltinType::I64 => Ok(out.intern_type(MirType::I64)),
            hir::BuiltinType::U64 => Ok(out.intern_type(MirType::U64)),
            hir::BuiltinType::F32 => Ok(out.intern_type(MirType::F32)),
            hir::BuiltinType::F64 => Ok(out.intern_type(MirType::F64)),
            hir::BuiltinType::Bool => Ok(out.intern_type(MirType::Bool)),
            hir::BuiltinType::Char => Ok(out.intern_type(MirType::Char)),
            hir::BuiltinType::StrOwned => Ok(out.intern_type(MirType::Str)),
            hir::BuiltinType::StrSlice => Ok(out.intern_type(MirType::StrView)),
            // PLAN-862: Unit is a RESULT type of the entry-unit profile,
            // which this owned-profile lowering never sees (defense).
            hir::BuiltinType::Unit
                if out.is_host_console_profile()
                    || out.is_closures_profile()
                    // PLAN-968: console intrinsics in scheduler modules
                    // carry the same unit result seam (the module's defs
                    // carry __sched_ intrinsics).
                    || m.defs.iter().any(|d| {
                        matches!(&d.kind, hir::DefKind::Intrinsic { symbol, .. }
                            if symbol.starts_with("__sched_"))
                    })
                    // PLAN-1026: the py lane — console print intrinsics
                    // (Unit results) in a foreign-carrying module.
                    || m.defs.iter().any(|d| {
                        matches!(&d.kind, hir::DefKind::Foreign { .. })
                    })
                    // PLAN-982 (Q-982-2 step 2): the sys script lane —
                    // console print/eprint/say intrinsics (Unit results)
                    // in plain aggregates app modules.
                    || m.defs.iter().any(|d| {
                        matches!(&d.kind, hir::DefKind::Intrinsic { symbol, .. }
                            if symbol.starts_with("auto.console."))
                    })
                    // PLAN-117（round-26）：元素视图面（collections 域事件道）——
                    // 数组字面量的 ListPush 效果位是 Unit（collections 面
                    // 同约定：效果语句无槽位）。
                    || out
                        .capabilities
                        .iter()
                        .any(|c| c == ace_av_core::contract::AGE_ELEM_VIEW_CAPABILITY) =>
            {
                Ok(out.intern_type(MirType::Unit))
            }
            hir::BuiltinType::Unit => {
                Err(AdapterError::uns(
                    "lower.type-use",
                    "the unit result type belongs to the av.entry-unit/1 profile".to_string(),
                ))
            }
        },
        hir::TypeUse::Ref(tid) => {
            if let Some(idx) = memo.get(tid) {
                return Ok(*idx);
            }
            if !visiting.insert(*tid) {
                return Err(AdapterError::inv(
                    "mir.type-cycle",
                    format!("record type id {} participates in a type cycle", tid.0),
                ));
            }
            let td = m.types.get(tid.0 as usize).ok_or_else(|| {
                AdapterError::inv("lower.type-ref", format!("type id {} out of range", tid.0))
            })?;
            let mapped = match &td.kind {
                hir::TypeKind::I32 => Ok(out.intern_type(MirType::I32)),
                hir::TypeKind::Bool => Ok(out.intern_type(MirType::Bool)),
                // Named text kinds (PLAN-770 type-table entries): `str`,
                // `Str`, `char` arrive as Ref uses in the text-record domain.
                hir::TypeKind::Str => Ok(out.intern_type(MirType::StrView)),
                hir::TypeKind::StrOwned => Ok(out.intern_type(MirType::Str)),
                hir::TypeKind::Char => Ok(out.intern_type(MirType::Char)),
                // PLAN-981 B-W1（IF-981-PROOF-AV）：PLAN-961 的数值**具名**类型表
                // 条目（AGE 作者面发 f32 类型表——场景位置/尺寸值函数）按
                // mir_verify 既有契约映射（"owned 吸收 data 面"：I64/U64/F32/
                // F64/窄整数在 owned profile 已合法），不再整模块具名拒。
                hir::TypeKind::F32 => Ok(out.intern_type(MirType::F32)),
                hir::TypeKind::F64 => Ok(out.intern_type(MirType::F64)),
                hir::TypeKind::I64 => Ok(out.intern_type(MirType::I64)),
                hir::TypeKind::U64 => Ok(out.intern_type(MirType::U64)),
                hir::TypeKind::I8 => Ok(out.intern_type(MirType::I8)),
                hir::TypeKind::U8 => Ok(out.intern_type(MirType::U8)),
                hir::TypeKind::U32 => Ok(out.intern_type(MirType::U32)),
                hir::TypeKind::Record(shape) => {
                    let mut fields = Vec::with_capacity(shape.fields.len());
                    let mut err = None;
                    for f in &shape.fields {
                        match owned_type_idx_of(&f.ty, m, out, memo, visiting) {
                            Ok(t) => fields.push(MirFieldDef {
                                name: f.name.clone(),
                                ty: t,
                            }),
                            Err(e) => {
                                err = Some(e);
                                break;
                            }
                        }
                    }
                    err.map_or_else(
                        || {
                            Ok(out.intern_type(MirType::Record(RecordTypeRef {
                                owner_module: m.id_text.clone(),
                                name: td.id_text.clone(),
                                fields,
                            })))
                        },
                        Err,
                    )
                }
                // PLAN-117（B-05 S1b）：动态值词表（PLAN-964/824）在 AGE 事件
                // 程序道放行——json.parse 链（Dyn 结果/Object coerce/Nil 判定/
                // Object 装载）。静态规则仍由共享 verify 持有。
                hir::TypeKind::Dyn => Ok(out.intern_type(MirType::Dyn)),
                hir::TypeKind::Nil => Ok(out.intern_type(MirType::Nil)),
                hir::TypeKind::Object { elem } => {
                    let e = owned_type_idx_of(elem, m, out, memo, visiting)?;
                    Ok(out.intern_type(MirType::Object { elem: e }))
                }
                hir::TypeKind::ExternHandle { name } => {
                    Ok(out.intern_type(MirType::ExternHandle(ExternHandleRef {
                        owner_module: m.id_text.clone(),
                        name: name.clone(),
                    })))
                }
                // PLAN-117（round-26）：collections 域事件文档的 List 类型表
                // 条目（view-data 初值 `[]` 物化 = List(Dyn)；与 collections
                // mapper 同律——plain `str` 元素位落 owned Str）。
                hir::TypeKind::Array { len, elem } => {
                    let e = owned_type_idx_of(elem, m, out, memo, visiting)?;
                    Ok(out.intern_type(MirType::Array(ace_av_core::mir::ArrayTypeRef {
                        len: *len,
                        elem: e,
                    })))
                }
                hir::TypeKind::List { elem } => {
                    let plain_str_elem = match elem {
                        hir::TypeUse::Builtin(hir::BuiltinType::StrSlice) => true,
                        hir::TypeUse::Ref(tid) => matches!(
                            m.types.get(tid.0 as usize).map(|t| &t.kind),
                            Some(hir::TypeKind::Str)
                        ),
                        _ => false,
                    };
                    let e = owned_type_idx_of(elem, m, out, memo, visiting)?;
                    let e = if plain_str_elem {
                        out.intern_type(MirType::Str)
                    } else {
                        e
                    };
                    Ok(out.intern_type(MirType::List(ListTypeRef { elem: e })))
                }
                other => Err(AdapterError::uns(
                    "lower.type-use",
                    format!("type kind {:?} is outside the av.owned/1 profile", other),
                )),
            };
            visiting.remove(tid);
            let idx = mapped?;
            memo.insert(*tid, idx);
            Ok(idx)
        }
    }
}

// ---------------------------------------------------------------------------
// Function lowering
// ---------------------------------------------------------------------------

/// Where a segment hands control when it completes without its own
/// terminator: a concrete block (loop latch / inherited continuation) or
/// the ON-DEMAND after-if join (F798-R7-05).
#[derive(Clone, Copy)]
enum Exit {
    Block(BlockId),
    Join(usize),
}

/// A concrete block or a continuation created by the first incoming edge.
/// Terminating branches and loops without breaks need no continuation.
#[derive(Clone, Copy)]
enum Start {
    Block(BlockId),
    JoinOnDemand(usize),
    LoopExit(usize),
}

/// One pending HIR-block segment: lower stmts from `stmt_idx` into the
/// start block; when the segment completes without its own terminator,
/// jump to `exit` (after-if join / loop latch / inherited continuation).
#[derive(Clone, Copy)]
struct UnwindTarget {
    exit: BlockId,
    kind: SlotId,
    message: SlotId,
    enclosing_views: usize,
}

struct Task {
    hir_block: hir::BlockId,
    unwind: Option<UnwindTarget>,
    scoped_views: Vec<SlotId>,
    stmt_idx: usize,
    mir_block: Start,
    exit: Option<Exit>,
}

/// Exact size of the lowering traversal `Task` cell for admission-accounting tests.
pub fn traversal_task_bytes() -> usize {
    std::mem::size_of::<Task>()
}

fn grow_emission<T>(
    values: &mut Vec<T>,
    live: &mut usize,
    reserve: &mut dyn FnMut(usize) -> Result<(), String>,
) -> Result<(), AdapterError> {
    if values.len() < values.capacity() {
        return Ok(());
    }
    let capacity = values
        .capacity()
        .checked_mul(2)
        .map(|n| n.max(4))
        .ok_or_else(|| AdapterError::resource("emission capacity overflow".into()))?;
    reserve_emission_capacity(values, capacity, live, reserve)
}

fn reserve_emission_capacity<T>(
    values: &mut Vec<T>,
    capacity: usize,
    live: &mut usize,
    reserve: &mut dyn FnMut(usize) -> Result<(), String>,
) -> Result<(), AdapterError> {
    if capacity <= values.capacity() {
        return Ok(());
    }
    let overflow = || AdapterError::resource("emission capacity overflow".into());
    let old = values
        .capacity()
        .checked_mul(std::mem::size_of::<T>())
        .ok_or_else(overflow)?;
    let bytes = capacity
        .checked_mul(std::mem::size_of::<T>())
        .ok_or_else(overflow)?;
    let temporary = live.checked_add(bytes).ok_or_else(overflow)?;
    reserve(temporary).map_err(AdapterError::resource)?;
    values
        .try_reserve_exact(capacity - values.len())
        .map_err(|e| AdapterError::resource(format!("emission allocation: {e}")))?;
    debug_assert_eq!(values.capacity(), capacity);
    *live = temporary - old;
    reserve(*live).map_err(AdapterError::resource)?;
    Ok(())
}

fn emission_vec<T>(
    capacity: usize,
    live: &mut usize,
    reserve: &mut Option<&mut dyn FnMut(usize) -> Result<(), String>>,
) -> Result<Vec<T>, AdapterError> {
    if let Some(reserve) = reserve {
        let mut values = Vec::new();
        reserve_emission_capacity(&mut values, capacity, live, *reserve)?;
        Ok(values)
    } else {
        Ok(Vec::with_capacity(capacity))
    }
}

/// Unit metadata is owned alongside the function emitter, rather than
/// absorbed into its mutable array subtotal. `function_bytes` protects the
/// returned function while the outer unit finishes its tables and drops its
/// temporary definition index.
struct UnitMetadata<'budget> {
    bytes: usize,
    map_bytes: usize,
    function_bytes: usize,
    reserve: &'budget mut dyn FnMut(usize) -> Result<(), String>,
}

impl UnitMetadata<'_> {
    fn resize(&mut self, bytes: usize) -> Result<(), AdapterError> {
        let total = bytes
            .checked_add(self.function_bytes)
            .ok_or_else(|| AdapterError::resource("unit metadata capacity overflow".into()))?;
        (self.reserve)(total).map_err(AdapterError::resource)?;
        self.bytes = bytes;
        Ok(())
    }

    fn add(&mut self, bytes: usize) -> Result<(), AdapterError> {
        let next = self
            .bytes
            .checked_add(bytes)
            .ok_or_else(|| AdapterError::resource("unit metadata capacity overflow".into()))?;
        self.resize(next)
    }

    fn release(&mut self, bytes: usize) -> Result<(), AdapterError> {
        self.resize(self.bytes - bytes)
    }

    fn array<T>(&mut self, values: &mut Vec<T>, capacity: usize) -> Result<(), AdapterError> {
        let offset = self.function_bytes;
        reserve_emission_capacity(values, capacity, &mut self.bytes, &mut |bytes| {
            let total = bytes
                .checked_add(offset)
                .ok_or("unit metadata capacity overflow")?;
            (self.reserve)(total)
        })
    }

    fn grow<T>(&mut self, values: &mut Vec<T>) -> Result<(), AdapterError> {
        if values.len() < values.capacity() {
            return Ok(());
        }
        let capacity = values
            .capacity()
            .checked_mul(2)
            .map(|n| n.max(4))
            .ok_or_else(|| AdapterError::resource("unit metadata capacity overflow".into()))?;
        self.array(values, capacity)
    }

    fn map_entry(&mut self) -> Result<(), AdapterError> {
        // libstd B=6: a leaf holds 11 key/value pairs, and an internal node
        // has 12 child pointers. One full internal allocation per insertion
        // is a conservative bound for this single live BTreeMap, including
        // a split; its entire fee is released after the map actually drops.
        let node = 64
            + 11 * (std::mem::size_of::<u32>() + std::mem::size_of::<CalleeRef>())
            + 12 * std::mem::size_of::<usize>();
        self.add(node)?;
        self.map_bytes += node;
        Ok(())
    }
}

fn metadata_vec<T>(
    capacity: usize,
    metadata: &mut Option<UnitMetadata<'_>>,
) -> Result<Vec<T>, AdapterError> {
    if let Some(metadata) = metadata {
        let mut values = Vec::new();
        metadata.array(&mut values, capacity)?;
        Ok(values)
    } else {
        Ok(Vec::with_capacity(capacity))
    }
}

fn metadata_text(
    parts: &[&str],
    metadata: &mut Option<UnitMetadata<'_>>,
) -> Result<String, AdapterError> {
    let bytes = parts
        .iter()
        .try_fold(0usize, |bytes, part| bytes.checked_add(part.len()))
        .ok_or_else(|| AdapterError::resource("unit text capacity overflow".into()))?;
    if let Some(metadata) = metadata {
        metadata.add(bytes)?;
    }
    let mut text = String::with_capacity(bytes);
    for part in parts {
        text.push_str(part);
    }
    Ok(text)
}

fn intern_type_reserved(
    out: &mut MirModule,
    ty: MirType,
    payload: usize,
    metadata: &mut Option<UnitMetadata<'_>>,
) -> Result<TypeIdx, AdapterError> {
    let Some(metadata) = metadata else {
        return Ok(out.intern_type(ty));
    };
    if let Some(index) = out.types.iter().position(|existing| *existing == ty) {
        drop(ty);
        metadata.release(payload)?;
        return Ok(index as TypeIdx);
    }
    metadata.grow(&mut out.types)?;
    out.types.push(ty);
    Ok(out.types.len() as TypeIdx - 1)
}

fn intern_import_reserved(
    out: &mut MirModule,
    import: MirImport,
    metadata: &mut Option<UnitMetadata<'_>>,
) -> Result<ImportIdx, AdapterError> {
    let Some(metadata) = metadata else {
        return Ok(out.intern_import(import));
    };
    if let Some(index) = out.imports.iter().position(|existing| *existing == import) {
        let bytes = import.symbol.capacity();
        drop(import);
        metadata.release(bytes)?;
        return Ok(index as ImportIdx);
    }
    metadata.grow(&mut out.imports)?;
    out.imports.push(import);
    Ok(out.imports.len() as ImportIdx - 1)
}

struct FnLower<'a, 'budget> {
    hir_module: &'a hir::Module,
    body: &'a hir::Body,
    def_map: &'a BTreeMap<u32, CalleeRef>,
    out: &'a mut MirModule,
    slot_of_local: Vec<SlotId>,
    /// MIR type index per BASE slot (owned lowering's transfer-vs-copy).
    slot_ty_cache: Vec<TypeIdx>,
    base_slots: u32,
    extra_slots: Vec<MirSlot>,
    t_i32: TypeIdx,
    t_bool: TypeIdx,
    /// Data-profile lowering (av.data/1): enables record type mapping and
    /// the record expression/statement arms.
    data: bool,
    /// Owned-profile lowering (av.owned/1, PLAN-821): subsumes `data` and
    /// adds the text/ownership surface (str ops, clone/move, borrow views).
    owned: bool,
    age_text_display: bool,
    ty_memo: BTreeMap<hir::TypeId, TypeIdx>,
    ty_visiting: std::collections::BTreeSet<hir::TypeId>,
    /// 服务级信用计量（差额表 #6a）：本函数已计入的 gfx 调用点信用合计。
    /// 每函数一个降低器实例——重置即"每回调"的静态近似。超过
    /// [`GFX_CALLBACK_CREDIT_BUDGET`] 的调用点具名拒（零效果）；动态逐调用
    /// 计费与 sticky 拒归宿主车道（UI058）消费同一费率表。
    gfx_credits: u32,
    blocks: Vec<MirBlock>,
    /// Current open MIR block cursor.
    cur: BlockId,
    /// Whether the current segment already emitted its terminator.
    terminated: bool,
    /// (header, exit) per HIR LoopId. A tail loop may have no exit edge.
    loop_targets: Vec<(BlockId, Option<BlockId>)>,
    unwind: Option<UnwindTarget>,
    scoped_views: Vec<SlotId>,
    func_index: u32,
    /// Running flat instruction counter — emission order equals block-major
    /// order because blocks are created in order and never revisited.
    flat: u32,
    /// R2-F08' mut-record write-back: the t_MutRet wrapper type of THIS
    /// function (None = no mut record params) and the param slots to wrap.
    mut_wrap_ty: Option<TypeIdx>,
    mut_param_slots: Vec<SlotId>,
    /// R2-F08' call-site: (BorrowMut temp, borrowed local slot) pairs.
    mut_borrow_temps: Vec<(SlotId, SlotId)>,

    /// R3-F07 retained interface facts: param modes per def id for
    /// BODY-LESS scaffold defs (D828 single-function documents carry no
    /// body table for unchanged functions; the wrapper ABI needs the
    /// callee's mut-record param positions, which the document's type
    /// section cannot express). Captured where the real bodies exist.
    sig_mode_overrides: BTreeMap<String, Vec<hir::ParamMode>>,
    /// Outstanding temporary view tokens on the current control-flow path.
    pending_temp_views: Vec<SlotId>,
    spans: Vec<(u32, SpanInfo)>,
    block_span_pcs: Option<Vec<(BlockId, u32)>>,
    /// Whether block 0 got a real (non-placeholder) terminator.
    root_wired: bool,
    /// After-if join cells (F798-R7-05): `None` until some arm falls
    /// through (or a continuation with remaining statements starts) —
    /// a both-arms-terminated `if` never materializes its join.
    pending_joins: Vec<Option<BlockId>>,
    /// PLAN-909: cell-represented locals of THIS body (local table
    /// indices). Shared-capture sources in this body, plus — when this
    /// body is itself a closure body — its cell capture fields (Shared
    /// mode, or Move over a mutable scalar = the private env cell). Their
    /// slots carry `List<T>`; every read/write routes through index 0.
    cell_locals: BTreeSet<usize>,
    /// PLAN-912: the closure fact provider (whole-module scan or verified
    /// credential) — the ONE source of callee environment facts at
    /// creation sites.
    closure_facts: &'a dyn ClosureFacts,
    emission_reserve: Option<&'budget mut dyn FnMut(usize) -> Result<(), String>>,
    emission_bytes: usize,
}

impl<'a, 'budget> FnLower<'a, 'budget> {
    fn reserve_owned(&mut self, bytes: usize) -> Result<(), AdapterError> {
        if let Some(reserve) = self.emission_reserve.as_mut() {
            let next = self
                .emission_bytes
                .checked_add(bytes)
                .ok_or_else(|| AdapterError::resource("owned emission capacity overflow".into()))?;
            reserve(next).map_err(AdapterError::resource)?;
            self.emission_bytes = next;
        }
        Ok(())
    }

    fn release_owned(&mut self, bytes: usize) -> Result<(), AdapterError> {
        if let Some(reserve) = self.emission_reserve.as_mut() {
            self.emission_bytes -= bytes;
            reserve(self.emission_bytes).map_err(AdapterError::resource)?;
        }
        Ok(())
    }

    fn push_task(&mut self, stack: &mut Vec<Task>, task: Task) -> Result<(), AdapterError> {
        if let Some(reserve) = self.emission_reserve.as_mut() {
            grow_emission(stack, &mut self.emission_bytes, *reserve)?;
        }
        stack.push(task);
        Ok(())
    }

    /// The HIR TypeUse of an expression (declared type).
    fn expr_ty_hir(&self, eid: hir::ExprId) -> Result<hir::TypeUse, AdapterError> {
        self.body
            .exprs
            .get(eid.0 as usize)
            .map(|e| e.ty)
            .ok_or_else(|| {
                AdapterError::inv("lower.expr-ref", format!("expr {} out of range", eid.0))
            })
    }

    /// PLAN-864: whether this lowering targets the av.collections/1
    /// profile (the module profile is the flag — no signature threading).
    /// PLAN-117（B-05 S1b）：checked 域 JSON 值面——模块要求 `json.value/1`
    /// 时放行动态值表达式臂（DynCast/NilLit/ObjectCtor/Get/Set；与
    /// collections 道同一 MIR 指令族，profile 准入由 mir_verify 的
    /// dynamic_values()/json 能力臂持有）。
    fn json_values(&self) -> bool {
        self.out
            .capabilities
            .iter()
            .any(|c| c == ace_av_core::json_value::CATEGORY)
    }

    /// PLAN-117（round-26）：collections 域事件道（元素视图面标记盖戳）——
    /// LIST_* 表达式臂的 owned-profile 准入门。
    fn collections_event(&self) -> bool {
        self.out
            .capabilities
            .iter()
            .any(|c| c == AGE_ELEM_VIEW_CAPABILITY)
    }

    fn collections(&self) -> bool {
        // PLAN-105 T-02（U03 真语料 016）：TEXT_DISPLAY 在 data/owned 模块的
        // ABC 准入里本就允许（`abc.rs` `family.allows_data_tags()`），此前只在
        // adapter 侧被 collections/closures 门挡住——放开 data/owned，组件面
        // `text .intField` 才能在该车道 lowering。
        self.out.is_collections_profile()
            || self.out.is_closures_profile()
            // PLAN-105 T-02（U03 真语料 016）：声明了受检文本入口能力
            // （`ac.runtime.text.v1`）的 data/owned 模块——组件面 int 文本叶的
            // `TEXT_DISPLAY` 只在这里放开（其它模块保持原拒绝面）。
            || (self.out.has_text_entry_capability()
                && (self.out.is_data_profile() || self.out.is_owned_profile()))
    }

    /// PLAN-864 / PLAN-1035 (F34): HIR-level owned classification for a List
    /// element type (mirrors verify's shared rule): any resource leaf, or a
    /// record reaching one, or a nested list/closure/object cell.
    fn hir_elem_owned(&self, list_expr: hir::ExprId) -> Result<bool, AdapterError> {
        let ty = self.expr_ty_hir(list_expr)?;
        let Some(hir::TypeUse::Ref(tid)) = Some(ty) else {
            return Ok(false);
        };
        let elem = match self.hir_module.types.get(tid.0 as usize).map(|t| &t.kind) {
            Some(hir::TypeKind::List { elem }) | Some(hir::TypeKind::Array { elem, .. }) => elem,
            _ => return Ok(false),
        };
        Ok(match elem {
            hir::TypeUse::Builtin(hir::BuiltinType::StrOwned) => true,
            hir::TypeUse::Builtin(_) => false,
            hir::TypeUse::Ref(e) => {
                match self.hir_module.types.get(e.0 as usize).map(|t| &t.kind) {
                    Some(hir::TypeKind::StrOwned)
                    | Some(hir::TypeKind::Variant { .. })
                    | Some(hir::TypeKind::Closure(_))
                    | Some(hir::TypeKind::Function(_))
                    | Some(hir::TypeKind::Object { .. })
                    | Some(hir::TypeKind::ExternHandle { .. }) => true,
                    // PLAN-1035 (F34): a record owns when its field closure
                    // reaches a resource leaf (the Str-only walk missed
                    // List/Variant/closure carriers — a List-only record
                    // element was treated as a copyable value).
                    Some(hir::TypeKind::Record(_)) => {
                        hir_record_reaches_resource(self.hir_module, *e)
                    }
                    // PLAN-962: a nested List/Array element owns its arena buffer.
                    Some(hir::TypeKind::List { .. }) | Some(hir::TypeKind::Array { .. }) => true,
                    _ => false,
                }
            }
        })
    }

    /// PLAN-864: the MIR element type of a List-typed expression.
    fn elem_vt_of(&mut self, list_e: hir::ExprId) -> Result<TypeIdx, AdapterError> {
        let Some(hir::TypeUse::Ref(tid)) = Some(self.expr_ty_hir(list_e)?) else {
            return Err(AdapterError::inv(
                "lower.list-type",
                "list receiver is not a ref type".to_string(),
            ));
        };
        let (Some(hir::TypeKind::List { elem }) | Some(hir::TypeKind::Array { elem, .. })) =
            self.hir_module.types.get(tid.0 as usize).map(|t| &t.kind)
        else {
            return Err(AdapterError::inv(
                "lower.list-type",
                "receiver is not a list".to_string(),
            ));
        };
        collections_type_idx_of(
            elem,
            self.hir_module,
            self.out,
            &mut self.ty_memo,
            &mut self.ty_visiting,
        )
    }

    fn read_list_place(
        &mut self,
        base: SlotId,
        index: SlotId,
        elem: TypeIdx,
        sp: Option<SpanInfo>,
    ) -> Result<SlotId, AdapterError> {
        let place_ty = self
            .out
            .intern_type(MirType::Place(ace_av_core::mir::ListTypeRef { elem }));
        let place = self.temp_ty(place_ty)?;
        self.emit(
            MirInstr::ListPlace {
                dst: place,
                base,
                index,
            },
            sp,
        )?;
        let dst = self.temp_ty(elem)?;
        self.emit(MirInstr::PlaceGet { dst, src: place }, sp)?;
        Ok(dst)
    }

    /// PLAN-864: the (list, index, path) of a TextLen operand that is an
    /// owned-element view shape — a bare `xs.get(i)` (whole Str element,
    /// empty path) or `xs.get(i).f[.g]` (FieldGet rooted at a ListGet).
    /// `None` for every other receiver (the owned text path handles it).
    fn list_projection_root(
        &self,
        operand: hir::ExprId,
    ) -> Result<Option<(hir::ExprId, hir::ExprId, Vec<hir::FieldId>)>, AdapterError> {
        match &self.body.exprs[operand.0 as usize].kind {
            hir::ExprKind::ListGet { list, index } => Ok(Some((*list, *index, Vec::new()))),
            hir::ExprKind::FieldGet { base, path } => {
                match &self.body.exprs[base.0 as usize].kind {
                    hir::ExprKind::ListGet { list, index } => {
                        Ok(Some((*list, *index, path.clone())))
                    }
                    _ => Ok(None),
                }
            }
            _ => Ok(None),
        }
    }

    fn new_block(&mut self) -> Result<BlockId, AdapterError> {
        if let Some(reserve) = self.emission_reserve.as_mut() {
            grow_emission(&mut self.blocks, &mut self.emission_bytes, *reserve)?;
        }
        self.blocks.push(MirBlock {
            instrs: vec![],
            // Placeholder; every created block is the target of exactly one
            // task and receives a real terminator before the walk ends.
            term: Terminator::Jump { target: u32::MAX },
        });
        Ok((self.blocks.len() - 1) as BlockId)
    }

    fn owned_text_view(&mut self, owned: SlotId, sp: Option<SpanInfo>) -> Result<SlotId, AdapterError> {
        let view_ty = self.out.intern_type(MirType::StrView);
        let view = self.temp_ty(view_ty)?;
        self.emit(
            MirInstr::View {
                dst: view,
                src: owned,
            },
            sp,
        )?;
        Ok(view)
    }

    // ---- PLAN-1026: the py reconstruction intrinsics' MIR ----------------

    fn py_k(
        &mut self,
        t: TypeIdx,
        c: MirConst,
        sp: Option<SpanInfo>,
    ) -> Result<SlotId, AdapterError> {
        let dst = self.temp_ty(t)?;
        let k = self.scalar_const(c)?;
        self.emit(MirInstr::Const { dst, value: k }, sp)?;
        Ok(dst)
    }

    fn py_bin(
        &mut self,
        op: BinOp,
        t: TypeIdx,
        lhs: SlotId,
        rhs: SlotId,
        sp: Option<SpanInfo>,
    ) -> Result<SlotId, AdapterError> {
        let dst = self.temp_ty(t)?;
        self.emit(MirInstr::Bin { op, dst, lhs, rhs }, sp)?;
        Ok(dst)
    }

    /// `__py_f64_bits(hi, lo)` — the exact f64 from the pair (the T-01
    /// frozen algorithm: normals only, the provider rejects the rest).
    /// Emitted inline: sign-mask arithmetic in i64, one multiply loop and
    /// one divide loop for the exponent, a final sign branch.
    #[allow(clippy::too_many_lines)]
    fn emit_py_f64_bits(
        &mut self,
        hi: SlotId,
        lo: SlotId,
        sp: Option<SpanInfo>,
    ) -> Result<SlotId, AdapterError> {
        let t32 = self.t_i32;
        let t64 = self.out.intern_type(MirType::I64);
        let tf = self.out.intern_type(MirType::F64);
        let num = |op: NumOp, ty: NumTy| BinOp::Num { op, ty };
        // per-word u32 ZERO-EXTEND: each i32 word is a raw 32-bit pattern
        // (mantissa/exponent bits — NOT a signed quantity). conv alone
        // sign-extends; ze(x) = conv(x) + ((conv(x>>31) & 1) << 32) adds
        // 2^32 exactly when bit 31 was set, reinterpreting the pattern as
        // its u32 value (F-1: the earlier shared hi-sign mask corrupted
        // every word with bit 31 set).
        let c31 = self.py_k(t32, MirConst::I32(31), sp)?;
        let one32 = self.py_k(t32, MirConst::I32(1), sp)?;
        let c32_64 = self.py_k(t64, MirConst::I64(32), sp)?;
        let one64 = self.py_k(t64, MirConst::I64(1), sp)?;
        let k32 = self.py_k(t64, MirConst::I64(1 << 32), sp)?;
        let sm = self.py_bin(num(NumOp::Shr, NumTy::I32), t32, hi, c31, sp)?;
        let ze32 = |me: &mut Self, x: SlotId| -> Result<SlotId, AdapterError> {
            let sm = me.py_bin(num(NumOp::Shr, NumTy::I32), t32, x, c31, sp)?;
            let sm64v = me.temp_ty(t64)?;
            me.emit(
                MirInstr::Conv {
                    dst: sm64v,
                    src: sm,
                },
                sp,
            )?;
            let bit = me.py_bin(num(NumOp::And, NumTy::I64), t64, sm64v, one64, sp)?;
            // (bit & 1) << 32 — one 32-bit shift, NOT two 31-bit shifts
            // (the earlier 31+31 form produced 2^62: 128.23701 corruption)
            let lift = me.py_bin(num(NumOp::Shl, NumTy::I64), t64, bit, c32_64, sp)?;
            let x64 = me.temp_ty(t64)?;
            me.emit(MirInstr::Conv { dst: x64, src: x }, sp)?;
            me.py_bin(num(NumOp::Add, NumTy::I64), t64, x64, lift, sp)
        };
        let h = ze32(self, hi)?;
        let l = ze32(self, lo)?;
        // e = (h >> 20) % 2048 ; mant = (h % 1048576) * 2^32 + l
        let c20 = self.py_k(t64, MirConst::I64(20), sp)?;
        let sh = self.py_bin(num(NumOp::Shr, NumTy::I64), t64, h, c20, sp)?;
        let c2048 = self.py_k(t64, MirConst::I64(2048), sp)?;
        let e = self.py_bin(num(NumOp::Rem, NumTy::I64), t64, sh, c2048, sp)?;
        let c1m = self.py_k(t64, MirConst::I64(1 << 20), sp)?;
        let hm = self.py_bin(num(NumOp::Rem, NumTy::I64), t64, h, c1m, sp)?;
        let mh = self.py_bin(num(NumOp::Mul, NumTy::I64), t64, hm, k32, sp)?;
        let mant = self.py_bin(num(NumOp::Add, NumTy::I64), t64, mh, l, sp)?;
        // sig = (2^52 + mant) as f64
        let k52 = self.py_k(t64, MirConst::I64(1 << 52), sp)?;
        let sm2 = self.py_bin(num(NumOp::Add, NumTy::I64), t64, k52, mant, sp)?;
        let sig = self.temp_ty(tf)?;
        self.emit(MirInstr::Conv { dst: sig, src: sm2 }, sp)?;
        // up = e - 1075
        let c1075 = self.py_k(t64, MirConst::I64(1075), sp)?;
        // p = 1.0 ; single |k| loop with a BRANCHLESS step factor:
        // step = t2*(1-nf) + 0.5*nf where nf = conv(sm) is 0.0/1.0 —
        // every step multiplies by exactly 2.0 or exactly 0.5 (IEEE
        // exact), so the two-loop form collapses into one loop of |k|
        // iterations.
        let p = self.py_k(tf, MirConst::F64Bits(1.0f64.to_bits()), sp)?;
        let t2 = self.py_k(tf, MirConst::F64Bits(2.0f64.to_bits()), sp)?;
        let half = self.py_k(tf, MirConst::F64Bits(0.5f64.to_bits()), sp)?;
        // kk (e - 1075) was folded above; recompute from e and c1075
        let kk = self.py_bin(num(NumOp::Sub, NumTy::I64), t64, e, c1075, sp)?;
        let c63 = self.py_k(t64, MirConst::I64(63), sp)?;
        let km = self.py_bin(num(NumOp::Shr, NumTy::I64), t64, kk, c63, sp)?;
        let onef = self.py_k(tf, MirConst::F64Bits(1.0f64.to_bits()), sp)?;
        // (kk >> 63) is -1/0; squaring gives exactly 1.0/0.0 — the STEP
        // selector (divide when kk < 0, i.e. |v| < 2^0... note this is the
        // EXPONENT's sign, NOT the f64 sign bit)
        let km_f = self.temp_ty(tf)?;
        self.emit(MirInstr::Conv { dst: km_f, src: km }, sp)?;
        let nfk01 = self.py_bin(num(NumOp::Mul, NumTy::F64), tf, km_f, km_f, sp)?;
        let inv_n = self.py_bin(num(NumOp::Sub, NumTy::F64), tf, onef, nfk01, sp)?;
        let t_leg = self.py_bin(num(NumOp::Mul, NumTy::F64), tf, t2, inv_n, sp)?;
        let h_leg = self.py_bin(num(NumOp::Mul, NumTy::F64), tf, half, nfk01, sp)?;
        let step = self.py_bin(num(NumOp::Add, NumTy::F64), tf, t_leg, h_leg, sp)?;
        // a = |kk| ; single loop q in 0..a { p *= step }
        let a = self.temp_ty(t64)?;
        let kx = self.py_bin(num(NumOp::Xor, NumTy::I64), t64, kk, km, sp)?;
        self.emit(
            MirInstr::Bin {
                op: num(NumOp::Sub, NumTy::I64),
                dst: a,
                lhs: kx,
                rhs: km,
            },
            sp,
        )?;
        let q = self.temp_ty(t64)?;
        let zq = self.py_k(t64, MirConst::I64(0), sp)?;
        self.emit(MirInstr::Copy { dst: q, src: zq }, sp)?;
        let c1_64 = self.py_k(t64, MirConst::I64(1), sp)?;
        let hdr = self.new_block()?;
        let body = self.new_block()?;
        let exit = self.new_block()?;
        self.set_term(Terminator::Jump { target: hdr });
        self.cur = hdr;
        self.terminated = false;
        let cq = self.temp_ty(self.t_bool)?;
        self.emit(
            MirInstr::Bin {
                op: num(NumOp::Lt, NumTy::I64),
                dst: cq,
                lhs: q,
                rhs: a,
            },
            sp,
        )?;
        self.set_term(Terminator::Branch {
            cond: cq,
            then: body,
            else_: exit,
        });
        self.cur = body;
        self.terminated = false;
        self.emit(
            MirInstr::Bin {
                op: num(NumOp::Mul, NumTy::F64),
                dst: p,
                lhs: p,
                rhs: step,
            },
            sp,
        )?;
        self.emit(
            MirInstr::Bin {
                op: num(NumOp::Add, NumTy::I64),
                dst: q,
                lhs: q,
                rhs: c1_64,
            },
            sp,
        )?;
        self.set_term(Terminator::Jump { target: hdr });
        self.cur = exit;
        self.terminated = false;
        // v = sig * p ; negate when the f64 sign bit (hi bit 31) is set —
        // BRANCHLESS multiply by exactly ±1.0 (F-1b: the earlier
        // add-of-double negation overflowed to ±inf past 2^1023).
        // mult = 1.0 - 2.0 * nfb where nfb = conv(sm & 1) is 0.0/1.0.
        let v0 = self.py_bin(num(NumOp::Mul, NumTy::F64), tf, sig, p, sp)?;
        let smb = self.py_bin(num(NumOp::And, NumTy::I32), t32, sm, one32, sp)?;
        let nfb = self.temp_ty(tf)?;
        self.emit(MirInstr::Conv { dst: nfb, src: smb }, sp)?;
        let two = self.py_k(tf, MirConst::F64Bits(2.0f64.to_bits()), sp)?;
        let twon = self.py_bin(num(NumOp::Mul, NumTy::F64), tf, two, nfb, sp)?;
        let onef = self.py_k(tf, MirConst::F64Bits(1.0f64.to_bits()), sp)?;
        let mult = self.py_bin(num(NumOp::Sub, NumTy::F64), tf, onef, twon, sp)?;
        let dst = self.py_bin(num(NumOp::Mul, NumTy::F64), tf, v0, mult, sp)?;
        Ok(dst)
    }

    /// PLAN-1129: `__py_sign_bit(v)` — 1 when the f64 `v` has its sign bit
    /// set, 0 otherwise, `-0.0` included. Emitted inline with the frozen
    /// numeric MIR only (no new instruction), and only inside the frozen
    /// float helper: every call site of a Python operation is one plain call
    /// of that helper, so this body never multiplies through user code.
    ///
    /// `v < 0.0` settles every negative value but `-0.0`, which compares
    /// equal to `0.0`. The sign of a zero is the one bit IEEE comparisons
    /// cannot see and Auto's float `/` traps on a zero divisor, so the zero
    /// arm reads it from the display of the exact f32 narrowing — which
    /// spells it `"0"` or `"-0"` (two bytes).
    ///
    /// Blocks are created in layout order; there is no back edge.
    fn emit_py_sign_bit(
        &mut self,
        v: SlotId,
        sp: Option<SpanInfo>,
    ) -> Result<SlotId, AdapterError> {
        type R<T> = Result<T, AdapterError>;
        let tf = self.out.intern_type(MirType::F64);
        let tf32 = self.out.intern_type(MirType::F32);
        let tstr = self.out.intern_type(MirType::Str);
        let t32 = self.t_i32;
        let tb = self.t_bool;
        let fcmp = |me: &mut Self, op: NumOp, l: SlotId, r: SlotId| -> R<SlotId> {
            me.py_bin(BinOp::Num { op, ty: NumTy::F64 }, tb, l, r, sp)
        };
        let enter = |me: &mut Self, block: BlockId| {
            me.cur = block;
            me.terminated = false;
        };
        // `dst = <const>` straight into an existing slot
        let set = |me: &mut Self, dst: SlotId, c: MirConst| -> R<()> {
            let k = me.scalar_const(c)?;
            me.emit(MirInstr::Const { dst, value: k }, sp)
        };

        // Assigned on every path that reaches the end.
        let dst = self.temp_ty(t32)?;
        let f_zero = self.py_k(tf, MirConst::F64Bits(0.0f64.to_bits()), sp)?;
        let n_two = self.py_k(t32, MirConst::I32(2), sp)?;
        let negative = fcmp(self, NumOp::Lt, v, f_zero)?;
        let is_zero = fcmp(self, NumOp::Eq, v, f_zero)?;

        // Every block, created in layout order.
        let b_zero = self.new_block()?;
        let b_nz = self.new_block()?;
        let b_one = self.new_block()?;
        let b_zero_val = self.new_block()?;
        let done = self.new_block()?;

        self.set_term(Terminator::Branch {
            cond: is_zero,
            then: b_zero,
            else_: b_nz,
        });
        // ---- non-zero: the comparison already saw the sign ----------------
        enter(self, b_nz);
        self.set_term(Terminator::Branch {
            cond: negative,
            then: b_one,
            else_: b_zero_val,
        });
        // ---- zero: only the display spells the sign -----------------------
        enter(self, b_zero);
        let narrow = self.temp_ty(tf32)?;
        self.emit(
            MirInstr::Conv {
                dst: narrow,
                src: v,
            },
            sp,
        )?;
        let text = self.temp_ty(tstr)?;
        self.emit(
            MirInstr::TextDisplay {
                dst: text,
                src: narrow,
            },
            sp,
        )?;
        let view = self.owned_text_view(text, sp)?;
        let len = self.temp_ty(t32)?;
        self.emit(MirInstr::StrLenBytes { dst: len, view }, sp)?;
        self.emit(MirInstr::BorrowEnd { token: view }, sp)?;
        let neg_zero = self.py_bin(BinOp::EqI32, tb, len, n_two, sp)?;
        self.set_term(Terminator::Branch {
            cond: neg_zero,
            then: b_one,
            else_: b_zero_val,
        });
        // ---- the two outcomes ----------------------------------------------
        enter(self, b_one);
        set(self, dst, MirConst::I32(1))?;
        self.set_term(Terminator::Jump { target: done });
        enter(self, b_zero_val);
        set(self, dst, MirConst::I32(0))?;
        self.set_term(Terminator::Jump { target: done });

        enter(self, done);
        Ok(dst)
    }

    /// `__py_staged_text(len)` — the word-wise readback loop: an owned Str
    /// assembled from `py_str_word` calls. PLAN-1094: the staged lane is
    /// CODEPOINT-wise (UTF-32-LE words), so one word is exactly one Unicode
    /// scalar — the loop strides `i < len`, converts each word directly
    /// (`CharFromCodepoint`, no per-byte ASCII extraction) and appends.
    /// NUL is a normal scalar. Every view is minted AND borrow-ended inside
    /// the body block (the statement-tail epilogue cannot end loop-body
    /// views on zero-iteration paths — the watermark is advanced past them
    /// at the end).
    fn emit_py_staged_text(
        &mut self,
        len: SlotId,
        sp: Option<SpanInfo>,
    ) -> Result<SlotId, AdapterError> {
        let t32 = self.t_i32;
        let tb = self.t_bool;
        let tview = self.out.intern_type(MirType::StrView);
        let tstr = self.out.intern_type(MirType::Str);
        let tch = self.out.intern_type(MirType::Char);
        // the callee fn indexes: __py_dlen (module fn) and py_str_word (foreign)
        let dlen_fn = self.fn_index_of("__py_dlen").ok_or_else(|| {
            AdapterError::inv("py.intrinsic", "the __py_dlen helper fn is missing".into())
        })?;
        let word_decl = self
            .hir_module
            .defs
            .iter()
            .find_map(|d| match &d.kind {
                hir::DefKind::Foreign { declaration, .. }
                    if d.id_text == "py_str_word" || d.id_text.ends_with("py_str_word") =>
                {
                    Some(declaration.clone())
                }
                _ => None,
            })
            .ok_or_else(|| {
                AdapterError::inv("py.intrinsic", "the py_str_word op is missing".into())
            })?;
        // frame literals as VIEW consts (borrowing literals; no View mint)
        let lit1 = self.temp_ty(tview)?;
        let c1 = self.out.intern_const(MirConst::Str(
            b"p967.frame/1
r n 0

p 1
i "
            .to_vec()
            .into_boxed_slice(),
        ));
        self.emit(
            MirInstr::Const {
                dst: lit1,
                value: c1,
            },
            sp,
        )?;
        let lit2 = self.temp_ty(tview)?;
        let c2 = self.out.intern_const(MirConst::Str(
            b"
k 0
"
            .to_vec()
            .into_boxed_slice(),
        ));
        self.emit(
            MirInstr::Const {
                dst: lit2,
                value: c2,
            },
            sp,
        )?;
        let lmid = self.temp_ty(tview)?;
        let cm = self.out.intern_const(MirConst::Str(
            b"
"
            .to_vec()
            .into_boxed_slice(),
        ));
        self.emit(
            MirInstr::Const {
                dst: lmid,
                value: cm,
            },
            sp,
        )?;
        // dst = "" (owned accumulator)
        let dst = self.temp_ty(tstr)?;
        let cempty = self
            .out
            .intern_const(MirConst::Str(Vec::new().into_boxed_slice()));
        self.emit(MirInstr::Const { dst, value: cempty }, sp)?;
        // i = 0
        let i = self.temp_ty(t32)?;
        let i_zero = self.py_k(t32, MirConst::I32(0), sp)?;
        self.emit(
            MirInstr::Copy {
                dst: i,
                src: i_zero,
            },
            sp,
        )?;
        let hdr = self.new_block()?;
        let body = self.new_block()?;
        let exit = self.new_block()?;
        self.set_term(Terminator::Jump { target: hdr });
        self.cur = hdr;
        self.terminated = false;
        // cond: i < len (one word per codepoint — PLAN-1094: the staged
        // lane is codepoint-wise UTF-32-LE words)
        let c = self.temp_ty(tb)?;
        self.emit(
            MirInstr::Bin {
                op: BinOp::LtI32,
                dst: c,
                lhs: i,
                rhs: len,
            },
            sp,
        )?;
        self.set_term(Terminator::Branch {
            cond: c,
            then: body,
            else_: exit,
        });
        self.cur = body;
        self.terminated = false;
        // dl = __py_dlen(i); display + view (mint & end in-body)
        let dl = self.temp_ty(t32)?;
        self.emit(
            MirInstr::Call {
                callee: CalleeRef::Func(dlen_fn),
                dst: dl,
                args: vec![i],
            },
            sp,
        )?;
        let dl_s = self.temp_ty(tstr)?;
        self.emit(MirInstr::TextDisplay { dst: dl_s, src: dl }, sp)?;
        let dl_v = self.owned_text_view(dl_s, sp)?;
        let p2 = self.temp_ty(tstr)?;
        self.emit(
            MirInstr::StrConcat {
                dst: p2,
                lhs: lit1,
                rhs: dl_v,
            },
            sp,
        )?;
        self.emit(MirInstr::BorrowEnd { token: dl_v }, sp)?;
        let p2_v = self.owned_text_view(p2, sp)?;
        // the frozen value layout: "i <dlen> LF <value> LF" — the separator
        // newline between the length digits and the value digits
        let pm = self.temp_ty(tstr)?;
        self.emit(
            MirInstr::StrConcat {
                dst: pm,
                lhs: p2_v,
                rhs: lmid,
            },
            sp,
        )?;
        self.emit(MirInstr::BorrowEnd { token: p2_v }, sp)?;
        let pm_v = self.owned_text_view(pm, sp)?;
        let i_s = self.temp_ty(tstr)?;
        self.emit(MirInstr::TextDisplay { dst: i_s, src: i }, sp)?;
        let i_v = self.owned_text_view(i_s, sp)?;
        let p3 = self.temp_ty(tstr)?;
        self.emit(
            MirInstr::StrConcat {
                dst: p3,
                lhs: pm_v,
                rhs: i_v,
            },
            sp,
        )?;
        self.emit(MirInstr::BorrowEnd { token: pm_v }, sp)?;
        self.emit(MirInstr::BorrowEnd { token: i_v }, sp)?;
        let p3_v = self.owned_text_view(p3, sp)?;
        let frame = self.temp_ty(tstr)?;
        self.emit(
            MirInstr::StrConcat {
                dst: frame,
                lhs: p3_v,
                rhs: lit2,
            },
            sp,
        )?;
        self.emit(MirInstr::BorrowEnd { token: p3_v }, sp)?;
        // w = py_str_word(frame) — the call arg is a view of the frame
        let frame_v = self.owned_text_view(frame, sp)?;
        let w = self.temp_ty(t32)?;
        self.emit(
            MirInstr::ForeignCall {
                declaration: Box::new(word_decl),
                dst: w,
                args: vec![frame_v],
                callbacks: Vec::new(),
            },
            sp,
        )?;
        self.emit(MirInstr::BorrowEnd { token: frame_v }, sp)?;
        // PLAN-1094: each word IS one codepoint (UTF-32-LE staging) — the
        // frozen per-byte ASCII extraction is retired. NUL (codepoint 0)
        // is appended like any other char.
        let ch = self.temp_ty(tch)?;
        self.emit(MirInstr::CharFromCodepoint { dst: ch, code: w }, sp)?;
        let cs = self.temp_ty(tstr)?;
        self.emit(MirInstr::StrFromChar { dst: cs, ch }, sp)?;
        let cs_v = self.temp_ty(tview)?;
        self.emit(MirInstr::View { dst: cs_v, src: cs }, sp)?;
        let fresh = self.temp_ty(tstr)?;
        let acc_v = self.owned_text_view(dst, sp)?;
        self.emit(
            MirInstr::StrConcat {
                dst: fresh,
                lhs: acc_v,
                rhs: cs_v,
            },
            sp,
        )?;
        self.emit(MirInstr::BorrowEnd { token: acc_v }, sp)?;
        self.emit(MirInstr::BorrowEnd { token: cs_v }, sp)?;
        self.emit(MirInstr::Copy { dst, src: fresh }, sp)?;
        // i = i + 1 ; loop
        let one = self.py_k(t32, MirConst::I32(1), sp)?;
        self.emit(
            MirInstr::Bin {
                op: BinOp::AddI32,
                dst: i,
                lhs: i,
                rhs: one,
            },
            sp,
        )?;
        self.set_term(Terminator::Jump { target: hdr });
        self.cur = exit;
        self.terminated = false;
        Ok(dst)
    }

    /// The lowered fn index of a module fn by id_text (helpers + the py
    /// bridge's foreign ops are named functions in def order).
    fn fn_index_of(&self, name: &str) -> Option<u32> {
        self.hir_module
            .defs
            .iter()
            .position(|d| d.id_text == name || d.id_text.ends_with(name))
            .and_then(|di| self.def_map.get(&(di as u32)).cloned())
            .and_then(|c| match c {
                CalleeRef::Func(i) => Some(i),
                _ => None,
            })
            .map(|i| i as u32)
    }

    fn emit(&mut self, instr: MirInstr, span: Option<SpanInfo>) -> Result<(), AdapterError> {
        // PLAN-1190 (027): a StrView -> owned Str copy is `StrToOwned`, never
        // `Clone` (which rejects cross-type `StrView -> Str` in `mir.clone-type`).
        let instr = match instr {
            MirInstr::Clone { dst, src }
                if matches!(
                    (
                        self.out.types.get(self.slot_ty_all(dst) as usize),
                        self.out.types.get(self.slot_ty_all(src) as usize),
                    ),
                    (Some(MirType::Str), Some(MirType::StrView))
                ) =>
            {
                MirInstr::StrToOwned { dst, view: src }
            }
            other => other,
        };
        let fallible = matches!(
            instr,
            MirInstr::Call { .. }
                | MirInstr::CallClosure { .. }
                | MirInstr::ListGet { .. }
                | MirInstr::ListPlace { .. }
                | MirInstr::ObjectGet { .. }
                | MirInstr::ForeignCall { .. }
                | MirInstr::PlatformCall { .. }
                | MirInstr::HttpCall { .. }
                | MirInstr::SchedAwait { .. }
        );
        let result = instr.def_slot();
        self.emit_instr(instr, span)?;
        if let Some(unwind) = self.unwind.filter(|_| fallible) {
            let rejected = self.new_block()?;
            let normal = self.new_block()?;
            self.set_term(Terminator::Invoke {
                normal,
                unwind: rejected,
                message: unwind.message,
            });
            self.finish_unwind_edge(rejected, unwind, result)?;
            self.cur = normal;
            self.terminated = false;
        }
        Ok(())
    }

    fn finish_unwind_edge(
        &mut self,
        rejected: u32,
        unwind: UnwindTarget,
        result: Option<u32>,
    ) -> Result<(), AdapterError> {
        self.cur = rejected;
        self.terminated = false;
        // The rejected arm never consumes the call's result or executes
        // its success-side write-back. End the borrowed argument views
        // before entering catch/finally.
        let tokens = self.pending_temp_views.clone();
        for &token in tokens.iter().rev() {
            if Some(token) != result {
                self.emit_instr(MirInstr::BorrowEnd { token }, None)?;
            }
        }
        self.pending_temp_views = tokens;
        let scoped_views = self.scoped_views.clone();
        for &token in scoped_views.iter().skip(unwind.enclosing_views).rev() {
            self.emit_instr(MirInstr::BorrowEnd { token }, None)?;
        }
        self.scoped_views = scoped_views;
        let value = self.const_i32(4)?;
        self.emit_instr(
            MirInstr::Const {
                dst: unwind.kind,
                value,
            },
            None,
        )?;
        self.set_term(Terminator::Jump {
            target: unwind.exit,
        });
        Ok(())
    }

    fn emit_instr(&mut self, instr: MirInstr, span: Option<SpanInfo>) -> Result<(), AdapterError> {
        if let MirInstr::BorrowEnd { token } = &instr {
            self.scoped_views.retain(|view| view != token);
            if let Some(index) = self
                .pending_temp_views
                .iter()
                .rposition(|view| view == token)
            {
                self.pending_temp_views.remove(index);
            }
        }
        if let Some(reserve) = self.emission_reserve.as_mut() {
            grow_emission(
                &mut self.blocks[self.cur as usize].instrs,
                &mut self.emission_bytes,
                *reserve,
            )?;
        }
        self.blocks[self.cur as usize].instrs.push(instr);
        if let Some(sp) = span {
            if let Some(reserve) = self.emission_reserve.as_mut() {
                grow_emission(&mut self.spans, &mut self.emission_bytes, *reserve)?;
            }
            self.spans.push((self.flat, sp));
            if let Some(pcs) = &mut self.block_span_pcs {
                let ip = self.blocks[self.cur as usize].instrs.len() - 1;
                pcs.push((self.cur, ip as u32));
            }
        }
        self.flat += 1;
        Ok(())
    }

    /// Allocate (once) the join block of an on-demand join cell.
    fn join_block(&mut self, slot: usize) -> Result<BlockId, AdapterError> {
        if let Some(b) = self.pending_joins[slot] {
            return Ok(b);
        }
        let b = self.new_block()?;
        self.pending_joins[slot] = Some(b);
        Ok(b)
    }

    fn set_term(&mut self, term: Terminator) {
        self.blocks[self.cur as usize].term = term;
        self.terminated = true;
        if self.cur == 0 {
            self.root_wired = true;
        }
    }

    fn temp(&mut self, shape: ScalarShape) -> Result<SlotId, AdapterError> {
        let ty = match shape {
            ScalarShape::I32 => self.t_i32,
            ScalarShape::Bool => self.t_bool,
            _ => unreachable!("wide-scalar temps only exist in typed fixtures"),
        };
        self.temp_ty(ty)
    }

    /// Allocate a temp slot of an arbitrary (possibly record) MIR type.
    /// A temp of an already-interned type index (write-back unwrap).
    fn temp_ty_from_cache(&mut self, ty: TypeIdx) -> Result<SlotId, AdapterError> {
        self.temp_ty(ty)
    }

    /// R3-F08: text receivers take a VIEW. An owned-Str operand (e.g. an
    /// owned Str returned from a mut call) is VIEWed first — the str ops'
    /// MIR operands are StrView by contract; a view-typed operand passes
    /// through unchanged (same dispatch as TextToBorrowed).
    fn text_view_operand(
        &mut self,
        operand: &hir::ExprId,
        depth: u32,
    ) -> Result<SlotId, AdapterError> {
        // PLAN-105 W108：整 owned 文本元素作为文本操作数——LIST_FIELD_VIEW
        // 空路径（元素本体的非破坏视图；verify 按文本 concat 用域放行）。
        // 此前 eval 走 ListGet 位 → place-get owned 元素具名拒。
        if let hir::ExprKind::ListGet { list, index } =
            &self.body.exprs[operand.0 as usize].kind
        {
            let age_elem_view = self
                .out
                .capabilities
                .iter()
                .any(|c| c == ace_av_core::contract::AGE_ELEM_VIEW_CAPABILITY);
            if age_elem_view && self.hir_elem_owned(*list)? {
                let elem = self.elem_vt_of(*list)?;
                if matches!(self.out.types.get(elem as usize), Some(MirType::Str)) {
                    let l = self.eval_expr(*list, depth + 1)?;
                    let i = self.eval_expr(*index, depth + 1)?;
                    let view_ty = self.out.intern_type(MirType::StrView);
                    let view = self.temp_ty(view_ty)?;
                    self.emit(
                        MirInstr::ListFieldView {
                            dst: view,
                            base: l,
                            index: i,
                            path: Vec::new(),
                        },
                        None,
                    )?;
                    return Ok(view);
                }
            }
        }
        let v = self.eval_expr(*operand, depth)?;
        let src_ty = self.expr_ty(*operand)?;
        if matches!(self.out.types.get(src_ty as usize), Some(MirType::Str)) {
            let view_ty = self.out.intern_type(MirType::StrView);
            let view = self.temp_ty_from_cache(view_ty)?;
            let sp = None;
            self.emit(MirInstr::View { dst: view, src: v }, sp)?;
            Ok(view)
        } else {
            Ok(v)
        }
    }

    fn lower_dynamic_equality(
        &mut self,
        op: hir::BinOp,
        lhs: hir::ExprId,
        rhs: hir::ExprId,
        depth: u32,
        span: Option<SpanInfo>,
    ) -> Result<SlotId, AdapterError> {
        let left = self.eval_expr(lhs, depth)?;
        // Snapshot a possibly mutable local before evaluating the right operand.
        let lhs_type = self.expr_ty(lhs)?;
        let left_value = self.temp_ty(lhs_type)?;
        self.emit(MirInstr::Copy { dst: left_value, src: left }, span)?;
        let right = self.eval_expr(rhs, depth)?;
        let result = self.temp_ty(self.t_bool)?;
        let text = self.out.intern_type(MirType::Str);
        let test_right = self.new_block()?;
        let compare_text = self.new_block()?;
        let compare_int = self.new_block()?;
        let join = self.new_block()?;

        let left_is_text = self.temp_ty(self.t_bool)?;
        self.emit(
            MirInstr::DynIs { dst: left_is_text, src: left_value, ty: text },
            span,
        )?;
        self.set_term(Terminator::Branch {
            cond: left_is_text,
            then: test_right,
            else_: compare_int,
        });
        self.cur = test_right;
        self.terminated = false;
        let right_is_text = self.temp_ty(self.t_bool)?;
        self.emit(
            MirInstr::DynIs { dst: right_is_text, src: right, ty: text },
            span,
        )?;
        self.set_term(Terminator::Branch {
            cond: right_is_text,
            then: compare_text,
            else_: compare_int,
        });

        self.cur = compare_text;
        self.terminated = false;
        let pending_views = self.pending_temp_views.len();
        let left_text = self.temp_ty(text)?;
        let right_text = self.temp_ty(text)?;
        self.emit(
            MirInstr::DynTake { dst: left_text, src: left_value, ty: text },
            span,
        )?;
        self.emit(
            MirInstr::DynTake { dst: right_text, src: right, ty: text },
            span,
        )?;
        let lhs = self.owned_text_view(left_text, span)?;
        let rhs = self.owned_text_view(right_text, span)?;
        self.emit(
            MirInstr::StrCmp { eq: op == hir::BinOp::Eq, dst: result, lhs, rhs },
            span,
        )?;
        self.end_temp_views_since(pending_views)?;
        self.set_term(Terminator::Jump { target: join });

        self.cur = compare_int;
        self.terminated = false;
        let ty = self.t_i32;
        let lhs = self.temp_ty(ty)?;
        let rhs = self.temp_ty(ty)?;
        self.emit(MirInstr::DynTake { dst: lhs, src: left_value, ty }, span)?;
        self.emit(MirInstr::DynTake { dst: rhs, src: right, ty }, span)?;
        self.emit(
            MirInstr::Bin { op: map_binop(op)?, dst: result, lhs, rhs },
            span,
        )?;
        self.set_term(Terminator::Jump { target: join });

        self.cur = join;
        self.terminated = false;
        Ok(result)
    }

    /// R2-F08': map a BorrowMut argument TEMP back to the borrowed LOCAL
    /// slot (the temp was created by the BorrowMut arm's MOVE).
    fn mut_borrow_target(&self, arg_temp: SlotId) -> Option<SlotId> {
        self.mut_borrow_temps
            .iter()
            .find(|(t, _)| *t == arg_temp)
            .map(|(_, l)| *l)
    }

    /// R3-F08: the callee's MUT-RECORD param positions in signature
    /// order — exactly the wrapper's wb fields, in order. The modes lead
    /// the callee body's local table (HIR verify invariant); a BODY-LESS
    /// scaffold def (D828 single-function document) consults the retained
    /// [`Self::sig_mode_overrides`]. Record-ness reads the callee's own
    /// MIR signature (a mut record param maps to `Record`, a read-only
    /// one to `RecordView`) — the same fact `owned_fn_sig_for_def`
    /// interned the wrapper from.
    fn callee_mut_record_params(
        &self,
        callee_def: hir::DefId,
        callee_sig_ty: &Option<MirType>,
    ) -> Vec<usize> {
        let mut out = Vec::new();
        let def = self.hir_module.defs.get(callee_def.0 as usize);
        let modes: Option<Vec<hir::ParamMode>> = def
            .and_then(|d| match &d.kind {
                // PLAN-881: a method callee's mut-record params wrap
                // exactly like a free function's (modes are positional
                // facts of the body's param locals; the receiver is
                // params[0] with mode View).
                hir::DefKind::Function { body, .. } | hir::DefKind::Method { body, .. } => {
                    if body.0 == u32::MAX {
                        // Scaffold sentinel: no body — retained facts.
                        None
                    } else {
                        self.hir_module.bodies.get(body.0 as usize).map(|b| {
                            b.locals
                                .iter()
                                .filter(|l| l.role == hir::LocalRole::Param)
                                .map(|l| l.param_mode)
                                .collect()
                        })
                    }
                }
                _ => None,
            })
            .or_else(|| {
                def.map(|d| d.id_text.as_str())
                    .and_then(|id| self.sig_mode_overrides.get(id).cloned())
            });
        let Some(modes) = modes else {
            return out;
        };
        let Some(MirType::Fn(sig)) = callee_sig_ty else {
            return out;
        };
        for (pi, pt) in sig.params.iter().enumerate() {
            let mode = modes.get(pi).copied().unwrap_or(hir::ParamMode::View);
            if mode != hir::ParamMode::MutBorrow {
                continue;
            }
            if matches!(self.out.types.get(*pt as usize), Some(MirType::Record(_))) {
                out.push(pi);
            }
        }
        out
    }

    /// The MIR type of ANY slot (base or temp). `slot_ty_cache` covers the
    /// base slots only; temps live in `extra_slots`, so an owned-Str or
    /// record operand that happens to be a TEMP resolves here instead of
    /// indexing past the cache.
    fn slot_ty_all(&self, slot: SlotId) -> TypeIdx {
        let s = slot as usize;
        if s < self.slot_ty_cache.len() {
            self.slot_ty_cache[s]
        } else {
            self.extra_slots[s - self.slot_ty_cache.len()].ty
        }
    }

    /// PLAN-1153（026 真语料）：把动态行 `v` 推进记录元素列表 `l`。
    ///
    /// AGE 执行面里 handler 现建的对象字面量是 `Object(Dyn)`，经动态列表中转的行是
    /// 装着记录或对象的 `Dyn`；而 model 字面量列表的行降低成具名记录。原语言里这些
    /// 是同一种东西（按字段名访问的行），所以在推入点收敧行的表示：
    ///
    /// - 值已是记录：原样推入；
    /// - 值是对象：按记录的声明字段逐个读出（缺字段仍是 `av.dyn.object-missing`
    ///   拒）、解包成字段类型，聚合成记录再推入；
    /// - 值是 `Dyn`：运行期判断它装的是对象还是记录，分别走上面两条路。
    ///
    /// OBJECT_GET / DYN_TAKE / DYN_IS 都只读，源行保持可继续使用（026 把同一行
    /// 推进两个列表）。装着其它种类的 `Dyn` 由 DYN_TAKE 以 `DynTypeMismatch` 拒。
    fn push_dynamic_row(
        &mut self,
        list: SlotId,
        value: SlotId,
        record_ty: TypeIdx,
        record: RecordTypeRef,
        sp: Option<SpanInfo>,
    ) -> Result<(), AdapterError> {
        let value_ty = self.slot_ty_all(value);
        match self.out.types.get(value_ty as usize) {
            Some(MirType::Record(_)) => {
                self.emit(MirInstr::ListPush { root: list, value }, sp)
            }
            Some(MirType::Object { .. }) => {
                let row = self.record_from_object(value, record_ty, &record, sp)?;
                self.emit(MirInstr::ListPush { root: list, value: row }, sp)
            }
            Some(MirType::Dyn) => {
                let dyn_ty = self.out.intern_type(MirType::Dyn);
                let object_ty = self.out.intern_type(MirType::Object { elem: dyn_ty });
                let bool_ty = self.out.intern_type(MirType::Bool);
                let holds_object = self.temp_ty(bool_ty)?;
                self.emit(MirInstr::DynIs { dst: holds_object, src: value, ty: object_ty }, sp)?;
                let as_object = self.new_block()?;
                let as_record = self.new_block()?;
                let done = self.new_block()?;
                self.set_term(Terminator::Branch {
                    cond: holds_object,
                    then: as_object,
                    else_: as_record,
                });
                self.cur = as_object;
                self.terminated = false;
                let object = self.temp_ty(object_ty)?;
                self.emit(MirInstr::DynTake { dst: object, src: value, ty: object_ty }, sp)?;
                let row = self.record_from_object(object, record_ty, &record, sp)?;
                self.emit(MirInstr::ListPush { root: list, value: row }, sp)?;
                self.set_term(Terminator::Jump { target: done });
                self.cur = as_record;
                self.terminated = false;
                let row = self.temp_ty(record_ty)?;
                self.emit(MirInstr::DynTake { dst: row, src: value, ty: record_ty }, sp)?;
                self.emit(MirInstr::ListPush { root: list, value: row }, sp)?;
                self.set_term(Terminator::Jump { target: done });
                self.cur = done;
                self.terminated = false;
                Ok(())
            }
            _ => self.emit(MirInstr::ListPush { root: list, value }, sp),
        }
    }

    /// 按记录的声明字段从对象逐个读出并聚合成记录（见 [`Self::push_dynamic_row`]）。
    fn record_from_object(
        &mut self,
        object: SlotId,
        record_ty: TypeIdx,
        record: &RecordTypeRef,
        sp: Option<SpanInfo>,
    ) -> Result<SlotId, AdapterError> {
        let dyn_ty = self.out.intern_type(MirType::Dyn);
        let str_ty = self.out.intern_type(MirType::Str);
        let mut fields = Vec::with_capacity(record.fields.len());
        for field in &record.fields {
            let key = self.temp_ty(str_ty)?;
            let name = self.out.intern_const(MirConst::Str(field.name.as_bytes().into()));
            self.emit(MirInstr::Const { dst: key, value: name }, sp)?;
            let entry = self.temp_ty(dyn_ty)?;
            self.emit(
                MirInstr::ObjectGet { dst: entry, obj: object, key, elem: dyn_ty },
                sp,
            )?;
            let typed = self.temp_ty(field.ty)?;
            self.emit(MirInstr::DynTake { dst: typed, src: entry, ty: field.ty }, sp)?;
            fields.push(typed);
        }
        let row = self.temp_ty(record_ty)?;
        self.emit(MirInstr::Aggregate { dst: row, record_ty, operands: fields }, sp)?;
        Ok(row)
    }

    fn temp_ty(&mut self, ty: TypeIdx) -> Result<SlotId, AdapterError> {
        if let Some(reserve) = self.emission_reserve.as_mut() {
            grow_emission(&mut self.extra_slots, &mut self.emission_bytes, *reserve)?;
        }
        let idx = self.base_slots + self.extra_slots.len() as SlotId;
        self.extra_slots.push(MirSlot {
            kind: SlotKind::Temp,
            ty,
            name: None,
        });
        if matches!(self.out.types.get(ty as usize), Some(MirType::StrView)) {
            self.pending_temp_views.push(idx);
        }
        Ok(idx)
    }

    /// End only views minted in the current arm or statement, in reverse
    /// order. A skipped short-circuit operand never creates its tokens.
    fn end_temp_views_since(&mut self, start: usize) -> Result<(), AdapterError> {
        while self.pending_temp_views.len() > start {
            let token = self.pending_temp_views.pop().expect("outstanding view");
            self.emit(MirInstr::BorrowEnd { token }, None)?;
        }
        Ok(())
    }

    /// End temporary views minted since `start`, except the listed slots
    /// that remain live as the expression's own result.
    fn end_temp_views_since_except(
        &mut self,
        start: usize,
        keep: &[SlotId],
    ) -> Result<(), AdapterError> {
        let mut ended = Vec::new();
        let mut idx = start;
        while idx < self.pending_temp_views.len() {
            if keep.contains(&self.pending_temp_views[idx]) {
                idx += 1;
            } else {
                ended.push(self.pending_temp_views.remove(idx));
            }
        }
        for token in ended.into_iter().rev() {
            self.emit_instr(MirInstr::BorrowEnd { token }, None)?;
        }
        Ok(())
    }

    fn end_stmt_temp_views(&mut self) -> Result<(), AdapterError> {
        self.end_temp_views_since(0)
    }

    fn scalar_const(&mut self, value: MirConst) -> Result<u32, AdapterError> {
        if let Some(index) = self.out.consts.iter().position(|c| *c == value) {
            return Ok(index as u32);
        }
        if let Some(reserve) = self.emission_reserve.as_mut() {
            grow_emission(&mut self.out.consts, &mut self.emission_bytes, *reserve)?;
        }
        // The lookup above already established absence. Insert directly
        // rather than repeat the entire pool scan for every new constant.
        self.out.consts.push(value);
        Ok(self.out.consts.len() as u32 - 1)
    }

    fn const_i32(&mut self, v: i32) -> Result<u32, AdapterError> {
        self.scalar_const(MirConst::I32(v))
    }

    /// PLAN-909: a fresh i32 constant slot holding the cell element index
    /// (single-element cells read/write index 0).
    fn cell_index_slot(&mut self, t_i32: TypeIdx) -> Result<SlotId, AdapterError> {
        let idx = self.temp_ty(t_i32)?;
        let c = self.const_i32(0)?;
        self.emit(MirInstr::Const { dst: idx, value: c }, None)?;
        Ok(idx)
    }

    /// PLAN-909: the scalar element type of a cell slot (`List<T>`), if the
    /// slot type is a cell representation.
    fn cell_elem_of(&self, list_ty: TypeIdx) -> Option<TypeIdx> {
        match self.out.types.get(list_ty as usize) {
            Some(MirType::List(list_ref)) => Some(list_ref.elem),
            Some(MirType::Array(arr_ref)) => Some(arr_ref.elem),
            _ => None,
        }
    }

    fn const_bool(&mut self, v: bool) -> Result<u32, AdapterError> {
        self.scalar_const(MirConst::Bool(v))
    }

    /// The MIR type index of an expression's HIR type (data path maps
    /// records; the scalar path is unchanged).
    fn expr_ty(&mut self, eid: hir::ExprId) -> Result<TypeIdx, AdapterError> {
        let e = self.body.exprs.get(eid.0 as usize).ok_or_else(|| {
            AdapterError::inv("lower.expr-ref", format!("expr {} out of range", eid.0))
        })?;
        let (m, out) = (self.hir_module, &mut *self.out);
        let is_coll = out.is_collections_profile() || out.is_closures_profile();
        if is_coll {
            collections_type_idx_of(&e.ty, m, out, &mut self.ty_memo, &mut self.ty_visiting)
        } else if self.owned {
            owned_type_idx_of(&e.ty, m, out, &mut self.ty_memo, &mut self.ty_visiting)
        } else {
            type_idx_of_use(
                &e.ty,
                m,
                out,
                self.data,
                &mut self.ty_memo,
                &mut self.ty_visiting,
            )
        }
    }

    fn span(&self, eid: hir::ExprId) -> Option<SpanInfo> {
        self.body.exprs.get(eid.0 as usize).map(|e| SpanInfo {
            func: self.func_index,
            start: e.span.start as u32,
            end: e.span.end as u32,
        })
    }

    fn display_value(
        &mut self,
        dst: SlotId,
        src: SlotId,
        span: Option<SpanInfo>,
    ) -> Result<(), AdapterError> {
        let src_ty = self.slot_ty_all(src);
        let Some(MirType::Variant(variant)) = self.out.types.get(src_ty as usize) else {
            return self.emit(MirInstr::TextDisplay { dst, src }, span);
        };
        if !matches!(
            variant.arms.as_slice(),
            [some, none] if some.name == "Some" && some.payload == Some(self.t_i32)
                && none.name == "None" && none.payload.is_none()
        ) {
            return Err(AdapterError::uns(
                "lower.text-display",
                "only an Option with an int payload can be interpolated".to_owned(),
            ));
        }

        let present = self.temp(ScalarShape::Bool)?;
        self.emit(
            MirInstr::VariantGuard {
                dst: present,
                src,
                disc: 0,
            },
            span,
        )?;
        let some = self.new_block()?;
        let none = self.new_block()?;
        let join = self.new_block()?;
        self.set_term(Terminator::Branch {
            cond: present,
            then: some,
            else_: none,
        });
        self.cur = some;
        self.terminated = false;
        let payload = self.temp(ScalarShape::I32)?;
        self.emit(
            MirInstr::VariantProject {
                dst: payload,
                root: src,
                disc: 0,
            },
            span,
        )?;
        self.emit(MirInstr::TextDisplay { dst, src: payload }, span)?;
        self.set_term(Terminator::Jump { target: join });

        self.cur = none;
        self.terminated = false;
        let value = self
            .out
            .intern_const(MirConst::Str(b"None".as_slice().into()));
        self.emit(MirInstr::Const { dst, value }, span)?;
        self.set_term(Terminator::Jump { target: join });

        self.cur = join;
        self.terminated = false;
        Ok(())
    }

    /// Evaluate one expression into a slot (existing local slot or fresh
    /// temp), emitting into the current block. Short-circuit `Logical`
    /// opens new blocks; the cursor lands on the join.
    fn eval_expr(&mut self, eid: hir::ExprId, depth: u32) -> Result<SlotId, AdapterError> {
        if depth > MAX_EXPR_DEPTH {
            // PLAN-999 (T-04): expression construction depth is a REAL
            // resource budget of this adapter (the source front door's old
            // 128 proxy no longer pre-rejects these) — report it as the
            // resource verdict it is, not an unsupported.
            return Err(AdapterError::Resource {
                code: "mir.lower.depth".into(),
                message: format!(
                    "expression nesting exceeds the lowering ceiling {}",
                    MAX_EXPR_DEPTH
                ),
            });
        }
        // PLAN-864: unit-typed expressions (push/insert/set/clear) never
        // map their type — Unit is not a profile-4 table entry and the
        // effect arms return the NO_SLOT sentinel. PLAN-964: the unit
        // VALUE (a unit-result closure's synthesized return operand) maps
        // its real type on the closures profile.
        let is_unit_result = self.collections()
            && matches!(
                self.body.exprs[eid.0 as usize].ty,
                hir::TypeUse::Builtin(hir::BuiltinType::Unit)
            )
            && !matches!(self.body.exprs[eid.0 as usize].kind, hir::ExprKind::Unit);
        let ty = if is_unit_result {
            self.t_i32
        } else {
            self.expr_ty(eid)?
        };
        let sp = self.span(eid);
        let expr_kind = &self.body.exprs[eid.0 as usize].kind;
        // PLAN-894 §5.2: text eq/ne detection by the operands' REAL MIR
        // types. The HIR `TypeUse` never carries `StrSlice` for source
        // modules (the profile's text types intern as `TypeKind::Str`
        // references), so the old `type_of_expr` guard never fired and
        // text comparisons fell through to scalar BIN — an invalid-MIR
        // shape caught by `mir_verify`.
        let bin_eq_ne_text = match expr_kind {
            hir::ExprKind::Binary { op, lhs, .. } => {
                matches!(op, hir::BinOp::Eq | hir::BinOp::Ne)
                    && self.owned
                    && matches!(
                        self.expr_ty(*lhs)
                            .ok()
                            .and_then(|t| self.out.types.get(t as usize)),
                        Some(MirType::Str) | Some(MirType::StrView)
                    )
            }
            _ => false,
        };
        match expr_kind {
            hir::ExprKind::ReadLocal { local } => {
                let slot = self.slot_of_local[local.0 as usize];
                if self.cell_locals.contains(&(local.0 as usize)) {
                    // PLAN-909: a cell read observes the CURRENT shared
                    // value (never a snapshot): LIST_GET element 0 of the
                    // creator/callee-shared buffer.
                    let dst = self.temp_ty(ty)?;
                    let index = self.cell_index_slot(self.t_i32)?;
                    self.emit(
                        MirInstr::ListGet {
                            dst,
                            base: slot,
                            index,
                        },
                        sp,
                    )?;
                    Ok(dst)
                } else {
                    Ok(slot)
                }
            }
            // PLAN-862: the unit value. Zero-width: the temp slot carries the
            // Unit type and NO instruction initializes it (there is no data
            // to write). `verify_mir` treats Unit slots as initialized by
            // width and admits this slot only as the Unit entry's return
            // operand.
            hir::ExprKind::Unit => Ok(self.temp_ty(ty)?),
            hir::ExprKind::Constant { value } => {
                let dst = self.temp_ty(ty)?;
                let c = self.const_i32(*value)?;
                self.emit(MirInstr::Const { dst, value: c }, sp)?;
                Ok(dst)
            }
            // PLAN-961: the typed numeric constant materializes its exact
            // payload — bit-exact floats included (NaN/signed-zero survive).
            hir::ExprKind::NumericConst { ty: bty, bits } => {
                let dst = self.temp_ty(ty)?;
                let mc = match bty {
                    hir::BuiltinType::I8 => MirConst::I8(*bits as u8 as i8),
                    hir::BuiltinType::U8 => MirConst::U8(*bits as u8),
                    hir::BuiltinType::U32 => MirConst::U32(*bits as u32),
                    hir::BuiltinType::I64 => MirConst::I64(*bits as i64),
                    hir::BuiltinType::U64 => MirConst::U64(*bits),
                    hir::BuiltinType::F32 => MirConst::F32Bits(*bits as u32),
                    hir::BuiltinType::F64 => MirConst::F64Bits(*bits),
                    other => {
                        return Err(AdapterError::uns(
                            "lowering.num-type",
                            format!("numeric const of non-numeric builtin {other:?}"),
                        ))
                    }
                };
                let c = self.scalar_const(mc)?;
                self.emit(MirInstr::Const { dst, value: c }, sp)?;
                Ok(dst)
            }
            // PLAN-961: the explicit numeric conversion lowers to the
            // structural CONV instruction (types from the verified slots).
            hir::ExprKind::Cast { operand, .. } => {
                let v = self.eval_expr(*operand, depth + 1)?;
                let dst = self.temp_ty(ty)?;
                self.emit(MirInstr::Conv { dst, src: v }, sp)?;
                Ok(dst)
            }
            hir::ExprKind::Binary { op, lhs, rhs, .. } if bin_eq_ne_text => {
                // str eq/ne rides STR_CMP over VIEW operands (BIN stays
                // scalar-only); an owned operand views first — the same
                // dispatch as the str ops. The comparison reads the views
                // once; release the temporary borrows before the enclosing
                // expression may move the owner.
                let views_start = self.pending_temp_views.len();
                let l = self.text_view_operand(lhs, depth + 1)?;
                let r = self.text_view_operand(rhs, depth + 1)?;
                let dst = self.temp_ty(ty)?;
                self.emit(
                    MirInstr::StrCmp {
                        eq: matches!(op, hir::BinOp::Eq),
                        dst,
                        lhs: l,
                        rhs: r,
                    },
                    sp,
                )?;
                self.end_temp_views_since(views_start)?;
                Ok(dst)
            }
            hir::ExprKind::Binary { op, lhs, rhs, .. } => {
                let lhs_type = self.expr_ty(*lhs)?;
                if matches!(op, hir::BinOp::Eq | hir::BinOp::Ne)
                    && matches!(self.out.types.get(lhs_type as usize), Some(MirType::Dyn))
                {
                    return self.lower_dynamic_equality(*op, *lhs, *rhs, depth + 1, sp);
                }
                if matches!(op, hir::BinOp::Eq | hir::BinOp::Ne)
                    && self.owned
                    && matches!(self.out.types.get(lhs_type as usize), Some(MirType::Char))
                {
                    let l = self.eval_expr(*lhs, depth + 1)?;
                    let r = self.eval_expr(*rhs, depth + 1)?;
                    let l_cp = self.temp(ScalarShape::I32)?;
                    self.emit(MirInstr::CharToCodepoint { dst: l_cp, ch: l }, sp)?;
                    let r_cp = self.temp(ScalarShape::I32)?;
                    self.emit(MirInstr::CharToCodepoint { dst: r_cp, ch: r }, sp)?;
                    let dst = self.temp_ty(ty)?;
                    let mop = map_binop(*op)?;
                    self.emit(
                        MirInstr::Bin {
                            op: mop,
                            dst,
                            lhs: l_cp,
                            rhs: r_cp,
                        },
                        sp,
                    )?;
                    return Ok(dst);
                }
                let l = self.eval_expr(*lhs, depth + 1)?;
                let r = self.eval_expr(*rhs, depth + 1)?;
                let dst = self.temp_ty(ty)?;
                let mop = map_binop(*op)?;
                self.emit(
                    MirInstr::Bin {
                        op: mop,
                        dst,
                        lhs: l,
                        rhs: r,
                    },
                    sp,
                )?;
                Ok(dst)
            }
            hir::ExprKind::Unary { op, operand } => {
                let v = self.eval_expr(*operand, depth + 1)?;
                let dst = self.temp_ty(ty)?;
                let mop = match op {
                    hir::UnaryOp::NegI32 => UnOp::NegI32,
                    hir::UnaryOp::NotBool => UnOp::NotBool,
                    // PLAN-961: typed negation lowers to the structural
                    // NegT subcode.
                    hir::UnaryOp::NegNumeric(ty) => UnOp::NegT {
                        ty: mir_num_ty(*ty)?,
                    },
                };
                self.emit(
                    MirInstr::Un {
                        op: mop,
                        dst,
                        operand: v,
                    },
                    sp,
                )?;
                Ok(dst)
            }
            hir::ExprKind::Logical { op, lhs, rhs } => {
                // Short-circuit: the result slot is defined in BOTH arms.
                let l = self.eval_expr(*lhs, depth + 1)?;
                let result = self.temp(ScalarShape::Bool)?;
                let rhs_b = self.new_block()?;
                let skip_b = self.new_block()?;
                let join = self.new_block()?;
                let (then_b, else_b) = match op {
                    hir::LogicOp::And => (rhs_b, skip_b),
                    hir::LogicOp::Or => (skip_b, rhs_b),
                };
                self.set_term(Terminator::Branch {
                    cond: l,
                    then: then_b,
                    else_: else_b,
                });
                // Skipped arm: result = the short-circuit value.
                self.cur = skip_b;
                self.terminated = false;
                let c = self.const_bool(matches!(op, hir::LogicOp::Or))?;
                self.emit(
                    MirInstr::Const {
                        dst: result,
                        value: c,
                    },
                    sp,
                )?;
                self.set_term(Terminator::Jump { target: join });
                // Taken arm: result = rhs.
                self.cur = rhs_b;
                self.terminated = false;
                let rhs_views = self.pending_temp_views.len();
                let r = self.eval_expr(*rhs, depth + 1)?;
                let rsp = self.span(*rhs);
                self.emit(
                    MirInstr::Copy {
                        dst: result,
                        src: r,
                    },
                    rsp,
                )?;
                self.end_temp_views_since(rhs_views)?;
                self.set_term(Terminator::Jump { target: join });
                self.cur = join;
                self.terminated = false;
                Ok(result)
            }
            hir::ExprKind::Call {
                callee,
                eval_args,
                bindings,
            } => {
                if self.collections() {
                    if let hir::DefKind::Intrinsic { symbol, .. } =
                        &self.hir_module.defs[callee.0 as usize].kind
                    {
                        if let Some((params, _)) =
                            ace_core::source::adapter::text_scan_signature(symbol)
                        {
                            if eval_args.len() != params.len() || bindings.len() != params.len() {
                                return Err(AdapterError::inv(
                                    "text.scan-signature",
                                    "text scan arity mismatch".into(),
                                ));
                            }
                            let first_view = self.pending_temp_views.len();
                            let mut evaluated = Vec::with_capacity(eval_args.len());
                            for arg in eval_args {
                                evaluated.push(self.eval_expr(*arg, depth + 1)?);
                            }
                            let mut ordered = vec![None; params.len()];
                            for binding in bindings {
                                let slot = evaluated.get(binding.arg as usize).copied();
                                let Some(dest) = ordered.get_mut(binding.param as usize) else {
                                    return Err(AdapterError::inv(
                                        "text.scan-signature",
                                        "text scan binding mismatch".into(),
                                    ));
                                };
                                *dest = slot;
                            }
                            let ensure_text_view = |this: &mut Self, slot: SlotId| -> Result<SlotId, AdapterError> {
                                let ty_idx = this.slot_ty_all(slot);
                                if matches!(this.out.types.get(ty_idx as usize), Some(MirType::Str)) {
                                    this.owned_text_view(slot, sp)
                                } else {
                                    Ok(slot)
                                }
                            };
                            let dst = self.temp_ty(ty)?;
                            let instr = match ordered.as_slice() {
                                [Some(text), Some(pattern), Some(start)]
                                    if symbol == "__ace_text_find" =>
                                {
                                    let text = ensure_text_view(self, *text)?;
                                    let pattern = ensure_text_view(self, *pattern)?;
                                    MirInstr::StrFind {
                                        dst,
                                        text,
                                        pattern,
                                        start: *start,
                                    }
                                }
                                [Some(view)]
                                    if matches!(
                                        symbol.as_str(),
                                        "__ace_text_trim" | "__ace_text_trim_len"
                                    ) =>
                                {
                                    let view = ensure_text_view(self, *view)?;
                                    MirInstr::StrTrim { dst, view }
                                }
                                [Some(view)] if symbol == "__ace_text_upper" => {
                                    let view = ensure_text_view(self, *view)?;
                                    MirInstr::StrUpper { dst, view }
                                }
                                [Some(view)] if symbol == "__ace_text_lower" => {
                                    let view = ensure_text_view(self, *view)?;
                                    MirInstr::StrLower { dst, view }
                                }
                                _ => {
                                    return Err(AdapterError::inv(
                                        "text.scan-signature",
                                        "text scan binding mismatch".into(),
                                    ))
                                }
                            };
                            self.emit(instr, sp)?;
                            self.end_temp_views_since(first_view)?;
                            return Ok(dst);
                        }
                    }
                }
                // Source-order evaluation, then binding-map reorder. S06: a
                // CallbackRef argument has NO runtime value — its slot entry
                // stays the 0 placeholder (aligned with eval_args; the
                // ForeignCall arm reads the named target instead).
                let mut arg_slots = emission_vec(
                    eval_args.len(),
                    &mut self.emission_bytes,
                    &mut self.emission_reserve,
                )?;
                for a in eval_args {
                    if matches!(
                        self.body.exprs[a.0 as usize].kind,
                        hir::ExprKind::CallbackRef { .. }
                    ) {
                        arg_slots.push(0);
                    } else {
                        arg_slots.push(self.eval_expr(*a, depth + 1)?);
                    }
                }
                let argument_bytes = arg_slots.capacity() * std::mem::size_of::<SlotId>();
                let result = (|| {
                    if let hir::DefKind::Foreign { declaration, .. } =
                        &self.hir_module.defs[callee.0 as usize].kind
                    {
                        let declaration_bytes = std::mem::size_of_val(declaration)
                            .checked_add(declaration.heap_bytes())
                            .ok_or_else(|| {
                                AdapterError::resource(
                                    "foreign declaration capacity overflow".into(),
                                )
                            })?;
                        self.reserve_owned(declaration_bytes)?;
                        let declaration = Box::new(declaration.clone());
                        // Clone retains lengths rather than unused source
                        // capacities. The whole bound protected allocation;
                        // now keep only the actual newly owned graph's fee.
                        let cloned_bytes = std::mem::size_of_val(&*declaration)
                            .checked_add(declaration.heap_bytes())
                            .ok_or_else(|| {
                                AdapterError::resource(
                                    "cloned foreign declaration capacity overflow".into(),
                                )
                            })?;
                        self.release_owned(declaration_bytes - cloned_bytes)?;
                        // PLAN-939: source-visible arity (resource decls
                        // count one slot per declared lane; view/callback
                        // pairs are physical, not source arguments). S06: a
                        // Callback lane's bound CallbackRef arg carries NO
                        // slot — its `actuals` entry stays the 0 placeholder
                        // and the NAMED target rides the instruction.
                        let mut actuals = emission_vec(
                            declaration.arity(),
                            &mut self.emission_bytes,
                            &mut self.emission_reserve,
                        )?;
                        actuals.resize(declaration.arity(), 0);
                        let mut callbacks: Vec<(u16, String)> = Vec::new();
                        for binding in bindings {
                            let param = binding.param as usize;
                            let arg_expr = &self.body.exprs[binding.arg as usize];
                            if let hir::ExprKind::CallbackRef { def } = &arg_expr.kind {
                                if !ace_core::foreign_resources::lane_is_callback(
                                    &declaration,
                                    param,
                                ) {
                                    return Err(AdapterError::inv(
                                        "mir.foreign-callback",
                                        format!(
                                            "argument {} of `{}` is a callback target but the lane is not a callback",
                                            param, declaration.function.symbol
                                        ),
                                    ));
                                }
                                let name = self.hir_module.defs[def.0 as usize].id_text.clone();
                                callbacks.push((param as u16, name));
                            } else {
                                if ace_core::foreign_resources::lane_is_callback(
                                    &declaration,
                                    param,
                                ) && self.out.profile
                                    != ace_av_core::contract::AV_CLOSURES_PROFILE
                                {
                                    return Err(AdapterError::inv(
                                        "mir.foreign-callback",
                                        format!(
                                            "callback lane {} of `{}` requires a named target",
                                            param, declaration.function.symbol
                                        ),
                                    ));
                                }
                                actuals[param] = arg_slots[binding.arg as usize];
                            }
                        }
                        callbacks.sort_by_key(|(lane, _)| *lane);
                        let dst = if matches!(
                            self.body.exprs[eid.0 as usize].ty,
                            hir::TypeUse::Builtin(hir::BuiltinType::Unit)
                        ) {
                            let u = self.out.intern_type(MirType::Unit);
                            self.temp_ty(u)?
                        } else {
                            self.temp_ty(ty)?
                        };
                        // PLAN-939: a Rec Mut/Out lane's shadow commit lands
                        // in the BORROW TEMP's storage (the emitter's V-04
                        // success continuation). Propagate the mutated temp
                        // into the ORIGINAL BorrowMut'd local — mirroring
                        // the Call arm's write-back; without it the foreign
                        // write-back dies with the by-value temp.
                        let mut_borrow_actuals: Vec<SlotId> = actuals
                            .iter()
                            .copied()
                            .filter(|a| self.mut_borrow_target(*a).is_some())
                            .collect();
                        self.emit(
                            MirInstr::ForeignCall {
                                declaration,
                                dst,
                                args: actuals,
                                callbacks,
                            },
                            sp,
                        )?;
                        for temp in mut_borrow_actuals {
                            let target = self
                                .mut_borrow_target(temp)
                                .expect("filtered by mut_borrow_actuals");
                            if temp == target {
                                // A record `.mut` actual is the caller's real
                                // local slot; the runtime already wrote the
                                // updated shadow value into that slot.
                                continue;
                            }
                            let temp_ty_id = self.slot_ty_all(temp);
                            if ace_av_core::ownership::type_is_owned(self.out, temp_ty_id) {
                                self.emit(
                                    MirInstr::Move {
                                        dst: target,
                                        src: temp,
                                    },
                                    sp,
                                )?;
                            } else {
                                self.emit(
                                    MirInstr::Copy {
                                        dst: target,
                                        src: temp,
                                    },
                                    sp,
                                )?;
                            }
                        }
                        return Ok(dst);
                    }
                    let sched_module = self.hir_module.defs.iter().any(|d| {
                        matches!(&d.kind, hir::DefKind::Intrinsic { symbol, .. }
                            if symbol.starts_with("__sched_"))
                    });
                    let platform_callee = matches!(
                        &self.hir_module.defs[callee.0 as usize].kind,
                        hir::DefKind::Intrinsic { symbol, .. }
                            if symbol.starts_with("auto.platform.")
                    );
                    // PLAN-982（B-CONFIG-I）：配置文档原语与平台操作走同一条
                    // host-import→PlatformCall 接缝。
                    let config_callee = matches!(
                        &self.hir_module.defs[callee.0 as usize].kind,
                        hir::DefKind::Intrinsic { symbol, .. }
                            if ace_av_core::config_document::is_config_symbol(symbol)
                    );
                    // PLAN-982 (Q-982-2 step 2): the sys script lane — a
                    // console print/eprint/say callee takes the same
                    // host-import path in a plain aggregates app module.
                    let console_callee = matches!(
                        &self.hir_module.defs[callee.0 as usize].kind,
                        hir::DefKind::Intrinsic { symbol, .. }
                            if symbol.starts_with("auto.console.")
                    );
                    // PLAN-108（T-03b M1）：Http 效应 callee 走 host-import
                    // 路径（HttpCall 发射，见下）。
                    let http_callee = matches!(
                        &self.hir_module.defs[callee.0 as usize].kind,
                        hir::DefKind::Intrinsic { symbol, .. }
                            if ace_av_core::http_client::is_http_symbol(symbol)
                    );
                    // PLAN-117（B-05 S1b）：json 值原语 callee 走 host-import
                    // 路径（PlatformCall 发射，见下）。
                    let host_value_callee = matches!(
                        &self.hir_module.defs[callee.0 as usize].kind,
                        hir::DefKind::Intrinsic { symbol, .. }
                            if ace_av_core::json_value::is_json_symbol(symbol)
                                || symbol == ace_av_core::widget_identity::SYMBOL
                                || symbol == ace_av_core::math_value::SYMBOL
                                || ace_av_core::widget_host::is_widget_host_symbol(symbol)
                                || ace_av_core::shell_host::is_shell_symbol(symbol)
                    );
                    if self.out.is_host_console_profile()
                        || sched_module
                        || platform_callee
                        || config_callee
                        || console_callee
                        || http_callee
                        || host_value_callee
                        // PLAN-1026: the py lane — console/py intrinsics in
                        // a foreign-carrying closures module.
                        || self
                            .hir_module
                            .defs
                            .iter()
                            .any(|d| matches!(&d.kind, hir::DefKind::Foreign { .. }))
                    {
                        // PLAN-968: only host-table spellings take the
                        // host-import path; __sched_ intrinsics keep the
                        // generic call path (rewritten to SCHED ops below).
                        if let hir::DefKind::Intrinsic { symbol, .. } =
                            &self.hir_module.defs[callee.0 as usize].kind
                        {
                            // PLAN-1026: the py reconstruction intrinsics —
                            // the MIR is emitted right here.
                            if symbol == "__py_f64_bits" {
                                if arg_slots.len() != 2 {
                                    return Err(AdapterError::inv(
                                        "py.intrinsic",
                                        "__py_f64_bits needs (hi, lo)".into(),
                                    ));
                                }
                                return self.emit_py_f64_bits(arg_slots[0], arg_slots[1], sp);
                            }
                            if symbol == "__py_staged_text" {
                                if arg_slots.len() != 1 {
                                    return Err(AdapterError::inv(
                                        "py.intrinsic",
                                        "__py_staged_text needs (len)".into(),
                                    ));
                                }
                                return self.emit_py_staged_text(arg_slots[0], sp);
                            }
                            // PLAN-1129: the float sign-bit primitive — the
                            // MIR is emitted right here as well.
                            if symbol == ace_core::py_ops::PY_SIGN_BIT {
                                if arg_slots.len() != 1 {
                                    return Err(AdapterError::inv(
                                        "py.intrinsic",
                                        "__py_sign_bit needs (v)".into(),
                                    ));
                                }
                                return self.emit_py_sign_bit(arg_slots[0], sp);
                            }
                            if ace_av_core::http_client::is_http_symbol(symbol) {
                                // PLAN-108（T-03b M1）：Http 效应 = HttpCall
                                // （host_import 索引；执行器无 provider 时具名
                                // fail-closed；M2 由 UI 桥注册 provider）。
                                let host = self
                                    .out
                                    .host_imports
                                    .iter()
                                    .position(|h| &h.symbol == symbol)
                                    .ok_or_else(|| {
                                        AdapterError::inv(
                                            "host.reference",
                                            "host declaration missing".into(),
                                        )
                                    })? as u32;
                                let dst = self.temp_ty(ty)?;
                                self.emit(
                                    MirInstr::HttpCall {
                                        dst,
                                        host,
                                        args: arg_slots.clone(),
                                    },
                                    sp,
                                )?;
                                return Ok(dst);
                            }
                            if !(symbol.starts_with("auto.console.")
                                || symbol.starts_with("auto.platform.")
                                || ace_av_core::config_document::is_config_symbol(symbol)
                                || ace_av_core::json_value::is_json_symbol(symbol)
                                || symbol == ace_av_core::widget_identity::SYMBOL
                                || symbol == ace_av_core::math_value::SYMBOL
                                || ace_av_core::widget_host::is_widget_host_symbol(symbol)
                                || ace_av_core::shell_host::is_shell_symbol(symbol))
                            {
                                // fall through to the generic call path
                            } else {
                                let host = self
                                    .out
                                    .host_imports
                                    .iter()
                                    .position(|h| &h.symbol == symbol)
                                    .ok_or_else(|| {
                                        AdapterError::inv(
                                            "host.reference",
                                            "host declaration missing".into(),
                                        )
                                    })? as u32;
                                if ace_av_core::platform_io::is_platform_symbol(symbol)
                                    || ace_av_core::config_document::is_config_symbol(symbol)
                                {
                                    let dst = self.temp_ty(self.t_i32)?;
                                    self.emit(
                                        MirInstr::PlatformCall {
                                            dst,
                                            host,
                                            args: arg_slots.clone(),
                                        },
                                        sp,
                                    )?;
                                    return Ok(dst);
                                }
                                // PLAN-117（B-05 S1b）：json 值原语 PlatformCall——
                                // dst 按声明的结果类型（parse → Dyn 槽）。
                                if ace_av_core::json_value::is_json_symbol(symbol)
                                    || symbol == ace_av_core::widget_identity::SYMBOL
                                    || symbol == ace_av_core::math_value::SYMBOL
                                    || ace_av_core::widget_host::is_widget_host_symbol(symbol)
                                    // PLAN-1150：Shell 宿主内建同律——dst 按目录
                                    // 声明的结果类型（system → Str，query → Dyn）。
                                    || ace_av_core::shell_host::is_shell_symbol(symbol)
                                {
                                    let dst = self.temp_ty(ty)?;
                                    self.emit(
                                        MirInstr::PlatformCall {
                                            dst,
                                            host,
                                            args: arg_slots.clone(),
                                        },
                                        sp,
                                    )?;
                                    return Ok(dst);
                                }
                                if arg_slots.len() != 1 {
                                    return Err(AdapterError::inv(
                                        "host.signature",
                                        "console call needs one argument".into(),
                                    ));
                                }
                                self.emit(
                                    MirInstr::HostCall {
                                        host,
                                        arg: arg_slots[0],
                                    },
                                    sp,
                                )?;
                                // No runtime Unit local/dst: HIR has already forbidden value consumers.
                                return Ok(u32::MAX);
                            }
                        }
                    }
                    let callee_ref = self.def_map.get(&callee.0).cloned().ok_or_else(|| {
                        AdapterError::inv(
                            "lower.callee",
                            format!("callee def {} out of range", callee.0),
                        )
                    })?;
                    if let CalleeRef::Import(imp) = callee_ref {
                        let symbol = self.out.imports[imp as usize].symbol.clone();
                        if !symbol.starts_with("fn:") {
                            // PLAN-968: scheduler intrinsic calls rewrite to
                            // the dedicated SCHED operations right here (the
                            // import seam is the def-side identity only).
                            if symbol.starts_with("__sched_") {
                                let dst = self.temp_ty(ty)?;
                                let instr = sched_instr_of(
                                    &symbol,
                                    dst,
                                    &arg_slots,
                                    self.hir_module,
                                    self.def_map,
                                )?;
                                let no_result = sched_op_has_no_result(&instr);
                                self.emit(instr, sp)?;
                                // PLAN-968: the call seam still expects a
                                // result value; the effect-only ops yield 0.
                                if no_result {
                                    let c = self.const_i32(0)?;
                                    self.emit(MirInstr::Const { dst, value: c }, sp)?;
                                }
                                return Ok(dst);
                            }
                            // PLAN-981 B-W1（IF-981-PROOF-AV）：AGE 端口构造器
                            // 调用 = 端口 record 的 Aggregate（实参与
                            // AGE_PORT_FIELDS 一一对应；上游 verify 已核参数型）。
                            if let Some(op) = ace_core::source::age_resources::by_symbol(&symbol) {
                                let sig = self.out.imports[imp as usize].sig;
                                let result_ty =
                                    self.out.sig_of(sig).map(|f| f.result).ok_or_else(|| {
                                        AdapterError::inv(
                                            "age-port.signature",
                                            "port constructor signature".into(),
                                        )
                                    })?;
                                if symbol == ace_core::source::age_resources::MODEL3D_GLB_SYMBOL {
                                    let dst = self.temp_ty(result_ty)?;
                                    self.emit(
                                        MirInstr::Call {
                                            dst,
                                            callee: CalleeRef::Import(imp),
                                            args: arg_slots.clone(),
                                        },
                                        sp,
                                    )?;
                                    return Ok(dst);
                                }
                                let want = ace_core::source::age_resources::AGE_PORT_FIELDS
                                    .iter()
                                    .find(|(n, _)| *n == op.result_port)
                                    .map(|(_, fs)| fs.len())
                                    .unwrap_or(0);
                                // PLAN-1100：`mesh2d.circle(d)` 收一个直径，而 `Mesh2D`
                                // 端口 record 是 (w, h)。圆的包围盒在两个字段上都
                                // 是该直径——形状身份仍由描述面的 `op` 承担（"port
                                // alone cannot tell the two apart"）。此前该构造器在
                                // AV 车道恒被 `age-port.arity` 拒（1 ≠ 2）。
                                let circle_diameter =
                                    symbol == "age.mesh2d.circle.v1" && arg_slots.len() == 1;
                                let want = if circle_diameter { 1 } else { want };
                                if arg_slots.len() != want {
                                    return Err(AdapterError::inv(
                                        "age-port.arity",
                                        format!(
                                            "port constructor `{}` takes {want} field(s); the call carries {}",
                                        symbol,
                                        arg_slots.len()
                                        ),
                                    ));
                                }
                                let operands = if circle_diameter {
                                    vec![arg_slots[0], arg_slots[0]]
                                } else {
                                    arg_slots.clone()
                                };
                                let dst = self.temp_ty(result_ty)?;
                                self.emit(
                                    MirInstr::Aggregate {
                                        dst,
                                        record_ty: result_ty,
                                        operands,
                                    },
                                    sp,
                                )?;
                                return Ok(dst);
                            }
                            // PLAN-981（IF-981-GFX-AV-SEAM，UI058 AV 接面）：AGE
                            // 图形服务按声明表的车道分类派发——
                            // - ValueCtor（frame2d.at）：纯值构造 → 端口 record
                            //   Aggregate（与 material2d 同一执行面，AV 可独立
                            //   执行/观察）；
                            // - HostAlgorithm / HostIdentity：AV 观察车道在调用
                            //   点**具名拒**（fail-closed、零效果）——查询/输入/
                            //   行写/精灵算法与文件身份归图形宿主（UI058 中立
                            //   单元经 PLAN-938 host-authority 车道消费同一受检
                            //   产物），语言侧不复制图形引擎、不伪造值。
                            if let Some(gop) =
                                ace_core::source::age_resources::gfx_by_symbol(&symbol)
                            {
                                // 服务级信用计量（差额表 #6a）：调用点计入费率
                                // （021 原额，费率表与 UI058 T-02 联冻）；每函数
                                // 静态合计超 32 即具名拒——构造性零效果。动态
                                // 逐调用计费 + sticky 拒归宿主车道消费同表。
                                let cost =
                                    ace_core::source::age_resources::gfx_credit_cost(gop.callee);
                                self.gfx_credits = self.gfx_credits.saturating_add(cost);
                                if self.gfx_credits
                                    > ace_core::source::age_resources::GFX_CALLBACK_CREDIT_BUDGET
                                {
                                    return Err(AdapterError::uns(
                                        "lower.age-gfx-credits",
                                        format!(
                                            "gfx service `{}` costs {cost} credits; this \
                                             function's call sites now total {} against the \
                                             frozen per-callback budget {} (rate table co-frozen \
                                             with UI058 T-02; host-lane dynamic charging \
                                             consumes the same table)",
                                            gop.callee,
                                            self.gfx_credits,
                                            ace_core::source::age_resources::GFX_CALLBACK_CREDIT_BUDGET
                                        ),
                                    ));
                                }
                                match gop.lane {
                                    ace_core::source::age_resources::AgeGfxLane::ValueCtor => {
                                        let sig = self.out.imports[imp as usize].sig;
                                        let result_ty =
                                            self.out.sig_of(sig).map(|f| f.result).ok_or_else(
                                                || {
                                                    AdapterError::inv(
                                                        "age-gfx.signature",
                                                        "gfx constructor signature".into(),
                                                    )
                                                },
                                            )?;
                                        let want = ace_core::source::age_resources::AGE_PORT_FIELDS
                                            .iter()
                                            .find(|(n, _)| Some(*n) == gop.result_port_name())
                                            .map(|(_, fs)| fs.len())
                                            .unwrap_or(0);
                                        if arg_slots.len() != want {
                                            return Err(AdapterError::inv(
                                                "age-gfx.arity",
                                                format!(
                                                    "gfx constructor `{}` takes {want} field(s); the call carries {}",
                                                    symbol,
                                                    arg_slots.len()
                                                ),
                                            ));
                                        }
                                        // record 实参经借用视图到达（verify 纪律），
                                        // 而 Aggregate 需 owned 槽——D-981-GLOBAL-CLONE-GAP
                                        // 关闭后，同名记录视图经显式 CLONE（唯一合法
                                        // 视图→拥有跨接指令）深拷贝成 owned 临时槽再
                                        // 进 Aggregate；标量实参照常直用（material2d
                                        // 同形先例）。非同名记录的真错型仍具名拒
                                        // （verify 纪律双保险）。
                                        let mut owned_slots = Vec::with_capacity(arg_slots.len());
                                        for (si, slot) in arg_slots.iter().enumerate() {
                                            let slot_ty = self.slot_ty_all(*slot);
                                            let want_ty = self
                                                .out
                                                .types
                                                .get(result_ty as usize)
                                                .and_then(|t| match t {
                                                    MirType::Record(r) => r.fields.get(si),
                                                    _ => None,
                                                })
                                                .map(|f| f.ty);
                                            let Some(want) = want_ty else {
                                                owned_slots.push(*slot);
                                                continue;
                                            };
                                            if slot_ty == want {
                                                owned_slots.push(*slot);
                                                continue;
                                            }
                                            let matching_view = match (
                                                self.out.types.get(want as usize),
                                                self.out.types.get(slot_ty as usize),
                                            ) {
                                                (
                                                    Some(MirType::Record(want_r)),
                                                    Some(MirType::RecordView(got_r)),
                                                ) => want_r == got_r,
                                                _ => false,
                                            };
                                            if matching_view {
                                                let owned = self.temp_ty(want)?;
                                                self.emit(
                                                    MirInstr::Clone {
                                                        dst: owned,
                                                        src: *slot,
                                                    },
                                                    sp,
                                                )?;
                                                owned_slots.push(owned);
                                            } else {
                                                return Err(AdapterError::uns(
                                                    "lower.age-gfx-view-arg",
                                                    format!(
                                                        "gfx constructor `{}` argument #{si} has type {}; the field wants the owned record (a same-record borrow view clones; every other shape is rejected)",
                                                        symbol, slot_ty
                                                    ),
                                                ));
                                            }
                                        }
                                        let dst = self.temp_ty(result_ty)?;
                                        self.emit(
                                            MirInstr::Aggregate {
                                                dst,
                                                record_ty: result_ty,
                                                operands: owned_slots,
                                            },
                                            sp,
                                        )?;
                                        return Ok(dst);
                                    }
                                    lane => {
                                        // PLAN-981（IF-981-GFX-HOST-PORT）：宿主车道。
                                        // 单次 import 调用分流到注册 provider（未注册具名
                                        // 拒）；**端口结果**（query2d.segment/sweep、
                                        // image2d.png）同样走这一条调用——宿主一次返回
                                        // 完整 typed record（用户裁定 2026-11-18），由 AV
                                        // 按调用槽的 nominal record 类型逐字段复核后一次
                                        // 发布；字段读 0 credit，查询照原价收费。
                                        let _ = lane;
                                        let sig = self.out.imports[imp as usize].sig;
                                        let result_ty =
                                            self.out.sig_of(sig).map(|f| f.result).ok_or_else(
                                                || {
                                                    AdapterError::inv(
                                                        "age-gfx.signature",
                                                        "host op signature".into(),
                                                    )
                                                },
                                            )?;
                                        let dst = self.temp_ty(result_ty)?;
                                        self.emit(
                                            MirInstr::Call {
                                                callee: CalleeRef::Import(imp),
                                                dst,
                                                args: arg_slots.clone(),
                                            },
                                            sp,
                                        )?;
                                        return Ok(dst);
                                    }
                                }
                            }
                            // Module global accessors share the cell type and index.
                            let get =
                                symbol.strip_prefix(ace_core::source::packages::GLOBAL_GET_PREFIX);
                            let take =
                                symbol.strip_prefix(ace_core::source::packages::GLOBAL_TAKE_PREFIX);
                            if let Some(gname) = get.or(take) {
                                let sig = self.out.imports[imp as usize].sig;
                                let result_ty =
                                    self.out.sig_of(sig).map(|f| f.result).ok_or_else(|| {
                                        AdapterError::inv(
                                            "global.signature",
                                            "accessor signature".into(),
                                        )
                                    })?;
                                let cell_ty = global_cell_ty(self.out, result_ty);
                                let g = global_cell_index(self.out, gname, cell_ty);
                                let dst = self.temp_ty(result_ty)?;
                                if take.is_some() {
                                    let capability = ace_av_core::contract::GLOBAL_TAKE_CAPABILITY;
                                    if !self.out.capabilities.iter().any(|cap| cap == capability) {
                                        self.out.capabilities.push(capability.into());
                                    }
                                    self.emit(MirInstr::GlobalTake { dst, global: g }, sp)?;
                                } else {
                                    self.emit(MirInstr::GlobalGet { dst, global: g }, sp)?;
                                }
                                return Ok(dst);
                            }
                            if let Some(gname) = symbol.strip_prefix("module.global.set:") {
                                let sig = self.out.imports[imp as usize].sig;
                                let value_ty = self
                                    .out
                                    .sig_of(sig)
                                    .and_then(|f| f.params.first().copied())
                                    .ok_or_else(|| {
                                        AdapterError::inv(
                                            "global.signature",
                                            "accessor signature".into(),
                                        )
                                    })?;
                                if arg_slots.len() != 1 {
                                    return Err(AdapterError::inv(
                                        "global.signature",
                                        "global write needs one argument".into(),
                                    ));
                                }
                                let cell_ty = global_cell_ty(self.out, value_ty);
                                let g = global_cell_index(self.out, gname, cell_ty);
                                // record 借用视图 → cell 拥有值：实参槽已是 owned
                                // record（标量字段 record 在运行时按值复制；非复制
                                // record 的视图槽经显式 Clone 拷贝——GlobalSet 的
                                // src 槽型必须与 cell 型一致）。
                                let arg_ty = self.slot_ty_all(arg_slots[0]);
                                let src = if arg_ty == cell_ty {
                                    arg_slots[0]
                                } else {
                                    let owned = self.temp_ty(cell_ty)?;
                                    if matches!(
                                        (
                                            self.out.types.get(cell_ty as usize),
                                            self.out.types.get(arg_ty as usize),
                                        ),
                                        (Some(MirType::Str), Some(MirType::StrView))
                                    ) {
                                        self.emit(
                                            MirInstr::StrToOwned {
                                                dst: owned,
                                                view: arg_slots[0],
                                            },
                                            sp,
                                        )?;
                                    } else {
                                        self.emit(
                                            MirInstr::Clone {
                                                dst: owned,
                                                src: arg_slots[0],
                                            },
                                            sp,
                                        )?;
                                    }
                                    owned
                                };
                                let dst = self.temp_ty(self.t_i32)?;
                                self.emit(
                                    MirInstr::GlobalSet {
                                        dst,
                                        global: g,
                                        src,
                                    },
                                    sp,
                                )?;
                                return Ok(dst);
                            }
                            // Test marks: trace event + frozen i32 result.
                            let (event, value) = match symbol.as_str() {
                                "hir.test.mark_a" => (TraceEvent::MarkA, 1i32),
                                "hir.test.mark_b" => (TraceEvent::MarkB, 2),
                                other => {
                                    return Err(AdapterError::uns(
                                        "lower.intrinsic",
                                        format!("intrinsic `{}` is not in the av profile", other),
                                    ));
                                }
                            };
                            let dst = self.temp_ty(self.t_i32)?;
                            self.emit(MirInstr::Trace { event }, sp)?;
                            let c = self.const_i32(value)?;
                            self.emit(MirInstr::Const { dst, value: c }, sp)?;
                            return Ok(dst);
                        }
                        // Unit lowering (PLAN-828 T-04): a cross-function
                        // callee is a `fn:<name>` unit import call — the same
                        // shape split_units produces post-hoc; the checked
                        // linking environment resolves it at snapshot link
                        // with a signature check. PLAN-881 V-09: fn: imports
                        // now FALL THROUGH to the shared call lowering so a
                        // callee with mut-record params gets the SAME
                        // t_MutRet unwrap + write-back treatment as the
                        // Func-path call (the wrapper detection reads this
                        // import's wrapped signature).
                    }
                    // The callee signature comes from the HIR def table —
                    // forward and self references resolve before any body of
                    // that function has been lowered.
                    let callee_def = *callee;
                    let hir_ty = self
                        .hir_module
                        .defs
                        .get(callee_def.0 as usize)
                        .and_then(|d| d.kind.fn_type())
                        .ok_or_else(|| {
                            AdapterError::inv(
                                "lower.callee-sig",
                                "callee lacks a function type".to_string(),
                            )
                        })?;
                    // In the admitted scalar unit, every local callee's
                    // signature was already validated/interned in the unit
                    // import pass. Borrow it; rebuilding and cloning it here
                    // would own unneeded parameter tables at each call.
                    let scalar_unit = self.emission_reserve.is_some()
                        && !self.data
                        && !self.owned
                        && !self.collections();
                    let imported_sig = if scalar_unit {
                        match callee_ref {
                            CalleeRef::Import(index) => {
                                self.out.imports.get(index as usize).map(|i| i.sig)
                            }
                            _ => None,
                        }
                    } else {
                        None
                    };
                    let sig_idx = if let Some(sig) = imported_sig {
                        sig
                    } else {
                        fn_type_index_ext(
                            hir_ty,
                            self.hir_module,
                            self.out,
                            self.data,
                            self.owned,
                            &mut self.ty_memo,
                            &mut self.ty_visiting,
                        )?
                    };
                    let n_params = self
                        .out
                        .sig_of(sig_idx)
                        .map(|s| s.params.len())
                        .unwrap_or(0);
                    let mut actuals = emission_vec(
                        n_params,
                        &mut self.emission_bytes,
                        &mut self.emission_reserve,
                    )?;
                    actuals.resize(n_params, 0);
                    // PLAN-105 W108：文本实参的视图/owned 收敛——被调签名参数
                    // 位与实参槽在 Str/StrView 之间按位调和（concat 积/元素视图
                    // 是 StrView，字段/元素读在 owned 位是 Str；文本是视图语义
                    // 的值域，两端互转无观察差异）。
                    let sig_params: Vec<TypeIdx> = self
                        .out
                        .sig_of(sig_idx)
                        .map(|s| s.params.clone())
                        .unwrap_or_default();
                    for b in bindings {
                        let pos = b.param as usize;
                        if pos >= n_params {
                            return Err(AdapterError::inv(
                                "lower.binding",
                                format!("call binding param {} out of range", b.param),
                            ));
                        }
                        let mut slot = arg_slots[b.arg as usize];
                        if let Some(&pty) = sig_params.get(pos) {
                            let slot_ty = self.slot_ty_all(slot);
                            let wants_view =
                                matches!(self.out.types.get(pty as usize), Some(MirType::StrView));
                            let wants_owned =
                                matches!(self.out.types.get(pty as usize), Some(MirType::Str));
                            let has_view =
                                matches!(self.out.types.get(slot_ty as usize), Some(MirType::StrView));
                            let has_owned =
                                matches!(self.out.types.get(slot_ty as usize), Some(MirType::Str));
                            if wants_view && has_owned {
                                let view = self.temp_ty(pty)?;
                                self.emit(MirInstr::View { dst: view, src: slot }, sp)?;
                                slot = view;
                            } else if wants_owned && has_view {
                                let owned = self.temp_ty(pty)?;
                                self.emit(MirInstr::StrToOwned { dst: owned, view: slot }, sp)?;
                                slot = owned;
                            }
                        }
                        actuals[pos] = slot;
                    }
                    // R2-F08': does the callee carry mut record params? Its
                    // MIR sig result is then the t_MutRet wrapper.
                    //
                    // PLAN-871 T-05 gap (771 HIR fixture): a call can be lowered
                    // BEFORE the callee body (HIR declaration order is not a
                    // topological order), so the already-lowered function table
                    // may not carry the callee yet — reading only that table made
                    // the wrapper ABI order-dependent (the call took the plain
                    // HIR result type and the callee returned the wrapper).
                    // The wrapper ABI is a property of the DEF (param modes +
                    // types), so a forward reference derives the def-level
                    // signature through the same builder the callee will use.
                    let callee_sig_ty: Option<MirType> = if scalar_unit {
                        // Scalar signatures have no mut-record return wrapper.
                        None
                    } else {
                        match callee_ref {
                            CalleeRef::Import(ii) => self
                                .out
                                .imports
                                .get(ii as usize)
                                .and_then(|imp| self.out.types.get(imp.sig as usize).cloned()),
                            CalleeRef::Func(fi) => {
                                let table = self
                                    .out
                                    .funcs
                                    .get(fi as usize)
                                    .and_then(|f| self.out.types.get(f.sig as usize).cloned());
                                let already_wrapped = matches!(
                                    &table,
                                    Some(MirType::Fn(f))
                                        if matches!(
                                            self.out.types.get(f.result as usize),
                                            Some(MirType::Record(r)) if r.name.starts_with("t_MutRet_")
                                        )
                                );
                                // The def-level derivation belongs to the data/owned
                                // profiles (their t_MutRet ABI). The COLLECTIONS
                                // profile has its own type walker (Variants/lists are
                                // outside av.owned/1), so it keeps the table answer.
                                if already_wrapped
                                    || !(self.owned || self.data || self.collections())
                                {
                                    table
                                } else if self.collections() {
                                    if table.is_some() {
                                        table
                                    } else {
                                        let derived = collections_fn_sig_for_def(
                                            self.hir_module,
                                            callee_def.0,
                                            hir_ty,
                                            self.out,
                                        )?;
                                        self.out.types.get(derived as usize).cloned()
                                    }
                                } else {
                                    let overrides = self.sig_mode_overrides.clone();
                                    let derived = if self.owned {
                                        owned_fn_sig_for_def(
                                            self.hir_module,
                                            callee_def.0,
                                            hir_ty,
                                            self.out,
                                            &overrides,
                                        )?
                                    } else {
                                        data_fn_sig_for_def(
                                            self.hir_module,
                                            callee_def.0,
                                            hir_ty,
                                            self.out,
                                            &overrides,
                                        )?
                                    };
                                    self.out.types.get(derived as usize).cloned()
                                }
                            }
                        }
                    };
                    let wrapper_fields = match callee_sig_ty.as_ref() {
                        Some(MirType::Fn(f)) => match self.out.types.get(f.result as usize) {
                            Some(MirType::Record(r)) if r.name.starts_with("t_MutRet_") => {
                                Some((f.result, r.fields.clone()))
                            }
                            _ => None,
                        },
                        _ => None,
                    };
                    if let Some((wrap_ty, fields)) = wrapper_fields {
                        // The call result IS the wrapper: dst gets the WRAPPER
                        // type; then f0 = the source result, wb* write back.
                        let wrap_dst = self.temp_ty_from_cache(wrap_ty)?;
                        self.emit(
                            MirInstr::Call {
                                callee: callee_ref,
                                dst: wrap_dst,
                                args: actuals.clone(),
                            },
                            sp,
                        )?;
                        // f0: the SOURCE result. A copyable result copies out
                        // (FIELD_GET); an OWNED result (Str / resource record)
                        // is not Copy — FIELD_MOVE field 0 is the only
                        // ownership exit (R3-F08: FieldGet of a Str field only
                        // ever mints a view).
                        let mut wb_idx = 0;
                        let v = if is_unit_result {
                            let unit = self.out.intern_type(MirType::Unit);
                            self.temp_ty(unit)?
                        } else {
                            let v = self.temp_ty(ty)?;
                            let extract =
                                if ace_av_core::ownership::type_is_owned(self.out, fields[0].ty) {
                                    MirInstr::FieldMove {
                                        dst: v,
                                        root: wrap_dst,
                                        path: vec![0],
                                    }
                                } else {
                                    MirInstr::FieldGet {
                                        dst: v,
                                        base: wrap_dst,
                                        path: vec![0],
                                    }
                                };
                            self.emit(extract, sp)?;
                            wb_idx = 1;
                            v
                        };
                        // wb*: one write-back field per MUT-RECORD param of the
                        // callee, in signature order (fields[1..] mirror that
                        // order exactly). Only the callee's OWN mut params
                        // consume wrapper fields — plain (read-only) record
                        // args and non-record args contribute NOTHING (R3-F08:
                        // the old loop keyed on "any record actual", mis-
                        // indexing mixed signatures and panicking past the
                        // wrapper's field count).
                        for pos in self.callee_mut_record_params(callee_def, &callee_sig_ty) {
                            let back = self.temp_ty_from_cache(fields[wb_idx].ty)?;
                            // PLAN-881 V-09: a COPYABLE wb field copies out and
                            // copies back (data profile / copyable records on
                            // owned); an owned one keeps the transfer pair.
                            let wb_owned =
                                ace_av_core::ownership::type_is_owned(self.out, fields[wb_idx].ty);
                            if wb_owned {
                                self.emit(
                                    MirInstr::FieldMove {
                                        dst: back,
                                        root: wrap_dst,
                                        path: vec![wb_idx as u16],
                                    },
                                    sp,
                                )?;
                            } else {
                                self.emit(
                                    MirInstr::FieldGet {
                                        dst: back,
                                        base: wrap_dst,
                                        path: vec![wb_idx as u16],
                                    },
                                    sp,
                                )?;
                            }
                            // The write-back target: the ORIGINAL BorrowMut'd
                            // local — recover it from the HIR binding (the
                            // arg slot is the borrow temp).
                            if let Some(target) = self.mut_borrow_target(actuals[pos]) {
                                if wb_owned {
                                    self.emit(
                                        MirInstr::Move {
                                            dst: target,
                                            src: back,
                                        },
                                        sp,
                                    )?;
                                } else {
                                    self.emit(
                                        MirInstr::Copy {
                                            dst: target,
                                            src: back,
                                        },
                                        sp,
                                    )?;
                                }
                            } else if wb_owned {
                                // Untracked target: drop the extracted record
                                // (the borrow discipline was violated
                                // upstream).
                                self.emit(MirInstr::Drop { slot: back }, sp)?;
                            }
                            wb_idx += 1;
                        }
                        debug_assert_eq!(
                            wb_idx,
                            fields.len(),
                            "the wrapper is fully consumed: f0 + every wb field"
                        );
                        return Ok(v);
                    }
                    // PLAN-968: scheduler intrinsic calls rewrite to the
                    // dedicated SCHED operations (the import seam is the
                    // def-side identity only).
                    if let CalleeRef::Import(idx) = callee_ref {
                        let sym = self.out.imports[idx as usize].symbol.clone();
                        if sym.starts_with("__sched_") {
                            let dst = self.temp_ty(ty)?;
                            let instr =
                                sched_instr_of(&sym, dst, &actuals, self.hir_module, self.def_map)?;
                            let no_result = sched_op_has_no_result(&instr);
                            self.emit(instr, sp)?;
                            if no_result {
                                let c = self.const_i32(0)?;
                                self.emit(MirInstr::Const { dst, value: c }, sp)?;
                            }
                            return Ok(dst);
                        }
                    }
                    // PLAN-1081: a Unit-result call (the D-04 void-fn face —
                    // a void helper CALLED from another fn; only the entry
                    // was exercised before) must give its dst the Unit type:
                    // the generic unit-expression i32 remap above predates
                    // callable void fns and violates mir.call-result-type.
                    let unit_call = matches!(callee_ref, CalleeRef::Func(_))
                        && matches!(
                            self.body.exprs[eid.0 as usize].ty,
                            hir::TypeUse::Builtin(hir::BuiltinType::Unit)
                        );
                    let dst = if unit_call {
                        let u = self.out.intern_type(MirType::Unit);
                        self.temp_ty(u)?
                    } else {
                        self.temp_ty(ty)?
                    };
                    self.emit(
                        MirInstr::Call {
                            callee: callee_ref,
                            dst,
                            args: actuals,
                        },
                        sp,
                    )?;
                    Ok(dst)
                })();
                drop(arg_slots);
                self.release_owned(argument_bytes)?;
                result
            }
            hir::ExprKind::CallClosure { callee, eval_args } => {
                // Evaluate the function value first, then actuals in source
                // order. The verifier has already checked the signature.
                let closure = self.eval_expr(*callee, depth + 1)?;
                let mut args = Vec::with_capacity(eval_args.len());
                for arg in eval_args {
                    args.push(self.eval_expr(*arg, depth + 1)?);
                }
                // PLAN-964: a unit-RESULT closure call (block lambda whose
                // body is an effect statement) materializes the Unit result
                // — the eval_expr shortcut above types unit exprs as i32
                // for the NO_SLOT effect arms only.
                let dst = if self.collections()
                    && self.out.is_closures_profile()
                    && matches!(
                        self.body.exprs[eid.0 as usize].ty,
                        hir::TypeUse::Builtin(hir::BuiltinType::Unit)
                    ) {
                    let unit_ty = self.expr_ty(eid)?;
                    self.temp_ty_from_cache(unit_ty)?
                } else {
                    self.temp_ty(ty)?
                };
                self.emit(MirInstr::CallClosure { dst, closure, args }, sp)?;
                Ok(dst)
            }
            hir::ExprKind::CreateClosure { callee, captures } => {
                let callee_ref = self.def_map.get(&callee.0).cloned().ok_or_else(|| {
                    AdapterError::inv(
                        "lower.closure-callee",
                        format!("closure callee def {} has no MIR binding", callee.0),
                    )
                })?;
                // PLAN-909: the callee's capture locals in field order —
                // the per-field writability fact (a mutable Move capture is
                // the K06 private env cell; a Shared capture is a shared
                // cell) decides the operand shape below. PLAN-912: read from
                // the fact provider (whole-module scan or the verified
                // credential's creation-site record), never from a body this
                // document may not carry.
                let callee_capture_mutability: Vec<bool> = self
                    .closure_facts
                    .env_of(self.hir_module, callee.0)?
                    .map(|fields| fields.iter().map(|f| f.mutable).collect())
                    .unwrap_or_default();
                let mut operands = Vec::with_capacity(captures.len());
                for (field, capture) in captures.iter().enumerate() {
                    let source = *self
                        .slot_of_local
                        .get(capture.local.0 as usize)
                        .ok_or_else(|| {
                            AdapterError::inv(
                                "lower.local-ref",
                                "closure capture local is out of range".to_string(),
                            )
                        })?;
                    let source_ty = self.slot_ty_cache[source as usize];
                    let child_writes = callee_capture_mutability
                        .get(field)
                        .copied()
                        .unwrap_or(false);
                    let kind = match capture.mode {
                        hir::CaptureMode::Borrow => CaptureKind::Borrow,
                        hir::CaptureMode::Shared => {
                            // The cell handle share: the creator slot stays
                            // live and unpinned; the env field is one more
                            // owner of the SAME buffer.
                            CaptureKind::Shared
                        }
                        hir::CaptureMode::Move => {
                            let source_is_cell =
                                self.cell_locals.contains(&(capture.local.0 as usize));
                            let scalar_copy = matches!(
                                self.out.types.get(source_ty as usize),
                                Some(MirType::I32 | MirType::Bool | MirType::Char)
                            );
                            if source_is_cell {
                                // A move capture of a SHARED cell snapshots
                                // its CURRENT value at creation (the mixed
                                // row): the move copy is fully detached from
                                // the cell from here on. When the body
                                // WRITES it, the snapshot seeds a fresh
                                // PRIVATE cell the env alone owns.
                                let elem = self.cell_elem_of(source_ty).unwrap_or(source_ty);
                                let value = self.temp_ty_from_cache(elem)?;
                                let index = self.cell_index_slot(self.t_i32)?;
                                self.emit(
                                    MirInstr::ListGet {
                                        dst: value,
                                        base: source,
                                        index,
                                    },
                                    sp,
                                )?;
                                if child_writes {
                                    let cell = self.temp_ty(source_ty)?;
                                    self.emit(
                                        MirInstr::ListNew {
                                            dst: cell,
                                            list_ty: source_ty,
                                            cap: 1,
                                        },
                                        sp,
                                    )?;
                                    self.emit(MirInstr::ListPush { root: cell, value }, sp)?;
                                    operands.push(CaptureOperand {
                                        kind: CaptureKind::Move,
                                        src: cell,
                                    });
                                    continue;
                                }
                                operands.push(CaptureOperand {
                                    kind: CaptureKind::Move,
                                    src: value,
                                });
                                continue;
                            }
                            if scalar_copy && child_writes {
                                // K06 private env cell: copy the current
                                // scalar into a FRESH one-element list the
                                // environment alone owns; the source stays
                                // live and is never written back.
                                let copied = self.temp_ty_from_cache(source_ty)?;
                                self.emit(
                                    MirInstr::Copy {
                                        dst: copied,
                                        src: source,
                                    },
                                    sp,
                                )?;
                                let cell_ty = self.out.intern_type(MirType::List(
                                    ace_av_core::mir::ListTypeRef { elem: source_ty },
                                ));
                                let cell = self.temp_ty(cell_ty)?;
                                self.emit(
                                    MirInstr::ListNew {
                                        dst: cell,
                                        list_ty: cell_ty,
                                        cap: 1,
                                    },
                                    sp,
                                )?;
                                self.emit(
                                    MirInstr::ListPush {
                                        root: cell,
                                        value: copied,
                                    },
                                    sp,
                                )?;
                                operands.push(CaptureOperand {
                                    kind: CaptureKind::Move,
                                    src: cell,
                                });
                                continue;
                            }
                            if scalar_copy {
                                // Copy captures keep the source live. Copy to
                                // a fresh temp, then transfer that temp into
                                // the closure env so CREATE_CLOSURE retains
                                // one uniform ownership contract.
                                let copied = self.temp_ty_from_cache(source_ty)?;
                                self.emit(
                                    MirInstr::Copy {
                                        dst: copied,
                                        src: source,
                                    },
                                    sp,
                                )?;
                                operands.push(CaptureOperand {
                                    kind: CaptureKind::Move,
                                    src: copied,
                                });
                                continue;
                            }
                            CaptureKind::Move
                        }
                    };
                    operands.push(CaptureOperand { kind, src: source });
                }
                let dst = self.temp_ty(ty)?;
                self.emit(
                    MirInstr::CreateClosure {
                        dst,
                        callee: callee_ref,
                        captures: operands,
                    },
                    sp,
                )?;
                Ok(dst)
            }
            // -- PLAN-821 owned text surface (av.owned/1) ------------------
            hir::ExprKind::StrLit { value } if self.owned => {
                // Destination kind follows the expression's HIR type: an
                // owning context materializes a fresh buffer; a borrowing
                // context gets the immortal static view (770).
                let dst = self.temp_ty(ty)?;
                let c = self
                    .out
                    .intern_const(MirConst::Str(value.as_bytes().to_vec().into_boxed_slice()));
                self.emit(MirInstr::Const { dst, value: c }, sp)?;
                Ok(dst)
            }
            hir::ExprKind::CharLit { scalar } if self.owned => {
                let dst = self.temp_ty(ty)?;
                let ch = char::from_u32(*scalar).ok_or_else(|| {
                    AdapterError::inv(
                        "lower.char-domain",
                        format!("char literal {scalar:#x} is not a Unicode scalar"),
                    )
                })?;
                let c = self.out.intern_const(MirConst::Char(ch));
                self.emit(MirInstr::Const { dst, value: c }, sp)?;
                Ok(dst)
            }
            hir::ExprKind::TextLen { operand } if self.owned && !self.collections() => {
                let views_start = self.pending_temp_views.len();
                let v = self.text_view_operand(operand, depth)?;
                let dst = self.temp_ty(ty)?;
                self.emit(MirInstr::StrLen { dst, view: v }, sp)?;
                self.end_temp_views_since(views_start)?;
                Ok(dst)
            }
            hir::ExprKind::TextLenBytes { operand } if self.owned && !self.collections() => {
                let views_start = self.pending_temp_views.len();
                let v = self.text_view_operand(operand, depth)?;
                let dst = self.temp_ty(ty)?;
                self.emit(MirInstr::StrLenBytes { dst, view: v }, sp)?;
                self.end_temp_views_since(views_start)?;
                Ok(dst)
            }
            hir::ExprKind::TextCharAt { operand, index } if self.owned && !self.collections() => {
                let views_start = self.pending_temp_views.len();
                let v = self.text_view_operand(operand, depth)?;
                let i = self.eval_expr(*index, depth + 1)?;
                let dst = self.temp_ty(ty)?;
                self.emit(
                    MirInstr::StrCharAt {
                        dst,
                        view: v,
                        index: i,
                    },
                    sp,
                )?;
                self.end_temp_views_since(views_start)?;
                Ok(dst)
            }
            hir::ExprKind::TextSlice {
                operand,
                start,
                end,
            } if self.owned && !self.collections() => {
                let views_start = self.pending_temp_views.len();
                let v = self.text_view_operand(operand, depth)?;
                let a = self.eval_expr(*start, depth + 1)?;
                let b = self.eval_expr(*end, depth + 1)?;
                let dst = self.temp_ty(ty)?;
                self.emit(
                    MirInstr::StrSlice {
                        dst,
                        view: v,
                        start: a,
                        end: b,
                    },
                    sp,
                )?;
                self.end_temp_views_since_except(views_start, &[dst])?;
                Ok(dst)
            }
            hir::ExprKind::TextConcat { lhs, rhs } if self.owned => {
                // PLAN-894: concat operands are VIEWS by contract — an
                // owned operand (a local or an owned-producing RHS) views
                // first, the same dispatch as the str ops. PLAN-964 (L-22):
                // the collections/closures family admits f-string chains
                // too (they lower to left-nested TextConcat). The result is
                // a fresh OWNED buffer, so the operand views end here and
                // an enclosing call may move the operand owner.
                let views_start = self.pending_temp_views.len();
                let l = self.text_view_operand(lhs, depth + 1)?;
                let r = self.text_view_operand(rhs, depth + 1)?;
                let dst = self.temp_ty(ty)?;
                self.emit(
                    MirInstr::StrConcat {
                        dst,
                        lhs: l,
                        rhs: r,
                    },
                    sp,
                )?;
                self.end_temp_views_since(views_start)?;
                Ok(dst)
            }
            // PLAN-889: the collections source descriptor also exposes the
            // already-defined explicit owned-Str clone. Keep one mapping.
            hir::ExprKind::TextClone { operand }
                if self.owned && (!self.collections() || self.out.is_collections_profile()) =>
            {
                // Clone of an OWNED Str re-buffers; clone of a view is the
                // owned copy of its range (770 AP-2 over both receivers).
                let v = self.eval_expr(*operand, depth + 1)?;
                let src_ty = self.slot_ty_all(v);
                let dst = self.temp_ty(ty)?;
                match self.out.types.get(src_ty as usize) {
                    Some(MirType::StrView) => {
                        self.emit(MirInstr::StrToOwned { dst, view: v }, sp)?;
                    }
                    _ => {
                        self.emit(MirInstr::Clone { dst, src: v }, sp)?;
                    }
                }
                Ok(dst)
            }
            hir::ExprKind::ClosureClone { operand } if self.out.is_closures_profile() => {
                let src = self.eval_expr(*operand, depth + 1)?;
                let dst = self.temp_ty(ty)?;
                self.emit(MirInstr::Clone { dst, src }, sp)?;
                Ok(dst)
            }
            hir::ExprKind::TextToOwned { operand } if self.owned => {
                let src = self.eval_expr(*operand, depth + 1)?;
                let dst = self.temp_ty(ty)?;
                // Checked HIR permits either text representation. Owned text
                // needs a fresh copy, while a view must be materialized.
                let instruction = if matches!(self.out.types.get(self.slot_ty_all(src) as usize), Some(MirType::Str)) {
                    MirInstr::Clone { dst, src }
                } else {
                    MirInstr::StrToOwned { dst, view: src }
                };
                self.emit(instruction, sp)?;
                Ok(dst)
            }
            hir::ExprKind::TextFromChar { operand } if self.owned => {
                // PLAN-975 B1: char -> fresh owned 1-scalar Str.
                let v = self.eval_expr(*operand, depth + 1)?;
                let dst = self.temp_ty(ty)?;
                self.emit(MirInstr::StrFromChar { dst, ch: v }, sp)?;
                Ok(dst)
            }
            hir::ExprKind::TextToBorrowed { operand } if self.owned => {
                // `.to(str)` of an owned Str slot mints a rooted VIEW; of a
                // view it is the identity borrow (a legal view share).
                let src_ty = self.expr_ty(*operand)?;
                let v = self.eval_expr(*operand, depth + 1)?;
                let dst = self.temp_ty(ty)?;
                match self.out.types.get(src_ty as usize) {
                    Some(MirType::Str) => {
                        self.emit(MirInstr::View { dst, src: v }, sp)?;
                    }
                    _ => {
                        self.emit(MirInstr::Copy { dst, src: v }, sp)?;
                    }
                }
                Ok(dst)
            }
            hir::ExprKind::CharToCodepoint { operand } if self.owned => {
                let v = self.eval_expr(*operand, depth + 1)?;
                let dst = self.temp_ty(ty)?;
                self.emit(MirInstr::CharToCodepoint { dst, ch: v }, sp)?;
                Ok(dst)
            }
            hir::ExprKind::CharFromCodepoint { operand } if self.owned => {
                let v = self.eval_expr(*operand, depth + 1)?;
                let dst = self.temp_ty(ty)?;
                self.emit(MirInstr::CharFromCodepoint { dst, code: v }, sp)?;
                Ok(dst)
            }
            hir::ExprKind::OwnedClone { operand } if self.collections() => {
                let src = self.eval_expr(*operand, depth + 1)?;
                let dst = self.temp_ty(ty)?;
                if matches!(
                    (
                        self.out.types.get(ty as usize),
                        self.out.types.get(self.slot_ty_all(src) as usize),
                    ),
                    (Some(MirType::Str), Some(MirType::StrView))
                ) {
                    self.emit(MirInstr::StrToOwned { dst, view: src }, sp)?;
                } else {
                    self.emit(MirInstr::Clone { dst, src }, sp)?;
                }
                Ok(dst)
            }
            hir::ExprKind::RecordClone { base, .. } if self.owned || self.collections() => {
                let v = self.eval_expr(*base, depth + 1)?;
                let src_ty = self.slot_ty_all(v);
                let dst = self.temp_ty(ty)?;
                // PLAN-871 T-05 gap (782 TP02): the base of a record clone can
                // be a READ-ONLY VIEW — a plain `t: Tok` parameter is typed as
                // `RecordView` (R1-F08). CLONE requires an owned value, so a
                // view source is deep-copied FIELD BY FIELD into a fresh
                // record (owned fields cloned, scalars copied). That is the
                // retiring lowering's `t.clone()` semantics on a borrowed
                // record; without it the verifier rightly refuses
                // `mir.clone-type` (view → record).
                let view_fields = match self.out.types.get(src_ty as usize) {
                    Some(MirType::RecordView(r)) => Some(r.fields.clone()),
                    _ => None,
                };
                let dst_is_record =
                    matches!(self.out.types.get(ty as usize), Some(MirType::Record(_)));
                match view_fields {
                    Some(fields) if dst_is_record => {
                        let has_owned_non_str_field = fields.iter().any(|f| {
                            !matches!(self.out.types.get(f.ty as usize), Some(MirType::Str))
                                && ace_av_core::ownership::type_is_owned(self.out, f.ty)
                        });
                        if has_owned_non_str_field {
                            // D-981-GLOBAL-CLONE-GAP: `MirInstr::Clone` is the unique
                            // view→owned crossing certified by mir_verify and executed
                            // by AV's explicit-worklist `clone_owned_value` (records,
                            // lists, strings, variants). Use it directly when the
                            // record contains owned fields like `[]T` or nested records.
                            self.emit(MirInstr::Clone { dst, src: v }, sp)?;
                            return Ok(dst);
                        }
                        let mut operands = Vec::with_capacity(fields.len());
                        for (i, f) in fields.iter().enumerate() {
                            // Str fields read as a BORROW VIEW in the owned
                            // profile (782: 字段读取=视图), so the fresh owner
                            // comes from `StrToOwned` over that view.
                            if matches!(self.out.types.get(f.ty as usize), Some(MirType::Str)) {
                                let str_view_t = self.out.intern_type(MirType::StrView);
                                let view = self.temp_ty(str_view_t)?;
                                self.emit(
                                    MirInstr::FieldGet {
                                        dst: view,
                                        base: v,
                                        path: vec![i as u16],
                                    },
                                    sp,
                                )?;
                                let owned = self.temp_ty(f.ty)?;
                                self.emit(MirInstr::StrToOwned { dst: owned, view }, sp)?;
                                operands.push(owned);
                                continue;
                            }
                            let got = self.temp_ty(f.ty)?;
                            self.emit(
                                MirInstr::FieldGet {
                                    dst: got,
                                    base: v,
                                    path: vec![i as u16],
                                },
                                sp,
                            )?;
                            operands.push(got);
                        }
                        self.emit(
                            MirInstr::Aggregate {
                                dst,
                                record_ty: ty,
                                operands,
                            },
                            sp,
                        )?;
                        Ok(dst)
                    }
                    _ => {
                        self.emit(MirInstr::Clone { dst, src: v }, sp)?;
                        Ok(dst)
                    }
                }
            }
            hir::ExprKind::Move { inner } if self.owned => {
                // Whole-root transfer: the inner expression must be a
                // whole-local read (verify.partial-move is the source
                // gate); evaluate it to its slot and MOVE out of it.
                match &self.body.exprs[inner.0 as usize].kind {
                    hir::ExprKind::ReadLocal { local } => {
                        let src = self.slot_of_local[local.0 as usize];
                        let dst = self.temp_ty(ty)?;
                        self.emit(MirInstr::Move { dst, src }, sp)?;
                        Ok(dst)
                    }
                    _ => Err(AdapterError::uns(
                        "lower.expr",
                        ".move must wrap a whole-local read (partial moves are verify-rejected)"
                            .to_string(),
                    )),
                }
            }
            hir::ExprKind::BorrowView { base } if self.owned => {
                // R1-F08: a borrowed record argument is a PASS-THROUGH —
                // the record stays in its caller slot; the callee's
                // RecordView param signature carries the no-kill borrow
                // (782 ABI-D `*const`; the ownership analysis and the
                // runtime are both sig-driven).
                self.eval_expr(*base, depth + 1)
            }
            hir::ExprKind::BorrowMut { local } if self.owned || self.data => {
                // R2-F08': `a.mut` — the exclusive write-back borrow. On
                // the owned profile the whole local MOVES into a
                // call-argument temp (exclusivity by transfer; the Call
                // arm's write-back MOVE restores the caller's local from
                // the callee's returned wrapper). PLAN-881 V-09: the data
                // profile — and any COPYABLE record on the owned profile —
                // borrows BY VALUE (a plain Copy temp + Copy write-back;
                // records are pure values there, exclusivity is the
                // source-level mut-conflict contract).
                let slot = self
                    .slot_of_local
                    .get(local.0 as usize)
                    .copied()
                    .ok_or_else(|| {
                        AdapterError::inv(
                            "lower.borrow",
                            format!("mut borrow of unknown local {}", local.0),
                        )
                    })?;
                let ty = self.slot_ty_cache[slot as usize];
                if matches!(self.out.types.get(ty as usize), Some(MirType::Record(_))) {
                    // A record mut-argument uses the caller's actual slot
                    // directly. Normal success restores it from the mut-return
                    // wrapper, while a language-error unwind restores the same
                    // slot from the callee's last written parameter value.
                    // Copying into a private temp here would make the original
                    // binding unreachable on the exceptional path.
                    self.mut_borrow_temps.push((slot, slot));
                    return Ok(slot);
                }
                let tmp = self.temp_ty(ty)?;
                self.mut_borrow_temps.push((tmp, slot));
                let owned_ty = ace_av_core::ownership::type_is_owned(self.out, ty);
                if owned_ty {
                    self.emit(
                        MirInstr::Move {
                            dst: tmp,
                            src: slot,
                        },
                        sp,
                    )?;
                } else {
                    self.emit(
                        MirInstr::Copy {
                            dst: tmp,
                            src: slot,
                        },
                        sp,
                    )?;
                }
                Ok(tmp)
            }
            // -- PLAN-820 record surface (av.data/1) ----------------------
            hir::ExprKind::RecordCtor {
                record,
                eval_args,
                bindings,
            } => {
                if !self.data && !self.owned {
                    return Err(AdapterError::uns(
                        "lower.expr",
                        "record construction is outside the av.core-i32/1 profile".to_string(),
                    ));
                }
                // Source-order evaluation into temps (side effects as
                // written — never re-sorted by declaration order), then the
                // binding map projects into DECLARATION field order for
                // AGGREGATE (contract-decision §4/§7).
                let mut arg_slots = Vec::with_capacity(eval_args.len());
                for a in eval_args {
                    let s = self.eval_expr(*a, depth + 1)?;
                    // PLAN-871 T-05 gap (771 SP05 "named-then-mut", F-771-R2-01):
                    // a constructor operand is CAPTURED at its own source-order
                    // evaluation point. A copyable record argument evaluated to
                    // a LIVE local slot must be snapshotted NOW — a later
                    // sibling `.mut` call (by-value borrow) rewrites that local
                    // through its copy-back, which would retroactively change
                    // the already-evaluated field. Owned (resource) operands
                    // are already fresh transfer temps (move/clone required by
                    // the source surface), so they need no extra copy.
                    let t = self.slot_ty_all(s);
                    let copyable_record =
                        matches!(self.out.types.get(t as usize), Some(MirType::Record(_)))
                            && !ace_av_core::ownership::type_is_owned(self.out, t);
                    if copyable_record {
                        let snap = self.temp_ty(t)?;
                        self.emit(MirInstr::Copy { dst: snap, src: s }, sp)?;
                        arg_slots.push(snap);
                    } else {
                        arg_slots.push(s);
                    }
                }
                let shape = match self.hir_module.types.get(record.0 as usize) {
                    Some(hir::TypeDef {
                        kind: hir::TypeKind::Record(s),
                        ..
                    }) => s,
                    _ => {
                        return Err(AdapterError::inv(
                            "lower.record-ref",
                            format!("constructor type id {} is not a record", record.0),
                        ))
                    }
                };
                let rec_ty = if self.collections() {
                    collections_type_idx_of(
                        &hir::TypeUse::Ref(*record),
                        self.hir_module,
                        self.out,
                        &mut self.ty_memo,
                        &mut self.ty_visiting,
                    )?
                } else if self.owned {
                    owned_type_idx_of(
                        &hir::TypeUse::Ref(*record),
                        self.hir_module,
                        self.out,
                        &mut self.ty_memo,
                        &mut self.ty_visiting,
                    )?
                } else {
                    type_idx_of_use(
                        &hir::TypeUse::Ref(*record),
                        self.hir_module,
                        self.out,
                        self.data,
                        &mut self.ty_memo,
                        &mut self.ty_visiting,
                    )?
                };
                let nfields = shape.fields.len();
                if bindings.len() != nfields {
                    return Err(AdapterError::inv(
                        "lower.binding",
                        format!(
                            "constructor binds {} fields, record declares {}",
                            bindings.len(),
                            nfields
                        ),
                    ));
                }
                let mut operands: Vec<SlotId> = vec![0; nfields];
                for b in bindings {
                    if b.field as usize >= nfields {
                        return Err(AdapterError::inv(
                            "lower.binding",
                            format!("constructor field index {} out of range", b.field),
                        ));
                    }
                    if b.arg as usize >= arg_slots.len() {
                        return Err(AdapterError::inv(
                            "lower.binding",
                            format!("constructor arg index {} out of range", b.arg),
                        ));
                    }
                    operands[b.field as usize] = arg_slots[b.arg as usize];
                }
                // PLAN-105 W105：AGE 文本字面量实参是 StrView 值；owned-Str
                // 字段位在此收敛为 owned（StrToOwned）——borrowed 视图永不进
                // 记录字段（`mir.field-borrow` 的镜像约束）。
                // PLAN-105 W106：读取已有的 owned-Str 局部时保留原所有者，
                // 例如循环中的 013 ToggleTodo。字面量、调用及显式 `.move`
                // 已产生构造器可以消耗的临时槽。
                if let Some(MirType::Record(rec)) = self.out.types.get(rec_ty as usize).cloned() {
                    for (fi, f) in rec.fields.iter().enumerate() {
                        let Some(&op) = operands.get(fi) else {
                            continue;
                        };
                        let slot_ty = self.slot_ty_all(op);
                        if matches!(self.out.types.get(f.ty as usize), Some(MirType::Str)) {
                            match self.out.types.get(slot_ty as usize) {
                                Some(MirType::StrView) => {
                                    let owned = self.temp_ty(f.ty)?;
                                    self.emit(
                                        MirInstr::StrToOwned {
                                            dst: owned,
                                            view: op,
                                        },
                                        sp,
                                    )?;
                                    operands[fi] = owned;
                                }
                                Some(MirType::Str) => {
                                    // PLAN-1139 T-05: the W106 copy exists so a
                                    // repeated LOOP read of a NAMED local is not
                                    // consumed by the ctor. A fresh temp (owned
                                    // literal materialization, concat, explicit
                                    // clone, `.move` result) is never re-read:
                                    // its buffer transfers into the record like
                                    // the Aggregate contract says, so cloning it
                                    // only bought an extra arena buffer (the
                                    // first-case/recipe/sweep oracles pin two
                                    // allocations, not three).
                                    if op >= self.base_slots {
                                        continue;
                                    }
                                    let copy = self.temp_ty(f.ty)?;
                                    if matches!(
                                        (
                                            self.out.types.get(f.ty as usize),
                                            self.out.types.get(self.slot_ty_all(op) as usize),
                                        ),
                                        (Some(MirType::Str), Some(MirType::StrView))
                                    ) {
                                        self.emit(MirInstr::StrToOwned { dst: copy, view: op }, sp)?;
                                    } else {
                                        self.emit(MirInstr::Clone { dst: copy, src: op }, sp)?;
                                    }
                                    operands[fi] = copy;
                                }
                                _ => {}
                            }
                            continue;
                        }
                        // Record parameter arrives as `RecordView(r)` while
                        // `Aggregate` fields own `Record(r)` (D-981-GLOBAL-CLONE-GAP,
                        // mirroring the gfx constructor leg): deep-clone a
                        // same-nominal `RecordView` into an owned temp slot.
                        let matching_record_view = match (
                            self.out.types.get(f.ty as usize),
                            self.out.types.get(slot_ty as usize),
                        ) {
                            (Some(MirType::Record(want_r)), Some(MirType::RecordView(got_r))) => {
                                want_r == got_r
                            }
                            _ => false,
                        };
                        if matching_record_view {
                            let owned = self.temp_ty(f.ty)?;
                            self.emit(MirInstr::Clone { dst: owned, src: op }, sp)?;
                            operands[fi] = owned;
                        }
                    }
                }
                let dst = self.temp_ty(rec_ty)?;
                self.emit(
                    MirInstr::Aggregate {
                        dst,
                        record_ty: rec_ty,
                        operands,
                    },
                    sp,
                )?;
                Ok(dst)
            }
            // -- PLAN-864 collections surface ------------------------------
            hir::ExprKind::ArrayNew { elems, .. }
                if self.collections() || self.collections_event() =>
            {
                let ty = self.expr_ty(eid)?;
                let mut elem_slots = Vec::with_capacity(elems.len());
                for &el in elems {
                    let s = self.eval_expr(el, depth + 1)?;
                    elem_slots.push(s);
                }
                let dst = self.temp_ty(ty)?;
                self.emit(
                    MirInstr::ArrayNew {
                        dst,
                        array_ty: ty,
                        elems: elem_slots,
                    },
                    sp,
                )?;
                Ok(dst)
            }
            hir::ExprKind::ListNew { list } if self.collections() || self.collections_event() => {
                let ty = self.expr_ty(eid)?;
                let dst = self.temp_ty(ty)?;
                self.emit(
                    MirInstr::ListNew {
                        dst,
                        list_ty: ty,
                        cap: 4,
                    },
                    sp,
                )?;
                Ok(dst)
            }
            hir::ExprKind::ListLen { list } if self.collections() || self.collections_event() => {
                let l = self.eval_expr(*list, depth + 1)?;
                let dst = self.temp_ty(ty)?;
                self.emit(MirInstr::ListLen { dst, src: l }, sp)?;
                Ok(dst)
            }
            hir::ExprKind::ListPush { list, value } if self.collections() || self.collections_event() => {
                let l = self.eval_expr(*list, depth + 1)?;
                let v = self.eval_expr(*value, depth + 1)?;
                // PLAN-105 W108：文本 concat 的积是 StrView（表达式位视图语义）；
                // owned-Str 元素位在此收敛为 owned（StrToOwned）——视图值不进
                // 列表元素（`mir.list-type` 的 push 侧镜像）。
                let l_ty = self.slot_ty_all(l);
                let elem = match self.out.types.get(l_ty as usize).cloned() {
                    Some(MirType::List(ListTypeRef { elem })) => Some(elem),
                    Some(MirType::Array(ace_av_core::mir::ArrayTypeRef { elem, .. })) => Some(elem),
                    _ => None,
                };
                let v = match elem {
                    Some(e)
                        if matches!(self.out.types.get(e as usize), Some(MirType::Str))
                            && matches!(
                                self.out.types.get(self.slot_ty_all(v) as usize),
                                Some(MirType::StrView)
                            ) =>
                    {
                        let owned = self.temp_ty(e)?;
                        self.emit(MirInstr::StrToOwned { dst: owned, view: v }, sp)?;
                        owned
                    }
                    _ => v,
                };
                // PLAN-1153（026 真语料）：动态行推进**记录元素**列表，见
                // [`Self::push_dynamic_row`]。
                let projected = match elem {
                    Some(e) => match self.out.types.get(e as usize).cloned() {
                        Some(MirType::Record(record)) => {
                            self.push_dynamic_row(l, v, e, record, sp)?;
                            true
                        }
                        _ => false,
                    },
                    None => false,
                };
                if !projected {
                    self.emit(MirInstr::ListPush { root: l, value: v }, sp)?;
                }
                Ok(NO_SLOT)
            }
            hir::ExprKind::ListInsert { list, index, value }
            | hir::ExprKind::ListSet { list, index, value }
                if self.collections() || self.collections_event() =>
            {
                let l = self.eval_expr(*list, depth + 1)?;
                let i = self.eval_expr(*index, depth + 1)?;
                let v = self.eval_expr(*value, depth + 1)?;
                let is_insert = matches!(
                    &self.body.exprs[eid.0 as usize].kind,
                    hir::ExprKind::ListInsert { .. }
                );
                if is_insert {
                    self.emit(
                        MirInstr::ListInsert {
                            root: l,
                            index: i,
                            value: v,
                        },
                        sp,
                    )?;
                } else {
                    self.emit(
                        MirInstr::ListSet {
                            root: l,
                            index: i,
                            value: v,
                        },
                        sp,
                    )?;
                }
                Ok(NO_SLOT)
            }
            hir::ExprKind::ListGet { list, index } if self.collections() || self.collections_event() => {
                // PLAN-105 W108：**文本元素**的整元素读（视图位/owned 位）走
                // LIST_FIELD_VIEW 空路径——元素类型取**列表的 MIR 实际元素**
                //（W108 的元素位映射落 owned Str），不用 elem_vt_of（表达式位
                // 映射 plain str → StrView，会错过本臂）。012 的视图循环变量
                // 读（`for r in .w_rows`）由此入域。
                let l = self.eval_expr(*list, depth + 1)?;
                let i = self.eval_expr(*index, depth + 1)?;
                let age_elem_view = self
                    .out
                    .capabilities
                    .iter()
                    .any(|cap| cap == AGE_ELEM_VIEW_CAPABILITY);
                let list_ty = self.slot_ty_all(l);
                if let Some(MirType::List(ListTypeRef { elem }))
                | Some(MirType::Array(ace_av_core::mir::ArrayTypeRef { elem, .. })) =
                    self.out.types.get(list_ty as usize)
                {
                    let elem = *elem;
                    if age_elem_view
                        && matches!(self.out.types.get(elem as usize), Some(MirType::Str))
                    {
                        let view_ty = self.out.intern_type(MirType::StrView);
                        let view = self.temp_ty(view_ty)?;
                        self.emit(
                            MirInstr::ListFieldView {
                                dst: view,
                                base: l,
                                index: i,
                                path: Vec::new(),
                            },
                            sp,
                        )?;
                        if ty == view_ty {
                            return Ok(view);
                        }
                        let dst = self.temp_ty(elem)?;
                        self.emit(MirInstr::StrToOwned { dst, view }, sp)?;
                        return Ok(dst);
                    }
                }
                if self.hir_elem_owned(*list)? {
                    // PLAN-962: on the aggregates surface a whole-element
                    // read is a VIEW read — the resolver only produces it
                    // tainted (ElemView, empty path) and rejects every
                    // materializing use, so the alias temp below is never
                    // free-scheduled (the owning list's free cascades).
                    // Representation: the frozen 822 place machinery —
                    // LIST_PLACE mints a retained element reference
                    // (buffer identity + epoch revalidated at every use),
                    // PLACE_GET reads through the borrow. Frozen-profile
                    // bundles keep the controlled rejection below.
                    // PLAN-105 T-02（U03 真语料 013）：AGE 组件面（collections 域
                    // + 文本能力）的元素视图已在 verify 层按 ElemView 裁决，lowering
                    // 用同一 place 机制读整元素/字段视图（`xs[i].text`）。
                    let aggregates = self.out.capabilities.iter().any(|c| c == "av.aggregates/1");
                    let age_component_text = self
                        .out
                        .capabilities
                        .iter()
                        .any(|c| c == AGE_ELEM_VIEW_CAPABILITY);
                    if !aggregates && !age_component_text {
                        // verify guarantees this never happens (view-escape);
                        // keep the lowering total for programmatic bundles.
                        return Err(AdapterError::inv(
                            "lower.list-get-owned",
                            "list_get over an owned-element list has no value lowering".to_string(),
                        ));
                    }
                    let elem = self.elem_vt_of(*list)?;
                    return self.read_list_place(l, i, elem, sp);
                }
                let dst = self.temp_ty(ty)?;
                self.emit(
                    MirInstr::ListGet {
                        dst,
                        base: l,
                        index: i,
                    },
                    sp,
                )?;
                Ok(dst)
            }
            hir::ExprKind::ListRemove { list, index } if self.collections() || self.collections_event() => {
                let l = self.eval_expr(*list, depth + 1)?;
                let i = self.eval_expr(*index, depth + 1)?;
                let dst = self.temp_ty(ty)?;
                self.emit(
                    MirInstr::ListRemove {
                        dst,
                        root: l,
                        index: i,
                    },
                    sp,
                )?;
                Ok(dst)
            }
            hir::ExprKind::ListClear { list } if self.collections() || self.collections_event() => {
                // `xs.clear()` — remove-from-tail loop (no LIST_CLEAR opcode
                // exists in profile 4 and none is added): per round, re-read
                // len; when > 0, remove(len-1) and (for owned elements)
                // drop the removed value. Frame teardown releases the empty
                // container at the exits.
                let l = self.eval_expr(*list, depth + 1)?;
                let elem_ty = match &self.body.exprs[list.0 as usize].ty {
                    hir::TypeUse::Ref(tid) => {
                        match self.hir_module.types.get(tid.0 as usize).map(|t| &t.kind) {
                            Some(hir::TypeKind::List { elem })
                            | Some(hir::TypeKind::Array { elem, .. }) => Some(collections_type_idx_of(
                                elem,
                                self.hir_module,
                                self.out,
                                &mut self.ty_memo.clone(),
                                &mut self.ty_visiting.clone(),
                            )?),
                            _ => None,
                        }
                    }
                    _ => None,
                };
                let owned_elem = self.hir_elem_owned(*list)?;
                let t_i32 = self.out.intern_type(MirType::I32);
                let t_bool = self.out.intern_type(MirType::Bool);
                let header = self.new_block()?;
                let body_b = self.new_block()?;
                let exit_b = self.new_block()?;
                self.set_term(Terminator::Jump { target: header });
                self.cur = header;
                self.terminated = false;
                let n = self.temp_ty(t_i32)?;
                self.emit(MirInstr::ListLen { dst: n, src: l }, sp)?;
                let zero = self.temp_ty(t_i32)?;
                let c0 = self.out.intern_const(MirConst::I32(0));
                self.emit(
                    MirInstr::Const {
                        dst: zero,
                        value: c0,
                    },
                    sp,
                )?;
                let c = self.temp_ty(t_bool)?;
                self.emit(
                    MirInstr::Bin {
                        op: BinOp::GtI32,
                        dst: c,
                        lhs: n,
                        rhs: zero,
                    },
                    sp,
                )?;
                self.set_term(Terminator::Branch {
                    cond: c,
                    then: body_b,
                    else_: exit_b,
                });
                self.cur = body_b;
                self.terminated = false;
                let one = self.temp_ty(t_i32)?;
                let c1 = self.out.intern_const(MirConst::I32(1));
                self.emit(
                    MirInstr::Const {
                        dst: one,
                        value: c1,
                    },
                    sp,
                )?;
                let idx = self.temp_ty(t_i32)?;
                self.emit(
                    MirInstr::Bin {
                        op: BinOp::SubI32,
                        dst: idx,
                        lhs: n,
                        rhs: one,
                    },
                    sp,
                )?;
                let e = self.temp_ty(elem_ty.unwrap_or(t_i32))?;
                self.emit(
                    MirInstr::ListRemove {
                        dst: e,
                        root: l,
                        index: idx,
                    },
                    sp,
                )?;
                if owned_elem {
                    self.emit(MirInstr::Drop { slot: e }, sp)?;
                }
                self.set_term(Terminator::Jump { target: header });
                self.cur = exit_b;
                self.terminated = false;
                Ok(NO_SLOT)
            }
            hir::ExprKind::VariantCtor {
                variant,
                disc,
                payload,
            } if self.collections() => {
                let vt = self.expr_ty(eid)?;
                let pl = match payload {
                    Some(p) => Some(self.eval_expr(*p, depth + 1)?),
                    None => None,
                };
                let dst = self.temp_ty(vt)?;
                self.emit(
                    MirInstr::VariantPack {
                        dst,
                        variant_ty: vt,
                        disc: *disc,
                        payload: pl,
                    },
                    sp,
                )?;
                Ok(dst)
            }
            hir::ExprKind::VariantGuardTest { root, disc } if self.collections() => {
                let r = self.eval_expr(*root, depth + 1)?;
                let dst = self.temp_ty(ty)?;
                self.emit(
                    MirInstr::VariantGuard {
                        dst,
                        src: r,
                        disc: *disc,
                    },
                    sp,
                )?;
                Ok(dst)
            }
            hir::ExprKind::VariantProject { root, disc } if self.collections() => {
                let r = self.eval_expr(*root, depth + 1)?;
                let dst = self.temp_ty(ty)?;
                self.emit(
                    MirInstr::VariantProject {
                        dst,
                        root: r,
                        disc: *disc,
                    },
                    sp,
                )?;
                Ok(dst)
            }
            // PLAN-972（T-02）：collections/closures MIR profile 下的文本
            // 表达式（装配 aggregates 线 stdlib 文本算法）——与 owned 线
            // 同一 MIR 指令与 view 解析。
            hir::ExprKind::TextClone { operand } if self.collections() => {
                // clone of a view = the owned copy of its range; clone of an
                // owned Str re-buffers (770 AP-2 over both receivers).
                if let Some((list, index, path)) = self.list_projection_root(*operand)? {
                    if !path.is_empty() && self.hir_elem_owned(list)? {
                        let base = self.eval_expr(list, depth + 1)?;
                        let index = self.eval_expr(index, depth + 1)?;
                        let view_ty = self.out.intern_type(MirType::StrView);
                        let field = self.temp_ty(view_ty)?;
                        self.emit(
                            MirInstr::ListFieldView {
                                dst: field,
                                base,
                                index,
                                path: path.iter().map(|f| f.0 as u16).collect(),
                            },
                            sp,
                        )?;
                        let dst = self.temp_ty(ty)?;
                        self.emit(MirInstr::StrToOwned { dst, view: field }, sp)?;
                        self.emit(MirInstr::BorrowEnd { token: field }, sp)?;
                        return Ok(dst);
                    }
                }
                let v = self.eval_expr(*operand, depth + 1)?;
                let src_ty = self.slot_ty_all(v);
                let dst = self.temp_ty(ty)?;
                match self.out.types.get(src_ty as usize) {
                    Some(MirType::StrView) => {
                        self.emit(MirInstr::StrToOwned { dst, view: v }, sp)?;
                    }
                    _ => {
                        self.emit(MirInstr::Clone { dst, src: v }, sp)?;
                    }
                }
                Ok(dst)
            }
            hir::ExprKind::TextFromChar { operand } if self.collections() => {
                // PLAN-975 B1: char -> fresh owned 1-scalar Str (same MIR
                // instruction as the owned profile's lane).
                let v = self.eval_expr(*operand, depth + 1)?;
                let dst = self.temp_ty(ty)?;
                self.emit(MirInstr::StrFromChar { dst, ch: v }, sp)?;
                Ok(dst)
            }
            hir::ExprKind::TextLenBytes { operand } if self.collections() => {
                let views_start = self.pending_temp_views.len();
                let v = self.text_view_operand(operand, depth)?;
                let dst = self.temp_ty(ty)?;
                self.emit(MirInstr::StrLenBytes { dst, view: v }, sp)?;
                self.end_temp_views_since(views_start)?;
                Ok(dst)
            }
            hir::ExprKind::TextCharAt { operand, index } if self.collections() => {
                let views_start = self.pending_temp_views.len();
                let v = self.text_view_operand(operand, depth)?;
                let i = self.eval_expr(*index, depth + 1)?;
                let dst = self.temp_ty(ty)?;
                self.emit(
                    MirInstr::StrCharAt {
                        dst,
                        view: v,
                        index: i,
                    },
                    sp,
                )?;
                self.end_temp_views_since(views_start)?;
                Ok(dst)
            }
            hir::ExprKind::TextSlice {
                operand,
                start,
                end,
            } if self.collections() => {
                let views_start = self.pending_temp_views.len();
                let v = self.text_view_operand(operand, depth)?;
                let a = self.eval_expr(*start, depth + 1)?;
                let b = self.eval_expr(*end, depth + 1)?;
                let dst = self.temp_ty(ty)?;
                self.emit(
                    MirInstr::StrSlice {
                        dst,
                        view: v,
                        start: a,
                        end: b,
                    },
                    sp,
                )?;
                self.end_temp_views_since_except(views_start, &[dst])?;
                Ok(dst)
            }
            // TextLen over an owned-element projection: the fused view
            // sequence (contract C4) — remove → field view / element view →
            // strlen → insert back. Plain receivers keep the owned path.
            hir::ExprKind::TextLen { operand } if self.collections() => {
                let proj = self.list_projection_root(*operand)?;
                let Some((list_e, index_e, path)) = proj else {
                    // plain receiver (a local Str / literal): owned path
                    let views_start = self.pending_temp_views.len();
                    let v = self.text_view_operand(operand, depth)?;
                    let dst = self.temp_ty(ty)?;
                    self.emit(MirInstr::StrLen { dst, view: v }, sp)?;
                    self.end_temp_views_since(views_start)?;
                    return Ok(dst);
                };
                let (l, i) = (
                    self.eval_expr(list_e, depth + 1)?,
                    self.eval_expr(index_e, depth + 1)?,
                );
                let view_ty = self.out.intern_type(MirType::StrView);
                // 1. move the element OUT (single extraction)
                let evty = self.elem_vt_of(list_e)?;
                let e = self.temp_ty(evty)?;
                self.emit(
                    MirInstr::ListRemove {
                        dst: e,
                        root: l,
                        index: i,
                    },
                    sp,
                )?;
                // 2. reach the terminal Str: a whole Str element is already
                // a Str slot; a field rides the profile-4 FieldGet contract
                // (exact-type dst — the runtime handle-SHARES the field, no
                // deep copy, no ledger event; the temp share releases with
                // the frame while the buffer stays owned by the element).
                let str_slot = if path.is_empty() {
                    e
                } else {
                    let str_ty = self.out.intern_type(MirType::Str);
                    let tmp = self.temp_ty(str_ty)?;
                    let segs: Vec<u16> = path.iter().map(|f| f.0 as u16).collect();
                    self.emit(
                        MirInstr::FieldGet {
                            dst: tmp,
                            base: e,
                            path: segs,
                        },
                        sp,
                    )?;
                    tmp
                };
                // 3. view + read
                let v = self.temp_ty(view_ty)?;
                self.emit(
                    MirInstr::View {
                        dst: v,
                        src: str_slot,
                    },
                    sp,
                )?;
                let dst = self.temp_ty(ty)?;
                self.emit(MirInstr::StrLen { dst, view: v }, sp)?;
                // end the view BEFORE the restore — an insert of a value
                // under an active borrow is a mut-conflict in the lattice.
                self.emit(MirInstr::BorrowEnd { token: v }, sp)?;
                // 4. restore the element exactly (same buffers; len back)
                self.emit(
                    MirInstr::ListInsert {
                        root: l,
                        index: i,
                        value: e,
                    },
                    sp,
                )?;
                Ok(dst)
            }
            // FieldGet rooted at a ListGet over an OWNED list: the fused
            // LIST_FIELD_GET (scalar terminal — owned terminals only ride
            // TextLen, verify-guaranteed).
            hir::ExprKind::FieldGet { base, path }
                if self.collections()
                    && (!self.out.is_owned_profile() || self.collections_event()) =>
            {
                if let Some(root @ hir::ExprKind::ListGet { list, index }) =
                    list_get_root(self.body, *base)
                {
                    // PLAN-105 T-02：LIST_FIELD_GET 只承载**标量**字段拷贝
                    // （verify：owned 字段不得走本形）。文本字段走下方通用
                    // 元素视图路径（LIST_PLACE/PLACE_GET + FIELD_GET 共享句柄）。
                    if self.hir_elem_owned(list)? && self.out.type_shape(ty).is_some() {
                        let l = self.eval_expr(list, depth + 1)?;
                        let i = self.eval_expr(index, depth + 1)?;
                        let dst = self.temp_ty(ty)?;
                        let segs: Vec<u16> = path.iter().map(|f| f.0 as u16).collect();
                        self.emit(
                            MirInstr::ListFieldGet {
                                dst,
                                base: l,
                                index: i,
                                path: segs,
                            },
                            sp,
                        )?;
                        let _ = root;
                        return Ok(dst);
                    }
                    // PLAN-105 W105：owned 元素的**文本字段值读**（表达式位
                    // plain str → StrView，或 owned Str——w106 实证：向 owned
                    // Str 字段赋值的读被推断为 owned 位）走非破坏视图
                    // LIST_FIELD_VIEW（owned 位再 StrToOwned 拷贝）——
                    // place 不读 owned 元素（mir.list-type），LIST_REMOVE 会
                    // 改列表。终字段必须是 owned Str；列表不动、视图共享缓冲。
                    {
                        let view_ty = self.out.intern_type(MirType::StrView);
                        let str_ty = self.out.intern_type(MirType::Str);
                        if ty == view_ty || ty == str_ty {
                            let elem = self.elem_vt_of(list)?;
                            let segs: Vec<u16> = path.iter().map(|f| f.0 as u16).collect();
                            let mut cur = elem;
                            let mut steps_ok = true;
                            for seg in &segs {
                                match self.out.types.get(cur as usize).cloned() {
                                    Some(MirType::Record(r)) => {
                                        match r.fields.get(*seg as usize) {
                                            Some(f) => cur = f.ty,
                                            None => steps_ok = false,
                                        }
                                    }
                                    _ => steps_ok = false,
                                }
                                if !steps_ok {
                                    break;
                                }
                            }
                            if steps_ok
                                && matches!(self.out.types.get(cur as usize), Some(MirType::Str))
                            {
                                let l = self.eval_expr(list, depth + 1)?;
                                let i = self.eval_expr(index, depth + 1)?;
                                let view = self.temp_ty(view_ty)?;
                                self.emit(
                                    MirInstr::ListFieldView {
                                        dst: view,
                                        base: l,
                                        index: i,
                                        path: segs,
                                    },
                                    sp,
                                )?;
                                let _ = root;
                                if ty == view_ty {
                                    return Ok(view);
                                }
                                let dst = self.temp_ty(str_ty)?;
                                self.emit(MirInstr::StrToOwned { dst, view }, sp)?;
                                return Ok(dst);
                            }
                        }
                    }
                }
                let b = self.eval_expr(*base, depth + 1)?;
                let dst = self.temp_ty(ty)?;
                let segs: Vec<u16> = path.iter().map(|f| f.0 as u16).collect();
                self.emit(
                    MirInstr::FieldGet {
                        dst,
                        base: b,
                        path: segs,
                    },
                    sp,
                )?;
                Ok(dst)
            }
            hir::ExprKind::FieldGet { base, path } => {
                if !self.data && !self.owned {
                    return Err(AdapterError::uns(
                        "lower.expr",
                        "field reads are outside the av.core-i32/1 profile".to_string(),
                    ));
                }
                let b = self.eval_expr(*base, depth + 1)?;
                let dst = self.temp_ty(ty)?;
                let segs: Vec<u16> = path.iter().map(|f| f.0 as u16).collect();
                // PLAN-871 T-05 gap (782 HP01): hand-authored HIR reads an
                // OWNED field as its owned type after the whole record was
                // consumed by a `move` param (the combination domain's
                // canonical transfer form). The frozen owned rule is "a field
                // READ is a view", so an owned-typed read is realized as the
                // ownership TRANSFER (`FIELD_MOVE`) out of an owned record —
                // never as a second owner of the same buffer. From a borrow
                // VIEW the same read is a deep COPY (Str: view + StrToOwned).
                if self.owned && ace_av_core::ownership::type_is_owned(self.out, ty) {
                    let base_ty = self.slot_ty_all(b);
                    match self.out.types.get(base_ty as usize).cloned() {
                        Some(MirType::RecordView(r)) => {
                            let mut fields = r.fields.clone();
                            let mut fty = None;
                            for (n, seg) in segs.iter().enumerate() {
                                let Some(f) = fields.get(*seg as usize) else {
                                    return Err(AdapterError::inv(
                                        "lower.field-path",
                                        format!("field path {:?} does not resolve", segs),
                                    ));
                                };
                                fty = Some(f.ty);
                                if n + 1 < segs.len() {
                                    match self.out.types.get(f.ty as usize).cloned() {
                                        Some(MirType::Record(next)) => fields = next.fields,
                                        _ => {
                                            return Err(AdapterError::uns(
                                                "lower.field-path",
                                                "nested path through a non-record field"
                                                    .to_string(),
                                            ))
                                        }
                                    }
                                }
                            }
                            let Some(fty) = fty else {
                                return Err(AdapterError::inv(
                                    "lower.field-path",
                                    "empty path".to_string(),
                                ));
                            };
                            if matches!(self.out.types.get(fty as usize), Some(MirType::Str)) {
                                let str_view_t = self.out.intern_type(MirType::StrView);
                                let view = self.temp_ty(str_view_t)?;
                                self.emit(
                                    MirInstr::FieldGet {
                                        dst: view,
                                        base: b,
                                        path: segs,
                                    },
                                    sp,
                                )?;
                                self.emit(MirInstr::StrToOwned { dst, view }, sp)?;
                                return Ok(dst);
                            }
                            return Err(AdapterError::uns(
                                "lower.field-get-owned-from-view",
                                "owned field read from a borrow view is only defined for Str"
                                    .to_string(),
                            ));
                        }
                        _ => {
                            self.emit(
                                MirInstr::FieldMove {
                                    dst,
                                    root: b,
                                    path: segs,
                                },
                                sp,
                            )?;
                            return Ok(dst);
                        }
                    }
                }
                self.emit(
                    MirInstr::FieldGet {
                        dst,
                        base: b,
                        path: segs,
                    },
                    sp,
                )?;
                Ok(dst)
            }
            // By-value record parameters/returns ride a BorrowView WRAPPER
            // in the HIR (774 ABI-D `*const` shape). In the pure-value data
            // profile this node is a transparent passthrough — evaluate the
            // base and hand the value on (records are Copy; no borrow
            // semantics exist here). Mut borrows stay outside the profile.
            hir::ExprKind::BorrowView { base } => {
                if !self.data {
                    return Err(AdapterError::uns(
                        "lower.borrow",
                        "borrow expressions are outside the av.core-i32/1 profile".to_string(),
                    ));
                }
                self.eval_expr(*base, depth + 1)
            }
            hir::ExprKind::BorrowMut { .. } => {
                return Err(AdapterError::uns(
                    "lower.borrow",
                    "mut borrows are outside the av.data/1 profile".to_string(),
                ));
            }
            // -- PLAN-964 object/nil/FStr surface (av.dynamic/1 expansion) --
            // The nil literal is a zero-width value: materialize the Nil
            // const into a Nil-typed temp.
            hir::ExprKind::DynCast { operand, test_nil }
                if self.collections() || self.json_values() =>
            {
                let src = self.eval_expr(*operand, depth + 1)?;
                let dst = self.temp_ty(ty)?;
                let instr = if *test_nil {
                    let ty = self.out.intern_type(MirType::Nil);
                    MirInstr::DynIs { dst, src, ty }
                } else {
                    match self.out.types.get(ty as usize) {
                        Some(MirType::Dyn) => MirInstr::DynPack { dst, src },
                        _ => MirInstr::DynTake { dst, src, ty },
                    }
                };
                self.emit(instr, sp)?;
                Ok(dst)
            }
            hir::ExprKind::NilLit if self.collections() || self.json_values() => {
                let dst = self.temp_ty(ty)?;
                let c = self.out.intern_const(MirConst::Nil);
                self.emit(MirInstr::Const { dst, value: c }, sp)?;
                Ok(dst)
            }
            hir::ExprKind::ObjectCtor {
                eval_args, keys, ..
            } if self.collections() || self.json_values() => {
                // Static keys become owned Str slots (the StrLit path);
                // values evaluate in source order; the fresh cell lands in
                // an Object-typed temp.
                let mut key_slots = Vec::with_capacity(keys.len());
                for key in keys {
                    let (ty, value) = match key {
                        hir::ObjectKey::Text(text) => {
                            (MirType::Str, MirConst::Str(text.as_bytes().into()))
                        }
                        hir::ObjectKey::Int(value) => (MirType::I32, MirConst::I32(*value)),
                        hir::ObjectKey::Bool(value) => (MirType::Bool, MirConst::Bool(*value)),
                    };
                    let ty = self.out.intern_type(ty);
                    let dst = self.temp_ty(ty)?;
                    let value = self.out.intern_const(value);
                    self.emit(MirInstr::Const { dst, value }, sp)?;
                    key_slots.push(dst);
                }
                let mut vals = Vec::with_capacity(eval_args.len());
                for a in eval_args {
                    vals.push(self.eval_expr(*a, depth + 1)?);
                }
                let dst = self.temp_ty(ty)?;
                self.emit(
                    MirInstr::ObjectNew {
                        dst,
                        keys: key_slots,
                        vals,
                    },
                    sp,
                )?;
                Ok(dst)
            }
            hir::ExprKind::ObjectGet { base, key }
                if self.collections() || self.json_values() =>
            {
                let b = self.eval_expr(*base, depth + 1)?;
                let k = self.eval_expr(*key, depth + 1)?;
                // The expression's HIR type IS the object's elem (resolve
                // pins it); the MIR ObjectGet mirrors it as `elem`.
                let dst = self.temp_ty(ty)?;
                self.emit(
                    MirInstr::ObjectGet {
                        dst,
                        obj: b,
                        key: k,
                        elem: ty,
                    },
                    sp,
                )?;
                Ok(dst)
            }
            hir::ExprKind::ObjectSet { base, key, value }
                if self.collections() || self.json_values() =>
            {
                let b = self.eval_expr(*base, depth + 1)?;
                let k = self.eval_expr(*key, depth + 1)?;
                let v = self.eval_expr(*value, depth + 1)?;
                self.emit(
                    MirInstr::ObjectSet {
                        obj: b,
                        key: k,
                        value: v,
                    },
                    sp,
                )?;
                // Unit-typed effect statement (like ListPush): no slot.
                Ok(NO_SLOT)
            }
            hir::ExprKind::TextDisplay { operand } if self.collections() || self.age_text_display => {
                let s = self.eval_expr(*operand, depth + 1)?;
                let dst = self.temp_ty(ty)?;
                self.display_value(dst, s, sp)?;
                Ok(dst)
            }
            other => Err(AdapterError::uns(
                "lower.expr",
                format!(
                    "expression kind `{}` is outside the av profile",
                    expr_kind_name(other)
                ),
            )),
        }
    }
}

fn map_binop(op: hir::BinOp) -> Result<BinOp, AdapterError> {
    Ok(match op {
        hir::BinOp::AddI32 => BinOp::AddI32,
        hir::BinOp::SubI32 => BinOp::SubI32,
        hir::BinOp::MulI32 => BinOp::MulI32,
        hir::BinOp::DivI32 => BinOp::DivI32,
        hir::BinOp::RemI32 => BinOp::RemI32,
        hir::BinOp::LtI32 => BinOp::LtI32,
        hir::BinOp::LeI32 => BinOp::LeI32,
        hir::BinOp::GtI32 => BinOp::GtI32,
        hir::BinOp::GeI32 => BinOp::GeI32,
        hir::BinOp::Eq => BinOp::EqI32,
        hir::BinOp::Ne => BinOp::NeI32,
        // PLAN-961: the typed numeric surface maps 1:1 (op vocabulary and
        // type axis are shared).
        hir::BinOp::Num { op, ty } => BinOp::Num {
            op: mir_num_op(op),
            ty: mir_num_ty(ty)?,
        },
    })
}

/// PLAN-961: HIR NumOpKind → MIR NumOp (same vocabulary, distinct types).
fn mir_num_op(op: hir::NumOpKind) -> NumOp {
    match op {
        hir::NumOpKind::Add => NumOp::Add,
        hir::NumOpKind::Sub => NumOp::Sub,
        hir::NumOpKind::Mul => NumOp::Mul,
        hir::NumOpKind::Div => NumOp::Div,
        hir::NumOpKind::Rem => NumOp::Rem,
        hir::NumOpKind::And => NumOp::And,
        hir::NumOpKind::Or => NumOp::Or,
        hir::NumOpKind::Xor => NumOp::Xor,
        hir::NumOpKind::Shl => NumOp::Shl,
        hir::NumOpKind::Shr => NumOp::Shr,
        hir::NumOpKind::Lt => NumOp::Lt,
        hir::NumOpKind::Le => NumOp::Le,
        hir::NumOpKind::Gt => NumOp::Gt,
        hir::NumOpKind::Ge => NumOp::Ge,
        hir::NumOpKind::Eq => NumOp::Eq,
        hir::NumOpKind::Ne => NumOp::Ne,
    }
}

/// PLAN-961: HIR BuiltinType → MIR NumTy (numeric builtins only).
fn mir_num_ty(ty: hir::BuiltinType) -> Result<NumTy, AdapterError> {
    Ok(match ty {
        hir::BuiltinType::I8 => NumTy::I8,
        hir::BuiltinType::I32 => NumTy::I32,
        hir::BuiltinType::U8 => NumTy::U8,
        hir::BuiltinType::U32 => NumTy::U32,
        hir::BuiltinType::I64 => NumTy::I64,
        hir::BuiltinType::U64 => NumTy::U64,
        hir::BuiltinType::F32 => NumTy::F32,
        hir::BuiltinType::F64 => NumTy::F64,
        other => {
            return Err(AdapterError::uns(
                "lowering.num-type",
                format!("builtin {other:?} is not a numeric type"),
            ))
        }
    })
}

fn expr_kind_name(k: &hir::ExprKind) -> &'static str {
    use hir::ExprKind::*;
    match k {
        ReadLocal { .. } => "read-local",
        Constant { .. } => "constant",
        // PLAN-961: the numeric const and cast exprs.
        NumericConst { .. } => "numeric-const",
        Cast { .. } => "cast",
        // PLAN-862: the unit value.
        Unit => "unit",
        // PLAN-939 S06: the named callback target.
        CallbackRef { .. } => "callback-ref",
        Binary { .. } => "binary",
        Unary { .. } => "unary",
        Logical { .. } => "logical",
        Call { .. } => "call",
        CallClosure { .. } => "call-closure",
        CreateClosure { .. } => "create-closure",
        StrLit { .. } => "str-lit",
        CharLit { .. } => "char-lit",
        TextLen { .. } => "text-len",
        TextLenBytes { .. } => "text-len-bytes",
        TextCharAt { .. } => "text-char-at",
        TextSlice { .. } => "text-slice",
        TextConcat { .. } => "text-concat",
        TextClone { .. } => "text-clone",
        OwnedClone { .. } => "owned-clone",
        ClosureClone { .. } => "closure-clone",
        TextToOwned { .. } => "text-to-owned",
        TextFromChar { .. } => "text-from-char",
        TextToBorrowed { .. } => "text-to-borrowed",
        CharToCodepoint { .. } => "char-to-codepoint",
        CharFromCodepoint { .. } => "char-from-codepoint",
        RecordCtor { .. } => "record-ctor",
        FieldGet { .. } => "field-get",
        BorrowView { .. } => "borrow-view",
        BorrowMut { .. } => "borrow-mut",
        RecordClone { .. } => "record-clone",
        Move { .. } => "move",
        // PLAN-864 collections surface
        ListNew { .. } => "list-new",
        ArrayNew { .. } => "array-new",
        ListLen { .. } => "list-len",
        ListPush { .. } => "list-push",
        ListInsert { .. } => "list-insert",
        ListGet { .. } => "list-get",
        ListSet { .. } => "list-set",
        ListRemove { .. } => "list-remove",
        ListClear { .. } => "list-clear",
        ListSameRef { .. } => "list-same-ref",
        VariantCtor { .. } => "variant-ctor",
        VariantGuardTest { .. } => "variant-guard-test",
        VariantProject { .. } => "variant-project",
        // PLAN-964 object/nil/FStr surface
        NilLit => "nil-lit",
        ObjectCtor { .. } => "object-ctor",
        ObjectGet { .. } => "object-get",
        ObjectSet { .. } => "object-set",
        DynCast { .. } => "dyn-cast",
        TextDisplay { .. } => "text-display",
    }
}

#[allow(clippy::too_many_arguments)]
fn lower_function(
    hir_module: &hir::Module,
    out: &mut MirModule,
    def_index: u32,
    body_id: hir::BodyId,
    sig: TypeIdx,
    source_snapshot: u64,
    def_map: &BTreeMap<u32, CalleeRef>,
    name: String,
    data: bool,
    owned: bool,
    mode_overrides: &BTreeMap<String, Vec<hir::ParamMode>>,
) -> Result<MirFunction, AdapterError> {
    lower_function_with(
        hir_module,
        out,
        def_index,
        body_id,
        sig,
        source_snapshot,
        def_map,
        name,
        data,
        owned,
        mode_overrides,
        &ModuleScanFacts,
    )
}

fn lower_function_with(
    hir_module: &hir::Module,
    out: &mut MirModule,
    def_index: u32,
    body_id: hir::BodyId,
    sig: TypeIdx,
    source_snapshot: u64,
    def_map: &BTreeMap<u32, CalleeRef>,
    name: String,
    data: bool,
    owned: bool,
    mode_overrides: &BTreeMap<String, Vec<hir::ParamMode>>,
    closure_facts: &dyn ClosureFacts,
) -> Result<MirFunction, AdapterError> {
    lower_function_with_emission(
        hir_module,
        out,
        def_index,
        body_id,
        sig,
        source_snapshot,
        def_map,
        name,
        data,
        owned,
        mode_overrides,
        closure_facts,
        None,
        false,
        false,
    )
}

fn lower_function_with_emission(
    hir_module: &hir::Module,
    out: &mut MirModule,
    def_index: u32,
    body_id: hir::BodyId,
    sig: TypeIdx,
    source_snapshot: u64,
    def_map: &BTreeMap<u32, CalleeRef>,
    name: String,
    data: bool,
    owned: bool,
    mode_overrides: &BTreeMap<String, Vec<hir::ParamMode>>,
    closure_facts: &dyn ClosureFacts,
    mut emission_reserve: Option<&mut dyn FnMut(usize) -> Result<(), String>>,
    ordinary_auto: bool,
    age_text_display: bool,
) -> Result<MirFunction, AdapterError> {
    let body = hir_module.bodies.get(body_id.0 as usize).ok_or_else(|| {
        AdapterError::inv("lower.body-ref", format!("body {} out of range", body_id.0))
    })?;

    let t_i32 = out.intern_type(MirType::I32);
    let t_bool = out.intern_type(MirType::Bool);

    // PLAN-909: the body's cell-represented locals. (a) Every Shared
    // capture source in THIS body is a shared cell — the creator, sibling
    // closures and the closures' bodies all alias one buffer. (b) When
    // this body IS a closure body, its capture fields are cells when the
    // (site-unique) creating site captured them Shared, or Move over a
    // scalar the body WRITES (the K06 private env cell). PLAN-912: (b) is
    // read from the fact provider, never derived by scanning other bodies.
    let mut cell_locals: BTreeSet<usize> = BTreeSet::new();
    for e in &body.exprs {
        if let hir::ExprKind::CreateClosure { captures, .. } = &e.kind {
            for capture in captures {
                if capture.mode == hir::CaptureMode::Shared {
                    cell_locals.insert(capture.local.0 as usize);
                }
            }
        }
    }
    let own_env = closure_facts.env_of(hir_module, def_index)?;
    if let Some(fields) = &own_env {
        let mut capture_locals: Vec<(usize, &hir::LocalDef)> = body
            .locals
            .iter()
            .enumerate()
            .filter(|(_, l)| l.role == hir::LocalRole::Capture)
            .collect();
        capture_locals.sort_by_key(|(_, l)| l.index);
        if capture_locals.len() != fields.len() {
            return Err(AdapterError::inv(
                "lower.closure-env-arity",
                format!(
                    "closure body `{name}` declares {} captures but its environment fact has {}",
                    capture_locals.len(),
                    fields.len()
                ),
            ));
        }
        for (field, (li, _)) in capture_locals.iter().enumerate() {
            if fields[field].cell {
                cell_locals.insert(*li);
            }
        }
    }

    // Base slots: params lead in signature order (HIR verify guarantees the
    // param locals lead the local table in order), then the other locals.
    let mut emission_bytes = 0;
    let mut slots: Vec<MirSlot> = emission_vec(
        body.locals.len(),
        &mut emission_bytes,
        &mut emission_reserve,
    )?;
    let mut slot_of_local = emission_vec(
        body.locals.len(),
        &mut emission_bytes,
        &mut emission_reserve,
    )?;
    slot_of_local.resize(body.locals.len(), 0u32);
    let mut ty_memo = BTreeMap::new();
    let mut ty_visiting = std::collections::BTreeSet::new();
    for (li, l) in body.locals.iter().enumerate() {
        let mut ty = if out.is_collections_profile() || out.is_closures_profile() {
            collections_type_idx_of(&l.ty, hir_module, out, &mut ty_memo, &mut ty_visiting)?
        } else if owned {
            owned_type_idx_of(&l.ty, hir_module, out, &mut ty_memo, &mut ty_visiting)?
        } else {
            type_idx_of_use(&l.ty, hir_module, out, data, &mut ty_memo, &mut ty_visiting)?
        };
        if cell_locals.contains(&li) {
            // The HIR type stays scalar; the CELL is a one-element List
            // handle — the shared/private mutable state every reader and
            // writer of this local goes through.
            ty = out.intern_type(MirType::List(ace_av_core::mir::ListTypeRef { elem: ty }));
        }
        if owned && l.role == hir::LocalRole::Param && l.param_mode == hir::ParamMode::View {
            // R1-F08: a plain record param is a READ-ONLY borrow — the
            // slot type mirrors the signature's RecordView.
            if let Some(MirType::Record(r)) = out.types.get(ty as usize).cloned() {
                ty = out.intern_type(MirType::RecordView(r));
            }
        }
        let idx = slots.len() as SlotId;
        if let Some(reserve) = emission_reserve.as_mut() {
            emission_bytes = emission_bytes
                .checked_add(l.name.len())
                .ok_or_else(|| AdapterError::resource("slot name capacity overflow".into()))?;
            reserve(emission_bytes).map_err(AdapterError::resource)?;
        }
        slots.push(MirSlot {
            kind: if l.role == hir::LocalRole::Param {
                SlotKind::Param
            } else {
                SlotKind::Local
            },
            ty,
            name: Some(l.name.clone()),
        });
        slot_of_local[li] = idx;
    }
    let base_slots = slots.len() as u32;
    let mut slot_ty_cache = emission_vec(slots.len(), &mut emission_bytes, &mut emission_reserve)?;
    slot_ty_cache.extend(slots.iter().map(|s| s.ty));
    let mut loop_targets =
        emission_vec(body.loops.len(), &mut emission_bytes, &mut emission_reserve)?;
    loop_targets.resize(body.loops.len(), (0, None));

    // R2-F08': mut record params — plain OWNED record slots (move-in);
    // their final values wrap into the t_MutRet result at Return.
    // PLAN-881 V-09: the data profile runs the same wrap (by-value
    // copies) — its sig builder wraps too.
    let mut mut_param_slots: Vec<SlotId> = Vec::new();
    let mut mut_wrap_ty: Option<TypeIdx> = None;
    if owned || data {
        let mut has_mut = false;
        for (li, l) in body.locals.iter().enumerate() {
            if l.role != hir::LocalRole::Param || l.param_mode != hir::ParamMode::MutBorrow {
                continue;
            }
            let ty = slot_ty_cache[li];
            if matches!(out.types.get(ty as usize), Some(MirType::Record(_))) {
                has_mut = true;
                mut_param_slots.push(slot_of_local[li]);
            }
        }
        if has_mut {
            // The wrapper's field types: (src result, mut param records).
            let sig_ty = out.types.get(sig as usize).cloned();
            if let Some(MirType::Fn(f)) = sig_ty {
                // The result of the MIR sig IS the wrapper (built by
                // owned_fn_sig_for_def): f0 = src result, wb* = params.
                mut_wrap_ty = Some(f.result);
            }
        }
    }
    let mut lower = FnLower {
        hir_module,
        body,
        def_map,
        out,
        slot_of_local,
        slot_ty_cache,
        base_slots,
        extra_slots: vec![],
        t_i32,
        t_bool,
        data,
        owned,
        age_text_display,
        ty_memo,
        ty_visiting,
        gfx_credits: 0,
        blocks: vec![],
        cur: 0,
        terminated: false,
        loop_targets,
        unwind: None,
        scoped_views: Vec::new(),
        func_index: def_index,
        flat: 0,
        mut_wrap_ty,
        mut_param_slots,
        mut_borrow_temps: vec![],
        sig_mode_overrides: mode_overrides.clone(),
        pending_temp_views: Vec::new(),
        spans: vec![],
        block_span_pcs: ordinary_auto.then(Vec::new),
        root_wired: false,
        pending_joins: vec![],
        cell_locals,
        closure_facts,
        emission_reserve,
        emission_bytes,
    };
    let entry_b = lower.new_block()?;
    debug_assert_eq!(entry_b, 0);

    // A HIR function referenced by CREATE_CLOSURE is a closure body. The
    // capture local indices are its declared environment layout; ENV_GET
    // initializes those locals at entry in the same order. PLAN-912: the
    // "is a closure body" fact is the provider's (`own_env`), not a scan.
    let closure_body = own_env.is_some();
    let mut env = None;
    if closure_body {
        let mut captures: Vec<_> = body
            .locals
            .iter()
            .enumerate()
            .filter(|(_, local)| local.role == hir::LocalRole::Capture)
            .collect();
        captures.sort_by_key(|(_, local)| local.index);
        let mut layout = Vec::with_capacity(captures.len());
        for (field, (local_index, _)) in captures.iter().enumerate() {
            let ty = lower.slot_ty_cache[*local_index];
            let field = u16::try_from(field).map_err(|_| {
                AdapterError::inv(
                    "lower.closure-env-arity",
                    "closure environment exceeds the 823 field limit".to_string(),
                )
            })?;
            let dst = lower.slot_of_local[*local_index];
            lower.emit(MirInstr::EnvGet { dst, field }, None)?;
            layout.push(ty);
        }
        env = Some(layout);
    }

    let mut stack: Vec<Task> =
        emission_vec(1, &mut lower.emission_bytes, &mut lower.emission_reserve)?;
    lower.push_task(
        &mut stack,
        Task {
            hir_block: body.entry,
            unwind: None,
            scoped_views: Vec::new(),
            stmt_idx: 0,
            mir_block: Start::Block(0),
            exit: None,
        },
    )?;
    while let Some(mut task) = stack.pop() {
        // F798-R7-05: an after-if continuation whose join was never
        // allocated (both arms terminated) and that has no remaining
        // statements is dead bookkeeping — skipping it leaves no
        // unreachable unwired block.
        let start_block = match task.mir_block {
            Start::Block(b) => b,
            Start::LoopExit(idx) => match lower.loop_targets[idx].1 {
                Some(b) => b,
                None => continue,
            },
            Start::JoinOnDemand(slot) => {
                let has_stmts = body
                    .blocks
                    .get(task.hir_block.0 as usize)
                    .map(|b| task.stmt_idx < b.stmts.len())
                    .unwrap_or(false);
                if lower.pending_joins[slot].is_none() && !has_stmts {
                    continue;
                }
                lower.join_block(slot)?
            }
        };
        lower.cur = start_block;
        lower.unwind = task.unwind;
        lower.scoped_views = task.scoped_views;
        lower.terminated = false;
        loop {
            let block = body.blocks.get(task.hir_block.0 as usize).ok_or_else(|| {
                AdapterError::inv(
                    "lower.block-ref",
                    format!("block {} out of range", task.hir_block.0),
                )
            })?;
            if task.stmt_idx >= block.stmts.len() {
                break;
            }
            let stmt = &block.stmts[task.stmt_idx];
            task.stmt_idx += 1;
            match stmt {
                hir::Stmt::Let { local, value } => {
                    // PLAN-864: a variant-typed binding whose initializer is
                    // a constructor commits through VARIANT_SWITCH (the
                    // 822 slot-write transaction), never a raw Move.
                    if lower.collections() {
                        if let hir::ExprKind::VariantCtor { disc, payload, .. } =
                            &lower.body.exprs[value.0 as usize].kind
                        {
                            let dst = lower.slot_of_local[local.0 as usize];
                            let pl = match payload {
                                Some(p) => Some(lower.eval_expr(*p, 0)?),
                                None => None,
                            };
                            let disc = *disc;
                            lower.end_stmt_temp_views()?;
                            lower.emit(
                                MirInstr::VariantSwitch {
                                    root: dst,
                                    disc,
                                    payload: pl,
                                },
                                lower.span(*value),
                            )?;
                            continue;
                        }
                    }
                    let v = lower.eval_expr(*value, 0)?;
                    let dst = lower.slot_of_local[local.0 as usize];
                    let sp = lower.span(*value);
                    if matches!(
                        lower
                            .out
                            .types
                            .get(lower.slot_ty_cache[dst as usize] as usize),
                        Some(MirType::StrView)
                    ) {
                        // Copy the rooted view before ending its temporary token.
                        lower.emit(MirInstr::Copy { dst, src: v }, sp)?;
                        lower.end_stmt_temp_views()?;
                        if lower.unwind.is_some() {
                            lower.scoped_views.push(dst);
                        }
                        continue;
                    }
                    lower.end_stmt_temp_views()?;
                    if lower.cell_locals.contains(&(local.0 as usize)) {
                        // PLAN-909: the initializer evaluates EXACTLY ONCE,
                        // then the cell is created and charged before any
                        // closure that shares it — a reader created first
                        // still observes later writes (§5.1 static cell
                        // grouping; the write lambda may sit in an untaken
                        // branch).
                        let list_ty = lower.slot_ty_cache[dst as usize];
                        lower.emit(
                            MirInstr::ListNew {
                                dst,
                                list_ty,
                                cap: 1,
                            },
                            sp,
                        )?;
                        lower.emit(
                            MirInstr::ListPush {
                                root: dst,
                                value: v,
                            },
                            sp,
                        )?;
                        continue;
                    }
                    let slot_ty = lower
                        .out
                        .types
                        .get(lower.slot_ty_cache[dst as usize] as usize)
                        .cloned();
                    let is_closure = matches!(slot_ty, Some(MirType::Closure(_)));
                    // PLAN-1097（011 真语料）：`var c str = input.slice(..)` — the
                    // Auto profile types `str` as OWNED text while a slice read
                    // yields a StrView. The binding must materialize the view
                    // (StrToOwned), never MOVE it (`mir.move-type`).
                    let view_into_owned_str = matches!(slot_ty, Some(MirType::Str))
                        && matches!(
                            lower.out.types.get(lower.slot_ty_all(v) as usize),
                            Some(MirType::StrView)
                        );
                    let view_into_owned_record = matches!(
                        (&slot_ty, lower.out.types.get(lower.slot_ty_all(v) as usize)),
                        (Some(MirType::Record(want)), Some(MirType::RecordView(got)))
                            if want == got
                    );
                    // PLAN-1097 T-03b（028/031 真语料）：a whole-local read of
                    // owned text is a VALUE copy (`let label = if c { "x" }
                    // else { group }` keeps `group` readable below). Only a
                    // named local's slot copies — temps and explicit `.move`
                    // keep the transfer.
                    let text_local_copy = lower.owned
                        && slot_ty == Some(MirType::Str)
                        && lower.slot_of_local.iter().any(|&s| s == v);
                    if text_local_copy || view_into_owned_record {
                        lower.emit(MirInstr::Clone { dst, src: v }, sp)?;
                    } else if view_into_owned_str {
                        lower.emit(MirInstr::StrToOwned { dst, view: v }, sp)?;
                    } else if is_closure {
                        lower.emit(MirInstr::Move { dst, src: v }, sp)?;
                    } else if lower.owned {
                        // The binding's slot type decides: owned kinds
                        // transfer (MOVE — the temp dies), copyables copy.
                        let is_owned = slot_ty
                            .as_ref()
                            .map(|t| {
                                matches!(t, MirType::Closure(_))
                                    || ace_av_core::ownership::type_is_owned_type_of(lower.out, t)
                            })
                            .unwrap_or(false);
                        if is_owned {
                            lower.emit(MirInstr::Move { dst, src: v }, sp)?;
                        } else {
                            lower.emit(MirInstr::Copy { dst, src: v }, sp)?;
                        }
                    } else {
                        lower.emit(MirInstr::Copy { dst, src: v }, sp)?;
                    }
                }
                hir::Stmt::Assign { place, value } => {
                    let p = body.places.get(place.0 as usize).ok_or_else(|| {
                        AdapterError::inv(
                            "lower.place-ref",
                            format!("place {} out of range", place.0),
                        )
                    })?;
                    match &p.kind {
                        hir::PlaceKind::Local => {
                            let dst = lower.slot_of_local[p.local.0 as usize];
                            if lower.cell_locals.contains(&(p.local.0 as usize)) {
                                // PLAN-909: the write lands in the SHARED
                                // buffer (in-place replace, generation
                                // bump) — creator, siblings and nested
                                // closures observe it through their own
                                // handle of the same cell.
                                let v = lower.eval_expr(*value, 0)?;
                                lower.end_stmt_temp_views()?;
                                let sp = lower.span(*value);
                                let index = lower.cell_index_slot(lower.t_i32)?;
                                lower.emit(
                                    MirInstr::ListSet {
                                        root: dst,
                                        index,
                                        value: v,
                                    },
                                    sp,
                                )?;
                                continue;
                            }
                            // PLAN-864: `r = Ok(42)` — variant slot writes
                            // ride VARIANT_SWITCH (old live arm drops once,
                            // guard facts die with the switch).
                            if lower.collections() {
                                if let hir::ExprKind::VariantCtor { disc, payload, .. } =
                                    &lower.body.exprs[value.0 as usize].kind
                                {
                                    let pl = match payload {
                                        Some(pp) => Some(lower.eval_expr(*pp, 0)?),
                                        None => None,
                                    };
                                    let disc = *disc;
                                    lower.end_stmt_temp_views()?;
                                    lower.emit(
                                        MirInstr::VariantSwitch {
                                            root: dst,
                                            disc,
                                            payload: pl,
                                        },
                                        lower.span(*value),
                                    )?;
                                    continue;
                                }
                            }
                            let v = lower.eval_expr(*value, 0)?;
                            let sp = lower.span(*value);
                            if matches!(
                                lower
                                    .out
                                    .types
                                    .get(lower.slot_ty_cache[dst as usize] as usize),
                                Some(MirType::StrView)
                            ) {
                                // PLAN-1164 (T-03): copy the rooted view before ending
                                // its temporary token (mirroring Stmt::Let).
                                lower.emit(MirInstr::Copy { dst, src: v }, sp)?;
                                lower.end_stmt_temp_views()?;
                                continue;
                            }
                            lower.end_stmt_temp_views()?;
                            if lower.owned {
                                let slot_ty = lower
                                    .out
                                    .types
                                    .get(lower.slot_ty_cache[dst as usize] as usize)
                                    .cloned();
                                let view_into_owned_str =
                                    matches!(slot_ty, Some(MirType::Str))
                                        && matches!(
                                            lower.out.types.get(lower.slot_ty_all(v) as usize),
                                            Some(MirType::StrView)
                                        );
                                let view_into_owned_record = matches!(
                                    (&slot_ty, lower.out.types.get(lower.slot_ty_all(v) as usize)),
                                    (Some(MirType::Record(want)), Some(MirType::RecordView(got)))
                                        if want == got
                                );
                                let is_owned = slot_ty
                                    .as_ref()
                                    .map(|t| {
                                        ace_av_core::ownership::type_is_owned_type_of(lower.out, t)
                                    })
                                    .unwrap_or(false);
                                // PLAN-1097 T-03b: the same owned-text value copy
                                // as the binding arm above (`s = t` keeps `t`).
                                let text_local_copy = slot_ty == Some(MirType::Str)
                                    && lower.slot_of_local.iter().any(|&s| s == v);
                                if text_local_copy || view_into_owned_record {
                                    lower.emit(MirInstr::Clone { dst, src: v }, sp)?;
                                } else if view_into_owned_str {
                                    lower.emit(MirInstr::StrToOwned { dst, view: v }, sp)?;
                                } else if is_owned {
                                    lower.emit(MirInstr::Move { dst, src: v }, sp)?;
                                } else {
                                    lower.emit(MirInstr::Copy { dst, src: v }, sp)?;
                                }
                            } else {
                                lower.emit(MirInstr::Copy { dst, src: v }, sp)?;
                            }
                        }
                        hir::PlaceKind::FieldPath(path) => {
                            if !lower.data && !lower.owned {
                                return Err(AdapterError::uns(
                                    "lower.place-kind",
                                    "field-path assignment is record-domain, outside the av profile"
                                        .to_string(),
                                ));
                            }
                            // RHS FIRST (materialized in its own slot — the
                            // overlap invariant), then the structural write
                            // through the root local (contract-decision §4).
                            let mut v = lower.eval_expr(*value, 0)?;
                            lower.end_stmt_temp_views()?;
                            let root = lower.slot_of_local[p.local.0 as usize];
                            let segs: Vec<u16> = path.iter().map(|f| f.0 as u16).collect();
                            let sp = lower.span(*value);
                            if let Some((final_ty, _)) =
                                lower.out.resolve_field_path(lower.slot_ty_all(root), &segs)
                            {
                                let matching_record_view = match (
                                    lower.out.types.get(final_ty as usize),
                                    lower.out.types.get(lower.slot_ty_all(v) as usize),
                                ) {
                                    (
                                        Some(MirType::Record(want)),
                                        Some(MirType::RecordView(got)),
                                    ) => want == got,
                                    _ => false,
                                };
                                if matching_record_view {
                                    let owned = lower.temp_ty(final_ty)?;
                                    lower.emit(MirInstr::Clone { dst: owned, src: v }, sp)?;
                                    v = owned;
                                }
                            }
                            lower.emit(
                                MirInstr::FieldSet {
                                    root,
                                    path: segs,
                                    value: v,
                                },
                                sp,
                            )?;
                        }
                    }
                }
                hir::Stmt::Return { value } => {
                    let mut v = lower.eval_expr(*value, 0)?;
                    let view_ty = (v != NO_SLOT)
                        .then(|| lower.slot_ty_all(v))
                        .filter(|ty| matches!(lower.out.types.get(*ty as usize), Some(MirType::StrView)));
                    if let Some(ty) = view_ty {
                        // Even a local read has its own source position at
                        // the return boundary, where borrow escape is checked.
                        let result = lower.temp_ty(ty)?;
                        lower.emit(
                            MirInstr::Copy {
                                dst: result,
                                src: v,
                            },
                            lower.span(*value),
                        )?;
                        v = result;
                    }
                    let ret_record_view = (v != NO_SLOT)
                        .then(|| lower.out.types.get(lower.slot_ty_all(v) as usize).cloned())
                        .flatten()
                        .and_then(|ty| match ty {
                            MirType::RecordView(r) => Some(r),
                            _ => None,
                        });
                    if let Some(r) = ret_record_view {
                        let owned_ty = lower.out.intern_type(MirType::Record(r));
                        let owned = lower.temp_ty(owned_ty)?;
                        lower.emit(
                            MirInstr::Clone { dst: owned, src: v },
                            lower.span(*value),
                        )?;
                        v = owned;
                    }
                    lower.end_stmt_temp_views()?;
                    // R2-F08': a mut-record-param function returns the
                    // (source result, final mut params) wrapper — the
                    // caller unwraps and writes the params back.
                    let v = if let Some(wrap_ty) = lower.mut_wrap_ty {
                        let mut operands = Vec::new();
                        if !matches!(
                            lower.out.types.get(lower.slot_ty_all(v) as usize),
                            Some(MirType::Unit)
                        ) {
                            operands.push(v);
                        }
                        operands.extend_from_slice(&lower.mut_param_slots);
                        let w = lower.temp_ty(wrap_ty)?;
                        lower.emit(
                            MirInstr::Aggregate {
                                dst: w,
                                record_ty: wrap_ty,
                                operands,
                            },
                            None,
                        )?;
                        w
                    } else {
                        v
                    };
                    lower.set_term(Terminator::Return { value: v });
                    break; // HIR verify: nothing follows a terminator
                }
                hir::Stmt::If { cond, then, els } => {
                    let c = lower.eval_expr(*cond, 0)?;
                    lower.end_stmt_temp_views()?;
                    let then_b = lower.new_block()?;
                    let then_exit;
                    match els {
                        Some(else_hir) => {
                            // F798-R7-05: with both arms present the join
                            // is ON DEMAND — `if a { return } else { return }`
                            // never materializes an unreachable join block.
                            let else_b = lower.new_block()?;
                            let slot = lower.pending_joins.len();
                            if let Some(reserve) = lower.emission_reserve.as_mut() {
                                grow_emission(
                                    &mut lower.pending_joins,
                                    &mut lower.emission_bytes,
                                    *reserve,
                                )?;
                            }
                            lower.pending_joins.push(None);
                            then_exit = Some(Exit::Join(slot));
                            lower.set_term(Terminator::Branch {
                                cond: c,
                                then: then_b,
                                else_: else_b,
                            });
                            // LIFO: continuation processed last.
                            lower.push_task(
                                &mut stack,
                                Task {
                                    hir_block: task.hir_block,
                                    unwind: task.unwind,
                                    scoped_views: lower.scoped_views.clone(),
                                    stmt_idx: task.stmt_idx,
                                    mir_block: Start::JoinOnDemand(slot),
                                    exit: task.exit,
                                },
                            )?;
                            lower.push_task(
                                &mut stack,
                                Task {
                                    hir_block: *else_hir,
                                    unwind: task.unwind,
                                    scoped_views: lower.scoped_views.clone(),
                                    stmt_idx: 0,
                                    mir_block: Start::Block(else_b),
                                    exit: Some(Exit::Join(slot)),
                                },
                            )?;
                        }
                        None => {
                            // No else: the branch's false edge targets the
                            // join, so it is required eagerly.
                            let join = lower.new_block()?;
                            then_exit = Some(Exit::Block(join));
                            lower.set_term(Terminator::Branch {
                                cond: c,
                                then: then_b,
                                else_: join,
                            });
                            lower.push_task(
                                &mut stack,
                                Task {
                                    hir_block: task.hir_block,
                                    unwind: task.unwind,
                                    scoped_views: lower.scoped_views.clone(),
                                    stmt_idx: task.stmt_idx,
                                    mir_block: Start::Block(join),
                                    exit: task.exit,
                                },
                            )?;
                        }
                    }
                    lower.push_task(
                        &mut stack,
                        Task {
                            hir_block: *then,
                            unwind: task.unwind,
                            scoped_views: lower.scoped_views.clone(),
                            stmt_idx: 0,
                            mir_block: Start::Block(then_b),
                            exit: then_exit,
                        },
                    )?;
                    break;
                }
                hir::Stmt::Loop {
                    id,
                    body: loop_body,
                    unwind,
                } => {
                    let header = lower.new_block()?;
                    let body_b = lower.new_block()?;
                    // A terminal loop such as `loop { return }` has no
                    // continuation unless a break targets it. Unwind paths
                    // and loops with following statements keep a concrete exit.
                    let idx = id.0 as usize;
                    let (exit, protected) = if unwind.is_none() && task.stmt_idx == block.stmts.len() {
                        (None, task.unwind)
                    } else {
                        let exit = lower.new_block()?;
                        let protected = unwind
                            .map(|unwind| UnwindTarget {
                                exit,
                                kind: lower.slot_of_local[unwind.kind.0 as usize],
                                message: lower.slot_of_local[unwind.message.0 as usize],
                                enclosing_views: lower.scoped_views.len(),
                            })
                            .or(task.unwind);
                        (Some(exit), protected)
                    };
                    lower.loop_targets[idx] = (header, exit);
                    lower.set_term(Terminator::Jump { target: header });
                    lower.cur = header;
                    lower.terminated = false;
                    lower.set_term(Terminator::Jump { target: body_b });
                    lower.push_task(
                        &mut stack,
                        Task {
                            hir_block: task.hir_block,
                            unwind: task.unwind,
                            scoped_views: lower.scoped_views.clone(),
                            stmt_idx: task.stmt_idx,
                            mir_block: Start::LoopExit(idx),
                            exit: task.exit,
                        },
                    )?;
                    lower.push_task(
                        &mut stack,
                        Task {
                            hir_block: *loop_body,
                            unwind: protected,
                            scoped_views: lower.scoped_views.clone(),
                            stmt_idx: 0,
                            mir_block: Start::Block(body_b),
                            exit: Some(Exit::Block(header)),
                        },
                    )?;
                    break;
                }
                hir::Stmt::Break { target } => {
                    let idx = target.0 as usize;
                    let exit = match lower.loop_targets[idx].1 {
                        Some(b) => b,
                        None => {
                            let b = lower.new_block()?;
                            lower.loop_targets[idx].1 = Some(b);
                            b
                        }
                    };
                    if let Some(unwind) = lower.unwind.filter(|unwind| unwind.exit == exit) {
                        while lower.scoped_views.len() > unwind.enclosing_views {
                            let token = lower.scoped_views.pop().expect("live scoped view");
                            lower.emit_instr(MirInstr::BorrowEnd { token }, None)?;
                        }
                    }
                    lower.set_term(Terminator::Jump { target: exit });
                    break;
                }
                hir::Stmt::Continue { target } => {
                    let (header, _) = lower.loop_targets[target.0 as usize];
                    lower.set_term(Terminator::Jump { target: header });
                    break;
                }
                hir::Stmt::Drop { local } => {
                    // Closure cleanup is explicit in MIR because a closure
                    // may own its environment or carry a synchronous borrow.
                    let local_info = body.locals.get(local.0 as usize).ok_or_else(|| {
                        AdapterError::inv(
                            "lower.local-ref",
                            format!("drop local {} out of range", local.0),
                        )
                    })?;
                    let is_closure = match local_info.ty {
                        hir::TypeUse::Ref(tid) => matches!(
                            hir_module.types.get(tid.0 as usize).map(|td| &td.kind),
                            Some(hir::TypeKind::Closure(_))
                        ),
                        _ => false,
                    };
                    let slot = lower.slot_of_local[local.0 as usize];
                    if matches!(
                        lower.out.types.get(lower.slot_ty_all(slot) as usize),
                        Some(MirType::StrView)
                    ) {
                        lower.emit(MirInstr::BorrowEnd { token: slot }, None)?;
                    } else if is_closure {
                        lower.emit(MirInstr::Drop { slot }, None)?;
                    }
                }
                hir::Stmt::Eval { value } => {
                    // PLAN-864: a unit-effect statement (push/insert/set/
                    // clear) — evaluate for effect; the unit result never
                    // becomes a slot (NO_SLOT convention).
                    // The result slot (a discarded copy-element remove or a
                    // unit sentinel) releases with the frame; owned
                    // transfers are verify-rejected at the source.
                    let _ = lower.eval_expr(*value, 0)?;
                    lower.end_stmt_temp_views()?;
                }
                hir::Stmt::Fail { value } => {
                    let msg = lower.eval_expr(*value, 0)?;
                    lower.end_stmt_temp_views()?;
                    let source = if ordinary_auto {
                        lower.span(*value).map(|span| (span.start, span.end))
                    } else {
                        None
                    };
                    if let (Some(unwind), Some(source)) = (lower.unwind, source) {
                        let target = lower.new_block()?;
                        lower.set_term(Terminator::Raise {
                            message: msg,
                            target,
                            destination: unwind.message,
                            source,
                        });
                        lower.finish_unwind_edge(target, unwind, None)?;
                    } else {
                        lower.set_term(Terminator::LangFail {
                            message: msg,
                            source,
                        });
                    }
                    break;
                }
            }
        }
        // Segment completed without its own terminator: hand control to the
        // recorded exit (after-if join / loop latch / inherited).
        if !lower.terminated {
            match task.exit {
                Some(Exit::Block(b)) => {
                    lower.set_term(Terminator::Jump { target: b });
                }
                Some(Exit::Join(slot)) => {
                    let j = lower.join_block(slot)?;
                    lower.set_term(Terminator::Jump { target: j });
                }
                // exit == None (root): the placeholder stays; rejected below.
                None => {}
            }
        }
    }

    // Sanity: every block carries a real terminator; only the root may be
    // left open (missing return path — checked input cannot reach this).
    for (bi, b) in lower.blocks.iter().enumerate() {
        if matches!(b.term, Terminator::Jump { target: u32::MAX }) {
            if bi == 0 && !lower.root_wired {
                return Err(AdapterError::inv(
                    "lower.missing-return",
                    "entry block completed without a return path".to_string(),
                ));
            }
            return Err(AdapterError::inv(
                "lower.unwired-block",
                format!("block {} never received a terminator", bi),
            ));
        }
    }

    // Ordinary Auto can split blocks during expression emission. Resolve
    // source locations by their final block-major addresses.
    if let Some(pcs) = lower.block_span_pcs.take() {
        let mut next = 0u32;
        let bases: Vec<_> = lower
            .blocks
            .iter()
            .map(|block| {
                let base = next;
                next += block.instrs.len() as u32;
                base
            })
            .collect();
        for ((flat, _), (block, ip)) in lower.spans.iter_mut().zip(pcs) {
            *flat = bases[block as usize] + ip;
        }
        lower.spans.sort_unstable_by_key(|(flat, _)| *flat);
    }
    debug_assert!(lower.spans.windows(2).all(|w| w[0].0 < w[1].0));

    let owner = lower.out.owner.clone();
    let mut slots_final = slots;
    if let Some(reserve) = lower.emission_reserve.as_mut() {
        let capacity = slots_final
            .len()
            .checked_add(lower.extra_slots.len())
            .ok_or_else(|| AdapterError::resource("final slot capacity overflow".into()))?;
        reserve_emission_capacity(
            &mut slots_final,
            capacity,
            &mut lower.emission_bytes,
            *reserve,
        )?;
    }
    slots_final.append(&mut lower.extra_slots);
    // The temporary slot array and traversal indices are not part of the
    // returned MIR. Release their fees only after their actual owners drop.
    if lower.emission_reserve.is_some() {
        let scratch = lower.extra_slots.capacity() * std::mem::size_of::<MirSlot>()
            + lower.slot_of_local.capacity() * std::mem::size_of::<SlotId>()
            + lower.slot_ty_cache.capacity() * std::mem::size_of::<TypeIdx>()
            + lower.loop_targets.capacity() * std::mem::size_of::<(BlockId, Option<BlockId>)>()
            + lower.pending_joins.capacity() * std::mem::size_of::<Option<BlockId>>()
            + stack.capacity() * std::mem::size_of::<Task>();
        drop(lower.extra_slots);
        drop(lower.slot_of_local);
        drop(lower.slot_ty_cache);
        drop(lower.loop_targets);
        drop(lower.pending_joins);
        drop(stack);
        lower.emission_bytes -= scratch;
        lower.emission_reserve.as_mut().unwrap()(lower.emission_bytes)
            .map_err(AdapterError::resource)?;
    }
    Ok(MirFunction {
        owner,
        name,
        sig,
        slots: slots_final,
        blocks: lower.blocks,
        entry: 0,
        source_snapshot,
        spans: lower.spans,
        env,
    })
}

/// PLAN-863: explicit checked console front door; shared text lowering stays unique.
pub fn lower_checked_console(
    checked: &CheckedModule,
    entry_name: &str,
    source_snapshot: u64,
) -> Result<MirModule, AdapterError> {
    // PLAN-982（983 组合入口）：console 面放行**具名入口选择**（`d_<fn>`）——
    // 入口形状合同由 MIR 验证（entry-sig）与 AV 根帧准入持有：不存在/形状不符
    // 的 fn ⇒ 下游具名拒绝，绝不在本层猜。
    if checked.domain() != hir::HirDomain::HostConsole {
        return Err(AdapterError::uns(
            "lower.domain",
            "console lowering requires the host-console HIR domain".into(),
        ));
    }
    lower_checked_owned(checked, entry_name, source_snapshot)
}

/// PLAN-968: whether a sched operation produces no result value (the
/// call seam zero-fills its temp for these).
fn sched_op_has_no_result(i: &ace_av_core::mir::MirInstr) -> bool {
    use ace_av_core::mir::MirInstr;
    matches!(
        i,
        MirInstr::SchedSend { .. }
            | MirInstr::SchedReply { .. }
            | MirInstr::SchedStop { .. }
            | MirInstr::SchedSleep { .. }
            | MirInstr::SchedGo { .. }
            | MirInstr::SchedDetach { .. }
    )
}

/// PLAN-968: map one `__sched_*` intrinsic call to its MIR scheduler
/// operation. `actuals` are the already-lowered argument slots (source
/// order); `dst` is the freshly allocated result temp.
fn sched_instr_of(
    sym: &str,
    dst: u32,
    actuals: &[u32],
    module: &hir::Module,
    definitions: &BTreeMap<u32, CalleeRef>,
) -> Result<ace_av_core::mir::MirInstr, AdapterError> {
    use ace_av_core::mir::MirInstr;
    let rest = sym.strip_prefix("__sched_").unwrap_or(sym);
    let driver_index = |task: &str| -> Result<u32, AdapterError> {
        let id = format!("d___task_{task}");
        let function = module
            .defs
            .iter()
            .position(|def| def.id_text == id)
            .and_then(|index| definitions.get(&(index as u32)));
        match function {
            Some(CalleeRef::Func(index)) => Ok(*index),
            _ => Err(AdapterError::inv(
                "lower.sched-callee",
                format!("scheduler driver `{id}` missing"),
            )),
        }
    };
    if let Some(t) = rest
        .strip_prefix("spawn_")
        .or_else(|| rest.strip_prefix("singleton_"))
    {
        // actuals: [name-str, capacity, inits...] — the name string is a
        // compile-time identity; the driver fn is the callee.
        if actuals.len() < 2 {
            return Err(AdapterError::inv(
                "lower.sched-arity",
                format!("`{sym}` needs a task name and a capacity"),
            ));
        }
        let callee = driver_index(t)?;
        return Ok(MirInstr::SchedSpawn {
            callee,
            capacity: actuals[1],
            args: actuals[2..].to_vec(),
            dst,
            singleton: rest.starts_with("singleton_"),
        });
    }
    if let Some(rest2) = rest.strip_prefix("go_") {
        // go_<fn-index>_<name>: the resolved fn index is the MIR table
        // position (def order) — independent of body-lowering order.
        let callee: u32 = rest2
            .split('_')
            .next()
            .and_then(|n| n.parse().ok())
            .ok_or_else(|| {
                AdapterError::inv(
                    "lower.sched-callee",
                    format!("scheduler go symbol `{sym}` lacks its fn index"),
                )
            })?;
        return Ok(MirInstr::SchedGo {
            callee,
            args: actuals[1..].to_vec(),
        });
    }
    Ok(match rest {
        "stop" => MirInstr::SchedStop { handle: actuals[0] },
        "sleep" => MirInstr::SchedSleep { ms: actuals[0] },
        _ if rest.starts_with("send_") => MirInstr::SchedSend {
            handle: actuals[0],
            msg: actuals[1],
        },
        _ if rest.starts_with("ask_") => MirInstr::SchedAsk {
            handle: actuals[0],
            msg: actuals[1],
            dst,
        },
        _ if rest.starts_with("reply_") => MirInstr::SchedReply { value: actuals[0] },
        _ if rest.starts_with("future_") => MirInstr::SchedFuture {
            closure: actuals[0],
            dst,
        },
        "detach" => MirInstr::SchedDetach { future: actuals[0] },
        _ if rest.starts_with("await_") => MirInstr::SchedAwait {
            future: actuals[0],
            dst,
        },
        _ if rest.starts_with("recv_") => MirInstr::SchedRecv { dst },
        _ if rest.starts_with("port_") => MirInstr::SchedPort { dst },
        _ if rest.starts_with("stopping_") => MirInstr::SchedStopping { dst },
        _ => {
            return Err(AdapterError::uns(
                "lower.sched-unknown",
                format!("unknown scheduler intrinsic `{sym}`"),
            ))
        }
    })
}
