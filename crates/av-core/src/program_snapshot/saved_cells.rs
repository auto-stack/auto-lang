use std::rc::{Rc, Weak};

use crate::av::GlobalValue;
use crate::contract::{RecordValue, Value};
use crate::mir::{MirModule, MirType};
use crate::owned_text::StrArena;

use super::ProgramSnapshot;

/// Guest values captured from specific verified cells in one live snapshot.
/// This storage carries the values' ownership without admitting raw host data.
#[derive(Clone)]
pub struct SavedGlobalCells {
    owner: Weak<()>,
    cells: Vec<(usize, Option<GlobalValue>)>,
}

impl SavedGlobalCells {
    /// Observe a captured value by its position in the saved cell group.
    pub fn value_at(&self, index: usize) -> Option<&Value> {
        self.cells.get(index)?.1.as_ref().map(|cell| &cell.value)
    }

    /// Charge retained state conservatively, including shared references.
    pub fn charge(&self, remaining: &mut usize) -> bool {
        self.cells.iter().all(|(_, value)| {
            let Some(value) = value else { return true };
            let Some(bytes) = value.value.deep_size_capped(&mut 0, *remaining) else {
                return false;
            };
            *remaining -= bytes;
            true
        })
    }
}

impl ProgramSnapshot {
    /// Copy checked Store fields between the root model and an installed child
    /// model. Both cells belong to this program. Child-owned fields stay local.
    pub fn copy_model_fields(
        &self,
        producer: &MirModule,
        source: u32,
        destination: u32,
        fields: &[(usize, usize)],
    ) -> Result<(), String> {
        let layout = |slot: u32| {
            let global = self.globals.get(slot as usize)?;
            let authored = producer.globals.get(slot as usize)?;
            if !global.mutable || global.name != authored.name || global.ty != authored.ty
                || self.host_inputs.contains(&slot)
            {
                return None;
            }
            match producer.types.get(global.ty as usize) {
                Some(MirType::Record(layout)) => Some(layout),
                _ => None,
            }
        };
        if !self.initialized() {
            return Err("global.shared-store: models are not initialized".into());
        }
        let from_layout = layout(source).ok_or("global.shared-store: invalid source model")?;
        let to_layout = layout(destination).ok_or("global.shared-store: invalid destination model")?;
        let mut cells = self.cells.borrow_mut();
        let record = |slot| match &cells.get(slot as usize)?.as_ref()?.value {
            Value::Record(record) => Some(record),
            _ => None,
        };
        let from = record(source).ok_or("global.shared-store: missing source model")?;
        let to = record(destination).ok_or("global.shared-store: missing destination model")?;
        let mut candidate = to.fields.clone();
        let arena = StrArena::new();
        for &(read, write) in fields {
            let Some((left, right)) = from_layout.fields.get(read).zip(to_layout.fields.get(write)) else {
                return Err("global.shared-store: model field is out of range".into());
            };
            if left.ty != right.ty
                && !record_copy_compatible(producer, left.ty, right.ty)
            {
                return Err(format!(
                    "global.shared-store: incompatible checked field types for `{}` -> `{}` (type #{} vs #{}, {} vs {})",
                    left.name,
                    right.name,
                    left.ty,
                    right.ty,
                    ty_text(producer, left.ty),
                    ty_text(producer, right.ty)
                ));
            }
            let value = from.fields.get(read).ok_or("global.shared-store: missing source field")?;
            let slot = candidate.get_mut(write).ok_or("global.shared-store: missing destination field")?;
            *slot = match value {
                Value::List(list) => {
                    let items = list.rc.borrow().elems.clone();
                    Value::List(arena.try_alloc_list(items, 0)
                        .map_err(|_| "global.shared-store: list allocation failed")?)
                }
                value => value.clone(),
            };
        }
        let model = Value::Record(Rc::new(RecordValue { ty: to.ty, fields: candidate }));
        cells[destination as usize].as_mut().expect("checked model").value = model;
        Ok(())
    }

