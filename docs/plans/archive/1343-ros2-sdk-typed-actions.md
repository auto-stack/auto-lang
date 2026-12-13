---
plan_id: PLAN-1343
status: archived
feature_name: ROS2 类型化 Action 与取消终态
author: [Codex]
created_at: 2026-12-13
updated_at: 2026-12-13
plan_revision: 1
supersedes_spec_components: [docs/specs/ros2-sdk/runtime-and-task-semantics.md]
new_spec_components: []
touched_goals: []
affects: [ros2-sdk]
current_step: 6
total_steps: 6
depends_on: [PLAN-1342]
---

# [PLAN-1343] ROS2 类型化 Action 与取消终态

## 0. 变更摘要

2026-12-13 r1，用户按 Design 57 子设计要求建计划。已获顺序交付授权，已归档，6/6。前置 PLAN-1342，交付给 PLAN-1344。本计划负责目标、序列反馈、取消与唯一终态。

## 1. 目标

用同一生成器提供目标发起、受理或拒绝、反馈、取消和带结果的终态，独立支持两个同名 Fibonacci。

## 2. 架构方案

Goal → UUID 和待决权 → 受理后的目标对象 → 有界反馈、独立取消回执及唯一终态。客户端与服务端按同一分段身份验证数据。

保持原生拒绝、成功、中止、已取消的区别。本地超时或断线只报告未知。服务端策略必须与可观测的原生能力一致。取消拒绝可由具名独立原生策略提供，不能据此宣称生成服务端支持任意取消策略。

## 3. 技术栈

Ubuntu 22.04 x86_64 glibc、Humble、rmw_fastrtps_cpp、ros-env 0.3.0、rclrs 0.8.0、ament/colcon。普通 Auto 源经 ACE 调度器与 AV、新 A2R 实际运行，共用受检 provider。SDK 代码和 ROS 依赖归 `auto-ros2`，语言仓维护协调计划与规范。

## 4. 需求分析与背景调查

