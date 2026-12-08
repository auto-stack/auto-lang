# ROS2 SDK 平台、通用数据预算与 Provider 正式合同（PLAN-1007 T-B03 / T-B04 冻结 / 暂存 SD-01 + SD-DATA）

- **状态**: `PLAN-1007 Phase B Reviewed (T-B03/T-B04/T-05 完成；暂存 SD-01/SD-DATA；待 T-B07/T-06 合入 master)`
- **创建日期**: `2026-12-09`
- **所属计划**: [1007-ros2-sdk-platform-and-provider-contract.md](../../plans/1007-ros2-sdk-platform-and-provider-contract.md)
- **分支与冻结锚点**:
  - 唯一实施 worktree: `D:/autostack/.wt/lang-1007/auto-lang` (`plan-1007-dev`)
  - 冻结代码提交: `6d8ad34fe577ae881fab42b938026c5e0993a81e`（`6d8ad34fe5`，`T-B01`/`T-B02` Linux 合同与 AV/A2R 双端一致性测试；自该提交起零代码修改）
  - 官方示例有限输入切片（暂存 `SD-02`）: [official-example-input.md](official-example-input.md)（commit `f37a6af849`）
- **边界声明**:
  1. 本文档在 `plan-1007-dev` 分支暂存 `SD-01`（`platform-and-provider.md`）与 `SD-DATA` 内容，**合入 `master` 前未在主仓创建 `docs/specs/ros2-sdk/*.md`**。
  2. 根据用户 `2026-12-09` 对 `T-B07` 与业务输入的裁定：当前暂缓合并入脏 `master` 且 `PLAN-1299` 须先落主；先在本 worktree 冻结 `T-B03`/`T-B04` 合同并完成 `T-05` 整计划独立复审，待 `PLAN-1299` 落主且 `master` 清理后再执行 `T-B07`/`T-06` 同源落主与规范沉淀。

---

## §1 用户范围裁定与两级目标支持矩阵（`T-B03` / `AC-01`）

根据用户 `2026-12-09` 正式裁定，冻结 `PLAN-1007` 目标平台、设备范围、ROS 发行版与预算口径如下：

### 1.1 范围裁定（替代原等待真实传感器的阻塞假设）

1. **当前阶段无具体物理传感器/执行器设备接入**：现阶段目标是完成 **ROS 2 基础支持 + 常见官方示例**（`talker/listener`、`AddTwoInts`、`Fibonacci`、`turtlesim`、参数/定时器/ROS 时钟）以及已冻结的通用二进制传感器载荷样本（`sensor_msgs/msg/Image` `64 KiB`/`1 MiB`、`PointCloud2`）验证。
2. **未来硬件演进边界**：具体传感器驱动、物理板卡外设与真实产线硬件延迟 SLA 顺延至未来有明确设备与硬件平台后的后续阶段，不作为本阶段阻塞门。

### 1.2 两级硬件与架构支持矩阵（实测 vs 目标规划严格分列）

| 级别 | 平台 / 硬件 / 架构 | OS / 运行环境 | ROS 2 / RMW | 验证状态 | 说明 |
|---|---|---|---|---|---|
| **L1 已实测主验证面** | PC / 虚拟机 `x86_64-unknown-linux-gnu`（glibc，非 `musl`） | WSL `Ubuntu 22.04.5` | ROS 2 **Humble**（`ros-humble-rcl 5.3.13`、`rmw_fastrtps_cpp 6.2.10`、`rclrs 0.8.0`、`ros-env 0.3.0`） | **PASS（AV + A2R 双端实机通过）** | `p1007_phase_b_linux_contract` + `p1007_ros2_provider` + 官方 py/cpp 对端真实 FastDDS 互通通过 |
| **L1b 已实测发行版装载面** | `x86_64-linux` NixOS VM（`visus@192.168.29.131`） | **Aunix**（原名 Autonix，NixOS 26.05 + COSMIC） | 无 ROS 2 依赖预构建 `.so` provider | **PASS（`p1007_linux_provider` 2/2, 0.05s）** | 验证 glibc `dlopen` 装载与执行；Aunix VM 尚无预装 `rustc` 也不含 ROS 2 安装包（ROS 2 on Aunix 交 `PLAN-1012`） |
| **L2 目标机器人硬件（规划目标，未实板运行）** | 瑞芯微 **RK3588**、地瓜机器人 **RDK S100P** 机器人板卡（`aarch64-unknown-linux-gnu`） | Debian/Ubuntu 或 Aunix（ARM64 NixOS/Linux 底座） | ROS 2 **Humble** + `rmw_fastrtps_cpp` | **`NOT_RUN`（目标硬件规格，未实板运行）** | 仅冻结目标架构/ABI 要求，**严禁宣称 ARM64 或实板已通过**；交叉编译/实板安装/实机验证交后续硬件阶段与 `PLAN-1012` |

