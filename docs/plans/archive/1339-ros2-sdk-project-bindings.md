---
plan_id: PLAN-1339
status: archived
feature_name: ROS2 工程选型、接口锁与双端构建
author: [Codex]
created_at: 2026-12-13
updated_at: 2026-12-13
plan_revision: 1
supersedes_spec_components: [docs/specs/ros2-sdk/interfaces-and-type-support.md, docs/specs/ros2-sdk/ace-tooling-and-packaging.md]
new_spec_components: []
touched_goals: []
affects: [ros2-sdk]
current_step: 6
total_steps: 6
depends_on: [PLAN-1010]
---

# [PLAN-1339] ROS2 工程选型、接口锁与双端构建

## 0. 变更摘要

2026-12-13 r1，用户按 Design 57 子设计要求建计划。已获顺序交付授权，已归档，6/6。前置 PLAN-1010，交付给 PLAN-1340。本计划负责工程锁、按角色生成与可搬迁构建。

## 1. 目标

给 ament 工程一条可重建的生成路径。同一包共用一份 provider，同一类型闭包的不同角色组合有不同身份。

## 2. 架构方案

`package.xml` 与 `ros2.bindings.json` → `resolve` → 工程锁和稳定角色表 → 组合 provider → `ros-host shim` → `runtime.json` → `apps.json`。新增生成物和版本同目录封存。

选型清单版本独立于运行时 ABI。新运行时锁和操作合同必须与 ros2-humble.v1 分开。区分可解析、可实例化和已开放的操作。此阶段用仅启用 String 的原生工厂和普通 Auto 节点开关验证构建。暂未实现的业务操作在源码或生成阶段明确拒绝，实际收发归 1340。旧 `auto_lab` 继续按 v1 构建，失败不得切回旧入口。

## 3. 技术栈

Ubuntu 22.04 x86_64 glibc、Humble、rmw_fastrtps_cpp、ros-env 0.3.0、rclrs 0.8.0、ament/colcon。普通 Auto 源经 ACE 调度器与 AV、新 A2R 实际运行，共用受检 provider。SDK 代码和 ROS 依赖归 `auto-ros2`，语言仓维护协调计划与规范。

## 4. 需求分析与背景调查

