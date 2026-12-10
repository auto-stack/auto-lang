//! PLAN-1074 T-02 (W3): the A2R **event-program module** producer.
//!
//! The shared component front door (`compile_component_event_program_*`)
//! already reduces a `node` page to one `CheckedModule` whose defs are the
//! init/seed functions, one function per handler and one per text leaf, with
//! the model fields as module globals (`__age_ev_g_<field>`). This module
//! lowers that SAME checked module through `SemanticView` and prints it as a
//! Rust **cdylib** source with a stable C surface:
//!
//! * `a2r.init.v1 () -> i32`
//! * `a2r.seed.v1 (i32…) -> i32` (model fields in declaration order)
//! * `a2r.call.<ord>.v1 (i32…) -> i32` (one per handler)
//! * `a2r.text.<ord>.v1 (out: *mut u8, cap: i32) -> i32` (one per text leaf;
//!   the byte length, `-len` when the buffer is too small, or `i32::MIN + c`)
//! * `a2r.cell.<ord>.v1 () -> i64` (one per scalar cell; the carrier word)
//!
//! Nothing here is UI semantics: the host keeps the view/state/window/session
//! machinery, exactly as the AC arm does. The difference is the producer —
//! generated Rust executing the shared lowering instead of machine code.
//!
//! Named boundary (first slice, PLAN-1074 T-02): owned/container module
//! globals (`str`/`List`/record model fields) are refused with
//! `a2r.module.cell-type`; the language emitter's static support currently
//! covers the compute-surface scalars only (PLAN-981
//! D-981-MODULE-GLOBAL-A2R). Payloads beyond a single `int` are refused with
//! `a2r.module.payload`; no payload is silently dropped.

use ace_a2x_core::{A2xReject, SemanticView, Ty};
use ace_core::source::age_component::ComponentEventProgram;
use ace_core::source::ast::TypeWord;

use crate::lower::{lower_functions, referenced_function_defs, rust_fn_name};
use crate::print::print_program;
use crate::rt::record_text_runtime_source;

pub use crate::module_checkpoint::{CHECKPOINT_SYMBOL, FINISH_SYMBOL, RELEASE_SYMBOL};

/// ABI tag of the generated Rust module.
pub const A2R_MODULE_ABI: &str = "a2r.mod/1";

/// One callable export of the generated module.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModuleEntry {
    pub ordinal: u32,
    pub symbol: String,
    pub def_id: String,
    pub kind: ModuleEntryKind,
    pub msg: Option<String>,
    /// Source type spellings of the payload (empty for unit messages).
    pub payload: Vec<String>,
    /// C-frame parameter carriers (`i32` / `i64` words).
    pub params: Vec<String>,
    /// The lowered function's parameter types (the wrapper's conversion
    /// source; not serialized).
    pub param_tys: Vec<Ty>,
    pub result: Vec<String>,
    /// Text leaves: the thunk export the host actually calls.
    pub thunk: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModuleEntryKind {
    Init,
    Seed,
    Handler,
    Text,
}

impl ModuleEntryKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ModuleEntryKind::Init => "init",
            ModuleEntryKind::Seed => "seed",
            ModuleEntryKind::Handler => "handler",
            ModuleEntryKind::Text => "text",
        }
    }
}

/// One scalar model cell and the getter the host reads it through.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModuleCell {
    pub name: String,
    pub spelling: String,
    /// Carrier width in bytes (`1` bool, `4` 32-bit carriers, `8` 64-bit,
    /// `16` a `str` cell read through its byte-copy export).
    pub width: u32,
    pub symbol: String,
    /// A model `str` cell: the host copies bytes through the getter instead
    /// of reading a scalar word.
    pub str_cell: bool,
    /// The module static this cell reads (never serialized).
    pub static_name: String,
}

/// The assembled module source plus the metadata a receipt is written from.
#[derive(Clone, Debug)]
pub struct EventModuleSource {
    /// The complete `lib.rs` text (runtime + generated functions + exports).
    pub lib_rs: String,
    pub entries: Vec<ModuleEntry>,
    pub cells: Vec<ModuleCell>,
    /// PLAN-1103: the AGE scene reads the host queries after init (material
    /// RGBA components, hierarchy/editor transforms). Empty on the UI
    /// component/package lane.
    pub scene_reads: Vec<ModuleSceneRead>,
    pub batch_reads: Vec<ModuleBatchRead>,
    /// PLAN-1187: exported argument-free graphics hook name (`a2r.hook.v1`), if any.
    pub graphics_hook: Option<String>,
    /// PLAN-1187: exported camera getters (`a2r.camera.<name>.v1`).
    pub cameras: Vec<ModuleCamera>,
}

/// PLAN-1103: one exported AGE scene read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModuleSceneRead {
    pub ordinal: u32,
    pub row: String,
    pub attr: String,
    pub axis: Option<u32>,
    pub kind: &'static str,
    pub symbol: String,
}

/// One exported AGE instanced batch read (`a2r.batch.<ord>.v1`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModuleBatchRead {
    pub ordinal: u32,
    pub row: String,
    pub attr: String,
    pub width: u32,
    pub symbol: String,
}

/// PLAN-1187: one exported integer camera getter (`a2r.camera.<name>.v1`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModuleCamera {
    pub name: String,
    pub symbol: String,
}

fn reject(code: &'static str, detail: impl Into<String>) -> A2xReject {
    A2xReject::new(code, detail.into())
}