### 1.3 正式 ROS 2 与 RMW 基线

- **正式发行版**: ROS 2 **Humble**
- **RMW 实现**: `rmw_fastrtps_cpp`（实测版本 `6.2.10-1jammy.20260724.002510`）
- **核心 Rust Provider 运行时**: `rclrs 0.8.0` + `ros-env 0.3.0` + `async-std 1.13.2`
- **13 个 Humble `dpkg` 包与 13 份 `.idl` SHA256**: 详见 [official-example-input.md](official-example-input.md) §1–§2（包含 `turtlesim` `/clear`/`/reset` = `std_srvs/srv/Empty` 闭环及两份 `Fibonacci` 消歧）。

---

## §2 支持集、拒绝集、公共 API 与 SDK 仓库合同（暂存 `SD-01`）

### 2.1 SDK 承载仓库与核心隔离红线

- **独立 SDK 兄弟仓**: `D:/autostack/auto-ros2`（与 `auto-lang` 平级；当前工作区尚未创建，1007 仅冻结其边界与消费契约）。
- **核心零侵入红线**:
  - `rclrs`、`rosidl`、`rmw`、`ros-env` 等 ROS 2 依赖**绝不进入** `D:/autostack/auto-lang/Cargo.toml` 或 `experimental/ace/Cargo.toml`。
  - ACE 语言/运行时/后端核心（`crates/**`、`experimental/ace/crates/{core,av-core,a2x-rust,foreign-contract}`）在 Phase B 中保持**零修改**（`T-B01`/`T-B02` 实测证明通过插件化 `foreign mod` + `ace-abi` 契约即可接入）。

### 2.2 支持能力集合（AV + A2R 双端一致）

1. **外部事件端口与 `ret=unit` / `i32` / `ForeignView` 等待**:
   - Auto 源码使用 `.wait`（后缀）与 `form=complete_event` 声明等待外部事件端口；支持完成早于挂起、挂起后完成、取消竞争、代次隔离（`generation` 标记，`DropLate`）、优雅 `drain` 关闭。
2. **外部 provider OS 线程异步通知与有界订阅队列**:
   - 经 `AceEventHostCtx` / `ace_port_complete` 从外部 OS 线程向宿主投稿，由 AV/A2R 执行器在自身线程 tick 派发（不跨线程重入 Auto runtime）；订阅队列支持 `SubOverflowPolicy::{DropOldest, DropNewest}`，溢出通过 `DroppedOverflow` 在锁外释放视图句柄。
3. **只读大容量缓冲视图（`ForeignView` / `ByteView`）**:
   - 支持 `platform.view` 只读切片/共享/跨 `await` 保活，正常关闭、slice/share 归零、取消/迟到 `DropLate`、teardown、物化后关闭及预算拒绝 6 条路径全部在锁外精确释放 `owner` 一次。
4. **Linux glibc ELF64 `dlopen` 装载与 `cross-thread` 回调 stub**:
   - 经 `inspect_rust_elf_cdylib` 与 `linux_dl`（`RTLD_NOW | RTLD_LOCAL`）装载 `.so`；`ace-m2-build` `TargetAxis::host()` 支持 Linux `"gnu"`；`auto-bindgen` 自动生成事件 shim 前导（A2R 侧 `decl.provider != "f0_text"` 时走 `ViewSchedOps`/宿主事件表派发而不生成 `#[link]`）。
