//! PLAN-117（B-05 S1b）：checked 域 **JSON 值语义**原语目录与执行（`json.value/1`）。
//!
//! 源级目录在 ace-core `source::json_ops`（resolve 拦截/签名发射的单一真源）；
//! 本文件是 av-core 侧的**准入 + 执行**：`auto.json.parse.v1` 经 PlatformCall
//! 通道（与 PLAN-982 config 原语同通道）分派到本文件的解析器，返回**真实
//! Value**——object→`Value::Object`（PLAN-964 `ObjectData`，键=`ObjectKey::
//! Text`）、数组→`Value::List`（`ListHandle::detached`）、标量→I32/F64/Bool/
//! Str（detached 句柄）、`null`→`Value::Nil`。
//!
//! 预算：解析深度 256、节点数 65_536、文本字节 1 MiB（超限=Resource，与
//! config 的 DynTypeNodes 预算族同语义）。成员读的 missing 语义（JSON null）
//! 由既有 `MirInstr::ObjectGet` 消费侧承载——PLAN-964 object 读取在键缺席时
//! 按 elem 的 Nil 形返回（S1a resolve 侧 ObjectGetOpt 语义的执行底座）。

use std::borrow::Cow;

use crate::contract::{ListHandle, ObjectData, ObjectKey, StrHandle, StrViewSrc, Value};
use crate::dynamic::DynType;
use crate::host::HostError;
use crate::mir::{MirHostImport, MirType};

pub const CATEGORY: &str = "json.value/1";
pub const CAPABILITY: &str = "json.value/1";
pub const MAX_CALL_BYTES: usize = 65_536;
/// JSON 文本预算（1 MiB）。
pub const MAX_TEXT_BYTES: usize = 1 << 20;
/// 解析深度预算。
const MAX_DEPTH: usize = 256;
/// 值节点预算。
const MAX_NODES: usize = 65_536;

/// 该符号是否是 json 值原语。
pub fn is_json_symbol(sym: &str) -> bool {
    sym.starts_with("auto.json.")
}

/// 符号 → 结构（未知/拼写错误 = None，绝不静默接受）。
fn spec_of(symbol: &str) -> Option<()> {
    let rest = symbol.strip_prefix("auto.json.")?;
    let rest = rest.strip_suffix(".v1")?;
    match rest {
        "parse" | "stringify" | "has-key" | "number-f32" | "object-i32" | "object-text"
        | "type-of" | "get" | "get-at" | "len" => Some(()),
        _ => None,
    }
}

/// 降级侧声明：符号必须可解析，签名由目录给出（与源级重载同一行）。
pub fn declaration(symbol: &str, sig: u32) -> Result<MirHostImport, crate::host::AdmissionError> {
    spec_of(symbol).ok_or(crate::host::AdmissionError {
        code: "json.unknown-symbol",
        message: "unknown json value primitive".into(),
    })?;
    Ok(MirHostImport {
        category: CATEGORY.into(),
        symbol: symbol.into(),
        sig,
        capability: CAPABILITY.into(),
        max_call_bytes: MAX_CALL_BYTES as u32,
    })
}

