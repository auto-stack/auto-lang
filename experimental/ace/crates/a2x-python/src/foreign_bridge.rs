//! PLAN-967 (T-12 / A2PY ctypes leg) & PLAN-1250: the Python foreign
//! bridge for the checked scalar/text/handle `ResourceSig` domain.
//! Loads each provider DLL dynamically (`<provider>_provider.dll` or
//! `<provider>.dll` staged in the fileset directory) via `ctypes.CDLL`,
//! preserving exact parameter order, multi-`ViewText`, 0-arg calls,
//! checked 32-bit signed returns for `I64`/`U64`/`Handle`, and
//! `a2py.foreign-authority` rejections for out-of-domain shapes.

use ace_a2x_core::A2xReject;
use ace_foreign_contract::manual::SourceDecl;
use ace_foreign_contract::resource::{ResKind, ResOut, ResourceForm};

/// The bridge source for ALL foreign declarations of a view. Empty when
/// the view carries none.
pub fn bridge_source(view: &ace_a2x_core::SemanticView<'_>) -> Result<String, A2xReject> {
    let mut out = String::new();
    let mut count = 0usize;
    for decl in view.foreign_declarations() {
        // PLAN-1107 T-03: the py lane's operations are native Python — they
        // never ride the ctypes provider bridge.
        if decl.provider == ace_core::py_ops::PY_PROVIDER {
            continue;
        }
        out.push_str(&wrapper_source(decl)?);
        count += 1;
    }
    if count > 0 {
        let header = concat!(
            "# PLAN-967 / PLAN-1250 (A2PY ctypes leg): generated foreign bridge —\n",
            "# loads the checked provider DLL from the fileset directory.\n",
            "import ctypes as _a2x_ct\n",
            "import ctypes.wintypes as _a2x_wt\n",
            "from ctypes import c_char_p, c_uint64, c_int64, c_int, c_bool, c_uint8, POINTER, byref\n",
            "import os as _a2x_os\n",
            "\n",
            "_A2X_FOREIGN_DIR = _a2x_os.path.dirname(_a2x_os.path.abspath(__file__))\n",
            "_A2X_F0_DLLS = {}\n",
            "\n",
            "def _a2x_load_foreign_dll(provider):\n",
            "    if provider in _A2X_F0_DLLS:\n",
            "        return _A2X_F0_DLLS[provider]\n",
            "    for _cand in (f\"{provider}_provider.dll\", f\"{provider}.dll\", \"f0_text_provider.dll\"):\n",
            "        _path = _a2x_os.path.join(_A2X_FOREIGN_DIR, _cand)\n",
            "        if _a2x_os.path.isfile(_path):\n",
            "            _dll = _a2x_ct.CDLL(_path)\n",
            "            _A2X_F0_DLLS[provider] = _dll\n",
            "            return _dll\n",
            "    raise RuntimeError(f\"a2py foreign: provider DLL missing for {provider}\")\n",
            "\n",
            "def _a2x_checked_i32(v):\n",
            "    if v < -2147483648 or v > 2147483647:\n",
            "        raise OverflowError(\"foreign return overflows i32\")\n",
            "    return int(v)\n",
            "\n",
            "class A2xForeignStatus(Exception):\n",
            "    \"\"\"A foreign fallible status (PLAN-967): the error-model table names it.\"\"\"\n",
            "    def __init__(self, status):\n",
            "        super().__init__(f\"foreign.status={status}\")\n",
            "        self.status = status\n",
            "\n",
        );
        out.insert_str(0, header);
    }
    Ok(out)
}

#[derive(Clone, Copy)]
enum PyOutMap {
    None,
    I32,
    Bool,
    CheckedI32,
    Unsupported,
}

fn py_out(out: &ResOut) -> (&'static str, PyOutMap) {
    match out {
        ResOut::I32 => ("c_int", PyOutMap::I32),
        ResOut::Bool => ("c_uint8", PyOutMap::Bool),
        ResOut::I64 | ResOut::Handle { .. } => ("c_int64", PyOutMap::CheckedI32),
        ResOut::U64 => ("c_uint64", PyOutMap::CheckedI32),
        ResOut::U32
        | ResOut::F32
        | ResOut::F64
        | ResOut::Char
        | ResOut::Void
        | ResOut::OwnedStr
        | ResOut::OwnedBytes
        | ResOut::RecVal(_)
        | ResOut::CEnum(_)
        | ResOut::TypedHandle(_) => ("", PyOutMap::Unsupported),
    }
}

