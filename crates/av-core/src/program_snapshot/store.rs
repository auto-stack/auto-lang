//! Owned Store data transferred between independently linked widget programs.

use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;

use crate::contract::{ObjectData, ObjectKey, RecordValue, Value, VariantValue};
use crate::dynamic::{DynType, DynValue};
use crate::mir::{MirConst, MirModule, MirType, TypeIdx};
use crate::owned_text::StrArena;

use super::ProgramSnapshot;

const INVALID: &str = "global.shared-store: value does not match its checked layout";
const DEPTH: &str = "global.shared-store: value exceeds the transfer depth limit";

/// The fields and local type indices of one checked Store consumer.
#[derive(Debug)]
pub struct StoreLayout {
    cell: u32,
    name: String,
    model: TypeIdx,
    fields: Vec<(usize, TypeIdx)>,
    schema: Arc<StoreSchema>,
}

#[derive(Debug, PartialEq, Eq)]
struct StoreSchema {
    fields: Vec<(String, TypeIdx)>,
    types: Vec<MirType>,
}

/// Store data with neither AV allocation handles nor program-local type indices.
#[derive(Debug, PartialEq, Eq)]
pub struct StoreState {
    schema: Arc<StoreSchema>,
    fields: Vec<StoreValue>,
}

#[derive(Debug, PartialEq, Eq)]
enum StoreValue {
    Scalar(MirConst),
    Record(Vec<Self>),
    List(Vec<Self>),
    Variant(u32, Option<Box<Self>>),
    Dynamic(DynType, Box<Self>),
    /// Entry order: a scalar key alternates with its value.
    Object(Vec<Self>),
}

impl StoreLayout {
    pub fn new(program: &MirModule, cell: u32, fields: &[String]) -> Result<Self, String> {
        let model = program
            .globals
            .get(cell as usize)
            .filter(|global| global.mutable)
            .ok_or("global.shared-store: missing checked model cell")?;
        let Some(MirType::Record(record)) = program.types.get(model.ty as usize) else {
            return Err("global.shared-store: checked model must be a record".into());
        };
        let mut types = Vec::new();
        let mut ids = BTreeMap::new();
        let mut local_fields = Vec::new();
        let mut schema_fields = Vec::new();
        for name in fields {
            let (index, field) = record
                .fields
                .iter()
                .enumerate()
                .find(|(_, field)| &field.name == name)
                .ok_or_else(|| format!("global.shared-store: missing model field {name}"))?;
            local_fields.push((index, field.ty));
            let canonical = canonical_type(program, field.ty, &mut types, &mut ids)?;
            schema_fields.push((name.clone(), canonical));
        }
        Ok(Self {
            cell,
            name: model.name.clone(),
            model: model.ty,
            fields: local_fields,
            schema: Arc::new(StoreSchema {
                fields: schema_fields,
                types,
            }),
        })
    }
}

fn canonical_type(
    program: &MirModule,
    local: TypeIdx,
    types: &mut Vec<MirType>,
    ids: &mut BTreeMap<TypeIdx, TypeIdx>,
) -> Result<TypeIdx, String> {
    if let Some(index) = ids.get(&local) {
        return Ok(*index);
    }
    let index = types.len() as TypeIdx;
    ids.insert(local, index);
    types.push(MirType::Unit);
    let mut ty = program.types.get(local as usize).ok_or(INVALID)?.clone();
    match &mut ty {
        MirType::Record(record) => {
            for field in &mut record.fields {
                field.ty = canonical_type(program, field.ty, types, ids)?;
            }
        }
        MirType::Variant(variant) => {
            for arm in &mut variant.arms {
                if let Some(payload) = &mut arm.payload {
                    *payload = canonical_type(program, *payload, types, ids)?;
                }
            }
        }
        MirType::List(list) => list.elem = canonical_type(program, list.elem, types, ids)?,
        // PLAN-1348: the length is part of the canonical identity.
        MirType::Array(array) => array.elem = canonical_type(program, array.elem, types, ids)?,
        MirType::I32
        | MirType::Bool
        | MirType::I64
        | MirType::U64
        | MirType::I8
        | MirType::U8
        | MirType::U32
        | MirType::F32
        | MirType::F64
        | MirType::Char
        | MirType::Str
        | MirType::Nil
        | MirType::Dyn => {}
        _ => return Err("global.shared-store: field type cannot cross widget programs".into()),
    }
    types[index as usize] = ty;
    Ok(index)
}

