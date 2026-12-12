---
plan_id: PLAN-1004
status: drafting
feature_name: auto-plan 的计划模板与现行契约 Spec
author: [Codex, ZCode]
created_at: 2026-11-11
updated_at: 2026-12-12
plan_revision: 2
current_step: 0
total_steps: 5
supersedes_spec_components: [docs/specs/README.md]
new_spec_components: []
touched_goals: []
---

# PLAN-1004 · 让 auto-plan 按实际交付更新 Specs

## 0. 变更摘要

将已商定的文档分工写入 auto-lang 的 Specs 规约、设计文档和取号脚本骨架：Spec 按实际契约影响修订，单计划的结果归 Plan，路线由 Design 承接。r2（2026-12-12）按现状收窄：四技能的对应规则已由 auto-ai 的 auto-plan 技能包交付，本计划不再修改技能，只核对其与本仓规约一致，并把过时的来源描述改为 auto-ai。

## 1. 目标

让使用者在模块 Spec 查到当前能依赖的行为、适用条件和失败边界。路线会话维护版本范围、次序与下一步；长期 Design 按功能主题更新，保存已批准设计、约束和取舍。单计划的执行、测试结果、完成报告进入该 Plan。跨计划里程碑可以单独报告。

## 2. 架构方案

沿用现有 Plan 状态、§0–10、SD/AC/T 编号和影响字段。新建时同时定位设计依据与已交付基线，执行时修正拟议增量，复审核实际契约，合并时落经复审的增量。路线可复用已有 Design；普通局部修复可直接从现行契约开始。

## 3. 技术栈

Markdown、YAML frontmatter、Bash 计划骨架（`scripts/new-plan.sh`）。六类知识视图仍由应用派生。此变更限于撰写与交接规则。

## 4. 需求分析与背景调查

- 文档分工已由用户确认（2026-11-11）；r2 的收窄与执行经用户确认（2026-12-12）。现有归档计划、全库文档重写及应用后端均不在修改范围。
- **四技能现状（r2 核对）**：auto-musk 于 2026-12-10 提交 `1ab31bb` 删除 `.agents/skills/auto-plan-*`，改为消费 auto-ai 仓的技能包（auto-ai `b6417a8`，`.agents/skills/auto-plan-{new,work,review,merge,regress,design,goal}`）。该包已含本计划要写进技能的规则：
  - new §5 表：`### 规范增量` 下以稳定 `SD-*` 记录每项已交付契约变化（源路径、前后行为、关联 `AC-*`），无契约变化须记原因；Design/Roadmap 状态更新单列，不要求合成 Spec 增量。
  - review 第 5 步：逐项核 `SD-*`，或确认无已交付契约变化；定稿 `supersedes_spec_components` / `new_spec_components` / `touched_goals`。
  - merge 第 2 步：只把必要改动落到 canonical 现行行为章节或既有模块 Spec；已正确的契约或已复审的无影响结论不制造文档编辑。
- **链接现状（r2 核对）**：`auto-lang/.agents/skills/auto-plan-*`（5 个）、`~/.agents/skills`、`~/.claude/skills` 均为指向 `D:/autostack/auto-ai/.agents/skills/` 的符号链接；`~/.zcode/skills` 经 `~/.claude/skills` 两跳解析，四个技能内容哈希与 auto-ai 源一致。各 worktree 内不放链接（Worktree 红线）。
- **auto-lang 侧未交付（r2 核对）**：
  - `docs/specs/README.md` §4 仍要求 merge 时按 `affects` 回写每个模块的 `overview.md`、目标推进时更新 `goals.md`；§5 写“技能为 auto-os 仓书写”并保留 `.worktrees/plan-<NNN>-dev`；均自 2026-10-31 未改。
  - `docs/design/autoplan-spec-ledger.md` §4 同样写“为 auto-os 仓书写”；`AGENTS.md` 范式段同。
  - `scripts/new-plan.sh` 骨架无编号章节、无 `### 规范增量` 与 SD 表，§4 只提示“从 overview.md 与相关 module spec 取材”（最后修改 2026-09-03）。无解析器依赖骨架标题文字。
  - `.agents/skills.json` 仍指向 `D:/autostack/auto-musk/.agents/skills`（该路径已无 auto-plan 技能）。
- 实施树 `D:/autostack/.wt/lang-1004/auto-lang`（`plan-1004-dev`），基线见 §9。r1 所写的 `lang-1004/auto-lang` + auto-musk 兄弟树不再使用。

## 5. 详细设计

### 以后填写计划的方式

| 位置 | 作者要回答的问题 | 成文位置 |
|---|---|---|
| §4 背景 | 这项工作承接哪条路线或已接受设计？调用方今天能依赖什么？ | 引用路线／Design 的相关章节和已有模块 Spec；缺 Spec 时记明并核源码、测试与调用者 |
| §5 详细设计 | 哪项既有设计判断要改？哪项调用方可观察的行为会变？ | 优先修订对应 Design 章节。SD 行只描述拟交付契约的前后变化、适用范围与关联 AC |
| §6、§7 验证与验收 | 哪个入口和断言能区分旧行为与新行为？ | 测试代码承载实例，Plan 绑定验收。长期测试策略归专题设计，必要时从 Spec 引用代表性测试 |
| §9 复审与收尾 | 实际交付哪些规则？哪些只是裁定、研究或测量？路线还有哪项工作？ | 已交付规则按主题更新 Spec；本次结果、数字、限制与来源归入 Plan，路线跟踪页承接下一步 |

