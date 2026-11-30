use ace_core::source::age_package::{
    AgePackageCompilation, AgeResourceTarget, AgeSceneElement, AgeTileMapCamera,
};
use ace_core::source::age_resources::{TILE_MAP_LOAD_SYMBOL, TILE_MAP_PORT};

use super::{observe_package_scalar_fields, ComponentFieldValue, ExecLimits};

/// One checked view row and its camera value from the requested AV instance.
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
    component
        .scene
        .iter()
        .filter_map(|row| match &row.element {
            AgeSceneElement::TileMap(map) => Some((row, map)),
            _ => None,
        })
        .map(|(row, map)| {
            let error = |detail| {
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
            let resource = compiled
                .description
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
                    match model.iter().find(|(field, _)| field == name) {
                        Some((_, ComponentFieldValue::Int(value))) => *value,
                        _ => return Err(error("missing AV camera state")),
                    }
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
