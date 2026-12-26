//! PLAN-967 (AXR0 / T-12), PLAN-1250, & PLAN-1310 (`FFI-3B`): the A2R foreign
//! bridge for the full resource/FFI domain (`wide_scalars`, `ViewText`,
//! `ViewBytes`, `TypedSlice`, `RawPtr`, `RecVal`, `RecPtr`, `CEnum`,
//! `TypedHandle`, `OwnedStr`, `OwnedBytes`, and `async_completion`).
//!
//! Legacy `ResKind::Rec` keeps its historical named rejection
//! (`a2r.foreign-unsupported`).

use std::collections::BTreeSet;

use ace_a2x_core::A2xReject;
use ace_foreign_contract::manual::SourceDecl;
use ace_foreign_contract::resource::{
    CFieldType, CStructDef, ResKind, ResOut, ResourceForm, ResourceSig, SliceElem,
    StructuredReturn, ViewRole,
};

/// The outer Result carries runtime traps. The inner one carries provider
/// status, including an error after writing a mutable slice shadow.
pub(crate) fn structured_i32(res: &ResourceSig) -> bool {
    !res.async_completion
        && res.structured_error == Some(StructuredReturn::ResultI32)
        && matches!(
            res.form,
            ResourceForm::Fallible {
                out: Some(ResOut::I32),
                ..
            }
        )
}

#[derive(Clone, Debug)]
enum OutKind {
    None,
    Direct,
    Bool,
    Char,
    Void,
    I64Checked,
    U64Checked,
    OwnedStr,
    OwnedBytes,
    RecVal,
}

pub(crate) fn abi_sanitize(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if c.is_ascii_alphanumeric() || c == '_' {
            out.push(c);
        } else {
            out.push('_');
        }
    }
    if out.is_empty() || out.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        format!("_{out}")
    } else {
        out
    }
}

fn cfield_rust_ty(ft: &CFieldType, abi_mod: &str) -> Result<String, A2xReject> {
    Ok(match ft {
        CFieldType::I8 => "i8".to_string(),
        CFieldType::U8 | CFieldType::Bool => "u8".to_string(),
        CFieldType::I16 => "i16".to_string(),
        CFieldType::U16 => "u16".to_string(),
        CFieldType::I32 => "i32".to_string(),
        CFieldType::U32 | CFieldType::Char => "u32".to_string(),
        CFieldType::I64 => "i64".to_string(),
        CFieldType::U64 | CFieldType::RawPtr | CFieldType::CStr => "u64".to_string(),
        CFieldType::F32 => "f32".to_string(),
        CFieldType::F64 => "f64".to_string(),
        CFieldType::CEnum { unsigned, .. } => {
            if *unsigned {
                "u32".to_string()
            } else {
                "i32".to_string()
            }
        }
        CFieldType::Struct(def) => format!("{abi_mod}::{}", abi_sanitize(&def.name)),
        CFieldType::Array { elem, len } => {
            format!("[{}; {}]", cfield_rust_ty(elem, abi_mod)?, len)
        }
    })
}

fn collect_struct_defs<'a>(
    ft: &'a CFieldType,
    seen: &mut BTreeSet<String>,
    out: &mut Vec<&'a CStructDef>,
) {
    match ft {
        CFieldType::Struct(def) => collect_struct_def(def, seen, out),
        CFieldType::Array { elem, .. } => collect_struct_defs(elem, seen, out),
        _ => {}
    }
}

fn collect_struct_def<'a>(
    def: &'a CStructDef,
    seen: &mut BTreeSet<String>,
    out: &mut Vec<&'a CStructDef>,
) {
    for (_, fty) in &def.fields {
        collect_struct_defs(fty, seen, out);
    }
    if seen.insert(def.name.clone()) {
        out.push(def);
    }
}

fn emit_abi_struct(def: &CStructDef) -> Result<String, A2xReject> {
    let sname = abi_sanitize(&def.name);
    let mut fields = Vec::with_capacity(def.fields.len());
    for (fname, fty) in &def.fields {
        let rty = cfield_rust_ty(fty, "self")?;
        fields.push(format!("    pub f_{}: {},", abi_sanitize(fname), rty));
    }
    Ok(format!(
        "#[repr(C)]\n#[derive(Clone, Copy)]\npub struct {sname} {{\n{}\n}}\n",
        fields.join("\n")
    ))
}

