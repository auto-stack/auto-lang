---
plan_id: PLAN-1344
status: executing
feature_name: ROS2 生成端点的大载荷与所有权
author: [Codex]
created_at: 2026-12-13
updated_at: 2026-12-13
plan_revision: 1
supersedes_spec_components: [docs/specs/ros2-sdk/runtime-and-task-semantics.md, docs/specs/ros2-sdk/ace-tooling-and-packaging.md]
new_spec_components: []
touched_goals: []
affects: [ros2-sdk]
current_step: 0
total_steps: 6
depends_on: [PLAN-1343]
---

# [PLAN-1344] ROS2 生成端点的大载荷与所有权

## 0. 变更摘要

2026-12-13 r1，用户按 Design 57 子设计要求建计划。已获顺序交付授权，执行中 0/6。前置 PLAN-1343，交付给 PLAN-1345。本计划负责六种角色中的视图、转移和低复制。

## 1. 目标

让生成端点对视图字段保留现有布局、批读、转移和复制保证。覆盖嵌套消息、请求、应答、目标、反馈、结果的 owner，防止生命周期或驻留回退。

## 2. 架构方案

声明选择表示 → 原生消息及受检 owner → 完成端口 → 外层记录持有 → 同步借读或保留重借 → 转移或最终释放。写端独占，读端共享。

遵循 Design 57 §12 和 DP-01..08，适用数值块按声明阈值 65,536 项分流。无变换路径 SDK 额外深复制及重编码为零，显式回退一次。禁止把描述符当数据，外部 C/RMW 分配未知继续单列。

## 3. 技术栈

Ubuntu 22.04 x86_64 glibc、Humble、rmw_fastrtps_cpp、ros-env 0.3.0、rclrs 0.8.0、ament/colcon。普通 Auto 源经 ACE 调度器与 AV、新 A2R 实际运行，共用受检 provider。SDK 代码和 ROS 依赖归 `auto-ros2`，语言仓维护协调计划与规范。

## 4. 需求分析与背景调查

