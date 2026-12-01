use ace_core::source::age_package::{
    AgePackageCompilation, AgePackageDescription, AgeResourceTarget, AgeSceneElement,
    AgeTileMapCamera,
};
use ace_core::source::age_resources::{TILE_MAP_LOAD_SYMBOL, TILE_MAP_PORT};

use super::{observe_package_scalar_fields, ComponentFieldValue, ExecLimits};

/// One checked view row and its camera value from the requested instance.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObservedTileMapRow {
    pub name: String,
    pub asset_module: String,
    pub asset_name: String,
    pub path: String,
    pub layer: u8,
    pub order: i32,
    pub camera_x: i32,
}

/// Resolve map declarations and read targeted model fields through real AV
/// state getters. The file and its content identity belong to the asset host.
pub fn observe_tilemap_rows(
    compiled: &AgePackageCompilation,
    component_index: usize,
    instance: usize,
    limits: &ExecLimits,
) -> Result<Vec<ObservedTileMapRow>, String> {
    let component = compiled
        .description
        .components
        .get(component_index)
        .ok_or("source.age.tilemap-component: unknown package component")?;
    let mut fields: Vec<_> = component
        .scene
        .iter()
        .filter_map(|row| match &row.element {
            AgeSceneElement::TileMap(map) => match &map.camera_x {
                AgeTileMapCamera::ModelField(name) => Some(name.as_str()),
                AgeTileMapCamera::Constant(_) => None,
            },
            _ => None,
        })
        .collect();
    fields.sort_unstable();
    fields.dedup();
    let model =
        observe_package_scalar_fields(compiled, component_index, instance, Some(&fields), limits)?;
    project_tilemap_rows(&compiled.description, component_index, |name| {
        match model.iter().find(|(field, _)| field == name) {
            Some((_, ComponentFieldValue::Int(value))) => Ok(*value),
            _ => Err("missing AV camera state".into()),
        }
    })
}

/// Join checked asset bindings with the camera fields of one guest instance.
/// The caller supplies the actual state reader for its execution backend.
pub fn project_tilemap_rows(
    description: &AgePackageDescription,
    component_index: usize,
    mut read_camera: impl FnMut(&str) -> Result<i32, String>,
) -> Result<Vec<ObservedTileMapRow>, String> {
    let component = description
        .components
        .get(component_index)
        .ok_or("source.age.tilemap-component: unknown package component")?;
    component
        .scene
        .iter()
        .filter_map(|row| match &row.element {
            AgeSceneElement::TileMap(map) => Some((row, map)),
            _ => None,
        })
        .map(|(row, map)| {
            let error = |detail: &str| {
                format!(
                    "source.age.tilemap-binding @{}..{}: {}",
                    row.span.start, row.span.end, detail
                )
            };
            let reference = component
                .resource_refs
                .iter()
                .find(|reference| reference.row == row.name && reference.attr == "asset")
                .ok_or_else(|| error("missing checked tilemap asset"))?;
            let AgeResourceTarget::Resource { module, name, port } = &reference.target else {
                return Err(error("tilemap asset must resolve to a module resource"));
            };
            let resource = description
                .resources
                .iter()
                .find(|asset| {
                    &asset.module == module
                        && &asset.name == name
                        && port == TILE_MAP_PORT
                        && asset.op == TILE_MAP_LOAD_SYMBOL
                })
                .ok_or_else(|| error("missing checked map2d.load declaration"))?;
            let path = resource
                .symbol
                .as_ref()
                .ok_or_else(|| error("map2d.load requires a literal asset path"))?;
            let camera_x = match &map.camera_x {
                AgeTileMapCamera::Constant(value) => *value,
                AgeTileMapCamera::ModelField(name) => {
                    read_camera(name).map_err(|detail| error(&detail))?
                }
            };
            Ok(ObservedTileMapRow {
                name: row.name.clone(),
                asset_module: module.clone(),
                asset_name: name.clone(),
                path: path.clone(),
                layer: map.layer,
                order: map.order,
                camera_x,
            })
        })
        .collect()
}
