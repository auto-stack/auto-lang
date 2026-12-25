# 联合 M4 · 可配置生成式前端与共享语言语义统一

2026-12-25 · r25 · [版本路线](../../roadmap-v0.6.md#joint-m4-m13) · [研发分支](../78-v06-aace-and-product-architecture.md#aace-dev) · [前端职责](../78-v06-aace-and-product-architecture.md#generated-frontend) · [AutoParser Phase 8](../../../../auto-parser/docs/design/roadmap.md#phase8)

**M4 语言仓共 25 案，已归档 25 案、执行中 0 案、待执行 0 案。** [首批](#spark-first) 5/5、[第二批](#spark-second) 7/7、[第三批](#spark-third) M4 两案 2/2、[第四批](#closure) 1/1、[第五批](#gen1) 3/3、[第六批](#remaining) 5/5、[基线修复](#baseline) 1/1、[签收后主线合流](#mainline) 1/1。按归档数统计，1440 带未闭项归档。1439 归 [M5](v06-m5-delivery-roadmap.md#spark)。UI 三案已归档 3/3，Parser-020、021、027 已归档。**M4（Spark）已由 [1454](../../reports/plan-1454.md) 签收（`aace-dev@a62544e3e8`）并经 [1455](../../reports/plan-1455.md) 合入 `master@67eb8bdc2d` 生效。**

<a id="entry"></a>

## 1. M4 收尾结果与 M5 交接

**1454 已完成联合签收并归档（`M4-1454-C4`，`aace-dev@a62544e3e8`），[1455 主线合流](../../reports/plan-1455.md)已落地生效（`master@67eb8bdc2d`）。** F-01（`aabbd5ee3e`）与 F-02（`a62544e3e8`，SD-01）均已修复并经[独立终审 `pass`](../../reviews/plan-1454.md)；1455 r2 经[独立终审 `pass`](../../reviews/plan-1455.md)并以两父提交合入 `master`（保留 `aace-dev@a62544e3e8` 只读）。**M5～M8 开发基面已切换至 `master`。**

**最终冻结组合。** [1454 r3 签收报告](../../reports/plan-1454.md)记录的 C4 研发提交为 `a62544e3e8`。从 `80670887db` 起依次接收 1456 研发线修复、F-01 和 F-02。生成器为 `auto-parser@c72274ca`，实际消费者为 `auto-ui@5edaca1e`，UI 构建依赖另用 `auto-lang@86254dedd7`。`master@4434860b59` 是签收时的批次覆盖点，1455 最终采用重新冻结的主线父提交 `1f185ec173`。

| 时序 | 工作 | 验收结果与交接 |
|---|---|---|
| 已交付 | [1451、1450](#remaining) → [1449](#gen1) → [1453、1452](#remaining) | 依次为 `9ed84a22fc`、`3282820921`、`270b915e54`、`d81cdb1f8d`、`80670887db`。这是实际合入记录。各案结果由 1454 在最终组合复验 |
| 已交付 | [UI-289～291](#closure) 均已归档 6/6 | C4 复验 LSP、AGE 及组件三个真实入口，各 10/10。LSP 事件探针另验 7/7 |
| 已归档 | [1456](#baseline) · P0 · 6/6 | AAC 1044 两线各 45/45，1454 已在 C2 重放 V-05 的 AAC 部分 |
| 已归档 | [1454](../../plans/archive/1454-m4-aace-joint-signoff.md) · `archived` 7/7 | F-01 与 F-02 已关闭，`M4-1454-C4`（`aace-dev@a62544e3e8`）终审 `pass`，11 组并集 639 执行全过，里程碑批次 `case-pilot` 45/45。开放债务单列 `D-M4-1454-LOCKED-PROFILE-SUBSET`、`D-BATCH-1440-WEB-MIGRATION-HISTORY-PIN` |
| 并行跟进 | Web 历史对象 · 主线治理方 | `web-delivery-controls` 仍为 18/19，单列来源及复验结果，保留原始失败 |
| M5 第二批 | [迁移进度](v06-m5-delivery-roadmap.md#migrate) | 1457～1462 已全部迁移/实施、独立复审并归档 6/6 |
| M5 第三批 | [交付与接收](v06-m5-delivery-roadmap.md#third) | 1463、1464、Parser-028、UI-292 均已独立复审并归档 4/4 |
| **已归档** | [1455 主线合流](#mainline) · r2 · `archived` 7/7 | 已快进合入 `master@67eb8bdc2d`（父 `P2=1f185ec173`、`D=a62544e3e8`）；9 组冻结并集 801 执行全过、RACE/AACE/UI 均通过；开放债务单列 `D-M4-1455-AUTOPARSER-1436-EOF` |
| **已签收** | [1467 · M5 Spark 联合签收](v06-m5-delivery-roadmap.md#signoff) · `archived` 6/6 | M4（25/25 + 1455 合流）与 M5（三仓 15/15 + [1467 签收](../../reports/plan-1467.md)）全部收尾，三仓已打本地联合标签 **`v0.6-M5`**，转入 M6 |

<a id="remaining"></a>

### 1.1 第六批 · 生成包与宿主的联合验收

[Design 78 §2.3](../78-v06-aace-and-product-architecture.md#m4-integration) · Spark 取号提交 `f55652e7c8`。1450～1453 为 r1，1454 为 r3，五案均已归档。计划在 `master` 记账，实施及复审后合入 `aace-dev`。

| 计划 | 优先级与状态 | 交付和验收 |
|---|---|---|
| [1450 · 受检事件导出与外部调用](../../plans/archive/1450-m4-aace-checked-event-export.md) | P0 · 已归档 · 6/6 · `3282820921` · [报告](../../reports/plan-1450.md) · [复审](../../reviews/plan-1450.md) | 外部矩阵 84/84，AGE 实派发 `(7,7) → (12,5)`。已交两份样本、受检身份和拒绝恢复记录。UI-290、291 已接入并通过 1454 同版复验。1449 已按新源码重建两种模式并复验事件 |
| [1451 · 生成器版本核对、同版重锁与回退](../../plans/archive/1451-m4-aace-generator-relock.md) | P0 · 已归档 · 6/6 · `9ed84a22fc` · [报告](../../reports/plan-1451.md) · [复审](../../reviews/plan-1451.md) | 采用 `auto-parser@c72274ca65aeb6cad5f6ffbe3a600597f8321b4b`；八配置 40 文件与六角色样本 30 文件同版重锁；旧锁 8125b5c 复建 40/40；错包拒绝、发布失败保旧与整包回退均有实测 |
| [1452 · 生成前端七类同源回放与语义对齐](../../plans/archive/1452-m4-aace-generated-replay.md) | P1 · 已归档 · 6/6 · `80670887db` · [报告](../../reports/plan-1452.md) · [复审](../../reviews/plan-1452.md) | 七类固定 FROZEN_REPLAY 与真实生成前端/Gen1/执行结果；普通函数 14/17、别名/借用/插值/AGE/Config/增量负控与差异具名；F-01 哨兵映射修正后四类 scalar 行差 0；准备包与 1451 锁只读 |
| [1453 · 生成前端增量诊断与持久恢复](../../plans/archive/1453-m4-aace-generated-incremental.md) | P1 · 已归档 · 6/6 · `d81cdb1f8d` · [报告](../../reports/plan-1453.md) · [复审](../../reviews/plan-1453.md) | 连续错误、修复及再编辑对照冷解析，核 1096、Config、适用样本非零复用、1437/1444 严格恢复、失效与损坏隔离 |
| [1454 · Spark 联合冻结、复验与签收](../../plans/archive/1454-m4-aace-joint-signoff.md) | P1 · 已归档 · 7/7 · `a62544e3e8` · [报告](../../reports/plan-1454.md) · [复审](../../reviews/plan-1454.md) | `M4-1454-C4` 联合签收通过：V-01～06、UI-289/290/291 各 10/10、真实 `auto-lsp` 7/7、11 组并集 639 执行 `gate_passed=true`、里程碑批次 `case-pilot` 45/45；Web 与锁定 profile 子集单列开放债务 |

<a id="parallel"></a>

### 1.2 已交成果与 1454 复验范围

| 来源 | 已交成果 | 联合签收与合流复核范围 |
|---|---|---|
| [1449](../../reports/plan-1449.md) | 认证入口及清单校验已修复。`debug`、`release` 的事件用例各 12/12 通过 | 按最终源码分别冷建两模式，核实际后端、认证拒绝、1430 事件和 1446 形参。复核 `ace-native` 工具缺口与 Spark 子集的覆盖范围 |
| [1452](../../reports/plan-1452.md) | 七类回放已接真实生成前端，哨兵映射已修复。公共清单 3104 个检查键，`verified=0` | 分开核生成版观察和 Gen1 实际执行者。别名、借用、插值的生成版完整语义尚未验证。保留 `age-h0` 手写缺档、插值树与跨度差异，Config 独立样本不计公共分母 |
| [1453](../../reports/plan-1453.md) | 生成版连续 100 步编辑与冷解析一致，跨进程拒绝、隔离与恢复已验 | 1096 文末编辑无可对齐后缀，Config 的单顶层声明不适用容器复用。两者与适用样本的非零复用分列，复核错包、旧代与恢复 |
| [UI-289、290、291](#closure) | UI-289 已交真实 LSP 工程诊断。1450 工程外的 AGE 和组件样本已交 | C4 已验 LSP 事件诊断及清空。UI-290 核会话换代、坏编辑保旧和旧请求拒绝。UI-291 核组件实际发射运行、实参顺序和一次求值 |

**集成纪律。** 各案分树、分材料根、分制备目录与缓存。1451 的同版重建命令见研发线 `docs/guides/m4-generator-relock.md`。各案合入前按实际差额重建受影响的 Gen1、生成包和消费者，核错件拒绝、诊断及已交事件。1454 在最终组合复验所有交点。

**差异归属。** [1432 报告更正](../../reports/plan-1432.md#generator-audit)由 1451 核清生成器版本，1452、1453 分别交出语义和增量差额。1454 按实际达到的阶段核对上表，另复测 1431 慢例和 1436、EOF 参考差异。生成器自身缺陷交 auto-parser 在 Spark 另案修复，Parser-022 仍归 M7。

**签收与回归。** [M3、M3.5 已有条件签收并收尾](v06-m3-m35-execution.md#joint-tag)。1454 的 C4 研发线冻结并集 11/11 组通过，共执行 639 项。[主线里程碑批次](../../plans/.last-batch-regression.json)覆盖 `master@4434860b59`，35 次调用中 32 通过、2 首败、1 不适用，执行 1661 项。`case-pilot` 45/45 通过。`a2r-std` 回环传输用例隔离重放通过，`web-delivery-controls` 仍为 18/19。保留两项首败，主线批次未全绿。

<a id="lsp-event"></a>

**1454 发现与处置。** [1454 §9](../../plans/archive/1454-m4-aace-joint-signoff.md)及[遗留台账](../../plans/KNOWN-DEBT-AND-RISKS.md)记录了以下结果。

- **F-01 已关闭。** `aabbd5ee3e` 让外部 `m4-checked-events` 复用 Gen1 准入，拒绝对照包与旧清单。公开两模式事件矩阵各 84/84，UI-290、291 用公开 `debug` 各 10/10。
- **F-02 已关闭。** `a62544e3e8`（r3 SD-01）让 `m4-project-check` 按 `config` 绑定 1429 锁定 profile（`rules-v1`/`rules-age-component-v1`/`rules-age-package-v1`），物化前具名拒绝未知/不符配置，并补齐声明审计与逐条发送实参类型检查。`m4-project-check` 22/22（7 条新增 V-06 均 ≤ 10 s）、真实 `auto-lsp` `lsp_event_probe_r3.py` 7/7、UI-289/290/291 各 10/10 经独立终审 `pass`。锁定生成 profile 与手写 `aac` 文法的子集差异另列 `D-M4-1454-LOCKED-PROFILE-SUBSET`。
- **恢复观察 R-01。** 在新目录按正常 `release` 流程重建可复现冻结身份，强制 `--cold` 的编译器摘要不同。签收时区分恢复配方与冷建试验。

<a id="baseline"></a>

### 1.3 AAC 基线修复与签收交接

**[1456 · AAC 1044 基线核准与双分支修复](../../plans/archive/1456-m4-aace-baseline-reconciliation.md) · P0 · 已归档（delivered 6/6，2026-12-25）。** Spark 取号 `ee43ccb635`。主线 `master@802916714b`（`2a73289e1f`）重绑 Design 59 与 AAC 路线，研发线 `aace-dev@a6e6c78749` 只重绑 AAC 路线，两线各 45/45，见[报告](../../reports/plan-1456.md)与[复审](../../reviews/plan-1456.md)。1454 已重新冻结并复验两线 AAC，1455 已复核合流树。

| 顺序 | 负责人和动作 | 放行条件 |
|---|---|---|
| 1456 已交付 | 同一专树分线核 11 项身份和历史承诺，保留 985 冻结收据，各自接收修复 | 两线 `cargo t auto-test-cases case-pilot` 各 45/45，含篡改、缺行、过期摘要拒绝与恢复 |
| 1454 已复验 | C2 在 `master@aa3e53a7c3`、`aace-dev@a6e6c78749` 重跑两组 | 主线 7 项、研发线 6 项首败均已消除。AC-04 的 AAC 部分通过，Web 与[最终里程碑批次](#parallel)单列 |
| 1455 已复验 | 核两父及合流树最终文件，复核 1044 承诺、指纹和原反例 | [1455 报告](../../reports/plan-1455.md)记录合流树 `auto-test-cases case-pilot` 45/45 通过，合流已生效 |

**其余遗留。** [1454 报告 §4](../../reports/plan-1454.md)单列 Web 历史对象 `e45399a63` 缺失、锁定生成文法的子集限制和 1452 的未验语义。Web 由主线治理方跟进。1455 的 EOF 守卫与后续修复见[第 7 节](#mainline)。`component-selectday` 仍由 1450 与 UI-291 覆盖，不计入 r3 的 LSP 探针。

<a id="spark-first"></a>

## 2. Spark 首批 · 已归档

生成器由 auto-parser 维护。语言仓只消费确定版本的生成物。以下提交是各案交付点，后续组合按 §1 取用。

| 计划 | 状态与研发线提交 | 已交结果及证据 |
|---|---|---|
| [1422 · 语料对照](../../plans/archive/1422-m4-aace-corpus.md) | 已归档 · r1 · 6/6 · `d82213dfd` | 47 文件、821 Case、3104 检查、69 项无标准配对 AV。初始清单与七类配对由 1432 复算。[报告](../../reports/plan-1422.md) · [复审](../../reviews/plan-1422.md) |
| [1423 · 前端装配](../../plans/archive/1423-m4-aace-frontend.md) | 已归档 · r1 · 6/6 · `2ff93402e` | 显式选择手写或生成版，五模块 scalar 经 Checked HIR、280 B ABC 执行为 14。[报告](../../reports/plan-1423.md) · [复审](../../reviews/plan-1423.md) |
| [1424 · 原文位置](../../plans/archive/1424-m4-aace-source-map.md) | 已归档 · r1 · 6/6 · `2a7d4813b` | 原生目录 512 KiB 准入、UTF-8、跨页、插值与修复。生成版工程由 1428 复验。[报告](../../reports/plan-1424.md) · [复审](../../reviews/plan-1424.md) |
| [1425 · 领域与普通语义](../../plans/archive/1425-m4-aace-domain-semantics.md) | 已归档 · r1 · 6/6 · `5fd9e92e2` | 处理器作用域、角色与结构检查。载荷类型和真实执行交 1430。[报告](../../reports/plan-1425.md) · [复审](../../reviews/plan-1425.md) |
| [1426 · 增量与合流](../../plans/archive/1426-m4-aace-incremental-parity.md) | 已归档 · r1 · 6/6 · `4f01269d7` | 前端六轴身份、失效及恢复，旧组合下 scalar、JSON 各 100 步。身份实际接线见 1431，连续状态重放交 1432。[报告](../../reports/plan-1426.md) · [复审](../../reviews/plan-1426.md) |

[Parser-020](../../../../auto-parser/docs/plans/archived/020-aace-aot-auto-frontend-codegen.md) 已归档 6/6。[Parser-021 r3](../../../../auto-parser/docs/plans/archived/021-aace-frontend-integration-and-m4-m5-parity.md#m4-handoff) 以 `a535518` 终审、`2ecf7a3` 归档 7/7，复用 1438、1439 的交件。T-04b 的阶段复审和测试加固为 `6093321`、`0ee413d`，变基后为 `08bda3b`、`d086940`。Windows 与 Aunix x64 的 45/45 份文件一致，Windows 增量组 23/24。句柄清理错误和未验桌面交互分别交 [M8.5-C、D](v06-m4-m13-platforms.md#m85)。这些结果限归档组合，不能证明 027 候选或整套 AACE 已完成平台验证。

<a id="spark-second"></a>

## 3. Spark 第二批 · 工程、事件与编辑诊断

按[生成模块的消费边界](../78-v06-aace-and-product-architecture.md#m4-generated-consumers)区分现有宿主参考、AACE 实际执行和宿主已采用。已交项按合入先后列出。1430、1431、1432 与 1446 已归档。

| 计划 | 状态 | 交付范围或下一步 |
|---|---|---|
| [1427 · 多配置装配](../../plans/archive/1427-m4-aace-generated-profiles.md) | 已归档 · r1 · 6/6 · `434d6f74e` | 七配置加普通 Auto 对照，严格与容错入口。初版生成器 `2f7175c` 已由 1428 重锁。[报告](../../reports/plan-1427.md) · [复审](../../reviews/plan-1427.md) |
| [1429 · 方言角色](../../plans/archive/1429-m4-aace-domain-rows.md) | 已归档 · r2 · 7/7 · `e03ffbb90` | 同代十列 AST 与五列角色行、真实 Config 结构与消息声明。交 1430 载荷来源，交 1432 独立 Config 样本。[报告](../../reports/plan-1429.md) · [复审](../../reviews/plan-1429.md) |
| [1428 · 目录、插值与跨模块编译](../../plans/archive/1428-m4-aace-generated-project.md) | 已归档 · r2 · 7/7 · `94a3e0c2c` | 八配置重锁，512 KiB 格式串实跑。两文件执行 1 → 9 → 拒绝 → 1，交 `catalog_project` 的导入边、文件身份与原文位置。[报告](../../reports/plan-1428.md) · [复审](../../reviews/plan-1428.md) |
| [1431 · 编辑诊断](../../plans/archive/1431-m4-aace-editor-diagnostics.md) | 已归档 · r2 · 7/7 · `7018b42c7` | 文件位置、版本接收、旧结果拒绝和前端身份恢复。交 1432 工程、会话及原始诊断序列。[报告](../../reports/plan-1431.md) · [复审](../../reviews/plan-1431.md) |
| [1430 · 受检事件](../../plans/archive/1430-m4-aace-checked-events.md) | 已归档 · r3 · 7/7 · `5747df5bf` | 按真实 `age-on-*` 节点绑定载荷，Counter 依次接收 7、5 后两字段 (7,7) → (12,5)。错类型、错数量和越域在效果前拒绝并保留作者实参位置；具名 spec 形参的程序经 1446 发布并执行。交 1432 同一 Gen1 驱动的分阶段报告与执行结果。[报告](../../reports/plan-1430.md) · [复审](../../reviews/plan-1430.md) |
| [1432 · 同源复验与宿主交接](../../plans/archive/1432-m4-aace-consumer-replay.md) | 已归档 · r4 · 8/8 · `8472c2b47a` | 七类各一行消费重放表与五项观测级负控；普通函数两端一致且执行值 14，别名、借用、插值、AGE `1095` 在标量档恢复成不同的树；AGE 宿主对照 `(7,7) → (12,5)` 逐值一致。[报告](../../reports/plan-1432.md) · [复审](../../reviews/plan-1432.md) |
| [1446 · 受检 HIR spec 形参](../../plans/archive/1446-m4-aace-spec-param-hir.md) | 已归档 · r1 · 6/6 · `c25b9f451` | 受检 HIR 闭合 witness-enum 降层（零 MIR/ABC 变更、零文本重解析），`AAC1047_NO_DESUGAR=1` 端到端全绿；`checked_events.rs` 的 spec 形参用例已由 1430 变基后翻转并执行；`#[with(T as Tag)]` 保持已知缺口。[报告](../../reports/plan-1446.md) · [复审](../../reviews/plan-1446.md) |

### 1432 的合流检查

- **已合入 `aace-dev@8472c2b47a`。** T-00～T-06 全部完成。清单与 T-00 逐字节一致，共 47 文件、821 Case、3104 检查，`verified=0`；其中标准 AV 752、collections AV 1。
- **七类实测。** 普通函数两端一致，执行值 14。别名、借用、插值、AGE `1095` 在 `scalar` 档两端均解析出错并恢复成不同的树，无符号节点哨兵归一后仍分别有 35、19、241、14 行不同。Rust 受检车道对别名停在 `resolve`，对借用与 AGE 停在 `bind`。配置结构回读通过。增量样本串联后与干净解析一致，但复用声明数为 0。各项连同负责人见[报告 §3](../../reports/plan-1432.md)。
- **宿主对照。** `auto-ui@66004bd5` 与研发线 `auto-lang` 的干净同级组合上，1297 与 `s3` 通过；`send_args("Add", 7)`、`(5)` 得 `(7,7)`、`(12,5)`，与 1430 的受检事件一致。把 `auto-lang` 换成 `master` 则锁差一条 `chrono` 依赖边而被拒。
- **版本复核。** [1432 报告更正](../../reports/plan-1432.md#generator-audit)区分 1428 原锁 `8125b5c` 的 40 份文件与独立 Config。[1451](../../reports/plan-1451.md) 进一步复建确认，1429 原角色样本由 `dfbe052` / `288c0bc` 生成，`2f7175c` 不能复现。当前采用 `auto-parser@c72274ca`，八配置和六角色均已同版重锁。
- **交接至 1454。** 1432 交付时 `aace-dev@8472c2b47a` 未含主线 1436 与后续 EOF 修复。1452 已补七类生成版回放，缺失观察仅留作负控。按[实际覆盖](#parallel)分别核 3104 键清单、七类样本、EOF trivia 与 `#![script]`，保留未验和差异，不改 M3/M3.5 候选。

<a id="spark-third"></a>

## 4. 第三批与 M5 前置 · 语言仓三案已归档

[Design 78](../78-v06-aace-and-product-architecture.md#m4-parallel) · [生成器候选规则](../../../../auto-parser/docs/design/06-aace-generated-auto-frontend.md#candidate)。下表列研发线交付和独立待验项。

| 范围 | 计划与提交 | 已交付 | 下游与限制 |
|---|---|---|---|
| 生成器 | [Parser-027](../../../../auto-parser/docs/plans/archived/027-aace-incremental-diagnostics-and-host-output.md) · 已归档 6/6 | `64219b2` 交增量诊断、整数范围与宿主输出候选，八配置各 +8,002 B | [1451](../../reports/plan-1451.md) 已采用含该提交的 `c72274ca` 并完成整包回退验证。1452、1453 分别复建，1454 再核 1436 等参考差异及最终采用组合 |
| M4 | [1437 · 严格恢复](../../plans/archive/1437-m4-aace-strict-restore.md) · 已归档 · r1 · 5/5 · `c0db8f28f` | 缺前端记录先拒绝热读再冷建，单元冲突时拒绝发布。[报告](../../reports/plan-1437.md) · [复审](../../reviews/plan-1437.md) | Spark 固定组 61/61，另有 136 项 AV 消费端测试通过。完整 `cargo t ace-av` 受 `ace_trace_runtime.lib` 阻塞，交 M8.5-C |
| M4 → M5 | [1438 · 外部生成包消费](../../plans/archive/1438-m4-aace-external-bundles.md) · 已归档 · r1 · 5/5 · `e279d405a` | `prepare-m4-profile --bundle` 校验五文件、原子发布、磁盘重开并在 AV 执行。[报告](../../reports/plan-1438.md) · [复审](../../reviews/plan-1438.md) | 8 配置 40/40 文件一致，18 项 CLI 负控均拒绝，固定组 98/98、26/26。交 Parser-021 V-04，M8.5-B～D 补平台实测 |
| M5 前置 | [1439 · 旧表独立重建与旧工具退役](../../plans/archive/1439-m5-aace-grammar-rebuild.md) · 已归档 6/6 · `ef7e6bf27` | 以 `aac-grammar-table` 替代旧工具并更新两份规范。[报告](../../reports/plan-1439.md) · [复审](../../reviews/plan-1439.md) | 固定组 267/267，退役前后隔离重建通过。M8.5-B～D 待复验 |

**交接边界。** 1437 的严格恢复为显式选项，旧调用者仍走兼容路径，[1453](../../reports/plan-1453.md) 已验证缓存六轴的跨进程拒绝与恢复，外部 AGE 会话的持久恢复仍未据此验收。1438 的原工具构建曾因 `ace-native → rustix` 锁项缺失退出 101，获准离线重建并还原锁后才验证 40 个文件。该记录与 1432 的 UI 构建首败分开处理。1439 在 `aace-dev` 退役旧表生成工具，已随 1455 合入主线，手写前端继续保留。[Parser-022](../../../../auto-parser/docs/plans/022-aace-handwritten-frontend-retirement-and-true-bootstrap.md) 仍属 M7 草案，0/6。

<a id="closure"></a>

## 4A. 第四批与 M4 收尾顺序

**第四批交付。** [1440](../../plans/archive/1440-m4-aace-project-check.md) r2 按原记录归档 10/11。[一期](../../reports/plan-1440.md) 在 `68a8f25d8` 交付 `m4-project-check` 单次工程检查，UI-289 已采用。二期在 `d8c5c19db` 修复 12 项 Rust 失败。原批次的 AAC 摘要失配已由 [1456](#baseline) 修复并经 1454、1455 复验，Web 历史对象仍由主线治理方跟进。保留[原复审](../../reviews/plan-1440.md)结论。

**UI 三案已归档 3/3。** Spark 已在 `auto-ui/master` 分配 UI-289～291，三案均归档 6/6，单列于 [UI 计划簿](../../../../auto-ui/docs/plans/README.md#m4-ui) 和 [UI 联合路线 §9](../../../../auto-ui/docs/design/autoui/m3-linux-runtime-and-delivery.md#joint-m4-m13-ui)，不计入语言仓 25 案。1432 历史对照为 `66004bd5`，UI-290、291 已从 `auto-ui/master@808a8d9b` 各建专树，AACE 生产工具取自 `auto-lang@80670887db`，Parser 为 `c72274ca`。UI-290 已复审合回（`9e8b5db7`）。UI-289 以表中 LSP 计划全名定位。UI-291 已复审合回（`e5e897d2`，修复 `5edaca1e`）。1432 的 `5245b313` 仅为前期参考，开工须记录实际版本组合和锁。

**UI-289 已交付（2026-12-24）。** 当前 UI 主线上的 LSP 实现为 `a6e04fd2`，修复 `8955882e`，归档 `f49228e3`。原采用提交 `auto-ui/master@e3cf2777`（实现 `b59daa2b`，复审 `e235efc3`；[报告](../../../../auto-ui/docs/reports/plan-289.md) · [复审](../../../../auto-ui/docs/reviews/plan-289.md) · [归档](../../../../auto-ui/docs/plans/archive/289-m4-aace-lsp-project-diagnostics.md)）。显式启动配置选生成版诊断并保留默认 RACE/声明/补全职责；真实 `m4-project-check` 取 1440 一期 `aace-dev@68a8f25d8` 预制生成包（身份 `265a267636d6e39b32530e4b8870ba56e8d0f60aa6ad5497ee6cd58572185107`），真实 LSP 进程在 Spark Linux ARM64 验未保存依赖编辑、UTF-16/CRLF/emoji/EOF、修复清空、失败保旧、迟到拒收与取消/回收；默认 15s 可配置检查预算，超时报告且不发布/不清空。1432 交接的事件样本已由 [1454 V-06](#lsp-event) 补验。真实 IDE、Windows 和 Aunix 原生接入按 M8.5 的平台分工复验。

| UI 计划及开工输入 | 实际入口 | 交付与拒绝条件 |
|---|---|---|
| [UI-289 · LSP](../../../../auto-ui/docs/plans/archive/289-m4-aace-lsp-project-diagnostics.md) · 已交付（`auto-ui/master@e3cf2777`，实现 `b59daa2b`） | `crates/auto-lsp/src/m4_project.rs` 新增显式四环境项选择的生成版诊断后端，保留默认 RACE/声明/补全职责；真实工具与预制生成包（`aace-dev@68a8f25d8`） | 真实进程已验未保存依赖、URI、中文与 emoji 的 UTF-16、CRLF、EOF、迟到拒收、修复清空、失败保旧、超时/取消/关服回收与快照清理。事件实参诊断与修复清空已通过 [1454 V-06](#lsp-event)；IDE 与 Windows 验证交 M8.5-C，Aunix 交 M8.5-B、D |
| [UI-290 · AGE](../../../../auto-ui/docs/plans/archive/290-m4-aace-age-checked-events.md) · 已交付 `auto-ui/master@9e8b5db7`，1454 修复 F-01 后重放 10/10 | `compile_age_package_with_scenario`、`crates/age-ace-session/src/age_session_core.rs` 的 `AgeSession::send_args*` 与 `update_module_checked` | 按 [1450 交付说明](../../reports/plan-1450.md)与 AGE Counter 样本取得同代身份/处理器/发布结果；用 `legacy_ui_events_and_lifecycle_1297` 的 `p1297_ev_send_args_updates_multiple_fields` 和 `s3` 验两字段效果、坏编辑保旧、修复后拒收旧代事件。须能追溯到本次受检输入。已验：Counter `(7,7) → (12,5)`、多实例与组件定向隔离、坏编辑保旧（`Add(text)` 进程内放行、AACE 拒于 `app.main[180..183]`）、修复后旧代与跨会话请求拒绝、错产物与禁用生产方拒绝；默认 RACE 路径不变。未验：无参发送前置检查、Windows/Aunix。[报告](../../../../auto-ui/docs/reports/plan-290.md) |
| [UI-291 · 组件编译](../../../../auto-ui/docs/plans/archive/291-m4-aace-component-event-arguments.md) · 已交付 `auto-ui/master@e5e897d2`（修复 `5edaca1e`），1454 修复 F-01 后重放 10/10 | `crates/auto-ui-compiler/src/ui_gen/rust.rs` 的事件发射入口与 `ui_gen/checked_events.rs`，从真实组件原文跟到发射和事件效果 | 按 [1450 交付说明](../../reports/plan-1450.md)与 `SelectDay` 样本读取受检绑定、类型、实参次序、字段/索引、分支与 `$event` 原文位置；普通参数复用语言结果。已验：生产方直接检查 `widget` 原文；显式启用后 `RustGenerator` 按作者字节区间绑定 1450 受检实参并发射，闭包与直消息共用同一份事实；生成组件经 `rustc` 真实编译运行，`SelectDay(str, int)` 顺序、条件分支、具名输入、索引与循环变量、遮蔽局部、每实参求值一次；错类型、实参数、未知名、未知消息、复合字符串、错源均带原文区间拒绝且不发布；默认 RACE 路径逐字不变。未验：真实窗口渲染（无头替身）、视图层 `for` 循环变量（生产方 `bind.unresolved`）、闭包槽 `$event`、处理器体语句、Windows/Aunix。AACE 工具 `auto-lang@80670887db`，UI 构建依赖 `auto-lang@86254dedd7`。[报告](../../../../auto-ui/docs/reports/plan-291.md) |

**工程外重放与实际采用。** 两棵 UI 专树均使用 1449 的 `debug` 模式独立重放 [1450 样本](../../reports/plan-1450.md)。UI-290 的 Counter 检查和发布成功，两次派发得到 `(7,7) → (12,5)`，并已在真实 `AgeSession` 交付（`auto-ui/master@9e8b5db7`）。UI-291 的 `SelectDay` 事件检查返回 `ok`，HIR/ABC 发布拒绝单列。UI-291 因 `auto-parser-core` 所需的 `auto-ape` 接口差异，已将 UI 构建依赖 `auto-lang@86254dedd7` 和 AACE 工具 `80670887db` 分开，该组合已构建通过并用于真实发射与运行。UI-291 已在 `auto-ui/master@e5e897d2` 交付组件发射与运行。UI-289 保持归档，1454 在真实 LSP 进程补验事件错误定位与修复清空，7/7 通过。

**冻结与复验。** [1454](../../plans/archive/1454-m4-aace-joint-signoff.md) 已按最终组合复验 1449～1453 和 UI-289～291，021 的 M4 交件按适用范围核准。LSP 单次组件诊断的常驻回归交 [M5 第三批 UI-292](v06-m5-delivery-roadmap.md#third)，持有会话接入交 1462。

<a id="gen1"></a>

## 4B. 第五批 · Gen1 快速预制与两种构建模式

[Design 78 §2.2](../78-v06-aace-and-product-architecture.md#m4-gen1) · [1406 原路径](../../reports/plan-1406.md)。本批只在 Spark Linux ARM64 实施，解决反复修改 AACE 后等待编译器重建的问题。下表是三案进度主入口。各案的代码与合入目标为 `aace-dev`，取号、状态和归档在 Spark `master`。

| 计划与状态 | 实施情况 | 交付与验收 | 依据 |
|---|---|---|---|
| [1447 · 快速预制与增量缓存](../../plans/archive/1447-m4-aace-gen1-preparation-cache.md) · P0 · r2 · 已归档 6/6（`aace-dev@1d49876c01`） | 优化 release 制备器无改动命中 0.19～0.23s（≤1s 达标；开发 1.87s），冷建 46.7～48.8s，单模块编辑 37.56～39.94s + Cargo 4.5～4.8s；编辑 5～10s 与完整预制 ≤20s 未达（主因 rustc 27.9～38.8s + Gen0/A2R 9.8s），交 1449 综合评估。独占写入与 1430 模块装配保留；1444/1441 变基基面已复核 | 交付通用身份校验与发布机制、A2R 增量复用与 Gen0 计时；冷建/真命中/实改失效/单换工具/破损/并发/中断保旧实测，原参数对照与优化件隔离 | [报告](../../reports/plan-1447.md) · [复审](../../reviews/plan-1447.md) |
| [1448 · 直接 AC 与 Cranelift](../../plans/archive/1448-m4-aace-gen1-direct-ac.md) · P0 · r2 · 已归档 6/6（`aace-dev@60a30cab18`） | 独立 `probe-native-compile --spark-compile` 直连 AC→共享 MIR→Cranelift→LLD ARM64 ELF：66 输入/94 装配模块、A2R/AC 闭包逐项同摘要；`14/257/43/17` 报告/ABC 与 A2R 基线逐字节同，AV 得值，`missing_name` 两模式 `bind.unresolved 0 23..35`；9 execve 无 rustc/A2R、限额 64/4/16/128 MiB 原值、生效授权 5 项；缺库/缺权限/错架构/坏 ELF/超时/链接失败各具名且保旧回收；冷建中位 102.76s vs 基线 101.04s（慢 1.72s），单例 0.767s vs 0.231s，保留变慢样本交 1449 | 交可复建入口、记录格式、指南与 SD-01；变基冻结并集 + 新树复建通过；不做公开模式/缓存/Worker 接线 | [报告](../../reports/plan-1448.md) · [复审](../../reviews/plan-1448.md) |
| [1449 · 两种构建模式与差分](../../plans/archive/1449-m4-aace-gen1-build-modes.md) · P1 · r2 · 已归档 6/6（`aace-dev@270b915e54`） | 唯一 `prepare-gen1` 入口支持 `debug`（直接 AC→MIR→Cranelift→LLD，无 rustc/A2R）与 `release`（A2R→rustc/LLVM，实测固定 `opt-level=3`）；Spark 省略模式=默认 `debug`。清单 v3/收据/工具清单绑定模式、路径、后端、目标/ABI、前端/实现/执行目标、工具与参数；缓存按模式隔离、默认/显式 debug 同键、Bridge/Worker 重验重写；Worker/next/cert/m4 各自消费准入与回退；`mode_diff` 比较器与变异控制；1406 原参数仅独立对照。集成交叉补 `checked_event.at` 10 行 owned `Str` clone，两模式与 1450 外部 84/84 复验通过。优化制备器冷建 debug 18.0s / release 70.2s、无变命中 0.15–0.18s；编译器中位 debug 0.755s/release 0.024s（5 例 3.76/0.12s，基线 0.23/1.24s）；完整预制 debug 部分 ≤20s 未稳定、release 与单编辑未达，差距归直接 AC 发射/直接 LLVM 增量与 rustc 大源编译 | 交两模式真实消费、错件/旧清单/基线/收据轴/固定参数拒绝、显式回退、取消/重试/恢复、V-05 两模式事件与 spec、认证 `evaluate`/`emit-cs` 共用 release 门禁、指南与 SD-01；冻结并集 `ace-aac-gen1 53 / ace-aac-host 15 / ace-aac-bridge 11 / ace-aac-frontend 133` `gate_passed=true`；认证首轮 F-01～F-07 已闭环复审 `pass` | [报告](../../reports/plan-1449.md) · [复审](../../reviews/plan-1449.md) |

**实测范围。** 1447 已归档交付：优化 release 制备器冷建 46.7～48.8s、无改动重开 0.19～0.23s（≤1s 达标）、单模块编辑 37.56～39.94s（5～10s 未达）、完整预制 ≤20s 未达，差距交 1449；开发制备器冷建 87.36s/命中 1.87s。1448 已归档交付：直接 AC 冷建中位 102.76s（100.41～103.54）对 A2R 基线 101.04s（100.77～103.99），中位慢 1.72s（样本差 −0.45～+1.72）；分段 check 17.4～17.6s、lowering 5.6～5.8s、units_admit 26.0～28.0s、emit 42.5～43.5s、link 0.74～0.79s、`publish_ms` 6.6～6.9s；产物编译器单例 `14` 0.767s（0.759～0.817）对基线 0.231s（0.229～0.251），5 例小批 3.728s 对 1.198s，逐例报告/ABC 相同；保留变慢样本交 1449 判断适用场景，不宣称提速。**1449 已归档交付（`aace-dev@270b915e54`）**：统一两模式（默认 `debug`、`release` 固定 `opt-level=3`），清单 v3/缓存/消费/恢复/差分完成；优化制备器 debug 冷建 17.9–22.1s（部分 ≤20s 未稳定）、release 68.9s（未达，rustc 57–60s）、无变 0.16–0.17s（达标）；编辑端到端 debug 20.5–25.4s/release 62.6–71.5s（5–10s 未达）；编译器 5 例 release 0.119s 对 debug 3.757s、基线 1.236s（debug 慢约 3 倍、release 快约 10 倍），Worker 固定开销约 1.7–1.8s/请求；默认 `debug`，复杂/性能显式 `release`，不按用例大小自动切换。详见 [报告](../../reports/plan-1449.md) 与指南 §6。

**并行纪律。** 1447 与 1448 都已包含 1430、1446，均不等待 1432、Parser 或 M5。两案按各自专树与材料目录独立交付：1447 先归档于 `1d49876c01`，1448 复核该基面新增差额后于 `60a30cab18` 归档，未引用对方工件。保留事件线语义与测试文件、共享锁和生产默认；本次共享 lowering 修正（`hir_adapter` 文本临时视图释放）经复审确认共同根因最小修复并随冻结 lowering/AV 消费者验证（见 1448 报告 R-05）。1448 未遇无法修复的原生阻塞，三案均已交付。1449 变基到含 1450/1451 的研发线后，为 1450 的 `checked_event.at` 补 owned `Str` clone 以满足直接 AC 的 MIR 所有权，两模式/事件/认证复验通过并合入。性能样本错峰采集。

**计量与交接。** 比较相同输入和预算，分开记录工具构建、预制、测试编译和执行。完整预制 ≤20 s、单模块编辑 5～10 s 或更快、无变重开 ≤1 s 为优化目标。由 1449 汇总实际收益、差距及适用范围，未测不写达标。1449 已交付默认 `debug`，复杂用例可显式选 `release`；两模式默认行为与迁移见指南 `docs/guides/gen1-build-modes.md`。关键验收保留两模式独立冷建与原基线对照。性能数字不能抵扣语义或恢复失败。

<a id="workflow"></a>

## 5. 研发线操作与验证（至 1454）

以下保留合流前实施规则供历史复核。当前分支规则以[第 7 节](#mainline)和 [M5 路线](v06-m5-delivery-roadmap.md#base)为准。

1. **记录基面。** 指定 Spark 负责人和本机冻结点，登记 `auto-lang/master`、`aace-dev`、`auto-parser/main`、实际采用的 `auto-ui` 及所需的 `auto-down` 提交、依赖锁、编译器/生成器、GrammarId、配置与生成摘要。首次建线按 [Design 78](../78-v06-aace-and-product-architecture.md#aace-dev) 办理，后续从已验集成点继续。分支名不能代替提交身份。
2. **独立专树。** 1456 按[双分支修复](#baseline)执行。其余 M4 研发案按已分配编号建 `plan-<NNN>-dev`，显式指定 `aace-dev` 为起点。现有 [new-wt-group.sh](../../../scripts/new-wt-group.sh) 固定 `master`，不直接用于此分支。021、027 只消费已归档的对应版本，不再安排原树执行。语言案反向消费指定 Parser 提交。各组用同级真实检出，禁止链接。沿用各仓材料登记、独立复审、移除前守卫和清理规则。
3. **Spark 本机验证。** Parser 按其计划执行生成、AV 和差分验证。语言仓以 [1395 的复建命令](../../reports/plan-1395.md) 和 [固定组](../../../scripts/test-groups.toml) 为起点。前端与存储选 `cargo t ace-aac ace-aac-frontend ace-aac-incremental`，增补实际受影响的语义、HIR、AV、直接 AC、A2R 及集成测试。改动原生入口按 1406 预制后补 `ace-aac-host`、`ace-aac-bridge`、`ace-aac-gen1` 的适用用例。旧固定组未执行生成版时须加入真实入口和反控。`ace-aac-syntax` 的 Windows 专项交 M8.5-C，空集和排除单列。
4. **分批合入。** 1456 只交各线自己的基线修复。生成器回 `auto-parser/main`，语言实现回 `auto-lang/aace-dev`。复审记录列出输入、实际路径、首次失败、差异归属、复验、合入点与 M8.5 待验项。任一项失败时保留已验组合，仅阻塞相应采用。主线同步后按差集重跑，禁止更改 M3/M3.5 已冻候选。

<a id="exit"></a>

## 6. 正式签收

[1454 r3](../../plans/archive/1454-m4-aace-joint-signoff.md) 已按 [Design 78 §2.3](../78-v06-aace-and-product-architecture.md#m4-integration) 和下列要求完成 Spark 研发线签收。最终范围、排除及恢复方式以[签收报告](../../reports/plan-1454.md)为准。

- **前端与语言矩阵。** 接 [1375](../../reports/plan-1375.md) 和[语言矩阵](../../specs/auto-test-case/language-feature-matrix.md)，按实际配置复核四个 Overlay（`auto-file-mode`、`auto-config`、`auto-age`、`auto-ui-component`）、[Parser-021](../../../../auto-parser/docs/plans/archived/021-aace-frontend-integration-and-m4-m5-parity.md) 指定的八门示范语法（SQL、YAML、pymini、tsmini、CSS、HTML、JSON、TOML）及真实工程。八门示范语法与 1428 的八个 Auto 配置分别核算。共同能力逐字节核 CST、十列 AST、诊断和原位置，再核绑定、类型与受检结果。新能力保留独立判据。`AC-SCOPE-PYTHON` 的 67 项按 [Gen1 外部服务归类](../../../crates/auto-test-cases/src/ac_gen1.rs)单列。
- **版本与差异。** [1418](../../plans/archive/1418-m3-language-candidate-acceptance.md) 的 J01 不覆盖 GUI。[1419](../../reports/plan-1419.md) 为 M3 有条件联签，保留 D06、OS-109 的原失败和未验项。M3.5 的 [1420](../../plans/archive/1420-m35-joint-milestone-signoff.md) 已有条件联签。按[四环境报告](../../reports/plan-1420.md)核对 M4 实际采用的版本、入口和回退，保留[开放项和复验范围](v06-m3-m35-execution.md#sequence)。不得把 Spark 适用的 AGE、LSP、组件和生成包失败后移。
- **UI 三案交汇。** 在同版生成包上重放 [UI-289、290、291](#closure) 的真实入口，核 LSP 未保存编辑和适用事件诊断、AGE 会话换代及组件事件效果。按案记录采用提交、旧实现保留范围和未验项。1440 的命令或 1432 的参考重放单独通过均不能代替 UI 接入。
- **Gen1 交汇。** 第五批三案均须交付。在最终组合以 1449 §6 分别用 `debug` 和 `release` 重放标量、陷阱、真实 1430 事件与 1446 形参，核相同输入下的诊断、受检结果、ABC 和执行，补清未配对项。由 1454 负责人复核 1449 的 V-05 和宿主差异，未通过不签收。M7、M8 和 M8.5 仍各有独立验证。
- **基线与差额。** 1454 V-05 已验[1456](#baseline)两线修复，主线批次记录见[§1.2](#parallel)。1455 已在实际合流树重验，沿用 Web 历史项的独立归因。
- **M4 出口。** Spark 上实际接入三类宿主、核完整适用矩阵及恢复，独立复核后按仓规做里程碑批量回归，记录冻结提交、首败与复验、未决项和 M5 接口。Windows 原生库、真实 IDE 专属路径和来宾装载、Wayland 等交 [M8.5-B～D](v06-m4-m13-platforms.md#m85)，无需开双端迁移案。1454 不合分支、不切默认、不打 Tag。主线合流已由 [1455](#mainline) 单独完成。

<a id="mainline"></a>

## 7. M4 主线合流计划

**[1455](../../plans/archive/1455-m4-aace-mainline-integration.md) · P1 · r2 · archived 7/7 · 已合入 `master@67eb8bdc2d` 并生效（2026-12-25）。** 第一父 `P2=1f185ec173cc477e8345aa80cb6f7f1621f961f9`，第二父 `D=a62544e3e83b3881a8a265ec37bd3101fc8ea1fb`（PLAN-1454 C4），共同祖先 `3e839ef02e`，树 `31aff66129d3e2e5ea4967e305ce52518cbf8dd9`。[报告](../../reports/plan-1455.md) · [复审](../../reviews/plan-1455.md) · [Design 78](../78-v06-aace-and-product-architecture.md#m4-mainline)。**当前 M5～M8 开发基面已切换为 `master`。** `aace-dev` 只读保留于 `a62544e3e8`。

**合流裁定与开放债务。** r2 按用户批准选项 1 仅对 `config == "config-document"` 接入精确 3 行 PLAN-1436 EOF trivia 守卫，登记 `D-M4-1455-AUTOPARSER-1436-EOF`（待 `auto-parser` 补齐 `top == 0 &&` 并重锁）；其余 7 个配置与所有 AST/角色断言保持不变。初版候选 `237459d8fd`（父 `509f1c99a4`）未落地，已按 §5.3 在最新 `P2` 重建为 `M2=67eb8bdc2d`。

| 历史步骤 | Spark 交付 | 当时的放行条件 |
|---|---|---|
| 1. 接签收组合 | 核 1454 通过结论、归档和冻结清单，列 1456 两线修复、其他增量、已交 1439 与 1441～1444、共享文件及在途案。1457～1459 和[第三批](v06-m5-delivery-roadmap.md#third)仅登记进度，不带入实施提交或换用外仓新版 | 新增差异均已复审并补验，冻结两端，`plan-1455-dev` 从主线提交建树 |
| 2. 验合流候选 | 保留两父历史，逐项核 1044 最终身份、依赖锁、共享编译器、计划簿和规范。默认 RACE 在无 AACE 预制环境可用，显式 AACE 同版重验 1454 r3 交点（含 V-06），演练撤销和恢复 | 独立复审通过，冻结并集通过，确认两端未漂移后才快进 `master` |
| 3. 交接基面 | 核主线与候选一致，复验关键入口，登记生效后按[第二批](v06-m5-delivery-roadmap.md#migrate)与[第三批](v06-m5-delivery-roadmap.md#third)的不同起点移交在途案。`aace-dev` 只读保留，确认无遗留依赖和独有工作后另行退役 | [M5 后续](v06-m5-delivery-roadmap.md#base)至 M8 只在 Spark 从 `master` 分案并合回。生产默认仍为 RACE，正式替换归 [M8.5-E](v06-m4-m13-platforms.md#m85) |

**回退。** 落地前失败保留原两线。落地后失败暂停相关合入，在专树按第一父撤销实际合流，验证原 RACE 和已验研发组合后恢复分线。保留失败证据、修复责任、重验范围和重新合流条件，不覆盖 1454 的历史签收结论。
