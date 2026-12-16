---
plan_id: PLAN-1367
status: drafting
feature_name: M3 W3 A07b · 全局初始化顺序、失败恢复与所有权
author: [Codex]
created_at: 2026-12-16
updated_at: 2026-12-16
plan_revision: 1
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-av, auto-a2r, auto-test-case]
current_step: 0
total_steps: 7
---

# [PLAN-1367] M3 W3 A07b · 全局初始化顺序、失败恢复与所有权

## 0. 变更摘要

用 1085 的 23 个工程核对依赖顺序、状态共享与代际隔离。把 1262 的 13 条直接 AC 跳过和 9 条 A2R 未声明分别追到具体行为和责任路径。

## 1. 目标

受检依赖图与真实执行一致。初始化一次，失败不发布，下一次有效加载可用。显式移动后拒绝非法读取，回填后可再次消费。

## 2. 架构方案

`crates/core/src/source/packages/binding.rs` 构造 `init_order`、`module_init_order` 和 `module_init_fns`。检查 `crates/av/src/modules/packages.rs` 中 `cold_with_entry_detailed`、`run_value` 与 `global_cells` 对应的代际发布与回收、直接 AC 普通入口的实参和诊断、`crates/a2x-rust/src/lower_coll.rs` 的全局读写与真实初始化调用。

## 3. 技术栈

Rust、包图、AV 程序代、Typed MIR、A2R 静态标量与初始化包装器。普通开发基线为 Windows x64 MSVC。Linux 证据由专用 Linux 环境提供，Windows 不执行 Linux 或 WSL 用例。

## 4. 需求分析与背景调查

