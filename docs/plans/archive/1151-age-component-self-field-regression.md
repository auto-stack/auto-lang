---
plan_id: PLAN-1151
status: archived
completion_kind: delivered
feature_name: AGE 组件面 self 字段回退排查与两处包面修复
author: [ZCode]
created_at: 2026-11-28
updated_at: 2026-11-28
plan_revision: 3
depends_on: [PLAN-1146, auto-ui/PLAN-131, PLAN-985]
current_step: 5
total_steps: 5
delivered_commit: auto-lang `7eda23d49`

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

本计划交付两处独立的小修复，把这道墙后面的缺口（16 条 `verify.view-escape`，对 `Dyn` 行按键取值）交给 [PLAN-1152](../1152-age-dyn-row-field-reads-in-package-handlers.md)。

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

1. **`math.*` 改名只在事件车道生效。** `rename_expr_with_params` 里的 `math.<f>(args)` → `__age_math_<f>` 分支移入独立的 `rename_math_call`，由线程局部的 `MATH_RENAME` 控制；该开关只在 `compile_component_event_program` 包装入口的整个作用域内置位（`with_math_rename`，Drop 退出时恢复）。不挂在 `with_f64_literal_texts` 上：事件车道的文本叶函数在进入它的闭包之前铸造，第一版挂在它上面时 4 个 `plan131_math_round` 用例变红。包面与场景车道的 `math.*` 保持原样。不用 `math.` 的程序逐字节不变。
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
- [x] **T-03｜work｜两处修复的永久用例**。`core/tests/cases/plan1151_package_value_params.rs` 7 例（判别 4、守卫 3），变异检查见 §9。
- [x] **T-04｜work｜固定组、窗口验收（V-06）、规范沉淀、985 与债务台账更正**。（2026-11-28，见 §9）
- [x] **T-05｜review+merge｜独立复审、合入、归档**。（三轮：needs_fix → needs_fix → pass；见 §9）

## 复审记录

**工作记录（2026-11-28，工作树 `D:/autostack/.wt/lang-1151/auto-lang`，分支 `plan-1151-dev`）**

| 项 | 结果 |
|---|---|
| 永久用例 | `plan1151_package_value_params` 7 例。**判别 4 例**（把对应修复换回 master 的文件即红）：包面 `math.cos`/`math.sin`；无调用点时无默认 `List` 值参数的 handler（master 报 `no local named self`）；调用点传字面量数组（master 报 `source.age.widget-prop-type`）；调用点一致性（master 上字面量一支无默认被拒、`= []` 通过）。**守卫 3 例**（master 上同样通过）：未登记 `math.*` 名、`= []`、带标量默认 |
| 用例的来历 | 最初合成的形状在 master 上也能过，没有判别力。对真实 `area_chart` 单元做自动缩减（以「master 报 `self`、修复后不报」为判据，分别编出两个测试二进制逐段删行），缩到 46 行后手工得到小形状；再把 master 的 `age_package.rs` 换进去逐个变体实测，得到下表 |
| master 上无默认 `List` 值参数的实测 | 有调用点传字面量数组 → `widget-prop-type` 具名拒绝；有调用点传父组件模型字段（`data: .rows`）→ 通过（`widget_lists` 的调用点推断按调用方列表类型定型）；省略该参数 → `widget-prop-required`；没有调用点 → handler 留下 `self`。修复后四种都可编译 |
| 第一版引入并修掉的回归 | 改名开关最初挂在 `with_f64_literal_texts` 上，固定组里 `plan131_math_round` 4 例变红；改为包住 `compile_component_event_program` 后恢复 |
| 固定组（合入前，变基后） | `python scripts/fixed-tests.py ace-source ace-av --prepare-only` 后 `cargo t ace-source ace-av`：`ace-source` 1154 例 1152 过、2 败、1 跳过；`ace-av` 1863 例 1848 过、15 败、33 跳过。17 例失败与 master 基线逐族相同（`packages_reject_private_access…`、`age_package_legacy_list_default_types…`、`c_provider_1125` 8 例、`py_lane_probe_1094` 7 例） |
| 窗口验收（`--source`，`P105_MEM_BACKEND=1`，auto-ui `5852f7b3` + 本计划分支；二进制 SHA256 `3174371555eb1500d8584db98e872423a9f11aae794f1577808b65298edb6cde`） | **donut-chart**：退出 0、`errors=[]`、`frames_rendered=32`、59 个元素（master 上退出 4）。area/line/bar-chart：退出 0。**flow-diagram**：master 上退出 4（`widget property edges requires a scalar or explicit List<T> type`），现在编译通过、停在运行期 `Trap { ObjectMissing }`（`…flow_diagram___age_p_hidden_widget_view_1_0` 读动态键），归 [PLAN-1152](../1152-age-dyn-row-field-reads-in-package-handlers.md) |
| 画廊 index 的转储单元 | 90 条诊断（`self` 类与 `math.cos`）→ 16 条 `verify.view-escape`（`var v = d[f]`），归 PLAN-1152 |

