# ros2-sdk — Auto ROS 2 SDK 平台、输入与 Provider 契约

> 现状卡（`(plan-1007)` 交付合入 `cbdd0622fc`）：定义 Auto ROS 2 SDK 的目标平台矩阵、Linux ACE 外部事件/只读视图/`dlopen` 接缝、数据路径低复制预算与官方示例有限输入；SDK 产品仓（`D:/autostack/auto-ros2`）已由 1008 建仓，当前根与 ACE 工作区 `Cargo.toml` 保持零 ROS 2 依赖。

## 架构关系

```mermaid
flowchart LR
  AutoSrc["Auto Source & TestCase"] -->|"foreign mod (.wait / complete_event)"| Bindgen["auto-bindgen & foreign-contract"]
  Bindgen -->|"AV / A2R + ViewSchedOps"| AbiHost["ace-abi Linux dlopen & AceEventHostCtx"]
  AbiHost -->|"ros2_humble.rs cdylib"| Rclrs["rclrs 0.8.0 / rcl 5.3.13 / rmw_fastrtps_cpp"]
  Rclrs -->|"FastDDS loopback / peers"| Nodes["Official C++ / Py Nodes"]
```

## 规范清单

| 文档 | 覆盖内容 | 溯源 |
|---|---|---|
| [platform-and-provider](platform-and-provider.md) | 平台矩阵、支持与拒绝集、公共 ABI、Aunix 定位与通用 `DP-01..08` 预算（`SD-01` + `SD-DATA`） | [platform-and-provider-contract.md](../../design/ros2/platform-and-provider-contract.md) / `(plan-1007)` |
| [official-example-input](official-example-input.md) | 13 Humble `dpkg` 版本、13 `.idl` SHA256、`Fibonacci` 与 `std_srvs/Empty` 消歧、`OF/TS` 范围（`SD-02`） | [official-example-input.md](../../design/ros2/official-example-input.md) / `(plan-1007)` |
| [接口与类型支持](interfaces-and-type-support.md) | ROSIDL、Auto 记录、CDR 与原生视图 | PLAN-1008 / auto-ros2 b84c8a1 |
| [节点与运行时](runtime-and-task-semantics.md) | 会话、完成端口、服务与动作、帧所有权及计量 | PLAN-1009 / auto-ros2 69288de |
| [双端与工程工具](ace-tooling-and-packaging.md) | 同源 AV/A2R、ament 安装与运行准入、原生互通和复制计量 | PLAN-1010 / auto-ros2 c141a7b |

## 关联设计与历史计划

- 架构设计与 Feasibility：[Design 76](../../design/76-ace-external-events-views-and-linux-provider.md)、[provider-feasibility.md](../../design/ros2/provider-feasibility.md)、[Design 57](../../design/57-auto-ros2-sdk.md)
- 归档交付计划：[1007-ros2-sdk-platform-and-provider-contract.md](../../plans/archive/1007-ros2-sdk-platform-and-provider-contract.md)