/// 准入校验：类别/能力/预算/符号逐项核（不是只看符号前缀）。
pub fn validate_import(
    module: &crate::mir::MirModule,
    h: &MirHostImport,
) -> Result<(), crate::host::AdmissionError> {
    if spec_of(&h.symbol).is_none() {
        return Err(crate::host::AdmissionError {
            code: "json.unknown-symbol",
            message: "unknown json value primitive".into(),
        });
    }
    let signature = module.sig_of(h.sig);
    let ok = h.category == CATEGORY
        && h.capability == CAPABILITY
        && h.max_call_bytes == MAX_CALL_BYTES as u32
        && signature.is_some_and(|sig| {
            let result = module.types.get(sig.result as usize);
            let is_text = |id| matches!(module.types.get(id as usize), Some(MirType::Str | MirType::StrView));
            match (h.symbol.as_str(), sig.params.as_slice()) {
                ("auto.json.type-of.v1", [raw]) => is_text(*raw) && result == Some(&MirType::Str),
                ("auto.json.len.v1", [raw]) => is_text(*raw) && result == Some(&MirType::I32),
                ("auto.json.get.v1", [raw, key]) => {
                    is_text(*raw) && is_text(*key) && result == Some(&MirType::Str)
                }
                ("auto.json.get-at.v1", [raw, index]) => {
                    is_text(*raw)
                        && module.types.get(*index as usize) == Some(&MirType::I32)
                        && result == Some(&MirType::Str)
                }
                ("auto.json.number-f32.v1", [number]) => {
                    module.types.get(*number as usize) == Some(&MirType::Dyn)
                        && result == Some(&MirType::F32)
                }
                ("auto.json.has-key.v1", [object, key]) => {
                    module.types.get(*object as usize) == Some(&MirType::Dyn)
                        && matches!(module.types.get(*key as usize), Some(MirType::Str | MirType::StrView))
                        && result == Some(&MirType::Bool)
                }
                ("auto.json.object-i32.v1", [raw, key, fallback]) => {
                    matches!(module.types.get(*raw as usize), Some(MirType::Str | MirType::StrView))
                        && matches!(module.types.get(*key as usize), Some(MirType::Str | MirType::StrView))
                        && module.types.get(*fallback as usize) == Some(&MirType::I32)
                        && result == Some(&MirType::I32)
                }
                ("auto.json.object-text.v1", [raw, key, fallback]) => {
                    matches!(module.types.get(*raw as usize), Some(MirType::Str | MirType::StrView))
                        && matches!(module.types.get(*key as usize), Some(MirType::Str | MirType::StrView))
                        && matches!(module.types.get(*fallback as usize), Some(MirType::Str | MirType::StrView))
                        && result == Some(&MirType::Str)
                }
                (
                    "auto.json.number-f32.v1"
                    | "auto.json.has-key.v1"
                    | "auto.json.object-i32.v1"
                    | "auto.json.object-text.v1"
                    | "auto.json.type-of.v1"
                    | "auto.json.len.v1"
                    | "auto.json.get.v1"
                    | "auto.json.get-at.v1",
                    _,
                ) => false,
                _ => true,
            }
        });
    if !ok {
        return Err(crate::host::AdmissionError {
            code: "json.signature",
            message: "json category/capability/budget/signature tuple mismatch".into(),
        });
    }
    if !module.capabilities.iter().any(|c| c == CATEGORY) {
        return Err(crate::host::AdmissionError {
            code: "json.unauthorized",
            message: "json capability requirement is missing".into(),
        });
    }
    Ok(())
}

fn serialize_text(text: &str, out: &mut Vec<u8>) -> Result<(), HostError> {
    serde_json::to_writer(out, text).map_err(|error| HostError::Io(format!("json.stringify: {error}")))
}

/// Carry the checked dynamic descriptor into lists and records so record
/// fields can be emitted with their declared names.
fn serialize_value(
    v: &Value,
    ty: Option<&DynType>,
    out: &mut Vec<u8>,
    depth: usize,
) -> Result<(), HostError> {
    serialize_value_with_root(v, ty, ty, out, depth)
}

