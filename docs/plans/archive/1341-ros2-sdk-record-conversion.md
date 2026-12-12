---
plan_id: PLAN-1341
status: archived
feature_name: ROS2 嵌套记录与集合的批量转换
author: [Codex]
created_at: 2026-12-13
updated_at: 2026-12-13
plan_revision: 1
supersedes_spec_components: [docs/specs/ros2-sdk/interfaces-and-type-support.md]
new_spec_components: []
touched_goals: []
affects: [ros2-sdk]
current_step: 6
total_steps: 6
depends_on: [PLAN-1340]
---

# [PLAN-1341] ROS2 嵌套记录与集合的批量转换

## 0. 变更摘要

2026-12-13 r1，用户按 Design 57 子设计要求建计划。已获顺序交付授权，已归档，6/6。前置 PLAN-1340，交付给 PLAN-1342。本计划负责普通字段、列表批量传递和预算。

## 1. 目标

让 1008 的普通值表示可在生成的 Topic 中双向转换，抽出供请求、响应、目标、反馈及结果复用的分段转换。

## 2. 架构方案

核对过的字段模型 → 分段读写描述与构造器 → 标量或按类型传块 → 原生消息。组合字段按列传递并验证偏移，先完整校验再提交。

支持普通定长、有界及无界序列，按声明和预算双重约束。普通集合累计 65,536 项，字符串按声明及默认字节预算，消息与会话上限分别检查。视图不降级为 List，专用载荷交 1344。

## 3. 技术栈

Ubuntu 22.04 x86_64 glibc、Humble、rmw_fastrtps_cpp、ros-env 0.3.0、rclrs 0.8.0、ament/colcon。普通 Auto 源经 ACE 调度器与 AV、新 A2R 实际运行，共用受检 provider。SDK 代码和 ROS 依赖归 `auto-ros2`，语言仓维护协调计划与规范。

## 4. 需求分析与背景调查

