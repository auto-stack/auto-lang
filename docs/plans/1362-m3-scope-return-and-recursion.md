---
plan_id: PLAN-1362
status: drafting
feature_name: M3 W3 A06a · 作用域、返回推导与递归调用
author: [Codex]
created_at: 2026-12-16
updated_at: 2026-12-16
plan_revision: 1
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-av, auto-ac, auto-test-case]
current_step: 0
total_steps: 7
---

# [PLAN-1362] M3 W3 A06a · 作用域、返回推导与递归调用

## 0. 变更摘要

把普通函数的局部绑定、跨调用推导和递归终止放在同一组可复验的程序中。核清旧脚本尾值与显式入口边界，给后续调用、泛型和编译期组合提供稳定对照。

## 1. 目标

同一函数改成显式类型或交换声明顺序，语义保持一致。无法决定签名时在源侧给出定位。保留普通 Auto、脚本和窄入口各自的返回与入口规则。

## 2. 架构方案

`crates/core/src/source/adapter.rs` 选择入口，`infer.rs` 的 `complete` / `complete_auto_package` 补齐签名，`resolve.rs` 绑定局部与调用，随后核对 AV、直接 AC 的实际执行和 A2R 的生成函数。对照首次诊断与 Case 的阶段投影。

## 3. 技术栈

Rust、AutoDown、普通 Auto 和脚本入口、Checked HIR、Typed MIR、A2R。普通开发基线为 Windows x64 MSVC。Linux 证据由专用 Linux 环境提供，Windows 不执行 Linux 或 WSL 用例。

## 4. 需求分析与背景调查

