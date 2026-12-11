use super::procedural::{synthesize_scalar, synthesize_vec3};
use super::AgeSceneValueFn;
use crate::atom_text::Diagnostic;
use crate::source::age_component::{ComponentNode, ComponentSceneAttr, ComponentSceneInstance};
use crate::source::age_h0::text_diag;
use crate::source::age_resources::{
    is_env_light_kind, is_fog_mode, is_lighting_env_row, is_raycast_message, supports_pickable, AttrValueKind,
    CAP_AGE3D_INTERACTION_CAMERA, CAP_AGE3D_LIGHTING_ENV, MAX_DIR_LIGHTS, MAX_POINT_LIGHTS,
    MAX_SPOT_LIGHTS,
};
use crate::source::ast::{Expr, ExprKind, FnItem, Ident, TypeWord};
use std::collections::BTreeSet;

pub(crate) fn lighting_env_scene_value_functions(
    node: &ComponentNode,
    node_index: usize,
    instances: usize,
    row: &ComponentSceneInstance,
    attr: &ComponentSceneAttr,
    kind: AttrValueKind,
    name: &str,
) -> Result<Vec<(AgeSceneValueFn, FnItem)>, Vec<Diagnostic>> {
    match kind {
        AttrValueKind::LightingEnvKind
        | AttrValueKind::LightingFogMode
        | AttrValueKind::InteractionLiteral => Ok(Vec::new()),
        AttrValueKind::InteractionBool => {
            synthesize_scalar(node, node_index, instances, row, attr, name, TypeWord::Bool)
        }
        AttrValueKind::LightingFloat => {
            synthesize_scalar(node, node_index, instances, row, attr, name, TypeWord::Float)
        }
        AttrValueKind::LightingVec3 => {
            synthesize_vec3(node, node_index, instances, row, attr, name)
        }
        AttrValueKind::InteractionTarget => {
            let projected = interaction_target_attr(attr);
            synthesize_vec3(node, node_index, instances, row, &projected, name)
        }
        _ => Ok(Vec::new()),
    }
}

pub(super) fn interaction_target_attr(attr: &ComponentSceneAttr) -> ComponentSceneAttr {
    let mut projected = attr.clone();
    if !matches!(&attr.value.kind, ExprKind::TupleLit(_)) {
        let span = attr.value.span;
        projected.value.kind = ExprKind::TupleLit(
            ["x", "y", "z"].into_iter().map(|field| Expr {
                span,
                kind: ExprKind::Field {
                    base: Box::new(attr.value.clone()),
                    name: Ident { name: field.into(), span },
                },
            }).collect(),
        );
    }
    projected
}

fn check_str_enum(
    attr: &ComponentSceneAttr,
    valid: fn(&str) -> bool,
    err_msg: &str,
) -> Result<(), Diagnostic> {
    let ExprKind::StrLit(val) = &attr.value.kind else {
        return Err(text_diag("source.age.lighting-value", err_msg, attr.value.span));
    };
    if !valid(val) {
        return Err(text_diag(
            "source.age.lighting-value",
            format!("{err_msg} (got `{val}`)"),
            attr.value.span,
        ));
    }
    Ok(())
}

