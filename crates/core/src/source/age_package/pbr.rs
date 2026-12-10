use super::{typed_scene_fn, AgeSceneValueFn};
use crate::atom_text::Diagnostic;
use crate::source::age_component::{
    rename_expr, ComponentNode, ComponentSceneAttr, ComponentSceneInstance, FieldBinding,
};
use crate::source::age_h0::text_diag;
use crate::source::age_resources::{
    is_opaque_pbr_row, scene_attr_value_kind, AttrValueKind, CAP_AGE3D_LIGHTING_ENV,
    CAP_AGE3D_OPAQUE_PBR, MAX_PBR_LIGHTS, MAX_PBR_MATERIALS,
};
use crate::source::ast::{
    Arg, Expr, ExprKind, FnItem, Ident, Param, ParamMode, TypeAnn, TypeRef, TypeWord,
};
use std::collections::BTreeSet;

fn typed_parts(
    attr: &ComponentSceneAttr,
    kind: AttrValueKind,
) -> Result<Vec<(Option<usize>, &Expr)>, Vec<Diagnostic>> {
    let values = match (kind, &attr.value.kind) {
        (
            AttrValueKind::PbrVec3
            | AttrValueKind::ProceduralVec3
            | AttrValueKind::LightingVec3
            | AttrValueKind::InteractionTarget,
            ExprKind::TupleLit(parts),
        ) if parts.len() == 3 => parts
            .iter()
            .enumerate()
            .map(|(i, expr)| (Some(i), expr))
            .collect(),
        (
            AttrValueKind::PbrVec3
            | AttrValueKind::ProceduralVec3
            | AttrValueKind::LightingVec3
            | AttrValueKind::InteractionTarget,
            _,
        ) => {
            return Err(vec![text_diag(
                "source.age.pbr-value",
                format!("`{}` requires three Float expressions", attr.key),
                attr.value.span,
            )])
        }
        (AttrValueKind::ProceduralColor, ExprKind::TupleLit(parts)) if parts.len() == 3 => parts
            .iter()
            .enumerate()
            .map(|(i, expr)| (Some(i), expr))
            .collect(),
        (AttrValueKind::ProceduralColor, _) => Vec::new(),
        _ => vec![(None, &attr.value)],
    };
    Ok(values)
}

fn value_type(kind: AttrValueKind) -> (TypeWord, &'static str) {
    match kind {
        AttrValueKind::ClipText => (TypeWord::StrOwned, "clip"),
        AttrValueKind::ClipFlag | AttrValueKind::ProceduralBool | AttrValueKind::PostFxBool
        | AttrValueKind::InteractionBool => {
            (TypeWord::Bool, "clip")
        }
        AttrValueKind::ClipFloat
        | AttrValueKind::ProceduralFloat
        | AttrValueKind::LightingFloat
        | AttrValueKind::PostFxFloat => (TypeWord::Float, "clip"),
        AttrValueKind::ClipIndex | AttrValueKind::ProceduralInt => (TypeWord::I32, "clip"),
        AttrValueKind::PbrIndex => (TypeWord::I32, "pbr"),
        _ => (TypeWord::Float, "pbr"),
    }
}

pub(crate) fn stateful_scene_value_functions(
    node: &ComponentNode,
    node_index: usize,
    instances: usize,
    row: &ComponentSceneInstance,
    attr: &ComponentSceneAttr,
    kind: AttrValueKind,
    name: &str,
) -> Result<Vec<(AgeSceneValueFn, FnItem)>, Vec<Diagnostic>> {
    let values = typed_parts(attr, kind)?;
    let (ty, profile) = value_type(kind);
    let mut evaluators = Vec::new();
    for instance in 0..instances {
        let binding = FieldBinding::state_at(node_index, instance, node);
        for &(component, value) in &values {
            let value = rename_expr(value, binding, &node.fields)?;
            let fn_name = format!("{name}_{profile}_{instance}_{}", component.unwrap_or(0));
            let function = typed_scene_fn(
                &fn_name,
                &value,
                value.span,
                Vec::new(),
                TypeRef::Builtin(ty),
            );
            evaluators.push((
                AgeSceneValueFn {
                    row: row.name.clone(),
                    attr: attr.key.clone(),
                    component,
                    fn_name,
                    params: 0,
                    pbr_instance: Some(instance),
                },
                function,
            ));
        }
    }
    Ok(evaluators)
}

