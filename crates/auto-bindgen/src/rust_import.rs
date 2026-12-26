//! PLAN-967 F0 (T-F0-I): Rust public metadata importer.
//!
//! An annotated Rust provider source is the single import input: the
//! importer derives (a) a neutral provider manifest, (b) a generated
//! C-compatible shim source, and (c) the shared `ace.foreign.manual/2`
//! manifest used by the ACE checked frontdoor. No per-function manifest
//! is hand-written; anything outside the frozen F0 domain is rejected
//! with a named code instead of silently narrowed.
//!
//! Frozen F0 domain: non-generic public Rust free functions taking one
//! borrowed `&str` (physical `data + byte_len`), returning `i32`/`bool`
//! (pure) or an `i32` status (fallible, negative named codes). Sync,
//! same-thread, noescape. Full C/Rust importers remain PLAN-967 T-09..11.

use ace_foreign_contract::{
    manual::{ManualDecl, ManualManifest, MANUAL_SCHEMA_V2, SOURCE_CAP},
    resource::{
        CEnumDef, CFieldType, CStructDef, OpaqueHandleDef, ResKind, ResOut, ResourceForm,
        ResourceSig, SliceElem, StructuredReturn, ViewRole, ASYNC_FFI_CAP, RESOURCE_CAP,
        RESOURCE_SIG_FORMAT, UNSAFE_RAW_PTR_CAP,
    },
    ErrorModel, FactsSource, FnFact, FnForm, InterfaceFacts, LaneKind, FACTS_FORMAT,
};
use serde::{Deserialize, Serialize};

/// Manifest format identity for the neutral (pre-manifest) provider form.
pub const IMPORT_FORMAT: &str = "auto.bindgen.rust-provider/1";
/// Versioned source annotation markers (the metadata IS the provider file).
pub const ANNOTATION_PROVIDER: &str = "auto-ffi provider";
pub const ANNOTATION_FN: &str = "auto-ffi fn";
pub const ANNOTATION_HANDLE: &str = "auto-ffi handle";
/// F0 physical target (frozen). MUST equal
/// `ace_foreign_contract::plan::TARGET` — the projection asserts it and
/// falls back to the shared constant, so a silent divergence cannot ship.
pub const F0_TARGET: &str = "x86_64-pc-windows-msvc";
pub const F0_LINUX_TARGET: &str = "x86_64-unknown-linux-gnu";

/// Named import rejection. Codes are stable contract spellings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportError {
    pub code: &'static str,
    pub message: String,
}

fn err(code: &'static str, message: impl Into<String>) -> ImportError {
    ImportError {
        code,
        message: message.into(),
    }
}

/// Neutral provider manifest derived from the annotated Rust source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RustProviderManifest {
    pub format: String,
    pub provider: String,
    pub interface_version: String,
    pub target: String,
    pub profile: String,
    pub functions: Vec<RustFnEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub handles: Vec<OpaqueHandleDef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RustImplCall {
    pub type_name: String,
    pub method_name: String,
    #[serde(default)]
    pub box_return: bool,
    #[serde(default)]
    pub unbox_self: bool,
}

/// One imported provider function.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RustFnEntry {
    /// The Rust source's own `pub fn` name (the Auto source calls this).
    pub rust_name: String,
    /// Versioned logical symbol, e.g. `f0.text.byte_len.v1`.
    pub symbol: String,
    /// The `#[no_mangle]` C export name (the sanitized symbol).
    pub export: String,
    pub form: RustFnForm,
    /// T-11: the ordered parameter shapes (`view_utf8 | i32 | bool`).
    /// Exactly one `view_utf8` maximum; scalars ride as C lanes.
    pub params: Vec<RustParam>,
    /// T-05 F1 (AC-INT-1026 / IF-CALL): the checked TAG PARAMETER FRAME
    /// version (`p967.frame/1`) — receiver + positionals + kwargs ride
    /// the view wire in a versioned canonical encoding; the AV admission
    /// validates the frame BEFORE any dispatch and the generated shim
    /// decodes it into typed values for the provider.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<String>,
    /// Provider-owned opaque resource operation. Ordinary F0 manifests
    /// omit this field and keep their original content identity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owned: Option<RustOwnedEntry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completion: Option<RustCompletion>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub structured_error: Option<StructuredReturn>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub async_completion: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub impl_call: Option<RustImplCall>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RustCompletion {
    Sync,
    Async,
    /// PLAN-1007 C01: the PROVIDER completes the port from its own
    /// thread; the source call only starts the job and its result is
    /// awaited (the calling chain parks, the executor thread does not).
    Event,
    /// An event job whose awaited value is `unit` (`ret=unit`).
    EventUnit,
    /// PLAN-1007 C03: an event job whose awaited value is a read-only
    /// `ForeignView` handle (`ret=view`).
    EventView,
}

impl RustCompletion {
    pub fn is_async(self) -> bool {
        self == Self::Async
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RustOwnedEntry {
    pub type_name: String,
    pub role: RustOwnedRole,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RustOwnedRole {
    OpenText,
    OpenI32,
    OpenUnit,
    Borrow,
    Close,
}

impl RustProviderManifest {
    /// The original close export identifies a resource kind within this provider.
    pub fn owned_close(&self, type_name: &str) -> Option<(usize, &str)> {
        self.functions.iter().enumerate().find_map(|(index, f)| {
            f.owned
                .as_ref()
                .filter(|entry| entry.role == RustOwnedRole::Close && entry.type_name == type_name)
                .map(|_| (index, f.export.as_str()))
        })
    }
}

/// The frozen tag-frame encoding identity (IF-CALL physical projection).
pub const FRAME_FORMAT: &str = "p967.frame/1";
/// PLAN-1129: the typed-value superset of [`FRAME_FORMAT`]. Same layout;
/// adds the float tags `d` (f64) and `f` (f32). A declaration naming this
/// version accepts BOTH wire versions — the annotation is the provider's
/// statement that it decodes typed floats, and (as manifest content) it is
/// part of the interface identity a consumer is admitted against.
pub const FRAME_FORMAT_V2: &str = "p967.frame/2";
/// PLAN-1137: the receiver-less two-slot superset of [`FRAME_FORMAT_V2`]
/// (`py_binop` only: left and right operand as positionals 0 and 1). A
/// declaration naming it decodes all three wire versions.
pub const FRAME_FORMAT_V3: &str = "p967.frame/3";
/// Every frame version an annotation may name (the decoded shim and the AV
/// admission accept exactly these three wire headers).
pub const FRAME_FORMATS: [&str; 3] = [FRAME_FORMAT, FRAME_FORMAT_V2, FRAME_FORMAT_V3];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WideScalarKind {
    Bool,
    I16,
    U16,
    U32,
    I64,
    U64,
    F32,
    F64,
    Char,
}

impl WideScalarKind {
    fn c_ty(self) -> &'static str {
        match self {
            WideScalarKind::Bool => "u8",
            WideScalarKind::I16 => "i32",
            WideScalarKind::U16 | WideScalarKind::U32 | WideScalarKind::Char => "u32",
            WideScalarKind::I64 => "i64",
            WideScalarKind::U64 => "u64",
            WideScalarKind::F32 => "f32",
            WideScalarKind::F64 => "f64",
        }
    }

    fn zero_expr(self) -> &'static str {
        match self {
            WideScalarKind::Bool => "0",
            WideScalarKind::I16 | WideScalarKind::U16 | WideScalarKind::U32 | WideScalarKind::Char => "0",
            WideScalarKind::I64 | WideScalarKind::U64 => "0",
            WideScalarKind::F32 | WideScalarKind::F64 => "0.0",
        }
    }

    fn to_c_expr(self, val: &str) -> String {
        match self {
            WideScalarKind::Bool => format!("{val} as u8"),
            WideScalarKind::I16 => format!("{val} as i32"),
            WideScalarKind::U16 | WideScalarKind::Char => format!("{val} as u32"),
            _ => val.to_string(),
        }
    }

    fn to_res_out(self) -> ResOut {
        match self {
            WideScalarKind::Bool => ResOut::Bool,
            WideScalarKind::I16 => ResOut::I32,
            WideScalarKind::U16 | WideScalarKind::U32 => ResOut::U32,
            WideScalarKind::I64 => ResOut::I64,
            WideScalarKind::U64 => ResOut::U64,
            WideScalarKind::F32 => ResOut::F32,
            WideScalarKind::F64 => ResOut::F64,
            WideScalarKind::Char => ResOut::Char,
        }
    }
}

/// One parameter shape of an imported Rust function.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RustParam {
    ViewUtf8,
    ViewBytes,
    OutBytes,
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
    OwnedHandle,
    Callback,
    /// FFI-3A: `extern "C" fn(...) [-> ...]` (+ optional adjacent userdata pointer).
    GeneralCallback(ace_foreign_contract::resource::CallbackSig),
    /// `frame: &F0Frame` — the whole call rides the tag frame (the only
    /// parameter a frame-declared fn may take).
    FrameCall,
    /// PLAN-1007 C01: the host-owned leading lanes of an event job START —
    /// `ctx: i64` (the provider instance) and `port: u64` (the completion
    /// port the provider completes). Legal only as the first two
    /// parameters of a `complete_event` fn; never source-visible.
    EventCtx,
    EventPort,
    /// FFI-2A: `#[repr(C)]` struct passed by value.
    RecVal(CStructDef),
    /// FFI-2A: `#[repr(C)]` reference (`&S` / `&mut S`).
    RecPtr {
        def: CStructDef,
        role: ViewRole,
    },
    /// FFI-2A: `#[repr(i32|u32)]` C-compatible enum.
    CEnum(CEnumDef),
    /// FFI-2B: nominal opaque handle (`&H`, `&mut H`, or `Box<H>`).
    TypedHandle {
        def: OpaqueHandleDef,
        consume: bool,
        #[serde(default)]
        is_mut: bool,
    },
    /// FFI-3B: typed element slice (`&[T]` or `&mut [T]`).
    TypedSlice {
        elem: SliceElem,
        role: ViewRole,
    },
    /// FFI-3B: controlled raw pointer (`*const T` or `*mut T`).
    RawPtr {
        elem: SliceElem,
        mutable: bool,
    },
}

/// The calling shapes of an imported Rust function.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RustFnForm {
    /// `(...) -> i32`.
    PureI16,
    PureU16,
    PureI32,
    /// `(...) -> bool` (physical 0/1 byte lane).
    PureBool,
    PureU32,
    PureI64,
    PureU64,
    PureF32,
    PureF64,
    PureChar,
    PureVoid,
    PureOwnedStr,
    PureOwnedBytes,
    /// FFI-2A: `(...) -> S` (`#[repr(C)]`).
    PureStruct { def: CStructDef },
    /// FFI-2A: `(...) -> E` (`#[repr(i32|u32)]`).
    PureEnum { def: CEnumDef },
    /// FFI-2B: `(...) -> Box<H>`.
    PureTypedHandle { def: OpaqueHandleDef },
    /// `(...) -> Option<i32> | Result<i32, i32>`.
    FallibleI32 {
        errors: Vec<(String, i32)>,
        #[serde(default)]
        is_result: bool,
    },
    /// `(...) -> Option<wide scalar> | Result<wide scalar, i32>`.
    FallibleWide {
        ret: WideScalarKind,
        errors: Vec<(String, i32)>,
        #[serde(default)]
        is_result: bool,
    },
    FallibleOwnedStr {
        errors: Vec<(String, i32)>,
        #[serde(default)]
        is_result: bool,
    },
    FallibleOwnedBytes {
        errors: Vec<(String, i32)>,
        #[serde(default)]
        is_result: bool,
    },
    /// FFI-2A: `(...) -> Result<S, i32> | Option<S>`.
    FallibleStruct {
        def: CStructDef,
        is_result: bool,
        errors: Vec<(String, i32)>,
    },
    /// FFI-2A: `(...) -> Result<E, i32> | Option<E>`.
    FallibleEnum {
        def: CEnumDef,
        is_result: bool,
        errors: Vec<(String, i32)>,
    },
    /// FFI-2B: `(...) -> Result<Box<H>, i32> | Option<Box<H>>`.
    FallibleTypedHandle {
        def: OpaqueHandleDef,
        is_result: bool,
        errors: Vec<(String, i32)>,
    },
    /// FFI-2B: `(...) -> Result<(), i32>`.
    FallibleVoid {
        is_result: bool,
        errors: Vec<(String, i32)>,
    },
}

fn is_rust_ident(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .next()
            .map(|c| c.is_ascii_alphabetic() || c == '_')
            .unwrap_or(false)
        && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn parse_rust_enum_int(raw: &str) -> Option<i64> {
    let s = raw.trim().replace('_', "");
    if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        i64::from_str_radix(hex, 16).ok()
    } else {
        s.parse::<i64>().ok()
    }
}

fn parse_rust_cfield_ty(
    raw: &str,
    structs: &std::collections::BTreeMap<String, CStructDef>,
    enums: &std::collections::BTreeMap<String, CEnumDef>,
) -> Option<CFieldType> {
    let ty: String = raw.split_whitespace().collect();
    if let Some(inner) = ty.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        let (elem_ty, len_s) = inner.rsplit_once(';')?;
        let len: u32 = len_s.parse().ok()?;
        if len == 0 || len > 1024 {
            return None;
        }
        let elem = parse_rust_cfield_ty(elem_ty, structs, enums)?;
        return Some(CFieldType::Array {
            elem: Box::new(elem),
            len,
        });
    }
    let compact_ptr: String = ty.chars().filter(|c| !c.is_whitespace()).collect();
    if matches!(
        compact_ptr.as_str(),
        "*constc_char" | "*conststd::ffi::c_char" | "*conststd::os::raw::c_char"
    ) {
        return Some(CFieldType::CStr);
    }
    if compact_ptr.starts_with("*const") || compact_ptr.starts_with("*mut") {
        return Some(CFieldType::RawPtr);
    }
    match ty.as_str() {
        "i8" => Some(CFieldType::I8),
        "u8" => Some(CFieldType::U8),
        "i16" => Some(CFieldType::I16),
        "u16" => Some(CFieldType::U16),
        "i32" => Some(CFieldType::I32),
        "u32" => Some(CFieldType::U32),
        "i64" => Some(CFieldType::I64),
        "u64" => Some(CFieldType::U64),
        "f32" => Some(CFieldType::F32),
        "f64" => Some(CFieldType::F64),
        "bool" => Some(CFieldType::Bool),
        "char" => Some(CFieldType::Char),
        other => {
            if let Some(s) = structs.get(other) {
                Some(CFieldType::Struct(s.clone()))
            } else if let Some(e) = enums.get(other) {
                Some(CFieldType::CEnum {
                    name: e.name.clone(),
                    unsigned: e.unsigned,
                })
            } else {
                None
            }
        }
    }
}

fn parse_rust_repr_c_defs(
    source: &str,
) -> (
    std::collections::BTreeMap<String, CStructDef>,
    std::collections::BTreeMap<String, CEnumDef>,
) {
    let mut structs = std::collections::BTreeMap::new();
    let mut enums = std::collections::BTreeMap::new();
    let lines: Vec<&str> = source.lines().collect();
    let mut i = 0;
    while i < lines.len() {
        let trimmed = lines[i].trim();
        let mut repr_c = false;
        let mut repr_enum: Option<bool> = None; // Some(false)=i32, Some(true)=u32
        if trimmed.starts_with("#[") {
            let mut k = i;
            while k < lines.len() && lines[k].trim().starts_with("#[") {
                let attr = lines[k].trim();
                let compact: String = attr.chars().filter(|c| !c.is_whitespace()).collect();
                if compact.contains("repr(C)") {
                    repr_c = true;
                } else if compact.contains("repr(i32)") {
                    repr_enum = Some(false);
                } else if compact.contains("repr(u32)") {
                    repr_enum = Some(true);
                }
                k += 1;
            }
            if k >= lines.len() || (!repr_c && repr_enum.is_none()) {
                i += 1;
                continue;
            }
            let header_line = lines[k].trim();
            if repr_c && header_line.starts_with("pub struct ") {
                let mut item = String::new();
                let mut depth = 0i32;
                let mut j = k;
                while j < lines.len() {
                    let l = lines[j].trim();
                    if !item.is_empty() {
                        item.push(' ');
                    }
                    item.push_str(l);
                    depth += l.matches('{').count() as i32 - l.matches('}').count() as i32;
                    if item.contains('{') && depth <= 0 {
                        break;
                    }
                    j += 1;
                }
                if let (Some(open), Some(close)) = (item.find('{'), item.rfind('}')) {
                    if let Some(name) = item[..open].trim().strip_prefix("pub struct ") {
                        let name = name.trim();
                        if is_rust_ident(name) {
                            let body = &item[open + 1..close];
                            let mut fields = Vec::new();
                            let mut ok = true;
                            for member in body.split(',') {
                                let m = member.trim();
                                if m.is_empty() {
                                    continue;
                                }
                                let m = m.strip_prefix("pub ").unwrap_or(m).trim();
                                let Some((fname, fty)) = m.split_once(':') else {
                                    ok = false;
                                    break;
                                };
                                let fname = fname.trim();
                                if !is_rust_ident(fname) {
                                    ok = false;
                                    break;
                                }
                                let Some(parsed) = parse_rust_cfield_ty(fty, &structs, &enums) else {
                                    ok = false;
                                    break;
                                };
                                fields.push((fname.to_string(), parsed));
                            }
                            if ok && !fields.is_empty() {
                                structs.insert(
                                    name.to_string(),
                                    CStructDef {
                                        name: name.to_string(),
                                        fields,
                                    },
                                );
                            }
                        }
                    }
                }
                i = j + 1;
                continue;
            } else if let Some(unsigned) = repr_enum {
                if header_line.starts_with("pub enum ") {
                    let mut item = String::new();
                    let mut depth = 0i32;
                    let mut j = k;
                    while j < lines.len() {
                        let l = lines[j].trim();
                        if !item.is_empty() {
                            item.push(' ');
                        }
                        item.push_str(l);
                        depth += l.matches('{').count() as i32 - l.matches('}').count() as i32;
                        if item.contains('{') && depth <= 0 {
                            break;
                        }
                        j += 1;
                    }
                    if let (Some(open), Some(close)) = (item.find('{'), item.rfind('}')) {
                        if let Some(name) = item[..open].trim().strip_prefix("pub enum ") {
                            let name = name.trim();
                            if is_rust_ident(name) {
                                let body = &item[open + 1..close];
                                let mut variants = Vec::new();
                                let mut next = 0i64;
                                let mut ok = true;
                                for arm in body.split(',') {
                                    let arm = arm.trim();
                                    if arm.is_empty() {
                                        continue;
                                    }
                                    let (vname, val) = if let Some((n, v)) = arm.split_once('=') {
                                        let Some(p) = parse_rust_enum_int(v) else {
                                            ok = false;
                                            break;
                                        };
                                        (n.trim().to_string(), p)
                                    } else {
                                        (arm.to_string(), next)
                                    };
                                    if !is_rust_ident(&vname) {
                                        ok = false;
                                        break;
                                    }
                                    variants.push((vname, val));
                                    next = val.wrapping_add(1);
                                }
                                if ok && !variants.is_empty() {
                                    enums.insert(
                                        name.to_string(),
                                        CEnumDef {
                                            name: name.to_string(),
                                            unsigned,
                                            variants,
                                        },
                                    );
                                }
                            }
                        }
                    }
                    i = j + 1;
                    continue;
                }
            }
        }
        i += 1;
    }
    (structs, enums)
}

/// blake3 hex digest of the provider source bytes (provider identity).
pub fn provider_digest(source: &str) -> String {
    ace_foreign_contract::blake3_hex(source.as_bytes())
}

/// blake3 hex digest of the generated shim source bytes.
pub fn shim_digest(shim_source: &str) -> String {
    ace_foreign_contract::blake3_hex(shim_source.as_bytes())
}

fn linux_target(target: &str) -> bool {
    matches!(
        target,
        F0_LINUX_TARGET | ace_foreign_contract::plan::LINUX_ARM_TARGET
    )
}

