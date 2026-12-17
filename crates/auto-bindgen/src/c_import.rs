//! PLAN-967 T-10 (AC-08): the C importer — REAL preprocessing (the
//! caller runs `cl /EP` via `ace-abi`'s ctool; the preprocessor owns
//! macros, includes and the target), then a BOUNDED declaration parser
//! over the preprocessed stream for the frozen C domain: scalar
//! functions, records (the shared FieldKind closure), enums (integer
//! constants), opaque handles, fn-pointer callbacks, and pointer+len
//! text views. Everything else (variadics, unions, bitfields, arrays,
//! wider pointer graphs) is a NAMED domain rejection — never silently
//! narrowed. The projection is the same `ace.foreign.manual/2` admission
//! every other lane consumes; no second FFI world.
//!
//! Declarations are SELECTED by annotation lines in the header
//! (`// auto-ffi-c fn <name> ...`) exactly like the Rust importer — the
//! metadata lives in the provider header itself, and every annotated
//! declaration must really exist in the preprocessed output with an
//! admitted shape.

use crate::rust_import::ImportError;
use ace_foreign_contract::manual::{ManualDecl, ManualManifest, MANUAL_SCHEMA_V2, SOURCE_CAP};
use ace_foreign_contract::resource::{
    CEnumDef, CFieldType, CStructDef, CallbackMode, CallbackSig, CallbackVal, FieldKind,
    OpaqueHandleDef, ResKind, ResOut, ResourceForm, ResourceSig, SliceElem, StructuredReturn,
    ViewRole, ASYNC_FFI_CAP, RESOURCE_CAP, RESOURCE_SIG_FORMAT, STORABLE_CALLBACK_CAP,
    UNSAFE_RAW_PTR_CAP,
};
use ace_foreign_contract::{
    ErrorModel, FactsSource, FnFact, FnForm, InterfaceFacts, LaneKind, FACTS_FORMAT,
};

/// C importer annotation markers (the metadata IS the header).
pub const C_ANNOTATION_PROVIDER: &str = "auto-ffi-c provider";
pub const C_ANNOTATION_FN: &str = "auto-ffi-c fn";
pub const C_ANNOTATION_HANDLE: &str = "auto-ffi-c handle";
pub const C_IMPORT_FORMAT: &str = "auto.bindgen.c-header/1";
/// The frozen physical target (pinned to the shared plan constant).
pub const C_TARGET: &str = "x86_64-pc-windows-msvc";
/// Linux gnu physical target for cross-built Aunix C providers (PLAN-1272).
pub const C_LINUX_TARGET: &str = "x86_64-unknown-linux-gnu";

/// The provider header line:
/// `// auto-ffi-c provider <name>/<version> target=<t>`
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CProviderHeader {
    pub name: String,
    pub version: String,
    pub target: String,
}

/// Parse the provider header annotation (exactly one, required first
/// annotation). The TARGET is an admission axis: a header for another
/// target is a named rejection, never a reinterpretation.
pub fn parse_provider_header(header: &str) -> Result<CProviderHeader, ImportError> {
    parse_provider_header_for_target(header, C_TARGET)
}

/// Target-parameterized twin of `parse_provider_header` for Linux cross-prep
/// and Linux-hosted workers (`C_LINUX_TARGET`).
pub fn parse_provider_header_for_target(
    header: &str,
    expected_target: &str,
) -> Result<CProviderHeader, ImportError> {
    let mut found: Option<CProviderHeader> = None;
    for (idx, line) in header.lines().enumerate() {
        let trimmed = line.trim_start();
        let Some(rest) = trimmed.strip_prefix("// ") else {
            continue;
        };
        let Some(body) = rest.trim().strip_prefix(C_ANNOTATION_PROVIDER) else {
            continue;
        };
        if found.is_some() {
            return Err(err(
                "c-import.header",
                format!("duplicate provider annotation (line {})", idx + 1),
            ));
        }
        let mut parts = body.trim().split_whitespace();
        let id_slash = parts.next().ok_or_else(|| {
            err(
                "c-import.header",
                format!(
                    "provider annotation needs `<name>/<version>` (line {})",
                    idx + 1
                ),
            )
        })?;
        let (name, version) = id_slash.split_once('/').ok_or_else(|| {
            err(
                "c-import.header",
                format!(
                    "provider identity must be `<name>/<version>` (line {})",
                    idx + 1
                ),
            )
        })?;
        let mut target = None;
        for part in parts {
            if let Some(v) = part.strip_prefix("target=") {
                target = Some(v.to_string());
            } else {
                return Err(err(
                    "c-import.header",
                    format!(
                        "unknown provider annotation field `{part}` (line {})",
                        idx + 1
                    ),
                ));
            }
        }
        let target = target.ok_or_else(|| {
            err(
                "c-import.header",
                format!("provider annotation needs target= (line {})", idx + 1),
            )
        })?;
        if target != expected_target {
            return Err(err(
                "c-import.target",
                format!("header target `{target}` is not the frozen import target `{expected_target}`"),
            ));
        }
        found = Some(CProviderHeader {
            name: name.to_string(),
            version: version.to_string(),
            target,
        });
    }
    found.ok_or_else(|| {
        err(
            "c-import.header",
            "missing `// auto-ffi-c provider <name>/<version> target=...` annotation",
        )
    })
}

fn err(code: &'static str, message: impl Into<String>) -> ImportError {
    ImportError {
        code,
        message: message.into(),
    }
}

/// FFI-2B nominal opaque handle declaration (`// auto-ffi-c handle <Name> [drop=<fn>]`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct CHandleDecl {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drop_symbol: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub drop_returns_i32: bool,
}

