---
plan_id: PLAN-1429
status: drafting
feature_name: "M4 · Config、AGE 与 AutoUI 的真实角色侧表"
author: [Codex]
created_at: 2026-12-22
updated_at: 2026-12-22
plan_revision: 2
supersedes_spec_components: [docs/specs/auto-ac/aac-complete-semantics.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac]
current_step: 0
total_steps: 7
---

# [PLAN-1429] M4 · Config、AGE 与 AutoUI 的真实角色侧表

## 0. 变更摘要

[第二批路线](../design/strategy/v06-m4-delivery-roadmap.md#spark-second) · [Design 78 §2.1](../design/78-v06-aace-and-product-architecture.md#m4-generated-consumers) · [Parser-021](../../../auto-parser/docs/plans/021-aace-frontend-integration-and-m4-m5-parity.md)

让领域消费者根据生成包给出的五列角色行识别配置项、节点、消息和事件处理器。证明改变配置能够改变消费者实际读取的结构。

## 1. 目标

交 1430 可追溯到作者文件的组件声明和载荷槽，给 Config 提供真实文档样本。这里验结构、身份和角色，Config 的求值以及应用绘制另有各自执行者。

## 2. 架构方案

在 `aac/semantics/domains/` 新增角色行读取模块，接生成模块 `aace_gen_ast.at::extract_domain_role_rows`、`aace_gen_kinds.at` 和 `aac/semantics/domains/domains.at` 的校验。用 `semantic_tree.at` 访问字段和原文，清除所选生成路径对 `source_ast`、`syntax_program` 旧表的直接依赖。

## 3. 技术栈

Spark Linux ARM64，Auto 实现与 Rust 验证宿主。在已核对的 `aace-dev` 提交分出 `plan-1429-dev`，实施树 `~/.codex/worktrees/lang-1429/auto-lang`。同组依赖用只读真实检出，不建链接。按[执行指南](../guides/m35-spark-execution.md)登记 `P=~/autostack/plan-artifacts/plan-1429`。计划簿记留 Spark `master`。

## 4. 需求分析与背景调查

[仓库总览](../specs/overview.md) · [目标规范](../specs/auto-ac/aac-complete-semantics.md) · [分支与交接](../design/78-v06-aace-and-product-architecture.md#aace-dev)

调查基面为 `aace-dev@5fd9e92e2`、`auto-parser@2f7175c`，文档基面为 `master@7d40ea303`。以下源码位置按研发线读取。仅授权起草，实施时核实际提交、依赖和上游差额，不改生产默认或 M3/M3.5 候选。

[1425](../reports/plan-1425.md) 的 `domain_validate_roles` 与 `domain_classify_by_roles` 已测精确规则名，`tests/aac-syntax/tests/m4/domain.rs` 仍含 `build_exact_pg_shim` 和人工角色输入，且 `v03_declarative_domain_role_table_and_isolation` 源码缺 `cfg-pair`/`ui-box`/`widget_box` 节点导致切换 `V1`/`V2` 未观测到真实差异。首批代码复审另在 `aac/semantics/domains/domains.at` 发现四项缺陷须在本案一并修复：① `collect_node_messages`（L538）调用 `child_with_kind` 只取首个 `age-msg-variants`，换行分隔的第 2+ 个 `msg` 变体被静默丢弃；② `str_list_get`/`contains`/`find`（L447-484）使用 `remove(0)+push(move)` 旋转全表导致 O(n²)/O(n³)，且 `domain_validate_roles`/`domain_classify_by_roles`/`collect_variant_payloads`/`collect_handler_params`/`domain_event_report` 缺少完整 `fuel`/`deadline` 守卫；③ `domains.at` 未校验 `allowed` 条目及 `rule`/`source` 含空白/换行，`domain_classify_by_roles` 存在未用参数 `src`，且 `domains.at:26-30` 仍直接导入 `source_ast`/`syntax_program` 旧表。生成器已发射 `row,kind_id,role_id,start,end`，`semantic_tree.at::role` 读的是 AST 字段名。两类角色不能混用。[1422](../reports/plan-1422.md) 的公共语料没有 Config 配对项。

**依赖与写入边界**　1427 的包、角色访问和身份接口冻结后与 1428 并行。只写领域模块及独立测试。多文件重定位按 `append_source` 的行基址和字节基址验证，使用 1428 的工程入口时再补一次合流。

## 5. 详细设计

1. 按模块验证五列对齐、行界、种类、角色字典、范围、来源配置和代次。关联十列 AST 后再计算工程行号及范围，保留原文件位置。拒绝多余、缺失必填、重复、错表及部分坏行，不发布残缺结果。不让合法的普通节点因没有领域角色而被拒。
2. 固定 `--domain-map` 与 `--dialect` 各自适用的输入。用 Config 三种 dep、AGE 节点、UI 组件 `model/msg/on` 以及无前缀自定义规则。消费目标是实际文档字段、节点角色与处理器参数声明，验收不能只看生成摘要或 canonical 字符串。
3. 新增独立的 Config 样本及预期，标示非公共套件来源，不伪造语言 Case ID。普通表达式传给共享检查。测试用例可保留历史 shim 作为单测，真实路径必须移除其供数能力。

合入后在[第二批路线](../design/strategy/v06-m4-delivery-roadmap.md#spark-second)回填研发线提交、交件与未验范围。生产采用另记。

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
- AC-04 · merge · 冻结并集与交接可追溯，登记 [M4-W、M4-A](../design/strategy/v06-m4-m13-platforms.md#m4) 受影响项，归档并按守卫规则清理。

## 8. 执行步骤

按 §2 写入范围与 §6 入口执行，每步记录命令、提交与可区分的结果。

- [ ] T-01 · work · 核五列和十列的索引约定与角色字典，冻结 Config、AGE、UI 预期。V-01，AC-01。
- [ ] T-02 · work · 接 T-01，实现 §2 真实侧表消费，接通 Config 和组件声明，不注入测试 AST。V-01、V-02，AC-01。
- [ ] T-02b · work · **修复 Phase（首批 1425 `domains.at` 语法/性能/健壮性缺陷收口）**。接 T-02，在 `aac/semantics/domains/domains.at` 与测试中闭环：① 修复 `collect_node_messages`（L538）遍历全部 `age-msg-variants` 兄弟节点，补换行分隔多行 `msg` 变体与重复变体实测；② 将 `str_list_get`/`contains`/`find` 的 O(n²)/O(n³) `remove(0)+push(move)` 旋转查找替换为无旋转 O(1) 扁平索引（参照 `typecheck.at` 字节 arena 模式，保 Gen1 `verify.view-escape` 通过），并为 `domain_validate_roles`/`domain_classify_by_roles`/`collect_variant_payloads`/`collect_handler_params`/`domain_event_report` 补齐 `fuel`/`deadline` 预算守卫；③ 补 `allowed` 与 `rule`/`source` 空白/换行合法性校验，清理 `domain_classify_by_roles` 冗余参数并彻底移除 `domains.at` 对 `source_ast`/`syntax_program` 的直连导入；④ 补足 V-02 实际命中 `cfg-pair`/`ui-box`/无前缀规则的 `V1 != V2 && V1 == V1_back` 断言，消除 1425 `domain.rs` 空转盲区。V-01、V-02、V-03，AC-01、AC-02。
- [ ] T-03 · work · 接 T-02b，补跨模块位置、合法映射变化及坏行拒绝，冻结事件载荷身份交 1430。V-02、V-03，AC-02。
- [ ] T-04 · work · 接 T-03，核无手写表依赖，运行 §6 各组和参考，交 1432 独立 Config 样本及结果。V-01～03，AC-01、AC-02。
- [ ] T-05 · review · 接 T-04，独立在同树复核 §6 的真实路径与失败出口，记录结论。AC-03。
- [ ] T-06 · merge · 接 T-05 通过，复验并合回 `aace-dev`，沉淀 SD-01、报告、路线和归档，核清理结果。AC-04。

## 9. 复审记录

2026-12-22 · stage: new · PLAN-1429 r1 · outcome: pass · next: work（确认并具备 §4 对应输入后）。草案 0/6，未实施、未运行验收。

2026-12-22 · stage: new · PLAN-1429 r2 · outcome: pass · next: work（保留 `drafting` 0/7，由在途 `plan-1429-dev` 按 r2 吸收）。基于首批 1425 深度代码复审，新增修复 Phase `T-02b`（总步骤 6→7）与 V-01/V-02 防复发判据，收口 `domains.at` 多行 `msg` 变体丢行、O(n³) 旋转查找与预算缺失、输入空白校验与旧手写表直连，以及 V-02 `V1 != V2` 实差断言。

## 10. 待澄清事项

发现规则字典或角色导出错误，交 Parser-021 负责人用原 Schema 重生成。领域负责人用相同输入重验前不得加本地硬编码表。
