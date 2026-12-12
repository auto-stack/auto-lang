# Auto ROS2 SDK：v0.6 分阶段交付路线

> 与语言、FFI、标准库、Python、AGE及AAC的关系见[ACE统一计划总览](ace-route-plan-map.md)。核心SDK消费ACE所需接口，可以独立于AGE推进。

2026-12-12 · PLAN-1007 r24 于12月9日归档 **24/24**，实现 `cbdd0622fc`、规范 `98235ae3d2` 已在 `master`。A批原生研究、C批ACE能力及Humble provider、B批双端验证与官方输入均已正式交接。现行输入见[平台与provider规范](../../specs/ros2-sdk/platform-and-provider.md)和[官方示例输入规范](../../specs/ros2-sdk/official-example-input.md)，R06-01..12与架构见[Design57](../57-auto-ros2-sdk.md)。1008–1010 已交付，1011–1012、1018/1019 见下表。

## 1. 版本定位

v0.6 在拆分重构M1、ACE M2、AGE M2和Linux发行版主线基础上追加 ROS2 SDK 专项。SDK须满足Design57 R06-01..12，不以桥接demo收尾。增加此项不降低原四线的发布门，也不自动重启Python/算法/MCU等历史候选。未冻结可信工期，不从旧版本日历推导发布日期。

“依赖ACE能力”表示消费正式交付的接口；“依赖ACE最终候选”表示最后发行身份核验，两者分开。AGE不是核心SDK前置，Autonix不是Ubuntu别名。ROS专项签章、AGE签章、ACE M2和发行版签章分别保留。

## 2. 阶段与正式计划

| 阶段 / Plan | 独立结果 | 实际进入条件 | 出口 / 下游 | 状态 |
|---|---|---|---|---|
| R0 [1007 环境/provider合同](../../plans/archive/1007-ros2-sdk-platform-and-provider-contract.md) | 原生样本、Linux glibc provider、ACE外部事件与视图、Humble双端实跑、平台和官方示例输入 | 已完成A→C→B、独立复审和同源落主 | 实现和规范正式交下游，公开SDK及支持矩阵分阶段验收 | archived r24，24/24 |
| R1 [1008 接口生成](../../plans/archive/1008-ros2-sdk-interface-generation.md) | 生成小消息Auto原生 `type`、大载荷类型化视图和ROS type support绑定；R06-02 | 消费1007已落主schema/IDL清单与只读视图接缝，核960/962/963适用接口 | 同版生成物、类型身份、布局和双向原生值/字节对照；供1009/1010 | archived r5，6/6 |
| R2 [1009 运行时语义](../../plans/archive/1009-ros2-sdk-runtime-and-task-semantics.md) | 公共Node/Topic/Service/Action/参数/时间、帧所有权和发布；R06-03..07 | 复用1007事件、线程、队列、view与Humble样板，先和1008对齐类型合同，最终联调消费其正式产物 | 跨挂起重借、一次物化回退、取消/close/重启和资源终态；供1010 | archived r5，6/6 |
| R3 [1010 双端与工具](../../plans/archive/1010-ros2-sdk-ace-dual-backend-and-tooling.md) | AV开发、新A2R安装发布、colcon/ament/run/launch/录放；R06-01/08/09 | 1008与1009正式来源，复用1007的Linux ABI与双端基线、978的SDK接缝 | 干净Linux工程同源实跑、借用/回退计量、原生工具对照；供1018/1019及1011/1012 | archived r5，6/6 |
| E1 [1018 官方基础示例](../../plans/1018-ros2-sdk-official-examples-conformance.md) | OF-01..05：公开Auto SDK对接官方双向Topic/Service/Action、参数与干净工程，两端教程 | 1010正式来源；间接核1007有限输入/1008类型/1009运行时，不等真实设备或AGE | 原版独立节点与普通Auto源码双端互验；供1019 | drafting r1，0/9 |
| E2 [1019 turtlesim综合教程](../../plans/1019-ros2-sdk-turtlesim-tutorial-and-interoperability.md) | TS-01..05：运动/Pose、服务、RotateAbsolute/取消、实例与恢复、AV/A2R教程 | 1018已交；官方Qt/显示环境实际准入，普通CLI不等AutoUI/AGE | 数据/错误/必要画面分别验；供1011，不代传感器生产 | drafting r1，0/8 |
| R4 [1011 工作流与控制台](../../plans/1011-ros2-sdk-workflow-and-autoui-console.md) | 一个真实工作任务＋AutoUI、项目所需tf2等；R06-10 | 1010/1019正式来源、980/auto-ui所需Linux UI/事件切片、1007通用传感器基线 | 真实对端任务/反馈/取消/失败恢复/回放；供1012 | drafting r3，0/6 |
| R5 [1012 Aunix与终验](../../plans/1012-ros2-sdk-autonix-release-and-certification.md) | Aunix安装Humble并实跑、ARM64实板验证、更新恢复、长稳/性能和联合验收；R06-11/12 | 1007–1011及1018/1019交付，发行owner候选与ACE M2最终SDK/无legacy来源 | R06全齐、候选身份/安装产物/文档一致，专项签章 | drafting r3，0/6 |

