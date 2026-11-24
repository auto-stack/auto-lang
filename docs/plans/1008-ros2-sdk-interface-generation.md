---
plan_id: PLAN-1008
status: drafting
feature_name: ROS2接口包与Auto类型生成
author: [Codex]
created_at: 2026-11-12
updated_at: 2026-11-25
plan_revision: 4
current_step: 0
total_steps: 6
depends_on: [PLAN-1007]
supersedes_spec_components: []
new_spec_components: [docs/specs/ros2-sdk/interfaces-and-type-support.md]
touched_goals: []
---

# [PLAN-1008] ROS2接口包与Auto类型生成

## 0. 变更摘要

2026-11-25 r4：将小消息Auto原生 `type`、大载荷类型化视图和序列化消息分型写入生成合同，细化V-DATA、AC-DATA、SD-DATA及原T-01..04。状态仍为drafting 0/6。

2026-11-12 r3数据路径增补：用户要求针对ROS2数据专门适配并减少复制/序列化，纳入Design57 §12 DP-01..08。本轮只修合同，不运行新探针、不改ACE核心/上游，不放宽M1-TAG或当前不合并限制；原任务/AC与历史证据保留，旧功能绿不核销新增计量/生命周期义务。

2026-11-12 r2：仅规划修订，接入官方基础示例/1018和turtlesim/1019的职责、类型与验收接洽；原T-01..06、AC-01..06、SD-01及全部R06义务保留，未实施。

2026-11-12 r1，仅规划，0/6未执行。用户要求面向实际工作的SDK专项设计与阶段路线，暂不实施；不授权建仓/worktree、探针、接口生成/SDK、构建、设备/GUI运行、提交、merge或发布。本次只写设计/计划与导航，未来任务的命令/证据均为拟议。

设计权威：[Design57](../design/57-auto-ros2-sdk.md)；[R0–R5路线](../design/strategy/ros2-sdk-delivery-roadmap.md)。本包负责R06-02，支持R06-01/08/09；不能以bridge demo代required，也不削ACE/AGE/Linux原门。

## 1. 目标

交付§8中本包独立结果，以§6可观察oracle验证。非目标：本包之外的其他阶段、所有平台排列、新机器人算法、自制DDS、legacy兜底、未经批准跨仓代码改动。所有义务仍required，未执行/环境限制不计PASS。

## 2. 架构方案

1007的正式依赖可由r3 T-B05/B06/B07已审已落主的官方示例输入切片满足；不能用A未合并分支或B05候选代替。最终设备/生产预算/Autonix合同保留在1007/1011/1012，不作为本包基础能力的额外总前置。下文“1007正式合同”据此具名核对。

1007已审已落主合同；960/962/963相关模块/聚合/泛型能力及所选provider接口。不得把尚未实现的组合类型旁路为动态JSON。

普通Auto源码→公共SDK→受检FFI/provider→真实ROS2；类型/线程/资源/错误语义与Design57一致。SDK承载目录为新目标，1007冻结前不伪造现存路径。分包协作复用同一合同，独立review前后只消费已审已落主正式接口，不消费他方分支tip。

## 3. 技术栈

Auto/ACE AV、新A2R、Rust/C-compatible宿主shim、ROSIDL与原生ROS工具；Autonix为NixOS＋COSMIC。具体ROS/RMW/toolchain/provider版本及runner由1007固定。非代码构建输出/外部消费者均显式指定统一材料scope。

## 4. 需求分析与背景调查