复核到已有行为但缺文档时，可以引用当前代码、测试和调用方补写 Spec。混合计划按每项交付分别判断。纯研究、内部重构或验证经核实确无契约变化时，在 §5 说明原因，影响路径允许为空。研究同时交付新工具或接口时仍需核其使用契约。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | docs/specs/README.md §4、§5、§6 | 从“merge 按 `affects` 回写模块 overview / 推进 goals”与“六段账本映射”，改为“按实际契约影响修订已有主题或记录无影响”；§5 的技能来源由 auto-os 改为 auto-ai 包并保留本仓路径映射 | 支持按读者问题维护 Spec；与实际生效的技能一致 | AC-01、AC-02、AC-03 |
| SD-02 | modify | docs/design/autoplan-spec-ledger.md §4 | 技能来源描述由“为 auto-os 仓书写”改为 auto-ai 技能包 | 同上 | AC-01、AC-03 |

本 Plan 改变的是文档工作流程，不新建业务 Spec。`AGENTS.md` 范式段的同一句来源描述随 SD-01 同步修改。旧设计卡、ADR、研究页和索引可继续被引用，大规模迁移另议。

## 6. 测试设计

按新口径对已归档计划做的纸面复演，供审阅和 T-03 实测对照。

| 案例 | 应可读到的文字或收尾结论 | 核对来源 |
|---|---|---|
| 1332 · 已交付的契约变化 | **Spec**：两份 http-client 规范写明同步 Bearer 边界的现行行为。**Plan**：绑定提交、门禁结果与产品 CLI 验收留在 1332 §9，不复制进 Spec。`supersedes_spec_components` 列出两份规范路径。 | [发射规范](../specs/auto-lang/trans/design/http-client-lowering.md)、[运行时规范](../specs/a2r-std/design/http-client-runtime.md)、[1332 归档](archive/1332-synchronous-bearer-runtime-boundary.md) |
| 1328 · 无规范增量 | **Plan §5/§9**：说明本计划不改变调用方可依赖的契约，`supersedes_spec_components` 为空，只以 `touched_goals` 记目标推进；merge 不为它制造 Spec 编辑。 | [1328 归档](archive/1328-a2r-module-size-and-compile-time.md) |
| 骨架 · 生成样本 | 在隔离目录用 `scripts/new-plan.sh` 生成：含 §0–§10 编号标题、`### 规范增量` 与 SD 表头、三个影响字段，frontmatter 其余字段与现状一致。 | T-03 实测 |

验证方法（T-03）：把 `scripts/new-plan.sh` 复制到系统临时目录搭的隔离骨架（含 `docs/plans/.next-id`、`docs/plans/archive/`）中运行，检查生成的骨架；对上面两个归档案例逐项读源核对。反例：把研究数据写成产品保证、用“纯研究”漏掉工具契约、无契约变化仍要求回写模块 overview。

## 7. 验收标准

- AC-01（work）实际生成的骨架含编号章节、`### 规范增量` 与影响字段，取号和状态机不变。
- AC-02（work）§6 两个归档案例逐项得到预期；无影响和已有主题优先都可表达。
- AC-03（review）独立核 SD-01、SD-02 与实际生效的 auto-ai 技能文本一致，反例不成立。
- AC-04（merge）主检出读回已审规约，`.agents/skills.json` 指向存在的 auto-ai 技能目录，归档记录交付身份。

## 8. 执行步骤

| 完成 | ID | owner_stage | 依赖 | 改动与核验 | AC |
|---|---|---|---|---|---|
| [ ] | T-01 | work | — | `.wt/lang-1004/auto-lang`：`scripts/new-plan.sh` 骨盖加 §0–§10 编号、§4 取材提示、`### 规范增量` SD 表；`.agents/skills.json` 改指 auto-ai。取号与防御分支不动 | AC-01 |
| [ ] | T-02 | work | T-01 | 更新 `docs/specs/README.md` §4–§6、`docs/design/autoplan-spec-ledger.md` §4、`AGENTS.md` 范式段；核与 auto-ai 技能文本一致 | AC-01、AC-03 |
| [ ] | T-03 | work | T-02 | 在隔离目录生成样本并检查；按 §6 核两个归档案例与三个反例，结果记入 §9 | AC-01、AC-02 |
| [ ] | T-04 | review | T-03 | 从修改和样本独立核 AC-01 至 AC-03，冻结 SD-01、SD-02 | AC-03 |
| [ ] | T-05 | merge | T-04 | 合回 master、读回规约、清理 worktree 与材料、归档 | AC-04 |

## 9. 复审记录

- 2026-11-11 · stage: new · PLAN-1004 r1 · outcome: pass · next: 审阅跨仓模板与四技能修改范围后进入 work。未进入 work。
- 2026-12-12 · stage: new · PLAN-1004 r2 · outcome: pass · next: work。用户确认按现状收窄：四技能部分已由 auto-ai 技能包交付，不再修改技能；只做 auto-lang 的规约、设计文档、取号骨架和 `.agents/skills.json`。§6 案例由 961/1001/1003 换为已归档的 1332、1328。

## 10. 待澄清事项

无。r1 的“1003 交付后更新复演结果”随案例替换失效。