1007的正式来源门已满足。R1与R2可并行开展T-01，R2最终联调取R1已审已落主的同版产物，R3接收两者。暂不接物理传感器，以常见官方对端和通用传感器载荷起步。Aunix完整部署和ARM64板卡实测归1012。

## 3. 与三条主线的交接

| 主线 | 本专项取用 | 本专项交回 | 发布边界 |
|---|---|---|---|
| ACE M2-A | 967 FFI/资源/callback、968任务调度、969宿主、972/973库、978构建；1008另需模块/组合/泛型相关能力 | 类型/异步/生命周期与真实ROS场景反例；通用缺陷回原owner | 不把ROS新义务偷塞冻结分母；依赖接口分窗，最终1012绑定完整M2候选 |
| ACE M2-B | 实际SDK/产品安装发行、旧执行链退出 | 同源AV/A2R SDK消费者和安装结果 | SDK不使用旧VM临时兜底；ROS失败保持本专项pending，不伪造ACE原门通过/失败 |
| AGE M2 | 可选空间可视化所需Node/图形/session能力 | 机器人姿态/轨迹/传感器领域消费者 | 默认不在核心SDK关键路径；若追加为首业务必需须明确修约，AGE完整门仍独立 |
| Linux / Aunix（原Autonix） | glibc provider装载已实测，后续消费安装/profile/网络/设备/回退接口 | 固定版本机器人开发/运行profile和原生ROS工具互通证据 | Aunix VM已验无ROS依赖的 `.so`。Humble安装、实际网络与目标设备由发行验收核对 |

AutoUI控制台依赖UI而非AGE增强。若使用系统级能力代理，另加AutoOS通信adapter及授权映射；普通SDK节点不受此全局前置约束。

## 4. R0 已冻结的基线与接续顺序

| 项目 | 1007已交基线 | 下游责任 |
|---|---|---|
| 首阶段场景 | 常见官方示例与通用 `Image`/`PointCloud2` 载荷，暂不接具体物理传感器 | 1011接通真实ROS对端、工作流与AutoUI，后续设备按目标配置验收 |
| ROS与RMW | Ubuntu 22.04 x86-64／Humble／`rmw_fastrtps_cpp`／`rclrs 0.8.0`，已有WSL双端实跑收据 | 后续正式Linux验证依专用环境规则，按冻结版本和IDL身份重核 |
| ARM64 | RK3588、RDK S100P，`aarch64-unknown-linux-gnu`，`NOT_RUN` | 1012验交叉构建、实板安装与运行 |
| provider/API | Linux glibc装载、`Completion::Event/EventUnit/EventView`、`AceEventHostCtx`、`ForeignView`/`ByteView` 与Humble参考provider | 1008生成类型和布局，1009交通用公开ROS API，1010交面向用户的工程/SDK入口 |
| Aunix部署 | VM已实测无ROS依赖provider `.so` 2/2 | 1012补Humble依赖闭包，验证本地示例、升级、回退与目标拓扑 |
| 资源/性能 | 默认传感器队列2–4，常驻视图64 MiB/256。64 KiB及1 MiB Image有双端计量证据 | 4 MiB与点云待扩双端覆盖。1009/1010核所有权与低复制，外部C/RMW计量保留 `unknown` |
| SDK仓/runner | 独立兄弟仓 `D:/autostack/auto-ros2` 1008 已建仓并交付接口生成。1007已有ACE回归入口 | 1008 已交 python3 -m auto_ros2.schema，1009/1010沿同一仓与约定。ROS依赖留在SDK仓 |

已交验证仅覆盖收据列出的目标与样本。[公开 SDK 入口](../../specs/ros2-sdk/ace-tooling-and-packaging.md)已通过 Humble 专项。

### 首组计划的可消费顺序

1. **1007已交。** 消费平台/provider规范和13份官方IDL输入，使用归档的Humble双端证据作回归基线。
2. **1008、1009 已按序交付。** 1009 使用 1008 正式生成物完成真实 ROS 联调。
3. **1010 已交付。** 干净工程通过 colcon/ament 安装，已核同源 AV/A2R 功能、所有权与复制计量。
4. 1018→1019：分别交官方基础套件与turtlesim完整普通Auto CLI教程，独立复审后按未来授权落主，成为1011消费者输入。
5. 1011→1012：真实传感器工作流、AutoUI、负载/长稳与Autonix终验；保留原R06-10..12。

