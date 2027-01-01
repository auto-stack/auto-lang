# Auto v0.6 Roadmap · M1～M13 与并行里程碑 M3.5

**2026-12-29 · M8.5 双轨并行与替换后置裁定**　当前 AACE 验证主要覆盖语言核心、自举与局部宿主会话切片（6 款代表应用为抽取的状态机模型），尚未覆盖完整标准库、`auto-ui` 示例集、`auto-edit`、应用全量源码与完整 `auto-os` 桌面，且 RACE 仍在持续演进。因此 [M8.5](design/strategy/v06-m85-delivery-roadmap.md) 调整为**四站双轨联合签收并保留 RACE 默认与 RACE/AACE 双轨并行**，不在 M8.5-E 物理删除 RACE 或 5 份盘上手写语法源码。正式默认切换与 RACE 物理退役后置到 **M9+**（待库级、`AA2R` 转 Rust 与真实应用均与 RACE 基本齐平后），或作为整个 **v0.6 最终收官阶段里程碑**。

**2026-12-25 · [M4 交接](design/strategy/v06-m4-delivery-roadmap.md)**　M3、M3.5 已按有条件签收结论正式收尾，16 仓同名标签见 [`v0.6-M3.5` 清单](design/strategy/v06-m3-m35-execution.md#joint-tag)。Spark 已完成 [1454 联合签收](reports/plan-1454.md)（`aace-dev@a62544e3e8`）并经 [1455 · M4 主线合流](reports/plan-1455.md)合入 `master@67eb8bdc2d` 生效（`aace-dev` 只读保留）。

**2026-12-24 · AACE 执行决议**　[M4～M8](#joint-m4-m13) 仅在 Spark Linux ARM64 开发和签收，语言仓已随 [1455 落地](design/78-v06-aace-and-product-architecture.md#m4-mainline)从 `aace-dev` 转至 `master` 分案开发。生产默认继续使用 Rust ACE，Windows 无需逐案回签。M8 交可独立重建的全能力候选，[M8.5](design/strategy/v06-m4-m13-platforms.md#m85) 集中验证双轨、正式替换并冻结 RACE。

**2026-12-13 联合版本决策。** v0.6 在 M13 后联合验收。[M2 Windows 联合验收](#v06-m2-tag-gate)已完成。Q1 已收尾，按 [M3 分波路线](design/strategy/v06-m3-delivery-roadmap.md)推进语言稳定化与 Aunix 交付。[M4～M13](#joint-m4-m13) 中，M6 强化 Rust FFI，M7 完成自举，M8 完成候选，M8.5 切换主力。见[整体设计](design/78-v06-aace-and-product-architecture.md)和[在途计划核查](v06-plan-impact-2026-12-13.md)。

**分期范围。** M3 和 [M3.5](#v06-m35) 沿用既有分工，M4～M8 停止逐期平台迁移和回签，M9～M13 仍按[原平台规则](design/83-spark-native-linux-and-arm64.md#windows-acceptance)执行。

**M3-A 内存安全专项。** 按[内存长期路线](design/strategy/auto-memory-roadmap.md)验收 P0 所有权与 P1 确定性回收，结果回填语言矩阵。后续按[整体设计第六节](design/78-v06-aace-and-product-architecture.md#safety-amp)在 FFI、自举、主力切换及并发场景复验。P2 另行评审。

**[AMP](design/79-amp-unified-meta-programming.md) 与元编程。** M7、M8 保留可恢复的自举路径，M9、M10 按 [Design 42 §8.1](design/42-semantic-metadata-inference-and-comptime.md#amp-m9-m10)交接，沿用原里程碑验收。公开语义查询、契约和证明工具留作[后续候选](design/strategy/amp-roadmap.md)。

- **M4～M6** 按 [Design 79](design/79-amp-unified-meta-programming.md#amp-m4-m6)用同一组现有调用串联验收。M4 统一普通表达式的语义和来源，M5 用服务接口保留这些信息，M6 区分编译器、编译期脚本与运行期的调用权限。样本和独立预期交给 M7。
- **M7 完整自举**按 [Design 59 §4.1](design/59-aac-native-bootstrap-and-compiler-subject.md#amp-bootstrap)区分语义查询、静态展开与真实 AAV 执行，用同一组样本核对各代编译器。
- **M8 Spark 独立候选**在隔离构建和恢复后重放样本。保留可逐代恢复的种子，后续先让编译器支持新能力，再让编译器源码使用它。
- **M9 高级类型系统**在约束与借用正反例中核对具体实例、已确定的语义事实和诊断来源，供 M10 按需读取。
- **M10 编译期执行与元编程**在反射与生成用例中核对实际读取的依赖。生成代码回到共享检查，复用缓存时也要检查当前使用位置。

保留拆分、ACE、AGE/AutoUI、Linux 与应用四条交付线及 ROS2 SDK 专项。原快速发布工期不再适用，日期按各阶段实际验收确定。

<a id="5-linux-发行版与-rqhost"></a>

## 从版本目标进入路线

| 路线 | 本版目标 | 继续阅读 |
|---|---|---|
| 1. 项目拆分与重构 | 完成 M1 的仓库与构建边界收口，验收真实产品的构建和交付。 | [收口战略](design/strategy/modularization-and-refactoring-strategy.md) · [路线进度与下一批](plans/reports/v06-extraction-execution-roadmap.md) · [试读：从 1001 的调试策略研究到 1003 的生产切换](plans/reports/v06-extraction-execution-roadmap.md#生成工程的调试策略) |
| 2. ACE | M1 引擎基础已交付。Windows 默认切换、ACE/AGE 转正与旧链删码已合入。M2 已签收 Windows 应用、三路线同源复验和批量回归。M3 系统审计语言语义和回归覆盖。 | [M1 实施路线](design/strategy/ace-implementation-handoff.md) · [M2 交付路线](design/strategy/ace-m2-delivery-roadmap.md#ace-m2-delivered-and-next) |
| 3. AGE 与 AutoUI | AGE M2 联合验收已于 2026-12-06 归档，覆盖 AGE 语法、ACE 接入、2D/3D 增强以及与实际应用和桌面 UI 的融合。联合 M3 继续完善 Linux 宿主与渲染。 | [AGE 两阶段路线](../../auto-ui/docs/design/autographics/age-three-milestones-and-ace-m2.md) · [AG-031 验收](../../age-examples/docs/plans/archived/031-age-m2-joint-acceptance-and-signoff.md) |
| 4. Linux 发行版与 App 强化 | 交付 Linux 发行版，完善 AutoOS 应用的实际使用能力。版本所含发行范围、应用清单与验收场景由本路线核定。 | [发行版仓库路线](https://github.com/auto-stack/auto-os-distro/blob/main/ROADMAP.md) · [App 基础能力盘点](../../auto-os/docs/research/apps/basic-capability-audit-20261029.md) · [应用强化与 Linux 移植分期](../../auto-os/docs/research/apps/linux-mvp-priorities.md) |

**AutoOS 系统能力**　v0.6 交付 [ACS-16～18 与 ACS Studio](https://github.com/auto-stack/auto-os/blob/main/docs/roadmaps/autoos-capability-system.md#acs-center)。官网、设置和桌面共用版本能力目录。独立 AutoUI 系统应用 ACS Studio 提供离线图鉴、五种接入指南、Brick 预览和可导入导出的样本拼装台。由 AutoOS 汇总产品与平台证据，随正式版本联合验收。 [ACS-16C · 官网 PLAN-1465](plans/1465-acs-website.md) 依赖 [ACS-16A · AutoOS PLAN-114](https://github.com/auto-stack/auto-os/blob/main/docs/plans/114-acs-release-catalog.md) 的同版公开快照。应用与本机分工见[八项登记表](https://github.com/auto-stack/auto-os/blob/main/docs/plans/acs-studio/README.md)。

**Auto ROS2 SDK** 已在 Humble x86_64 上验证接口生成、节点运行、同源 AV/A2R 和 ROS 工程工具。1339～1345 已用仓外新包验六种角色。下一步用官方节点验双向互操作，再接真实任务、AutoUI 与 Aunix。核心 SDK 可独立于 AGE 增强推进。正式交付须满足[设计中的 12 项要求](design/57-auto-ros2-sdk.md#3-v06-必做矩阵)，进度与执行顺序见[专项路线](design/strategy/ros2-sdk-delivery-roadmap.md)。

<a id="joint-milestones"></a>

## 联合里程碑与正式发布

- **v0.6-M1** 汇合拆分与重构 M1、ACE M1 与 AGE M1。拆分路线 1006/989/1015 已归档，本地已有 `v0.6-ACE-M1`、`v0.6-AGE-M1` 两个独立标签。联合标签按最终跨仓清单和适用回归证据核定。013 静态生成 AddTodo 按原裁定进入 M2 补证。[M1 收口记录](plans/reports/split-refactor-m1-closeout-2026-11-12.md)
- **[v0.6-M2](#v06-m2-tag-gate)** 完成 ACE/AGE 替换，仅在 Windows 签收产品、安装与恢复、三后端共同语义和旧链退役。已完成 Windows 联合验收。
- **[M3](#v06-m3)**（与 M3.5 联合打标） 以 Linux 支持和 Aunix 发行交付为主，扩大应用覆盖，同期推进 ACE 语言稳定化。
- **[v0.6-M3.5](#v06-m35)** 原生 Linux 开发、ARM64 三端、双窗口后端与跨架构交付。统一标签覆盖 M3 和 M3.5。
- **[M4～M6](#joint-m4-m13)** 提前接入生成式前端，统一共享语义、整理工程边界，验收双向 Rust FFI。
- **M7～M8.5** 先在 Spark 完成 AAC、AAV、AA2R 自举和独立产品候选，再逐站完成双轨验证与双轨并存联合签收（`v0.6-M8.5`，保留 RACE 默认与 5 份盘上手写语法源码）。
- **M9～M13** 在 RACE/AACE 双轨并行下交付类型、元编程、协程、调度和 IPC，同步推进 AACE 的库级能力、`AA2R` 转 Rust 对齐与真实应用（`auto-ui` 示例、`auto-os` 桌面、`auto-edit`）齐平。正式默认切换与 RACE 物理退役后置至 M9+ 齐平后或 [正式 v0.6](#v06-joint-acceptance) 最终收官阶段里程碑。 桌面应用的 [AC、A2R 迁移与优化候选](design/strategy/v06-m9-m13-delivery-roadmap.md#desktop-parity)按实际编译链分别验收。

本页 M1～M13 及并行 M3.5 为跨仓联合里程碑，M4～M13 维持原编号。ACE、AGE、发行版等各自的阶段编号和已有标签保持原义。Aunix 指本路线的 Linux 发行版，既有计划与仓库链接沿用 Autonix 名称。

<a id="v06-m2-tag-gate"></a>

### v0.6-M2 Windows 联合签收（2026-12-13）

本地阶段标签 `v0.6-ACE-M2` 解引用到 `58a1046b52`，冻结 985–987 的 Windows 阶段收据。1274／1275、1277、1314–1320 已落主，ACE/AGE 转正，旧执行引擎、Rust 转译后端与旧前端核心已物理删除。1321、1322、1323 和 1326 已归档，分别交付桌面 HTTP、动态列表、AutoEdit 宿主和 A2R 动态显示。联合标签 `v0.6-M2` 对应主线实测提交 cae97b7a8f1d。2026-12-15 经 [1351](plans/archive/1351-m2-windows-regression-stability.md) 清零 D-954-2、核销 M2 债务并在 `252bb58bfb` 上完成 4 线程 `cargo t all`（36/36 组、1622 项）后，`v0.6-M2` 重打至 `a19df9be82`（取代原对象 `0130d86677`，已知间歇项 D-1351-02 记入标签与债务台账）。Windows v12 原件与验收增量分列，见[联合复审](reviews/1336-windows-joint.md)。[ACE M2 交付记录](design/strategy/ace-m2-delivery-roadmap.md#ace-m2-delivered-and-next)

**签收范围。** 以 [1336 r5](plans/archive/1336-m2-retirement-tail-and-joint-acceptance.md) 和 [1337 r3](plans/archive/1337-m2-test-discovery-and-regression-closure.md) 为准。M2 只签 Windows ACE/AGE，保留四仓入口、三后端、应用业务与安装恢复、旧链退役和主线回归。Linux 桌面、发行与安装态由 [M3](#v06-m3) 另立计划。跨平台共享改动影响 Windows 时，仍须在 M2 解决。

**先冻结 Windows 基线，再集中治理测试。** [12 月 12 日盘点](m2-cross-repo-plan-audit-2026-12-12.md)保留当时分母，现行交接见[跨仓清单](v06-plan-impact-2026-12-13.md)。1336 已接收 1337 的结果。以下保留验收顺序和判据。

1. **清理退役尾项。** [1336 T-01](plans/archive/1336-m2-retirement-tail-and-joint-acceptance.md#m2-retirement-fixtures) 逐份核销依赖已删除 crate 的 22 份夹具清单，复验 `lang-web-e2e` 和真实四仓入口。[1336 T-02](plans/archive/1336-m2-retirement-tail-and-joint-acceptance.md#m2-autoshell-gui) 已完成 AutoShell GUI 的基本业务交接，正式入口和旧参数拒绝已复核。
2. **Windows 逐 App 收尾。** 核对已归档的 [1327](plans/archive/1327-a2r-codegen-record-pack-and-av-backend-builtins.md)、[AutoOS 096](../../auto-os/docs/plans/archive/096-os-apps-source-cleanup-and-config-backend.md)、[1328](plans/archive/1328-a2r-module-size-and-compile-time.md) 实际进入候选的版本，接收已归档的 [AutoUI 180](../../auto-ui/docs/plans/archive/180-av-71-gallery-and-dual-lane-reverification.md) 适用的 AV／A2R 实窗证据。[1324](plans/archive/1324-m2-windows-app-acceptance.md) 已交付正式安装与逐项业务、重开、恢复及退出回收证据。
3. **冻结测试输入。** 核 1336 前段、1324 与 UI-180 的实际采用提交、依赖锁、工具和安装物。记录首败及重放，基线变化时重验受影响项。Windows 主要修复落主后即可启动 1337，无需等待 Linux。
4. **集中治理测试。** [1337 r3](plans/archive/1337-m2-test-discovery-and-regression-closure.md#corpus-baseline) 先核 UI 桥接、Vue 主题、视频组合、漏注册和旧批量失败，再核 70 个旧 VM 用例的继承、48 个 AC 具名跳过、27 个多路诊断差异及两项 `.move` 分歧。每项保留原判据、首败、修复与复验记录。不得以删例、放宽断言或新增跳过换取通过。
5. **三路线同源复验。** [1336 T-03](plans/archive/1336-m2-retirement-tail-and-joint-acceptance.md#m2-same-source-parity) 沿用 [1068 冻结矩阵](specs/ace-migration/m2-three-backend-parity.md) 的共同必做格。在相同 Auto 源、输入与独立预期下分别执行 AV、真实 AC 产物和真实 A2R 产物，逐格核语言、标准库/FFI、异步取消、桌面/AGE 状态、适用的持久化、失败回滚与资源回收。为已批准的平台和运行时差异列出理由。适用格必须实跑通过，缺证或失败返回实际 owner。接收 1337 的适用性判定与修复清单，最终结果绑定发布候选。
6. **旧渲染选项按各自矩阵退役。** Windows 发行支持的 UI 应用全部通过 `auto run -r av` 后删除 `-r vm`。Windows 发行支持的应用全部通过 ACE A2R `auto run -r rs` 的生成、冷编译、实窗和基本业务后删除历史 `-r rust`。两个条件独立判断，删除后分别补验公开帮助、旧参数受控拒绝及新入口。 [1336 T-04](plans/archive/1336-m2-retirement-tail-and-joint-acceptance.md#8-执行步骤)
7. **冻结候选、回归与打标。** [1336 T-04～T-06](plans/archive/1336-m2-retirement-tail-and-joint-acceptance.md#8-执行步骤) 核对各仓采用提交、依赖锁、特征、安装物摘要和支持范围。AutoLang 在默认主检出单实例运行覆盖最终提交的 `cargo t all`，核实各子项终态并更新[批量回归台账](plans/.last-batch-regression.json)。AutoUI、AutoMan、AutoOS 和 App 由各仓执行相应验证。本轮排除 Linux／WSL，排除项不计通过。候选变更后重验受影响项，所有必做项实跑通过、无未解阻断或缺证，独立复审并确认交付已落主后，在签收提交建立 `v0.6-M2`，回读标签目标并与跨仓清单核对。 AutoGraphics 全量和 ACE 正式性能档按原范围单独排期、分别记录。

<a id="v06-q0"></a>

### M3 前独立专项 Q0 与 Q1 · 测试优化

[Design 81](design/81-q0-test-cost-and-daily.md) 和 [Q0 路线](design/strategy/q0-test-optimization-roadmap.md)规定日常入口和预算。`cargo t` 与 `cargo t daily` 的热启动整命令目标各为 60 秒。Q1 测试优化已收尾，普通 ACE 四组通过样本为 756.815 秒，距 300 秒目标仍差 456.815 秒。该差额由 ACE 标准库与后端维护者跟踪，不阻塞 M3。复核条件与实测范围见 [Q1 交付报告](reports/q1-tests.md)。

<a id="v06-m3"></a>

### v0.6-M3 · Linux、Aunix 与 ACE 语言稳定化

**[M3 与 M3.5 联合签收及后续交接](design/strategy/v06-m3-m35-execution.md)**　2026-12-24 正式收尾。M3 主线 50/50 项归档，M3.5 主线 45/45 单元闭项、57/57 份文件归档。两次签收均保留[开放债务及复验范围](design/strategy/v06-m3-m35-execution.md#sequence)。独立支撑案 [Config-020](../../auto-os-config/docs/plans/archive/020-fresh-user-config-defaults.md) 已归档。

**2026-12-17 排期。** 依 [Design 78 §7](design/78-v06-aace-and-product-architecture.md#m3-aunix)，M3 在 Aunix 上采用 AV 开发、A2R 预编译发布，直接 AC 做同源对照。系统与应用无须等待 M7 自举。M8 在 Spark 用自举后的工具链重建，M8.5 逐应用验证后切换。计划数、主责仓、前置和验收条件统一维护在 [M3 六个 Wave](design/strategy/v06-m3-delivery-roadmap.md)。

W1 的 [1352 语言矩阵](plans/archive/1352-m3-language-feature-matrix.md)、[1353 AAC 对账](plans/archive/1353-m3-aac-corpus-reconciliation.md)、[1338 内存安全](plans/archive/1338-ace-memory-safety-acceptance.md)及三项外仓基线和 [W2 十一项](design/strategy/v06-m3-wave2.md)均已归档。[W3 语言八案](design/strategy/v06-m3-wave3-language.md)已交付。平台与应用按 [W3 联合排期](design/strategy/v06-m3-wave3.md#acceptance)交付 Counter、Notes 安装机八格，OS-106、107 已归档。

[Wave 4、5](design/strategy/v06-m3-wave45.md) 的 1370～1378 已归档。异步、关闭、错误、回调、三端同源语料与 Windows、Aunix 实测记录交[同版联验](design/strategy/v06-m3-delivery-roadmap.md#wave-6)。B10 保留桌面直接 AC 未实测的边界。

**M3 第六波**　D06 `d06-r05` 冻结后，[1418 语言候选签收（已归档）](plans/archive/1418-m3-language-candidate-acceptance.md)与发行仓、auto-os 的 J02 安装态签收（OS-109 已归档）汇入 [1419 跨仓同版联签（已归档）](plans/archive/1419-m3-joint-milestone-signoff.md)。**M3 主线 50/50 全部归档，达成有条件联合签收**（[报告](reports/plan-1419.md)、[复审](reviews/plan-1419.md) final pass `f6b7b158`）：AV 按同 `source_state` 逐键并集 753/753 收口（保留原单组 FAIL 与 `D-1129-04` OPEN）；维持 `d06-r05` 不重冻并双列 14 个 `.rs` 差额；全部 OS-109 转交项维持 OPEN/UNVERIFIED/BLOCKED 交 M4；`cargo t all` 34/35（`D-BATCH-1419-AAC-ROADMAP-PIN` 已在 1420 复验关闭），`ace-syntax` 185/185 与 `ace-source` 1,449/1,449 PASS。**与 M3.5 共用 `v0.6-M3.5` 阶段标签，正式 `v0.6` 仍在 M13 后同版联验**。参见[各仓责任与候选依赖](design/strategy/v06-m3-delivery-roadmap.md#windows-allocation)。

<a id="array-types"></a>

**M3-A 数组类型（三项均已交付并归档，2026-12-15）。** [Design 80](design/80-array-types-and-slices.md) 的分期如下。沿用已交用例，把剩余语义差异、公共语料和恢复路径纳入 A01、A04、A05 核查。

| 顺序 | 开工依据 | 交付条件 |
|---|---|---|
| 1 · [1346 动态数组](plans/archive/1346-dynamic-array-type-syntax.md) | 标签已核实，首步回放 M2 旧调用、借用及 AGE 行为 | `[]T` 与 `List<T>` 同型，`[][]T` 支持不等长行。旧调用、三后端和 AAC 种子兼容性有实证 |
| 2 · [1347 只读切片](plans/archive/1347-readonly-array-slices.md) | 沿用 1346 的接口分类，P0 相关用例交 1338 复核 | `Slice<T>` 借用范围、零复制、越界、冲突和释放有正反例。禁止静默改变既有 API |
| 3 · [1348 定长数组](plans/archive/1348-fixed-length-array-types.md) | 接收动态类型身份、切片边界及 AGE 长度用法清单 | `[N]T` 保长，混合维度、跨模块签名与组件写入经过验证 |

按实际交付逐项回填 M3-A 语言矩阵。若发现旧视图与动态写法冲突，按设计第 3 节先处理兼容。AAC 主体换写须等种子可回放。

**自举输入。** M3-A 保留 AV、AC、A2R 的原验收范围。[1353](plans/archive/1353-m3-aac-corpus-reconciliation.md) 已按 [1143 认证记录](specs/auto-ac/aac-certification.md)复核历史缺口及未配对项。A09 接收 W2 公共检查的增量差异。将 [1338](plans/archive/1338-ace-memory-safety-acceptance.md) 的适用用例及 Rust 服务依赖交 M4～M7，不用自举替代 M2/M3 的正式产品结果。

**平台交接。** [OS-062 r3](../../auto-os/docs/plans/archive/062-linux-native-rqhost-admission.md) 已按 Windows 范围归档，发行仓 001 r3 仅交付 ISO 预览，见 [1336 的交接记录](plans/archive/1336-m2-retirement-tail-and-joint-acceptance.md)。M3 以实际候选另立计划。已有 Linux 记录用于复现和选例，未验项保持未验。

| 并行方向 | 责任仓 | 首批计划建议 | 验收依据 |
|---|---|---|---|
| M3-A 语言稳定化 | auto-lang | 以[旧测试台账](specs/ace-migration/legacy-test-triage.md)为起点，建立语言能力、旧行为、新用例和后端支持矩阵，再按缺口拆修复计划 | 每项承诺可追溯到规范、正反例、执行终态和适用后端。公共语义复验 AV、AC、A2R |
| M3-B Linux 平台支持 | auto-ui | 与 M3.5 协同，Spark 先验开发路径。Aunix 从 COSMIC／Wayland 的独立窗和 RQHost 扩展到字体、输入法、剪贴板、拖放、文件对话框、媒体、终端与图形加速 | 按承诺的 AV 开发和 A2R 发布模式，在目标系统验证真实输入、宿主操作、渲染和资源回收 |
| M3-C 应用移植与强化 | auto-os、各 App 仓 | 按[基础能力盘点](../../auto-os/docs/research/apps/basic-capability-audit-20261029.md)核定发行清单。沿用 Counter、Notes，优先评估 Explorer、AutoTerm、Launcher、Settings，再分批纳入编辑、阅读、多媒体和系统工具 | 每个应用先通过基础必要功能，再验安装、核心业务、数据持久化、重开及故障恢复。记录支持的部署方式 |
| M3-D Aunix 发行 | auto-os-distro、auto-os | 从 ISO 预览重新验证安装，再集成工具链、运行库、桌面宿主与正式应用包，验证软件安装、升级和卸载 | 同版 ISO 和安装后系统可用，支持应用清单与实包一致，系统更新、回滚和故障恢复后复核用户数据与应用 |

**计划拆分顺序。** A 先建语义矩阵，B 和 D 同时核定平台能力与发行基线，C 逐批交付应用。每批应用发现的问题归入语言、UI 宿主、应用或发行打包的责任仓，修复后由原应用复验。最终按同版跨仓清单联合签收。

<a id="m3-a-coverage"></a>

**M3-A 第一批，建立特性矩阵并补公共语料。** 以规范条款为行，列原行为、正例、非法近邻、边界和组合场景，关联 Case ID、Rust 单测、集成或产品入口、适用后端、实际发现与执行结果。把公共语料缺例、全工程缺测、实现缺陷、规范待裁定和已批准的范围差异分别记录。已在 [AV 验证的递归](../crates/auto-lang/test/cases/av-abc/825/av-loaded-b09.document.case.ad)和已有 [AV](../crates/av/tests/cases/aggregates_t01_probe.rs)、[AC](../crates/native/tests/cases/aggregates_codegen_tier.rs) 验证的 grid 优先复用原判据。1337 记录的 716 个 Case 中 504 个有四路启用探针，只说明当时的交集。A01 重新发现当前语料。

审计覆盖词法、表达式、作用域、基础类型、字符串、容器、复合类型、函数、泛型、闭包、控制流、错误处理、所有权、异步、编译期执行、模块与互操作共 16 个领域。优先用等价写法、非法近邻和组合用例检查后补规则，覆盖回复类型推导、借用逃逸和源码改写误伤字面量等已知风险。大范围改名、公共接口调整和运行时替换按后续里程碑安排。

首批优先补各位宽溢出与负数运算、浮点边界、Unicode 与空串、递归和互递归、默认参数、高阶闭包、字段借用、多重泛型约束、编译期错误、取消与任务停止、FFI 回调和资源释放。组合用例优先覆盖泛型与异步、生成器与 Task、借用与闭包。标准库按公开模块与平台实现分别核对。

**M3-A 第二批，解决适用后端的语义差异。** 优先核所有权、模块全局与异步。接收 1337 对首次和重复移动的判定，按第一批清单分责任仓修复。1338 只验共享层、AV、直接 AC 和相连宿主。公共所有权语义由 M3-A 另在适用的 A2R 产物上复验。每项比较值、副作用、诊断和清理行为。保留 [1262 已说明的 9 个 A2R 全局边界](plans/archive/1262-ace-linux-language-modules-globals.md)，扩展前先裁定支持范围。涉及 M2 共同承诺的缺陷直接交回 M2 责任计划。

**测试基础设施**由 [Q0 和 Q1](#v06-q0) 在 M3 前独立治理。[1336 实测记录](plans/archive/1336-m2-retirement-tail-and-joint-acceptance.md#parity-receipts)保留为并发与工具成本排查线索。

<a id="v06-m35"></a>

### v0.6-M3.5 · Spark First、原生 Linux 与 ARM64

**日常开发。** Spark 验语言、AAC、编译器、UI 与应用。本机 X11 之外增加[嵌套 Weston 与 ARM64 来宾试验](design/strategy/v06-m35-delivery-roadmap.md#local-linux)。[来源计划 §9](guides/m35-spark-execution.md#w-handoff)只交重建入口、平台风险与预期。Windows 专属实现、首次交叉制备资格和真实发行集成保留对应平台实证。

[整体设计 83](design/83-spark-native-linux-and-arm64.md) · [S0～S5 分工和首批计划](design/strategy/v06-m35-delivery-roadmap.md#first) · [X0～X4 部署与交叉构建](design/strategy/v06-m35-delivery-roadmap.md#cross) · [第二批四案](design/strategy/v06-m35-delivery-roadmap.md#batch2) · [按机器分派](design/strategy/v06-m35-delivery-roadmap.md#dispatch) · [原生执行指南](guides/m35-spark-execution.md)

| 阶段 | 采用条件 | 工作迁移 |
|---|---|---|
| S0、S1 | 主机与工具实测，AV、A2R 和标准库在 ARM64 上产生真实结果 | Linux 日常构建和回归按通过的组迁入 Spark |
| S2 | X11 真窗口、独立 RQHost、受检 AV 和 A2R。Aunix 发行保持纯 Wayland | Counter 另列，应用本轮验首发五款 |
| [X0](plans/archive/1389-m35-spark-aunix-transfer.md)，与 X1、X2 并行 · 已归档 | [C 开发通道](guides/m35-spark-execution.md#dev-tunnel)、统一工具与正式 B/A 均已实测（2026-12-19，独立复审 pass）；B 需环境侧另行登记受限只读入口，临时验证授权已撤 | 保留 VMware NAT。正式双路同版收件、坏副本拒收、恢复与回收已验；SDK 反向仅显式 relay 有界，真实传输级断线未注入，产品验收分别举证 |
| X1～X4，与 S0～S2 并行 | Spark 工具链和版本化 SDK 通过核查，Counter 和整批应用在 x86-64 Aunix 实跑 | 提前用 Spark 生产候选，保留 Windows 对照与故障回退 |
| S3、S4 | 直接 AC ARM64 发射、链接、运行时、FFI 及两架构对照 | S4d 签 x86 语言制备，S4e 交桌面候选，OS-102 交 H4 后方可发行采用。分别通过再切换 |
| [D0～D7 开发环境迁移](design/83-spark-native-linux-and-arm64.md#spark-first) | D0/D1 先交分工与测试底账，D2/D3/D5 实证语言、AAC 和普通 UI，D6 由 Windows 接定向回归 | D4 接 S3c/d 做 ARM64 执行适配，D7 逐项核成本、覆盖与回退。完整 AAC 自举留在 M7 |
| [L1、L2 本地 Linux](design/strategy/v06-m35-delivery-roadmap.md#local-linux) | Spark 部署 Weston 并排除 X11 回退。OS-103 已验证 ARM64 KVM 来宾的 COSMIC 和 Counter，OS-105 已归档，OS-111 已交多应用与目标制备，OS-112 已按采用版复验 | 按实测决定可用范围。ARM64 发行不在本期承诺内，试验受限可保留原路径 |
| [M3.5 过渡验收](design/strategy/v06-m35-delivery-roadmap.md#w-route) | W1、W2、W3a 和 W3b 已归档，原 W3a 的 15 个待验键已在 W4 闭项 | [1401](plans/archive/1401-m35-windows-milestone-signoff.md) 已签收，221 通过、53 批准不适用，S5d 已复核差额 |
| S5 | 核 29 入口的范围、五款业务、工具、成本和回退。原表 89 行移交 M8 完成后 | ✅ S5d 已完成**有条件联合签收**并归档（[报告](reports/plan-1420.md)），45/45 单元闭项，1420 三项回归已复验关闭，既有例外按原范围保留 |

M3.5 的 S 25、X 5、D 8、W 5、L 2 共 **45 个交付单元**（**45/45 已归档**）。[S5b 首轮五案](design/strategy/v06-m35-delivery-roadmap.md#s5b)、[1445](plans/archive/1445-m35-spark-explorer-aac-term-repairs.md)、[OS-112](../../auto-os/docs/plans/archive/112-m35-spark-arm64-joint-revalidation.md) 与 [1420](plans/archive/1420-m35-joint-milestone-signoff.md) 均已归档。

- **Spark**　[1445](plans/archive/1445-m35-spark-explorer-aac-term-repairs.md) 已归档（`pass` 0/8，修复 Explorer AV/RQ 打开、AAC `AD89A6904D953C7A` 与 AutoTerm 侧车）；[OS-112](../../auto-os/docs/plans/archive/112-m35-spark-arm64-joint-revalidation.md) 已归档（`pass` 0/5，Linux 20/20 与 S5b-K 10 A2R pass / 10 AV excluded）。签收后的 [OS-113](design/strategy/v06-m3-m35-execution.md#spark) 已归档，Launcher、Config 两项 Spark 债务关闭，Notes 与 Explorer 来宾交互已补验，Explorer 沿用 [OS-112 实测版](design/strategy/v06-m3-m35-execution.md#explorer-freeze)。
- **Win**　[1420](plans/archive/1420-m35-joint-milestone-signoff.md) 已完成 **M3.5 S5d 有条件联合签收**并归档（[报告](reports/plan-1420.md)，`T-07` `cargo t all` 34/35 PASS / 1 FAIL，关闭 `D-BATCH-1419-AAC-ROADMAP-PIN`，登记 `D-M35-OS112-LAUNCHER-AV`、`D-M35-OS112-CONFIG-A2R-SD03` 与 `D-BATCH-1420-WEB-SUBSTR-TEST`）。[Win 收尾复验](design/strategy/v06-m3-m35-execution.md#win-followup)已核对版本差额，Web 所在组 63/63 通过。新批次 34/35，唯一失败为签收后的 AAC 文档摘要失配（7 项），交 AACE 研发线。

非首发 89 行保留到 [M8 完成后](design/strategy/v06-m3-m35-execution.md#after-m8)。ROS2 板卡及自举认证边界不变。

**M4～M13 的开发与验收**　[分期安排](design/strategy/v06-m4-m13-platforms.md#stage)维护当前范围。[2026-12-19 核查](v06-plan-impact-2026-12-19.md)保留原时点结论，AACE 新安排以本页为准。

<a id="joint-m4-m10"></a>
<a id="joint-m4-m13"></a>

### M4～M13 · v0.6 后续交付

**2026-12-25 · [M4 实施顺序](design/strategy/v06-m4-delivery-roadmap.md#entry)**　语言仓 **25/25 已归档**。[UI 三案](design/strategy/v06-m4-delivery-roadmap.md#closure)均已交付，[1456](plans/archive/1456-m4-aace-baseline-reconciliation.md) 两线各 45/45，Web 历史对象仍由主线治理方跟进。[1454 联合签收](plans/archive/1454-m4-aace-joint-signoff.md)已归档 7/7（`M4-1454-C4`，`aace-dev@a62544e3e8`，[报告](reports/plan-1454.md)）。**[1455 主线合流](plans/archive/1455-m4-aace-mainline-integration.md)已归档 7/7 并于 `master@67eb8bdc2d` 生效（[报告](reports/plan-1455.md) · [复审](reviews/plan-1455.md)），`aace-dev` 只读保留。**

**[M5 实施顺序](design/strategy/v06-m5-delivery-roadmap.md#order)**　**Spark 有条件联合签收已归档**（[PLAN-1467](plans/archive/1467-m5-aace-joint-signoff.md) · [报告](reports/plan-1467.md) · [终审](reviews/plan-1467.md)）。语言仓 13/13（1439、1441～1444、1457～1464）与外仓 2/2（Parser-028、UI-292）合计 **15/15 实施案已全部归档**，十倍号主线批量回归（`master@16fe0633b0`）0 新增红项，统一候选 `M5-1467-C1` 六组跨仓复验与 6 组冻结并集（410/0/16）全过，三仓已建立本地联合里程碑标签 **`v0.6-M5`**（保留 RACE 默认与 `aace-dev` 只读，开放债务与 M6/M7/M8/M8.5 缺口单列交接）。

**[M6 实施顺序](design/strategy/v06-m6-delivery-roadmap.md#exit)**　**Spark Linux ARM64 联合签收已归档**（[PLAN-1495](plans/archive/1495-m6-aace-spark-joint-signoff.md) · [报告](reports/plan-1495.md) · [终审](reviews/plan-1495.md) · [统一服务签收清单](guides/m6-service-signoff-checklist.md)）。三批合计 **19/19 全部归档**（语言仓首批 1468～1471、第二批 1472～1480、第三批 1493～1495 共 16 案 + `auto-ui/master@7628a783` UI-294～296 共 3 案，`D-1405-01` 经独立复审核准关闭）：统一版本联合重放语言仓 22/22 核心套件与跨仓 `auto-ui@7628a783` 10/10 套件（含 1 项严格核验的 PLAN-1482 前移拒控断言差额登记）、11 组受影响固定组并集（887/0/16）与主线里程碑 `fixed-tests.py all` 批次对账全部通过，已建立本地附注标签 **`v0.6-M6`**（保持 RACE 默认与 `aace-dev` 只读，AAC/AAV/AA2R 必需服务全面放行 M7；`L-04`、`L-06` A2C/`select`、C1 `OVER_BUDGET` 项与 Windows/Aunix/IDE/默认切换留 M8.5 诚实登记）。

**[M7 实施顺序](design/strategy/v06-m7-delivery-roadmap.md)**　**Spark Linux ARM64 联合签收已归档并推送 `v0.6-M7`**（[PLAN-1506](plans/archive/1506-m7-c3-clean-rebuild-perf-dual-manifests-and-m7-signoff.md) · [报告](reports/plan-1506.md) · [终审](reviews/plan-1506.md) · [统一自举签收清单](guides/m7-bootstrap-signoff-checklist.md) · [M7 统一台账](guides/m7-bootstrap-inventory.md)）。全三批 **11/11** 实施案（`PLAN-1496`～`1506` + `auto-parser@9387ff8745`）均已独立复审归档并完成里程碑 `fixed-tests.py all`（0 M7 新增红项）与远端推送：路径一完成 Spark ARM64 `Gen2 == Gen3` 0 字节差静态 ELF64（Compiler `12,983,416 B` / Boot `1,279,696 B`）、821/821 三代 CL 逐行 0 差异（`635 PASS / 31 FAIL / 86 named_gap / 0 adapter_error`）、三代纯 Auto 生成器 5/5 & 40/40 逐字节一致及 `aac-cert` 8 类反控；路径二完成纯 Auto `aa2r/` 转译全 AACE 四组件 120 文件零外依离线快照并在最小 `PATH` 零 Auto 种子环境 `53.72s` 重建四向自证；终章 1506 实证无手写语法机 80 文件干净重建（48/48 PASS）、`debug` vs `release` 性能对照（冷建 `38.785s` vs `87.105s`；5 负载编译延迟 `76.15×`）与最终 `verified` 双清单，保持产品默认 **RACE**、`aace-dev` 只读及 M8 脱 RACE 净仓 / M8.5 跨端替换与物理清理边界不变。

**[M8 实施顺序](design/strategy/v06-m8-delivery-roadmap.md)**　**Spark Linux ARM64 联合签收已归档（`v0.6-M8` / `SD-1516-01`，权威台账见 [M8 联合签收清单](guides/m8-candidate-signoff-checklist.md)）**。全三批 **10/10 实施案**（`PLAN-1507`～`1516` 全部独立复审归档）联合 `auto-parser@58dfaa8437`（`Parser-022` T-05 闭环）完整交付脱 RACE 净仓与 Spark ARM64 全能力 AACE 候选：五类退役目标 0 违例隔离与 12 项允许 M6 服务白名单（[1507](plans/archive/1507-m8-a1-clean-candidate-baseline-and-race-isolation-gate.md)）；`gen1_modules()` 全主体切入 `generated-auto-av` 零手写语法机、`Gen1==Gen2==Gen3` 纯 AAC 直编 `auto-parser-auto.elf`（`2,437,048 B`）与 `Gen2==Gen3` Compiler/Boot 0 字节固定点（[1508](plans/archive/1508-m8-a2-gen1-generated-frontend-and-autoparser-self-compile.md)）；`D-M7-B2-01..05`（8/8）与 `while`（3/3）清零、752 行 CL 达 `646 PASS / 4 FAIL / 102 named_gap / 0 adapter_error`（[1509](plans/archive/1509-m8-a3-m7-static-aac-debt-closure-and-cl-reconciliation.md)）；脱 `project.rs` 五命令 CLI 与 73 文件离线 SDK（[1510](plans/archive/1510-m8-a4-clean-aace-cli-project-and-offline-sdk.md)）；IDE/LSP 109/109 + 只读 `auto-ui` 42/42（[1511](plans/archive/1511-m8-b1-ide-lsp-incremental-aace-candidate.md)）；AGE/UI 37/37 + 1,345 PASS 与 6 款 Spark 代表应用三端等价 24/24（[1512](plans/archive/1512-m8-b2-ui-age-host-and-spark-apps-aace-candidate.md)）；仓外无源码树安装/原子升级/3 类坏包拒控/回退与 `CS-34..37` 对账（[1513](plans/archive/1513-m8-b3-relocated-install-upgrade-rollback-and-hooks.md)）；1338/AMP 持久化恢复与 ROS2 `ForeignView` 重放（[1514](plans/archive/1514-m8-b4-clean-aace-1338-amp-persistence-and-ros2-replay.md)）；三路独立恢复 0 字节收敛（`423e76159ec4d346…` / `0b0be143c79340c9…` / `d81c997f9b982964…`，[1515](plans/archive/1515-m8-c1-three-path-independent-recovery-drill.md)）；以及终章 [PLAN-1516](plans/archive/1516-m8-c2-spark-joint-signoff-and-m85a-freeze-handoff.md)（[报告](reports/plan-1516.md) · [终审](reviews/plan-1516.md)）闭环 `OBS-1515-01`、实测 `debug` vs `release`（5 负载 `4,188.633ms` vs `32.715ms` `128.03×`，5/5 ABC 0-diff）并冻结面向 **M8.5-A** 的 10 仓 `m8.m85-migration-freeze/1` 清单（保持产品默认 **RACE**、`aace-dev` 只读与盘上 5 份旧手写源码零删改至 **M8.5-E**，非首发 89 行留 M8 后规划）。

独立工作按依赖启动，里程碑编号表示交付顺序。下表是联合里程碑目标。原草案 M4、M5 保号，新增 M6、M7、M8，原 M6～M10 顺延为 M9～M13。局部计划中的 M、W、R、Phase 和既有标签不随之改号。条目不自动分配计划号或改变执行状态。

[Design 78](design/78-v06-aace-and-product-architecture.md#platform-scope)区分实现、执行方式和目标。M4～M8 只核 Spark 本机真实执行，跨端差额集中交接。M8.5 的 A～E 依次放行，进展以[专项路线](design/strategy/v06-m85-delivery-roadmap.md)与 [Windows 实施案](plans/1526-m85-windows-station-c-repair-and-revalidation.md)为准。M9～M13 的编号、各期验收和最终 Tag 条件不变。

| 里程碑 | 主要交付与依赖 | 实施与平台分工 | 进入下一阶段的依据 |
|---|---|---|---|
| [M4 可配置生成式前端与共享语言语义统一](design/strategy/v06-m4-delivery-roadmap.md) | 接 Parser-020 的 Auto 模块，按 Parser-021 双路核对。接 M3 矩阵，普通表达式、类型与借用归 ACE，保留领域声明，逐项撤掉运行时文本改写。 | **Spark** 验[Gen1 快速预制与同源差分](design/78-v06-aace-and-product-architecture.md#m4-gen1)、共享层、IDE 和实际宿主 [分工](design/strategy/v06-m4-m13-platforms.md#m4) | 配置变更可观察，CST、AST、诊断、增量及实际受检结果可重放。普通代码与组件事件有同源正反例，AGE、UI、LSP 调用清楚。Gen1 两种模式及实际后端可追溯、可显式回退。1456 修复已由 1454 复验，签收后 [1455](design/strategy/v06-m4-delivery-roadmap.md#mainline) 已完成主线合流，保留 RACE 默认。 |
| [M5 模块化与工程治理](design/strategy/v06-m5-delivery-roadmap.md) | [模块路线](design/strategy/modularization-and-refactoring-strategy.md)按职责拆分核心模块、统一 crate 命名与接口说明，分离语言主体、后端和原生服务。固化生成器、SDK 和方言插件边界，复核 Auto 直读语法源原型与语言仓消费。 | **Spark** 拆模块、验 SDK，定义[实现选择与隔离](design/78-v06-aace-and-product-architecture.md#ace-impl) [分工](design/strategy/v06-m4-m13-platforms.md#m5) | 按[第二批](design/strategy/v06-m5-delivery-roadmap.md#second)核依赖图、SDK 升级回退、插件重建、会话消费和实现隔离。每处保留的 Rust 调用有所有者和替换方案。 |
| [M6 Rust FFI 全面强化](design/strategy/v06-m6-delivery-roadmap.md)（✅ Spark 联合签收 `v0.6-M6`） | [互操作专项](design/strategy/ace-ffi-completion-roadmap.md#v06-m6)已完成 Auto 与 Rust 双向调用、AAPCS64、生成批量绑定、进程内反向调用、零 CRT 异步与 `CancelScope`、跨仓 UI 三宿主、四类成本对照与离线自举预演。 | **Spark** 共享层、AAPCS64 与跨仓三宿主已签收 [分工](design/strategy/v06-m4-m13-platforms.md#m6) | ✅ **19/19 已归档**（[1495 报告](reports/plan-1495.md) · [统一服务签收清单](guides/m6-service-signoff-checklist.md) · [C1 成本台账](guides/m6-workload-cost-comparison.md)），`D-1405-01` 关闭，AAC/AAV/AA2R 全部必需服务已放行 M7；未验与跨端项诚实登记留 M8.5。 |
| **[M7 AACE 完整自举](design/strategy/v06-m7-delivery-roadmap.md)**（✅ Spark 联合签收 `v0.6-M7`） | [M7 专项路线](design/strategy/v06-m7-delivery-roadmap.md)与[统一自举签收清单](guides/m7-bootstrap-signoff-checklist.md)已完成纯 Auto 共享生成式前端（`auto-parser@216385f974`）、AAC、AAV（7 文件 7,662 行）与 AA2R（5 文件 6,726 行）三批 11 案（`PLAN-1496`～`1506`）。 | **Spark** 三组件原生自举与双路径恢复已签收 [分工](design/strategy/v06-m4-m13-platforms.md#m7) | ✅ **双路径自举与无手写干净重建通过**（[统一自举签收清单](guides/m7-bootstrap-signoff-checklist.md) · [1504](reports/plan-1504.md) · [1505](reports/plan-1505.md)）：`Gen2==Gen3` 0 字节差 + 821/821 三代 CL 0 差异；AA2R 120 文件零外依零 Auto 种子恢复四向自证；无手写 80 文件干净重建 48/48 PASS、`debug` vs `release` 实测与 `verified` 双清单完备；保持 RACE 默认、具名债务交 M8、跨端与物理删码留 M8.5。 |
| **[M8 AACE 全能力候选](design/strategy/v06-m8-delivery-roadmap.md)**（✅ Spark 联合签收 `v0.6-M8` · [签收清单](guides/m8-candidate-signoff-checklist.md)） | [M8 专项路线](design/strategy/v06-m8-delivery-roadmap.md)与[独立构建和恢复](design/78-v06-aace-and-product-architecture.md#cutover)全三批 10/10 案（`PLAN-1507`～`1516` + `auto-parser@58dfaa8437`）完成全主体生成式切入、M7 清债、CLI/SDK、IDE/LSP、AGE/UI 与 6 款应用、安装升级回退、1338/AMP 与三路独立恢复 | **Spark** 原生脱 RACE 净仓（5 类退役 0 违例，12 项 M6 服务白名单，5 份盘上手写源码零改动） | ✅ **10/10 全部独立复审归档并签收 `v0.6-M8`**（[M8 联合签收清单](guides/m8-candidate-signoff-checklist.md) · [1516 报告](reports/plan-1516.md) · [终审](reviews/plan-1516.md)）：`Gen1==Gen2==Gen3` 纯 AAC 直编生成器 + `Gen2==Gen3` 0-diff、CL `646 PASS / 0 adapter_error`、三路恢复 0 字节收敛、`OBS-1515-01` 闭环、5 负载 `debug`/`release` 0-diff 与 10 仓 `m8.m85-migration-freeze/1` 交棒 **M8.5-A**，保持产品默认 **RACE** |
| **[M8.5 双轨验证与双轨并存收官](design/strategy/v06-m85-delivery-roadmap.md)**（[平台分工](design/strategy/v06-m4-m13-platforms.md#m85)） | 显式切换 RACE/AACE，核同源行为、性能、安装、恢复与全产品差额（Station A `PLAN-1517`～`1519`、Station B `PLAN-1523`、C/D 交接包与 E 沙箱预演 `PLAN-1524` 已归档） | A Spark → B Aunix ARM64 KVM → C Windows x64 → D VMware Aunix x64 → E 四站双轨联合签收 | B 后集中交 Windows。四站通过后冻结双轨基线与恢复材料并打标 `v0.6-M8.5`，**保留 RACE 默认与双轨并行，不删 RACE 与 5 份手写语法**；正式替换与退役后置至 M9+ 齐平或 v0.6 终局收官 |
| M9 高级类型系统 | 在 Auto 主体统一约束求解，完善泛型、所有权、借用、效果与跨挂起、跨线程边界。 | **Spark** 主办求解器。两个 AMD64 目标核平台条件和降层 [分工](design/strategy/v06-m4-m13-platforms.md#m9) | 约束冲突、借用逃逸和合法组合的诊断与三端行为符合预期。 |
| M10 编译期执行与元编程 | 扩展可冻结复合值、反射和受控生成。 | **Spark** 主办编译期执行。切换目标验缓存，Windows 和 Aunix 验生成物 [分工](design/strategy/v06-m4-m13-platforms.md#m10) | 重放确定、超预算受控拒绝、依赖变化正确失效，编译器源码仍能逐代构建。 |
| M11 无栈协程 | 生成可挂起、恢复的状态机，先以单线程执行器验证。 | **Spark** 主办状态机和 Linux I/O。Windows 接等待接口，Aunix 验唤醒 [分工](design/strategy/v06-m4-m13-platforms.md#m11) | 对照合法持有与跨挂起借用逃逸，核 I/O 唤醒、重复唤醒、取消及异常退出后的恰好一次清理。 |
| M12 结构化任务与线程调度 | 统一 Task、Actor、有界 Channel 与 M:N 调度。 | **Spark** 主办调度。Windows 与 Aunix 验并发交接和 UI 线程 [分工](design/strategy/v06-m4-m13-platforms.md#m12) | 核跨线程移动与共享限制、背压、阻塞隔离和 UI 线程亲和。取消任务树、关闭 Channel 后核待交付值与任务资源释放。 |
| M13 跨进程通信 | 交付类型化 IPC、请求应答、Topic、Action 和大对象共享，联调已交付 ROS2 SDK。 | **Spark** 主办协议和 Linux 传输。Windows 负责本机传输，Aunix 验互通与失联 [分工](design/strategy/v06-m4-m13-platforms.md#m13) | 核交付语义、断连恢复、失败重试与真实业务。进程异常退出或远端失联后核共享区持有者、访问失效和最后释放，再冻结正式版候选。 |

M3～M5 可提前整理 FFI 使用清单、测试输入和性能基线。M2 的 Windows 承诺若仍有失败，须由原责任方解决。M6～M8 未签收时继续使用最后通过验证的实现，缺口回到对应责任方。直接 LLVM、完整 AGE Auto 化和所有原生库重写不进入本版必验范围。

**2027-01-01 · [M9～M13 总体研发路线](design/strategy/v06-m9-m13-delivery-roadmap.md)**　[1532](plans/archive/1532-m85-final-closure-and-dual-track-signoff.md) 已完成 M8.5-E 四站双轨签收并打标 `v0.6-M8.5`。Spark 已在该标签上完成 1527～1530 的[首批复验与独立复审](design/strategy/v06-m9-m13-delivery-roadmap.md#post-e)，保留四个独立分支。[M9 产品首批 1533～1539](design/strategy/v06-m9-m13-delivery-roadmap.md#m9-product) **7/7 已全部在 Spark Linux ARM64 独立复审通过、合入主线并归档**（[1537](reports/plan-1537.md) `28cc4acaee`、[1533](reports/plan-1533.md) & [1535](reports/plan-1535.md) `4a92bb82f2`、[1534](reports/plan-1534.md) `8265cfb869`、[1536](reports/plan-1536.md) `2a795be2d5`、[1538](reports/plan-1538.md) `3409573af8`、[1539](reports/plan-1539.md) `e7dfabd691`，关闭 `D-1527-01`/`D-1528-01`/`D-1529-01`，三代固定点与完整三路恢复零字节收敛），交 M10 内部查询/求值契约与 M9-W/M9-A 平台复验清单（整期 M9 签收待 M9 最终批与两站实跑）。M9+ 并行推进 AACE 与 RACE 的库级、`AA2R` 与真实应用齐平。

**2027-01-02 · [M9 最终收官](design/strategy/v06-m9-m13-delivery-roadmap.md#m9-final)与 [M10 架构](design/88-v06-amp-comptime-and-generation.md#m10)**　两批方案 r1 已获确认。1539 完成首批交接后，M9 最终收官批 [1569 类型组合](plans/archive/1569-m9-type-combinations.md)（[报告](reports/plan-1569.md)，现行主线 `9c466fd572`，4 轮独审 pass）已合入归档，1570 正在实施，1571～1573 待交站。1574、1575 已分别开工。M10 [1574～1581](design/strategy/v06-m9-m13-delivery-roadmap.md#m10)从复合值冻结、实例反射推进至受控生成、普通回检、跨目标缓存和联合签收。

**2027-01-02 · [AACE 编译器优化专项](design/strategy/v06-ace-performance-roadmap.md#parallel)**　与 M9～M13 并行。1520、1540、1521、[1561](reports/plan-1561.md)、[1562](reports/plan-1562.md) 已归档，1583 正在优化托管集合代码生成。按[专项顺序](design/strategy/v06-ace-performance-roadmap.md#order)接续前中端增量、机器后端、组合验证与逐代恢复，不改变 RACE 默认和双轨签收。

<a id="v06-joint-acceptance"></a>

### M13 后 · 正式 v0.6 联合验收

1. 汇合 M1～M13、M3.5 的 ARM64 与双架构结果、ROS2 SDK R06-01..12、Linux/Aunix、AGE、AutoUI、AutoOS 与发行应用清单。按 [ACS-RC · auto-os/PLAN-116](https://github.com/auto-stack/auto-os/blob/main/docs/plans/116-acs-studio-delivery.md) 汇合本机、官网和 Studio 三路交付，逐平台核验 ACS-16～18 的同版目录、ACS Studio 安装启动、示例和拼装结果，以及升级回滚。冻结各仓提交、工具链、ABI、运行库、生成工程、安装物和恢复包身份。
2. 同版复核 M8.5-E 双轨签收后 M9～M13 的增量影响，重放适用的自举、三端、真实产品、系统安装更新与回滚、设备与恢复验证。未变输入可按原条件复用证据。Windows AMD64、Spark 原生 Linux ARM64、Aunix Linux AMD64 按冻结的宿主、输出与发行清单分别签收。缺失的目标结果不能用同架构另一系统或交叉构建记录补齐。
3. 核所有必验结果与批准范围、独立复审和批量回归。若 RACE→AACE 正式默认切换与 RACE 物理退役尚未在 M9+ 齐平后提前执行，则将其作为 **v0.6 最终收官阶段里程碑**（依 [Design 78 §5](design/78-v06-aace-and-product-architecture.md#cutover) 冻结恢复材料、确认库级/`AA2R`/真实应用齐平、切换默认并验证无旧引擎回退）。满足条件后再按发布流程建立并回读正式标签。

### M2～M3 基线与 ROS2 并行交付

下表记录早期交接和当前计划入口，供后续复验定位版本。M4 按 M3、M3.5 最终签收版本核对采用差异，保留原验收义务。ROS2 SDK 的首版按自身依赖交付，M13 再核与新 IPC 的组合。

| 事项 | 当前状态 | 下一步与交付条件 |
|---|---|---|
| ACE / AGE 收据与批量回归 | 987 **9/9**、1068 **17/17**、AG-031 **10/10**、1336 **6/6**、1337 **10/10** 已归档。AV 628、AC 530、A2R 545 项通过。 | [Windows 联合复审](reviews/1336-windows-joint.md) · [批量回归台账](plans/.last-batch-regression.json) |
| Windows 应用与发行 | 1324 **6/6**。v12 桌面启动与关闭 **29/29**，业务及恢复另验。 | 1336 已接收 Windows 分项，公开 RS 业务 28/28。1328 的首帧与 180 的双轨独立计数。[Windows 补验](plans/archive/1324-m2-windows-app-acceptance.md) · [OS-095 基线](../../auto-os/docs/plans/archive/095-ace-candidate-a2r-audit.md) |
| Linux 发行版与 App | [1325](plans/archive/1325-json-as-bool-assembly-abi.md)、[1329](plans/archive/1329-notes-merged-backend-assembly.md) 与 [AutoUI 181–185](../../auto-ui/docs/plans/archive/181-notes-native-frontend-codegen.md) 提供 ABI 和 Notes 基线。早期安装、回退、交互记录只覆盖各自输入。 | M3 在专用 Linux 环境重验 Counter／Notes × 独立窗／RQ 四格，含键盘激活、中文输入、保存重开与退出回收。同版 ISO 核空盘安装、硬盘启动、更新、回滚和失败恢复。 |
| ROS2 SDK | 1007–1010、1339–1345 已归档，已交付初步 SDK、工程端点与自定义接口验证。 | 1018 → 1019 → 1011 → 1012 验官方示例、工作流、Aunix、设备和质量预算。M8 核新引擎，M13 核 IPC，最终按候选身份复验。[专项路线](design/strategy/ros2-sdk-delivery-roadmap.md) |
| 正式版本联合验收 | M13 后汇合 M1～M13 全部适用结果与 ROS2 专项。 | 冻结各仓提交、依赖与产物校验值，逐项核支持范围和批准延期，补验跨仓组合并完成独立复审。按发布流程签收和打标。 |

<a id="7-v06路线阶段与拆分边界矩阵2026-10-16"></a>

ROS2专项新增发布义务按Design57 R06-01..12独立验收，并纳入正式v0.6联合范围；未通过不得由bridge demo冒称SDK完成。Windows M2、Linux 与发行版 M3 分别签收，ROS2 专项不能替代主线验收。

## 旧版规划

旧文档中引用的十方向矩阵、早期日历和历次调整保存在[快速发布前的规划稿](roadmap-v0.6-2026-11-10.md#7-v06路线阶段与拆分边界矩阵2026-10-16)。正式版范围以本页 M1～M13、ROS2 SDK 专项与联合验收清单为准。
