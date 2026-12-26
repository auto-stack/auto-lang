//! PLAN-939 CA-D3: the controlled RESOURCE projection of the foreign
//! contract (source declarations only — the typed peer keeps riding the
//! 937 typed bridge and the 797 descriptor3 directly).
//!
//! Scope frozen by T-01/T-02 (plan §5.1/§5.8): the resource forms a
//! CHECKED SOURCE declaration may spell are exactly
//!
//! * `ViewText`   — borrowed UTF-8 text view `{const uint8_t *ptr, u64 len}`
//!                  (source `str` view argument; len is a BYTE count);
//! * `Rec`        — view of a NOMINAL record whose public closure is
//!                  naturally aligned scalar fields, with role
//!                  Const/Mut/Out (source record argument; Mut needs the
//!                  `.mut` call-site borrow, Out is a caller slot the
//!                  provider commits only on success);
//! * `Handle`     — opaque provider-owned handle (physical `int64_t`;
//!                  source `int` via CHECKED i64<->i32 conversion — an
//!                  out-of-range value is a named rejection, never a
//!                  truncation);
//! * `Callback`   — synchronous per-call callback
//!                  `long long (*)(long long ctx, long long item)`
//!                  (source `fn(int,int)->int` thin trampoline; wide
//!                  typed callbacks stay on the 797 typed path);
//! * scalar `I32`/`Bool` lanes as in 938.
//!
//! Wide i64/u64/f64 PARAMS and public List/Variant/f32 shapes are NOT
//! spellable here (named rejection, plan §1 non-goals). The physical
//! projection below rides descriptor3-expressible `ParamKind` forms; the
//! 797 descriptor itself is never modified by this projection.
//!
//! This module is a pure model: validation and projection only.

use serde::{Deserialize, Serialize};

/// Resource-signature codec identity (strict, versioned).
pub const RESOURCE_SIG_FORMAT: &str = "autoabi.contract.resource-sig/1";

/// Capability required to declare/call any resource entry (938's
/// `foreign.scalar` stays required for the scalar lanes).
pub const RESOURCE_CAP: &str = "foreign.resource";

/// FFI-2C capability required when an auto-imported C or Rust declaration
/// exposes raw pointers (`*const T` / `*mut T` / `void*` / `T*`) or `unsafe fn`.
pub const UNSAFE_RAW_PTR_CAP: &str = "foreign.unsafe-raw-ptr";

/// FFI-3A (`PLAN-1309`): capability required when a foreign declaration accepts
/// a storable/cross-thread callback (`CallbackMode::Storable`).
pub const STORABLE_CALLBACK_CAP: &str = "foreign.storable-callback";

/// FFI-3B (`PLAN-1310`): capability required when a foreign declaration uses
/// non-blocking async completion ports (`ResourceSig::async_completion = true`).
pub const ASYNC_FFI_CAP: &str = "foreign.async";

/// View/ownership role of a record parameter (mirrors descriptor3
/// `ViewRole`; spelled here so this crate stays backend-free).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ViewRole {
    Const,
    Mut,
    Out,
}

impl ViewRole {
    pub fn spell(self) -> &'static str {
        match self {
            ViewRole::Const => "const",
            ViewRole::Mut => "mut",
            ViewRole::Out => "out",
        }
    }
}

/// Public record-closure field lanes: the natural-align scalar set the
/// 797 profile admits in a record layout. SOURCE declarations are
/// restricted to `I32`/`Bool` fields (the checked source record domain);
/// wider fields are typed-peer-only (plan §5.1 record row).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FieldKind {
    I32,
    Bool,
    Char,
    U32,
    I64,
    U64,
    F64,
}

impl FieldKind {
    pub fn spell(self) -> &'static str {
        match self {
            FieldKind::I32 => "i32",
            FieldKind::Bool => "bool",
            FieldKind::Char => "char",
            FieldKind::U32 => "u32",
            FieldKind::I64 => "i64",
            FieldKind::U64 => "u64",
            FieldKind::F64 => "f64",
        }
    }
    /// Size/alignment (bytes) under the frozen natural-align packing.
    pub fn size_align(self) -> (u32, u32) {
        match self {
            FieldKind::Bool | FieldKind::I32 | FieldKind::U32 | FieldKind::Char => (4, 4),
            FieldKind::I64 | FieldKind::U64 | FieldKind::F64 => (8, 8),
        }
    }
    pub fn source_ok(self) -> bool {
        matches!(self, FieldKind::I32 | FieldKind::Bool)
    }
}

/// PLAN-1306 (`FFI-2A`): C/Rust `#[repr(C)]` field types supported across the FFI boundary.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum CFieldType {
    I8,
    U8,
    I16,
    U16,
    I32,
    U32,
    I64,
    U64,
    F32,
    F64,
    Bool,
    Char,
    RawPtr,
    CStr,
    CEnum {
        name: String,
        #[serde(default)]
        unsigned: bool,
    },
    Struct(CStructDef),
    Array {
        elem: Box<CFieldType>,
        len: u32,
    },
}

/// PLAN-1306 (`FFI-2A`): Nominal `#[repr(C)]` struct definition for zero-copy FFI interop.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CStructDef {
    pub name: String,
    pub fields: Vec<(String, CFieldType)>,
}

/// Computed Windows x64 MSVC `#[repr(C)]` struct layout.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CStructLayout {
    pub size: u32,
    pub align: u32,
    pub field_offsets: Vec<u32>,
}

/// Nominal `#[repr(i32)]` / `#[repr(u32)]` C enum or bitflags definition.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CEnumDef {
    pub name: String,
    #[serde(default)]
    pub unsigned: bool,
    pub variants: Vec<(String, i64)>,
}

/// Returns true iff Windows x64 ABI passes/returns a struct of `size` bytes by value in a GP register.
pub fn win64_is_register_sized(size: u32) -> bool {
    matches!(size, 1 | 2 | 4 | 8)
}

fn align_up_u32(val: u32, align: u32) -> Result<u32, String> {
    let rem = val % align;
    if rem == 0 {
        Ok(val)
    } else {
        val.checked_add(align - rem)
            .ok_or_else(|| "cstruct size overflow".to_string())
    }
}

impl CFieldType {
    pub fn spell(&self) -> String {
        match self {
            CFieldType::I8 => "i8".into(),
            CFieldType::U8 => "u8".into(),
            CFieldType::I16 => "i16".into(),
            CFieldType::U16 => "u16".into(),
            CFieldType::I32 => "i32".into(),
            CFieldType::U32 => "u32".into(),
            CFieldType::I64 => "i64".into(),
            CFieldType::U64 => "u64".into(),
            CFieldType::F32 => "f32".into(),
            CFieldType::F64 => "f64".into(),
            CFieldType::Bool => "bool".into(),
            CFieldType::Char => "char".into(),
            CFieldType::RawPtr => "rawptr".into(),
            CFieldType::CStr => "cstr".into(),
            CFieldType::CEnum { name, .. } => format!("enum:{name}"),
            CFieldType::Struct(s) => format!("struct:{}", s.name),
            CFieldType::Array { elem, len } => format!("[{};{}]", elem.spell(), len),
        }
    }

    pub fn validate(&self, depth: usize) -> Result<(), String> {
        if depth > 16 {
            return Err("cstruct nesting depth exceeds 16".into());
        }
        match self {
            CFieldType::I8
            | CFieldType::U8
            | CFieldType::I16
            | CFieldType::U16
            | CFieldType::I32
            | CFieldType::U32
            | CFieldType::I64
            | CFieldType::U64
            | CFieldType::F32
            | CFieldType::F64
            | CFieldType::Bool
            | CFieldType::Char
            | CFieldType::RawPtr
            | CFieldType::CStr => Ok(()),
            CFieldType::CEnum { name, .. } => {
                if !ident(name) {
                    return Err(format!("cenum field type `{name}` must be an identifier"));
                }
                Ok(())
            }
            CFieldType::Struct(s) => s.validate_depth(depth + 1),
            CFieldType::Array { elem, len } => {
                if *len == 0 || *len > 1024 {
                    return Err(format!(
                        "carray length {len} outside supported bounds 1..=1024"
                    ));
                }
                elem.validate(depth + 1)
            }
        }
    }

    pub fn size_align(&self) -> Result<(u32, u32), String> {
        match self {
            CFieldType::I8 | CFieldType::U8 | CFieldType::Bool => Ok((1, 1)),
            CFieldType::I16 | CFieldType::U16 => Ok((2, 2)),
            CFieldType::I32
            | CFieldType::U32
            | CFieldType::F32
            | CFieldType::Char
            | CFieldType::CEnum { .. } => Ok((4, 4)),
            CFieldType::I64 | CFieldType::U64 | CFieldType::F64 | CFieldType::RawPtr | CFieldType::CStr => {
                Ok((8, 8))
            }
            CFieldType::Struct(s) => {
                let l = s.layout()?;
                Ok((l.size, l.align))
            }
            CFieldType::Array { elem, len } => {
                if *len == 0 || *len > 1024 {
                    return Err(format!("carray length {len} outside 1..=1024"));
                }
                let (es, ea) = elem.size_align()?;
                let sz = es
                    .checked_mul(*len)
                    .ok_or_else(|| "carray size overflow".to_string())?;
                if sz > 65536 {
                    return Err(format!("carray size {sz} exceeds 65536"));
                }
                Ok((sz, ea))
            }
        }
    }

