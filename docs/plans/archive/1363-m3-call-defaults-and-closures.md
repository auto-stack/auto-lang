---
plan_id: PLAN-1363
status: drafting
feature_name: M3 W3 A06b · 默认实参、调用求值与高阶闭包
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

# [PLAN-1363] M3 W3 A06b · 默认实参、调用求值与高阶闭包

## 0. 变更摘要

追踪显式实参和默认实参如何绑定、何时求值，以及同一闭包经参数转交后是否仍读写正确环境。补普通调用与借用相交的反例。

## 1. 目标

用户可省略带默认值的形参，显式覆盖不执行默认表达式。闭包转交、反复调用和退出时满足原有捕获与生命周期合同。

## 2. 架构方案

`crates/core/src/source/resolve.rs::fill_default_args` 负责补位，`closure_capture.rs::analyze_capture_uses` 记录使用，`resolve.rs::decide_capture` 决定捕获方式。沿调用实参、环境槽、MIR 调用和生成 Rust 到真实输出分别核验。

## 3. 技术栈

Rust、普通 Auto、函数值、闭包环境与 MIR 调用指令。普通开发基线为 Windows x64 MSVC。Linux 证据由专用 Linux 环境提供，Windows 不执行 Linux 或 WSL 用例。

## 4. 需求分析与背景调查