fn serialize_value_with_root(
    v: &Value,
    ty: Option<&DynType>,
    root_ty: Option<&DynType>,
    out: &mut Vec<u8>,
    depth: usize,
) -> Result<(), HostError> {
    if depth > MAX_DEPTH {
        return Err(HostError::Resource);
    }
    match v {
        Value::Nil => out.extend_from_slice(b"null"),
        Value::Bool(b) => out.extend_from_slice(if *b { b"true" } else { b"false" }),
        Value::I32(x) => out.extend_from_slice(x.to_string().as_bytes()),
        Value::I64(x) => out.extend_from_slice(x.to_string().as_bytes()),
        // PLAN-1157: the ordinary lane's float literal is `F32`; a list or a
        // record holding one is still a JSON value (the same spelling the
        // wide value gets).
        Value::F32(x) => out.extend_from_slice(format!("{x}").as_bytes()),
        Value::F64(x) => out.extend_from_slice(format!("{x}").as_bytes()),
        Value::Str(h) => serialize_text(
            std::str::from_utf8(h.bytes())
                .map_err(|_| HostError::Io("json.stringify: invalid UTF-8 text".into()))?,
            out,
        )?,
        Value::List(h) => {
            out.push(b'[');
            let element_type = match ty {
                Some(DynType::List(element)) => Some(element.as_ref()),
                _ => None,
            };
            let buf = h.rc.borrow();
            for (i, e) in buf.elems.iter().enumerate() {
                if i > 0 {
                    out.push(b',');
                }
                serialize_value_with_root(e, element_type, root_ty, out, depth + 1)?;
            }
            out.push(b']');
        }
        Value::Record(record) => {
            let resolved_ty = match ty {
                Some(DynType::Handle { owner, name }) => {
                    root_ty.and_then(|root| root.find_record(owner, name))
                }
                other => other,
            };
            let Some(DynType::Record { fields, .. }) = resolved_ty else {
                return Err(HostError::Io("json.stringify: missing checked record fields".into()));
            };
            if fields.len() != record.fields.len() {
                return Err(HostError::Io("json.stringify: record descriptor does not match its value".into()));
            }
            out.push(b'{');
            for (index, (field, value)) in fields.iter().zip(&record.fields).enumerate() {
                if index != 0 {
                    out.push(b',');
                }
                serialize_text(&field.name, out)?;
                out.push(b':');
                serialize_value_with_root(value, Some(&field.ty), root_ty, out, depth + 1)?;
            }
            out.push(b'}');
        }
        Value::Object(cell) => {
            out.push(b'{');
            let borrowed = cell.borrow();
            for (i, (k, val)) in borrowed.entries.iter().enumerate() {
                if i > 0 {
                    out.push(b',');
                }
                let key_text = match k {
                    ObjectKey::Text(h) => String::from_utf8_lossy(h.bytes()),
                    ObjectKey::Int(x) => Cow::Owned(x.to_string()),
                    ObjectKey::Bool(b) => Cow::Borrowed(if *b { "true" } else { "false" }),
                };
                serialize_text(&key_text, out)?;
                out.push(b':');
                serialize_value_with_root(val, None, None, out, depth + 1)?;
            }
            out.push(b'}');
        }
        Value::Dyn(d) => {
            serialize_value_with_root(d.as_value(), Some(d.ty()), Some(d.ty()), out, depth + 1)?
        }
        other => {
            return Err(HostError::Io(format!(
                "json.stringify: cannot serialize {}",
                other.type_name()
            )));
        }
    }
    Ok(())
}

/// PLAN-1190 (041): does this JSON text hold an object with `key`?
fn json_text_has_key(bytes: &[u8], key: &[u8]) -> bool {
    let Ok(text) = std::str::from_utf8(key) else {
        return false;
    };
    serde_json::from_slice::<serde_json::Value>(bytes)
        .ok()
        .and_then(|root| root.as_object().map(|object| object.contains_key(text)))
        .unwrap_or(false)
}

/// Legacy JSON text operations keep strings serialized across the ABI.
fn dispatch_json_text(symbol: &str, args: &[Value]) -> Result<Value, HostError> {
    use serde_json::Value as Json;

    let raw = args.first().ok_or_else(|| HostError::Io(format!("{symbol}: missing JSON text")))?;
    let bytes = text_bytes(raw, symbol)?;
    if bytes.len() > MAX_TEXT_BYTES {
        return Err(HostError::Resource);
    }
    let root: Json = serde_json::from_slice(&bytes).unwrap_or_default();
    let text = match (symbol, args) {
        ("auto.json.type-of.v1", [_]) => match root {
            Json::Null => "null",
            Json::Bool(_) => "bool",
            Json::Number(_) => "number",
            Json::String(_) => "string",
            Json::Array(_) => "array",
            Json::Object(_) => "object",
        }.to_owned(),
        ("auto.json.len.v1", [_]) => {
            let len = match &root {
                Json::Array(values) => values.len(),
                Json::Object(values) => values.len(),
                _ => 0,
            };
            return Ok(Value::I32(len as i32));
        }
        ("auto.json.get.v1", [_, key]) => {
            let key = text_bytes(key, symbol)?;
            std::str::from_utf8(&key)
                .ok()
                .and_then(|key| root.get(key))
                .unwrap_or(&Json::Null)
                .to_string()
        }
        ("auto.json.get-at.v1", [_, Value::I32(index)]) => {
            usize::try_from(*index)
                .ok()
                .and_then(|index| root.get(index))
                .unwrap_or(&Json::Null)
                .to_string()
        }
        _ => return Err(HostError::Io(format!("{symbol}: invalid JSON text arguments"))),
    };
    Ok(Value::Str(StrHandle::detached(text.into_bytes().into_boxed_slice())))
}