    pub fn contains_raw_ptr(&self) -> bool {
        match self {
            CFieldType::RawPtr => true,
            CFieldType::Struct(s) => s.contains_raw_ptr(),
            CFieldType::Array { elem, .. } => elem.contains_raw_ptr(),
            _ => false,
        }
    }

    pub fn contains_cstr(&self) -> bool {
        match self {
            CFieldType::CStr => true,
            CFieldType::Struct(s) => s.contains_cstr(),
            CFieldType::Array { elem, .. } => elem.contains_cstr(),
            _ => false,
        }
    }
}

impl CStructDef {
    pub fn contains_raw_ptr(&self) -> bool {
        self.fields.iter().any(|(_, ft)| ft.contains_raw_ptr())
    }

    pub fn contains_cstr(&self) -> bool {
        self.fields.iter().any(|(_, ft)| ft.contains_cstr())
    }

    pub fn validate(&self) -> Result<(), String> {
        self.validate_depth(0)
    }

    fn validate_depth(&self, depth: usize) -> Result<(), String> {
        if depth > 16 {
            return Err(format!("cstruct `{}` nesting depth exceeds 16", self.name));
        }
        if !ident(&self.name) {
            return Err(format!("cstruct name `{}` must be an identifier", self.name));
        }
        if self.fields.is_empty() {
            return Err(format!("cstruct `{}` must declare at least one field", self.name));
        }
        let mut names = std::collections::BTreeSet::new();
        for (fname, fty) in &self.fields {
            if !ident(fname) {
                return Err(format!(
                    "cstruct `{}` field `{fname}` must be an identifier",
                    self.name
                ));
            }
            if !names.insert(fname.as_str()) {
                return Err(format!(
                    "cstruct `{}` duplicate field `{fname}`",
                    self.name
                ));
            }
            fty.validate(depth + 1)?;
        }
        let l = self.layout()?;
        if l.size > 65536 {
            return Err(format!(
                "cstruct `{}` size {} exceeds 65536 bytes",
                self.name, l.size
            ));
        }
        Ok(())
    }

    pub fn layout(&self) -> Result<CStructLayout, String> {
        if self.fields.is_empty() {
            return Err(format!("cstruct `{}` has no fields", self.name));
        }
        let mut off: u32 = 0;
        let mut max_align: u32 = 1;
        let mut field_offsets = Vec::with_capacity(self.fields.len());
        for (_, fty) in &self.fields {
            let (fsize, falign) = fty.size_align()?;
            off = align_up_u32(off, falign)?;
            field_offsets.push(off);
            off = off
                .checked_add(fsize)
                .ok_or_else(|| "cstruct size overflow".to_string())?;
            max_align = max_align.max(falign);
        }
        let size = align_up_u32(off, max_align)?;
        Ok(CStructLayout {
            size,
            align: max_align,
            field_offsets,
        })
    }
}

impl CEnumDef {
    pub fn validate(&self) -> Result<(), String> {
        if !ident(&self.name) {
            return Err(format!("cenum `{}` must be an identifier", self.name));
        }
        if self.variants.is_empty() {
            return Err(format!("cenum `{}` must declare at least one variant", self.name));
        }
        let mut seen = std::collections::BTreeSet::new();
        for (vname, val) in &self.variants {
            if !ident(vname) {
                return Err(format!("cenum `{}` variant `{vname}` must be an identifier", self.name));
            }
            if !seen.insert(vname.as_str()) {
                return Err(format!("cenum `{}` duplicate variant `{vname}`", self.name));
            }
            if self.unsigned {
                if u32::try_from(*val).is_err() {
                    return Err(format!(
                        "unsigned cenum `{}`::{vname} value {val} out of u32 range",
                        self.name
                    ));
                }
            } else if i32::try_from(*val).is_err() {
                return Err(format!(
                    "signed cenum `{}`::{vname} value {val} out of i32 range",
                    self.name
                ));
            }
        }
        Ok(())
    }

    /// PLAN-1474: checks whether a raw 32-bit discriminant is admissible for
    /// this enum declaration. Signed enums require an exact declared variant;
    /// unsigned enums accept declared variants or bitwise flag combinations
    /// composed solely from declared variant bits.
    pub fn is_valid_raw(&self, raw: u32) -> bool {
        if self.unsigned {
            if self.variants.iter().any(|(_, v)| *v as u32 == raw) {
                return true;
            }
            let mask = self
                .variants
                .iter()
                .fold(0u32, |acc, (_, v)| acc | (*v as u32));
            raw != 0 && (raw & !mask) == 0
        } else {
            let signed = i64::from(raw as i32);
            self.variants.iter().any(|(_, v)| *v == signed)
        }
    }
}

/// PLAN-1309 (`FFI-3A`): typed value kinds permitted in a general foreign
/// callback signature (`ResKind::GeneralCallback`).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum CallbackVal {
    I32,
    U32,
    I64,
    U64,
    F32,
    F64,
    Bool,
    Char,
    ViewText,
    ViewBytes,
    RawPtr,
    Void,
}

impl CallbackVal {
    pub fn spell(&self) -> &'static str {
        match self {
            CallbackVal::I32 => "i32",
            CallbackVal::U32 => "u32",
            CallbackVal::I64 => "i64",
            CallbackVal::U64 => "u64",
            CallbackVal::F32 => "f32",
            CallbackVal::F64 => "f64",
            CallbackVal::Bool => "bool",
            CallbackVal::Char => "char",
            CallbackVal::ViewText => "str",
            CallbackVal::ViewBytes => "bytes",
            CallbackVal::RawPtr => "ptr",
            CallbackVal::Void => "void",
        }
    }

    pub fn phys_slots(&self) -> usize {
        match self {
            CallbackVal::ViewText | CallbackVal::ViewBytes => 2,
            CallbackVal::Void => 0,
            _ => 1,
        }
    }
}

/// PLAN-1309 (`FFI-3A`): callback lifetime mode.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CallbackMode {
    #[default]
    Sync,
    Storable,
}

/// PLAN-1309 (`FFI-3A`): full C-ABI signature for a general foreign callback
/// with optional explicit `userdata` slot index and lifetime mode.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CallbackSig {
    pub params: Vec<CallbackVal>,
    pub ret: CallbackVal,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub userdata_pos: Option<usize>,
    #[serde(default)]
    pub mode: CallbackMode,
}

impl CallbackSig {
    pub fn userdata_phys_slot(&self) -> Option<usize> {
        let pos = self.userdata_pos?;
        if pos > self.params.len() {
            return None;
        }
        Some(self.params[..pos].iter().map(|p| p.phys_slots()).sum())
    }

    pub fn phys_param_slots(&self) -> usize {
        let base: usize = self.params.iter().map(|p| p.phys_slots()).sum();
        base + usize::from(self.userdata_pos.is_some())
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.params.len() > 12 {
            return Err("callback signature supports at most 12 logical parameters".into());
        }
        for (i, p) in self.params.iter().enumerate() {
            if matches!(p, CallbackVal::Void) {
                return Err(format!("callback param[{i}] cannot be void"));
            }
        }
        if matches!(self.ret, CallbackVal::ViewText | CallbackVal::ViewBytes) {
            return Err(format!(
                "callback return `{}` cannot borrow view bytes/str across boundary",
                self.ret.spell()
            ));
        }
        if let Some(pos) = self.userdata_pos {
            if pos > self.params.len() {
                return Err(format!(
                    "callback userdata_pos {pos} exceeds param count {}",
                    self.params.len()
                ));
            }
        }
        if self.phys_param_slots() > 12 {
            return Err(format!(
                "callback physical C slot count {} exceeds 12",
                self.phys_param_slots()
            ));
        }
        Ok(())
    }

    pub fn spell(&self) -> String {
        let mut parts: Vec<String> = self.params.iter().map(|p| p.spell().to_string()).collect();
        if let Some(pos) = self.userdata_pos {
            let idx = pos.min(parts.len());
            parts.insert(idx, "ud".into());
        }
        let mode_tag = match self.mode {
            CallbackMode::Sync => "sync",
            CallbackMode::Storable => "storable",
        };
        format!(
            "gencb[{mode_tag}]({})->{}",
            parts.join(","),
            self.ret.spell()
        )
    }
}

/// PLAN-1310 (`FFI-3B`): Element types admissible for contiguous `&[T]`/`&mut [T]`
/// typed slice views and controlled `Ptr<T>` raw pointers.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum SliceElem {
    I8,
    U8,
    I16,
    U16,
    I32,
    U32,
    I64,
    U64,
    F32,
    F64,
    Bool,
    Char,
    Rec(CStructDef),
}