依据[总览](../../specs/overview.md)、[已交 SDK](../../specs/ros2-sdk/project.md)、[Design 57](../../design/57-auto-ros2-sdk.md)及[端点设计](../../design/ros2/typed-endpoint-bindings.md) §2–§5、§7，对应[专项路线 §2](../../design/strategy/ros2-sdk-delivery-roadmap.md#2-阶段与正式计划) B5。设计语义基线为 `auto-lang@2a6016177e` 的子设计 §2–8。

核查 `auto-ros2@742ac11`。`src/session.rs` 的 `Actions::start` 和 `Goal::feedback/cancel/result` 保留 UUID 与原生终态。`provider/server.rs` 的 `handle_goal` 使用 Measure，`provider/runtime.rs` 的 `ros_goal_event` 用 op 选择操作。`tests/interop.py` 的既有动作不能验证两种 Fibonacci。

PLAN-1342 已审交付归档。执行前核其独立复审、落主提交、SDK 与 ABI 版本，并在 PLAN-1342 实际产物上复现正控。本组新增路径在对应计划交付前均为拟议，已有路径相对 SDK 根，`crates/` 相对语言仓。执行时按两仓 AGENTS 核共同计划、写入范围和专用 Linux 环境，使用隔离回环。用户另准 1339–1345 使用 Ubuntu-22.04 WSL 专项，两个构建线程，可与 Windows 任务并行。/home/visus/.cache/auto-ros2-1343 登记为合入即删的临时缓存。

## 5. 详细设计

下表依次对应 T-01 至 T-04。各阶段的产物必须进入下一阶段的真实消费者。业务代码不填数字种类、字段索引或 ABI。禁止按样例特判、静默降级至旧入口及将默认数据冒充成功。

| 责任 | 路径及实现约束 |
|---|---|
| 身份与策略 | 依据 `auto_ros2/schema.py` 的 Goal/Feedback/Result 生成双包角色和受理权，冻结独立测试对端的时序与策略 |
| 客户端 | 扩展 `provider/runtime.rs`、`Actions::start` 适配，按 UUID 分派等待和反馈，分开取消确认与终态 |
| 服务端 | 在 `provider/server.rs` 生成类型化待决权和受理后的操作，保持状态转移原子性 |
| 竞争与回收 | 拟新增 `tests/typed_actions.py` 以可控同步点复现取消和成功竞争，压力下单独保留终态 |

合入时更新 Design 57 §2/§10 和专项路线 B5 的实交边界，绑定提交与未测项。保留官方示例、业务和发行的独立验收。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | docs/specs/ros2-sdk/runtime-and-task-semantics.md | 固定 Measure 扩展为分段动作、UUID 关联、反馈与取消终态合同 | 两种 Fibonacci 双向及差异验证 | AC-01、AC-02、AC-03、AC-04 |

## 6. 测试设计

以下为原定检查，实跑见 §9。T-01 在 SDK 新增 `tools/check-typed-actions`，提供 `python3 tools/check-typed-actions --case V-01` 至 `V-04` 与无筛选全组。T-02 至 T-04 各补对应案例。先冻结样本、校验值、截止、资源限制、对端命令与独立域。各例用实际构建或安装入口，校验所有子项，空选择、超时及被测进程非预期退出均判失败。

| 用例 | 输入和对照 | 必须观察到的结果 |
|---|---|---|
| V-01 | 同时选择 example_interfaces 和 action_tutorials_interfaces 的 Fibonacci，交换同名 Goal、Feedback 与 Result，重用别名 | example_interfaces 的反馈为 sequence，action_tutorials_interfaces 的反馈为 partial_sequence，交叉传递及冲突别名在接触 ROS 前拒绝，合法双实例可启动 |
| V-02 | 原生对端交错处理两个目标，order 4 从 [0,1] 每步追加一项至 [0,1,1,2,3]。另设拒绝、取消被拒、取消成功及延迟 | 按 UUID 核每项反馈、最终序列和状态。拒绝无可用目标，取消被拒可继续等结果，迟到不唤醒新请求 |
| V-03 | 原生客户端发起、并发再发、执行中取消，另测业务拒绝、成功、abort、重复结束及结束后发反馈 | 逐项核接受策略、取消确认、已取消终态及有效结果，真实终态恰好一次，重复终止无发送 |
| V-04 | 反馈满、反馈等待中取消、成功先于取消及相反顺序，断连、关闭、同名重建 | 实际终态优先，反馈丢弃可计量。断连超时无假成功，旧目标不可复用，端口、目标、驻留释放并可再发 |

按 SDK README 准备旧版对照，定向入口 `python3 tools/check-installed --case matrix-av`。新应用使用 `colcon --log-base "$A/log" build --paths "$A/app" --build-base "$A/build" --install-base "$A/install"`，加载安装前缀后分别 `ros2 run "$PKG" "${APP}_av"` 和 `ros2 run "$PKG" "${APP}_a2r"`。A 指登记范围内的独立案例目录。原生对端在独立进程，记录值、事件顺序、错误发生阶段、发送计数、资源峰值和最终余额。安装环境核依赖与源码隔离，不能只看父进程退出码。

work 跑定向反例和受影响完整组，review 核证据并独立复验关键反例，merge 在冻结提交核受影响并集。仅改 SDK 使用 SDK 入口。若涉及 ACE 通用缺口，先交无 ROS 的最小反例给对应 owner，确认独立修复范围后按触面选择 `cargo t auto-bindgen ace-foreign-contract ace-abi`、`cargo t ace-source ace-host ace-runtime ace-av ace-a2x ace-rust-lowering` 中的完整职责组与实际消费者。Windows 排除 Linux/WSL。批量 `cargo t all` 按到期规则另核。记录准备、发现、执行、清理和总耗时、列出/运行/排除数、首次失败及重放。

## 7. 验收标准

- AC-01（work）身份与策略须满足 V-01。example_interfaces 的反馈为 sequence，action_tutorials_interfaces 的反馈为 partial_sequence，交叉传递及冲突别名在接触 ROS 前拒绝，合法双实例可启动。
- AC-02（work）客户端须满足 V-02。按 UUID 核每项反馈、最终序列和状态。拒绝无可用目标，取消被拒可继续等结果，迟到不唤醒新请求。
- AC-03（work）服务端须满足 V-03。逐项核接受策略、取消确认、已取消终态及有效结果，真实终态恰好一次，重复终止无发送。
- AC-04（work）竞争与回收须满足 V-04。实际终态优先，反馈丢弃可计量。断连超时无假成功，旧目标不可复用，端口、目标、驻留释放并可再发。
- AC-05（review）独立追踪实际输入至最终消费者，复查 AC-01 至 AC-04 与所有 SD。确认反例能识别错误实现，未执行项、绕行、告警、格式及遗留风险均有结论。
- AC-06（merge）同源合入、规范落点、验证摘要与下游交接一致，登记路径、缓存和临时树全部对账。

## 8. 执行步骤

采用桌面实施树 `C:/Users/zhaop/.codex/worktrees/lang-1343/auto-lang` 与同组 `auto-ros2`，分支 `codex/plan-1343-dev`，每仓一棵树，禁止链接。材料、外部消费者、临时安装和外置缓存登记在 `D:/autostack/plan-artifacts/plan-1343/`。有任务跟踪器时按下列 ID 登记依赖和结果。

- [x] T-01（work，依赖 PLAN-1342 正式交付及实施指令）核 §4 身份并建立 `tools/check-typed-actions`。依据 `auto_ros2/schema.py` 的 Goal/Feedback/Result 生成双包角色和受理权，冻结独立测试对端的时序与策略，按 §5 执行 V-01，记录 AC-01 的可重放证据。
- [x] T-02（work，依赖 T-01）扩展 `provider/runtime.rs`、`Actions::start` 适配，按 UUID 分派等待和反馈，分开取消确认与终态，按 §5 执行 V-02，记录 AC-02 的可重放证据。
- [x] T-03（work，依赖 T-02）在 `provider/server.rs` 生成类型化待决权和受理后的操作，保持状态转移原子性，按 §5 执行 V-03，记录 AC-03 的可重放证据。
- [x] T-04（work，依赖 T-03）拟新增 `tests/typed_actions.py` 以可控同步点复现取消和成功竞争，压力下单独保留终态，按 §5 执行 V-04，记录 AC-04 的可重放证据。
- [x] T-05（review，依赖 T-04 和冻结提交）独立核对 AC-05，按提交和 revision 留结论，具名遗漏记入 `docs/plans/KNOWN-DEBT-AND-RISKS.md`。
- [x] T-06（merge，依赖 T-05 通过及合入授权）核 AC-06，沉淀 §5 增量和 §9 摘要，逐仓 guard clean 后清理树与分支，核材料全路径并归档。

## 9. 复审记录

2026-12-13 · stage: merge · cleaned。归档 7061b2792c。逐项核查工作树、安装、探针、负控、日志与缓存输出，仅用登记的两个根。双仓 wt-guard clean 后移除两树和已合分支、空组。核无活动持有后移除本计划 WSL 缓存 34824 文件 8721696014 B，链接 16 个按链接本身处理。D 盘 scope 36 文件 60447714 B，guard clean 后整目录删除。无保留项。登记表已刷新。

2026-12-13 · stage: merge · r1 · AC-06 pass。SDK f9a34b67e7df8f096ced48a65179048efcbe657b，语言 5689e33bf2e64d5c9375144564917311dcc2c487，主线仅文档，变基两项 range-diff 全等，patch-id 一致，双仓快进。SD-01 落运行语义。复用冻结验证与终审，见[报告](../../reports/plan-1343.md)。无新增债务，全量 1336 T-04 NOT_RUN，不推进覆盖点。交 1344 复验 Action。

2026-12-13 08:39:55–08:40:21 +08:00 · stage: review · r1 · review1343 独立终审 pass。AC-01..05 和 SD-01 通过。SDK f9a34b6、语言 72540d4014，双树干净，基线祖先与 git diff --check 通过。预制 dev 回环 93–96，check-typed-actions 4/4，发现 0.186278s，含清理 3.260799/4.053777/3.114175/0.304353s，脚本 7.234112s，墙钟 7.298s。域 96 独立原生退出 24/24 stderr 空，单次 0.220869–0.254891s，共 5.775s，发现与清理未分计。以上排除 0，exit 0。见[独立复审](../../reviews/plan-1343.md)。

2026-12-13 · stage: work · r1 · T-01..04 修复。初审 08:33–08:35 +08:00，发现 0.584271s，V-01..04 含清理 3.177007/3.930395/3.303662/0.345198s，3/4，exit 1。原生释放时报 destroy_client failed，未取崩溃栈。修复版本 SDK f9a34b67e7df8f096ced48a65179048efcbe657b、语言 72540d4014d797cbddc595b3cde2e4bce7e9a9ec。默认别名生成 GoalHandle，V-01 从无 as 的工程复核。释放时等待反馈任务和取消与结果的原生引用退出，已受理遗弃权先通知执行器收尾。结果在 256 个驻留项或 256 个键耗尽时 -34，释放后合法再取，成功后 -12。修复首轮安装 31.117s、错型 9.485s、端口 4.768s，关闭碰到结果申请预算 -16。将状态复核与预算和入表放在同一锁内。末轮重制 30.276/3.844s。域 96 原生 test-ports --exact action_ports::isolation 独立退出 24/24 无 stderr，0.233464–0.256372s，合计入口 5.895s。check-typed-actions 4/4，发现 0.145280s，含清理 3.120896/3.848488/3.090972/0.308793s，入口 7.043s。全组 exit 0，排除 0，rustfmt --check 与 git diff --check 通过。v1 未改输入，沿用 matrix-av。

修复重放，Service 安装及预制 21.575/3.073/5.490/0.521s，4/4，发现 0.064014s，含清理 0.562262/1.175960/0.871066/0.324286s，入口 2.055s。Topic 双包安装 21.635/20.141s，预制 4.187/0.294/3.387s，4/4，发现 0.046211s，0.236556/0.772436/1.126140/0.253979s，入口 2.567s。工程 4/4，发现 0.000701s，0.188697/0.348215/4.177983/1.735095s，入口 6.638s。记录安装与预制 26.345/0.577/3.619s，4/4，发现 0.090920s，0.243869/1.586799/5.216006/2.284515s，入口 5.597s。均含清理、排除 0、exit 0。

2026-12-13 · review1343 r1 首轮 needs_fix，重开 T-01..04。AC-01 缺省别名与 Goal 冲突。AC-04 端口子项打印 ok 后 SIGSEGV，独立全组 8.310s 失败，域 96 单例重放 6 次中首轮 -11，后 5 次 exit 0。工作侧另跑 10 次未复现。异步反馈任务未等待销毁，原生引用可能留到会话退出后。结果在满额 -34 后错误保留 pending，无法重取。

2026-12-13 · T-04 / AC-04 pass。双树冻结 SDK 68cb51a5538f16207047da6ba9739dc83ea604e9、语言 ae95c71b7eb44db9449a87cd20953cab1dff0d56（仅运行语义和交叉引用）。rustfmt --check、git diff --check 通过，双树干净，无 SDK 新告警，ACE 依赖既有告警保留。端口首次预制 3.495s E0308，明确函数指针类型后 3.681s，V-04 1/1 0.708s。进一步补充 30s 等待中关闭、对端实际退出。安装 30.816s，端口预制 3.694s、错型 9.468s。合组首次 7.021s V-02 失败，截断日志未保存具体断言，同域 V-02 和 V-03 同名重叠。单例 V-02 和 V-04 分别 4.043/0.490s 成功。改为按用例隔离 93–96。python3 tools/check-typed-actions 4/4，排除 0，exit 0，发现 0.132854s，含清理 3.020160/3.750571/3.121856/0.303981s，脚本 6.876831s，总入口 6.926s。双端合计 14 个 UUID，12 个实际终态与 2 个已断服务本地 -110。单个端口子项 0.13s，12 条反馈保留 4 丢弃 8，先成功后取消仍为 4；取消等待端口后请求取消，先受理取消后成功请求 -12，原生终态 5。关闭打断两条 30s 等待，未产生假答，重建后旧目标 -12，新目标成功，余额归零。

同源回归，Service 安装和预制 22.401/3.182/0.735/0.528s，4/4，发现 0.059436s，执行含清理 0.569360/1.178780/0.887351/0.343221s，入口 2.047s。v1 lab、provider 与应用 5.813/10.357/4.725s，check-installed --case matrix-av --domain 84 1/1，发现 0.008890s，执行 1.1163s，墙钟 1.167s，host_allocs=2913 host_large=0 host_bytes=0。Topic 双包安装 21.742/20.344s，预制 3.814/0.289/3.105s。check-typed-topics 4/4，发现 0.039686s，含清理 0.236248/0.775772/1.049320/0.263140s，入口 2.493s。check-project-bindings 4/4，发现 0.000735s，0.185663/0.345748/4.156429/1.734522s，入口 6.606s。记录安装与预制 26.607/0.575/3.387s，check-record-conversion 4/4，发现 0.084848s，含清理 0.244147/1.666851/5.279102/2.289264s，入口 5.641s。均 exit 0，排除 0，清理不单计。语言仓无实现改动，未触发 Windows 责任组，批量仍归 1336 T-04。

2026-12-13 · T-03 / AC-03 pass。安装 16.180s，V-03 1/1，发现 0.148859s，含清理 3.258229s，墙钟 3.572s，排除 0，exit 0。独立客户端按反馈 UUID 与列表核两端受理，显式拒绝 -1、忙拒 5、终态 4/5/6 各一，值 [0,40]、[0,60]、[0,90]，取消回执列表仅有该目标。受理后再次受理、结束后反馈和重复结束均 -12。

2026-12-13 · T-02 / AC-02 pass。客户端初装 13.039s。初测 exit 10，原生图显示相对 action 名的内部服务未随普通 topic 重映射，以 __ns 将后端分别置于 /act/av 和 /act/a2r。其后 exit 21，Humble rclpy 拒绝取消仍可返回 ERROR_NONE，改核 rclrs 的单目标 stamp 确认列表非空。重装 27.018s，末笔 exit 29，为对端在回调登记后即销毁，改为保持到业务进程全部退出。V-02 1/1，发现 0.199965s，含清理 3.662016s，入口 4.022s，排除 0，exit 0。两端合计受理 12 个 UUID，交错 4 与 3 的逐项前缀和不同终态，拒绝 -13，拒消后成功 70，准消后终态 5 值 60，77 本地 -110 后释放，迟到与新目标分离，partial_sequence 81、成功 80。

2026-12-13 · T-01 / AC-01 pass。离线 dev 宿主 68.667s，前置接口/服务/端口/容量/错误准备 6.841/22.053/3.545/13.082/0.511s，check-typed-services 4/4，发现 0.070549s，含清理 0.612988/1.197519/0.878820/0.333004s，入口 2.063s。Action 各角色按分段复用记录列，原生执行器状态迁移归 src/action.rs。首次 4.553s 拒绝导入 async fn，将其移回原生模块；6.218s 拒绝五参，改为分开的终态操作。安装 30.442s，预制错误 9.854s。V-01 首次夹具缺 package.xml，补齐后退出探测 2s 超时，单测实量 AV 2.829s、A2R 0.336s，新项单独等退出 6s，原组和 10s 总限不改。python3 tools/check-typed-actions --case V-01 1/1，排除 0，发现 0.170636s，执行含清理 2.984005s，墙钟 3.321s，exit 0。双端同时起四个角色，3 个冲突名、3 个异包及 1 个错分段全部拒绝。

2026-12-13 · T-01 冻结。前置 1342 独立复审 pass，SDK 621be05、语言 dc9dc7ebb7、归档 f2a443f1a7、清理 69d09de47b，ros2-humble.v2。沿用 §6，回环域 93 起，双路、单例与总入口分别限 10s。两个 Fibonacci 别名 Fib 与 Tutorial，互换三个分段应在检查源码时拒绝。原生 rclpy 对端和安装 AV/A2R 双向，order 4 校验 2/3/4/5 项前缀及终值。客户端至少两个 UUID 并发，反馈每目标深度 4 满拒新，结果独立。服务端每实例同时准入一个待决或执行中目标，忙则拒绝。原生取消请求到达执行阶段即接受，业务显式提交已取消结果。拒绝取消由 rclpy 对端验证。覆盖终态 4/5/6、拒绝 -13、截止 -110、关闭与重启。

2026-12-13 · stage: work · r1 · 依序交付授权。前置 PLAN-1342 已审合入，SDK 基线 621be0570652d88147d28a4309066b1c55b21545。开始 T-01。

2026-12-13 · stage: new · PLAN-1343 · revision: 1 · outcome: pass（建档）· next: work（待 PLAN-1342 正式交付及实施指令）。尚无实现、运行或独立复审结果。

## 10. 待澄清事项

已按 §9 实证关闭。建档时约定如下。

SDK owner 在 T-01 核原生取消与反馈并发限制，明确每目标允许的在途操作和终态取回方式。若需串行，必须证明等待反馈不会永久阻断取消或终态。