官方样本矩阵和源码依据见[Design57 §11](../57-auto-ros2-sdk.md#11-官方示例首组合同2026-11-12增补仅规划)。1010不依赖1018/1019；1011依赖1019；1012同时核两份官方收据，不形成consumer→SDK倒置。

## 5. v0.6与后续

v0.6必做以Design57 R06-01..12为准：标准/自定义类型、Topic/Service/Action、参数/QoS/时间/资源、AV/A2R、ROS工具/包、真实任务＋AutoUI、Autonix与可量化运行质量。tf2/Lifecycle/业务封装若为首工作流所必需，由1007显式指定1011切片；不是要求v0.6完整重写这些库。

后续候选：多发行版/多RMW、非首验ARM/边缘GPU、更多设备、完整tf2/Lifecycle封装、AGE空间工具、零拷贝/共享内存、系统/Agent代理、多机器人运维、安全扩面、算法与micro-ROS。首业务强制要求的安全/硬件能力不能机械标后续。后续不自动承诺v0.7全交。

### ROS数据专门适配（v0.6必做）

采用小消息Auto原生 `type`、大载荷类型化视图，执行[Design57 §12 DP-01..08](../57-auto-ros2-sdk.md#12-ros2传感器数据的专门适配与低复制合同2026-11-12仅规划)。

1. **1007 → 1008/1009。** 1007冻结正式输入、平台、计量窗口与预算。1008从ROSIDL生成类型、表示和布局事实。1009可按同一合同并行准备，真实联调消费1008已审已落主的产物。
2. **1009 → 1010。** 1009交借用作用域、跨 `await` 持有owner并重借、收发和释放合同。原生buffer不能保活时，由允许复制的策略物化一次，其他队列或FFI边界复用这份载荷。仅借用的请求在无法保留时具名拒绝。
3. **1010 → 1011/1012。** 用同一普通Auto源码在Linux真实运行AV和新A2R，双向对照独立原生ROS节点。分别核字段/字节、过期访问、取消/关闭和资源终态，并记录实际载荷复制、分配、编码和批量调用。借用/保留案核零额外载荷复制，强制回退案核一次，正常typed路径核SDK额外重编码为零。1011用真实传感器工作负载测量，1012汇总发行与独立反例证据。

本机Humble/Fast DDS的RMW loan按1007收据标为不支持。SDK收到原生载荷后的视图另行计量，外部C/RMW记 `unknown`。普通热路径沿用零额外深复制，允许复制的回退走显式一次物化。通用布局、发布缓冲和全量验收由下游继续，ACE通用缺口回对应owner。

## 6. 验收和执行纪律

各Plan §6/7以真实对端、类型oracle、状态/资源反例与固定职责组验证。1007的WSL收据作为既有证据，后续Linux验证按仓规在专用Linux环境执行。下游候选经过独立复审与同源落主后供后续计划消费，turtlesim GUI沿1019的显示环境与授权门执行。

实施时一Plan一worktree：`D:/autostack/.wt/lang-<NNN>/auto-lang`，分支`plan-<NNN>-dev`；SDK/UI/发行仓使用同组、当地规则与所属owner计划。材料仅`D:/autostack/plan-artifacts/plan-<NNN>/`，merge折叠摘要到Plan后按现行保留政策核路径清理；不建junction/symlink。

最终专项收据包含R06逐行结果、源/接口/工具链/镜像hash、实际平台设备与未测组合、用例数与排除、性能/长稳数据、真实安装更新恢复、复审结论。1007–1010 的底座与初步 SDK 验收已入库，完整示例、工作流与发行验收仍待执行。

r1历史文档检查：8份新增设计/路线/Plan的本地引用、6个唯一计划号与依赖DAG、36项任务/36项AC、12行required矩阵、9个引用固定组名称均核对通过；相关已跟踪文档diff whitespace检查通过。该记录仅为文档一致性核验，不是SDK测试或独立功能复审。共享检出的他方WIP及后续分配计划号未改写、未纳入本专项提交；本轮未提交。

2026-11-12 r3文档检查：8份Plan的63项任务与metadata计数一致，1007原2项完成保留；11个标准章节、本地引用、Markdown表格列、唯一计划号和依赖DAG通过；R06-01..12与OF/TS各5行完整。新增1018/1019均drafting、0进度；1007仍executing。仅检查文档，未运行ROS/cargo/GUI、未创建新实施树、未合并或发布。

2026-11-12 r4数据合同检查：8份Plan共64任务，保留1007原2项完成；R06十二行、DP八行、各基础计划AC-DATA/V-DATA/SD-DATA映射、本地引用/表格/依赖DAG通过。新增A08及数据计量/借用/loan负控均未执行；1007 worktree保持原干净提交，无ACE核心或上游改动。本轮仅规划，不合并。

2026-11-13 r5：1007整体depends_on已登记967/968/969/978；它描述整项完成依赖，不阻独立A批。B按实际能力切片核已审已落主来源，M1 tag/F0有限切片均不替所需能力；无需反等ACE整个M2最终签章。任务总数64、已完成2项保持，无运行/代码/merge动作。

2026-11-25：Design57 §12与1008/1009/1010 r4更新数据表示、借用与所有权、复制回退及Linux AV/A2R验收合同。计划进度和既有任务/依赖保持，新增测试义务全部待实施。