impl SliceElem {
    pub fn elem_layout(&self) -> Result<(u32, u32), String> {
        match self {
            SliceElem::I8 | SliceElem::U8 | SliceElem::Bool => Ok((1, 1)),
            SliceElem::I16 | SliceElem::U16 => Ok((2, 2)),
            SliceElem::I32 | SliceElem::U32 | SliceElem::F32 | SliceElem::Char => Ok((4, 4)),
            SliceElem::I64 | SliceElem::U64 | SliceElem::F64 => Ok((8, 8)),
            SliceElem::Rec(def) => {
                let l = def.layout()?;
                Ok((l.size, l.align))
            }
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if let SliceElem::Rec(def) = self {
            def.validate()?;
        }
        let (sz, _) = self.elem_layout()?;
        if sz == 0 {
            return Err("slice element size cannot be zero".into());
        }
        Ok(())
    }

    /// PLAN-1474: compute the checked byte length for `elem_len` elements of
    /// this slice element type, enforcing element-unit multiplication and a
    /// strict `max_bytes` upper bound.
    pub fn checked_byte_len(&self, elem_len: usize, max_bytes: usize) -> Result<usize, String> {
        let (sz, _) = self.elem_layout()?;
        let sz = sz as usize;
        if sz == 0 {
            return Err("slice element size cannot be zero".into());
        }
        let bytes = elem_len.checked_mul(sz).ok_or_else(|| {
            format!("typed slice byte length overflow: elem_len={elem_len} elem_size={sz}")
        })?;
        if bytes > max_bytes {
            return Err(format!(
                "typed slice byte length {bytes} exceeds budget {max_bytes} (elem_len={elem_len}, elem_size={sz})"
            ));
        }
        Ok(bytes)
    }

    /// PLAN-1474: validate pointer alignment, non-null invariant for non-empty
    /// views, element length unit, and byte capacity bound before crossing ABI.
    pub fn validate_view(
        &self,
        ptr_addr: usize,
        elem_len: usize,
        max_bytes: usize,
    ) -> Result<usize, String> {
        let (_, align) = self.elem_layout()?;
        let align = align as usize;
        let bytes = self.checked_byte_len(elem_len, max_bytes)?;
        if elem_len > 0 {
            if ptr_addr == 0 {
                return Err(format!(
                    "non-empty typed slice (elem_len={elem_len}) has null pointer"
                ));
            }
            if !align.is_power_of_two() || (ptr_addr & (align - 1)) != 0 {
                return Err(format!(
                    "typed slice pointer 0x{ptr_addr:x} is not aligned to {align} bytes"
                ));
            }
        }
        Ok(bytes)
    }

    pub fn spell(&self) -> String {
        match self {
            SliceElem::I8 => "i8".into(),
            SliceElem::U8 => "u8".into(),
            SliceElem::I16 => "i16".into(),
            SliceElem::U16 => "u16".into(),
            SliceElem::I32 => "i32".into(),
            SliceElem::U32 => "u32".into(),
            SliceElem::I64 => "i64".into(),
            SliceElem::U64 => "u64".into(),
            SliceElem::F32 => "f32".into(),
            SliceElem::F64 => "f64".into(),
            SliceElem::Bool => "bool".into(),
            SliceElem::Char => "char".into(),
            SliceElem::Rec(def) => format!("rec:{}", def.name),
        }
    }

    pub fn c_type_name(&self) -> String {
        match self {
            SliceElem::I8 => "int8_t".into(),
            SliceElem::U8 => "uint8_t".into(),
            SliceElem::I16 => "int16_t".into(),
            SliceElem::U16 => "uint16_t".into(),
            SliceElem::I32 => "int32_t".into(),
            SliceElem::U32 => "uint32_t".into(),
            SliceElem::I64 => "int64_t".into(),
            SliceElem::U64 => "uint64_t".into(),
            SliceElem::F32 => "float".into(),
            SliceElem::F64 => "double".into(),
            SliceElem::Bool => "uint8_t".into(),
            SliceElem::Char => "uint32_t".into(),
            SliceElem::Rec(def) => def.name.clone(),
        }
    }
}

/// One resource-declaration parameter kind. The `spell()` forms are the
/// canonical signature tokens (comparison key between two sigs).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum ResKind {
    I32,
    U32,
    I64,
    U64,
    F32,
    F64,
    Bool,
    Char,
    /// Borrowed UTF-8 text view (byte length; NUL is data, not a
    /// terminator; encoding validated before any call).
    ViewText,
    /// PLAN-1305 (`FFI-1C`): checked borrowed raw binary byte view
    /// `{const uint8_t *ptr, u64 len}` (`&[u8]` in Rust,
    /// `const ace_byte_t* data, uint64_t len` in C; arbitrary 0x00 and
    /// non-UTF-8 bytes permitted, `List<u8>` in Auto).
    ViewBytes,
    /// PLAN-1064 T-FRAME: checked writable byte output borrow `{uint8_t *dst, u64 cap}`
    /// (`&mut [u8]` in Rust, `uint8_t* dst, uint64_t cap` in C; noescape,
    /// host-pinned across the call, only `0 <= n <= cap` published).
    OutBytes,
    /// PLAN-939 S07 typed-peer-only lane: borrowed view of an i64
    /// ELEMENT array `{const int64_t *p, u64 n}` — n counts ELEMENTS,
    /// never bytes (descriptor3 `ParamKind::BufViewI64`). Element-size
    /// multiplication is checked before any access; existing i32 list
    /// memory is never reinterpreted as i64 elements.
    BufViewI64,
    /// View of nominal record `rec` with role.
    Rec {
        rec: String,
        #[serde(default)]
        fields: Vec<(String, FieldKind)>,
        role: ViewRole,
    },
    /// PLAN-1306 (`FFI-2A`): `#[repr(C)]` struct passed by value (GP reg if <=8B pow2, else indirect ptr).
    RecVal(CStructDef),
    /// PLAN-1306 (`FFI-2A`): `#[repr(C)]` struct passed by pointer (`const`/`mut`/`out`).
    RecPtr {
        def: CStructDef,
        role: ViewRole,
    },
    /// PLAN-1306 (`FFI-2A`): C `enum` / bitflags (`i32` or `u32`).
    CEnum(CEnumDef),
    /// PLAN-1307 (`FFI-2B`): nominal typed opaque handle with optional RAII deleter.
    TypedHandle {
        def: OpaqueHandleDef,
        #[serde(default)]
        consume: bool,
    },
    /// Opaque handle owned by `provider` (physical i64).
    Handle {
        provider: String,
    },
    /// Synchronous per-call callback `(ctx, item) -> value`
    /// (physical `long long (*)(long long, long long)`); `ctx: false`
    /// spells the ctx-less callback form.
    Callback {
        #[serde(default)]
        ctx: bool,
    },
    /// PLAN-1309 (`FFI-3A`): general typed closure/userdata callback with
    /// arbitrary supported scalar/view signature and `Sync | Storable` mode.
    GeneralCallback(CallbackSig),
    /// PLAN-1310 (`FFI-3B`): typed contiguous element slice view `&[T]` / `&mut [T]`
    /// passed as 2 physical Win64 args `(ptr, elem_len)`.
    TypedSlice {
        elem: SliceElem,
        role: ViewRole,
    },
    /// PLAN-1310 (`FFI-3B`): explicit raw element pointer (`*const T` / `*mut T` / `Ptr<T>`),
    /// gated behind `UNSAFE_RAW_PTR_CAP`.
    RawPtr {
        elem: SliceElem,
        #[serde(default)]
        mutable: bool,
    },
}

impl ResKind {
    pub fn spell(&self) -> String {
        match self {
            ResKind::I32 => "i32".into(),
            ResKind::U32 => "u32".into(),
            ResKind::I64 => "i64".into(),
            ResKind::U64 => "u64".into(),
            ResKind::F32 => "f32".into(),
            ResKind::F64 => "f64".into(),
            ResKind::Bool => "bool".into(),
            ResKind::Char => "char".into(),
            ResKind::ViewText => "view str".into(),
            ResKind::ViewBytes => "view bytes".into(),
            ResKind::OutBytes => "out bytes".into(),
            ResKind::BufViewI64 => "view i64s".into(),
            ResKind::Rec { rec, role, .. } => format!("{rec}.{}", role.spell()),
            ResKind::RecVal(def) => format!("recval:{}", def.name),
            ResKind::RecPtr { def, role } => format!("recptr:{}.{}", def.name, role.spell()),
            ResKind::CEnum(def) => format!("enum:{}", def.name),
            ResKind::TypedHandle { def, consume } => format!(
                "handle:{}.{}{}",
                def.provider,
                def.name,
                if *consume { ".consume" } else { "" }
            ),
            ResKind::Handle { provider } => format!("handle:{provider}"),
            ResKind::Callback { ctx } => {
                format!("callback:{}", if *ctx { "ctx" } else { "noctx" })
            }
            ResKind::GeneralCallback(cb) => cb.spell(),
            ResKind::TypedSlice { elem, role } => format!("slice:{}.{}", elem.spell(), role.spell()),
            ResKind::RawPtr { elem, mutable } => format!(
                "rawptr:{}{}",
                if *mutable { "mut." } else { "const." },
                elem.spell()
            ),
        }
    }
    /// Number of PHYSICAL argument positions this kind occupies in the
    /// Windows-x64 call (view = ptr+len pair; the callback itself is one
    /// fnptr lane — its ctx seed travels as the NEXT i32 param, projected
    /// to the adjacent i64 ctx lane).
    pub fn phys_args(&self) -> usize {
        match self {
            ResKind::I32
            | ResKind::U32
            | ResKind::I64
            | ResKind::U64
            | ResKind::F32
            | ResKind::F64
            | ResKind::Bool
            | ResKind::Char
            | ResKind::Rec { .. }
            | ResKind::RecVal(_)
            | ResKind::RecPtr { .. }
            | ResKind::CEnum(_)
            | ResKind::TypedHandle { .. }
            | ResKind::Handle { .. }
            | ResKind::RawPtr { .. } => 1,
            ResKind::ViewText
            | ResKind::ViewBytes
            | ResKind::OutBytes
            | ResKind::BufViewI64
            | ResKind::TypedSlice { .. } => 2,
            ResKind::Callback { .. } => 1,
            ResKind::GeneralCallback(cb) => {
                if cb.userdata_pos.is_some() {
                    2
                } else {
                    1
                }
            }
        }
    }
    pub fn is_rec_role(&self, role: ViewRole) -> bool {
        matches!(
            self,
            ResKind::Rec { role: r, .. } | ResKind::RecPtr { role: r, .. } if *r == role
        )
    }
}

