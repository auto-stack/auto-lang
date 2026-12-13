---
plan_id: PLAN-1345
status: executing
feature_name: ROS2 仓外自定义接口包与六角色验收
author: [Codex]
created_at: 2026-12-13
updated_at: 2026-12-13
plan_revision: 1
supersedes_spec_components: [docs/specs/ros2-sdk/ace-tooling-and-packaging.md, docs/specs/ros2-sdk/project.md]
new_spec_components: []
touched_goals: []
affects: [ros2-sdk]
current_step: 0
total_steps: 6
depends_on: [PLAN-1344]
---

# [PLAN-1345] ROS2 仓外自定义接口包与六角色验收

## 0. 变更摘要

2026-12-13 r1，用户按 Design 57 子设计要求建计划。已获顺序交付授权，执行中 0/6。前置 PLAN-1344，交付给 PLAN-1018。本计划负责冻结后新包的可复现接入与六角色验收。

## 1. 目标

证明应用作者能独立接入新接口，双端对六种角色全部互通。交给 1018 的是已验证的公共 SDK、复现说明和限制清单。

## 2. 架构方案

冻结产品与验收工具 → 在仓外创建首次出现的接口包 → colcon 安装 overlay → 应用选型和普通 Auto 源码 → 冷构建、搬迁、独立原生对端 → 版本变化与重建。

先固定 SDK、ACE 产品源码、生成器、依赖和试验工具身份，再确定包名和结构。冻结后只允许新增外部接口、应用与独立对端输入。若需修产品，退回对应 owner，重新冻结并另取未见样本。官方教程、GUI、实板均另验。

## 3. 技术栈

Ubuntu 22.04 x86_64 glibc、Humble、rmw_fastrtps_cpp、ros-env 0.3.0、rclrs 0.8.0、ament/colcon。普通 Auto 源经 ACE 调度器与 AV、新 A2R 实际运行，共用受检 provider。SDK 代码和 ROS 依赖归 `auto-ros2`，语言仓维护协调计划与规范。

## 4. 需求分析与背景调查

