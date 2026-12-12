---
plan_id: PLAN-1341
status: executing
feature_name: ROS2 嵌套记录与集合的批量转换
author: [Codex]
created_at: 2026-12-13
updated_at: 2026-12-13
plan_revision: 1
supersedes_spec_components: [docs/specs/ros2-sdk/interfaces-and-type-support.md]
new_spec_components: []
touched_goals: []
affects: [ros2-sdk]
current_step: 0
total_steps: 6
depends_on: [PLAN-1340]
---

# [PLAN-1341] ROS2 嵌套记录与集合的批量转换

## 0. 变更摘要

2026-12-13 r1，用户按 Design 57 子设计要求建计划。已获顺序交付授权，执行中 0/6。前置 PLAN-1340，交付给 PLAN-1342。本计划负责普通字段、列表批量传递和预算。

## 1. 目标

让 1008 的普通值表示可在生成的 Topic 中双向转换，抽出供请求、响应、目标、反馈及结果复用的分段转换。

## 2. 架构方案

核对过的字段模型 → 分段读写描述与构造器 → 标量或按类型传块 → 原生消息。组合字段按列传递并验证偏移，先完整校验再提交。

支持普通定长、有界及无界序列，按声明和预算双重约束。普通集合累计 65,536 项，字符串按声明及默认字节预算，消息与会话上限分别检查。视图不降级为 List，专用载荷交 1344。

## 3. 技术栈

Ubuntu 22.04 x86_64 glibc、Humble、rmw_fastrtps_cpp、ros-env 0.3.0、rclrs 0.8.0、ament/colcon。普通 Auto 源经 ACE 调度器与 AV、新 A2R 实际运行，共用受检 provider。SDK 代码和 ROS 依赖归 `auto-ros2`，语言仓维护协调计划与规范。

## 4. 需求分析与背景调查

