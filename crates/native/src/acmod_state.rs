//! PLAN-1165: the state-root support exports of a stateful module.
//!
//! The module owns the root layout; the host only learns `size` and `align`
//! (opaque bytes, zero-initialized). B-1 laid out one 8-byte slot per scalar
//! cell; B-2 adds `str` cells and the call-epoch region:
//!
//! ```text
//! +0              epoch header (64 bytes; field layout: text-runtime/epoch.rs)
//! +cells_off      cells        (per-cell: scalar 8 bytes, str 16 bytes)
//! +snap_off       snapshot     (cells_size bytes; the epoch copies here)
//! +queue_off      deferred-free queue (queue_cap * 16 bytes)
//! +desc_off       str cell offsets (desc_len * 8 bytes)
//! ```
//!
//! The header leads because `ac_rt_epoch_begin` receives only the root.
//!
//! Exports:
//!
//! * `acmod.state.size.v1 () -> i32` — total root bytes.
//! * `acmod.state.open.v1 (state) -> i32` — (re)zero the cells and queue,
//!   write the epoch header; `init` calls it before its body.
//! * `acmod.state.release.v1 (state) -> i32` — free every live `str` cell,
//!   zero the cells and the queue; idempotent.
//! * `acmod.call.<ordinal>.v1 (state, payload…) -> i32` — the host-visible
//!   entry: opens the epoch, runs the MIR body, commits on success and rolls
//!   back on a negative status.
//! * `acmod.field.<ordinal>.v1 (state, out, cap, status) -> i32` — read one
//!   cell (Design 65 §3.2 frame).
//!
//! No offsets reach the receipt, so the layout can change without an ABI
//! change — only `size`/`align` are published.

use crate::{emit, MnError};
use ace_av_core::mir::{CalleeRef, MirInstr, MirModule, MirType};
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::types;
use cranelift_codegen::ir::{AbiParam, InstBuilder, MemFlags, Signature, Type, Value};
use cranelift_module::{default_libcall_names, Linkage, Module};
use cranelift_object::{ObjectBuilder, ObjectModule};

/// The state ABI tag of this lane.
pub const STATE_ABI: &str = "ac.state/1";
/// Scalar cell stride (a cell slot is 8 bytes even for a 4-byte carrier).
pub const CELL_STRIDE: u32 = 8;
/// A `str` cell holds the owned pair: pointer at +0, length at +8.
pub const STR_CELL_BYTES: u32 = 16;
/// A `List` cell is the collections runtime's own cell image
/// (`Cell { bits, owned }`, Design 66 §3), so `mn_coll_*` can take its address.
pub const LIST_CELL_BYTES: u32 = 16;
/// `acmod.field.*` status: list cells have no read-back frame yet (T-02).
pub const LIST_UNSUPPORTED_STATUS: i32 = i32::MIN + 2;
/// `acmod.field.*` status: the scalar host buffer is smaller than the carrier.
pub const FIELD_CAPACITY_STATUS: i32 = -30;

pub fn status_name(status: i32) -> Option<&'static str> {
    const DIVIDE_BY_ZERO: i32 =
        crate::config::STATUS_TRAP_BASE - crate::typed_entry::TRAP_DIV_ZERO as i32;
    match status {
        DIVIDE_BY_ZERO => Some("DivByZero"),
        _ => crate::acmod_host::status_name(status),
    }
}

pub const STATE_SIZE_SYMBOL: &str = "acmod.state.size.v1";
pub const STATE_OPEN_SYMBOL: &str = "acmod.state.open.v1";
pub const STATE_RELEASE_SYMBOL: &str = "acmod.state.release.v1";
pub const STATE_DIRTY_SYMBOL: &str = "acmod.state.dirty.v1";
const OBSERVE_SYMBOL: &str = "acmod.state.observe.v1";
pub const WAVE2_CHECKPOINT_SYMBOL: &str = "acmod.w2.checkpoint.v1";
pub const GRAPHICS_HOOK_SYMBOL: &str = "acmod.graphics-hook.v1";
pub const GRAPHICS_CANDIDATE_SYMBOL: &str = "acmod.graphics-candidate.v1";

// Epoch header field offsets — the text runtime reads these (`epoch.rs`).
pub const H_MAGIC: u32 = 0;
pub const H_QLEN: u32 = 8;
pub const H_QCAP: u32 = 16;
pub const H_QOFF: u32 = 24;
pub const H_DESC_OFF: u32 = 32;
pub const H_DESC_LEN: u32 = 40;
pub const H_CELLS_SIZE: u32 = 48;
pub const H_CELLS_OFF: u32 = 56;
pub const HEADER_BYTES: u32 = 64;
pub const EPOCH_MAGIC: u64 = 0x1165_aced_0001;
pub const QUEUE_ENTRY: u32 = 16;

/// What one list element read-back answers (Design 66 §4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListElemKind {
    /// A machine word: 4 or 8 bytes copied out as-is.
    Scalar,
    /// An owned `str` node; the element frame copies the UTF-8 bytes.
    Str,
    /// A record node read back field by field (PLAN-1167 T-02b).
    Record,
    /// A dynamic (type-erased) element: no host value form yet, a named status.
    Dyn,
    /// A shared mutable object element: no host value form yet.
    Object,
    /// A nested `List<T>` field of a record element (PLAN-1190, D-1173-02 /
    /// D-1175-01): the element frame serializes it as JSON UTF-8, the same
    /// representation `Dyn`/`Object` elements answer.
    List,
}

#[derive(Clone, Debug)]
pub struct ListElement {
    pub kind: ListElemKind,
    /// The element's source-level type name (`int`/`bool`/`float`/`f64`/
    /// `str`/`i64`/`u64`/…), so the host value model can pick its value.
    pub type_name: &'static str,
    pub width: u32,
    pub record_size: u32,
    pub str_offsets: Vec<u32>,
    /// Record elements only: the field descriptors the host reads back
    /// (empty for scalar/`str`/dyn/object elements).
    pub fields: Vec<ElementField>,
}

/// One cell's place in the root.
#[derive(Clone, Debug)]
pub struct CellSlot {
    pub offset: u32,
    pub width: u32,
    pub carrier: Option<Type>,
    pub is_str: bool,
    /// A `List` (or `Option<T>` variant, PLAN-1174) cell (the collections runtime's `Cell` image).
    pub is_list: bool,
    /// PLAN-1174: `Some(some_disc)` when this 16-byte collections cell holds
    /// an `Option<T>` variant (`0` elements = `None`, `1` element = `Some`).
    pub option_some_disc: Option<u32>,
    /// The list / option element read-back shape (None for scalar/str/record cells).
    pub element: Option<ListElement>,
    /// A record cell's byte size (0 otherwise).
    pub record_size: u32,
    /// PLAN-1190: serialized host read-back shape for a record state cell
    /// (`Scalar`/`Str` fields; `None` for non-record cells or records whose
    /// fields have no host value form).
    pub record: Option<ListElement>,
    /// Root-relative offsets of the record's owned `str` leaves, in the
    /// lane's declaration order (the release pass and the write clone
    /// walk these).
    pub str_offsets: Vec<u32>,
}

/// The whole root layout of one module.
#[derive(Clone, Debug)]
pub struct Layout {
    pub cells: Vec<CellSlot>,
    pub cells_size: u32,
    pub cells_off: u32,
    pub snap_off: u32,
    pub header_off: u32,
    pub queue_off: u32,
    pub queue_cap: u32,
    pub desc_off: u32,
    pub desc_len: u32,
    /// PLAN-1172: root-relative offset of the host region (the bound
    /// table pointer, flags and the attempt's sequence number); present
    /// only in a module that touches a host service.
    pub host_off: u32,
    /// PLAN-1172: the list-cell snapshot region (one 16-byte image per
    /// list cell) and its offset table. Static roots also need this
    /// when a handler fails without ever reaching a host service.
    pub list_snap_off: u32,
    pub list_count: u32,
    pub total: u32,
}

/// PLAN-1172: the host region of a root module (`layout().host_off`).
pub const HOST_TABLE_OFF: i32 = 0;
pub const HOST_FLAGS_OFF: i32 = 8;
pub const HOST_SEQ_OFF: i32 = 12;
/// `flags` bit 0: a table is bound. Bit 1: this attempt is suspending.
pub const HOST_FLAG_BOUND: u32 = 1;
pub const HOST_FLAG_SUSPEND: u32 = 2;
pub const HOST_REGION_BYTES: u32 = 16;
/// One list snapshot entry: the 16-byte `Cell` image, then the cell's root offset.
pub const LIST_SNAP_ENTRY: u32 = 24;
/// The bit layout of the host region, read by the lowering.
pub const ST_UNBOUND_WORD: i32 = crate::acmod_host::ST_UNBOUND;
pub const ST_FRAME_WORD: i32 = crate::acmod_host::ST_FRAME;
pub const ST_UNSUPPORTED_WORD: i32 = crate::acmod_host::ST_UNSUPPORTED;

/// The field-read export of cell `ordinal`.
pub fn field_entry_symbol(ordinal: u32) -> String {
    format!("acmod.field.{ordinal}.v1")
}

/// PLAN-1190: the serialized record read-back export of record cell `ordinal`.
pub fn record_entry_symbol(ordinal: u32) -> String {
    format!("acmod.record.{ordinal}.v1")
}

/// The host-callable entry of `ordinal`.
pub fn call_entry_symbol(ordinal: u32) -> String {
    format!("acmod.call.{ordinal}.v1")
}

pub fn candidate_entry_symbol(ordinal: u32) -> String {
    format!("acmod.candidate.{ordinal}.v1")
}

pub fn wave2_call_symbol(ordinal: u32) -> String {
    format!("acmod.w2.call.{ordinal}.v1")
}

pub fn wave2_candidate_symbol(ordinal: u32) -> String {
    format!("acmod.w2.candidate.{ordinal}.v1")
}

pub fn scene_read_symbol(ordinal: usize) -> String {
    format!("acmod.scene.{ordinal}.v1")
}

pub fn batch_read_symbol(ordinal: usize) -> String {
    format!("acmod.batch.{ordinal}.v1")
}

/// The deferred-free queue must hold every release one call can issue: the
/// superseded values of `GlobalSet`/`GlobalTake`, the exiting owned
/// temporaries of the function, and the str cells the release pass walks. A
/// per-module bound (max over functions) is a safe over-approximation for a
/// single call.
fn queue_capacity(module: &MirModule) -> u32 {
    // A value's text leaves: one for a text cell, one per `Str` field path
    // of a record (a record slot is swept path by path, exactly like a
    // text slot — PLAN-1097 T-03b: counting only text slots under-sized the
    // queue for handlers that build record temporaries, and the overflow
    // poisoned the epoch).
    let is_record_list = |ty: u32| -> bool {
        matches!(
            module.types.get(ty as usize),
            Some(MirType::List(l))
                if matches!(
                    module.types.get(l.elem as usize),
                    Some(MirType::Record(_) | MirType::RecordView(_))
                )
        )
    };
    let text_leaves = |ty: u32| -> u32 {
        match module.types.get(ty as usize) {
            Some(MirType::Str | MirType::StrView) => 1,
            Some(MirType::Record(r)) => {
                let paths = crate::layout::str_field_paths(module, ty)
                    .map(|paths| paths.len() as u32)
                    .unwrap_or(0);
                let rec_lists = r
                    .fields
                    .iter()
                    .filter(|f| is_record_list(f.ty))
                    .count() as u32;
                paths.saturating_add(rec_lists.saturating_mul(8))
            }
            Some(MirType::List(_)) if is_record_list(ty) => 8,
            _ => 0,
        }
    };
    let str_cells = module
        .globals
        .iter()
        .map(|g| text_leaves(g.ty))
        .sum::<u32>();
    let mut local_costs = Vec::with_capacity(module.funcs.len());
    let mut callees = Vec::with_capacity(module.funcs.len());
    for func in &module.funcs {
        let mut sites = 0u32;
        let mut fn_callees = Vec::new();
        for block in &func.blocks {
            for instr in &block.instrs {
                match instr {
                    MirInstr::GlobalSet { .. } | MirInstr::GlobalTake { .. } => {
                        sites = sites.saturating_add(1);
                    }
                    MirInstr::Const { .. }
                    | MirInstr::StrConcat { .. }
                    | MirInstr::TextDisplay { .. }
                    | MirInstr::StrToOwned { .. } => {}
                    MirInstr::Clone { src, .. } => {
                        if let Some(slot) = func.slots.get(*src as usize) {
                            sites = sites.saturating_add(text_leaves(slot.ty));
                        }
                    }
                    MirInstr::ListPush { value, .. } | MirInstr::ListSet { value, .. } => {
                        if let Some(slot) = func.slots.get(*value as usize) {
                            sites = sites.saturating_add(text_leaves(slot.ty));
                        }
                    }
                    MirInstr::Drop { slot } => {
                        if let Some(s) = func.slots.get(*slot as usize) {
                            sites = sites.saturating_add(text_leaves(s.ty));
                        }
                    }
                    MirInstr::Call {
                        callee: CalleeRef::Func(target),
                        ..
                    } => {
                        fn_callees.push(*target as usize);
                    }
                    _ => {}
                }
            }
        }
        let owned = func.slots.iter().map(|s| text_leaves(s.ty)).sum::<u32>();
        local_costs.push(sites.saturating_add(owned));
        callees.push(fn_callees);
    }
    let mut worst = 16u32;
    for fi in 0..module.funcs.len() {
        let mut call_cost = 0u32;
        let mut touches_record_list = module.funcs[fi]
            .slots
            .iter()
            .any(|s| is_record_list(s.ty));
        if !callees[fi].is_empty() {
            let mut visited = vec![false; module.funcs.len()];
            visited[fi] = true;
            let mut stack: Vec<usize> = callees[fi].clone();
            let mut reachable_count = 0u32;
            while let Some(callee) = stack.pop() {
                if callee >= module.funcs.len() || visited[callee] {
                    continue;
                }
                visited[callee] = true;
                reachable_count += 1;
                if module.funcs[callee]
                    .slots
                    .iter()
                    .any(|s| is_record_list(s.ty))
                {
                    touches_record_list = true;
                }
                call_cost = call_cost.saturating_add(local_costs[callee].saturating_mul(4));
                stack.extend(callees[callee].iter().copied());
            }
            if reachable_count <= 3 && !touches_record_list {
                call_cost = 0;
            }
        }
        worst = worst.max(
            str_cells
                .saturating_add(local_costs[fi])
                .saturating_add(call_cost)
                .saturating_add(4),
        );
    }
    worst
}

/// The owned `str` leaf offsets of a record type, root-relative inside the
/// record.
fn record_str_offsets(module: &MirModule, ty: u32) -> Result<Vec<u32>, MnError> {
    let mut cache = std::collections::BTreeMap::new();
    let paths = crate::layout::str_field_paths(module, ty)?;
    let mut offs = Vec::with_capacity(paths.len());
    for path in paths {
        let mut at = 0u32;
        let mut cur = ty;
        for index in &path {
            let records = match module.types.get(cur as usize) {
                Some(MirType::Record(r)) => r.clone(),
                _ => {
                    return Err(MnError::Unsupported(
                        "acmod.state.unsupported-carrier",
                        "str path leaves a non-record type".into(),
                    ))
                }
            };
            let l = crate::layout::record_layout(module, cur, &records, &mut cache)?;
            let field = records.fields.get(*index as usize).ok_or_else(|| {
                MnError::Unsupported(
                    "acmod.state.unsupported-carrier",
                    "str path names a missing field".into(),
                )
            })?;
            at += l.field_off[*index as usize] as u32;
            cur = field.ty;
        }
        offs.push(at);
    }
    Ok(offs)
}

/// The static record frames use absolute byte offsets and declaration
/// order. A nested value occupies its own aligned region, but emits no
/// pointer or length of its own. Qualify leaf names so a host can rebuild
/// the shape without inspecting the raw pointer-bearing bytes. A dot cannot
/// occur in a field identifier. List nodes remain single leaves.
fn record_leaves(module: &MirModule, ty: u32) -> Result<Vec<(String, u32, u32)>, MnError> {
    let invalid = || {
        MnError::Unsupported(
            "acmod.state.unsupported-carrier",
            "record exceeds the host field path or layout limits".into(),
        )
    };
    let mut layouts = std::collections::BTreeMap::new();
    let mut leaves = Vec::new();
    let mut pending = vec![(String::new(), ty, 0u32, 0u32)];
    while let Some((name, index, offset, depth)) = pending.pop() {
        if depth > 64 || leaves.len() >= 65_536 {
            return Err(invalid());
        }
        let Some(MirType::Record(rec) | MirType::RecordView(rec)) =
            module.types.get(index as usize)
        else {
            leaves.push((name, index, offset));
            continue;
        };
        let layout = crate::layout::record_layout(module, index, rec, &mut layouts)?;
        if rec.fields.is_empty() && depth > 0 {
            return Err(invalid());
        }
        for (field, off) in rec.fields.iter().zip(layout.field_off).rev() {
            let at = offset
                .checked_add(u32::try_from(off).map_err(|_| invalid())?)
                .ok_or_else(invalid)?;
            if field.name.is_empty() || field.name.contains('.') {
                return Err(invalid());
            }
            let path = if name.is_empty() {
                field.name.clone()
            } else {
                format!("{name}.{}", field.name)
            };
            pending.push((path, field.ty, at, depth + 1));
        }
    }
    Ok(leaves)
}

/// Record state uses a different read-back protocol from a collection
/// element. Only scalar and text leaves can cross this existing ABI.
fn state_record_meta(
    module: &MirModule,
    ty: u32,
    size: u32,
    offsets: &[u32],
) -> Option<ListElement> {
    let mut fields = Vec::new();
    for (name, leaf, offset) in record_leaves(module, ty).ok()? {
        let t = module.types.get(leaf as usize)?;
        let (kind, width, type_name) = match t {
            MirType::Str | MirType::StrView => (ListElemKind::Str, 0, "str"),
            MirType::I8 | MirType::U8 | MirType::U32 | MirType::Char => {
                (ListElemKind::Scalar, 4, "int")
            }
            _ => {
                let (width, ty) = scalar_wire_spec(t)?;
                (ListElemKind::Scalar, width, ty)
            }
        };
        fields.push(ElementField {
            name,
            kind,
            type_name,
            width,
            offset,
        });
    }
    (!fields.is_empty()).then(|| ListElement {
        kind: ListElemKind::Record,
        type_name: "record",
        width: size,
        record_size: size,
        str_offsets: offsets.to_vec(),
        fields,
    })
}

/// Whether a list element shape can cross the root cell and the host
/// read-back protocol (Design 66 §3/§4): scalar, owned `str`, or a record whose
/// leaves are those. Anything else is a named rejection.
fn list_element_meta(module: &MirModule, elem: u32) -> Result<ListElement, MnError> {
    list_element_meta_in(module, elem, &mut Vec::new())
}