/// PLAN-1193: enforce the same per-function static 32-credit admission gate on
/// A2R event modules that `ace-lowering::hir_adapter` enforces on AV and AC.
fn check_age_gfx_static_credits(view: &SemanticView<'_>) -> Result<(), A2xReject> {
    use ace_core::hir::ExprKind;
    use ace_core::source::age_resources::{gfx_credit_cost, GFX_CALLBACK_CREDIT_BUDGET};

    for func in view.functions() {
        let mut total: u32 = 0;
        for expr in &func.body.exprs {
            if let ExprKind::Call { callee, .. } = &expr.kind {
                if let Some(symbol) = view.gfx_symbol(callee.0 as usize) {
                    if let Some(op) = view.age_gfx_op(symbol) {
                        let cost = gfx_credit_cost(op.callee);
                        total = total.saturating_add(cost);
                        if total > GFX_CALLBACK_CREDIT_BUDGET {
                            return Err(reject(
                                "lower.age-gfx-credits",
                                format!(
                                    "gfx service `{}` costs {cost} credits; function `{}` call sites total {total} against frozen per-callback budget {GFX_CALLBACK_CREDIT_BUDGET}",
                                    op.callee, func.source_name
                                ),
                            ));
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

fn is_str_spelling(spelling: &str) -> bool {
    matches!(spelling, "str" | "Str" | "text")
}

fn cell_width(spelling: &str) -> Option<u32> {
    match spelling {
        "bool" => Some(1),
        "int" | "i32" | "u32" | "i8" | "u8" | "char" | "float" | "f32" => Some(4),
        "i64" | "u64" | "double" | "f64" => Some(8),
        "str" | "Str" | "text" => Some(16),
        _ => None,
    }
}

fn getter_expr(spelling: &str, static_name: &str) -> Option<String> {
    let value = match spelling {
        "bool" => format!("if unsafe {{ {static_name} }} {{ 1i64 }} else {{ 0i64 }}"),
        "float" | "f32" => format!("(unsafe {{ {static_name} }}).to_bits() as i64"),
        "double" | "f64" => format!("(unsafe {{ {static_name} }}).to_bits() as i64"),
        "int" | "i32" | "u32" | "i8" | "u8" | "char" | "i64" | "u64" => {
            format!("(unsafe {{ {static_name} }}) as i64")
        }
        _ => return None,
    };
    Some(value)
}

fn param_carriers(ty: Ty) -> Option<Vec<&'static str>> {
    match ty {
        Ty::I32 | Ty::I8 | Ty::U8 | Ty::U32 | Ty::Bool | Ty::Char | Ty::F32 => Some(vec!["i32"]),
        Ty::I64 | Ty::U64 | Ty::F64 => Some(vec!["i64"]),
        Ty::Str => Some(vec!["i64", "i32"]),
        _ => None,
    }
}

fn payload_name(ty: Ty) -> &'static str {
    match ty {
        Ty::Bool => "bool",
        Ty::F32 => "float",
        Ty::F64 => "double",
        Ty::Str => "str",
        _ => "int",
    }
}

/// Lower one checked event program into the module source.
///
/// `source_sha256` and `input_hash` are carried by the caller's receipt; they
/// are not needed to print the Rust text.
/// PLAN-1103: event module plus an argument-free graphics hook export.
pub fn assemble_event_program_module_with_hook(
    program: &ComponentEventProgram,
    source_sha256: &str,
    input_hash: &str,
    hook: Option<&str>,
) -> Result<EventModuleSource, A2xReject> {
    assemble_event_program_module_with_exports(program, source_sha256, input_hash, hook, &[])
}

/// PLAN-1187: event module plus optional graphics hook (`a2r.hook.v1`) and
/// integer camera field exports (`a2r.camera.<name>.v1`).
pub fn assemble_event_program_module_with_exports(
    program: &ComponentEventProgram,
    source_sha256: &str,
    input_hash: &str,
    hook: Option<&str>,
    cameras: &[&str],
) -> Result<EventModuleSource, A2xReject> {
    let mut module = assemble_event_program_module(program, source_sha256, input_hash)?;
    if let Some(hook) = hook {
        let exact = rust_fn_name(hook);
        let suffix = format!("_{hook}");
        let mut exact_match: Option<(String, String)> = None;
        let mut suffix_match: Option<(String, String)> = None;
        for line in module.lib_rs.lines() {
            let Some(rest) = line.strip_prefix("pub fn ") else {
                continue;
            };
            let Some((name, after)) = rest.split_once('(') else {
                continue;
            };
            if !after.starts_with(')') {
                continue;
            }
            let ret = after
                .split_once("-> ")
                .and_then(|(_, r)| r.split_once(" {"))
                .map(|(r, _)| r.trim().to_string())
                .unwrap_or_default();
            if name == exact {
                exact_match = Some((name.to_string(), ret));
                break;
            }
            if suffix_match.is_none() && name.ends_with(&suffix) {
                suffix_match = Some((name.to_string(), ret));
            }
        }
        let (function, ret_ty) = exact_match.or(suffix_match).ok_or_else(|| {
            reject(
                "a2r.hook",
                format!("graphics hook `{hook}` has no argument-free lowered function"),
            )
        })?;
        module.lib_rs.push_str(&format!(
            "\n#[export_name = \"a2r.hook.v1\"]\npub extern \"C\" fn a2r_graphics_hook() -> i32 {{\n    match {function}() {{ Ok(_) => 0, Err(_) => -1 }}\n}}\n"
        ));
        // PLAN-1193: additive result-bearing hook export mirroring
        // `acmod.graphics-hook.v1(out, cap)` while keeping `a2r.hook.v1` intact.
        let result_body = match ret_ty.as_str() {
            "A2xResult<i32>" => format!(
                "    match {function}() {{\n        Ok(v) => {{\n            if cap < 4 || out.is_null() {{ return -1108; }}\n            let bytes = v.to_le_bytes();\n            unsafe {{ std::ptr::copy_nonoverlapping(bytes.as_ptr(), out, 4); }}\n            4\n        }}\n        Err(AutoTrap::Foreign(code)) => if code < 0 {{ code }} else {{ -1 }},\n        Err(_) => -1,\n    }}"
            ),
            "A2xResult<f32>" => format!(
                "    match {function}() {{\n        Ok(v) => {{\n            if cap < 4 || out.is_null() {{ return -1108; }}\n            let bytes = v.to_bits().to_le_bytes();\n            unsafe {{ std::ptr::copy_nonoverlapping(bytes.as_ptr(), out, 4); }}\n            4\n        }}\n        Err(AutoTrap::Foreign(code)) => if code < 0 {{ code }} else {{ -1 }},\n        Err(_) => -1,\n    }}"
            ),
            "A2xResult<bool>" => format!(
                "    match {function}() {{\n        Ok(v) => {{\n            if cap < 1 || out.is_null() {{ return -1108; }}\n            let byte = [if v {{ 1u8 }} else {{ 0u8 }}];\n            unsafe {{ std::ptr::copy_nonoverlapping(byte.as_ptr(), out, 1); }}\n            1\n        }}\n        Err(AutoTrap::Foreign(code)) => if code < 0 {{ code }} else {{ -1 }},\n        Err(_) => -1,\n    }}"
            ),
            _ => format!(
                "    let _ = (out, cap);\n    match {function}() {{\n        Ok(_) => 0,\n        Err(AutoTrap::Foreign(code)) => if code < 0 {{ code }} else {{ -1 }},\n        Err(_) => -1,\n    }}"
            ),
        };
        module.lib_rs.push_str(&format!(
            "\n#[export_name = \"a2r.hook.result.v1\"]\npub extern \"C\" fn a2r_graphics_hook_result(out: *mut u8, cap: i32) -> i32 {{\n{result_body}\n}}\n"
        ));
        module.graphics_hook = Some(hook.to_string());
    }
    let mut seen_cameras = std::collections::BTreeSet::new();
    for &camera in cameras {
        if !seen_cameras.insert(camera) {
            continue;
        }
        let cell = module
            .cells
            .iter()
            .find(|cell| {
                cell.name == camera
                    && !cell.str_cell
                    && cell.width == 4
                    && matches!(cell.spelling.as_str(), "int" | "i32")
            })
            .ok_or_else(|| {
                reject(
                    "a2r.camera",
                    format!("camera field `{camera}` is not an integer model cell"),
                )
            })?;
        let symbol = format!("a2r.camera.{camera}.v1");
        let fn_name = format!("a2r_camera_{}", crate::lower::sanitize(camera));
        let static_name = &cell.static_name;
        module.lib_rs.push_str(&format!(
            "\n#[export_name = \"{symbol}\"]\npub extern \"C\" fn {fn_name}() -> i64 {{\n    (unsafe {{ {static_name} }}) as i64\n}}\n"
        ));
        module.cameras.push(ModuleCamera {
            name: camera.to_string(),
            symbol,
        });
    }
    Ok(module)
}

pub fn assemble_event_program_module(
    program: &ComponentEventProgram,
    source_sha256: &str,
    input_hash: &str,
) -> Result<EventModuleSource, A2xReject> {
    assemble_event_program_module_inner(program, source_sha256, input_hash, false)
}

pub fn assemble_wave2_event_program_module(
    program: &ComponentEventProgram,
    source_sha256: &str,
    input_hash: &str,
) -> Result<EventModuleSource, A2xReject> {
    assemble_event_program_module_inner(program, source_sha256, input_hash, true)
}

fn assemble_event_program_module_inner(
    program: &ComponentEventProgram,
    source_sha256: &str,
    input_hash: &str,
    wave2: bool,
) -> Result<EventModuleSource, A2xReject> {
    let view = SemanticView::from_checked_event_program(&program.checked)?;
    check_age_gfx_static_credits(&view)?;
    // Package/view-data selectors (`__age_state_<i>_<field>`) carry the list
    // values the host projects from the authored view; the scalar module lane
    // skips them (and the container globals only they read) instead of
    // rejecting the whole page.
    let has_view_data_lists = program.list_fields.iter().any(|is_list| *is_list)
        // The package front door also synthesizes list-building helpers
        // (`eval_expr`); any list or object/dyn type in the module rides the
        // collections lane, not only declared list model fields.
        || !view.list_types().is_empty()
        || view.has_dyn_or_object_types()
        || view.globals_model()?.iter().any(|global| {
            global.symbol.starts_with("__age_ev_g_") && matches!(global.ty, Ty::Record(_))
        });
    let mut lowered = if has_view_data_lists {
        // The collections lane carries the list/record initializers and
        // operations the view-data pages need; the scalar lane would reject
        // `ListNew` before the module could build.
        let entry = program
            .init_def_id
            .strip_prefix("d_")
            .unwrap_or(&program.init_def_id);
        crate::lower_coll::lower_collections_program(&view, entry)?
    } else {
        lower_functions(&view)?
    };
    // The package also carries scenario selectors for the AV view. The C
    // event module exposes its own cells and does not export those selectors.
    // Keep any selector still referenced by checked code or the init chain.
    let referenced_defs = referenced_function_defs(&view);
    let unused_selectors: std::collections::HashSet<_> = view
        .functions()
        .iter()
        .filter(|f| {
            f.source_name.contains("___age_state_") && !referenced_defs.contains(&f.def_index)
        })
        .map(|f| rust_fn_name(f.source_name))
        .collect();
    lowered
        .functions
        .retain(|f| !unused_selectors.contains(&f.name) || lowered.init_fns.contains(&f.name));
    // Package specialization can retain an unused variant with a borrowed
    // payload. No Rust declaration is needed when nothing refers to it.
    lowered.variants.retain(|variant| {
        !variant
            .arms
            .iter()
            .any(|(_, payload)| *payload == Some(Ty::Str))
            || view.references_type(variant.type_index)
    });

    // Cells are derived from the lowered module statics, not from the
    // program's field spelling table: package pages mix store fields and
    // view-data state, and the two tables can be ordered differently. A list
    // static is host-projected view data (no scalar cell); an `A2xStr`
    // static is read through its byte-copy export.
    let mut cells = Vec::new();
    for (ordinal, st) in lowered.statics.iter().enumerate() {
        let Some(cell_name) = st.name.strip_prefix("AGE_GLOBAL___age_ev_g_") else {
            continue;
        };
        let storage = st.storage.as_deref();
        if storage.is_some_and(|s| s.starts_with("A2xList"))
            || matches!(st.ty, Ty::List(_) | Ty::Record(_))
        {
            continue;
        }
        let str_cell = storage == Some("A2xStr") || matches!(st.ty, Ty::Str | Ty::StrOwned);
        if str_cell {
            cells.push(ModuleCell {
                name: cell_name.to_string(),
                spelling: "str".to_string(),
                width: 16,
                symbol: format!("a2r.str.{ordinal}.v1"),
                str_cell: true,
                static_name: st.name.clone(),
            });
            continue;
        }
        let width = cell_width(st.ty.as_str()).ok_or_else(|| {
            reject(
                "a2r.module.cell-type",
                format!(
                    "module static `{}` has type `{}` — the A2R module surface carries scalar cells only",
                    st.name,
                    st.ty.as_str()
                ),
            )
        })?;
        cells.push(ModuleCell {
            name: cell_name.to_string(),
            spelling: st.ty.as_str().to_string(),
            width,
            symbol: format!("a2r.cell.{ordinal}.v1"),
            str_cell: false,
            static_name: st.name.clone(),
        });
    }

    let init_name = rust_fn_name(
        program
            .init_def_id
            .strip_prefix("d_")
            .unwrap_or(&program.init_def_id),
    );
    let seed_name = rust_fn_name(
        program
            .seed_def_id
            .strip_prefix("d_")
            .unwrap_or(&program.seed_def_id),
    );

    let mut entries = Vec::new();
    entries.push(ModuleEntry {
        ordinal: 0,
        symbol: "a2r.init.v1".to_string(),
        def_id: program.init_def_id.clone(),
        kind: ModuleEntryKind::Init,
        msg: None,
        payload: Vec::new(),
        params: Vec::new(),
        param_tys: Vec::new(),
        result: vec!["i32".to_string()],
        thunk: None,
    });

    let seed_fields: Vec<&(String, String)> = program
        .fields
        .iter()
        .zip(program.list_fields.iter())
        .filter(|(_, is_list)| !**is_list)
        .map(|(field, _)| field)
        .collect();
    let mut seed_params = Vec::new();
    let mut seed_specs = Vec::new();
    let mut record_decoders = std::collections::BTreeMap::new();
    for field in &seed_fields {
        let name = format!("AGE_GLOBAL___age_ev_g_{}", field.0);
        let record = lowered.statics.iter().find_map(|cell| match cell.ty {
            Ty::Record(id) if cell.name == name => Some(id),
            _ => None,
        });
        let spec = if let Some(id) = record {
            seed_decoder(&view, Ty::Record(id), &mut record_decoders)?;
            SeedSpec::Record { id, cell: name }
        } else {
            seed_spec(&field.0, &field.1)?
        };
        seed_params.extend(spec.carriers().iter().map(|c| c.to_string()));
        seed_specs.push(spec);
    }
    entries.push(ModuleEntry {
        ordinal: 1,
        symbol: "a2r.seed.v1".to_string(),
        def_id: program.seed_def_id.clone(),
        kind: ModuleEntryKind::Seed,
        msg: None,
        payload: seed_fields.iter().map(|f| f.1.clone()).collect(),
        params: seed_params.clone(),
        param_tys: Vec::new(),
        result: vec!["i32".to_string()],
        thunk: None,
    });

    let mut next_ordinal = 2u32;
    for handler in &program.handlers {
        let rust_name = rust_fn_name(&handler.fn_name);
        let func = lowered.functions.iter().find(|f| f.name == rust_name);
        let param_tys: Vec<Ty> = func
            .map(|f| f.params.iter().map(|p| p.ty).collect())
            .unwrap_or_default();
        let mut params = Vec::new();
        let mut payload = Vec::new();
        for ty in &param_tys {
            let carriers = param_carriers(*ty).ok_or_else(|| {
                reject(
                    "a2r.module.payload",
                    format!(
                        "handler `{}` parameter type `{}` is not supported by the A2R call frames",
                        handler.msg,
                        ty.as_str()
                    ),
                )
            })?;
            params.extend(carriers.iter().map(|c| c.to_string()));
            payload.push(payload_name(*ty).to_string());
        }
        let packed = wave2
            && !payload.is_empty()
            && ace_core::source::age_package::w2::is_scene_event(&handler.msg);
        if packed
            && !ace_core::source::age_package::w2::matches_event_payload(&handler.msg, &payload)
        {
            return Err(reject(
                "a2r.w2.payload",
                format!("incompatible Wave 2 event payload for `{}`", handler.msg),
            ));
        }
        let symbol = if packed {
            format!("a2r.w2.call.{next_ordinal}.v1")
        } else if params.len() > 6 {
            format!("a2r.call.{next_ordinal}.frame.v1")
        } else {
            format!("a2r.call.{next_ordinal}.v1")
        };
        entries.push(ModuleEntry {
            ordinal: next_ordinal,
            symbol,
            def_id: handler.def_id.clone(),
            kind: ModuleEntryKind::Handler,
            msg: Some(handler.msg.clone()),
            payload,
            params: if packed {
                vec!["i64".into(), "i32".into()]
            } else {
                params
            },
            param_tys,
            result: vec!["i32".to_string()],
            thunk: None,
        });
        next_ordinal += 1;
    }

    let mut text_names = Vec::new();
    for def_id in &program.text_def_ids {
        let source_name = def_id.strip_prefix("d_").unwrap_or(def_id);
        let name = rust_fn_name(source_name);
        entries.push(ModuleEntry {
            ordinal: next_ordinal,
            symbol: format!("a2r.text.{next_ordinal}.v1"),
            def_id: def_id.clone(),
            kind: ModuleEntryKind::Text,
            msg: None,
            payload: Vec::new(),
            params: vec!["i64".to_string(), "i32".to_string()],
            param_tys: Vec::new(),
            result: vec!["i32".to_string()],
            thunk: Some(format!("a2r.text.{next_ordinal}.v1")),
        });
        text_names.push(name);
        next_ordinal += 1;
    }

    let mut lib = String::new();
    lib.push_str(&format!(
        "// AUTO-GENERATED by ace-a2x-rust ({} A2R event module) — DO NOT EDIT.\n\
         // source: a2r-event-program | input hash: {input_hash} | source sha256: {source_sha256}\n\n",
        A2R_MODULE_ABI
    ));
    // Generated frames carry init/seed temporaries the source never reads
    // back; silence the producer's own lints so the explicit build lane is
    // warning-clean (the product code itself is unaffected).
    lib.push_str(
        "#![allow(unused_variables, unused_mut, dead_code)]

",
    );
    if lowered.coll {
        // The language channel's runtime carries the dynamic/object surface
        // the package view-data records use, on top of the collections one.
        lib.push_str(&crate::coll::language_runtime_source(&lowered.marks));
    } else {
        lib.push_str(&record_text_runtime_source(&lowered.marks));
        // PLAN-1249: scan helpers only for a module that carries a
        // text-scan intrinsic.
        if view.has_text_scan() {
            lib.push('\n');
            lib.push_str(crate::rt::RT_TEXT_SCAN);
        }
    }
    lib.push('\n');
    lib.push_str(&crate::rt::age_host_runtime_source());
    let widget_imports: Vec<_> = program.checked.bundle().modules[0]
        .defs
        .iter()
        .enumerate()
        .filter_map(|(index, _)| widget_import(view.widget_host_symbol(index)?))
        .collect();
    if !widget_imports.is_empty() {
        lib.push_str("\nmod widget_abi {\n");
        lib.push_str(include_str!("widget_abi.rs"));
        lib.push_str("}\n");
        lib.push_str(include_str!("widget_runtime.txt"));
        for op in widget_imports {
            emit_widget_import(&mut lib, op)?;
        }
    }
    if lowered.coll {
        lib.push('\n');
        lib.push_str(crate::rt::age_dyn_json_http_runtime_source());
    }
    // PLAN-1103 / PLAN-1187: one host bridge per used host-identity resource
    // (covers both AGE_RESOURCE_OPS such as `model3d.glb` and AGE_GFX_SERVICE_OPS
    // host-identity loaders such as `map2d.load` / `scene3d.load`). The runtime
    // carries the frame/dispatch; the wrapper names the port record this module
    // actually declares.
    let mut emitted_host = std::collections::BTreeSet::new();
    let mut host_identity_ops: Vec<(&'static str, &'static str)> = Vec::new();
    for symbol in view.resource_symbols() {
        if let Some(op) = view.age_resource_op(symbol) {
            if op
                .params
                .iter()
                .any(|p| *p == ace_core::source::resolve::VT::Str)
            {
                host_identity_ops.push((op.symbol, op.result_port));
            }
        }
    }
    for symbol in view.gfx_symbols() {
        if let Some(op) = view.age_gfx_op(symbol) {
            if op.lane == ace_core::source::age_resources::AgeGfxLane::HostIdentity {
                if let Some(port) = op.result_port_name() {
                    host_identity_ops.push((op.symbol, port));
                }
            }
        }
    }
    for (op_symbol, result_port) in host_identity_ops {
        let func = match op_symbol {
            "age.model3d.glb.v1" => "a2r_age_model3d_glb",
            "age.map2d.load.v1" => "a2r_age_map2d_load",
            "age.scene3d.load.v1" => "a2r_age_scene3d_load",
            "age.image2d.png.v1" => "a2r_age_image2d_png",
            _ => continue,
        };
        if !emitted_host.insert(func) {
            continue;
        }
        let record = view
            .records()
            .iter()
            .find(|record| record.name == result_port)
            .map(|record| crate::lower::rust_record_name(&record.name))
            .ok_or_else(|| {
                reject(
                    "a2r.module.host-port",
                    format!("AGE port `{result_port}` has no checked record"),
                )
            })?;
        if op_symbol == "age.image2d.png.v1" {
            lib.push_str(&format!(
                "pub fn {func}(path: &str) -> A2xResult<{record}> {{\n    let (f_sha256, f_byte_length, f_width, f_height) = a2r_host_image2d_identity(\"{op_symbol}\", path)?;\n    Ok({record} {{ f_sha256, f_byte_length, f_width, f_height }})\n}}\n\n"
            ));
        } else {
            lib.push_str(&format!(
                "pub fn {func}(path: &str) -> A2xResult<{record}> {{\n    let (f_sha256, f_byte_length) = a2r_host_asset_identity(\"{op_symbol}\", path)?;\n    Ok({record} {{ f_sha256, f_byte_length }})\n}}\n\n"
            ));
        }
    }
    let body = print_program(&lowered);
    lib.push_str(&body);
    // PLAN-1192 (D-1074-01): fail closed if any unresolved `a2x_coll_free_T*`
    // call remains instead of emitting a silent generic no-op.
    reject_unresolved_free_helpers(&body)?;
    lib.push('\n');
    if wave2 {
        crate::module_checkpoint::emit(&mut lib, &lowered);
    }

    // C surface. PLAN-1103: the package resource/global initializers run
    // in the checked dependency order BEFORE the event init (the AC state
    // root does the same). UI pages carry no package init fns.
    // The globals plan may spell the event init by its raw def id
    // (`d___age_ev_init`) while the entry is defined under the stripped
    // spelling; both name the same function, which must not run twice.
    let init_raw_name = rust_fn_name(&program.init_def_id);
    let mut init_calls = String::new();
    for name in &lowered.init_fns {
        if name != &init_name && name != &init_raw_name {
            init_calls.push_str(&format!("        let _ = {name}()?;\n"));
        }
    }
    lib.push_str(&format!(
        "#[export_name = \"a2r.init.v1\"]\npub extern \"C\" fn a2r_init() -> i32 {{\n    \
         match (|| -> A2xResult<i32> {{\n{init_calls}        {init_name}()\n    }})() {{ Ok(_) => 0, Err(_) => -1 }}\n}}\n\n"
    ));
    for decoder in record_decoders.values() {
        lib.push_str(decoder);
    }
    lib.push_str(&seed_wrapper(&seed_name, &seed_specs));
    for entry in entries
        .iter()
        .filter(|e| e.kind == ModuleEntryKind::Handler)
    {
        let name = rust_fn_name(
            program
                .handlers
                .iter()
                .find(|h| h.def_id == entry.def_id)
                .map(|h| h.fn_name.as_str())
                .unwrap_or(entry.def_id.trim_start_matches("d_")),
        );
        lib.push_str(&handler_wrapper(&name, entry));
    }
    for (index, name) in text_names.iter().enumerate() {
        let symbol = entries
            .iter()
            .filter(|e| e.kind == ModuleEntryKind::Text)
            .nth(index)
            .map(|e| e.symbol.as_str())
            .unwrap_or("a2r.text.0.v1");
        lib.push_str(&text_wrapper(name, symbol));
    }
    for cell in cells.iter() {
        let static_name = cell.static_name.clone();
        let mut parts = cell.symbol.split('.');
        let _ = parts.next();
        let kind = parts.next().unwrap_or("cell");
        let ordinal = parts.next().unwrap_or("0");
        let fn_name = format!("a2r_{kind}_{ordinal}");
        if cell.str_cell {
            lib.push_str(&format!(
                "#[export_name = \"a2r.str.{ordinal}.v1\"]\npub extern \"C\" fn a2r_str_{ordinal}(out: *mut u8, cap: i32) -> i32 {{\n    let bytes = unsafe {{ {static_name}.as_str() }}.as_bytes();\n    let len = bytes.len();\n    if len > cap as usize {{ return -(len as i32); }}\n    if len > 0 && !out.is_null() {{\n        unsafe {{ std::ptr::copy_nonoverlapping(bytes.as_ptr(), out, len); }}\n    }}\n    len as i32\n}}\n\n"
            ));
        } else {
            let expr = getter_expr(&cell.spelling, &static_name).ok_or_else(|| {
                reject(
                    "a2r.module.cell-type",
                    format!("cell `{}` has no getter form", cell.name),
                )
            })?;
            lib.push_str(&format!(
                "#[export_name = \"a2r.cell.{ordinal}.v1\"]\npub extern \"C\" fn a2r_cell_{ordinal}() -> i64 {{\n    {expr}\n}}\n\n"
            ));
        }
    }

    // PLAN-1103: AGE scene reads. The checked event program appends one
    // zero-argument evaluator per material RGBA component / hierarchy
    // transform; the host reads them through stable exports after init.
    let mut scene_reads = Vec::new();
    for (ordinal, read) in program.scene_values.iter().enumerate() {
        let name = rust_fn_name(read.def_id.strip_prefix("d_").unwrap_or(&read.def_id));
        let symbol = format!("a2r.scene.{ordinal}.v1");
        let (kind, code) = match read.ty {
            TypeWord::Int | TypeWord::I32 => (
                "i32",
                format!(
                    "#[export_name = \"{symbol}\"]\npub extern \"C\" fn a2r_scene_{ordinal}() -> i64 {{\n    match {name}() {{ Ok(v) => v as i64, Err(_) => i64::MIN }}\n}}\n\n"
                ),
            ),
            TypeWord::Float => (
                "f32",
                format!(
                    "#[export_name = \"{symbol}\"]\npub extern \"C\" fn a2r_scene_{ordinal}() -> i64 {{\n    match {name}() {{ Ok(v) => v.to_bits() as i64, Err(_) => i64::MIN }}\n}}\n\n"
                ),
            ),
            TypeWord::Bool => (
                "bool",
                format!(
                    "#[export_name = \"{symbol}\"]\npub extern \"C\" fn a2r_scene_{ordinal}() -> i64 {{\n    match {name}() {{ Ok(v) => v as i64, Err(_) => i64::MIN }}\n}}\n\n"
                ),
            ),
            TypeWord::Str | TypeWord::StrOwned => {
                let returns_owned = lowered
                    .functions
                    .iter()
                    .find(|f| f.name == name)
                    .is_some_and(|f| {
                        f.result == Ty::StrOwned || f.result_text.as_deref() == Some("A2xStr")
                    });
                let code = if returns_owned {
                    format!(
                        "#[export_name = \"{symbol}\"]\npub extern \"C\" fn a2r_scene_{ordinal}(out: *mut u8, cap: i32) -> i32 {{\n    match {name}() {{\n        Ok(mut s) => {{\n            let bytes = s.as_str().as_bytes();\n            let len = bytes.len();\n            let result = if len > cap as usize {{ -(len as i32) }} else {{\n                if len > 0 && !out.is_null() {{ unsafe {{ std::ptr::copy_nonoverlapping(bytes.as_ptr(), out, len); }} }}\n                len as i32\n            }};\n            a2x_str_free(&mut s);\n            result\n        }}\n        Err(_) => i32::MIN + 1,\n    }}\n}}\n\n"
                    )
                } else {
                    format!(
                        "#[export_name = \"{symbol}\"]\npub extern \"C\" fn a2r_scene_{ordinal}(out: *mut u8, cap: i32) -> i32 {{\n    match {name}() {{\n        Ok(s) => {{\n            let bytes = s.as_bytes();\n            let len = bytes.len();\n            if len > cap as usize {{ return -(len as i32); }}\n            if len > 0 && !out.is_null() {{ unsafe {{ std::ptr::copy_nonoverlapping(bytes.as_ptr(), out, len); }} }}\n            len as i32\n        }}\n        Err(_) => i32::MIN + 1,\n    }}\n}}\n\n"
                    )
                };
                ("str", code)
            }
            other => {
                return Err(reject(
                    "a2r.module.scene-kind",
                    format!("scene read `{}` has unsupported type `{other:?}`", read.attr),
                ))
            }
        };
        lib.push_str(&code);
        scene_reads.push(ModuleSceneRead {
            ordinal: ordinal as u32,
            row: read.row.clone(),
            attr: read.attr.clone(),
            axis: read.axis.map(|axis| axis as u32),
            kind,
            symbol,
        });
    }

    let mut batch_reads = Vec::new();
    for (ordinal, batch) in program.batch_values.iter().enumerate() {
        let name = rust_fn_name(batch.def_id.strip_prefix("d_").unwrap_or(&batch.def_id));
        let symbol = format!("a2r.batch.{ordinal}.v1");
        let pack_expr = match batch.width {
            16 => "[v.f_m00, v.f_m01, v.f_m02, v.f_m03, v.f_m10, v.f_m11, v.f_m12, v.f_m13, v.f_m20, v.f_m21, v.f_m22, v.f_m23, v.f_m30, v.f_m31, v.f_m32, v.f_m33]",
            3 => "[v.f_x, v.f_y, v.f_z]",
            other => {
                return Err(reject(
                    "a2r.module.batch-width",
                    format!("batch read `{}` has unsupported width {other}", batch.attr),
                ))
            }
        };
        let w = batch.width;
        let code = format!(
            "#[export_name = \"{symbol}\"]\npub extern \"C\" fn a2r_batch_{ordinal}(i: i32, t_bits: u32, out: *mut f32, cap: i32) -> i32 {{\n    if out.is_null() || cap < {w} {{\n        return -30;\n    }}\n    match {name}(i, f32::from_bits(t_bits)) {{\n        Ok(v) => {{\n            let arr = {pack_expr};\n            unsafe {{ std::ptr::copy_nonoverlapping(arr.as_ptr(), out, {w}); }}\n            {w} as i32\n        }}\n        Err(_) => -1,\n    }}\n}}\n\n"
        );
        lib.push_str(&code);
        batch_reads.push(ModuleBatchRead {
            ordinal: ordinal as u32,
            row: batch.row.clone(),
            attr: batch.attr.clone(),
            width: w as u32,
            symbol,
        });
    }

    Ok(EventModuleSource {
        lib_rs: lib,
        entries,
        cells,
        scene_reads,
        batch_reads,
        graphics_hook: None,
        cameras: Vec::new(),
    })
}

pub(crate) fn widget_import(
    symbol: &str,
) -> Option<&'static ace_core::source::widget_host_ops::WidgetHostOp> {
    match symbol {
        "auto.widget.storage.get.v1"
        | "auto.widget.storage.set.v1"
        | "auto.widget.time.now-sec.v1"
        | "auto.widget.clipboard.set-text.v1" => None,
        _ => ace_core::source::widget_host_ops::by_symbol(symbol),
    }
}

pub(crate) fn widget_import_name(symbol: &str) -> String {
    format!("a2r_import_{}", crate::lower::sanitize(symbol))
}

fn emit_widget_import(
    lib: &mut String,
    op: &ace_core::source::widget_host_ops::WidgetHostOp,
) -> Result<(), A2xReject> {
    use ace_core::source::resolve::VT;
    let mut params = Vec::new();
    let mut packed = Vec::new();
    for (index, param) in op.params.iter().enumerate() {
        let (ty, pack) = match param {
            VT::Str => ("&str", "text"),
            VT::I32 => ("i32", "int"),
            VT::Bool => ("bool", "boolean"),
            VT::F32 => ("f32", "float"),
            _ => {
                return Err(A2xReject::unsupported_op(format!(
                    "unsupported A2R widget input for {}",
                    op.symbol
                )));
            }
        };
        params.push(format!("arg{index}: {ty}"));
        packed.push(format!("widget_abi::Arg::{pack}(arg{index})"));
    }
    let (ty, result) = match op.result {
        VT::Unit => ("()", "Ok(())"),
        VT::I32 => ("i32", "Ok(word as i32)"),
        VT::I64 => ("i64", "Ok(word)"),
        VT::Bool => ("bool", "Ok(word != 0)"),
        VT::StrOwned => ("A2xStr", "a2r_widget_read_text(&text)"),
        _ => {
            return Err(A2xReject::unsupported_op(format!(
                "unsupported A2R widget output for {}",
                op.symbol
            )));
        }
    };
    lib.push_str(&format!(
        "\nfn {}({}) -> A2xResult<{ty}> {{\n    let (word, text) = a2r_widget_call({:?}, &[{}])?;\n    {result}\n}}\n",
        widget_import_name(op.symbol), params.join(", "), op.symbol, packed.join(", "),
    ));
    Ok(())
}

enum SeedSpec {
    I32,
    I64,
    Bool,
    F32,
    F64,
    Text,
    Record { id: u32, cell: String },
}

impl SeedSpec {
    fn carriers(&self) -> &[&'static str] {
        match self {
            Self::I32 | Self::Bool | Self::F32 => &["i32"],
            Self::I64 | Self::F64 => &["i64"],
            Self::Text | Self::Record { .. } => &["i64", "i32"],
        }
    }
}

fn seed_spec(name: &str, ty: &str) -> Result<SeedSpec, A2xReject> {
    match ty {
        "int" | "i32" => Ok(SeedSpec::I32),
        "i64" => Ok(SeedSpec::I64),
        "bool" => Ok(SeedSpec::Bool),
        "float" | "f32" => Ok(SeedSpec::F32),
        "double" | "f64" => Ok(SeedSpec::F64),
        "str" | "Str" | "text" => Ok(SeedSpec::Text),
        other => Err(reject(
            "a2r.module.payload",
            format!("unsupported seed field `{name}` of type `{other}`"),
        )),
    }
}

/// Decode the seed's JSON with the checked record layout. Type information
/// comes from the lowered cell and never from guest-supplied bytes.
fn seed_decoder(
    view: &SemanticView<'_>,
    ty: Ty,
    helpers: &mut std::collections::BTreeMap<u32, String>,
) -> Result<String, A2xReject> {
    use crate::lower_coll::rust_ty_str;

    let (id, body) = match ty {
        Ty::Record(id) => {
            let name = format!("a2r_seed_decode_{id}");
            if helpers.contains_key(&id) {
                return Ok(name);
            }
            helpers.insert(id, String::new());
            let record = view.record(id).ok_or_else(|| {
                reject(
                    "a2r.module.payload",
                    "seed record is absent from the checked type table",
                )
            })?;
            let mut fields = String::new();
            for field in &record.fields {
                let decode = seed_decoder(view, field.ty, helpers)?;
                let rust_name = crate::lower::sanitize(&field.name);
                fields.push_str(&format!(
                    "        f_{rust_name}: {decode}(&a2x_dyn_get(value, &a2x_dyn_str_view({:?})?)?, depth + 1)?,\n",
                    field.name
                ));
            }
            (
                id,
                format!(
                    "    a2x_dyn_as_object(value)?;\n    Ok({} {{\n{fields}    }})\n",
                    rust_ty_str(view, ty)
                ),
            )
        }
        Ty::List(id) => {
            let name = format!("a2r_seed_decode_{id}");
            if helpers.contains_key(&id) {
                return Ok(name);
            }
            helpers.insert(id, String::new());
            let decode = seed_decoder(view, view.list_elem(id)?, helpers)?;
            (
                id,
                format!("    a2x_dyn_unpack_list_with(value, |item| {decode}(item, depth + 1))\n"),
            )
        }
        other => {
            let func = match other {
                Ty::I32 => "a2x_dyn_as_int",
                Ty::I64 => "a2x_dyn_as_i64",
                Ty::U64 => "a2x_dyn_as_u64",
                Ty::Bool => "a2x_dyn_as_bool",
                Ty::F32 => "a2x_dyn_as_f32",
                Ty::F64 => "a2x_dyn_as_f64",
                Ty::StrOwned => "a2x_dyn_as_str",
                Ty::Object(_) => "a2x_dyn_take_object",
                Ty::Dyn => "a2x_dyn_share",
                _ => {
                    return Err(reject(
                        "a2r.module.payload",
                        format!(
                            "unsupported record seed member of type `{}`",
                            view.ty_name(other)
                        ),
                    ))
                }
            };
            return Ok(format!("(|v, _depth| {func}(v))"));
        }
    };
    let name = format!("a2r_seed_decode_{id}");
    let rust_ty = rust_ty_str(view, ty);
    helpers.insert(id, format!(
        "fn {name}(value: &A2xDyn, depth: u32) -> A2xResult<{rust_ty}> {{\n    if depth > A2X_MAX_DYN_DEPTH {{ return Err(AutoTrap::Budget); }}\n{body}}}\n"
    ));
    Ok(name)
}

fn seed_wrapper(name: &str, specs: &[SeedSpec]) -> String {
    let mut params = Vec::new();
    let mut args = Vec::new();
    let mut bindings = String::new();
    let mut record_writes = String::new();
    for (index, spec) in specs.iter().enumerate() {
        match spec {
            SeedSpec::Text | SeedSpec::Record { .. } => {
                params.push(format!("ptr{index}: i64"));
                params.push(format!("len{index}: i32"));
                bindings.push_str(&format!(
                    "        let s{index} = if len{index} == 0 {{ \"\" }} else {{\n            if ptr{index} == 0 || len{index} < 0 {{ return Err(AutoTrap::Foreign(-1107)); }}\n            let bytes = unsafe {{ std::slice::from_raw_parts(ptr{index} as *const u8, len{index} as usize) }};\n            std::str::from_utf8(bytes).map_err(|_| AutoTrap::Foreign(-1107))?\n        }};\n"
                ));
                if let SeedSpec::Record { id, cell } = spec {
                    bindings.push_str(&format!(
                        "        let r{index} = a2r_seed_decode_{id}(&a2x_json_parse(s{index})?, 0)?;\n"
                    ));
                    record_writes.push_str(&format!("        unsafe {{ {cell} = r{index}; }}\n"));
                } else {
                    args.push(format!("s{index}"));
                }
            }
            other => {
                params.push(format!("p{index}: {}", other.carriers()[0]));
                args.push(match other {
                    SeedSpec::Bool => format!("p{index} != 0"),
                    SeedSpec::F32 => format!("f32::from_bits(p{index} as u32)"),
                    SeedSpec::F64 => format!("f64::from_bits(p{index} as u64)"),
                    _ => format!("p{index}"),
                });
            }
        }
    }
    format!(
        "#[export_name = \"a2r.seed.v1\"]\npub extern \"C\" fn a2r_seed({}) -> i32 {{\n    match (|| -> A2xResult<i32> {{\n{bindings}        let status = {name}({})?;\n{record_writes}        Ok(status)\n    }})() {{ Ok(_) => 0, Err(_) => -1 }}\n}}\n\n",
        params.join(", "),
        args.join(", ")
    )
}

fn handler_wrapper(name: &str, entry: &ModuleEntry) -> String {
    let mut params = Vec::new();
    let mut args = Vec::new();
    let mut bindings = Vec::new();
    for (index, ty) in entry.param_tys.iter().enumerate() {
        match ty {
            Ty::I32 => {
                params.push(format!("p{index}: i32"));
                args.push(format!("p{index}"));
            }
            Ty::I8 => {
                params.push(format!("p{index}: i32"));
                args.push(format!("p{index} as i8"));
            }
            Ty::U8 => {
                params.push(format!("p{index}: i32"));
                args.push(format!("p{index} as u8"));
            }
            Ty::U32 => {
                params.push(format!("p{index}: i32"));
                args.push(format!("p{index} as u32"));
            }
            Ty::Bool => {
                params.push(format!("p{index}: i32"));
                args.push(format!("p{index} != 0"));
            }
            Ty::Char => {
                params.push(format!("p{index}: i32"));
                args.push(format!("char::from_u32(p{index} as u32).unwrap_or('\0')"));
            }
            Ty::F32 => {
                params.push(format!("p{index}: i32"));
                args.push(format!("f32::from_bits(p{index} as u32)"));
            }
            Ty::F64 => {
                params.push(format!("p{index}: i64"));
                args.push(format!("f64::from_bits(p{index} as u64)"));
            }
            Ty::I64 => {
                params.push(format!("p{index}: i64"));
                args.push(format!("p{index}"));
            }
            Ty::U64 => {
                params.push(format!("p{index}: i64"));
                args.push(format!("p{index} as u64"));
            }
            Ty::Str => {
                params.push(format!("ptr{index}: i64"));
                params.push(format!("len{index}: i32"));
                bindings.push(format!(
                    "    let s{index}: &str = unsafe {{ std::str::from_utf8_unchecked(std::slice::from_raw_parts(ptr{index} as *const u8, len{index} as usize)) }};"
                ));
                args.push(format!("s{index}"));
            }
            other => {
                params.push(format!("p{index}: i32"));
                args.push(format!("p{index}"));
                let _ = other;
            }
        }
    }
    if entry.symbol.ends_with(".frame.v1") {
        // An array frame preserves the per-word bit representation without
        // requiring one host ABI function type for every wide signature.
        let count = params.len();
        let mut frame_bindings = vec![
            format!("    if words.is_null() || count != {count} {{ return -1; }}"),
            "    let words = unsafe { std::slice::from_raw_parts(words, count) };".into(),
        ];
        for (index, param) in params.iter().enumerate() {
            let (_, ty) = param.split_once(": ").expect("typed handler carrier");
            frame_bindings.push(format!("    let {param} = words[{index}] as {ty};"));
        }
        frame_bindings.append(&mut bindings);
        bindings = frame_bindings;
        params = vec!["words: *const i64".into(), "count: usize".into()];
    }
    let binding_text = if bindings.is_empty() {
        String::new()
    } else {
        format!(
            "{}
",
            bindings.join(
                "
"
            )
        )
    };
    if entry.symbol.starts_with("a2r.w2.call.") {
        let carriers: Vec<_> = entry
            .param_tys
            .iter()
            .flat_map(|ty| param_carriers(*ty).into_iter().flatten())
            .collect();
        let inputs = carriers
            .iter()
            .enumerate()
            .map(|(index, carrier)| format!("args[{index}] as {carrier}"))
            .collect::<Vec<_>>()
            .join(", ");
        return format!(
            "fn a2r_call_{ordinal}({params}) -> i32 {{
{binding_text}    match {name}({args}) {{ Ok(_) => 0, Err(_) => -1 }}
}}

#[export_name = \"{symbol}\"]
pub unsafe extern \"C\" fn a2r_w2_call_{ordinal}(words: *const i64, count: i32) -> i32 {{
    if words.is_null() || count != {count} {{ return -1108; }}
    let args = unsafe {{ std::slice::from_raw_parts(words, {count}) }};
    a2r_call_{ordinal}({inputs})
}}

",
            ordinal = entry.ordinal,
            params = params.join(", "),
            args = args.join(", "),
            symbol = entry.symbol,
            count = carriers.len(),
        );
    }
    format!(
        "#[export_name = \"{}\"]
pub extern \"C\" fn a2r_call_{}({}) -> i32 {{
{}    match {name}({}) {{ Ok(_) => 0, Err(_) => -1 }}
}}

