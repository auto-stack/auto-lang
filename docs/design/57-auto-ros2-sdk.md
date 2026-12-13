# Design 57：面向实际工作的 Auto ROS2 SDK

**2026-12-13 · 初步 SDK 和类型化端点已交付，v0.6 专项尚未签收。** 在 Ubuntu 22.04 x86_64 的 ROS 2 Humble 环境中，同一份普通 Auto 源码可以作为节点运行，经 AV 开发和 A2R 编译，再用 colcon 安装。当前可调用的类型见 §2。官方示例、真实业务和发行环境按[专项路线](strategy/ros2-sdk-delivery-roadmap.md)分别验收。

[已交付接口与限制](../specs/ros2-sdk/project.md)记录实现事实。本文保留 v0.6 的完整验收要求。早期 bridge 和 C 绑定方案见[生态策略](strategy/ros2-ecosystem-strategy.md)。

## 1. 目标与版本身份

Auto 成为机器人应用开发语言：消费已有 ROS2 驱动、导航、机械臂及感知节点，用普通 Auto 模块编写消息处理、设备/业务集成、异步任务与操作界面。首版交付 SDK、工程工具、文档和真实工作应用，不以双方 mock、单个桥接 demo 或手写内置消息作为完成。

v0.6 本专项完成谓词：§3 的 R06-01..12 全部通过，绑定同一 SDK/源码/依赖候选；一个已冻结真实工作任务、AutoUI 控制台和 Autonix 安装运行完成独立复审。缺设备、预算、依赖或证据时保持 pending，不自动降为 bridge 发布。既有 ACE/AGE/Linux 各自总门保留，ROS2 收据不能代替它们，反之亦然。不新增日期承诺。

非目标：重写 DDS/RMW、导航/SLAM/感知算法、高频硬实时控制、完整机器人操作系统、任意 C++ 插件导入、完整 RViz/Gazebo 替代、所有 ROS 版本/架构/中间件排列、micro-ROS。调用现有算法 Action/Service 属本版允许的工作流，不等于开发算法。

## 2. 现状、来源与未决事实

初步 SDK 基线为兄弟仓 `auto-ros2` 的 `742ac11` 及其语言仓[同版规范](../specs/ros2-sdk/ace-tooling-and-packaging.md)。第二阶段采用 SDK `a3931e3` 的工程选型和生成入口，应用接入见[工程规范](../specs/ros2-sdk/ace-tooling-and-packaging.md)。前 3 行记录 v1，后 7 行记录 v2。

| 层次 | 当前能力与依据 | 使用限制 |
|---|---|---|
| 接口生成 | [1008](../plans/archive/1008-ros2-sdk-interface-generation.md) 的 `auto_ros2.schema` 从 overlay 生成 `schema.json`、`interfaces.at`、`bindings.rs`。验证集含 13 项冻结 IDL、Imu 与项目自定义 Sample、Scale、Measure | 接口声明只确定字段和类型身份。CDR、原生布局和 Auto 值各有验证入口。16 位整数在 Auto 聚合中以 RosI16/RosU16 表示 |
| 节点和端点 | [1009](../plans/archive/1009-ros2-sdk-runtime-and-task-semantics.md) 的 Rust Session 可按原生类型创建端点。普通 Auto 通过 `provider/runtime.rs` 调用已适配的 Image、PointCloud2、Sample、Scale、AddTwoInts、Measure | v1 端点按类型显式分派。v2 已验证 String 和两种 Fibonacci，Pose 互操作归 1019。v1 provider 编译时引用 `lab_interfaces` |
| 运行与安装 | [1010](../plans/archive/1010-ros2-sdk-ace-dual-backend-and-tooling.md) 的 `tools/build-runtime` 预构建宿主与 provider。ament 工程调用 `AutoRos2.cmake`，按同一源码安装 `*_av` 和 `*_a2r`。两端均已从搬迁后的包运行 | 仍需匹配的 ROS 和接口 overlay、Python/ament、系统库。安装样例 `auto_lab` 使用项目夹具。真实业务、独立官方教程和目标设备分开验收 |
| 工程选型 | [1339](../plans/archive/1339-ros2-sdk-project-bindings.md) 在 SDK `e864f56` 增加工程锁、生成的消息端点工厂、双端安装和失败回滚。已在无 lab_interfaces 的工程观察 String 发布端 | v2 此阶段仅验创建与关闭，收发和复合字段见后续交付 |
| 类型化 Topic | [1340](../plans/archive/1340-ros2-sdk-typed-topics.md) 在 SDK `84ca3fb` 增加生成的发布与异步接收，String 双端独立对端、标量与文本同记录、取消及持有关闭已验 | 复杂字段、服务、动作和大载荷的独立证据见 B3–B6 |
| 普通记录与集合 | [1341](../plans/archive/1341-ros2-sdk-record-conversion.md) 在 SDK `d4f52a2` 加入递归默认值与分块读写。原生对照验证嵌套消息、UTF-8 列表、定长与有界序列、累计 65,536 项和会话共享 64 MiB | 声明为视图的字段仍拒绝普通读写。Service、Action、载荷和仓外新包按 B4–B7 分验 |
| 类型化 Service | [1342](../plans/archive/1342-ros2-sdk-typed-services.md) 在 SDK `621be05` 接入普通 Request 和 Response。每服务 4 个准入任务，过载撤下服务，遗弃后清空应答权，独立对端复核同名重启 | 本地提交仅确认执行器领取。释放语义限定 rclrs 0.8.0 BasicExecutor。Action 和视图见 B5、B6 |
| 类型化 Action | [1343](../plans/archive/1343-ros2-sdk-typed-actions.md) 在 SDK `f9a34b6` 交付两包 Fibonacci 双向角色，按 UUID 验证反馈、取消与终态。SDK 反馈队列每目标 4 条，终态独立 | 原生上游队列不计入 4 条。生成服务端单目标，忙拒新，执行时接受取消。取消拒绝由独立对端验证 |
| 生成端点的载荷 | [1344](../plans/archive/1344-ros2-sdk-payload-ownership.md) 在 SDK `e9c8294` 验证六角色的嵌套视图、外层持有、转移与释放。图像和点云共享、强制回退、再复制累计 0/1/2 次 | 达到阈值的定长内联数组和重复记录内部的视图按路径拒绝。仅计 SDK 额外深复制，C/RMW/DDS 内部分配未知 |
| 仓外接口 | [1345](../plans/archive/1345-ros2-sdk-external-interfaces.md) 冻结 SDK `a3931e3` 后新建接口包，两版均经搬迁后在 AV/A2R 跑通六种角色各 12/12。锁变更、混装及类型支持遮蔽均能拒绝 | 使用自有 rclpy 对端。官方节点与完整教程留给 1018 |