/// The wrapper for ONE declaration; out-of-domain shapes keep the named
/// rejection (`a2py.foreign-authority`).
pub fn wrapper_source(decl: &SourceDecl) -> Result<String, A2xReject> {
    let Some(res) = decl.resource() else {
        return Err(reject("the entry has no resource signature"));
    };

    let mut argtypes: Vec<String> = Vec::new();
    let mut params: Vec<String> = Vec::new();
    let mut prep_lines: Vec<String> = Vec::new();
    let mut call_args: Vec<String> = Vec::new();

    for (i, lane) in res.params.iter().enumerate() {
        match lane {
            ResKind::ViewText => {
                argtypes.push("c_char_p".to_string());
                argtypes.push("c_uint64".to_string());
                params.push(format!("p{i}"));
                prep_lines.push(format!(
                    "    _b{i} = p{i}.encode(\"utf-8\") if isinstance(p{i}, str) else bytes(p{i})"
                ));
                call_args.push(format!("_b{i}"));
                call_args.push(format!("len(_b{i})"));
            }
            ResKind::I32 => {
                argtypes.push("c_int".to_string());
                params.push(format!("p{i}"));
                call_args.push(format!("int(p{i})"));
            }
            ResKind::Bool => {
                argtypes.push("c_bool".to_string());
                params.push(format!("p{i}"));
                call_args.push(format!("bool(p{i})"));
            }
            ResKind::Handle { .. } => {
                argtypes.push("c_int64".to_string());
                params.push(format!("p{i}"));
                call_args.push(format!("int(p{i})"));
            }
            _ => return Err(reject("a lane outside the A2PY bridge domain")),
        }
    }

    let (ret_c, fallible, out_c, out_map) = match &res.form {
        ResourceForm::Pure { ret } => {
            let (c_ty, map) = py_out(ret);
            if matches!(map, PyOutMap::Unsupported) {
                return Err(reject("a return lane outside the A2PY bridge domain"));
            }
            (c_ty, false, "", map)
        }
        ResourceForm::Fallible { out: None, .. } => ("c_int", true, "", PyOutMap::None),
        ResourceForm::Fallible { out: Some(out), .. } => {
            let (c_ty, map) = py_out(out);
            if matches!(map, PyOutMap::Unsupported) {
                return Err(reject("an out lane outside the A2PY bridge domain"));
            }
            argtypes.push(format!("POINTER({c_ty})"));
            ("c_int", true, c_ty, map)
        }
    };

    let symbol = &decl.function.symbol;
    let wrapper_name = format!("a2x_foreign_{}", decl.name);
    let provider_escaped = decl.provider.replace('\\', "\\\\").replace('"', "\\\"");
    let fn_var = format!("_a2x_fn_{symbol}");

    let mut out = format!(
        "{fn_var} = _a2x_load_foreign_dll(\"{provider_escaped}\").{symbol}\n\
         {fn_var}.argtypes = [{args}]\n\
         {fn_var}.restype = {ret_c}\n\n",
        args = argtypes.join(", "),
    );

    let prep = if prep_lines.is_empty() {
        String::new()
    } else {
        format!("{}\n", prep_lines.join("\n"))
    };

    if fallible {
        match out_map {
            PyOutMap::None => {
                out.push_str(&format!(
                    "def {wrapper_name}({params}):\n{prep}    __status = {fn_var}({call_args})\n    if __status != 0:\n        raise A2xForeignStatus(__status)\n    return 0\n\n",
                    params = params.join(", "),
                    call_args = call_args.join(", "),
                ));
            }
            _ => {
                call_args.push("_a2x_ct.byref(__out)".to_string());
                let ret_expr = match out_map {
                    PyOutMap::I32 => "__out.value",
                    PyOutMap::Bool => "bool(__out.value)",
                    PyOutMap::CheckedI32 => "_a2x_checked_i32(__out.value)",
                    PyOutMap::None | PyOutMap::Unsupported => unreachable!(),
                };
                out.push_str(&format!(
                    "def {wrapper_name}({params}):\n{prep}    __out = _a2x_ct.{out_c}(0)\n    __status = {fn_var}({call_args})\n    if __status != 0:\n        raise A2xForeignStatus(__status)\n    return {ret_expr}\n\n",
                    params = params.join(", "),
                    call_args = call_args.join(", "),
                ));
            }
        }
    } else {
        let ret_expr = match out_map {
            PyOutMap::I32 => format!("{fn_var}({call_args})", call_args = call_args.join(", ")),
            PyOutMap::Bool => format!(
                "bool({fn_var}({call_args}))",
                call_args = call_args.join(", ")
            ),
            PyOutMap::CheckedI32 => format!(
                "_a2x_checked_i32({fn_var}({call_args}))",
                call_args = call_args.join(", ")
            ),
            PyOutMap::None | PyOutMap::Unsupported => unreachable!(),
        };
        out.push_str(&format!(
            "def {wrapper_name}({params}):\n{prep}    return {ret_expr}\n\n",
            params = params.join(", "),
        ));
    }

    Ok(out)
}