/// Source coordinates and the type of one read from an event-program root.
#[derive(Clone, Debug)]
pub struct EventSceneValue {
    pub row: String,
    pub attr: String,
    pub axis: Option<usize>,
    pub def_id: String,
    pub ty: TypeWord,
}

/// Source coordinates and record width (`16` for `Mat4`, `3` for `Vec3`) of
/// one per-instance batch evaluator function `(int, float) -> Record`.
#[derive(Clone, Debug)]
pub struct EventBatchValue {
    pub row: String,
    pub attr: String,
    pub width: usize,
    pub def_id: String,
}

pub(crate) fn model_pose_value_kind(attr: &ComponentSceneAttr) -> Option<AttrValueKind> {
    match attr.key.as_str() {
        "position" => Some(AttrValueKind::LightingVec3),
        "scale" if matches!(&attr.value.kind, ExprKind::TupleLit(_)) => {
            Some(AttrValueKind::LightingVec3)
        }
        "scale" | "yaw" | "pitch" => Some(AttrValueKind::LightingFloat),
        _ => None,
    }
}

pub(crate) fn has_extended_model_pose(node: &ComponentNode) -> bool {
    node.view.scene_components.iter().any(|row| {
        matches!(row.kind.as_str(), "physicsWorld3d" | "particleEmitter3d")
            || (row.kind == "model3d" && row.attrs.iter().any(|attr| {
                attr.key == "deform" && matches!(attr.value.kind, ExprKind::BoolLit(true))
            }))
    })
}

pub(crate) fn event_scene_value_functions(
    node: &ComponentNode,
) -> Result<Vec<(EventSceneValue, FnItem)>, Vec<Diagnostic>> {
    let mut values = Vec::new();
    let reads_model_pose = has_extended_model_pose(node) || node.view.scene_components.iter().any(|row| {
        row.kind == "cameraController3d"
            || (super::super::age_resources::supports_pickable(&row.kind)
                && row.attrs.iter().any(|attr| attr.key == "pickable"))
    });
    for row in &node.view.scene_components {
        for attr in &row.attrs {
            let kind = scene_attr_value_kind(&row.kind, &attr.key);
            let kind = if reads_model_pose && row.kind == "model3d" && kind == Some(AttrValueKind::Value) {
                model_pose_value_kind(attr).or(kind)
            } else {
                kind
            };
            let Some(
                kind @ (AttrValueKind::PbrVec3
                | AttrValueKind::PbrFloat
                | AttrValueKind::PbrIndex
                | AttrValueKind::ClipText
                | AttrValueKind::ClipFlag
                | AttrValueKind::ClipFloat
                | AttrValueKind::ClipIndex
                | AttrValueKind::ProceduralFloat
                | AttrValueKind::ProceduralInt
                | AttrValueKind::ProceduralBool
                | AttrValueKind::ProceduralVec3
                | AttrValueKind::ProceduralColor
                | AttrValueKind::LightingFloat
                | AttrValueKind::LightingVec3
                | AttrValueKind::InteractionTarget
                | AttrValueKind::InteractionBool
                | AttrValueKind::PostFxFloat
                | AttrValueKind::PostFxBool),
            ) = kind
            else {
                continue;
            };
            if kind == AttrValueKind::ProceduralColor
                && row.kind == "instancedMesh"
                && !matches!(&attr.value.kind, ExprKind::TupleLit(_))
            {
                continue;
            }
            let (ty, _) = value_type(kind);
            let converted;
            let attr = if kind == AttrValueKind::InteractionTarget {
                converted = super::lighting_env::interaction_target_attr(attr);
                &converted
            } else {
                attr
            };
            for (axis, expression) in typed_parts(attr, kind)? {
                let expression = rename_expr(expression, FieldBinding::GlobalCell, &node.fields)?;
                let name = format!("__age_ev_scene_{}", values.len());
                let function = typed_scene_fn(
                    &name,
                    &expression,
                    expression.span,
                    Vec::new(),
                    TypeRef::Builtin(ty),
                );
                values.push((
                    EventSceneValue {
                        row: row.name.clone(),
                        attr: attr.key.clone(),
                        axis,
                        def_id: crate::source::adapter::free_fn_def_id(&name),
                        ty,
                    },
                    function,
                ));
            }
        }
    }
    Ok(values)
}