fn list_element_meta_in(
    module: &MirModule,
    elem: u32,
    path: &mut Vec<u32>,
) -> Result<ListElement, MnError> {
    let meta = |kind, type_name, width, record_size, str_offsets| ListElement {
        kind,
        type_name,
        width,
        record_size,
        str_offsets,
        fields: Vec::new(),
    };
    if path.contains(&elem) {
        if matches!(module.types.get(elem as usize), Some(MirType::Record(_))) {
            // Design 69 r2 (PLAN-1190 T-06): recursive `List<Record>` element
            // (e.g. `TreeNode.children: List<TreeNode>`). Serialized through
            // `mn_json_stringify` using `json_type_table`, so no further
            // static layout expansion is needed here.
            return Ok(meta(ListElemKind::Record, "record", 1, 1, Vec::new()));
        }
        return Err(MnError::Unsupported(
            "acmod.state.unsupported-element",
            "recursive list element without a record wrapper has no host value form".into(),
        ));
    }
    match module.types.get(elem as usize) {
        Some(
            MirType::I32 | MirType::Char | MirType::I8 | MirType::U8 | MirType::U32,
        ) => Ok(meta(ListElemKind::Scalar, "int", 4, 0, Vec::new())),
        Some(MirType::I64) => Ok(meta(ListElemKind::Scalar, "i64", 8, 0, Vec::new())),
        Some(MirType::U64) => Ok(meta(ListElemKind::Scalar, "u64", 8, 0, Vec::new())),
        Some(MirType::F64) => Ok(meta(ListElemKind::Scalar, "f64", 8, 0, Vec::new())),
        Some(MirType::F32) => Ok(meta(ListElemKind::Scalar, "float", 4, 0, Vec::new())),
        Some(MirType::Bool) => Ok(meta(ListElemKind::Scalar, "bool", 4, 0, Vec::new())),
        Some(MirType::Str | MirType::StrView) => {
            Ok(meta(ListElemKind::Str, "str", 16, 0, Vec::new()))
        }
        Some(MirType::Dyn) => Ok(meta(ListElemKind::Dyn, "dyn", 16, 0, Vec::new())),
        Some(MirType::Object { .. }) => Ok(meta(ListElemKind::Object, "object", 16, 0, Vec::new())),
        Some(MirType::Record(r)) => {
            path.push(elem);
            let mut cache = std::collections::BTreeMap::new();
            let l = crate::layout::record_layout(module, elem, r, &mut cache)?;
            let offs = record_str_offsets(module, elem)?;
            // PLAN-1167 T-02b: the host reads a record element back field by
            // field; scalar and `str` leaves are the admitted surface (a
            // nested record leaf needs its own value form). A nested
            // `List<T>` leaf (PLAN-1190) answers JSON; its element type must
            // itself have a host value form, so a list of lists stays a
            // named rejection.
            let mut fields = Vec::with_capacity(r.fields.len());
            for (index, field) in r.fields.iter().enumerate() {
                let (kind, width, type_name) = match module.types.get(field.ty as usize) {
                    Some(MirType::List(nested)) => {
                        if let Err(err) = list_element_meta_in(module, nested.elem, path) {
                            path.pop();
                            return Err(err);
                        }
                        (ListElemKind::List, 0, "list")
                    }
                    Some(MirType::F32) => (ListElemKind::Scalar, 4, "float"),
                    Some(MirType::F64) => (ListElemKind::Scalar, 8, "f64"),
                    Some(MirType::I64) => (ListElemKind::Scalar, 8, "i64"),
                    Some(MirType::U64) => (ListElemKind::Scalar, 8, "u64"),
                    Some(MirType::Bool) => (ListElemKind::Scalar, 4, "bool"),
                    Some(
                        MirType::I32 | MirType::Char | MirType::I8 | MirType::U8 | MirType::U32,
                    ) => (ListElemKind::Scalar, 4, "int"),
                    Some(MirType::Str | MirType::StrView) => (ListElemKind::Str, 0, "str"),
                    other => {
                        path.pop();
                        return Err(MnError::Unsupported(
                            "acmod.state.unsupported-element",
                            format!(
                                "field `{}` of list element record `{}` has type {other:?}, \
                                 which has no host value form",
                                field.name, r.name
                            ),
                        ))
                    }
                };
                fields.push(ElementField {
                    name: field.name.clone(),
                    kind,
                    type_name,
                    width,
                    offset: l.field_off[index] as u32,
                });
            }
            path.pop();
            let mut element = meta(
                ListElemKind::Record,
                "record",
                (l.size as u32).max(1),
                (l.size as u32).max(1),
                offs,
            );
            element.fields = fields;
            Ok(element)
        }
        other => Err(MnError::Unsupported(
            "acmod.state.unsupported-element",
            format!("list element type {other:?} is outside the root/host read-back surface"),
        )),
    }
}

/// The per-element read-back frame of a list cell.
/// One field of a record list element (PLAN-1167 T-02b): the host builds
/// its record value from these, in declaration order.
#[derive(Clone, Debug)]
pub struct ElementField {
    pub name: String,
    pub kind: ListElemKind,
    /// The field's source type spelling, so the host picks the same value
    /// form it picks for a scalar element (`int`/`bool`/`float`/`f64`/…).
    pub type_name: &'static str,
    /// Carrier width for a scalar field (0 for `str`).
    pub width: u32,
    /// Offset of the field in the record image (the MIR record layout).
    pub offset: u32,
}

pub fn list_elem_symbol(ordinal: u32) -> String {
    format!("acmod.list.{ordinal}.elem.v1")
}

/// Both state initialization and support-lib selection must use the same
/// predicate. JSON imports, including text-to-JSON host results, allocate
/// collection handles even without a collection in the public state.
pub(crate) fn needs_collections(module: &MirModule) -> bool {
    let list_global = module.globals.iter().any(|g| {
        matches!(
            module.types.get(g.ty as usize),
            Some(MirType::List(_) | MirType::Place(_))
        )
    });
    let collection_host = module.host_imports.iter().any(|h| {
        h.symbol.starts_with("auto.widget.storage.")
            || h.symbol.starts_with("auto.widget.console.")
            || h.symbol.starts_with("auto.json.")
            || crate::acmod_host::service_id(&h.symbol).is_some_and(|id| {
                crate::acmod_host::SERVICES[id as usize].shape == crate::acmod_host::Shape::TextJson
            })
    });
    let collection_instr = module.funcs.iter().any(|function| {
        function.blocks.iter().any(|block| {
            block.instrs.iter().any(|instr| {
                matches!(
                    instr,
                    MirInstr::ListNew { .. }
                        | MirInstr::ListLen { .. }
                        | MirInstr::ListCap { .. }
                        | MirInstr::ListGet { .. }
                        | MirInstr::ListPush { .. }
                        | MirInstr::ListInsert { .. }
                        | MirInstr::ListSet { .. }
                        | MirInstr::ListRemove { .. }
                        | MirInstr::ListFieldGet { .. }
                        | MirInstr::ListFieldSet { .. }
                        | MirInstr::ListFieldView { .. }
                        | MirInstr::ListPlace { .. }
                        | MirInstr::PlaceGet { .. }
                        | MirInstr::PlaceSet { .. }
                        | MirInstr::VariantPack { .. }
                        | MirInstr::VariantDisc { .. }
                        | MirInstr::VariantGuard { .. }
                        | MirInstr::VariantProject { .. }
                        | MirInstr::VariantSwitch { .. }
                        | MirInstr::DynPack { .. }
                        | MirInstr::DynIs { .. }
                        | MirInstr::DynTake { .. }
                        | MirInstr::ObjectNew { .. }
                        | MirInstr::ObjectGet { .. }
                        | MirInstr::ObjectSet { .. }
                )
            })
        })
    });
    list_global || collection_host || collection_instr
}

/// Static roots must be able to restore lists after a failed dispatch.
pub(crate) fn static_layout(module: &MirModule) -> Result<Layout, MnError> {
    root_layout(module, true, false)
}

pub fn layout(module: &MirModule) -> Result<Layout, MnError> {
    root_layout(module, false, false)
}

pub(crate) fn generated_layout(
    module: &MirModule,
    transactional_lists: bool,
) -> Result<Layout, MnError> {
    root_layout(module, transactional_lists, true)
}

fn root_layout(
    module: &MirModule,
    transactional_lists: bool,
    allow_internal_rows: bool,
) -> Result<Layout, MnError> {
    let mut cells = Vec::with_capacity(module.globals.len());
    let mut at = HEADER_BYTES;
    let mut record_layouts = std::collections::BTreeMap::new();
    for global in &module.globals {
        let mirrored = module.types.get(global.ty as usize);
        if matches!(mirrored, Some(MirType::Str | MirType::StrView)) {
            cells.push(CellSlot {
                offset: at,
                width: STR_CELL_BYTES,
                carrier: None,
                is_str: true,
                is_list: false,
                option_some_disc: None,
                element: None,
                record_size: 0,
                record: None,
                str_offsets: Vec::new(),
            });
            at += STR_CELL_BYTES;
            continue;
        }
        if let Some(MirType::Record(r)) = mirrored {
            // PLAN-1097 T-03b（D-1097-16）: mn lays a nested list field out
            // as a Cell image inside a record VALUE, but a record CELL in
            // the root is released and read back leaf by leaf (`str_offsets`)
            // and has no form for a nested list leaf yet — refuse by name
            // rather than leak the node on release.
            if !crate::layout::list_field_paths(module, global.ty)?.is_empty() {
                return Err(MnError::Unsupported(
                    "acmod.state.unsupported-carrier",
                    format!(
                        "record cell `{}` holds a nested list field, which has no root-cell form",
                        r.name
                    ),
                ));
            }
            let l = crate::layout::record_layout(module, global.ty, r, &mut record_layouts)?;
            let size = (l.size as u32).max(1);
            let str_offsets = record_str_offsets(module, global.ty)?;
            let record = state_record_meta(module, global.ty, size, &str_offsets);
            cells.push(CellSlot {
                offset: at,
                width: size,
                carrier: None,
                is_str: false,
                is_list: false,
                option_some_disc: None,
                element: None,
                record_size: size,
                record,
                str_offsets: str_offsets.into_iter().map(|o| at + o).collect(),
            });
            at += (size + 7) & !7;
            continue;
        }
        if let Some(MirType::List(element)) = mirrored {
            // PLAN-1167: a list cell is the collections runtime's Cell image;
            // its element metadata drives the length/element read-back frames.
            // Generated worlds expose typed queries instead of root-cell
            // read-back. Integer rows stay private to the collections runtime.
            let element = match module.types.get(element.elem as usize) {
                Some(MirType::List(row))
                    if allow_internal_rows
                        && matches!(module.types.get(row.elem as usize), Some(MirType::I32)) =>
                {
                    None
                }
                _ => Some(list_element_meta(module, element.elem)?),
            };
            cells.push(CellSlot {
                offset: at,
                width: LIST_CELL_BYTES,
                carrier: None,
                is_str: false,
                is_list: true,
                option_some_disc: None,
                element,
                record_size: 0,
                record: None,
                str_offsets: Vec::new(),
            });
            at += LIST_CELL_BYTES;
            continue;
        }
        if let Some(MirType::Variant(v)) = mirrored {
            // PLAN-1174: `Option<T>` state cell — two arms (`Some(inner)` and
            // payload-less `None`), using the same 16-byte collections Cell
            // carrier and element read-back metadata as a 0/1-element list.
            let some_arm = v.arms.iter().enumerate().find_map(|(idx, arm)| {
                (arm.name == "Some").then_some((idx as u32, arm.payload?))
            });
            let has_none = v
                .arms
                .iter()
                .any(|arm| arm.name == "None" && arm.payload.is_none());
            if v.arms.len() == 2 && has_none {
                if let Some((some_disc, inner_ty)) = some_arm {
                    let element = list_element_meta(module, inner_ty)?;
                    cells.push(CellSlot {
                        offset: at,
                        width: LIST_CELL_BYTES,
                        carrier: None,
                        is_str: false,
                        is_list: true,
                        option_some_disc: Some(some_disc),
                        element: Some(element),
                        record_size: 0,
                        record: None,
                        str_offsets: Vec::new(),
                    });
                    at += LIST_CELL_BYTES;
                    continue;
                }
            }
            return Err(MnError::Unsupported(
                "acmod.state.unsupported-carrier",
                format!(
                    "variant cell `{}` is outside the Option<T> state-root carrier",
                    global.name
                ),
            ));
        }
        let carrier = emit::scalar_global_carrier(mirrored).ok_or_else(|| {
            MnError::Unsupported(
                "acmod.state.unsupported-carrier",
                format!(
                    "cell `{}` has no state-root carrier in this batch",
                    global.name
                ),
            )
        })?;
        cells.push(CellSlot {
            offset: at,
            width: carrier.bytes(),
            carrier: Some(carrier),
            is_str: false,
            is_list: false,
            option_some_disc: None,
            element: None,
            record_size: 0,
            record: None,
            str_offsets: Vec::new(),
        });
        at += CELL_STRIDE;
    }
    let cells_size = (at - HEADER_BYTES).max(CELL_STRIDE);
    let header_off = 0u32;
    let cells_off = header_off + HEADER_BYTES;
    let snap_off = cells_off + cells_size;
    let queue_off = snap_off + cells_size;
    let queue_cap = queue_capacity(module);
    let desc_off = queue_off + queue_cap * QUEUE_ENTRY;
    // One entry per owned leaf the root holds: a str cell contributes its
    // pair pointer, a record cell each of its str leaves. This is the SAME
    // vector `open` writes and `rollback`'s keep-set reads, so the size, the
    // header length and the table can never disagree.
    let desc_len = cells
        .iter()
        .map(|c| {
            if c.is_str {
                1
            } else {
                c.str_offsets.len() as u32
            }
        })
        .sum::<u32>();
    // PLAN-1172: only a module that touches a host service carries the
    // host region, so every other root keeps its exact layout.
    let host = crate::acmod_host::profile(module);
    let desc_end = desc_off + desc_len * 8;
    let host_off = if host.uses_host() { desc_end } else { 0 };
    let after_host = if host_off == 0 {
        desc_end
    } else {
        host_off + HOST_REGION_BYTES
    };
    let (list_snap_off, list_count, total) = if host_off != 0 || transactional_lists {
        let list_count = cells.iter().filter(|c| c.is_list).count() as u32;
        let end = after_host + list_count * (LIST_CELL_BYTES + 8);
        (after_host, list_count, end.max(CELL_STRIDE))
    } else {
        (0, 0, after_host.max(CELL_STRIDE))
    };
    Ok(Layout {
        cells,
        cells_size,
        cells_off,
        snap_off,
        header_off,
        queue_off,
        queue_cap,
        desc_off,
        desc_len,
        host_off,
        list_snap_off,
        list_count,
        total,
    })
}

/// The root's byte size for `module`.
pub fn state_size(module: &MirModule) -> Result<u32, MnError> {
    Ok(layout(module)?.total)
}

/// The machine call convention of the lane.
fn conv() -> cranelift_codegen::isa::CallConv {
    cranelift_codegen::isa::CallConv::WindowsFastcall
}

fn sig(params: Vec<AbiParam>, returns: Vec<AbiParam>) -> Signature {
    Signature {
        call_conv: conv(),
        params,
        returns,
    }
}

/// Declare + define one exported function whose body is the given block.
macro_rules! define_export {
    ($om:expr, $name:expr, $params:expr, $returns:expr, |$fb:ident| $body:block) => {{
        let signature = sig($params, $returns);
        let id = $om
            .declare_function($name, Linkage::Export, &signature)
            .map_err(|e| MnError::Backend(format!("declare {}: {e}", $name)))?;
        let mut ctx = $om.make_context();
        ctx.func.signature = signature;
        {
            let mut fb_ctx = cranelift_frontend::FunctionBuilderContext::new();
            let mut $fb = cranelift_frontend::FunctionBuilder::new(&mut ctx.func, &mut fb_ctx);
            let entry = $fb.create_block();
            $fb.switch_to_block(entry);
            $fb.append_block_params_for_function_params(entry);
            $body
            $fb.seal_all_blocks();
            $fb.finalize();
        }
        $om.define_function(id, &mut ctx)
            .map_err(|e| MnError::Backend(format!("define {}: {e:?}", $name)))?;
        Ok::<(), MnError>(())
    }};
}

/// The entry block's parameters (the function's own frame).
fn entry_params(fb: &cranelift_frontend::FunctionBuilder) -> Vec<Value> {
    let entry = fb.current_block().expect("entry block");
    fb.block_params(entry).to_vec()
}

/// Publish a scalar evaluator as `(state, out, cap) -> i32`. A successful
/// call writes four bytes and returns 4. Failure leaves the host buffer alone.
pub fn emit_scene_scalar_coff(
    module: &MirModule,
    target: &str,
    ty: u32,
    wrapper: &str,
) -> Result<Vec<u8>, MnError> {
    emit_scalar_read_coff(module, target, ty, wrapper, 0)
}

/// Publish a typed scalar getter with up to three i32 arguments.
/// The copy-out pointer and its capacity follow the arguments.
pub(crate) fn emit_scalar_read_coff(
    module: &MirModule,
    target: &str,
    ty: u32,
    wrapper: &str,
    arity: usize,
) -> Result<Vec<u8>, MnError> {
    let signature = emit::cranelift_sig_of_stateful(module, ty, conv())?;
    let params: Vec<_> = signature
        .params
        .iter()
        .map(|param| param.value_type)
        .collect();
    let results: Vec<_> = signature
        .returns
        .iter()
        .map(|param| param.value_type)
        .collect();
    if arity > 3
        || params.first() != Some(&types::I64)
        || params.len() != arity + 1
        || params[1..].iter().any(|param| *param != types::I32)
        || results != [types::I32, types::I32]
    {
        return Err(MnError::Unsupported(
            "acmod.scene.frame",
            format!("invalid stateful scene evaluator {target}"),
        ));
    }
    let isa = crate::acmod::release::isa()?;
    let builder = ObjectBuilder::new(isa, "acmod-scene-read", default_libcall_names())
        .map_err(|error| MnError::Backend(format!("object builder: {error}")))?;
    let mut om = ObjectModule::new(builder);
    let callee = om
        .declare_function(target, Linkage::Import, &signature)
        .map_err(|error| MnError::Backend(format!("declare {target}: {error}")))?;
    define_export!(
        om,
        wrapper,
        params
            .into_iter()
            .chain([types::I64, types::I32])
            .map(AbiParam::new)
            .collect(),
        vec![AbiParam::new(types::I32)],
        |fb| {
            let args = entry_params(&fb);
            let (body, copy_out) = args.split_at(arity + 1);
            let (out, cap) = (copy_out[0], copy_out[1]);
            let rejected = fb.create_block();
            fb.append_block_param(rejected, types::I32);
            let execute = fb.create_block();
            let store = fb.create_block();
            let n = fb.ins().iconst(types::I32, 4);
            let bad_cap = fb.ins().icmp(IntCC::SignedLessThan, cap, n);
            let null = fb.ins().icmp_imm(IntCC::Equal, out, 0);
            let invalid = fb.ins().bor(bad_cap, null);
            let status = fb
                .ins()
                .iconst(types::I32, i64::from(FIELD_CAPACITY_STATUS));
            fb.ins()
                .brif(invalid, rejected, &[status.into()], execute, &[]);
            fb.switch_to_block(execute);
            let callee = om.declare_func_in_func(callee, fb.func);
            let call = fb.ins().call(callee, body);
            let status = fb.inst_results(call)[0];
            let value = fb.inst_results(call)[1];
            let failed = fb.ins().icmp_imm(IntCC::NotEqual, status, 0);
            fb.ins()
                .brif(failed, rejected, &[status.into()], store, &[]);
            fb.switch_to_block(store);
            fb.ins().store(MemFlags::new(), value, out, 0);
            fb.ins().return_(&[n]);
            fb.switch_to_block(rejected);
            let status = fb.block_params(rejected)[0];
            fb.ins().return_(&[status]);
        }
    )?;
    om.finish()
        .emit()
        .map_err(|error| MnError::Backend(error.to_string()))
}

/// Publish a per-instance batch evaluator `(state, i, t_bits, out, cap) -> i32`
/// returning a column-major Mat4 (`width = 16`) or Vec3 (`width = 3`) packed
/// as contiguous `f32` bytes (`width * 4`).
pub fn emit_scene_batch_record_coff(
    module: &MirModule,
    target: &str,
    ty: u32,
    wrapper: &str,
    width: usize,
) -> Result<Vec<u8>, MnError> {
    let byte_len = width
        .checked_mul(4)
        .filter(|b| *b > 0 && *b <= i32::MAX as usize)
        .ok_or_else(|| MnError::Unsupported("acmod.scene.batch", "invalid batch width".into()))?;
    let Some(mir_sig) = module.sig_of(ty) else {
        return Err(MnError::Unsupported(
            "acmod.scene.batch",
            format!("missing MIR signature for batch evaluator {target}"),
        ));
    };
    let Some(MirType::Record(rec)) = module.types.get(mir_sig.result as usize) else {
        return Err(MnError::Unsupported(
            "acmod.scene.batch",
            format!("batch evaluator {target} must return a Record"),
        ));
    };
    let mut cache = std::collections::BTreeMap::new();
    let rec_layout = crate::layout::record_layout(module, mir_sig.result, rec, &mut cache)?;
    let expected_offsets = (0..width).all(|k| rec_layout.field_off.get(k) == Some(&((k * 4) as u64)));
    let all_f32 = rec.fields.len() == width
        && rec
            .fields
            .iter()
            .all(|f| matches!(module.types.get(f.ty as usize), Some(MirType::F32)));
    if !all_f32 || rec_layout.size != byte_len as u64 || !expected_offsets {
        return Err(MnError::Unsupported(
            "acmod.scene.batch",
            format!("batch evaluator {target} record layout does not match {width} contiguous f32 fields"),
        ));
    }

    let signature = emit::cranelift_sig_of_stateful(module, ty, conv())?;
    let params: Vec<_> = signature
        .params
        .iter()
        .map(|param| param.value_type)
        .collect();
    let results: Vec<_> = signature
        .returns
        .iter()
        .map(|param| param.value_type)
        .collect();
    // Expect stateful wrapper args: (state: i64, i: i32, t_bits: i32, out: i64) -> status: i32
    if params != [types::I64, types::I32, types::I32, types::I64] || results != [types::I32] {
        return Err(MnError::Unsupported(
            "acmod.scene.batch",
            format!("invalid stateful batch evaluator signature for {target}"),
        ));
    }

    let isa = crate::acmod::release::isa()?;
    let builder = ObjectBuilder::new(isa, "acmod-batch-read", default_libcall_names())
        .map_err(|error| MnError::Backend(format!("object builder: {error}")))?;
    let mut om = ObjectModule::new(builder);
    let callee = om
        .declare_function(target, Linkage::Import, &signature)
        .map_err(|error| MnError::Backend(format!("declare {target}: {error}")))?;
    define_export!(
        om,
        wrapper,
        vec![
            AbiParam::new(types::I64),
            AbiParam::new(types::I32),
            AbiParam::new(types::I32),
            AbiParam::new(types::I64),
            AbiParam::new(types::I32),
        ],
        vec![AbiParam::new(types::I32)],
        |fb| {
            let args = entry_params(&fb);
            let (state, inst_idx, t_bits, out, cap) = (args[0], args[1], args[2], args[3], args[4]);
            let rejected = fb.create_block();
            fb.append_block_param(rejected, types::I32);
            let execute = fb.create_block();
            let done = fb.create_block();
            let n = fb.ins().iconst(types::I32, byte_len as i64);
            let bad_cap = fb.ins().icmp(IntCC::SignedLessThan, cap, n);
            let null = fb.ins().icmp_imm(IntCC::Equal, out, 0);
            let invalid = fb.ins().bor(bad_cap, null);
            let bad_status = fb
                .ins()
                .iconst(types::I32, i64::from(FIELD_CAPACITY_STATUS));
            fb.ins()
                .brif(invalid, rejected, &[bad_status.into()], execute, &[]);
            fb.switch_to_block(execute);
            let callee = om.declare_func_in_func(callee, fb.func);
            let call = fb.ins().call(callee, &[state, inst_idx, t_bits, out]);
            let status = fb.inst_results(call)[0];
            let failed = fb.ins().icmp_imm(IntCC::NotEqual, status, 0);
            fb.ins()
                .brif(failed, rejected, &[status.into()], done, &[]);
            fb.switch_to_block(done);
            fb.ins().return_(&[n]);
            fb.switch_to_block(rejected);
            let status = fb.block_params(rejected)[0];
            fb.ins().return_(&[status]);
        }
    )?;
    om.finish()
        .emit()
        .map_err(|error| MnError::Backend(error.to_string()))
}

