---
plan_id: PLAN-1004
status: archived
feature_name: auto-plan 的计划模板与现行契约 Spec
author: [Codex, ZCode]
created_at: 2026-11-11
updated_at: 2026-12-12
plan_revision: 3
current_step: 5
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
| SD-01 | modify | docs/specs/README.md（表头修订注、§4、§5、§6、§9） | §4 从“merge 按 `affects` 回写模块 overview / 推进 goals”改为“按实际契约影响修订已有主题或记录无影响”；§6 六段映射加注“不是 agent 的回写清单”；§9 增反模式 14–16（按清单回写 / 结果进 Spec / 无影响不声明）；§5 的技能来源由 auto-os 改为 auto-ai 包并保留本仓路径映射 | 支持按读者问题维护 Spec；与实际生效的技能一致 | AC-01、AC-02、AC-03 |
| SD-02 | modify | docs/design/autoplan-spec-ledger.md §4 | 来源描述由“为 auto-os 仓书写”改为 auto-ai 技能包；三行表项（`archived/` 行说明、specs.json、应用后端）与 README §5 对齐，并加一段指向 Specs 规约 §4 的交叉引用 | 同上；两份文档的映射表不再互相矛盾 | AC-01、AC-03 |

本 Plan 改变的是文档工作流程，不新建业务 Spec。`AGENTS.md` 范式段的同一句来源描述随 SD-01 同步修改。旧设计卡、ADR、研究页和索引可继续被引用，大规模迁移另议。

## 6. 测试设计

按新口径对已归档计划做的纸面复演。复审更正：归档区 1300–1339 内没有任何计划显式声明过“无契约变化”，因此不存在无影响的正面例；1328 改作动机反例（r2 初稿把它当正面例是错的，见 §9）。

| 案例 | 读到的内容或结论 | 核对来源 |
|---|---|---|
| 1332 · 已交付的契约变化（正面例） | **Spec**：两份 http-client 规范写明同步 Bearer 的现行行为并注明出处。**Plan**：绑定提交、固定组门禁结果与受检合并后端实测留在 1332 §9，不复制进 Spec。`supersedes_spec_components` 列出两份规范路径，SD-01 指向发射规范的上下文判定节。 | [发射规范](../../specs/auto-lang/trans/design/http-client-lowering.md)、[运行时规范](../../specs/a2r-std/design/http-client-runtime.md)、[1332 归档](1332-synchronous-bearer-runtime-boundary.md) |
| 1328 · 动机反例 | **事实**：`supersedes_spec_components` 为空、无 `### 规范增量` 段、未声明无影响原因；但其 merge 实际给 `m2-autoui.md` 追加了一节（提交 `f915d23cd9`）。**按新口径应如何**：若该节改变调用方可依赖的行为，须有 SD 行并列入影响路径；若只是记录结果与数字，应留在 Plan §9 而不进 Spec。两种情形旧做法都没做到。 | [1328 归档](1328-a2r-module-size-and-compile-time.md)、[m2-autoui](../../specs/ace-migration/m2-autoui.md) |
| 骨架 · 生成样本 | 隔离目录运行 `scripts/new-plan.sh`：§0–§10 编号无缺漏，§5 含 `### 规范增量` 与 SD 表头及“无契约变化时写明原因”的提示，三个影响字段齐备，frontmatter 其余键与改前一致。无影响的“可表达”由此保证。 | T-03 实测 |

三个反例（均不得成立）：把研究数据写成产品保证；用“纯研究”漏掉工具契约；无契约变化仍要求回写模块 overview。

## 7. 验收标准

- AC-01（work）实际生成的骨架含编号章节、`### 规范增量` 与影响字段，取号和状态机不变。
- AC-02（work）§6 的 1332 正面例逐项成立；1328 反例所指缺口确实存在；三个反例在新规约下都不成立；骨架能表达无影响。
- AC-03（review）独立核 SD-01、SD-02 与实际生效的 auto-ai 技能文本一致，反例不成立。
- AC-04（merge）主检出读回已审规约，`.agents/skills.json` 指向存在的 auto-ai 技能目录，归档记录交付身份。

