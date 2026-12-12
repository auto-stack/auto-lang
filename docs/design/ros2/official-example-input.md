# ROS 2 SDK 官方示例有限输入（PLAN-1007）

**已归档。** [1007](../../plans/archive/1007-ros2-sdk-platform-and-provider-contract.md) 于 2026-12-09 完成 24/24，实现 `cbdd0622fc`、规范 `98235ae3d2` 已合入。见[现行规范](../../specs/ros2-sdk/official-example-input.md)与[下游进度](../strategy/ros2-sdk-delivery-roadmap.md)。下文分支、路径及复审时的待办保留为历史记录。

- **创建日期**: `2026-12-09`
- **所属计划**: [1007-ros2-sdk-platform-and-provider-contract.md](../../plans/archive/1007-ros2-sdk-platform-and-provider-contract.md)
- **分支与提交锚点**:
  - worktree: `D:/autostack/.wt/lang-1007/auto-lang` (`plan-1007-dev`)
  - 冻结的 `T-B01/T-B02` 合同测试提交: `6d8ad34fe577ae881fab42b938026c5e0993a81e`（`6d8ad34fe5`）
  - T-B05/T-B06 原始提交为 `f37a6af849`。
- **边界声明**:
  1. 本文冻结官方样例的包与接口输入。真实业务负载、设备与部署验收由 1011 和 1012 承接。
  2. 本文档第 8 节的 `T-B06` 独立复审收据仅覆盖 `T-B01/T-B02/T-B05` 有限切片，**明确不冒充**整份 `PLAN-1007` 的最终 `T-05`（全量 R0 独立复审）或 `T-06`（全量交付合入与归档）。

---

## §1 实验平台、工具链与 13 个 Humble 包冻结清单

实机验证环境为 Windows 宿主下的 WSL `Ubuntu-22.04`（x86_64 glibc，ROS 2 Humble；非 musl）：

| 维度 | 冻结事实（实测 `dpkg -l` / native 探针） |
|---|---|
| OS / ABI | `Ubuntu 22.04`（`x86_64-unknown-linux-gnu`），`not(target_env = "musl")` |
| ROS 发行版与 RMW | ROS 2 Humble，`rmw_fastrtps_cpp`（`6.2.10-1jammy.20260724.002510`） |
| 核心 C 运行时 | `ros-humble-rcl`: `5.3.13-1jammy.20260724.003904` |
| Rust Provider 候选 | `rclrs 0.8.0` + `ros-env 0.3.0`（本地缓存与 WSL 实测；见 [provider-feasibility.md](provider-feasibility.md)） |
| 官方 C++ / Python 运行时包（演示对端） | `ros-humble-demo-nodes-cpp` (`0.20.9-1jammy.20260726.113819`), `ros-humble-demo-nodes-py` (`0.20.9-1jammy.20260724.024758`), `ros-humble-action-tutorials-cpp` (`0.20.9-1jammy.20260726.113924`), `ros-humble-action-tutorials-py` (`0.20.9-1jammy.20260724.024653`), `ros-humble-turtlesim` (`1.4.3-1jammy.20260726.121530`) |

### 1.1 13 个 Humble `dpkg` 包精确版本（实测冻结）

| Package | Exact Debian Version |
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

---

## §2 13 份官方 IDL 文件 SHA256 与类型身份闭环（含 `turtlesim/std_srvs` 消歧）

所有官方示例（Chatter/Talker-Listener、AddTwoInts、Fibonacci、Turtlesim、以及 R0 传感器数据基线 `Image`/`PointCloud2`）涉及的 `.idl` 输入及其在 `/opt/ros/humble/share/` 实测 `sha256sum` 如下：

