use std::cell::RefCell;
use std::rc::Rc;

use crate::av::GlobalValue;
use crate::contract::{RecordValue, Value};
use crate::mir::{MirInstr, MirType};
use crate::owned_text::StrArena;
use crate::ExecLimits;

use super::ProgramSnapshot;

/// Data sent by a host binding through a checked input cell. This cannot
/// carry guest references, opaque handles, executable code or raw MIR values.
pub enum HostInput {
    Bool(bool),
    Text(String),
    I32(i32),
    I64(i64),
    U64(u64),
    Record(Vec<(String, HostInput)>),
    List(Vec<HostInput>),
}

impl ProgramSnapshot {
    /// Install input for one invocation. The destination must have been
    /// admitted at link time and the entry must read it at a checked type.
    pub fn with_host_input<T>(
        &self,
        entry: &str,
        cell: u32,
        input: HostInput,
        limits: &ExecLimits,
        invoke: impl FnOnce() -> Result<T, String>,
    ) -> Result<T, String> {
        if !self.initialized() || !self.host_inputs.contains(&cell) {
            return Err("global.host-input: no live input cell for this program".into());
        }
        let code = self
            .code
            .iter()
            .find(|code| code.name() == entry)
            .ok_or("global.host-input: entry is not linked")?;
        let unit = code.unit().module();
        let function = &unit.funcs[unit.entry as usize];
        let ty = function
            .blocks
            .iter()
            .flat_map(|block| &block.instrs)
            .find_map(|instr| match instr {
                MirInstr::GlobalGet { dst, global } if *global == cell => {
                    Some(function.slots[*dst as usize].ty)
                }
                _ => None,
            })
            .ok_or("global.host-input: entry does not read its declared input")?;
        let mut remaining = limits.max_slot_bytes;
        let value = materialize(input, ty, &unit.types, &StrArena::new(), &mut remaining, 0)?;
        let original = self.cells.borrow_mut()[cell as usize].replace(GlobalValue::plain(value));
        let _restore = InputScope {
            cells: &self.cells,
            cell: cell as usize,
            original,
        };
        invoke()
    }
}

struct InputScope<'a> {
    cells: &'a RefCell<Vec<Option<GlobalValue>>>,
    cell: usize,
    original: Option<GlobalValue>,
}

impl Drop for InputScope<'_> {
    fn drop(&mut self) {
        self.cells.borrow_mut()[self.cell] = self.original.take();
    }
}

fn materialize(
    input: HostInput,
    ty: u32,
    types: &[MirType],
    arena: &StrArena,
    remaining: &mut usize,
    depth: u8,
) -> Result<Value, String> {
    if depth >= 64 {
        return Err("global.host-input: nesting budget exceeded".into());
    }
    let cell = std::mem::size_of::<Value>();
    charge(remaining, cell)?;
    match (input, types.get(ty as usize)) {
        (HostInput::Bool(value), Some(MirType::Bool)) => Ok(Value::Bool(value)),
        (HostInput::I32(value), Some(MirType::I32)) => Ok(Value::I32(value)),
        (HostInput::I64(value), Some(MirType::I64)) => Ok(Value::I64(value)),
        (HostInput::U64(value), Some(MirType::U64)) => Ok(Value::U64(value)),
        (HostInput::Text(text), Some(MirType::Str)) => {
            charge(remaining, text.len())?;
            Ok(Value::Str(arena.alloc(text.as_bytes())))
        }
        (HostInput::Record(mut fields), Some(MirType::Record(layout))) => {
            if fields.len() != layout.fields.len() {
                return Err(format!(
                    "global.host-input: incorrect field count for {}",
                    layout.name
                ));
            }
            charge(remaining, std::mem::size_of::<Vec<Value>>())?;
            let mut values = Vec::with_capacity(fields.len());
            for field in &layout.fields {
                let index = fields
                    .iter()
                    .position(|(name, _)| *name == field.name)
                    .ok_or_else(|| format!("global.host-input: missing field {}", field.name))?;
                let input = fields.swap_remove(index).1;
                values.push(materialize(
                    input,
                    field.ty,
                    types,
                    arena,
                    remaining,
                    depth + 1,
                )?);
            }
            Ok(Value::Record(Rc::new(RecordValue { ty, fields: values })))
        }
        (HostInput::List(items), Some(MirType::List(layout))) => {
            charge(remaining, std::mem::size_of::<Vec<Value>>())?;
            if items.len() > u32::MAX as usize || items.len().saturating_mul(cell) > *remaining {
                return Err("global.host-input: size budget exceeded".into());
            }
            let values = items
                .into_iter()
                .map(|input| materialize(input, layout.elem, types, arena, remaining, depth + 1))
                .collect::<Result<Vec<_>, _>>()?;
            arena
                .try_alloc_list(values, 0)
                .map(Value::List)
                .map_err(|_| "global.host-input: list allocation failed".into())
        }
        // PLAN-1348: a fixed-length array takes EXACTLY `len` elements (each
        // dimension is checked before anything is committed); the buffer is
        // marked fixed like a constructed one.
        (HostInput::List(items), Some(MirType::Array(layout))) => {
            charge(remaining, std::mem::size_of::<Vec<Value>>())?;
            if items.len() != layout.len as usize {
                return Err(format!(
                    "global.host-input: fixed-length array needs exactly {} element(s), got {}",
                    layout.len,
                    items.len()
                ));
            }
            if items.len().saturating_mul(cell) > *remaining {
                return Err("global.host-input: size budget exceeded".into());
            }
            let values = items
                .into_iter()
                .map(|input| materialize(input, layout.elem, types, arena, remaining, depth + 1))
                .collect::<Result<Vec<_>, _>>()?;
            let handle = arena
                .try_alloc_list(values, layout.len as usize)
                .map_err(|_| "global.host-input: array allocation failed")?;
            handle.rc.borrow_mut().fixed = true;
            Ok(Value::List(handle))
        }
        _ => Err("global.host-input: value does not match the checked field type".into()),
    }
}

