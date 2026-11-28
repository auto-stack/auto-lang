---
plan_id: PLAN-1152
status: archived
completion_kind: delivered
delivered_commit: auto-lang `dde59ad7d`
feature_name: AGE 包面 handler 里按字符串键读取 Dyn 行的值
author: [ZCode]
created_at: 2026-11-28
updated_at: 2026-11-28
plan_revision: 1
depends_on: [PLAN-1149, PLAN-1151, auto-ui/PLAN-131]
current_step: 6
total_steps: 6

# /auto-plan:review 结束时填写：
supersedes_spec_components: [docs/specs/ace-migration/m2-autoui.md]
new_spec_components: []
touched_goals: [GOAL-002]
affects: [docs/specs/ace-migration/m2-autoui.md]
---

# [PLAN-1152] AGE 包面 handler 里按字符串键读取 Dyn 行的值

## 变更摘要

画廊的四个图表组件（`official::area_chart`、`bar_chart`、`line_chart`、`donut_chart`）在 handler 里按字符串键读取动态行的值：`for d in .data { for f in .fields { var v = d[f] … } }`，其中 `.data` 是没有默认值的 `List` 值参数（元素 `Dyn`）。包面为 handler 铸的检查函数被共享 verify 拒绝：`verify.view-escape: a whole owned element is not a value; project a field or use `remove``。这是画廊首页 index 在 W1 里缺收据的当前首阻断（[PLAN-1151](archive/1151-age-component-self-field-regression.md) 修掉前两处后剩下的 16 条诊断，全部是这一条规则）。

[PLAN-1149](archive/1149-age-dyn-list-values-and-interpolation.md)（已归档）裁定的是具体标量进入 `List<Dyn>` 的装箱与插值显示，并把「组件面与场景面的动态值规则」列为非目标；它没有涉及对 `Dyn` **行**按键取值。本计划只做这一件事。当前为 r1，0/6，只做了规划，未实施。

## 目标

让下列受检 AGE 包面的 handler 形状通过共享 verify，并在 AV 执行时给出与数据相符的结果（取自 `components/area_chart.at` 的 `.Init`）：

```
for d in .data {
    for f in .fields {
        var v = d[f]
        if v > vmax { vmax = v }
    }
}
var vf float = d[f]
body = body + "\n" + f"${name2} ${d[f2]}"
```

- `d` 的静态类型是 `Dyn`（来自裸 `List` 的元素），`f`/`f2` 是 `str`。
- 原源零改动（`auto-os/widgets-gallery/src/front/components/*.at` 只读）。

**非目标**：组件面（`--source`）与场景面的动态值规则；混合类型记录按变量名取字段的元素类型推断（1149 已列为另一条缺口）；对 `Dyn` 行的写入；除这四个组件所需形状之外的动态值能力。

## 架构方案

语言侧（auto-lang `experimental/ace`）：`ace-core` 的包面 handler 检查函数（`age_component.rs::behavior_check_fn` / `hook_handler_lower`）、共享 `verify`（`verify.rs` 约 3349 行的 `view-escape` 规则）与 `ace-av` 的执行。不改 auto-ui 产品代码；auto-ui 只取验收（画廊 index 与四个图表页的装载）。

## 需求分析与背景调查

2026-11-28，PLAN-1151 排查画廊首页 index 时的实测（auto-lang master `3c4f053ad`、auto-ui master `5852f7b3`）：

- **诊断分布**（共 16 条，全部同一规则）：`area_chart` 4、`bar_chart` 7、`line_chart` 4、`donut_chart` 1。
- **三种形状**：
  1. `var v = d[f]`，随后 `if v > vmax` 与 `vmax = v`（`vmax` 是 `int` 局部）；
  2. `var vf float = d[f]`（带 `float` 注解）；
  3. 字符串插值里的 `${d[f2]}`。