依据[总览](../specs/overview.md)、[已交 SDK](../specs/ros2-sdk/project.md)、[Design 57](../design/57-auto-ros2-sdk.md)及[端点设计](../design/ros2/typed-endpoint-bindings.md) §4.2、§5、§7，对应[专项路线 §2](../design/strategy/ros2-sdk-delivery-roadmap.md#2-阶段与正式计划) B6。设计语义基线为 `auto-lang@2a6016177e` 的子设计 §2–8。

核查 `auto-ros2@742ac11`。`src/frame.rs` 的 Payload 当前适配 Image 和 PointCloud2，`src/native.rs` 校验布局。`provider/runtime.rs` 的 `ros_receive` 传四字节描述符，`tests/installed.py` 与 `tools/measure-installed` 有旧工程的复制对照。嵌套请求和反馈的外层 owner 尚无实证。

PLAN-1343 已审交付归档。执行前核其独立复审、落主提交、SDK 与 ABI 版本，并在 PLAN-1343 实际产物上复现正控。本组新增路径在对应计划交付前均为拟议，已有路径相对 SDK 根，`crates/` 相对语言仓。执行时按两仓 AGENTS 核共同计划、写入范围和专用 Linux 环境，使用隔离回环。用户另准 1339–1345 使用 Ubuntu-22.04 WSL 专项，两个构建线程，可与 Windows 任务并行。/home/visus/.cache/auto-ros2-1344 登记为合入即删的临时缓存。

## 5. 详细设计

下表依次对应 T-01 至 T-04。各阶段的产物必须进入下一阶段的真实消费者。业务代码不填数字种类、字段索引或 ABI。禁止按样例特判、静默降级至旧入口及将默认数据冒充成功。

| 责任 | 路径及实现约束 |
|---|---|
| 布局准入 | 扩展 `auto_ros2/schema.py`、`auto_ros2/endpoints.py` 和 `src/frame.rs`，建立角色、分段、表示和 owner 对照 |
| 持有与释放 | 在 `src/native.rs` 与 `provider/runtime.rs` 实现外层值持有、子范围校验、显式保留和重借，覆盖六种角色 |
| 转移与竞争 | 接通最终缓冲写入、转移与共享预算。核 `src/session.rs` 的 `Output::send/forward` 与服务及动作交接 |
| 低复制回归 | 在 `tests/installed.py` 和拟新增 `tests/typed_payload.py` 对照生成工程与旧 `auto_lab`，复用 `tools/measure-installed` 的计量口径 |

合入时更新 Design 57 §2/§10 和专项路线 B6 的实交边界，绑定提交与未测项。保留官方示例、业务和发行的独立验收。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | docs/specs/ros2-sdk/runtime-and-task-semantics.md | 单帧适配扩展至生成记录各分段的外层持有、转移与归还 | 大载荷兼容和生命周期证据 | AC-01、AC-02、AC-03 |
| SD-02 | modify | docs/specs/ros2-sdk/ace-tooling-and-packaging.md | 新增生成工程与旧安装的低复制验证路径和计量边界 | 大载荷兼容和生命周期证据 | AC-04 |

## 6. 测试设计

以下均未执行。T-01 在 SDK 新增 `tools/check-payload-ownership`，提供 `python3 tools/check-payload-ownership --case V-01` 至 `V-04` 与无筛选全组。T-02 至 T-04 各补对应案例。先冻结样本、校验值、截止、资源限制、对端命令与独立域。各例用实际构建或安装入口，校验所有子项，空选择、超时及被测进程非预期退出均判失败。

| 用例 | 输入和对照 | 必须观察到的结果 |
|---|---|---|
| V-01 | Image、PointCloud2、声明 65,535/65,536 项的有界数值序列，同声明短帧与长帧。插入错长度、非法步长、错字段范围 | 按声明稳定选择 List 或视图。非法布局、能力缺失和超预算分别诊断，无隐式展开或部分投递 |
| V-02 | 嵌套 Topic、服务请求与响应、动作 Goal/Feedback/Result 携带视图。等待跨挂起后重新借读，释放外层后试旧视图，再读已独立保留的 owner | 原生对端按行、列和字节核对。旧借用拒绝，合法 owner 可重借，取消、迟到和释放顺序变化均只销毁一次 |
| V-03 | 提交前错型、移交后传输失败、写已移交对象、保留禁用、强制回退、持有撞关闭、并发占满 64 MiB 或 256 帧 | 预检失败可纠正，移交后消费，旧写 −32，仅借用失败 −95，未完关闭 −16 可重试。帧与暂存同账无重复结算 |
| V-04 | 64 KiB、1 MiB、4 MiB 带填充 Image 和大端点云，保留、强制复制、再 clone 与显式编码对照 | 双端核所有字节、同一缓冲证据和释放。SDK 深复制次数分别 0、1、2，显式编码与普通路径可区分，分列次数、字节、分配、驻留及延迟 |

按 SDK README 准备旧版对照，定向入口 `python3 tools/check-installed --case data-a2r`。新应用使用 `colcon --log-base "$A/log" build --paths "$A/app" --build-base "$A/build" --install-base "$A/install"`，加载安装前缀后分别 `ros2 run "$PKG" "${APP}_av"` 和 `ros2 run "$PKG" "${APP}_a2r"`。A 指登记范围内的独立案例目录。原生对端在独立进程，记录值、事件顺序、错误发生阶段、发送计数、资源峰值和最终余额。安装环境核依赖与源码隔离，不能只看父进程退出码。

work 跑定向反例和受影响完整组，review 核证据并独立复验关键反例，merge 在冻结提交核受影响并集。仅改 SDK 使用 SDK 入口。若涉及 ACE 通用缺口，先交无 ROS 的最小反例给对应 owner，确认独立修复范围后按触面选择 `cargo t auto-bindgen ace-foreign-contract ace-abi`、`cargo t ace-source ace-host ace-runtime ace-av ace-a2x ace-rust-lowering` 中的完整职责组与实际消费者。Windows 排除 Linux/WSL。批量 `cargo t all` 按到期规则另核。记录准备、发现、执行、清理和总耗时、列出/运行/排除数、首次失败及重放。

## 7. 验收标准

- AC-01（work）布局准入须满足 V-01。按声明稳定选择 List 或视图。非法布局、能力缺失和超预算分别诊断，无隐式展开或部分投递。
- AC-02（work）持有与释放须满足 V-02。原生对端按行、列和字节核对。旧借用拒绝，合法 owner 可重借，取消、迟到和释放顺序变化均只销毁一次。
- AC-03（work）转移与竞争须满足 V-03。预检失败可纠正，移交后消费，旧写 −32，仅借用失败 −95，未完关闭 −16 可重试。帧与暂存同账无重复结算。
- AC-04（work）低复制回归须满足 V-04。双端核所有字节、同一缓冲证据和释放。SDK 深复制次数分别 0、1、2，显式编码与普通路径可区分，分列次数、字节、分配、驻留及延迟。
- AC-05（review）独立追踪实际输入至最终消费者，复查 AC-01 至 AC-04 与所有 SD。确认反例能识别错误实现，未执行项、绕行、告警、格式及遗留风险均有结论。
- AC-06（merge）同源合入、规范落点、验证摘要与下游交接一致，登记路径、缓存和临时树全部对账。

## 8. 执行步骤

采用桌面实施树 `C:/Users/zhaop/.codex/worktrees/lang-1344/auto-lang` 与同组 `auto-ros2`，分支 `codex/plan-1344-dev`，每仓一棵树，禁止链接。材料、外部消费者、临时安装和外置缓存登记在 `D:/autostack/plan-artifacts/plan-1344/`。有任务跟踪器时按下列 ID 登记依赖和结果。

- [ ] T-01（work，依赖 PLAN-1343 正式交付及实施指令）核 §4 身份并建立 `tools/check-payload-ownership`。扩展 `auto_ros2/schema.py`、`auto_ros2/endpoints.py` 和 `src/frame.rs`，建立角色、分段、表示和 owner 对照，按 §5 执行 V-01，记录 AC-01 的可重放证据。
- [ ] T-02（work，依赖 T-01）在 `src/native.rs` 与 `provider/runtime.rs` 实现外层值持有、子范围校验、显式保留和重借，覆盖六种角色，按 §5 执行 V-02，记录 AC-02 的可重放证据。
- [ ] T-03（work，依赖 T-02）接通最终缓冲写入、转移与共享预算，按 §5 执行 V-03，记录 AC-03 的可重放证据。
- [ ] T-04（work，依赖 T-03）在 `tests/installed.py` 和拟新增 `tests/typed_payload.py` 对照生成工程与旧 `auto_lab`，复用 `tools/measure-installed` 的计量口径，按 §5 执行 V-04，记录 AC-04 的可重放证据。
- [ ] T-05（review，依赖 T-04 和冻结提交）独立核对 AC-05，按提交和 revision 留结论，具名遗漏记入 `docs/plans/KNOWN-DEBT-AND-RISKS.md`。
- [ ] T-06（merge，依赖 T-05 通过及合入授权）核 AC-06，沉淀 §5 增量和 §9 摘要，逐仓 guard clean 后清理树与分支，核材料全路径并归档。

## 9. 复审记录

2026-12-13 · stage: work · r1 · 依序交付授权。前置 PLAN-1343 已审合入，SDK 基线 f9a34b67e7df8f096ced48a65179048efcbe657b。开始 T-01。

2026-12-13 · stage: new · PLAN-1344 · revision: 1 · outcome: pass（建档）· next: work（待 PLAN-1343 正式交付及实施指令）。尚无实现、运行或独立复审结果。

## 10. 待澄清事项

SDK owner 在 T-01 为各角色标明原生持有或转换成本，若不能满足读写与释放合同，生成时按字段拒绝并保留必需验收缺口。未观测的 DDS 成本不能归零。
