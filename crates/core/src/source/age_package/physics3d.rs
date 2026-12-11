//! Literal 3D physics declarations admitted by the shared AGE package frontdoor.

use std::collections::{BTreeMap, BTreeSet};

use crate::atom_text::Diagnostic;
use crate::source::age_component::{ComponentNode, ComponentSceneInstance};
use crate::source::age_h0::text_diag;
use crate::source::age_resources::{is_physics_row, CAP_AGE3D_RAPIER_PHYSICS};
use crate::source::ast::{Expr, ExprKind};

#[derive(Debug, Clone, PartialEq)]
pub enum PhysicsRow {
    World(PhysicsWorld),
    Body(RigidBody),
    Collider(Collider),
    Character(CharacterController),
    Vehicle(VehicleController),
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhysicsWorld {
    pub gravity: [f32; 3],
    pub fixed_dt: f32,
    pub max_substeps: u8,
    pub seed: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RigidBodyMode {
    Fixed,
    Dynamic,
    Kinematic,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RigidBody {
    pub target_node: String,
    pub mode: RigidBodyMode,
    pub linear_velocity: [f32; 3],
    pub trigger_velocity: [f32; 3],
    pub linear_damping: f32,
    pub angular_damping: f32,
    pub ccd_enabled: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ColliderGeometry {
    Box([f32; 3]),
    Sphere(f32),
    Capsule {
        half_height: f32,
        radius: f32,
    },
    Cylinder {
        half_height: f32,
        radius: f32,
    },
    ConvexHull(Vec<[f32; 3]>),
    TriMesh {
        vertices: Vec<[f32; 3]>,
        triangles: Vec<[u32; 3]>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Collider {
    pub body: String,
    pub geometry: ColliderGeometry,
    pub offset: [f32; 3],
    pub rotation: [f32; 3],
    pub mass: Option<f32>,
    pub density: f32,
    pub friction: f32,
    pub restitution: f32,
    pub is_sensor: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CharacterController {
    pub body: String,
    pub radius: f32,
    pub half_height: f32,
    pub max_slope_deg: f32,
    pub step_height: f32,
    pub snap_to_ground: f32,
    pub jump_speed: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VehicleController {
    pub body: String,
    pub wheel_nodes: [String; 4],
    pub wheel_radius: f32,
    pub rest_length: f32,
    pub suspension_stiffness: f32,
    pub suspension_damping: f32,
    pub suspension_travel: f32,
    pub max_steer_deg: f32,
    pub max_engine_force: f32,
    pub max_brake_force: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhysicsMessage {
    CollisionStart,
    CollisionEnd,
    TriggerEnter,
    TriggerExit,
}

impl PhysicsMessage {
    pub fn name(self) -> &'static str {
        match self {
            Self::CollisionStart => "CollisionStart",
            Self::CollisionEnd => "CollisionEnd",
            Self::TriggerEnter => "TriggerEnter",
            Self::TriggerExit => "TriggerExit",
        }
    }

    fn from_name(name: &str) -> Option<Self> {
        [
            Self::CollisionStart,
            Self::CollisionEnd,
            Self::TriggerEnter,
            Self::TriggerExit,
        ]
        .into_iter()
        .find(|message| message.name() == name)
    }
}

pub(super) fn check_profile(
    node: &ComponentNode,
    capabilities: &[String],
) -> Result<BTreeMap<usize, PhysicsRow>, Diagnostic> {
    let scene = &node.view.scene_components;
    let physical: Vec<_> = scene
        .iter()
        .enumerate()
        .filter(|(_, row)| is_physics_row(&row.kind))
        .collect();
    let Some((_, first)) = physical.first().copied() else {
        return Ok(BTreeMap::new());
    };
    if !capabilities
        .iter()
        .any(|cap| cap == CAP_AGE3D_RAPIER_PHYSICS)
    {
        return Err(text_diag(
            "source.age.physics-capability",
            "physics scene rows require age3d.physics-rapier3d.v1",
            first.span,
        ));
    }
    if node.view.exit != "view-3d"
        || physical
            .iter()
            .filter(|(_, row)| row.kind == "physicsWorld3d")
            .count()
            != 1
    {
        return Err(text_diag(
            "source.age.physics-world",
            "physics scene rows require one physicsWorld3d in a view-3d",
            first.span,
        ));
    }
    let mut by_name = BTreeMap::<&str, &ComponentSceneInstance>::new();
    let mut repeated = BTreeSet::new();
    for row in scene {
        if by_name.insert(&row.name, row).is_some() {
            repeated.insert(row.name.as_str());
        }
    }
    let mut result = BTreeMap::new();
    for (index, row) in physical {
        if row.parent_row.is_some() || repeated.contains(row.name.as_str()) {
            return Err(text_diag(
                "source.age.physics-row",
                "physics declarations must have unique names at the view root",
                row.span,
            ));
        }
        result.insert(index, Row::new(row)?.parse()?);
    }
    let mut bodies = BTreeMap::new();
    let sensor_bodies: BTreeSet<_> = result.values().filter_map(|row| match row {
        PhysicsRow::Collider(collider) if collider.is_sensor => Some(collider.body.as_str()),
        _ => None,
    }).collect();
    let mut render_targets = BTreeSet::new();
    let render_target = |name: &str, instanced: bool| {
        !repeated.contains(name)
            && by_name.get(name).is_some_and(|row| {
                row.parent_row.is_none()
                    && (matches!(row.kind.as_str(), "primitive3d" | "model3d")
                        || instanced && row.kind == "instancedMesh")
            })
    };
    for (&index, row) in &result {
        if let PhysicsRow::Body(body) = row {
            if !render_target(&body.target_node, true)
                || !render_targets.insert(body.target_node.as_str())
            {
                return Err(text_diag("source.age.physics-target",
                    "target_node requires an unbound primitive3d, model3d or instancedMesh at the view root",
                    scene[index].span));
            }
            if body.trigger_velocity != [0.0; 3] && !sensor_bodies.contains(scene[index].name.as_str()) {
                return Err(text_diag(
                    "source.age.physics-trigger",
                    "trigger_velocity requires a sensor collider bound to the body",
                    scene[index].span,
                ));
            }
            bodies.insert(scene[index].name.as_str(), body);
        }
    }
    let mut controllers = BTreeSet::new();
    for (&index, row) in &result {
        let declaration = &scene[index];
        let binding = |name: &str| {
            bodies.get(name).copied().ok_or_else(|| {
                text_diag(
                    "source.age.physics-body",
                    format!("unknown rigidBody3d {name:?}"),
                    declaration.span,
                )
            })
        };
        match row {
            PhysicsRow::Collider(collider) => {
                binding(&collider.body)?;
            }
            PhysicsRow::Character(character) => {
                let body = binding(&character.body)?;
                if body.mode != RigidBodyMode::Kinematic
                    || !render_target(&body.target_node, false)
                    || !controllers.insert(character.body.as_str())
                {
                    return Err(text_diag(
                        "source.age.physics-character",
                        "a character requires one unbound non-instanced kinematic body",
                        declaration.span,
                    ));
                }
            }
            PhysicsRow::Vehicle(vehicle) => {
                let body = binding(&vehicle.body)?;
                if body.mode != RigidBodyMode::Dynamic
                    || !render_target(&body.target_node, false)
                    || !controllers.insert(vehicle.body.as_str())
                    || vehicle.wheel_nodes.iter().any(|wheel| {
                        !render_target(wheel, false) || !render_targets.insert(wheel.as_str())
                    })
                {
                    return Err(text_diag("source.age.physics-vehicle",
                        "a vehicle requires one unbound dynamic chassis and four distinct unbound visual wheels", declaration.span));
                }
            }
            _ => {}
        }
    }
    for message in &node.messages {
        if PhysicsMessage::from_name(&message.name).is_none() {
            continue;
        }
        let payload: Vec<_> = message.payload.iter().map(String::as_str).collect();
        if message.outbound
            || !matches!(
                payload.as_slice(),
                ["str" | "Str", "int" | "i32", "str" | "Str", "int" | "i32"]
            )
        {
            return Err(text_diag(
                "source.age.physics-payload",
                format!(
                    "{} requires a local message payload (str, int, str, int)",
                    message.name
                ),
                message.span,
            ));
        }
    }
    Ok(result)
}

struct Row<'a> {
    row: &'a ComponentSceneInstance,
    attrs: BTreeMap<&'a str, &'a Expr>,
}

impl<'a> Row<'a> {
    fn new(row: &'a ComponentSceneInstance) -> Result<Self, Diagnostic> {
        let mut attrs = BTreeMap::new();
        for attr in &row.attrs {
            if attrs.insert(attr.key.as_str(), &attr.value).is_some() {
                return Err(text_diag(
                    "source.age.physics-attr",
                    format!("repeated {}.{}", row.name, attr.key),
                    attr.span,
                ));
            }
        }
        Ok(Self { row, attrs })
    }

    fn parse(&self) -> Result<PhysicsRow, Diagnostic> {
        let body = || self.required("body", string, "a rigidBody3d name");
        Ok(match self.row.kind.as_str() {
            "physicsWorld3d" => PhysicsRow::World(PhysicsWorld {
                gravity: self.default(
                    "gravity",
                    vec3,
                    [0.0, -9.81, 0.0],
                    "a finite numeric triple",
                )?,
                fixed_dt: self.number("fixed_dt", 1.0 / 60.0, 1.0 / 240.0, 1.0 / 30.0)?,
                max_substeps: self.default(
                    "max_substeps",
                    |expr| int(expr).filter(|n| (1..=32).contains(n)).map(|n| n as u8),
                    4,
                    "an integer in [1, 32]",
                )?,
                seed: self.default("seed", int, 0, "an integer")?,
            }),
            "rigidBody3d" => PhysicsRow::Body(RigidBody {
                target_node: self.required("target_node", string, "a visual row name")?,
                mode: self.required(
                    "body_type",
                    |expr| match string(expr)?.as_str() {
                        "fixed" => Some(RigidBodyMode::Fixed),
                        "dynamic" => Some(RigidBodyMode::Dynamic),
                        "kinematic" => Some(RigidBodyMode::Kinematic),
                        _ => None,
                    },
                    "fixed, dynamic, or kinematic",
                )?,
                linear_velocity: self.default(
                    "linear_velocity",
                    vec3,
                    [0.0; 3],
                    "a finite numeric triple",
                )?,
                trigger_velocity: self.default(
                    "trigger_velocity",
                    vec3,
                    [0.0; 3],
                    "a finite world-space velocity delta",
                )?,
                linear_damping: self.number("linear_damping", 0.0, 0.0, f32::MAX)?,
                angular_damping: self.number("angular_damping", 0.0, 0.0, f32::MAX)?,
                ccd_enabled: self.default("ccd_enabled", boolean, false, "a boolean")?,
            }),
            "collider3d" => PhysicsRow::Collider(Collider {
                body: body()?,
                geometry: self.geometry()?,
                offset: self.default("offset", vec3, [0.0; 3], "a finite numeric triple")?,
                rotation: self.default(
                    "rotation",
                    vec3,
                    [0.0; 3],
                    "a finite Euler angle triple",
                )?,
                mass: self
                    .attrs
                    .contains_key("mass")
                    .then(|| self.required("mass", positive, "a positive mass"))
                    .transpose()?,
                density: self.number("density", 1.0, 0.0, f32::MAX)?,
                friction: self.number("friction", 0.5, 0.0, f32::MAX)?,
                restitution: self.number("restitution", 0.0, 0.0, 1.0)?,
                is_sensor: self.default("is_sensor", boolean, false, "a boolean")?,
            }),
            "characterController3d" => PhysicsRow::Character(CharacterController {
                body: body()?,
                radius: self.required("radius", positive, "a positive radius")?,
                half_height: self.required("half_height", positive, "a positive half height")?,
                max_slope_deg: self.default(
                    "max_slope_deg",
                    |expr| number(expr).filter(|v| (0.0..90.0).contains(v)),
                    45.0,
                    "degrees in [0, 90)",
                )?,
                step_height: self.number("step_height", 0.35, 0.0, 10.0)?,
                snap_to_ground: self.number("snap_to_ground", 0.20, 0.0, 10.0)?,
                jump_speed: self.default("jump_speed", positive, 4.5, "a positive speed")?,
            }),
            _ => {
                let rest_length =
                    self.default("rest_length", positive, 0.48, "a positive length")?;
                let suspension_travel = self.default(
                    "suspension_travel",
                    |expr| positive(expr).filter(|v| *v <= rest_length),
                    0.25_f32.min(rest_length),
                    "a positive length up to rest_length",
                )?;
                PhysicsRow::Vehicle(VehicleController {
                    body: body()?,
                    wheel_nodes: self.required(
                        "wheel_nodes",
                        |expr| {
                            sequence(expr)?
                                .iter()
                                .map(string)
                                .collect::<Option<Vec<_>>>()?
                                .try_into()
                                .ok()
                        },
                        "four visual row names",
                    )?,
                    wheel_radius: self.default(
                        "wheel_radius",
                        positive,
                        0.29,
                        "a positive radius",
                    )?,
                    rest_length,
                    suspension_stiffness: self.default(
                        "suspension_stiffness",
                        positive,
                        22.0,
                        "a positive stiffness",
                    )?,
                    suspension_damping: self.default(
                        "suspension_damping",
                        positive,
                        3.4,
                        "a positive damping",
                    )?,
                    suspension_travel,
                    max_steer_deg: self.default(
                        "max_steer_deg",
                        |expr| number(expr).filter(|v| (0.0..90.0).contains(v)),
                        28.0,
                        "degrees in [0, 90)",
                    )?,
                    max_engine_force: self.default(
                        "max_engine_force",
                        positive,
                        240.0,
                        "a positive force",
                    )?,
                    max_brake_force: self.default(
                        "max_brake_force",
                        positive,
                        900.0,
                        "a positive force",
                    )?,
                })
            }
        })
    }

    fn geometry(&self) -> Result<ColliderGeometry, Diagnostic> {
        let shape = self.required("shape", string, "a collider shape name")?;
        let radius = || self.required("radius", positive, "a positive radius");
        let half_height = || self.required("half_height", positive, "a positive half height");
        let vertices = || {
            self.required(
                "vertices",
                |expr| {
                    let points = sequence(expr)?;
                    if !(3..=65_536).contains(&points.len()) {
                        return None;
                    }
                    points.iter().map(vec3).collect::<Option<Vec<_>>>()
                },
                "3–65536 finite numeric triples",
            )
        };
        let (geometry, fields): (_, &[_]) = match shape.as_str() {
            "box" => (
                ColliderGeometry::Box(self.required(
                    "half_extents",
                    |expr| vec3(expr).filter(|values| values.iter().all(|v| *v > 0.0)),
                    "three positive half extents",
                )?),
                &["half_extents"],
            ),
            "sphere" => (ColliderGeometry::Sphere(radius()?), &["radius"]),
            "capsule" => (
                ColliderGeometry::Capsule {
                    half_height: half_height()?,
                    radius: radius()?,
                },
                &["radius", "half_height"],
            ),
            "cylinder" => (
                ColliderGeometry::Cylinder {
                    half_height: half_height()?,
                    radius: radius()?,
                },
                &["radius", "half_height"],
            ),
            "convex_hull" => (ColliderGeometry::ConvexHull(vertices()?), &["vertices"]),
            "trimesh" => {
                let vertices = vertices()?;
                let triangles = self.required(
                    "triangles",
                    |expr| {
                        let faces = sequence(expr)?;
                        if faces.is_empty() {
                            return None;
                        }
                        faces
                            .iter()
                            .map(|face| {
                                let indices = sequence(face)?;
                                let [a, b, c] = indices else {
                                    return None;
                                };
                                let index = |item| {
                                    int(item)
                                        .filter(|value| (0..vertices.len() as i32).contains(value))
                                        .map(|value| value as u32)
                                };
                                Some([index(a)?, index(b)?, index(c)?])
                            })
                            .collect::<Option<Vec<_>>>()
                    },
                    "triangles with indices into vertices",
                )?;
                (
                    ColliderGeometry::TriMesh {
                        vertices,
                        triangles,
                    },
                    &["vertices", "triangles"],
                )
            }
            _ => {
                return Err(self.invalid(
                    "shape",
                    "box, sphere, capsule, cylinder, convex_hull or trimesh",
                ))
            }
        };
        for field in [
            "half_extents",
            "radius",
            "half_height",
            "vertices",
            "triangles",
        ] {
            if self.attrs.contains_key(field) && !fields.contains(&field) {
                return Err(self.invalid(field, "a field supported by the selected collider shape"));
            }
        }
        Ok(geometry)
    }

    fn required<T>(
        &self,
        key: &str,
        parse: impl FnOnce(&Expr) -> Option<T>,
        expected: &str,
    ) -> Result<T, Diagnostic> {
        self.attrs
            .get(key)
            .and_then(|expr| parse(expr))
            .ok_or_else(|| self.invalid(key, expected))
    }

    fn default<T>(
        &self,
        key: &str,
        parse: impl FnOnce(&Expr) -> Option<T>,
        default: T,
        expected: &str,
    ) -> Result<T, Diagnostic> {
        match self.attrs.get(key) {
            Some(expr) => parse(expr).ok_or_else(|| self.invalid(key, expected)),
            None => Ok(default),
        }
    }

    fn number(&self, key: &str, default: f32, min: f32, max: f32) -> Result<f32, Diagnostic> {
        self.default(
            key,
            |expr| number(expr).filter(|value| (min..=max).contains(value)),
            default,
            &format!("a finite number in [{min}, {max}]"),
        )
    }

    fn invalid(&self, key: &str, expected: &str) -> Diagnostic {
        text_diag(
            "source.age.physics-value",
            format!("{}.{} requires {}", self.row.name, key, expected),
            self.attrs.get(key).map_or(self.row.span, |expr| expr.span),
        )
    }
}

fn string(expr: &Expr) -> Option<String> {
    match &expr.kind {
        ExprKind::StrLit(value) if !value.is_empty() => Some(value.clone()),
        _ => None,
    }
}

fn boolean(expr: &Expr) -> Option<bool> {
    match expr.kind {
        ExprKind::BoolLit(value) => Some(value),
        _ => None,
    }
}

fn int(expr: &Expr) -> Option<i32> {
    match expr.kind {
        ExprKind::IntLit(value) => Some(value),
        _ => None,
    }
}

fn number(expr: &Expr) -> Option<f32> {
    int(expr)
        .map(|value| value as f32)
        .or_else(|| super::f32_literal(expr))
        .filter(|value| value.is_finite())
}

fn positive(expr: &Expr) -> Option<f32> {
    number(expr).filter(|value| *value > 0.0)
}

fn vec3(expr: &Expr) -> Option<[f32; 3]> {
    let [a, b, c] = sequence(expr)? else {
        return None;
    };
    Some([number(a)?, number(b)?, number(c)?])
}

fn sequence(expr: &Expr) -> Option<&[Expr]> {
    match &expr.kind {
        ExprKind::ArrayLit(values) | ExprKind::TupleLit(values) => Some(values),
        _ => None,
    }
}
