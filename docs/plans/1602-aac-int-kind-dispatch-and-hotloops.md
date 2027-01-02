---
plan_id: PLAN-1602
status: drafting
feature_name: aac-int-kind-dispatch-and-hotloops
author: [Antigravity]
created_at: 2027-01-02
updated_at: 2027-01-02
plan_revision: 1
priority: P0
depends_on: [PLAN-1601]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac/aac-service-boundary]
current_step: 0
total_steps: 6
---

# [PLAN-1602] Phase 3：AAC 自身热点算法去字符串化与热循环优化

## 0. 变更摘要

**r1 立项完成（2027-01-02，紧接 PLAN-1601）。** Phase 0 通过 `AA2R + rustc --release` 同源对照发现：即使彻底消除 Cranelift/运行时差距，当前纯 Auto 版 AAC 自身单线程仍耗时 **`119.43 s`**（解析 `44.95 s` + 中后端 `74.48 s`），而 RACE 校验全部 4 闭环仅需 `9.54 s`。50 Hz 画像精准定位了纯 Auto 算法侧的头号热点：
- **`aace_gen_kinds`（主阶段 `14.74%`）+ `semantic_tree.kind()`（含栈 `12.20%`）**：中端各 Pass（`typecheck`、`binding`、`core_hir`、`patterns`、`desugar`、`resources`）高频调用 `kind(pg, ast, row) == "CallExpr"`，每次都将整型 `kind_id` 经 10 层二分搜索（`rule_name_244_488_...`）物化为堆字符串再逐字节比较，**同时拖慢 AACE 与 AA2R**；
- **`paged_set` 非尾页修改搬移与解析器/中端高频热循环**：在 Phase 1+2 合入后的新一轮 50 Hz 画像上，精准识别剩余 Top 3 纯 Auto 算法热点（如整型 `kind_code` 分发、`role`/`field` 整型化、`paged_set` 或 `typecheck`/`binding`/`core_hir` 重复线性查表）。

本案在严格守住 **`s.abc ≤ 8 MiB`（`8,388,608 B`，当前余量 `26,153 B`）** 与 **对用户工程输出 `s.abc`/诊断 100% 逐字节一致** 的前提下，将 AAC 中端热点由字符串分发改造为整型常量分发并优化实证热循环，同时提速 AACE 与 AA2R，将单线程全量冷编稳稳压入 **百秒以内（目标 `~50–70 s`）**。

## 1. 目标

1. 在 PLAN-1601 合入后先做一轮快速 50 Hz 复采，锁定纯 Auto 源码层 Top 3 算法热点；
2. 将 `typecheck`、`binding`、`core_hir`、`patterns`、`desugar` 等高频 AST 节点判定从 `kind(pg, ast, row) == "..."` 字符串构造与比较迁移为整型 `kind_code(ast, row)` 常量比较（消除 `aace_gen_kinds.rule_name_*` 运行时二分与字符串构造，且降低字符串字面量数量以**守住甚至缩小 `s.abc` 体积**）；
3. 视复采结果补齐热循环冗余查表/搬移优化（例如 `field_code`、`paged_set` 或 `typecheck` 高频线性表）；
4. 全量自编译 `compiler-1/s.abc ≤ 8,388,608 B`（不超 8 MiB 硬限），对全部用户工程与测试语料产出 100% 逐字节一致的 ABC 与诊断，在 PLAN-1601 基线上单线程冷编再降 **≥25%**（压入百秒以内）。

## 2. 架构方案

1. **整型 AST 种类码常量表与单源校验**：核对 `aace_gen_kinds.at`（由锁定语法生成的 rule/token/kind ID）与 `semantic_tree.at::kind_code(ast, row)` 的稳定映射；暴露零开销整型常量/查询函数（或单次启动预热映射表，若锁定前端 ID 与生成表绑定则直接由常量/查表断言校验一致性，避免任何静默 ID 漂移！）。
2. **中端高频 Pass 渐进切换至 `kind_code`**：优先覆盖 Phase 0/Phase 2 复采 Top 热点函数（`typecheck.derive`、`typecheck.matching_operator`、`typecheck.value_wrapper`、`typecheck.validate`、`binding.build_declarations`、`binding.category`、`patterns.match_source_patterns`、`core_hir.age_enclosing_handler`、`core_hir.lower_expressions`、`resources.check_statement_conflicts`），将高频 `kind == "..."` 替换为整型 `kind_code == K_*` 比较，保持所有未覆盖分支与诊断字符串输出 100% 不变。
3. **热循环定点消噪**：依据 PLAN-1601 后的真实 50 Hz 复采，若 `paged_set` 中段搬移、`types.annotation`、`aace_gen_parser` 或其他单点仍占 `≥5%` 且可在 `s.abc ≤ 8 MiB` 内干净消除，同案一并实施（否则严格克制，绝不为低收益改动冒 `s.abc` 膨胀风险）。
4. **双轨验证（AACE + AA2R）**：验证修改后的 AAC 源码经 AACE 编译的 `compiler-1` 与经 AA2R 恢复的 `aac_recovered` 对全部固定语料产出逐字节一致的 ABC 与诊断，且同步观测 `AA2R+rustc` 耗时同步大幅下降。

## 3. 技术栈

Spark Linux ARM64、纯 Auto 源码（`tests/aac-syntax/`、`aac/`）、`gen-next`、`m8-aace-cli`、`prepare_m7_aa2r_closure`（校验闭包一致性，不改 RACE 语义）。

## 4. 需求分析与背景调查

