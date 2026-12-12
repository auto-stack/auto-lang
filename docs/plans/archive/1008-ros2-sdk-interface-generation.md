---
plan_id: PLAN-1008
status: archived
feature_name: ROS2接口包与Auto类型生成
author: [Codex]
created_at: 2026-11-12
updated_at: 2026-12-13
plan_revision: 5
current_step: 6
total_steps: 6
depends_on: [PLAN-1007]
supersedes_spec_components: []
new_spec_components: [docs/specs/ros2-sdk/interfaces-and-type-support.md]
touched_goals: []
---

# [PLAN-1008] ROS2接口包与Auto类型生成

## 0. 变更摘要

2026-12-13 交付 6/6。17 根 Humble 接口及依赖生成，Auto 记录与真实 AV、C++/Python 双向核验和 RMW 批量读取。Python 8/8、Rust 5/5。运行时跨挂起、发布和整链计量分别交 1009、1010。

2026-12-12 r5接收1007正式交付。冻结可复用的ROSIDL输入、类型身份及已交字节视图的适用范围，明确通用生成与类型化访问仍由1008交付。状态为drafting 0/6。

2026-11-25 r4：将小消息Auto原生 `type`、大载荷类型化视图和序列化消息分型写入生成合同，细化V-DATA、AC-DATA、SD-DATA及原T-01..04。状态仍为drafting 0/6。

2026-11-12 r3数据路径增补：用户要求针对ROS2数据专门适配并减少复制/序列化，纳入Design57 §12 DP-01..08。本轮只修合同，不运行新探针、不改ACE核心/上游，不放宽M1-TAG或当前不合并限制；原任务/AC与历史证据保留，旧功能绿不核销新增计量/生命周期义务。

2026-11-12 r2：仅规划修订，接入官方基础示例/1018和turtlesim/1019的职责、类型与验收接洽；原T-01..06、AC-01..06、SD-01及全部R06义务保留，未实施。

2026-11-12 r1，仅规划，0/6未执行。用户要求面向实际工作的SDK专项设计与阶段路线，暂不实施；不授权建仓/worktree、探针、接口生成/SDK、构建、设备/GUI运行、提交、merge或发布。本次只写设计/计划与导航，未来任务的命令/证据均为拟议。

设计权威：[Design57](../../design/57-auto-ros2-sdk.md)；[R0–R5路线](../../design/strategy/ros2-sdk-delivery-roadmap.md)。本包负责R06-02，支持R06-01/08/09；不能以bridge demo代required，也不削ACE/AGE/Linux原门。

## 1. 目标

交付§8中本包独立结果，以§6可观察oracle验证。非目标：本包之外的其他阶段、所有平台排列、新机器人算法、自制DDS、legacy兜底、未经批准跨仓代码改动。所有义务仍required，未执行/环境限制不计PASS。

## 2. 架构方案

1007于2026-12-09以r24、24/24归档，实现 `cbdd0622fc`、规范 `98235ae3d2`。消费[平台与provider规范](../../specs/ros2-sdk/platform-and-provider.md)、[官方示例输入规范](../../specs/ros2-sdk/official-example-input.md)和[归档收据](1007-ros2-sdk-platform-and-provider-contract.md)。 本包同时核960/962/963的模块、聚合和泛型能力。生成的Auto类型与受检绑定从同一份ROSIDL模型派生，供1009/1010消费。

SDK承载仓按1007冻结为独立兄弟仓 `D:/autostack/auto-ros2`，当前未建仓。本次仅更新文档。实施需确认当地Plan/owner及同组worktree，ROS依赖留在SDK仓。

## 3. 技术栈

Auto/ACE AV、新A2R、Rust/C ABI宿主shim、ROSIDL与原生ROS工具。ROS/RMW/provider沿1007的Humble基线，本包T-01核验证环境和具体工具入口。非代码构建输出与外部消费者均显式指定统一材料scope。

## 4. 需求分析与背景调查