| 接口标识符 | IDL 路径 (`/opt/ros/humble/share/...`) | SHA256 (`sha256sum`) | 说明 / 消歧 |
|---|---|---|---|
| `std_msgs/msg/String` | `std_msgs/msg/String.idl` | `2430b924c189af7ee015b5cde247eee82d61f71af51edd5eac6042d5222c4147` | 注：早期 `provider-feasibility.md` §8 摘要笔误写为 `2431b9...`，以本实测全文 `2430b9...` 为准 |
| `example_interfaces/srv/AddTwoInts` | `example_interfaces/srv/AddTwoInts.idl` | `a201054fdd22d14d598504c4cec8859b5bd4e1813cb39feea4b720d54ff71783` | `demo_nodes_*` 服务契约 |
| `example_interfaces/action/Fibonacci` | `example_interfaces/action/Fibonacci.idl` | `a6f78e1ff7e74f31307994eb23f8b7dbb40b3b26140a782190b213be3f5dbf6a` | feedback 字段为 **`sequence`**；与下方同名 Action 严格区分 |
| `action_tutorials_interfaces/action/Fibonacci` | `action_tutorials_interfaces/action/Fibonacci.idl` | `316f02af5a368529569af8126264f5826b9e63fb8addc23024d09e85756d565d` | feedback 字段为 **`partial_sequence`**（独立类型身份） |
| `geometry_msgs/msg/Twist` | `geometry_msgs/msg/Twist.idl` | `1fa72476e735f2b46969b94a0817dda1be4e323367177b959c960948632f7b21` | `turtle1/cmd_vel` |
| `turtlesim/msg/Pose` | `turtlesim/msg/Pose.idl` | `119f8486459ecd665282983ed2bcfdb1913c8e56a0e72e6dd689d38f53463a98` | `turtle1/pose` |
| `turtlesim/srv/Spawn` | `turtlesim/srv/Spawn.idl` | `2d5a9b2e7865d858a8d2f1b783263c1a892a4f6c6098f6a8abd970113153a80f` | `/spawn` |
| `turtlesim/srv/Kill` | `turtlesim/srv/Kill.idl` | `a0212cd62664f378877ab0eeee800ac99c13b267abeea3428c069ae131f350dc` | `/kill` |
| `turtlesim/srv/SetPen` | `turtlesim/srv/SetPen.idl` | `8dd9c9132941b61b5b63d2c3294e8d868824476d40d9f93f132ede22e05be451` | `/turtle1/set_pen` |
| `turtlesim/action/RotateAbsolute` | `turtlesim/action/RotateAbsolute.idl` | `7190b64cef884832d23386d9739288442f69f64fac989c3668f836041c359680` | `/turtle1/rotate_absolute` |
| `std_srvs/srv/Empty` | `std_srvs/srv/Empty.idl` | `00b2ceb71e6830cdaeea7ac84095ecdb7570d2225012bde2f577b3c89194c4bd` | `turtlesim` 的 `/clear` 与 `/reset` 均使用该类型 |
| `sensor_msgs/msg/Image` | `sensor_msgs/msg/Image.idl` | `dde7d9be35042ee8f700a4504650a5ed604b0842bd19b4c4e99359389f29e081` | 数据路径零额外拷贝计量样本（T-C05 / T-B02） |
| `sensor_msgs/msg/PointCloud2` | `sensor_msgs/msg/PointCloud2.idl` | `460adce566a99db3c6ff164ff84fd41e9cc63639a3a9b9b8b6503823c0730fab` | R0 点云载荷（A07/A08 基线） |

### 2.1 `turtlesim` 服务类型闭环（消除 `T-A07` 原疑点）

核查 `/opt/ros/humble/share/turtlesim/package.xml`（包含 `<depend>std_srvs</depend>`）以及 `/opt/ros/humble/lib/turtlesim/turtlesim_node` 的导入符号，确认不存在单独的 `turtlesim/srv/Reset`：`/clear` 与 `/reset` 均使用 `std_srvs/srv/Empty`。完整最小消息闭合包含上述 13 份 IDL。

---

## §3 公共 SDK 仓边界与 ACE 正式上游来源

### 3.1 SDK 仓库与核心边界（`57-auto-ros2-sdk.md` / `OF-01..05`）

- **独立兄弟仓库**　`D:/autostack/auto-ros2`，1008 建仓，1009 与 1010 已交付运行时及工程入口。
- **核心边界红线**:
  1. 任何 ROS2 运行时依赖（如 `rclrs`、`rmw`、`ros-env`）**不得进入** `auto-lang/Cargo.toml` 或 `experimental/ace/Cargo.toml`。
  2. ACE 语言/运行时/后端核心（`crates/**`、`experimental/ace/crates/{core,av-core,a2x-rust,foreign-contract}`）**保持零修改**；ROS2 能力通过显式 `auto` `foreign` 模块（如 `foreign mod ros2 { provider = "ros2_humble" ... }`）经 `ace-abi` 插件化装载契约（dlopen / cross-thread provider stub / readonly `view.bytes`）接入。
  3. 规范统一落在 [ros2-sdk](../../specs/ros2-sdk/project.md)。

