# 联合 M4 · 可配置生成式前端与共享语言语义统一

2026-12-24 · r12 · [版本路线](../../roadmap-v0.6.md#joint-m4-m13) · [研发分支](../78-v06-aace-and-product-architecture.md#aace-dev) · [前端职责](../78-v06-aace-and-product-architecture.md#generated-frontend) · [AutoParser Phase 8](../../../../auto-parser/docs/design/roadmap.md#phase8)

**M4 语言仓已归档 17/18 案，1 案待启动。** [首批](#spark-first) 5/5、[第二批](#spark-second) 7/7、[第三批](#spark-third) M4 两案 2/2、[第四批](#closure) 1/1、[第五批](#gen1) 2/3。1447 已归档交付 `aace-dev@1d49876c01`（[报告](../../reports/plan-1447.md) · [复审](../../reviews/plan-1447.md)）；1448 已归档交付 `aace-dev@60a30cab18`（[报告](../../reports/plan-1448.md) · [复审](../../reviews/plan-1448.md)）；1432 已归档交付 `aace-dev@8472c2b47a`（[报告](../../reports/plan-1432.md) · [复审](../../reviews/plan-1432.md)）；1449 已具备两案交付输入、待启动（drafting 0/6）。按归档状态统计，1440 的未闭项另列。1439 归 [M5](v06-m5-delivery-roadmap.md#spark)，UI 与解析器计划分仓统计。M4 尚未签收。

<a id="entry"></a>

## 1. 当前实施顺序

**1432 实施，1447、1448 已交付，1449 待启动。** 1432 已冻结七类样本，正在做 T-02。1447 已复审合入 `aace-dev@1d49876c01`（r2 6/6，[归档计划](../../plans/archive/1447-m4-aace-gen1-preparation-cache.md) · [报告](../../reports/plan-1447.md)）；1448 已复审合入 `aace-dev@60a30cab18`（r2 6/6，[归档计划](../../plans/archive/1448-m4-aace-gen1-direct-ac.md) · [报告](../../reports/plan-1448.md)）。1449 已具备两案均合入且可在新树复建的开工输入，仍为 drafting 0/6，待启动 T-01。当前研发线为 `aace-dev@60a30cab18`，包含 [M5 首批](v06-m5-delivery-roadmap.md#spark) 四案。各专树保留实际验证版本，合入前核对新增差额。

| 顺序 | 当前动作 | 下一步的放行条件 |
|---|---|---|
| 1 · 事件与宿主 | [1432](../../plans/archive/1432-m4-aace-consumer-replay.md) · executing 2/8。T-01 已同步至含 [1430](../../reports/plan-1430.md) 和 [1446](../../reports/plan-1446.md) 的 `3833e43316`，冻结样本、工具与宿主版本。T-02 已进入消费回放，14:50 开发轮 4/9 通过，待核样本、增量与比较器反例 | T-02 逐例验证真实执行和拒绝路径，T-02b 同版复核比较器、连续增量和上游修复。T-03 重试 AGE 对照与恢复，T-04 交可重放结果，T-05 复审、T-06 合入 |
| 1 · 已交预制缓存 | [1447](../../plans/archive/1447-m4-aace-gen1-preparation-cache.md) 已归档交付 `aace-dev@1d49876c01`（r2 6/6）。release 命中 0.19～0.23s、冷建 46.7～48.8s；单模块编辑 37.56～39.94s、完整预制 ≤20s 未达，交 1449 | 1449 待 1448 合入后接统一模式；1444 缓存边界与 1441 共享规范变动已随变基基面纳入并复核 |
| 1 · 已交原生编译 | [1448](../../plans/archive/1448-m4-aace-gen1-direct-ac.md) 已归档交付 `aace-dev@60a30cab18`（r2 6/6，[报告](../../reports/plan-1448.md) · [复审](../../reviews/plan-1448.md)）。独立 `--spark-compile` 探针，直接 AC→MIR→Cranelift→ARM64 ELF；14/257/43/17 与 `missing_name`、拒绝/回收/恢复与变基冻结并集、新树复建通过；冷建中位 102.76s 对基线 101.04s（慢 1.72s），单例运行 0.767s 对 0.231s，保留变慢样本交 1449 | 1448 交可复建入口与记录；1449 可接统一 `debug`/`release` 模式、Worker 与跨模式隔离 |
| 2A · 1432 交付后 | [UI-290 · AGE](../../../../auto-ui/docs/plans/290-m4-aace-age-checked-events.md) 与 [UI-291 · 组件](../../../../auto-ui/docs/plans/291-m4-aace-component-event-arguments.md) 各自核[开工输入](#closure)。用 1432 样本补 [UI-289 · LSP](../../../../auto-ui/docs/reports/plan-289.md) 事件诊断 | 1432 复审合入且对应结果可调用后两案并行，分别验会话效果和组件参数。若仅有测试内入口，先补对应导出能力。无需等待 1449 |
| 2B · 两案交付后 | [1449](../../plans/1449-m4-aace-gen1-build-modes.md) · drafting 0/6。1447、1448 均已复审合入且可在新树复建（`aace-dev@1d49876c01` / `aace-dev@60a30cab18`），可开始 T-01；不等待 1432 或 UI 交件 | `debug`、`release` 均验真实消费、错误拒绝、同源差分与回退。1430 与 1446 已具备 V-05 的事件输入，随本案重放 |
| 3 · Spark 签收 | 汇合 2A、2B 交件与 M3、M3.5 实际签收组合，按 [第六节](#exit) 在同版复核 | 核真实宿主、生成包、受检结果、恢复和批量回归，交 [M5](v06-m5-delivery-roadmap.md#spark) 及 [M8.5](v06-m4-m13-platforms.md#m85) |

**事件前置已满足。** [1430](../../plans/archive/1430-m4-aace-checked-events.md) r3 7/7，合入 `aace-dev@5747df5bf`，包含 1446 的 `c25b9f451`。[复审](../../reviews/plan-1430.md)与[报告](../../reports/plan-1430.md)已交。具名 spec 形参正例已发布 ABC 并读回 7，坏实参按作者跨度拒绝。泛型函数自身发布仍未验。1432 复用实际入口，不重复立案。

**交接与回归。** UI-289 已归档，UI 主线核至 `66004bd5`。Parser-021、027 已归档，1432 核对 1436 的 EOF trivia 差额、适配器来源及 `#![script]` 参考样本。1430 触发的 [Spark 主线批次](../../plans/.last-batch-regression.json) 有 32 项通过、2 项失败、1 项不适用。该批次覆盖变基前 `master@deb07c2a64`（归档记录现为 `7f13e88632`），保留原收据，不能据此判定当前研发线或合流后主线全绿。

**版本与并行条件。** 1430 交付与 1432 的复验沿用 1428 的 `tests/aac-syntax/fixtures/aace-frontend/profiles.locked.json`，源提交为 `auto-parser@8125b5c`。变基后的 `6ca4374` 模板相同，core 等依赖存在差额。分支名不能替代工具身份。021 已归档，第二批继续按实际消费版本验证。若原组合触发影响验收的差异，保留失败，修复后重放。采用新生成包时另行重锁、复验并演练旧版恢复。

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
- **上游重放。** Parser-021 T-04b、1428/1429/1431 T-02b 与 1430 T-01b 的落地提交均已在 `aace-dev` 或 `auto-parser` 主线。`8125b5c` 与 `2f7175c` 只在 `plan-021-dev`，与主线在生成器源码上零差异；`conf-a`、`conf-b` 未重新生成。
- **未闭。** `aace-dev` 不含产品线 1436（`d51298ef6`、`8b607017a`），其语法与增量改动正是本案 Rust 参考路径所依赖的库；两线合流后须复验清单分母与七类冻结值。七类均无生成前端对等，`generated_auto_av_status` 仍为占位。真实 LSP 进程与 Windows 专属项交 UI 的接入案与 M8.5。

<a id="spark-third"></a>

## 4. 第三批与 M5 前置 · 语言仓三案已归档

[Design 78](../78-v06-aace-and-product-architecture.md#m4-parallel) · [生成器候选规则](../../../../auto-parser/docs/design/06-aace-generated-auto-frontend.md#candidate)。下表列研发线交付和独立待验项。

| 范围 | 计划与提交 | 已交付 | 下游与限制 |
|---|---|---|---|
| 生成器 | [Parser-027](../../../../auto-parser/docs/plans/archived/027-aace-incremental-diagnostics-and-host-output.md) · 已归档 6/6 | `64219b2` 交增量诊断、整数范围与宿主输出候选，八配置各 +8,002 B | 1428 锁未变。核含 `auto-ape::parse_editor_parser_manifest` 的基础库与 1436 的参考差异。按 `a535518` 的测试入口可用 `AUTO_LANG_AACE_DEV_ROOT` 指定独立只读适配器检出，分别记录两份提交并实测。采用时重新锁定、核实生成字节、重放受影响项并演练回退 |
| M4 | [1437 · 严格恢复](../../plans/archive/1437-m4-aace-strict-restore.md) · 已归档 · r1 · 5/5 · `c0db8f28f` | 缺前端记录先拒绝热读再冷建，单元冲突时拒绝发布。[报告](../../reports/plan-1437.md) · [复审](../../reviews/plan-1437.md) | Spark 固定组 61/61，另有 136 项 AV 消费端测试通过。完整 `cargo t ace-av` 受 `ace_trace_runtime.lib` 阻塞，交 M8.5-C |
| M4 → M5 | [1438 · 外部生成包消费](../../plans/archive/1438-m4-aace-external-bundles.md) · 已归档 · r1 · 5/5 · `e279d405a` | `prepare-m4-profile --bundle` 校验五文件、原子发布、磁盘重开并在 AV 执行。[报告](../../reports/plan-1438.md) · [复审](../../reviews/plan-1438.md) | 8 配置 40/40 文件一致，18 项 CLI 负控均拒绝，固定组 98/98、26/26。交 Parser-021 V-04，M8.5-B～D 补平台实测 |
| M5 前置 | [1439 · 旧表独立重建与旧工具退役](../../plans/archive/1439-m5-aace-grammar-rebuild.md) · 已归档 6/6 · `ef7e6bf27` | 以 `aac-grammar-table` 替代旧工具并更新两份规范。[报告](../../reports/plan-1439.md) · [复审](../../reviews/plan-1439.md) | 固定组 267/267，退役前后隔离重建通过。M8.5-B～D 待复验 |

**交接边界。** 1437 的严格恢复为显式选项，旧调用者仍走兼容路径，生成前端六轴和外部 AGE 会话尚待实测。1438 的原工具构建曾因 `ace-native → rustix` 锁项缺失退出 101，获准离线重建并还原锁后才验证 40 个文件。该记录与 1432 的 UI 构建首败分开处理。1439 仅在 `aace-dev` 退役旧表生成工具，手写前端继续保留。[Parser-022](../../../../auto-parser/docs/plans/022-aace-handwritten-frontend-retirement-and-true-bootstrap.md) 仍属 M7 草案，0/6。

<a id="closure"></a>

## 4A. 第四批与 M4 收尾顺序

**第四批交付。** [1440 · 生成版工程检查](../../plans/archive/1440-m4-aace-project-check.md) 一期在研发线交付 `68a8f25d8`，已将 1431 的工程检查引出为可独立启动的 `m4-project-check`，一进程一请求，区分诊断、传输失败与成功清空。[报告](../../reports/plan-1440.md) · [复审](../../reviews/plan-1440.md)。r2 已归档 10/11。二期在 `master@d8c5c19db` 修复 12 项 Rust 红，整仓批次仍有 Web 历史提交缺失与 AAC Design 59 摘要失配，详见归档 §9～10。不能由此认定研发线或整仓已绿。UI-289 已采用一期，事件路径接 1432，冻结时按同版重放。

**UI 三案已归档 1/3。** Spark 已在 `auto-ui/master` 分配 UI-289～291，289 已归档 6/6，290、291 均为 r1 草案 0/6，单列于 [UI 计划簿](../../../../auto-ui/docs/plans/README.md#m4-ui) 和 [UI 联合路线 §9](../../../../auto-ui/docs/design/autoui/m3-linux-runtime-and-delivery.md#joint-m4-m13-ui)，不计入语言仓 18 案。交接核至 `auto-ui/master@66004bd5`。各案从已登记计划的 UI 主线建立独立工作树，复审后合回 UI 主线。1432 的 `5245b313` 仅为前期参考，开工须记录实际版本组合和锁。

**UI-289 已交付（2026-12-24）。** 采用提交 `auto-ui/master@e3cf2777`（实现 `b59daa2b`，复审 `e235efc3`；[报告](../../../../auto-ui/docs/reports/plan-289.md) · [复审](../../../../auto-ui/docs/reviews/plan-289.md) · [归档](../../../../auto-ui/docs/plans/archive/289-m4-aace-lsp-project-diagnostics.md)）。显式启动配置选生成版诊断并保留默认 RACE/声明/补全职责；真实 `m4-project-check` 取 1440 一期 `aace-dev@68a8f25d8` 预制生成包（身份 `265a267636d6e39b32530e4b8870ba56e8d0f60aa6ad5497ee6cd58572185107`），真实 LSP 进程在 Spark Linux ARM64 验未保存依赖编辑、UTF-16/CRLF/emoji/EOF、修复清空、失败保旧、迟到拒收与取消/回收；默认 15s 可配置检查预算，超时报告且不发布/不清空。受检事件样本等 1432 交付后在 M4 补验。真实 IDE、Windows 和 Aunix 原生接入按 M8.5 的平台分工复验。

| UI 计划及开工输入 | 实际入口 | 交付与拒绝条件 |
|---|---|---|
| [UI-289 · LSP](../../../../auto-ui/docs/plans/archive/289-m4-aace-lsp-project-diagnostics.md) · 已交付（`auto-ui/master@e3cf2777`，实现 `b59daa2b`） | `crates/auto-lsp/src/m4_project.rs` 新增显式四环境项选择的生成版诊断后端，保留默认 RACE/声明/补全职责；真实工具与预制生成包（`aace-dev@68a8f25d8`） | 真实进程已验未保存依赖、URI、中文与 emoji 的 UTF-16、CRLF、EOF、迟到拒收、修复清空、失败保旧、超时/取消/关服回收与快照清理。事件样本等 1432 后补；IDE 与 Windows 验证交 M8.5-C，Aunix 交 M8.5-B、D |
| [UI-290 · AGE](../../../../auto-ui/docs/plans/290-m4-aace-age-checked-events.md) · 待 1432 交出可调用的会话事件结果、来源与代际 | `compile_age_package_with_scenario`、`crates/age-ace-session/src/age_session_core.rs` 的 `AgeSession::send_args*` 与 `update_module_checked` | 用 `legacy_ui_events_and_lifecycle_1297` 的 `p1297_ev_send_args_updates_multiple_fields` 和 `s3` 验两字段效果、坏编辑保旧、修复后拒收旧代事件。须能追溯到本次受检输入 |
| [UI-291 · 组件编译](../../../../auto-ui/docs/plans/291-m4-aace-component-event-arguments.md) · 待 1432 交出同源样本、实参绑定、类型和原文位置 | `crates/auto-ui-compiler/src/ui_gen/rust.rs` 的 `rewrite_if_event_arg` 及其上游，从真实组件跟到发射和事件效果 | 普通参数的绑定、类型和错误位置复用语言结果。核一次求值、错误无效果。逐处列明已移除的重复解释、保留的领域规则及目标代码生成 |

**先核事件接口。** 1432 已冻结同版清单。依次完成 T-02 真实执行、T-02b 增量复验、T-03 只读宿主对照、T-04 移交说明，再复审合入。若结果仍仅能从测试内部调用，先由 Spark 给语言仓补立受检事件导出与调用案，提供可重放输入、代际和错误返回，再接上述事件消费者。不得把 Rust 参考通过记成生成版已接入。1432 不扩为跨仓改造案。UI-290、291 可各自先核版本、准备样本。入口满足本案条件即可独立实施，单人排班先 290 再 291。

**进入冻结。** 事件主线、1446、1440、[第五批](#gen1) 与 UI-289、290、291 的实际采用提交均可取得后，核对 §6 矩阵、生成包版本及实际产品差额。021 的 M4 交件按适用性复核，不等待整个 M5。若原锁影响必验项，须以修复组合重锁、复验及回退后才能签收。

<a id="gen1"></a>

## 4B. 第五批 · Gen1 快速预制与两种构建模式

[Design 78 §2.2](../78-v06-aace-and-product-architecture.md#m4-gen1) · [1406 原路径](../../reports/plan-1406.md)。本批只在 Spark Linux ARM64 实施，解决反复修改 AACE 后等待编译器重建的问题。下表是三案进度主入口。各案的代码与合入目标为 `aace-dev`，取号、状态和归档在 Spark `master`。

| 计划与状态 | 独占写入及开工输入 | 独立交件与验收 |
|---|---|---|
| [1447 · 快速预制与增量缓存](../../plans/archive/1447-m4-aace-gen1-preparation-cache.md) · P0 · r2 · 已归档 6/6（`aace-dev@1d49876c01`） | 优化 release 制备器无改动命中 0.19～0.23s（≤1s 达标；开发 1.87s），冷建 46.7～48.8s，单模块编辑 37.56～39.94s + Cargo 4.5～4.8s；编辑 5～10s 与完整预制 ≤20s 未达（主因 rustc 27.9～38.8s + Gen0/A2R 9.8s），交 1449 综合评估。独占写入与 1430 模块装配保留；1444/1441 变基基面已复核 | 交付通用身份校验与发布机制、A2R 增量复用与 Gen0 计时；冷建/真命中/实改失效/单换工具/破损/并发/中断保旧实测，原参数对照与优化件隔离 | [报告](../../reports/plan-1447.md) · [复审](../../reviews/plan-1447.md) |
| [1448 · 直接 AC 与 Cranelift](../../plans/archive/1448-m4-aace-gen1-direct-ac.md) · P0 · r2 · 已归档 6/6（`aace-dev@60a30cab18`） | 独立 `probe-native-compile --spark-compile` 直连 AC→共享 MIR→Cranelift→LLD ARM64 ELF：66 输入/94 装配模块、A2R/AC 闭包逐项同摘要；`14/257/43/17` 报告/ABC 与 A2R 基线逐字节同，AV 得值，`missing_name` 两模式 `bind.unresolved 0 23..35`；9 execve 无 rustc/A2R、限额 64/4/16/128 MiB 原值、生效授权 5 项；缺库/缺权限/错架构/坏 ELF/超时/链接失败各具名且保旧回收；冷建中位 102.76s vs 基线 101.04s（慢 1.72s），单例 0.767s vs 0.231s，保留变慢样本交 1449；判归 1449 判断适用场景 | 交可复建入口、记录格式、指南与 SD-01；变基冻结并集 + 新树复建通过；不做公开模式/缓存/Worker 接线 | [报告](../../reports/plan-1448.md) · [复审](../../reviews/plan-1448.md) |
| [1449 · 两种构建模式与差分](../../plans/1449-m4-aace-gen1-build-modes.md) · P1 · r2 · drafting 0/6 | 等两案均复审合入且可复建。独占统一命令、模式清单、跨模式缓存和消费者准入 | `debug` 用标准 AC → Cranelift，`release` 暂用 A2R → rustc/LLVM。两者均验同源结果、错件拒绝、显式回退和周转时间。旧 A2R 参数只作回归对照 |

**实测范围。** 1447 已归档交付：优化 release 制备器冷建 46.7～48.8s、无改动重开 0.19～0.23s（≤1s 达标）、单模块编辑 37.56～39.94s（5～10s 未达）、完整预制 ≤20s 未达，差距交 1449；开发制备器冷建 87.36s/命中 1.87s。1448 已归档交付：直接 AC 冷建中位 102.76s（100.41～103.54）对 A2R 基线 101.04s（100.77～103.99），中位慢 1.72s（样本差 −0.45～+1.72）；分段 check 17.4～17.6s、lowering 5.6～5.8s、units_admit 26.0～28.0s、emit 42.5～43.5s、link 0.74～0.79s、`publish_ms` 6.6～6.9s；产物编译器单例 `14` 0.767s（0.759～0.817）对基线 0.231s（0.229～0.251），5 例小批 3.728s 对 1.198s，逐例报告/ABC 相同；保留变慢样本交 1449 判断适用场景，不宣称提速。无变更重开、实改重建、首次生成分别统计；两案均合入并可在新树复建，1449 可启动 T-01。

**并行纪律。** 1447 与 1448 都已包含 1430、1446，均不等待 1432、Parser 或 M5。两案按各自专树与材料目录独立交付：1447 先归档于 `1d49876c01`，1448 复核该基面新增差额后于 `60a30cab18` 归档，未引用对方工件。保留事件线语义与测试文件、共享锁和生产默认；本次共享 lowering 修正（`hir_adapter` 文本临时视图释放）经复审确认共同根因最小修复并随冻结 lowering/AV 消费者验证（见 1448 报告 R-05）。1448 未遇无法修复的原生阻塞，两案均已交付，1449 可启动。性能样本错峰采集。

**计量与交接。** 比较相同输入和预算，分开记录工具构建、预制、测试编译和执行。完整预制 ≤20 s、单模块编辑 5～10 s 或更快、无变重开 ≤1 s 为优化目标。由 1449 汇总实际收益、差距及适用范围，未测不写达标。1449 拟交付默认 `debug`，复杂用例可显式选 `release`。关键验收保留两模式独立冷建与原基线对照。性能数字不能抵扣语义或恢复失败。

<a id="workflow"></a>

## 5. 研发线操作与验证

1. **记录基面。** 指定 Spark 负责人和本机冻结点，登记 `auto-lang/master`、`aace-dev`、`auto-parser/main`、实际采用的 `auto-ui` 及所需的 `auto-down` 提交、依赖锁、编译器/生成器、GrammarId、配置与生成摘要。首次建线按 [Design 78](../78-v06-aace-and-product-architecture.md#aace-dev) 办理，后续从已验集成点继续。分支名不能代替提交身份。
2. **独立专树。** 语言仓按已分配编号建 `plan-<NNN>-dev`，显式指定 `aace-dev` 为起点。现有 [new-wt-group.sh](../../../scripts/new-wt-group.sh) 固定 `master`，不直接用于此分支。021、027 只消费已归档的对应版本，不再安排原树执行。语言案反向消费指定 Parser 提交。各组用同级真实检出，禁止链接。沿用各仓材料登记、独立复审、移除前守卫和清理规则。
3. **Spark 本机验证。** Parser 按其计划执行生成、AV 和差分验证。语言仓以 [1395 的复建命令](../../reports/plan-1395.md) 和 [固定组](../../../scripts/test-groups.toml) 为起点。前端与存储选 `cargo t ace-aac ace-aac-frontend ace-aac-incremental`，增补实际受影响的语义、HIR、AV、直接 AC、A2R 及集成测试。改动原生入口按 1406 预制后补 `ace-aac-host`、`ace-aac-bridge`、`ace-aac-gen1` 的适用用例。旧固定组未执行生成版时须加入真实入口和反控。`ace-aac-syntax` 的 Windows 专项交 M8.5-C，空集和排除单列。
4. **分批合入。** 生成器回 `auto-parser/main`，语言实现回 `auto-lang/aace-dev`。复审记录列出输入、实际路径、首次失败、差异归属、复验、合入点与 M8.5 待验项。任一项失败时保留已验组合，仅阻塞相应采用。主线同步后按差集重跑，禁止更改 M3/M3.5 已冻候选。

<a id="exit"></a>

## 6. 正式签收

- **前端与语言矩阵。** 接 [1375](../../reports/plan-1375.md) 和[语言矩阵](../../specs/auto-test-case/language-feature-matrix.md)，按实际配置复核四个 Overlay、八门示范语言及真实工程。共同能力逐字节核 CST、十列 AST、诊断和原位置，再核绑定、类型与受检结果。新能力保留独立判据。`AC-SCOPE-PYTHON` 的 67 项按 [Gen1 外部服务归类](../../../crates/auto-test-cases/src/ac_gen1.rs)单列。
- **版本与差异。** [1418](../../plans/archive/1418-m3-language-candidate-acceptance.md) 的 J01 不覆盖 GUI。[1419](../../reports/plan-1419.md) 为 M3 有条件联签，保留 D06、OS-109 的原失败和未验项。M3.5 的 [1420](../../plans/archive/1420-m35-joint-milestone-signoff.md) 已有条件联签。按[四环境报告](../../reports/plan-1420.md)核对 M4 实际采用的版本、入口和回退，保留[开放项和复验范围](v06-m3-m35-execution.md#sequence)。不得把 Spark 适用的 AGE、LSP、组件和生成包失败后移。
- **UI 三案交汇。** 在同版生成包上重放 [UI-289、290、291](#closure) 的真实入口，核 LSP 未保存编辑和适用事件诊断、AGE 会话换代及组件事件效果。按案记录采用提交、旧实现保留范围和未验项。1440 的命令或 1432 的参考重放单独通过均不能代替 UI 接入。
- **Gen1 交汇。** 第五批三案均须交付。在最终组合以 1449 §6 分别用 `debug` 和 `release` 重放标量、陷阱、真实 1430 事件与 1446 形参，核相同输入下的诊断、受检结果、ABC 和执行，补清未配对项。由 M4 冻结负责人复核 1449 的 V-05 和宿主差异，未通过不签收。M7、M8 和 M8.5 仍各有独立验证。
- **M4 出口。** Spark 上实际接入三类宿主、核完整适用矩阵及恢复，独立复核后按仓规做里程碑批量回归，记录冻结提交、首败与复验、未决项和 M5 接口。Windows 原生库、真实 IDE 专属路径和来宾装载、Wayland 等交 [M8.5-B～D](v06-m4-m13-platforms.md#m85)，无需开双端迁移案。M4 不切默认、不合入产品线、不打 Tag。
