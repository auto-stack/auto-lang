# 26 — AutoPlan Spec Ledger：开发范式与知识账本 v2

> 📦 **归位注记（2026-08-28，Plan 468）**：本文档原为 `docs/design/autoplan-spec-ledger.md`（Design 26），经审计属需求级/专题类设计而非域级章，按模块归位原则移入根级（流程体系类不占章号，与 plan-spec-hybrid-model.md 同列）。历史文献中的“Design 26”即指本文。

> **状态**：文档单源（2026-10-31 auto-musk PLAN-107；原兼容期由2026-08-28 Plan 467 确立、2026-09-04 PLAN-543 按
> [Design 27](27-knowledge-base-lifecycle.md) 校准 canonical-source 语义）
> **取代**：[plan-spec-hybrid-model.md](plan-spec-hybrid-model.md)（v1，2026-07-23；其 §1 诊断与 §9 反模式清单被本文继承）
> **适用**：auto-lang monorepo 全部开发任务
> **操作规约**：[docs/specs/README.md](../specs/README.md)（v2）——本文讲"为什么"，规约讲"怎么做"

---

## 1. 背景与诊断

### 1.1 v1 为什么停摆

v1（plan-spec-hybrid-model）设计了五环流程（brainstorm → write-plan → execute-plan →
review → **spec-sync**），specs 树按 project/module 组织。诊断其实践结果：

- **spec-sync 是纯手工环节**，依赖执行者收尾时"记得回写"——Plan 437 之后再无一次完整回写，
  specs 树停更于 2026-08 初（不覆盖 437–466 共 30 个计划带来的 AutoUI 桌面线大变迁）。
- **没有门禁形态的状态机**：plan 状态是散文式标注（draft/in-progress/complete 混用或缺失），
  归档与否、复审与否无从机器判定。
- 同期 auto-os 生态仓演化出 **auto-plan 四技能范式**（new/work/review/merge +
  `.autoos/specs.json` 账本 + musk 后端 `/api/plans/{seq}/merge` 自动沉淀），并已在本仓
  实际使用（Plan 446/466 走完全程并沉淀账本条目 P446-\*/P466-\*）。
- 结果：**两套流程并存**——`.worktree/plan-NNN`（旧）与 `.worktrees/plan-NNN-dev`（新）
  同期存在，specs v1 树与 specs.json 账本互不知晓。

### 1.2 决策（2026-08-28，用户裁定）

**全面收敛到 auto-plan 四技能范式**；specs v1 的 project/module 知识树**保留**（它是对的——
按知识结构组织优于按流程产物组织，这正是 forge .ad 金字塔失败的教训），作为 6 段账本的
人类可读投影；v1 的 spec-sync 手工环节由 merge 技能的账本 upsert + 本仓规约的回写扩展取代。

## 2. 概念模型

### 2.1 知识资产与承载目录

```
docs/design/   Design/RFC：target-state、约束与方案；ADR 保存重要决策理由
docs/specs/    canonical current-state：project/module 树 + 6 个知识视角
docs/plans/    过程层：一次任务的完整叙事（"怎么做的"）——active + archive/（终态）
Generated Catalog  代码/文档结构事实：目标态由 Git 跟踪输入单向生成
.autoos/specs.json  只读旧数据迁移来源：不再由 merge 或 agent 写入
```

Plan 467 的“三层目录”仍保留；PLAN-543/Design 27 把其中隐含的 ADR 与 Generated Catalog
职责显式化。发生分歧时，current-state 以 Git 跟踪 Spec 和可执行代码/测试为准。

### 2.2 Plan 状态机（唯一合法迁移）

```
drafting → executing → execution_done → reviewed → archived
   new        work          work           review      merge（终态，不可逆）
```

- 每个状态恰由一个技能负责推进（单一职责）；跳步 = 流程 bug。
- `archived` 的 plan 位于 `docs/plans/archive/`，不再改动（复审补充除外）。
- 历史计划（≤466）大量无 frontmatter，**不回溯改造**；新计划一律带 v2 frontmatter
  （`plan_id/status/feature_name/current_step/total_steps` + review 预留字段）。

