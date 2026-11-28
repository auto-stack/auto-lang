---
plan_id: PLAN-1151
status: executing               # drafting → executing → execution_done → reviewed → archived
feature_name: AGE 组件面 self 字段回退排查与两处包面修复
author: [ZCode]
created_at: 2026-11-28
updated_at: 2026-11-28
plan_revision: 2
depends_on: [PLAN-1146, auto-ui/PLAN-131, PLAN-985]
current_step: 2
total_steps: 5

# /auto-plan:review 结束时填写：
supersedes_spec_components: []
new_spec_components: [docs/specs/ace-migration/m2-autoui.md]
touched_goals: [GOAL-002]
affects: [docs/specs/ace-migration/m2-autoui.md]
---

# [PLAN-1151] 画廊首页 index 的「no local named self」：排查与两处包面修复

## 变更摘要

用户指令（2026-11-28）：「先开第 1 项，二分定位并修复 index／024 的回退，再续 1146 的 T-04」。排查结论与登记时的假设不同，r2 如实改写范围：

1. **index 不是语言仓的回退。** 回退前的配对（auto-ui `a1d65278` + auto-lang `8fd9a357e`）下 index 退出 0，但宿主只把 2 个单元（`app`、`settings`）送进编译器，图表组件没有被编译。PLAN-1146 阶段一的包闭包组装（auto-ui `05722173`）把 `official` 图表组件纳入后，暴露的是本来就有的语言缺口。
2. **在 auto-lang 上二分不出结果。** 131 归档记录把回退落在 `8fd9a357e..ad02fc2f8`（PLAN-120 批次），其「好」端点 `8fd9a357e` 没有被测过（git bisect 直接采信端点）；用现在的 10 个单元在 `8fd9a357e` 上重放同样报错。本计划的两次二分（第二次关增量编译、逐步留日志）结论一致：区间内所有被测提交都报错，给出的「首个坏提交」是纯文档提交，不可信。
3. **当前 master 上 index 的首错是另一条，且是真回退**：`official::donut_chart: unknown function __age_math_cos`。PLAN-131 T-21 的 `math.*` 改名写在了组件面与包面共用的 `rename_expr_with_params` 里；包面原本由绑定器层的 `std::age_math` 嫁接解析 `math.cos`/`math.sin`，现在被抢先改了名。master 的窗口二进制上 **donut-chart 页退出 4**（985 把它记为「已收」）。
4. **`no local named self` 的真因**：图表组件的 `widget AreaChart (data: List, …)` 是没有默认值的 `List` 值参数；`widget_prop_type` 对它返回「无类型」，于是既不生成输入形参，handler 里的 `.data` 读也无从改写，留下 `self`。flow-diagram 页的 `widget property `edges` requires a scalar or explicit List<T> type` 是同一个缺口的具名拒绝形态。

本计划交付两处独立的小修复，把这道墙后面的缺口（16 条 `verify.view-escape`，对 `Dyn` 行按键取值）交给 [PLAN-1152](1152-age-dyn-row-field-reads-in-package-handlers.md)。

## 目标

- 修掉 T-21 引入的包面 `math.*` 回退，让 donut-chart 页恢复装载。
- 给没有默认值的 `List` 值参数定型（裸 `List`，元素 `Dyn`，与空默认 `= []` 同形），让图表组件的 handler 不再留下 `self`。
- 更正 985 §5 与 D-985-W1-05 的 E 项里对 index 的错误归因。

非目标：`Dyn` 行按键取值（PLAN-1152）；024 的组件面入口（它的登记入口是包面，已收不变）；1146 的 T-04。

## 架构方案

只改 auto-lang `experimental/ace/crates/core/src/source/`：`age_component.rs`（`math.*` 改名的作用域）与 `age_package.rs`（`widget_prop_type`）。不改 auto-ui 产品代码。

## 需求分析与背景调查

**复现手段**（本计划新建，不依赖窗口）：

- 宿主侧临时钩子（`ACE1151_DUMP_UNITS`，写在 auto-ui 工作树，**不提交**）：`compile_package` 把送进 `compile_age_package_with_scenario` 的单元逐个落盘。对画廊外壳 `auto-os/widgets-gallery/src/front/app.at` 转储 10 个单元到 `plan-artifacts/plan-1151/units-index/`。
- 语言侧临时例程（`crates/core/examples/tmp1151_replay.rs`，**不提交**）：只凭转储单元调用包面编译，打印全部诊断。
- 诊断栈定位：在 `resolve.rs::bind_err` 临时打印回溯与所在函数名（已删除）。残留 `self` 的函数全部是 `…___age_p_hidden_hv_N_0`，即包面 handler 检查函数；`node.view_data` 为空，说明 `.data` 不是 view-data 而是值参数。

**基线数字**（当前单元，auto-lang master `3c4f053ad`）：90 条诊断 → 修 3 之后首错为 `__age_math_cos` → 修 3、4 之后 16 条 `verify.view-escape`。

**master 窗口二进制实测**（auto-ui `5852f7b3`，2026-11-28 09:12 构建，`--source`，`P105_MEM_BACKEND=1`）：

| 页 | 结果 |
|---|---|
| donut-chart | 退出 4，`__age_math_cos` |
| flow-diagram | 退出 4，`widget property edges requires a scalar or explicit List<T> type` |
| area-chart、line-chart、bar-chart | 退出 0 |

