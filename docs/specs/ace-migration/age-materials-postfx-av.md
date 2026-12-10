# AGE 完备 PBR 贴图、透明混合与 HDR 后处理 AV 接口（`age3d.materials-postfx.v1`）

`age3d.materials-postfx.v1`（`CAP_AGE3D_MATERIALS_POSTFX`）是 `view-3d` 在 W1-1 `age3d.procedural-instancing.v1` 与 W1-2 `age3d.lighting-env.v1` 之上的显式能力扩展，为 `primitive3d` / `instancedMesh` 的贴图与透明混合属性及 `postfx3d` 后处理配置节点提供共同前门 Schema 投影、静态验证与 `IF-AGE-GFX-AV/W1-3` 响应式 AV 观察接口。既有 [`opaque-pbr-and-multi-light.md`](opaque-pbr-and-multi-light.md)（`PLAN-101`）、[`age-math3d-and-instancing-av.md`](age-math3d-and-instancing-av.md)（`PLAN-163`）与 [`age-lighting-env-av.md`](age-lighting-env-av.md)（`PLAN-164`）保持完全兼容、零回归。

## 受检 `view-3d` 行与能力闸门

- **`postfx3d` 要素行**（`0..=1`，仅 `view-3d` 内允许，`view-3d` 外报错 `source.age.postfx-exit`）：
  - `tonemapping: "none" | "linear" | "reinhard" | "aces" | "agx"`（字面量字符串，默认 `"none"`）
  - `exposure: float`（`0.05..=8.0`，默认 `1.0`）
  - `bloom_enabled: bool`（默认 `false`）
  - `bloom_threshold: float`（`0.0..=10.0`，默认 `1.0`）
  - `bloom_strength: float`（`0.0..=4.0`，默认 `0.5`）
  - `bloom_radius: float`（`0.0..=2.0`，默认 `0.5`）
- **`primitive3d` / `instancedMesh` 扩展材质属性**：
  - `opacity: float`（`0.0..=1.0`，默认 `1.0`）
  - `transparent: bool`（默认 `false`）
  - `blending: "opaque" | "normal" | "additive" | "multiply"`（字面量字符串，默认 `"opaque"`）
  - `normal_scale: float`（`0.0..=4.0`，默认 `1.0`）
  - `albedo_map`、`normal_map`、`roughness_map`、`metallic_map`、`emissive_map`（相对路径字符串字面量，禁用绝对路径或 `..` 目录穿越）。
- **静态诊断**：未启用 `age3d.materials-postfx.v1` 而出现任一上述要素或属性报 `source.age.postfx-capability`（保留精确表达式 span）；`postfx3d` 数量 > 1 报 `source.age.postfx-budget`；枚举/字段类型/路径穿越报错 `source.age.postfx-value` / `source.age.postfx-field`。

## AV 求值与响应契约（`IF-AGE-GFX-AV/W1-3`）

- `SceneValues::boolean` 支持 `bool` 状态与表达式求值；对标量/布尔属性同步生成隐藏求值函数，确保 `model` / `on <Msg>` 事件后 `opacity`、`transparent`、`normal_scale` 与 `postfx3d` 参数实时重算。
- `ace_av::age_package::observe_lighting_env` 在 `ObservedPrimitive3d`、`ObservedInstancedMesh` 与 `ObservedLightingEnvScene.postfx`（`ObservedPostFx3d`）中返回全部 W1-3 字段并严格校验定义域（越界或非有限数报 `source.age.postfx-domain`）。

## 验证范围

`ace-av --test conformance plan165_` 覆盖完整 5 贴图 + 透明混合 + `postfx3d` 组合及 `on Toggle` 响应式更新、未授权能力/超预算/非法枚举/路径穿越/越界浮点负例精确 span 诊断，以及 `plan164_`、`plan163_`、`plan101_opaque_pbr`、`plan100_scene_asset` 零回归。AC 与 A2R 三端对齐于 Wave 1 收口门统一验证。
