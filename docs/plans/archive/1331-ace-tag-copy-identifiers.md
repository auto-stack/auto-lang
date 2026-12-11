---
plan_id: PLAN-1331
status: archived
feature_name: ace-tag-copy-identifiers
author: []
created_at: 2026-12-10
updated_at: 2026-12-11
plan_revision: 2
supersedes_spec_components: [docs/specs/ace-migration/m2-aggregates.md]
new_spec_components: []
touched_goals: []
affects: [ace-migration]
current_step: 5
total_steps: 5
---

# [PLAN-1331] ACE 解除 tag 与 copy 的标识符保留

## 0. 变更摘要

承接 AutoPub PLAN-006 A2/A6。`tag` 可作普通标识符是已裁定行为。`tag Name { … }` 退役并给出 `enum` 迁移诊断，`copy` 解除保留。连带核查内容为局部绑定失败时诊断定位错误。

## 1. 目标

让 ACE 普通 Auto 与项目源码中合法的 `tag` 和获准的 `copy` 能出现在正常标识符位置。明确旧枚举声明别名的兼容策略，确保 AGE 和另外的现行源码面按各自契约解析。

## 2. 架构方案

沿现有语法表和 CST 投影调整标识符准入及声明入口，在正式执行链对照语法、绑定、lowering 和结果。诊断在语法恢复阶段定位到实际违规位置。按受影响 profile 验证 grammar identity。

## 3. 技术栈

Rust、`grammars/*.at`、ACE CST/语法 profile、ACE AV、普通项目执行入口。

## 4. 需求分析与背景调查

- 需求来源为 [AutoPub PLAN-006 报告](D:/autostack/plan-artifacts/plan-006/ACE引擎语法问题报告.md) §3、§7，背景见 [全局总览](../../specs/overview.md)、[M2 聚合规范](../../specs/ace-migration/m2-aggregates.md) L-12/L-13、[PLAN-962](962-ace-m2-aggregates.md) 相关声明设计。
- `grammars/auto-source.at` 中 `tag-item` 与 enum 声明共享 AST 投影，`union-item` 独立。AGE 的 `for tag`、`button tag`、`.tag`、参数和配置键已有特定位置准入。当前基线采样找到两处真实跟踪 `tag Name { … }` 源码夹具，见 `crates/core/tests/fixtures/aggregates_962/v08_union_tag_branch.at` 与 `crates/auto-lang/test/a2p/02_types/005_tag/tag.at`，T-01 续查生成器、文档和消费仓。
- 当前搜索中 `r-copy` 在三张 grammar 中预留，在 `auto-source.at` 的 AGE 名位置已可匹配，尚未找到消费它作为所有权运算的生产式。复制语义由 Copy 类型分类与 `.clone()` 等通道承担。T-01 针对支持 profile 复核此结论。
- AutoPub 的现有 Windows 探针在双模块最小样例中，`let tag` 与 `let copy` 都以 `expected local name` 拒绝。以 `tag Mark { Hit(int); Miss(int) }`、`enum Mark { Hit(int); Miss(int) }` 分别替换，项目门均接受。本次未在当前 master 重编译。较大函数中错误漂到 `else if` 或较早的 `var content` 是报告观察，未独立复现。
- 用户已批准实施并裁定两词解除保留，旧声明退役。

## 5. 详细设计

1. `tag` 在普通 Auto 语法中的局部、形参、成员与其他普通标识符位置都应合法。普通 Auto 源码及包面用 `enum Name { … }` 作为正式声明拼法，遇见旧 `tag Name { … }` 给出原位迁移提示。若发现消费者依赖旧拼法，按所处仓库记录或执行 `enum` 迁移。旧测试面与 AGE 其他语法由 T-01 核对。
2. 释放 `copy` 为普通 Auto 标识符。现有 Copy 类型分类、方法、显式移动及借用诊断按原规则验证。
3. 覆盖报告的 `else if` 和提前出现的 `var content []PubBlock = []` 正控。若现存错位单因新接受的合法名字消失，同时用真正非法的绑定验证位置。若同源的语法恢复错误仍可复现，修正跨度。范围扩大到通用恢复机制时，由 work 写出独立复现与影响边界。

### 规范增量

- **SD-01** [m2-aggregates.md](../../specs/ace-migration/m2-aggregates.md) L-13，`tag` 标识符及声明兼容策略。AC-01/03。
- **SD-02** 可用标识符及所有权语义的规范位置由 T-01 确定，`copy` 标识符准入和原所有权语义对照。AC-02。
- **SD-03** 若确有持久诊断合同新增，以实际修改的语法诊断规范记原 token 与原模块跨度。AC-04。

