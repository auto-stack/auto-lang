# AGE 场景资产的受检 AV 接口

PLAN-100 为共同 AGE 前门和 AV 增加能力 `age3d.scene-asset.v1`。资源模块使用 `let room = scene3d.load("assets/room.gltf")`。签名为 `scene3d.load(Str) -> SceneAsset`，稳定的图形宿主符号为 `age.scene3d.load.v1`。AV 按已验证签名派发一个路径文本，结果端口顺序为 `sha256: Str`、`byte_length: i32`。两字段分别指受限闭包 SHA-256 和原根文件字节数。

在 `view-3d` 内声明 `model3d` 行。新行要求唯一行名、模块 `SceneAsset` 资源引用和非空 `instance` 标签，另可给出三项有限 Float 字面量的 `position`。旧的 `model3d { model: … }` 继续以 `Model3D` 为端口。资源引用由共同 binder 按模块可见性与名义类型检查，资源入口保留直接构造的路径字面量与声明位置。错误 capability、出口、端口、位置或选择形状在原源位置得到诊断。

`observe_scene_asset_rows` 按已检查的组件发布资源模块、资源名和路径跨度、行名、选择标签及其跨度、AV 算出的三分量偏移。标签和显式偏移由唯一 verify 生成的值函数经 MIR、ABC 和 AV 执行。读取、内容身份、打包保护、材质、图形事务及设备生命周期归 AutoUI 图形宿主。

最新兼容入口用例是 `ace-av` 的 `plan100_scene_asset`。共享宿主派发由 AutoUI 的同号测试观察实际资产身份和缺依赖拒绝。AC 和 A2R 保留各自独立交接。
