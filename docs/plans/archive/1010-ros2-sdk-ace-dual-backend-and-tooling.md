---
plan_id: PLAN-1010
status: archived
feature_name: ROS2 SDK的ACE双端与工程工具
author: [Codex]
created_at: 2026-11-12
updated_at: 2026-12-13
plan_revision: 5
current_step: 6
total_steps: 6
depends_on: [PLAN-1008, PLAN-1009]
supersedes_spec_components: []
new_spec_components: [docs/specs/ros2-sdk/ace-tooling-and-packaging.md]
touched_goals: []
---

# [PLAN-1010] ROS2 SDK的ACE双端与工程工具

## 0. 变更摘要

2026-12-13 交付 6/6。承接 1008 接口与 1009 运行时，普通 Auto 源已在 Humble x86_64 Linux AV 与新 A2R 实跑。同包安装、ROS 工具、依赖准入与大载荷验收完成，安装 23/23、原生与双端计量 50/50。后续 1018/1019 接示例，1011/1012 接工作流、设备与发行。

2026-12-12 r5接收1007正式交付。以Linux glibc装载、已交Humble双端回归、978工程装配为基线，明确本包交公共SDK与仓外工程验收。状态为drafting 0/6。

2026-11-25 r4：冻结同一Auto源与生成接口在Linux AV/A2R的收发、作用域、跨 `await` owner、复制回退和计量验收，细化V-DATA、AC-DATA、SD-DATA及原T-01..04。状态仍为drafting 0/6。

2026-11-12 r3数据路径增补：用户要求针对ROS2数据专门适配并减少复制/序列化，纳入Design57 §12 DP-01..08。本轮只修合同，不运行新探针、不改ACE核心/上游，不放宽M1-TAG或当前不合并限制；原任务/AC与历史证据保留，旧功能绿不核销新增计量/生命周期义务。

2026-11-12 r2：仅规划修订，接入官方基础示例/1018和turtlesim/1019的职责、类型与验收接洽；原T-01..06、AC-01..06、SD-01及全部R06义务保留，未实施。

2026-11-12 r1，仅规划，0/6未执行。用户要求面向实际工作的SDK专项设计与阶段路线，暂不实施；不授权建仓/worktree、探针、接口生成/SDK、构建、设备/GUI运行、提交、merge或发布。本次只写设计/计划与导航，未来任务的命令/证据均为拟议。

设计权威：[Design57](../../design/57-auto-ros2-sdk.md)；[R0–R5路线](../../design/strategy/ros2-sdk-delivery-roadmap.md)。本包负责R06-01/08/09；不能以bridge demo代required，也不削ACE/AGE/Linux原门。

## 1. 目标

交付§8中本包独立结果，以§6可观察oracle验证。非目标：本包之外的其他阶段、所有平台排列、新机器人算法、自制DDS、legacy兜底、未经批准跨仓代码改动。所有义务仍required，未执行/环境限制不计PASS。

## 2. 架构方案

1007于2026-12-09以r24、24/24归档，实现 `cbdd0622fc`、规范 `98235ae3d2`。消费[平台与provider规范](../../specs/ros2-sdk/platform-and-provider.md)、[官方示例输入规范](../../specs/ros2-sdk/official-example-input.md)和[归档收据](1007-ros2-sdk-platform-and-provider-contract.md)。 由1008和1009已审已落主的同版类型/运行时作为本包进入条件，并复用967/969/978实际交付与1007 Linux扩展。

SDK承载仓按1007冻结为独立兄弟仓 `D:/autostack/auto-ros2`，当前未建仓。本次仅更新文档。实施需确认当地Plan/owner及同组worktree，ROS依赖留在SDK仓。

## 3. 技术栈

Auto/ACE AV、新A2R、Rust/C ABI宿主shim、ROSIDL与原生ROS工具。ROS/RMW/provider沿1007的Humble基线，本包T-01核验证环境和具体工具入口。非代码构建输出与外部消费者均显式指定统一材料scope。

## 4. 需求分析与背景调查

