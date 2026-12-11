use std::cell::RefCell;
use std::collections::HashSet;
use std::mem::size_of;
use std::rc::Rc;
use std::time::Instant;

use crate::av::{ExecLimits, GlobalValue};
use crate::closures::ClosureEnv;
use crate::contract::{ListBuf, ListHandle, ObjectData, Value};

enum Buffer {
    List(ListHandle, ListBuf),
    Object(Rc<RefCell<ObjectData>>, ObjectData),
    Environment(Rc<RefCell<ClosureEnv>>, ClosureEnv),
}

pub(super) struct HeapCheckpoint(Vec<Buffer>);

impl HeapCheckpoint {
    pub(super) fn capture<'a>(
        cells: impl Iterator<Item = &'a GlobalValue>,
        limits: &ExecLimits,
    ) -> Result<Self, String> {
        let start = Instant::now();
        let mut remaining = limits.max_slot_bytes / (size_of::<Value>() * 2);
        let mut charge = |count: usize| -> Result<(), String> {
            remaining = remaining
                .checked_sub(count)
                .ok_or("av.global-transaction: checkpoint exceeded the slot budget")?;
            if start.elapsed() >= limits.wall {
                return Err("av.global-transaction: checkpoint exceeded the wall budget".into());
            }
            Ok(())
        };
        let mut stack = Vec::new();
        let mut buffers = Vec::new();
        let mut seen = HashSet::new();
        for cell in cells {
            charge(1)?;
            stack.push(cell.value.clone());
            if let Some(env) = cell.closure_environment() {
                if seen.insert(Rc::as_ptr(env) as usize) {
                    let fields = env.borrow();
                    charge(1 + fields.field_count())?;
                    stack.extend(
                        (0..fields.field_count()).filter_map(|index| fields.field(index).cloned()),
                    );
                    buffers.push(Buffer::Environment(env.clone(), fields.clone()));
                }
            }
        }
        while let Some(value) = stack.pop() {
            match value {
                Value::List(list) if seen.insert(Rc::as_ptr(&list.rc) as usize) => {
                    let data = list.rc.borrow();
                    charge(1 + data.elems.len())?;
                    stack.extend(data.elems.iter().cloned());
                    buffers.push(Buffer::List(list.clone(), data.clone()));
                }
                Value::Object(object) if seen.insert(Rc::as_ptr(&object) as usize) => {
                    let data = object.borrow();
                    charge(1 + data.entries.len())?;
                    stack.extend(data.entries.iter().map(|(_, value)| value.clone()));
                    buffers.push(Buffer::Object(object.clone(), data.clone()));
                }
                Value::Record(record) if seen.insert(Rc::as_ptr(&record) as usize) => {
                    charge(record.fields.len())?;
                    stack.extend(record.fields.iter().cloned());
                }
                Value::Variant(arm) => {
                    if let Some(value) = arm.payload {
                        if seen.insert(Rc::as_ptr(&value) as usize) {
                            charge(1)?;
                            stack.push(value.as_ref().clone());
                        }
                    }
                }
                Value::Dyn(value) if seen.insert(Rc::as_ptr(&value) as usize) => {
                    charge(1)?;
                    stack.push(value.as_value().clone());
                }
                _ => {}
            }
        }
        Ok(Self(buffers))
    }

    pub(super) fn restore(self) {
        for buffer in self.0 {
            match buffer {
                Buffer::List(list, previous) => *list.rc.borrow_mut() = previous,
                Buffer::Object(object, previous) => *object.borrow_mut() = previous,
                Buffer::Environment(env, previous) => *env.borrow_mut() = previous,
            }
        }
    }
}
