# Auto-Lang Specs 体系规约

> 版本：v3 文档单源（2026-10-31，auto-musk PLAN-107；保留 PLAN-543 知识分层）
> 2026-12-12 修订（auto-lang PLAN-1004）：§4–§6 改为按实际契约影响沉淀，技能来源改为 auto-ai 技能包。
> 设计文档：[docs/design/autoplan-spec-ledger.md](../design/autoplan-spec-ledger.md)（现行范式）
> 知识生命周期：[Design 27](../design/27-knowledge-base-lifecycle.md)（canonical-source 与同步模型）
> 历史版本：v1 见 [docs/design/plan-spec-hybrid-model.md](../design/plan-spec-hybrid-model.md)（已被取代，
> 其文档类型定义与反模式清单被本版继承）
> 本文档是**操作规约**：目录怎么组织、文档怎么写、流程怎么走。改动本规约需先改设计文档。

---

## 1. 概念

```
project   子项目 = 一个 Cargo crate / 一个 npm package / 一个顶层资源目录
module    模块   = project 内一个内聚功能单元（对应 src/ 下一个目录或一组强相关文件）
plan      一次开发任务的过程记录（docs/plans/NNN-slug.md），存"过程"，状态机管理
spec      本目录下的文档，存"现状与知识"，持续重写
adr       已接受的重要决策、理由与后果；接受后只追加 superseding 决策
catalog   从 Git 跟踪文档与代码 metadata 生成的结构/引用索引，不手工维护
ledger    goals/architecture/designs/tests/reviews/reports 六个知识视角；
          canonical 形态 = 本目录 Git 跟踪的 Markdown current-state，
          机器分类/关系/历史 = 应用从文档与归档 Plan 派生；旧 JSON 仅作迁移输入
```

原则：**Design/RFC 管 target-state，ADR 管原因，Spec 管 current-state，Plan 管过程，
Generated Catalog 管代码事实；只引用，不复制；状态机推进，门禁不跳步。**

`.autoos/specs.json` 当前被 Git ignore 且覆盖依赖本地执行，因此不是共享 canonical source。
PLAN-107 起停止 agent/merge 写入；原记录已逐条保全，当前知识在 Markdown 中维护，应用从文档与归档 Plan 单向生成索引。

## 2. 目录结构

```
docs/specs/
├── README.md            # 本规约
├── INDEX.md             # 全局索引（scripts/spec-index.py 生成，勿手改）
├── overview.md          # ★ 全局总览：仓库地图/模块状态/活跃线/孤儿清单
│                        #   （/auto-plan:new Step 2 "读 spec overview" 的取材源）
├── goals.md             # ★ 全局目标账本 GOAL-NNN（review 填 touched_goals 的引用对象）
├── _archive/            # 历史 spec 封存（只读）
└── <project>/
    ├── project.md       # 项目卡（必有）
    └── <module>/        # 微型 project 可无 module 层
        ├── overview.md      # 模块概述（必有）
        ├── architecture.md  # 架构图 + ADR 追加日志（有架构内容才建）
        ├── design/          # 主题设计文档（按需，slug 命名）
        └── plans.md         # 可选的旧 plan 索引表（保留既有内容，不要求 merge 回写）
```

## 3. 文档类型与模板

v1 的五种文档类型（project.md / overview.md / architecture.md / design\<slug\>.md / plans.md）
**全部保留**，模板见 v1 设计文档 §4.1（或任一现存卡为范例）。要点重申：

- `project.md`：≤150 行，mermaid 模块图（节点可点击下钻）+ 模块清单表。
- `overview.md`：≤100 行，职责/现状/关键入口（`文件:符号`）/已知坑。
- `architecture.md`：一张图 + **ADR 追加日志**（只追加不改写，格式：日期/来源 plan/决策/备选
  pros-cons/后果/状态）。