2026-12-12用户授权仅限路线与计划修订。核查基线 `c168588c30`。已有 `crates/abi/src/rust_provider.rs` 的 `inspect_rust_elf_cdylib` 和Linux glibc装载、`crates/m2-build/src/compat.rs` 的 `TargetAxis::host()` 与 `crates/m2-build/src/driver.rs` 的 `build_sdk`/`install_sdk`/`run_sdk` 接缝。`crates/abi/tests/p1007_phase_b_linux_contract.rs` 提供同源AddTwoInts客户端和64 KiB/1 MiB Image的AV/A2R回归。1007的Aunix VM证据限无ROS依赖的provider装载，完整Aunix Humble环境与RK3588/S100P实测归1012。`ace-native` 事件/视图仍具名 `ERR_UNSUPPORTED`，本包范围为AV和A2R。

## 5. 详细设计

采用Design57 §3/5规定的类型身份、状态、资源/时钟不变量。所有公开入口必须可命名诊断缺失provider/错版本/超预算，错误不能退成成功空值。以下任务对可执行路径和证据闭合负责。

### 官方示例消费者出口（r2增补）

1018/1019正式消费本包公开SDK、普通Auto源码执行、接口产物、依赖锁与安装机制。T-02/03交可复用的AV/A2R/ROS工程入口，T-04用一个非示例特判的普通公共SDK消费者证明真正执行和干净安装；完整官方OF/TS套件交由1018/1019负责。禁止在本包前置写“必须先通过1018/1019”，1010→1018→1019无反向边。两端共用Auto源码/类型事实，不能以a2py/rclpy shell代Auto求值或借旧AutoVM/A2R通过；示例作者不手抄ABI/manifest。

### AV/A2R 数据路径与同源验收

沿用1007的ELF/目标/ABI准入、事件与视图能力、关闭和计量基线。T-02/03用1008/1009公开SDK把这些接缝串到干净ROS工程，新增colcon/ament安装、实际依赖闭包、`ros2 run/launch`、参数/remap、录放和原生工具接入。T-04复跑1007可适用的原样基线，并单独验证安装后的公开入口、用户提供载荷的发布、跨挂起重借和额外复制对照。4 MiB与PointCloud2列入通用样本双端验收，C/RMW内部仍记 `external_c_rmw_allocs=unknown`。

