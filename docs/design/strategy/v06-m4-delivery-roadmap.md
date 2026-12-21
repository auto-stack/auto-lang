# 联合 M4 · 可配置生成式前端与共享语言语义统一

2026-12-21 · r1 · [版本路线](../../roadmap-v0.6.md#joint-m4-m13) · [研发分支](../78-v06-aace-and-product-architecture.md#aace-dev) · [前端职责](../78-v06-aace-and-product-architecture.md#generated-frontend) · [AutoParser Phase 8](../../../../auto-parser/docs/design/roadmap.md#phase8)

**决定提前开展 M4 的 AACE 部分。** 本页维护首批拆分、依赖与交接。M3 产品和 M3.5 平台继续原排期。首批只用 Spark Linux ARM64 和同组源码，可在无窗口、无应用构建、无 Windows 或 Aunix 在线配合时开发与复审。M4 完整签收还需后续真实消费者和两端验证。

<a id="entry"></a>

## 1. 现在可以做什么

| 已有输入 | Spark 能直接使用的部分 | 尚须验证 |
|---|---|---|
| [1395](../../reports/plan-1395.md)、[1406](../../reports/plan-1406.md) | 可移植语法、支撑与增量组，原生 Gen1 单文件标量入口 | 在本期输入重跑，另证生成版真实接入和多模块能力 |
| [1375](../../reports/plan-1375.md)、[语言矩阵](../../specs/auto-test-case/language-feature-matrix.md) | 历史 821 Case、3104 检查。Gen1 的 752 项为 553 通过、50 失败、149 具名缺口，另有 69 项无配对 AV | 以本轮提交复算增删和适用性。核对实际报错阶段、原因和独立预期 |
| [Parser-020](../../../../auto-parser/docs/plans/archived/020-aace-aot-auto-frontend-codegen.md) | 生成器、五文件输出、四个 Overlay、增量样本及 Windows 归档记录 | Spark 复建，独立模块装配、跨页、插值、真实 Config 侧表及 Checked HIR |

**开工顺序**　先锁定两仓提交、依赖与输入。已有 [Parser-021](../../../../auto-parser/docs/plans/021-aace-frontend-integration-and-m4-m5-parity.md) r2 可按本仓流程启动生成器工作，先只读语言仓。可同时核对 M3 样本、接口和 M5 依赖。各仓新计划统一在 Spark 主检出分配。语言仓在 `master` 用 `bash scripts/new-plan.sh <slug>` 取号，计划与计数器同交。Windows 同步原号和提交。下表代号仅用于排期。本次为设计与起草，尚未创建研发分支或执行首批任务。

<a id="spark-first"></a>

## 2. Spark 首批工作

每行按主责仓独立交付。P 由 Parser-021 承担，L1～L5 已由 Spark 分配为 1422～1426，均为草案。涉及同一文件的写入串行，测试用同一份已提交的输入。语言仓不修改生成文件来修正生成器缺陷。

| 计划与主题 | 前置与写入范围 | 独立验收与交接 |
|---|---|---|
| **P · 生成器和方言配置** | Parser-020 → Parser-021 T-01～03。只写 auto-parser 的生成器、Schema 和测试。语言仓作为固定输入 | 在 Spark 重生成五文件，核确定性、篡改拒绝、模块导入和真实 AV。改角色映射验证可观察变化，覆盖 `cfg-` 与无特定前缀的角色。交契约、版本、样本和生成摘要 |
| [1422](../../plans/archive/1422-m4-aace-corpus.md) **L1 · 语料和对照入口** `m4-aace-corpus`（**`aace-dev` 已合入 `d82213dfd`**） | 与 P 并行。只写语言仓测试夹具、适配与固定组登记，复用原 Case ID，不改公共预期 | 已交可重放清单（47/821/3104/69，`manifest_sha256: 236d132b…0f0f`）、7 类配对、fail-closed 比较器与 SD-01（[报告](../../reports/plan-1422.md) · [复审](../../reviews/plan-1422.md)）；生成版仍标 `unverified` 交 1423/Parser-021，仅研发线生效 |
| [1423](../../plans/archive/1423-m4-aace-frontend.md) **L2 · 语法模块与存储适配** `m4-aace-frontend`（**`aace-dev` 已合入 `2ff93402e`**） | P 的接口冻结及 L1 首批样本。写语言仓模块装配、前端适配与 `semantic_tree.at`。生成代码只按版本导入 | 已交 5 个未改 `scalar` 生成模块锁定包（`auto-parser@2f7175c`，`contract=2`/`codec=v6`）、`app.semantic_frontend` 显式双路适配（`handwritten-auto-av`/`generated-auto-av`、256↔32768 跨页、拒绝码 `-3/-4/-7/-8/-9/-10`、零回退）、35 模块纯生成全链 `prepare-m4-generated`（Checked HIR / 280 B ABC / `14` 逐字节一致）与 SD-01（[报告](../../reports/plan-1423.md) · [复审](../../reviews/plan-1423.md)）；`32767/32768/32769` debug 限制单列 Parser-021 `--release`，仅研发线生效 |
| [1424](../../plans/archive/1424-m4-aace-source-map.md) **L3 · 源码位置与大文件** `m4-aace-source-map`（**`aace-dev` 已合入 `2a7d4813b`**） | L1 后可先写专用反例。接 L2 后改 `aac/source/` 的目录与位置处理。格式串生成逻辑交 P | 已交 `source_catalog.at` 统一 512 KiB 准入（`paged_read_file` + 流式 `paged_utf8_valid` + `-2/-3/-4/-5 → MODULE_ERR RESOURCE` + `parse_cst_for_semantics` + `project_format_text`）、`source_position.at` 守卫、`prepare-native` Linux ARM64 兼容、`m4::source_map` 5 例（`0.0245s–3.0755s`）与原生 `59999..524289 B`/跨页/插值/增量修复证据及 SD-01（[报告](../../reports/plan-1424.md) · [复审](../../reviews/plan-1424.md)）；仅研发线生效，Windows/Aunix 交 `M4-W`/`M4-A` |
| [1425](../../plans/archive/1425-m4-aace-domain-semantics.md) **L4 · 普通语义与领域边界** `m4-aace-domain-semantics`（**`aace-dev` 已合入 `5fd9e92e2`**） | L2 后与 L3 并行，写绑定、类型与领域消费测试，来源修复交 L3 | 已交 `domains.at`（`domain_event_report`、`domain_check_dispatch` 含重复变体 `-4`/arity `-1`/载体 `-2` 与 `effects[0]=0`、`domain_validate_roles`/`domain_classify_by_roles` 零前缀猜测与保序旋转助手）、`binding.at` 节点/处理器作用域与 `parameter_decl()`、`typecheck.at` `enclosing_frame_or_handler()`（`enclosing_function()` 对处理器保持 `-1`）、`m4::domain` 7 例（`0.006s–4.544s`）、10 组 470/470 + ARM64 Gen1 `14` 与 SD-01（[报告](../../reports/plan-1425.md) · [复审](../../reviews/plan-1425.md)）；仅研发线生效，`ace-source` 受 `toolchains.json` Windows `.lib` 限制，真实 AGE/UI/LSP 宿主及 Windows/Aunix 交下游与 `M4-W`/`M4-A` |
| [1426](../../plans/1426-m4-aace-incremental-parity.md) **L5 · 增量与合流** `m4-aace-incremental-parity` | L2 后准备增量用例，接 L3、L4 和 P 的冻结成果再合流。写增量会话、缓存身份与集成验证 | 重放插入、删改、错误与撤销，逐步比较全新构建、重开和复用。修改 Schema 或 Overlay 后旧结果不得误命中。交同机冷编译、增量耗时、峰值内存及逐例差异给 Parser-021 T-04 和 M4 后续 |

L2 使用 P 冻结的生成物即可起步。P 后续的端到端验收消费 L2～L5 已提交成果，不要求 Parser-021 先归档。L3 与 L4 共享的定位接口由 L2 维护，接口变更时先发新版本，再重放两侧用例。M5 依赖盘点和 M6 调用样本可只读并行。

<a id="workflow"></a>

## 3. 研发线操作与验证

1. **记录基面。** 指定两端迁移负责人和目标冻结点，登记 `auto-lang/master`、`aace-dev`、`auto-parser/main` 与需要的 `auto-down` 提交、依赖锁、编译器/生成器、GrammarId、配置与生成摘要。首次建线按 [Design 78](../78-v06-aace-and-product-architecture.md#aace-dev) 办理，后续从已验集成点继续。分支名不能代替提交身份。
2. **独立专树。** 语言仓按已分配编号建 `plan-<NNN>-dev`，显式指定 `aace-dev` 为起点。现有 [new-wt-group.sh](../../../scripts/new-wt-group.sh) 固定 `master`，不直接用于此分支。Parser-021 用 `plan-021-dev`，同组配只读语言仓提交。语言案反向消费指定 Parser 提交。各组用同级真实检出，禁止链接。沿用各仓材料登记、独立复审、移除前守卫和清理规则。
3. **Spark 本机验证。** Parser 按其计划执行生成、AV 和差分验证。语言仓以 [1395 的复建命令](../../reports/plan-1395.md) 和 [固定组](../../../scripts/test-groups.toml) 为起点。前端与存储选 `cargo t ace-aac ace-aac-frontend ace-aac-incremental`，增补实际受影响的语义、HIR、AV、直接 AC、A2R 及集成测试。改动原生入口按 1406 预制后补 `ace-aac-host`、`ace-aac-bridge`、`ace-aac-gen1` 的适用用例。旧固定组未执行生成版时须加入真实入口和反控。`ace-aac-syntax` 的 Windows 专项交 M4-W，空集和排除单列。
4. **分批合入。** 生成器回 `auto-parser/main`，语言实现回 `auto-lang/aace-dev`。复审记录列出输入、实际路径、首次失败、差异归属、复验、合入点与两端影响。任一项失败时保留已验组合，仅阻塞相应采用。主线同步后按差集重跑，禁止更改 M3/M3.5 已冻候选。

<a id="exit"></a>

## 4. 首批之后与正式签收

- **首批出口**　P 的 M4 部分与 L1～L5 交消费方可复建的同版组合。对共同能力逐字节核 CST、10 列 AST、诊断和原位置，再核绑定、类型与受检结果。新能力保留独立判据。`AC-SCOPE-PYTHON` 的 67 项按 [Gen1 外部服务归类](../../../crates/auto-test-cases/src/ac_gen1.rs) 单列，缩进语法通过不关闭 FFI 范围问题。
- **补齐 M4**　接实际 AGE、AutoUI、LSP、组件和事件入口，逐项清退重复的普通语言规则和运行时文本改写。复核四个 Overlay、八门示范语言和原多端义务。[1418](../../plans/1418-m3-language-candidate-acceptance.md)、[1419](../../plans/1419-m3-joint-milestone-signoff.md) 与 [1420](../../plans/1420-m35-joint-milestone-signoff.md) 交最终矩阵、候选与平台范围后，复算相对起步基线的差异，补测受影响项。
- **集中签收**　按 [M4-W、M4-A](v06-m4-m13-platforms.md#m4) 对同一候选复验。必验缺项、未解释差异或回退未验证时保持未签。M4 交接给 M5 的是前端版本、消费者、差异和依赖清单。Parser-021 的 M5 工作另验，M4 无需等待该案全部归档。M7、M8 仍分别负责自举和生产接管。
