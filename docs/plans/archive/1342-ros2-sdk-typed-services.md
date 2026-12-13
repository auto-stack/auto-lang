---
plan_id: PLAN-1342
status: archived
feature_name: ROS2 类型化 Service 与有界异步应答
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
depends_on: [PLAN-1341]
---

# [PLAN-1342] ROS2 类型化 Service 与有界异步应答

## 0. 变更摘要

2026-12-13 r1，用户按 Design 57 子设计要求建计划。已获顺序交付授权，已归档，6/6。前置 PLAN-1341，交付给 PLAN-1343。本计划负责请求关联、一次应答及过载恢复。

## 1. 目标

实现生成的服务客户端和服务端，允许任意已支持的普通 Request/Response，保持关联、截止和一次性应答权。

## 2. 架构方案

`client<S>` 关联调用 → 完成端口返回 Response。`serve_async<S>` 将 Request 及应答权交给任务，验证成功后原子消费。等待者和应答权分别管理。

超时 -110 仅结束本地等待，远端结果未知，不重试。不能应答时报告失败、停止服务接单并排空。需要关闭整个会话时交节点 owner 显式处理，禁止构造假成功或无限增加 pending future。

## 3. 技术栈

Ubuntu 22.04 x86_64 glibc、Humble、rmw_fastrtps_cpp、ros-env 0.3.0、rclrs 0.8.0、ament/colcon。普通 Auto 源经 ACE 调度器与 AV、新 A2R 实际运行，共用受检 provider。SDK 代码和 ROS 依赖归 `auto-ros2`，语言仓维护协调计划与规范。

## 4. 需求分析与背景调查