依据[总览](../../specs/overview.md)、[已交 SDK](../../specs/ros2-sdk/project.md)、[Design 57](../../design/57-auto-ros2-sdk.md)及[端点设计](../../design/ros2/typed-endpoint-bindings.md) §2、§3、§6，对应[专项路线 §2](../../design/strategy/ros2-sdk-delivery-roadmap.md#2-阶段与正式计划) B1。设计语义基线为 `auto-lang@2a6016177e` 的子设计 §2–8。

核查 `auto-ros2@742ac11`。`auto_ros2/schema.py` 的 `resolve` 取根集合，`generate` 只写数据定义。`tools/build-runtime` 复制固定 provider，`tools/AutoRos2.cmake` 的 `auto_ros2_applications` 接收预建运行时。`tests/admission.py` 已覆盖部分漂移，尚无角色或项目锁。

1007–1010 已归档。T-01 从 1010 的已审工具入口开始，核实际 SDK 与语言仓提交。本组新增路径在对应计划交付前均为拟议，已有路径相对 SDK 根，`crates/` 相对语言仓。执行时按两仓 AGENTS 核共同计划、写入范围和专用 Linux 环境，使用隔离回环。2026-12-13 用户另行批准 1339–1345 在 WSL Ubuntu-22.04 独立验证，限两个构建线程，可与 Windows 任务并行。每计划 WSL 临时缓存合入即删，本项 /home/visus/.cache/auto-ros2-1339。

## 5. 详细设计

下表依次对应 T-01 至 T-04。各阶段的产物必须进入下一阶段的真实消费者。业务代码不填数字种类、字段索引或 ABI。禁止按样例特判、静默降级至旧入口及将默认数据冒充成功。

| 责任 | 路径及实现约束 |
|---|---|
| 清单解析 | 在拟新增 `auto_ros2/endpoints.py` 定义 version=1 的选型清单，按设计 §2 解析三类根及六种角色，核直接依赖、标识符、保留名、规范排序和冲突位置 |
| 锁与生成 | 复用 `schema.resolve`，生成 `ros2.bindings.lock` 与 `endpoints.json`、`endpoints.at`、`endpoints.rs`，提供显式初建和差异更新。按根和角色稳定排序，隔离 overlay 与原生 Rust 缓存 |
| 独立构建 | 在 `provider/runtime.rs` 提取公共节点与生成工厂，将 `src/frame.rs`、`src/native.rs` 的传感器专用代码和 lab 分支隔离。接入 `tools/build-runtime`、`tools/AutoRos2.cmake` 与 `auto_ros2/application.py` |
| 安装准入 | 扩展 `application.py` 的 `seal/verify/build` 和 `tests/admission.py`，核新版本、工具链、生成物、共享库、RMW 与应用关联。完成目录发布失败的回滚验证 |

合入时更新 Design 57 §2/§10 和专项路线 B1 的实交边界，绑定提交与未测项。保留官方示例、业务和发行的独立验收。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | docs/specs/ros2-sdk/interfaces-and-type-support.md | 数据闭包增加独立的根、角色、别名和显式更新锁 | 无 lab 的最小工程和独立构建身份 | AC-01、AC-02 |
| SD-02 | modify | docs/specs/ros2-sdk/ace-tooling-and-packaging.md | 固定预建入口增加按包组合、版本化封存及回滚，新旧入口隔离 | 无 lab 的最小工程和独立构建身份 | AC-03、AC-04 |

## 6. 测试设计

以下为原定检查，实跑见 §9。T-01 在 SDK 新增 `tools/check-project-bindings`，提供 `python3 tools/check-project-bindings --case V-01` 至 `V-04` 与无筛选全组。T-02 至 T-04 各补对应案例。先冻结样本、校验值、截止、资源限制、对端命令与独立域。各例用实际构建或安装入口，校验所有子项，空选择、超时及被测进程非预期退出均判失败。

| 用例 | 输入和对照 | 必须观察到的结果 |
|---|---|---|
| V-01 | 重排和空白、同名两种 Fibonacci、只选 Twist 发布。再投重复 JSON 键、缺依赖、空角色、错种类、名称冲突 | 前两次语义摘要不变，Vector3 只有数据声明。逐个坏输入指出位置与全名，无半成品 |
| V-02 | 更换 Vector3，删减角色，换别名，交换两个同名包的 overlay 顺序，旧锁复建后再显式更新 | Twist 依赖失效而独立 AddTwoInts 类型身份不变。只改角色改变操作映射。普通复建拒绝漂移且锁字节不变，更新展示差异，冷暖结果一致 |
| V-03 | 无 lab 的 String 工程按 colcon 构建，两个普通 Auto 程序经同一 provider 在搬迁前后分别开关节点。另跑原版 auto_lab | Rust 工厂确实实例化，双端图中可见并退出，安装运行不读源码、不调用 Cargo。旧版命令可用，未交操作不冒成功 |
| V-04 | 换入另一套同闭包异角色共享库，删除生成物，遮蔽 Fast DDS 类型支持，注入构建或发布失败 | 混装在节点创建前拒绝。旧目录逐项摘要不变且可再次运行，残留目录有去向，纯搬迁成功 |

按 SDK README 准备旧版对照，定向入口 `python3 tools/check-installed --case overlay`。新应用使用 `colcon --log-base "$A/log" build --paths "$A/app" --build-base "$A/build" --install-base "$A/install"`，加载安装前缀后分别 `ros2 run "$PKG" "${APP}_av"` 和 `ros2 run "$PKG" "${APP}_a2r"`。A 指登记范围内的独立案例目录。原生对端在独立进程，记录值、事件顺序、错误发生阶段、发送计数、资源峰值和最终余额。安装环境核依赖与源码隔离，不能只看父进程退出码。

work 跑定向反例和受影响完整组，review 核证据并独立复验关键反例，merge 在冻结提交核受影响并集。仅改 SDK 使用 SDK 入口。若涉及 ACE 通用缺口，先交无 ROS 的最小反例给对应 owner，确认独立修复范围后按触面选择 `cargo t auto-bindgen ace-foreign-contract ace-abi`、`cargo t ace-source ace-host ace-runtime ace-av ace-a2x ace-rust-lowering` 中的完整职责组与实际消费者。Windows 排除 Linux/WSL。批量 `cargo t all` 按到期规则另核。记录准备、发现、执行、清理和总耗时、列出/运行/排除数、首次失败及重放。

## 7. 验收标准

- AC-01（work）清单解析须满足 V-01。前两次语义摘要不变，Vector3 只有数据声明。逐个坏输入指出位置与全名，无半成品。
- AC-02（work）锁与生成须满足 V-02。Twist 依赖失效而独立 AddTwoInts 类型身份不变。只改角色改变操作映射。普通复建拒绝漂移且锁字节不变，更新展示差异，冷暖结果一致。
- AC-03（work）独立构建须满足 V-03。Rust 工厂确实实例化，双端图中可见并退出，安装运行不读源码、不调用 Cargo。旧版命令可用，未交操作不冒成功。
- AC-04（work）安装准入须满足 V-04。混装在节点创建前拒绝。旧目录逐项摘要不变且可再次运行，残留目录有去向，纯搬迁成功。
- AC-05（review）独立追踪实际输入至最终消费者，复查 AC-01 至 AC-04 与所有 SD。确认反例能识别错误实现，未执行项、绕行、告警、格式及遗留风险均有结论。
- AC-06（merge）同源合入、规范落点、验证摘要与下游交接一致，登记路径、缓存和临时树全部对账。

## 8. 执行步骤

采用桌面实施树 `C:/Users/zhaop/.codex/worktrees/lang-1339/auto-lang` 与同组 `auto-ros2`，分支 `codex/plan-1339-dev`，每仓一棵树，禁止链接。材料、外部消费者、临时安装和外置缓存登记在 `D:/autostack/plan-artifacts/plan-1339/`。有任务跟踪器时按下列 ID 登记依赖和结果。

- [x] T-01（work，依赖 PLAN-1010 正式交付及实施指令）核 §4 身份并建立 `tools/check-project-bindings`。在拟新增 `auto_ros2/endpoints.py` 定义 version=1 的选型清单，按设计 §2 解析三类根及六种角色，核直接依赖、标识符、保留名、规范排序和冲突位置，按 §5 执行 V-01，记录 AC-01 的可重放证据。
- [x] T-02（work，依赖 T-01）复用 `schema.resolve`，生成 `ros2.bindings.lock` 与 `endpoints.json`、`endpoints.at`、`endpoints.rs`，提供显式初建和差异更新，按 §5 执行 V-02，记录 AC-02 的可重放证据。
- [x] T-03（work，依赖 T-02）在 `provider/runtime.rs` 提取公共节点与生成工厂，将 `src/frame.rs`、`src/native.rs` 的传感器专用代码和 lab 分支隔离，按 §5 执行 V-03，记录 AC-03 的可重放证据。
- [x] T-04（work，依赖 T-03）扩展 `application.py` 的 `seal/verify/build` 和 `tests/admission.py`，核新版本、工具链、生成物、共享库、RMW 与应用关联，按 §5 执行 V-04，记录 AC-04 的可重放证据。
- [x] T-05（review，依赖 T-04 和冻结提交）独立核对 AC-05，按提交和 revision 留结论，具名遗漏记入 `docs/plans/KNOWN-DEBT-AND-RISKS.md`。
- [x] T-06（merge，依赖 T-05 通过及合入授权）核 AC-06，沉淀 §5 增量和 §9 摘要，逐仓 guard clean 后清理树与分支，核材料全路径并归档。

## 9. 复审记录

2026-12-13 · stage: merge · outcome: pass · archived 8b4ae90f06。受验规范与落主逐字节一致。双树 guard clean，无未合入内容，双分支、树与空组均已移除。核无活动使用者。Ubuntu-22.04 /home/visus/.cache/auto-ros2-1339 下含 Cargo、target、临时项目、两套 provider、原版包、预制安装、构建和临时日志，共 30709 文件、6529901918 逻辑字节、8 个内部链接，按不跟随链接方式清除。D:/autostack/plan-artifacts/plan-1339 内 registry.tar 与日志 14 文件、539361491 字节，guard clean 后清除。无第二输出目录或持有。批量回归仍按 1336 T-04 记录。

2026-12-13 · stage: merge · landed，T-06 [✅ 已完成]。SDK e864f56，语言规范 6cfee4e7ca。两仓 ff-only、核同源，语言基面只承接同期文档，range-diff 等价。SDK 受验 4+23 全组复用，语言树无编译触面。批量窗口 3f9a9926f3 后含 1010 等既有触发项，同批待 1336 T-04，未推进覆盖点。材料对账如下。[报告](../../reports/plan-1339.md)。

2026-12-13 · stage: review · final · r1 · pass。独立 review1339 核 e864f56 / 9e2178b6e1，修复 1 定向 2/2，R1/R2 关闭，T-05 [✅ 已完成]。AC-01..05、SD-01/02 通过。[正式复审](../../reviews/plan-1339.md)。下一项 T-06。

2026-12-13 · stage: work · repair 1 · outcome: pass · next: 复审。SDK e864f56743c4fc6ad8bf0e82ca9724d2bcb36d34，语言规范 9e2178b6e17d7e27b6e5b774c5df5d6284843e12。T-01、04 [✅ 已完成]。按关键字表拒绝别名并标 $.interfaces[i].as。CMake 调用 application.install 在目标前缀暂存，先换运行时再逐项提交启动程序，失败回滚。V-04 真实候选换入后对首个 AV 命令注入失败，核原件逐项摘要、恢复后执行及再次成功安装时只删已退役命令。V-01 定向 0.538275s，V-04 定向 4.943966s，均通过。旧版 23/23，准备 12.620s + 32.894s，发现 0.013859s，驱动含清理 64.039905s，墙钟 64.319s。两新安装预制 41.046s / 40.350s。回环 89 重跑 tools/check-project-bindings 4/4 排除 0，发现 0.002809s，V-01..04 分别 0.356656/0.404894/4.731506/2.308589s（含清理），驱动 7.804658s，命令 8.287s。无重编，准备均独立完成。Windows 并行获准，WSL 无竞争等待。运行锁 fbe44545c34d67f6dd8eb004a706928d4d257ed1def26b0a8ed3e1c9207f3132 与 309d4c5662e7d55ad87b746ac4c28e6522e0f7910da391cb1738eeaa3046f23d，v1 e30c4c25。均为同组 Linux dev 构建，范围与前次相同。

2026-12-13 · stage: review · final · r1 · needs_fix。review1339 核 f5c97d0 / 5d6cad73d8，AC-02/03 通过，T-01/04 重开。R1 保留词不全，声明名冲突缺 JSON 位置。R2 构建暂存回滚无法覆盖真实 CMake 安装。复跑回环 96，首次四项绿 7.644469s 但外围 CR 退出 127，修正输入后 4/4 退出 0，发现 0.002023s，含清理各 0.250511/0.846975/6.158826/2.296068s，总 9.554672s。进入修复 1。

2026-12-13 · stage: work · r1 · outcome: pass · next: 独立复审。语言 fdb4b425c0 → 5d6cad73d8fa4b7148d97d43ce13fe749bd04f73（仅两份规范），SDK 742ac11 → f5c97d09337c1a9eb3df00ff5145e340083ea0eb。T-01..04 [✅ 已完成]，对应 AC-01..04、SD-01/02。主检出计划为唯一进度来源。SDK 新增入口按 README 准备 small（publisher）和 other（同型再加 subscription），安装前缀分别用 PROJECT_INSTALL、OTHER_INSTALL。首个 host 缺环境变量先 source ~/.cargo/env，WSL 仅离线 dev，AMD64 glibc。第一次构建的 Make jobserver 和 v2 未使用字段告警已修复，最终无 SDK 告警。ACE 上游原有九包告警（3/1/26/6/1/1/3/14/8）未改。两仓 git diff --check、Rust 格式通过。

| 入口 | 结果 | 准备 | 发现 | 运行及清理 | 命令总时长 |
|---|---|---|---|---|---|
| cargo build --locked --offline --manifest-path tools/host/Cargo.toml，lab_interfaces colcon | 各 1 成功 | 88.087s / 33.428s | 不适用 | 构建单列 | 各同准备 |
| python3 tools/check-project-bindings | 4/4，排除 0 | 两套最终 colcon 预制 34.711s / 32.056s，热生成 0.495s | 0.001337s | V-01 根及冲突 0.199506s，V-02 锁与 overlay 0.512414s，V-03 两程序双端迁移前后原生发现和消失 4.546812s，V-04 混装、遮蔽、回滚重启 1.751151s，清理已含 | 7.311s，四项及包装均小于 10s |
| python3 tools/check-installed --domain 90 | 23/23，排除 0 | 最终 v1 provider 6.385s，auto_lab colcon 7.792s | 0.009761s | 驱动含发现和清理 29.342846s（未单测清理），最慢 bag-av 2.7603s | 29.387s |

初次生成 small 30.198s，首轮成对预制 29.488/27.705s，旧版 21.599/9.332s，独立 overlay、matrix-av、matrix-a2r 0.962/2.203/2.170s 均通过。修复前再预制 43.957/36.679s。原首次 V-04 失败见下，修复后原输入重放通过。两安装对应运行锁 1a36625a444c1abe5b3057880f2162b9ec7f393735acdf079f40c8f88829f103 和 6be181f41f9d8cc6c23452308ab78f0305f652f67a7b8e316b4015b4ba0809e8，热生成 7+7 个文件逐字节一致，映射 9bbbcfc6 与 70cb0d4f 不同。旧工程锁 7cfa958d。仅 SDK 及规范变更，无 Windows 语言职责组。暂存材料与 WSL 缓存留待 merge。

2026-12-13 · stage: work · T-01/T-02 [✅ 已完成]。基线语言 fdb4b425c0、SDK 742ac11。WSL Ubuntu-22.04，Humble，rustc 1.97.1，离线 dev，2 构建线程，回环 domain 89/90。Windows 正有其他 cargo-nextest，用户批准并行，WSL 预检无其他构建，等待 0。/home/visus/.cache/auto-ros2-1339 已登记，D 盘计划目录另含 registry.tar。检查 ros-env 0.3.0 的 build.rs，按前缀首个 Rust Cargo.toml 选择，与 ament 源和 IDL 核对，记录隐式 Rust 包。`tools/check-project-bindings` 首次分例 V-01 0.386092s、V-02 0.741539s，V-03 5.805659s。首次四项合跑 V-04 在 0.472286s 发现 std_msgs 的 Fast DDS 库被遮蔽仍尝试 exec。根因是旧列表只取 generator_c，String 只直连 typesupport_c。改取 schema 闭包与两类直接库并集。未交业务操作维持明确拒绝。正式证据待冻结。

2026-12-13 · stage: work · r1，用户要求依序完成 1339–1345。1010 已归档，SDK 742ac11 与复审收据一致。同组双树由 Codex 实施，材料目录已登记，独立回环。T-01 起步。

2026-12-13 · stage: new · PLAN-1339 · revision: 1 · outcome: pass（建档）· next: work（待实施指令）。尚无实现、运行或独立复审结果。

## 10. 待澄清事项

已关闭。SDK 工具 owner 在 T-01 核 `ros-env` 实际来源及隐式基础包，记录必要 Rust 接口和动态库。T-03 以无 lab 覆盖层的干净构建关闭，缺包时报告精确来源。