2026-12-12用户授权仅限路线与计划修订。核查基线 `c168588c30`，ACE代码已由1277提升至根 `crates/`。1007-A的五类原生schema对照与SD-02的13份Humble IDL摘要是正式来源。主线 `crates/foreign-contract/src/view.rs` 的 `ForeignView` 和 `crates/abi/tests/p1007_phase_b_linux_contract.rs` 的 Image `view_len/view_at/view_close` 提供通用字节视图及双端基线。参考provider `crates/abi/rustside/ros2_humble.rs` 的 `ros_add_two_ints` 只通过 `i32` 边界传值，收到ROS `i64` 结果后作窄化检查。通用ROSIDL生成、完整字段宽度和布局批量读取仍待本包验证。

## 5. 详细设计

采用Design57 §3/5规定的类型身份、状态、资源/时钟不变量。所有公开入口必须可命名诊断缺失provider/错版本/超预算，错误不能退成成功空值。以下任务对可执行路径和证据闭合负责。

### 首组官方类型语料（r2增补）

新增1018/1019消费者固定语料：std_msgs/msg/String、example_interfaces/srv/AddTwoInts、example_interfaces/action/Fibonacci、geometry_msgs/msg/Twist、turtlesim/msg/Pose、srv/Spawn/Kill/SetPen、action/RotateAbsolute、std_srvs/srv/Empty及所需依赖。由T-02/03生成/对拍，T-04负责错包/错版/字段和缓存反例；沿已有通用生成入口，不新建示例特判。对照action_tutorials_interfaces/Fibonacci保留不同类型身份：不能因同名把sequence与partial_sequence或各自结果布局混用。Pose/Spawn/RotateAbsolute含float32，Twist含嵌套float64；宽度/字段/布局须真实受检。新语料与原标准/项目接口、传感器语料并集，不挤掉原范围。

### ROS数据表示与类型支持

首批直接复用SD-02锁定的13份IDL及依赖身份，保留两个 `Fibonacci` 的包名/反馈字段差别，`turtlesim` 的 `/clear` 和 `/reset` 共用 `std_srvs/srv/Empty`。先以 `AddTwoInts` 和 `Image` 核生成端到端接缝，再覆盖 `PointCloud2`、其余官方输入及项目自定义接口。参考provider的窄整数调用与逐字节视图可保留为近邻对照。通用生成器必须保全 `AddTwoInts` 的 `i64` 字段，并由实际消费者对照；运行时传输可行性和完整服务互通由1009联调核验。

- 接口包及依赖 → ROSIDL解析模型 → 同一生成规则产出Auto类型/访问器、原生type support绑定和身份清单。小消息及小型Service请求/响应生成可直接访问字段的原生 `type`。保留数值位宽、嵌套、固定数组、有界与无界sequence、字符串上限、常量和默认值。T-01冻结接口或字段的表示、尺度预算和准入规则，同一字段在AV/A2R和不同帧中保持同一公开类型，超预算返回具名错误。
- Image、PointCloud2和大数值载荷生成类型化元数据与只读布局描述。描述含受检owner引用、所属代次、payload范围、元素类型、维度、步长、字段偏移、字节序和访问权限中适用的事实。访问前校验 `step × height` 或 `row_step × height` 与有效长度、通道/字段宽度、乘加溢出及范围。保留合法padding和跨步。兼容布局可以借用原缓冲区，合法非对齐或异端序选择受检读取，需连续数组或可写值时允许显式物化。按行、列或块访问，大载荷不逐元素装箱。
- 原生typed表示与带类型/编码身份的序列化表示分型。序列化字节进入明确解码或原样转发入口。类型名、接口内容、依赖闭包、生成器、字段表示规则、目标和type support身份共同参与产物准入与缓存。1008产出视图描述与访问接口，1009负责借用作用域、跨 `await` 持有owner及复制回退，1010核对双端消费。

