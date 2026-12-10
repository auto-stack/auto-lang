//! Typed AV-facing W2-3 parameters and commands.

use ace_core::source::age_package::{AgePackageDescription, AgeSceneElement};
use serde::{Deserialize, Serialize};

pub use ace_core::source::age_package::effects3d::{
    DeformModel, ParticleBlending, ParticleEmitter, ParticleShape,
};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ObservedEffectsScene {
    pub emitters: Vec<(String, ParticleEmitter)>,
    pub models: Vec<(String, DeformModel)>,
}

pub fn project_effects3d(
    description: &AgePackageDescription,
    index: usize,
) -> Option<ObservedEffectsScene> {
    let component = description.components.get(index)?;
    let mut effects = ObservedEffectsScene::default();
    for row in &component.scene {
        match &row.element {
            AgeSceneElement::ParticleEmitter3d(config) => effects
                .emitters
                .push((row.name.clone(), (**config).clone())),
            AgeSceneElement::DeformModel3d(config) => {
                effects.models.push((row.name.clone(), (**config).clone()))
            }
            _ => {}
        }
    }
    (!effects.emitters.is_empty() || !effects.models.is_empty()).then_some(effects)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "command", deny_unknown_fields)]
pub enum EffectsCommand {
    EmitBurst {
        id: String,
        count: u32,
    },
    SetEmitterPlaying {
        id: String,
        playing: bool,
    },
    SetModelPose {
        id: String,
        #[serde(default)]
        clip: Option<String>,
        #[serde(default)]
        blend_to: Option<String>,
        #[serde(default)]
        blend_weight: f32,
        #[serde(default)]
        morph_weights: Option<Vec<f32>>,
        seconds: f32,
    },
}
