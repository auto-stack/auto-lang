# ros2-sdk — Auto ROS 2 SDK 平台、输入与 Provider 契约

**已交付基线**　1007 提供 ACE 接缝。1008–1010 在独立仓 `auto-ros2`（`742ac11`）交付接口、运行时和工程入口。受验平台为 x86_64 Linux glibc、Humble 和 Fast DDS。实际使用先读该仓 README.md 的环境与构建步骤，再按 runtime.md 选择支持的端点。生成类型和可用端点的范围见 [Design 57 §2](../../design/57-auto-ros2-sdk.md#2-现状来源与未决事实)。

## 架构关系

```mermaid
flowchart LR
  IDL["ROSIDL overlay"] --> Schema["auto_ros2.schema"]
  Schema --> Types["interfaces.at"]
  Schema --> Bind["bindings.rs"]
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
| [接口与类型支持](interfaces-and-type-support.md) | ROSIDL、Auto 记录、CDR 与原生视图 | PLAN-1008 / auto-ros2 b84c8a1 |
| [节点与运行时](runtime-and-task-semantics.md) | 会话、完成端口、服务与动作、帧所有权及计量 | PLAN-1009 / auto-ros2 69288de |
| [双端与工程工具](ace-tooling-and-packaging.md) | 同源 AV/A2R、ament 安装与运行准入、原生互通和复制计量 | PLAN-1010 / auto-ros2 742ac11 |

## 关联设计与历史计划

- 架构设计与 Feasibility：[Design 76](../../design/76-ace-external-events-views-and-linux-provider.md)、[provider-feasibility.md](../../design/ros2/provider-feasibility.md)、[Design 57](../../design/57-auto-ros2-sdk.md)
- 归档与验证记录：[1007](../../plans/archive/1007-ros2-sdk-platform-and-provider-contract.md) · [1008](../../plans/archive/1008-ros2-sdk-interface-generation.md) · [1009](../../plans/archive/1009-ros2-sdk-runtime-and-task-semantics.md) · [1010](../../plans/archive/1010-ros2-sdk-ace-dual-backend-and-tooling.md) · [后续路线](../../design/strategy/ros2-sdk-delivery-roadmap.md)