/// Import an annotated Rust provider source. The header line
/// `//! auto-ffi provider <id>/<version> target=<t> profile=<p>` must
/// appear exactly once; every `// auto-ffi fn ...` line must match a
/// real `pub fn <name>(<one &str param>) -> i32|bool` signature in the
/// same source (the metadata cannot describe a function the provider
/// does not actually export in the frozen domain).
pub fn import(source: &str) -> Result<RustProviderManifest, ImportError> {
    let mut header: Option<(String, String, String, String)> = None;
    let mut annotations: Vec<FnAnnotation> = Vec::new();
    let mut raw_handles: Vec<(String, Option<String>)> = Vec::new();
    for (idx, raw) in source.lines().enumerate() {
        let line = raw.trim_end();
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("//! ") {
            if let Some(body) = rest.trim().strip_prefix(ANNOTATION_PROVIDER) {
                if header.is_some() {
                    return Err(err(
                        "rust-import.header",
                        format!("duplicate provider annotation (line {})", idx + 1),
                    ));
                }
                header = Some(parse_provider_header(body.trim(), idx)?);
            }
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("// ") {
            let trimmed_rest = rest.trim();
            if let Some(body) = trimmed_rest.strip_prefix(ANNOTATION_FN) {
                annotations.push(parse_fn_annotation(body.trim(), idx)?);
            } else if let Some(body) = trimmed_rest.strip_prefix(ANNOTATION_HANDLE) {
                raw_handles.push(parse_handle_annotation(body.trim(), idx)?);
            }
        }
    }
    audit_rust_shapes(source)?;
    let (repr_structs, repr_enums) = parse_rust_repr_c_defs(source);
    let (provider, interface_version, target, profile) = header.ok_or_else(|| {
        err(
            "rust-import.header",
            "missing `//! auto-ffi provider <id>/<version> target=... profile=...` header",
        )
    })?;
    if annotations.is_empty() {
        return Err(err(
            "rust-import.annotation",
            "no `// auto-ffi fn ...` annotations: an F0 provider exports at least one function",
        ));
    }
    if !is_provider_id(&provider) {
        return Err(err(
            "rust-import.domain",
            format!("provider id `{provider}` is outside the F0 spelling [a-z0-9_]+"),
        ));
    }
    let mut handles_vec: Vec<OpaqueHandleDef> = Vec::new();
    let mut handles_map: std::collections::BTreeMap<String, OpaqueHandleDef> =
        std::collections::BTreeMap::new();
    for (hname, drop_opt) in raw_handles {
        if handles_map.contains_key(&hname) {
            return Err(err(
                "rust-import.duplicate",
                format!("duplicate handle annotation `{hname}`"),
            ));
        }
        let drop_symbol = match drop_opt.as_deref() {
            Some("none") => None,
            Some(custom) => Some(custom.to_string()),
            None => Some(format!("__f0_drop_{hname}")),
        };
        let def = OpaqueHandleDef {
            name: hname.clone(),
            provider: provider.clone(),
            drop_symbol,
            drop_returns_i32: false,
        };
        def.validate().map_err(|e| err("rust-import.domain", e))?;
        handles_map.insert(hname, def.clone());
        handles_vec.push(def);
    }
    let mut functions = Vec::with_capacity(annotations.len());
    for a in annotations {
        // The annotated function must exist in the source with an
        // importable signature: metadata may never invent or widen a
        // provider (params + ret cross-checked against the annotation).
        let (params, ret_kind, owned) = if let Some(type_name) = a.owned_type.as_deref() {
            let (params, owned) = require_owned_signature(source, &a, type_name)?;
            (params, "i32".to_owned(), Some(owned))
        } else {
            let (params, ret) = require_pub_fn_signature(
                source,
                &a.rust_name,
                &repr_structs,
                &repr_enums,
                &handles_map,
                &a.storable_callbacks,
                a.form == "complete_event",
            )?;
            (params, ret, None)
        };
        // T-05 F1 (IF-CALL): a frame-declared fn takes EXACTLY one
        // `frame: &F0Frame` parameter — the whole call rides the tag
        // frame over the view wire (a frame annotation on an ordinary
        // shape, or the frame type without the axis, are named rejects).
        if a.frame.is_some() {
            if params.len() != 1 || !matches!(params[0], RustParam::FrameCall) {
                return Err(err(
                    "rust-import.frame",
                    format!(
                        "fn `{}` declares frame={} but must take exactly one `frame: &F0Frame` parameter",
                        a.rust_name, FRAME_FORMAT
                    ),
                ));
            }
        } else if params.len() == 1 && matches!(params[0], RustParam::FrameCall) {
            return Err(err(
                "rust-import.frame",
                format!(
                    "fn `{}` takes `&F0Frame` without the frame={} annotation",
                    a.rust_name, FRAME_FORMAT
                ),
            ));
        }
        if params.contains(&RustParam::Callback)
            && (params.as_slice() != [RustParam::Callback, RustParam::I32, RustParam::I32]
                || a.form != "pure"
                || a.ret.as_deref() != Some("i32"))
        {
            return Err(err(
                "rust-import.callback",
                format!("fn `{}` needs (&F0Callback, i32, i32) -> i32", a.rust_name),
            ));
        }
        let completion = match a.form.as_str() {
            "complete_sync" => Some(RustCompletion::Sync),
            "complete_async" => Some(RustCompletion::Async),
            "complete_event" => Some(match a.ret.as_deref() {
                Some("unit") => RustCompletion::EventUnit,
                Some("view") => RustCompletion::EventView,
                _ => RustCompletion::Event,
            }),
            _ => None,
        };
        if matches!(
            completion,
            Some(RustCompletion::Sync | RustCompletion::Async)
        ) && (params != [RustParam::I32] || ret_kind != "i32")
        {
            return Err(err(
                "rust-import.completion",
                format!(
                    "fn `{}` needs (i32) -> i32 for a completion port",
                    a.rust_name
                ),
            ));
        }
        // PLAN-1007 C01: the event start shape is its own named domain.
        let host_lanes = params
            .iter()
            .filter(|p| matches!(p, RustParam::EventCtx | RustParam::EventPort))
            .count();
        if matches!(
            completion,
            Some(RustCompletion::Event | RustCompletion::EventUnit | RustCompletion::EventView)
        ) {
            let source_args = &params[params.len().min(2)..];
            let shape_ok = params.first() == Some(&RustParam::EventCtx)
                && params.get(1) == Some(&RustParam::EventPort)
                && (1..=4).contains(&source_args.len())
                && source_args.iter().all(|p| *p == RustParam::I32);
            // The return is the START status whatever `ret` says: `ret=unit`
            // only declares the awaited value.
            if !shape_ok || ret_kind != "i32" {
                return Err(err(
                    "rust-import.completion",
                    format!(
                        "fn `{}` needs (ctx: i64, port: u64, i32...) -> i32 (1-4 source arguments) for an event port; return 0 = accepted, negative = refused (positive is reserved for a failed start)",
                        a.rust_name
                    ),
                ));
            }
        } else if host_lanes > 0 {
            return Err(err(
                "rust-import.domain",
                format!(
                    "fn `{}` takes the event host lanes `(ctx: i64, port: u64)` but is not annotated `form=complete_event`",
                    a.rust_name
                ),
            ));
        }
        let (structured_error, inner_ret) = match a.ret.as_deref() {
            Some(r) if r.starts_with("result:") => {
                (Some(StructuredReturn::ResultI32), Some(r.trim_start_matches("result:")))
            }
            Some(r) if r.starts_with("option:") => {
                (Some(StructuredReturn::Option), Some(r.trim_start_matches("option:")))
            }
            other => (None, other),
        };
        let eff_errors = if structured_error.is_some() && a.errors.is_empty() {
            vec![("err".to_string(), -1)]
        } else {
            a.errors.clone()
        };
        let form = match (a.form.as_str(), inner_ret, ret_kind.as_str()) {
            ("owned_open" | "owned_borrow" | "owned_close", None, _) if owned.is_some() => {
                RustFnForm::PureI32
            }
            ("pure", Some("i32"), "i32") => RustFnForm::PureI32,
            ("pure", Some("bool"), "bool") => RustFnForm::PureBool,
            ("pure", Some("u32"), "u32") => RustFnForm::PureU32,
            ("pure", Some("i64"), "i64") => RustFnForm::PureI64,
            ("pure", Some("u64"), "u64") => RustFnForm::PureU64,
            ("pure", Some("f32"), "f32") => RustFnForm::PureF32,
            ("pure", Some("f64"), "f64") => RustFnForm::PureF64,
            ("pure", Some("char"), "char") => RustFnForm::PureChar,
            ("pure", Some("void" | "unit"), "()" | "") => RustFnForm::PureVoid,
            ("pure", Some("Str"), "String") => RustFnForm::PureOwnedStr,
            ("pure", Some("Bytes"), "Vec<u8>") => RustFnForm::PureOwnedBytes,
            ("complete_sync" | "complete_async" | "complete_event", None, "i32")
            | ("complete_event", Some("unit" | "view"), "i32") => RustFnForm::PureI32,
            ("pure", Some(s), got) if s.starts_with("handle:") => {
                let hname = s.trim_start_matches("handle:");
                let Some(def) = handles_map.get(hname) else {
                    return Err(err(
                        "rust-import.domain",
                        format!("fn `{}` references undeclared handle `{hname}`", a.rust_name),
                    ));
                };
                if got != format!("Box<{hname}>") {
                    return Err(err(
                        "rust-import.domain",
                        format!("fn `{}` annotation ret={s} mismatches `-> {got}`", a.rust_name),
                    ));
                }
                RustFnForm::PureTypedHandle { def: def.clone() }
            }
            ("fallible", None | Some("i32"), "Option<i32>") => RustFnForm::FallibleI32 {
                errors: eff_errors,
                is_result: false,
            },
            ("fallible", Some("i32"), "Result<i32,i32>") => RustFnForm::FallibleI32 {
                errors: eff_errors,
                is_result: true,
            },
            ("fallible", Some("Str"), "Option<String>") => RustFnForm::FallibleOwnedStr {
                errors: eff_errors,
                is_result: false,
            },
            ("fallible", Some("Str"), "Result<String,i32>") => RustFnForm::FallibleOwnedStr {
                errors: eff_errors,
                is_result: true,
            },
            ("fallible", Some("Bytes"), "Option<Vec<u8>>") => RustFnForm::FallibleOwnedBytes {
                errors: eff_errors,
                is_result: false,
            },
            ("fallible", Some("Bytes"), "Result<Vec<u8>,i32>") => RustFnForm::FallibleOwnedBytes {
                errors: eff_errors,
                is_result: true,
            },
            ("fallible", Some("void" | "unit"), "Result<(),i32>") => RustFnForm::FallibleVoid {
                is_result: true,
                errors: eff_errors,
            },
            ("fallible", None | Some("bool"), "Option<bool>") => RustFnForm::FallibleWide {
                ret: WideScalarKind::Bool,
                errors: eff_errors,
                is_result: false,
            },
            ("fallible", Some("bool"), "Result<bool,i32>") => RustFnForm::FallibleWide {
                ret: WideScalarKind::Bool,
                errors: eff_errors,
                is_result: true,
            },
            ("fallible", None | Some("u32"), "Option<u32>") => RustFnForm::FallibleWide {
                ret: WideScalarKind::U32,
                errors: eff_errors,
                is_result: false,
            },
            ("fallible", Some("u32"), "Result<u32,i32>") => RustFnForm::FallibleWide {
                ret: WideScalarKind::U32,
                errors: eff_errors,
                is_result: true,
            },
            ("fallible", None | Some("i64"), "Option<i64>") => RustFnForm::FallibleWide {
                ret: WideScalarKind::I64,
                errors: eff_errors,
                is_result: false,
            },
            ("fallible", Some("i64"), "Result<i64,i32>") => RustFnForm::FallibleWide {
                ret: WideScalarKind::I64,
                errors: eff_errors,
                is_result: true,
            },
            ("fallible", None | Some("u64"), "Option<u64>") => RustFnForm::FallibleWide {
                ret: WideScalarKind::U64,
                errors: eff_errors,
                is_result: false,
            },
            ("fallible", Some("u64"), "Result<u64,i32>") => RustFnForm::FallibleWide {
                ret: WideScalarKind::U64,
                errors: eff_errors,
                is_result: true,
            },
            ("fallible", None | Some("f32"), "Option<f32>") => RustFnForm::FallibleWide {
                ret: WideScalarKind::F32,
                errors: eff_errors,
                is_result: false,
            },
            ("fallible", Some("f32"), "Result<f32,i32>") => RustFnForm::FallibleWide {
                ret: WideScalarKind::F32,
                errors: eff_errors,
                is_result: true,
            },
            ("fallible", None | Some("f64"), "Option<f64>") => RustFnForm::FallibleWide {
                ret: WideScalarKind::F64,
                errors: eff_errors,
                is_result: false,
            },
            ("fallible", Some("f64"), "Result<f64,i32>") => RustFnForm::FallibleWide {
                ret: WideScalarKind::F64,
                errors: eff_errors,
                is_result: true,
            },
            ("fallible", None | Some("char"), "Option<char>") => RustFnForm::FallibleWide {
                ret: WideScalarKind::Char,
                errors: eff_errors,
                is_result: false,
            },
            ("fallible", Some("char"), "Result<char,i32>") => RustFnForm::FallibleWide {
                ret: WideScalarKind::Char,
                errors: eff_errors,
                is_result: true,
            },
            ("pure", want, got) if repr_structs.contains_key(got) && structured_error.is_none() => {
                if let Some(w) = want {
                    let expect = format!("struct:{got}");
                    if w != expect {
                        return Err(err(
                            "rust-import.domain",
                            format!("fn `{}` annotation ret={w} mismatches `-> {got}`", a.rust_name),
                        ));
                    }
                }
                RustFnForm::PureStruct {
                    def: repr_structs[got].clone(),
                }
            }
            ("pure", want, got) if repr_enums.contains_key(got) && structured_error.is_none() => {
                if let Some(w) = want {
                    let expect = format!("enum:{got}");
                    if w != expect {
                        return Err(err(
                            "rust-import.domain",
                            format!("fn `{}` annotation ret={w} mismatches `-> {got}`", a.rust_name),
                        ));
                    }
                }
                RustFnForm::PureEnum {
                    def: repr_enums[got].clone(),
                }
            }
            ("fallible", want, got)
                if got.starts_with("Result<") && got.ends_with(",i32>") =>
            {
                let inner = got
                    .strip_prefix("Result<")
                    .and_then(|s| s.strip_suffix(",i32>"))
                    .unwrap_or("");
                if let Some(hname) = inner
                    .strip_prefix("Box<")
                    .and_then(|s| s.strip_suffix('>'))
                {
                    let Some(def) = handles_map.get(hname) else {
                        return Err(err(
                            "rust-import.domain",
                            format!("fn `{}` returns undeclared handle `{hname}`", a.rust_name),
                        ));
                    };
                    if let Some(w) = want {
                        if w != format!("handle:{hname}") {
                            return Err(err(
                                "rust-import.domain",
                                format!("fn `{}` annotation ret={w} mismatches `-> {got}`", a.rust_name),
                            ));
                        }
                    }
                    RustFnForm::FallibleTypedHandle {
                        def: def.clone(),
                        is_result: true,
                        errors: eff_errors,
                    }
                } else if let Some(def) = repr_structs.get(inner) {
                    if let Some(w) = want {
                        if w != format!("struct:{inner}") {
                            return Err(err(
                                "rust-import.domain",
                                format!("fn `{}` annotation ret={w} mismatches `-> {got}`", a.rust_name),
                            ));
                        }
                    }
                    RustFnForm::FallibleStruct {
                        def: def.clone(),
                        is_result: true,
                        errors: eff_errors,
                    }
                } else if let Some(def) = repr_enums.get(inner) {
                    if let Some(w) = want {
                        if w != format!("enum:{inner}") {
                            return Err(err(
                                "rust-import.domain",
                                format!("fn `{}` annotation ret={w} mismatches `-> {got}`", a.rust_name),
                            ));
                        }
                    }
                    RustFnForm::FallibleEnum {
                        def: def.clone(),
                        is_result: true,
                        errors: eff_errors,
                    }
                } else {
                    return Err(err(
                        "rust-import.result-type",
                        format!("fn `{}` returns {got}; map the error set to the fallible status contract (Option<i32> + named codes)", a.rust_name),
                    ));
                }
            }
            ("fallible", want, got)
                if got.starts_with("Option<") && got.ends_with('>') =>
            {
                let inner = got
                    .strip_prefix("Option<")
                    .and_then(|s| s.strip_suffix('>'))
                    .unwrap_or("");
                if let Some(hname) = inner
                    .strip_prefix("Box<")
                    .and_then(|s| s.strip_suffix('>'))
                {
                    let Some(def) = handles_map.get(hname) else {
                        return Err(err(
                            "rust-import.domain",
                            format!("fn `{}` returns undeclared handle `{hname}`", a.rust_name),
                        ));
                    };
                    if let Some(w) = want {
                        if w != format!("handle:{hname}") {
                            return Err(err(
                                "rust-import.domain",
                                format!("fn `{}` annotation ret={w} mismatches `-> {got}`", a.rust_name),
                            ));
                        }
                    }
                    RustFnForm::FallibleTypedHandle {
                        def: def.clone(),
                        is_result: false,
                        errors: eff_errors,
                    }
                } else if let Some(def) = repr_structs.get(inner) {
                    if let Some(w) = want {
                        if w != format!("struct:{inner}") {
                            return Err(err(
                                "rust-import.domain",
                                format!("fn `{}` annotation ret={w} mismatches `-> {got}`", a.rust_name),
                            ));
                        }
                    }
                    RustFnForm::FallibleStruct {
                        def: def.clone(),
                        is_result: false,
                        errors: eff_errors,
                    }
                } else if let Some(def) = repr_enums.get(inner) {
                    if let Some(w) = want {
                        if w != format!("enum:{inner}") {
                            return Err(err(
                                "rust-import.domain",
                                format!("fn `{}` annotation ret={w} mismatches `-> {got}`", a.rust_name),
                            ));
                        }
                    }
                    RustFnForm::FallibleEnum {
                        def: def.clone(),
                        is_result: false,
                        errors: eff_errors,
                    }
                } else {
                    return Err(err(
                        "rust-import.domain",
                        format!("fn `{}` returns `{got}` outside domain", a.rust_name),
                    ));
                }
            }
            (form, want, got) => {
                return Err(err(
                    "rust-import.domain",
                    format!(
                        "fn `{}`: annotation form `{}` (ret {:?}) does not match the Rust signature `-> {}` in the frozen F0 domain",
                        a.rust_name, form, want, got
                    ),
                ))
            }
        };
        if let Some(sr) = structured_error {
            let matches_rust_kind = match sr {
                StructuredReturn::ResultI32 => matches!(
                    form,
                    RustFnForm::FallibleI32 { is_result: true, .. }
                        | RustFnForm::FallibleWide { is_result: true, .. }
                        | RustFnForm::FallibleOwnedStr { is_result: true, .. }
                        | RustFnForm::FallibleOwnedBytes { is_result: true, .. }
                        | RustFnForm::FallibleStruct { is_result: true, .. }
                        | RustFnForm::FallibleEnum { is_result: true, .. }
                        | RustFnForm::FallibleTypedHandle { is_result: true, .. }
                        | RustFnForm::FallibleVoid { is_result: true, .. }
                ),
                StructuredReturn::Option => matches!(
                    form,
                    RustFnForm::FallibleI32 { is_result: false, .. }
                        | RustFnForm::FallibleWide { is_result: false, .. }
                        | RustFnForm::FallibleOwnedStr { is_result: false, .. }
                        | RustFnForm::FallibleOwnedBytes { is_result: false, .. }
                        | RustFnForm::FallibleStruct { is_result: false, .. }
                        | RustFnForm::FallibleEnum { is_result: false, .. }
                        | RustFnForm::FallibleTypedHandle { is_result: false, .. }
                        | RustFnForm::FallibleVoid { is_result: false, .. }
                ),
            };
            if !matches_rust_kind {
                return Err(err(
                    "rust-import.domain",
                    format!(
                        "fn `{}`: structured return annotation (`{}`) mismatches Rust `-> {}`",
                        a.rust_name,
                        sr.spell(),
                        ret_kind
                    ),
                ));
            }
        }
        // A Linux async export has three trailing arguments and no out
        // pointer. Never project an ordinary synchronous shim as that ABI.
        if a.async_completion
            && linux_target(&target)
            && (completion.is_some()
                || structured_error.is_some()
                || owned.is_some()
                || a.frame.is_some()
                || !matches!(form, RustFnForm::PureI32 | RustFnForm::FallibleI32 { .. })
                || !params.iter().all(|p| {
                    matches!(
                        p,
                        RustParam::I32
                            | RustParam::I64
                            | RustParam::U32
                            | RustParam::U64
                            | RustParam::F32
                            | RustParam::F64
                            | RustParam::Bool
                            | RustParam::Char
                    )
                }))
        {
            return Err(err(
                "rust-import.async",
                "Linux async requires scalar inputs and an i32 result",
            ));
        }
        let export = sanitize_symbol(&a.symbol)?;
        if functions
            .iter()
            .any(|f: &RustFnEntry| f.symbol == a.symbol || f.rust_name == a.rust_name)
        {
            return Err(err(
                "rust-import.duplicate",
                format!("duplicate fn annotation `{}`", a.rust_name),
            ));
        }
        functions.push(RustFnEntry {
            rust_name: a.rust_name,
            symbol: a.symbol,
            export,
            form,
            params,
            frame: a.frame.clone(),
            owned,
            completion,
            structured_error,
            async_completion: a.async_completion,
            impl_call: None,
        });
    }
    validate_owned_entries(&functions)?;
    Ok(RustProviderManifest {
        format: IMPORT_FORMAT.into(),
        provider,
        interface_version,
        target,
        profile,
        functions,
        handles: handles_vec,
    })
}

fn parse_handle_annotation(body: &str, idx: usize) -> Result<(String, Option<String>), ImportError> {
    let mut parts = body.split_whitespace();
    let name = parts.next().unwrap_or_default().to_string();
    if !is_rust_ident(&name) {
        return Err(err(
            "rust-import.annotation",
            format!("handle annotation needs a Rust identifier (line {})", idx + 1),
        ));
    }
    let mut drop_opt = None;
    for part in parts {
        if let Some(v) = part.strip_prefix("drop=") {
            if drop_opt.replace(v.to_string()).is_some() {
                return Err(err(
                    "rust-import.annotation",
                    format!("duplicate drop= in handle `{name}` (line {})", idx + 1),
                ));
            }
        } else {
            return Err(err(
                "rust-import.annotation",
                format!("unknown handle annotation field `{part}` (line {})", idx + 1),
            ));
        }
    }
    Ok((name, drop_opt))
}

struct FnAnnotation {
    rust_name: String,
    symbol: String,
    form: String,
    ret: Option<String>,
    errors: Vec<(String, i32)>,
    frame: Option<String>,
    owned_type: Option<String>,
    storable_callbacks: Vec<String>,
    async_completion: bool,
}

fn parse_provider_header(
    body: &str,
    idx: usize,
) -> Result<(String, String, String, String), ImportError> {
    // `<id>/<version> target=<t> profile=<p>`
    let mut parts = body.split_whitespace();
    let id_slash_ver = parts.next().ok_or_else(|| {
        err(
            "rust-import.header",
            format!(
                "provider annotation needs `<id>/<version>` (line {})",
                idx + 1
            ),
        )
    })?;
    let (id, ver) = id_slash_ver.split_once('/').ok_or_else(|| {
        err(
            "rust-import.header",
            format!(
                "provider identity must be `<id>/<version>` (line {})",
                idx + 1
            ),
        )
    })?;
    let mut target = None;
    let mut profile = None;
    for part in parts {
        if let Some(v) = part.strip_prefix("target=") {
            target = Some(v.to_string());
        } else if let Some(v) = part.strip_prefix("profile=") {
            profile = Some(v.to_string());
        } else {
            return Err(err(
                "rust-import.header",
                format!(
                    "unknown provider annotation field `{part}` (line {})",
                    idx + 1
                ),
            ));
        }
    }
    let target = target.ok_or_else(|| {
        err(
            "rust-import.header",
            format!("provider annotation needs target= (line {})", idx + 1),
        )
    })?;
    let profile = profile.ok_or_else(|| {
        err(
            "rust-import.header",
            format!("provider annotation needs profile= (line {})", idx + 1),
        )
    })?;
    Ok((id.to_string(), ver.to_string(), target, profile))
}

fn parse_fn_annotation(body: &str, idx: usize) -> Result<FnAnnotation, ImportError> {
    // `<rust_name> symbol=<sym> form=pure ret=i32|bool`
    // `<rust_name> symbol=<sym> form=fallible errors=name:-code[,name:-code...]`
    let mut parts = body.split_whitespace();
    let rust_name = parts.next().unwrap_or_default().to_string();
    if rust_name.is_empty()
        || !rust_name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return Err(err(
            "rust-import.annotation",
            format!("fn annotation needs a Rust name (line {})", idx + 1),
        ));
    }
    let mut symbol = None;
    let mut form = None;
    let mut ret = None;
    let mut errors = Vec::new();
    let mut frame = None;
    let mut owned_type = None;
    let mut storable_callbacks: Vec<String> = Vec::new();
    let mut async_completion = false;
    for part in parts {
        if let Some(v) = part.strip_prefix("symbol=") {
            symbol = Some(v.to_string());
        } else if let Some(v) = part.strip_prefix("form=") {
            form = Some(v.to_string());
        } else if let Some(v) = part.strip_prefix("ret=") {
            ret = Some(v.to_string());
        } else if let Some(v) = part.strip_prefix("owned=") {
            let valid = v
                .bytes()
                .next()
                .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
                && v.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
            if !valid || owned_type.replace(v.to_owned()).is_some() {
                return Err(err(
                    "rust-import.owned",
                    format!("invalid or duplicate owned type (line {})", idx + 1),
                ));
            }
        } else if let Some(v) = part.strip_prefix("frame=") {
            if !FRAME_FORMATS.contains(&v) {
                return Err(err(
                    "rust-import.frame",
                    format!(
                        "frame `{v}` is not a frozen tag-frame encoding ({}) (line {})",
                        FRAME_FORMATS.join(" | "),
                        idx + 1
                    ),
                ));
            }
            frame = Some(v.to_string());
        } else if let Some(v) = part.strip_prefix("storable=") {
            for p in v.split(',') {
                let p = p.trim();
                if !p.is_empty() {
                    storable_callbacks.push(p.to_string());
                }
            }
        } else if part == "storable" {
            storable_callbacks.push("*".to_string());
        } else if part == "async" || part == "async=true" {
            async_completion = true;
        } else if let Some(v) = part.strip_prefix("errors=") {
            for pair in v.split(',') {
                let (name, code) = pair.split_once(':').ok_or_else(|| {
                    err(
                        "rust-import.annotation",
                        format!("error codes must be `name:-code` pairs (line {})", idx + 1),
                    )
                })?;
                let code: i32 = code.parse().map_err(|_| {
                    err(
                        "rust-import.annotation",
                        format!("error code `{code}` is not an i32 (line {})", idx + 1),
                    )
                })?;
                if code >= 0 {
                    return Err(err(
                        "rust-import.annotation",
                        format!("status codes must be negative (line {})", idx + 1),
                    ));
                }
                errors.push((name.to_string(), code));
            }
        } else {
            return Err(err(
                "rust-import.annotation",
                format!("unknown fn annotation field `{part}` (line {})", idx + 1),
            ));
        }
    }
    let symbol = symbol.ok_or_else(|| {
        err(
            "rust-import.annotation",
            format!("fn annotation needs symbol= (line {})", idx + 1),
        )
    })?;
    let is_structured = ret
        .as_deref()
        .is_some_and(|r| r.starts_with("result:") || r.starts_with("option:"));
    let form = match form {
        Some(f) => f,
        None if is_structured => "fallible".to_string(),
        None => {
            return Err(err(
                "rust-import.annotation",
                format!("fn annotation needs form= (line {})", idx + 1),
            ))
        }
    };
    let owned_form = matches!(form.as_str(), "owned_open" | "owned_borrow" | "owned_close");
    if owned_form {
        if owned_type.is_none() || frame.is_some() || ret.is_some() || !errors.is_empty() {
            return Err(err(
                "rust-import.owned",
                format!(
                    "{form} needs owned=Type and a matching Rust signature (line {})",
                    idx + 1
                ),
            ));
        }
    } else if matches!(
        form.as_str(),
        "complete_sync" | "complete_async" | "complete_event"
    ) {
        // An event start may declare `ret=unit` (no awaited value) or
        // `ret=view` (awaited `ForeignView` handle). The start status stays i32.
        let event_ret = form == "complete_event" && matches!(ret.as_deref(), Some("unit" | "view"));
        if owned_type.is_some()
            || frame.is_some()
            || (ret.is_some() && !event_ret)
            || !errors.is_empty()
        {
            return Err(err(
                "rust-import.completion",
                format!(
                    "{form} needs a standalone (i32) -> i32 signature (line {})",
                    idx + 1
                ),
            ));
        }
    } else if owned_type.is_some() || !matches!(form.as_str(), "pure" | "fallible") {
        return Err(err(
            "rust-import.domain",
            format!("form `{form}` is outside the F0 domain (line {})", idx + 1),
        ));
    }
    if form == "fallible" && errors.is_empty() && !is_structured {
        return Err(err(
            "rust-import.annotation",
            format!("fallible fns need named error codes (line {})", idx + 1),
        ));
    }
    if form == "pure" && ret.is_none() {
        return Err(err(
            "rust-import.annotation",
            format!("pure fns need ret=i32|bool (line {})", idx + 1),
        ));
    }
    Ok(FnAnnotation {
        rust_name,
        symbol,
        form,
        ret,
        errors,
        frame,
        owned_type,
        storable_callbacks,
        async_completion,
    })
}

