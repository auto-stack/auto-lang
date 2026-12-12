---
plan_id: PLAN-1340
status: archived
feature_name: ROS2 类型化 Topic 与字符串双向传递
author: [Codex]
created_at: 2026-12-13
updated_at: 2026-12-13
plan_revision: 1
supersedes_spec_components: [docs/specs/ros2-sdk/runtime-and-task-semantics.md, docs/specs/ros2-sdk/ace-tooling-and-packaging.md]
new_spec_components: []
touched_goals: []
affects: [ros2-sdk]
current_step: 6
total_steps: 6
depends_on: [PLAN-1339]
---

# [PLAN-1340] ROS2 类型化 Topic 与字符串双向传递

## 0. 变更摘要

2026-12-13 r1，用户按 Design 57 子设计要求建计划。已获顺序交付授权，已归档，6/6。前置 PLAN-1339，交付给 PLAN-1341。本计划负责生成的发布、订阅和字符串取值。

## 1. 目标

用仅声明 std_msgs/msg/String 的工程，打通普通 Auto 发布、订阅和首个完整的异步取值路径。复用同一机制处理现有标量与文本组成的小型消息。

## 2. 架构方案

生成的角色类型和操作 → 受检写入权或完成端口 → `Session` 及有界队列 → 原生对端。读取成功构造 Auto 值后释放临时对象，独立字符串可继续使用。

沿用 16 个节点、每节点各 256 个端点与句柄、64 个并发等待。引入每会话共享 64 MiB 驻留账，后续集合、请求和帧同账。保留可靠性、持久性及 keep-last 1..256，错型在触发发布前拒绝。

## 3. 技术栈

Ubuntu 22.04 x86_64 glibc、Humble、rmw_fastrtps_cpp、ros-env 0.3.0、rclrs 0.8.0、ament/colcon。普通 Auto 源经 ACE 调度器与 AV、新 A2R 实际运行，共用受检 provider。SDK 代码和 ROS 依赖归 `auto-ros2`，语言仓维护协调计划与规范。

## 4. 需求分析与背景调查

