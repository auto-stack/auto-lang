//! Shared AGE schema for W3-3 advanced simulation and rendering rows:
//! `navMesh3d`, `navAgent3d`, `ikChain3d`, `keyframeRig3d`, `transmissionMaterial3d`, `postfxAdvanced3d`.

use std::collections::BTreeMap;

use crate::atom_text::Diagnostic;
use crate::source::age_component::{ComponentNode, ComponentSceneInstance};
use crate::source::age_h0::text_diag;
use crate::source::age_resources::{
    is_advanced_sim_row, is_procedural_primitive_kind, CAP_AGE3D_ADVANCED_SIM_RENDER,
    MAX_IK_JOINTS, MAX_NAVMESH_GRID_CELLS, MAX_TRANSMISSION_SURFACES,
};
use crate::source::ast::{Expr, ExprKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavMeshPreset {
    Arena,
    Maze,
    Courtyard,
    Custom,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NavMesh3d {
    pub width: f32,
    pub depth: f32,
    pub cell_size: f32,
    pub agent_radius: f32,
    pub preset: NavMeshPreset,
    pub obstacles: Vec<[f32; 6]>,
    pub seed: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NavAgent3d {
    pub navmesh: String,
    pub start: [f32; 3],
    pub goal: [f32; 3],
    pub speed: f32,
    pub radius: f32,
    pub color: [f32; 3],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IkSolverKind {
    TwoBone,
    Ccd,
}

#[derive(Debug, Clone, PartialEq)]
pub struct IkChain3d {
    pub solver: IkSolverKind,
    pub root: [f32; 3],
    pub target: [f32; 3],
    pub pole: [f32; 3],
    pub lengths: Vec<f32>,
    pub max_iterations: u32,
    pub tolerance: f32,
    pub follow_agent: Option<String>,
    pub orbit_speed: f32,
    pub color: [f32; 3],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyframePreset {
    Clockwork,
    Diorama,
    Crystal,
}

#[derive(Debug, Clone, PartialEq)]
pub struct KeyframeRig3d {
    pub preset: KeyframePreset,
    pub position: [f32; 3],
    pub scale: f32,
    pub duration: f32,
    pub speed: f32,
    pub morph_weight: f32,
    pub playing: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransmissionMaterial3d {
    pub kind: String,
    pub position: [f32; 3],
    pub scale: [f32; 3],
    pub rotation: [f32; 3],
    pub ior: f32,
    pub transmission: f32,
    pub thickness: f32,
    pub roughness: f32,
    pub dispersion: f32,
    pub attenuation_color: [f32; 3],
    pub color: [f32; 3],
    pub double_sided: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PostFxAdvanced3d {
    pub ssao_enabled: bool,
    pub ssao_radius: f32,
    pub ssao_intensity: f32,
    pub dof_enabled: bool,
    pub dof_focus_distance: f32,
    pub dof_focus_range: f32,
    pub dof_bokeh_radius: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AdvancedSimRow {
    NavMesh(NavMesh3d),
    NavAgent(NavAgent3d),
    IkChain(IkChain3d),
    KeyframeRig(KeyframeRig3d),
    TransmissionMaterial(TransmissionMaterial3d),
    PostFxAdvanced(PostFxAdvanced3d),
}

pub fn check_profile(
    component: &ComponentNode,
    capabilities: &[String],
) -> Result<BTreeMap<usize, AdvancedSimRow>, Diagnostic> {
    let mut rows = BTreeMap::new();
    let has_cap = capabilities
        .iter()
        .any(|c| c == CAP_AGE3D_ADVANCED_SIM_RENDER);
    let mut transmission_count = 0usize;
    for (index, row) in component.view.scene_components.iter().enumerate() {
        if !is_advanced_sim_row(&row.kind) {
            continue;
        }
        if !has_cap {
            return Err(text_diag(
                "source.age.capability-missing",
                format!(
                    "`{}` ({}) requires `{CAP_AGE3D_ADVANCED_SIM_RENDER}` in manifest `capabilities`",
                    row.name, row.kind
                ),
                row.span,
            ));
        }
        let reader = AttrReader::new(row);
        let parsed = match row.kind.as_str() {
            "navMesh3d" => AdvancedSimRow::NavMesh(reader.navmesh()?),
            "navAgent3d" => AdvancedSimRow::NavAgent(reader.nav_agent()?),
            "ikChain3d" => AdvancedSimRow::IkChain(reader.ik_chain()?),
            "keyframeRig3d" => AdvancedSimRow::KeyframeRig(reader.keyframe_rig()?),
            "transmissionMaterial3d" => {
                transmission_count += 1;
                if transmission_count > MAX_TRANSMISSION_SURFACES {
                    return Err(reader.error(
                        "kind",
                        &format!("at most {MAX_TRANSMISSION_SURFACES} transmission surfaces per component"),
                    ));
                }
                AdvancedSimRow::TransmissionMaterial(reader.transmission()?)
            }
            "postfxAdvanced3d" => AdvancedSimRow::PostFxAdvanced(reader.postfx_advanced()?),
            _ => continue,
        };
        rows.insert(index, parsed);
    }
    Ok(rows)
}

struct AttrReader<'a> {
    row: &'a ComponentSceneInstance,
    values: BTreeMap<&'a str, &'a Expr>,
}

impl<'a> AttrReader<'a> {
    fn new(row: &'a ComponentSceneInstance) -> Self {
        let mut values = BTreeMap::new();
        for attr in &row.attrs {
            values.insert(attr.key.as_str(), &attr.value);
        }
        Self { row, values }
    }

    fn navmesh(&self) -> Result<NavMesh3d, Diagnostic> {
        let width = self.number("width", 20.0, 2.0, 256.0)?;
        let depth = self.number("depth", 20.0, 2.0, 256.0)?;
        let cell_size = self.number("cell_size", 0.5, 0.1, 8.0)?;
        let cols = (width / cell_size).ceil() as usize;
        let rows_n = (depth / cell_size).ceil() as usize;
        if cols.saturating_mul(rows_n) > MAX_NAVMESH_GRID_CELLS || cols == 0 || rows_n == 0 {
            return Err(self.error(
                "cell_size",
                &format!("grid cells <= {MAX_NAVMESH_GRID_CELLS}"),
            ));
        }
        let preset = self.read(
            "preset",
            |value| match text(value).as_deref() {
                Some("arena") => Some(NavMeshPreset::Arena),
                Some("maze") => Some(NavMeshPreset::Maze),
                Some("courtyard") => Some(NavMeshPreset::Courtyard),
                Some("custom") => Some(NavMeshPreset::Custom),
                _ => None,
            },
            NavMeshPreset::Arena,
            "`arena`, `maze`, `courtyard`, or `custom`",
        )?;
        let obstacles = self.read(
            "obstacles",
            obstacle_list,
            Vec::new(),
            "a list of [cx, cy, cz, hx, hy, hz] obstacles",
        )?;
        Ok(NavMesh3d {
            width,
            depth,
            cell_size,
            agent_radius: self.number("agent_radius", 0.35, 0.05, 4.0)?,
            preset,
            obstacles,
            seed: self.int("seed", 188, i32::MIN, i32::MAX)?,
        })
    }

    fn nav_agent(&self) -> Result<NavAgent3d, Diagnostic> {
        let navmesh = self
            .optional("navmesh", text, "a navMesh3d identifier")?
            .ok_or_else(|| self.error("navmesh", "a navMesh3d identifier"))?;
        Ok(NavAgent3d {
            navmesh,
            start: self.read("start", triple, [-6.0, 0.0, -6.0], "a vec3")?,
            goal: self.read("goal", triple, [6.0, 0.0, 6.0], "a vec3")?,
            speed: self.number("speed", 4.0, 0.0, 64.0)?,
            radius: self.number("radius", 0.35, 0.05, 4.0)?,
            color: self.read("color", color3, [0.22, 0.85, 0.55], "an rgb vec3")?,
        })
    }

    fn ik_chain(&self) -> Result<IkChain3d, Diagnostic> {
        let solver = self.read(
            "solver",
            |value| match text(value).as_deref() {
                Some("two_bone") => Some(IkSolverKind::TwoBone),
                Some("ccd") => Some(IkSolverKind::Ccd),
                _ => None,
            },
            IkSolverKind::TwoBone,
            "`two_bone` or `ccd`",
        )?;
        let lengths = self.read(
            "lengths",
            positive_vec,
            match solver {
                IkSolverKind::TwoBone => vec![1.6, 1.4],
                IkSolverKind::Ccd => vec![1.2, 1.0, 0.9, 0.7],
            },
            &format!("2..={MAX_IK_JOINTS} positive segment lengths"),
        )?;
        if lengths.len() < 2 || lengths.len() > MAX_IK_JOINTS {
            return Err(self.error(
                "lengths",
                &format!("2..={MAX_IK_JOINTS} positive segment lengths"),
            ));
        }
        if solver == IkSolverKind::TwoBone && lengths.len() != 2 {
            return Err(self.error("lengths", "exact 2 segment lengths for `two_bone` solver"));
        }
        Ok(IkChain3d {
            solver,
            root: self.read("root", triple, [0.0, 0.0, 0.0], "a vec3")?,
            target: self.read("target", triple, [1.6, 1.4, 0.8], "a vec3")?,
            pole: self.read("pole", triple, [0.0, 1.0, -1.0], "a vec3")?,
            lengths,
            max_iterations: self.int("max_iterations", 16, 1, 64)? as u32,
            tolerance: self.number("tolerance", 0.005, 0.0001, 1.0)?,
            follow_agent: self.optional("follow_agent", text, "a navAgent3d identifier")?,
            orbit_speed: self.number("orbit_speed", 0.0, -16.0, 16.0)?,
            color: self.read("color", color3, [0.95, 0.62, 0.18], "an rgb vec3")?,
        })
    }

    fn keyframe_rig(&self) -> Result<KeyframeRig3d, Diagnostic> {
        let preset = self.read(
            "preset",
            |value| match text(value).as_deref() {
                Some("clockwork") => Some(KeyframePreset::Clockwork),
                Some("diorama") => Some(KeyframePreset::Diorama),
                Some("crystal") => Some(KeyframePreset::Crystal),
                _ => None,
            },
            KeyframePreset::Diorama,
            "`clockwork`, `diorama`, or `crystal`",
        )?;
        Ok(KeyframeRig3d {
            preset,
            position: self.read("position", triple, [0.0, 0.0, 0.0], "a vec3")?,
            scale: self.number("scale", 1.0, 0.05, 32.0)?,
            duration: self.number("duration", 4.0, 0.1, 120.0)?,
            speed: self.number("speed", 1.0, 0.0, 16.0)?,
            morph_weight: self.number("morph_weight", 0.5, 0.0, 1.0)?,
            playing: self.read("playing", boolean, true, "a boolean")?,
        })
    }

    fn transmission(&self) -> Result<TransmissionMaterial3d, Diagnostic> {
        Ok(TransmissionMaterial3d {
            kind: self.read(
                "kind",
                |value| text(value).filter(|k| is_procedural_primitive_kind(k)),
                "sphere".to_string(),
                "a procedural primitive kind",
            )?,
            position: self.read("position", triple, [0.0, 1.4, 0.0], "a vec3")?,
            scale: self.read("scale", scale3, [1.5, 1.5, 1.5], "a positive scale or vec3")?,
            rotation: self.read("rotation", triple, [0.0, 0.0, 0.0], "a vec3")?,
            ior: self.number("ior", 1.5, 1.0, 2.5)?,
            transmission: self.number("transmission", 0.92, 0.0, 1.0)?,
            thickness: self.number("thickness", 1.2, 0.0, 32.0)?,
            roughness: self.number("roughness", 0.08, 0.0, 1.0)?,
            dispersion: self.number("dispersion", 0.35, 0.0, 4.0)?,
            attenuation_color: self.read("attenuation_color", color3, [0.82, 0.96, 1.0], "an rgb vec3")?,
            color: self.read("color", color3, [0.95, 0.98, 1.0], "an rgb vec3")?,
            double_sided: self.read("double_sided", boolean, false, "a boolean")?,
        })
    }

    fn postfx_advanced(&self) -> Result<PostFxAdvanced3d, Diagnostic> {
        Ok(PostFxAdvanced3d {
            ssao_enabled: self.read("ssao_enabled", boolean, true, "a boolean")?,
            ssao_radius: self.number("ssao_radius", 0.65, 0.05, 8.0)?,
            ssao_intensity: self.number("ssao_intensity", 1.2, 0.0, 4.0)?,
            dof_enabled: self.read("dof_enabled", boolean, false, "a boolean")?,
            dof_focus_distance: self.number("dof_focus_distance", 10.0, 0.2, 200.0)?,
            dof_focus_range: self.number("dof_focus_range", 6.0, 0.2, 100.0)?,
            dof_bokeh_radius: self.number("dof_bokeh_radius", 2.5, 0.0, 8.0)?,
        })
    }

    fn optional<T>(
        &self,
        key: &str,
        parser: impl FnOnce(&Expr) -> Option<T>,
        expected: &str,
    ) -> Result<Option<T>, Diagnostic> {
        self.values
            .get(key)
            .map(|value| parser(value).ok_or_else(|| self.error(key, expected)))
            .transpose()
    }

    fn read<T>(
        &self,
        key: &str,
        parser: impl FnOnce(&Expr) -> Option<T>,
        default: T,
        expected: &str,
    ) -> Result<T, Diagnostic> {
        Ok(self.optional(key, parser, expected)?.unwrap_or(default))
    }

    fn number(&self, key: &str, default: f32, min: f32, max: f32) -> Result<f32, Diagnostic> {
        self.read(
            key,
            |value| number(value).filter(|value| (min..=max).contains(value)),
            default,
            &format!("a finite number in [{min}, {max}]"),
        )
    }

    fn int(&self, key: &str, default: i32, min: i32, max: i32) -> Result<i32, Diagnostic> {
        self.read(
            key,
            |value| match value.kind {
                ExprKind::IntLit(value) if (min..=max).contains(&value) => Some(value),
                _ => None,
            },
            default,
            &format!("an integer in [{min}, {max}]"),
        )
    }

    fn error(&self, key: &str, expected: &str) -> Diagnostic {
        text_diag(
            "source.age.advanced-sim-value",
            format!("{}.{} requires {}", self.row.name, key, expected),
            self.values
                .get(key)
                .map_or(self.row.span, |value| value.span),
        )
    }
}

fn boolean(value: &Expr) -> Option<bool> {
    match value.kind {
        ExprKind::BoolLit(value) => Some(value),
        _ => None,
    }
}

fn text(value: &Expr) -> Option<String> {
    match &value.kind {
        ExprKind::StrLit(value) if !value.is_empty() => Some(value.clone()),
        _ => None,
    }
}

fn number(value: &Expr) -> Option<f32> {
    match value.kind {
        ExprKind::IntLit(value) => Some(value as f32),
        _ => super::f32_literal(value).filter(|value| value.is_finite()),
    }
}

fn positive(value: &Expr) -> Option<f32> {
    number(value).filter(|value| *value > 0.0)
}

fn sequence(value: &Expr) -> Option<&[Expr]> {
    match &value.kind {
        ExprKind::ArrayLit(values) | ExprKind::TupleLit(values) => Some(values),
        _ => None,
    }
}

fn triple(value: &Expr) -> Option<[f32; 3]> {
    let [x, y, z] = sequence(value)? else {
        return None;
    };
    Some([number(x)?, number(y)?, number(z)?])
}

fn scale3(value: &Expr) -> Option<[f32; 3]> {
    if let Some(s) = positive(value) {
        return Some([s, s, s]);
    }
    let [x, y, z] = triple(value)?;
    (x > 0.0 && y > 0.0 && z > 0.0).then_some([x, y, z])
}

fn color3(value: &Expr) -> Option<[f32; 3]> {
    let [r, g, b] = triple(value)?;
    ([r, g, b].into_iter().all(|c| (0.0..=1.0).contains(&c))).then_some([r, g, b])
}

fn positive_vec(value: &Expr) -> Option<Vec<f32>> {
    let items = sequence(value)?;
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        out.push(positive(item)?);
    }
    Some(out)
}

fn obstacle_list(value: &Expr) -> Option<Vec<[f32; 6]>> {
    let items = sequence(value)?;
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let [cx, cy, cz, hx, hy, hz] = sequence(item)? else {
            return None;
        };
        let hx = positive(hx)?;
        let hy = positive(hy)?;
        let hz = positive(hz)?;
        out.push([number(cx)?, number(cy)?, number(cz)?, hx, hy, hz]);
    }
    Some(out)
}