/// PLAN-1307 (`FFI-2B`): nominal opaque handle metadata for compile-time
/// type safety and automatic RAII scope-exit destruction.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpaqueHandleDef {
    pub name: String,
    pub provider: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drop_symbol: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub drop_returns_i32: bool,
}

impl OpaqueHandleDef {
    pub fn validate(&self) -> Result<(), String> {
        if !ident(&self.name) {
            return Err(format!(
                "opaque handle name '{}' must be an identifier",
                self.name
            ));
        }
        if !ident(&self.provider) {
            return Err(format!(
                "opaque handle '{}' provider '{}' must be an identifier",
                self.name, self.provider
            ));
        }
        if let Some(ds) = &self.drop_symbol {
            if ds.is_empty()
                || ds.contains(char::is_whitespace)
                || !ds
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.'))
            {
                return Err(format!(
                    "opaque handle '{}' drop_symbol '{}' is invalid",
                    self.name, ds
                ));
            }
        }
        Ok(())
    }
}

/// PLAN-1307 (`FFI-2B`): structured error return mapping (`Result<T, i32>` or `Option<T>`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum StructuredReturn {
    ResultI32,
    Option,
}

impl StructuredReturn {
    pub fn spell(self) -> &'static str {
        match self {
            StructuredReturn::ResultI32 => "result_i32",
            StructuredReturn::Option => "option",
        }
    }
}

/// Value lanes a resource entry may RETURN (pure) or write to its
/// trailing out slots (fallible). `I64`/`U64`/`Handle` results reach the
/// source as a CHECKED i32 conversion (out-of-range is a named resource
/// rejection — never a silent truncation, plan §5.1).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum ResOut {
    I32,
    Bool,
    U32,
    I64,
    U64,
    F32,
    F64,
    Char,
    Void,
    /// PLAN-1305 (`FFI-1C`): owned UTF-8 `Str` returned via trailing `AceOwnedBuf*`.
    OwnedStr,
    /// PLAN-1305 (`FFI-1C`): owned raw binary `List<u8>`/`Bytes` returned via trailing `AceOwnedBuf*`.
    OwnedBytes,
    /// PLAN-1306 (`FFI-2A`): `#[repr(C)]` struct returned by value (`RAX` / `sret` / fallible `out`).
    RecVal(CStructDef),
    /// PLAN-1306 (`FFI-2A`): C `enum` / bitflags return (`i32` or `u32`).
    CEnum(CEnumDef),
    /// PLAN-1307 (`FFI-2B`): nominal typed opaque handle return.
    TypedHandle(OpaqueHandleDef),
    Handle {
        provider: String,
    },
}

impl ResOut {
    pub fn spell(&self) -> String {
        match self {
            ResOut::I32 => "i32".into(),
            ResOut::Bool => "bool".into(),
            ResOut::U32 => "u32".into(),
            ResOut::I64 => "i64".into(),
            ResOut::U64 => "u64".into(),
            ResOut::F32 => "f32".into(),
            ResOut::F64 => "f64".into(),
            ResOut::Char => "char".into(),
            ResOut::Void => "void".into(),
            ResOut::OwnedStr => "owned Str".into(),
            ResOut::OwnedBytes => "owned Bytes".into(),
            ResOut::RecVal(def) => format!("recval:{}", def.name),
            ResOut::CEnum(def) => format!("enum:{}", def.name),
            ResOut::TypedHandle(def) => format!("handle:{}.{}", def.provider, def.name),
            ResOut::Handle { provider } => format!("handle:{provider}"),
        }
    }
}

/// Resource entry form: pure (direct return) or fallible (status return;
/// at most ONE value out for a source declaration — a second value out is
/// a named rejection and multi-out travels as `Rec{role: Out}` params,
/// plan §5.8 S05). The fallible ctx lane mirrors the 938 form: the
/// `context_symbol` binding supplies the ctx pointer.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum ResourceForm {
    Pure {
        ret: ResOut,
    },
    Fallible {
        #[serde(default)]
        ctx: Option<bool>,
        #[serde(default)]
        out: Option<ResOut>,
    },
}

/// The resource signature carried by a resource `FnFact`
/// (`FnFact::resource`, manifest schema `ace.foreign.manual/2`).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResourceSig {
    pub format: String,
    pub params: Vec<ResKind>,
    pub form: ResourceForm,
    /// §5.3 failure-atomicity promise: REQUIRED true whenever a fallible
    /// entry takes Mut/Out record params (failure keeps every caller
    /// byte; the provider shadows and commits once).
    #[serde(default)]
    pub atomic: bool,
    /// §5.9 callback noescape promise: REQUIRED true whenever a callback
    /// param exists (the reviewed provider never stores the pointer).
    #[serde(default)]
    pub noescape: bool,
    /// PLAN-939 S07: this sig rides the TYPED-PEER domain (the original
    /// wide ABI shapes) rather than the checked-source domain. Typed-peer
    /// sigs may spell wide record fields (`i64`/`u64`/`f64`/`u32`) and
    /// the typed-only lanes [`ResKind::BufViewI64`] / [`ResKind::I64`];
    /// checked-source sigs cannot (the restrictions below are the
    /// source-domain contract and stay enforced when this is false).
    /// Absent = false on the wire (existing manifests decode and digest
    /// byte-identically).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub typed_peer: bool,
    /// PLAN-1304 (`FFI-1B`): enables the full scalar matrix
    /// (`u32`/`i64`/`u64`/`f32`/`f64`/`char`/`void`) directly on checked
    /// source foreign calls without checked i32 narrowing. Absent = false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub wide_scalars: bool,
    /// PLAN-1305 (`FFI-1C`): enables raw binary `ViewBytes` (`List<u8>`) params
    /// and owned `Str`/`Bytes` returns via trailing `AceOwnedBuf*` out-pointer.
    /// Absent = false (legacy manifests digest byte-identically).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub owned_bytes: bool,
    /// PLAN-1306 (`FFI-2A`): enables `#[repr(C)]` struct (`RecVal`/`RecPtr`)
    /// and `enum` (`CEnum`) cross-boundary interop. Absent = false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub repr_c: bool,
    /// PLAN-1307 (`FFI-2B`): enables nominal `TypedHandle` opaque resources with
    /// automatic RAII scope-exit destruction. Absent = false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub typed_handles: bool,
    /// PLAN-1307 (`FFI-2B`): promotes foreign status / null-handle returns to
    /// `Result<T, i32>` or `Option<T>`. Absent = None.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub structured_error: Option<StructuredReturn>,
    /// PLAN-1309 (`FFI-3A`): enables general typed closure/userdata callbacks
    /// (`ResKind::GeneralCallback`) with `Sync | Storable` lifetime modes.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub general_callbacks: bool,
    /// PLAN-1310 (`FFI-3B`): enables typed element slice views (`ResKind::TypedSlice`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub typed_slices: bool,
    /// PLAN-1310 (`FFI-3B`): marks this entry as an asynchronous FFI initiator
    /// appending trailing `(done_fn, ctx, cancel_flag)` Win64 args and consuming
    /// completion ports / cancellation tokens.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub async_completion: bool,
}

impl ResourceSig {
    /// Physical subset shared by AAPCS64 provider admission and the Linux
    /// scalar marshaller. Callers still validate capabilities and slot limits.
    pub fn is_sync_scalar(&self) -> bool {
        !self.async_completion && self.scalar_frame(false)
    }

    /// The Linux callback and submission extension admits only scalar
    /// neighbours and scalar results. validate() still enforces capabilities,
    /// slot limits and the ban on borrowed parameters in async calls.
    pub fn is_linux_callback_or_async(&self) -> bool {
        (self.async_completion
            || self
                .params
                .iter()
                .any(|p| matches!(p, ResKind::GeneralCallback(_))))
            && self.scalar_frame(true)
    }

    /// Synchronous borrowed UTF-8 text-view and `p967.frame/*` signatures
    /// dispatched via native AAPCS64 C ABI on `aarch64-unknown-linux-gnu`:
    /// single `ViewText` `(ptr: *const u8, len: u64)` parameter (`x0, x1`),
    /// with pure `i32`/`bool` return (`w0`) or fallible `(ptr, len, out: *mut i32) -> i32`.
    pub fn is_aapcs64_borrowed_text_or_frame(&self) -> bool {
        !self.async_completion
            && self.params.as_slice() == [ResKind::ViewText]
            && matches!(
                &self.form,
                ResourceForm::Pure {
                    ret: ResOut::I32 | ResOut::Bool
                } | ResourceForm::Fallible {
                    ctx: None,
                    out: Some(ResOut::I32)
                }
            )
    }

