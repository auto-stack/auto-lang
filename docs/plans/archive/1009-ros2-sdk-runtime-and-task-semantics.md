---
plan_id: PLAN-1009
status: archived
feature_name: ROS2节点、任务与运行时语义
author: [Codex]
created_at: 2026-11-12
updated_at: 2026-12-13
plan_revision: 5
current_step: 6
total_steps: 6
depends_on: [PLAN-1007]
supersedes_spec_components: []
new_spec_components: [docs/specs/ros2-sdk/runtime-and-task-semantics.md]
touched_goals: []
---

# [PLAN-1009] ROS2节点、任务与运行时语义

## 0. 变更摘要

2026-12-13 交付 6/6。已交付 Linux Humble 运行时、受检完成端口、公开 Auto 服务和动作双向示例、原生帧和释放合同。1010 接续安装与同源两端。

2026-12-12 r5接收1007正式交付。复用Linux provider、外部完成端口、事件队列和字节视图，明确通用ROS运行时、所有权与公开API的剩余验收。状态为drafting 0/6。

2026-11-25 r4：以1008生成的小消息原生 `type` 和大载荷视图为输入，冻结借用作用域、跨 `await` 持有owner与重借、复制回退、发布转移和资源终态。细化V-DATA、AC-DATA、SD-DATA及原T-01..04。状态仍为drafting 0/6。

2026-11-12 r3数据路径增补：用户要求针对ROS2数据专门适配并减少复制/序列化，纳入Design57 §12 DP-01..08。本轮只修合同，不运行新探针、不改ACE核心/上游，不放宽M1-TAG或当前不合并限制；原任务/AC与历史证据保留，旧功能绿不核销新增计量/生命周期义务。

2026-11-12 r2：仅规划修订，接入官方基础示例/1018和turtlesim/1019的职责、类型与验收接洽；原T-01..06、AC-01..06、SD-01及全部R06义务保留，未实施。

2026-11-12 r1，仅规划，0/6未执行。用户要求面向实际工作的SDK专项设计与阶段路线，暂不实施；不授权建仓/worktree、探针、接口生成/SDK、构建、设备/GUI运行、提交、merge或发布。本次只写设计/计划与导航，未来任务的命令/证据均为拟议。

设计权威：[Design57](../../design/57-auto-ros2-sdk.md)；[R0–R5路线](../../design/strategy/ros2-sdk-delivery-roadmap.md)。本包负责R06-03..07及R06-12运行资源腿；不能以bridge demo代required，也不削ACE/AGE/Linux原门。

## 1. 目标

交付§8中本包独立结果，以§6可观察oracle验证。非目标：本包之外的其他阶段、所有平台排列、新机器人算法、自制DDS、legacy兜底、未经批准跨仓代码改动。所有义务仍required，未执行/环境限制不计PASS。

## 2. 架构方案

1007于2026-12-09以r24、24/24归档，实现 `cbdd0622fc`、规范 `98235ae3d2`。消费[平台与provider规范](../../specs/ros2-sdk/platform-and-provider.md)、[官方示例输入规范](../../specs/ros2-sdk/official-example-input.md)和[归档收据](1007-ros2-sdk-platform-and-provider-contract.md)。 沿967/968/969和所需标准库的已交接口。T-01可与1008并行，T-02/03按双方冻结的类型、布局与owner合同开发。T-04联调消费1008已审已落主的正式生成产物。

SDK承载仓按1007冻结为独立兄弟仓 `D:/autostack/auto-ros2`，当前未建仓。本次仅更新文档。实施需确认当地Plan/owner及同组worktree，ROS依赖留在SDK仓。

## 3. 技术栈

Auto/ACE AV、新A2R、Rust/C ABI宿主shim、ROSIDL与原生ROS工具。ROS/RMW/provider沿1007的Humble基线，本包T-01核验证环境和具体工具入口。非代码构建输出与外部消费者均显式指定统一材料scope。

## 4. 需求分析与背景调查

2026-12-12用户授权仅限路线与计划修订。核查基线 `c168588c30`。复用 `crates/foreign-contract/src/event_host.rs` 的 `AceEventHostCtx`、完成端口和受检视图，以及 `crates/abi/rustside/ros2_humble.rs` 的Image收发、AddTwoInts客户端和shutdown参考实现。`crates/abi/tests/p1007_ros2_provider.rs` 与 `crates/abi/tests/p1007_phase_b_linux_contract.rs` 提供独立对端、错QoS和资源清理基线。1007的原生Service/Action/参数/时钟探针提供对照，通用公开Auto SDK仍由本包实现。

