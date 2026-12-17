---
plan_id: PLAN-1364
status: archived
feature_name: M3 W3 A06c · 多重泛型约束、实例身份与方法分派
author: [Codex]
created_at: 2026-12-16
updated_at: 2026-12-17
plan_revision: 1
supersedes_spec_components: [docs/specs/auto-av/language-parity.md, docs/specs/auto-test-case/language-feature-matrix.md]
new_spec_components: []
touched_goals: [GOAL-001, GOAL-003]
affects: [auto-av, auto-a2r, auto-test-case]
current_step: 7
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

依据 [Design 78 §9](../../design/78-v06-aace-and-product-architecture.md#m3-wave3-language)、[M3 W3 总表](../../design/strategy/v06-m3-delivery-roadmap.md#wave-3)、[A06c 分工](../../design/strategy/v06-m3-wave3-language.md#a06c)、[仓库概览](../../specs/overview.md)和[语言矩阵](../../specs/auto-test-case/language-feature-matrix.md) LFM-08、09、10。专项合同见 [language-parity](../../specs/auto-av/language-parity.md)、[ordinary-language-and-stdlib](../../specs/auto-a2r/ordinary-language-and-stdlib.md)、[native-closures-source](../../specs/auto-ac/native-closures-source.md)。

取材于本仓 `fe9e44d049`，已含 A01、A04、A05 和 Q1。15_generics 四个作者文件共 111 例。`crates/core/tests/cases/source_generics_963.rs` 已有 `spec_multiple_conformance_963` 和 `bound_through_nested_instance_963`。`TypeParamDecl.bound` 为 `Option<Ident>`，可声明多个遵从的记录与单槽 bound 要分开验证。直接 AC 有两条原跳过，另有 `D-1163-02` 中一条分派历史失败。

**并行与授权**　可先独立核语法与单包反例。组合调用接 [PLAN-1362](1362-m3-scope-return-and-recursion.md) 的签名对照，跨包身份接 [PLAN-1366](1366-m3-package-identity-and-visibility.md) 的包键样例。`cst/project.rs` 本案负责泛型段，`packages/binding.rs` 按包线交回顺序。只读 1363 的共享捕获对照。

本轮授权限 auto-lang 分析及立项。实施前确认计划和采用版本，不改外仓。

## 5. 详细设计

1. 先在当前语法、CST 投影、普通函数和记录模板四处追踪 bound。有已交付的单参多约束写法就纳入合法与缺一项反例。若仅支持单槽，核清复合 spec、显式多遵从、不同形参分别受限及嵌套实例能表达的范围，保留超出部分的明确结论。
2. 类型甲、乙各提供可区分常量 40、2。构造两个需要独立约束的实参或两层必经实例，使结果必须同时取到两种方法。分别去掉其中一份声明、替换为只有同名方法的类型，再交换调用顺序。观察是否静默丢掉后一约束或错误命中上一次实例。
3. 区分参数化类型、普通 spec 方法、默认实现与显式覆盖。重放 `dispatch-owned-multiple-methods`，只处理 `D-1163-02` 属于分派的行。`filter-order-calls` 和 `dispatch-borrowed-implementation` 的原 AC 跳过须按原因逐项核查。

**路线交接**　给 [PLAN-1365](1365-m3-comptime-diagnostics-and-budgets.md) 交确定可服务的具体实例，给 A08 留泛型任务使用的合法与缺约束类型，给 A09 留分派分歧。合入后更新 [W3 语言排期](../../design/strategy/v06-m3-wave3-language.md#a06c) 和总表链接。

### 5.1 在途执行提示（沿用 r1 的 T、V、AC）

先读当前专树与主检出的 §8、§9。已经做过的步骤凭记录接着做，下面的示例只解释原判据。通用命令和结果核对见[执行指南](../../guides/m3-wave3-language-execution.md#case)。1362 已交[函数值与递归对照](1362-m3-scope-return-and-recursion.md)，1363 已交[共享闭包修复](1363-m3-call-defaults-and-closures.md)。无需重做这两案。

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

**职责组**　`cargo t ace-source case-ace-m2-generics-963 case-ace-source-instances-935`。触及共享实例或分派补 `ace-semantics ace-lowering ace-av ace-native ace-a2x`，有文法投影改动补 `ace-syntax`。具体命令按 [固定组清单](../../../scripts/test-groups.toml) 取并集。开发先跑反例及受影响完整组，复审定向核实，合入前在冻结提交验证并集。批量窗口与其他 Agent 错开。

按修改前后各自对应的清单核对 Case、check、recipe、源码和预期哈希。核对每组 `report.json` 与驱动 `results.json`，AV、直接 AC 与 A2R 各自证明结果和拒绝，A2R 成功例需真实 rustc 和产物输出。未执行和跳过单列，首次失败与隔离重放并存。保留原样本、预算和平台条件。分别记录发现、执行、排除数与准备、发现、运行、清理和总耗时。

## 7. 验收标准

- AC-01 · work · 列清语法和实例化分别承诺的多约束形态，有同一合法组合及逐项缺失反例。
- AC-02 · work · 绑定、分派、跨包实例与缓存隔离有可区分观察，原歧义与不合规反例仍被拒。
- AC-03 · work · 1088 三个历史重点逐条回判，未放宽其他领域的跳过或关闭整笔跨域债务。
- AC-04 · review · 独立沿 §2 路径复核 V 项和负控，核原有诊断与范围、告警、格式、遗漏、债务和 SD 对应关系。承诺内的失败或缺证未解决则保持执行中。
- AC-05 · merge · 冻结并集及子项可对账，合入与规范落点同版。核对批量台账、归档、链接、材料归属和清理。

## 8. 执行步骤

已确认实施；使用 `D:/autostack/.wt/lang-1364/auto-lang`、`plan-1364-dev`，已按组补 detached auto-down。登记 `$P` 的 owner、用途和状态。任务簿同步下列 ID 和依赖。正文进度留主检出，代码和测试在专树。

- [x] T-01 · work · 无前置。比对 `ast.rs`、`cst/project.rs`、`source_generics_963.rs` 与 1088，冻结 V-01/02 的语法支持表和单参决策（AC-01）。[✅ 2026-12-17：`TypeParamDecl.bound` 单槽、每参数各自声明 bound；`type Both as First, Second` 是多遵从；`<T has First, Second>` 投影为 T 有 First 加名为 Second 的无约束第二参；按 §10 不新增单参多约束列表；core 投影锁测试与 9 个三端正反例覆盖]
- [x] T-02 · work · 接 T-01。在 `15_generics/record-templates.case.ad` 和 `spec-methods.case.ad` 中补 V-01/02/04。追类型约束至实例，按反例修复丢失或歧义（AC-01、02）。[✅ 2026-12-17：7+2 个三端 Case；首败 inherited-bound-nested-record 三端同诊断后实修 `record_specs_with_memberships` 与解析期/延迟实例化/`GenericExpand::instance`，最终 27/27 PASS，显式覆盖默认与默认值变化可区分；单槽投影、两 bound 合成与第一/第二缺失负控俱全]
- [x] T-03 · work · 接 T-02 及 1362、1366 的对照。用 `resolve_instances.rs` 和 `crates/av/tests/cases/plan1088_generics.rs` 做 V-03，查调用键和重用次序（AC-02）。[✅ 2026-12-17：AV 2 个新集成测与 source-query 3 个新缓存/包键测试全 PASS；Alpha/Beta 交换与方法选择 42/43/42，暖冷产物同字节、撤 Second 后暖拒绝，包身份隔离同模板同 swap 实参；core/AV/source-query 6 项新 Rust 测试均 ≤0.445s]
- [x] T-04 · work · 接 T-02。重放 `15_generics/spec-dispatch.case.ad` 与 `list-methods.case.ad` 的 V-05，沿 native 实跑核真实终态，登记原债分项（AC-03）。[✅ 2026-12-17：基线 8 原例 AV/A2R 8/8、直接 AC 6/6 可执行+两条原具名 SKIP；`dispatch-owned-multiple-methods` 真实 PE receipt exit_code=42（非历史 trap70），D-1163-02 仅分派行关闭、其余 4 行仍 OPEN；KNOWN-DEBT 复核条已随集成基面 `3557d687c2` 在候选树中]
- [x] T-05 · work · 汇齐 T-01～T-04。按 §6 复验完整职责组和消费者，回填 V 项、首败、重放、采用提交及未验边界，起草 SD 增量，核 AC-01～03。[✅ 2026-12-17：冻结 `fcaae470f6` 的 11 组并集 prepared exit0（689.895s）；主视图 8/9 组 PASS，AV 3 个既有 PyTorch ERROR 保留首红并各自隔离重放 PASS，随后 AV 全组重放 741/741 PASS（exit0 gate=true）；集成视图 10+12 PASS（exit0 gate=true）；SD-01/02 已落 `language-parity.md`/`language-feature-matrix.md`，27 新 Case 检查全 PASS]
- [x] T-06 · review · 接 T-05。独立复核 §5～7 及真实差异，填规范影响和 §9，核 AC-04。[✅ 2026-12-17：`review-1364 subagent`（独立上下文、final scope、代码/测试/规范/证据只读）核 AC-01～04 与真实 8 文件 diff、重算 raw 结果并复放 5 个既有 A2R 产物，verdict **final pass** 绑定 `fcaae470f6`；第二独立 `review-1364b` 亦 final pass；正式 [Review](../../reviews/plan-1364.md) 以 docs-only `1eb306e1e2` 落在分支；无 blocking，N-01 为延迟模板+继承 bound 组合的残余覆盖观察、N-02 为既有 rustfmt drift、N-03 为首红/排除记录，SD-01/02 通过]
- [x] T-07 · merge · 接复审通过的候选。冻结并验受影响并集，合入、沉淀规范与交接、归档本计划。先经 wt-guard，再清理专树和已对账材料并刷新登记，核 AC-05。[✅ 2026-12-17：reviewed `fcaae470f6` + docs-only review `1eb306e1e2` 以 merge `936b871867` 落 master，合并树代码/测试/复审文档同 blob；矩阵把 1364/1365/1368 条目与计数在最新树重算为 816 Case/3088 checks（RUN2742/SKIP346）；路由/规范/债务链接归档后全通；两树 fresh wt-guard clean 后移除、删分支与空组，`$P` 整目录 9723 文件/6250 目录/2,640,127,083 字节删除并刷新保留登记，无 hold；本报告与归档同版]

## 9. 复审记录

2026-12-16 · stage: new · PLAN-1364 r1 · outcome: pass · next: work（确认实施后从 T-01 开始）。本次只核对计划依据、源文件、固定组与依赖。未执行产品测试，独立终审待办。

2026-12-17 · stage: work · PLAN-1364 r1 · outcome: in_progress · 用户以“完成计划1364”授权；基面 master `5a6f479f5c`，专树 `D:/autostack/.wt/lang-1364/auto-lang` @ `plan-1364-dev`，同组 auto-down detached `48cd962fbd4`；材料唯一范围 `D:/autostack/plan-artifacts/plan-1364/` 已登记 in-flight。T-01 冻结：`TypeParamDecl.bound` 为单槽 `Option<Ident>`；`type Both as First, Second` 是多遵从；`<T has First, U has Second>` 是多形参各自单槽；`<T has First, Second>` 实际投影为 `T has First` + 名为 `Second` 的第二个无约束参数（语法不是单参约束列表），`#[with]` 同参重复/冲突 bound 由 `merge_attribute_params` 拒。按 §10 不新增单参多约束语法。

基线 `cargo t case-av-language-parity case-ac-language-parity case-a2r-language-parity --prepare-only --out $P/baseline-prepare` exit 0：准备 1083.498s（墙 1084.074s），manifest SHA256 `6e6f5334ddb2ee26943f50b992256974a2759451391e48e6ce207e5744192c71`，source_state `f14e326d611f6f3102ad1e6abb89b1bf1a5930840f1ba0470d7a6051861953b3`。对 8 个原例（`dispatch-inherited-default`、`bound-missing`、`spec-default-ambiguity`、`dispatch-unclaimed`、`dispatch-default-explicit`、`dispatch-owned-multiple-methods`、`filter-order-calls`、`dispatch-borrowed-implementation`）做三端基线定向：AV 8/8 PASS、A2R 8/8 PASS；AC 可执行 6/6 PASS，`filter-order-calls` 与 `dispatch-borrowed-implementation` 为原具名 SKIP（`D-1144-01`）。`dispatch-owned-multiple-methods` 的 AC 真实 PE receipt 已为 `exit_code: 42`，非 70；D-1163-02 分派行已具备关闭实证，待回填债务/矩阵。新增 8 个三端作者 Case（`av.parity.1364.*`）已由审计工具 lint：47 文件 / 808 Case。下一步：新增 Rust 验证运行并处理承诺内首败。

首次失败（iter2 `--run-prepared $P/iter2-prepare/prepared.json --test-name plan1364_`）：`ace-source` PASS，`ace-semantics` PASS，`ace-av` 3 项中 2 PASS / 1 FAIL。唯一失败 `plan1088_generics::plan1364_inherited_bound_accepts_concrete_and_synthesized_record_arguments` 报 `source.unsupported: type argument Num does not satisfy Base (bound of T in Outer)`；同源作者 Case `av.parity.1364.inherited-bound-nested-record` 在 AV/AC/A2R 三端同样失败（首败摘要 `$P/firstfail-author-inherited-summary.json`，三端 receipt 诊断同为该错误）。根因：`cst/project.rs` 记录模板实例化只用声明的直接 `conforms` 列表查 bound，未使用 `Derived: Base` 传递闭包；普通 Auto 函数模板路径用的 `spec_memberships` 已含闭包，故不一致。拟修记录模板的 bound 索引（不向具体类型增加额外 `conforms`，不改变原有直接遵从语义），然后重跑定向与完整组。

修复实现于 `plan-1364-dev` 提交 `56f8c85fb0a09666c04ae5fb6c2d65a38fe72b30`（9 文件，含 core 测试 `source_instances_935.rs` 的语法投影锁定、AV `plan1088_generics.rs` 3 个运行时/诊断测试、`source-query/tests/plan1364_generics.rs` 的暖/冷与包键隔离 3 测试、9 个三端作者 Case 与 SD-01/SD-02）。`cst/project.rs` 增加 `record_specs_with_memberships`：记录模板 bound 索引由直接 `conforms` 加 `spec_memberships`/声明 spec 的传递闭包组成，解析期 `expand_user_generic_types_with_origins` 与延迟 `materialize_auto_record_instances`/`GenericExpand::instance` 均覆盖；合成类型的写入 `conforms` 保持原样。修复后本地重建测试：`plan1364_generics` 3/3 PASS、core `plan1364_single_slot_bounds_project_per_parameter` PASS、AV `plan1088_generics` 与 PLAN-1364 相关的 3 项 PASS（含此前首败的 inherited-bound 例）。随后合入当时 master `3557d687c2`（PLAN-1366 已归档；仅 `KNOWN-DEBT-AND-RISKS.md` 文档冲突，取集成后的 master 版本），候选提交 `0030e51aec`；再以 `fcaae470f6` 移除 `language-parity.md` 的无效 §9 锚点（`spec-lint.py` 4 个既存缺 `project.md` errors/482 warnings，未再报 PLAN-1364 链接）。最终候选 `fcaae470f628a32ec60497ab3c14290af1d1c1e9`。

最终并集（11 组）`cargo t ace-source ace-semantics ace-lowering ace-av ace-native ace-a2x case-av-language-parity case-ac-language-parity case-a2r-language-parity case-ace-m2-generics-963 case-ace-source-instances-935 --prepare-only --out $P/final2-prepare` exit 0：准备 **689.271s、墙 689.895s**、11 invocations，manifest SHA256 `f8e1e623a1ad8818533f0822673ba3227178bab6641b598a243ac67c0e9f7465`，`source_state=e21c18ced0aa7ad20359c0ddcc3fd640b31d84b93efbd87032822e8f8f72fc55`、debug_tools=false。首次直接对混合 manifest 回放被 `PREPARATION_REQUIRED: missing or ambiguous case-parent` 在 body 之前拒绝（两个无 tool closure suite 没有 `AUTO_FIXED_CASE_PARENT`，exit2、0 执行）；沿用 PLAN-1363 的办法，从同一已校验 manifest 只重排 index 派生主视图 `run-main.json`（6 Rust 组 + 3 个语言语料，系原 index 0..8）与集成视图 `run-integration.json`（2 个无 tool 旧 suite，绑定同一已预制 auto-case，系原 index 9..10），工具、预期与 source_state 均未变。主视图第一次执行至 `ace-av` 时既有 `httpclient_1184::hc_1184_v03_redirects_and_shared_deadline_av` 在并发构建窗口内久挂（前 3 组 PASS、ace-av 未完成，已终止该轮，不把它记作测试结果）；空闲窗口重放主视图 `final3-run-main`：外层 877.126s、驱动 `wall_seconds=874.537729s`，**ace-source 1431 PASS（19.172s，1 excluded）**、**ace-semantics 308 PASS（28.543s）**、**ace-lowering 12 PASS（2.027s）**、**ace-av 2591 PASS（195.188s，1 excluded）**、**ace-native 540 PASS（107.537s）**、**ace-a2x 713 PASS（115.424s，15 excluded）**、**case-ac-language-parity 626/626 PASS（131.869s；checks PASS626/SKIP346）**、**case-a2r-language-parity 658/658 PASS（119.008s；SKIP346）**。`case-av-language-parity` 实跑 741、PASS 738、SKIP 346、NOT_RUN 1973，**3 ERROR 均为既有 PyTorch 用例的 AV 资源墙钟**：`py.slicing.1127.numpy-torch`（12692ms，foreign call exceeded wall budget）、`py.slicing.1127.torch-zero`（4666ms，同）、`py.float-args.1129.torch-lr-computed`（9760ms，console preparation exceeded wall budget）；不是本计划新增的 27 条（9 Case × AV/AC/A2R）任何一条。`case-av-language-parity` 结果单独待空闲重放；该轮 `--timings` 在所有 `results.json` 写完后于 `fixed_cost.py:62 item['suite']` 报 KeyError（case checks 无 `suite` 字段的既有报告器问题），不影响已落盘的门禁数据；后续重放不用 `--timings`。

新增作者 Case 三端 **27/27 PASS**；最终逐条 `duration_ms`（AV 取干净全组重放 `final4-run-av/results.json`，AC/A2R 取 `final3-run-main/results.json`；顺序 AV/AC/A2R）：`inherited-bound-nested-record` 1434/1039/776、`inherited-default-changed-value` 1364/1510/571、`multi-bound-alternating-instances` 1344/723/713、`multi-bound-explicit-override` 1334/1661/579、`multi-bound-first-missing` 1404/151/40、`multi-bound-lookalike-unclaimed` 1329/169/54、`multi-bound-nested-record` 1396/891/718、`multi-bound-second-missing` 1344/246/45、`multi-param-bounds-compose` 1618/824/671；均 ≤1.661s。

重放补齐（同一冻结提交 `fcaae470f628a32ec60497ab3c14290af1d1c1e9`、同一 `source_state=e21c18ce…` 与 `final2-prepare/prepared.json`、工具全部 reused）：AV 全组单视图 `final4-run-av`（不带 `--timings`）exit 0、`gate_passed=true`、外层 156.125s / 驱动 154.654s，**741/741 PASS、346 SKIP、NOT_RUN 1973、0 ERROR**，9 个 `av.parity.1364.*` 全 PASS。三个首红既有用例的隔离证据：`final4-replay-py-slicing-1127-torch-zero` PASS 2038ms；第一轮另两条在并发构建窗口仍 ERROR（`numpy-torch` 13806ms、`torch-lr-computed` 7501ms），第二轮 `final4-replay2-py-slicing-1127-numpy-torch` PASS 2176ms、`final4-replay2-py-float-args-1129-torch-lr-computed` PASS 2875ms。集成视图 `final4-run-integration` exit 0、`gate_passed=true`、外层 18.821s / 驱动 17.208s：**case-ace-m2-generics-963 10/10 PASS 7.677s**、**case-ace-source-instances-935 12/12 PASS 9.283s**，预制工具全为 reused（无 build_seconds）。保留的已知非本计划边界：`case-av-language-parity` 三端检查里的 346 条 SKIP 不改，`ace-source` 1、`ace-av` 1、`ace-a2x` 15 条被固定配置的 performance/Linux/里程碑等原过滤器排除；直接 AC 的两条历史欠债行仍按 D-1144-01 具名 SKIP；本次未执行 Linux/WSL、未跑无关全仓回归；`spec-lint.py` 仍只有 4 个既存缺 `project.md` errors/482 warnings，无 PLAN-1364 链接告警。最终准备 689.895s + 主视图 877.126s + AV 全组重放 156.125s + 集成视图 18.821s + AV 定向重放 5 次约 80s（含首红了结）合计墙约 1822s（不含此前开发迭代/基线取证）；清理未独立计时。

2026-12-17 · stage: review · PLAN-1364 r1 · outcome: **pass** · review_scope: final · reviewed_commit **`fcaae470f628a32ec60497ab3c14290af1d1c1e9`**（merge-base/base `3557d687c2`；docs-only review 提交 `1eb306e1e232a07a80f34eb51c20fa679992734c`，只加 `docs/reviews/plan-1364.md`，不改 reviewed_commit 的代码/测试/规范） · reviewer `review-1364 subagent`（独立上下文、product/test/spec/evidence 只读；第二独立 `review-1364b` 复核亦 final pass）。正式 [Formal Review](../../reviews/plan-1364.md)。独立核：8 文件真实差异、parse-time/materialize/`GenericExpand::instance` bound 闭包、三端新增 27 行、原始 JSON 重算与 5 个既有 A2R 产物真实 stdout、原负控与 D-1163-02/D-1144-01 边界、SD-01/02、47 文件/809 Case/3060 检查；`git diff --check` 0、新增 Rust 无 debug/TODO/ignore、新 hunk rustfmt clean、spec-lint 4 个既存 errors/482 warnings 且无 1364 告警。AC-01～04 全部满足，无 blocking。保留非阻塞：N-01（延迟 deferred 模板 + 继承 bound 的组合未再单设辨别例，既有 parse-time/合成嵌套/三端行为与同闭包逻辑已核，属残余覆盖风险）；N-02（`plan1088_generics.rs` 139/146/152 为既有 rustfmt drift）；N-03（主视图 AV 3 既有 PyTorch ERROR 首红与隔离/全组重放、`--timings` 既有 `fixed_cost.py:62` KeyError 均如实保留，未把 dirty 主视图记成 exit0；346 SKIP 及固定排除不变）。SD-01/SD-02 modify-only 两项通过，`supersedes_spec_components` 两路径、`new_spec_components: []`、`touched_goals: [GOAL-001, GOAL-003]`；归档时须将 SD-02 与 KNOWN-DEBT 的 PLAN-1364 链接改到 `archive/`。`status: reviewed`、T-06 勾；下一步仅 merge-owned AC-05：合入、规范/路线图落地、归档、清理与保留登记。

2026-12-17 · stage: merge · PLAN-1364 r1 · outcome: **pass**（report/archive/cleanup 收尾） · 交付实现 `fcaae470f628a32ec60497ab3c14290af1d1c1e9`（审查用 reviewed_commit；之后只有 docs-only review `1eb306e1e2`），合入 master **`936b8718670f3658a65bc6c15d34f57f557e60ae`**，父 `c0c072ddd2`（reviewed 计划簿记）与 `1eb306e1e2`（正式 Review）。merge 后复核 `git diff 1eb306e1e2 936b871867 -- crates/core/src/source/cst/project.rs crates/core/tests/cases/source_instances_935.rs crates/source-query/tests/plan1364_generics.rs crates/av/tests/cases/plan1088_generics.rs crates/auto-lang/test/cases/language/15_generics/{record-templates,spec-methods}.case.ad docs/reviews/plan-1364.md` 为空；`language-parity.md` 自动并合，`language-feature-matrix.md` 仅计数/条目冲突按最新树人工并合，纳入 1365/1368 新增后用合并树 `auto-case identity-inventory` 复算 **47 `.case.ad` / 816 唯一 Case / 3088 检查，RUN2742/SKIP346**（AV748、直接 AC633、A2R665、A2PY667+2SKIP、Gen1 28、ac-native1），本计划贡献仍为 +9 Case/+27 RUN；未冒认并行计划新增。`KNOWN-DEBT-AND-RISKS.md` 的 PLAN-1364 D-1163-02 复核条已在合并基面，归档后其链接与本计划 §9/SD-02 链接均改 `archive/` 目录并为有效目标；`docs/specs/auto-av/language-parity.md`、W3 语言路线 A06c/进度、联合总表 A06c 行、W3 排期链接、[Report](../../reports/plan-1364.md) 已沉淀。保留 N-01（延迟 deferred 模板 + 继承 bound 组合的残余覆盖观察）、N-02（既有 rustfmt drift）、N-03（AV 首红/PyTorch 墙钟既有边界、`--timings` 既有 `fixed_cost.py:62` KeyError；AV/集成重放 exit0 gate true）；Linux/WSL 未验、原 346 SKIP/固定排除/两条 AC SKIP/D-1163-02 其余四行/D-1144-01 不变；未触发新批量。

清理收据（merge-owned）：fresh `wt-guard.ps1` 对 `auto-lang` 与 `auto-down` 均输出 clean；移除 auto-lang 树（clean @ `1eb306e1e2`，target 中间产物随树消失）、由 auto-down owning 仓移除 detached `48cd962fbd4` 树、`git branch -d plan-1364-dev`（was `1eb306e1e2`）成功、空组 `D:/autostack/.wt/lang-1364` 删除。折叠证据后 `D:/autostack/plan-artifacts/plan-1364/` 整目录删除，按删除前 Python/PowerShell 清单计入 **9723 文件、6250 目录（含根）、2,640,127,083 字节**，耗时 **3.599s**，`verified_absent=true`、`remaining_files=0`；权威 `D:/autostack/plan-artifacts/.retention/policy.json` 的 plan-1364 更新为 `deleted-at-merge (no holds)`。原 `$P` 内仅本计划 baseline/iter/final 准备与运行、首败/重放日志与派生视图，专树 `target` 无外置输出，runtime artifact-copy cleanup complete；无散落目录、无活动进程依赖、无 hold。归档计划/报告/审查成为最终证据摘要；最终 T-07/AC-05 完成。

## 10. 待澄清事项

由泛型语义维护者在 T-01 确认既有写法和承诺。若要求新增同一类型参数上的约束列表，先提交语法、AST 影响和兼容性选择给用户裁定，未决部分保留待定。多遵从对照不能代签新增语法。