fn require_owned_signature(
    source: &str,
    a: &FnAnnotation,
    type_name: &str,
) -> Result<(Vec<RustParam>, RustOwnedEntry), ImportError> {
    let (params, ret) = public_fn_shape(source, &a.rust_name)?;
    let params = params.trim();
    let param_type = if params.is_empty() {
        String::new()
    } else {
        params
            .split_once(':')
            .map(|(_, ty)| ty.split_whitespace().collect::<String>())
            .unwrap_or_else(|| "?".into())
    };
    let ret: String = ret.split_whitespace().collect();
    let boxed = format!("Box<{type_name}>");
    let borrowed = format!("&{type_name}");
    let (params, role) = match (a.form.as_str(), param_type.as_str(), ret.as_str()) {
        ("owned_open", "&str", result) if result == boxed => {
            (vec![RustParam::ViewUtf8], RustOwnedRole::OpenText)
        }
        ("owned_open", "i32", result) if result == boxed => {
            (vec![RustParam::I32], RustOwnedRole::OpenI32)
        }
        ("owned_open", "", result) if result == boxed => (vec![], RustOwnedRole::OpenUnit),
        ("owned_borrow", param, "i32") if param == borrowed => {
            (vec![RustParam::OwnedHandle], RustOwnedRole::Borrow)
        }
        ("owned_close", param, "i32") if param == boxed => {
            (vec![RustParam::OwnedHandle], RustOwnedRole::Close)
        }
        _ => {
            return Err(err(
                "rust-import.owned",
                format!(
                    "fn `{}` signature is incompatible with {} owned={type_name}",
                    a.rust_name, a.form
                ),
            ))
        }
    };
    Ok((
        params,
        RustOwnedEntry {
            type_name: type_name.into(),
            role,
        },
    ))
}

fn validate_owned_entries(functions: &[RustFnEntry]) -> Result<(), ImportError> {
    let mut resources = std::collections::BTreeMap::<&str, (bool, usize)>::new();
    for owned in functions.iter().filter_map(|f| f.owned.as_ref()) {
        let (has_open, closes) = resources.entry(&owned.type_name).or_default();
        match owned.role {
            RustOwnedRole::OpenText | RustOwnedRole::OpenI32 | RustOwnedRole::OpenUnit => {
                *has_open = true
            }
            RustOwnedRole::Close => *closes += 1,
            RustOwnedRole::Borrow => {}
        }
    }
    for (type_name, (has_open, closes)) in resources {
        if !has_open || closes != 1 {
            return Err(err(
                "rust-import.owned-lifecycle",
                format!("owned {type_name} needs an opener and exactly one consuming close"),
            ));
        }
    }
    Ok(())
}

fn is_provider_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// Symbols are versioned dotted spellings (`f0.text.byte_len.v1`); the
/// C export name is the sanitized form (`f0_text_byte_len_v1`).
fn sanitize_symbol(symbol: &str) -> Result<String, ImportError> {
    let valid = !symbol.is_empty()
        && symbol
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '_')
        && symbol.contains('.');
    if !valid {
        return Err(err(
            "rust-import.symbol",
            format!("symbol `{symbol}` must be a dotted lowercase versioned spelling"),
        ));
    }
    Ok(symbol.replace('.', "_"))
}

/// T-11 shape audit over the WHOLE provider source: shapes outside the
/// importable domain are NAMED per-row rejections (owned text/lists,
/// generics on any fn, async fns, trait objects, mutable borrows) —
/// closing the String/Vec/Result/future boundary rows as named facts.
pub fn audit_rust_shapes(source: &str) -> Result<(), ImportError> {
    for (idx, line) in source.lines().enumerate() {
        let t = line.trim();
        if t.starts_with("async fn") || t.contains(" async fn ") {
            return Err(err(
                "rust-import.future",
                format!("async fn at line {}: futures are outside the import domain (T-13 ports own completion)", idx + 1),
            ));
        }
        if t.starts_with("pub fn ")
            && t.contains('<')
            && t.contains('>')
            && t.split('(')
                .next()
                .map(|h| h.contains("fn "))
                .unwrap_or(false)
            && t.contains(" -> ")
        {
            // a generic fn head: `pub fn name<T...>(...`
            let head = t.split('(').next().unwrap_or("");
            if head.contains('<') {
                return Err(err(
                    "rust-import.generics",
                    format!("generic fn at line {}: import the CONCRETE instances (annotation on the monomorphic fn)", idx + 1),
                ));
            }
        }
        if t.contains("dyn ") {
            return Err(err(
                "rust-import.trait-object",
                format!(
                    "trait object at line {}: trait objects never cross the C boundary",
                    idx + 1
                ),
            ));
        }
    }
    Ok(())
}

/// The provider source must really declare `pub fn <name>(<params>) -> T`
/// with params drawn from the frozen T-11 domain — at most ONE borrowed
/// `&str` plus i32/bool scalars (any order); returns `i32`/`bool` (pure)
/// or `Option<i32>` (fallible). Every shape outside the domain is a
/// NAMED rejection, never a narrowing. Returns (param shapes, ret kind).
fn slice_elem_from_rust_ty(
    s: &str,
    repr_structs: &std::collections::BTreeMap<String, CStructDef>,
) -> Option<SliceElem> {
    match s {
        "i8" => Some(SliceElem::I8),
        "u8" => Some(SliceElem::U8),
        "i16" => Some(SliceElem::I16),
        "u16" => Some(SliceElem::U16),
        "i32" => Some(SliceElem::I32),
        "u32" => Some(SliceElem::U32),
        "i64" => Some(SliceElem::I64),
        "u64" => Some(SliceElem::U64),
        "f32" => Some(SliceElem::F32),
        "f64" => Some(SliceElem::F64),
        "bool" => Some(SliceElem::Bool),
        "char" => Some(SliceElem::Char),
        _ => repr_structs.get(s).map(|d| SliceElem::Rec(d.clone())),
    }
}

fn require_pub_fn_signature(
    source: &str,
    name: &str,
    repr_structs: &std::collections::BTreeMap<String, CStructDef>,
    repr_enums: &std::collections::BTreeMap<String, CEnumDef>,
    handles: &std::collections::BTreeMap<String, OpaqueHandleDef>,
    a_storable: &[String],
    event_mode: bool,
) -> Result<(Vec<RustParam>, String), ImportError> {
    let (params_text, ret) = public_fn_shape(source, name)?;
    let mut params = Vec::new();
    let mut raw_pairs: Vec<(&str, &str)> = Vec::new();
    let mut out_bufs = 0usize;
    if !params_text.is_empty() {
        let raw_list = split_rust_top_level_commas(params_text);
        let mut p_i = 0usize;
        while p_i < raw_list.len() {
            let param = raw_list[p_i].trim();
            p_i += 1;
            let (param_name, ty) = split_rust_param_colon(param);
            raw_pairs.push((param_name, ty));
            if let Some(mut cb) = parse_rust_extern_c_fn(ty) {
                let next_is_void_ptr = p_i < raw_list.len()
                    && is_rust_c_void_ptr(split_rust_param_colon(raw_list[p_i].trim()).1);
                if next_is_void_ptr {
                    if cb.userdata_pos.is_none() {
                        if let Some(raw_pos) = cb
                            .params
                            .iter()
                            .rposition(|v| matches!(v, ace_foreign_contract::resource::CallbackVal::RawPtr))
                        {
                            cb.params.remove(raw_pos);
                            cb.userdata_pos = Some(raw_pos);
                        }
                    }
                    p_i += 1;
                } else if let Some(pos) = cb.userdata_pos.take() {
                    let idx = pos.min(cb.params.len());
                    cb.params.insert(idx, ace_foreign_contract::resource::CallbackVal::RawPtr);
                }
                if a_storable
                    .iter()
                    .any(|s| s == param_name || s == "*")
                {
                    cb.mode = ace_foreign_contract::resource::CallbackMode::Storable;
                }
                params.push(RustParam::GeneralCallback(cb));
                continue;
            }
            let borrowed = ty.strip_prefix('&').unwrap_or(ty);
            let borrowed = borrowed.trim_start_matches('\'').trim();
            let compact_ty: String = ty.split_whitespace().collect();
            if borrowed == "str" {
                params.push(RustParam::ViewUtf8);
                continue;
            }
            if borrowed == "[u8]" || compact_ty == "&[u8]" {
                params.push(RustParam::ViewBytes);
                continue;
            }
            if borrowed == "mut [u8]" || compact_ty == "&mut[u8]" {
                if out_bufs == 1 {
                    return Err(err(
                        "rust-import.domain",
                        format!("fn `{name}` has two writable byte-slice parameters; at most one `&mut [u8]` is importable"),
                    ));
                }
                out_bufs += 1;
                params.push(RustParam::OutBytes);
                continue;
            }
            if borrowed == "F0Frame" {
                // the tag-frame parameter (IF-CALL): only legal as the
                // SINGLE parameter of a frame-declared fn (import()
                // cross-checks the annotation axis)
                params.push(RustParam::FrameCall);
                continue;
            }
            if let Some(inner) = compact_ty.strip_prefix("&mut") {
                if let Some(slice_ty) = inner.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                    if let Some(elem) = slice_elem_from_rust_ty(slice_ty, repr_structs) {
                        params.push(RustParam::TypedSlice {
                            elem,
                            role: ViewRole::Mut,
                        });
                        continue;
                    }
                }
                if let Some(def) = repr_structs.get(inner) {
                    params.push(RustParam::RecPtr {
                        def: def.clone(),
                        role: ViewRole::Mut,
                    });
                    continue;
                }
                if let Some(def) = handles.get(inner) {
                    params.push(RustParam::TypedHandle {
                        def: def.clone(),
                        consume: false,
                        is_mut: true,
                    });
                    continue;
                }
            } else if let Some(inner) = compact_ty.strip_prefix('&') {
                if let Some(slice_ty) = inner.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                    if let Some(elem) = slice_elem_from_rust_ty(slice_ty, repr_structs) {
                        params.push(RustParam::TypedSlice {
                            elem,
                            role: ViewRole::Const,
                        });
                        continue;
                    }
                }
                if let Some(def) = repr_structs.get(inner) {
                    params.push(RustParam::RecPtr {
                        def: def.clone(),
                        role: ViewRole::Const,
                    });
                    continue;
                }
                if let Some(def) = handles.get(inner) {
                    params.push(RustParam::TypedHandle {
                        def: def.clone(),
                        consume: false,
                        is_mut: false,
                    });
                    continue;
                }
            } else if let Some(inner) = compact_ty.strip_prefix("*const") {
                let elem = slice_elem_from_rust_ty(inner, repr_structs).unwrap_or(SliceElem::U8);
                params.push(RustParam::RawPtr {
                    elem,
                    mutable: false,
                });
                continue;
            } else if let Some(inner) = compact_ty.strip_prefix("*mut") {
                let elem = slice_elem_from_rust_ty(inner, repr_structs).unwrap_or(SliceElem::U8);
                params.push(RustParam::RawPtr {
                    elem,
                    mutable: true,
                });
                continue;
            } else if let Some(inner) = compact_ty
                .strip_prefix("Box<")
                .and_then(|s| s.strip_suffix('>'))
            {
                if let Some(def) = handles.get(inner) {
                    params.push(RustParam::TypedHandle {
                        def: def.clone(),
                        consume: true,
                        is_mut: false,
                    });
                    continue;
                }
            } else if let Some(def) = repr_structs.get(&compact_ty) {
                params.push(RustParam::RecVal(def.clone()));
                continue;
            } else if let Some(def) = repr_enums.get(&compact_ty) {
                params.push(RustParam::CEnum(def.clone()));
                continue;
            }
            match ty {
                "i32" => params.push(RustParam::I32),
                "u32" => params.push(RustParam::U32),
                "i64" if event_mode => params.push(RustParam::EventCtx),
                "u64" if event_mode => params.push(RustParam::EventPort),
                "i64" => params.push(RustParam::I64),
                "u64" => params.push(RustParam::U64),
                "f32" => params.push(RustParam::F32),
                "f64" => params.push(RustParam::F64),
                "bool" => params.push(RustParam::Bool),
                "char" => params.push(RustParam::Char),
                "&F0Callback" => params.push(RustParam::Callback),
                "String" | "&String" => {
                    return Err(err(
                        "rust-import.owned-text",
                        format!("fn `{name}` takes an owned String; owned text crossing needs the allocator lane (T-13/T-15)"),
                    ))
                }
                "Vec" | _ if ty.starts_with("Vec<") => {
                    return Err(err(
                        "rust-import.owned-list",
                        format!("fn `{name}` takes a Vec; owned lists need their lane (T-13/T-15)"),
                    ))
                }
                _ if ty.starts_with("&mut ") || borrowed.starts_with("mut ") => {
                    return Err(err(
                        "rust-import.mut-borrow",
                        format!("fn `{name}` takes a mutable borrow; mut crossing rides the record-lane roles, not raw &mut"),
                    ))
                }
                _ => {
                    return Err(err(
                        "rust-import.domain",
                        format!("fn `{name}` parameter `{param}` is outside the importable domain (view_utf8 | i32 | bool)"),
                    ))
                }
            }
        }
    }
    if !event_mode
        && raw_pairs
            .windows(2)
            .any(|w| w[0] == ("ctx", "i64") && w[1] == ("port", "u64"))
    {
        return Err(err(
            "rust-import.domain",
            format!(
                "fn `{name}` takes the event host lanes `(ctx: i64, port: u64)` but is not annotated `form=complete_event`"
            ),
        ));
    }
    // PLAN-1007 C01: an event start carries two host lanes; they must
    // lead, exactly once each, and do not count against the frame cap
    // (import() ties their presence to the `complete_event` form).
    let host_lanes = params
        .iter()
        .filter(|p| matches!(p, RustParam::EventCtx | RustParam::EventPort))
        .count();
    if host_lanes > 0
        && (params.as_slice().get(..2) != Some(&[RustParam::EventCtx, RustParam::EventPort])
            || host_lanes != 2)
    {
        return Err(err(
            "rust-import.domain",
            format!(
                "fn `{name}`: an event start takes exactly `(ctx: i64, port: u64)` as its first two parameters"
            ),
        ));
    }
    if host_lanes > 0 {
        if params.len() - host_lanes > 4 {
            return Err(err(
                "rust-import.domain",
                format!(
                    "fn `{name}` has {} parameters; the frozen frame caps at 4",
                    params.len() - host_lanes
                ),
            ));
        }
    } else if params.len() > 16 {
        return Err(err(
            "rust-import.domain",
            format!(
                "fn `{name}` has {} parameters; the FFI domain caps at 16",
                params.len()
            ),
        ));
    }
    let normalized_ret: String = ret.split_whitespace().collect();
    let extra_ret = if normalized_ret == "Result<(),i32>" {
        0
    } else if let Some(def) = repr_structs.get(normalized_ret.as_str()) {
        usize::from(
            def.layout()
                .map(|l| !ace_foreign_contract::resource::win64_is_register_sized(l.size))
                .unwrap_or(true),
        )
    } else {
        usize::from(
            normalized_ret.starts_with("Option<")
                || normalized_ret.starts_with("Result<")
                || normalized_ret == "String"
                || normalized_ret == "Vec<u8>",
        )
    };
    let phys_words: usize = params
        .iter()
        .map(|p| match p {
            RustParam::ViewUtf8
            | RustParam::ViewBytes
            | RustParam::OutBytes
            | RustParam::TypedSlice { .. } => 2,
            _ => 1,
        })
        .sum::<usize>()
        + extra_ret;
    if phys_words > 16 {
        return Err(err(
            "rust-import.domain",
            format!(
                "fn `{name}` requires {phys_words} physical ABI slots; the FFI domain caps at 16"
            ),
        ));
    }
    if repr_structs.contains_key(normalized_ret.as_str())
        || repr_enums.contains_key(normalized_ret.as_str())
    {
        return Ok((params, normalized_ret));
    }
    if let Some(hname) = normalized_ret
        .strip_prefix("Box<")
        .and_then(|s| s.strip_suffix('>'))
    {
        if handles.contains_key(hname) {
            return Ok((params, normalized_ret));
        }
    }
    if let Some(inner) = normalized_ret
        .strip_prefix("Option<")
        .and_then(|s| s.strip_suffix('>'))
    {
        if let Some(hname) = inner.strip_prefix("Box<").and_then(|s| s.strip_suffix('>')) {
            if handles.contains_key(hname) {
                return Ok((params, normalized_ret));
            }
        }
        if repr_structs.contains_key(inner) || repr_enums.contains_key(inner) {
            return Ok((params, normalized_ret));
        }
    }
    if let Some(inner) = normalized_ret
        .strip_prefix("Result<")
        .and_then(|s| s.strip_suffix(",i32>"))
    {
        if let Some(hname) = inner.strip_prefix("Box<").and_then(|s| s.strip_suffix('>')) {
            if handles.contains_key(hname) {
                return Ok((params, normalized_ret));
            }
        }
        if matches!(
            inner,
            "()" | "i32" | "bool" | "u32" | "i64" | "u64" | "f32" | "f64" | "char" | "String" | "Vec<u8>"
        ) || repr_structs.contains_key(inner)
            || repr_enums.contains_key(inner)
        {
            return Ok((params, normalized_ret));
        }
    }
    match normalized_ret.as_str() {
        "i32"
        | "bool"
        | "u32"
        | "i64"
        | "u64"
        | "f32"
        | "f64"
        | "char"
        | "String"
        | "Vec<u8>"
        | "Option<i32>"
        | "Option<bool>"
        | "Option<u32>"
        | "Option<i64>"
        | "Option<u64>"
        | "Option<f32>"
        | "Option<f64>"
        | "Option<char>"
        | "Option<String>"
        | "Option<Vec<u8>>" => Ok((params, normalized_ret)),
        "()" | "" if !event_mode => Ok((params, normalized_ret)),
        other if other.starts_with("Vec<") => Err(err(
            "rust-import.owned-list",
            format!("fn `{name}` returns an owned Vec; owned lists need their lane (T-13/T-15)"),
        )),
        other if other.starts_with("Result<") => Err(err(
            "rust-import.result-type",
            format!("fn `{name}` returns {other}; map the error set to the fallible status contract (Option<i32> + named codes)"),
        )),
        other => Err(err(
            "rust-import.domain",
            format!("fn `{name}` returns `{other}`; importable returns are i32, bool, Option<i32>"),
        )),
    }
}

fn split_rust_param_colon(param: &str) -> (&str, &str) {
    let bytes = param.as_bytes();
    for (idx, &b) in bytes.iter().enumerate() {
        if b == b':' {
            let prev_colon = idx > 0 && bytes[idx - 1] == b':';
            let next_colon = idx + 1 < bytes.len() && bytes[idx + 1] == b':';
            if !prev_colon && !next_colon {
                return (param[..idx].trim(), param[idx + 1..].trim());
            }
        }
    }
    ("", param.trim())
}

fn split_rust_top_level_commas(s: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0usize;
    let mut depth = 0i32;
    let bytes = s.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        match bytes[i] {
            b'(' | b'[' | b'<' => depth += 1,
            b')' | b']' | b'>' if depth > 0 => depth -= 1,
            b'"' => {
                i += 1;
                while i < bytes.len() {
                    if bytes[i] == b'\\' && i + 1 < bytes.len() {
                        i += 2;
                    } else if bytes[i] == b'"' {
                        break;
                    } else {
                        i += 1;
                    }
                }
            }
            b',' if depth == 0 => {
                parts.push(s[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    let tail = s[start..].trim();
    if !tail.is_empty() {
        parts.push(tail);
    }
    parts
}

fn is_rust_c_void_ptr(ty: &str) -> bool {
    let c: String = ty.split_whitespace().collect();
    matches!(
        c.as_str(),
        "*mutc_void"
            | "*constc_void"
            | "*mutstd::ffi::c_void"
            | "*conststd::ffi::c_void"
            | "*mutcore::ffi::c_void"
            | "*constcore::ffi::c_void"
            | "*mutstd::os::raw::c_void"
            | "*conststd::os::raw::c_void"
    )
}

fn is_rust_non_const_c_void_ptr(ty: &str) -> bool {
    let c: String = ty.split_whitespace().collect();
    matches!(
        c.as_str(),
        "*mutc_void"
            | "*mutstd::ffi::c_void"
            | "*mutcore::ffi::c_void"
            | "*mutstd::os::raw::c_void"
    )
}

fn parse_rust_cb_val(ty: &str, allow_unit: bool) -> Option<ace_foreign_contract::resource::CallbackVal> {
    use ace_foreign_contract::resource::CallbackVal;
    let c: String = ty.split_whitespace().collect();
    match c.as_str() {
        "" | "()" if allow_unit => Some(CallbackVal::Void),
        "i32" => Some(CallbackVal::I32),
        "u32" => Some(CallbackVal::U32),
        "i64" => Some(CallbackVal::I64),
        "u64" | "usize" => Some(CallbackVal::U64),
        "f32" => Some(CallbackVal::F32),
        "f64" => Some(CallbackVal::F64),
        "bool" => Some(CallbackVal::Bool),
        "char" => Some(CallbackVal::Char),
        _ if is_rust_c_void_ptr(&c) => Some(CallbackVal::RawPtr),
        _ => None,
    }
}

fn parse_rust_extern_c_fn(ty: &str) -> Option<ace_foreign_contract::resource::CallbackSig> {
    use ace_foreign_contract::resource::{CallbackMode, CallbackSig, CallbackVal};
    let rest = ty.trim();
    let rest = rest.strip_prefix("extern")?.trim_start();
    let rest = rest.strip_prefix("\"C\"")?.trim_start();
    let rest = rest.strip_prefix("fn")?.trim_start();
    let after_open = rest.strip_prefix('(')?;
    let mut depth = 1i32;
    let mut close_idx = None;
    for (idx, ch) in after_open.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    close_idx = Some(idx);
                    break;
                }
            }
            _ => {}
        }
    }
    let close_idx = close_idx?;
    let p_str = after_open[..close_idx].trim();
    let tail = after_open[close_idx + 1..].trim();
    let ret_str = tail.strip_prefix("->").map(|r| r.trim()).unwrap_or("");
    if !tail.is_empty() && !tail.starts_with("->") {
        return None;
    }
    let ret = parse_rust_cb_val(ret_str, true)?;
    let mut raw_params: Vec<(CallbackVal, bool, Option<String>)> = Vec::new();
    if !p_str.is_empty() {
        let items = split_rust_top_level_commas(p_str);
        let mut i = 0;
        while i < items.len() {
            let item = items[i];
            let (pname_raw, pty) = split_rust_param_colon(item);
            let pname = (!pname_raw.is_empty()).then(|| pname_raw.to_string());
            let cpt: String = pty.split_whitespace().collect();
            if i + 1 < items.len() {
                let nty = split_rust_param_colon(items[i + 1]).1;
                let nct: String = nty.split_whitespace().collect();
                if cpt == "*constu8" && (nct == "usize" || nct == "u64") {
                    raw_params.push((CallbackVal::ViewText, false, None));
                    i += 2;
                    continue;
                }
            }
            let non_const = is_rust_non_const_c_void_ptr(pty);
            let val = parse_rust_cb_val(pty, false)?;
            raw_params.push((val, non_const, pname));
            i += 1;
        }
    }
    let named_ud = raw_params.iter().position(|(v, _, pname)| {
        matches!(v, CallbackVal::RawPtr)
            && pname.as_deref().is_some_and(|n| {
                matches!(
                    n,
                    "userdata" | "user_data" | "ctx" | "context" | "ud" | "env"
                )
            })
    });
    let non_const_ptrs: Vec<usize> = raw_params
        .iter()
        .enumerate()
        .filter_map(|(i, (v, nc, _))| {
            if matches!(v, CallbackVal::RawPtr) && *nc {
                Some(i)
            } else {
                None
            }
        })
        .collect();
    let ud_idx = named_ud.or_else(|| if non_const_ptrs.len() == 1 { Some(non_const_ptrs[0]) } else { None });
    let mut params = Vec::with_capacity(raw_params.len());
    let mut userdata_pos = None;
    for (idx, (val, _, _)) in raw_params.into_iter().enumerate() {
        if ud_idx == Some(idx) {
            userdata_pos = Some(params.len());
        } else {
            params.push(val);
        }
    }
    let sig = CallbackSig {
        params,
        ret,
        userdata_pos,
        mode: CallbackMode::Sync,
    };
    sig.validate().ok()?;
    Some(sig)
}