fn slice_elem_rust_wrap_ty(elem: &SliceElem, abi_mod: &str) -> Result<String, A2xReject> {
    Ok(match elem {
        SliceElem::I8 => "i8".to_string(),
        SliceElem::U8 => "u8".to_string(),
        SliceElem::I16 => "i32".to_string(),
        SliceElem::U16 => "u32".to_string(),
        SliceElem::I32 => "i32".to_string(),
        SliceElem::U32 => "u32".to_string(),
        SliceElem::I64 => "i64".to_string(),
        SliceElem::U64 => "u64".to_string(),
        SliceElem::F32 => "f32".to_string(),
        SliceElem::F64 => "f64".to_string(),
        SliceElem::Bool => "bool".to_string(),
        SliceElem::Char => "char".to_string(),
        SliceElem::Rec(def) => format!("{abi_mod}::{}", abi_sanitize(&def.name)),
    })
}

fn slice_elem_c_abi_ty(elem: &SliceElem, abi_mod: &str) -> Result<String, A2xReject> {
    Ok(match elem {
        SliceElem::I8 => "i8".to_string(),
        SliceElem::U8 | SliceElem::Bool => "u8".to_string(),
        SliceElem::I16 => "i16".to_string(),
        SliceElem::U16 => "u16".to_string(),
        SliceElem::I32 => "i32".to_string(),
        SliceElem::U32 | SliceElem::Char => "u32".to_string(),
        SliceElem::I64 => "i64".to_string(),
        SliceElem::U64 => "u64".to_string(),
        SliceElem::F32 => "f32".to_string(),
        SliceElem::F64 => "f64".to_string(),
        SliceElem::Rec(def) => format!("{abi_mod}::{}", abi_sanitize(&def.name)),
    })
}

fn map_out(
    out: &ResOut,
    wide_scalars: bool,
    abi_mod: &str,
) -> Result<(String, String, OutKind), A2xReject> {
    Ok(match out {
        ResOut::I32 => ("i32".into(), "i32".into(), OutKind::Direct),
        ResOut::Bool => ("u8".into(), "bool".into(), OutKind::Bool),
        ResOut::I64 | ResOut::Handle { .. } => {
            if wide_scalars {
                ("i64".into(), "i64".into(), OutKind::Direct)
            } else {
                ("i64".into(), "i32".into(), OutKind::I64Checked)
            }
        }
        ResOut::U64 => {
            if wide_scalars {
                ("u64".into(), "u64".into(), OutKind::Direct)
            } else {
                ("u64".into(), "i32".into(), OutKind::U64Checked)
            }
        }
        ResOut::U32 if wide_scalars => ("u32".into(), "u32".into(), OutKind::Direct),
        ResOut::F32 if wide_scalars => ("f32".into(), "f32".into(), OutKind::Direct),
        ResOut::F64 if wide_scalars => ("f64".into(), "f64".into(), OutKind::Direct),
        ResOut::Char if wide_scalars => ("u32".into(), "char".into(), OutKind::Char),
        ResOut::Void if wide_scalars => ("()".into(), "()".into(), OutKind::Void),
        ResOut::TypedHandle(_) => ("i64".into(), "i64".into(), OutKind::Direct),
        ResOut::CEnum(def) => {
            let t = if def.unsigned { "u32" } else { "i32" };
            (t.into(), t.into(), OutKind::Direct)
        }
        ResOut::RecVal(def) => {
            let ty = format!("{abi_mod}::{}", abi_sanitize(&def.name));
            (ty.clone(), ty, OutKind::RecVal)
        }
        ResOut::OwnedStr => (
            format!("{abi_mod}::AceOwnedBuf"),
            "A2xStr".into(),
            OutKind::OwnedStr,
        ),
        ResOut::OwnedBytes => (
            format!("{abi_mod}::AceOwnedBuf"),
            "A2xList<u8>".into(),
            OutKind::OwnedBytes,
        ),
        _ => return Err(reject("an out/return lane outside the A2R bridge domain")),
    })
}

/// The wrapper source for ONE foreign declaration. `ResKind::Rec` keeps its
/// historical named rejection (`a2r.foreign-unsupported`).
pub fn wrapper_source(decl: &SourceDecl) -> Result<String, A2xReject> {
    wrapper_source_with_link(
        decl,
        (decl.provider == "f0_text").then_some("f0_text_provider"),
    )
}

