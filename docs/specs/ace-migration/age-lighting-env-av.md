# AGE 多光源、程序化天空、分析 IBL 与雾效 AV 接口（`age3d.lighting-env.v1`）

`age3d.lighting-env.v1`（`CAP_AGE3D_LIGHTING_ENV`）是 `view-3d` 在 W1-1 `age3d.procedural-instancing.v1` 之上的显式能力扩展，为 `hemisphereLight`、`directionalLight`、`pointLight`、`spotLight`、`sky3d`、`envLight`、`fog3d`、`camera3d` 以及 `primitive3d` / `instancedMesh` 的可选 PBR 材质属性（`metallic` / `roughness` / `emissive`）提供共同前门 Schema 投影、静态验证与 `IF-AGE-GFX-AV/W1-2` 响应式 AV 观察接口。既有 [AGE 不透明 PBR 与方向光灯表](opaque-pbr-and-multi-light.md)（`PLAN-101`）与 [AGE 3D 数学标准库与程序化实例化 AV 接口](age-math3d-and-instancing-av.md)（`PLAN-163`）保持完全兼容、零回归。

## 受检 `view-3d` 行与能力闸门

- **扩展要素行**（仅 `view-3d` 内允许，`view-3d` 外报错 `source.age.lighting-exit`）：
  - `hemisphereLight`（`0..=1`）：`sky_color: (r,g,b)`、`ground_color: (r,g,b)`、可选 `energy: float`（默认 `1.0`）。
  - `directionalLight`（`0..=4`，与 `age3d.lighting-env.v1` 兼容使用）：`direction: (x,y,z)`、`color: (r,g,b)`、可选 `energy: float`。
  - `pointLight`（`0..=16`）：`position`、`color`、可选 `energy`、`distance`、`decay`。
  - `spotLight`（`0..=8`）：`position`、`target`、`color`、可选 `energy`、`distance`、`decay`、`angle`、`penumbra`。
  - `sky3d`（`0..=1`）：Preetham 大气参数 `sun_direction` 及可选 `turbidity`、`rayleigh`、`mie_coefficient`、`mie_directional_g`、`exposure`。
  - `envLight`（`0..=1`）：可选字面量 `kind`（`"room"` | `"sky"` | `"studio"`，默认 `"room"`）与可选 `intensity`、`sky_color`、`horizon_color`、`ground_color`。
  - `fog3d`（`0..=1`）：必选字面量 `mode`（`"linear"` | `"exp2"` | `"height"`）、`color`，按模式校验 `near`/`far`、`density` 或 `height_min`/`height_max`。
  - `camera3d`（`0..=1`）：`eye: (x,y,z)`、`target: (x,y,z)`、可选 `fov: float`（默认 `45.0`）。
- **`primitive3d` / `instancedMesh` 可选 PBR 属性**：`metallic: float`（`0.0..=1.0`，默认 `0.0`）、`roughness: float`（`0.04..=1.0`，默认 `0.55`）、`emissive: (r,g,b)`（默认 `(0.0, 0.0, 0.0)`）。上述任一要素或 PBR 属性出现而未启用 `age3d.lighting-env.v1` 时，前门明确拒绝并报 `source.age.lighting-capability`（保留表达式精确 span）；超预算报 `source.age.lighting-budget`；必选字段缺失、类型错误或非法枚举分别报 `source.age.lighting-field` / `source.age.lighting-value`。

## AV 求值与响应契约（`IF-AGE-GFX-AV/W1-2`）

- `ace_av::age_package::observe_lighting_env(compiled, component_index, instance, time_override, limits)` 先观察同组件内可能存在的 `procedural` 场景（含 `metallic`/`roughness`/`emissive` 响应式 `model` / `on <Msg>` 求值），再统一读取全部光源、天空、IBL、雾效与相机表达式并校验定义域（如方向/光线矢量非零、`spot.position != spot.target`、`near < far`、`height_min < height_max`、全部分量有限），返回 `Option<ObservedLightingEnvScene>`，越界一律具名报 `source.age.lighting-domain`。
- 所有分量均支持直接绑定组件 `model` 状态并在 `on <Msg>` 事件触发后刷新观察结果；纯天空或纯光源场景允许无几何批（`procedural: None`）。

## 验证范围

`ace-av --test conformance plan164_` 覆盖完整要素组合与 `on Toggle` 响应式更新、未授权能力/超预算/非法字面量/除零与非有限数负例精确 span 诊断，以及 `plan163_`、`plan101_opaque_pbr`、`plan100_scene_asset` 零回归。AC 与 A2R 三端对齐于 Wave 1 收口门统一验证。