依据[总览](../../specs/overview.md)、[已交 SDK](../../specs/ros2-sdk/project.md)、[Design 57](../../design/57-auto-ros2-sdk.md)及[端点设计](../../design/ros2/typed-endpoint-bindings.md) §2–§5，对应[专项路线 §2](../../design/strategy/ros2-sdk-delivery-roadmap.md#2-阶段与正式计划) B2。设计语义基线为 `auto-lang@2a6016177e` 的子设计 §2–8。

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
| SD-01 | modify | docs/specs/ros2-sdk/runtime-and-task-semantics.md | 同步工程规范中的支持范围，固定 Topic 增加生成的标量与字符串操作、端口清理和共享驻留限制 | 同源 String 双向与会话清理 | AC-01、AC-02、AC-03、AC-04 |

## 6. 测试设计

以下为原定检查，实跑见 §9。T-01 在 SDK 新增 `tools/check-typed-topics`，提供 `python3 tools/check-typed-topics --case V-01` 至 `V-04` 与无筛选全组。T-02 至 T-04 各补对应案例。先冻结样本、校验值、截止、资源限制、对端命令与独立域。各例用实际构建或安装入口，校验所有子项，空选择、超时及被测进程非预期退出均判失败。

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

- [x] T-01（work，依赖 PLAN-1339 正式交付及实施指令）核 §4 身份并建立 `tools/check-typed-topics`。用 `tools/host/src/main.rs` 双端与 `crates/auto-bindgen/src/rust_import.rs`、`crates/abi/src/rust_provider.rs` 核受检字符串、宽标量及完成端口，按 §5 执行 V-01，记录 AC-01 的可重放证据。
- [x] T-02（work，依赖 T-01）扩展 `auto_ros2/endpoints.py` 生成名义发布与订阅类型、消息构造与同步写入，按 §5 执行 V-02，记录 AC-02 的可重放证据。
- [x] T-03（work，依赖 T-02）接通 `Session::subscribe` 与等待、取值、清理，按 §5 执行 V-03，记录 AC-03 的可重放证据。
- [x] T-04（work，依赖 T-03）在 `provider/runtime.rs` 与拟新增 `tests/typed_topics.py` 检查关闭、迟到和资源回收，按 §5 执行 V-04，记录 AC-04 的可重放证据。
- [x] T-05（review，依赖 T-04 和冻结提交）独立核对 AC-05，按提交和 revision 留结论，具名遗漏记入 `docs/plans/KNOWN-DEBT-AND-RISKS.md`。
- [x] T-06（merge，依赖 T-05 通过及合入授权）核 AC-06，沉淀 §5 增量和 §9 摘要，逐仓 guard clean 后清理树与分支，核材料全路径并归档。

## 9. 复审记录

2026-12-13 · stage: merge · cleaned。归档 3343498a0e。逐项核查工作树、安装、探针、负控、日志与缓存输出，仅用登记的两个根。双仓 wt-guard clean 后移除两树和已合分支、空组。核无活动持有后移除本计划 WSL 缓存 36605 文件 8669423456 B，链接 10 个按链接本身处理。D 盘 scope 21 文件 539451643 B，guard clean 后整目录删除。无保留项。登记表已刷新。Git 移除语言树时末级空目录被占用，确认登记已解除、guard clean 且目录空，待占用释放后以非递归方式删除。窗口 3f9a9926f3 至 3343498a0e 新增归档含 1010、1260–1330 整十及 1340，Windows 批量待 1336 T-04，不推进覆盖点。

2026-12-13 · stage: merge · landed，T-06 [✅ 已完成]。SDK 84ca3fb、语言 6767f70a26 ff-only。语言相对终审仅承接同期文档，range-diff 与 patch-id 相等，运行与工程规范 blob db823c35、3ac8302c，与受审文件无差。复用冻结组和独立重放。1340 触发同批窗口，3f9a9926f3 后与 1010 等到期交付合并至 1336 T-04，Windows cargo t all 待执行，未推进覆盖点。[报告](../../reports/plan-1340.md)。

2026-12-13 · stage: review · review_scope: final · r1 · outcome: pass。独立 reviewer review1340 核 1339、2a6016177e 设计、语言 b449b70067 与 SDK 84ca3fb，AC-01..05、SD-01 通过，重放 4/4，3.988s。[正式复审](../../reviews/plan-1340.md)。下一步合入及清理。

2026-12-13 · stage: work · outcome: pass · r1 T-04/AC-04，待独立终审。语言 7530eb19735ee0b86f222df84d2aa7a1fb08d5e3 → b449b70067358cfbd1220b72aaa1adaff589a634（仅规范），SDK e864f56743c4fc6ad8bf0e82ca9724d2bcb36d34 → 84ca3fbf1bcfd8a916a85e78ae3adc894e4bd9d2。冻结宿主 SHA256 696ec903e1733656f073ad58480900ad8d38e137d86b366a521be6fa342c54ae，String 工程 88ce032f03f317e79095aac9004d8dae39c855b7f15d074a5c47dd0e39c366a6。SDK README 命令和 §6 同源。以逐文件核 SHA 的 $A/check 为预制检查包，$A=/home/visus/.cache/auto-ros2-1340。测试输入未变，Linux dev 2 线程，回环 89/90，无 Windows 用例混计。

| 冻结检查 | 预备 s | 执行数、发现 s、各项含清理 s、整命令 s |
|---|---|---|
| python3 tools/check-typed-topics | text colcon 155.008，prepare-topic-ports 1.419，错型 2.079，Foreign 3.964 | 4/4，.159420，.490087 / 1.417209 / 1.895612 / .270201，墙 4.388。含真实端口 qos 和 lifetime 各 1 项 .44/.16 |
| python3 tools/check-project-bindings | 单发布 76.628，双角色复用 text | 4/4，.001587，.490223/.875398/6.715415/2.719460，墙 11.128，单项均合规。整组超过 10s 后原样重放 4/4，.001458，.341225/.576333/5.321343/2.611975，墙 9.099 |
| ros2 run auto_minimal scalars_av / scalars_a2r | mixed colcon 67.748 | 显式 2/2，墙 .778/.466，SetParametersResult 布尔与中文、u64 最大、16 位有符号 -1，进程内回环 |
| v1 prepare-ports、check-installed --case lifecycle-av | provider 19.055，app 11.629，ports 1.956 | check-ports 1/1 .10 墙 .248，lifecycle-av 1/1，发现 .012477，1.7245 墙 1.787，host_large=0 host_bytes=0 |

全部 exit 0，各选集条件排除 0。旧安装对照定向执行，其余未计。未改语言通用实现，无 Windows cargo t 职责组。SDK 新源码 rustfmt/差异检查通过。上游 ACE 宿主与生成运行时代码原有告警按来源区分，未修改自动生成物。持有中关闭 -16，重试 0，记录和字节归零。仅标量与文本，复合字段交 1341，官方示例独立验收。

2026-12-13 · T-04 过程证据。测试端首次用一次 wait_events 当作完整截止，被其他端口唤醒后报 TimedOut（lifetime exit 101）。改在相同 2s 单调截止内检查指定端口是否 Published，未放宽预算。重备 1.718s，V-04 1/1，发现 1.651629、含清理 .372446、墙 3.519s。已取消、已发布未取、持有与关闭竞争共 4 个 owner 各还一次。满 64 MiB 与 254+2 个句柄拒绝后释放，重建后旧句柄拒绝，原文本可发送。跨盘全组首跑 V-02 结果正确但含清理 10.578331s 超预算，整次失败。工作树将检查脚本、夹具和合同输入按 SHA-256 逐项核对后暂存本计划 WSL 缓存，使用同一入口，4/4 重放墙 4.214s。

同步前 SDK 8420d8a、语言 bfca6b4315。String、单发布、混合工程 dev 预构建 82.704 / 88.606 / 51.496s，端口与错型预备 1.475 / 4.158s，旧版 lab、provider、app、ports 21.527 / 47.682 / 7.106 / 2.006s。工程组 4/4 墙 8.406s，Topic 4/4 墙 3.135s，混合标量 AV/A2R .509/.398s，旧版端口与 lifecycle-av 各 1/1 墙 .173/.975s。检查纯发布构建提示 Record 未实例化，在该枚举分支注明角色条件。主线同时合入 1336 ACE 宿主改动，先同步语言基线至 7530eb1973，range-diff 与 patch-id 核规范补丁等价，再按实际依赖复验。

2026-12-13 · T-03 AC-03 通过。SDK c5a6956，首次 colcon 161.654s 因消费示例 while 下 source.unsupported 拒绝 !=，同宿主最小对照确认使用 ACE 支持的 for 0..6，保留 6 次逐项判断。重建 118.634s，bash tools/prepare-topic-ports 1.813s。V-03 1/1，发现 2.028679、含清理 3.497175、墙 7.493s，内部 qos 1/1 0.47s。双端各收发 6 条含空、1–3、中文与 65536 字节，双 remap 互不串用，错误名 0 匹配，超时 -110，可靠与尽力不兼容、匹配 1、深度 1 溢出拒新 1、256 和非法深度、transient-local 晚加入与 volatile 对照。原生字节校验器注入内嵌零和非法 UTF-8，原生在途超界 65537 返回 -34，余额零。

2026-12-13 · T-02 AC-02 通过。SDK 5db5886，v2 组合使用 provider/typed.rs 和公共 common.rs，旧 runtime.rs 不承载新工程。colcon auto_minimal（仅 String 两角色）dev 358.488s，python3 tools/prepare-topic-errors 3.677s，两个错型均 source.type-mismatch，span 分别落在订阅端与另一包的 String，收紧检查器要求该码。V-02 搬迁后 ros2 run 双端 + rclpy 对端 1/1 无排除，含清理 3.367198、总 4.778595、墙 5.974s。两端各 4 条 [0,9,65536,4] 逐字节匹配，伪造 -12、NUL -74、超界 -34 均未发送，随后合法消息正常，暂存清零。

2026-12-13 · T-01 AC-01 通过。复核 1339 归档与独立复审，SDK e864f56、ros2-humble.v2。基线 colcon auto_minimal Debug 140.440s，check-project-bindings --case V-03 1/1 搬迁前后通过，发现 .017546、含清理 6.636524、墙 8.517s。SDK b8d06b5 无 ROS 对照，dev host 429.511s、bash tools/prepare-foreign-values "$A/probe" 24.750s，FOREIGN_PROBE=$A/probe python3 tools/check-typed-topics --case V-01 1/1 无排除，发现 .019644、含清理 .869430、墙 1.133s。经 rust_import / rust_provider 的 F0 complete_event，普通 .at 在 AV 与 A2R 运行，Str 记录跨函数、9 字节、空串、全宽极值与 view=42 一致，两端均在真端口取消后放行回调，各释放一次。上游 ACE 生成物命名、静态可变引用及未消费 helper 告警单列，未改通用 ABI。

2026-12-13 · T-01 样本冻结。Ubuntu-22.04 Humble localhost、rmw_fastrtps_cpp、ROS_DOMAIN_ID=89（旧版 90），dev 离线预构建，2 线程。无 ROS 对照为「新消息」与空串、i64::MIN/u64::MAX、异步 view 字节 42，取消在放行回调前，释放次数恰一。Topic 使用仅 std_msgs/msg/String 的 auto_minimal 派生工程，ros2 run 与独立 rclpy 对端逐字节核空、中文、65,536 个 ASCII x，负例 65,537、内嵌 NUL、非法 UTF-8，递增序列验证深度和重映射。错型编译单独准备。另在真实 shim 上核伪造、关闭和限额。各测试含子进程与清理 ≤10s。

2026-12-13 · stage: work · r1 · 依序交付授权。前置 PLAN-1339 已审合入，SDK 基线 e864f56743c4fc6ad8bf0e82ca9724d2bcb36d34。开始 T-01。

2026-12-13 · stage: new · PLAN-1340 · revision: 1 · outcome: pass（建档）· next: work（待 PLAN-1339 正式交付及实施指令）。尚无实现、运行或独立复审结果。

## 10. 待澄清事项

已按 §9 实证关闭。建档时约定如下。

ACE owner 用 T-01 区分导入器描述与 Linux 调度器实际支持。若借用文本、拥有的 Str、全宽标量或清理路径缺失，先交可独立复现的通用修复并在原例重放，未闭合不得发布该形态。