    /// PLAN-1474: synchronous bulk-data, repr(C) enum/pointer, owned-buffer,
    /// typed-handle, and structured-return (`ResultI32`/`Option`) signatures
    /// dispatched via native AAPCS64 C ABI on `aarch64-unknown-linux-gnu`.
    /// By-value `RecVal` signatures remain routed through `LinuxCall::plan`.
    pub fn is_aapcs64_sync_bulk_or_resource(&self) -> bool {
        if self.async_completion || self.has_by_value_record() {
            return false;
        }
        let params_ok = self.params.iter().all(|p| {
            matches!(
                p,
                ResKind::I32
                    | ResKind::U32
                    | ResKind::I64
                    | ResKind::U64
                    | ResKind::F32
                    | ResKind::F64
                    | ResKind::Bool
                    | ResKind::Char
                    | ResKind::ViewText
                    | ResKind::ViewBytes
                    | ResKind::OutBytes
                    | ResKind::TypedSlice { .. }
                    | ResKind::RecPtr { .. }
                    | ResKind::CEnum(_)
                    | ResKind::TypedHandle { .. }
                    | ResKind::Handle { .. }
                    | ResKind::RawPtr { .. }
            )
        });
        if !params_ok {
            return false;
        }
        let form_ok = match &self.form {
            ResourceForm::Pure { ret } => !matches!(ret, ResOut::RecVal(_)),
            ResourceForm::Fallible { ctx: None, out } => {
                out.as_ref().is_none_or(|o| !matches!(o, ResOut::Void))
            }
            ResourceForm::Fallible { ctx: Some(_), .. } => false,
        };
        if !form_ok {
            return false;
        }
        let trailing = usize::from(matches!(
            &self.form,
            ResourceForm::Fallible { out: Some(_), .. }
                | ResourceForm::Pure {
                    ret: ResOut::OwnedStr | ResOut::OwnedBytes
                }
        ));
        self.phys_param_count() + trailing <= 16
    }

    fn scalar_frame(&self, callbacks: bool) -> bool {
        if !self.params.iter().all(|p| {
            (callbacks && matches!(p, ResKind::GeneralCallback(_)))
                || matches!(
                    p,
                    ResKind::I32
                        | ResKind::U32
                        | ResKind::I64
                        | ResKind::U64
                        | ResKind::Bool
                        | ResKind::Char
                        | ResKind::F32
                        | ResKind::F64
                )
        }) {
            return false;
        }
        match &self.form {
            ResourceForm::Pure { ret }
            | ResourceForm::Fallible {
                ctx: None,
                out: Some(ret),
            } => matches!(
                ret,
                ResOut::I32
                    | ResOut::U32
                    | ResOut::I64
                    | ResOut::U64
                    | ResOut::Bool
                    | ResOut::Char
                    | ResOut::F32
                    | ResOut::F64
                    | ResOut::Void
            ),
            ResourceForm::Fallible {
                ctx: None,
                out: None,
            } => true,
            _ => false,
        }
    }

    fn any_struct(&self, pred: impl Fn(&CStructDef) -> bool) -> bool {
        let in_params = self.params.iter().any(|p| match p {
            ResKind::RecVal(def) | ResKind::RecPtr { def, .. } => pred(def),
            ResKind::TypedSlice {
                elem: SliceElem::Rec(def),
                ..
            } => pred(def),
            _ => false,
        });
        let in_ret = match &self.form {
            ResourceForm::Pure { ret: ResOut::RecVal(def) } => pred(def),
            ResourceForm::Fallible {
                out: Some(ResOut::RecVal(def)),
                ..
            } => pred(def),
            _ => false,
        };
        in_params || in_ret
    }

    /// True when any parameter or return value exposes an unchecked raw pointer
    /// (`ResKind::RawPtr` or a `CStructDef` containing `CFieldType::RawPtr`).
    pub fn requires_unsafe_raw_ptr(&self) -> bool {
        self.params.iter().any(|p| matches!(p, ResKind::RawPtr { .. }))
            || self.any_struct(CStructDef::contains_raw_ptr)
    }

