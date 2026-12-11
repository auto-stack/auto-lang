use ace_av_core::contract::Value;
use ace_core::atom_text::Span;
use ace_core::source::age_package::{
    AgePackageCompilation, AgePackageComponent, AgePackageDescription, AgeSceneElement, AgeSceneRow,
};
use ace_core::source::age_resources::{MAX_DIR_LIGHTS, MAX_POINT_LIGHTS, MAX_SPOT_LIGHTS};

use super::procedural_instancing::{
    observe_procedural_instancing, project_procedural_instancing, ObservedProceduralScene,
};
use super::scene_values::{has, SceneValues};
use super::ExecLimits;

#[derive(Clone, Debug, PartialEq)]
pub struct ObservedHemisphereLight {
    pub name: String,
    pub span: Span,
    pub sky_color: [f32; 3],
    pub ground_color: [f32; 3],
    pub energy: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ObservedDirLight {
    pub name: String,
    pub span: Span,
    pub direction: [f32; 3],
    pub color: [f32; 3],
    pub energy: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ObservedPointLight {
    pub name: String,
    pub span: Span,
    pub position: [f32; 3],
    pub color: [f32; 3],
    pub energy: f32,
    pub distance: f32,
    pub decay: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ObservedSpotLight {
    pub name: String,
    pub span: Span,
    pub position: [f32; 3],
    pub target: [f32; 3],
    pub color: [f32; 3],
    pub energy: f32,
    pub distance: f32,
    pub decay: f32,
    pub angle: f32,
    pub penumbra: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ObservedSky3d {
    pub name: String,
    pub span: Span,
    pub sun_direction: [f32; 3],
    pub turbidity: f32,
    pub rayleigh: f32,
    pub mie_coefficient: f32,
    pub mie_directional_g: f32,
    pub exposure: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ObservedEnvLight {
    pub name: String,
    pub span: Span,
    pub kind: String,
    pub intensity: f32,
    pub sky_color: [f32; 3],
    pub ground_color: [f32; 3],
    pub horizon_color: [f32; 3],
}

#[derive(Clone, Debug, PartialEq)]
pub struct ObservedFog3d {
    pub name: String,
    pub span: Span,
    pub mode: String,
    pub color: [f32; 3],
    pub near: f32,
    pub far: f32,
    pub density: f32,
    pub height_min: f32,
    pub height_max: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ObservedCamera3d {
    pub name: String,
    pub span: Span,
    pub eye: [f32; 3],
    pub target: [f32; 3],
    pub fov: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ObservedCameraController3d {
    pub name: String,
    pub span: Span,
    pub mode: String,
    pub target_node: Option<String>,
    pub target: [f32; 3],
    pub distance: f32,
    pub min_distance: f32,
    pub max_distance: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub min_pitch: f32,
    pub max_pitch: f32,
    pub damping: f32,
    pub move_speed: f32,
    pub look_sensitivity: f32,
    pub auto_rotate: bool,
    pub pointer_lock: bool,
    pub follow_heading: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ObservedPostFx3d {
    pub name: String,
    pub span: Span,
    pub tonemapping: String,
    pub exposure: f32,
    pub bloom_enabled: bool,
    pub bloom_threshold: f32,
    pub bloom_strength: f32,
    pub bloom_radius: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ObservedLightingEnvScene {
    pub module: String,
    pub procedural: Option<ObservedProceduralScene>,
    pub camera: Option<ObservedCamera3d>,
    pub controller: Option<ObservedCameraController3d>,
    pub hemisphere: Option<ObservedHemisphereLight>,
    pub directionals: Vec<ObservedDirLight>,
    pub points: Vec<ObservedPointLight>,
    pub spots: Vec<ObservedSpotLight>,
    pub sky: Option<ObservedSky3d>,
    pub env: Option<ObservedEnvLight>,
    pub fog: Option<ObservedFog3d>,
    pub postfx: Option<ObservedPostFx3d>,
}

fn read_f32_or(
    values: &mut SceneValues<'_>,
    row: &AgeSceneRow,
    key: &str,
    default: f32,
) -> Result<f32, String> {
    if has(row, key) {
        values.float(row, key, None)
    } else {
        Ok(default)
    }
}

fn read_vec3_or(
    values: &mut SceneValues<'_>,
    row: &AgeSceneRow,
    key: &str,
    default: [f32; 3],
) -> Result<[f32; 3], String> {
    if has(row, key) {
        values.vector(row, key)
    } else {
        Ok(default)
    }
}

fn len_sq(v: [f32; 3]) -> f32 {
    v[0] * v[0] + v[1] * v[1] + v[2] * v[2]
}

fn check_range(row: &AgeSceneRow, key: &str, v: f32, min: f32, max: f32) -> Result<(), String> {
    if !v.is_finite() || v < min || v > max {
        return Err(format!(
            "source.age.lighting-domain: `{}`.{key} ({v}) outside [{min}, {max}]",
            row.name
        ));
    }
    Ok(())
}

fn has_lighting_rows(component: &AgePackageComponent) -> bool {
    component.scene.iter().any(|row| {
        matches!(
            &row.element,
            AgeSceneElement::HemisphereLight
                | AgeSceneElement::PbrDirectionalLight
                | AgeSceneElement::PointLight
                | AgeSceneElement::SpotLight
                | AgeSceneElement::Sky3d
                | AgeSceneElement::EnvLight { .. }
                | AgeSceneElement::Fog3d { .. }
                | AgeSceneElement::Camera3d
                | AgeSceneElement::CameraController3d { .. }
                | AgeSceneElement::Physics3d(_)
                | AgeSceneElement::ParticleEmitter3d(_)
                | AgeSceneElement::DeformModel3d(_)
                | AgeSceneElement::PostFx3d { .. }
        ) || row.kind == "model3d" && has(row, "pickable")
    })
}

/// Evaluate checked lighting, sky, IBL, fog, camera, and procedural/instanced geometry in one pass.
pub fn observe_lighting_env(
    compiled: &AgePackageCompilation,
    component_index: usize,
    instance: usize,
    time_override: Option<f32>,
    limits: &ExecLimits,
) -> Result<Option<ObservedLightingEnvScene>, String> {
    let component = compiled
        .description
        .components
        .get(component_index)
        .ok_or("source.age.lighting-component: unknown package component")?;

    let procedural =
        observe_procedural_instancing(compiled, component_index, instance, time_override, limits)?;
    if procedural.is_none() && !has_lighting_rows(component) {
        return Ok(None);
    }

    let mut values = SceneValues::new(compiled, component, instance, limits, "lighting");
    project_lighting_values(component, procedural, &mut values)
}

/// Project checked lighting, sky, IBL, fog, camera, postfx, and procedural geometry
/// from any backend (`AV`, `AC`, or `A2R`) via host-provided scalar and batch readers.
pub fn project_lighting_env<R, B>(
    description: &AgePackageDescription,
    component_index: usize,
    time_override: Option<f32>,
    mut read: R,
    batch: B,
) -> Result<Option<ObservedLightingEnvScene>, String>
where
    R: FnMut(&str, &str, Option<usize>) -> Result<Value, String>,
    B: FnMut(&str, &str, usize, f32, usize) -> Result<Vec<Vec<f32>>, String>,
{
    let component = description
        .components
        .get(component_index)
        .ok_or("source.age.lighting-component: unknown package component")?;

    let procedural = project_procedural_instancing(
        description,
        component_index,
        time_override,
        &mut read,
        batch,
    )?;
    if procedural.is_none() && !has_lighting_rows(component) {
        return Ok(None);
    }

    let mut values = SceneValues::host(component, "lighting", &mut read);
    project_lighting_values(component, procedural, &mut values)
}

fn project_lighting_values(
    component: &AgePackageComponent,
    procedural: Option<ObservedProceduralScene>,
    values: &mut SceneValues<'_>,
) -> Result<Option<ObservedLightingEnvScene>, String> {
    let mut camera = None;
    let mut controller = None;
    let mut hemisphere = None;
    let mut directionals = Vec::new();
    let mut points = Vec::new();
    let mut spots = Vec::new();
    let mut sky = None;
    let mut env = None;
    let mut fog = None;
    let mut postfx = None;

    for row in &component.scene {
        match &row.element {
            AgeSceneElement::HemisphereLight => {
                if hemisphere.is_some() {
                    return Err("source.age.lighting-budget: duplicate hemisphereLight".into());
                }
                let sky_color = read_vec3_or(values, row, "sky_color", [0.6, 0.8, 1.0])?;
                let ground_color =
                    read_vec3_or(values, row, "ground_color", [0.25, 0.2, 0.15])?;
                let energy = read_f32_or(values, row, "energy", 1.0)?;
                check_range(row, "energy", energy, 0.0, 8.0)?;
                hemisphere = Some(ObservedHemisphereLight {
                    name: row.name.clone(),
                    span: row.span,
                    sky_color,
                    ground_color,
                    energy,
                });
            }
            AgeSceneElement::PbrDirectionalLight => {
                if directionals.len() >= MAX_DIR_LIGHTS {
                    return Err(format!(
                        "source.age.lighting-budget: directionalLight count exceeds {MAX_DIR_LIGHTS}"
                    ));
                }
                let direction = values.vector(row, "direction")?;
                if len_sq(direction) <= 0.00000001 {
                    return Err(format!(
                        "source.age.lighting-domain: `{}`.direction must be non-zero",
                        row.name
                    ));
                }
                let color = read_vec3_or(values, row, "color", [1.0, 1.0, 1.0])?;
                let energy = read_f32_or(values, row, "energy", 1.0)?;
                check_range(row, "energy", energy, 0.0, 8.0)?;
                directionals.push(ObservedDirLight {
                    name: row.name.clone(),
                    span: row.span,
                    direction,
                    color,
                    energy,
                });
            }
            AgeSceneElement::PointLight => {
                if points.len() >= MAX_POINT_LIGHTS {
                    return Err(format!(
                        "source.age.lighting-budget: pointLight count exceeds {MAX_POINT_LIGHTS}"
                    ));
                }
                let position = values.vector(row, "position")?;
                let color = read_vec3_or(values, row, "color", [1.0, 1.0, 1.0])?;
                let energy = read_f32_or(values, row, "energy", 1.0)?;
                let distance = read_f32_or(values, row, "distance", 0.0)?;
                let decay = read_f32_or(values, row, "decay", 2.0)?;
                check_range(row, "energy", energy, 0.0, 100.0)?;
                if distance < 0.0 || !distance.is_finite() {
                    return Err(format!(
                        "source.age.lighting-domain: `{}`.distance must be >= 0",
                        row.name
                    ));
                }
                check_range(row, "decay", decay, 0.0, 4.0)?;
                points.push(ObservedPointLight {
                    name: row.name.clone(),
                    span: row.span,
                    position,
                    color,
                    energy,
                    distance,
                    decay,
                });
            }
            AgeSceneElement::SpotLight => {
                if spots.len() >= MAX_SPOT_LIGHTS {
                    return Err(format!(
                        "source.age.lighting-budget: spotLight count exceeds {MAX_SPOT_LIGHTS}"
                    ));
                }
                let position = values.vector(row, "position")?;
                let target = read_vec3_or(values, row, "target", [0.0, 0.0, 0.0])?;
                let diff = [
                    target[0] - position[0],
                    target[1] - position[1],
                    target[2] - position[2],
                ];
                if len_sq(diff) <= 0.00000001 {
                    return Err(format!(
                        "source.age.lighting-domain: `{}` spotLight target must differ from position",
                        row.name
                    ));
                }
                let color = read_vec3_or(values, row, "color", [1.0, 1.0, 1.0])?;
                let energy = read_f32_or(values, row, "energy", 1.0)?;
                let distance = read_f32_or(values, row, "distance", 0.0)?;
                let decay = read_f32_or(values, row, "decay", 2.0)?;
                let angle = read_f32_or(values, row, "angle", 0.5235988)?;
                let penumbra = read_f32_or(values, row, "penumbra", 0.15)?;
                check_range(row, "energy", energy, 0.0, 100.0)?;
                if distance < 0.0 || !distance.is_finite() {
                    return Err(format!(
                        "source.age.lighting-domain: `{}`.distance must be >= 0",
                        row.name
                    ));
                }
                check_range(row, "decay", decay, 0.0, 4.0)?;
                check_range(row, "angle", angle, 0.001, 1.569)?;
                check_range(row, "penumbra", penumbra, 0.0, 1.0)?;
                spots.push(ObservedSpotLight {
                    name: row.name.clone(),
                    span: row.span,
                    position,
                    target,
                    color,
                    energy,
                    distance,
                    decay,
                    angle,
                    penumbra,
                });
            }
            AgeSceneElement::Sky3d => {
                if sky.is_some() {
                    return Err("source.age.lighting-budget: duplicate sky3d".into());
                }
                let sun_direction =
                    read_vec3_or(values, row, "sun_direction", [0.3, 0.4, -0.85])?;
                if len_sq(sun_direction) <= 0.00000001 {
                    return Err(format!(
                        "source.age.lighting-domain: `{}`.sun_direction must be non-zero",
                        row.name
                    ));
                }
                let turbidity = read_f32_or(values, row, "turbidity", 4.0)?;
                let rayleigh = read_f32_or(values, row, "rayleigh", 2.0)?;
                let mie_coefficient = read_f32_or(values, row, "mie_coefficient", 0.005)?;
                let mie_directional_g = read_f32_or(values, row, "mie_directional_g", 0.8)?;
                let exposure = read_f32_or(values, row, "exposure", 0.5)?;
                check_range(row, "turbidity", turbidity, 1.0, 20.0)?;
                check_range(row, "rayleigh", rayleigh, 0.0, 10.0)?;
                check_range(row, "mie_coefficient", mie_coefficient, 0.0, 0.1)?;
                check_range(row, "mie_directional_g", mie_directional_g, 0.0, 0.999)?;
                check_range(row, "exposure", exposure, 0.01, 4.0)?;
                sky = Some(ObservedSky3d {
                    name: row.name.clone(),
                    span: row.span,
                    sun_direction,
                    turbidity,
                    rayleigh,
                    mie_coefficient,
                    mie_directional_g,
                    exposure,
                });
            }
            AgeSceneElement::EnvLight { kind } => {
                if env.is_some() {
                    return Err("source.age.lighting-budget: duplicate envLight".into());
                }
                let intensity = read_f32_or(values, row, "intensity", 1.0)?;
                check_range(row, "intensity", intensity, 0.0, 4.0)?;
                let sky_color = read_vec3_or(values, row, "sky_color", [0.8, 0.88, 1.0])?;
                let ground_color =
                    read_vec3_or(values, row, "ground_color", [0.18, 0.16, 0.15])?;
                let horizon_color =
                    read_vec3_or(values, row, "horizon_color", [0.55, 0.65, 0.78])?;
                env = Some(ObservedEnvLight {
                    name: row.name.clone(),
                    span: row.span,
                    kind: kind.clone(),
                    intensity,
                    sky_color,
                    ground_color,
                    horizon_color,
                });
            }
            AgeSceneElement::Fog3d { mode } => {
                if fog.is_some() {
                    return Err("source.age.lighting-budget: duplicate fog3d".into());
                }
                let color = read_vec3_or(values, row, "color", [0.5, 0.6, 0.7])?;
                let near = read_f32_or(values, row, "near", 5.0)?;
                let far = read_f32_or(values, row, "far", 30.0)?;
                let density = read_f32_or(values, row, "density", 0.04)?;
                let height_min = read_f32_or(values, row, "height_min", -1.0)?;
                let height_max = read_f32_or(values, row, "height_max", 4.0)?;
                if mode == "linear" && (!near.is_finite() || !far.is_finite() || near >= far || near < 0.0) {
                    return Err(format!(
                        "source.age.lighting-domain: `{}` linear fog requires 0 <= near < far",
                        row.name
                    ));
                }
                check_range(row, "density", density, 0.0, 2.0)?;
                if mode == "height"
                    && (!height_min.is_finite()
                        || !height_max.is_finite()
                        || height_min >= height_max)
                {
                    return Err(format!(
                        "source.age.lighting-domain: `{}` height fog requires height_min < height_max",
                        row.name
                    ));
                }
                fog = Some(ObservedFog3d {
                    name: row.name.clone(),
                    span: row.span,
                    mode: mode.clone(),
                    color,
                    near,
                    far,
                    density,
                    height_min,
                    height_max,
                });
            }
            AgeSceneElement::Camera3d => {
                if camera.is_some() {
                    return Err("source.age.lighting-budget: duplicate camera3d".into());
                }
                let eye = read_vec3_or(values, row, "eye", [0.0, 4.0, 10.0])?;
                let target = read_vec3_or(values, row, "target", [0.0, 0.0, 0.0])?;
                let diff = [target[0] - eye[0], target[1] - eye[1], target[2] - eye[2]];
                if len_sq(diff) <= 0.00000001 {
                    return Err(format!(
                        "source.age.lighting-domain: `{}` camera3d eye must differ from target",
                        row.name
                    ));
                }
                let fov = read_f32_or(values, row, "fov", 45.0)?;
                check_range(row, "fov", fov, 10.0, 120.0)?;
                camera = Some(ObservedCamera3d {
                    name: row.name.clone(),
                    span: row.span,
                    eye,
                    target,
                    fov,
                });
            }
            AgeSceneElement::CameraController3d { mode, target_node } => {
                let target = read_vec3_or(values, row, "target", [0.0; 3])?;
                let mut scalar = |key, default| read_f32_or(values, row, key, default);
                let distance = scalar("distance", 6.0)?;
                let min_distance = scalar("min_distance", 0.25)?;
                let max_distance = scalar("max_distance", 100.0)?;
                let yaw = scalar("yaw", 0.0)?;
                let pitch = scalar("pitch", 0.0)?;
                let min_pitch = scalar("min_pitch", -1.48)?;
                let max_pitch = scalar("max_pitch", 1.48)?;
                let damping = scalar("damping", 12.0)?;
                let move_speed = scalar("move_speed", 5.0)?;
                let look_sensitivity = scalar("look_sensitivity", 0.003)?;
                let auto_rotate = has(row, "auto_rotate") && values.boolean(row, "auto_rotate")?;
                let pointer_lock = !has(row, "pointer_lock") || values.boolean(row, "pointer_lock")?;
                let follow_heading = has(row, "follow_heading") && values.boolean(row, "follow_heading")?;
                controller = Some(ObservedCameraController3d {
                    name: row.name.clone(),
                    span: row.span,
                    mode: mode.clone(),
                    target_node: target_node.clone(),
                    target,
                    distance,
                    min_distance,
                    max_distance,
                    yaw,
                    pitch,
                    min_pitch,
                    max_pitch,
                    damping,
                    move_speed,
                    look_sensitivity,
                    auto_rotate,
                    pointer_lock,
                    follow_heading,
                });
            }
            AgeSceneElement::PostFx3d { tonemapping } => {
                if postfx.is_some() {
                    return Err("source.age.postfx-budget: duplicate postfx3d".into());
                }
                let exposure = read_f32_or(values, row, "exposure", 1.0)?;
                let bloom_enabled = if has(row, "bloom_enabled") {
                    values.boolean(row, "bloom_enabled")?
                } else {
                    false
                };
                let bloom_threshold = read_f32_or(values, row, "bloom_threshold", 1.0)?;
                let bloom_strength = read_f32_or(values, row, "bloom_strength", 0.5)?;
                let bloom_radius = read_f32_or(values, row, "bloom_radius", 0.5)?;
                for (k, v, min, max) in [
                    ("exposure", exposure, 0.05, 8.0),
                    ("bloom_threshold", bloom_threshold, 0.0, 10.0),
                    ("bloom_strength", bloom_strength, 0.0, 4.0),
                    ("bloom_radius", bloom_radius, 0.0, 2.0),
                ] {
                    if !v.is_finite() || v < min || v > max {
                        return Err(format!(
                            "source.age.postfx-domain: `{}`.{k} ({v}) outside [{min}, {max}]",
                            row.name
                        ));
                    }
                }
                postfx = Some(ObservedPostFx3d {
                    name: row.name.clone(),
                    span: row.span,
                    tonemapping: tonemapping.clone(),
                    exposure,
                    bloom_enabled,
                    bloom_threshold,
                    bloom_strength,
                    bloom_radius,
                });
            }
            _ => {}
        }
    }

    Ok(Some(ObservedLightingEnvScene {
        module: component.module.clone(),
        procedural,
        camera,
        controller,
        hemisphere,
        directionals,
        points,
        spots,
        sky,
        env,
        fog,
        postfx,
    }))
}
