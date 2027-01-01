---
plan_id: PLAN-1576
status: drafting
feature_name: m10-controlled-generation
author: [Codex]
created_at: 2027-01-01
updated_at: 2027-01-02
plan_revision: 1
priority: P1
milestone: v0.6-M10
depends_on: [PLAN-1574, PLAN-1575]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac/aac-instantiation-and-cte, auto-ac/aac-complete-semantics]
current_step: 0
total_steps: 5
---

# [PLAN-1576] M10 · 受控生成与源码位置映射

## 0. 变更摘要

r1 · 让 Auto 辅助函数根据当前实例描述和冻结值生成一项普通函数，私有交给 1577 回检。本案没有受检产物发布权。

## 1. 目标

以文档摘要为首例，构造有明确身份、绑定目标与来源的字段求和函数。不同展开点可共享值，各自保留当前位置和名字作用域。

## 2. 架构方案

AAC 只接收核权后的有限构造请求。构造器验证形状、引用与规模，保存原始片段、生成函数和展开点。重解析后的未检查声明仍归本次请求持有。

## 3. 技术栈

Spark Linux ARM64，AAC 元数据、编译期展开、来源映射，1574 和 1575 的内部读者。仅规划 auto-lang，显式启用 AACE，保持 RACE 默认、五份手写语法和双轨兼容。

## 4. 需求分析与背景调查