5. **Live ROS 2 Humble 互操作原语**:
   - 支持 Topic Pub/Sub（含 `transient_local` 晚加入、`best_effort+keep_last`、`reliable`）、Service Client/Server（含公式/ID 校验与官方 C++ 节点互通）、Action（goal/feedback 流/result/cancel 与负例拒绝）、节点参数读写与 ROS `/clock` 仿真时钟。

### 2.3 明确拒绝集与具名缺口（禁止静默退化）

| 拒绝 / 缺口项 | 行为与报错 / 状态 | 验证来源 / 备注 |
|---|---|---|
| `musl` 目标（`*-linux-musl`） | `linux_dl` / 合同层具名拒绝动态装载 | `p1007_linux_provider` / `T-C04` |
| 相对裸文件名 / 非法 ELF / 错架构 / 篡改导出符号或 `VIEW_MAGIC` | `inspect_rust_elf_cdylib` / manifest 准入层直接拒绝，不进入 `dlopen` | `elf_inspector_rejects_wrong_arch_kind_and_corrupt_bytes`、`ros2_humble_imports_as_linux_manifest_and_rejects_tampered_shape`、`p1007_phase_b_linux_contract` |
| provider OS 线程同步回调重入 Auto runtime | 返回 `i64::MIN` 具名拒绝，0 次进入 Auto 调度器 | `p1007_event_provider_threads` (`T-C02`) |
| `use_sim_time` 运行期动态切换 | `rclrs` 启动/声明期只读参数，运行期篡改被拒绝 | `provider-feasibility.md` §4 (`T-A03`) |
| 缺失服务 / 不兼容 QoS / 类型错配 / 无效句柄 | AV 与 A2R 双端一致返回确定性 `-110`，`live_after=0` 且无 panic/泄漏 | `p1007_ros2_provider`、`phase_b02_ros2_humble_av_and_a2r_same_source_parity_and_negatives` |
| 启动返回正数 / 未等待事件或预算/代次越界 | 正数启动状态判失败防止端口永久挂死；超 `64 MiB / 256 views` 或过期代次拒绝 | `T-C01`/`T-C03` |
| `ace-native` / Linux native & A2R 部分边界 | `ace-native` 对事件与 `platform.view`（`SYS973_KINDS`）诚实返回 `ERR_UNSUPPORTED`（具名缺口） | 2026-12-08 `r8`/`r9`/`T-C03`/`T-C04` 裁定保留 |

### 2.4 验证入口与职责组映射（遵守 2026-11-14 Windows 不跑 Linux/WSL 裁定）

- **Windows 主开发机固定职责组**：`cargo t ace-foreign-contract auto-bindgen ace-abi ace-av ace-a2x`（其中 Windows 侧固定排除 8 个 `linux_lang` 用例，不计红、不充 PASS，台账归专用 Linux 环境）。
- **Linux / WSL (`Ubuntu-22.04`) 专用验证入口**：
  - `cargo test -p ace-abi --test p1007_linux_provider`
  - `cargo test -p ace-abi --test p1007_phase_b_linux_contract`（non-ignored + `-- --ignored` live Humble）
  - `cargo test -p ace-abi --test p1007_ros2_provider -- --ignored --test-threads=1`
  - `cargo test -p ace-m2-build --test p1007_linux_sdk`

---

## §3 通用数据路径与资源预算合同（暂存 `SD-DATA` / `AC-DATA` / `DP-01..08`）

根据用户 `2026-12-09`“**预算沿用通用**”裁定，本 SDK 在 R0 阶段适用以下结构性与资源预算基线（为**功能样本结构预算，非物理板卡硬实时 SLA**）：

