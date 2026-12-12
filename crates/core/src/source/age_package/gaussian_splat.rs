//! Shared AGE schema for W3-4 3D Gaussian Splatting (`splat3d`).

use std::collections::BTreeMap;

use crate::atom_text::Diagnostic;
use crate::source::age_component::ComponentNode;
use crate::source::age_h0::text_diag;
use crate::source::age_resources::{is_splat_row, CAP_AGE3D_GAUSSIAN_SPLAT, MAX_SPLAT_COUNT};
use crate::source::ast::{Expr, ExprKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplatPreset {
    Bonsai,
    Garden,
    Ring,
    Sculpture,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplatSortMode {
    GpuRadix,
    None,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Splat3d {
    pub source: Option<String>,
    pub preset: SplatPreset,
    pub count: u32,
    pub position: [f32; 3],
    pub rotation: [f32; 3],
    pub scale: f32,
    pub splat_scale: f32,
    pub opacity_scale: f32,
    pub sh_degree: u8,
    pub sort_mode: SplatSortMode,
    pub depth_test: bool,
    pub seed: i32,
}

pub fn check_profile(
    component: &ComponentNode,
    capabilities: &[String],
) -> Result<BTreeMap<usize, Splat3d>, Diagnostic> {
    let mut rows = BTreeMap::new();
    let has_cap = capabilities.iter().any(|c| c == CAP_AGE3D_GAUSSIAN_SPLAT);
    for (index, row) in component.view.scene_components.iter().enumerate() {
        if !is_splat_row(&row.kind) {
            continue;
        }
        if !has_cap {
            return Err(text_diag(
                "source.age.capability-missing",
                format!(
                    "`{}` ({}) requires `{CAP_AGE3D_GAUSSIAN_SPLAT}` in manifest `capabilities`",
                    row.name, row.kind
                ),
                row.span,
            ));
        }
        let mut values = BTreeMap::new();
        for attr in &row.attrs {
            values.insert(attr.key.as_str(), &attr.value);
        }
        let err = |key: &str, expected: &str| {
            text_diag(
                "source.age.splat-value",
                format!("{}.{} requires {}", row.name, key, expected),
                values.get(key).map_or(row.span, |v| v.span),
            )
        };
        let source = values
            .get("source")
            .map(|v| text(v).ok_or_else(|| err("source", "a non-empty .splat/.ply/.spz path")))
            .transpose()?;
        let preset = values
            .get("preset")
            .map(|v| {
                match text(v).as_deref() {
                    Some("bonsai") => Ok(SplatPreset::Bonsai),
                    Some("garden") => Ok(SplatPreset::Garden),
                    Some("ring") => Ok(SplatPreset::Ring),
                    Some("sculpture") => Ok(SplatPreset::Sculpture),
                    _ => Err(err("preset", "`bonsai`, `garden`, `ring`, or `sculpture`")),
                }
            })
            .transpose()?
            .unwrap_or(SplatPreset::Sculpture);
        let count = values
            .get("count")
            .map(|v| match v.kind {
                ExprKind::IntLit(n) if (1..=MAX_SPLAT_COUNT as i32).contains(&n) => Ok(n as u32),
                _ => Err(err("count", &format!("an integer in [1, {MAX_SPLAT_COUNT}]"))),
            })
            .transpose()?
            .unwrap_or(16_384);
        let position = values
            .get("position")
            .map(|v| triple(v).ok_or_else(|| err("position", "a vec3")))
            .transpose()?
            .unwrap_or([0.0, 0.0, 0.0]);
        let rotation = values
            .get("rotation")
            .map(|v| triple(v).ok_or_else(|| err("rotation", "a vec3")))
            .transpose()?
            .unwrap_or([0.0, 0.0, 0.0]);
        let scale = values
            .get("scale")
            .map(|v| number(v).filter(|n| (0.01..=64.0).contains(n)).ok_or_else(|| err("scale", "a finite number in [0.01, 64]")))
            .transpose()?
            .unwrap_or(1.0);
        let splat_scale = values
            .get("splat_scale")
            .map(|v| number(v).filter(|n| (0.05..=8.0).contains(n)).ok_or_else(|| err("splat_scale", "a finite number in [0.05, 8]")))
            .transpose()?
            .unwrap_or(1.0);
        let opacity_scale = values
            .get("opacity_scale")
            .map(|v| number(v).filter(|n| (0.0..=2.0).contains(n)).ok_or_else(|| err("opacity_scale", "a finite number in [0, 2]")))
            .transpose()?
            .unwrap_or(1.0);
        let sh_degree = values
            .get("sh_degree")
            .map(|v| match v.kind {
                ExprKind::IntLit(n) if (0..=3).contains(&n) => Ok(n as u8),
                _ => Err(err("sh_degree", "an integer in [0, 3]")),
            })
            .transpose()?
            .unwrap_or(0);
        let sort_mode = values
            .get("sort_mode")
            .map(|v| match text(v).as_deref() {
                Some("gpu_radix") => Ok(SplatSortMode::GpuRadix),
                Some("none") => Ok(SplatSortMode::None),
                _ => Err(err("sort_mode", "`gpu_radix` or `none`")),
            })
            .transpose()?
            .unwrap_or(SplatSortMode::GpuRadix);
        let depth_test = values
            .get("depth_test")
            .map(|v| match v.kind {
                ExprKind::BoolLit(b) => Ok(b),
                _ => Err(err("depth_test", "a boolean")),
            })
            .transpose()?
            .unwrap_or(true);
        let seed = values
            .get("seed")
            .map(|v| match v.kind {
                ExprKind::IntLit(n) => Ok(n),
                _ => Err(err("seed", "an integer")),
            })
            .transpose()?
            .unwrap_or(189);

        rows.insert(
            index,
            Splat3d {
                source,
                preset,
                count,
                position,
                rotation,
                scale,
                splat_scale,
                opacity_scale,
                sh_degree,
                sort_mode,
                depth_test,
                seed,
            },
        );
    }
    Ok(rows)
}

fn text(value: &Expr) -> Option<String> {
    match &value.kind {
        ExprKind::StrLit(s) if !s.is_empty() => Some(s.clone()),
        _ => None,
    }
}

fn number(value: &Expr) -> Option<f32> {
    match value.kind {
        ExprKind::IntLit(v) => Some(v as f32),
        _ => super::f32_literal(value).filter(|v| v.is_finite()),
    }
}

fn triple(value: &Expr) -> Option<[f32; 3]> {
    let items = match &value.kind {
        ExprKind::ArrayLit(v) | ExprKind::TupleLit(v) => v.as_slice(),
        _ => return None,
    };
    let [x, y, z] = items else {
        return None;
    };
    Some([number(x)?, number(y)?, number(z)?])
}
