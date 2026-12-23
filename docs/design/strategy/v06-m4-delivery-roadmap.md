# 联合 M4 · 可配置生成式前端与共享语言语义统一

2026-12-22 · r2 · [版本路线](../../roadmap-v0.6.md#joint-m4-m13) · [研发分支](../78-v06-aace-and-product-architecture.md#aace-dev) · [前端职责](../78-v06-aace-and-product-architecture.md#generated-frontend) · [AutoParser Phase 8](../../../../auto-parser/docs/design/roadmap.md#phase8)

**决定提前开展 M4 的 AACE 部分。** 本页维护[首批基础](#spark-first)、[第二批工程验证](#spark-second)和[正式签收](#exit)。M3 产品和 M3.5 平台继续原排期。首批只用 Spark Linux ARM64 和同组源码，可在无窗口、无应用构建、无 Windows 或 Aunix 在线配合时开发与复审。M4 完整签收还需后续真实消费者和两端验证。

<a id="entry"></a>

## 1. 现在可以做什么

| 已有输入 | Spark 能直接使用的部分 | 尚须验证 |
|---|---|---|
| [1395](../../reports/plan-1395.md)、[1406](../../reports/plan-1406.md) | 可移植语法、支撑与增量组，原生 Gen1 单文件标量入口 | 在本期输入重跑，另证生成版真实接入和多模块能力 |
| [1375](../../reports/plan-1375.md)、[语言矩阵](../../specs/auto-test-case/language-feature-matrix.md) | 历史 821 Case、3104 检查。Gen1 的 752 项为 553 通过、50 失败、149 具名缺口，另有 69 项无配对 AV | 以本轮提交复算增删和适用性。核对实际报错阶段、原因和独立预期 |
| [Parser-020](../../../../auto-parser/docs/plans/archived/020-aace-aot-auto-frontend-codegen.md) | 生成器、五文件输出、四个 Overlay、增量样本及 Windows 归档记录 | Spark 复建，独立模块装配、跨页、插值、真实 Config 侧表及 Checked HIR |

**2026-12-22 规划基线**　研发分支已建立。Spark 首批 **1422～1426 已全部合入 `aace-dev`**（最新 `4f01269d7`）。[Parser-021](../../../../auto-parser/docs/plans/021-aace-frontend-integration-and-m4-m5-parity.md) r2 的 T-01～03 已通过阶段复审，T-04 可消费首批冻结成果。新计划统一在 Spark 的仓库主检出分配。语言仓在 `master` 用 `bash scripts/new-plan.sh <slug>` 取号，计划与计数器同交。其他机器沿用同一编号与提交。

<a id="spark-first"></a>

## 2. Spark 首批工作

每行按主责仓独立交付。P 由 Parser-021 承担，L1～L5 已由 Spark 分配为 1422～1426。涉及同一文件的写入串行，测试用同一份已提交的输入。语言仓不修改生成文件来修正生成器缺陷。

| 计划与主题 | 前置与写入范围 | 独立验收与交接 |
|---|---|---|
| **P · 生成器和方言配置** | Parser-020 → Parser-021 T-01～03。只写 auto-parser 的生成器、Schema 和测试。语言仓作为固定输入 | 在 Spark 重生成五文件，核确定性、篡改拒绝、模块导入和真实 AV。改角色映射验证可观察变化，覆盖 `cfg-` 与无特定前缀的角色。交契约、版本、样本和生成摘要 |
| [1422](../../plans/archive/1422-m4-aace-corpus.md) **L1 · 语料和对照入口** `m4-aace-corpus`（**`aace-dev` 已合入 `d82213dfd`**） | 与 P 并行。只写语言仓测试夹具、适配与固定组登记，复用原 Case ID，不改公共预期 | 已交可重放清单（47/821/3104/69，`manifest_sha256: 236d132b…0f0f`）、7 类配对、fail-closed 比较器与 SD-01（[报告](../../reports/plan-1422.md) · [复审](../../reviews/plan-1422.md)）；生成版仍标 `unverified` 交 1423/Parser-021，仅研发线生效 |
| [1423](../../plans/archive/1423-m4-aace-frontend.md) **L2 · 语法模块与存储适配** `m4-aace-frontend`（**`aace-dev` 已合入 `2ff93402e`**） | P 的接口冻结及 L1 首批样本。写语言仓模块装配、前端适配与 `semantic_tree.at`。生成代码只按版本导入 | 已交 5 个未改 `scalar` 生成模块锁定包（`auto-parser@2f7175c`，`contract=2`/`codec=v6`）、`app.semantic_frontend` 显式双路适配（`handwritten-auto-av`/`generated-auto-av`、256↔32768 跨页、拒绝码 `-3/-4/-7/-8/-9/-10`、零回退）、35 模块纯生成全链 `prepare-m4-generated`（Checked HIR / 280 B ABC / `14` 逐字节一致）与 SD-01（[报告](../../reports/plan-1423.md) · [复审](../../reviews/plan-1423.md)）；`32767/32768/32769` debug 限制单列 Parser-021 `--release`，仅研发线生效 |
| [1424](../../plans/archive/1424-m4-aace-source-map.md) **L3 · 源码位置与大文件** `m4-aace-source-map`（**`aace-dev` 已合入 `2a7d4813b`**） | L1 后可先写专用反例。接 L2 后改 `aac/source/` 的目录与位置处理。格式串生成逻辑交 P | 已交 `source_catalog.at` 统一 512 KiB 准入（`paged_read_file` + 流式 `paged_utf8_valid` + `-2/-3/-4/-5 → MODULE_ERR RESOURCE` + `parse_cst_for_semantics` + `project_format_text`）、`source_position.at` 守卫、`prepare-native` Linux ARM64 兼容、`m4::source_map` 5 例（`0.0245s–3.0755s`）与原生 `59999..524289 B`/跨页/插值/增量修复证据及 SD-01（[报告](../../reports/plan-1424.md) · [复审](../../reviews/plan-1424.md)）；仅研发线生效，Windows/Aunix 交 `M4-W`/`M4-A` |
| [1425](../../plans/archive/1425-m4-aace-domain-semantics.md) **L4 · 普通语义与领域边界** `m4-aace-domain-semantics`（**`aace-dev` 已合入 `5fd9e92e2`**） | L2 后与 L3 并行，写绑定、类型与领域消费测试，来源修复交 L3 | 已交 `domains.at`（`domain_event_report`、`domain_check_dispatch` 含重复变体 `-4`/arity `-1`/载体 `-2` 与 `effects[0]=0`、`domain_validate_roles`/`domain_classify_by_roles` 零前缀猜测与保序旋转助手）、`binding.at` 节点/处理器作用域与 `parameter_decl()`、`typecheck.at` `enclosing_frame_or_handler()`（`enclosing_function()` 对处理器保持 `-1`）、`m4::domain` 7 例（`0.006s–4.544s`）、10 组 470/470 + ARM64 Gen1 `14` 与 SD-01（[报告](../../reports/plan-1425.md) · [复审](../../reviews/plan-1425.md)）；仅研发线生效，`ace-source` 受 `toolchains.json` Windows `.lib` 限制，真实 AGE/UI/LSP 宿主及 Windows/Aunix 交下游与 `M4-W`/`M4-A` |
| [1426](../../plans/archive/1426-m4-aace-incremental-parity.md) **L5 · 增量与合流** `m4-aace-incremental-parity`（**`aace-dev` 已合入 `4f01269d7`**） | L2 后准备增量用例，接 L3、L4 和 P 的冻结成果再合流。写增量会话、缓存身份与集成验证 | 已交 `store.at` 六轴生成前端身份（`overlay_order_digest`/`frontend_identity_key`/`restore_frontend_admit`/`publish_guarded_code`）、`query.at` `frontend_fact_key`/`frontend_reuse_decision`、`syntax_incremental.at` `incremental_lex_bound`、`session_restore` 取消发布保旧与 store 信封门禁（记录 `mir.capability-unknown`）、`m4::incremental` 5 例（`0.256s–1.545s`，含 `SRC_SHA256` 绑定错源负控）、10 组 477/477 + ARM64 Gen1 `14`、`auto-parser@2f7175c` 四份 Overlay + 八门示范语法/`autodown` + 篡改/切换回环 0 失败、Parser-020 生成式前端 `scalar`/`json` 各 100/100 MATCH（`reused_decls=100`、`reused_containers=600`、`1306.95s` / 峰值 RSS `3,037,228 KB`）与 SD-01（[报告](../../reports/plan-1426.md) · [复审](../../reviews/plan-1426.md)）；仅研发线生效，交 `Parser-021 T-04`、`M4-W`/`M4-A` 及后续 `1427`–`1432` |

L2 使用 P 冻结的生成物即可起步。P 后续的端到端验收消费 L2～L5 已提交成果，不要求 Parser-021 先归档。L3 与 L4 共享的定位接口由 L2 维护，接口变更时先发新版本，再重放两侧用例。M5 依赖盘点和 M6 调用样本可只读并行。

<a id="spark-second"></a>

## 3. Spark 第二批 · 从生成模块到工程、事件与编辑诊断

**2026-12-22 · 规划提案，下表为本次立项范围，进度以各案为准。**（2026-12-22 首批质量复审后，已在 [Parser-021 r3](../../../../auto-parser/docs/plans/021-aace-frontend-integration-and-m4-m5-parity.md) 新增 `T-04b`，并在 1428～1432 r2 对应追加 `T-02b`/`T-01b` 修复 Phase 与防复发条款，要求在第二批各案按文件分工逐项闭环首批遗留的生产 Bug、管线接线与测试捷径，由 1432 `T-02b` 统一核销。） 对照 [Design 78 §2.1](../78-v06-aace-and-product-architecture.md#m4-generated-consumers)，本批要回答三个问题。修改被调用模块后，实际执行值是否改变？事件传错参数时，谁在状态改变前拒绝？修复输入后，编辑器是否只看见新版本的结果？每项都从原文件开始，记录实际执行的前端、产物和消费者。

| 计划 | 依赖与唯一写入方 | 可观察的交付 |
|---|---|---|
| [1427 · 多配置装配](../../plans/archive/1427-m4-aace-generated-profiles.md) **多配置装配** `m4-aace-generated-profiles`（**`aace-dev` 已合入 `434d6f74e`**） | 依 1423，可与 1426 并行。主写生成包选择、校验、装配与语法观察入口。合入前核 1426 的身份约定 | 已交 `tests/aac-syntax/fixtures/aace-frontend/` 七配置+普通 Auto 对照五模块锁定包（`profiles.locked.json`，`auto-parser@2f7175c` 生成两次一致）、`m4_profiles.rs::validate_profile_files`/`assemble_profile_files` 独立预期预校验（缺件/重复/漂移/错 profile/错包/互换/自带清单拒绝）、`prepare-m4-profile` 8 配置可重放装配命令、`aace_generated_frontend.at` 共用解析核心的严格 `frontend_parse_semantic_source`（`-10/-9/-3/-4/-7/-8`）+ 容错 `frontend_observe_semantic_source`（保留错误节点与位置、CST/10 列 AST/诊断/捕获/角色提取/规则查询）、`m4::generated_profiles::*` 14 例（`0.162s`–`8.066s`，逐配置独立 Rust 参考 0-Diff + 三路比较器 + 切换/负控/修复）、`prepare-m4-generated` scalar 复放 `14` 一致、5 组 285/285（`1427-r09-groups`）与 SD-01（[报告](../../reports/plan-1427.md) · [复审](../../reviews/plan-1427.md)）；仅研发线生效，交 `1428`/`1429`/`1431` 与 `M4-W`/`M4-A` |
| [1428 · 目录、插值与跨模块编译](../../plans/archive/1428-m4-aace-generated-project.md) **目录、插值与跨模块编译** `m4-aace-generated-project`（**`aace-dev` 已合入 `94a3e0c2c`**） | 接 1427。独占目录和生成适配器。插值接 Parser-021 的真实捕获版本 | 已交 lane-neutral `source_catalog.at`（`catalog_project`/`catalog_file_identity`/`catalog_locate`、`paged_read_file_capped`、导入边/字节与行基址）、适配器严格顺序与真实捕获（先 `assert_lossless` 后 `project_format_text`）、T-02b 修复（`chunk_end >= end`、`syntax_fstr.at` 去 65,536 上限、旧手写直连清除、`frontend.rs` 真实对照与 `native.rs` 平台指纹）、八配置生成包重锁至 `auto-parser@8125b5c` T-04b（去 `rt_fstr_format_room` 上限，>64 KiB/512 KiB 含 `f"..."` 原生 `caps=2 diags=0`）、`m4::generated_project::*` 10 例（8 执行 + 2 ignored 原生重放） + `m4::frontend::v03_real_cross_page…`、原生驱动 `prepare-m4-project`（59999..524288 B 末尾声明/EOF 分块/超限/坏 UTF-8）与两文件全链（ABC 224 exec 1/9/null/1）、10 组 513/513（`r55-union10`）与 SD-01（[报告](../../reports/plan-1428.md) · [复审](../../reviews/plan-1428.md)）；仅研发线生效，交 `1430`/`1431`/`1432` 与 `M4-W`/`M4-A` |
| [1429 · 方言角色](../../plans/archive/1429-m4-aace-domain-rows.md) **方言角色** `m4-aace-domain-rows`（**`aace-dev` 已合入 `e03ffbb90`**） | 接 1427，与 1428 并行。写领域侧表消费模块。配置发射归 Parser-021 | 已交 `aac/semantics/domains/domain_rows.at`（5 列角色行 + 同代 10 列 AST 联合验证，具名拒绝 `-1..-10` 零部分发布，工程行号/范围 + 原文件位置，Config `CFG-PAIR`/`CFG-NODE` 与组件 `COMPONENT-*` 投影）、`semantic_tree.at` 角色/规则查询门面、生成适配器委托 `aace_gen_ast.at::extract_domain_role_rows`（256↔32768 分页桥）、`domains.at` 修复（全 `age-msg-variants` 兄弟块、arena O(1) 查找无 `List<Str>.get`、`fuel`/`deadline`、空白校验、移除旧表导入）、独立生成样本包 `fixtures/aace-domain-rows/`（Config/UI/dialect）、`m4::domain_rows::*` 12 例 + `m4::domain::v01_multiline_msg_variants…`、6 组 426/426（`1429-r18`）与 Aggregates 车道 `prepare-native semantic` rc=0 + SD-01（[报告](../../reports/plan-1429.md) · [复审](../../reviews/plan-1429.md)）；仅研发线生效，交 `1430`/`1432` 与 `M4-W`/`M4-A` |
| [1430 · 受检事件](../../plans/1430-m4-aace-checked-events.md) | 接 1429，写事件载荷、绑定、类型与受检执行。跨模块场景再接 1428 | 共享检查识别参数类型与作用域，Counter 接收 7、5 后计数为 12。错类型、错数量、越域均不产生效果。交同源对照与诊断 |
| [1431 · 编辑诊断](../../plans/archive/1431-m4-aace-editor-diagnostics.md) **编辑诊断** `m4-aace-editor-diagnostics`（**`aace-dev` 已合入 `7018b42c7`**） | 接 1426、1427 和 1428 的诊断接口。与 1430 并行写位置和快照消费，最后补事件样本 | 已交 `aac/source/project_diagnostics.at`（文档集合/版本/纪元快照身份、接收门禁 `0..6`、按文档落地含清空与已关闭文档拒绝、工程检查、文件级原文投影：`OWNER-MISMATCH`/`BAD-BOUNDARY`/三来源类/`UNLOCATED`）、`source_catalog.at::catalog_observe_project` 容错工程读取、`session.rs` 前端身份记录门禁（`frontend-identity.env`，六类具名拒绝）、1426 助手收口（`overlay_order_digest` 不再破坏入参、三键任一空轴 fail-closed、`reparse_edit → incremental_lex_bound` 真实复用）、`m4::editor_diagnostics::*` 16 例 + `session_restore` 3 例、6 组 453/453（`1431-r44`）+ Aggregates 车道语义编译 rc=0 + SD-01（[报告](../../reports/plan-1431.md) · [复审](../../reviews/plan-1431.md)）；仅研发线生效，交 `1432` 与 `M4-W`/`M4-A`（Windows LSP 夹具、Aunix 重放未验）；残余：旧 store 单元键不含前端轴、生成式前端不产错配主位置记录 |
| [1432 · 同源复验与宿主交接](../../plans/1432-m4-aace-consumer-replay.md) | 可先清点样本。合流接 1426～1431 及 Parser-021 T-04 对应 M4 结果。写语言仓对照用例，固定只读 UI 提交 | 沿用 1422 七类配对，补独立 Config，逐项标出检查深度。实跑 AGE 会话对照，交付诊断输入、剩余文本改写调用点及回退结果 |

### 调度与跨仓交接

1. **现在可并行**　1426 继续原树。1427 以 `aace-dev@5fd9e92e2` 为调查起点，开工重锁实际提交。Parser-021 沿用原树准备 T-04，先用已提交的 1422～1425 复现原文捕获与角色输入。只读兄弟树必须显式核对 HEAD，不能把早期 `3e839ef02` 当作当前 AACE。
2. **分段交付**　Parser-021 T-04 先交实际捕获与配置样本的生成器提交，1428 回传原文到检查结果。1426 合入后即可核首批组合。原组合有差异时保留首败，按变更身份补跑相关项。T-04 不依赖 1432，也不要求 M5 或双端归档。语言仓不得手改生成物。1426 自身的验收义务仍按原案。
3. **按文件分工**　1427 冻结装配后才向 1428 移交适配器。1429 独立写领域读取，向 1430 交声明接口。1431 使用 1428 的文件身份，避免另算模块基址。各案测试在 `tests/aac-syntax/tests/m4/` 分文件，同一 `mod.rs` 注册和同一规范的沉淀按合入顺序串行。先行分支合入后，后继在自己的树同步并复验交集。
4. **保留验证边界**　1425 的 `ace-source` 在 Spark 受 [Windows 静态库名称](../../../scripts/test-governance/toolchains.json)阻断，相关参考按原目标具名实跑，完整组缺口交测试工具负责人及 M4-W，禁止把单目标报为整组。1430 另核十号批量回归。联合验收保留原固定组、四个 Overlay、八门示范语言和双端义务。

### 第二批出口与下一批

1432 交同一组源码与配置的可复建结果，区分**现有宿主参考、AACE 实际执行、宿主已采用**。每类有通过与拒绝的独立判据。未解释差异、缺少必验执行者或回退失败时保留上一组合。M3 最终矩阵稍后到达，只重算实际差额。

下一批拟由 auto-ui 按[UI 联合路线 §9](../../../../auto-ui/docs/design/autoui/m3-linux-runtime-and-delivery.md)接入真实 `AgeSession`、AutoUI 事件和 `auto-lsp`。按 1432 指定调用点验证同源输入、坏热更保旧、旧事件拒绝和诊断发布，逐项清退重复检查和运行时文本改写。现有 `lsp_ace_diagnostics_971` 进程用例限 Windows，归 M4-W。Spark 开发验收与 Windows、Aunix 真机结果分开。宿主接入与两端迁移在输入冻结后由 Spark 按主办仓取号，本批不预占。M5 可并行盘点依赖，SDK、插件更新和手写工具退役条件沿用 Parser-021 T-05。

<a id="workflow"></a>

## 4. 研发线操作与验证

1. **记录基面。** 指定两端迁移负责人和目标冻结点，登记 `auto-lang/master`、`aace-dev`、`auto-parser/main` 与需要的 `auto-down` 提交、依赖锁、编译器/生成器、GrammarId、配置与生成摘要。首次建线按 [Design 78](../78-v06-aace-and-product-architecture.md#aace-dev) 办理，后续从已验集成点继续。分支名不能代替提交身份。
2. **独立专树。** 语言仓按已分配编号建 `plan-<NNN>-dev`，显式指定 `aace-dev` 为起点。现有 [new-wt-group.sh](../../../scripts/new-wt-group.sh) 固定 `master`，不直接用于此分支。Parser-021 用 `plan-021-dev`，同组配只读语言仓提交。语言案反向消费指定 Parser 提交。各组用同级真实检出，禁止链接。沿用各仓材料登记、独立复审、移除前守卫和清理规则。
3. **Spark 本机验证。** Parser 按其计划执行生成、AV 和差分验证。语言仓以 [1395 的复建命令](../../reports/plan-1395.md) 和 [固定组](../../../scripts/test-groups.toml) 为起点。前端与存储选 `cargo t ace-aac ace-aac-frontend ace-aac-incremental`，增补实际受影响的语义、HIR、AV、直接 AC、A2R 及集成测试。改动原生入口按 1406 预制后补 `ace-aac-host`、`ace-aac-bridge`、`ace-aac-gen1` 的适用用例。旧固定组未执行生成版时须加入真实入口和反控。`ace-aac-syntax` 的 Windows 专项交 M4-W，空集和排除单列。
4. **分批合入。** 生成器回 `auto-parser/main`，语言实现回 `auto-lang/aace-dev`。复审记录列出输入、实际路径、首次失败、差异归属、复验、合入点与两端影响。任一项失败时保留已验组合，仅阻塞相应采用。主线同步后按差集重跑，禁止更改 M3/M3.5 已冻候选。

<a id="exit"></a>

## 5. 正式签收

- **首批出口**　P 的 M4 部分与 L1～L5 交消费方可复建的同版组合。对共同能力逐字节核 CST、10 列 AST、诊断和原位置，再核绑定、类型与受检结果。新能力保留独立判据。`AC-SCOPE-PYTHON` 的 67 项按 [Gen1 外部服务归类](../../../crates/auto-test-cases/src/ac_gen1.rs) 单列，缩进语法通过不关闭 FFI 范围问题。
- **补齐 M4**　接实际 AGE、AutoUI、LSP、组件和事件入口，逐项清退重复的普通语言规则和运行时文本改写。复核四个 Overlay、八门示范语言和原多端义务。[1418](../../plans/archive/1418-m3-language-candidate-acceptance.md)、[1419](../../plans/archive/1419-m3-joint-milestone-signoff.md) 与 [1420](../../plans/1420-m35-joint-milestone-signoff.md) 交最终矩阵、候选与平台范围后，复算相对起步基线的差异，补测受影响项。
- **集中签收**　按 [M4-W、M4-A](v06-m4-m13-platforms.md#m4) 对同一候选复验。必验缺项、未解释差异或回退未验证时保持未签。M4 交接给 M5 的是前端版本、消费者、差异和依赖清单。Parser-021 的 M5 工作另验，M4 无需等待该案全部归档。M7、M8 仍分别负责自举和生产接管。