## 6. 测试设计

- V-01，经 ACE 单源与普通项目入口执行 `let tag = 7`、`var copy = 5`、形参、字段、引用和同名作用域。函数或报告返回值断言实际计算结果，另测其他仍保留的关键字被拒。
- V-02，实际枚举 payload 及 `is` 分支返回不同值，`union` 同类正控，旧 `tag Name` 按最终裁定判断接受或具名迁移诊断。ACE 冻结 profile 的 grammar id 若发生改变，单列预期变化及基线差异，避免把所有指纹更新当成同一改动。
- V-03，AGE 真实模板和已有 probe 的循环、成员、参数和配置键继续通过。真实坏源错误落到坏 token 或声明，完整函数里的合法列表初始化和 `else if` 对照通过。
- Work 从 `crates/core/tests/cases/plan981_grammar_scope.rs`、Plan 962 fixtures 及项目 API 一起验证。冻结固定组拟为 `cargo t ace-syntax ace-source ace-facade`，若共享 AST 或 verifier/lowering 产生语义 delta，则依据实际 diff 补 `ace-semantics ace-lowering ace-av` 或相应消费者组。截至本轮，§9 已消费两项项目入口回归、语法与 AGE 定向回归以及聚合枚举/union 执行见证。冻结固定组并集留待审查和合入。

## 7. 验收标准

- **AC-01** 普通 ACE 中 `tag` 在标识符位置可绑定，相关用例经入口执行。V-01。
- **AC-02** `copy` 作为普通标识符，验证标识符和所有权对照。V-01。
- **AC-03** `tag Name` 在原位给出改用 `enum` 的迁移诊断，`enum`、`union`、AGE 现行行为通过。V-02/V-03。
- **AC-04** 完整模板形状中 `else if` 与有初始化的列表声明不会被错误定罪，真正语法错误指向写错位置。V-03。
- **AC-05** 独立复审验收、兼容范围、grammar identity 和规范增量，提交后通过固定组门。

## 8. 执行步骤

- [x] T-01 work，查 `grammars/auto-source.at`、`auto-core.at`、`auto-scalar.at` 与 `crates/core/src/source/cst/` 的 token/规则投影及各 profile 使用。冻结兼容样例与写入范围，AC-01/02/03。
- [x] T-02 work，按裁定调整两词、迁移提示及语法正负控。依赖 T-01，AC-01/02/03。
- [x] T-03 work，按模板最小复现核对录入错误 span，补普通包和 AGE 消费者检查。依赖 T-02，AC-03/04。
- [x] T-04 review，独立检查 acceptance、诊断和 grammar identity，核规范增量。依赖 T-03，AC-05。
- [x] T-05 merge，记录固定门实测结果，按用户裁定合入、沉淀规范并完成归档清理。依赖 T-04，AC-05。

worktree `C:/Users/zhaop/.codex/worktrees/lang-1331/auto-lang`。实施后将证据放 `D:/autostack/plan-artifacts/plan-1331/` 并登记。

## 9. 复审记录

`stage: work | PLAN-1331 | r2 | outcome: pass | next: review`。实现提交 `ff08c91a55`、`f0e49e3331`，基面 `380cab507b`。去掉三张语法里的保留 token，旧声明在声明位以普通标识 token 匹配并具名拒绝。修改前后的同编译器散列对照为 22/22 变化，原冻结表与基面实算一致。原位跨度断言精确切出 `tag`。AV 聚合夹具把旧别名迁到 `enum`，保留 union 与 payload 分支 oracle。

| 定向范围 | 执行与结果 | 构建 | 发现／运行／清理 |
| --- | --- | --- | --- |
| `nextest -p auto-lang-ace-host --test p984_embed -E test(p1331_)` 初次 | 2 通过，4 未选 | 118 s | 运行 0.137 s；发现及清理独立时间未观测 |
| `ace-core/conformance` 981 语法身份与 111 AGE 名绑定 | 首次 5 例 2 通过、3 个新散列预期差；同编译器重算前后值后 7 通过，1172 未选 | 重算后重放构建 11.24 s | 运行 2.267 s；发现及清理独立时间未观测 |
| 冻结提交 `p984_embed` 两例与 AV `v08_union_tag_branch_family` | 3 通过，2216 未选 | 66 s | 运行 0.411 s；发现及清理独立时间未观测 |

