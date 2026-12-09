use std::collections::BTreeMap;

use ace_core::atom_text::Span;
use ace_core::source::age_package::{
    AgePackageCompilation, AgePackageComponent, AgePackageDescription, AgeSceneElement,
};

use super::scene_values::{has, SceneValues};
use super::{ExecLimits, Value};

#[derive(Clone, Debug, PartialEq)]
pub struct ObservedTransformClip {
    pub span: Span,
    pub clip: String,
    pub playing: bool,
    pub looping: bool,
    pub rate: f32,
    pub fade: f32,
    pub seek: Option<(i32, f32)>,
}

/// Read the controls from this component instance's checked AV expressions.
pub fn observe_transform_clips(
    compiled: &AgePackageCompilation,
    component_index: usize,
    instance: usize,
    limits: &ExecLimits,
) -> Result<BTreeMap<String, ObservedTransformClip>, String> {
    let component = compiled
        .description
        .components
        .get(component_index)
        .ok_or("source.age.clip-component: unknown package component")?;
    let mut values = SceneValues::new(compiled, component, instance, limits, "clip");
    project_values(component, &mut values)
}

pub fn project_transform_clips(
    description: &AgePackageDescription,
    component_index: usize,
    mut read: impl FnMut(&str, &str, Option<usize>) -> Result<Value, String>,
) -> Result<BTreeMap<String, ObservedTransformClip>, String> {
    let component = description
        .components
        .get(component_index)
        .ok_or("source.age.clip-component: unknown package component")?;
    let mut values = SceneValues::host(component, "clip", &mut read);
    project_values(component, &mut values)
}

fn project_values(
    component: &AgePackageComponent,
    values: &mut SceneValues<'_>,
) -> Result<BTreeMap<String, ObservedTransformClip>, String> {
    component
        .scene
        .iter()
        .filter_map(|row| match &row.element {
            AgeSceneElement::SceneAsset(selection) if selection.has_clip => Some(row),
            _ => None,
        })
        .map(|row| {
            let Value::Str(clip) = values.read(row, "clip", None)? else {
                return Err(values.error(row, "clip", "expected AV text"));
            };
            let clip = std::str::from_utf8(clip.bytes())
                .map_err(|_| values.error(row, "clip", "invalid UTF-8"))?;
            if clip.is_empty() {
                return Err(values.error(row, "clip", "empty clip name"));
            }
            let mut flag = |key, default| {
                if !has(row, key) {
                    return Ok(default);
                }
                match values.read(row, key, None)? {
                    Value::Bool(value) => Ok(value),
                    _ => Err(values.error(row, key, "expected AV bool")),
                }
            };
            let playing = flag("playing", true)?;
            let looping = flag("looping", false)?;
            let mut number = |key, default| {
                if has(row, key) {
                    values.float(row, key, None)
                } else {
                    Ok(default)
                }
            };
            let rate = number("rate", 1.0)?;
            let fade = number("fade", 0.0)?;
            let seek = if has(row, "seek") {
                let Value::I32(serial) = values.read(row, "seek_serial", None)? else {
                    return Err(values.error(row, "seek_serial", "expected AV i32"));
                };
                Some((serial, values.float(row, "seek", None)?))
            } else {
                None
            };
            Ok((
                row.name.clone(),
                ObservedTransformClip {
                    span: row.span,
                    clip: clip.to_owned(),
                    playing,
                    looping,
                    rate,
                    fade,
                    seek,
                },
            ))
        })
        .collect()
}