fn public_fn_shape<'a>(source: &'a str, name: &str) -> Result<(&'a str, &'a str), ImportError> {
    let needle = format!("pub fn {name}(");
    let Some(pos) = source.find(&needle) else {
        return Err(err(
            "rust-import.domain",
            format!("annotated fn `{name}` has no `pub fn {name}(` in the provider source"),
        ));
    };
    let after = &source[pos + needle.len()..];
    let mut depth = 1i32;
    let mut close_idx = None;
    for (idx, ch) in after.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    close_idx = Some(idx);
                    break;
                }
            }
            _ => {}
        }
    }
    let Some(close_idx) = close_idx else {
        return Err(err(
            "rust-import.domain",
            format!("cannot find the parameter list end for fn `{name}`"),
        ));
    };
    let (params, rest) = (&after[..close_idx], &after[close_idx + 1..]);
    let trimmed_rest = rest.trim_start();
    if let Some(ret) = trimmed_rest.strip_prefix("->") {
        Ok((
            params.trim(),
            ret.split(['{', ';']).next().unwrap_or_default().trim(),
        ))
    } else if trimmed_rest.starts_with('{') || trimmed_rest.starts_with(';') {
        Ok((params.trim(), ""))
    } else {
        Err(err(
            "rust-import.domain",
            format!("fn `{name}` has no return type"),
        ))
    }
}

/// Generate the C-compatible shim source for the whole provider. The
/// shim file is compiled INTO the provider crate (one build closure,
/// PLAN-967 B-01 seed): `#[no_mangle] extern "C"` exports with the
/// frozen F0 physical frame `fn(data: *const u8, byte_len: u64)`.
///
/// The UTF-8 guarantee is the caller's contract (AV rejects invalid
/// UTF-8 before dispatch); the shim's `from_utf8` panic is the honest
/// defensive boundary, carried out as a host failure — never a silent
/// reinterpretation.
pub fn generate_shim(manifest: &RustProviderManifest) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "// Generated by auto-bindgen rust_import ({IMPORT_FORMAT}) for provider {}/{}.\n",
        manifest.provider, manifest.interface_version
    ));
    out.push_str(
        "// PLAN-967 F0 physical frame: extern \"C\" fn(data: *const u8, byte_len: u64).\n",
    );
    out.push_str(
        "// Panic channel: in-shim catch + exported flag; no unwind crosses the boundary.\n",
    );
    out.push_str("// DO NOT EDIT: regenerate from the annotated provider source.\n\n");
    out.push_str(
        "fn __f0_view(data: *const u8, byte_len: u64) -> &'static str {\n\
         \x20   if byte_len == 0 {\n\
         \x20       return \"\";\n\
         \x20   }\n\
         \x20   if data.is_null() {\n\
         \x20       panic!(\"auto-ffi f0: caller must pass non-null view for non-zero length\");\n\
         \x20   }\n\
         \x20   let bytes = unsafe { std::slice::from_raw_parts(data, byte_len as usize) };\n\
         \x20   match std::str::from_utf8(bytes) {\n\
         \x20       Ok(s) => s,\n\
         \x20       Err(_) => panic!(\"auto-ffi f0: caller must guarantee UTF-8 (foreign.utf8)\"),\n\
         \x20   }\n\
         }\n\n",
    );
    // PLAN-967 F0 panic channel (frozen): NO unwind ever crosses the C
    // boundary (B-03). The shim catches a provider panic IN-UNIT (the
    // same std instance — always catchable) and raises the exported
    // flag; the host observes the flag after each call and converts it
    // to an independent HOST failure. A set flag invalidates the call's
    // return values.
    out.push_str(
        "static __F0_PANIC_FLAG: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);\n\
         \x20#[no_mangle]\n\
         \x20pub extern \"C\" fn f0_panic_flag() -> *mut u32 {\n\
         \x20   &__F0_PANIC_FLAG as *const _ as *mut u32\n\
         }\n\n",
    );
    // PLAN-967 T-03 / PLAN-1474: the native fallible failure transport. On
    // freestanding Linux AArch64 Direct AC links there is no glibc, so emit
    // a direct `exit_group(70)` syscall (no `std::io`/`std::process` pull-in).
    if manifest.target == ace_foreign_contract::plan::LINUX_ARM_TARGET {
        out.push_str(
            "#[no_mangle]\npub extern \"C\" fn ace_foreign_fail(_status: i32) -> ! {\n\
             \x20   unsafe {\n\
             \x20       core::arch::asm!(\n\
             \x20           \"mov x8, #94\",\n\
             \x20           \"mov x0, #70\",\n\
             \x20           \"svc #0\",\n\
             \x20           \"brk #1\",\n\
             \x20           options(noreturn)\n\
             \x20       )\n\
             \x20   }\n\
             }\n\n",
        );
    } else {
        out.push_str(
            "#[no_mangle]\npub extern \"C\" fn ace_foreign_fail(status: i32) -> ! {\n\
             \x20   eprintln!(\"foreign.status={}\", status);\n\
             \x20   std::process::exit(70)\n\
             }\n\n",
        );
    }
    // T-05 F1 (IF-CALL): the tag-frame types + wire decoder ride the
    // shim ONCE when any fn declares frame=p967.frame/1. The types are
    // ordinary pub items of the SAME crate (provider + shim are one flat
    // build closure), so the provider's `frame: &F0Frame` parameter
    // resolves without any dependency.
    if manifest.functions.iter().any(|f| f.frame.is_some()) {
        out.push_str(FRAME_SHIM_PRELUDE);
    }
    if manifest
        .functions
        .iter()
        .any(|f| f.params.contains(&RustParam::Callback))
    {
        out.push_str(CALLBACK_SHIM_PRELUDE);
    }
    if manifest.functions.iter().any(|f| {
        matches!(
            f.completion,
            Some(RustCompletion::Event | RustCompletion::EventUnit | RustCompletion::EventView)
        )
    }) {
        out.push_str(EVENT_SHIM_PRELUDE);
    }
    if manifest
        .functions
        .iter()
        .any(|f| f.params.contains(&RustParam::Char))
    {
        out.push_str(
            "fn __f0_char(raw: u32) -> char {\n\
             \x20   match char::from_u32(raw) {\n\
             \x20       Some(c) => c,\n\
             \x20       None => panic!(\"auto-ffi f0: caller must guarantee valid Unicode scalar (foreign.char)\"),\n\
             \x20   }\n\
             }\n\n",
        );
    }
    if manifest
        .functions
        .iter()
        .any(|f| f.params.contains(&RustParam::ViewBytes))
    {
        out.push_str(
            "fn __f0_bytes(data: *const u8, byte_len: u64) -> &'static [u8] {\n\
             \x20   if byte_len == 0 || data.is_null() {\n\
             \x20       return &[];\n\
             \x20   }\n\
             \x20   unsafe { std::slice::from_raw_parts(data, byte_len as usize) }\n\
             }\n\n",
        );
    }
    if manifest.functions.iter().any(|f| {
        matches!(
            f.form,
            RustFnForm::PureOwnedStr
                | RustFnForm::PureOwnedBytes
                | RustFnForm::FallibleOwnedStr { .. }
                | RustFnForm::FallibleOwnedBytes { .. }
        )
    }) {
        out.push_str(
            "#[repr(C)]\npub struct AceOwnedBuf {\n\
             \x20   pub ptr: *mut u8,\n\
             \x20   pub len: u64,\n\
             \x20   pub cap: u64,\n\
             \x20   pub drop: Option<extern \"C\" fn(*mut u8, u64, u64)>,\n\
             }\n\n\
             extern \"C\" fn __ace_rust_drop_owned_buf(ptr: *mut u8, _len: u64, cap: u64) {\n\
             \x20   if !ptr.is_null() && cap > 0 {\n\
             \x20       unsafe { drop(Vec::<u8>::from_raw_parts(ptr, 0, cap as usize)) };\n\
             \x20   }\n\
             }\n\n\
             fn __ace_rust_vec_to_owned_buf(mut v: Vec<u8>) -> AceOwnedBuf {\n\
             \x20   if v.capacity() == 0 {\n\
             \x20       return AceOwnedBuf { ptr: std::ptr::null_mut(), len: 0, cap: 0, drop: None };\n\
             \x20   }\n\
             \x20   let ptr = v.as_mut_ptr();\n\
             \x20   let len = v.len() as u64;\n\
             \x20   let cap = v.capacity() as u64;\n\
             \x20   std::mem::forget(v);\n\
             \x20   AceOwnedBuf { ptr, len, cap, drop: Some(__ace_rust_drop_owned_buf) }\n\
             }\n\n",
        );
    }
    let mut enum_helpers: std::collections::BTreeMap<String, CEnumDef> = Default::default();
    for f in &manifest.functions {
        for p in &f.params {
            if let RustParam::CEnum(def) = p {
                enum_helpers
                    .entry(def.name.clone())
                    .or_insert_with(|| def.clone());
            }
        }
    }
    for (ename, def) in &enum_helpers {
        let raw_ty = if def.unsigned { "u32" } else { "i32" };
        out.push_str(&format!("fn __f0_enum_{ename}(raw: {raw_ty}) -> {ename} {{\n    match raw {{\n"));
        for (vname, val) in &def.variants {
            if def.unsigned {
                out.push_str(&format!("        {} => {ename}::{vname},\n", *val as u32));
            } else {
                out.push_str(&format!("        {} => {ename}::{vname},\n", *val as i32));
            }
        }
        out.push_str("        _ => panic!(\"auto-ffi f0: invalid enum discriminant\"),\n    }\n}\n\n");
    }
    for h in &manifest.handles {
        if let Some(drop_sym) = &h.drop_symbol {
            let hname = &h.name;
            out.push_str(&format!(
                "#[no_mangle]\npub extern \"C\" fn {drop_sym}(raw: i64) {{\n\
                 \x20   if raw == 0 {{ return; }}\n\
                 \x20   if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe {{\n\
                 \x20       drop(Box::from_raw(raw as *mut {hname}));\n\
                 \x20   }})).is_err() {{\n\
                 \x20       __F0_PANIC_FLAG.store(1, std::sync::atomic::Ordering::SeqCst);\n\
                 \x20   }}\n\
                 }}\n\n"
            ));
        }
    }
    for f in &manifest.functions {
        if matches!(
            f.completion,
            Some(RustCompletion::Event | RustCompletion::EventUnit | RustCompletion::EventView)
        ) {
            emit_event_fn(&mut out, f);
            continue;
        }
        if f.completion.is_some() {
            emit_completion_fn(&mut out, f);
            continue;
        }
        if f.params.contains(&RustParam::Callback) {
            emit_callback_fn(&mut out, f);
            continue;
        }
        if let Some(owned) = &f.owned {
            emit_owned_fn(&mut out, f, owned);
            continue;
        }
        if f.frame.is_some() {
            emit_frame_fn(&mut out, f);
            continue;
        }
        // Preserve exact legacy shim parameter names when matching the F0
        // single-leading-ViewUtf8 shape; emit exact positional C ABI params
        // for general multi-arg / multi-view signatures (`FFI-1A`).
        let mut params_c = String::new();
        let mut args_rust = String::new();
        let views_count = f
            .params
            .iter()
            .filter(|p| matches!(p, RustParam::ViewUtf8))
            .count();
        let legacy_single_leading_view = views_count == 1
            && matches!(f.params.first(), Some(RustParam::ViewUtf8))
            && f.params[1..]
                .iter()
                .all(|p| matches!(p, RustParam::I32 | RustParam::Bool | RustParam::OutBytes))
            && !matches!(
                f.form,
                RustFnForm::PureOwnedStr
                    | RustFnForm::PureOwnedBytes
                    | RustFnForm::FallibleOwnedStr { .. }
                    | RustFnForm::FallibleOwnedBytes { .. }
            );
        if legacy_single_leading_view {
            params_c.push_str("data: *const u8, byte_len: u64");
            args_rust.push_str("__f0_view(data, byte_len)");
            let mut scalar_idx = 0;
            for p in &f.params[1..] {
                match p {
                    RustParam::OutBytes => {
                        params_c.push_str(", dst: *mut u8, cap: u64");
                        args_rust.push_str(
                            ", if cap == 0 || dst.is_null() { &mut [] } else { unsafe { std::slice::from_raw_parts_mut(dst, cap as usize) } }",
                        );
                    }
                    RustParam::I32 => {
                        params_c.push_str(&format!(", p{scalar_idx}: i32"));
                        args_rust.push_str(&format!(", p{scalar_idx}"));
                        scalar_idx += 1;
                    }
                    RustParam::Bool => {
                        params_c.push_str(&format!(", p{scalar_idx}: bool"));
                        args_rust.push_str(&format!(", p{scalar_idx}"));
                        scalar_idx += 1;
                    }
                    RustParam::RecVal(_)
                    | RustParam::RecPtr { .. }
                    | RustParam::CEnum(_)
                    | RustParam::TypedHandle { .. }
                    | RustParam::TypedSlice { .. }
                    | RustParam::RawPtr { .. }
                    | RustParam::I16
                    | RustParam::U16
                    | RustParam::U32
                    | RustParam::I64
                    | RustParam::U64
                    | RustParam::F32
                    | RustParam::F64
                    | RustParam::Char
                    | RustParam::ViewUtf8
                    | RustParam::ViewBytes
                    | RustParam::FrameCall
                    | RustParam::OwnedHandle
                    | RustParam::Callback
                    | RustParam::GeneralCallback(_)
                    | RustParam::EventCtx
                    | RustParam::EventPort => {}
                }
            }
        } else {
            for (i, p) in f.params.iter().enumerate() {
                if !params_c.is_empty() {
                    params_c.push_str(", ");
                    args_rust.push_str(", ");
                }
                match p {
                    RustParam::ViewUtf8 => {
                        params_c.push_str(&format!("d{i}: *const u8, l{i}: u64"));
                        args_rust.push_str(&format!("__f0_view(d{i}, l{i})"));
                    }
                    RustParam::ViewBytes => {
                        params_c.push_str(&format!("d{i}: *const u8, l{i}: u64"));
                        args_rust.push_str(&format!("__f0_bytes(d{i}, l{i})"));
                    }
                    RustParam::OutBytes => {
                        params_c.push_str(&format!("dst{i}: *mut u8, cap{i}: u64"));
                        args_rust.push_str(&format!(
                            "if cap{i} == 0 || dst{i}.is_null() {{ &mut [] }} else {{ unsafe {{ std::slice::from_raw_parts_mut(dst{i}, cap{i} as usize) }} }}"
                        ));
                    }
                    RustParam::I16 => {
                        params_c.push_str(&format!("p{i}: i32"));
                        args_rust.push_str(&format!("p{i} as i16"));
                    }
                    RustParam::U16 => {
                        params_c.push_str(&format!("p{i}: u32"));
                        args_rust.push_str(&format!("p{i} as u16"));
                    }
                    RustParam::I32 => {
                        params_c.push_str(&format!("p{i}: i32"));
                        args_rust.push_str(&format!("p{i}"));
                    }
                    RustParam::U32 => {
                        params_c.push_str(&format!("p{i}: u32"));
                        args_rust.push_str(&format!("p{i}"));
                    }
                    RustParam::I64 => {
                        params_c.push_str(&format!("p{i}: i64"));
                        args_rust.push_str(&format!("p{i}"));
                    }
                    RustParam::U64 => {
                        params_c.push_str(&format!("p{i}: u64"));
                        args_rust.push_str(&format!("p{i}"));
                    }
                    RustParam::F32 => {
                        params_c.push_str(&format!("p{i}: f32"));
                        args_rust.push_str(&format!("p{i}"));
                    }
                    RustParam::F64 => {
                        params_c.push_str(&format!("p{i}: f64"));
                        args_rust.push_str(&format!("p{i}"));
                    }
                    RustParam::Bool => {
                        params_c.push_str(&format!("p{i}: bool"));
                        args_rust.push_str(&format!("p{i}"));
                    }
                    RustParam::Char => {
                        params_c.push_str(&format!("p{i}: u32"));
                        args_rust.push_str(&format!("__f0_char(p{i})"));
                    }
                    RustParam::RecVal(def) => {
                        params_c.push_str(&format!("p{i}: {}", def.name));
                        args_rust.push_str(&format!("p{i}"));
                    }
                    RustParam::RecPtr { def, role } => {
                        if *role == ViewRole::Const {
                            params_c.push_str(&format!("p{i}: *const {}", def.name));
                            args_rust.push_str(&format!("unsafe {{ &*p{i} }}"));
                        } else {
                            params_c.push_str(&format!("p{i}: *mut {}", def.name));
                            args_rust.push_str(&format!("unsafe {{ &mut *p{i} }}"));
                        }
                    }
                    RustParam::CEnum(def) => {
                        let raw_ty = if def.unsigned { "u32" } else { "i32" };
                        params_c.push_str(&format!("p{i}: {raw_ty}"));
                        args_rust.push_str(&format!("__f0_enum_{}(p{i})", def.name));
                    }
                    RustParam::TypedHandle {
                        def,
                        consume,
                        is_mut,
                    } => {
                        let hname = &def.name;
                        params_c.push_str(&format!("p{i}: i64"));
                        if *consume {
                            let unbox = if i == 0
                                && f.impl_call.as_ref().is_some_and(|ic| ic.unbox_self)
                            {
                                "*"
                            } else {
                                ""
                            };
                            args_rust.push_str(&format!(
                                "{{ assert_ne!(p{i}, 0, \"null consumed handle\"); {unbox}unsafe {{ Box::from_raw(p{i} as *mut {hname}) }} }}"
                            ));
                        } else if *is_mut {
                            args_rust.push_str(&format!(
                                "{{ assert_ne!(p{i}, 0, \"null mut handle\"); unsafe {{ &mut *(p{i} as *mut {hname}) }} }}"
                            ));
                        } else {
                            args_rust.push_str(&format!(
                                "{{ assert_ne!(p{i}, 0, \"null handle\"); unsafe {{ &*(p{i} as *const {hname}) }} }}"
                            ));
                        }
                    }
                    RustParam::GeneralCallback(cb) => {
                        let spell_val = |v: &ace_foreign_contract::resource::CallbackVal| -> &'static str {
                            use ace_foreign_contract::resource::CallbackVal;
                            match v {
                                CallbackVal::Void => "()",
                                CallbackVal::I32 => "i32",
                                CallbackVal::U32 | CallbackVal::Char => "u32",
                                CallbackVal::Bool => "bool",
                                CallbackVal::I64 => "i64",
                                CallbackVal::U64 => "u64",
                                CallbackVal::F32 => "f32",
                                CallbackVal::F64 => "f64",
                                CallbackVal::RawPtr => "*mut std::ffi::c_void",
                                CallbackVal::ViewText | CallbackVal::ViewBytes => "*const u8, usize",
                            }
                        };
                        let mut c_fn_params = Vec::new();
                        for (idx, v) in cb.params.iter().enumerate() {
                            if cb.userdata_pos == Some(idx) {
                                c_fn_params.push("*mut std::ffi::c_void");
                            }
                            c_fn_params.push(spell_val(v));
                        }
                        if cb.userdata_pos == Some(cb.params.len()) {
                            c_fn_params.push("*mut std::ffi::c_void");
                        }
                        let ret_part = if matches!(cb.ret, ace_foreign_contract::resource::CallbackVal::Void) {
                            String::new()
                        } else {
                            format!(" -> {}", spell_val(&cb.ret))
                        };
                        params_c.push_str(&format!(
                            "p{i}: extern \"C\" fn({}){ret_part}",
                            c_fn_params.join(", ")
                        ));
                        args_rust.push_str(&format!("unsafe {{ std::mem::transmute(p{i}) }}"));
                        if cb.userdata_pos.is_some() {
                            params_c.push_str(&format!(", p{i}_ud: *mut std::ffi::c_void"));
                            args_rust.push_str(&format!(", p{i}_ud as _"));
                        }
                    }
                    RustParam::TypedSlice { elem, role } => {
                        let rust_elem = match elem {
                            SliceElem::I8 => "i8",
                            SliceElem::U8 => "u8",
                            SliceElem::I16 => "i16",
                            SliceElem::U16 => "u16",
                            SliceElem::I32 => "i32",
                            SliceElem::U32 => "u32",
                            SliceElem::I64 => "i64",
                            SliceElem::U64 => "u64",
                            SliceElem::F32 => "f32",
                            SliceElem::F64 => "f64",
                            SliceElem::Bool => "bool",
                            SliceElem::Char => "char",
                            SliceElem::Rec(d) => d.name.as_str(),
                        };
                        if *role == ViewRole::Const {
                            params_c.push_str(&format!("d{i}: *const {rust_elem}, l{i}: u64"));
                            args_rust.push_str(&format!(
                                "if l{i} == 0 || d{i}.is_null() {{ &[] }} else {{ unsafe {{ std::slice::from_raw_parts(d{i}, l{i} as usize) }} }}"
                            ));
                        } else {
                            params_c.push_str(&format!("d{i}: *mut {rust_elem}, l{i}: u64"));
                            args_rust.push_str(&format!(
                                "if l{i} == 0 || d{i}.is_null() {{ &mut [] }} else {{ unsafe {{ std::slice::from_raw_parts_mut(d{i}, l{i} as usize) }} }}"
                            ));
                        }
                    }
                    RustParam::RawPtr { elem, mutable } => {
                        let rust_elem = match elem {
                            SliceElem::I8 => "i8",
                            SliceElem::U8 => "u8",
                            SliceElem::I16 => "i16",
                            SliceElem::U16 => "u16",
                            SliceElem::I32 => "i32",
                            SliceElem::U32 => "u32",
                            SliceElem::I64 => "i64",
                            SliceElem::U64 => "u64",
                            SliceElem::F32 => "f32",
                            SliceElem::F64 => "f64",
                            SliceElem::Bool => "bool",
                            SliceElem::Char => "char",
                            SliceElem::Rec(d) => d.name.as_str(),
                        };
                        params_c.push_str(&format!("p{i}: u64"));
                        if *mutable {
                            args_rust.push_str(&format!("p{i} as *mut {rust_elem}"));
                        } else {
                            args_rust.push_str(&format!("p{i} as *const {rust_elem}"));
                        }
                    }
                    RustParam::FrameCall
                    | RustParam::OwnedHandle
                    | RustParam::Callback
                    | RustParam::EventCtx
                    | RustParam::EventPort => {}
                }
            }
        }
        let none_code = match &f.form {
            RustFnForm::FallibleI32 { errors, .. }
            | RustFnForm::FallibleWide { errors, .. }
            | RustFnForm::FallibleOwnedStr { errors, .. }
            | RustFnForm::FallibleOwnedBytes { errors, .. }
            | RustFnForm::FallibleStruct { errors, .. }
            | RustFnForm::FallibleEnum { errors, .. }
            | RustFnForm::FallibleTypedHandle { errors, .. }
            | RustFnForm::FallibleVoid { errors, .. } => {
                if errors.is_empty() {
                    -1
                } else {
                    let mut codes: Vec<i32> = errors.iter().map(|(_, c)| *c).collect();
                    codes.sort_unstable();
                    codes[0]
                }
            }
            _ => 0,
        };
        let callee = match &f.impl_call {
            Some(ic) => format!("{}::{}", ic.type_name, ic.method_name),
            None => f.rust_name.clone(),
        };
        let box_return = f.impl_call.as_ref().is_some_and(|ic| ic.box_return);
        let needs_unwind_safe = f.params.iter().any(|p| {
            matches!(
                p,
                RustParam::RecVal(_)
                    | RustParam::RecPtr { .. }
                    | RustParam::CEnum(_)
                    | RustParam::TypedHandle { .. }
                    | RustParam::TypedSlice { .. }
                    | RustParam::OutBytes
                    | RustParam::RawPtr { .. }
            )
        }) || matches!(
            f.form,
            RustFnForm::PureTypedHandle { .. } | RustFnForm::FallibleTypedHandle { .. }
        );
        let catch_wrap = |body: &str| -> String {
            if needs_unwind_safe {
                format!("std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {{ {body} }}))")
            } else {
                format!("std::panic::catch_unwind(|| {{ {body} }})")
            }
        };
        if f.async_completion && linux_target(&manifest.target) {
            // Rust source functions are synchronous. Complete inline, which
            // is a legal submission outcome, without retaining any pointers.
            let arms = match f.form {
                RustFnForm::PureI32 => "Ok(v) => done(ctx, 0, v as i64),".into(),
                RustFnForm::FallibleI32 { is_result: true, .. } =>
                    "Ok(Ok(v)) => done(ctx, 0, v as i64), Ok(Err(e)) => done(ctx, if e == 0 { -1 } else { e }, 0),".into(),
                RustFnForm::FallibleI32 { .. } => format!(
                    "Ok(Some(v)) => done(ctx, 0, v as i64), Ok(None) => done(ctx, {none_code}, 0),"
                ),
                _ => unreachable!("validated Linux async result"),
            };
            let sep = if params_c.is_empty() { "" } else { ", " };
            let call = catch_wrap(&format!("{callee}({args_rust})"));
            out.push_str(&format!(r#"#[no_mangle]
pub extern "C" fn {export}({params_c}{sep}done: extern "C" fn(u64, i32, i64), ctx: u64, _cancel: *const u8) -> i32 {{
    match {call} {{
        {arms}
        Err(_) => {{ __F0_PANIC_FLAG.store(1, std::sync::atomic::Ordering::SeqCst); return -1; }}
    }}
    0
}}

"#, export = f.export));
            continue;
        }
        match &f.form {
            RustFnForm::PureI32 => {
                let call = catch_wrap(&format!("{callee}({args_rust})"));
                out.push_str(&format!(
                    "#[no_mangle]\npub extern \"C\" fn {export}({params_c}) -> i32 {{\n    match {call} {{\n        Ok(v) => v,\n        Err(_) => {{ __F0_PANIC_FLAG.store(1, std::sync::atomic::Ordering::SeqCst); 0 }}\n    }}\n}}\n\n",
                    export = f.export,
                ));
            }
            RustFnForm::PureI16 => {
                let call = catch_wrap(&format!("{callee}({args_rust}) as i32"));
                out.push_str(&format!(
                    "#[no_mangle]\npub extern \"C\" fn {export}({params_c}) -> i32 {{\n    match {call} {{\n        Ok(v) => v,\n        Err(_) => {{ __F0_PANIC_FLAG.store(1, std::sync::atomic::Ordering::SeqCst); 0 }}\n    }}\n}}\n\n",
                    export = f.export,
                ));
            }
            RustFnForm::PureU16
            | RustFnForm::PureU32
            | RustFnForm::PureI64
            | RustFnForm::PureU64
            | RustFnForm::PureF32
            | RustFnForm::PureF64
            | RustFnForm::PureChar => {
                let kind = match &f.form {
                    RustFnForm::PureU16 => WideScalarKind::U16,
                    RustFnForm::PureU32 => WideScalarKind::U32,
                    RustFnForm::PureI64 => WideScalarKind::I64,
                    RustFnForm::PureU64 => WideScalarKind::U64,
                    RustFnForm::PureF32 => WideScalarKind::F32,
                    RustFnForm::PureF64 => WideScalarKind::F64,
                    RustFnForm::PureChar => WideScalarKind::Char,
                    _ => unreachable!(),
                };
                let c_ty = kind.c_ty();
                let zero = kind.zero_expr();
                let ret_expr = kind.to_c_expr("v");
                let call = catch_wrap(&format!("{callee}({args_rust})"));
                out.push_str(&format!(
                    "#[no_mangle]\npub extern \"C\" fn {export}({params_c}) -> {c_ty} {{\n    match {call} {{\n        Ok(v) => {ret_expr},\n        Err(_) => {{ __F0_PANIC_FLAG.store(1, std::sync::atomic::Ordering::SeqCst); {zero} }}\n    }}\n}}\n\n",
                    export = f.export,
                ));
            }
            RustFnForm::PureVoid => {
                let call = catch_wrap(&format!("{callee}({args_rust});"));
                out.push_str(&format!(
                    "#[no_mangle]\npub extern \"C\" fn {export}({params_c}) {{\n    match {call} {{\n        Ok(()) => {{}}\n        Err(_) => {{ __F0_PANIC_FLAG.store(1, std::sync::atomic::Ordering::SeqCst); }}\n    }}\n}}\n\n",
                    export = f.export,
                ));
            }
            RustFnForm::PureStruct { def } => {
                let sname = &def.name;
                out.push_str(&format!(
                    "#[no_mangle]\npub extern \"C\" fn {export}({params_c}) -> {sname} {{\n    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {{ {callee}({args_rust}) }})) {{\n        Ok(v) => v,\n        Err(_) => {{ __F0_PANIC_FLAG.store(1, std::sync::atomic::Ordering::SeqCst); unsafe {{ std::mem::MaybeUninit::<{sname}>::zeroed().assume_init() }} }}\n    }}\n}}\n\n",
                    export = f.export,
                ));
            }
            RustFnForm::PureEnum { def } => {
                let raw_ty = if def.unsigned { "u32" } else { "i32" };
                out.push_str(&format!(
                    "#[no_mangle]\npub extern \"C\" fn {export}({params_c}) -> {raw_ty} {{\n    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {{ {callee}({args_rust}) }})) {{\n        Ok(v) => v as {raw_ty},\n        Err(_) => {{ __F0_PANIC_FLAG.store(1, std::sync::atomic::Ordering::SeqCst); 0 }}\n    }}\n}}\n\n",
                    export = f.export,
                ));
            }
            RustFnForm::PureTypedHandle { .. } => {
                let ret_handle = if box_return {
                    format!("Box::into_raw(Box::new({callee}({args_rust}))) as i64")
                } else {
                    format!("Box::into_raw({callee}({args_rust})) as i64")
                };
                let call = catch_wrap(&ret_handle);
                out.push_str(&format!(
                    "#[no_mangle]\npub extern \"C\" fn {export}({params_c}) -> i64 {{\n    match {call} {{\n        Ok(v) => v,\n        Err(_) => {{ __F0_PANIC_FLAG.store(1, std::sync::atomic::Ordering::SeqCst); 0 }}\n    }}\n}}\n\n",
                    export = f.export,
                ));
            }
            RustFnForm::FallibleTypedHandle { is_result, .. } => {
                let out_param = if params_c.is_empty() {
                    "out: *mut i64".to_string()
                } else {
                    ", out: *mut i64".to_string()
                };
                let box_v = if box_return { "Box::new(v)" } else { "v" };
                let ok_arms = if *is_result {
                    format!(
                        "        Ok(Ok(v)) => {{ let raw = Box::into_raw({box_v}) as i64; if !out.is_null() {{ unsafe {{ *out = raw; }} }} 0 }}\n        Ok(Err(e)) => {{ if !out.is_null() {{ unsafe {{ *out = 0; }} }} if e == 0 {{ -1 }} else {{ e }} }}"
                    )
                } else {
                    format!(
                        "        Ok(Some(v)) => {{ let raw = Box::into_raw({box_v}) as i64; if !out.is_null() {{ unsafe {{ *out = raw; }} }} 0 }}\n        Ok(None) => {{ if !out.is_null() {{ unsafe {{ *out = 0; }} }} {none_code} }}"
                    )
                };
                let call = catch_wrap(&format!("{callee}({args_rust})"));
                out.push_str(&format!(
                    "#[no_mangle]\npub extern \"C\" fn {export}({params_c}{out_param}) -> i32 {{\n    match {call} {{\n{ok_arms}\n        Err(_) => {{ if !out.is_null() {{ unsafe {{ *out = 0; }} }} __F0_PANIC_FLAG.store(1, std::sync::atomic::Ordering::SeqCst); {none_code} }}\n    }}\n}}\n\n",
                    export = f.export,
                ));
            }
            RustFnForm::FallibleVoid { is_result, .. } => {
                let ok_arms = if *is_result {
                    "        Ok(Ok(())) => 0,\n        Ok(Err(e)) => if e == 0 { -1 } else { e },".to_string()
                } else {
                    format!("        Ok(Some(())) => 0,\n        Ok(None) => {none_code},")
                };
                let call = catch_wrap(&format!("{callee}({args_rust})"));
                out.push_str(&format!(
                    "#[no_mangle]\npub extern \"C\" fn {export}({params_c}) -> i32 {{\n    match {call} {{\n{ok_arms}\n        Err(_) => {{ __F0_PANIC_FLAG.store(1, std::sync::atomic::Ordering::SeqCst); {none_code} }}\n    }}\n}}\n\n",
                    export = f.export,
                ));
            }
            RustFnForm::FallibleStruct { def, is_result, .. } => {
                let sname = &def.name;
                let out_param = if params_c.is_empty() {
                    format!("out: *mut {sname}")
                } else {
                    format!(", out: *mut {sname}")
                };
                let ok_arms = if *is_result {
                    "        Ok(Ok(v)) => { if !out.is_null() { unsafe { *out = v; } } 0 }\n        Ok(Err(e)) => if e == 0 { -1 } else { e },"
                } else {
                    "        Ok(Some(v)) => { if !out.is_null() { unsafe { *out = v; } } 0 }\n        Ok(None) => __NONE_CODE,"
                };
                let ok_arms = ok_arms.replace("__NONE_CODE", &none_code.to_string());
                out.push_str(&format!(
                    "#[no_mangle]\npub extern \"C\" fn {export}({params_c}{out_param}) -> i32 {{\n    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {{ {callee}({args_rust}) }})) {{\n{ok_arms}\n        Err(_) => {{ __F0_PANIC_FLAG.store(1, std::sync::atomic::Ordering::SeqCst); {none_code} }}\n    }}\n}}\n\n",
                    export = f.export,
                ));
            }
            RustFnForm::FallibleEnum { def, is_result, .. } => {
                let raw_ty = if def.unsigned { "u32" } else { "i32" };
                let out_param = if params_c.is_empty() {
                    format!("out: *mut {raw_ty}")
                } else {
                    format!(", out: *mut {raw_ty}")
                };
                let ok_arms = if *is_result {
                    format!(
                        "        Ok(Ok(v)) => {{ if !out.is_null() {{ unsafe {{ *out = v as {raw_ty}; }} }} 0 }}\n        Ok(Err(e)) => if e == 0 {{ -1 }} else {{ e }},"
                    )
                } else {
                    format!(
                        "        Ok(Some(v)) => {{ if !out.is_null() {{ unsafe {{ *out = v as {raw_ty}; }} }} 0 }}\n        Ok(None) => {none_code},"
                    )
                };
                out.push_str(&format!(
                    "#[no_mangle]\npub extern \"C\" fn {export}({params_c}{out_param}) -> i32 {{\n    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {{ {callee}({args_rust}) }})) {{\n{ok_arms}\n        Err(_) => {{ __F0_PANIC_FLAG.store(1, std::sync::atomic::Ordering::SeqCst); {none_code} }}\n    }}\n}}\n\n",
                    export = f.export,
                ));
            }
            RustFnForm::FallibleI32 { is_result, .. } => {
                let out_param = if params_c.is_empty() {
                    "out: *mut i32".to_string()
                } else {
                    format!(", out: *mut i32")
                };
                let ok_arms = if *is_result {
                    "        Ok(Ok(v)) => { if !out.is_null() { unsafe { *out = v; } } 0 }\n        Ok(Err(e)) => if e == 0 { -1 } else { e },".to_string()
                } else {
                    format!("        Ok(Some(v)) => {{ if !out.is_null() {{ unsafe {{ *out = v; }} }} 0 }}\n        Ok(None) => {none_code},")
                };
                let call = catch_wrap(&format!("{callee}({args_rust})"));
                out.push_str(&format!(
                    "#[no_mangle]\npub extern \"C\" fn {export}({params_c}{out_param}) -> i32 {{\n    match {call} {{\n{ok_arms}\n        Err(_) => {{ __F0_PANIC_FLAG.store(1, std::sync::atomic::Ordering::SeqCst); {none_code} }}\n    }}\n}}\n\n",
                    export = f.export,
                ));
            }
            RustFnForm::FallibleWide { ret, is_result, .. } => {
                let c_ty = ret.c_ty();
                let out_param = if params_c.is_empty() {
                    format!("out: *mut {c_ty}")
                } else {
                    format!(", out: *mut {c_ty}")
                };
                let write_expr = ret.to_c_expr("v");
                let ok_arms = if *is_result {
                    format!("        Ok(Ok(v)) => {{ if !out.is_null() {{ unsafe {{ *out = {write_expr}; }} }} 0 }}\n        Ok(Err(e)) => if e == 0 {{ -1 }} else {{ e }},")
                } else {
                    format!("        Ok(Some(v)) => {{ if !out.is_null() {{ unsafe {{ *out = {write_expr}; }} }} 0 }}\n        Ok(None) => {none_code},")
                };
                let call = catch_wrap(&format!("{callee}({args_rust})"));
                out.push_str(&format!(
                    "#[no_mangle]\npub extern \"C\" fn {export}({params_c}{out_param}) -> i32 {{\n    match {call} {{\n{ok_arms}\n        Err(_) => {{ __F0_PANIC_FLAG.store(1, std::sync::atomic::Ordering::SeqCst); {none_code} }}\n    }}\n}}\n\n",
                    export = f.export,
                ));
            }
            RustFnForm::PureBool => {
                let call = catch_wrap(&format!("{callee}({args_rust})"));
                out.push_str(&format!(
                    "#[no_mangle]\npub extern \"C\" fn {export}({params_c}) -> u8 {{\n    match {call} {{\n        Ok(v) => v as u8,\n        Err(_) => {{ __F0_PANIC_FLAG.store(1, std::sync::atomic::Ordering::SeqCst); 0 }}\n    }}\n}}\n\n",
                    export = f.export,
                ));
            }
            RustFnForm::PureOwnedStr | RustFnForm::PureOwnedBytes => {
                let out_param = if params_c.is_empty() {
                    "out: *mut AceOwnedBuf".to_string()
                } else {
                    ", out: *mut AceOwnedBuf".to_string()
                };
                let convert = if matches!(f.form, RustFnForm::PureOwnedStr) {
                    "v.into_bytes()"
                } else {
                    "v"
                };
                let call = catch_wrap(&format!("{callee}({args_rust})"));
                out.push_str(&format!(
                    "#[no_mangle]\npub extern \"C\" fn {export}({params_c}{out_param}) {{\n    match {call} {{\n        Ok(v) => if !out.is_null() {{ unsafe {{ *out = __ace_rust_vec_to_owned_buf({convert}); }} }}\n        Err(_) => {{ if !out.is_null() {{ unsafe {{ *out = AceOwnedBuf {{ ptr: std::ptr::null_mut(), len: 0, cap: 0, drop: None }}; }} }} __F0_PANIC_FLAG.store(1, std::sync::atomic::Ordering::SeqCst); }}\n    }}\n}}\n\n",
                    export = f.export,
                ));
            }
            RustFnForm::FallibleOwnedStr { is_result, .. }
            | RustFnForm::FallibleOwnedBytes { is_result, .. } => {
                let out_param = if params_c.is_empty() {
                    "out: *mut AceOwnedBuf".to_string()
                } else {
                    ", out: *mut AceOwnedBuf".to_string()
                };
                let convert = if matches!(f.form, RustFnForm::FallibleOwnedStr { .. }) {
                    "v.into_bytes()"
                } else {
                    "v"
                };
                let ok_arms = if *is_result {
                    format!(
                        "        Ok(Ok(v)) => {{ if !out.is_null() {{ unsafe {{ *out = __ace_rust_vec_to_owned_buf({convert}); }} }} 0 }}\n        Ok(Err(e)) => {{ if !out.is_null() {{ unsafe {{ *out = AceOwnedBuf {{ ptr: std::ptr::null_mut(), len: 0, cap: 0, drop: None }}; }} }} if e == 0 {{ -1 }} else {{ e }} }}"
                    )
                } else {
                    format!(
                        "        Ok(Some(v)) => {{ if !out.is_null() {{ unsafe {{ *out = __ace_rust_vec_to_owned_buf({convert}); }} }} 0 }}\n        Ok(None) => {{ if !out.is_null() {{ unsafe {{ *out = AceOwnedBuf {{ ptr: std::ptr::null_mut(), len: 0, cap: 0, drop: None }}; }} }} {none_code} }}"
                    )
                };
                let call = catch_wrap(&format!("{callee}({args_rust})"));
                out.push_str(&format!(
                    "#[no_mangle]\npub extern \"C\" fn {export}({params_c}{out_param}) -> i32 {{\n    match {call} {{\n{ok_arms}\n        Err(_) => {{ if !out.is_null() {{ unsafe {{ *out = AceOwnedBuf {{ ptr: std::ptr::null_mut(), len: 0, cap: 0, drop: None }}; }} }} __F0_PANIC_FLAG.store(1, std::sync::atomic::Ordering::SeqCst); {none_code} }}\n    }}\n}}\n\n",
                    export = f.export,
                ));
            }
        }
    }
    out
}

