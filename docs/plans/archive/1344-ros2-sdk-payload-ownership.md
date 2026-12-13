---
plan_id: PLAN-1344
status: archived
feature_name: ROS2 生成端点的大载荷与所有权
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
depends_on: [PLAN-1343]
---

# [PLAN-1344] ROS2 生成端点的大载荷与所有权

## 0. 变更摘要

2026-12-13 r1，用户按 Design 57 子设计要求建计划。已获顺序交付授权，已归档，6/6。前置 PLAN-1343，交付给 PLAN-1345。本计划负责六种角色中的视图、转移和低复制。

## 1. 目标

让生成端点对视图字段保留现有布局、批读、转移和复制保证。覆盖嵌套消息、请求、应答、目标、反馈、结果的 owner，防止生命周期或驻留回退。

## 2. 架构方案

声明选择表示 → 原生消息及受检 owner → 完成端口 → 外层记录持有 → 同步借读或保留重借 → 转移或最终释放。写端独占，读端共享。

遵循 Design 57 §12 和 DP-01..08，适用数值块按声明阈值 65,536 项分流。无变换路径 SDK 额外深复制及重编码为零，显式回退一次。禁止把描述符当数据，外部 C/RMW 分配未知继续单列。

## 3. 技术栈

Ubuntu 22.04 x86_64 glibc、Humble、rmw_fastrtps_cpp、ros-env 0.3.0、rclrs 0.8.0、ament/colcon。普通 Auto 源经 ACE 调度器与 AV、新 A2R 实际运行，共用受检 provider。SDK 代码和 ROS 依赖归 `auto-ros2`，语言仓维护协调计划与规范。

## 4. 需求分析与背景调查