**独立复审（三轮，同一只读复审子代理；未改任何仓库文件）**

| 轮 | 待审提交 | 结论 | 发现与处置 |
|---|---|---|---|
| 1 | `85f12024f`、`472b27112`、`c85e5162a` | `needs_fix`（无 blocker） | 核对了 `rename_expr_with_params` 的全部调用方：事件车道的改名点都在守卫内，包面与场景车道都在外；`compile_component_event_program` 全仓只有两个调用方且都走包装入口。**F1 major**：无默认 `List` 值参数带调用点时从具名拒绝变成可编译，没有用例、规范没写 → 补两条调用点用例并写入规范。F2 注释与代码不符、F3 包面 `math.round` 的既有边界未写、F4 规范漏调用点一半、F5 计划文字过时、F6/F7 守卫用例未标注 → 均改 |
| 2 | `8f2279d98` | `needs_fix`（只剩文字） | 复审者读码认为 master 上「有调用点一律拒绝」，与作者「传裸 `List` 模型字段不被拒」的观察相反 → 作者把 master 的文件换进去逐变体实测，两边各对一半（见上表）；按实测重写文件头、`CHART_ROOT` 注释与规范 |
| 3 | `e8bf8b1e6` | **pass** | 复审者自行在临时导出树上复跑矩阵并从代码解释了 `data: .rows` 为何在 master 上通过（`widget_lists::bind` 的调用点模型字段推断，字面量不触发）；三处措辞核对无误。建议补半句原因 → 已采纳 |


**合并与归档（2026-11-28，用户裁定「按建议合入」）**

| 检查点 | 证据 |
|---|---|
| `prepared` | 复审 pass（第三轮，`e8bf8b1e6`）；其后一个纯文档提交（`7eda23d49`，补调用点推断的半句原因）。规范增量在 `docs/specs/ace-migration/m2-autoui.md` 的 PLAN-131 T-21/T-22 段（SD-01、SD-02 两条补记） |
| `landed` | 变基到 master（无冲突；带进他人在 `experimental/` 的 5 个文件改动，故固定组在变基后重跑，见上表）后 `--ff-only`：master → **`7eda23d49`**，6 个提交（2 代码＋用例、2 规范与用例、2 文字），合并提交 0 个 |
| 落主后冒烟（主检出） | `cargo test -p ace-core --test conformance plan1151` 7/7；`cargo nextest run -p ace-av --test conformance plan131 plan1149` 23/23 |
| `canonical_verified` | `m2-autoui.md` 的两条补记与永久用例在 master 树上；985 升 r39、D-985-W1-05 的 E 项已按本计划改写（`6048a344d`） |
| `archived` | `docs/plans/1151-…md` → `docs/plans/archive/`，`status: archived` |

**验收对照**：AC-01 pass（包面 `math.cos`/`sin` 恢复，事件车道 `math.round` 的 `plan131_*` 16 例不变）；AC-02 pass（无默认 `List` 值参数定型，转储单元不再有 `self`）；AC-03 pass（donut-chart 退出 0；SD-01、SD-02 已写）；AC-04 pass（985 与债务台账已更正；复审 pass 后合入）。

**留下的事项**：画廊 index 与 flow-diagram 页的收据归 PLAN-1152；本计划不产出 index 收据。

stage: merge | plan_id: PLAN-1151 | plan_revision: r3 | outcome: pass | delivery_commit: auto-lang `7eda23d49` | canonical: `docs/specs/ace-migration/m2-autoui.md` | archive: `docs/plans/archive/1151-age-component-self-field-regression.md` | cleaned: 见下

**清理（2026-11-28）**：8 个工作树（`lang-1151/{auto-lang,auto-ui,auto-web,auto-down}` 与 `lang-1151/bisect/{…}` 四棵旧配对只读树）逐一 `wt-guard.ps1` clean；提交全在 master 上；已移除并删除空的组目录，auto-lang 与 auto-ui 的 `plan-1151-dev` 分支已删。auto-ui 工作树里的转储钩子（`ACE1151_DUMP_UNITS`）从未提交。`plan-artifacts/plan-1151/`（56 MB）按「合并即删」整目录删除，无持有项；index 的 10 个转储单元在此之前复制到 `plan-artifacts/plan-1152/`。散落件对账：`D:/autostack/plan-1151-build.log`（首次构建的重定向落错位置）与主检出根下的空 `debt.patch` 已删；主检出 `target/` 下多出的一份固定组准备集（`4e4070ef…`，第一次准备误用了主检出的脚本）是可删除缓存，未动。批回归到期检查：1151 不是 10 的倍数，不触发。

## 待澄清事项

- index 的 W1 收据要等 PLAN-1152；本计划不产出 index 收据。