const CALLBACK_SHIM_PRELUDE: &str = r#"
mod __f0_callback {
    pub struct F0Callback {
        target: extern "C" fn(i64, i64) -> i64,
        thread: std::marker::PhantomData<std::rc::Rc<()>>,
    }
    impl F0Callback {
        pub(super) fn new(target: extern "C" fn(i64, i64) -> i64) -> Self {
            Self { target, thread: std::marker::PhantomData }
        }
        pub fn call(&self, ctx: i32, item: i32) -> i32 {
            i32::try_from((self.target)(i64::from(ctx), i64::from(item))).expect("checked callback result")
        }
    }
}
pub use __f0_callback::F0Callback;
"#;

fn emit_callback_fn(out: &mut String, f: &RustFnEntry) {
    out.push_str(&format!(
        "#[no_mangle]\npub extern \"C\" fn {export}(target: extern \"C\" fn(i64, i64) -> i64, ctx: i64, item: i32) -> i32 {{\n    let callback = F0Callback::new(target);\n    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {name}(&callback, i32::try_from(ctx).expect(\"checked callback context\"), item))) {{\n        Ok(value) => value,\n        Err(_) => {{ __F0_PANIC_FLAG.store(1, std::sync::atomic::Ordering::SeqCst); 0 }}\n    }}\n}}\n\n",
        export = f.export,
        name = f.rust_name,
    ));
}

fn emit_completion_fn(out: &mut String, f: &RustFnEntry) {
    // Completion status is per invocation. A late background panic must
    // never set the DLL-wide panic flag of a different foreground call.
    out.push_str(&format!(
        "#[no_mangle]\npub extern \"C\" fn {export}(input: i32, out: *mut i32) -> i32 {{\n    match std::panic::catch_unwind(|| {name}(input)) {{\n        Ok(value) => {{ unsafe {{ *out = value; }} 0 }}\n        Err(_) => 1,\n    }}\n}}\n\n",
        export = f.export,
        name = f.rust_name,
    ));
}

const EVENT_SHIM_PRELUDE: &str = include_str!("event_shim_prelude.rs");

/// PLAN-1007 C01: an event START export. The host registers the port and
/// hands its id in; the provider keeps it and completes it (exactly once)
/// from its own thread. The export only starts the job and returns a
/// status: 0 accepted, negative refused, 1 = the start panicked — a
/// non-zero status means nobody will complete the port.
fn emit_event_fn(out: &mut String, f: &RustFnEntry) {
    let args: Vec<String> = f
        .params
        .iter()
        .skip(2)
        .enumerate()
        .map(|(i, _)| format!("a{i}"))
        .collect();
    let mut body = String::new();
    for (i, _) in args.iter().enumerate() {
        body.push_str(&format!("    let a{i} = unsafe {{ *args.add({i}) }};\n"));
    }
    // The provider's return IS the start status, `ret=unit` included: a
    // unit job may still refuse to start.
    out.push_str(&format!(
        "#[no_mangle]\npub extern \"C\" fn {export}(ctx: i64, port: u64, args: *const i32, argc: u8) -> i32 {{\n    if argc != {argc} {{ return -1; }}\n{body}    match std::panic::catch_unwind(|| {name}(ctx, port, {call})) {{\n        Ok(status) => status,\n        Err(_) => 1,\n    }}\n}}\n\n",
        export = f.export,
        argc = args.len(),
        body = body,
        name = f.rust_name,
        call = args.join(", "),
    ));
}

fn emit_owned_fn(out: &mut String, f: &RustFnEntry, owned: &RustOwnedEntry) {
    let ty = &owned.type_name;
    let name = &f.rust_name;
    let (params, ret, body) = match owned.role {
        RustOwnedRole::OpenText => (
            "data: *const u8, byte_len: u64",
            "i64",
            format!("Box::into_raw({name}(__f0_view(data, byte_len))) as i64"),
        ),
        RustOwnedRole::OpenI32 => (
            "seed: i32",
            "i64",
            format!("Box::into_raw({name}(seed)) as i64"),
        ),
        RustOwnedRole::OpenUnit => ("", "i64", format!("Box::into_raw({name}()) as i64")),
        RustOwnedRole::Borrow => (
            "handle: i64",
            "i32",
            format!(
                "{name}(unsafe {{ (handle as *const {ty}).as_ref().expect(\"owned handle\") }})"
            ),
        ),
        RustOwnedRole::Close => (
            "handle: i64",
            "i32",
            format!(
                "assert_ne!(handle, 0); {name}(unsafe {{ Box::from_raw(handle as *mut {ty}) }})"
            ),
        ),
    };
    out.push_str(&format!(
        "#[no_mangle]\npub extern \"C\" fn {export}({params}) -> {ret} {{\n    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {{ {body} }})) {{\n        Ok(value) => value,\n        Err(_) => {{ __F0_PANIC_FLAG.store(1, std::sync::atomic::Ordering::SeqCst); 0 }}\n    }}\n}}\n\n",
        export = f.export
    ));
}

/// The p967 tag-frame shim prelude (generated; DO NOT EDIT).
///
/// One decoder serves two wire versions (PLAN-1129). `p967.frame/1` is the
/// frozen 967 encoding (`n`/`i`/`b`/`t`/`o`). `p967.frame/2` is its superset
/// and adds the typed float tags `d` (f64 bits) and `f` (f32 bits), whose
/// payload is `<w2> <w1> <w0>` — three unsigned decimals carrying the 64-bit
/// pattern 21 / 21 / 22 bits from the top. A `/1` frame never carries
/// `d`/`f`. The decoded `version` is the frame's interface identity: a
/// provider that still serves old emitters selects its legacy decoding mode
/// (the py bridge's `F:` float-literal text) by this field and by nothing
/// else.
const FRAME_SHIM_PRELUDE: &str = include_str!("frame_shim_prelude.rs");