完整计量口径沿[Design57 §12](../../design/57-auto-ros2-sdk.md#12-ros2传感器数据的专门适配与低复制合同2026-11-12仅规划)。1008核生成产物和读取边界，1009/1010核实际生命周期及整条路径的计量。

### 规范增量

| delta_id | add/modify/retire | target | before/after rule | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | add | docs/specs/ros2-sdk/interfaces-and-type-support.md（拟新增） | 当前无此已交SDK规范；交付后记录本包受验行为/支持与拒绝集、owner/真实入口/证据 | 仅沉淀实际通过能力，不把规划伪装current-state | AC-01..06 |
| SD-DATA | add | docs/specs/ros2-sdk/interfaces-and-type-support.md（拟新增部分） | 记录小消息原生type、大载荷视图描述、批量/异布局读取、序列化分型、生成身份与拒绝规则，及与1009 owner合同的交接 | 同一schema双端稳定生成，数据与布局受检 | AC-DATA |

本轮只更新设计与计划。SD-01/SD-DATA为交付后拟沉淀的规范，沿1007的独立SDK仓边界在实施时核实际owner和文档归属。touched_goals保留现值。

## 6. 测试设计

内部工作验证由实现者负责；T-05独立上下文复审，不把自测当独立review；最终角色/工具在实施前记录，本次不派agent。拟补充用例由T-02..04建立可运行入口，目前全部未执行：

| Case ID / AC | invariant / input | entrypoint / producer→consumer | observable oracle | coverage boundary |
|---|---|---|---|---|
| V-DATA / AC-DATA | Image/PointCloud2覆盖连续与带padding布局、合法非对齐/异端序、合法空载荷、长度溢出/越界字段、原生和序列化类型混用 | T-02生成→T-03原生type support和实际批量访问器→T-04注入坏布局/错身份 | 独立原生端核原始字节和访问结果。示例2×2 mono8、step=3、字节`[1,2,0xAA,3,4,0xBB]`时第二行有效像素为`[3,4]`，保留原padding。异端序点云的数值正确，坏布局和错模式在读取前具名拒绝 | 生成与布局端未执行，跨挂起与整链复制量由1009/1010验 |
| V-DATA-NATIVE / AC-DATA | Twist、Imu及小型Service请求/响应，核原生字段、嵌套、位宽及默认值。AddTwoInts使用超出i32的合法i64输入/结果，切换生成规则或type support身份 | T-02生成→T-03普通Auto字段与原生C++/Python值对照，T-04喂旧产物 | 生成的字段和受检绑定保持i64，原生对照读回一致。身份变更导致失效或派发前拒绝，未变输入可复用。真实通用Service派发由1009联调复核 | 拟议正反例，1007窄入口只作对照，保V-01/V-07 |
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
| [✅] T-01 | work | 1007已正式交接；未来实施授权 | 在独立SDK仓核当地owner、Plan、Linux runner与生成器入口。消费1007锁定的Humble包/IDL/预算，以AddTwoInts的i64和Image的step/视图核接口、表示规则与布局绑定。与1009 T-01对齐版本化类型、布局和owner描述，登记ACE缺口 | AC-01；冻结可供1009并行工作的接口合同及验证入口 |
| [✅] T-02 | work | T-01 | 复用ROSIDL生成标准及项目.msg/.srv/.action与包依赖，保原位宽/浮点/UTF-8/数组/sequence/嵌套/常量与默认值映射；产出原生type、视图描述、批量访问器及带来源的type support绑定 | AC-02、AC-DATA；V-01、V-DATA、V-DATA-NATIVE |
| [✅] T-03 | work | T-02 | 接通原生C++/Python消息双向oracle；核类型/包内容/依赖/表示规则/生成器/目标/type support身份参与缓存，变更只失效真实消费者；交1009同一产物和布局语料 | AC-03、AC-DATA；V-02、V-DATA、V-DATA-NATIVE |
| [✅] T-04 | work | T-03 | 验证边界值、无效UTF-8/超界/超资源/依赖缺失/类型错配、float特殊值与缓存失效，补错误布局/序列化分型反例；跑受影响完整职责组和必要消费者 | AC-04、AC-DATA；V-03、V-DATA、V-DATA-NATIVE |
| [✅] T-05 | review | T-01..04 | 在同一权威实施树独立审查全部AC/R06责任与SD-01；扫描未经批准延期/workaround，新增具名债候选记入docs/plans/KNOWN-DEBT-AND-RISKS.md；运行必要定向反例，记录冻结revision/commit | AC-05；独立review收据，不能由实现者自测替代 |
| [✅] T-06 | merge | T-05 pass及后续merge授权 | 核已审来源合入、沉淀受验规范/Plan摘要，交下游；材料全路径对账，guard clean后清理唯一树/分支与scope，按本仓archive路径归档 | AC-06；来源/摘要/hash/清理收据 |

未来唯一语言worktree为 `D:/autostack/.wt/lang-1008/auto-lang`，分支 `plan-1008-dev`。开工时按1007冻结的产品仓边界核同组 `auto-ros2` 路径、当地Plan与owner，禁止junction/symlink。测试/生成代码等计划材料仅放 `D:/autostack/plan-artifacts/plan-1008/`，按仓规登记、汇总与清理。

## 9. 复审记录

2026-12-13 stage=merge outcome=pass。SDK b84c8a1，语言 ed2b352701，已核主线同源。range-diff 81cd40a46b→4131d71792、12fc50ef33→ed2b352701 均等价，语言依赖无差异。两树 wt-guard clean 后移除，分支与空组已删。统一 scope plan-1008 下 base/schema/build/install/tmp/target 和日志核无活跃占用，两个 colcon 日志链接仅摘链接，复扫 clean 后删除 3035 文件 1102125915 字节，无其他输出或持有。 [交付报告](../../reports/plan-1008.md)。

2026-12-13 stage=review，review_scope=final，r5，outcome=pass，独立 Codex review1008。复用冻结 13/13，修复后 AC-01..05/07/DATA 与 R06-02 通过，SD-01/SD-DATA 受验。 [正式复审](../../reviews/plan-1008.md)。待 T-06。

2026-12-13 stage=work r5 repair 1 execution_done，T-01..04。SDK b84c8a1，规范 12fc50ef33，重生成 20f90ba4f9c8de1811d3f4b9b624a4267751171f6a2e83483168451fa655ad3a。相同命令与准备，WSL 并行限2线程，cargo fmt 两 manifest 过，重建 layout 224.641s；Python 发现8用1.385065s、运行13.281s、总16.852s。test_all_interfaces（含 decode→encode）3.168923、av_values 1.242806、cpp_wire 0.998081、declaration_drift（常量/默认改删和数组）2.298311、identity 3.131625、limits 1.211244、malformed_sources 0.105054、width_defaults 1.117874s。Rust layout 发现5用0.053996s，cloud_column 0.053594、image_stride 1.429842、layout_overflow 1.705160、numeric_block 1.652498、packed_and_empty 1.466358s（含连续访问、空 Cloud、同值额外一次复制导致指针不等）总6.361849s。13/13，0 排除，清理随用例未另计，未观测项目仍 unknown。next=T-05 复核。

2026-12-13 stage=review 独立 reviewer review1008，fc24b96/81cd40a46b，needs_fix。Sample.msg 单改 LIMIT=6 / low=-9 与 IDL、原生 4/-7 漂移仍生成成功，原生正反例 3.019609s。Image / Sample decode 后 memoryview 重编码报 expected-bytes，复现 1.986089s。另补连续非空与空点云及额外复制的独立计量。重开 T-02..04。

2026-12-13 stage=work r5 outcome=execution_done。用户随后明确三计划 WSL 专项预构建与验证可并行 Windows，限 2 构建线程，Windows 统一回归排队。T-01..04，AC-01..04/07/DATA，SD-01/SD-DATA 候选见 81cd40a46b，代码 fc24b96，两树干净。SDK README 命令 WSL 冻结 union 在 00:02:39 通过占用复查（另等约70s），生成目录 efdced2b3c8201efff9c0730c8510c544d72c7504033b4a60bd54428eeba9da0；复用同源码 colcon、AV 准备。cargo fmt --check 两 manifest exit0，cargo test --offline --locked --no-run --test layout 19.765s 无警告，python3 tools/check_interfaces.py 发现7用0.549013s、运行5.554s、总6.450s。test_all_interfaces 1.105830、av_values 0.780291、cpp_wire 0.661055、identity 1.748564、limits 0.610245、malformed_sources 0.055293、width_defaults 0.589829s。Rust layout --list 0.029129s，各 --exact 子进程 cloud_column 0.041023、image_stride 0.043079、layout_overflow 0.035065、numeric_block 0.038528s，含发现总0.187063s。11/11，0排除，清理包含于用例未单测。语言树只改规范，未改任何语言 crate，无对应 cargo t 组触发。next=T-05 独立上下文确认。


2026-12-13 work 迭代。SDK fc24b96be871d5f4c27849716762bac9e61fa131，语言规范 81cd40a46b257a4716a62ee404f82ef854e8375a。用户批准 WSL 专项仍按整机空闲开跑。约 23:19 开始排队，Windows 的 1336、UI 180/196、OS 及图形构建交错，23:56:19 通过空闲检查，约 37 min 资源等待另列。环境 PYTHONNOUSERSITE=1，dev/debug 两线程。命令按 SDK README，colcon build lab_interfaces 42.022s，1 包成功，工具 cargo build --offline --manifest-path tools/av/Cargo.toml 147.266s，cargo test --offline --no-run --test layout 23.336s。语言上游未动，既有 ace-core/av-core/lowering 警告 26/6/1（unused/private 等，未更改其源，未抑制），SDK 自身无警告。

首轮 17 根 test_all_interfaces 值一致但 15.402445s 超时门失败，另 test_cpp_wire 1.664412、identity 8.060689、limits 1.800639、malformed_sources 0.543178、width_defaults 1.575338s 通过。逐分段重复解析/验证改为每 Package 对所有根及依赖一次准入。6 项同口径 14.389s，逐项 3.943983/2.531431/5.134644/1.291556/0.374404/1.109548s 均过。初版 layout 4/4，发现 0.028134，cloud_column 0.028151、image_stride 0.026844、layout_overflow 0.028547、numeric_block 0.025656s。指针相等证实块借原生缓冲，column 为调用者切片写入，布局有字段 Vec 元数据分配，其他分配量与 C/RMW 内部 unknown。显式 CDR 独立分配，不声称 DDS 零拷贝。

ACE 迭代 test_av_values 首红 0.823s 顶层 const 不支持，0.947s 缺 i16/u16，经无参访问函数及 RosI16/RosU16 双字节记录保符号和位宽，原生/CDR 不变，0.811s 过。补 Imu 数组初红 0.965s 字面量位置，改先绑定再 move，0.878s 过。字段直接对照 Pose、Twist、Imu、Sample 常量、AddTwoInts；C++ 独立 rclcpp::Serialization 解请求回响应，含 i64 两端和正负超 i32。


2026-12-12 work/T-01。SDK 本地主仓 D:/autostack/auto-ros2，初始 3364a87c45cc，owner 和共享 Plan 在 SDK AGENTS.md 明确。WSL 初报 I/O 5，用户授权单独重启 Ubuntu-22.04 后仍 CreateInstance/E_FAIL，核两发行版 Stopped 后经授权 wsl --shutdown 复位，单启 Ubuntu-22.04。x86_64 22.04.5、rustc 1.97.1、Humble，dpkg-query 对 SD-02 包 13/13、hashlib.sha256 对 share/*.idl 13/13 全同，rclrs 0.8.0、ros-env 0.3.0 可用。仅 loopback，domain 78。运行 python3 -m auto_ros2.schema -o "$A/base" 加 SD-02 13 项与 sensor_msgs/msg/Imu，后续 colcon 增 lab_interfaces/msg/Sample、srv/Scale、action/Measure 共17根。受检 Auto 表示规则 humble/typed-v1，i/u 8/16/32/64、f32/64、Str、List 加固定或有界形态，Image/PointCloud2.data 用只读 owner+generation、行跨度、字节序与有效范围，原生/显式 CDR 分型。64 MiB、普通序列累计 65536 元素、字符串默认 65536 UTF-8 字节，wstring 和附加 IDL 构造拒绝。1009 接受相同 ROSIDL/生成身份和 Rust 只读布局。ACE 受验入口 compile_aggregates_source → AV，运行时双端归后续。SDK 外不新增 ROS 依赖。

首次 colcon 36.419s 因 setuptools/packaging 冲突退出1，改用 PYTHONNOUSERSITE=1。定向 Python 启动曾覆盖 PYTHONPATH、遗漏 setUpClass，均已修正。14 根原生对拍初跑 5.442192s 有 8 项 CDR 对齐字节差异，修正为逐字段/载荷对照与严格末尾 4 字节对齐边界，保留行内 padding 原字节核验，重放 0.690126s，加 IDL/源字段对照后 1.707353s 通过。仅为迭代证据。


2026-12-12 stage=work，r5，用户授权按1008→1009→1010完成，另明确允许三计划使用 WSL Ubuntu-22.04 专项验证，Windows 固定组继续排除 Linux/WSL。由 Codex 实施，T-05 使用独立上下文只读复审。SDK owner auto-ros2，沿用本计划同步管理。桌面托管同组路径 C:/Users/zhaop/.codex/worktrees/lang-1008/{auto-lang,auto-ros2}，分支 codex/plan-1008-dev，语言基线 774b20ef4d。材料 D:/autostack/plan-artifacts/plan-1008/。

2026-12-12 stage=new，PLAN-1008 r5，outcome=pass（文档合同核查）。T-01及V-DATA-NATIVE绑定1007正式来源并区分窄入口与完整i64验收。next=work/T-01，待实施授权及SDK仓落位。

2026-11-25 stage=new，PLAN-1008 r4，outcome=pass（规划静态核查）。细化T-01..04、AC-DATA、V-DATA、V-DATA-NATIVE、SD-DATA。原任务、AC/SD身份和前置未变，全部功能验收待执行。下一步待1007正式切片及实施授权后核T-01。

2026-11-12数据合同交接：stage=new，revision=3，仅文档修订；新增V-DATA/AC-DATA/SD-DATA，全部未执行。保留历史完成标记/原红/限制；不声明新计量、零拷贝或安全借用通过。

2026-11-12规划交接：stage=new，revision=2；本轮仅修合同，未运行新增样例。保留原进度/原证据，新增官方覆盖未执行，功能独立review/merge仍pending。next=按当前授权/正式依赖继续，未授予新Plan实施或GUI权限。


2026-11-12：stage=new，revision=1，outcome=pass（仅草案合同完整性/文档交接，非功能独立review或可开工PASS），execution_authorized=false；next=保持drafting，取得实施指令后先核§2/§10和T-01前置。新增T-01..06/AC-01..06/SD-01，全部未执行。正式T-05/06无证据，未reviewed/archived。

## 10. 待澄清事项

T-01核独立SDK仓与包名/CLI，并按1007冻结的接口清单落实float/wstring策略、type support准入和同组归属。具体CLI由本包实施并验证。

这些决定有具名任务owner，不为本次规划追加确认流程；影响依赖工作的事实未定则不执行相应腿。首阶段不得据“范围冻结”自行删Design57 required；新增平台/验收语义改变须修约，保留旧结果与理由。