依据 [Design 78 §9](../design/78-v06-aace-and-product-architecture.md#m3-wave3-language)、[M3 W3 总表](../design/strategy/v06-m3-delivery-roadmap.md#wave-3)、[A06b 分工](../design/strategy/v06-m3-wave3-language.md#a06b)、[仓库概览](../specs/overview.md)和[语言矩阵](../specs/auto-test-case/language-feature-matrix.md) LFM-08、10、13。专项合同见 [language-parity](../specs/auto-av/language-parity.md)、[closure-environments](../specs/auto-av/closure-environments.md)、[native-closures-source](../specs/auto-ac/native-closures-source.md)、[shared-mutable-captures](../specs/auto-ac/shared-mutable-captures.md)。

取材于本仓 `fe9e44d049`，已含 A01、A04、A05 和 Q1。`crates/core/tests/cases/source_default_args_963.rs` 覆盖命名空位与非法依赖。`crates/av/tests/cases/default_args_963.rs` 数过 `d_main` 内 `d_seven` 调用。1080 有实参重排，1081 有高阶闭包。1168 的共享捕获在 AV/A2R 返回 63，直接 AC 保留有限域拒绝。

**并行与授权**　可先写显式签名对照。涉及签名补全的组合接 [PLAN-1362](1362-m3-scope-return-and-recursion.md) T-01，动公共解析文件前确认交回。本案写 `05_calls/named-arguments.case.ad`、`06_functions/references-closures.case.ad`。1359 已归档，借用闭包的同步部分由本案承接。

本轮授权限 auto-lang 分析及立项。实施前确认计划和采用版本，不改外仓。

## 5. 详细设计

1. 使用可观察的 `seven()` 和 `mark()` 分清绑定顺序、实参源码顺序、补位次数及显式覆盖。默认值依赖形参仍按已有限制拒绝。函数值丢失声明级默认信息与普通具名调用分开裁定。
2. 对普通函数、高阶参数、复制标量捕获和已支持的拥有捕获分别比较同一实例调用两次与两个新实例。闭包借入值不得在借用终止后仍可访问。只在原允许面测合法借用，在原拒绝面核原因。
3. 重用 1168 与 `nested-fn-capture`。把环境创建、调用、最后释放和中途报错分开记录。直接 AC 的 Borrow、Shared 等受限面不得放宽为任意编译失败。异步挂起、取消和 FFI 回调归 A08。

**路线交接**　向 A08 提供同步作用域和捕获的成功、非法逃逸、资源清理对照。与 [PLAN-1364](1364-m3-generic-constraint-composition.md) 共用 1168 的只读判据。合入后更新 [W3 语言排期](../design/strategy/v06-m3-wave3-language.md#a06b) 和总表链接。

### 规范增量

下列为拟交付增量。复审按实际变更核对文档路径和影响字段，同一规范分段接续，实跑数字留在本计划。

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-test-case/language-feature-matrix.md` | LFM-08/10 由单一默认实参与捕获样例补至组合调用和拒绝边界 | 分离求值顺序和环境别名 | AC-01、AC-02、AC-03 |
| SD-02 | modify | `docs/specs/auto-av/closure-environments.md` | 在现有环境生命周期上补高阶转交、同步借用和回收对照 | 明确环境持有者 | AC-02、AC-03 |

## 6. 测试设计

以下均为待执行项。先重放原例，再做可区分错误实现的对照。下列命令列出一个原例及完整公共组。按同一命令替换 Case 和目标，在独立子进程使用本次清单的工具。首次失败先保存原结果，修复后重建清单并换用新输出目录。

| 编号 | 输入与入口 | 必须观察到的结果 | 验收 |
|---|---|---|---|
| V-01 | 963 的 `twice(6)`、`twice(6,10)` 与命名空位。给默认函数加唯一标记 | 分别得 42、60，标记次数 1、0。空位按形参名补齐。AV 指令只在调用者求默认，真实副作用相符 | AC-01 |
| V-02 | 1080 的 `sub(b: mark(2), a: mark(1))`，以及重复名、漏必填、未知名和默认引用形参 | 顺序 2、1，返回 12。前三类报 `resolve/source.argument`，默认值非法引用形参报 `source.undefined`，均定位到源码且不执行标记 | AC-01 |
| V-03 | 1081 `closure-hof-capture`。同一加偏移闭包经函数参数调用两次，偏移 1 和 10 的实例交替调用输入 5 | 依次读到 6、15、6。改变偏移仅影响对应实例。资源捕获另核退出及错误分支的最后一次释放 | AC-02 |
| V-04 | 同步借用在作用域内消费的对照与逃逸变体，保留 `nested-fn-capture` | 适用范围内合法调用可观察原值。借用越界不得交付悬空值。嵌套函数仍按 `resolve/source.nested-fn-no-capture` 拒绝并定位外部局部 | AC-02、AC-03 |
| V-05 | `av.parity.1168.closure-shared-capture-counts` 与独立环境的近邻 | AV/A2R 得 63，直接 AC 原拒绝 `typecheck/mn.unsupported.capture`。独立环境不串写，共享者看到同一状态 | AC-03 |

```powershell
$P = "D:/autostack/plan-artifacts/plan-1363"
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
} -Args $P,"av.parity.1080.call-source-order","av"
if ($LASTEXITCODE -ne 0) { throw "record seed failure before continuing" }
cargo t @groups --run-prepared "$P/prepare/prepared.json" --out "$P/verify"
```

**职责组**　核心组 `cargo t ace-source ace-av`，触及共享调用或环境时补 `ace-lowering ace-native ace-a2x` 和 `case-ace-m1-closures-fn-912 case-ace-m1-closures-recovery-913`。涉及 ABI 时补 `ace-abi`。具体命令按 [固定组清单](../../scripts/test-groups.toml) 取并集。开发先跑反例及受影响完整组，复审定向核实，合入前在冻结提交验证并集。批量窗口与其他 Agent 错开。

按修改前后各自对应的清单核对 Case、check、recipe、源码和预期哈希。核对每组 `report.json` 与驱动 `results.json`，AV、直接 AC 与 A2R 各自证明结果和拒绝，A2R 成功例需真实 rustc 和产物输出。未执行和跳过单列，首次失败与隔离重放并存。保留原样本、预算和平台条件。分别记录发现、执行、排除数与准备、发现、运行、清理和总耗时。

## 7. 验收标准

- AC-01 · work · 形参绑定、求值轨迹与次数可分开验证，错误定位准确。
- AC-02 · work · 高阶调用环境隔离，合法持有、错误退出和最后所有者释放有真实观测。
- AC-03 · work · 区分逃逸、普通嵌套函数及直接 AC 已批准的拒绝，向 A08 交接可运行样本。
- AC-04 · review · 独立沿 §2 路径复核 V 项和负控，核原有诊断与范围、告警、格式、遗漏、债务和 SD 对应关系。承诺内的失败或缺证未解决则保持执行中。
- AC-05 · merge · 冻结并集及子项可对账，合入与规范落点同版。核对批量台账、归档、链接、材料归属和清理。

## 8. 执行步骤

确认实施后用 `D:/autostack/.wt/lang-1363/auto-lang`、`plan-1363-dev`，按组补 auto-down。登记 `$P` 的 owner、用途和状态。任务簿同步下列 ID 和依赖。正文进度留主检出，代码和测试在专树。

- [ ] T-01 · work · 无前置。比对 963 的 core、AV、native、a2x-worker 测试和 1080/1081 的原输出，按 V-01～05 划定每端适用性（AC-01～03）。
- [ ] T-02 · work · 接 T-01 与 1362 的签名对照。补 `05_calls/named-arguments.case.ad` 和 `default_args_963.rs` 的次数断言，复现后按需修复 `fill_default_args`，核 V-01/02（AC-01）。
- [ ] T-03 · work · 接 T-01。在 `06_functions/references-closures.case.ad` 和 `crates/av/tests/cases/plan1081_function_values.rs` 补 V-03/04，核环境身份和同步借用，定位首个错误层（AC-02、03）。
- [ ] T-04 · work · 接 T-02/03。串联高阶函数与已支持的具名默认调用，重放 V-05 与原拒绝，核共享状态和退出，给 A08 留复现命令（AC-02、03）。
- [ ] T-05 · work · 汇齐 T-01～T-04。按 §6 复验完整职责组和消费者，回填 V 项、首败、重放、采用提交及未验边界，起草 SD 增量，核 AC-01～03。
- [ ] T-06 · review · 接 T-05。独立复核 §5～7 及真实差异，填规范影响和 §9，核 AC-04。
- [ ] T-07 · merge · 接复审通过的候选。冻结并验受影响并集，合入、沉淀规范与交接、归档本计划。先经 wt-guard，再清理专树和已对账材料并刷新登记，核 AC-05。

## 9. 复审记录

2026-12-16 · stage: new · PLAN-1363 r1 · outcome: pass · next: work（确认实施后从 T-01 开始）。本次只核对计划依据、源文件、固定组与依赖。未执行产品测试，独立终审待办。

## 10. 待澄清事项

若默认表达式同时缺多项时的相对顺序缺乏合同，先验证每项求值次数和显式实参源码序。由调用绑定维护者核对既有语义与反例，再决定顺序断言。不得自行扩展函数值类型或允许借用逃逸。