    /// PLAN-120：把一条标量写进已初始化记录的字段（宿主回写受检子件 model
    /// 的唯一入口）。调用方负责先把该实例的模型单元装回；这里只做单元可写、
    /// 记录形状与字段标量类型的校验，不做跨单元语义。
    pub fn set_record_field(
        &self,
        module: &MirModule,
        slot: u32,
        field: usize,
        value: Value,
    ) -> Result<(), String> {
        if !self.initialized() {
            return Err("global.record-write: cells are not initialized".into());
        }
        let index = slot as usize;
        let global = self
            .globals
            .get(index)
            .ok_or("global.record-write: unknown cell")?;
        if !global.mutable || self.host_inputs.contains(&slot) {
            return Err("global.record-write: cell is not a live mutable cell".into());
        }
        let layout = match module.types.get(global.ty as usize) {
            Some(MirType::Record(layout)) => layout,
            _ => return Err("global.record-write: cell is not a record".into()),
        };
        let ty = layout
            .fields
            .get(field)
            .ok_or("global.record-write: field is out of range")?
            .ty;
        let compatible = matches!(
            (module.types.get(ty as usize), &value),
            (Some(MirType::I32), Value::I32(_))
                | (Some(MirType::Bool), Value::Bool(_))
                | (Some(MirType::F32), Value::F32(_))
                | (Some(MirType::Str), Value::Str(_))
        );
        if !compatible {
            return Err(format!(
                "global.record-write: field `{}` is not the written scalar kind",
                layout.fields[field].name
            ));
        }
        let mut cells = self.cells.borrow_mut();
        let Some(cell) = cells.get_mut(index).and_then(Option::as_mut) else {
            return Err("global.record-write: missing cell value".into());
        };
        let Value::Record(record) = &cell.value else {
            return Err("global.record-write: cell is not a record value".into());
        };
        if record.fields.len() != layout.fields.len() {
            return Err("global.record-write: record does not match its checked layout".into());
        }
        let mut fields = record.fields.clone();
        fields[field] = value;
        cell.value = Value::Record(Rc::new(RecordValue {
            ty: record.ty,
            fields,
        }));
        Ok(())
    }

    /// Write a string value into a mutable record field by name if the model
    /// declares that `str` field; returns `Ok(false)` when absent.
    pub fn set_model_str_field(
        &self,
        module: &MirModule,
        destination: u32,
        field_name: &str,
        text: &str,
    ) -> Result<bool, String> {
        if !self.initialized() {
            return Err("global.record-write: cells are not initialized".into());
        }
        let index = destination as usize;
        let Some(global) = self.globals.get(index) else {
            return Err("global.record-write: unknown cell".into());
        };
        if !global.mutable || self.host_inputs.contains(&destination) {
            return Err("global.record-write: cell is not a live mutable cell".into());
        }
        let layout = match module.types.get(global.ty as usize) {
            Some(MirType::Record(layout)) => layout,
            _ => return Err("global.record-write: cell is not a record".into()),
        };
        let Some((field_index, field)) = layout
            .fields
            .iter()
            .enumerate()
            .find(|(_, f)| f.name == field_name)
        else {
            return Ok(false);
        };
        if !matches!(module.types.get(field.ty as usize), Some(MirType::Str)) {
            return Ok(false);
        }
        let value = Value::Str(StrArena::new().alloc(text.as_bytes()));
        self.set_record_field(module, destination, field_index, value)?;
        Ok(true)
    }

