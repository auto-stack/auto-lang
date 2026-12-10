# AGE W2-1 交互与相机 AV 接口

`IF-AGE-GFX-AV/W2-1` 通过 `observe_lighting_env` 投影已校验的 `age3d.interaction-camera.v1` 视口。投影携带控制器设置、目标、原始场景行和几何的 `pickable` 标记。数值属性走共同表达式校验，AV 拒绝非有限浮点值。拾取与相机积分由渲染宿主执行。

## 作者属性

`cameraController3d` 可指定 `mode`（`orbit`、`follow`、`first_person`、`fly`），以及 `target`、`target_node`、`distance`、`min_distance`、`max_distance`、`yaw`、`pitch`、`min_pitch`、`max_pitch`、`damping`、`move_speed`、`look_sensitivity`、`auto_rotate`、`pointer_lock`。

缺省模式为 `orbit`。距离初值为 6，范围为 [0.25, 100]。俯仰范围为 [-1.48, 1.48] 弧度。阻尼系数为 12，移动速度为 5，鼠标灵敏度为 0.003，自动旋转缺省关闭，指针锁定缺省启用。`target_node` 是视口中唯一的 `primitive3d` 或 `model3d` 行名，`target` 为相对于该行位置的偏移。

## 拾取消息

组件可声明 `RaycastMove`、`RaycastDown` 或 `RaycastUp`。三个消息均接收如下参数。

| 位置 | 类型 | 值 |
|---|---|---|
| 1 | `bool` | 是否命中 |
| 2 | `str` | 场景行名，未命中时为空 |
| 3 | `int` | 零基实例索引，无实例时为 -1 |
| 4 | `Vec3` | 世界命中点 |
| 5 | `Vec3` | 世界命中法线 |
| 6 | `float` | 射线原点到命中点的距离 |

`Vec3` 来自 `std.age_math3d`。未命中时点、法线和距离为零。处理器可用空括号显式丢弃载荷。

带处理器的交互视口在挂载时链接一个常驻 AV 事件程序。程序先运行各模块的初始化，再建立场景模型。连续的拾取与消息派发更新同一个模型，渲染读取该模型生成候选帧。事件执行或候选帧提交失败时回滚模型，上一帧继续有效。原样提交模块保留常驻模型，成功替换源码后以新源码的模型初值开始。

## 3D 数学

- `smoothstep(edge0, edge1, x)` 沿三次平滑曲线在 0 与 1 之间变化。边界相等时返回阶跃。
- `damp(current, target, lambda, dt)` 指数趋近目标。时间步或阻尼系数小于等于零时保持输入值。
- `hash_u32(seed, x, y, z)` 将四个 `i64` 参数规约为无符号 32 位输入，结果由 `i64` 承载。`rand01(seed, index)` 将哈希映射到 `[0, 1)`。
- `value_noise2`、`value_noise3` 以整数格点哈希和平滑插值采样。`fbm2` 将 1 到 8 个倍频层按 1、1/2、1/4 等权重归一化。
- `ray3(origin, dir)` 构造 `Ray3`。`ray3_at(ray, t)` 求 `origin + dir * t`，保留调用方提供的方向长度。