fn emit_wave2_checkpoint(om: &mut ObjectModule, layout: &Layout) -> Result<(), MnError> {
    let strings: Vec<_> = layout
        .cells
        .iter()
        .flat_map(|cell| {
            if cell.is_str {
                vec![cell.offset]
            } else {
                cell.str_offsets.clone()
            }
        })
        .collect();
    let lists: Vec<_> = layout
        .cells
        .iter()
        .filter(|cell| cell.is_list)
        .map(|cell| cell.offset)
        .collect();
    let pointer = || AbiParam::new(types::I64);
    let int = || AbiParam::new(types::I32);
    let memcpy = om
        .declare_function(
            "memcpy",
            Linkage::Import,
            &sig(vec![pointer(), pointer(), pointer()], vec![pointer()]),
        )
        .map_err(|error| MnError::Backend(format!("declare Wave 2 checkpoint copy: {error}")))?;
    let text_clone = (!strings.is_empty())
        .then(|| {
            om.declare_function(
                "ac_rt_own_clone_quiet",
                Linkage::Import,
                &sig(vec![pointer(), int(), pointer()], vec![pointer()]),
            )
        })
        .transpose()
        .map_err(|error| MnError::Backend(format!("declare Wave 2 text checkpoint: {error}")))?;
    let list_clone = (!lists.is_empty())
        .then(|| {
            om.declare_function(
                "mn_coll_clone",
                Linkage::Import,
                &sig(vec![pointer(), pointer()], vec![int()]),
            )
        })
        .transpose()
        .map_err(|error| MnError::Backend(format!("declare Wave 2 list checkpoint: {error}")))?;
    define_export!(
        om,
        WAVE2_CHECKPOINT_SYMBOL,
        vec![pointer(), pointer()],
        vec![int()],
        |fb| {
            let args = entry_params(&fb);
            let src = args[0];
            let dst = args[1];
            let fail = fb.create_block();
            fb.append_block_param(fail, types::I32);
            let next = fb.create_block();
            let src_null = fb.ins().icmp_imm(IntCC::Equal, src, 0);
            let dst_null = fb.ins().icmp_imm(IntCC::Equal, dst, 0);
            let alias = fb.ins().icmp(IntCC::Equal, src, dst);
            let null = fb.ins().bor(src_null, dst_null);
            let invalid = fb.ins().bor(null, alias);
            let status = fb.ins().iconst(types::I32, i64::from(ST_FRAME_WORD));
            fb.ins().brif(invalid, fail, &[status.into()], next, &[]);
            fb.switch_to_block(next);
            let memcpy = om.declare_func_in_func(memcpy, fb.func);
            let total = fb.ins().iconst(types::I64, i64::from(layout.total));
            fb.ins().call(memcpy, &[dst, src, total]);
            let flags = MemFlags::new();
            let zero = fb.ins().iconst(types::I64, 0);

            // Put every owned field into a releasable empty state first.
            // A failed clone leaves only independent values in the backup.
            for offset in strings.iter().chain(&lists) {
                fb.ins().store(flags, zero, dst, *offset as i32);
                fb.ins().store(flags, zero, dst, *offset as i32 + 8);
            }
            if let Some(text_clone) = text_clone {
                let clone = om.declare_func_in_func(text_clone, fb.func);
                let slot = fb.create_sized_stack_slot(cranelift_codegen::ir::StackSlotData::new(
                    cranelift_codegen::ir::StackSlotKind::ExplicitSlot,
                    4,
                    2,
                ));
                let length_out = fb.ins().stack_addr(types::I64, slot, 0);
                for offset in strings {
                    let offset = offset as i32;
                    let ptr = fb.ins().load(types::I64, flags, src, offset);
                    let len = fb.ins().load(types::I32, flags, src, offset + 8);
                    let call = fb.ins().call(clone, &[ptr, len, length_out]);
                    let ptr = fb.inst_results(call)[0];
                    let status = fb.ins().load(types::I32, flags, length_out, 0);
                    let denied = fb.ins().icmp_imm(IntCC::SignedLessThan, status, 0);
                    let next = fb.create_block();
                    fb.ins().brif(denied, fail, &[status.into()], next, &[]);
                    fb.switch_to_block(next);
                    fb.ins().store(flags, ptr, dst, offset);
                    let len = fb.ins().uextend(types::I64, status);
                    fb.ins().store(flags, len, dst, offset + 8);
                }
            }
            if let Some(list_clone) = list_clone {
                let clone = om.declare_func_in_func(list_clone, fb.func);
                for offset in lists {
                    let previous = fb.ins().iadd_imm(src, i64::from(offset));
                    let backup = fb.ins().iadd_imm(dst, i64::from(offset));
                    let call = fb.ins().call(clone, &[backup, previous]);
                    let status = fb.inst_results(call)[0];
                    let denied = fb.ins().icmp_imm(IntCC::SignedLessThan, status, 0);
                    let next = fb.create_block();
                    fb.ins().brif(denied, fail, &[status.into()], next, &[]);
                    fb.switch_to_block(next);
                }
            }
            let okay = fb.ins().iconst(types::I32, 0);
            fb.ins().return_(&[okay]);
            fb.switch_to_block(fail);
            let status = fb.block_params(fail)[0];
            fb.ins().return_(&[status]);
        }
    )
}

/// Emit the state support exports of `module` as a relocatable COFF object.
pub fn emit_state_support_coff(module: &MirModule) -> Result<Vec<u8>, MnError> {
    emit_state_support(module, &layout(module)?, false)
}

pub(crate) fn emit_state_support(
    module: &MirModule,
    layout: &Layout,
    wave2: bool,
) -> Result<Vec<u8>, MnError> {
    emit_state_support_with_dirty(module, layout, wave2, None)
}

// ABI extension for statically linked roots only. The caller sees one bit
// per public field (receipt order), not per private MIR global. The bitmap
// stays inside this root and accumulates until a successful drain.
pub(crate) fn total_with_dirty(layout: &Layout, fields: usize) -> Result<u32, MnError> {
    let words = u32::try_from(fields.div_ceil(64))
        .map_err(|_| MnError::Resource("state", "dirty bitmap too large".into()))?;
    words
        .checked_mul(8)
        .and_then(|extra| layout.total.checked_add(extra))
        .filter(|n| *n <= i32::MAX as u32)
        .ok_or_else(|| MnError::Resource("state", "state size overflow".into()))
}