pub(super) fn check_interaction_profile(
    node: &ComponentNode,
    capabilities: &[String],
) -> Result<(), Diagnostic> {
    let rows = &node.view.scene_components;
    let enabled = capabilities.iter().any(|cap| cap == CAP_AGE3D_INTERACTION_CAMERA);
    let mut controller_seen = false;
    let mut interaction_seen = false;
    for row in rows {
        let controller = row.kind == "cameraController3d";
        let pickable = row.attrs.iter().find(|attr| attr.key == "pickable" && supports_pickable(&row.kind));
        if !controller && pickable.is_none() {
            continue;
        }
        interaction_seen = true;
        if !enabled {
            return Err(text_diag(
                "source.age.interaction-camera-capability",
                "cameraController3d and pickable require age3d.interaction-camera.v1",
                pickable.map_or(row.span, |attr| attr.span),
            ));
        }
        if rows.iter().filter(|other| other.name == row.name).count() != 1 {
            return Err(text_diag(
                "source.age.interaction-camera-row",
                "interactive scene row names must be unique",
                row.span,
            ));
        }
        if controller && std::mem::replace(&mut controller_seen, true) {
            return Err(text_diag(
                "source.age.interaction-camera-row",
                "at most one cameraController3d is supported per view-3d",
                row.span,
            ));
        }
        let mut keys = BTreeSet::new();
        for attr in &row.attrs {
            if !keys.insert(attr.key.as_str()) {
                return Err(text_diag(
                    "source.age.interaction-camera-attr",
                    format!("duplicate `{}` attribute on `{}`", attr.key, row.name),
                    attr.span,
                ));
            }
            match (controller, attr.key.as_str()) {
                (true, "mode") => check_str_enum(
                    attr,
                    |mode| matches!(mode, "orbit" | "follow" | "first_person" | "fly"),
                    "cameraController3d.mode must be orbit, follow, first_person, or fly",
                )?,
                (true, "target_node")
                    if !matches!(&attr.value.kind, ExprKind::StrLit(name)
                        if rows.iter().filter(|target| &target.name == name).count() == 1
                            && rows.iter().any(|target| &target.name == name
                                && matches!(target.kind.as_str(), "primitive3d" | "model3d"))) =>
                {
                    return Err(text_diag(
                        "source.age.interaction-camera-target",
                        "target_node requires the unique name of a primitive3d or model3d row",
                        attr.value.span,
                    ));
                }
                _ => {}
            }
        }
    }
    if interaction_seen {
        for message in &node.messages {
            if !is_raycast_message(&message.name) {
                continue;
            }
            let payload: Vec<_> = message.payload.iter().map(String::as_str).collect();
            if message.outbound || !matches!(
                payload.as_slice(),
                ["bool", "str" | "Str", "int" | "i32", "Vec3", "Vec3", "float" | "f32"]
            ) {
                return Err(text_diag(
                    "source.age.interaction-camera-payload",
                    format!(
                        "{} requires a local message payload (bool, str, int, Vec3, Vec3, float)",
                        message.name,
                    ),
                    message.span,
                ));
            }
        }
    }
    Ok(())
}

