---
plan_id: PLAN-1365
status: drafting
feature_name: M3 W3 A06d · 编译期求值、错误定位与资源预算
author: [Codex]
created_at: 2026-12-16
updated_at: 2026-12-16
plan_revision: 1
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-cte, auto-av, auto-test-case]
current_step: 0
total_steps: 7
---

# [PLAN-1365] M3 W3 A06d · 编译期求值、错误定位与资源预算

## 0. 变更摘要

沿装配选择、编译期服务和程序执行三个阶段检查错误。优先验证同一份源码在能力撤销、目标变化、预算耗尽和修复后的行为。

## 1. 目标

合法常量在编译期产生并由真实产物使用。无权求值、超预算或非法类型在正确位置拒绝，失败后不复用旧值，不把编译期调用推迟到运行期。

## 2. 架构方案

`crates/core/src/source/packages/binding.rs` 的装配选择接 `crates/source-cte/src/product.rs::prepare_auto_ct`，在 `schedule.rs` 调度真实求值。核服务返回、替换后的受检表达式、诊断与最终产物。用 `crates/av/tests/cases/plan966_ct_product.rs` 区分编译期事实和运行期日志。

## 3. 技术栈

Auto 装配指令、`#{…}`、ACE source-cte、AV、Rust、受检代码生成。普通开发基线为 Windows x64 MSVC。Linux 证据由专用 Linux 环境提供，Windows 不执行 Linux 或 WSL 用例。

## 4. 需求分析与背景调查

