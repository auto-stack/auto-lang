---
plan_id: PLAN-1132
status: drafting
feature_name: "AV Unicode 文本扫描性能"
author: [Codex]
created_at: 2026-11-24
updated_at: 2026-11-24
plan_revision: 1
current_step: 0
total_steps: 5
depends_on: [PLAN-774, PLAN-1124]
supersedes_spec_components: [docs/specs/auto-av/project.md, docs/specs/ace-migration/m2-stdlib-data.md]
new_spec_components: []
touched_goals: [GOAL-002]
affects: [auto-av, stdlib]
---

# [PLAN-1132] AV Unicode 文本扫描性能

## 0. 变更摘要

2026-11-24 起草。承接 `D-1124-AV-TEXT-01`，优化 AV 按 Unicode 标量索引及标量范围投影的重复扫描。

## 1. 目标

从普通 AV 程序逐标量遍历长 UTF-8 文本，包括按索引读字符和在同一文本上反复读取短切片。目标是在 131,071 标量及相邻规模上观测到接近线性的总扫描成本，覆盖 ASCII、中文、emoji 与组合标记。保持现行 Unicode 标量索引、半开区间、越界错误、借用与释放合同。

## 2. 架构方案

顺着 `StrView`、存储所有者与 AV 执行路径，先量化 UTF-8 校验、UTF-8 边界定位、字节物化和分配。复用现有存储及视图身份。T-01 比较随文本存储复用的边界索引和可复用遍历状态，优先采用能同时改善 `char_at` 与范围投影真实入口、并符合资源规则的最小方案。若引入索引或缓存，其分配和生命周期归文本或既有执行实例，保留加载、失效、同会话复用和收尾的可观察证据。

## 3. 技术栈

`experimental/ace/crates/av-core/src/{owned_text,av,json_value}.rs`、`experimental/ace/crates/av/tests/cases/{owned_text_incremental,plan1124_json_csv}.rs`、普通 AV 字符串语料、固定组 `ace-av`、`case-av-language-parity`、`ace-stdlib`。

实施树为 `D:/autostack/.wt/lang-1132/auto-lang`，分支 `plan-1132-dev`。

## 4. 需求分析与背景调查

取材基线 `816585732`。现行背景见 [总览](../specs/overview.md)、[AV 模块](../specs/auto-av/project.md)、[标准库数据合同](../specs/ace-migration/m2-stdlib-data.md) 和 [1124 归档](archive/1124-av-stdlib-json-and-csv.md)。`owned_text.rs` 的 `char_at` 和 `scalar_range_to_bytes` 每次经 `scalars` 调用 `from_utf8` 并收集 `Vec<char>`。`av.rs` 的字符访问与范围投影、`json_value.rs` 的值读取均有实际调用。只把 `collect()` 改成每次从头迭代，连续按索引访问依然有平方级遍历，验收看真实读路径及规模曲线。

用户授权创建本计划草案，范围为 auto-lang 的 AV 文本运行时和对应验证。原字符串语言语义、JSON/CSV 公开限额及其他后端合同沿现行规定。

## 5. 详细设计

- T-01 对现行路径做有界测量，分开准备、首次访问和重复扫描。覆盖字面量或拥有字符串起点、其子视图及 JSON 入口实际调用。对选中方案记录存储身份、有效期、预算计费及借用解除时机，包含输入替换、失败和取消。
- T-02 按 §6 语义落地并验证实际 AV 执行入口。观察同内容不同所有者、输入改动和嵌套子视图；保留 UTF-8 标量边界和既有诊断。索引准备或缓存填充须受现有资源约束。把多余的全串复制与反复定位一并列入计量归因。
- T-03 以同构输入测 32,768、65,536、131,071 标量，分别记录字节数、输出校验、准备/首次/扫描墙钟，以及能可靠获取的扫描或分配计数。用确定性计数或同机多次规模比区分平方级与近线性，墙钟单列并保留前后对照。阈值和取样在 T-01 按测量方法冻结，保持现有运行时默认预算；长规模验收显式设置自身固定测试预算并记录。

### 规范增量

| delta_id | 方式 | 目标 | 规则变化与理由 | 验收 |
| --- | --- | --- | --- | --- |
| SD-01 | modify | `docs/specs/auto-av/project.md` | 登记 AV 标量读取与范围投影的实测复杂度、适用输入和资源归属 | AC-01、AC-02 |
| SD-02 | modify | `docs/specs/ace-migration/m2-stdlib-data.md` | 记录 JSON/CSV 对 AV 文本路径的实际复验与输入预算口径 | AC-02 |