impl ProgramSnapshot {
    fn validate_store_cell(&self, layout: &StoreLayout) -> Result<(), String> {
        if !self.initialized()
            || self.host_inputs.contains(&layout.cell)
            || !self
                .global_at(layout.cell as usize)
                .is_some_and(|global| {
                    global.mutable && global.name == layout.name && global.ty == layout.model
                })
        {
            return Err("global.shared-store: invalid Store model cell".into());
        }
        Ok(())
    }

    pub fn capture_store(
        &self,
        layout: &StoreLayout,
        max_bytes: usize,
    ) -> Result<StoreState, String> {
        self.validate_store_cell(layout)?;
        let cells = self.cells.borrow();
        let Some(Value::Record(model)) = cells
            .get(layout.cell as usize)
            .and_then(Option::as_ref)
            .map(|cell| &cell.value)
        else {
            return Err(INVALID.into());
        };
        let mut remaining = max_bytes;
        let mut fields = Vec::with_capacity(layout.fields.len());
        for &(index, _) in &layout.fields {
            let value = model.fields.get(index).ok_or(INVALID)?;
            let bytes = value
                .deep_size_capped(&mut 0, remaining)
                .ok_or("global.shared-store: values exceed the transfer byte limit")?;
            remaining -= bytes;
            fields.push(StoreValue::capture(value, 0)?);
        }
        Ok(StoreState {
            schema: layout.schema.clone(),
            fields,
        })
    }

    pub fn install_store(
        &self,
        program: &MirModule,
        layout: &StoreLayout,
        state: &StoreState,
    ) -> Result<(), String> {
        self.validate_store_cell(layout)?;
        if state.schema != layout.schema {
            return Err("global.shared-store: incompatible consumer layouts".into());
        }
        let mut cells = self.cells.borrow_mut();
        let cell = cells
            .get_mut(layout.cell as usize)
            .and_then(Option::as_mut)
            .ok_or(INVALID)?;
        let Value::Record(model) = &cell.value else {
            return Err(INVALID.into());
        };
        let mut fields = model.fields.clone();
        let arena = StrArena::new();
        for (&(index, ty), value) in layout.fields.iter().zip(&state.fields) {
            *fields.get_mut(index).ok_or(INVALID)? = value.restore(program, ty, &arena)?;
        }
        cell.value = Value::Record(Rc::new(RecordValue {
            ty: model.ty,
            fields,
        }));
        Ok(())
    }
}

impl StoreValue {
    fn capture(value: &Value, depth: u32) -> Result<Self, String> {
        if depth > crate::dynamic::MAX_DYN_DEPTH {
            return Err(DEPTH.into());
        }
        let children = |values: &[Value]| {
            values
                .iter()
                .map(|value| Self::capture(value, depth + 1))
                .collect::<Result<Vec<_>, _>>()
        };
        let scalar = match value {
            Value::I32(value) => MirConst::I32(*value),
            Value::Bool(value) => MirConst::Bool(*value),
            Value::I64(value) => MirConst::I64(*value),
            Value::U64(value) => MirConst::U64(*value),
            Value::I8(value) => MirConst::I8(*value),
            Value::U8(value) => MirConst::U8(*value),
            Value::U32(value) => MirConst::U32(*value),
            Value::F32(value) => MirConst::F32Bits(value.to_bits()),
            Value::F64(value) => MirConst::F64Bits(value.to_bits()),
            Value::Char(value) => MirConst::Char(*value),
            Value::Str(value) => MirConst::Str(value.bytes().into()),
            Value::Nil => MirConst::Nil,
            Value::Record(record) => return Ok(Self::Record(children(&record.fields)?)),
            Value::List(list) => return Ok(Self::List(children(&list.rc.borrow().elems)?)),
            Value::Variant(variant) => {
                let payload = variant
                    .payload
                    .as_deref()
                    .map(|value| Self::capture(value, depth + 1))
                    .transpose()?
                    .map(Box::new);
                return Ok(Self::Variant(variant.disc, payload));
            }
            Value::Dyn(value) => {
                let payload = Self::capture(value.as_value(), depth + 1)?;
                return Ok(Self::Dynamic(value.ty().clone(), Box::new(payload)));
            }
            // A `List` row is a bare object; its keys go handle-free too.
            Value::Object(object) => {
                let mut entries = Vec::new();
                for (key, value) in object.borrow().entries.iter() {
                    let key = match key {
                        ObjectKey::Text(text) => MirConst::Str(text.bytes().into()),
                        ObjectKey::Int(value) => MirConst::I32(*value),
                        ObjectKey::Bool(value) => MirConst::Bool(*value),
                    };
                    entries.push(Self::Scalar(key));
                    entries.push(Self::capture(value, depth + 1)?);
                }
                return Ok(Self::Object(entries));
            }
            _ => return Err(INVALID.into()),
        };
        Ok(Self::Scalar(scalar))
    }

