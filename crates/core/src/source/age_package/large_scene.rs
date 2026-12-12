//! Shared AGE schema for W3-1 large-scene optimization rows:
//! `batchedMesh3d`, `terrain3d`, `voxelChunk3d`, and `clusteredLights3d`.

use std::collections::{BTreeMap, BTreeSet};

use crate::atom_text::Diagnostic;
use crate::source::age_component::{ComponentNode, ComponentSceneInstance};
use crate::source::age_h0::text_diag;
use crate::source::age_resources::{
    is_large_scene_row, is_procedural_primitive_kind, CAP_AGE3D_LARGE_SCENE_PERF,
    MAX_BATCHED_LOD_INSTANCES, MAX_CLUSTERED_POINT_LIGHTS, MAX_TERRAIN_GRID_SIZE,
    MAX_VOXEL_CHUNK_CELLS, MAX_VOXEL_CHUNK_DIM,
};
use crate::source::ast::{Expr, ExprKind};

#[derive(Debug, Clone, PartialEq)]
pub struct BatchedMesh3d {
    pub kind: String,
    pub count: u32,
    pub spread: f32,
    pub scale: f32,
    pub lod_distances: [f32; 2],
    pub frustum_culling: bool,
    pub use_lod: bool,
    pub use_bvh: bool,
    pub pickable: bool,
    pub seed: i32,
    pub color: [f32; 3],
    pub metallic: f32,
    pub roughness: f32,
    pub position: [f32; 3],
}

