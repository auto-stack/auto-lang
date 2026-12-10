---
plan_id: PLAN-1331
status: drafting
feature_name: ace-tag-copy-identifiers
author: []
created_at: 2026-12-10
updated_at: 2026-12-10
plan_revision: 1
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [ace-migration]
current_step: 0
total_steps: 5
---

# [PLAN-1331] ACE 解除 tag 与 copy 的标识符保留

## 0. 变更摘要

承接 AutoPub PLAN-006 A2/A6。`tag` 可作普通标识符是已裁定行为。`tag Name { … }` 的兼容处置与 `copy` 解除保留在本计划提出，待确认。连带核查内容为局部绑定失败时诊断定位错误。

## 1. 目标

让 ACE 普通 Auto 与项目源码中合法的 `tag` 和获准的 `copy` 能出现在正常标识符位置。明确旧枚举声明别名的兼容策略，确保 AGE 和另外的现行源码面按各自契约解析。

## 2. 架构方案

沿现有语法表和 CST 投影调整标识符准入及声明入口，在正式执行链对照语法、绑定、lowering 和结果。诊断在语法恢复阶段定位到实际违规位置。按受影响 profile 验证 grammar identity。

## 3. 技术栈

Rust、`grammars/*.at`、ACE CST/语法 profile、ACE AV、普通项目执行入口。

## 4. 需求分析与背景调查

- 需求来源为 [AutoPub PLAN-006 报告](D:/autostack/plan-artifacts/plan-006/ACE引擎语法问题报告.md) §3、§7，背景见 [全局总览](../specs/overview.md)、[M2 聚合规范](../specs/ace-migration/m2-aggregates.md) L-12/L-13、[PLAN-962](archive/962-ace-m2-aggregates.md) 相关声明设计。
- `grammars/auto-source.at` 中 `tag-item` 与 enum 声明共享 AST 投影，`union-item` 独立。AGE 的 `for tag`、`button tag`、`.tag`、参数和配置键已有特定位置准入。当前基线采样找到两处真实跟踪 `tag Name { … }` 源码夹具，见 `crates/core/tests/fixtures/aggregates_962/v08_union_tag_branch.at` 与 `crates/auto-lang/test/a2p/02_types/005_tag/tag.at`，T-01 续查生成器、文档和消费仓。
- 当前搜索中 `r-copy` 在三张 grammar 中预留，在 `auto-source.at` 的 AGE 名位置已可匹配，尚未找到消费它作为所有权运算的生产式。复制语义由 Copy 类型分类与 `.clone()` 等通道承担。T-01 针对支持 profile 复核此结论。
- AutoPub 的现有 Windows 探针在双模块最小样例中，`let tag` 与 `let copy` 都以 `expected local name` 拒绝。以 `tag Mark { Hit(int); Miss(int) }`、`enum Mark { Hit(int); Miss(int) }` 分别替换，项目门均接受。本次未在当前 master 重编译。较大函数中错误漂到 `else if` 或较早的 `var content` 是报告观察，未独立复现。
- 用户已裁定释放 `tag`，对别名与 `copy` 的实施选择见 §10。按 AutoLang L1 流程，实施前需确认合同。

## 5. 详细设计

1. `tag` 在普通 Auto 语法中的局部、形参、成员与其他普通标识符位置都应合法。提议普通 Auto 源码及包面用 `enum Name { … }` 作为正式声明拼法，遇见旧 `tag Name { … }` 给出原位迁移提示。若发现当前受支持的外部消费者依赖旧拼法，提交已验证的迁移清单和影响，再决定当次移除或仅在声明位接受。旧测试面与 AGE 各自的历史合同由 T-01 列明。
2. 提议释放 `copy` 为普通 Auto 标识符。若找到正式语法角色，只在该位置保留上下文义。现有 Copy 类型分类、方法、显式移动及借用诊断按原规则验证。
3. 覆盖报告的 `else if` 和提前出现的 `var content []PubBlock = []` 正控。若现存错位单因新接受的合法名字消失，同时用真正非法的绑定验证位置。若同源的语法恢复错误仍可复现，修正跨度。范围扩大到通用恢复机制时，由 work 写出独立复现与影响边界。

