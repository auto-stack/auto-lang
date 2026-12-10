use super::procedural::synthesize_scalar;
use super::AgeSceneValueFn;
use crate::atom_text::Diagnostic;
use crate::source::age_component::{ComponentNode, ComponentSceneAttr, ComponentSceneInstance};
use crate::source::age_h0::text_diag;
use crate::source::age_resources::{
    is_blend_mode, is_postfx_row, is_procedural_instancing_row, is_tonemapping_mode, AttrValueKind,
    CAP_AGE3D_MATERIALS_POSTFX,
};
use crate::source::ast::{ExprKind, FnItem, TypeWord};
use std::collections::BTreeSet;
use std::path::{Component, Path};

const POSTFX_SURFACE_KEYS: &[&str] = &[
    "opacity",
    "transparent",
    "blending",
    "normal_scale",
    "albedo_map",
    "normal_map",
    "roughness_map",
    "metallic_map",
    "emissive_map",
];

pub(crate) fn postfx_scene_value_functions(
    node: &ComponentNode,
    node_index: usize,
    instances: usize,
    row: &ComponentSceneInstance,
    attr: &ComponentSceneAttr,
    kind: AttrValueKind,
    name: &str,
) -> Result<Vec<(AgeSceneValueFn, FnItem)>, Vec<Diagnostic>> {
    match kind {
        AttrValueKind::PostFxString => Ok(Vec::new()),
        AttrValueKind::PostFxFloat => {
            synthesize_scalar(node, node_index, instances, row, attr, name, TypeWord::Float)
        }
        AttrValueKind::PostFxBool => {
            synthesize_scalar(node, node_index, instances, row, attr, name, TypeWord::Bool)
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
        return Err(text_diag("source.age.postfx-value", err_msg, attr.value.span));
    };
    if !valid(val) {
        return Err(text_diag(
            "source.age.postfx-value",
            format!("{err_msg} (got `{val}`)"),
            attr.value.span,
        ));
    }
    Ok(())
}

fn check_map_path(attr: &ComponentSceneAttr) -> Result<(), Diagnostic> {
    let ExprKind::StrLit(val) = &attr.value.kind else {
        return Err(text_diag(
            "source.age.postfx-value",
            format!("`{}` requires a non-empty relative path string literal", attr.key),
            attr.value.span,
        ));
    };
    if val.trim().is_empty() || val.contains('\0') {
        return Err(text_diag(
            "source.age.postfx-value",
            format!("`{}` path cannot be empty or contain null bytes", attr.key),
            attr.value.span,
        ));
    }
    if val.starts_with('/') || val.starts_with('\\') || val.contains(':') {
        return Err(text_diag(
            "source.age.postfx-value",
            format!(
                "`{}` must be a relative path inside the project (got `{val}`)",
                attr.key
            ),
            attr.value.span,
        ));
    }
    if Path::new(val).components().any(|c| {
        matches!(
            c,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        )
    }) {
        return Err(text_diag(
            "source.age.postfx-value",
            format!(
                "`{}` path cannot contain `..` or root prefixes (got `{val}`)",
                attr.key
            ),
            attr.value.span,
        ));
    }
    Ok(())
}

/// Validate `age3d.materials-postfx.v1` attributes and `postfx3d` scene rows.
pub(super) fn check_profile(
    rows: &[ComponentSceneInstance],
    capabilities: &[String],
) -> Result<(), Diagnostic> {
    let has_cap = capabilities
        .iter()
        .any(|cap| cap == CAP_AGE3D_MATERIALS_POSTFX);

    let mut postfx_count = 0usize;
    let mut postfx_names = BTreeSet::new();

    for row in rows {
        if is_procedural_instancing_row(&row.kind) {
            for attr in &row.attrs {
                if !POSTFX_SURFACE_KEYS.contains(&attr.key.as_str()) {
                    continue;
                }
                if !has_cap {
                    return Err(text_diag(
                        "source.age.postfx-capability",
                        format!(
                            "`{}` on `{}` requires age3d.materials-postfx.v1",
                            attr.key, row.kind
                        ),
                        attr.span,
                    ));
                }
                if attr.key == "blending" {
                    check_str_enum(
                        attr,
                        is_blend_mode,
                        "`blending` must be \"opaque\", \"normal\", \"additive\", or \"multiply\"",
                    )?;
                } else if attr.key.ends_with("_map") {
                    check_map_path(attr)?;
                }
            }
            continue;
        }

        if !is_postfx_row(&row.kind) {
            continue;
        }
        if !has_cap {
            return Err(text_diag(
                "source.age.postfx-capability",
                "postfx3d requires age3d.materials-postfx.v1",
                row.span,
            ));
        }
        if !postfx_names.insert(row.name.as_str()) {
            return Err(text_diag(
                "source.age.postfx-row",
                format!("postfx3d row `{}` must be unique", row.name),
                row.span,
            ));
        }
        postfx_count += 1;
        if postfx_count > 1 {
            return Err(text_diag(
                "source.age.postfx-budget",
                "at most 1 postfx3d row allowed per view-3d",
                row.span,
            ));
        }

        let mut seen_keys = BTreeSet::new();
        for attr in &row.attrs {
            if !seen_keys.insert(attr.key.as_str()) {
                return Err(text_diag(
                    "source.age.postfx-field",
                    format!("duplicate `{}` attribute on `{}`", attr.key, row.name),
                    attr.span,
                ));
            }
            if attr.key == "tonemapping" {
                check_str_enum(
                    attr,
                    is_tonemapping_mode,
                    "`tonemapping` must be \"none\", \"linear\", \"reinhard\", \"aces\", or \"agx\"",
                )?;
            }
        }
    }

    Ok(())
}