| 维度 (`DP-01..08`) | 冻结基线与约束 | 实测校准值（`T-C05` + `T-B02`） |
|---|---|---|
| **载荷与通道样本** | `sensor_msgs/msg/Image`（mono8 `64 KiB` / `1 MiB` / `4 MiB` 功能样本）与 `sensor_msgs/msg/PointCloud2`（`float32` 点样本） | `64 KiB` / `1 MiB` `Image` 已在 AV 与 A2R 双端通过真实 Humble pub/sub + `rclpy` 校验 |
| **SDK/宿主额外大内存拷贝预算** | 接收与发送路径目标 **0 次大缓冲（`>=64 KiB`）额外物化/拷贝**（`host_large=0`、`provider_large=0`）；仅允许显式 `view_materialize` 路径产生受计量拷贝 | `zero_copy`: `provider_64k_large=0`、`provider_1m_large=0`、`host_large=0`、`live_after=0` |
| **负对照拷贝检测强制门** | 人为开启一次拷贝/物化必须可被计量器精确捕获 | `neg_prov_copy`: `large=1, bytes=1048576`；`neg_host_materialize`: `large=1, bytes=1048576` |
| **外部 C / RMW / FastDDS 分配口径** | `CountingAlloc` 仅观测 Rust/SDK/宿主层；C/RMW/DDS 内部堆分配必须诚实标注，禁止填 0 | **`external_c_rmw_allocs=unknown`**；本机 Humble `rmw_fastrtps_cpp` RMW `loan` **不支持** |
| **有界队列与视图驻留预算** | 订阅队列有界深度 `2–4`（溢出策略 `DropOldest`/`DropNewest`）；视图常驻上限 **`64 MiB` / `256 views`** | 队列溢出触发 `DroppedOverflow` 锁外精确释放 `owner` 1 次；`ros_shutdown` 释放 unread（`live_before=2 -> live_after=0`） |
| **默认 QoS 配置** | 传感器流：`best_effort` + `keep_last(2..4)`；控制/服务/动作：`reliable`；持久瞬态按需使用 `transient_local` | QoS 不兼容端点允许发现但不传递数据；业务边界返回 `-110` |
| **进程与内存退出清洁度** | 测试/示例退出后 zero-orphan、零句柄泄漏 | `live_after=0` 且 `NO_STRAY_ROS_PROCS` |

---

## §4 Aunix（原 Autonix）定位、可行性与部署边界（`T-B04` / `AC-03`）

根据用户 `2026-12-09` 说明并对照 `T-A05` / `T-C04` 实测，明确 Aunix 部署合同如下：

1. **名称与系统定位**：**Aunix**（曾用名 `Autonix`）是一个基于 **NixOS** 实现底层、以 **Auto 实现桌面（COSMIC/Auto 路线）** 的 Linux 发行版，底层系统 ABI 与用户空间行为与常见 Linux（Ubuntu）类似。
2. **ROS 2 适配目标口径**：在 Aunix 上补齐 ROS 2 Humble 运行依赖（Nix 闭包或兼容层/容器打包）后，实现**与 Ubuntu 一致地运行常见 ROS 2 软件及基于 Auto 编写的 ROS 2 示例**；现阶段以常见官方示例为首要验证目标，无需先假设私有设备驱动。
3. **已验证 vs 未验证诚实台账**：
   - **已验证**：`T-A05` 对 Aunix `flake.nix`/`profiles/target.nix`（NixOS 26.05、`x86_64-linux`）的只读求值与静态审查；`T-C04` 在真实 Aunix NixOS VM（`visus@192.168.29.131`）实跑无 ROS 依赖预构建 `.so` provider 与 `p1007_linux_provider` **`2/2` 通过（`0.05s`）**。
   - **已发现限制**：Aunix 目标镜像未预装 `rustc`，因此开发态即时编译需在宿主（或 Nix shell/构建闭包）生成预构建 `.so` 闭包后分发；按 `r8` 用户裁定，**Aunix 上安装 ROS 2 Humble 依赖与端到端发行包复验**（含未来 `RK3588` / `RDK S100P` ARM64 实板验证）**正式交接给 `PLAN-1012`**，本计划不虚报 Aunix 上已跑通完整 ROS 2 示例。

---

## §5 全量负控与异常路径证据汇总（`T-B04` / `AC-04`）

