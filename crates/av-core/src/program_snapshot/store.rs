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
