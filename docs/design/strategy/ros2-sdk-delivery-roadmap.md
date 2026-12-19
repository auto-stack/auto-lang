# Auto ROS2 SDK：v0.6 分阶段交付路线

> **2026-12-13 · v0.6 联合路线。** ROS2 SDK 保持 R0～R5、官方示例和 R06-01..12。M6 用真实视图、回调和取消检验互操作，M8 复验发行 SDK 与 AV/A2R 身份，M13 联调 IPC、Topic、Action 和故障恢复。首版不依赖 M13。1012 交付专项收据，[正式版本](../../roadmap-v0.6.md#v06-joint-acceptance)另核同版差异。

**[M13 的互通输入](v06-m4-m13-platforms.md#m13)**　1018 → 1019 → 1011 → 1012 仍独立执行。Spark 可承接已具备官方依赖的开发任务和通用控制台，另记 Linux ARM64 结果。原 Humble AMD64 对端、Aunix 本地安装和[指定板卡](../ros2/platform-and-provider-contract.md)逐项保留。M13 复用已交 SDK 的同版样本，重验断连、重试、取消和持有者退出。 通用 IPC 联调样本在 Spark 开发，按 M13-W、M13-A 集中核两端增量。ROS2 独立专项仍按原环境取证。

> 与语言、FFI、标准库、Python、AGE及AAC的关系见[ACE统一计划总览](ace-route-plan-map.md)。核心SDK消费ACE所需接口，可以独立于AGE推进。

**2026-12-13 · R0–R3、B1–B7 已归档，下一项为 1018。** 在 Ubuntu 22.04 x86_64、ROS 2 Humble、Fast DDS 回环，冻结 SDK 后新建的接口包经 AV 和 A2R 验证 12/12，传递字段升级后再次通过 12/12。后续顺序为 **1018 → 1019 → 1011 → 1012**。

[Design 57](../57-auto-ros2-sdk.md) 定义 R06-01..12、示例与数据路径要求。[SDK 规范](../../specs/ros2-sdk/project.md)记录已交接口与使用限制。本页维护各计划进度及交接顺序。

## 1. 版本定位

v0.6 在拆分重构M1、ACE M2、AGE M2和Linux发行版主线基础上追加 ROS2 SDK 专项。SDK须满足Design57 R06-01..12，不以桥接demo收尾。增加此项不降低原四线的发布门，也不自动重启Python/算法/MCU等历史候选。未冻结可信工期，不从旧版本日历推导发布日期。

“依赖ACE能力”表示消费正式交付的接口；“依赖ACE最终候选”表示最后发行身份核验，两者分开。AGE不是核心SDK前置，Autonix不是Ubuntu别名。ROS专项签章、AGE签章、ACE M2和发行版签章分别保留。

## 2. 阶段与正式计划

| 阶段 / Plan | 独立结果 | 实际进入条件 | 出口 / 下游 | 状态 |
|---|---|---|---|---|
| R0 [1007 环境/provider合同](../../plans/archive/1007-ros2-sdk-platform-and-provider-contract.md) | 原生样本、Linux glibc provider、ACE外部事件与视图、Humble双端实跑、平台和官方示例输入 | 已完成A→C→B、独立复审和同源落主 | 实现和规范正式交下游，公开SDK及支持矩阵分阶段验收 | archived r24，24/24 |
| R1 [1008 接口生成](../../plans/archive/1008-ros2-sdk-interface-generation.md) | 生成小消息Auto原生 `type`、大载荷类型化视图和ROS type support绑定；R06-02 | 消费1007已落主schema/IDL清单与只读视图接缝，核960/962/963适用接口 | 同版生成物、类型身份、布局和双向原生值/字节对照；供1009/1010 | archived r5，6/6 |
| R2 [1009 运行时语义](../../plans/archive/1009-ros2-sdk-runtime-and-task-semantics.md) | 公共Node/Topic/Service/Action/参数/时间、帧所有权和发布；R06-03..07 | 复用1007事件、线程、队列、view与Humble样板，先和1008对齐类型合同，最终联调消费其正式产物 | 跨挂起重借、一次物化回退、取消/close/重启和资源终态；供1010 | archived r5，6/6 |
| R3 [1010 双端与工具](../../plans/archive/1010-ros2-sdk-ace-dual-backend-and-tooling.md) | AV开发、新A2R安装发布、colcon/ament/run/launch/录放；R06-01/08/09 | 1008与1009正式来源，复用1007的Linux ABI与双端基线、978的SDK接缝 | 干净Linux工程同源实跑、借用/回退计量、原生工具对照；供 1339 及后续消费者 | archived r5，6/6 |
| B1 [1339 工程选型与构建](../../plans/archive/1339-ros2-sdk-project-bindings.md) | 工程锁、按角色生成与可搬迁构建 | 1010 已交，核原生依赖与模板来源 | 无 lab 的最小工程和独立构建身份 | archived r1，6/6 |
| B2 [1340 类型化 Topic](../../plans/archive/1340-ros2-sdk-typed-topics.md) | 生成的发布、订阅和字符串取值 | 1339 已交，核双端 Foreign | 同源 String 双向与会话清理 | archived r1，6/6 |
| B3 [1341 复合消息转换](../../plans/archive/1341-ros2-sdk-record-conversion.md) | 普通字段、列表批量传递和预算 | 1340 已交，复核标量和文本边界 | 可复用的记录分段读写 | archived r1，6/6 |
| B4 [1342 类型化 Service](../../plans/archive/1342-ros2-sdk-typed-services.md) | 请求关联、一次应答及过载恢复 | 1341 已交，先核饱和与遗弃回收 | 普通 Request 与 Response 双向互通 | archived r1，6/6 |
| B5 [1343 类型化 Action](../../plans/archive/1343-ros2-sdk-typed-actions.md) | 目标、序列反馈、取消与唯一终态 | 1342 已交，分开验证受理、反馈、取消与终态 | 两种 Fibonacci 双向及差异验证 | archived r1，6/6 |
| B6 [1344 大载荷与所有权](../../plans/archive/1344-ros2-sdk-payload-ownership.md) | 六种角色中的视图、转移和低复制 | 1343 已交，核各分段 owner 与低复制 | 大载荷兼容和生命周期证据 | archived r1，6/6 |
| B7 [1345 仓外扩展验证](../../plans/archive/1345-ros2-sdk-external-interfaces.md) | 冻结后新包的可复现接入与六角色验收 | 1344 已交，冻结后首次定义仓外接口 | 独立消费者证据，供 1018 | archived r1，6/6 |
| E1 [1018 官方基础示例](../../plans/1018-ros2-sdk-official-examples-conformance.md) | OF-01..05，官方双向 Topic、Service、Action、参数和干净工程教程 | 1010、1345 正式来源及 1007 官方输入 | 原版独立节点与普通 Auto 源码双端互验，供 1019 | drafting r2，0/9 |
| E2 [1019 turtlesim综合教程](../../plans/1019-ros2-sdk-turtlesim-tutorial-and-interoperability.md) | TS-01..05：运动/Pose、服务、RotateAbsolute/取消、实例与恢复、AV/A2R教程 | 1018已交；官方Qt/显示环境实际准入，普通CLI不等AutoUI/AGE | 数据/错误/必要画面分别验；供1011，不代传感器生产 | drafting r1，0/8 |
| R4 [1011 工作流与控制台](../../plans/1011-ros2-sdk-workflow-and-autoui-console.md) | 一个真实工作任务＋AutoUI、项目所需tf2等；R06-10 | 1010/1019正式来源、980/auto-ui所需Linux UI/事件切片、1007通用传感器基线 | 真实对端任务/反馈/取消/失败恢复/回放；供1012 | drafting r3，0/6 |
| R5 [1012 Aunix与终验](../../plans/1012-ros2-sdk-autonix-release-and-certification.md) | Aunix安装Humble并实跑、ARM64实板验证、更新恢复、长稳/性能和联合验收；R06-11/12 | 1007–1011及1018/1019交付，发行候选和 M2 无旧链基线，绑定实际 SDK 与引擎 | R06全齐，M8 后按新候选核身份变化与适用复验 | drafting r4，0/6 |

### 已验证到哪一步

| 阶段 | 可追溯来源 | 核验结论 |
|---|---|---|
| R0 | 语言仓 `cbdd0622fc`，规范 `98235ae3d2` | Linux provider、事件与视图、[平台预算](../../specs/ros2-sdk/platform-and-provider.md)、[13 个包和 13 份 IDL](../../specs/ros2-sdk/official-example-input.md) |
| R1 | SDK `b84c8a1` · [复审](../../reviews/plan-1008.md) | 17 个根接口，Python 8/8、Rust 5/5。包含同名动作区分、声明漂移与布局反例 |
| R2 | SDK `69288de` · [复审](../../reviews/plan-1009.md) | 运行时 18/18、借用编译检查 7/7、取消与归还 1/1。Auto 的端点类型限[公开适配集](../../specs/ros2-sdk/runtime-and-task-semantics.md) |
| R3 | SDK `742ac11` · [复审](../../reviews/plan-1010.md) | 搬迁安装 23/23，含 ros2 run/launch、rosbag2 录放、RViz2 订阅和依赖拒绝。另做 50 次数据对照。没有 GUI 像素或实板验收 |
| B1 | SDK `e864f56` · [复审](../../reviews/plan-1339.md) | 选型、锁、双端工厂、安装回滚 4/4，旧安装套件 23/23。尚未验证消息收发 |
| B2 | SDK `84ca3fb` · [复审](../../reviews/plan-1340.md) | 生成的标量与文本收发，双端 String、原生 QoS、关闭与旧版对照。未覆盖集合及用户新包 |
| B3 | SDK `d4f52a2` · [复审](../../reviews/plan-1341.md) | 普通嵌套值和按类型传块，两端原生逐项、异常回滚、超界与共享余额已验。公式和限额见[接口规范](../../specs/ros2-sdk/interfaces-and-type-support.md) |
| B4 | SDK `621be05` · [复审](../../reviews/plan-1342.md) | 乱序并发、负数与宽值、字符串与嵌套响应、空服务、过载和遗弃均已验证。见[运行语义](../../specs/ros2-sdk/runtime-and-task-semantics.md) |
| B5 | SDK `f9a34b6` · [复审](../../reviews/plan-1343.md) | 同名分段、交错反馈、取消、唯一终态与断连重建见[运行语义](../../specs/ros2-sdk/runtime-and-task-semantics.md) |
| B6 | SDK `e9c8294` · [复审](../../reviews/plan-1344.md) | 视图跨等待保留、移交与 64 MiB/256 份共账见[运行语义](../../specs/ros2-sdk/runtime-and-task-semantics.md)，旧工程与生成工程[计量边界](../../specs/ros2-sdk/ace-tooling-and-packaging.md) |
| B7 | SDK `a3931e3` · [复审](../../reviews/plan-1345.md) | 冻结后定义仓外消息、服务和动作，首次与新增传递字段后的两版均 12/12。见[接入步骤](../../specs/ros2-sdk/ace-tooling-and-packaging.md)与[能力表](../../specs/ros2-sdk/project.md) |

以上为归档收据，采用用户批准的 WSL Ubuntu-22.04 专项环境。1010 触发的 Windows 批量回归仅完成首次预构建，执行并入 1336 T-04，见[批量记录](../../plans/.last-batch-regression.json)。1340 与第二阶段里程碑同列待执行，未推进覆盖点。这项回归不含 Linux/WSL。

## 3. 与三条主线的交接

| 主线 | 本专项取用 | 本专项交回 | 发布边界 |
|---|---|---|---|
| ACE M2-A | 967 FFI/资源/callback、968任务调度、969宿主、972/973库、978构建；1008另需模块/组合/泛型相关能力 | 类型/异步/生命周期与真实ROS场景反例；通用缺陷回原owner | 不把ROS新义务偷塞冻结分母；依赖接口分窗，最终1012绑定完整M2候选 |
| ACE M2-B | 实际SDK/产品安装发行、旧执行链退出 | 同源AV/A2R SDK消费者和安装结果 | SDK不使用旧VM临时兜底；ROS失败保持本专项pending，不伪造ACE原门通过/失败 |
| AGE M2 | 可选空间可视化所需Node/图形/session能力 | 机器人姿态/轨迹/传感器领域消费者 | 默认不在核心SDK关键路径；若追加为首业务必需须明确修约，AGE完整门仍独立 |
| Linux / Aunix（原Autonix） | glibc provider装载已实测，后续消费安装/profile/网络/设备/回退接口 | 固定版本机器人开发/运行profile和原生ROS工具互通证据 | Aunix VM已验无ROS依赖的 `.so`。Humble安装、实际网络与目标设备由发行验收核对 |

AutoUI控制台依赖UI而非AGE增强。若使用系统级能力代理，另加AutoOS通信adapter及授权映射；普通SDK节点不受此全局前置约束。

## 4. 交付基线与下一阶段

| 项目 | 当前基线 | 下游责任 |
|---|---|---|
| 首阶段场景 | 常见官方示例与通用 `Image`/`PointCloud2` 载荷，暂不接具体物理传感器 | 1011接通真实ROS对端、工作流与AutoUI，后续设备按目标配置验收 |
| ROS与RMW | Ubuntu 22.04 x86-64／Humble／`rmw_fastrtps_cpp`／`rclrs 0.8.0`，已有WSL双端实跑收据 | 后续正式Linux验证依专用环境规则，按冻结版本和IDL身份重核 |
| ARM64 | RK3588、RDK S100P，`aarch64-unknown-linux-gnu`，`NOT_RUN` | 1012验交叉构建、实板安装与运行 |
| provider/API | 生成的 Auto 声明和 Rust 绑定、受检 F0 provider、异步端口与帧所有权 | 1339–1345 交付按工程生成的六种角色，1018 验官方示例，1019 再接 turtlesim 的浮点字段、服务与动作 |
| Aunix部署 | VM已实测无ROS依赖provider `.so` 2/2 | 1012补Humble依赖闭包，验证本地示例、升级、回退与目标拓扑 |
| 资源/性能 | 每会话 64 MiB、256 帧。已测 64 KiB、1 MiB、4 MiB Image 与带填充的大端 PointCloud2 | 1011 定真实负载，1012 验长稳、网络与恢复。外部 C/RMW 分配仍为 unknown |
| SDK 仓与验证 | `auto-ros2` 的 README.md、runtime.md、`tools/build-runtime`、`tools/check-installed`、`tools/measure-installed` | 新教程复用安装入口。ROS 依赖留在 SDK 仓，安装验证保留独立原生对端 |

已交验证仅覆盖收据列出的目标与样本。[公开 SDK 入口](../../specs/ros2-sdk/ace-tooling-and-packaging.md)已通过 Humble 专项。

### 工程端点与官方示例的交接

[类型化端点设计](../ros2/typed-endpoint-bindings.md)已确认。B1–B7 扩展 R06-01..06、08..09 与 12 的现有实现，保留原 R06 分母。各项依次消费上游已审已落主的 SDK 和验证输入。参数与时间沿用现有能力，由官方示例核对实际需求。

- B1–B3 先冻结工程锁与生成合同，打通无 lab_interfaces 的 String 双向收发，再验证复合字段批量转换。受检 Foreign 缺口先用无 ROS 用例交 ACE，解决后回到原工程复验。
- B4–B6 验证有界异步应答、两个同名 Fibonacci、取消与终态，随后覆盖各分段的视图生命周期和旧工程低复制回归。
- B7 冻结 SDK、ACE 和验证工具后，在仓外首次定义自有接口。六种角色乘 AV/A2R 共 12 项均有原生对端读回。产品代码若有修复，重新冻结并更换未知样本。

**1018 的 SDK 前置已交付。** 使用 `a3931e3` 的 `ros2-humble.v2`、版本 1 工程清单和锁，见[能力边界](../../specs/ros2-sdk/project.md)及[新包接入](../../specs/ros2-sdk/ace-tooling-and-packaging.md)。1018 保持 OF-01..05，以未修改的官方节点独立验证，公共端点缺陷回所属仓处理。

| 1018 验收 | 可以复用 | 还需交付或核对 |
|---|---|---|
| OF-01 双向 Topic | String 发布与订阅、QoS、队列、端点发现 | 官方 talker/listener 两方向核文本和顺序，另验不匹配 |
| OF-02 双向 Service | AddTwoInts 客户端和服务端，已有官方服务端正控 | 两端都与官方节点双向核 41+1 和 −17+5。区分结果 −12 与无效句柄 −12，验服务缺席、超时及迟响应 |
| OF-03 双向 Action | 两种 Fibonacci 的双向生成端点、序列反馈、取消与唯一终态 | 核 examples_rclpy 服务端、客户端和 client_cancel 的真实安装与版本。核官方 example_interfaces 的序列反馈与结果，分列取消请求、确认、终态和拒绝策略 |
| OF-04 参数与实例 | 整数参数、YAML、remap、graph 与原生服务 | 两个命名空间并行，核错类型、错 remap、读回及关闭隔离。明确 Auto 调用与外部 CLI 操作的分工 |
| OF-05 工程与教程 | 仓外新包、工程锁、双端安装搬迁和混装拒绝 | 干净工程按教程重建，核缺包、错类型支持、非零退出与进程清理。用不引入 lab_interfaces 的标准接口项目检验可移植性 |

**1019 接收 1018。** 先核 Twist/Pose 的实际运动与数值，再核 Spawn、Kill、SetPen、Clear/Reset 和 RotateAbsolute。两实例、重启和取消按 [TS-01..05](../57-auto-ros2-sdk.md#11-官方示例首组合同)分列。原版 Qt 运行须确认显示环境与授权。

**1011 接收 1010 和 1019。** 可提前讨论业务对端、操作人和验收数据。建议选用已有图像或点云节点，形成采集、状态、任务反馈、取消、断连恢复和回放的操作流程。任务选择待确认。控制台需要 Linux AutoUI 与真实业务对端，官方示例只提供接口验证。

**1012 汇总。** 在实际 Aunix 和指定 ARM64 设备上验证本地安装、发现、运行、升级、回退及资源预算。专项验收和 v0.6 最终同版复验分开记录。

## 5. v0.6与后续

v0.6必做以Design57 R06-01..12为准：标准/自定义类型、Topic/Service/Action、参数/QoS/时间/资源、AV/A2R、ROS工具/包、真实任务＋AutoUI、Autonix与可量化运行质量。tf2/Lifecycle/业务封装若为首工作流所必需，由 1011 T-01 明确所需切片；不是要求v0.6完整重写这些库。

后续候选：多发行版/多RMW、非首验ARM/边缘GPU、更多设备、完整tf2/Lifecycle封装、AGE空间工具、零拷贝/共享内存、系统/Agent代理、多机器人运维、安全扩面、算法与micro-ROS。首业务强制要求的安全/硬件能力不能机械标后续。后续不自动承诺v0.7全交。

### ROS数据专门适配（v0.6必做）

[低复制合同](../57-auto-ros2-sdk.md#12-ros2传感器数据的专门适配与低复制合同)规定按方向核算。1010 的同源应用在 AV 和 A2R 上都核对了完整字段、载荷哈希、底层缓冲区身份和释放结果。普通转发的 SDK 额外载荷复制与重编码均为 0。强制回退每帧物化一次，显式 clone 再增加一次。4 MiB 样本保留时驻留一份，回退期间两份共 8 MiB，释放后为 0。该 profile 无可用 RMW loan。

[1010 §9](../../plans/archive/1010-ros2-sdk-ace-dual-backend-and-tooling.md#9-复审记录)的 50 次对照分为原生 rclpy 和 AV/A2R 各自的保留、回退五组，每组十次。受并发负载影响，4 MiB A2R 回退组的中位往返约 105 ms，最大值约 2262 ms。小样本下 p95、p99 均为最大值。1011 应在采样前确定频率、可接受延迟和丢帧策略，1012 用实际部署验证。

## 6. 验收和执行纪律

各Plan §6/7以真实对端、类型oracle、状态/资源反例与固定职责组验证。1007–1010 的 WSL 收据作为既有证据，1339–1345 经用户另行批准使用 Ubuntu-22.04 WSL 独立回环，最多两个构建线程，可与 Windows 任务并行，每计划清理独立缓存。其余 Linux 验证依专用环境规则执行。下游候选经过独立复审与同源落主后供后续计划消费，turtlesim GUI沿1019的显示环境与授权门执行。

每份计划使用独立工作树。SDK、UI、发行仓按各仓规则和实际受验提交交接。材料登记、验证和清理由[仓库工作规范](../../../AGENTS.md)约束。

最终专项收据包含R06逐行结果、源/接口/工具链/镜像hash、实际平台设备与未测组合、用例数与排除、性能/长稳数据、真实安装更新恢复、复审结论。1007–1010 的底座与初步 SDK 验收已入库，工程端点扩展、完整示例、工作流与发行验收仍待执行。

### 历史修订记录（统计均为当时快照）

r1历史文档检查：8份新增设计/路线/Plan的本地引用、6个唯一计划号与依赖DAG、36项任务/36项AC、12行required矩阵、9个引用固定组名称均核对通过；相关已跟踪文档diff whitespace检查通过。该记录仅为文档一致性核验，不是SDK测试或独立功能复审。共享检出的他方WIP及后续分配计划号未改写、未纳入本专项提交；本轮未提交。

2026-11-12 r3文档检查：8份Plan的63项任务与metadata计数一致，1007原2项完成保留；11个标准章节、本地引用、Markdown表格列、唯一计划号和依赖DAG通过；R06-01..12与OF/TS各5行完整。新增1018/1019均drafting、0进度；1007仍executing。仅检查文档，未运行ROS/cargo/GUI、未创建新实施树、未合并或发布。

2026-11-12 r4数据合同检查：8份Plan共64任务，保留1007原2项完成；R06十二行、DP八行、各基础计划AC-DATA/V-DATA/SD-DATA映射、本地引用/表格/依赖DAG通过。新增A08及数据计量/借用/loan负控均未执行；1007 worktree保持原干净提交，无ACE核心或上游改动。本轮仅规划，不合并。

2026-11-13 r5：1007整体depends_on已登记967/968/969/978；它描述整项完成依赖，不阻独立A批。B按实际能力切片核已审已落主来源，M1 tag/F0有限切片均不替所需能力；无需反等ACE整个M2最终签章。任务总数64、已完成2项保持，无运行/代码/merge动作。

2026-11-25：Design57 §12与1008/1009/1010 r4更新数据表示、借用与所有权、复制回退及Linux AV/A2R验收合同。计划进度和既有任务/依赖保持，新增测试义务全部待实施。