依据[总览](../../specs/overview.md)、[已交 SDK](../../specs/ros2-sdk/project.md)、[Design 57](../../design/57-auto-ros2-sdk.md)及[端点设计](../../design/ros2/typed-endpoint-bindings.md) §4.2、§5、§7，对应[专项路线 §2](../../design/strategy/ros2-sdk-delivery-roadmap.md#2-阶段与正式计划) B6。设计语义基线为 `auto-lang@2a6016177e` 的子设计 §2–8。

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

以下为原定检查，实跑见 §9。T-01 在 SDK 新增 `tools/check-payload-ownership`，提供 `python3 tools/check-payload-ownership --case V-01` 至 `V-04` 与无筛选全组。T-02 至 T-04 各补对应案例。先冻结样本、校验值、截止、资源限制、对端命令与独立域。各例用实际构建或安装入口，校验所有子项，空选择、超时及被测进程非预期退出均判失败。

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

- [x] T-01（work，依赖 PLAN-1343 正式交付及实施指令）核 §4 身份并建立 `tools/check-payload-ownership`。扩展 `auto_ros2/schema.py`、`auto_ros2/endpoints.py` 和 `src/frame.rs`，建立角色、分段、表示和 owner 对照，按 §5 执行 V-01，记录 AC-01 的可重放证据。
- [x] T-02（work，依赖 T-01）在 `src/native.rs` 与 `provider/runtime.rs` 实现外层值持有、子范围校验、显式保留和重借，覆盖六种角色，按 §5 执行 V-02，记录 AC-02 的可重放证据。
- [x] T-03（work，依赖 T-02）接通最终缓冲写入、转移与共享预算，按 §5 执行 V-03，记录 AC-03 的可重放证据。
- [x] T-04（work，依赖 T-03）在 `tests/installed.py` 和拟新增 `tests/typed_payload.py` 对照生成工程与旧 `auto_lab`，复用 `tools/measure-installed` 的计量口径，按 §5 执行 V-04，记录 AC-04 的可重放证据。
- [x] T-05（review，依赖 T-04 和冻结提交）独立核对 AC-05，按提交和 revision 留结论，具名遗漏记入 `docs/plans/KNOWN-DEBT-AND-RISKS.md`。
- [x] T-06（merge，依赖 T-05 通过及合入授权）核 AC-06，沉淀 §5 增量和 §9 摘要，逐仓 guard clean 后清理树与分支，核材料全路径并归档。

## 9. 复审记录

2026-12-13 · stage: merge · cleaned。归档 a730de57b8。逐项核查工作树、安装、探针、负控、日志与缓存输出，仅用登记的两个根。双仓 wt-guard clean 后移除两树和已合分支、空组。核无活动持有后移除本计划 WSL 缓存 43087 文件 11763462876 B，链接 20 个按链接本身处理。D 盘 scope 41 文件 60523004 B，guard clean 后整目录删除。无保留项。登记表已刷新。

2026-12-13 · stage: merge · r1 · AC-06 pass。SDK e9c8294058b5a47ae15d4ed931acff47e293050e，语言 c0eaac5806976ef203a8e18b4f3fc4041eb3d0b2，主线仅文档，变基两项 range-diff 全等，patch-id 一致，双仓快进。SD-01/02 落运行语义及工程规范。终审后复用冻结主组、Action 和旧入口。相邻四组全部在修订冻结源重建，Service 预制 0.635/21.790/3.202/0.151/0.530s，Topic 与工程 21.744/20.267/3.523/0.289/2.993s，普通记录 25.928/0.579/3.291s，四组各 4/4，发现 0.065811/0.040304/0.000791/0.098313s，总 2.105/2.489/6.657/5.261s，含清理，排除 0，exit 0。见[报告](../../reports/plan-1344.md)。定长内联视图及重复记录视图按能力拒绝，无未处置债务。Windows 全量归 1336 T-04 NOT_RUN，不推进覆盖点。交 1345 复验大载荷。

2026-12-13 09:09:15–09:09:35 +08:00 · stage: review · r1 · review1344 独立终审 pass。SDK e9c8294，语言 69f4515317，双树干净。首轮四项均已修复，AC-01..05、SD-01/02 通过。Ubuntu 22.04 Humble、Fast DDS 回环域 97–100，复用 dev，check-payload-ownership 4/4，排除 0，exit 0。发现 0.129459s，含清理 2.886209/2.983704/0.295394/2.885132s，端口 1/1 0.12s，脚本 6.572233s，墙钟 6.615s。进程 CPU 2785.67ms、RSS 94848 KiB。rustfmt 0.096s，双仓 diff --check 通过。

2026-12-13 · T-04 修订冻结。SDK e9c8294058b5a47ae15d4ed931acff47e293050e、语言 69f4515317137ccc35ded560dbc1e3d8806ad947。内联定长数组达到视图阈值后保留模型但按字段拒绝生成端点。V-01 对照相同大小的有界序列与定长数组，后者未获同址适配。预留 16 字节后才移交 Goal，预算短 1 字节时 -34、服务端等 90ms 无投递，原缓冲改写再提交成功。Result 入表成功才撤掉缓存，目标仍活时 Weak 证明最后读者释放即销毁，两线程分别竞争最后 1 份和最后 1 字节，各仅一个成功。SDK 无新增告警，格式检查通过。

重装 38.793s、端口 9.955s，V-03 发现 0.158956s、含清理 0.297364s、总 0.517s。端口独立重放 16/16 共 3.746s。全组 4/4，发现 0.148150s，含清理 2.740406/2.876812/0.291141/3.002023s，脚本 6.640770s，墙钟 6.697s。V-04 校验同前，A2R/AV 分配 457/60/74/78 与 561/48/74/77，往返 3.720/27.305/37.680/2.583 与 139.646/22.110/34.455/4.330ms，子进程 CPU 2747.43ms、峰值 RSS 94612 KiB。Action 重装及预制 30.895/3.271/9.430s，4/4，发现 0.151255s，脚本 7.044482s，墙钟 7.104s。以上均排除 0、退出 0。

2026-12-13 09:04–09:06 +08:00 · review1344 首轮 needs_fix，SDK 3d0c729、语言 1e639c7705，双树干净。独立 4/4 退出 0，发现 0.141005s，含清理 2.784136/2.957815/0.204399/2.997033s，脚本 6.735439s，墙钟 6.785s。追踪内联数组交换会搬运数据，成功结果的 rclrs Shared 仍留在目标，UUID 预留晚于发送，串行填满缺并发负控。

初审前相邻回归共 20/20。服务组接口、应用、首次端口、容量、错型预制 6.370/22.080/3.632/5.886/0.516s，修复与重放见 T-04。记录组安装、块、端口 26.482/0.565/3.510s，check-record-conversion 4/4，发现 0.092960s，总 5.602s。动作组安装、端口、错型 30.660/4.026/9.426s，check-typed-actions 4/4，发现 0.121316s，脚本 7.068595s，总 7.131s，14 个 UUID 含两次断连。以上均含清理、无整例排除，exit 0。定向原生子项只选对应 case。

2026-12-13 · T-05 初审 needs_fix，回 T-04。核内联数组交接、Goal 预留、Result 原生持有与并发上限。

2026-12-13 · T-04 重新冻结 SDK 3d0c729eeae4fb80c0e80e8d554dbae1172dcf45，语言 1e639c7705b210683d8780dcb7674cfede02120a。服务组首次 2.076s，V-04 退出 101，直接复验 0.195s，预检拒绝第 65 个请求后底层探针漏清自有草稿，live 65。仅修 tests/service_ports.rs，按生成 submit 的行为明确验证释放 0、二次 -12，保持 64 份断言。prepare-service-ports 3.164s 后 check-typed-services 4/4，发现 0.057037s，总 2.041s。项目与 Topic 预制 22.739/20.095/4.142/0.286/3.010s，check-typed-topics 与 check-project-bindings 各 4/4，发现 0.056227/0.000726s，总 2.669/6.658s。均排除 0、退出 0。产品与主组输入未变。

2026-12-13 · 冻结前置并集发现服务 V-04 失败，撤回待审，T-04 继续。

2026-12-13 · T-04 / AC-04 pass。SDK 40c8b1047468c320ff69c0a4fe6cb414f3a5f276，语言 1e639c7705b210683d8780dcb7674cfede02120a，r1。SDK README 的独立 payload_interfaces → init → colcon → prepare-payload-ports → python3 tools/check-payload-ownership。初装 15.522s，V-04 首次 0.911s 把无语义 CDR 对齐字节当值，改核全部字段和原始载荷后 1/1，发现 0.154317s、含清理 2.951383s、总 3.276s。补图像行、大端列和复制逐字节校验，30.934/4.066s 预制后 4/4，6.701s。使深复制字节累计同记录全部视图字段，最终重装/预制 30.371/3.588s，发现 0.133006s，四例含清理 2.748376/2.904501/0.195061/2.866183s，内层端口 1/1，入口 6.574554s，墙钟 6.624s。均 4 选 4，排除 0，exit 0。rustfmt --check、git diff --check 通过，依赖 ACE 原有告警，SDK 无新增告警。

按 65536/1048576/4194304/16 字节顺序，独立 rclpy 逐字节与元数据全等，两端 SHA256 前缀 7daca209/fbbab289/2b078110/a9cc43c2。共享原址、禁用回退、再复制累计深复制 0/1/2 次与 0/N/2N 字节，回退与克隆各异址。三个外层共驻留 196917/3146037/12583221/537 字节，最终 0。普通转发不重编码，显式图像 CDR 65584/1048624/4194352 字节。A2R 与 AV provider Rust 分配各 470/60/100/77 与 469/60/74/77，显式编码前大分配 0，宿主 88 与 14557，大分配均 0。C/RMW/DDS 内部未知。含上述额外操作单次往返 A2R 3.300/32.751/37.543/2.236ms，AV 1.704/22.087/35.185/2.599ms，合计子进程 CPU 2737.36ms、峰值 RSS 95692 KiB。

旧入口保留原样。按 README 预制 lab、av、layout 6.109/25.750/5.858s，layout 5/5 0.007s、check_interfaces.py 8/8 3.600s 总 3.910s。旧 provider、auto_lab 5.757/4.666s，check-installed --case data-a2r 1/1 发现 0.008545s 执行 0.7924s 总 0.844s，measure-installed --samples 10 50/50 共 53.049s，退出 0、排除 0。4 MiB P50 原生/AV/AV 回退/A2R/A2R 回退各 43.389/36.642/37.878/36.074/36.448ms。采样期另有预构建，计时只作记录。未改语言实现，Windows 固定组无新增触面，Windows 排除 Linux 和 WSL，批量另列。

2026-12-13 · T-03 / AC-03 pass。补齐 T-02 取消与迟到。重装 27.825s，补原生指针对照后 27.937s，端口预制 4.118s，首次脚本漏导入 hashlib，修复后 V-03 1/1，发现 0.158405s，含清理 0.465268s，端口子项 0.29s，入口 0.682s，exit 0，排除 0。实际生成 shim 试错型与范围预检、提交时核最终 RMW 地址一致，再于最终发送回调注入 -107，旧写 -32。等待中取消、已投递撤销、半读放弃、共享同址、禁保留 -95、独立物化和再复制异址，256 份与 64 MiB 共账，持有关闭 -16、归还再关 0，视图与驻留归零。

2026-12-13 · T-02 / AC-02。安装 13.739s，V-02 1/1，排除 0，发现 0.190803s，含清理 2.897275s，总入口 3.259s，exit 0。两个安装后端各验 12 个不同 f32 值，原生消息嵌套 Packet，服务 Request、Response 与动作 Goal、Feedback、Result 双向，跨服务等待后从保留 owner 重新读取并转发，旧视图 -12，最终字节与帧归零。独立 rclpy 核 1..12。取消、迟到与释放顺序另并入 T-03 原生端口反例。

2026-12-13 · T-01 / AC-01 pass。宿主 68.733s，前置 Action 安装及预制 31.111/3.862/9.412s，4/4，发现 0.176652s，含清理 3.081007/3.801197/3.244736/0.308422s，入口 7.183s。新接口 6.861s，原生离线 13.107s。探针首次 0.127s 拒导入 trait object，移入原生 frame/shared 模块，旧输入编译后 seal 按预期拒绝 stale-project-inputs 16.706s。新装 25.103s 运行双端验证分配，三个双下划线告警已修。重装 25.073s，A2R 正常，AV 拒重复移走 Header，改每次构造并从键重借。再装 9.683s，check-payload-ownership --case V-01 1/1，发现 0.158762s，含清理 2.620344s，入口 2.959s。按声明核 65535 List 与 65536 视图，独立输入 1/65536 项；不支持重复记录内部的视图，具名拒绝。错误长度、步长及点云字段 -74 后仅送合法带填充图像，超界 -34。各成功项 exit 0、排除 0。

2026-12-13 · T-01 冻结。前置 1343 独立终审 pass，SDK f9a34b6、语言 5689e33bf2、归档 7061b2792c、清理 a2b0a94c15。按 §6，ros2-humble.v2，域 97–100，Fast DDS 回环。每例与无筛选入口分别限 10s，预制分列。声明 65535 与 65536 项，短长帧、图像 mono8 行尾填充、点云大端浮点和偏移。共用 256 份、64 MiB 上限，保留、显式物化、再克隆的额外深复制 0/1/2，计量 65536、1048576、4194304 字节和点云，显式编码分开。旧工程沿用 check-installed data-a2r、matrix 与 fallback 原样本。计原生分配边界、进程延迟和未观察项，禁用与借用失败须可区分。

2026-12-13 · stage: work · r1 · 依序交付授权。前置 PLAN-1343 已审合入，SDK 基线 f9a34b67e7df8f096ced48a65179048efcbe657b。开始 T-01。

2026-12-13 · stage: new · PLAN-1344 · revision: 1 · outcome: pass（建档）· next: work（待 PLAN-1343 正式交付及实施指令）。尚无实现、运行或独立复审结果。

## 10. 待澄清事项

已按 §9 实证关闭。建档时约定如下。

SDK owner 在 T-01 为各角色标明原生持有或转换成本，若不能满足读写与释放合同，生成时按字段拒绝并保留必需验收缺口。未观测的 DDS 成本不能归零。
