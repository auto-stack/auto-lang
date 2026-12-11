# ACE Wave 2 场景事件原生 ABI

> PLAN-178 · SD-W2-PAR-02

## 导出范围

组合启用 `age3d.physics-rapier3d.v1` 和 `age3d.particles-skinning.v1` 时，AC 为有载荷的 Wave 2 场景消息生成 `acmod.w2.call.<ordinal>.v1` 与 `acmod.w2.candidate.<ordinal>.v1`。A2R 在 Wave 2 模块入口生成 `a2r.w2.call.<ordinal>.v1`。无载荷消息沿用既有入口。原有收据的版本号、标量回读和批求值 ABI 继续兼容。

| 消息族 | 载荷 | 机器字数 |
| --- | --- | --- |
| RaycastMove、RaycastDown、RaycastUp | bool、str、int、命中点三个 f32、法线三个 f32、距离 f32 | 11 |
| CollisionStart、CollisionEnd、TriggerEnter、TriggerExit | 第一个物体的 str 和 int、第二个物体的 str 和 int | 6 |
| EmitBurst | 发射器 str、数量 int | 3 |
| SetEmitterPlaying | 发射器 str、播放 bool | 3 |

受检源码中的 Raycast 向量仍为 `Vec3`。共同事件派生将分量展开后，执行端调用同一消息定义。没有实例号时使用 `-1`。

## 调用帧

参数缓冲区是连续的 64 位机器字。布尔值、带符号的 i32 和 f32 位模式各占一个字。每个借用的 UTF-8 字符串携带一个地址字和一个字节长度字，缓冲区与文本必须存活到同步调用结束。

- AC 入口接收 `(state: i64, words: i64, count: i32) -> i32`。候选入口追加检查上下文与检查函数两个 i64，沿用状态根事务。
- A2R 入口接收 `(words: *const i64, count: i32) -> i32`。状态属于该 DLL 实例。
- 非法字数和空缓冲区被拒绝。宿主按已验证的消息载荷制作帧。加载器校验入口类型、符号序号、版本、载荷与返回状态类型。

## 状态检查点

- AC 的 `acmod.w2.checkpoint.v1 (source: i64, destination: i64) -> i32` 接收已初始化的状态根和等长、同对齐的独立零初始化缓冲区。成功时按受检布局复制标量与宿主绑定，独立持有文本、记录中的文本及集合值。失败时目标缓冲区仍可通过 `acmod.state.release.v1` 释放。
- A2R 的 `a2r.w2.checkpoint.v1 () -> *mut c_void` 捕获同一 DLL 的模块静态值，失败时返回空指针。`a2r.w2.finish.v1 (checkpoint: *mut c_void, commit: i32)` 恰好消费一次非空检查点。零值恢复静态值，其他值释放备份。`a2r.w2.release.v1 ()` 在卸载 DLL 前释放静态值持有的资源。
- 合并场景帧可在多个消息执行后因参数、投影或发布失败再次使用上次提交的状态。检查点开销取决于当时仍存活的模型数据。原生检查点的导出仅要求于 Wave 2 制品。

## 共享投影

AV 的事件适配器读取相同的逻辑载荷。三端通过共享 `project_lighting_env`、`project_interaction_models`、`project_physics3d` 与 `project_effects3d` 计算场景。原生模块提供自身的属性标量及实例批回读。资源声明仍来自受检包，原生制品的加载同时绑定实际资源身份。

AC 和 A2R 冷加载将标量回读的序号、场景行、属性、分量、类型及导出名逐项与重新派生的受检程序匹配，并匹配实例批回读的序号、行、属性、宽度和导出名。映射匹配须在打开原生模块前完成。

PLAN-043 的相机航向与相机空间图形延续同一个标量读取口。基本几何的 `view_space` 和相机控制器的 `follow_heading` 缺省为 false。带传感器刚体的 `trigger_velocity` 是源中已校验的有限三元组，缺省为零。发射器的坐标系、事件及过滤条件由同一受检定义投影，事件爆发数量不能超过发射器容量。

这几项由宿主消费，不增加原生调用帧入口。游戏事件仍以现有的声明、消息参数和状态检查点规则在三个执行端运行。例如空参数 `ProjectileLaunch` 是作者声明的普通游戏消息，拾取和传感器沿用既有的类型化载荷。