pub(crate) fn event_batch_value_functions(
    node: &ComponentNode,
) -> Result<Vec<(EventBatchValue, FnItem)>, Vec<Diagnostic>> {
    let mut batches = Vec::new();
    for row in &node.view.scene_components {
        if row.kind != "instancedMesh" {
            continue;
        }
        for attr in &row.attrs {
            let (width, ret_type_name) = match attr.key.as_str() {
                "transform" => (16usize, "math3d.Mat4"),
                "color" if matches!(&attr.value.kind, ExprKind::Var(_) | ExprKind::Field { .. }) => {
                    (3usize, "math3d.Vec3")
                }
                _ => continue,
            };
            let span = attr.value.span;
            let i_arg = Arg::Pos(Expr {
                span,
                kind: ExprKind::Var(Ident {
                    name: "__i".into(),
                    span,
                }),
            });
            let t_arg = Arg::Pos(Expr {
                span,
                kind: ExprKind::Var(Ident {
                    name: "__t".into(),
                    span,
                }),
            });
            let call_expr = match &attr.value.kind {
                ExprKind::Var(callee) => Expr {
                    span,
                    kind: ExprKind::Call {
                        callee: callee.clone(),
                        args: vec![i_arg, t_arg],
                    },
                },
                ExprKind::Field { base, name: field } => Expr {
                    span,
                    kind: ExprKind::MethodCall {
                        recv: base.clone(),
                        name: field.clone(),
                        args: vec![i_arg, t_arg],
                        instance: None,
                    },
                },
                _ => continue,
            };
            let fn_name = format!("__age_ev_batch_{}", batches.len());
            let params = vec![
                Param {
                    name: Ident {
                        name: "__i".into(),
                        span,
                    },
                    ty: TypeAnn {
                        kind: TypeRef::Builtin(TypeWord::I32),
                        span,
                    },
                    mode: ParamMode::Default,
                    default: None,
                    span,
                },
                Param {
                    name: Ident {
                        name: "__t".into(),
                        span,
                    },
                    ty: TypeAnn {
                        kind: TypeRef::Builtin(TypeWord::Float),
                        span,
                    },
                    mode: ParamMode::Default,
                    default: None,
                    span,
                },
            ];
            let ret = TypeRef::Record(Ident {
                name: ret_type_name.to_string(),
                span,
            });
            let function = typed_scene_fn(&fn_name, &call_expr, span, params, ret);
            batches.push((
                EventBatchValue {
                    row: row.name.clone(),
                    attr: attr.key.clone(),
                    width,
                    def_id: crate::source::adapter::free_fn_def_id(&fn_name),
                },
                function,
            ));
        }
    }
    Ok(batches)
}