/// Emit one frame-typed export: the wire rides the view physical lane
/// (data, byte_len[, out]) exactly like every view fn — only the
/// payload is a p967.frame/1 frame the shim decodes into typed values.
fn emit_frame_fn(out: &mut String, f: &RustFnEntry) {
    let none_code = match &f.form {
        RustFnForm::FallibleI32 { errors, .. } => {
            let mut codes: Vec<i32> = errors.iter().map(|(_, c)| *c).collect();
            codes.sort_unstable();
            codes[0]
        }
        _ => 0,
    };
    match &f.form {
        RustFnForm::FallibleI32 { .. } => out.push_str(&format!(
            "#[no_mangle]\npub extern \"C\" fn {export}(data: *const u8, byte_len: u64, out: *mut i32) -> i32 {{\n    let bytes = unsafe {{ std::slice::from_raw_parts(data, byte_len as usize) }};\n    let frame = match __f0_frame_decode(bytes) {{ Ok(f) => f, Err(_) => return {none_code} }};\n    match std::panic::catch_unwind(|| {{ {name}(&frame) }}) {{\n        Ok(Some(v)) => {{ unsafe {{ *out = v; }} 0 }}\n        Ok(None) => {none_code},\n        Err(_) => {{ __F0_PANIC_FLAG.store(1, std::sync::atomic::Ordering::SeqCst); {none_code} }}\n    }}\n}}\n\n",
            export = f.export,
            name = f.rust_name,
            none_code = none_code,
        )),
        RustFnForm::PureI32 => out.push_str(&format!(
            "#[no_mangle]\npub extern \"C\" fn {export}(data: *const u8, byte_len: u64) -> i32 {{\n    let bytes = unsafe {{ std::slice::from_raw_parts(data, byte_len as usize) }};\n    let frame = match __f0_frame_decode(bytes) {{ Ok(f) => f, Err(_) => return 0 }};\n    match std::panic::catch_unwind(|| {{ {name}(&frame) }}) {{\n        Ok(v) => v,\n        Err(_) => {{ __F0_PANIC_FLAG.store(1, std::sync::atomic::Ordering::SeqCst); 0 }}\n    }}\n}}\n\n",
            export = f.export,
            name = f.rust_name,
        )),
        RustFnForm::PureBool => out.push_str(&format!(
            "#[no_mangle]\npub extern \"C\" fn {export}(data: *const u8, byte_len: u64) -> u8 {{\n    let bytes = unsafe {{ std::slice::from_raw_parts(data, byte_len as usize) }};\n    let frame = match __f0_frame_decode(bytes) {{ Ok(f) => f, Err(_) => return 0 }};\n    match std::panic::catch_unwind(|| {{ {name}(&frame) }}) {{\n        Ok(v) => v as u8,\n        Err(_) => {{ __F0_PANIC_FLAG.store(1, std::sync::atomic::Ordering::SeqCst); 0 }}\n    }}\n}}\n\n",
            export = f.export,
            name = f.rust_name,
        )),
        RustFnForm::FallibleWide { .. }
        | RustFnForm::PureU16
        | RustFnForm::PureU32
        | RustFnForm::PureI64
        | RustFnForm::PureU64
        | RustFnForm::PureF32
        | RustFnForm::PureF64
        | RustFnForm::PureChar
        | RustFnForm::PureVoid
        | RustFnForm::PureOwnedStr
        | RustFnForm::PureOwnedBytes
        | RustFnForm::FallibleOwnedStr { .. }
        | RustFnForm::FallibleOwnedBytes { .. }
        | RustFnForm::PureStruct { .. }
        | RustFnForm::PureEnum { .. }
        | RustFnForm::PureTypedHandle { .. }
        | RustFnForm::FallibleStruct { .. }
        | RustFnForm::FallibleEnum { .. }
        | RustFnForm::FallibleTypedHandle { .. }
        | RustFnForm::FallibleVoid { .. } => {
            unreachable!("frame fn stays within legacy i32/bool forms")
        }
        RustFnForm::PureI16 => {
            unreachable!("frame fn stays within legacy i32/bool forms")
        }
    }
}

/// Project the neutral provider manifest onto the shared
/// `ace.foreign.manual/2` manifest consumed by the ACE checked
/// frontdoor (the same admission path PLAN-938/939 delivered).
///
/// `header_digest` is the provider source digest; `physical_table_digest`
/// is the generated shim digest — both feed the host authority checks.
/// The physical profile/target are pinned to the shared plan constants
/// (the annotation's profile names the PROVIDER identity, not a new ABI).
pub fn to_manual_manifest(
    manifest: &RustProviderManifest,
    review_id: &str,
    header_digest: &str,
    physical_table_digest: &str,
) -> Result<ManualManifest, String> {
    to_manual_manifest_for_target(
        manifest,
        review_id,
        header_digest,
        physical_table_digest,
        F0_TARGET,
    )
}