| 所属阶段 | 负控类别 | 代表测试 / 验证入口 | 实测拒绝 / 防护结果 |
|---|---|---|---|
| `T-A03` | QoS 错配 / 参数类型拒绝 / `use_sim_time` 运行期篡改 | WSL `native/run.sh` (`rclrs` vs `rclpy`) | 不兼容端点零接收（`mismatch=0`）；参数类型错误被拒绝；`use_sim_time` 运行期修改被只读拒绝 |
| `T-A04` | `sensor_msgs` uint32 负值与 `step*height != data.len()` | `native/schema.sh` | uint32 负值拒绝；发现 `Image` 原生允许长度不符并转为 SDK 语义检查责任 |
| `T-A08` / `T-C05` / `T-B02` | 人为开启拷贝 / 物化负对照 | `ros2_image_pubsub_zero_extra_copy_and_copy_metering`、`phase_b02_ros2_...` | `neg_prov_copy` 与 `neg_host_materialize` 精确检出 `large=1, bytes=1048576` |
| `T-C01` | 启动返回正数 / 超时取消 / 迟到 `DropLate` / 跨代次伪唤醒 / 非调度域调用 | `p1007_event_ports` (18/18)、`p1007_event_ports_a2r` (12/12)、`ace-abi p1007_event` (14/14) | 旧代次与取消后完成均落入 `DropLate`，0 误唤醒；正数启动 fail-fast |
| `T-C02` | 跨线程同步回调 / 空与篡改 `AceEventHostCtx` / 队列满溢 `DropOldest`/`DropNewest` | `p1007_event_provider_threads` (5/5) | 同步跨线程返回 `i64::MIN`；篡改 `ctx` 先释放 `owner` 1 次再返 `-1`；溢出精确释放 |
| `T-C03` | `ForeignView` 预算超限 / 过期代次 / 物化后关闭 / `native` 不支持 | `p1007_foreign_views` (7/7)、`p1007_foreign_views_a2r` (3/3) | 6 条释放路径全部锁外仅释放 1 次；`native` 返 `ERR_UNSUPPORTED` |
| `T-C04` / `T-B01` | 错误 ELF / 错架构 / `musl` 拒绝 / `VIEW_MAGIC` 与导出符号篡改 | `p1007_linux_provider`、`ace-abi --lib` (58/58)、`p1007_phase_b_linux_contract` (2/2) | 装载准入层直接拒绝，不进入 `dlopen` |
| `T-C05` / `T-B02` | 缺失服务端 / QoS 类型错配 / `ros_shutdown` 未读队列清理 / 无效视图句柄 | `ros2_negative_controls_qos_type_mismatch_and_shutdown_release`、`phase_b02_ros2_...` | AV 与 A2R 双端一致返回 `-110`，`live_before=2 -> live_after=0`，`NO_STRAY_ROS_PROCS` |

---

## §6 下游计划（`1008–1012`、`1018–1019`）正式交接表（`T-B04` / `AC-04`）

> **前置铁律**：下游 plan **必须等待 `T-B07` / `T-06` 将 `plan-1007-dev`（含前置 `PLAN-1299`）同源合入 `master` 并正式落盘 `docs/specs/ros2-sdk/*.md` 后**才可消费正式上游来源；不得直接消费未合并的 `plan-1007-dev` 分支或 `plan-artifacts/` 临时产物。

| 下游 Plan | 主题 | 从 PLAN-1007 接收的正式输入 | 约束与未决交接边界 |
|---|---|---|---|
| **PLAN-1008** | ROS2 类型与 ROSIDL 代码生成 | [official-example-input.md](official-example-input.md) §2（13 份 IDL SHA256、`std_srvs/srv/Empty` 闭环、两份 `Fibonacci` 消歧）、`T-A04` schema 模型 | 目标包归属 `auto-ros2`；须校验 `Image` `step*height == data.len()` |
| **PLAN-1009** | ROS2 运行时原语与生命周期 | §2 公共 `foreign mod`/事件视图 ABI 合同、§3 `DP-01..08`/队列/QoS/`-110` 错误合同、`use_sim_time` 启动期只读边界 | 若支持运行期时钟切换须显式重建节点政策；不得将 `external_c_rmw_allocs` 填为 0 |
| **PLAN-1010** | ACE 双端与工程工具 | `T-B01`/`T-B02` `AV == A2R` 双端一致性契约、`ace-m2-build` `TargetAxis` Linux `"gnu"` 打包接缝、`DP` 拷贝计量门 | 不修改 ACE 核心；`ace-native` 仍维持具名 `ERR_UNSUPPORTED` 直到专门立项 |
| **PLAN-1018** | 官方基础示例全集验证 | [official-example-input.md](official-example-input.md) §1/§5（`OF-01..03`/`OF-05`、`TS-01..05`、13 `dpkg`、`demo_nodes_cpp/py`、`action_tutorials_*`） | 必须核 AV/A2R 双端 + 官方对端 + `NO_STRAY_ROS_PROCS` |
| **PLAN-1019** | `turtlesim` 教程与交互互操作 | [official-example-input.md](official-example-input.md) §2/§5（`OF-04`、`Twist`/`Pose`/`Spawn`/`Kill`/`SetPen`/`RotateAbsolute` + `std_srvs/srv/Empty`） | 实际 Qt GUI 启动须在专用有显示会话中显式授权执行 |
| **PLAN-1011** | 真实工作流与 AutoUI 控制台 | `SD-01` + `SD-DATA` 通用载荷预算、传感器队列/QoS 模型、`AV`/`A2R` 异步事件订阅通道 | 当前无具体物理传感器；以常见示例与通用 `Image`/`PointCloud2` 样本流程验证，未来有了设备后再叠加设备配置 |
| **PLAN-1012** | Aunix 交付与联合终验 | §1.2 两级硬件矩阵（PC `x86_64` + 规划目标 `RK3588`/`RDK S100P` ARM64）、§4 Aunix 定位与未安装 ROS 2 依赖清单 | **必须在本计划之外独立实测**：(1) Aunix 上安装/打包 ROS 2 Humble 并跑通官方/Auto 示例；(2) RK3588 / S100P ARM64 实板编译与运行验证 |