fn emit_dirty(
    om: &mut ObjectModule,
    layout: &Layout,
    fields: &[crate::acmod::AcmodCell],
) -> Result<(), MnError> {
    let slots = fields
        .iter()
        .map(|field| {
            layout
                .cells
                .get(field.ordinal)
                .ok_or_else(|| MnError::Backend("invalid dirty field ordinal".into()))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let offset = layout.total as i32;
    let count = fields.len().div_ceil(8);
    let flags = MemFlags::new();
    // begin copied all cells; commit deferred freeing previous owners until
    // after the new values existed. Compare pointer bits only, never follow
    // an expired pointer. Recording on every commit avoids ABA between reads.
    define_export!(
        om,
        OBSERVE_SYMBOL,
        vec![AbiParam::new(types::I64)],
        vec![AbiParam::new(types::I32)],
        |fb| {
            let root = entry_params(&fb)[0];
            let snapshot = fb
                .ins()
                .iadd_imm(root, i64::from(layout.snap_off - layout.cells_off));
            for (index, byte) in slots.chunks(8).enumerate() {
                let at = offset + index as i32;
                let mut bits = fb.ins().load(types::I8, flags, root, at);
                for (bit, slot) in byte.iter().enumerate() {
                    // Containers can mutate in place. Conservatively reread them.
                    let dirty = if slot.is_list || slot.record_size != 0 {
                        fb.ins().iconst(types::I8, 1)
                    } else {
                        let off = slot.offset as i32;
                        let new = fb.ins().load(types::I64, flags, root, off);
                        let old = fb.ins().load(types::I64, flags, snapshot, off);
                        let mut diff = fb.ins().bxor(new, old);
                        if slot.is_str {
                            let len = fb.ins().load(types::I64, flags, root, off + 8);
                            let prev = fb.ins().load(types::I64, flags, snapshot, off + 8);
                            let length_diff = fb.ins().bxor(len, prev);
                            diff = fb.ins().bor(diff, length_diff);
                        }
                        fb.ins().icmp_imm(IntCC::NotEqual, diff, 0)
                    };
                    let mask = fb.ins().ishl_imm(dirty, bit as i64);
                    bits = fb.ins().bor(bits, mask);
                }
                fb.ins().store(flags, bits, root, at);
            }
            let ok = fb.ins().iconst(types::I32, 0);
            fb.ins().return_(&[ok]);
        }
    )?;
    define_export!(
        om,
        STATE_DIRTY_SYMBOL,
        vec![
            AbiParam::new(types::I64),
            AbiParam::new(types::I64),
            AbiParam::new(types::I32)
        ],
        vec![AbiParam::new(types::I32)],
        |fb| {
            let args = entry_params(&fb);
            let fail = fb.create_block();
            let copy = fb.create_block();
            let small = fb
                .ins()
                .icmp_imm(IntCC::SignedLessThan, args[2], count as i64);
            let null = fb.ins().icmp_imm(IntCC::Equal, args[1], 0);
            let bad = fb.ins().bor(small, null);
            fb.ins().brif(bad, fail, &[], copy, &[]);
            fb.switch_to_block(fail);
            let error = fb
                .ins()
                .iconst(types::I32, i64::from(FIELD_CAPACITY_STATUS));
            fb.ins().return_(&[error]);
            fb.switch_to_block(copy);
            let zero = fb.ins().iconst(types::I8, 0);
            for i in 0..count as i32 {
                let bits = fb.ins().load(types::I8, flags, args[0], offset + i);
                fb.ins().store(flags, bits, args[1], i);
                fb.ins().store(flags, zero, args[0], offset + i);
            }
            let n = fb.ins().iconst(types::I32, count as i64);
            fb.ins().return_(&[n]);
        }
    )
}

pub(crate) fn emit_state_support_with_dirty(
    module: &MirModule,
    layout: &Layout,
    wave2: bool,
    dirty: Option<&[crate::acmod::AcmodCell]>,
) -> Result<Vec<u8>, MnError> {
    emit::admit_stateful_module(module)?;
    let isa = crate::acmod::release::isa()?;
    let builder = ObjectBuilder::new(isa, "mn8-state-root", default_libcall_names())
        .map_err(|e| MnError::Backend(format!("object builder: {e}")))?;
    let mut om = ObjectModule::new(builder);
    let cells_zeros = layout.cells_size.div_ceil(8);

    // `acmod.state.size.v1 () -> i32`
    let total = total_with_dirty(layout, dirty.map_or(0, <[_]>::len))?;
    if let Some(fields) = dirty {
        emit_dirty(&mut om, layout, fields)?;
    }
    define_export!(
        om,
        STATE_SIZE_SYMBOL,
        vec![],
        vec![AbiParam::new(types::I32)],
        |fb| {
            let value = fb.ins().iconst(types::I32, i64::from(total));
            fb.ins().return_(&[value]);
        }
    )?;

    // New static roots share one linked runtime. Account for lifetime
    // transitions before mutating bytes or freeing instance-owned values.
    let transition = if dirty.is_some() {
        Some(om.declare_function(
            "ac_rt_context_state",
            Linkage::Import,
            &sig(vec![AbiParam::new(types::I64), AbiParam::new(types::I32)], vec![AbiParam::new(types::I32)]),
        ).map_err(|e| MnError::Backend(format!("declare ac_rt_context_state: {e}")))?)
    } else {
        None
    };
    macro_rules! require_owner {
        ($fb:ident, $state:ident, $op:expr) => {
            if let Some(id) = transition {
                let select = om.declare_func_in_func(id, $fb.func);
                let op = $fb.ins().iconst(types::I32, $op);
                let call = $fb.ins().call(select, &[$state, op]);
                let result = $fb.inst_results(call)[0];
                let fail = $fb.create_block();
                let next = $fb.create_block();
                $fb.ins().brif(result, fail, &[], next, &[]);
                $fb.switch_to_block(fail);
                $fb.ins().return_(&[result]);
                $fb.switch_to_block(next);
            }
        };
    }

    // `acmod.state.open.v1 (state) -> i32`: zero the cells, write the header
    // the epoch runtime reads (its queue length starts at 0).
    {
        let header = layout.header_off;
        let fields = [
            (H_MAGIC, EPOCH_MAGIC),
            (H_QLEN, 0),
            (H_QCAP, u64::from(layout.queue_cap)),
            (H_QOFF, u64::from(layout.queue_off)),
            (H_DESC_OFF, u64::from(layout.desc_off)),
            (H_DESC_LEN, u64::from(layout.desc_len)),
            (H_CELLS_SIZE, u64::from(layout.cells_size)),
            (H_CELLS_OFF, u64::from(layout.cells_off)),
        ];
        let desc_off = layout.desc_off;
        // Every owned leaf the root holds is a keep-set entry: a str cell's
        // pair pointer and each record cell's str leaf.
        let desc: Vec<u32> = layout
            .cells
            .iter()
            .flat_map(|c| {
                if c.is_str {
                    vec![c.offset]
                } else {
                    c.str_offsets.clone()
                }
            })
            .collect();
        // A release UI must not trace every string operation to stderr.
        // This is scoped to the linked text runtime, not the host process.
        let trace_ops = if crate::acmod::release::active() {
            Some(
                om.declare_function(
                    crate::console::LANG_TRACE_OPS_SYMBOL,
                    Linkage::Import,
                    &sig(vec![AbiParam::new(types::I32)], vec![]),
                )
                .map_err(|e| MnError::Backend(format!("declare ac_rt_trace_ops: {e}")))?,
            )
        } else {
            None
        };
        // PLAN-1167: a module whose code touches the collections runtime
        // initializes it once here (allocator installed, budgets opened)
        // before any handler runs.
        let collections_init = if needs_collections(module) {
            Some(
                om.declare_function(
                    "mn_coll_init_hosted",
                    Linkage::Import,
                    &sig(
                        vec![AbiParam::new(types::I64), AbiParam::new(types::I64)],
                        vec![AbiParam::new(types::I32)],
                    ),
                )
                .map_err(|e| MnError::Backend(format!("declare mn_coll_init_hosted: {e}")))?,
            )
        } else {
            None
        };
        define_export!(
            om,
            STATE_OPEN_SYMBOL,
            vec![AbiParam::new(types::I64)],
            vec![AbiParam::new(types::I32)],
            |fb| {
                let state = entry_params(&fb)[0];
                require_owner!(fb, state, 1);
                if let Some(trace_id) = trace_ops {
                    let trace = om.declare_func_in_func(trace_id, fb.func);
                    let off = fb.ins().iconst(types::I32, 0);
                    fb.ins().call(trace, &[off]);
                }
                if let Some(init_id) = collections_init {
                    let init_fn = om.declare_func_in_func(init_id, fb.func);
                    let guest = fb.ins().iconst(types::I64, 1 << 20);
                    let managed = fb.ins().iconst(types::I64, 1 << 30);
                    let call = fb.ins().call(init_fn, &[guest, managed]);
                    let st = fb.inst_results(call)[0];
                    let okay = fb.ins().icmp_imm(IntCC::SignedGreaterThanOrEqual, st, 0);
                    let fail = fb.create_block();
                    let cont = fb.create_block();
                    fb.ins().brif(okay, cont, &[], fail, &[]);
                    fb.switch_to_block(fail);
                    fb.seal_block(fail);
                    fb.ins().return_(&[st]);
                    fb.switch_to_block(cont);
                    fb.seal_block(cont);
                }
                let flags = MemFlags::new();
                let zero = fb.ins().iconst(types::I64, 0);
                for off in (layout.total..total).step_by(8) {
                    fb.ins().store(flags, zero, state, off as i32);
                }
                for slot in 0..cells_zeros {
                    let at = fb.ins().iadd_imm(
                        state,
                        i64::from(layout.cells_off) + i64::from(slot) * i64::from(CELL_STRIDE),
                    );
                    fb.ins().store(flags, zero, at, 0);
                }
                for (off, value) in fields {
                    let bits = fb.ins().iconst(types::I64, value as i64);
                    let at = fb.ins().iadd_imm(state, i64::from(off));
                    fb.ins().store(flags, bits, at, 0);
                }
                for (index, cell_off) in desc.iter().enumerate() {
                    let bits = fb.ins().iconst(types::I64, i64::from(*cell_off));
                    let at = fb
                        .ins()
                        .iadd_imm(state, i64::from(desc_off) + (index as i64) * 8);
                    fb.ins().store(flags, bits, at, 0);
                }
                // PLAN-1172: the host region starts unbound and every
                // list snapshot slot empty.
                if layout.host_off != 0 {
                    let host = fb.ins().iadd_imm(state, i64::from(layout.host_off));
                    fb.ins().store(flags, zero, host, 0);
                    fb.ins().store(flags, zero, host, 8);
                }
                if layout.list_count != 0 {
                    let list_offsets: Vec<u32> = layout
                        .cells
                        .iter()
                        .filter(|c| c.is_list)
                        .map(|c| c.offset)
                        .collect();
                    for index in 0..layout.list_count {
                        let entry = fb.ins().iadd_imm(
                            state,
                            i64::from(layout.list_snap_off)
                                + i64::from(index) * i64::from(LIST_SNAP_ENTRY),
                        );
                        fb.ins().store(flags, zero, entry, 0);
                        fb.ins().store(flags, zero, entry, 8);
                        let offset = fb
                            .ins()
                            .iconst(types::I64, i64::from(list_offsets[index as usize]));
                        fb.ins().store(flags, offset, entry, 16);
                    }
                }
                let _ = header;
                let ok = fb.ins().iconst(types::I32, 0);
                fb.ins().return_(&[ok]);
            }
        )?;
    }

    // `acmod.state.release.v1 (state) -> i32`: free every live str cell, then
    // zero the cells and the queue. A second release walks null pointers
    // (uncounted no-ops), so it is idempotent.
    {
        // Every owned leaf the root holds: a `str` cell's pair pointer and
        // each `str` field of a record cell.
        let owned_offsets: Vec<u32> = layout
            .cells
            .iter()
            .flat_map(|c| {
                if c.is_str {
                    vec![c.offset]
                } else {
                    c.str_offsets.clone()
                }
            })
            .collect();
        let free_id = om
            .declare_function(
                "ac_rt_own_free",
                Linkage::Import,
                &sig(vec![AbiParam::new(types::I64)], vec![]),
            )
            .map_err(|e| MnError::Backend(format!("declare ac_rt_own_free: {e}")))?;
        // Static roots also own their list cells. They have a runtime
        // context but need no Wave 2 checkpoint or replacement protocol.
        let drop_list = if (wave2 || transition.is_some())
            && layout.cells.iter().any(|cell| cell.is_list)
        {
            Some(
                om.declare_function(
                    "mn_coll_drop",
                    Linkage::Import,
                    &sig(vec![AbiParam::new(types::I64)], vec![]),
                )
                .map_err(|error| {
                    MnError::Backend(format!("declare state list cleanup: {error}"))
                })?,
            )
        } else {
            None
        };
        let header = layout.header_off;
        define_export!(
            om,
            STATE_RELEASE_SYMBOL,
            vec![AbiParam::new(types::I64)],
            vec![AbiParam::new(types::I32)],
            |fb| {
                let state = entry_params(&fb)[0];
                require_owner!(fb, state, 0);
                let free = om.declare_func_in_func(free_id, fb.func);
                let flags = MemFlags::new();
                for off in &owned_offsets {
                    let at = fb.ins().iadd_imm(state, i64::from(*off));
                    let ptr = fb.ins().load(types::I64, flags, at, 0);
                    fb.ins().call(free, &[ptr]);
                }
                if let Some(drop) = drop_list {
                    let drop = om.declare_func_in_func(drop, fb.func);
                    for cell in layout.cells.iter().filter(|cell| cell.is_list) {
                        let at = fb.ins().iadd_imm(state, i64::from(cell.offset));
                        fb.ins().call(drop, &[at]);
                    }
                }
                let zero = fb.ins().iconst(types::I64, 0);
                for off in (layout.total..total).step_by(8) {
                    fb.ins().store(flags, zero, state, off as i32);
                }
                for slot in 0..cells_zeros {
                    let at = fb.ins().iadd_imm(
                        state,
                        i64::from(layout.cells_off) + i64::from(slot) * i64::from(CELL_STRIDE),
                    );
                    fb.ins().store(flags, zero, at, 0);
                }
                let at = fb.ins().iadd_imm(state, i64::from(header + H_QLEN));
                fb.ins().store(flags, zero, at, 0);
                // PLAN-1172: no table survives the instance.
                if layout.host_off != 0 {
                    let words = 2 + layout.list_count * 3;
                    for index in 0..words {
                        let at = fb
                            .ins()
                            .iadd_imm(state, i64::from(layout.host_off + index * 8));
                        fb.ins().store(flags, zero, at, 0);
                    }
                }
                let ok = fb.ins().iconst(types::I32, 0);
                fb.ins().return_(&[ok]);
            }
        )?;
    }

    if wave2 {
        emit_wave2_checkpoint(&mut om, layout)?;
    }

    // PLAN-1172: `acmod.host.bind.v1 (state, table) -> i32`. The host calls
    // it once per opened instance: the table's shape is checked, then its
    // pointer is written into the root's host region.
    if layout.host_off != 0 {
        let (table_abi, service_count, _) = crate::acmod_host::profile(module).table_contract();
        define_export!(
            om,
            crate::acmod_host::BIND_SYMBOL,
            vec![AbiParam::new(types::I64), AbiParam::new(types::I64)],
            vec![AbiParam::new(types::I32)],
            |fb| {
                let state = entry_params(&fb)[0];
                let table = entry_params(&fb)[1];
                let flags = MemFlags::new();
                let host = fb.ins().iadd_imm(state, i64::from(layout.host_off));
                let fail = fb.create_block();
                fb.append_block_param(fail, types::I32);
                let step = fb.create_block();
                fb.ins().jump(step, &[]);
                fb.switch_to_block(step);
                macro_rules! refuse_unless {
                    ($cond:expr, $code:expr) => {{
                        let next = fb.create_block();
                        let code = fb.ins().iconst(types::I32, i64::from($code));
                        fb.ins().brif($cond, fail, &[code.into()], next, &[]);
                        fb.switch_to_block(next);
                    }};
                }
                // `abi`, `count` and `call` must describe this catalog.
                let abi = fb.ins().load(types::I32, flags, table, 0);
                let wrong_abi = fb
                    .ins()
                    .icmp_imm(IntCC::NotEqual, abi, i64::from(table_abi));
                refuse_unless!(wrong_abi, crate::acmod_host::ST_FRAME);
                let count = fb.ins().load(types::I32, flags, table, 4);
                let wrong_count =
                    fb.ins()
                        .icmp_imm(IntCC::NotEqual, count, i64::from(service_count));
                refuse_unless!(wrong_count, crate::acmod_host::ST_FRAME);
                let call = fb.ins().load(types::I64, flags, table, 16);
                let no_call = fb.ins().icmp_imm(IntCC::Equal, call, 0);
                refuse_unless!(no_call, crate::acmod_host::ST_FRAME);
                // One binding per instance.
                let word = fb.ins().load(types::I32, flags, host, HOST_FLAGS_OFF);
                let is_bound = fb.ins().band_imm(word, i64::from(HOST_FLAG_BOUND));
                let already = fb.ins().icmp_imm(IntCC::NotEqual, is_bound, 0);
                refuse_unless!(already, crate::acmod_host::ST_ALREADY_BOUND);
                fb.ins().store(flags, table, host, HOST_TABLE_OFF);
                let marked = fb.ins().bor_imm(word, i64::from(HOST_FLAG_BOUND));
                fb.ins().store(flags, marked, host, HOST_FLAGS_OFF);
                let ok = fb.ins().iconst(types::I32, 0);
                fb.ins().return_(&[ok]);
                fb.switch_to_block(fail);
                fb.seal_block(fail);
                let code = fb.block_params(fail)[0];
                fb.ins().return_(&[code]);
            }
        )?;
    }

    // One field-read export per cell.
    let has_lists = layout.cells.iter().any(|c| c.is_list);
    let list_runtime = if has_lists {
        let len = om
            .declare_function(
                "mn_coll_list_len",
                Linkage::Import,
                &sig(
                    vec![AbiParam::new(types::I64)],
                    vec![AbiParam::new(types::I32)],
                ),
            )
            .map_err(|e| MnError::Backend(format!("declare mn_coll_list_len: {e}")))?;
        let get = om
            .declare_function(
                "mn_coll_list_get",
                Linkage::Import,
                &sig(
                    vec![
                        AbiParam::new(types::I64),
                        AbiParam::new(types::I64),
                        AbiParam::new(types::I32),
                    ],
                    vec![AbiParam::new(types::I32)],
                ),
            )
            .map_err(|e| MnError::Backend(format!("declare mn_coll_list_get: {e}")))?;
        let copy = om
            .declare_function(
                "mn_coll_str_copy",
                Linkage::Import,
                &sig(
                    vec![
                        AbiParam::new(types::I64),
                        AbiParam::new(types::I32),
                        AbiParam::new(types::I64),
                    ],
                    vec![AbiParam::new(types::I32)],
                ),
            )
            .map_err(|e| MnError::Backend(format!("declare mn_coll_str_copy: {e}")))?;
        let field_get = om
            .declare_function(
                "mn_coll_field_get",
                Linkage::Import,
                &sig(
                    vec![
                        AbiParam::new(types::I64),
                        AbiParam::new(types::I64),
                        AbiParam::new(types::I64),
                    ],
                    vec![AbiParam::new(types::I32)],
                ),
            )
            .map_err(|e| MnError::Backend(format!("declare mn_coll_field_get: {e}")))?;
        let str_len = om
            .declare_function(
                "mn_coll_str_len_bytes",
                Linkage::Import,
                &sig(
                    vec![AbiParam::new(types::I64)],
                    vec![AbiParam::new(types::I32)],
                ),
            )
            .map_err(|e| MnError::Backend(format!("declare mn_coll_str_len_bytes: {e}")))?;
        let drop = om
            .declare_function(
                "mn_coll_drop",
                Linkage::Import,
                &sig(vec![AbiParam::new(types::I64)], vec![]),
            )
            .map_err(|e| MnError::Backend(format!("declare mn_coll_drop: {e}")))?;
        Some((len, get, copy, field_get, str_len, drop))
    } else {
        None
    };
    let option_runtime = if layout.cells.iter().any(|c| c.option_some_disc.is_some()) {
        let disc = om
            .declare_function(
                "mn_coll_variant_disc",
                Linkage::Import,
                &sig(
                    vec![AbiParam::new(types::I64)],
                    vec![AbiParam::new(types::I32)],
                ),
            )
            .map_err(|e| MnError::Backend(format!("declare mn_coll_variant_disc: {e}")))?;
        let project = om
            .declare_function(
                "mn_coll_variant_project",
                Linkage::Import,
                &sig(
                    vec![
                        AbiParam::new(types::I64),
                        AbiParam::new(types::I64),
                        AbiParam::new(types::I64),
                        AbiParam::new(types::I64),
                    ],
                    vec![AbiParam::new(types::I32)],
                ),
            )
            .map_err(|e| MnError::Backend(format!("declare mn_coll_variant_project: {e}")))?;
        Some((disc, project))
    } else {
        None
    };
    // A record element with a nested list field takes the same JSON path.
    let has_dyn_elem = layout.cells.iter().any(|c| {
        c.element.as_ref().is_some_and(|e| {
            matches!(e.kind, ListElemKind::Dyn | ListElemKind::Object)
                || e.fields.iter().any(|f| f.kind == ListElemKind::List)
        })
    });
    let dyn_runtime = if has_dyn_elem {
        let words_bytes = crate::collections_layout::json_words(module)?.bytes();
        let words_id = om
            .declare_data("mn_state_json_words", Linkage::Local, false, false)
            .map_err(|e| MnError::Backend(format!("declare mn_state_json_words: {e}")))?;
        let mut wdesc = cranelift_module::DataDescription::new();
        wdesc.define(words_bytes.into_boxed_slice());
        wdesc.set_align(8);
        om.define_data(words_id, &wdesc)
            .map_err(|e| MnError::Backend(format!("define mn_state_json_words: {e}")))?;

        let table_bytes = crate::collections_layout::json_type_table(module)?;
        let table_len = table_bytes.len() as u32;
        let table_id = om
            .declare_data("mn_state_json_table", Linkage::Local, false, false)
            .map_err(|e| MnError::Backend(format!("declare mn_state_json_table: {e}")))?;
        let mut tdesc = cranelift_module::DataDescription::new();
        tdesc.define(table_bytes.into_boxed_slice());
        tdesc.set_align(8);
        om.define_data(table_id, &tdesc)
            .map_err(|e| MnError::Backend(format!("define mn_state_json_table: {e}")))?;

        let stringify_cell = om
            .declare_function(
                "mn_json_stringify_cell",
                Linkage::Import,
                &sig(
                    vec![
                        AbiParam::new(types::I64),
                        AbiParam::new(types::I64),
                        AbiParam::new(types::I32),
                        AbiParam::new(types::I64),
                        AbiParam::new(types::I64),
                        AbiParam::new(types::I64),
                    ],
                    vec![AbiParam::new(types::I32)],
                ),
            )
            .map_err(|e| MnError::Backend(format!("declare mn_json_stringify_cell: {e}")))?;
        let own_free = om
            .declare_function(
                "ac_rt_own_free",
                Linkage::Import,
                &sig(vec![AbiParam::new(types::I64)], vec![]),
            )
            .map_err(|e| MnError::Backend(format!("declare ac_rt_own_free: {e}")))?;
        Some((words_id, table_id, table_len, stringify_cell, own_free))
    } else {
        None
    };
    let needs_memcpy = has_dyn_elem || layout.cells.iter().any(|c| c.is_str || c.record_size > 0);
    let memcpy_id = if needs_memcpy {
        Some(
            om.declare_function(
                "memcpy",
                Linkage::Import,
                &sig(
                    vec![
                        AbiParam::new(types::I64),
                        AbiParam::new(types::I64),
                        AbiParam::new(types::I64),
                    ],
                    vec![AbiParam::new(types::I64)],
                ),
            )
            .map_err(|e| MnError::Backend(format!("declare memcpy: {e}")))?,
        )
    } else {
        None
    };
    for (ordinal, cell) in layout.cells.iter().enumerate() {
        let symbol = field_entry_symbol(ordinal as u32);
        let offset = cell.offset;
        let is_str = cell.is_str;
        let record_size = cell.record_size;
        let width = cell.width;
        let carrier = cell.carrier;
        define_export!(
            om,
            &symbol,
            vec![
                AbiParam::new(types::I64),
                AbiParam::new(types::I64),
                AbiParam::new(types::I32),
                AbiParam::new(types::I64),
            ],
            vec![AbiParam::new(types::I32)],
            |fb| {
                let params = entry_params(&fb);
                let (state, out, cap, status) = (params[0], params[1], params[2], params[3]);
                let flags = MemFlags::new();
                let at = fb.ins().iadd_imm(state, i64::from(offset));
                if cell.is_list {
                    // PLAN-1167 T-02: a list cell's field frame answers the
                    // element count (i32 at `out`); the bytes come from the
                    // per-element frame.
                    // PLAN-1174: an `Option<T>` cell answers 0 for `None` and
                    // 1 for `Some` by reading its variant discriminant.
                    let bits = fb.ins().load(types::I64, flags, at, 0);
                    let len = if let Some(some_disc) = cell.option_some_disc {
                        let (disc_id, _) =
                            option_runtime.expect("an option cell implies variant imports");
                        let disc_fn = om.declare_func_in_func(disc_id, fb.func);
                        let call = fb.ins().call(disc_fn, &[bits]);
                        let disc = fb.inst_results(call)[0];
                        let okay = fb.ins().icmp_imm(IntCC::SignedGreaterThanOrEqual, disc, 0);
                        let is_some = fb.ins().icmp_imm(IntCC::Equal, disc, i64::from(some_disc));
                        let count = fb.ins().uextend(types::I32, is_some);
                        fb.ins().select(okay, count, disc)
                    } else {
                        let (len_id, ..) =
                            list_runtime.expect("a list cell implies the runtime imports");
                        let len_fn = om.declare_func_in_func(len_id, fb.func);
                        let call = fb.ins().call(len_fn, &[bits]);
                        fb.inst_results(call)[0]
                    };
                    let okay = fb.ins().icmp_imm(IntCC::SignedGreaterThanOrEqual, len, 0);
                    let fail = fb.create_block();
                    let fits = fb.create_block();
                    let short = fb.create_block();
                    let write = fb.create_block();
                    fb.ins().brif(okay, fits, &[], fail, &[]);
                    fb.switch_to_block(fail);
                    fb.ins().store(MemFlags::new(), len, status, 0);
                    let neg = fb.ins().iconst(types::I32, -1);
                    fb.ins().return_(&[neg]);
                    fb.switch_to_block(fits);
                    let enough =
                        fb.ins()
                            .icmp_imm(IntCC::SignedGreaterThanOrEqual, cap, i64::from(4));
                    fb.ins().brif(enough, write, &[], short, &[]);
                    fb.switch_to_block(short);
                    let minus = fb.ins().iconst(types::I32, -4);
                    fb.ins().return_(&[minus]);
                    fb.switch_to_block(write);
                    fb.ins().store(MemFlags::new(), len, out, 0);
                    let written = fb.ins().iconst(types::I32, 4);
                    fb.ins().return_(&[written]);
                } else if record_size > 0 {
                    // A record read-back is its byte image: `>= 0` the
                    // bytes written, capacity short = `-size`.
                    let fits = fb.ins().icmp_imm(
                        IntCC::SignedGreaterThanOrEqual,
                        cap,
                        i64::from(record_size),
                    );
                    let short = fb.create_block();
                    let copy = fb.create_block();
                    fb.ins().brif(fits, copy, &[], short, &[]);
                    fb.switch_to_block(short);
                    let neg = fb.ins().iconst(types::I32, -i64::from(record_size));
                    fb.ins().return_(&[neg]);
                    fb.switch_to_block(copy);
                    let memcpy = memcpy_id
                        .map(|id| om.declare_func_in_func(id, fb.func))
                        .expect("a record cell implies the byte copier");
                    let size64 = fb.ins().iconst(types::I64, i64::from(record_size));
                    fb.ins().call(memcpy, &[out, at, size64]);
                    let written = fb.ins().iconst(types::I32, i64::from(record_size));
                    fb.ins().return_(&[written]);
                } else if is_str {
                    let ptr = fb.ins().load(types::I64, flags, at, 0);
                    let len = fb.ins().load(types::I32, flags, at, 8);
                    let empty = fb.ins().icmp_imm(IntCC::Equal, len, 0);
                    let zero_ret = fb.create_block();
                    let after = fb.create_block();
                    fb.ins().brif(empty, zero_ret, &[], after, &[]);
                    fb.switch_to_block(zero_ret);
                    let z = fb.ins().iconst(types::I32, 0);
                    fb.ins().return_(&[z]);
                    fb.switch_to_block(after);
                    let fits = fb.ins().icmp(IntCC::SignedGreaterThanOrEqual, cap, len);
                    let short = fb.create_block();
                    let copy = fb.create_block();
                    fb.ins().brif(fits, copy, &[], short, &[]);
                    // Capacity short: return -len with status 0 (Design 65 §3.2).
                    fb.switch_to_block(short);
                    let neg = fb.ins().ineg(len);
                    fb.ins().return_(&[neg]);
                    fb.switch_to_block(copy);
                    let memcpy = memcpy_id
                        .map(|id| om.declare_func_in_func(id, fb.func))
                        .expect("a str cell implies the byte copier");
                    let len64 = fb.ins().uextend(types::I64, len);
                    fb.ins().call(memcpy, &[out, ptr, len64]);
                    fb.ins().return_(&[len]);
                } else {
                    let carrier = carrier.expect("a scalar cell has a carrier");
                    let value = fb.ins().load(carrier, flags, at, 0);
                    let enough =
                        fb.ins()
                            .icmp_imm(IntCC::SignedGreaterThanOrEqual, cap, i64::from(width));
                    let fits = fb.create_block();
                    let too_small = fb.create_block();
                    fb.ins().brif(enough, fits, &[], too_small, &[]);
                    fb.switch_to_block(too_small);
                    let code = fb
                        .ins()
                        .iconst(types::I32, i64::from(FIELD_CAPACITY_STATUS));
                    fb.ins().store(MemFlags::new(), code, status, 0);
                    let zero = fb.ins().iconst(types::I32, 0);
                    fb.ins().return_(&[zero]);
                    fb.switch_to_block(fits);
                    fb.ins().store(flags, value, out, 0);
                    let written = fb.ins().iconst(types::I32, i64::from(width));
                    fb.ins().return_(&[written]);
                }
            }
        )?;
    }

    // PLAN-1190: serialized host read-back frame per record state cell
    // (`record_size` raw image followed by each `str` field as
    // `(u32 LE length, UTF-8 bytes)` in declaration order). `acmod.field.*`
    // stays unchanged for raw-image consumers.
    for (ordinal, cell) in layout.cells.iter().enumerate() {
        let Some(record) = cell.record.clone() else {
            continue;
        };
        let symbol = record_entry_symbol(ordinal as u32);
        let offset = cell.offset;
        let record_size = record.record_size;
        define_export!(
            om,
            &symbol,
            vec![
                AbiParam::new(types::I64),
                AbiParam::new(types::I64),
                AbiParam::new(types::I32),
                AbiParam::new(types::I64),
            ],
            vec![AbiParam::new(types::I32)],
            |fb| {
                let params = entry_params(&fb);
                let (state, out, cap, _status) = (params[0], params[1], params[2], params[3]);
                let flags = MemFlags::new();
                let at = fb.ins().iadd_imm(state, i64::from(offset));
                let mut total = fb.ins().iconst(types::I32, i64::from(record_size));
                for field in &record.fields {
                    if field.kind != ListElemKind::Str {
                        continue;
                    }
                    let field_at = fb.ins().iadd_imm(at, i64::from(field.offset));
                    let len = fb.ins().load(types::I32, flags, field_at, 8);
                    total = fb.ins().iadd(total, len);
                    total = fb.ins().iadd_imm(total, 4);
                }
                let enough = fb.ins().icmp(IntCC::SignedGreaterThanOrEqual, cap, total);
                let fits = fb.create_block();
                let short = fb.create_block();
                fb.ins().brif(enough, fits, &[], short, &[]);
                fb.switch_to_block(short);
                fb.seal_block(short);
                let need = fb.ins().ineg(total);
                fb.ins().return_(&[need]);
                fb.switch_to_block(fits);
                fb.seal_block(fits);
                let memcpy = memcpy_id
                    .map(|id| om.declare_func_in_func(id, fb.func))
                    .expect("a record cell implies the byte copier");
                let size64 = fb.ins().iconst(types::I64, i64::from(record_size));
                fb.ins().call(memcpy, &[out, at, size64]);
                let mut cursor = fb.ins().iconst(types::I32, i64::from(record_size));
                for field in &record.fields {
                    if field.kind != ListElemKind::Str {
                        continue;
                    }
                    let field_at = fb.ins().iadd_imm(at, i64::from(field.offset));
                    let ptr = fb.ins().load(types::I64, flags, field_at, 0);
                    let len = fb.ins().load(types::I32, flags, field_at, 8);
                    let wide = fb.ins().uextend(types::I64, cursor);
                    let at_cursor = fb.ins().iadd(out, wide);
                    fb.ins().store(flags, len, at_cursor, 0);
                    let after = fb.ins().iadd_imm(at_cursor, 4);
                    let non_empty = fb.ins().icmp_imm(IntCC::SignedGreaterThan, len, 0);
                    let do_copy = fb.create_block();
                    let done = fb.create_block();
                    fb.ins().brif(non_empty, do_copy, &[], done, &[]);
                    fb.switch_to_block(do_copy);
                    fb.seal_block(do_copy);
                    let len64 = fb.ins().uextend(types::I64, len);
                    fb.ins().call(memcpy, &[after, ptr, len64]);
                    fb.ins().jump(done, &[]);
                    fb.switch_to_block(done);
                    fb.seal_block(done);
                    cursor = fb.ins().iadd(cursor, len);
                    cursor = fb.ins().iadd_imm(cursor, 4);
                }
                fb.ins().return_(&[total]);
            }
        )?;
    }

    // PLAN-1167 T-02: one per-element frame per list cell. Scalar elements
    // answer their machine word, `str` elements copy the owned text node's
    // bytes (short buffer = `-len`, status 0); record elements wait for the
    // host value model and refuse by status.
    for (ordinal, cell) in layout.cells.iter().enumerate() {
        let Some(element) = cell.element.clone() else {
            continue;
        };
        let symbol = list_elem_symbol(ordinal as u32);
        let offset = cell.offset;
        let (_, get_id, copy_id, field_get_id, str_len_id, drop_id) =
            list_runtime.expect("a list cell implies the runtime");
        define_export!(
            om,
            &symbol,
            vec![
                AbiParam::new(types::I64),
                AbiParam::new(types::I32),
                AbiParam::new(types::I64),
                AbiParam::new(types::I32),
                AbiParam::new(types::I64),
            ],
            vec![AbiParam::new(types::I32)],
            |fb| {
                let params = entry_params(&fb);
                let (state, index, out, cap, status) =
                    (params[0], params[1], params[2], params[3], params[4]);
                let flags = MemFlags::new();
                let at = fb.ins().iadd_imm(state, i64::from(offset));
                let bits = fb.ins().load(types::I64, flags, at, 0);
                let scratch =
                    fb.create_sized_stack_slot(cranelift_codegen::ir::StackSlotData::new(
                        cranelift_codegen::ir::StackSlotKind::ExplicitSlot,
                        16,
                        3,
                    ));
                let scratch_addr = fb.ins().stack_addr(types::I64, scratch, 0);
                // Both list_get and variant_project commit over the previous
                // owner. This is fresh stack storage, initially empty.
                let empty = fb.ins().iconst(types::I64, 0);
                fb.ins().store(flags, empty, scratch_addr, 0);
                fb.ins().store(flags, empty, scratch_addr, 8);
                let runtime_status = if let Some(some_disc) = cell.option_some_disc {
                    // PLAN-1174: Option<T> only has element 0 (when `Some`);
                    // out-of-range index returns a negative status cleanly.
                    let idx_zero = fb.ins().icmp_imm(IntCC::Equal, index, 0);
                    let bad_idx = fb.create_block();
                    let do_proj = fb.create_block();
                    fb.ins().brif(idx_zero, do_proj, &[], bad_idx, &[]);
                    fb.switch_to_block(bad_idx);
                    let oob = fb.ins().iconst(types::I32, -1);
                    fb.ins().store(flags, oob, status, 0);
                    fb.ins().return_(&[oob]);
                    fb.switch_to_block(do_proj);
                    let (_, proj_id) =
                        option_runtime.expect("an option cell implies variant imports");
                    let proj = om.declare_func_in_func(proj_id, fb.func);
                    let disc_val = fb.ins().iconst(types::I64, i64::from(some_disc));
                    let zero64 = fb.ins().iconst(types::I64, 0);
                    let call = fb
                        .ins()
                        .call(proj, &[scratch_addr, bits, disc_val, zero64]);
                    fb.inst_results(call)[0]
                } else {
                    let get = om.declare_func_in_func(get_id, fb.func);
                    let call = fb.ins().call(get, &[scratch_addr, bits, index]);
                    fb.inst_results(call)[0]
                };
                let okay = fb
                    .ins()
                    .icmp_imm(IntCC::SignedGreaterThanOrEqual, runtime_status, 0);
                let fail = fb.create_block();
                let elem = fb.create_block();
                fb.ins().brif(okay, elem, &[], fail, &[]);
                fb.switch_to_block(fail);
                fb.ins().store(flags, runtime_status, status, 0);
                let neg = fb.ins().iconst(types::I32, -1);
                fb.ins().return_(&[neg]);
                fb.switch_to_block(elem);
                match element.kind {
                    ListElemKind::Scalar => {
                        let width = element.width;
                        let value = fb.ins().load(types::I64, flags, scratch_addr, 0);
                        let enough = fb.ins().icmp_imm(
                            IntCC::SignedGreaterThanOrEqual,
                            cap,
                            i64::from(width),
                        );
                        let fits = fb.create_block();
                        let short = fb.create_block();
                        fb.ins().brif(enough, fits, &[], short, &[]);
                        fb.switch_to_block(short);
                        let need = fb.ins().iconst(types::I32, -i64::from(width));
                        fb.ins().return_(&[need]);
                        fb.switch_to_block(fits);
                        if width == 4 {
                            let narrow = fb.ins().ireduce(types::I32, value);
                            fb.ins().store(flags, narrow, out, 0);
                        } else {
                            fb.ins().store(flags, value, out, 0);
                        }
                        let written = fb.ins().iconst(types::I32, i64::from(width));
                        fb.ins().return_(&[written]);
                    }
                    ListElemKind::Str => {
                        let node = fb.ins().load(types::I64, flags, scratch_addr, 0);
                        let copy = om.declare_func_in_func(copy_id, fb.func);
                        let call = fb.ins().call(copy, &[out, cap, node]);
                        let answer = fb.inst_results(call)[0];
                        let drop_fn = om.declare_func_in_func(drop_id, fb.func);
                        fb.ins().call(drop_fn, &[scratch_addr]);
                        // A short buffer already answers `-len` (status 0).
                        fb.ins().return_(&[answer]);
                    }
                    ListElemKind::Record => {
                        // PLAN-1167 T-02b: field-by-field read-back. Every
                        // field Cell is fetched first (zeroed beforehand so a
                        // failure path can drop it safely), `str` leaves
                        // answer their byte length, and the packed answer is
                        // `record_size` bytes of scalars at their MIR offsets
                        // followed by each `str` as (u32 LE length, bytes).
                        let node = fb.ins().load(types::I64, flags, scratch_addr, 0);
                        let field_get = om.declare_func_in_func(field_get_id, fb.func);
                        let str_len = om.declare_func_in_func(str_len_id, fb.func);
                        let text_copy = om.declare_func_in_func(copy_id, fb.func);
                        let drop_fn = om.declare_func_in_func(drop_id, fb.func);
                        let fail = fb.create_block();
                        fb.append_block_param(fail, types::I32);
                        let mut cells: Vec<(cranelift_codegen::ir::StackSlot, Value)> =
                            Vec::with_capacity(element.fields.len());
                        for _ in &element.fields {
                            let slot = fb.create_sized_stack_slot(
                                cranelift_codegen::ir::StackSlotData::new(
                                    cranelift_codegen::ir::StackSlotKind::ExplicitSlot,
                                    16,
                                    3,
                                ),
                            );
                            let addr = fb.ins().stack_addr(types::I64, slot, 0);
                            let zero = fb.ins().iconst(types::I64, 0);
                            fb.ins().store(flags, zero, addr, 0);
                            fb.ins().store(flags, zero, addr, 8);
                            cells.push((slot, addr));
                        }
                        // Each trailing field keeps its length (and a nested
                        // list its JSON buffer) in a slot.
                        let mut lens: Vec<Option<(cranelift_codegen::ir::StackSlot, Option<cranelift_codegen::ir::StackSlot>)>> =
                            Vec::with_capacity(element.fields.len());
                        let json = element.fields.iter().any(|f| f.kind == ListElemKind::List);
                        fn slot(
                            fb: &mut cranelift_frontend::FunctionBuilder,
                            size: u32,
                        ) -> cranelift_codegen::ir::StackSlot {
                            fb.create_sized_stack_slot(
                                cranelift_codegen::ir::StackSlotData::new(
                                    cranelift_codegen::ir::StackSlotKind::ExplicitSlot,
                                    size,
                                    3,
                                ),
                            )
                        }
                        for field in &element.fields {
                            match field.kind {
                                ListElemKind::Str => lens.push(Some((slot(&mut fb, 4), None))),
                                ListElemKind::List => {
                                    lens.push(Some((slot(&mut fb, 4), Some(slot(&mut fb, 8)))))
                                }
                                _ => lens.push(None),
                            }
                        }
                        let own_free_fn = json.then(|| {
                            let (_, _, _, _, own_free_id) = dyn_runtime.expect("json imports");
                            om.declare_func_in_func(own_free_id, fb.func)
                        });
                        // A nested list's JSON buffer starts unallocated so
                        // every exit can release it unconditionally.
                        for (len_slot, ptr_slot) in lens.iter().flatten() {
                            if let Some(ptr_slot) = ptr_slot {
                                let at_ptr = fb.ins().stack_addr(types::I64, *ptr_slot, 0);
                                let at_len = fb.ins().stack_addr(types::I64, *len_slot, 0);
                                let zero = fb.ins().iconst(types::I64, 0);
                                let zero32 = fb.ins().iconst(types::I32, 0);
                                fb.ins().store(flags, zero, at_ptr, 0);
                                fb.ins().store(flags, zero32, at_len, 0);
                            }
                        }
                        // Release the element owner as well as its independent
                        // field owners on success, sizing probes and failure.
                        macro_rules! release_record {
                            () => {
                                fb.ins().call(drop_fn, &[scratch_addr]);
                                if let Some(own_free_fn) = own_free_fn {
                                    for (_, ptr_slot) in lens.iter().flatten() {
                                        if let Some(ptr_slot) = ptr_slot {
                                            let at_ptr =
                                                fb.ins().stack_addr(types::I64, *ptr_slot, 0);
                                            let buf = fb.ins().load(types::I64, flags, at_ptr, 0);
                                            let held = fb.ins().icmp_imm(IntCC::NotEqual, buf, 0);
                                            let free = fb.create_block();
                                            let done = fb.create_block();
                                            fb.ins().brif(held, free, &[], done, &[]);
                                            fb.switch_to_block(free);
                                            fb.ins().call(own_free_fn, &[buf]);
                                            fb.ins().jump(done, &[]);
                                            fb.switch_to_block(done);
                                            fb.seal_block(done);
                                            let zero = fb.ins().iconst(types::I64, 0);
                                            fb.ins().store(flags, zero, at_ptr, 0);
                                        }
                                    }
                                }
                            };
                        }
                        for (index, (_, addr)) in cells.iter().enumerate() {
                            let at_index = fb.ins().iconst(types::I64, index as i64);
                            let call = fb.ins().call(field_get, &[*addr, node, at_index]);
                            let answer = fb.inst_results(call)[0];
                            let bad = fb.ins().icmp_imm(IntCC::SignedLessThan, answer, 0);
                            let cont = fb.create_block();
                            fb.ins().brif(bad, fail, &[answer.into()], cont, &[]);
                            fb.switch_to_block(cont);
                            fb.seal_block(cont);
                            match element.fields[index].kind {
                                ListElemKind::Str => {
                                    let slot = lens[index].expect("str field keeps a length slot").0;
                                    let text = fb.ins().load(types::I64, flags, *addr, 0);
                                    let len_call = fb.ins().call(str_len, &[text]);
                                    let len = fb.inst_results(len_call)[0];
                                    let bad_len = fb.ins().icmp_imm(IntCC::SignedLessThan, len, 0);
                                    let next = fb.create_block();
                                    fb.ins().brif(bad_len, fail, &[len.into()], next, &[]);
                                    fb.switch_to_block(next);
                                    fb.seal_block(next);
                                    let at_len = fb.ins().stack_addr(types::I64, slot, 0);
                                    fb.ins().store(flags, len, at_len, 0);
                                }
                                ListElemKind::List => {
                                    // PLAN-1190: serialize the nested list
                                    // cell as JSON; the buffer is released on
                                    // every exit of this frame.
                                    let (len_slot, ptr_slot) =
                                        lens[index].expect("list field keeps its buffer slots");
                                    let ptr_slot = ptr_slot.expect("list field keeps a buffer slot");
                                    let (_, _, _, stringify_id, _) =
                                        dyn_runtime.expect("a nested list field implies json stringify imports");
                                    let stringify_fn = om.declare_func_in_func(stringify_id, fb.func);
                                    let (words_id, table_id, table_len, _, _) =
                                        dyn_runtime.expect("json imports");
                                    let words_gv = om.declare_data_in_func(words_id, fb.func);
                                    let words_addr = fb.ins().symbol_value(types::I64, words_gv);
                                    let table_gv = om.declare_data_in_func(table_id, fb.func);
                                    let table_addr = fb.ins().symbol_value(types::I64, table_gv);
                                    let table_len_v =
                                        fb.ins().iconst(types::I32, i64::from(table_len));
                                    let out_ptr = fb.ins().stack_addr(types::I64, ptr_slot, 0);
                                    let out_len = fb.ins().stack_addr(types::I64, len_slot, 0);
                                    let call = fb.ins().call(
                                        stringify_fn,
                                        &[*addr, table_addr, table_len_v, out_ptr, out_len, words_addr],
                                    );
                                    let st = fb.inst_results(call)[0];
                                    let bad = fb.ins().icmp_imm(IntCC::SignedLessThan, st, 0);
                                    let next = fb.create_block();
                                    fb.ins().brif(bad, fail, &[st.into()], next, &[]);
                                    fb.switch_to_block(next);
                                    fb.seal_block(next);
                                }
                                _ => {}
                            }
                        }
                        // `needed = record_size + Σ (4 + len)` over the `str`
                        // and nested-list trailing fields, declaration order.
                        let mut total = fb.ins().iconst(types::I32, i64::from(element.record_size));
                        for (len_slot, _) in lens.iter().flatten() {
                            let at_len = fb.ins().stack_addr(types::I64, *len_slot, 0);
                            let len = fb.ins().load(types::I32, flags, at_len, 0);
                            total = fb.ins().iadd(total, len);
                            total = fb.ins().iadd_imm(total, 4);
                        }
                        let enough = fb.ins().icmp(IntCC::SignedGreaterThanOrEqual, cap, total);
                        let fits = fb.create_block();
                        let short = fb.create_block();
                        fb.ins().brif(enough, fits, &[], short, &[]);
                        fb.switch_to_block(short);
                        fb.seal_block(short);
                        let need = fb.ins().ineg(total);
                        release_record!();
                        for (_, addr) in &cells {
                            fb.ins().call(drop_fn, &[*addr]);
                        }
                        fb.ins().return_(&[need]);
                        fb.switch_to_block(fits);
                        fb.seal_block(fits);
                        // Scalars land in the record image at their offsets.
                        for ((_, addr), field) in cells.iter().zip(element.fields.iter()) {
                            if field.kind != ListElemKind::Scalar {
                                continue;
                            }
                            let word = fb.ins().load(types::I64, flags, *addr, 0);
                            let at_field = fb.ins().iadd_imm(out, i64::from(field.offset));
                            if field.width == 4 {
                                let narrow = fb.ins().ireduce(types::I32, word);
                                fb.ins().store(flags, narrow, at_field, 0);
                            } else {
                                fb.ins().store(flags, word, at_field, 0);
                            }
                        }
                        // Then each `str` as (u32 LE length, bytes) and each
                        // nested list as (u32 LE length, JSON UTF-8 bytes).
                        let memcpy_fn = json.then(|| {
                            om.declare_func_in_func(memcpy_id.expect("json field implies memcpy"), fb.func)
                        });
                        let mut cursor =
                            fb.ins().iconst(types::I32, i64::from(element.record_size));
                        for (((_, addr), slots), field) in
                            cells.iter().zip(lens.iter()).zip(element.fields.iter())
                        {
                            let Some((len_slot, ptr_slot)) = slots else { continue };
                            let (len, source) = match field.kind {
                                ListElemKind::Str => {
                                    let text = fb.ins().load(types::I64, flags, *addr, 0);
                                    let at_len = fb.ins().stack_addr(types::I64, *len_slot, 0);
                                    (fb.ins().load(types::I32, flags, at_len, 0), text)
                                }
                                ListElemKind::List => {
                                    let ptr_slot = ptr_slot.expect("list field keeps a buffer slot");
                                    let at_ptr = fb.ins().stack_addr(types::I64, ptr_slot, 0);
                                    let at_len = fb.ins().stack_addr(types::I64, *len_slot, 0);
                                    (fb.ins().load(types::I32, flags, at_len, 0), fb.ins().load(types::I64, flags, at_ptr, 0))
                                }
                                _ => continue,
                            };
                            let wide = fb.ins().uextend(types::I64, cursor);
                            let at_cursor = fb.ins().iadd(out, wide);
                            fb.ins().store(flags, len, at_cursor, 0);
                            let after = fb.ins().iadd_imm(at_cursor, 4);
                            if field.kind == ListElemKind::Str {
                                fb.ins().call(text_copy, &[after, len, source]);
                            } else {
                                let non_empty = fb.ins().icmp_imm(IntCC::SignedGreaterThan, len, 0);
                                let do_copy = fb.create_block();
                                let done = fb.create_block();
                                fb.ins().brif(non_empty, do_copy, &[], done, &[]);
                                fb.switch_to_block(do_copy);
                                let len64 = fb.ins().uextend(types::I64, len);
                                fb.ins().call(memcpy_fn.expect("json field implies memcpy"), &[after, source, len64]);
                                fb.ins().jump(done, &[]);
                                fb.switch_to_block(done);
                                fb.seal_block(done);
                            }
                            cursor = fb.ins().iadd(cursor, len);
                            cursor = fb.ins().iadd_imm(cursor, 4);
                        }
                        release_record!();
                        for (_, addr) in &cells {
                            fb.ins().call(drop_fn, &[*addr]);
                        }
                        fb.ins().return_(&[total]);
                        // The failure arm: report the runtime word, release
                        // every fetched field Cell, answer -1.
                        fb.switch_to_block(fail);
                        fb.seal_block(fail);
                        let code = fb.block_params(fail)[0];
                        fb.ins().store(flags, code, status, 0);
                        release_record!();
                        for (_, addr) in &cells {
                            fb.ins().call(drop_fn, &[*addr]);
                        }
                        let neg = fb.ins().iconst(types::I32, -1);
                        fb.ins().return_(&[neg]);
                    }
                    // A nested list is only a record field kind, never an
                    // element; an element frame never reaches this arm.
                    ListElemKind::List => {
                        let neg = fb.ins().iconst(types::I32, -1);
                        fb.ins().return_(&[neg]);
                    }
                    // PLAN-1175 (V-01, D-1097-24): serialize `Dyn`/`Object`
                    // elements as JSON UTF-8 through `mn_json_stringify_cell`,
                    // honoring the standard short-buffer `-len` probe and
                    // returning negative status on bad/unsupported descriptors.
                    ListElemKind::Dyn | ListElemKind::Object => {
                        let (words_id, table_id, table_len, stringify_id, own_free_id) =
                            dyn_runtime.expect("dyn element implies json stringify imports");
                        let stringify_fn = om.declare_func_in_func(stringify_id, fb.func);
                        let own_free_fn = om.declare_func_in_func(own_free_id, fb.func);
                        let drop_fn = om.declare_func_in_func(drop_id, fb.func);
                        let memcpy_fn = om.declare_func_in_func(
                            memcpy_id.expect("dyn element implies memcpy"),
                            fb.func,
                        );
                        let words_gv = om.declare_data_in_func(words_id, fb.func);
                        let words_addr = fb.ins().symbol_value(types::I64, words_gv);
                        let table_gv = om.declare_data_in_func(table_id, fb.func);
                        let table_addr = fb.ins().symbol_value(types::I64, table_gv);
                        let table_len_v = fb.ins().iconst(types::I32, i64::from(table_len));
                        let ptr_slot = fb.create_sized_stack_slot(
                            cranelift_codegen::ir::StackSlotData::new(
                                cranelift_codegen::ir::StackSlotKind::ExplicitSlot,
                                8,
                                3,
                            ),
                        );
                        let len_slot = fb.create_sized_stack_slot(
                            cranelift_codegen::ir::StackSlotData::new(
                                cranelift_codegen::ir::StackSlotKind::ExplicitSlot,
                                4,
                                2,
                            ),
                        );
                        let out_ptr = fb.ins().stack_addr(types::I64, ptr_slot, 0);
                        let out_len = fb.ins().stack_addr(types::I64, len_slot, 0);
                        let zero64 = fb.ins().iconst(types::I64, 0);
                        let zero32 = fb.ins().iconst(types::I32, 0);
                        fb.ins().store(flags, zero64, out_ptr, 0);
                        fb.ins().store(flags, zero32, out_len, 0);
                        let call = fb.ins().call(
                            stringify_fn,
                            &[
                                scratch_addr,
                                table_addr,
                                table_len_v,
                                out_ptr,
                                out_len,
                                words_addr,
                            ],
                        );
                        let st = fb.inst_results(call)[0];
                        fb.ins().call(drop_fn, &[scratch_addr]);
                        let ok = fb.ins().icmp_imm(IntCC::SignedGreaterThanOrEqual, st, 0);
                        let err_blk = fb.create_block();
                        let got_blk = fb.create_block();
                        fb.ins().brif(ok, got_blk, &[], err_blk, &[]);
                        fb.switch_to_block(err_blk);
                        fb.ins().store(flags, st, status, 0);
                        let neg = fb.ins().iconst(types::I32, -1);
                        fb.ins().return_(&[neg]);
                        fb.switch_to_block(got_blk);
                        let buf_ptr = fb.ins().load(types::I64, flags, out_ptr, 0);
                        let buf_len = fb.ins().load(types::I32, flags, out_len, 0);
                        let fits = fb.ins().icmp(IntCC::SignedGreaterThanOrEqual, cap, buf_len);
                        let short_blk = fb.create_block();
                        let copy_blk = fb.create_block();
                        fb.ins().brif(fits, copy_blk, &[], short_blk, &[]);
                        fb.switch_to_block(short_blk);
                        fb.ins().call(own_free_fn, &[buf_ptr]);
                        let need = fb.ins().ineg(buf_len);
                        fb.ins().return_(&[need]);
                        fb.switch_to_block(copy_blk);
                        let non_empty = fb.ins().icmp_imm(IntCC::SignedGreaterThan, buf_len, 0);
                        let do_copy = fb.create_block();
                        let done_blk = fb.create_block();
                        fb.ins().brif(non_empty, do_copy, &[], done_blk, &[]);
                        fb.switch_to_block(do_copy);
                        let len64 = fb.ins().uextend(types::I64, buf_len);
                        fb.ins().call(memcpy_fn, &[out, buf_ptr, len64]);
                        fb.ins().jump(done_blk, &[]);
                        fb.switch_to_block(done_blk);
                        fb.ins().call(own_free_fn, &[buf_ptr]);
                        fb.ins().return_(&[buf_len]);
                    }
                }
            }
        )?;
    }

    om.finish()
        .emit()
        .map_err(|e| MnError::Backend(format!("emit state support: {e}")))
}

/// PLAN-1172: what an entry's transaction needs beyond the text epoch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EntryHost {
    /// Record field changes at committed static-root transaction boundaries.
    pub observe: bool,
    /// The host opens and binds an AGE asset root before this init wrapper.
    pub bind_before_init: bool,
    /// The body can reach a pending host call (it may answer `SUSPENDED`).
    pub suspend: bool,
    /// The root has list cells that must be rolled back on failure.
    pub lists: bool,
    /// Suspend-capable and the body can call `storage.set`: stage it.
    pub storage: bool,
    /// Append `(context, check)` to the exported frame. The check receives
    /// `(context, state)` once the body has succeeded, before commit.
    pub candidate: bool,
    /// A graphics-only Tick opens the epoch around the callback itself.
    pub candidate_only: bool,
}

/// Emit the host-visible entry `wrapper` around the MIR function `target`.
///
/// Frame: `(state, payload…) -> i32`. The wrapper opens the epoch (for
/// `init` it writes the root header first), calls the body, and closes the
/// epoch: a negative body status rolls back and is returned as-is; a clean
/// body commits, and a poisoned commit (`ERR_QUEUE_FULL`) rolls back and
/// returns that status. The body's own `i32` result is its status word — a
/// non-negative result is a success and the wrapper returns 0.
///
/// PLAN-1172: a suspend-capable entry also opens the list snapshot and the
/// PLAN-1190: wire schema for a root-mode handler whose single MIR parameter is
/// a `MirType::Record` (e.g. `DirectoryListed(listing DirListing)`). The
/// exported transaction wrapper takes `(root: i64, wire_ptr: i64, wire_len: i32)
/// -> i32`, decodes the lossless binary wire buffer into a stack-allocated
/// record + collections list nodes inside the transaction epoch, and passes the
/// record address to the handler.
#[derive(Clone, Debug)]
pub struct RecordParamSpec {
    pub record_size: u32,
    pub is_view: bool,
    pub fields: Vec<RecordParamField>,
}

#[derive(Clone, Debug)]
pub struct RecordParamField {
    pub name: String,
    pub offset: u32,
    pub kind: RecordParamFieldKind,
}

#[derive(Clone, Debug)]
pub enum RecordParamFieldKind {
    Scalar {
        width: u32,
        type_name: &'static str,
    },
    Str,
    List {
        list_desc: [u64; 4],
        elem: RecordParamListElem,
    },
}

#[derive(Clone, Debug)]
pub enum RecordParamListElem {
    Scalar {
        width: u32,
        type_name: &'static str,
    },
    Str,
    Record {
        desc: [u64; 4],
        fields: Vec<RecordParamLeafField>,
    },
}

#[derive(Clone, Debug)]
pub struct RecordParamLeafField {
    pub name: String,
    pub width: u32,
    pub is_str: bool,
    pub type_name: &'static str,
}

fn scalar_wire_spec(ty: &MirType) -> Option<(u32, &'static str)> {
    match ty {
        MirType::Bool => Some((4, "bool")),
        MirType::I32 => Some((4, "int")),
        MirType::F32 => Some((4, "float")),
        MirType::I64 => Some((8, "i64")),
        MirType::U64 => Some((8, "u64")),
        MirType::F64 => Some((8, "f64")),
        _ => None,
    }
}

/// Inspect a handler function's signature: if it takes exactly one
/// `MirType::Record` parameter composed of scalars, `Str`, and
/// `List<Scalar | Str | FlatRecord>`, return its binary wire spec.
pub fn record_param_spec(
    module: &MirModule,
    sig_ty: u32,
) -> Result<Option<RecordParamSpec>, MnError> {
    let Some(MirType::Fn(fn_sig)) = module.types.get(sig_ty as usize) else {
        return Ok(None);
    };
    if fn_sig.params.len() != 1 {
        return Ok(None);
    }
    let param_ty = fn_sig.params[0];
    let (r, is_view) = match module.types.get(param_ty as usize) {
        Some(MirType::Record(r)) => (r, false),
        Some(MirType::RecordView(r)) => (r, true),
        _ => return Ok(None),
    };
    let mut cache = std::collections::BTreeMap::new();
    let rec_layout = crate::layout::record_layout(module, param_ty, r, &mut cache)
        .map_err(|e| MnError::Backend(format!("record param layout: {e:?}")))?;
    let descs = crate::collections_layout::descriptors(module)?;
    let mut fields = Vec::with_capacity(r.fields.len());
    let Ok(leaves) = record_leaves(module, param_ty) else {
        return Ok(None);
    };
    for (name, leaf, offset) in leaves {
        let Some(ft) = module.types.get(leaf as usize) else {
            return Ok(None);
        };
        let kind = if let Some((width, type_name)) = scalar_wire_spec(ft) {
            RecordParamFieldKind::Scalar { width, type_name }
        } else if matches!(ft, MirType::Str | MirType::StrView) {
            RecordParamFieldKind::Str
        } else if let MirType::List(l) = ft {
            let list_desc = descs[leaf as usize].words();
            let Some(et) = module.types.get(l.elem as usize) else {
                return Ok(None);
            };
            let elem = if let Some((width, type_name)) = scalar_wire_spec(et) {
                RecordParamListElem::Scalar { width, type_name }
            } else if matches!(et, MirType::Str | MirType::StrView) {
                RecordParamListElem::Str
            } else if let MirType::Record(er) = et {
                let mut leaf_fields = Vec::with_capacity(er.fields.len());
                for ef in &er.fields {
                    let Some(eft) = module.types.get(ef.ty as usize) else {
                        return Ok(None);
                    };
                    if let Some((width, type_name)) = scalar_wire_spec(eft) {
                        leaf_fields.push(RecordParamLeafField {
                            name: ef.name.clone(),
                            width,
                            is_str: false,
                            type_name,
                        });
                    } else if matches!(eft, MirType::Str | MirType::StrView) {
                        leaf_fields.push(RecordParamLeafField {
                            name: ef.name.clone(),
                            width: 0,
                            is_str: true,
                            type_name: "str",
                        });
                    } else {
                        return Ok(None);
                    }
                }
                RecordParamListElem::Record {
                    desc: descs[l.elem as usize].words(),
                    fields: leaf_fields,
                }
            } else {
                return Ok(None);
            };
            RecordParamFieldKind::List { list_desc, elem }
        } else {
            return Ok(None);
        };
        fields.push(RecordParamField {
            name,
            offset,
            kind,
        });
    }
    Ok(Some(RecordParamSpec {
        record_size: rec_layout.size as u32,
        is_view,
        fields,
    }))
}

impl RecordParamSpec {
    pub fn receipt_json(&self) -> String {
        let mut items = Vec::with_capacity(self.fields.len());
        for f in &self.fields {
            let entry = match &f.kind {
                RecordParamFieldKind::Scalar { width, type_name } => format!(
                    "{{\"name\": {}, \"kind\": \"scalar\", \"type\": \"{}\", \"width\": {}}}",
                    json_str(&f.name),
                    type_name,
                    width
                ),
                RecordParamFieldKind::Str => format!(
                    "{{\"name\": {}, \"kind\": \"str\", \"type\": \"str\", \"width\": 0}}",
                    json_str(&f.name)
                ),
                RecordParamFieldKind::List { elem, .. } => match elem {
                    RecordParamListElem::Scalar { width, type_name } => format!(
                        "{{\"name\": {}, \"kind\": \"list\", \"elem_kind\": \"scalar\", \"elem_type\": \"{}\", \"elem_width\": {}}}",
                        json_str(&f.name),
                        type_name,
                        width
                    ),
                    RecordParamListElem::Str => format!(
                        "{{\"name\": {}, \"kind\": \"list\", \"elem_kind\": \"str\", \"elem_type\": \"str\", \"elem_width\": 0}}",
                        json_str(&f.name)
                    ),
                    RecordParamListElem::Record { fields, .. } => {
                        let sub: Vec<String> = fields
                            .iter()
                            .map(|lf| {
                                format!(
                                    "{{\"name\": {}, \"kind\": \"{}\", \"type\": \"{}\", \"width\": {}}}",
                                    json_str(&lf.name),
                                    if lf.is_str { "str" } else { "scalar" },
                                    lf.type_name,
                                    lf.width
                                )
                            })
                            .collect();
                        format!(
                            "{{\"name\": {}, \"kind\": \"list\", \"elem_kind\": \"record\", \"elem_fields\": [{}]}}",
                            json_str(&f.name),
                            sub.join(", ")
                        )
                    }
                },
            };
            items.push(entry);
        }
        format!("[{}]", items.join(", "))
    }
}

fn json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// storage staging with the epoch, and answers [`crate::acmod_host::SUSPENDED`]
/// (`1`, rolled back) when the body met a pending host call.
pub fn emit_entry_wrapper_coff(
    module: &MirModule,
    target: &str,
    wrapper: &str,
    ty: u32,
    is_init: bool,
    host: &EntryHost,
) -> Result<Vec<u8>, MnError> {
    let layout = root_layout(module, host.lists, false)?;
    emit_entry_wrapper(module, target, wrapper, ty, is_init, host, false, &layout)
}

/// Generated callbacks use a private collections root. A query's optional
/// scalar copy-out happens only after the root and list transaction commits.
pub(crate) fn emit_generated_entry_coff(
    module: &MirModule,
    target: &str,
    wrapper: &str,
    ty: u32,
    is_init: bool,
    scalar_copy_out: bool,
    layout: &Layout,
) -> Result<Vec<u8>, MnError> {
    emit_entry_wrapper(
        module,
        target,
        wrapper,
        ty,
        is_init,
        &EntryHost {
            lists: true,
            ..Default::default()
        },
        scalar_copy_out,
        layout,
    )
}

fn emit_entry_wrapper(
    module: &MirModule,
    target: &str,
    wrapper: &str,
    ty: u32,
    is_init: bool,
    host: &EntryHost,
    scalar_copy_out: bool,
    layout: &Layout,
) -> Result<Vec<u8>, MnError> {
    let isa = crate::acmod::release::isa()?;
    let builder = ObjectBuilder::new(isa, "mn8-state-call", default_libcall_names())
        .map_err(|e| MnError::Backend(format!("object builder: {e}")))?;
    let mut om = ObjectModule::new(builder);
    let target_sig = emit::cranelift_sig_of_stateful(module, ty, conv())?;
    let packed_scene = wrapper.starts_with("acmod.w2.");
    if packed_scene
        && (is_init
            || scalar_copy_out
            || target_sig.params.len() <= 1
            || target_sig
                .params
                .iter()
                .any(|p| !matches!(p.value_type, types::I32 | types::I64)))
    {
        return Err(MnError::Unsupported(
            "acmod.w2.frame",
            format!("invalid scene event carrier frame for {target}"),
        ));
    }
    if scalar_copy_out
        && (target_sig.params.first().map(|p| p.value_type) != Some(types::I64)
            || target_sig.params.len() > 4
            || target_sig.params[1..]
                .iter()
                .any(|p| p.value_type != types::I32)
            || !target_sig
                .returns
                .iter()
                .map(|p| p.value_type)
                .eq([types::I32, types::I32]))
    {
        return Err(MnError::Unsupported(
            "acmod.scene.frame",
            format!("invalid stateful scalar transaction {target}"),
        ));
    }
    let record_param = if !is_init && !host.candidate_only && !scalar_copy_out {
        record_param_spec(module, ty)?
    } else {
        None
    };
    let mut wrapper_sig = Signature {
        call_conv: conv(),
        params: if record_param.is_some() || packed_scene {
            vec![
                AbiParam::new(types::I64),
                AbiParam::new(types::I64),
                AbiParam::new(types::I32),
            ]
        } else {
            target_sig.params.clone()
        },
        returns: vec![AbiParam::new(types::I32)],
    };
    if host.candidate {
        wrapper_sig.params.extend([AbiParam::new(types::I64); 2]);
    }
    if scalar_copy_out {
        wrapper_sig.params.extend([AbiParam::new(types::I64), AbiParam::new(types::I32)]);
    }
    let i32_fn = |om: &mut ObjectModule, name: &'static str, params: Vec<types::Type>| {
        om.declare_function(
            name,
            Linkage::Import,
            &sig(
                params.into_iter().map(AbiParam::new).collect(),
                vec![AbiParam::new(types::I32)],
            ),
        )
        .map_err(|e| MnError::Backend(format!("declare {name}: {e}")))
    };
    let record_wire_fns = if record_param.is_some() {
        let own_lit = om
            .declare_function(
                "ac_rt_own_from_lit",
                Linkage::Import,
                &sig(
                    vec![
                        AbiParam::new(types::I64),
                        AbiParam::new(types::I32),
                        AbiParam::new(types::I64),
                    ],
                    vec![AbiParam::new(types::I64)],
                ),
            )
            .map_err(|e| MnError::Backend(format!("declare ac_rt_own_from_lit: {e}")))?;
        let rt_free = om
            .declare_function(
                "ac_rt_own_free",
                Linkage::Import,
                &sig(vec![AbiParam::new(types::I64)], vec![]),
            )
            .map_err(|e| MnError::Backend(format!("declare ac_rt_own_free: {e}")))?;
        let coll_drop = om
            .declare_function(
                "mn_coll_drop",
                Linkage::Import,
                &sig(vec![AbiParam::new(types::I64)], vec![]),
            )
            .map_err(|e| MnError::Backend(format!("declare mn_coll_drop: {e}")))?;
        let list_new = i32_fn(&mut om, "mn_coll_list_new", vec![types::I64, types::I64])?;
        let list_insert = i32_fn(
            &mut om,
            "mn_coll_list_insert",
            vec![types::I64, types::I32, types::I64],
        )?;
        let rec_new = i32_fn(&mut om, "mn_coll_record_new", vec![types::I64, types::I64])?;
        let rec_put = i32_fn(
            &mut om,
            "mn_coll_record_put",
            vec![types::I64, types::I64, types::I64],
        )?;
        let lit = i32_fn(
            &mut om,
            "mn_coll_literal",
            vec![types::I64, types::I64, types::I32],
        )?;
        let set_type = i32_fn(
            &mut om,
            "mn_coll_type",
            vec![
                types::I64,
                types::I32,
                types::I32,
                types::I64,
                types::I64,
                types::I64,
                types::I64,
                types::I32,
            ],
        )?;
        Some((
            own_lit,
            rt_free,
            coll_drop,
            list_new,
            list_insert,
            rec_new,
            rec_put,
            lit,
            set_type,
        ))
    } else {
        None
    };
    let no_args = vec![];
    let target_id = om
        .declare_function(target, Linkage::Import, &target_sig)
        .map_err(|e| MnError::Backend(format!("declare {target}: {e}")))?;
    let open_id = i32_fn(&mut om, STATE_OPEN_SYMBOL, vec![types::I64])?;
    let begin_id = i32_fn(&mut om, "ac_rt_epoch_begin", vec![types::I64])?;
    let commit_id = i32_fn(&mut om, "ac_rt_epoch_commit", no_args.clone())?;
    let observe = if host.observe {
        Some(i32_fn(&mut om, OBSERVE_SYMBOL, vec![types::I64])?)
    } else {
        None
    };
    let rollback_id = i32_fn(&mut om, "ac_rt_epoch_rollback", no_args.clone())?;
    let mut package_init = Vec::new();
    if is_init {
        for &ordinal in &module.init {
            let function = &module.funcs[ordinal as usize];
            let symbol = crate::symbols::function_symbol(&module.owner, &function.name);
            if symbol != target {
                let signature = emit::cranelift_sig_of_stateful(module, function.sig, conv())?;
                let id = om
                    .declare_function(&symbol, Linkage::Import, &signature)
                    .map_err(|error| {
                        MnError::Backend(format!("declare initializer {symbol}: {error}"))
                    })?;
                package_init.push(id);
            }
        }
    }
    let lists = (host.lists && layout.list_count != 0).then(|| {
        (
            i32_fn(
                &mut om,
                "mn_coll_epoch_lists_begin",
                vec![types::I64, types::I64, types::I32],
            ),
            i32_fn(
                &mut om,
                "mn_coll_epoch_lists_commit",
                vec![types::I64, types::I64, types::I32],
            ),
            i32_fn(
                &mut om,
                "mn_coll_epoch_lists_rollback",
                vec![types::I64, types::I64, types::I32],
            ),
        )
    });
    let storage = host.storage.then(|| {
        (
            i32_fn(&mut om, "mn_coll_storage_begin", no_args.clone()),
            i32_fn(&mut om, "mn_coll_storage_commit", no_args.clone()),
            i32_fn(&mut om, "mn_coll_storage_rollback", no_args.clone()),
        )
    });
    let lists = match lists {
        Some((a, b, c)) => Some((a?, b?, c?)),
        None => None,
    };
    let storage = match storage {
        Some((a, b, c)) => Some((a?, b?, c?)),
        None => None,
    };

    define_export!(
        om,
        wrapper,
        wrapper_sig.params.clone(),
        wrapper_sig.returns.clone(),
        |fb| {
            let args = entry_params(&fb);
            let state = args[0];
            let body_arg_len = if record_param.is_some() || packed_scene {
                3
            } else {
                target_sig.params.len()
            };
            let body_args = &args[..body_arg_len];
            // The failure exits take the status word as their only param.
            let pre_fail = fb.create_block();
            fb.append_block_param(pre_fail, types::I32);
            let post_fail = fb.create_block();
            fb.append_block_param(post_fail, types::I32);
            let post_suspend = fb.create_block();
            let committed_fail = fb.create_block();
            fb.append_block_param(committed_fail, types::I32);
            let copy_out = if scalar_copy_out {
                let out = args[body_args.len()];
                let cap = args[body_args.len() + 1];
                let null = fb.ins().icmp_imm(IntCC::Equal, out, 0);
                let bad_cap = fb.ins().icmp_imm(IntCC::SignedLessThan, cap, 4);
                let invalid = fb.ins().bor(bad_cap, null);
                let status = fb.ins().iconst(types::I32, i64::from(FIELD_CAPACITY_STATUS));
                let ready = fb.create_block();
                fb.ins().brif(invalid, pre_fail, &[status.into()], ready, &[]);
                fb.switch_to_block(ready);
                Some(out)
            } else {
                None
            };
            macro_rules! call0 {
                ($id:expr) => {{
                    let f = om.declare_func_in_func($id, fb.func);
                    let c = fb.ins().call(f, &[]);
                    fb.inst_results(c)[0]
                }};
            }
            macro_rules! negative {
                ($status:expr, $to:expr) => {{
                    let status = $status;
                    let bad = fb.ins().icmp_imm(IntCC::SignedLessThan, status, 0);
                    let ready = fb.create_block();
                    fb.ins().brif(bad, $to, &[status.into()], ready, &[]);
                    fb.switch_to_block(ready);
                }};
            }
            // Restore on a failed open of the extended transaction.
            macro_rules! open_failed {
                ($status:expr, $storage_rollback:expr) => {{
                    let status = $status;
                    let bad = fb.ins().icmp_imm(IntCC::SignedLessThan, status, 0);
                    let ready = fb.create_block();
                    let clear = fb.create_block();
                    fb.append_block_param(clear, types::I32);
                    fb.ins().brif(bad, clear, &[status.into()], ready, &[]);
                    fb.switch_to_block(clear);
                    fb.seal_block(clear);
                    call0!(rollback_id);
                    lists_restore!();
                    if let Some(id) = $storage_rollback {
                        call0!(id);
                    }
                    let code = fb.block_params(clear)[0];
                    fb.ins().return_(&[code]);
                    fb.switch_to_block(ready);
                }};
            }
            macro_rules! storage_rollback {
                () => {
                    storage.map(|(_, _, rollback)| rollback)
                };
            }
            if packed_scene {
                let data = body_args[1];
                let count = body_args[2];
                let null = fb.ins().icmp_imm(IntCC::Equal, data, 0);
                let wrong =
                    fb.ins()
                        .icmp_imm(IntCC::NotEqual, count, (target_sig.params.len() - 1) as i64);
                let invalid = fb.ins().bor(null, wrong);
                let status = fb.ins().iconst(types::I32, i64::from(ST_FRAME_WORD));
                let ready = fb.create_block();
                fb.ins()
                    .brif(invalid, pre_fail, &[status.into()], ready, &[]);
                fb.switch_to_block(ready);
            }
            let validator = if host.candidate {
                let context = args[body_args.len()];
                let address = args[body_args.len() + 1];
                let absent = fb.ins().icmp_imm(IntCC::Equal, address, 0);
                let reason = fb
                    .ins()
                    .iconst(types::I32, i64::from(crate::acmod_host::ST_FRAME));
                let ready = fb.create_block();
                fb.ins()
                    .brif(absent, pre_fail, &[reason.into()], ready, &[]);
                fb.switch_to_block(ready);
                Some((context, address))
            } else {
                None
            };
            // The restore names the root, the snapshot and the count.
            macro_rules! lists_restore {
                () => {
                    if let Some((_, _, rollback)) = lists {
                        let snap = fb.ins().iadd_imm(state, i64::from(layout.list_snap_off));
                        let count = fb.ins().iconst(types::I32, i64::from(layout.list_count));
                        let rollback = om.declare_func_in_func(rollback, fb.func);
                        fb.ins().call(rollback, &[state, snap, count]);
                    }
                };
            }
            if host.bind_before_init {
                let flags = MemFlags::new();
                let table = fb.ins().load(
                    types::I64,
                    flags,
                    state,
                    layout.host_off as i32 + HOST_TABLE_OFF,
                );
                let unbound = fb.ins().icmp_imm(IntCC::Equal, table, 0);
                let status = fb
                    .ins()
                    .iconst(types::I32, i64::from(crate::acmod_host::ST_UNBOUND));
                let bound = fb.create_block();
                fb.ins()
                    .brif(unbound, pre_fail, &[status.into()], bound, &[]);
                fb.switch_to_block(bound);
            } else if is_init {
                let open = om.declare_func_in_func(open_id, fb.func);
                let call = fb.ins().call(open, &[state]);
                negative!(fb.inst_results(call)[0], pre_fail);
            }
            if layout.host_off != 0 {
                // Every attempt of every entry starts its journal sequence
                // over; the binding itself survives.
                let flags = MemFlags::new();
                let host_at = fb.ins().iadd_imm(state, i64::from(layout.host_off));
                let word = fb.ins().load(types::I32, flags, host_at, HOST_FLAGS_OFF);
                let kept = fb.ins().band_imm(word, i64::from(HOST_FLAG_BOUND));
                fb.ins().store(flags, kept, host_at, HOST_FLAGS_OFF);
                let zero = fb.ins().iconst(types::I32, 0);
                fb.ins().store(flags, zero, host_at, HOST_SEQ_OFF as i32);
            }
            // The list snapshot opens BEFORE the text epoch: its clones
            // then predate the epoch's start id, so the rollback sweep
            // never frees what the restore is about to write back.
            if let Some((begin, _, _)) = lists {
                let snap = fb.ins().iadd_imm(state, i64::from(layout.list_snap_off));
                let count = fb.ins().iconst(types::I32, i64::from(layout.list_count));
                let begin = om.declare_func_in_func(begin, fb.func);
                let call = fb.ins().call(begin, &[state, snap, count]);
                // Nothing is open yet: a failed snapshot is a plain answer.
                negative!(fb.inst_results(call)[0], pre_fail);
            }
            {
                let begin = om.declare_func_in_func(begin_id, fb.func);
                let call = fb.ins().call(begin, &[state]);
                open_failed!(fb.inst_results(call)[0], None);
            }
            if let Some((begin, _, _)) = storage {
                let begin = om.declare_func_in_func(begin, fb.func);
                let call = fb.ins().call(begin, &[]);
                open_failed!(fb.inst_results(call)[0], None);
            }
            for &id in &package_init {
                let initializer = om.declare_func_in_func(id, fb.func);
                let call = fb.ins().call(initializer, &[state]);
                negative!(fb.inst_results(call)[0], post_fail);
            }
            let mut scalar = None;
            if !host.candidate_only {
                let decoded_rec = if let (
                    Some(spec),
                    Some((
                        own_lit_id,
                        rt_free_id,
                        coll_drop_id,
                        list_new_id,
                        list_insert_id,
                        rec_new_id,
                        rec_put_id,
                        lit_id,
                        set_type_id,
                    )),
                ) = (&record_param, record_wire_fns)
                {
                    let wire_ptr = args[1];
                    let wire_len = args[2];
                    let flags = MemFlags::new();
                    let rec_bytes = spec.record_size.max(8);
                    let rec_ss = fb.create_sized_stack_slot(
                        cranelift_codegen::ir::StackSlotData::new(
                            cranelift_codegen::ir::StackSlotKind::ExplicitSlot,
                            rec_bytes,
                            3,
                        ),
                    );
                    let rec_addr = fb.ins().stack_addr(types::I64, rec_ss, 0);
                    let zero64 = fb.ins().iconst(types::I64, 0);
                    let zero32 = fb.ins().iconst(types::I32, 0);
                    let mut zoff = 0u32;
                    while zoff + 8 <= rec_bytes {
                        fb.ins().store(flags, zero64, rec_addr, zoff as i32);
                        zoff += 8;
                    }
                    if zoff + 4 <= rec_bytes {
                        fb.ins().store(flags, zero32, rec_addr, zoff as i32);
                    }
                    let out_len_ss = fb.create_sized_stack_slot(
                        cranelift_codegen::ir::StackSlotData::new(
                            cranelift_codegen::ir::StackSlotKind::ExplicitSlot,
                            8,
                            3,
                        ),
                    );
                    let out_len_addr = fb.ins().stack_addr(types::I64, out_len_ss, 0);
                    let elem_ss = fb.create_sized_stack_slot(
                        cranelift_codegen::ir::StackSlotData::new(
                            cranelift_codegen::ir::StackSlotKind::ExplicitSlot,
                            16,
                            3,
                        ),
                    );
                    let elem_addr = fb.ins().stack_addr(types::I64, elem_ss, 0);
                    let field_ss = fb.create_sized_stack_slot(
                        cranelift_codegen::ir::StackSlotData::new(
                            cranelift_codegen::ir::StackSlotKind::ExplicitSlot,
                            16,
                            3,
                        ),
                    );
                    let field_addr = fb.ins().stack_addr(types::I64, field_ss, 0);

                    let wire_fail = fb.create_block();
                    fb.append_block_param(wire_fail, types::I32);

                    let pos_var = fb.declare_var(types::I32);
                    fb.def_var(pos_var, zero32);

                    let minus_one = fb.ins().iconst(types::I32, -1);
                    let bad_len = fb.ins().icmp_imm(IntCC::SignedLessThan, wire_len, 0);
                    let null_ptr = fb.ins().icmp_imm(IntCC::Equal, wire_ptr, 0);
                    let non_empty_wire = fb.ins().icmp_imm(IntCC::SignedGreaterThan, wire_len, 0);
                    let null_non_empty = fb.ins().band(null_ptr, non_empty_wire);
                    let bad_hdr = fb.ins().bor(bad_len, null_non_empty);
                    let hdr_ok = fb.create_block();
                    fb.ins()
                        .brif(bad_hdr, wire_fail, &[minus_one.into()], hdr_ok, &[]);
                    fb.switch_to_block(hdr_ok);

                    let own_lit_fn = om.declare_func_in_func(own_lit_id, fb.func);
                    let rt_free_fn = om.declare_func_in_func(rt_free_id, fb.func);
                    let coll_drop_fn = om.declare_func_in_func(coll_drop_id, fb.func);
                    let list_new_fn = om.declare_func_in_func(list_new_id, fb.func);
                    let list_insert_fn = om.declare_func_in_func(list_insert_id, fb.func);
                    let rec_new_fn = om.declare_func_in_func(rec_new_id, fb.func);
                    let rec_put_fn = om.declare_func_in_func(rec_put_id, fb.func);
                    let lit_fn = om.declare_func_in_func(lit_id, fb.func);
                    let set_type_fn = om.declare_func_in_func(set_type_id, fb.func);

                    macro_rules! check_need {
                        ($need:expr) => {{
                            let need_v = $need;
                            let cur = fb.use_var(pos_var);
                            let neg = fb.ins().icmp_imm(IntCC::SignedLessThan, need_v, 0);
                            let rem = fb.ins().isub(wire_len, cur);
                            let short = fb.ins().icmp(IntCC::SignedGreaterThan, need_v, rem);
                            let oob = fb.ins().bor(neg, short);
                            let ok_b = fb.create_block();
                            let err_c = fb.ins().iconst(types::I32, -1);
                            fb.ins().brif(oob, wire_fail, &[err_c.into()], ok_b, &[]);
                            fb.switch_to_block(ok_b);
                            cur
                        }};
                    }
                    macro_rules! check_status {
                        ($st:expr) => {{
                            let st = $st;
                            let bad = fb.ins().icmp_imm(IntCC::SignedLessThan, st, 0);
                            let ok_b = fb.create_block();
                            fb.ins().brif(bad, wire_fail, &[st.into()], ok_b, &[]);
                            fb.switch_to_block(ok_b);
                        }};
                    }

                    for field in &spec.fields {
                        match &field.kind {
                            RecordParamFieldKind::Scalar { width: 4, .. } => {
                                let need = fb.ins().iconst(types::I32, 4);
                                let cur = check_need!(need);
                                let cur64 = fb.ins().uextend(types::I64, cur);
                                let at = fb.ins().iadd(wire_ptr, cur64);
                                let val = fb.ins().load(types::I32, flags, at, 0);
                                fb.ins().store(flags, val, rec_addr, field.offset as i32);
                                let next = fb.ins().iadd_imm(cur, 4);
                                fb.def_var(pos_var, next);
                            }
                            RecordParamFieldKind::Scalar { width: 8, .. } => {
                                let need = fb.ins().iconst(types::I32, 8);
                                let cur = check_need!(need);
                                let cur64 = fb.ins().uextend(types::I64, cur);
                                let at = fb.ins().iadd(wire_ptr, cur64);
                                let val = fb.ins().load(types::I64, flags, at, 0);
                                fb.ins().store(flags, val, rec_addr, field.offset as i32);
                                let next = fb.ins().iadd_imm(cur, 8);
                                fb.def_var(pos_var, next);
                            }
                            RecordParamFieldKind::Scalar { .. } => {}
                            RecordParamFieldKind::Str => {
                                let need4 = fb.ins().iconst(types::I32, 4);
                                let cur = check_need!(need4);
                                let cur64 = fb.ins().uextend(types::I64, cur);
                                let at = fb.ins().iadd(wire_ptr, cur64);
                                let slen = fb.ins().load(types::I32, flags, at, 0);
                                let after_len = fb.ins().iadd_imm(cur, 4);
                                fb.def_var(pos_var, after_len);
                                let cur2 = check_need!(slen);
                                let non_empty = fb.ins().icmp_imm(IntCC::SignedGreaterThan, slen, 0);
                                let alloc_b = fb.create_block();
                                let after_str = fb.create_block();
                                fb.ins().brif(non_empty, alloc_b, &[], after_str, &[]);
                                fb.switch_to_block(alloc_b);
                                let cur2_64 = fb.ins().uextend(types::I64, cur2);
                                let sptr = fb.ins().iadd(wire_ptr, cur2_64);
                                let call = fb.ins().call(own_lit_fn, &[sptr, slen, out_len_addr]);
                                let owned_ptr = fb.inst_results(call)[0];
                                let owned_len = fb.ins().load(types::I32, flags, out_len_addr, 0);
                                check_status!(owned_len);
                                fb.ins()
                                    .store(flags, owned_ptr, rec_addr, field.offset as i32);
                                fb.ins()
                                    .store(flags, owned_len, rec_addr, field.offset as i32 + 8);
                                fb.ins().jump(after_str, &[]);
                                fb.switch_to_block(after_str);
                                let next = fb.ins().iadd(cur2, slen);
                                fb.def_var(pos_var, next);
                            }
                            RecordParamFieldKind::List { list_desc, elem } => {
                                let need4 = fb.ins().iconst(types::I32, 4);
                                let cur = check_need!(need4);
                                let cur64 = fb.ins().uextend(types::I64, cur);
                                let at = fb.ins().iadd(wire_ptr, cur64);
                                let count = fb.ins().load(types::I32, flags, at, 0);
                                let neg_c = fb.ins().icmp_imm(IntCC::SignedLessThan, count, 0);
                                let cnt_ok = fb.create_block();
                                let err_c = fb.ins().iconst(types::I32, -1);
                                fb.ins().brif(neg_c, wire_fail, &[err_c.into()], cnt_ok, &[]);
                                fb.switch_to_block(cnt_ok);
                                let next = fb.ins().iadd_imm(cur, 4);
                                fb.def_var(pos_var, next);

                                let list_cell = fb.ins().iadd_imm(rec_addr, i64::from(field.offset));
                                let count64 = fb.ins().uextend(types::I64, count);
                                let c_new = fb.ins().call(list_new_fn, &[list_cell, count64]);
                                check_status!(fb.inst_results(c_new)[0]);
                                let list_bits = fb.ins().load(types::I64, flags, list_cell, 0);
                                let kind_list = fb.ins().iconst(types::I32, 3);
                                let arity1 = fb.ins().iconst(types::I32, 1);
                                let mode1 = fb.ins().iconst(types::I32, 1);
                                let lw0 = fb.ins().iconst(types::I64, list_desc[0] as i64);
                                let lw1 = fb.ins().iconst(types::I64, list_desc[1] as i64);
                                let lw2 = fb.ins().iconst(types::I64, list_desc[2] as i64);
                                let lw3 = fb.ins().iconst(types::I64, list_desc[3] as i64);
                                let c_ty = fb.ins().call(
                                    set_type_fn,
                                    &[list_bits, kind_list, arity1, lw0, lw1, lw2, lw3, mode1],
                                );
                                check_status!(fb.inst_results(c_ty)[0]);

                                let idx_var = fb.declare_var(types::I32);
                                let z0 = fb.ins().iconst(types::I32, 0);
                                fb.def_var(idx_var, z0);
                                let loop_hdr = fb.create_block();
                                let loop_body = fb.create_block();
                                let loop_done = fb.create_block();
                                fb.ins().jump(loop_hdr, &[]);
                                fb.switch_to_block(loop_hdr);
                                let idx = fb.use_var(idx_var);
                                let more = fb.ins().icmp(IntCC::SignedLessThan, idx, count);
                                fb.ins().brif(more, loop_body, &[], loop_done, &[]);
                                fb.switch_to_block(loop_body);

                                // Zero elem_cell before filling.
                                let z64 = fb.ins().iconst(types::I64, 0);
                                fb.ins().store(flags, z64, elem_addr, 0);
                                fb.ins().store(flags, z64, elem_addr, 8);

                                match elem {
                                    RecordParamListElem::Scalar { width: 4, .. } => {
                                        let need = fb.ins().iconst(types::I32, 4);
                                        let cur = check_need!(need);
                                        let cur64 = fb.ins().uextend(types::I64, cur);
                                        let at = fb.ins().iadd(wire_ptr, cur64);
                                        let val = fb.ins().load(types::I32, flags, at, 0);
                                        let bits = fb.ins().uextend(types::I64, val);
                                        fb.ins().store(flags, bits, elem_addr, 0);
                                        let next = fb.ins().iadd_imm(cur, 4);
                                        fb.def_var(pos_var, next);
                                    }
                                    RecordParamListElem::Scalar { width: 8, .. } => {
                                        let need = fb.ins().iconst(types::I32, 8);
                                        let cur = check_need!(need);
                                        let cur64 = fb.ins().uextend(types::I64, cur);
                                        let at = fb.ins().iadd(wire_ptr, cur64);
                                        let bits = fb.ins().load(types::I64, flags, at, 0);
                                        fb.ins().store(flags, bits, elem_addr, 0);
                                        let next = fb.ins().iadd_imm(cur, 8);
                                        fb.def_var(pos_var, next);
                                    }
                                    RecordParamListElem::Scalar { .. } => {}
                                    RecordParamListElem::Str => {
                                        let need4 = fb.ins().iconst(types::I32, 4);
                                        let cur = check_need!(need4);
                                        let cur64 = fb.ins().uextend(types::I64, cur);
                                        let at = fb.ins().iadd(wire_ptr, cur64);
                                        let slen = fb.ins().load(types::I32, flags, at, 0);
                                        let after_len = fb.ins().iadd_imm(cur, 4);
                                        fb.def_var(pos_var, after_len);
                                        let cur2 = check_need!(slen);
                                        let cur2_64 = fb.ins().uextend(types::I64, cur2);
                                        let sptr = fb.ins().iadd(wire_ptr, cur2_64);
                                        let c_lit =
                                            fb.ins().call(lit_fn, &[elem_addr, sptr, slen]);
                                        check_status!(fb.inst_results(c_lit)[0]);
                                        let next = fb.ins().iadd(cur2, slen);
                                        fb.def_var(pos_var, next);
                                    }
                                    RecordParamListElem::Record { desc, fields } => {
                                        let nf = fb.ins().iconst(types::I64, fields.len() as i64);
                                        let c_rn = fb.ins().call(rec_new_fn, &[elem_addr, nf]);
                                        check_status!(fb.inst_results(c_rn)[0]);
                                        let rec_bits =
                                            fb.ins().load(types::I64, flags, elem_addr, 0);
                                        for (fi, lf) in fields.iter().enumerate() {
                                            let zf = fb.ins().iconst(types::I64, 0);
                                            fb.ins().store(flags, zf, field_addr, 0);
                                            fb.ins().store(flags, zf, field_addr, 8);
                                            if lf.is_str {
                                                let need4 = fb.ins().iconst(types::I32, 4);
                                                let cur = check_need!(need4);
                                                let cur64 = fb.ins().uextend(types::I64, cur);
                                                let at = fb.ins().iadd(wire_ptr, cur64);
                                                let slen = fb.ins().load(types::I32, flags, at, 0);
                                                let after_len = fb.ins().iadd_imm(cur, 4);
                                                fb.def_var(pos_var, after_len);
                                                let cur2 = check_need!(slen);
                                                let cur2_64 = fb.ins().uextend(types::I64, cur2);
                                                let sptr = fb.ins().iadd(wire_ptr, cur2_64);
                                                let c_lit = fb
                                                    .ins()
                                                    .call(lit_fn, &[field_addr, sptr, slen]);
                                                let st = fb.inst_results(c_lit)[0];
                                                let bad =
                                                    fb.ins().icmp_imm(IntCC::SignedLessThan, st, 0);
                                                let ok_b = fb.create_block();
                                                let clean_b = fb.create_block();
                                                fb.ins().brif(bad, clean_b, &[], ok_b, &[]);
                                                fb.switch_to_block(clean_b);
                                                fb.ins().call(coll_drop_fn, &[elem_addr]);
                                                fb.ins().jump(wire_fail, &[st.into()]);
                                                fb.switch_to_block(ok_b);
                                                let next = fb.ins().iadd(cur2, slen);
                                                fb.def_var(pos_var, next);
                                            } else if lf.width == 4 {
                                                let need = fb.ins().iconst(types::I32, 4);
                                                let cur = check_need!(need);
                                                let cur64 = fb.ins().uextend(types::I64, cur);
                                                let at = fb.ins().iadd(wire_ptr, cur64);
                                                let val = fb.ins().load(types::I32, flags, at, 0);
                                                let bits = fb.ins().uextend(types::I64, val);
                                                fb.ins().store(flags, bits, field_addr, 0);
                                                let next = fb.ins().iadd_imm(cur, 4);
                                                fb.def_var(pos_var, next);
                                            } else {
                                                let need = fb.ins().iconst(types::I32, 8);
                                                let cur = check_need!(need);
                                                let cur64 = fb.ins().uextend(types::I64, cur);
                                                let at = fb.ins().iadd(wire_ptr, cur64);
                                                let bits = fb.ins().load(types::I64, flags, at, 0);
                                                fb.ins().store(flags, bits, field_addr, 0);
                                                let next = fb.ins().iadd_imm(cur, 8);
                                                fb.def_var(pos_var, next);
                                            }
                                            let fiv = fb.ins().iconst(types::I64, fi as i64);
                                            let c_put = fb.ins().call(
                                                rec_put_fn,
                                                &[rec_bits, fiv, field_addr],
                                            );
                                            let st = fb.inst_results(c_put)[0];
                                            let bad =
                                                fb.ins().icmp_imm(IntCC::SignedLessThan, st, 0);
                                            let ok_b = fb.create_block();
                                            let clean_b = fb.create_block();
                                            fb.ins().brif(bad, clean_b, &[], ok_b, &[]);
                                            fb.switch_to_block(clean_b);
                                            fb.ins().call(coll_drop_fn, &[field_addr]);
                                            fb.ins().call(coll_drop_fn, &[elem_addr]);
                                            fb.ins().jump(wire_fail, &[st.into()]);
                                            fb.switch_to_block(ok_b);
                                        }
                                        let kind_rec = fb.ins().iconst(types::I32, 2);
                                        let arity_r =
                                            fb.ins().iconst(types::I32, fields.len() as i64);
                                        let mode1 = fb.ins().iconst(types::I32, 1);
                                        let rw0 = fb.ins().iconst(types::I64, desc[0] as i64);
                                        let rw1 = fb.ins().iconst(types::I64, desc[1] as i64);
                                        let rw2 = fb.ins().iconst(types::I64, desc[2] as i64);
                                        let rw3 = fb.ins().iconst(types::I64, desc[3] as i64);
                                        let c_rty = fb.ins().call(
                                            set_type_fn,
                                            &[
                                                rec_bits, kind_rec, arity_r, rw0, rw1, rw2, rw3,
                                                mode1,
                                            ],
                                        );
                                        let st = fb.inst_results(c_rty)[0];
                                        let bad = fb.ins().icmp_imm(IntCC::SignedLessThan, st, 0);
                                        let ok_b = fb.create_block();
                                        let clean_b = fb.create_block();
                                        fb.ins().brif(bad, clean_b, &[], ok_b, &[]);
                                        fb.switch_to_block(clean_b);
                                        fb.ins().call(coll_drop_fn, &[elem_addr]);
                                        fb.ins().jump(wire_fail, &[st.into()]);
                                        fb.switch_to_block(ok_b);
                                    }
                                }

                                let c_ins = fb
                                    .ins()
                                    .call(list_insert_fn, &[list_bits, idx, elem_addr]);
                                let st = fb.inst_results(c_ins)[0];
                                let bad = fb.ins().icmp_imm(IntCC::SignedLessThan, st, 0);
                                let ok_b = fb.create_block();
                                let clean_b = fb.create_block();
                                fb.ins().brif(bad, clean_b, &[], ok_b, &[]);
                                fb.switch_to_block(clean_b);
                                fb.ins().call(coll_drop_fn, &[elem_addr]);
                                fb.ins().jump(wire_fail, &[st.into()]);
                                fb.switch_to_block(ok_b);

                                let next_idx = fb.ins().iadd_imm(idx, 1);
                                fb.def_var(idx_var, next_idx);
                                fb.ins().jump(loop_hdr, &[]);
                                fb.switch_to_block(loop_done);
                            }
                        }
                    }

                    // Ensure no trailing unparsed bytes remain in the wire buffer.
                    let end_pos = fb.use_var(pos_var);
                    let trailing = fb.ins().icmp(IntCC::NotEqual, end_pos, wire_len);
                    let decoded_ok = fb.create_block();
                    let err_trail = fb.ins().iconst(types::I32, -1);
                    fb.ins()
                        .brif(trailing, wire_fail, &[err_trail.into()], decoded_ok, &[]);

                    fb.switch_to_block(wire_fail);
                    let wf_status = fb.block_params(wire_fail)[0];
                    for field in &spec.fields {
                        match field.kind {
                            RecordParamFieldKind::Str => {
                                let p = fb.ins().load(types::I64, flags, rec_addr, field.offset as i32);
                                fb.ins().call(rt_free_fn, &[p]);
                            }
                            RecordParamFieldKind::List { .. } => {
                                let lc = fb.ins().iadd_imm(rec_addr, i64::from(field.offset));
                                fb.ins().call(coll_drop_fn, &[lc]);
                            }
                            RecordParamFieldKind::Scalar { .. } => {}
                        }
                    }
                    fb.ins().jump(post_fail, &[wf_status.into()]);

                    fb.switch_to_block(decoded_ok);
                    Some((rec_addr, spec.is_view, rt_free_fn, coll_drop_fn))
                } else {
                    None
                };

                let body = om.declare_func_in_func(target_id, fb.func);
                // The body's leading return is its status word: a negative
                // status rolls the call back and is the entry's answer; the
                // suspend word rolls back and answers `1`. A body whose MIR
                // result is a text pair carries no status word.
                let call = if let Some((rec_addr, _, _, _)) = decoded_rec {
                    fb.ins().call(body, &[state, rec_addr])
                } else if packed_scene {
                    let mut unpacked = vec![state];
                    for (index, param) in target_sig.params.iter().skip(1).enumerate() {
                        let word = fb.ins().load(
                            types::I64,
                            MemFlags::new(),
                            body_args[1],
                            (index * 8) as i32,
                        );
                        unpacked.push(if param.value_type == types::I32 {
                            fb.ins().ireduce(types::I32, word)
                        } else {
                            word
                        });
                    }
                    fb.ins().call(body, &unpacked)
                } else {
                    fb.ins().call(body, body_args)
                };
                if let (Some((rec_addr, true, rt_free_fn, coll_drop_fn)), Some(spec)) =
                    (decoded_rec, &record_param)
                {
                    let flags = MemFlags::new();
                    for field in &spec.fields {
                        match field.kind {
                            RecordParamFieldKind::Str => {
                                let p =
                                    fb.ins().load(types::I64, flags, rec_addr, field.offset as i32);
                                fb.ins().call(rt_free_fn, &[p]);
                            }
                            RecordParamFieldKind::List { .. } => {
                                let lc = fb.ins().iadd_imm(rec_addr, i64::from(field.offset));
                                fb.ins().call(coll_drop_fn, &[lc]);
                            }
                            RecordParamFieldKind::Scalar { .. } => {}
                        }
                    }
                }
                let mut body_status = None;
                if crate::emit::stateful_carries_status(module, ty) {
                    let status = fb.inst_results(call)[0];
                    body_status = Some(status);
                    if host.suspend {
                        let one = fb
                            .ins()
                            .iconst(types::I32, i64::from(crate::acmod_host::SUSPENDED));
                        let suspended = fb.ins().icmp(IntCC::Equal, status, one);
                        let after = fb.create_block();
                        fb.ins().brif(suspended, post_suspend, &[], after, &[]);
                        fb.switch_to_block(after);
                    }
                    if scalar_copy_out {
                        let failed = fb.ins().icmp_imm(IntCC::NotEqual, status, 0);
                        let ready = fb.create_block();
                        fb.ins().brif(failed, post_fail, &[status.into()], ready, &[]);
                        fb.switch_to_block(ready);
                        scalar = Some(fb.inst_results(call)[1]);
                    } else {
                        negative!(status, post_fail);
                    }
                } else if host.suspend {
                    // A text-leaf frame reports its suspension through the flag.
                    let flags = MemFlags::new();
                    let host_at = fb.ins().iadd_imm(state, i64::from(layout.host_off));
                    let word = fb.ins().load(types::I32, flags, host_at, HOST_FLAGS_OFF);
                    let bit = fb.ins().band_imm(word, i64::from(HOST_FLAG_SUSPEND));
                    let suspended = fb.ins().icmp_imm(IntCC::NotEqual, bit, 0);
                    let after = fb.create_block();
                    fb.ins().brif(suspended, post_suspend, &[], after, &[]);
                    fb.switch_to_block(after);
                }
                let _ = body_status;
            }
            if let Some((context, address)) = validator {
                let signature = fb.func.import_signature(sig(
                    vec![AbiParam::new(types::I64); 2],
                    vec![AbiParam::new(types::I32)],
                ));
                let call = fb
                    .ins()
                    .call_indirect(signature, address, &[context, state]);
                negative!(fb.inst_results(call)[0], post_fail);
            }
            let commit_status = call0!(commit_id);
            let bad = fb.ins().icmp_imm(IntCC::SignedLessThan, commit_status, 0);
            let done = fb.create_block();
            fb.ins()
                .brif(bad, post_fail, &[commit_status.into()], done, &[]);
            fb.switch_to_block(done);
            // The epoch is closed: the snapshots and the staged writes settle.
            if let Some(id) = observe {
                let record = om.declare_func_in_func(id, fb.func);
                fb.ins().call(record, &[state]);
            }
            if let Some((_, commit, _)) = lists {
                let snap = fb.ins().iadd_imm(state, i64::from(layout.list_snap_off));
                let count = fb.ins().iconst(types::I32, i64::from(layout.list_count));
                let commit = om.declare_func_in_func(commit, fb.func);
                fb.ins().call(commit, &[state, snap, count]);
            }
            if let Some((_, commit, _)) = storage {
                // The root is committed by now: a failed apply (a full
                // table) is answered as-is and never restores anything.
                let status = call0!(commit);
                let bad = fb.ins().icmp_imm(IntCC::SignedLessThan, status, 0);
                let keep = fb.create_block();
                fb.ins()
                    .brif(bad, committed_fail, &[status.into()], keep, &[]);
                fb.switch_to_block(keep);
            }
            let ok = if let Some(out) = copy_out {
                fb.ins().store(MemFlags::new(), scalar.expect("verified scalar result"), out, 0);
                fb.ins().iconst(types::I32, 4)
            } else {
                fb.ins().iconst(types::I32, 0)
            };
            fb.ins().return_(&[ok]);
            // Before `begin` there is no epoch to roll back.
            fb.switch_to_block(pre_fail);
            let status = fb.block_params(pre_fail)[0];
            fb.ins().return_(&[status]);
            // After `begin` a failure restores the snapshot first.
            fb.switch_to_block(post_fail);
            fb.seal_block(post_fail);
            let status = fb.block_params(post_fail)[0];
            // The text rollback restores the cell bytes first; the list
            // restore then reads the entry-time nodes from the cells.
            call0!(rollback_id);
            lists_restore!();
            if let Some(id) = storage_rollback!() {
                call0!(id);
            }
            fb.ins().return_(&[status]);
            // After a commit nothing is restored: the status is the answer.
            fb.switch_to_block(committed_fail);
            fb.seal_block(committed_fail);
            let status = fb.block_params(committed_fail)[0];
            fb.ins().return_(&[status]);
            // A suspension restores like a failure and answers `1`.
            fb.switch_to_block(post_suspend);
            fb.seal_block(post_suspend);
            // The text rollback restores the cell bytes first; the list
            // restore then reads the entry-time nodes from the cells.
            call0!(rollback_id);
            lists_restore!();
            if let Some(id) = storage_rollback!() {
                call0!(id);
            }
            let one = fb
                .ins()
                .iconst(types::I32, i64::from(crate::acmod_host::SUSPENDED));
            fb.ins().return_(&[one]);
        }
    )?;
    om.finish()
        .emit()
        .map_err(|e| MnError::Backend(format!("emit {wrapper}: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ace_av_core::contract::MIR_OWNED_SCHEMA;
    use ace_av_core::mir::{
        ListTypeRef, MirFieldDef, MirGlobal, OwnerScope, RecordTypeRef, TypeIdx,
    };

    fn module_with(types: Vec<MirType>, globals: Vec<MirGlobal>) -> MirModule {
        let mut mir = MirModule::new(OwnerScope {
            schema: MIR_OWNED_SCHEMA.into(),
            module: "p1167".into(),
        });
        mir.types = types;
        mir.globals = globals;
        mir
    }

    #[test]
    fn nested_state_and_message_share_aligned_leaf_offsets() {
        let record = |name: &str, fields| {
            MirType::Record(RecordTypeRef {
                owner_module: "model".into(),
                name: name.into(),
                fields,
            })
        };
        let field = |name: &str, ty| MirFieldDef {
            name: name.into(),
            ty,
        };
        let mir = module_with(
            vec![
                MirType::I32,
                MirType::Str,
                record("Row", vec![field("title", 1), field("n", 0)]),
                record(
                    "Page",
                    vec![field("id", 0), field("first", 2), field("last", 2)],
                ),
                MirType::Fn(ace_av_core::mir::FnSig {
                    params: vec![3],
                    result: 0,
                }),
            ],
            vec![MirGlobal {
                name: "page".into(),
                ty: 3,
                mutable: true,
            }],
        );
        let expected = [
            ("id", 0),
            ("first.title", 8),
            ("first.n", 20),
            ("last.title", 24),
            ("last.n", 36),
        ];
        let state = layout(&mir).unwrap();
        let cell = state.cells[0].record.as_ref().unwrap();
        assert_eq!(cell.record_size, 40);
        assert_eq!(cell.str_offsets, [8, 24]);
        assert_eq!(
            cell.fields
                .iter()
                .map(|f| (f.name.as_str(), f.offset))
                .collect::<Vec<_>>(),
            expected
        );
        let param = record_param_spec(&mir, 4).unwrap().unwrap();
        assert_eq!(param.record_size, cell.record_size);
        assert_eq!(
            param
                .fields
                .iter()
                .map(|f| (f.name.as_str(), f.offset))
                .collect::<Vec<_>>(),
            expected
        );
    }

    #[test]
    fn json_host_results_require_the_collections_runtime_without_list_cells() {
        let mut module = module_with(vec![], vec![]);
        module.host_imports.push(ace_av_core::mir::MirHostImport {
            category: "test".into(),
            symbol: "auto.widget.dialog.open.v1".into(),
            sig: 0,
            capability: "widget.host/1".into(),
            max_call_bytes: 0,
        });
        assert!(!needs_collections(&module));
        for symbol in [
            "auto.widget.editor.parse-json.v1",
            "auto.http.get-json.v1",
            "auto.json.stringify.v1",
        ] {
            module.host_imports[0].symbol = symbol.into();
            assert!(needs_collections(&module), "{symbol}");
        }
    }

    #[test]
    fn static_dirty_tail_is_aligned_and_does_not_move_cell_or_epoch_data() {
        let module = module_with(vec![], vec![]);
        let layout = layout(&module).unwrap();
        for (n, extra) in [(0, 0), (1, 8), (8, 8), (9, 8), (64, 8), (65, 16)] {
            assert_eq!(total_with_dirty(&layout, n).unwrap(), layout.total + extra);
        }
        assert!(total_with_dirty(&layout, usize::MAX).is_err());
    }

    /// PLAN-1167 T-01a: a `List` cell takes an 8-byte handle slot in the root.
    #[test]
    fn a_list_cell_takes_the_collections_cell_image() {
        let mir = module_with(
            vec![MirType::I32, MirType::List(ListTypeRef { elem: 0 })],
            vec![MirGlobal {
                name: "rows".into(),
                ty: 1,
                mutable: true,
            }],
        );
        let layout = layout(&mir).expect("a list cell lays out");
        assert_eq!(layout.cells.len(), 1);
        assert_eq!(layout.cells[0].width, LIST_CELL_BYTES);
        assert_eq!(layout.cells[0].offset, HEADER_BYTES);
        assert!(layout.cells[0].is_list, "the slot is a collections Cell");
        assert!(layout.cells[0].carrier.is_none(), "no scalar carrier");
        assert!(!layout.cells[0].is_str);

        let transactional = static_layout(&mir).unwrap();
        assert_eq!(layout.list_count, 0);
        assert_eq!(transactional.list_count, 1);
        assert_eq!(transactional.host_off, 0);
        assert_eq!(transactional.cells[0].offset, layout.cells[0].offset);
        assert_eq!(transactional.list_snap_off, layout.total);
        assert_eq!(transactional.total, layout.total + LIST_CELL_BYTES + 8);
    }

    /// PLAN-1167 T-01a: an element shape the host cannot read back is refused
    /// by name, not laid out.
    #[test]
    fn an_unsupported_list_element_is_a_named_rejection() {
        let mir = module_with(
            vec![
                MirType::I32,
                // List<List<int>>: nested containers stay outside the surface.
                MirType::List(ListTypeRef { elem: 2 }),
                MirType::List(ListTypeRef { elem: 0 }),
            ],
            vec![MirGlobal {
                name: "grid".into(),
                ty: 1,
                mutable: true,
            }],
        );
        let error = layout(&mir).expect_err("nested list elements are refused");
        assert!(
            format!("{error}").contains("acmod.state.unsupported-element"),
            "{error}"
        );
    }

    /// PLAN-1190 (D-1173-02 / D-1175-01): a record element with a nested
    /// `List<str>` field lays out and publishes the field as a `list` leaf.
    #[test]
    fn a_nested_list_field_of_a_record_element_is_a_list_leaf() {
        let record = |fields: Vec<MirFieldDef>| {
            MirType::Record(RecordTypeRef {
                owner_module: "p1190".into(),
                name: "Note".into(),
                fields,
            })
        };
        let field = |name: &str, ty: TypeIdx| MirFieldDef {
            name: name.into(),
            ty,
        };
        // 0 I32, 1 Str, 2 List<Str>, 3 Note { n int, tags List<Str> },
        // 4 List<Note>.
        let mir = module_with(
            vec![
                MirType::I32,
                MirType::Str,
                MirType::List(ListTypeRef { elem: 1 }),
                record(vec![field("n", 0), field("tags", 2)]),
                MirType::List(ListTypeRef { elem: 3 }),
            ],
            vec![MirGlobal {
                name: "notes".into(),
                ty: 4,
                mutable: true,
            }],
        );
        let laid = layout(&mir).expect("a nested str list lays out");
        let element = laid.cells[0].element.as_ref().expect("list element");
        assert_eq!(element.kind, ListElemKind::Record);
        let tags = element
            .fields
            .iter()
            .find(|f| f.name == "tags")
            .expect("tags field");
        assert_eq!((tags.kind, tags.type_name), (ListElemKind::List, "list"));
        assert!(
            element.fields.iter().any(|f| f.name == "n" && f.kind == ListElemKind::Scalar),
            "the scalar sibling keeps its form"
        );

        // 5 List<List<Str>>: a list of lists stays a named rejection.
        let mut nested = mir.clone();
        nested.types.push(MirType::List(ListTypeRef { elem: 2 }));
        nested.types[3] = record(vec![field("n", 0), field("grid", 5)]);
        let error = layout(&nested).expect_err("a list of lists is refused");
        assert!(
            format!("{error}").contains("acmod.state.unsupported-element"),
            "{error}"
        );
    }
}