### 2.3 六段账本（6-section ledger）

账本的知识维度沿袭 forge 的 Spec 分类思想（见 [forge/spec-categories.md](forge/spec-categories.md)）：

| 段 | 机器存储 | 人类投影（docs/specs/） | 沉淀时机 |
|---|---|---|---|
| goals | 文档派生 `goals` | `goals.md`（全局 GOAL-NNN）+ 各 `project.md` 目标节 | merge |
| architecture | 文档派生 `architecture` | `<module>/architecture.md`（ADR 追加日志） | merge |
| designs | 文档派生 `designs` | `<module>/design/<slug>.md` | merge |
| tests | 文档派生 `tests` | `<module>/overview.md` 测试节 / `design/testing-*.md` | merge |
| reviews | 文档/归档派生 `reviews` | plan 文件 `## 复审记录`（过程记录，不复制） | review→merge |
| reports | 文档/归档派生 `reports` | 归档 plan 文件变更摘要（`plans.md` 仅可选历史导航） | merge |

条目溯源契约：每条账目带 `file`（来源 plan 路径）+ `related: [PLAN-NNN]`；
markdown 侧以 `(plan-NNN)` 行内引用锚定。**只引用，不复制**（v1 反模式 #7 继承）。

## 3. 目录架构（specs v2）

```
docs/specs/
├── README.md       # v2 规约：概念、6 段映射、四技能本仓操作手册、路径映射表
├── INDEX.md        # 脚本生成（scripts/spec-index.py，勿手改）
├── overview.md     # ★ 全局总览：仓库地图/模块状态/活跃线/孤儿清单——/auto-plan:new Step 2 的取材源
├── goals.md        # ★ 全局目标账本：GOAL-NNN——/auto-plan:review 填 touched_goals 的引用对象
├── _archive/       # 历史 spec 封存（只读）
└── <project>/      # v1 树全保留：project.md + <module>/{overview,architecture,design/,plans}.md
```

## 4. 四技能 ↔ 本仓路径映射表

技能文档（源为 auto-ai 仓技能包 `D:/autostack/auto-ai/.agents/skills/auto-plan-*`，本机经链接接入；
为通用仓书写）中的硬编码路径在本仓的对应关系——**执行技能时以本表为准**：

| 技能文档写的 | 本仓实际 | 说明 |
|---|---|---|
| `docs/plans/NNN-slug.md` | 相同 | ✅ 一致 |
| `docs/plans/archived/` | **`docs/plans/archive/`** | 不改名：仓内引用 + auto-musk 跨仓引用均用 archive/ |
| `.worktrees/plan-<NNN>-dev` | `D:/autostack/.wt/lang-<NNN>/auto-lang` | Plan 529 sibling-group；禁止 junction/symlink |
| `.autoos/specs.json` | 只读旧数据来源 | PLAN-107 起不再写入 |
| `docs/designs/008-auto-plan.md` | 本文档（Design 26） | 范式设计源的本仓对应 |
| 应用后端不可用 | 不阻断 | 走 Git 源核验 + §5 沉淀程序 |

技能包自身的 SD-* / 无影响结论 / 只落必要改动规则（new §5 表、review 第 5 步、merge 第 2 步）
与本文 §5 一致；本仓的落地细则见 [Specs 规约 §4](../specs/README.md)（PLAN-1004）。

## 5. 沉淀程序（/auto-plan:merge 的本仓扩展）

当前程序：reviewed 门 → 在实施 worktree 维护已复审 current-state Spec/ADR → guard/rebase/ff-only 合回 → 核验源与提交 → archive → 清理。