    fn restore(&self, program: &MirModule, ty: TypeIdx, arena: &StrArena) -> Result<Value, String> {
        let layout = program.types.get(ty as usize).ok_or(INVALID)?;
        Ok(match (self, layout) {
            (Self::Scalar(MirConst::I32(value)), MirType::I32) => Value::I32(*value),
            (Self::Scalar(MirConst::Bool(value)), MirType::Bool) => Value::Bool(*value),
            (Self::Scalar(MirConst::I64(value)), MirType::I64) => Value::I64(*value),
            (Self::Scalar(MirConst::U64(value)), MirType::U64) => Value::U64(*value),
            (Self::Scalar(MirConst::I8(value)), MirType::I8) => Value::I8(*value),
            (Self::Scalar(MirConst::U8(value)), MirType::U8) => Value::U8(*value),
            (Self::Scalar(MirConst::U32(value)), MirType::U32) => Value::U32(*value),
            (Self::Scalar(MirConst::F32Bits(value)), MirType::F32) => {
                Value::F32(f32::from_bits(*value))
            }
            (Self::Scalar(MirConst::F64Bits(value)), MirType::F64) => {
                Value::F64(f64::from_bits(*value))
            }
            (Self::Scalar(MirConst::Char(value)), MirType::Char) => Value::Char(*value),
            (Self::Scalar(MirConst::Str(value)), MirType::Str) => Value::Str(arena.alloc(value)),
            (Self::Scalar(MirConst::Nil), MirType::Nil) => Value::Nil,
            (Self::Record(values), MirType::Record(record))
                if values.len() == record.fields.len() =>
            {
                let fields = values
                    .iter()
                    .zip(&record.fields)
                    .map(|(value, field)| value.restore(program, field.ty, arena))
                    .collect::<Result<_, _>>()?;
                Value::Record(Rc::new(RecordValue { ty, fields }))
            }
            (Self::List(values), MirType::List(list)) => {
                let items = values
                    .iter()
                    .map(|value| value.restore(program, list.elem, arena))
                    .collect::<Result<_, _>>()?;
                Value::List(
                    arena
                        .try_alloc_list(items, 0)
                        .map_err(|_| "global.shared-store: list allocation failed")?,
                )
            }
            // PLAN-1348: a stored array restores only with exactly `len`
            // elements; the buffer is marked fixed.
            (Self::List(values), MirType::Array(array)) => {
                if values.len() != array.len as usize {
                    return Err(format!(
                        "global.shared-store: fixed-length array needs exactly {} element(s), got {}",
                        array.len,
                        values.len()
                    ));
                }
                let items = values
                    .iter()
                    .map(|value| value.restore(program, array.elem, arena))
                    .collect::<Result<_, _>>()?;
                let handle = arena
                    .try_alloc_list(items, array.len as usize)
                    .map_err(|_| "global.shared-store: array allocation failed")?;
                handle.rc.borrow_mut().fixed = true;
                Value::List(handle)
            }
            (Self::Variant(disc, value), MirType::Variant(variant)) => {
                let arm = variant.arms.get(*disc as usize).ok_or(INVALID)?;
                let payload = match (value, arm.payload) {
                    (Some(value), Some(ty)) => Some(Rc::new(value.restore(program, ty, arena)?)),
                    (None, None) => None,
                    _ => return Err(INVALID.into()),
                };
                Value::Variant(VariantValue {
                    ty,
                    disc: *disc,
                    payload,
                })
            }
            (Self::Dynamic(_, _), MirType::Dyn) => {
                return self.restore_dynamic(program, &DynType::Dyn, arena)
            }
            _ => return Err(INVALID.into()),
        })
    }