依据[总览](../specs/overview.md)、[已交 SDK](../specs/ros2-sdk/project.md)、[Design 57](../design/57-auto-ros2-sdk.md)及[端点设计](../design/ros2/typed-endpoint-bindings.md) §6–§8，对应[专项路线 §2](../design/strategy/ros2-sdk-delivery-roadmap.md#2-阶段与正式计划) B7。设计语义基线为 `auto-lang@2a6016177e` 的子设计 §2–8。

核查 `auto-ros2@742ac11`。`fixtures/auto_lab`、`tools/check-installed` 与 `tests/admission.py` 可验证既有安装及负控，但夹具类型在 SDK 编写时已知。需要冻结交付后由外部消费者首次定义接口。

PLAN-1344 已审交付归档。执行前核其独立复审、落主提交、SDK 与 ABI 版本，并在 PLAN-1344 实际产物上复现正控。本组新增路径在对应计划交付前均为拟议，已有路径相对 SDK 根，`crates/` 相对语言仓。执行时按两仓 AGENTS 核共同计划、写入范围和专用 Linux 环境，使用隔离回环。用户另准 1339–1345 使用 Ubuntu-22.04 WSL 专项，两个构建线程，可与 Windows 任务并行。/home/visus/.cache/auto-ros2-1345 登记为合入即删的临时缓存。

## 5. 详细设计

下表依次对应 T-01 至 T-04。各阶段的产物必须进入下一阶段的真实消费者。业务代码不填数字种类、字段索引或 ABI。禁止按样例特判、静默降级至旧入口及将默认数据冒充成功。

| 责任 | 路径及实现约束 |
|---|---|
| 独立性 | 新增 SDK 侧 `tools/check-external-bindings` 和使用说明，先验收其错误传播，冻结工具与产品，登记输入生成规则和冷环境 |
| 可重建 | 在登记的材料目录新建接口包及 ament 应用。只通过公开工程入口构建，搬迁至另一前缀运行 |
| 六角色互通 | 用外部 rclpy 或 C++ 进程逐向验证 SDK，保存逐角色逐后端结果和例外 |
| 漂移与复现 | 按公开教程修改依赖消息及角色并重建，核对旧安装、混装拒绝和兼容入口。交接 SDK 能力表 |

合入时更新 Design 57 §2/§10 和专项路线 B7 的实交边界，绑定提交与未测项。保留官方示例、业务和发行的独立验收。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | docs/specs/ros2-sdk/ace-tooling-and-packaging.md | 从固定安装样例扩展到新包接入步骤、兼容边界与明确拒绝项 | 独立消费者证据，供 1018 | AC-01、AC-02、AC-03、AC-04 |
| SD-02 | modify | docs/specs/ros2-sdk/project.md | 补充公共生成入口、支持范围及官方示例尚待独立验证的边界 | 独立消费者证据，供 1018 | AC-02、AC-03、AC-04 |

## 6. 测试设计

以下均未执行。T-01 在 SDK 新增 `tools/check-external-bindings`，提供 `python3 tools/check-external-bindings --case V-01` 至 `V-04` 与无筛选全组。T-01 冻结前备齐四个通用入口，之后只提供仓外样本。先冻结样本、校验值、截止、资源限制、对端命令与独立域。各例用实际构建或安装入口，校验所有子项，空选择、超时及被测进程非预期退出均判失败。

| 用例 | 输入和对照 | 必须观察到的结果 |
|---|---|---|
| V-01 | 列出 SDK、ACE、生成器与 runner 摘要和锁。先试空选择、缺原生对端、子进程失败，再记录冻结点 | 负控不得成功。冻结时无目标包、无样本名称分支，无额外手写 Rust、ABI 或预生成应用绑定 |
| V-02 | 含嵌套、默认值、常量、定长数组、有界字符串的消息，返回文本与记录的服务，序列反馈与非整数结果的动作。无 lab、无 SDK 源路径运行 | 从空缓存生成并安装，旧构建目录不可用时仍可运行。记录包的完整声明、版本、种子及摘要，SDK、ACE 产品和工具摘要未变 |
| V-03 | Auto 发布与订阅，Service 和 Action 各自作为客户端及服务端。比较边界文本、全部嵌套字段、乱序回复、反馈序列、拒绝和取消 | 六种角色在两个后端的 12 项结果全部有独立读回和退出证据，错误无误投、无重复终态。任一缺测均保留缺口 |
| V-04 | 不更新锁直接换传递声明、移除角色、交换 provider、遮蔽类型支持。显式更新后重建，再跑旧 v1 和全新工程 | 旧锁拒绝且不被改写，坏包在节点创建前失败。隔离前缀中旧安装仍能运行，重建后新增字段实际双向读回，源码无产品改动 |

按 SDK README 准备旧版对照，定向入口 `python3 tools/check-installed --case runtime`。新应用使用 `colcon --log-base "$A/log" build --paths "$A/app" --build-base "$A/build" --install-base "$A/install"`，加载安装前缀后分别 `ros2 run "$PKG" "${APP}_av"` 和 `ros2 run "$PKG" "${APP}_a2r"`。A 指登记范围内的独立案例目录。原生对端在独立进程，记录值、事件顺序、错误发生阶段、发送计数、资源峰值和最终余额。安装环境核依赖与源码隔离，不能只看父进程退出码。

work 跑定向反例和受影响完整组，review 核证据并独立复验关键反例，merge 在冻结提交核受影响并集。仅改 SDK 使用 SDK 入口。若涉及 ACE 通用缺口，先交无 ROS 的最小反例给对应 owner，确认独立修复范围后按触面选择 `cargo t auto-bindgen ace-foreign-contract ace-abi`、`cargo t ace-source ace-host ace-runtime ace-av ace-a2x ace-rust-lowering` 中的完整职责组与实际消费者。Windows 排除 Linux/WSL。批量 `cargo t all` 按到期规则另核。记录准备、发现、执行、清理和总耗时、列出/运行/排除数、首次失败及重放。

## 7. 验收标准

- AC-01（work）独立性须满足 V-01。负控不得成功。冻结时无目标包、无样本名称分支，无额外手写 Rust、ABI 或预生成应用绑定。
- AC-02（work）可重建须满足 V-02。从空缓存生成并安装，旧构建目录不可用时仍可运行。记录包的完整声明、版本、种子及摘要，SDK、ACE 产品和工具摘要未变。
- AC-03（work）六角色互通须满足 V-03。六种角色在两个后端的 12 项结果全部有独立读回和退出证据，错误无误投、无重复终态。任一缺测均保留缺口。
- AC-04（work）漂移与复现须满足 V-04。旧锁拒绝且不被改写，坏包在节点创建前失败。隔离前缀中旧安装仍能运行，重建后新增字段实际双向读回，源码无产品改动。
- AC-05（review）独立追踪实际输入至最终消费者，复查 AC-01 至 AC-04 与所有 SD。确认反例能识别错误实现，未执行项、绕行、告警、格式及遗留风险均有结论。
- AC-06（merge）同源合入、规范落点、验证摘要与下游交接一致，登记路径、缓存和临时树全部对账。

## 8. 执行步骤

采用桌面实施树 `C:/Users/zhaop/.codex/worktrees/lang-1345/auto-lang` 与同组 `auto-ros2`，分支 `codex/plan-1345-dev`，每仓一棵树，禁止链接。材料、外部消费者、临时安装和外置缓存登记在 `D:/autostack/plan-artifacts/plan-1345/`。有任务跟踪器时按下列 ID 登记依赖和结果。

- [ ] T-01（work，依赖 PLAN-1344 正式交付及实施指令）核 §4 身份。新增 SDK 侧 `tools/check-external-bindings` 和使用说明，先验收其错误传播，冻结工具与产品，登记输入生成规则和冷环境，按 §5 执行 V-01，记录 AC-01 的可重放证据。
- [ ] T-02（work，依赖 T-01）在登记的材料目录新建接口包及 ament 应用，按 §5 执行 V-02，记录 AC-02 的可重放证据。
- [ ] T-03（work，依赖 T-02）用外部 rclpy 或 C++ 进程逐向验证 SDK，保存逐角色逐后端结果和例外，按 §5 执行 V-03，记录 AC-03 的可重放证据。
- [ ] T-04（work，依赖 T-03）按公开教程修改依赖消息及角色并重建，核对旧安装、混装拒绝和兼容入口，按 §5 执行 V-04，记录 AC-04 的可重放证据。
- [ ] T-05（review，依赖 T-04 和冻结提交）独立核对 AC-05，按提交和 revision 留结论，具名遗漏记入 `docs/plans/KNOWN-DEBT-AND-RISKS.md`。
- [ ] T-06（merge，依赖 T-05 通过及合入授权）核 AC-06，沉淀 §5 增量和 §9 摘要，逐仓 guard clean 后清理树与分支，核材料全路径并归档。

## 9. 复审记录

2026-12-13 · stage: work · r1 · 依序交付授权。前置 PLAN-1344 已审合入，SDK 基线 e9c8294058b5a47ae15d4ed931acff47e293050e。开始 T-01。

2026-12-13 · stage: new · PLAN-1345 · revision: 1 · outcome: pass（建档）· next: work（待 PLAN-1344 正式交付及实施指令）。尚无实现、运行或独立复审结果。

## 10. 待澄清事项

验收 owner 在 T-01 设计可复现的样本种子选择规则，记录冻结前不含被测包的证据。独立复审核创建顺序、模板来源、实际文件差异与第三方对端，禁止在产品中提前适配该包。
