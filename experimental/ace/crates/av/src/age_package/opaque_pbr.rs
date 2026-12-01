use std::collections::BTreeMap;

use ace_av_core::mir::MirModule;
use ace_core::atom_text::Span;
use ace_core::source::age_package::{
    AgePackageCompilation, AgePackageComponent, AgeSceneElement, AgeSceneRow,
};
use ace_lowering::lower_checked_age_package;

use super::{execute_value_module, ExecLimits, Value};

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
    let Some(set) = component
        .scene
        .iter()
        .find(|row| row.element == AgeSceneElement::PbrDirectionalSet)
    else {
        return Ok(None);
    };
    let mut values = Values {
        compiled,
        component,
        instance,
        limits,
        mir: None,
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

fn has(row: &AgeSceneRow, key: &str) -> bool {
    row.attrs.iter().any(|(attr, _)| attr == key)
}

struct Values<'a> {
    compiled: &'a AgePackageCompilation,
    component: &'a AgePackageComponent,
    instance: usize,
    limits: &'a ExecLimits,
    mir: Option<MirModule>,
}

impl Values<'_> {
    fn error(&self, row: &AgeSceneRow, key: &str, detail: &str) -> String {
        let span = row
            .attrs
            .iter()
            .find(|(attr, _)| attr == key)
            .map_or(row.span, |(_, expr)| expr.span);
        format!(
            "source.age.pbr-binding {} @{}..{}: {}.{key}: {detail}",
            self.component.module, span.start, span.end, row.name
        )
    }

    fn read(&mut self, row: &AgeSceneRow, key: &str, axis: Option<usize>) -> Result<Value, String> {
        let value_fn = self
            .component
            .scene_values
            .iter()
            .find(|value| {
                value.pbr_instance == Some(self.instance)
                    && value.row == row.name
                    && value.attr == key
                    && value.component == axis
            })
            .ok_or_else(|| self.error(row, key, "missing checked AV evaluator"))?;
        let symbol = self
            .compiled
            .symbol_of_in(&self.component.module, &value_fn.fn_name)
            .ok_or_else(|| self.error(row, key, "missing module-local AV symbol"))?;
        let definition = format!("d_{symbol}");
        if self.mir.is_none() {
            self.mir = Some(
                lower_checked_age_package(&self.compiled.checked, &definition, 0x981)
                    .map_err(|error| self.error(row, key, &format!("lower: {error:?}")))?,
            );
        }
        let result = self
            .mir
            .as_mut()
            .and_then(|mir| {
                mir.funcs
                    .iter()
                    .position(|function| function.name == definition)
                    .map(|entry| {
                        mir.entry = entry as u32;
                        execute_value_module(mir, &definition, self.limits)
                    })
            })
            .ok_or_else(|| self.error(row, key, "missing lowered AV evaluator"))?;
        result.map_err(|error| self.error(row, key, &error))
    }

    fn float(&mut self, row: &AgeSceneRow, key: &str, axis: Option<usize>) -> Result<f32, String> {
        match self.read(row, key, axis)? {
            Value::F32(value) if value.is_finite() => Ok(value),
            Value::F32(_) => Err(self.error(row, key, "non-finite AV Float")),
            _ => Err(self.error(row, key, "expected AV Float")),
        }
    }

    fn vector(&mut self, row: &AgeSceneRow, key: &str) -> Result<[f32; 3], String> {
        Ok([
            self.float(row, key, Some(0))?,
            self.float(row, key, Some(1))?,
            self.float(row, key, Some(2))?,
        ])
    }
}
