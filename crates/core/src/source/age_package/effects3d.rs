//! Shared AGE schema for billboard emitters and deformable GLB scene rows.

use std::collections::{BTreeMap, BTreeSet};

use crate::atom_text::Diagnostic;
use crate::source::age_component::{ComponentNode, ComponentSceneInstance};
use crate::source::age_h0::text_diag;
use crate::source::age_resources::CAP_AGE3D_PARTICLES_SKINNING;
use crate::source::ast::{Expr, ExprKind};

use super::AgeSceneElement;

#[derive(Debug, Clone, PartialEq)]
pub enum ParticleShape {
    Point,
    Sphere(f32),
    Box([f32; 3]),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParticleBlending {
    Alpha,
    Additive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParticleBurstEvent {
    PointerDown,
    PointerHit,
    TriggerEnter,
    CollisionStart,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParticleBurstBinding {
    pub event: ParticleBurstEvent,
    pub source: Option<String>,
    pub count: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParticleEmitter {
    pub position: [f32; 3],
    pub target_node: Option<String>,
    pub view_space: bool,
    pub event_burst: Option<ParticleBurstBinding>,
    pub shape: ParticleShape,
    pub rate: f32,
    pub burst: u32,
    pub capacity: usize,
    pub lifetime: [f32; 2],
    pub velocity_min: [f32; 3],
    pub velocity_max: [f32; 3],
    pub spread_deg: f32,
    pub gravity: [f32; 3],
    pub damping: f32,
    pub size: [f32; 2],
    pub color: [[f32; 4]; 2],
    pub blending: ParticleBlending,
    pub albedo_map: Option<String>,
    pub playing: bool,
    pub seed: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeformModel {
    pub clip: Option<String>,
    pub blend_to: Option<String>,
    pub blend_weight: f32,
    pub time_scale: f32,
    pub morph_weights: Option<Vec<f32>>,
    pub playing: bool,
    pub looping: bool,
}

pub(super) fn check_profile(
    node: &ComponentNode,
    capabilities: &[String],
) -> Result<BTreeMap<usize, AgeSceneElement>, Diagnostic> {
    let mut found = BTreeMap::new();
    let mut capacity = 0usize;
    let mut used_names = BTreeSet::new();
    for (index, row) in node.view.scene_components.iter().enumerate() {
        let model = row.kind == "model3d"
            && row.attrs.iter().any(|attr| {
                matches!(
                    attr.key.as_str(),
                    "deform" | "blend_to" | "blend_weight" | "time_scale" | "morph_weights"
                )
            });
        if row.kind != "particleEmitter3d" && !model {
            continue;
        }
        if !capabilities
            .iter()
            .any(|cap| cap == CAP_AGE3D_PARTICLES_SKINNING)
        {
            return Err(text_diag(
                "source.age.effects-capability",
                "particle emitters and deformable models require age3d.particles-skinning.v1",
                row.span,
            ));
        }
        if node.view.exit != "view-3d"
            || row.parent_row.is_some()
            || !used_names.insert(row.name.as_str())
            || node
                .view
                .scene_components
                .iter()
                .filter(|other| other.name == row.name)
                .count()
                != 1
        {
            return Err(text_diag(
                "source.age.effects-row",
                "emitters and deformable models require unique names at the view-3d root",
                row.span,
            ));
        }
        let attrs = Attributes::new(row)?;
        let element = if model {
            if !attrs.read("deform", boolean, false, "true")?
                || !attrs.values.contains_key("model")
                || [
                    "asset",
                    "instance",
                    "pbr",
                    "rate",
                    "seek",
                    "seek_serial",
                    "fade",
                ]
                .iter()
                .any(|key| attrs.values.contains_key(key))
            {
                return Err(attrs.error(
                    "deform",
                    "deform: true with one declared GLB model and deformation clip controls",
                ));
            }
            AgeSceneElement::DeformModel3d(Box::new(attrs.deform_model()?))
        } else {
            let emitter = attrs.particles()?;
            capacity += emitter.capacity;
            if capacity > 65_536 {
                return Err(text_diag(
                    "source.age.particles-budget",
                    "view particle capacity exceeds 65536",
                    row.span,
                ));
            }
            AgeSceneElement::ParticleEmitter3d(Box::new(emitter))
        };
        found.insert(index, element);
    }
    if !found.is_empty() {
        for message in &node.messages {
            let payload: Vec<_> = message.payload.iter().map(String::as_str).collect();
            let valid = match message.name.as_str() {
                "EmitBurst" => matches!(payload.as_slice(), ["str" | "Str", "int" | "i32"]),
                "SetEmitterPlaying" => matches!(payload.as_slice(), ["str" | "Str", "bool"]),
                _ => continue,
            };
            if !valid || message.outbound {
                return Err(text_diag(
                    "source.age.effects-payload",
                    format!("{} requires its local typed emitter payload", message.name),
                    message.span,
                ));
            }
        }
    }
    Ok(found)
}

struct Attributes<'a> {
    row: &'a ComponentSceneInstance,
    values: BTreeMap<&'a str, &'a Expr>,
}

impl<'a> Attributes<'a> {
    fn new(row: &'a ComponentSceneInstance) -> Result<Self, Diagnostic> {
        let mut values = BTreeMap::new();
        for attr in &row.attrs {
            if values.insert(attr.key.as_str(), &attr.value).is_some() {
                return Err(text_diag(
                    "source.age.effects-attr",
                    format!("repeated field {}.{}", row.name, attr.key),
                    attr.span,
                ));
            }
        }
        Ok(Self { row, values })
    }

    fn particles(&self) -> Result<ParticleEmitter, Diagnostic> {
        let cap = self.int("max_particles", 1024, 1, 16_384)? as usize;
        let lifetime_min = self.read("lifetime_min", positive, 1.0, "a positive duration")?;
        let lifetime_max = self.read(
            "lifetime_max",
            |value| positive(value).filter(|max| *max >= lifetime_min),
            lifetime_min,
            "a duration >= lifetime_min",
        )?;
        let min = self.read("velocity_min", triple, [0.0; 3], "a finite numeric triple")?;
        let max = self.read(
            "velocity_max",
            |value| triple(value).filter(|max| max.iter().zip(min).all(|(max, min)| *max >= min)),
            min,
            "a componentwise upper velocity bound",
        )?;
        let shape = self.read(
            "emit_shape",
            |value| {
                text(value).filter(|shape| matches!(shape.as_str(), "point" | "sphere" | "box"))
            },
            "point".to_owned(),
            "point, sphere, or box",
        )?;
        if (shape != "sphere" && self.values.contains_key("emit_radius"))
            || (shape != "box" && self.values.contains_key("emit_half_extents"))
        {
            return Err(self.error(
                "emit_shape",
                "shape parameters that match the selected emitter shape",
            ));
        }
        let shape = match shape.as_str() {
            "sphere" => ParticleShape::Sphere(self.read(
                "emit_radius",
                positive,
                0.5,
                "a positive radius",
            )?),
            "box" => ParticleShape::Box(self.read(
                "emit_half_extents",
                |value| triple(value).filter(|values| values.iter().all(|value| *value > 0.0)),
                [0.5; 3],
                "three positive half extents",
            )?),
            _ => ParticleShape::Point,
        };
        let color = |key, alpha, default_alpha| -> Result<[f32; 4], Diagnostic> {
            let [r, g, b] = self.read(
                key,
                |value| triple(value).filter(|values| values.iter().all(|value| *value >= 0.0)),
                [1.0; 3],
                "three nonnegative color channels",
            )?;
            Ok([r, g, b, self.number(alpha, default_alpha, 0.0, 1.0)?])
        };
        let blending = self.read(
            "blending",
            |value| match text(value)?.as_str() {
                "alpha" => Some(ParticleBlending::Alpha),
                "additive" => Some(ParticleBlending::Additive),
                _ => None,
            },
            ParticleBlending::Alpha,
            "alpha or additive",
        )?;
        let target_node = self.optional("target_node", text, "a visual row name")?;
        let view_space = self.read("view_space", boolean, false, "a boolean")?;
        if target_node.is_some() && view_space {
            return Err(self.error("target_node", "one emitter position space"));
        }
        let event = self.optional(
            "burst_event",
            |value| match text(value)?.as_str() {
                "RaycastDown" => Some(ParticleBurstEvent::PointerDown),
                "RaycastHit" => Some(ParticleBurstEvent::PointerHit),
                "TriggerEnter" => Some(ParticleBurstEvent::TriggerEnter),
                "CollisionStart" => Some(ParticleBurstEvent::CollisionStart),
                _ => None,
            },
            "RaycastDown, RaycastHit, TriggerEnter, or CollisionStart",
        )?;
        let source = self.optional("burst_source", text, "an event row or body name")?;
        if event.is_none() && (source.is_some() || self.values.contains_key("burst_event_count")) {
            return Err(self.error("burst_event", "an event for the configured particle burst"));
        }
        let count = self.int("burst_event_count", 12i32.min(cap as i32), 1, cap as i32)? as u32;
        Ok(ParticleEmitter {
            position: self.read("position", triple, [0.0; 3], "a finite numeric triple")?,
            target_node,
            view_space,
            event_burst: event.map(|event| ParticleBurstBinding { event, source, count }),
            shape,
            rate: self.number("rate", 0.0, 0.0, f32::MAX)?,
            burst: self.int("burst_count", 0, 0, cap as i32)? as u32,
            capacity: cap,
            lifetime: [lifetime_min, lifetime_max],
            velocity_min: min,
            velocity_max: max,
            spread_deg: self.number("spread_deg", 0.0, 0.0, 180.0)?,
            gravity: self.read("gravity", triple, [0.0; 3], "a finite numeric triple")?,
            damping: self.number("damping", 0.0, 0.0, f32::MAX)?,
            size: [
                self.number("size_start", 0.12, 0.0, f32::MAX)?,
                self.number("size_end", 0.03, 0.0, f32::MAX)?,
            ],
            color: [
                color("color_start", "alpha_start", 1.0)?,
                color("color_end", "alpha_end", 0.0)?,
            ],
            blending,
            albedo_map: self.optional(
                "albedo_map",
                |value| {
                    text(value).filter(|path| {
                        !path.contains(['\\', ':'])
                            && path.split('/').all(|part| !matches!(part, "" | "." | ".."))
                    })
                },
                "a contained relative texture path",
            )?,
            playing: self.read("playing", boolean, true, "a boolean")?,
            seed: self.int("seed", 0, i32::MIN, i32::MAX)?,
        })
    }

    fn deform_model(&self) -> Result<DeformModel, Diagnostic> {
        let clip = self.optional("clip", text, "a clip name")?;
        let blend_to = self.optional("blend_to", text, "a clip name")?;
        if blend_to.is_none() && self.values.contains_key("blend_weight") {
            return Err(self.error("blend_weight", "a blend_to clip"));
        }
        Ok(DeformModel {
            clip,
            blend_to,
            blend_weight: self.number("blend_weight", 0.0, 0.0, 1.0)?,
            time_scale: self.number("time_scale", 1.0, 0.0, f32::MAX)?,
            morph_weights: self.optional(
                "morph_weights",
                |value| {
                    let values = sequence(value)?;
                    if values.len() > 8 {
                        return None;
                    }
                    values.iter().map(number).collect()
                },
                "up to eight finite morph weights",
            )?,
            playing: self.read("playing", boolean, true, "a boolean")?,
            looping: self.read("looping", boolean, true, "a boolean")?,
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
            "source.age.effects-value",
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