fn reject(detail: &str) -> A2xReject {
    A2xReject::new("a2py.foreign-authority", detail)
}

#[cfg(test)]
mod tests_1250 {
    use super::*;
    use ace_foreign_contract::resource::{FieldKind, ResourceSig, ViewRole, RESOURCE_SIG_FORMAT};
    use ace_foreign_contract::{FnFact, FnForm, LaneKind};

    fn decl(name: &str, provider: &str, params: Vec<ResKind>, form: ResourceForm) -> SourceDecl {
        SourceDecl {
            name: name.into(),
            provider: provider.into(),
            logical: name.into(),
            content_version: "1".into(),
            review_id: "r1".into(),
            header_digest: "h1".into(),
            physical_table_digest: "p1".into(),
            context_symbol: None,
            function: FnFact {
                completion: None,
                symbol: format!("sym_{name}"),
                form: FnForm::Pure {
                    params: vec![],
                    ret: LaneKind::I32,
                },
                error_model: None,
                semantic_ref: None,
                resource: Some(ResourceSig {
                    format: RESOURCE_SIG_FORMAT.into(),
                    params,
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
                }),
            },
            effects: vec![],
            capabilities: vec![],
        }
    }

    #[test]
    fn a2py_rich_bridge_supports_mixed_order_zero_arg_handle_and_overflow() {
        let d1 = decl(
            "mixed",
            "parity1093_c",
            vec![
                ResKind::I32,
                ResKind::ViewText,
                ResKind::Bool,
                ResKind::ViewText,
                ResKind::Handle {
                    provider: "parity1093_c".into(),
                },
            ],
            ResourceForm::Pure {
                ret: ResOut::I64,
            },
        );
        let w1 = wrapper_source(&d1).expect("mixed");
        assert!(w1.contains("_a2x_load_foreign_dll(\"parity1093_c\")"));
        assert!(w1.contains("argtypes = [c_int, c_char_p, c_uint64, c_bool, c_char_p, c_uint64, c_int64]"));
        assert!(w1.contains("restype = c_int64"));
        assert!(w1.contains("_a2x_checked_i32("));

        let d0 = decl(
            "ping",
            "parity1093_c",
            vec![],
            ResourceForm::Fallible {
                ctx: None,
                out: None,
            },
        );
        let w0 = wrapper_source(&d0).expect("zero arg fallible");
        assert!(w0.contains("def a2x_foreign_ping():"));
        assert!(w0.contains("raise A2xForeignStatus(__status)"));
    }

    #[test]
    fn a2py_rich_bridge_rejects_rec_lane() {
        let bad = decl(
            "bad",
            "f0_text",
            vec![ResKind::Rec {
                rec: "P".into(),
                fields: vec![("x".into(), FieldKind::I32)],
                role: ViewRole::Const,
            }],
            ResourceForm::Pure { ret: ResOut::I32 },
        );
        assert_eq!(wrapper_source(&bad).unwrap_err().code, "a2py.foreign-authority");
    }
}