依据 [Design 78 §9](../design/78-v06-aace-and-product-architecture.md#m3-wave3-language)、[M3 W3 总表](../design/strategy/v06-m3-delivery-roadmap.md#wave-3)、[A06a 分工](../design/strategy/v06-m3-wave3-language.md#a06a)、[仓库概览](../specs/overview.md)和[语言矩阵](../specs/auto-test-case/language-feature-matrix.md) LFM-02、03、08、11。专项合同见 [language-parity](../specs/auto-av/language-parity.md)、[source-entry-unit](../specs/auto-ac/source-entry-unit.md)、[script-entry-and-result-observation](../specs/auto-ac/script-entry-and-result-observation.md)。

取材于本仓 `fe9e44d049`，已含 A01、A04、A05 和 Q1。`infer.rs` 由调用点约束参数，函数体尾值和显式返回共同约束结果，有迭代上限。1080 已有不一致和无约束反例。`crates/av/tests/cases/plan1081_function_values.rs::fn_value_recursive_and_mutual` 已以函数值运行阶乘和奇偶互递归。尚须把相同判据带到公共三端。`D-1144-02` 的旧记录早于 1164、1182 的入口交付。

**并行与授权**　可独立启动。持有 `infer.rs` 和本计划新例。给 [PLAN-1363](1363-m3-call-defaults-and-closures.md)、[PLAN-1364](1364-m3-generic-constraint-composition.md) 交签名与诊断对照，若需修改 `resolve.rs`，与 1363 约定先后。

本轮授权限 auto-lang 分析及立项。实施前确认计划和采用版本，不改外仓。

## 5. 详细设计

1. 对照 `02_basics/syntax-bindings.case.ad`、`05_calls/binding-pipeline.case.ad` 与 `06_functions/source-change.case.ad`。在已纳入 suite 的 `source-change` 文件追加独有 ID。覆盖内外同名、块退出复原、不可见分支局部和嵌套调用，记录符号身份、值与源区间。
2. 比较全标注、可推导及冲突函数。递归正例先用已支持的显式签名，再用具备确定约束的调用链检查推导。无锚点的返回循环仅验证编译阶段，防止错误放行后真跑无限递归。修复限最早出错的推导、绑定或产物层。
3. 分开回放 `.as` 顶层尾表达式、普通 Auto 顶层语句与 `main` 共存、仅 `main` 以及窄 entry-unit 同形输入。核实际入口 def id、返回值与副作用。`main()` 无值返回保留 Unit。单列旧债可复现范围，不统一改写尾表达式。

**路线交接**　向 A06b、A06c 交可重放的函数值和未定型负例。普通函数与 AGE 事件入口的差异只移交 M4 的事件侧，普通入口回归在本案修复。合入后更新 [W3 语言排期](../design/strategy/v06-m3-wave3-language.md#a06a) 和总表链接。

### 规范增量

下列为拟交付增量。复审按实际变更核对文档路径和影响字段，同一规范分段接续，实跑数字留在本计划。

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-test-case/language-feature-matrix.md` | LFM-02/03/08 从单点示例补至跨调用推导、递归、互递归和入口分层 | 消除旧 1359 指向的函数缺例 | AC-01、AC-02、AC-03 |
| SD-02 | modify | `docs/specs/auto-av/language-parity.md` | §6 单态签名合同补充终止条件、源诊断和脚本入口引用 | 区分返回推导与入口选择 | AC-01、AC-03 |

## 6. 测试设计

以下均为待执行项。先重放原例，再做可区分错误实现的对照。下列命令列出一个原例及完整公共组。按同一命令替换 Case 和目标，在独立子进程使用本次清单的工具。首次失败先保存原结果，修复后重建清单并换用新输出目录。

| 编号 | 输入与入口 | 必须观察到的结果 | 验收 |
|---|---|---|---|
| V-01 | 原型取 `1080.forward-decl`。局部内值 2、外值 40，出块后合并。删除唯一定义再用 | 得到 42，删定义在原引用报 `resolve/source.undefined`。调换声明次序不能把内层绑定泄漏给外层 | AC-01 |
| V-02 | `add(add(10,12),20)` 与显式签名对照。重放 `inference-conflict`、`inference-unconstrained`，另构造两条返回路径类型相反 | 合法值 42。冲突或无约束按 `resolve/source.inference` 核首诊和位置。仅改变未走到的分支也须在编译时检测 | AC-01 |
| V-03 | 以 `fact(5)`、`is_even(6)` 和 `is_even(5)` 对比直接调用、函数值、互换定义。只改变递归基例的返回值 | 阶乘 120，奇偶分别真、假。以 0 和 1 核基例。把阶乘基例返回值从 1 改为 2，比较 fact(4) 从 24 到 48，排除常量输出或两个函数都调用自身 | AC-02 |
| V-04 | 无返回类型且只相互返回调用结果的两个函数，另加有确定解的对照链 | 未约束循环在编译预算内具名拒绝，无后端调度。有解链正常结束，无默认为 int 的兜底 | AC-02 |
| V-05 | `legacy.03_variables.001_var`、尾 if、顶层与 `main` 各写一个标记。用普通 Auto 及 entry-unit 分开编译 | 原变量例尾值 3。普通 Auto 有顶层时只走脚本入口，仅声明时按 `main`。窄入口冲突仍为 `source.entry-ambiguous`，无重复副作用 | AC-03 |

```powershell
$P = "D:/autostack/plan-artifacts/plan-1362"
$groups = @('case-av-language-parity', 'case-ac-language-parity', 'case-a2r-language-parity')
cargo t @groups --prepare-only --out "$P/prepare"
if ($LASTEXITCODE -ne 0) { throw "prepare failed" }
pwsh -NoProfile -Command {
    param($root, $caseId, $lane)
    $m = Get-Content -Raw -LiteralPath "$root/prepare/prepared.json" | ConvertFrom-Json -AsHashtable
    $rows = @($m.invocations | Where-Object target -eq $lane)
    if ($rows.Count -ne 1 -or !$rows[0].tool_env.AUTO_FIXED_CASE_PARENT) { throw "missing case entry" }
    $env:AUTO_TEST_DOMAIN = $rows[0].domain
    foreach ($item in $rows[0].tool_env.GetEnumerator()) {
        [Environment]::SetEnvironmentVariable($item.Key, $item.Value, "Process")
    }
    & $env:AUTO_FIXED_CASE_PARENT identity-inventory --suite $rows[0].suite
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    & $env:AUTO_FIXED_CASE_PARENT run --suite $rows[0].suite --case $caseId --target $lane --out "$root/seed-$lane-$caseId"
    exit $LASTEXITCODE
} -Args $P,"av.parity.1080.inference-conflict","av"
if ($LASTEXITCODE -ne 0) { throw "record seed failure before continuing" }
cargo t @groups --run-prepared "$P/prepare/prepared.json" --out "$P/verify"
```

**职责组**　源侧用 `cargo t ace-source`。改语法、语义查询分别补 `ace-syntax`、`ace-semantics`。共享降层加 `ace-lowering ace-av ace-native ace-a2x`，单后端改动加对应组。具体命令按 [固定组清单](../../scripts/test-groups.toml) 取并集。开发先跑反例及受影响完整组，复审定向核实，合入前在冻结提交验证并集。批量窗口与其他 Agent 错开。

按修改前后各自对应的清单核对 Case、check、recipe、源码和预期哈希。核对每组 `report.json` 与驱动 `results.json`，AV、直接 AC 与 A2R 各自证明结果和拒绝，A2R 成功例需真实 rustc 和产物输出。未执行和跳过单列，首次失败与隔离重放并存。保留原样本、预算和平台条件。分别记录发现、执行、排除数与准备、发现、运行、清理和总耗时。

## 7. 验收标准

- AC-01 · work · 作用域与返回推导在三个适用入口有正反例，签名、首诊及位置与对照相符。
- AC-02 · work · 递归与互递归得到可辨结果，无解循环有界。函数值与直接调用的差异均有归因和处理。
- AC-03 · work · 入口矩阵逐行留存并回判 D-1144-02。仅在原失败行逐条重放成功后更新其状态。
- AC-04 · review · 独立沿 §2 路径复核 V 项和负控，核原有诊断与范围、告警、格式、遗漏、债务和 SD 对应关系。承诺内的失败或缺证未解决则保持执行中。
- AC-05 · merge · 冻结并集及子项可对账，合入与规范落点同版。核对批量台账、归档、链接、材料归属和清理。

## 8. 执行步骤

确认实施后用 `D:/autostack/.wt/lang-1362/auto-lang`、`plan-1362-dev`，按组补 auto-down。登记 `$P` 的 owner、用途和状态。任务簿同步下列 ID 和依赖。正文进度留主检出，代码和测试在专树。

- [ ] T-01 · work · 无前置。核 `adapter.rs`、`infer.rs` 与历史 1080、1081、1164、1182，逐项列出 V-01～05 的签名、入口和预期，交 1363 基线（AC-01～03）。
- [ ] T-02 · work · 接 T-01。在 `06_functions/source-change.case.ad` 及需要的 `crates/core/tests/cases/` 源侧专测落实 V-01/02/04，按首败修复推导与作用域（AC-01、02）。
- [ ] T-03 · work · 接 T-01。复用 `plan1081_function_values.rs` 的真实输入，补公共直接调用与函数值、声明顺序对照，核 V-03 和三端路径（AC-02）。
- [ ] T-04 · work · 接 T-02/03。用 `adapter.rs` 入口选择和脚本实跑核 V-05，补原形反例并区分窄入口，交 1364（AC-03）。
- [ ] T-05 · work · 汇齐 T-01～T-04。按 §6 复验完整职责组和消费者，回填 V 项、首败、重放、采用提交及未验边界，起草 SD 增量，核 AC-01～03。
- [ ] T-06 · review · 接 T-05。独立复核 §5～7 及真实差异，填规范影响和 §9，核 AC-04。
- [ ] T-07 · merge · 接复审通过的候选。冻结并验受影响并集，合入、沉淀规范与交接、归档本计划。先经 wt-guard，再清理专树和已对账材料并刷新登记，核 AC-05。

## 9. 复审记录

2026-12-16 · stage: new · PLAN-1362 r1 · outcome: pass · next: work（确认实施后从 T-01 开始）。本次只核对计划依据、源文件、固定组与依赖。未执行产品测试，独立终审待办。

## 10. 待澄清事项

普通 Auto 与 entry-unit 已有不同规则。若旧脚本样本无法归入任一已交付 profile，由入口维护者给出最小源码、扩展名、期望值与判定，确认后再改该项。