- 使用1008生成的小消息原生 `type`、大载荷类型化视图和1009的生命周期合同。AV经受检owner及批量访问入口，新A2R经受检FFI或等价crate adapter。两端以同一公开API、同一普通Auto源码、生成产物、消息字节、QoS、资源预算和原生独立对端执行。冷构建与SDK安装后都核对生成身份、provider与实际依赖闭包。
- 两端保持相同的字段/字节、诊断分类及所有权规则。原借用在退出、移交或挂起后不得继续读，取得可保活owner后恢复时重借。验证允许复制时只物化一次、仅借用模式具名拒绝，以及真正发布后原写视图不能再用。正控有实际回调/挂起点、消息收发和队列释放，负控核阶段与资源终态。
- 在普通无变换场景，借用/保留路径逐端观测零额外载荷深复制，强制回退路径逐端观测一次，正常typed路径逐端观测零SDK额外重编码。按[Design57 §12](../../design/57-auto-ros2-sdk.md#12-ros2传感器数据的专门适配与低复制合同2026-11-12仅规划)分开记录元数据、载荷复制/字节、分配、编码/字节、批量FFI调用、延迟和驻留。独立核原生基线，受控额外复制或重编码验证计量能发现增量。未观测项记unknown，验收必需项待验证，偏离冻结预算按原规则处置。DDS必要序列化和实际RMW loan能力另列。

T-01冻结批准的专用Linux环境、真实AV和新A2R运行入口、收发语料与计量方式。由AV与编译后的A2R产物分别实跑，保留两端各自的来源和收据。通用视图/owner/FFI接缝缺失回上游967/968/969/978对应owner。

可重放的上游测试为 `cargo test -p ace-abi --test p1007_phase_b_linux_contract`（live Humble另选 `-- --ignored --test-threads=1`）与 `cargo test -p ace-m2-build --test p1007_linux_sdk`。二者已有1007归档收据，后续在专用Linux环境按适用入口重放。公开SDK、安装闭包与大载荷的本包用例均待实施。

### 规范增量

| delta_id | add/modify/retire | target | before/after rule | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | add | docs/specs/ros2-sdk/ace-tooling-and-packaging.md（拟新增） | 当前无此已交SDK规范；交付后记录本包受验行为/支持与拒绝集、owner/真实入口/证据 | 仅沉淀实际通过能力，不把规划伪装current-state | AC-01..06 |
| SD-DATA | add | docs/specs/ros2-sdk/ace-tooling-and-packaging.md（拟新增部分） | 记录Linux同源AV/A2R入口、适用发布工件、借用和回退的双端观测、收发复制与编码计量及拒绝证据 | 用户从公开SDK获得相同数据和资源语义，实际代价可核 | AC-DATA |

本轮只更新设计与计划。SD-01/SD-DATA为交付后拟沉淀的规范，沿1007的独立SDK仓边界在实施时核实际owner和文档归属。touched_goals保留现值。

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
| AC-DATA | work | T-02/03/04在冻结Linux环境用同一Auto源及生成接口，分别通过AV与新A2R运行V-DATA、V-DATA-OWNERSHIP和V-DATA-MEASURE。以1007的64 KiB/1 MiB收发为对照，另交4 MiB与PointCloud2的公开入口证据。每端单独交收发结果、独立对端oracle、模式与释放终态、复制/分配/编码和FFI计量，保留unknown、未跑行及预算差额 |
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
| [✅] T-01 | work | 1008/1009已审已落主的同版产物；未来实施授权 | 核1007 Linux glibc provider与978 SDK装配接缝、目标/ABI/依赖和Humble对端，冻结干净消费工程、真实AV/A2R入口、收发/时钟/计量与负控，核当地产品仓及命令 | AC-01；沿用1007回归，登记本包新增验收入口 |
| [✅] T-02 | work | T-01 | 接入AV开发宿主和新A2R发布adapter、预编译host/依赖锁、错误与资源关闭。共用1008/1009类型、批量视图与owner合同，用两端真实入口运行同一普通Auto源 | AC-02、AC-DATA；V-01、V-DATA、V-DATA-OWNERSHIP |
| [✅] T-03 | work | T-02 | 交付package.xml/ament索引/colcon install、ros2 run/launch、remap/YAML、rosbag2录放及RViz2互通。将host/provider/type support核进运行闭包，供安装后的两端原样重放数据用例 | AC-03、AC-DATA；V-02、V-DATA |
| [✅] T-04 | work | T-03 | 干净消费者重建/安装/运行/修改/再运行，检查失效、缺provider/库/错版本、退出重启与原生工具发现。复跑1007适用基线，分别核公开SDK双端收发、4 MiB/PointCloud2、生命周期、强制物化和计量反例，跑受影响完整组并交后继实际收据 | AC-04、AC-DATA；V-03、V-DATA、V-DATA-OWNERSHIP、V-DATA-MEASURE |
| [✅] T-05 | review | T-01..04 | 在同一权威实施树独立审查全部AC/R06责任与SD-01；扫描未经批准延期/workaround，新增具名债候选记入docs/plans/KNOWN-DEBT-AND-RISKS.md；运行必要定向反例，记录冻结revision/commit | AC-05；独立review收据，不能由实现者自测替代 |
| [✅] T-06 | merge | T-05 pass及后续merge授权 | 核已审来源合入、沉淀受验规范/Plan摘要，交下游；材料全路径对账，guard clean后清理唯一树/分支与scope，按本仓archive路径归档 | AC-06；来源/摘要/hash/清理收据 |

未来唯一语言worktree为 `D:/autostack/.wt/lang-1010/auto-lang`，分支 `plan-1010-dev`。开工时按1007冻结的产品仓边界核同组 `auto-ros2` 路径、当地Plan与owner，禁止junction/symlink。测试/生成代码等计划材料仅放 `D:/autostack/plan-artifacts/plan-1010/`，按仓规登记、汇总与清理。

### 执行登记

2026-12-13 用户要求按序完成 1008..1010。1008/1009 已审合入归档。采用 C:/Users/zhaop/.codex/worktrees/lang-1010/{auto-lang,auto-ros2} 与 codex/plan-1010-dev，主检出仅簿记。用户允许 Ubuntu-22.04 Humble WSL 专项、独立 2 构建线程、/home/visus/.cache/auto-ros2-1010 临时构建缓存。证据 D:/autostack/plan-artifacts/plan-1010。实施 Codex，独立复审 review1010。Windows 固定组继续排除 Linux 和 WSL。

T-01 语言 594f6dc647、SDK 69288de。复用 1008 不可变 schema、1009 EventView 和 F0 自动 shim，ACE AV scheduler 与 ace-a2x-rust 同源，按 TargetAxis::host 与 ELF 定义准入，A2R 生成独立带相对 rpath 的 ELF。Humble Fast DDS loopback，C/RMW unknown。冻结 64 KiB/1 MiB/4 MiB Image、PointCloud2 填充与大小端、普通 task 等待和帧端口、C++/rclpy 原生对照。工程按 ament_cmake 包和独立 SDK 工具安装，显式复验 1007 适用入口。无 ACE 核心修改。

## 9. 复审记录

2026-12-13 stage=merge outcome=pass。SDK 742ac11，语言 e5f7764423，已核主线同源。四提交 range-diff 等价，语言落主 e0e793625a→e5f7764423 仅承接并行文档，受验依赖无差异。双仓 ff-only，wt-guard clean，删除双树、分支和空组。核无活动占用。WSL /home/visus/.cache/auto-ros2-1010 覆盖 cargo、target、p1007、colcon、app/clean、checks、check-build、relocated/delivery/repair1、日志与 tmp，删除 23623 文件 4824226470 逻辑字节和 6 个内部链接，5.490s。D:/autostack/plan-artifacts/plan-1010 包含仓外消费者、registry.tar 和日志，guard clean，删除 28 文件 536678714 字节。无其他遗留与持有。批量回归独立收据。 [交付报告](../../reports/plan-1010.md)。

2026-12-13 stage=review，review_scope=final，r5，outcome=pass，独立 Codex review1010。SDK 742ac11、语言 e0e793625a。初审 needs_fix 的目录冲突、退出截断与显式依赖均已修复。独立 domain 101 实核 repair1 运行锁 e1adbc70 与 provider、打包器、项目声明、matrix、cost 同源。预制构建检查保留名拒绝、无 main/generated.rs 泄漏，退出状态 4/4 共 2.747s。定向重放 7/7，matrix-native 1.239s、matrix 双端 1.285/1.290s、fallback 双端 1.352/1.026s、cost 双端 0.679/1.167s，发现 0.002..0.004s，WSL 调用 11.9s 含清理。核对 23 项结果、50 轮计量与日志摘要，复用工具录放与 RViz 订阅证据，未重复 GUI 和批次。AC-01..05/07/DATA、R06-01/08/09 与 SD-01/SD-DATA 闭合。两仓 diff --check、Rust 格式通过，未发现遗漏、绕过、未批准延期或新增未决债。C/RMW 分配未知，无像素验收，保留并发长尾。 [正式复审](../../reviews/plan-1010.md)。待 T-06。

2026-12-13 stage=review r5 独立 review1010 初审 7201ccc / 5a099683a0，needs_fix。domain 101 重放 matrix、cost、lifecycle 双端及 runtime/overlay 8/8（0.627..1.474s/项），同名目录冲突、状态截断、包依赖遗漏影响 AC-02/03/04/07。修复进入 repair-1。

2026-12-13 stage=work repair-1。SDK 742ac11c8a645a94ea031ca5589217b7a91f5315，规范 e0e793625a51f03484abfe26f6642bfa65dfc0f7。生成树独立，保留 interfaces.at，package.xml 补齐接口，非 0..255 退出统一返回 1。host 重建 44.667s，末次 SDK 与 colcon 5.341/5.494s，auto_bundle 与搬迁 repair1 逐文件相同，runtime.json SHA256 e1adbc7062dfd090dda1844b24a264198aaf8b45f0d3e91a36e3ebbe8d5b1a17。tools/check-package-build 3.330s 证实拒绝保留名、package/previous 均可重复构建且无源文件泄漏。tests/package_status.py 4/4 耗时 5.943s，双端 256→1。首轮断言诊断误加扩展名已改。ROS 工具首次 rviz-av 4s 等待超时，改先等 RViz 订阅再启动定时 relay。bag-av 需先有 publisher 才能发现，保留并行等待。Windows 并发编译高负载下 rviz-av 再次 4s 未发现订阅，未放宽 10s 门。

DP-07/08 补证。ros_same_payload 对同代有效非空缓冲直接比较地址与长度，Auto 只得到布尔值。四块各自保留身份相同且驻留一份，强制回退各异且驻留两份（4 MiB 峰值 8388608），释放 3+1 / 6+2，终态 0。1 MiB 再次保留不复制，clone 后身份不同。原生基线初版误求两行和 18，改按同一指定行，结果 4+5+6=15。tools/measure-installed --samples 10 预制入口，可靠深度 3 独立进程，50/50 耗时 106.277s。以下按 64 KiB、1 MiB、4 MiB、点云列出 p50/最大值 ms 和每秒往返。每组十样本，最近秩 p95=p99=最大值。CPU 为子进程累计 CPU 均值 ms（含启动），RSS 为峰值 KiB。含 Python 轮询、并发编译和实际尾延迟，不据此承诺实时性。

| 入口 | CPU / RSS | 64 KiB | 1 MiB | 4 MiB | 点云 |
|---|---|---|---|---|---|
| rclpy | 874.49 / 77552 | 5.42/6.485 177.71 | 57.178/159.807 12.35 | 280.317/761.326 2.49 | 5.321/12.229 164.61 |
| AV 保留 | 1032.14 / 72304 | 5.419/10.828 158.30 | 43.657/128.854 17.27 | 89.144/1410.03 4.04 | 5.363/15.59 154.61 |
| AV 回退 | 1000.63 / 76656 | 5.355/21.325 120.38 | 34.025/78.602 23.27 | 149.701/392.81 5.96 | 5.359/6.076 182.44 |
| A2R 保留 | 736.06 / 58708 | 5.339/5.52 186.06 | 36.876/131.08 20.51 | 115.894/353.185 5.91 | 5.325/5.505 186.38 |
| A2R 回退 | 945.66 / 58756 | 5.383/802.842 11.65 | 47.544/475.115 9.52 | 104.907/2261.971 2.34 | 5.354/26.578 132.70 |

修后单独 rviz-av 2.061s 绿。最终冻结版 A/checks3，python3 suite.pyc --prepared "$PWD"（独立 repair1 安装，无 SDK 开发环境），发现 0.0023s，23/23，排除 0，单项最长 bag-av 2.931s，全命令 32.875s 含清理，退出 0，stable.log SHA256 2fe8ec7a5311beab63a1ccbbd62bc639adb3a39a4a30dec8212700bbc875f50e。新增 matrix-native 和 fallback 双端，4 组 Auto 的身份/驻留/复制/释放/大分配/编码/调用/旧代 oracle 全通过。

2026-12-13 stage=work scope=final。r5，SDK 7201ccc4e951ce3b5aa780acf97d2a2771797ae3，规范候选 5a099683a04a093bafd96bb6fc9a984488a87835。AC-01..04/07、AC-DATA 送审。命令见 SDK README。使用 WSL 用户原生临时缓存 A，D 盘 scope E，ROS_LOCALHOST_ONLY=1、domain 84、rmw_fastrtps_cpp。仅 SDK 变更，语言树仅规范，不更改 ACE 实现。Windows 固定组的 Linux/WSL 腿排除，里程碑批次独立结算。

- R06-01/08/09，V-01/02/07。依赖缓存准备 62.836s，项目接口 colcon 22.082s，SDK 29.054s，host 208.997s。bash tools/build-runtime "$A/provider" 末次 5.309s。取 fixtures/auto_lab 与 consumer.at、data.at 到 $E/auto_lab，colcon build --paths "$E/auto_lab" --build-base "$A/clean-build" --install-base "$A/clean-install" 加独立 log 与 Debug，7 程序共 14 命令。仓外 inspect delta 5→6，重建 9.762s，源码 SHA 前缀 03212736→79c97e4f，ELF 7a241ecf→9372fdeb，双端实收 (6,8) 耗时 1.385/1.402s。恢复重建 11.757s。构建目录 application.py verify 返回 ros2-humble.v1 ab6992a4，运行目录与搬迁 delivery 逐字节一致。构建树 data/consumer 经 interop.run 含独立对端 4/4，2.811s，直接无对端运行 data 两端均缺 ACK (-12)，不计通过。仅保留系统 ROS 与接口 overlay，清 SDK 路径，ros2 pkg prefix/executables 实核，普通源同一 F0 provider 经 ACE AV 和 ace-a2x-rust。双端 consumer 结果 0/2/6/7/4/42/0/-1，Topic 回声、Scale、Measure、关闭与错态。inspect CLI remap/参数 8、launch YAML 11。rosbag2 录放、独立 Xvfb RViz2 Image 匹配与原生对端核字节，不宣称像素核验。
- SDK tools/check-installed 与 tests 下四个模块 py_compile 到 A/checks，python3 suite.pyc --prepared "$PWD"，含清理首次完整 20/20 27.137s，冻结重验 exit 0，发现 0.0037s，列选/实跑/排除 20/20/0，总 22.024s，最长 bag-av 2.506s，逐项 <10s，final.log SHA256 46a543df9a90b78ae7b4011df2f819f9cbd9576bb8773c5e71213c3558689397。V-03 两后端分别拒绝缺 provider、host、schema、源、类型支持、过期 Sample、错误 ABI 与非目标 RMW。无跳过。上游原文件 rustc --test --edition=2021 链同版 ACE 预构建依赖，准备 0.583/3.117/2.990s 和 provider 94.557s，p1007_phase_b_linux_contract --include-ignored 逐名 3/3 含 live Humble，0.529/1.151/5.223s，p1007_linux_sdk 1/1 0.958s，全 exit 0。
- V-DATA/OWNERSHIP/MEASURE。独立 rclpy 端逐条核字段与 data SHA256 含填充，Image 64 KiB/1 MiB/4 MiB、大端 PointCloud2 前缀 7daca209/fbbab289/2b078110/a9cc43c2。往返单样本毫秒 AV 5.230/26.207/47.741/5.228，A2R 5.262/28.105/62.397/16.065。两端有效行或列和 4176906/66845706/267385866/15。错误布局各拒 1，越界 -74，描述符关闭后旧读和重开旧代 -12，保留后跨 ask.wait 重借，写移交 -32，禁止回退 -95，取消 ACK 1 终态 5。两端各释放 3+1，终态 live bytes 0，常规复制/重编码/大分配均 0，批读 8 次（每块有效和越界各一），provider Rust 分配 1657/1785，host 2712/74，元数据与运行时小分配合计。两端回退 1/1048576，显式 clone 后 2/2097152，显式编码一次 1048624 与原生长度一致，大分配一次 1048631。C/RMW 分配 unknown，无可用 loan，DDS 内部序列化另计。
- 初红与处置。整套 collections 降低遇 f32/u8/f64 trait E0277，采用正常语言程序降低入口。自回声竞争改独立原生回复。CDR 对齐空隙不稳定，改逐字段比较并核完整 payload SHA。CMake NONE 改 C。rustfmt --edition 2021 --check、Python 编译、git diff --check 通过。SDK 手写无新告警。ACE 上游编译告警分包记录，生成 Rust 的命名、unused/dead_code、path_statements 及 5 个带 PIO 的程序各 83 条 static_mut_refs 按类别显示，未关闭检查，不在本包改上游。


2026-12-12 stage=new，PLAN-1010 r5，outcome=pass（文档合同核查）。细化T-01/04与AC-DATA的1007复用范围及新增工程验收。next=work/T-01，待1008/1009正式产物及实施授权。

2026-11-25 stage=new，PLAN-1010 r4，outcome=pass（规划静态核查）。细化T-01..04、AC-DATA、V-DATA、V-DATA-OWNERSHIP、V-DATA-MEASURE、SD-DATA。原任务、AC/SD身份和前置未变，全部功能验收待执行。下一步待1008/1009与Linux正式接口及实施授权后核T-01。

2026-11-12数据合同交接：stage=new，revision=3，仅文档修订；新增V-DATA/AC-DATA/SD-DATA，全部未执行。保留历史完成标记/原红/限制；不声明新计量、零拷贝或安全借用通过。

2026-11-12规划交接：stage=new，revision=2；本轮仅修合同，未运行新增样例。保留原进度/原证据，新增官方覆盖未执行，功能独立review/merge仍pending。next=按当前授权/正式依赖继续，未授予新Plan实施或GUI权限。


2026-11-12：stage=new，revision=1，outcome=pass（仅草案合同完整性/文档交接，非功能独立review或可开工PASS），execution_authorized=false；next=保持drafting，取得实施指令后先核§2/§10和T-01前置。新增T-01..06/AC-01..06/SD-01，全部未执行。正式T-05/06无证据，未reviewed/archived。

## 10. 待澄清事项

T-01消费1008/1009的生成器、SDK包与正式运行入口，核公开工程安装命令和依赖闭包。实际SDK入口由本包验收。1012负责Aunix安装Humble和ARM64实板。

这些决定有具名任务owner，不为本次规划追加确认流程；影响依赖工作的事实未定则不执行相应腿。首阶段不得据“范围冻结”自行删Design57 required；新增平台/验收语义改变须修约，保留旧结果与理由。
