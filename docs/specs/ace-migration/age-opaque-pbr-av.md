# AGE 不透明 PBR 的受检 AV 接口

`age3d.opaque-pbr.v1` 是 `view-3d` 的显式能力。一个场景声明一个 `directionalSet` 和一至四个 `directionalLight`，灯按声明顺序编号，索引从零开始。场景内的 `pbrMaterial` 行是具名材质，带 `base_color_linear`、`metallic`、`roughness` 和 `emissive`。可选 `alpha` 缺省为 1。`model3d` 继续使用 `age3d.scene-asset.v1` 的受检 `asset`、`instance` 和可选位置，并用 `pbr` 绑定该场景声明的材质，或用 `pbr: imported` 选择资产图元的已导入因子。

`directionalLight` 的字段是 `direction`、`color`、`energy`。`directionalSet` 的字段是 `ambient`、`eye` 和可选的 `shadow_caster`。色值、方向和眼位置使用三项 Float 元组，标量材质与能量使用 Float，投射者索引使用 i32。声明、属性和引用经过共同 CST 和受检场景绑定。新声明错出口、无授权、重复属性、五灯、多个灯表和未绑定材质均有源位置的错误。

字段按对应 AV 实例编译为普通 Auto 值函数。普通 Auto 表达式可以引用实例 model 和计算字段，事件通过原组件通道修改状态。`observe_opaque_pbr` 用共享 verify、MIR 和 ABC 求实际 AV 值，保留组件模块、行身份及源跨度。缺失求值器或非有限结果拒绝投影。AutoUI 图形宿主负责数值域、资产准入、GPU 事务与所有权。素材仍由受检 SceneAsset 路径解析。

AV 端用 `ace-av` 的 `plan101_opaque_pbr` 覆盖定向实例、实际表达式值和错误跨度。AC 和 A2R 的消费由各自阶段验证。