/// The frozen annotation grammar for one C entry:
/// `// auto-ffi-c fn <name> form=pure ret=i32|bool | form=fallible errors=n:-c[,..]`
#[derive(Debug, Clone, serde::Serialize)]
pub struct CEntry {
    pub name: String,
    pub form: CForm,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub out_params: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unsigned_enums: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub consume_params: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub storable_params: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ptr_params: Vec<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub async_completion: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub structured_error: Option<StructuredReturn>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub handles: Vec<CHandleDecl>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum CWideScalar {
    U32,
    I64,
    U64,
    F32,
    F64,
    Char,
    Bool,
}

impl CWideScalar {
    fn to_res_out(self) -> ResOut {
        match self {
            CWideScalar::U32 => ResOut::U32,
            CWideScalar::I64 => ResOut::I64,
            CWideScalar::U64 => ResOut::U64,
            CWideScalar::F32 => ResOut::F32,
            CWideScalar::F64 => ResOut::F64,
            CWideScalar::Char => ResOut::Char,
            CWideScalar::Bool => ResOut::Bool,
        }
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub enum CForm {
    PureI32,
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
    PureStruct { name: String },
    PureEnum { name: String },
    PureTypedHandle { name: String },
    FallibleI32 { errors: Vec<(String, i32)> },
    FallibleWide { out: CWideScalar, errors: Vec<(String, i32)> },
    FallibleOwnedStr { errors: Vec<(String, i32)> },
    FallibleOwnedBytes { errors: Vec<(String, i32)> },
    FallibleStruct { name: String, errors: Vec<(String, i32)> },
    FallibleEnum { name: String, errors: Vec<(String, i32)> },
    FallibleTypedHandle { name: String, errors: Vec<(String, i32)> },
    FallibleVoid { errors: Vec<(String, i32)> },
    AutoOptionTypedHandle { name: String, errors: Vec<(String, i32)> },
}

/// Parse `// auto-ffi-c handle <Name> [drop=<fn>[:i32]|none]` declarations from a C header.
pub fn parse_handle_annotations(header: &str) -> Result<Vec<CHandleDecl>, ImportError> {
    let mut handles = Vec::new();
    for (idx, line) in header.lines().enumerate() {
        let trimmed = line.trim_start();
        let Some(rest) = trimmed.strip_prefix("// ") else {
            continue;
        };
        let Some(body) = rest.trim().strip_prefix(C_ANNOTATION_HANDLE) else {
            continue;
        };
        let mut parts = body.trim().split_whitespace();
        let name = parts.next().unwrap_or_default().to_string();
        if name.is_empty() || !is_c_ident(&name) {
            return Err(err(
                "c-import.annotation",
                format!("handle annotation needs a C identifier (line {})", idx + 1),
            ));
        }
        if handles.iter().any(|h: &CHandleDecl| h.name == name) {
            return Err(err(
                "c-import.duplicate",
                format!("duplicate handle annotation `{name}`"),
            ));
        }
        let mut drop_symbol: Option<String> = None;
        let mut drop_returns_i32 = false;
        let mut saw_drop = false;
        for part in parts {
            if let Some(v) = part.strip_prefix("drop=") {
                if saw_drop {
                    return Err(err(
                        "c-import.annotation",
                        format!("duplicate drop= in handle `{name}` (line {})", idx + 1),
                    ));
                }
                saw_drop = true;
                if v != "none" {
                    let (sym, ret_i32) = if let Some(s) = v.strip_suffix(":i32") {
                        (s, true)
                    } else {
                        (v, false)
                    };
                    if !is_c_ident(sym) {
                        return Err(err(
                            "c-import.annotation",
                            format!("handle `{name}` drop symbol `{v}` is not a valid C identifier (line {})", idx + 1),
                        ));
                    }
                    drop_symbol = Some(sym.to_string());
                    drop_returns_i32 = ret_i32;
                }
            } else {
                return Err(err(
                    "c-import.annotation",
                    format!("unknown handle annotation field `{part}` (line {})", idx + 1),
                ));
            }
        }
        handles.push(CHandleDecl {
            name,
            drop_symbol,
            drop_returns_i32,
        });
    }
    Ok(handles)
}

/// Parse the ANNOTATION lines out of the RAW header (before
/// preprocessing — comments vanish under /EP).
pub fn parse_annotations(header: &str) -> Result<Vec<CEntry>, ImportError> {
    let handles = parse_handle_annotations(header)?;
    let mut out = Vec::new();
    for (idx, line) in header.lines().enumerate() {
        let trimmed = line.trim_start();
        let Some(rest) = trimmed.strip_prefix("// ") else {
            continue;
        };
        let Some(body) = rest.trim().strip_prefix(C_ANNOTATION_FN) else {
            continue;
        };
        let mut parts = body.trim().split_whitespace();
        let name = parts.next().unwrap_or_default().to_string();
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return Err(err(
                "c-import.annotation",
                format!("fn annotation needs a C name (line {})", idx + 1),
            ));
        }
        let mut form = None;
        let mut ret = None;
        let mut errors: Vec<(String, i32)> = Vec::new();
        let mut out_params: Vec<String> = Vec::new();
        let mut unsigned_enums: Vec<String> = Vec::new();
        let mut consume_params: Vec<String> = Vec::new();
        let mut storable_params: Vec<String> = Vec::new();
        let mut ptr_params: Vec<String> = Vec::new();
        let mut async_completion = false;
        for part in parts {
            if let Some(v) = part.strip_prefix("form=") {
                form = Some(v.to_string());
            } else if let Some(v) = part.strip_prefix("ret=") {
                ret = Some(v.to_string());
            } else if let Some(v) = part.strip_prefix("out=") {
                for p in v.split(',') {
                    let p = p.trim();
                    if !p.is_empty() {
                        out_params.push(p.to_string());
                    }
                }
            } else if let Some(v) = part.strip_prefix("uenums=") {
                for e in v.split(',') {
                    let e = e.trim();
                    if !e.is_empty() {
                        unsigned_enums.push(e.to_string());
                    }
                }
            } else if let Some(v) = part.strip_prefix("consume=") {
                for p in v.split(',') {
                    let p = p.trim();
                    if !p.is_empty() {
                        consume_params.push(p.to_string());
                    }
                }
            } else if let Some(v) = part.strip_prefix("storable=") {
                for p in v.split(',') {
                    let p = p.trim();
                    if !p.is_empty() {
                        storable_params.push(p.to_string());
                    }
                }
            } else if part == "storable" {
                storable_params.push("*".to_string());
            } else if let Some(v) = part.strip_prefix("ptr=") {
                for p in v.split(',') {
                    let p = p.trim();
                    if !p.is_empty() {
                        ptr_params.push(p.to_string());
                    }
                }
            } else if part == "async" || part == "async=true" {
                async_completion = true;
            } else if let Some(v) = part.strip_prefix("errors=") {
                for pair in v.split(',') {
                    let (n, c) = pair.split_once(':').ok_or_else(|| {
                        err(
                            "c-import.annotation",
                            format!("error codes must be `name:-code` (line {})", idx + 1),
                        )
                    })?;
                    let c: i32 = c.parse().map_err(|_| {
                        err(
                            "c-import.annotation",
                            format!("error code `{c}` is not an i32 (line {})", idx + 1),
                        )
                    })?;
                    if c >= 0 {
                        return Err(err(
                            "c-import.annotation",
                            format!("status codes must be negative (line {})", idx + 1),
                        ));
                    }
                    errors.push((n.to_string(), c));
                }
            } else {
                return Err(err(
                    "c-import.annotation",
                    format!("unknown fn annotation field `{part}` (line {})", idx + 1),
                ));
            }
        }
        let (structured_error, inner_ret) = match ret.as_deref() {
            Some(r) if r.starts_with("result:") => {
                (Some(StructuredReturn::ResultI32), Some(r.trim_start_matches("result:")))
            }
            Some(r) if r.starts_with("option:") => {
                (Some(StructuredReturn::Option), Some(r.trim_start_matches("option:")))
            }
            other => (None, other),
        };
        let eff_form = match (form.as_deref(), structured_error, inner_ret) {
            (None, Some(StructuredReturn::Option), Some(r)) if r.starts_with("handle:") => {
                Some("auto_option_handle")
            }
            (None, Some(_), _) => Some("fallible"),
            (f, _, _) => f,
        };
        if matches!(eff_form, Some("fallible") | Some("auto_option_handle"))
            && structured_error.is_some()
            && errors.is_empty()
        {
            errors.push(("err".to_string(), -1));
        }
        let form = match (eff_form, inner_ret) {
            (Some("pure"), Some("i32")) => CForm::PureI32,
            (Some("pure"), Some("bool")) => CForm::PureBool,
            (Some("pure"), Some("u32")) => CForm::PureU32,
            (Some("pure"), Some("i64")) => CForm::PureI64,
            (Some("pure"), Some("u64")) => CForm::PureU64,
            (Some("pure"), Some("f32")) => CForm::PureF32,
            (Some("pure"), Some("f64")) => CForm::PureF64,
            (Some("pure"), Some("char")) => CForm::PureChar,
            (Some("pure"), Some("void" | "unit")) => CForm::PureVoid,
            (Some("pure"), Some("Str")) => CForm::PureOwnedStr,
            (Some("pure"), Some("Bytes")) => CForm::PureOwnedBytes,
            (Some("pure"), Some(s)) if s.starts_with("struct:") => CForm::PureStruct {
                name: s.trim_start_matches("struct:").to_string(),
            },
            (Some("pure"), Some(s)) if s.starts_with("enum:") => CForm::PureEnum {
                name: s.trim_start_matches("enum:").to_string(),
            },
            (Some("pure"), Some(s)) if s.starts_with("handle:") => CForm::PureTypedHandle {
                name: s.trim_start_matches("handle:").to_string(),
            },
            (Some("auto_option_handle"), Some(s)) if s.starts_with("handle:") => {
                CForm::AutoOptionTypedHandle {
                    name: s.trim_start_matches("handle:").to_string(),
                    errors,
                }
            }
            (Some("fallible"), None) if !errors.is_empty() => CForm::FallibleI32 { errors },
            (Some("fallible"), Some("i32")) if !errors.is_empty() => CForm::FallibleI32 { errors },
            (Some("fallible"), Some("void" | "unit")) if !errors.is_empty() => {
                CForm::FallibleVoid { errors }
            }
            (Some("fallible"), Some("bool")) if !errors.is_empty() => CForm::FallibleWide {
                out: CWideScalar::Bool,
                errors,
            },
            (Some("fallible"), Some("u32")) if !errors.is_empty() => CForm::FallibleWide {
                out: CWideScalar::U32,
                errors,
            },
            (Some("fallible"), Some("i64")) if !errors.is_empty() => CForm::FallibleWide {
                out: CWideScalar::I64,
                errors,
            },
            (Some("fallible"), Some("u64")) if !errors.is_empty() => CForm::FallibleWide {
                out: CWideScalar::U64,
                errors,
            },
            (Some("fallible"), Some("f32")) if !errors.is_empty() => CForm::FallibleWide {
                out: CWideScalar::F32,
                errors,
            },
            (Some("fallible"), Some("f64")) if !errors.is_empty() => CForm::FallibleWide {
                out: CWideScalar::F64,
                errors,
            },
            (Some("fallible"), Some("char")) if !errors.is_empty() => CForm::FallibleWide {
                out: CWideScalar::Char,
                errors,
            },
            (Some("fallible"), Some("Str")) if !errors.is_empty() => {
                CForm::FallibleOwnedStr { errors }
            }
            (Some("fallible"), Some("Bytes")) if !errors.is_empty() => {
                CForm::FallibleOwnedBytes { errors }
            }
            (Some("fallible"), Some(s)) if s.starts_with("struct:") && !errors.is_empty() => {
                CForm::FallibleStruct {
                    name: s.trim_start_matches("struct:").to_string(),
                    errors,
                }
            }
            (Some("fallible"), Some(s)) if s.starts_with("enum:") && !errors.is_empty() => {
                CForm::FallibleEnum {
                    name: s.trim_start_matches("enum:").to_string(),
                    errors,
                }
            }
            (Some("fallible"), Some(s)) if s.starts_with("handle:") && !errors.is_empty() => {
                CForm::FallibleTypedHandle {
                    name: s.trim_start_matches("handle:").to_string(),
                    errors,
                }
            }
            (f, r) => {
                return Err(err(
                    "c-import.domain",
                    format!("fn `{name}`: form `{f:?}` ret `{r:?}` is outside the C domain (line {})", idx + 1),
                ))
            }
        };
        if matches!(form, CForm::FallibleVoid { .. }) && structured_error.is_none() {
            return Err(err(
                "c-import.domain",
                format!("fn `{name}`: `ret=void` with `form=fallible` requires `ret=result:void` (line {})", idx + 1),
            ));
        }
        if matches!(structured_error, Some(StructuredReturn::ResultI32))
            && !matches!(
                form,
                CForm::FallibleI32 { .. }
                    | CForm::FallibleWide { .. }
                    | CForm::FallibleOwnedStr { .. }
                    | CForm::FallibleOwnedBytes { .. }
                    | CForm::FallibleStruct { .. }
                    | CForm::FallibleEnum { .. }
                    | CForm::FallibleTypedHandle { .. }
                    | CForm::FallibleVoid { .. }
            )
        {
            return Err(err(
                "c-import.domain",
                format!("fn `{name}`: `ret=result:...` requires a fallible C ABI (line {})", idx + 1),
            ));
        }
        if matches!(structured_error, Some(StructuredReturn::Option))
            && matches!(form, CForm::PureI32 | CForm::PureBool | CForm::PureU32 | CForm::PureI64 | CForm::PureU64 | CForm::PureF32 | CForm::PureF64 | CForm::PureChar | CForm::PureVoid | CForm::PureOwnedStr | CForm::PureOwnedBytes | CForm::PureStruct { .. } | CForm::PureEnum { .. })
        {
            return Err(err(
                "c-import.domain",
                format!("fn `{name}`: `ret=option:...` non-handle returns require a fallible C ABI (line {})", idx + 1),
            ));
        }
        if out.iter().any(|e: &CEntry| e.name == name) {
            return Err(err(
                "c-import.duplicate",
                format!("duplicate fn annotation `{name}`"),
            ));
        }
        out.push(CEntry {
            name,
            form,
            out_params,
            unsigned_enums,
            consume_params,
            storable_params,
            ptr_params,
            async_completion,
            structured_error,
            handles: handles.clone(),
        });
    }
    if out.is_empty() {
        return Err(err(
            "c-import.annotation",
            "no `// auto-ffi-c fn ...` annotations: an imported header exports at least one function",
        ));
    }
    Ok(out)
}

/// Audit the RAW HEADER for shapes OUTSIDE the frozen domain (the audit
/// is about the imported declarations, never system-header internals).
/// These are per-row named rejections (V-10's shape axes): varargs,
/// unions, bitfields, and non-natural record packing. Each is its own
/// code so an old-usage row closes against a NAMED fact, never a silent
/// narrowing.
pub fn audit_shapes(preprocessed: &str) -> Result<(), ImportError> {
    let mut logical = String::new();
    for raw in preprocessed.lines() {
        let line = raw.trim_end_matches('\r').trim();
        if line.is_empty() {
            continue;
        }
        if !logical.is_empty() {
            logical.push(' ');
        }
        logical.push_str(line);
    }
    if logical.contains(", ...") || logical.contains(",...") {
        // a variadic parameter list survived into a declaration
        let evidence = logical
            .lines()
            .find(|l| l.contains("..."))
            .unwrap_or("")
            .trim()
            .chars()
            .take(80)
            .collect::<String>();
        return Err(err(
            "c-import.varargs",
            format!("variadic parameters are outside the frozen C domain: {evidence}"),
        ));
    }
    if logical.contains("union ") {
        let evidence = logical
            .split_whitespace()
            .collect::<Vec<_>>()
            .windows(2)
            .find(|w| w[0] == "union")
            .map(|w| w.join(" "))
            .unwrap_or_default();
        return Err(err(
            "c-import.union",
            format!("union declarations are outside the frozen C domain: {evidence}"),
        ));
    }
    // bitfield: a record member with `:<bits>` — detect `name : n` inside
    // struct bodies (any `identifier : digits` followed by ; or ,)
    for line in preprocessed.lines() {
        let line = line.trim_end_matches('\r').trim();
        let cleaned: String = line.chars().filter(|c| !c.is_whitespace()).collect();
        if cleaned.contains(':') {
            // skip labels/ternaries heuristically: only flag inside
            // struct-adjacent context by checking neighboring `struct`
            if line.contains("struct")
                && cleaned.contains(":")
                && cleaned
                    .split(':')
                    .nth(1)
                    .map(|r| {
                        r.chars()
                            .next()
                            .map(|c| c.is_ascii_digit())
                            .unwrap_or(false)
                    })
                    .unwrap_or(false)
            {
                return Err(err(
                    "c-import.bitfield",
                    "bitfield members are outside the frozen C domain",
                ));
            }
        }
    }
    // packing: any `#pragma pack` switches records off the frozen
    // natural-align layout
    for line in preprocessed.lines() {
        let line = line.trim_end_matches('\r').trim();
        if line.starts_with("#pragma") && line.contains("pack") {
            return Err(err(
                "c-import.packing",
                "#pragma pack changes record layout away from the frozen natural-align packing",
            ));
        }
    }
    Ok(())
}

/// One declared shape extracted from the preprocessed stream.
#[derive(Debug, Clone, PartialEq)]
pub enum CDecl {
    /// `typedef struct { fields } name;` — the FieldKind closure.
    Record {
        name: String,
        fields: Vec<(String, FieldKind)>,
    },
    /// `typedef enum { A [= n], ... } name;` — i32 constants.
    Enum {
        name: String,
        consts: Vec<(String, i32)>,
    },
    /// FFI-2A: `#[repr(C)]` struct definition with full field closure.
    CStruct(CStructDef),
    /// FFI-2A: C `enum` definition with signed/unsigned discriminant width.
    CEnum(CEnumDef),
    /// `typedef int32_t (*name)(int32_t, int32_t);` — the source-domain
    /// callback type `fn(i32, i32) -> i32`.
    Callback { name: String },
    /// FFI-3A: general C callback typedef (`typedef <ret> (*name)(<params...>);`).
    GeneralCallback { name: String, sig: CallbackSig },
    /// `extern <scalar> name(params);` — an annotated function.
    Function {
        name: String,
        ret: CRet,
        params: Vec<CParam>,
    },
    /// `typedef struct <tag> <name>;` — an opaque handle typedef (the
    /// incomplete-type object; the provider owns the lifecycle).
    Opaque { name: String },
    /// `static inline <scalar> name(params) { body }` — the header's own
    /// implementation; the importer re-emits the (macro-expanded) body as
    /// a plain extern definition in the generated provider shim.
    Inline {
        name: String,
        signature: String,
        body: String,
    },
}

/// A function return shape.
#[derive(Debug, Clone, PartialEq)]
pub enum CRet {
    I32,
    Bool,
    U32,
    I64,
    U64,
    F32,
    F64,
    Char,
    Void,
    /// an opaque handle typedef name (the resource Handle out lane).
    Opaque(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum CParam {
    ScalarI32,
    ScalarU32,
    ScalarI64,
    ScalarU64,
    ScalarF32,
    ScalarF64,
    ScalarBool,
    ScalarChar,
    /// `const uint8_t* data, uint64_t len` — the ViewText pair.
    ViewText,
    /// `const ace_byte_t* data, uint64_t len` — borrowed binary byte slice (`FFI-1C`).
    ViewBytes,
    /// `uint8_t* dst, uint64_t cap` — checked writable output byte buffer.
    OutBytes,
    /// `const <record>* p` / `<record>* p` — a record view (role by the
    /// annotation contract: importer emits Const; Mut/Out join with the
    /// ownership annotations at T-13, never by guesswork).
    RecordView {
        record: String,
    },
    /// a callback typedef parameter (or bare value typedef resolved against decls).
    Callback {
        ty: String,
        param_name: String,
    },
    /// a trailing `int32_t* out` — the fallible value-out lane (required
    /// by fallible annotations, rejected for pure ones).
    OutI32,
    /// a trailing `<wide>* out` for `FFI-1B` fallible scalars.
    OutWide(CWideScalar),
    /// a trailing `AceOwnedBuf* out` for `FFI-1C` owned `Str` / `Bytes`.
    OutOwnedBuf,
    /// `<opaque>* h` or non-const `<struct>* p`.
    Handle {
        ty: String,
    },
    /// Non-const `T* param_name` with preserved C param name (FFI-2A Mut/Out/fallible-out).
    MutPtr {
        ty: String,
        param_name: String,
    },
    /// the i64 ctx seed following a callback lane (physical only).
    CtxSeed,
    /// FFI-3A: `void*` / `const void*` parameter (callback userdata or raw ptr).
    VoidPtr {
        param_name: String,
        is_const: bool,
    },
    /// FFI-3B: typed slice `(const T* p, size_t n)` or `(T* p, size_t n)`.
    TypedSlice {
        elem: SliceElem,
        role: ViewRole,
    },
    /// FFI-3B: named-struct typed slice `(const S* p, size_t n)` or `(S* p, size_t n)`.
    NamedSlice {
        record: String,
        role: ViewRole,
    },
    /// FFI-3B: async completion callback pointer parameter (stripped when `async=true`).
    FnPtrParam,
}

/// Parse the PREPROCESSED text for the frozen declaration shapes. The
/// parser is strictly bounded: whole declarations are matched on single
/// logical lines (the preprocessor has already folded macros, comments
/// and line splices); anything that is not one of the admitted shapes is
/// simply not an importable declaration, and annotated-but-unmatched
/// entries are named errors at projection time.
pub fn parse_declarations(preprocessed: &str) -> Vec<CDecl> {
    let mut out = Vec::new();
    let mut records: std::collections::BTreeMap<String, Vec<(String, FieldKind)>> =
        Default::default();
    let mut cstructs: std::collections::BTreeMap<String, CStructDef> = Default::default();
    let mut cenums: std::collections::BTreeMap<String, CEnumDef> = Default::default();
    let mut lines: Vec<String> = Vec::new();
    // collapse the stream into logical lines (tracking brace depth so
    // multi-line structs/enums/inlines stay intact across member ';')
    let mut current = String::new();
    let mut brace_depth: i32 = 0;
    for raw in preprocessed.lines() {
        // cl /EP emits CRLF; strip the carriage before any shape match.
        let line = raw.trim_end_matches('\r').trim();
        if line.is_empty() {
            continue;
        }
        // preprocessor residue (#pragma/#line markers survive /EP) is not
        // declaration content; dropping it keeps directive tails from
        // gluing onto the next declaration. Also skip `//` comment lines
        // when raw headers are parsed directly in unit tests.
        if line.starts_with('#') || line.starts_with("//") {
            continue;
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(line);
        brace_depth +=
            line.matches('{').count() as i32 - line.matches('}').count() as i32;
        if brace_depth <= 0
            && (line.ends_with(';')
                || line == "}"
                || (line.ends_with('}') && current.contains("static inline")))
        {
            lines.push(std::mem::take(&mut current));
            brace_depth = 0;
        }
    }
    // First pass: static-inline definitions (bodies carry braces; they
    // never terminate on ';' — collect them so the collapse cannot glue
    // them onto later declarations).
    {
        let mut i = 0;
        while i < lines.len() {
            let line = lines[i].trim();
            if line.starts_with("static inline ") && line.contains('(') && line.contains('{') {
                let mut depth = line.matches('{').count() as i32 - line.matches('}').count() as i32;
                let mut whole = line.to_string();
                let mut j = i;
                while depth > 0 && j + 1 < lines.len() {
                    j += 1;
                    whole.push(' ');
                    whole.push_str(lines[j].trim());
                    depth +=
                        lines[j].matches('{').count() as i32 - lines[j].matches('}').count() as i32;
                }
                if let Some(decl) = parse_inline(&whole) {
                    out.push(decl);
                }
                // remove the consumed lines from the second pass
                for k in i..=j {
                    lines[k] = String::new();
                }
                i = j + 1;
                continue;
            }
            i += 1;
        }
    }
    for line in &lines {
        if line.trim().is_empty() {
            continue;
        }
        let line = line.trim();
        // record: typedef struct [tag] { f T; ... } name;
        if let Some(rest) = line.strip_prefix("typedef struct ") {
            if let Some((body, name)) = split_brace_init(rest) {
                if name != "AceOwnedBuf" {
                    if let Some(cfields) = parse_cstruct_fields(&body, &cstructs, &cenums) {
                        let cdef = CStructDef {
                            name: name.clone(),
                            fields: cfields,
                        };
                        cstructs.insert(name.clone(), cdef.clone());
                        out.push(CDecl::CStruct(cdef));
                    }
                    if let Some(fields) = parse_record_fields(&body) {
                        records.insert(name.clone(), fields.clone());
                        out.push(CDecl::Record { name, fields });
                    }
                    continue;
                }
            }
        }
        // tagged struct: struct Name { f T; ... };
        if let Some(rest) = line.strip_prefix("struct ") {
            if rest.contains('{') {
                if let Some((name, body)) = split_named_brace(rest) {
                    if let Some(cfields) = parse_cstruct_fields(&body, &cstructs, &cenums) {
                        let cdef = CStructDef {
                            name: name.clone(),
                            fields: cfields,
                        };
                        cstructs.insert(name.clone(), cdef.clone());
                        out.push(CDecl::CStruct(cdef));
                        continue;
                    }
                }
            }
        }
        // opaque handle: `typedef struct <tag>[*] [*]<name>;` (no body)
        if let Some(rest) = line.strip_prefix("typedef struct ") {
            if !rest.contains('{') {
                let rest = rest.trim().trim_end_matches(';').trim();
                if let Some((tag, name)) = rest.rsplit_once(' ') {
                    let tag_clean = tag.trim().trim_end_matches('*').trim();
                    let name_clean = name.trim().trim_start_matches('*').trim();
                    if name_clean != "AceOwnedBuf"
                        && is_c_ident(tag_clean)
                        && is_c_ident(name_clean)
                    {
                        out.push(CDecl::Opaque {
                            name: name_clean.to_string(),
                        });
                        continue;
                    }
                }
            }
        }
        // enum: typedef enum [tag] { A [= n], ... } name;
        if let Some(rest) = line.strip_prefix("typedef enum ") {
            if let Some((body, name)) = split_brace_init(rest) {
                if let Some(edef) = parse_cenum_def(&name, &body) {
                    cenums.insert(name.clone(), edef.clone());
                    out.push(CDecl::CEnum(edef));
                }
                if let Some(consts) = parse_enum_consts(&body) {
                    out.push(CDecl::Enum { name, consts });
                    continue;
                }
            }
        }
        // tagged enum: enum Name { A [= n], ... };
        if let Some(rest) = line.strip_prefix("enum ") {
            if rest.contains('{') {
                if let Some((name, body)) = split_named_brace(rest) {
                    if let Some(edef) = parse_cenum_def(&name, &body) {
                        cenums.insert(name.clone(), edef.clone());
                        out.push(CDecl::CEnum(edef));
                    }
                    if let Some(consts) = parse_enum_consts(&body) {
                        out.push(CDecl::Enum { name, consts });
                    }
                    continue;
                }
            }
        }
        // callback: typedef int32_t (*name)(int32_t a, int32_t b);
        if let Some(rest) = line.strip_prefix("typedef ") {
            if let Some(decl) = parse_callback(rest) {
                out.push(decl);
                continue;
            }
        }
        // function: [extern] <ret> name(params);
        if let Some(decl) = parse_function(line) {
            out.push(decl);
        }
    }
    out
}

/// `struct { body } name;` tail after `typedef struct [tag] `.
fn split_brace_init(rest: &str) -> Option<(String, String)> {
    let open = rest.find('{')?;
    let close = rest.rfind('}')?;
    if close < open {
        return None;
    }
    let tag_body = &rest[..open];
    let body = rest[open + 1..close].to_string();
    let name = rest[close + 1..]
        .trim()
        .trim_end_matches(';')
        .trim()
        .to_string();
    // optional tag before the brace
    let _tag = tag_body.trim();
    if name.is_empty() || !is_c_ident(&name) {
        return None;
    }
    Some((body, name))
}

fn is_c_ident(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .next()
            .map(|c| c.is_ascii_alphabetic() || c == '_')
            .unwrap_or(false)
        && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn split_named_brace(rest: &str) -> Option<(String, String)> {
    let open = rest.find('{')?;
    let close = rest.rfind('}')?;
    if close < open {
        return None;
    }
    let name = rest[..open].trim().to_string();
    let tail = rest[close + 1..].trim();
    if tail != ";" {
        return None;
    }
    if name.is_empty() || !is_c_ident(&name) {
        return None;
    }
    Some((name, rest[open + 1..close].to_string()))
}

fn parse_c_field_base_ty(
    raw_ty: &str,
    cstructs: &std::collections::BTreeMap<String, CStructDef>,
    cenums: &std::collections::BTreeMap<String, CEnumDef>,
) -> Option<CFieldType> {
    let ty = raw_ty.trim();
    if ty == "const char*" || ty == "const char *" {
        return Some(CFieldType::CStr);
    }
    if ty.ends_with('*') {
        return Some(CFieldType::RawPtr);
    }
    match ty {
        "int8_t" | "signed char" => Some(CFieldType::I8),
        "uint8_t" | "unsigned char" => Some(CFieldType::U8),
        "int16_t" | "short" | "signed short" => Some(CFieldType::I16),
        "uint16_t" | "unsigned short" => Some(CFieldType::U16),
        "int" | "int32_t" | "signed int" => Some(CFieldType::I32),
        "unsigned int" | "uint32_t" => Some(CFieldType::U32),
        "int64_t" | "long long" => Some(CFieldType::I64),
        "uint64_t" | "unsigned long long" => Some(CFieldType::U64),
        "float" => Some(CFieldType::F32),
        "double" => Some(CFieldType::F64),
        "bool" | "_Bool" => Some(CFieldType::Bool),
        "char32_t" | "char" => Some(CFieldType::Char),
        other => {
            let clean = other
                .strip_prefix("struct ")
                .or_else(|| other.strip_prefix("enum "))
                .unwrap_or(other)
                .trim();
            if let Some(s) = cstructs.get(clean) {
                Some(CFieldType::Struct(s.clone()))
            } else if let Some(e) = cenums.get(clean) {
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

fn parse_cstruct_fields(
    body: &str,
    cstructs: &std::collections::BTreeMap<String, CStructDef>,
    cenums: &std::collections::BTreeMap<String, CEnumDef>,
) -> Option<Vec<(String, CFieldType)>> {
    let mut fields = Vec::new();
    for member in body.split(';') {
        let member = member.trim();
        if member.is_empty() {
            continue;
        }
        let (raw_ty, mut name_part) = member.rsplit_once(' ')?;
        let mut ty_part = raw_ty.trim().to_string();
        name_part = name_part.trim();
        while let Some(rest) = name_part.strip_prefix('*') {
            ty_part.push('*');
            name_part = rest.trim();
        }
        if let Some((arr_name, rest_len)) = name_part.split_once('[') {
            let len_str = rest_len.strip_suffix(']')?.trim();
            let len: u32 = len_str.parse().ok()?;
            let arr_name = arr_name.trim();
            if !is_c_ident(arr_name) || len == 0 || len > 1024 {
                return None;
            }
            let elem = parse_c_field_base_ty(&ty_part, cstructs, cenums)?;
            fields.push((
                arr_name.to_string(),
                CFieldType::Array {
                    elem: Box::new(elem),
                    len,
                },
            ));
        } else {
            if !is_c_ident(name_part) {
                return None;
            }
            let fty = parse_c_field_base_ty(&ty_part, cstructs, cenums)?;
            fields.push((name_part.to_string(), fty));
        }
    }
    if fields.is_empty() {
        None
    } else {
        Some(fields)
    }
}

fn parse_c_enum_int(raw: &str) -> Option<(i64, bool)> {
    let mut s = raw.trim();
    let mut unsigned_suffix = false;
    while s.ends_with(['u', 'U', 'l', 'L']) {
        if s.ends_with(['u', 'U']) {
            unsigned_suffix = true;
        }
        s = &s[..s.len() - 1];
    }
    let val = if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        i64::from_str_radix(hex, 16).ok()?
    } else {
        s.parse::<i64>().ok()?
    };
    Some((val, unsigned_suffix || val > i32::MAX as i64))
}

fn parse_cenum_def(name: &str, body: &str) -> Option<CEnumDef> {
    let mut variants = Vec::new();
    let mut next: i64 = 0;
    let mut unsigned = false;
    for arm in body.split(',') {
        let arm = arm.trim();
        if arm.is_empty() {
            continue;
        }
        let (vname, val) = match arm.split_once('=') {
            Some((n, v)) => {
                let (parsed, is_u) = parse_c_enum_int(v)?;
                if is_u {
                    unsigned = true;
                }
                (n.trim().to_string(), parsed)
            }
            None => (arm.to_string(), next),
        };
        if !is_c_ident(&vname) {
            return None;
        }
        variants.push((vname, val));
        next = val.wrapping_add(1);
    }
    if variants.is_empty() {
        None
    } else {
        Some(CEnumDef {
            name: name.to_string(),
            unsigned,
            variants,
        })
    }
}

fn parse_record_fields(body: &str) -> Option<Vec<(String, FieldKind)>> {
    let mut fields = Vec::new();
    for member in body.split(';') {
        let member = member.trim();
        if member.is_empty() {
            continue;
        }
        let (ty, name) = member.rsplit_once(' ')?;
        let kind = match ty.trim() {
            "int" | "int32_t" | "signed int" => FieldKind::I32,
            "unsigned int" | "uint32_t" => FieldKind::U32,
            "int64_t" | "long long" => FieldKind::I64,
            "uint64_t" | "unsigned long long" => FieldKind::U64,
            "double" => FieldKind::F64,
            "bool" => FieldKind::Bool,
            "char" => FieldKind::Char,
            _ => return None,
        };
        if !is_c_ident(name.trim()) {
            return None;
        }
        fields.push((name.trim().to_string(), kind));
    }
    if fields.is_empty() {
        None
    } else {
        Some(fields)
    }
}

fn parse_enum_consts(body: &str) -> Option<Vec<(String, i32)>> {
    let mut consts = Vec::new();
    let mut next: i32 = 0;
    for arm in body.split(',') {
        let arm = arm.trim();
        if arm.is_empty() {
            continue;
        }
        let (name, value) = match arm.split_once('=') {
            Some((n, v)) => {
                let v: i32 = v.trim().parse().ok()?;
                (n.trim().to_string(), v)
            }
            None => (arm.to_string(), next),
        };
        if !is_c_ident(&name) {
            return None;
        }
        consts.push((name, value));
        next = value.wrapping_add(1);
    }
    if consts.is_empty() {
        None
    } else {
        Some(consts)
    }
}

/// after `typedef `: `long long (*name)(long long, long long);` (legacy) or
/// general FFI-3A `typedef <ret> (*name)(<params...>);`.
fn parse_callback(rest: &str) -> Option<CDecl> {
    let rest = rest.trim().trim_end_matches(';').trim();
    // `ret (*name)(params...)` — FIRST paren pair wraps `*name`; SECOND carries params.
    let open = rest.find('(')?;
    let close = rest.find(')')?;
    if close <= open {
        return None;
    }
    let ret_raw = rest[..open].trim();
    let inner = &rest[open + 1..close]; // "*name"
    let name = inner.strip_prefix('*')?.trim();
    if !is_c_ident(name) {
        return None;
    }
    let tail = rest[close + 1..].trim();
    let params_str = tail.strip_prefix('(')?.strip_suffix(')')?.trim();
    // Legacy F0 contract: `long long (*name)(long long, long long)`
    if ret_raw == "long long" {
        let normalized: Vec<String> = params_str
            .split(',')
            .map(|p| p.trim().split_whitespace().next().unwrap_or("").to_string())
            .collect();
        if normalized == ["long", "long"] {
            return Some(CDecl::Callback {
                name: name.to_string(),
            });
        }
    }
    let ret = parse_cb_c_val(ret_raw, true)?;
    let sig = parse_general_cb_parts(params_str, ret)?;
    Some(CDecl::GeneralCallback {
        name: name.to_string(),
        sig,
    })
}

pub(crate) fn parse_general_cb_parts(params_str: &str, ret: CallbackVal) -> Option<CallbackSig> {
    let mut raw_params: Vec<(CallbackVal, bool, Option<String>)> = Vec::new();
    if !params_str.is_empty() && params_str != "void" {
        let parts: Vec<&str> = params_str.split(',').map(|s| s.trim()).collect();
        let mut i = 0;
        while i < parts.len() {
            let p = parts[i];
            if i + 1 < parts.len() && is_cb_len_param(parts[i + 1]) {
                if is_cb_const_char_ptr(p) {
                    raw_params.push((CallbackVal::ViewText, false, None));
                    i += 2;
                    continue;
                }
                if is_cb_const_u8_ptr(p) {
                    raw_params.push((CallbackVal::ViewBytes, false, None));
                    i += 2;
                    continue;
                }
            }
            let (ty_part, param_name) = split_cb_c_param(p)?;
            let is_non_const_void_ptr = is_non_const_void_ptr_type(&ty_part);
            let val = parse_cb_c_val(&ty_part, false)?;
            raw_params.push((val, is_non_const_void_ptr, param_name));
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
    let non_const_void_ptrs: Vec<usize> = raw_params
        .iter()
        .enumerate()
        .filter_map(|(i, (v, non_const, _))| {
            if matches!(v, CallbackVal::RawPtr) && *non_const {
                Some(i)
            } else {
                None
            }
        })
        .collect();
    let ud_idx = named_ud.or_else(|| {
        if non_const_void_ptrs.len() == 1 {
            Some(non_const_void_ptrs[0])
        } else {
            None
        }
    });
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

fn is_cb_len_param(p: &str) -> bool {
    let toks: Vec<&str> = p.split_whitespace().collect();
    matches!(
        toks.first().copied(),
        Some("size_t" | "uint64_t" | "uintptr_t")
    )
}

fn is_cb_const_char_ptr(p: &str) -> bool {
    let norm = p.replace('*', " * ");
    let toks: Vec<&str> = norm.split_whitespace().collect();
    matches!(toks.as_slice(), ["const", "char", "*", ..])
}

fn is_cb_const_u8_ptr(p: &str) -> bool {
    let norm = p.replace('*', " * ");
    let toks: Vec<&str> = norm.split_whitespace().collect();
    matches!(
        toks.as_slice(),
        ["const", "uint8_t" | "ace_byte_t" | "unsigned", ..]
            if toks.contains(&"*")
    )
}

fn is_non_const_void_ptr_type(ty: &str) -> bool {
    let norm = ty.replace('*', " * ");
    let toks: Vec<&str> = norm.split_whitespace().collect();
    toks == ["void", "*"]
}

fn split_cb_c_param(p: &str) -> Option<(String, Option<String>)> {
    let norm = p.replace('*', " * ");
    let toks: Vec<&str> = norm.split_whitespace().collect();
    if toks.is_empty() {
        return None;
    }
    let last = *toks.last()?;
    let is_type_kw = matches!(
        last,
        "*" | "void"
            | "int"
            | "int32_t"
            | "uint32_t"
            | "int64_t"
            | "uint64_t"
            | "size_t"
            | "long"
            | "float"
            | "double"
            | "bool"
            | "_Bool"
            | "char"
            | "char32_t"
            | "const"
            | "unsigned"
            | "signed"
    );
    if toks.len() >= 2 && is_c_ident(last) && !is_type_kw {
        Some((toks[..toks.len() - 1].join(" "), Some(last.to_string())))
    } else {
        Some((toks.join(" "), None))
    }
}

pub(crate) fn parse_cb_c_val(ty: &str, allow_void: bool) -> Option<CallbackVal> {
    let norm = ty.replace('*', " * ");
    let toks: Vec<&str> = norm.split_whitespace().collect();
    match toks.as_slice() {
        ["void"] if allow_void => Some(CallbackVal::Void),
        ["int"] | ["int32_t"] | ["signed", "int"] => Some(CallbackVal::I32),
        ["uint32_t"] | ["unsigned", "int"] | ["unsigned"] => Some(CallbackVal::U32),
        ["int64_t"] | ["long", "long"] | ["signed", "long", "long"] => Some(CallbackVal::I64),
        ["uint64_t"] | ["size_t"] | ["unsigned", "long", "long"] => Some(CallbackVal::U64),
        ["float"] => Some(CallbackVal::F32),
        ["double"] => Some(CallbackVal::F64),
        ["bool"] | ["_Bool"] => Some(CallbackVal::Bool),
        ["char32_t"] => Some(CallbackVal::Char),
        ["void", "*"] | ["const", "void", "*"] | ["void", "const", "*"] => {
            Some(CallbackVal::RawPtr)
        }
        _ => None,
    }
}

fn parse_function(line: &str) -> Option<CDecl> {
    let line = line.trim().trim_end_matches(';').trim();
    let line = line.strip_prefix("extern ").unwrap_or(line);
    let open = line.find('(')?;
    let close = line.rfind(')')?;
    if close <= open {
        return None;
    }
    let head = line[..open].trim();
    let (ret_raw, mut name_raw) = head.rsplit_once(' ')?;
    let mut stars = String::new();
    while let Some(stripped) = name_raw.strip_prefix('*') {
        stars.push('*');
        name_raw = stripped.trim_start();
    }
    let name = name_raw;
    let ret_owned = format!("{ret_raw}{stars}");
    let ret = ret_owned
        .strip_prefix("struct ")
        .or_else(|| ret_owned.strip_prefix("enum "))
        .unwrap_or(&ret_owned)
        .trim();
    if !is_c_ident(name) {
        return None;
    }
    let ret = if ret == "int32_t" || ret == "int" {
        CRet::I32
    } else if ret == "bool" || ret == "_Bool" {
        CRet::Bool
    } else if ret == "uint32_t" {
        CRet::U32
    } else if ret == "int64_t" {
        CRet::I64
    } else if ret == "uint64_t" {
        CRet::U64
    } else if ret == "float" {
        CRet::F32
    } else if ret == "double" {
        CRet::F64
    } else if ret == "char32_t" {
        CRet::Char
    } else if ret == "void" {
        CRet::Void
    } else {
        // an opaque handle typedef return, tolerating the pointer star
        let ret = ret.trim_end_matches('*');
        if is_c_ident(ret) {
            CRet::Opaque(ret.to_string())
        } else {
            return None;
        }
    };
    let params_text = line[open + 1..close].trim();
    let mut params = Vec::new();
    if !params_text.is_empty() && params_text != "void" {
        // normalize to the cl /EP spellings: `<type tokens...> [star] <name>`
        let mut split_params: Vec<String> = Vec::new();
        let mut pdepth = 0usize;
        let mut pstart = 0usize;
        for (idx, ch) in params_text.char_indices() {
            match ch {
                '(' => pdepth += 1,
                ')' => pdepth = pdepth.saturating_sub(1),
                ',' if pdepth == 0 => {
                    split_params.push(params_text[pstart..idx].to_string());
                    pstart = idx + 1;
                }
                _ => {}
            }
        }
        split_params.push(params_text[pstart..].to_string());
        let raw: Vec<Vec<String>> = split_params
            .into_iter()
            .map(|p| {
                let mut toks: Vec<String> = p.split_whitespace().map(|t| t.to_string()).collect();
                if toks.len() >= 2 {
                    let last = toks.pop().unwrap();
                    if let Some(clean_name) = last.strip_prefix('*') {
                        if !clean_name.is_empty() {
                            if let Some(prev) = toks.last_mut() {
                                prev.push('*');
                            }
                            toks.push(clean_name.to_string());
                        } else {
                            toks.push(last);
                        }
                    } else {
                        toks.push(last);
                    }
                    if toks.len() >= 3 && toks[toks.len() - 2] == "*" {
                        let last_name = toks.pop().unwrap();
                        toks.pop();
                        if let Some(prev) = toks.last_mut() {
                            prev.push('*');
                        }
                        toks.push(last_name);
                    }
                }
                toks
            })
            .collect();
        let mut i = 0;
        while i < raw.len() {
            let tokens = &raw[i];
            let Some(first) = tokens.first() else {
                return None;
            };
            if first == "..." {
                return None; // variadic: named domain rejection upstream
            }
            // `const uint8_t* data, uint64_t len` -> the ViewText pair
            if first == "const"
                && tokens.len() == 3
                && (tokens[1] == "uint8_t*" || tokens[1] == "unsigned")
            {
                if let Some(len) = raw.get(i + 1) {
                    if len.first().map(|t| t == "uint64_t").unwrap_or(false) && len.len() == 2 {
                        params.push(CParam::ViewText);
                        i += 2;
                        continue;
                    }
                } else {
                    params.push(CParam::VoidPtr {
                        param_name: tokens[2].clone(),
                        is_const: true,
                    });
                    i += 1;
                    continue;
                }
                return None;
            }
            // `const ace_byte_t* data, uint64_t len` -> the ViewBytes pair (`FFI-1C`)
            if first == "const"
                && tokens.len() == 3
                && (tokens[1] == "ace_byte_t*"
                    || (tokens[1] == "ace_byte_t" && tokens[2].starts_with('*')))
            {
                let len = raw.get(i + 1)?;
                if len.first().map(|t| t == "uint64_t").unwrap_or(false) && len.len() == 2 {
                    params.push(CParam::ViewBytes);
                    i += 2;
                    continue;
                }
                return None;
            }
            // `uint8_t* dst, uint64_t cap` / `unsigned char* dst, uint64_t cap` -> the OutBytes pair
            if (tokens.len() == 2 && tokens[0] == "uint8_t*")
                || (tokens.len() == 3 && tokens[0] == "unsigned" && tokens[1] == "char*")
            {
                if let Some(cap) = raw.get(i + 1) {
                    if cap.first().map(|t| t == "uint64_t").unwrap_or(false) && cap.len() == 2 {
                        params.push(CParam::OutBytes);
                        i += 2;
                        continue;
                    }
                }
                return None;
            }
            // Adjacent `(const T* | T*, uint64_t | size_t)` -> TypedSlice (`FFI-3B`)
            if let Some(len) = raw.get(i + 1) {
                let len_is_count = len.len() == 2
                    && matches!(len[0].as_str(), "uint64_t" | "size_t");
                if len_is_count {
                    let scalar_slice = |s: &str| -> Option<SliceElem> {
                        match s {
                            "int8_t" => Some(SliceElem::I8),
                            "int16_t" => Some(SliceElem::I16),
                            "uint16_t" => Some(SliceElem::U16),
                            "int32_t" | "int" => Some(SliceElem::I32),
                            "uint32_t" => Some(SliceElem::U32),
                            "int64_t" => Some(SliceElem::I64),
                            "uint64_t" => Some(SliceElem::U64),
                            "float" => Some(SliceElem::F32),
                            "double" => Some(SliceElem::F64),
                            "bool" | "_Bool" => Some(SliceElem::Bool),
                            "char32_t" => Some(SliceElem::Char),
                            _ => None,
                        }
                    };
                    if first == "const" && tokens.len() == 3 && tokens[1].ends_with('*') {
                        let base = tokens[1].trim_end_matches('*');
                        if let Some(elem) = scalar_slice(base) {
                            params.push(CParam::TypedSlice {
                                elem,
                                role: ViewRole::Const,
                            });
                            i += 2;
                            continue;
                        }
                        if is_c_ident(base) && base != "void" && base != "uint8_t" && base != "ace_byte_t" {
                            params.push(CParam::NamedSlice {
                                record: base.to_string(),
                                role: ViewRole::Const,
                            });
                            i += 2;
                            continue;
                        }
                    } else if tokens.len() == 2 && tokens[0].ends_with('*') {
                        let base = tokens[0].trim_end_matches('*');
                        if let Some(elem) = scalar_slice(base) {
                            params.push(CParam::TypedSlice {
                                elem,
                                role: ViewRole::Mut,
                            });
                            i += 2;
                            continue;
                        }
                        if base == "uint8_t" {
                            params.push(CParam::TypedSlice {
                                elem: SliceElem::U8,
                                role: ViewRole::Mut,
                            });
                            i += 2;
                            continue;
                        }
                        if is_c_ident(base) && base != "void" {
                            params.push(CParam::NamedSlice {
                                record: base.to_string(),
                                role: ViewRole::Mut,
                            });
                            i += 2;
                            continue;
                        }
                    } else if first == "const"
                        && tokens.len() == 4
                        && tokens[1] == "struct"
                        && tokens[2].ends_with('*')
                    {
                        let base = tokens[2].trim_end_matches('*');
                        if is_c_ident(base) {
                            params.push(CParam::NamedSlice {
                                record: base.to_string(),
                                role: ViewRole::Const,
                            });
                            i += 2;
                            continue;
                        }
                    } else if tokens.len() == 3 && tokens[0] == "struct" && tokens[1].ends_with('*') {
                        let base = tokens[1].trim_end_matches('*');
                        if is_c_ident(base) {
                            params.push(CParam::NamedSlice {
                                record: base.to_string(),
                                role: ViewRole::Mut,
                            });
                            i += 2;
                            continue;
                        }
                    }
                }
            }
            // Inline C function pointer `... (*name)(...)` (e.g. async `done` callback)
            if tokens.iter().any(|t| t.contains("(*")) {
                params.push(CParam::FnPtrParam);
                i += 1;
                continue;
            }
            // `const void* p` or `void* p` (FFI-3A userdata or raw pointer)
            if first == "const" && tokens.len() == 3 && tokens[1] == "void*" {
                params.push(CParam::VoidPtr {
                    param_name: tokens[2].clone(),
                    is_const: true,
                });
                i += 1;
                continue;
            }
            if tokens.len() == 2 && tokens[0] == "void*" {
                params.push(CParam::VoidPtr {
                    param_name: tokens[1].clone(),
                    is_const: false,
                });
                i += 1;
                continue;
            }
            // `const <record>* p` or `const struct <record>* p`
            if first == "const" && tokens.len() == 3 && tokens[1].ends_with('*') {
                let record = tokens[1].trim_end_matches('*').to_string();
                if is_c_ident(&record) {
                    params.push(CParam::RecordView { record });
                    i += 1;
                    continue;
                }
                return None;
            }
            if first == "const" && tokens.len() == 4 && tokens[1] == "struct" && tokens[2].ends_with('*') {
                let record = tokens[2].trim_end_matches('*').to_string();
                if is_c_ident(&record) {
                    params.push(CParam::RecordView { record });
                    i += 1;
                    continue;
                }
                return None;
            }
            // `struct <record> p` or `enum <enum> v`
            if tokens.len() == 3 && (tokens[0] == "struct" || tokens[0] == "enum") && !tokens[1].ends_with('*') && is_c_ident(&tokens[1]) {
                params.push(CParam::Callback {
                    ty: tokens[1].clone(),
                    param_name: tokens[2].clone(),
                });
                i += 1;
                continue;
            }
            // `<ty>* out` -> the fallible out lane
            if tokens.len() == 2 && (tokens[0] == "int32_t*" || tokens[0] == "int*") {
                params.push(CParam::OutI32);
                i += 1;
                continue;
            }
            if tokens.len() == 2 {
                let wide_out = match tokens[0].as_str() {
                    "uint32_t*" => Some(CWideScalar::U32),
                    "int64_t*" => Some(CWideScalar::I64),
                    "uint64_t*" => Some(CWideScalar::U64),
                    "float*" => Some(CWideScalar::F32),
                    "double*" => Some(CWideScalar::F64),
                    "char32_t*" => Some(CWideScalar::Char),
                    "bool*" | "_Bool*" => Some(CWideScalar::Bool),
                    _ => None,
                };
                if let Some(w) = wide_out {
                    params.push(CParam::OutWide(w));
                    i += 1;
                    continue;
                }
                if tokens[0] == "AceOwnedBuf*"
                    || (tokens[0] == "AceOwnedBuf" && tokens[1].starts_with('*'))
                {
                    params.push(CParam::OutOwnedBuf);
                    i += 1;
                    continue;
                }
            }
            // a bare typedef'd parameter: callback OR opaque handle —
            // the projection resolves it against the parsed decl sets;
            // scalar keywords fall through to the scalar arm below.
            if tokens.len() == 2
                && is_c_ident(&tokens[0])
                && !matches!(
                    tokens[0].as_str(),
                    "int32_t"
                        | "int"
                        | "bool"
                        | "_Bool"
                        | "uint64_t"
                        | "size_t"
                        | "uint8_t"
                        | "int64_t"
                        | "uint32_t"
                        | "float"
                        | "double"
                        | "char32_t"
                        | "void"
                )
            {
                params.push(CParam::Callback {
                    ty: tokens[0].clone(),
                    param_name: tokens[1].clone(),
                });
                i += 1;
                continue;
            }
            // `long long ctx` — the ctx seed that follows a callback
            // lane: a PHYSICAL frame argument, never a logical lane.
            if tokens.len() == 3 && tokens[0] == "long" && tokens[1] == "long" {
                params.push(CParam::CtxSeed);
                i += 1;
                continue;
            }
            // `<opaque>* h` or non-const `<struct>* p`
            if tokens.len() == 2 && tokens[0].ends_with('*') {
                let ty = tokens[0].trim_end_matches('*').to_string();
                if is_c_ident(&ty) {
                    params.push(CParam::MutPtr {
                        ty,
                        param_name: tokens[1].clone(),
                    });
                    i += 1;
                    continue;
                }
                return None;
            }
            // `struct <tag>* h` — a handle-shaped or struct pointer parameter
            if tokens.len() == 3 && tokens[0] == "struct" && tokens[1].ends_with('*') {
                params.push(CParam::MutPtr {
                    ty: tokens[1].trim_end_matches('*').to_string(),
                    param_name: tokens[2].clone(),
                });
                i += 1;
                continue;
            }
            if tokens.len() == 2 {
                match tokens[0].as_str() {
                    "int32_t" | "int" => params.push(CParam::ScalarI32),
                    "uint32_t" => params.push(CParam::ScalarU32),
                    "int64_t" => params.push(CParam::ScalarI64),
                    "uint64_t" | "size_t" => params.push(CParam::ScalarU64),
                    "float" => params.push(CParam::ScalarF32),
                    "double" => params.push(CParam::ScalarF64),
                    "bool" | "_Bool" => params.push(CParam::ScalarBool),
                    "char32_t" => params.push(CParam::ScalarChar),
                    _ => return None,
                }
                i += 1;
                continue;
            }
            return None;
        }
    }
    Some(CDecl::Function {
        name: name.to_string(),
        ret,
        params,
    })
}

/// `static inline int32_t name(params) { body }` — split the signature
/// from the body at the FIRST brace.
fn parse_inline(whole: &str) -> Option<CDecl> {
    let open = whole.find('{')?;
    let close = whole.rfind('}')?;
    if close <= open {
        return None;
    }
    let signature = whole[..open].trim().to_string();
    let body = whole[open + 1..close].trim().to_string();
    // the name is the identifier right before the parameter '('
    let paren = signature.find('(')?;
    let head = signature[..paren].trim_end();
    let name = head.split_whitespace().last()?.to_string();
    if !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return None;
    }
    Some(CDecl::Inline {
        name,
        signature,
        body,
    })
}

/// Generate the provider shim for annotated static-inline entries: each
/// body re-emitted as a plain extern definition (the binding symbol =
/// the header's own name; macro expansion already happened).
pub fn generate_inline_shim(decls: &[CDecl], entries: &[CEntry]) -> Option<String> {
    let mut out = String::new();
    for entry in entries {
        let Some(CDecl::Inline {
            name,
            signature,
            body,
        }) = decls
            .iter()
            .find(|d| matches!(d, CDecl::Inline { name, .. } if *name == entry.name))
        else {
            continue;
        };
        // strip the `static inline ` prefix for the extern definition
        let plain = signature
            .strip_prefix("static inline ")
            .unwrap_or(signature);
        out.push_str(&format!(
            "{plain} {{ {body} }}
"
        ));
        let _ = name;
    }
    if out.is_empty() {
        None
    } else {
        Some(format!(
            "// Generated by auto-bindgen c_import ({C_IMPORT_FORMAT}) — static-inline shim.\n// DO NOT EDIT.\n#include <stdint.h>\n{out}"
        ))
    }
}

/// Extract the enum constants (standalone bindings for consumers).
pub fn extract_constants(decls: &[CDecl]) -> Vec<(String, i32)> {
    let mut out = Vec::new();
    for d in decls {
        if let CDecl::Enum { consts, .. } = d {
            out.extend(consts.iter().cloned());
        }
    }
    out
}

/// Project the parsed declarations + annotations onto the shared
/// `ace.foreign.manual/2` manifest (the same admission every lane uses).
pub fn to_manual_manifest(
    header_name: &str,
    entries: &[CEntry],
    decls: &[CDecl],
    review_id: &str,
    header_digest: &str,
) -> Result<ManualManifest, ImportError> {
    let records: std::collections::BTreeMap<String, Vec<(String, FieldKind)>> = decls
        .iter()
        .filter_map(|d| match d {
            CDecl::Record { name, fields } => Some((name.clone(), fields.clone())),
            _ => None,
        })
        .collect();
    let base_cstructs: std::collections::BTreeMap<String, CStructDef> = decls
        .iter()
        .filter_map(|d| match d {
            CDecl::CStruct(def) => Some((def.name.clone(), def.clone())),
            _ => None,
        })
        .collect();
    let base_cenums: std::collections::BTreeMap<String, CEnumDef> = decls
        .iter()
        .filter_map(|d| match d {
            CDecl::CEnum(def) => Some((def.name.clone(), def.clone())),
            _ => None,
        })
        .collect();
    let callbacks: std::collections::BTreeSet<String> = decls
        .iter()
        .filter_map(|d| match d {
            CDecl::Callback { name } => Some(name.clone()),
            _ => None,
        })
        .collect();
    let general_callbacks: std::collections::BTreeMap<String, CallbackSig> = decls
        .iter()
        .filter_map(|d| match d {
            CDecl::GeneralCallback { name, sig } => Some((name.clone(), sig.clone())),
            _ => None,
        })
        .collect();
    let mut any_storable_callback = false;
    let mut any_raw_ptr = false;
    let mut any_async = false;
    let opaque_set: std::collections::BTreeSet<String> = decls
        .iter()
        .filter_map(|d| match d {
            CDecl::Opaque { name } => Some(name.clone()),
            _ => None,
        })
        .collect();
    let mut handle_defs: std::collections::BTreeMap<String, OpaqueHandleDef> =
        std::collections::BTreeMap::new();
    for entry in entries {
        for h in &entry.handles {
            if handle_defs.contains_key(&h.name) {
                continue;
            }
            if !opaque_set.contains(&h.name) {
                return Err(err(
                    "c-import.domain",
                    format!(
                        "annotated handle `{}` has no matching opaque typedef in header",
                        h.name
                    ),
                ));
            }
            let drop_returns_i32 = if let Some(drop_sym) = &h.drop_symbol {
                let drop_fn = decls.iter().find(|d| {
                    matches!(d, CDecl::Function { name, .. } if name == drop_sym)
                });
                let Some(CDecl::Function { ret, params, .. }) = drop_fn else {
                    return Err(err(
                        "c-import.missing-decl",
                        format!(
                            "handle `{}` drop symbol `{drop_sym}` has no matching function declaration in header",
                            h.name
                        ),
                    ));
                };
                let takes_handle = params.iter().any(|p| match p {
                    CParam::MutPtr { ty, .. }
                    | CParam::Handle { ty }
                    | CParam::Callback { ty, .. } => ty == &h.name,
                    CParam::RecordView { record } => record == &h.name,
                    _ => false,
                });
                if !takes_handle {
                    return Err(err(
                        "c-import.domain",
                        format!(
                            "handle `{}` drop symbol `{drop_sym}` must take a `{}` parameter",
                            h.name, h.name
                        ),
                    ));
                }
                match ret {
                    CRet::Void => {
                        if h.drop_returns_i32 {
                            return Err(err(
                                "c-import.domain",
                                format!(
                                    "handle `{}` drop `{drop_sym}:i32` declared in annotation, but C signature returns `void`",
                                    h.name
                                ),
                            ));
                        }
                        false
                    }
                    CRet::I32 => true,
                    _ => {
                        return Err(err(
                            "c-import.domain",
                            format!(
                                "handle `{}` drop symbol `{drop_sym}` must return `void` or `int32_t`",
                                h.name
                            ),
                        ));
                    }
                }
            } else {
                false
            };
            let def = OpaqueHandleDef {
                name: h.name.clone(),
                provider: header_name.to_string(),
                drop_symbol: h.drop_symbol.clone(),
                drop_returns_i32,
            };
            def.validate()
                .map_err(|e| err("c-import.domain", e))?;
            handle_defs.insert(h.name.clone(), def);
        }
    }
    let mut functions = Vec::new();
    let mut declarations = Vec::new();
    let mut effects = Vec::new();
    for entry in entries {
        let decl = decls
            .iter()
            .find(|d| {
                matches!(d, CDecl::Function { name, .. } if *name == entry.name)
                    || matches!(d, CDecl::Inline { name, .. } if *name == entry.name)
            })
            .ok_or_else(|| {
                err(
                    "c-import.missing-decl",
                    format!(
                        "annotated fn `{}` has no matching admitted declaration in the preprocessed header",
                        entry.name
                    ),
                )
            })?;
        // an inline entry's lanes come from its signature (scalar-only for
        // the frozen domain); pointer/record shapes inside inlines are a
        // named domain rejection.
        let params: Vec<CParam> = match decl {
            CDecl::Function { params, .. } => params.clone(),
            CDecl::Inline { signature, .. } => {
                let open = signature.find('(').unwrap_or(0);
                let close = signature.rfind(')').unwrap_or(open);
                let text = signature[open + 1..close].trim();
                if text.is_empty() || text == "void" {
                    Vec::new()
                } else {
                    text.split(',')
                        .map(|p| {
                            let first = p.trim().split_whitespace().next().unwrap_or("");
                            match first {
                                "int32_t" | "int" => CParam::ScalarI32,
                                "bool" | "_Bool" => CParam::ScalarBool,
                                _ => CParam::ScalarI32, // narrowed below by the lane check
                            }
                        })
                        .collect()
                }
            }
            _ => unreachable!("filtered above"),
        };
        if matches!(decl, CDecl::Inline { .. })
            && params
                .iter()
                .any(|p| !matches!(p, CParam::ScalarI32 | CParam::ScalarBool))
        {
            return Err(err(
                "c-import.domain",
                format!(
                    "inline fn `{}` carries a non-scalar parameter (outside the frozen inline domain)",
                    entry.name
                ),
            ));
        }
        let mut cstructs = base_cstructs.clone();
        let mut cenums = base_cenums.clone();
        if !entry.unsigned_enums.is_empty() {
            for uname in &entry.unsigned_enums {
                if let Some(ed) = cenums.get_mut(uname) {
                    ed.unsigned = true;
                }
            }
            fn patch_cfield_unsigned(ty: &mut CFieldType, set: &[String]) {
                match ty {
                    CFieldType::CEnum { name, unsigned } => {
                        if set.contains(name) {
                            *unsigned = true;
                        }
                    }
                    CFieldType::Struct(sub) => {
                        for (_, ft) in &mut sub.fields {
                            patch_cfield_unsigned(ft, set);
                        }
                    }
                    CFieldType::Array { elem, .. } => patch_cfield_unsigned(elem, set),
                    _ => {}
                }
            }
            for def in cstructs.values_mut() {
                for (_, ft) in &mut def.fields {
                    patch_cfield_unsigned(ft, &entry.unsigned_enums);
                }
            }
        }
        let decl_ret = match decl {
            CDecl::Function { ret, .. } => Some(ret.clone()),
            CDecl::Inline { .. } => None,
            _ => None,
        };
        let mut effective_params = params.as_slice();
        if entry.async_completion {
            any_async = true;
            if effective_params.len() >= 3
                && matches!(
                    effective_params[effective_params.len() - 3..],
                    [
                        CParam::FnPtrParam | CParam::Callback { .. },
                        CParam::ScalarU64,
                        CParam::VoidPtr { .. }
                            | CParam::MutPtr { .. }
                            | CParam::RecordView { .. }
                    ]
                )
            {
                effective_params = &effective_params[..effective_params.len() - 3];
            }
        }
        let has_fallible_trailing_out = !entry.async_completion
            && match &entry.form {
                CForm::FallibleStruct { name, .. } => matches!(
                    effective_params.last(),
                    Some(CParam::MutPtr { ty, .. }) if ty == name
                ),
                CForm::FallibleEnum { name, .. } => matches!(
                    effective_params.last(),
                    Some(CParam::MutPtr { ty, .. }) if ty == name
                ) || matches!(
                    effective_params.last(),
                    Some(CParam::OutI32 | CParam::OutWide(CWideScalar::U32))
                ),
                CForm::FallibleTypedHandle { name, .. } => matches!(
                    effective_params.last(),
                    Some(CParam::MutPtr { ty, .. }) if ty == name
                ),
                CForm::AutoOptionTypedHandle { name, .. } => {
                    matches!(decl_ret.as_ref(), Some(CRet::I32))
                        && matches!(effective_params.last(), Some(CParam::MutPtr { ty, .. }) if ty == name)
                }
                _ => false,
            };
        let logical_params_len = if has_fallible_trailing_out {
            effective_params.len().saturating_sub(1)
        } else {
            effective_params.len()
        };
        let mut uses_repr_c = matches!(
            entry.form,
            CForm::PureStruct { .. }
                | CForm::PureEnum { .. }
                | CForm::FallibleStruct { .. }
                | CForm::FallibleEnum { .. }
        );
        let mut uses_typed_handles = !entry.handles.is_empty();
        let mut matched_consume: Vec<String> = Vec::new();
        for p in &effective_params[..logical_params_len] {
            match p {
                CParam::Callback { ty, .. }
                    if cstructs.contains_key(ty) || cenums.contains_key(ty) =>
                {
                    uses_repr_c = true;
                }
                CParam::MutPtr { ty, .. } if cstructs.contains_key(ty) => {
                    uses_repr_c = true;
                }
                CParam::RecordView { record }
                    if cstructs.contains_key(record) && !records.contains_key(record) =>
                {
                    uses_repr_c = true;
                }
                _ => {}
            }
        }

        // The scalar spine is IGNORED for resource entries (the 939
        // convention): the resource sig is the authoritative shape.
        let mut lanes = Vec::new();
        let mut uses_general_callbacks = false;
        let mut uses_typed_slices = false;
        let mut fn_noescape = true;
        let mut p_idx = 0usize;
        while p_idx < effective_params.len() {
            let cur_idx = p_idx;
            p_idx += 1;
            if has_fallible_trailing_out && cur_idx + 1 == effective_params.len() {
                continue;
            }
            let p = &effective_params[cur_idx];
            match p {
                CParam::ScalarI32 => {
                    lanes.push(ResKind::I32);
                }
                CParam::ScalarU32 => {
                    lanes.push(ResKind::U32);
                }
                CParam::ScalarI64 => {
                    lanes.push(ResKind::I64);
                }
                CParam::ScalarU64 => {
                    lanes.push(ResKind::U64);
                }
                CParam::ScalarF32 => {
                    lanes.push(ResKind::F32);
                }
                CParam::ScalarF64 => {
                    lanes.push(ResKind::F64);
                }
                CParam::ScalarBool => {
                    lanes.push(ResKind::Bool);
                }
                CParam::ScalarChar => {
                    lanes.push(ResKind::Char);
                }
                CParam::ViewText => {
                    lanes.push(ResKind::ViewText);
                }
                CParam::ViewBytes => {
                    lanes.push(ResKind::ViewBytes);
                }
                CParam::OutBytes => {
                    lanes.push(ResKind::OutBytes);
                }
                CParam::RecordView { record } => {
                    if !uses_repr_c {
                        if let Some(fields) = records.get(record) {
                            lanes.push(ResKind::Rec {
                                rec: record.clone(),
                                fields: fields.clone(),
                                role: ViewRole::Const,
                            });
                            continue;
                        }
                    }
                    if let Some(def) = cstructs.get(record) {
                        uses_repr_c = true;
                        lanes.push(ResKind::RecPtr {
                            def: def.clone(),
                            role: ViewRole::Const,
                        });
                    } else if let Some(hdef) = handle_defs.get(record) {
                        uses_typed_handles = true;
                        lanes.push(ResKind::TypedHandle {
                            def: hdef.clone(),
                            consume: false,
                        });
                    } else if opaque_set.contains(record) {
                        lanes.push(ResKind::Handle {
                            provider: header_name.to_string(),
                        });
                    } else {
                        return Err(err(
                            "c-import.domain",
                            format!("fn `{}` views `{record}` which is neither an admitted record nor an opaque typedef in this header", entry.name),
                        ));
                    }
                }
                CParam::Handle { ty } => {
                    if let Some(hdef) = handle_defs.get(ty) {
                        uses_typed_handles = true;
                        lanes.push(ResKind::TypedHandle {
                            def: hdef.clone(),
                            consume: false,
                        });
                    } else if opaque_set.contains(ty) {
                        lanes.push(ResKind::Handle {
                            provider: header_name.to_string(),
                        });
                    } else {
                        return Err(err(
                            "c-import.domain",
                            format!(
                                "fn `{}` takes handle `{ty}` which is not an opaque typedef in this header",
                                entry.name
                            ),
                        ));
                    }
                }
                CParam::MutPtr { ty, param_name } => {
                    if let Some(def) = cstructs.get(ty) {
                        uses_repr_c = true;
                        let role = if entry.out_params.iter().any(|n| n == param_name) {
                            ViewRole::Out
                        } else {
                            ViewRole::Mut
                        };
                        lanes.push(ResKind::RecPtr {
                            def: def.clone(),
                            role,
                        });
                    } else if let Some(hdef) = handle_defs.get(ty) {
                        let consume = entry.consume_params.iter().any(|n| n == param_name);
                        if consume {
                            matched_consume.push(param_name.clone());
                        }
                        uses_typed_handles = true;
                        lanes.push(ResKind::TypedHandle {
                            def: hdef.clone(),
                            consume,
                        });
                    } else if opaque_set.contains(ty) {
                        lanes.push(ResKind::Handle {
                            provider: header_name.to_string(),
                        });
                    } else {
                        return Err(err(
                            "c-import.domain",
                            format!(
                                "fn `{}` takes pointer `{ty}*` which is neither a struct nor an opaque typedef in this header",
                                entry.name
                            ),
                        ));
                    }
                }
                CParam::Callback { ty, param_name } => {
                    if let Some(def) = cstructs.get(ty) {
                        uses_repr_c = true;
                        lanes.push(ResKind::RecVal(def.clone()));
                    } else if let Some(edef) = cenums.get(ty) {
                        uses_repr_c = true;
                        lanes.push(ResKind::CEnum(edef.clone()));
                    } else if callbacks.contains(ty) {
                        lanes.push(ResKind::Callback { ctx: true });
                    } else if let Some(base_cb) = general_callbacks.get(ty) {
                        let mut cb = base_cb.clone();
                        let paired_ud = p_idx < logical_params_len
                            && matches!(effective_params[p_idx], CParam::VoidPtr { .. });
                        if paired_ud {
                            if cb.userdata_pos.is_none() {
                                if let Some(raw_pos) = cb
                                    .params
                                    .iter()
                                    .rposition(|v| matches!(v, CallbackVal::RawPtr))
                                {
                                    cb.params.remove(raw_pos);
                                    cb.userdata_pos = Some(raw_pos);
                                }
                            }
                            p_idx += 1;
                        } else if let Some(pos) = cb.userdata_pos.take() {
                            let idx = pos.min(cb.params.len());
                            cb.params.insert(idx, CallbackVal::RawPtr);
                        }
                        if entry
                            .storable_params
                            .iter()
                            .any(|n| n == param_name || n == "*")
                        {
                            cb.mode = CallbackMode::Storable;
                            fn_noescape = false;
                            any_storable_callback = true;
                        }
                        uses_general_callbacks = true;
                        lanes.push(ResKind::GeneralCallback(cb));
                    } else if let Some(hdef) = handle_defs.get(ty) {
                        let consume = entry.consume_params.iter().any(|n| n == param_name);
                        if consume {
                            matched_consume.push(param_name.clone());
                        }
                        uses_typed_handles = true;
                        lanes.push(ResKind::TypedHandle {
                            def: hdef.clone(),
                            consume,
                        });
                    } else if opaque_set.contains(ty) {
                        lanes.push(ResKind::Handle {
                            provider: header_name.to_string(),
                        });
                    } else {
                        return Err(err(
                            "c-import.domain",
                            format!(
                                "fn `{}` takes `{ty}` which is not a struct, enum, callback, or opaque handle typedef",
                                entry.name
                            ),
                        ));
                    }
                }
                CParam::CtxSeed => {
                    // the ctx seed IS a logical lane (939 convention: an
                    // i32 source argument physically widened to i64 after
                    // the callback lane).
                    lanes.push(ResKind::I32);
                }
                CParam::VoidPtr { param_name, is_const } => {
                    if entry.ptr_params.iter().any(|n| n == param_name || n == "*") {
                        any_raw_ptr = true;
                        uses_typed_slices = true;
                        lanes.push(ResKind::RawPtr {
                            elem: SliceElem::U8,
                            mutable: !*is_const,
                        });
                    } else {
                        lanes.push(ResKind::U64);
                    }
                }
                CParam::TypedSlice { elem, role } => {
                    uses_typed_slices = true;
                    lanes.push(ResKind::TypedSlice {
                        elem: elem.clone(),
                        role: *role,
                    });
                }
                CParam::NamedSlice { record, role } => {
                    let Some(def) = cstructs.get(record) else {
                        return Err(err(
                            "c-import.domain",
                            format!("fn `{}` slice element `{record}` is not a known C struct", entry.name),
                        ));
                    };
                    uses_typed_slices = true;
                    lanes.push(ResKind::TypedSlice {
                        elem: SliceElem::Rec(def.clone()),
                        role: *role,
                    });
                }
                CParam::FnPtrParam => {
                    return Err(err(
                        "c-import.domain",
                        format!("fn `{}` inline function pointer parameter outside typedef or trailing async signature", entry.name),
                    ));
                }
                CParam::OutI32 => {
                    // the fallible value-out lane: legal ONLY as the final
                    // parameter of a fallible annotation; the resource form
                    // carries it, never the lane list.
                    if !matches!(entry.form, CForm::FallibleI32 { .. }) {
                        return Err(err(
                            "c-import.domain",
                            format!(
                                "fn `{}` has an `int32_t* out` parameter but is not annotated fallible i32",
                                entry.name
                            ),
                        ));
                    }
                    if Some(&p.clone()) != params.last() {
                        return Err(err(
                            "c-import.domain",
                            format!(
                                "fn `{}` must carry its `int32_t* out` as the final parameter",
                                entry.name
                            ),
                        ));
                    }
                }
                CParam::OutWide(w) => {
                    let expected = match &entry.form {
                        CForm::FallibleWide { out, .. } => Some(*out),
                        _ => None,
                    };
                    if expected != Some(*w) {
                        return Err(err(
                            "c-import.domain",
                            format!(
                                "fn `{}` out-pointer parameter does not match annotation ret",
                                entry.name
                            ),
                        ));
                    }
                    if Some(&p.clone()) != params.last() {
                        return Err(err(
                            "c-import.domain",
                            format!(
                                "fn `{}` must carry its `out` pointer as the final parameter",
                                entry.name
                            ),
                        ));
                    }
                }
                CParam::OutOwnedBuf => {
                    if !matches!(
                        entry.form,
                        CForm::PureOwnedStr
                            | CForm::PureOwnedBytes
                            | CForm::FallibleOwnedStr { .. }
                            | CForm::FallibleOwnedBytes { .. }
                    ) {
                        return Err(err(
                            "c-import.domain",
                            format!(
                                "fn `{}` has an `AceOwnedBuf* out` parameter but is not annotated `ret=Str` or `ret=Bytes`",
                                entry.name
                            ),
                        ));
                    }
                    if Some(&p.clone()) != params.last() {
                        return Err(err(
                            "c-import.domain",
                            format!(
                                "fn `{}` must carry `AceOwnedBuf* out` as the final parameter",
                                entry.name
                            ),
                        ));
                    }
                }
            }
        }
        if matches!(entry.form, CForm::PureOwnedStr | CForm::PureOwnedBytes)
            && !matches!(params.last(), Some(CParam::OutOwnedBuf))
        {
            return Err(err(
                "c-import.domain",
                format!(
                    "fn `{}` annotated `ret=Str|Bytes` must declare a trailing `AceOwnedBuf* out` parameter",
                    entry.name
                ),
            ));
        }
        // A plain async fallible entry has no ABI out pointer: the provider's
        // completion callback carries (status, value), while the initiator
        // returns only its submission status. Keep the synchronous trailing
        // out-parameter contract for non-async forms and for structured-error
        // async entries, whose backend support is tracked separately (L-05).
        if !entry.async_completion || entry.structured_error.is_some() {
            if matches!(entry.form, CForm::FallibleOwnedStr { .. } | CForm::FallibleOwnedBytes { .. })
                && !matches!(params.last(), Some(CParam::OutOwnedBuf))
            {
                return Err(err(
                    "c-import.domain",
                    format!(
                        "fn `{}` annotated `ret=Str|Bytes` must declare a trailing `AceOwnedBuf* out` parameter",
                        entry.name
                    ),
                ));
            }
            if matches!(entry.form, CForm::FallibleI32 { .. })
                && !matches!(params.last(), Some(CParam::OutI32))
            {
                return Err(err(
                    "c-import.domain",
                    format!(
                        "fallible fn `{}` must declare the trailing `int32_t* out` parameter",
                        entry.name
                    ),
                ));
            }
            if let CForm::FallibleWide { out, .. } = &entry.form {
                if !matches!(params.last(), Some(CParam::OutWide(w)) if w == out) {
                    return Err(err(
                        "c-import.domain",
                        format!(
                            "fallible fn `{}` must declare a matching trailing out pointer parameter",
                            entry.name
                        ),
                    ));
                }
            }
            if let CForm::FallibleStruct { name, .. } = &entry.form {
                if !matches!(params.last(), Some(CParam::MutPtr { ty, .. }) if ty == name) {
                    return Err(err(
                        "c-import.domain",
                        format!(
                            "fallible fn `{}` returning struct `{name}` must declare a trailing `{name}* out` parameter",
                            entry.name
                        ),
                    ));
                }
            }
            if let CForm::FallibleEnum { name, .. } = &entry.form {
                if !has_fallible_trailing_out {
                    return Err(err(
                        "c-import.domain",
                        format!(
                            "fallible fn `{}` returning enum `{name}` must declare a trailing `{name}*`/`int32_t*`/`uint32_t*` out parameter",
                            entry.name
                        ),
                    ));
                }
            }
            if let CForm::FallibleTypedHandle { name, .. } = &entry.form {
                if !has_fallible_trailing_out {
                    return Err(err(
                        "c-import.domain",
                        format!(
                            "fallible fn `{}` returning handle `{name}` must declare a trailing `{name}*`/`{name}**` out parameter",
                            entry.name
                        ),
                    ));
                }
            }
        }
        for cp in &entry.consume_params {
            if !matched_consume.iter().any(|m| m == cp) {
                return Err(err(
                    "c-import.domain",
                    format!(
                        "fn `{}` consume=`{cp}` does not name a typed opaque handle parameter",
                        entry.name,
                    ),
                ));
            }
        }
        let (form, error_model, res_form, effect) = match &entry.form {
            CForm::PureStruct { name } => {
                let def = cstructs.get(name).cloned().ok_or_else(|| {
                    err(
                        "c-import.domain",
                        format!("fn `{}` returns unknown C struct `{name}`", entry.name),
                    )
                })?;
                if !matches!(decl_ret.as_ref(), Some(CRet::Opaque(r)) if r == name) {
                    return Err(err(
                        "c-import.domain",
                        format!("fn `{}` C return type must be `{name}`", entry.name),
                    ));
                }
                uses_repr_c = true;
                (
                    FnForm::Pure {
                        params: vec![],
                        ret: LaneKind::I32,
                    },
                    None,
                    ResourceForm::Pure {
                        ret: ResOut::RecVal(def),
                    },
                    format!("pure:{}", entry.name),
                )
            }
            CForm::PureEnum { name } => {
                let edef = cenums.get(name).cloned().ok_or_else(|| {
                    err(
                        "c-import.domain",
                        format!("fn `{}` returns unknown C enum `{name}`", entry.name),
                    )
                })?;
                if !matches!(decl_ret.as_ref(), Some(CRet::Opaque(r)) if r == name) {
                    return Err(err(
                        "c-import.domain",
                        format!("fn `{}` C return type must be `{name}`", entry.name),
                    ));
                }
                uses_repr_c = true;
                (
                    FnForm::Pure {
                        params: vec![],
                        ret: LaneKind::I32,
                    },
                    None,
                    ResourceForm::Pure {
                        ret: ResOut::CEnum(edef),
                    },
                    format!("pure:{}", entry.name),
                )
            }
            CForm::FallibleStruct { name, errors } => {
                if !matches!(decl_ret.as_ref(), Some(CRet::I32)) {
                    return Err(err(
                        "c-import.domain",
                        format!(
                            "fn `{}` fallible ret=struct:{name} C signature must return `int32_t`",
                            entry.name
                        ),
                    ));
                }
                let def = cstructs.get(name).cloned().ok_or_else(|| {
                    err(
                        "c-import.domain",
                        format!("fn `{}` returns unknown C struct `{name}`", entry.name),
                    )
                })?;
                uses_repr_c = true;
                let mut codes: Vec<(i32, String)> =
                    errors.iter().map(|(n, c)| (*c, n.clone())).collect();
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
                        out: Some(ResOut::RecVal(def)),
                    },
                    "checked".into(),
                )
            }
            CForm::FallibleEnum { name, errors } => {
                if !matches!(decl_ret.as_ref(), Some(CRet::I32)) {
                    return Err(err(
                        "c-import.domain",
                        format!(
                            "fn `{}` fallible ret=enum:{name} C signature must return `int32_t`",
                            entry.name
                        ),
                    ));
                }
                let edef = cenums.get(name).cloned().ok_or_else(|| {
                    err(
                        "c-import.domain",
                        format!("fn `{}` returns unknown C enum `{name}`", entry.name),
                    )
                })?;
                uses_repr_c = true;
                let mut codes: Vec<(i32, String)> =
                    errors.iter().map(|(n, c)| (*c, n.clone())).collect();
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
                        out: Some(ResOut::CEnum(edef)),
                    },
                    "checked".into(),
                )
            }
            CForm::FallibleVoid { errors } => {
                if !matches!(decl_ret.as_ref(), Some(CRet::I32)) {
                    return Err(err(
                        "c-import.domain",
                        format!(
                            "fn `{}` fallible ret=result:void C signature must return `int32_t`",
                            entry.name
                        ),
                    ));
                }
                let mut codes: Vec<(i32, String)> =
                    errors.iter().map(|(n, c)| (*c, n.clone())).collect();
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
            CForm::PureTypedHandle { name } => {
                let hdef = handle_defs.get(name).cloned().ok_or_else(|| {
                    err(
                        "c-import.domain",
                        format!(
                            "fn `{}` returns typed handle `{name}` without `// auto-ffi-c handle {name} ...`",
                            entry.name
                        ),
                    )
                })?;
                if !matches!(decl_ret.as_ref(), Some(CRet::Opaque(r)) if r == name) {
                    return Err(err(
                        "c-import.domain",
                        format!(
                            "fn `{}` C return type must be `{name}`/`{name}*`",
                            entry.name
                        ),
                    ));
                }
                uses_typed_handles = true;
                (
                    FnForm::Pure {
                        params: vec![],
                        ret: LaneKind::I32,
                    },
                    None,
                    ResourceForm::Pure {
                        ret: ResOut::TypedHandle(hdef),
                    },
                    format!("pure:{}", entry.name),
                )
            }
            CForm::FallibleTypedHandle { name, errors } => {
                if !matches!(decl_ret.as_ref(), Some(CRet::I32)) {
                    return Err(err(
                        "c-import.domain",
                        format!(
                            "fn `{}` fallible handle return `{name}` C signature must return `int32_t`",
                            entry.name
                        ),
                    ));
                }
                let hdef = handle_defs.get(name).cloned().ok_or_else(|| {
                    err(
                        "c-import.domain",
                        format!(
                            "fn `{}` returns typed handle `{name}` without `// auto-ffi-c handle {name} ...`",
                            entry.name
                        ),
                    )
                })?;
                uses_typed_handles = true;
                let mut codes: Vec<(i32, String)> =
                    errors.iter().map(|(n, c)| (*c, n.clone())).collect();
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
                        out: Some(ResOut::TypedHandle(hdef)),
                    },
                    "checked".into(),
                )
            }
            CForm::AutoOptionTypedHandle { name, errors } => {
                let hdef = handle_defs.get(name).cloned().ok_or_else(|| {
                    err(
                        "c-import.domain",
                        format!(
                            "fn `{}` returns typed handle `{name}` without `// auto-ffi-c handle {name} ...`",
                            entry.name
                        ),
                    )
                })?;
                uses_typed_handles = true;
                match decl_ret.as_ref() {
                    Some(CRet::Opaque(r)) if r == name => (
                        FnForm::Pure {
                            params: vec![],
                            ret: LaneKind::I32,
                        },
                        None,
                        ResourceForm::Pure {
                            ret: ResOut::TypedHandle(hdef),
                        },
                        format!("pure:{}", entry.name),
                    ),
                    Some(CRet::I32) if has_fallible_trailing_out => {
                        let mut codes: Vec<(i32, String)> =
                            errors.iter().map(|(n, c)| (*c, n.clone())).collect();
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
                                out: Some(ResOut::TypedHandle(hdef)),
                            },
                            "checked".into(),
                        )
                    }
                    _ => {
                        return Err(err(
                            "c-import.domain",
                            format!(
                                "fn `{}` `ret=option:handle:{name}` must return `{name}`/`{name}*` (nullable) or `int32_t` with trailing `{name}*`/`{name}**` out",
                                entry.name
                            ),
                        ));
                    }
                }
            }
            CForm::PureI32 => {
                // an opaque C return turns the entry into a handle factory
                // (the resource Handle out lane); the SCALAR spine stays
                // the ignored empty convention.
                let ret_lane = match decl {
                    CDecl::Function {
                        ret: CRet::Opaque(ty),
                        ..
                    } => {
                        if !opaque_set.contains(ty) {
                            return Err(err(
                                "c-import.domain",
                                format!(
                                    "fn `{}` returns handle `{ty}` which is not an opaque typedef in this header",
                                    entry.name
                                ),
                            ));
                        }
                        ResOut::Handle {
                            provider: header_name.to_string(),
                        }
                    }
                    _ => ResOut::I32,
                };
                (
                    FnForm::Pure {
                        params: vec![],
                        ret: LaneKind::I32,
                    },
                    None,
                    ResourceForm::Pure { ret: ret_lane },
                    format!("pure:{}", entry.name),
                )
            }
            CForm::PureBool => (
                FnForm::Pure {
                    params: vec![],
                    ret: LaneKind::Bool,
                },
                None,
                ResourceForm::Pure { ret: ResOut::Bool },
                format!("pure:{}", entry.name),
            ),
            CForm::PureU32
            | CForm::PureI64
            | CForm::PureU64
            | CForm::PureF32
            | CForm::PureF64
            | CForm::PureChar
            | CForm::PureVoid => {
                let (expected_ok, res_ret) = match (&entry.form, decl_ret.as_ref()) {
                    (CForm::PureU32, Some(CRet::U32)) => (true, ResOut::U32),
                    (CForm::PureI64, Some(CRet::I64)) => (true, ResOut::I64),
                    (CForm::PureU64, Some(CRet::U64)) => (true, ResOut::U64),
                    (CForm::PureF32, Some(CRet::F32)) => (true, ResOut::F32),
                    (CForm::PureF64, Some(CRet::F64)) => (true, ResOut::F64),
                    (CForm::PureChar, Some(CRet::Char | CRet::U32)) => (true, ResOut::Char),
                    (CForm::PureVoid, Some(CRet::Void)) => (true, ResOut::Void),
                    _ => (false, ResOut::Void),
                };
                if !expected_ok {
                    return Err(err(
                        "c-import.domain",
                        format!(
                            "fn `{}` C return type does not match annotation ret",
                            entry.name
                        ),
                    ));
                }
                (
                    FnForm::Pure {
                        params: vec![],
                        ret: LaneKind::I32,
                    },
                    None,
                    ResourceForm::Pure { ret: res_ret },
                    format!("pure:{}", entry.name),
                )
            }
            CForm::PureOwnedStr | CForm::PureOwnedBytes => {
                if !matches!(decl_ret.as_ref(), Some(CRet::Void)) {
                    return Err(err(
                        "c-import.domain",
                        format!(
                            "fn `{}` pure ret=Str|Bytes C signature must return `void`",
                            entry.name
                        ),
                    ));
                }
                let res_ret = match &entry.form {
                    CForm::PureOwnedStr => ResOut::OwnedStr,
                    CForm::PureOwnedBytes => ResOut::OwnedBytes,
                    _ => unreachable!(),
                };
                (
                    FnForm::Pure {
                        params: vec![],
                        ret: LaneKind::I32,
                    },
                    None,
                    ResourceForm::Pure { ret: res_ret },
                    format!("pure:{}", entry.name),
                )
            }
            CForm::FallibleI32 { errors } => {
                let mut codes: Vec<(i32, String)> =
                    errors.iter().map(|(n, c)| (*c, n.clone())).collect();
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
            CForm::FallibleWide { out, errors } => {
                let mut codes: Vec<(i32, String)> =
                    errors.iter().map(|(n, c)| (*c, n.clone())).collect();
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
                        out: Some(out.to_res_out()),
                    },
                    "checked".into(),
                )
            }
            CForm::FallibleOwnedStr { errors } | CForm::FallibleOwnedBytes { errors } => {
                if !matches!(decl_ret.as_ref(), Some(CRet::I32)) {
                    return Err(err(
                        "c-import.domain",
                        format!(
                            "fn `{}` fallible ret=Str|Bytes C signature must return `int32_t`",
                            entry.name
                        ),
                    ));
                }
                let mut codes: Vec<(i32, String)> =
                    errors.iter().map(|(n, c)| (*c, n.clone())).collect();
                codes.sort();
                codes.dedup();
                let res_out = match &entry.form {
                    CForm::FallibleOwnedStr { .. } => ResOut::OwnedStr,
                    CForm::FallibleOwnedBytes { .. } => ResOut::OwnedBytes,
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
        let owned_bytes = matches!(
            entry.form,
            CForm::PureOwnedStr
                | CForm::PureOwnedBytes
                | CForm::FallibleOwnedStr { .. }
                | CForm::FallibleOwnedBytes { .. }
        ) || lanes.iter().any(|k| matches!(k, ResKind::ViewBytes));
        let wide_scalars = !matches!(
            entry.form,
            CForm::PureI32
                | CForm::PureBool
                | CForm::FallibleI32 { .. }
                | CForm::PureOwnedStr
                | CForm::PureOwnedBytes
                | CForm::FallibleOwnedStr { .. }
                | CForm::FallibleOwnedBytes { .. }
                | CForm::PureStruct { .. }
                | CForm::PureEnum { .. }
                | CForm::FallibleStruct { .. }
                | CForm::FallibleEnum { .. }
                | CForm::PureTypedHandle { .. }
                | CForm::FallibleTypedHandle { .. }
                | CForm::AutoOptionTypedHandle { .. }
                | CForm::FallibleVoid { .. }
        ) || lanes.iter().any(|k| {
            matches!(
                k,
                ResKind::U32 | ResKind::I64 | ResKind::U64 | ResKind::F32 | ResKind::F64 | ResKind::Char
            )
        });
        let atomic = (uses_repr_c || entry.structured_error.is_some())
            && matches!(res_form, ResourceForm::Fallible { .. })
            && lanes
                .iter()
                .any(|p| p.is_rec_role(ViewRole::Mut) || p.is_rec_role(ViewRole::Out));
        functions.push(FnFact {
            completion: None,
            symbol: entry.name.clone(),
            form,
            error_model,
            semantic_ref: None,
            resource: Some(ResourceSig {
                format: RESOURCE_SIG_FORMAT.into(),
                params: lanes,
                form: res_form,
                atomic,
                noescape: fn_noescape,
                typed_peer: false,
                wide_scalars,
                owned_bytes,
                repr_c: uses_repr_c,
                typed_handles: uses_typed_handles,
                structured_error: entry.structured_error,
                general_callbacks: uses_general_callbacks,
                typed_slices: uses_typed_slices,
                async_completion: entry.async_completion,
            }),
        });
        effects.push(effect);
        declarations.push(ManualDecl {
            context_symbol: None,
            source_name: entry.name.clone(),
            symbol: entry.name.clone(),
        });
    }
    let any_raw_ptr = any_raw_ptr
        || functions
            .iter()
            .any(|f| f.resource.as_ref().is_some_and(|r| r.requires_unsafe_raw_ptr()));
    let m = ManualManifest {
        schema: MANUAL_SCHEMA_V2.into(),
        review_id: review_id.into(),
        provider: header_name.to_string(),
        header_digest: header_digest.into(),
        // the C lane's physical table digest is the toolchain+header
        // identity; T-14 replaces this with the full BuildIdentity key.
        physical_table_digest: header_digest.into(),
        target: ace_foreign_contract::plan::TARGET.into(),
        profile: ace_foreign_contract::plan::PROFILE.into(),
        callconv: "windows-x64".into(),
        direction: "source-import".into(),
        facts: InterfaceFacts {
            format: FACTS_FORMAT.into(),
            logical: format!("c/{header_name}"),
            content_version: ace_foreign_contract::blake3_hex(
                format!(
                    "{}:{}",
                    header_digest,
                    serde_json::to_string(entries).unwrap_or_default()
                )
                .as_bytes(),
            ),
            source: FactsSource::Typed {
                id: format!("auto-bindgen/c-import/{header_name}"),
            },
            functions,
            effects,
            capabilities: {
                let mut caps = vec![SOURCE_CAP.into(), RESOURCE_CAP.into()];
                if any_storable_callback {
                    caps.push(STORABLE_CALLBACK_CAP.into());
                }
                if any_raw_ptr {
                    caps.push(UNSAFE_RAW_PTR_CAP.into());
                }
                if any_async {
                    caps.push(ASYNC_FFI_CAP.into());
                }
                caps
            },
        },
        declarations,
    };
    m.validate()
        .map_err(|e| err("c-import.manifest", format!("manifest validation: {e}")))?;
    Ok(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_multiline_c_structs_enums_and_arrays_and_projects_repr_c() {
        let header = r#"
// auto-ffi-c provider geo/1.0 target=x86_64-pc-windows-msvc
// auto-ffi-c fn add_point form=pure ret=struct:Point
// auto-ffi-c fn move_rect form=fallible ret=struct:Rect errors=bad:-1
// auto-ffi-c fn set_flags form=pure ret=enum:Flags uenums=Flags
// auto-ffi-c fn init_point form=pure ret=void out=dst

typedef enum {
    FLAG_NONE = 0,
    FLAG_READ = 1,
    FLAG_HIGH = 0x80000000U
} Flags;

typedef struct {
    int32_t x;
    int32_t y;
} Point;

typedef struct {
    Point origin;
    int32_t dims[4];
    bool visible;
    char32_t tag;
    Flags flags;
} Rect;

Point add_point(Point a, const Point* b);
int32_t move_rect(Rect* r, int32_t dx, Rect* out);
Flags set_flags(Flags a, Flags b);
void init_point(Point* dst, int32_t v);
"#;
        let entries = parse_annotations(header).unwrap();
        let decls = parse_declarations(header);
        let manifest = to_manual_manifest("geo", &entries, &decls, "r1", &"a".repeat(64)).unwrap();
        assert_eq!(manifest.facts.functions.len(), 4);

        let f0 = manifest.facts.functions[0].resource.as_ref().unwrap();
        assert!(f0.repr_c);
        assert!(matches!(f0.params[0], ResKind::RecVal(_)));
        assert!(matches!(
            f0.params[1],
            ResKind::RecPtr {
                role: ViewRole::Const,
                ..
            }
        ));
        assert!(matches!(
            f0.form,
            ResourceForm::Pure {
                ret: ResOut::RecVal(_)
            }
        ));

        let f1 = manifest.facts.functions[1].resource.as_ref().unwrap();
        assert!(f1.repr_c);
        assert!(f1.atomic);
        assert!(matches!(
            f1.params[0],
            ResKind::RecPtr {
                role: ViewRole::Mut,
                ..
            }
        ));
        assert_eq!(f1.params.len(), 2);
        assert!(matches!(
            f1.form,
            ResourceForm::Fallible {
                out: Some(ResOut::RecVal(_)),
                ..
            }
        ));

        let f2 = manifest.facts.functions[2].resource.as_ref().unwrap();
        assert!(f2.repr_c);
        assert!(matches!(&f2.params[0], ResKind::CEnum(e) if e.unsigned));

        let f3 = manifest.facts.functions[3].resource.as_ref().unwrap();
        assert!(f3.repr_c);
        assert!(matches!(
            f3.params[0],
            ResKind::RecPtr {
                role: ViewRole::Out,
                ..
            }
        ));
    }

    #[test]
    fn preserves_legacy_reskind_rec_when_header_uses_no_ffi_2a_features() {
        let header = r#"
// auto-ffi-c provider legacy_rec/1.0 target=x86_64-pc-windows-msvc
// auto-ffi-c fn sum_counter form=pure ret=i32
typedef struct { int32_t value; bool ok; } Counter;
int32_t sum_counter(const Counter* c);
"#;
        let entries = parse_annotations(header).unwrap();
        let decls = parse_declarations(header);
        let manifest =
            to_manual_manifest("legacy_rec", &entries, &decls, "r1", &"b".repeat(64)).unwrap();
        let sig = manifest.facts.functions[0].resource.as_ref().unwrap();
        assert!(!sig.repr_c);
        assert!(matches!(sig.params[0], ResKind::Rec { .. }));
    }

    #[test]
    fn parses_typed_handles_consume_and_structured_result_option_returns() {
        let header = r#"
// auto-ffi-c provider db/1.0 target=x86_64-pc-windows-msvc
// auto-ffi-c handle DbConn drop=db_close
// auto-ffi-c fn db_open form=pure ret=handle:DbConn
// auto-ffi-c fn db_try_open ret=option:handle:DbConn
// auto-ffi-c fn db_exec ret=result:i32
// auto-ffi-c fn db_ping ret=result:void
// auto-ffi-c fn db_finish form=pure ret=i32 consume=conn

typedef struct DbConn DbConn;
DbConn* db_open(const uint8_t* path, uint64_t len);
DbConn* db_try_open(int32_t flag);
int32_t db_exec(DbConn* conn, int32_t* out);
int32_t db_ping(DbConn* conn);
int32_t db_finish(DbConn* conn);
void db_close(DbConn* conn);
"#;
        let entries = parse_annotations(header).unwrap();
        let decls = parse_declarations(header);
        let manifest =
            to_manual_manifest("db", &entries, &decls, "r1", &"c".repeat(64)).unwrap();

        let open_sig = manifest.facts.functions[0].resource.as_ref().unwrap();
        assert!(open_sig.typed_handles);
        assert_eq!(open_sig.structured_error, None);
        assert!(matches!(
            &open_sig.form,
            ResourceForm::Pure { ret: ResOut::TypedHandle(def) }
                if def.name == "DbConn" && def.drop_symbol.as_deref() == Some("db_close") && !def.drop_returns_i32
        ));

        let try_open_sig = manifest.facts.functions[1].resource.as_ref().unwrap();
        assert!(try_open_sig.typed_handles);
        assert_eq!(try_open_sig.structured_error, Some(StructuredReturn::Option));
        assert!(matches!(
            &try_open_sig.form,
            ResourceForm::Pure { ret: ResOut::TypedHandle(def) } if def.name == "DbConn"
        ));

        let exec_sig = manifest.facts.functions[2].resource.as_ref().unwrap();
        assert!(exec_sig.typed_handles);
        assert_eq!(exec_sig.structured_error, Some(StructuredReturn::ResultI32));
        assert!(matches!(
            &exec_sig.params[..],
            [ResKind::TypedHandle { def, consume: false }] if def.name == "DbConn"
        ));
        assert!(matches!(
            exec_sig.form,
            ResourceForm::Fallible { out: Some(ResOut::I32), .. }
        ));

        let ping_sig = manifest.facts.functions[3].resource.as_ref().unwrap();
        assert_eq!(ping_sig.structured_error, Some(StructuredReturn::ResultI32));
        assert!(matches!(
            ping_sig.form,
            ResourceForm::Fallible { out: None, .. }
        ));

        let finish_sig = manifest.facts.functions[4].resource.as_ref().unwrap();
        assert!(matches!(
            &finish_sig.params[..],
            [ResKind::TypedHandle { def, consume: true }] if def.name == "DbConn"
        ));
    }

    #[test]
    fn general_c_callbacks_userdata_and_storable() {
        let header = r#"
// auto-ffi-c provider cb/1.0 target=x86_64-pc-windows-msvc
// auto-ffi-c fn apply_cb form=pure ret=i32
// auto-ffi-c fn my_qsort form=pure ret=void
// auto-ffi-c fn my_qsort_s form=pure ret=void
// auto-ffi-c fn register_cb form=pure ret=void storable=cb

typedef int32_t (*MapperFn)(int32_t x, void* userdata);
typedef int32_t (*CmpFn)(const void* a, const void* b);
typedef int32_t (*CmpSFn)(void* ctx, const void* a, const void* b);
typedef void (*TickFn)(double dt, void* ud);

int32_t apply_cb(MapperFn f, void* ud, int32_t x);
void my_qsort(void* base, size_t n, size_t size, CmpFn cmp);
void my_qsort_s(void* base, size_t n, size_t size, CmpSFn cmp, void* ctx);
void register_cb(TickFn cb, void* ud);
"#;
        let entries = parse_annotations(header).unwrap();
        let decls = parse_declarations(header);
        let m = to_manual_manifest("cb", &entries, &decls, "r1", &"a".repeat(64)).unwrap();
        assert!(m.facts.capabilities.iter().any(|c| c == STORABLE_CALLBACK_CAP));

        let f0 = m.facts.functions[0].resource.as_ref().unwrap();
        assert!(f0.general_callbacks);
        assert!(f0.noescape);
        assert!(matches!(
            &f0.params[0],
            ResKind::GeneralCallback(cb)
                if cb.params == vec![CallbackVal::I32]
                    && cb.ret == CallbackVal::I32
                    && cb.userdata_pos == Some(1)
                    && cb.mode == CallbackMode::Sync
        ));

        let f1 = m.facts.functions[1].resource.as_ref().unwrap();
        assert!(f1.general_callbacks);
        assert!(matches!(
            &f1.params[..],
            [ResKind::U64, ResKind::U64, ResKind::U64, ResKind::GeneralCallback(cb)]
                if cb.params == vec![CallbackVal::RawPtr, CallbackVal::RawPtr]
                    && cb.userdata_pos.is_none()
        ));

        let f2 = m.facts.functions[2].resource.as_ref().unwrap();
        assert!(matches!(
            &f2.params[3],
            ResKind::GeneralCallback(cb)
                if cb.params == vec![CallbackVal::RawPtr, CallbackVal::RawPtr]
                    && cb.userdata_pos == Some(0)
        ));

        let f3 = m.facts.functions[3].resource.as_ref().unwrap();
        assert!(!f3.noescape);
        assert!(matches!(
            &f3.params[0],
            ResKind::GeneralCallback(cb)
                if cb.params == vec![CallbackVal::F64]
                    && cb.ret == CallbackVal::Void
                    && cb.userdata_pos == Some(1)
                    && cb.mode == CallbackMode::Storable
        ));
    }

    #[test]
    fn c_typed_slices_raw_ptr_and_async_manifest() {
        let header = r#"
        // auto-ffi-c provider p_slice/1.0 target=x86_64-pc-windows-msvc profile=av.scalar/1
        typedef struct { float x; float y; } Vec2;
        // auto-ffi-c fn sum_vecs form=pure ret=f32 ptr=bias
        float sum_vecs(const Vec2* pts, size_t n, Vec2* mut_pts, size_t m, const void* bias);
        // auto-ffi-c fn async_compute form=pure ret=i32 async=true
        int32_t async_compute(int32_t x, void (*done)(uint64_t, int32_t, int64_t), uint64_t ctx, const uint8_t* cancel);
        "#;
        let entries = parse_annotations(header).unwrap();
        let decls = parse_declarations(header);
        let m = to_manual_manifest("p_slice", &entries, &decls, "r1", &"a".repeat(64)).unwrap();
        assert!(m.facts.capabilities.iter().any(|c| c == UNSAFE_RAW_PTR_CAP));
        assert!(m.facts.capabilities.iter().any(|c| c == ASYNC_FFI_CAP));
        let f0 = m.facts.functions[0].resource.as_ref().unwrap();
        assert!(f0.typed_slices);
        assert!(matches!(
            &f0.params[..],
            [
                ResKind::TypedSlice { elem: SliceElem::Rec(d1), role: ViewRole::Const },
                ResKind::TypedSlice { elem: SliceElem::Rec(d2), role: ViewRole::Mut },
                ResKind::RawPtr { elem: SliceElem::U8, mutable: false },
            ] if d1.name == "Vec2" && d2.name == "Vec2"
        ));
        let f1 = m.facts.functions[1].resource.as_ref().unwrap();
        assert!(f1.async_completion);
        assert_eq!(f1.params, vec![ResKind::I32]);
    }

    #[test]
    fn c_async_fallible_has_no_synchronous_trailing_out_parameter() {
        let async_header = r#"
        // auto-ffi-c provider p_async_fallible/1 target=x86_64-pc-windows-msvc
        // auto-ffi-c fn async_fail form=fallible ret=i32 errors=bad:-7 async=true
        int32_t async_fail(int32_t id, int32_t value);
        "#;
        let entries = parse_annotations(async_header).unwrap();
        let decls = parse_declarations(async_header);
        let m = to_manual_manifest("p_async_fallible", &entries, &decls, "r1", &"b".repeat(64))
            .expect("async fallible has no ABI out pointer");
        let f = m.facts.functions[0].resource.as_ref().unwrap();
        assert!(f.async_completion);
        assert_eq!(f.params, vec![ResKind::I32, ResKind::I32]);
        assert!(matches!(
            &f.form,
            ResourceForm::Fallible {
                out: Some(ResOut::I32),
                ..
            }
        ));

        let sync_header = r#"
        // auto-ffi-c provider p_sync_fallible/1 target=x86_64-pc-windows-msvc
        // auto-ffi-c fn sync_fail form=fallible ret=i32 errors=bad:-7
        int32_t sync_fail(int32_t id, int32_t value);
        "#;
        let entries = parse_annotations(sync_header).unwrap();
        let decls = parse_declarations(sync_header);
        let err = to_manual_manifest("p_sync_fallible", &entries, &decls, "r1", &"c".repeat(64))
            .expect_err("synchronous fallible still requires its trailing out pointer");
        assert!(
            err.message.contains("trailing `int32_t* out`"),
            "{err:?}"
        );
    }
}