    pub fn save_global_cells(&self, slots: &[u32]) -> Result<SavedGlobalCells, String> {
        let cells = self.cells.borrow();
        let cells = slots
            .iter()
            .map(|&slot| {
                let index = slot as usize;
                if !self.initialized()
                    || !self.globals.get(index).is_some_and(|global| global.mutable)
                    || self.host_inputs.contains(&slot)
                {
                    return Err(format!(
                        "global.saved: cell #{slot} is not a live mutable cell"
                    ));
                }
                Ok((index, cells[index].clone()))
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(SavedGlobalCells {
            owner: Rc::downgrade(&self.cell_owner),
            cells,
        })
    }

    pub fn install_saved_global_cells(&self, saved: &SavedGlobalCells) -> Result<(), String> {
        if !self.initialized()
            || !saved
                .owner
                .upgrade()
                .is_some_and(|owner| Rc::ptr_eq(&owner, &self.cell_owner))
        {
            return Err("global.saved: saved cells belong to a different snapshot".into());
        }
        let mut cells = self.cells.borrow_mut();
        for (index, value) in &saved.cells {
            cells[*index] = value.clone();
        }
        Ok(())
    }
}

/// PLAN-120（T-14）：AGE 包把同一份 `type R { … }` 声明**复制进每个单元**
/// （store 的类型在消费单元里必须本单元可见），于是同名记录在不同单元里是
/// 两个 `RecordTypeRef`（owner_module 不同、字段形状相同）。共享 store 的
/// 模型拷贝是**值搬运**，不是类型同一性判定：按「同名 + 同字段形状」放行，
/// 记录仍然是位置布局、可逐字段复制。其余类型保持严格相等。
fn record_copy_compatible(module: &MirModule, left: u32, right: u32) -> bool {
    if left == right {
        return true;
    }
    match (
        module.types.get(left as usize),
        module.types.get(right as usize),
    ) {
        // 动态元素列表与具体元素列表是同一值容器（见 `mir_verify::ty_equiv`）。
        (Some(MirType::List(a)), Some(MirType::List(b))) => {
            matches!(module.types.get(a.elem as usize), Some(MirType::Dyn))
                || matches!(module.types.get(b.elem as usize), Some(MirType::Dyn))
                || record_copy_compatible(module, a.elem, b.elem)
        }
        // PLAN-1348: a fixed-length array copies only into an array of the
        // SAME length and element shape; a list never copies into an array
        // (and vice versa) — they are different types.
        (Some(MirType::Array(a)), Some(MirType::Array(b))) => {
            a.len == b.len && record_copy_compatible(module, a.elem, b.elem)
        }
        // 记录按**位置布局**搬运：字段名/序/形状一致即可复制。名字不比较——
        // 单元副本的记录名带模块前缀（`t_rec_t3_<unit>_R`），同名声明在
        // 两个单元里名字本来就不同。
        (Some(MirType::Record(a)), Some(MirType::Record(b))) => {
            a.fields.len() == b.fields.len()
                && a.fields
                    .iter()
                    .zip(&b.fields)
                    .all(|(x, y)| x.name == y.name && record_copy_compatible(module, x.ty, y.ty))
        }
        _ => false,
    }
}
/// PLAN-120（T-14）：诊断用类型渲染（共享 store 拷贝的字段类型对不上时点名）。
fn ty_text(module: &MirModule, ty: u32) -> String {
    match module.types.get(ty as usize) {
        Some(MirType::Record(record)) => format!(
            "record `{}` {{{}}}",
            record.name,
            record
                .fields
                .iter()
                .map(|field| format!("{}: {}", field.name, ty_text(module, field.ty)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Some(MirType::List(list)) => format!("list of {}", ty_text(module, list.elem)),
        Some(MirType::Array(array)) => {
            format!("array of {} [{}]", ty_text(module, array.elem), array.len)
        }
        Some(other) => format!("{other:?}"),
        None => "unknown".to_string(),
    }
}

#[cfg(test)]
mod array_copy_tests {
    use super::*;
    use crate::mir::{ArrayTypeRef, ListTypeRef};

    /// types: 0 = i32, 1 = [2]int, 2 = [3]int, 3 = []int, 4 = [2][2]int, 5 = [2][3]int
    fn module() -> MirModule {
        let mut module = MirModule::new_collections(crate::mir::OwnerScope {
            schema: "auto.mir.av-collections/1".into(),
            module: "array_copy_tests".into(),
        });
        module.types = vec![
            MirType::I32,
            MirType::Array(ArrayTypeRef { len: 2, elem: 0 }),
            MirType::Array(ArrayTypeRef { len: 3, elem: 0 }),
            MirType::List(ListTypeRef { elem: 0 }),
            MirType::Array(ArrayTypeRef { len: 2, elem: 1 }),
            MirType::Array(ArrayTypeRef { len: 2, elem: 2 }),
        ];
        module
    }

    #[test]
    fn an_array_copies_only_into_the_same_length_and_shape() {
        let module = module();
        assert!(record_copy_compatible(&module, 1, 1));
        // two different lengths never copy
        assert!(!record_copy_compatible(&module, 1, 2));
        // an array and a list of the same element never copy into each other
        assert!(!record_copy_compatible(&module, 1, 3));
        assert!(!record_copy_compatible(&module, 3, 1));
        // the row length is part of the grid's shape
        assert!(!record_copy_compatible(&module, 4, 5));
        assert!(record_copy_compatible(&module, 4, 4));
        // a list of a different element still follows the list rule
        assert!(record_copy_compatible(&module, 3, 3));
    }
}
