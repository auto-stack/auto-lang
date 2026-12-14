//! Content-addressed, append-only global type interner (Phase 3 / `SP3-A`, `PLAN-1312`).
//!
//! Replaces module-local dense vector indices (`VT::Rec(usize)`, `VT::List(usize)`, etc.)
//! with stable, order-independent `TypeId` keys derived from canonical structural/nominal
//! type representations (`PortableType`).

use super::resolve::{ResolvedProgram, VT};
use std::collections::BTreeMap;

const MAX_TYPE_DEPTH: usize = 64;
const MAX_VEC_LEN: usize = 4096;
const MAX_NAME_LEN: usize = 4096;
const TYPE_ID_DOMAIN: &[u8] = b"ace.type-id/v1\0";

/// Stable, content-addressed identifier of a [`PortableType`].
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct TypeId(pub u64);

/// Portable, index-free representation covering all 26 [`VT`] variants.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum PortableType {
    Unit,
    I8,
    U8,
    I32,
    U32,
    I64,
    U64,
    F32,
    F64,
    Bool,
    Char,
    Str,
    StrOwned,
    Nil,
    Dyn,
    Rec {
        name: String,
    },
    List(Box<PortableType>),
    Array {
        len: u32,
        elem: Box<PortableType>,
    },
    Tuple(Vec<PortableType>),
    Object(Box<PortableType>),
    Variant {
        name: String,
    },
    Function {
        params: Vec<PortableType>,
        result: Box<PortableType>,
    },
    Task {
        name: String,
    },
    TaskRef(Box<PortableType>),
    Future {
        name: String,
    },
    Deferred(Box<PortableType>),
    ExternHandle {
        name: String,
    },
}

fn write_len_str(s: &str, out: &mut Vec<u8>) {
    out.extend_from_slice(&(s.len() as u64).to_le_bytes());
    out.extend_from_slice(s.as_bytes());
}