pub(crate) fn wrapper_source_with_link(
    decl: &SourceDecl,
    link_name: Option<&str>,
) -> Result<String, A2xReject> {
    let Some(res) = decl.resource() else {
        return Err(reject("the entry has no resource signature"));
    };

    if decl.is_event() {
        let shape_ok = (1..=4).contains(&res.params.len())
            && res.params.iter().all(|p| matches!(p, ResKind::I32))
            && matches!(res.form, ResourceForm::Pure { ret: ResOut::I32 });
        if !shape_ok {
            return Err(reject("event entry is outside the A2R event bridge domain"));
        }

        let mut wrapper_params: Vec<String> = Vec::with_capacity(res.params.len());
        let mut arg_names: Vec<String> = Vec::with_capacity(res.params.len());
        for i in 0..res.params.len() {
            wrapper_params.push(format!("p{i}: i32"));
            arg_names.push(format!("p{i}"));
        }

        let symbol = &decl.function.symbol;
        let wrapper_name = format!("a2x_foreign_{}", decl.name);
        let wrapper_sig = wrapper_params.join(", ");
        let arg_list = arg_names.join(", ");
        let is_unit = decl.is_event_unit();

        let mut out = if let Some(link_name) = link_name {
            format!(
                "#[link(name = \"{link_name}\")]\nextern \"C\" {{ pub fn {symbol}(ctx: i64, port: u64, args: *const i32, argc: u8) -> i32; }}\n"
            )
        } else {
            format!(
                "extern \"C\" {{ pub fn {symbol}(ctx: i64, port: u64, args: *const i32, argc: u8) -> i32; }}\n"
            )
        };
        out.push_str(&format!(
            "pub fn {wrapper_name}({wrapper_sig}) -> A2xResult<i32> {{\n    let args = [{arg_list}];\n    Ok(a2x_sched_event_start({symbol}, &args, {is_unit}))\n}}\n"
        ));
        return Ok(out);
    }

    let abi_mod = format!("a2x_abi_{}", abi_sanitize(&decl.name));
    let mut seen_structs = BTreeSet::new();
    let mut struct_defs: Vec<&CStructDef> = Vec::new();
    let mut needs_owned_buf = false;

    for lane in &res.params {
        match lane {
            ResKind::RecVal(def) | ResKind::RecPtr { def, .. } => {
                collect_struct_def(def, &mut seen_structs, &mut struct_defs);
            }
            ResKind::TypedSlice {
                elem: SliceElem::Rec(def),
                ..
            } => {
                collect_struct_def(def, &mut seen_structs, &mut struct_defs);
            }
            _ => {}
        }
    }
    match &res.form {
        ResourceForm::Pure { ret } => match ret {
            ResOut::RecVal(def) => collect_struct_def(def, &mut seen_structs, &mut struct_defs),
            ResOut::OwnedStr | ResOut::OwnedBytes => needs_owned_buf = true,
            _ => {}
        },
        ResourceForm::Fallible { out: Some(out), .. } => match out {
            ResOut::RecVal(def) => collect_struct_def(def, &mut seen_structs, &mut struct_defs),
            ResOut::OwnedStr | ResOut::OwnedBytes => needs_owned_buf = true,
            _ => {}
        },
        ResourceForm::Fallible { out: None, .. } => {}
    }

    let mut extern_params: Vec<String> = Vec::new();
    let mut wrapper_params: Vec<String> = Vec::new();
    let mut pre_stmts: Vec<String> = Vec::new();
    let mut call_args: Vec<String> = Vec::new();
    let mut post_commit_stmts: Vec<String> = Vec::new();

    if let ResourceForm::Fallible { ctx: Some(_), .. } = &res.form {
        extern_params.push("ctx_ptr: *mut core::ffi::c_void".to_string());
        call_args.push("core::ptr::null_mut()".to_string());
    }

    for (i, lane) in res.params.iter().enumerate() {
        match lane {
            ResKind::ViewText => {
                extern_params.push(format!("p{i}_ptr: *const u8"));
                extern_params.push(format!("p{i}_len: u64"));
                wrapper_params.push(format!("p{i}: &str"));
                call_args.push(format!("p{i}.as_ptr()"));
                call_args.push(format!("p{i}.len() as u64"));
            }
            ResKind::ViewBytes => {
                extern_params.push(format!("p{i}_ptr: *const u8"));
                extern_params.push(format!("p{i}_len: u64"));
                wrapper_params.push(format!("p{i}: &[u8]"));
                call_args.push(format!("p{i}.as_ptr()"));
                call_args.push(format!("p{i}.len() as u64"));
            }
            ResKind::I32 => {
                extern_params.push(format!("p{i}: i32"));
                wrapper_params.push(format!("p{i}: i32"));
                call_args.push(format!("p{i}"));
            }
            ResKind::U32 => {
                extern_params.push(format!("p{i}: u32"));
                wrapper_params.push(format!("p{i}: u32"));
                call_args.push(format!("p{i}"));
            }
            ResKind::I64 => {
                extern_params.push(format!("p{i}: i64"));
                wrapper_params.push(format!("p{i}: i64"));
                call_args.push(format!("p{i}"));
            }
            ResKind::U64 => {
                extern_params.push(format!("p{i}: u64"));
                wrapper_params.push(format!("p{i}: u64"));
                call_args.push(format!("p{i}"));
            }
            ResKind::F32 => {
                extern_params.push(format!("p{i}: f32"));
                wrapper_params.push(format!("p{i}: f32"));
                call_args.push(format!("p{i}"));
            }
            ResKind::F64 => {
                extern_params.push(format!("p{i}: f64"));
                wrapper_params.push(format!("p{i}: f64"));
                call_args.push(format!("p{i}"));
            }
            ResKind::Char => {
                extern_params.push(format!("p{i}: u32"));
                wrapper_params.push(format!("p{i}: char"));
                call_args.push(format!("p{i} as u32"));
            }
            ResKind::Bool => {
                extern_params.push(format!("p{i}: u8"));
                wrapper_params.push(format!("p{i}: bool"));
                call_args.push(format!("if p{i} {{ 1u8 }} else {{ 0u8 }}"));
            }
            ResKind::Handle { .. } => {
                extern_params.push(format!("p{i}: i64"));
                wrapper_params.push(format!("p{i}: i32"));
                call_args.push(format!("p{i} as i64"));
            }
            ResKind::TypedHandle { .. } => {
                extern_params.push(format!("p{i}: i64"));
                wrapper_params.push(format!("p{i}: i64"));
                call_args.push(format!("p{i}"));
            }
            ResKind::CEnum(def) => {
                let ct = if def.unsigned { "u32" } else { "i32" };
                extern_params.push(format!("p{i}: {ct}"));
                wrapper_params.push(format!("p{i}: {ct}"));
                call_args.push(format!("p{i}"));
            }
            ResKind::RawPtr { mutable, .. } => {
                let ptr_ty = if *mutable {
                    "*mut core::ffi::c_void"
                } else {
                    "*const core::ffi::c_void"
                };
                extern_params.push(format!("p{i}: {ptr_ty}"));
                wrapper_params.push(format!("p{i}: u64"));
                call_args.push(format!("p{i} as usize as {ptr_ty}"));
            }
            ResKind::RecVal(def) => {
                let rty = format!("{abi_mod}::{}", abi_sanitize(&def.name));
                extern_params.push(format!("p{i}: {rty}"));
                wrapper_params.push(format!("p{i}: {rty}"));
                call_args.push(format!("p{i}"));
            }
            ResKind::RecPtr { def, role } => {
                let rty = format!("{abi_mod}::{}", abi_sanitize(&def.name));
                match role {
                    ViewRole::Const => {
                        extern_params.push(format!("p{i}: *const {rty}"));
                        wrapper_params.push(format!("p{i}: &{rty}"));
                        call_args.push(format!("p{i} as *const {rty}"));
                    }
                    ViewRole::Mut | ViewRole::Out => {
                        extern_params.push(format!("p{i}: *mut {rty}"));
                        wrapper_params.push(format!("p{i}: &mut {rty}"));
                        pre_stmts.push(format!("    let mut sh_{i}: {rty} = *p{i};"));
                        call_args.push(format!("&mut sh_{i} as *mut {rty}"));
                        post_commit_stmts.push(format!("    *p{i} = sh_{i};"));
                    }
                }
            }
            ResKind::TypedSlice { elem, role } => {
                let wrap_ty = slice_elem_rust_wrap_ty(elem, &abi_mod)?;
                let c_ty = slice_elem_c_abi_ty(elem, &abi_mod)?;
                match role {
                    ViewRole::Const => {
                        extern_params.push(format!("p{i}_ptr: *const {c_ty}"));
                        extern_params.push(format!("p{i}_len: u64"));
                        wrapper_params.push(format!("p{i}: &[{wrap_ty}]"));
                        match elem {
                            SliceElem::Bool => {
                                pre_stmts.push(format!(
                                    "    let sh_{i}: Vec<u8> = p{i}.iter().map(|&b| if b {{ 1u8 }} else {{ 0u8 }}).collect();"
                                ));
                                call_args.push(format!(
                                    "if sh_{i}.is_empty() {{ core::ptr::null() }} else {{ sh_{i}.as_ptr() }}"
                                ));
                                call_args.push(format!("sh_{i}.len() as u64"));
                            }
                            SliceElem::Char => {
                                pre_stmts.push(format!(
                                    "    let sh_{i}: Vec<u32> = p{i}.iter().map(|&c| c as u32).collect();"
                                ));
                                call_args.push(format!(
                                    "if sh_{i}.is_empty() {{ core::ptr::null() }} else {{ sh_{i}.as_ptr() }}"
                                ));
                                call_args.push(format!("sh_{i}.len() as u64"));
                            }
                            SliceElem::I16 => {
                                pre_stmts.push(format!(
                                    "    let sh_{i}: Vec<i16> = p{i}.iter().map(|&v| v as i16).collect();"
                                ));
                                call_args.push(format!(
                                    "if sh_{i}.is_empty() {{ core::ptr::null() }} else {{ sh_{i}.as_ptr() }}"
                                ));
                                call_args.push(format!("sh_{i}.len() as u64"));
                            }
                            SliceElem::U16 => {
                                pre_stmts.push(format!(
                                    "    let sh_{i}: Vec<u16> = p{i}.iter().map(|&v| v as u16).collect();"
                                ));
                                call_args.push(format!(
                                    "if sh_{i}.is_empty() {{ core::ptr::null() }} else {{ sh_{i}.as_ptr() }}"
                                ));
                                call_args.push(format!("sh_{i}.len() as u64"));
                            }
                            _ => {
                                call_args.push(format!(
                                    "if p{i}.is_empty() {{ core::ptr::null() }} else {{ p{i}.as_ptr() }}"
                                ));
                                call_args.push(format!("p{i}.len() as u64"));
                            }
                        }
                    }
                    ViewRole::Mut | ViewRole::Out => {
                        extern_params.push(format!("p{i}_ptr: *mut {c_ty}"));
                        extern_params.push(format!("p{i}_len: u64"));
                        wrapper_params.push(format!("p{i}: &mut [{wrap_ty}]"));
                        match elem {
                            SliceElem::Bool => {
                                pre_stmts.push(format!(
                                    "    let mut sh_{i}: Vec<u8> = p{i}.iter().map(|&b| if b {{ 1u8 }} else {{ 0u8 }}).collect();"
                                ));
                                post_commit_stmts.push(format!(
                                    "    for (d, s) in p{i}.iter_mut().zip(sh_{i}.iter()) {{ *d = *s != 0; }}"
                                ));
                            }
                            SliceElem::Char => {
                                pre_stmts.push(format!(
                                    "    let mut sh_{i}: Vec<u32> = p{i}.iter().map(|&c| c as u32).collect();"
                                ));
                                post_commit_stmts.push(format!(
                                    "    for &s in &sh_{i} {{ if char::from_u32(s).is_none() {{ return Err(AutoTrap::Foreign(-2)); }} }}\n    for (d, &s) in p{i}.iter_mut().zip(sh_{i}.iter()) {{ *d = char::from_u32(s).unwrap(); }}"
                                ));
                            }
                            SliceElem::I16 => {
                                pre_stmts.push(format!(
                                    "    let mut sh_{i}: Vec<i16> = p{i}.iter().map(|&v| v as i16).collect();"
                                ));
                                post_commit_stmts.push(format!(
                                    "    for (d, &s) in p{i}.iter_mut().zip(sh_{i}.iter()) {{ *d = s as i32; }}"
                                ));
                            }
                            SliceElem::U16 => {
                                pre_stmts.push(format!(
                                    "    let mut sh_{i}: Vec<u16> = p{i}.iter().map(|&v| v as u16).collect();"
                                ));
                                post_commit_stmts.push(format!(
                                    "    for (d, &s) in p{i}.iter_mut().zip(sh_{i}.iter()) {{ *d = s as u32; }}"
                                ));
                            }
                            _ => {
                                pre_stmts.push(format!("    let mut sh_{i}: Vec<{c_ty}> = p{i}.to_vec();"));
                                post_commit_stmts.push(format!("    p{i}.copy_from_slice(&sh_{i});"));
                            }
                        }
                        call_args.push(format!(
                            "if sh_{i}.is_empty() {{ core::ptr::null_mut() }} else {{ sh_{i}.as_mut_ptr() }}"
                        ));
                        call_args.push(format!("sh_{i}.len() as u64"));
                    }
                }
            }
            _ => return Err(reject("a lane outside the A2R bridge domain")),
        }
    }

    let (ret_c, wrap_ret, fallible, out_c, out_map, needs_out_ptr) = match &res.form {
        ResourceForm::Pure { ret } => {
            let (c_ty, w_ty, kind) = map_out(ret, res.wide_scalars, &abi_mod)?;
            if matches!(kind, OutKind::OwnedStr | OutKind::OwnedBytes) && !res.async_completion {
                extern_params.push(format!("out: *mut {abi_mod}::AceOwnedBuf"));
                call_args.push("&mut out".to_string());
                ("()".to_string(), w_ty, false, c_ty, kind, true)
            } else {
                (c_ty, w_ty, false, String::new(), kind, false)
            }
        }
        ResourceForm::Fallible { out: None, .. } => {
            ("i32".into(), "i32".into(), true, String::new(), OutKind::None, false)
        }
        ResourceForm::Fallible { out: Some(out), .. } => {
            let (c_ty, w_ty, kind) = map_out(out, res.wide_scalars, &abi_mod)?;
            if !res.async_completion {
                extern_params.push(format!("out: *mut {c_ty}"));
                call_args.push("&mut out".to_string());
            }
            ("i32".into(), w_ty, true, c_ty, kind, !res.async_completion)
        }
    };

    let symbol = &decl.function.symbol;
    let wrapper_name = format!("a2x_foreign_{}", decl.name);

    let mut out = String::new();
    if !struct_defs.is_empty() || needs_owned_buf {
        out.push_str(&format!("pub mod {abi_mod} {{\n"));
        for def in &struct_defs {
            out.push_str(&emit_abi_struct(def)?);
        }
        if needs_owned_buf {
            out.push_str(
                "#[repr(C)]\n#[derive(Clone, Copy)]\npub struct AceOwnedBuf {\n    pub ptr: *mut u8,\n    pub len: u64,\n    pub cap: u64,\n    pub drop_fn: Option<unsafe extern \"C\" fn(*mut u8, u64, u64)>,\n}\n",
            );
        }
        out.push_str("}\n");
    }

    let extern_ret = if res.async_completion {
        extern_params.push("done: extern \"C\" fn(u64, i32, i64)".to_string());
        extern_params.push("ctx: u64".to_string());
        extern_params.push("cancel_flag: *const u8".to_string());
        "i32".to_string()
    } else {
        ret_c
    };

    let extern_sig = extern_params.join(", ");
    let wrapper_sig = wrapper_params.join(", ");

    if let Some(link_name) = link_name {
        out.push_str(&format!(
            "#[link(name = \"{link_name}\")]\nextern \"C\" {{ pub fn {symbol}({extern_sig}) -> {extern_ret}; }}\n"
        ));
    } else {
        out.push_str(&format!(
            "extern \"C\" {{ pub fn {symbol}({extern_sig}) -> {extern_ret}; }}\n"
        ));
    }

    let mut body = String::new();
    for s in &pre_stmts {
        body.push_str(s);
        body.push('\n');
    }

    if res.async_completion {
        let mut async_args = call_args.clone();
        async_args.push("done_cb".to_string());
        async_args.push("ctx_ptr".to_string());
        async_args.push("cancel_ptr".to_string());
        let call_list = async_args.join(", ");
        body.push_str(&format!(
            "    type State = (std::sync::Mutex<Option<(i32, i64)>>, std::sync::Condvar, std::sync::atomic::AtomicU8);\n\
             \x20   extern \"C\" fn done_cb(ctx: u64, status: i32, val: i64) {{\n\
             \x20       let arc = unsafe {{ std::sync::Arc::from_raw(ctx as usize as *const State) }};\n\
             \x20       let mut g = arc.0.lock().unwrap();\n\
             \x20       *g = Some((status, val));\n\
             \x20       arc.1.notify_all();\n\
             \x20   }}\n\
             \x20   let state = std::sync::Arc::new((\n\
             \x20       std::sync::Mutex::new(None::<(i32, i64)>),\n\
             \x20       std::sync::Condvar::new(),\n\
             \x20       std::sync::atomic::AtomicU8::new(0),\n\
             \x20   ));\n\
             \x20   let ctx_ptr = std::sync::Arc::into_raw(state.clone()) as usize as u64;\n\
             \x20   let cancel_ptr = &state.2 as *const std::sync::atomic::AtomicU8 as *const u8;\n\
             \x20   let submit = unsafe {{ {symbol}({call_list}) }};\n\
             \x20   if submit != 0 {{\n\
             \x20       unsafe {{ drop(std::sync::Arc::from_raw(ctx_ptr as usize as *const State)); }}\n\
             \x20       return Err(AutoTrap::Foreign(submit));\n\
             \x20   }}\n\
             \x20   let (astatus, aval) = {{\n\
             \x20       let mut g = state.0.lock().unwrap();\n\
             \x20       while g.is_none() {{ g = state.1.wait(g).unwrap(); }}\n\
             \x20       g.unwrap()\n\
             \x20   }};\n\
             \x20   if astatus != 0 {{ return Err(AutoTrap::Foreign(astatus)); }}\n"
        ));
        for s in &post_commit_stmts {
            body.push_str(s);
            body.push('\n');
        }
        let ret_expr = match &out_map {
            OutKind::None => "Ok(0)".to_string(),
            OutKind::Void => "Ok(())".to_string(),
            OutKind::Bool => "Ok(aval != 0)".to_string(),
            OutKind::Char => "char::from_u32(aval as u32).ok_or(AutoTrap::Overflow)".to_string(),
            OutKind::I64Checked => "i32::try_from(aval).map_err(|_| AutoTrap::Overflow)".to_string(),
            OutKind::U64Checked => "i32::try_from(aval as u64).map_err(|_| AutoTrap::Overflow)".to_string(),
            OutKind::Direct => match wrap_ret.as_str() {
                "i32" => "Ok(aval as i32)".to_string(),
                "u32" => "Ok(aval as u32)".to_string(),
                "i64" => "Ok(aval)".to_string(),
                "u64" => "Ok(aval as u64)".to_string(),
                "f32" => "Ok(f32::from_bits(aval as u32))".to_string(),
                "f64" => "Ok(f64::from_bits(aval as u64))".to_string(),
                _ => "Ok(aval as i32)".to_string(),
            },
            _ => return Err(reject("async completion does not decode aggregate out")),
        };
        body.push_str(&format!("    {ret_expr}"));
    } else if fallible {
        let call_list = call_args.join(", ");
        let owned_buf_guard = if matches!(out_map, OutKind::OwnedStr | OutKind::OwnedBytes) {
            format!(
                "    let mut out = {abi_mod}::AceOwnedBuf {{ ptr: core::ptr::null_mut(), len: 0, cap: 0, drop_fn: None }};\n\
                 \x20   let status = unsafe {{ {symbol}({call_list}) }};\n\
                 \x20   struct BufGuard({abi_mod}::AceOwnedBuf);\n\
                 \x20   impl Drop for BufGuard {{\n\
                 \x20       fn drop(&mut self) {{\n\
                 \x20           if let Some(df) = self.0.drop_fn.take() {{\n\
                 \x20               unsafe {{ df(self.0.ptr, self.0.len, self.0.cap) }};\n\
                 \x20           }}\n\
                 \x20       }}\n\
                 \x20   }}\n\
                 \x20   let _guard = BufGuard(out);\n\
                 \x20   if status != 0 {{ return Err(AutoTrap::Foreign(status)); }}\n"
            )
        } else if needs_out_ptr {
            let on_error = if structured_i32(res) {
                "Ok(Err(status))"
            } else {
                "Err(AutoTrap::Foreign(status))"
            };
            format!(
                "    let mut out: {out_c} = unsafe {{ core::mem::zeroed() }};\n\
                 \x20   let status = unsafe {{ {symbol}({call_list}) }};\n\
                 \x20   if status != 0 {{ return {on_error}; }}\n"
            )
        } else {
            format!(
                "    let status = unsafe {{ {symbol}({call_list}) }};\n\
                 \x20   if status != 0 {{ return Err(AutoTrap::Foreign(status)); }}\n"
            )
        };
        body.push_str(&owned_buf_guard);
        for s in &post_commit_stmts {
            body.push_str(s);
            body.push('\n');
        }
        let ret_expr = match &out_map {
            OutKind::None => "Ok(0)".to_string(),
            OutKind::Void => "Ok(())".to_string(),
            OutKind::Direct if structured_i32(res) => "Ok(Ok(out))".to_string(),
            OutKind::Direct | OutKind::RecVal => "Ok(out)".to_string(),
            OutKind::Bool => "Ok(out != 0)".to_string(),
            OutKind::Char => "char::from_u32(out).ok_or(AutoTrap::Overflow)".to_string(),
            OutKind::I64Checked | OutKind::U64Checked => {
                "i32::try_from(out).map_err(|_| AutoTrap::Overflow)".to_string()
            }
            OutKind::OwnedStr => {
                "let slice = if out.ptr.is_null() || out.len == 0 { &[][..] } else { unsafe { core::slice::from_raw_parts(out.ptr, out.len as usize) } };\n    let s = core::str::from_utf8(slice).map_err(|_| AutoTrap::Foreign(-2))?;\n    a2x_str_to_owned(s)".to_string()
            }
            OutKind::OwnedBytes => {
                "let slice = if out.ptr.is_null() || out.len == 0 { &[][..] } else { unsafe { core::slice::from_raw_parts(out.ptr, out.len as usize) } };\n    a2x_coll_list_from_vec(slice.to_vec())".to_string()
            }
        };
        body.push_str(&format!("    {ret_expr}"));
    } else {
        let call_list = call_args.join(", ");
        if matches!(out_map, OutKind::OwnedStr | OutKind::OwnedBytes) {
            body.push_str(&format!(
                "    let mut out = {abi_mod}::AceOwnedBuf {{ ptr: core::ptr::null_mut(), len: 0, cap: 0, drop_fn: None }};\n\
                 \x20   unsafe {{ {symbol}({call_list}) }};\n\
                 \x20   struct BufGuard({abi_mod}::AceOwnedBuf);\n\
                 \x20   impl Drop for BufGuard {{\n\
                 \x20       fn drop(&mut self) {{\n\
                 \x20           if let Some(df) = self.0.drop_fn.take() {{\n\
                 \x20               unsafe {{ df(self.0.ptr, self.0.len, self.0.cap) }};\n\
                 \x20           }}\n\
                 \x20       }}\n\
                 \x20   }}\n\
                 \x20   let _guard = BufGuard(out);\n"
            ));
            for s in &post_commit_stmts {
                body.push_str(s);
                body.push('\n');
            }
            if matches!(out_map, OutKind::OwnedStr) {
                body.push_str(
                    "    let slice = if out.ptr.is_null() || out.len == 0 { &[][..] } else { unsafe { core::slice::from_raw_parts(out.ptr, out.len as usize) } };\n    let s = core::str::from_utf8(slice).map_err(|_| AutoTrap::Foreign(-2))?;\n    a2x_str_to_owned(s)",
                );
            } else {
                body.push_str(
                    "    let slice = if out.ptr.is_null() || out.len == 0 { &[][..] } else { unsafe { core::slice::from_raw_parts(out.ptr, out.len as usize) } };\n    a2x_coll_list_from_vec(slice.to_vec())",
                );
            }
        } else if matches!(out_map, OutKind::Void) {
            body.push_str(&format!("    unsafe {{ {symbol}({call_list}) }};\n"));
            for s in &post_commit_stmts {
                body.push_str(s);
                body.push('\n');
            }
            body.push_str("    Ok(())");
        } else {
            body.push_str(&format!(
                "    let v = unsafe {{ {symbol}({call_list}) }};\n"
            ));
            for s in &post_commit_stmts {
                body.push_str(s);
                body.push('\n');
            }
            let ret_expr = match &out_map {
                OutKind::None | OutKind::Void => unreachable!(),
                OutKind::Direct | OutKind::RecVal => "Ok(v)".to_string(),
                OutKind::Bool => "Ok(v != 0)".to_string(),
                OutKind::Char => "char::from_u32(v).ok_or(AutoTrap::Overflow)".to_string(),
                OutKind::I64Checked | OutKind::U64Checked => {
                    "i32::try_from(v).map_err(|_| AutoTrap::Overflow)".to_string()
                }
                OutKind::OwnedStr | OutKind::OwnedBytes => unreachable!(),
            };
            body.push_str(&format!("    {ret_expr}"));
        }
    }

    let wrap_ret = if structured_i32(res) {
        "core::result::Result<i32, i32>".to_string()
    } else {
        wrap_ret
    };
    out.push_str(&format!(
        "pub fn {wrapper_name}({wrapper_sig}) -> A2xResult<{wrap_ret}> {{\n{body}\n}}\n"
    ));
    Ok(out)
}

fn reject(detail: &str) -> A2xReject {
    A2xReject::new(
        "a2r.foreign-unsupported",
        format!("Rust target does not execute source foreign calls: {detail}"),
    )
}
