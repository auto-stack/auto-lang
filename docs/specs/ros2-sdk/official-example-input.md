# Auto ROS 2 官方示例有限输入规范（SD-02）

> 归属模块：`ros2-sdk` ｜ 落地来源：`(plan-1007)`（`cbdd0622fc`）｜ 完整复审与上下文：[official-example-input.md](../../design/ros2/official-example-input.md)

## 1. 冻结 Humble 运行时与 13 个 `dpkg` 精确版本

- 实验基准：`Ubuntu 22.04.5` (`x86_64-unknown-linux-gnu`)，ROS 2 Humble，`rmw_fastrtps_cpp`，`rclrs 0.8.0` / `ros-env 0.3.0`。

| Debian 包 | 冻结版本 |
|---|---|
| `ros-humble-action-tutorials-cpp` | `0.20.9-1jammy.20260726.113924` |
| `ros-humble-action-tutorials-interfaces` | `0.20.9-1jammy.20260718.011804` |
| `ros-humble-action-tutorials-py` | `0.20.9-1jammy.20260724.024653` |
| `ros-humble-demo-nodes-cpp` | `0.20.9-1jammy.20260726.113819` |
| `ros-humble-demo-nodes-py` | `0.20.9-1jammy.20260724.024758` |
| `ros-humble-example-interfaces` | `0.9.3-2jammy.20260718.011806` |
| `ros-humble-geometry-msgs` | `4.9.2-1jammy.20260718.012617` |
| `ros-humble-rcl` | `5.3.13-1jammy.20260724.003904` |
| `ros-humble-rmw-fastrtps-cpp` | `6.2.10-1jammy.20260724.002510` |
| `ros-humble-sensor-msgs` | `4.9.2-1jammy.20260718.014433` |
| `ros-humble-std-msgs` | `4.9.2-1jammy.20260718.010840` |
| `ros-humble-std-srvs` | `4.9.2-1jammy.20260718.011109` |
| `ros-humble-turtlesim` | `1.4.3-1jammy.20260726.121530` |

## 2. 13 份官方 IDL SHA256 与类型身份闭环

| 接口 | SHA256 (`/opt/ros/humble/share/...`) | 契约说明 |
|---|---|---|
| `std_msgs/msg/String` | `2430b924c189af7ee015b5cde247eee82d61f71af51edd5eac6042d5222c4147` | `OF-01` Talker / Listener |
| `example_interfaces/srv/AddTwoInts` | `a201054fdd22d14d598504c4cec8859b5bd4e1813cb39feea4b720d54ff71783` | `OF-02` AddTwoInts（双向互通） |
| `example_interfaces/action/Fibonacci` | `a6f78e1ff7e74f31307994eb23f8b7dbb40b3b26140a782190b213be3f5dbf6a` | feedback 为 **`sequence`**（独立类型） |
| `action_tutorials_interfaces/action/Fibonacci` | `316f02af5a368529569af8126264f5826b9e63fb8addc23024d09e85756d565d` | feedback 为 **`partial_sequence`**（独立类型） |
| `geometry_msgs/msg/Twist` | `1fa72476e735f2b46969b94a0817dda1be4e323367177b959c960948632f7b21` | `TS-01` `turtle1/cmd_vel` |
| `turtlesim/msg/Pose` | `119f8486459ecd665282983ed2bcfdb1913c8e56a0e72e6dd689d38f53463a98` | `TS-01` `turtle1/pose` |
| `turtlesim/srv/Spawn` | `2d5a9b2e7865d858a8d2f1b783263c1a892a4f6c6098f6a8abd970113153a80f` | `TS-02` `/spawn` |
| `turtlesim/srv/Kill` | `a0212cd62664f378877ab0eeee800ac99c13b267abeea3428c069ae131f350dc` | `TS-02` `/kill` |
| `turtlesim/srv/SetPen` | `8dd9c9132941b61b5b63d2c3294e8d868824476d40d9f93f132ede22e05be451` | `TS-02` `/turtle1/set_pen` |
| `turtlesim/action/RotateAbsolute` | `7190b64cef884832d23386d9739288442f69f64fac989c3668f836041c359680` | `TS-03` `/turtle1/rotate_absolute` |
| `std_srvs/srv/Empty` | `00b2ceb71e6830cdaeea7ac84095ecdb7570d2225012bde2f577b3c89194c4bd` | `TS-02` `/clear` 与 `/reset` 共用 |
| `sensor_msgs/msg/Image` | `dde7d9be35042ee8f700a4504650a5ed604b0842bd19b4c4e99359389f29e081` | 通用图像样本（`64 KiB`/`1 MiB` 零额外拷贝基线） |
| `sensor_msgs/msg/PointCloud2` | `460adce566a99db3c6ff164ff84fd41e9cc63639a3a9b9b8b6503823c0730fab` | 通用点云样本 |

## 3. 官方示例验收边界（`OF-01..05` / `TS-01..05`）与上游来源

- [Design 57 §11](../../design/57-auto-ros2-sdk.md#11-官方示例首组合同) 定义验收编号。1018 的 OF-01..05 依次为 Topic、Service、Action、参数与实例、干净工程与教程。1019 的 TS-01..05 覆盖 turtlesim 的运动、服务、动作、恢复与教程。两组均需 AV/A2R 双端、独立对端、负控及退出无残留。GUI 运行须具名授权。
- 版本表只证明所列输入。1018 还须核对 examples_rclpy 的 Fibonacci 节点及取消客户端实际身份。1008 生成两种同名类型，1009 的 Measure 动作不能替代这项互操作验证。
- 已合入 `master` 上游锚点：`v0.6-ACE-M1` (`b923362f47`)、`v0.6-ACE-M2` (`58a1046b52`)、`PLAN-967..969/978`（`d9439e32af`/`2fe30f52f1`/`6fd48b4f1c`/`b8f80afcf`）及 `(plan-1007)` 交付合入 `cbdd0622fc`。
