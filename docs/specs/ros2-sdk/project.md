# ros2-sdk — Auto ROS 2 SDK 平台、输入与 Provider 契约

**已交付基线**　1007 提供 ACE 接缝。1008–1010 在独立仓 `auto-ros2`（`742ac11`）交付接口、运行时和工程入口。受验平台为 x86_64 Linux glibc、Humble 和 Fast DDS。1339–1345 交付按工程生成的类型化端点。SDK `a3931e3` 包含 `e9c8294` 的产品与仓外验证工具。先读 SDK README，再按下方工程规范选择 v2 端点。旧工程沿用 runtime.md。生成类型和可用端点的范围见 [Design 57 §2](../../design/57-auto-ros2-sdk.md#2-现状来源与未决事实)。

## 新应用的入口

应用在 `ros2.bindings.json` 选择接口和角色，把 `ros2.bindings.lock` 纳入版本管理。构建时生成 Auto 操作和原生 provider。应用作者只写普通 Auto 和包清单，不需要按包改 SDK、手写 Rust 绑定或字段编号。用 `ros2 run` 启动同一源程序的 `_av` 与 `_a2r`。

| 角色 | 已验证的能力 | 边界 |
|---|---|---|
| 发布、订阅 | 标量、文本、嵌套、普通数组与序列、大载荷视图 | 受 IDL 子集、布局和预算约束。定长内联大数组及重复记录内部需要视图时按字段拒绝 |
| 服务客户与服务端 | 并发请求、乱序回复、一次应答权及过载清理 | 每服务最多 4 个准入任务。超时不保证对端没有执行 |
| 动作客户与服务端 | UUID、序列反馈、拒绝、取消、成功及其他终态 | 生成服务端同一时刻一个目标，执行期自动接受取消。SDK 反馈队列每目标 4 条，原生上游队列另计 |

[仓外验收](../../plans/archive/1345-ros2-sdk-external-interfaces.md)在冻结后定义新接口包，两个安装后端共 12 项均与独立 rclpy 互通。传递变更后的新安装重复通过。复现步骤和例外见[工程规范](ace-tooling-and-packaging.md)。1018 的官方节点、1019 的 turtlesim、1011 的工作流和 1012 的发行仍需分别验收。

## 架构关系

```mermaid
flowchart LR
  IDL["ROSIDL overlay"] --> Schema["auto_ros2.schema"]
  Schema --> Types["interfaces.at"]
  Schema --> Bind["bindings.rs"]
  Selection["工程清单与锁"] --> Schema
  Selection --> Ops["endpoints.at 和 endpoints.rs"]
  Ops --> App
  Ops --> Provider
  Types --> App["普通 Auto 程序"]
  App --> AV["ros-host / ACE AV"]
  App --> A2R["ace-a2x-rust / ELF"]
  Bind --> Provider["F0 provider / rclrs 0.8.0"]
  AV --> Provider
  A2R --> Provider
  Provider --> ROS["rcl / rmw_fastrtps_cpp"]
  ROS <--> Nodes["ROS 2 节点与工具"]
```

## 规范清单

| 文档 | 覆盖内容 | 溯源 |
|---|---|---|
| [platform-and-provider](platform-and-provider.md) | 平台矩阵、支持与拒绝集、公共 ABI、Aunix 定位与通用 `DP-01..08` 预算（`SD-01` + `SD-DATA`） | [platform-and-provider-contract.md](../../design/ros2/platform-and-provider-contract.md) / `(plan-1007)` |
| [official-example-input](official-example-input.md) | 13 Humble `dpkg` 版本、13 `.idl` SHA256、`Fibonacci` 与 `std_srvs/Empty` 消歧、`OF/TS` 范围（`SD-02`） | [official-example-input.md](../../design/ros2/official-example-input.md) / `(plan-1007)` |
| [接口与类型支持](interfaces-and-type-support.md) | ROSIDL、Auto 记录、CDR 与原生视图 | PLAN-1008、1341 / auto-ros2 d4f52a2 |
| [节点与运行时](runtime-and-task-semantics.md) | 会话、完成端口、服务与动作、帧所有权及计量 | PLAN-1009、1340、1342–1344 / auto-ros2 e9c8294 |
| [双端与工程工具](ace-tooling-and-packaging.md) | 同源 AV/A2R、ament 安装与运行准入、原生互通和复制计量 | PLAN-1010、1339、1344、1345 / auto-ros2 a3931e3 |

## 关联设计与历史计划

- 架构设计与 Feasibility：[Design 76](../../design/76-ace-external-events-views-and-linux-provider.md)、[provider-feasibility.md](../../design/ros2/provider-feasibility.md)、[Design 57](../../design/57-auto-ros2-sdk.md)
- 归档与验证记录：[1007](../../plans/archive/1007-ros2-sdk-platform-and-provider-contract.md) · [1008](../../plans/archive/1008-ros2-sdk-interface-generation.md) · [1009](../../plans/archive/1009-ros2-sdk-runtime-and-task-semantics.md) · [1010](../../plans/archive/1010-ros2-sdk-ace-dual-backend-and-tooling.md) · [后续路线](../../design/strategy/ros2-sdk-delivery-roadmap.md)
