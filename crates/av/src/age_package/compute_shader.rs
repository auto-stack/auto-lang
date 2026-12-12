//! Typed AV-facing W3-2 GPU compute particles and custom WGSL material rows and commands.

use ace_core::source::age_package::{AgePackageDescription, AgeSceneElement};
use serde::{Deserialize, Serialize};

pub use ace_core::source::age_package::compute_shader::{
    ComputeParticleBlend, ComputeParticleMode, ComputeParticles3d, ComputeShaderRow,
    CustomMaterial3d, CustomMaterialPreset,
};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ObservedComputeShader {
    pub compute_particles: Vec<(String, ComputeParticles3d)>,
    pub custom_materials: Vec<(String, CustomMaterial3d)>,
}

pub fn project_compute_shader(
    description: &AgePackageDescription,
    index: usize,
) -> Option<ObservedComputeShader> {
    let component = description.components.get(index)?;
    let mut out = ObservedComputeShader::default();
    for row in &component.scene {
        let AgeSceneElement::ComputeShader(item) = &row.element else {
            continue;
        };
        match item.as_ref() {
            ComputeShaderRow::ComputeParticles(cfg) => {
                out.compute_particles.push((row.name.clone(), cfg.clone()));
            }
            ComputeShaderRow::CustomMaterial(cfg) => {
                out.custom_materials.push((row.name.clone(), cfg.clone()));
            }
        }
    }
    (!out.compute_particles.is_empty() || !out.custom_materials.is_empty()).then_some(out)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "command", deny_unknown_fields)]
pub enum ComputeShaderCommand {
    SetParticleCount {
        id: String,
        count: u32,
    },
    SetParticleSoftRange {
        id: String,
        soft_depth_range: f32,
    },
    SetCustomWgsl {
        id: String,
        wgsl_fragment: String,
        preset: Option<String>,
    },
    SetCustomUniforms {
        id: String,
        slot: u8,
        value: [f32; 4],
    },
}
