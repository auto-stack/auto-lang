# 联合 M4 · 可配置生成式前端与共享语言语义统一

2026-12-24 · r7 · [版本路线](../../roadmap-v0.6.md#joint-m4-m13) · [研发分支](../78-v06-aace-and-product-architecture.md#aace-dev) · [前端职责](../78-v06-aace-and-product-architecture.md#generated-frontend) · [AutoParser Phase 8](../../../../auto-parser/docs/design/roadmap.md#phase8)

**M4 语言仓已归档 12/14 案。** [首批](#spark-first) 5/5、[第二批](#spark-second) 4/6、[第三批](#spark-third) M4 两案 2/2、[第四批](#closure) 1/1。1440 已归档，1430 实施中，1432 已完成准备并等待 1430。1439 计入 [M5](v06-m5-delivery-roadmap.md#spark)。分母只计已取号的语言仓 M4 研发案，宿主、解析器与两端分别验收，M4 尚未签收。

<a id="entry"></a>

## 1. 当前实施顺序

2026-12-23 晚，按取号前计划簿 `master@004f112d4`、研发线 `aace-dev@c0db8f28f` 和 `auto-parser/main@cbd94fc` 核对。**1430 → 1432 仍是事件交付顺序。1440 和 Parser-027 可同时开始。** [M5 四案](v06-m5-delivery-roadmap.md#spark) 均可用已归档输入独立实施。

| 顺序 | 负责计划和当前动作 | 完成条件 |
|---|---|---|
| 1 · 当前 | [1430](../../plans/1430-m4-aace-checked-events.md) 沿用已同步 1438、1437 的原树，保全本地改动。先核 T-01、T-01b，再做 T-02～T-04 | 通过生成前端和受检执行路径运行 Counter，错误在生效前拒绝且实参位置正确。T-05 独立复审后 T-06 合入 `aace-dev`，交明确提交 |
| 同期 · 语言仓 | [1440](../../plans/archive/1440-m4-aace-project-check.md) 已归档，从 1431 引出独立检查命令，验证普通工程和未保存的跨文件编辑 | 新进程可区分有诊断、可清空、工具失败和旧结果。交 UI 仓 LSP，不等事件或 M5 会话 |
| 同期 · 解析器仓 | [Parser-027](../../../../auto-parser/docs/plans/027-aace-incremental-diagnostics-and-host-output.md) 确认后在独立专树验证词法诊断、编辑头整数范围和宿主输出 | 用 [1438](../../reports/plan-1438.md) 已交外部消费路径做版本对照，交新旧八套差异与恢复方法。无须等 1430 或 021 归档，不改当前锁 |
| 同期 · 准备 | [1432](../../plans/1432-m4-aace-consumer-replay.md) 保留原树和 T-00 提交。可先核对干净的同级 UI、语言仓提交和锁，准备 AGE 对照环境 | 记录 UI 构建首败和重试条件。正式 T-01～T-06 仍待 1430，环境准备不计作 T-03 通过 |
| 2 · 1430 合入后 | 1432 在原树同步含 1430 的研发线。T-01 冻结七类输入，T-02 跑实际消费者，T-02b 在同一版本重验比较器、连续增量与上游修复 | T-03 核 AGE 事件、坏编辑与回退。T-04 交差异，T-05 独立复审、T-06 合入后完成第二批 |
| 3 · 分路接入 | 按[宿主分工](#closure)，1440 交付后可先接 LSP。1432 交付后接 AGE 会话及 AutoUI 组件事件 | 能追溯生成包、受检事件及原文诊断。核坏编辑保旧、迟到事件拒绝、修复清空，逐项清退重复解释和运行时改写 |
| 4 · 联合签收 | 核 M3、M3.5 候选差额，冻结同版输入，分别执行 [M4-W、M4-A](v06-m4-m13-platforms.md#m4) | 汇总 Windows、Aunix x64 的独立结果和回退证据，按 [§6](#exit) 决定签收。M5 的跨端项目另列 |

**1430 的实际起点。** `plan-1430-dev@c0db8f28f` 已同步 1438 和 1437。核对时 11 个已跟踪文件有改动，另有 `checked_event.at` 与 `checked_events.rs` 两个未跟踪文件。按计划记录保留 0/7，正式交付以独立复审和合入提交为准。1430、1440 交付时分别按 10 的倍数核对批量回归收据，分开记录主检出与研发线覆盖。

**版本与并行条件。** 1430、1432 继续使用 1428 的 `tests/aac-syntax/fixtures/aace-frontend/profiles.locked.json`，源提交为 `auto-parser@8125b5c`。变基后的 `6ca4374` 模板相同，core 等依赖存在差额。分支名不能替代工具身份。第二批不等待 Parser-027 或 Parser-021 整案归档。若原组合触发影响验收的差异，保留失败，修复后重放。采用新生成包时另行重锁、复验并演练旧版恢复。

<a id="spark-first"></a>

## 2. Spark 首批 · 已归档

生成器由 auto-parser 维护。语言仓只消费确定版本的生成物。以下提交是各案交付点，后续组合按 §1 取用。

| 计划 | 研发线提交 | 已交结果及证据 |
|---|---|---|
| [1422 · 语料对照](../../plans/archive/1422-m4-aace-corpus.md) | `d82213dfd` | 47 文件、821 Case、3104 检查、69 项无标准配对 AV。初始清单与七类配对由 1432 复算。[报告](../../reports/plan-1422.md) · [复审](../../reviews/plan-1422.md) |
| [1423 · 前端装配](../../plans/archive/1423-m4-aace-frontend.md) | `2ff93402e` | 显式选择手写或生成版，五模块 scalar 经 Checked HIR、280 B ABC 执行为 14。[报告](../../reports/plan-1423.md) · [复审](../../reviews/plan-1423.md) |
| [1424 · 原文位置](../../plans/archive/1424-m4-aace-source-map.md) | `2a7d4813b` | 原生目录 512 KiB 准入、UTF-8、跨页、插值与修复。生成版工程由 1428 复验。[报告](../../reports/plan-1424.md) · [复审](../../reviews/plan-1424.md) |
| [1425 · 领域与普通语义](../../plans/archive/1425-m4-aace-domain-semantics.md) | `5fd9e92e2` | 处理器作用域、角色与结构检查。载荷类型和真实执行交 1430。[报告](../../reports/plan-1425.md) · [复审](../../reviews/plan-1425.md) |
| [1426 · 增量与合流](../../plans/archive/1426-m4-aace-incremental-parity.md) | `4f01269d7` | 前端六轴身份、失效及恢复，旧组合下 scalar、JSON 各 100 步。身份实际接线见 1431，连续状态重放交 1432。[报告](../../reports/plan-1426.md) · [复审](../../reviews/plan-1426.md) |

[Parser-020](../../../../auto-parser/docs/plans/archived/020-aace-aot-auto-frontend-codegen.md) 已归档 6/6。[Parser-021 r3](../../../../auto-parser/docs/plans/021-aace-frontend-integration-and-m4-m5-parity.md#m4-handoff) 执行中 5/7。T-01～T-04 和 T-04b 已交 Spark 结果，原 T-04b 复审和测试加固为 `6093321`、`0ee413d`，变基后为 `08bda3b`、`d086940`。T-05 已有 SDK 重建、插件生命周期、1438 外部消费与 1439 旧工具退役证据。Windows 和 Aunix 仍待分期实测，T-06 待最终复核。

<a id="spark-second"></a>

## 3. Spark 第二批 · 工程、事件与编辑诊断

按[生成模块的消费边界](../78-v06-aace-and-product-architecture.md#m4-generated-consumers)区分现有宿主参考、AACE 实际执行和宿主已采用。已交项按合入先后列出。1431 先行归档，1430 的新事件结果在 1432 复验，不重开 1431。

| 计划 | 状态 | 交付范围或下一步 |
|---|---|---|
| [1427 · 多配置装配](../../plans/archive/1427-m4-aace-generated-profiles.md) | 已归档 · `434d6f74e` | 七配置加普通 Auto 对照，严格与容错入口。初版生成器 `2f7175c` 已由 1428 重锁。[报告](../../reports/plan-1427.md) · [复审](../../reviews/plan-1427.md) |
| [1429 · 方言角色](../../plans/archive/1429-m4-aace-domain-rows.md) | 已归档 · `e03ffbb90` | 同代十列 AST 与五列角色行、真实 Config 结构与消息声明。交 1430 载荷来源，交 1432 独立 Config 样本。[报告](../../reports/plan-1429.md) · [复审](../../reviews/plan-1429.md) |
| [1428 · 目录、插值与跨模块编译](../../plans/archive/1428-m4-aace-generated-project.md) | 已归档 · `94a3e0c2c` | 八配置重锁，512 KiB 格式串实跑。两文件执行 1 → 9 → 拒绝 → 1，交 `catalog_project` 的导入边、文件身份与原文位置。[报告](../../reports/plan-1428.md) · [复审](../../reviews/plan-1428.md) |
| [1431 · 编辑诊断](../../plans/archive/1431-m4-aace-editor-diagnostics.md) | 已归档 · `7018b42c7` | 文件位置、版本接收、旧结果拒绝和前端身份恢复。交 1432 工程、会话及原始诊断序列。[报告](../../reports/plan-1431.md) · [复审](../../reviews/plan-1431.md) |
| [1430 · 受检事件](../../plans/1430-m4-aace-checked-events.md) | 执行中 · r2 · 0/7 | 按真实 `age-on-*` 节点绑定载荷，核 Counter 依次接收 7、5 后的两字段 (7,7) → (12,5)。错类型、错数量和越域必须在效果前拒绝，保留作者实参位置 |
| [1432 · 同源复验与宿主交接](../../plans/1432-m4-aace-consumer-replay.md) | 执行中 · r3 · 1/8 | T-00 已提交至 `plan-1432-dev@94c431444`，基于 `c0db8f28f`，尚未合入。等待 1430 后在原树执行 T-01。实际结果见该案 §9 |

### 1432 的合流检查

- **已完成的准备。** T-00 已取消预设 Verified、核实无损重构和执行身份。两组复跑分别为 100/100、29/29，前端组另有 3 项原有排除。语料清单仍是 47 文件、821 Case、3104 检查，初始化 `verified=0`。检查数量不能当作通过数量。
- **连续编辑的范围。** Rust 参考路径 scalar 和 JSON 各串联 100 步。锁定五模块的生成版 scalar 在 AV 串联 4 步。两种证据分别记录，T-02b 仍须按 V-03 核齐。Config 样本 `reused_decls=0` 保留为差额，不计入复用正例。
- **宿主首败。** 按 `auto-ui@5245b313` 调查，主检出的 AGE 参考构建需要更新 `auto-ui/Cargo.lock`，在 `--locked` 下退出 101，未运行用例。以干净、只读的同级组合重试 1297 Counter 和 `s3`。若仍失败，交 UI 负责人核依赖，不去掉锁约束或改在途文件。
- **上游重放。** T-02b 逐项核对 Parser-021 T-04b、1428/1429/1431 T-02b 和 1430 T-01b。1429 独立 Config 样本 `conf-a`、`conf-b` 仍来自 `2f7175c`，需按同版配置重建复验。用真实错实参对照 1431 的原文件、阶段与版本。保留 `UNLOCATED`、仅有 EOF 的分隔符样本和锁定生成器增量路径的 `lexd` 差异。
- **共享输入。** 按 [1418 报告 §7.2](../../reports/plan-1418.md) 核 3104 键矩阵、752 个标准 AV 和另 1 个 collections AV。另核产品线 1436 的语法及增量修复是否影响参考路径。输入有变时保留首次差异并复验受影响项。

<a id="spark-third"></a>

## 4. 第三批与 M5 前置 · 语言仓三案已归档

[Design 78](../78-v06-aace-and-product-architecture.md#m4-parallel) · [生成器候选规则](../../../../auto-parser/docs/design/06-aace-generated-auto-frontend.md#candidate)。下表列研发线交付和独立待验项。

| 范围 | 计划与提交 | 已交付 | 下游与限制 |
|---|---|---|---|
| 生成器 | [Parser-027](../../../../auto-parser/docs/plans/027-aace-incremental-diagnostics-and-host-output.md) · 草案 0/6 | 尚无实施提交，T-01 可独立启动 | 先核旧版本负例，交候选。1438 只证明原锁组合 |
| M4 | [1437 · 严格恢复](../../plans/archive/1437-m4-aace-strict-restore.md) · 已归档 5/5 · `c0db8f28f` | 缺前端记录先拒绝热读再冷建，单元冲突时拒绝发布。[报告](../../reports/plan-1437.md) · [复审](../../reviews/plan-1437.md) | Spark 固定组 61/61，另有 136 项 AV 消费端测试通过。完整 `cargo t ace-av` 受 `ace_trace_runtime.lib` 阻塞，交 M4-W |
| M4 → M5 | [1438 · 外部生成包消费](../../plans/archive/1438-m4-aace-external-bundles.md) · 已归档 5/5 · `e279d405a` | `prepare-m4-profile --bundle` 校验五文件、原子发布、磁盘重开并在 AV 执行。[报告](../../reports/plan-1438.md) · [复审](../../reviews/plan-1438.md) | 8 配置 40/40 文件一致，18 项 CLI 负控均拒绝，固定组 98/98、26/26。交 Parser-021 V-04，M4 和 M5 两端仍待复验 |
| M5 前置 | [1439 · 旧表独立重建与旧工具退役](../../plans/archive/1439-m5-aace-grammar-rebuild.md) · 已归档 6/6 · `ef7e6bf27` | 以 `aac-grammar-table` 替代旧工具并更新两份规范。[报告](../../reports/plan-1439.md) · [复审](../../reviews/plan-1439.md) | 固定组 267/267，退役前后隔离重建通过。M5-W、M5-A 待复验 |

**交接边界。** 1437 的严格恢复为显式选项，旧调用者仍走兼容路径，生成前端六轴和外部 AGE 会话尚待实测。1438 的原工具构建曾因 `ace-native → rustix` 锁项缺失退出 101，获准离线重建并还原锁后才验证 40 个文件。该记录与 1432 的 UI 构建首败分开处理。1439 仅在 `aace-dev` 退役旧表生成工具，手写前端继续保留。[Parser-022](../../../../auto-parser/docs/plans/022-aace-handwritten-frontend-retirement-and-true-bootstrap.md) 仍属 M7 草案，0/6。

<a id="closure"></a>

## 4A. 第四批与 M4 收尾顺序

**已取号。** [1440 · 生成版工程检查](../../plans/archive/1440-m4-aace-project-check.md) 为 M4 第四批语言案，已归档 5/5 · `68a8f25d8`（仅研发线 `aace-dev`，`master` 无代码变更）。1431 已有工程诊断，1440 交可独立启动的只检查命令 `m4-project-check`：一进程一请求，返回带文件与字节区间的诊断，传输错误、检查失败与空结果可区分。[报告](../../reports/plan-1440.md) · [复审](../../reviews/plan-1440.md)两条路径分别以 1440、1432 的交付为起点，最后在同一候选复验。独立研发和正式签收分开记录。

**后续按入口取号。** 按 [auto-ui 联合路线 §9](../../../../auto-ui/docs/design/autoui/m3-linux-runtime-and-delivery.md) 预排以下三项。由 Spark 在 UI 仓主检出按该仓规则分配编号。调用点已对照 `auto-ui/master@4875b804`，立案再核实际采用提交及锁。1432 使用的 `5245b313` 是前期对照，不能代替 UI 正式采用。

| 后续负责人及开工输入 | 实际入口 | 交付与拒绝条件 |
|---|---|---|
| UI 仓 LSP · 1440 已交独立命令、请求样本和运行说明（研发线 `docs/guides/m4-project-check.md`） | `crates/auto-lsp/src/diagnostics.rs` 当前调用 `check_ace_project(AceEngineChoice::AceAV, …)`。新增显式生成版诊断选择，保留声明和测试发现职责 | 以 `lsp_ace_diagnostics_971` 和真实进程逐项验未保存的依赖文件、URI、中文与 emoji 的 UTF-16 范围、CRLF、迟到拒收、修复清空及工具失败保旧。事件样本等 1432 后补 |
| UI 仓 AGE · 1430、1432 的受检产物与真实调用方法已交 | `compile_age_package_with_scenario`、`crates/age-ace-session/src/age_session_core.rs` 的 `AgeSession::send_args*` 与 `update_module_checked` | 用 `legacy_ui_events_and_lifecycle_1297` 的 `p1297_ev_send_args_updates_multiple_fields` 和 `s3` 验两字段效果、坏编辑保旧、修复后拒收旧代事件。须能追溯到本次受检输入 |
| UI 仓组件编译 · 1432 同源样本、受检参数与位置可消费 | `crates/auto-ui-compiler/src/ui_gen/rust.rs` 的 `rewrite_if_event_arg` 及其上游，从真实组件跟到发射和事件效果 | 普通参数的绑定、类型和错误位置复用语言结果。核一次求值、错误无效果。逐处列明已移除的重复解释、保留的领域规则及目标代码生成 |

**先核事件接口。** 1432 T-01 → T-02 → T-02b → T-03 → T-04 → 复审合入，分别交同版清单、真实执行、增量差额、只读宿主对照和移交说明。若结果仍仅能从测试内部调用，先由 Spark 给语言仓补立受检事件导出与调用案，提供可重放输入、代际和错误返回，再接上述事件消费者。不得把 Rust 参考通过记成生成版已接入。1432 不扩为跨仓改造案。

**进入冻结。** 1432、1440 与三项实际宿主消费的提交均可取得后，核对 §6 全部矩阵、解析器采用版本和产品差额。Parser-021 的 M4 部分随 M4-W、M4-A 验证，T-05 的 M5 验证与 T-06 整案归档不阻塞 M4。Parser-027 先交候选。若原锁影响必验项，须以修复后的组合重锁、复验及回退后才能签收。按[两端清单](v06-m4-m13-platforms.md#m4-ready)集中验收。

<a id="workflow"></a>

## 5. 研发线操作与验证

1. **记录基面。** 指定两端迁移负责人和目标冻结点，登记 `auto-lang/master`、`aace-dev`、`auto-parser/main`、实际采用的 `auto-ui` 及所需的 `auto-down` 提交、依赖锁、编译器/生成器、GrammarId、配置与生成摘要。首次建线按 [Design 78](../78-v06-aace-and-product-architecture.md#aace-dev) 办理，后续从已验集成点继续。分支名不能代替提交身份。
2. **独立专树。** 语言仓按已分配编号建 `plan-<NNN>-dev`，显式指定 `aace-dev` 为起点。现有 [new-wt-group.sh](../../../scripts/new-wt-group.sh) 固定 `master`，不直接用于此分支。Parser-021 沿用 `plan-021-dev`，Parser-027 另用 `plan-027-dev`，各组配只读语言仓提交。语言案反向消费指定 Parser 提交。各组用同级真实检出，禁止链接。沿用各仓材料登记、独立复审、移除前守卫和清理规则。
3. **Spark 本机验证。** Parser 按其计划执行生成、AV 和差分验证。语言仓以 [1395 的复建命令](../../reports/plan-1395.md) 和 [固定组](../../../scripts/test-groups.toml) 为起点。前端与存储选 `cargo t ace-aac ace-aac-frontend ace-aac-incremental`，增补实际受影响的语义、HIR、AV、直接 AC、A2R 及集成测试。改动原生入口按 1406 预制后补 `ace-aac-host`、`ace-aac-bridge`、`ace-aac-gen1` 的适用用例。旧固定组未执行生成版时须加入真实入口和反控。`ace-aac-syntax` 的 Windows 专项交 M4-W，空集和排除单列。
4. **分批合入。** 生成器回 `auto-parser/main`，语言实现回 `auto-lang/aace-dev`。复审记录列出输入、实际路径、首次失败、差异归属、复验、合入点与两端影响。任一项失败时保留已验组合，仅阻塞相应采用。主线同步后按差集重跑，禁止更改 M3/M3.5 已冻候选。

<a id="exit"></a>

## 6. 正式签收

- **前端与语言矩阵。** 接 [1375](../../reports/plan-1375.md) 和[语言矩阵](../../specs/auto-test-case/language-feature-matrix.md)，按实际配置复核四个 Overlay、八门示范语言及真实工程。共同能力逐字节核 CST、十列 AST、诊断和原位置，再核绑定、类型与受检结果。新能力保留独立判据。`AC-SCOPE-PYTHON` 的 67 项按 [Gen1 外部服务归类](../../../crates/auto-test-cases/src/ac_gen1.rs)单列。
- **平台与候选。** [1418](../../plans/archive/1418-m3-language-candidate-acceptance.md) 的 J01 交件不涵盖 GUI。[1419](../../reports/plan-1419.md) 对 M3 有条件联合签收。核 J01、D06 的 `d06-r05` 和 OS-109 的转交差异，保留原失败和未验项。M3.5 的 [1420](../../plans/archive/1420-m35-joint-milestone-signoff.md) 已有条件签收。按[四环境报告](../../reports/plan-1420.md)核对 M4 实际采用的版本、入口和回退，保留[开放项和复验范围](v06-m3-m35-execution.md#sequence)。1425 在 Spark 遇到的 `ace-source` Windows 静态库问题单列，原组、真实 LSP 进程和 IDE 交 M4-W，Aunix x64 实际装载、UI 和 Wayland 事件交 M4-A。
- **同版签收。** 宿主接入计划和两端迁移案在输入明确后由 Spark 按主办仓取号。两端沿用同一冻结候选。必验缺项、未解释差异或回退未验证时保持未签。联合负责人按输入、独立预期、实测、差异归属、阻断与恢复结果逐项签字，在本页回填冻结提交和两端结论，保留未决清单并把接口版本交 [M5](v06-m5-delivery-roadmap.md#join)。里程碑到期核批量回归。M4 不自动切默认入口、合并产品线或打 Tag。M7、M8 仍分别负责自举与生产接管。