    fn restore_dynamic(
        &self,
        program: &MirModule,
        ty: &DynType,
        arena: &StrArena,
    ) -> Result<Value, String> {
        match (self, ty) {
            (Self::Dynamic(descriptor, payload), DynType::Dyn) => {
                let value = payload.restore_dynamic(program, descriptor, arena)?;
                let packed = DynValue::pack(value, descriptor.clone()).map_err(|error| {
                    format!(
                        "global.shared-store: invalid dynamic field ({})",
                        error.code()
                    )
                })?;
                Ok(Value::Dyn(Rc::new(packed)))
            }
            (Self::List(items), DynType::Dyn) => {
                let items = items
                    .iter()
                    .map(|item| item.restore_dynamic(program, &DynType::Dyn, arena))
                    .collect::<Result<_, _>>()?;
                arena
                    .try_alloc_list(items, 0)
                    .map(Value::List)
                    .map_err(|_| "global.shared-store: list allocation failed".into())
            }
            (Self::List(items), DynType::List(elem)) => {
                let items = items
                    .iter()
                    .map(|item| item.restore_dynamic(program, elem, arena))
                    .collect::<Result<_, _>>()?;
                arena
                    .try_alloc_list(items, 0)
                    .map(Value::List)
                    .map_err(|_| "global.shared-store: list allocation failed".into())
            }
            (Self::Scalar(value), _) => Ok(match value {
                MirConst::I32(value) => Value::I32(*value),
                MirConst::Bool(value) => Value::Bool(*value),
                MirConst::I64(value) => Value::I64(*value),
                MirConst::U64(value) => Value::U64(*value),
                MirConst::I8(value) => Value::I8(*value),
                MirConst::U8(value) => Value::U8(*value),
                MirConst::U32(value) => Value::U32(*value),
                MirConst::F32Bits(value) => Value::F32(f32::from_bits(*value)),
                MirConst::F64Bits(value) => Value::F64(f64::from_bits(*value)),
                MirConst::Char(value) => Value::Char(*value),
                MirConst::Str(value) => Value::Str(arena.alloc(value)),
                MirConst::Nil => Value::Nil,
            }),
            (Self::Record(_), DynType::Record { .. } | DynType::Handle { .. })
            | (Self::Variant(_, _), DynType::Variant { .. }) => {
                let index = program
                    .types
                    .iter()
                    .position(|candidate| match (candidate, ty) {
                        (
                            MirType::Record(record),
                            DynType::Record { owner, name, .. }
                            | DynType::Handle { owner, name },
                        ) => record.owner_module == *owner && record.name == *name,
                        (MirType::Variant(variant), DynType::Variant { owner, name, .. }) => {
                            variant.owner_module == *owner && variant.name == *name
                        }
                        _ => false,
                    })
                    .ok_or(
                        "global.shared-store: missing dynamic field type in the checked program",
                    )?;
                self.restore(program, index as TypeIdx, arena)
            }
            (entries @ Self::Object(_), DynType::Object | DynType::Dyn) => {
                entries.restore_object(program, arena)
            }
            _ => Err(INVALID.into()),
        }
    }

