use ace_av_core::contract::StrViewSrc;
use ace_av_core::owned_text::view_bytes;
use ace_core::atom_text::Span;
use ace_core::source::age_package::{
    AgePackageCompilation, AgePackageDescription, AgePbrMaterialBinding, AgeResourceTarget,
    AgeSceneElement,
};
use ace_core::source::age_resources::{MODEL3D_GLB_SYMBOL, SCENE_ASSET_LOAD_SYMBOL, SCENE_ASSET_PORT};

use super::{execute_value, resolve_symbol, Value};
use super::scene_values::{has, SceneValues};
use super::ExecLimits;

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
    pub pickable: bool,
    pub pbr_material: Option<AgePbrMaterialBinding>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ObservedInteractionModel3d {
    pub name: String,
    pub path: String,
    pub instance: Option<String>,
    pub position: [f32; 3],
    pub scale: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub pickable: bool,
}

pub fn observe_interaction_models(
    compiled: &AgePackageCompilation,
    component_index: usize,
    limits: &ExecLimits,
) -> Result<Vec<ObservedInteractionModel3d>, String> {
    let rows = observe_scene_asset_rows(compiled, component_index)?;
    let component = &compiled.description.components[component_index];
    let mut values = SceneValues::new(compiled, component, 0, limits, "interaction-camera");
    interaction_models(&compiled.description, component, rows, &mut values)
}

pub fn project_interaction_models(
    description: &AgePackageDescription,
    index: usize,
    mut read: impl FnMut(&str, &str, Option<usize>) -> Result<Value, String>,
) -> Result<Vec<ObservedInteractionModel3d>, String> {
    let rows = project_scene_asset_rows(description, index)?;
    let component = &description.components[index];
    let mut values = SceneValues::host(component, "interaction-camera", &mut read);
    interaction_models(description, component, rows, &mut values)
}

fn interaction_models(
    description: &AgePackageDescription,
    component: &ace_core::source::age_package::AgePackageComponent,
    rows: Vec<ObservedSceneAssetRow>,
    values: &mut SceneValues<'_>,
) -> Result<Vec<ObservedInteractionModel3d>, String> {
    let mut models = Vec::new();
    for asset in rows {
        let row = component.scene.iter().find(|row| row.name == asset.name)
            .ok_or("source.age.interaction-camera-binding: missing selected asset row")?;
        models.push(ObservedInteractionModel3d {
            name: asset.name,
            path: asset.path,
            instance: Some(asset.instance),
            position: asset.position,
            scale: [1.0; 3],
            yaw: 0.0,
            pitch: 0.0,
            pickable: has(row, "pickable") && values.boolean(row, "pickable")?,
        });
    }
    for row in &component.scene {
        if row.kind != "model3d" || !matches!(&row.element, AgeSceneElement::Element3d | AgeSceneElement::DeformModel3d(_)) {
            continue;
        }
        let path = model3d_resource_path(description, component, &row.name)
            .map_err(|detail| values.error(row, "model", detail))?
            .to_owned();
        let position = if has(row, "position") { values.vector(row, "position")? } else { [0.0; 3] };
        let scale = match row.attrs.iter().find(|(attr, _)| attr == "scale") {
            Some((_, value)) if matches!(&value.kind, ace_core::source::ast::ExprKind::TupleLit(_)) =>
                values.vector(row, "scale")?,
            Some(_) => [values.float(row, "scale", None)?; 3],
            None => [1.0; 3],
        };
        let yaw = if has(row, "yaw") { values.float(row, "yaw", None)? } else { 0.0 };
        let pitch = if has(row, "pitch") { values.float(row, "pitch", None)? } else { 0.0 };
        models.push(ObservedInteractionModel3d {
            name: row.name.clone(),
            path,
            instance: None,
            position,
            scale,
            yaw,
            pitch,
            pickable: has(row, "pickable") && values.boolean(row, "pickable")?,
        });
    }
    Ok(models)
}

fn model3d_resource_path<'a>(
    description: &'a AgePackageDescription,
    component: &ace_core::source::age_package::AgePackageComponent,
    row: &str,
) -> Result<&'a str, &'static str> {
    let reference = component.resource_refs.iter()
        .find(|reference| reference.row == row && reference.attr == "model")
        .ok_or("missing checked model binding")?;
    let AgeResourceTarget::Resource { module, name, port } = &reference.target else {
        return Err("expected a declared GLB resource");
    };
    description.resources.iter().find(|resource| {
        &resource.module == module && &resource.name == name && &resource.port == port
            && resource.op == MODEL3D_GLB_SYMBOL
    }).and_then(|resource| resource.symbol.as_deref())
        .ok_or("expected a checked GLB path")
}

/// List the checked file bindings requiring deformation admission.
pub fn project_deform_model_paths(
    description: &AgePackageDescription,
    component: usize,
) -> Result<std::collections::BTreeSet<String>, &'static str> {
    let component = description.components.get(component).ok_or("unknown deformation component")?;
    component.scene.iter().filter(|row| matches!(&row.element, AgeSceneElement::DeformModel3d(_)))
        .map(|row| model3d_resource_path(description, component, &row.name).map(str::to_owned))
        .collect()
}

pub fn observe_scene_asset_rows(
    compiled: &AgePackageCompilation,
    component_index: usize,
) -> Result<Vec<ObservedSceneAssetRow>, String> {
    let rows = project_scene_asset_rows(&compiled.description, component_index)?;
    let component = &compiled.description.components[component_index];
    let limits = ExecLimits::default();
    let mut values = SceneValues::new(compiled, component, 0, &limits, "interaction-camera");
    let assets = component.scene.iter().filter_map(|row| match &row.element {
        AgeSceneElement::SceneAsset(selection) => Some((row, selection)),
        _ => None,
    });
    rows.into_iter()
        .zip(assets)
        .map(|(mut row, (original, selection))| {
            row.pickable = has(original, "pickable") && values.boolean(original, "pickable")?;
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
                pickable: false,
                pbr_material: selection.pbr_material.clone(),
            })
        })
        .collect()
}
