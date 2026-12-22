---
plan_id: PLAN-1431
status: drafting
feature_name: "M4 · 编辑器的错误恢复、原文诊断与版本隔离"
author: [Codex]
created_at: 2026-12-22
updated_at: 2026-12-22
plan_revision: 2
supersedes_spec_components: [docs/specs/auto-ac/aac-incremental-driver.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac]
current_step: 0
total_steps: 7
---

# [PLAN-1431] M4 · 编辑器的错误恢复、原文诊断与版本隔离

## 0. 变更摘要

[第二批路线](../design/strategy/v06-m4-delivery-roadmap.md#spark-second) · [Design 78 §2.1](../design/78-v06-aace-and-product-architecture.md#m4-generated-consumers) · [Parser-021](../../../auto-parser/docs/plans/021-aace-frontend-integration-and-m4-m5-parity.md)

为编辑器提供可带错读取的结构和原文诊断，保证修改、撤销及旧请求迟到时，用户只看到当前文档的错误。

## 1. 目标

交付 Spark 可直接消费的 AACE 工程诊断与编辑序列。验证来源和版本，不新增公共 SDK 或直接改 `auto-ui` 的 LSP 服务。

## 2. 架构方案

在 `aac/source/` 新增工程诊断投影，复用 `source_position.at::{line_col_at,byte_offset_utf16}`、`aac/semantics/facts_report.at::location` 与 1426 的版本身份。由新增测试调用真实生成解析、绑定和检查，触发带错快照和严格发布。对照 `auto-ui/crates/auto-lsp/src/diagnostics.rs::{check_project,span_range,GenerationSnapshot}`。

## 3. 技术栈

Spark Linux ARM64，Auto 实现与 Rust 验证宿主。在已核对的 `aace-dev` 提交分出 `plan-1431-dev`，实施树 `~/.codex/worktrees/lang-1431/auto-lang`。同组依赖用只读真实检出，不建链接。按[执行指南](../guides/m35-spark-execution.md)登记 `P=~/autostack/plan-artifacts/plan-1431`。计划簿记留 Spark `master`。

## 4. 需求分析与背景调查

[仓库总览](../specs/overview.md) · [目标规范](../specs/auto-ac/aac-incremental-driver.md) · [分支与交接](../design/78-v06-aace-and-product-architecture.md#aace-dev)

调查基面为 `aace-dev@5fd9e92e2`、`auto-parser@2f7175c`，文档基面为 `master@7d40ea303`。以下源码位置按研发线读取。仅授权起草，实施时核实际提交、依赖和上游差额，不改生产默认或 M3/M3.5 候选。

[1424](../reports/plan-1424.md) 已有单文件坐标和跨页样本（但 `semantic_driver.at` 仅输出第 0 条诊断导致格式串错配分隔符丢失 `53..54` 主位置）。1423 的严格解析可在诊断非空时返回 `-7`。[1426](../reports/plan-1426.md) 已定义 6 轴身份与拒绝码，但首批代码复审确认四项生产接线与实现缺口须在本案收口：① `aac/store/store.at`、`aac/driver/query.at`、`aac/syntax/syntax_incremental.at` 新增的 10 个函数在 `aac/`/`crates/` 零生产调用者（`bound_build_identity` 甚至无测试调用）；② 持久恢复身份门禁 `admit_frontend_envelope` 仅存在于测试私有函数 `tests/incremental/tests/session_restore.rs:299-327`，未接入 `crates/av/src/session.rs`（且该私有实现忽略第 2 行后尾随字节、放行双空串 `"" == ""`、易受换行注入，配置切换后用 `warmup` 的 `restore_units_admitted == 0` 冒充 `restore` 拒绝）；③ `store.at::overlay_order_digest`（L159-169）通过 `remove(0)` 破坏调用者列表、`frontend_identity_key`/`bound_build_identity`/`frontend_fact_key` 未对空串 fail-closed、`frontend_identity_report` 在生产代码硬编码测试固件；④ `incremental_lex_bound` 测试仅传入空源/空 token，从未验明身份匹配时的真实成功复用（`rc=1` 且 `toks_out` 非空）。现有 [LSP 进程用例](../../../auto-ui/crates/auto-lsp/tests/lsp_ace_diagnostics_971.rs) 限 `cfg(windows)`，不能证明 Spark 上的生成版。取该用例两文件原文、版本序列和独立预期作为输入。

**依赖与写入边界**　1426 交付增量身份、1427 交付带错语法后即可准备版本反例。接 1428 的工程与插值路径后，与 1430 并行开发。最后只读 1430 的事件诊断做来源复验。缓存算法继续归 1426，分工以接口为界。

## 5. 详细设计

1. 每个快照绑定文件集合、各文档身份和版本、配置及实际生成包。按模块基址还原原文件字节区间，保存阶段、代码、主位置、相关声明与展开来源。最后一层才转 UTF-16。领域错误与普通错误分列，未完成节点可查但不可执行。
2. 在实际接收结果处核整个工程快照，包含依赖文件变化、关闭后重开同名文档以及配置切换。旧结果到达不得覆盖新结果或复活已关闭文档。失败不使上一个可执行产物冒充当前版本，修复时明确清空旧诊断。
3. 复用 1426 的会话恢复与缓存证据，新增针对诊断消费者的版本、范围及清除检查。交付原文、按序编辑、各次预期与实际发布记录。宿主版本的真实 stdio 测试交 M4-W。

合入后在[第二批路线](../design/strategy/v06-m4-delivery-roadmap.md#spark-second)回填研发线提交、交件与未验范围。生产采用另记。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/aac-incremental-driver.md` | 增量与持久恢复按构建身份判断 → 读取错误树及发布诊断还绑定文档集合、版本和原始位置 | 防止旧错误覆盖新结果 | AC-01、AC-02 |

## 6. 测试设计

以下均待执行。新增 `tests/aac-syntax/tests/m4/editor_diagnostics.rs`，在同目录 `mod.rs` 串行登记。work 先跑具名反例与受影响完整组，review 独立复查，merge 在冻结提交复核并集。起始组为 `cargo t ace-aac ace-aac-frontend ace-aac-incremental ace-semantics ace-spark-av`。按实际触面补组，核新用例确实执行，记录首次失败、发现、执行、排除、未运行、耗时与版本。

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
- AC-04 · merge · 冻结并集与交接可追溯，登记 [M4-W、M4-A](../design/strategy/v06-m4-m13-platforms.md#m4) 受影响项，归档并按守卫规则清理。

## 8. 执行步骤

按 §2 写入范围与 §6 入口执行，每步记录命令、提交与可区分的结果。

- [ ] T-01 · work · 冻结 LSP 两文件输入、版本序列及无平台依赖的坐标预期。V-01，AC-01。
- [ ] T-02 · work · 接 T-01，接真实项目检查、容错语法与严格检查，落地文件级诊断投影（确保多诊断保留主位置不因单条截断丢失格式串分隔符跨度）。V-01、V-02，AC-01。
- [ ] T-02b · work · **修复 Phase（首批 1426 会话/增量身份生产接线与助手缺陷收口）**。接 T-02，逐项闭环：① 将 6 轴前端身份门禁真正接入 `crates/av/src/session.rs`（`restore`/`restore_with_codec` 与 `warmup` 一致性校验，消除仅靠测试私有函数 `admit_frontend_envelope` 与 `warmup` 冒充 `restore` 拒绝的缺口），修复信封解析忽略尾随字节、放行双空串 `"" == ""` 与换行注入；② 修复 `aac/store/store.at::overlay_order_digest`（L159-169）通过 `remove(0)` 破坏入参列表的副作用，使 `frontend_identity_key`/`bound_build_identity`/`frontend_fact_key` 对空串 fail-closed，移出生产 `store.at` 中的硬编码固件报告，并在真实查询/存储路径消费 `bound_build_identity` 等接口；③ 接通 `aac/syntax/syntax_incremental.at::incremental_lex_bound` 生产调用路径并补非空源码/token 身份匹配成功复用（`rc=1` 且 `toks_out` 非空）与失配/取消拒绝正反例。V-02、V-03，AC-01、AC-02。
- [ ] T-03 · work · 接 T-02b，在实际接收端验证乱序、重开、依赖修改及诊断清除，补格式与事件来源。V-02、V-03，AC-02。
- [ ] T-04 · work · 接 T-03，运行 §6 的 Spark 组，给 1432 和 M4-W 交原文、版本与预期，列明未验宿主路径。V-01～03，AC-01、AC-02。
- [ ] T-05 · review · 接 T-04，独立在同树复核 §6 的真实路径与失败出口，记录结论。AC-03。
- [ ] T-06 · merge · 接 T-05 通过，复验并合回 `aace-dev`，沉淀 SD-01、报告、路线和归档，核清理结果。AC-04。

## 9. 复审记录

2026-12-22 · stage: new · PLAN-1431 r1 · outcome: pass · next: work（确认并具备 §4 对应输入后）。草案 0/6，未实施、未运行验收。

2026-12-22 · stage: new · PLAN-1431 r2 · outcome: pass · next: work（保留 `drafting` 0/7）。基于首批 1424/1426 深度代码复审，新增修复 Phase `T-02b`（总步骤 6→7）与 V-02/V-03 防复发判据，收口 1426 身份门禁零生产调用者、`crates/av/src/session.rs` 真实持久恢复校验、`store.at` 入参破坏与空串放行、`incremental_lex_bound` 非空成功复用，以及多诊断主位置保留。

## 10. 待澄清事项

若已有诊断仅保留字符串，按最早丢失来源的位置交对应生产方补齐。不得从格式化消息猜文件或偏移。平台进程验证不阻塞本案的 Spark 交付。