## 详细设计

1. **`math.*` 改名只在事件车道生效。** `rename_expr_with_params` 里的 `math.<f>(args)` → `__age_math_<f>` 分支移入独立的 `rename_math_call`，由线程局部的 `MATH_RENAME` 控制；该开关只在 `with_f64_literal_texts` 的作用域内置位（T-22 用来限定事件车道编译的同一作用域，退出时复位）。包面与场景车道的 `math.*` 保持原样。不用 `math.` 的程序逐字节不变。
2. **没有默认值的 `List` 值参数 = 裸 `List`。** `age_package.rs::widget_prop_type`：`param.ty == "List"` 且默认值为空数组**或缺省**时给 `TypeRef::Record("List")`；带非空默认仍按默认值推元素类型；其他拼写不变。

### 规范增量

| delta_id | add/modify | docs/specs/... target | before/after rule | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/ace-migration/m2-autoui.md`（PLAN-131 T-21/T-22 补记处） | 写明 `math.*` 的改名与 `math.round` 合同只属于组件面事件车道；包面的 `math.*` 仍由 `std::age_math` 嫁接解析 | T-21 的条文没有限定车道，实现越界 | AC-01 |
| SD-02 | modify | 同上（值参数一节） | 没有 `List` 值参数的类型规则：无默认与空默认同为裸 `List`（元素 `Dyn`） | 让图表组件的 `(data: List)` 有确定的类型 | AC-02 |

拟分支 `plan-1151-dev`，工作树 `D:/autostack/.wt/lang-1151/auto-lang`；auto-ui 同组树 `D:/autostack/.wt/lang-1151/auto-ui`（只放转储钩子与跑窗口，不提交）；auto-web、auto-down 为分离头的只读兄弟树。二分用的旧配对在 `D:/autostack/.wt/lang-1151/bisect/`（四个只读分离头树，收尾时移除）。

## 测试设计

| Case | AC | 真实入口与输入 | 可区分的结果 |
|---|---|---|---|
| V-01 | AC-01 | 包面 widget 的 handler 调 `math.cos(x)`/`math.sin(x)` | 编译通过（T-21 之前的行为）；回退修复时失败 |
| V-02 | AC-01 | 组件面事件车道的 `math.round`（既有 `plan131_math_round` 4 例） | 仍通过 |
| V-03 | AC-01 | `math.bogus` 在两个车道 | 各自仍是具名拒绝，不是 `no local named math` |
| V-04 | AC-02 | 包面 widget `(data: List)`，handler 里 `for d in .data` 与 `.data.len()` | 编译通过，不再有 `no local named self`；回退修复时失败 |
| V-05 | AC-02 | `(items: List<str> = ["a"])`、`(items: List = [])`、`(n: int = 0)` | 元素类型与修复前相同 |
| V-06 | AC-03 | auto-ui：donut-chart、flow-diagram 页经 `ace_node_desktop_window --source` | 退出 0、`errors=[]`（flow-diagram 若在下一道墙停下，如实记录首错） |

固定组：`cargo t ace-source ace-av`（先 `python scripts/fixed-tests.py ace-source ace-av --prepare-only`）。auto-ui 只跑 `plan114_widget_packages`、`plan107*` 与 `plan131_math_round` 的消费例。

## 验收标准

| 编号 | 完成条件 |
|---|---|
| AC-01 | 包面的 `math.cos`/`math.sin` 恢复解析；事件车道的 `math.round` 与未登记名的拒绝不变；V-01～V-03 有永久用例并通过 |
| AC-02 | 没有默认值的 `List` 值参数定型为裸 `List`；画廊 index 的转储单元不再有 `source.undefined … self`；V-04、V-05 有永久用例并通过 |
| AC-03 | donut-chart 页在当前二进制上装载退出 0；SD-01、SD-02 写入 `m2-autoui.md` |
| AC-04 | 985 §5、§0 与 D-985-W1-05 的 E 项改为本计划的归因；独立复审 pass 后合入 |

## 执行步骤

- [x] **T-01｜work｜建立只靠 auto-lang 的复现**。转储 index 的 10 个单元；独立例程重现全部诊断；用回溯定位到包面 handler 检查函数。（2026-11-28，见 §4）
- [x] **T-02｜work｜二分与归因更正**。两次 auto-lang 二分均不可信；旧配对重跑证明图表组件此前未被编译；定位 T-21 的 `math.*` 越界与无默认 `List` 值参数无类型两处根因。（2026-11-28，见 §0、§9）
- [ ] **T-03｜work｜两处修复的永久用例**（V-01～V-05）。修复代码已在工作树，未提交；例程与探针均已删除。
- [ ] **T-04｜work｜固定组、窗口验收（V-06）、规范沉淀、985 与债务台账更正**。
- [ ] **T-05｜review+merge｜独立复审、合入、归档**。

## 复审记录

## 待澄清事项

- 修复代码落主前需要用户确认（2026-11-28 已提出，尚未答复）：这两处独立于 PLAN-1152 的墙，建议先合，以恢复 master 上红掉的 donut-chart 页。
- index 的 W1 收据要等 PLAN-1152；本计划不产出 index 收据。