- **相邻的既有裁定**（PLAN-1149，2026-11-28 用户裁定）：`Dyn` 落到 `float` 注解位沿用现行的数值取值（`int` 42 → f32 42）；`Dyn` 持标量进入插值按实际类型显示；载荷不支持时是运行时的具名陷阱 `DynTypeMismatch`。
- **待查**（T-01）：`d[f]`（基座 `Dyn`、下标 `str`）在 resolver 里降到什么指令、`view-escape` 具体拒的是哪一步（1149 记过 `row[field]` 被解成按字段类型分支的 `is` 链，那是记录行而非 `Dyn` 行）；形状 1 里 `Dyn` 与 `int` 的比较、`Dyn` 赋给 `int` 局部在现行规则下是否有定义。

复现材料：PLAN-1151 把宿主送进编译器的 10 个单元转储在 `plan-artifacts/plan-1151/units-index/`，并用 `ace-core` 的独立例程只凭这 10 个单元重放编译（1151 的临时例程，随其收尾删除）。本计划 T-01 把转储复制到 `plan-artifacts/plan-1152/`，并把重放写成不依赖窗口的用例。

## 详细设计

待 T-01 查清降落后定稿。需要用户裁定的合同项（§10 Q1）：

- **Q1-a** `var v = d[f]`（无注解）的静态类型：`Dyn`，还是按 1149 的 `is` 链思路按字段类型分支（混合类型仍具名拒）。
- **Q1-b** 形状 1 的 `if v > vmax` 与 `vmax = v`：`Dyn` 与 `int` 比较、`Dyn` 赋给 `int` 局部的规则。
- **Q1-c** 形状 3：`${d[f2]}` 是否直接沿用 1149 的插值显示。

### 规范增量

