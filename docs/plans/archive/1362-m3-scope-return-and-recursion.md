---
plan_id: PLAN-1362
status: archived
feature_name: M3 W3 A06a · 作用域、返回推导与递归调用
author: [Codex]
created_at: 2026-12-16
updated_at: 2026-12-17
plan_revision: 1
supersedes_spec_components: [docs/specs/auto-av/language-parity.md, docs/specs/auto-test-case/language-feature-matrix.md]
new_spec_components: []
touched_goals: [GOAL-001, GOAL-003]
affects: [auto-av, auto-ac, auto-test-case]
current_step: 7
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

依据 [Design 78 §9](../../design/78-v06-aace-and-product-architecture.md#m3-wave3-language)、[M3 W3 总表](../../design/strategy/v06-m3-delivery-roadmap.md#wave-3)、[A06a 分工](../../design/strategy/v06-m3-wave3-language.md#a06a)、[仓库概览](../../specs/overview.md)和[语言矩阵](../../specs/auto-test-case/language-feature-matrix.md) LFM-02、03、08、11。专项合同见 [language-parity](../../specs/auto-av/language-parity.md)、[source-entry-unit](../../specs/auto-ac/source-entry-unit.md)、[script-entry-and-result-observation](../../specs/auto-ac/script-entry-and-result-observation.md)。

取材于本仓 `fe9e44d049`，已含 A01、A04、A05 和 Q1。`infer.rs` 由调用点约束参数，函数体尾值和显式返回共同约束结果，有迭代上限。1080 已有不一致和无约束反例。`crates/av/tests/cases/plan1081_function_values.rs::fn_value_recursive_and_mutual` 已以函数值运行阶乘和奇偶互递归。尚须把相同判据带到公共三端。`D-1144-02` 的旧记录早于 1164、1182 的入口交付。

**并行与授权**　可独立启动。持有 `infer.rs` 和本计划新例。给 [PLAN-1363](../1363-m3-call-defaults-and-closures.md)、[PLAN-1364](../1364-m3-generic-constraint-composition.md) 交签名与诊断对照，若需修改 `resolve.rs`，与 1363 约定先后。

本轮授权限 auto-lang 分析及立项。实施前确认计划和采用版本，不改外仓。

## 5. 详细设计

1. 对照 `02_basics/syntax-bindings.case.ad`、`05_calls/binding-pipeline.case.ad` 与 `06_functions/source-change.case.ad`。在已纳入 suite 的 `source-change` 文件追加独有 ID。覆盖内外同名、块退出复原、不可见分支局部和嵌套调用，记录符号身份、值与源区间。
2. 比较全标注、可推导及冲突函数。递归正例先用已支持的显式签名，再用具备确定约束的调用链检查推导。无锚点的返回循环仅验证编译阶段，防止错误放行后真跑无限递归。修复限最早出错的推导、绑定或产物层。
3. 分开回放 `.as` 顶层尾表达式、普通 Auto 顶层语句与 `main` 共存、仅 `main` 以及窄 entry-unit 同形输入。核实际入口 def id、返回值与副作用。`main()` 无值返回保留 Unit。单列旧债可复现范围，不统一改写尾表达式。

**路线交接**　向 A06b、A06c 交可重放的函数值和未定型负例。普通函数与 AGE 事件入口的差异只移交 M4 的事件侧，普通入口回归在本案修复。合入后更新 [W3 语言排期](../../design/strategy/v06-m3-wave3-language.md#a06a) 和总表链接。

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

**职责组**　源侧用 `cargo t ace-source`。改语法、语义查询分别补 `ace-syntax`、`ace-semantics`。共享降层加 `ace-lowering ace-av ace-native ace-a2x`，单后端改动加对应组。具体命令按 [固定组清单](../../../scripts/test-groups.toml) 取并集。开发先跑反例及受影响完整组，复审定向核实，合入前在冻结提交验证并集。批量窗口与其他 Agent 错开。

按修改前后各自对应的清单核对 Case、check、recipe、源码和预期哈希。核对每组 `report.json` 与驱动 `results.json`，AV、直接 AC 与 A2R 各自证明结果和拒绝，A2R 成功例需真实 rustc 和产物输出。未执行和跳过单列，首次失败与隔离重放并存。保留原样本、预算和平台条件。分别记录发现、执行、排除数与准备、发现、运行、清理和总耗时。

## 7. 验收标准

- AC-01 · work · 作用域与返回推导在三个适用入口有正反例，签名、首诊及位置与对照相符。
- AC-02 · work · 递归与互递归得到可辨结果，无解循环有界。函数值与直接调用的差异均有归因和处理。
- AC-03 · work · 入口矩阵逐行留存并回判 D-1144-02。仅在原失败行逐条重放成功后更新其状态。
- AC-04 · review · 独立沿 §2 路径复核 V 项和负控，核原有诊断与范围、告警、格式、遗漏、债务和 SD 对应关系。承诺内的失败或缺证未解决则保持执行中。
- AC-05 · merge · 冻结并集及子项可对账，合入与规范落点同版。核对批量台账、归档、链接、材料归属和清理。

## 8. 执行步骤

确认实施后用 `D:/autostack/.wt/lang-1362/auto-lang`、`plan-1362-dev`，按组补 auto-down。登记 `$P` 的 owner、用途和状态。任务簿同步下列 ID 和依赖。正文进度留主检出，代码和测试在专树。

- [x] T-01 · work · 无前置。核 `adapter.rs`、`infer.rs` 与历史 1080、1081、1164、1182，逐项列出 V-01～05 的签名、入口和预期，交 1363 基线（AC-01～03）。[✅ 2026-12-17：3 端首跑 42 项中 38 PASS / 4 FAIL；core/AV 定向基线绿灯]
- [x] T-02 · work · 接 T-01。在 `06_functions/source-change.case.ad` 及需要的 `crates/core/tests/cases/` 源侧专测落实 V-01/02/04，按首败修复推导与作用域（AC-01、02）。[✅ 2026-12-17：V-01/02/04 三端首跑全绿；新 core HIR/首诊断言 10/10]
- [x] T-03 · work · 接 T-01。复用 `plan1081_function_values.rs` 的真实输入，补公共直接调用与函数值、声明顺序对照，核 V-03 和三端路径（AC-02）。[✅ 2026-12-17：AV/A2R 首跑绿；直接 AC 两处 `mn.unsupported.call` 由零捕获空环境 ABI 修复，定向重放绿]
- [x] T-04 · work · 接 T-02/03。用 `adapter.rs` 入口选择和脚本实跑核 V-05，补原形反例并区分窄入口，交 1364（AC-03）。[✅ 2026-12-17：A2R/直接 AC 入口角色修复；并存入口三端定向重放绿，`.as`/Unit/matrix 首跑绿；待最终冻结并集与 D-1144-02 逐行收据]
- [x] T-05 · work · 汇齐 T-01～T-04。按 §6 复验完整职责组和消费者，回填 V 项、首败、重放、采用提交及未验边界，起草 SD 增量，核 AC-01～03。[✅ 2026-12-17：冻结 `989df672fb`；四职责组/三端结果与 V-01～05、D-1144-02 逐行、SD-01/02 均入 §9；AV 两条既有 torch ERROR 隔离重放 PASS 并保留首红。]
- [x] T-06 · review · 接 T-05。独立复核 §5～7 及真实差异，填规范影响和 §9，核 AC-04。[✅ 2026-12-17：`review-1362 subagent` 在冻结 `989df672fb` 上独立 final pass，AC-01..04 成立；合并前 master 前进 docs-only `f057fbcdbe`，专树 range-diff 两提交 `=` 后重绑到 `8dba699e55`，独立 delta pass 仍为 final pass；[正式复审](../../reviews/plan-1362.md) 作为 docs-only 提交 `c47d7b6027`→`2ca8446686`。]
- [x] T-07 · merge · 接复审通过的候选。冻结并验受影响并集，合入、沉淀规范与交接、归档本计划。先经 wt-guard，再清理专树和已对账材料并刷新登记，核 AC-05。[✅ 2026-12-17：受审实现经 range-diff `=` 重放为 `8dba699e55`，独立复审 delta pass 绑定该提交；`git merge --ff-only` 将 master `f057fbcdbe` 快进至 `2ca8446686`。两处规范同版落地，W3 路线/总表及交付报告更新，本计划归档。wt-guard 对 auto-lang、auto-down 均 clean 后移除两树、已合分支和空组目录；`plan-artifacts/plan-1362/` 7523 文件 / 1,724,008,517 字节在证据折叠后整目录删除，登记已移 deleted 并 verified_absent。]

## 9. 复审记录

2026-12-16 · stage: new · PLAN-1362 r1 · outcome: pass · next: work（确认实施后从 T-01 开始）。本次只核对计划依据、源文件、固定组与依赖。未执行产品测试，独立终审待办。

2026-12-16 · stage: work · PLAN-1362 r1 · outcome: in_progress · 用户以“完成计划1362”授权实施；采用 master `e88df8c59b`，实施树 `D:/autostack/.wt/lang-1362/auto-lang`、分支 `plan-1362-dev`；auto-down 兄弟 `48cd962`。材料唯一范围 `D:/autostack/plan-artifacts/plan-1362/`。从 T-01 开始。

2026-12-17 · stage: work · PLAN-1362 r1 · outcome: first-fail recorded · T-01～T-04 实施中。基线准备：`cargo t case-av-language-parity case-ac-language-parity case-a2r-language-parity --prepare-only --out $P/seed-prepare`，exit 0，准备 682.136s，prepared 3 invocation；`auto-case lint` exit 0（47 文件 / 786 Case），`identity-inventory` 2991 检查（RUN 2645 / SKIP 346，AV 718、ac-direct 603、A2R 635 RUN）。首轮新例三端：38 PASS / 4 FAIL（`$P/seed-new-cases-summary.json`）：

- `av.parity.1362.entry-script-coexists-main`：AV PASS（exit 42 + `script/declared/7`）；直接 AC FAIL，真实 PE exit 7（期望 42）；A2R FAIL，真实 stdout `declared\nvalue:7\n`（期望 `script\ndeclared\n7\nvalue:42\n`）。首败归因：`MnDriver` 与 `SemanticView::entry_language` 仍按声明名选择 `d_main`，只有 AV 按 `auto_language_entry_def_id` 的角色选择 `d___script__`。
- `av.parity.1362.recursion-direct-and-value`：AV/A2R PASS；直接 AC FAIL，`mn.unsupported.call: a closure body is invoked through its closure value, never directly`。首败归因：命名函数同时被直接调用/作值使用时，原生 closure ABI 为它声明空环境，但直接 `Call` 没有物化该环境参数。
- `av.parity.1362.mutual-recursion-swapped-value`：AV/A2R PASS；直接 AC FAIL，同 `mn.unsupported.call`（互换定义顺序且两端有直接调用/函数值混用）。
- 其余 11 个新例（作用域遮蔽/复原/删除定义、嵌套推导、返回冲突、无锚点环、基例变更、推导递归链、`.as` 尾值、Unit main）三端均 PASS；新增 AV 单元 `plan1362_*` 7/7、core 源侧专测 10/10 PASS（二者为修复前基线；源侧首轮 3 个 oracle 写法问题已按真实 HIR 身份/消息修订并重跑绿，不记为产品失败）。

待复核修复：`crates/a2x-core/src/semantic_view.rs` 按角色选 `__script__`；`crates/native/src/driver.rs` 以同一规则选择 `d___script__`；`crates/native/src/closures_lower.rs` 对零捕获命名函数同时作直接调用/值时的空环境 ABI 做调用点物化与释放，捕获型闭包直接调用仍拒。下一步：更新后的三端准备、定向重放、固定职责组、提交后复审。

2026-12-17 · stage: work · PLAN-1362 r1 · outcome: execution_ready · 冻结实施提交 `989df672fb6e882097bfeca3dde5df106b5c3da6`（parent `e88df8c59befe371819af3f03cd69bf55cfbb72a`）只含本计划修改：`SemanticView::entry_language` 按角色选 `__script__`；`MnDriver::effective_language_entry` 对 Language arm 的 `d_main` 转发到同一角色 helper；`closures_lower` 接受空环境 import 的直接调用，并在直接调用点为该次调用物化空环境、零初始化 stack Cell、调用后释放自己的引用（非空捕获环境仍拒绝）。没有改 `infer.rs`/`resolve.rs`：作用域与推导既有行为由新增三端及源侧 HIR/首诊断言锁住。采用 Windows x64 MSVC，Rust 1.98.0；auto-down 只经组内兄弟解析。

**V 项与首败闭环**

- V-01：`av.parity.1362.scope-shadow-restored` / `scope-reordered-no-leak` / `scope-undefined-after-block` 三端 PASS。`crates/core/tests/cases/plan1362_scope_return_recursion.rs` 断言两个 `x` 是不同 LocalId，声明区间分别为 `x = 2`、`x = 40`，块内/块外读各归其 binding；删外层定义后错误在原后块引用，`Stage::Bind`、`source.undefined`。reorder 不泄漏。首跑 6 个正例 + 3 个负例已绿。
- V-02：`av.parity.1362.inference-nested-calls`（42）和 `inference-return-conflict`（三端 `resolve/source.inference`）PASS；core 断言冲突实参首诊在原调用 `add(true, false)`、未约束形参在 `a`、相反返回类型在 `choose` 签名并报 `bInt`/`bBool`；`pick(true)` 只走 int 路径仍编译期拒绝。原 `av.parity.1080.inference-conflict` / `inference-unconstrained` 在最终三端也 PASS（本计划首败由此前基线日志保留；未改其 oracle）。
- V-03：`recursion-direct-and-value`、`recursion-base-one`（fact(4)=24）、`recursion-base-two`（仅基例 1→2，fact(4)=48）、`mutual-recursion-swapped-value`、`inferred-recursion-chain` 三端 PASS。AV 单元另核直接/函数值、交换声明序、混合入口、无锚点互递归有界 `bind/source.inference`。首败为直接 AC 两例 `mn.unsupported.call`；第一次修复后 `work2-ac-*` 又暴露 `mn.resource.collections-live: invalid=8/19`，root cause 是 `mn_coll_env_commit` 读未初始化 stack Cell 的旧 owning bits；零初始化后临时原生观测测试 invalid/arena_invalid/live/bytes 全 0，`work3-ac-*` 两例 PASS（1588/1286ms），最终冻结报告 590/637ms 且观测账本通过。临时调试测试未入库。
- V-04：`inference-unanchored-cycle` 三端 `resolve/source.inference`；core 在有界 <10s 内完成、诊断点名 `left`、没有 `source.type-mismatch`/默认 int。`inferred-recursion-chain` 共用例与 AV 单元检查有具体基例的自递归、互递归经 main 的确定调用链真实执行；有解时仍须结果等于 120/奇偶真值，不是常量或两函数自呼。
- V-05：`.as` 顶层尾值 `entry-as-tail-value`、普通 Auto `entry-script-coexists-main`、声明-only Unit `entry-unit-main` 三端最终全 PASS。并存例实际 stdout：AV `script\ndeclared\n7\n` 且 exit 42；A2R 再加 `value:42\n`；直接 AC 真实 PE exit 42；声明的 `main()` 返回 7 且只由脚本在源码位置调用一次。A2R 生成物实查 `manifest.json.entry="main"`/`entry_fn="fn___script__"`，`main.rs` 调 `generated::fn___script__()`，`generated.rs` 保留 `fn_main()` 与脚本体。core 断言 ordinary Auto 的 `auto_language_entry_def_id` 为 `d___script__`、声明 def id `d_main` 仍在、仅声明仍 `d_main`；`SourceProfile::EntryUnit` 同形仍 `Stage::Bind/source.entry-ambiguous`。首败 A2R stdout `declared\nvalue:7\n`、AC exit 7，修复后定向与最终均绿。

**D-1144-02 逐行回判**　原失败行集合从历史提交 `b7fc1281ea` 的 `skip-issue:"D-1144-C3"` 恢复（`$P/d1144-02-rows.json`）；旧债记录已于 2026-11-30 由 PLAN-1163 T-03 标 CLOSED，本计划只逐行重放、不改无关债。最终冻结三端每行均 PASS，括号为 AV/直接 AC/A2R 的 `duration_ms`：

| 原失败 Case | 结果（ms） |
|---|---|
| `legacy.04_control_flow.001_if_true` | PASS（1357 / 773 / 733） |
| `legacy.04_control_flow.002_if_false` | PASS（926 / 939 / 689） |
| `legacy.03_variables.001_var` | PASS（1160 / 1474 / 629） |
| `legacy.03_variables.002_var_assign` | PASS（1040 / 1098 / 584） |
| `legacy.03_variables.003_var_mut` | PASS（958 / 934 / 650） |
| `legacy.03_variables.005_let_binding` | PASS（1012 / 899 / 542） |
| `legacy.04_control_flow.007_asn_upper` | PASS（1022 / 930 / 641） |
| `av.parity.1080.named-args-reordered` | PASS（944 / 669 / 468） |

原推断反例最终亦三端 PASS：`1080.inference-conflict` AV 1272 / AC 147 / A2R 58ms；`1080.inference-unconstrained` AV 847 / AC 119 / A2R 31ms。D-1144-02 旧首败是历史 `verify.no-return-path`，本计划首败清单保留在初次新例日志；不把 skip/NOT_RUN/条件排除计作 PASS。

**最终冻结固定组并集**　在提交 `989df672fb` 的干净专树，2026-12-17 01:20 检查机器 PID 占用为空；`cargo t ace-source ace-av ace-a2x ace-native case-av-language-parity case-ac-language-parity case-a2r-language-parity --prepare-only --out $P/final-prepare` exit 0，准备 **961.347s**，7 invocations，manifest `source_state=d0d5acc7fb866fca3064dbfded308c26517048a8ef454e408736147e3bf51c29`、`debug_tools=false`（工具 profile 来自仓库 test-governance/toolchains.json，Windows x64 MSVC）。随后空闲检查为空，`--run-prepared $P/final-prepare/prepared.json --out $P/final-run --timings` 产出全部结果；外层墙钟 726.234s、驱动 `wall_seconds=724.095s`。结果文件 `$P/final-run/results.json`：

| 组 | 结果 | 已执行/通过 | 排除/跳过 | 发现/执行秒 |
|---|---:|---:|---:|---:|
| `ace-source` | PASS | 1426/1426 | excluded 1（ignored） | 1.411 / 12.907；总 14.352 |
| `ace-av` | PASS | 2574/2574 | excluded 1 | 5.859 / 217.035；总 224.654 |
| `ace-a2x` | PASS | 713/713 | excluded 15 | 17.697 / 78.646；总 97.860 |
| `ace-native` | PASS | 540/540 | 0 | 16.003 / 64.077；总 80.104 |
| `case-av-language-parity` | FAIL（环境首红） | 718 executed，716 PASS | 346 SKIP、2 ERROR、1927 未选 | body 115.969；总 125.890 |
| `case-ac-language-parity` | PASS | 603/603 | 346 SKIP、2042 未选 | body 75.956；总 84.790 |
| `case-a2r-language-parity` | PASS | 635/635 | 346 SKIP、2010 未选 | body 75.115；总 92.951 |

`case-av-language-parity` 的 2 个 ERROR 是既有 PyTorch 外部调用墙钟敏感项：`py.slicing.1127.numpy-torch`（7495ms，`av.resource.execution-wall: foreign call exceeded wall budget`）与 `py.float-args.1129.torch-lr-computed`（7779ms，同码 `console preparation exceeded wall budget`），不是 FAIL 也未充 PASS。首红完整保留。机器空闲后以同一冻结 prepared manifest 单行隔离重放，两条均 PASS：结果 duration 2108ms、2665ms（`$P/final-replay-av/summary.json`），故归因为冷缓存/负载下墙钟预算，非本计划修改；组横幅仍记 FAIL 不冒绿。最终 `--timings` 汇总器在结果落盘后报 `fixed tests: 'suite'`（exit 2），上表秒数取自各 invocation `result.json` 的 `preparation.meter.wall_ms` / `execution.meter.wall_ms` / `invocation_seconds`；case 清理未独立计量（含于总秒数的残余驱动开销），最终准备与执行时段单独记录。`$P/final-evidence-summary.md` 是完整机读摘要的折叠文本，合并时随目录删除。

**新增 Rust 用例的实际执行秒（nextest `exec_time`，全部 ok、全部 ≤10s）**

| 源侧 core 10 例 | 秒 | AV 7 例 | 秒 |
|---|---:|---|---:|
| block_shadow_keeps_two_local_identities_and_ranges | 0.1460 | block_shadow_and_reordered_declarations_run_42 | 0.0976 |
| conflicting_call_sites_pin_first_bad_site | 0.1490 | nested_untyped_calls_match_explicit_signatures | 0.0985 |
| conflicting_return_paths_are_rejected_at_compile_time | 0.1493 | anchored_return_chain_runs_while_unanchored_cycle_rejects | 0.1258 |
| deleted_outer_binding_reports_the_original_reference | 0.2150 | factorial_direct_and_value_bodies_are_real_recursion | 0.1236 |
| entry_unit_coexistence_remains_ambiguous | 0.1453 | inferred_recursive_functions_execute_their_fixed_points | 0.1335 |
| nested_untyped_calls_and_explicit_control_compile | 0.1437 | mutual_recursion_direct_value_and_swapped_order_agree | 0.1199 |
| ordinary_auto_entry_role_is_selected_without_renaming_main | 0.1344 | unanchored_mutual_recursion_has_no_runnable_output | 0.1184 |
| return_chains_with_a_concrete_anchor_compile | 0.1498 | **a2x-core 1 例** | **0.2194** |
| unanchored_return_cycle_is_rejected_with_a_bounded_budget | 0.1358 | a2r_language_entry_selects_coexisting_script_role | 0.2194 |
| unconstrained_parameter_names_its_source_site | 0.1293 | — | — |

所有上述名字前缀为：core `ace-core::conformance$plan1362_scope_return_recursion::plan1362_`、AV `ace-av::conformance$plan{1080_calls_binding,1081_function_values}::plan1362_`、a2x-core `ace-a2x-core::conformance$plan1362_entry_role::plan1362_`。最终原始 per-test 项在 `$P/final-run/{0,1,2}/result.json.results`。

**新增 14 个语料 Case × 三端实际 duration_ms（最终冻结均 PASS、上限 1305ms < 10s）**

| Case（前缀 `av.parity.1362.`） | AV | 直接 AC | A2R |
|---|---:|---:|---:|
| `scope-shadow-restored` | 958 | 872 | 746 |
| `scope-reordered-no-leak` | 1025 | 1234 | 1085 |
| `scope-undefined-after-block` | 990 | 162 | 34 |
| `inference-nested-calls` | 1215 | 871 | 633 |
| `inference-return-conflict` | 1262 | 120 | 30 |
| `inference-unanchored-cycle` | 860 | 149 | 28 |
| `recursion-direct-and-value` | 837 | 590 | 700 |
| `recursion-base-one` | 856 | 1244 | 564 |
| `recursion-base-two` | 815 | 1305 | 596 |
| `mutual-recursion-swapped-value` | 969 | 637 | 620 |
| `inferred-recursion-chain` | 1011 | 939 | 736 |
| `entry-as-tail-value` | 1138 | 903 | 651 |
| `entry-script-coexists-main` | 995 | 1253 | 1009 |
| `entry-unit-main` | 967 | 925 | 934 |

SD-01/SD-02 已按实际落地于 `docs/specs/auto-test-case/language-feature-matrix.md` 与 `docs/specs/auto-av/language-parity.md` §6.6；spec 中归档路径待 merge。已知边界：Linux lane 未在 Windows 跑；`__script__` 为保留名；非空捕获闭包体直接调用仍拒（静态准入保留）；本机 AV 两条既有 torch 墙钟首红按环境归因且有隔离绿，不声称整组横幅全绿。AC-01～03 work 证据闭合，AC-04 交独立复审，AC-05 留 merge。

2026-12-17 · stage: review · PLAN-1362 r1 · outcome: pass · reviewer: `review-1362 subagent`（独立于实施） · scope: final · 初审 reviewed_commit `989df672fb6e882097bfeca3dde5df106b5c3da6`，重绑最终 reviewed_commit `8dba699e55850fa9bedefdc801fbde38015a3690` · worktree `D:/autostack/.wt/lang-1362/auto-lang` @ `plan-1362-dev`，初审 base `e88df8c59b`；合并前默认分支前进 docs-only `f057fbcdbe`，`git range-diff e88df8c59b..3640bfa786 f057fbcdbe..c47d7b6027` 两提交均 `=`，`989df672fb..8dba699e55` 整树只改无关 `docs/design/strategy/v06-m3-{delivery-roadmap,wave2}.md`，`crates docs/specs` 等构建输入 diff 为空；复审者独立核后把 final pass 重绑新提交，无重跑需要（代码/测试/规范/依赖/配置树一致）。正式 [review](../../reviews/plan-1362.md) 是 `docs/reviews/plan-1362.md`（原 docs-only `c47d7b6027`，重绑提交 `2ca8446686`；不改 reviewed_commit）。AC-04 成立：沿 §2 路径独立复核三个产品修复的共同根因、V-01～05、反例/正例、首败与修复链、首次失败与隔离重放、HIR/低层 ABI 与三端产物；没有阻塞性代码缺陷、漏项或 workaround。冻结最终并集记录保持诚实：四职责组及 AC/A2R 组 PASS，AV 组因两条既有 PyTorch 墙钟 ERROR 横幅 FAIL 且单独重放 PASS（环境归因，不充整体绿）。SD-01/SD-02 与规范实际段落相符；`supersedes_spec_components` 两项、`new_spec_components` 空、`touched_goals: [GOAL-001, GOAL-003]`。F-01 为新增 hunk 的 rustfmt 风格、仅非阻塞观察，不要求重开实现提交；新文件已 cargo/rustfmt clean，`git diff --check` 空，无新增告警/调试打印。未执行边界：Linux 专用环境、非空捕获闭包直接调用的运行（静态拒绝）、旧命名/尾推断例的独立复跑（最终并集已覆盖）。所有 work-owned 项由本次 verdict 闭合，AC-05 交 merge owner；下一步：merge（归档、规范落点同版、材料清理、总表/路线链接、批量台账核对）。

2026-12-17 · stage: merge · PLAN-1362 r1 · outcome: pass · next: none · final: archived（T-01..T-07 7/7）。合并 preflight：master 已在审查期间前进 `f057fbcdbe`，专树干净地重放原实现 `989df672fb`→`8dba699e55850fa9bedefdc801fbde38015a3690`、正式复审 docs-only `3640bfa786`→`c47d7b6027`，`git range-diff e88df8c59b..3640bfa786 f057fbcdbe..c47d7b6027` 两提交均 `=`；新旧实现整树仅差 `docs/design/strategy/v06-m3-{delivery-roadmap,wave2}.md` 两处既有 master 文档更新，`crates docs/specs` 及其他构建输入 diff 为空。独立 review 重核后把 final pass 绑定到 `8dba699e55` 并接受按未变输入复用证据；正式 [review](../../reviews/plan-1362.md) 更新提交 `2ca8446686`。`git merge --ff-only plan-1362-dev` exit 0，将 master 从 `f057fbcdbe` 快进到 `2ca84466863cd2a8afee047a2865212fbe501a31`；`8dba699e55` 的 12 文件 +1324/−13 交付与 `docs/specs` 两文件随该 landing 同版在 master，后续只新增正式 review 文档。canonical 核验：`language-parity.md` SHA-256 `7ff7f7833a3e4dff3d3b2f52faf3bb8b7fcb130c51cd296e49ea3d3c83014f88`、`language-feature-matrix.md` `633d7857584d2c856ccf87ca9640b97781986d8cf2bfdf92c91d5943b220f883`、`docs/reviews/plan-1362.md` `4de70895f22e9c26d95748a0a12aa1abfb85a4b81c4058657071277bbed027a5`、[交付报告 `docs/reports/plan-1362.md`](../../reports/plan-1362.md) `a499acb4ac1cfbc6c5aee11c4c68bc858cc8bc7faf1baf5f6777e10efd4c3fd2`，均已核（report 为该路径的新增文件）。W3 [语言路线](../../design/strategy/v06-m3-wave3-language.md) 与 [交付总表](../../design/strategy/v06-m3-delivery-roadmap.md) 的 A06a 行/头部状态已更新为归档链接和交付事实，其他七案与整波未冒记完成；本计划正文相对链接已按 `archive/` 深度改为 `../../design`、`../../specs`、`../../reviews`、`../../reports`、`../../../scripts`、`../1363`、`../1364`，archive 目标存在。

清理回执：`pwsh -NoProfile -File D:/autostack/wt-guard.ps1` 对 `D:/autostack/.wt/lang-1362/auto-lang` 和 `.../auto-down` 均 exit 0 输出 clean；确认两树 HEAD、clean 状态和已合 ancestry 后，`git worktree remove` 两树成功（专树 38.61s）、`git branch -d plan-1362-dev` 成功（was `2ca8446686`）、`D:/autostack/.wt/lang-1362` 为空后删除，分支/worktree 已不存在。唯一计划材料目录 `D:/autostack/plan-artifacts/plan-1362/`（7523 文件、4327 目录、1,724,008,517 字节，含 prepared/run 中间物）在原始首败、重放、计时与身份证据已折叠进 §9/正式 review/报告后整目录删除，目录不存在；无具名 hold，无其他外部输出目录或活动件依赖，实施树构建缓存随 worktree 删除。`.retention/policy.json` 的 scope `plan-1362` 从 `scopes` 移到 `deleted_scopes`，记文件/字节数、`deleted_at=2026-12-17`、delivery `2ca8446686`、最终归档计划 SHA-256、`verified_absent=true`。Batch due check：上次台账 `last_covered_plan_id=1360`、covered `96a87a07883a`，此后交付 1361/1362；1362 非 10 倍数，A06a 单项不等于 W3 命名里程碑，故本 Plan 不触发批量，未替其他工单冒跑 `cargo t all`。

## 10. 待澄清事项

普通 Auto 与 entry-unit 已有不同规则。若旧脚本样本无法归入任一已交付 profile，由入口维护者给出最小源码、扩展名、期望值与判定，确认后再改该项。
