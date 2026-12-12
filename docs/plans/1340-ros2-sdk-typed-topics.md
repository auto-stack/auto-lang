---
plan_id: PLAN-1340
status: executing
feature_name: ROS2 类型化 Topic 与字符串双向传递
author: [Codex]
created_at: 2026-12-13
updated_at: 2026-12-13
plan_revision: 1
supersedes_spec_components: [docs/specs/ros2-sdk/runtime-and-task-semantics.md]
new_spec_components: []
touched_goals: []
affects: [ros2-sdk]
current_step: 0
total_steps: 6
depends_on: [PLAN-1339]
---

# [PLAN-1340] ROS2 类型化 Topic 与字符串双向传递

## 0. 变更摘要

2026-12-13 r1，用户按 Design 57 子设计要求建计划。已获顺序交付授权，执行中 0/6。前置 PLAN-1339，交付给 PLAN-1341。本计划负责生成的发布、订阅和字符串取值。

## 1. 目标

用仅声明 std_msgs/msg/String 的工程，打通普通 Auto 发布、订阅和首个完整的异步取值路径。复用同一机制处理现有标量与文本组成的小型消息。

## 2. 架构方案

生成的角色类型和操作 → 受检写入权或完成端口 → `Session` 及有界队列 → 原生对端。读取成功构造 Auto 值后释放临时对象，独立字符串可继续使用。

沿用 16 个节点、每节点各 256 个端点与句柄、64 个并发等待。引入每会话共享 64 MiB 驻留账，后续集合、请求和帧同账。保留可靠性、持久性及 keep-last 1..256，错型在触发发布前拒绝。

## 3. 技术栈

Ubuntu 22.04 x86_64 glibc、Humble、rmw_fastrtps_cpp、ros-env 0.3.0、rclrs 0.8.0、ament/colcon。普通 Auto 源经 ACE 调度器与 AV、新 A2R 实际运行，共用受检 provider。SDK 代码和 ROS 依赖归 `auto-ros2`，语言仓维护协调计划与规范。

## 4. 需求分析与背景调查