## 5. 详细设计

采用Design57 §3/5规定的类型身份、状态、资源/时钟不变量。所有公开入口必须可命名诊断缺失provider/错版本/超预算，错误不能退成成功空值。以下任务对可执行路径和证据闭合负责。

### 官方客户端/服务端语义接洽（r2增补）

1018将独立验证Auto客户端→官方server与官方client→Auto server；1019消费turtlesim官方服务端。T-02/03必须提供通用双向Service/Action、参数、remap/graph/关闭契约，T-04补迟响应/断线/取消状态与重复资源关闭的反例。官方Fibonacci默认accept-all，不把负order自动当拒绝；turtlesim服务callback的失败可能没有统一领域错误字段，明确原response/超时/诊断与业务判断。公共API保留cancel发送/ack/终态区分，未确认不报停止。不得手写turtlesim调用native或在示例代码吞掉当前provider的use_sim_time只读限制。新增样本的完整应用收据归1018/1019，本包不反向等待它们，避免运行时依赖消费者整包。

### ROS载荷的借用、所有权与复制回退

用已交 `.wait` 与 `Completion::Event/EventUnit/EventView`、`ace_port_complete`、`DropLate`、`drain` 和 `DropOldest`/`DropNewest` 作为运行时接缝。1007通过 `EventView` 可交接保有原生RMW消息的owner，也有强制复制对照。该能力可支撑跨挂起保活。公开只读借用仍须在作用域结束时失效，由owner恢复后重借，旧借用与可保活句柄有可区分的行为。

- **同步读取。** provider保有原生消息，通过1008生成的布局给回调或受检访问作用域借只读视图，子视图共享该借用期限。尝试返回、保存、排队、跨线程或跨 `await` 访问原借用，最迟在取数据前具名拒绝。视图在作用域结束后失效，即使该帧仍有owner。
- **跨挂起与队列。** 在原借用结束前显式取得可保活owner。provider允许保留且满足线程能力时复用原载荷，只提交受检owner或其引用，任务恢复后重新借用。访问核对会话代次、作用域、权限和范围。队列同时限制帧数、驻留字节和持有的loan，拒绝/淘汰路径都归还相应持有。跨线程归还遵循原provider的线程和allocator合同。
- **复制回退。** 保留不可用、loan受线程限制或用户要独立/可写副本时，允许复制的策略在原借用结束前物化一次owned载荷。仅借用模式或超预算时具名拒绝。暴露实际模式及原因，记录所复制字节。后续FFI、队列和唤醒复用同一个owned载荷。共享帧只读，修改使用独占输出或显式副本。
- **发布与释放。** 优先通过受检可写作用域填充唯一、可发布的最终ROS缓冲区。成功转移后owner及其写视图不可再次使用。失败沿provider约定记录缓冲区是否已移交及释放终态。取消、关闭、淘汰和正常完成各自结清持有。已准入的访问由owner保护至退出，作用域中止、新借用拒绝与归还须有可核顺序。最后一个持有释放后由原provider恰好归还或销毁一次。关闭超时按原合同报告未完成，旧代次回调不得进入重开的会话。

首版复用Humble `rclrs 0.8.0` 与 `rmw_fastrtps_cpp`。该实测配置的RMW loan不支持，优先保留普通接收的原生owned消息，允许复制时只做一次物化。沿用传感器 `best_effort + keep_last(2..4)`、控制/服务 `reliable`、视图常驻 `64 MiB / 256 views`。正常typed路径按原生缓冲区计量，外部C/RMW记 `unknown`。`use_sim_time` 在节点启动/声明时配置，运行期写入按已交只读合同拒绝。若业务需要运行期切换，由T-01冻结显式重建策略，并验证新旧代次隔离。通用发布、Service双向与完整宽度、Action、参数/时钟及公开资源接口均由本包交付，测试使用1007的窄 `ros_add_two_ints` 与Image参考provider作为回归对照。

### 规范增量