---

## §7 `T-05` 整计划独立复审收据（A + C + B 全量）

- **复审范围**: `PLAN-1007` 全部 A 批（`T-A01..A08`）、C 批（`T-C00..C05`）与 B 批实施/输入/复审项（`T-B01..B06`），对照计划 §5/§7 全部 `AC`、`R06` 义务及设计健康检查；**明确保留 `T-B07` 与 `T-06` 为未合入闸门**。
- **冻结代码基线**: `plan-1007-dev` commit `6d8ad34fe577ae881fab42b938026c5e0993a81e`（`6d8ad34fe5`）。

### 7.1 只读审计实测结果（本轮复审直接运行）

| 审计项 | 命令 | 实测结果 |
|---|---|---|
| 代码零变动核查 | `git diff 6d8ad34fe5 -- crates/ experimental/` | 空输出（自冻结提交 `6d8ad34fe5` 起零代码变更） |
| 根与 ACE 工作区零 ROS2 依赖 | `rg -n "rclrs\|ros-env\|rosidl\|rmw" Cargo.toml experimental/ace/Cargo.toml` | `rg_exit=1`（0 匹配） |
| 规范目录零提前写入核查 | `Test-Path docs\specs\ros2-sdk`（worktree 与 master） | `wt_specs=False`, `master_specs=False` |
| Rust 代码格式核查 | `rustfmt --edition 2021 --check` 覆盖 4 份 1007 新增/Rustside 核心 `.rs` | `rustfmt_exit=0`（0 diff） |
| 调试打印与冲突标记扫描 | `rg -n "dbg!\|<<<<<<<\|>>>>>>>"` 覆盖 8 份 1007 `.rs`（`checked_files=8`） | `hygiene_rg_exit=1`（0 匹配） |

### 7.2 全量 Acceptance Criteria（`AC-A` / `AC-C` / `AC-DATA` / `AC-01..10`）逐项核对