### 3.2 已落地 ACE 上游来源（来自 `D:/autostack/auto-lang` `master`）

| 里程碑 / 计划 | Commit SHA / Tag | 提供的正式能力 |
|---|---|---|
| `M1` 官方外部边界底座 | tag `v0.6-ACE-M1` (`b923362f47`) | 外部事件端口、生命周期与外来对象句柄基本面 |
| `M2` 阶段里程碑 | tag `v0.6-ACE-M2` (`58a1046b52`) | 阶段 ABI / bridge 合入基线 |
| `PLAN-967` | `d9439e32af` | 原生/外部工具链与接口契约上游 |
| `PLAN-968` | `2fe30f52f1` | AV 端正式执行/观测切片 |
| `PLAN-969` | `6fd48b4f1c` | A2R 后端调度与编译产出正式切片 |
| `PLAN-978` | `b8f80afcf` | 双端语义一致性与 ABI 接缝切片 |
| `PLAN-1007 Phase C` | 见 `plan-1007-dev` (`14c0a6d510`) | `T-C00..T-C05`：外部事件取消/代次安全（C01）、只读视图切片借用（C02）、Linux ELF `dlopen` 准入与 cross-thread 回调（C03）、`ros2_humble` ABI 与服务往返 + 零额外拷贝计量（C04/C05）。该分支锚点用于回溯，交付见 1007 归档。 |

---

## §4 公共 API 形态、数据路径合同（`DP-01..08`）、QoS 与拒绝矩阵

以下为 1007 的 ABI 验证接缝。应用使用 [1009 的公开端点](../../specs/ros2-sdk/runtime-and-task-semantics.md)与 [1010 的工程入口](../../specs/ros2-sdk/ace-tooling-and-packaging.md)。

### 4.1 最小 `foreign mod` 公共契约形态（`T-B01` / `T-B02`）

- 资源声明需显式提供：
  - `node_new(cstr) -> EventPort`、`node_destroy(EventPort) -> I32`
  - `sub_new(EventPort, cstr) -> EventPort`、`sub_take(EventPort) -> EventView`（事件视图载荷 + `drop_wait` / `release_view` 回调释回）
  - `pub_new(EventPort, cstr) -> EventPort`、`pub_send_view(EventPort, ViewText) -> I32`
  - 辅助属性（仅用于验证视图语义，不要求运行时写入 `bytes`）
- **A2R 特定约束（实测冻结）**:
  1. 当 `decl.provider != "f0_text"`（例如 `"ros2_humble"`）时，`ace-a2x-rust` 不生成 `#[link]`，转而通过 `ViewSchedOps` / 宿主事件表派发；因此 `Event` / `EventUnit` / `EventView` 要求调度视图提供 `has_sched_ops()`。
  2. 只读视图字节 `view.bytes` 遵循 `DP-01..08` 只读借用与回调释放约定，禁止在 `await` 返回后跨越生命周期悬垂持有。

### 4.2 数据路径零额外拷贝与外部计量口径（`DP-01..08`）

- **实测双端一致指标 (`T-B02` & `T-C05`)**:
  - `64 KiB` 与 `1 MiB` `sensor_msgs/msg/Image` 载荷发布与接收：`provider_64k_large=0`、`provider_1m_large=0`、`host_large=0`、`live_after=0`。
  - 负对照（`neg_prov_copy` 与 `neg_host_materialize`）：均精确检出 `large=1, bytes=1048576`。
  - **严格诚实口径**: Rust 分配器之外的外部 C / `rcl` / `rmw_fastrtps_cpp` 内部分配必须明确报告为 **`external_c_rmw_allocs=unknown`**，严禁将其计为 `0`。

### 4.3 `use_sim_time` 启动期参数与 QoS / 负例拒绝矩阵

- **`use_sim_time` 边界**: 按 ROS 2 设计与实测探针（见 `provider-feasibility.md` §4），`use_sim_time` 为节点启动/声明期参数，**不是**运行时每帧切换开关；运行中动态篡改参数不改变已有 clock 源合同。
- **确定性拒绝码（AV == A2R 双端一致）**:
  - **缺失对象 / 不兼容 QoS / 无效视图句柄**: 在 `sub_take` / 发送边界统一返回确定性负错误码 `-110`（不触发 panic、不泄漏句柄、`live_after=0`），在 `AV` 与 `A2R` 上产出完全一致的输出序列（实测 17 行输出逐字一致）。
  - **非法 ELF / musl / 错架构 / 篡改符号表**: 在加载准入层直接拒绝，不进入 `dlopen`。

