# Design 78 · Auto v0.6 整体设计与 ACE 自举接管

2026-12-13 版本决策。本文定义架构、替换边界和验收方法。[版本路线](../roadmap-v0.6.md#joint-milestones)维护顺序、依赖与发布条件，[在途计划核查](../v06-plan-impact-2026-12-13.md)记录交接。以下均为目标，已交付能力单列。旧文的 AACE 延至 v0.7、M3 后发布以及 M4～M10 跨版本分组由本次决策取代。既有验收证据、计划状态和各仓局部里程碑保留原义。

## 1. 决策与取舍

v0.6 在 M1 统一引擎基础，M2 只签收 Windows 的 ACE/AGE 替换与产品验收，M3 稳定语言并另验 Linux 桌面、应用与发行安装，在 M4～M6 统一前端、拆清依赖、验证 Rust 互操作，在 M7 完成自举，在 M8 完成 Spark 全能力候选，M8.5 双轨验证后接管生产。M9～M13 的类型、元编程和并发能力由接管后的 ACE 主导开发。ROS2 SDK 保留独立的 R06-01..12 义务。最终联合验收在 M13 后进行。

把主力切换放在高级类型系统之前，可以避免长期同步两份绑定、约束求解、借用和效果分析。过早撤掉参考实现则会让相同错误在多代编译器间重复出现。为此保留 M7 的独立对照和 M8 的产品验证。未达到条件时继续使用已验证的 RACE，登记缺口并重验，不能凭日历切换或自动改成 v0.7 交付。

讨论参考了 Rust 的[早期自举复盘](https://gist.github.com/graydon/d86b6cbe55e45218fc58cd8aee03c31d)、[改用快照](https://github.com/rust-lang/rust/commit/4f52ab52c19154f63f09d9f3d066af61264b1600)和[移除 rustboot](https://github.com/rust-lang/rust/commit/6997adf76342b7a6fe03c4bc370ce5fc5082a869)。可借鉴的是及时停止双份语义维护。Auto 同时有解释、原生编译、源码转译、嵌入宿主和已部署应用，需分别证明这些入口能工作。

<a id="aace-dev"></a>

### 2026-12-21 决策 · M4 提前开展，候选分开管理

产品线已完成 [M3 与 M3.5 有条件联合签收](strategy/v06-m3-m35-execution.md)。Spark 在研发线上开发 M4 的可配置生成式前端与共享语义。按 [1418 语言候选](../reports/plan-1418.md)、[1419 安装与应用联签](../reports/plan-1419.md)和 [1420 四环境联签](../reports/plan-1420.md)核对最终采用差异与未验范围。共享语法、标准库与 Gen0 仍可能变化，故分开记录基线和候选。开工、来源计划归档、联合签收、生产切换分别判定。[M4 分批任务和交接](strategy/v06-m4-delivery-roadmap.md)维护实施顺序。

以下为 [1455 合流验收](#m4-mainline)通过前的历史分工。[1455](../reports/plan-1455.md) 已于 2026-12-25 合入 `master@67eb8bdc2d` 并生效，**后续 M5～M8 统一从 `master` 建专树并合回**，`aace-dev@a62544e3e8` 只读保留。产品默认保持 RACE。[1456 两线修复](#m4-baseline-repair)、[1457～1459 提前开发](#m5-second)和[第三批四案](#m5-third)按各自专项规则迁移交接。

- **产品线**　`auto-lang/master` 承担 RACE、现有默认构建及 M3/M3.5 候选。冻结清单只认指定提交、依赖锁和产物。发现原实现缺陷时按原责任另案修复，按候选规则重验，再同步到研发线。
- **研发线**　`auto-lang/aace-dev` 是 AACE 的集成分支。首次建线从两端约定的干净 `master` 提交建立，已有线先核对并沿用。开发按计划各用一棵专树，从 `aace-dev` 分出 `plan-<NNN>-dev`，独立复审后合回 `aace-dev`。此范围内替代普通案以 `master` 为基面和合入目标的约定。`auto-parser` 的生成器计划从 `main` 分出，复审后合回 `main`。两仓用确切提交配对，生成工具升级不自动改变产品。
- **同步与回退**　每批开始、共享修复落地和冻结前核对 `master → aace-dev` 的变化。在独立集成树合入，记录两侧父提交、冲突处理和受影响消费者复验。共用文件指定唯一写入方。失败时保留上一对已验提交与反例，禁止覆盖冻结候选、重写共享历史或自动回落其他前端。独立的产品修复可按原责任复审合入。整条研发线按下节合回，M8.5-E 批准前保持 RACE 生产默认。
- **记录与取号**　新计划统一在 Spark 各仓主检出分配，语言仓在 `master` 运行 `bash scripts/new-plan.sh <slug>`，解析器仓在 `main` 按本仓取号簿分配。计划与 `.next-id` 一起提交。Windows 同步该提交并沿用编号。研发线和验证树不取号。跨仓工作分别记录代码合入点与产品采用点，归档时说明只在哪条线上生效。

<a id="m4-mainline"></a>

### 2026-12-24 决策 · M4 主线合流计划

[1454](../plans/archive/1454-m4-aace-joint-signoff.md) 在 Spark 签收可复建的 M4 研发组合。[1455](../plans/archive/1455-m4-aace-mainline-integration.md)（r2）已于 2026-12-25 通过[独立终审](../reviews/plan-1455.md)并快进合入 `master@67eb8bdc2d`（父 `P2=1f185ec173`、`D=a62544e3e8`，树 `31aff66129`，[报告](../reports/plan-1455.md)），**开发基面已切换至 `master`**，`aace-dev` 只读保留。研发与产品共用主线后仍按实现隔离，生产默认保持 RACE。见[M4 路线](strategy/v06-m4-delivery-roadmap.md#mainline)。

1. **固定范围。** 记录主线 P、研发线 D、共同祖先与 1454 签收组合，逐项核对两侧差额、已提前交付的 M5、在途专树和跨仓锁。签收外的变化须明确来源、复审和补验，禁止捎带未验提交。冻结窗口暂停两线相关合入，保留 P、D、对应工具和恢复清单。
2. **保留历史。** 1455 专树从 P 建立，合入 D 形成两父提交 M，第一父为 P。逐项复核冲突、共享源码、锁、测试选择、规范与计划簿。主检出仅快进到经独立复审及冻结验证的 M。父提交变化时重新核对候选，不能直接在主检出解冲突。
3. **核对实际路径。** Spark 在无 AACE 预制件的环境验证默认构建、运行、测试和产品依赖仍沿用 RACE。另行显式制备 AACE，重放 1454 的生成前端、Gen1 两模式和三类宿主交点。共享路径按实际影响补测，检查缺件拒绝、缓存隔离和恢复。不得以 1454 旧结果代签 M，不增加 Windows 或 Aunix 验收。
4. **切换与退役。** M 落地、复核通过并登记交接后，M5～M8 后续 AACE 案在 Spark 从 `master` 建独立专树、复审后合回 `master`。在途案逐一移交，重核差额后继续。`aace-dev` 转只读，待 D 可追溯、无未合入工作或依赖专树、恢复演练通过且负责人确认后再另行退役。`auto-parser/main` 及其他仓的分支规则不变。
5. **失败恢复。** 落地前停止候选，保留原两线。落地后发现默认路径变化、必验回归或隔离失效，暂停相关合入，在专树按第一父撤销实际 M，保护后续独立改动，复验 RACE 与恢复组合后以新提交回主线。恢复到已验 D 继续隔离研发，记录回退与重试基面。禁止重写共享历史。合流和回退均不改发布标签或生产实现。

<a id="m4-baseline-repair"></a>

### 2026-12-25 决策 · M4 的 AAC 基线修复

[1456](../plans/archive/1456-m4-aace-baseline-reconciliation.md) 与 1454 并行，负责 [1044 身份合同](../../crates/auto-lang/test/cases/ace-m2/aac-baseline-1044/contract-profile.tsv) 的两线核准。立案时主线的 Design 59、AAC 路线摘要失配，研发线仅路线失配。两边文件内容不同。按[修复顺序](strategy/v06-m4-delivery-roadmap.md#baseline)在同一专树分别从两线建立私有分支，逐项审源文件历史与既有承诺，各自复验及接收。保留 985 原始收据及篡改、缺行、旧值和恢复验证。禁止跨线照搬或放松合同。2026-12-25 已落地：主线 `master@802916714b`（`2a73289e1f`），研发线 `aace-dev@a6e6c78749`，见[报告](../reports/plan-1456.md)。

1454 已在 C2 重冻两线，V-05 的 AAC 部分通过。C4 已完成研发线签收，主线里程碑批次的 `case-pilot` 45/45 通过。1455 按合流树最终字节重新核对合同与拒绝路径。Web 历史对象缺失保留主线治理责任。M4 未决语义差异由 1454 提供必验失败与最小样本后再决定修复范围。

<a id="m5-second"></a>

### 2026-12-25 决策 · M5 第二批与主线交接

1439 与首批 1441～1444 已随 [1455](../reports/plan-1455.md) 合入 `master@67eb8bdc2d`。[第二批](strategy/v06-m5-delivery-roadmap.md#second)（6/6）与第三批（4/4）合计三仓 15/15 实施案均已归档，**[PLAN-1467](../plans/archive/1467-m5-aace-joint-signoff.md) 已完成 M5 Spark 有条件联合签收（[报告](../reports/plan-1467.md) · [终审](../reviews/plan-1467.md)），三仓已建立本地联合里程碑标签 `v0.6-M5`**，转入 M6。

| 路径 | P0 交付进度 | P1 现可接续 |
|---|---|---|
| 模块与实现身份 | [1457](../plans/archive/1457-m5-aace-module-extraction.md) 已归档 6/6（受审 `7d2458f2ae`，[报告](../reports/plan-1457.md)），`profile_identity` 纯 `std` 独立装配、80/80 逐字节等同、39/39 依赖检查及 1464/1458/1459/1452 交点全绿 | [1460](../plans/archive/1460-m5-aace-implementation-selection.md) 已归档 6/6（实现 `93587fc52d`，[报告](../reports/plan-1460.md)），交付中立 `AceImplChoice` 与 `m5-ace-impl.rs` 父子隔离验证（16 新测 ≤4.92s）、37 处调用复核及 SD-01 沉淀 |
| 工程与宿主 | [1458](../plans/archive/1458-m5-aace-project-session.md) 已于 `master@8267d6e1f1` 交付 `M5PS/1` 持有会话及 `CHECK event` 诊断，保留 `M4PC/1` 单次协议（[报告](../reports/plan-1458.md)） | [1462](../plans/archive/1462-m5-aace-host-session-integration.md) 已归档 6/6（实现 `49fec20d82`，[报告](../reports/plan-1462.md)），在真实 `M5PS/1`+`M4CE/1` 与只读 `auto-ui@1940ef37`（含 UI-292）上验通 LSP/AGE/组件同源消费、保旧、执行授权分离及 M6 契约缺口 |
| 离线包与插件 | [1459](../plans/archive/1459-m5-aace-offline-sdk-upgrade.md)（已归档 `master@6dcd2ce92c`，[报告](../reports/plan-1459.md)）联验 1442 SDK、1444 缓存和 1451、1453 交件，核升级、中断、错代拒绝和离线回退 | [1461](../plans/archive/1461-m5-aace-dialect-plugin-rebuild.md) 已归档 6/6（实现 `0a93986925`，[报告](../reports/plan-1461.md)），采用已归档 `Parser-028@9413f741` 完成双干净目录离线复建、真实 Overlay 直读与 APG1→APG2 升级/保旧/回退验证及 SD-01 沉淀 |

**迁移与交接。** M5 全部 15/15 实施案与联合签收案 1467 均已归档，三仓本地标签 `v0.6-M5` 已建立。M5～M8 仅在 Spark Linux ARM64 验收，生产默认保持 RACE，正式替换归 M8.5。

<a id="m5-third"></a>

### 2026-12-25 决策 · M5 第三批复用已签收的 C4

1454 已冻结可复建的生成包、工具和真实宿主。第三批四案（1463、1464、Parser-028、UI-292）均已完成独立复审并归档。[三仓执行表](strategy/v06-m5-delivery-roadmap.md#third)列出责任仓、验收与移交。

| 责任与设计 | 判据和不变条件 |
|---|---|
| [1463 · CT 入口](../plans/archive/1463-m5-aace-spark-ct-entry.md)（已归档 `master@c2c3f9a30f`，[报告](../reports/plan-1463.md)） | 用同一合法数据模块比较 Spark 本机域请求与原 Auto `invoke_ct` 的实际 ELF 调用。核帧、类型值、拒绝层次和清理。入口内的 Windows 域字面值已实证触发 `bridge.domains`，T-05 经 `#in sys is current` 静态绑定 `ct_domains_{win,lnx}.at` 并复验两模式 Gen1 与嵌入消费者（SD-01 落 `aac-service-boundary.md`）。桥的严格准入、1460 实现选择与 M6 服务替代保持独立 |
| [1464 · 语义模块](../plans/archive/1464-m5-aace-semantic-modules.md)（已归档 `master@941f026eec`，[报告](../reports/plan-1464.md)） | 可信九模块包先经 `reopen_assembled_profile` 完整重开（拒绝缺件/篡改/代入手写 `semantic_frontend.at`/互换配置）。内存中分别装载层 F（`paged`、生成五模块和 `semantic_frontend`，7 模块、0 `std.*`、14 条跨模块调用）及层 T（F + `semantic_tree` + 显式 `std.bytes`/`std.text`，8 模块、18 条单向调用）。`aac`/`auto-plain` 两档通过人工预期、整包对拍及 11 项模块层负控与恢复（18/18 ≤6.5s，SD-01 落 `aac-service-boundary.md` 并同步校准依赖指南）。磁盘九模块合同不变；1464 先于 1457 合入（0 登记差额），1457 后合入时复验交点 |
| [Parser-028 · 真实 Overlay](../../../auto-parser/docs/design/06-aace-generated-auto-frontend.md#m5-overlay-reader)（已归档 `auto-parser/main@9413f74`） | 两份 C4 原文直交纯 Auto，按手写预期及独立 Rust 路径核声明、引用、UTF-8 区间和拒绝（4/4 通过，SD-01 已落）。1461 消费结果并自验插件升级及回退。现有生成器与 1451 锁保持，Parser-022 的 M7 开工条件不变 |
| [UI-292 · LSP 回归](../../../auto-ui/docs/design/autoui/m3-linux-runtime-and-delivery.md#m5-lsp)（已归档 `auto-ui/master@1940ef37`） | 用真实进程固定单次工程检查的两处实参诊断、修复清空与错配保旧（7/7 通过，无 SD 项）。核工具来源与 UI 构建依赖的不同版本。1462 自验持有会话、AGE 与组件，保留默认诊断路径 |

**合流隔离。** 1455 已于 `master@67eb8bdc2d` 生效（保持冻结 Parser `c72274ca` 与 UI `5edaca1e`，不含在途实现）。语言仓两案 1463（`master@c2c3f9a30f`）与 1464（`master@941f026eec`）均已完成迁移复验、独立终审并合入归档；外仓可独立交付，接收时按实际主线重建并登记与 C4 的差额。四案均不改变生产默认、跨平台验收或正式替换时点。

<a id="platform-scope"></a>

### M4～M13 的平台承诺与验收单位

2026-12-19 · 沿用 [Design 83](83-spark-native-linux-and-arm64.md#identity) 与 [M3.5](strategy/v06-m35-delivery-roadmap.md#d-route)。[阶段分工](strategy/v06-m4-m13-platforms.md)说明各里程碑怎样开工。AMD64 与 x86-64 指同一架构。ARM64 与 AArch64 指 Spark 所用架构。AV、直接 AC 和 A2R 是执行路径，与三台机器分开统计。

| 要证明的能力 | 对应的证据 |
|---|---|
| 在某架构上开发和自举 | 记录实际运行的编译器、构建工具、过程宏、编译期执行器及服务。Spark Linux ARM64 与 Windows AMD64 分别验原生工具和恢复。在同一个宿主、目标和工具链内比较代际固定点 |
| 为某目标生成可用产物 | 区分 Linux AArch64、Linux SysV AMD64、Windows x64。按目标选对象、调用约定、运行库与链接器，记录目标事实和实际装载结果。静态、动态与不同 libc 的支持范围逐项登记 |
| 向用户交付产品 | Windows 验本机安装与回滚，Aunix 验 AMD64 发行包、系统服务、实际应用和恢复。Spark 的 X11 开发包按 ARM64 开发目标验收。Linux AMD64 输出义务不自动增加发行来宾原生自举或 ARM64 Aunix ISO 承诺 |

**2026-12-24 · 验收范围。** M4～M8 只在 Spark Linux ARM64 开发、验证、复审与签收。M4 用同源语料及真实消费者，M5 定义宿主、目标与工具身份，M6 在 AAPCS64 上核真实服务，M7 在 ARM64 自举，M8 在本机隔离重建产品。上表按能力列出最终证据，Windows 与两种 Aunix 的验证均归 [M8.5](strategy/v06-m4-m13-platforms.md#m85)。不提前逐案或逐期要求异机同步、交叉制备、来宾执行和回签。M3/M3.5 和 M9～M13 仍按[各自安排](83-spark-native-linux-and-arm64.md#windows-acceptance)执行。

<a id="ace-impl"></a>

### 实现选择与双轨隔离

M5 固定独立的实现选择接口，M4～M8 在 Spark 持续用同源输入做局部差分，M8.5-A 才开启全产品双轨验收。拟用 `--ace-impl=rust|auto` 表示手写 Rust 主体 RACE 或 Auto 主体 AACE，参数拼写由实施案核定。它与 AV、AC Native、A2R 的执行方式正交，亦独立于生成式前端和手写前端的选择。现有 `AceEngineChoice` 不承担实现选择，旧 AutoVM/A2X 保持退役。

- 主入口只解析一次，把实现身份显式传给 CLI、SDK、IDE、AGE、构建工具及子进程。产品未指定时保持 RACE，研发候选可显式运行 AACE。选错实现、缺件或执行失败应具名报错，不得自动回退。回到上一已验版本需显式选择。
- 按实现、代次、生成包、目标、ABI 和工具版本分开缓存、制备目录、SDK、发布包和持久会话。核编译与运行实际加载来源，切换实现后旧会话、句柄和产物不能被误用。对照模式可并排安装，隔离验证时移除另一实现的可见性，确保单独可用。
- 按相同输入和预算分别比诊断、语义、输出、性能和真实副作用。使用独立预期判断差异，给有状态应用不同数据副本，禁止在同一生产数据上重复执行。按实际适用范围列明未验项。按 §5 修订，M8.5-E 后继续双轨并保留冻结的恢复入口，正式切换另行批准。

### 已有证据及限度

- [旧 AAVM/AA2R 复盘](../specs/aavm/design/series-429-434-retrospective.md)和 [Plan 532 结论](../specs/aavm/project.md)已验证 VM 移植、转译器自译及代际对照。继承测试方法与反例。新版执行器消费 Typed MIR/ABC，转译器消费 Checked HIR，旧架构、旧用例数和历史产物都不能替新版签收。
- [Plan 1143 认证](../specs/auto-ac/aac-certification.md)在 Windows x64 MSVC 上验证了 AAC 的 Gen2/Gen3 固定点，ABC 相同，可执行文件仅 COFF 时间戳两字节不同。三代 138 个模块有记录，但当轮语言矩阵 624 个必验项仅 508 通过、8 失败、108 项有明确缺口，另有 91 项无配对 AV 检查。认证返回 `cert.cl-incomplete`。M3 重新核对这 116 项及新增长期承诺，按原预期逐项归责，保留未配对项的适用性说明。历史数字不充当当前进度。
- [Gen1 编译入口](../../tests/aac-gen1/src/lib.rs)在 Windows 使用 A2R 与宿主 rustc（`opt-level=1`）。Spark 自 [1449](#m4-gen1) 起默认 debug 直接 AC，release 使用 A2R 与 rustc（`opt-level=3`）。原 Spark 未显式指定优化级的 A2R 仅作对照。保留断言和溢出约束。[AAC 服务](../specs/auto-ac/aac-service-boundary.md)复用 Rust 的机器后端、AV 编译期执行和运行库。完整 AAV、AA2R、独立恢复包及生产接管均待证明。

<a id="ownership"></a>

## 2. 哪些模块必须接管

RACE 指手写 Rust 版 ACE，RAC 是其原生编译器主体。AACE 指 Auto 实现的 ACE 主体，AAC、AAV、AA2R 是迁移期间的组件名。M8.5-E 后产品和公共入口继续叫 ACE、AC、AV、A2R。构建记录仍标明实现、代次和工具身份。M2 淘汰的旧 AutoVM/A2X 不参加任何恢复路径。

```text
语法配置、Overlay、方言映射 → AutoParser 离线生成 Auto 前端模块
Auto 源码 → 生成式词法和语法分析 → 无损 CST → AST、领域侧表、源码位置
    └→ AACE 共享绑定、类型、泛型、所有权、效果、诊断 → Checked HIR
    ├─ 结构化 HIR → AA2R → Rust 工程 → rustc
    ├─ 结构化 HIR → 其他 A2X 目标
    └─ Typed MIR → ABC → AAV 执行或编译期求值
                 └→ AAC 原生后端服务 → 对象与运行库 → 链接
```

| 责任 | M7～M8 的交付边界 |
|---|---|
| 共享语言层 | Auto 持有源码、模块和依赖、语义、HIR/MIR、ABC、编译期编排、诊断与驱动决策。增量失效、在线更新、IDE 和工程入口沿用同一份语义。 |
| AAC、AAV、AA2R 同等优先 | 三者均有实际 Auto 主体。AAC 完成原生编译链，AAV 负责字节码执行语义、调用和异常、资源及编译期执行，AA2R 负责从受检 HIR 生成可构建的 Rust 工程并转译自身。不能只包装旧解释器、旧发射器或 Rust 源码前端。 |
| 可保留的 Rust 服务 | Cranelift、链接与对象处理、平台 I/O、内存、线程、调度原语和高频操作可按合同复用。独立的存储、缓存、其他 A2X 目标可渐进迁移。保留项列出接口版本、输入、负责人、依赖和验证。凡需旧前端重新解释 Auto 源码的组件，先解耦再冻结。 |
| AGE、AutoUI 与应用 | M4 消除重复的普通语言规则，M5 把内部编译调用改成稳定服务。AGE 保留领域声明、渲染和 GPU 等 Rust 能力。AutoOS 及既有 Auto 应用按发行清单回归，保留已有源码。AGE 上层 Auto 化另行评估。 |

例如 [AGE 会话](../../../auto-ui/crates/age-ace-session/src/age_session_core.rs)直接使用 `compile_age_package_with_scenario` 和 Rust 内部类型。M4 确定领域声明、通用表达式、事件与诊断的所有者，M5 以包输入、会话、产物、诊断和资源生命周期定义稳定接口。M6 验证 Rust 宿主反向调用，M8 在移除原前端的干净构建中复验编译、运行、热更和关窗。相同检查覆盖 UI、LSP、Man、SDK 及生成工程。

<a id="generated-frontend"></a>

### 2.1 可配置前端与共享语义的边界

[AutoParser Design 06](../../../auto-parser/docs/design/06-aace-generated-auto-frontend.md)定义生成器。[Parser-020](../../../auto-parser/docs/plans/archived/020-aace-aot-auto-frontend-codegen.md)已从 Rust 工具生成 Auto 代码并在 Windows 的 AV 样本运行。现有 Rust ACE 默认采用的 `ace-frontend-autoparser` 是另一条路径。生成物被 AACE 实际消费、生成器用 Auto 自举和产品换代分别在 M4、M7、M8.5 验收。

| 输入与所有者 | 对外结果与限制 |
|---|---|
| AutoParser · Grammar Schema、profile、Overlay | 内置 Auto、AGE、AutoUI、Config 静态生成词法、解析、Pratt、错误恢复与结构投影。保留无损 CST、10 列 AST、领域侧表、原文件范围和语法诊断。第三方方言单独按插件合同装载。 |
| 方言与领域实现 · `dialect-schema/2` | 声明节点角色、作用域输入与允许的结构映射。保留原节点及展开来源。领域层负责组件声明、事件参数和附加限制。改一项合法映射须能在真实消费者读回变化，错误配置在使用前拒绝。 |
| AACE · `aac/semantics/semantic_tree.at` 及下游 | 同一入口消费两套前端的结构。普通调用、借用、效果、泛型和脱糖归共享语义，展开结果重新受检。只有通过检查的程序产生 Checked HIR。编辑器可消费有错误节点的语法树。 |

M4 用显式选择并行运行生成版和手写版。共同能力按相同输入、同一编码约定逐字节对照 CST、AST、诊断及位置，另核绑定与受检结果。新增语法用独立正反例和适用参考。旧实现有误时先记录并裁定差异。M5 将配置、生成版本、生成结果和缓存失效条件纳入 SDK 清单，复核 Parser-021 的纯 Auto 直读语法源原型与实际消费。M6 只对实际跨语言的服务核双向调用、取消、释放及错误恢复。

<a id="m4-generated-consumers"></a>

#### 2026-12-22 · M4 第二批提案，生成模块如何进入真实工程

在 `aace-dev@5fd9e92e2`，[1423](../reports/plan-1423.md) 的五模块已把单文件 `scalar` 送到 Checked HIR、ABC 和 AV。[1424](../reports/plan-1424.md) 在原生目录路径验过大文件和插值。[1425](../reports/plan-1425.md) 交付了事件作用域和结构准入。三份证据尚不能证明同一条生成路径可编译组件工程。按[第二批路线](strategy/v06-m4-delivery-roadmap.md#spark-second)分下列边界验证。

| 边界 | 消费者必须拿到什么 | 怎样辨认错误路径 |
|---|---|---|
| 生成包 → 源码目录及语义树 | 用同一份预期配置选择五文件，按原文件保留 CST、AST、诊断和格式捕获。目录与检查使用相同的语法身份和原始字节 | 在无手写解析模块、无旧语法表的装配中改变第二个文件或一处插值，观测绑定、结果或原文诊断变化。仅变更摘要、手填捕获或只测准入不足以证明解析 |
| 方言侧表 → 普通表达式 | 表中的行号、种类、角色与范围属于同一模块、同一代 AST。领域层提供受验证的声明与载荷槽，绑定、类型、借用和效果继续走共享检查 | 对照普通函数与事件内调用，换合法角色只改变指定领域事实。缺失角色、越作用域或载荷类型错在产生副作用前拒绝。未知类型不能作为可执行凭据 |
| 编辑与执行 | 编辑可读带错误的本代语法、原文件位置及展开来源。只有同代检查通过的结果可发布供执行，失败保留上一份有效产物及其身份 | 插入多字节文本、修复、撤销、迟到及重开后核原文切片与代次。实际宿主使用哪条路径须单独记录 |

第二批先交 Spark 上可重放的同源输入、AACE 产物和宿主对照。现有 AGE 会话与 LSP 仍可独立提供参考。只有实际接入并能追溯到所选生成包的宿主才算采用。后续按调用点替换重复解释普通表达式的逻辑，保留领域约束、后端必要的代码生成和原文件映射。稳定服务接口、生产默认切换仍分别归 M5、M8.5-E。

<a id="m4-parallel"></a>

#### 2026-12-23 · M4 第三批与 M5 前置交付

[第三批](strategy/v06-m4-delivery-roadmap.md#spark-third)语言仓三案已在 Spark 复审归档，交付范围为 `aace-dev@c0db8f28f`。生产线、宿主采用与跨端验收分别核对。[1430](../reports/plan-1430.md) 的受检事件已由 [1432](../reports/plan-1432.md) 回放。`aace-dev@8472c2b47a` 已合入比较器、连续编辑与七类回放。Config 样本须[同版重建](../reports/plan-1432.md#generator-audit)，七类样本的生成版对等与宿主采用仍待验证。

| 边界 | 已交付 | 仍需验证 |
|---|---|---|
| 编辑与恢复 | [1437](../reports/plan-1437.md) 在 [1431](../reports/plan-1431.md) 基础上增加严格恢复选项。缺前端记录时先拒热读，再从源码冷建并验证重开命中。只缺会话清单时保留按单元读取 | 既有调用者保留兼容入口。AV scalar 的语法、编码和能力身份不能证明生成前端六轴和 AGE 持久会话已采用 |
| 生成包与消费者 | [1438](../reports/plan-1438.md) 用 `prepare-m4-profile --bundle` 从仓外读取五模块，按 1428 的锁核对八配置，重开落盘结果并在 AV 执行 | 对照范围为 `8125b5c`。角色定制包、双端消费和生成器新候选仍需独立核验 |
| 手写对照与 M5 | [1439 r2](../reports/plan-1439.md) 通过无旧表和旧工具的隔离重建，在研发线用 `aac-grammar-table` 替代并移除 `generate-grammar.rs`。手写表只改首行注释 | 保留手写前端和八种 profile，与生成版八套配置分开核算。M8.5-B～D 补目标复验 |

生成器修复见 [Design 06](../../../auto-parser/docs/design/06-aace-generated-auto-frontend.md#candidate)。冻结对照取确切提交、依赖和输入。即使生成器源码相同，变基后的工具也须核生成物。消费者先按原组合交第二批，影响验收的已知差异仍阻塞相应结论。后续采纳新版本时再独立重锁，重放受影响用例和旧版恢复。M4 生产默认、M5 公共服务和 M7 删除手写语法机的条件不变。

<a id="m4-exit-m5-start"></a>

#### 2026-12-23 · M4 宿主交付与 M5 提前实施提案

**M4 的交付对象。** 1432 已交七类观测和只读宿主对照。[UI-289](../../../auto-ui/docs/reports/plan-289.md) 已在 Spark 接入 1440 的工程诊断，事件样本在联合冻结时补验。AGE 和组件的正式接入按 [UI 分工](strategy/v06-m4-delivery-roadmap.md#closure)分别验收。验收时须追溯实际运行的生成包、作者输入与受检产物。为提前验证编辑入口，先把 1431 的工程检查从测试驱动中引出。在 `aace-dev` 暴露可独立调用的只检查路径，输出文件相对字节范围、阶段、诊断码及版本。没有位置的错误显式保留，不从展示文本猜测。旧的 `check_ace_project` 还承担声明与测试发现，局部诊断接入不得替换或伪造这两项。组件事件由 1430 提供，宿主调用与替代顺序见[收尾表](strategy/v06-m4-delivery-roadmap.md#closure)。

**M5 可以先验证哪些接口。** 复用 1431 工程诊断、1437 严格恢复和 1438 的装配结果，在同一已审研发提交上分开验证四个问题。适用范围仍是研发线，验收后再组合。执行入口见 [M5 首批](strategy/v06-m5-delivery-roadmap.md#spark)。

| 问题 | 采用的边界 | 下游实证 |
|---|---|---|
| 谁依赖谁 | 结合 Cargo 解析、Auto 实际装配和消费者调用点，区分构建工具、前端、查询、编译期调度、执行和结果准入 | 新增反向边可定位。Rust 服务、参考实现、产品必需依赖分别交 M6、M8 |
| SDK 能否离线使用 | 生成 CLI、生成源码、装配闭包和运行工具分别标识。开发机、工具运行机、产物目标和实际装载机分别记录 | 消费者换目录、重开、缺件和回退均可重现。ARM64 宿主能运行不证明 AMD64 已装载 |
| 谁持有检查结果 | 按 [Design 79](79-amp-unified-meta-programming.md#amp-m4-m6)在 Auto 层管理会话、请求代和结果持有。沿用 1431 原始行及发布条件 | 同名重开、取消和迟到不可覆盖新结果，最后一个持有者释放后旧句柄不可再取值 |
| 什么可以复用 | 在真实读取处核对前端六轴、构建身份、源码和依赖。1437 的 scalar 记录与生成包身份分开 | 独立进程恢复，错代拒用，冷建修复后下一次真命中。不可把调用身份函数的单测当作缓存命中 |

**交汇条件。** 先用同一普通工程验证诊断与会话，再用同一生成包验证 SDK 与缓存。1432 的受检事件探针已可重放。1450 已按[UI 两案的输入](strategy/v06-m4-delivery-roadmap.md#closure)提供工程外可调用的受检结果，区分作者输入、检查代次、实参绑定、执行效果与错误位置。上述接口先作为研发接口，不承诺长期 wire 格式，不暴露 Rust 私有布局，不改变产品默认入口。M4 签收不依赖 M5 整批完成，M5 正式签收仍要接收 M4 实际版本和消费者差额。

<a id="m4-spec-param-hir"></a>

#### 2026-12-24 · 受检 HIR 的 spec 类型形参决策（PLAN-1446 · 已交付 `aace-dev@c25b9f451`）

- **修复前的行为。** 在 `plan-1430-dev@dcbc3f20b` 上，`AAC1047_HIR=events` 绕开 `mode == "mir"` 的源码文本改写 `desugar_spec_dispatch`（符合 PLAN-1430 §5.3，保住了作者原始跨度与 `INFER|-97`），但受检 HIR（`aac/hir/core_records.at` + `aac/hir/core_hir.at`）原无 `spec-item` 值类型表示，导致 `fn read(x Tag) int` 在发布入口返回 `hir_unsupported()`（`-30`）。
- **已交付实现（方案 A）**：已合入 `aace-dev@c25b9f451`（实施 `e62eb265e` + SD-01 `c25b9f451`）。在 `core_records.at` 为具 ≥1 个 witness 的 `spec-item` lane 登记既有 `enum_marker`（`-6`）行；在 `core_hir.at` 的参数/绑定/返回边界插 `enum_pack_op` 包装并将 spec 接收者方法调用降为每 `(spec, method)` 合成的闭合派发函数（`enum_guard_op` + `enum_project_op` + 具体 `method_decl`）；补齐 `typecheck.at` 的绑定/返回 witness 校验与 `lower_base.at` 非 `move` 记录形参 `clone_instruction()` 对齐。**零 MIR/ABC/AV 格式变更、零源码文本重解析**，与 RACE PLAN-1088 语义齐平。见[归档计划](../plans/archive/1446-m4-aace-spec-param-hir.md) · [交付报告](../reports/plan-1446.md) · [复审记录](../reviews/plan-1446.md)。
- **事件入口已复验。** [1430](../reports/plan-1430.md) 在含 1446 的基面复审合入 `aace-dev@5747df5bf`。在 `AAC1047_HIR=events` 下，`checked_events.rs` 的具名 spec 正例已从拒绝改为发布 ABC，`Set(7)` 后状态为 7。处理器和普通函数的坏实参均按作者跨度报 `INFER|-97`。受约束泛型的拒绝有独立断言，泛型函数自身发布仍未验。1432 已核 Counter 参考轨迹；1449 已在 `debug`/`release` 两模式重放 `m4::checked_events` 12/12 与 `spec_param_hir` 4/4（含 1450 外部验证 84/84），结果见 [PLAN-1449 报告](../reports/plan-1449.md)。

<a id="m4-gen1"></a>

### 2.2 M4 · Spark 上快速重建 Gen1（2026-12-24 决策）

**目标。** 缩短修改 AACE 源码到看到真实 Auto 用例结果的时间。[M4 第五批](strategy/v06-m4-delivery-roadmap.md#gen1)先分别验证预制复用和直接 AC，再统一选择与差分。当前交付基线是 [1406](../reports/plan-1406.md) 的 `ACE_PREPARE_GEN1_COMPILE_ONLY=1`。Gen0 将 `semantic_modules()` 与 `semantic_driver.at` 组成编译入口，预制 `aac1053-compile.exe`（ARM64 ELF）。另由此编译器读取用户源码，生成报告和 ABC，Worker 与 Bridge 接续实际执行。小用例只减少第二段工作量，第一段仍需完整编译入口。1447 已交付 A2R 预制缓存与分段计时（`aace-dev@1d49876c01`）；1448 已交付直接 AC→Cranelift 的独立原生探针入口与记录（`aace-dev@60a30cab18`）；`debug`/`release` 模式选择、跨模式隔离、Worker 接入和默认命令迁移已由 1449 交付（`aace-dev@270b915e54`）。

**只提供两种构建模式。** 模式表达构建用途，清单另记实际后端。Auto/Native 的标准编译路径为 AC → Cranelift。当前尚无直接 AC → LLVM，先通过 A2R 获得 LLVM 的优化能力。将来直接 LLVM 后端通过同源验证后，可在 `release` 内替换实现，保持模式名和调用方式，按后端身份使旧缓存失效。M4 不负责实现直接 LLVM 后端。

| Gen1 构建模式 | 当前规划的生成路径 | 使用与验证 |
|---|---|---|
| `debug` | 直接 AC → 受检 MIR → Cranelift → Linux ARM64 ELF | 日常原生开发与高频迭代。验证完整编译入口，生成 Gen1 的阶段不调用 A2R 或 rustc |
| `release` | A2R → rustc/LLVM → 优化的 Linux ARM64 ELF | 复杂输入、长语料及运行性能验证。固定实测优化级，保留断言、溢出检查、陷阱、ABI 与资源预算 |

**过渡与对照（1449 已交付）。** Spark 的 `prepare-gen1` 省略 `--mode` 时等同显式 `debug`；原 1406 单目录非 Spark 行为保留。以原 A2R 参数独立冷建的结果仅经 `prepare-gen1-baseline` 供回归对照（清单 `mode=baseline-a2r`），正常消费者拒绝，不能作为第三种用户选项或失败回退路径。不安排经 rustc 调用 Cranelift 的构建。Cargo 用于构建 Gen0 的配置独立于 Gen1 模式。

**隔离和恢复。** 以上只选择 Gen0 怎样生成 Gen1，与[产品实现选择](#ace-impl)、前端配置及用户目标互相独立。按真实编译输入、制备器、后端、参数、工具与运行库身份隔离缓存，Worker、Bridge 各自校验，再以完整清单发布到新目录。失败保留上次良品，拒绝错代、损坏和隐式切换。强制冷建与显式回退必须可用。复用限本案专树和在途材料目录，禁止跨计划借用活动产物。M5 的生成前端结果缓存另按 1444 验证。

**实测边界（PLAN-1447 r2，已归档 `aace-dev@1d49876c01`）。** Spark Linux ARM64：开发配置制备器冷建 87.36s、命中 1.87s；同源优化 release 制备器冷建 46.7～48.8s（Gen0 3.1s、A2R 6.3～6.5s、rustc/链接 36.9～38.8s），无改动重开 0.19～0.25s（≤1s 达标），单模块编辑 37.56～39.94s + `include_str!` Cargo 重编 4.5～4.8s。编辑 5～10s 与完整预制 ≤20s 未达，主因 rustc 大生成源编译与 Gen0/A2R 开销，交 1449 结合直接 AC `debug` 与优化 `release` 综合评估；未按推算签收。原 1406 命令和未启用缓存行为保留；缓存只限 A2R 编译入口，本案不新增公开模式；原参数对照与优化 `release` 不得互用最终件。详见 [PLAN-1447 报告](../reports/plan-1447.md) · [复审](../reviews/plan-1447.md)；缓存指南 `docs/guides/gen1-preparation-cache.md` 随研发线 `aace-dev@1d49876c01` 交付。

**实测边界（PLAN-1448 r2，已归档 `aace-dev@60a30cab18`）。** Spark Linux ARM64 独立探针 `probe-native-compile --spark-compile <new-abs-dir>` 将 `semantic_modules()` + `semantic_driver.at`（66 输入/94 装配模块）经 AC 装配/检查、共享 MIR、Cranelift ARM64 ELF 发射与 LLD 静态链接生成 `aac-gen1-direct.elf`；A2R/AC 闭包逐模块相同（摘要 `afd04d72…`，无后端专属库差额），生成阶段 9 次 execve 仅 probe/git/ld.lld/rust-lld、无 rustc/A2R；记录 `gen1.direct-ac/1` 绑定来源、模块/运行库/链接收据/ELF 摘要、分段耗时与失败阶段，成功原子发布/失败只留 `direct-ac-failure.json` 无半成品。预算保持 64/4/16/128 MiB、不声明 AGE、生效授权仅 5 项。`14/257/43/17` 报告/ABC 与 A2R 基线逐字节一致、AV 得值，`missing_name` 在 verify/mir 均报 `bind.unresolved 0 23..35`；缺库/缺权限/未知能力/错架构/坏 ELF/链接失败/超时各具名拒绝并恢复。冷建中位 102.76s 对基线 101.04s（慢 1.72s），分段 check 17.4～17.6s、lowering 5.6～5.8s、units_admit 26.0～28.0s、emit 42.5～43.5s、link 0.74～0.79s；编译器单例 `14` 0.767s 对 0.231s，5 例小批 3.728s 对 1.198s；保留变慢样本交 1449 判断场景，不宣称提速。不新增公开模式/`prepare-gen1` 参数/缓存/Worker 接线；Windows/Aunix、M7 三代固定点、M8/M8.5 等原边界不变。详见 [PLAN-1448 报告](../reports/plan-1448.md) · [复审](../reviews/plan-1448.md)；指南 `docs/guides/gen1-direct-ac.md` 与 SD-01 随 `aace-dev@60a30cab18` 交付。

**实测边界（PLAN-1449 r2，已归档 `aace-dev@270b915e54`）。** Spark Linux ARM64 交付 `prepare-gen1 [--mode debug|release]`（默认 `debug`）：`debug` 复用直接 AC→受检 MIR→Cranelift→LLD，生成阶段不调用 rustc/A2R（strace 只 probe/git/ld.lld/rust-lld）；`release` 为 A2R→rustc/LLVM 并固定实测 `opt-level=3`（保留断言/溢出/预算，strace 见 `rustc … -C opt-level=3 …`）。清单 v3/收据/`tools.manifest` 分别绑定模式、真实路径/后端、目标/ABI、前端/实现/执行目标、源码闭包、工具与参数、运行库、编译器摘要；缓存按模式/实现/参数隔离，默认与显式 `debug` 同键、两模式互不命中，Bridge/Worker 替换不换键而逐轮复核重写。消费者（`prepared_*`/`admit_compile_from`、`gen1-worker`、`gen-next`、`aac-cert` `evaluate`/`emit-cs --gen gen1`、`m4_checked_events`）在启动前分级核对；`aac-cert` 仅接受 v3+release 全链（debug/baseline/旧两行拒绝），进程内缓存以目录/预期模式为键。`mode_diff` 比较器预列非语义忽略字段并做位置/ABC/结果/报告变异控制。同版 1406 原参数对照只用于比较，不参与公开模式/回退。集成到含 1450/1451 的树后，因 1450 `checked_event.at` 直接传递 owned `Str` 触发直接 AC `mir.use-after-move`，补 10 行 `.clone()`（无 lowering/verifier 放宽），两模式与 1450 外部 84/84、事件 12/12、spec 4/4、`spark_gen1` 5/5、认证与冻结并集 `gate_passed=true`（`ace-aac-gen1 53`/`host 15`/`bridge 11`/`frontend 133`，`not_run=[]`）通过；冻结复验冷建 debug 18.0s/release 70.2s、命中 0.15–0.18s、基线 39.4s。完整计时边界：`debug` 冷建 17.9–22.1s（部分 ≤20s 未稳定）、`release` 68.9s 差约 49s、单模块编辑 debug 20.5–25.4s/release 62.6–71.5s 未达目标；无变 ≤1s 达标；编译器单例/5 例 debug 0.755/3.757s、release 0.024/0.119s、基线 0.230/1.236s，Worker 固定链路约 1.7–1.8s/请求；默认仍 `debug`，复杂/性能显式 `release`，不按用例自动切换。首轮独立复审 F-01（`aac-cert emit-cs` 漏模式门禁）及 F-02～F-07 经有界修复+复审 `pass` 关闭。详见 [PLAN-1449 报告](../reports/plan-1449.md) · [复审](../reviews/plan-1449.md)；指南 `docs/guides/gen1-build-modes.md` 与 SD-01 随 `aace-dev@270b915e54` 交付。未验 Windows/Aunix/PE、完整 `ace-native` 固定组（工具工件缺口，跑等价 Spark 子集）、`ace-av` 全组、正式压力、M5 实现选择、M7 三代固定点与 M8/M8.5。

**验收。** 逐段记录预制工具构建、Gen0 检查、发射、链接、发布、用例编译与执行。比较同源正例、错误位置、受检结果、ABC、陷阱与恢复，先对独立预期，再对照现有路径。不同宿主编译器无须二进制相等。正式复审和冻结时两模式都要重放关键用例，并与原基线核对，性能目标与正确性分别报告。M4 只验 Spark 的编译入口，保留 [M7](#bootstrap) 三代固定点、[M8 与 M8.5](#cutover) 隔离恢复和平台接管的独立条件。

<a id="m4-integration"></a>

### 2.3 M4 · 生成包与宿主的联合验收（2026-12-24）

[实施顺序与交接](strategy/v06-m4-delivery-roadmap.md#remaining)按五案执行。语言仓交付真实生产入口和可重放的输入，UI 仓保有会话生命周期、组件提取、目标发射与诊断发布。M4～M8 只在 Spark Linux ARM64 研发和验收，产品继续用 RACE。此处的工程调用接口限定为研发用途。

**当前交接。** [1454](../plans/archive/1454-m4-aace-joint-signoff.md) 已完成 Spark 研发线联合签收并归档（`M4-1454-C4`，`aace-dev@a62544e3e8`，[报告](../reports/plan-1454.md)）：F-01（`aabbd5ee3e`）与 F-02（`a62544e3e8`）均已关闭，11 组并集 639 执行 `gate_passed=true`，里程碑批次 `case-pilot` 45/45。**[1455](../plans/archive/1455-m4-aace-mainline-integration.md) 已将 `aace-dev` 合入 `master@67eb8bdc2d` 并生效（[报告](../reports/plan-1455.md) · [复审](../reviews/plan-1455.md)）。**

**[1450](../plans/archive/1450-m4-aace-checked-event-export.md) 的受检事件（已归档 `aace-dev@3282820921`）。** 生产入口在真实声明、绑定、类型与 `checked_event_dispatch` 之后投影所选组件的消息/槽位、处理器/形参、发送实参顺序与类型、条件两支、字段/索引、使用点绑定/遮蔽、闭包与 `$event`，不解析展示文本或探针自报；旧 `AAC1430_PROBES` 仅作对照。独立命令 `m4-checked-events` 以 M4CE/1 请求绑定源码快照、组件/实例、代次和实际编译器/源码闭包/检查版本，区分成功、语义拒绝、传输失败与过期；失败保留上次良品并清理子进程。指南 `docs/guides/m4-checked-events.md` 与 `examples/m4-checked-events/samples/` 的 AGE Counter、组件 `SelectDay` 样本由外部进程重放：AGE 经发布 ABC 得 `(7,7)`、`(12,5)`；组件的 Gen1 发布可在 UI 发射链前按事实分列（如直接消息的 HIR 拒绝），事件检查仍为 `ok`。1451 已在基面 `9ed84a22fc`，本案 rebase 后由合入树重建 Gen1 并保持同一包/编译器身份；1449 已按含 1450 的新源码重建两模式并复验事件/外部 84/84，见 [PLAN-1449 报告](../reports/plan-1449.md)。UI-290/291 按指南样本实施真实会话与组件发射运行，1454 联合冻结；本案不代签 UI 或跨端。

**[1451](../plans/archive/1451-m4-aace-generator-relock.md) 的版本选择（已归档 `aace-dev@9ed84a22fc`）。** 对生成器源码、依赖、配置、文法、角色映射、五文件、适配器和锁分别核实来源。[1432 的更正](../reports/plan-1432.md#generator-audit)表明旧锁 40 份文件未覆盖独立 Config 样本。2026-12-24 采用 `auto-parser@c72274ca65aeb6cad5f6ffbe3a600597f8321b4b`（含 Parser-027 候选 `64219b2`，修订 `v3-inc-diags-host-output`）：八配置 40 文件和六角色样本 30 文件在 Spark 独立重建并同版重锁（GrammarId 与领域映射摘要不变，`source_hash` 与字节摘要更新）；原锁 `8125b5c` 复建 40/40，但 V-04 新增词法错误编辑 `MATCH 0` 且越界头 `trap:Overflow`，候选四类编辑 `MATCH 1`/`BAD_BOUNDS`/host `same=111`，支持错包拒绝、发布失败保旧与整包回退重开。1429 六样本实际由 `dfbe052`/`288c0bc`（`v2-fstr-capture`）生成而非 `2f7175c`；1436 参考提交不在 `aace-dev`。版本号或 GrammarId 相同仍不足以复用输出。[报告](../reports/plan-1451.md) · [复审](../reviews/plan-1451.md)

**同版后的两个消费者。** [1452](../plans/archive/1452-m4-aace-generated-replay.md) 逐类对照 Rust、手写和生成版在同一输入实际达到的阶段（已归档 `aace-dev@80670887db`，[报告](../reports/plan-1452.md)）。[1453](../plans/archive/1453-m4-aace-generated-incremental.md) 独立检验连续状态、诊断保留与冷建、持久恢复和失效（已归档 `aace-dev@d81cdb1f8d`，[报告](../reports/plan-1453.md)）。两案共享 1451 的已交付输入，不共享可写运行状态。1452 的增量行用自身实测（含 F-01 哨兵更正），1453 负责跨步、跨进程的证据，两者在最终组合核对。

**[1454](../plans/archive/1454-m4-aace-joint-signoff.md) 的签收单位（已归档）。** 已在 `M4-1454-C4`（`aace-dev@a62544e3e8`）完成 Spark 研发线签收与里程碑回归，见[报告](../reports/plan-1454.md)。**[1455](#m4-mainline) 已完成主线合流（`master@67eb8bdc2d`，[报告](../reports/plan-1455.md)），开发基面已切至 `master`**，生产替换仍按 M8.5 执行。

<a id="ffi"></a>

## 3. M6 必须先证明 Rust 服务可替换

沿用 [AutoABI](../specs/auto-abi/project.md)、[已有差距审计](../specs/auto-abi/ffi-capability-gap-audit.md)和 [FFI 专项路线](strategy/ace-ffi-completion-roadmap.md#v06-m6)。M3～M5 可先盘点和设计。M6 按真实消费方验证 Auto 调 Rust、Rust 调 Auto。已有进程协议可以保留，进程内使用明确 ABI 与生成的适配层，禁止把 Rust 私有布局直接当作跨版本协议。

每项依赖登记调用方向、数据布局、所有权、失败与清理、平台和后端、替换接口、调用粒度及证据。优先按模块、缓冲区、命令批次交接。对照直接 Rust 调用测量额外耗时、复制量、峰值内存和释放余额。必需能力缺失阻塞对应迁移，通用 Rust 生态中未用到的特性可另列。M6 先用现有工具和最小 Auto 消费者验证，M7 再由新三组件自举复验，避免互相等待。

**2026-12-28 · AACE 原生优化。** 1483、1490 保留已确认的 Gen1 配置对照和热点调查。其后按 [Design 85](85-aace-native-optimization.md) 直接优化 Auto 实现的 AAC 及其实际调用的共享机器后端，不再给 RACE 单独做优化。M7、M8 签收只覆盖原有能力，新增组合须重新验证。见[专项路线](strategy/v06-ace-performance-roadmap.md#order)。

**拟议接入。** 原生实验先核同版 AAC 真实负载。局部规则由 Auto 在原始 MIR 验证后、ABC 编码前选择和重验。Bridge 消费时复核 ABC、布局和配置。核上游身份与下游实际依赖，分开报告生成某代编译器、该代编译工程、用户产物运行三种收益。1522 负责重验固定点、三路恢复和净仓工程，提交与 M8.5 冻结输入的差异，保持各站原签收边界。

<a id="m6-gate"></a>

### 3.1 从 M5 到 M7 的服务准入（2026-12-26 提案）

**已交边界。** [M5 签收](../reports/plan-1467.md)证明显式 AACE 能消费生成包、维持有界工程会话并通过本机桥执行受检 CT。普通直接 AC 已有[静态 FFI](../reports/plan-1412.md)，但 Spark 的 [Gen1 Worker](../../tests/aac-gen1/src/bin/gen1-worker.rs) 和 [Bridge](../../crates/aac-bridge/src/execution.rs) 仍各自拒绝外部 provider。AV 的 POSIX 等待与独立消费者也未证明直接 AC 的异步程序已经实链。

**拟采用的边界。** [M6 分批路线](strategy/v06-m6-delivery-roadmap.md#first)以实际调用决定采用版本化消息还是进程内 ABI。已有隔离桥继续负责受检执行。进程内用生成的适配层，跨进程只传版本化数据及明确归属的不透明句柄。两种传输共享以下判据。

| 边界 | 需要保留的事实 | 拒绝与恢复 |
|---|---|---|
| 绑定与执行 | 从受信宿主核声明与来源、生成绑定、目标 ABI、库及实际装载或链接的字节。分列生成编译器的模式、用户程序后端和执行机 | 换库、过期授权、错机器或调用约定须在不兼容调用前拒绝。重开后验证旧良品可用 |
| 会话与资源 | 请求、源码快照、版本、实例、会话代次及诊断阶段可关联。值区分只读借用、转移与显式持有。可写视图失败不提交 | 注销先阻止新调用，再处理在途持有。关闭后旧结果不得覆盖新会话，最后持有者释放恰好一次。另核驻留库与每次调用资源 |
| 权限与缓存 | 沿 [AMP](79-amp-unified-meta-programming.md#amp-m4-m6) 分开编译器自身、编译期脚本和运行期授权。查询负责事实与依赖，CT 调度负责准入、求值和冻结，执行器只接受受检输入 | 诊断成功、缓存命中、回调及运行期权限均不能授予脚本新增效果。核拒绝阶段和实际外部调用数，前端与执行器各自取证 |

**迁移条件。** 每个服务按调用方向和实际使用者单独交付。AAC 领取声明、发射、链接与运行库证据，AAV 领取调度、外部调用和 CT 证据，AA2R 领取生成绑定、离线 Rust 装配及资源终态证据。共同依赖在每个使用方复核。必需服务要有同输入独立预期、真实调用、失败与恢复、资源和成本记录。等价替代须通过同一组验收。留在 Rust 的能力须能单独装配，明确与手写前端的剩余耦合。未交项阻塞相应迁移，完整自举由 M7 再验。

<a id="m6-services"></a>

### 3.2 第二批服务如何交给真实宿主与 M6 联合签收（2026-12-26 已落地 `v0.6-M6`）

**M6 已于 2026-12-26 在 Spark Linux ARM64 完成联合签收（19/19 全部归档，本地附注标签 `v0.6-M6`）**，统一 AAC/AAV/AA2R 服务台账见 [m6-service-signoff-checklist.md](../guides/m6-service-signoff-checklist.md)，四类同工作量实测台账见 [m6-workload-cost-comparison.md](../guides/m6-workload-cost-comparison.md)，联合复验与交接报告见 [PLAN-1495 报告](../reports/plan-1495.md) 与 [独立复审](../reviews/plan-1495.md)。以下各组接口均已按 §3.1 准入条件在统一基面实跑验证：

- **声明到调用。** 1472 证明 Gen1 生成件在 Spark 实链。1473 以同一组 C、Rust 和受检 Auto 输入区分 AAPCS64 参数与返回分类，1474 按实际使用生成同步批量适配。检查件、库和批准来源逐一关联，调用前拒绝错件，失败写入不生效。
- **会话到执行。** 1475 将 `M5PS/1` 的客户端和只读持有交给中立宿主库。1477 交前端和查询事实。1478 以受信宿主核准的主体、操作、实现、连接、实例、快照与代次判定权限，单独管理 CT 调度、缓存与冻结。1476 在执行适配层将 `M4CE/1` 已发布的 ABC 核验并装入隔离实例，向 Rust 返回有类型的值。中立层无 AV 私有类型，检查和历史持有均不授予执行权。
- **关闭与取消。** 拒绝新请求、停止结果发布、外部访问结束和最终回收可以发生在不同时间。1475 管连接，1476 管实例，1479 管原生端口，1480 管调用租约。按 [1471 路线对比](../reports/plan-1471.md) 提议先维持直接 AC 零 CRT，若改用宿主服务须另核替换与成本，保留直接 AC 未验记录。
- **实际采用。** UI-294 只做工程诊断。UI-295 执行已发布的 ABC。UI-296 消费同源事件生成 Rust，验证宿主另获许可后运行。三方分别验原有与新增路径。跨协议先各自核身份，再关联同一作者输入，禁止把一次检查结果当作其他版本、实例或后端的交付。

<a id="bootstrap"></a>

## 4. M7 两条构建路径（[M7 专项路线图](strategy/v06-m7-delivery-roadmap.md) · Spark Linux ARM64 签收 `v0.6-M7`）

Gen 表示一次构建中的代次。首次种子可以来自 RAC 工具链，稳定后由上一版已验证的 ACE 担任 Gen0。编译器自身采用新语法前，先让上一代种子支持它并保存可回放快照。绑定源码树、语法、标准库、目标、运行库、ABI、provider、构建器和链接选项。**M7 已于 Spark Linux ARM64 完成三批 11 案（`PLAN-1496`～`1506` + `auto-parser@216385f974`）双路径自举与联合签收（`v0.6-M7`）**，权威证据、实测性能对照、最终 `verified` 双清单与 M8/M8.5 交接边界见 [m7-bootstrap-signoff-checklist.md](../guides/m7-bootstrap-signoff-checklist.md)（全期保持产品默认 RACE、AACE 显式启用、`aace-dev` 只读，主仓盘上 4 份手写语法机文件零改动保留供 RACE 参考至 M8.5-E）。

**生成器与编译器共同自举（已实证）。** 绑定 `auto-parser-auto`（`auto-parser@216385f974`，10 模块 7,033 行）、Grammar 与方言 Schema 版本、profile、Overlay 顺序、运行底座和生成模块摘要。`PLAN-1500` 将生成式五模块（`generated-auto-av`）设为 AACE 默认并严格隔离 4 份手写文件；`PLAN-1504` 完成三代隔离重生成 5/5 `aac` 与 40/40 多配置逐字节一致及 1B 篡改检出；`PLAN-1506` 在零手写语法机 80 文件隔离闭包上完成清缓存干净重建（5/5 套件 48/48 PASS，0 手写文件、0 `use app.syntax_*` 导入）。

1. **Native 自举（已实证，`PLAN-1497` / `1501` / `1504`）。** 种子构建 Gen1，Gen1 从同一源码生成 Gen2，Gen2 再生成 Gen3。Spark ARM64 实测 `Gen2 == Gen3` Compiler（`12,983,416 B`）与 Boot（`1,279,696 B`，退出码 `1713488671`）及 `s.abc` 均 **0 字节原始差异**，821/821 三代全量 CL 逐行 0 差异（`635 PASS / 31 FAIL / 86 named_gap / 0 adapter_error`），AMP（57/57+26/26）、1338（21/21）与 `aac-cert` 8 类篡改反控全绿。
2. **Rust 源码恢复（已实证，`PLAN-1498` / `1499` / `1502` / `1503` / `1505`）。** 纯 Auto `aa2r/`（5 文件 6,726 行，静态 ELF64 `3,391,640 B`）转译四组件全闭包共 **120 文件**为零外部依赖、零手写 RACE、零手改 `.rs` 离线 Rust 快照（`Cargo.lock` `e37fb7ea8a1e3fca…`），在最小 `PATH` 零 Auto 二进制隔离环境经 `CARGO_NET_OFFLINE=true cargo build --offline --locked --release`（`53.72s`）重建并通过四向自证（5/5 前端重生成逐字节一致、120/120 `gen1==gen2` 逐字节一致、AAC 788 B `gcd` ABC 逐字节一致、AAV 全语义/AGE/CTE 等价）。
3. **性能选择（已实测，`PLAN-1506`）。** 沿用[M4 的两种模式](#m4-gen1)，Spark ARM64 实测同源 `debug`（Direct AC / Cranelift）冷建 `38.785s` vs `release`（A2R / rustc-LLVM）`87.105s`（`debug` 冷建快 `2.25×`），暖命中均 `< 0.20s`；5 项代表负载直接编译中位数合计 `debug` `7,210.045ms` vs `release` `94.687ms`（`release` 快 **`76.15×`**，ABC 与诊断 100% 逐字节等价）。开发默认 `debug`，全量语料/吞吐显式 `release`，直接 LLVM 后端仍不列为本版前置。

<a id="cutover"></a>

## 5. M8 完成 Spark 候选，M8.5 验证双轨，正式替换后置（[M8 专项路线图](strategy/v06-m8-delivery-roadmap.md)）

**M8 的出口与 Spark 联合签收（2026-12-27 · `v0.6-M8` / `SD-1516-01`：全三批 10 案 `PLAN-1507`～`1516` + `auto-parser@58dfaa8437` 交付完成，权威签收台账见 [m8-candidate-signoff-checklist.md](../guides/m8-candidate-signoff-checklist.md)）。** 只在 Spark 对 AAC、AAV、AA2R 验完整能力，隔离旧实现（手写 RACE、Rust `project.rs`、`ace-frontend-autoparser` 过渡桥、Rust 生成器与手写语法机）及缓存，验全主体生成式前端切入与 `auto-parser-auto` AAC 直编（`SD-1508-01` 已落地：`gen1_modules()` 与 `gen1_compile_modules()` 全面切至 `generated-auto-av` 零手写语法机入包，盘上 5 份旧手写源码零删改保留至 M8.5-E，且 `Gen1==Gen2==Gen3` 原生直编 `auto-parser-auto.elf` `2,437,048 B` 与 `Gen2==Gen3` Compiler `13,577,640 B` / Boot `1,024,632 B` 均实现 0 字节物理固定点）、M7 遗留静态债务清零（`SD-1509-01` 已落地：`D-M7-B2-01..05` 8/8 与 `while` 3/3 全部转为真实 `PASS`，Spark 全量 752 行 CL 达 `646 PASS / 4 FAIL / 102 named_gap / 0 adapter_error`、0 误接受）、CLI 与离线 SDK（`SD-1510-01` 已落地）、IDE/LSP（`SD-1511-01` 已落地）、UI/AGE 宿主与 6 款 Spark 代表应用（`SD-1512-01` 已落地）、无源码树安装升级回退与 `CS-34..37` 对账（`SD-1513-01` 已落地）、1338/AMP 持久化恢复与 ROS2 `ForeignView` 重放（`SD-1514-01` 已落地）、三路独立恢复 0 字节收敛与统一重放（`SD-1515-01` 已落地：上一版 ACE、AA2R 122 文件零 Auto 种子快照、冻结 `v0.6-M7` RACE 三路收敛至同一目标摘要 `423e76159ec4d346…` 与同一重放摘要 `d81c997f9b982964…`），以及终章 `PLAN-1516`（`SD-1516-01`：零语义变更拆分 `desugar_source.at` 闭环 `OBS-1515-01` 使 `gen-next` `s.abc` 稳居 `< 16,777,216 B`、10/10 M8/M7 快速门禁全绿、Spark ARM64 `debug` vs `release` 实测 5 负载 0-diff `4,188.633ms` vs `32.715ms` `128.03×` 较 M7 提速 `41.91%`/`65.45%`、通过强校验的最终 `m8.candidate-manifest/1` 与 10 仓 `m8.m85-migration-freeze/1` 迁移冻结清单）。产品线和 Windows 保留 RACE，`aace-dev` 只读，主仓盘上 5 份旧手写源码零删改保留至 **M8.5-E**。详细台账与交接判据见 [m8-candidate-signoff-checklist.md](../guides/m8-candidate-signoff-checklist.md) 与 [M8 专项路线图](strategy/v06-m8-delivery-roadmap.md#batch1)。

**M8.5 的出口。** 依[统一顺序](strategy/v06-m4-m13-platforms.md#m85)在 Spark 本机、Aunix ARM64 KVM、Windows x64、VMware Aunix x64 取得同版结果。B 通过才集中交接 Windows，E 通过后进入 M9。

> **2026-12-29 裁定修订（M8.5 保留双轨并行，切换与退役后置）。** 当前 AACE 验证集中于语言核心、自举与局部宿主会话切片，尚未完成完整标准库、`auto-ui` 示例集、`auto-edit`、首发应用全量源码与完整 `auto-os` 桌面的验证，且 RACE 仍在持续演进。因此 **M8.5-E 完成 `A → B → C → D → E` 四站双轨同版联合签收（`v0.6-M8.5`）并冻结恢复基线后即放行 M9，期间继续保留 RACE 为产品默认、保留 RACE/AACE 双轨并行，不物理删除 RACE 与 5 份盘上手写语法源码**。下方列出的“切换前 / 切换中 / 切换后”条款继续作为规范的**正式切换与退役规程**，仅在 **M9+（AACE 库级、`AA2R` 转 Rust 产物与真实应用均与 RACE 基本齐平）** 或 **v0.6 最终收官阶段里程碑**获批准后执行。

- **正式切换前**以可追溯的 Git Tag 和复建清单冻结兼容的 RACE 源码、第一份可编译的 AACE、工具链、依赖、标准库、ABI、构建顺序与校验值。按 M2/M3 产品清单补齐之后新增的正式消费者。先在隔离环境演练，复用真实 App、SDK、IDE、CLI、嵌入入口和安装包，检查构建依赖和实际调用记录。
- **切换中**先切生产默认，验证回退，再从日常源码、构建、打包和工具链中移除原 Rust 语法、绑定、类型、HIR/MIR、AV 主体和 Rust 转译器主体的构建及运行依赖，同时隔离 Rust `project.rs`、`ace-frontend-autoparser` 过渡桥和 Rust 版生成器，保留列明的原生服务。检查跨仓源依赖、预构建 SDK、缓存和打包副本。故意移除种子或服务时应受控失败，禁止静默调用旧实现。按原有独立预期重验三端、增量、热更新、诊断、性能、真实业务、持久化、恢复及资源释放。Windows 与 Aunix 各验所采用的 AMD64 发行候选，Spark 独立验 ARM64 开发链和候选制备。
- **切换后**日常构建用上一版 ACE，缺少可用二进制时先从生成的 Rust 快照恢复。两者均不可用时才启用冻结 RACE，先重建兼容的历史 AACE，再按快照逐代推进。演练三个入口并记录所需工具、版本与产物身份。RACE 退出日常开发、默认构建和发行包，不追赶 M9～M13 语法。新平台仍须提供可用的后端与平台服务。
- **未通过时**保留最后已验证的版本与失败样本，修复后在同一判据复验。正式切换、冻结和后续里程碑签收不以原型成功、单一平台通过或切换默认参数代替。独立原生服务可继续维护。

候选工期、实际性能阈值、首批保留服务清单与各仓实施计划在相应里程碑立项时冻结。已经承诺的性能和正确性门继续适用。整体设计本身不签发标签，也不新建实施计划。

<a id="desktop-parity"></a>

### 5.1 桌面 AC 和 A2R 如何交给 AACE

[2026-12-31 Spark 接续](strategy/v06-m9-m13-delivery-roadmap.md#spark-handoff) · [示例验证顺序](https://github.com/auto-stack/auto-ui/blob/fix-aace-hello/docs/design/autoui/desktop-release-roadmap.md#spark-handoff)。以下 r5–r9 记录来自 Windows x64，Linux ARM64 另验。

2026-12-30 · **迁移提案**。按[实现分工](#ace-impl)和 [Design 85](85-aace-native-optimization.md)安排新增优化。当前产品默认和切换授权不变。交付顺序见[双轨路线](strategy/v06-m9-m13-delivery-roadmap.md#desktop-parity)，界面侧见 [AutoUI 桌面契约](../../../auto-ui/docs/design/autoui/m3-linux-runtime-and-delivery.md#desktop-parity)。

**先判清是谁编译了应用。** 每次构建分别记录实现、编译方式和宿主。下表只描述 Calendar、Edit、Jade 全量桌面源码，先用 [Hello 和 Counter](../plans/local-aace-hello.md) 验 AV 的界面求值、交互和重绘，再验两条原生路径，最后扩展到 Calc。现有 [M8 应用模型](../guides/m8-ui-host-and-apps-candidate.md)、Windows SDK、组件检查、无头生成和真窗 AV 样例均保留各自证据范围。

**Windows 本地验证范围（2026-12-30）。** [桌面驱动试点](../plans/local-aace-hello.md) 将同一份原始组件经共享 AGE 前端解析，再以 `aace.ui.component/1` 交付类型化模型槽、事件写入、静态视图、文本插值和主题身份。AAV 在开发期持有状态。原生驱动将该表示中的初值、字符串编号、赋值和算术分别编到 AAC 的 COFF 与 AA2R 输出的 Rust。两者都采用生成的 Rust 视图和事件路由，主题在构建时展开。原生运行只需一个 EXE。两份原始样本的 AST、组件表示、状态和真窗图像均有交叉核对。普通 M8 CLI 尚不能直接接收整份 AutoUI 工程。Hello 与 Counter 的证据仅限上述范围。

**原始 Calc 的后续验证。** [r4 专用工程驱动](../plans/local-aace-hello.md) 已覆盖 Windows x64 版 Calc 2.1.1 的七个原始输入。共享生成式解析器产生按字节定位的树。语言侧把函数和事件转换为保留条件、短路、循环和调用的分单元程序。UI 侧将独立读取的布局声明与生成树清单交叉核对，生成强类型消息、计算属性和条件视图。整数在目标内受检执行，字符串和浮点通过单次调用作用域的句柄访问宿主。跨单元调用传递标量和句柄，宿主服务只在边界接入。开发模式内嵌 AAV 执行 ABC，发布路径分别静态链接 AAC 对象和 AA2R 发射代码。三路先后执行相同的真窗场景。目标分工及验证范围须在后续普通 CLI 集成时保留。下一步将桌面声明读取统一到结构化组件 HIR，固化宿主导入和对象符号接口，替换对生成 VM 代码形状的依赖，并测量内存和长会话开销。

**Calc r5 的宿主边界。** Windows x64 的[Windows r5 记录](../plans/local-aace-hello.md#windows-r5)涵盖原始 7 模块、10 个编译单元、391 个函数和处理器。计数与计时分别运行。一次 `sqrt(81)` 在三路各有 373,359 次宿主调用，含 211,784 次字符串操作和 153,098 次整数检查及状态读取。单独复用 ASCII 数字切片句柄后，六组原生计算的合并中位耗时减少约 17%–36%，AAV 没有稳定收益。优先在 AACE 统一常量、索引、切片、比较和受检整数的表示，保留 Unicode、越界、预算、溢出和短路保护。AAV 镜像已缓存，但单次平方根仍有 5,588 次 VM 入口。后续单测装载时验证签名、可重入调用帧和有类型返回，保持陷阱与资源边界。调用次数不等于各项耗时占比。

组件表示可以提供计算属性的依赖和失效规则。事件到存储服务的同步等待、Iced 控件复用和实际呈帧由桌面侧验证。相关接口通过三路同输入和同错误反例再推广，暂不改变普通 CLI、Cranelift 或发行默认值。

**Calc r6 执行边界。** [Windows r6 记录](../plans/local-aace-hello.md#windows-r6)在同一套 Windows SDK 上把常量、规范化 ASCII 句柄、可证明的直接比较和受检整数分支放入生成代码。UTF-8 切片保留 Unicode 标量索引，动态乘法走宿主检查。单元内限量复制叶函数。AAV 按线程缓存签名及可重入临时帧，超限与错误路径不回收复用。调用结果直接传递标量。复合谓词保留分组，尤其是 `(除法或求余) 且除数为零`。测试三路一致外还要用独立预期防止共享转换错误。程序员模式 `8/2` 和 `8/0` 是必要的正反例。

六组热计算在本样本的单次中位耗时下降 54%–79%。各变化共同生效，不能把总收益归给单个机制。平方根仍有 4,825 次 VM 入口。后续按调用频率优化分组，既看热点也跟踪等号后视图跨单元次数 12 → 27 的回退。保留配额与重入约束。宿主继续负责读写、绘制、重试与退出。

**原始组件与事件（r7）。** Windows x64 的[Windows r7 记录](../plans/local-aace-hello.md#windows-r7)把 001–010 统一接到 Calc 的应用驱动。无消息组件通过目标后端执行标量初值。绑定输入先写值，再执行源码闭包，未完成或非有限的数字留在编辑器。消息省略参数类型时回查声明。标量计算、分支和受检复合赋值仍经共同的受检表示，数值取整和输出走宿主。界面按前端节点核对字段、样式、控件、具名与内联消息，静态记录集逐项核对后由视图只读遍历。该路径没有赋予记录集可写的标量地址。

**集合、定时和存储（r8）。** Windows x64 的[Windows r8 记录](../plans/local-aace-hello.md#windows-r8)覆盖 011–015。普通事件使用带类型的参数表。动态记录按初始列校验，字段引用在赋值前取值，交给宿主做 JSON 转义。列表使用帧内句柄，越界和计算预算错误不提交模型。时间、存储、剪贴板和数学函数是宿主调用。用到的单参数数学函数才进入生成的调度。时间戳目前按有符号 32 位秒检查，仍需扩展到 2038 年以后的范围。

**页面和本地服务（r9）。** Windows x64 的[Windows r9 记录](../plans/local-aace-hello.md#windows-r9)覆盖 016–019。视图只读调用在独立帧内读取模型和数据库。包内 API 按方法、路径和完整实参绑定到原服务函数，动态 URL 仅支持整数路径段或查询值。初次挂载或跨页才执行目标页 Init，同页换参由已有处理器刷新。重定向超过 16 次或目标解析失败时撤销本次状态更新。宿主承担存储、原生控件、定时和媒体调用。流式服务保留声明，尚不提供异步订阅。

Store 入口对旧式声明保留原始字节和规范化校验记录，通过词法表示生成组件、服务和数据单元。后端沿用 AAV 字节码、AAC 目标库或 AA2R 原生 Rust。单个 Store 的事务在本地同步执行，校验通过后写入持久化快照。Todo 的 VM 直接调用与桌面请求回调均按各自协议核对。该结果只覆盖本机脚本试点，未覆盖多实例、远程服务和普通 CLI。

后续将绑定、样式、遍历、Store 和事件的源码位置统一到组件表示，消除二次解析。继续验证动态数组的跨帧复制成本、组件实例生命周期和可取消的异步服务。

| 实现 | AC 原生编译 | A2R 转 Rust 后编译 |
|---|---|---|
| RACE，Windows x64 本地对照 | RAC 的 `ac-native build-package --release --static`、服务对象和 AutoUI 静态宿主。应用事件直接编为机器码 | 既有 Rust 实现的生成链与 AutoUI 界面生成器，离线编译 Rust 工程。两列均已有三应用本地 Release 记录 |
| AACE，待验 | 从 [SDK build](../../crates/auto-lang-ace-host/examples/m8-aace-cli.rs) 追到 AAC、ABC、Bridge、对象、运行库、链接和静态根注册。缺少三应用独立构建和实窗签收 | 从同一 SDK 的 `emit-rust` 追到受检 HIR、[AA2R](../../aa2r/core/rust_emit.at)、离线工程、rustc 和同一界面宿主。缺少三应用独立构建和实窗签收 |

**移交以行为和真实调用为单位。** Windows 原型保存在两仓 `local/desktop-ac-roots`，语言仓快照 `bd0fa30620`、UI 仓 `0b3833d9d`。下列短提交和路径用于定位原型，不能推定它们已进入主线或新实现。每项先跑正反例，标出首个差异。新链已有的行为只补回归，共用实现核对链接及执行命中，缺口在拥有该语义的层补齐。只在旧链有收益的技巧留作历史对照。

| 原型与定位（未标仓名均为 auto-lang） | 接收方和保留条件 | 能检出丢失的检查 |
|---|---|---|
| Store 归属、setup、watch、事件与所有权，`crates/core/src/source/age_component.rs`，`9ca5e35c9c`、`f6c365a8a4`、`0acb843c1f` | 在 [AAC 受检事件](../../aac/hir/checked_event.at)及公共类型、效果、所有权检查中补事实。两种发射路径消费同一判断，UI 持有控件与挂载策略 | 同名字段按声明类型消歧，未限定的歧义定位到源码并拒绝。setup 与 Init 顺序、watch 次数、列表别名写入及失败回滚均有独立预期 |
| 多根静态包、状态 ABI 与服务，`crates/native/src/acmod/static_link.rs`、`acmod_state.rs`、`bin/ac-services/`，`81cf51a1b5`、`b6fc02af45`、`5a9e37a87e`、`ad0d59c955` | AAC 在[降级](../../aac/mir/lower_base.at)与对象交付边界提供受检布局、根、导入和导出。比对本地 `ac.static/1`，实测后决定沿用或显式版本化适配。共享运行库须证明能离开 RACE 装配 | 两根交错、关闭再开、过期句柄、嵌套记录的顺序与对齐、可选值 0/1 个元素、错版和截断服务帧。旧对象混入或必需服务缺失须在发布前失败 |
| 可达单元、按需服务、状态差量及文本开销，`c73632158e`、`4df3807578`、`ec8cce6f0a`、`2435b23ea3` | 先在 AAC 统计可达集合、重复发射和分配，再决定在 Auto 降级、共享运行库或宿主优化。已有等价消除时记录证据，沿用 [Bridge 专项](strategy/v06-ace-performance-roadmap.md#order)的写入分工 | 动态入口、回调、资源释放及异常分支不可误裁。对比链接清单、实际调用数、分配字节与程序尺寸，回滚后列表和文本仍有效 |
| Rust 输出，语言仓 `4a8a203606` 的 Regex 与字节列表，UI 仓 `5ce515ca3` 的括号、`58e9dc074` 的动态 JSON 转文本 | 逐例追踪 [HIR 输入](../../aa2r/core/hir_input.at)、Rust 发射、[工程生成](../../aa2r/core/project_emit.at)与 UI 表达式的归属。通用表达式由 AA2R 验证，UI 专属投影由宿主层验证。同一语义只修一次 | 条件和闭包中嵌套二元式取不同结合顺序会改变值的输入，核短路副作用次数。数字 ID、布尔、空值与文本分别核原始值、界面和保存重开，编译成功不足以通过 |

**隔离验证。** 记录每份应用、共享库、资源、工具、SDK、生成器、ABI、目标与配置的摘要及真实子进程、链接输入。分别清空候选缓存，移除旧前端、旧发射器和预生成应用对象的可见性，复建并运行。故意移走 AAC 或 AA2R 时，对应构建须明确失败且不更新上次可用产物。允许按契约使用 Rust 窗口、原生服务和机器后端。AC 不经转 Rust 编译应用逻辑，两列均须在构建期完成编译，客户端不依赖 AV、网页或源码编译器。若仍由旧实现提供部分语义，逐项标为混合路径，单列结果。

**双轨期如何避免再丢一次。** 建议每个涉及两条链的改动随附最小源码、独立预期、受影响的格子、生产者和消费者版本、首个不一致处、重放入口及剩余责任方。紧急 RACE 修复保留复现并同步登记 AACE 缺口。新增编译器优化优先交给 AAC、AA2R 或经验证的共享层。只有各适用格有自己的通过记录才标齐平。未接入、未运行、失败和有依据的不适用分别记录。历史耗时与现成的 RACE 输出均不能充当新链的正确性预期。

<a id="safety-amp"></a>

## 6. 内存安全与 AMP 如何跨代验收

[Design 04](04-memory-ownership.md)定义内存语义，[Design 79](79-amp-unified-meta-programming.md)定义 AMP 的能力分层。两条路线共用受检程序和诊断来源。内存安全的 P0/P1 直接验证现有程序行为，不依赖契约验证器。AMP 生成的代码与手写代码遵守同一套所有权、借用和效果规则。

### 从现有实现交给 AACE

| 阶段 | 提供的输入 | 下一阶段如何复核 |
|---|---|---|
| M2 → M3-A | [1337](../plans/archive/1337-m2-test-discovery-and-regression-closure.md)核对首次与重复移动的预期差异。Windows 共同承诺的失败交 1336 关闭。 | M3-A 复用已裁定的支持范围。分清可复制的纯标量记录和需要转移所有权的资源，记录拒绝阶段与源码位置。 |
| M3-A | [1338](../plans/archive/1338-ace-memory-safety-acceptance.md)在共享层、AV、直接 AC 和相连宿主验证 P0 移动、重初始化和错误合流，P1 最后释放、异常清理和持续资源上界。 | 按[内存路线](strategy/auto-memory-roadmap.md)回填矩阵。M3-A 对公共承诺另验适用的 A2R 产物。分别核实结果、副作用、诊断与清理，不把某后端的内部计数要求套给其他后端。 |
| M4 → M5 → M6 | 按 [AMP 的调用边界](79-amp-unified-meta-programming.md#amp-m4-m6)选同一组普通调用和 AGE 事件。M4 保留绑定与来源，M5 提供可独立调用的接口、版本化句柄与结构化诊断。 | M6 区分编译器服务、编译期脚本和运行期程序。禁止的外部操作不得执行。用真实 Rust 宿主核对外来视图、过期句柄、回调取消、迟到结果与恰好一次释放。前端拒绝和运行时隔离分别取证。 |
| M7 → M8 | 自举时由 AAC、AAV、AA2R 分别重放适用样本，保留独立预期。按 [Design 59](59-aac-native-bootstrap-and-compiler-subject.md#amp-bootstrap)区分静态展开、缓存命中和真正的 AAV 执行。 | M8 隔离手写 RACE 后复验产品的持久化、失败恢复和资源回收。三条恢复路径抵达同一目标版本后重放样本。编译器源码使用新能力前，先保存并验证支持该能力的中间版本。 |

交接时保留用例 ID、源码与依赖版本、目标平台、实际执行入口、独立预期、首次失败和复验结果。更换实现或恢复路径后，旧结果仅供对照。三代固定点不能替代语言和产品验收。

### 接管后的新能力

- **M9～M10** 按 [Design 42](42-semantic-metadata-inference-and-comptime.md#amp-m9-m10)绑定具体实例。反射只读取已确定的事实，未决借用或效果不能当作安全结论。生成结果重新受检。实际读取的依赖变更时使相关结果失效，命中缓存也复核使用位置和权限。
- **M11～M13** 依次在协程挂起与取消、跨线程转移与任务树关闭、跨进程共享与失联恢复中核对持有者、访问有效期和最后释放。逐项验收见[版本路线](../roadmap-v0.6.md#joint-m4-m13)。
- **版本边界** P2 的来源推导、普通引用成本和树形关系另行评审。v0.6 交付 AMP L0～L2 中已排定的能力。[L3～L5 纯函数契约试点](strategy/amp-roadmap.md)留待 v0.7 选版，L6～L7 保留研究方向。以上候选均不阻塞 M7 自举或 M8.5 接管。

<a id="m3-aunix"></a>

## 7. M3 的 Aunix 交付与后端替换边界

2026-12-16。联合 M3 交付可安装、更新和恢复的第一代 Aunix。Auto 应用以 AV 开发、ACE A2R 经 rustc 预编译发布，同源 AC Native 从 M3 开始做对照。M7 验自举，M8 在 Spark 用自举后的工具链重建应用，M8.5 验发行环境并统一决定生产切换。系统安装、桌面输入、用户数据和故障恢复可以先在 M3 验证。后续换编译器或后端时，原业务预期仍然有效，实际产物须重验。进度和分工由 [M3 分波路线](strategy/v06-m3-delivery-roadmap.md)维护。

<a id="m35-hosts"></a>

**并行 M3.5。** 按 [Design 83](83-spark-native-linux-and-arm64.md) 区分构建宿主、输出目标和真实执行机。Windows 保留 Win64 及已验证的 x86-64 交叉制备。DGX Spark 使用 ARM64 原生工具和开发图形会话，逐步接手日常开发并增加 x86-64 交叉制备。Aunix 继续验收 x86-64 安装包、COSMIC/Wayland、系统替换和恢复。M3.5 的 ARM64 结果单列，不代签 M3。沿用 §6 的内存和权限约束。

**2026-12-24 · 开发主机选择。** 按 [Spark First](83-spark-native-linux-and-arm64.md#spark-first) 分列构建宿主、输出目标、执行机与签收人。共享语义、资源与 ABI 变化先在 Spark 实测消费者。M4～M8 不发起异机验收，Win64、PE/MSVC、桌面与 Aunix 发行环境依次交 M8.5，既有 M3/M3.5 的 S、X 和产品责任保持。

### 7.1 一份应用，两种构建路径

同一应用保持源码、应用 ID、数据目录和格式、资源约定、权限、启动参数、更新及卸载语义稳定。应用包声明平台、架构、宿主与运行库版本、入口、依赖和校验值。构建清单另记源码与依赖锁、编译器、执行后端、生成物和工具链，便于比较 A2R 与 AC。优先扩展现有应用清单和 AutoMan 安装流程，包字段和接口由责任仓核对后确定。禁止按后端复制业务源码或在生成代码上手工修补。

发布机产出目标 ELF 及所需模块，安装机在无源码、无编译工具、包目录只读时完成首次启动与重开。运行期实例、缓存和用户数据写入各自可写位置。缺少模块、目标不符或摘要不符时报告具体失败并保留上一可用版本。应用不得现场编译或静默换用 AV。AV 开发流程单独验收。COSMIC 会话、Rust 宿主和独立原生服务可继续使用。

### 7.2 区分应用执行、窗口承载和系统集成

对每次业务操作分别标明执行路径（AV、A2R 或 AC）、窗口模式（独立窗、独立 RQHost 或桌面嵌载）、服务装配方式及产物身份。A2R 需要受检 Auto 输入、实际 Rust 发射与构建记录、加载身份和来自该产物的事件结果。直接 AC 需要实际机器码路径。仅有 ELF、Rust 窗口、启动参数或首帧不足以证明应用在哪个后端执行。

现有 [AutoUI 桌面入口](../../../auto-ui/crates/auto-ui-runtime/src/ui/ace_node_desktop.rs) 的 AC/A2R guest 受 Windows 限制，[AutoMan 受检入口](../../../auto-man/crates/auto/src/cmd_run.rs) 拒绝与 `-q` 组合。W1 已选择预编译整包链接作为发行路径，动态模块用于开发对照。W2 核实真实调用与宿主协议，保留已有拒绝行为直至新入口通过正反例。独立 RQHost 与桌面嵌载按实际入口分别签收。Linux 普通语言 ELF 的[已交能力](../specs/auto-ac/linux-native-platform.md)可先作对照。

### 7.3 后续接管

M3 保留同一业务的独立预期、失败注入、资源终态和构建、首帧、内存及包体积基线。M4～M6 接收普通语言与 AGE 的边界、跨仓宿主调用、Rust 服务与 ABI 缺口。M7 保留 A2R 的自译与恢复职责。M8 按第 5 节先验证自举后的生产链，再以同版同输入比较后端。切换 AC 前重验加载、输入、业务、升级保数据、回滚和性能，未达标的应用继续使用已通过的 A2R 包。AC 桌面全覆盖、替换 COSMIC 合成器和发行仓自己的 Auto→Nix 路线不作为联合 M3 交付条件。

<a id="m3-wave2"></a>

## 8. M3 Wave 2 · 语言、桌面与安装的交接设计

2026-12-16。W1 已交[语言矩阵](../specs/auto-test-case/language-feature-matrix.md)、[平台决策](../../../auto-ui/docs/specs/runtime/linux-entry-and-packaging-decision.md)和[首发清单](../../../auto-os/docs/specs/release/m3-release-app-scope.md)。以下为 W2 拟实施的接口与验收边界，实施状态见 [W2 计划与依赖](strategy/v06-m3-wave2.md)。现行行为仍按已交规范判定。

### 8.1 分离错误预期和实现缺陷

以同一份 Auto 源、逐检查的独立预期和实际执行入口对账。A04a 先按 Design 80、82 核准定长数组的合法例和仍须拒绝的近邻，补已有 Case 缺失的后端检查。A04b 验基础表达式、数值与文本。A04c 验容器、切片、定长恢复和诊断。保留旧 ID 的去向、阶段、错误和输出差异。已批准的后端差异单列。缺乏规范的扩展先定行为，不能按当前输出修改预期。

对移动后的读取和捕获分两步。A05a 从绑定和字段的实际持有关系判断借入、转移和失效，借入不改变来源的有效性，已转移的拥有值须拒绝非法再读。A05b 核异步边界的捕获、任务退出和清理。两者均验证合法程序能生成 Rust、通过 rustc 并得到预期结果，非法程序在受检路径给出有来源的诊断。禁止用普遍克隆、丢弃副作用或接受任意 rustc 错误来消除差异。A03 的 AV/AC 资源观察作语义对照，A2R 以自己的真实产物取证。

### 8.2 执行入口与产物

| 输入 | 生产者和消费者 | 必须可分辨的结果 |
|---|---|---|
| AV 开发 | B05 的 AutoMan 公共入口把显式窗口选择传给 B02 的受检 AV 会话。B04 只接管 RQ 的传输和窗口 | 默认 `auto run -r av` 仍开独立窗。提议只在 Linux 增加 `auto run -r av --av-window rq`，由 AV 处理业务、独立 RQHost 绘制。保留 `-r av/rs -q` 的原拒绝。新参数不用于安装包、其他后端或桌面嵌载 |
| A2R 发行 | B03 在 Windows 交叉构建受检程序和服务的整包 ELF64，B05 从发行清单解析并启动。B04 接受 `--render-mode rq`，独立窗用 `--render-mode independent` | 包目录只读，无源码和构建工具。事件、视图与服务分别追到实际执行者。动态 guest 另作开发对照。业务路径不得静默改走 AV |
| 软件与系统 | D01 提供目录和安装目标。D02 验证系统代际。D03 在普通用户 profile 中验证软件变更 | 系统回退与用户安装分开验。系统预装项保持只读。用户操作以实际回读结果为准，关窗后任务生命周期按 Man-006/007 |

B03 与 B05 使用同一份 `package-manifest.json` 样本和损坏副本。继承 UI-249 的 `app_id`、`source_sha256`、`elf_sha256`、`arch`、`abi`、`render_modes`、`services`，拟增加 `schema="auto.app/1"`、`engine="a2r"` 和包内相对路径 `entry`。服务为所需服务 ID 的数组。发布清单独立绑定包清单、资源、服务与实际可执行文件。若 Nix 装配改变最终 ELF，重新绑定最终摘要并复核来源，包装脚本与 ELF 分列。声明和输入失配时，启动前明确失败，原安装保持可用。发行安装与卸载仍在原有 AutoMan/Nix 工作流内。

### 8.3 W3 接收条件

W2 用最小应用验证受检 AV 独立窗、预编译包实际业务、Unix RQ 双向事件和 Linux 公开路由。W3 的 B07 用相同输入逐项核真实组合。C02/C03 在安装候选复验两种窗口与两类引擎。D01 未交的环境或服务须具名保留，不能用开发机或 Live 会话替代目标安装态。保留 Windows 入口与 Linux 专用环境各自的验证结果。尚未通过的产品验收不得因完成设计、取号或生成 ELF 而关闭。

<a id="m3-wave3-language"></a>

## 9. M3 Wave 3 语言组合与工程边界

2026-12-16 · 本节给出 A06、A07 的验收设计。[八份计划与依赖](strategy/v06-m3-wave3-language.md)记录执行顺序。现有交付范围见[语言矩阵](../specs/auto-test-case/language-feature-matrix.md)与各模块规范。

### 9.1 从源码到可观察结果

用同一份普通 Auto 输入，分别追到 AV、直接 AC 和 A2R。每个组合都应有合法输入、只改变一个关键条件的对照和独立预期。记录实际入口、绑定目标、返回值、外部效果、错误阶段、原因及源位置。涉及所有权时另核退出与回收。A2R 的成功需要生成 Rust、通过 rustc 并执行。编译器对非法输入的诊断须来自相应的受检路径。A2PY 在原有四端承诺中保留，AAC Gen1 单列。

### 9.2 A06 的语义边界

- 区分普通 Auto、脚本及窄入口。按角色核对入口和尾值，推导失败保留具名诊断。调用点、返回路径和递归签名要能相互验证。按源码顺序观测显式实参，另核默认补位的条件与次数。
- 闭包转交前后要能辨认环境持有者。区分合法同步借用、捕获副本、共享可变状态和非法逃逸。直接 AC 仍按[有限捕获范围](../specs/auto-ac/native-closures-source.md)判断。异步取消和外部回调由 A08 验证。普通调用问题留在 M3，AGE 事件专属扩展交 M4。
- 多份 spec 遵从声明、多个类型参数各带约束、单一形参同时带多项约束有不同的语法和实例化要求。分别列明已支持的组合、缺失约束和冲突，逐项检查约束确实生效。需要新语法时先裁定兼容性。
- 装配选择、编译期服务、运行期执行分开观测。目标事实或能力变化后，既有成功结果不能绕过当前限制。预算耗尽、能力拒绝及重试均需验证真实来源和终态。

### 9.3 A07 的工程边界

包和模块身份贯穿导入、重导出、类型、方法和全局单元。用同名异包及私有近邻检测错误命中。按真实初始化图验证共享依赖只执行一次，失败代不替换有效代，移动后的全局须回填方可重读。对照 [1262 的逐端边界](../specs/auto-test-case/feature-organized-corpus.md)与 [A2R 标量全局合同](../specs/auto-a2r/ordinary-language-and-stdlib.md)，保留未声明、跳过和已执行的区别。扩大静态拥有值支持需另作设计裁定。

标准库按公开导入名追到实际装配、目标实现和消费者。JSON/CSV 对照独立值和原始字节，文件操作核磁盘结果，网络操作由本机回环服务核真实交互和连接结束。已批准的平台差异分列。语言验收不代签 B07 的公开入口、D04 的安装件或应用业务。

<a id="m3-wave4"></a>

## 10. M3 Wave 4 · 挂起、错误和外部调用的终态

2026-12-17 · 设计基面 `bd3845a36f`。W1～W3 的 16 份语言计划已经归档。下述为待验证的交付条件，执行次序见[联合排期](strategy/v06-m3-wave45.md#start)。沿用 §6 的内存安全范围及 §9 的同源观察方法。

### 10.1 谁持有资源，谁决定结果

同一操作可能经历受检调用、运行时挂起、外部返回以及调用者恢复。按真实执行轨迹记录操作身份、持有者、可见结果和最终回收。允许业务结束与外部最后一次访问发生在不同时间。每个已获得的资源在最后一个合法持有者退出时释放一次。未获得的资源不得释放。正常完成、取消、异常中只有一个结果能交给本次调用者。使用可控就绪点和事件次序验证，保留原有公平性和错误优先级。

| 分工 | 决定性观察 | 能排除的错误实现 |
|---|---|---|
| A08a 调度 | 真正等待时另一条链前进。取消后原消费方无成功写入，新任务仍能成功。记录拥有捕获与同步借用边界 | 函数同步返回、空跑取消、清空整个调度器 |
| A08b 生成器 | 逐次产出、显式关闭、提前离开、正常耗尽及失败各有轨迹。已移交的值在关闭后仍可读，剩余帧资源可清点 | 重复执行 finally、误回收调用方持有值、未启动就执行主体 |
| A08c 错误 | 沿真实调用栈观察清理次序、可变参数可见性与原错误位置。语言错误可被捕获，取消、预算和宿主失败按原类别传播 | 只改返回码、丢写回、把外部失败转换为业务成功 |
| A08d 同步与可存储回调 | 调用权限、线程、租约和代际共同决定能否重入。观察撤销后回调体执行次数、旧句柄与新实例。时钟高低字按位解释 | 只删句柄、旧 token 命中新实例、合法负低字被误判 |
| A08e 异步 FFI | 分开记录提交、受理、业务终态、最后一次外部访问和回收。旧代迟到不能完成新代请求 | 用发出取消替代取消生效、超时后过早释放、重复消费上下文 |

### 10.2 兼容边界和失败处理

1. 保留现有 Future、生成器和闭包语法。先用已交付的类型参数和约束构造有区分力的任务。借用能否跨挂起按现有受检规则判定。不能为使新例可编译而隐式克隆、放松逃逸或增加语法。
2. [原生调度与异常](../specs/auto-ac/native-scheduler-and-unwind.md)和 [FFI 能力表](../specs/auto-abi/ffi-capability-gap-audit.md)分端列出能力。成功、具名拒绝、已批准差异和实现缺陷分别验。AC 语言错误、普通陷阱与同值业务退出分别核对。修复已承诺语义应落在首个出错的生产者，重放所有受影响消费者。
3. 外部代码只在调用权限和租约仍有效时调用。区分同步回调、可存储租约与一次性完成通知。提交拒绝后按契约核所有权。已受理后即使业务等待结束，缓冲、代码映像、取消标记与回调上下文也要活到外部确认停止访问。故障注入在安全的登记表、令牌或测试替身上进行。禁止对已消费的原始指针再次调用。无外部确认时报告尚未回收的资源和原因。
4. 1310、1311 的已交结果是回归基线。L-06 涉及直接 AC 和 A2R 生成路径的无限等待以及 A2C 的既有边界。分别查可调用的取消接口、底层超时和语言层实际路径。新增公开取消承诺、超时默认值、线程模型、跨语言 ABI 或 select 语义须另裁定。已有合同内的错误继续修复。新增能力尚未裁定时保留具名差距及可复验输入。

<a id="m3-wave5"></a>

## 11. M3 Wave 5 · 同源复验与可比较的交付

### 11.1 从语言用例到候选版本

[特性矩阵](../specs/auto-test-case/language-feature-matrix.md)是索引。逐项身份来自实际作者输入、套件、检查 ID、配方、源与预期摘要，项目还包括兄弟文件和依赖。平台、目标和工具版本另绑到运行结果。分三次交接。

- **A09a** 从 A01/A02 历史版本到 W3 基线再到 A08 合入版本，列每项新增、删除、改名、状态或预期变化的依据。语料分母锁定后交 A09b/c。Gen1 单代用同一输入单独计算已通过、失败、具名缺口、排除与适配器错误。M7 仍负责完整认证。
- **A09b/c** 使用同一采用提交分别核 Windows 与 Aunix。每条已声明检查保留适用性、选择、实际执行、诊断阶段、输出和最终清理。对缺失声明建独立清单，列出现有承诺要求但未覆盖的单元。原样记录首次失败和复验，具名排除与未执行都不计通过。制备环境与运行环境各自绑定版本和产物。变更冻结输入须回到发生变化的阶段，重算差集并复验受影响的所有平台。
- **B10** 对同一来源、输入和预期，先在专用 Aunix 量控制台 AV、直接 AC、A2R，再核 Counter 的桌面载入、首帧与真实事件。记录包含范围、构建与启动起止、可执行体和实际依赖大小、峰值内存、缓存及样本。进程树和共享宿主分列。控制台静态 musl 与桌面动态 GNU 路径各自成组。GUI 缺能力时按 B01 记录首个阻断和重验条件，交 M5/M6。

**M3.5 复用边界。** 1375 按主源、兄弟文件与检查身份交出平台无关分母，再按构建机、目标架构、ABI、执行机与窗口协议展开。1377 负责原 x86-64 制备及 Aunix，1381～1384 负责 Spark 原生开发。1378 在同一机器内比较后端，S3e 再补 ARM64 组内比较。跨机器结果只列环境与原数。A08 的错误、租约和取消样本交 S4，新增外部 ABI 实现在 [FFI-4A](strategy/ace-ffi-completion-roadmap.md#m35-ffi) 验证。

### 11.2 同版签收

A09b/c 把候选提交、依赖锁、语料与工具摘要、逐平台核算、最小反例和剩余边界交 D06、J01。D06 另验应用采用和安装清单。B10 的对照交 J01，不能代签产品或解除语言失败。J01、J02 根据 D06 最终采用身份复核。影响 ABI、入口、工具链、应用包或镜像的变化按[总路线候选变更规则](strategy/v06-m3-delivery-roadmap.md#wave-6)复验。W5 交付保留 M4 的 AGE 用例、M5/M6 的后端边界及 M7 的 AAC 输入，不提前签发联合阶段标签。
