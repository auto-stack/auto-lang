//! Typed AV-facing W3-4 3D Gaussian Splatting rows and commands.

use ace_core::source::age_package::{AgePackageDescription, AgeSceneElement};
use serde::{Deserialize, Serialize};

pub use ace_core::source::age_package::gaussian_splat::{Splat3d, SplatPreset, SplatSortMode};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ObservedGaussianSplat {
    pub splats: Vec<(String, Splat3d)>,
}

pub fn project_gaussian_splat(
    description: &AgePackageDescription,
    index: usize,
) -> Option<ObservedGaussianSplat> {
    let component = description.components.get(index)?;
    let mut out = ObservedGaussianSplat::default();
    for row in &component.scene {
        if let AgeSceneElement::GaussianSplat(splat) = &row.element {
            out.splats.push((row.name.clone(), splat.as_ref().clone()));
        }
    }
    (!out.splats.is_empty()).then_some(out)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "command", deny_unknown_fields)]
pub enum SplatCommand {
    SetSplatParams {
        id: String,
        splat_scale: f32,
        opacity_scale: f32,
        sort_mode: String,
        depth_test: bool,
    },
    SetSplatPose {
        id: String,
        position: [f32; 3],
        rotation: [f32; 3],
        scale: f32,
    },
}
