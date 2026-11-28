---
plan_id: PLAN-1152
status: drafting               # drafting → executing → execution_done → reviewed → archived
feature_name: AGE 包面 handler 里按字符串键读取 Dyn 行的值
author: [ZCode]
created_at: 2026-11-28
updated_at: 2026-11-28
plan_revision: 1
depends_on: [PLAN-1149, PLAN-1151, auto-ui/PLAN-131]
current_step: 0
total_steps: 6

# /auto-plan:review 结束时填写：
supersedes_spec_components: []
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

- [ ] **T-01｜work｜查清降落后定合同**。把转储复制到 `plan-artifacts/plan-1152/`，写出不依赖窗口的重放用例；读 `d[f]`（`Dyn` 基座）的 resolver 路径与 `verify.rs` 的 `view-escape` 规则，给出 Q1-a/b/c 的建议，**报用户裁定后再动手改语义**。
- [ ] **T-02｜work｜实现与永久用例**（V-01～V-04）。
- [ ] **T-03｜work｜具名边界**（V-05、V-06）与回归。
- [ ] **T-04｜work｜固定组与窗口验收**（V-07）。
- [ ] **T-05｜review｜独立复审**。
- [ ] **T-06｜merge｜落主、规范沉淀、回填 985 与 D-985-W1-05、归档**。

## 复审记录

## 待澄清事项

- **Q1（待裁定）**：见 §5 的 Q1-a/b/c。T-01 给出建议后请用户定。
- 本计划依赖 PLAN-1151 的两处修复先落主（否则 index 的首阻断是 `__age_math_cos` 与 `self`，到不了这道墙）。
