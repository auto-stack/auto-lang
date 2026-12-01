use ace_av_core::contract::StrViewSrc;
use ace_av_core::owned_text::view_bytes;
use ace_core::atom_text::Span;
use ace_core::source::age_package::{
    AgePackageCompilation, AgePackageDescription, AgePbrMaterialBinding, AgeResourceTarget,
    AgeSceneElement,
};
use ace_core::source::age_resources::{SCENE_ASSET_LOAD_SYMBOL, SCENE_ASSET_PORT};

use super::{execute_value, resolve_symbol, Value};

/// A checked scene row with the original paths and the actual AV offset.
#[derive(Clone, Debug, PartialEq)]
pub struct ObservedSceneAssetRow {
    pub name: String,
    pub asset_module: String,
    pub asset_name: String,
    pub path: String,
    pub path_span: Span,
    pub instance: String,
    pub instance_span: Span,
    pub position: [f32; 3],
    pub pbr_material: Option<AgePbrMaterialBinding>,
}

pub fn observe_scene_asset_rows(
    compiled: &AgePackageCompilation,
    component_index: usize,
) -> Result<Vec<ObservedSceneAssetRow>, String> {
    let rows = project_scene_asset_rows(&compiled.description, component_index)?;
    let component = &compiled.description.components[component_index];
    let assets = component.scene.iter().filter_map(|row| match &row.element {
        AgeSceneElement::SceneAsset(selection) => Some((row, selection)),
        _ => None,
    });
    rows.into_iter()
        .zip(assets)
        .map(|(mut row, (original, selection))| {
            let error = |detail| {
                format!(
                    "source.age.scene-asset-binding @{}..{}: {detail}",
                    original.span.start, original.span.end
                )
            };
            let selector = component
                .scene_values
                .iter()
                .find(|value| value.row == row.name && value.attr == "instance")
                .ok_or_else(|| error("missing checked instance selector"))?;
            let symbol = resolve_symbol(compiled, &component.module, &selector.fn_name)?;
            let result = execute_value(&compiled.checked, &format!("d_{symbol}"))?;
            let bytes = match &result {
                Value::Str(text) => text.bytes(),
                Value::StrView(view) => {
                    let bytes = match &view.src {
                        StrViewSrc::Share(text) => text.bytes(),
                        StrViewSrc::Static { buf } => buf,
                    };
                    view_bytes(bytes, view)
                        .map_err(|_| error("invalid AV instance selector range"))?
                }
                _ => return Err(error("AV instance selector did not return text")),
            };
            let instance = std::str::from_utf8(bytes)
                .map_err(|_| error("AV instance selector is not UTF-8"))?;
            if instance != row.instance {
                return Err(error(
                    "AV instance selector diverged from its checked source",
                ));
            }
            if selection.has_position {
                for (axis, coordinate) in row.position.iter_mut().enumerate() {
                    let evaluator = component
                        .scene_values
                        .iter()
                        .find(|value| {
                            value.row == row.name
                                && value.attr == "position"
                                && value.component == Some(axis)
                        })
                        .ok_or_else(|| error("missing checked position component"))?;
                    let symbol = resolve_symbol(compiled, &component.module, &evaluator.fn_name)?;
                    let Value::F32(value) =
                        execute_value(&compiled.checked, &format!("d_{symbol}"))?
                    else {
                        return Err(error("AV position did not return Float"));
                    };
                    if !value.is_finite() {
                        return Err(error("AV position returned a non-finite Float"));
                    }
                    *coordinate = value;
                }
            }
            Ok(row)
        })
        .collect()
}

/// Read the verified resource binding, literal selector and literal position.
pub fn project_scene_asset_rows(
    description: &AgePackageDescription,
    component_index: usize,
) -> Result<Vec<ObservedSceneAssetRow>, String> {
    let component = description
        .components
        .get(component_index)
        .ok_or("source.age.scene-asset-component: unknown package component")?;
    component
        .scene
        .iter()
        .filter_map(|row| match &row.element {
            AgeSceneElement::SceneAsset(selection) => Some((row, selection)),
            _ => None,
        })
        .map(|(row, selection)| {
            let error = |detail| {
                format!(
                    "source.age.scene-asset-binding @{}..{}: {detail}",
                    row.span.start, row.span.end
                )
            };
            let reference = component
                .resource_refs
                .iter()
                .find(|reference| reference.row == row.name && reference.attr == "asset")
                .ok_or_else(|| error("missing checked asset binding"))?;
            let AgeResourceTarget::Resource { module, name, port } = &reference.target else {
                return Err(error("asset must resolve to a module resource"));
            };
            let asset = description
                .resources
                .iter()
                .find(|asset| {
                    &asset.module == module
                        && &asset.name == name
                        && port == SCENE_ASSET_PORT
                        && asset.op == SCENE_ASSET_LOAD_SYMBOL
                })
                .ok_or_else(|| error("missing checked scene3d.load declaration"))?;
            let path = asset
                .symbol
                .as_ref()
                .ok_or_else(|| error("missing checked scene asset path"))?;
            let path_span = asset
                .path_span
                .ok_or_else(|| error("missing path source span"))?;
            let position = if selection.has_position {
                row.cpu
                    .iter()
                    .find(|(attr, _)| attr == "position")
                    .and_then(|(_, value)| value.as_floats())
                    .and_then(|values| values.try_into().ok())
                    .ok_or_else(|| error("missing checked literal position"))?
            } else {
                [0.0; 3]
            };
            Ok(ObservedSceneAssetRow {
                name: row.name.clone(),
                asset_module: module.clone(),
                asset_name: name.clone(),
                path: path.clone(),
                path_span,
                instance: selection.instance.clone(),
                instance_span: selection.instance_span,
                position,
                pbr_material: selection.pbr_material.clone(),
            })
        })
        .collect()
}