[专项路线 §2/§4](../design/strategy/v06-ace-performance-roadmap.md#wave2) · [PLAN-1601](./1601-aace-dense-list-and-native-inlining.md) · Phase 0 报告。

- Phase 0 数据：`AA2R+rustc` 单线程编译 81 模块 `s-project` 需 `119.43 s`（解析 `44.95 s` + 中后端 `74.48 s`）；50 Hz 画像中 `aace_gen_kinds` 独占 `14.74%` 主归属，`semantic_tree.kind` 含栈 `12.20%`，且 `typecheck.derive / matching_operator / value_wrapper / validate`、`patterns.match_source_patterns`、`core_hir.age_enclosing_handler / lower_expressions`、`binding.build_declarations / category` 位列 Top 热点。
- **关键约束**：`compiler-1/s.abc` 当前 `8,362,455 B`（距 `8 MiB = 8,388,608 B` 仅余 `26,153 B`）；以整型常量替换重复字符串字面量可同时节省常量池与调用指令，必须每步校验 `s.abc` 字节数。

## 5. 详细设计

1. **ID 一致性防漂移守卫**：整型 kind ID 必须与当前锁定 `aace_gen_kinds` 精确绑定，并提供启动/单测期自检（校验每个常量对应的 `ast_kind_name(pg, K_X) == "X"`），一旦前端语法重生成导致 ID 变化立即 fail-closed 报错，绝不静默错配。
2. **语义等价与诊断不变**：仅改变内部 AST 分类判定路径，不改变任何 AST 行号、span、诊断文本、类型推导顺序或 MIR 发射顺序，确保所有用户工程与自举 `boot-1` 产出的 ABC 100% 逐字节一致。
3. **`s.abc` 体积守门**：合入前实测 `gen-next` 产出的 `compiler-1/s.abc ≤ 8,388,608 B`（且优先争取低于改造前 `8,362,455 B`）。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| — | none | — | 无公开语言、ABC 或诊断协议变更；仅将 AAC 内部热点 AST 分类判定由字符串比较改为整型 `kind_code` 比较 | 消除 `aace_gen_kinds` 运行时字符串物化并守住 `s.abc ≤ 8 MiB` | AC-01～AC-05 |

## 6. 测试设计

| 用例 | 入口与反控 | 判定 |
|---|---|---|
| V-01 Kind ID 防漂移与语义单测 | 新增/扩展单测：验证全部 `K_*` 常量与 `ast_kind_name` 100% 一一映射，并构造漂移反例确认 fail-closed；验证 `boot-1` 与 D/M 多模块工程 ABC 与改造前 100% 逐字节一致 | 全绿，每例 `≤10 s` |
| V-02 受影响完整固定组与闭包检查 | `ace-aac-gen1-conformance`、`ace-aac-bridge`、M8 依赖隔离、`prepare_m7_aa2r_closure` 4 闭包校验（确认纯 Auto 闭包合规） | 全绿，0 回归 |
| V-03 81 模块冷编、体积与 50 Hz 复采 | Spark `cpu15-18` 实测 `compiler-1` 自编 `s-project` 耗时、`s.abc` 大小、`MN-COLL live=0` 及 50 Hz 复采 | `compiler-1/s.abc ≤ 8,388,608 B`；`boot-1` 产出与退出码 `1128033384` 一致；冷编耗时较 PLAN-1601 再降 **≥25%** 且 `aace_gen_kinds` 占比大幅消减 |

## 7. 验收标准

- **AC-01 · work**：完成 PLAN-1601 后 50 Hz 复采并实施 `kind_code` 整型分发及定点热循环优化，V-01 全部正反例通过。
- **AC-02 · work**：V-02 固定组、M8 隔离与 4 闭包检查全绿，`compiler-1/s.abc ≤ 8,388,608 B`。
- **AC-03 · work**：V-03 81 模块冷编较 PLAN-1601 再降 **≥25%**（单线程压入百秒以内），全部用户/自举产物语义与 `boot-1` 逐字节一致。
- **AC-04 · review**：独立终审，产出 `docs/reviews/plan-1602.md`（`verdict: pass`）。
- **AC-05 · merge**：合入 `master`，发布 `docs/reports/plan-1602.md`，更新路线并完成守卫清理。

## 8. 执行步骤

工作树：`/home/zpm/autostack/.wt/lang-1602/auto-lang`，分支：`plan-1602-dev`。

- [ ] T-01（work）：基于 PLAN-1601 合入后的 `master` 创建工作树并登记 `plan-artifacts/plan-1602`，基于 Phase 2 后 50 Hz 画像冻结本案热点清单。（AC-01）
- [ ] T-02（work，依赖 T-01）：引入带防漂移自检的整型 `kind_code` 常量与辅助函数，完成中端 Top 热点模块（`typecheck`/`binding`/`core_hir`/`patterns`/`desugar`）切换。（AC-01）
- [ ] T-03（work，依赖 T-02）：按复采数据实施剩余定点热循环优化并实时校核 `compiler-1/s.abc ≤ 8 MiB`。（AC-01, AC-02）
- [ ] T-04（work，依赖 T-03）：执行 V-01/V-02 完整固定组、4 闭包校验与 V-03 81 模块同机实测 + 50 Hz 复采，提交证据至 §9。（AC-02, AC-03）
- [ ] T-05（work，依赖 T-04）：验证 `Gen1 -> Gen2` 自举收敛与 `boot-1` 逐字节一致。（AC-03）
- [ ] T-06（review → merge，依赖 T-05）：独立终审（`docs/reviews/plan-1602.md`）并合入 `master`、发布 `docs/reports/plan-1602.md`、归档与守卫清理。（AC-04, AC-05）

## 9. 复审记录

- `stage: new` | `plan: PLAN-1602 r1` | `outcome: pass` | `next: work (after PLAN-1601)` | 语义基线：`master@a17b145802` + Phase 0 实测报告。已获用户正式立项与 `/goal` 授权。

## 10. 待澄清事项

无阻断待澄清事项。
