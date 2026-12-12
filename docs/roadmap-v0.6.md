# Auto v0.6 Roadmap · 快速发布

**M3-A 内存安全专项。** [Auto 内存长期路线](design/strategy/auto-memory-roadmap.md)承接共享检查、AV 和 AC 的同源验收与确定性回收。结果回填语言特性矩阵，M2 既有承诺仍由原责任项处理。

**[AMP](design/79-amp-unified-meta-programming.md) 与元编程。** M7、M8 保留可恢复的自举路径，M9、M10 按 [Design 42 §8.1](design/42-semantic-metadata-inference-and-comptime.md#amp-m9-m10)交接，沿用原里程碑验收。公开语义查询、契约和证明工具留作[后续候选](design/strategy/amp-roadmap.md)。

- **M7 完整自举**按 [Design 59 §4.1](design/59-aac-native-bootstrap-and-compiler-subject.md#amp-bootstrap)区分语义查询、静态展开与真实 AAV 执行，用同一组样本核对各代编译器。
- **M8 主力替换**在隔离构建和恢复后重放样本。保留可逐代恢复的种子，后续先让编译器支持新能力，再让编译器源码使用它。
- **M9 高级类型系统**在约束与借用正反例中核对具体实例、已确定的语义事实和诊断来源，供 M10 按需读取。
- **M10 编译期执行与元编程**在反射与生成用例中核对实际读取的依赖。生成代码回到共享检查，复用缓存时也要检查当前使用位置。

v0.6 按 **1–2 个月**的快速发布周期开列范围。本版集中交付四条主线，并于2026-11-12追加面向实际工作的Auto ROS2 SDK专项；具体发布日期随交付与联合验收确定，不据此推导已核定工期。

<a id="5-linux-发行版与-rqhost"></a>

## 从版本目标进入路线

| 路线 | 本版目标 | 继续阅读 |
|---|---|---|
| 1. 项目拆分与重构 | 完成 M1 的仓库与构建边界收口，验收真实产品的构建和交付。 | [收口战略](design/strategy/modularization-and-refactoring-strategy.md) · [路线进度与下一批](plans/reports/v06-extraction-execution-roadmap.md) · [试读：从 1001 的调试策略研究到 1003 的生产切换](plans/reports/v06-extraction-execution-roadmap.md#生成工程的调试策略) |
| 2. ACE（M1、M2） | M1 引擎基础已交付。Windows 默认切换、ACE/AGE 转正与旧链删码已合入。M2 联合签收还需退役尾项、Windows 逐 App 补验、Linux 安装态联验、三路线同源复验及最终批量回归。 | [M1 实施路线](design/strategy/ace-implementation-handoff.md) · [M2 交付路线](design/strategy/ace-m2-delivery-roadmap.md#ace-m2-delivered-and-next) |
| 3. AGE（M1、M2） | AGE M2 联合验收已于 2026-12-06 归档，覆盖 AGE 语法、ACE 接入、2D/3D 增强以及与实际应用和桌面 UI 的融合。 | [AGE 两阶段路线](../../auto-ui/docs/design/autographics/age-three-milestones-and-ace-m2.md) · [AG-031 验收](../../age-examples/docs/plans/archived/031-age-m2-joint-acceptance-and-signoff.md) |
| 4. Linux 发行版与 App 强化 | 交付 Linux 发行版，完善 AutoOS 应用的实际使用能力。版本所含发行范围、应用清单与验收场景由本路线核定。 | [发行版仓库路线](https://github.com/auto-stack/auto-os-distro/blob/main/ROADMAP.md) · [App 基础能力盘点](../../auto-os/docs/research/apps/basic-capability-audit-20261029.md) · [应用强化与 Linux 移植分期](../../auto-os/docs/research/apps/linux-mvp-priorities.md) |

追加专项：**Auto ROS2 SDK** 以实际工作可用为v0.6目标，交付类型生成、Topic/Service/Action、参数/QoS/时间与资源、AV开发/A2R发布、ROS工程工具、真实任务＋AutoUI控制台、Autonix安装运行和质量验收。见[专项设计与12项必做矩阵](design/57-auto-ros2-sdk.md)、[R0–R5与官方示例首组路线](design/strategy/ros2-sdk-delivery-roadmap.md)。本次新增[1018官方基础示例](plans/1018-ros2-sdk-official-examples-conformance.md)→[1019 turtlesim综合教程](plans/1019-ros2-sdk-turtlesim-tutorial-and-interoperability.md)→1011传感器工作流的规划顺序；复用1007原生预验证，正式示例只走公共SDK并验AV/A2R。官方示例输入可由1007具名切片正式交接，设备/最终预算与发行合同仍保留；本轮只规划，不运行新例子/GUI，不改M1合同或当前不合并限制。核心SDK按ACE接口切片推进，AGE增强不作为核心前置，Linux集成按NixOS＋COSMIC实际合同验收。

## 联合里程碑与正式发布

- **v0.6-M1** 汇合拆分与重构 M1、ACE M1 与 AGE M1。拆分路线 1006/989/1015 已归档，本地已有 `v0.6-ACE-M1`、`v0.6-AGE-M1` 两个独立标签。联合标签按最终跨仓清单和适用回归证据核定。013 静态生成 AddTodo 按原裁定进入 M2 补证。[M1 收口记录](plans/reports/split-refactor-m1-closeout-2026-11-12.md)
- **正式 v0.6** 汇合 ACE M2 退役补证、已验收的 AGE M2、Linux 发行版与 App 强化，以及 ROS2 SDK 的交付结果。最后冻结同版跨仓候选并联合验收。

<a id="v06-m2-tag-gate"></a>

### v0.6-M2 打标前的实施顺序（2026-12-11）

本地阶段标签 `v0.6-ACE-M2` 解引用到 `58a1046b52`，冻结 985–987 的 Windows 阶段收据。1274／1275、1277、1314–1320 已落主，ACE/AGE 转正，旧执行引擎、Rust 转译后端与旧前端核心已物理删除。1321、1322、1323 和 1326 已归档，分别交付桌面 HTTP、动态列表、AutoEdit 宿主和 A2R 动态显示。联合标签 `v0.6-M2` 仍待下列关口全部通过。[ACE M2 交付记录](design/strategy/ace-m2-delivery-roadmap.md#ace-m2-delivered-and-next)

1. **并行清理退役尾项。** [1336 T-01](plans/1336-m2-retirement-tail-and-joint-acceptance.md#m2-retirement-fixtures) 负责迁移或按证据清理仍依赖已删除 crate 的 22 份夹具清单，复验 `lang-web-e2e` 和真实四仓验收入口。[1336 T-02](plans/1336-m2-retirement-tail-and-joint-acceptance.md#m2-autoshell-gui) 负责将 AutoShell GUI 启动器、测试与文档切到 `auto run -r av`，保留真实后端业务与旧 VM 拒绝，Windows 收据交 1324 T-04。两项按仓库写入边界并行。
2. **Windows 逐 App 收尾。** [1327](plans/archive/1327-a2r-codegen-record-pack-and-av-backend-builtins.md) 已交付共享编译器与后端修复，[AutoOS 096](../../auto-os/docs/plans/096-os-apps-source-cleanup-and-config-backend.md) 可同步修产品源码与 `os-config` 后端，按已交输入验证。随后 [1328](plans/1328-a2r-module-size-and-compile-time.md) 关闭 Launcher、Jade Edit、File Manager 冷启动超时，[AutoUI 180](../../auto-ui/docs/plans/180-av-71-gallery-and-dual-lane-reverification.md) 交适用 AV／A2R 实窗证据。[1324](plans/archive/1324-m2-windows-app-acceptance.md) 已交付正式安装与逐项业务、重开、恢复及退出回收证据。
3. **Linux 桌面与发行并行收尾。** [1325](plans/1325-json-as-bool-assembly-abi.md) 的 ABI 交付及 [1329](plans/1329-notes-merged-backend-assembly.md)／[AutoUI 181–185](../../auto-ui/docs/plans/181-notes-native-frontend-codegen.md) 的适用 Notes 交付进入 [OS-062](../../auto-os/docs/plans/062-linux-native-rqhost-admission.md)。在专用 NixOS/COSMIC 环境验证 Counter/Notes 的 independent 与 RQ 四格，含真实输入、持久化和退出回收。同时推进 [Autonix 001](https://github.com/auto-stack/auto-os-distro/blob/main/docs/plans/001-nixos-cosmic-iso.md) 的 ISO 与安装准备。用采纳上述 App 与运行时的同版候选完成空盘安装、硬盘启动、更新、回滚和发行声明支持的 App 验收。
4. **旧渲染选项按各自矩阵退役。** 发行支持的 UI 应用全部通过 `auto run -r av` 后删除 `-r vm`。发行支持的应用全部通过 ACE A2R `auto run -r rs` 的生成、冷编译、实窗和基本业务后删除历史 `-r rust`。两个条件独立判断，删除后分别补验公开帮助、旧参数受控拒绝及新入口。 [1336 T-04](plans/1336-m2-retirement-tail-and-joint-acceptance.md#8-执行步骤)
5. **三路线同源复验。** [1336 T-03](plans/1336-m2-retirement-tail-and-joint-acceptance.md#m2-same-source-parity) 沿用 [1068 冻结矩阵](specs/ace-migration/m2-three-backend-parity.md) 的共同必做格。在相同 Auto 源、输入与独立预期下分别执行 AV、真实 AC 产物和真实 A2R 产物，逐格核语言、标准库/FFI、异步取消、桌面/AGE 状态、适用的持久化、失败回滚与资源回收。为已批准的平台和运行时差异列出理由。适用格必须实跑通过，缺证或失败返回实际 owner。验证准备与两平台收尾并行，最终结果绑定发布候选。
6. **汇合与打标。** [1336 T-04～T-06](plans/1336-m2-retirement-tail-and-joint-acceptance.md#8-执行步骤) 汇合两个平台、两个退役尾项与三路线证据。在默认主检出单实例完成覆盖最终 AutoLang 提交的 `cargo t all` 并更新台账。Windows 排除的 Linux/WSL 义务由专用 Linux 环境单独覆盖。冻结各仓提交、锁、安装物摘要和支持格，独立复核所有适用关口通过后才建立 `v0.6-M2`。[批量回归台账](plans/.last-batch-regression.json)

<a id="v06-joint-acceptance"></a>

### 2026-12-10 · 正式 v0.6 联验顺序

正式 `v0.6` 在联合 M2 的基础上接收 ROS2 SDK 和本版其余发行验收。ROS2 可按自身依赖并行推进。

| 事项 | 当前状态 | 下一步与交付条件 |
|---|---|---|
| ACE / AGE 收据与批量回归 | 987 **9/9**、1068 **17/17**、AG-031 **10/10** 已归档。批量收据覆盖到 1255，未覆盖 1320。 | 1336 复验删码后的同源三路线、下游正式入口及最终采用提交。 [联合签收计划](plans/1336-m2-retirement-tail-and-joint-acceptance.md) · [批量回归台账](plans/.last-batch-regression.json) |
| Windows 应用与发行 | 1324 **6/6**。v12 桌面启动与关闭 **29/29**，业务及恢复另验。 | 1336 按候选身份接收 Windows 分项。1328 的首帧与 180 的双轨独立计数。[Windows 补验](plans/archive/1324-m2-windows-app-acceptance.md) · [OS-095 基线](../../auto-os/docs/plans/archive/095-ace-candidate-a2r-audit.md) |
| Linux 发行版与 App | OS-062 实施树 **4/13**，Autonix 001 **5/10**。Counter 已有开发态实证，Notes 仍待同版正式安装态。 | 接 1325 与 1329／AutoUI 181–185 的适用交付，复验两 App，完成空盘安装、硬盘启动、更新和回滚。 [OS-062](../../auto-os/docs/plans/062-linux-native-rqhost-admission.md) · [Autonix 路线](https://github.com/auto-stack/auto-os-distro/blob/main/ROADMAP.md) |
| ROS2 SDK | 1007 已归档 **24/24**。1008、1009、1010、1018、1019、1011 和 1012 为草案。 | 1008 类型生成及 1009 运行时消费 1007 同版接口，汇合至 1010；再按 **1018 → 1019 → 1011 → 1012** 交 R06-01..12 的真实工作流、Autonix 装配与质量预算。[1007](plans/archive/1007-ros2-sdk-platform-and-provider-contract.md) · [ROS2 执行路线](design/strategy/ros2-sdk-delivery-roadmap.md#首组计划的可消费顺序) |
| 正式版本联合验收 | 待上列适用结果汇合。 | 冻结各仓提交、依赖与产物校验值，逐项核支持范围和批准延期，补验跨仓组合并完成独立复审。按发布流程签收和打标。 |

<a id="7-v06路线阶段与拆分边界矩阵2026-10-16"></a>

ROS2专项新增发布义务按Design57 R06-01..12独立验收，并纳入正式v0.6联合范围；未通过不得由bridge demo冒称SDK完成。ACE M2、AGE M2和发行版原门保持，ROS2签章不替代任何主线签章。

## 旧版规划

旧文档中引用的十方向矩阵、早期日历和历次调整保存在[快速发布前的规划稿](roadmap-v0.6-2026-11-10.md#7-v06路线阶段与拆分边界矩阵2026-10-16)。当前版本的交付范围以本页四条主线及新增ROS2专项为准。