### 规范增量

- **SD-01** [m2-aggregates.md](../specs/ace-migration/m2-aggregates.md) L-13，`tag` 标识符及声明兼容策略。AC-01/03。
- **SD-02** 可用标识符及所有权语义的规范位置由 T-01 确定，`copy` 标识符准入和原所有权语义对照。AC-02。
- **SD-03** 若确有持久诊断合同新增，以实际修改的语法诊断规范记原 token 与原模块跨度。AC-04。

## 6. 测试设计

- V-01，经 ACE 单源与普通项目入口执行 `let tag = 7`、`var copy = 5`、形参、字段、引用和同名作用域。函数或报告返回值断言实际计算结果，另测其他仍保留的关键字被拒。
- V-02，实际枚举 payload 及 `is` 分支返回不同值，`union` 同类正控，旧 `tag Name` 按最终裁定判断接受或具名迁移诊断。ACE 冻结 profile 的 grammar id 若发生改变，单列预期变化及基线差异，避免把所有指纹更新当成同一改动。
- V-03，AGE 真实模板和已有 probe 的循环、成员、参数和配置键继续通过。真实坏源错误落到坏 token 或声明，完整函数里的合法列表初始化和 `else if` 对照通过。
- Work 从 `crates/core/tests/cases/plan981_grammar_scope.rs`、Plan 962 fixtures 及项目 API 一起验证。冻结固定组拟为 `cargo t ace-syntax ace-source ace-facade`，若共享 AST 或 verifier/lowering 产生语义 delta，则依据实际 diff 补 `ace-semantics ace-lowering ace-av` 或相应消费者组。新增验收均未执行。

## 7. 验收标准

- **AC-01** 普通 ACE 中 `tag` 在标识符位置可绑定，相关用例经入口执行。V-01。
- **AC-02** 按最终裁定处理 `copy`，验证标识符和所有权对照。V-01。
- **AC-03** `tag Name` 有最终裁定对应的接受或原位迁移诊断，`enum`、`union`、AGE 现行行为通过。V-02/V-03。
- **AC-04** 完整模板形状中 `else if` 与有初始化的列表声明不会被错误定罪，真正语法错误指向写错位置。V-03。
- **AC-05** 独立复审验收、兼容范围、grammar identity 和规范增量，提交后通过固定组门。

## 8. 执行步骤

- [ ] T-01 work，查 `grammars/auto-source.at`、`auto-core.at`、`auto-scalar.at` 与 `crates/core/src/source/cst/` 的 token/规则投影及各 profile 使用。冻结兼容样例与写入范围，AC-01/02/03。
- [ ] T-02 work，按裁定调整两词、迁移提示及语法正负控。依赖 T-01，AC-01/02/03。
- [ ] T-03 work，按模板最小复现核对录入错误 span，补普通包和 AGE 消费者检查。依赖 T-02，AC-03/04。
- [ ] T-04 review，独立检查 acceptance、诊断和 grammar identity，核规范增量。依赖 T-03，AC-05。
- [ ] T-05 merge，冻结运行并集，合入、沉淀规范并归档清理。依赖 T-04，AC-05。

worktree `D:/autostack/.wt/lang-1331/auto-lang`。实施后将证据放 `D:/autostack/plan-artifacts/plan-1331/` 并登记。

## 9. 复审记录

`stage: new | PLAN-1331 | r1 | outcome: blocked | next: user（确认 §10 与实施）→ work（T-01）`。初查证据见 §4。

## 10. 待澄清事项

1. 建议普通 Auto 退役 `tag Name { … }` 别名并提示迁移到 `enum`。若需要过渡，可以只在声明位置接受旧拼法，仍释放普通标识符。由用户裁定。
2. 建议 `copy` 取消保留，只在查实仍有语法用途的上下文内保留。由用户裁定。
