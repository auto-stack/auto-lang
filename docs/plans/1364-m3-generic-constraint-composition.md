---
plan_id: PLAN-1364
status: drafting
feature_name: M3 W3 A06c · 多重泛型约束、实例身份与方法分派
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

# [PLAN-1364] M3 W3 A06c · 多重泛型约束、实例身份与方法分派

## 0. 变更摘要

验证多条约束在同一实例化路径中同时生效，明确单个类型参数的约束写法。分开处理缺失约束、歧义、分派错误和后端既有边界。

## 1. 目标

一个类型满足多份 spec、不同参数各自受约束、约束经嵌套类型传递时，每一项都能改变合法性或结果。不同实参、同名异包实参不能误用同一份方法实现。

## 2. 架构方案

从 `crates/core/src/source/ast.rs::TypeParamDecl` 与 `cst/project.rs` 的投影、具体类型检查，到 `resolve_instances.rs::discover_auto_instance_calls` 的调用实例，再核实际 HIR、被选方法及 AV / AC / A2R 产物。保留类型参数顺序、名义身份和具体化来源。

## 3. 技术栈

Auto 泛型、spec、Rust、受检实例、直接 AC 原生执行与 A2R。普通开发基线为 Windows x64 MSVC。Linux 证据由专用 Linux 环境提供，Windows 不执行 Linux 或 WSL 用例。

## 4. 需求分析与背景调查

