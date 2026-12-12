# Auto ROS 2 SDK 平台、Provider 合同与数据路径预算（SD-01 + SD-DATA）

> 归属模块：`ros2-sdk` ｜ 落地来源：`(plan-1007)`（`cbdd0622fc`）｜ 目标产品仓：`D:/autostack/auto-ros2`（1008 已建仓）

## 1. 目标平台与硬件两级矩阵

| 级别 | 架构 / 硬件 | 运行环境 / OS | ROS 2 / RMW | 现状 |
|---|---|---|---|---|
| **L1 已实测主验证面** | `x86_64-unknown-linux-gnu`（PC / WSL） | WSL `Ubuntu 22.04.5` | ROS 2 **Humble**（`rcl 5.3.13`、`rmw_fastrtps_cpp 6.2.10`、`rclrs 0.8.0`、`ros-env 0.3.0`） | **已实机通过**（AV + A2R 双端一致及真实 `rclpy`/C++ 互通） |
| **L1b 已实测装载面** | `x86_64-linux` VM | **Aunix**（原 Autonix，NixOS 26.05 + Auto 桌面） | 无 ROS 依赖 `.so` `dlopen` | **已通过** `p1007_linux_provider` 2/2；Aunix 上安装 ROS 2 依赖交 `PLAN-1012` |
| **L2 规划机器人硬件** | `aarch64-unknown-linux-gnu`（瑞芯微 **RK3588**、地瓜 **RDK S100P**） | Linux / Aunix ARM64 | ROS 2 Humble + `rmw_fastrtps_cpp` | **`NOT_RUN`**（目标规格，交后续实板阶段与 `PLAN-1012`） |

## 2. 仓库隔离与 ACE 正式接缝

- **零核心污染红线**：任何 ROS 2 依赖（`rclrs`、`ros-env`、`rosidl`、`rmw`）**严禁**加入 `auto-lang/Cargo.toml` 或 `experimental/ace/Cargo.toml`。
- **插件化接缝**（已合入 `master` `cbdd0622fc`）：
  1. 外部事件端口：`Completion::Event` / `EventUnit` / `EventView` 与源码 `.wait`，支持 AV 与 A2R（`A2X`）代次隔离（`DropLate`）、取消与优雅 `drain` 关闭。
  2. Provider OS 线程与有界订阅队列：`AceEventHostCtx` / `ace_port_complete` 仅由执行器在自身线程 tick 派发；订阅队列支持 `DropOldest`/`DropNewest` 与 `DroppedOverflow` 锁外精确释放。
  3. 只读大容量视图：`ForeignView` / `ByteView`（`CAP_VIEW = "platform.view"`，常驻预算 `64 MiB / 256 views`），6 条生命周期路径锁外精确释放 `owner` 1 次。
  4. Linux glibc `dlopen` 装载：`inspect_rust_elf_cdylib` 校验 ELF64 + `ET_DYN` + 目标架构，`linux_dl` 以 `RTLD_NOW | RTLD_LOCAL` 装载（A2R 对非 `f0_text` provider 经 `ViewSchedOps`/宿主事件表派发）。

## 3. 明确拒绝集与具名缺口

- `musl` 目标、相对裸路径 ELF、非 `ET_DYN`/错架构 ELF、篡改导出表/`VIEW_MAGIC` 或被纯化篡改的事件签名：装载/导入准入层直接拒绝，不进入 `dlopen`。
- provider OS 线程同步重入回调：返回 `i64::MIN` 具名拒绝，0 次进入 Auto 运行时。
- `use_sim_time` 参数：ROS 2 启动/声明期只读，运行期动态切换被 `rclrs` 拒绝（若需运行期切换须由 1009 采用重建节点策略）。
- 缺失服务 / 不兼容 QoS / 类型错配 / 无效视图句柄：AV 与 A2R 双端一致返回 `-110`，`live_after=0`、`NO_STRAY_ROS_PROCS`。
- `ace-native` 具名缺口：对事件端口与 `platform.view`（`SYS973_KINDS`）诚实返回 `ERR_UNSUPPORTED`；Linux native 腿不纳入当前承诺。

## 4. 通用数据路径与资源预算合同（SD-DATA / DP-01..08）

- 当前阶段不接入具体物理传感器，以常见官方示例及通用 `sensor_msgs/msg/Image`（`64 KiB`/`1 MiB`/`4 MiB` `mono8`）和 `PointCloud2` 功能样本为准：
  - **额外大缓冲拷贝预算**：SDK 与宿主侧大缓冲（`>=64 KiB`）额外分配/拷贝目标为 **0**（实测 `provider_64k_large=0`、`provider_1m_large=0`、`host_large=0`、`live_after=0`）；负对照 `neg_prov_copy` 与 `neg_host_materialize` 必须能精确检出（`large=1, bytes=1048576`）。
  - **诚实计量口径**：`CountingAlloc` 之外的外部 C / `rcl` / `rmw_fastrtps_cpp` 堆分配固定报告为 **`external_c_rmw_allocs=unknown`**，严禁填 0；本机 Humble `rmw_fastrtps_cpp` RMW `loan` 标记为 **不支持**。
  - **有界队列与 QoS**：传感器流默认 `best_effort + keep_last(2..4)`，服务/控制默认 `reliable`。

## 5. 下游交接索引

- `PLAN-1008`（类型/ROSIDL）、`PLAN-1009`（运行时原语）、`PLAN-1010`（双端与工具）、`PLAN-1018`/`1019`（官方示例与 `turtlesim`）、`PLAN-1011`（工作流/UI）、`PLAN-1012`（Aunix ROS 2 安装与 RK3588/S100P ARM64 实板验证）：详见 [platform-and-provider-contract.md §6](../../design/ros2/platform-and-provider-contract.md#6-下游计划1008101210181019正式交接表t-b04--ac-04) 与 [1007-ros2-sdk-platform-and-provider-contract.md](../../plans/archive/1007-ros2-sdk-platform-and-provider-contract.md)。