/// 执行分派：`auto.json.parse.v1(text) -> Value`。
pub fn dispatch(symbol: &str, args: &[Value]) -> Result<Value, HostError> {
    match symbol {
        "auto.json.type-of.v1" | "auto.json.get.v1" | "auto.json.get-at.v1" | "auto.json.len.v1" => {
            dispatch_json_text(symbol, args)
        }
        "auto.json.object-i32.v1" => {
            let [raw, key, Value::I32(fallback)] = args else {
                return Err(HostError::Io("json.object_i32: expected (str, str, int)".into()));
            };
            let bytes = text_bytes(raw, "json.object_i32")?;
            if bytes.len() > MAX_TEXT_BYTES {
                return Err(HostError::Resource);
            }
            let key_bytes = text_bytes(key, "json.object_i32")?;
            let Ok(key_str) = std::str::from_utf8(key_bytes.as_ref()) else {
                return Ok(Value::I32(*fallback));
            };
            let value = serde_json::from_slice::<serde_json::Value>(bytes.as_ref())
                .ok()
                .and_then(|root| root.as_object()?.get(key_str)?.as_i64())
                .and_then(|n| i32::try_from(n).ok())
                .unwrap_or(*fallback);
            Ok(Value::I32(value))
        }
        "auto.json.object-text.v1" => {
            let [raw, key, fallback] = args else {
                return Err(HostError::Io("json.object_text: expected (str, str, str)".into()));
            };
            let bytes = text_bytes(raw, "json.object_text")?;
            if bytes.len() > MAX_TEXT_BYTES {
                return Err(HostError::Resource);
            }
            let key_bytes = text_bytes(key, "json.object_text")?;
            let fb_bytes = text_bytes(fallback, "json.object_text")?;
            let result_bytes: Vec<u8> = std::str::from_utf8(key_bytes.as_ref())
                .ok()
                .and_then(|key_str| {
                    let root = serde_json::from_slice::<serde_json::Value>(bytes.as_ref()).ok()?;
                    let text = root.as_object()?.get(key_str)?.as_str()?;
                    Some(text.as_bytes().to_vec())
                })
                .unwrap_or_else(|| fb_bytes.as_ref().to_vec());
            Ok(Value::Str(StrHandle::detached(result_bytes.into_boxed_slice())))
        }
        "auto.json.has-key.v1" => {
            let [Value::Dyn(object), key] = args else {
                return Err(HostError::Io("json.has_key: expected a JSON value and text key".into()));
            };
            let key = text_bytes(key, "json.has_key")?;
            let present = match object.as_value() {
                Value::Object(object) => object.borrow().entries.iter().any(|(entry, _)| {
                    entry.text_bytes() == Some(key.as_ref())
                }),
                Value::Record(_) => matches!(
                    object.ty(),
                    crate::dynamic::DynType::Record { fields, .. }
                        if fields.iter().any(|f| f.name.as_bytes() == key.as_ref())
                ),
                // PLAN-1190 (041 dock-layout): a JSON **text** operand is
                // parsed first — the VM dialect's `has_key(stringify(obj), key)`.
                Value::Str(handle) => json_text_has_key(handle.bytes(), key.as_ref()),
                Value::StrView(view) => match &view.src {
                    StrViewSrc::Static { buf } => {
                        json_text_has_key(&buf[view.start as usize..view.end as usize], key.as_ref())
                    }
                    StrViewSrc::Share(_) => match crate::place::resolve_share_view(view) {
                        Some(resolved) => {
                            let buf = resolved.handle.bytes();
                            json_text_has_key(
                                &buf[view.start as usize..view.end as usize],
                                key.as_ref(),
                            )
                        }
                        None => false,
                    },
                },
                _ => false,
            };
            Ok(Value::Bool(present))
        }
        "auto.json.number-f32.v1" => {
            let invalid = || HostError::Io("expected a finite f32 JSON number".into());
            let [Value::Dyn(number)] = args else { return Err(invalid()) };
            let value = match number.as_value() {
                Value::I32(value) => *value as f32,
                Value::F32(value) => *value,
                Value::F64(value) => *value as f32,
                _ => return Err(invalid()),
            };
            if !value.is_finite() {
                return Err(invalid());
            }
            Ok(Value::F32(value))
        }
        "auto.json.stringify.v1" => {
            let Some(v) = args.first() else {
                return Err(HostError::Io("json.stringify: missing argument".into()));
            };
            let mut out = Vec::new();
            serialize_value(v, None, &mut out, 0)?;
            Ok(Value::Str(StrHandle::detached(out.into_boxed_slice())))
        }
        "auto.json.parse.v1" => {
            let Some(text) = args.first() else {
                return Err(HostError::Io("json.parse: missing argument".into()));
            };
            let bytes = text_bytes(text, "json.parse")?;
            if bytes.len() > MAX_TEXT_BYTES {
                return Err(HostError::Resource);
            }
            let mut p = Parser {
                b: bytes.as_ref(),
                i: 0,
                nodes: 0,
            };
            p.skip_ws();
            let v = p.value(0)?;
            p.skip_ws();
            if p.i != p.b.len() {
                return Err(HostError::Io(format!(
                    "json.parse: trailing content at byte {}",
                    p.i
                )));
            }
            // PLAN-117（B-05 S1b）：Dyn 擦除——json 值域的宿主槽是 Dyn 型
            // （resolve 侧 json.parse → VT::Dyn）；PLAN-824 的 DynValue::pack
            // 是唯一铸造面，逐值显式擦除（容器先擦子值）。
            erase_value(v)
        }
        _ => Err(HostError::Io(format!(
            "json.unknown-symbol: {symbol}"
        ))),
    }
}