    /// True when any parameter or return struct contains a `CFieldType::CStr` field.
    pub fn contains_cstr(&self) -> bool {
        self.any_struct(CStructDef::contains_cstr)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.format != RESOURCE_SIG_FORMAT {
            return Err(format!(
                "unknown resource-sig format '{}' (known: '{RESOURCE_SIG_FORMAT}')",
                self.format
            ));
        }
        if self.params.len() > 16 {
            return Err("resource.params: at most 16 parameters".into());
        }
        let mut seen_rec = std::collections::BTreeMap::new();
        for (i, p) in self.params.iter().enumerate() {
            match p {
                ResKind::I32 | ResKind::Bool | ResKind::ViewText => {}
                ResKind::ViewBytes => {
                    if !self.owned_bytes {
                        return Err(format!(
                            "resource.params[{i}]: view bytes requires owned_bytes (FFI-1C)"
                        ));
                    }
                }
                ResKind::U32 | ResKind::U64 | ResKind::F32 | ResKind::F64 | ResKind::Char => {
                    if !self.wide_scalars {
                        return Err(format!(
                            "resource.params[{i}]: {:?} requires wide_scalars (FFI-1B)",
                            p
                        ));
                    }
                }
                ResKind::OutBytes => {
                    if !self.noescape {
                        return Err(format!(
                            "resource.params[{i}]: out bytes borrow requires noescape=true"
                        ));
                    }
                }
                ResKind::I64 => {
                    if !self.typed_peer && !self.wide_scalars {
                        return Err(format!(
                            "resource.params[{i}]: {:?} is typed-peer only (a checked source \
                             declaration cannot spell the wide lane)",
                            p
                        ));
                    }
                }
                ResKind::BufViewI64 => {
                    if !self.typed_peer {
                        return Err(format!(
                            "resource.params[{i}]: {:?} is typed-peer only (a checked source \
                             declaration cannot spell the wide lane)",
                            p
                        ));
                    }
                }
                ResKind::Rec { rec, fields, role } => {
                    if !ident(rec) {
                        return Err(format!(
                            "resource.params[{i}]: record id must be an identifier"
                        ));
                    }
                    if fields.is_empty() {
                        return Err(format!(
                            "resource.params[{i}]: record '{rec}' must spell its field closure"
                        ));
                    }
                    // PLAN-939 S03: the SAME closure may appear in MULTIPLE
                    // lanes of one signature (the two-mut alias oracle);
                    // every occurrence must spell the IDENTICAL field
                    // closure (a different shape under one name is a
                    // rejection, not a silent merge).
                    match seen_rec.get(rec.as_str()) {
                        Some(known) => {
                            if known != fields.as_slice() {
                                return Err(format!(
                                    "resource.params[{i}]: record '{rec}' spells a different field closure than an earlier lane"
                                ));
                            }
                            let _ = role;
                        }
                        None => {
                            seen_rec.insert(rec.clone(), fields.clone());
                        }
                    }
                    let mut names = std::collections::BTreeSet::new();
                    for (name, kind) in fields {
                        if !ident(name) {
                            return Err(format!(
                                "resource.params[{i}]: record '{rec}' field name must be an identifier"
                            ));
                        }
                        if !names.insert(name.as_str()) {
                            return Err(format!(
                                "resource.params[{i}]: record '{rec}' duplicate field '{name}'"
                            ));
                        }
                        if !kind.source_ok() && !self.typed_peer {
                            return Err(format!(
                                "resource.params[{i}]: record '{rec}' field '{name}' kind {} is \
                                 not part of the checked source record domain (typed-peer only)",
                                kind.spell()
                            ));
                        }
                    }
                }
                ResKind::RecVal(def) | ResKind::RecPtr { def, .. } => {
                    if !self.repr_c {
                        return Err(format!(
                            "resource.params[{i}]: repr(C) struct `{}` requires repr_c (FFI-2A)",
                            def.name
                        ));
                    }
                    def.validate()?;
                }
                ResKind::CEnum(def) => {
                    if !self.repr_c {
                        return Err(format!(
                            "resource.params[{i}]: enum `{}` requires repr_c (FFI-2A)",
                            def.name
                        ));
                    }
                    def.validate()?;
                }
                ResKind::TypedHandle { def, .. } => {
                    if !self.typed_handles {
                        return Err(format!(
                            "resource.params[{i}]: typed handle `{}` requires typed_handles (FFI-2B)",
                            def.name
                        ));
                    }
                    def.validate()?;
                }
                ResKind::Handle { provider } => {
                    if !ident(provider) {
                        return Err(format!(
                            "resource.params[{i}]: handle provider must be an identifier"
                        ));
                    }
                }
                ResKind::Callback { ctx: has_ctx } => {
                    if !self.noescape {
                        return Err(format!(
                            "resource.params[{i}]: callback requires the noescape promise \
                             (storing callbacks are a named M2 successor, not this bridge)"
                        ));
                    }
                    // The ctx VALUE travels as an i32 seed argument
                    // immediately after the callback (sign-extended to the
                    // physical i64 ctx lane, e.g. p797_fold's `(cb, ctx,
                    // items, n)` shape). A ctx-ful callback without its
                    // seed — or a seed in a non-adjacent position — is a
                    // named rejection, never an implicit zero ctx. A
                    // typed-peer sig may spell the ORIGINAL wide seed
                    // (`i64`) the 797 fold physically takes.
                    if *has_ctx {
                        let next = self.params.get(i + 1);
                        let wide_seed_ok = self.typed_peer && matches!(next, Some(ResKind::I64));
                        if !matches!(next, Some(ResKind::I32)) && !wide_seed_ok {
                            return Err(format!(
                                "resource.params[{i}]: ctx-ful callback must be immediately \
                                 followed by an i32 ctx-seed parameter"
                            ));
                        }
                    }
                }
                ResKind::GeneralCallback(cb) => {
                    if !self.general_callbacks {
                        return Err(format!(
                            "resource.params[{i}]: general callback requires general_callbacks (FFI-3A)"
                        ));
                    }
                    cb.validate()
                        .map_err(|e| format!("resource.params[{i}]: {e}"))?;
                    if cb.mode == CallbackMode::Sync && !self.noescape {
                        return Err(format!(
                            "resource.params[{i}]: sync general callback requires noescape=true"
                        ));
                    }
                }
                ResKind::TypedSlice { elem, role } => {
                    if !self.typed_slices {
                        return Err(format!(
                            "resource.params[{i}]: typed slice `{}` requires typed_slices (FFI-3B)",
                            elem.spell()
                        ));
                    }
                    if *role == ViewRole::Out {
                        return Err(format!(
                            "resource.params[{i}]: typed slice role cannot be `out` (use `const` or `mut`)"
                        ));
                    }
                    elem.validate()
                        .map_err(|e| format!("resource.params[{i}]: {e}"))?;
                }
                ResKind::RawPtr { elem, .. } => {
                    elem.validate()
                        .map_err(|e| format!("resource.params[{i}]: {e}"))?;
                }
            }
        }
        if self.async_completion {
            if self.params.len() > 13 {
                return Err(
                    "resource.async_completion: at most 13 explicit parameters allowed".into(),
                );
            }
            if self.phys_param_count() > 16 {
                return Err("resource.async_completion: physical slot count exceeds 16".into());
            }
            for (i, p) in self.params.iter().enumerate() {
                if matches!(
                    p,
                    ResKind::ViewText
                        | ResKind::ViewBytes
                        | ResKind::OutBytes
                        | ResKind::BufViewI64
                        | ResKind::Rec { .. }
                        | ResKind::RecPtr { .. }
                        | ResKind::TypedSlice { .. }
                        | ResKind::Callback { .. }
                        | ResKind::GeneralCallback(_)
                ) {
                    return Err(format!(
                        "resource.async_completion: borrowed/stack-lifetime parameter params[{i}] ({}) is forbidden on async entries",
                        p.spell()
                    ));
                }
                if let ResKind::RecVal(def) = p {
                    if def.contains_cstr() {
                        return Err(format!(
                            "resource.async_completion: by-value struct parameter params[{i}] (`{}`) with CStr field has call-scoped allocation and is forbidden on async entries",
                            def.name
                        ));
                    }
                }
            }
        }
        match &self.form {
            ResourceForm::Pure { ret } => {
                match ret {
                    ResOut::U32 | ResOut::F32 | ResOut::F64 | ResOut::Char | ResOut::Void
                        if !self.wide_scalars =>
                    {
                        return Err(format!(
                            "resource.ret: {} requires wide_scalars (FFI-1B)",
                            ret.spell()
                        ));
                    }
                    ResOut::OwnedStr | ResOut::OwnedBytes if !self.owned_bytes => {
                        return Err(format!(
                            "resource.ret: {} requires owned_bytes (FFI-1C)",
                            ret.spell()
                        ));
                    }
                    ResOut::RecVal(def) => {
                        if !self.repr_c {
                            return Err(format!(
                                "resource.ret: struct `{}` requires repr_c (FFI-2A)",
                                def.name
                            ));
                        }
                        def.validate()?;
                    }
                    ResOut::CEnum(def) => {
                        if !self.repr_c {
                            return Err(format!(
                                "resource.ret: enum `{}` requires repr_c (FFI-2A)",
                                def.name
                            ));
                        }
                        def.validate()?;
                    }
                    ResOut::TypedHandle(def) => {
                        if !self.typed_handles {
                            return Err(format!(
                                "resource.ret: typed handle `{}` requires typed_handles (FFI-2B)",
                                def.name
                            ));
                        }
                        def.validate()?;
                    }
                    ResOut::Handle { provider } => {
                        if !ident(provider) {
                            return Err(
                                "resource.ret: handle provider must be an identifier".into(),
                            );
                        }
                    }
                    _ => {}
                }
                // A pure entry has no failure path to hang the atomic
                // commit on — legacy mut/out record views require the
                // fallible form (plan §5.3). Repr-C pointers (`RecPtr`)
                // on `repr_c` signatures are permitted in Pure functions
                // (they still copy/commit through a C shadow buffer).
                for (i, p) in self.params.iter().enumerate() {
                    if let ResKind::Rec { role, .. } = p {
                        if matches!(role, ViewRole::Mut | ViewRole::Out) {
                            return Err(format!(
                                "resource.params[{i}]: mut/out record views require a fallible \
                                 (atomic) form — a pure entry cannot spell the failure invariant"
                            ));
                        }
                    }
                }
            }
            ResourceForm::Fallible { out, .. } => {
                if let Some(ResOut::Void) = out {
                    return Err("resource.out: fallible value out cannot be void".into());
                }
                if let Some(o) = out {
                    if matches!(o, ResOut::OwnedStr | ResOut::OwnedBytes) && !self.owned_bytes {
                        return Err(format!(
                            "resource.out: {} requires owned_bytes (FFI-1C)",
                            o.spell()
                        ));
                    }
                    if let ResOut::RecVal(def) = o {
                        if !self.repr_c {
                            return Err(format!(
                                "resource.out: struct `{}` requires repr_c (FFI-2A)",
                                def.name
                            ));
                        }
                        def.validate()?;
                    }
                    if let ResOut::CEnum(def) = o {
                        if !self.repr_c {
                            return Err(format!(
                                "resource.out: enum `{}` requires repr_c (FFI-2A)",
                                def.name
                            ));
                        }
                        def.validate()?;
                    }
                    if let ResOut::TypedHandle(def) = o {
                        if !self.typed_handles {
                            return Err(format!(
                                "resource.out: typed handle `{}` requires typed_handles (FFI-2B)",
                                def.name
                            ));
                        }
                        def.validate()?;
                    }
                    if matches!(o, ResOut::U32 | ResOut::F32 | ResOut::F64 | ResOut::Char)
                        && !self.wide_scalars
                    {
                        return Err(format!(
                            "resource.out: {} requires wide_scalars (FFI-1B)",
                            o.spell()
                        ));
                    }
                }
                if let Some(ResOut::Handle { provider }) = out {
                    if !ident(provider) {
                        return Err("resource.out: handle provider must be an identifier".into());
                    }
                }
                let mut mut_or_out = false;
                for p in &self.params {
                    if p.is_rec_role(ViewRole::Mut) || p.is_rec_role(ViewRole::Out) {
                        mut_or_out = true;
                    }
                }
                if mut_or_out && !self.atomic {
                    return Err(
                        "resource.atomic: fallible entries with mut/out record params must \
                         promise failure atomicity (caller bytes unchanged on failure)"
                            .into(),
                    );
                }
            }
        }
        if let Some(sr) = self.structured_error {
            match sr {
                StructuredReturn::ResultI32 => {
                    if !matches!(self.form, ResourceForm::Fallible { .. }) {
                        return Err(
                            "resource.structured_error: ResultI32 requires a Fallible form".into(),
                        );
                    }
                }
                StructuredReturn::Option => {
                    let ok = matches!(
                        &self.form,
                        ResourceForm::Fallible { out: Some(_), .. }
                            | ResourceForm::Pure {
                                ret: ResOut::TypedHandle(_)
                            }
                    );
                    if !ok {
                        return Err(
                            "resource.structured_error: Option requires Fallible { out: Some(_) } or Pure { ret: TypedHandle }".into(),
                        );
                    }
                }
            }
        }
        let extra_slots = match &self.form {
            ResourceForm::Pure { ret } => match ret {
                ResOut::OwnedStr | ResOut::OwnedBytes => 1,
                ResOut::RecVal(def) => {
                    let l = def.layout()?;
                    usize::from(!win64_is_register_sized(l.size))
                }
                _ => 0,
            },
            ResourceForm::Fallible { ctx, out } => {
                usize::from(ctx.is_some()) + usize::from(out.is_some())
            }
        };
        if self.phys_param_count() + extra_slots > 16 {
            return Err("resource.params: total physical ABI slots exceed 16".into());
        }
        Ok(())
    }

    /// Canonical signature spelling — the comparison key.
    pub fn signature(&self) -> String {
        let params = self
            .params
            .iter()
            .map(|p| p.spell())
            .collect::<Vec<_>>()
            .join(",");
        match &self.form {
            ResourceForm::Pure { ret } => match self.structured_error {
                Some(sr) => format!("pure({params})->{}<{}>", sr.spell(), ret.spell()),
                None => format!("pure({params})->{}", ret.spell()),
            },
            ResourceForm::Fallible { out, .. } => match (out, self.structured_error) {
                (None, Some(sr)) => format!("fallible({params})->{}", sr.spell()),
                (None, None) => format!("fallible({params})->status"),
                (Some(o), Some(sr)) => {
                    format!("fallible({params})->{}<{}>", sr.spell(), o.spell())
                }
                (Some(o), None) => format!("fallible({params})->status,out {}", o.spell()),
            },
        }
    }

    /// Total physical argument count (view/callback pairs count twice),
    /// excluding the fallible out slot.
    pub fn phys_param_count(&self) -> usize {
        self.params.iter().map(|p| p.phys_args()).sum()
    }
}