## 8. 执行步骤

| 完成 | ID | owner_stage | 依赖 | 改动与核验 | AC |
|---|---|---|---|---|---|
| [x] | T-01 | work | — | `.wt/lang-1004/auto-lang`：`scripts/new-plan.sh` 骨盖加 §0–§10 编号、§4 取材提示、`### 规范增量` SD 表；`.agents/skills.json` 改指 auto-ai。取号与防御分支不动 | AC-01 |
| [x] | T-02 | work | T-01 | 更新 `docs/specs/README.md`（表头修订注、§4–§6、§9 反模式）、`docs/design/autoplan-spec-ledger.md` §4、`AGENTS.md` 范式段；核与 auto-ai 技能文本一致 | AC-01、AC-03 |
| [x] | T-03 | work | T-02 | 在隔离目录生成样本并检查；按 §6 核两个归档案例与三个反例，结果记入 §9 | AC-01、AC-02 |
| [x] | T-04 | review | T-03 | 从修改和样本独立核 AC-01 至 AC-03，冻结 SD-01、SD-02 | AC-03 |
| [x] | T-05 | merge | T-04 | 合回 master、读回规约、清理 worktree 与材料、归档 | AC-04 |

## 9. 复审记录

- 2026-11-11 · stage: new · PLAN-1004 r1 · outcome: pass · next: 审阅跨仓模板与四技能修改范围后进入 work。未进入 work。
- 2026-12-12 · stage: new · PLAN-1004 r2 · outcome: pass · next: work。用户确认按现状收窄：四技能部分已由 auto-ai 技能包交付，不再修改技能；只做 auto-lang 的规约、设计文档、取号骨架和 `.agents/skills.json`。§6 案例由 961/1001/1003 换为已归档的 1332、1328。

