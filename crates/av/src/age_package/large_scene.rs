//! Typed AV-facing W3-1 large-scene parameters and commands.

use ace_core::source::age_package::{AgePackageDescription, AgeSceneElement};
use serde::{Deserialize, Serialize};

pub use ace_core::source::age_package::large_scene::{
    BatchedMesh3d, ClusteredLights3d, LargeSceneRow, Terrain3d, VoxelChunk3d, VoxelPreset,
};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ObservedLargeScene {
    pub batched_meshes: Vec<(String, BatchedMesh3d)>,
    pub terrains: Vec<(String, Terrain3d)>,
    pub voxel_chunks: Vec<(String, VoxelChunk3d)>,
    pub clustered_lights: Vec<(String, ClusteredLights3d)>,
}

pub fn project_large_scene(
    description: &AgePackageDescription,
    index: usize,
) -> Option<ObservedLargeScene> {
    let component = description.components.get(index)?;
    let mut out = ObservedLargeScene::default();
    for row in &component.scene {
        let AgeSceneElement::LargeScene(large) = &row.element else {
            continue;
        };
        match large.as_ref() {
            LargeSceneRow::BatchedMesh(cfg) => {
                out.batched_meshes.push((row.name.clone(), cfg.clone()));
            }
            LargeSceneRow::Terrain(cfg) => {
                out.terrains.push((row.name.clone(), cfg.clone()));
            }
            LargeSceneRow::VoxelChunk(cfg) => {
                out.voxel_chunks.push((row.name.clone(), cfg.clone()));
            }
            LargeSceneRow::ClusteredLights(cfg) => {
                out.clustered_lights.push((row.name.clone(), cfg.clone()));
            }
        }
    }
    (!out.batched_meshes.is_empty()
        || !out.terrains.is_empty()
        || !out.voxel_chunks.is_empty()
        || !out.clustered_lights.is_empty())
    .then_some(out)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "command", deny_unknown_fields)]
pub enum LargeSceneCommand {
    SetVoxel {
        id: String,
        x: u32,
        y: u32,
        z: u32,
        block: u8,
    },
    ToggleCulling {
        id: String,
        enabled: bool,
    },
    ToggleLod {
        id: String,
        enabled: bool,
    },
    SetLightCount {
        id: String,
        count: u32,
    },
}