| delta_id | add/modify/retire | target | before/after rule | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | add | docs/specs/ros2-sdk/runtime-and-task-semantics.md（拟新增） | 当前无此已交SDK规范；交付后记录本包受验行为/支持与拒绝集、owner/真实入口/证据 | 仅沉淀实际通过能力，不把规划伪装current-state | AC-01..06 |
| SD-DATA | add | docs/specs/ros2-sdk/runtime-and-task-semantics.md（拟新增部分） | 记录借用退出、owner跨挂起及重借、一次物化策略、队列预算、发布转移、恰一次终态和相应拒绝 | 使用相同生命周期合同生成并运行两端应用 | AC-DATA |

本轮只更新设计与计划。SD-01/SD-DATA为交付后拟沉淀的规范，沿1007的独立SDK仓边界在实施时核实际owner和文档归属。touched_goals保留现值。

## 6. 测试设计

内部工作验证由实现者负责；T-05独立上下文复审，不把自测当独立review；最终角色/工具在实施前记录，本次不派agent。拟补充用例由T-02..04建立可运行入口，目前全部未执行：

| Case ID / AC | invariant / input | entrypoint / producer→consumer | observable oracle | coverage boundary |
|---|---|---|---|---|
| V-DATA / AC-DATA | 同一大帧同步借用、可保活owner跨真实 `await`/队列、强制禁止保留后允许复制、仅借用模式；含错类型或错编码 | T-02原生provider及队列→T-03普通SDK任务与发布→T-04实测 | 同步及可保活案原载荷身份/字节一致，恢复后重借成功。回退案只物化一次，之后同一owned载荷贯通，原生对端读回相同字节。禁复制及错类型/编码在访问或复制前具名拒绝 | 拟议；RMW loan支持按冻结profile单列 |
| V-DATA-ESCAPE / AC-DATA | 回调返回后读旧视图，捕获进future并跨实际挂起，排队、旧子视图和旧代次。用同一owner重借作为正控 | T-02受检访问器→T-03任务挂起与恢复→T-04负控 | 观察关闭及真实挂起后尝试访问。编译期具名拒绝或运行期在载荷读取前拒绝，获准owner恢复后重借可读，错误与正常读取都可区分 | 拟议；拒绝由哪一层给出在T-01核定 |
| V-DATA-RELEASE / AC-DATA | 多消费者、缓冲池压力、取消/淘汰/close与完成竞争、共享写尝试、发布后重用及发布失败 | T-02资源与队列→T-03发布/任务→T-04注入竞争和异常 | 用provider归还/析构事件及独立ROS结果核队列预算、无旧回调进入新会话、共享写与发布后访问拒绝；最后持有者结束后恰一次归还，失败态明确，旧帧尚在合法读作用域时保持有效 | 拟议；线程与归还由实际provider观察 |
| V-01 / AC-02 | 异步和资源：原生回调到达/close并发、两个node/session、借用失效 | T-02宿主资源→ACE task/UI dispatcher | 不跨线程非法重入、不串实例、不UAF；关闭终态/join可核对，close超时不报成功 | 首版允许显式停重建，不保证无缝热更 |
| V-02 / AC-03 | Service晚响应、Action拒绝/失败/取消被拒/取消与成功竞争。用1008的AddTwoInts生成类型分别发送 `(2147483648, 1)`、`(-2147483649, -1)` | T-03公共客户端/服务端，T-04与原生C++/Python双向互验 | 请求ID匹配，读回 `2147483649`、`-2147483650`。每goal有唯一合法终态，本地timeout保结果未知，取消未确认时保留未决状态 | 保留原拒绝及资源边界，1007的i32接口单列回归 |
| V-03 / AC-04 | QoS和时间：晚订阅/不匹配/饱和、use_sim_time暂停前后跳 | T-04真实RMW+ROS clock | QoS结果可观察，溢出独立计数；单调deadline不随ROS clock回退 | 只覆盖冻结QoS支持集 |
| V-07 / AC-07 | 官方双向Service/Action角色、accept-all策略、取消/迟响应/错实例 | T-02/03通用SDK与原生对照，T-04负控 | 双向角色可用、策略按真实server解释，取消ack不冒终态，旧请求不串新实例；错误不变成功 | 能力/反例验证；完整官方教程由1018/1019验 |

