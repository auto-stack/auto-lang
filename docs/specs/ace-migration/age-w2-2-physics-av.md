# AGE W2-2 三维物理 AV 接口

`IF-AGE-GFX-AV/W2-2` 由 `age3d.physics-rapier3d.v1` 启用。在 `view-3d` 根声明物理节点。AGE 共同包前门解析并校验字面量、引用、唯一性和参数区间。AV 使用 `project_physics3d(description, component_index)` 读取受检的 `ObservedPhysicsScene`。刚体和碰撞体按作者顺序投影，宿主按零基索引展开批实例。

| 节点 | 字面量与引用 |
|---|---|
| `physicsWorld3d` | 每视口一个。重力 `gravity`，固定步长 `fixed_dt`，每次推进上限 `max_substeps`，回放标识 `seed`。默认分别为 `(0.0, -9.81, 0.0)`、`1/60`、4、0。固定步长有效范围 `[1/240, 1/30]` 秒，子步上限允许 1 至 32。 |
| `rigidBody3d` | `target_node` 引用唯一的 `primitive3d`、`model3d` 或 `instancedMesh`。`body_type` 为 `fixed`、`dynamic` 或 `kinematic`。可设 `linear_velocity`、`linear_damping`、`angular_damping`、`ccd_enabled`。 |
| `collider3d` | `body` 引用刚体。盒、球、胶囊、圆柱分别用 `half_extents`、`radius`、`half_height` 指定尺寸。`convex_hull` 取 `vertices`，`trimesh` 另取 `triangles`。可设 `offset`、XYZ 欧拉角 `rotation`（弧度）、`mass`、`density`、`friction`、`restitution`、`is_sensor`。 |
| `characterController3d` | `body` 引用单个运动学刚体。`radius` 和 `half_height` 定义探测胶囊，角色通常同时声明相同尺寸的胶囊碰撞体以接收触发消息。默认 `max_slope_deg: 45`、`step_height: 0.35`、`snap_to_ground: 0.20`、`jump_speed: 4.5`。 |
| `vehicleController3d` | `body` 引用动态底盘。`wheel_nodes` 按前左、前右、后左、后右指定四个独立视觉行。轮子初始位置给出静止时的轮心。底盘局部 +Y 向上、+Z 向前。可设 `wheel_radius`、`rest_length`、`suspension_stiffness`、`suspension_damping`、`suspension_travel`、`max_steer_deg`、`max_engine_force`、`max_brake_force`。 |

## 消息与命令

本地 `CollisionStart`、`CollisionEnd`、`TriggerEnter`、`TriggerExit` 消息的有效载荷均为 `(str, int, str, int)`。参数依次给出第一方刚体名和实例序号、第二方刚体名和实例序号。普通刚体序号为 `-1`。触发器优先放在第一方，其他成对状态以刚体标识排序。可在 `on` 中处理消息并更新视图。AV 会话与物理帧同时提交或回滚。

模型的 GLB 资源由视口资产宿主根据受检声明绑定。驻留 AV 程序求值处理器和场景字段，模型文件在资产宿主装载。带 `model:` 的 `model3d` 可用 Float 表达式为 `position`、`scale`、`yaw` 和 `pitch` 提供作者变换。`position` 使用三分量元组，`scale` 接受标量或三分量元组。静态和带处理器的场景沿用同一个资源投影入口。

宿主通过 `PhysicsCommand` 传入 `ApplyImpulse`、`SetLinearVelocity`、`TeleportBody`、`CharacterMove`、`VehicleDrive`。刚体命令使用 `PhysicsBodyRef { name, instance }`，角色和载具命令使用控制器声明名。`CharacterMove` 接受世界 XZ 平面上的速度和单次跳跃标志。油门和转向范围为 `[-1, 1]`，刹车范围为 `[0, 1]`。位置和速度以 `[x, y, z]` 传输，定位旋转以 `[x, y, z, w]` 传输。

离屏播放器 `age-scene-player --physics` 采用相同的受检源和宿主。依序传入 `--physics-command JSON` 和 `--step SECONDS` 可重放输入。JSON 命令的判别字段为 `command`，例如 `{"command":"ApplyImpulse","body":{"name":"crate"},"impulse":[0,2,0]}`。`--physics-json PATH` 输出带种子、固定 Tick、物体姿态、角色接地、各轮悬架和事件的检查数据。`--send Restart` 复位物理世界和 AV 状态。