依据 [Design 78 §9](../design/78-v06-aace-and-product-architecture.md#m3-wave3-language)、[M3 W3 总表](../design/strategy/v06-m3-delivery-roadmap.md#wave-3)、[A06d 分工](../design/strategy/v06-m3-wave3-language.md#a06d)、[仓库概览](../specs/overview.md)和[语言矩阵](../specs/auto-test-case/language-feature-matrix.md) LFM-15。专项合同见 [language-parity](../specs/auto-av/language-parity.md)、[source-query-integration](../specs/auto-cte/source-query-integration.md)、[frozen-cache](../specs/auto-cte/frozen-cache.md)。

取材于本仓 `fe9e44d049`，已含 A01、A04、A05 和 Q1。16_comptime 有 21 例，直接 AC 对 `1091.readonly-module-value` 保留一条跳过。1091 已有能力、帧上限、装配循环和类型反例。需要跨阶段组合、源位置和连续请求的复验。

**并行与授权**　`source-cte` 和 16_comptime 可独立开发。先以已有 `same<int>` 运行。仅当增加新泛型组合才接 [PLAN-1364](1364-m3-generic-constraint-composition.md) 的具体实例。包绑定文件按 [PLAN-1366](1366-m3-package-identity-and-visibility.md)、[PLAN-1367](1367-m3-global-initialization-and-ownership.md) 的交接排队，避免整案互等。

本轮授权限 auto-lang 分析及立项。实施前确认计划和采用版本，不改外仓。

## 5. 详细设计

1. 建立三段观测点。先对 `#in` 的选择与未知目标事实定位，再核选中 `#{…}` 的服务请求和受检常量，最后核输出。选中与未选中分支使用同一个语法合法、求值会被拒绝的调用。
2. 在同一服务或缓存作用域按允许、拒绝、恢复的顺序切换，输入只改一个因素。记录能力、依赖和目标事实是否参与有效性判断。成功产物须能追到本次请求，重试后不遗留上次的诊断或输出。
3. 复用现有预算机制。对比有基例的有限递归与无基例、预算内外装配及不允许的 IO。核主诊断、具体源码文件和区间、受控结束、无新可用产物。运行期日志宏与编译期错误分开检查。

**路线交接**　错误归因按装配、CT 服务、后端分别交 A09，异步和 FFI 不在此处新增能力。合入后更新 [W3 语言排期](../design/strategy/v06-m3-wave3-language.md#a06d) 和总表链接。

### 规范增量

下列为拟交付增量。复审按实际变更核对文档路径和影响字段，同一规范分段接续，实跑数字留在本计划。

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-test-case/language-feature-matrix.md` | LFM-15 从单次求值扩至目标变化、能力撤销、预算和恢复 | 暴露复用误判 | AC-01、AC-02、AC-03 |
| SD-02 | modify | `docs/specs/auto-cte/source-query-integration.md` | 在服务输入与消费者间补可重放的拒绝、恢复及源码位置对照 | 区分服务与运行时错误 | AC-02、AC-03 |

## 6. 测试设计

以下均为待执行项。先重放原例，再做可区分错误实现的对照。下列命令列出一个原例及完整公共组。按同一命令替换 Case 和目标，在独立子进程使用本次清单的工具。首次失败先保存原结果，修复后重建清单并换用新输出目录。

| 编号 | 输入与入口 | 必须观察到的结果 | 验收 |
|---|---|---|---|
| V-01 | `real-cte-call` 与 `concrete-generic`，将 20+22 的后一输入改成 23 | 先得 42 后得 43，`same<int>(42)` 得 42。受检值与产物一致，运行时未再执行 CT 服务 | AC-01 |
| V-02 | 变更装配分支选择、`unknown-target-fact` 与选中非法调用 | 未选中分支无求值副作用。未知事实 `resolve/source.cte.in-name`，选中非法调用指向该调用，不能沿用旧分支值 | AC-01、AC-02 |
| V-03 | `capability-revoked` 与 `compile-time-io-denied`，再恢复合法调用 | 分别为 `resolve/source.cte.capability`、`resolve/cte.capability/denied`。无外部写入或运行期回退。恢复后正确重算或命中有效结果 | AC-02、AC-03 |
| V-04 | `compile-time-frame-budget`、`assembly-loop-budget`、`compile-time-text-boundary` 及预算内成功对照 | 分别保持 `cte.resource/Frames`、`source.cte.in-budget`、`cte.type/value-domain` 的 resolve 拒绝，非进程超时。合法输入能继续服务 | AC-02、AC-03 |
| V-05 | 同进程依次提交成功、无效、修正源码，重放 `readonly-module-value` 与日志宏 | 无效请求不发布旧值，修正后的值和位置随输入变化，运行日志按原流与次数出现。AC 的原跳过单列 | AC-03 |

```powershell
$P = "D:/autostack/plan-artifacts/plan-1365"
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
} -Args $P,"av.parity.1091.real-cte-call","av"
if ($LASTEXITCODE -ne 0) { throw "record seed failure before continuing" }
cargo t @groups --run-prepared "$P/prepare/prepared.json" --out "$P/verify"
```

**职责组**　`cargo t ace-comptime ace-source case-ace-source-cte-936`。服务键变更补 `ace-semantics`，AV 驱动改动补 `ace-av`，共享降层改动补 `ace-lowering ace-av ace-native ace-a2x`。具体命令按 [固定组清单](../../scripts/test-groups.toml) 取并集。开发先跑反例及受影响完整组，复审定向核实，合入前在冻结提交验证并集。批量窗口与其他 Agent 错开。

按修改前后各自对应的清单核对 Case、check、recipe、源码和预期哈希。核对每组 `report.json` 与驱动 `results.json`，AV、直接 AC 与 A2R 各自证明结果和拒绝，A2R 成功例需真实 rustc 和产物输出。未执行和跳过单列，首次失败与隔离重放并存。保留原样本、预算和平台条件。分别记录发现、执行、排除数与准备、发现、运行、清理和总耗时。

## 7. 验收标准

- AC-01 · work · 合法标量、具体泛型及选中路径的来源、替换与消费者结果一致。
- AC-02 · work · 拒绝阶段、诊断和原始位置可核，保留既有能力和资源限制。
- AC-03 · work · 切换、失败、恢复无错误复用、遗留副作用或不可用的服务，原跳过明确归因。
- AC-04 · review · 独立沿 §2 路径复核 V 项和负控，核原有诊断与范围、告警、格式、遗漏、债务和 SD 对应关系。承诺内的失败或缺证未解决则保持执行中。
- AC-05 · merge · 冻结并集及子项可对账，合入与规范落点同版。核对批量台账、归档、链接、材料归属和清理。

## 8. 执行步骤

确认实施后用 `D:/autostack/.wt/lang-1365/auto-lang`、`plan-1365-dev`，按组补 auto-down。登记 `$P` 的 owner、用途和状态。任务簿同步下列 ID 和依赖。正文进度留主检出，代码和测试在专树。

- [ ] T-01 · work · 无前置。对照 `16_comptime/evaluation-macros.case.ad`、`crates/core/tests/cases/source_ct_936.rs` 与 `plan966_ct_product.rs` 建 V-01～05 的阶段表（AC-01～03）。
- [ ] T-02 · work · 接 T-01。在 16_comptime 原作者文件加入分支与调用组合，在 `product.rs` 的受检结果边界核 V-01/02，区分未选中和已求值（AC-01、02）。
- [ ] T-03 · work · 接 T-01。以 `crates/source-cte/src/schedule.rs` 与服务入口定位 V-03/04 负例，保留预算并修正首个偏差及源码位置（AC-02、03）。
- [ ] T-04 · work · 接 T-02/03。在 `plan966_ct_product.rs` 或现有 source-cte 服务测试中完成 V-05 的同进程重试与实际产物复核，列出原始拒绝与修复后结果（AC-03）。
- [ ] T-05 · work · 汇齐 T-01～T-04。按 §6 复验完整职责组和消费者，回填 V 项、首败、重放、采用提交及未验边界，起草 SD 增量，核 AC-01～03。
- [ ] T-06 · review · 接 T-05。独立复核 §5～7 及真实差异，填规范影响和 §9，核 AC-04。
- [ ] T-07 · merge · 接复审通过的候选。冻结并验受影响并集，合入、沉淀规范与交接、归档本计划。先经 wt-guard，再清理专树和已对账材料并刷新登记，核 AC-05。

## 9. 复审记录

2026-12-16 · stage: new · PLAN-1365 r1 · outcome: pass · next: work（确认实施后从 T-01 开始）。本次只核对计划依据、源文件、固定组与依赖。未执行产品测试，独立终审待办。

## 10. 待澄清事项

预算临界值取现行请求和配置。若多种限制同时触发，由 CT 服务维护者先制作一次只触发一种限制的输入，再确认首诊。新增非标量值域及扩大能力不在本案。