职责组候选：ace-foreign-contract ace-abi ace-host ace-runtime ace-stdlib，实际修改目标时补相应组。现有名称来自scripts/test-groups.toml；开工按实际修改选完整职责组及必要下游，命令形式cargo t <组名...>，不机械执行全部候选。SDK专属原生/设备用例命令由1007冻结，本包T-01消费并校验；未创建命令不虚报已存在。父exit0不代子项终态，零选择失败；保留列用例/实际执行/条件排除、环境红/重放绿及准备/发现/运行/清理时间。本轮只做文档检查，无cargo/ROS运行。

## 7. 验收标准

| AC | owner_stage | outcome / method |
|---|---|---|
| AC-DATA | work | T-02/03/04通过V-DATA、V-DATA-ESCAPE和V-DATA-RELEASE。借用不能越界或跨挂起，持有owner后可重借。正常typed路径无SDK额外编码，受控回退只物化一次或按策略拒绝，发布、取消、关闭、丢弃都有受验终态。交1010实际入口、样本、诊断、收发模式、复制/归还及预算观测，未观测记unknown |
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
| [✅] T-01 | work | 1007正式交接；未来实施授权 | 以已交事件/视图/队列和Humble provider核公共API、线程/代次/owner、复制模式、Service/Action状态，以及启动期/运行期时钟策略。与1008冻结类型、布局和owner描述，登记SDK仓、实际入口与缺口 | AC-01；可与1008 T-01并行，T-02前具名确认双方合同 |
| [✅] T-02 | work | T-01；1008/1009类型及owner合同已冻结 | 复用ACE队列、事件、作用域与释放机制，实现公共context/node/namespace/remap、日志/graph、通用Topic/QoS、消息收发与资源关闭。接1008布局和类型身份，实现保活、一次物化和发送缓冲转移 | AC-02、AC-DATA；V-01、V-DATA、V-DATA-ESCAPE、V-DATA-RELEASE |
| [✅] T-03 | work | T-02 | 实现双向Service/Action及goal/feedback/result/cancel、参数/YAML、timer/ROS time/use_sim_time。任务挂起只传owner并重借。保持有副作用请求与deadline/取消的原语义 | AC-03、AC-DATA；V-02、V-DATA、V-DATA-ESCAPE、V-DATA-RELEASE |
| [✅] T-04 | work | T-03；1008正式生成产物 | 与原生C++/Python节点联调，验证§6有界队列/所有权/取消/失败终态、迟响应、断线重启、时钟跳变；按1007负载测资源、复制与延迟，交1010实际收发入口与见证 | AC-04、AC-DATA；V-03、V-DATA、V-DATA-ESCAPE、V-DATA-RELEASE |
| [✅] T-05 | review | T-01..04 | 在同一权威实施树独立审查全部AC/R06责任与SD-01；扫描未经批准延期/workaround，新增具名债候选记入docs/plans/KNOWN-DEBT-AND-RISKS.md；运行必要定向反例，记录冻结revision/commit | AC-05；独立review收据，不能由实现者自测替代 |
| [✅] T-06 | merge | T-05 pass及后续merge授权 | 核已审来源合入、沉淀受验规范/Plan摘要，交下游；材料全路径对账，guard clean后清理唯一树/分支与scope，按本仓archive路径归档 | AC-06；来源/摘要/hash/清理收据 |

未来唯一语言worktree为 `D:/autostack/.wt/lang-1009/auto-lang`，分支 `plan-1009-dev`。开工时按1007冻结的产品仓边界核同组 `auto-ros2` 路径、当地Plan与owner，禁止junction/symlink。测试/生成代码等计划材料仅放 `D:/autostack/plan-artifacts/plan-1009/`，按仓规登记、汇总与清理。

### 2026-12-13 执行记录

T-01 采用 auto-ros2 b84c8a1、语言 068b7251d8 的 ACE F0 Linux provider、complete_event、AV scheduler 与 ROSIDL 生成入口。经用户允许，Ubuntu-22.04 专项限 2 构建线程，/home/visus/.cache/auto-ros2-1009 为登记的临时构建缓存。沿 1007 Humble / rmw_fastrtps_cpp / rclrs 0.8.0，Image 与 PointCloud2 无可用 loan，使用 RMW 消息所有权、Arc 与 HRTB 作用域借用；64 MiB / 256 帧，策略不可保留时仅显式允许一次物化。自动 FFI 事件只经端口传有限整数句柄，执行器禁止重入。服务用 Promise 匹配，超时不重试；动作以 UUID 区分反馈、取消确认、终态。cargo test --test runtime --no-run 与 ros-host shim、av 是预构建和执行入口。无语言产品代码修改。V-DATA 等由 T-02..04 落实。