/// PLAN-824 显式擦除：标量/容器 → `Value::Dyn(DynValue)`（pack=唯一铸造
/// 面；描述符按值形同构构造）。
fn erase_value(v: Value) -> Result<Value, HostError> {
    use crate::dynamic::{DynType, DynValue};
    let (value, ty) = match v {
        Value::Object(cell) => {
            // 条目值先擦（Object cell 的条目槽在 DYN 读侧按 elem 消费）。
            if let Ok(mut borrowed) = cell.try_borrow_mut() {
                for (_, entry) in borrowed.entries.iter_mut() {
                    let erased = erase_value(std::mem::replace(entry, Value::Nil))?;
                    *entry = erased;
                }
            }
            (Value::Object(cell), DynType::Object)
        }
        Value::List(handle) => {
            if let Ok(mut borrowed) = handle.rc.try_borrow_mut() {
                for elem in borrowed.elems.iter_mut() {
                    let erased = erase_value(std::mem::replace(elem, Value::Nil))?;
                    *elem = erased;
                }
            }
            (Value::List(handle), DynType::List(Box::new(DynType::Dyn)))
        }
        Value::Str(h) => (Value::Str(h), DynType::Str),
        Value::I32(x) => (Value::I32(x), DynType::I32),
        Value::I64(x) => (Value::I64(x), DynType::I64),
        Value::F64(x) => (Value::F64(x), DynType::F64),
        Value::Bool(x) => (Value::Bool(x), DynType::Bool),
        Value::Nil => (Value::Nil, DynType::Nil),
        other => {
            return Err(HostError::Io(format!(
                "json.parse: cannot erase {} value",
                other.type_name()
            )));
        }
    };
    let packed = DynValue::pack(value, ty)
        .map_err(|e| HostError::Io(format!(
            "json.parse: value erasure rejected ({})",
            e.code()
        )))?;
    Ok(Value::Dyn(std::rc::Rc::new(packed)))
}

fn text_bytes<'a>(text: &'a Value, op: &str) -> Result<Cow<'a, [u8]>, HostError> {
    match text {
        Value::Str(text) => Ok(Cow::Borrowed(text.bytes())),
        Value::StrView(view) => {
            let range = |bytes: &[u8]| {
                crate::owned_text::scalar_range_to_bytes(bytes, view.start as i32, view.end as i32)
                    .map(|(start, end)| start..end)
                    .map_err(|_| HostError::Io(format!("{op}: invalid text range")))
            };
            match &view.src {
                StrViewSrc::Static { buf } => Ok(Cow::Borrowed(&buf[range(buf)?])),
                StrViewSrc::Share(_) => {
                    let resolved = crate::place::resolve_share_view(view)
                        .ok_or_else(|| HostError::Io(format!("{op}: stale text view")))?;
                    let bytes = resolved.handle.bytes();
                    Ok(Cow::Owned(bytes[range(bytes)?].to_vec()))
                }
            }
        }
        other => Err(HostError::Io(format!(
            "{op}: argument holds {} (expected text)", other.type_name(),
        ))),
    }
}