#[derive(Debug, Clone, PartialEq)]
pub struct Terrain3d {
    pub width: f32,
    pub depth: f32,
    pub segments_x: u32,
    pub segments_z: u32,
    pub height_scale: f32,
    pub noise_freq: f32,
    pub octaves: u32,
    pub seed: i32,
    pub position: [f32; 3],
    pub color_low: [f32; 3],
    pub color_high: [f32; 3],
    pub roughness: f32,
    pub metallic: f32,
    pub pickable: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoxelPreset {
    Hills,
    Arch,
    Flat,
    Empty,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VoxelChunk3d {
    pub dim_x: u32,
    pub dim_y: u32,
    pub dim_z: u32,
    pub voxel_size: f32,
    pub position: [f32; 3],
    pub preset: VoxelPreset,
    pub greedy: bool,
    pub ao_strength: f32,
    pub seed: i32,
    pub pickable: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClusteredLights3d {
    pub count: u32,
    pub radius: f32,
    pub energy: f32,
    pub decay: f32,
    pub spread_x: f32,
    pub spread_y: f32,
    pub spread_z: f32,
    pub height_min: f32,
    pub height_max: f32,
    pub orbit_speed: f32,
    pub seed: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LargeSceneRow {
    BatchedMesh(BatchedMesh3d),
    Terrain(Terrain3d),
    VoxelChunk(VoxelChunk3d),
    ClusteredLights(ClusteredLights3d),
}

pub(super) fn check_profile(
    node: &ComponentNode,
    capabilities: &[String],
) -> Result<BTreeMap<usize, LargeSceneRow>, Diagnostic> {
    let mut found = BTreeMap::new();
    let mut used_names = BTreeSet::new();
    for (index, row) in node.view.scene_components.iter().enumerate() {
        if !is_large_scene_row(&row.kind) {
            continue;
        }
        if !capabilities
            .iter()
            .any(|cap| cap == CAP_AGE3D_LARGE_SCENE_PERF)
        {
            return Err(text_diag(
                "source.age.large-scene-capability",
                "batchedMesh3d, terrain3d, voxelChunk3d, and clusteredLights3d require age3d.large-scene-perf.v1",
                row.span,
            ));
        }
        if !used_names.insert(row.name.as_str()) {
            return Err(text_diag(
                "source.age.large-scene-row",
                format!("duplicate large-scene row name `{}`", row.name),
                row.span,
            ));
        }
        let reader = RowReader::new(row)?;
        let parsed = match row.kind.as_str() {
            "batchedMesh3d" => LargeSceneRow::BatchedMesh(reader.batched_mesh()?),
            "terrain3d" => LargeSceneRow::Terrain(reader.terrain()?),
            "voxelChunk3d" => LargeSceneRow::VoxelChunk(reader.voxel_chunk()?),
            "clusteredLights3d" => LargeSceneRow::ClusteredLights(reader.clustered_lights()?),
            _ => unreachable!(),
        };
        found.insert(index, parsed);
    }
    Ok(found)
}

struct RowReader<'a> {
    row: &'a ComponentSceneInstance,
    values: BTreeMap<&'a str, &'a Expr>,
}

impl<'a> RowReader<'a> {
    fn new(row: &'a ComponentSceneInstance) -> Result<Self, Diagnostic> {
        let mut values = BTreeMap::new();
        for attr in &row.attrs {
            if values.insert(attr.key.as_str(), &attr.value).is_some() {
                return Err(text_diag(
                    "source.age.large-scene-attr",
                    format!("duplicate `{}` attribute on `{}`", attr.key, row.name),
                    attr.span,
                ));
            }
        }
        Ok(Self { row, values })
    }

    fn batched_mesh(&self) -> Result<BatchedMesh3d, Diagnostic> {
        let kind = self.read(
            "kind",
            |value| text(value).filter(|k| is_procedural_primitive_kind(k)),
            "box".to_owned(),
            "one of box, sphere, cylinder, cone, capsule, plane, torus",
        )?;
        let count = self.int("count", 1000, 1, MAX_BATCHED_LOD_INSTANCES as i32)? as u32;
        let spread = self.read("spread", positive, 36.0, "a finite positive spread")?;
        let scale = self.read("scale", positive, 0.75, "a finite positive scale")?;
        let lod_distances = self.read(
            "lod_distances",
            pair,
            [18.0, 42.0],
            "two positive increasing LOD distances [near, far]",
        )?;
        if !(lod_distances[0] > 0.0 && lod_distances[0] < lod_distances[1]) {
            return Err(self.error(
                "lod_distances",
                "strictly increasing positive LOD distances [d0, d1]",
            ));
        }
        Ok(BatchedMesh3d {
            kind,
            count,
            spread,
            scale,
            lod_distances,
            frustum_culling: self.read("frustum_culling", boolean, true, "a boolean")?,
            use_lod: self.read("use_lod", boolean, true, "a boolean")?,
            use_bvh: self.read("use_bvh", boolean, true, "a boolean")?,
            pickable: self.read("pickable", boolean, false, "a boolean")?,
            seed: self.int("seed", 187, i32::MIN, i32::MAX)?,
            color: self.read("color", triple_unit, [0.75, 0.82, 0.92], "an RGB triple in [0, 1]")?,
            metallic: self.number("metallic", 0.35, 0.0, 1.0)?,
            roughness: self.number("roughness", 0.45, 0.04, 1.0)?,
            position: self.read("position", triple, [0.0; 3], "a finite numeric triple")?,
        })
    }

    fn terrain(&self) -> Result<Terrain3d, Diagnostic> {
        let width = self.read("width", positive, 64.0, "a finite positive width")?;
        let depth = self.read("depth", positive, 64.0, "a finite positive depth")?;
        let segments_x = self.int("segments_x", 64, 2, MAX_TERRAIN_GRID_SIZE as i32)? as u32;
        let segments_z = self.int("segments_z", 64, 2, MAX_TERRAIN_GRID_SIZE as i32)? as u32;
        let height_scale = self.number("height_scale", 8.0, 0.0, 500.0)?;
        let noise_freq = self.read("noise_freq", positive, 0.06, "a finite positive noise_freq")?;
        let octaves = self.int("octaves", 4, 1, 8)? as u32;
        Ok(Terrain3d {
            width,
            depth,
            segments_x,
            segments_z,
            height_scale,
            noise_freq,
            octaves,
            seed: self.int("seed", 187, i32::MIN, i32::MAX)?,
            position: self.read("position", triple, [0.0; 3], "a finite numeric triple")?,
            color_low: self.read(
                "color_low",
                triple_unit,
                [0.18, 0.42, 0.24],
                "an RGB triple in [0, 1]",
            )?,
            color_high: self.read(
                "color_high",
                triple_unit,
                [0.72, 0.70, 0.65],
                "an RGB triple in [0, 1]",
            )?,
            roughness: self.number("roughness", 0.85, 0.04, 1.0)?,
            metallic: self.number("metallic", 0.04, 0.0, 1.0)?,
            pickable: self.read("pickable", boolean, true, "a boolean")?,
        })
    }

    fn voxel_chunk(&self) -> Result<VoxelChunk3d, Diagnostic> {
        let dim_x = self.int("dim_x", 16, 1, MAX_VOXEL_CHUNK_DIM as i32)? as u32;
        let dim_y = self.int("dim_y", 16, 1, MAX_VOXEL_CHUNK_DIM as i32)? as u32;
        let dim_z = self.int("dim_z", 16, 1, MAX_VOXEL_CHUNK_DIM as i32)? as u32;
        let total = (dim_x as usize)
            .saturating_mul(dim_y as usize)
            .saturating_mul(dim_z as usize);
        if total > MAX_VOXEL_CHUNK_CELLS {
            return Err(self.error(
                "dim_x",
                &format!("voxel chunk cell count <= {MAX_VOXEL_CHUNK_CELLS}"),
            ));
        }
        let preset = self.read(
            "preset",
            |value| match text(value).as_deref() {
                Some("hills") => Some(VoxelPreset::Hills),
                Some("arch") => Some(VoxelPreset::Arch),
                Some("flat") => Some(VoxelPreset::Flat),
                Some("empty") => Some(VoxelPreset::Empty),
                _ => None,
            },
            VoxelPreset::Hills,
            "one of hills, arch, flat, empty",
        )?;
        Ok(VoxelChunk3d {
            dim_x,
            dim_y,
            dim_z,
            voxel_size: self.read("voxel_size", positive, 1.0, "a finite positive voxel_size")?,
            position: self.read("position", triple, [0.0; 3], "a finite numeric triple")?,
            preset,
            greedy: self.read("greedy", boolean, true, "a boolean")?,
            ao_strength: self.number("ao_strength", 0.35, 0.0, 1.0)?,
            seed: self.int("seed", 187, i32::MIN, i32::MAX)?,
            pickable: self.read("pickable", boolean, true, "a boolean")?,
        })
    }

    fn clustered_lights(&self) -> Result<ClusteredLights3d, Diagnostic> {
        let count = self.int("count", 64, 1, MAX_CLUSTERED_POINT_LIGHTS as i32)? as u32;
        let height_min = self.number("height_min", 1.2, -500.0, 500.0)?;
        let height_max = self.number("height_max", 8.0, -500.0, 500.0)?;
        if height_max < height_min {
            return Err(self.error("height_max", "height_max >= height_min"));
        }
        Ok(ClusteredLights3d {
            count,
            radius: self.read("radius", positive, 8.0, "a finite positive light radius")?,
            energy: self.number("energy", 5.0, 0.0, 100.0)?,
            decay: self.number("decay", 2.0, 0.0, 4.0)?,
            spread_x: self.read("spread_x", positive, 32.0, "a finite positive spread_x")?,
            spread_y: self.read("spread_y", positive, 1.0, "a finite positive spread_y")?,
            spread_z: self.read("spread_z", positive, 32.0, "a finite positive spread_z")?,
            height_min,
            height_max,
            orbit_speed: self.number("orbit_speed", 0.5, -20.0, 20.0)?,
            seed: self.int("seed", 187, i32::MIN, i32::MAX)?,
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
            "source.age.large-scene-value",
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

fn pair(value: &Expr) -> Option<[f32; 2]> {
    let [a, b] = sequence(value)? else {
        return None;
    };
    Some([number(a)?, number(b)?])
}

fn triple(value: &Expr) -> Option<[f32; 3]> {
    let [x, y, z] = sequence(value)? else {
        return None;
    };
    Some([number(x)?, number(y)?, number(z)?])
}

fn triple_unit(value: &Expr) -> Option<[f32; 3]> {
    let values = triple(value)?;
    values
        .into_iter()
        .all(|v| (0.0..=1.0).contains(&v))
        .then_some(values)
}