| AC | 裁定 | 锚定提交 / 实测证据（不以勾选框代证） |
|---|---|---|
| `AC-A` (`T-A01..A08`) | **PASS** | `394af104d9`（`provider-feasibility.md` r2）：WSL/Humble、`rclrs 0.8.0`/`ros-env 0.3.0` 正负互操作、`use_sim_time` 启动期发现、ROSIDL 5 类 schema、Aunix NixOS 静态核查、官方包库存 |
| `AC-C` (`T-C00..C05`) | **PASS** | `c031c21cf8`..`22de3b29de`（C01-AV）、`5daf0c59f9`..`ff5b996c4a`（C01-A2R）、`4a8eeaf9e0`..`a9eebef192`（C03 View）、`9819a78c77`..`7096987ae7`（C02 OS 线程+有界队列）、`fe57584519`..`77db0cb9cf`（C04 Linux `dlopen`+Aunix VM 2/2）、`bf30501570`..`14c0a6d510`（C05 ROS2 Humble `3/3` + Windows `58/58` & `14/14`）；`ace-native` 维持具名 `ERR_UNSUPPORTED` |
| `AC-02` (`T-B01`/`T-B02`) | **PASS** | `6d8ad34fe5`（0 ACE 核心改动、`p1007_phase_b_linux_contract` 非 ignored 2/2 2.41s + live ROS2 Humble AV==A2R 17 行一致 `1/1` 4.72s） |
| `AC-08` / `AC-09` (`T-B05`/`T-B06`) | **PASS** | `f37a6af849`（[official-example-input.md](official-example-input.md) §§1–8：13 `dpkg` + 13 IDL SHA256 + `std_srvs/srv/Empty` + `T-B06` PASS） |
| `AC-01` / `AC-03` / `AC-04` / `AC-DATA` (`T-B03`/`T-B04`) | **PASS** | 本文档 §§1–6：冻结 2026-12-09 用户裁定（常见示例+通用传感器载荷、`x86_64` 已测 vs `aarch64` `RK3588`/`RDK S100P` `NOT_RUN` 两级矩阵、通用 `DP` 预算+`external_c_rmw_allocs=unknown`、Aunix 定位与 `1012` 实测交接、全量负控及 `1008–1019` 交接表） |
| `AC-05` (`T-05`) | **PASS** | 本 §7 独立复审完成，全部债务候选与合入阻塞门具名登记如下 |
| `AC-10` / `AC-06` (`T-B07`/`T-06`) | **PENDING MERGE GATE** | 按方案 A 暂缓合并：等待 `PLAN-1299` 先落主、`master` 脏工作区清理及设计 `76` 编号消歧后执行同源合入与 `docs/specs/ros2-sdk/*.md` 沉淀 |

### 7.3 遗漏、延后、债务候选与合入前置台账（Merge 时入 `KNOWN-DEBT-AND-RISKS.md`）

1. **`D-1007-08`**: 固定组准备步骤不构建 `ace-sqlite-provider`，相关 `sqlite` 用例在冻结配置下需显式补建后通过（沿 r16/r17 记账）。
2. **`D-1007-09`**: `ace-av` 全量固定组在高并发/负载下会触发 1800s 组级截止超时，重度 HTTP 用例会饥饿未到达，需分段/单独重放（沿 r16/r17 记账）。
3. **`D-1007-10`**: `ace-native` 对外部事件端口与 `platform.view`（`SYS973_KINDS`）诚实返回 `ERR_UNSUPPORTED`，Linux native/A2R 部分能力维持具名缺口（按 r8/r9/T-C03/T-C04 裁定保留）。
4. **`D-1007-11`**: 规划硬件 **RK3588 / RDK S100P**（`aarch64-unknown-linux-gnu`，`NOT_RUN`）交叉/实板验证，以及 **Aunix**（NixOS + Auto desktop）上安装 ROS 2 Humble 依赖并实跑官方/Auto 示例，明确延后并正式交接给 `PLAN-1012` / 后续真实设备硬件阶段；未在本计划中提前核销。
5. **`D-1007-12`（合入门前置清单，阻塞 `T-B07`/`T-06`）**:
   - `PLAN-1299`（`plan-1299-dev`, `e03842ced0`）须先完成合入 `master`，然后 `plan-1007-dev` 再对齐最新 `master` 重放冻结门禁（本分支此前仅合入旧头 `7c934ddd17`）；
   - `master` 上当前存在其他会话的 19 个已修改跟踪文件（含 `KNOWN-DEBT-AND-RISKS.md` 等）与 5 个未跟踪项，须清理/落稳后方可执行合入；
   - **设计文档 `76` 编号冲突**: `master` 未跟踪文件中已出现 `docs/design/76-ace-demand-driven-streaming-pipeline.md`，与本分支 `docs/design/76-ace-external-events-views-and-linux-provider.md` 同占 `76` 号，合入前须解决编号冲突。

### 7.4 最终复审结论

- **Verdict**: **`PASS (T-05 独立复审通过，状态可置 `reviewed` 22/24；待合入闸门 `T-B07`/`T-06`)`**。