## 9. 复审记录

2026-12-13 stage=merge outcome=pass。SDK 69288de，语言 1769f35ad0，已核主线同源。主检出 ff-only，双树 wt-guard clean，树、分支和空组已删除。核查无活动依赖，WSL /home/visus/.cache/auto-ros2-1009（包括 p1007、临时构建、安装、日志）删除 23122 文件 4046863384 逻辑字节及 2 内部链接。D:/autostack/plan-artifacts/plan-1009 两个 colcon 链接仅删自身，guard clean 后删除 96 文件 537100139 字节。无外置遗留与持有。 [交付报告](../../reports/plan-1009.md)。

2026-12-13 stage=review，review_scope=final，r5，outcome=pass，独立 Codex review1009。SDK 69288de、语言 1769f35ad0。初审反例见下文，修复后在 domain 101 复验 5/5、0 排除，共 2.421s 含进程清理。data 1.062s、真实端口两次取消 0.203s、queue_drops_and_cloud 0.190s、Sample 溢出 0.711s 得 0/1/1/2/3/-110、32×1 跨普通等待 0.255s 得 42/-12/224。导出无 ros_borrow，受验文件 SHA256 相符。8 文件格式与两仓 diff 检查 0.529s 通过。AC-01..05/07/DATA、R06-03..07/12 运行时及 SD-01/SD-DATA 闭合，无新增未决债务。 [正式复审](../../reviews/plan-1009.md)。待 T-06。

2026-12-13 repair 1。独立首审 SDK 1829f8d 与规范 746c20fb97 needs_fix，7 绿 3 红。ros2 node list/info --no-daemon --spin-time 0.4 在 /lab/settings 发现节点和 2 publisher、6 service，1.566/1.527s。普通 Task.ask.wait 后旧票据仍读到 224、DropLate 后 1 MiB 未归还、Sample 溢出静默且错布局/超预算未拆。修复 SDK 69288de、规范 1769f35ad0。以 EventView 管理 4 B 描述符归还，取消前后均由 ACE 释放，删除逃逸票据，直接按 owner 同步读。修复后 provider 2.939s，测试预构建 3.761s、SDK 0.980s，tools/prepare-ports 1.855s，模块公开消除测试壳未使用生成函数 warning。独立真实端口测试 1/1 0.205s 先取消再投递、先投递再取消及第 4 项 Sample refused=1。借用编译 7/7 0.596s，前述 18/18 0 排除 8.580s（发现 0.02751s，最长 2.001s，含清理）。普通 Task.ask 42，关闭描述符后旧帧 -12、重借 7168，错布局和超预算各 1。另以 rustc --test 使用同版 ACE 依赖预构建原 p1007_ros2_provider.rs，build_cargo_provider 准备 69.641s，--ignored --exact 三项 3/3 0.772、1.232、2.088s，官方加法、Image、QoS/type/shutdown 正负控通过。普通 provider 64K/1M 及 host 大分配 0，两条额外复制各 1 次 1048576 B。

2026-12-13 stage=work scope=final。组 C:/Users/zhaop/.codex/worktrees/lang-1009/{auto-ros2,auto-lang} 分支 codex/plan-1009-dev，SDK 1829f8d、规范 746c20fb97。T-02/03/04 与 AC-01..04、07、DATA。Windows 固定组无语言产品触面，Linux/WSL 按裁定排除；独立 WSL Ubuntu-22.04 Humble 本地 Fast DDS，ROS_DOMAIN_ID 79..96。

