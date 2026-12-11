# AGE W2-3 粒子与形变 AV 接口

`IF-AGE-GFX-AV/W2-3` 由 `age3d.particles-skinning.v1` 启用。共同包前门在 `view-3d` 的根层绑定唯一的 `particleEmitter3d` 和带 `deform: true` 的 `model3d`，将受检配置投影到 `ObservedEffectsScene`。

| 声明 | 作者字段 |
|---|---|
| `particleEmitter3d` | `position`、`emit_shape`（点、球体、长方体）、`emit_radius`/`emit_half_extents`、`rate`、`burst_count`、`max_particles`、`lifetime_min`/`lifetime_max`、`velocity_min`/`velocity_max`、`spread_deg`、`gravity`、`damping`、`size_start`/`size_end`、`color_start`/`color_end`、`alpha_start`/`alpha_end`、`blending`、`albedo_map`、`playing`、`seed`。形状字面量为 `point`、`sphere`、`box`，混合为 `alpha` 或 `additive`。 |
| `model3d` | `deform: true` 与受检 `model3d.glb()` 资源。可指定 `clip`、`blend_to`、`blend_weight`、`time_scale`、`playing`、`looping`、`morph_weights`。默认使用绑定姿态，混合权重为 `[0,1]`，显式 Morph 权重最多 8 项。 |

静态粒子配置和形变控制采用字面量。模型作者位姿可通过 Float 表达式提供 `position`、`scale`、`yaw` 和 `pitch`。位置采用三分量元组，缩放采用标量或三分量元组。有处理器和无处理器的场景均通过受检字段挂载 GLB。GLB 读取宿主继续执行原有资产闭包路径、大小、内容校验。原有 `model3d` 的静态和节点动画入口保留各自能力开关。

## 事件与宿主动作

`EffectsCommand` 包含 `EmitBurst { id, count }`、`SetEmitterPlaying { id, playing }` 和 `SetModelPose { id, clip, blend_to, blend_weight, morph_weights, seconds }`。运行期向同名本地 `EmitBurst(str, int)` 或 `SetEmitterPlaying(str, bool)` 回调传递强类型负载。`SetModelPose` 以秒定位并保留模型的播放和循环设置。显式 Morph 权重覆盖当前动作采样值。

`age-scene-player --particles-skinning` 支持 `--effects-command JSON` 和 `--effects-json PATH`。例如 `{"command":"EmitBurst","id":"sparks","count":32}`。输出检查数据包含种子、粒子寿命状态、模型相位、Morph 权重和关节矩阵。`--send Restart` 恢复初始作者状态。