---

## §5 官方示例有限输入目标表与样本预算（`OF-01..05` / `TS-01..05`）

2026-12-13 按 [Design 57 §11](../57-auto-ros2-sdk.md#11-官方示例首组合同) 和 1018/1019 对齐编号。原表将 turtlesim 放在 OF-04、参数放在 OF-05。下表采用消费者计划的编号，§1–2 的包版本与 IDL 摘要不变。

| 示例 / 任务族 | 冻结依赖包与 IDL | 验证目标与双端要求 |
|---|---|---|
| `OF-01` Talker / Listener | `std_msgs/msg/String` (`2430b9...`) + `demo_nodes_cpp/py` | Auto 发布 <-> 官方 C++/Py 订阅，以及反向订阅；优雅 Ctrl-C / cancel 收尾，无僵尸进程 |
| `OF-02` AddTwoInts Service | `example_interfaces/srv/AddTwoInts` (`a20105...`) | Auto Client <-> 官方 C++ Server，及 Auto Server <-> 官方 Client；超时与缺失服务负例 |
| `OF-03` Fibonacci Action | `example_interfaces/action/Fibonacci` (`a6f78e...`) vs `action_tutorials_interfaces/action/Fibonacci` (`316f02...`) | 严格区分两个同名 Action IDL；覆盖目标受理、连续 feedback 流、结果、cancel 与拒绝 |
| `OF-04` 参数与实例 | 原生参数服务、CLI、graph、namespace 与 remap | 两实例隔离，核 get/set、错类型拒绝、关闭。保留 timer 与 ROS time 回归，use_sim_time 仅启动时设置 |
| `OF-05` 工程与教程 | 1010 公开 SDK、colcon、ros2 run/launch | 新工程重建，两端实际运行，缺包、错类型支持和子进程异常明确失败 |
| `TS-01..05` turtlesim | Twist、Pose、Spawn、Kill、SetPen、Empty、RotateAbsolute | 运动、服务、动作与取消、实例恢复、教程。/clear 与 /reset 共用 Empty，Qt 走查单列 |

两组都要核静态类型、正反例、AV/A2R 同源输出及退出零残留（`NO_STRAY_ROS_PROCS`）。1018 还要核官方 `examples_rclpy_minimal_action_server`、`examples_rclpy_minimal_action_client` 和 `client_cancel` 入口的实际版本或源码提交。§1 的包清单没有列出这两个 examples 包，不能由 action_tutorials 的安装记录推导其可用性。

## §6 T-B05 时点的待办（历史）

以下为有限输入审查时的记录。1007 后续已按通用样本和两级平台完成复审归档。生产工作负载和实板验收继续按 1011/1012 执行。

1. **真实业务与传感器输入（`T-A02` / `T-B03` 阻塞分母）**:
   - 真实机器人/传感器的具体型号、话题树、频率与载荷规格（当前仅用 `64 KiB` / `1 MiB` `Image` 与 `PointCloud2` 作为 R0 代表样本）；
   - 目标系统架构（如真实工控机/嵌入式 ARM64 或实时核调度配置）；
   - 真实生产级 CPU/内存/延迟预算与硬实时/丢包容忍门槛；
   - **Autonix** 平台对接与端到端实车/实物终验条件（`T-B04`）。
2. **`T-05` / `T-06`**: 整份 `PLAN-1007` 的全量独立复审与最终归档仍完全未完成。
3. **`PLAN-1299` 对齐**: `master` 上 `PLAN-1299` 有后续提交尚未合入 `plan-1007-dev`，须在 `T-B07` 合入前协调对齐。

---

## §7 `T-B01` 与 `T-B02` 实证摘要（Linux Humble + Windows 复核）

| 检查项目 | 命令 / 目标 | 实测结果（最新编辑后重放） |
|---|---|---|
| WSL Linux non-ignored 契约 & AV/A2R 同源一致性 | `cargo test -p ace-abi --test p1007_phase_b_linux_contract` (Ubuntu 22.04) | **2 passed; 0 failed; 1 ignored** (`phase_b01_...` + `phase_b02_linux_av_and_a2r_dual_backend_parity`, 2.41s, 0 warnings in `ace-abi`) |
| WSL Linux Live ROS2 Humble AV/A2R 双端一致 + 零拷贝 + 负例 | `cargo test -p ace-abi --test p1007_phase_b_linux_contract -- --ignored --nocapture` | **1 passed; 0 failed; 2 filtered out** (4.72s): `T-B02 ROS2 DUAL-BACKEND PARITY PASS: AV == A2R (17 lines, 64KiB/1MiB large_allocs=0, live_after=0, absent/QoS=-110 on both)` |
| WSL Linux T-C05 ROS2 Provider 回归 | `cargo test -p ace-abi --test p1007_ros2_provider -- --ignored --nocapture` | **3 passed; 0 failed** (3.25s): `provider_64k_large=0 provider_1m_large=0 host_large=0; neg_prov_copy large=1 bytes=1048576; neg_host_materialize large=1 bytes=1048576; external_c_rmw_allocs=unknown` |
| WSL ROS 进程残留核查 | `ps -eo pid,args` 过滤 `/opt/ros` / `demo_nodes` 等 | `NO_STRAY_ROS_PROCS` |
| Windows `ace-abi` 单元测试 | `cargo test -j 2 -p ace-abi --lib` (`experimental/ace`) | **58 passed; 0 failed** (3.16s) |
| Windows `ace-abi` 事件回归 | `cargo test -j 2 -p ace-abi --test conformance p1007_event` | **14 passed; 0 failed** (3.81s; 291 filtered out) |
| 格式化检查 | `rustfmt --edition 2021 --check experimental/ace/crates/abi/tests/p1007_phase_b_linux_contract.rs` | exit 0 (0 diff) |

---

## §8 `T-B06` 阶段独立复审收据（仅限 `T-B01` / `T-B02` / `T-B05` 有限切片）

- **复审对象**:
  - 代码切片: commit `6d8ad34fe577ae881fab42b938026c5e0993a81e`（`experimental/ace/crates/abi/Cargo.toml` + `experimental/ace/crates/abi/tests/p1007_phase_b_linux_contract.rs`）
  - 文档切片: 本文档 [official-example-input.md](official-example-input.md) 及 [00-intro.md](../00-intro.md) 索引行
- **逐项审计核对**:
  1. **ACE 核心零侵入核查**: 核对 `git diff 14c0a6d510..6d8ad34fe5 --stat`，仅修改 `experimental/ace/crates/abi/Cargo.toml`（+4 行注册新测试 target）及新增 `tests/p1007_phase_b_linux_contract.rs`（829 行）；`crates/**`、`experimental/ace/crates/{core,av-core,a2x-rust,foreign-contract}` 均为 **0 修改**；`auto-lang/Cargo.toml` 与 `experimental/ace/Cargo.toml` 均为 **0 ROS2 依赖注入**。
  2. **规范路径红线核查**: 确认 `master` 与 `plan-1007-dev` 均未新建 `docs/specs/ros2-sdk/*.md`，有限输入按 `SD-02` 暂存于 `docs/design/ros2/official-example-input.md`。
  3. **实测来源与 IDL 精确度核查**: 13 个 Humble `dpkg` 版本号与 13 份 `.idl` `sha256sum` 均在 WSL 实机直接读取；明确更正 `std_msgs/msg/String.idl` 原摘要笔误（`2431b9...` -> `2430b9...`）；明确消歧 `example_interfaces/action/Fibonacci` 与 `action_tutorials_interfaces/action/Fibonacci`；明确闭环 `turtlesim` `/clear` `/reset` 为 `std_srvs/srv/Empty`。
  4. **编译器警告与格式核查**: `p1007_phase_b_linux_contract.rs` 在最终编辑后重编译为 **0 warning**，并通过 `rustfmt --edition 2021 --check`（0 diff）；全套测试均在最终编辑后重跑通过且零僵尸 ROS 进程。
  5. **未决分母与诚实口径核查**: 明确保留 `external_c_rmw_allocs=unknown` 诚实口径，未将 C/RMW 内部分配宣称为 0；明确保留 `T-B03` / `T-B04`（真实设备/传感器/预算/Autonix）、`T-B07` 与整计划 `T-05` / `T-06` 为未完成状态。
- **复审结论**: **PASS (阶段切片 `T-B01` / `T-B02` / `T-B05`)** — 准许进入 `T-B07` 合入审批门（须由用户显式授权合入并先对齐 `PLAN-1299`）；**不代替** `T-05` 整计划最终独立复审。