**调用边界。** Auto 的 `ros_integer` 声明整数参数，`ros_get` 取得值句柄，参数修改已通过原生服务验证。`use_sim_time` 仅在启动时配置。旧版 Topic 标志选择可靠性和持久性，默认深度为 3。v2 生成端点还提供可配置深度。读取服务结果应先核事件返回的句柄，再读取 i64 值，避免把合法负值当作错误码。

### 来源与历史调研

- [全局总览](../specs/overview.md)为取材入口，部分路径/旧引擎状态是历史快照，不作 ACE M2 完成证书。
- [平台与provider规范](../specs/ros2-sdk/platform-and-provider.md)记录1007已交Linux glibc装载、事件端口和只读缓冲视图，以及Humble上的AV/A2R适用范围。
- [M2 分母](../specs/ace-migration/m2-denominator.md)、[Design56](56-ace-m2-ffi-and-native-stdlib.md)、[M2 路线](strategy/ace-m2-delivery-roadmap.md)分别定义已冻结义务、目标 FFI/库与依赖；本专项消费通用成果，不替 967/968/978 等实现其原职责。
- [1007 归档](../plans/archive/1007-ros2-sdk-platform-and-provider-contract.md)中的 `crates/abi/rustside/ros2_humble.rs` 和 `p1007_phase_b_linux_contract.rs` 为 ACE 底座回归。应用从独立 SDK 的 README.md、runtime.md 与 fixtures/auto_lab 入手。
- AGE 来源为[两阶段路线](../../../auto-ui/docs/design/autographics/age-three-milestones-and-ace-m2.md)，UI 与图形职责仍归 auto-ui；不得把 M1 旧 VM 内容包充 ACE ROS2 应用。
- Linux 权威为 [Autonix ROADMAP](https://github.com/auto-stack/auto-os-distro/blob/main/ROADMAP.md)。通过已连接 GitHub 只读取得 `ROADMAP.md` blob `808985be33acfdb017356026a58309c9bbbac0ab`：NixOS＋COSMIC、M1–M4、首基线 x86_64/VMware/UEFI/NAT；不是 Ubuntu 衍生发行版。没有据此核验其 ISO/设备或后续阶段完成。

下表为 2026-11-12 的选型调研。已采用的 ROS 版本、平台和运行配置见 §6。

| 来源 | 有限结论 / 设计影响 |
|---|---|
| [ROS2 发行表](https://raw.githubusercontent.com/ros2/ros2_documentation/rolling/source/Releases.rst) | Jazzy 到 2029-05、Lyrical 到 2031-05；首版已锁定 Humble，不承诺跨发行互通 |
| [Jazzy 安装](https://raw.githubusercontent.com/ros2/ros2_documentation/jazzy/source/Installation/Ubuntu-Install-Debs.rst)、[Lyrical 平台](https://raw.githubusercontent.com/ros2/ros2_documentation/rolling/source/Releases/lyrical/supported-platforms.rst) | 候选参考环境是 Ubuntu24.04/Jazzy 或 Ubuntu26.04/Lyrical；不能由此推导 NixOS 原生安装可用 |
| [rclrs README](https://raw.githubusercontent.com/ros2-rust/ros2_rust/main/README.md) | 已列 Topic/Service/Action/参数/时间；项目仍声明无稳定保证。只据此列为首选探针对象，不宣称 Auto 可直接使用 |
| [客户端层](https://raw.githubusercontent.com/ros2/ros2_documentation/jazzy/source/Concepts/Basic/About-Client-Libraries.rst)、[executor](https://raw.githubusercontent.com/ros2/ros2_documentation/jazzy/source/Concepts/Intermediate/About-Executors.rst) | rcl 绑定外仍需类型生成、执行模型、参数与资源合同 |
| [QoS](https://raw.githubusercontent.com/ros2/ros2_documentation/jazzy/source/Concepts/Intermediate/About-Quality-of-Service-Settings.rst)、[Action](https://raw.githubusercontent.com/ros2/ros2_documentation/jazzy/source/Concepts/Basic/About-Actions.rst) | 匹配和目标状态必须保真；Auto 超时/取消不能隐式替代远端结果 |

按1007的12月9日裁定，首阶段以基础ROS支持、常见官方例子和通用传感器载荷为主，暂不接物理传感器。设备目标、部署和通用预算见已交平台规范，13份锁定IDL见[官方示例输入](../specs/ros2-sdk/official-example-input.md)。

## 3. v0.6 必做矩阵

以下为全专项唯一验收分母；各 Plan 的 AC 引用这些 ID。1007 只能细化平台/样本/数值预算，不能删 required 行。类型、版本和资源限制必须先声明，再实现/验证。

| ID | required 范围 | 可观察验收 | owner |
|---|---|---|---|
| R06-01 | 一套明确版本的 Auto SDK/API、宿主 provider、ROS/OS/arch/RMW 及工具链矩阵 | 可查询支持/拒绝项；锁定依赖和重建输入；缺 provider、错 ABI/类型/版本在使用前命名拒绝 | 1007、1010 |
| R06-02 | `.msg/.srv/.action` 与 ROSIDL 解析模型衔接；标准及项目自定义接口包 | 数值宽度/符号、bool、float32/64、UTF-8 string（含有界形态）、固定数组、有界/无界 sequence、嵌套消息、常量/默认值和包依赖双向保真；超界/未知类型明确拒绝；wstring/额外 IDL 构造先列拒绝集 | 1008 |
| R06-03 | context/node、名称/namespace/remap、ROS 日志、graph 查询、幂等 close | 两节点不串状态，关闭释放资源；原生 CLI 可发现节点/端点；错误/回调不冒成功 | 1009 |
| R06-04 | Topic 双向 pub/sub；有界队列与 QoS | reliable/best_effort、keep_last/depth、volatile/transient_local 和 default/sensor_data profile 实测；晚加入/不匹配有可观察结果，溢出可诊断 | 1009 |
| R06-05 | Service 客户端/服务端，异步完成及本地超时 | 与真实 C++/Python 对端双向；超时后晚响应不串请求，不将请求自动重发成重复领域效果 | 1009 |
| R06-06 | Action 客户端及基础服务端 | goal ID、拒绝、反馈、成功/失败/取消终态；取消拒绝和完成竞争；超时保留结果未知，不声称远端停止 | 1009 |
| R06-07 | 参数声明/get/set/校验、YAML 启动配置、参数事件；timer/system/ROS time/use_sim_time | 原生参数工具交互；无效参数不生效；仿真时钟暂停、前后跳变不混淆单调 deadline | 1009 |
| R06-08 | 同源 ACE AV 开发＋新 A2R 独立发布，公共 SDK 行为一致 | 同接口/业务/反例两端实际运行；无旧 AutoVM/A2X fallback，无仅 emit/编译冒运行；关闭后无旧回调进入新 session | 1010 |
| R06-09 | 包/工具闭环 | package.xml/ament 索引、colcon 构建/install、ros2 run/launch、remap/YAML、rosbag2 录放及 RViz2 原工具互通；干净消费者无源码树路径依赖 | 1010 |
| R06-10 | 一个冻结的真实业务＋AutoUI 工作控制台 | 状态→提交→反馈→取消/失败恢复→记录回放贯通；使用既有真实设备/业务节点，不能仅用 SDK 作者的 mock；UI 不阻塞、不重复提交 | 1011 |
| R06-11 | Autonix 上可安装、运行、升级和恢复的机器人开发/运行 profile | 真实安装环境的依赖、网络发现、目标设备权限、GUI与CLI、更新/回退实际核验；Ubuntu通过不代此项，VM/NAT不代真实设备跨机路径 | 1012 |
| R06-12 | 性能/资源与可维护交付 | 按§12 DP-01..08冻结数据路径/负载/阈值后测复制/分配/编码账及latency/throughput/loss/CPU/RSS、长时运行/重连/close；文档、示例、来源、独立复审与发布矩阵一致；所有 required 非 pending | 1007 定预算、各实现包测、1012 汇总 |

QoS deadline/lifespan/liveliness、keep_all 等超出首版保证的策略必须明确报不支持，或在 1007 冻结为所选业务的必需项并由 1009 承接；禁止静默替换。float NaN/Inf/-0 的接受与保真规则按原生类型与选定 codec 在 1008 冻结，JSON 不作为二进制/宽整数通用传输层。无界 sequence 表示类型形态受支持，不承诺无限内存；消息字节、元素数、队列及资源上限由 1007 定量冻结，超限与类型错误分开。

## 4. 架构与职责

### 4.1 公共源码与两个入口

主路径为普通 Auto 业务模块 → Auto ROS2 SDK → 受检 Foreign/宿主合同 → ROS2 client/provider → rcl/RMW → 原生 ROS2 节点。开发 AV、发布 A2R 共享类型、错误、资源和权限合同。AV 由 ros-host 在 ACE 调度器上求值。A2R 在构建时经 ace-a2x-rust 生成并编译原生程序，运行时两端共用同一个 provider。

系统路径：AutoOS client → 已批准系统通信合同 → ROS2 adapter → 同一 SDK/provider。只为需要暴露的能力建立映射；普通 Auto ROS2 节点不强制绕 broker。原“先通信框架再机器人算法”继续约束系统集成与新算法工作，不再把完整 AutoOS F0–F2 当作所有 SDK 包的总开工前置。系统 adapter 本版为可选扩展；R06-10 可由应用进程直接消费 SDK 完成。

### 4.2 provider 选择

首版沿1007已交Humble `rclrs 0.8.0` 与受检Rust/C ABI shim。1009在这个接口上交公共Topic、Service、Action、参数、ROS time和资源合同。rclpy与官方C++节点作为独立对端，SDK业务走公开Auto接口。tf2按工作流实际需求推进。

复用 967 自动 binding/受检 manifest/shim，不用 ROS 专用数字 native ID 绕通用 FFI；ROS 对象以 opaque handle＋generation＋owner context 进入资源合同，Rust 私有布局/trait object/指针不暴露为 Auto 值。A2R 可以消费合同等价的直接 crate adapter，但须与 AV 路径对拍，不声称实现 ABI 天然相同。

### 4.3 代码与仓库边界

1007冻结独立产品仓 `D:/autostack/auto-ros2`，1008 已建仓并交付接口生成。ROS API、provider产品化、ROSIDL生成与工程工具归该仓，ROS依赖留在该仓。语言Plan协调接口和阶段，跨仓写面开工前确认同组路径、owner、当地Plan与门禁。

| owner | 拥有 | 不由本专项重复承担 |
|---|---|---|
| auto-lang/ACE | 公共绑定/Foreign/资源/调度/错误/目标与构建能力 | DDS、自制 ROS executor 语义或应用算法 |
| SDK owner（1007 冻结） | ROS API、接口生成与类型映射、provider、教程/样例、ROS 工程 adapter | 新语言引擎/另一套标准库 |
| auto-ui / 应用 owner | AutoUI 组件、UI线程/会话接口；工作控制台业务 | 把 ROS 加成所有 UI 应用的依赖 |
| AGE / 图形 owner | 已有图形能力和可选机器人可视化 adapter | 首版重新实现 RViz 或仿真器 |
| auto-os-distro | Nix/profile/镜像/容器装配、网络设备权限、安装升级回退 | SDK 内重写 Nix 或自行更换发行底座 |
| auto-os | 需要时实现系统通信与授权 adapter | 直接 SDK 的必经 broker |

## 5. 关键运行语义

| 规则 | producer → consumer / owner | 不变量与异常结果 |
|---|---|---|
| 类型身份 | ROSIDL/interface package → 1008 生成类型 → provider/AV/A2R | 包名/类型名、接口内容 hash、依赖闭包、目标及 generator 版本参与缓存；ABI 错配不因同名被接受；反序列化前校验长度与资源上限 |
| executor 交接 | 原生 executor → 1009 有界事件入口 → ACE task / UI dispatcher | 原生回调不在未知线程重入 AV；UI只在所属线程修改。明确服务响应/future唤醒机制，不能把阻塞等待写成异步；并发、重入和有序保证逐项声明，不承诺跨 publisher 全局顺序 |
| close / session | context/node/endpoint → owner generation → executor join/drop | 停接收→取消/排空策略→join→释放；超时返回关闭未完成而非成功。双close安全、旧handle拒绝；首版热更允许显式停止重建，禁止暗中重复订阅/重发目标 |
| Service | request ID → response matcher → task | deadline 到达只结束本地等待；远端效果可能已发生；迟响应不匹配新请求。不承诺 exactly-once，不默认重试有副作用调用 |
| Action | goal ID → goal state → feedback/result/cancel | 发送取消、远端接受取消、终态 canceled 分开；断线/未知单列。基础 server 允许显式拒绝并发 goal，不声称自动实现抢占 |
| QoS/队列 | RMW profile → endpoint → ACE队列 | 匹配失败、deadline事件与本地溢出分开报告；不能因 DDS reliable 就声称 UI 消费无丢帧。控制结果不得被传感器最新帧淘汰策略覆盖 |
| 时间 | ROS clock / monotonic clock → timer/deadline | ROS时间可暂停/回跳；本地资源deadline使用单调时间。区分消息stamp、接收时间和clock域；回放无效时不继续发真实设备控制命令 |
| 大数据 | ROS buffer → bounded owned/borrowed buffer → consumer | 按§12专门适配ROS数据：元数据与载荷分开，有效owner下借用/转移缓冲区；不增加无必要的深复制/编码；不可借用路径只有显式计量的物化，不得默认JSON或逐元素动态值膨胀 |

系统 adapter 的 request/goal/receipt、取消和错误只做显式语义映射，不因同 transport、同 Zenoh 或同 Topic 名就宣称兼容。授权、版本与实例失效按原系统合同验证。

## 6. 平台、Linux 与设备合同

已验组合为 WSL Ubuntu 22.04 x86_64、Humble、`rmw_fastrtps_cpp`、`rclrs 0.8.0` 与 `ros-env 0.3.0`。1007–1010 的专项收据覆盖本机回环。其他 ROS 发行版、中间件、跨机网络和设备按实测登记。Windows 固定组继续排除 Linux/WSL。

Aunix（原 Autonix）须另交安装profile。1007在Aunix VM验证无ROS依赖provider的glibc `.so` 装载，1012负责补Humble运行依赖并实跑，核安装、网络/设备、更新和回退。若选隔离ROS userspace，宿主与容器依赖以受验闭包和进程边界接通。

远端 Ubuntu 机器人可作为真实工作拓扑的一部分，但“Autonix仅SSH启动远端程序”不满足 R06-11。Autonix 必须具备受验的本地开发/运行/操作入口、版本身份和恢复路径；设备侧/工作站侧角色由 1007 冻结。

x86-64为已实测验证架构。RK3588与RDK S100P的aarch64规格已冻结，实板为 `NOT_RUN`，由1012承接。GPU、相机、雷达、串口/USB等按选定设备逐项准入。

## 7. ACE、AGE、Linux 依赖合同

| 所需能力/owner | 本专项消费者与进入条件 | 不形成的倒置依赖 |
|---|---|---|
| ACE 960/962/963、967 | 1008需要模块/组合类型；1009真实源FFI需要967资源/回调与Linux目标事实 | ROS专项不回填成ACE M1或967/F0首UI Hello新增前置；967/F0有限文本不足ROS完整运行 |
| ACE 968/969、972/973 | 1009异步task、timer/close；1010执行宿主、bytes/时间/进程 | 消费已审已落主的具名切片，不拿分支tip作已交，不等待所有App替换才能首次接入 |
| ACE 978、967 A2R腿 | 1010同源AV/A2R、预编译host/依赖锁与干净包 | 不能由旧A2R或生成源码代新路径运行 |
| ACE 980 / auto-ui | 1011只等Linux平台所需普通UI/事件与AV/A2R切片 | 不等所有传统UI demo/AGE增强；不向980原合同暗加ROS职责 |
| ACE 985/986/987 | 1012最终候选须消费完整M2/实际SDK发行/无legacy身份 | ROS成果独立签章；既有M2分母不被扩大/削减，本专项新增义务独立登记；联合版本仍按各门合取 |
| AGE M2 / 981 | 可选空间展示等其实际Node/图形/会话切片 | 核心SDK、普通控制台与SDK签章不等待完整AGE M2；整体v0.6仍等待既定AGE发布门 |
| Autonix发行owner | 1007锁profile合同；1012依赖候选镜像/安装更新回退接口的具名正式来源 | 不指定“必须M4才能测SDK”；ROS专项不凭自身收据签整条发行路线完成 |
| AutoOS F0–F2 | 可选系统adapter用能力/错误/取消/receipt合同 | 直接节点不等完整系统通信；新机器人算法仍另行设计 |

1007–1010 的已审提交已依次落主。1339–1345 从 1010 扩展类型化端点，1018 消费 1345 验过的公开 SDK，1019 取 1018 的正式交付。1011 还需要业务对端与 Linux UI 能力，1012 汇总实际部署和发行候选。

## 8. 验证与发布

三层证据分别报告：纯类型/生命周期反例、原生ROS端到端互操作、真实业务/设备/Autonix交付。正控与负控详见各Plan；真实对端至少使用原生C++和Python用例，不能两端共用Auto codec作为唯一oracle。

1007 已冻结通用功能样本与结构预算。1010 按 §12 测量同语料的原生与双端开销。1011 需在真实工作流试验前确定消息大小、频率、并发、运行时长、允许丢失与响应时限。1012 按候选环境验收尾延迟、吞吐、CPU/RSS、重连和关闭。修改预算须保留原结果与理由。

SDK 仓的 `tools/check_interfaces.py` 核生成，`tests/interop.py` 核原生对端，`tools/check-installed` 核安装，`tools/measure-installed` 核同负载对照。前置环境和构建步骤见 SDK README.md。若涉及语言通用实现，按实际修改补对应固定组与下游。UI、AGE 和发行由所属仓验证。

未执行、环境红、重放绿、条件排除分别记账；测试列出/实际执行/排除数及准备/发现/运行/清理耗时分别保留。正式gate验证子项真实终态和零选择，不能只看父exit0。

每包独立review后交来源与受验矩阵；1012复核R06全分母与候选同源，再做安装/升级/恢复和联合签章。后续规范只收录独立复审通过的行为。原始计划材料只允许 `D:/autostack/plan-artifacts/plan-<NNN>/`，开工登记owner/用途/在途；收尾折叠摘要到Plan并按政策核路径、清理，不入attachments。

## 9. 后续扩展

| 扩展 | 启动依据 | v0.6关系 |
|---|---|---|
| tf2、Lifecycle管理、Nav2/MoveIt业务封装 | 实际工作需要的API/平台/错误语义 | 若首业务需要，1011 T-01 按实际任务确定必做范围（复用原生库）；其余API后续，不把监听/tf算完整tf2 |
| AGE姿态/轨迹/点云/图像展示 | SDK与AGE所需图形切片正式交付 | 选定展示可选；不替RViz互通或普通UI必做项 |
| 多ROS版本/多RMW/跨发行桥接 | 逐组合真实设备与工具证据 | 后续扩面，不默认跨版本wire兼容 |
| 其他 ARM64 设备与边缘 GPU | 工作设备和供应商 SDK 支持矩阵 | RK3588、RDK S100P 已列入 1012 实板验收。其他设备按业务需要另定 |
| 零拷贝/loaned/shared memory | §12数据路径、实际消息/RMW/部署与ownership支持 | SDK低复制缓冲区适配与计量属v0.6必做；RMW loan/shared-memory在支持矩阵成立时验证，跨部署/GPU/全消息零拷贝为后续扩面；不以标量loan成功推导Image/PointCloud2全链零拷贝 |
| AutoOS能力/Agent adapter | F0–F2、授权与goal/receipt映射 | 可独立追加；不开放未经授权的全图控制 |
| DDS安全/SROS2、多机/多机器人运维 | 实际部署信任/网络与身份要求 | 默认后续；若首任务环境强制要求，相应实施计划须前移并具名修约，不能先不安全部署 |
| 原生控制/新算法/micro-ROS | 独立实时/设备/算法合同 | 另议，非SDK首版旁带义务 |

## 10. 本轮交接

| 验收范围 | 已有证据 | 下一次验收要回答的问题 |
|---|---|---|
| `R06-01..02` | 锁定的工具链、接口包与生成物，目标和依赖准入 | 1018 能否用官方包在新工程重建并明确拒绝错型和过期输入？ |
| `R06-03..07` | §2 的节点与显式端点，含异步、取消和关闭 | 官方 String、Fibonacci 及 turtlesim 类型能否复用公共 API，保留请求关联、序列和取消语义？ |
| `R06-08..09` | 同源 AV/A2R、colcon、run/launch、参数、录放与 RViz2 订阅 | 新用户能否按 1018/1019 的教程从干净工程复现？RViz2 订阅证据只覆盖连接与消息，未检查显示像素 |
| `R06-10..12` | 有通用载荷计量和 Aunix 无 ROS 依赖的加载试验 | 1011 验真实任务与 AutoUI。1012 验 Humble 本地装配、实板、长稳和恢复，再核全矩阵 |

**类型化端点第二阶段已交付。** 1339–1345 已按序归档。冻结版本通过两个独立安装前缀的仓外六角色验证。 [按工程生成类型化端点](ros2/typed-endpoint-bindings.md)由应用选择 ROS 接口及角色，SDK 同时生成 Auto 操作和原生适配。[专项路线 B1–B7](strategy/ros2-sdk-delivery-roadmap.md#2-阶段与正式计划)先用不依赖 lab_interfaces 的 String 工程打通双端，再验复合消息、Service、Action 与大载荷。最后冻结 SDK，用仓外新包验证六种角色。

<a id="11-官方示例首组合同2026-11-12增补仅规划"></a>

## 11. 官方示例首组合同

用户于2026-11-12确定“官方基础示例→turtlesim综合示例→传感器工作流”的顺序，并建立[1018官方基础示例](../plans/1018-ros2-sdk-official-examples-conformance.md)和[1019 turtlesim](../plans/1019-ros2-sdk-turtlesim-tutorial-and-interoperability.md)。1007 的接口输入与 1010 的工程入口已交付。1018、1019 仍为草案。示例编号以本节与两份计划为准。

三层结果必须分开：1007-A的原生ROS对照是可行性证据；1018/1019是实际Auto公共SDK同源AV/A2R消费者；1011/1012是传感器真实工作/负载/部署。官方节点是独立oracle，复用原版ROS节点和工具，Auto实现其客户端/业务逻辑，不在SDK内增加turtlesim特判、私有native或另一套类型映射。两份新Plan是R06-02..09的具体消费者验证，不替代R06-10..12。

| sample ID / owner | 最小案例和支持范围 | oracle / 反例 | 关闭边界 |
|---|---|---|---|
| OF-01 / 1018 | Auto订阅官方talker；官方listener订阅Auto发布，标准String | 双向独立进程得到匹配载荷/序列；本地未连通不冒通过；QoS不匹配独立负控 | AV/A2R同源；有限样本，不承诺全局有序 |
| OF-02 / 1018 | Auto调用官方AddTwoInts server；官方client调用Auto server | 已冻结整数输入与精确和，服务缺席/本地超时/迟响应不串请求 | 不能双方都用自制Auto端自证 |
| OF-03 / 1018 | Auto对接官方Fibonacci server；官方client/client_cancel对接Auto server | 独立核goal/feedback/result/cancel回执与终态；拒绝由具名策略fixture补，不假设官方server拒绝负order | 按实际接口包/版本生成；example_interfaces与action_tutorials_interfaces的同名类型不混用 |
| OF-04 / 1018 | 参数get/set/错类型、namespace/remap、两实例与节点查询 | 原生参数服务/CLI读回、错类型拒绝、实例不串状态；use_sim_time只读限制明确保留 | 不改上游示例实现来迁就Auto |
| OF-05 / 1018 | 干净工程的公开SDK源码、run/launch与开发/发行教程 | 新安装环境按文档重建并实际运行AV/A2R，关闭/超时清理可核；缺包/错类型支持不静默fallback | 不要求全部官方教程或全RMW组合 |
| TS-01 / 1019 | turtlesim原版节点＋Auto的cmd_vel发布/Pose订阅 | 选安全初态，正向指令造成可观察位移，零指令/错误remap负控可区分；Pose中的float32真实生成 | 数值容差/截止先冻结；画面变化不是唯一oracle |
| TS-02 / 1019 | Spawn、Kill、SetPen及Clear/Reset的教学流程 | Spawn返回名与对应Pose端点一致；Kill后端点/流停止；请求相关性；重复名结果按原版语义冻结 | 不假定所有Service都有标准错误响应；画笔外观另作可视走查 |
| TS-03 / 1019 | RotateAbsolute goal/feedback/result/cancel | 实际角度/remaining/delta与终态相符；取消接受与canceled分开；完成竞争如实报告 | 不是看到旋转就算Action全支持 |
| TS-04 / 1019 | namespaced双实例、节点重启、参数与失败恢复 | 不串海龟/实例，旧goal引用不冒新结果；未知结果不显示成功或自动重试有副作用请求 | 不承诺所有网络拓扑或旧目标恢复 |
| TS-05 / 1019 | 一份普通Auto源码的CLI教程、AV开发和A2R安装发布 | 新用户按说明连接官方节点、完成上述流程；GUI/数据/错误结果分别记录 | 不依赖AutoUI/AGE增强；官方Qt运行环境仍须实际验证 |

Humble已由1007正式冻结。实施时沿[官方输入规范](../specs/ros2-sdk/official-example-input.md)核包版本、源码身份、接口hash、官方默认名字和命令参数，保持样本接口和验收。

官方节点选型依据（历史调研）：[demo_nodes_cpp构建目标](https://raw.githubusercontent.com/ros2/demos/humble/demo_nodes_cpp/CMakeLists.txt)列出talker/listener/AddTwoInts入口；[官方Fibonacci server](https://raw.githubusercontent.com/ros2/examples/humble/rclpy/actions/minimal_action_server/examples_rclpy_minimal_action_server/server.py)使用example_interfaces并接受goal、处理取消；[官方client入口](https://raw.githubusercontent.com/ros2/examples/humble/rclpy/actions/minimal_action_client/setup.py)提供client/client_cancel。[Pose](https://raw.githubusercontent.com/ros/ros_tutorials/humble/turtlesim/msg/Pose.msg)、[Spawn](https://raw.githubusercontent.com/ros/ros_tutorials/humble/turtlesim/srv/Spawn.srv)、[RotateAbsolute](https://raw.githubusercontent.com/ros/ros_tutorials/humble/turtlesim/action/RotateAbsolute.action)为turtlesim接口输入；[原版frame实现](https://raw.githubusercontent.com/ros/ros_tutorials/humble/turtlesim/src/turtle_frame.cpp)包含Qt事件循环及重复名字处理。1007 已核 turtlesim 包和接口库存。Qt 节点运行与画面验证留给 1019。

正式消费顺序为1007已交官方输入→1008及1009→1010→1339–1345→1018→1019→1011→1012。1008–1010 和 1339–1345 已按序交付。核心和官方CLI可独立于AGE及具体设备推进，最后保留工作流、负载与发行验收。


<a id="12-ros2传感器数据的专门适配与低复制合同2026-11-12仅规划"></a>

## 12. ROS2传感器数据的专门适配与低复制合同

用户于2026-11-25确定小消息采用生成的Auto原生 `type`，大载荷采用类型化视图。低复制是v0.6基础设施义务，落实到1007–1012。R06-02/04/08/10/12验收须引用DP-01..08，小消息和官方样例的验证仅覆盖相应语料。1010 已完成通用样本验证，真实工作流和发行验收仍待执行。

### 12.1 路径和计量边界

为每个收发方向分别冻结并追踪：原生RMW take/borrow或publish缓冲区 → 客户端/类型支持的C与Rust表示 → SDK宿主/FFI → AV或A2R缓冲区/任务队列 → 算法或应用；反向发布按相反方向记录。rclrs的原生消息到Rust惯用消息转换必须纳入，不得只数shim调用处。采集驱动、压缩/解压/算法变换、DDS网络/共享内存传输及UI/GPU上传分别列出，不能混入或从端到端总量隐去。

SDK额外开销的计量窗口从原生收到消息后开始，到Auto消费者读到载荷为止。发布方向从生产者写入或提交载荷开始，到交给ROS provider/RMW发布为止。两方向都包含客户端表示转换、批量FFI和队列交接。原生传输的复制和序列化另列。显式要求重排或修改的业务路径独立计量。

复制分“元数据小量复制”和“payload深复制”；共享handle/引用计数不等于复制payload。每个观察窗口同时记消息数、输入有效字节、payload复制次数/字节、分配/重分配及容量、序列化/反序列化次数/字节、排队驻留/丢帧/延迟与峰值资源；不可观测项标unknown，不能填0。批量计量必须同时给分布/最坏样本，不能平均掩盖偶发巨量复制。

### 12.2 义务与owner

| ID | v0.6约束与实现方向 | 可观察正反验收 | owner |
|---|---|---|---|
| DP-01 | 每种消息/方向/执行目标/部署有一份数据路径与能力表，固定SDK、ROS/RMW、provider/type support、QoS、缓冲区来源/借用或owned模式 | 额外一层C→Rust/FFI转换或重序列化不会漏记；每个边界有owner与计量方法，未观察不冒0 | 1007冻结；1008/1009/1010落实；1012汇总 |
| DP-02 | ROSIDL在构建期派生Auto原生小消息类型、大载荷元数据和只读视图。支持合法stride/padding/endian/field offset，按行、列或块访问 | 原生小消息字段双向保真。非紧密布局、空载荷、float字段和有效padding正确，溢出/越界在读取前拒绝。序列化数据与原生视图分型 | 1008 |
| DP-03 | SDK普通热路径优先安全借用/owner转移，使ABI与队列只转移描述符/handle。不能借用时，普通无变换路径的目标为最多一次payload物化；多次必要复制须逐边界说明并获审，不能隐藏 | 借用与owned路径各自有实际copy/alloc证据；强制copy、缺借用能力、错mode/过期generation必须可区分；未达目标保持优化差额，不改统计口径过门 | 1009/1010；1007核预算 |
| DP-04 | 原生loan/borrow只在其有效期内访问；跨async/队列需可保留的owner或一次owned物化。close/cancel/丢帧/多订阅者只释放各自持有，最终loan恰好归还一次；有界队列同时限制帧数和字节/loan驻留，慢consumer不钉死池 | callback返回后访问、await/取消竞争、旧view、共享帧写入、队列淘汰、borrow池耗尽等负控；拒绝或显式物化，不UAF/重复归还；处理结束资源实际释放 | 1009；967/968若有通用缺口回原owner，禁止本包旁路 |
| DP-05 | typed路径在已有原生消息上直接处理，不为穿越FFI额外JSON/CDR编码再解码。只做转发/录制的raw路径可保留已序列化envelope，显式携带类型/编码/版本/endianness；需读字段或变换时才选择正确解码路径 | 透明转发的payload/类型身份匹配，无额外encode/decode；错类型/编码/封装拒绝。算法变换/跨机DDS必要编码单列，不误报“全链无序列化” | 1008/1009/1011 |
| DP-06 | RMW loan/shared-memory为条件能力，按实际类型/版本/拓扑验证。Image/PointCloud2含可变长序列，不能由固定POD或Float64 loan例子推定同样支持。不可用时安全owned路径仍可用且能力/复制代价可查询 | 对实际大消息测试支持与force-disable/不支持两腿；源buffer有效期、数据保真、drop/return可核。共享内存已启用不等于全链零拷贝 | 1007定矩阵；1009实现；1012部署核 |
| DP-07 | 模式及copy/serialization账必须能由分配/调用追踪、buffer来源/identity和受控加一次复制/编码的负控交叉检查，不能靠实现自己声明zero_copy=true | 有意多复制/重序列化负控使对应计量增量可见并导致目标核验失败；合法baseline继续通过；不能有效测到的计数保持unknown | 各实现包；1012独立核 |
| DP-08 | 同输入/语义/QoS/负载的原生基线、Auto AV及A2R分别测正确性、额外复制/编码、p50/p95/p99、吞吐、CPU/RSS/驻留；借用路径与安全owned路径分别登记 | payload hash/数值与独立expected一致；在看结果前冻结预算。额外复制/编码须解释，SDK优化不能换来数据截断、减样本、丢可靠结果或扩大队列 | 1007预算；1010/1011测；1012验 |

“最多一次物化”是普通SDK路径的设计目标，范围包含provider C↔Rust转换与Auto边界，并非所有驱动/算法/网络的全链承诺；如所选表示或生命周期迫使多次复制，必须保留实测差额、原因及修复/具名例外，不能借“理论C FFI零开销”自行认定达成。独立review的原因说明不自动批准偏离已冻结预算；需要例外时按Plan语义修约确认。小型元数据复制单独计量，不为消除它制造不安全借用。

### 12.3 Auto类型与载荷视图

| 表示 | 适用场景 | 合同 |
|---|---|---|
| 生成的Auto原生 `type` | `Twist`、`Imu`、小型Service请求/响应等 | ROSIDL在构建期生成字段类型与受检绑定。小型记录按值映射，保留i/u位宽、float、嵌套、数组形态、默认值和边界。字符串及小序列按声明和冻结的资源预算映射 |
| 类型化元数据＋只读视图 | `Image`、`PointCloud2`、大数值载荷 | 应用按字段、行、列或块访问。视图关联受检owner、代次、范围和布局，底层可使用原生buffer。布局和字节序匹配时直接访问。合法非对齐、跨字节序或跨步布局走受检读取，需要稠密数组时显式物化 |
| 已序列化消息 | 纯转发、录制及回放 | 携带类型身份与编码标记，目标接受同一表示时保留字节。需要读取字段时选用相应解码入口。CDR等线格式字节按序列化数据处理 |

同一ROS接口由生成合同确定字段的表示，AV/A2R共享这一选择。消息实际长度只参与资源校验和缓冲区用量，类型不会逐帧切换。接口内容、依赖、表示规则、目标和type support身份进入生成与准入。大载荷只读访问可用行、列或块的类型化视图，避免逐元素FFI和动态装箱。AV的受检FFI接面只交受控值、handle和布局事实，Rust私有布局和原始地址留在provider。当前 Auto 可直接调用的批量入口是 ros_row_sum。Rust 的行、块与列视图见[接口规范](../specs/ros2-sdk/interfaces-and-type-support.md)。

### 12.4 借用、保留与复制回退

| 场景 | 允许的行为 | 可观察结果 |
|---|---|---|
| 同步借用 | 回调或受检访问作用域内借用只读视图，可暂读字段或批量扫描 | 视图及其子视图在作用域退出时失效。试图返回、保存、排队、跨线程或跨 `await` 使用借用须被拒绝，最迟在实际取数据前具名拒绝 |
| 跨 `await`、队列或线程 | 在原借用结束前取得可保活且适用目标线程的owner；跨边界只传owner或其受检引用，恢复后从owner重借新视图 | provider允许保留时复用原载荷，模式可查；释放仍由原owner和原allocator负责。线程受限的loan按原provider合同归还 |
| 原缓冲无法保留，或选择独立/可写副本 | 在借用仍有效时按显式允许复制策略物化一次owned载荷，并交同一owner继续流转。要求仅借用或预算不足时，返回具名拒绝 | 调用方能区分原生保留、复制回退和显式物化。记录复制原因和字节数，之后的队列、唤醒及FFI复用同一份载荷 |
| 关闭、取消、丢帧与发布 | 停止接纳新借用，保护已准入的读取到作用域结束。队列受帧数、驻留字节和所持loan限制。共享帧只读。发布优先填充唯一可写的最终ROS缓冲区，转移后该写视图失效 | 最后一个持有者释放后，按原provider合同恰好销毁或归还一次。关闭/重绑后的旧代次访问及迟到工作受控拒绝或丢弃。发布失败按provider约定结清owner，并可核对终态 |

当前 rclrs 实现让原生消息直接进入视图，记录SDK为兼容其他表示所需的实际转换。普通无变换路径对可安全借用或保留的载荷以零额外深复制为目标，强制回退的同一载荷只物化一次。RMW loan能力不足时仍验owned路径。能借用SDK收到的buffer只证明SDK本段的复制情况，DDS和共享内存的端到端结论取决于实际profile。

### 12.5 AV/A2R 验收与实施顺序

同一普通Auto源码、生成接口、输入、QoS与资源设置，以真实AV开发入口和新A2R编译后程序分别在批准的Linux环境运行。独立ROS节点或原生SDK之外的读取器核字段、选定子区域、payload hash、错误与资源终态。两端都要有接收和发布的正控、借用失效和跨 `await` 重借、强制复制回退、取消/关闭竞争以及合法非紧密布局的反例或对照。A2R可用等价crate adapter，公开类型、所有权和错误语义保持一致。

两端分别记录实际载荷来源、复制次数/字节、分配、序列化次数/字节、批量FFI调用数、延迟与驻留。以实际路径观测和一次受控复制/重编码的反例验证计量；借用或保留案应观测到零额外载荷复制，强制回退案应观测到一次，正常typed路径的SDK额外重编码应为零。现有1007预算和例外处理规则继续适用。缺已交Linux或ACE通用能力时，该验收腿保留待验证并回到原owner，避免绕开受检入口。

1007已交A08原生量测、C批视图与事件接缝、B批Humble双端试验和预算。1008生成通用类型与布局，1009实施公共owner、队列与复制回退，1010验公开工程的同源双端，1011验证传感器工作流，1012核部署与全账。1018/1019沿同一公共入口，大载荷验收另取图像与点云语料。

v0.6必须交安全低复制表示、批量FFI访问、无无谓重编码、计量/负控和实际支持矩阵；RMW零拷贝在成立的profile逐项证实，跨进程/跨容器/跨机/GPU或所有消息零拷贝仍不普遍承诺。旧§9“零拷贝后续”只约束这些扩面，不再把SDK缓冲区设计与消除重复转换推迟。

历史技术依据见[ROS2 loan设计](https://design.ros2.org/articles/zero_copy.html)、[loaned messages指南](https://raw.githubusercontent.com/ros2/ros2_documentation/jazzy/source/How-To-Guides/Configure-ZeroCopy-loaned-messages.rst)和[FastDDS RMW配置](https://raw.githubusercontent.com/ros2/rmw_fastrtps/jazzy/README.md)。1007实测Humble profile的RMW loan不支持，外部C/RMW分配保持 `unknown`。详见[1010 原生与双端计量](../plans/archive/1010-ros2-sdk-ace-dual-backend-and-tooling.md#9-复审记录)。
