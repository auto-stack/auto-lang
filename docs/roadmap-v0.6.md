# Auto v0.6 Roadmap · 快速发布

v0.6 按 **1–2 个月**的快速发布周期开列范围。本版集中交付四条主线，并于2026-11-12追加面向实际工作的Auto ROS2 SDK专项；具体发布日期随交付与联合验收确定，不据此推导已核定工期。

<a id="5-linux-发行版与-rqhost"></a>

## 从版本目标进入路线

| 路线 | 本版目标 | 继续阅读 |
|---|---|---|
| 1. 项目拆分与重构 | 完成 M1 的仓库与构建边界收口，验收真实产品的构建和交付。 | [收口战略](design/strategy/modularization-and-refactoring-strategy.md) · [路线进度与下一批](plans/reports/v06-extraction-execution-roadmap.md) · [试读：从 1001 的调试策略研究到 1003 的生产切换](plans/reports/v06-extraction-execution-roadmap.md#生成工程的调试策略) |
| 2. ACE（M1、M2） | M1 引擎基础已交付。Windows 默认切换、ACE/AGE 转正与旧链删码已合入。M2 联合签收还需 Windows 逐 App 补验、Linux 安装态联验及最终批量回归。 | [M1 实施路线](design/strategy/ace-implementation-handoff.md) · [M2 交付路线](design/strategy/ace-m2-delivery-roadmap.md#ace-m2-delivered-and-next) |
| 3. AGE（M1、M2） | AGE M2 联合验收已于 2026-12-06 归档，覆盖 AGE 语法、ACE 接入、2D/3D 增强以及与实际应用和桌面 UI 的融合。 | [AGE 两阶段路线](../../auto-ui/docs/design/autographics/age-three-milestones-and-ace-m2.md) · [AG-031 验收](../../age-examples/docs/plans/archived/031-age-m2-joint-acceptance-and-signoff.md) |
| 4. Linux 发行版与 App 强化 | 交付 Linux 发行版，完善 AutoOS 应用的实际使用能力。版本所含发行范围、应用清单与验收场景由本路线核定。 | [发行版仓库路线](https://github.com/auto-stack/auto-os-distro/blob/main/ROADMAP.md) · [App 基础能力盘点](../../auto-os/docs/research/apps/basic-capability-audit-20261029.md) · [应用强化与 Linux 移植分期](../../auto-os/docs/research/apps/linux-mvp-priorities.md) |

追加专项：**Auto ROS2 SDK** 以实际工作可用为v0.6目标，交付类型生成、Topic/Service/Action、参数/QoS/时间与资源、AV开发/A2R发布、ROS工程工具、真实任务＋AutoUI控制台、Autonix安装运行和质量验收。见[专项设计与12项必做矩阵](design/57-auto-ros2-sdk.md)、[R0–R5与官方示例首组路线](design/strategy/ros2-sdk-delivery-roadmap.md)。本次新增[1018官方基础示例](plans/1018-ros2-sdk-official-examples-conformance.md)→[1019 turtlesim综合教程](plans/1019-ros2-sdk-turtlesim-tutorial-and-interoperability.md)→1011传感器工作流的规划顺序；复用1007原生预验证，正式示例只走公共SDK并验AV/A2R。官方示例输入可由1007具名切片正式交接，设备/最终预算与发行合同仍保留；本轮只规划，不运行新例子/GUI，不改M1合同或当前不合并限制。核心SDK按ACE接口切片推进，AGE增强不作为核心前置，Linux集成按NixOS＋COSMIC实际合同验收。

## 联合里程碑与正式发布

- **v0.6-M1** 汇合拆分与重构 M1、ACE M1 与 AGE M1。拆分路线 1006/989/1015 已归档，本地已有 `v0.6-ACE-M1`、`v0.6-AGE-M1` 两个独立标签。联合标签按最终跨仓清单和适用回归证据核定。013 静态生成 AddTodo 按原裁定进入 M2 补证。[M1 收口记录](plans/reports/split-refactor-m1-closeout-2026-11-12.md)
- **正式 v0.6** 汇合 ACE M2 退役补证、已验收的 AGE M2、Linux 发行版与 App 强化，以及 ROS2 SDK 的交付结果。最后冻结同版跨仓候选并联合验收。

<a id="v06-m2-tag-gate"></a>

### v0.6-M2 打标前的实施顺序（2026-12-10）

本地阶段标签 `v0.6-ACE-M2` 解引用到 `58a1046b52`，冻结 985–987 的 Windows 阶段收据。1274/1275、1277 和 1314–1320 已归档，正式 ACE/AGE 入口与旧链删码已落主。联合标签 `v0.6-M2` 待以下关口全部通过。[ACE M2 交付记录](design/strategy/ace-m2-delivery-roadmap.md#ace-m2-delivered-and-next)

1. **1321 已合入，1322 待共享回归收口，再交 1323。** 1321 的 Windows 桌面 HTTP JSON 已通过 merged/split 实窗。1322 已验动态列表恢复、装箱、别名和错误回滚，完整 `ace-a2x` 为 **661 过、9 失败、15 跳过**，暂缓合入。待 A2PY catalog、Web Rust 源码边界及七个 PLAN-981 标量包用例修复并重放。1323 已实测 AutoEdit 的 merged A2R 真实窗口，其 A2PY 修复可供前置准备，完整计划仍待复审合入后向 Windows App 终验交付。[1321](plans/archive/1321-ace-a2r-widget-http.md) · [1322](plans/1322-a2r-dynamic-list-recovery.md) · [1323](plans/1323-a2r-editor-host-and-a2py-catalog.md)
2. **由 1324 收 Windows App 补验。** `os-config` 后端注册与发行装配归 1324 T-02。AutoEdit 消费 1323 的合入结果，和 013 静态生成 AddTodo 一同归 1324 T-03。按 OS-064 A01–A30、PLAN-959 原支持消费者、发行清单与独立 AutoEdit 逐格对账。从无旧链的候选干净生成、构建和安装，经真实默认入口验证业务操作、数据重开、失败恢复和退出。前置的 App 盘点、`os-config` 与 013 修复可按写入边界先行。正式 Windows 候选复验依赖步骤 1 完成。[逐 App 验收矩阵](plans/1324-m2-windows-app-acceptance.md#5-详细设计)
3. **收 Linux 桌面安装态联验。** Linux ACE 标准库 1063、语言/FFI 1258–1272、AGE AG-031 和 AutoUI Wayland 153 已有各自冻结收据。Notes 的 `.wait` 候选已越过原语法阻塞，`JsonValue.as_bool` 的 Rust 签名修复待 1325 正式交付并在消费路径复验。OS-062 在专用 NixOS/COSMIC 环境完成 Counter/Notes 的 independent 与 RQ 两格、真实输入、持久化和退出回收，再按 Autonix 001 的安装候选验空盘安装、硬盘启动、更新、回滚和本版 App。Linux 的独立准备、开发验证可以先行。联合收据使用与 Windows 一致的共享源版本，变更的 ACE/AGE 消费路径在对应平台复验。[1325](plans/1325-json-as-bool-assembly-abi.md) · [OS-062](../../auto-os/docs/plans/062-linux-native-rqhost-admission.md) · [Autonix 001](https://github.com/auto-stack/auto-os-distro/blob/main/docs/plans/001-nixos-cosmic-iso.md) · [ACE 1272](plans/archive/1272-ace-linux-language-ffi-closeout.md)
4. **批量回归、独立复核和打标。** 1320 触发的 `master` 单实例 `cargo t all` 已到期，允许先测删码基线。打标时批量收据必须覆盖最终采用的 AutoLang 提交，版本有变则补足到期门。记录实际结果并更新台账，逐条处理既有红项和新增回归，Windows 依裁定排除 Linux/WSL 义务，由 Linux 专用环境提供结果。冻结各仓提交、锁文件、发行件摘要和支持格。独立核对 Windows 与 Linux 的安装、业务、恢复、旧链负控及已有裁定，全部适用项通过后才建立 `v0.6-M2`。[批量回归台账](plans/.last-batch-regression.json)

<a id="v06-joint-acceptance"></a>

### 2026-12-10 · 正式 v0.6 联验顺序

正式 `v0.6` 在联合 M2 的基础上接收 ROS2 SDK 和本版其余发行验收。ROS2 可按自身依赖并行推进。

| 事项 | 当前状态 | 下一步与交付条件 |
|---|---|---|
| ACE / AGE 收据与批量回归 | 987 已归档 **9/9**，冻结账本 **159 已落地、3 经裁定延期**。AG-031 **10/10**，候选 21/21 门通过。当前批量收据覆盖到 1255，未覆盖 1320。 | 按 M2 关口补最终批量回归和实际消费链复验。[987 收据](plans/reports/987-delivery.md) · [AG-031 收据](../../age-examples/docs/plans/archived/031-age-m2-joint-acceptance-and-signoff.md) · [批量回归台账](plans/.last-batch-regression.json) |
| Windows 应用与发行 | 旧链默认切换和物理删除已经交付。OS-095 对 28 个 ACE App 统一跑 A2R 首帧，6 项通过、22 项有诊断。 | 1324 将诊断逐项映射到发行声明支持的模式并复验实际默认入口，解决适用格缺口，收口 `V06-ACE-04`。[Windows 补验](plans/1324-m2-windows-app-acceptance.md) · [OS-095](../../auto-os/docs/plans/095-ace-candidate-a2r-audit.md) |
| Linux 发行版与 App | OS-062 实际工作树 **3/13**。Counter 两格已在 COSMIC/Wayland 启动。1325 的 `as_bool` 严格装配修复进入复审，OS-062 的兼容候选通过 Notes Linux 后端预检 **72/72**。Autonix 001 **5/10**，已有可启动预览。 | 用删码后最终冻结候选重验 Notes 的生成、编译、实窗与持久化，交 OS-062 与 Autonix 的安装态、业务、失败恢复证据，并按支持清单逐个验 Linux 应用。[OS-062](../../auto-os/docs/plans/062-linux-native-rqhost-admission.md) · [1325](plans/1325-json-as-bool-assembly-abi.md) · [Autonix 路线](https://github.com/auto-stack/auto-os-distro/blob/main/ROADMAP.md) |
| ROS2 SDK | 1007 已归档 **24/24**。1008、1009、1010、1018、1019、1011 和 1012 为草案。 | 1008 类型生成及 1009 运行时消费 1007 同版接口，汇合至 1010；再按 **1018 → 1019 → 1011 → 1012** 交 R06-01..12 的真实工作流、Autonix 装配与质量预算。[1007](plans/archive/1007-ros2-sdk-platform-and-provider-contract.md) · [ROS2 执行路线](design/strategy/ros2-sdk-delivery-roadmap.md#首组计划的可消费顺序) |
| 正式版本联合验收 | 待上列适用结果汇合。 | 冻结各仓提交、依赖与产物校验值，逐项核支持范围和批准延期，补验跨仓组合并完成独立复审。按发布流程签收和打标。 |

<a id="7-v06路线阶段与拆分边界矩阵2026-10-16"></a>

ROS2专项新增发布义务按Design57 R06-01..12独立验收，并纳入正式v0.6联合范围；未通过不得由bridge demo冒称SDK完成。ACE M2、AGE M2和发行版原门保持，ROS2签章不替代任何主线签章。

## 旧版规划

旧文档中引用的十方向矩阵、早期日历和历次调整保存在[快速发布前的规划稿](roadmap-v0.6-2026-11-10.md#7-v06路线阶段与拆分边界矩阵2026-10-16)。当前版本的交付范围以本页四条主线及新增ROS2专项为准。