",
        entry.symbol,
        entry.ordinal,
        params.join(", "),
        binding_text,
        args.join(", ")
    )
}

fn reject_unresolved_free_helpers(body: &str) -> Result<(), A2xReject> {
    let mut unresolved = std::collections::BTreeSet::new();
    for token in body.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')) {
        if token.starts_with("a2x_coll_free_T") && !body.contains(&format!("fn {token}")) {
            unresolved.insert(token.to_string());
        }
    }
    if !unresolved.is_empty() {
        let names: Vec<String> = unresolved.into_iter().collect();
        return Err(reject(
            "a2r.module.unresolved-free",
            format!(
                "unresolved free helper(s) in A2R module: {}",
                names.join(", ")
            ),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::reject_unresolved_free_helpers;

    #[test]
    fn p1192_unresolved_free_helper_is_rejected_not_emitted_as_noop() {
        let err = reject_unresolved_free_helpers("fn f() { a2x_coll_free_T99(&mut x); }")
            .expect_err("unresolved a2x_coll_free_T* must fail closed");
        assert_eq!(err.code, "a2r.module.unresolved-free");
        assert!(err.detail.contains("a2x_coll_free_T99"));
    }
}

fn text_wrapper(name: &str, symbol: &str) -> String {
    let ordinal = symbol
        .strip_prefix("a2r.text.")
        .and_then(|rest| rest.strip_suffix(".v1"))
        .unwrap_or("0");
    format!(
        "#[export_name = \"{symbol}\"]\npub extern \"C\" fn a2r_text_{ordinal}(out: *mut u8, cap: i32) -> i32 {{\n    \
         match {name}() {{\n        Ok(mut s) => {{\n            let bytes = s.as_str().as_bytes();\n            let len = bytes.len();\n            if len > cap as usize {{ return -(len as i32); }}\n            if len > 0 && !out.is_null() {{ unsafe {{ std::ptr::copy_nonoverlapping(bytes.as_ptr(), out, len); }} }}\n            a2x_str_free(&mut s);\n            len as i32\n        }}\n        Err(_) => i32::MIN + 1,\n    }}\n}}\n\n"
    )
}