- 2026-12-12 · stage: work · T-01、T-02 · 提交 `1498235b4d`（基线 `208a265599`）：`scripts/new-plan.sh`、`docs/specs/README.md`、`docs/design/autoplan-spec-ledger.md`、`AGENTS.md`，+69/−36。`.agents/skills.json` 为 git 忽略的本机清单，已在主检出直接改为 `D:/autostack/auto-ai/.agents/skills`（目标目录存在，含七个 `auto-plan-*`）。纯文档与脚本模板改动，不涉及 Rust 代码，未跑固定组。
- 2026-12-12 · stage: work · T-03 · 隔离样本：系统临时目录复制脚本，`.next-id=7`，运行 `bash -n` 与取号各一次。生成的骨架含 §0–§10 十一个编号章节、§5 的 `### 规范增量` 与表头、三个影响字段；frontmatter 与改前相比只有影响字段上方注释一行不同。命令墙钟 0.33 s。归档区占号防御生效（同号文件仅在 archive 时报错退出 1）。临时目录已删。
- 2026-12-12 · stage: review · PLAN-1004 r2 · scope: final · reviewed_commit `1498235b4d` · reviewer：独立子代理上下文（非实施会话）· outcome: needs_fix。实现通过（AC-01 由其独立生成样本复现；README §4、设计文档 §4 与 auto-ai 三份技能文本逐条对照无矛盾；改动的链接可解析；脚本的防御分支与取号逻辑与基线逐字节相同；heredoc 模板无可被展开的 `$`、反引号或反斜杠）。问题在计划文本：1328 并非无影响正面例（其 merge 以 `f915d23cd9` 改了 `m2-autoui.md`，且未声明无影响原因）；1332 一格写了不存在的“产品 CLI 验收”；SD 表少列了 README §9 与设计文档的表项改动；另有两处 `§5` 指代不明。
- 2026-12-12 · stage: work · 有界修复 · 提交 `c34b0a001a`：README 与设计文档各一处改为 “Plan §5” / “本文 §5”。计划侧更正 §5 SD 表、§6 案例（1328 改作动机反例，并记录 1300–1339 无任何计划声明过无影响）、§7 AC-02、§8 T-02、§10 既有问题清单。未改实现范围。
- 2026-12-12 · stage: review · PLAN-1004 r2 → r3 · 复核 `c34b0a001a` 与计划 `f06203ceae` · outcome: needs_fix（仅计划文本）。已确认修复成立：1328 反例四项事实、1332 格与 §9 一致、D-01 在未改动的基线脚本上独立复现并确认根因（任一 glob 不匹配即令 `ls` 以状态 2 结束）、AC-02 收窄属如实更正而非放松。剩余：SD-02 把未改动的“设计源”行误列为已改而漏列 `archived/` 行；验收与 SD 表已变而 `plan_revision` 未递增；README 一处空格丢失；缺正式复审文档。
- 2026-12-12 · stage: work · r3 修订 · 提交 `eda0123f77`（恢复空格）；计划侧更正 SD-02 行、`plan_revision: 3`、`current_step: 4`，并落正式复审文档。r3 的语义变化仅为更正 SD-02 的描述与 AC-02 的如实收窄，交付物不变。
- 2026-12-12 · stage: review · PLAN-1004 r3 · scope: final · reviewed_commit `eda0123f77`（基线 `208a265599`）· outcome: pass。r3 相对已复核状态的差异只有四处：SD-02 一个表项名、版本号与步号、README 第 87 行恢复一个空格、新增复审文档；均为对第二轮发现的逐项更正，实施会话逐项自查，未再触发第三轮独立上下文。正式复审见 [1004 复审](../../reviews/1004-auto-plan-current-contract-specs-review.md)。
- 2026-12-12 · stage: merge · outcome: archived。合并提交 `b2c6ea4813`（`--no-ff`，四个文件 +69/−36）。读回：主检出与实施分支在四个文件上无差异；主检出脚本 `bash -n` 通过，隔离样本同样为 11 个编号章节、规范增量段与 3 个影响字段；`auto-os 仓书写` 字样在三份文档中为 0；`.agents/skills.json` 指向含七个技能的 auto-ai 目录。归档时把本文件的相对链接按新深度调整。清理：worktree `D:/autostack/.wt/lang-1004/auto-lang`（先过 `wt-guard.ps1`）与分支 `plan-1004-dev`；本计划没有建 `plan-artifacts` 目录，样本都在系统临时目录生成后即删。§10 的四项既有问题未登记到 `KNOWN-DEBT-AND-RISKS.md`（该文件当时有另一会话的未提交改动）。

## 10. 待澄清事项

无阻塞项。以下为复审与执行中发现的既有问题，均不在本计划范围，待登记到 `docs/plans/KNOWN-DEBT-AND-RISKS.md`（该文件在主检出有另一会话的未提交改动，本次未写入）：

- **D-01 取号脚本的重复编号防御失效**。`scripts/new-plan.sh` 用 `ls <活动区> <归档区> | grep -q .` 判断同号文件是否存在，而脚本开了 `pipefail`：归档区通常没有同号文件，`ls` 返回非零，整个管道判失败，`if` 不进入报错分支。在未改动的 master 脚本上复现：同号连续两次取号均成功，生成两份文件。这是脚本注释所记历史撞号的直接原因。修法是去掉 `pipefail` 对该管道的影响（如改用 `compgen -G` 或分别判断）。建议单开轻量修复。
- **D-2**（小）`docs/design/27-knowledge-base-lifecycle.md` §9 仍写“兼容期内继续允许技能写入” `.autoos/specs.json`，与 README §1/§5 的“PLAN-107 起不再写入”相反。
- **D-3**（小）`docs/specs/README.md` §2 与 `autoplan-spec-ledger.md` §3 仍引用“/auto-plan:new Step 2”，auto-ai 的 new 技能已无编号步骤。
- **观察**：归档区 1300–1339 没有任何计划显式声明过“无契约变化”，与技能 new 的要求不符；新骨架起强制提示，存量不回溯。