    fn restore_object(&self, program: &MirModule, arena: &StrArena) -> Result<Value, String> {
        let Self::Object(entries) = self else {
            return Err(INVALID.into());
        };
        let mut out = Vec::with_capacity(entries.len() / 2);
        for pair in entries.chunks_exact(2) {
            let key = match &pair[0] {
                Self::Scalar(MirConst::Str(text)) => ObjectKey::Text(arena.alloc(text)),
                Self::Scalar(MirConst::I32(value)) => ObjectKey::Int(*value),
                Self::Scalar(MirConst::Bool(value)) => ObjectKey::Bool(*value),
                _ => return Err(INVALID.into()),
            };
            out.push((key, pair[1].restore_dynamic(program, &DynType::Dyn, arena)?));
        }
        Ok(Value::Object(Rc::new(std::cell::RefCell::new(
            ObjectData { entries: out },
        ))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::abc_verify::admit_unit_mir;
    use crate::av::GlobalValue;
    use crate::contract::AV_PROFILE;
    use crate::function_code::FunctionCode;
    use crate::mir::{
        ArrayTypeRef, FnSig, MirBlock, MirFieldDef, MirFunction, MirGlobal, MirInstr, MirSlot,
        MirType, OwnerScope, RecordTypeRef, SlotKind, Terminator,
    };

    fn make_entry_unit(owner: &OwnerScope) -> Arc<FunctionCode> {
        let mut u = MirModule::new(owner.clone());
        u.profile = AV_PROFILE.to_string();
        u.is_unit = true;
        let t_i32 = u.intern_type(MirType::I32);
        let sig_ty = u.intern_type(MirType::Fn(FnSig {
            params: vec![],
            result: t_i32,
        }));
        let c0 = u.intern_const(MirConst::I32(0));
        u.funcs.push(MirFunction {
            owner: owner.clone(),
            name: "main".into(),
            sig: sig_ty,
            slots: vec![MirSlot {
                name: Some("res".into()),
                kind: SlotKind::Local,
                ty: t_i32,
            }],
            blocks: vec![MirBlock {
                instrs: vec![MirInstr::Const { dst: 0, value: c0 }],
                term: Terminator::Return { value: 0 },
            }],
            entry: 0,
            source_snapshot: 1,
            spans: vec![],
            env: None,
        });
        let loaded = admit_unit_mir(u, owner).unwrap();
        Arc::new(FunctionCode::admit_unit(loaded, 1).unwrap())
    }

    fn make_store_module(cell_len: u32, shift_type_ids: bool) -> (MirModule, TypeIdx) {
        let mut mir = MirModule::new(OwnerScope {
            schema: crate::contract::MIR_SCHEMA.to_string(),
            module: if shift_type_ids {
                "consumer".into()
            } else {
                "producer".into()
            },
        });
        if shift_type_ids {
            // Shift every consumer TypeIdx relative to producer so Store recovery
            // must canonicalize rather than reuse local TypeIdx integers.
            mir.intern_type(MirType::Bool);
            mir.intern_type(MirType::I64);
            mir.intern_type(MirType::Str);
        }
        let t_i32 = mir.intern_type(MirType::I32);
        let t_cells = mir.intern_type(MirType::Array(ArrayTypeRef {
            len: cell_len,
            elem: t_i32,
        }));
        let t_row2 = mir.intern_type(MirType::Array(ArrayTypeRef {
            len: 2,
            elem: t_i32,
        }));
        let t_mat = mir.intern_type(MirType::Array(ArrayTypeRef {
            len: 2,
            elem: t_row2,
        }));
        let t_rec = mir.intern_type(MirType::Record(RecordTypeRef {
            owner_module: "store.grid".into(),
            name: "GridModel".into(),
            fields: vec![
                MirFieldDef {
                    name: "tag".into(),
                    ty: t_i32,
                },
                MirFieldDef {
                    name: "cells".into(),
                    ty: t_cells,
                },
                MirFieldDef {
                    name: "matrix".into(),
                    ty: t_mat,
                },
            ],
        }));
        mir.globals.push(MirGlobal {
            name: "Grid".into(),
            ty: t_rec,
            mutable: true,
        });
        (mir, t_rec)
    }

    fn alloc_fixed(elems: Vec<Value>) -> Value {
        let arena = StrArena::new();
        let len = elems.len();
        let h = arena.try_alloc_list(elems, len).unwrap();
        h.rc.borrow_mut().fixed = true;
        Value::List(h)
    }

    fn make_snapshot(mir: &MirModule, rec_ty: TypeIdx, tag: i32, cells: Vec<i32>, mat: [[i32; 2]; 2]) -> ProgramSnapshot {
        let main_fn = make_entry_unit(&mir.owner);
        let snap = ProgramSnapshot::link_with_globals(
            vec![main_fn],
            "main",
            1,
            vec![],
            mir.globals.clone(),
            &[],
        )
        .unwrap();
        let cells_v = alloc_fixed(cells.into_iter().map(Value::I32).collect());
        let row0 = alloc_fixed(vec![Value::I32(mat[0][0]), Value::I32(mat[0][1])]);
        let row1 = alloc_fixed(vec![Value::I32(mat[1][0]), Value::I32(mat[1][1])]);
        let mat_v = alloc_fixed(vec![row0, row1]);
        let model = Value::Record(Rc::new(RecordValue {
            ty: rec_ty,
            fields: vec![Value::I32(tag), cells_v, mat_v],
        }));
        *snap.cells.borrow_mut() = vec![Some(GlobalValue::plain(model))];
        snap.initialization.set(crate::program_snapshot::InitState::Ready);
        snap
    }

    fn read_model(snap: &ProgramSnapshot) -> (i32, Vec<i32>, bool, Vec<(Vec<i32>, bool)>, bool) {
        let cells = snap.cells.borrow();
        let Value::Record(rec) = &cells[0].as_ref().unwrap().value else {
            panic!("expected record");
        };
        let Value::I32(tag) = rec.fields[0] else {
            panic!("expected i32 tag");
        };
        let Value::List(ref arr) = rec.fields[1] else {
            panic!("expected cells list");
        };
        let arr_fixed = arr.rc.borrow().fixed;
        let arr_vals: Vec<i32> = arr
            .rc
            .borrow()
            .elems
            .iter()
            .map(|v| match v {
                Value::I32(n) => *n,
                _ => panic!("expected i32 element"),
            })
            .collect();
        let Value::List(ref mat) = rec.fields[2] else {
            panic!("expected matrix list");
        };
        let mat_fixed = mat.rc.borrow().fixed;
        let rows = mat
            .rc
            .borrow()
            .elems
            .iter()
            .map(|r| {
                let Value::List(ref inner) = r else {
                    panic!("expected inner fixed row");
                };
                let fixed = inner.rc.borrow().fixed;
                let vals = inner
                    .rc
                    .borrow()
                    .elems
                    .iter()
                    .map(|v| match v {
                        Value::I32(n) => *n,
                        _ => panic!("expected i32 cell"),
                    })
                    .collect();
                (vals, fixed)
            })
            .collect();
        (tag, arr_vals, arr_fixed, rows, mat_fixed)
    }

    #[test]
    fn reindexed_consumer_restores_fixed_arrays_and_preserves_fixed_flags() {
        let (prod_mir, prod_rec) = make_store_module(3, false);
        let (cons_mir, cons_rec) = make_store_module(3, true);
        assert_ne!(prod_rec, cons_rec, "local TypeIdx must differ");

        let fields = ["tag".to_string(), "cells".to_string(), "matrix".to_string()];
        let prod_layout = StoreLayout::new(&prod_mir, 0, &fields).unwrap();
        let cons_layout = StoreLayout::new(&cons_mir, 0, &fields).unwrap();

        let prod_snap = make_snapshot(&prod_mir, prod_rec, 7, vec![10, 20, 30], [[1, 2], [3, 4]]);
        let cons_snap = make_snapshot(&cons_mir, cons_rec, 0, vec![0, 0, 0], [[0, 0], [0, 0]]);

        let state = prod_snap.capture_store(&prod_layout, 4096).unwrap();
        cons_snap
            .install_store(&cons_mir, &cons_layout, &state)
            .unwrap();

        let (tag, arr_vals, arr_fixed, rows, mat_fixed) = read_model(&cons_snap);
        assert_eq!(tag, 7);
        assert_eq!(arr_vals, vec![10, 20, 30]);
        assert!(arr_fixed, "outer [3]int must retain fixed flag");
        assert!(mat_fixed, "outer [2][2]int must retain fixed flag");
        assert_eq!(rows, vec![(vec![1, 2], true), (vec![3, 4], true)]);
    }

    #[test]
    fn incompatible_length_schema_rejects_without_mutating_consumer() {
        let (prod_mir, prod_rec) = make_store_module(3, false);
        let (cons_mir, cons_rec) = make_store_module(4, true);

        let fields = ["tag".to_string(), "cells".to_string(), "matrix".to_string()];
        let prod_layout = StoreLayout::new(&prod_mir, 0, &fields).unwrap();
        let cons_layout = StoreLayout::new(&cons_mir, 0, &fields).unwrap();

        let prod_snap = make_snapshot(&prod_mir, prod_rec, 7, vec![10, 20, 30], [[1, 2], [3, 4]]);
        let cons_snap = make_snapshot(&cons_mir, cons_rec, 99, vec![5, 6, 7, 8], [[9, 9], [9, 9]]);

        let state = prod_snap.capture_store(&prod_layout, 4096).unwrap();
        let err = cons_snap
            .install_store(&cons_mir, &cons_layout, &state)
            .unwrap_err();
        assert_eq!(err, "global.shared-store: incompatible consumer layouts");

        let (tag, arr_vals, _, _, _) = read_model(&cons_snap);
        assert_eq!(tag, 99);
        assert_eq!(arr_vals, vec![5, 6, 7, 8]);
    }

    #[test]
    fn same_schema_corrupted_array_lengths_reject_atomically() {
        let (prod_mir, prod_rec) = make_store_module(3, false);
        let (cons_mir, cons_rec) = make_store_module(3, true);

        let fields = ["tag".to_string(), "cells".to_string(), "matrix".to_string()];
        let prod_layout = StoreLayout::new(&prod_mir, 0, &fields).unwrap();
        let cons_layout = StoreLayout::new(&cons_mir, 0, &fields).unwrap();

        let prod_snap = make_snapshot(&prod_mir, prod_rec, 7, vec![10, 20, 30], [[1, 2], [3, 4]]);
        let cons_snap = make_snapshot(&cons_mir, cons_rec, 99, vec![5, 6, 7], [[9, 9], [8, 8]]);

        let base = prod_snap.capture_store(&prod_layout, 4096).unwrap();

        // Corrupt outer `[3]i32` length alongside a preceding scalar change.
        let mut bad_outer = StoreState {
            schema: base.schema.clone(),
            fields: vec![
                StoreValue::Scalar(MirConst::I32(42)),
                StoreValue::List(vec![
                    StoreValue::Scalar(MirConst::I32(1)),
                    StoreValue::Scalar(MirConst::I32(2)),
                ]),
                StoreValue::List(vec![
                    StoreValue::List(vec![
                        StoreValue::Scalar(MirConst::I32(1)),
                        StoreValue::Scalar(MirConst::I32(2)),
                    ]),
                    StoreValue::List(vec![
                        StoreValue::Scalar(MirConst::I32(3)),
                        StoreValue::Scalar(MirConst::I32(4)),
                    ]),
                ]),
            ],
        };
        let err_outer = cons_snap
            .install_store(&cons_mir, &cons_layout, &bad_outer)
            .unwrap_err();
        assert_eq!(
            err_outer,
            "global.shared-store: fixed-length array needs exactly 3 element(s), got 2"
        );
        let (tag, arr_vals, arr_fixed, rows, _) = read_model(&cons_snap);
        assert_eq!(tag, 99);
        assert_eq!(arr_vals, vec![5, 6, 7]);
        assert!(arr_fixed);
        assert_eq!(rows, vec![(vec![9, 9], true), (vec![8, 8], true)]);

        // Corrupt an inner `[2]i32` row length inside `[2][2]i32`.
        bad_outer.fields[1] = StoreValue::List(vec![
            StoreValue::Scalar(MirConst::I32(1)),
            StoreValue::Scalar(MirConst::I32(2)),
            StoreValue::Scalar(MirConst::I32(3)),
        ]);
        bad_outer.fields[2] = StoreValue::List(vec![
            StoreValue::List(vec![
                StoreValue::Scalar(MirConst::I32(1)),
                StoreValue::Scalar(MirConst::I32(2)),
            ]),
            StoreValue::List(vec![StoreValue::Scalar(MirConst::I32(3))]),
        ]);
        let err_inner = cons_snap
            .install_store(&cons_mir, &cons_layout, &bad_outer)
            .unwrap_err();
        assert_eq!(
            err_inner,
            "global.shared-store: fixed-length array needs exactly 2 element(s), got 1"
        );
        let (tag, arr_vals, _, rows, _) = read_model(&cons_snap);
        assert_eq!(tag, 99);
        assert_eq!(arr_vals, vec![5, 6, 7]);
        assert_eq!(rows, vec![(vec![9, 9], true), (vec![8, 8], true)]);
    }
}
