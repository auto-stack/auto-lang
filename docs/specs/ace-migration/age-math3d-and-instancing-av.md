# AGE 3D 数学标准库与程序化实例化 AV 接口（`age3d.procedural-instancing.v1`）

`std::age_math3d`（`stdlib/ace/age/math3d.at`）与 `age3d.procedural-instancing.v1` 为 `view-3d` 提供纯 Auto `f32` 3D 数学原语与程序化几何/GPU 实例化场景的共同前门投影及 AV 执行接口。

## 纯 Auto 3D 数学标准库（`std::age_math3d`）

- 当 AGE 模块引用隐式标识符 `math3d`（且未在同模块或同包声明/导入局部 `math3d`）、显式 `use std.age_math3d.*`，或包含 `instancedMesh` 场景行时，包绑定器自动嫁接 `std::age_math3d`；允许局部 `math3d` 模块遮蔽。
- 导出类型与运算：
  - **`Vec3 { x, y, z: float }`** 与构造/算子：`vec3`、`vec3_zero`、`vec3_one`、`vec3_add`、`vec3_sub`、`vec3_scale`、`vec3_neg`、`vec3_dot`、`vec3_cross`、`vec3_length_sq`、`vec3_length`、`vec3_normalize_or_zero`、`vec3_lerp`。
  - **`Quat { x, y, z, w: float }`** 与运算：`quat`、`quat_identity`、`quat_from_axis_angle`、`quat_from_euler_xyz`、`quat_mul`、`quat_normalize_or_zero`、`quat_slerp`（短弧对齐）、`quat_rotate_vec3`。
  - **`Mat4 { m00..m33: float }`**（与 `glam::Mat4` / WGSL `mat4x4<f32>` 一致的列主序）：`mat4_identity`、`mat4_from_translation`、`mat4_from_scale`、`mat4_from_trs`、`mat4_mul`、`mat4_transform_point`。
  - **标量与三角辅助**：`clamp`、`lerp`、`deg_to_rad`、`sin`、`cos`、`atan2`、`sqrt`。
- 边界规则：零向量或近零四元数归一化返回零值而不触发除零陷阱；类型注解使用 `use std.age_math3d.Vec3` / `Quat` / `Mat4` 或类型推断。

## `primitive3d` 与 `instancedMesh` Schema 投影

- `age3d.procedural-instancing.v1` 准入两类受检 `view-3d` 行：
  - `primitive3d <name>`：必选字面量 `kind`（`box` / `sphere` / `cylinder` / `cone` / `capsule` / `plane` / `torus`），可选尺寸/分段/`double_sided` 及三分量 Float 元组 `position`、`rotation`、`scale`、`color`。
  - `instancedMesh <name>`：必选 `kind`、`count: int`（`1..=MAX_INSTANCED_BATCH (16384)`）、`transform`（模块函数引用 `fn(int, float) -> Mat4`），可选 `time: float` 与 `color`（三元组或 `fn(int, float) -> Vec3`）。
- 未授权能力报 `source.age.procedural-capability`，未知或非字面量 `kind` 报 `source.age.procedural-kind`（精确指回原文件表达式 span），缺失必选字段/非法属性值分别报 `source.age.procedural-field` / `source.age.procedural-value`。

## 单次批量 AV 求值（`IF-AGE-GFX-AV/W1-1`）

- `ace_av::age_package::observe_procedural_instancing` 解析 `primitive3d` 属性并针对每个 `instancedMesh` 的 `transform` / `color` 函数构造单个 0 参批量 MIR 驱动循环（`ListNew` + `Call(callee, [i, time])` + `ListPush` 封装结果记录，配合 `av.dynamic/1` + `SHARED_COLLECTION_ARGS_CAPABILITY` + `av.aggregates/1` 与 `procedural_instancing_limits` 随 `count` 缩放指令步数/槽内存预算），**整批仅执行一次 AV 管线**（`1,000` 实例可在百毫秒级完成求值）。
- 返回前逐分量校验 `16`/`3` 个 `f32` 字段全部有限；任一 `NaN`/`Inf` 报 `source.age.procedural-nonfinite`，`count` 越界报 `source.age.procedural-budget`。

## 验证范围

`ace-av --test conformance plan163_` 验证 `math3d` 与独立 `f64` 参考实现对齐、`primitive3d` / `instancedMesh` 正反例、精确原跨度诊断、1000 实例批求值耗时，以及 `plan100_scene_asset` / `plan101_opaque_pbr` 零回归。AC 与 A2R 三端对齐于 Wave 1 收口门统一验证。