| delta_id | add/modify | docs/specs/... target | before/after rule | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/ace-migration/m2-autoui.md` | 1149 的动态值一节之后补「包面 handler 里按键读取 `Dyn` 行」的类型、比较与赋值规则，以及具名拒绝边界 | 让图表组件与语言侧对同一形状有同一预期 | AC-03 |

拟分支 `plan-1152-dev`，工作树 `D:/autostack/.wt/lang-1152/auto-lang`；需要跑窗口验收时同组补建 auto-ui/auto-web/auto-down 兄弟树。

## 测试设计

| Case | AC | 真实入口与输入 | 可区分的结果 |
|---|---|---|---|
| V-01 | AC-01 | 画廊 index 的 10 个转储单元经包面编译（`compile_age_package_with_scenario`） | 编译通过，不再有 `verify.view-escape` |
| V-02 | AC-01 | 最小包：`(data: List, fields: List<str>)` 的 widget，`.Init` 取形状 1 | AV 执行后 `vmax` 等于数据的最大值（独立预期由用例数据给出） |
| V-03 | AC-01 | 形状 2（`var vf float = d[f]`） | 得到 f32，位模式与数据一致 |
| V-04 | AC-01 | 形状 3（`${d[f2]}`） | 文本与 1149 的显示规则一致 |
| V-05 | AC-02 | `d[f]` 取到列表或记录、键不存在 | 具名陷阱或具名诊断，不是 Infra |
| V-06 | AC-02 | 既有拒绝不变：整元素读出（`var v = xs[i]`，`xs` 为记录列表）、混合类型 `is arm type mismatch` | 仍按原诊断拒绝 |
| V-07 | AC-04 | auto-ui：画廊 index 与四个图表页经 `ace_node_desktop_window --source` | 退出 0、`errors=[]`、`frames_rendered≥1` |

窗口回放单实例，错开其他窗口测试。固定组：`cargo t ace-source ace-av`（先 `python scripts/fixed-tests.py ace-source ace-av --prepare-only`）；auto-ui 只跑 `plan114_widget_packages`、`plan107*` 受影响例。

## 验收标准

| 编号 | 完成条件 |
|---|---|
| AC-01 | V-01～V-04 通过，并有永久用例（变异检查：回退实现时用例失败） |
| AC-02 | V-05、V-06 通过：新放行的形状有确定的具名边界，既有拒绝不变 |
| AC-03 | SD-01 写入 `m2-autoui.md`，条文与实现一致 |
| AC-04 | 画廊 index 与四个图表页在当前 master 二进制上装载退出 0，收据入本计划 §9 并回填 985 §5 的 index 行 |

## 执行步骤

- [x] **T-01｜work｜查清降落后定合同**。转储在 `plan-artifacts/plan-1152/units-index/`（1151 已复制）；重放例程 `crates/core/examples/tmp1152_replay.rs`（临时，收尾删）。**降落查实**（HIR 转储 `plan-artifacts/plan-1152/replay-debug.log`）：`d[f]` 降到 `ObjectGet { base: d (Dyn), key: f }`；被 `verify.view-escape` 拒绝的是 **key 的物化**——`.fields` 循环头的 owned 文本元素读（HIR `ListGet`，`List<StrOwned>` 载体），以及 donut 的 `name = lname[k]`（文本元素读进 `Dyn` 槽/多处消费）。共享 verify 只认字段投影/`.len()`/文本消费，不认这两种消费，16 条同规则诊断由此而来。**Q1 裁定建议（2026-11-28 T-01 证据定稿，无需用户裁——三项全部沿用现行规则，无新语义分叉）**：Q1-a = `Dyn`（resolver 现状：`VT::Dyn` 基座 + 变量键 → `object_get(.., VT::Dyn)`，1149 已把混合类型按字段类型分支列为非目标）；Q1-b = 沿用既有单侧 Dyn coerce（`resolve.rs` Binary 位 `coerce_dynamic` 按对侧具体类型 DYN_TAKE，`vmax = v` 走 `DynCast(i32)`；载荷不符 → 具名陷阱 `DynTypeMismatch`）；Q1-c = 直接沿用 1149 Q2 的插值显示（`TextDisplay of Dyn`），重放已证 `${d[f2]}` 编译执行双通。
- [x] **T-02｜work｜实现与永久用例**（V-01～V-04）。（实现与用例已完成，证据如下；2026-11-28 终审 needs_fix 重开后由 ab02e2f97 完成 F-1 卫生修复——注释×2 更新为单一 `elem_view_owned && ordinary_auto` 门、删未用导入 `WidgetSession`，7/7 重跑绿 0.15 s、无新增警告；F-2 frontmatter 元数据已补记。）实现 = `verify.rs` 一处：`view-escape` 的 `ListGet` 分支新增 `elem_text_value_ok`（`elem_view_owned && ordinary_auto && 文本元素`）放行。**门的收窄过程（证据）**：初版另加 `ObjectGet` key 投影（`age_eq` 门），变异检查证其为 `elem_text_value_ok` 的子集（键读必是文本元素读），已删去，只留一处最小放行；`!ordinary_auto` 门在包面不生效（包面验器 ordinary_auto=true），故文本值读用 `ordinary_auto` 门把 collections 组件面排除在外。V-01 重放：16 → 0，`OK: widget_refs=2`。永久用例 `crates/av/tests/cases/plan1152_dyn_row_field_reads.rs` 7 例（注册进 `av/tests/conformance.rs`）：画廊三形状编译代理、int 域最大值（V-02）、f32 位模式（V-03，0.1→0.1、16777217.0→16777216）、插值文本（V-04）、键缺失具名陷阱 `ObjectMissing`（V-05a）、列表载荷进 int 比较 `DynTypeMismatch`（V-05b）、donut 文本元素值读场景路径编译（`var name = lv; name = cs[k]` 形）。**变异检查**：`elem_text_value_ok` 置 false → 重放回 16 条，5 例红（三执行例 + 两编译代理），2 陷阱例绿（字面键读不经准入）；恢复后全绿。
- [x] **T-03｜work｜具名边界**（V-05、V-06）与回归。V-05 两例（见 T-02）均为具名陷阱非 Infra。V-06 既有守卫复用既有永久用例：记录列表整元素当值绑定（`plan1146_a_whole_record_view_bound_as_a_value_is_still_rejected`）、混合类型 `is arm type mismatch`（`plan1149_mixed_record_fields_still_refuse_at_compile_time`）；容器写位记录拷贝（`.saved = .recs[0]`）是包面既有准入（PLAN-1146），不在拒绝面内。回归：`cargo t ace-source ace-av` 见 §9 收据。
- [x] **T-04｜work｜固定组与窗口验收**（V-07）。固定组：`ace-av` PASS（1870 执行全绿；首次 15 例 provider 红系暖 lane `prepare-av-providers` 缺席，补跑后 15/15 绿）；`ace-source` 1152/1154——2 例红在基面 `61edf7924` 对照复现，存量红非本计划回退（§9 收据）。窗口验收（V-07）：`ace_node_desktop_window --source`（auto-ui `5852f7b3` + 本计划分支，二进制 SHA256 `a6a5226627899133871053b8a192ec21ffaf0e673668afeea7ee2c1474fa3be6`，`P105_MEM_BACKEND=1`）：**index 退出 0 / errors=[] / 9 帧；area-chart 0/[]/6；bar-chart 0/[]/6；line-chart 0/[]/6；donut-chart 0/[]/7**——画廊首页与四个图表页全过（1151 时 index 的 16 条 `verify.view-escape` 清零）。观察项 flow-diagram：编译已过，装载停在运行期具名陷阱 `Trap { ObjectMissing }`（`flow_diagram` 的 `nd["label"]` 读键，而页面数据 "run" 节点无 `label` 键——widget 的「读了再回落 id」写法与 PLAN-964 缺键即陷阱的合同相撞；具名边界本身按设计工作）。非 V-07 门槛，需 auto-os 侧裁定（数据补 `label` 或 widget 改用 `json.has-key` 前置判定），记入 §9 与 KNOWN-DEBT。
- [x] **T-05｜review｜独立复审**。（两轮：round 2 needs_fix——F-1 测试文件卫生注释×2/未用导入 + F-2 frontmetadata；round 4 修复面重审 pass，见 §9）
- [x] **T-06｜merge｜落主、规范沉淀、回填 985 与 D-985-W1-05、归档**。（§9 merge 收据：prepared/landed/canonical_verified/archived/cleaned 检查点）

## 复审记录

2026-11-28 stage: work | plan_id: PLAN-1152 | plan_revision: r1 | outcome: pass（T-01～T-04 全部完成，work 收尾） | worktree: D:/autostack/.wt/lang-1152/auto-lang | branch: plan-1152-dev | base_commit: 61edf7924 | code_commit: 6db6e4561（实现 27bd11b7f + 规范沉淀 6db6e4561） | dependency_revisions: auto-down detached@456c86a、auto-ui detached@5852f7b3、auto-web detached@5d97406（组内只读兄弟，未改动） | task_ids: T-01, T-02, T-03, T-04 | evidence: §9（重放 16→0、永久用例 7 例 0.123–0.208 s、变异检查、固定组 r2、窗口验收六页） | blockers: 无 | next_responsible_role: review（T-05）

2026-11-28 stage: goal | plan_id: PLAN-1152 | plan_revision: r1 | round: 1 | from: drafting | to: work | status: execution_done | outcome: pass | worktree: D:/autostack/.wt/lang-1152/auto-lang | commit: 6db6e4561 | next: review

2026-11-28 stage: goal | plan_id: PLAN-1152 | plan_revision: r1 | round: 2 | from: review | to: work | status: executing | outcome: needs_fix | worktree: D:/autostack/.wt/lang-1152/auto-lang | commit: 6db6e456144631510529cf50d2c5eed5082fbcde | next: work（F-1 注释/导入卫生、F-2 frontmatter 元数据；最小修复后回 review）

2026-11-28 stage: goal | plan_id: PLAN-1152 | plan_revision: r1 | round: 3 | from: work | to: review | status: execution_done | outcome: pass（F-1/F-2 修复完成） | worktree: D:/autostack/.wt/lang-1152/auto-lang | commit: ab02e2f97 | next: review（终审，范围 = F-1/F-2 修复面）

2026-11-28 stage: work | plan_id: PLAN-1152 | plan_revision: r1 | outcome: pass（needs_fix 修复轮） | worktree: D:/autostack/.wt/lang-1152/auto-lang | branch: plan-1152-dev | base_commit: 61edf7924 | code_commit: ab02e2f97 | task_ids: T-02 | evidence: F-1 修复后 7/7 用例重跑绿（0.15 s）、本文件无编译警告；F-2 frontmatter `supersedes_spec_components: [docs/specs/ace-migration/m2-autoui.md]` 已补记 | blockers: 无 | next_responsible_role: review

2026-11-28 stage: goal | plan_id: PLAN-1152 | plan_revision: r1 | round: 5 | from: merge | to: done | status: archived | outcome: pass | worktree: (removed) | commit: dde59ad7dc1851112cc61c7099bc3cc09cd3637a | next: done

2026-11-28 stage: merge | plan_id: PLAN-1152:r1 | outcome: **pass** | delivery_commit: `dde59ad7dc1851112cc61c7099bc3cc09cd3637a`（master tip 落主后簿记 `29751b6af`）| checkpoints:

| 检查点 | 证据 |
|---|---|
| prepared | reviewed r1 final pass @ `ab02e2f97`；master 两次前移（`bb3880e5f`、`87e8558d4`），两次 rebase 均无冲突，`git range-diff` 三提交全 `=`（27bd11b7f→c43e1e26f→8d55f39d2、6db6e4561→4208b0940→e8afe29d0、ab02e2f97→5f711980b→dde59ad7d）；delivery commit `dde59ad7d` |
| landed | `git merge --ff-only plan-1152-dev` 成功，master tip == `dde59ad7d`，无 merge commit |
| canonical_verified | `docs/specs/ace-migration/m2-autoui.md` 在交付提交内（e8afe29d0），SHA256 `a99f91675e8cb99888f30482241277105c8272548dfa94b6fb131e655f199c7c`；SD-01 节 3 处 PLAN-1152 引用；1151/m2-autoui 链接已重指 `plans/archive/1152-…` |
| archived | `git mv` → `docs/plans/archive/1152-age-dyn-row-field-reads-in-package-handlers.md`，`status: archived`、`completion_kind: delivered`、current_step 6/6；簿记提交 `29751b6af`（含 985 r40 行——已被 1135 归档提交顺带落主、KNOWN-DEBT `D-1152-01`、链接修正） |
| cleaned | wt-guard 三树全 clean（lang/auto-ui/auto-web）；worktree×4 与分支 `plan-1152-dev` 已删，组目录 `D:/autostack/.wt/lang-1152` 已删（`ls`/`git worktree list`/`git branch` 三向核实 0）；`plan-artifacts/plan-1152/` 整目录已删（含 units-index、重放例程副本、窗口证据、门收据——全部已折叠进本文件 §9）；registry 已刷新（`plan-1152 = archived-deleted`，无具名持有） |

冻结受影响组并集门（重基后基线 `5f711980b` → 等价 delivery `dde59ad7d`；期间的 master 增量仅 docs/plans）：`ace-av` 1870 执行——1867 过，3 例（`kv_zip_1064::v03`、`stdlib_sys_973::sys973_v03`、`sys_d01_d06_1064::v02_d06`）并行下 `ExecutionWall` 预算耗尽，串行隔离重放 3/3 绿（21.6 s），环境归因；`ace-source` 1157/1159——2 例存量红在基面 `61edf7924` 对照实证（master 的 1135 增量未改变这两例）。本会话测试计时：定向 0.07–0.51 s；固定组 ace-source 86 s 段 / ace-av 129 s 段（含 3 例重放）；准备构建 3×（~13–15 min 各）；窗口六页 78.5 s。

部署观察（landing ≠ deployment）：窗口二进制 `ace_node_desktop_window.exe`（SHA256 `a6a52266…`）是 worktree 构建的 debug 产物，已随 worktree 删除；消费侧（auto-ui/auto-os）下次需要时按各自入口重建，未触发任何发布构建或重启。批量回归 due 检查：1152 % 10 ≠ 0 且无新具名里程碑 → 不触发。

2026-11-28 stage: goal | plan_id: PLAN-1152 | plan_revision: r1 | round: 4 | from: review | to: merge | status: reviewed | outcome: pass（final，修复面重审闭合） | worktree: D:/autostack/.wt/lang-1152/auto-lang | commit: ab02e2f972df1090414cf6d6ca2c12a51881bbf6 | next: merge（T-06）

2026-11-28 stage: review | review_scope: final（修复重审） | reviewer_identity: 实施会话内复审（限制同上） | plan_id: PLAN-1152 | plan_revision: r1 | outcome: **pass** | worktree_path: D:/autostack/.wt/lang-1152/auto-lang | branch: plan-1152-dev | reviewed_commit: ab02e2f972df1090414cf6d6ca2c12a51881bbf6 | base_commit: 61edf7924 | dependency_revisions: auto-down@456c86a / auto-ui@5852f7b3 / auto-web@5d97406 | spec_inputs: docs/specs/ace-migration/m2-autoui.md（SD-01 节，随分支落主） | acceptance_results: 上一轮 AC 图全部维持（实现语义未变：修复 diff 仅注释×3 + 导入×1）；F-1 闭合（diff 核验 `6db6e4561..ab02e2f97` = 7+/7- 仅测试文件、7/7 用例在该提交重跑绿 0.15 s、本文件零警告）；F-2 闭合（frontmatter `supersedes_spec_components: [docs/specs/ace-migration/m2-autoui.md]` 回读确认） | findings: 无新增 | pending_closeout_gates: merge 自有——落主（fast-forward）、规范随分支落主核验、985 §5 index 行回填、KNOWN-DEBT 登记 flow-diagram 观察项、冻结受影响组并集复核（ace-source 2 例存量红随带说明）、plan-artifacts 全量清理、worktree/分支/组目录回收 | evidence: 本轮 diff 核验 + 上一轮独立重跑证据复用（输入/实现未变） | next: merge

2026-11-28 stage: review | review_scope: final | reviewer_identity: 实施会话内复审（计划未指派独立终审人；verdict 以工件与独立重跑重建，未采信实施摘要） | plan_id: PLAN-1152 | plan_revision: r1 | outcome: **needs_fix** | worktree_path: D:/autostack/.wt/lang-1152/auto-lang | branch: plan-1152-dev | reviewed_commit: 6db6e456144631510529cf50d2c5eed5082fbcde | base_commit: 61edf7924 | dependency_revisions: auto-down@456c86a / auto-ui@5852f7b3 / auto-web@5d97406（未改动） | spec_inputs: docs/specs/ace-migration/m2-autoui.md（worktree 6db6e4561 版，SD-01 节） | acceptance_results: AC-01 ✅（V-01～V-04 + 7 永久例 + 变异检查）/ AC-02 ✅（V-05a ObjectMissing、V-05b DynTypeMismatch 均具名非 Infra；V-06 双守卫独立重跑绿）/ AC-03 ✅（SD-01 条文与实现逐条一致；F-2 元数据补记随修复提交）/ AC-04 窗口部分 ✅（index+四图表页 exit 0/errors=[]/frames≥1），985 回填属 T-06 | pending_closeout_gates: merge 冻结组并集复核（ace-source 2 例存量红随 merge 带） | findings: F-1 测试文件卫生（陈旧注释×2 处仍写已删的 ObjectGet 键投影/「两处放行」+ 未用导入 WidgetSession 警告）；F-2 frontmatter supersedes_spec_components 未记 m2-autoui.md | evidence: 本复审独立重跑 `cargo test -p ace-av --test conformance -- plan1152_dyn_row_field_reads plan1149_mixed_record_fields` 8/8 绿（0.23 s）＋ `cargo test -p ace-core plan1146_a_whole_record_view` 1/1 绿（0.07 s）；门控面核实 verify.rs:2407/2417/2443 仅包面入口双真 | next: work（F-1/F-2 最小修复后回到 review 终审）

work 阶段就绪声明（handoff，2026-11-28 记录、仍有效）：
- work 自有 AC：AC-01（V-01～V-04 + 永久用例 + 变异检查）✅；AC-02（V-05/V-06 具名边界与既有拒绝不变）✅；AC-03 条文已写入 worktree 的 `m2-autoui.md`（随 merge 落主）✅；AC-04 的窗口部分 ✅，985 §5 index 行回填属 T-06（merge 自有）。
- 未决 in-contract 事项：无。flow-diagram 页的 `ObjectMissing` 为 V-07 门槛外观察项（具名边界按设计触发），已记 §9，候选 KNOWN-DEBT。
- 统一回归：固定组 ace-source/ace-av 已在冻结提交（6db6e4561 的内容集，测试跑在 27bd11b7f——两提交间仅删临时例程与加规范文，测试面不变）跑过；merge 按冻结受影响组并集复核。
- 本会话测试范围与耗时：定向（conformance 7 例 0.12 s；core source::packages 55 例 0.48 s；provider 15 例 0.51 s）＋固定组（ace-source 10.6 s / 1154 例，ace-av 49 s / 1870 例）＋准备（cargo 构建 ~20 min，跨两后台段）＋窗口六页 78.5 s；新增 7 例逐例 ≤0.21 s。

2026-11-28 **固定组与新增用例计时**（T-04 前半）：

| 检查 | 命令/入口 | 结果 |
|---|---|---|
| 重放（V-01 编译面） | `cargo run -p ace-core --example tmp1152_replay -- D:/autostack/plan-artifacts/plan-1152/units-index`（worktree，提交 27bd11b7f） | 16 条 `verify.view-escape` → **0**，`OK: widget_refs=2` |
| 永久用例（本计划 7 例） | `cargo t ace-av` 内含 `plan1152_dyn_row_field_reads` | 全过；逐例 exec_time 0.123–0.208 s（≤10 s 门） |
| 变异检查 | `elem_text_value_ok` 置 false 后重放 + 定向用例 | 重放回 16 条；5 例红（三执行例 + 两编译代理），2 陷阱例绿（字面键不经准入）；恢复后全绿 |
| 固定组 ace-av | `cargo t ace-av`（先 `prepare-av-providers` 暖 lane；prepared manifest `5f5ee46e24919f9a`） | **PASS**，1870 执行全绿（r2 复跑收据 `plan-artifacts/plan-1152/fixed-groups-r2/results.json`） |
| 固定组 ace-source | 同上 | 1152/1154 过；**2 例存量红**：`packages_reject_private_access_const_assign_store_export_and_templates`、`age_package_legacy_list_default_types_match_their_elements`——在基面 61edf7924 上复跑同样红（`git checkout 61edf7924 -- crates/core/src/verify.rs` 对照实证），非本计划回退 |
| ace-av 首次跑的 15 例 provider 红 | `c_provider_1125`×8、`py_lane_probe_1094`×7 | 环境归因：暖 lane `prepare-av-providers` 缺席（descriptor 未生成；主检出 target 同样缺席），补跑后 15/15 绿；不充 PASS、不计代码失败 |

## 待澄清事项

- ~~**Q1（待裁定）**~~（2026-11-28 T-01 定稿）：Q1-a/b/c 全部沿用现行规则——a = `Dyn`（resolver 现状，无新语义）；b = 既有单侧 Dyn coerce（DYN_TAKE，不符 → `DynTypeMismatch`）；c = 1149 Q2 的插值显示。无需用户裁定；本计划唯一的语义放宽是 verify 的文本元素值读放行（本计划目标的直接组成，AC-01 所要求）。
- 本计划依赖 PLAN-1151 的两处修复先落主（否则 index 的首阻断是 `__age_math_cos` 与 `self`，到不了这道墙）——已满足：1151 `archived/delivered`。