- README 入口 colcon lab_interfaces 12.592s、17 接口 schema、tools/build-runtime（host 冷 360.025s，provider 最后一次 8.187s）、cargo test --locked --offline --lib --test runtime --test layout --no-run 5.168s。rustfmt --check 和 git diff --check 通过。未改上游 auto-tool-execution/ace-av-core/artifacts/source-query/lowering/core/av/native 既有 3/6/1/1/1/26/14/8 条 warning，SDK 与生成单元 0。已比对 provider、server、meter 受验源。tools/check-borrows 0.784s，1 正 6 拒绝，含返回、子视图、排队、跨线程、future、共享写。
- 冻结后 --list 发现与 tests/interop.py 五项 0.02804s，逐进程 --exact 或独立 Python 原生对端，18 列出/18 执行/18 通过，0 条件排除，总计 7.422s 含进程清理，最长 parameters 1.873s。V-01..03、07 见 tests/runtime.rs 7、单元 1、layout 5 与 AV 五项。官方 C++ 加法 2147483649，rclpy→Auto -2147483650 及反馈 5/结果 6，项目自定义 topic/service/action 输出 0 2 6 7 4 42 0 -1，YAML 7→9 及只读拒绝。迟响应/重启、拒绝/取消与成功竞争、匹配冲突/晚加入、时钟 8→3→18 和暂停独立 deadline 均通过。
- V-DATA/ESCAPE/RELEASE：64 KiB / 1 MiB / 4 MiB 的 Image 发布、接收、保留、强制物化与 5ms 挂起合计单样本 6.475/9.080/13.560ms。PointCloud2 64 KiB。Auto 1 MiB 输出 -32/-95/-12、两次重借行和 7168、原生确认全部字节、Rust 大分配 0（普通路径）、回退 1 次 1048576 B、驻留 0，关闭竞争与故障注入恰一次释放。RMW loan 不可用，C 和 DDS 成本 unknown。
- 首红保留：跨盘 colcon 配置 447s 主动停止、Cargo registry 跨盘卡顿，隔离 WSL 缓存恢复。FnMut 与 trait/async 导入、入口返回类型与 i64 打印诊断已修正。时钟单次发布竞争改持续驱动。Python 跨盘加载 9s 超时后预编译 peer.pyc 和拼装 .at。筛选模块名截断导致 0 选择已纠正。大帧关闭过早实际丢失，改由原生完整校验后回传确认，重放通过。


2026-12-13 用户授权顺序完成三计划，1008 已落主。WSL Ubuntu-22.04 Humble 专项限两构建线程，可与 Windows 并行。实施 Codex，独立复审 Codex 分离上下文。C:/Users/zhaop/.codex/worktrees/lang-1009/{auto-lang,auto-ros2} codex/plan-1009-dev，基线 068b7251d8 / b84c8a1，材料 D:/autostack/plan-artifacts/plan-1009/。

2026-12-12 stage=new，PLAN-1009 r5，outcome=pass（文档合同核查）。细化T-01/02、V-02与AC-DATA的上游基线。next=work/T-01，待实施授权和SDK仓落位。T-04仍等1008正式产物。

2026-11-25 stage=new，PLAN-1009 r4，outcome=pass（规划静态核查）。细化T-01..04、AC-DATA、V-DATA、V-DATA-ESCAPE、V-DATA-RELEASE、SD-DATA。原任务、AC/SD身份和计划前置未变，全部功能验收待执行。下一步待1007正式切片和实施授权后核T-01，T-04使用1008正式产物。

2026-11-12数据合同交接：stage=new，revision=3，仅文档修订；新增V-DATA/AC-DATA/SD-DATA，全部未执行。保留历史完成标记/原红/限制；不声明新计量、零拷贝或安全借用通过。

2026-11-12规划交接：stage=new，revision=2；本轮仅修合同，未运行新增样例。保留原进度/原证据，新增官方覆盖未执行，功能独立review/merge仍pending。next=按当前授权/正式依赖继续，未授予新Plan实施或GUI权限。


2026-11-12：stage=new，revision=1，outcome=pass（仅草案合同完整性/文档交接，非功能独立review或可开工PASS），execution_authorized=false；next=保持drafting，取得实施指令后先核§2/§10和T-01前置。新增T-01..06/AC-01..06/SD-01，全部未执行。正式T-05/06无证据，未reviewed/archived。

## 10. 待澄清事项

T-01与1008约定公共类型及owner描述，消费1007正式预算。若需要运行期改仿真时钟，先冻结显式重建节点语义及相应的资源验收。

这些决定有具名任务owner，不为本次规划追加确认流程；影响依赖工作的事实未定则不执行相应腿。首阶段不得据“范围冻结”自行删Design57 required；新增平台/验收语义改变须修约，保留旧结果与理由。