[总览](../specs/overview.md) · [Design 88](../design/88-v06-amp-comptime-and-generation.md#m10) · [M10 分案与依赖](../design/strategy/v06-m9-m13-delivery-roadmap.md#m10) · [M9 语义交接](../design/42-semantic-metadata-inference-and-comptime.md#amp-m9-m10)。

[现有语义驱动](../../tests/aac-syntax/semantic_driver.at) 的 `expand_compile_time` 能重解析静态改写，`remap_span_coords` 处理位置映射。[实例展开](../../aac/semantics/instances/instances_expand.at) 的 `run_instance_pass_with_provenance` 提供来源先例。现有 [CT 规范](../specs/auto-ac/aac-instantiation-and-cte.md) 和 [语义规范](../specs/auto-ac/aac-complete-semantics.md) 尚需区分生成声明和已经检查的声明。

沿用 Design 88 §2.1 的测试定义。`Doc<T>` 取 `T=int`，从另一模块可见 pages=40、edits=2，隐藏一个非零整数。手写对照直接访问两字段。只定义测试行为和内部请求，不定新语法。

## 5. 详细设计

1. 按 Design 88 §2.3，在 [宏糖展开](../../aac/semantics/ct_expand.at#L861) 保留原调用位置。解析到内部登记的辅助函数后核权，运行参数不得在生成时求值。未登记的同名用户函数沿用原规则。在 `aac/semantics/meta/` 增加受控构造，只接受本轮获准生成的普通函数、受限的参数和局部绑定、字段访问、组合及返回。由真实 Auto 辅助函数消费 1575 描述和 1574 冻结值，按声明顺序构造对参数字段的访问。禁止任意源码拼接、导入外部代码或写入已验 AST。
2. 实例、生成函数、当前调用点与产物序号共同标识每项声明。内部绑定独立，外部引用指向明确可见的声明；拒绝重复和不完整引用。建立节点至声明片段、生成函数、原调用的来源链。重解析后逐项核当前模块和版本、UTF-8 半开字节范围、映射唯一性与覆盖率。
3. 生成权限独立于值读取和执行许可。嵌套请求承接活动栈、节点数、深度和输出字节预算。越限、撤权、取消、重解析失败或来源不全均销毁本轮私有项。成功只交未受检候选和实际读集，不得发布、写成功页或进入后端。

合入时回填 [M10 进度](../design/strategy/v06-m9-m13-delivery-roadmap.md#m10)和 Design 88 的实交边界，单列未验项。

### 规范增量

| delta_id | 操作 | 目标 | 变化与理由 | 验收 |
|---|---|---|---|---|
| SD-01 | modify | [docs/specs/auto-ac/aac-instantiation-and-cte.md](../specs/auto-ac/aac-instantiation-and-cte.md) | 从静态展开延伸到有限的私有声明，明确输入值、生成许可和累计预算 | AC-01、03 |
| SD-02 | modify | [docs/specs/auto-ac/aac-complete-semantics.md](../specs/auto-ac/aac-complete-semantics.md) | 在实例位置映射上补生成项身份与引用来源，防止名字捕获和诊断漂移 | AC-02、03 |

## 6. 测试设计

以下均未执行。T-01 在专树按[共用制备约定](../design/strategy/v06-m9-m13-delivery-roadmap.md#m9-gates)核定源版、依赖锁、前端、目标、工具及语料。每轮显式制备同源离线 SDK、CLI 和所需双模式 Gen1，绑定 `M7_C1_DIR`、`AAC1053_GEN1_DIR` 与本案绝对路径。专测拟新增于 `tests/m10/product/1576/`，`OUT` 每轮取 P 下新目录。制备和显式集成分列，新日常单例及包装含子进程与清理各 ≤10 秒。

```bash
python3 -B scripts/m8_sdk_package.py --validate-sdk "$SDK"
python3 -B tests/m10/product/1576/replay.py --cli "$CLI" --sdk "$SDK" --out "$OUT"
cargo t ace-aac-syntax ace-aac-gen1 ace-semantics ace-comptime ace-facade
python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation
```

记录输入、实际子进程、返回码、产物摘要、各阶段次数与耗时。零用例、缺观察或回退 RACE 不能通过。首败与重放分记，条件跳过单列。work 与独立 review 均核定向用例、受影响完整组及必要集成。

| 用例 | 输入、实际入口与独立判据 | 验收 |
|---|---|---|
| V-01 | 实际辅助函数接收文档实例的已授权类型描述，用独立手写对照核重解析声明。初始访问路径依次为 pages、edits，新增公开 revision=1 后末尾多一次访问，恢复后回到两项。不得读取私有字段或生成常数。实际运行归 1577。 | AC-01 |
| V-02 | 同一模块两处展开，在调用者放置同名局部变量。比较绑定目标、展开身份和每个生成节点的来源。插入中文注释后按原始字节定位，冷建与连续两次展开结果一致。 | AC-02 |
| V-03 | 分别交换两处来源、删除记录、篡改模块或截入多字节字符、重复声明、注入未许可结构及私有引用。确认样本实际变更，核构造或重解析准入拒绝，零交付。 | AC-02、03 |
| V-04 | 仅持读取或求值权限、移除生成许可、嵌套累积超限及中途取消。与刚好足额的有效请求对照，核清理和恢复。已登记入口缺权不回退普通调用，同名未登记用户函数仍按原宏糖展开。即使有效也只有私有候选，成功页和后端派发为零。 | AC-03 |

## 7. 验收标准

- AC-01 work · V-01 用真实读者生成与手写对照相同的字段访问和组合。
- AC-02 work · V-02、03 证明身份独立、引用明确、来源随当前文本更新。
- AC-03 work · V-03、04 核越界拒绝、释放和未授权发布隔离。
- AC-04 review · 停写后独立复核冻结提交、V-01～04、SD-01～02 与 AC-01～03，核对实跑、遗漏、回退和告警，定稿规范影响。
- AC-05 merge · 在最新共同候选复核 §6 适用固定组并集与集成，核周期批验是否到期，更新规范和交接记录，归档并核清理。

## 8. 执行步骤

获准实施且前置合入后，从 Spark 已提交主线建 `~/autostack/.wt/lang-1576/auto-lang` 与 `plan-1576-dev`。登记 `P=$HOME/autostack/plan-artifacts/plan-1576`、用途与在途状态，组内只读兄弟仓不建链接。主检出只做簿记。

- [ ] T-01 work · 接 1574、1575。在 `tests/m10/product/1576/` 核 1574、1575 实交值域与可见性，冻结 V-01～04 辅助函数、手写对照和可观测的私有交接点。
- [ ] T-02 work · 接 T-01。在 `aac/semantics/meta/` 和 CT 展开入口实现有限构造、权限和累计预算。先核 V-01、04。
- [ ] T-03 work · 接 T-02。在 `tests/aac-syntax/semantic_driver.at` 接重解析与来源校验，同步 Gen1 模块登记。完成 replay.py，走 V-01～04 和 §6，向 1577 交候选与拒绝边界。
- [ ] T-04 review · 接 T-03。独立重放 §6，按 AC-04 记录结论和复现依据。修复回原树，重核受影响项。
- [ ] T-05 merge · 接 T-04。按 AC-05 复验、合入、沉淀、归档，核材料去向和专树守卫后清理。

## 9. 复审记录

2027-01-01 · `stage: new` · PLAN-1576 r1 · `outcome: pass`（规划）。以 `abb849267f` 的 Design 86 §2.2～3 与 Design 88 §1～2 为起点。用户已确认规划方向，尚未实施或验收。`next: work` 待 r1 获准并核 §8 前置交件。

2027-01-02 · 用户确认 M9 收官与 M10 分案，PLAN-1576 r1 按 `9fcbd43757` 的 §5～8 实施。`next: work` 待 1574、1575 合入并核实交件。当前未开工。

## 10. 待澄清事项

T-01 由本案在 `aac/semantics/ct_expand.at`、`aac/semantics/meta/` 和离线 SDK 核定可导入的辅助函数、声明身份、签名和过渡代的解析路径，确保同名普通调用及拒绝路径可区分。对照 1577 的负例确认有限构造所需的普通函数片段。回检专用故障输入从私有交接边界送入，禁止为测试扩大产品生成权限。