struct Parser<'a> {
    b: &'a [u8],
    i: usize,
    nodes: usize,
}

impl<'a> Parser<'a> {
    fn skip_ws(&mut self) {
        while let Some(c) = self.b.get(self.i) {
            match c {
                b' ' | b'\t' | b'\n' | b'\r' => self.i += 1,
                _ => break,
            }
        }
    }

    fn peek(&self) -> Option<u8> {
        self.b.get(self.i).copied()
    }

    fn eat(&mut self, want: u8) -> Result<(), HostError> {
        if self.peek() == Some(want) {
            self.i += 1;
            Ok(())
        } else {
            Err(HostError::Io(format!(
                "json.parse: expected `{}` at byte {}",
                want as char, self.i
            )))
        }
    }

    fn charge(&mut self) -> Result<(), HostError> {
        self.nodes += 1;
        if self.nodes > MAX_NODES || self.i > MAX_TEXT_BYTES {
            return Err(HostError::Resource);
        }
        Ok(())
    }

    fn value(&mut self, depth: usize) -> Result<Value, HostError> {
        if depth > MAX_DEPTH {
            return Err(HostError::Resource);
        }
        self.charge()?;
        match self.peek() {
            Some(b'{') => self.object(depth),
            Some(b'[') => self.array(depth),
            Some(b'"') => self.string().map(|s| Value::Str(StrHandle::detached(s))),
            Some(b't') => self.literal("true").map(|_| Value::Bool(true)),
            Some(b'f') => self.literal("false").map(|_| Value::Bool(false)),
            Some(b'n') => self.literal("null").map(|_| Value::Nil),
            Some(c) if c == b'-' || c.is_ascii_digit() => self.number(),
            other => Err(HostError::Io(format!(
                "json.parse: unexpected byte {other:?} at {}",
                self.i
            ))),
        }
    }

    fn literal(&mut self, word: &str) -> Result<(), HostError> {
        if self.b[self.i..].starts_with(word.as_bytes()) {
            self.i += word.len();
            Ok(())
        } else {
            Err(HostError::Io(format!(
                "json.parse: bad literal at byte {}",
                self.i
            )))
        }
    }

