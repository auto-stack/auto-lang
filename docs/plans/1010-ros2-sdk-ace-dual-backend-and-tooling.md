---
plan_id: PLAN-1010
status: drafting
feature_name: ROS2 SDK的ACE双端与工程工具
author: [Codex]
created_at: 2026-11-12
updated_at: 2026-11-25
plan_revision: 4
current_step: 0
total_steps: 6
depends_on: [PLAN-1008, PLAN-1009]
supersedes_spec_components: []
new_spec_components: [docs/specs/ros2-sdk/ace-tooling-and-packaging.md]
touched_goals: []
---

# [PLAN-1010] ROS2 SDK的ACE双端与工程工具

## 0. 变更摘要

2026-11-25 r4：冻结同一Auto源与生成接口在Linux AV/A2R的收发、作用域、跨 `await` owner、复制回退和计量验收，细化V-DATA、AC-DATA、SD-DATA及原T-01..04。状态仍为drafting 0/6。

2026-11-12 r3数据路径增补：用户要求针对ROS2数据专门适配并减少复制/序列化，纳入Design57 §12 DP-01..08。本轮只修合同，不运行新探针、不改ACE核心/上游，不放宽M1-TAG或当前不合并限制；原任务/AC与历史证据保留，旧功能绿不核销新增计量/生命周期义务。

2026-11-12 r2：仅规划修订，接入官方基础示例/1018和turtlesim/1019的职责、类型与验收接洽；原T-01..06、AC-01..06、SD-01及全部R06义务保留，未实施。

2026-11-12 r1，仅规划，0/6未执行。用户要求面向实际工作的SDK专项设计与阶段路线，暂不实施；不授权建仓/worktree、探针、接口生成/SDK、构建、设备/GUI运行、提交、merge或发布。本次只写设计/计划与导航，未来任务的命令/证据均为拟议。

设计权威：[Design57](../design/57-auto-ros2-sdk.md)；[R0–R5路线](../design/strategy/ros2-sdk-delivery-roadmap.md)。本包负责R06-01/08/09；不能以bridge demo代required，也不削ACE/AGE/Linux原门。

## 1. 目标

交付§8中本包独立结果，以§6可观察oracle验证。非目标：本包之外的其他阶段、所有平台排列、新机器人算法、自制DDS、legacy兜底、未经批准跨仓代码改动。所有义务仍required，未执行/环境限制不计PASS。

## 2. 架构方案

1008/1009正式来源；967真实A2R FFI腿、969执行宿主、978构建/SDK与Linux目标能力。967/F0或emit-only不代替真实A2R运行。

普通Auto源码→公共SDK→受检FFI/provider→真实ROS2；类型/线程/资源/错误语义与Design57一致。SDK承载目录为新目标，1007冻结前不伪造现存路径。分包协作复用同一合同，独立review前后只消费已审已落主正式接口，不消费他方分支tip。

## 3. 技术栈

Auto/ACE AV、新A2R、Rust/C-compatible宿主shim、ROSIDL与原生ROS工具；Autonix为NixOS＋COSMIC。具体ROS/RMW/toolchain/provider版本及runner由1007固定。非代码构建输出/外部消费者均显式指定统一材料scope。

## 4. 需求分析与背景调查

2026-11-25授权仅限设计与计划修订。核查基线 `1dd0991d3`。已交的[A2R外库工程合同](../specs/auto-a2r/project-runtime-and-distribution.md)仍限定已验证的Rust shim形状。现有[工程与SDK规范](../specs/ace-migration/m2-build.md)将Linux验证列为NOT_RUN。T-01按正式来源重核两端通用视图、owner和真实Linux工程接缝。

授权：2026-11-12本轮只规划、暂无实施授权，未指定工期、模型或预算。调查语言HEAD e6fb5855bab3fa103e41502833d37c6b440c00be；主检出存在他方文档WIP，不能将其统称本Plan改动或已交来源。

取材：[Specs总览](../specs/overview.md)、[ABI事实](../specs/auto-abi/shared-interface-and-scalar-bridge.md)、[装配现状](../specs/stdlib/design/ace-binding-and-assembly.md)、[M2分母](../specs/ace-migration/m2-denominator.md)。现状仅有限模块/Windows ABI；Linux/ROS完整能力不能从旧Spec推导。已实读宿主入口experimental/ace/crates/av-core/src/host.rs（console/1）和experimental/ace/crates/a2x-rust/src/provider.rs（a2r.foreign-unsupported）；它们是未来接入锚，不宣称今天已接ROS。