fn hash64_domain(domain: &[u8], body: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in domain.iter().chain(body.iter()) {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    // SplitMix64 avalanche finalizer for stronger bit dispersion in BTree keys.
    h ^= h >> 30;
    h = h.wrapping_mul(0xbf58476d1ce4e5b9);
    h ^= h >> 27;
    h = h.wrapping_mul(0x94d049bb133111eb);
    h ^ (h >> 31)
}

impl PortableType {
    /// Emit span-free canonical byte representation of this type.
    pub fn write_canonical(&self, out: &mut Vec<u8>) {
        match self {
            PortableType::Unit => out.push(0x01),
            PortableType::I8 => out.push(0x02),
            PortableType::U8 => out.push(0x03),
            PortableType::I32 => out.push(0x04),
            PortableType::U32 => out.push(0x05),
            PortableType::I64 => out.push(0x06),
            PortableType::U64 => out.push(0x07),
            PortableType::F32 => out.push(0x08),
            PortableType::F64 => out.push(0x09),
            PortableType::Bool => out.push(0x0a),
            PortableType::Char => out.push(0x0b),
            PortableType::Str => out.push(0x0c),
            PortableType::StrOwned => out.push(0x0d),
            PortableType::Nil => out.push(0x0e),
            PortableType::Dyn => out.push(0x0f),
            PortableType::Rec { name } => {
                out.push(0x10);
                write_len_str(name, out);
            }
            PortableType::List(elem) => {
                out.push(0x11);
                elem.write_canonical(out);
            }
            PortableType::Array { len, elem } => {
                out.push(0x16);
                out.extend_from_slice(&len.to_le_bytes());
                elem.write_canonical(out);
            }
            PortableType::Tuple(elems) => {
                out.push(0x12);
                out.extend_from_slice(&(elems.len() as u64).to_le_bytes());
                for elem in elems {
                    elem.write_canonical(out);
                }
            }
            PortableType::Object(elem) => {
                out.push(0x13);
                elem.write_canonical(out);
            }
            PortableType::Variant { name } => {
                out.push(0x14);
                write_len_str(name, out);
            }
            PortableType::Function { params, result } => {
                out.push(0x15);
                out.extend_from_slice(&(params.len() as u64).to_le_bytes());
                for p in params {
                    p.write_canonical(out);
                }
                result.write_canonical(out);
            }
            PortableType::Task { name } => {
                out.push(0x16);
                write_len_str(name, out);
            }
            PortableType::TaskRef(msg) => {
                out.push(0x17);
                msg.write_canonical(out);
            }
            PortableType::Future { name } => {
                out.push(0x18);
                write_len_str(name, out);
            }
            PortableType::Deferred(result) => {
                out.push(0x19);
                result.write_canonical(out);
            }
            PortableType::ExternHandle { name } => {
                out.push(0x1a);
                write_len_str(name, out);
            }
        }
    }

    /// Compute the content-addressed [`TypeId`] for this type.
    pub fn type_id(&self) -> TypeId {
        let mut buf = Vec::new();
        self.write_canonical(&mut buf);
        TypeId(hash64_domain(TYPE_ID_DOMAIN, &buf))
    }

    /// Bounded binary encoding for persistence in fact pages.
    pub fn encode_binary(&self, out: &mut Vec<u8>, depth: usize) -> Result<(), String> {
        if depth > MAX_TYPE_DEPTH {
            return Err("portable type exceeds max encoding depth".into());
        }
        let encode_str = |s: &str, out: &mut Vec<u8>| -> Result<(), String> {
            if s.len() > MAX_NAME_LEN {
                return Err(format!("type name length {} exceeds cap", s.len()));
            }
            out.extend_from_slice(&(s.len() as u32).to_le_bytes());
            out.extend_from_slice(s.as_bytes());
            Ok(())
        };
        match self {
            PortableType::Unit => out.push(0x01),
            PortableType::I8 => out.push(0x02),
            PortableType::U8 => out.push(0x03),
            PortableType::I32 => out.push(0x04),
            PortableType::U32 => out.push(0x05),
            PortableType::I64 => out.push(0x06),
            PortableType::U64 => out.push(0x07),
            PortableType::F32 => out.push(0x08),
            PortableType::F64 => out.push(0x09),
            PortableType::Bool => out.push(0x0a),
            PortableType::Char => out.push(0x0b),
            PortableType::Str => out.push(0x0c),
            PortableType::StrOwned => out.push(0x0d),
            PortableType::Nil => out.push(0x0e),
            PortableType::Dyn => out.push(0x0f),
            PortableType::Rec { name } => {
                out.push(0x10);
                encode_str(name, out)?;
            }
            PortableType::List(elem) => {
                out.push(0x11);
                elem.encode_binary(out, depth + 1)?;
            }
            PortableType::Array { len, elem } => {
                out.push(0x16);
                out.extend_from_slice(&len.to_le_bytes());
                elem.encode_binary(out, depth + 1)?;
            }
            PortableType::Tuple(elems) => {
                if elems.len() > MAX_VEC_LEN {
                    return Err(format!("tuple arity {} exceeds cap", elems.len()));
                }
                out.push(0x12);
                out.extend_from_slice(&(elems.len() as u32).to_le_bytes());
                for elem in elems {
                    elem.encode_binary(out, depth + 1)?;
                }
            }
            PortableType::Object(elem) => {
                out.push(0x13);
                elem.encode_binary(out, depth + 1)?;
            }
            PortableType::Variant { name } => {
                out.push(0x14);
                encode_str(name, out)?;
            }
            PortableType::Function { params, result } => {
                if params.len() > MAX_VEC_LEN {
                    return Err(format!("function param count {} exceeds cap", params.len()));
                }
                out.push(0x15);
                out.extend_from_slice(&(params.len() as u32).to_le_bytes());
                for p in params {
                    p.encode_binary(out, depth + 1)?;
                }
                result.encode_binary(out, depth + 1)?;
            }
            PortableType::Task { name } => {
                out.push(0x16);
                encode_str(name, out)?;
            }
            PortableType::TaskRef(msg) => {
                out.push(0x17);
                msg.encode_binary(out, depth + 1)?;
            }
            PortableType::Future { name } => {
                out.push(0x18);
                encode_str(name, out)?;
            }
            PortableType::Deferred(result) => {
                out.push(0x19);
                result.encode_binary(out, depth + 1)?;
            }
            PortableType::ExternHandle { name } => {
                out.push(0x1a);
                encode_str(name, out)?;
            }
        }
        Ok(())
    }

    /// Bounded binary decoding (never panics on truncated/corrupt bytes).
    pub fn decode_binary(bytes: &[u8], at: &mut usize, depth: usize) -> Result<Self, String> {
        if depth > MAX_TYPE_DEPTH {
            return Err("portable type exceeds max decoding depth".into());
        }
        let read_u8 = |at: &mut usize| -> Result<u8, String> {
            let b = bytes
                .get(*at)
                .copied()
                .ok_or_else(|| "truncated portable type tag".to_string())?;
            *at += 1;
            Ok(b)
        };
        let read_u32 = |at: &mut usize| -> Result<u32, String> {
            let slice = bytes
                .get(*at..*at + 4)
                .ok_or_else(|| "truncated portable type length".to_string())?;
            *at += 4;
            Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
        };
        let read_str = |at: &mut usize| -> Result<String, String> {
            let len = read_u32(at)? as usize;
            if len > MAX_NAME_LEN {
                return Err(format!("type name length {len} exceeds cap"));
            }
            let raw = bytes
                .get(*at..*at + len)
                .ok_or_else(|| "truncated portable type name".to_string())?;
            *at += len;
            std::str::from_utf8(raw)
                .map(|s| s.to_owned())
                .map_err(|_| "invalid utf-8 in portable type name".to_string())
        };
        let tag = read_u8(at)?;
        Ok(match tag {
            0x01 => PortableType::Unit,
            0x02 => PortableType::I8,
            0x03 => PortableType::U8,
            0x04 => PortableType::I32,
            0x05 => PortableType::U32,
            0x06 => PortableType::I64,
            0x07 => PortableType::U64,
            0x08 => PortableType::F32,
            0x09 => PortableType::F64,
            0x0a => PortableType::Bool,
            0x0b => PortableType::Char,
            0x0c => PortableType::Str,
            0x0d => PortableType::StrOwned,
            0x0e => PortableType::Nil,
            0x0f => PortableType::Dyn,
            0x10 => PortableType::Rec {
                name: read_str(at)?,
            },
            0x11 => PortableType::List(Box::new(Self::decode_binary(bytes, at, depth + 1)?)),
            0x12 => {
                let count = read_u32(at)? as usize;
                if count > MAX_VEC_LEN {
                    return Err(format!("tuple arity {count} exceeds cap"));
                }
                let mut elems = Vec::with_capacity(count);
                for _ in 0..count {
                    elems.push(Self::decode_binary(bytes, at, depth + 1)?);
                }
                PortableType::Tuple(elems)
            }
            0x13 => PortableType::Object(Box::new(Self::decode_binary(bytes, at, depth + 1)?)),
            0x14 => PortableType::Variant {
                name: read_str(at)?,
            },
            0x15 => {
                let count = read_u32(at)? as usize;
                if count > MAX_VEC_LEN {
                    return Err(format!("function param count {count} exceeds cap"));
                }
                let mut params = Vec::with_capacity(count);
                for _ in 0..count {
                    params.push(Self::decode_binary(bytes, at, depth + 1)?);
                }
                let result = Box::new(Self::decode_binary(bytes, at, depth + 1)?);
                PortableType::Function { params, result }
            }
            0x16 => PortableType::Task {
                name: read_str(at)?,
            },
            0x17 => PortableType::TaskRef(Box::new(Self::decode_binary(bytes, at, depth + 1)?)),
            0x18 => PortableType::Future {
                name: read_str(at)?,
            },
            0x19 => PortableType::Deferred(Box::new(Self::decode_binary(bytes, at, depth + 1)?)),
            0x1a => PortableType::ExternHandle {
                name: read_str(at)?,
            },
            other => return Err(format!("unknown portable type tag 0x{other:02x}")),
        })
    }
}

/// Append-only, content-addressed type table keyed by [`TypeId`].
#[derive(Clone, Default, Debug)]
pub struct GlobalTypeInterner {
    by_id: BTreeMap<TypeId, PortableType>,
    order: Vec<TypeId>,
}

impl GlobalTypeInterner {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn intern(&mut self, ty: PortableType) -> TypeId {
        let id = ty.type_id();
        if !self.by_id.contains_key(&id) {
            self.by_id.insert(id, ty);
            self.order.push(id);
        }
        id
    }

    pub fn get(&self, id: TypeId) -> Option<&PortableType> {
        self.by_id.get(&id)
    }

    pub fn len(&self) -> usize {
        self.by_id.len()
    }

    pub fn is_empty(&self) -> bool {
        self.by_id.is_empty()
    }

    pub fn entries(&self) -> impl Iterator<Item = (TypeId, &PortableType)> {
        self.by_id.iter().map(|(&id, ty)| (id, ty))
    }

    /// Map a process-local [`VT`] inside `prog` into a portable index-free [`PortableType`].
    pub fn portable_of_vt(vt: VT, prog: &ResolvedProgram) -> Result<PortableType, String> {
        portable_of_vt_depth(vt, prog, 0)
    }

    /// Convert `vt` using `prog` and intern its [`TypeId`] into this global table.
    pub fn intern_vt(&mut self, vt: VT, prog: &ResolvedProgram) -> Result<TypeId, String> {
        let portable = Self::portable_of_vt(vt, prog)?;
        Ok(self.intern(portable))
    }

    /// Intern every declared and inferred type present in `prog`.
    pub fn from_resolved_program(prog: &ResolvedProgram) -> Result<Self, String> {
        let mut out = Self::new();
        for rec in &prog.records {
            out.intern(PortableType::Rec {
                name: rec.name.clone(),
            });
            for field in &rec.fields {
                out.intern_vt(field.vt, prog)?;
            }
        }
        for &elem in &prog.lists {
            let elem_p = Self::portable_of_vt(elem, prog)?;
            out.intern(PortableType::List(Box::new(elem_p)));
        }
        for tuple in &prog.tuples {
            let mut elems = Vec::with_capacity(tuple.len());
            for &vt in tuple {
                elems.push(Self::portable_of_vt(vt, prog)?);
            }
            out.intern(PortableType::Tuple(elems));
        }
        for var in &prog.variants {
            out.intern(PortableType::Variant {
                name: var.name.clone(),
            });
            for (_, payload) in &var.arms {
                if let Some(vt) = payload {
                    out.intern_vt(*vt, prog)?;
                }
            }
        }
        for ft in &prog.function_types {
            let mut params = Vec::with_capacity(ft.params.len());
            for &p in &ft.params {
                params.push(Self::portable_of_vt(p, prog)?);
            }
            let result = Self::portable_of_vt(ft.result, prog)?;
            out.intern(PortableType::Function {
                params,
                result: Box::new(result),
            });
        }
        for &elem in &prog.objects {
            let elem_p = Self::portable_of_vt(elem, prog)?;
            out.intern(PortableType::Object(Box::new(elem_p)));
        }
        for eh in &prog.extern_handles {
            out.intern(PortableType::ExternHandle {
                name: eh.name.clone(),
            });
        }
        for task in &prog.sched_tasks {
            out.intern(PortableType::Task {
                name: task.name.clone(),
            });
            out.intern(PortableType::Future {
                name: task.name.clone(),
            });
            for &vt in &task.fields_vt {
                out.intern_vt(vt, prog)?;
            }
            out.intern_vt(task.msg, prog)?;
            out.intern_vt(task.reply, prog)?;
        }
        for &msg in &prog.task_messages {
            let msg_p = Self::portable_of_vt(msg, prog)?;
            out.intern(PortableType::TaskRef(Box::new(msg_p)));
        }
        for f in &prog.fns {
            for &p in &f.params {
                out.intern_vt(p, prog)?;
            }
            out.intern_vt(f.result, prog)?;
        }
        Ok(out)
    }
}

fn portable_of_vt_depth(
    vt: VT,
    prog: &ResolvedProgram,
    depth: usize,
) -> Result<PortableType, String> {
    if depth > MAX_TYPE_DEPTH {
        return Err("VT nesting exceeds max depth".into());
    }
    Ok(match vt {
        VT::Unit => PortableType::Unit,
        VT::I8 => PortableType::I8,
        VT::U8 => PortableType::U8,
        VT::I32 => PortableType::I32,
        VT::U32 => PortableType::U32,
        VT::I64 => PortableType::I64,
        VT::U64 => PortableType::U64,
        VT::F32 => PortableType::F32,
        VT::F64 => PortableType::F64,
        VT::Bool => PortableType::Bool,
        VT::Char => PortableType::Char,
        VT::Str => PortableType::Str,
        VT::StrOwned => PortableType::StrOwned,
        VT::Nil => PortableType::Nil,
        VT::Dyn => PortableType::Dyn,
        VT::Rec(idx) => {
            let rec = prog
                .records
                .get(idx)
                .ok_or_else(|| format!("VT::Rec({idx}) out of range"))?;
            PortableType::Rec {
                name: rec.name.clone(),
            }
        }
        VT::List(idx) => {
            let &elem = prog
                .lists
                .get(idx)
                .ok_or_else(|| format!("VT::List({idx}) out of range"))?;
            PortableType::List(Box::new(portable_of_vt_depth(elem, prog, depth + 1)?))
        }
        VT::Array(idx) => {
            let &(len, elem) = prog
                .arrays
                .get(idx)
                .ok_or_else(|| format!("VT::Array({idx}) out of range"))?;
            PortableType::Array {
                len,
                elem: Box::new(portable_of_vt_depth(elem, prog, depth + 1)?),
            }
        }
        VT::Tuple(idx) => {
            let elems = prog
                .tuples
                .get(idx)
                .ok_or_else(|| format!("VT::Tuple({idx}) out of range"))?;
            let mut out = Vec::with_capacity(elems.len());
            for &e in elems {
                out.push(portable_of_vt_depth(e, prog, depth + 1)?);
            }
            PortableType::Tuple(out)
        }
        VT::Object(idx) => {
            let &elem = prog
                .objects
                .get(idx)
                .ok_or_else(|| format!("VT::Object({idx}) out of range"))?;
            PortableType::Object(Box::new(portable_of_vt_depth(elem, prog, depth + 1)?))
        }
        VT::Variant(idx) => {
            let var = prog
                .variants
                .get(idx)
                .ok_or_else(|| format!("VT::Variant({idx}) out of range"))?;
            PortableType::Variant {
                name: var.name.clone(),
            }
        }
        VT::Function(idx) => {
            let sig = prog
                .function_types
                .get(idx)
                .ok_or_else(|| format!("VT::Function({idx}) out of range"))?;
            let mut params = Vec::with_capacity(sig.params.len());
            for &p in &sig.params {
                params.push(portable_of_vt_depth(p, prog, depth + 1)?);
            }
            let result = Box::new(portable_of_vt_depth(sig.result, prog, depth + 1)?);
            PortableType::Function { params, result }
        }
        VT::Task(idx) => {
            let task = prog
                .sched_tasks
                .get(idx)
                .ok_or_else(|| format!("VT::Task({idx}) out of range"))?;
            PortableType::Task {
                name: task.name.clone(),
            }
        }
        VT::TaskRef(idx) => {
            let &msg = prog
                .task_messages
                .get(idx)
                .ok_or_else(|| format!("VT::TaskRef({idx}) out of range"))?;
            PortableType::TaskRef(Box::new(portable_of_vt_depth(msg, prog, depth + 1)?))
        }
        VT::Future(idx) => {
            let task = prog
                .sched_tasks
                .get(idx)
                .ok_or_else(|| format!("VT::Future({idx}) out of range"))?;
            PortableType::Future {
                name: task.name.clone(),
            }
        }
        VT::Deferred(idx) => {
            let sig = prog
                .function_types
                .get(idx)
                .ok_or_else(|| format!("VT::Deferred({idx}) out of range"))?;
            PortableType::Deferred(Box::new(portable_of_vt_depth(sig.result, prog, depth + 1)?))
        }
        VT::ExternHandle(idx) => {
            let eh = prog
                .extern_handles
                .get(idx)
                .ok_or_else(|| format!("VT::ExternHandle({idx}) out of range"))?;
            PortableType::ExternHandle {
                name: eh.name.clone(),
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::atom_text::Span;
    use crate::source::resolve::{
        ClosureFnType, ResolvedExternHandle, ResolvedRecord, ResolvedVariant, SchedTaskType,
    };

    fn empty_prog() -> ResolvedProgram {
        ResolvedProgram {
            foreign_slots: Vec::new(),
            foreign: Vec::new(),
            fns: Vec::new(),
            records: Vec::new(),
            lists: Vec::new(),
            arrays: Vec::new(),
            tuples: Vec::new(),
            variants: Vec::new(),
            function_types: Vec::new(),
            objects: Vec::new(),
            extern_handles: Vec::new(),
            sched_tasks: Vec::new(),
            task_messages: Vec::new(),
            age_future: false,
        }
    }

    #[test]
    fn all_26_vt_variants_map_and_binary_roundtrip_with_identical_type_id() {
        let zero = Span { start: 0, end: 0 };
        let mut prog = empty_prog();
        prog.records.push(ResolvedRecord {
            name: "Point".into(),
            name_span: zero,
            fields: Vec::new(),
            methods: Vec::new(),
        });
        prog.lists.push(VT::Rec(0));
        prog.tuples.push(vec![VT::I32, VT::StrOwned]);
        prog.variants.push(ResolvedVariant {
            name: "Option_i32".into(),
            name_span: zero,
            arms: vec![("Some".into(), Some(VT::I32)), ("None".into(), None)],
            methods: Vec::new(),
        });
        prog.function_types.push(ClosureFnType {
            params: vec![VT::I32],
            result: VT::Bool,
        });
        prog.objects.push(VT::I64);
        prog.extern_handles.push(ResolvedExternHandle {
            name: "DbConn".into(),
            name_span: zero,
        });
        prog.sched_tasks.push(SchedTaskType {
            name: "Worker".into(),
            driver: "__task_Worker".into(),
            fields_vt: vec![VT::I32],
            msg: VT::Variant(0),
            reply: VT::I32,
        });
        prog.task_messages.push(VT::Variant(0));

        let variants = [
            VT::Unit,
            VT::I8,
            VT::U8,
            VT::I32,
            VT::U32,
            VT::I64,
            VT::U64,
            VT::F32,
            VT::F64,
            VT::Bool,
            VT::Char,
            VT::Str,
            VT::StrOwned,
            VT::Nil,
            VT::Dyn,
            VT::Rec(0),
            VT::List(0),
            VT::Tuple(0),
            VT::Variant(0),
            VT::Function(0),
            VT::Object(0),
            VT::Task(0),
            VT::TaskRef(0),
            VT::Future(0),
            VT::Deferred(0),
            VT::ExternHandle(0),
        ];

        let mut interner = GlobalTypeInterner::new();
        for vt in variants {
            let p = GlobalTypeInterner::portable_of_vt(vt, &prog).expect("map VT");
            let id = interner.intern(p.clone());
            let mut buf = Vec::new();
            p.encode_binary(&mut buf, 0).expect("encode");
            let mut at = 0;
            let decoded = PortableType::decode_binary(&buf, &mut at, 0).expect("decode");
            assert_eq!(at, buf.len());
            assert_eq!(decoded, p);
            assert_eq!(decoded.type_id(), id);
            assert_eq!(interner.get(id), Some(&p));
        }
        assert_eq!(interner.len(), 26);
        assert!(GlobalTypeInterner::portable_of_vt(VT::Rec(99), &prog).is_err());
    }

    #[test]
    fn g_ord_interning_order_independence() {
        let items = vec![
            PortableType::I32,
            PortableType::Rec {
                name: "Row".into(),
            },
            PortableType::List(Box::new(PortableType::Rec {
                name: "Row".into(),
            })),
            PortableType::Tuple(vec![PortableType::Str, PortableType::F64]),
            PortableType::Object(Box::new(PortableType::Dyn)),
            PortableType::Function {
                params: vec![PortableType::Bool],
                result: Box::new(PortableType::StrOwned),
            },
            PortableType::ExternHandle {
                name: "Socket".into(),
            },
        ];
        let mut fwd = GlobalTypeInterner::new();
        let fwd_ids: Vec<TypeId> = items.iter().map(|t| fwd.intern(t.clone())).collect();

        let mut rev = GlobalTypeInterner::new();
        let mut rev_ids: Vec<TypeId> = items.iter().rev().map(|t| rev.intern(t.clone())).collect();
        rev_ids.reverse();

        assert_eq!(fwd_ids, rev_ids);
        assert_eq!(fwd.len(), rev.len());
    }

    #[test]
    fn decode_rejects_corrupt_truncated_and_overdeep_payloads() {
        assert!(PortableType::decode_binary(&[], &mut 0, 0).is_err());
        assert!(PortableType::decode_binary(&[0xff], &mut 0, 0).is_err());
        assert!(PortableType::decode_binary(&[0x10, 5, 0, 0, 0, b'a', b'b'], &mut 0, 0).is_err());

        let mut deep = PortableType::I32;
        for _ in 0..70 {
            deep = PortableType::List(Box::new(deep));
        }
        let mut out = Vec::new();
        assert!(deep.encode_binary(&mut out, 0).is_err());
    }
}