/// Target-parameterized twin of `to_manual_manifest` for Linux cross-prep
/// and Linux-hosted workers (`F0_LINUX_TARGET`).
pub fn to_manual_manifest_for_target(
    manifest: &RustProviderManifest,
    review_id: &str,
    header_digest: &str,
    physical_table_digest: &str,
    expected_target: &str,
) -> Result<ManualManifest, String> {
    if manifest.target != expected_target {
        return Err(format!(
            "provider target `{}` is not the frozen F0 target `{expected_target}`",
            manifest.target
        ));
    }
    let abi = ace_foreign_contract::plan::ProviderAbi::for_target(expected_target)
        .ok_or_else(|| format!("rust-import.target: unsupported target `{expected_target}`"))?;
    let (contract_target, contract_callconv) = (abi.target(), abi.callconv());
    let mut functions = Vec::with_capacity(manifest.functions.len());
    let mut effects = Vec::new();
    let mut declarations = Vec::new();
    for f in &manifest.functions {
        // The event host lanes are the host's, never the source's.
        let source_params: Vec<&RustParam> = f
            .params
            .iter()
            .filter(|p| !matches!(p, RustParam::EventCtx | RustParam::EventPort))
            .collect();
        let lanes: Vec<ResKind> = source_params
            .into_iter()
            .map(|p| match p {
                RustParam::ViewUtf8 | RustParam::FrameCall => ResKind::ViewText,
                RustParam::ViewBytes => ResKind::ViewBytes,
                RustParam::OutBytes => ResKind::OutBytes,
                RustParam::I16 | RustParam::I32 => ResKind::I32,
                RustParam::U16 | RustParam::U32 => ResKind::U32,
                RustParam::I64 => ResKind::I64,
                RustParam::U64 => ResKind::U64,
                RustParam::F32 => ResKind::F32,
                RustParam::F64 => ResKind::F64,
                RustParam::Bool => ResKind::Bool,
                RustParam::Char => ResKind::Char,
                RustParam::OwnedHandle => ResKind::Handle {
                    provider: manifest.provider.clone(),
                },
                RustParam::Callback => ResKind::Callback { ctx: true },
                RustParam::EventCtx | RustParam::EventPort => unreachable!("filtered above"),
                RustParam::GeneralCallback(cb) => ResKind::GeneralCallback(cb.clone()),
                RustParam::RecVal(def) => ResKind::RecVal(def.clone()),
                RustParam::RecPtr { def, role } => ResKind::RecPtr {
                    def: def.clone(),
                    role: *role,
                },
                RustParam::CEnum(def) => ResKind::CEnum(def.clone()),
                RustParam::TypedHandle { def, consume, .. } => ResKind::TypedHandle {
                    def: def.clone(),
                    consume: *consume,
                },
                RustParam::TypedSlice { elem, role } => ResKind::TypedSlice {
                    elem: elem.clone(),
                    role: *role,
                },
                RustParam::RawPtr { elem, mutable } => ResKind::RawPtr {
                    elem: elem.clone(),
                    mutable: *mutable,
                },
            })
            .collect();
        let (form, error_model, resource, effect) = match &f.form {
            RustFnForm::PureI16 | RustFnForm::PureI32 => (
                FnForm::Pure {
                    params: vec![],
                    ret: LaneKind::I32,
                },
                None,
                ResourceForm::Pure { ret: ResOut::I32 },
                format!("pure:{}", f.export),
            ),
            RustFnForm::PureBool => (
                FnForm::Pure {
                    params: vec![],
                    ret: LaneKind::Bool,
                },
                None,
                ResourceForm::Pure { ret: ResOut::Bool },
                format!("pure:{}", f.export),
            ),
            RustFnForm::PureU16
            | RustFnForm::PureU32
            | RustFnForm::PureI64
            | RustFnForm::PureU64
            | RustFnForm::PureF32
            | RustFnForm::PureF64
            | RustFnForm::PureChar
            | RustFnForm::PureVoid => {
                let res_ret = match &f.form {
                    RustFnForm::PureU16 | RustFnForm::PureU32 => ResOut::U32,
                    RustFnForm::PureI64 => ResOut::I64,
                    RustFnForm::PureU64 => ResOut::U64,
                    RustFnForm::PureF32 => ResOut::F32,
                    RustFnForm::PureF64 => ResOut::F64,
                    RustFnForm::PureChar => ResOut::Char,
                    RustFnForm::PureVoid => ResOut::Void,
                    _ => unreachable!(),
                };
                (
                    FnForm::Pure {
                        params: vec![],
                        ret: LaneKind::I32,
                    },
                    None,
                    ResourceForm::Pure { ret: res_ret },
                    format!("pure:{}", f.export),
                )
            }
            RustFnForm::PureStruct { ref def } => (
                FnForm::Pure {
                    params: vec![],
                    ret: LaneKind::I32,
                },
                None,
                ResourceForm::Pure {
                    ret: ResOut::RecVal(def.clone()),
                },
                format!("pure:{}", f.export),
            ),
            RustFnForm::PureTypedHandle { ref def } => (
                FnForm::Pure {
                    params: vec![],
                    ret: LaneKind::I32,
                },
                None,
                ResourceForm::Pure {
                    ret: ResOut::TypedHandle(def.clone()),
                },
                format!("pure:{}", f.export),
            ),
            RustFnForm::FallibleTypedHandle {
                ref def, ref errors, ..
            } => {
                let mut codes: Vec<(i32, String)> = errors
                    .iter()
                    .map(|(name, code)| (*code, name.clone()))
                    .collect();
                codes.sort();
                codes.dedup();
                (
                    FnForm::Fallible {
                        ctx: None,
                        params: vec![],
                        outs: vec![LaneKind::I32],
                    },
                    Some(ErrorModel {
                        kind: "status-i32".into(),
                        codes,
                    }),
                    ResourceForm::Fallible {
                        ctx: None,
                        out: Some(ResOut::TypedHandle(def.clone())),
                    },
                    "checked".into(),
                )
            }
            RustFnForm::FallibleVoid { ref errors, .. } => {
                let mut codes: Vec<(i32, String)> = errors
                    .iter()
                    .map(|(name, code)| (*code, name.clone()))
                    .collect();
                codes.sort();
                codes.dedup();
                (
                    FnForm::Fallible {
                        ctx: None,
                        params: vec![],
                        outs: vec![],
                    },
                    Some(ErrorModel {
                        kind: "status-i32".into(),
                        codes,
                    }),
                    ResourceForm::Fallible {
                        ctx: None,
                        out: None,
                    },
                    "checked".into(),
                )
            }
            RustFnForm::PureEnum { ref def } => (
                FnForm::Pure {
                    params: vec![],
                    ret: LaneKind::I32,
                },
                None,
                ResourceForm::Pure {
                    ret: ResOut::CEnum(def.clone()),
                },
                format!("pure:{}", f.export),
            ),
            RustFnForm::FallibleStruct {
                ref def, ref errors, ..
            } => {
                let mut codes: Vec<(i32, String)> = errors
                    .iter()
                    .map(|(name, code)| (*code, name.clone()))
                    .collect();
                codes.sort();
                codes.dedup();
                (
                    FnForm::Fallible {
                        ctx: None,
                        params: vec![],
                        outs: vec![LaneKind::I32],
                    },
                    Some(ErrorModel {
                        kind: "status-i32".into(),
                        codes,
                    }),
                    ResourceForm::Fallible {
                        ctx: None,
                        out: Some(ResOut::RecVal(def.clone())),
                    },
                    "checked".into(),
                )
            }
            RustFnForm::FallibleEnum {
                ref def, ref errors, ..
            } => {
                let mut codes: Vec<(i32, String)> = errors
                    .iter()
                    .map(|(name, code)| (*code, name.clone()))
                    .collect();
                codes.sort();
                codes.dedup();
                (
                    FnForm::Fallible {
                        ctx: None,
                        params: vec![],
                        outs: vec![LaneKind::I32],
                    },
                    Some(ErrorModel {
                        kind: "status-i32".into(),
                        codes,
                    }),
                    ResourceForm::Fallible {
                        ctx: None,
                        out: Some(ResOut::CEnum(def.clone())),
                    },
                    "checked".into(),
                )
            }
            RustFnForm::FallibleI32 { ref errors, .. } => {
                let mut codes: Vec<(i32, String)> = errors
                    .iter()
                    .map(|(name, code)| (*code, name.clone()))
                    .collect();
                codes.sort();
                codes.dedup();
                (
                    FnForm::Fallible {
                        ctx: None,
                        params: vec![],
                        outs: vec![LaneKind::I32],
                    },
                    Some(ErrorModel {
                        kind: "status-i32".into(),
                        codes,
                    }),
                    ResourceForm::Fallible {
                        ctx: None,
                        out: Some(ResOut::I32),
                    },
                    "checked".into(),
                )
            }
            RustFnForm::FallibleWide { ret, ref errors, .. } => {
                let mut codes: Vec<(i32, String)> = errors
                    .iter()
                    .map(|(name, code)| (*code, name.clone()))
                    .collect();
                codes.sort();
                codes.dedup();
                (
                    FnForm::Fallible {
                        ctx: None,
                        params: vec![],
                        outs: vec![LaneKind::I32],
                    },
                    Some(ErrorModel {
                        kind: "status-i32".into(),
                        codes,
                    }),
                    ResourceForm::Fallible {
                        ctx: None,
                        out: Some(ret.to_res_out()),
                    },
                    "checked".into(),
                )
            }
            RustFnForm::PureOwnedStr | RustFnForm::PureOwnedBytes => {
                let res_ret = match &f.form {
                    RustFnForm::PureOwnedStr => ResOut::OwnedStr,
                    RustFnForm::PureOwnedBytes => ResOut::OwnedBytes,
                    _ => unreachable!(),
                };
                (
                    FnForm::Pure {
                        params: vec![],
                        ret: LaneKind::I32,
                    },
                    None,
                    ResourceForm::Pure { ret: res_ret },
                    format!("pure:{}", f.export),
                )
            }
            RustFnForm::FallibleOwnedStr { ref errors, .. }
            | RustFnForm::FallibleOwnedBytes { ref errors, .. } => {
                let mut codes: Vec<(i32, String)> = errors
                    .iter()
                    .map(|(name, code)| (*code, name.clone()))
                    .collect();
                codes.sort();
                codes.dedup();
                let res_out = match &f.form {
                    RustFnForm::FallibleOwnedStr { .. } => ResOut::OwnedStr,
                    RustFnForm::FallibleOwnedBytes { .. } => ResOut::OwnedBytes,
                    _ => unreachable!(),
                };
                (
                    FnForm::Fallible {
                        ctx: None,
                        params: vec![],
                        outs: vec![LaneKind::I32],
                    },
                    Some(ErrorModel {
                        kind: "status-i32".into(),
                        codes,
                    }),
                    ResourceForm::Fallible {
                        ctx: None,
                        out: Some(res_out),
                    },
                    "checked".into(),
                )
            }
        };
        let resource = match f.owned.as_ref().map(|owned| owned.role) {
            Some(RustOwnedRole::OpenText | RustOwnedRole::OpenI32 | RustOwnedRole::OpenUnit) => {
                ResourceForm::Pure {
                    ret: ResOut::Handle {
                        provider: manifest.provider.clone(),
                    },
                }
            }
            _ => resource,
        };
        let owned_bytes = matches!(
            f.form,
            RustFnForm::PureOwnedStr
                | RustFnForm::PureOwnedBytes
                | RustFnForm::FallibleOwnedStr { .. }
                | RustFnForm::FallibleOwnedBytes { .. }
        ) || lanes.iter().any(|k| matches!(k, ResKind::ViewBytes));
        let wide_scalars = !matches!(
            f.form,
            RustFnForm::PureI16
                | RustFnForm::PureI32
                | RustFnForm::PureBool
                | RustFnForm::FallibleI32 { .. }
                | RustFnForm::PureOwnedStr
                | RustFnForm::PureOwnedBytes
                | RustFnForm::FallibleOwnedStr { .. }
                | RustFnForm::FallibleOwnedBytes { .. }
                | RustFnForm::PureStruct { .. }
                | RustFnForm::PureEnum { .. }
                | RustFnForm::FallibleStruct { .. }
                | RustFnForm::FallibleEnum { .. }
                | RustFnForm::PureTypedHandle { .. }
                | RustFnForm::FallibleTypedHandle { .. }
                | RustFnForm::FallibleVoid { .. }
        ) || lanes.iter().any(|k| {
            matches!(
                k,
                ResKind::U32 | ResKind::I64 | ResKind::U64 | ResKind::F32 | ResKind::F64 | ResKind::Char
            )
        });
        let repr_c = matches!(
            f.form,
            RustFnForm::PureStruct { .. }
                | RustFnForm::PureEnum { .. }
                | RustFnForm::FallibleStruct { .. }
                | RustFnForm::FallibleEnum { .. }
        ) || lanes.iter().any(|k| {
            matches!(
                k,
                ResKind::RecVal(_) | ResKind::RecPtr { .. } | ResKind::CEnum(_)
            )
        });
        let typed_handles = matches!(
            resource,
            ResourceForm::Pure {
                ret: ResOut::TypedHandle(_),
            } | ResourceForm::Fallible {
                out: Some(ResOut::TypedHandle(_)),
                ..
            }
        ) || lanes
            .iter()
            .any(|k| matches!(k, ResKind::TypedHandle { .. }));
        let general_callbacks = lanes
            .iter()
            .any(|k| matches!(k, ResKind::GeneralCallback(_)));
        let typed_slices = lanes
            .iter()
            .any(|k| matches!(k, ResKind::TypedSlice { .. } | ResKind::RawPtr { .. }));
        let noescape = !lanes.iter().any(|k| {
            matches!(
                k,
                ResKind::GeneralCallback(cb)
                    if cb.mode == ace_foreign_contract::resource::CallbackMode::Storable
            )
        });
        let atomic = (repr_c || f.structured_error.is_some())
            && matches!(resource, ResourceForm::Fallible { .. })
            && lanes
                .iter()
                .any(|p| p.is_rec_role(ViewRole::Mut) || p.is_rec_role(ViewRole::Out));
        functions.push(FnFact {
            // Only the EVENT kind is written: `None` keeps every earlier
            // manifest's bytes and digest identical.
            completion: match f.completion {
                Some(RustCompletion::Event) => Some(ace_foreign_contract::Completion::Event),
                Some(RustCompletion::EventUnit) => {
                    Some(ace_foreign_contract::Completion::EventUnit)
                }
                Some(RustCompletion::EventView) => {
                    Some(ace_foreign_contract::Completion::EventView)
                }
                _ => None,
            },
            symbol: f.export.clone(),
            form,
            error_model,
            // The manual lane carries no semantic-service refs (the neutral
            // manifest keeps the versioned dotted symbol identity instead).
            semantic_ref: None,
            resource: Some(ResourceSig {
                format: RESOURCE_SIG_FORMAT.into(),
                params: lanes,
                form: resource,
                atomic,
                noescape,
                typed_peer: false,
                wide_scalars,
                owned_bytes,
                repr_c,
                typed_handles,
                structured_error: f.structured_error,
                general_callbacks,
                typed_slices,
                async_completion: f.async_completion,
            }),
        });
        effects.push(effect);
        declarations.push(ManualDecl {
            context_symbol: None,
            source_name: f.rust_name.clone(),
            symbol: f.export.clone(),
        });
    }
    let any_storable = functions.iter().any(|f| {
        f.resource.as_ref().is_some_and(|r| {
            r.params.iter().any(|p| {
                matches!(
                    p,
                    ResKind::GeneralCallback(cb)
                        if cb.mode == ace_foreign_contract::resource::CallbackMode::Storable
                )
            })
        })
    });
    let any_raw_ptr = functions.iter().any(|f| {
        f.resource
            .as_ref()
            .is_some_and(|r| r.requires_unsafe_raw_ptr())
    });
    let any_async = functions
        .iter()
        .any(|f| f.resource.as_ref().is_some_and(|r| r.async_completion));
    let mut caps = vec![SOURCE_CAP.into(), RESOURCE_CAP.into()];
    if any_storable {
        caps.push(ace_foreign_contract::resource::STORABLE_CALLBACK_CAP.into());
    }
    if any_raw_ptr {
        caps.push(UNSAFE_RAW_PTR_CAP.into());
    }
    if any_async {
        caps.push(ASYNC_FFI_CAP.into());
    }
    let content = serde_json::to_vec(manifest).map_err(|e| e.to_string())?;
    let m = ManualManifest {
        schema: MANUAL_SCHEMA_V2.into(),
        review_id: review_id.into(),
        provider: manifest.provider.clone(),
        header_digest: header_digest.into(),
        physical_table_digest: physical_table_digest.into(),
        target: contract_target.into(),
        profile: ace_foreign_contract::plan::PROFILE.into(),
        callconv: contract_callconv.into(),
        direction: "source-import".into(),
        facts: InterfaceFacts {
            format: FACTS_FORMAT.into(),
            logical: format!("rust/{}", manifest.provider),
            content_version: ace_foreign_contract::blake3_hex(&content),
            source: FactsSource::Typed {
                id: format!(
                    "auto-bindgen/rust-import/{}/{}",
                    manifest.provider, manifest.interface_version
                ),
            },
            functions,
            effects,
            capabilities: caps,
        },
        declarations,
    };
    m.validate()
        .map_err(|e| format!("manifest validation: {e}"))?;
    Ok(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROVIDER: &str = r#"//! auto-ffi provider f0_text/1 target=x86_64-pc-windows-msvc profile=f0-text.v1
// auto-ffi fn text_byte_len symbol=f0.text.byte_len.v1 form=pure ret=i32
pub fn text_byte_len(s: &str) -> i32 { s.as_bytes().len() as i32 }

// auto-ffi fn text_is_ascii symbol=f0.text.is_ascii.v1 form=pure ret=bool
pub fn text_is_ascii(s: &str) -> bool { s.is_ascii() }

// auto-ffi fn text_first_byte symbol=f0.text.first_byte.v1 form=fallible errors=empty-input:-1
pub fn text_first_byte(s: &str) -> Option<i32> { s.as_bytes().first().map(|b| *b as i32) }
"#;

    #[test]
    fn imports_frozen_provider_and_projects_shared_manifest() {
        let m = import(PROVIDER).expect("imports");
        assert_eq!(m.provider, "f0_text");
        assert_eq!(m.interface_version, "1");
        assert_eq!(m.functions.len(), 3);
        assert_eq!(m.functions[0].export, "f0_text_byte_len_v1");
        let shim = generate_shim(&m);
        assert!(shim.contains(r#"pub extern "C" fn f0_text_byte_len_v1("#));
        assert!(shim.contains("-> u8"));
        let manual = to_manual_manifest(
            &m,
            "f0-review/1",
            &provider_digest(PROVIDER),
            &shim_digest(&shim),
        )
        .expect("projects");
        assert_eq!(manual.schema, MANUAL_SCHEMA_V2);
        assert_eq!(manual.declarations.len(), 3);
        assert_eq!(manual.declarations[0].source_name, "text_byte_len");
        assert!(manual
            .facts
            .capabilities
            .contains(&RESOURCE_CAP.to_string()));
        // admission works end to end against a matching authority
        let host = ace_foreign_contract::manual::HostAuthority {
            review_id: manual.review_id.clone(),
            contract_digest: manual.contract_digest().unwrap(),
            provider: manual.provider.clone(),
            provider_digest: provider_digest(PROVIDER),
            header_digest: manual.header_digest.clone(),
            physical_table_digest: manual.physical_table_digest.clone(),
            target: manual.target.clone(),
            capabilities: manual.facts.capabilities.iter().cloned().collect(),
            available_symbols: manual
                .declarations
                .iter()
                .map(|d| d.symbol.clone())
                .collect(),
            binding_generation: 1,
        };
        let admitted = manual.admit(&host).expect("admits");
        assert_eq!(admitted.source_declarations_ref().len(), 3);
        assert!(admitted.source_declarations_ref()[0].resource().is_some());
    }

    #[test]
    fn rejects_domain_violations_with_named_codes() {
        // no header
        assert_eq!(
            import("pub fn a(s: &str) -> i32 { 0 }").unwrap_err().code,
            "rust-import.header"
        );
        // annotated fn missing from source
        let missing = "//! auto-ffi provider p/1 target=x86_64-pc-windows-msvc profile=p.v1\n// auto-ffi fn ghost symbol=p.ghost.v1 form=pure ret=i32\npub fn real(s: &str) -> i32 { 0 }\n";
        assert_eq!(import(missing).unwrap_err().code, "rust-import.domain");
        // generic signature
        let generic = "//! auto-ffi provider p/1 target=x86_64-pc-windows-msvc profile=p.v1\n// auto-ffi fn g symbol=p.g.v1 form=pure ret=i32\npub fn g<T>(s: &str) -> i32 { 0 }\n";
        assert_eq!(import(generic).unwrap_err().code, "rust-import.generics");
        // owned String param
        let owned = "//! auto-ffi provider p/1 target=x86_64-pc-windows-msvc profile=p.v1\n// auto-ffi fn o symbol=p.o.v1 form=pure ret=i32\npub fn o(s: String) -> i32 { 0 }\n";
        assert_eq!(import(owned).unwrap_err().code, "rust-import.owned-text");
        // ret mismatch with annotation
        let mismatch = "//! auto-ffi provider p/1 target=x86_64-pc-windows-msvc profile=p.v1\n// auto-ffi fn m symbol=p.m.v1 form=pure ret=bool\npub fn m(s: &str) -> i32 { 0 }\n";
        assert_eq!(import(mismatch).unwrap_err().code, "rust-import.domain");
        // non-symbolic symbol
        let bad = "//! auto-ffi provider p/1 target=x86_64-pc-windows-msvc profile=p.v1\n// auto-ffi fn b symbol=BadSym form=pure ret=i32\npub fn b(s: &str) -> i32 { 0 }\n";
        assert_eq!(import(bad).unwrap_err().code, "rust-import.symbol");
        // exceeding 16 physical ABI slots (FFI-1A cap)
        let over_slots = "//! auto-ffi provider p/1 target=x86_64-pc-windows-msvc profile=p.v1\n// auto-ffi fn t symbol=p.t.v1 form=pure ret=i32\npub fn t(a: &str, b: &str, c: &str, d: &str, e: &str, f: &str, g: &str, h: &str, i: &str) -> i32 { 0 }\n";
        assert_eq!(import(over_slots).unwrap_err().code, "rust-import.domain");
        // duplicate annotation
        let dup = "//! auto-ffi provider p/1 target=x86_64-pc-windows-msvc profile=p.v1\n// auto-ffi fn d symbol=p.d.v1 form=pure ret=i32\n// auto-ffi fn d symbol=p.d.v1 form=pure ret=i32\npub fn d(s: &str) -> i32 { 0 }\n";
        assert_eq!(import(dup).unwrap_err().code, "rust-import.duplicate");
    }

    #[test]
    fn fallible_none_maps_to_the_smallest_named_code() {
        // Audit #1: the generated shim must carry the SAME smallest named
        // status the manifest's canonical error table freezes — manifest
        // and physical behavior can never disagree.
        let src = "//! auto-ffi provider p2/1 target=x86_64-pc-windows-msvc profile=p.v1
// auto-ffi fn f symbol=p.f.v1 form=fallible errors=b:-1,a:-2
pub fn f(s: &str) -> Option<i32> { None }
";
        let m = import(src).expect("imports");
        let shim = generate_shim(&m);
        assert!(shim.contains("Ok(None) => -2"), "{shim}");
        assert!(shim.contains(
            "Err(_) => { __F0_PANIC_FLAG.store(1, std::sync::atomic::Ordering::SeqCst); -2 }"
        ));
        let manual = to_manual_manifest(&m, "r/1", &provider_digest(src), &shim_digest(&shim))
            .expect("projects");
        let first = &manual.facts.functions[0]
            .error_model
            .as_ref()
            .unwrap()
            .codes[0];
        assert_eq!(first.0, -2);
    }

    #[test]
    fn shim_is_deterministic_and_versioned() {
        let m = import(PROVIDER).unwrap();
        let a = generate_shim(&m);
        let b = generate_shim(&m);
        assert_eq!(a, b);
        assert!(a.contains(IMPORT_FORMAT));
        assert!(a.contains("text_byte_len(__f0_view(data, byte_len))"));
    }

    #[test]
    fn imports_zero_multi_view_and_six_param_rust_providers() {
        let src = "//! auto-ffi provider p1303/1 target=x86_64-pc-windows-msvc profile=p1303.v1
// auto-ffi fn r_zero symbol=p1303.r_zero.v1 form=pure ret=i32
pub fn r_zero() -> i32 { 1303 }
// auto-ffi fn r_eq symbol=p1303.r_eq.v1 form=pure ret=bool
pub fn r_eq(a: &str, b: &str) -> bool { a == b }
// auto-ffi fn r_sum6 symbol=p1303.r_sum6.v1 form=pure ret=i32
pub fn r_sum6(a: i32, b: i32, c: i32, d: i32, e: i32, f: i32) -> i32 { a + b + c + d + e + f }
// auto-ffi fn r_mix symbol=p1303.r_mix.v1 form=pure ret=i32
pub fn r_mix(flag: bool, a: &str, k: i32, b: &str, m: i32) -> i32 { if flag { k } else { m } + a.len() as i32 + b.len() as i32 }
";
        let m = import(src).expect("imports multiarg");
        let shim = generate_shim(&m);
        assert!(shim.contains("pub extern \"C\" fn p1303_r_zero_v1() -> i32"), "{shim}");
        assert!(shim.contains("d0: *const u8, l0: u64, d1: *const u8, l1: u64"), "{shim}");
        assert!(shim.contains("p0: i32, p1: i32, p2: i32, p3: i32, p4: i32, p5: i32"), "{shim}");
        assert!(shim.contains("p0: bool, d1: *const u8, l1: u64, p2: i32, d3: *const u8, l3: u64, p4: i32"), "{shim}");
        let manual = to_manual_manifest(&m, "r1303", &provider_digest(src), &shim_digest(&shim))
            .expect("projects to manual manifest");
        assert_eq!(manual.facts.functions.len(), 4);
        assert!(
            manual
                .facts
                .functions
                .iter()
                .all(|f| !f.resource.as_ref().unwrap().wide_scalars)
        );
    }

    #[test]
    fn imports_wide_scalars_void_char_and_fallible_rust_providers() {
        let src = "//! auto-ffi provider p1304/1 target=x86_64-pc-windows-msvc profile=p1304.v1
// auto-ffi fn w_u32 symbol=p1304.w_u32.v1 form=pure ret=u32
pub fn w_u32(a: u32, b: u32) -> u32 { a.wrapping_add(b) }
// auto-ffi fn w_i64 symbol=p1304.w_i64.v1 form=pure ret=i64
pub fn w_i64(a: i64, b: u64) -> i64 { a.wrapping_add(b as i64) }
// auto-ffi fn w_u64 symbol=p1304.w_u64.v1 form=pure ret=u64
pub fn w_u64(a: u64) -> u64 { a + 1 }
// auto-ffi fn w_f32 symbol=p1304.w_f32.v1 form=pure ret=f32
pub fn w_f32(x: f32) -> f32 { -x }
// auto-ffi fn w_f64 symbol=p1304.w_f64.v1 form=pure ret=f64
pub fn w_f64(a: i64, b: f32, c: u32, d: f64, e: u64) -> f64 { a as f64 + b as f64 + c as f64 + d + e as f64 }
// auto-ffi fn w_char symbol=p1304.w_char.v1 form=pure ret=char
pub fn w_char(c: char) -> char { c }
// auto-ffi fn w_void symbol=p1304.w_void.v1 form=pure ret=void
pub fn w_void(n: u64) { let _ = n; }
// auto-ffi fn w_fallible_i64 symbol=p1304.w_fallible_i64.v1 form=fallible errors=neg:-1
pub fn w_fallible_i64(x: i64) -> Option<i64> { if x < 0 { None } else { Some(x * 2) } }
";
        let m = import(src).expect("imports wide scalars");
        let shim = generate_shim(&m);
        assert!(shim.contains("fn __f0_char(raw: u32) -> char"), "{shim}");
        assert!(shim.contains("pub extern \"C\" fn p1304_w_char_v1(p0: u32) -> u32"), "{shim}");
        assert!(shim.contains("pub extern \"C\" fn p1304_w_void_v1(p0: u64) {"), "{shim}");
        assert!(shim.contains("pub extern \"C\" fn p1304_w_fallible_i64_v1(p0: i64, out: *mut i64) -> i32"), "{shim}");
        let manual = to_manual_manifest(&m, "r1304", &provider_digest(src), &shim_digest(&shim))
            .expect("projects to manual manifest");
        assert_eq!(manual.facts.functions.len(), 8);
        assert!(
            manual
                .facts
                .functions
                .iter()
                .all(|f| f.resource.as_ref().unwrap().wide_scalars)
        );
        let host = ace_foreign_contract::manual::HostAuthority {
            review_id: "r1304".into(),
            contract_digest: manual.contract_digest().unwrap(),
            provider: manual.provider.clone(),
            provider_digest: provider_digest(src),
            header_digest: manual.header_digest.clone(),
            physical_table_digest: manual.physical_table_digest.clone(),
            target: manual.target.clone(),
            capabilities: manual.facts.capabilities.iter().cloned().collect(),
            available_symbols: manual
                .declarations
                .iter()
                .map(|d| d.symbol.clone())
                .collect(),
            binding_generation: 1,
        };
        let admitted = manual.admit(&host).expect("admits wide manual manifest");
        assert_eq!(admitted.source_declarations_ref().len(), 8);
    }

    #[test]
    fn c_import_wide_scalars_manifest_and_legacy_false() {
        let strip_comments = |src: &str| -> String {
            src.lines()
                .filter(|l| !l.trim_start().starts_with("//"))
                .collect::<Vec<_>>()
                .join("\n")
        };
        let legacy_h = "// auto-ffi-c provider lc/1 target=x86_64-pc-windows-msvc
// auto-ffi-c fn lc_ok form=pure ret=i32
int32_t lc_ok(int32_t a, bool b);
";
        let legacy_entries = crate::c_import::parse_annotations(legacy_h).unwrap();
        let legacy_decls = crate::c_import::parse_declarations(&strip_comments(legacy_h));
        let legacy_m = crate::c_import::to_manual_manifest(
            "lc",
            &legacy_entries,
            &legacy_decls,
            "rlc/1",
            &provider_digest(legacy_h),
        )
        .expect("legacy C import");
        assert!(!legacy_m.facts.functions[0].resource.as_ref().unwrap().wide_scalars);

        let wide_h = "// auto-ffi-c provider wc/1 target=x86_64-pc-windows-msvc
// auto-ffi-c fn wc_u32 form=pure ret=u32
uint32_t wc_u32(uint32_t a, uint32_t b);
// auto-ffi-c fn wc_mix form=pure ret=f64
double wc_mix(int64_t a, float b, double c, uint64_t d);
// auto-ffi-c fn wc_ch form=pure ret=char
char32_t wc_ch(char32_t c);
// auto-ffi-c fn wc_void form=pure ret=void
void wc_void(uint64_t n);
// auto-ffi-c fn wc_fal form=fallible ret=i64 errors=bad:-3
int32_t wc_fal(int64_t x, int64_t* out);
";
        let wide_entries = crate::c_import::parse_annotations(wide_h).unwrap();
        let wide_decls = crate::c_import::parse_declarations(&strip_comments(wide_h));
        let wide_m = crate::c_import::to_manual_manifest(
            "wc",
            &wide_entries,
            &wide_decls,
            "rwc/1",
            &provider_digest(wide_h),
        )
            .expect("wide C import");
        assert_eq!(wide_m.facts.functions.len(), 5);
        assert!(
            wide_m
                .facts
                .functions
                .iter()
                .all(|f| f.resource.as_ref().unwrap().wide_scalars)
        );
    }

    #[test]
    fn imports_owned_str_bytes_rust_and_c_and_preserves_legacy_flags() {
        let strip_comments = |src: &str| -> String {
            src.lines()
                .filter(|l| !l.trim_start().starts_with("//"))
                .collect::<Vec<_>>()
                .join("\n")
        };
        let legacy_src = "//! auto-ffi provider p/1 target=x86_64-pc-windows-msvc profile=p.v1
// auto-ffi fn n symbol=p.n.v1 form=pure ret=i32
pub fn n(s: &str) -> i32 { s.len() as i32 }
";
        let legacy_r = import(legacy_src).unwrap();
        let legacy_shim = generate_shim(&legacy_r);
        assert!(!legacy_shim.contains("AceOwnedBuf"));
        assert!(!legacy_shim.contains("__f0_bytes"));
        let legacy_m =
            to_manual_manifest(&legacy_r, "r/1", &provider_digest(legacy_src), &shim_digest(&legacy_shim)).unwrap();
        assert!(!legacy_m.facts.functions[0].resource.as_ref().unwrap().owned_bytes);

        let rs_src = "//! auto-ffi provider ob/1 target=x86_64-pc-windows-msvc profile=ob.v1
// auto-ffi fn make_s symbol=ob.make_s.v1 form=pure ret=Str
pub fn make_s(s: &str) -> String { format!(\"{s}!\") }
// auto-ffi fn hash_b symbol=ob.hash_b.v1 form=pure ret=Bytes
pub fn hash_b(b: &[u8]) -> Vec<u8> { b.to_vec() }
// auto-ffi fn try_s symbol=ob.try_s.v1 form=fallible ret=Str errors=bad:-1
pub fn try_s(b: &[u8]) -> Option<String> { std::str::from_utf8(b).ok().map(str::to_string) }
// auto-ffi fn try_b symbol=ob.try_b.v1 form=fallible ret=Bytes errors=bad:-2
pub fn try_b(k: i32) -> Option<Vec<u8>> { if k > 0 { Some(vec![k as u8]) } else { None } }
";
        let rs_r = import(rs_src).unwrap();
        let rs_shim = generate_shim(&rs_r);
        assert!(rs_shim.contains("pub struct AceOwnedBuf"));
        assert!(rs_shim.contains("__ace_rust_drop_owned_buf"));
        assert!(rs_shim.contains("fn __f0_bytes("));
        let rs_m =
            to_manual_manifest(&rs_r, "rob/1", &provider_digest(rs_src), &shim_digest(&rs_shim)).unwrap();
        assert_eq!(rs_m.facts.functions.len(), 4);
        assert!(rs_m.facts.functions.iter().all(|f| {
            let r = f.resource.as_ref().unwrap();
            r.owned_bytes && !r.wide_scalars
        }));

        let c_h = "// auto-ffi-c header cob
typedef struct AceOwnedBuf { uint8_t* ptr; uint64_t len; uint64_t cap; void (*drop)(uint8_t*, uint64_t, uint64_t); } AceOwnedBuf;
typedef uint8_t ace_byte_t;
// auto-ffi-c fn c_str form=pure ret=Str
void c_str(const uint8_t* s, uint64_t n, AceOwnedBuf* out);
// auto-ffi-c fn c_bytes form=pure ret=Bytes
void c_bytes(const ace_byte_t* b, uint64_t n, AceOwnedBuf* out);
// auto-ffi-c fn c_fstr form=fallible ret=Str errors=bad:-1
int32_t c_fstr(int32_t x, AceOwnedBuf* out);
// auto-ffi-c fn c_fbytes form=fallible ret=Bytes errors=bad:-2
int32_t c_fbytes(const ace_byte_t* b, uint64_t n, AceOwnedBuf* out);
";
        let c_entries = crate::c_import::parse_annotations(c_h).unwrap();
        let c_decls = crate::c_import::parse_declarations(&strip_comments(c_h));
        let c_m = crate::c_import::to_manual_manifest("cob", &c_entries, &c_decls, "rcob/1", &provider_digest(c_h)).unwrap();
        assert_eq!(c_m.facts.functions.len(), 4);
        assert!(c_m.facts.functions.iter().all(|f| {
            let r = f.resource.as_ref().unwrap();
            r.owned_bytes && !r.wide_scalars
        }));

        // Negative: C Str/Bytes return without trailing `AceOwnedBuf*` must fail domain validation.
        let bad_missing_out = "// auto-ffi-c fn bad_str form=pure ret=Str
void bad_str(const uint8_t* s, uint64_t n);
";
        let bad_e = crate::c_import::parse_annotations(bad_missing_out).unwrap();
        let bad_d = crate::c_import::parse_declarations(&strip_comments(bad_missing_out));
        assert!(crate::c_import::to_manual_manifest("bad", &bad_e, &bad_d, "rbad/1", &provider_digest(bad_missing_out)).is_err());

        // Negative: C pure Str returning non-void must fail domain validation.
        let bad_ret = "// auto-ffi-c fn bad_str2 form=pure ret=Str
typedef struct AceOwnedBuf { uint8_t* ptr; uint64_t len; uint64_t cap; void (*drop)(uint8_t*, uint64_t, uint64_t); } AceOwnedBuf;
int32_t bad_str2(AceOwnedBuf* out);
";
        let bad_e2 = crate::c_import::parse_annotations(bad_ret).unwrap();
        let bad_d2 = crate::c_import::parse_declarations(&strip_comments(bad_ret));
        assert!(crate::c_import::to_manual_manifest("bad", &bad_e2, &bad_d2, "rbad/1", &provider_digest(bad_ret)).is_err());
    }
}

/// The decoder of the generated shim, compiled from the very text that is
/// emitted into every provider (`include!` of the prelude file): no build
/// inside the test, and the assertions run the same source a provider runs.
/// It is the defensive second gate behind the AV admission, so it is held to
/// the same acceptance: both wire versions, and one encoding per value.
///
/// Inside a provider crate every field of these `pub` types is read by the
/// provider's own code; this private module drives the decoder alone, so the
/// fields it does not read would be reported as dead.
#[cfg(test)]
#[allow(dead_code)]
mod frame_shim_prelude_tests {
    include!("frame_shim_prelude.rs");

    /// The one sample table both implementations of the frame grammar are
    /// tested against; the AV admission's test (`ace-av-core`) includes the
    /// same file.
    mod samples {
        include!("frame_wire_samples.rs");
    }

    const V1: &str = "p967.frame/1\n";
    const V2: &str = "p967.frame/2\n";

    fn positional(tag: &str, payload: &str) -> String {
        format!("r n 0\n\np 1\n{tag} {}\n{payload}\nk 0\n", payload.len())
    }

    fn receiver(tag: &str, payload: &str) -> String {
        format!("r {tag} {}\n{payload}\np 0\nk 0\n", payload.len())
    }

    fn kwarg(tag: &str, payload: &str) -> String {
        format!(
            "r n 0\n\np 0\nk 1\n2\nxf{tag} {}\n{payload}\n",
            payload.len()
        )
    }

    fn decode(text: &str) -> Result<F0Frame, &'static str> {
        __f0_frame_decode(text.as_bytes())
    }

    fn first(frame: &F0Frame) -> F0Val {
        frame.positionals[0].clone()
    }

    /// The named reason a frame was refused (the generated types carry no
    /// equality, so a refusal is observed through its reason).
    fn refused(text: &str) -> &'static str {
        match decode(text) {
            Ok(frame) => panic!("admitted: {frame:?}"),
            Err(reason) => reason,
        }
    }

    #[test]
    fn version_one_decodes_its_five_tags_and_keeps_the_version() {
        let f = decode(&format!("{V1}{}", positional("t", "F:2.5"))).expect("a /1 frame decodes");
        assert_eq!(f.version, 1);
        assert!(matches!(first(&f), F0Val::Text(t) if t == "F:2.5"));
        for (tag, payload) in [("n", ""), ("i", "42"), ("b", "1"), ("o", "7")] {
            let text = if tag == "n" {
                format!("{V1}r n 0\n\np 1\nn 0\n\nk 0\n")
            } else {
                format!("{V1}{}", positional(tag, payload))
            };
            assert!(decode(&text).is_ok(), "{tag} {payload}");
        }
    }

    #[test]
    fn version_two_decodes_typed_floats_from_their_exact_patterns() {
        // sqrt(2.0) as an f64 pattern: 0x3FF6A09E667F3BCD
        for (payload, want) in [("523988 162201 4144077", 0x3FF6_A09E_667F_3BCDu64)] {
            let f = decode(&format!("{V2}{}", positional("d", payload))).expect("an f64 decodes");
            assert_eq!(f.version, 2);
            assert!(
                matches!(first(&f), F0Val::F64(bits) if bits == want),
                "{:?}",
                first(&f)
            );
        }
        for (payload, want) in [
            ("0 512 0", 0x8000_0000u32),
            ("0 509 4194303", 0x7F7F_FFFFu32),
        ] {
            let f = decode(&format!("{V2}{}", positional("f", payload))).expect("an f32 decodes");
            assert_eq!(f.version, 2);
            assert!(
                matches!(first(&f), F0Val::F32(bits) if bits == want),
                "{:?}",
                first(&f)
            );
        }
        // text is text in a version-2 frame: the legacy `F:` decoding is the
        // provider's business and is selected by `version`, never here
        let f = decode(&format!("{V2}{}", positional("t", "F:2.5"))).expect("text decodes");
        assert!(matches!(first(&f), F0Val::Text(t) if t == "F:2.5"));
    }

    /// PLAN-1129 review R-05: an f32 is its 32-bit pattern alone. A payload
    /// that sets the 32 bits above it is refused in every slot — it used to
    /// be truncated with `as u32`, so `0 0 0` and `2097151 0 0` both read
    /// as +0.0.
    #[test]
    fn an_f32_with_upper_bits_is_rejected_in_every_slot_not_truncated() {
        for payload in [
            "0 1024 0",
            "0 1048576 0",
            "1 0 0",
            "2097151 0 0",
            "0 2097151 0",
            "2097151 2097151 4194303",
        ] {
            for body in [
                positional("f", payload),
                receiver("f", payload),
                kwarg("f", payload),
            ] {
                assert_eq!(
                    refused(&format!("{V2}{body}")),
                    "typed float f payload exceeds 32 bits",
                    "{body:?}"
                );
            }
        }
        // the control: the same words under `d` are a legal f64 pattern
        assert!(decode(&format!(
            "{V2}{}",
            positional("d", "2097151 2097151 4194303")
        ))
        .is_ok());
        // and a zero f32 has exactly one spelling
        let f = decode(&format!("{V2}{}", positional("f", "0 0 0"))).expect("+0.0");
        assert!(matches!(first(&f), F0Val::F32(0)));
    }

    #[test]
    fn typed_tags_never_ride_a_version_one_frame() {
        for tag in ["d", "f"] {
            assert_eq!(
                refused(&format!("{V1}{}", positional(tag, "0 0 0"))),
                "unknown tag",
                "{tag}"
            );
        }
        for header in ["p967.frame/4\n", ""] {
            assert_eq!(
                refused(&format!("{header}r n 0\n\np 0\nk 0\n")),
                "bad magic/version header"
            );
        }
    }

    #[test]
    fn version_three_decodes_the_two_slots_and_keeps_the_version() {
        // PLAN-1137: the receiver-less numeric protocol frame.
        let text = "p967.frame/3\nr n 0\n\np 2\no 1\n7\no 1\n9\nk 1\n2\nopt 3\nsub\n";
        let f = decode(text).expect("a /3 frame decodes");
        assert_eq!(f.version, 3);
        assert!(matches!(f.receiver, F0Val::None));
        assert!(matches!(
            &f.positionals[..],
            [F0Val::Opaque(7), F0Val::Opaque(9)]
        ));
        assert_eq!(f.kwargs[0].name, "op");
        assert!(matches!(&f.kwargs[0].value, F0Val::Text(t) if t == "sub"));
        // the typed tags ride /3 exactly as they ride /2
        let f = decode(&format!("{}{}", samples::V3, positional("d", "0 512 0")))
            .expect("a typed value rides /3");
        assert!(matches!(first(&f), F0Val::F64(bits) if bits == 512 << 22));
        assert_eq!(
            refused(&format!("{}{}", samples::V3, positional("x", "1\n1"))),
            "unknown tag"
        );
    }

    #[test]
    fn malformed_float_words_keep_their_named_reasons() {
        for (payload, reason) in [
            ("0 0", "typed float payload is not `<w2> <w1> <w0>`"),
            ("0 0 0 0", "typed float payload is not `<w2> <w1> <w0>`"),
            ("2097152 0 0", "typed float word is out of range"),
            ("0 2097152 0", "typed float word is out of range"),
            ("0 0 4194304", "typed float word is out of range"),
            ("12345678 0 0", "typed float word is out of range"),
            ("0 -1 0", "typed float word is not a decimal"),
            ("0 +1 0", "typed float word is not a decimal"),
        ] {
            for tag in ["d", "f"] {
                assert_eq!(
                    refused(&format!("{V2}{}", positional(tag, payload))),
                    reason,
                    "{tag} {payload}"
                );
            }
        }
    }

    /// PLAN-1129 review R-10: the decoder is judged by the shared sample
    /// table — the same frames, with the same verdicts, that the AV
    /// admission's test runs through the validator. A `Reject` row pins the
    /// reason, so the two implementations name a malformed float payload the
    /// same way.
    #[test]
    fn the_decoder_judges_the_shared_wire_samples_as_recorded() {
        let rows = samples::all_samples();
        assert!(rows.len() > 500, "{} samples", rows.len());
        let (mut accepted, mut refused_count) = (0, 0);
        for (frame, verdict) in &rows {
            let got = decode(frame);
            let admitted = got.is_ok();
            match verdict {
                samples::Verdict::Accept => assert!(got.is_ok(), "{frame:?}: {:?}", got.err()),
                samples::Verdict::Reject(reason) => {
                    assert_eq!(got.as_ref().err(), Some(reason), "{frame:?}")
                }
                samples::Verdict::Rejected => assert!(got.is_err(), "{frame:?}"),
            }
            if admitted {
                accepted += 1;
            } else {
                refused_count += 1;
            }
        }
        assert!(
            accepted > 200 && refused_count > 200,
            "accepted {accepted}, refused {refused_count}"
        );
    }

    /// The canonical spelling decodes back to the very pattern, for both
    /// widths: the batch the generated rows are built from, walked directly.
    #[test]
    fn the_canonical_spelling_decodes_back_to_its_pattern() {
        for bits in samples::patterns() {
            let f = decode(&format!(
                "{V2}{}",
                samples::positional("d", &samples::canonical(bits))
            ))
            .expect("canonical d");
            assert!(matches!(first(&f), F0Val::F64(b) if b == bits), "{bits:#x}");
            let low = bits & 0xFFFF_FFFF;
            let f = decode(&format!(
                "{V2}{}",
                samples::positional("f", &samples::canonical(low))
            ))
            .expect("canonical f");
            assert!(
                matches!(first(&f), F0Val::F32(b) if u64::from(b) == low),
                "{low:#x}"
            );
        }
    }
}

/// PLAN-1007 T-C01 (C01-AV part 2c): the `complete_event` form.
#[cfg(test)]
mod p1007_event_tests {
    use super::*;

    const HEADER: &str = "//! auto-ffi provider p1007/1 target=x86_64-pc-windows-msvc profile=p.v1
";

    fn src(fn_src: &str) -> String {
        format!(
            "{HEADER}// auto-ffi fn fetch symbol=p1007.fetch.v1 form=complete_event
{fn_src}
"
        )
    }

    const GOOD: &str = "pub fn fetch(ctx: i64, port: u64, w: i32, h: i32) -> i32 { 0 }";

    #[test]
    fn event_form_imports_with_its_own_shape() {
        let m = import(&src(GOOD)).expect("imports");
        assert_eq!(m.functions.len(), 1);
        let f = &m.functions[0];
        assert_eq!(f.completion, Some(RustCompletion::Event));
        assert!(!f.completion.unwrap().is_async());
        // The host lanes are never source-visible.
        assert_eq!(
            f.params,
            [
                RustParam::EventCtx,
                RustParam::EventPort,
                RustParam::I32,
                RustParam::I32
            ]
        );
        let shim = generate_shim(&m);
        assert!(
            shim.contains(
                "pub extern \"C\" fn p1007_fetch_v1(ctx: i64, port: u64, args: *const i32, argc: u8) -> i32"
            ),
            "{shim}"
        );
        assert!(shim.contains("fetch(ctx, port, a0, a1)"), "{shim}");
        // The manifest carries the kind; the event lanes are not lanes.
        let manual = to_manual_manifest(
            &m,
            "p1007-review/1",
            &provider_digest(&src(GOOD)),
            &shim_digest(&shim),
        )
        .expect("manual manifest");
        let fact = &manual.facts.functions[0];
        assert_eq!(
            fact.completion,
            Some(ace_foreign_contract::Completion::Event)
        );
        let sig = fact.resource.as_ref().expect("resource sig");
        assert_eq!(sig.params, [ResKind::I32, ResKind::I32]);
    }

    #[test]
    fn event_form_rejects_shapes_outside_its_domain_by_name() {
        // a non-i32 source argument
        let bad_arg = import(&src(
            "pub fn fetch(ctx: i64, port: u64, flag: bool) -> i32 { 0 }",
        ))
        .unwrap_err();
        assert_eq!(bad_arg.code, "rust-import.completion");
        // no source argument at all
        let no_args = import(&src("pub fn fetch(ctx: i64, port: u64) -> i32 { 0 }")).unwrap_err();
        assert_eq!(no_args.code, "rust-import.completion");
        // host lanes in the wrong order
        let swapped = import(&src(
            "pub fn fetch(port: u64, ctx: i64, w: i32) -> i32 { 0 }",
        ))
        .unwrap_err();
        assert_eq!(swapped.code, "rust-import.domain");
        // a non-i32 status
        let bad_ret = import(&src(
            "pub fn fetch(ctx: i64, port: u64, w: i32) -> bool { true }",
        ))
        .unwrap_err();
        assert!(bad_ret.code.starts_with("rust-import."), "{bad_ret:?}");
        // an annotation asking for a value out
        let with_ret = import(&format!(
            "{HEADER}// auto-ffi fn fetch symbol=p1007.fetch.v1 form=complete_event ret=i32
{GOOD}
"
        ))
        .unwrap_err();
        assert_eq!(with_ret.code, "rust-import.completion");
    }

    #[test]
    fn host_lanes_need_the_event_form() {
        // The host lanes in their legal position, under another form.
        let plain = format!(
            "{HEADER}// auto-ffi fn fetch symbol=p1007.fetch.v1 form=pure ret=i32
pub fn fetch(ctx: i64, port: u64, w: i32) -> i32 {{ 0 }}
"
        );
        let err = import(&plain).unwrap_err();
        assert_eq!(err.code, "rust-import.domain");
        assert!(err.message.contains("complete_event"), "{}", err.message);
        // The host lanes out of position are rejected under every form.
        let misplaced = format!(
            "{HEADER}// auto-ffi fn fetch symbol=p1007.fetch.v1 form=complete_event
pub fn fetch(w: i32, ctx: i64, port: u64) -> i32 {{ 0 }}
"
        );
        let err = import(&misplaced).unwrap_err();
        assert_eq!(err.code, "rust-import.domain");
        assert!(
            err.message.contains("first two parameters"),
            "{}",
            err.message
        );
    }

    #[test]
    fn earlier_manifests_stay_byte_identical() {
        // `completion` is written only for the EVENT kind: a provider
        // without it projects exactly as before.
        let plain = format!(
            "{HEADER}// auto-ffi fn size symbol=p1007.size.v1 form=pure ret=i32
pub fn size(s: &str) -> i32 {{ 0 }}
"
        );
        let m = import(&plain).expect("imports");
        let shim = generate_shim(&m);
        let manual = to_manual_manifest(
            &m,
            "p1007-review/1",
            &provider_digest(&plain),
            &shim_digest(&shim),
        )
        .expect("manual manifest");
        assert!(manual
            .facts
            .functions
            .iter()
            .all(|f| f.completion.is_none()));
        let json = serde_json::to_string(&manual.facts.functions[0]).unwrap();
        assert!(!json.contains("completion"), "{json}");
    }
}

/// PLAN-1007 T-C01 (C01-AV part 3b): `ret=unit` event jobs.
#[cfg(test)]
mod p1007_event_unit_tests {
    use super::*;

    const HEADER: &str =
        "//! auto-ffi provider p1007u/1 target=x86_64-pc-windows-msvc profile=p.v1\n";

    fn src(annotation_ret: &str, fn_src: &str) -> String {
        format!(
            "{HEADER}// auto-ffi fn start symbol=p1007.start.v1 form=complete_event{annotation_ret}\n{fn_src}\n"
        )
    }

    #[test]
    fn unit_event_imports_and_its_shim_passes_the_start_status() {
        let source = src(
            " ret=unit",
            "pub fn start(_ctx: i64, _port: u64, code: i32) -> i32 { if code < 0 { -7 } else { 0 } }",
        );
        let m = import(&source).expect("imports");
        assert_eq!(m.functions[0].completion, Some(RustCompletion::EventUnit));
        let shim = generate_shim(&m);
        assert!(shim.contains("Ok(status) => status,"), "{shim}");
        assert!(shim.contains("Err(_) => 1,"), "{shim}");
        assert!(shim.contains("start(ctx, port, a0)"), "{shim}");
        let manual = to_manual_manifest(
            &m,
            "p1007u-review/1",
            &provider_digest(&source),
            &shim_digest(&shim),
        )
        .expect("manual manifest");
        let fact = &manual.facts.functions[0];
        assert_eq!(
            fact.completion,
            Some(ace_foreign_contract::Completion::EventUnit)
        );
    }

    #[test]
    fn unit_event_rejects_mismatched_shapes_by_name() {
        // a unit job cannot drop its start status
        let unit_fn = import(&src(
            " ret=unit",
            "pub fn start(_ctx: i64, _port: u64, code: i32) {}",
        ))
        .unwrap_err();
        assert_eq!(unit_fn.code, "rust-import.domain");
        // a bare unit fn is not an event start either
        let bare = import(&src(
            "",
            "pub fn start(_ctx: i64, _port: u64, code: i32) -> () {}",
        ))
        .unwrap_err();
        assert_eq!(bare.code, "rust-import.domain");
        // `ret` may be declared only once
        let value = import(&src(
            " ret=unit ret=i32",
            "pub fn start(_ctx: i64, _port: u64, code: i32) -> i32 { 0 }",
        ))
        .unwrap_err();
        assert_eq!(value.code, "rust-import.completion");
        // ret=unit on the other completion forms stays rejected
        let sync = import(&format!(
            "{HEADER}// auto-ffi fn s symbol=p1007.s.v1 form=complete_sync ret=unit\npub fn s(x: i32) {{}}\n"
        ))
        .unwrap_err();
        assert_eq!(sync.code, "rust-import.completion");
    }

    #[test]
    fn view_event_imports_with_start_status_and_event_view_completion() {
        let source = src(
            " ret=view",
            "pub fn start(_ctx: i64, _port: u64, topic: i32) -> i32 { 0 }",
        );
        let m = import(&source).expect("imports");
        assert_eq!(m.functions[0].completion, Some(RustCompletion::EventView));
        let shim = generate_shim(&m);
        assert!(shim.contains("Ok(status) => status,"), "{shim}");
        assert!(shim.contains("start(ctx, port, a0)"), "{shim}");
        let manual = to_manual_manifest(
            &m,
            "p1007-review/1",
            &provider_digest(&source),
            &shim_digest(&shim),
        )
        .expect("manual manifest");
        let fact = &manual.facts.functions[0];
        assert_eq!(
            fact.completion,
            Some(ace_foreign_contract::Completion::EventView)
        );
    }

    #[test]
    fn event_shim_prelude_emits_only_for_event_manifests() {
        let non_event = import(&format!(
            "{HEADER}// auto-ffi fn add_one symbol=p1007.add_one.v1 form=pure ret=i32\npub fn add_one(_s: &str) -> i32 {{ 1 }}\n"
        ))
        .expect("imports");
        let non_event_shim = generate_shim(&non_event);
        assert!(
            !non_event_shim.contains("ace_port_complete"),
            "non-event F0 shim must stay byte-identical"
        );

        let ev = import(&src(
            "",
            "pub fn start(_ctx: i64, _port: u64, x: i32) -> i32 { x }",
        ))
        .expect("imports");
        let ev_shim = generate_shim(&ev);
        assert!(ev_shim.contains("pub fn ace_port_complete("));
        assert!(ev_shim.contains("pub fn ace_port_complete_view("));
        assert!(ev_shim.contains("pub fn ace_sub_push_view("));
    }

    #[test]
    fn linux_target_manifest_uses_linux_target_and_sysv64_callconv() {
        let linux_src = format!(
            "//! auto-ffi provider f0_text/1 target={F0_LINUX_TARGET} profile=f0-text.v1\n\
             // auto-ffi fn text_byte_len symbol=f0.text.byte_len.v1 form=pure ret=i32\n\
             pub fn text_byte_len(s: &str) -> i32 {{ s.as_bytes().len() as i32 }}\n"
        );
        let m = import(&linux_src).expect("linux import");
        assert_eq!(m.target, F0_LINUX_TARGET);
        let shim = generate_shim(&m);
        let manual = to_manual_manifest_for_target(
            &m,
            "p1007-linux/1",
            &provider_digest(&linux_src),
            &shim_digest(&shim),
            F0_LINUX_TARGET,
        )
        .expect("linux manual manifest");
        assert_eq!(manual.target, "x86_64-unknown-linux-gnu");
        assert_eq!(manual.callconv, "sysv64");
        assert!(manual.validate().is_ok());

        let mismatch = to_manual_manifest_for_target(
            &m,
            "p1007-linux/1",
            &provider_digest(&linux_src),
            &shim_digest(&shim),
            "x86_64-unknown-linux-musl",
        )
        .unwrap_err();
        assert!(mismatch.contains("frozen F0 target"), "{mismatch}");

        let mut musl_manifest = m.clone();
        musl_manifest.target = "x86_64-unknown-linux-musl".into();
        let unsupported = to_manual_manifest_for_target(
            &musl_manifest,
            "p1007-linux/1",
            &provider_digest(&linux_src),
            &shim_digest(&shim),
            "x86_64-unknown-linux-musl",
        )
        .unwrap_err();
        assert!(unsupported.contains("rust-import.target"), "{unsupported}");
    }
}

#[cfg(test)]
mod ffi_2a_repr_c_tests {
    use super::*;

    #[test]
    fn parses_rust_repr_c_structs_enums_and_emits_safe_shim_and_manifest() {
        let src = r#"
//! auto-ffi provider rs_geo/1.0 target=x86_64-pc-windows-msvc profile=ace.foreign.source/1

#[repr(u32)]
#[derive(Clone, Copy)]
pub enum Color {
    Red = 1,
    Blue = 2,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Boxed {
    pub origin: Point,
    pub tint: Color,
    pub vals: [i32; 2],
}

// auto-ffi fn add_pt symbol=geo.add.pt.v1 form=pure ret=struct:Point
pub fn add_pt(a: Point, b: &Point) -> Point {
    Point { x: a.x + b.x, y: a.y + b.y }
}

// auto-ffi fn scale_mut symbol=geo.scale.mut.v1 form=fallible ret=struct:Point errors=bad:-1
pub fn scale_mut(p: &mut Point, k: i32) -> Result<Point, i32> {
    if k == 0 {
        return Err(-1);
    }
    p.x *= k;
    p.y *= k;
    Ok(*p)
}

// auto-ffi fn tint_next symbol=geo.tint.next.v1 form=pure ret=enum:Color
pub fn tint_next(c: Color, bx: &Boxed) -> Color {
    let _ = bx;
    c
}
"#;
        let m = import(src).unwrap();
        assert_eq!(m.functions.len(), 3);
        let shim = generate_shim(&m);
        assert!(shim.contains("fn __f0_enum_Color(raw: u32) -> Color"));
        assert!(shim.contains("p0: Point, p1: *const Point"));
        assert!(shim.contains("p0: *mut Point, p1: i32, out: *mut Point"));

        let man = to_manual_manifest(&m, "r1", &"a".repeat(64), &"b".repeat(64)).unwrap();
        let s0 = man.facts.functions[0].resource.as_ref().unwrap();
        assert!(s0.repr_c);
        assert!(matches!(s0.params[0], ResKind::RecVal(_)));
        assert!(matches!(
            s0.params[1],
            ResKind::RecPtr {
                role: ViewRole::Const,
                ..
            }
        ));
        let s1 = man.facts.functions[1].resource.as_ref().unwrap();
        assert!(s1.repr_c && s1.atomic);
        assert!(matches!(
            s1.params[0],
            ResKind::RecPtr {
                role: ViewRole::Mut,
                ..
            }
        ));
        let s2 = man.facts.functions[2].resource.as_ref().unwrap();
        assert!(matches!(&s2.params[0], ResKind::CEnum(e) if e.unsigned));
    }

    #[test]
    fn parses_typed_handles_and_structured_result_option_rust_imports() {
        let src = r#"
//! auto-ffi provider kv/1.0 target=x86_64-pc-windows-msvc profile=ace.f0.win64/1
// auto-ffi handle KvStore
pub struct KvStore { pub count: i32 }

// auto-ffi fn kv_open symbol=kv.open.v1 form=pure ret=handle:KvStore
pub fn kv_open(init: i32) -> Box<KvStore> {
    Box::new(KvStore { count: init })
}

// auto-ffi fn kv_try_open symbol=kv.try_open.v1 ret=option:handle:KvStore
pub fn kv_try_open(init: i32) -> Option<Box<KvStore>> {
    if init < 0 { None } else { Some(Box::new(KvStore { count: init })) }
}

// auto-ffi fn kv_get symbol=kv.get.v1 ret=result:i32
pub fn kv_get(s: &KvStore) -> Result<i32, i32> {
    Ok(s.count)
}

// auto-ffi fn kv_add symbol=kv.add.v1 ret=result:void
pub fn kv_add(s: &mut KvStore, delta: i32) -> Result<(), i32> {
    if delta < 0 { Err(-5) } else { s.count += delta; Ok(()) }
}

// auto-ffi fn kv_close symbol=kv.close.v1 form=pure ret=i32
pub fn kv_close(s: Box<KvStore>) -> i32 {
    s.count
}
"#;
        let m = import(src).unwrap();
        assert_eq!(m.handles.len(), 1);
        assert_eq!(
            m.handles[0].drop_symbol.as_deref(),
            Some("__f0_drop_KvStore")
        );
        let shim = generate_shim(&m);
        assert!(shim.contains("pub extern \"C\" fn __f0_drop_KvStore(raw: i64)"));
        assert!(shim.contains("drop(Box::from_raw(raw as *mut KvStore));"));
        assert!(shim.contains("Box::into_raw(kv_open("));
        assert!(shim.contains("&mut *(p0 as *mut KvStore)"));
        assert!(shim.contains("Box::from_raw(p0 as *mut KvStore)"));

        let man = to_manual_manifest(&m, "r1", &"a".repeat(64), &"b".repeat(64)).unwrap();
        let f0 = man.facts.functions[0].resource.as_ref().unwrap();
        assert!(f0.typed_handles);
        assert!(matches!(
            &f0.form,
            ResourceForm::Pure { ret: ResOut::TypedHandle(def) }
                if def.name == "KvStore" && def.drop_symbol.as_deref() == Some("__f0_drop_KvStore")
        ));
        let f1 = man.facts.functions[1].resource.as_ref().unwrap();
        assert_eq!(f1.structured_error, Some(StructuredReturn::Option));
        let f2 = man.facts.functions[2].resource.as_ref().unwrap();
        assert_eq!(f2.structured_error, Some(StructuredReturn::ResultI32));
        assert!(matches!(
            &f2.params[0],
            ResKind::TypedHandle { consume: false, .. }
        ));
        let f3 = man.facts.functions[3].resource.as_ref().unwrap();
        assert!(matches!(f3.form, ResourceForm::Fallible { out: None, .. }));
        let f4 = man.facts.functions[4].resource.as_ref().unwrap();
        assert!(matches!(
            &f4.params[0],
            ResKind::TypedHandle { consume: true, .. }
        ));
    }

    #[test]
    fn rust_general_callbacks_userdata_and_storable() {
        let src = r#"
//! auto-ffi provider rust_cb/1.0 target=x86_64-pc-windows-msvc profile=av.scalar/1

// auto-ffi fn apply_f64 symbol=rust.cb.apply_f64.v1 form=pure ret=f64
pub fn apply_f64(cb: extern "C" fn(f64, f64) -> f64, a: f64, b: f64) -> f64 {
    cb(a, b)
}

// auto-ffi fn apply_ud symbol=rust.cb.apply_ud.v1 form=pure ret=i32 storable=cb
pub fn apply_ud(cb: extern "C" fn(*mut std::ffi::c_void, i32) -> i32, ud: *mut std::ffi::c_void, x: i32) -> i32 {
    cb(ud, x)
}
"#;
        let m = import(src).unwrap();
        let shim = generate_shim(&m);
        assert!(shim.contains("pub extern \"C\" fn rust_cb_apply_f64_v1(p0: extern \"C\" fn(f64, f64) -> f64"));
        assert!(shim.contains("p0_ud: *mut std::ffi::c_void"));
        let man = to_manual_manifest(&m, "r1", &"a".repeat(64), &"b".repeat(64)).unwrap();
        assert!(man
            .facts
            .capabilities
            .iter()
            .any(|c| c == ace_foreign_contract::resource::STORABLE_CALLBACK_CAP));
        let r0 = man.facts.functions[0].resource.as_ref().unwrap();
        assert!(r0.general_callbacks);
        assert!(matches!(
            &r0.params[0],
            ResKind::GeneralCallback(cb)
                if cb.params == vec![ace_foreign_contract::resource::CallbackVal::F64, ace_foreign_contract::resource::CallbackVal::F64]
                    && cb.userdata_pos.is_none()
        ));
        let r1 = man.facts.functions[1].resource.as_ref().unwrap();
        assert!(!r1.noescape);
        assert!(matches!(
            &r1.params[0],
            ResKind::GeneralCallback(cb)
                if cb.mode == ace_foreign_contract::resource::CallbackMode::Storable
                    && cb.userdata_pos == Some(0)
        ));
    }

    #[test]
    fn rust_typed_slices_and_raw_ptr_projection() {
        let src = r#"
//! auto-ffi provider rust_slices/1.0 target=x86_64-pc-windows-msvc profile=av.scalar/1

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Pair { pub a: i32, pub b: i32 }

// auto-ffi fn scale_pairs symbol=rust.slices.scale.v1 form=fallible ret=result:i32 errors=bad:-1
pub fn scale_pairs(src: &[Pair], dst: &mut [i32], bias: *const i32) -> Result<i32, i32> {
    Ok(0)
}
"#;
        let m = import(src).unwrap();
        let shim = generate_shim(&m);
        assert!(shim.contains("d0: *const Pair, l0: u64"));
        assert!(shim.contains("d1: *mut i32, l1: u64"));
        assert!(shim.contains("p2: u64"));
        let man = to_manual_manifest(&m, "r1", &"a".repeat(64), &"b".repeat(64)).unwrap();
        assert!(man
            .facts
            .capabilities
            .iter()
            .any(|c| c == UNSAFE_RAW_PTR_CAP));
        let f0 = man.facts.functions[0].resource.as_ref().unwrap();
        assert!(f0.typed_slices);
        assert!(matches!(
            &f0.params[..],
            [
                ResKind::TypedSlice { elem: SliceElem::Rec(d), role: ViewRole::Const },
                ResKind::TypedSlice { elem: SliceElem::I32, role: ViewRole::Mut },
                ResKind::RawPtr { elem: SliceElem::I32, mutable: false },
            ] if d.name == "Pair"
        ));
    }
}