初批两例在第一提交分别耗时 0.176 s（迁移诊断）和 0.263 s（标识符与模板式函数执行）。Cargo 警告来自未改的基线项目文件。固定组统一验证按测试占用门另排。

`stage: work | PLAN-1331 | r2 | outcome: in progress`。用户批准实施。两词均解除保留，退役旧声明并提示 enum。 工作树采用 Codex 分组路径，AutoLang 基面 `380cab507b`。

`stage: new | PLAN-1331 | r1 | outcome: blocked | next: user（确认 §10 与实施）→ work（T-01）`。初查证据见 §4。


`stage: review | PLAN-1331 | r2 | outcome: needs_fix → work replay pass`。独立构造负控发现合法的 `var content []int = []` 会被错误恢复抢作首诊断。修复让恢复游走处理此类型/初值及合法 `else if` 形式，仍在关键字 `if` 处返回原有的保留字错误。首次修复用例已指向正确位置，继续修正用例以核对原诊断码。提交 `f0e49e3331` 前定向回放 3/3（4 未选），按用例顺序 0.090/0.090/0.152 s，构建 13.40 s，执行 0.243 s。


`stage: review | r2 | review_scope: final | outcome: pass | next: merge（固定组与合入）`。冻结实现 `f0e49e3331`。项目入口、旧声明诊断、非法局部名三例复跑通过，其他验证见 §9。 [复审记录](../../reviews/1331-ace-tag-copy-identifiers-review.md)。


`stage: merge | r2 | outcome: gate queued`。共同候选本轮已准备到 `c8b4eb447f`，按仓库规则等待同机其他构建和测试离开后运行 8 个固定组、7 个调用的 Windows 合入门。已验证的候选与复审的 `crates/`、`grammars/` 树逐字节一致。队列日志 `D:/autostack/plan-artifacts/plan-1330/merge-gate-queue.log`。合入、归档和清理尚待门禁结果。

`stage: merge | r2 | outcome: needs_fix`。`9f6d6f2c5f` 的固定组合门中，`ace-av::conformance$aggregates_t01_probe::tag_union_and_take_execute` 命中 `source.legacy-tag-declaration`。该用例的枚举声明迁移遗漏。进一步扫描可执行 `.at`、`.ad` 与 Rust 内嵌源码，查到同类 AV 普通入口探针、Native 聚合 conformance、Python parity 与其两份镜像源。六处按批准的语法迁移，保留断言与预期输出，旧声明诊断负控保留原输入。范围外门禁失败和无终态记录见 [PLAN-1330 §9](1330-ace-multimodule-script-host.md#9-复审记录)。

`stage: review | r2 | review_scope: final | outcome: pass | next: merge`。修复 `18c3e5776a`，同一夹具内容已纳入共同候选 `78c9e929b6`。本轮复审 8 个既有定向用例通过，并核 AV 普通入口观测返回 42。已验证的修复与原 r2 的语言、诊断及规范增量一致。合入前以更新后的候选复跑固定门，纳入迁移触及的 `ace-native`、`ace-a2x` 消费者组。 [定向复审记录](../../reviews/1331-ace-tag-copy-identifiers-review.md#固定门发现后的定向复审)

2026-12-11 冻结合入裁定。用户确认只修本次引入的失败并直接合并。唯一确认项为旧 `tag` 夹具，已迁到 `enum` 并定向复验。本次接受已记录的固定门失败、无终态和待复跑范围，固定门原结果保持 `gate_passed=false`。AutoLang 从 `7c679d2051` 快进至补丁等价的候选 `fcd29324f1`。语法与诊断提交 `0e07e0c7a6`、`e50a447de6`，夹具修复 `fcd29324f1`。本次直接合入未执行到期批量回归。 [交付记录](../../reports/1330-1331-autopub-ace-delivery.md)

`lang-1331` 的两个工作树均经 `wt-guard.ps1` 核验后移除。`git cherry master` 确认独立工作分支的四个补丁都已等价交付，分支已退役。临时材料已折叠至本节和复审记录。首轮清理因执行策略受阻，用户随后明确授权删除。重新核验路径、归属和 reparse point 后，PowerShell `Remove-Item -LiteralPath ... -Recurse` 退出 0，确认 `D:/autostack/plan-artifacts/plan-1331` 已移除。清理前登记 28,077 个文件、16,061,812,498 逻辑字节。T-05 已完成。

## 10. 待澄清事项

用户已裁定退役 `tag Name { … }` 并给出 `enum` 迁移提示，`tag` 与 `copy` 均解除保留。
