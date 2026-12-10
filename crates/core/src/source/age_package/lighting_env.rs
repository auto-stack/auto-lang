use super::procedural::{synthesize_scalar, synthesize_vec3};
use super::AgeSceneValueFn;
use crate::atom_text::Diagnostic;
use crate::source::age_component::{ComponentNode, ComponentSceneAttr, ComponentSceneInstance};
use crate::source::age_h0::text_diag;
use crate::source::age_resources::{
    is_env_light_kind, is_fog_mode, is_lighting_env_row, AttrValueKind, CAP_AGE3D_LIGHTING_ENV,
    MAX_DIR_LIGHTS, MAX_POINT_LIGHTS, MAX_SPOT_LIGHTS,
};
use crate::source::ast::{ExprKind, FnItem, TypeWord};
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
        AttrValueKind::LightingEnvKind | AttrValueKind::LightingFogMode => Ok(Vec::new()),
        AttrValueKind::LightingFloat => {
            synthesize_scalar(node, node_index, instances, row, attr, name, TypeWord::Float)
        }
        AttrValueKind::LightingVec3 => {
            synthesize_vec3(node, node_index, instances, row, attr, name)
        }
        _ => Ok(Vec::new()),
    }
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