2026-11-25授权仅限设计与计划修订。核查基线 `1dd0991d3`。1007-A的ROSIDL对照已覆盖Image、PointCloud2等原生schema，见[1007-A收据](1007-ros2-sdk-platform-and-provider-contract.md#1007-a-首轮执行收据2026-11-12)。[ACE FFI规范](../specs/ace-migration/m2-host.md#t-frame受检可写输出借用帧plan-1064-sd-frame2026-11-17)的OutBytes使用有守卫的暂存区。通用只读视图、生成绑定和Linux消费能力由T-01按正式接口另核。

授权：2026-11-12本轮只规划、暂无实施授权，未指定工期、模型或预算。调查语言HEAD e6fb5855bab3fa103e41502833d37c6b440c00be；主检出存在他方文档WIP，不能将其统称本Plan改动或已交来源。

取材：[Specs总览](../specs/overview.md)、[ABI事实](../specs/auto-abi/shared-interface-and-scalar-bridge.md)、[装配现状](../specs/stdlib/design/ace-binding-and-assembly.md)、[M2分母](../specs/ace-migration/m2-denominator.md)。现状仅有限模块/Windows ABI；Linux/ROS完整能力不能从旧Spec推导。已实读宿主入口experimental/ace/crates/av-core/src/host.rs（console/1）和experimental/ace/crates/a2x-rust/src/provider.rs（a2r.foreign-unsupported）；它们是未来接入锚，不宣称今天已接ROS。

外部/跨仓来源、Autonix ROADMAP blob及有效范围见Design57 §2。跨仓仅只读，不修改ACE/AGE/发行owner已批准在途合同。正式开工重核当前commit/模块与当地AGENTS。

## 5. 详细设计

采用Design57 §3/5规定的类型身份、状态、资源/时钟不变量。所有公开入口必须可命名诊断缺失provider/错版本/超预算，错误不能退成成功空值。以下任务对可执行路径和证据闭合负责。

### 首组官方类型语料（r2增补）

新增1018/1019消费者固定语料：std_msgs/msg/String、example_interfaces/srv/AddTwoInts、example_interfaces/action/Fibonacci、geometry_msgs/msg/Twist、turtlesim/msg/Pose、srv/Spawn/Kill/SetPen、action/RotateAbsolute、std_srvs/srv/Empty及所需依赖。由T-02/03生成/对拍，T-04负责错包/错版/字段和缓存反例；沿已有通用生成入口，不新建示例特判。对照action_tutorials_interfaces/Fibonacci保留不同类型身份：不能因同名把sequence与partial_sequence或各自结果布局混用。Pose/Spawn/RotateAbsolute含float32，Twist含嵌套float64；宽度/字段/布局须真实受检。新语料与原标准/项目接口、传感器语料并集，不挤掉原范围。

### ROS数据表示与类型支持

- 接口包及依赖 → ROSIDL解析模型 → 同一生成规则产出Auto类型/访问器、原生type support绑定和身份清单。小消息及小型Service请求/响应生成可直接访问字段的原生 `type`。保留数值位宽、嵌套、固定数组、有界与无界sequence、字符串上限、常量和默认值。T-01冻结接口或字段的表示、尺度预算和准入规则，同一字段在AV/A2R和不同帧中保持同一公开类型，超预算返回具名错误。
- Image、PointCloud2和大数值载荷生成类型化元数据与只读布局描述。描述含受检owner引用、所属代次、payload范围、元素类型、维度、步长、字段偏移、字节序和访问权限中适用的事实。访问前校验 `step × height` 或 `row_step × height` 与有效长度、通道/字段宽度、乘加溢出及范围。保留合法padding和跨步。兼容布局可以借用原缓冲区，合法非对齐或异端序选择受检读取，需连续数组或可写值时允许显式物化。按行、列或块访问，大载荷不逐元素装箱。
- 原生typed表示与带类型/编码身份的序列化表示分型。序列化字节进入明确解码或原样转发入口。类型名、接口内容、依赖闭包、生成器、字段表示规则、目标和type support身份共同参与产物准入与缓存。1008产出视图描述与访问接口，1009负责借用作用域、跨 `await` 持有owner及复制回退，1010核对双端消费。

完整计量口径沿[Design57 §12](../design/57-auto-ros2-sdk.md#12-ros2传感器数据的专门适配与低复制合同2026-11-12仅规划)。1008核生成产物和读取边界，1009/1010核实际生命周期及整条路径的计量。

### 规范增量

| delta_id | add/modify/retire | target | before/after rule | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | add | docs/specs/ros2-sdk/interfaces-and-type-support.md（拟新增） | 当前无此已交SDK规范；交付后记录本包受验行为/支持与拒绝集、owner/真实入口/证据 | 仅沉淀实际通过能力，不把规划伪装current-state | AC-01..06 |
| SD-DATA | add | docs/specs/ros2-sdk/interfaces-and-type-support.md（拟新增部分） | 记录小消息原生type、大载荷视图描述、批量/异布局读取、序列化分型、生成身份与拒绝规则，及与1009 owner合同的交接 | 同一schema双端稳定生成，数据与布局受检 | AC-DATA |

目前不修改canonical Specs。若1007最终另定SDK承载仓，开工前修订SD-01为实际owner的canonical目标，保留本仓引用指针，不能双份手维护；review核最终增量与来源。touched_goals留空：未在现有goals.md核到ROS正式目标ID，不凭旧伞形文档的GOAL-021写不存在关联。

## 6. 测试设计

内部工作验证由实现者负责；T-05独立上下文复审，不把自测当独立review；最终角色/工具在实施前记录，本次不派agent。拟补充用例由T-02..04建立可运行入口，目前全部未执行：

| Case ID / AC | invariant / input | entrypoint / producer→consumer | observable oracle | coverage boundary |
|---|---|---|---|---|
| V-DATA / AC-DATA | Image/PointCloud2覆盖连续与带padding布局、合法非对齐/异端序、合法空载荷、长度溢出/越界字段、原生和序列化类型混用 | T-02生成→T-03原生type support和实际批量访问器→T-04注入坏布局/错身份 | 独立原生端核原始字节和访问结果。示例2×2 mono8、step=3、字节`[1,2,0xAA,3,4,0xBB]`时第二行有效像素为`[3,4]`，保留原padding。异端序点云的数值正确，坏布局和错模式在读取前具名拒绝 | 生成与布局端未执行，跨挂起与整链复制量由1009/1010验 |
| V-DATA-NATIVE / AC-DATA | Twist、Imu及小型Service请求/响应，检查同一schema的原生字段、嵌套、位宽及默认值；切换生成表示规则或原生type support身份 | T-02生成→T-03普通Auto字段访问及双向原生C++/Python对照，T-04喂旧产物 | 小消息字段编译受检，合法值与独立对端一致；身份变更导致失效或派发前拒绝，未变输入可复用 | 拟议正反例；不取代V-01/V-07 |
| V-01 / AC-02 | 双向值保真：宽整数边界、float特殊值、嵌套/空/定长/有界与无界sequence、项目action | T-02生成器→T-03原生C++/Python对端 | 独立原生端读回匹配类型和值/位规则；不能双方共用Auto codec自证 | 冻结类型语法/资源限额 |
| V-02 / AC-03 | 可信类型身份：同名接口改字段、换依赖、旧缓存或ABI | T-03产物准入/真实消费者 | 旧产物失效或命名拒绝；合法未变依赖继续可用 | 冻结接口包闭包 |
| V-03 / AC-04 | 拒绝与资源：越界长度/截断/缺依赖/非法文本 | T-04生成及decode前门 | 受控拒绝，不越界分配、不输出可误用半产物 | 不保证无限消息大小 |
| V-07 / AC-07 | 官方基础与turtlesim源接口、两个不同包Fibonacci、float32/64字段和错版 | T-02生成→T-03原生C++/Python与真实消费者，T-04错身份/缓存负控 | 字段/宽度/sequence身份正确，合法样本双向匹配，错包/错hash拒绝；无示例专用类型映射 | 支持1018/1019；不由生成成功推导完整工作流 |

职责组候选：ace-source ace-semantics ace-foreign-contract ace-abi；涉及目标发射时补ace-a2x ace-rust-lowering，按实际职责选并集。现有名称来自scripts/test-groups.toml；开工按实际修改选完整职责组及必要下游，命令形式cargo t <组名...>，不机械执行全部候选。SDK专属原生/设备用例命令由1007冻结，本包T-01消费并校验；未创建命令不虚报已存在。父exit0不代子项终态，零选择失败；保留列用例/实际执行/条件排除、环境红/重放绿及准备/发现/运行/清理时间。本轮只做文档检查，无cargo/ROS运行。

## 7. 验收标准

| AC | owner_stage | outcome / method |
|---|---|---|
| AC-DATA | work | T-02/03/04通过V-DATA和V-DATA-NATIVE。生成小消息原生字段可双向对照，大载荷批量读取值和字节正确，错布局/错类型/错表示在读取前拒绝。交1009/1010同一生成产物、身份和测试语料，记录本包观测到的转换/分配。未观测填unknown |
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
| [ ] T-01 | work | §2正式前置；未来实施授权 | 消费1007的接口包/限制/路径与工具版本，冻结ROSIDL映射、字段表示、预算、布局和绑定合同；用一个小消息和一个大载荷核实际可消费接缝，记录缺失能力与上游owner；实现路径及generator CLI由此明确，保R06-02全部必做形态 | AC-01；核合同/实际路径/命令/正式来源 |
| [ ] T-02 | work | T-01 | 复用ROSIDL生成标准及项目.msg/.srv/.action与包依赖，保原位宽/浮点/UTF-8/数组/sequence/嵌套/常量与默认值映射；产出原生type、视图描述、批量访问器及带来源的type support绑定 | AC-02、AC-DATA；V-01、V-DATA、V-DATA-NATIVE |
| [ ] T-03 | work | T-02 | 接通原生C++/Python消息双向oracle；核类型/包内容/依赖/表示规则/生成器/目标/type support身份参与缓存，变更只失效真实消费者；交1009同一产物和布局语料 | AC-03、AC-DATA；V-02、V-DATA、V-DATA-NATIVE |
| [ ] T-04 | work | T-03 | 验证边界值、无效UTF-8/超界/超资源/依赖缺失/类型错配、float特殊值与缓存失效，补错误布局/序列化分型反例；跑受影响完整职责组和必要消费者 | AC-04、AC-DATA；V-03、V-DATA、V-DATA-NATIVE |
| [ ] T-05 | review | T-01..04 | 在同一权威实施树独立审查全部AC/R06责任与SD-01；扫描未经批准延期/workaround，新增具名债候选记入docs/plans/KNOWN-DEBT-AND-RISKS.md；运行必要定向反例，记录冻结revision/commit | AC-05；独立review收据，不能由实现者自测替代 |
| [ ] T-06 | merge | T-05 pass及后续merge授权 | 核已审来源合入、沉淀受验规范/Plan摘要，交下游；材料全路径对账，guard clean后清理唯一树/分支与scope，按本仓archive路径归档 | AC-06；来源/摘要/hash/清理收据 |

未来唯一语言worktree：D:/autostack/.wt/lang-1008/auto-lang，分支plan-1008-dev；本轮不创建。跨仓若需实现，由1007绑定同组真实仓/当地Plan与owner后再建，禁止junction/symlink。测试/生成代码等计划材料仅D:/autostack/plan-artifacts/plan-1008/，开工登记owner/用途/在途；正常构建可在专属worktree，确需外置target只在该scope。收尾摘要折叠进Plan后删scope，未知归属fail-closed，不创建attachments或其他证据目录。

## 9. 复审记录

2026-11-25 stage=new，PLAN-1008 r4，outcome=pass（规划静态核查）。细化T-01..04、AC-DATA、V-DATA、V-DATA-NATIVE、SD-DATA。原任务、AC/SD身份和前置未变，全部功能验收待执行。下一步待1007正式切片及实施授权后核T-01。

2026-11-12数据合同交接：stage=new，revision=3，仅文档修订；新增V-DATA/AC-DATA/SD-DATA，全部未执行。保留历史完成标记/原红/限制；不声明新计量、零拷贝或安全借用通过。

2026-11-12规划交接：stage=new，revision=2；本轮仅修合同，未运行新增样例。保留原进度/原证据，新增官方覆盖未执行，功能独立review/merge仍pending。next=按当前授权/正式依赖继续，未授予新Plan实施或GUI权限。


2026-11-12：stage=new，revision=1，outcome=pass（仅草案合同完整性/文档交接，非功能独立review或可开工PASS），execution_authorized=false；next=保持drafting，取得实施指令后先核§2/§10和T-01前置。新增T-01..06/AC-01..06/SD-01，全部未执行。正式T-05/06无证据，未reviewed/archived。

## 10. 待澄清事项

具体包名/CLI与float/wstring策略沿1007冻结；未冻结不能写虚构可运行命令。支持矩阵包含的形态不得以未决名义后移。

这些决定有具名任务owner，不为本次规划追加确认流程；影响依赖工作的事实未定则不执行相应腿。首阶段不得据“范围冻结”自行删Design57 required；新增平台/验收语义改变须修约，保留旧结果与理由。
