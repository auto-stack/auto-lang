---
plan_id: PLAN-1431
status: archived
feature_name: "M4 · 编辑器的错误恢复、原文诊断与版本隔离"
author: [Codex]
created_at: 2026-12-22
updated_at: 2026-12-23
plan_revision: 2
supersedes_spec_components: [docs/specs/auto-ac/aac-incremental-driver.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac]
current_step: 7
total_steps: 7
---

# [PLAN-1431] M4 · 编辑器的错误恢复、原文诊断与版本隔离

## 0. 变更摘要

[第二批路线](../../design/strategy/v06-m4-delivery-roadmap.md#spark-second) · [Design 78 §2.1](../../design/78-v06-aace-and-product-architecture.md#m4-generated-consumers) · [Parser-021](../../../../auto-parser/docs/plans/021-aace-frontend-integration-and-m4-m5-parity.md)

为编辑器提供可带错读取的结构和原文诊断，保证修改、撤销及旧请求迟到时，用户只看到当前文档的错误。

## 1. 目标

交付 Spark 可直接消费的 AACE 工程诊断与编辑序列。验证来源和版本，不新增公共 SDK 或直接改 `auto-ui` 的 LSP 服务。

## 2. 架构方案

在 `aac/source/` 新增工程诊断投影，复用 `source_position.at::{line_col_at,byte_offset_utf16}`、`aac/semantics/facts_report.at::location` 与 1426 的版本身份。由新增测试调用真实生成解析、绑定和检查，触发带错快照和严格发布。对照 `auto-ui/crates/auto-lsp/src/diagnostics.rs::{check_project,span_range,GenerationSnapshot}`。

## 3. 技术栈

Spark Linux ARM64，Auto 实现与 Rust 验证宿主。在已核对的 `aace-dev` 提交分出 `plan-1431-dev`，实施树 `~/.codex/worktrees/lang-1431/auto-lang`。同组依赖用只读真实检出，不建链接。按[执行指南](../../guides/m35-spark-execution.md)登记 `P=~/autostack/plan-artifacts/plan-1431`。计划簿记留 Spark `master`。

## 4. 需求分析与背景调查

[仓库总览](../../specs/overview.md) · [目标规范](../../specs/auto-ac/aac-incremental-driver.md) · [分支与交接](../../design/78-v06-aace-and-product-architecture.md#aace-dev)

调查基面为 `aace-dev@5fd9e92e2`、`auto-parser@2f7175c`，文档基面为 `master@7d40ea303`。以下源码位置按研发线读取。仅授权起草，实施时核实际提交、依赖和上游差额，不改生产默认或 M3/M3.5 候选。

[1424](../../reports/plan-1424.md) 已有单文件坐标和跨页样本（但 `semantic_driver.at` 仅输出第 0 条诊断导致格式串错配分隔符丢失 `53..54` 主位置）。1423 的严格解析可在诊断非空时返回 `-7`。[1426](../../reports/plan-1426.md) 已定义 6 轴身份与拒绝码，但首批代码复审确认四项生产接线与实现缺口须在本案收口：① `aac/store/store.at`、`aac/driver/query.at`、`aac/syntax/syntax_incremental.at` 新增的 10 个函数在 `aac/`/`crates/` 零生产调用者（`bound_build_identity` 甚至无测试调用）；② 持久恢复身份门禁 `admit_frontend_envelope` 仅存在于测试私有函数 `tests/incremental/tests/session_restore.rs:299-327`，未接入 `crates/av/src/session.rs`（且该私有实现忽略第 2 行后尾随字节、放行双空串 `"" == ""`、易受换行注入，配置切换后用 `warmup` 的 `restore_units_admitted == 0` 冒充 `restore` 拒绝）；③ `store.at::overlay_order_digest`（L159-169）通过 `remove(0)` 破坏调用者列表、`frontend_identity_key`/`bound_build_identity`/`frontend_fact_key` 未对空串 fail-closed、`frontend_identity_report` 在生产代码硬编码测试固件；④ `incremental_lex_bound` 测试仅传入空源/空 token，从未验明身份匹配时的真实成功复用（`rc=1` 且 `toks_out` 非空）。现有 [LSP 进程用例](../../../../auto-ui/crates/auto-lsp/tests/lsp_ace_diagnostics_971.rs) 限 `cfg(windows)`，不能证明 Spark 上的生成版。取该用例两文件原文、版本序列和独立预期作为输入。

**依赖与写入边界**　1426 交付增量身份、1427 交付带错语法后即可准备版本反例。接 1428 的工程与插值路径后，与 1430 并行开发。最后只读 1430 的事件诊断做来源复验。缓存算法继续归 1426，分工以接口为界。

## 5. 详细设计

1. 每个快照绑定文件集合、各文档身份和版本、配置及实际生成包。按模块基址还原原文件字节区间，保存阶段、代码、主位置、相关声明与展开来源。最后一层才转 UTF-16。领域错误与普通错误分列，未完成节点可查但不可执行。
2. 在实际接收结果处核整个工程快照，包含依赖文件变化、关闭后重开同名文档以及配置切换。旧结果到达不得覆盖新结果或复活已关闭文档。失败不使上一个可执行产物冒充当前版本，修复时明确清空旧诊断。
3. 复用 1426 的会话恢复与缓存证据，新增针对诊断消费者的版本、范围及清除检查。交付原文、按序编辑、各次预期与实际发布记录。宿主版本的真实 stdio 测试交 M4-W。

合入后在[第二批路线](../../design/strategy/v06-m4-delivery-roadmap.md#spark-second)回填研发线提交、交件与未验范围。生产采用另记。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/aac-incremental-driver.md` | 增量与持久恢复按构建身份判断 → 读取错误树及发布诊断还绑定文档集合、版本和原始位置 | 防止旧错误覆盖新结果 | AC-01、AC-02 |

## 6. 测试设计

以下已由 work 执行（见 §9）。新增 `tests/aac-syntax/tests/m4/editor_diagnostics.rs`，在同目录 `mod.rs` 串行登记。work 先跑具名反例与受影响完整组，review 独立复查，merge 在冻结提交复核并集。起始组为 `cargo t ace-aac ace-aac-frontend ace-aac-incremental ace-semantics ace-spark-av`。按实际触面补组，核新用例确实执行，记录首次失败、发现、执行、排除、未运行、耗时与版本。

T-02 在 `ace-aac-frontend` 增加真实项目检查用例，T-03 在 `tests/incremental/tests/` 沿用 `session_restore.rs` 的入口补恢复与迟到序列。Windows 交接命令为在对应 UI 专树执行 `cargo test --offline -p auto-lsp --test lsp_ace_diagnostics_971`，另核实际生产者。

| 检查 | 输入与动作 | 可独立核验的结果 |
|---|---|---|
| V-01 | `ws/main.at` 引用 `ws/util.at`，分别引入 `nosuch`、缺右括号，修复再改 main。前置中文、emoji、CRLF | 只有所属文件收到原文对应范围。`nosuch` 切片精确，未闭合时仍可读相邻有效节点，严格发布拒绝。修复后诊断清空，切换文件不串位 |
| V-02 | 控制顺序让坏代晚于新好代到达，再只改依赖、关闭重开同名文件和切换规则版本（实际走 `crates/av/src/session.rs` 生产恢复入口与 `incremental_lex_bound` 非空源正反例） | 先证明旧任务已运行并产生结果，再验证真实接收端丢弃。真实 `session::restore` 在配置/生成包切换、双空串、尾随垃圾字节与换行注入下具名拒绝旧缓存（禁止用 `warmup` 替代 `restore` 断言），`incremental_lex_bound` 在匹配身份下真实复用（`rc=1` 且 `toks_out` 非空）。有效新代仍能发布，重开与冷检一致，不能靠只比较入口文件版本通过 |
| V-03 | 1428 格式串（含多条诊断保留错配分隔符主位置 `53..54`，非仅 EOF 第 0 条）和 1430 错误事件，对照把原文范围错移一个字节或替换所属模块 | 普通、领域、合成来源可区分，原文件及相关声明可回读，多诊断不截断丢主位置，偏移和错文件被识别。修改为合法输入后方能发布新受检产物 |

## 7. 验收标准

- AC-01 · work · 未完成源码仍有可读结构和精确的原文件诊断，错误不发布为新可执行体。见 V-01、V-02。
- AC-02 · work · 晚到、同名重开、依赖变化和位置变异均能检出，修复后冷、热与持久重开一致。见 V-02、V-03。
- AC-03 · review · 核真实调用链、变异确实生效、独立预期、无隐藏回退、无遗漏、格式与新增告警，复核 SD-01。
- AC-04 · merge · 冻结并集与交接可追溯，登记 [M4-W、M4-A](../../design/strategy/v06-m4-m13-platforms.md#m4) 受影响项，归档并按守卫规则清理。

## 8. 执行步骤

按 §2 写入范围与 §6 入口执行，每步记录命令、提交与可区分的结果。

- [x] T-01 · work · 冻结 LSP 两文件输入、版本序列及无平台依赖的坐标预期。V-01，AC-01。
- [x] T-02 · work · 接 T-01，接真实项目检查、容错语法与严格检查，落地文件级诊断投影（确保多诊断保留主位置不因单条截断丢失格式串分隔符跨度）。V-01、V-02，AC-01。
- [x] T-02b · work · **修复 Phase（首批 1426 会话/增量身份生产接线与助手缺陷收口）**。接 T-02，逐项闭环：① 将 6 轴前端身份门禁真正接入 `crates/av/src/session.rs`（`restore`/`restore_with_codec` 与 `warmup` 一致性校验，消除仅靠测试私有函数 `admit_frontend_envelope` 与 `warmup` 冒充 `restore` 拒绝的缺口），修复信封解析忽略尾随字节、放行双空串 `"" == ""` 与换行注入；② 修复 `aac/store/store.at::overlay_order_digest`（L159-169）通过 `remove(0)` 破坏入参列表的副作用，使 `frontend_identity_key`/`bound_build_identity`/`frontend_fact_key` 对空串 fail-closed，移出生产 `store.at` 中的硬编码固件报告，并在真实查询/存储路径消费 `bound_build_identity` 等接口；③ 接通 `aac/syntax/syntax_incremental.at::incremental_lex_bound` 生产调用路径并补非空源码/token 身份匹配成功复用（`rc=1` 且 `toks_out` 非空）与失配/取消拒绝正反例。V-02、V-03，AC-01、AC-02。
- [x] T-03 · work · 接 T-02b，在实际接收端验证乱序、重开、依赖修改及诊断清除，补格式与事件来源。V-02、V-03，AC-02。
- [x] T-04 · work · 接 T-03，运行 §6 的 Spark 组，给 1432 和 M4-W 交原文、版本与预期，列明未验宿主路径。V-01～03，AC-01、AC-02。
- [x] T-05 · review · 接 T-04，独立在同树复核 §6 的真实路径与失败出口，记录结论。AC-03。
- [x] T-06 · merge · 接 T-05 通过，复验并合回 `aace-dev`，沉淀 SD-01、报告、路线和归档，核清理结果。AC-04。

## 9. 复审记录

2026-12-22 · stage: new · PLAN-1431 r1 · outcome: pass · next: work（确认并具备 §4 对应输入后）。草案 0/6，未实施、未运行验收。

2026-12-22 · stage: new · PLAN-1431 r2 · outcome: pass · next: work（保留 `drafting` 0/7）。基于首批 1424/1426 深度代码复审，新增修复 Phase `T-02b`（总步骤 6→7）与 V-02/V-03 防复发判据，收口 1426 身份门禁零生产调用者、`crates/av/src/session.rs` 真实持久恢复校验、`store.at` 入参破坏与空串放行、`incremental_lex_bound` 非空成功复用，以及多诊断主位置保留。

2026-12-23 · stage: work · PLAN-1431 r2 · outcome: work tasks T-01..T-04 evidenced on committed code（授权 `/goal 完成计划1431`）· worktree: `~/.codex/worktrees/lang-1431/auto-lang`（`plan-1431-dev`，base `aace-dev@94a3e0c2c69ad28ca750211277cf0395540fbe40`，HEAD `7467179c781cb014e08ea8ea66fd6a2167db2635`，3 提交 `77930b4f9`/`9f89bfb7d`/`7467179c7`）· artifacts: `~/autostack/plan-artifacts/plan-1431/`（并集 `1431-r42-union/`、原生核查 `native-checks/`）· next: review（T-05）。
- **T-01**：`tests/aac-syntax/tests/m4/editor_diagnostics.rs` 冻结 971 夹具两文件输入（`MAIN_GOOD/BAD/BAD_2/UNCLOSED`、`UTIL_GOOD/BAD/CJK`）与 `LSP_VERSION_SEQUENCE`；`t01_lsp_inputs_frozen_with_independent_positions` 以独立字节定位核对各预期坐标（不引用被测投影）。
- **T-02**：新增 `aac/source/project_diagnostics.at`（快照身份 `documents_key/snapshot_key/entry_state`、接收门禁 `admit_result` 码 `0 publish/1 stale-version/2 documents-changed/3 config/4 frontend/5 cancelled/6 unknown`、按文档落地 `receive_publication`、工程检查 `project_check`、文件级投影 `diagnostic_report`）；`aac/source/source_catalog.at::catalog_observe_project` 容错工程读取（带错模块仍交错误节点与全部原始诊断 5 列）；`aac/semantics/semantic_frontend.at::frontend_observe_semantic_source` 手写端对等导出。投影实测：`0 ordinary bind.unresolved util.at 28..34 L1:29-1:35 class=0 [nosuch] DECL item 0..36`；范围偏移一字节/换模块 → `OWNER-MISMATCH main.at row=58 28..34`；落在 emoji 续字节 → `BAD-BOUNDARY util.at 11..50`；CJK/emoji/CRLF 按 UTF-16 列换算。驱动 `semantic_driver.at`/`m4_generated_driver.at` 语法错误行改为逐条列出每一条原始诊断（` | <kind> <s>..<e>`）。
- **T-02b**：① `crates/av/src/session.rs` 新增 `FrontendIdentity::current`、`admit_frontend_record(_at)`、`warmup_persisted*` 写 `frontend-identity.env`（临时文件 + rename）、`restore*` 在读任何清单前准入，具名拒绝 `unreadable/empty-identity/malformed-record/trailing-bytes/checksum-mismatch/frontend-mismatch`，被拒返回冷持久会话（`restore_frontend_rejected:<name> == 1`、`restore_units_admitted == 0`）；测试私有 `admit_frontend_envelope` 删除。② `store.at::overlay_order_digest` 改收不可变换行文本（不再 `remove(0)` 排空调用方列表——该车道拥有型列表元素只能经投影读或 `remove`，传列表本身不可实现）；`frontend_identity_key/bound_build_identity/frontend_fact_key` 任一空轴返回空键；真实消费入口 `restore_bound_admit`、`frontend_reuse_bound`（报告 `00010208070801` / `0001050506`）；硬编码固件报告移至 `tests/incremental/support/frontend_identity_report.at`。③ `syntax_smoke.at::reparse_edit` 接 `incremental_lex_bound`，旧 token 流生产者身份由 `frontend_identity(pg)` 给出；`BOUND rc=1 fb=0 old=84 toks=84 cold=84 same=1`，失配 `fb=5`、取消 `fb=6` 不产出 token。
- **T-03**：`editor_diagnostics.rs` 16 例（`mod.rs` 串行登记）+ `session_restore.rs` 3 例 + `incremental.rs::v02` 增补。真实接收序列：坏代晚到 `DELIVER 1->2 admit=2`（不复活）、只改依赖（入口版本未动）`2->3 admit=2`、关闭 `admit=2` 且工程检查为 `CHECK MODULE_ERR`（无假绿）、同名重开同版本 `admit=2`（纪元）、配置切换 `admit=3`、生成包切换 `admit=4`、取消 `admit=5`、修复后 `published=,0,0` 清空。
- **T-04**：冻结并集 `1431-r42-union`（debug `test` 档，`gate_passed=true`，`source_state == prepared_source_state == 37266629…`）：`ace-aac 28`、`ace-aac-frontend 87`（2 例既有 `#[ignore]` 排除）、`ace-aac-incremental 26`、`ace-semantics 307`、`ace-spark-av 4` 全 PASS。首次失败记录：r40 `ace-aac-frontend` 红——手写端 `frontend_observe_semantic_source` 引用了未声明的 `tree`（应为 `trees`，2 例编译失败）、`incremental::v02` 主程序未输出绑定身份报告、20 路并发下 16 例新用例 12–17 s（1 例 53.9 s）。修复：变量名、主程序输出并按五段断言；`.config/nextest-full.toml` 新增组级 bound `ace-aac-frontend = 4`（沿 1056 N-4 先例，输入/断言/预算零变化）。r42 新用例逐例 0.01–9.86 s（`t01` 0.01、`v03_domain_string` 5.40、`v01_unclosed` 7.19、`v03_format_string` 7.65、`v03_delimiter` 7.68、`v01_entry_error` 7.78、`v02_config` 8.61、`v02_close` 8.84、`v03_shifted` 9.17、`v02_frontend` 9.20、`v01_project` 9.27、`v02_dependency` 9.27、`v02_same_name` 9.33、`v01_cjk` 9.34、`v02_late` 9.37、`v02_lex_bound` 9.86；`session_restore` 新 3 例 0.10–0.27 s）。
- **决策与边界**：(a) `project_check` 只做绑定 + 类型检查，HIR 发射留给 1428 的完整驱动（含 HIR 时 prepare 10.5 s 超门）；(b) 只交字符串的领域生产者经 `unlocated_report` 报 `UNLOCATED domain <code> [<detail>]`，不从消息文本猜文件/偏移；(c) 无 `frontend-identity.env` 的 store 视为旧/部分 store（828 T-07 契约），计 `restore_frontend_record_absent` 走逐单元 fail-closed；(d) **1424 样例的两个前端实况**——手写栈交三条原始诊断 `2 0..66 / 3 67..68 / 10 54..55`（含错配分隔符主位置），但手写 Auto 语法机需完整 `auto` 语法、AV 上约 48 s（连正确样例亦然，解码仅数秒），超出单例 10 s 预算，故留作原生核查 `native-checks/v03_handwritten_bpos.txt`（47.72 s PASS）而不进套件；生成式 `aac` 前端对同一样例只交一条 EOF 格式记录 `RAW 0 10 68..68 0`（缺右花括号变体为 `2 0..66` + `10 67..67` 两条，末条未被截断），组内用例 `v03_delimiter_mismatch_keeps_every_primary_position`（7.68 s）钉住该完整列表。**生成式前端不产出主位置记录是既有生产者行为（1428），非本案截断；主位置目前仅见于 `normalize_semantic_formats` 返回码 `RC=-pos-1`（`source_map::v03_delimiter_mismatch_raw_span…` 已覆盖）。**
- **交 1432 / M4-W**：输入 `editor_diagnostics.rs`（`project_driver` 场景 `label|dir|inv|mutate|read`、`session_driver` 步骤 `dir|inv|v|e|cfg|fe` 与投递 `r|c[|cancelled]`）与上述逐例预期；Windows 命令 `cargo test --offline -p auto-lsp --test lsp_ace_diagnostics_971` 于对应 UI 专树执行并另核实际生产者。**未验**：Windows `M4-W`、Aunix x64 `M4-A`、真实 LSP stdio 宿主；`ace-aac-gen1`/`ace-aac-host`/`auto-ace-config` 未在本次并集内（非 §6 起始组）。**风险**：`v02_lex_bound` 9.86 s 余量薄（并发 4、宿主负载 ≈5）；一次 `v01_cjk…` 2200 s 挂起发生在他人 `cargo check` 并发期间，之后 8 次未复现（r42 9.34 s）。待 T-05 独立复审。

2026-12-23 · stage: review · PLAN-1431 r2 (Round 1) · outcome: `needs_fix` · reviewed_commit: `7467179c781cb014e08ea8ea66fd6a2167db2635` · independent read-only final reviewer (separate context) · next: work on F-01..F-04（F-05..F-08 非阻塞）· 正式复审：[plan-1431](../../reviews/plan-1431.md)。
- 行为面全部经独立运行证实（`editor_diagnostics` 16/16 PASS 36.2 s，最慢 9.924 s；`session_restore` 6/6 PASS；shift/owner 变异重放与钉值逐字一致），无行为缺陷。
- 须修：**F-01** `frontend_fact_key` 只对 frontend 轴 fail-closed（其余五轴空串仍得非空键）；**F-02** SD-01 把仅被分类码调用的 `restore_bound_admit`/`frontend_reuse_bound` 称作“真实消费入口”；**F-03** 4 条新增 dead_code 告警；**F-04** `PUBLISH <hir bytes>` 注释失实（实为源码字节数，不发布产物）。
- 非阻塞：F-05 `receive_publication` 码 7 无测试触达；F-06 手写栈原生核查出自未提交变体、冻结 HEAD 不可复现；F-07 用例名对 mismatch 样例承诺过度；F-08 无记录旧 store 的单元键不含语法/前端轴（828 T-07 既有残余）。
- 裁定：1424 分隔符样例在生成式前端只产 EOF 记录属 1428 既有生产者局限，非本案缺口，不需升级验收。重开 T-02b（F-01）与 T-04（F-03/F-04 及复验）。

2026-12-23 · stage: work · PLAN-1431 r2（复审修复）· outcome: work tasks re-evidenced on `3a05246fa`（修复 F-01..F-07：`frontend_fact_key` 六轴 fail-closed、绑定报告 14 个 fail-closed 标志、SD-01 表述与旧 store 残余、4 处死代码、`PUBLISH` 注释、`receive_codes()` 触达码 7、忽略态原生核查用例 `v03_handwritten_delimiter_records_native`、用例更名 `v03_delimiter_mismatch_lists_every_raw_record`）· 冻结并集 `1431-r43-union`：`ace-aac 28`、`ace-aac-frontend 87`（3 例排除列名：2 例既有忽略 + 原生核查）、`ace-aac-incremental 26`、`ace-semantics 307`、`ace-spark-av 4` 全 PASS，`gate_passed=true`、`source_state == prepared_source_state == f9ac6dd5…`，最慢新用例 `v02_lex_bound` 9.85 s。

2026-12-23 · stage: review · PLAN-1431 r2 (Round 2/3) · outcome: Round 2 `needs_fix`（仅 N-01：原生核查命令写作 `--run-ignored ignored`，应为 `only`）→ Round 3 **`pass`** · reviewed_commit: `ed62fb601c2d07d89f9c8b3d0c12f6f2b6777108`（`7467179c7` → `1479575fd` 文档 → `3a05246fa` → `ed62fb601`）· independent read-only final reviewer (separate context) · next: merge（T-06）· 正式复审：[plan-1431](../../reviews/plan-1431.md)。
- F-01..F-08 全部关闭。复审自测：R2 定向 17/17 PASS（最慢 9.862 s）、`session_restore` 6/6 PASS、原生核查亲自重跑 48.116 s；R3 N-01 关闭，注释命令逐字执行 PASS 48.214 s。
- **外载记录**：R3 定向组 17/17 PASS 但 6 例 10.134–15.601 s——同时有他人 parser-021 `cargo test --workspace -j 4`（35 个 cargo/rustc 进程、load 9.36）；改动仅注释一词，同代码低外载最慢 9.862 s。判为外载噪声。merge 须在低外载窗口于最终提交复验冻结并集。
- **随合并带出的残余**：F-08 无 `frontend-identity.env` 的旧 store 单元键不含语法/前端轴（PLAN-828 T-07 既有契约），交后续 store 演进计划（1426/1432 线）。

2026-12-23 · stage: merge · PLAN-1431 r2 · outcome: **pass** · delivery commit `7018b42c7a185342275b55714ffb4f009a0c4374`（fast-forward `aace-dev@94a3e0c2c` → `aace-dev@7018b42c7`，7 提交 `77930b4f9`/`9f89bfb7d`/`7467179c7`/`1479575fd`/`3a05246fa`/`ed62fb601`/`7018b42c7`，19 文件 +2922/−212）· 冻结并集 `1431-r44-union`（低外载：load 2.94、0 构建进程；prep `37.532s`，driver `151.272s`，机器空闲等待 ≈16 分钟）：`ace-aac 28`、`ace-aac-frontend 87`（3 例排除列名：2 例既有 `#[ignore]` + 原生核查）、`ace-aac-incremental 26`、`ace-semantics 307`、`ace-spark-av 4`、`auto-ace-config 1` 全 PASS，合计 **453/453**，`gate_passed=true`、`source_state == prepared_source_state == 59b5ef5d…`；新用例最慢 `v02_lex_bound` 9.931 s。Aggregates 车道 `prepare-native semantic` rc=0（`aac1047-driver.exe`，72.3 s）。SD-01 SHA-256 `58e1d36241ed0881…`。· 报告：[plan-1431](../../reports/plan-1431.md) · 复审：[plan-1431](../../reviews/plan-1431.md)。
- **M4-W / M4-A 受影响项**：Windows 宿主 `cargo test --offline -p auto-lsp --test lsp_ace_diagnostics_971` 与真实 LSP stdio；Aunix x64 重放；真实 AGE/UI 宿主；`ace-aac-gen1`/`ace-aac-host` 未在并集内。
- **残余（交后续 store 演进，1426/1432 线）**：F-08 无 `frontend-identity.env` 的旧 store 单元键不含语法/前端轴；生成式 `aac` 前端对错配分隔符只产 EOF 记录（1428 生产者行为，主位置仅在 `normalize_semantic_formats` 返回码）。

2026-12-23 · stage: merge · PLAN-1431 r2 · checkpoint `cleaned`：`plan-1431-dev == aace-dev@7018b42c7`（`git merge-base --is-ancestor` 通过、树干净、无未落地提交、组内无符号链接）后移除实施树 `~/.codex/worktrees/lang-1431/auto-lang`、分支 `plan-1431-dev` 与空组目录；草稿范围 `~/autostack/plan-artifacts/plan-1431/`（86,556 文件、4,486,414,208 字节）删除并登记入 `.retention/policy.json`（`status: deleted`，含归档计划/复审/报告的 SHA-256）。持久证据已折入本计划 §9、[报告](../../reports/plan-1431.md) 与 [复审](../../reviews/plan-1431.md)；无具名保留项。批量到期核对：`.last-batch-regression.json` 的 `covered_commit` 之后本次未新增 10 倍数 ID 交付或里程碑出口（1431 不触发），既有到期窗口不在本案范围内触发。交付完成。

2026-12-23 · 归档计数校正。按 r2 §8 已勾选的 T-01、T-02、T-02b、T-03～T-06 共七项，表头由 6/6 更正为 7/7。保持归档状态、原复审结论与未验范围。

## 10. 待澄清事项

若已有诊断仅保留字符串，按最早丢失来源的位置交对应生产方补齐。不得从格式化消息猜文件或偏移。平台进程验证不阻塞本案的 Spark 交付。