## 6. 测试设计

| 用例 | 任务 | 实际入口与输入 | 独立预期 |
| --- | --- | --- | --- |
| V-01 | T-02 / AC-01 | AV 执行 ASCII 及 `A中😀e` 后接组合重音的文本，读首末标量、嵌套/空/末端切片、负索引、反向和越界区间 | `中`、`😀`、`e` 及组合标记分别按标量读取；`[1,3)` 投影为 `中😀` 的完整 UTF-8；空范围为空，非法索引保持既有 `StrIndex` 结果 |
| V-02 | T-02 / AC-01 | 父字符串和两个子视图同存、输入换代、最后所有者释放及已有故障通路 | 同源区间映射正确；新输入不会读取旧边界；释放与失败按现有账本对齐，重试可正常访问 |
| V-03 | T-03 / AC-02 | Windows AV 实际运行逐索引扫描和相邻短区间扫描，观察 §5 三档 ASCII 与等标量数多字节输入 | 标量和区间结果、字节数及校验和正确；规模翻倍时总工作量接近线性，观察点能区分每次重扫整串的旧实现 |
| V-04 | T-03 / AC-02 | 重放 `plan1124_json_csv` 受影响用例，覆盖 UTF-8、格式化、预算边界和失败后续用 | 原 JSON/CSV 结果和预算诊断保持，性能数据与普通语义测试分别记录 |

普通冻结并集 `cargo t ace-av ace-stdlib case-av-language-parity`；共享层改动按真实消费者追加受影响组。正式规模测量使用 `::performance::` 的定向用例及其串行配置独立执行，普通组按仓规排除，完整 `ace-perf` suite 仍按其显式入口安排。报告同一配置的预热、执行、资源峰值、原红与未跑项。拟验项目均未执行。

## 7. 验收标准

- [ ] AC-01 · owner_stage=`work`。V-01/V-02 验证字节、标量及视图的行为，并核生命周期与预算。
- [ ] AC-02 · owner_stage=`work`。V-03 到达 131,071 标量，前后规模记录支持近线性结论，V-04 保留真实 JSON/CSV 行为。
- [ ] AC-03 · owner_stage=`review`。独立复查实际索引/扫描路径和资源持有，重放选中的正确性反例与关键规模对照，核定规范增量。
- [ ] AC-04 · owner_stage=`merge`。冻结定向规模证据及审定普通组结果，按现行规范沉淀并归档。

## 8. 执行步骤

当前 harness 有 TODO 工具时，实施前登记下列任务 ID。首个可执行任务为 T-01，依赖计划均已归档。

- [ ] T-01 实测热点并选定优化路径
  - owner_stage=`work`。用 `owned_text.rs`、`av.rs` 和 1124 数据路径定位重复工作，记录 AV 真实入口和规模观测方法，给出选中方案及预算和释放边界；对应 AC-01/02。
- [ ] T-02 交付标量访问与范围定位优化
  - owner_stage=`work`。沿 T-01 确定的路径落地，验证 V-01/V-02 并重放 `owned_text_incremental`；对应 AC-01、SD-01。
- [ ] T-03 验证长文本与数据消费者
  - owner_stage=`work`。登记具名规模用例，复测 V-03、V-04，保留实现前后对照和可复查的测量条件；对应 AC-02、SD-01/02。
- [ ] T-04 独立复审
  - owner_stage=`review`。独立复算工作量与代表规模记录，检查资源路径、失败恢复和规范差异；对应 AC-03。
- [ ] T-05 冻结验证与归档
  - owner_stage=`merge`。核 §6 普通组和定向规模证据的源身份，回写规范，合入并清理实施树与材料；对应 AC-04。

## 9. 复审记录

2026-11-24 · `stage: new` · `PLAN-1132 r1` · `outcome: pass` · `next: work / T-01`。当前为实施前草案，T-01～T-05、AC-01～AC-04 均未执行。

## 10. 待澄清事项

优化结构及量化口径由 T-01 根据实测选择。若可行方案需要新增公共操作、修改现有预算或改变共享类型布局，记录差异及下游影响供该项实施决策。
