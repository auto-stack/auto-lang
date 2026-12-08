//! PLAN-967 (AXR0 / T-12) & PLAN-1250: the A2R foreign bridge for the
//! checked scalar/text/handle `ResourceSig` domain. The generated Rust
//! consumes the SAME C-compatible shim exports every other lane uses
//! (`#[no_mangle] pub extern "C"`): one `extern "C"` declaration plus an
//! `A2xResult` wrapper per entry. Fallible statuses cross as
//! `AutoTrap::Foreign(status)`; out-of-range 64-bit/handle returns trap
//! with `AutoTrap::Overflow`. Out-of-domain shapes (`Rec`, `Callback`,
//! `OutBytes`, `BufViewI64`, `I64` params) keep `a2r.foreign-unsupported`.

use ace_a2x_core::A2xReject;
use ace_foreign_contract::manual::SourceDecl;
use ace_foreign_contract::resource::{ResKind, ResOut, ResourceForm};

enum OutMap {
    None,
    I32,
    Bool,
    I64Checked,
    U64Checked,
    Unsupported,
}

fn map_out(out: &ResOut) -> (&'static str, OutMap) {
    match out {
        ResOut::I32 => ("i32", OutMap::I32),
        ResOut::Bool => ("u8", OutMap::Bool),
        ResOut::I64 | ResOut::Handle { .. } => ("i64", OutMap::I64Checked),
        ResOut::U64 => ("u64", OutMap::U64Checked),
        ResOut::U32
        | ResOut::F32
        | ResOut::F64
        | ResOut::Char
        | ResOut::Void
        | ResOut::OwnedStr
        | ResOut::OwnedBytes
        | ResOut::RecVal(_)
        | ResOut::CEnum(_)
        | ResOut::TypedHandle(_) => ("", OutMap::Unsupported),
    }
}

/// The wrapper source for ONE foreign declaration. Out-of-domain shapes
/// keep the historical named rejection (`a2r.foreign-unsupported`).
pub fn wrapper_source(decl: &SourceDecl) -> Result<String, A2xReject> {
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

        let mut out = if decl.provider == "f0_text" {
            format!(
                "#[link(name = \"f0_text_provider\")]\nextern \"C\" {{ pub fn {symbol}(ctx: i64, port: u64, args: *const i32, argc: u8) -> i32; }}\n"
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

    let mut extern_params: Vec<String> = Vec::new();
    let mut wrapper_params: Vec<String> = Vec::new();
    let mut call_args: Vec<String> = Vec::new();

    for (i, lane) in res.params.iter().enumerate() {
        match lane {
            ResKind::ViewText => {
                extern_params.push(format!("p{i}_ptr: *const u8"));
                extern_params.push(format!("p{i}_len: u64"));
                wrapper_params.push(format!("p{i}: &str"));
                call_args.push(format!("p{i}.as_ptr()"));
                call_args.push(format!("p{i}.len() as u64"));
            }
            ResKind::I32 => {
                extern_params.push(format!("p{i}: i32"));
                wrapper_params.push(format!("p{i}: i32"));
                call_args.push(format!("p{i}"));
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
            _ => return Err(reject("a lane outside the A2R bridge domain")),
        }
    }

    let (ret_c, wrap_ret, fallible, out_c, out_map) = match &res.form {
        ResourceForm::Pure { ret } => {
            let (c_ty, map) = map_out(ret);
            if matches!(map, OutMap::Unsupported) {
                return Err(reject("a return lane outside the A2R bridge domain"));
            }
            let w_ty = if matches!(map, OutMap::Bool) { "bool" } else { "i32" };
            (c_ty, w_ty, false, "", map)
        }
        ResourceForm::Fallible { out: None, .. } => ("i32", "i32", true, "", OutMap::None),
        ResourceForm::Fallible { out: Some(out), .. } => {
            let (c_ty, map) = map_out(out);
            if matches!(map, OutMap::Unsupported) {
                return Err(reject("an out lane outside the A2R bridge domain"));
            }
            let w_ty = if matches!(map, OutMap::Bool) { "bool" } else { "i32" };
            extern_params.push(format!("out: *mut {c_ty}"));
            call_args.push("&mut out".to_string());
            ("i32", w_ty, true, c_ty, map)
        }
    };

    let symbol = &decl.function.symbol;
    let wrapper_name = format!("a2x_foreign_{}", decl.name);
    let extern_sig = extern_params.join(", ");
    let wrapper_sig = wrapper_params.join(", ");
    let call_list = call_args.join(", ");

    let mut out = if decl.provider == "f0_text" {
        format!(
            "#[link(name = \"f0_text_provider\")]\nextern \"C\" {{ pub fn {symbol}({extern_sig}) -> {ret_c}; }}\n"
        )
    } else {
        format!(
            "extern \"C\" {{ pub fn {symbol}({extern_sig}) -> {ret_c}; }}\n"
        )
    };

    if fallible {
        let body = match out_map {
            OutMap::None => format!(
                "    let status = unsafe {{ {symbol}({call_list}) }};\n    if status != 0 {{ return Err(AutoTrap::Foreign(status)); }}\n    Ok(0)"
            ),
            OutMap::I32 => format!(
                "    let mut out: {out_c} = 0;\n    let status = unsafe {{ {symbol}({call_list}) }};\n    if status != 0 {{ return Err(AutoTrap::Foreign(status)); }}\n    Ok(out)"
            ),
            OutMap::Bool => format!(
                "    let mut out: {out_c} = 0;\n    let status = unsafe {{ {symbol}({call_list}) }};\n    if status != 0 {{ return Err(AutoTrap::Foreign(status)); }}\n    Ok(out != 0)"
            ),
            OutMap::I64Checked | OutMap::U64Checked => format!(
                "    let mut out: {out_c} = 0;\n    let status = unsafe {{ {symbol}({call_list}) }};\n    if status != 0 {{ return Err(AutoTrap::Foreign(status)); }}\n    i32::try_from(out).map_err(|_| AutoTrap::Overflow)"
            ),
            OutMap::Unsupported => unreachable!(),
        };
        out.push_str(&format!(
            "pub fn {wrapper_name}({wrapper_sig}) -> A2xResult<{wrap_ret}> {{\n{body}\n}}\n"
        ));
    } else {
        let body = match out_map {
            OutMap::None => unreachable!(),
            OutMap::I32 => format!("    Ok(unsafe {{ {symbol}({call_list}) }})"),
            OutMap::Bool => format!("    Ok(unsafe {{ {symbol}({call_list}) }} != 0)"),
            OutMap::I64Checked | OutMap::U64Checked => format!(
                "    let v = unsafe {{ {symbol}({call_list}) }};\n    i32::try_from(v).map_err(|_| AutoTrap::Overflow)"
            ),
            OutMap::Unsupported => unreachable!(),
        };
        out.push_str(&format!(
            "pub fn {wrapper_name}({wrapper_sig}) -> A2xResult<{wrap_ret}> {{\n{body}\n}}\n"
        ));
    }
    Ok(out)
}

fn reject(detail: &str) -> A2xReject {
    A2xReject::new(
        "a2r.foreign-unsupported",
        format!("Rust target does not execute source foreign calls: {detail}"),
    )
}