依据 [Design 78 §9](../design/78-v06-aace-and-product-architecture.md#m3-wave3-language)、[M3 W3 总表](../design/strategy/v06-m3-delivery-roadmap.md#wave-3)、[A07b 分工](../design/strategy/v06-m3-wave3-language.md#a07b)、[仓库概览](../specs/overview.md)和[语言矩阵](../specs/auto-test-case/language-feature-matrix.md) LFM-03、13、16。专项合同见 [feature-organized-corpus](../specs/auto-test-case/feature-organized-corpus.md)、[language-parity](../specs/auto-av/language-parity.md)、[ordinary-language-and-stdlib](../specs/auto-a2r/ordinary-language-and-stdlib.md)。

取材于本仓 `fe9e44d049`，已含 A01、A04、A05 和 Q1。[1262](archive/1262-ace-linux-language-modules-globals.md) 的 23 个 Case 在 AV 23、直接 AC 10、A2R 14 个启用检查，共 47。AC 有 13 项具名跳过，A2R 另有 9 项未声明，两者按 Case 交叉不得相加作失败数。A2R 已交付的模块全局限标量计算范围。

**并行与授权**　可先做适用性核对和 AV 专测。异包状态接 [PLAN-1366](1366-m3-package-identity-and-visibility.md) T-01，改绑定图接该案交回。独占 `11_modules/imports-globals.case.ad` 的增量，1366 的原输入和哈希在双方核准前保持。

本轮授权限 auto-lang 分析及立项。实施前确认计划和采用版本，不改外仓。

## 5. 详细设计

1. 冻结 23×3 按 Case 和端分列的清单，另列 `1122.legacy-global`。AC 原因按 1262 分 4 项解析/文本范围、7 项嵌套捕获、2 项前向/未定义。还原检查时保留旧 issue、原始期望及样本身份。只有适用性和原要求的双平台运行成立，才把原跳过转成通过。
2. A2R 的 `owned-global-move`、`read-moved-global`、`read-moved-dependency-global`、`reassign-moved-global`、`string-global-replacement`、`list-global`、`variant-global`、`closure-global`、`object-global` 逐项列值类、写入、转移和销毁需求。未声明保持未声明。若当前合同已要求某行为，补检查和实现。扩展静态所有权需另行裁定。
3. 用可辨副作用核真实初始化函数顺序与次数。在旧代可用时加载写入过资源后必然失败的候选，观察失败后仍指向旧代，重试用新单元。分开检查编译期环、运行期失败与读已移动值。

**路线交接**　向 A08 交失败恢复与释放样本，向 A09 交清单、已修与未验行。模块归因不挪动 `D-1144-01` 的其他家族。合入后更新 [W3 语言排期](../design/strategy/v06-m3-wave3-language.md#a07b) 和总表链接。

### 规范增量

下列为拟交付增量。复审按实际变更核对文档路径和影响字段，同一规范分段接续，实跑数字留在本计划。

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-test-case/language-feature-matrix.md` | LFM-03/16 的旧 A05 归因更新为逐端适用性、真实初始化入口和失败恢复覆盖 | 保留原历史口径 | AC-01、AC-02 |
| SD-02 | modify | `docs/specs/auto-av/language-parity.md` | 在 PLAN-1085 代际合同补钻石、失败不发布、回填与恢复的判据 | 核实实际副作用和最后持有者 | AC-02、AC-03 |

## 6. 测试设计

以下均为待执行项。先重放原例，再做可区分错误实现的对照。下列命令列出一个原例及完整公共组。按同一命令替换 Case 和目标，在独立子进程使用本次清单的工具。首次失败先保存原结果，修复后重建清单并换用新输出目录。

| 编号 | 输入与入口 | 必须观察到的结果 | 验收 |
|---|---|---|---|
| V-01 | 从 1085 原作者与 1262 冻结表逐行比较，取出前向、嵌套捕获、文本及值类代表做最小复现 | 同一行区分启用、跳过、未声明和实际执行。原 13 与 9 全部可追。错误地删一行或把未声明当 PASS 时对账失败 | AC-01 |
| V-02 | `module-global-once`、`diamond-initializer-order`、`forward-initializer`，交换无关文件的输入顺序 | 适用端分别得到 42。AV 钻石轨迹为 `aba`，共享叶仅调用一次。前向依赖读到 40 而非默认零值。区分加载与后续重复读取 | AC-02 |
| V-03 | `same-module-name-in-two-packages` 与 `initializer-cycle`，对照导入环 | 两包 bump 结果为 4、2，合成 42。初始化环 `resolve/source.module-init-cycle`，导入环 `source.module-cycle`，均不得运行入口 | AC-02 |
| V-04 | AV 的有效旧代 → 写入资源后初始化失败 → 修正重试 → 关闭与新会话 | 候选入口未执行，旧代仍能读取原值。失败候选持有量归零，重试仅运行一轮初始化，下一会话无残留。用代标识、标记和释放计数共同判断 | AC-03 |
| V-05 | `read-moved-global`、`read-moved-dependency-global`、`reassign-moved-global` 与替换已有值 | AV 未回填的直接及依赖读取为 `av.trap.global-moved`。回填后按原预期读取新值，旧拥有值只释放一次。AC/A2R 按适用性分列 | AC-01、AC-03 |

```powershell
$P = "D:/autostack/plan-artifacts/plan-1367"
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
} -Args $P,"av.parity.1085.diamond-initializer-order","av"
if ($LASTEXITCODE -ne 0) { throw "record seed failure before continuing" }
cargo t @groups --run-prepared "$P/prepare/prepared.json" --out "$P/verify"
```

**职责组**　`cargo t ace-source ace-av`。绑定或初始化语义改变时加 `ace-semantics ace-lowering ace-native ace-a2x`，涉及运行时释放加 `ace-runtime`。候选需改变 1262 双平台结论时按该案入口在专用 Linux 环境补验，缺证维持原状态。具体命令按 [固定组清单](../../scripts/test-groups.toml) 取并集。开发先跑反例及受影响完整组，复审定向核实，合入前在冻结提交验证并集。批量窗口与其他 Agent 错开。

按修改前后各自对应的清单核对 Case、check、recipe、源码和预期哈希。核对每组 `report.json` 与驱动 `results.json`，AV、直接 AC 与 A2R 各自证明结果和拒绝，A2R 成功例需真实 rustc 和产物输出。未执行和跳过单列，首次失败与隔离重放并存。保留原样本、预算和平台条件。分别记录发现、执行、排除数与准备、发现、运行、清理和总耗时。

## 7. 验收标准

- AC-01 · work · 23×3 逐格守恒。13 个 AC 跳过和 9 个 A2R 未声明逐项有依据、处理与重验条件。
- AC-02 · work · 依赖顺序与实际值、副作用、包隔离和两类环诊断一致，承诺内问题有改前改后复验。
- AC-03 · work · 有旧代、新代、失败代、回填和关闭的资源证据，可区分半发布、重复初始化与重复释放。
- AC-04 · review · 独立沿 §2 路径复核 V 项和负控，核原有诊断与范围、告警、格式、遗漏、债务和 SD 对应关系。承诺内的失败或缺证未解决则保持执行中。
- AC-05 · merge · 冻结并集及子项可对账，合入与规范落点同版。核对批量台账、归档、链接、材料归属和清理。

## 8. 执行步骤

确认实施后用 `D:/autostack/.wt/lang-1367/auto-lang`、`plan-1367-dev`，按组补 auto-down。登记 `$P` 的 owner、用途和状态。任务簿同步下列 ID 和依赖。正文进度留主检出，代码和测试在专树。

- [ ] T-01 · work · 无前置。核 `11_modules/imports-globals.case.ad`、1262 和当前清单，复现 V-01 并登记每项适用性，单列 1122（AC-01）。
- [ ] T-02 · work · 接 T-01 和 1366 的包键。比对 `packages/binding.rs` 与 AV、原生、Rust 的实际顺序，复核 V-02/03。共享改动待文件交回（AC-02）。
- [ ] T-03 · work · 接 T-01。在 `crates/av/tests/cases/module_packages_960.rs` 或同组新例构造 V-04/05，观察程序代与释放，按首败修复（AC-03）。
- [ ] T-04 · work · 接 T-02/03。按归因补公共检查，沿 `lower_coll.rs` 与 AC 实跑核受支持候选，复查 V-01～05，保留平台和扩面未决项（AC-01～03）。
- [ ] T-05 · work · 汇齐 T-01～T-04。按 §6 复验完整职责组和消费者，回填 V 项、首败、重放、采用提交及未验边界，起草 SD 增量，核 AC-01～03。
- [ ] T-06 · review · 接 T-05。独立复核 §5～7 及真实差异，填规范影响和 §9，核 AC-04。
- [ ] T-07 · merge · 接复审通过的候选。冻结并验受影响并集，合入、沉淀规范与交接、归档本计划。先经 wt-guard，再清理专树和已对账材料并刷新登记，核 AC-05。

## 9. 复审记录

2026-12-16 · stage: new · PLAN-1367 r1 · outcome: pass · next: work（确认实施后从 T-01 开始）。本次只核对计划依据、源文件、固定组与依赖。未执行产品测试，独立终审待办。

## 10. 待澄清事项

A2R 拥有型静态全局扩面由语言与 A2R 维护者提出初始化、别名、回收及重入方案后交用户裁定。本案保持已批准边界。旧跳过若证实属于当前承诺则保持执行中至修复并取得所需证据。