外部/跨仓来源、Autonix ROADMAP blob及有效范围见Design57 §2。跨仓仅只读，不修改ACE/AGE/发行owner已批准在途合同。正式开工重核当前commit/模块与当地AGENTS。

## 5. 详细设计

采用Design57 §3/5规定的类型身份、状态、资源/时钟不变量。所有公开入口必须可命名诊断缺失provider/错版本/超预算，错误不能退成成功空值。以下任务对可执行路径和证据闭合负责。

### 官方示例消费者出口（r2增补）

1018/1019正式消费本包公开SDK、普通Auto源码执行、接口产物、依赖锁与安装机制。T-02/03交可复用的AV/A2R/ROS工程入口，T-04用一个非示例特判的普通公共SDK消费者证明真正执行和干净安装；完整官方OF/TS套件交由1018/1019负责。禁止在本包前置写“必须先通过1018/1019”，1010→1018→1019无反向边。两端共用Auto源码/类型事实，不能以a2py/rclpy shell代Auto求值或借旧AutoVM/A2R通过；示例作者不手抄ABI/manifest。

### AV/A2R 数据路径与同源验收

- 使用1008生成的小消息原生 `type`、大载荷类型化视图和1009的生命周期合同。AV经受检owner及批量访问入口，新A2R经受检FFI或等价crate adapter。两端以同一公开API、同一普通Auto源码、生成产物、消息字节、QoS、资源预算和原生独立对端执行。冷构建与SDK安装后都核对生成身份、provider与实际依赖闭包。
- 两端保持相同的字段/字节、诊断分类及所有权规则。原借用在退出、移交或挂起后不得继续读，取得可保活owner后恢复时重借。验证允许复制时只物化一次、仅借用模式具名拒绝，以及真正发布后原写视图不能再用。正控有实际回调/挂起点、消息收发和队列释放，负控核阶段与资源终态。
- 在普通无变换场景，借用/保留路径逐端观测零额外载荷深复制，强制回退路径逐端观测一次，正常typed路径逐端观测零SDK额外重编码。按[Design57 §12](../design/57-auto-ros2-sdk.md#12-ros2传感器数据的专门适配与低复制合同2026-11-12仅规划)分开记录元数据、载荷复制/字节、分配、编码/字节、批量FFI调用、延迟和驻留。独立核原生基线，受控额外复制或重编码验证计量能发现增量。未观测项记unknown，验收必需项待验证，偏离冻结预算按原规则处置。DDS必要序列化和实际RMW loan能力另列。

T-01冻结批准的专用Linux环境、真实AV和新A2R运行入口、收发语料与计量方式。由AV与编译后的A2R产物分别实跑，保留两端各自的来源和收据。通用视图/owner/FFI接缝缺失回上游967/968/969/978对应owner。

### 规范增量

| delta_id | add/modify/retire | target | before/after rule | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | add | docs/specs/ros2-sdk/ace-tooling-and-packaging.md（拟新增） | 当前无此已交SDK规范；交付后记录本包受验行为/支持与拒绝集、owner/真实入口/证据 | 仅沉淀实际通过能力，不把规划伪装current-state | AC-01..06 |
| SD-DATA | add | docs/specs/ros2-sdk/ace-tooling-and-packaging.md（拟新增部分） | 记录Linux同源AV/A2R入口、适用发布工件、借用和回退的双端观测、收发复制与编码计量及拒绝证据 | 用户从公开SDK获得相同数据和资源语义，实际代价可核 | AC-DATA |

目前不修改canonical Specs。若1007最终另定SDK承载仓，开工前修订SD-01为实际owner的canonical目标，保留本仓引用指针，不能双份手维护；review核最终增量与来源。touched_goals留空：未在现有goals.md核到ROS正式目标ID，不凭旧伞形文档的GOAL-021写不存在关联。

## 6. 测试设计

内部工作验证由实现者负责；T-05独立上下文复审，不把自测当独立review；最终角色/工具在实施前记录，本次不派agent。拟补充用例由T-02..04建立可运行入口，目前全部未执行：

| Case ID / AC | invariant / input | entrypoint / producer→consumer | observable oracle | coverage boundary |
|---|---|---|---|---|
| V-DATA / AC-DATA | 同一Auto源跑小消息字段及Image/PointCloud2批量收发。保留合法stride/padding/异端序和错布局负控 | T-02公开AV/A2R资源和视图入口，T-03安装，T-04从干净工程运行AV及A2R编译产物 | 原生独立对端核两端字段、指定行/列、有效载荷和原样转发hash，错误在越界读取前出现。增大同一批量访问块的元素数，核FFI派发次数保持不变 | 拟议，收和发各有实际观察 |
| V-DATA-OWNERSHIP / AC-DATA | 原借用逃逸、真实挂起后重借、过期代次、关闭/取消竞争、仅借用拒绝及发布后重用 | T-02/03供同一公共源，T-04执行双端借用/owner与资源反例 | 两端同样在实际访问前拒绝失效视图，保活owner恢复后读值正确；原生归还/销毁事件恰一次，队列和会话无残留 | 拟议；两端分别报告编译拒绝或运行拒绝的阶段 |
| V-DATA-MEASURE / AC-DATA | 存在可安全借用或保留的载荷、强制禁止保留并允许复制、显式clone，以及额外单次复制/重编码的计量负控 | T-02/03提供可追踪真实FFI、队列和发布入口，T-04运行双端及原生基线 | 两端各核payload来源、身份/字节及真实分配与调用追踪。普通借用/保留0次、受控回退1次SDK额外载荷复制，正常typed路径0次SDK额外重编码；故意多一次会被观测并使目标核验失败 | 拟议；SDK与DDS分账，RMW loan按实际profile记录 |
| V-01 / AC-02 | 同源两端：项目自定义Topic/Service/Action及错态 | T-02公开AV和新A2R入口 | 真实运行结果/错误/关闭状态等价；无legacy注册/链接/调用fallback | 首版AV/A2R，不承诺AC/A2C ROS支持 |
| V-02 / AC-03 | 工程工具：干净colcon工作区/依赖锁、remap/YAML、录放 | T-03构建/ros2 run/launch/原工具 | 无需开发者路径；CLI发现、参数生效、rosbag回放和RViz可消费相应消息 | RViz/Gazebo工具复用，不是替代实现 |
| V-03 / AC-04 | 装配拒绝：缺类型支持/host库、错ABI、旧接口缓存 | T-04安装后消费者 | 明确拒绝/准确诊断，不静默加载旧provider，不生成可误报成功包 | 冻结平台/安装布局 |
| V-07 / AC-07 | 普通SDK消费者/生成类型及打包后环境 | T-02/03公开AV/A2R/colcon入口→T-04干净消费者 | 真正Auto执行并调用同公共provider，缺包/错类型支持命名拒绝；1018/1019可按文档消费且无反向依赖 | 不以极少用例核销完整OF/TS套件 |

职责组候选：ace-source ace-host ace-a2x ace-rust-lowering ace-stdlib，视图/执行入口涉及ace-av，工程装配涉及ace-m2-build，修改自动FFI则补ace-foreign-contract ace-abi。组名见scripts/test-groups.toml。开工按实际修改选完整职责组及必要下游，命令形式为 `cargo t <组名...>`。SDK专属原生/设备用例命令由1007冻结，T-01消费并校验。父exit0不代子项终态，零选择失败；保留列用例/实际执行/条件排除、环境红/重放绿及准备/发现/运行/清理时间。本轮只做文档检查。

## 7. 验收标准

| AC | owner_stage | outcome / method |
|---|---|---|
| AC-DATA | work | T-02/03/04在冻结Linux环境用同一Auto源及生成接口，分别通过AV与新A2R运行V-DATA、V-DATA-OWNERSHIP和V-DATA-MEASURE。每端单独交收发结果、独立对端oracle、模式与释放终态、复制/分配/编码和FFI计量；保留unknown、未跑行及预算差额 |
| AC-01 | work | T-01前置、真实路径/命令、版本/拒绝集与分母已冻结；有具名可消费来源，无未决事实被默认成通过 |
| AC-02 | work | T-02结果按§8产生真实输入→输出/状态证据，V-01及相应正控可重放 |
| AC-03 | work | T-03结果按§8及V-02实际消费者核验，不能只schema/emit/mock通过 |
| AC-04 | work | T-04/V-03及本包所有必需反例、资源预算/完整职责组与必要集成实际通过；未执行项不计PASS |
| AC-05 | review | 独立核AC-01..04、AC-07、AC-DATA及所承R06行、实际diff/候选，遗漏/延期/workaround、warning/format/debug print及SD-01/SD-DATA逐项有结论；未批准缺项不得pass |
| AC-06 | merge | 合入来源与受验身份一致，规范和Plan摘要可追踪，产物路径对账/guard/清理完成；不以merge阶段补做实现正确性 |
| AC-07 | work | §5官方首组接洽与V-07在原T-02/03/04范围通过；T-05独立核它与原AC，原职责不缩减 |

本包原work任务同时承担§5/§6/AC-DATA，具体owner为T-02/03/04；review逐项核新增数据义务，不改变未受影响证据的适用性。

## 8. 执行步骤

实施前如有原生TODO工具，登记下表任务ID。

| Task | owner_stage | dependencies | action / affected paths / result | AC / verification |
|---|---|---|---|---|
| [ ] T-01 | work | §2正式前置；未来实施授权 | 核定同源SDK类型/API/provider、AV和新A2R、包布局/ABI/库搜索路径、正式Linux runner和无legacy约束；冻结同源收发输入、原生对端、实际挂起点及计量窗口；记录真实SDK路径、命令和上游缺口 | AC-01；核合同/实际路径/命令/正式来源 |
| [ ] T-02 | work | T-01 | 接入AV开发宿主和新A2R发布adapter、预编译host/依赖锁、错误与资源关闭。共用1008/1009类型、批量视图与owner合同，用两端真实入口运行同一普通Auto源 | AC-02、AC-DATA；V-01、V-DATA、V-DATA-OWNERSHIP |
| [ ] T-03 | work | T-02 | 交付package.xml/ament索引/colcon install、ros2 run/launch、remap/YAML、rosbag2录放及RViz2互通。将host/provider/type support核进运行闭包，供安装后的两端原样重放数据用例 | AC-03、AC-DATA；V-02、V-DATA |
| [ ] T-04 | work | T-03 | 干净消费者重建/安装/运行/修改/再运行，验证失效、缺provider/库/错版本、退出重启和原生工具发现；跑同源双端收发/生命周期/计量反例和受影响完整组，交1011/1012实际收据 | AC-04、AC-DATA；V-03、V-DATA、V-DATA-OWNERSHIP、V-DATA-MEASURE |
| [ ] T-05 | review | T-01..04 | 在同一权威实施树独立审查全部AC/R06责任与SD-01；扫描未经批准延期/workaround，新增具名债候选记入docs/plans/KNOWN-DEBT-AND-RISKS.md；运行必要定向反例，记录冻结revision/commit | AC-05；独立review收据，不能由实现者自测替代 |
| [ ] T-06 | merge | T-05 pass及后续merge授权 | 核已审来源合入、沉淀受验规范/Plan摘要，交下游；材料全路径对账，guard clean后清理唯一树/分支与scope，按本仓archive路径归档 | AC-06；来源/摘要/hash/清理收据 |

未来唯一语言worktree：D:/autostack/.wt/lang-1010/auto-lang，分支plan-1010-dev；本轮不创建。跨仓若需实现，由1007绑定同组真实仓/当地Plan与owner后再建，禁止junction/symlink。测试/生成代码等计划材料仅D:/autostack/plan-artifacts/plan-1010/，开工登记owner/用途/在途；正常构建可在专属worktree，确需外置target只在该scope。收尾摘要折叠进Plan后删scope，未知归属fail-closed，不创建attachments或其他证据目录。

## 9. 复审记录

2026-11-25 stage=new，PLAN-1010 r4，outcome=pass（规划静态核查）。细化T-01..04、AC-DATA、V-DATA、V-DATA-OWNERSHIP、V-DATA-MEASURE、SD-DATA。原任务、AC/SD身份和前置未变，全部功能验收待执行。下一步待1008/1009与Linux正式接口及实施授权后核T-01。

2026-11-12数据合同交接：stage=new，revision=3，仅文档修订；新增V-DATA/AC-DATA/SD-DATA，全部未执行。保留历史完成标记/原红/限制；不声明新计量、零拷贝或安全借用通过。

2026-11-12规划交接：stage=new，revision=2；本轮仅修合同，未运行新增样例。保留原进度/原证据，新增官方覆盖未执行，功能独立review/merge仍pending。next=按当前授权/正式依赖继续，未授予新Plan实施或GUI权限。


2026-11-12：stage=new，revision=1，outcome=pass（仅草案合同完整性/文档交接，非功能独立review或可开工PASS），execution_authorized=false；next=保持drafting，取得实施指令后先核§2/§10和T-01前置。新增T-01..06/AC-01..06/SD-01，全部未执行。正式T-05/06无证据，未reviewed/archived。

## 10. 待澄清事项

精确生成器/包/runner命令消费1007，所有新入口由本包实现后才计为可运行；跨仓工具写面先绑定当地owner。

这些决定有具名任务owner，不为本次规划追加确认流程；影响依赖工作的事实未定则不执行相应腿。首阶段不得据“范围冻结”自行删Design57 required；新增平台/验收语义改变须修约，保留旧结果与理由。