1. 有实际知识变化时更新对应 canonical 文档，保留来源与决定；无需为计数、配额或旧表格制造条目。
2. 应用自动生成分类、关系、归档历史与导航。现有 INDEX/目录脚本可作应用/维护工具，不是 agent 的写入义务或归档前置条件。
3. 不再执行 specs.json upsert，不手工补离线 JSON 或强制追加 plans.md 清单。应用离线、旧 JSON 损坏或缓存不可写不阻断经过验证的 Git 交付。
4. 归档仍须验证真实 landing 与 reviewed 基线；历史账本标记不能替代复审、提交或清理证据。archive 目录名称与既有测试门保持。

## 6. 取舍记录

| 议题 | 决策 | 理由 / 代价 |
|---|---|---|
| archive/ 是否改名 archived/（对齐技能文档） | **不改** | 改名波及 68 文件 + 跨仓引用 + archive-plan 技能；用 §4 映射表让智能体适配零成本 |
| specs.json 与 markdown 树双轨 | **PLAN-107 退役双写** | docs/specs 为唯一当前知识源；原记录无损保全，应用单向派生分类/关系/历史；旧 JSON 仅保留作迁移输入 |
| 438 个归档 plan 是否回溯入账 | **不回溯** | 历史知识已蒸馏在 design 00–24 章、plan-reports/、KNOWN-DEBT；账本向前生长。overview.md 提供现状总览兜底 |
| v1 spec-sync / spec-init 技能 | **废弃**（spec-init 的建卡职能保留为手工惯例） | 接力断链根因；merge 扩展程序取而代之 |
| AGENTS.md 的 L0/L1/L2 分诊与测试门禁分级 | **保留不动** | 与范式正交且已被 466 收敛为 cargo t/tf 体系 |

## 7. 反模式清单（v1 §9 全部继承，新增 3 条）

1–8. 见 [plan-spec-hybrid-model.md](plan-spec-hybrid-model.md) §9（手工中央 manifest、
按流程产物分文档、多 role 接力、并发取号、同构双索引、描述不存在的代码、内容互相复制、归档双轨）。

9. **状态机跳步**：drafting 未经确认就 executing、execution_done 未经复审就 archived——
   每个门禁存在的意义就是拦截上一步的惰性收敛。
10. **双事实源**：merge 写旧 JSON 或复制计划章节制造第二份规范；PLAN-107 起仅维护当前文档，索引由应用派生。
11. **plan 里复制 spec 全文**：plan 只写增量与决策，现状描述链接 specs（继承 #7 的具体化）。
12. **本地投影冒充共享真相**：`.autoos/specs.json` 被 ignore 或无法重建时，不得作为
    current-state 的唯一依据。
13. **可生成事实手工常量化**：crate/module/文件/测试数量应进入 Generated Catalog，
    overview 只引用生成结果或标注审计快照。

## 8. 落地清单（Plan 467 执行）

- [x] design 树整理（编号冲突消解、strategy/ 归位、索引重写）→ 00-intro.md
- [x] specs v2 三全局件（README v2 / overview.md / goals.md）
- [x] AGENTS.md + scripts/new-plan.sh 对齐（worktree 路径、frontmatter、archive 映射）
- [x] INDEX 覆盖补全（4 张新项目卡 + 分组更新）
- [ ] （后续计划）按新范式走完首个完整特性循环并按 §5 回写——本计划自身即首个样板

## 9. PLAN-543 兼容说明与后续演进

PLAN-543 只校准知识职责和仓库级入口，不修改 auto-musk 四技能实现。后续按 Design 27
拆分为三个独立工作包：Knowledge lint/catalog、Auto-plan v3、Module spec rebaseline。
兼容期不得以“技能尚未升级”为理由跳过 Markdown current-state/ADR 回写。

## 10. PLAN-107 迁移决定（2026-10-31）

§1 的 v1/v2 故障与当时 upsert 决定属于历史；当前只执行 §5 的文档单源程序。旧数据逐条保全与内容/来源核对见 docs/specs/history/legacy-ledger/README.md。未改变 Plan 状态机、实际测试/评审纪律、archive 目录或业务语义。
