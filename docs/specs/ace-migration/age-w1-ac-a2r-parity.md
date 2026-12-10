# ACE Wave 1 3D 能力的 AC / A2R 三端对齐与批函数 ABI（age-w1-ac-a2r-parity）

> **状态**：normative（`PLAN-170` 沉淀，承接 `PLAN-163` / `PLAN-164` / `PLAN-165`）
> **涉及包**：`ace-core`、`ace-native`、`ace-a2x-rust`、`ace-av`

## 1. 目标与边界

Wave 1（`W1-1` `age3d.procedural-instancing.v1`、`W1-2` `age3d.lighting-env.v1`、`W1-3` `age3d.materials-postfx.v1`）在编译器核心与 AV/AC/A2R 三个消费端之间共享同一份 Schema 校验、事件程序派生与投影计算，保证同一 `.at` 源码在 AV、AC 原生机器码（`.acmod.dll`）、A2R 生成 Rust 动态库（`.a2rmod.dll`）下产生等价场景帧。

## 2. 事件程序标量与批函数导出（`ace-core`）

1. **`EventSceneValue` 标量/向量展开**（`crates/core/src/source/age_package/pbr.rs`）：
   - `event_scene_value_functions` 在 `Pbr*` / `Clip*` 之外，覆盖全部 `ProceduralFloat` / `ProceduralInt` / `ProceduralBool` / `ProceduralVec3` / `ProceduralColor`（字面元组）、`LightingFloat` / `LightingVec3` 与 `PostFxFloat` / `PostFxBool`。
   - `derive_component_event_items_for_package`（`allow_stateless = true`）支持无 `model` / `on` 状态的静态 `view-3d` W1 组件正常导出事件初始化与求值函数。
   - 当 `instancedMesh.color` 指向函数引用（`ExprKind::Var` 或 `ExprKind::Field`）而非三元组字面量时，跳过标量拆分，交由批求值器处理。
2. **`EventBatchValue` 每实例批求值器**：
   - `EventBatchValue { row, attr, width, def_id }` 记录 `instancedMesh` 的 `transform`（`math3d.Mat4`，`width = 16`）与函数引用形式的 `color`（`math3d.Vec3`，`width = 3`）。
   - `event_batch_value_functions` 为每条批属性合成签名为 `(__i: int, __t: float) -> math3d.Mat4 | math3d.Vec3` 的自由求值函数，`import_symbol_map` 将 `std::age_math3d` 类型映射到对应绑定符号。

## 3. AC（`ace-native`）与 A2R（`ace-a2x-rust`）批 ABI

1. **AC `acmod.batch.<ordinal>.v1`**：
   - `emit_scene_batch_record_coff` 校验 MIR 函数签名（有状态包装帧 `[I64, I32, I32, I64] -> [I32]`）及返回 `RecordLayout` 为 `width`（`3` 或 `16`）个连续 `F32` 字段。
   - 导出符号名 `acmod.batch.{ordinal}.v1`，C-ABI 原型 `extern "C" fn(state: i64, i: i32, t_bits: i32, out: i64, cap: i32) -> i32`，写入 `width * 4` 字节后返回写入字节数（容量不足或空指针返回 `-30`）。
   - `acmod::build_root_from_program` 在存在 `scene_values` 或 `batch_values` 且存在包级全局变量初始化函数时，将 `globals.init_fns` 接入 `module.init` 链首，保证 `std::age_math3d` 等模块常量完成初始化。
   - `.acmod.json` 收据向后兼容序列化/解析 `batch_reads[]`（`{row, attr, width, symbol}`），并在 `parse_batch_reads` 强制校验 `width ∈ {3, 16}`、唯一性及符号序号匹配。
2. **A2R `a2r.batch.<ordinal>.v1`**：
   - `assemble_event_program_module` 新增 `ModuleBatchRead` 与 `EventModuleSource::batch_reads`，导出 `#[export_name = "a2r.batch.{ordinal}.v1"] pub extern "C" fn a2r_batch_{ordinal}(i: i32, t_bits: u32, out: *mut f32, cap: i32) -> i32`，按列主序打包 `[f_m00..f_m33]` 或 `[f_x, f_y, f_z]` 并返回元素个数 `width`（参数非法或报错返回 `-30` / `-1`）。

## 4. 共享投影入口（`ace-av`）

- `ace_av::age_package::project_procedural_instancing` 与 `project_lighting_env` 通过宿主注入的标量读取回调 `R` 与批读取回调 `B(row, attr, count, t, width)` 统一构造 `ObservedProceduralScene` 与 `ObservedLightingEnvScene`；`observe_*` 与 AC/A2R 驱动共用同一套域名/预算校验与默认值填充逻辑。
