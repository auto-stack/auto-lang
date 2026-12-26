//! FFI-2C: Annotation-free Rust source / external crate importer (`rust_auto_import`).
//!
//! Uses `syn` AST inspection to extract `#[repr(C)]` structs, `#[repr(i32|u32)]` enums,
//! `Box<H>`/`&H`/`&mut H` opaque RAII handles, scalars, `&str`/`String`, `&[u8]`/`Vec<u8>`,
//! and `Result<T, i32>` / `Option<T>` from unmodified Rust crates (no `//! auto-ffi` or
//! `// auto-ffi` comments required), emitting a standalone `cdylib`+`staticlib` shim crate
//! that wraps an unmodified external crate `--crate-type=rlib` or inline provider module.

use crate::c_auto_import::SafetyClass;
use crate::rust_import::{
    generate_shim, provider_digest, shim_digest, to_manual_manifest_for_target, ImportError,
    RustFnEntry, RustFnForm, RustImplCall, RustParam, RustProviderManifest, WideScalarKind,
    IMPORT_FORMAT,
};
use ace_foreign_contract::manual::{ManualDecl, ManualManifest, MANUAL_SCHEMA_V2, SOURCE_CAP};
use ace_foreign_contract::resource::{
    CEnumDef, CFieldType, CStructDef, OpaqueHandleDef, ResKind, ResOut, ResourceForm, ResourceSig,
    SliceElem, ViewRole, RESOURCE_CAP, RESOURCE_SIG_FORMAT, UNSAFE_RAW_PTR_CAP,
};
use ace_foreign_contract::{FactsSource, FnFact, FnForm, InterfaceFacts, LaneKind, FACTS_FORMAT};
use std::collections::{BTreeMap, BTreeSet};
use syn::{Expr, GenericArgument, Item, Lit, PathArguments, ReturnType, Type, UnOp, Visibility};

pub const RUST_AUTO_IMPORT_FORMAT: &str = "auto.bindgen.rust-auto/1";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RustAutoImportConfig {
    pub provider: String,
    pub version: String,
    pub target: String,
    pub include_symbols: Vec<String>,
    pub exclude_symbols: Vec<String>,
    pub allow_unsafe: bool,
}

impl RustAutoImportConfig {
    pub fn new(provider: impl Into<String>) -> Self {
        Self {
            provider: provider.into(),
            version: "1.0".to_string(),
            target: crate::rust_import::F0_TARGET.to_string(),
            include_symbols: Vec::new(),
            exclude_symbols: Vec::new(),
            allow_unsafe: false,
        }
    }

