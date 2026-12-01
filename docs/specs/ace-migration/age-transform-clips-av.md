# AGE 节点动画的受检 AV 接口

`age3d.transform-clips.v1` 在 `view-3d` 的 `model3d` 资产行上启用动画控制。资产绑定沿用 `scene3d.load` 的受检 `SceneAsset` 和具名 `instance`。`clip` 是必需的非空 clip 名，取自普通 Auto 文本表达式。`playing` 和 `looping` 为 bool，默认分别为 true 和 false。`rate` 和 `fade` 为 Float，默认分别为 1 和 0。

`seek`（Float 秒）和 `seek_serial`（i32 请求编号）成对声明。AV 投影提供两项实际值，宿主在初次接纳或该实例的编号改变时应用 seek。重新观察同一编号时保留播放进度。普通组件消息可修改状态并改变这些表达式的运行值。

共同 CST 保留行及字段源范围，复用包绑定和共享 verify。每个有状态实例生成各自的值函数，经 MIR/ABC 执行。`observe_transform_clips` 按已验证的场景行名返回当前实例的结果。错出口、缺少能力、错型、缺少 clip、半个 seek 请求及非有限 Float 产生可定位的错误。资产和 clip 名匹配、字段数值域、时钟、GPU 事务由 AutoUI 宿主负责。

AutoLang 的 `plan102_transform_clips` 覆盖定向事件、状态参与计算、去掉绑定的反控及不合法作者源。AC 和 A2R 的同源证据沿各自后端计划验证。
