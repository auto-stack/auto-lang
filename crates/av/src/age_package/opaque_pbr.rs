use std::collections::BTreeMap;

use ace_core::atom_text::Span;
use ace_core::source::age_package::{
    AgePackageCompilation, AgePackageComponent, AgePackageDescription, AgeSceneElement,
};

use super::scene_values::{has, SceneValues};
use super::{ExecLimits, Value};

#[derive(Clone, Debug, PartialEq)]
pub struct ObservedOpaquePbr {
    pub module: String,
    pub span: Span,
    pub materials: BTreeMap<String, ObservedPbrMaterial>,
    pub lights: Vec<ObservedDirectionalLight>,
    pub ambient: [f32; 3],
    pub eye: [f32; 3],
    pub shadow_caster: Option<i32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ObservedPbrMaterial {
    pub span: Span,
    pub base_color_linear: [f32; 3],
    pub metallic: f32,
    pub roughness: f32,
    pub emissive: [f32; 3],
    pub alpha: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ObservedDirectionalLight {
    pub span: Span,
    pub direction: [f32; 3],
    pub color: [f32; 3],
    pub energy: f32,
}

/// Project the typed, instance-specific AV values. Domains and resource
/// ownership are enforced by the graphics host before it publishes the frame.
pub fn observe_opaque_pbr(
    compiled: &AgePackageCompilation,
    component_index: usize,
    instance: usize,
    limits: &ExecLimits,
) -> Result<Option<ObservedOpaquePbr>, String> {
    let component = compiled
        .description
        .components
        .get(component_index)
        .ok_or("source.age.pbr-component: unknown package component")?;
    let mut values = SceneValues::new(compiled, component, instance, limits, "pbr");
    project_values(component, &mut values)
}

pub fn project_opaque_pbr(
    description: &AgePackageDescription,
    component_index: usize,
    mut read: impl FnMut(&str, &str, Option<usize>) -> Result<Value, String>,
) -> Result<Option<ObservedOpaquePbr>, String> {
    let component = description
        .components
        .get(component_index)
        .ok_or("source.age.pbr-component: unknown package component")?;
    let mut values = SceneValues::host(component, "pbr", &mut read);
    project_values(component, &mut values)
}

fn project_values(
    component: &AgePackageComponent,
    values: &mut SceneValues<'_>,
) -> Result<Option<ObservedOpaquePbr>, String> {
    let Some(set) = component
        .scene
        .iter()
        .find(|row| row.element == AgeSceneElement::PbrDirectionalSet)
    else {
        return Ok(None);
    };
    let ambient = values.vector(set, "ambient")?;
    let eye = values.vector(set, "eye")?;
    let shadow_caster = if has(set, "shadow_caster") {
        let Value::I32(index) = values.read(set, "shadow_caster", None)? else {
            return Err(values.error(set, "shadow_caster", "expected AV i32"));
        };
        Some(index)
    } else {
        None
    };
    let mut materials = BTreeMap::new();
    let mut lights = Vec::new();
    for row in &component.scene {
        match row.element {
            AgeSceneElement::PbrMaterial => {
                materials.insert(
                    row.name.clone(),
                    ObservedPbrMaterial {
                        span: row.span,
                        base_color_linear: values.vector(row, "base_color_linear")?,
                        metallic: values.float(row, "metallic", None)?,
                        roughness: values.float(row, "roughness", None)?,
                        emissive: values.vector(row, "emissive")?,
                        alpha: if has(row, "alpha") {
                            values.float(row, "alpha", None)?
                        } else {
                            1.0
                        },
                    },
                );
            }
            AgeSceneElement::PbrDirectionalLight => lights.push(ObservedDirectionalLight {
                span: row.span,
                direction: values.vector(row, "direction")?,
                color: values.vector(row, "color")?,
                energy: values.float(row, "energy", None)?,
            }),
            _ => {}
        }
    }
    Ok(Some(ObservedOpaquePbr {
        module: component.module.clone(),
        span: set.span,
        materials,
        lights,
        ambient,
        eye,
        shadow_caster,
    }))
}
