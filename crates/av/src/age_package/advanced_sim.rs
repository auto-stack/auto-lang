//! Typed AV-facing W3-3 NavMesh, IK, Keyframe/Morph, Transmission, and Advanced PostFX rows & commands.

use ace_core::source::age_package::{AgePackageDescription, AgeSceneElement};
use serde::{Deserialize, Serialize};

pub use ace_core::source::age_package::advanced_sim::{
    AdvancedSimRow, IkChain3d, IkSolverKind, KeyframePreset, KeyframeRig3d, NavAgent3d,
    NavMesh3d, NavMeshPreset, PostFxAdvanced3d, TransmissionMaterial3d,
};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ObservedAdvancedSim {
    pub navmeshes: Vec<(String, NavMesh3d)>,
    pub nav_agents: Vec<(String, NavAgent3d)>,
    pub ik_chains: Vec<(String, IkChain3d)>,
    pub keyframe_rigs: Vec<(String, KeyframeRig3d)>,
    pub transmissions: Vec<(String, TransmissionMaterial3d)>,
    pub postfx_advanced: Vec<(String, PostFxAdvanced3d)>,
}

pub fn project_advanced_sim(
    description: &AgePackageDescription,
    index: usize,
) -> Option<ObservedAdvancedSim> {
    let component = description.components.get(index)?;
    let mut out = ObservedAdvancedSim::default();
    for row in &component.scene {
        let AgeSceneElement::AdvancedSim(item) = &row.element else {
            continue;
        };
        match item.as_ref() {
            AdvancedSimRow::NavMesh(cfg) => out.navmeshes.push((row.name.clone(), cfg.clone())),
            AdvancedSimRow::NavAgent(cfg) => out.nav_agents.push((row.name.clone(), cfg.clone())),
            AdvancedSimRow::IkChain(cfg) => out.ik_chains.push((row.name.clone(), cfg.clone())),
            AdvancedSimRow::KeyframeRig(cfg) => out.keyframe_rigs.push((row.name.clone(), cfg.clone())),
            AdvancedSimRow::TransmissionMaterial(cfg) => out.transmissions.push((row.name.clone(), cfg.clone())),
            AdvancedSimRow::PostFxAdvanced(cfg) => out.postfx_advanced.push((row.name.clone(), cfg.clone())),
        }
    }
    (!out.navmeshes.is_empty()
        || !out.nav_agents.is_empty()
        || !out.ik_chains.is_empty()
        || !out.keyframe_rigs.is_empty()
        || !out.transmissions.is_empty()
        || !out.postfx_advanced.is_empty())
    .then_some(out)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "command", deny_unknown_fields)]
pub enum AdvancedSimCommand {
    SetNavGoal {
        id: String,
        goal: [f32; 3],
    },
    SetIkTarget {
        id: String,
        target: [f32; 3],
    },
    SetTransmissionParams {
        id: String,
        ior: f32,
        transmission: f32,
        thickness: f32,
        roughness: f32,
        dispersion: f32,
    },
    SetPostFxAdvanced {
        id: String,
        ssao_enabled: bool,
        ssao_intensity: f32,
        dof_enabled: bool,
        dof_focus_distance: f32,
        dof_focus_range: f32,
        dof_bokeh_radius: f32,
    },
    SetKeyframeMorph {
        id: String,
        morph_weight: f32,
    },
}