/// Validate the topology in the shared front door, before any host sees it.
pub(super) fn check_profile(
    rows: &[ComponentSceneInstance],
    capabilities: &[String],
) -> Result<(), Diagnostic> {
    let Some(profile) = rows.iter().find(|row| {
        is_opaque_pbr_row(&row.kind)
            || (row.kind == "model3d" && row.attrs.iter().any(|attr| attr.key == "pbr"))
    }) else {
        return Ok(());
    };
    let has_pbr_specific = rows.iter().any(|row| {
        matches!(row.kind.as_str(), "pbrMaterial" | "directionalSet")
            || (row.kind == "model3d" && row.attrs.iter().any(|attr| attr.key == "pbr"))
    });
    if capabilities.iter().any(|cap| cap == CAP_AGE3D_LIGHTING_ENV) && !has_pbr_specific {
        return Ok(());
    }
    let diagnostic = |row: &ComponentSceneInstance, detail: &str| {
        text_diag("source.age.pbr-unsupported", detail, row.span)
    };
    if !capabilities.iter().any(|cap| cap == CAP_AGE3D_OPAQUE_PBR) {
        return Err(text_diag(
            "source.age.pbr-capability",
            "opaque PBR requires age3d.opaque-pbr.v1",
            profile.span,
        ));
    }
    let materials: BTreeSet<_> = rows
        .iter()
        .filter(|row| row.kind == "pbrMaterial")
        .map(|row| row.name.as_str())
        .collect();
    if materials.len() > MAX_PBR_MATERIALS {
        return Err(text_diag(
            "source.age.pbr-budget",
            "opaque PBR material count exceeds its budget",
            profile.span,
        ));
    }
    let mut names = BTreeSet::new();
    let mut lights = 0;
    let mut set = false;
    let mut models = 0;
    for row in rows {
        if !names.insert(row.name.as_str()) {
            return Err(diagnostic(row, "PBR scene row names must be unique"));
        }
        let required: &[_] = match row.kind.as_str() {
            "pbrMaterial" => {
                if row.name == "imported" {
                    return Err(diagnostic(
                        row,
                        "imported is reserved for the asset material",
                    ));
                }
                &["base_color_linear", "metallic", "roughness", "emissive"]
            }
            "directionalLight" => {
                lights += 1;
                if lights > MAX_PBR_LIGHTS {
                    return Err(diagnostic(row, "unsupported fifth directional light"));
                }
                &["direction", "color", "energy"]
            }
            "directionalSet" => {
                if std::mem::replace(&mut set, true) {
                    return Err(diagnostic(
                        row,
                        "unsupported multiple directional sets or shadow casters",
                    ));
                }
                &["ambient", "eye"]
            }
            "model3d" => {
                models += 1;
                let Some(material) = row.attrs.iter().find(|attr| attr.key == "pbr") else {
                    return Err(text_diag(
                        "source.age.pbr-material",
                        "model3d in a PBR scene requires a material binding",
                        row.span,
                    ));
                };
                if !matches!(&material.value.kind, ExprKind::Var(id)
                    if id.name == "imported" || materials.contains(id.name.as_str()))
                {
                    return Err(text_diag(
                        "source.age.pbr-material",
                        "pbr must bind a declared pbrMaterial row or imported",
                        material.value.span,
                    ));
                }
                &["asset", "instance"]
            }
            _ => {
                return Err(diagnostic(
                    row,
                    "opaque PBR requires static scene asset rows",
                ))
            }
        };
        let mut attributes = BTreeSet::new();
        for attr in &row.attrs {
            if !attributes.insert(attr.key.as_str()) {
                return Err(text_diag(
                    "source.age.pbr-unsupported",
                    "unsupported repeated PBR attribute or shadow caster",
                    attr.span,
                ));
            }
        }
        if let Some(missing) = required.iter().find(|key| !attributes.contains(**key)) {
            return Err(text_diag(
                "source.age.pbr-field",
                format!("`{}` requires `{missing}`", row.name),
                row.span,
            ));
        }
    }
    if !set || lights == 0 || models == 0 {
        return Err(diagnostic(
            profile,
            "opaque PBR requires one directionalSet, one to four lights and at least one model",
        ));
    }
    Ok(())
}