/// Validate `age3d.lighting-env.v1` scene rows in the shared frontdoor before host admission.
pub(super) fn check_profile(
    rows: &[ComponentSceneInstance],
    capabilities: &[String],
) -> Result<(), Diagnostic> {
    let has_lighting_env_cap = capabilities.iter().any(|cap| cap == CAP_AGE3D_LIGHTING_ENV);
    let has_lighting_rows = rows.iter().any(|row| is_lighting_env_row(&row.kind));
    if !has_lighting_rows && !has_lighting_env_cap {
        return Ok(());
    }
    if let Some(first) = rows.iter().find(|row| is_lighting_env_row(&row.kind)) {
        if !has_lighting_env_cap {
            return Err(text_diag(
                "source.age.lighting-capability",
                "hemisphereLight / pointLight / spotLight / sky3d / envLight / fog3d / camera3d require age3d.lighting-env.v1",
                first.span,
            ));
        }
    }

    let mut names = BTreeSet::new();
    let mut dirs = 0usize;
    let mut points = 0usize;
    let mut spots = 0usize;
    let mut hemispheres = 0usize;
    let mut skies = 0usize;
    let mut envs = 0usize;
    let mut fogs = 0usize;
    let mut cameras = 0usize;

    for row in rows {
        let is_lighting_dir = has_lighting_env_cap && row.kind == "directionalLight";
        if !is_lighting_env_row(&row.kind) && !is_lighting_dir {
            continue;
        }
        if !names.insert(row.name.as_str()) {
            return Err(text_diag(
                "source.age.lighting-row",
                format!("lighting-env scene row `{}` must be unique", row.name),
                row.span,
            ));
        }

        let mut attrs = BTreeSet::new();
        for attr in &row.attrs {
            if !attrs.insert(attr.key.as_str()) {
                return Err(text_diag(
                    "source.age.lighting-attr",
                    format!("duplicate `{}` attribute on `{}`", attr.key, row.name),
                    attr.span,
                ));
            }
        }

        match row.kind.as_str() {
            "directionalLight" => {
                dirs += 1;
                if dirs > MAX_DIR_LIGHTS {
                    return Err(text_diag(
                        "source.age.lighting-budget",
                        format!("directionalLight count exceeds {MAX_DIR_LIGHTS}"),
                        row.span,
                    ));
                }
                if !attrs.contains("direction") {
                    return Err(text_diag(
                        "source.age.lighting-field",
                        format!("directionalLight `{}` requires `direction`", row.name),
                        row.span,
                    ));
                }
            }
            "hemisphereLight" => {
                hemispheres += 1;
                if hemispheres > 1 {
                    return Err(text_diag(
                        "source.age.lighting-budget",
                        "at most 1 hemisphereLight is supported per view-3d",
                        row.span,
                    ));
                }
            }
            "pointLight" => {
                points += 1;
                if points > MAX_POINT_LIGHTS {
                    return Err(text_diag(
                        "source.age.lighting-budget",
                        format!("pointLight count exceeds {MAX_POINT_LIGHTS}"),
                        row.span,
                    ));
                }
                if !attrs.contains("position") {
                    return Err(text_diag(
                        "source.age.lighting-field",
                        format!("pointLight `{}` requires `position`", row.name),
                        row.span,
                    ));
                }
            }
            "spotLight" => {
                spots += 1;
                if spots > MAX_SPOT_LIGHTS {
                    return Err(text_diag(
                        "source.age.lighting-budget",
                        format!("spotLight count exceeds {MAX_SPOT_LIGHTS}"),
                        row.span,
                    ));
                }
                if !attrs.contains("position") {
                    return Err(text_diag(
                        "source.age.lighting-field",
                        format!("spotLight `{}` requires `position`", row.name),
                        row.span,
                    ));
                }
            }
            "sky3d" => {
                skies += 1;
                if skies > 1 {
                    return Err(text_diag(
                        "source.age.lighting-budget",
                        "at most 1 sky3d is supported per view-3d",
                        row.span,
                    ));
                }
            }
            "envLight" => {
                envs += 1;
                if envs > 1 {
                    return Err(text_diag(
                        "source.age.lighting-budget",
                        "at most 1 envLight is supported per view-3d",
                        row.span,
                    ));
                }
                if let Some(kind_attr) = row.attrs.iter().find(|a| a.key == "kind") {
                    check_str_enum(
                        kind_attr,
                        is_env_light_kind,
                        "`envLight.kind` requires a string literal (room/sky/studio)",
                    )?;
                }
            }
            "fog3d" => {
                fogs += 1;
                if fogs > 1 {
                    return Err(text_diag(
                        "source.age.lighting-budget",
                        "at most 1 fog3d is supported per view-3d",
                        row.span,
                    ));
                }
                let Some(mode_attr) = row.attrs.iter().find(|a| a.key == "mode") else {
                    return Err(text_diag(
                        "source.age.lighting-field",
                        format!("fog3d `{}` requires `mode` (linear/exp2/height)", row.name),
                        row.span,
                    ));
                };
                check_str_enum(
                    mode_attr,
                    is_fog_mode,
                    "`fog3d.mode` requires a string literal (linear/exp2/height)",
                )?;
            }
            "camera3d" => {
                cameras += 1;
                if cameras > 1 {
                    return Err(text_diag(
                        "source.age.lighting-budget",
                        "at most 1 camera3d is supported per view-3d",
                        row.span,
                    ));
                }
            }
            _ => {}
        }

        for attr in &row.attrs {
            let is_vec3 = matches!(
                (row.kind.as_str(), attr.key.as_str()),
                (
                    "hemisphereLight",
                    "sky_color" | "ground_color"
                ) | ("pointLight", "position" | "color")
                    | ("spotLight", "position" | "target" | "color")
                    | ("sky3d", "sun_direction")
                    | ("envLight", "sky_color" | "ground_color" | "horizon_color")
                    | ("fog3d", "color")
                    | ("camera3d", "eye" | "target")
            );
            if is_vec3 && !matches!(&attr.value.kind, ExprKind::TupleLit(parts) if parts.len() == 3) {
                return Err(text_diag(
                    "source.age.lighting-value",
                    format!("`{}` requires three Float expressions", attr.key),
                    attr.value.span,
                ));
            }
        }
    }
    Ok(())
}
