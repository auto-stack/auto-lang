---
plan_id: PLAN-1429
status: archived
feature_name: "M4 · Config、AGE 与 AutoUI 的真实角色侧表"
author: [Codex]
created_at: 2026-12-22
updated_at: 2026-12-22
plan_revision: 2
supersedes_spec_components: [docs/specs/auto-ac/aac-complete-semantics.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac]
current_step: 7
total_steps: 7
---

# [PLAN-1429] M4 · Config、AGE 与 AutoUI 的真实角色侧表

## 0. 变更摘要

[第二批路线](../../design/strategy/v06-m4-delivery-roadmap.md#spark-second) · [Design 78 §2.1](../../design/78-v06-aace-and-product-architecture.md#m4-generated-consumers) · [Parser-021](../../../auto-parser/docs/plans/021-aace-frontend-integration-and-m4-m5-parity.md)

让领域消费者根据生成包给出的五列角色行识别配置项、节点、消息和事件处理器。证明改变配置能够改变消费者实际读取的结构。

## 1. 目标

交 1430 可追溯到作者文件的组件声明和载荷槽，给 Config 提供真实文档样本。这里验结构、身份和角色，Config 的求值以及应用绘制另有各自执行者。

## 2. 架构方案

在 `aac/semantics/domains/` 新增角色行读取模块，接生成模块 `aace_gen_ast.at::extract_domain_role_rows`、`aace_gen_kinds.at` 和 `aac/semantics/domains/domains.at` 的校验。用 `semantic_tree.at` 访问字段和原文，清除所选生成路径对 `source_ast`、`syntax_program` 旧表的直接依赖。

## 3. 技术栈

Spark Linux ARM64，Auto 实现与 Rust 验证宿主。在已核对的 `aace-dev` 提交分出 `plan-1429-dev`，实施树 `~/.codex/worktrees/lang-1429/auto-lang`。同组依赖用只读真实检出，不建链接。按[执行指南](../../guides/m35-spark-execution.md)登记 `P=~/autostack/plan-artifacts/plan-1429`。计划簿记留 Spark `master`。

## 4. 需求分析与背景调查

[仓库总览](../../specs/overview.md) · [目标规范](../../specs/auto-ac/aac-complete-semantics.md) · [分支与交接](../../design/78-v06-aace-and-product-architecture.md#aace-dev)

调查基面为 `aace-dev@5fd9e92e2`、`auto-parser@2f7175c`，文档基面为 `master@7d40ea303`。以下源码位置按研发线读取。仅授权起草，实施时核实际提交、依赖和上游差额，不改生产默认或 M3/M3.5 候选。

[1425](../../reports/plan-1425.md) 的 `domain_validate_roles` 与 `domain_classify_by_roles` 已测精确规则名，`tests/aac-syntax/tests/m4/domain.rs` 仍含 `build_exact_pg_shim` 和人工角色输入，且 `v03_declarative_domain_role_table_and_isolation` 源码缺 `cfg-pair`/`ui-box`/`widget_box` 节点导致切换 `V1`/`V2` 未观测到真实差异。首批代码复审另在 `aac/semantics/domains/domains.at` 发现四项缺陷须在本案一并修复：① `collect_node_messages`（L538）调用 `child_with_kind` 只取首个 `age-msg-variants`，换行分隔的第 2+ 个 `msg` 变体被静默丢弃；② `str_list_get`/`contains`/`find`（L447-484）使用 `remove(0)+push(move)` 旋转全表导致 O(n²)/O(n³)，且 `domain_validate_roles`/`domain_classify_by_roles`/`collect_variant_payloads`/`collect_handler_params`/`domain_event_report` 缺少完整 `fuel`/`deadline` 守卫；③ `domains.at` 未校验 `allowed` 条目及 `rule`/`source` 含空白/换行，`domain_classify_by_roles` 存在未用参数 `src`，且 `domains.at:26-30` 仍直接导入 `source_ast`/`syntax_program` 旧表。生成器已发射 `row,kind_id,role_id,start,end`，`semantic_tree.at::role` 读的是 AST 字段名。两类角色不能混用。[1422](../../reports/plan-1422.md) 的公共语料没有 Config 配对项。

**依赖与写入边界**　1427 的包、角色访问和身份接口冻结后与 1428 并行。只写领域模块及独立测试。多文件重定位按 `append_source` 的行基址和字节基址验证，使用 1428 的工程入口时再补一次合流。

## 5. 详细设计

1. 按模块验证五列对齐、行界、种类、角色字典、范围、来源配置和代次。关联十列 AST 后再计算工程行号及范围，保留原文件位置。拒绝多余、缺失必填、重复、错表及部分坏行，不发布残缺结果。不让合法的普通节点因没有领域角色而被拒。
2. 固定 `--domain-map` 与 `--dialect` 各自适用的输入。用 Config 三种 dep、AGE 节点、UI 组件 `model/msg/on` 以及无前缀自定义规则。消费目标是实际文档字段、节点角色与处理器参数声明，验收不能只看生成摘要或 canonical 字符串。
3. 新增独立的 Config 样本及预期，标示非公共套件来源，不伪造语言 Case ID。普通表达式传给共享检查。测试用例可保留历史 shim 作为单测，真实路径必须移除其供数能力。

合入后在[第二批路线](../../design/strategy/v06-m4-delivery-roadmap.md#spark-second)回填研发线提交、交件与未验范围。生产采用另记。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/aac-complete-semantics.md` | 按名称分类领域节点 → 生成侧表与同代 AST 一起验证并投影成带来源的领域声明 | 让配置变更到达实际消费端 | AC-01、AC-02 |

## 6. 测试设计

以下均待执行。新增 `tests/aac-syntax/tests/m4/domain_rows.rs`，在同目录 `mod.rs` 串行登记。work 先跑具名反例与受影响完整组，review 独立复查，merge 在冻结提交复核并集。起始组为 `cargo t ace-aac ace-aac-frontend ace-aac-incremental ace-semantics ace-spark-av auto-ace-config`。按实际触面补组，核新用例确实执行，记录首次失败、发现、执行、排除、未运行、耗时与版本。

用 1427 逐配置入口生成并执行。独立参考运行 `cargo test --offline -p ace-core --test conformance plan982_config_document`，核 `crates/core/tests/cases/plan982_config_document.rs` 中的真实输入。现有 `auto-ace-config` 结果仅代表现有 Config 路径。

| 检查 | 输入与动作 | 可独立核验的结果 |
|---|---|---|
| V-01 | 三种 dep 形态和 `cfg-pair`，再换 AGE、UI 的真实声明（含换行分隔的多行 `msg` 变体与重复变体反例） | Config 顶层 4 行、含嵌套共 7 行，三种名字和范围精确。组件读回全部多行消息（零丢行）、载荷槽、模型字段与 handler，普通调用不产生伪角色 |
| V-02 | 同文 A→B→A 合法映射，含真实命中的 `cfg-pair`、`ui-box` 与无前缀规则，另把同一文件置于第二模块 | 显式断言 `A != B && A == A_back`（禁止不含目标节点的空转通过），只指定消费项改变再恢复，未改普通表达式保持绑定。核同名字段和角色不串用，第二模块的原始切片可往返 |
| V-03 | 实改生成输出中的行号、角色或范围，换同形旧代，删除必需角色或追加重复行 | 先断言变异确实发生，消费前具名拒绝且零部分发布。原合法输入重放可读，不靠规则前缀补回 |

## 7. 验收标准

- AC-01 · work · 各类样本经真实侧表产生正确领域事实，切换配置确实改变目标消费者。见 V-01、V-02。
- AC-02 · work · 错代、错行、缺失与重复均在消费前拒绝，普通节点和合法跨模块位置保持正确。见 V-02、V-03。
- AC-03 · review · 核真实调用链、变异确实生效、独立预期、无隐藏回退、无遗漏、格式与新增告警，复核 SD-01。
- AC-04 · merge · 冻结并集与交接可追溯，登记 [M4-W、M4-A](../../design/strategy/v06-m4-m13-platforms.md#m4) 受影响项，归档并按守卫规则清理。

## 8. 执行步骤

按 §2 写入范围与 §6 入口执行，每步记录命令、提交与可区分的结果。

- [x] T-01 · work · 核五列和十列的索引约定与角色字典，冻结 Config、AGE、UI 预期。V-01，AC-01。
- [x] T-02 · work · 接 T-01，实现 §2 真实侧表消费，接通 Config 和组件声明，不注入测试 AST。V-01、V-02，AC-01。
- [x] T-02b · work · **修复 Phase（首批 1425 `domains.at` 语法/性能/健壮性缺陷收口）**。接 T-02，在 `aac/semantics/domains/domains.at` 与测试中闭环：① 修复 `collect_node_messages`（L538）遍历全部 `age-msg-variants` 兄弟节点，补换行分隔多行 `msg` 变体与重复变体实测；② 将 `str_list_get`/`contains`/`find` 的 O(n²)/O(n³) `remove(0)+push(move)` 旋转查找替换为无旋转 O(1) 扁平索引（参照 `typecheck.at` 字节 arena 模式，保 Gen1 `verify.view-escape` 通过），并为 `domain_validate_roles`/`domain_classify_by_roles`/`collect_variant_payloads`/`collect_handler_params`/`domain_event_report` 补齐 `fuel`/`deadline` 预算守卫；③ 补 `allowed` 与 `rule`/`source` 空白/换行合法性校验，清理 `domain_classify_by_roles` 冗余参数并彻底移除 `domains.at` 对 `source_ast`/`syntax_program` 的直连导入；④ 补足 V-02 实际命中 `cfg-pair`/`ui-box`/无前缀规则的 `V1 != V2 && V1 == V1_back` 断言，消除 1425 `domain.rs` 空转盲区。V-01、V-02、V-03，AC-01、AC-02。
- [x] T-03 · work · 接 T-02b，补跨模块位置、合法映射变化及坏行拒绝，冻结事件载荷身份交 1430。V-02、V-03，AC-02。
- [x] T-04 · work · 接 T-03，核无手写表依赖，运行 §6 各组和参考，交 1432 独立 Config 样本及结果。V-01～03，AC-01、AC-02。
- [x] T-05 · review · 接 T-04，独立在同树复核 §6 的真实路径与失败出口，记录结论。AC-03。
- [x] T-06 · merge · 接 T-05 通过，复验并合回 `aace-dev`，沉淀 SD-01、报告、路线和归档，核清理结果。AC-04。

## 9. 复审记录

2026-12-22 · stage: new · PLAN-1429 r1 · outcome: pass · next: work（确认并具备 §4 对应输入后）。草案 0/6，未实施、未运行验收。

2026-12-22 · stage: new · PLAN-1429 r2 · outcome: pass · next: work（保留 `drafting` 0/7，由在途 `plan-1429-dev` 按 r2 吸收）。基于首批 1425 深度代码复审，新增修复 Phase `T-02b`（总步骤 6→7）与 V-01/V-02 防复发判据，收口 `domains.at` 多行 `msg` 变体丢行、O(n³) 旋转查找与预算缺失、输入空白校验与旧手写表直连，以及 V-02 `V1 != V2` 实差断言。

2026-12-22 · stage: work · PLAN-1429 r2 · outcome: work tasks T-01..T-04 evidenced on committed code · worktree: `~/.codex/worktrees/lang-1429/auto-lang` (`plan-1429-dev`, base `aace-dev@434d6f74e`, HEAD `4fa5432487ef8d0cf390954d2efbf69c3605d3af`) · artifacts: `~/autostack/plan-artifacts/plan-1429/`:
- **T-01**：核 5 列角色行 `[row, kind_id, role_id, start, end]` 与 10 列 AST 约定、角色字典（Config 9 角色；age-component+ui-component 16 角色；mini-age dialect 5 角色）。探针记录 `probe1.out`（Config 3-dep：86 AST 行/8 角色行）、`probe-age.out`（age-component：78 AST 行/11 角色行）、`probe-multimsg.out`（多行 msg 3 个 `age-msg-variants` 兄弟块仅首块被读，确认缺陷①）。独立参考 `cargo test --offline -p ace-core --test conformance plan982_config_document` **14/14 PASS**（`reference/plan982-final.out`）。
- **T-02**：新增 `aac/semantics/domains/domain_rows.at`（`domain_rows_validate`/`domain_rows_project`/`domain_rows_from_ast`/`domain_rows_report`，具名拒绝码 `-1..-10`，零部分发布，按 `append_source` 基址算工程行号/范围并保留原文件位置；投影 Config `CFG-PAIR`/`CFG-NODE` 三种 dep 名/范围与组件 `COMPONENT-*` 声明）；`semantic_tree.at` 统一暴露 `rule_kind_base`/`n_rules`/`rule_kind`/`rule_name`/`domain_role_count`/`domain_role_name`/`domain_role_id`/`domain_role_of_rule`/`domain_map_hash`/`extract_domain_role_rows`，生成适配器与手写 `semantic_frontend.at` 各自实现。
- **T-02b**：① `collect_node_messages` 遍历全部 `age-msg-variants` 兄弟块（新测试 `v01_multiline_msg_variants_all_read_and_duplicate_detected` 实测 3 变体零丢行 + 跨块重复报 `source.age.msg-duplicate`）；② `str_list_*` 旋转改为扁平字节 arena + stride-2 目录 O(1) 读取（无 `List<Str>.get`/整元素读，Gen1 `verify.view-escape` 安全），`domain_validate_roles_bounded`/`collect_variant_payloads`/`collect_handler_params`/`domain_event_report`/`domain_classify_by_roles` 均有 `fuel`/`deadline` 守卫（超预算 `-6`/`domain.role.budget`）；③ `allowed`/`rule`/`source` 空白/换行/非法标识具名拒绝（`WS=-2:domain.role.invalid-id`），`domain_classify_by_roles` 去除冗余 `src` 参数并加 `fuel`/`deadline`，`domains.at` 移除 `source_ast`/`syntax_program` 直连导入改经 `semantic_tree`；④ `domain.rs` V-02 改用真实解析 `ui-box`/`widget_box`/`fn-item` 的 custom grammar 并断言 `V1 != V2 && V1 == V1b`。
- **T-03**：`tests/aac-syntax/tests/m4/domain_rows.rs` 11 例 + `domain.rs` 增补 1 例（`mod.rs` 登记）；新增独立生成样本包 `tests/aac-syntax/fixtures/aace-domain-rows/{conf-a,conf-b,cus-a,cus-b,ui-component,mini-age}`（auto-parser@2f7175c `--domain-map`/`--dialect` 生成，非公共语言套件、不伪造 Case ID）与 `m4_profiles.rs::validate_custom_bundle/assemble_custom_bundle`。覆盖 V-01（Config 三种 dep + UI 多行 msg/载荷/模型字段/handler、普通节点零伪角色）、V-02（`--domain-map` 与 `--dialect` A→B→A 实差与恢复、同文件第二模块工程位置与原切片往返、缺失字节基址拒绝 `-6`）、V-03（行号/角色/范围/重复/缺失/错代/错对齐具名拒绝零声明 + 原合法重放）。`domain_rows.at` 已登记进 `tests/aac-syntax/src/native.rs` 与 `tests/aac-gen1/src/lib.rs`。
- **T-04**：无手写表依赖核验（`domain_rows.at`/`domains.at` 零 `source_ast`/`syntax_program` 导入，custom 闭包仅 `paged + 5 生成模块 + identity + semantic_frontend + semantic_tree + digest + domains + domain_rows`）。冻结并集 `1429-r16`（debug `test` 档）：`ace-aac 28`、`ace-aac-frontend 61`（含 11 `domain_rows` + 1 多行 msg）、`ace-aac-incremental 24`、`ace-semantics 307`、`ace-spark-av 4`、`auto-ace-config 1` 全 PASS，`gate_passed=true`、`source_state == fb7cc25e…`、0 排除/0 未运行；`ace-aac-frontend` 单测最高 `9.948s`（其余 11 个 `domain_rows` 例 `2.083s–7.960s`）；另跑 `m4::frontend::v01_pinned_five_modules_compile_audit_32…` PASS。**交 1432**：独立 Config 样本 `fixtures/aace-domain-rows/conf-{a,b}` 与 `tests/aac-syntax/tests/m4/domain_rows.rs` 可复建输入及结果。**未验/边界**：Windows `M4-W`（含 Gen1 原生 view-escape 实跑；本案以零 `List<Str>` 整元素读/`.get` 作静态保障，Gen1 探针未在 Spark 跑）、Aunix x64 `M4-A`、真实 AGE/UI/LSP 宿主；`ace-aac-gen1`/`ace-aac-host`/`ace-aac-bridge` 未在本次并集内（非 §6 起始组，实际触面已由 `.at` 静态约束与生成装配覆盖）。待 T-05 独立复审。

2026-12-22 · stage: review · PLAN-1429 r2 (Round 1) · outcome: `needs_fix` · reviewed_commit: `4fa5432487ef8d0cf390954d2efbf69c3605d3af` · independent read-only final reviewer (separate context) · next: work on F-01..F-07.
- Findings: **F-01 High** — `domains.at` still had 3 `List<Str>.get` reads (`append` loop + two `"ERROR " + errs.get(0/1)`) which are a whole-owned-element view on the Aggregates/Gen1 lane (`verify.view-escape`); §6 starting groups do not compile that lane so AV tests missed it. **F-02 Medium** — `assemble_profile_files` switched to `custom_identity_source`, dropping 8 count accessors from locked-profile `profile_identity.at`. **F-03 Low/Med** — `rustfmt --check` diffs in new Rust test files. **F-04 Low** — adapter reimplemented `extract_domain_role_rows` inline. **F-05 Low** — second-module test used distinct names and numeric-only slice checks. **F-06 Low** — one test at 9.948s (thin 10s margin). **F-07 Low** — wall-clock wrapper in `domain_validate_roles` + unused `domain_rows_validate`.
- Fix commit `e03ffbb905d68195ab25b847606a530ac043561b` (HEAD on `plan-1429-dev`): F-01 `append_all_str`/`error_line` (drain via `remove(0)`, zero `List<Str>.get`; Aggregates-lane `prepare-native semantic` compile rc=0, `r17/prep-native-semantic2.out`); F-02 reverted `assemble_profile_files` to `profile_identity_source` (`custom_identity_source` only for custom bundles); F-03 rustfmt --check exit 0 on changed files + `git diff --check` clean + removed EOF blank line in `domain_rows.at`; F-04 adapter delegates to `app.aace_gen_ast.extract_domain_role_rows` with 256<->32768 page bridge; F-05 driver emits `PROJ row=… text=…` slices, second-module test uses identical names in both modules + byte-equality round-trip; F-06 split config A/B test; F-07 `dictionary_problem` uses deterministic `domain_validate_roles_bounded` budget (no wall clock) and `domain_rows_validate` is exercised in `v03a` (`VALIDATE|v=0`, `M1V|v=-3`).
- Re-run on `e03ffbb90`: full `portable_frontend` 62/62 PASS; §6 union `1429-r18` (`ace-aac 28`, `ace-aac-frontend 62`, `ace-aac-incremental 24`, `ace-semantics 307`, `ace-spark-av 4`, `auto-ace-config 1`; `gate_passed=true`, `source_state dd0fc3da…`, max new test 9.823s); Aggregates-lane semantic compile rc=0. Pending Round 2 independent re-review.

2026-12-22 · stage: review · PLAN-1429 r2 (Round 2) · outcome: **pass** · reviewed_commit: `e03ffbb905d68195ab25b847606a530ac043561b` · independent read-only final reviewer (same reviewer, separate context) · [formal review](../../reviews/plan-1429.md). 0 blocking findings; 6 non-blocking residual notes R-01..R-06 (R-01 F-01 red state by code reasoning not a failing receipt; R-02 slowest new case 9.823s; R-03 single-line PROJ slices; R-04 A!=B cross-test inference; R-05/R-06 info).

2026-12-22 · stage: merge · PLAN-1429 r2 · outcome: **pass** · delivery commit `e03ffbb905d68195ab25b847606a530ac043561b` fast-forwarded onto `auto-lang/aace-dev` (`434d6f74e…` → `e03ffbb90…`; `git diff e03ffbb90 aace-dev` empty; `Cargo.lock` unchanged); SD-01 `docs/specs/auto-ac/aac-complete-semantics.md` PLAN-1429 section landed; [report](../../reports/plan-1429.md); roadmap row updated; archived at `docs/plans/archive/1429-m4-aace-domain-rows.md`; worktree `~/.codex/worktrees/lang-1429/auto-lang`, branch `plan-1429-dev` and scratch `~/autostack/plan-artifacts/plan-1429/` cleaned after folding evidence into §9/report. Pending handoff: 1430/1432, M4-W (Windows Gen1 PE/`ace-aac-gen1`/`aac1049_domains_*`), M4-A (Aunix x64/GUI).

2026-12-22 · stage: merge · cleanup verified · worktree `~/.codex/worktrees/lang-1429/auto-lang` (clean, 0 symlinks) removed; merged branch `plan-1429-dev` (`e03ffbb90`, contained in `aace-dev`) deleted; empty group dir removed; plan scratch `~/autostack/plan-artifacts/plan-1429/` (33,320 files / 2,357,813,917 B) deleted and recorded in `.retention/policy.json` (`deleted` entry with plan/review/report SHA-256 + `landed_commit e03ffbb90`). No named holds. Artifact freshness/batch: 1429 not a 10-multiple or milestone closing, no `cargo t all` due.

## 10. 待澄清事项

发现规则字典或角色导出错误，交 Parser-021 负责人用原 Schema 重生成。领域负责人用相同输入重验前不得加本地硬编码表。