fn ident(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .next()
            .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sig(params: Vec<ResKind>, form: ResourceForm) -> ResourceSig {
        ResourceSig {
            format: RESOURCE_SIG_FORMAT.into(),
            params,
            form,
            atomic: false,
            noescape: false,
            typed_peer: false,
            wide_scalars: false,
            owned_bytes: false,
            repr_c: false,
            typed_handles: false,
            structured_error: None,
            general_callbacks: false,
            typed_slices: false,
            async_completion: false,
        }
    }

    #[test]
    fn repr_c_layout_and_gates_preserve_legacy_digest() {
        let legacy = sig(
            vec![ResKind::ViewText],
            ResourceForm::Pure { ret: ResOut::I32 },
        );
        let json_legacy = serde_json::to_string(&legacy).unwrap();
        assert!(!json_legacy.contains("repr_c"));

        let small3 = CStructDef {
            name: "Small3".into(),
            fields: vec![
                ("a".into(), CFieldType::U8),
                ("b".into(), CFieldType::U8),
                ("c".into(), CFieldType::U8),
            ],
        };
        let l3 = small3.layout().unwrap();
        assert_eq!((l3.size, l3.align), (3, 1));
        assert_eq!(l3.field_offsets, vec![0, 1, 2]);
        assert!(!win64_is_register_sized(l3.size));

        let mixed = CStructDef {
            name: "MixedPad".into(),
            fields: vec![
                ("b".into(), CFieldType::Bool),
                ("x".into(), CFieldType::I32),
                ("c".into(), CFieldType::I8),
                ("big".into(), CFieldType::I64),
                ("f".into(), CFieldType::F32),
            ],
        };
        let lm = mixed.layout().unwrap();
        assert_eq!((lm.size, lm.align), (32, 8));
        assert_eq!(lm.field_offsets, vec![0, 4, 8, 16, 24]);

        let nested = CStructDef {
            name: "Nested".into(),
            fields: vec![
                ("tag".into(), CFieldType::U8),
                ("s".into(), CFieldType::Struct(small3.clone())),
                ("arr".into(), CFieldType::Array { elem: Box::new(CFieldType::U8), len: 4 }),
                ("e".into(), CFieldType::CEnum { name: "Color".into(), unsigned: false }),
            ],
        };
        let ln = nested.layout().unwrap();
        assert_eq!((ln.size, ln.align), (12, 4));
        assert_eq!(ln.field_offsets, vec![0, 1, 4, 8]);

        let mut bad = sig(vec![ResKind::RecVal(small3.clone())], ResourceForm::Pure { ret: ResOut::I32 });
        assert!(bad.validate().unwrap_err().contains("repr_c"));
        bad.repr_c = true;
        assert!(bad.validate().is_ok());
    }

    #[test]
    fn owned_bytes_contract_gates_and_legacy_digest_preserved() {
        let legacy = sig(
            vec![ResKind::ViewText],
            ResourceForm::Pure { ret: ResOut::I32 },
        );
        let json_legacy = serde_json::to_string(&legacy).unwrap();
        assert!(!json_legacy.contains("owned_bytes"));
        assert!(!json_legacy.contains("wide_scalars"));

        let mut bad_param = sig(
            vec![ResKind::ViewBytes],
            ResourceForm::Pure { ret: ResOut::I32 },
        );
        assert!(bad_param.validate().unwrap_err().contains("owned_bytes"));
        bad_param.owned_bytes = true;
        assert!(bad_param.validate().is_ok());

        let mut bad_ret = sig(
            vec![ResKind::ViewText],
            ResourceForm::Pure {
                ret: ResOut::OwnedStr,
            },
        );
        assert!(bad_ret.validate().unwrap_err().contains("owned_bytes"));
        bad_ret.owned_bytes = true;
        assert!(bad_ret.validate().is_ok());
    }

    #[test]
    fn view_text_sig_validates() {
        let s = sig(
            vec![ResKind::ViewText],
            ResourceForm::Pure { ret: ResOut::U64 },
        );
        assert!(s.validate().is_ok());
        assert_eq!(s.signature(), "pure(view str)->u64");
        assert_eq!(s.phys_param_count(), 2);
    }

    #[test]
    fn rec_mut_fallible_requires_atomic() {
        let mut s = sig(
            vec![ResKind::Rec {
                rec: "Counter".into(),
                fields: vec![("value".into(), FieldKind::I32)],
                role: ViewRole::Mut,
            }],
            ResourceForm::Fallible {
                ctx: None,
                out: None,
            },
        );
        assert!(s.validate().unwrap_err().contains("atomic"));
        s.atomic = true;
        assert!(s.validate().is_ok());
    }

    #[test]
    fn callback_requires_noescape_and_ctx_seed() {
        let mut s = sig(
            vec![ResKind::Callback { ctx: true }],
            ResourceForm::Pure { ret: ResOut::I64 },
        );
        assert!(s.validate().unwrap_err().contains("noescape"));
        s.noescape = true;
        // ctx-ful callback without its adjacent i32 ctx seed -> reject
        assert!(s.validate().unwrap_err().contains("ctx-seed parameter"));
        s.params.push(ResKind::I32);
        assert!(s.validate().is_ok());
        assert_eq!(s.signature(), "pure(callback:ctx,i32)->i64");
        // ctx-less callback needs no seed
        let s2 = sig(
            vec![ResKind::Callback { ctx: false }],
            ResourceForm::Pure { ret: ResOut::I32 },
        );
        let s2 = ResourceSig {
            noescape: true,
            ..s2
        };
        assert!(s2.validate().is_ok());
    }

    #[test]
    fn wide_record_field_is_named_reject() {
        let s = sig(
            vec![ResKind::Rec {
                rec: "Wide".into(),
                fields: vec![("big".into(), FieldKind::I64)],
                role: ViewRole::Const,
            }],
            ResourceForm::Pure { ret: ResOut::I32 },
        );
        assert!(s.validate().unwrap_err().contains("typed-peer only"));
    }

    #[test]
    fn duplicate_rec_same_closure_admits_but_divergent_shape_rejects() {
        // PLAN-939 S03: the SAME closure may fill MULTIPLE lanes of one
        // signature (the two-mut alias oracle); only a DIVERGENT field
        // closure under one name is a rejection.
        let same = sig(
            vec![
                ResKind::Rec {
                    rec: "Counter".into(),
                    fields: vec![("value".into(), FieldKind::I32)],
                    role: ViewRole::Mut,
                },
                ResKind::Rec {
                    rec: "Counter".into(),
                    fields: vec![("value".into(), FieldKind::I32)],
                    role: ViewRole::Mut,
                },
            ],
            ResourceForm::Fallible {
                ctx: None,
                out: None,
            },
        );
        let mut same = same;
        same.atomic = true; // two-mut fallible promises caller-byte atomicity
        assert!(same.validate().is_ok(), "{:?}", same.validate());
        let divergent = sig(
            vec![
                ResKind::Rec {
                    rec: "Counter".into(),
                    fields: vec![("value".into(), FieldKind::I32)],
                    role: ViewRole::Mut,
                },
                ResKind::Rec {
                    rec: "Counter".into(),
                    fields: vec![("value".into(), FieldKind::Bool)],
                    role: ViewRole::Mut,
                },
            ],
            ResourceForm::Fallible {
                ctx: None,
                out: None,
            },
        );
        assert!(divergent
            .validate()
            .unwrap_err()
            .contains("different field closure"));
    }

    #[test]
    fn handle_provider_identity_travels() {
        let s = sig(
            vec![ResKind::Handle {
                provider: "r939".into(),
            }],
            ResourceForm::Fallible {
                ctx: None,
                out: Some(ResOut::Handle {
                    provider: "r939".into(),
                }),
            },
        );
        assert!(s.validate().is_ok());
        assert_eq!(
            s.signature(),
            "fallible(handle:r939)->status,out handle:r939"
        );
    }

    #[test]
    fn typed_peer_wide_lanes_and_fields_admit_but_source_rejects() {
        // The S07 WideFold shape: original wide callback + wide i64 seed +
        // element-count i64 view, wide record fields — typed-peer only.
        let wide = ResourceSig {
            typed_peer: true,
            noescape: true,
            ..sig(
                vec![
                    ResKind::Callback { ctx: true },
                    ResKind::I64,
                    ResKind::BufViewI64,
                ],
                ResourceForm::Pure { ret: ResOut::I64 },
            )
        };
        assert!(wide.validate().is_ok());
        assert_eq!(wide.signature(), "pure(callback:ctx,i64,view i64s)->i64");
        assert_eq!(wide.phys_param_count(), 4);
        // The wide seed/view lanes are NAMED rejections in the
        // checked-source domain (the adjacency rule fires on the wide
        // seed first for the full fold shape; the bare lanes reject
        // on their own).
        let mut source = wide.clone();
        source.typed_peer = false;
        let e = source.validate().unwrap_err();
        assert!(
            e.contains("ctx-seed parameter") || e.contains("typed-peer only"),
            "{e}"
        );
        let bare = ResourceSig {
            typed_peer: false,
            ..sig(
                vec![ResKind::BufViewI64],
                ResourceForm::Pure { ret: ResOut::I64 },
            )
        };
        assert!(bare.validate().unwrap_err().contains("typed-peer only"));
        let bare64 = ResourceSig {
            typed_peer: false,
            ..sig(vec![ResKind::I64], ResourceForm::Pure { ret: ResOut::I64 })
        };
        assert!(bare64.validate().unwrap_err().contains("typed-peer only"));
        // Wide record fields too.
        let mut rec = sig(
            vec![ResKind::Rec {
                rec: "RecMix".into(),
                fields: vec![
                    ("flag".into(), FieldKind::Bool),
                    ("count".into(), FieldKind::I32),
                    ("tag".into(), FieldKind::Char),
                    ("big".into(), FieldKind::I64),
                ],
                role: ViewRole::Const,
            }],
            ResourceForm::Pure { ret: ResOut::I64 },
        );
        assert!(rec.validate().unwrap_err().contains("typed-peer only"));
        rec.typed_peer = true;
        assert!(rec.validate().is_ok());
        assert_eq!(rec.signature(), "pure(RecMix.const)->i64");
    }

    #[test]
    fn typed_peer_wire_omits_the_flag_when_false() {
        // Existing manifests digest over bytes: `typed_peer: false` must
        // NOT appear on the wire (absent = false), and the field decodes
        // as false from old JSON.
        let s = sig(
            vec![ResKind::ViewText],
            ResourceForm::Pure { ret: ResOut::U64 },
        );
        let json = serde_json::to_string(&s).unwrap();
        assert!(!json.contains("typed_peer"));
        let back: ResourceSig = serde_json::from_str(&json).unwrap();
        assert!(!back.typed_peer);
        let mut t = s.clone();
        t.typed_peer = true;
        assert!(serde_json::to_string(&t).unwrap().contains("typed_peer"));
    }

    #[test]
    fn typed_handle_and_structured_error_validation_and_wire() {
        let hdef = OpaqueHandleDef {
            name: "FileHandle".into(),
            provider: "p1307_c".into(),
            drop_symbol: Some("c_file_close".into()),
            drop_returns_i32: true,
        };
        let mut s = sig(
            vec![ResKind::TypedHandle {
                def: hdef.clone(),
                consume: false,
            }],
            ResourceForm::Fallible {
                ctx: None,
                out: Some(ResOut::TypedHandle(hdef.clone())),
            },
        );
        assert!(s.validate().unwrap_err().contains("typed_handles"));
        s.typed_handles = true;
        s.structured_error = Some(StructuredReturn::ResultI32);
        assert!(s.validate().is_ok());

        // Legacy wire omits typed_handles and structured_error when off.
        let leg = sig(
            vec![ResKind::I32],
            ResourceForm::Pure { ret: ResOut::I32 },
        );
        let j = serde_json::to_string(&leg).unwrap();
        assert!(!j.contains("typed_handles") && !j.contains("structured_error"));
    }

    #[test]
    fn general_callback_validation_and_wire() {
        let cb = CallbackSig {
            params: vec![CallbackVal::I32, CallbackVal::ViewBytes, CallbackVal::F64],
            ret: CallbackVal::I64,
            userdata_pos: Some(2),
            mode: CallbackMode::Sync,
        };
        assert_eq!(cb.userdata_phys_slot(), Some(3));
        assert_eq!(cb.phys_param_slots(), 5);
        assert!(cb.validate().is_ok());

        let mut s = sig(
            vec![ResKind::GeneralCallback(cb.clone())],
            ResourceForm::Pure { ret: ResOut::I64 },
        );
        assert!(s.validate().unwrap_err().contains("general_callbacks"));
        s.general_callbacks = true;
        assert!(s.validate().unwrap_err().contains("noescape"));
        s.noescape = true;
        assert!(s.validate().is_ok());
        assert_eq!(s.phys_param_count(), 2);

        let storable_cb = CallbackSig {
            mode: CallbackMode::Storable,
            ..cb
        };
        let mut s2 = sig(
            vec![ResKind::GeneralCallback(storable_cb)],
            ResourceForm::Pure { ret: ResOut::Void },
        );
        s2.general_callbacks = true;
        s2.wide_scalars = true;
        assert!(s2.validate().is_ok());
    }

    #[test]
    fn typed_slice_raw_ptr_and_async_validation() {
        let mut s = sig(
            vec![
                ResKind::TypedSlice {
                    elem: SliceElem::F32,
                    role: ViewRole::Const,
                },
                ResKind::RawPtr {
                    elem: SliceElem::I32,
                    mutable: true,
                },
            ],
            ResourceForm::Pure { ret: ResOut::I32 },
        );
        assert!(s.validate().unwrap_err().contains("typed_slices"));
        s.typed_slices = true;
        assert!(s.validate().is_ok());
        assert_eq!(s.phys_param_count(), 3);

        s.async_completion = true;
        let borrowed_err = s.validate().unwrap_err();
        assert!(
            borrowed_err.contains("async_completion") && borrowed_err.contains("borrowed"),
            "unexpected err: {borrowed_err}"
        );

        let mut async_ok = sig(
            vec![
                ResKind::I32,
                ResKind::RawPtr {
                    elem: SliceElem::I32,
                    mutable: true,
                },
            ],
            ResourceForm::Pure { ret: ResOut::I32 },
        );
        async_ok.typed_slices = true;
        async_ok.async_completion = true;
        assert!(async_ok.validate().is_ok());
        let json = serde_json::to_string(&async_ok).unwrap();
        assert!(json.contains("typed_slices") && json.contains("async_completion"));

        let legacy = sig(
            vec![ResKind::I32],
            ResourceForm::Pure { ret: ResOut::I32 },
        );
        let jleg = serde_json::to_string(&legacy).unwrap();
        assert!(!jleg.contains("typed_slices") && !jleg.contains("async_completion"));
    }

    #[test]
    fn async_completion_rejects_all_borrowed_params() {
        let borrowed_cases = vec![
            ResKind::ViewText,
            ResKind::ViewBytes,
            ResKind::RecPtr {
                def: CStructDef {
                    name: "Pt".into(),
                    fields: vec![("x".into(), CFieldType::I32)],
                },
                role: ViewRole::Const,
            },
            ResKind::TypedSlice {
                elem: SliceElem::I32,
                role: ViewRole::Const,
            },
            ResKind::GeneralCallback(CallbackSig {
                params: vec![CallbackVal::I32],
                ret: CallbackVal::I32,
                mode: CallbackMode::Sync,
                userdata_pos: None,
            }),
        ];
        for lane in borrowed_cases {
            let mut s = sig(vec![lane], ResourceForm::Pure { ret: ResOut::I32 });
            s.owned_bytes = true;
            s.repr_c = true;
            s.typed_slices = true;
            s.general_callbacks = true;
            s.noescape = true;
            s.async_completion = true;
            let e = s.validate().unwrap_err();
            assert!(
                e.contains("async_completion") && e.contains("borrowed"),
                "expected borrowed rejection, got: {e}"
            );
        }
    }

    #[test]
    fn cfield_i16_u16_raw_ptr_cstr_layout_and_gates() {
        let pkt = CStructDef {
            name: "Packet1312".into(),
            fields: vec![
                ("seq".into(), CFieldType::I16),
                ("port".into(), CFieldType::U16),
                ("tag".into(), CFieldType::CStr),
                ("ctx".into(), CFieldType::RawPtr),
            ],
        };
        let l = pkt.layout().unwrap();
        assert_eq!((l.size, l.align), (24, 8));
        assert_eq!(l.field_offsets, vec![0, 2, 8, 16]);
        assert!(pkt.contains_raw_ptr());
        assert!(pkt.contains_cstr());

        assert_eq!(SliceElem::I16.elem_layout().unwrap(), (2, 2));
        assert_eq!(SliceElem::U16.elem_layout().unwrap(), (2, 2));
        assert_eq!(SliceElem::I16.c_type_name(), "int16_t");
        assert_eq!(SliceElem::U16.c_type_name(), "uint16_t");

        let mut s = sig(vec![ResKind::RecVal(pkt.clone())], ResourceForm::Pure { ret: ResOut::I32 });
        s.repr_c = true;
        assert!(s.validate().is_ok());
        assert!(s.requires_unsafe_raw_ptr());

        s.async_completion = true;
        let async_err = s.validate().unwrap_err();
        assert!(async_err.contains("CStr"), "unexpected err: {async_err}");
    }

    #[test]
    fn plan1474_cenum_slice_view_and_aapcs64_sync_bulk_guards() {
        let mode = CEnumDef {
            name: "BatchMode".into(),
            unsigned: false,
            variants: vec![("Sum".into(), 1), ("Weighted".into(), 2)],
        };
        assert!(mode.is_valid_raw(1));
        assert!(mode.is_valid_raw(2));
        assert!(!mode.is_valid_raw(0));
        assert!(!mode.is_valid_raw(99));

        let flags = CEnumDef {
            name: "Flags".into(),
            unsigned: true,
            variants: vec![("A".into(), 1), ("B".into(), 4)],
        };
        assert!(flags.is_valid_raw(1));
        assert!(flags.is_valid_raw(5)); // bitflag combination
        assert!(!flags.is_valid_raw(2)); // undeclared bit

        // SliceElem checked_byte_len & validate_view
        assert_eq!(SliceElem::I32.checked_byte_len(0, 1024).unwrap(), 0);
        assert_eq!(SliceElem::I32.checked_byte_len(3, 12).unwrap(), 12);
        assert!(SliceElem::I32.checked_byte_len(4, 12).is_err());
        assert!(SliceElem::I32.checked_byte_len(usize::MAX, usize::MAX).is_err());
        assert_eq!(SliceElem::I32.validate_view(0, 0, 1024).unwrap(), 0);
        assert!(SliceElem::I32.validate_view(0, 1, 1024).is_err());
        assert!(SliceElem::I32.validate_view(0x1002, 1, 1024).is_err());
        assert_eq!(SliceElem::I32.validate_view(0x1004, 3, 1024).unwrap(), 12);

        // AAPCS64 sync bulk/resource signature admission
        let mut s = sig(
            vec![
                ResKind::TypedSlice {
                    elem: SliceElem::I32,
                    role: ViewRole::Mut,
                },
                ResKind::CEnum(mode),
            ],
            ResourceForm::Fallible {
                ctx: None,
                out: Some(ResOut::I32),
            },
        );
        s.typed_slices = true;
        s.repr_c = true;
        s.structured_error = Some(StructuredReturn::ResultI32);
        assert!(s.validate().is_ok());
        assert!(s.is_aapcs64_sync_bulk_or_resource());
    }
}