依据[总览](../../specs/overview.md)、[已交 SDK](../../specs/ros2-sdk/project.md)、[Design 57](../../design/57-auto-ros2-sdk.md)及[端点设计](../../design/ros2/typed-endpoint-bindings.md) §3、§4.1、§5，对应[专项路线 §2](../../design/strategy/ros2-sdk-delivery-roadmap.md#2-阶段与正式计划) B3。设计语义基线为 `auto-lang@2a6016177e` 的子设计 §2–8。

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

以下为原定检查，实跑见 §9。T-01 在 SDK 新增 `tools/check-record-conversion`，提供 `python3 tools/check-record-conversion --case V-01` 至 `V-04` 与无筛选全组。T-02 至 T-04 各补对应案例。先冻结样本、校验值、截止、资源限制、对端命令与独立域。各例用实际构建或安装入口，校验所有子项，空选择、超时及被测进程非预期退出均判失败。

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

- [x] T-01（work，依赖 PLAN-1340 正式交付及实施指令）核 §4 身份并建立 `tools/check-record-conversion`。用 `tools/host/src/main.rs`、`crates/foreign-contract/src/resource.rs` 和两端实际消费者验证列表参数、返回及异常退出，核每块调用次数，按 §5 执行 V-01，记录 AC-01 的可重放证据。
- [x] T-02（work，依赖 T-01）扩展 `auto_ros2/schema.py` 与 `auto_ros2/endpoints.py` 生成递归构造器、默认值、常量和标量转换，复用实际 ROSIDL 定义，按 §5 执行 V-02，记录 AC-02 的可重放证据。
- [x] T-03（work，依赖 T-02）生成普通集合与嵌套变长字段的双向转换，检查偏移单调、末端长度、乘加溢出及路径诊断，按 §5 执行 V-03，记录 AC-03 的可重放证据。
- [x] T-04（work，依赖 T-03）扩展 `provider/runtime.rs` 读写暂存与失败回收，按 §5 执行 V-04，记录 AC-04 的可重放证据。
- [x] T-05（review，依赖 T-04 和冻结提交）独立核对 AC-05，按提交和 revision 留结论，具名遗漏记入 `docs/plans/KNOWN-DEBT-AND-RISKS.md`。
- [x] T-06（merge，依赖 T-05 通过及合入授权）核 AC-06，沉淀 §5 增量和 §9 摘要，逐仓 guard clean 后清理树与分支，核材料全路径并归档。

## 9. 复审记录

2026-12-13 · stage: merge · cleaned。归档 8349a5912f。逐项核查工作树、安装、探针、负控、日志与缓存输出，仅用登记的两个根。双仓 wt-guard clean 后移除两树和已合分支、空组。核无活动持有后移除本计划 WSL 缓存 37538 文件 9769055936 B，链接 8 个按链接本身处理。D 盘 scope 169 文件 749789847 B，guard clean 后整目录删除。无保留项。登记表已刷新。Windows 工作树内 target 39630 文件 15053639970 B，驱动 target 64 文件 7681466 B，两处 Python 缓存 9 文件 170240 B 随树移除。D 盘数含提前释放的传输副本和预制、实跑各三轮。

2026-12-13 · stage: merge · r1 · AC-06。SDK 落主 d4f52a2773f1fc4ca42af5cbd519fadd840f5525，语言落主 d3caa1d8fff8863d7def0e5db28dc732b31fb8ba。最后仅同步复审文档，四项等价 e364c85ae2→1f86eb1f0f、04b62b4519→aefd2170a4、c8969bf2fe→10c68c436d、0c1b0dc9e3→d3caa1d8ff。双树前后 guard clean，ff-only，SD-01 与工具交叉引用落主。[交付报告](../../reports/plan-1341.md)。1340 等待的全量仍由 1336 T-04 合并处理，未运行，覆盖点 3f9a9926f3 未变。

语言 48f387faa749689527f1670913737624b8030b0a → 0c1b0dc9e3b56a3b1d7e9fe3ca6bbca57817a9c4。SDK 84ca3fbf1bcfd8a916a85e78ae3adc894e4bd9d2 → d4f52a2773f1fc4ca42af5cbd519fadd840f5525。以下为两次同步主线后的实测。各项 exit 0，清理包含在执行内，未单独计时。

| 同一基线的命令 | 准备秒 | 发现秒 | 执行含清理秒 | 墙钟秒 |
|---|---|---|---|---|
| check-record-conversion 4/4 | 宿主 10.204，colcon 27.825，块探针 0.576，端口 3.432 | 0.159490 | V-01..04 为 0.294292、1.753787、5.346723、2.262150，两路并行 | 5.774 |
| check-typed-topics 4/4 | colcon 22.040，探针 3.341，反例 0.282，端口 2.502 | 0.042243 | 0.236459、0.800887、1.148917、0.254677 | 2.613 |
| check_interfaces.py 8/8 | 1.404 | 0.185515 | 3.905 | 4.164 |
| WSL rustc --test 桥接 2/2 | 0.214250 | 0.001336 | 0.113917、0.001425 | 分项计时 |

WSL 上述组排除 0。dev 宿主 SHA256 e4ffe15727f2e7a0e5641a307ee358c0956409b4aca678d0096b903007565358。Windows cargo t ace-a2x ace-rust-lowering 07:46:36、07:47:29 两次全机空闲，--prepare-only --debug-tools 归档 30.881248/1.548024s，worker 15.761115s，共 48.978690s。--run-prepared 输入 4888ef59fc85821f9de77ae138378a0c7cf7ea5aec2f943888a0faf470b09a01。 两组均通过，驱动选中及执行 680/680、4/4，排除 15/0，未执行 0，原生未选 12/3 不另加，子项核查有效，Windows 不含 Linux/WSL。发现 6.446949/0.366726s，执行含清理 219.548205/5.505345s，命令 232.750101s，最大并发 2。a2r_rich_foreign_bridge_compiles_and_executes_via_rustc 含新增事务断言 0.277035s，拒绝记录 0.006723s。

2026-12-13 · stage: review · r1 · review1341 独立复核 pass。07:48:24–07:48:45 +08:00，语言 48f387faa749689527f1670913737624b8030b0a..0c1b0dc9e3b56a3b1d7e9fe3ca6bbca57817a9c4，SDK d4f52a2773f1fc4ca42af5cbd519fadd840f5525。核四项等价、两树前后 clean，1349 的 native::service_object 与 API 路径匹配未接入本 SDK。AC-01..05、SD-01 继续通过。Ubuntu-22.04 域 91，三份宿主和双侧 SHA256 核验通过，dev 宿主 e4ffe15727f2e7a0e5641a307ee358c0956409b4aca678d0096b903007565358。同源 check-record-conversion 4/4，退出 0，排除 0，发现 0.176181s，V-01..04 含清理 0.294605/1.658410/5.433715/2.313159s，脚本 5.853029s，墙钟 5.884s，bad_offsets 0.11s，residency 0.12s。Windows 两组交合入者核定。

Windows 首次验证见下方历史结果。改基后在 07:36:29 和 07:40:36 检查到 1349 ace-native api（63672、26156），分别等至 07:38:52、07:42:24 空闲再启动。两次 cargo t ace-a2x ace-rust-lowering 都用 2 线程，先 --prepare-only --debug-tools，再 --run-prepared。清单源 838410bebb5bd624e5129e4f84a2c905954c0db9bdda1e6cad6454f24300bfcf。两个归档分别 60.725111、4.955096s，共用 worker 33.821764s，预制墙钟 100.361216s。 实测两组 680+4 通过，驱动排除 15+0，未执行 0，发现 7.850702/0.425894s，执行含清理 226.752059/5.791572s，整命令 242.034487s，rustc 桥接及拒绝记录 0.210143/0.007007s。期间 1349 合入，新增 service_object 没有 ROS 调用点，但改变构建依赖 ace-native。复核相对 48f387faa749689527f1670913737624b8030b0a 的二次改基，range-diff 四项 698db5eeb9→e364c85ae2、9e8f585b59→04b62b4519、e4b9c96b77→c8969bf2fe、a5e7b2a736→0c1b0dc9e3 全等，patch-id 相同。

2026-12-13 · stage: review · r1 · review1341 增量终审 pass。07:38:50–07:39:20 +08:00。语言改基 8fcf2c482be391a08c698ab71339a76195eaba31 → a5e7b2a736b8830ef1f26062bedd03938ea4b100。SDK 仍为 d4f52a2773f1fc4ca42af5cbd519fadd840f5525。四提交 range-diff 全等，Rust 源码、测试及规范与原补丁直接比对无差。两树首尾 clean，祖先关系与 diff --check 通过。核 1337 回复类型、分支尾值、移动检查，reply(n + 1) 仍为 i32，文本和列表所有权保持，Foreign ABI 与结构化错误未变，AC-01..05、SD-01 继续通过。

Ubuntu-22.04 Humble 回环 91，工作树和预制输入 SHA256 通过，dev、blocks、auto_records 三份 ros-host 同为 ec8b660a9f5adce82755d00d34665de267966650727aa13c8bb42cfe4288cb39。独立复跑 python3 tools/check-record-conversion 退出 0，4/4，排除 0，发现 0.213796s，V-01..04 含清理 0.294773/2.088913/5.554672/2.331515s，内部 6.042321s，墙钟 6.085s。bad_offsets 0.11s，residency 0.46s。两端的 17/18 字节反例均命中，各仅发送两条。复用主执行者本基线的原 Topic、CDR 及 rustc 集成结果。旧 Windows 结果只保留历史，新基线要求两组完整复验。

2026-12-13 · AC-06 补验。Ubuntu-22.04 从宿主 Cargo JSON 选同版本 ACE rlib，rustc --test crates/a2x-rust/tests/a2r_rich_foreign_bridge_1250.rs 预制 0.966774s，发现 0.003543s，独立 --exact 2/2，显式实际 rustc 运行及事务断言 0.114230s，拒绝记录 0.001488s，均退出 0。Windows 从 04:57:42 排队，1337 的预制、ace-av 多轮重放与 Forge 多个工作区连续运行，等待检查 05:18:59 和 06:09:20 到期续排。05:44:55 左右两个检出被外部移除，原因未确定。按原分支恢复后锁定，冻结提交相同，双树 clean，38 个输入与宿主 SHA256 均与复审一致。D 盘一度不足 0.1 GiB，提前释放已解包的 registry.tar 60,088,320 B，计入清理量。07:12:17 空闲后启动预制，等待 8075s，独立工作树，2 编译线程。 cargo t ace-a2x ace-rust-lowering --prepare-only --debug-tools 退出 0，清单源 814d744635a9318d0c89897d8dac8cd17bec97199fedd20fabb65586face648d，两个 nextest 归档 164.584492/121.779936s，互用 debug a2x-worker 84.605041s，墙钟 374.318193s。07:18:34 起再次排队，1337 在单独构建其 ace-av 对照（32980）。 随后 1349 的 ace-native api 也在预制。等待 766s，07:31:20.3983 空闲启动 --run-prepared，1349 于同秒 .6285 另启，独立树，实见本组并行 2 项。 首轮两组通过，测试命令 298.938660s，执行 675+4，驱动排除 15+0，未执行 0，发现 7.981637/0.658167s，执行含清理 282.907782/6.027918s，显式 rustc 事务及拒绝记录 0.806649/0.107995s。第一轮结束前主线 1337 合入 A2X 和推断变更，原基线证据仅留历史。对 8fcf2c482be391a08c698ab71339a76195eaba31 执行 rebase，前后 guard clean，range-diff 6863968274→698db5eeb9、a2765cd03a→9e8f585b59、7dccaecc89→e4b9c96b77、a5f5a87683→a5e7b2a736 全部等价，patch-id 相同。

新冻结语言 a5e7b2a736b8830ef1f26062bedd03938ea4b100，SDK d4f52a2773f1fc4ca42af5cbd519fadd840f5525。WSL 同命令刷新，全部 exit 0、排除 0，单项含清理，清理未单计。dev 宿主 22.890s，SHA256 ec8b660a9f5adce82755d00d34665de267966650727aa13c8bb42cfe4288cb39。记录 colcon 28.078s，块探针 0.643s，端口 3.015s，check-record-conversion 4/4，发现 0.167369s，V-01..04 0.294150/1.610271/5.415194/2.333895s，内部 5.845406s，墙钟 5.875s。桥接重制 0.264696s，发现 0.001384s，2/2，0.113924/0.001341s。String colcon 23.066s，探针 3.669s、反例 0.287s、端口 2.814s，check-typed-topics 4/4，发现 0.040274s，0.236457/0.782254/1.041821/0.263418s，墙钟 2.497s。CDR 预制 11.724s，check_interfaces.py 8/8，发现 0.174299s，执行 3.789s，墙钟 4.040s。

2026-12-13 · stage: review · r1 · final pass。review1341 第二轮 05:20:19–05:20:40 +08:00，语言 a5f5a87683b150d41770b3227e78d345ee57a400，SDK d4f52a2773f1fc4ca42af5cbd519fadd840f5525。首轮 AC-03/05、SD-01 关闭，独立复跑 4/4 墙钟 6.067s，含清理分项、证据、Windows 合入门详见[复审](../../reviews/plan-1341.md)。

2026-12-13 · stage: work · r1 · T-03/04 修复复验 pass。最终冻结语言 a5f5a87683b150d41770b3227e78d345ee57a400、SDK d4f52a2773f1fc4ca42af5cbd519fadd840f5525。文本列按字节超限统一 -34，错误含路径和上限，偏移结构错仍 -74。规范区分数值块与文本块。复验样本先因向拥有型列表传入借用形参而 A2R 编译 E0308（预制 27.833s），改用拥有型字符串，colcon 11.090s、端口 2.686s，V-03 1/1 发现 0.172746s 含清理 4.928676s 墙钟 5.242s，英文 17 和中文 18 字节均 -34，合法 16 字节原样返回，失败后余额 0，双端各仅发 2 条。整组 4/4，0 排除，发现 0.083052s，含清理 0.294949/1.589134/5.372583/2.033506s，墙钟 5.752s。ACE 代码及 CDR 输入同前，Windows 合入门排队不变。

2026-12-13 05:15:42–05:17:58 · stage: review · r1 · review1341 needs_fix。语言 7dccaecc89、SDK da7d6b6，双树 clean。独立实跑 4/4，无排除，发现 0.314938s，V-01..04 含清理 0.295159/2.091375/6.125612/2.039107s，墙钟 6.739s。发现 AC-03/05、SD-01 文本列越界分类，Batch.labels 17 ASCII 误报 -74，6 个水 UTF-8 18 字节报 -34。补路径诊断、双端边界与余额验证、文本读取块规范，重开 T-03..04。

2026-12-13 · stage: work · r1 · T-01..04 / AC-01..04 pass。双树及分支见 §8，冻结语言 7dccaecc89817f125769f9f9ad284af05344c7d8（基线 2653fdbddc），SDK da7d6b608a32543ba1ae2270009a57bb0dbf94a0（基线 84ca3fb）。SD-01 在接口规范和工具规范交叉引用。ACE 同步错误按既有 SDK 切片 ABI，未改 Foreign 合同。provider/runtime.rs 为固定 v1，v2 的等价落点为 provider/common.rs、typed.rs、columns.rs 和生成的 endpoints.rs。无绕行或缩样。合入责任门尚待 Windows cargo t ace-a2x ace-rust-lowering，因改动集中于 ace-a2x-rust 生成器、实际消费者为双端 SDK，未改 AV、绑定生成和外部 ABI。全机其他测试自 04:05 持续，04:57:42 起每 14s 检查，至 05:14 仍在排队，1337 预制 PID 7488→60808→62448→24464 和 Forge 43900 活跃。尚不算 PASS，禁止提前合入。Windows Linux/WSL 按裁定排除。批次沿用 1336 T-04 待执行。

T-04 / AC-04。WSL 91 域，SDK README 复合消息配方。共享账本预留加双线程部分写入达 64 MiB，下一笔 -34，未发出，撤销、读一列关闭与复用后 live=bytes=0。Blob.view 两角色拒绝。原生接收不经 CDR。旧显式 CDR 自独立 lab overlay，colcon 7.011s，cargo build --offline --locked --manifest-path tools/av/Cargo.toml 28.959s，python3 tools/check_interfaces.py 8/8，发现 0.276991s，运行含清理 3.977s，墙钟 4.340s。初期两组 rlib 同目录导致端口、取消预制失败，改为 Cargo JSON 锚定实际 host 产物。V-04 独测 0.314074s，首次四组 7.771s。扩展探针发现 MultiArray 内容含文本的记录数组投影超出借用面，且共享 List.remove 会改变调用者。修复为预检、倒序暂取、原序还回，再验证原列表。Float32/64、Int64、UInt64/32、Int16 六种 MultiArray 双角色 A2R 准入和 rustc 通过（非 DDS 验收）。v2 注册退出清理，双端 early 不显式关闭均返回 77。仅 v2 使用新宿主预算。加 early 后串行 9.541s，四例独立进程最多两路，保留各例和整组 10 秒检查。

最终 colcon auto_records 31.277s，prepare-record-ports 2.751s，prepare-foreign-blocks 0.602s，提取共享 host-artifacts.sh 后重制端口 3.129s，SHA 核验 Linux 同源副本 python3 tools/check-record-conversion 4/4，发现 0.093616s，V-01..04 含准备子进程及清理 0.294785/1.589868/5.258868/2.293860s，墙钟 5.659s，排除 0。另 1340 String 重新 update 锁，colcon 22.439s，端口与 Foreign 探针 3.833/3.462s，错误预制 0.265s，check-typed-topics 4/4，发现 0.076824s，含清理 0.237812/0.955308/1.063048/0.264298s，墙钟 2.731s。均 exit 0。最后语言 import 换行后 dev host 重建 4.832s，cmp 一致 SHA256 7d311b6831b263530a847fbaa87431ebaba938a1938ea95674154995cab60a55。SDK Rust 格式通过，语言按新增行比对 rustfmt，旧未格式化区不动。host 的 a2x-rust 三条既有未使用项为 module.rs fn_name / is_str_spelling 与 lower_coll.rs field_path_in，生成 Rust 的未用代码等分类由 application.compile_program 核，不冒充零警告。

T-03 / AC-03 PASS。V-03 首次 2.711534s AV 超出探针默认百万指令，后有对端等待 6.440063s 超时、8 MiB 和 64 MiB 深槽超限（一次 AV 异常退出出现段错误），以及等待另一后端导致 A2R 先超时。SDK 宿主设有界 16,777,216 步、64 MiB 槽、8 秒，ACE 及传输上限不改。提取父列表一次、长块循环展开、对端分别就绪即发。最终 colcon 27.704s，prepare-record-ports 0.783s，同源 SHA 核对副本 python3 tools/check-record-conversion --case V-03 1/1，发现 0.162795s，含清理 4.913612s、墙钟 5.216s。固定 1/3、有界 4、累计 13+65,524、错首/错尾/回退/整数溢出均拒绝，含路径；有效 2/3、UTF-8、三行含空行、累计 65,536 和空集双向逐值核，两端各仅发 2 条。

T-02 / AC-02 PASS。colcon record_interfaces 21.482s，auto_records 29.861s。python3 tools/check-record-conversion --case V-02 1/1，发现 0.240870s，含清理 0.677011s，墙钟 1.078s。域 91，ros2 run auto_records scalars_{av,a2r} 与原生 rclpy 各返 Envelope ×2、Twist ×1、Empty ×1，逐字段核原生默认值、常量 -300、i8/i16/i32/i64 MIN、u16/u32/u64 MAX、u8 254/255、bool、UTF-8、f32 -0 和 f64 NaN、±∞、-0，空消息无可见字段，余额 0。

T-01 / AC-01 PASS。ACE a2x-rust 独立修复同步 fallible result:i32。无 ROS shadow 中断最初 AV 过、A2R rustc E0308（裸 i32），首次修复错用带 ? 的调用仍 E0308，改由 PlainCall 保留外层 trap，内层区分 Ok(-74) 与 Err(-74)。WSL host dev 初建 165.496s，迭代 30.901/48.568s。bash tools/prepare-foreign-blocks 0.905s，python3 tools/check-record-conversion --case V-01 1/1，发现 0.034332s、含清理 0.355897s、墙钟 0.531s，两端每个长度各 2 次、失败不回写、重试后逐项相等，live=0。1340 正控原清单同源重建安装 81.898s，端口/错误/探针预制 1.352/3.309/3.286s，check-typed-topics 4/4，发现 0.120114s，含清理 0.238/0.983/1.125/0.270s、墙钟 2.873s。Windows 职责组待测。

2026-12-13 · T-01 冻结样本与上限见 §6。额外约定 i32[0] 为 MIN、[1] 为 MAX，余项 -i。各组初值 42，强制失败一次后重试，成功和失败各一次块调用，经过一次异步挂起再逐项核。Ubuntu-22.04 WSL，Humble Fast DDS 仅回环，普通工程 89 域、复合消息 91 域，两个构建线程，dev 预制，测试入口不编译、单例含清理上限 10s。前置 1340 主线 SDK 84ca3fb 与语言 6767f70a26，ros2-humble.v2，独立 review1340 pass，承接其未接入普通集合计量的工厂。

2026-12-13 · stage: work · r1 · 依序交付授权。前置 PLAN-1340 已审合入，SDK 基线 84ca3fbf1bcfd8a916a85e78ae3adc894e4bd9d2。开始 T-01。

2026-12-13 · stage: new · PLAN-1341 · revision: 1 · outcome: pass（建档）· next: work（待 PLAN-1340 正式交付及实施指令）。尚无实现、运行或独立复审结果。

## 10. 待澄清事项

已按 §9 实证关闭。建档时约定如下。

T-01 由 ACE owner 核 `List<i32>` 和嵌套列是否真能双向传块。缺通用能力时以无 ROS 对照补齐并复验，不能引入逐元素 FFI 或 CDR 中转。
