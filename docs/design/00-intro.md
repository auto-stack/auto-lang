# Auto Language 设计文档总览与索引

## v0.6 联合设计（2026-12-13）

**2027-01-01 · [Design 88 · M10 编译期执行、反射与受控生成](88-v06-amp-comptime-and-generation.md#m10)**　承接 [Design 86 的 M9 最终收官边界](86-v06-typed-instances-and-task-lifetimes.md#m9-final)，规划冻结复合值、只读查询、生成回检与跨目标缓存。[总路线](strategy/v06-m9-m13-delivery-roadmap.md)维护分案和验收顺序。

**2026-12-30 · [桌面 AC、A2R 向 AACE 交接](78-v06-aace-and-product-architecture.md#desktop-parity)**　[候选顺序与实窗验收](strategy/v06-m9-m13-delivery-roadmap.md#desktop-parity)覆盖语言、生成器和 AutoUI 的分工。

**2026-12-30 · [Design 87 · AACE 纯 Auto C 后端（AA2C）分层架构与双轨齐平路线](87-aace-aa2c-architecture.md)**　在 AACE 中与 `aa2r/` 并列建立纯 Auto 实现的 `aa2c/`（消费 `auto.hir.checked/1` 受检 HIR 产出 freestanding C11），按最简基础语句→Foreign MCU 内核→Record/Text→Collections→ESP-IDF 官方示例对拍五阶段推进，详见[AA2C 交付路线](strategy/v06-aa2c-delivery-roadmap.md)。

**2026-12-30 · [Design 86 · 泛型实例、任务和消息的生命周期](86-v06-typed-instances-and-task-lifetimes.md)**　[M9 产品首批提案](86-v06-typed-instances-and-task-lifetimes.md#m9-product)列出主线已有实现、预研结果和本批接入边界。[M9～M13 研发路线](strategy/v06-m9-m13-delivery-roadmap.md)维护依赖及进度。

**2027-01-01 · [Design 85 · AACE 原生优化](85-aace-native-optimization.md)**　先做 Auto 中端，再考虑机器后端。[编译器优化](strategy/v06-ace-performance-roadmap.md#parallel)与 M9～M13 并行，专项内部按依赖推进。

**2026-12-24 · AACE 研发与切换。** [M4～M8 仅 Spark 签收](78-v06-aace-and-product-architecture.md#platform-scope)，[M5 实现选择](78-v06-aace-and-product-architecture.md#ace-impl)与执行后端分开。[M8.5](strategy/v06-m4-m13-platforms.md#m85)按 Spark、ARM64 来宾、Windows、x64 来宾、正式替换的顺序验收。

**2026-12-21 · M4 提前开展**　[Design 78 的独立研发线](78-v06-aace-and-product-architecture.md#aace-dev)与[生成式前端](78-v06-aace-and-product-architecture.md#generated-frontend)规定 AutoParser、AACE 和领域实现的职责。[首批基础](strategy/v06-m4-delivery-roadmap.md#spark-first)之后，[第二批工程与事件验证](strategy/v06-m4-delivery-roadmap.md#spark-second)按[生成模块的消费边界](78-v06-aace-and-product-architecture.md#m4-generated-consumers)在 Spark 独立开展。

**2026-12-26 · M6 规划**　[M4 已合流](strategy/v06-m4-delivery-roadmap.md#mainline)，[M5 已有条件联合签收](strategy/v06-m5-delivery-roadmap.md#signoff)。[Design 78 §3.1](78-v06-aace-and-product-architecture.md#m6-gate) 提出 M7 领取服务的条件。[M6 分批路线](strategy/v06-m6-delivery-roadmap.md)列出服务清单、Gen1 外部调用、宿主诊断、原生异步及后续验收。

**M4 收尾与 M5 首批**　[Design 78](78-v06-aace-and-product-architecture.md#m4-exit-m5-start)说明宿主接入条件与四个可先验证的工程问题。[M4 收尾顺序](strategy/v06-m4-delivery-roadmap.md#closure)与 [M5 首批排期](strategy/v06-m5-delivery-roadmap.md#spark)分别维护依赖和验收。

[M3 Wave 2 交接设计](78-v06-aace-and-product-architecture.md#m3-wave2)定义语言修复、AV/RQ、A2R 整包发布和两类安装的边界。各仓计划及可并行条件见 [Wave 2 实施路线](strategy/v06-m3-wave2.md)。

[M3 Wave 3 语言设计](78-v06-aace-and-product-architecture.md#m3-wave3-language)规定函数组合、编译期错误、模块全局和标准库的验收边界。[语言线实施路线](strategy/v06-m3-wave3-language.md)列出 1362～1369 的并行顺序、共享文件及交接条件。[W3 联合排期](strategy/v06-m3-wave3.md)说明语言、平台、镜像和首批应用如何接续。

[M3 Wave 4](78-v06-aace-and-product-architecture.md#m3-wave4)规定取消、关闭、错误和外部回调的所有权。[Wave 5](78-v06-aace-and-product-architecture.md#m3-wave5)定义三端复验与同源比较。[W4/W5 联合排期](strategy/v06-m3-wave45.md)给出各案入口、并行条件和交接次序。

[Design 83 · DGX Spark 与 ARM64 原生 Linux](83-spark-native-linux-and-arm64.md)定义构建宿主、输出目标和执行机，覆盖 AV、A2R、直接 AC、FFI、AutoUI 和应用交付。[M3.5 路线](strategy/v06-m35-delivery-roadmap.md)与 M3 并行。[X0 三机部署](83-spark-native-linux-and-arm64.md#transfer)与 [X1～X4](strategy/v06-m35-delivery-roadmap.md#cross)共同支持 Spark 到 x86-64 Aunix 的应用交付。[C 开发通道](../guides/m35-spark-execution.md#dev-tunnel)已完成命令行验证，正式交付保留 B 主 A 备。[第二批四案](strategy/v06-m35-delivery-roadmap.md#batch2)在 Spark 推进原生 AV 窗口、A2R 开发包与 AC 对象和启动。

[M3～M13 开发与双平台交付](83-spark-native-linux-and-arm64.md#windows-acceptance)规定普通案只在 Spark 实施，AACE 延至 M8.5 集中迁移。[M3.5 D 线](strategy/v06-m35-delivery-roadmap.md#d-route)迁移工具，[L 线](strategy/v06-m35-delivery-roadmap.md#local-linux)验证 Weston 与 ARM64 KVM，[M4～M13](strategy/v06-m4-m13-platforms.md#windows-acceptance)按里程碑验收。

[M4～M13 开发机与目标平台](strategy/v06-m4-m13-platforms.md)按[整体设计的平台范围](78-v06-aace-and-product-architecture.md#platform-scope)分列 ARM64 与两组 AMD64 责任。[现有计划核查](../v06-plan-impact-2026-12-19.md)标出可迁任务与保留条件。

[Design 81 · Q0 测试成本与一分钟日常回归](81-q0-test-cost-and-daily.md) 定义 M3 前独立专项的计时、覆盖与长期预算。进度见 [Q0 路线](strategy/q0-test-optimization-roadmap.md)。

[Design 80 · 动态数组、借用切片与定长数组](80-array-types-and-slices.md) 定义 `[]T`、`Slice<T>`、`[N]T` 的关系与兼容策略，拟从 [M3-A](../roadmap-v0.6.md#array-types) 分期实施。

[Design 82 · 定长数组类型 `Array(len, elem)`](82-fixed-length-array-type.md) 把 Design 80 §3.3 的定长数组落成独立类型：长度进入源码类型、HIR、MIR、语义层与所有指纹，值复用列表缓冲；自底向上分四期（MIR 与线格式 → 前端与降层 → 三个代码生成后端 → 混合维度与收尾），待确认后实施。

[Design 84 · 语言级高精度十进制类型 `Decimal`（任意精度 `BigDecimal`）](84-decimal-bigdecimal-type.md) 定义任意精度十进制类型 `Decimal`、`m` 后缀精确字面量、完整算术/比较/一元负号运算符重载与任意精度数学函数；沿 PLAN-1124 按需嫁接与 PLAN-1136 运算符降层实现零 FFI、多后端原生支持。

[Design 78 · 整体设计与 ACE 自举接管](78-v06-aace-and-product-architecture.md)统一语言、三条执行路线、AGE 服务与恢复边界。[内存安全和 AMP 的阶段交接](78-v06-aace-and-product-architecture.md#safety-amp)规定自举前后的复验范围。[M3 Aunix 交付边界](78-v06-aace-and-product-architecture.md#m3-aunix)规定 AV 开发、A2R 发布和 AC 同源对照。[M3 分波路线](strategy/v06-m3-delivery-roadmap.md)维护计划与依赖，[M1～M13 交付路线](../roadmap-v0.6.md#joint-milestones)维护版本进度，[跨仓计划核查](../v06-plan-impact-2026-12-13.md)记录在途交接。

当前配置迁移设计：[ACE M2-B配置文档求值与982合同](ace-config-document-evaluation.md)（2026-11-17，target-state；982原B-CONFIG承接共享前门/AV/公开owned接口及Man消费，复用969/979，不新增Plan。已交A保持，能力未实施）。

## AGE M2三路线当前入口（2026-11-17，仅规划）

| 设计 | 范围 |
|---|---|
| [统一strategy](strategy/age-m2-three-route-strategy.md) | R1生产UI替代、R2首批后2D/3D增强、R3新版AutoForge；A/B和三波有向交接 |
| [共同架构](autographics/age-m2-three-route-architecture.md) | 单一Schema/Node、typed资源/事件/FFI、阶段来源与真实验收边界 |
| [AGE UI 事件调度、异步 API 与按需查询](61-age-ui-async-and-viewport-query.md) | 设计 61 r1 待审，025 验证调度和 API，029 验证视口到后端的按需查询 |
| [引擎详细合同](../../../auto-ui/docs/design/autographics/age-m2-engine-extension-contract.md) | UI099–102四有界AV合同；AC/A2R由981/1068既有owner承接，AG031增量required |
| [AutoForge产品架构](../../../auto-forge/docs/design/architecture.md) | 工程/源码往返/隔离预览/恢复/Agent不可信提案；新仓独立产品 |
| [AutoForge首批执行路线](../../../auto-forge/docs/strategy/roadmap.md) | 001→002→003先AV整包，004先AC阶段再A2R，不反卡985/A或AG031 |

UI080已归档10/10，保有限单方向光/硬阴影的实际已交范围；旧M3/M4文件名和下方日期状态为历史映射，当前调度以上述入口及Plan实际正式来源为准。

> 本文档是 `docs/design/` 的总入口，索引树内**全部**文档并标注分类与状态。
> 整理历史：2026-06-15 首次体系化（14 章版）→ 2026-08-28 Plan 467 全量重整 →
> 2026-08-28 Plan 468 需求级文档去序号化、按模块归位 →
> 2026-09-04 Plan 543 建立知识库生命周期与 current/target-state 分层。

当前多路线排程入口：[ACE各路线计划总览与执行顺序](strategy/ace-route-plan-map.md)（2026-11-14；语言、标准库、测试质量、Python、ROS2、UI/AGE、产品迁移、AAC及ASE的计划主归属与批次依赖）。

---

## 知识资产分层（先读这个）

完整职责和 canonical-source 矩阵以
[Design 27：Knowledge Base Lifecycle](27-knowledge-base-lifecycle.md) 为准。目录层仍保持
Design / Specs / Plans 三个主入口，ADR 位于模块架构文档，Generated Catalog 由后续工具生成。

| 层 | 目录 | 职责 | 回答的问题 |
|---|---|---|---|
| **设计层** | `docs/design/`（本目录） | 意图、方案、取舍、历史素材 | "为什么这样设计 / 打算怎么做" |
| **账本层** | `docs/specs/` | 现状知识（project/module 树 + 6 段 spec ledger） | "现在是什么样、关键入口在哪" |
| **过程层** | `docs/plans/`（active + `archive/` 438 篇） | 一次开发任务的完整时间线叙事 | "某次改动是怎么做的" |

各层互相**引用**不复制：设计文档描述意图并链接 specs 现状；specs 描述现状并溯源 `(plan-NNN)`；
plans 记录过程并在收尾时经 `/auto-plan:merge` 把知识沉淀回 specs（范式详见
[Design 27](27-knowledge-base-lifecycle.md)、[autoplan-spec-ledger.md](autoplan-spec-ledger.md)
与 [specs/README.md](../specs/README.md)）。

---

## 新增设计文档的归位规则（Plan 468 确立）

写新设计文档前先定性：

| 定性 | 判据 | 去向 |
|---|---|---|
| **域级章** | 覆盖一个大的技术域、长期伞形视图（如类型系统、UI 架构、知识生命周期） | 根级拿号（下一可用章号 **59**——39–44 为编译器语法、cache、ABI、语义与AC/AV及数据域章；45 为 AutoGraphics；46 为跨生态 CAP；47 为 AutoUI 应用架构；48 为 UI 领域模型与 lowering 终态；49 为 native 单源 MIR lowering；50 为 AutoWeb 服务框架与仓库边界；54–56 为标准库/ACE M2，57 为ROS2 SDK，58 为Python标准语法互操作），在本索引登记 |
| **需求级/专题设计** | 服务于某条需求线或专题（特性、轨道、规范、研究输入） | 进对应模块子目录（`autoui/`、`blueprints/`、`strategy/`…），**slug 命名不带号** |
| **流程体系类** | 开发范式、知识体系、流程设计 | 根级不拿号（与 `plan-spec-hybrid-model.md`、`autoplan-spec-ledger.md` 同列） |

**封存号说明**：17–19、21–26 已被历史文档用过并随 Plan 468 归位（对应关系见各子目录），
**不再复用**——历史文献中的"Design NN"靠各文档头部的归位注记溯源。
注：`autoui/desktop-shell.md`（Design 25，曾用名 AutoShell/25-autoshell-dsl-unified-shell）已归位转正式
`autoui/`，届时 25 号一并封存。

---

## 分类总览

文档数量不再作为手工维护的架构事实；当前数量和目录清单应由后续 Generated Catalog 生成。

| 分区 | 数量 | 内容 |
|---|---|---|
| 一、语言核心 | 10（01–10） | 从源码到执行的语言本体设计 |
| 二、应用框架与生态 | 5（11–15）+ 1 子目录 | Shell / 并发 / 网络 / 开发工具 / AI 基础设施；标准库运行时方案见 Design 33，文档与在线体验线设计归 `documents/` |
| 三、AutoUI 与 App 生成域 | 2 章 + 2 子目录 | 域级章 16/20；需求级设计归 `autoui/`（10）与 `blueprints/`（4） |
| 四、流程与知识体系 | 1 个域级章 + 2 个根级专题 | Knowledge Lifecycle、AutoPlan 账本、Plan+Spec v1 |
| 五、战略路线图 `strategy/` | — | 生态版图伞形（三市场框架）/ Rust 脚本层 / 消费者 parity / C·Web·鸿蒙·Mobile·ROS2·Native·第三代互联网(Godot) 生态 / Python parity / Rust 库复刻 |
| 六、专题诊断（根级） | 4 | 方言体系诊断、VM 调试、ASH 设计总览（外仓主题）、[管道算子 `\|>`](pipe-operator.md)（讨论稿，Plan 514 衍生） |
| 七、附录 `forge/` | 5 | AutoForge（已迁 auto-os 生态） |
| 八、历史素材 `raw/` | 67 | 早期原始设计草稿（只读参考） |
| 0 | — | 原在途 `25-autoshell-dsl-unified-shell.md` 已归位为 `autoui/desktop-shell.md` |

> 历史文档曾维护人工“对账公式”；该公式随目录演进已失效，不再作为完整性门禁。

---

## 一、语言核心（01–10）

```
源码 (.at)
  ├─ 词法/语法 ──→ 10-language-syntax.md
  ├─ 类型系统 ──→ 02 / 03 / 04
  ├─ 编译管线 ──→ 01 / 09
  ├─ 数据结构 ──→ 07
  └─ 执行后端 ──→ 05（VM 解释）/ 06（a2c/a2r 转译）
```

| # | 文档 | 主题 |
|---|------|------|
| 01 | [Architecture](01-architecture.md) | 编译器管线、核心组件、AIE 增量编译 |
| 02 | [Type System](02-type-system.md) | 类型修饰符、推断、泛型、字符串、枚举、联合 |
| 03 | [Error Handling](03-error-handling.md) | Option/Result/Panic、May\<T\>、后缀操作符 |
| 04 | [Memory & Ownership](04-memory-ownership.md) | ACE 静态检查、确定性回收与未来语言设计。[内存长期路线](strategy/auto-memory-roadmap.md)维护验收进度，分配策略见 [Storage 专题](memory/storage-and-allocation.md) |
| 05 | [VM & Runtime](05-vm-runtime.md) | ABC ISA、ART、AutoVM、MicroVM、并发模型 |
| 06 | [Code Generation](06-code-generation.md) | a2c、a2r、a2ark、a2jet、AutoGen、ASTL、FFI |
| 07 | [Data Structures](07-data-structures.md) | Node、Atom、Obj、ListData、存储式列表 |
| 08 | [UI Systems](08-ui-systems.md) | AURA、场景编程、设计令牌、前后端通信 |
| 09 | [Compiler](09-compiler.md) | AIE、AutoCache、DCE、comptime、CLI、AI 原生 |
| 10 | [Language Syntax](10-language-syntax.md) | 点号表示法、函数、位运算、OOP、模块系统 |
| 46 | [CAP System 跨生态架构](46-context-profile-capability-cross-ecosystem.md) | Draft 0.2讨论重建：场景/profile/能力推导、求解、库/包裁剪、ACE及backend；ACE与基础AutoGraphics完成后实施 |

## 二、应用框架与生态（11–15）

| # | 文档 | 主题 | 备注 |
|---|------|------|------|
| 11 | [Shell Tools](11-shell-tools.md) | AutoShell/ASH、coreutils、SmartCmd、管道 | 主体已迁独立仓 `../auto-shell` |
| 12 | [Concurrency](12-concurrency.md) | Task/Msg Actor 模型、async/await、.go 运算符 | |
| 13 | [Networking](13-networking.md) | HTTP Server 标准库、async I/O、JSON/url | |
| 14 | [Developer Tools](14-developer-tools.md) | LSP、Web Playground、AutoLab、MCP Server | Playground 细化设计归 [documents/](documents/README.md) |
| 15 | [AI Daemon Infrastructure](15-ai-daemon-infrastructure.md) | AutoOS 共享 LLM Harness、并发仲裁、Key Vault | 跨仓主题，实现在 auto-os 生态 |
| 28 | [Rust Interop Architecture](28-rust-interop-architecture.md) | Auto↔Rust 互操作：类型信息生命周期铁律、三时刻能力模型、编译预言机原则、430 管线实勘、双轨迁移模式 | 2026-09-07 立档；源 musk VM 轨 JSON 桥追问的全链定案，PLAN-591 的架构依据 |
| 31 | [AutoScape / AutoWeb](../../../auto-scape/docs/design/31-autoscape-autoweb.md) | Auto 原生浏览器与统一应用寻址运行时 | 正文已迁至 AutoScape 仓（2026-11-25） |
| 31 专题 | [AutoScape 浏览器外壳](../../../auto-scape/docs/design/autoscape/browser-shell.md) · [AutoWeb 服务与访问协议](../../../auto-scape/docs/design/autoscape/autoweb-service-protocol.md) | 原生浏览器七区、导航与收藏，HTTPS 上的 Auto 原生发布与服务绑定 | 正文已迁至 AutoScape 仓（2026-11-25） |
| 33 | [Stdlib Runtime & HTTP](33-stdlib-runtime-and-http.md) | 标准库多后台实际装配、AutoUI API 拓扑、Axum/VM owner 与 HTTP/task 分阶段路线 | 696–738 主线及 751/755 修复已交付；v0.6 下一项 776 返回资源/异步终值 drafting；剩余四阶段见进度审计 |
| 34 | [VM Store 所有权与 Handler 阻塞纪律](34-vm-store-ownership-and-handler-discipline.md) | 决策工件：段执行/actor 双形态下的 store 所有权（Erlang vs Go 式）与 handler 阻塞纪律（类型化 vs ui_lint+段切预算）两案对比、迁移面评估与裁定建议 | 📝 决策工件（PLAN-702 T-07 产出，待用户裁定；不含实现） |
| 50 | [AutoWeb服务框架与仓库边界](50-autoweb-service-framework-and-repo-boundaries.md) | 独立auto-web仓首期：Web/语言/Man/UI职责、HTTP生成与运行、测试发行、Blog消费及885/887/888交接 | target-state r3（2026-10-30）；890实施/完整交付→[auto-ui/014结构收口草案](../../../auto-ui/docs/plans/archived/014-ui-man-structure-closure.md)→按007原门推进；014仅规划 |
| 53 | [独立构建边界与生成Cargo产物治理](53-independent-build-and-generated-cargo-governance.md) | 905/906/910/918与930有限交付；§8共享生成workspace承接910、对比既有共享target的新增收益 | 2026-11-06；942 drafting/r2，四项设计问题已修订、待定向复审；研究与生产接入均未执行 |
| 54 | [Auto 标准库语义与 ACE 接入合同](54-stdlib-semantics-and-ace-integration.md) | 统一公共 API、语义/兼容合同、分层 runtime/宿主、ACE 装配/增量/恢复与领域迁移 | 943/944/947已归档；945/946/948按各Plan，M1正式tag已存在；完整CAP保留原门 |
| 55 | [ACE M2完整语言、标准库与产品替换](55-ace-m2-complete-language-and-product-replacement.md) | 全语言四端、Schema/AutoUI/AGE、全库/全应用迁移及退役；[执行路线](strategy/ace-m2-delivery-roadmap.md) | target-state r4（2026-11-09）；§1.1规定标准库准备的M1-TAG门；完整FFI/新库增补见Design56 |
| 56 | [ACE M2完整FFI与新版标准库](56-ace-m2-ffi-and-native-stdlib.md) | 自动C/Rust binding/shim、四端适配、默认Auto标准库、#if/#is平台选择、组织装配/加载与最终安装门 | proposed r13（2026-11-16）；1039–1043已归档；§0.7明确Linux延期与普通库自有实现，完整库在建 |
| 57 | [Auto ROS2 SDK](57-auto-ros2-sdk.md) | 接口、运行语义、工具链与 v0.6 验收矩阵 | [初步 SDK 已交付](../specs/ros2-sdk/project.md)，后续见[专项路线](strategy/ros2-sdk-delivery-roadmap.md) |
| 59 | [AAC编译器主体与原生自举](59-aac-native-bootstrap-and-compiler-subject.md) | 主体范围、CS/CL两轴、语言与库、显式后端/AV桥、代际验收；[执行路线](strategy/aac-delivery-roadmap.md) | 2026-12-06 补 §10，1252 承接 1142 语言差额，1143 独立认证 |
| 60 | [ACE Rust 路线](60-ace-rust-route.md) | AV/RS 普通工程、`*.rs.at` 标准库、纯 Rust A2R 和 v0.5 接管 | 2026-11-20 规划，1113–1117 按 AV/RS → A2R 推进 |
| 62 | [ACE 宿主回调车道](62-ace-host-callback-lane.md) | Shell 宿主回调走平台操作车道、脚本侧动态记录、会话文本 | 2026-11-28 规划，1150 交付阶段 1；承接 auto-shell PLAN-084 |
| 72 | [ACE 模块化标准库演进与全能积木体系](72-ace-modular-stdlib-evolution.md) | Wave 1–4（`PLAN-1218..1235`）五层正交积木体系、61 模块矩阵与零开销裁剪审计 | `archived`（11/11 已全部落主） |
| 74 | [ACE 标准库二期演进（Wave 5 – Wave 7）](74-ace-stdlib-phase2-wave5-to-wave7.md) | 对标 C/Go/Zig/Rust 补强 L0 数值/位运算/格式化/PRNG、L0/L2 错误与测试框架、L2 有序容器/Iter、L1 线程/网络全家桶与六端全绿闭环 | `completed`（Wave 5–7 + `PLAN-1248`/`PLAN-1250` 已全部 `archived` 落主，冻结 97 模块） |
| 75 | [ACE 标准库三期演进（Wave 8 – Wave 11）](75-ace-stdlib-phase3-wave8-to-wave11.md) · [M2 路线 §45](strategy/ace-m2-delivery-roadmap.md#45-三期标准库演进wave-8--wave-13design-752026-12-07) | 优先推进 Wave 8 全后端 L1 对齐（`A2PY` 157/157、`A2C`/`A2TS` 纳入与清债、`macOS`/`AV-C` 扩展），后续规划 Wave 9 高阶格式/数值/协议、Wave 10 MCU/CAP 与 Wave 11 工具/可观测性/真实 DB 发行闭环 | `active`（2026-12-07 建档；Wave 8 优先待取号） |
| 63 | [AC 组件宿主接缝](63-ac-autoui-native-host-seam.md) | AutoUI 源到 AC 机器码的可加载模块、状态根与宿主派发面；AV 侧已有面复用、三件接缝取舍 | 2026-11-29 规划，1160（编译器侧）/1161（宿主侧）承接；1097 保留收据签发 |
| 64 | [ACE 语言源直达原生 PE](64-cst-language-native-bridge.md) | 复用 AV 语言前端与共享 Typed MIR，把同一 Auto 源编到 ace-native 真实 PE；族覆盖矩阵与分阶段收口，面域（脚本入口/文本返回值/FFI）另立 | 2026-11-29 规划，由 PLAN-1144 的 604 条具名缺口与用户裁定驱动；1163（桥接）/1164（语料扩容）承接 |
| 66 | [AC 状态根的 `List` 状态载体](66-ac-list-state-carrier.md) | 根车道 `List` 模型字段：handle cell、epoch 释放、宿主长度/逐元素读回协议、元素形状准入 | 2026-11-30 设计草案（L2，待评审；承接 PLAN-1097 T-03 与 D-1166-01，实施见 PLAN-1167） |
| 65 | [AC 原生模块的实例状态](65-ac-native-instance-state.md) | owned 状态根与状态根作首参入口：`str` 字段的持久化/读写/释放，record 按原页形状；错误出口不结束宿主 | 2026-11-29 设计草案（L2，待评审；承接 Design 63 §8 与 1097 r14） |
| 67 | [AC-HOST 服务面](67-ac-host-service-face.md) | 状态根车道的宿主服务分两层：模块内值服务（`json.*` → 集合运行时 `mn_json_*`）与宿主态服务（`back.api` Http、部件 action → 受控回调表，与 await 桥合并设计） | 2026-12-01 设计 r2（r1 评审 `needs_revision` 后修订）；**A 层已落地**（PLAN-1097 T-03c，与 AV 逐字节一致）；B 层另立计划、独立评审 |
| 68 | [AC 原生语义面加法决策](68-ac-native-scheduler-and-unwind.md) | 语言调度路由（lane 表 + 宽整数 tag）、错误展开（失败值 + 显式分支，无 landing pad）与剩余指令族的取舍、分母冻结与具名边界 | 2026-11-30，PLAN-1170 T-01 决策记录；承接 Design 64 与 1163 冻结的 359 条具名缺口 |
| 69 | [AGE 对象值域与递归记录承载](69-age-object-value-domain-and-recursive-records.md) | 对象字面量值域的 `Object(Dyn)` 单元素型限制、`DynType` 有限物化树与递归记录的三条候选路线 | 2026-12-01，PLAN-1097 D-1097-26 定位；草案 r1 待评审 |
| 70 | [Auto Plugin Engine（APE）](70-auto-plugin-engine.md) · [交付路线](strategy/ape-delivery-roadmap.md) | Auto/Atom 声明、渐进载荷光谱、双向宿主 ABI、安全点热更、AutoUI 面板与跨端插件市场 | 2026-12-22，设计 r4（首期～Wave VI 与 PLAN-1333 已全部交付归档，新增 Wave VII ParserGen CST + Tier A 轻量语言智能架构） |
| 72 | [ACE 模块化标准库演进与全能积木体系](72-ace-modular-stdlib-evolution.md) · [M2 路线 §43](strategy/ace-m2-delivery-roadmap.md#43-字节流交付后的标准库扩充2026-12-02) | 五层正交积木架构（L0–L4）、六大能力缺口、四波演进路线与 Wave 1（PLAN-1218～1220） | 2026-12-04，proposed r1（Wave 1 已立项 `drafting`） |
| 73 | [ACE M2-B 公共能力差额与实施边界](73-ace-m2b-parity-closure.md) | 直接 AC 前端、原生运行时与包标准库，以及 A2R、W2 和固定门禁的交付边界 | 2026-12-04，proposed r1，候选实现按各计划的审计结果确定 |

专题设计：[ACE原生平台I/O：Windows/Linux无libc基础库](stdlib/native-platform-io.md)——Draft 0.7（2026-11-16）；Zig/Go固定源码、Windows DLL装载/按需加载、直接syscall及Auto算法分层；1039–1043已交，Linux后续分支先实现不测试，1061隔离入口、1063待环境完善后验证。

专题设计：[标准库后端覆盖与单AV多provider](stdlib/backend-provider-coverage.md)——Draft 0.5（2026-11-16）；六主路径及原A2C、平铺来源/#in；普通math/io/net/JSON自有Auto实现，高级外部引擎显式FFI，Linux完整分母延期移交1063，Windows覆盖保持。

专题设计：[标准库原生 FFI 依赖分发与本地加载架构](stdlib/stdlib-native-ffi-distribution.md)——Draft 0.1（2026-12-08，用户裁定）；每模块先固定最优默认实现（暂缓 `pac.at` 切换）、JSON 自研收口，供给层（环节 1：Offline 安装包预置优先 → Online `auto-man` 云端拉取扩展）与消费层（环节 2：统一本地发现/校验/加载）解耦，待立项实施。

**模块子目录**：[documents/](documents/README.md)——文档与在线体验大模块（website/书籍/Playground
线的需求级设计，slug 命名不带号；域级概要章待目录整体重组时补立，2026-09-07 用户裁定）。

在线体验演进：[Website 在线体验与 UI Playground](documents/website-interactive-experiences.md)——2026-10-01 用户确认方向；v0.5 介绍/截图、v0.5.1 Web 桌面/app、Auto→Vue 预览和分批数据适配，待实施。

## 三、AutoUI 与 App 生成域

**域级章**：

| # | 文档 | 主题 |
|---|------|------|
| 16 | [App Generation & AI Authoring](16-app-generation-and-ai-authoring.md) | Rung 1–5 分层战略、AI 生成工作流（域战略伞） |
| 20 | [AutoUI Separation Architecture](20-autoui-separation-architecture.md) | AutoUI 分离架构：a2ui/ui_gen/host 分层（域架构锚点） |
| 29 | [AutoUI Style & Theme System](29-autoui-style-theme-system.md) | 样式抽象与主题系统：ThemeRegistry 单一值源（partial override/extends 派生/hot-switch）+ style recipe 编译期组合宏；取代原 Design 19 值层（2026-09-09 立档） |
| 32 | [AutoUI Repo Extraction](32-autoui-repo-extraction.md) | AutoUI 仓分离总方案（三件套+双插件缝）：方言插件（Dialect trait 补完）+ auto-man cargo 式插件缝 + 五阶段拆仓路线 + 函数级迁移勘定账。📝 方案稿（2026-09-20 立档待评审；DEBTS `拆仓-候选` 登记，下一版规划实施） |
| 38 | [AutoUI Features & System Services](38-autoui-features-and-system-services.md) | Widget / Blueprint / Feature / App 与横向 System Service：功能包命名、分散 UI 贡献、scoped 命令/状态、裁剪与跨 App 复用、服务治理、编辑/知识能力纵向抽取。📝 调研与架构草案（2026-10-14；未冻结/实施） |
| 47 | [AutoUI State, Design & Feature Architecture](47-autoui-state-design-and-feature-architecture.md) | 原RFC输入；2026-11-04在auto-ui立041实例/042 Reload研究，主题045–047按038实测接续；未实施新Feature/Service |
| 77 | [AutoUI Compiler 切 ACE 前端与旧前端清零架构](77-autoui-compiler-ace-frontend-cutover.md) | `auto-ui-dialect`/`auto-ui-compiler`/`auto-lsp`/`auto-ui-{runtime,tools}` 切 ACE CST+IR，`ace-a2x-rust` 承接 Web 库发射并物理删除 `rust_backend/` 与 `auto-lang-core`/`auto-ast`/`auto-lex`/`auto-parser-api` | frozen (PLAN-1320 T-00，2026-12-10) |

**需求级设计子目录**（各篇头部有归位注记，保留原 Design NN 对应）：

- [AutoScape：基于 ACE / AGE 的原生 UI Gallery](../../../auto-scape/docs/design/strategy/autoscape-native-gallery.md)（正文迁至 AutoScape 仓）

- [ASE M0 最小原型实施路线](../../../auto-scape/docs/design/strategy/ase-m0-delivery-roadmap.md)（正文迁至 AutoScape 仓，含 M0 历史收据和产品后继排程）

- [`autoui/app-presentation-host`](autoui/app-presentation-host.md)（App 呈现宿主：Region/Section/Surface 声明、Feature UI 目标绑定、灵活布局与整页栏目，Design 38 前置设计，2026-10-14 draft）

- [`autoui/`](autoui/README.md)（需求级设计 + 索引）：shared-store(原18)、theming(19)、
  examples-app-track(21)、base-styles(22)、virtual-desktop(23)、desktop-shell-and-launcher(24)、
  a2ui-composer-analysis(原25)、image-viewer-pipeline(Plan 547)、025-gap-enumeration(16a)、
  **vm-frame-budget(VM 帧预算/空转渲染，PLAN-650 设计层)**、
  **vm-loading-responsiveness(VM 加载响应性、CPU 段预算与 Init 调度，PLAN-708 r2 提议)**、
  **component-time-and-events(嵌套组件时间源/多层交互契约，PLAN-652 设计层)**、
  **universal-scroll-architecture(通用滚动架构 ScrollPane/ScrollContent 契约，设计先行 draft；Phase A+B+C 已立项 PLAN-656)**、
  **editor-kernel(编辑器内核：rope 单写者版+统一 delta+back 分块读，PLAN-673 T-00 设计先行)**
  ——**L8 留架历史文档（归档不回改）；新增桌面程序设计一律落 auto-os
  `docs/design/`**（Stage B P-5 指针登记，2026-09-07；首例即 auto-os Design 01
  Stage B 迁移定案，资产去向见 [docs/plans/INDEX.md](../plans/INDEX.md)）
- [`autoui/autoui-mcp-test-fixture`](autoui/autoui-mcp-test-fixture.md)（AutoUI MCP 测试夹具协议，Plan 623）
- [`autoui/reader-runtime-prerequisites`](autoui/reader-runtime-prerequisites.md)（Reader 框架前置设计：原生验收→child-anchor→10MiB有限执行；PLAN-781/r2，单计划三阶段，drafting）
- [`blueprints/`](blueprints/blueprints-first-class.md)（4 篇）：blueprints-first-class(原17) 为 Blueprint 层主设计（PLAN-639 更名，原 blocks/），
  配套 agent-generation-workflow / blueprint-package-format / datasource-convention

**在途**：`25-autoshell-dsl-unified-shell.md`——桌面 Shell 的 AutoUI 统一层（细化 Design 23/24，
服务 463/464/465 shell-track），稳定后归位 `autoui/`。

## 四、流程与知识体系

| 文档 | 主题 | 状态 |
|------|------|------|
| [27-knowledge-base-lifecycle](27-knowledge-base-lifecycle.md) | current/target-state、canonical source、ADR/Spec/Plan/Generated Catalog 生命周期 | ✅ **现行 canonical design**（Plan 543） |
| [35-autodown-test-cases](35-autodown-test-cases.md) | AutoDown 统一文件用例、同源多后端 oracle、执行/比较/覆盖协议与渐进迁移 | 有限文件化基础788/852已交付；a2r日常金样/独立认证分轴，完整消费者覆盖待扩 |
| [AutoDown 文档式用例](testing/autodown-document-cases.md) | 同一文档内的 Auto 源码、VM 观测、多目标生成金样和 ACE 场景 | 作者格式已确认；[hello 范例](testing/examples/printing.case.ad)，[M2-A · PLAN-1002 四例对照试点](../plans/archive/1002-autodown-document-cases.md)待实施 |
| [模块选测与ACE成组执行](testing/module-selection-and-ace-batching.md) | 复用887义务清单建立模块/影响闭包、ACE独立与成组/组合表达式对照、逐项定位与实测推广 | target-state r1，PLAN-888草案；建议U887后优先质量支线，未实施，不取消全局冻结门 |
| [Cargo包与Rust模块固定测试分组](testing/crate-and-rust-module-tests.md) | 替换tm动态叶/顶级/自动闭包体系，固定源码职责组、原生并行、必要构建与存储生命周期 | target-state r1（2026-10-31），PLAN-896 r4吸收897；待确认，尚未实施 |
| [ACE测试框架与慢例归因](testing/ace-test-framework-and-cost-attribution.md) | 复用固定Cargo组/原生身份/现有计量的ACE接入与13项成本归因；M1净缺口归903 | target-state r3（2026-11-01），PLAN-893仅规划；不恢复tm/动态目录，不建第二runner |
| [共享文本源码与资源收口](strategy/shared-text-source-resource-contract.md) | T03局部Str替换、T05完整字节比较及AV/native真函数增量、资源/恢复与交接 | target-state r1，PLAN-894仅规划；复用现有profile/recipe，必要版本镜像同步，不依赖888/891/892整包 |
| [UI/Man结构收口边界](../../../auto-ui/docs/design/autoui/ui-man-structure-closure.md) | 主改面UI，Man CLI/Vue/Aura/renderer四面收口；890拥有Web、007拥有新主题/示例 | target-state r1，auto-ui/014 drafting0/11；U890→U014→按007原门推进；本轮只规划 |
| [36-ac-data-resource-expansion](36-ac-data-resource-expansion.md) | AC 文本/标量 record 扩面：类型与资源契约、内部 ABI 探针、并行分支与集成门 | 774/770/771/782有限合同已归档；本篇为历史共同设计，现状查Spec |
| [37-v06-modularization-and-repo-boundaries](37-v06-modularization-and-repo-boundaries.md) | v0.6 模块/仓界、宿主与项目模型解耦、结构/减法及交付门 | 831/832与841–844已归档；867等价出口在途，869/872/873及两个未编号结构包见[总路线v11](../plans/reports/v06-extraction-execution-roadmap.md) |
| [39-ac-incremental-syntax-and-language-platform](39-ac-incremental-syntax-and-language-platform.md) | Auto语言工具基础设施：Auto/Atom Grammar、CST/AST/HIR分层、ACE编译部署与插件、auto-edit/编码工具及可选语义LSP；复用增量/cache/有界工作集 | 📝 2026-10-22补长期定位与P1–P4路线；787有限实验已交付，完整通用产品未交付；本次仅设计 |
| [40-compiler-artifacts-and-cache-lifecycle](40-compiler-artifacts-and-cache-lifecycle.md) | 编译全阶段产物目录、HIR/MIR/ABC等查询/产物/页/装载四种粒度、持久格式与依赖验收；共享store/lease/预算及自动GC | 📝 目标态合同草案（2026-10-20补§3.2–3.6决策基线；参数/codec迁移待Plan冻结，现状查producer Spec） |
| [41-interface-metadata-and-foreign-abi](41-interface-metadata-and-foreign-abi.md) | AutoABI/Foreign IR/FFI分层；§12 CA-D正式拆937底座→938源调用→939资源/回调 | 三包仅规划；937可独立于929主体、H/采样分窗，938/939接稳定source事实；797仍candidate/descriptor3，M2现有host不免验 |
| [42-semantic-metadata-inference-and-comptime](42-semantic-metadata-inference-and-comptime.md) | v0.6语义meta/类型推导/泛型与AV驱动CTE；双期反射、runtime保留、统一查询/依赖及可缓存冻结结果 | 796/817有限语义与AV标量CTE已交付；完整泛型/meta/双期反射待扩面 §10正式规划934源码SQ/935有限实例/936源码AV CTE接线（均r2、未实施）；完整泛型与双期反射仍待扩面 |
| [79 · AMP · Auto's Unified Meta Programming](79-amp-unified-meta-programming.md) | 从编译期值、类型与语法到语义查询、契约、自动验证和证明编程 | 目标态提案。现行 CTE 见 Design 42，排期见 [AMP 长期路线](strategy/amp-roadmap.md) |
| [43-ac-av-typed-mir-and-abc](43-ac-av-typed-mir-and-abc.md) | ACE Typed MIR/ABC/CTE与增量；§18 A2C/Q4、§19 M2替换、§20 919–922、§21 native R02/R03/R05分包 | 📝 915/917/919/920已交付；921实施、922已有树；923故障/Place与924有限native闭包仅规划，三格分层关闭；M1含C、M2全替换为v0.6硬门 |
| [44-av-data-layout-place-and-ownership](44-av-data-layout-place-and-ownership.md) | AV布局、Place/owned、集合/闭包/Dyn；820–824扩面与825/826性能分工 | 📝 先798交付→优先828→其余ACE扩展；各Plan强制保留全链路增量，实际能力查Spec |
| [45-autographics-wgpu-engine-and-game-prototypes](45-autographics-wgpu-engine-and-game-prototypes.md) | wgpu 共同图形基础、2D/3D 游戏原型与生产集成边界；§13为M2有界运行对象/触发/新局事务拟议合同（882→883） | M1已交付；M2角色/相机与879纯迁仓已交付、源码权威auto-ui；880在途、882→883规划，生产AutoUI/HIR/ACE仍待相应成熟度门 |
| [autographics/m2-editor-and-public-game-prototypes](autographics/m2-editor-and-public-game-prototypes.md) | M2：编辑视口/游戏/Gallery、跨端与归仓门 | 设计v8；874/877有现场在途变化，875/878待交付，先核交接快照 |
| [autographics/m2-runtime-and-character-control](autographics/m2-runtime-and-character-control.md) | 公共角色/相机、同tick事务与并行消费/审计 | 设计v6；874→875与877/878依赖/写面保持，不由WIP推断交付 |
| [autographics/m2-gallery-and-capability-matrix](autographics/m2-gallery-and-capability-matrix.md) | C01..17、首12项顺序/难度/资源与平台维度 | 设计v4；877 executing/内容树已建，尚无内容交付证明 |
| [autographics/platform-architecture-and-research](autographics/platform-architecture-and-research.md) | 跨端/DOM/Canvas边界、XP-0..5研究步骤 | 设计v3；878仍drafting，其余候选，跨端未交付 |
| [autographics/tracking-handoff-2026-10-28](autographics/tracking-handoff-2026-10-28.md) | 长会话续接：已交付/在途状态、四Plan、并行树与固定pin、Gallery/跨端/归仓、M1标签身份差异 | 带日期快照；新会话先核最新Plan/owner，不接管或重复建树 |
| [autographics/repository-move-and-integration-gates](autographics/repository-move-and-integration-gates.md) | auto-ui承接AG实验源码与生产UI/ACE融合的分离门、时机和切源要求 | 候选建议：875实际交付后纯归仓可早于ACE；878只读评估，不启动迁仓 |
| [48-ui-domain-ast-and-lowering](48-ui-domain-ast-and-lowering.md) | UI owned领域模型、泛型领域解析、受检lowering与Core准入 | PLAN-841 架构合同 |
| [49-native-single-mir-lowering](49-native-single-mir-lowering.md) | 共享HIR→Typed MIR→native收敛、五旧profile覆盖/删除门、布局/身份/cache交接 | 868已交付；870/871待实施，不提前删除旧能力；保留verify资源分析 |
| [51-shared-a2x-and-hir-to-rust](51-shared-a2x-and-hir-to-rust.md) | 共享HIR→Rust/C；§16 CA-E／ARCH最终组合验收，正式PLAN-941 | 941仅规划；旧313/新Q4/ARCH完整AND、原认证差异显式阻塞；929/937已交，934..936及938/939按稳定接口单写接续 |
| [52-single-compile-profile-consolidation](52-single-compile-profile-consolidation.md) | 去UI依赖/测试feature/tm清退四计划均归档；全局profile测量目标不凭归档外推 | 2026-11-04交付记录刷新，后继930不重做拍平 |
| [autoplan-spec-ledger](autoplan-spec-ledger.md)（原 26） | auto-plan 四技能范式 + 6 段账本 + 路径映射 | ✅ **现行**（开发范式权威描述） |
| [plan-spec-hybrid-model](plan-spec-hybrid-model.md) | Plan+Spec v1 五环流程（2026-07-23） | ⚠️ 已被取代（诊断与反模式清单仍有效） |

## 五、战略路线图（`strategy/`）

2026-12-13 [AMP 长期路线](strategy/amp-roadmap.md)衔接 v0.6 既有元编程目标与 v0.7 契约验证候选，记录试点的准入条件与验收样本。

2026-11-19测试组织目标：[ACE按语言特性共享AutoDown语料](testing/ace-feature-organized-autodown-corpus.md)，由1078建立唯一作者/多后端检查/旧例迁移去重合同；仅规划，未移动实际用例。 AV专线当前只选AV，AC/A2X检查先#ignore，非AV未齐不阻AV，后续逐项启用。

2026-11-19 AV语言专线：[AV与AutoVM语言齐平设计、AutoDown测试与执行路线](strategy/av-autovm-language-parity.md)。PLAN-1078–1096分批补共享前门/AV语言及普通工程组合，最终向1068/985-B交正式来源；仅规划，既有M2-A收据与UI/AGE产品门保持。

2026-12-08 ACE FFI 能力补全专线：[ACE FFI 能力补全路线图](strategy/ace-ffi-completion-roadmap.md)（对应审计：[ACE FFI 语言能力差距审计](../specs/auto-abi/ffi-capability-gap-audit.md)）。分 `FFI-1`（多参数/完整标量/`str` 与 `Bytes` 返回）、`FFI-2`（`repr(C)` 结构体与枚举/RAII 句柄/`Result`/零注释导入）、`FFI-3`（通用闭包回调/切片/异步与四端收口）三阶段补齐 FFI 语言能力。

2026-10-16跨路线阶段入口：[v0.6总体矩阵](../roadmap-v0.6.md#7-v06路线阶段与拆分边界矩阵2026-10-16)。以下专题只补目标态，当前能力仍查Spec；候选不自动成为发布门禁，机器人算法暂不纳入，下一条独立路线待讨论。

| 专题 | 归位与复用 | 状态 |
|---|---|---|
| [system-foundations-v06](strategy/system-foundations-v06.md) | 通信/AutoAI/DevTools与Lens接缝；引用auto-os既有RFC/F0–F5，不复制协议权威 | 阶段/验收/依赖补充，未实施 |
| [autographics-forge-v06](strategy/autographics-forge-v06.md) | 第三代互联网下的场景/组合、创造工具与承载游戏 | M1独立交互原型已交付；近期顺序转M2战略，生产融合后议 |
| [autographics-m2-v06](strategy/autographics-m2-v06.md) | AG M2桌面/Gallery与静态跨端审计、归仓候选 | 战略v8；874/877在途、875/878待交付，11–15份桌面估计与来源风险见交接 |
| [knowledge-learning-v06](strategy/knowledge-learning-v06.md) | 复用AutoDown/Jade，论文、scope/来源/检索与学习 | 有限原型候选，完整流程v0.7 |
| [autodown-typesetting-v06](strategy/autodown-typesetting-v06.md) | 复用统一文档引擎，补布局/增量/资源与adapter实验 | 调研/技术原型候选，未实施 |
| [input-method-v06](strategy/input-method-v06.md) | 引擎/会话/平台/候选窗职责与独立宿主 | 调研/原型候选，未实施 |
| [platforms-v06](strategy/platforms-v06.md) | 复用鸿蒙/Mobile/Web，补Linux和真实组合验收 | 保留平台目标，支持集待Plan冻结 |

| 文档 | 主题 | 状态 |
|------|------|------|
| [autoshader-minimal-language-and-renderer-interface](strategy/autoshader-minimal-language-and-renderer-interface.md) | 小范围AutoShader：ACE受检语义、有限CAP与WGSL/wgpu产物/参数/资源接口；830只留接缝 | 📝 Draft 0.1（2026-10-22；仅设计，未实施） |
| [cross-ecosystem-programming-strategy](strategy/cross-ecosystem-programming-strategy.md) | 面向场景编程、CAP命名与CPU/MCU/GPU跨生态路线；ACE→基础AutoGraphics→CAP→扩面 | 📝 Draft 0.2讨论重建（2026-10-22；未实施） |
| [ecosystem-portfolio-strategy](strategy/ecosystem-portfolio-strategy.md) | **生态版图伞形总战略**：动静结合第一优势（全生态设计原点）+ 三大市场（需求侧 3 + 供给侧 1）+ 寄生期合作层原则 + 优先级总表与不做清单（各分战略入口） | 📝 Draft（2026-09-06） |
| [v0.6-offline-development-strategy](strategy/v0.6-offline-development-strategy.md) | v0.6 提前开发的历史基线、合并边界、近期任务与当前状态 | 规划基线 v1（2026-10-04；具体实现另行评审） |
| [modularization-and-refactoring-strategy](strategy/modularization-and-refactoring-strategy.md) | 拆分后有限治理、完整模块粒度、测试/规模/语义/测量口径与OS真实消费接续 | 2026-10-28交接；867在途，869/872/873待门，876待review/merge；不重开已交付搬仓 |
| [demo-app-independence-strategy](strategy/demo-app-independence-strategy.md) | 教学 Demo 与独立产品分流、来源同步、子模块组织与产品孵化 | 首轮建仓/接线完成；产品功能与全量验收待推进 |
| [unified-package-install-strategy](strategy/unified-package-install-strategy.md) | auto-man 系统级包网络、安装核心与实体生命周期 | 目标已确认，技术设计草案（v0.6 必做） |
| [atom-batom-v2-design](strategy/atom-batom-v2-design.md) | 新 Atom/Batom：独立于 auto-val 的模型/内存、Schema、struct codec、Node/Lisp 文本、自描述与紧凑二进制 profile | 📝 Draft RFC（2026-10-04；新方向，格式/计划未冻结） |
| [atom-schema-dsl-design](strategy/atom-schema-dsl-design.md) | Atom Schema DSL、独立描述与标注、组合/fragment、primary/secondary、业务 enum 与身份 | 📝 Draft RFC（2026-10-04；语法与分期建议待确认） |
| [auto-hir-design](strategy/auto-hir-design.md) | AutoHIR 语义优先：结构化类型表示、引用身份、求值顺序、校验与后端边界，再映射 Atom Schema | 📝 第一版语义 Draft（2026-10-04；未冻结/实现） |
| [auto-hir-atom-text](strategy/auto-hir-atom-text.md) | HIR Atom 文本映射与完整样例：双槽简写、类型化引用、函数、控制流、参数求值顺序及反例矩阵 | 📝 Draft（2026-10-04；尚未经 parser/verifier 验收） |
| [auto-ac-subset-and-target](strategy/auto-ac-subset-and-target.md) | AC 计算核心、文本/数据工具与 AAC 子集分期；Windows x64 原生目标文件、链接与执行闭环 | 📝 Draft（2026-10-04；Cranelift/自举分期已确认，具体子集待验收） |
| [auto-native-backend-evolution](strategy/auto-native-backend-evolution.md) | **ACE架构及AAC/AAV规划总入口**（原AC/AV/AJ总路线）；§0汇总Design39–44、增量/cache/热重载和block演进、AV程序/替换路线与Plan核验流程 | 路线方向已确认；2026-10-20补ACE称谓与导航，技术合同与交付证据按专题/Spec/Plan核实 |
| [ACE · Cranelift 使用优化](strategy/ace-cranelift-optimization.md) | Gen1 原案与 AACE 的 Bridge 配置、发射、复用和驻留 | [1483 在途，后续改案待确认](strategy/v06-ace-performance-roadmap.md#order) |
| [ACE · Auto 中端优化](strategy/ace-middle-end-optimization.md) | 在 Auto 内选取、实现和重验一条原生 MIR 规则 | [1490 在途，1491 r2 条件实施](strategy/v06-ace-performance-roadmap.md#order) |
| [AACE · Spark 原生优化专项](strategy/v06-ace-performance-roadmap.md) | 既有计划取舍、执行依赖、指标、组合及三代恢复 | [Design 85](85-aace-native-optimization.md) · [跨期取样与自编译计量](strategy/v06-ace-performance-roadmap.md#parallel) |
| [ace-implementation-handoff](strategy/ace-implementation-handoff.md) | ACE长会话决策、有限交付基线、862–866/870/871任务及S/N/H交接 | 2026-10-28续接快照；current Spec与revision绑定交付收据为准，附新会话prompt |
| [shared-a2x-and-hir-to-rust-roadmap](strategy/shared-a2x-and-hir-to-rust-roadmap.md) | 892标量→902 record/text→904集合/变体；type片段修复同包与S/P/H | 规划r4（2026-11-01）；904 drafting r2/0-of-14，与893/903分窗，其他后继未编号 |
| [auto-acc-bootstrap-contract](strategy/auto-acc-bootstrap-contract.md) | ACC 自举主体与公共 HIR 阶段契约：S0–S6 阶段表、pass 合同模板与非法变换反例、后端桥候选矩阵、Gen1–3 代际判据（PLAN-743 T-04） | 📝 Draft（2026-10-04；契约未冻结，实施计划按节认领） |
| [auto-native-abi-rfc](strategy/auto-native-abi-rfc.md) | AC/ACC 原生 ABI：独立版本域、Windows x86-64、静态/动态模块、linker 分工、跨界类型、常驻运行时与状态热重载 | 📝 Draft RFC（2026-10-04；需求已记录，技术建议待评审，未实施） |
| [auto-as-rust-script-strategy](strategy/auto-as-rust-script-strategy.md) | "Auto 作 Rust 脚本层"宣传与文档纲领 | ✅ Accepted（Plan 359） |
| [rust-library-replication-roadmap](strategy/rust-library-replication-roadmap.md) | Rust 库复刻验证路线（parity 语料） | ✅ 现行（Plan 347/348/369） |
| [python-parity-roadmap](strategy/python-parity-roadmap.md) | Python parity 第三维度（use.py + a2py） | ✅ 现行（Plan 369 首批落地） |
| [consumer-parity-strategy](strategy/consumer-parity-strategy.md) | Auto 作为库消费者（consumer-mode） | 📝 Draft |
| [c-ecosystem-strategy](strategy/c-ecosystem-strategy.md) | C ABI互操作、Embedded C、Portable C Backend；保留历史三消费面部署规划，与AutoABI/Foreign IR接线 | 📝 Draft（2026-10-15 §12更新；原a2c工程暂缓/重启条件见§11，新ABI架构不受旧source-only口径限制） |
| [web-ecosystem-strategy](strategy/web-ecosystem-strategy.md) | Web 生态：契约独立 + Vue 主臂 + React 发射臂扩展时序 | 📝 Draft 骨架（2026-09-06，待扩充） |
| [harmonyos-ecosystem-strategy](strategy/harmonyos-ecosystem-strategy.md) | 鸿蒙：ArkTS 主线（仓颉/ABC/机器码不做）+ OpenHarmony OS 终态方向 | 📝 Draft 骨架（2026-09-06，待扩充；a2ark rebaseline 为该线首个 plan） |
| [mobile-jetpack-strategy](strategy/mobile-jetpack-strategy.md) | 移动：Android+iOS 统一 Jetpack Compose（不做 SwiftUI），排鸿蒙后 | 📝 Draft 骨架（2026-09-06，待扩充） |
| [ros2-ecosystem-strategy](strategy/ros2-ecosystem-strategy.md) | 普通节点、AutoOS 适配与算法边界 | 2026-12-13，早期 bridge 方案保留为历史 |
| [ros2-sdk-delivery-roadmap](strategy/ros2-sdk-delivery-roadmap.md) | R0–R5 与官方示例 E1/E2 的进度、依赖和验收入口 | R0–R3 已归档，下一项为 1018 |
| [ACE外部事件、载荷视图与Linux provider](76-ace-external-events-views-and-linux-provider.md) | 事件端口、只读视图、动态装载和 ROS 2 ABI | 1007 C 批已交付，见[平台规范](../specs/ros2-sdk/platform-and-provider.md) |
| [ROS2 provider与传感器数据边界](ros2/provider-feasibility.md) | rclrs、ROSIDL、QoS、原生对端与载荷计量 | 1007 A 批研究记录 |
| [ROS2官方示例有限输入切片](ros2/official-example-input.md) | 13 项 Humble 包与 IDL 身份、官方节点与验收编号 | 1007 B 批已归档，见[输入规范](../specs/ros2-sdk/official-example-input.md) |
| [ROS2平台、通用预算与Provider正式合同](ros2/platform-and-provider-contract.md) | x86_64、ARM64、资源预算与负控 | [1007 已归档](../plans/archive/1007-ros2-sdk-platform-and-provider-contract.md)，Aunix 与实板验收归 1012 |
| [native-backend-strategy](strategy/native-backend-strategy.md) | Native 战略：当前 AC/ACC/Cranelift 分期 + 历史自主生态/开发形态/fork-rustc 论证 | 2026-10-04 文首对齐新路线；旧阶段顺序保留为历史 |
| [thirdgen-internet-strategy](strategy/thirdgen-internet-strategy.md) | 第三代互联网（AI+XR）：AutoGraphics/创造入口；Godot参考/可选实验，旧静态缝合论证留档 | 📝 2026-10-16对齐后续讨论，阶段见autographics-forge-v06 |
| [script-mode-interop](strategy/script-mode-interop.md) | 脚本模式互操作（AutoScript .as 糖→py 桥 lowering/错误模型/null 体系） | 📝 Draft（裁决闭环，待立项） |
| [58-python-standard-syntax-interop](58-python-standard-syntax-interop.md) | ACE Python互操作：AV PyO3、新A2PY原生Python、句柄/Meta及ABI兼容边界 | r6；复用1026/1042/977/978已交基础，PLAN-1107规划同源训练与工程/SDK集成 |
| [av-language-capability-matrix](strategy/av-language-capability-matrix.md) | 43项AV语言/内核/库/产品能力、当前计划后缺口、语义迁移差异与证据分母 | 2026-10-20正式目标矩阵；未实施，不等完整语言 |
| [av-source-programs-and-avm-replacement-roadmap](strategy/av-source-programs-and-avm-replacement-roadmap.md) | 真实Auto程序G0–G8、23种子、入口/SKU迁移、默认/退役门及优先级；首个Plan827 | 2026-10-20路线/计划草案，未运行或切默认 |

## 六、专题诊断（根级）

| 文档 | 主题 |
|------|------|
| [dialect-extension-diagnosis](dialect-extension-diagnosis.md) | 方言/语法扩展体系结构性问题诊断与改进方案 |
| [vm-debugging](vm-debugging.md) | VM 调试方法论（ABC 汇编格式起步） |
| [ash-design-summary](ash-design-summary.md) | AutoShell(ASH) 设计总览（外仓主题，文首有新旧计划号对照） |

## 七、附录 `forge/`（AutoForge，工具本体已迁 auto-os 生态仓）

[spec-categories](forge/spec-categories.md) · [spec-driven-forge](forge/spec-driven-forge.md) ·
[spec-ui-and-relations](forge/spec-ui-and-relations.md) ·
[forge-specs-relay-frontend](forge/forge-specs-relay-frontend.md) ·
[agents-relay-orchestration](forge/agents-relay-orchestration.md)

> forge/ 的 Spec 分类思想（Goals/Architectures/Designs/Plans/Tests/Reviews）被
> [autoplan-spec-ledger](autoplan-spec-ledger.md) 的 6 段账本继承。

## 八、历史素材（`raw/`，67 篇）

早期未经整理的原始设计草稿，是 01–15 章的素材来源，**只读保留**（个别被外仓引用，
如 auto-down 仓引用 `raw/auto-down.md` 的方言三逃逸符）。按文件名主题检索即可。

---

## 设计演进时间线（要点）

```
2024 Q1–Q4  语言核心：AST/VM/类型系统 → a2c/a2r → 泛型/枚举/模式匹配 → 内存模型
2025 Q1–Q4  UI 系统(AURA/a2ark/a2jet) → Shell → 并发(Task/Actor) → AIE/AutoCache
2026 Q1–Q2  ASH 分层架构 → LSP/MCP → 设计文档 00–15 章首次体系化(2026-06-15)
2026 Q6–Q8  App 生成战略(16) → AutoUI 域需求设计族(17–25, 后归位 autoui/blueprints)
            → 分离架构(20) → 虚拟桌面三部曲(23/24) → 范式收敛(Plan 467/468)
2026 Q9     documents 大模块目录建立：Playground 在线体验设计归位子目录（design 树
            「根级章=大块+模块子目录」结构化的起点，整体重组待议）
            → 09-09 样式与主题系统立档（29：ThemeRegistry + style recipe，
            取代原 Design 19 值层）
            → 09-20 AutoScape/AutoWeb 域章立档（31：ChatGPT 外来浏览器设计融入
            重排版 + 本地差距分析/v0.6 分期建议）
```

## 如何使用本目录

- **新开发者**：01（管线）→ 10（语法）→ 感兴趣领域的章节。
- **贡献 AutoUI/桌面**：16（战略）→ 20（架构）→ [autoui/](autoui/README.md) 各专题
  （虚拟桌面线：virtual-desktop → desktop-shell-and-launcher → desktop-shell[25]）。
- **查现状/关键代码入口**：去 [docs/specs/](../specs/overview.md)（本目录存意图，specs 存现状）。
- **查某次改动的来龙去脉**：去 [docs/plans/](../plans/archive/plans-status-audit-2026-08-20.md)（最新全量审计；2026-09-01 起由 [Plan 513](../plans/archive/513-repo-integration-cleanup.md) 接任）。
- **新增设计文档**：按"归位规则"节先定性再落位，写完在本索引登记。

2026-11-16当前阶段合同：M2最终AV/AC/A2R公共能力一致、A2C完整对齐增强；A期AC基础可用并交B差额，B期间以AAC真实模块实证补齐，完整AAC代际签章独立。原生异步补齐见[1067](../plans/archive/1067-ace-ac-native-async-and-task-parity.md)，三端收口见[1068](../plans/archive/1068-ace-m2b-three-backend-parity-and-aac-proof.md)；当前方向以Design55 §5.3、Design56 §0.8、Design59 §0为准。

2026-11-16 AAC语言完整性检查：Design59 §3细化CL族级映射，1044–1056实际任务明确~T/?T/!T、泛型/CTE/required标注及CS未用补验；1067/1068承现AC执行缺口，1053/1054验完整AAC语言与各代，原任务/0进度不变。只规划，未实施。