依据[总览](../specs/overview.md)、[已交 SDK](../specs/ros2-sdk/project.md)、[Design 57](../design/57-auto-ros2-sdk.md)及[端点设计](../design/ros2/typed-endpoint-bindings.md) §2–§5，对应[专项路线 §2](../design/strategy/ros2-sdk-delivery-roadmap.md#2-阶段与正式计划) B2。设计语义基线为 `auto-lang@2a6016177e` 的子设计 §2–8。

核查 `auto-ros2@742ac11`。`provider/runtime.rs` 的 `ros_publisher/ros_subscribe` 按整数选 Image、PointCloud2 或 Sample。`src/session.rs` 有 `publisher<T>/subscribe<T>`。`tests/interop.py` 的显式适配不能证明生成 String 操作可用。

PLAN-1339 已审交付归档。执行前核其独立复审、落主提交、SDK 与 ABI 版本，并在 PLAN-1339 实际产物上复现正控。本组新增路径在对应计划交付前均为拟议，已有路径相对 SDK 根，`crates/` 相对语言仓。执行时按两仓 AGENTS 核共同计划、写入范围和专用 Linux 环境，使用隔离回环。用户另准 1339–1345 使用 Ubuntu-22.04 WSL 专项，两个构建线程，可与 Windows 任务并行。/home/visus/.cache/auto-ros2-1340 登记为合入即删的临时缓存。

## 5. 详细设计

下表依次对应 T-01 至 T-04。各阶段的产物必须进入下一阶段的真实消费者。业务代码不填数字种类、字段索引或 ABI。禁止按样例特判、静默降级至旧入口及将默认数据冒充成功。

| 责任 | 路径及实现约束 |
|---|---|
| Foreign 实证 | 用 `tools/host/src/main.rs` 双端与 `crates/auto-bindgen/src/rust_import.rs`、`crates/abi/src/rust_provider.rs` 核受检字符串、宽标量及完成端口。建立无 ROS 的最小对照 |
| 发布 | 扩展 `auto_ros2/endpoints.py` 生成名义发布与订阅类型、消息构造与同步写入。`provider/runtime.rs` 校验会话、代次、方向和表项后提交 |
| 订阅 | 接通 `Session::subscribe` 与等待、取值、清理。维护队列及总驻留，区分错误状态与有效值 |
| 生命周期 | 在 `provider/runtime.rs` 与拟新增 `tests/typed_topics.py` 检查关闭、迟到和资源回收。搬迁后从 `ros2 run` 两方向复验 |

合入时更新 Design 57 §2/§10 和专项路线 B2 的实交边界，绑定提交与未测项。保留官方示例、业务和发行的独立验收。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | docs/specs/ros2-sdk/runtime-and-task-semantics.md | 固定 Topic 增加生成的标量与字符串操作、端口清理和共享驻留限制 | 同源 String 双向与会话清理 | AC-01、AC-02、AC-03、AC-04 |

## 6. 测试设计

以下均未执行。T-01 在 SDK 新增 `tools/check-typed-topics`，提供 `python3 tools/check-typed-topics --case V-01` 至 `V-04` 与无筛选全组。T-02 至 T-04 各补对应案例。先冻结样本、校验值、截止、资源限制、对端命令与独立域。各例用实际构建或安装入口，校验所有子项，空选择、超时及被测进程非预期退出均判失败。

| 用例 | 输入和对照 | 必须观察到的结果 |
|---|---|---|
| V-01 | 借用 UTF-8 发送、拥有的 Str 返回，i64/u64 边值、空串，等待中取消后迟到 | 两端实际运行值一致且无截断，端口归还一次。仅 manifest 可解析不计通过 |
| V-02 | 原生订阅 Auto 发出的空串、中文、65,536 字节文本。另测多一字节、内嵌 NUL、同字段异包、拿订阅端发布 | 合法字节逐项相等，错型源码被拒，超界及伪造凭据无发送、无泄漏，后续合法消息仍可发 |
| V-03 | 原生发送空串、递增序列、中文与 65,536 字节文本，边界注入非法 UTF-8、多一字节和内嵌 NUL。两个实例配不同 remap，切换可靠/尽力、持久性、深度和晚加入窗口 | 双端文本保真。错 remap 或不匹配无误投，匹配计数、超时、队列溢出分列，非法文本无部分值 |
| V-04 | 等待后取消与并发 close、错节点、重建后旧句柄、资源满再释放。成功后复用已取得的独立文本 | 无重入，拒绝新准入，持有时关闭未完可重试，迟到只释放一次，驻留清零，新节点收发独立 |

按 SDK README 准备旧版对照，定向入口 `python3 tools/check-installed --case lifecycle-av`。新应用使用 `colcon --log-base "$A/log" build --paths "$A/app" --build-base "$A/build" --install-base "$A/install"`，加载安装前缀后分别 `ros2 run "$PKG" "${APP}_av"` 和 `ros2 run "$PKG" "${APP}_a2r"`。A 指登记范围内的独立案例目录。原生对端在独立进程，记录值、事件顺序、错误发生阶段、发送计数、资源峰值和最终余额。安装环境核依赖与源码隔离，不能只看父进程退出码。

work 跑定向反例和受影响完整组，review 核证据并独立复验关键反例，merge 在冻结提交核受影响并集。仅改 SDK 使用 SDK 入口。若涉及 ACE 通用缺口，先交无 ROS 的最小反例给对应 owner，确认独立修复范围后按触面选择 `cargo t auto-bindgen ace-foreign-contract ace-abi`、`cargo t ace-source ace-host ace-runtime ace-av ace-a2x ace-rust-lowering` 中的完整职责组与实际消费者。Windows 排除 Linux/WSL。批量 `cargo t all` 按到期规则另核。记录准备、发现、执行、清理和总耗时、列出/运行/排除数、首次失败及重放。

## 7. 验收标准

- AC-01（work）Foreign 实证须满足 V-01。两端实际运行值一致且无截断，端口归还一次。仅 manifest 可解析不计通过。
- AC-02（work）发布须满足 V-02。合法字节逐项相等，错型源码被拒，超界及伪造凭据无发送、无泄漏，后续合法消息仍可发。
- AC-03（work）订阅须满足 V-03。双端文本保真。错 remap 或不匹配无误投，匹配计数、超时、队列溢出分列，非法文本无部分值。
- AC-04（work）生命周期须满足 V-04。无重入，拒绝新准入，持有时关闭未完可重试，迟到只释放一次，驻留清零，新节点收发独立。
- AC-05（review）独立追踪实际输入至最终消费者，复查 AC-01 至 AC-04 与所有 SD。确认反例能识别错误实现，未执行项、绕行、告警、格式及遗留风险均有结论。
- AC-06（merge）同源合入、规范落点、验证摘要与下游交接一致，登记路径、缓存和临时树全部对账。

## 8. 执行步骤

采用桌面实施树 `C:/Users/zhaop/.codex/worktrees/lang-1340/auto-lang` 与同组 `auto-ros2`，分支 `codex/plan-1340-dev`，每仓一棵树，禁止链接。材料、外部消费者、临时安装和外置缓存登记在 `D:/autostack/plan-artifacts/plan-1340/`。有任务跟踪器时按下列 ID 登记依赖和结果。

- [ ] T-01（work，依赖 PLAN-1339 正式交付及实施指令）核 §4 身份并建立 `tools/check-typed-topics`。用 `tools/host/src/main.rs` 双端与 `crates/auto-bindgen/src/rust_import.rs`、`crates/abi/src/rust_provider.rs` 核受检字符串、宽标量及完成端口，按 §5 执行 V-01，记录 AC-01 的可重放证据。
- [ ] T-02（work，依赖 T-01）扩展 `auto_ros2/endpoints.py` 生成名义发布与订阅类型、消息构造与同步写入，按 §5 执行 V-02，记录 AC-02 的可重放证据。
- [ ] T-03（work，依赖 T-02）接通 `Session::subscribe` 与等待、取值、清理，按 §5 执行 V-03，记录 AC-03 的可重放证据。
- [ ] T-04（work，依赖 T-03）在 `provider/runtime.rs` 与拟新增 `tests/typed_topics.py` 检查关闭、迟到和资源回收，按 §5 执行 V-04，记录 AC-04 的可重放证据。
- [ ] T-05（review，依赖 T-04 和冻结提交）独立核对 AC-05，按提交和 revision 留结论，具名遗漏记入 `docs/plans/KNOWN-DEBT-AND-RISKS.md`。
- [ ] T-06（merge，依赖 T-05 通过及合入授权）核 AC-06，沉淀 §5 增量和 §9 摘要，逐仓 guard clean 后清理树与分支，核材料全路径并归档。

## 9. 复审记录

2026-12-13 · stage: work · r1 · 依序交付授权。前置 PLAN-1339 已审合入，SDK 基线 e864f56743c4fc6ad8bf0e82ca9724d2bcb36d34。开始 T-01。

2026-12-13 · stage: new · PLAN-1340 · revision: 1 · outcome: pass（建档）· next: work（待 PLAN-1339 正式交付及实施指令）。尚无实现、运行或独立复审结果。

## 10. 待澄清事项

ACE owner 用 T-01 区分导入器描述与 Linux 调度器实际支持。若借用文本、拥有的 Str、全宽标量或清理路径缺失，先交可独立复现的通用修复并在原例重放，未闭合不得发布该形态。
