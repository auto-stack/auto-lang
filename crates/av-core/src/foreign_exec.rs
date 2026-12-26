//! PLAN-967 F0 (T-F0-I): AV-side generic foreign stub dispatch.
//!
//! F0 freezes the first admitted AV foreign domain: borrowed UTF-8 view
//! (`data: *const u8, byte_len: u64` — the shared `ResKind::ViewText`
//! lane) with `i32`/`bool` pure results or a fallible
//! `status + *mut i32 out` frame. Calls cross a real C ABI boundary via
//! function pointers loaded from the provider's build unit (the
//! generated shim cdylib). Admission stays fail-closed: without a
//! current-generation stub entry every foreign call is still refused,
//! and every rejection below happens BEFORE the callee runs —
//! `callee_count` only moves on a real call.
//!
//! Resource contract (frozen): per-call input view ≤
//! [`MAX_CALL_BYTES`]; per-run charged bytes ≤ [`MAX_RUN_BYTES`]; the
//! view is borrowed noescape (the host copies anything it must retain
//! before the call returns). The frozen panic channel: the GENERATED
//! SHIMS catch a provider panic in-unit (same std instance) and raise
//! the provider's exported panic flag; this module observes the flag
//! after every call and converts it into an independent HOST failure.
//! NO unwind ever crosses the C boundary (the frames are plain
//! `extern "C"`), a panic never reaches a guest frame, and it is never
//! re-reported as a normal i32/bool value.

use ace_foreign_contract::manual::SourceDecl;

/// Per-call input view budget (bytes). One byte over is a rejection.
pub const MAX_CALL_BYTES: usize = 65_536;
/// Per-run charged byte ledger (mirrors the console run budget shape).
pub const MAX_RUN_BYTES: usize = 1_048_576;

/// Pure `(view) -> i32` physical frame (plain C ABI; the panic channel
/// is the exported provider flag, never an unwind across the boundary).
pub type ViewUtf8I32Fn = unsafe extern "C" fn(data: *const u8, byte_len: u64) -> i32;
/// Pure `(view) -> bool` physical frame (0/1 byte lane).
pub type ViewUtf8BoolFn = unsafe extern "C" fn(data: *const u8, byte_len: u64) -> u8;
/// Fallible `(view, out) -> status` physical frame.
pub type ViewUtf8OutI32Fn =
    unsafe extern "C" fn(data: *const u8, byte_len: u64, out: *mut i32) -> i32;
/// PLAN-967 T-11: view + scalar frames (the importer's mixed-parameter
/// domain — one borrowed view plus i32 scalars).
pub type ViewI32I32ToI32Fn =
    unsafe extern "C" fn(data: *const u8, byte_len: u64, p0: i32, p1: i32) -> i32;
/// PLAN-1114: the one-scalar i32 lane of the same T-11 family (the
/// `(view, i32) -> i32` importable shape — the bool twin existed; this
/// closes the i32 half so a one-scalar pure op is never transmuted onto
/// the view-only frame with an unread scalar lane).
pub type ViewI32ToI32Fn = unsafe extern "C" fn(data: *const u8, byte_len: u64, p0: i32) -> i32;
pub type ViewI32ToBoolFn = unsafe extern "C" fn(data: *const u8, byte_len: u64, p0: i32) -> u8;
pub type ViewI32OutI32Fn =
    unsafe extern "C" fn(data: *const u8, byte_len: u64, p0: i32, out: *mut i32) -> i32;
/// PLAN-1064 T-FRAME: checked writable byte output borrow frames.
pub type ViewOutBytesI32Fn =
    unsafe extern "C" fn(data: *const u8, byte_len: u64, dst: *mut u8, cap: u64) -> i32;
pub type OutBytesI32Fn = unsafe extern "C" fn(dst: *mut u8, cap: u64) -> i32;
pub type OwnedHandleFn = unsafe extern "C" fn(handle: i64) -> i32;
pub type GuestCallbackFn = extern "C" fn(ctx: i64, item: i64) -> i64;
pub type CallbackI32Fn = unsafe extern "C" fn(GuestCallbackFn, i64, i32) -> i32;
pub type CompletionI32Fn = unsafe extern "C" fn(i32, *mut i32) -> i32;
/// PLAN-1007 C01: an event job START. The host registers an event port,
/// hands its id to the provider and returns; the provider completes it
/// from its own thread through the completion registry, exactly once.
/// Returns 0 = accepted, negative = named refusal (the await fails with
/// that status), positive = the start failed (reserved; the generated
/// shim reports a provider panic as 1) — a non-zero status means nobody
/// will complete the port. `args` are the source-visible i32 arguments in
/// order.
pub type EventStartFn =
    unsafe extern "C" fn(ctx: i64, port: u64, args: *const i32, argc: u8) -> i32;

#[derive(Clone, Copy, Debug)]
pub enum OwnedOpen {
    Text(unsafe extern "C" fn(*const u8, u64) -> i64),
    I32(unsafe extern "C" fn(i32) -> i64),
    Unit(unsafe extern "C" fn() -> i64),
}

#[derive(Clone, Copy, Debug)]
pub enum OwnedCall {
    Open {
        start: OwnedOpen,
        close: OwnedHandleFn,
        class: usize,
    },
    Borrow {
        call: OwnedHandleFn,
        class: usize,
    },
    Close {
        call: OwnedHandleFn,
        class: usize,
    },
}

pub enum OwnedArgument<'a> {
    Unit,
    I32(i32),
    Text(&'a [u8]),
}

impl OwnedCall {
    fn matches(self, sig: &ace_foreign_contract::ResourceSig, provider: &str) -> bool {
        use ace_foreign_contract::{ResKind, ResOut, ResourceForm};

        match (self, &sig.form, sig.params.as_slice()) {
            (
                OwnedCall::Open { start, .. },
                ResourceForm::Pure {
                    ret: ResOut::Handle { provider: owner },
                },
                params,
            ) if owner == provider => matches!(
                (start, params),
                (OwnedOpen::Text(_), [ResKind::ViewText])
                    | (OwnedOpen::I32(_), [ResKind::I32])
                    | (OwnedOpen::Unit(_), [])
            ),
            (
                OwnedCall::Borrow { .. } | OwnedCall::Close { .. },
                ResourceForm::Pure { ret: ResOut::I32 },
                [ResKind::Handle { provider: owner }],
            ) => owner == provider,
            _ => false,
        }
    }
}

fn next_owned_id() -> Option<i32> {
    use std::sync::atomic::{AtomicI32, Ordering};

    // Handles from a closed session must never alias a newly opened one,
    // even when two independent bindings have the same initial generation.
    static NEXT: AtomicI32 = AtomicI32::new(1);
    NEXT.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
        .ok()
}

/// The frozen F0/T-11 physical callables.
#[derive(Clone, Copy, Debug)]
pub enum ForeignCallable {
    PureI32(ViewUtf8I32Fn),
    PureBool(ViewUtf8BoolFn),
    FallibleOutI32(ViewUtf8OutI32Fn),
    /// T-11 mixed frames.
    ViewI32I32ToI32(ViewI32I32ToI32Fn),
    /// PLAN-1114: the `(view, i32) -> i32` lane (the T-11 family's i32
    /// one-scalar twin).
    ViewI32ToI32(ViewI32ToI32Fn),
    ViewI32ToBool(ViewI32ToBoolFn),
    ViewI32FallibleI32(ViewI32OutI32Fn),
    /// PLAN-1064 T-FRAME: checked writable out-buffer frames.
    ViewOutBytesToI32(ViewOutBytesI32Fn),
    OutBytesToI32(OutBytesI32Fn),
    Owned(OwnedCall),
    Callback(CallbackI32Fn),
    Completion {
        call: CompletionI32Fn,
        asynchronous: bool,
    },
    /// PLAN-1007 C01: a job the PROVIDER completes (never the executor
    /// thread): the calling chain parks on the event port instead.
    Event {
        start: EventStartFn,
    },
    /// PLAN-1303 (FFI-1A): Universal multi-arg C-ABI callable (up to 16 params / 16 u64 words).
    Dynamic(DynamicCallable),
}

/// Physical metadata for a universal multi-arg foreign stub (`FFI-1A`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DynamicCallable {
    pub addr: usize,
    pub sig_hash: u64,
}

/// Argument values for `ForeignStubTable::dispatch_dynamic` (`FFI-1A`/`FFI-1B`).
#[derive(Clone, Copy, Debug)]
pub enum DynamicArg<'a> {
    I32(i32),
    U32(u32),
    I64(i64),
    U64(u64),
    F32(f32),
    F64(f64),
    Bool(bool),
    Char(u32),
    ViewText(&'a [u8]),
    ViewBytes(&'a [u8]),
    OutBytes(i32),
    /// FFI-2A: `#[repr(C)]` struct passed by value or indirect pointer.
    RecVal(&'a CVal),
    /// FFI-2A: `#[repr(C)]` pointer (`const S*` / `S*` / `Out` `S*`).
    RecPtr(Option<&'a CVal>),
    /// FFI-2A: C `enum` discriminant (`i32` bits stored in `u32`).
    CEnum(u32),
    /// FFI-2B: opaque foreign handle raw `i64` token/pointer.
    TypedHandle(i64),
    /// FFI-3A: general C-ABI callback trampoline function pointer + optional lease userdata.
    GeneralCallback { fn_ptr: usize, userdata: Option<u64> },
    /// FFI-3B: typed slice view (`&[T]` / `&mut [T]`) over contiguous C bytes.
    TypedSlice {
        bytes: &'a [u8],
        len: usize,
        elem_size: usize,
    },
    /// FFI-3B: controlled raw pointer address passed as `u64` (gated by `UNSAFE_RAW_PTR_CAP`).
    RawPtr(u64),
}

/// FFI-2A: Dynamic C-ABI representation of a `#[repr(C)]` value for
/// marshalling between ACE's logical values and natural-alignment C memory.
#[derive(Debug, Clone, PartialEq)]
pub enum CVal {
    I8(i8),
    U8(u8),
    I16(i16),
    U16(u16),
    I32(i32),
    U32(u32),
    I64(i64),
    U64(u64),
    F32(f32),
    F64(f64),
    Bool(bool),
    Char(char),
    CStr(String),
    Struct(Vec<CVal>),
    Array(Vec<CVal>),
}

/// Heap-allocated, zero-initialized, aligned byte buffer for C struct marshalling.
struct AlignedBuf {
    ptr: *mut u8,
    len: usize,
    layout: std::alloc::Layout,
}

impl AlignedBuf {
    fn new(size: usize, align: usize) -> Result<Self, String> {
        let len = size.max(1);
        let eff_align = align.max(8);
        let layout = std::alloc::Layout::from_size_align(len, eff_align)
            .map_err(|e| format!("invalid C struct layout ({size}, align {eff_align}): {e}"))?;
        let ptr = unsafe { std::alloc::alloc_zeroed(layout) };
        if ptr.is_null() {
            return Err("out of memory allocating C struct shadow buffer".into());
        }
        Ok(Self { ptr, len, layout })
    }

    fn as_ptr(&self) -> *const u8 {
        self.ptr
    }

    fn as_mut_ptr(&mut self) -> *mut u8 {
        self.ptr
    }

    fn as_slice(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts(self.ptr, self.len) }
    }

    fn as_mut_slice(&mut self) -> &mut [u8] {
        unsafe { std::slice::from_raw_parts_mut(self.ptr, self.len) }
    }
}

impl Drop for AlignedBuf {
    fn drop(&mut self) {
        unsafe { std::alloc::dealloc(self.ptr, self.layout) };
    }
}

fn reject_err(code: &'static str, message: impl Into<String>) -> ForeignReject {
    ForeignReject {
        code,
        message: message.into(),
    }
}

fn pack_c_field(
    ty: &ace_foreign_contract::resource::CFieldType,
    val: &CVal,
    buf: &mut [u8],
    cstrs: &mut Vec<std::ffi::CString>,
) -> Result<(), ForeignReject> {
    use ace_foreign_contract::resource::CFieldType;
    match (ty, val) {
        (CFieldType::I8, CVal::I8(v)) => {
            buf[0] = *v as u8;
            Ok(())
        }
        (CFieldType::U8, CVal::U8(v)) => {
            buf[0] = *v;
            Ok(())
        }
        (CFieldType::I16, CVal::I16(v)) => {
            buf[..2].copy_from_slice(&v.to_le_bytes());
            Ok(())
        }
        (CFieldType::U16, CVal::U16(v)) => {
            buf[..2].copy_from_slice(&v.to_le_bytes());
            Ok(())
        }
        (CFieldType::I32, CVal::I32(v)) => {
            buf[..4].copy_from_slice(&v.to_le_bytes());
            Ok(())
        }
        (CFieldType::U32, CVal::U32(v)) => {
            buf[..4].copy_from_slice(&v.to_le_bytes());
            Ok(())
        }
        (CFieldType::I64, CVal::I64(v)) => {
            buf[..8].copy_from_slice(&v.to_le_bytes());
            Ok(())
        }
        (CFieldType::U64, CVal::U64(v)) => {
            buf[..8].copy_from_slice(&v.to_le_bytes());
            Ok(())
        }
        (CFieldType::RawPtr, CVal::U64(v)) => {
            buf[..8].copy_from_slice(&v.to_le_bytes());
            Ok(())
        }
        (CFieldType::CStr, CVal::CStr(s)) => {
            let cs = std::ffi::CString::new(s.as_str()).map_err(|_| {
                reject_err(
                    "foreign.cstr-nul",
                    "CStr struct field string contains interior NUL byte",
                )
            })?;
            let ptr_val = cs.as_ptr() as usize as u64;
            cstrs.push(cs);
            buf[..8].copy_from_slice(&ptr_val.to_le_bytes());
            Ok(())
        }
        (CFieldType::F32, CVal::F32(v)) => {
            buf[..4].copy_from_slice(&v.to_bits().to_le_bytes());
            Ok(())
        }
        (CFieldType::F64, CVal::F64(v)) => {
            buf[..8].copy_from_slice(&v.to_bits().to_le_bytes());
            Ok(())
        }
        (CFieldType::Bool, CVal::Bool(v)) => {
            buf[0] = u8::from(*v);
            Ok(())
        }
        (CFieldType::Char, CVal::Char(ch)) => {
            buf[..4].copy_from_slice(&(*ch as u32).to_le_bytes());
            Ok(())
        }
        (CFieldType::CEnum { unsigned: false, .. }, CVal::I32(v)) => {
            buf[..4].copy_from_slice(&v.to_le_bytes());
            Ok(())
        }
        (CFieldType::CEnum { unsigned: true, .. }, CVal::U32(v)) => {
            buf[..4].copy_from_slice(&v.to_le_bytes());
            Ok(())
        }
        (CFieldType::Struct(sub), _) => pack_c_struct_with_cstrs(sub, val, buf, cstrs),
        (CFieldType::Array { elem, len }, CVal::Array(items)) => {
            if items.len() != *len as usize {
                return Err(reject_err(
                    "foreign.array-len",
                    format!(
                        "fixed C array field expects {} elements, got {}",
                        len,
                        items.len()
                    ),
                ));
            }
            let (elem_sz, _) = elem
                .size_align()
                .map_err(|m| reject_err("foreign.layout", m))?;
            let elem_sz = elem_sz as usize;
            for (i, item) in items.iter().enumerate() {
                let start = i * elem_sz;
                pack_c_field(elem, item, &mut buf[start..start + elem_sz], cstrs)?;
            }
            Ok(())
        }
        _ => Err(reject_err(
            "foreign.lane",
            format!("C struct field value does not match declared type `{}`", ty.spell()),
        )),
    }
}

fn unpack_c_field(
    ty: &ace_foreign_contract::resource::CFieldType,
    buf: &[u8],
) -> Result<CVal, ForeignReject> {
    use ace_foreign_contract::resource::CFieldType;
    match ty {
        CFieldType::I8 => Ok(CVal::I8(buf[0] as i8)),
        CFieldType::U8 => Ok(CVal::U8(buf[0])),
        CFieldType::I16 => Ok(CVal::I16(i16::from_le_bytes(buf[..2].try_into().unwrap()))),
        CFieldType::U16 => Ok(CVal::U16(u16::from_le_bytes(buf[..2].try_into().unwrap()))),
        CFieldType::I32 => Ok(CVal::I32(i32::from_le_bytes(buf[..4].try_into().unwrap()))),
        CFieldType::U32 => Ok(CVal::U32(u32::from_le_bytes(buf[..4].try_into().unwrap()))),
        CFieldType::I64 => Ok(CVal::I64(i64::from_le_bytes(buf[..8].try_into().unwrap()))),
        CFieldType::U64 | CFieldType::RawPtr => {
            Ok(CVal::U64(u64::from_le_bytes(buf[..8].try_into().unwrap())))
        }
        CFieldType::CStr => {
            let ptr = u64::from_le_bytes(buf[..8].try_into().unwrap());
            if ptr == 0 {
                Ok(CVal::CStr(String::new()))
            } else {
                let cstr = unsafe { std::ffi::CStr::from_ptr(ptr as *const std::ffi::c_char) };
                let s = cstr.to_str().map_err(|_| {
                    reject_err("foreign.utf8", "C struct CStr field is not valid UTF-8")
                })?;
                Ok(CVal::CStr(s.to_owned()))
            }
        }
        CFieldType::F32 => Ok(CVal::F32(f32::from_bits(u32::from_le_bytes(
            buf[..4].try_into().unwrap(),
        )))),
        CFieldType::F64 => Ok(CVal::F64(f64::from_bits(u64::from_le_bytes(
            buf[..8].try_into().unwrap(),
        )))),
        CFieldType::Bool => match buf[0] {
            0 => Ok(CVal::Bool(false)),
            1 => Ok(CVal::Bool(true)),
            other => Err(reject_err(
                "foreign.bool",
                format!("C bool field byte 0x{other:02X} is outside {{0, 1}}"),
            )),
        },
        CFieldType::Char => {
            let code = u32::from_le_bytes(buf[..4].try_into().unwrap());
            let ch = char::from_u32(code).ok_or_else(|| {
                reject_err(
                    "foreign.char",
                    format!("C char field 0x{code:X} is not a valid Unicode scalar"),
                )
            })?;
            Ok(CVal::Char(ch))
        }
        CFieldType::CEnum { unsigned, .. } => {
            let raw = u32::from_le_bytes(buf[..4].try_into().unwrap());
            if *unsigned {
                Ok(CVal::U32(raw))
            } else {
                Ok(CVal::I32(raw as i32))
            }
        }
        CFieldType::Struct(sub) => unpack_c_struct(sub, buf),
        CFieldType::Array { elem, len } => {
            let (elem_sz, _) = elem
                .size_align()
                .map_err(|m| reject_err("foreign.layout", m))?;
            let elem_sz = elem_sz as usize;
            let mut out = Vec::with_capacity(*len as usize);
            for i in 0..(*len as usize) {
                let start = i * elem_sz;
                out.push(unpack_c_field(elem, &buf[start..start + elem_sz])?);
            }
            Ok(CVal::Array(out))
        }
    }
}

/// FFI-2A: Marshal a recursive `CVal::Struct` into natural-alignment C memory.
pub fn pack_c_struct(
    def: &ace_foreign_contract::resource::CStructDef,
    val: &CVal,
    buf: &mut [u8],
) -> Result<(), ForeignReject> {
    let mut local_cstrs = Vec::new();
    pack_c_struct_with_cstrs(def, val, buf, &mut local_cstrs)
}

/// FFI-2A / PLAN-1312: Marshal a recursive `CVal::Struct` into natural-alignment C memory,
/// storing any synthesized `CString` buffers into caller-owned `cstrs` keepalive.
pub fn pack_c_struct_with_cstrs(
    def: &ace_foreign_contract::resource::CStructDef,
    val: &CVal,
    buf: &mut [u8],
    cstrs: &mut Vec<std::ffi::CString>,
) -> Result<(), ForeignReject> {
    let CVal::Struct(fields) = val else {
        return Err(reject_err(
            "foreign.lane",
            format!("expected struct value for `{}`", def.name),
        ));
    };
    if fields.len() != def.fields.len() {
        return Err(reject_err(
            "foreign.lane",
            format!(
                "struct `{}` expects {} fields, got {}",
                def.name,
                def.fields.len(),
                fields.len()
            ),
        ));
    }
    let layout = def.layout().map_err(|m| reject_err("foreign.layout", m))?;
    let sz = layout.size as usize;
    if buf.len() < sz {
        return Err(reject_err(
            "foreign.layout",
            format!(
                "buffer size {} is smaller than `{}` layout size {}",
                buf.len(),
                def.name,
                sz
            ),
        ));
    }
    buf[..sz].fill(0);
    for (((_, fty), fval), &off) in def.fields.iter().zip(fields).zip(&layout.field_offsets) {
        let (fsz, _) = fty.size_align().map_err(|m| reject_err("foreign.layout", m))?;
        let off = off as usize;
        let fsz = fsz as usize;
        pack_c_field(fty, fval, &mut buf[off..off + fsz], cstrs)?;
    }
    Ok(())
}

/// FFI-2A: Unmarshal a natural-alignment C struct buffer back into a `CVal::Struct`,
/// validating `bool` and `char` field invariants at the boundary.
pub fn unpack_c_struct(
    def: &ace_foreign_contract::resource::CStructDef,
    buf: &[u8],
) -> Result<CVal, ForeignReject> {
    let layout = def.layout().map_err(|m| reject_err("foreign.layout", m))?;
    let sz = layout.size as usize;
    if buf.len() < sz {
        return Err(reject_err(
            "foreign.layout",
            format!(
                "buffer size {} is smaller than `{}` layout size {}",
                buf.len(),
                def.name,
                sz
            ),
        ));
    }
    let mut fields = Vec::with_capacity(def.fields.len());
    for ((_, fty), &off) in def.fields.iter().zip(&layout.field_offsets) {
        let (fsz, _) = fty.size_align().map_err(|m| reject_err("foreign.layout", m))?;
        let off = off as usize;
        let fsz = fsz as usize;
        fields.push(unpack_c_field(fty, &buf[off..off + fsz])?);
    }
    Ok(CVal::Struct(fields))
}

/// FFI-3B: Unpack one contiguous element from a typed slice buffer.
pub fn unpack_slice_elem(
    elem: &ace_foreign_contract::resource::SliceElem,
    buf: &[u8],
) -> Result<CVal, ForeignReject> {
    use ace_foreign_contract::resource::SliceElem;
    let (sz, _) = elem
        .elem_layout()
        .map_err(|m| reject_err("foreign.layout", m))?;
    let sz = sz as usize;
    if buf.len() < sz {
        return Err(reject_err(
            "foreign.layout",
            format!("slice element buffer {} < {sz}", buf.len()),
        ));
    }
    match elem {
        SliceElem::I8 => Ok(CVal::I8(buf[0] as i8)),
        SliceElem::U8 => Ok(CVal::U8(buf[0])),
        SliceElem::I16 => Ok(CVal::I16(i16::from_le_bytes(buf[..2].try_into().unwrap()))),
        SliceElem::U16 => Ok(CVal::U16(u16::from_le_bytes(buf[..2].try_into().unwrap()))),
        SliceElem::I32 => Ok(CVal::I32(i32::from_le_bytes(buf[..4].try_into().unwrap()))),
        SliceElem::U32 => Ok(CVal::U32(u32::from_le_bytes(buf[..4].try_into().unwrap()))),
        SliceElem::I64 => Ok(CVal::I64(i64::from_le_bytes(buf[..8].try_into().unwrap()))),
        SliceElem::U64 => Ok(CVal::U64(u64::from_le_bytes(buf[..8].try_into().unwrap()))),
        SliceElem::F32 => Ok(CVal::F32(f32::from_bits(u32::from_le_bytes(
            buf[..4].try_into().unwrap(),
        )))),
        SliceElem::F64 => Ok(CVal::F64(f64::from_bits(u64::from_le_bytes(
            buf[..8].try_into().unwrap(),
        )))),
        SliceElem::Bool => Ok(CVal::Bool(buf[0] != 0)),
        SliceElem::Char => {
            let code = u32::from_le_bytes(buf[..4].try_into().unwrap());
            let ch = char::from_u32(code).ok_or_else(|| {
                reject_err("foreign.char", format!("invalid Unicode scalar 0x{code:X} in slice"))
            })?;
            Ok(CVal::Char(ch))
        }
        SliceElem::Rec(def) => unpack_c_struct(def, &buf[..sz]),
    }
}

/// PLAN-1305 (`FFI-1C`): C-ABI transfer descriptor for owned `Str` and raw `Bytes`
/// returns across the foreign boundary. The host always copies out of `ptr[..len]`
/// and then unconditionally invokes `drop_fn(ptr, len, cap)` (even on error or UTF-8
/// rejection), guaranteeing zero leaks across FFI heaps.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct AceOwnedBuf {
    pub ptr: *mut u8,
    pub len: u64,
    pub cap: u64,
    pub drop_fn: Option<unsafe extern "C" fn(*mut u8, u64, u64)>,
}

struct OwnedBufGuard(AceOwnedBuf);
impl Drop for OwnedBufGuard {
    fn drop(&mut self) {
        if let Some(df) = self.0.drop_fn.take() {
            unsafe { df(self.0.ptr, self.0.len, self.0.cap) };
        }
    }
}

/// Wide scalar value crossing a dynamic FFI boundary (`FFI-1B`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ForeignScalarValue {
    I32(i32),
    U32(u32),
    I64(i64),
    U64(u64),
    F32(f32),
    F64(f64),
    Bool(bool),
    Char(char),
    Unit,
}

impl ForeignScalarValue {
    pub fn into_value(self) -> crate::contract::Value {
        use crate::contract::Value;
        match self {
            ForeignScalarValue::I32(v) => Value::I32(v),
            ForeignScalarValue::U32(v) => Value::U32(v),
            ForeignScalarValue::I64(v) => Value::I64(v),
            ForeignScalarValue::U64(v) => Value::U64(v),
            ForeignScalarValue::F32(v) => Value::F32(v),
            ForeignScalarValue::F64(v) => Value::F64(v),
            ForeignScalarValue::Bool(v) => Value::Bool(v),
            ForeignScalarValue::Char(v) => Value::Char(v),
            ForeignScalarValue::Unit => Value::Unit,
        }
    }
}

/// Deterministic signature hash binding `ResourceSig` to a `ForeignCallable::Dynamic` stub.
pub fn resource_sig_hash(sig: &ace_foreign_contract::resource::ResourceSig) -> u64 {
    use ace_foreign_contract::resource::{ResKind, ResOut, ResourceForm};
    let mut h: u64 = 0xcbf29ce484222325;
    let mut mix = |bytes: &[u8]| {
        for &b in bytes {
            h ^= b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
    };
    // Nominal spelling omits field layout. On Linux two same-name records
    // can even use different register banks or a different sret convention.
    if sig.has_by_value_record() && linux_abi().is_some() {
        mix(&serde_json::to_vec(sig).expect("validated ResourceSig serializes"));
        return h;
    }
    mix(&(sig.params.len() as u32).to_le_bytes());
    if sig.wide_scalars {
        mix(&[0x57, 0x01]);
    }
    if sig.owned_bytes {
        mix(&[0x4F, 0x01]);
    }
    if sig.repr_c {
        mix(&[0x52, 0x01]);
    }
    if sig.typed_handles {
        mix(&[0x48, 0x01]);
    }
    if sig.general_callbacks {
        mix(&[0x43, 0x01]);
    }
    if sig.typed_slices {
        mix(&[0x53, 0x01]);
    }
    if sig.async_completion {
        mix(&[0x41, 0x01]);
    }
    match sig.structured_error {
        Some(ace_foreign_contract::resource::StructuredReturn::ResultI32) => mix(&[0x45, 0x01]),
        Some(ace_foreign_contract::resource::StructuredReturn::Option) => mix(&[0x45, 0x02]),
        None => {}
    }
    for p in &sig.params {
        match p {
            ResKind::I32 => mix(&[0x01]),
            ResKind::Bool => mix(&[0x02]),
            ResKind::ViewText => mix(&[0x03]),
            ResKind::OutBytes => mix(&[0x04]),
            other => {
                mix(&[0xFF]);
                mix(other.spell().as_bytes());
            }
        }
    }
    match &sig.form {
        ResourceForm::Pure { ret } => {
            mix(&[0x10]);
            match ret {
                ResOut::I32 => mix(&[0x01]),
                ResOut::Bool => mix(&[0x02]),
                other => {
                    mix(&[0xFF]);
                    mix(other.spell().as_bytes());
                }
            }
        }
        ResourceForm::Fallible { ctx, out } => {
            mix(&[0x20, ctx.is_some() as u8]);
            match out {
                Some(ResOut::I32) => mix(&[0x01]),
                Some(other) => {
                    mix(&[0xFE]);
                    mix(other.spell().as_bytes());
                }
                None => mix(&[0x00]),
            }
        }
    }
    h
}

fn linux_abi() -> Option<ace_foreign_contract::plan::ProviderAbi> {
    use ace_foreign_contract::plan::ProviderAbi;
    ProviderAbi::current().filter(|abi| *abi != ProviderAbi::Win64)
}

/// Returns true iff `sig` is within the `FFI-1A`/`FFI-1B` universal dynamic dispatch domain.
pub fn is_dynamic_admissible(sig: &ace_foreign_contract::resource::ResourceSig) -> bool {
    use ace_foreign_contract::resource::{
        win64_is_register_sized, ResKind, ResOut, ResourceForm, StructuredReturn,
    };
    if sig.validate().is_err() || sig.params.len() > 16 {
        return false;
    }
    if let Some(abi) = linux_abi() {
        if ace_foreign_contract::aggregate::LinuxCall::plan(abi, sig).is_err() {
            return false;
        }
    }
    let mut words: usize = 0;
    let mut out_bytes = 0usize;
    for p in &sig.params {
        match p {
            ResKind::I32 | ResKind::Bool => words += 1,
            ResKind::U32 | ResKind::I64 | ResKind::U64 | ResKind::F32 | ResKind::F64 | ResKind::Char
                if sig.wide_scalars =>
            {
                words += 1
            }
            ResKind::RecVal(_) | ResKind::RecPtr { .. } | ResKind::CEnum(_) if sig.repr_c => {
                words += 1
            }
            ResKind::TypedHandle { .. } if sig.typed_handles => words += 1,
            ResKind::GeneralCallback(cb) if sig.general_callbacks => {
                words += 1 + usize::from(cb.userdata_pos.is_some());
            }
            ResKind::ViewText => words += 2,
            ResKind::ViewBytes if sig.owned_bytes => words += 2,
            ResKind::TypedSlice { .. } if sig.typed_slices => words += 2,
            ResKind::RawPtr { .. } if sig.typed_slices => words += 1,
            ResKind::OutBytes => {
                out_bytes += 1;
                words += 2;
            }
            _ => return false,
        }
    }
    if out_bytes > 1 {
        return false;
    }
    if sig.async_completion {
        return out_bytes == 0
            && words + 3 <= 16
            && matches!(
                &sig.form,
                ResourceForm::Pure {
                    ret: ResOut::I32
                        | ResOut::Bool
                        | ResOut::U32
                        | ResOut::I64
                        | ResOut::U64
                        | ResOut::F32
                        | ResOut::F64
                        | ResOut::Char
                        | ResOut::Void
                        | ResOut::CEnum(_)
                        | ResOut::TypedHandle(_),
                } | ResourceForm::Fallible {
                    ctx: None,
                    out: None
                        | Some(
                            ResOut::I32
                                | ResOut::Bool
                                | ResOut::U32
                                | ResOut::I64
                                | ResOut::U64
                                | ResOut::F32
                                | ResOut::F64
                                | ResOut::Char
                                | ResOut::CEnum(_)
                                | ResOut::TypedHandle(_)
                        ),
                }
            );
    }
    match &sig.form {
        ResourceForm::Pure {
            ret: ResOut::I32 | ResOut::Bool,
        } => words <= 16,
        ResourceForm::Pure {
            ret: ResOut::TypedHandle(_),
        } if sig.typed_handles => words <= 16,
        ResourceForm::Pure {
            ret: ResOut::OwnedStr | ResOut::OwnedBytes,
        } if sig.owned_bytes && out_bytes == 0 => words + 1 <= 16,
        ResourceForm::Pure {
            ret:
                ResOut::U32
                | ResOut::I64
                | ResOut::U64
                | ResOut::F32
                | ResOut::F64
                | ResOut::Char
                | ResOut::Void,
        } if sig.wide_scalars => words <= 16,
        ResourceForm::Pure { ret: ResOut::Void }
            if sig.repr_c
                || sig.typed_handles
                || sig.owned_bytes
                || sig.general_callbacks
                || sig.typed_slices =>
        {
            words <= 16
        }
        ResourceForm::Pure {
            ret: ResOut::RecVal(def),
        } if sig.repr_c && out_bytes == 0 => {
            let extra = def
                .layout()
                .map(|l| usize::from(!win64_is_register_sized(l.size)))
                .unwrap_or(1);
            words + extra <= 16
        }
        ResourceForm::Pure {
            ret: ResOut::CEnum(_),
        } if sig.repr_c => words <= 16,
        ResourceForm::Fallible {
            ctx: None,
            out: None,
        } if sig.structured_error == Some(StructuredReturn::ResultI32) && out_bytes == 0 => {
            words <= 16
        }
        ResourceForm::Fallible {
            ctx: None,
            out: Some(ResOut::TypedHandle(_)),
        } if sig.typed_handles && out_bytes == 0 => words + 1 <= 16,
        ResourceForm::Fallible {
            ctx: None,
            out: Some(ResOut::OwnedStr | ResOut::OwnedBytes),
        } if sig.owned_bytes && out_bytes == 0 => words + 1 <= 16,
        ResourceForm::Fallible {
            ctx: None,
            out: Some(ResOut::RecVal(_) | ResOut::CEnum(_)),
        } if sig.repr_c && out_bytes == 0 => words + 1 <= 16,
        ResourceForm::Fallible {
            ctx: None,
            out: Some(ResOut::I32),
        } if out_bytes == 0 => words + 1 <= 16,
        ResourceForm::Fallible {
            ctx: None,
            out:
                Some(
                    ResOut::Bool
                    | ResOut::U32
                    | ResOut::I64
                    | ResOut::U64
                    | ResOut::F32
                    | ResOut::F64
                    | ResOut::Char,
                ),
        } if sig.wide_scalars && out_bytes == 0 => words + 1 <= 16,
        _ => false,
    }
}

#[derive(Clone, Copy)]
enum DynRetBank {
    Gp,
    F32,
    F64,
    Void,
}

#[derive(Clone, Copy)]
enum DynRetBits {
    Gp(u64),
    F32(u32),
    F64(u64),
    Void,
}

#[cfg(all(
    target_os = "linux",
    target_env = "gnu",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
mod linux_scalar;

macro_rules! invoke_fp_gp_ret {
    ($addr:expr, $w:expr, $wlen:expr, $fp:expr, $ret:ty) => {{
        macro_rules! call16 {
            ($t0:ty, $v0:expr, $t1:ty, $v1:expr, $t2:ty, $v2:expr, $t3:ty, $v3:expr) => {{
                (std::mem::transmute::<
                    usize,
                    unsafe extern "C" fn(
                        $t0, $t1, $t2, $t3,
                        u64, u64, u64, u64, u64, u64, u64, u64, u64, u64, u64, u64,
                    ) -> $ret,
                >($addr))(
                    $v0, $v1, $v2, $v3,
                    $w[4], $w[5], $w[6], $w[7], $w[8], $w[9], $w[10], $w[11], $w[12], $w[13], $w[14], $w[15],
                )
            }};
        }
        match $wlen {
            0 => (std::mem::transmute::<usize, unsafe extern "C" fn() -> $ret>($addr))(),
            1 => match $fp & 1 {
                0 => (std::mem::transmute::<usize, unsafe extern "C" fn(u64) -> $ret>($addr))($w[0]),
                _ => (std::mem::transmute::<usize, unsafe extern "C" fn(f64) -> $ret>($addr))(f64::from_bits($w[0])),
            },
            2 => match $fp & 3 {
                0 => (std::mem::transmute::<usize, unsafe extern "C" fn(u64, u64) -> $ret>($addr))($w[0], $w[1]),
                1 => (std::mem::transmute::<usize, unsafe extern "C" fn(f64, u64) -> $ret>($addr))(f64::from_bits($w[0]), $w[1]),
                2 => (std::mem::transmute::<usize, unsafe extern "C" fn(u64, f64) -> $ret>($addr))($w[0], f64::from_bits($w[1])),
                _ => (std::mem::transmute::<usize, unsafe extern "C" fn(f64, f64) -> $ret>($addr))(f64::from_bits($w[0]), f64::from_bits($w[1])),
            },
            3 => match $fp & 7 {
                0 => (std::mem::transmute::<usize, unsafe extern "C" fn(u64, u64, u64) -> $ret>($addr))($w[0], $w[1], $w[2]),
                1 => (std::mem::transmute::<usize, unsafe extern "C" fn(f64, u64, u64) -> $ret>($addr))(f64::from_bits($w[0]), $w[1], $w[2]),
                2 => (std::mem::transmute::<usize, unsafe extern "C" fn(u64, f64, u64) -> $ret>($addr))($w[0], f64::from_bits($w[1]), $w[2]),
                3 => (std::mem::transmute::<usize, unsafe extern "C" fn(f64, f64, u64) -> $ret>($addr))(f64::from_bits($w[0]), f64::from_bits($w[1]), $w[2]),
                4 => (std::mem::transmute::<usize, unsafe extern "C" fn(u64, u64, f64) -> $ret>($addr))($w[0], $w[1], f64::from_bits($w[2])),
                5 => (std::mem::transmute::<usize, unsafe extern "C" fn(f64, u64, f64) -> $ret>($addr))(f64::from_bits($w[0]), $w[1], f64::from_bits($w[2])),
                6 => (std::mem::transmute::<usize, unsafe extern "C" fn(u64, f64, f64) -> $ret>($addr))($w[0], f64::from_bits($w[1]), f64::from_bits($w[2])),
                _ => (std::mem::transmute::<usize, unsafe extern "C" fn(f64, f64, f64) -> $ret>($addr))(f64::from_bits($w[0]), f64::from_bits($w[1]), f64::from_bits($w[2])),
            },
            4 => match $fp & 15 {
                0 => (std::mem::transmute::<usize, unsafe extern "C" fn(u64, u64, u64, u64) -> $ret>($addr))($w[0], $w[1], $w[2], $w[3]),
                1 => (std::mem::transmute::<usize, unsafe extern "C" fn(f64, u64, u64, u64) -> $ret>($addr))(f64::from_bits($w[0]), $w[1], $w[2], $w[3]),
                2 => (std::mem::transmute::<usize, unsafe extern "C" fn(u64, f64, u64, u64) -> $ret>($addr))($w[0], f64::from_bits($w[1]), $w[2], $w[3]),
                3 => (std::mem::transmute::<usize, unsafe extern "C" fn(f64, f64, u64, u64) -> $ret>($addr))(f64::from_bits($w[0]), f64::from_bits($w[1]), $w[2], $w[3]),
                4 => (std::mem::transmute::<usize, unsafe extern "C" fn(u64, u64, f64, u64) -> $ret>($addr))($w[0], $w[1], f64::from_bits($w[2]), $w[3]),
                5 => (std::mem::transmute::<usize, unsafe extern "C" fn(f64, u64, f64, u64) -> $ret>($addr))(f64::from_bits($w[0]), $w[1], f64::from_bits($w[2]), $w[3]),
                6 => (std::mem::transmute::<usize, unsafe extern "C" fn(u64, f64, f64, u64) -> $ret>($addr))($w[0], f64::from_bits($w[1]), f64::from_bits($w[2]), $w[3]),
                7 => (std::mem::transmute::<usize, unsafe extern "C" fn(f64, f64, f64, u64) -> $ret>($addr))(f64::from_bits($w[0]), f64::from_bits($w[1]), f64::from_bits($w[2]), $w[3]),
                8 => (std::mem::transmute::<usize, unsafe extern "C" fn(u64, u64, u64, f64) -> $ret>($addr))($w[0], $w[1], $w[2], f64::from_bits($w[3])),
                9 => (std::mem::transmute::<usize, unsafe extern "C" fn(f64, u64, u64, f64) -> $ret>($addr))(f64::from_bits($w[0]), $w[1], $w[2], f64::from_bits($w[3])),
                10 => (std::mem::transmute::<usize, unsafe extern "C" fn(u64, f64, u64, f64) -> $ret>($addr))($w[0], f64::from_bits($w[1]), $w[2], f64::from_bits($w[3])),
                11 => (std::mem::transmute::<usize, unsafe extern "C" fn(f64, f64, u64, f64) -> $ret>($addr))(f64::from_bits($w[0]), f64::from_bits($w[1]), $w[2], f64::from_bits($w[3])),
                12 => (std::mem::transmute::<usize, unsafe extern "C" fn(u64, u64, f64, f64) -> $ret>($addr))($w[0], $w[1], f64::from_bits($w[2]), f64::from_bits($w[3])),
                13 => (std::mem::transmute::<usize, unsafe extern "C" fn(f64, u64, f64, f64) -> $ret>($addr))(f64::from_bits($w[0]), $w[1], f64::from_bits($w[2]), f64::from_bits($w[3])),
                14 => (std::mem::transmute::<usize, unsafe extern "C" fn(u64, f64, f64, f64) -> $ret>($addr))($w[0], f64::from_bits($w[1]), f64::from_bits($w[2]), f64::from_bits($w[3])),
                _ => (std::mem::transmute::<usize, unsafe extern "C" fn(f64, f64, f64, f64) -> $ret>($addr))(f64::from_bits($w[0]), f64::from_bits($w[1]), f64::from_bits($w[2]), f64::from_bits($w[3])),
            },
            5..=16 => match $fp & 15 {
                0 => call16!(u64, $w[0], u64, $w[1], u64, $w[2], u64, $w[3]),
                1 => call16!(f64, f64::from_bits($w[0]), u64, $w[1], u64, $w[2], u64, $w[3]),
                2 => call16!(u64, $w[0], f64, f64::from_bits($w[1]), u64, $w[2], u64, $w[3]),
                3 => call16!(f64, f64::from_bits($w[0]), f64, f64::from_bits($w[1]), u64, $w[2], u64, $w[3]),
                4 => call16!(u64, $w[0], u64, $w[1], f64, f64::from_bits($w[2]), u64, $w[3]),
                5 => call16!(f64, f64::from_bits($w[0]), u64, $w[1], f64, f64::from_bits($w[2]), u64, $w[3]),
                6 => call16!(u64, $w[0], f64, f64::from_bits($w[1]), f64, f64::from_bits($w[2]), u64, $w[3]),
                7 => call16!(f64, f64::from_bits($w[0]), f64, f64::from_bits($w[1]), f64, f64::from_bits($w[2]), u64, $w[3]),
                8 => call16!(u64, $w[0], u64, $w[1], u64, $w[2], f64, f64::from_bits($w[3])),
                9 => call16!(f64, f64::from_bits($w[0]), u64, $w[1], u64, $w[2], f64, f64::from_bits($w[3])),
                10 => call16!(u64, $w[0], f64, f64::from_bits($w[1]), u64, $w[2], f64, f64::from_bits($w[3])),
                11 => call16!(f64, f64::from_bits($w[0]), f64, f64::from_bits($w[1]), u64, $w[2], f64, f64::from_bits($w[3])),
                12 => call16!(u64, $w[0], u64, $w[1], f64, f64::from_bits($w[2]), f64, f64::from_bits($w[3])),
                13 => call16!(f64, f64::from_bits($w[0]), u64, $w[1], f64, f64::from_bits($w[2]), f64, f64::from_bits($w[3])),
                14 => call16!(u64, $w[0], f64, f64::from_bits($w[1]), f64, f64::from_bits($w[2]), f64, f64::from_bits($w[3])),
                _ => call16!(f64, f64::from_bits($w[0]), f64, f64::from_bits($w[1]), f64, f64::from_bits($w[2]), f64, f64::from_bits($w[3])),
            },
            _ => unreachable!("is_dynamic_admissible caps physical words at 16"),
        }
    }};
}

#[inline(never)]
unsafe fn invoke_c_dynamic(
    addr: usize,
    w: &[u64; 16],
    wlen: usize,
    fp_mask_0_3: u8,
    ret_bank: DynRetBank,
) -> DynRetBits {
    match ret_bank {
        DynRetBank::Gp => DynRetBits::Gp(unsafe { invoke_fp_gp_ret!(addr, w, wlen, fp_mask_0_3, u64) }),
        DynRetBank::F32 => {
            DynRetBits::F32(unsafe { invoke_fp_gp_ret!(addr, w, wlen, fp_mask_0_3, f32) }.to_bits())
        }
        DynRetBank::F64 => {
            DynRetBits::F64(unsafe { invoke_fp_gp_ret!(addr, w, wlen, fp_mask_0_3, f64) }.to_bits())
        }
        DynRetBank::Void => {
            unsafe { invoke_fp_gp_ret!(addr, w, wlen, fp_mask_0_3, ()) };
            DynRetBits::Void
        }
    }
}

#[derive(Clone, Copy)]
struct CallbackSlot {
    data: *mut (),
    invoke: unsafe fn(*mut (), i32, i32) -> Option<i32>,
}

thread_local! {
    static SYNC_CALLBACK: std::cell::Cell<Option<CallbackSlot>> = const {
        std::cell::Cell::new(None)
    };
}

struct CallbackScope<'a>(std::marker::PhantomData<&'a mut ()>);

impl<'a> CallbackScope<'a> {
    fn enter<F: FnMut(i32, i32) -> Option<i32>>(call: &'a mut F) -> Option<Self> {
        unsafe fn invoke<F: FnMut(i32, i32) -> Option<i32>>(
            data: *mut (),
            ctx: i32,
            item: i32,
        ) -> Option<i32> {
            unsafe { (&mut *data.cast::<F>())(ctx, item) }
        }
        SYNC_CALLBACK.with(|active| {
            if active.get().is_some() {
                return None;
            }
            active.set(Some(CallbackSlot {
                data: std::ptr::from_mut(call).cast(),
                invoke: invoke::<F>,
            }));
            Some(Self(std::marker::PhantomData))
        })
    }
}

impl Drop for CallbackScope<'_> {
    fn drop(&mut self) {
        SYNC_CALLBACK.with(|active| active.set(None));
    }
}

extern "C" fn callback_trampoline(ctx: i64, item: i64) -> i64 {
    let (Ok(ctx), Ok(item)) = (i32::try_from(ctx), i32::try_from(item)) else {
        return i64::MIN;
    };
    SYNC_CALLBACK.with(|active| {
        let Some(slot) = active.take() else {
            return i64::MIN;
        };
        // The slot borrows the current stack frame, is available on this
        // thread only, and is unavailable during the callback itself.
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe {
            (slot.invoke)(slot.data, ctx, item)
        }));
        active.set(Some(slot));
        result.ok().flatten().map(i64::from).unwrap_or(i64::MIN)
    })
}

/// Access rights for a host-managed checked writable output borrow frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutBufferRights {
    ReadOnly,
    ReadWrite,
}

/// Checked writable output borrow frame `{owner, origin, generation, offset, capacity, rights}`
/// backing `ResKind::OutBytes` calls on the AV host. Runtime pointers never enter build caches.
#[derive(Clone, Debug)]
pub struct OutBufferFrame {
    pub owner: String,
    pub origin: String,
    pub generation: u64,
    pub backing: Vec<u8>,
    pub offset: usize,
    pub capacity: usize,
    pub rights: OutBufferRights,
    pub pin_flag: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pub closed: bool,
    pub last_published: usize,
}

impl OutBufferFrame {
    pub fn new(
        owner: impl Into<String>,
        origin: impl Into<String>,
        generation: u64,
        backing: Vec<u8>,
        offset: usize,
        capacity: usize,
        rights: OutBufferRights,
    ) -> Self {
        Self {
            owner: owner.into(),
            origin: origin.into(),
            generation,
            backing,
            offset,
            capacity,
            rights,
            pin_flag: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            closed: false,
            last_published: 0,
        }
    }

    pub fn is_pinned(&self) -> bool {
        self.pin_flag.load(std::sync::atomic::Ordering::SeqCst)
    }
}

/// One admitted stub: the (provider, symbol, content_version) identity
/// at a binding generation, plus the physical callable.
#[derive(Clone, Debug)]
pub struct ForeignStub {
    pub provider: String,
    pub symbol: String,
    pub content_version: String,
    pub generation: u64,
    pub callable: ForeignCallable,
    /// T-05 F1 (AC-INT-1026 / IF-CALL): the view wire carries a
    /// `p967.frame/1` tag frame for this declaration — the AV admission
    /// validates the frame BEFORE any dispatch (a bad frame is a named
    /// `foreign.frame` rejection with callee_count unchanged).
    pub frame: bool,
}

impl ForeignStub {
    /// Construct a non-frame stub (the pre-F1 spelling).
    pub fn new(
        provider: String,
        symbol: String,
        content_version: String,
        generation: u64,
        callable: ForeignCallable,
    ) -> Self {
        Self {
            provider,
            symbol,
            content_version,
            generation,
            callable,
            frame: false,
        }
    }
}

// ---------------------------------------------------------------------------
// p967.frame/1 — the frozen IF-CALL tag parameter frame (AC-INT-1026).
//
// Canonical TEXT encoding over the ViewText wire (UTF-8 overall; ASCII
// LF-terminated HEADERS with decimal lengths; payloads are read EXACTLY
// by length and may contain ANY byte, including LF):
//   p967.frame/1 LF
//   'r' SP tag SP len LF + <len> payload bytes LF     (receiver; EVERY payload is LF-terminated)
//   'p' SP count LF                                    (count 0..=8)
//   [tag SP len LF + payload LF] x count              (positionals)
//   'k' SP count LF                                    (count 0..=8)
//   [namelen LF + name bytes + tag SP len LF + payload LF] x count (no separator after the name)
//                                                      (namelen 1..=64)
//   NOTHING may follow (exact consume).
// tags: `n` (len 0) | `i` (i32 decimal) | `b` (`0`/`1`, len 1)
//       | `t` (any bytes, len 0..=4096)  | `o` (u64 decimal)
//
// PLAN-1129: the same layout carries a second wire version, `p967.frame/2`
// LF, which is the superset above plus the typed float tags
//   `d` (f64 bits) | `f` (f32 bits): payload `<w2> <w1> <w0>` — three
//   unsigned decimals (1..=7 digits each) carrying the 64-bit pattern
//   21 / 21 / 22 bits from the top; every word stays below its bound.
// A `/1` frame never carries `d`/`f`; a `/1` `t` payload keeps whatever the
// provider's legacy mode makes of it. This validator and the generated shim
// decoder (`auto_bindgen::rust_import::FRAME_SHIM_PRELUDE`) accept the same
// byte set — change them together.
// ---------------------------------------------------------------------------

/// Frame caps (frozen with the encoding).
pub const FRAME_MAX_POSITIONALS: usize = 8;
pub const FRAME_MAX_KWARGS: usize = 8;
pub const FRAME_MAX_TEXT: usize = 4096;
pub const FRAME_MAX_NAME: usize = 64;

/// The three wire headers of the tag frame, in version order.
pub const FRAME_HEADERS: [&[u8]; 3] = [b"p967.frame/1\n", b"p967.frame/2\n", b"p967.frame/3\n"];

/// Whether `tag` belongs to `version` of the tag-frame vocabulary (the typed
/// float tags ride `/2` and its `/3` superset).
fn frame_tag_ok(tag: u8, version: u8) -> bool {
    matches!(tag, b'n' | b'i' | b'b' | b't' | b'o') || (version >= 2 && matches!(tag, b'd' | b'f'))
}

/// Strictly parse and validate a `p967.frame/1`, `/2` or `/3` wire frame.
///
/// PLAN-1137: `p967.frame/3` is the `/2` vocabulary with NO receiver — only
/// `py_binop` speaks it (left and right operand as positionals 0 and 1, the
/// op word as the `op` kwarg; see the provider source). It is a new wire
/// version so that an older admission or provider shim refuses it by name. Guest-supplied tags/lengths are never trusted: every structural
/// violation is `Err` with a stable reason (the caller rejects with
/// `foreign.frame` BEFORE dispatch — callee_count stays unchanged). The
/// parse is CURSOR-driven: headers are ASCII lines; payloads are read
/// EXACTLY by length and may contain any byte (including LF).
pub fn validate_frame_wire(bytes: &[u8]) -> Result<(), &'static str> {
    let mut cur = bytes;
    let mut version = 0u8;
    for (index, header) in FRAME_HEADERS.iter().enumerate() {
        if cur.len() >= header.len() && &cur[..header.len()] == *header {
            cur = &cur[header.len()..];
            version = index as u8 + 1;
            break;
        }
    }
    if version == 0 {
        return Err("bad magic/version header");
    }
    // receiver: 'r' SP tag SP len LF + payload LF (the 'r ' prefix marks
    // the receiver slot inside the value header)
    let (tag, payload) = take_prefixed_value(&mut cur, b"r ", version)?;
    check_tag_value(tag, payload, version)?;
    // positionals: 'p' SP count LF then count values
    let count = take_count(&mut cur)?;
    for _ in 0..count {
        let (tag, payload) = take_value(&mut cur, version)?;
        check_tag_value(tag, payload, version)?;
    }
    // kwargs: 'k' SP count LF then count (namelen LF name, value)
    let count = take_count_kw(&mut cur)?;
    for _ in 0..count {
        let name = take_name(&mut cur)?;
        if name.is_empty() {
            return Err("empty kwarg name");
        }
        let (tag, payload) = take_value(&mut cur, version)?;
        let _ = name;
        check_tag_value(tag, payload, version)?;
    }
    if !cur.is_empty() {
        return Err("trailing bytes after the frame");
    }
    Ok(())
}

/// Read one ASCII header line (up to LF); return it.
fn take_line<'a>(cur: &mut &'a [u8]) -> Result<&'a [u8], &'static str> {
    let n = cur
        .iter()
        .position(|&b| b == b'\n')
        .ok_or("unterminated header line")?;
    let (l, tail) = cur.split_at(n);
    if l.is_empty() {
        return Err("empty header line");
    }
    *cur = &tail[1..];
    Ok(l)
}

/// tag SP len LF + exactly len payload bytes (`version` selects the tag set).
fn take_value<'a>(cur: &mut &'a [u8], version: u8) -> Result<(u8, &'a [u8]), &'static str> {
    let header = take_line(cur)?;
    let tag = *header.first().ok_or("missing tag")?;
    if !frame_tag_ok(tag, version) {
        return Err("unknown tag");
    }
    let tail = &header[1..];
    let tail = tail
        .strip_prefix(b" ")
        .ok_or("tag not followed by a length")?;
    let (len, tail) = split_decimal(tail).ok_or("bad length")?;
    if !tail.is_empty() {
        return Err("length not the header end");
    }
    if len > FRAME_MAX_TEXT as u64 {
        return Err("payload over the frame text cap");
    }
    let len = len as usize;
    if cur.len() < len {
        return Err("payload truncated");
    }
    let (payload, tail) = cur.split_at(len);
    let tail = tail
        .strip_prefix(
            b"
",
        )
        .ok_or("payload not LF-terminated")?;
    *cur = tail;
    Ok((tag, payload))
}

/// A value header with a leading marker (`r ` for the receiver slot).
fn take_prefixed_value<'a>(
    cur: &mut &'a [u8],
    prefix: &[u8],
    version: u8,
) -> Result<(u8, &'a [u8]), &'static str> {
    let header = take_line(cur)?;
    let rest = header
        .strip_prefix(prefix)
        .ok_or("expected the receiver value header")?;
    let tag = *rest.first().ok_or("missing tag")?;
    if !frame_tag_ok(tag, version) {
        return Err("unknown tag");
    }
    let tail = &rest[1..];
    let tail = tail
        .strip_prefix(b" ")
        .ok_or("tag not followed by a length")?;
    let (len, tail) = split_decimal(tail).ok_or("bad length")?;
    if !tail.is_empty() {
        return Err("length not the header end");
    }
    if len > FRAME_MAX_TEXT as u64 {
        return Err("payload over the frame text cap");
    }
    let len = len as usize;
    if cur.len() < len {
        return Err("payload truncated");
    }
    let (payload, tail) = cur.split_at(len);
    let tail = tail
        .strip_prefix(b"\n")
        .ok_or("payload not LF-terminated")?;
    *cur = tail;
    Ok((tag, payload))
}

fn take_count(cur: &mut &[u8]) -> Result<usize, &'static str> {
    let header = take_line(cur)?;
    let (h, tail) = header.split_first().ok_or("empty count line")?;
    if *h != b'p' {
        return Err("expected the positional count line");
    }
    let tail = tail.strip_prefix(b" ").ok_or("count not delimited")?;
    let (n, tail) = split_decimal(tail).ok_or("bad count")?;
    if !tail.is_empty() || n > FRAME_MAX_POSITIONALS as u64 {
        return Err("count over the frame cap");
    }
    Ok(n as usize)
}

fn take_count_kw(cur: &mut &[u8]) -> Result<usize, &'static str> {
    let header = take_line(cur)?;
    let (h, tail) = header.split_first().ok_or("empty count line")?;
    if *h != b'k' {
        return Err("expected the kwarg count line");
    }
    let tail = tail.strip_prefix(b" ").ok_or("count not delimited")?;
    let (n, tail) = split_decimal(tail).ok_or("bad count")?;
    if !tail.is_empty() || n > FRAME_MAX_KWARGS as u64 {
        return Err("count over the frame cap");
    }
    Ok(n as usize)
}

/// namelen LF + exactly namelen name bytes.
fn take_name<'a>(cur: &mut &'a [u8]) -> Result<&'a [u8], &'static str> {
    let header = take_line(cur)?;
    let (len, tail) = split_decimal(header).ok_or("bad name length")?;
    if !tail.is_empty() {
        return Err("name length not the header end");
    }
    if len < 1 || len > FRAME_MAX_NAME as u64 {
        return Err("kwarg name length out of range");
    }
    let len = len as usize;
    if cur.len() < len {
        return Err("kwarg name truncated");
    }
    let (name, tail) = cur.split_at(len);
    *cur = tail;
    Ok(name)
}

/// Per-tag payload validation (guest bytes never trusted).
///
/// T-05 NF2 (scoped re-review): this validator is intentionally looser
/// for `t` payloads and kwarg names than the generated shim decoder
/// (which additionally requires UTF-8) — consistency holds because the
/// dispatch order runs the WHOLE-frame `foreign.utf8` gate before
/// `validate_frame_wire` (see dispatch_view_scalars); any future
/// dispatch path that skips the view gate must fold the UTF-8 check
/// into this function to keep the two implementations of the frozen
/// spec aligned.
fn check_tag_value(tag: u8, payload: &[u8], version: u8) -> Result<(), &'static str> {
    match tag {
        b'n' if payload.is_empty() => Ok(()),
        b'n' => Err("tag n must carry no payload"),
        b'i' => std::str::from_utf8(payload)
            .ok()
            .and_then(|t| t.parse::<i32>().ok())
            .map(|_| ())
            .ok_or("tag i payload is not an i32"),
        b'o' => std::str::from_utf8(payload)
            .ok()
            .and_then(|t| t.parse::<u64>().ok())
            .map(|_| ())
            .ok_or("tag o payload is not a u64"),
        b'b' if payload == b"0" || payload == b"1" => Ok(()),
        b'b' => Err("tag b payload must be 0 or 1"),
        b't' => Ok(()), // any bytes, capped by take_value
        // PLAN-1129: typed floats exist from version 2 on (`/2`, and the
        // receiver-less `/3` that shares its vocabulary).
        b'd' if version >= 2 => check_float_words(payload).map(|_| ()),
        // An f32 is its 32-bit pattern alone: the upper 32 bits of the
        // 64-bit pattern must be zero, so one f32 has exactly one encoding
        // (review R-05). A payload that sets them is a named rejection,
        // never silently truncated.
        b'f' if version >= 2 => check_float_words(payload).and_then(|bits| {
            if bits >> 32 == 0 {
                Ok(())
            } else {
                Err("typed float f payload exceeds 32 bits")
            }
        }),
        _ => Err("unknown tag"),
    }
}

/// The typed float payload `<w2> <w1> <w0>`: three unsigned decimals, the
/// 64-bit pattern split 21 / 21 / 22 bits from the top. Every word is 1..=7
/// digits, below its bound, and in its shortest form (`0` alone, or a first
/// digit other than `0`), so one value has exactly one encoding: `01` and
/// `1` are not two spellings of the same word (PLAN-1129 review R-10 — the
/// same acceptance and the same reasons as the shim decoder's
/// `__f0_float_bits`; both are run over `frame_wire_samples.rs`). Returns the
/// pattern.
fn check_float_words(payload: &[u8]) -> Result<u64, &'static str> {
    const BOUNDS: [u64; 3] = [1 << 21, 1 << 21, 1 << 22];
    let mut words = payload.split(|&b| b == b' ');
    let mut bits = 0u64;
    for (shift, bound) in [(43u32, BOUNDS[0]), (22, BOUNDS[1]), (0, BOUNDS[2])] {
        let word = words
            .next()
            .ok_or("typed float payload is not `<w2> <w1> <w0>`")?;
        if !word.iter().all(|b| b.is_ascii_digit()) {
            return Err("typed float word is not a decimal");
        }
        if word.is_empty() || word.len() > 7 {
            return Err("typed float word is out of range");
        }
        if word[0] == b'0' && word.len() > 1 {
            return Err("typed float word has a leading zero");
        }
        let value = word
            .iter()
            .fold(0u64, |value, b| value * 10 + u64::from(b - b'0'));
        if value >= bound {
            return Err("typed float word is out of range");
        }
        bits |= value << shift;
    }
    if words.next().is_some() {
        return Err("typed float payload is not `<w2> <w1> <w0>`");
    }
    Ok(bits)
}

fn split_decimal(l: &[u8]) -> Option<(u64, &[u8])> {
    let mut n: u64 = 0;
    let mut i = 0;
    if l.first() == Some(&b'-') {
        i = 1;
    }
    let digits_start = i;
    while i < l.len() && l[i].is_ascii_digit() {
        n = n.checked_mul(10)?.checked_add((l[i] - b'0') as u64)?;
        if n > (i64::MAX as u64) {
            return None;
        }
        i += 1;
    }
    if i == digits_start {
        return None;
    }
    Some((n, &l[i..]))
}

/// Named pre-dispatch rejection (stable codes, fail-closed).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForeignReject {
    pub code: &'static str,
    pub message: String,
}

fn reject(code: &'static str, message: impl Into<String>) -> ForeignExecError {
    ForeignExecError::Reject(ForeignReject {
        code,
        message: message.into(),
    })
}

/// One dispatch's outcome for the guest.
#[derive(Debug, Clone, PartialEq)]
pub enum ForeignDispatch {
    PureI32(i32),
    PureBool(bool),
    /// Fallible frame: `(status, out)`; `status == 0` carries the value.
    Fallible(i32, i32),
    PureWide(ForeignScalarValue),
    FallibleWide(i32, ForeignScalarValue),
    /// PLAN-1305 (`FFI-1C`): owned UTF-8 text or raw binary byte sequence.
    PureOwnedStr(Vec<u8>),
    PureOwnedBytes(Vec<u8>),
    FallibleOwnedStr(i32, Vec<u8>),
    FallibleOwnedBytes(i32, Vec<u8>),
    /// PLAN-1306 (`FFI-2A`): by-value `#[repr(C)]` struct return.
    PureRecVal(CVal),
    FallibleRecVal(i32, CVal),
    /// PLAN-1307 (`FFI-2B`): opaque handle & Result<(), int> return.
    PureTypedHandle(i64),
    FallibleTypedHandle(i32, i64),
    FallibleVoid(i32),
}

/// Execution-boundary failure: either a named pre-dispatch rejection or
/// an independent HOST failure (provider panic) — the latter is never a
/// language-level value and never unwinds into the guest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ForeignExecError {
    Reject(ForeignReject),
    Panic(String),
    Cancelled,
    Wall,
}

/// The executor's stub table. One table == one provider session binding:
/// `bump_generation` (session teardown / provider rebind) instantly
/// invalidates every entry minted under the old generation.
#[derive(Debug)]
pub struct ForeignStubTable {
    entries: Vec<ForeignStub>,
    current_generation: u64,
    run_bytes: usize,
    callee_count: u64,
    rejected_count: u64,
    /// The provider's exported panic flag (`f0_panic_flag()`), observed
    /// after every call. `null` = the in-process test tables (no flag;
    /// the belt catch_unwind below is the only channel there).
    panic_flag: *mut u32,
    /// PLAN-1064 T-FRAME: host-checked writable output borrow frames.
    out_buffers: std::collections::BTreeMap<i32, OutBufferFrame>,
    out_expected_owner: String,
    out_expected_origin: String,
    python_error_observers: Option<Box<[SourceDecl; 2]>>,
    completion_ports: std::sync::Arc<CompletionPorts>,
    views: std::sync::Arc<ForeignViewTable>,
    subscriptions: std::sync::Arc<EventSubTable>,
    event_host_id: u64,
    event_host_ctx: i64,
    owned_handles: std::collections::BTreeMap<i32, OwnedHandle>,
    symbol_addrs: std::collections::BTreeMap<(String, String), usize>,
    code_lease: Option<std::sync::Arc<dyn std::fmt::Debug + Send + Sync>>,
    completion_worker_busy: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// PLAN-1309 (`FFI-3A`): unique session identity in `callback_bridge`.
    session_id: u64,
    /// PLAN-1480: checked bounded wait-scope context for async FFI cancellation
    /// and monotonic deadline propagation (never exposes Auto List<int> pointers).
    async_scopes: std::sync::Arc<AsyncScopeTable>,
}

#[derive(Debug)]
struct OwnedHandle {
    provider: String,
    generation: u64,
    class: usize,
    raw: i64,
    close: OwnedHandleFn,
}

impl Drop for ForeignStubTable {
    fn drop(&mut self) {
        unregister_av_event_host(self.event_host_id);
        self.subscriptions
            .close_all(&self.views, &self.completion_ports);
        self.completion_ports
            .bind_session_generation(self.current_generation.saturating_add(1));
        self.async_scopes.close_all();
        crate::callback_bridge::drop_session(self.session_id);
        self.release_owned_handles();
        self.views.teardown();
    }
}

impl ForeignStubTable {
    pub fn new(current_generation: u64) -> Self {
        let views = std::sync::Arc::new(ForeignViewTable::new(current_generation));
        let completion_ports =
            std::sync::Arc::new(CompletionPorts::with_observation(current_generation, false));
        completion_ports.attach_views(std::sync::Arc::clone(&views));
        let subscriptions = std::sync::Arc::new(EventSubTable::new(current_generation));
        let (event_host_id, event_host_ctx) = register_av_event_host(
            std::sync::Arc::downgrade(&completion_ports),
            std::sync::Arc::downgrade(&views),
            std::sync::Arc::downgrade(&subscriptions),
        );
        let session_id = crate::callback_bridge::allocate_session_id(current_generation);
        Self {
            entries: Vec::new(),
            current_generation,
            run_bytes: 0,
            callee_count: 0,
            rejected_count: 0,
            panic_flag: std::ptr::null_mut(),
            out_buffers: std::collections::BTreeMap::new(),
            out_expected_owner: "av".into(),
            out_expected_origin: "guest".into(),
            python_error_observers: None,
            completion_ports,
            views,
            subscriptions,
            event_host_id,
            event_host_ctx,
            owned_handles: std::collections::BTreeMap::new(),
            symbol_addrs: std::collections::BTreeMap::new(),
            code_lease: None,
            completion_worker_busy: Default::default(),
            session_id,
            async_scopes: std::sync::Arc::new(AsyncScopeTable::new()),
        }
    }

    /// PLAN-1480: shared checked wait-scope context handle for in-flight
    /// independent cancellation and service-layer outcome classification.
    pub fn async_scopes(&self) -> std::sync::Arc<AsyncScopeTable> {
        std::sync::Arc::clone(&self.async_scopes)
    }

    pub fn views(&self) -> std::sync::Arc<ForeignViewTable> {
        std::sync::Arc::clone(&self.views)
    }

    pub fn subscriptions(&self) -> std::sync::Arc<EventSubTable> {
        std::sync::Arc::clone(&self.subscriptions)
    }

    pub fn event_host_ctx(&self) -> i64 {
        self.event_host_ctx
    }

    pub fn set_out_context(&mut self, owner: impl Into<String>, origin: impl Into<String>) {
        self.out_expected_owner = owner.into();
        self.out_expected_origin = origin.into();
    }

    pub fn register_out_buffer(&mut self, id: i32, frame: OutBufferFrame) {
        self.out_buffers.insert(id, frame);
    }

    pub fn out_buffer(&self, id: i32) -> Option<&OutBufferFrame> {
        self.out_buffers.get(&id)
    }

    pub fn out_buffer_mut(&mut self, id: i32) -> Option<&mut OutBufferFrame> {
        self.out_buffers.get_mut(&id)
    }

    /// FFI-2B: register an auxiliary native symbol (e.g., an opaque handle's
    /// `drop_symbol` exported by a provider) for dynamic RAII dispatch.
    pub fn register_symbol(
        &mut self,
        provider: impl Into<String>,
        symbol: impl Into<String>,
        addr: usize,
    ) {
        self.symbol_addrs
            .insert((provider.into(), symbol.into()), addr);
    }

    pub fn symbol_addr(&self, provider: &str, symbol: &str) -> Option<usize> {
        self.symbol_addrs
            .get(&(provider.to_string(), symbol.to_string()))
            .copied()
    }

    pub fn close_out_buffer(&mut self, id: i32) -> Result<(), ForeignExecError> {
        let Some(frame) = self.out_buffers.get_mut(&id) else {
            return Err(reject(
                "foreign.out-missing",
                format!("unknown out buffer `{id}`"),
            ));
        };
        if frame.is_pinned() {
            return Err(reject(
                "foreign.out-pinned",
                format!("cannot release out buffer `{id}` while native borrow is active"),
            ));
        }
        frame.closed = true;
        Ok(())
    }

    pub fn callable_of(&self, declaration: &SourceDecl) -> Option<ForeignCallable> {
        self.lookup(declaration)
            .ok()
            .map(|i| self.entries[i].callable)
    }

    /// Attach the error observers of this admitted Python binding. Ordinary
    /// AV sessions request this explicitly; generic foreign status failures
    /// and the frozen aggregates producer retain their original classification.
    pub fn bind_python_error_observers(
        &mut self,
        admitted: &ace_foreign_contract::manual::AdmittedForeign,
    ) -> Result<(), ForeignReject> {
        use ace_foreign_contract::py_ops::{PY_CONTRACT_LOGICAL, PY_CONTRACT_PROVIDER};
        let find = |name: &str| {
            admitted
                .source_declarations_ref()
                .iter()
                .find(|decl| {
                    decl.name == name
                        && decl
                            .logical
                            .rsplit_once('/')
                            .map(|(namespace, _)| namespace)
                            == Some(PY_CONTRACT_LOGICAL)
                        && decl.provider == PY_CONTRACT_PROVIDER
                })
                .ok_or_else(|| ForeignReject {
                    code: "foreign.py-error-observer",
                    message: format!("admitted Python binding lacks {name}"),
                })
        };
        let stage = find("py_error_stage")?;
        let word = find("py_str_word")?;
        self.lookup(stage)?;
        self.lookup(word)?;
        self.python_error_observers = Some(Box::new([stage.clone(), word.clone()]));
        Ok(())
    }

    pub(crate) fn python_exception(
        &mut self,
        failed: &SourceDecl,
        cancel: &crate::av::CancelFlag,
    ) -> Result<Option<(u8, String)>, ForeignExecError> {
        let Some(observers) = self.python_error_observers.as_ref() else {
            return Ok(None);
        };
        if failed.provider != observers[0].provider
            || failed
                .logical
                .rsplit_once('/')
                .map(|(namespace, _)| namespace)
                != Some(ace_foreign_contract::py_ops::PY_CONTRACT_LOGICAL)
            || failed.header_digest != observers[0].header_digest
            || failed.physical_table_digest != observers[0].physical_table_digest
            || failed.content_version != observers[0].content_version
            || failed.review_id != observers[0].review_id
        {
            return Ok(None);
        }
        let [stage, word] = observers.as_ref().clone();
        const EMPTY: &[u8] = b"p967.frame/1\nr n 0\n\np 0\nk 0\n";
        let check_cancel = || {
            if cancel.load(std::sync::atomic::Ordering::Acquire) {
                Err(reject(
                    "foreign.cancelled",
                    "cancelled during Python error observation",
                ))
            } else {
                Ok(())
            }
        };
        check_cancel()?;
        // PLAN-1094: the staged error lane is codepoint-wise (UTF-32-LE
        // words) — one word per char, then UTF-8 re-encoding.
        let length = match self.dispatch_view(&stage, EMPTY)? {
            ForeignDispatch::PureI32(value @ 0..=262) => value as usize,
            _ => {
                return Err(reject(
                    "foreign.py-error-observer",
                    "invalid staged error length",
                ))
            }
        };
        let mut bytes = Vec::with_capacity(length * 4);
        for index in 0..length {
            let position = index.to_string();
            let frame = format!(
                "p967.frame/1\nr n 0\n\np 1\ni {}\n{position}\nk 0\n",
                position.len()
            );
            check_cancel()?;
            match self.dispatch_view(&word, frame.as_bytes())? {
                ForeignDispatch::PureI32(value) => {
                    let cp = u32::from_le_bytes(value.to_le_bytes()) as u32;
                    let Some(c) = char::from_u32(cp) else {
                        return Err(reject(
                            "foreign.py-error-observer",
                            "invalid error text codepoint",
                        ));
                    };
                    let mut buf = [0u8; 4];
                    bytes.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
                }
                _ => {
                    return Err(reject(
                        "foreign.py-error-observer",
                        "invalid error text word",
                    ))
                }
            }
        }
        let stage = std::str::from_utf8(&bytes)
            .map_err(|_| reject("foreign.py-error-observer", "invalid error text"))?;
        let (class, message) = stage
            .strip_prefix('[')
            .and_then(|value| value.split_once("] "))
            .and_then(|(class, message)| Some((class.parse::<u8>().ok()?, message)))
            .ok_or_else(|| reject("foreign.py-error-observer", "invalid staged error shape"))?;
        // The provider reserves 20 and above for transport/domain failures.
        Ok((1..=10)
            .contains(&class)
            .then(|| (class, format!("PyException {message}"))))
    }

    /// Bind the provider's exported panic flag (the loader resolves it).
    pub fn set_panic_flag(&mut self, flag: *mut u32) {
        self.panic_flag = flag;
    }

    pub fn insert(&mut self, stub: ForeignStub) -> Result<(), &'static str> {
        if self
            .entries
            .iter()
            .any(|e| e.provider == stub.provider && e.symbol == stub.symbol)
        {
            return Err("foreign.duplicate: provider symbol already bound");
        }
        self.entries.push(stub);
        Ok(())
    }

    /// Session teardown / provider rebind: stale entries stop admitting.
    pub fn bump_generation(&mut self) {
        self.current_generation += 1;
        crate::callback_bridge::set_session_generation(self.session_id, self.current_generation);
        self.completion_ports
            .bind_session_generation(self.current_generation);
        self.subscriptions.advance_generation(
            self.current_generation,
            &self.views,
            &self.completion_ports,
        );
        self.views.advance_generation(self.current_generation);
        self.release_owned_handles();
    }

    pub fn advance_generation(&mut self) -> u64 {
        self.bump_generation();
        self.current_generation
    }

    /// Rebind admitted stubs onto the current table generation after `advance_generation`.
    pub fn rebind_generation(&mut self, generation: u64) {
        for e in &mut self.entries {
            e.generation = generation;
        }
    }

    pub fn session_id(&self) -> u64 {
        self.session_id
    }

    pub fn has_active_callbacks(&self) -> bool {
        crate::callback_bridge::session_has_active_callbacks(self.session_id)
    }

    pub fn last_callback_lease(&self) -> Option<u64> {
        crate::callback_bridge::last_lease_token(self.session_id)
    }

    pub fn revoke_callback_lease(&self, token: u64) -> bool {
        crate::callback_bridge::revoke_lease_for_session(self.session_id, token)
    }

    pub fn revoke_all_callback_leases(&self) {
        crate::callback_bridge::revoke_session_leases(self.session_id);
    }

    pub fn callback_accounting(&self) -> crate::callback_bridge::CallbackLeaseAccounting {
        crate::callback_bridge::session_accounting(self.session_id)
    }

    pub fn has_pinned_code_image(&self) -> bool {
        self.code_lease.is_some()
    }

    pub fn callback_rejected_calls(&self) -> u64 {
        crate::callback_bridge::rejected_calls(self.session_id)
    }

    pub fn callback_last_rejection(&self) -> Option<(String, String)> {
        crate::callback_bridge::last_rejection(self.session_id)
    }

    /// Keep the original native code image alive as long as its stubs or
    /// resource destructors can still be used.
    pub fn pin_code_image(&mut self, lease: std::sync::Arc<dyn std::fmt::Debug + Send + Sync>) {
        assert!(self.entries.is_empty() && self.owned_handles.is_empty());
        self.code_lease = Some(lease);
    }

    fn release_owned_handles(&mut self) {
        for (_, handle) in std::mem::take(&mut self.owned_handles) {
            unsafe { (handle.close)(handle.raw) };
            let _ = self.take_panic_flag();
        }
    }

    pub fn generation(&self) -> u64 {
        self.current_generation
    }

    pub fn callee_count(&self) -> u64 {
        self.callee_count
    }

    pub fn rejected_count(&self) -> u64 {
        self.rejected_count
    }

    pub fn run_bytes(&self) -> usize {
        self.run_bytes
    }

    /// Per-run byte ledger reset (each execution is one budget run).
    pub fn reset_run_bytes(&mut self) {
        self.run_bytes = 0;
    }

    /// Read-only view of the bound entries (identity inspection; tests
    /// and tooling use this — admission itself never mutates).
    pub fn entries(&self) -> &[ForeignStub] {
        &self.entries
    }

    /// Replace the whole entry set (rebuild after inspection).
    pub fn set_entries(&mut self, entries: Vec<ForeignStub>) {
        self.entries = entries;
    }

    fn lookup(&self, declaration: &SourceDecl) -> Result<usize, ForeignReject> {
        let symbol = declaration.function.symbol.as_str();
        let provider = declaration.provider.as_str();
        let mut by_symbol = None;
        for (i, e) in self.entries.iter().enumerate() {
            if e.symbol != symbol {
                continue;
            }
            by_symbol = Some(i);
            // Exact declaration identity: provider + symbol + the
            // interface content version the declaration was checked
            // against. A same-symbol different-identity entry is a
            // signature mismatch, not a hit.
            if e.provider == provider
                && e.content_version == declaration.content_version
                && (matches!(
                    (e.callable, declaration.resource().map(|r| &r.form)),
                    (
                        ForeignCallable::PureI32(_),
                        Some(ace_foreign_contract::ResourceForm::Pure {
                            ret: ace_foreign_contract::ResOut::I32
                        })
                    ) | (
                        ForeignCallable::PureBool(_),
                        Some(ace_foreign_contract::ResourceForm::Pure {
                            ret: ace_foreign_contract::ResOut::Bool
                        })
                    ) | (
                        ForeignCallable::FallibleOutI32(_),
                        Some(ace_foreign_contract::ResourceForm::Fallible {
                            out: Some(ace_foreign_contract::ResOut::I32),
                            ..
                        })
                    ) | (
                        ForeignCallable::ViewI32I32ToI32(_),
                        Some(ace_foreign_contract::ResourceForm::Pure {
                            ret: ace_foreign_contract::ResOut::I32
                        })
                    ) | (
                        // PLAN-1114: the one-scalar i32 lane (same pure
                        // i32 resource form as its two-scalar twin).
                        ForeignCallable::ViewI32ToI32(_),
                        Some(ace_foreign_contract::ResourceForm::Pure {
                            ret: ace_foreign_contract::ResOut::I32
                        })
                    ) | (
                        ForeignCallable::ViewI32ToBool(_),
                        Some(ace_foreign_contract::ResourceForm::Pure {
                            ret: ace_foreign_contract::ResOut::Bool
                        })
                    ) | (
                        ForeignCallable::ViewI32FallibleI32(_),
                        Some(ace_foreign_contract::ResourceForm::Fallible {
                            out: Some(ace_foreign_contract::ResOut::I32),
                            ..
                        })
                    ) | (
                        ForeignCallable::ViewOutBytesToI32(_),
                        Some(ace_foreign_contract::ResourceForm::Pure {
                            ret: ace_foreign_contract::ResOut::I32
                        })
                    ) | (
                        ForeignCallable::OutBytesToI32(_),
                        Some(ace_foreign_contract::ResourceForm::Pure {
                            ret: ace_foreign_contract::ResOut::I32
                        })
                    )
                ) || matches!(e.callable, ForeignCallable::Owned(op)
                    if declaration.resource().is_some_and(|sig| op.matches(sig, provider)))
                    || matches!(e.callable, ForeignCallable::Callback(_)
                    if declaration.logical.starts_with("rust/")
                        && declaration.resource().is_some_and(|sig| {
                            use ace_foreign_contract::{ResKind, ResOut, ResourceForm};
                            sig.noescape
                                && sig.params == [ResKind::Callback { ctx: true }, ResKind::I32, ResKind::I32]
                                && sig.form == (ResourceForm::Pure { ret: ResOut::I32 })
                        }))
                    || matches!(e.callable, ForeignCallable::Completion { .. }
                    if declaration.logical.starts_with("rust/")
                        && declaration.resource().is_some_and(|sig| {
                            use ace_foreign_contract::{ResKind, ResOut, ResourceForm};
                            sig.noescape
                                && sig.params == [ResKind::I32]
                                && sig.form == (ResourceForm::Pure { ret: ResOut::I32 })
                        }))
                    || matches!(e.callable, ForeignCallable::Event { .. }
                    if declaration.logical.starts_with("rust/")
                        && declaration.resource().is_some_and(|sig| {
                            use ace_foreign_contract::{ResKind, ResOut, ResourceForm};
                            // (i32...) -> i32, at most four scalars; the
                            // ctx/port lanes are the host's, never source-visible.
                            sig.noescape
                                && (1..=4).contains(&sig.params.len())
                                && sig.params.iter().all(|k| *k == ResKind::I32)
                                && sig.form == (ResourceForm::Pure { ret: ResOut::I32 })
                        }))
                    || matches!(e.callable, ForeignCallable::Dynamic(d)
                    if declaration.resource().is_some_and(|sig| {
                        is_dynamic_admissible(sig) && d.sig_hash == resource_sig_hash(sig)
                    })))
            {
                return Ok(i);
            }
        }
        Err(match by_symbol {
            Some(_) => ForeignReject {
                code: "foreign.signature",
                message: format!(
                    "symbol `{symbol}` is bound with a different identity than the declaration"
                ),
            },
            None => ForeignReject {
                code: "foreign.unknown-symbol",
                message: format!("no stub bound for symbol `{symbol}` (provider `{provider}`)"),
            },
        })
    }

    /// Per-run module authorization (mirrors `host::authorize`): every
    /// `ForeignCall` declaration in the module must be exactly admissible
    /// at the CURRENT stub generation. A loaded structural credential
    /// never preserves grants.
    pub fn authorize_module(
        &self,
        module: &crate::mir::MirModule,
    ) -> Result<(), crate::host::AdmissionError> {
        for f in &module.funcs {
            for b in &f.blocks {
                for i in &b.instrs {
                    if let crate::mir::MirInstr::ForeignCall { declaration, .. } = i {
                        if !self.admits_declaration(declaration) {
                            return Err(crate::host::AdmissionError {
                                code: "host.unauthorized",
                                message: format!(
                                    "foreign.unauthorized: declaration `{}` of provider `{}` is not admitted at generation {}",
                                    declaration.function.symbol,
                                    declaration.provider,
                                    self.generation()
                                ),
                            });
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// Structural admission for a whole module (verify time): every
    /// foreign declaration must be exactly admissible at the CURRENT
    /// generation — a stale entry (the session moved on via rebind or
    /// teardown) never admits. Mirrors `AdmittedForeign::admits_declaration`
    /// plus the generation freshness of `requalify`.
    pub fn admits_declaration(&self, declaration: &SourceDecl) -> bool {
        match self.lookup(declaration) {
            Ok(idx) => self.entries[idx].generation == self.current_generation,
            Err(_) => false,
        }
    }

    /// Per-call dispatch. Ordering is the contract: identity →
    /// generation → UTF-8 → byte budgets → reentry, all BEFORE the
    /// callee; only then the C ABI call (panic-caught), and only a real
    /// call moves `callee_count`.
    pub fn dispatch_view(
        &mut self,
        declaration: &SourceDecl,
        bytes: &[u8],
    ) -> Result<ForeignDispatch, ForeignExecError> {
        self.dispatch_view_scalars(declaration, bytes, &[])
    }

    /// PLAN-967 T-11: dispatch with the scalar lanes (the i32 lanes after
    /// the view, materialized by the AV arm from the guest slots).
    pub fn dispatch_view_scalars(
        &mut self,
        declaration: &SourceDecl,
        bytes: &[u8],
        scalars: &[i32],
    ) -> Result<ForeignDispatch, ForeignExecError> {
        let idx = self.lookup(declaration).map_err(|r| {
            self.rejected_count += 1;
            ForeignExecError::Reject(r)
        })?;
        if self.entries[idx].generation != self.current_generation {
            self.rejected_count += 1;
            return Err(reject(
                "foreign.generation",
                format!(
                    "stub generation {} is not the current generation {} (session moved on)",
                    self.entries[idx].generation, self.current_generation
                ),
            ));
        }
        if std::str::from_utf8(bytes).is_err() {
            self.rejected_count += 1;
            return Err(reject(
                "foreign.utf8",
                "view bytes are not valid UTF-8 (the ViewText contract)",
            ));
        }
        // T-05 F1 (IF-CALL): frame-typed declarations carry a p967.frame/1
        // tag frame on the wire — validate BEFORE any dispatch (a bad
        // frame is a named rejection; the callee never runs).
        if self.entries[idx].frame {
            if let Err(reason) = validate_frame_wire(bytes) {
                self.rejected_count += 1;
                // PLAN-1129: name the wire version the frame actually
                // carries, read from the header table the validator admits
                // (a `/2` frame must not be reported as `/1`; a header that
                // matches no admitted version is reported as unknown).
                let wire = FRAME_HEADERS
                    .iter()
                    .position(|header| bytes.starts_with(header))
                    .and_then(|index| std::str::from_utf8(FRAME_HEADERS[index]).ok())
                    .map_or("p967.frame/?", |header| header.trim_end());
                return Err(reject(
                    "foreign.frame",
                    format!("{wire} rejected: {reason}"),
                ));
            }
        }
        if bytes.len() > MAX_CALL_BYTES {
            self.rejected_count += 1;
            return Err(reject(
                "foreign.call-bytes",
                format!(
                    "input view is {} bytes; the per-call budget is {MAX_CALL_BYTES}",
                    bytes.len()
                ),
            ));
        }
        let total = self
            .run_bytes
            .checked_add(bytes.len())
            .unwrap_or(usize::MAX);
        if total > MAX_RUN_BYTES {
            self.rejected_count += 1;
            return Err(reject(
                "foreign.run-bytes",
                format!(
                    "charged run bytes would reach {total}; the per-run budget is {MAX_RUN_BYTES}"
                ),
            ));
        }
        let callable = self.entries[idx].callable;
        if matches!(
            callable,
            ForeignCallable::Owned(_)
                | ForeignCallable::Callback(_)
                | ForeignCallable::Completion { .. }
                | ForeignCallable::Event { .. }
                | ForeignCallable::Dynamic(_)
        ) {
            self.rejected_count += 1;
            return Err(reject(
                "foreign.lane",
                "owned/dynamic resources require their checked dispatch path",
            ));
        }
        let data = bytes.as_ptr();
        let byte_len = bytes.len() as u64;
        // Reentry guard: the same discipline as the console host scope.
        let _scope = crate::host::ProviderScope::enter().ok_or_else(|| {
            self.rejected_count += 1;
            reject(
                "foreign.reentry",
                "synchronous provider reentry is forbidden",
            )
        })?;
        let result =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || match callable {
                ForeignCallable::PureI32(f) => {
                    ForeignDispatch::PureI32(unsafe { f(data, byte_len) })
                }
                ForeignCallable::PureBool(f) => {
                    ForeignDispatch::PureBool(unsafe { f(data, byte_len) } != 0)
                }
                ForeignCallable::FallibleOutI32(f) => {
                    let mut out: i32 = 0;
                    let status = unsafe { f(data, byte_len, &mut out) };
                    ForeignDispatch::Fallible(status, out)
                }
                // PLAN-967 T-11: mixed view+scalar frames — the scalar
                // values ride the declaration's i32 lanes after the view.
                ForeignCallable::ViewI32I32ToI32(f) => {
                    ForeignDispatch::PureI32(unsafe { f(data, byte_len, scalars[0], scalars[1]) })
                }
                // PLAN-1114: the one-scalar i32 lane of the same family.
                ForeignCallable::ViewI32ToI32(f) => {
                    ForeignDispatch::PureI32(unsafe { f(data, byte_len, scalars[0]) })
                }
                ForeignCallable::ViewI32ToBool(f) => {
                    ForeignDispatch::PureBool(unsafe { f(data, byte_len, scalars[0]) != 0 })
                }
                ForeignCallable::ViewI32FallibleI32(f) => {
                    let mut out: i32 = 0;
                    let status = unsafe { f(data, byte_len, scalars[0], &mut out) };
                    ForeignDispatch::Fallible(status, out)
                }
                ForeignCallable::ViewOutBytesToI32(_)
                | ForeignCallable::OutBytesToI32(_)
                | ForeignCallable::Owned(_)
                | ForeignCallable::Callback(_)
                | ForeignCallable::Completion { .. }
                | ForeignCallable::Event { .. }
                | ForeignCallable::Dynamic(_) => {
                    panic!("out-buffer/dynamic callable must dispatch via its dedicated path")
                }
            }))
            .map_err(|payload| {
                self.rejected_count += 1;
                let message = payload
                    .downcast_ref::<&str>()
                    .map(|s| s.to_string())
                    .or_else(|| payload.downcast_ref::<String>().cloned())
                    .unwrap_or_else(|| "provider panicked".into());
                ForeignExecError::Panic(message)
            });
        // The callee ran either way (in-unit catch): count the call and
        // charge the ledger BEFORE the panic check — a panicked call is
        // a HOST failure, not an uncounted rejection.
        self.run_bytes = total;
        self.callee_count += 1;
        let result = result?;
        // The frozen panic channel: observe (and clear) the provider's
        // exported flag; a raised flag invalidates the call's values.
        if self.take_panic_flag() {
            self.rejected_count += 1;
            return Err(ForeignExecError::Panic(
                "provider panic raised the exported flag (in-unit catch)".into(),
            ));
        }
        Ok(result)
    }

    pub fn dispatch_callback(
        &mut self,
        declaration: &SourceDecl,
        ctx: i32,
        item: i32,
        mut callback: impl FnMut(i32, i32) -> Option<i32>,
    ) -> Result<ForeignDispatch, ForeignExecError> {
        let index = self.lookup(declaration).map_err(|failure| {
            self.rejected_count += 1;
            ForeignExecError::Reject(failure)
        })?;
        let stub = &self.entries[index];
        if stub.generation != self.current_generation {
            self.rejected_count += 1;
            return Err(reject(
                "foreign.generation",
                "callback provider binding is stale",
            ));
        }
        let ForeignCallable::Callback(call) = stub.callable else {
            return Err(reject("foreign.lane", "expected a Rust callback callable"));
        };
        let _provider = crate::host::ProviderScope::enter().ok_or_else(|| {
            reject(
                "foreign.reentry",
                "synchronous provider reentry is forbidden",
            )
        })?;
        let _callback = CallbackScope::enter(&mut callback)
            .ok_or_else(|| reject("foreign.reentry", "callback scope is already active"))?;
        let result = unsafe { call(callback_trampoline, i64::from(ctx), item) };
        self.callee_count += 1;
        if self.take_panic_flag() {
            self.rejected_count += 1;
            return Err(ForeignExecError::Panic(
                "Rust callback provider panicked".into(),
            ));
        }
        Ok(ForeignDispatch::PureI32(result))
    }

    /// The session's completion registry (shared with the provider side).
    pub fn completion_ports(&self) -> std::sync::Arc<CompletionPorts> {
        self.completion_ports.clone()
    }

    /// PLAN-1007 C01: start an event job. Registers an EVENT port on the
    /// session's registry, gives its id to the provider, and returns
    /// `(port, status)` — 0 = accepted, negative = named refusal. The
    /// provider completes the port from its own thread; nothing here
    /// waits.
    pub(crate) fn start_event(
        &mut self,
        declaration: &SourceDecl,
        args: &[i32],
    ) -> Result<(u64, i32), ForeignExecError> {
        let index = self.lookup(declaration).map_err(|failure| {
            self.rejected_count += 1;
            ForeignExecError::Reject(failure)
        })?;
        let (generation, callable) = (self.entries[index].generation, self.entries[index].callable);
        if generation != self.current_generation {
            self.rejected_count += 1;
            return Err(reject(
                "foreign.generation",
                "event provider binding is stale",
            ));
        }
        let ForeignCallable::Event { start } = callable else {
            self.rejected_count += 1;
            return Err(reject("foreign.lane", "expected an event callable"));
        };
        let _provider = crate::host::ProviderScope::enter()
            .ok_or_else(|| reject("foreign.reentry", "event provider reentry is forbidden"))?;
        let port = self
            .completion_ports
            .register_event(&declaration.function.symbol);
        let mut scalars = [0i32; 4];
        for (slot, arg) in scalars.iter_mut().zip(args) {
            *slot = *arg;
        }
        let host_ctx = self.event_host_ctx;
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe {
            start(host_ctx, port, scalars.as_ptr(), args.len() as u8)
        }));
        // The provider ran either way: count the call before any failure.
        self.callee_count += 1;
        let status = outcome.map_err(|_| {
            self.completion_ports.cancel(port);
            ForeignExecError::Panic("event provider panicked while starting a job".into())
        })?;
        if self.take_panic_flag() {
            self.rejected_count += 1;
            self.completion_ports.cancel(port);
            return Err(ForeignExecError::Panic("event provider panicked".into()));
        }
        if status != 0 {
            // A refusal (negative) or a failed start (positive — the
            // generated shim reports a panic as 1) settles the port here:
            // nothing will complete it.
            self.completion_ports.cancel(port);
        }
        Ok((port, status))
    }

    pub(crate) fn dispatch_completion(
        &mut self,
        declaration: &SourceDecl,
        input: i32,
        cancel: &crate::av::CancelFlag,
        started: crate::clock::MonotonicInstant,
        wall: std::time::Duration,
    ) -> Result<ForeignDispatch, ForeignExecError> {
        use std::sync::{atomic::Ordering, mpsc};
        use std::time::Duration;

        let index = self.lookup(declaration).map_err(|failure| {
            self.rejected_count += 1;
            ForeignExecError::Reject(failure)
        })?;
        let stub = &self.entries[index];
        if stub.generation != self.current_generation {
            self.rejected_count += 1;
            return Err(reject(
                "foreign.generation",
                "completion provider binding is stale",
            ));
        }
        let ForeignCallable::Completion { call, asynchronous } = stub.callable else {
            return Err(reject(
                "foreign.lane",
                "expected a Rust completion callable",
            ));
        };
        let check_stop = || {
            if crate::av::CancelCheck::poll(cancel) {
                Err(ForeignExecError::Cancelled)
            } else if started.elapsed() >= wall {
                Err(ForeignExecError::Wall)
            } else {
                Ok(())
            }
        };
        check_stop()?;
        let _provider = crate::host::ProviderScope::enter().ok_or_else(|| {
            reject(
                "foreign.reentry",
                "completion provider reentry is forbidden",
            )
        })?;
        let ports = &self.completion_ports;
        let call_rust = move || {
            let mut value = 0;
            let status = unsafe { call(input, &mut value) };
            (status, value)
        };
        let (port, (status, value)) = if asynchronous {
            let lease = self.code_lease.clone().ok_or_else(|| {
                reject(
                    "foreign.completion",
                    "background work requires a pinned provider image",
                )
            })?;
            let busy = self.completion_worker_busy.clone();
            if busy.swap(true, Ordering::AcqRel) {
                return Err(reject(
                    "foreign.completion-busy",
                    "previous background provider call has not returned",
                ));
            }
            let port = ports.register(&stub.symbol);
            let worker_ports = ports.clone();
            let (result_tx, result_rx) = mpsc::sync_channel(0);
            let worker = std::thread::Builder::new()
                .name("av-foreign-completion".into())
                .spawn(move || {
                    let _lease = lease;
                    let _provider =
                        crate::host::ProviderScope::enter().expect("fresh worker thread");
                    let result = call_rust();
                    busy.store(false, Ordering::Release);
                    // A zero-capacity channel gives the guest exactly one
                    // consumer. If it has left, the producer owns the late
                    // arrival and still holds the native image.
                    if let Err(mpsc::SendError((status, value))) = result_tx.send(result) {
                        worker_ports.cancel(port);
                        worker_ports.complete(port, completion_value(status, value));
                        worker_ports.retire(port);
                    }
                })
                .map_err(|error| {
                    self.completion_worker_busy.store(false, Ordering::Release);
                    ports.cancel(port);
                    ports.retire(port);
                    reject("foreign.completion-worker", error.to_string())
                })?;
            self.callee_count += 1;
            let result = loop {
                if let Err(error) = check_stop() {
                    ports.cancel(port);
                    return Err(error);
                }
                if !ports.is_pending(port) {
                    return Err(ForeignExecError::Cancelled);
                }
                let timeout = wall
                    .saturating_sub(started.elapsed())
                    .min(Duration::from_millis(2));
                match result_rx.recv_timeout(timeout) {
                    Ok(result) => break result,
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    Err(mpsc::RecvTimeoutError::Disconnected) => {
                        ports.cancel(port);
                        ports.retire(port);
                        return Err(reject(
                            "foreign.completion-worker",
                            "provider worker ended without a completion",
                        ));
                    }
                }
            };
            if worker.join().is_err() {
                ports.cancel(port);
                ports.retire(port);
                return Err(reject(
                    "foreign.completion-worker",
                    "provider worker failed after returning a completion",
                ));
            }
            (port, result)
        } else {
            let port = ports.register(&stub.symbol);
            self.callee_count += 1;
            (port, call_rust())
        };
        if let Err(error) = check_stop() {
            ports.cancel(port);
            ports.complete(port, completion_value(status, value));
            ports.retire(port);
            return Err(error);
        }
        if status != 0 {
            if ports.cancel(port) {
                ports.retire(port);
                self.rejected_count += 1;
                return Err(ForeignExecError::Panic(
                    "Rust completion provider panicked".into(),
                ));
            }
            ports.complete(port, completion_value(status, value));
            ports.retire(port);
            return Err(ForeignExecError::Cancelled);
        }
        match ports.complete(port, completion_value(status, value)) {
            CompletionDisposition::Publish => Ok(ForeignDispatch::PureI32(value)),
            _ => {
                ports.retire(port);
                Err(ForeignExecError::Cancelled)
            }
        }
    }

    fn take_panic_flag(&self) -> bool {
        !self.panic_flag.is_null()
            && unsafe {
                std::sync::atomic::AtomicU32::from_ptr(self.panic_flag)
                    .swap(0, std::sync::atomic::Ordering::SeqCst)
                    != 0
            }
    }

    pub fn dispatch_owned(
        &mut self,
        declaration: &SourceDecl,
        input: OwnedArgument<'_>,
    ) -> Result<ForeignDispatch, ForeignExecError> {
        let idx = self.lookup(declaration).map_err(|failure| {
            self.rejected_count += 1;
            ForeignExecError::Reject(failure)
        })?;
        let stub = &self.entries[idx];
        if stub.generation != self.current_generation {
            self.rejected_count += 1;
            return Err(reject(
                "foreign.generation",
                "owned provider binding is stale",
            ));
        }
        let ForeignCallable::Owned(operation) = stub.callable else {
            return Err(reject(
                "foreign.lane",
                "expected an owned resource callable",
            ));
        };
        let _scope = crate::host::ProviderScope::enter().ok_or_else(|| {
            self.rejected_count += 1;
            reject(
                "foreign.reentry",
                "synchronous provider reentry is forbidden",
            )
        })?;
        let value = match operation {
            OwnedCall::Open {
                start,
                close,
                class,
            } => {
                let id = next_owned_id()
                    .ok_or_else(|| reject("foreign.handle-space", "owned handle IDs exhausted"))?;
                let raw = match (start, input) {
                    (OwnedOpen::Text(call), OwnedArgument::Text(bytes)) => {
                        if std::str::from_utf8(bytes).is_err() {
                            self.rejected_count += 1;
                            return Err(reject("foreign.utf8", "owned opener takes valid UTF-8"));
                        }
                        if bytes.len() > MAX_CALL_BYTES
                            || self.run_bytes.saturating_add(bytes.len()) > MAX_RUN_BYTES
                        {
                            self.rejected_count += 1;
                            return Err(reject(
                                "foreign.call-bytes",
                                "owned opener exceeds the view budget",
                            ));
                        }
                        self.run_bytes += bytes.len();
                        unsafe { call(bytes.as_ptr(), bytes.len() as u64) }
                    }
                    (OwnedOpen::I32(call), OwnedArgument::I32(seed)) => unsafe { call(seed) },
                    (OwnedOpen::Unit(call), OwnedArgument::Unit) => unsafe { call() },
                    _ => {
                        return Err(reject(
                            "foreign.lane",
                            "owned opener argument shape mismatch",
                        ))
                    }
                };
                self.callee_count += 1;
                if self.take_panic_flag() {
                    self.rejected_count += 1;
                    if raw != 0 {
                        unsafe { close(raw) };
                        let _ = self.take_panic_flag();
                    }
                    return Err(ForeignExecError::Panic("owned opener panicked".into()));
                }
                if raw == 0 {
                    return Err(reject(
                        "foreign.handle-null",
                        "owned opener returned no resource",
                    ));
                }
                self.owned_handles.insert(
                    id,
                    OwnedHandle {
                        provider: stub.provider.clone(),
                        generation: stub.generation,
                        class,
                        raw,
                        close,
                    },
                );
                id
            }
            OwnedCall::Borrow { call, class } | OwnedCall::Close { call, class } => {
                let OwnedArgument::I32(id) = input else {
                    return Err(reject(
                        "foreign.lane",
                        "owned resource needs an opaque handle",
                    ));
                };
                let Some(handle) = self.owned_handles.get(&id).filter(|entry| {
                    entry.provider == stub.provider
                        && entry.generation == stub.generation
                        && entry.class == class
                }) else {
                    self.rejected_count += 1;
                    return Err(reject(
                        "foreign.handle",
                        "handle is closed or belongs to another resource binding",
                    ));
                };
                let raw = handle.raw;
                if matches!(operation, OwnedCall::Close { .. }) {
                    self.owned_handles.remove(&id);
                }
                let result = unsafe { call(raw) };
                self.callee_count += 1;
                if self.take_panic_flag() {
                    self.rejected_count += 1;
                    return Err(ForeignExecError::Panic(
                        "owned resource operation panicked".into(),
                    ));
                }
                result
            }
        };
        Ok(ForeignDispatch::PureI32(value))
    }

    /// PLAN-1064 T-FRAME: checked dispatch for `ResKind::OutBytes` (`ViewText + OutBytes -> i32`
    /// or `OutBytes -> i32`). Validates owner/origin/generation/rights/bounds/pin before calling,
    /// shields backing storage with leading + trailing guard bytes on a temporary shadow buffer,
    /// holds an RAII pin across the native call (never unpinned until native returns or unwinds),
    /// and commits ONLY `0 <= n <= cap` written bytes after guard integrity passes.
    pub fn dispatch_view_out_bytes(
        &mut self,
        declaration: &SourceDecl,
        path_bytes: &[u8],
        buf_id: i32,
        cancel: &crate::av::CancelFlag,
    ) -> Result<ForeignDispatch, ForeignExecError> {
        const GUARD_LEN: usize = 16;
        const GUARD_PRE: u8 = 0xA5;
        const GUARD_POST: u8 = 0x5A;

        if cancel.load(std::sync::atomic::Ordering::SeqCst) {
            self.rejected_count += 1;
            return Err(reject(
                "foreign.cancelled",
                "cancelled before foreign out-borrow dispatch",
            ));
        }
        let idx = self.lookup(declaration).map_err(|r| {
            self.rejected_count += 1;
            ForeignExecError::Reject(r)
        })?;
        if self.entries[idx].generation != self.current_generation {
            self.rejected_count += 1;
            return Err(reject(
                "foreign.generation",
                format!(
                    "stub generation {} is not the current generation {} (session moved on)",
                    self.entries[idx].generation, self.current_generation
                ),
            ));
        }
        let callable = self.entries[idx].callable;
        if matches!(callable, ForeignCallable::ViewOutBytesToI32(_))
            && std::str::from_utf8(path_bytes).is_err()
        {
            self.rejected_count += 1;
            return Err(reject(
                "foreign.utf8",
                "view bytes are not valid UTF-8 (the ViewText contract)",
            ));
        }
        let (offset, cap, pin_flag) = {
            let Some(frame) = self.out_buffers.get(&buf_id) else {
                self.rejected_count += 1;
                return Err(reject(
                    "foreign.out-missing",
                    format!("unknown writable out buffer `{buf_id}`"),
                ));
            };
            if frame.closed {
                self.rejected_count += 1;
                return Err(reject(
                    "foreign.out-closed",
                    format!("out buffer `{buf_id}` is already closed"),
                ));
            }
            if frame.is_pinned() {
                self.rejected_count += 1;
                return Err(reject(
                    "foreign.out-aliased",
                    format!("out buffer `{buf_id}` is already pinned by an active mutable borrow"),
                ));
            }
            if frame.rights != OutBufferRights::ReadWrite {
                self.rejected_count += 1;
                return Err(reject(
                    "foreign.out-readonly",
                    format!("out buffer `{buf_id}` lacks write permission"),
                ));
            }
            if frame.owner != self.out_expected_owner {
                self.rejected_count += 1;
                return Err(reject(
                    "foreign.out-owner",
                    format!(
                        "out buffer `{buf_id}` owner `{}` does not match `{}`",
                        frame.owner, self.out_expected_owner
                    ),
                ));
            }
            if frame.origin != self.out_expected_origin {
                self.rejected_count += 1;
                return Err(reject(
                    "foreign.out-origin",
                    format!(
                        "out buffer `{buf_id}` origin `{}` does not match `{}`",
                        frame.origin, self.out_expected_origin
                    ),
                ));
            }
            if frame.generation != self.current_generation {
                self.rejected_count += 1;
                return Err(reject(
                    "foreign.out-generation",
                    format!(
                        "out buffer `{buf_id}` generation {} != current {}",
                        frame.generation, self.current_generation
                    ),
                ));
            }
            let Some(end) = frame.offset.checked_add(frame.capacity) else {
                self.rejected_count += 1;
                return Err(reject(
                    "foreign.out-bounds",
                    "out buffer offset + capacity overflow",
                ));
            };
            if end > frame.backing.len() {
                self.rejected_count += 1;
                return Err(reject(
                    "foreign.out-bounds",
                    format!(
                        "out buffer slice {}..{} exceeds backing length {}",
                        frame.offset,
                        end,
                        frame.backing.len()
                    ),
                ));
            }
            (frame.offset, frame.capacity, frame.pin_flag.clone())
        };

        let call_bytes = path_bytes.len().saturating_add(cap);
        if call_bytes > MAX_CALL_BYTES {
            self.rejected_count += 1;
            return Err(reject(
                "foreign.call-bytes",
                format!("out call {call_bytes} bytes exceeds per-call budget {MAX_CALL_BYTES}"),
            ));
        }
        let total = self.run_bytes.checked_add(call_bytes).unwrap_or(usize::MAX);
        if total > MAX_RUN_BYTES {
            self.rejected_count += 1;
            return Err(reject(
                "foreign.run-bytes",
                format!("charged run bytes would reach {total}; budget {MAX_RUN_BYTES}"),
            ));
        }

        let _scope = crate::host::ProviderScope::enter().ok_or_else(|| {
            self.rejected_count += 1;
            reject(
                "foreign.reentry",
                "synchronous provider reentry is forbidden",
            )
        })?;

        struct PinGuard(std::sync::Arc<std::sync::atomic::AtomicBool>);
        impl Drop for PinGuard {
            fn drop(&mut self) {
                self.0.store(false, std::sync::atomic::Ordering::SeqCst);
            }
        }
        pin_flag.store(true, std::sync::atomic::Ordering::SeqCst);
        let _pin_guard = PinGuard(pin_flag);

        let mut shadow = vec![0u8; GUARD_LEN + cap + GUARD_LEN];
        for b in &mut shadow[..GUARD_LEN] {
            *b = GUARD_PRE;
        }
        for b in &mut shadow[GUARD_LEN + cap..] {
            *b = GUARD_POST;
        }
        let dst_ptr = unsafe { shadow.as_mut_ptr().add(GUARD_LEN) };
        let path_ptr = path_bytes.as_ptr();
        let path_len = path_bytes.len() as u64;
        let cap_u64 = cap as u64;

        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match callable {
            ForeignCallable::ViewOutBytesToI32(f) => unsafe {
                f(path_ptr, path_len, dst_ptr, cap_u64)
            },
            ForeignCallable::OutBytesToI32(f) => unsafe { f(dst_ptr, cap_u64) },
            _ => unreachable!("validated callable variant"),
        }))
        .map_err(|payload| {
            self.rejected_count += 1;
            let message = payload
                .downcast_ref::<&str>()
                .map(|s| s.to_string())
                .or_else(|| payload.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "provider panicked".into());
            ForeignExecError::Panic(message)
        });

        self.run_bytes = total;
        self.callee_count += 1;
        let written = result?;

        if !self.panic_flag.is_null() {
            let flag = unsafe {
                std::sync::atomic::AtomicU32::from_ptr(self.panic_flag)
                    .swap(0, std::sync::atomic::Ordering::SeqCst)
            };
            if flag != 0 {
                self.rejected_count += 1;
                return Err(ForeignExecError::Panic(
                    "provider panic raised the exported flag (in-unit catch)".into(),
                ));
            }
        }
        if shadow[..GUARD_LEN].iter().any(|&b| b != GUARD_PRE)
            || shadow[GUARD_LEN + cap..].iter().any(|&b| b != GUARD_POST)
        {
            self.rejected_count += 1;
            return Err(reject(
                "foreign.out-guard",
                "native callee corrupted guard bytes adjacent to out buffer",
            ));
        }
        if written < 0 {
            if let Some(frame) = self.out_buffers.get_mut(&buf_id) {
                frame.last_published = 0;
            }
            return Ok(ForeignDispatch::PureI32(written));
        }
        let written_usize = written as usize;
        if written_usize > cap {
            self.rejected_count += 1;
            return Err(reject(
                "foreign.out-overflow",
                format!("native returned written count {written_usize} > capacity {cap}"),
            ));
        }
        if let Some(frame) = self.out_buffers.get_mut(&buf_id) {
            if written_usize > 0 {
                frame.backing[offset..offset + written_usize]
                    .copy_from_slice(&shadow[GUARD_LEN..GUARD_LEN + written_usize]);
            }
            frame.last_published = written_usize;
        }
        Ok(ForeignDispatch::PureI32(written))
    }

    /// PLAN-1303 (`FFI-1A`): Universal multi-argument foreign call dispatch.
    pub fn dispatch_dynamic(
        &mut self,
        declaration: &SourceDecl,
        args: &[DynamicArg<'_>],
        cancel: &crate::av::CancelFlag,
    ) -> Result<ForeignDispatch, ForeignExecError> {
        let (dispatch, mut_updates) = self.dispatch_dynamic_with_muts(declaration, args, cancel)?;
        let _ = mut_updates;
        Ok(dispatch)
    }

    /// PLAN-1306 (`FFI-2A`): Universal multi-argument foreign call dispatch
    /// also returning decoded write-back values for `Mut`/`Out` `RecPtr` and
    /// `TypedSlice` lanes.
    pub fn dispatch_dynamic_with_muts(
        &mut self,
        declaration: &SourceDecl,
        args: &[DynamicArg<'_>],
        cancel: &crate::av::CancelFlag,
    ) -> Result<(ForeignDispatch, Vec<(usize, CVal)>), ForeignExecError> {
        self.dispatch_dynamic_with_muts_bounded(
            declaration,
            args,
            cancel,
            crate::clock::MonotonicInstant::now(),
            std::time::Duration::from_secs(30),
        )
    }

    pub fn dispatch_dynamic_with_muts_bounded(
        &mut self,
        declaration: &SourceDecl,
        args: &[DynamicArg<'_>],
        cancel: &crate::av::CancelFlag,
        started: crate::clock::MonotonicInstant,
        wall: std::time::Duration,
    ) -> Result<(ForeignDispatch, Vec<(usize, CVal)>), ForeignExecError> {
        use ace_foreign_contract::resource::{
            win64_is_register_sized, ResKind, ResOut, ResourceForm, ViewRole,
        };
        const GUARD_LEN: usize = 16;
        const GUARD_PRE: u8 = 0xA5;
        const GUARD_POST: u8 = 0x5A;

        let idx = self.lookup(declaration).map_err(|r| {
            self.rejected_count += 1;
            ForeignExecError::Reject(r)
        })?;
        if self.entries[idx].generation != self.current_generation {
            self.rejected_count += 1;
            return Err(reject(
                "foreign.generation",
                format!(
                    "stub generation {} is not the current generation {} (session moved on)",
                    self.entries[idx].generation, self.current_generation
                ),
            ));
        }
        let ForeignCallable::Dynamic(dyn_callable) = self.entries[idx].callable else {
            self.rejected_count += 1;
            return Err(reject(
                "foreign.lane",
                "dispatch_dynamic requires a Dynamic callable",
            ));
        };
        let Some(sig) = declaration.resource() else {
            self.rejected_count += 1;
            return Err(reject(
                "foreign.signature",
                "dynamic dispatch requires a ResourceSig",
            ));
        };
        if args.len() != sig.params.len() {
            self.rejected_count += 1;
            return Err(reject(
                "foreign.arity",
                format!(
                    "expected {} arguments for `{}`, got {}",
                    sig.params.len(),
                    declaration.function.symbol,
                    args.len()
                ),
            ));
        }

        let mut call_bytes: usize = 0;
        let mut out_bytes_info: Option<(i32, usize, usize, std::sync::Arc<std::sync::atomic::AtomicBool>)> = None;

        for (i, (param_kind, arg_val)) in sig.params.iter().zip(args.iter()).enumerate() {
            match (param_kind, arg_val) {
                (ResKind::I32, DynamicArg::I32(_)) | (ResKind::Bool, DynamicArg::Bool(_)) => {}
                (ResKind::U32, DynamicArg::U32(_))
                | (ResKind::I64, DynamicArg::I64(_))
                | (ResKind::U64, DynamicArg::U64(_))
                | (ResKind::F32, DynamicArg::F32(_))
                | (ResKind::F64, DynamicArg::F64(_))
                    if sig.wide_scalars => {}
                (ResKind::Char, DynamicArg::Char(raw)) if sig.wide_scalars => {
                    if char::from_u32(*raw).is_none() {
                        self.rejected_count += 1;
                        return Err(reject(
                            "foreign.char",
                            format!("char argument 0x{raw:X} is not a valid Unicode scalar"),
                        ));
                    }
                }
                (ResKind::ViewText, DynamicArg::ViewText(bytes)) => {
                    if std::str::from_utf8(bytes).is_err() {
                        self.rejected_count += 1;
                        return Err(reject(
                            "foreign.utf8",
                            "view bytes are not valid UTF-8 (the ViewText contract)",
                        ));
                    }
                    if self.entries[idx].frame {
                        if let Err(reason) = validate_frame_wire(bytes) {
                            self.rejected_count += 1;
                            let wire = FRAME_HEADERS
                                .iter()
                                .position(|header| bytes.starts_with(header))
                                .and_then(|k| std::str::from_utf8(FRAME_HEADERS[k]).ok())
                                .map_or("p967.frame/?", |header| header.trim_end());
                            return Err(reject("foreign.frame", format!("{wire} rejected: {reason}")));
                        }
                    }
                    call_bytes = call_bytes.saturating_add(bytes.len());
                }
                (ResKind::ViewBytes, DynamicArg::ViewBytes(bytes)) if sig.owned_bytes => {
                    call_bytes = call_bytes.saturating_add(bytes.len());
                }
                (ResKind::OutBytes, DynamicArg::OutBytes(buf_id)) => {
                    if cancel.load(std::sync::atomic::Ordering::SeqCst) {
                        self.rejected_count += 1;
                        return Err(reject(
                            "foreign.cancelled",
                            "cancelled before foreign out-borrow dispatch",
                        ));
                    }
                    let Some(frame) = self.out_buffers.get(buf_id) else {
                        self.rejected_count += 1;
                        return Err(reject(
                            "foreign.out-missing",
                            format!("unknown writable out buffer `{buf_id}`"),
                        ));
                    };
                    if frame.closed {
                        self.rejected_count += 1;
                        return Err(reject(
                            "foreign.out-closed",
                            format!("out buffer `{buf_id}` is already closed"),
                        ));
                    }
                    if frame.is_pinned() {
                        self.rejected_count += 1;
                        return Err(reject(
                            "foreign.out-aliased",
                            format!("out buffer `{buf_id}` is already pinned by an active mutable borrow"),
                        ));
                    }
                    if frame.rights != OutBufferRights::ReadWrite {
                        self.rejected_count += 1;
                        return Err(reject(
                            "foreign.out-readonly",
                            format!("out buffer `{buf_id}` lacks write permission"),
                        ));
                    }
                    if frame.owner != self.out_expected_owner {
                        self.rejected_count += 1;
                        return Err(reject(
                            "foreign.out-owner",
                            format!(
                                "out buffer `{buf_id}` owner `{}` does not match `{}`",
                                frame.owner, self.out_expected_owner
                            ),
                        ));
                    }
                    if frame.origin != self.out_expected_origin {
                        self.rejected_count += 1;
                        return Err(reject(
                            "foreign.out-origin",
                            format!(
                                "out buffer `{buf_id}` origin `{}` does not match `{}`",
                                frame.origin, self.out_expected_origin
                            ),
                        ));
                    }
                    if frame.generation != self.current_generation {
                        self.rejected_count += 1;
                        return Err(reject(
                            "foreign.out-generation",
                            format!(
                                "out buffer `{buf_id}` generation {} != current {}",
                                frame.generation, self.current_generation
                            ),
                        ));
                    }
                    let Some(end) = frame.offset.checked_add(frame.capacity) else {
                        self.rejected_count += 1;
                        return Err(reject(
                            "foreign.out-bounds",
                            "out buffer offset + capacity overflow",
                        ));
                    };
                    if end > frame.backing.len() {
                        self.rejected_count += 1;
                        return Err(reject(
                            "foreign.out-bounds",
                            format!(
                                "out buffer slice {}..{} exceeds backing length {}",
                                frame.offset,
                                end,
                                frame.backing.len()
                            ),
                        ));
                    }
                    call_bytes = call_bytes.saturating_add(frame.capacity);
                    out_bytes_info = Some((*buf_id, frame.offset, frame.capacity, frame.pin_flag.clone()));
                }
                (ResKind::RecVal(def), DynamicArg::RecVal(_)) if sig.repr_c => {
                    if let Err(msg) = def.layout() {
                        self.rejected_count += 1;
                        return Err(reject("foreign.layout", msg));
                    }
                }
                (ResKind::RecPtr { def, role }, DynamicArg::RecPtr(opt_val)) if sig.repr_c => {
                    if *role != ViewRole::Out && opt_val.is_none() {
                        self.rejected_count += 1;
                        return Err(reject(
                            "foreign.lane",
                            format!("argument {i} requires a struct value for non-Out pointer"),
                        ));
                    }
                    if let Err(msg) = def.layout() {
                        self.rejected_count += 1;
                        return Err(reject("foreign.layout", msg));
                    }
                }
                (ResKind::CEnum(def), DynamicArg::CEnum(raw)) if sig.repr_c => {
                    if !def.is_valid_raw(*raw) {
                        self.rejected_count += 1;
                        return Err(reject(
                            "foreign.enum",
                            format!(
                                "argument {i} discriminant 0x{raw:X} is not valid for enum `{}`",
                                def.name
                            ),
                        ));
                    }
                }
                (ResKind::TypedHandle { .. }, DynamicArg::TypedHandle(raw)) if sig.typed_handles => {
                    if *raw == 0 {
                        self.rejected_count += 1;
                        return Err(reject(
                            "foreign.null-handle",
                            format!("argument {i} passed a null handle"),
                        ));
                    }
                }
                (
                    ResKind::GeneralCallback(cb),
                    DynamicArg::GeneralCallback { fn_ptr, userdata },
                ) if sig.general_callbacks => {
                    if *fn_ptr == 0 || userdata.is_some() != cb.userdata_pos.is_some() {
                        self.rejected_count += 1;
                        return Err(reject(
                            "foreign.callback",
                            format!("argument {i} passed an invalid general callback bridge"),
                        ));
                    }
                }
                (
                    ResKind::TypedSlice { elem, .. },
                    DynamicArg::TypedSlice {
                        bytes,
                        len,
                        elem_size,
                    },
                ) if sig.typed_slices => {
                    let (sz, _) = elem.elem_layout().map_err(|m| {
                        self.rejected_count += 1;
                        reject("foreign.layout", m)
                    })?;
                    let sz = sz as usize;
                    let expected_bytes = elem.checked_byte_len(*len, MAX_CALL_BYTES).map_err(|m| {
                        self.rejected_count += 1;
                        if m.contains("exceeds budget") {
                            reject("foreign.call-bytes", m)
                        } else {
                            reject("foreign.slice-layout", m)
                        }
                    })?;
                    if *elem_size != sz || bytes.len() != expected_bytes {
                        self.rejected_count += 1;
                        return Err(reject(
                            "foreign.slice-layout",
                            format!(
                                "typed slice bytes={} len={} elem_size={} expected elem_size={}",
                                bytes.len(),
                                len,
                                elem_size,
                                sz
                            ),
                        ));
                    }
                    call_bytes = call_bytes.saturating_add(bytes.len());
                }
                (ResKind::RawPtr { .. }, DynamicArg::RawPtr(_)) if sig.typed_slices => {}
                _ => {
                    self.rejected_count += 1;
                    return Err(reject(
                        "foreign.lane",
                        format!("argument {i} does not match declared parameter kind"),
                    ));
                }
            }
        }

        if call_bytes > MAX_CALL_BYTES {
            self.rejected_count += 1;
            return Err(reject(
                "foreign.call-bytes",
                format!("input view is {call_bytes} bytes; the per-call budget is {MAX_CALL_BYTES}"),
            ));
        }
        let total = self.run_bytes.checked_add(call_bytes).unwrap_or(usize::MAX);
        if total > MAX_RUN_BYTES {
            self.rejected_count += 1;
            return Err(reject(
                "foreign.run-bytes",
                format!("charged run bytes would reach {total}; the per-run budget is {MAX_RUN_BYTES}"),
            ));
        }

        let _scope = crate::host::ProviderScope::enter().ok_or_else(|| {
            self.rejected_count += 1;
            reject(
                "foreign.reentry",
                "synchronous provider reentry is forbidden",
            )
        })?;

        struct DynPinGuard(Option<std::sync::Arc<std::sync::atomic::AtomicBool>>);
        impl Drop for DynPinGuard {
            fn drop(&mut self) {
                if let Some(flag) = &self.0 {
                    flag.store(false, std::sync::atomic::Ordering::SeqCst);
                }
            }
        }

        let mut shadow: Vec<u8> = Vec::new();
        let _pin_guard = if let Some((_, _, cap, ref flag)) = out_bytes_info {
            flag.store(true, std::sync::atomic::Ordering::SeqCst);
            shadow.resize(GUARD_LEN + cap + GUARD_LEN, 0);
            shadow[..GUARD_LEN].fill(GUARD_PRE);
            shadow[GUARD_LEN + cap..].fill(GUARD_POST);
            DynPinGuard(Some(flag.clone()))
        } else {
            DynPinGuard(None)
        };

        let linux_call = linux_abi()
            .map(|abi| ace_foreign_contract::aggregate::LinuxCall::plan(abi, sig))
            .transpose()
            .map_err(|m| reject("foreign.abi", m))?
            .flatten();
        // Linux also uses the aligned output buffer for multi-register
        // returns. Only an indirect result passes its address to the callee.
        let sret_def = if sig.async_completion {
            None
        } else {
            match &sig.form {
                ResourceForm::Pure {
                    ret: ResOut::RecVal(def),
                } if sig.repr_c => {
                    let layout = def.layout().map_err(|m| {
                        self.rejected_count += 1;
                        reject("foreign.layout", m)
                    })?;
                    if linux_call.is_some() || !win64_is_register_sized(layout.size) {
                        Some((def.clone(), layout))
                    } else {
                        None
                    }
                }
                _ => None,
            }
        };
        let mut sret_buf: Option<AlignedBuf> = if let Some((_, ref layout)) = sret_def {
            let buf =
                AlignedBuf::new(layout.size as usize, layout.align as usize).map_err(|m| {
                    self.rejected_count += 1;
                    reject("foreign.layout", m)
                })?;
            Some(buf)
        } else {
            None
        };

        let mut out_i32: i32 = 0;
        let mut out_u64: u64 = 0;
        let mut out_rec_buf: Option<(ace_foreign_contract::resource::CStructDef, AlignedBuf)> =
            None;
        let mut rec_bufs: Vec<AlignedBuf> = Vec::new();
        let mut cstr_keepalive: Vec<std::ffi::CString> = Vec::new();
        let mut mut_targets: Vec<(usize, ace_foreign_contract::resource::CStructDef, usize)> =
            Vec::new();
        let mut mut_slice_targets: Vec<(
            usize,
            ace_foreign_contract::resource::SliceElem,
            usize,
            usize,
            usize,
        )> = Vec::new();
        let mut words: [u64; 16] = [0; 16];
        let mut wlen: usize = 0;
        let mut fp_mask_0_3: u8 = 0;
        if let Some(sb) = sret_buf.as_mut().filter(|_| linux_call.is_none()) {
            words[0] = sb.as_mut_ptr() as usize as u64;
            wlen = 1;
        }
        for (param_idx, (param_kind, arg_val)) in sig.params.iter().zip(args.iter()).enumerate() {
            match (param_kind, arg_val) {
                (_, DynamicArg::I32(v)) => {
                    words[wlen] = (*v as u32) as u64;
                    wlen += 1;
                }
                (_, DynamicArg::U32(v)) | (_, DynamicArg::CEnum(v)) => {
                    words[wlen] = *v as u64;
                    wlen += 1;
                }
                (_, DynamicArg::I64(v)) => {
                    words[wlen] = *v as u64;
                    wlen += 1;
                }
                (_, DynamicArg::U64(v)) => {
                    words[wlen] = *v;
                    wlen += 1;
                }
                (_, DynamicArg::F32(v)) => {
                    if wlen < 4 {
                        fp_mask_0_3 |= 1u8 << wlen;
                    }
                    words[wlen] = v.to_bits() as u64;
                    wlen += 1;
                }
                (_, DynamicArg::F64(v)) => {
                    if wlen < 4 {
                        fp_mask_0_3 |= 1u8 << wlen;
                    }
                    words[wlen] = v.to_bits();
                    wlen += 1;
                }
                (_, DynamicArg::Bool(b)) => {
                    words[wlen] = *b as u64;
                    wlen += 1;
                }
                (_, DynamicArg::Char(raw)) => {
                    words[wlen] = *raw as u64;
                    wlen += 1;
                }
                (_, DynamicArg::ViewText(bytes)) | (_, DynamicArg::ViewBytes(bytes)) => {
                    words[wlen] = if bytes.is_empty() {
                        std::ptr::NonNull::<u8>::dangling().as_ptr() as usize as u64
                    } else {
                        bytes.as_ptr() as usize as u64
                    };
                    words[wlen + 1] = bytes.len() as u64;
                    wlen += 2;
                }
                (_, DynamicArg::OutBytes(_)) => {
                    let (_, _, cap, _) = out_bytes_info.as_ref().expect("out_bytes_info");
                    let dst_ptr = unsafe { shadow.as_mut_ptr().add(GUARD_LEN) };
                    words[wlen] = dst_ptr as usize as u64;
                    words[wlen + 1] = *cap as u64;
                    wlen += 2;
                }
                (ResKind::RecVal(def), DynamicArg::RecVal(cval)) => {
                    let layout = def.layout().map_err(|m| {
                        self.rejected_count += 1;
                        reject("foreign.layout", m)
                    })?;
                    let sz = layout.size as usize;
                    let mut buf =
                        AlignedBuf::new(sz, layout.align as usize).map_err(|m| {
                            self.rejected_count += 1;
                            reject("foreign.layout", m)
                        })?;
                    pack_c_struct_with_cstrs(def, cval, buf.as_mut_slice(), &mut cstr_keepalive)
                        .map_err(|r| {
                            self.rejected_count += 1;
                            ForeignExecError::Reject(r)
                        })?;
                    if linux_call.is_some() {
                        // Private index, resolved to bytes or a copy pointer
                        // only by the checked Linux frame builder.
                        words[wlen] = rec_bufs.len() as u64;
                        rec_bufs.push(buf);
                    } else if win64_is_register_sized(layout.size) {
                        let mut tmp = [0u8; 8];
                        tmp[..sz].copy_from_slice(&buf.as_slice()[..sz]);
                        words[wlen] = u64::from_le_bytes(tmp);
                    } else {
                        words[wlen] = buf.as_ptr() as usize as u64;
                        rec_bufs.push(buf);
                    }
                    wlen += 1;
                }
                (ResKind::RecPtr { def, role }, DynamicArg::RecPtr(opt_val)) => {
                    let layout = def.layout().map_err(|m| {
                        self.rejected_count += 1;
                        reject("foreign.layout", m)
                    })?;
                    let mut buf = AlignedBuf::new(layout.size as usize, layout.align as usize)
                        .map_err(|m| {
                            self.rejected_count += 1;
                            reject("foreign.layout", m)
                        })?;
                    if *role != ViewRole::Out {
                        let cval = opt_val.expect("validated above");
                        pack_c_struct_with_cstrs(
                            def,
                            cval,
                            buf.as_mut_slice(),
                            &mut cstr_keepalive,
                        )
                        .map_err(|r| {
                            self.rejected_count += 1;
                            ForeignExecError::Reject(r)
                        })?;
                    }
                    words[wlen] = buf.as_ptr() as usize as u64;
                    wlen += 1;
                    let buf_idx = rec_bufs.len();
                    rec_bufs.push(buf);
                    if matches!(role, ViewRole::Mut | ViewRole::Out) {
                        mut_targets.push((param_idx, def.clone(), buf_idx));
                    }
                }
                (_, DynamicArg::TypedHandle(raw)) => {
                    words[wlen] = *raw as u64;
                    wlen += 1;
                }
                (_, DynamicArg::GeneralCallback { fn_ptr, userdata }) => {
                    words[wlen] = *fn_ptr as u64;
                    wlen += 1;
                    if let Some(ud) = userdata {
                        words[wlen] = *ud;
                        wlen += 1;
                    }
                }
                (
                    ResKind::TypedSlice { elem, role },
                    DynamicArg::TypedSlice {
                        bytes,
                        len,
                        elem_size,
                    },
                ) => {
                    let layout = elem.elem_layout().map_err(|m| {
                        self.rejected_count += 1;
                        reject("foreign.layout", m)
                    })?;
                    let mut buf = AlignedBuf::new(bytes.len().max(1), layout.1 as usize).map_err(|m| {
                        self.rejected_count += 1;
                        reject("foreign.layout", m)
                    })?;
                    elem.validate_view(buf.as_ptr() as usize, *len, MAX_CALL_BYTES)
                        .map_err(|m| {
                            self.rejected_count += 1;
                            reject("foreign.slice-layout", m)
                        })?;
                    if *role != ViewRole::Out && !bytes.is_empty() {
                        buf.as_mut_slice()[..bytes.len()].copy_from_slice(bytes);
                    }
                    words[wlen] = buf.as_ptr() as usize as u64;
                    words[wlen + 1] = *len as u64;
                    wlen += 2;
                    let buf_idx = rec_bufs.len();
                    rec_bufs.push(buf);
                    if matches!(role, ViewRole::Mut | ViewRole::Out) {
                        mut_slice_targets.push((param_idx, elem.clone(), *len, *elem_size, buf_idx));
                    }
                }
                (_, DynamicArg::RawPtr(raw_addr)) => {
                    words[wlen] = *raw_addr;
                    wlen += 1;
                }
                _ => unreachable!("argument validated before packing"),
            }
        }
        let owned_ret_kind: Option<(bool, bool)> = match &sig.form {
            ResourceForm::Pure {
                ret: ResOut::OwnedStr,
            } => Some((false, true)),
            ResourceForm::Pure {
                ret: ResOut::OwnedBytes,
            } => Some((false, false)),
            ResourceForm::Fallible {
                ctx: None,
                out: Some(ResOut::OwnedStr),
            } => Some((true, true)),
            ResourceForm::Fallible {
                ctx: None,
                out: Some(ResOut::OwnedBytes),
            } => Some((true, false)),
            _ => None,
        };
        let mut out_owned = AceOwnedBuf {
            ptr: std::ptr::null_mut(),
            len: 0,
            cap: 0,
            drop_fn: None,
        };
        let (dispatch, ok_to_commit) = if sig.async_completion {
            if args.iter().any(|a| {
                matches!(
                    a,
                    DynamicArg::ViewText(_)
                        | DynamicArg::ViewBytes(_)
                        | DynamicArg::OutBytes(_)
                        | DynamicArg::RecPtr(_)
                        | DynamicArg::TypedSlice { .. }
                        | DynamicArg::GeneralCallback { .. }
                )
            }) {
                self.rejected_count += 1;
                return Err(ForeignExecError::Reject(reject_err(
                    "foreign.async-borrowed",
                    "async completion foreign call cannot take borrowed/stack-lifetime parameters",
                )));
            }
            if crate::av::CancelCheck::poll(cancel) {
                self.async_scopes.record_status(-18);
                return Err(ForeignExecError::Cancelled);
            }
            if let Err(err) = self.async_scopes.precheck() {
                return Err(err);
            }
            if started.elapsed() >= wall {
                self.async_scopes.record_status(-11);
                return Err(ForeignExecError::Wall);
            }
            let ports = self.completion_ports.clone();
            let (slot_id, port, waiter) = register_async_wait(&ports, &declaration.function.symbol)
                .map_err(|r| {
                    self.rejected_count += 1;
                    ForeignExecError::Reject(r)
                })?;
            let scope_dl = match self.async_scopes.bind_waiter(&ports, port, &waiter) {
                Ok(dl) => dl,
                Err(err) => {
                    reject_async_submit(slot_id, &ports, port, &waiter);
                    return Err(err);
                }
            };
            let wall_dl = started.checked_add(wall);
            let effective_dl = match (wall_dl, scope_dl) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (Some(a), None) => Some(a),
                (None, Some(b)) => Some(b),
                (None, None) => None,
            };
            words[wlen] = async_done_trampoline as *const () as usize as u64;
            words[wlen + 1] = slot_id;
            words[wlen + 2] =
                (&waiter.cancel_flag as *const std::sync::atomic::AtomicU8) as usize as u64;
            wlen += 3;

            let addr = dyn_callable.addr;
            let submit_res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || unsafe {
                #[cfg(all(
                    target_os = "linux",
                    target_env = "gnu",
                    any(target_arch = "x86_64", target_arch = "aarch64")
                ))]
                if let Some(bits) = linux_scalar::invoke(addr, sig, &words[..wlen], DynRetBank::Gp) {
                    return bits;
                }
                invoke_c_dynamic(addr, &words, wlen, fp_mask_0_3, DynRetBank::Gp)
            }))
            .map_err(|payload| {
                self.rejected_count += 1;
                let message = payload
                    .downcast_ref::<&str>()
                    .map(|s| s.to_string())
                    .or_else(|| payload.downcast_ref::<String>().cloned())
                    .unwrap_or_else(|| "provider panicked".into());
                ForeignExecError::Panic(message)
            });

            self.run_bytes = total;
            self.callee_count += 1;
            let submit_status = match submit_res {
                Ok(DynRetBits::Gp(v)) => v as i32,
                Ok(_) => unreachable!("async submit always requests a GP result"),
                Err(e) => {
                    // Host invocation failed before a successful ABI return.
                    self.async_scopes.unbind_waiter(port, -2147483642);
                    reject_async_submit(slot_id, &ports, port, &waiter);
                    return Err(e);
                }
            };
            if self.take_panic_flag() {
                self.async_scopes.unbind_waiter(port, -2147483642);
                if submit_status == 0 {
                    // Do not infer from a panic flag that the provider gave up
                    // its raw cancel pointer. An accepted worker owns the last
                    // access until its completion, just as for a timeout.
                    waiter
                        .cancel_flag
                        .store(1, std::sync::atomic::Ordering::SeqCst);
                    ports.cancel(port);
                } else {
                    reject_async_submit(slot_id, &ports, port, &waiter);
                }
                self.rejected_count += 1;
                return Err(ForeignExecError::Panic(
                    "provider panic raised the exported flag (in-unit catch)".into(),
                ));
            }
            let (done_status, done_val) = if submit_status != 0 {
                self.async_scopes.unbind_waiter(port, submit_status);
                reject_async_submit(slot_id, &ports, port, &waiter);
                (submit_status, 0i64)
            } else {
                let mut guard = waiter.result.lock().expect("async wait mutex");
                loop {
                    if let Some(pair) = *guard {
                        self.async_scopes.unbind_waiter(port, pair.0);
                        break pair;
                    }
                    if crate::av::CancelCheck::poll(cancel) {
                        waiter
                            .cancel_flag
                            .store(1, std::sync::atomic::Ordering::SeqCst);
                        ports.cancel(port);
                        self.async_scopes.unbind_waiter(port, -18);
                        return Err(ForeignExecError::Cancelled);
                    }
                    if let Some(reason) = self.async_scopes.active_cancel_reason() {
                        waiter
                            .cancel_flag
                            .store(1, std::sync::atomic::Ordering::SeqCst);
                        ports.cancel(port);
                        self.async_scopes.unbind_waiter(port, reason);
                        return Err(ForeignExecError::Cancelled);
                    }
                    let now = std::time::Instant::now();
                    if effective_dl.is_some_and(|dl| now >= dl) {
                        waiter
                            .cancel_flag
                            .store(1, std::sync::atomic::Ordering::SeqCst);
                        ports.cancel(port);
                        let err = self.async_scopes.classify_abort(port, true);
                        return Err(err);
                    }
                    if !ports.is_pending(port) {
                        waiter
                            .cancel_flag
                            .store(1, std::sync::atomic::Ordering::SeqCst);
                        let err = self.async_scopes.classify_abort(port, false);
                        return Err(err);
                    }
                    let step = effective_dl
                        .map(|dl| dl.saturating_duration_since(now))
                        .unwrap_or(std::time::Duration::from_millis(2))
                        .min(std::time::Duration::from_millis(2));
                    let (g, _) = waiter.cv.wait_timeout(guard, step).expect("async wait cv");
                    guard = g;
                }
            };
            decode_async_completion(sig, done_status, done_val).map_err(|r| {
                self.rejected_count += 1;
                ForeignExecError::Reject(r)
            })?
        } else {
        if owned_ret_kind.is_some() {
            words[wlen] = (&mut out_owned as *mut AceOwnedBuf) as usize as u64;
            wlen += 1;
        } else {
            match &sig.form {
                ResourceForm::Fallible {
                    ctx: None,
                    out: Some(ResOut::I32),
                } => {
                    words[wlen] = (&mut out_i32 as *mut i32) as usize as u64;
                    wlen += 1;
                }
                ResourceForm::Fallible {
                    ctx: None,
                    out: Some(ResOut::RecVal(def)),
                } if sig.repr_c => {
                    let layout = def.layout().map_err(|m| {
                        self.rejected_count += 1;
                        reject("foreign.layout", m)
                    })?;
                    let mut buf = AlignedBuf::new(layout.size as usize, layout.align as usize)
                        .map_err(|m| {
                            self.rejected_count += 1;
                            reject("foreign.layout", m)
                        })?;
                    words[wlen] = buf.as_mut_ptr() as usize as u64;
                    wlen += 1;
                    out_rec_buf = Some((def.clone(), buf));
                }
                ResourceForm::Fallible {
                    ctx: None,
                    out: Some(_),
                } if sig.wide_scalars || sig.repr_c || sig.typed_handles => {
                    words[wlen] = (&mut out_u64 as *mut u64) as usize as u64;
                    wlen += 1;
                }
                _ => {}
            }
        }

        let ret_bank = match &sig.form {
            ResourceForm::Pure { ret: ResOut::F32 } => DynRetBank::F32,
            ResourceForm::Pure { ret: ResOut::F64 } => DynRetBank::F64,
            ResourceForm::Pure {
                ret: ResOut::Void | ResOut::OwnedStr | ResOut::OwnedBytes,
            } => DynRetBank::Void,
            _ => DynRetBank::Gp,
        };
        let addr = dyn_callable.addr;
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe {
            // lookup validated the signature, generation and resource hash.
            // Use the same signature that drove argument checking and packing.
            #[cfg(all(
                target_os = "linux",
                target_env = "gnu",
                any(target_arch = "x86_64", target_arch = "aarch64")
            ))]
            {
                if let Some(plan) = &linux_call {
                    return linux_scalar::invoke_aggregate(
                        addr, sig, plan, &words[..wlen], &mut rec_bufs, sret_buf.as_mut(), ret_bank,
                    );
                }
                if let Some(bits) = linux_scalar::invoke(addr, sig, &words[..wlen], ret_bank) {
                    return bits;
                }
            }
            invoke_c_dynamic(addr, &words, wlen, fp_mask_0_3, ret_bank)
        }))
        .map_err(|payload| {
            self.rejected_count += 1;
            let message = payload
                .downcast_ref::<&str>()
                .map(|s| s.to_string())
                .or_else(|| payload.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "provider panicked".into());
            ForeignExecError::Panic(message)
        });

        self.run_bytes = total;
        self.callee_count += 1;
        let ret_bits = result?;
        let _owned_guard = owned_ret_kind.map(|_| OwnedBufGuard(out_owned));
        let raw = match ret_bits {
            DynRetBits::Gp(v) => v,
            DynRetBits::F32(b) => b as u64,
            DynRetBits::F64(b) => b,
            DynRetBits::Void => 0,
        };

        if self.take_panic_flag() {
            self.rejected_count += 1;
            return Err(ForeignExecError::Panic(
                "provider panic raised the exported flag (in-unit catch)".into(),
            ));
        }

        if let Some((is_fallible, is_str)) = owned_ret_kind {
            if is_fallible {
                let status = raw as i32;
                if status != 0 {
                    let d = if is_str {
                        ForeignDispatch::FallibleOwnedStr(status, Vec::new())
                    } else {
                        ForeignDispatch::FallibleOwnedBytes(status, Vec::new())
                    };
                    (d, false)
                } else {
                    if out_owned.len > 0 && out_owned.ptr.is_null() {
                        self.rejected_count += 1;
                        return Err(reject(
                            "foreign.owned-buf",
                            "provider returned non-zero owned buffer with null pointer",
                        ));
                    }
                    if out_owned.len > MAX_CALL_BYTES as u64 {
                        self.rejected_count += 1;
                        return Err(reject(
                            "foreign.call-bytes",
                            format!(
                                "returned owned buffer is {} bytes; the per-call budget is {MAX_CALL_BYTES}",
                                out_owned.len
                            ),
                        ));
                    }
                    let out_len = out_owned.len as usize;
                    let next_total = self.run_bytes.checked_add(out_len).unwrap_or(usize::MAX);
                    if next_total > MAX_RUN_BYTES {
                        self.rejected_count += 1;
                        return Err(reject(
                            "foreign.run-bytes",
                            format!("charged run bytes would reach {next_total}; the per-run budget is {MAX_RUN_BYTES}"),
                        ));
                    }
                    self.run_bytes = next_total;
                    let bytes = if out_len == 0 {
                        Vec::new()
                    } else {
                        unsafe { std::slice::from_raw_parts(out_owned.ptr, out_len) }.to_vec()
                    };
                    if is_str && std::str::from_utf8(&bytes).is_err() {
                        self.rejected_count += 1;
                        return Err(reject(
                            "foreign.utf8",
                            "provider returned non-UTF-8 bytes for owned Str",
                        ));
                    }
                    let d = if is_str {
                        ForeignDispatch::FallibleOwnedStr(0, bytes)
                    } else {
                        ForeignDispatch::FallibleOwnedBytes(0, bytes)
                    };
                    (d, true)
                }
            } else {
                if out_owned.len > 0 && out_owned.ptr.is_null() {
                    self.rejected_count += 1;
                    return Err(reject(
                        "foreign.owned-buf",
                        "provider returned non-zero owned buffer with null pointer",
                    ));
                }
                if out_owned.len > MAX_CALL_BYTES as u64 {
                    self.rejected_count += 1;
                    return Err(reject(
                        "foreign.call-bytes",
                        format!(
                            "returned owned buffer is {} bytes; the per-call budget is {MAX_CALL_BYTES}",
                            out_owned.len
                        ),
                    ));
                }
                let out_len = out_owned.len as usize;
                let next_total = self.run_bytes.checked_add(out_len).unwrap_or(usize::MAX);
                if next_total > MAX_RUN_BYTES {
                    self.rejected_count += 1;
                    return Err(reject(
                        "foreign.run-bytes",
                        format!("charged run bytes would reach {next_total}; the per-run budget is {MAX_RUN_BYTES}"),
                    ));
                }
                self.run_bytes = next_total;
                let bytes = if out_len == 0 {
                    Vec::new()
                } else {
                    unsafe { std::slice::from_raw_parts(out_owned.ptr, out_len) }.to_vec()
                };
                if is_str && std::str::from_utf8(&bytes).is_err() {
                    self.rejected_count += 1;
                    return Err(reject(
                        "foreign.utf8",
                        "provider returned non-UTF-8 bytes for owned Str",
                    ));
                }
                let d = if is_str {
                    ForeignDispatch::PureOwnedStr(bytes)
                } else {
                    ForeignDispatch::PureOwnedBytes(bytes)
                };
                (d, true)
            }
        } else if let Some((buf_id, offset, cap, _)) = out_bytes_info {
            if shadow[..GUARD_LEN].iter().any(|&b| b != GUARD_PRE)
                || shadow[GUARD_LEN + cap..].iter().any(|&b| b != GUARD_POST)
            {
                self.rejected_count += 1;
                return Err(reject(
                    "foreign.out-guard",
                    "native callee corrupted guard bytes adjacent to out buffer",
                ));
            }
            let written = raw as i32;
            if written < 0 {
                if let Some(frame) = self.out_buffers.get_mut(&buf_id) {
                    frame.last_published = 0;
                }
                (ForeignDispatch::PureI32(written), false)
            } else {
                let written_usize = written as usize;
                if written_usize > cap {
                    self.rejected_count += 1;
                    return Err(reject(
                        "foreign.out-overflow",
                        format!("native returned written count {written_usize} > capacity {cap}"),
                    ));
                }
                if let Some(frame) = self.out_buffers.get_mut(&buf_id) {
                    if written_usize > 0 {
                        frame.backing[offset..offset + written_usize]
                            .copy_from_slice(&shadow[GUARD_LEN..GUARD_LEN + written_usize]);
                    }
                    frame.last_published = written_usize;
                }
                (ForeignDispatch::PureI32(written), true)
            }
        } else if matches!(
            &sig.form,
            ResourceForm::Pure {
                ret: ResOut::TypedHandle(_)
            } | ResourceForm::Fallible {
                ctx: None,
                out: Some(ResOut::TypedHandle(_))
            } | ResourceForm::Fallible {
                ctx: None,
                out: None
            }
        ) {
            match &sig.form {
                ResourceForm::Pure {
                    ret: ResOut::TypedHandle(_),
                } => (ForeignDispatch::PureTypedHandle(raw as i64), true),
                ResourceForm::Fallible {
                    ctx: None,
                    out: Some(ResOut::TypedHandle(_)),
                } => {
                    let st = raw as i32;
                    (ForeignDispatch::FallibleTypedHandle(st, out_u64 as i64), st == 0)
                }
                ResourceForm::Fallible {
                    ctx: None,
                    out: None,
                } => {
                    let st = raw as i32;
                    (ForeignDispatch::FallibleVoid(st), st == 0)
                }
                _ => unreachable!(),
            }
        } else if sig.repr_c
            && matches!(
                &sig.form,
                ResourceForm::Pure {
                    ret: ResOut::RecVal(_) | ResOut::CEnum(_)
                } | ResourceForm::Fallible {
                    ctx: None,
                    out: Some(ResOut::RecVal(_) | ResOut::CEnum(_))
                }
            )
        {
            match &sig.form {
                ResourceForm::Pure {
                    ret: ResOut::RecVal(def),
                } => {
                    let cval = if let (Some((sdef, layout)), Some(sb)) =
                        (sret_def.as_ref(), sret_buf.as_ref())
                    {
                        unpack_c_struct(sdef, &sb.as_slice()[..layout.size as usize]).map_err(
                            |r| {
                                self.rejected_count += 1;
                                ForeignExecError::Reject(r)
                            },
                        )?
                    } else {
                        let layout = def.layout().map_err(|m| {
                            self.rejected_count += 1;
                            reject("foreign.layout", m)
                        })?;
                        let bytes = raw.to_le_bytes();
                        unpack_c_struct(def, &bytes[..layout.size as usize]).map_err(|r| {
                            self.rejected_count += 1;
                            ForeignExecError::Reject(r)
                        })?
                    };
                    (ForeignDispatch::PureRecVal(cval), true)
                }
                ResourceForm::Pure {
                    ret: ResOut::CEnum(def),
                } => {
                    let raw32 = raw as u32;
                    if !def.is_valid_raw(raw32) {
                        self.rejected_count += 1;
                        return Err(reject(
                            "foreign.enum",
                            format!(
                                "provider returned invalid discriminant 0x{raw32:X} for enum `{}`",
                                def.name
                            ),
                        ));
                    }
                    let val = if def.unsigned {
                        ForeignScalarValue::U32(raw32)
                    } else {
                        ForeignScalarValue::I32(raw32 as i32)
                    };
                    (ForeignDispatch::PureWide(val), true)
                }
                ResourceForm::Fallible {
                    ctx: None,
                    out: Some(ResOut::RecVal(_)),
                } => {
                    let status = raw as i32;
                    if status != 0 {
                        (
                            ForeignDispatch::FallibleRecVal(status, CVal::Struct(Vec::new())),
                            false,
                        )
                    } else {
                        let (def, buf) = out_rec_buf.as_ref().expect("out_rec_buf allocated");
                        let cval = unpack_c_struct(def, buf.as_slice()).map_err(|r| {
                            self.rejected_count += 1;
                            ForeignExecError::Reject(r)
                        })?;
                        (ForeignDispatch::FallibleRecVal(0, cval), true)
                    }
                }
                ResourceForm::Fallible {
                    ctx: None,
                    out: Some(ResOut::CEnum(def)),
                } => {
                    let status = raw as i32;
                    if status != 0 {
                        (
                            ForeignDispatch::FallibleWide(status, ForeignScalarValue::Unit),
                            false,
                        )
                    } else {
                        let raw32 = out_u64 as u32;
                        if !def.is_valid_raw(raw32) {
                            self.rejected_count += 1;
                            return Err(reject(
                                "foreign.enum",
                                format!(
                                    "provider out-slot invalid discriminant 0x{raw32:X} for enum `{}`",
                                    def.name
                                ),
                            ));
                        }
                        let val = if def.unsigned {
                            ForeignScalarValue::U32(raw32)
                        } else {
                            ForeignScalarValue::I32(raw32 as i32)
                        };
                        (ForeignDispatch::FallibleWide(0, val), true)
                    }
                }
                _ => unreachable!(),
            }
        } else if sig.wide_scalars {
            match &sig.form {
                ResourceForm::Pure { ret } => {
                    let val = match (ret, ret_bits) {
                        (ResOut::I32, DynRetBits::Gp(v)) => ForeignScalarValue::I32(v as i32),
                        (ResOut::U32, DynRetBits::Gp(v)) => ForeignScalarValue::U32(v as u32),
                        (ResOut::I64, DynRetBits::Gp(v)) => ForeignScalarValue::I64(v as i64),
                        (ResOut::U64, DynRetBits::Gp(v)) => ForeignScalarValue::U64(v),
                        (ResOut::Bool, DynRetBits::Gp(v)) => {
                            ForeignScalarValue::Bool((v & 0xFF) != 0)
                        }
                        (ResOut::F32, DynRetBits::F32(b)) => {
                            ForeignScalarValue::F32(f32::from_bits(b))
                        }
                        (ResOut::F64, DynRetBits::F64(b)) => {
                            ForeignScalarValue::F64(f64::from_bits(b))
                        }
                        (ResOut::Char, DynRetBits::Gp(v)) => {
                            let code = v as u32;
                            let Some(ch) = char::from_u32(code) else {
                                self.rejected_count += 1;
                                return Err(reject(
                                    "foreign.char",
                                    format!("native returned invalid Unicode scalar 0x{code:X}"),
                                ));
                            };
                            ForeignScalarValue::Char(ch)
                        }
                        (ResOut::Void, DynRetBits::Void) => ForeignScalarValue::Unit,
                        _ => unreachable!("is_dynamic_admissible validated wide ret"),
                    };
                    (ForeignDispatch::PureWide(val), true)
                }
                ResourceForm::Fallible {
                    ctx: None,
                    out: Some(out_kind),
                } => {
                    let status = raw as i32;
                    if status != 0 {
                        (
                            ForeignDispatch::FallibleWide(status, ForeignScalarValue::Unit),
                            false,
                        )
                    } else {
                        let val = match out_kind {
                            ResOut::I32 => ForeignScalarValue::I32(out_i32),
                            ResOut::Bool => ForeignScalarValue::Bool((out_u64 & 0xFF) != 0),
                            ResOut::U32 => ForeignScalarValue::U32(out_u64 as u32),
                            ResOut::I64 => ForeignScalarValue::I64(out_u64 as i64),
                            ResOut::U64 => ForeignScalarValue::U64(out_u64),
                            ResOut::F32 => ForeignScalarValue::F32(f32::from_bits(out_u64 as u32)),
                            ResOut::F64 => ForeignScalarValue::F64(f64::from_bits(out_u64)),
                            ResOut::Char => {
                                let code = out_u64 as u32;
                                let Some(ch) = char::from_u32(code) else {
                                    self.rejected_count += 1;
                                    return Err(reject(
                                        "foreign.char",
                                        format!("native out-slot invalid Unicode scalar 0x{code:X}"),
                                    ));
                                };
                                ForeignScalarValue::Char(ch)
                            }
                            ResOut::Handle { .. }
                            | ResOut::Void
                            | ResOut::OwnedStr
                            | ResOut::OwnedBytes
                            | ResOut::RecVal(_)
                            | ResOut::CEnum(_)
                            | ResOut::TypedHandle(_) => {
                                unreachable!("is_dynamic_admissible validated wide out")
                            }
                        };
                        (ForeignDispatch::FallibleWide(0, val), true)
                    }
                }
                _ => unreachable!("is_dynamic_admissible validated wide form"),
            }
        } else {
            match &sig.form {
                ResourceForm::Pure { ret: ResOut::I32 } => {
                    (ForeignDispatch::PureI32(raw as i32), true)
                }
                ResourceForm::Pure { ret: ResOut::Bool } => {
                    (ForeignDispatch::PureBool((raw & 0xFF) != 0), true)
                }
                ResourceForm::Pure { ret: ResOut::Void }
                    if sig.repr_c
                        || sig.typed_handles
                        || sig.owned_bytes
                        || sig.typed_slices =>
                {
                    (ForeignDispatch::PureWide(ForeignScalarValue::Unit), true)
                }
                ResourceForm::Fallible {
                    ctx: None,
                    out: Some(ResOut::I32),
                } => {
                    let st = raw as i32;
                    (ForeignDispatch::Fallible(st, out_i32), st == 0)
                }
                _ => unreachable!("is_dynamic_admissible validated form"),
            }
        }
        };

        let mut mut_updates = Vec::with_capacity(mut_targets.len() + mut_slice_targets.len());
        if ok_to_commit {
            for (param_idx, def, buf_idx) in mut_targets {
                let updated = unpack_c_struct(&def, rec_bufs[buf_idx].as_slice()).map_err(|r| {
                    self.rejected_count += 1;
                    ForeignExecError::Reject(r)
                })?;
                mut_updates.push((param_idx, updated));
            }
            for (param_idx, elem, len, elem_size, buf_idx) in mut_slice_targets {
                let bytes = &rec_bufs[buf_idx].as_slice()[..len * elem_size];
                let mut items = Vec::with_capacity(len);
                for k in 0..len {
                    let off = k * elem_size;
                    let item = unpack_slice_elem(&elem, &bytes[off..off + elem_size]).map_err(|r| {
                        self.rejected_count += 1;
                        ForeignExecError::Reject(r)
                    })?;
                    items.push(item);
                }
                mut_updates.push((param_idx, CVal::Array(items)));
            }
        }
        Ok((dispatch, mut_updates))
    }
}

/// PLAN-967 T-02: one foreign SESSION binding — the single reusable
/// composition entrance consumers (969/E0, later A2X lanes) drive:
/// `open` → `bind` (admitted stubs at the current generation) →
/// `execute` (per-run authority + fresh byte ledger) → `teardown`
/// (every entry stops admitting instantly; a late caller is refused
/// before any dispatch, `callee_count` frozen at its last value) →
/// `rebind` for the next provider binding.
///
/// This is the §0 "generation+owner+签名验证，授权每次调用重核" spine at
/// the granularity F0 froze: identity (provider/symbol/content_version/
/// form) and generation are re-checked on EVERY call; the owner/grant
/// dimension joins at T-13 without changing this entrance.
#[derive(Debug)]
pub struct ForeignSession {
    table: ForeignStubTable,
}

impl Default for ForeignSession {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for ForeignSession {
    fn drop(&mut self) {
        self.teardown();
    }
}

impl ForeignSession {
    /// A fresh session at generation 1.
    pub fn new() -> Self {
        Self {
            table: ForeignStubTable::new(1),
        }
    }

    pub fn generation(&self) -> u64 {
        self.table.generation()
    }

    /// Observe subsequent completion events for this binding. A producer
    /// may keep the registry through cancellation, rebind, or close.
    pub fn completion_ports(&self) -> std::sync::Arc<CompletionPorts> {
        self.table.completion_ports.enable_observation();
        self.table.completion_ports.clone()
    }

    /// Host table of provider-owned read-only buffer views for this session.
    pub fn views(&self) -> std::sync::Arc<ForeignViewTable> {
        self.table.views()
    }

    /// Bind admitted stubs at the CURRENT generation. The caller owns
    /// admission (the manifest admit + the loaded exports); this layer
    /// never invents identity.
    pub fn bind(&mut self, stubs: Vec<ForeignStub>) -> Result<(), &'static str> {
        for stub in stubs {
            self.table.insert(stub)?;
        }
        Ok(())
    }

    pub fn table(&mut self) -> &mut ForeignStubTable {
        &mut self.table
    }

    /// Read-only table view (identity/counters for callers that hold the
    /// session, not the table).
    pub fn table_shared(&self) -> &ForeignStubTable {
        &self.table
    }

    pub fn execute(
        &mut self,
        module: &crate::abc_verify::LoadedModule,
        limits: &crate::av::ExecLimits,
        cancel: &crate::av::CancelFlag,
    ) -> Result<(crate::contract::ExecOutcome, crate::av::ExecTrace), crate::host::AdmissionError>
    {
        crate::av::execute_foreign(module, limits, cancel, &mut self.table)
    }

    /// Session teardown: the whole binding dies atomically. Every later
    /// execute/admission refuses; late callees cannot run.
    pub fn teardown(&mut self) {
        self.table.bump_generation();
    }

    /// Provider rebind: the old binding dies, the next binding starts at
    /// a fresh generation (a provider edit never keeps stale authority).
    pub fn rebind(&mut self, stubs: Vec<ForeignStub>) -> Result<(), &'static str> {
        self.teardown();
        self.bind(stubs)
    }

    /// Adopt a fully-loaded table (a loader-built table at the session's
    /// generation); the session takes over its counters and flag.
    pub fn adopt(&mut self, table: ForeignStubTable) {
        self.teardown();
        self.table = table;
    }
}

/// PLAN-967 T-08 (AC-06): the host-side completion-port registry — the
/// registration/completion/cancellation port 968's language `await`
/// consumes. Every disposition goes through the frozen
/// [`ace_foreign_contract::completion_disposition`] rule table; late
/// completions (cancel, teardown, rebind) are DROPPED, never published,
/// and never touch a closed session.
#[derive(Debug)]
pub struct CompletionPorts {
    inner: std::sync::Mutex<PortRegistryInner>,
    /// PLAN-1007 C01: an event port published, or the registry woken —
    /// the executor parked on external ports waits here instead of polling.
    wake: std::sync::Condvar,
}

fn completion_value(status: i32, value: i32) -> ace_foreign_contract::PortValue {
    if status == 0 {
        ace_foreign_contract::PortValue::I32(value)
    } else {
        ace_foreign_contract::PortValue::Status(status)
    }
}

#[derive(Debug)]
struct PortRegistryInner {
    generation: u64,
    next_port: u64,
    open: std::collections::BTreeMap<u64, OpenPort>,
    observe_events: bool,
    events: Vec<ace_foreign_contract::PortEvent>,
    /// PLAN-1007 C01: completions of event ports, kept until the consumer
    /// takes them (a Rust completion export is consumed by its caller
    /// directly and never lands here).
    published: std::collections::BTreeMap<u64, ace_foreign_contract::PortValue>,
    /// PLAN-1007 C01: replay mode — the parked executor feeds completions
    /// from this recorded order instead of waiting for a provider thread.
    replay: Option<std::collections::VecDeque<(u64, ace_foreign_contract::PortValue)>>,
    /// PLAN-1007 C01: consumed event ports, oldest first (see
    /// [`CompletionPorts::EVENT_TOMBSTONES`]).
    settled: std::collections::VecDeque<u64>,
    /// PLAN-1007 T-C03: optional view table so late/cancelled `PortValue::View`
    /// completions release their owner backing once instead of leaking.
    views: Option<std::sync::Arc<ForeignViewTable>>,
}

/// How [`CompletionPorts::wait_events`] returned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventWait {
    /// One of the awaited ports has a published completion.
    Published,
    /// Nothing published: the host woke the registry or the timeout passed.
    TimedOut,
    /// Replay mode: the record is used up while an awaited port is still
    /// unpublished.
    ReplayExhausted,
}

#[derive(Debug)]
struct OpenPort {
    released: bool,
    pinned_generation: u64,
    /// PLAN-1007 C01: an event port keeps its published completion until
    /// the consumer takes it; a Rust completion export settles at publish.
    event: bool,
}

impl CompletionPorts {
    pub fn new(generation: u64) -> Self {
        Self::with_observation(generation, true)
    }

    fn with_observation(generation: u64, observe_events: bool) -> Self {
        Self {
            inner: std::sync::Mutex::new(PortRegistryInner {
                generation,
                next_port: 1,
                open: std::collections::BTreeMap::new(),
                observe_events,
                events: Vec::new(),
                published: std::collections::BTreeMap::new(),
                replay: None,
                settled: std::collections::VecDeque::new(),
                views: None,
            }),
            wake: std::sync::Condvar::new(),
        }
    }

    pub fn attach_views(&self, views: std::sync::Arc<ForeignViewTable>) {
        self.inner.lock().expect("port registry").views = Some(views);
    }

    pub fn enable_observation(&self) {
        self.inner.lock().expect("port registry").observe_events = true;
    }

    /// Register a port for `symbol` at the CURRENT generation (the port
    /// pins the generation; a later teardown/rebind drops its lateness).
    pub fn register(&self, symbol: &str) -> u64 {
        self.inner.lock().expect("port registry").allocate(symbol)
    }

    /// An arriving completion: publish, drop-late, or named-unknown —
    /// exactly the frozen rule table.
    pub fn complete(
        &self,
        port: u64,
        value: ace_foreign_contract::PortValue,
    ) -> CompletionDisposition {
        let (disposition, views_to_drop) = {
            let mut inner = self.inner.lock().expect("port registry");
            let disposition = inner.complete(port, value);
            let views_to_drop = if disposition != CompletionDisposition::Publish {
                if let ace_foreign_contract::PortValue::View(view_id) = value {
                    inner.views.clone().map(|v| (v, view_id))
                } else {
                    None
                }
            } else {
                None
            };
            (disposition, views_to_drop)
        };
        if let Some((views, view_id)) = views_to_drop {
            let _ = views
                .close_with_reason(view_id, ace_foreign_contract::ViewReleaseReason::Cancelled);
        }
        self.wake.notify_all();
        disposition
    }

    /// PLAN-1007 C01: an event port. Same generation pinning and rule
    /// table as [`Self::register`], but a published completion is KEPT
    /// until the consumer takes it — the executor parks a chain on it and
    /// resumes that chain on its own thread. The port releases exactly
    /// once: at [`Self::take_event`], at [`Self::cancel`], or at teardown.
    pub fn register_event(&self, symbol: &str) -> u64 {
        let mut inner = self.inner.lock().expect("port registry");
        let port = inner.allocate(symbol);
        inner.open.get_mut(&port).expect("fresh port").event = true;
        port
    }

    /// The published completion of an event port, consuming it: the one
    /// release of a settled event port. `None` = not published (yet).
    pub fn take_event(&self, port: u64) -> Option<ace_foreign_contract::PortValue> {
        let mut inner = self.inner.lock().expect("port registry");
        let value = inner.published.remove(&port)?;
        let open = inner.open.get_mut(&port).expect("a published port is open");
        open.released = true;
        inner.record(|| ace_foreign_contract::PortEvent::Released { port });
        inner.settle(port);
        Some(value)
    }

    /// Blocks the calling thread until one of `ports` has a published
    /// completion, the host wakes the registry (a cancel), or `timeout`
    /// passes. In replay mode the recorded completions are fed in order;
    /// an exhausted record while `ports` are still unpublished is
    /// [`EventWait::ReplayExhausted`] — a replay never waits for a thread
    /// that does not exist.
    pub fn wait_events(&self, ports: &[u64], timeout: std::time::Duration) -> EventWait {
        let mut inner = self.inner.lock().expect("port registry");
        loop {
            if ports.iter().any(|p| inner.published.contains_key(p)) {
                return EventWait::Published;
            }
            let replay = if let Some(replay) = inner.replay.as_mut() {
                replay.pop_front()
            } else {
                None
            };
            match replay {
                Some((port, value)) => {
                    let _ = inner.complete(port, value);
                    continue;
                }
                None if inner.replay.is_some() => return EventWait::ReplayExhausted,
                None => {}
            }
            let (guarded, _result) = self
                .wake
                .wait_timeout(inner, timeout)
                .expect("port registry");
            inner = guarded;
            let published = ports.iter().any(|p| inner.published.contains_key(p));
            if published {
                return EventWait::Published;
            }
            // Woken with nothing published for us: the host's cancel
            // signal (or the timeout). The caller re-checks its state and
            // comes back here if it still has reason to wait.
            return EventWait::TimedOut;
        }
    }

    /// Wake every waiter: the executor re-checks the host cancel flag.
    pub fn wake(&self) {
        self.wake.notify_all();
    }

    /// The most recent consumed event ports: a duplicate completion for
    /// one of them is a LATE drop, not an unknown port. Bounded — a
    /// duplicate older than this window classifies as unknown; nothing is
    /// ever published either way.
    pub const EVENT_TOMBSTONES: usize = 4096;

    /// Replay mode: completions arrive in this recorded order whenever the
    /// executor would otherwise wait for a provider thread.
    pub fn set_event_replay(&self, order: Vec<(u64, ace_foreign_contract::PortValue)>) {
        self.inner.lock().expect("port registry").replay = Some(order.into_iter().collect());
        self.wake.notify_all();
    }

    /// The published completions so far, in causal order — the record a
    /// later run replays. Needs observation enabled
    /// ([`ForeignSession::completion_ports`]).
    pub fn event_order(&self) -> Vec<(u64, ace_foreign_contract::PortValue)> {
        use ace_foreign_contract::PortEvent;
        self.inner
            .lock()
            .expect("port registry")
            .events
            .iter()
            .filter_map(|e| match e {
                PortEvent::Published { port, value } => Some((*port, *value)),
                _ => None,
            })
            .collect()
    }

    /// Cancel a port: every later completion drops. The cancel releases
    /// the pinned provider callback but keeps a CANCELLED TOMBSTONE so a
    /// racing late completion classifies as `DropLate` ("was cancelled"),
    /// never as `UnknownPort` ("never existed") — the two are different
    /// facts for the consumer.
    pub fn cancel(&self, port: u64) -> bool {
        let mut inner = self.inner.lock().expect("port registry");
        let Some(open) = inner.open.get_mut(&port) else {
            return false;
        };
        if open.released {
            return false;
        }
        open.released = true;
        let event = open.event;
        // A completion published but not yet taken dies with the port.
        let removed_val = inner.published.remove(&port);
        let views_to_drop = match removed_val {
            Some(ace_foreign_contract::PortValue::View(view_id)) => {
                inner.views.clone().map(|v| (v, view_id))
            }
            _ => None,
        };
        if event {
            // The tombstone of an event port is bounded
            // (`EVENT_TOMBSTONES`); a completion export's is not.
            inner.settle(port);
        }
        inner.record(|| ace_foreign_contract::PortEvent::Cancelled { port });
        inner.record(|| ace_foreign_contract::PortEvent::Released { port });
        drop(inner);
        if let Some((views, view_id)) = views_to_drop {
            let _ = views
                .close_with_reason(view_id, ace_foreign_contract::ViewReleaseReason::Cancelled);
        }
        self.wake.notify_all();
        true
    }

    fn is_pending(&self, port: u64) -> bool {
        let inner = self.inner.lock().expect("port registry");
        inner
            .open
            .get(&port)
            .is_some_and(|entry| !entry.released && entry.pinned_generation == inner.generation)
    }

    // A Rust completion export has one producer and one return. Once
    // that producer has stopped, no tombstone is needed for its port.
    fn retire(&self, port: u64) {
        self.inner.lock().expect("port registry").open.remove(&port);
    }

    /// Session teardown/rebind: every open port dies — late completions
    /// observe the moved generation and drop.
    pub fn teardown(&mut self) {
        let stale_views = {
            let inner = self.inner.get_mut().expect("port registry");
            let next = inner.generation + 1;
            inner.advance_generation(next)
        };
        for (views, view_id) in stale_views {
            let _ = views.close_with_reason(
                view_id,
                ace_foreign_contract::ViewReleaseReason::SessionTeardown,
            );
        }
        self.wake.notify_all();
    }

    /// PLAN-967 T-13: FUTURE-PORT WIRING — bind the port registry to a
    /// ForeignSession's generation so a session teardown/rebind kills
    /// every in-flight port (the late-completion drop) and a provider
    /// rebind starts from a fresh generation. The consumer (968's await)
    /// drives register/complete/cancel; the SESSION owns the generation
    /// axis.
    pub fn bind_session_generation(&self, session_generation: u64) {
        let stale_views = self
            .inner
            .lock()
            .expect("port registry")
            .advance_generation(session_generation);
        for (views, view_id) in stale_views {
            let _ = views.close_with_reason(
                view_id,
                ace_foreign_contract::ViewReleaseReason::SessionTeardown,
            );
        }
        self.wake.notify_all();
    }

    /// PLAN-967 T-13: the current binding generation (the session's).
    pub fn session_generation(&self) -> u64 {
        self.generation()
    }

    pub fn generation(&self) -> u64 {
        self.inner.lock().expect("port registry").generation
    }

    /// Drain the observable event stream (the consumer's only oracle).
    pub fn take_events(&self) -> Vec<ace_foreign_contract::PortEvent> {
        let mut inner = self.inner.lock().expect("port registry");
        std::mem::take(&mut inner.events)
    }

    #[cfg(test)]
    fn live_port_count(&self) -> usize {
        self.inner.lock().expect("port registry").open.len()
    }
}

struct AsyncWaitState {
    cancel_flag: std::sync::atomic::AtomicU8,
    result: std::sync::Mutex<Option<(i32, i64)>>,
    cv: std::sync::Condvar,
}

struct AsyncWaitEntry {
    ports: std::sync::Arc<CompletionPorts>,
    port: u64,
    waiter: std::sync::Arc<AsyncWaitState>,
}

const ASYNC_SCOPE_CAP: usize = 64;
const ASYNC_SCOPE_ACTIVE: u8 = 0;
const ASYNC_SCOPE_CANCELLED: u8 = 1;
const ASYNC_SCOPE_CLOSED: u8 = 2;

const ASYNC_SCOPE_ERR_INVALID: i32 = -3;
const ASYNC_SCOPE_ERR_CLOSED: i32 = -6;
const ASYNC_SCOPE_ERR_DEADLINE: i32 = -11;
const ASYNC_SCOPE_ERR_CANCELLED: i32 = -18;

struct AsyncScopeSlot {
    generation: u32,
    in_use: bool,
    state: u8,
    reason: i32,
    parent_handle: i32,
    deadline: Option<std::time::Instant>,
    bound_wait: Option<(
        std::sync::Arc<CompletionPorts>,
        u64,
        std::sync::Arc<AsyncWaitState>,
    )>,
}

impl AsyncScopeSlot {
    fn empty() -> Self {
        Self {
            generation: 0,
            in_use: false,
            state: ASYNC_SCOPE_CLOSED,
            reason: 0,
            parent_handle: 0,
            deadline: None,
            bound_wait: None,
        }
    }
}

struct AsyncScopeInner {
    slots: Vec<AsyncScopeSlot>,
    stack: Vec<i32>,
    last_status: i32,
}

/// PLAN-1480: Checked bounded wait-scope context for AV async FFI.
/// Mirrors Direct AC `collections-runtime/src/async_port.rs`: opaque
/// generation-tagged handles, monotonic deadline inheritance (earliest wins,
/// never truncates huge deadlines), pre-submit zero-call short-circuit, and
/// immediate cross-thread in-flight cancellation without exposing mutable Auto
/// `List<int>` pointers.
pub struct AsyncScopeTable {
    inner: std::sync::Mutex<AsyncScopeInner>,
}

impl std::fmt::Debug for AsyncScopeTable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AsyncScopeTable")
            .field("live_scopes", &self.live_scope_count())
            .field("active_handle", &self.active_handle())
            .field("last_status", &self.last_status())
            .finish()
    }
}

impl Default for AsyncScopeTable {
    fn default() -> Self {
        Self::new()
    }
}

impl AsyncScopeTable {
    pub fn new() -> Self {
        let mut slots = Vec::with_capacity(ASYNC_SCOPE_CAP);
        for _ in 0..ASYNC_SCOPE_CAP {
            slots.push(AsyncScopeSlot::empty());
        }
        Self {
            inner: std::sync::Mutex::new(AsyncScopeInner {
                slots,
                stack: Vec::new(),
                last_status: 0,
            }),
        }
    }

    fn encode_handle(idx: usize, gen: u32) -> i32 {
        let g = gen & 0x007F_FFFF;
        let g = if g == 0 { 1 } else { g };
        ((g << 8) | ((idx as u32) + 1)) as i32
    }

    fn decode_handle(handle: i32) -> Option<(usize, u32)> {
        if handle <= 0 {
            return None;
        }
        let raw = handle as u32;
        let low = (raw & 0xFF) as usize;
        let gen = raw >> 8;
        if low == 0 || low > ASYNC_SCOPE_CAP || gen == 0 {
            return None;
        }
        Some((low - 1, gen))
    }

    fn effective_locked(
        inner: &AsyncScopeInner,
        handle: i32,
    ) -> (u8, i32, Option<std::time::Instant>) {
        let mut cur = handle;
        let mut depth = 0usize;
        let mut eff_state = ASYNC_SCOPE_ACTIVE;
        let mut eff_reason = 0i32;
        let mut eff_dl: Option<std::time::Instant> = None;
        while cur > 0 && depth < ASYNC_SCOPE_CAP {
            depth += 1;
            let Some((idx, gen)) = Self::decode_handle(cur) else {
                return (ASYNC_SCOPE_CLOSED, ASYNC_SCOPE_ERR_CLOSED, eff_dl);
            };
            let sc = &inner.slots[idx];
            if !sc.in_use || sc.generation != gen {
                return (ASYNC_SCOPE_CLOSED, ASYNC_SCOPE_ERR_CLOSED, eff_dl);
            }
            if let Some(dl) = sc.deadline {
                eff_dl = Some(match eff_dl {
                    Some(prev) => prev.min(dl),
                    None => dl,
                });
            }
            if eff_state == ASYNC_SCOPE_ACTIVE && sc.state != ASYNC_SCOPE_ACTIVE {
                eff_state = sc.state;
                eff_reason = if sc.reason != 0 {
                    sc.reason
                } else if sc.state == ASYNC_SCOPE_CLOSED {
                    ASYNC_SCOPE_ERR_CLOSED
                } else {
                    ASYNC_SCOPE_ERR_CANCELLED
                };
            }
            cur = sc.parent_handle;
        }
        (eff_state, eff_reason, eff_dl)
    }

    pub fn enter(
        &self,
        parent_handle: i32,
        pre_state: i32,
        pre_reason: i32,
        remaining_ms: i32,
    ) -> i32 {
        if parent_handle < 0 {
            return ASYNC_SCOPE_ERR_INVALID;
        }
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let (parent_state, parent_reason, parent_dl) = if parent_handle > 0 {
            let Some((pidx, pgen)) = Self::decode_handle(parent_handle) else {
                return ASYNC_SCOPE_ERR_INVALID;
            };
            if !inner.slots[pidx].in_use || inner.slots[pidx].generation != pgen {
                return ASYNC_SCOPE_ERR_INVALID;
            }
            if inner.slots[pidx].state == ASYNC_SCOPE_CLOSED {
                return ASYNC_SCOPE_ERR_CLOSED;
            }
            Self::effective_locked(&inner, parent_handle)
        } else {
            (ASYNC_SCOPE_ACTIVE, 0, None)
        };
        if inner.stack.len() >= ASYNC_SCOPE_CAP {
            return ASYNC_SCOPE_ERR_CLOSED;
        }
        let Some(idx) = inner.slots.iter().position(|s| !s.in_use) else {
            return ASYNC_SCOPE_ERR_CLOSED;
        };
        let mut state = match pre_state {
            0 => ASYNC_SCOPE_ACTIVE,
            2 => ASYNC_SCOPE_CLOSED,
            _ => ASYNC_SCOPE_CANCELLED,
        };
        let mut reason = if state == ASYNC_SCOPE_ACTIVE {
            0
        } else if pre_reason != 0 {
            pre_reason
        } else if state == ASYNC_SCOPE_CLOSED {
            ASYNC_SCOPE_ERR_CLOSED
        } else {
            ASYNC_SCOPE_ERR_CANCELLED
        };
        if parent_state == ASYNC_SCOPE_CANCELLED && state == ASYNC_SCOPE_ACTIVE {
            state = ASYNC_SCOPE_CANCELLED;
            reason = if parent_reason != 0 {
                parent_reason
            } else {
                ASYNC_SCOPE_ERR_CANCELLED
            };
        }
        let own_dl = if remaining_ms < 0 {
            None
        } else {
            std::time::Instant::now()
                .checked_add(std::time::Duration::from_millis(remaining_ms as u64))
        };
        let eff_dl = match (parent_dl, own_dl) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (Some(a), None) => Some(a),
            (None, Some(b)) => Some(b),
            (None, None) => None,
        };
        let next_gen = (inner.slots[idx].generation.wrapping_add(1)) & 0x007F_FFFF;
        let next_gen = if next_gen == 0 { 1 } else { next_gen };
        inner.slots[idx] = AsyncScopeSlot {
            generation: next_gen,
            in_use: true,
            state,
            reason,
            parent_handle,
            deadline: eff_dl,
            bound_wait: None,
        };
        let handle = Self::encode_handle(idx, next_gen);
        inner.stack.push(handle);
        handle
    }

    pub fn exit(&self, handle: i32) -> i32 {
        let Some((idx, gen)) = Self::decode_handle(handle) else {
            return ASYNC_SCOPE_ERR_INVALID;
        };
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if !inner.slots[idx].in_use || inner.slots[idx].generation != gen {
            return ASYNC_SCOPE_ERR_INVALID;
        }
        if let Some(pos) = inner.stack.iter().rposition(|&h| h == handle) {
            inner.stack.remove(pos);
        }
        inner.slots[idx].in_use = false;
        inner.slots[idx].state = ASYNC_SCOPE_CLOSED;
        inner.slots[idx].bound_wait = None;
        let next_gen = (inner.slots[idx].generation.wrapping_add(1)) & 0x007F_FFFF;
        inner.slots[idx].generation = if next_gen == 0 { 1 } else { next_gen };
        0
    }

    pub fn cancel(&self, handle: i32, reason: i32) -> i32 {
        let Some((idx, gen)) = Self::decode_handle(handle) else {
            return ASYNC_SCOPE_ERR_INVALID;
        };
        let r = if reason == 0 {
            ASYNC_SCOPE_ERR_CANCELLED
        } else {
            reason
        };
        let to_wake: Vec<(
            std::sync::Arc<CompletionPorts>,
            u64,
            std::sync::Arc<AsyncWaitState>,
        )> = {
            let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            if !inner.slots[idx].in_use || inner.slots[idx].generation != gen {
                return ASYNC_SCOPE_ERR_INVALID;
            }
            if inner.slots[idx].state == ASYNC_SCOPE_CLOSED {
                return ASYNC_SCOPE_ERR_CLOSED;
            }
            inner.slots[idx].state = ASYNC_SCOPE_CANCELLED;
            inner.slots[idx].reason = r;

            let mut changed = true;
            while changed {
                changed = false;
                for i in 0..ASYNC_SCOPE_CAP {
                    if !inner.slots[i].in_use || inner.slots[i].state != ASYNC_SCOPE_ACTIVE {
                        continue;
                    }
                    let ph = inner.slots[i].parent_handle;
                    if let Some((pidx, pgen)) = Self::decode_handle(ph) {
                        if inner.slots[pidx].in_use
                            && inner.slots[pidx].generation == pgen
                            && inner.slots[pidx].state == ASYNC_SCOPE_CANCELLED
                        {
                            inner.slots[i].state = ASYNC_SCOPE_CANCELLED;
                            inner.slots[i].reason = r;
                            changed = true;
                        }
                    }
                }
            }
            let mut wakes = Vec::new();
            for sc in &inner.slots {
                if sc.in_use && sc.state == ASYNC_SCOPE_CANCELLED {
                    if let Some((ports, port, waiter)) = &sc.bound_wait {
                        wakes.push((ports.clone(), *port, waiter.clone()));
                    }
                }
            }
            wakes
        };
        for (ports, port, waiter) in to_wake {
            waiter
                .cancel_flag
                .store(1, std::sync::atomic::Ordering::SeqCst);
            ports.cancel(port);
            waiter.cv.notify_all();
        }
        0
    }

    pub fn active_handle(&self) -> i32 {
        let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.stack.last().copied().unwrap_or(0)
    }

    pub fn last_status(&self) -> i32 {
        let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.last_status
    }

    pub fn live_scope_count(&self) -> usize {
        let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.slots.iter().filter(|s| s.in_use).count()
    }

    pub fn record_status(&self, status: i32) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.last_status = status;
    }

    pub fn close_all(&self) {
        let wakes: Vec<(
            std::sync::Arc<CompletionPorts>,
            u64,
            std::sync::Arc<AsyncWaitState>,
        )> = {
            let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            let mut out = Vec::new();
            for sc in &mut inner.slots {
                if sc.in_use {
                    sc.in_use = false;
                    sc.state = ASYNC_SCOPE_CLOSED;
                    let next_gen = (sc.generation.wrapping_add(1)) & 0x007F_FFFF;
                    sc.generation = if next_gen == 0 { 1 } else { next_gen };
                    if let Some(w) = sc.bound_wait.take() {
                        out.push(w);
                    }
                }
            }
            inner.stack.clear();
            out
        };
        for (ports, port, waiter) in wakes {
            waiter
                .cancel_flag
                .store(1, std::sync::atomic::Ordering::SeqCst);
            ports.cancel(port);
            waiter.cv.notify_all();
        }
    }

    fn precheck(&self) -> Result<(), ForeignExecError> {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let Some(&top) = inner.stack.last() else {
            return Ok(());
        };
        let (state, reason, eff_dl) = Self::effective_locked(&inner, top);
        if state != ASYNC_SCOPE_ACTIVE {
            inner.last_status = reason;
            return Err(if reason == ASYNC_SCOPE_ERR_DEADLINE {
                ForeignExecError::Wall
            } else {
                ForeignExecError::Cancelled
            });
        }
        if eff_dl.is_some_and(|dl| std::time::Instant::now() >= dl) {
            inner.last_status = ASYNC_SCOPE_ERR_DEADLINE;
            return Err(ForeignExecError::Wall);
        }
        Ok(())
    }

    fn bind_waiter(
        &self,
        ports: &std::sync::Arc<CompletionPorts>,
        port: u64,
        waiter: &std::sync::Arc<AsyncWaitState>,
    ) -> Result<Option<std::time::Instant>, ForeignExecError> {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let Some(&top) = inner.stack.last() else {
            return Ok(None);
        };
        let (state, reason, eff_dl) = Self::effective_locked(&inner, top);
        if state != ASYNC_SCOPE_ACTIVE {
            inner.last_status = reason;
            return Err(if reason == ASYNC_SCOPE_ERR_DEADLINE {
                ForeignExecError::Wall
            } else {
                ForeignExecError::Cancelled
            });
        }
        if eff_dl.is_some_and(|dl| std::time::Instant::now() >= dl) {
            inner.last_status = ASYNC_SCOPE_ERR_DEADLINE;
            return Err(ForeignExecError::Wall);
        }
        if let Some((idx, gen)) = Self::decode_handle(top) {
            if inner.slots[idx].in_use && inner.slots[idx].generation == gen {
                inner.slots[idx].bound_wait = Some((ports.clone(), port, waiter.clone()));
            }
        }
        Ok(eff_dl)
    }

    fn unbind_waiter(&self, port: u64, status: i32) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        for sc in &mut inner.slots {
            if sc.bound_wait.as_ref().is_some_and(|(_, p, _)| *p == port) {
                sc.bound_wait = None;
            }
        }
        inner.last_status = status;
    }

    fn active_cancel_reason(&self) -> Option<i32> {
        let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let &top = inner.stack.last()?;
        let (state, reason, _) = Self::effective_locked(&inner, top);
        if state != ASYNC_SCOPE_ACTIVE {
            Some(reason)
        } else {
            None
        }
    }

    fn classify_abort(&self, port: u64, timed_out: bool) -> ForeignExecError {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        for sc in &mut inner.slots {
            if sc.bound_wait.as_ref().is_some_and(|(_, p, _)| *p == port) {
                sc.bound_wait = None;
            }
        }
        if let Some(&top) = inner.stack.last() {
            let (state, reason, _) = Self::effective_locked(&inner, top);
            if state == ASYNC_SCOPE_CANCELLED {
                inner.last_status = reason;
                return ForeignExecError::Cancelled;
            }
            if state == ASYNC_SCOPE_CLOSED {
                inner.last_status = ASYNC_SCOPE_ERR_CLOSED;
                return ForeignExecError::Cancelled;
            }
        }
        if timed_out {
            inner.last_status = ASYNC_SCOPE_ERR_DEADLINE;
            ForeignExecError::Wall
        } else {
            inner.last_status = ASYNC_SCOPE_ERR_CANCELLED;
            ForeignExecError::Cancelled
        }
    }
}

const MAX_LIVE_ASYNC_WAITS: usize = 4096;

struct AsyncWaitRegistry {
    next_id: u64,
    slots: std::collections::BTreeMap<u64, AsyncWaitEntry>,
}

static ASYNC_WAIT_REGISTRY: std::sync::OnceLock<std::sync::Mutex<AsyncWaitRegistry>> =
    std::sync::OnceLock::new();

fn async_wait_registry() -> &'static std::sync::Mutex<AsyncWaitRegistry> {
    ASYNC_WAIT_REGISTRY.get_or_init(|| {
        std::sync::Mutex::new(AsyncWaitRegistry {
            next_id: 1,
            slots: std::collections::BTreeMap::new(),
        })
    })
}

fn register_async_wait(
    ports: &std::sync::Arc<CompletionPorts>,
    symbol: &str,
) -> Result<(u64, u64, std::sync::Arc<AsyncWaitState>), ForeignReject> {
    let waiter = std::sync::Arc::new(AsyncWaitState {
        cancel_flag: std::sync::atomic::AtomicU8::new(0),
        result: std::sync::Mutex::new(None),
        cv: std::sync::Condvar::new(),
    });
    let mut reg = async_wait_registry().lock().expect("async wait registry");
    if reg.slots.len() >= MAX_LIVE_ASYNC_WAITS {
        return Err(reject_err(
            "foreign.async-capacity",
            format!(
                "too many in-flight or uncompleted async FFI slots ({MAX_LIVE_ASYNC_WAITS})"
            ),
        ));
    }
    let port = ports.register(symbol);
    let id = reg.next_id;
    reg.next_id = reg.next_id.wrapping_add(1).max(1);
    reg.slots.insert(
        id,
        AsyncWaitEntry {
            ports: ports.clone(),
            port,
            waiter: waiter.clone(),
        },
    );
    Ok((id, port, waiter))
}

#[cfg(test)]
fn async_wait_registry_len(ports: &std::sync::Arc<CompletionPorts>) -> usize {
    async_wait_registry()
        .lock()
        .expect("async wait registry")
        .slots
        .values()
        .filter(|entry| std::sync::Arc::ptr_eq(&entry.ports, ports))
        .count()
}

/// Only for an unaccepted submission. There is no external completion
/// left to retire this ordinary port after its cancellation.
fn reject_async_submit(slot_id: u64, ports: &CompletionPorts, port: u64, waiter: &AsyncWaitState) {
    waiter.cancel_flag.store(1, std::sync::atomic::Ordering::SeqCst);
    async_wait_registry()
        .lock()
        .expect("async wait registry")
        .slots
        .remove(&slot_id);
    ports.cancel(port);
    ports.retire(port);
}

unsafe extern "C" fn async_done_trampoline(ctx: u64, status: i32, value: i64) {
    let entry = {
        let mut reg = async_wait_registry().lock().expect("async wait registry");
        reg.slots.remove(&ctx)
    };
    let Some(entry) = entry else {
        return;
    };
    let mut guard = entry.waiter.result.lock().expect("async wait mutex");
    let disp = entry
        .ports
        .complete(entry.port, completion_value(status, value as i32));
    if disp == ace_foreign_contract::CompletionDisposition::Publish {
        *guard = Some((status, value));
        entry.waiter.cv.notify_all();
    }
    drop(guard);
    // The trampoline is the last external access for this registration. A
    // published export port is already removed by `complete`; a late dropped
    // port keeps its tombstone only until this point so the next callback
    // cannot keep an unbounded released entry in a long-lived session.
    entry.ports.retire(entry.port);
}

fn decode_async_completion(
    sig: &ace_foreign_contract::resource::ResourceSig,
    status: i32,
    val_i64: i64,
) -> Result<(ForeignDispatch, bool), ForeignReject> {
    use ace_foreign_contract::resource::{ResOut, ResourceForm};
    let ret_out = match &sig.form {
        ResourceForm::Pure { ret } => Some(ret),
        ResourceForm::Fallible { out, .. } => out.as_ref(),
    };
    let is_fallible =
        matches!(sig.form, ResourceForm::Fallible { .. }) || sig.structured_error.is_some();
    if status != 0 {
        if !is_fallible {
            return Err(reject_err(
                "foreign.async-status",
                format!("async foreign call failed with status {status}"),
            ));
        }
        let disp = match ret_out {
            Some(ResOut::TypedHandle(_)) => ForeignDispatch::FallibleTypedHandle(status, 0),
            Some(ResOut::Void) => ForeignDispatch::FallibleVoid(status),
            Some(ResOut::I32) | None => ForeignDispatch::Fallible(status, 0),
            Some(ResOut::Bool) if !sig.wide_scalars => ForeignDispatch::Fallible(status, 0),
            Some(_) => ForeignDispatch::FallibleWide(status, ForeignScalarValue::Unit),
        };
        return Ok((disp, false));
    }
    let raw = val_i64 as u64;
    let scalar = match ret_out {
        None | Some(ResOut::I32) | Some(ResOut::Handle { .. }) => {
            if is_fallible {
                return Ok((ForeignDispatch::Fallible(0, raw as i32), true));
            }
            return Ok((ForeignDispatch::PureI32(raw as i32), true));
        }
        Some(ResOut::Bool) => {
            let b = (raw & 0xFF) != 0;
            if is_fallible {
                ForeignScalarValue::Bool(b)
            } else if !sig.wide_scalars {
                return Ok((ForeignDispatch::PureBool(b), true));
            } else {
                ForeignScalarValue::Bool(b)
            }
        }
        Some(ResOut::U32) => ForeignScalarValue::U32(raw as u32),
        Some(ResOut::I64) => ForeignScalarValue::I64(val_i64),
        Some(ResOut::U64) => ForeignScalarValue::U64(raw),
        Some(ResOut::F32) => ForeignScalarValue::F32(f32::from_bits(raw as u32)),
        Some(ResOut::F64) => ForeignScalarValue::F64(f64::from_bits(raw)),
        Some(ResOut::Char) => {
            let code = raw as u32;
            let ch = char::from_u32(code).ok_or_else(|| {
                reject_err(
                    "foreign.char",
                    format!("async foreign completion returned invalid Unicode scalar 0x{code:X}"),
                )
            })?;
            ForeignScalarValue::Char(ch)
        }
        Some(ResOut::Void) => {
            if is_fallible {
                return Ok((ForeignDispatch::FallibleVoid(0), true));
            }
            ForeignScalarValue::Unit
        }
        Some(ResOut::CEnum(def)) => {
            if def.unsigned {
                ForeignScalarValue::U32(raw as u32)
            } else {
                ForeignScalarValue::I32(raw as i32)
            }
        }
        Some(ResOut::TypedHandle(_)) => {
            let h = val_i64;
            if is_fallible {
                return Ok((ForeignDispatch::FallibleTypedHandle(0, h), true));
            }
            return Ok((ForeignDispatch::PureTypedHandle(h), true));
        }
        Some(ResOut::OwnedStr | ResOut::OwnedBytes | ResOut::RecVal(_)) => {
            return Err(reject_err(
                "foreign.lane",
                "async foreign completion supports scalar, void, c_enum, and handle returns",
            ));
        }
    };
    let disp = if is_fallible {
        ForeignDispatch::FallibleWide(0, scalar)
    } else {
        ForeignDispatch::PureWide(scalar)
    };
    Ok((disp, true))
}

impl PortRegistryInner {
    fn allocate(&mut self, symbol: &str) -> u64 {
        let port = self.next_port;
        self.next_port += 1;
        let pinned_generation = self.generation;
        self.open.insert(
            port,
            OpenPort {
                released: false,
                pinned_generation,
                event: false,
            },
        );
        self.record(|| ace_foreign_contract::PortEvent::Registered {
            port,
            symbol: symbol.to_string(),
        });
        port
    }

    /// One arriving completion under the frozen rule table.
    fn complete(
        &mut self,
        port: u64,
        value: ace_foreign_contract::PortValue,
    ) -> CompletionDisposition {
        let Some(open) = self.open.get(&port) else {
            return CompletionDisposition::UnknownPort;
        };
        let pinned = open.pinned_generation;
        let event = open.event;
        let already_published = event && self.published.contains_key(&port);
        let cancelled = open.released || already_published;
        let disposition =
            ace_foreign_contract::completion_disposition(true, cancelled, pinned, self.generation);
        match disposition {
            CompletionDisposition::Publish => {
                self.record(|| ace_foreign_contract::PortEvent::Published { port, value });
                if event {
                    self.published.insert(port, value);
                } else {
                    self.open.remove(&port);
                    self.record(|| ace_foreign_contract::PortEvent::Released { port });
                }
            }
            CompletionDisposition::DropLate => {
                self.record(|| ace_foreign_contract::PortEvent::LateDropped { port, value });
            }
            CompletionDisposition::UnknownPort => {}
        }
        disposition
    }

    /// Keep `port` as a settled tombstone, dropping the oldest beyond the
    /// bound so a long session never grows one entry per event job.
    fn settle(&mut self, port: u64) {
        self.settled.push_back(port);
        while self.settled.len() > CompletionPorts::EVENT_TOMBSTONES {
            if let Some(old) = self.settled.pop_front() {
                self.open.remove(&old);
            }
        }
    }

    fn record(&mut self, event: impl FnOnce() -> ace_foreign_contract::PortEvent) {
        if self.observe_events {
            self.events.push(event());
        }
    }

    fn advance_generation(
        &mut self,
        generation: u64,
    ) -> Vec<(std::sync::Arc<ForeignViewTable>, u64)> {
        if self.generation == generation {
            return Vec::new();
        }
        self.generation = generation;
        let mut stale_views = Vec::new();
        if let Some(views) = self.views.as_ref() {
            for val in self.published.values() {
                if let ace_foreign_contract::PortValue::View(view_id) = val {
                    stale_views.push((std::sync::Arc::clone(views), *view_id));
                }
            }
        }
        self.published.clear();
        self.replay = None;
        for (&port, entry) in &mut self.open {
            if !entry.released {
                entry.released = true;
                if self.observe_events {
                    self.events
                        .push(ace_foreign_contract::PortEvent::Released { port });
                }
            }
        }
        stale_views
    }
}

/// PLAN-1007 T-C03: error from [`ForeignViewTable`] operations.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewError {
    pub code: &'static str,
    pub message: String,
}

impl std::fmt::Display for ViewError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for ViewError {}

#[derive(Debug)]
struct OwnerBacking {
    ptr: usize,
    len: u64,
    owner_token: u64,
    refcount: usize,
    release: ace_foreign_contract::ViewReleaseFn,
    released: bool,
}

#[derive(Debug)]
struct ViewSlot {
    owner_key: u64,
    offset: u64,
    len: u64,
    generation: u64,
    closed: bool,
}

#[derive(Debug)]
struct ViewTableInner {
    current_generation: u64,
    next_owner_key: u64,
    next_view_id: u64,
    next_buf_id: i32,
    budget: ace_foreign_contract::ViewResidencyBudget,
    live_resident_bytes: u64,
    live_view_count: usize,
    materialized_count: u64,
    materialized_bytes: u64,
    observe_events: bool,
    events: Vec<ace_foreign_contract::ViewEvent>,
    owners: std::collections::BTreeMap<u64, OwnerBacking>,
    views: std::collections::BTreeMap<u64, ViewSlot>,
    materialized_bufs: std::collections::BTreeMap<i32, Vec<u8>>,
}

/// Host-side registry of provider-owned, generation-bound, refcounted
/// read-only buffer views (`ForeignView`).
#[derive(Debug)]
pub struct ForeignViewTable {
    inner: std::sync::Mutex<ViewTableInner>,
}

impl ForeignViewTable {
    pub fn new(current_generation: u64) -> Self {
        Self::with_budget(
            current_generation,
            ace_foreign_contract::ViewResidencyBudget::default(),
            false,
        )
    }

    pub fn with_budget(
        current_generation: u64,
        budget: ace_foreign_contract::ViewResidencyBudget,
        observe_events: bool,
    ) -> Self {
        Self {
            inner: std::sync::Mutex::new(ViewTableInner {
                current_generation,
                next_owner_key: 1,
                next_view_id: 1,
                next_buf_id: 1,
                budget,
                live_resident_bytes: 0,
                live_view_count: 0,
                materialized_count: 0,
                materialized_bytes: 0,
                observe_events,
                events: Vec::new(),
                owners: std::collections::BTreeMap::new(),
                views: std::collections::BTreeMap::new(),
                materialized_bufs: std::collections::BTreeMap::new(),
            }),
        }
    }

    pub fn enable_observation(&self) {
        self.inner.lock().expect("view table").observe_events = true;
    }

    pub fn set_budget(&self, budget: ace_foreign_contract::ViewResidencyBudget) {
        self.inner.lock().expect("view table").budget = budget;
    }

    pub fn live_resident_bytes(&self) -> u64 {
        self.inner.lock().expect("view table").live_resident_bytes
    }

    pub fn live_view_count(&self) -> usize {
        self.inner.lock().expect("view table").live_view_count
    }

    pub fn materialized_count(&self) -> u64 {
        self.inner.lock().expect("view table").materialized_count
    }

    pub fn materialized_bytes(&self) -> u64 {
        self.inner.lock().expect("view table").materialized_bytes
    }

    pub fn events(&self) -> Vec<ace_foreign_contract::ViewEvent> {
        self.inner.lock().expect("view table").events.clone()
    }

    /// Register a provider-owned read-only view descriptor.
    ///
    /// If validation or residency budget rejects the descriptor, the host
    /// invokes `release(desc.owner)` **exactly once** outside the lock before
    /// returning the named `ViewError`.
    pub fn register(
        &self,
        desc: ace_foreign_contract::ForeignView,
        release: ace_foreign_contract::ViewReleaseFn,
    ) -> Result<u64, ViewError> {
        let err: ViewError;
        let release_reason: ace_foreign_contract::ViewReleaseReason;
        {
            let mut inner = self.inner.lock().expect("view table");
            if desc.generation != inner.current_generation {
                err = ViewError {
                    code: "view.stale-generation",
                    message: format!(
                        "view generation {} does not match session generation {}",
                        desc.generation, inner.current_generation
                    ),
                };
                release_reason = ace_foreign_contract::ViewReleaseReason::GenerationMismatch;
            } else if desc.len > 0 && desc.ptr.is_null() {
                err = ViewError {
                    code: "view.null-pointer",
                    message: "non-empty foreign view cannot carry a null pointer".into(),
                };
                release_reason = ace_foreign_contract::ViewReleaseReason::InvalidDescriptor;
            } else if desc.len > i32::MAX as u64 {
                err = ViewError {
                    code: "view.out-of-bounds",
                    message: "foreign view length exceeds i32 handle range".into(),
                };
                release_reason = ace_foreign_contract::ViewReleaseReason::InvalidDescriptor;
            } else if let Err(code) = ace_foreign_contract::check_residency_budget(
                inner.live_resident_bytes,
                inner.live_view_count,
                desc.len,
                inner.budget,
            ) {
                err = ViewError {
                    code,
                    message: format!(
                        "foreign view residency budget exceeded (live_bytes={}, live_views={}, add={})",
                        inner.live_resident_bytes, inner.live_view_count, desc.len
                    ),
                };
                release_reason = ace_foreign_contract::ViewReleaseReason::BudgetRejected;
            } else if inner.next_view_id > i32::MAX as u64 {
                err = ViewError {
                    code: "view.budget-count",
                    message: "view id space exhausted".into(),
                };
                release_reason = ace_foreign_contract::ViewReleaseReason::BudgetRejected;
            } else {
                let owner_key = inner.next_owner_key;
                inner.next_owner_key += 1;
                let view_id = inner.next_view_id;
                inner.next_view_id += 1;
                inner.live_resident_bytes = inner.live_resident_bytes.saturating_add(desc.len);
                inner.live_view_count += 1;
                inner.owners.insert(
                    owner_key,
                    OwnerBacking {
                        ptr: desc.ptr as usize,
                        len: desc.len,
                        owner_token: desc.owner,
                        refcount: 1,
                        release,
                        released: false,
                    },
                );
                inner.views.insert(
                    view_id,
                    ViewSlot {
                        owner_key,
                        offset: 0,
                        len: desc.len,
                        generation: desc.generation,
                        closed: false,
                    },
                );
                if inner.observe_events {
                    inner
                        .events
                        .push(ace_foreign_contract::ViewEvent::Registered {
                            view_id,
                            owner: desc.owner,
                            len: desc.len,
                            generation: desc.generation,
                        });
                }
                return Ok(view_id);
            }
            if inner.observe_events {
                inner
                    .events
                    .push(ace_foreign_contract::ViewEvent::Rejected {
                        code: err.code,
                        detail: err.message.clone(),
                    });
                inner
                    .events
                    .push(ace_foreign_contract::ViewEvent::OwnerReleased {
                        owner: desc.owner,
                        reason: release_reason,
                    });
            }
        }
        unsafe { release(desc.owner) };
        Err(err)
    }

    pub fn len(&self, view_id: u64) -> Result<u64, ViewError> {
        let inner = self.inner.lock().expect("view table");
        let slot = Self::live_slot(&inner, view_id)?;
        Ok(slot.len)
    }

    pub fn at(&self, view_id: u64, index: u64) -> Result<u8, ViewError> {
        let inner = self.inner.lock().expect("view table");
        let slot = Self::live_slot(&inner, view_id)?;
        ace_foreign_contract::check_index_bounds(slot.len, index).map_err(|code| ViewError {
            code,
            message: format!("index {index} out of bounds for view len {}", slot.len),
        })?;
        let owner = inner.owners.get(&slot.owner_key).ok_or_else(|| ViewError {
            code: "view.closed",
            message: "view owner has been released".into(),
        })?;
        if owner.released {
            return Err(ViewError {
                code: "view.closed",
                message: "view owner has been released".into(),
            });
        }
        let byte_off = slot.offset.checked_add(index).ok_or_else(|| ViewError {
            code: "view.out-of-bounds",
            message: "view offset overflow".into(),
        })?;
        let byte = unsafe { *(owner.ptr as *const u8).add(byte_off as usize) };
        Ok(byte)
    }

    pub fn slice(&self, view_id: u64, offset: u64, len: u64) -> Result<u64, ViewError> {
        let mut inner = self.inner.lock().expect("view table");
        let (owner_key, parent_offset, parent_len, generation) = {
            let slot = Self::live_slot(&inner, view_id)?;
            (slot.owner_key, slot.offset, slot.len, slot.generation)
        };
        ace_foreign_contract::check_slice_bounds(parent_len, offset, len).map_err(|code| {
            ViewError {
                code,
                message: format!("slice ({offset}, {len}) out of bounds for view len {parent_len}"),
            }
        })?;
        if inner.live_view_count >= inner.budget.max_live_views
            || inner.next_view_id > i32::MAX as u64
        {
            return Err(ViewError {
                code: "view.budget-count",
                message: "live view count budget exceeded".into(),
            });
        }
        let child_offset = parent_offset.checked_add(offset).ok_or_else(|| ViewError {
            code: "view.out-of-bounds",
            message: "slice offset overflow".into(),
        })?;
        let owner_token = {
            let owner = inner.owners.get_mut(&owner_key).ok_or_else(|| ViewError {
                code: "view.closed",
                message: "view owner has been released".into(),
            })?;
            if owner.released {
                return Err(ViewError {
                    code: "view.closed",
                    message: "view owner has been released".into(),
                });
            }
            owner.refcount += 1;
            owner.owner_token
        };
        let child_id = inner.next_view_id;
        inner.next_view_id += 1;
        inner.live_view_count += 1;
        inner.views.insert(
            child_id,
            ViewSlot {
                owner_key,
                offset: child_offset,
                len,
                generation,
                closed: false,
            },
        );
        if inner.observe_events {
            inner.events.push(ace_foreign_contract::ViewEvent::Sliced {
                parent_id: view_id,
                child_id,
                owner: owner_token,
                offset,
                len,
            });
        }
        Ok(child_id)
    }

    pub fn share(&self, view_id: u64) -> Result<u64, ViewError> {
        let mut inner = self.inner.lock().expect("view table");
        let (owner_key, offset, len, generation) = {
            let slot = Self::live_slot(&inner, view_id)?;
            (slot.owner_key, slot.offset, slot.len, slot.generation)
        };
        if inner.live_view_count >= inner.budget.max_live_views
            || inner.next_view_id > i32::MAX as u64
        {
            return Err(ViewError {
                code: "view.budget-count",
                message: "live view count budget exceeded".into(),
            });
        }
        let (owner_token, new_refcount) = {
            let owner = inner.owners.get_mut(&owner_key).ok_or_else(|| ViewError {
                code: "view.closed",
                message: "view owner has been released".into(),
            })?;
            if owner.released {
                return Err(ViewError {
                    code: "view.closed",
                    message: "view owner has been released".into(),
                });
            }
            owner.refcount += 1;
            (owner.owner_token, owner.refcount)
        };
        let child_id = inner.next_view_id;
        inner.next_view_id += 1;
        inner.live_view_count += 1;
        inner.views.insert(
            child_id,
            ViewSlot {
                owner_key,
                offset,
                len,
                generation,
                closed: false,
            },
        );
        if inner.observe_events {
            inner.events.push(ace_foreign_contract::ViewEvent::Shared {
                parent_id: view_id,
                child_id,
                owner: owner_token,
                refcount: new_refcount,
            });
        }
        Ok(child_id)
    }

    /// Explicit materialization (`to_bytes`): copies the view window once.
    pub fn to_bytes(&self, view_id: u64) -> Result<Vec<u8>, ViewError> {
        let mut inner = self.inner.lock().expect("view table");
        let (owner_key, offset, len) = {
            let slot = Self::live_slot(&inner, view_id)?;
            (slot.owner_key, slot.offset, slot.len)
        };
        let bytes = {
            let owner = inner.owners.get(&owner_key).ok_or_else(|| ViewError {
                code: "view.closed",
                message: "view owner has been released".into(),
            })?;
            if owner.released {
                return Err(ViewError {
                    code: "view.closed",
                    message: "view owner has been released".into(),
                });
            }
            if len == 0 {
                Vec::new()
            } else {
                let slice = unsafe {
                    std::slice::from_raw_parts(
                        (owner.ptr as *const u8).add(offset as usize),
                        len as usize,
                    )
                };
                slice.to_vec()
            }
        };
        inner.materialized_count += 1;
        inner.materialized_bytes = inner.materialized_bytes.saturating_add(len);
        if inner.observe_events {
            inner
                .events
                .push(ace_foreign_contract::ViewEvent::Materialized {
                    view_id,
                    bytes: len,
                });
        }
        Ok(bytes)
    }

    pub fn materialize_handle(&self, view_id: u64) -> Result<(i32, u64), ViewError> {
        let bytes = self.to_bytes(view_id)?;
        let len = bytes.len() as u64;
        let mut inner = self.inner.lock().expect("view table");
        let buf_id = inner.next_buf_id;
        inner.next_buf_id = inner.next_buf_id.checked_add(1).ok_or_else(|| ViewError {
            code: "view.budget-count",
            message: "materialized buffer handle space exhausted".into(),
        })?;
        inner.materialized_bufs.insert(buf_id, bytes);
        Ok((buf_id, len))
    }

    pub fn buf_len(&self, buf_id: i32) -> Result<u64, ViewError> {
        let inner = self.inner.lock().expect("view table");
        let buf = inner
            .materialized_bufs
            .get(&buf_id)
            .ok_or_else(|| ViewError {
                code: "view.unknown-buf",
                message: format!("unknown materialized buffer `{buf_id}`"),
            })?;
        Ok(buf.len() as u64)
    }

    pub fn buf_at(&self, buf_id: i32, index: u64) -> Result<u8, ViewError> {
        let inner = self.inner.lock().expect("view table");
        let buf = inner
            .materialized_bufs
            .get(&buf_id)
            .ok_or_else(|| ViewError {
                code: "view.unknown-buf",
                message: format!("unknown materialized buffer `{buf_id}`"),
            })?;
        let idx = usize::try_from(index).map_err(|_| ViewError {
            code: "view.out-of-bounds",
            message: "buffer index out of bounds".into(),
        })?;
        buf.get(idx).copied().ok_or_else(|| ViewError {
            code: "view.out-of-bounds",
            message: format!(
                "index {index} out of bounds for materialized buffer len {}",
                buf.len()
            ),
        })
    }

    pub fn buf_free(&self, buf_id: i32) -> Result<(), ViewError> {
        let mut inner = self.inner.lock().expect("view table");
        if inner.materialized_bufs.remove(&buf_id).is_none() {
            return Err(ViewError {
                code: "view.unknown-buf",
                message: format!("unknown materialized buffer `{buf_id}`"),
            });
        }
        Ok(())
    }

    pub fn reject_write(&self, view_id: u64) -> Result<(), ViewError> {
        let inner = self.inner.lock().expect("view table");
        let _ = Self::live_slot(&inner, view_id)?;
        Err(ViewError {
            code: "view.read-only",
            message: "foreign byte views are read-only; materialize via to_bytes to mutate".into(),
        })
    }

    pub fn close(&self, view_id: u64) -> Result<(), ViewError> {
        self.close_with_reason(
            view_id,
            ace_foreign_contract::ViewReleaseReason::LastHolderClosed,
        )
    }

    pub fn close_with_reason(
        &self,
        view_id: u64,
        reason: ace_foreign_contract::ViewReleaseReason,
    ) -> Result<(), ViewError> {
        let release_call: Option<(ace_foreign_contract::ViewReleaseFn, u64)>;
        {
            let mut inner = self.inner.lock().expect("view table");
            let current_generation = inner.current_generation;
            let slot = inner.views.get_mut(&view_id).ok_or_else(|| ViewError {
                code: "view.unknown",
                message: format!("unknown view `{view_id}`"),
            })?;
            if slot.generation != current_generation {
                return Err(ViewError {
                    code: "view.stale-generation",
                    message: "view generation is stale".into(),
                });
            }
            if slot.closed {
                return Err(ViewError {
                    code: "view.closed",
                    message: format!("view `{view_id}` is already closed"),
                });
            }
            slot.closed = true;
            let owner_key = slot.owner_key;
            inner.live_view_count = inner.live_view_count.saturating_sub(1);
            let (remaining_refs, owner_token, maybe_release) = {
                let owner = inner
                    .owners
                    .get_mut(&owner_key)
                    .expect("owner present for open view");
                owner.refcount = owner.refcount.saturating_sub(1);
                let rem = owner.refcount;
                let tok = owner.owner_token;
                let rel = if rem == 0 && !owner.released {
                    owner.released = true;
                    Some((owner.release, tok, owner.len))
                } else {
                    None
                };
                (rem, tok, rel)
            };
            if let Some((rel_fn, tok, owner_len)) = maybe_release {
                inner.live_resident_bytes = inner.live_resident_bytes.saturating_sub(owner_len);
                release_call = Some((rel_fn, tok));
            } else {
                release_call = None;
            }
            if inner.observe_events {
                inner.events.push(ace_foreign_contract::ViewEvent::Closed {
                    view_id,
                    remaining_refs,
                });
                if release_call.is_some() {
                    inner
                        .events
                        .push(ace_foreign_contract::ViewEvent::OwnerReleased {
                            owner: owner_token,
                            reason,
                        });
                }
            }
        }
        if let Some((rel_fn, owner_token)) = release_call {
            unsafe { rel_fn(owner_token) };
        }
        Ok(())
    }

    fn release_all_owners_locked(
        inner: &mut ViewTableInner,
    ) -> Vec<(ace_foreign_contract::ViewReleaseFn, u64)> {
        for slot in inner.views.values_mut() {
            slot.closed = true;
        }
        let mut to_release = Vec::new();
        for owner in inner.owners.values_mut() {
            if !owner.released {
                owner.released = true;
                owner.refcount = 0;
                to_release.push((owner.release, owner.owner_token));
            }
        }
        if inner.observe_events {
            for &(_, owner_token) in &to_release {
                inner
                    .events
                    .push(ace_foreign_contract::ViewEvent::OwnerReleased {
                        owner: owner_token,
                        reason: ace_foreign_contract::ViewReleaseReason::SessionTeardown,
                    });
            }
        }
        inner.live_resident_bytes = 0;
        inner.live_view_count = 0;
        inner.materialized_bufs.clear();
        to_release
    }

    pub fn teardown(&self) {
        let to_release = {
            let mut inner = self.inner.lock().expect("view table");
            Self::release_all_owners_locked(&mut inner)
        };
        for (rel_fn, owner_token) in to_release {
            unsafe { rel_fn(owner_token) };
        }
    }

    pub fn advance_generation(&self, new_generation: u64) {
        let to_release = {
            let mut inner = self.inner.lock().expect("view table");
            if inner.current_generation == new_generation {
                return;
            }
            inner.current_generation = new_generation;
            Self::release_all_owners_locked(&mut inner)
        };
        for (rel_fn, owner_token) in to_release {
            unsafe { rel_fn(owner_token) };
        }
    }

    fn live_slot<'a>(inner: &'a ViewTableInner, view_id: u64) -> Result<&'a ViewSlot, ViewError> {
        let slot = inner.views.get(&view_id).ok_or_else(|| ViewError {
            code: "view.unknown",
            message: format!("unknown view `{view_id}`"),
        })?;
        ace_foreign_contract::check_view_access(
            !slot.closed,
            slot.generation,
            inner.current_generation,
        )
        .map_err(|code| ViewError {
            code,
            message: if slot.generation != inner.current_generation {
                format!(
                    "view `{view_id}` belongs to stale generation {} (current {})",
                    slot.generation, inner.current_generation
                )
            } else {
                format!("view `{view_id}` is closed")
            },
        })?;
        Ok(slot)
    }
}

use ace_foreign_contract::CompletionDisposition;

/// PLAN-1007 T-C02: thread-safe bounded subscription queues backed by AV
/// completion ports and [`ForeignViewTable`]. Lock order rule: NEVER hold the
/// `EventSubTable` mutex while calling [`CompletionPorts`] or
/// [`ForeignViewTable`], and NEVER invoke a [`ViewReleaseFn`] under any lock.
#[derive(Debug)]
pub struct EventSubTable {
    inner: std::sync::Mutex<EventSubInner>,
}

#[derive(Debug)]
struct EventSubInner {
    current_generation: u64,
    next_sub_id: u64,
    subs: std::collections::BTreeMap<u64, SubChannel>,
}

#[derive(Debug)]
struct SubChannel {
    capacity: usize,
    overflow: ace_foreign_contract::SubOverflowPolicy,
    closed: bool,
    queue: std::collections::VecDeque<SubItem>,
    waiter_port: Option<u64>,
    dropped_count: u64,
    enqueued_count: u64,
}

#[derive(Clone, Copy, Debug)]
enum SubItem {
    I32(i32),
    View(u64),
}

impl EventSubTable {
    pub fn new(current_generation: u64) -> Self {
        Self {
            inner: std::sync::Mutex::new(EventSubInner {
                current_generation,
                next_sub_id: 1,
                subs: std::collections::BTreeMap::new(),
            }),
        }
    }

    pub fn open(&self, capacity: u32, overflow: ace_foreign_contract::SubOverflowPolicy) -> u64 {
        if capacity == 0 {
            return 0;
        }
        let mut inner = self.inner.lock().expect("event sub table");
        let id = inner.next_sub_id;
        inner.next_sub_id += 1;
        inner.subs.insert(
            id,
            SubChannel {
                capacity: capacity as usize,
                overflow,
                closed: false,
                queue: std::collections::VecDeque::with_capacity(capacity.min(256) as usize),
                waiter_port: None,
                dropped_count: 0,
                enqueued_count: 0,
            },
        );
        id
    }

    pub fn recv_bind(&self, sub_id: u64, port: u64, ports: &CompletionPorts) -> i32 {
        let front_item = {
            let mut inner = self.inner.lock().expect("event sub table");
            let Some(ch) = inner.subs.get_mut(&sub_id) else {
                return -1;
            };
            if let Some(item) = ch.queue.pop_front() {
                Some(item)
            } else if ch.closed {
                return -2;
            } else if ch.waiter_port.is_some() {
                return -3;
            } else {
                ch.waiter_port = Some(port);
                return 0;
            }
        };
        if let Some(item) = front_item {
            let val = match item {
                SubItem::I32(v) => ace_foreign_contract::PortValue::I32(v),
                SubItem::View(vid) => ace_foreign_contract::PortValue::View(vid),
            };
            let _ = ports.complete(port, val);
        }
        0
    }

    pub fn push_i32(
        &self,
        sub_id: u64,
        value: i32,
        ports: &CompletionPorts,
        views: &ForeignViewTable,
    ) -> i32 {
        enum Action {
            Immediate(i32),
            Deliver {
                port: u64,
                value: i32,
            },
            Done {
                code: i32,
                evicted_view: Option<u64>,
            },
        }
        let action = {
            let mut inner = self.inner.lock().expect("event sub table");
            let Some(ch) = inner.subs.get_mut(&sub_id) else {
                return ace_foreign_contract::SUB_PUSH_UNKNOWN;
            };
            if ch.closed {
                Action::Immediate(ace_foreign_contract::SUB_PUSH_CLOSED)
            } else if let Some(port) = ch.waiter_port.take() {
                Action::Deliver { port, value }
            } else if ch.queue.len() >= ch.capacity {
                match ch.overflow {
                    ace_foreign_contract::SubOverflowPolicy::DropOldest => {
                        let evicted = ch.queue.pop_front();
                        ch.dropped_count += 1;
                        ch.queue.push_back(SubItem::I32(value));
                        ch.enqueued_count += 1;
                        let evicted_view = match evicted {
                            Some(SubItem::View(vid)) => Some(vid),
                            _ => None,
                        };
                        Action::Done {
                            code: ace_foreign_contract::SUB_PUSH_EVICTED_OLDEST,
                            evicted_view,
                        }
                    }
                    ace_foreign_contract::SubOverflowPolicy::DropNewest => {
                        ch.dropped_count += 1;
                        Action::Immediate(ace_foreign_contract::SUB_PUSH_DROPPED_NEWEST)
                    }
                }
            } else {
                ch.queue.push_back(SubItem::I32(value));
                ch.enqueued_count += 1;
                Action::Immediate(ace_foreign_contract::SUB_PUSH_ENQUEUED)
            }
        };
        match action {
            Action::Immediate(code) => code,
            Action::Deliver { port, value } => {
                if ports.complete(port, ace_foreign_contract::PortValue::I32(value))
                    == CompletionDisposition::Publish
                {
                    ace_foreign_contract::SUB_PUSH_ENQUEUED
                } else {
                    ace_foreign_contract::SUB_PUSH_DROPPED_CANCELLED
                }
            }
            Action::Done { code, evicted_view } => {
                if let Some(vid) = evicted_view {
                    let _ = views.close_with_reason(
                        vid,
                        ace_foreign_contract::ViewReleaseReason::DroppedOverflow,
                    );
                }
                code
            }
        }
    }

    pub fn push_view(
        &self,
        sub_id: u64,
        desc: ace_foreign_contract::ForeignView,
        release: ace_foreign_contract::ViewReleaseFn,
        views: &ForeignViewTable,
        ports: &CompletionPorts,
    ) -> i32 {
        let precheck = {
            let mut inner = self.inner.lock().expect("event sub table");
            if let Some(ch) = inner.subs.get_mut(&sub_id) {
                if ch.closed {
                    Some(ace_foreign_contract::SUB_PUSH_CLOSED)
                } else if ch.waiter_port.is_none()
                    && ch.queue.len() >= ch.capacity
                    && ch.overflow == ace_foreign_contract::SubOverflowPolicy::DropNewest
                {
                    ch.dropped_count += 1;
                    Some(ace_foreign_contract::SUB_PUSH_DROPPED_NEWEST)
                } else {
                    None
                }
            } else {
                Some(ace_foreign_contract::SUB_PUSH_UNKNOWN)
            }
        };
        if let Some(code) = precheck {
            unsafe { release(desc.owner) };
            return code;
        }
        let Ok(vid) = views.register(desc, release) else {
            return ace_foreign_contract::SUB_PUSH_VIEW_REJECTED;
        };
        enum PostReg {
            Unknown(u64),
            Closed(u64),
            Deliver {
                port: u64,
                vid: u64,
            },
            Done {
                code: i32,
                close_view: Option<(u64, ace_foreign_contract::ViewReleaseReason)>,
            },
        }
        let post = {
            let mut inner = self.inner.lock().expect("event sub table");
            if let Some(ch) = inner.subs.get_mut(&sub_id) {
                if ch.closed {
                    PostReg::Closed(vid)
                } else if let Some(port) = ch.waiter_port.take() {
                    PostReg::Deliver { port, vid }
                } else if ch.queue.len() >= ch.capacity {
                    match ch.overflow {
                        ace_foreign_contract::SubOverflowPolicy::DropOldest => {
                            let evicted = ch.queue.pop_front();
                            ch.dropped_count += 1;
                            ch.queue.push_back(SubItem::View(vid));
                            ch.enqueued_count += 1;
                            let close_view = match evicted {
                                Some(SubItem::View(old_vid)) => Some((
                                    old_vid,
                                    ace_foreign_contract::ViewReleaseReason::DroppedOverflow,
                                )),
                                _ => None,
                            };
                            PostReg::Done {
                                code: ace_foreign_contract::SUB_PUSH_EVICTED_OLDEST,
                                close_view,
                            }
                        }
                        ace_foreign_contract::SubOverflowPolicy::DropNewest => {
                            ch.dropped_count += 1;
                            PostReg::Done {
                                code: ace_foreign_contract::SUB_PUSH_DROPPED_NEWEST,
                                close_view: Some((
                                    vid,
                                    ace_foreign_contract::ViewReleaseReason::DroppedOverflow,
                                )),
                            }
                        }
                    }
                } else {
                    ch.queue.push_back(SubItem::View(vid));
                    ch.enqueued_count += 1;
                    PostReg::Done {
                        code: ace_foreign_contract::SUB_PUSH_ENQUEUED,
                        close_view: None,
                    }
                }
            } else {
                PostReg::Unknown(vid)
            }
        };
        match post {
            PostReg::Unknown(vid) => {
                let _ = views.close_with_reason(
                    vid,
                    ace_foreign_contract::ViewReleaseReason::SessionTeardown,
                );
                ace_foreign_contract::SUB_PUSH_UNKNOWN
            }
            PostReg::Closed(vid) => {
                let _ = views.close_with_reason(
                    vid,
                    ace_foreign_contract::ViewReleaseReason::SessionTeardown,
                );
                ace_foreign_contract::SUB_PUSH_CLOSED
            }
            PostReg::Deliver { port, vid } => {
                if ports.complete(port, ace_foreign_contract::PortValue::View(vid))
                    == CompletionDisposition::Publish
                {
                    ace_foreign_contract::SUB_PUSH_ENQUEUED
                } else {
                    ace_foreign_contract::SUB_PUSH_DROPPED_CANCELLED
                }
            }
            PostReg::Done { code, close_view } => {
                if let Some((ev_vid, reason)) = close_view {
                    let _ = views.close_with_reason(ev_vid, reason);
                }
                code
            }
        }
    }

    pub fn close(&self, sub_id: u64, views: &ForeignViewTable, ports: &CompletionPorts) -> i32 {
        let drained = {
            let mut inner = self.inner.lock().expect("event sub table");
            let Some(ch) = inner.subs.get_mut(&sub_id) else {
                return -1;
            };
            ch.closed = true;
            let waiter = ch.waiter_port.take();
            let items: Vec<SubItem> = ch.queue.drain(..).collect();
            (waiter, items)
        };
        if let Some(port) = drained.0 {
            let _ = ports.complete(port, ace_foreign_contract::PortValue::Status(-2));
        }
        for item in drained.1 {
            if let SubItem::View(vid) = item {
                let _ = views.close_with_reason(
                    vid,
                    ace_foreign_contract::ViewReleaseReason::SessionTeardown,
                );
            }
        }
        0
    }

    pub fn close_all(&self, views: &ForeignViewTable, ports: &CompletionPorts) {
        let drained: Vec<(Option<u64>, Vec<SubItem>)> = {
            let mut inner = self.inner.lock().expect("event sub table");
            inner
                .subs
                .values_mut()
                .map(|ch| {
                    ch.closed = true;
                    (ch.waiter_port.take(), ch.queue.drain(..).collect())
                })
                .collect()
        };
        for (waiter, items) in drained {
            if let Some(port) = waiter {
                let _ = ports.complete(port, ace_foreign_contract::PortValue::Status(-2));
            }
            for item in items {
                if let SubItem::View(vid) = item {
                    let _ = views.close_with_reason(
                        vid,
                        ace_foreign_contract::ViewReleaseReason::SessionTeardown,
                    );
                }
            }
        }
    }

    pub fn advance_generation(
        &self,
        new_generation: u64,
        views: &ForeignViewTable,
        ports: &CompletionPorts,
    ) {
        let drained: Vec<(Option<u64>, Vec<SubItem>)> = {
            let mut inner = self.inner.lock().expect("event sub table");
            inner.current_generation = new_generation;
            let subs = std::mem::take(&mut inner.subs);
            subs.into_values()
                .map(|mut ch| (ch.waiter_port.take(), ch.queue.drain(..).collect()))
                .collect()
        };
        for (waiter, items) in drained {
            if let Some(port) = waiter {
                let _ = ports.complete(port, ace_foreign_contract::PortValue::Status(-2));
            }
            for item in items {
                if let SubItem::View(vid) = item {
                    let _ = views.close_with_reason(
                        vid,
                        ace_foreign_contract::ViewReleaseReason::SessionTeardown,
                    );
                }
            }
        }
    }

    pub fn dropped_count(&self, sub_id: u64) -> Option<u64> {
        self.inner
            .lock()
            .expect("event sub table")
            .subs
            .get(&sub_id)
            .map(|ch| ch.dropped_count)
    }

    pub fn enqueued_count(&self, sub_id: u64) -> Option<u64> {
        self.inner
            .lock()
            .expect("event sub table")
            .subs
            .get(&sub_id)
            .map(|ch| ch.enqueued_count)
    }

    pub fn queue_len(&self, sub_id: u64) -> Option<usize> {
        self.inner
            .lock()
            .expect("event sub table")
            .subs
            .get(&sub_id)
            .map(|ch| ch.queue.len())
    }

    pub fn live_sub_count(&self) -> usize {
        self.inner
            .lock()
            .expect("event sub table")
            .subs
            .values()
            .filter(|ch| !ch.closed)
            .count()
    }
}

struct AvEventHostEntry {
    ports: std::sync::Weak<CompletionPorts>,
    views: std::sync::Weak<ForeignViewTable>,
    subs: std::sync::Weak<EventSubTable>,
}

#[derive(Default)]
struct AvEventHostRegistry {
    next_id: u64,
    entries: std::collections::BTreeMap<u64, AvEventHostEntry>,
    pinned_ctxs: Vec<&'static ace_foreign_contract::AceEventHostCtx>,
}

static AV_EVENT_HOSTS: std::sync::OnceLock<std::sync::Mutex<AvEventHostRegistry>> =
    std::sync::OnceLock::new();

fn av_event_hosts() -> &'static std::sync::Mutex<AvEventHostRegistry> {
    AV_EVENT_HOSTS.get_or_init(|| std::sync::Mutex::new(AvEventHostRegistry::default()))
}

fn lookup_av_event_host(
    host_id: u64,
) -> Option<(
    std::sync::Arc<CompletionPorts>,
    std::sync::Arc<ForeignViewTable>,
    std::sync::Arc<EventSubTable>,
)> {
    let reg = av_event_hosts().lock().expect("av event host registry");
    let entry = reg.entries.get(&host_id)?;
    let ports = entry.ports.upgrade()?;
    let views = entry.views.upgrade()?;
    let subs = entry.subs.upgrade()?;
    Some((ports, views, subs))
}

fn register_av_event_host(
    ports: std::sync::Weak<CompletionPorts>,
    views: std::sync::Weak<ForeignViewTable>,
    subs: std::sync::Weak<EventSubTable>,
) -> (u64, i64) {
    let mut reg = av_event_hosts().lock().expect("av event host registry");
    reg.next_id += 1;
    let host_id = reg.next_id;
    let ctx_box = Box::new(ace_foreign_contract::AceEventHostCtx {
        magic: ace_foreign_contract::EVENT_HOST_MAGIC,
        version: ace_foreign_contract::EVENT_HOST_VERSION,
        _reserved: 0,
        host_id,
        complete: av_event_complete,
        complete_view: av_event_complete_view,
        sub_open: av_event_sub_open,
        sub_push_i32: av_event_sub_push_i32,
        sub_push_view: av_event_sub_push_view,
        sub_recv_bind: av_event_sub_recv_bind,
        sub_close: av_event_sub_close,
    });
    let leaked: &'static ace_foreign_contract::AceEventHostCtx = Box::leak(ctx_box);
    let ctx_addr = leaked as *const ace_foreign_contract::AceEventHostCtx as i64;
    reg.pinned_ctxs.push(leaked);
    reg.entries
        .insert(host_id, AvEventHostEntry { ports, views, subs });
    (host_id, ctx_addr)
}

fn unregister_av_event_host(host_id: u64) {
    if let Ok(mut reg) = av_event_hosts().lock() {
        reg.entries.remove(&host_id);
    }
}

fn disposition_to_code(d: CompletionDisposition) -> i32 {
    match d {
        CompletionDisposition::Publish => ace_foreign_contract::DISPOSITION_PUBLISH,
        CompletionDisposition::DropLate => ace_foreign_contract::DISPOSITION_DROP_LATE,
        CompletionDisposition::UnknownPort => ace_foreign_contract::DISPOSITION_UNKNOWN_PORT,
    }
}

unsafe extern "C" fn av_event_complete(host_id: u64, port: u64, kind: u8, value: i32) -> i32 {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let Some((ports, _, _)) = lookup_av_event_host(host_id) else {
            return ace_foreign_contract::DISPOSITION_DROP_LATE;
        };
        let pv = match kind {
            ace_foreign_contract::EVENT_KIND_I32 => ace_foreign_contract::PortValue::I32(value),
            ace_foreign_contract::EVENT_KIND_STATUS => {
                ace_foreign_contract::PortValue::Status(value)
            }
            ace_foreign_contract::EVENT_KIND_UNIT => ace_foreign_contract::PortValue::Unit,
            ace_foreign_contract::EVENT_KIND_VIEW => {
                ace_foreign_contract::PortValue::View(u64::from(value as u32))
            }
            _ => ace_foreign_contract::PortValue::Status(-1),
        };
        disposition_to_code(ports.complete(port, pv))
    }))
    .unwrap_or(ace_foreign_contract::DISPOSITION_DROP_LATE)
}

unsafe extern "C" fn av_event_complete_view(
    host_id: u64,
    port: u64,
    ptr: *const u8,
    len: u64,
    owner: u64,
    generation: u64,
    release: ace_foreign_contract::ViewReleaseFn,
) -> i32 {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let Some((ports, views, _)) = lookup_av_event_host(host_id) else {
            release(owner);
            return ace_foreign_contract::DISPOSITION_DROP_LATE;
        };
        let desc = ace_foreign_contract::ForeignView {
            ptr,
            len,
            owner,
            generation,
        };
        let Ok(vid) = views.register(desc, release) else {
            let _ = ports.complete(port, ace_foreign_contract::PortValue::Status(-12));
            return ace_foreign_contract::DISPOSITION_VIEW_REJECTED;
        };
        disposition_to_code(ports.complete(port, ace_foreign_contract::PortValue::View(vid)))
    }))
    .unwrap_or(ace_foreign_contract::DISPOSITION_DROP_LATE)
}

unsafe extern "C" fn av_event_sub_open(host_id: u64, capacity: u32, overflow_policy: u8) -> u64 {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let Some((_, _, subs)) = lookup_av_event_host(host_id) else {
            return 0;
        };
        let Some(policy) = ace_foreign_contract::SubOverflowPolicy::from_u8(overflow_policy) else {
            return 0;
        };
        subs.open(capacity, policy)
    }))
    .unwrap_or(0)
}

unsafe extern "C" fn av_event_sub_push_i32(host_id: u64, sub_id: u64, value: i32) -> i32 {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let Some((ports, views, subs)) = lookup_av_event_host(host_id) else {
            return ace_foreign_contract::SUB_PUSH_CLOSED;
        };
        subs.push_i32(sub_id, value, &ports, &views)
    }))
    .unwrap_or(ace_foreign_contract::SUB_PUSH_CLOSED)
}

unsafe extern "C" fn av_event_sub_push_view(
    host_id: u64,
    sub_id: u64,
    ptr: *const u8,
    len: u64,
    owner: u64,
    generation: u64,
    release: ace_foreign_contract::ViewReleaseFn,
) -> i32 {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let Some((ports, views, subs)) = lookup_av_event_host(host_id) else {
            release(owner);
            return ace_foreign_contract::SUB_PUSH_CLOSED;
        };
        let desc = ace_foreign_contract::ForeignView {
            ptr,
            len,
            owner,
            generation,
        };
        subs.push_view(sub_id, desc, release, &views, &ports)
    }))
    .unwrap_or(ace_foreign_contract::SUB_PUSH_CLOSED)
}

unsafe extern "C" fn av_event_sub_recv_bind(host_id: u64, sub_id: u64, port: u64) -> i32 {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let Some((ports, _, subs)) = lookup_av_event_host(host_id) else {
            return -2;
        };
        subs.recv_bind(sub_id, port, &ports)
    }))
    .unwrap_or(-2)
}

unsafe extern "C" fn av_event_sub_close(host_id: u64, sub_id: u64) -> i32 {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let Some((ports, views, subs)) = lookup_av_event_host(host_id) else {
            return -2;
        };
        subs.close(sub_id, &views, &ports)
    }))
    .unwrap_or(-2)
}

/// Host C-ABI export delegating through an opaque `ctx: i64` (`AceEventHostCtx`)
/// so external provider threads complete ports without re-entering Auto.
#[no_mangle]
pub extern "C" fn ace_port_complete(ctx: i64, port: u64, kind: u8, value: i32) -> i32 {
    let Some(table) = (unsafe { ace_foreign_contract::validate_event_host_ctx(ctx) }) else {
        return ace_foreign_contract::DISPOSITION_INVALID_CTX;
    };
    unsafe { (table.complete)(table.host_id, port, kind, value) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ace_foreign_contract::manual::SOURCE_CAP;
    use ace_foreign_contract::manual::{HostAuthority, ManualManifest, MANUAL_SCHEMA_V2};
    use ace_foreign_contract::resource::{
        ResKind, ResOut, ResourceForm, ResourceSig, RESOURCE_CAP, RESOURCE_SIG_FORMAT,
    };
    use ace_foreign_contract::{
        ErrorModel, FactsSource, FnFact, FnForm, InterfaceFacts, LaneKind, FACTS_FORMAT,
    };

    unsafe extern "C" fn len_i32(_data: *const u8, byte_len: u64) -> i32 {
        byte_len as i32
    }
    unsafe extern "C" fn ascii_bool(data: *const u8, byte_len: u64) -> u8 {
        let bytes = std::slice::from_raw_parts(data, byte_len as usize);
        bytes.is_ascii() as u8
    }
    unsafe extern "C" fn first_or_status(data: *const u8, byte_len: u64, out: *mut i32) -> i32 {
        let bytes = std::slice::from_raw_parts(data, byte_len as usize);
        match bytes.first() {
            Some(b) => {
                *out = *b as i32;
                0
            }
            None => -1,
        }
    }
    // The panic probe mirrors the GENERATED shim protocol exactly: the
    // provider-side catch is in-unit and raises the exported flag; the
    // table observes the flag after the call. No unwind crosses the
    // plain C frame.
    static LOCAL_PANIC_FLAG: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    unsafe extern "C" fn panic_on_boom(data: *const u8, byte_len: u64) -> i32 {
        let bytes = std::slice::from_raw_parts(data, byte_len as usize);
        let panicked = std::panic::catch_unwind(|| {
            if bytes == b"boom" {
                panic!("probe");
            }
            byte_len as i32
        });
        match panicked {
            Ok(v) => v,
            Err(_) => {
                LOCAL_PANIC_FLAG.store(1, std::sync::atomic::Ordering::SeqCst);
                0
            }
        }
    }
    unsafe extern "C" fn local_panic_flag() -> *mut u32 {
        &LOCAL_PANIC_FLAG as *const _ as *mut u32
    }

    fn manifest() -> ManualManifest {
        let sig = |form: ace_foreign_contract::ResourceForm| ResourceSig {
            format: RESOURCE_SIG_FORMAT.into(),
            params: vec![ResKind::ViewText],
            form,
            atomic: false,
            noescape: true,
            typed_peer: false,
            wide_scalars: false,
            owned_bytes: false,
            repr_c: false,
            typed_handles: false,
            structured_error: None,
            general_callbacks: false,
            typed_slices: false,
            async_completion: false,
        };
        ManualManifest {
            schema: MANUAL_SCHEMA_V2.into(),
            review_id: "f0-test/1".into(),
            provider: "f0_text".into(),
            header_digest: "a".repeat(64),
            physical_table_digest: "b".repeat(64),
            target: ace_foreign_contract::plan::TARGET.into(),
            profile: ace_foreign_contract::plan::PROFILE.into(),
            callconv: "windows-x64".into(),
            direction: "source-import".into(),
            facts: InterfaceFacts {
                format: FACTS_FORMAT.into(),
                logical: "rust/f0_text".into(),
                content_version: "c".repeat(16),
                source: FactsSource::Typed {
                    id: "f0-test/1".into(),
                },
                functions: vec![
                    FnFact {
                        completion: None,
                        symbol: "f0_text_byte_len_v1".into(),
                        form: FnForm::Pure {
                            params: vec![],
                            ret: LaneKind::I32,
                        },
                        error_model: None,
                        semantic_ref: None,
                        resource: Some(sig(ResourceForm::Pure { ret: ResOut::I32 })),
                    },
                    FnFact {
                        completion: None,
                        symbol: "f0_text_is_ascii_v1".into(),
                        form: FnForm::Pure {
                            params: vec![],
                            ret: LaneKind::Bool,
                        },
                        error_model: None,
                        semantic_ref: None,
                        resource: Some(sig(ResourceForm::Pure { ret: ResOut::Bool })),
                    },
                    FnFact {
                        completion: None,
                        symbol: "f0_text_first_byte_v1".into(),
                        form: FnForm::Fallible {
                            ctx: None,
                            params: vec![],
                            outs: vec![LaneKind::I32],
                        },
                        error_model: Some(ErrorModel {
                            kind: "status-i32".into(),
                            codes: vec![(-1, "empty-input".into())],
                        }),
                        semantic_ref: None,
                        resource: Some(sig(ResourceForm::Fallible {
                            ctx: None,
                            out: Some(ResOut::I32),
                        })),
                    },
                    FnFact {
                        completion: None,
                        symbol: "f0_text_panic_probe_v1".into(),
                        form: FnForm::Pure {
                            params: vec![],
                            ret: LaneKind::I32,
                        },
                        error_model: None,
                        semantic_ref: None,
                        resource: Some(sig(ResourceForm::Pure { ret: ResOut::I32 })),
                    },
                ],
                effects: vec![
                    "pure:f0_text_byte_len_v1".into(),
                    "pure:f0_text_is_ascii_v1".into(),
                    "pure:f0_text_panic_probe_v1".into(),
                    "checked".into(),
                ],
                capabilities: vec![SOURCE_CAP.into(), RESOURCE_CAP.into()],
            },
            declarations: [
                ("text_byte_len", "f0_text_byte_len_v1"),
                ("text_is_ascii", "f0_text_is_ascii_v1"),
                ("text_first_byte", "f0_text_first_byte_v1"),
                ("text_panic_probe", "f0_text_panic_probe_v1"),
            ]
            .into_iter()
            .map(
                |(source_name, symbol)| ace_foreign_contract::manual::ManualDecl {
                    context_symbol: None,
                    source_name: source_name.into(),
                    symbol: symbol.into(),
                },
            )
            .collect(),
        }
    }

    fn table(generation: u64) -> (ForeignStubTable, ManualManifest) {
        let m = manifest();
        let mut t = ForeignStubTable::new(generation);
        let admitted = m.clone().admit(&authority(&m)).unwrap();
        for decl in admitted.source_declarations_ref() {
            let callable = match decl.function.symbol.as_str() {
                "f0_text_byte_len_v1" | "f0_text_panic_probe_v1" => ForeignCallable::PureI32(
                    if decl.function.symbol.as_str() == "f0_text_byte_len_v1" {
                        len_i32
                    } else {
                        panic_on_boom
                    },
                ),
                "f0_text_is_ascii_v1" => ForeignCallable::PureBool(ascii_bool),
                _ => ForeignCallable::FallibleOutI32(first_or_status),
            };
            t.insert(ForeignStub {
                provider: decl.provider.clone(),
                symbol: decl.function.symbol.clone(),
                content_version: decl.content_version.clone(),
                generation,
                callable,
                frame: false,
            })
            .unwrap();
        }
        t.set_panic_flag(unsafe { local_panic_flag() });
        (t, m)
    }

    fn authority(m: &ManualManifest) -> HostAuthority {
        HostAuthority {
            review_id: m.review_id.clone(),
            contract_digest: m.contract_digest().unwrap(),
            provider: m.provider.clone(),
            provider_digest: "d".repeat(64),
            header_digest: m.header_digest.clone(),
            physical_table_digest: m.physical_table_digest.clone(),
            target: m.target.clone(),
            capabilities: m.facts.capabilities.iter().cloned().collect(),
            available_symbols: m.facts.functions.iter().map(|f| f.symbol.clone()).collect(),
            binding_generation: 1,
        }
    }

    fn decl_of(m: &ManualManifest, symbol: &str) -> SourceDecl {
        let admitted = m.clone().admit(&authority(m)).unwrap();
        admitted
            .source_declarations_ref()
            .iter()
            .find(|d| d.function.symbol == symbol)
            .unwrap()
            .clone()
    }

    #[test]
    fn completion_ports_publish_cancel_and_drop_late_exactly() {
        use crate::foreign_exec::CompletionPorts;
        use ace_foreign_contract::PortValue;

        // publish: open port, current generation
        let mut ports = CompletionPorts::new(1);
        let a = ports.register("f0.async");
        assert_eq!(
            ports.complete(a, PortValue::I32(18)),
            ace_foreign_contract::CompletionDisposition::Publish
        );
        // a settled port is unknown afterwards (never re-published)
        assert_eq!(
            ports.complete(a, PortValue::I32(99)),
            ace_foreign_contract::CompletionDisposition::UnknownPort
        );

        // cancel: a later completion drops late, value never published
        let b = ports.register("f0.async");
        assert!(ports.cancel(b));
        assert!(!ports.cancel(b));
        assert_eq!(
            ports.complete(b, PortValue::I32(7)),
            ace_foreign_contract::CompletionDisposition::DropLate
        );

        // teardown: a completion racing in after the session moved drops
        let c = ports.register("f0.async");
        ports.teardown();
        assert!(!ports.cancel(c));
        assert_eq!(
            ports.complete(c, PortValue::Status(-1)),
            ace_foreign_contract::CompletionDisposition::DropLate
        );

        // an unknown id is a named rejection, not a silent drop
        assert_eq!(
            ports.complete(9999, PortValue::I32(1)),
            ace_foreign_contract::CompletionDisposition::UnknownPort
        );

        let events = ports.take_events();
        let spells: Vec<String> = events
            .iter()
            .map(|e| match e {
                ace_foreign_contract::PortEvent::Registered { port, .. } => {
                    format!("reg:{port}")
                }
                ace_foreign_contract::PortEvent::Published { port, value } => {
                    format!("pub:{port}:{}", value.spell())
                }
                ace_foreign_contract::PortEvent::Cancelled { port } => format!("cancel:{port}"),
                ace_foreign_contract::PortEvent::LateDropped { port, value } => {
                    format!("late:{port}:{}", value.spell())
                }
                ace_foreign_contract::PortEvent::Released { port } => format!("rel:{port}"),
            })
            .collect();
        assert_eq!(
            spells,
            vec![
                "reg:1",
                "pub:1:i32:18",
                "rel:1",
                "reg:2",
                "cancel:2",
                "rel:2",
                "late:2:i32:7",
                "reg:3",
                "rel:3",
                "late:3:status:-1",
            ],
            "causal event order is the consumer's only oracle"
        );
        // cancel of an unknown/settled port is a named false
        assert!(!ports.cancel(a));
    }

    #[test]
    fn closing_foreign_session_releases_port_once_and_rejects_late_completion() {
        use ace_foreign_contract::{CompletionDisposition, PortEvent, PortValue};

        let mut session = ForeignSession::new();
        let ports = session.completion_ports();
        let port = ports.register("test.provider");
        session.teardown();
        drop(session);
        assert_eq!(
            ports.complete(port, PortValue::I32(4)),
            CompletionDisposition::DropLate
        );
        assert_eq!(
            ports.take_events(),
            vec![
                PortEvent::Registered {
                    port,
                    symbol: "test.provider".into(),
                },
                PortEvent::Released { port },
                PortEvent::LateDropped {
                    port,
                    value: PortValue::I32(4),
                },
            ]
        );
    }

    #[test]
    fn cancelled_rust_worker_keeps_its_image_and_drops_its_late_result_once() {
        use ace_foreign_contract::{PortEvent, PortValue};
        use std::sync::{atomic::Ordering, mpsc, Arc, Mutex};
        use std::time::{Duration, Instant};

        struct WorkerGate {
            entered: mpsc::Sender<()>,
            release: mpsc::Receiver<()>,
        }
        static GATE: Mutex<Option<WorkerGate>> = Mutex::new(None);
        unsafe extern "C" fn double(input: i32, out: *mut i32) -> i32 {
            let Some(gate) = GATE.lock().ok().and_then(|mut gate| gate.take()) else {
                return 1;
            };
            if gate.entered.send(()).is_err()
                || gate.release.recv_timeout(Duration::from_secs(3)).is_err()
            {
                return 1;
            }
            unsafe { *out = input * 2 };
            0
        }
        let mut provider = manifest();
        provider.facts.functions[0]
            .resource
            .as_mut()
            .unwrap()
            .params = vec![ResKind::I32];
        let declaration = decl_of(&provider, "f0_text_byte_len_v1");
        let mut session = ForeignSession::new();
        let lease = Arc::new(());
        let weak = Arc::downgrade(&lease);
        session.table().pin_code_image(lease);
        session
            .bind(vec![ForeignStub {
                provider: declaration.provider.clone(),
                symbol: declaration.function.symbol.clone(),
                content_version: declaration.content_version.clone(),
                generation: 1,
                callable: ForeignCallable::Completion {
                    call: double,
                    asynchronous: true,
                },
                frame: false,
            }])
            .unwrap();
        let (entered_tx, entered_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        *GATE.lock().unwrap() = Some(WorkerGate {
            entered: entered_tx,
            release: release_rx,
        });
        let ports = session.completion_ports();
        let cancel = crate::av::CancelFlag::new(false);
        let timeout = Duration::from_secs(2);
        std::thread::scope(|scope| {
            let worker_cancel = &cancel;
            scope.spawn(move || {
                entered_rx.recv_timeout(timeout).expect("provider entered");
                worker_cancel.store(true, Ordering::SeqCst);
            });
            assert_eq!(
                session.table().dispatch_completion(
                    &declaration,
                    21,
                    &cancel,
                    Instant::now(),
                    timeout
                ),
                Err(ForeignExecError::Cancelled)
            );
        });
        drop(session);
        assert!(weak.upgrade().is_some(), "worker still holds its image");
        assert_eq!(
            ports.take_events(),
            [
                PortEvent::Registered {
                    port: 1,
                    symbol: declaration.function.symbol
                },
                PortEvent::Cancelled { port: 1 },
                PortEvent::Released { port: 1 },
            ]
        );
        release_tx.send(()).unwrap();
        let until = Instant::now() + timeout;
        while weak.upgrade().is_some() {
            assert!(Instant::now() < until, "worker did not release its image");
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(
            ports.take_events(),
            [PortEvent::LateDropped {
                port: 1,
                value: PortValue::I32(42)
            }]
        );
    }

    #[test]
    fn dynamic_multiarg_dispatch_handles_zero_two_str_and_stack_spill() {
        extern "C" fn zero_fn() -> i32 {
            1303
        }
        unsafe extern "C" fn two_str_eq(
            p1: *const u8,
            l1: u64,
            p2: *const u8,
            l2: u64,
        ) -> u8 {
            let a = std::slice::from_raw_parts(p1, l1 as usize);
            let b = std::slice::from_raw_parts(p2, l2 as usize);
            u8::from(a == b)
        }
        unsafe extern "C" fn spill_mix(
            flag: u8,
            p1: *const u8,
            l1: u64,
            k: i32,
            p2: *const u8,
            l2: u64,
            m: i32,
        ) -> i32 {
            let s1 = std::slice::from_raw_parts(p1, l1 as usize);
            let s2 = std::slice::from_raw_parts(p2, l2 as usize);
            (if flag != 0 { 1000 } else { 0 }) + (s1.len() as i32) * k + (s2.len() as i32) * m
        }
        unsafe extern "C" fn fallible_cat(
            _p1: *const u8,
            l1: u64,
            _p2: *const u8,
            l2: u64,
            max_len: i32,
            out: *mut i32,
        ) -> i32 {
            let total = (l1 + l2) as i32;
            if total > max_len {
                return -2;
            }
            *out = total;
            0
        }

        let mut m = manifest();
        m.facts.functions[0].resource.as_mut().unwrap().params = vec![];
        m.facts.functions[1].resource.as_mut().unwrap().params =
            vec![ResKind::ViewText, ResKind::ViewText];
        m.facts.functions[2].resource.as_mut().unwrap().params =
            vec![ResKind::ViewText, ResKind::ViewText, ResKind::I32];
        m.facts.functions[3].resource.as_mut().unwrap().params = vec![
            ResKind::Bool,
            ResKind::ViewText,
            ResKind::I32,
            ResKind::ViewText,
            ResKind::I32,
        ];

        let admitted = m.clone().admit(&authority(&m)).unwrap();
        let mut tbl = ForeignStubTable::new(1);
        let entries = [
            ("f0_text_byte_len_v1", zero_fn as *const () as usize, 0usize),
            ("f0_text_is_ascii_v1", two_str_eq as *const () as usize, 1usize),
            ("f0_text_first_byte_v1", fallible_cat as *const () as usize, 2usize),
            ("f0_text_panic_probe_v1", spill_mix as *const () as usize, 3usize),
        ];
        for (sym, addr, idx) in entries {
            let sig = m.facts.functions[idx].resource.as_ref().unwrap();
            let decl = admitted
                .source_declarations_ref()
                .iter()
                .find(|d| d.function.symbol == sym)
                .unwrap();
            tbl.insert(ForeignStub {
                provider: decl.provider.clone(),
                symbol: decl.function.symbol.clone(),
                content_version: decl.content_version.clone(),
                generation: 1,
                callable: ForeignCallable::Dynamic(DynamicCallable {
                    addr,
                    sig_hash: resource_sig_hash(sig),
                }),
                frame: false,
            })
            .unwrap();
        }
        let decl_zero = admitted
            .source_declarations_ref()
            .iter()
            .find(|d| d.function.symbol == "f0_text_byte_len_v1")
            .unwrap();
        let decl_eq = admitted
            .source_declarations_ref()
            .iter()
            .find(|d| d.function.symbol == "f0_text_is_ascii_v1")
            .unwrap();
        let decl_fal = admitted
            .source_declarations_ref()
            .iter()
            .find(|d| d.function.symbol == "f0_text_first_byte_v1")
            .unwrap();
        let decl_mix = admitted
            .source_declarations_ref()
            .iter()
            .find(|d| d.function.symbol == "f0_text_panic_probe_v1")
            .unwrap();
        let cancel = crate::av::CancelFlag::new(false);

        assert_eq!(
            tbl.dispatch_dynamic(decl_zero, &[], &cancel).unwrap(),
            ForeignDispatch::PureI32(1303)
        );
        assert_eq!(
            tbl.dispatch_dynamic(
                decl_eq,
                &[DynamicArg::ViewText(b"auto"), DynamicArg::ViewText(b"auto")],
                &cancel
            )
            .unwrap(),
            ForeignDispatch::PureBool(true)
        );
        // Invalid UTF-8 on 2nd ViewText must reject BEFORE callee runs
        let before = tbl.callee_count();
        assert_eq!(
            tbl.dispatch_dynamic(
                decl_eq,
                &[DynamicArg::ViewText(b"ok"), DynamicArg::ViewText(&[0xFF])],
                &cancel
            )
            .unwrap_err()
            .code(),
            "foreign.utf8"
        );
        assert_eq!(tbl.callee_count(), before);

        assert_eq!(
            tbl.dispatch_dynamic(
                decl_mix,
                &[
                    DynamicArg::Bool(true),
                    DynamicArg::ViewText(b"abc"),
                    DynamicArg::I32(10),
                    DynamicArg::ViewText(b"xy"),
                    DynamicArg::I32(5),
                ],
                &cancel
            )
            .unwrap(),
            ForeignDispatch::PureI32(1040)
        );
        assert_eq!(
            tbl.dispatch_dynamic(
                decl_fal,
                &[
                    DynamicArg::ViewText(b"ab"),
                    DynamicArg::ViewText(b"cde"),
                    DynamicArg::I32(10),
                ],
                &cancel
            )
            .unwrap(),
            ForeignDispatch::Fallible(0, 5)
        );
        assert_eq!(
            tbl.dispatch_dynamic(
                decl_fal,
                &[
                    DynamicArg::ViewText(b"ab"),
                    DynamicArg::ViewText(b"cde"),
                    DynamicArg::I32(3),
                ],
                &cancel
            )
            .unwrap(),
            ForeignDispatch::Fallible(-2, 0)
        );
    }

    #[test]
    fn ffi_1b_wide_scalars_win64_fp_gp_neg_zero_void_and_invalid_char() {
        use ace_foreign_contract::resource::{ResKind, ResOut, ResourceForm, ResourceSig, RESOURCE_SIG_FORMAT};

        extern "C" fn mix_fp_gp_spill(
            a: i64,
            b: f32,
            c: u32,
            d: f64,
            e: f32,
            f: u64,
            g: f64,
        ) -> f64 {
            (a as f64) + (b as f64) + (c as f64) + d + (e as f64) + (f as f64) + g
        }
        extern "C" fn neg_zero_f32(x: f32) -> f32 {
            x
        }
        extern "C" fn add_u64_ret_i64(a: u64, b: i64) -> i64 {
            (a as i64).wrapping_add(b)
        }
        extern "C" fn bad_char() -> u32 {
            0xD800
        }
        extern "C" fn good_char(c: u32) -> u32 {
            c
        }
        static VOID_CELL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        extern "C" fn touch_void(v: u64) {
            VOID_CELL.store(v, std::sync::atomic::Ordering::SeqCst);
        }

        let wide_sig = |params: Vec<ResKind>, form: ResourceForm| ResourceSig {
            format: RESOURCE_SIG_FORMAT.into(),
            params,
            form,
            atomic: false,
            noescape: true,
            typed_peer: false,
            wide_scalars: true,
            owned_bytes: false,
            repr_c: false,
            typed_handles: false,
            structured_error: None,
            general_callbacks: false,
            typed_slices: false,
            async_completion: false,
        };
        let mut m = manifest();
        let specs: Vec<(&str, ResourceSig, usize)> = vec![
            (
                "w_mix",
                wide_sig(
                    vec![
                        ResKind::I64,
                        ResKind::F32,
                        ResKind::U32,
                        ResKind::F64,
                        ResKind::F32,
                        ResKind::U64,
                        ResKind::F64,
                    ],
                    ResourceForm::Pure { ret: ResOut::F64 },
                ),
                mix_fp_gp_spill as *const () as usize,
            ),
            (
                "w_negzero",
                wide_sig(vec![ResKind::F32], ResourceForm::Pure { ret: ResOut::F32 }),
                neg_zero_f32 as *const () as usize,
            ),
            (
                "w_u64_i64",
                wide_sig(
                    vec![ResKind::U64, ResKind::I64],
                    ResourceForm::Pure { ret: ResOut::I64 },
                ),
                add_u64_ret_i64 as *const () as usize,
            ),
            (
                "w_bad_char",
                wide_sig(vec![], ResourceForm::Pure { ret: ResOut::Char }),
                bad_char as *const () as usize,
            ),
            (
                "w_good_char",
                wide_sig(vec![ResKind::Char], ResourceForm::Pure { ret: ResOut::Char }),
                good_char as *const () as usize,
            ),
            (
                "w_void",
                wide_sig(vec![ResKind::U64], ResourceForm::Pure { ret: ResOut::Void }),
                touch_void as *const () as usize,
            ),
        ];
        m.facts.functions.clear();
        m.facts.effects.clear();
        m.declarations.clear();
        for (sym, sig, _) in &specs {
            assert!(is_dynamic_admissible(sig), "wide sig admissible: {sym}");
            m.facts.functions.push(ace_foreign_contract::FnFact {
                symbol: (*sym).into(),
                form: if matches!(sig.form, ResourceForm::Fallible { .. }) {
                    ace_foreign_contract::FnForm::Fallible {
                        ctx: None,
                        params: vec![],
                        outs: vec![ace_foreign_contract::LaneKind::I32],
                    }
                } else {
                    ace_foreign_contract::FnForm::Pure {
                        params: vec![],
                        ret: ace_foreign_contract::LaneKind::I32,
                    }
                },
                error_model: if matches!(sig.form, ResourceForm::Fallible { .. }) {
                    Some(ace_foreign_contract::ErrorModel {
                        kind: "status-i32".into(),
                        codes: vec![(-2, "fail".into())],
                    })
                } else {
                    None
                },
                completion: None,
                semantic_ref: None,
                resource: Some(sig.clone()),
            });
            m.facts.effects.push("checked".into());
            m.declarations.push(ace_foreign_contract::manual::ManualDecl {
                context_symbol: None,
                source_name: (*sym).into(),
                symbol: (*sym).into(),
            });
        }
        let admitted = m.clone().admit(&authority(&m)).expect("admit wide");
        let mut tbl = ForeignStubTable::new(1);
        for decl in admitted.source_declarations_ref() {
            let addr = specs
                .iter()
                .find(|(sym, _, _)| *sym == decl.function.symbol)
                .unwrap()
                .2;
            let sig = decl.resource().unwrap();
            tbl.insert(ForeignStub {
                provider: decl.provider.clone(),
                symbol: decl.function.symbol.clone(),
                content_version: decl.content_version.clone(),
                generation: 1,
                callable: ForeignCallable::Dynamic(DynamicCallable {
                    addr,
                    sig_hash: resource_sig_hash(sig),
                }),
                frame: false,
            })
            .unwrap();
        }
        let find = |sym: &str| {
            admitted
                .source_declarations_ref()
                .iter()
                .find(|d| d.function.symbol == sym)
                .unwrap()
        };
        let cancel = crate::av::CancelFlag::new(false);

        let mix = tbl
            .dispatch_dynamic(
                find("w_mix"),
                &[
                    DynamicArg::I64(5_000_000_000),
                    DynamicArg::F32(1.5),
                    DynamicArg::U32(u32::MAX),
                    DynamicArg::F64(2.25),
                    DynamicArg::F32(3.5),
                    DynamicArg::U64(10),
                    DynamicArg::F64(0.5),
                ],
                &cancel,
            )
            .unwrap();
        let expected_mix = 5_000_000_000.0f64 + 1.5 + (u32::MAX as f64) + 2.25 + 3.5 + 10.0 + 0.5;
        assert_eq!(mix, ForeignDispatch::PureWide(ForeignScalarValue::F64(expected_mix)));

        let nz = tbl
            .dispatch_dynamic(find("w_negzero"), &[DynamicArg::F32(-0.0)], &cancel)
            .unwrap();
        match nz {
            ForeignDispatch::PureWide(ForeignScalarValue::F32(v)) => {
                assert_eq!(v.to_bits(), (-0.0f32).to_bits());
            }
            other => panic!("expected F32 -0.0, got {other:?}"),
        }

        let wide_int = tbl
            .dispatch_dynamic(
                find("w_u64_i64"),
                &[DynamicArg::U64(5_000_000_000), DynamicArg::I64(-1)],
                &cancel,
            )
            .unwrap();
        assert_eq!(
            wide_int,
            ForeignDispatch::PureWide(ForeignScalarValue::I64(4_999_999_999))
        );

        let good_ch = tbl
            .dispatch_dynamic(find("w_good_char"), &[DynamicArg::Char('🚀' as u32)], &cancel)
            .unwrap();
        assert_eq!(
            good_ch,
            ForeignDispatch::PureWide(ForeignScalarValue::Char('🚀'))
        );

        let bad_ch = tbl.dispatch_dynamic(find("w_bad_char"), &[], &cancel);
        assert_eq!(bad_ch.unwrap_err().code(), "foreign.char");

        let vd = tbl
            .dispatch_dynamic(find("w_void"), &[DynamicArg::U64(0xCAFE_BABE)], &cancel)
            .unwrap();
        assert_eq!(vd, ForeignDispatch::PureWide(ForeignScalarValue::Unit));
        assert_eq!(VOID_CELL.load(std::sync::atomic::Ordering::SeqCst), 0xCAFE_BABE);
    }

    #[test]
    fn ffi_1c_owned_str_bytes_zero_leak_and_utf8_reject() {
        use ace_foreign_contract::resource::{ResKind, ResOut, ResourceForm, ResourceSig, RESOURCE_SIG_FORMAT};
        static ALLOCS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        static DROPS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

        unsafe extern "C" fn drop_vec_buf(ptr: *mut u8, _len: u64, cap: u64) {
            DROPS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            if !ptr.is_null() && cap > 0 {
                drop(Vec::from_raw_parts(ptr, 0, cap as usize));
            }
        }
        unsafe fn alloc_into(bytes: &[u8], out: *mut AceOwnedBuf) {
            let mut v = std::mem::ManuallyDrop::new(bytes.to_vec());
            ALLOCS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            *out = AceOwnedBuf {
                ptr: v.as_mut_ptr(),
                len: v.len() as u64,
                cap: v.capacity() as u64,
                drop_fn: Some(drop_vec_buf),
            };
        }
        unsafe extern "C" fn ret_owned_str(ptr: *const u8, len: u64, out: *mut AceOwnedBuf) {
            let s = if len == 0 { &[][..] } else { std::slice::from_raw_parts(ptr, len as usize) };
            let mut buf = b"hi:".to_vec();
            buf.extend_from_slice(s);
            alloc_into(&buf, out);
        }
        unsafe extern "C" fn ret_invalid_utf8_str(out: *mut AceOwnedBuf) {
            alloc_into(&[0xFF, 0xFE, 0x00, 0x80], out);
        }
        unsafe extern "C" fn echo_raw_bytes(ptr: *const u8, len: u64, out: *mut AceOwnedBuf) {
            let s = if len == 0 { &[][..] } else { std::slice::from_raw_parts(ptr, len as usize) };
            let mut buf = Vec::with_capacity(s.len() + 2);
            buf.push(0x00);
            buf.extend_from_slice(s);
            buf.push(0xFF);
            alloc_into(&buf, out);
        }
        unsafe extern "C" fn fallible_bytes(flag: i32, out: *mut AceOwnedBuf) -> i32 {
            if flag < 0 {
                return -2;
            }
            alloc_into(&[0x41, 0x00, 0xFE], out);
            0
        }

        let ob_sig = |params: Vec<ResKind>, form: ResourceForm| ResourceSig {
            format: RESOURCE_SIG_FORMAT.into(),
            params,
            form,
            atomic: false,
            noescape: true,
            typed_peer: false,
            wide_scalars: false,
            owned_bytes: true,
            repr_c: false,
            typed_handles: false,
            structured_error: None,
            general_callbacks: false,
            typed_slices: false,
            async_completion: false,
        };
        let mut m = manifest();
        let specs: Vec<(&str, ResourceSig, usize)> = vec![
            (
                "ob_str",
                ob_sig(vec![ResKind::ViewText], ResourceForm::Pure { ret: ResOut::OwnedStr }),
                ret_owned_str as *const () as usize,
            ),
            (
                "ob_bad_utf8",
                ob_sig(vec![], ResourceForm::Pure { ret: ResOut::OwnedStr }),
                ret_invalid_utf8_str as *const () as usize,
            ),
            (
                "ob_bytes",
                ob_sig(vec![ResKind::ViewBytes], ResourceForm::Pure { ret: ResOut::OwnedBytes }),
                echo_raw_bytes as *const () as usize,
            ),
            (
                "ob_fallible",
                ob_sig(
                    vec![ResKind::I32],
                    ResourceForm::Fallible {
                        ctx: None,
                        out: Some(ResOut::OwnedBytes),
                    },
                ),
                fallible_bytes as *const () as usize,
            ),
        ];
        m.facts.functions.clear();
        m.facts.effects.clear();
        m.declarations.clear();
        for (sym, sig, _) in &specs {
            assert!(is_dynamic_admissible(sig), "owned_bytes sig admissible: {sym}");
            m.facts.functions.push(ace_foreign_contract::FnFact {
                symbol: (*sym).into(),
                form: if matches!(sig.form, ResourceForm::Fallible { .. }) {
                    ace_foreign_contract::FnForm::Fallible {
                        ctx: None,
                        params: vec![],
                        outs: vec![ace_foreign_contract::LaneKind::I32],
                    }
                } else {
                    ace_foreign_contract::FnForm::Pure {
                        params: vec![],
                        ret: ace_foreign_contract::LaneKind::I32,
                    }
                },
                error_model: if matches!(sig.form, ResourceForm::Fallible { .. }) {
                    Some(ace_foreign_contract::ErrorModel {
                        kind: "status-i32".into(),
                        codes: vec![(-2, "fail".into())],
                    })
                } else {
                    None
                },
                completion: None,
                semantic_ref: None,
                resource: Some(sig.clone()),
            });
            m.facts.effects.push("checked".into());
            m.declarations.push(ace_foreign_contract::manual::ManualDecl {
                context_symbol: None,
                source_name: (*sym).into(),
                symbol: (*sym).into(),
            });
        }
        let authority = authority(&m);
        let admitted = m.clone().admit(&authority).unwrap();
        let mut tbl = ForeignStubTable::new(1);
        for (sym, sig, addr) in &specs {
            tbl.insert(ForeignStub::new(
                "f0_text".into(),
                (*sym).into(),
                "c".repeat(16),
                1,
                ForeignCallable::Dynamic(DynamicCallable {
                    addr: *addr,
                    sig_hash: resource_sig_hash(sig),
                }),
            ))
            .unwrap();
        }
        let find = |sym: &str| {
            admitted
                .source_declarations_ref()
                .iter()
                .find(|d| d.function.symbol == sym)
                .unwrap()
        };
        let cancel = crate::av::CancelFlag::new(false);

        let s = tbl
            .dispatch_dynamic(find("ob_str"), &[DynamicArg::ViewText("🚀".as_bytes())], &cancel)
            .unwrap();
        assert_eq!(s, ForeignDispatch::PureOwnedStr("hi:🚀".as_bytes().to_vec()));

        let raw = tbl
            .dispatch_dynamic(find("ob_bytes"), &[DynamicArg::ViewBytes(&[0x00, 0xFE, 0x80])], &cancel)
            .unwrap();
        assert_eq!(raw, ForeignDispatch::PureOwnedBytes(vec![0x00, 0x00, 0xFE, 0x80, 0xFF]));

        let ok_fal = tbl
            .dispatch_dynamic(find("ob_fallible"), &[DynamicArg::I32(1)], &cancel)
            .unwrap();
        assert_eq!(ok_fal, ForeignDispatch::FallibleOwnedBytes(0, vec![0x41, 0x00, 0xFE]));

        let err_fal = tbl
            .dispatch_dynamic(find("ob_fallible"), &[DynamicArg::I32(-1)], &cancel)
            .unwrap();
        assert_eq!(err_fal, ForeignDispatch::FallibleOwnedBytes(-2, Vec::new()));

        let bad_utf8 = tbl.dispatch_dynamic(find("ob_bad_utf8"), &[], &cancel);
        assert_eq!(bad_utf8.unwrap_err().code(), "foreign.utf8");

        assert_eq!(
            ALLOCS.load(std::sync::atomic::Ordering::SeqCst),
            4,
            "4 buffers allocated including rejected invalid UTF-8"
        );
        assert_eq!(
            DROPS.load(std::sync::atomic::Ordering::SeqCst),
            4,
            "drop_fn must run on every path including invalid UTF-8 rejection"
        );
    }

    #[test]
    fn dispatches_all_frozen_forms_and_counts_callees() {
        let (mut t, m) = table(1);
        let len = decl_of(&m, "f0_text_byte_len_v1");
        assert_eq!(
            t.dispatch_view(&len, "A\u{4E2D}\u{1F600}\0".as_bytes())
                .unwrap(),
            ForeignDispatch::PureI32(9)
        );
        assert_eq!(
            t.dispatch_view(&len, b"").unwrap(),
            ForeignDispatch::PureI32(0)
        );
        let ascii = decl_of(&m, "f0_text_is_ascii_v1");
        assert_eq!(
            t.dispatch_view(&ascii, b"abc").unwrap(),
            ForeignDispatch::PureBool(true)
        );
        assert_eq!(
            t.dispatch_view(&ascii, "中".as_bytes()).unwrap(),
            ForeignDispatch::PureBool(false)
        );
        let first = decl_of(&m, "f0_text_first_byte_v1");
        assert_eq!(
            t.dispatch_view(&first, b"Abc").unwrap(),
            ForeignDispatch::Fallible(0, 65)
        );
        assert_eq!(t.callee_count(), 5);
        assert_eq!(t.rejected_count(), 0);
    }

    #[test]
    fn rejections_happen_before_dispatch_with_callee_count_zero() {
        let (mut t, m) = table(3);
        let len = decl_of(&m, "f0_text_byte_len_v1");
        // unknown symbol
        let mut ghost = len.clone();
        ghost.function.symbol = "f0_text_ghost_v1".into();
        assert_eq!(
            t.dispatch_view(&ghost, b"x").unwrap_err().code(),
            "foreign.unknown-symbol"
        );
        // generation staleness
        let mut stale = ForeignStubTable::new(3);
        stale.entries = t.entries.clone();
        stale.bump_generation();
        assert_eq!(
            stale.dispatch_view(&len, b"x").unwrap_err().code(),
            "foreign.generation"
        );
        // invalid UTF-8 (F0 contract: bytes must be UTF-8)
        assert_eq!(
            t.dispatch_view(&len, &[0xFF, 0xFE]).unwrap_err().code(),
            "foreign.utf8"
        );
        // per-call budget: exactly at the limit passes, one over rejects
        let at_limit = vec![b'a'; MAX_CALL_BYTES];
        assert!(t.dispatch_view(&len, &at_limit).is_ok());
        let over = vec![b'a'; MAX_CALL_BYTES + 1];
        assert_eq!(
            t.dispatch_view(&len, &over).unwrap_err().code(),
            "foreign.call-bytes"
        );
        // per-run ledger: sixteen max-size calls exactly fill the run
        // budget; one more byte on a seventeenth call rejects.
        t.reset_run_bytes();
        let chunk = vec![b'a'; MAX_CALL_BYTES];
        for _ in 0..MAX_RUN_BYTES / MAX_CALL_BYTES {
            assert!(t.dispatch_view(&len, &chunk).is_ok());
        }
        assert_eq!(t.run_bytes(), MAX_RUN_BYTES);
        assert_eq!(
            t.dispatch_view(&len, b"x").unwrap_err().code(),
            "foreign.run-bytes"
        );
        // identity mismatch: same symbol, different content version
        let mut other = len.clone();
        other.content_version = "zzzz".into();
        assert_eq!(
            t.dispatch_view(&other, b"x").unwrap_err().code(),
            "foreign.signature"
        );
        // FORM (ABI) mismatch: a bool-form declaration against an i32
        // callable bound under the same symbol+content_version is a
        // signature rejection, never a mis-typed dispatch (audit #5).
        let ascii = decl_of(&m, "f0_text_is_ascii_v1");
        let mut swapped = t.entries().to_vec();
        for stub in &mut swapped {
            if stub.symbol == "f0_text_is_ascii_v1" {
                stub.callable = ForeignCallable::PureI32(len_i32);
            }
        }
        let mut wrong_form = ForeignStubTable::new(t.generation());
        wrong_form.set_entries(swapped);
        assert_eq!(
            wrong_form.dispatch_view(&ascii, b"abc").unwrap_err().code(),
            "foreign.signature"
        );
        assert_eq!(wrong_form.callee_count(), 0);
        assert_eq!(t.callee_count(), 17);
        // five rejections on THIS table: ghost, utf8, over-limit,
        // run-bytes and the signature mismatch (the generation check ran
        // on a stale copy and counts on that copy).
        assert_eq!(t.rejected_count(), 5);
    }

    #[test]
    fn provider_panic_is_an_independent_host_failure() {
        let (mut t, m) = table(1);
        let probe = decl_of(&m, "f0_text_panic_probe_v1");
        match t.dispatch_view(&probe, b"boom").unwrap_err() {
            ForeignExecError::Panic(_) => {}
            other => panic!("expected a host-failure panic, got {other:?}"),
        }
        // the panic did not unwind and the session stays usable
        assert_eq!(
            t.dispatch_view(&probe, b"calm").unwrap(),
            ForeignDispatch::PureI32(4)
        );
        // the panicked call RAN (counted) and was rejected as a failure
        assert_eq!(t.callee_count(), 2);
        assert_eq!(t.rejected_count(), 1);
    }

    #[test]
    fn ffi_2a_repr_c_struct_and_enum_dynamic_dispatch_and_boundaries() {
        use ace_foreign_contract::resource::{CFieldType, CEnumDef, CStructDef, ViewRole};

        #[repr(C)]
        #[derive(Clone, Copy)]
        struct Small3 {
            a: u8,
            b: u8,
            c: u8,
        }
        #[repr(C)]
        #[derive(Clone, Copy)]
        struct Point {
            x: i32,
            y: i32,
        }
        #[repr(C)]
        #[derive(Clone, Copy)]
        struct Rect {
            a: Point,
            b: Point,
        }
        #[repr(C)]
        #[derive(Clone, Copy)]
        struct FlagBox {
            flag: bool,
            ch: u32,
            nums: [i32; 3],
        }

        extern "C" fn sum_small3(s: Small3) -> Small3 {
            Small3 {
                a: s.a.wrapping_add(1),
                b: s.b.wrapping_add(2),
                c: s.c.wrapping_add(3),
            }
        }
        extern "C" fn add_points(a: Point, b: Point) -> Point {
            Point {
                x: a.x + b.x,
                y: a.y + b.y,
            }
        }
        extern "C" fn make_rect(p: Point, w: i32, h: i32) -> Rect {
            Rect {
                a: p,
                b: Point { x: p.x + w, y: p.y + h },
            }
        }
        extern "C" fn scale_point_ok(p: *mut Point, k: i32, out: *mut Rect) -> i32 {
            unsafe {
                (*p).x *= k;
                (*p).y *= k;
                *out = Rect {
                    a: *p,
                    b: Point { x: (*p).x + 1, y: (*p).y + 1 },
                };
            }
            0
        }
        extern "C" fn scale_point_fail(p: *mut Point, _out: *mut Point) -> i32 {
            unsafe {
                (*p).x = 9999;
            }
            -5
        }
        extern "C" fn fill_box(b: *const FlagBox, out: *mut FlagBox) -> i32 {
            unsafe {
                *out = *b;
            }
            0
        }
        extern "C" fn bad_bool_box(out: *mut FlagBox) -> i32 {
            unsafe {
                let raw = (&mut (*out).flag as *mut bool) as *mut u8;
                *raw = 2;
                (*out).ch = 'Z' as u32;
                (*out).nums = [1, 2, 3];
            }
            0
        }
        extern "C" fn bad_char_box(out: *mut FlagBox) -> i32 {
            unsafe {
                (*out).flag = true;
                (*out).ch = 0xD800;
                (*out).nums = [1, 2, 3];
            }
            0
        }
        extern "C" fn enum_step(code: i32) -> i32 {
            code + 10
        }

        let small3_def = CStructDef {
            name: "Small3".into(),
            fields: vec![
                ("a".into(), CFieldType::U8),
                ("b".into(), CFieldType::U8),
                ("c".into(), CFieldType::U8),
            ],
        };
        let point_def = CStructDef {
            name: "Point".into(),
            fields: vec![("x".into(), CFieldType::I32), ("y".into(), CFieldType::I32)],
        };
        let rect_def = CStructDef {
            name: "Rect".into(),
            fields: vec![
                ("a".into(), CFieldType::Struct(point_def.clone())),
                ("b".into(), CFieldType::Struct(point_def.clone())),
            ],
        };
        let box_def = CStructDef {
            name: "FlagBox".into(),
            fields: vec![
                ("flag".into(), CFieldType::Bool),
                ("ch".into(), CFieldType::Char),
                (
                    "nums".into(),
                    CFieldType::Array {
                        elem: Box::new(CFieldType::I32),
                        len: 3,
                    },
                ),
            ],
        };
        let enum_def = CEnumDef {
            name: "Mode".into(),
            unsigned: false,
            variants: vec![("Idle".into(), 0), ("Busy".into(), 1), ("Done".into(), 11)],
        };

        let rc_sig = |params: Vec<ResKind>, form: ResourceForm, atomic: bool| ResourceSig {
            format: RESOURCE_SIG_FORMAT.into(),
            params,
            form,
            atomic,
            noescape: true,
            typed_peer: false,
            wide_scalars: true,
            owned_bytes: false,
            repr_c: true,
            typed_handles: false,
            structured_error: None,
            general_callbacks: false,
            typed_slices: false,
            async_completion: false,
        };

        let mut m = manifest();
        let specs: Vec<(&str, ResourceSig, usize)> = vec![
            (
                "sum_small3",
                rc_sig(
                    vec![ResKind::RecVal(small3_def.clone())],
                    ResourceForm::Pure {
                        ret: ResOut::RecVal(small3_def.clone()),
                    },
                    false,
                ),
                sum_small3 as *const () as usize,
            ),
            (
                "add_points",
                rc_sig(
                    vec![
                        ResKind::RecVal(point_def.clone()),
                        ResKind::RecVal(point_def.clone()),
                    ],
                    ResourceForm::Pure {
                        ret: ResOut::RecVal(point_def.clone()),
                    },
                    false,
                ),
                add_points as *const () as usize,
            ),
            (
                "make_rect",
                rc_sig(
                    vec![ResKind::RecVal(point_def.clone()), ResKind::I32, ResKind::I32],
                    ResourceForm::Pure {
                        ret: ResOut::RecVal(rect_def.clone()),
                    },
                    false,
                ),
                make_rect as *const () as usize,
            ),
            (
                "scale_point_ok",
                rc_sig(
                    vec![
                        ResKind::RecPtr {
                            def: point_def.clone(),
                            role: ViewRole::Mut,
                        },
                        ResKind::I32,
                    ],
                    ResourceForm::Fallible {
                        ctx: None,
                        out: Some(ResOut::RecVal(rect_def.clone())),
                    },
                    true,
                ),
                scale_point_ok as *const () as usize,
            ),
            (
                "scale_point_fail",
                rc_sig(
                    vec![ResKind::RecPtr {
                        def: point_def.clone(),
                        role: ViewRole::Mut,
                    }],
                    ResourceForm::Fallible {
                        ctx: None,
                        out: Some(ResOut::RecVal(point_def.clone())),
                    },
                    true,
                ),
                scale_point_fail as *const () as usize,
            ),
            (
                "fill_box",
                rc_sig(
                    vec![ResKind::RecPtr {
                        def: box_def.clone(),
                        role: ViewRole::Const,
                    }],
                    ResourceForm::Fallible {
                        ctx: None,
                        out: Some(ResOut::RecVal(box_def.clone())),
                    },
                    false,
                ),
                fill_box as *const () as usize,
            ),
            (
                "bad_bool_box",
                rc_sig(
                    vec![],
                    ResourceForm::Fallible {
                        ctx: None,
                        out: Some(ResOut::RecVal(box_def.clone())),
                    },
                    false,
                ),
                bad_bool_box as *const () as usize,
            ),
            (
                "bad_char_box",
                rc_sig(
                    vec![],
                    ResourceForm::Fallible {
                        ctx: None,
                        out: Some(ResOut::RecVal(box_def.clone())),
                    },
                    false,
                ),
                bad_char_box as *const () as usize,
            ),
            (
                "enum_step",
                rc_sig(
                    vec![ResKind::CEnum(enum_def.clone())],
                    ResourceForm::Pure {
                        ret: ResOut::CEnum(enum_def.clone()),
                    },
                    false,
                ),
                enum_step as *const () as usize,
            ),
        ];

        m.facts.functions.clear();
        m.facts.effects.clear();
        m.declarations.clear();
        for (sym, sig, _) in &specs {
            assert!(is_dynamic_admissible(sig), "repr_c sig admissible: {sym}");
            m.facts.functions.push(FnFact {
                symbol: (*sym).into(),
                form: if matches!(sig.form, ResourceForm::Fallible { .. }) {
                    FnForm::Fallible {
                        ctx: None,
                        params: vec![],
                        outs: vec![LaneKind::I32],
                    }
                } else {
                    FnForm::Pure {
                        params: vec![],
                        ret: LaneKind::I32,
                    }
                },
                error_model: if matches!(sig.form, ResourceForm::Fallible { .. }) {
                    Some(ErrorModel {
                        kind: "status-i32".into(),
                        codes: vec![(-5, "fail".into())],
                    })
                } else {
                    None
                },
                completion: None,
                semantic_ref: None,
                resource: Some(sig.clone()),
            });
            m.facts.effects.push("checked".into());
            m.declarations.push(ace_foreign_contract::manual::ManualDecl {
                context_symbol: None,
                source_name: (*sym).into(),
                symbol: (*sym).into(),
            });
        }
        let admitted = m.clone().admit(&authority(&m)).expect("admit repr_c");
        let mut t = ForeignStubTable::new(1);
        for decl in admitted.source_declarations_ref() {
            let addr = specs
                .iter()
                .find(|(sym, _, _)| *sym == decl.function.symbol)
                .unwrap()
                .2;
            let sig = decl.resource().unwrap();
            t.insert(ForeignStub {
                provider: decl.provider.clone(),
                symbol: decl.function.symbol.clone(),
                content_version: decl.content_version.clone(),
                generation: 1,
                callable: ForeignCallable::Dynamic(DynamicCallable {
                    addr,
                    sig_hash: resource_sig_hash(sig),
                }),
                frame: false,
            })
            .unwrap();
        }
        let find = |sym: &str| {
            admitted
                .source_declarations_ref()
                .iter()
                .find(|d| d.function.symbol == sym)
                .unwrap()
        };
        let decls: Vec<&SourceDecl> = specs.iter().map(|(sym, _, _)| find(sym)).collect();

        let cancel = std::sync::atomic::AtomicBool::new(false);

        // 3B Small3 by value (indirect/sret in Win64)
        let s3 = CVal::Struct(vec![CVal::U8(10), CVal::U8(20), CVal::U8(30)]);
        let (d, muts) = t
            .dispatch_dynamic_with_muts(decls[0], &[DynamicArg::RecVal(&s3)], &cancel)
            .unwrap();
        assert!(muts.is_empty());
        assert_eq!(
            d,
            ForeignDispatch::PureRecVal(CVal::Struct(vec![
                CVal::U8(11),
                CVal::U8(22),
                CVal::U8(33)
            ]))
        );

        // 8B Point by value in GP / RAX
        let p1 = CVal::Struct(vec![CVal::I32(3), CVal::I32(4)]);
        let p2 = CVal::Struct(vec![CVal::I32(7), CVal::I32(-1)]);
        let (d, _) = t
            .dispatch_dynamic_with_muts(
                decls[1],
                &[DynamicArg::RecVal(&p1), DynamicArg::RecVal(&p2)],
                &cancel,
            )
            .unwrap();
        assert_eq!(
            d,
            ForeignDispatch::PureRecVal(CVal::Struct(vec![CVal::I32(10), CVal::I32(3)]))
        );

        // 16B Rect via leading sret + by-value args
        let (d, _) = t
            .dispatch_dynamic_with_muts(
                decls[2],
                &[
                    DynamicArg::RecVal(&p1),
                    DynamicArg::I32(100),
                    DynamicArg::I32(200),
                ],
                &cancel,
            )
            .unwrap();
        assert_eq!(
            d,
            ForeignDispatch::PureRecVal(CVal::Struct(vec![
                p1.clone(),
                CVal::Struct(vec![CVal::I32(103), CVal::I32(204)]),
            ]))
        );

        // Mut writeback on success
        let (d, muts) = t
            .dispatch_dynamic_with_muts(
                decls[3],
                &[DynamicArg::RecPtr(Some(&p1)), DynamicArg::I32(5)],
                &cancel,
            )
            .unwrap();
        assert_eq!(
            muts,
            vec![(0, CVal::Struct(vec![CVal::I32(15), CVal::I32(20)]))]
        );
        assert_eq!(
            d,
            ForeignDispatch::FallibleRecVal(
                0,
                CVal::Struct(vec![
                    CVal::Struct(vec![CVal::I32(15), CVal::I32(20)]),
                    CVal::Struct(vec![CVal::I32(16), CVal::I32(21)]),
                ])
            )
        );

        // Failure atomicity: non-zero status discards Mut mutations
        let (d, muts) = t
            .dispatch_dynamic_with_muts(decls[4], &[DynamicArg::RecPtr(Some(&p1))], &cancel)
            .unwrap();
        assert!(muts.is_empty());
        assert!(matches!(d, ForeignDispatch::FallibleRecVal(-5, _)));

        // Nested array + bool + char round-trip
        let bx = CVal::Struct(vec![
            CVal::Bool(true),
            CVal::Char('A'),
            CVal::Array(vec![CVal::I32(11), CVal::I32(22), CVal::I32(33)]),
        ]);
        let (d, _) = t
            .dispatch_dynamic_with_muts(decls[5], &[DynamicArg::RecPtr(Some(&bx))], &cancel)
            .unwrap();
        assert_eq!(d, ForeignDispatch::FallibleRecVal(0, bx));

        // Array wrong length rejected with foreign.array-len
        let bad_len_bx = CVal::Struct(vec![
            CVal::Bool(true),
            CVal::Char('A'),
            CVal::Array(vec![CVal::I32(11), CVal::I32(22)]),
        ]);
        let err = t
            .dispatch_dynamic_with_muts(decls[5], &[DynamicArg::RecPtr(Some(&bad_len_bx))], &cancel)
            .unwrap_err();
        assert_eq!(err.code(), "foreign.array-len");

        // Invalid C bool (2) -> foreign.bool
        let err = t
            .dispatch_dynamic_with_muts(decls[6], &[], &cancel)
            .unwrap_err();
        assert_eq!(err.code(), "foreign.bool");

        // Invalid C char (0xD800) -> foreign.char
        let err = t
            .dispatch_dynamic_with_muts(decls[7], &[], &cancel)
            .unwrap_err();
        assert_eq!(err.code(), "foreign.char");

        // C enum
        let (d, _) = t
            .dispatch_dynamic_with_muts(decls[8], &[DynamicArg::CEnum(1)], &cancel)
            .unwrap();
        assert_eq!(d, ForeignDispatch::PureWide(ForeignScalarValue::I32(11)));
    }

    #[test]
    fn plan1474_pre_dispatch_enum_utf8_slice_bounds_and_rollback_in_av() {
        use ace_foreign_contract::resource::{
            CEnumDef, ResKind, ResOut, ResourceForm, ResourceSig, SliceElem, StructuredReturn,
            ViewRole, RESOURCE_SIG_FORMAT,
        };
        use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
        static CALLS: AtomicU32 = AtomicU32::new(0);
        static PANIC_FLAG: AtomicU32 = AtomicU32::new(0);

        extern "C" fn enum_fn(raw: u32) -> i32 {
            CALLS.fetch_add(1, Ordering::SeqCst);
            (raw as i32) * 10
        }
        extern "C" fn utf8_fn(ptr: *const u8, len: u64) -> i32 {
            CALLS.fetch_add(1, Ordering::SeqCst);
            let _ = ptr;
            len as i32
        }
        extern "C" fn bump_fn(ptr: *mut i32, len: u64, mode: i32, out: *mut i32) -> i32 {
            CALLS.fetch_add(1, Ordering::SeqCst);
            let s = if len == 0 || ptr.is_null() {
                &mut []
            } else {
                unsafe { std::slice::from_raw_parts_mut(ptr, len as usize) }
            };
            for x in s.iter_mut() {
                *x += 1;
            }
            if mode == -7 {
                return -7;
            }
            if mode == -99 {
                PANIC_FLAG.store(1, Ordering::SeqCst);
                return -1;
            }
            let sum: i32 = s.iter().sum();
            unsafe {
                *out = sum;
            }
            0
        }

        let mode_def = CEnumDef {
            name: "Mode1474".into(),
            unsigned: false,
            variants: vec![("Sum".into(), 1), ("Weighted".into(), 2)],
        };
        let make_sig = |params: Vec<ResKind>, form: ResourceForm, slices: bool, repr_c: bool, sr| ResourceSig {
            format: RESOURCE_SIG_FORMAT.into(),
            params,
            form,
            atomic: false,
            noescape: true,
            typed_peer: false,
            wide_scalars: true,
            owned_bytes: false,
            repr_c,
            typed_handles: false,
            structured_error: sr,
            general_callbacks: false,
            typed_slices: slices,
            async_completion: false,
        };
        let specs = vec![
            (
                "enum_fn",
                make_sig(
                    vec![ResKind::CEnum(mode_def)],
                    ResourceForm::Pure { ret: ResOut::I32 },
                    false,
                    true,
                    None,
                ),
                enum_fn as *const () as usize,
            ),
            (
                "utf8_fn",
                make_sig(
                    vec![ResKind::ViewText],
                    ResourceForm::Pure { ret: ResOut::I32 },
                    false,
                    false,
                    None,
                ),
                utf8_fn as *const () as usize,
            ),
            (
                "bump_fn",
                make_sig(
                    vec![
                        ResKind::TypedSlice {
                            elem: SliceElem::I32,
                            role: ViewRole::Mut,
                        },
                        ResKind::I32,
                    ],
                    ResourceForm::Fallible {
                        ctx: None,
                        out: Some(ResOut::I32),
                    },
                    true,
                    false,
                    Some(StructuredReturn::ResultI32),
                ),
                bump_fn as *const () as usize,
            ),
        ];

        let mut m = manifest();
        m.facts.functions.clear();
        m.facts.effects.clear();
        m.declarations.clear();
        for (sym, sig, _) in &specs {
            m.facts.functions.push(FnFact {
                symbol: (*sym).into(),
                form: if matches!(sig.form, ResourceForm::Fallible { .. }) {
                    FnForm::Fallible {
                        ctx: None,
                        params: vec![],
                        outs: vec![LaneKind::I32],
                    }
                } else {
                    FnForm::Pure {
                        params: vec![],
                        ret: LaneKind::I32,
                    }
                },
                error_model: if matches!(sig.form, ResourceForm::Fallible { .. }) {
                    Some(ErrorModel {
                        kind: "status-i32".into(),
                        codes: vec![(-7, "fail".into())],
                    })
                } else {
                    None
                },
                completion: None,
                semantic_ref: None,
                resource: Some(sig.clone()),
            });
            m.facts.effects.push("checked".into());
            m.declarations.push(ace_foreign_contract::manual::ManualDecl {
                context_symbol: None,
                source_name: (*sym).into(),
                symbol: (*sym).into(),
            });
        }
        let admitted = m.clone().admit(&authority(&m)).expect("admit 1474");
        let mut t = ForeignStubTable::new(1);
        t.set_panic_flag(PANIC_FLAG.as_ptr());
        for d in admitted.source_declarations_ref() {
            let addr = specs
                .iter()
                .find(|(sym, _, _)| *sym == d.function.symbol)
                .unwrap()
                .2;
            let sig = d.resource().unwrap();
            t.insert(ForeignStub {
                provider: d.provider.clone(),
                symbol: d.function.symbol.clone(),
                content_version: d.content_version.clone(),
                generation: 1,
                callable: ForeignCallable::Dynamic(DynamicCallable {
                    addr,
                    sig_hash: resource_sig_hash(sig),
                }),
                frame: false,
            })
            .unwrap();
        }
        let find = |sym: &str| {
            admitted
                .source_declarations_ref()
                .iter()
                .find(|d| d.function.symbol == sym)
                .unwrap()
        };
        let d_enum = find("enum_fn");
        let d_utf8 = find("utf8_fn");
        let d_bump = find("bump_fn");
        let cancel = AtomicBool::new(false);

        CALLS.store(0, Ordering::SeqCst);
        PANIC_FLAG.store(0, Ordering::SeqCst);
        // Invalid CEnum rejected pre-dispatch (0 calls)
        let e_enum = t
            .dispatch_dynamic_with_muts(d_enum, &[DynamicArg::CEnum(99)], &cancel)
            .unwrap_err();
        assert_eq!(e_enum.code(), "foreign.enum");
        assert_eq!(CALLS.load(Ordering::SeqCst), 0);

        // Invalid UTF-8 rejected pre-dispatch (0 calls)
        let e_utf8 = t
            .dispatch_dynamic_with_muts(d_utf8, &[DynamicArg::ViewText(&[0xFF, 0xFE])], &cancel)
            .unwrap_err();
        assert_eq!(e_utf8.code(), "foreign.utf8");
        assert_eq!(CALLS.load(Ordering::SeqCst), 0);

        // Out-of-bounds TypedSlice rejected pre-dispatch (0 calls)
        let e_oob = t
            .dispatch_dynamic_with_muts(
                d_bump,
                &[
                    DynamicArg::TypedSlice {
                        bytes: &[],
                        len: MAX_CALL_BYTES / 4 + 1,
                        elem_size: 4,
                    },
                    DynamicArg::I32(0),
                ],
                &cancel,
            )
            .unwrap_err();
        assert_eq!(e_oob.code(), "foreign.call-bytes");
        assert_eq!(CALLS.load(Ordering::SeqCst), 0);

        // Writable [3, 5, 8]: write-then-Err(-7) commits NO mut_slices
        let mut orig_bytes = Vec::new();
        for x in [3i32, 5, 8] {
            orig_bytes.extend_from_slice(&x.to_le_bytes());
        }
        let (d_fail, muts_fail) = t
            .dispatch_dynamic_with_muts(
                d_bump,
                &[
                    DynamicArg::TypedSlice {
                        bytes: &orig_bytes,
                        len: 3,
                        elem_size: 4,
                    },
                    DynamicArg::I32(-7),
                ],
                &cancel,
            )
            .unwrap();
        assert_eq!(d_fail, ForeignDispatch::FallibleWide(-7, ForeignScalarValue::Unit));
        assert!(muts_fail.is_empty(), "Err(-7) must not commit slice writes");

        // Caught panic via exported flag -> Panic error, no commit
        let e_panic = t
            .dispatch_dynamic_with_muts(
                d_bump,
                &[
                    DynamicArg::TypedSlice {
                        bytes: &orig_bytes,
                        len: 3,
                        elem_size: 4,
                    },
                    DynamicArg::I32(-99),
                ],
                &cancel,
            )
            .unwrap_err();
        assert!(matches!(e_panic, ForeignExecError::Panic(_)), "got {e_panic:?}");

        // Subsequent valid call succeeds and commits [4, 6, 9]
        let (d_ok, muts_ok) = t
            .dispatch_dynamic_with_muts(
                d_bump,
                &[
                    DynamicArg::TypedSlice {
                        bytes: &orig_bytes,
                        len: 3,
                        elem_size: 4,
                    },
                    DynamicArg::I32(0),
                ],
                &cancel,
            )
            .unwrap();
        assert_eq!(d_ok, ForeignDispatch::FallibleWide(0, ForeignScalarValue::I32(19)));
        assert_eq!(
            muts_ok,
            vec![(
                0,
                CVal::Array(vec![CVal::I32(4), CVal::I32(6), CVal::I32(9)])
            )]
        );
    }

    #[test]
    fn ffi_2b_typed_handle_raii_option_and_result_dynamic_dispatch() {
        use ace_foreign_contract::resource::{
            CFieldType, CStructDef, OpaqueHandleDef, ResKind, ResOut, ResourceForm, ResourceSig,
            StructuredReturn, ViewRole, RESOURCE_SIG_FORMAT,
        };
        use std::sync::atomic::{AtomicI32, Ordering};
        static DROPS: AtomicI32 = AtomicI32::new(0);
        extern "C" fn test_open(fail: i32) -> i64 {
            if fail != 0 {
                0
            } else {
                0x1234_5678
            }
        }
        extern "C" fn test_drop(raw: i64) {
            if raw == 0x1234_5678 {
                DROPS.fetch_add(1, Ordering::SeqCst);
            }
        }
        extern "C" fn test_fail_with_mut(ptr: *mut i32) -> i32 {
            unsafe {
                *ptr = 777;
            }
            -9
        }
        DROPS.store(0, Ordering::SeqCst);
        let mut m = manifest();
        let h_def = OpaqueHandleDef {
            provider: m.provider.clone(),
            name: "File".into(),
            drop_symbol: Some("test_drop".into()),
            drop_returns_i32: false,
        };
        let p_def = CStructDef {
            name: "Pair".into(),
            fields: vec![("v".into(), CFieldType::I32)],
        };
        let sig_open = ResourceSig {
            format: RESOURCE_SIG_FORMAT.into(),
            params: vec![ResKind::I32],
            form: ResourceForm::Pure {
                ret: ResOut::TypedHandle(h_def),
            },
            atomic: true,
            noescape: true,
            typed_peer: false,
            wide_scalars: false,
            owned_bytes: false,
            repr_c: false,
            typed_handles: true,
            structured_error: Some(StructuredReturn::Option),
            general_callbacks: false,
            typed_slices: false,
            async_completion: false,
        };
        let sig_fail = ResourceSig {
            format: RESOURCE_SIG_FORMAT.into(),
            params: vec![ResKind::RecPtr {
                def: p_def,
                role: ViewRole::Mut,
            }],
            form: ResourceForm::Fallible {
                ctx: None,
                out: None,
            },
            atomic: true,
            noescape: true,
            typed_peer: false,
            wide_scalars: false,
            owned_bytes: false,
            repr_c: true,
            typed_handles: false,
            structured_error: Some(StructuredReturn::ResultI32),
            general_callbacks: false,
            typed_slices: false,
            async_completion: false,
        };
        assert!(is_dynamic_admissible(&sig_open));
        assert!(is_dynamic_admissible(&sig_fail));
        m.facts.functions.clear();
        m.facts.effects.clear();
        m.declarations.clear();
        let specs = [
            ("test_open", sig_open, test_open as *const () as usize),
            (
                "test_fail_with_mut",
                sig_fail,
                test_fail_with_mut as *const () as usize,
            ),
        ];
        for (sym, sig, _) in &specs {
            m.facts.functions.push(ace_foreign_contract::FnFact {
                symbol: (*sym).into(),
                form: if matches!(sig.form, ResourceForm::Fallible { .. }) {
                    ace_foreign_contract::FnForm::Fallible {
                        params: vec![ace_foreign_contract::LaneKind::I32],
                        ctx: None,
                        outs: vec![],
                    }
                } else {
                    ace_foreign_contract::FnForm::Pure {
                        params: vec![ace_foreign_contract::LaneKind::I32],
                        ret: ace_foreign_contract::LaneKind::I32,
                    }
                },
                error_model: if matches!(sig.form, ResourceForm::Fallible { .. }) {
                    Some(ace_foreign_contract::ErrorModel {
                        kind: "status-i32".into(),
                        codes: vec![(-9, "fail".into())],
                    })
                } else {
                    None
                },
                completion: None,
                semantic_ref: None,
                resource: Some(sig.clone()),
            });
            m.facts.effects.push("checked".into());
            m.declarations.push(ace_foreign_contract::manual::ManualDecl {
                context_symbol: None,
                source_name: (*sym).into(),
                symbol: (*sym).into(),
            });
        }
        let admitted = m.clone().admit(&authority(&m)).expect("admit");
        let mut t = ForeignStubTable::new(1);
        t.register_symbol(&m.provider, "test_drop", test_drop as *const () as usize);
        for decl in admitted.source_declarations_ref() {
            let addr = specs
                .iter()
                .find(|(s, _, _)| *s == decl.function.symbol)
                .unwrap()
                .2;
            let sig = decl.resource().unwrap();
            t.insert(ForeignStub {
                provider: decl.provider.clone(),
                symbol: decl.function.symbol.clone(),
                content_version: decl.content_version.clone(),
                generation: 1,
                callable: ForeignCallable::Dynamic(DynamicCallable {
                    addr,
                    sig_hash: resource_sig_hash(sig),
                }),
                frame: false,
            })
            .unwrap();
        }
        let decl_open = admitted
            .source_declarations_ref()
            .iter()
            .find(|d| d.function.symbol == "test_open")
            .unwrap();
        let decl_fail = admitted
            .source_declarations_ref()
            .iter()
            .find(|d| d.function.symbol == "test_fail_with_mut")
            .unwrap();
        let cancel = std::sync::atomic::AtomicBool::new(false);
        let (d0, _) = t
            .dispatch_dynamic_with_muts(decl_open, &[DynamicArg::I32(0)], &cancel)
            .unwrap();
        assert_eq!(d0, ForeignDispatch::PureTypedHandle(0x1234_5678));
        let (d1, _) = t
            .dispatch_dynamic_with_muts(decl_open, &[DynamicArg::I32(1)], &cancel)
            .unwrap();
        assert_eq!(d1, ForeignDispatch::PureTypedHandle(0));
        let pv = CVal::Struct(vec![CVal::I32(10)]);
        let (d_err, muts) = t
            .dispatch_dynamic_with_muts(decl_fail, &[DynamicArg::RecPtr(Some(&pv))], &cancel)
            .unwrap();
        assert_eq!(d_err, ForeignDispatch::FallibleVoid(-9));
        assert!(muts.is_empty(), "error branch must roll back mut writebacks");
        let drop_ptr = t.symbol_addr(&m.provider, "test_drop").unwrap();
        let cell = crate::contract::ExternalCell {
            provider: m.provider.clone(),
            kind: 0,
            token: 0x1234_5678,
            drop_hook: Some(std::rc::Rc::new(move || unsafe {
                let f: extern "C" fn(i64) = std::mem::transmute(drop_ptr);
                f(0x1234_5678);
            })),
        };
        drop(cell);
        assert_eq!(DROPS.load(Ordering::SeqCst), 1);
    }

    impl ForeignExecError {
        fn code(&self) -> &'static str {
            match self {
                ForeignExecError::Reject(r) => r.code,
                ForeignExecError::Panic(_) => "foreign.panic",
                ForeignExecError::Cancelled => "foreign.cancelled",
                ForeignExecError::Wall => "foreign.wall",
            }
        }
    }

    #[test]
    fn typed_slice_raw_ptr_and_async_dispatch_roundtrip_and_cancel() {
        use ace_foreign_contract::manual::ManualDecl;
        use ace_foreign_contract::resource::{
            ResKind, ResOut, ResourceForm, ResourceSig, SliceElem, StructuredReturn, ViewRole,
            ASYNC_FFI_CAP, RESOURCE_CAP, RESOURCE_SIG_FORMAT, UNSAFE_RAW_PTR_CAP,
        };
        use std::sync::atomic::{AtomicU8, Ordering};
        use std::sync::Arc;

        extern "C" fn scale_and_sum(
            src_ptr: *const f32,
            src_len: u64,
            dst_ptr: *mut i32,
            dst_len: u64,
            bias_ptr: u64,
            fail: i32,
            out_sum: *mut i32,
        ) -> i32 {
            let bias = if bias_ptr != 0 {
                unsafe { *(bias_ptr as *const i32) }
            } else {
                0
            };
            let src = unsafe { std::slice::from_raw_parts(src_ptr, src_len as usize) };
            let dst = unsafe { std::slice::from_raw_parts_mut(dst_ptr, dst_len as usize) };
            let mut sum = bias;
            for (i, d) in dst.iter_mut().enumerate() {
                let inc = src.get(i).copied().unwrap_or(0.0) as i32;
                *d += inc + bias;
                sum += *d;
            }
            if fail != 0 {
                return fail;
            }
            unsafe { *out_sum = sum };
            0
        }

        static SUBMIT_PANIC: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        static LATE_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        extern "C" fn async_worker(
            val: i32,
            delay_ms: i32,
            done: unsafe extern "C" fn(u64, i32, i64),
            ctx: u64,
            cancel_ptr: *const u8,
        ) -> i32 {
            if val == -1 || val == -2 {
                SUBMIT_PANIC.store(1, Ordering::SeqCst);
                if val == -2 {
                    // Successful submission, but the export also reported a panic.
                    LATE_ID.store(ctx, Ordering::SeqCst);
                    return 0;
                }
                return 7;
            }
            let cancel_addr = cancel_ptr as usize;
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(delay_ms.max(0) as u64));
                let _cancelled = if cancel_addr == 0 {
                    false
                } else {
                    unsafe { (*(cancel_addr as *const AtomicU8)).load(Ordering::SeqCst) != 0 }
                };
                unsafe { done(ctx, 0, (val * 2) as i64) };
            });
            0
        }

        let sig_slice = ResourceSig {
            format: RESOURCE_SIG_FORMAT.into(),
            params: vec![
                ResKind::TypedSlice {
                    elem: SliceElem::F32,
                    role: ViewRole::Const,
                },
                ResKind::TypedSlice {
                    elem: SliceElem::I32,
                    role: ViewRole::Mut,
                },
                ResKind::RawPtr {
                    elem: SliceElem::I32,
                    mutable: false,
                },
                ResKind::I32,
            ],
            form: ResourceForm::Fallible {
                ctx: None,
                out: Some(ResOut::I32),
            },
            atomic: false,
            noescape: true,
            typed_peer: false,
            wide_scalars: false,
            owned_bytes: false,
            repr_c: false,
            typed_handles: false,
            structured_error: Some(StructuredReturn::ResultI32),
            general_callbacks: false,
            typed_slices: true,
            async_completion: false,
        };
        let sig_async = ResourceSig {
            format: RESOURCE_SIG_FORMAT.into(),
            params: vec![ResKind::I32, ResKind::I32],
            form: ResourceForm::Pure { ret: ResOut::I32 },
            atomic: false,
            noescape: true,
            typed_peer: false,
            wide_scalars: false,
            owned_bytes: false,
            repr_c: false,
            typed_handles: false,
            structured_error: None,
            general_callbacks: false,
            typed_slices: false,
            async_completion: true,
        };
        assert!(is_dynamic_admissible(&sig_slice));
        assert!(is_dynamic_admissible(&sig_async));

        let mut m = manifest();
        m.facts.capabilities = vec![
            ace_foreign_contract::manual::SOURCE_CAP.into(),
            RESOURCE_CAP.into(),
            UNSAFE_RAW_PTR_CAP.into(),
            ASYNC_FFI_CAP.into(),
        ];
        m.facts.functions = vec![
            FnFact {
                symbol: "scale_and_sum".into(),
                form: FnForm::Fallible {
                    ctx: None,
                    params: vec![],
                    outs: vec![LaneKind::I32],
                },
                error_model: Some(ErrorModel {
                    kind: "status-i32".into(),
                    codes: vec![(-7, "fail".into())],
                }),
                completion: None,
                semantic_ref: None,
                resource: Some(sig_slice),
            },
            FnFact {
                symbol: "async_worker".into(),
                form: FnForm::Pure {
                    params: vec![LaneKind::I32, LaneKind::I32],
                    ret: LaneKind::I32,
                },
                error_model: None,
                completion: None,
                semantic_ref: None,
                resource: Some(sig_async),
            },
        ];
        m.facts.effects = vec!["checked".into()];
        m.declarations = vec![
            ManualDecl {
                context_symbol: None,
                source_name: "scale_and_sum".into(),
                symbol: "scale_and_sum".into(),
            },
            ManualDecl {
                context_symbol: None,
                source_name: "async_worker".into(),
                symbol: "async_worker".into(),
            },
        ];
        let admitted = m.clone().admit(&authority(&m)).expect("admit");
        let decls = admitted.source_declarations_ref();
        let decl_slice = decls
            .iter()
            .find(|d| d.function.symbol == "scale_and_sum")
            .unwrap();
        let decl_async = decls
            .iter()
            .find(|d| d.function.symbol == "async_worker")
            .unwrap();

        let mut table = ForeignStubTable::new(1);
        for (decl, addr) in [
            (decl_slice, scale_and_sum as *const () as usize),
            (decl_async, async_worker as *const () as usize),
        ] {
            table
                .insert(ForeignStub {
                    provider: decl.provider.clone(),
                    symbol: decl.function.symbol.clone(),
                    content_version: decl.content_version.clone(),
                    generation: 1,
                    callable: ForeignCallable::Dynamic(DynamicCallable {
                        addr,
                        sig_hash: resource_sig_hash(decl.resource().unwrap()),
                    }),
                    frame: false,
                })
                .unwrap();
        }

        let mut bias: i32 = 3;
        let src_bytes: Vec<u8> = [1.0f32, 2.0f32]
            .into_iter()
            .flat_map(f32::to_le_bytes)
            .collect();
        let dst_bytes: Vec<u8> = [10i32, 20i32]
            .into_iter()
            .flat_map(i32::to_le_bytes)
            .collect();

        let cancel = crate::av::CancelFlag::new(false);
        let (disp, muts) = table
            .dispatch_dynamic_with_muts(
                decl_slice,
                &[
                    DynamicArg::TypedSlice {
                        bytes: &src_bytes,
                        len: 2,
                        elem_size: 4,
                    },
                    DynamicArg::TypedSlice {
                        bytes: &dst_bytes,
                        len: 2,
                        elem_size: 4,
                    },
                    DynamicArg::RawPtr((&mut bias as *mut i32) as usize as u64),
                    DynamicArg::I32(0),
                ],
                &cancel,
            )
            .unwrap();
        assert_eq!(disp, ForeignDispatch::Fallible(0, 42));
        assert_eq!(
            muts,
            vec![(1, CVal::Array(vec![CVal::I32(14), CVal::I32(25)]))]
        );

        let (disp_err, muts_err) = table
            .dispatch_dynamic_with_muts(
                decl_slice,
                &[
                    DynamicArg::TypedSlice {
                        bytes: &src_bytes,
                        len: 2,
                        elem_size: 4,
                    },
                    DynamicArg::TypedSlice {
                        bytes: &dst_bytes,
                        len: 2,
                        elem_size: 4,
                    },
                    DynamicArg::RawPtr((&mut bias as *mut i32) as usize as u64),
                    DynamicArg::I32(-7),
                ],
                &cancel,
            )
            .unwrap();
        assert_eq!(disp_err, ForeignDispatch::Fallible(-7, 0));
        assert!(muts_err.is_empty());

        let ports = table.completion_ports.clone();
        table.set_panic_flag(SUBMIT_PANIC.as_ptr());
        let base_ports = ports.live_port_count();
        let base_slots = async_wait_registry_len(&ports);
        for val in [-1, -2].into_iter().cycle().take(64) {
            let failed = table.dispatch_dynamic_with_muts(
                decl_async,
                &[DynamicArg::I32(val), DynamicArg::I32(0)],
                &cancel,
            );
            assert!(matches!(failed, Err(ForeignExecError::Panic(_))));
            if val == -2 {
                let id = LATE_ID.swap(0, Ordering::SeqCst);
                let waiter = {
                    let reg = async_wait_registry().lock().unwrap();
                    Arc::downgrade(&reg.slots.get(&id).expect("accepted flag still pinned").waiter)
                };
                assert_eq!(waiter.upgrade().unwrap().cancel_flag.load(Ordering::Acquire), 1);
                unsafe { async_done_trampoline(id, 0, 11) };
                assert!(waiter.upgrade().is_none());
                unsafe { async_done_trampoline(id, 0, 12) };
            }
            assert_eq!(ports.live_port_count(), base_ports);
            assert_eq!(async_wait_registry_len(&ports), base_slots);
        }
        // The same table must still deliver a later ordinary call.
        let (disp_async, _) = table
            .dispatch_dynamic_with_muts(
                decl_async,
                &[DynamicArg::I32(21), DynamicArg::I32(2)],
                &cancel,
            )
            .unwrap();
        assert_eq!(disp_async, ForeignDispatch::PureI32(42));

        ports.enable_observation();
        let waiter_cancel = Arc::new(crate::av::CancelFlag::new(false));
        let trigger = waiter_cancel.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(5));
            trigger.store(true, Ordering::SeqCst);
        });
        let canceled_res = table.dispatch_dynamic_with_muts(
            decl_async,
            &[DynamicArg::I32(99), DynamicArg::I32(40)],
            &waiter_cancel,
        );
        assert_eq!(canceled_res, Err(ForeignExecError::Cancelled));
        std::thread::sleep(std::time::Duration::from_millis(60));
        let events = ports.take_events();
        assert!(
            events
                .iter()
                .any(|e| matches!(e, ace_foreign_contract::PortEvent::Cancelled { .. })),
            "expected Cancelled port event, got {events:?}"
        );
        assert!(
            events
                .iter()
                .any(|e| matches!(e, ace_foreign_contract::PortEvent::LateDropped { .. })),
            "expected LateDropped port event after cancel, got {events:?}"
        );
    }

    #[test]
    fn async_wait_cancel_flag_survives_cancel_until_late_completion() {
        use std::sync::{atomic::Ordering, Arc};

        let ports = Arc::new(CompletionPorts::new(1));
        let base_len = async_wait_registry_len(&ports);
        ports.enable_observation();
        let base_ports = ports.live_port_count();
        let (slot_id, port, waiter) = register_async_wait(&ports, "p1311.async.op").unwrap();
        assert_eq!(async_wait_registry_len(&ports), base_len + 1);
        assert_eq!(ports.live_port_count(), base_ports + 1);
        let cancel_ptr = (&waiter.cancel_flag as *const std::sync::atomic::AtomicU8) as usize;

        // Simulate waiter timeout/cancellation: drop waiter handle on caller side
        // while keeping registry entry alive so worker polling `cancel_ptr` stays sound.
        waiter.cancel_flag.store(1, Ordering::SeqCst);
        ports.cancel(port);
        drop(waiter);

        // Slot remains registered until worker fires `async_done_trampoline`.
        assert_eq!(async_wait_registry_len(&ports), base_len + 1);
        assert_eq!(
            ports.live_port_count(),
            base_ports + 1,
            "cancelled port stays observable until the late external callback"
        );
        let observed = unsafe { &*(cancel_ptr as *const std::sync::atomic::AtomicU8) }
            .load(Ordering::Acquire);
        assert_eq!(observed, 1);

        unsafe { async_done_trampoline(slot_id, 0, 777) };
        assert_eq!(async_wait_registry_len(&ports), base_len);
        assert_eq!(
            ports.live_port_count(),
            base_ports,
            "last external callback must reclaim the released port tombstone"
        );
        let events = ports.take_events();
        assert!(
            events
                .iter()
                .any(|e| matches!(e, ace_foreign_contract::PortEvent::LateDropped { .. })),
            "expected LateDropped after late trampoline completion, got {events:?}"
        );
    }

    #[test]
    fn async_wait_submit_rejection_releases_registry_and_port_once() {
        use std::sync::Arc;

        let ports = Arc::new(CompletionPorts::new(1));
        let base_len = async_wait_registry_len(&ports);
        ports.enable_observation();
        let base_ports = ports.live_port_count();
        let (slot_id, port, waiter) = register_async_wait(&ports, "p1374.async.reject").unwrap();
        assert_eq!(async_wait_registry_len(&ports), base_len + 1);
        assert_eq!(ports.live_port_count(), base_ports + 1);

        // A clean submit rejection transfers no callback context to the
        // provider, so the caller owns both the registry entry and the port.
        reject_async_submit(slot_id, &ports, port, &waiter);
        assert_eq!(waiter.cancel_flag.load(std::sync::atomic::Ordering::Acquire), 1);
        unsafe { async_done_trampoline(slot_id, 0, 777) };
        assert_eq!(async_wait_registry_len(&ports), base_len);
        assert_eq!(ports.live_port_count(), base_ports);
        assert_eq!(
            ports.take_events(),
            vec![
                ace_foreign_contract::PortEvent::Registered {
                    port,
                    symbol: "p1374.async.reject".into(),
                },
                ace_foreign_contract::PortEvent::Cancelled { port },
                ace_foreign_contract::PortEvent::Released { port },
            ],
            "submit rejection must reclaim without publishing"
        );
    }

    #[test]
    fn async_wait_scope_pre_submit_cancelled_and_expired_zero_external_calls() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static CALLS: AtomicUsize = AtomicUsize::new(0);
        extern "C" fn submit_never(
            _x: i32,
            _done: extern "C" fn(u64, i32, i64),
            _id: u64,
            _flag: *const u8,
        ) -> i32 {
            CALLS.fetch_add(1, Ordering::SeqCst);
            0
        }
        CALLS.store(0, Ordering::SeqCst);
        let mut table = ForeignStubTable::new(1);
        let sig = ace_foreign_contract::resource::ResourceSig {
            format: ace_foreign_contract::resource::RESOURCE_SIG_FORMAT.into(),
            params: vec![ace_foreign_contract::resource::ResKind::I32],
            form: ace_foreign_contract::resource::ResourceForm::Pure {
                ret: ace_foreign_contract::resource::ResOut::I32,
            },
            atomic: false,
            noescape: true,
            typed_peer: false,
            wide_scalars: false,
            owned_bytes: false,
            repr_c: false,
            typed_handles: false,
            structured_error: None,
            general_callbacks: false,
            typed_slices: false,
            async_completion: true,
        };
        let decl = ace_foreign_contract::manual::SourceDecl {
            name: "never_op".into(),
            provider: "p1480".into(),
            logical: "p1480/never_op".into(),
            content_version: "1".into(),
            review_id: "r1480".into(),
            header_digest: "h".into(),
            physical_table_digest: "p".into(),
            context_symbol: None,
            function: ace_foreign_contract::FnFact {
                completion: None,
                symbol: "submit_never".into(),
                form: ace_foreign_contract::FnForm::Pure {
                    params: vec![],
                    ret: ace_foreign_contract::LaneKind::I32,
                },
                error_model: None,
                semantic_ref: None,
                resource: Some(sig.clone()),
            },
            effects: vec![],
            capabilities: vec!["foreign.async".into()],
        };
        table
            .insert(ForeignStub {
                provider: "p1480".into(),
                symbol: "submit_never".into(),
                content_version: "1".into(),
                generation: 1,
                callable: ForeignCallable::Dynamic(DynamicCallable {
                    addr: submit_never as *const () as usize,
                    sig_hash: resource_sig_hash(&sig),
                }),
                frame: false,
            })
            .unwrap();
        let scopes = table.async_scopes();
        let cancel = crate::av::CancelFlag::new(false);

        // 1. Pre-submit cancelled scope -> 0 external calls, Cancelled (-18)
        let h_can = scopes.enter(0, 1, -18, 5000);
        assert!(h_can > 0);
        let r1 = table.dispatch_dynamic(&decl, &[DynamicArg::I32(1)], &cancel);
        assert_eq!(r1, Err(ForeignExecError::Cancelled));
        assert_eq!(scopes.last_status(), -18);
        assert_eq!(CALLS.load(Ordering::SeqCst), 0);
        assert_eq!(table.callee_count(), 0);
        assert_eq!(scopes.exit(h_can), 0);

        // 2. Zero deadline (pre-expired) -> 0 external calls, Wall (-11)
        let h_zero = scopes.enter(0, 0, 0, 0);
        assert!(h_zero > 0);
        let r2 = table.dispatch_dynamic(&decl, &[DynamicArg::I32(2)], &cancel);
        assert_eq!(r2, Err(ForeignExecError::Wall));
        assert_eq!(scopes.last_status(), -11);
        assert_eq!(CALLS.load(Ordering::SeqCst), 0);
        assert_eq!(table.callee_count(), 0);
        assert_eq!(scopes.exit(h_zero), 0);
        assert_eq!(scopes.live_scope_count(), 0);
    }

    #[test]
    fn async_wait_scope_parent_deadline_sibling_isolation_and_inflight_cancel() {
        use std::sync::atomic::{AtomicI32, AtomicU64, AtomicUsize, Ordering};
        static ACCEPTED: AtomicUsize = AtomicUsize::new(0);
        static PENDING_ID: AtomicU64 = AtomicU64::new(0);
        static PENDING_DONE: AtomicUsize = AtomicUsize::new(0);
        static PENDING_FLAG: AtomicUsize = AtomicUsize::new(0);
        static LAST_SEEN_CANCEL: AtomicI32 = AtomicI32::new(-1);

        extern "C" fn submit_gated(
            mode: i32,
            done: extern "C" fn(u64, i32, i64),
            id: u64,
            flag: *const u8,
        ) -> i32 {
            if mode == 1 {
                done(id, 0, 45);
                return 0;
            }
            PENDING_DONE.store(done as usize, Ordering::Release);
            PENDING_FLAG.store(flag as usize, Ordering::Release);
            PENDING_ID.store(id, Ordering::Release);
            ACCEPTED.fetch_add(1, Ordering::SeqCst);
            0
        }

        fn release_pending(val: i64) -> i32 {
            let id = PENDING_ID.swap(0, Ordering::SeqCst);
            assert_ne!(id, 0);
            let flag_ptr =
                PENDING_FLAG.load(Ordering::Acquire) as *const std::sync::atomic::AtomicU8;
            let seen = unsafe { (*flag_ptr).load(Ordering::Acquire) } as i32;
            LAST_SEEN_CANCEL.store(seen, Ordering::SeqCst);
            let done: extern "C" fn(u64, i32, i64) =
                unsafe { std::mem::transmute(PENDING_DONE.load(Ordering::Acquire)) };
            done(id, 0, val);
            // Second duplicate call must be safely ignored.
            done(id, 0, val + 1);
            seen
        }

        ACCEPTED.store(0, Ordering::SeqCst);
        let mut table = ForeignStubTable::new(1);
        let ports = table.completion_ports();
        let base_slots = async_wait_registry_len(&ports);
        let base_ports = ports.live_port_count();
        let sig = ace_foreign_contract::resource::ResourceSig {
            format: ace_foreign_contract::resource::RESOURCE_SIG_FORMAT.into(),
            params: vec![ace_foreign_contract::resource::ResKind::I32],
            form: ace_foreign_contract::resource::ResourceForm::Pure {
                ret: ace_foreign_contract::resource::ResOut::I32,
            },
            atomic: false,
            noescape: true,
            typed_peer: false,
            wide_scalars: false,
            owned_bytes: false,
            repr_c: false,
            typed_handles: false,
            structured_error: None,
            general_callbacks: false,
            typed_slices: false,
            async_completion: true,
        };
        let decl = ace_foreign_contract::manual::SourceDecl {
            name: "gated_op".into(),
            provider: "p1480".into(),
            logical: "p1480/gated_op".into(),
            content_version: "1".into(),
            review_id: "r1480".into(),
            header_digest: "h".into(),
            physical_table_digest: "p".into(),
            context_symbol: None,
            function: ace_foreign_contract::FnFact {
                completion: None,
                symbol: "submit_gated".into(),
                form: ace_foreign_contract::FnForm::Pure {
                    params: vec![],
                    ret: ace_foreign_contract::LaneKind::I32,
                },
                error_model: None,
                semantic_ref: None,
                resource: Some(sig.clone()),
            },
            effects: vec![],
            capabilities: vec!["foreign.async".into()],
        };
        table
            .insert(ForeignStub {
                provider: "p1480".into(),
                symbol: "submit_gated".into(),
                content_version: "1".into(),
                generation: 1,
                callable: ForeignCallable::Dynamic(DynamicCallable {
                    addr: submit_gated as *const () as usize,
                    sig_hash: resource_sig_hash(&sig),
                }),
                frame: false,
            })
            .unwrap();

        let scopes = table.async_scopes();
        let cancel = crate::av::CancelFlag::new(false);

        // 1. Parent earlier deadline (15ms) overrides child longer deadline (5000ms).
        let parent = scopes.enter(0, 0, 0, 15);
        let child = scopes.enter(parent, 0, 0, 5000);
        let t0 = std::time::Instant::now();
        let r_parent_dl = table.dispatch_dynamic(&decl, &[DynamicArg::I32(2)], &cancel);
        assert_eq!(r_parent_dl, Err(ForeignExecError::Wall));
        assert!(t0.elapsed() >= std::time::Duration::from_millis(14));
        assert!(t0.elapsed() < std::time::Duration::from_secs(2));
        assert_eq!(scopes.last_status(), -11);
        // Slot stays alive until external late completion; cancel byte must be 1.
        assert_eq!(async_wait_registry_len(&ports), base_slots + 1);
        assert_eq!(release_pending(999), 1);
        assert_eq!(async_wait_registry_len(&ports), base_slots);
        assert_eq!(ports.live_port_count(), base_ports);
        assert_eq!(scopes.exit(child), 0);
        assert_eq!(scopes.exit(parent), 0);

        // 2. Sibling isolation: cancelling sibling A leaves sibling B active (returns 45).
        let root = scopes.enter(0, 0, 0, 2_000_000_000); // Huge deadline never truncates negative!
        let sib_a = scopes.enter(root, 0, 0, 5000);
        assert_eq!(scopes.cancel(sib_a, -77), 0);
        assert_eq!(
            table.dispatch_dynamic(&decl, &[DynamicArg::I32(1)], &cancel),
            Err(ForeignExecError::Cancelled)
        );
        assert_eq!(scopes.last_status(), -77);
        assert_eq!(scopes.exit(sib_a), 0);
        let sib_b = scopes.enter(root, 0, 0, 5000);
        assert_eq!(
            table
                .dispatch_dynamic(&decl, &[DynamicArg::I32(1)], &cancel)
                .unwrap(),
            ForeignDispatch::PureI32(45)
        );
        assert_eq!(scopes.last_status(), 0);
        assert_eq!(scopes.exit(sib_b), 0);

        // 3. In-flight independent cancellation via parent handle after observing accepted & waiting.
        let child_inflight = scopes.enter(root, 0, 0, 5000);
        let before_acc = ACCEPTED.load(Ordering::SeqCst);
        let scopes_bg = scopes.clone();
        let canceller = std::thread::spawn(move || {
            let start = std::time::Instant::now();
            while ACCEPTED.load(Ordering::SeqCst) == before_acc {
                assert!(start.elapsed() < std::time::Duration::from_secs(2));
                std::thread::yield_now();
            }
            // Cancel the PARENT handle to prove cascade reaches in-flight child!
            assert_eq!(scopes_bg.cancel(root, -18), 0);
        });
        let ct0 = std::time::Instant::now();
        let r_inf = table.dispatch_dynamic(&decl, &[DynamicArg::I32(2)], &cancel);
        canceller.join().unwrap();
        assert_eq!(r_inf, Err(ForeignExecError::Cancelled));
        assert!(ct0.elapsed() < std::time::Duration::from_secs(2));
        assert_eq!(scopes.last_status(), -18);
        assert_eq!(async_wait_registry_len(&ports), base_slots + 1);
        assert_eq!(release_pending(999), 1);
        assert_eq!(async_wait_registry_len(&ports), base_slots);
        assert_eq!(ports.live_port_count(), base_ports);
        assert_eq!(scopes.exit(child_inflight), 0);
        assert_eq!(scopes.exit(root), 0);
        assert_eq!(scopes.live_scope_count(), 0);
    }

    #[test]
    fn async_wait_scope_complete_before_cancel_wins() {
        let ports = std::sync::Arc::new(CompletionPorts::new(1));
        ports.enable_observation();
        let (slot_id, port, waiter) = register_async_wait(&ports, "p1480.complete_wins").unwrap();
        let scopes = AsyncScopeTable::new();
        let h = scopes.enter(0, 0, 0, 5000);
        assert!(scopes.bind_waiter(&ports, port, &waiter).is_ok());

        // Provider completes BEFORE cancel arrives.
        unsafe { async_done_trampoline(slot_id, 0, 42) };
        // Subsequent cancel must NOT erase the published value!
        assert_eq!(scopes.cancel(h, -18), 0);
        let guard = waiter.result.lock().unwrap();
        assert_eq!(*guard, Some((0, 42)));
        drop(guard);
        scopes.unbind_waiter(port, 0);
        assert_eq!(scopes.last_status(), 0);
        assert_eq!(scopes.exit(h), 0);
        assert_eq!(scopes.live_scope_count(), 0);
        assert_eq!(async_wait_registry_len(&ports), 0);
        assert_eq!(ports.live_port_count(), 0);
    }
}

#[cfg(test)]
mod frame_wire_1129_tests {
    //! PLAN-1129: the two wire versions of the tag frame as the AV admission
    //! sees them (the generated shim decoder accepts the same bytes).
    use super::validate_frame_wire;

    /// The one sample table both implementations of the frame grammar are
    /// tested against. `auto-bindgen` keeps it next to the shim decoder.
    mod samples {
        include!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../crates/auto-bindgen/src/frame_wire_samples.rs"
        ));
    }

    const V1: &str = "p967.frame/1\n";
    const V2: &str = "p967.frame/2\n";
    const V3: &str = "p967.frame/3\n";

    /// PLAN-1137: `/3` is the `/2` vocabulary over a receiver-less frame.
    #[test]
    fn version_three_admits_the_two_slot_protocol_frame() {
        ok(V3, "r n 0\n\np 2\no 1\n7\no 1\n9\nk 1\n2\nopt 3\nsub\n");
        ok(
            V3,
            "r n 0\n\np 2\nd 5\n0 0 0\nf 5\n0 0 0\nk 1\n2\nopt 3\nsub\n",
        );
        ok(V3, &positional("t", "F:2.5"));
        bad(V3, &positional("x", "1\n1"), "unknown tag");
        bad(
            V3,
            &positional("d", "2097152 0 0"),
            "typed float word is out of range",
        );
    }

    fn ok(version: &str, body: &str) {
        assert_eq!(
            validate_frame_wire(format!("{version}{body}").as_bytes()),
            Ok(()),
            "{version:?}{body:?} must be admitted"
        );
    }

    fn bad(version: &str, body: &str, reason: &'static str) {
        assert_eq!(
            validate_frame_wire(format!("{version}{body}").as_bytes()),
            Err(reason),
            "{version:?}{body:?}"
        );
    }

    /// A positional value with an exact length header.
    fn positional(tag: &str, payload: &str) -> String {
        format!("r n 0\n\np 1\n{tag} {}\n{payload}\nk 0\n", payload.len())
    }

    #[test]
    fn version_one_keeps_exactly_its_five_tags() {
        ok(V1, "r n 0\n\np 0\nk 0\n");
        ok(V1, "r o 1\n7\np 0\nk 0\n");
        ok(V1, &positional("t", "F:2.5"));
        ok(V1, "r n 0\n\np 0\nk 2\n2\nxli 1\n5\n1\nyi 1\n6\n");
        for tag in ["d", "f"] {
            bad(V1, &positional(tag, "0 0 0"), "unknown tag");
        }
        bad(V1, "r d 5\n0 0 0\np 0\nk 0\n", "unknown tag");
        bad(V1, "r n 0\n\np 0\nk 1\n1\nxf 5\n0 0 0\n", "unknown tag");
    }

    #[test]
    fn version_two_admits_typed_floats_in_every_value_slot() {
        ok(V2, "r n 0\n\np 0\nk 0\n");
        ok(V2, "r n 0\n\np 2\nt 0\n\nd 5\n0 0 0\nk 0\n");
        ok(V2, "r d 23\n2097151 2097151 4194303\np 0\nk 0\n");
        // the keyword `x` carries the f32 pattern of -0.0
        ok(V2, "r n 0\n\np 0\nk 1\n1\nxf 7\n0 512 0\n");
        // the version-1 tags and rules are unchanged inside a version-2 frame
        ok(V2, &positional("t", "F:2.5"));
        ok(V2, "r n 0\n\np 1\ni 2\n42\nk 0\n");
        bad(V2, "r x 1\n1\np 0\nk 0\n", "unknown tag");
        bad(V2, "r n 0\n\np 9\nk 0\n", "count over the frame cap");
        bad(
            V2,
            &format!("{}garbage", positional("d", "0 0 0")),
            "trailing bytes after the frame",
        );
    }

    #[test]
    fn a_typed_float_payload_is_three_bounded_decimals() {
        for payload in ["0 0 0", "0 0 1", "0 1 0", "2097151 2097151 4194303"] {
            ok(V2, &positional("d", payload));
        }
        for payload in ["0 0 0", "0 0 1", "0 1 0"] {
            ok(V2, &positional("f", payload));
        }
        let reason = "typed float payload is not `<w2> <w1> <w0>`";
        for payload in ["0", "0 0", "0 0 0 0", "0 0 0 "] {
            bad(V2, &positional("d", payload), reason);
            bad(V2, &positional("f", payload), reason);
        }
        for payload in ["0 -1 0", "0 +1 0", "0 0 0x1", "0 1.5 0", "0 0 ٣"] {
            for tag in ["d", "f"] {
                bad(
                    V2,
                    &positional(tag, payload),
                    "typed float word is not a decimal",
                );
            }
        }
        for payload in [
            "",             // a missing word is an empty one
            "0  0",         // so is a doubled separator
            "2097152 0 0",  // w2 carries 21 bits
            "0 2097152 0",  // so does w1
            "0 0 4194304",  // w0 carries 22
            "12345678 0 0", // at most seven digits
        ] {
            for tag in ["d", "f"] {
                bad(
                    V2,
                    &positional(tag, payload),
                    "typed float word is out of range",
                );
            }
        }
    }

    /// An f32 is its 32-bit pattern alone (review R-05 of PLAN-1129): the
    /// three words still bound each part, but the 32 bits above the pattern
    /// must be zero. One f32 value has exactly one encoding, in every slot.
    #[test]
    fn an_f32_payload_is_canonical_or_rejected() {
        // +0.0, -0.0, the quiet NaN of an f32, 0x7F7FFFFF and its low bits
        for payload in [
            "0 0 0",
            "0 512 0",
            "0 1023 4194303",
            "0 509 4194303",
            "0 0 4194303",
        ] {
            ok(V2, &positional("f", payload));
        }
        // the same value (+0.0) spelled with any upper bit set is refused
        const OVER: &str = "typed float f payload exceeds 32 bits";
        for payload in [
            "0 1024 0",    // bit 32
            "0 1048576 0", // bit 42
            "1 0 0",       // bit 43
            "2097151 0 0", // bits 43..63
            "0 2097151 0", // bits 22..42
            "2097151 2097151 4194303",
        ] {
            bad(V2, &positional("f", payload), OVER);
            bad(
                V2,
                &format!("r f {}\n{payload}\np 0\nk 0\n", payload.len()),
                OVER,
            );
            bad(
                V2,
                &format!("r n 0\n\np 0\nk 1\n1\nxf {}\n{payload}\n", payload.len()),
                OVER,
            );
        }
        // an f64 keeps its whole 64-bit pattern
        ok(V2, &positional("d", "2097151 2097151 4194303"));
    }

    #[test]
    fn an_unknown_wire_version_is_rejected_before_its_body() {
        for header in ["p967.frame/4\n", "p967.frame/12\n", "p967.frame/\n", ""] {
            bad(header, "r n 0\n\np 0\nk 0\n", "bad magic/version header");
        }
    }

    #[test]
    fn the_admission_judges_the_shared_wire_samples_as_recorded() {
        // PLAN-1129 review R-10: the admission is judged by the shared
        // sample table — the same frames, with the same verdicts, that the
        // shim decoder's test runs through the decoder (`auto-bindgen`). It
        // used to be tested against its own samples alone.
        let rows = samples::all_samples();
        assert!(rows.len() > 500, "{} samples", rows.len());
        let (mut accepted, mut refused) = (0, 0);
        for (frame, verdict) in &rows {
            let got = validate_frame_wire(frame.as_bytes());
            match verdict {
                samples::Verdict::Accept => assert_eq!(got, Ok(()), "{frame:?}"),
                samples::Verdict::Reject(reason) => assert_eq!(got, Err(*reason), "{frame:?}"),
                samples::Verdict::Rejected => assert!(got.is_err(), "{frame:?}"),
            }
            if got.is_ok() {
                accepted += 1;
            } else {
                refused += 1;
            }
        }
        assert!(
            accepted > 200 && refused > 200,
            "accepted {accepted}, refused {refused}"
        );
    }

    /// The canonical spelling of a pattern is admitted for both widths: the
    /// batch the generated rows are built from, walked directly.
    #[test]
    fn the_canonical_spelling_of_every_generated_pattern_is_admitted() {
        for bits in samples::patterns() {
            ok(V2, &samples::positional("d", &samples::canonical(bits)));
            let low = bits & 0xFFFF_FFFF;
            ok(V2, &samples::positional("f", &samples::canonical(low)));
        }
    }
}
