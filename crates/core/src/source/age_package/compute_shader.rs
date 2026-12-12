//! Shared AGE schema for W3-2 GPU compute particles and controlled custom WGSL materials:
//! `computeParticles3d` and `customMaterial3d`.

use std::collections::BTreeMap;

use crate::atom_text::Diagnostic;
use crate::source::age_component::{ComponentNode, ComponentSceneInstance};
use crate::source::age_h0::text_diag;
use crate::source::age_resources::{
    is_compute_shader_row, is_procedural_primitive_kind, CAP_AGE3D_COMPUTE_CUSTOM_WGSL,
    MAX_COMPUTE_PARTICLES, MAX_CUSTOM_WGSL_BYTES,
};
use crate::source::ast::{Expr, ExprKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComputeParticleMode {
    Points,
    SoftQuads,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComputeParticleBlend {
    Additive,
    Alpha,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ComputeParticles3d {
    pub count: u32,
    pub mode: ComputeParticleMode,
    pub position: [f32; 3],
    pub spread: f32,
    pub particle_size: f32,
    pub speed: f32,
    pub curl_strength: f32,
    pub soft_depth_range: f32,
    pub color_a: [f32; 3],
    pub color_b: [f32; 3],
    pub alpha: f32,
    pub blending: ComputeParticleBlend,
    pub playing: bool,
    pub seed: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CustomMaterialPreset {
    Custom,
    Toon,
    Water,
    Hologram,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CustomMaterial3d {
    pub kind: String,
    pub position: [f32; 3],
    pub scale: [f32; 3],
    pub rotation: [f32; 3],
    pub preset: CustomMaterialPreset,
    pub wgsl_fragment: String,
    pub color: [f32; 4],
    pub u0: [f32; 4],
    pub u1: [f32; 4],
    pub u2: [f32; 4],
    pub u3: [f32; 4],
    pub transparent: bool,
    pub double_sided: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ComputeShaderRow {
    ComputeParticles(ComputeParticles3d),
    CustomMaterial(CustomMaterial3d),
}

pub fn check_profile(
    component: &ComponentNode,
    capabilities: &[String],
) -> Result<BTreeMap<usize, ComputeShaderRow>, Diagnostic> {
    let mut rows = BTreeMap::new();
    let has_cap = capabilities.iter().any(|c| c == CAP_AGE3D_COMPUTE_CUSTOM_WGSL);
    for (index, row) in component.view.scene_components.iter().enumerate() {
        if !is_compute_shader_row(&row.kind) {
            continue;
        }
        if !has_cap {
            return Err(text_diag(
                "source.age.capability-missing",
                format!(
                    "`{}` ({}) requires `{CAP_AGE3D_COMPUTE_CUSTOM_WGSL}` in manifest `capabilities`",
                    row.name, row.kind
                ),
                row.span,
            ));
        }
        let reader = AttrReader::new(row);
        let parsed = match row.kind.as_str() {
            "computeParticles3d" => ComputeShaderRow::ComputeParticles(reader.compute_particles()?),
            "customMaterial3d" => ComputeShaderRow::CustomMaterial(reader.custom_material()?),
            _ => continue,
        };
        rows.insert(index, parsed);
    }
    Ok(rows)
}

struct AttrReader<'a> {
    row: &'a ComponentSceneInstance,
    values: BTreeMap<&'a str, &'a Expr>,
}

impl<'a> AttrReader<'a> {
    fn new(row: &'a ComponentSceneInstance) -> Self {
        let mut values = BTreeMap::new();
        for attr in &row.attrs {
            values.insert(attr.key.as_str(), &attr.value);
        }
        Self { row, values }
    }

    fn compute_particles(&self) -> Result<ComputeParticles3d, Diagnostic> {
        let mode = self.read(
            "mode",
            |value| match text(value).as_deref() {
                Some("points") => Some(ComputeParticleMode::Points),
                Some("soft_quads") | Some("soft") => Some(ComputeParticleMode::SoftQuads),
                _ => None,
            },
            ComputeParticleMode::Points,
            "`points` or `soft_quads`",
        )?;
        let default_blend = match mode {
            ComputeParticleMode::Points => ComputeParticleBlend::Additive,
            ComputeParticleMode::SoftQuads => ComputeParticleBlend::Alpha,
        };
        let default_soft_range = match mode {
            ComputeParticleMode::Points => 0.0,
            ComputeParticleMode::SoftQuads => 1.0,
        };
        Ok(ComputeParticles3d {
            count: self.int("count", 65_536, 1, MAX_COMPUTE_PARTICLES as i32)? as u32,
            mode,
            position: self.read("position", triple, [0.0, 0.0, 0.0], "a vec3")?,
            spread: self.read("spread", positive, 6.0, "a positive distance")?,
            particle_size: self.number("particle_size", 0.08, 0.002, 16.0)?,
            speed: self.number("speed", 1.0, 0.0, 32.0)?,
            curl_strength: self.number("curl_strength", 1.2, 0.0, 32.0)?,
            soft_depth_range: self.number("soft_depth_range", default_soft_range, 0.0, 64.0)?,
            color_a: self.read("color_a", color3, [0.22, 0.68, 1.0], "an rgb vec3")?,
            color_b: self.read("color_b", color3, [1.0, 0.48, 0.18], "an rgb vec3")?,
            alpha: self.number("alpha", 0.9, 0.0, 1.0)?,
            blending: self.read(
                "blending",
                |value| match text(value).as_deref() {
                    Some("additive") => Some(ComputeParticleBlend::Additive),
                    Some("alpha") | Some("normal") => Some(ComputeParticleBlend::Alpha),
                    _ => None,
                },
                default_blend,
                "`additive` or `alpha`",
            )?,
            playing: self.read("playing", boolean, true, "a boolean")?,
            seed: self.int("seed", 187, i32::MIN, i32::MAX)?,
        })
    }

    fn custom_material(&self) -> Result<CustomMaterial3d, Diagnostic> {
        let preset = self.read(
            "preset",
            |value| match text(value).as_deref() {
                Some("custom") => Some(CustomMaterialPreset::Custom),
                Some("toon") => Some(CustomMaterialPreset::Toon),
                Some("water") => Some(CustomMaterialPreset::Water),
                Some("hologram") => Some(CustomMaterialPreset::Hologram),
                _ => None,
            },
            CustomMaterialPreset::Toon,
            "`custom`, `toon`, `water`, or `hologram`",
        )?;
        let wgsl_fragment = self.read(
            "wgsl_fragment",
            |value| match &value.kind {
                ExprKind::StrLit(s) if s.len() <= MAX_CUSTOM_WGSL_BYTES => Some(s.clone()),
                _ => None,
            },
            String::new(),
            &format!("a WGSL fragment string (<= {MAX_CUSTOM_WGSL_BYTES} bytes)"),
        )?;
        let default_transparent = matches!(
            preset,
            CustomMaterialPreset::Water | CustomMaterialPreset::Hologram
        );
        Ok(CustomMaterial3d {
            kind: self.read(
                "kind",
                |value| text(value).filter(|kind| is_procedural_primitive_kind(kind)),
                "sphere".to_string(),
                "a procedural primitive kind",
            )?,
            position: self.read("position", triple, [0.0, 0.0, 0.0], "a vec3")?,
            scale: self.read("scale", scale3, [1.0, 1.0, 1.0], "a positive scale or vec3")?,
            rotation: self.read("rotation", triple, [0.0, 0.0, 0.0], "a vec3")?,
            preset,
            wgsl_fragment,
            color: self.read("color", color4, [0.35, 0.72, 0.98, 1.0], "an rgb/rgba color")?,
            u0: self.read("u0", vec4_or_default, [1.0, 0.0, 0.0, 1.0], "a vec4")?,
            u1: self.read("u1", vec4_or_default, [0.0, 0.0, 0.0, 0.0], "a vec4")?,
            u2: self.read("u2", vec4_or_default, [0.0, 0.0, 0.0, 0.0], "a vec4")?,
            u3: self.read("u3", vec4_or_default, [0.0, 0.0, 0.0, 0.0], "a vec4")?,
            transparent: self.read("transparent", boolean, default_transparent, "a boolean")?,
            double_sided: self.read("double_sided", boolean, false, "a boolean")?,
        })
    }

    fn optional<T>(
        &self,
        key: &str,
        parser: impl FnOnce(&Expr) -> Option<T>,
        expected: &str,
    ) -> Result<Option<T>, Diagnostic> {
        self.values
            .get(key)
            .map(|value| parser(value).ok_or_else(|| self.error(key, expected)))
            .transpose()
    }

    fn read<T>(
        &self,
        key: &str,
        parser: impl FnOnce(&Expr) -> Option<T>,
        default: T,
        expected: &str,
    ) -> Result<T, Diagnostic> {
        Ok(self.optional(key, parser, expected)?.unwrap_or(default))
    }

    fn number(&self, key: &str, default: f32, min: f32, max: f32) -> Result<f32, Diagnostic> {
        self.read(
            key,
            |value| number(value).filter(|value| (min..=max).contains(value)),
            default,
            &format!("a finite number in [{min}, {max}]"),
        )
    }

    fn int(&self, key: &str, default: i32, min: i32, max: i32) -> Result<i32, Diagnostic> {
        self.read(
            key,
            |value| match value.kind {
                ExprKind::IntLit(value) if (min..=max).contains(&value) => Some(value),
                _ => None,
            },
            default,
            &format!("an integer in [{min}, {max}]"),
        )
    }

    fn error(&self, key: &str, expected: &str) -> Diagnostic {
        text_diag(
            "source.age.compute-shader-value",
            format!("{}.{} requires {}", self.row.name, key, expected),
            self.values
                .get(key)
                .map_or(self.row.span, |value| value.span),
        )
    }
}

fn boolean(value: &Expr) -> Option<bool> {
    match value.kind {
        ExprKind::BoolLit(value) => Some(value),
        _ => None,
    }
}

fn text(value: &Expr) -> Option<String> {
    match &value.kind {
        ExprKind::StrLit(value) if !value.is_empty() => Some(value.clone()),
        _ => None,
    }
}

fn number(value: &Expr) -> Option<f32> {
    match value.kind {
        ExprKind::IntLit(value) => Some(value as f32),
        _ => super::f32_literal(value).filter(|value| value.is_finite()),
    }
}

fn positive(value: &Expr) -> Option<f32> {
    number(value).filter(|value| *value > 0.0)
}

fn sequence(value: &Expr) -> Option<&[Expr]> {
    match &value.kind {
        ExprKind::ArrayLit(values) | ExprKind::TupleLit(values) => Some(values),
        _ => None,
    }
}

fn triple(value: &Expr) -> Option<[f32; 3]> {
    let [x, y, z] = sequence(value)? else {
        return None;
    };
    Some([number(x)?, number(y)?, number(z)?])
}

fn scale3(value: &Expr) -> Option<[f32; 3]> {
    if let Some(s) = positive(value) {
        return Some([s, s, s]);
    }
    let [x, y, z] = triple(value)?;
    (x > 0.0 && y > 0.0 && z > 0.0).then_some([x, y, z])
}

fn color3(value: &Expr) -> Option<[f32; 3]> {
    let [r, g, b] = triple(value)?;
    ([r, g, b].into_iter().all(|c| (0.0..=1.0).contains(&c))).then_some([r, g, b])
}

fn color4(value: &Expr) -> Option<[f32; 4]> {
    let items = sequence(value)?;
    match items {
        [r, g, b] => {
            let rgb = [number(r)?, number(g)?, number(b)?];
            rgb.into_iter().all(|c| (0.0..=1.0).contains(&c)).then_some([rgb[0], rgb[1], rgb[2], 1.0])
        }
        [r, g, b, a] => {
            let rgba = [number(r)?, number(g)?, number(b)?, number(a)?];
            rgba.into_iter().all(|c| (0.0..=1.0).contains(&c)).then_some(rgba)
        }
        _ => None,
    }
}

fn vec4_or_default(value: &Expr) -> Option<[f32; 4]> {
    let [x, y, z, w] = sequence(value)? else {
        return None;
    };
    Some([number(x)?, number(y)?, number(z)?, number(w)?])
}
