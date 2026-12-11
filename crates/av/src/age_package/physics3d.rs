//! IF-AGE-GFX-AV/W2-2 descriptors and typed host inputs.

use ace_core::source::age_package::physics3d::{
    CharacterController, Collider, PhysicsRow, PhysicsWorld, RigidBody, VehicleController,
};
use ace_core::source::age_package::w2::SceneEventArg;
use ace_core::source::age_package::{AgePackageDescription, AgeSceneElement};
use serde::{Deserialize, Serialize};

pub use ace_core::source::age_package::physics3d::{
    ColliderGeometry, PhysicsMessage, RigidBodyMode,
};

#[derive(Debug, Clone, PartialEq)]
pub struct ObservedPhysicsScene {
    pub world: PhysicsWorld,
    pub bodies: Vec<(String, RigidBody)>,
    pub colliders: Vec<Collider>,
    pub characters: Vec<(String, CharacterController)>,
    pub vehicles: Vec<(String, VehicleController)>,
}

pub fn project_physics3d(
    description: &AgePackageDescription,
    component_index: usize,
) -> Option<ObservedPhysicsScene> {
    let component = description.components.get(component_index)?;
    let rows = component.scene.iter().filter_map(|row| match &row.element {
        AgeSceneElement::Physics3d(entry) => Some((&row.name, entry.as_ref())),
        _ => None,
    });
    let world = rows.clone().find_map(|(_, row)| match row {
        PhysicsRow::World(world) => Some(world.clone()),
        _ => None,
    })?;
    let mut scene = ObservedPhysicsScene {
        world,
        bodies: Vec::new(),
        colliders: Vec::new(),
        characters: Vec::new(),
        vehicles: Vec::new(),
    };
    for (name, row) in rows {
        match row {
            PhysicsRow::World(_) => {}
            PhysicsRow::Body(body) => scene.bodies.push((name.clone(), body.clone())),
            PhysicsRow::Collider(collider) => scene.colliders.push(collider.clone()),
            PhysicsRow::Character(character) => {
                scene.characters.push((name.clone(), character.clone()))
            }
            PhysicsRow::Vehicle(vehicle) => scene.vehicles.push((name.clone(), vehicle.clone())),
        }
    }
    Some(scene)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PhysicsBodyRef {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance: Option<u32>,
}

impl PhysicsBodyRef {
    pub fn event_args<'a>(
        &'a self,
        other: &'a Self,
    ) -> Result<[SceneEventArg<'a>; 4], &'static str> {
        let index = |body: &Self| {
            body.instance
                .map_or(Ok(-1), i32::try_from)
                .map_err(|_| "physics.event: instance index out of range")
        };
        Ok([
            SceneEventArg::Text(&self.name),
            SceneEventArg::Int(index(self)?),
            SceneEventArg::Text(&other.name),
            SceneEventArg::Int(index(other)?),
        ])
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "command", deny_unknown_fields)]
pub enum PhysicsCommand {
    ApplyImpulse {
        body: PhysicsBodyRef,
        impulse: [f32; 3],
    },
    SetLinearVelocity {
        body: PhysicsBodyRef,
        velocity: [f32; 3],
    },
    TeleportBody {
        body: PhysicsBodyRef,
        position: [f32; 3],
        rotation: [f32; 4],
    },
    CharacterMove {
        id: String,
        velocity: [f32; 3],
        jump: bool,
    },
    VehicleDrive {
        id: String,
        throttle: f32,
        steer: f32,
        brake: f32,
    },
}