    fn object(&mut self, depth: usize) -> Result<Value, HostError> {
        self.eat(b'{')?;
        let mut entries: Vec<(ObjectKey, Value)> = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.i += 1;
            return Ok(Value::Object(std::rc::Rc::new(std::cell::RefCell::new(
                ObjectData { entries },
            ))));
        }
        loop {
            self.skip_ws();
            let key = self.string()?;
            self.skip_ws();
            self.eat(b':')?;
            self.skip_ws();
            let value = self.value(depth + 1)?;
            entries.push((ObjectKey::Text(StrHandle::detached(key)), value));
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.i += 1;
                }
                Some(b'}') => {
                    self.i += 1;
                    return Ok(Value::Object(std::rc::Rc::new(std::cell::RefCell::new(
                        ObjectData { entries },
                    ))));
                }
                other => {
                    return Err(HostError::Io(format!(
                        "json.parse: expected `,` or `}}` at byte {} (got {other:?})",
                        self.i
                    )));
                }
            }
        }
    }

    fn array(&mut self, depth: usize) -> Result<Value, HostError> {
        self.eat(b'[')?;
        let mut elems: Vec<Value> = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.i += 1;
            return Ok(Value::List(ListHandle::detached(elems)));
        }
        loop {
            self.skip_ws();
            elems.push(self.value(depth + 1)?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.i += 1;
                }
                Some(b']') => {
                    self.i += 1;
                    return Ok(Value::List(ListHandle::detached(elems)));
                }
                other => {
                    return Err(HostError::Io(format!(
                        "json.parse: expected `,` or `]` at byte {} (got {other:?})",
                        self.i
                    )));
                }
            }
        }
    }

    fn string(&mut self) -> Result<Box<[u8]>, HostError> {
        self.eat(b'"')?;
        let mut out: Vec<u8> = Vec::new();
        loop {
            let Some(c) = self.peek() else {
                return Err(HostError::Io("json.parse: unterminated string".into()));
            };
            self.i += 1;
            match c {
                b'"' => return Ok(out.into_boxed_slice()),
                b'\\' => {
                    let Some(esc) = self.peek() else {
                        return Err(HostError::Io("json.parse: bad escape".into()));
                    };
                    self.i += 1;
                    match esc {
                        b'"' => out.push(b'"'),
                        b'\\' => out.push(b'\\'),
                        b'/' => out.push(b'/'),
                        b'b' => out.push(0x08),
                        b'f' => out.push(0x0C),
                        b'n' => out.push(b'\n'),
                        b'r' => out.push(b'\r'),
                        b't' => out.push(b'\t'),
                        b'u' => {
                            let cp = self.hex4()?;
                            // 代理对（S1b 边界：Basic Multilingual Plane 之外
                            // 的 astral 字符按 UTF-8 替换序列降级——029/031
                            // 语料不含；完整代理对面=后续切片）。
                            let ch = char::from_u32(cp as u32)
                                .unwrap_or(char::REPLACEMENT_CHARACTER);
                            let mut buf = [0u8; 4];
                            out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                        }
                        other => {
                            return Err(HostError::Io(format!(
                                "json.parse: unknown escape \\{}",
                                other as char
                            )));
                        }
                    }
                }
                other => out.push(other),
            }
        }
    }

    fn hex4(&mut self) -> Result<u16, HostError> {
        if self.i + 4 > self.b.len() {
            return Err(HostError::Io("json.parse: bad \\u escape".into()));
        }
        let s = std::str::from_utf8(&self.b[self.i..self.i + 4])
            .map_err(|_| HostError::Io("json.parse: bad \\u escape".into()))?;
        let v = u16::from_str_radix(s, 16)
            .map_err(|_| HostError::Io("json.parse: bad \\u escape".into()))?;
        self.i += 4;
        Ok(v)
    }

    fn number(&mut self) -> Result<Value, HostError> {
        let start = self.i;
        if self.peek() == Some(b'-') {
            self.i += 1;
        }
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.i += 1;
        }
        let mut is_float = false;
        if self.peek() == Some(b'.') {
            is_float = true;
            self.i += 1;
            while self.peek().is_some_and(|c| c.is_ascii_digit()) {
                self.i += 1;
            }
        }
        if matches!(self.peek(), Some(b'e') | Some(b'E')) {
            is_float = true;
            self.i += 1;
            if matches!(self.peek(), Some(b'+') | Some(b'-')) {
                self.i += 1;
            }
            while self.peek().is_some_and(|c| c.is_ascii_digit()) {
                self.i += 1;
            }
        }
        let text = std::str::from_utf8(&self.b[start..self.i])
            .map_err(|_| HostError::Io("json.parse: bad number".into()))?;
        if !is_float {
            if let Ok(v) = text.parse::<i32>() {
                return Ok(Value::I32(v));
            }
        }
        text.parse::<f64>()
            .map(Value::F64)
            .map_err(|_| HostError::Io(format!("json.parse: bad number `{text}`")))
    }
}

#[cfg(test)]
mod serialize_tests {
    use super::*;

    #[test]
    fn legacy_json_text_budget_and_missing_values() {
        let text = |bytes: &[u8]| Value::Str(StrHandle::detached(bytes.to_vec().into_boxed_slice()));
        let oversized = text(&vec![b' '; MAX_TEXT_BYTES + 1]);
        assert!(matches!(
            dispatch("auto.json.len.v1", &[oversized]),
            Err(HostError::Resource)
        ));
        let missing = dispatch("auto.json.get.v1", &[text(b"{}"), text(b"absent")]).unwrap();
        assert_eq!(text_bytes(&missing, "assert").unwrap().as_ref(), b"null");
        let invalid = dispatch("auto.json.type-of.v1", &[text(b"{")]).unwrap();
        assert_eq!(text_bytes(&invalid, "assert").unwrap().as_ref(), b"null");
    }

    /// A `float` is a JSON number like its wide sibling (PLAN-1157: the
    /// ordinary lane's float literal is `F32`, and a list holding one is
    /// carried through `state_save`).
    #[test]
    fn a_float_serializes_as_a_number() {
        let mut out = Vec::new();
        serialize_value(&Value::F32(1.5), None, &mut out, 0).unwrap();
        assert_eq!(out, b"1.5");
        let mut out = Vec::new();
        serialize_value(&Value::F32(2.0), None, &mut out, 0).unwrap();
        assert_eq!(out, b"2");
    }
}