- `design/<slug>.md`：单主题单文件，范围/原则/细节/**显式非目标**（模板基准
  `stdlib/design/http-server.md` 风格）。
- `plans.md`：纯表格 `| Plan | 标题 | 状态 | 归档 | 一句话沉淀 |`，脚本可解析。

新增两个全局件：

- `overview.md`（全局，≤150 行）：仓库地图 + auto-lang 九模块状态行 + 活跃开发线 +
  孤儿/废弃清单 + 入口链接。**每次 merge 后如有结构性变化须更新**。
- `goals.md`（全局）：`GOAL-NNN：一句话 | 状态 | 关联` 条目，源自 roadmap.md 与战略
  design/plan。plan review 的 `touched_goals` 填 `GOAL-NNN: <一行>`。

## 4. 开发流程：auto-plan 四技能范式（v2 核心）

```
/auto-plan:new ─→ /auto-plan:work ─→ /auto-plan:review ─→ /auto-plan:merge
   drafting         executing          execution_done        reviewed → archived
   读 overview.md    worktree 隔离       逐项验收审查           canonical 文档落地核验 + 归档
   取材背景         plan 作执行合同      遗漏/延后/workaround   current spec/ADR → landing → archive
```

- **new**：`scripts/new-plan.sh <slug>` 中央取号（`.next-id`）；drafting 等用户确认。
- **work**：一切实现修改在 `D:/autostack/.wt/lang-<NNN>/auto-lang` sibling-group worktree
  （一 plan 一 worktree 全生命周期，禁止 junction/symlink）；
  `[✅]` 簿记写主检出的 plan 文件；scoped 测试；多阶段计划按阶段 fold + re-sync；
  测试遵守当前 AGENTS.md 的固定职责组与必要集成组；merge 在复审后的冻结基线执行受影响并集，周期批次沿当前单实例与到期规则，不因知识迁移加全局测试门。
- **review**：逐项核验验收（不信勾选框），只跑必要反例/受影响模块，不触发周期全集；逐项核 Plan §5 的
  `SD-*` 或确认无已交付契约变化，定稿 `supersedes_spec_components` / `new_spec_components` / `touched_goals`。
- **merge**：gate（必须 reviewed）→ fold worktree → 按已复审的规范增量修订 current-state Spec/ADR →
  核验真实 landing 与 canonical 源 → 归档。索引由应用派生，旧 JSON 不写；Plan 正文不复制进 current-state Spec。

**merge 本仓扩展程序**（技能文档之外，本规约追加；PLAN-1004 起按实际契约影响沉淀）：

1. **按契约影响修订**：Spec 回答“调用方现在能依赖什么行为、适用条件和失败边界”。只对实际改变的
   契约修订对应 `<module>/design/<slug>.md` 等已有主题（重大取舍追加 ADR 并保留 Plan 出处）；
   已正确的契约或已复审的无影响结论不制造编辑，也不为清单或配额追加条目。复核到已有行为但缺文档时，
   可引用当前代码、测试和调用方补写。
2. **结果归 Plan，路线归 Design**：单计划的执行与测试结果、数字、完成报告和已知限制写入该 Plan 的
   §9，不写入 Spec；路线的版本范围、次序与下一步由 Design/Roadmap 承接。纯研究、内部重构或经验证
   无契约变化时，在 Plan §5 说明原因，影响路径允许为空。
3. **全局件**：`overview.md` 只在仓库结构性变化（新模块/新 crate/状态翻转）时更新；`goals.md` 只在
   `touched_goals` 所指目标的状态确实推进时更新。
4. **派生索引**：由应用读取文档生成；已有 scripts/spec-index.py 可作可选维护工具，运行与否不参与交付门。
5. 在归档 Plan 中记录已落地 canonical 路径/哈希与提交、清理和迁移对账结果。

## 5. 路径映射表（auto-plan 技能硬编码路径 → 本仓）

auto-plan 技能的源是 auto-ai 仓的技能包 `D:/autostack/auto-ai/.agents/skills/auto-plan-*`
（auto-musk 自 2026-12-10 起不再自带，只消费该包）。本机各技能目录均为指向它的链接，内容随包更新。
技能为通用仓书写，执行时**以本表为准**：

| 技能文档写的 | 本仓实际 |
|---|---|
| `docs/plans/NNN-slug.md` | 相同 |
| `docs/plans/archived/` | **`docs/plans/archive/`** |
| `.worktrees/plan-<NNN>-dev` | **`D:/autostack/.wt/lang-<NNN>/auto-lang`**（Plan 529 sibling-group） |
| `.autoos/specs.json` | 只读旧数据来源，不再写入 |
| `docs/designs/008-auto-plan.md` | `docs/design/autoplan-spec-ledger.md` |
| 应用后端不可用 | 不阻断文档交付；按 §4 验证 Git 源，不回填 JSON |

## 6. 六段账本映射

| 知识视角 | 应用派生分类（不由 agent 写 JSON） | markdown canonical source |
|---|---|---|
| goals | `goals` | `goals.md` + project.md 目标节 |
| architecture | `architecture` | `<module>/architecture.md`（ADR） |
| designs | `designs` | `<module>/design/<slug>.md` |
| tests | `tests` | overview.md 测试节 / `design/testing-*.md` |
| reviews | `reviews` | plan 文件 `## 9. 复审记录`（只引用不复制） |
| reports | `reports` | 归档 Plan 变更摘要；`plans.md` 为可选历史导航 |

本表只说明应用如何派生分类，不是 agent 的回写清单：merge 按 §4 扩展程序只修订受影响的契约主题，
测试结果、复审和报告留在 Plan。

条目溯源：文档保留规范路径及 Plan 出处；旧 file/related/状态全字段见历史保全，不重新生成中央账本。
发生分歧时以 Git 跟踪的 current-state Spec/ADR 和可执行代码/测试为准。

## 7. 编号与引用

- plan 编号：`docs/plans/.next-id` 中央取号（`scripts/new-plan.sh`），禁止自行估算。
- GOAL 编号：`goals.md` 内 `GOAL-NNN` 顺序编号。
- ADR：模块内局部编号，全局引用 `auto-lang/vm#adr-03`。
- 引用格式：spec → plan 写 `(plan-318)`，指向归档稳定路径；plan → spec 写相对路径。
- 禁止全局 G/A/D/P/S/V/X 式前缀（旧 .ad 体系教训）。

## 8. 工具

| 工具 | 作用 |
|---|---|
| `scripts/new-plan.sh <slug>` | 原子取号 + v2 frontmatter plan 骨架（master 上运行） |
| `scripts/spec-index.py` | 扫描本树生成 INDEX.md |
| `scripts/spec-lint.py` | 健康检查：断链、编号冲突、缺卡、stale |

## 9. 反模式

v1 §9 八条（手工中央 manifest / 按流程产物分文档 / 多 role 接力 / 并发自行取号 /
同构双索引 / 描述不存在的代码 / 内容互相复制 / 归档双轨）+ Design 26 新增三条
（状态机跳步 / 双事实源 / plan 复制 spec 全文）——全文见
[autoplan-spec-ledger.md §7](../design/autoplan-spec-ledger.md)。Design 27 进一步禁止把本地
`.autoos/specs.json` 当作共享真相，以及在 overview 中长期手工维护可生成的数量。

PLAN-1004 再增三条（均围绕“Spec 只写调用方可依赖的现行契约”）：

14. **按清单回写**：merge 不问契约是否变化，只按 `affects` 或六段映射给每个模块的
    overview 追加一句话。
15. **结果进 Spec**：把单计划的测试数字、完成报告或研究数据写成产品保证；待交付行为提前宣告为主线契约。
16. **无影响不声明**：确无契约变化却留空不解释，或为“有产出”合成一条 SD。应在 §5 写明原因。

## 10. 旧账本迁移与回滚

[PLAN-107 对账](history/legacy-ledger/README.md)保全每条旧记录及来源；原 JSON 不改写不删除。当前知识仍以本目录文档为准，历史验证数字不自动批准为现状，别名副本不重复导入。临时恢复材料按证据政策保留，长期撤销使用已审阅的 Git 反向提交并保护后续用户修改。