依据[总览](../../specs/overview.md)、[已交 SDK](../../specs/ros2-sdk/project.md)、[Design 57](../../design/57-auto-ros2-sdk.md)及[端点设计](../../design/ros2/typed-endpoint-bindings.md) §2–§5，对应[专项路线 §2](../../design/strategy/ros2-sdk-delivery-roadmap.md#2-阶段与正式计划) B4。设计语义基线为 `auto-lang@2a6016177e` 的子设计 §2–8。

核查 `auto-ros2@742ac11`。`src/session.rs` 的 `Rpc::call` 返回 S::Response，`serve_async` 要求 future 产出 Response。`provider/server.rs` 的 `respond` 用整数和单次通道，关闭时无应答路径可等待执行器退出。`tests/runtime.rs` 的已有对照不覆盖任意响应结构。

PLAN-1341 已审交付归档。执行前核其独立复审、落主提交、SDK 与 ABI 版本，并在 PLAN-1341 实际产物上复现正控。本组新增路径在对应计划交付前均为拟议，已有路径相对 SDK 根，`crates/` 相对语言仓。执行时按两仓 AGENTS 核共同计划、写入范围和专用 Linux 环境，使用隔离回环。用户另准 1339–1345 使用 Ubuntu-22.04 WSL 专项，两个构建线程，可与 Windows 任务并行。/home/visus/.cache/auto-ros2-1342 登记为合入即删的临时缓存。

## 5. 详细设计

下表依次对应 T-01 至 T-04。各阶段的产物必须进入下一阶段的真实消费者。业务代码不填数字种类、字段索引或 ABI。禁止按样例特判、静默降级至旧入口及将默认数据冒充成功。

| 责任 | 路径及实现约束 |
|---|---|
| 有界性 | 在 `src/session.rs` 与 `provider/server.rs` 建立饱和探针，冻结接单、排队、处理中和未答总数上限及关闭截止，核对拒收策略 |
| 客户端 | 扩展 `auto_ros2/endpoints.py` 和 `Rpc::call` 适配，生成类型化 call、请求标识与完整 Response 读取 |
| 服务端 | 在 `provider/server.rs` 将 `respond` 的固定字段与公共收发逻辑分开。生成 take/reply，接入完整验证与一次性消费 |
| 隔离恢复 | 拟新增 `tests/typed_services.py`，复用 `tests/interop.py` 的独立对端组织方式，覆盖释放和恢复 |

合入时更新 Design 57 §2/§10 和专项路线 B4 的实交边界，绑定提交与未测项。保留官方示例、业务和发行的独立验收。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | docs/specs/ros2-sdk/runtime-and-task-semantics.md | 固定整数服务扩展为类型化客户端、一次应答权、积压上限与关闭语义 | 普通 Request 与 Response 双向互通 | AC-01、AC-02、AC-03、AC-04 |

## 6. 测试设计

以下为原定检查，实跑见 §9。T-01 在 SDK 新增 `tools/check-typed-services`，提供 `python3 tools/check-typed-services --case V-01` 至 `V-04` 与无筛选全组。T-02 至 T-04 各补对应案例。先冻结样本、校验值、截止、资源限制、对端命令与独立域。各例用实际构建或安装入口，校验所有子项，空选择、超时及被测进程非预期退出均判失败。

| 用例 | 输入和对照 | 必须观察到的结果 |
|---|---|---|
| V-01 | 阻塞业务取件后继续请求至上限再加一，遗弃应答权，执行停止接单、受控排空与重启 | 记录全程未完成数及峰值、执行器退出和图状态。无默认响应，关闭后余额为零，外部等待按其截止结束 |
| V-02 | 原生服务接 41+1、−17+5、超出 i32 的合法和，包括同参并发及不同参请求，故意乱序返回。缺席、延迟超时后立刻再请求 | 42 和 −12 均为成功值，宽值无截断。按请求关联，不串答，原生计数无自动重发，迟到只释放 |
| V-03 | 原生客户端请求 AddTwoInts、Empty 及返回字符串和嵌套记录的服务。错分段、跨服务、超界后合法回答，再重复回答 | 合法回复字段与请求匹配。源码拒绝错型，预提交失败保留应答权，合法提交一次，重复或旧权无第二响应 |
| V-04 | 两命名空间同服务，取消等待撞上应答，满队列时并行 Topic，关闭后新会话同名重建 | 应答不被传感器队列淘汰，旧权不进入新代次。核端口、权利和字节归零，重建服务再次正常应答 |

按 SDK README 准备旧版对照，定向入口 `python3 tools/check-installed --case matrix-a2r`。新应用使用 `colcon --log-base "$A/log" build --paths "$A/app" --build-base "$A/build" --install-base "$A/install"`，加载安装前缀后分别 `ros2 run "$PKG" "${APP}_av"` 和 `ros2 run "$PKG" "${APP}_a2r"`。A 指登记范围内的独立案例目录。原生对端在独立进程，记录值、事件顺序、错误发生阶段、发送计数、资源峰值和最终余额。安装环境核依赖与源码隔离，不能只看父进程退出码。

work 跑定向反例和受影响完整组，review 核证据并独立复验关键反例，merge 在冻结提交核受影响并集。仅改 SDK 使用 SDK 入口。若涉及 ACE 通用缺口，先交无 ROS 的最小反例给对应 owner，确认独立修复范围后按触面选择 `cargo t auto-bindgen ace-foreign-contract ace-abi`、`cargo t ace-source ace-host ace-runtime ace-av ace-a2x ace-rust-lowering` 中的完整职责组与实际消费者。Windows 排除 Linux/WSL。批量 `cargo t all` 按到期规则另核。记录准备、发现、执行、清理和总耗时、列出/运行/排除数、首次失败及重放。

## 7. 验收标准

- AC-01（work）有界性须满足 V-01。记录全程未完成数及峰值、执行器退出和图状态。无默认响应，关闭后余额为零，外部等待按其截止结束。
- AC-02（work）客户端须满足 V-02。42 和 −12 均为成功值，宽值无截断。按请求关联，不串答，原生计数无自动重发，迟到只释放。
- AC-03（work）服务端须满足 V-03。合法回复字段与请求匹配。源码拒绝错型，预提交失败保留应答权，合法提交一次，重复或旧权无第二响应。
- AC-04（work）隔离恢复须满足 V-04。应答不被传感器队列淘汰，旧权不进入新代次。核端口、权利和字节归零，重建服务再次正常应答。
- AC-05（review）独立追踪实际输入至最终消费者，复查 AC-01 至 AC-04 与所有 SD。确认反例能识别错误实现，未执行项、绕行、告警、格式及遗留风险均有结论。
- AC-06（merge）同源合入、规范落点、验证摘要与下游交接一致，登记路径、缓存和临时树全部对账。

## 8. 执行步骤

采用桌面实施树 `C:/Users/zhaop/.codex/worktrees/lang-1342/auto-lang` 与同组 `auto-ros2`，分支 `codex/plan-1342-dev`，每仓一棵树，禁止链接。材料、外部消费者、临时安装和外置缓存登记在 `D:/autostack/plan-artifacts/plan-1342/`。有任务跟踪器时按下列 ID 登记依赖和结果。

- [x] T-01（work，依赖 PLAN-1341 正式交付及实施指令）核 §4 身份并建立 `tools/check-typed-services`。在 `src/session.rs` 与 `provider/server.rs` 建立饱和探针，冻结接单、排队、处理中和未答总数上限及关闭截止，核对拒收策略，按 §5 执行 V-01，记录 AC-01 的可重放证据。
- [x] T-02（work，依赖 T-01）扩展 `auto_ros2/endpoints.py` 和 `Rpc::call` 适配，生成类型化 call、请求标识与完整 Response 读取，按 §5 执行 V-02，记录 AC-02 的可重放证据。
- [x] T-03（work，依赖 T-02）在 `provider/server.rs` 将 `respond` 的固定字段与公共收发逻辑分开，按 §5 执行 V-03，记录 AC-03 的可重放证据。
- [x] T-04（work，依赖 T-03）拟新增 `tests/typed_services.py`，复用 `tests/interop.py` 的独立对端组织方式，覆盖释放和恢复，按 §5 执行 V-04，记录 AC-04 的可重放证据。
- [x] T-05（review，依赖 T-04 和冻结提交）独立核对 AC-05，按提交和 revision 留结论，具名遗漏记入 `docs/plans/KNOWN-DEBT-AND-RISKS.md`。
- [x] T-06（merge，依赖 T-05 通过及合入授权）核 AC-06，沉淀 §5 增量和 §9 摘要，逐仓 guard clean 后清理树与分支，核材料全路径并归档。

## 9. 复审记录

2026-12-13 · stage: merge · cleaned。归档 f2a443f1a7。逐项核查工作树、安装、探针、负控、日志与缓存输出，仅用登记的两个根。双仓 wt-guard clean 后移除两树和已合分支、空组。核无活动持有后移除本计划 WSL 缓存 34024 文件 8311241355 B，链接 14 个按链接本身处理。D 盘 scope 24 文件 60417989 B，guard clean 后整目录删除。无保留项。登记表已刷新。

2026-12-13 · stage: merge · r1 · AC-06 pass。SDK 621be0570652d88147d28a4309066b1c55b21545，语言 dc9dc7ebb7b6afd1a6ac757304eb2be3364a736f。主线上仅有文档和独立固定组调度器测试 c678bf5c13，未改变 SDK 或宿主。变基两项 range-diff 全等，patch-id 一致，双仓快进。SD-01 已落运行语义。复用 §9 冻结验证和终审，见[报告](../../reports/plan-1342.md)。无新增债务，Windows 全量仍由 1336 T-04 承接，NOT_RUN，不推进覆盖点。交 1343 复验四项服务。

2026-12-13 08:14:46–08:15:07 +08:00 · stage: review · r1 · review1342 独立增量终审 pass。AC-01..05、SD-01 通过。核语言 16bddab31d、SDK 621be05。域 92 独立重放 python3 tools/check-typed-services 4/4，排除 0，exit 0，发现 0.096848s，V-01..04 含清理 0.617148/1.302596/0.861215/0.316471s，端口子项 0.13s，脚本 2.079300s，入口 2.131s。三项初审问题均已关闭。详见[独立复审](../../reviews/plan-1342.md)。

2026-12-13 · stage: work · r1 · T-01..04 修复，重新冻结语言 16bddab31d、SDK 621be05。首次预制 18.639s E0308/E0599，纠正弱引用仅存挂起键。提交前预留 64 共享等待名额，未完成时等待沿用同一份，超时、释放或完成归还。遗弃先核服务和权，AV 与 A2R 均拒绝重组权。重装 21.762s、端口 3.015s，V-04 1/1 发现 0.068845s，含清理 0.289753s，墙钟 0.409s。两件未答持一权一票关闭 -16，任务归零、两笔无假答，撤销再关 0。旧权拒绝。64 个缺席请求后第 65 个 -34，释放与 30ms 超时回收，满载仍能领取原请求，恢复应答 21。容量与错型预备 0.517/0.525s，rustfmt --check、git diff --check 通过，双树干净。check-typed-services 4/4，发现 0.055103s，V-01..04 含清理 0.620112/1.187031/0.854232/0.326991s，入口 2.038s。v1 预备 9.758/4.587s，matrix-a2r 域 84 1/1，发现 0.007901s，执行 0.9826s，入口 1.027s。同源回归双包安装 20.945/19.826s，探针预备 4.053/0.288/2.995s。Topic 4/4，发现 0.039809s，0.237088/0.768915/1.106941/0.264814s，入口 2.552s。工程 4/4，发现 0.000742s，0.193447/0.353732/4.162508/1.726398s，入口 6.636s。记录安装 25.896s，端口 3.447s，记录 4/4，发现 0.084177s，0.295387/1.576215/5.258148/1.913410s，入口 5.644s。均含清理、排除 0、exit 0。

2026-12-13 08:07:11–08:08:35 +08:00 · stage: review · r1 · review1342 needs_fix。语言 15d63eab2e、SDK 10db328，双树干净。独立回环 92 验证 4/4，排除 0，发现 0.092491s，四例含清理 0.625476/1.298132/0.832026/0.219969s，墙钟 2.083s。AC-01/04 缺持有与未答关闭竞争，AC-02 发起后未等待时超出 64 并发准入，AC-03/04 遗弃路径绕过实例检查。AC-05、SD-01 待修复，重开 T-01..04。

2026-12-13 · stage: work · r1 · T-04 / AC-04 pass。冻结语言 15d63eab2ee09f2dbee97710d6e8a27744c707d8（仅运行语义和工具规范交叉链接），SDK 10db328b40fb14cc1391c8a431b13fcce71b5a18，双树洁净，rustfmt --check 和 git diff --check 通过，未增 SDK 告警，宿主保留原 ACE 既有未用项。仅 SDK 变更，未改语言实现，无 Windows 职责组。批量仍属 1336 T-04。

服务 V-04 首次 1/1，发现 0.079510s，含清理 0.216952s，墙钟 0.360s。隔离 /left 和 /right 的同名服务，满深度 1 队列拒新一次，应答得 42。分别取消已挂起和已发布的响应，取件后错误草稿、跨会话和旧权拒绝，归还全部视图、live 和字节，重建得 7。v1 lab overlay 曾混入一次试装（21.801s），清洁环境重新安装 22.969s，仅 record_interfaces 和 Humble，预制端口 3.950s、错误 0.523s。容量例在切换 overlay 后首次预制链接失败 5.935s，显式传当前 LIBRARY_PATH 后 0.274s。python3 tools/check-typed-services 4/4，排除 0，发现 0.053304s，V-01..04 含清理 0.587350/1.190204/0.854903/0.223526s，端口子项 0.05s，两路，脚本 1.985855s，总墙钟 2.039s。

旧版 lab colcon 6.199s，首次 build-runtime 10.424s 缺 lab 的链接目录，设置 LIBRARY_PATH=$LD_LIBRARY_PATH 后 3.885s，auto_lab 安装 4.782s，python3 tools/check-installed --case matrix-a2r --domain 84 1/1，发现 0.009167s，执行含清理 1.0417s，墙钟 1.095s，host_allocs=74 host_large=0 host_bytes=0。原 Topic 双向与纯发布 colcon 21.638/20.332s，Foreign/错型/端口 3.690/0.290/2.878s。check-typed-topics 4/4，发现 0.039399s，含清理 0.237218/0.775366/1.044627/0.261275s，墙钟 2.487s。check-project-bindings 4/4，发现 0.000789s，0.190524/0.344174/4.255109/1.761723s，墙钟 6.739s。 原记录安装 26.628s、端口 3.454s，check-record-conversion 4/4，发现 0.091158s，0.344722/1.792089/5.282618/1.921090s，墙钟 5.653s。均 exit 0，排除 0，清理未另计。

2026-12-13 · T-03 / AC-03 pass。服务端由 provider/typed_service.rs 连接独立会话和 1341 的普通写入、列读取，Reading 持有未领取回复权。先核所属服务、所有字段及分段，再从节点消费。响应经原生执行器领取才返回本地提交成功。自定义 Describe 接口 6.622s，安装 22.018s，python3 tools/prepare-service-errors 0.476s，Request 及另一服务 Response 均在接触 ROS 前 source.type-mismatch。python3 tools/check-typed-services --case V-03 1/1，发现 0.065011s，含清理 0.846503s，墙钟 1.068s。独立对端对 AV、A2R 各核 42、−12、4294967296、Empty 和 “原生!” 与嵌套 [0,−1,42]。跨服务 -12、超界 -34 后合法权有效，再答 -12。

2026-12-13 · T-02 / AC-02 pass。抽出 writer/reader，按 Request/Response 使用真实 rmw 类型，隔离各次原生请求板和挂起键。rclrs 0.8 不因 Promise 丢弃而撤销请求；本地截止仅结束等待。首次 colcon 19.481s，类型标记误引入 S: Send 导致 E0277，改用不持有 S 的函数类型标记。dev 重制 19.940s，python3 tools/check-typed-services --case V-02 1/1，发现 0.073758s，含清理 1.013809s，墙钟 1.245s，exit 0。独立 rclpy 逐个取原生请求头，将首四个逆序返回。同参键不同，异参 42、−12、4294967296 正确，旧等待 -12。缺席和延迟 -110，旧响应在新请求之后才发送，新等待得 84。两端各 6 次，无重发，余额归零。

2026-12-13 · T-01 / AC-01 pass。WSL 2 线程 dev 宿主 70.744s，前置记录接口/安装 6.201/26.681s，块与端口准备 0.594/3.367s，check-record-conversion 4/4，发现 0.159459s，含清理 0.243996/1.564498/4.929905/1.939222s，总墙钟 5.368s。SDK 新增 src/service.rs 供 v2，v1 server.rs 保留。cargo build --locked --offline --no-default-features 13.032s，bash tools/prepare-service-capacity 0.856s。python3 tools/check-typed-services --case V-01 1/1，发现 0.089738s，含清理 0.657832s，墙钟 0.901s，均退出 0。rclrs 0.8 BasicExecutor 在接收回调取件后才调度任务，入队前计数。第 5 个任务立即卸下服务 WaitableLifecycle，累计 5、峰值 5，关闭前释放 5；遗弃轮 1/1；独立客户端观察服务消失且截止无应答，节点仍可读时钟；同名重建 42，1/1。三轮退出 6267/5044/2707 微秒，live 和字节归零。依赖当前执行器对无 waker future 的释放行为。

2026-12-13 · T-01 冻结。前置 SDK d4f52a2、语言 d3caa1d8ff、归档 8349a5912f，独立复审与清理已核，ros2-humble.v2。沿用 §6。域 92，Fast DDS 回环，服务 /limit/add，每服务最多 4 个在途（含排队、处理中、已提交待发送），另准 1 个触发停收的拒绝 future。四件后取一件阻塞，再发第五件；另轮取一件后遗弃；独立 rclpy 等本地截止，图消失后同名重建应答 42。停收和退出各限 1s，单例与无筛选总入口限 10s。V-02..04 按 §6，i64 宽值 4294967296，服务缺席与延迟只计本地，旧权、错分段和关联核提交次数与余额。

2026-12-13 · stage: work · r1 · 依序交付授权。前置 PLAN-1341 已审合入，SDK 基线 d4f52a2773f1fc4ca42af5cbd519fadd840f5525。开始 T-01。

2026-12-13 · stage: new · PLAN-1342 · revision: 1 · outcome: pass（建档）· next: work（待 PLAN-1341 正式交付及实施指令）。尚无实现、运行或独立复审结果。

## 10. 待澄清事项

已按 §9 实证关闭。建档时约定如下。

T-01 由 SDK 运行时 owner 首先证明饱和与遗弃时的原生 future 总量有界且能回收。若 rclrs 缺必要机制，给出最小反例及受影响角色，先解决该阻塞再交付服务端。
