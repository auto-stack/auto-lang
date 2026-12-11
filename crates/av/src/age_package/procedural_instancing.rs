use std::collections::BTreeSet;

use ace_core::atom_text::Span;
use ace_av_core::contract::{
    Value, AV_DYNAMIC_PROFILE, MIR_DYNAMIC_SCHEMA, SHARED_COLLECTION_ARGS_CAPABILITY,
};
use ace_av_core::mir::{
    BinOp, CalleeRef, FnSig, ListTypeRef, MirBlock, MirConst, MirFieldDef, MirFunction, MirInstr,
    MirModule, MirSlot, MirType, RecordTypeRef, SlotKind, Terminator,
};
use ace_core::source::age_package::{
    AgePackageCompilation, AgePackageComponent, AgePackageDescription, AgeSceneElement,
    AgeSceneRow,
};
use ace_core::source::age_resources::{MAX_INSTANCED_BATCH, MAX_SURFACE_INSTANCES};
use ace_core::source::ast::ExprKind;
use ace_lowering::lower_checked_age_package;

use super::live_view;
use super::scene_values::{has, SceneValues};
use super::{execute_value_module, ExecLimits};

#[derive(Clone, Debug, PartialEq)]
pub struct ObservedPrimitiveSpec {
    pub kind: String,
    pub width: Option<f32>,
    pub height: Option<f32>,
    pub depth: Option<f32>,
    pub radius: Option<f32>,
    pub radius_top: Option<f32>,
    pub radius_bottom: Option<f32>,
    pub tube: Option<f32>,
    pub segments: Option<i32>,
    pub width_segments: Option<i32>,
    pub height_segments: Option<i32>,
    pub radial_segments: Option<i32>,
    pub cap_segments: Option<i32>,
    pub tubular_segments: Option<i32>,
    pub double_sided: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ObservedPrimitive3d {
    pub name: String,
    pub span: Span,
    pub pickable: bool,
    pub view_space: bool,
    pub spec: ObservedPrimitiveSpec,
    pub position: [f32; 3],
    pub rotation: [f32; 3],
    pub scale: [f32; 3],
    pub color: [f32; 3],
    pub metallic: f32,
    pub roughness: f32,
    pub emissive: [f32; 3],
    pub opacity: f32,
    pub transparent: bool,
    pub blending: String,
    pub normal_scale: f32,
    pub albedo_map: Option<String>,
    pub normal_map: Option<String>,
    pub roughness_map: Option<String>,
    pub metallic_map: Option<String>,
    pub emissive_map: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ObservedInstancedMesh {
    pub name: String,
    pub span: Span,
    pub pickable: bool,
    pub spec: ObservedPrimitiveSpec,
    pub count: usize,
    pub time: f32,
    pub transforms: Vec<[f32; 16]>,
    pub colors: Vec<[f32; 3]>,
    pub metallic: f32,
    pub roughness: f32,
    pub emissive: [f32; 3],
    pub opacity: f32,
    pub transparent: bool,
    pub blending: String,
    pub normal_scale: f32,
    pub albedo_map: Option<String>,
    pub normal_map: Option<String>,
    pub roughness_map: Option<String>,
    pub metallic_map: Option<String>,
    pub emissive_map: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ObservedProceduralScene {
    pub module: String,
    pub primitives: Vec<ObservedPrimitive3d>,
    pub instanced: Vec<ObservedInstancedMesh>,
}

/// Scale AV step and slot-byte budgets cleanly for large instanced batches.
pub fn procedural_instancing_limits(count: usize, base: &ExecLimits) -> ExecLimits {
    let mut out = base.clone();
    let scaled_steps = (count as u64).saturating_mul(2_500).max(2_000_000);
    let scaled_bytes = count.saturating_mul(2_048).max(8 * 1024 * 1024);
    out.max_steps = out.max_steps.max(scaled_steps);
    out.max_slot_bytes = out.max_slot_bytes.max(scaled_bytes);
    out
}

/// Evaluate checked `primitive3d` and `instancedMesh` rows in the selected AV
/// component/instance, running each `instancedMesh` transform/color batch in a
/// single AV execution.
pub fn observe_procedural_instancing(
    compiled: &AgePackageCompilation,
    component_index: usize,
    instance: usize,
    time_override: Option<f32>,
    limits: &ExecLimits,
) -> Result<Option<ObservedProceduralScene>, String> {
    let component = compiled
        .description
        .components
        .get(component_index)
        .ok_or("source.age.procedural-component: unknown package component")?;
    let mut values = SceneValues::new(compiled, component, instance, limits, "procedural");
    let mut base_mir: Option<MirModule> = None;
    let module_name = component.module.clone();
    project_procedural_values(
        component,
        time_override,
        &mut values,
        |row_name, attr_name, count, time, width| {
            let batch_limits = procedural_instancing_limits(count, limits);
            let fn_def =
                resolve_row_fn_def(compiled, component, instance, row_name, attr_name)?;
            let mir = get_or_lower_mir(compiled, &fn_def, &mut base_mir)?;
            run_batch_fn(mir, &fn_def, count, time, width, &batch_limits)
                .map_err(|err| format!("{module_name}: {row_name}.{attr_name}: {err}"))
        },
    )
}

/// Project checked `primitive3d` and `instancedMesh` rows from any backend
/// (`AV`, `AC`, or `A2R`) via host-provided scalar and per-instance batch readers.
pub fn project_procedural_instancing<R, B>(
    description: &AgePackageDescription,
    component_index: usize,
    time_override: Option<f32>,
    mut read: R,
    batch: B,
) -> Result<Option<ObservedProceduralScene>, String>
where
    R: FnMut(&str, &str, Option<usize>) -> Result<Value, String>,
    B: FnMut(&str, &str, usize, f32, usize) -> Result<Vec<Vec<f32>>, String>,
{
    let component = description
        .components
        .get(component_index)
        .ok_or("source.age.procedural-component: unknown package component")?;
    let mut values = SceneValues::host(component, "procedural", &mut read);
    project_procedural_values(component, time_override, &mut values, batch)
}

fn project_procedural_values<B>(
    component: &AgePackageComponent,
    time_override: Option<f32>,
    values: &mut SceneValues<'_>,
    mut batch: B,
) -> Result<Option<ObservedProceduralScene>, String>
where
    B: FnMut(&str, &str, usize, f32, usize) -> Result<Vec<Vec<f32>>, String>,
{
    let has_rows = component.scene.iter().any(|row| {
        matches!(
            &row.element,
            AgeSceneElement::Primitive3d { .. } | AgeSceneElement::InstancedMesh { .. }
        )
    });
    if !has_rows {
        return Ok(None);
    }

    if let Some(t) = time_override {
        if !t.is_finite() {
            return Err("source.age.procedural-nonfinite: time override must be finite".into());
        }
    }

    let mut primitives = Vec::new();
    let mut instanced = Vec::new();
    let mut total_instances = 0usize;

    for row in &component.scene {
        match &row.element {
            AgeSceneElement::Primitive3d { kind } => {
                total_instances = total_instances
                    .checked_add(1)
                    .filter(|n| *n <= MAX_SURFACE_INSTANCES)
                    .ok_or_else(|| {
                        format!(
                            "source.age.procedural-budget: total surface instances exceed {MAX_SURFACE_INSTANCES}"
                        )
                    })?;
                let spec = read_primitive_spec(kind, row, values)?;
                let position = if has(row, "position") {
                    values.vector(row, "position")?
                } else {
                    [0.0, 0.0, 0.0]
                };
                let rotation = if has(row, "rotation") {
                    values.vector(row, "rotation")?
                } else {
                    [0.0, 0.0, 0.0]
                };
                let scale = if has(row, "scale") {
                    values.vector(row, "scale")?
                } else {
                    [1.0, 1.0, 1.0]
                };
                let color = if has(row, "color") {
                    values.vector(row, "color")?
                } else {
                    [0.85, 0.85, 0.85]
                };
                let pbr = read_surface_pbr(row, values)?;
                primitives.push(ObservedPrimitive3d {
                    name: row.name.clone(),
                    span: row.span,
                    pickable: has(row, "pickable") && values.boolean(row, "pickable")?,
                    view_space: has(row, "view_space") && values.boolean(row, "view_space")?,
                    spec,
                    position,
                    rotation,
                    scale,
                    color,
                    metallic: pbr.metallic,
                    roughness: pbr.roughness,
                    emissive: pbr.emissive,
                    opacity: pbr.opacity,
                    transparent: pbr.transparent,
                    blending: pbr.blending,
                    normal_scale: pbr.normal_scale,
                    albedo_map: pbr.albedo_map,
                    normal_map: pbr.normal_map,
                    roughness_map: pbr.roughness_map,
                    metallic_map: pbr.metallic_map,
                    emissive_map: pbr.emissive_map,
                });
            }
            AgeSceneElement::InstancedMesh { kind, color_is_fn } => {
                let spec = read_primitive_spec(kind, row, values)?;
                let count_i32 = read_int(values, row, "count")?;
                if count_i32 <= 0 || (count_i32 as usize) > MAX_INSTANCED_BATCH {
                    return Err(format!(
                        "source.age.procedural-budget: `{}` count {} outside 1..={MAX_INSTANCED_BATCH}",
                        row.name, count_i32
                    ));
                }
                let count = count_i32 as usize;
                total_instances = total_instances
                    .checked_add(count)
                    .filter(|n| *n <= MAX_SURFACE_INSTANCES)
                    .ok_or_else(|| {
                        format!(
                            "source.age.procedural-budget: total surface instances exceed {MAX_SURFACE_INSTANCES}"
                        )
                    })?;
                let time = match time_override {
                    Some(t) => t,
                    None if has(row, "time") => values.float(row, "time", None)?,
                    None => 0.0,
                };

                let raw_transforms = batch(&row.name, "transform", count, time, 16)?;
                if raw_transforms.len() != count {
                    return Err(format!(
                        "{}: {}.transform returned {} items, expected {count}",
                        component.module,
                        row.name,
                        raw_transforms.len()
                    ));
                }
                let transforms = raw_transforms
                    .into_iter()
                    .enumerate()
                    .map(|(i, cols)| {
                        if cols.len() != 16 || cols.iter().any(|v| !v.is_finite()) {
                            return Err(format!(
                                "source.age.procedural-nonfinite: `{}` transform[{i}] contains non-finite value",
                                row.name
                            ));
                        }
                        let mut m = [0.0_f32; 16];
                        m.copy_from_slice(&cols);
                        Ok(m)
                    })
                    .collect::<Result<Vec<_>, _>>()?;

                let colors = if *color_is_fn {
                    let raw_colors = batch(&row.name, "color", count, time, 3)?;
                    if raw_colors.len() != count {
                        return Err(format!(
                            "{}: {}.color returned {} items, expected {count}",
                            component.module,
                            row.name,
                            raw_colors.len()
                        ));
                    }
                    raw_colors
                        .into_iter()
                        .enumerate()
                        .map(|(i, cols)| {
                            if cols.len() != 3 || cols.iter().any(|v| !v.is_finite()) {
                                return Err(format!(
                                    "source.age.procedural-nonfinite: `{}` color[{i}] contains non-finite value",
                                    row.name
                                ));
                            }
                            Ok([cols[0], cols[1], cols[2]])
                        })
                        .collect::<Result<Vec<_>, _>>()?
                } else if has(row, "color") {
                    let c = values.vector(row, "color")?;
                    vec![c; count]
                } else {
                    vec![[0.85, 0.85, 0.85]; count]
                };

                let pbr = read_surface_pbr(row, values)?;
                instanced.push(ObservedInstancedMesh {
                    name: row.name.clone(),
                    span: row.span,
                    pickable: has(row, "pickable") && values.boolean(row, "pickable")?,
                    spec,
                    count,
                    time,
                    transforms,
                    colors,
                    metallic: pbr.metallic,
                    roughness: pbr.roughness,
                    emissive: pbr.emissive,
                    opacity: pbr.opacity,
                    transparent: pbr.transparent,
                    blending: pbr.blending,
                    normal_scale: pbr.normal_scale,
                    albedo_map: pbr.albedo_map,
                    normal_map: pbr.normal_map,
                    roughness_map: pbr.roughness_map,
                    metallic_map: pbr.metallic_map,
                    emissive_map: pbr.emissive_map,
                });
            }
            _ => {}
        }
    }

    Ok(Some(ObservedProceduralScene {
        module: component.module.clone(),
        primitives,
        instanced,
    }))
}

fn read_opt_float(
    values: &mut SceneValues<'_>,
    row: &ace_core::source::age_package::AgeSceneRow,
    key: &str,
) -> Result<Option<f32>, String> {
    if has(row, key) {
        Ok(Some(values.float(row, key, None)?))
    } else {
        Ok(None)
    }
}

struct SurfacePbrProps {
    metallic: f32,
    roughness: f32,
    emissive: [f32; 3],
    opacity: f32,
    transparent: bool,
    blending: String,
    normal_scale: f32,
    albedo_map: Option<String>,
    normal_map: Option<String>,
    roughness_map: Option<String>,
    metallic_map: Option<String>,
    emissive_map: Option<String>,
}

fn read_str_attr(row: &AgeSceneRow, key: &str) -> Option<String> {
    row.attrs.iter().find(|(k, _)| k == key).and_then(|(_, expr)| {
        if let ExprKind::StrLit(s) = &expr.kind {
            Some(s.clone())
        } else {
            None
        }
    })
}

fn read_surface_pbr(
    row: &AgeSceneRow,
    values: &mut SceneValues<'_>,
) -> Result<SurfacePbrProps, String> {
    let metallic = if has(row, "metallic") {
        let m = values.float(row, "metallic", None)?;
        if !(0.0..=1.0).contains(&m) {
            return Err(format!(
                "source.age.lighting-domain: `{}`.metallic ({m}) must be in [0, 1]",
                row.name
            ));
        }
        m
    } else {
        0.0
    };
    let roughness = if has(row, "roughness") {
        let r = values.float(row, "roughness", None)?;
        if !(0.04..=1.0).contains(&r) {
            return Err(format!(
                "source.age.lighting-domain: `{}`.roughness ({r}) must be in [0.04, 1]",
                row.name
            ));
        }
        r
    } else {
        0.55
    };
    let emissive = if has(row, "emissive") {
        values.vector(row, "emissive")?
    } else {
        [0.0, 0.0, 0.0]
    };
    let opacity = if has(row, "opacity") {
        let o = values.float(row, "opacity", None)?;
        if !(0.0..=1.0).contains(&o) {
            return Err(format!(
                "source.age.postfx-domain: `{}`.opacity ({o}) must be in [0, 1]",
                row.name
            ));
        }
        o
    } else {
        1.0
    };
    let transparent = if has(row, "transparent") {
        values.boolean(row, "transparent")?
    } else {
        false
    };
    let blending = read_str_attr(row, "blending").unwrap_or_else(|| "opaque".to_string());
    let normal_scale = if has(row, "normal_scale") {
        let ns = values.float(row, "normal_scale", None)?;
        if !(0.0..=4.0).contains(&ns) {
            return Err(format!(
                "source.age.postfx-domain: `{}`.normal_scale ({ns}) must be in [0, 4]",
                row.name
            ));
        }
        ns
    } else {
        1.0
    };
    Ok(SurfacePbrProps {
        metallic,
        roughness,
        emissive,
        opacity,
        transparent,
        blending,
        normal_scale,
        albedo_map: read_str_attr(row, "albedo_map"),
        normal_map: read_str_attr(row, "normal_map"),
        roughness_map: read_str_attr(row, "roughness_map"),
        metallic_map: read_str_attr(row, "metallic_map"),
        emissive_map: read_str_attr(row, "emissive_map"),
    })
}

fn read_int(
    values: &mut SceneValues<'_>,
    row: &ace_core::source::age_package::AgeSceneRow,
    key: &str,
) -> Result<i32, String> {
    match values.read(row, key, None)? {
        Value::I32(value) => Ok(value),
        _ => Err(values.error(row, key, "expected Int")),
    }
}

fn read_opt_int(
    values: &mut SceneValues<'_>,
    row: &ace_core::source::age_package::AgeSceneRow,
    key: &str,
) -> Result<Option<i32>, String> {
    if has(row, key) {
        Ok(Some(read_int(values, row, key)?))
    } else {
        Ok(None)
    }
}

fn read_bool(
    values: &mut SceneValues<'_>,
    row: &ace_core::source::age_package::AgeSceneRow,
    key: &str,
    default: bool,
) -> Result<bool, String> {
    if !has(row, key) {
        return Ok(default);
    }
    match values.read(row, key, None)? {
        Value::Bool(value) => Ok(value),
        _ => Err(values.error(row, key, "expected Bool")),
    }
}

fn read_primitive_spec(
    kind: &str,
    row: &ace_core::source::age_package::AgeSceneRow,
    values: &mut SceneValues<'_>,
) -> Result<ObservedPrimitiveSpec, String> {
    Ok(ObservedPrimitiveSpec {
        kind: kind.to_string(),
        width: read_opt_float(values, row, "width")?,
        height: read_opt_float(values, row, "height")?,
        depth: read_opt_float(values, row, "depth")?,
        radius: read_opt_float(values, row, "radius")?,
        radius_top: read_opt_float(values, row, "radius_top")?,
        radius_bottom: read_opt_float(values, row, "radius_bottom")?,
        tube: read_opt_float(values, row, "tube")?,
        segments: read_opt_int(values, row, "segments")?,
        width_segments: read_opt_int(values, row, "width_segments")?,
        height_segments: read_opt_int(values, row, "height_segments")?,
        radial_segments: read_opt_int(values, row, "radial_segments")?,
        cap_segments: read_opt_int(values, row, "cap_segments")?,
        tubular_segments: read_opt_int(values, row, "tubular_segments")?,
        double_sided: read_bool(values, row, "double_sided", false)?,
    })
}

fn resolve_row_fn_def(
    compiled: &AgePackageCompilation,
    component: &AgePackageComponent,
    instance: usize,
    row_name: &str,
    attr: &str,
) -> Result<String, String> {
    let value_fn = component
        .scene_values
        .iter()
        .find(|entry| {
            entry.pbr_instance == Some(instance)
                && entry.row == row_name
                && entry.attr == attr
                && entry.component.is_none()
        })
        .ok_or_else(|| format!("source.age.procedural-binding: missing `{row_name}.{attr}` evaluator"))?;
    let symbol = compiled
        .symbol_of_in(&component.module, &value_fn.fn_name)
        .ok_or_else(|| {
            format!(
                "source.age.procedural-binding: missing symbol for `{}`",
                value_fn.fn_name
            )
        })?;
    Ok(format!("d_{symbol}"))
}

fn get_or_lower_mir<'a>(
    compiled: &AgePackageCompilation,
    entry_def: &str,
    cache: &'a mut Option<MirModule>,
) -> Result<&'a MirModule, String> {
    if cache.is_none() {
        let lowered = lower_checked_age_package(&compiled.checked, entry_def, 0x981)
            .map_err(|err| format!("lower `{entry_def}`: {err:?}"))?;
        *cache = Some(lowered);
    }
    Ok(cache.as_ref().expect("populated MIR cache"))
}

fn run_batch_fn(
    base_mir: &MirModule,
    callee_def_id: &str,
    count: usize,
    time: f32,
    expected_fields: usize,
    limits: &ExecLimits,
) -> Result<Vec<Vec<f32>>, String> {
    let mut mir = base_mir.clone();
    let callee_idx = mir
        .funcs
        .iter()
        .position(|f| f.name == callee_def_id)
        .ok_or_else(|| format!("missing lowered evaluator `{callee_def_id}`"))?;
    let callee_sig_idx = mir.funcs[callee_idx].sig;
    let elem_ty = {
        let MirType::Fn(FnSig { params, result }) = &mir.types[callee_sig_idx as usize] else {
            return Err("evaluator has non-function signature".into());
        };
        if params.len() != 2
            || !matches!(mir.types[params[0] as usize], MirType::I32)
            || !matches!(mir.types[params[1] as usize], MirType::F32)
        {
            return Err(format!(
                "source.age.procedural-value: `{callee_def_id}` must take (int, float)"
            ));
        }
        let MirType::Record(rec) = &mir.types[*result as usize] else {
            return Err(format!(
                "source.age.procedural-value: `{callee_def_id}` must return a {}-field float record",
                expected_fields
            ));
        };
        if rec.fields.len() != expected_fields
            || rec
                .fields
                .iter()
                .any(|f| !matches!(mir.types[f.ty as usize], MirType::F32))
        {
            return Err(format!(
                "source.age.procedural-value: `{callee_def_id}` returned wrong record layout (expected {expected_fields} floats)"
            ));
        }
        *result
    };

    mir.owner.schema = MIR_DYNAMIC_SCHEMA.to_string();
    mir.profile = AV_DYNAMIC_PROFILE.to_string();
    let mut caps: BTreeSet<String> = mir.capabilities.iter().cloned().collect();
    for cap in [SHARED_COLLECTION_ARGS_CAPABILITY, "av.aggregates/1"] {
        if caps.insert(cap.to_string()) {
            mir.capabilities.push(cap.to_string());
        }
    }
    for f in &mut mir.funcs {
        f.owner.schema.clone_from(&mir.owner.schema);
    }

    let owner = mir.funcs[callee_idx].owner.clone();
    let source_snapshot = mir.funcs[callee_idx].source_snapshot;

    let i32_ty = mir.intern_type(MirType::I32);
    let f32_ty = mir.intern_type(MirType::F32);
    let bool_ty = mir.intern_type(MirType::Bool);
    let list_ty = mir.intern_type(MirType::List(ListTypeRef { elem: elem_ty }));
    let wrap_name = format!("__age_proc_batch_result_{}", mir.funcs.len());
    let wrap_ty = mir.intern_type(MirType::Record(RecordTypeRef {
        owner_module: owner.module.clone(),
        name: wrap_name.clone(),
        fields: vec![MirFieldDef {
            name: "value".into(),
            ty: list_ty,
        }],
    }));
    let driver_sig = mir.intern_type(MirType::Fn(FnSig {
        params: Vec::new(),
        result: wrap_ty,
    }));

    let c_zero = mir.intern_const(MirConst::I32(0));
    let c_count = mir.intern_const(MirConst::I32(count as i32));
    let c_one = mir.intern_const(MirConst::I32(1));
    let c_time = mir.intern_const(MirConst::F32Bits(time.to_bits()));

    // Slots:
    // 0: list (Local)
    // 1: idx (Local)
    // 2: limit (Temp)
    // 3: one (Temp)
    // 4: time_slot (Temp)
    // 5: cond (Temp)
    // 6: item (Temp)
    // 7: next_idx (Temp)
    // 8: out (Temp)
    let slots = vec![
        MirSlot {
            kind: SlotKind::Local,
            ty: list_ty,
            name: Some("__list".into()),
        },
        MirSlot {
            kind: SlotKind::Local,
            ty: i32_ty,
            name: Some("__idx".into()),
        },
        MirSlot {
            kind: SlotKind::Temp,
            ty: i32_ty,
            name: None,
        },
        MirSlot {
            kind: SlotKind::Temp,
            ty: i32_ty,
            name: None,
        },
        MirSlot {
            kind: SlotKind::Temp,
            ty: f32_ty,
            name: None,
        },
        MirSlot {
            kind: SlotKind::Temp,
            ty: bool_ty,
            name: None,
        },
        MirSlot {
            kind: SlotKind::Temp,
            ty: elem_ty,
            name: None,
        },
        MirSlot {
            kind: SlotKind::Temp,
            ty: i32_ty,
            name: None,
        },
        MirSlot {
            kind: SlotKind::Temp,
            ty: wrap_ty,
            name: None,
        },
    ];

    let blocks = vec![
        MirBlock {
            instrs: vec![
                MirInstr::ListNew {
                    dst: 0,
                    list_ty,
                    cap: count as u32,
                },
                MirInstr::Const {
                    dst: 1,
                    value: c_zero,
                },
                MirInstr::Const {
                    dst: 2,
                    value: c_count,
                },
                MirInstr::Const {
                    dst: 3,
                    value: c_one,
                },
                MirInstr::Const {
                    dst: 4,
                    value: c_time,
                },
            ],
            term: Terminator::Jump { target: 1 },
        },
        MirBlock {
            instrs: vec![MirInstr::Bin {
                op: BinOp::LtI32,
                dst: 5,
                lhs: 1,
                rhs: 2,
            }],
            term: Terminator::Branch {
                cond: 5,
                then: 2,
                else_: 3,
            },
        },
        MirBlock {
            instrs: vec![
                MirInstr::Call {
                    callee: CalleeRef::Func(callee_idx as u32),
                    dst: 6,
                    args: vec![1, 4],
                },
                MirInstr::ListPush { root: 0, value: 6 },
                MirInstr::Bin {
                    op: BinOp::AddI32,
                    dst: 7,
                    lhs: 1,
                    rhs: 3,
                },
                MirInstr::Copy { dst: 1, src: 7 },
            ],
            term: Terminator::Jump { target: 1 },
        },
        MirBlock {
            instrs: vec![MirInstr::Aggregate {
                dst: 8,
                record_ty: wrap_ty,
                operands: vec![0],
            }],
            term: Terminator::Return { value: 8 },
        },
    ];

    let driver_name = format!("d_{wrap_name}");
    mir.entry = mir.funcs.len() as u32;
    mir.funcs.push(MirFunction {
        owner,
        name: driver_name.clone(),
        sig: driver_sig,
        slots,
        blocks,
        entry: 0,
        source_snapshot,
        spans: Vec::new(),
        env: None,
    });

    live_view::retain_entry_closure(&mut mir)?;
    let value = execute_value_module(&mir, &driver_name, limits)?;
    let list = match value {
        Value::Record(record) => match record.fields.as_slice() {
            [Value::List(list)] => list.clone(),
            _ => return Err("batch evaluator did not return its list field".into()),
        },
        _ => return Err("batch evaluator did not return a record result".into()),
    };
    let buf = list
        .rc
        .try_borrow()
        .map_err(|_| "failed to borrow evaluated batch list".to_string())?;
    let mut out = Vec::with_capacity(buf.elems.len());
    for elem in &buf.elems {
        let Value::Record(rec) = elem else {
            return Err("batch element was not a record".into());
        };
        let mut floats = Vec::with_capacity(expected_fields);
        for f in &rec.fields {
            let Value::F32(v) = f else {
                return Err("batch record field was not f32".into());
            };
            floats.push(*v);
        }
        out.push(floats);
    }
    Ok(out)
}