依据[总览](../specs/overview.md)、[已交 SDK](../specs/ros2-sdk/project.md)、[Design 57](../design/57-auto-ros2-sdk.md)及[端点设计](../design/ros2/typed-endpoint-bindings.md) §3、§4.1、§5，对应[专项路线 §2](../design/strategy/ros2-sdk-delivery-roadmap.md#2-阶段与正式计划) B3。设计语义基线为 `auto-lang@2a6016177e` 的子设计 §2–8。

核查 `auto-ros2@742ac11`。`auto_ros2/schema.py` 的 `declarations` 已给出 List、嵌套记录、RosI16/RosU16 和常量。`auto_ros2/cdr.py`、`tests/test_interfaces.py` 验证显式交换。`crates/foreign-contract/src/resource.rs` 的 OwnedBytes 不能证明任意集合可在两端往返。

PLAN-1340 已审交付归档。执行前核其独立复审、落主提交、SDK 与 ABI 版本，并在 PLAN-1340 实际产物上复现正控。本组新增路径在对应计划交付前均为拟议，已有路径相对 SDK 根，`crates/` 相对语言仓。执行时按两仓 AGENTS 核共同计划、写入范围和专用 Linux 环境，使用隔离回环。用户另准 1339–1345 使用 Ubuntu-22.04 WSL 专项，两个构建线程，可与 Windows 任务并行。/home/visus/.cache/auto-ros2-1341 登记为合入即删的临时缓存。

## 5. 详细设计

下表依次对应 T-01 至 T-04。各阶段的产物必须进入下一阶段的真实消费者。业务代码不填数字种类、字段索引或 ABI。禁止按样例特判、静默降级至旧入口及将默认数据冒充成功。

| 责任 | 路径及实现约束 |
|---|---|
| 批量通路 | 用 `tools/host/src/main.rs`、`crates/foreign-contract/src/resource.rs` 和两端实际消费者验证列表参数、返回及异常退出，核每块调用次数 |
| 字段保真 | 扩展 `auto_ros2/schema.py` 与 `auto_ros2/endpoints.py` 生成递归构造器、默认值、常量和标量转换，复用实际 ROSIDL 定义 |
| 集合边界 | 生成普通集合与嵌套变长字段的双向转换，检查偏移单调、末端长度、乘加溢出及路径诊断 |
| 资源和兼容 | 扩展 `provider/runtime.rs` 读写暂存与失败回收。拟新增 `tests/record_conversion.py` 对照原生值并复跑旧显式 CDR 用例 |

合入时更新 Design 57 §2/§10 和专项路线 B3 的实交边界，绑定提交与未测项。保留官方示例、业务和发行的独立验收。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | docs/specs/ros2-sdk/interfaces-and-type-support.md | 从声明及显式交换扩展到普通嵌套值的分段双向转换、预算与错误 | 可复用的记录分段读写 | AC-01、AC-02、AC-03、AC-04 |

## 6. 测试设计

以下均未执行。T-01 在 SDK 新增 `tools/check-record-conversion`，提供 `python3 tools/check-record-conversion --case V-01` 至 `V-04` 与无筛选全组。T-02 至 T-04 各补对应案例。先冻结样本、校验值、截止、资源限制、对端命令与独立域。各例用实际构建或安装入口，校验所有子项，空选择、超时及被测进程非预期退出均判失败。

| 用例 | 输入和对照 | 必须观察到的结果 |
|---|---|---|
| V-01 | 同一字段传 0、1、1024 项 i32，加入负数及极值，取回后跨挂起读取，强制转换中断 | 两端逐值相等，同布局同块数调用不随项数线性增长，中断归还暂存且可重试 |
| V-02 | Twist、含默认值与常量的自定义嵌套消息、空记录。覆盖有符号与无符号 8/16/32/64 位、bool、f32/f64、负零、NaN 与正负无穷 | 原生独立读回字段、宽度与符号，按 1008 规则核浮点。空记录占位不外泄，16 位高低字节无损 |
| V-03 | 固定长度少一与多一、有界上限及加一、无界空集、字符串列表、含序列的嵌套消息数组、坏偏移及累计 65,536 与 65,537 项 | 合法长度和顺序双向一致，错误精确到字段和分段，分配前拒绝溢出，未发布半条消息 |
| V-04 | 并发写到共享字节边界，下一笔超限，取消部分写入或读取，再复用节点。检查声明为视图的数值块 | 失败不提交，余额归零。普通路径无额外 CDR，未交视图明确拒绝，既有显式交换仍可用 |

按 SDK README 准备旧版对照，定向入口 `python3 tools/check_interfaces.py`。新应用使用 `colcon --log-base "$A/log" build --paths "$A/app" --build-base "$A/build" --install-base "$A/install"`，加载安装前缀后分别 `ros2 run "$PKG" "${APP}_av"` 和 `ros2 run "$PKG" "${APP}_a2r"`。A 指登记范围内的独立案例目录。原生对端在独立进程，记录值、事件顺序、错误发生阶段、发送计数、资源峰值和最终余额。安装环境核依赖与源码隔离，不能只看父进程退出码。

work 跑定向反例和受影响完整组，review 核证据并独立复验关键反例，merge 在冻结提交核受影响并集。仅改 SDK 使用 SDK 入口。若涉及 ACE 通用缺口，先交无 ROS 的最小反例给对应 owner，确认独立修复范围后按触面选择 `cargo t auto-bindgen ace-foreign-contract ace-abi`、`cargo t ace-source ace-host ace-runtime ace-av ace-a2x ace-rust-lowering` 中的完整职责组与实际消费者。Windows 排除 Linux/WSL。批量 `cargo t all` 按到期规则另核。记录准备、发现、执行、清理和总耗时、列出/运行/排除数、首次失败及重放。

## 7. 验收标准

- AC-01（work）批量通路须满足 V-01。两端逐值相等，同布局同块数调用不随项数线性增长，中断归还暂存且可重试。
- AC-02（work）字段保真须满足 V-02。原生独立读回字段、宽度与符号，按 1008 规则核浮点。空记录占位不外泄，16 位高低字节无损。
- AC-03（work）集合边界须满足 V-03。合法长度和顺序双向一致，错误精确到字段和分段，分配前拒绝溢出，未发布半条消息。
- AC-04（work）资源和兼容须满足 V-04。失败不提交，余额归零。普通路径无额外 CDR，未交视图明确拒绝，既有显式交换仍可用。
- AC-05（review）独立追踪实际输入至最终消费者，复查 AC-01 至 AC-04 与所有 SD。确认反例能识别错误实现，未执行项、绕行、告警、格式及遗留风险均有结论。
- AC-06（merge）同源合入、规范落点、验证摘要与下游交接一致，登记路径、缓存和临时树全部对账。

## 8. 执行步骤

采用桌面实施树 `C:/Users/zhaop/.codex/worktrees/lang-1341/auto-lang` 与同组 `auto-ros2`，分支 `codex/plan-1341-dev`，每仓一棵树，禁止链接。材料、外部消费者、临时安装和外置缓存登记在 `D:/autostack/plan-artifacts/plan-1341/`。有任务跟踪器时按下列 ID 登记依赖和结果。

- [ ] T-01（work，依赖 PLAN-1340 正式交付及实施指令）核 §4 身份并建立 `tools/check-record-conversion`。用 `tools/host/src/main.rs`、`crates/foreign-contract/src/resource.rs` 和两端实际消费者验证列表参数、返回及异常退出，核每块调用次数，按 §5 执行 V-01，记录 AC-01 的可重放证据。
- [ ] T-02（work，依赖 T-01）扩展 `auto_ros2/schema.py` 与 `auto_ros2/endpoints.py` 生成递归构造器、默认值、常量和标量转换，复用实际 ROSIDL 定义，按 §5 执行 V-02，记录 AC-02 的可重放证据。
- [ ] T-03（work，依赖 T-02）生成普通集合与嵌套变长字段的双向转换，检查偏移单调、末端长度、乘加溢出及路径诊断，按 §5 执行 V-03，记录 AC-03 的可重放证据。
- [ ] T-04（work，依赖 T-03）扩展 `provider/runtime.rs` 读写暂存与失败回收，按 §5 执行 V-04，记录 AC-04 的可重放证据。
- [ ] T-05（review，依赖 T-04 和冻结提交）独立核对 AC-05，按提交和 revision 留结论，具名遗漏记入 `docs/plans/KNOWN-DEBT-AND-RISKS.md`。
- [ ] T-06（merge，依赖 T-05 通过及合入授权）核 AC-06，沉淀 §5 增量和 §9 摘要，逐仓 guard clean 后清理树与分支，核材料全路径并归档。

## 9. 复审记录

2026-12-13 · stage: work · r1 · 依序交付授权。前置 PLAN-1340 已审合入，SDK 基线 84ca3fbf1bcfd8a916a85e78ae3adc894e4bd9d2。开始 T-01。

2026-12-13 · stage: new · PLAN-1341 · revision: 1 · outcome: pass（建档）· next: work（待 PLAN-1340 正式交付及实施指令）。尚无实现、运行或独立复审结果。

## 10. 待澄清事项

T-01 由 ACE owner 核 `List<i32>` 和嵌套列是否真能双向传块。缺通用能力时以无 ROS 对照补齐并复验，不能引入逐元素 FFI 或 CDR 中转。