fn charge(remaining: &mut usize, bytes: usize) -> Result<(), String> {
    *remaining = remaining
        .checked_sub(bytes)
        .ok_or("global.host-input: size budget exceeded")?;
    Ok(())
}

#[cfg(test)]
mod array_tests {
    use super::*;

    /// types: 0 = i32, 1 = [3]int, 2 = [3]int (nested row), 3 = [2][3]int, 4 = []int
    fn types() -> Vec<MirType> {
        use crate::mir::ArrayTypeRef;
        vec![
            MirType::I32,
            MirType::Array(ArrayTypeRef { len: 3, elem: 0 }),
            MirType::Array(ArrayTypeRef { len: 3, elem: 0 }),
            MirType::Array(ArrayTypeRef { len: 2, elem: 2 }),
            MirType::List(crate::mir::ListTypeRef { elem: 0 }),
        ]
    }

    fn list(n: i32) -> HostInput {
        HostInput::List((0..n).map(HostInput::I32).collect())
    }

    fn materialize_at(input: HostInput, ty: u32) -> Result<Value, String> {
        let mut remaining = 1 << 20;
        materialize(
            input,
            ty,
            &types(),
            &StrArena::new(),
            &mut remaining,
            0,
        )
    }

    #[test]
    fn fixed_array_takes_exactly_its_length_and_is_sealed() {
        let Value::List(handle) = materialize_at(list(3), 1).expect("3 elements for [3]int") else {
            panic!("expected a list value");
        };
        assert_eq!(handle.rc.borrow().elems.len(), 3);
        assert!(handle.rc.borrow().fixed, "a restored array is fixed");
        for count in [0, 2, 4] {
            let err = materialize_at(list(count), 1).expect_err("wrong length must be refused");
            assert!(
                err.contains("exactly 3 element(s)"),
                "the length must be named: {err}"
            );
        }
    }

    #[test]
    fn every_dimension_is_checked_before_any_commit() {
        let good = HostInput::List(vec![list(3), list(3)]);
        assert!(materialize_at(good, 3).is_ok(), "2 x 3 rows for [2][3]int");
        // The SECOND row is short: refused like the first would be.
        let second_row_short = HostInput::List(vec![list(3), list(2)]);
        let err = materialize_at(second_row_short, 3).expect_err("a short row must be refused");
        assert!(err.contains("exactly 3 element(s)"), "{err}");
        // Three rows for a two-row grid.
        let err = materialize_at(HostInput::List(vec![list(3), list(3), list(3)]), 3)
            .expect_err("three rows for [2][3]int must be refused");
        assert!(err.contains("exactly 2 element(s)"), "{err}");
    }

    #[test]
    fn a_list_field_keeps_its_dynamic_length() {
        // The dynamic list type is unchanged: any length, never fixed.
        for count in [0, 2, 7] {
            let Value::List(handle) = materialize_at(list(count), 4).expect("any length") else {
                panic!("expected a list value");
            };
            assert_eq!(handle.rc.borrow().elems.len(), count as usize);
            assert!(!handle.rc.borrow().fixed);
        }
    }
}
