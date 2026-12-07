# Auto v0.6 Roadmap · 快速发布

v0.6 按 **1–2 个月**的快速发布周期开列范围。本版集中交付四条主线，并于2026-11-12追加面向实际工作的Auto ROS2 SDK专项；具体发布日期随交付与联合验收确定，不据此推导已核定工期。

<a id="5-linux-发行版与-rqhost"></a>

## 从版本目标进入路线

| 路线 | 本版目标 | 继续阅读 |
|---|---|---|
| 1. 项目拆分与重构 | 完成 M1 的仓库与构建边界收口，验收真实产品的构建和交付。 | [收口战略](design/strategy/modularization-and-refactoring-strategy.md) · [路线进度与下一批](plans/reports/v06-extraction-execution-roadmap.md) · [试读：从 1001 的调试策略研究到 1003 的生产切换](plans/reports/v06-extraction-execution-roadmap.md#生成工程的调试策略) |
| 2. ACE（M1、M2） | M1 引擎基础已交付。M2 已于 2026-12-07 在 Windows 生产范围签章，完成产品接管、发行切换及旧链退役。 | [M1 实施路线](design/strategy/ace-implementation-handoff.md) · [M2 签章与后续](design/strategy/ace-m2-delivery-roadmap.md#ace-m2-delivered-and-next) |
| 3. AGE（M1、M2） | AGE M2 联合验收已于 2026-12-06 归档，覆盖 AGE 语法、ACE 接入、2D/3D 增强以及与实际应用和桌面 UI 的融合。 | [AGE 两阶段路线](../../auto-ui/docs/design/autographics/age-three-milestones-and-ace-m2.md) · [AG-031 验收](../../age-examples/docs/plans/archived/031-age-m2-joint-acceptance-and-signoff.md) |
| 4. Linux 发行版与 App 强化 | 交付 Linux 发行版，完善 AutoOS 应用的实际使用能力。版本所含发行范围、应用清单与验收场景由本路线核定。 | [发行版仓库路线](https://github.com/auto-stack/auto-os-distro/blob/main/ROADMAP.md) · [App 基础能力盘点](../../auto-os/docs/research/apps/basic-capability-audit-20261029.md) · [应用强化与 Linux 移植分期](../../auto-os/docs/research/apps/linux-mvp-priorities.md) |

追加专项：**Auto ROS2 SDK** 以实际工作可用为v0.6目标，交付类型生成、Topic/Service/Action、参数/QoS/时间与资源、AV开发/A2R发布、ROS工程工具、真实任务＋AutoUI控制台、Autonix安装运行和质量验收。见[专项设计与12项必做矩阵](design/57-auto-ros2-sdk.md)、[R0–R5与官方示例首组路线](design/strategy/ros2-sdk-delivery-roadmap.md)。本次新增[1018官方基础示例](plans/1018-ros2-sdk-official-examples-conformance.md)→[1019 turtlesim综合教程](plans/1019-ros2-sdk-turtlesim-tutorial-and-interoperability.md)→1011传感器工作流的规划顺序；复用1007原生预验证，正式示例只走公共SDK并验AV/A2R。官方示例输入可由1007具名切片正式交接，设备/最终预算与发行合同仍保留；本轮只规划，不运行新例子/GUI，不改M1合同或当前不合并限制。核心SDK按ACE接口切片推进，AGE增强不作为核心前置，Linux集成按NixOS＋COSMIC实际合同验收。

## 联合里程碑与正式发布

- **v0.6-M1** 汇合拆分与重构 M1、ACE M1 与 AGE M1。拆分路线 1006/989/1015 已归档，本地已有 `v0.6-ACE-M1`、`v0.6-AGE-M1` 两个独立标签。联合标签按最终跨仓清单和适用回归证据核定。013 静态生成 AddTodo 按原裁定进入 M2 补证。[M1 收口记录](plans/reports/split-refactor-m1-closeout-2026-11-12.md)
- **正式 v0.6** 汇合已签章的 ACE M2、已验收的 AGE M2、Linux 发行版与 App 强化，以及 ROS2 SDK 的交付结果。最后冻结同版跨仓候选并联合验收。

<a id="v06-joint-acceptance"></a>

### 2026-12-07 · 正式 v0.6 联验顺序

ACE 的 985、986、987 和 AGE 的 AG-031 已完成各自职责。当前按下表推进，批量回归、产品补证、Linux 发行和 ROS2 可按各自实际依赖并行。

| 事项 | 当前状态 | 下一步与交付条件 |
|---|---|---|
| ACE / AGE 收据与批量回归 | ACE 的 987 **9/9**，账本 **159 已落地、3 经裁定延期**。AG-031 **10/10**，候选 21/21 门通过并已独立复审。语言默认分支的正式批量回归收据覆盖至 1180。 | 补跑覆盖 987 的到期单实例 `cargo t all`。联合候选复用身份与实际消费链有效的 ACE/AGE 收据，产品或依赖身份有变化时补验受影响入口。[ACE 签章](plans/reports/987-delivery.md) · [AG-031 收据](../../age-examples/docs/plans/archived/031-age-m2-joint-acceptance-and-signoff.md) · [批量回归台账](plans/.last-batch-regression.json) |
| AutoUI 产品补证 | `D-1015-UI-ADD` 仍开放，未找到已关闭该合同的正式收据。另有 1273 实施中 **1/6**，负责 015 Notes 的 `--source` 后端接入。 | 先按现有合同核对 013 的实际 Rust 交付包。若仍可复现，交 AutoUI 源/生成器 owner 定向修复并复验 A→B→恢复 A 的新增与勾选，或取得明确范围裁定。1273 按原计划推进，纳入联合候选的相关改动复验对应 015 入口。[013 债务](plans/KNOWN-DEBT-AND-RISKS.md#d-1015-ui-add--013静态生成addtodo输入未同步2026-11-12m2-autoui修复项开放) · [1273](plans/1273-age-source-backend-wiring.md) |
| Linux 发行版与 App | Autonix M1 有可启动预览，完整安装与恢复待验。发行仓 M2 已验品牌候选，应用迁移待执行。OS-062 为草案 **0/13**。 | 发行仓先验空盘安装、硬盘启动、更新和回退。OS-062 可按实际环境提前验 Counter/Notes 的原生 Rust、RQHost 与 Nix 安装。随后按本版核定清单逐个验 Linux 应用与发行镜像。Linux ACE 语言覆盖按独立批次交付，发行与 ROS2 取其实际所需能力。[Autonix 路线](https://github.com/auto-stack/auto-os-distro/blob/main/ROADMAP.md) · [OS-062](../../auto-os/docs/plans/062-linux-native-rqhost-admission.md) · [ACE Linux 批次](design/testing/ace-feature-organized-autodown-corpus.md#已立项的实施顺序) |
| ROS2 SDK | 1007 实施中 **2/17**，1008、1009、1010、1011、1012、1018、1019 为草案。 | 先由 1007 交平台、provider 与示例所需的正式接口。1008 类型生成与 1009 运行时按同版接口推进，汇合至 1010。之后 **1018 → 1019 → 1011 → 1012**，最终验 R06-01..12 的真实工作流、Autonix 装配与质量预算。[ROS2 执行路线](design/strategy/ros2-sdk-delivery-roadmap.md#首组计划的可消费顺序) · [专项验收矩阵](design/57-auto-ros2-sdk.md) |
| 正式版本联合验收 | 待上列适用结果汇合。 | 冻结各仓提交、依赖与产物校验值，逐项核支持范围和批准延期，补验跨仓组合并完成独立复审。按发布流程签收和打标。 |

<a id="7-v06路线阶段与拆分边界矩阵2026-10-16"></a>

ROS2专项新增发布义务按Design57 R06-01..12独立验收，并纳入正式v0.6联合范围；未通过不得由bridge demo冒称SDK完成。ACE M2、AGE M2和发行版原门保持，ROS2签章不替代任何主线签章。

## 旧版规划

旧文档中引用的十方向矩阵、早期日历和历次调整保存在[快速发布前的规划稿](roadmap-v0.6-2026-11-10.md#7-v06路线阶段与拆分边界矩阵2026-10-16)。当前版本的交付范围以本页四条主线及新增ROS2专项为准。