    fn allows_symbol(&self, name: &str) -> bool {
        if self.exclude_symbols.iter().any(|s| s == name) {
            return false;
        }
        if !self.include_symbols.is_empty() && !self.include_symbols.iter().any(|s| s == name) {
            return false;
        }
        true
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub enum RustSkipReason {
    Generic,
    AsyncFn,
    UnsafeFn,
    UnsafeRawPtr(String),
    UnsupportedParamType(String),
    UnsupportedReturnType(String),
    ExcludedByFilter,
    Variadic,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct RustImportedSymbol {
    pub source_name: String,
    pub export_symbol: String,
    pub safety: SafetyClass,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct RustSkippedSymbol {
    pub name: String,
    pub reason: RustSkipReason,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct RustAutoImportReport {
    pub imported: Vec<RustImportedSymbol>,
    pub skipped: Vec<RustSkippedSymbol>,
}

#[derive(Debug, Clone)]
pub struct RustAutoImportOutput {
    pub manifest: RustProviderManifest,
    pub shim_source: String,
    pub manual: ManualManifest,
    pub report: RustAutoImportReport,
}

#[derive(Debug, Clone)]
struct UnsafeRustParam {
    res: ResKind,
    c_ty: String,
    cast_to_rust: String,
}

#[derive(Debug, Clone)]
struct UnsafeRustFnMeta {
    rust_name: String,
    export: String,
    params: Vec<UnsafeRustParam>,
    ret_is_void: bool,
    ret_is_raw_ptr: bool,
    ret_res: ResOut,
    ret_c_ty: String,
    wide: bool,
    owned_bytes: bool,
    repr_c: bool,
    typed_handles: bool,
}

fn err(code: &'static str, message: impl Into<String>) -> ImportError {
    ImportError {
        code,
        message: message.into(),
    }
}

fn has_repr(attrs: &[syn::Attribute], expected: &str) -> bool {
    for attr in attrs {
        if attr.path().is_ident("repr") {
            let mut matched = false;
            let _ = attr.parse_nested_meta(|meta| {
                if meta.path.is_ident(expected) {
                    matched = true;
                }
                Ok(())
            });
            if matched {
                return true;
            }
        }
    }
    false
}

fn eval_const_int(expr: &Expr) -> Option<i64> {
    match expr {
        Expr::Lit(el) => match &el.lit {
            Lit::Int(li) => li.base10_parse::<i64>().ok(),
            _ => None,
        },
        Expr::Unary(u) if matches!(u.op, UnOp::Neg(_)) => {
            eval_const_int(&u.expr).and_then(|v| v.checked_neg())
        }
        Expr::Paren(p) => eval_const_int(&p.expr),
        _ => None,
    }
}

fn type_last_ident(ty: &Type) -> Option<String> {
    let Type::Path(tp) = ty else {
        return None;
    };
    if tp.qself.is_some() {
        return None;
    }
    tp.path.segments.last().map(|s| s.ident.to_string())
}

fn syn_to_cfield_type(
    ty: &Type,
    structs: &BTreeMap<String, CStructDef>,
    enums: &BTreeMap<String, CEnumDef>,
) -> Option<CFieldType> {
    match ty {
        Type::Array(arr) => {
            let len = eval_const_int(&arr.len).and_then(|v| u32::try_from(v).ok())?;
            if len == 0 || len > 1024 {
                return None;
            }
            let elem = syn_to_cfield_type(&arr.elem, structs, enums)?;
            Some(CFieldType::Array {
                elem: Box::new(elem),
                len,
            })
        }
        Type::Ptr(p) => {
            if p.mutability.is_none() && type_last_ident(&p.elem).as_deref() == Some("c_char") {
                Some(CFieldType::CStr)
            } else {
                Some(CFieldType::RawPtr)
            }
        }
        Type::Path(_) => {
            let name = type_last_ident(ty)?;
            match name.as_str() {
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
                _ => {
                    if let Some(s) = structs.get(&name) {
                        Some(CFieldType::Struct(s.clone()))
                    } else if let Some(e) = enums.get(&name) {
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
        _ => None,
    }
}

fn syn_to_slice_elem(ty: &Type, structs: &BTreeMap<String, CStructDef>) -> Option<SliceElem> {
    let name = type_last_ident(ty)?;
    match name.as_str() {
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
        _ => structs.get(&name).map(|s| SliceElem::Rec(s.clone())),
    }
}

fn resolve_self_syn_type(ty: &Type, self_name: &str) -> Type {
    let mut cloned = ty.clone();
    match &mut cloned {
        Type::Path(tp) => {
            for seg in &mut tp.path.segments {
                if seg.ident == "Self" {
                    seg.ident = syn::Ident::new(self_name, seg.ident.span());
                }
                if let PathArguments::AngleBracketed(ab) = &mut seg.arguments {
                    for arg in &mut ab.args {
                        if let GenericArgument::Type(inner) = arg {
                            *inner = resolve_self_syn_type(inner, self_name);
                        }
                    }
                }
            }
        }
        Type::Reference(r) => *r.elem = resolve_self_syn_type(&r.elem, self_name),
        Type::Ptr(p) => *p.elem = resolve_self_syn_type(&p.elem, self_name),
        Type::Slice(s) => *s.elem = resolve_self_syn_type(&s.elem, self_name),
        Type::Array(a) => *a.elem = resolve_self_syn_type(&a.elem, self_name),
        _ => {}
    }
    cloned
}

fn rust_entry_requires_unsafe(entry: &RustFnEntry) -> bool {
    let param_unsafe = entry.params.iter().any(|p| match p {
        RustParam::RawPtr { .. } => true,
        RustParam::RecVal(def) | RustParam::RecPtr { def, .. } => def.contains_raw_ptr(),
        RustParam::TypedSlice {
            elem: SliceElem::Rec(def),
            ..
        } => def.contains_raw_ptr(),
        _ => false,
    });
    let ret_unsafe = match &entry.form {
        RustFnForm::PureStruct { def } | RustFnForm::FallibleStruct { def, .. } => {
            def.contains_raw_ptr()
        }
        _ => false,
    };
    param_unsafe || ret_unsafe
}

fn single_generic_arg(seg: &syn::PathSegment) -> Option<&Type> {
    let PathArguments::AngleBracketed(ab) = &seg.arguments else {
        return None;
    };
    if ab.args.len() != 1 {
        return None;
    }
    match ab.args.first()? {
        GenericArgument::Type(t) => Some(t),
        _ => None,
    }
}

fn two_generic_args(seg: &syn::PathSegment) -> Option<(&Type, &Type)> {
    let PathArguments::AngleBracketed(ab) = &seg.arguments else {
        return None;
    };
    if ab.args.len() != 2 {
        return None;
    }
    match (&ab.args[0], &ab.args[1]) {
        (GenericArgument::Type(a), GenericArgument::Type(b)) => Some((a, b)),
        _ => None,
    }
}

fn is_unit_type(ty: &Type) -> bool {
    matches!(ty, Type::Tuple(t) if t.elems.is_empty())
}

fn sanitize_export_name(provider: &str, fn_name: &str) -> String {
    let clean_prov: String = provider
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    format!("__auto_rs_{clean_prov}_{fn_name}")
}

fn format_syn_type(ty: &Type) -> String {
    match ty {
        Type::Path(tp) => tp
            .path
            .segments
            .iter()
            .map(|s| s.ident.to_string())
            .collect::<Vec<_>>()
            .join("::"),
        Type::Reference(r) => {
            if r.mutability.is_some() {
                format!("&mut {}", format_syn_type(&r.elem))
            } else {
                format!("&{}", format_syn_type(&r.elem))
            }
        }
        Type::Ptr(p) => {
            if p.mutability.is_some() {
                format!("*mut {}", format_syn_type(&p.elem))
            } else {
                format!("*const {}", format_syn_type(&p.elem))
            }
        }
        Type::Slice(s) => format!("[{}]", format_syn_type(&s.elem)),
        Type::Tuple(t) if t.elems.is_empty() => "()".to_string(),
        _ => "<type>".to_string(),
    }
}

/// Automatically import an unmodified Rust source file (either inline module or standalone external crate `rlib`).
pub fn import_rust_auto(
    source: &str,
    config: &RustAutoImportConfig,
) -> Result<RustAutoImportOutput, ImportError> {
    import_rust_auto_inner(source, None, config)
}

/// Automatically import an unmodified external Rust crate's `src/lib.rs`, generating a standalone shim
/// crate with `extern crate <crate_name>; use <crate_name>::*;`.
pub fn import_rust_auto_for_crate(
    source: &str,
    crate_name: &str,
    config: &RustAutoImportConfig,
) -> Result<RustAutoImportOutput, ImportError> {
    import_rust_auto_inner(source, Some(crate_name), config)
}

fn import_rust_auto_inner(
    source: &str,
    external_crate: Option<&str>,
    config: &RustAutoImportConfig,
) -> Result<RustAutoImportOutput, ImportError> {
    if config.provider.trim().is_empty() {
        return Err(err(
            "rust-import.domain",
            "Rust auto-import provider id must be non-empty",
        ));
    }
    let file = syn::parse_file(source).map_err(|e| {
        err(
            "rust-import.syntax",
            format!("failed to parse Rust source with syn: {e}"),
        )
    })?;

    // 1. Extract enums (`#[repr(i32)]` / `#[repr(u32)]`) & structs (`#[repr(C)]`) + candidate handle structs
    let mut enums: BTreeMap<String, CEnumDef> = BTreeMap::new();
    let mut structs: BTreeMap<String, CStructDef> = BTreeMap::new();
    let mut opaque_struct_names: BTreeSet<String> = BTreeSet::new();

    for item in &file.items {
        if let Item::Enum(en) = item {
            if !matches!(en.vis, Visibility::Public(_)) || !en.generics.params.is_empty() {
                continue;
            }
            let is_i32 = has_repr(&en.attrs, "i32");
            let is_u32 = has_repr(&en.attrs, "u32");
            if !is_i32 && !is_u32 {
                continue;
            }
            let mut variants = Vec::new();
            let mut next_val: i64 = 0;
            let mut ok = true;
            for v in &en.variants {
                if !matches!(v.fields, syn::Fields::Unit) {
                    ok = false;
                    break;
                }
                let val = if let Some((_, disc)) = &v.discriminant {
                    let Some(parsed_val) = eval_const_int(disc) else {
                        ok = false;
                        break;
                    };
                    next_val = parsed_val.saturating_add(1);
                    parsed_val
                } else {
                    let cur = next_val;
                    next_val = cur.saturating_add(1);
                    cur
                };
                variants.push((v.ident.to_string(), val));
            }
            if ok && !variants.is_empty() {
                let name = en.ident.to_string();
                enums.insert(
                    name.clone(),
                    CEnumDef {
                        name,
                        variants,
                        unsigned: is_u32,
                    },
                );
            }
        }
    }

    // Multiple passes for nested #[repr(C)] structs
    for _pass in 0..4 {
        for item in &file.items {
            if let Item::Struct(st) = item {
                if !matches!(st.vis, Visibility::Public(_)) || !st.generics.params.is_empty() {
                    continue;
                }
                let name = st.ident.to_string();
                if structs.contains_key(&name) {
                    continue;
                }
                if !has_repr(&st.attrs, "C") {
                    opaque_struct_names.insert(name);
                    continue;
                }
                let syn::Fields::Named(named) = &st.fields else {
                    continue;
                };
                let mut fields = Vec::new();
                let mut all_ok = true;
                for f in &named.named {
                    let Some(ident) = &f.ident else {
                        all_ok = false;
                        break;
                    };
                    let Some(cft) = syn_to_cfield_type(&f.ty, &structs, &enums) else {
                        all_ok = false;
                        break;
                    };
                    fields.push((ident.to_string(), cft));
                }
                if all_ok && !fields.is_empty() {
                    structs.insert(name.clone(), CStructDef { name, fields });
                }
            }
        }
    }

    // Collect handle defs lazily when Box<H> / &H / &mut H / Option<Box<H>> / Result<Box<H>, i32> references an opaque struct
    let mut handles_map: BTreeMap<String, OpaqueHandleDef> = BTreeMap::new();
    let get_or_register_handle = |hname: &str, handles: &mut BTreeMap<String, OpaqueHandleDef>| -> Option<OpaqueHandleDef> {
        if !opaque_struct_names.contains(hname) || structs.contains_key(hname) || enums.contains_key(hname) {
            return None;
        }
        if let Some(existing) = handles.get(hname) {
            return Some(existing.clone());
        }
        let def = OpaqueHandleDef {
            name: hname.to_string(),
            provider: config.provider.clone(),
            drop_symbol: Some(format!("__f0_drop_{hname}")),
            drop_returns_i32: false,
        };
        if def.validate().is_ok() {
            handles.insert(hname.to_string(), def.clone());
            Some(def)
        } else {
            None
        }
    };

    let mut report = RustAutoImportReport::default();
    let mut safe_functions: Vec<RustFnEntry> = Vec::new();
    let mut unsafe_fns: Vec<UnsafeRustFnMeta> = Vec::new();

    struct SynFnWork<'a> {
        source_name: String,
        sig: &'a syn::Signature,
        impl_type: Option<String>,
        impl_method: Option<String>,
    }

    let mut work: Vec<SynFnWork<'_>> = Vec::new();
    for item in &file.items {
        match item {
            Item::Fn(func) if matches!(func.vis, Visibility::Public(_)) => {
                work.push(SynFnWork {
                    source_name: func.sig.ident.to_string(),
                    sig: &func.sig,
                    impl_type: None,
                    impl_method: None,
                });
            }
            Item::Impl(imp) if imp.trait_.is_none() && imp.generics.params.is_empty() => {
                let Some(type_name) = type_last_ident(&imp.self_ty) else {
                    continue;
                };
                if !opaque_struct_names.contains(&type_name) && !structs.contains_key(&type_name) {
                    continue;
                }
                for impl_item in &imp.items {
                    if let syn::ImplItem::Fn(m) = impl_item {
                        if !matches!(m.vis, Visibility::Public(_)) {
                            continue;
                        }
                        let method_name = m.sig.ident.to_string();
                        work.push(SynFnWork {
                            source_name: format!("{type_name}_{method_name}"),
                            sig: &m.sig,
                            impl_type: Some(type_name.clone()),
                            impl_method: Some(method_name),
                        });
                    }
                }
            }
            _ => {}
        }
    }

    for item_fn in work {
        let fn_name = item_fn.source_name;
        let sig = item_fn.sig;
        if !config.allows_symbol(&fn_name) {
            report.skipped.push(RustSkippedSymbol {
                name: fn_name,
                reason: RustSkipReason::ExcludedByFilter,
            });
            continue;
        }
        if !sig.generics.params.is_empty() {
            report.skipped.push(RustSkippedSymbol {
                name: fn_name,
                reason: RustSkipReason::Generic,
            });
            continue;
        }
        if sig.asyncness.is_some() {
            report.skipped.push(RustSkippedSymbol {
                name: fn_name,
                reason: RustSkipReason::AsyncFn,
            });
            continue;
        }
        if sig.variadic.is_some() {
            report.skipped.push(RustSkippedSymbol {
                name: fn_name,
                reason: RustSkipReason::Variadic,
            });
            continue;
        }

        let is_unsafe_fn = sig.unsafety.is_some();
        let has_raw_ptr_param = sig.inputs.iter().any(|arg| {
            matches!(arg, syn::FnArg::Typed(pt) if matches!(&*pt.ty, Type::Ptr(_)))
        });
        let has_raw_ptr_ret = matches!(
            &sig.output,
            ReturnType::Type(_, ty) if matches!(&**ty, Type::Ptr(_))
        );

        if is_unsafe_fn && !config.allow_unsafe {
            report.skipped.push(RustSkippedSymbol {
                name: fn_name,
                reason: RustSkipReason::UnsafeFn,
            });
            continue;
        }
        if (has_raw_ptr_param || has_raw_ptr_ret) && !config.allow_unsafe {
            report.skipped.push(RustSkippedSymbol {
                name: fn_name,
                reason: RustSkipReason::UnsafeRawPtr("raw pointer parameter/return".into()),
            });
            continue;
        }

        if is_unsafe_fn || has_raw_ptr_param || has_raw_ptr_ret {
            if item_fn.impl_type.is_some() {
                report.skipped.push(RustSkippedSymbol {
                    name: fn_name,
                    reason: RustSkipReason::UnsafeRawPtr("unsafe impl method not in safe domain".into()),
                });
                continue;
            }
            match build_unsafe_rust_fn(
                &fn_name,
                sig,
                &config.provider,
                &structs,
                &enums,
                &opaque_struct_names,
                &mut handles_map,
            ) {
                Ok(meta) => {
                    report.imported.push(RustImportedSymbol {
                        source_name: fn_name,
                        export_symbol: meta.export.clone(),
                        safety: SafetyClass::UnsafeRawPtr,
                    });
                    unsafe_fns.push(meta);
                }
                Err(reason) => {
                    report.skipped.push(RustSkippedSymbol {
                        name: fn_name,
                        reason,
                    });
                }
            }
            continue;
        }

        // Map safe function or inherent impl method parameters
        let mut params = Vec::new();
        let mut param_err: Option<RustSkipReason> = None;
        let mut unbox_self = false;
        for arg in &sig.inputs {
            match arg {
                syn::FnArg::Receiver(recv) => {
                    let Some(tname) = item_fn.impl_type.as_deref() else {
                        param_err = Some(RustSkipReason::UnsupportedParamType("self".into()));
                        break;
                    };
                    if let Some(sdef) = structs.get(tname) {
                        if recv.reference.is_some() {
                            params.push(RustParam::RecPtr {
                                def: sdef.clone(),
                                role: if recv.mutability.is_some() {
                                    ViewRole::Mut
                                } else {
                                    ViewRole::Const
                                },
                            });
                        } else {
                            params.push(RustParam::RecVal(sdef.clone()));
                        }
                    } else if let Some(def) = get_or_register_handle(tname, &mut handles_map) {
                        if recv.reference.is_some() {
                            params.push(RustParam::TypedHandle {
                                def,
                                consume: false,
                                is_mut: recv.mutability.is_some(),
                            });
                        } else {
                            unbox_self = true;
                            params.push(RustParam::TypedHandle {
                                def,
                                consume: true,
                                is_mut: false,
                            });
                        }
                    } else {
                        param_err = Some(RustSkipReason::UnsupportedParamType("self".into()));
                        break;
                    }
                }
                syn::FnArg::Typed(pt) => {
                    let resolved_ty = if let Some(tname) = item_fn.impl_type.as_deref() {
                        resolve_self_syn_type(&pt.ty, tname)
                    } else {
                        (*pt.ty).clone()
                    };
                    match map_safe_rust_param(
                        &resolved_ty,
                        &structs,
                        &enums,
                        &opaque_struct_names,
                        &mut handles_map,
                        &config.provider,
                    ) {
                        Some(rp) => params.push(rp),
                        None => {
                            param_err = Some(RustSkipReason::UnsupportedParamType(
                                format_syn_type(&resolved_ty),
                            ));
                            break;
                        }
                    }
                }
            }
        }
        if let Some(reason) = param_err {
            report.skipped.push(RustSkippedSymbol {
                name: fn_name,
                reason,
            });
            continue;
        }

        let resolved_ret_storage = match &sig.output {
            ReturnType::Default => None,
            ReturnType::Type(_, ty) => Some(if let Some(tname) = item_fn.impl_type.as_deref() {
                resolve_self_syn_type(ty, tname)
            } else {
                (**ty).clone()
            }),
        };
        let ret_ty_opt = resolved_ret_storage.as_ref();
        let mut box_return = false;
        let (form, structured_error) = match map_safe_rust_ret(
            ret_ty_opt,
            &structs,
            &enums,
            &opaque_struct_names,
            &mut handles_map,
            &config.provider,
            &get_or_register_handle,
            item_fn.impl_type.as_deref(),
            &mut box_return,
        ) {
            Some(pair) => pair,
            None => {
                let rdesc = ret_ty_opt
                    .map(format_syn_type)
                    .unwrap_or_else(|| "()".into());
                report.skipped.push(RustSkippedSymbol {
                    name: fn_name,
                    reason: RustSkipReason::UnsupportedReturnType(rdesc),
                });
                continue;
            }
        };

        let impl_call = match (&item_fn.impl_type, &item_fn.impl_method) {
            (Some(tname), Some(mname)) => Some(RustImplCall {
                type_name: tname.clone(),
                method_name: mname.clone(),
                box_return,
                unbox_self,
            }),
            _ => None,
        };
        let export = sanitize_export_name(&config.provider, &fn_name);
        let entry = RustFnEntry {
            rust_name: fn_name.clone(),
            symbol: format!("{}.{}.v1", config.provider, fn_name),
            export: export.clone(),
            form,
            params,
            frame: None,
            owned: None,
            completion: None,
            structured_error,
            async_completion: false,
            impl_call,
        };
        let is_unsafe_struct = rust_entry_requires_unsafe(&entry);
        if is_unsafe_struct && !config.allow_unsafe {
            report.skipped.push(RustSkippedSymbol {
                name: fn_name,
                reason: RustSkipReason::UnsafeRawPtr(
                    "struct parameter/return contains raw pointer field".into(),
                ),
            });
            continue;
        }
        safe_functions.push(entry);
        report.imported.push(RustImportedSymbol {
            source_name: fn_name,
            export_symbol: export,
            safety: if is_unsafe_struct {
                SafetyClass::UnsafeRawPtr
            } else {
                SafetyClass::Safe
            },
        });
    }

    if safe_functions.is_empty() && unsafe_fns.is_empty() {
        return Err(err(
            "rust-import.annotation",
            "no importable `pub fn` found in Rust crate",
        ));
    }

    let handles: Vec<OpaqueHandleDef> = handles_map.values().cloned().collect();
    let manifest = RustProviderManifest {
        format: IMPORT_FORMAT.into(),
        provider: config.provider.clone(),
        interface_version: config.version.clone(),
        target: config.target.clone(),
        profile: format!("ace.auto.{}/1", config.provider),
        functions: safe_functions,
        handles,
    };

    let mut shim_source = String::new();
    if let Some(crate_name) = external_crate {
        shim_source.push_str("#![allow(non_camel_case_types, non_snake_case, unused_imports, unused_unsafe)]\n");
        shim_source.push_str(&format!("extern crate {crate_name};\n#[allow(unused_imports)]\nuse {crate_name}::*;\n\n"));
    }

    // Generate safe shims (uses `rust_import::generate_shim`) even if `manifest.functions` is empty (when only unsafe fns exist)
    let safe_shim = generate_shim(&manifest);
    shim_source.push_str(&safe_shim);
    if !unsafe_fns.is_empty() {
        shim_source.push('\n');
        emit_unsafe_rust_shims(&mut shim_source, &unsafe_fns);
    }

    let prov_digest = provider_digest(source);
    let s_digest = shim_digest(&shim_source);

    let mut manual = if manifest.functions.is_empty() {
        build_empty_manual_manifest(
            &manifest,
            &config.target,
            &prov_digest,
            &s_digest,
        )
    } else {
        to_manual_manifest_for_target(
            &manifest,
            "auto-rust-provider/1",
            &prov_digest,
            &s_digest,
            &config.target,
        )
        .map_err(|msg| err("rust-import.manifest", msg))?
    };

    if !unsafe_fns.is_empty() {
        append_unsafe_fns_to_manual(&mut manual, &unsafe_fns)?;
    }

    Ok(RustAutoImportOutput {
        manifest,
        shim_source,
        manual,
        report,
    })
}

fn map_safe_rust_param(
    ty: &Type,
    structs: &BTreeMap<String, CStructDef>,
    enums: &BTreeMap<String, CEnumDef>,
    opaque_names: &BTreeSet<String>,
    handles: &mut BTreeMap<String, OpaqueHandleDef>,
    provider: &str,
) -> Option<RustParam> {
    match ty {
        Type::Reference(r) => {
            let is_mut = r.mutability.is_some();
            if !is_mut {
                if let Type::Path(_) = &*r.elem {
                    if type_last_ident(&r.elem).as_deref() == Some("str") {
                        return Some(RustParam::ViewUtf8);
                    }
                }
                if let Type::Slice(sl) = &*r.elem {
                    if type_last_ident(&sl.elem).as_deref() == Some("u8") {
                        return Some(RustParam::ViewBytes);
                    }
                }
            }
            if is_mut {
                if let Type::Slice(sl) = &*r.elem {
                    if type_last_ident(&sl.elem).as_deref() == Some("u8") {
                        return Some(RustParam::OutBytes);
                    }
                }
            }
            if let Type::Slice(sl) = &*r.elem {
                if let Some(elem) = syn_to_slice_elem(&sl.elem, structs) {
                    return Some(RustParam::TypedSlice {
                        elem,
                        role: if is_mut { ViewRole::Mut } else { ViewRole::Const },
                    });
                }
            }
            let name = type_last_ident(&r.elem)?;
            if let Some(s) = structs.get(&name) {
                return Some(RustParam::RecPtr {
                    def: s.clone(),
                    role: if is_mut { ViewRole::Mut } else { ViewRole::Const },
                });
            }
            if opaque_names.contains(&name) {
                let def = handles.entry(name.clone()).or_insert_with(|| OpaqueHandleDef {
                    name: name.clone(),
                    provider: provider.to_string(),
                    drop_symbol: Some(format!("__f0_drop_{name}")),
                    drop_returns_i32: false,
                }).clone();
                return Some(RustParam::TypedHandle {
                    def,
                    consume: false,
                    is_mut,
                });
            }
            None
        }
        Type::Path(tp) => {
            let seg = tp.path.segments.last()?;
            let name = seg.ident.to_string();
            if name == "Box" {
                let inner = single_generic_arg(seg)?;
                let hname = type_last_ident(inner)?;
                if opaque_names.contains(&hname) && !structs.contains_key(&hname) {
                    let def = handles
                        .entry(hname.clone())
                        .or_insert_with(|| OpaqueHandleDef {
                            name: hname.clone(),
                            provider: provider.to_string(),
                            drop_symbol: Some(format!("__f0_drop_{hname}")),
                            drop_returns_i32: false,
                        })
                        .clone();
                    return Some(RustParam::TypedHandle {
                        def,
                        consume: true,
                        is_mut: false,
                    });
                }
                return None;
            }
            match name.as_str() {
                "i16" => Some(RustParam::I16),
                "u16" => Some(RustParam::U16),
                "i32" => Some(RustParam::I32),
                "u32" => Some(RustParam::U32),
                "i64" => Some(RustParam::I64),
                "u64" => Some(RustParam::U64),
                "f32" => Some(RustParam::F32),
                "f64" => Some(RustParam::F64),
                "bool" => Some(RustParam::Bool),
                "char" => Some(RustParam::Char),
                _ => {
                    if let Some(s) = structs.get(&name) {
                        Some(RustParam::RecVal(s.clone()))
                    } else if let Some(e) = enums.get(&name) {
                        Some(RustParam::CEnum(e.clone()))
                    } else {
                        None
                    }
                }
            }
        }
        _ => None,
    }
}

fn map_safe_rust_ret<F>(
    ret: Option<&Type>,
    structs: &BTreeMap<String, CStructDef>,
    enums: &BTreeMap<String, CEnumDef>,
    opaque_names: &BTreeSet<String>,
    handles: &mut BTreeMap<String, OpaqueHandleDef>,
    provider: &str,
    register_handle: &F,
    impl_type: Option<&str>,
    box_return: &mut bool,
) -> Option<(RustFnForm, Option<ace_foreign_contract::resource::StructuredReturn>)>
where
    F: Fn(&str, &mut BTreeMap<String, OpaqueHandleDef>) -> Option<OpaqueHandleDef>,
{
    let Some(ty) = ret else {
        return Some((RustFnForm::PureVoid, None));
    };
    if is_unit_type(ty) {
        return Some((RustFnForm::PureVoid, None));
    }
    let Type::Path(tp) = ty else {
        return None;
    };
    let seg = tp.path.segments.last()?;
    let name = seg.ident.to_string();
    let default_errs = || vec![("err".to_string(), -1)];

    if name == "Option" {
        let inner = single_generic_arg(seg)?;
        let Some(Type::Path(itp)) = Some(inner) else {
            return None;
        };
        let iseg = itp.path.segments.last()?;
        let iname = iseg.ident.to_string();
        if iname == "Box" {
            let hname = type_last_ident(single_generic_arg(iseg)?)?;
            if opaque_names.contains(&hname) {
                let def = register_handle(&hname, handles)?;
                return Some((
                    RustFnForm::FallibleTypedHandle {
                        def,
                        is_result: false,
                        errors: default_errs(),
                    },
                    Some(ace_foreign_contract::resource::StructuredReturn::Option),
                ));
            }
            return None;
        }
        if impl_type.is_some_and(|t| t == iname) && opaque_names.contains(&iname) {
            let def = register_handle(&iname, handles)?;
            *box_return = true;
            return Some((
                RustFnForm::FallibleTypedHandle {
                    def,
                    is_result: false,
                    errors: default_errs(),
                },
                Some(ace_foreign_contract::resource::StructuredReturn::Option),
            ));
        }
        let form = match iname.as_str() {
            "i16" => RustFnForm::FallibleWide {
                ret: WideScalarKind::I16,
                errors: default_errs(),
                is_result: false,
            },
            "u16" => RustFnForm::FallibleWide {
                ret: WideScalarKind::U16,
                errors: default_errs(),
                is_result: false,
            },
            "i32" => RustFnForm::FallibleI32 {
                errors: default_errs(),
                is_result: false,
            },
            "u32" => RustFnForm::FallibleWide {
                ret: WideScalarKind::U32,
                errors: default_errs(),
                is_result: false,
            },
            "i64" => RustFnForm::FallibleWide {
                ret: WideScalarKind::I64,
                errors: default_errs(),
                is_result: false,
            },
            "u64" => RustFnForm::FallibleWide {
                ret: WideScalarKind::U64,
                errors: default_errs(),
                is_result: false,
            },
            "f32" => RustFnForm::FallibleWide {
                ret: WideScalarKind::F32,
                errors: default_errs(),
                is_result: false,
            },
            "f64" => RustFnForm::FallibleWide {
                ret: WideScalarKind::F64,
                errors: default_errs(),
                is_result: false,
            },
            "bool" => RustFnForm::FallibleWide {
                ret: WideScalarKind::Bool,
                errors: default_errs(),
                is_result: false,
            },
            "char" => RustFnForm::FallibleWide {
                ret: WideScalarKind::Char,
                errors: default_errs(),
                is_result: false,
            },
            "String" => RustFnForm::FallibleOwnedStr {
                errors: default_errs(),
                is_result: false,
            },
            "Vec" if type_last_ident(single_generic_arg(iseg)?).as_deref() == Some("u8") => {
                RustFnForm::FallibleOwnedBytes {
                    errors: default_errs(),
                    is_result: false,
                }
            }
            _ => {
                if let Some(s) = structs.get(&iname) {
                    RustFnForm::FallibleStruct {
                        def: s.clone(),
                        is_result: false,
                        errors: default_errs(),
                    }
                } else if let Some(e) = enums.get(&iname) {
                    RustFnForm::FallibleEnum {
                        def: e.clone(),
                        is_result: false,
                        errors: default_errs(),
                    }
                } else {
                    return None;
                }
            }
        };
        return Some((
            form,
            Some(ace_foreign_contract::resource::StructuredReturn::Option),
        ));
    }

    if name == "Result" {
        let (ok_ty, err_ty) = two_generic_args(seg)?;
        if type_last_ident(err_ty).as_deref() != Some("i32") {
            return None;
        }
        if is_unit_type(ok_ty) {
            return Some((
                RustFnForm::FallibleVoid {
                    is_result: true,
                    errors: default_errs(),
                },
                Some(ace_foreign_contract::resource::StructuredReturn::ResultI32),
            ));
        }
        let Type::Path(otp) = ok_ty else {
            return None;
        };
        let oseg = otp.path.segments.last()?;
        let oname = oseg.ident.to_string();
        if oname == "Box" {
            let hname = type_last_ident(single_generic_arg(oseg)?)?;
            if opaque_names.contains(&hname) {
                let def = register_handle(&hname, handles)?;
                return Some((
                    RustFnForm::FallibleTypedHandle {
                        def,
                        is_result: true,
                        errors: default_errs(),
                    },
                    Some(ace_foreign_contract::resource::StructuredReturn::ResultI32),
                ));
            }
            return None;
        }
        if impl_type.is_some_and(|t| t == oname) && opaque_names.contains(&oname) {
            let def = register_handle(&oname, handles)?;
            *box_return = true;
            return Some((
                RustFnForm::FallibleTypedHandle {
                    def,
                    is_result: true,
                    errors: default_errs(),
                },
                Some(ace_foreign_contract::resource::StructuredReturn::ResultI32),
            ));
        }
        let form = match oname.as_str() {
            "i16" => RustFnForm::FallibleWide {
                ret: WideScalarKind::I16,
                errors: default_errs(),
                is_result: true,
            },
            "u16" => RustFnForm::FallibleWide {
                ret: WideScalarKind::U16,
                errors: default_errs(),
                is_result: true,
            },
            "i32" => RustFnForm::FallibleI32 {
                errors: default_errs(),
                is_result: true,
            },
            "u32" => RustFnForm::FallibleWide {
                ret: WideScalarKind::U32,
                errors: default_errs(),
                is_result: true,
            },
            "i64" => RustFnForm::FallibleWide {
                ret: WideScalarKind::I64,
                errors: default_errs(),
                is_result: true,
            },
            "u64" => RustFnForm::FallibleWide {
                ret: WideScalarKind::U64,
                errors: default_errs(),
                is_result: true,
            },
            "f32" => RustFnForm::FallibleWide {
                ret: WideScalarKind::F32,
                errors: default_errs(),
                is_result: true,
            },
            "f64" => RustFnForm::FallibleWide {
                ret: WideScalarKind::F64,
                errors: default_errs(),
                is_result: true,
            },
            "bool" => RustFnForm::FallibleWide {
                ret: WideScalarKind::Bool,
                errors: default_errs(),
                is_result: true,
            },
            "char" => RustFnForm::FallibleWide {
                ret: WideScalarKind::Char,
                errors: default_errs(),
                is_result: true,
            },
            "String" => RustFnForm::FallibleOwnedStr {
                errors: default_errs(),
                is_result: true,
            },
            "Vec" if type_last_ident(single_generic_arg(oseg)?).as_deref() == Some("u8") => {
                RustFnForm::FallibleOwnedBytes {
                    errors: default_errs(),
                    is_result: true,
                }
            }
            _ => {
                if let Some(s) = structs.get(&oname) {
                    RustFnForm::FallibleStruct {
                        def: s.clone(),
                        is_result: true,
                        errors: default_errs(),
                    }
                } else if let Some(e) = enums.get(&oname) {
                    RustFnForm::FallibleEnum {
                        def: e.clone(),
                        is_result: true,
                        errors: default_errs(),
                    }
                } else {
                    return None;
                }
            }
        };
        return Some((
            form,
            Some(ace_foreign_contract::resource::StructuredReturn::ResultI32),
        ));
    }

    if name == "Box" {
        let hname = type_last_ident(single_generic_arg(seg)?)?;
        if opaque_names.contains(&hname) {
            let def = register_handle(&hname, handles)?;
            return Some((RustFnForm::PureTypedHandle { def }, None));
        }
        return None;
    }
    if impl_type.is_some_and(|t| t == name) && opaque_names.contains(&name) {
        let def = register_handle(&name, handles)?;
        *box_return = true;
        return Some((RustFnForm::PureTypedHandle { def }, None));
    }

    let _ = provider;
    let form = match name.as_str() {
        "i16" => RustFnForm::PureI16,
        "u16" => RustFnForm::PureU16,
        "i32" => RustFnForm::PureI32,
        "bool" => RustFnForm::PureBool,
        "u32" => RustFnForm::PureU32,
        "i64" => RustFnForm::PureI64,
        "u64" => RustFnForm::PureU64,
        "f32" => RustFnForm::PureF32,
        "f64" => RustFnForm::PureF64,
        "char" => RustFnForm::PureChar,
        "String" => RustFnForm::PureOwnedStr,
        "Vec" if type_last_ident(single_generic_arg(seg)?).as_deref() == Some("u8") => {
            RustFnForm::PureOwnedBytes
        }
        _ => {
            if let Some(s) = structs.get(&name) {
                RustFnForm::PureStruct { def: s.clone() }
            } else if let Some(e) = enums.get(&name) {
                RustFnForm::PureEnum { def: e.clone() }
            } else {
                return None;
            }
        }
    };
    Some((form, None))
}

fn build_unsafe_rust_fn(
    fn_name: &str,
    sig: &syn::Signature,
    provider: &str,
    structs: &BTreeMap<String, CStructDef>,
    enums: &BTreeMap<String, CEnumDef>,
    opaque_names: &BTreeSet<String>,
    handles: &mut BTreeMap<String, OpaqueHandleDef>,
) -> Result<UnsafeRustFnMeta, RustSkipReason> {
    let fn_name = fn_name.to_string();
    let mut params = Vec::new();
    let mut wide = false;
    let mut repr_c = false;
    let mut typed_handles = false;

    for (idx, arg) in sig.inputs.iter().enumerate() {
        let syn::FnArg::Typed(pt) = arg else {
            return Err(RustSkipReason::UnsupportedParamType("self".into()));
        };
        if let Type::Ptr(ptr) = &*pt.ty {
            let target_ty = format_syn_type(&ptr.elem);
            let ptr_kind = if ptr.mutability.is_some() {
                format!("*mut {target_ty}")
            } else {
                format!("*const {target_ty}")
            };
            wide = true;
            params.push(UnsafeRustParam {
                res: ResKind::U64,
                c_ty: "u64".into(),
                cast_to_rust: format!("p{idx} as {ptr_kind}"),
            });
            continue;
        }
        let Some(rp) = map_safe_rust_param(&pt.ty, structs, enums, opaque_names, handles, provider)
        else {
            return Err(RustSkipReason::UnsupportedParamType(format_syn_type(&pt.ty)));
        };
        let (res, c_ty, cast) = match &rp {
            RustParam::I16 => (ResKind::I32, "i32".into(), format!("p{idx} as i16")),
            RustParam::U16 => {
                wide = true;
                (ResKind::U32, "u32".into(), format!("p{idx} as u16"))
            }
            RustParam::I32 => (ResKind::I32, "i32".into(), format!("p{idx}")),
            RustParam::U32 => {
                wide = true;
                (ResKind::U32, "u32".into(), format!("p{idx}"))
            }
            RustParam::I64 => {
                wide = true;
                (ResKind::I64, "i64".into(), format!("p{idx}"))
            }
            RustParam::U64 => {
                wide = true;
                (ResKind::U64, "u64".into(), format!("p{idx}"))
            }
            RustParam::F32 => {
                wide = true;
                (ResKind::F32, "f32".into(), format!("p{idx}"))
            }
            RustParam::F64 => {
                wide = true;
                (ResKind::F64, "f64".into(), format!("p{idx}"))
            }
            RustParam::Bool => (ResKind::Bool, "u8".into(), format!("p{idx} != 0")),
            RustParam::RecVal(d) => {
                repr_c = true;
                (ResKind::RecVal(d.clone()), d.name.clone(), format!("p{idx}"))
            }
            RustParam::TypedHandle { def, consume, .. } => {
                typed_handles = true;
                let expr = if *consume {
                    format!("unsafe {{ *Box::from_raw(p{idx} as *mut {}) }}", def.name)
                } else {
                    format!("unsafe {{ &*(p{idx} as *const {}) }}", def.name)
                };
                (
                    ResKind::TypedHandle {
                        def: def.clone(),
                        consume: *consume,
                    },
                    "i64".into(),
                    expr,
                )
            }
            _ => {
                return Err(RustSkipReason::UnsupportedParamType(format_syn_type(
                    &pt.ty,
                )));
            }
        };
        params.push(UnsafeRustParam {
            res,
            c_ty,
            cast_to_rust: cast,
        });
    }

    let (ret_is_void, ret_is_raw_ptr, ret_res, ret_c_ty) = match &sig.output {
        ReturnType::Default => (true, false, ResOut::Void, "()".into()),
        ReturnType::Type(_, ty) if is_unit_type(ty) => (true, false, ResOut::Void, "()".into()),
        ReturnType::Type(_, ty) if matches!(&**ty, Type::Ptr(_)) => {
            wide = true;
            (false, true, ResOut::U64, "u64".into())
        }
        ReturnType::Type(_, ty) => match type_last_ident(ty).as_deref() {
            Some("i32") => (false, false, ResOut::I32, "i32".into()),
            Some("u32") => {
                wide = true;
                (false, false, ResOut::U32, "u32".into())
            }
            Some("i64") => {
                wide = true;
                (false, false, ResOut::I64, "i64".into())
            }
            Some("u64") => {
                wide = true;
                (false, false, ResOut::U64, "u64".into())
            }
            Some("bool") => (false, false, ResOut::Bool, "u8".into()),
            _ => {
                return Err(RustSkipReason::UnsupportedReturnType(format_syn_type(ty)));
            }
        },
    };

    Ok(UnsafeRustFnMeta {
        rust_name: fn_name.clone(),
        export: sanitize_export_name(provider, &fn_name),
        params,
        ret_is_void,
        ret_is_raw_ptr,
        ret_res,
        ret_c_ty,
        wide,
        owned_bytes: false,
        repr_c,
        typed_handles,
    })
}

fn emit_unsafe_rust_shims(out: &mut String, fns: &[UnsafeRustFnMeta]) {
    for f in fns {
        let sig_params: Vec<String> = f
            .params
            .iter()
            .enumerate()
            .map(|(i, p)| format!("p{i}: {}", p.c_ty))
            .collect();
        let args: Vec<String> = f.params.iter().map(|p| p.cast_to_rust.clone()).collect();
        let ret_decl = if f.ret_is_void {
            String::new()
        } else {
            format!(" -> {}", f.ret_c_ty)
        };
        let call = format!("unsafe {{ {}({}) }}", f.rust_name, args.join(", "));
        let body = if f.ret_is_void {
            format!("    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {call}));\n")
        } else if f.ret_is_raw_ptr {
            format!(
                "    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {call})) {{\n\
                 \x20       Ok(v) => v as usize as u64,\n\
                 \x20       Err(_) => {{ __F0_PANIC_FLAG.store(1, std::sync::atomic::Ordering::SeqCst); 0 }}\n\
                 \x20   }}\n"
            )
        } else {
            let cast_v = if f.ret_c_ty == "u8" { "v as u8" } else { "v" };
            format!(
                "    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {call})) {{\n\
                 \x20       Ok(v) => {cast_v},\n\
                 \x20       Err(_) => {{ __F0_PANIC_FLAG.store(1, std::sync::atomic::Ordering::SeqCst); Default::default() }}\n\
                 \x20   }}\n"
            )
        };
        out.push_str(&format!(
            "#[no_mangle]\npub extern \"C\" fn {}({}){ret_decl} {{\n{body}}}\n\n",
            f.export,
            sig_params.join(", ")
        ));
    }
}

fn build_empty_manual_manifest(
    manifest: &RustProviderManifest,
    target: &str,
    provider_digest: &str,
    shim_digest: &str,
) -> ManualManifest {
    let header_digest = ace_foreign_contract::blake3_hex(
        format!("{provider_digest}:{shim_digest}").as_bytes(),
    );
    ManualManifest {
        schema: MANUAL_SCHEMA_V2.into(),
        review_id: "auto-rust-provider/1".into(),
        provider: manifest.provider.clone(),
        header_digest: header_digest.clone(),
        physical_table_digest: header_digest.clone(),
        target: target.to_string(),
        profile: manifest.profile.clone(),
        callconv: ace_foreign_contract::plan::ProviderAbi::for_target(target)
            .map(ace_foreign_contract::plan::ProviderAbi::callconv)
            .unwrap_or("windows-x64")
            .into(),
        direction: "source-import".into(),
        facts: InterfaceFacts {
            format: FACTS_FORMAT.into(),
            logical: format!("rust/{}", manifest.provider),
            content_version: ace_foreign_contract::blake3_hex(
                manifest.interface_version.as_bytes(),
            ),
            source: FactsSource::Typed {
                id: format!("auto-bindgen/rust-auto/{}", manifest.provider),
            },
            functions: Vec::new(),
            effects: Vec::new(),
            capabilities: vec![SOURCE_CAP.into(), RESOURCE_CAP.into()],
        },
        declarations: Vec::new(),
    }
}

fn append_unsafe_fns_to_manual(
    manual: &mut ManualManifest,
    unsafe_fns: &[UnsafeRustFnMeta],
) -> Result<(), ImportError> {
    if !manual
        .facts
        .capabilities
        .iter()
        .any(|c| c == RESOURCE_CAP)
    {
        manual.facts.capabilities.push(RESOURCE_CAP.into());
    }
    if !manual
        .facts
        .capabilities
        .iter()
        .any(|c| c == UNSAFE_RAW_PTR_CAP)
    {
        manual.facts.capabilities.push(UNSAFE_RAW_PTR_CAP.into());
    }
    for f in unsafe_fns {
        let ret_lane = if matches!(f.ret_res, ResOut::Bool) {
            LaneKind::Bool
        } else {
            LaneKind::I32
        };
        let params: Vec<ResKind> = f.params.iter().map(|p| p.res.clone()).collect();
        manual.facts.functions.push(FnFact {
            symbol: f.export.clone(),
            form: FnForm::Pure {
                params: vec![],
                ret: ret_lane,
            },
            error_model: None,
            completion: None,
            semantic_ref: None,
            resource: Some(ResourceSig {
                format: RESOURCE_SIG_FORMAT.into(),
                params,
                form: ResourceForm::Pure {
                    ret: f.ret_res.clone(),
                },
                atomic: false,
                noescape: true,
                typed_peer: false,
                wide_scalars: f.wide || f.ret_is_void,
                owned_bytes: f.owned_bytes,
                repr_c: f.repr_c,
                typed_handles: f.typed_handles,
                structured_error: None,
                general_callbacks: false,
                typed_slices: false,
                async_completion: false,
            }),
        });
        manual.facts.effects.push(format!("pure:{}", f.export));
        manual.declarations.push(ManualDecl {
            context_symbol: None,
            source_name: f.rust_name.clone(),
            symbol: f.export.clone(),
        });
    }
    manual.validate().map_err(|e| err("rust-import.manifest", e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_unannotated_rust_crate_structs_enums_handles_results_and_skips_generics_async_unsafe() {
        let src = r#"
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Vec2 {
    pub x: i32,
    pub y: i32,
}

#[repr(i32)]
#[derive(Clone, Copy)]
pub enum Mode {
    Fast = 1,
    Exact = 2,
}

pub struct Engine {
    pub factor: i32,
}

pub fn engine_new(factor: i32) -> Box<Engine> {
    Box::new(Engine { factor })
}

pub fn engine_eval(eng: &Engine, v: Vec2, mode: Mode) -> Result<i32, i32> {
    if v.x < 0 { Err(-1) } else { Ok((v.x + v.y) * eng.factor + (mode as i32)) }
}

pub fn engine_greet(name: &str) -> String {
    format!("hi {name}")
}

pub fn generic_skip<T>(x: T) -> T { x }
pub async fn async_skip(x: i32) -> i32 { x }
pub unsafe fn raw_peek(p: *const u8) -> i32 { if p.is_null() { 0 } else { *p as i32 } }
"#;
        let cfg = RustAutoImportConfig::new("my_crate");
        let safe_out = import_rust_auto_for_crate(src, "my_crate", &cfg).expect("safe import");
        assert!(safe_out.shim_source.contains("extern crate my_crate;"));
        assert!(safe_out.shim_source.contains("use my_crate::*;"));
        assert!(safe_out.shim_source.contains("__f0_drop_Engine"));
        assert!(safe_out
            .manual
            .facts
            .capabilities
            .iter()
            .all(|c| c != UNSAFE_RAW_PTR_CAP));

        assert!(safe_out
            .report
            .skipped
            .iter()
            .any(|s| s.name == "generic_skip" && s.reason == RustSkipReason::Generic));
        assert!(safe_out
            .report
            .skipped
            .iter()
            .any(|s| s.name == "async_skip" && s.reason == RustSkipReason::AsyncFn));
        assert!(safe_out
            .report
            .skipped
            .iter()
            .any(|s| s.name == "raw_peek" && s.reason == RustSkipReason::UnsafeFn));

        assert!(safe_out
            .report
            .imported
            .iter()
            .any(|s| s.source_name == "engine_new"));
        assert!(safe_out
            .report
            .imported
            .iter()
            .any(|s| s.source_name == "engine_eval"));
        assert!(safe_out
            .report
            .imported
            .iter()
            .any(|s| s.source_name == "engine_greet"));

        // With allow_unsafe=true, raw_peek imports and manifest requires UNSAFE_RAW_PTR_CAP
        let mut unsafe_cfg = cfg.clone();
        unsafe_cfg.allow_unsafe = true;
        let unsafe_out =
            import_rust_auto_for_crate(src, "my_crate", &unsafe_cfg).expect("unsafe import");
        assert!(unsafe_out
            .manual
            .facts
            .capabilities
            .iter()
            .any(|c| c == UNSAFE_RAW_PTR_CAP));
        assert!(unsafe_out
            .report
            .imported
            .iter()
            .any(|s| s.source_name == "raw_peek" && s.safety == SafetyClass::UnsafeRawPtr));
        assert!(unsafe_out.shim_source.contains("__auto_rs_my_crate_raw_peek"));
    }

    #[test]
    fn imports_rust_impl_methods_i16_u16_and_cstr_ptr_fields() {
        let src = r#"
use std::ffi::c_char;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Vec2 {
    pub x: i16,
    pub y: u16,
    pub label: *const c_char,
}

impl Vec2 {
    pub fn make(x: i16, y: u16) -> Self {
        Self { x, y, label: std::ptr::null() }
    }
    pub fn sum_xy(&self) -> i32 {
        (self.x as i32) + (self.y as i32)
    }
    pub fn shift(&mut self, dx: i16) {
        self.x += dx;
    }
}

pub struct Accum {
    total: i32,
}

impl Accum {
    pub fn new(init: i16) -> Self {
        Self { total: init as i32 }
    }
    pub fn try_new(init: i16) -> Result<Self, i32> {
        if init < 0 { Err(-5) } else { Ok(Self { total: init as i32 }) }
    }
    pub fn add(&mut self, delta: i16) -> i16 {
        self.total += delta as i32;
        self.total as i16
    }
    pub fn read(&self) -> i32 {
        self.total
    }
    pub fn into_total(self) -> i32 {
        self.total
    }
}
"#;
        let cfg = RustAutoImportConfig::new("impl_mod");
        let out = import_rust_auto(src, &cfg).expect("rust_auto_import impl methods");
        for expected in [
            "Vec2_make",
            "Vec2_sum_xy",
            "Vec2_shift",
            "Accum_new",
            "Accum_try_new",
            "Accum_add",
            "Accum_read",
            "Accum_into_total",
        ] {
            assert!(
                out.report.imported.iter().any(|s| s.source_name == expected),
                "missing imported method `{expected}` in {:?}",
                out.report
            );
        }
        assert!(out.shim_source.contains("Accum::new("));
        assert!(out.shim_source.contains("Box::new(Accum::new("));
        assert!(out.shim_source.contains("Accum::into_total("));
        assert!(out.shim_source.contains("Vec2::sum_xy("));
    }

    #[test]
    fn plan1474_deterministic_double_generation_and_named_rejects() {
        let src = r#"
#[repr(C)]
#[derive(Clone, Copy)]
pub struct BatchRecord {
    pub id: i32,
    pub weight: i32,
}

#[repr(i32)]
#[derive(Clone, Copy)]
pub enum BatchMode {
    Sum = 1,
    Weighted = 2,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct BatchConfig {
    pub scale: i32,
    pub bias: i32,
}

impl BatchConfig {
    pub fn score_records(&self, recs: &[BatchRecord], mode: BatchMode) -> i32 {
        let mut acc = self.bias;
        for r in recs {
            acc += match mode {
                BatchMode::Sum => r.id + r.weight,
                BatchMode::Weighted => r.id * r.weight,
            };
        }
        acc * self.scale
    }
    pub fn bump_slice(&self, xs: &mut [i32], fail: i32) -> Result<i32, i32> {
        for v in xs.iter_mut() {
            *v += 1;
        }
        if fail != 0 { return Err(fail); }
        Ok(xs.iter().sum::<i32>() * self.scale)
    }
}

pub fn skipped_generic<T>(x: T) -> T { x }
pub unsafe fn skipped_unsafe(x: i32) -> i32 { x }
pub fn skipped_raw_ptr(p: *const i32) -> i32 { p as usize as i32 }
pub fn skipped_tuple(a: i32, b: i32) -> (i32, i32) { (a, b) }
"#;
        let mut cfg = RustAutoImportConfig::new("m6_bulk");
        cfg.target = ace_foreign_contract::plan::LINUX_ARM_TARGET.into();
        cfg.allow_unsafe = false;
        let out1 = import_rust_auto_for_crate(src, "m6_bulk_provider", &cfg).expect("gen 1");
        let out2 = import_rust_auto_for_crate(src, "m6_bulk_provider", &cfg).expect("gen 2");
        assert_eq!(out1.shim_source, out2.shim_source);
        assert_eq!(out1.report, out2.report);
        assert_eq!(
            serde_json::to_string(&out1.manifest).unwrap(),
            serde_json::to_string(&out2.manifest).unwrap()
        );
        assert_eq!(
            serde_json::to_string(&out1.manual).unwrap(),
            serde_json::to_string(&out2.manual).unwrap()
        );
        assert!(out1.manual.validate().is_ok());
        assert!(out1.shim_source.contains("AssertUnwindSafe"));
        assert!(out1
            .report
            .imported
            .iter()
            .any(|s| s.source_name == "BatchConfig_score_records"));
        assert!(out1
            .report
            .imported
            .iter()
            .any(|s| s.source_name == "BatchConfig_bump_slice"));
        assert!(out1.report.skipped.iter().any(|s| {
            s.name == "skipped_generic" && matches!(s.reason, RustSkipReason::Generic)
        }));
        assert!(out1.report.skipped.iter().any(|s| {
            s.name == "skipped_unsafe" && matches!(s.reason, RustSkipReason::UnsafeFn)
        }));
        assert!(out1.report.skipped.iter().any(|s| {
            s.name == "skipped_raw_ptr" && matches!(s.reason, RustSkipReason::UnsafeRawPtr(_))
        }));
        assert!(out1.report.skipped.iter().any(|s| {
            s.name == "skipped_tuple"
                && matches!(s.reason, RustSkipReason::UnsupportedReturnType(_))
        }));
    }
}