依据 [Design 78 §9](../design/78-v06-aace-and-product-architecture.md#m3-wave3-language)、[M3 W3 总表](../design/strategy/v06-m3-delivery-roadmap.md#wave-3)、[A06c 分工](../design/strategy/v06-m3-wave3-language.md#a06c)、[仓库概览](../specs/overview.md)和[语言矩阵](../specs/auto-test-case/language-feature-matrix.md) LFM-08、09、10。专项合同见 [language-parity](../specs/auto-av/language-parity.md)、[ordinary-language-and-stdlib](../specs/auto-a2r/ordinary-language-and-stdlib.md)、[native-closures-source](../specs/auto-ac/native-closures-source.md)。

取材于本仓 `fe9e44d049`，已含 A01、A04、A05 和 Q1。15_generics 四个作者文件共 111 例。`crates/core/tests/cases/source_generics_963.rs` 已有 `spec_multiple_conformance_963` 和 `bound_through_nested_instance_963`。`TypeParamDecl.bound` 为 `Option<Ident>`，可声明多个遵从的记录与单槽 bound 要分开验证。直接 AC 有两条原跳过，另有 `D-1163-02` 中一条分派历史失败。

**并行与授权**　可先独立核语法与单包反例。组合调用接 [PLAN-1362](archive/1362-m3-scope-return-and-recursion.md) 的签名对照，跨包身份接 [PLAN-1366](1366-m3-package-identity-and-visibility.md) 的包键样例。`cst/project.rs` 本案负责泛型段，`packages/binding.rs` 按包线交回顺序。只读 1363 的共享捕获对照。

本轮授权限 auto-lang 分析及立项。实施前确认计划和采用版本，不改外仓。

## 5. 详细设计

1. 先在当前语法、CST 投影、普通函数和记录模板四处追踪 bound。有已交付的单参多约束写法就纳入合法与缺一项反例。若仅支持单槽，核清复合 spec、显式多遵从、不同形参分别受限及嵌套实例能表达的范围，保留超出部分的明确结论。
2. 类型甲、乙各提供可区分常量 40、2。构造两个需要独立约束的实参或两层必经实例，使结果必须同时取到两种方法。分别去掉其中一份声明、替换为只有同名方法的类型，再交换调用顺序。观察是否静默丢掉后一约束或错误命中上一次实例。
3. 区分参数化类型、普通 spec 方法、默认实现与显式覆盖。重放 `dispatch-owned-multiple-methods`，只处理 `D-1163-02` 属于分派的行。`filter-order-calls` 和 `dispatch-borrowed-implementation` 的原 AC 跳过须按原因逐项核查。

**路线交接**　给 [PLAN-1365](1365-m3-comptime-diagnostics-and-budgets.md) 交确定可服务的具体实例，给 A08 留泛型任务使用的合法与缺约束类型，给 A09 留分派分歧。合入后更新 [W3 语言排期](../design/strategy/v06-m3-wave3-language.md#a06c) 和总表链接。

### 5.1 在途执行提示（沿用 r1 的 T、V、AC）

先读当前专树与主检出的 §8、§9。已经做过的步骤凭记录接着做，下面的示例只解释原判据。通用命令和结果核对见[执行指南](../guides/m3-wave3-language-execution.md#case)。1362 已交[函数值与递归对照](archive/1362-m3-scope-return-and-recursion.md)，1363 已交[共享闭包修复](archive/1363-m3-call-defaults-and-closures.md)。无需重做这两案。

**T-01 · 先判定哪一种“多约束”成立。** 在 `crates/core/src/source/` 按 `ast.rs::TypeParamDecl` → `cst/project.rs::project_type_params` / `project_type_param_decls` → `resolve_instances.rs::discover_auto_instance_calls` 核形参、实际类型和被选目标。分别记下以下三行。语法未产生对应节点时，先查语法与投影，不先改后端。

| 表达形态 | 最短起点与单因素改动 | 记录什么 |
|---|---|---|
| 一个记录遵从两份 spec | `crates/core/tests/cases/source_generics_963.rs::spec_multiple_conformance_963` 中 `Both as First, Second`。保留两个方法体，单独去掉一项遵从声明 | 记录的遵从集合与方法是否仍可直接调用。要经受约束的调用点检查缺项，直接调同名方法无法证明 bound 生效 |
| 两个约束分别作用于类型参数 | 从 `15_generics/spec-methods.case.ad` 的 `av.parity.1088.bound-missing` 拆出两个单约束函数，再组合两个已支持的形参或两层约束实例 | 两个方法分别返回 40、2，合法组合取 42。将第二个值改 3 应得 43。分别替换为只缺第一、只缺第二的类型。原 Plain 缺 S 的负例保持 `resolve/source.instances-bound` |
| 同一形参并列多个约束 | 对照 `TypeParamDecl.bound`、语法定义和两条投影入口。以 `bound_through_nested_instance_963` 检查传递性 | 单个 `Option<Ident>` 只能直接存一项。分别记录语法接受、投影保留、具体化执行的项数。若需新增语法，按 §10 提交最小输入与影响，不把两函数组合记成单槽已支持 |

**T-02 · 先构造会失败的近邻。** 用原 Case 的 `### Auto`、各端 Probe 和声明方式，在本案持有的作者文件追加独立 ID。先测两个单独合法的调用，再合成一个返回值。变体只改一个声明或一种实参。若第一个负例正确、第二个却放行，检查形参和实参的索引配对、约束集合是否丢失。若两个负例都在解析阶段失败，输入尚未到达要验证的层。原 `spec-default-ambiguity` 仍须报 `ambiguous-candidates`，显式覆盖只应改变被选实现。

**T-03 · 让错误复用可见。** 先独立完成单包对照。向 1366 接收两个包的虚拟路径、包名、版本和别名映射。用同一编译上下文按 A、B、A 调用，保留每次选中的具体类型与函数身份。以新上下文单独编 B 比较。如果冷态 B 也是 42，先查源包选择。如果只有交替运行时 B 错误，才沿 `probe_template_call`、`probe_template_method` 和实例键检查复用。不要用三次独立启动证明同一缓存内隔离。

**T-04 · 只回判以下分派行。** 三例均以 `av.parity.1088.` 为前缀。先跑 AV 与 A2R 原检查，再按清单核直接 AC。已有跳过保留原标记并追原因。

| 后缀 | 现成判据 | 失败时先查 |
|---|---|---|
| `dispatch-owned-multiple-methods` | `Named(39,"abc")` 先取 39 再取长度 3，结果 42。对照只改文本长度 | trap 70 时分别查第一次调用后接收者仍有效、第二次调用使用同一对象。核 `D-1163-02` 本行，保留其他四行归属 |
| `filter-order-calls` | 原 AV/A2R 按顺序执行谓词并返回 42 | AC 原因 `mn.unsupported.place`，核集合元素 Copy 范围，勿把 1363 共享单元修复当作该项证据 |
| `dispatch-borrowed-implementation` | 输出两行 `bc`、`abcd`，第二行证明来源仍可读 | AC 原因 `mn.admit.runtime-value`。不要把借入视图改成无条件复制 |

**定位命令。** 在本计划专树使用 `cargo t ace-source --prepare-only` 后执行 `cargo t ace-source --test-name source_generics_963 --out "$P/core-963"`。核选中名称后，再按 §6 补公共组与受影响完整组。T-05 交出三种形态的结论、A/B/A 的实际身份记录、三个历史行终态及一个可供 1365 使用的具体实例。

### 规范增量

下列为拟交付增量。复审按实际变更核对文档路径和影响字段，同一规范分段接续，实跑数字留在本计划。

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-test-case/language-feature-matrix.md` | LFM-09 将多遵从、多形参和单参多约束分别标注，更新 1088 分派状态 | 防止覆盖含义混淆 | AC-01、AC-03 |
| SD-02 | modify | `docs/specs/auto-av/language-parity.md` | PLAN-1088 节补充约束传递、实例区分与缺约束的可观察边界 | 锁定实际支持组合 | AC-01、AC-02 |

## 6. 测试设计

以下均为待执行项。先重放原例，再做可区分错误实现的对照。下列命令列出一个原例及完整公共组。按同一命令替换 Case 和目标，在独立子进程使用本次清单的工具。首次失败先保存原结果，修复后重建清单并换用新输出目录。

| 编号 | 输入与入口 | 必须观察到的结果 | 验收 |
|---|---|---|---|
| V-01 | 963 两个原例与 1088 `dispatch-inherited-default`，再改变第二个方法值 | 重放原通过例，继承默认返回 42。修改被调用方法后结果按预定差值变化，未使用的方法不影响结果 | AC-01 |
| V-02 | 两条约束同时生效的合法组合取 40+2。分别只缺 first、只缺 second、只有同名方法而未遵从。另验单槽语法的实际接收范围 | 合法结果 42。每个缺项独立定位，原 `bound-missing` 保持 `resolve/source.instances-bound`。解析失败与实例拒绝分列 | AC-01、AC-02 |
| V-03 | 交替调用两个实例 A、B、A，替换同名异包类型；对同一输入再做空缓存对照 | 例如分别得到 42、43、42。实例键能区分实参和包，热态与空态结果一致。换成不合规实参不可沿用旧实例 | AC-02 |
| V-04 | `spec-default-ambiguity`、`dispatch-unclaimed` 与显式实现对照 | 歧义报 `resolve/ambiguous-candidates`。未声明遵从的原例保留各端 `source.type-mismatch` 投影，显式覆盖选择对应实现 | AC-02 |
| V-05 | 在 15_generics 的原检查重放 `dispatch-owned-multiple-methods`，逐项列另外两条 AC 跳过 | 原正例按合同取 42，区分原生 trap 70 与编译期拒绝。承诺内的问题须修复并实跑通过。未启用项保留理由、责任人和重验条件 | AC-03 |

```powershell
$P = "D:/autostack/plan-artifacts/plan-1364"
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
} -Args $P,"av.parity.1088.bound-missing","av"
if ($LASTEXITCODE -ne 0) { throw "record seed failure before continuing" }
cargo t @groups --run-prepared "$P/prepare/prepared.json" --out "$P/verify"
```

**职责组**　`cargo t ace-source case-ace-m2-generics-963 case-ace-source-instances-935`。触及共享实例或分派补 `ace-semantics ace-lowering ace-av ace-native ace-a2x`，有文法投影改动补 `ace-syntax`。具体命令按 [固定组清单](../../scripts/test-groups.toml) 取并集。开发先跑反例及受影响完整组，复审定向核实，合入前在冻结提交验证并集。批量窗口与其他 Agent 错开。

按修改前后各自对应的清单核对 Case、check、recipe、源码和预期哈希。核对每组 `report.json` 与驱动 `results.json`，AV、直接 AC 与 A2R 各自证明结果和拒绝，A2R 成功例需真实 rustc 和产物输出。未执行和跳过单列，首次失败与隔离重放并存。保留原样本、预算和平台条件。分别记录发现、执行、排除数与准备、发现、运行、清理和总耗时。

## 7. 验收标准

- AC-01 · work · 列清语法和实例化分别承诺的多约束形态，有同一合法组合及逐项缺失反例。
- AC-02 · work · 绑定、分派、跨包实例与缓存隔离有可区分观察，原歧义与不合规反例仍被拒。
- AC-03 · work · 1088 三个历史重点逐条回判，未放宽其他领域的跳过或关闭整笔跨域债务。
- AC-04 · review · 独立沿 §2 路径复核 V 项和负控，核原有诊断与范围、告警、格式、遗漏、债务和 SD 对应关系。承诺内的失败或缺证未解决则保持执行中。
- AC-05 · merge · 冻结并集及子项可对账，合入与规范落点同版。核对批量台账、归档、链接、材料归属和清理。

## 8. 执行步骤

确认实施后用 `D:/autostack/.wt/lang-1364/auto-lang`、`plan-1364-dev`，按组补 auto-down。登记 `$P` 的 owner、用途和状态。任务簿同步下列 ID 和依赖。正文进度留主检出，代码和测试在专树。

- [ ] T-01 · work · 无前置。比对 `ast.rs`、`cst/project.rs`、`source_generics_963.rs` 与 1088，冻结 V-01/02 的语法支持表和单参决策（AC-01）。
- [ ] T-02 · work · 接 T-01。在 `15_generics/record-templates.case.ad` 和 `spec-methods.case.ad` 中补 V-01/02/04。追类型约束至实例，按反例修复丢失或歧义（AC-01、02）。
- [ ] T-03 · work · 接 T-02 及 1362、1366 的对照。用 `resolve_instances.rs` 和 `crates/av/tests/cases/plan1088_generics.rs` 做 V-03，查调用键和重用次序（AC-02）。
- [ ] T-04 · work · 接 T-02。重放 `15_generics/spec-dispatch.case.ad` 与 `list-methods.case.ad` 的 V-05，沿 native 实跑核真实终态，登记原债分项（AC-03）。
- [ ] T-05 · work · 汇齐 T-01～T-04。按 §6 复验完整职责组和消费者，回填 V 项、首败、重放、采用提交及未验边界，起草 SD 增量，核 AC-01～03。
- [ ] T-06 · review · 接 T-05。独立复核 §5～7 及真实差异，填规范影响和 §9，核 AC-04。
- [ ] T-07 · merge · 接复审通过的候选。冻结并验受影响并集，合入、沉淀规范与交接、归档本计划。先经 wt-guard，再清理专树和已对账材料并刷新登记，核 AC-05。

## 9. 复审记录

2026-12-16 · stage: new · PLAN-1364 r1 · outcome: pass · next: work（确认实施后从 T-01 开始）。本次只核对计划依据、源文件、固定组与依赖。未执行产品测试，独立终审待办。

## 10. 待澄清事项

由泛型语义维护者在 T-01 确认既有写法和承诺。若要求新增同一类型参数上的约束列表，先提交语法、AST 影响和兼容性选择给用户裁定，未决部分保留待定。多遵从对照不能代签新增语法。
