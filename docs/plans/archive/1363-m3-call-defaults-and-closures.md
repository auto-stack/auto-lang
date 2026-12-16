---
plan_id: PLAN-1363
status: archived
feature_name: M3 W3 A06b · 默认实参、调用求值与高阶闭包
author: [Codex]
created_at: 2026-12-16
updated_at: 2026-12-17
plan_revision: 1
supersedes_spec_components: [docs/specs/auto-av/closure-environments.md, docs/specs/auto-test-case/language-feature-matrix.md]
new_spec_components: []
touched_goals: [GOAL-001, GOAL-003]
affects: [auto-av, auto-ac, auto-test-case]
current_step: 7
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

依据 [Design 78 §9](../../design/78-v06-aace-and-product-architecture.md#m3-wave3-language)、[M3 W3 总表](../../design/strategy/v06-m3-delivery-roadmap.md#wave-3)、[A06b 分工](../../design/strategy/v06-m3-wave3-language.md#a06b)、[仓库概览](../../specs/overview.md)和[语言矩阵](../../specs/auto-test-case/language-feature-matrix.md) LFM-08、10、13。专项合同见 [language-parity](../../specs/auto-av/language-parity.md)、[closure-environments](../../specs/auto-av/closure-environments.md)、[native-closures-source](../../specs/auto-ac/native-closures-source.md)、[shared-mutable-captures](../../specs/auto-ac/shared-mutable-captures.md)。

取材于本仓 `fe9e44d049`，已含 A01、A04、A05 和 Q1。`crates/core/tests/cases/source_default_args_963.rs` 覆盖命名空位与非法依赖。`crates/av/tests/cases/default_args_963.rs` 数过 `d_main` 内 `d_seven` 调用。1080 有实参重排，1081 有高阶闭包。1168 的共享捕获在 AV/A2R 返回 63，直接 AC 保留有限域拒绝。

**并行与授权**　可先写显式签名对照。涉及签名补全的组合接 [PLAN-1362](1362-m3-scope-return-and-recursion.md) T-01，动公共解析文件前确认交回。本案写 `05_calls/named-arguments.case.ad`、`06_functions/references-closures.case.ad`。1359 已归档，借用闭包的同步部分由本案承接。

本轮授权限 auto-lang 分析及立项。实施前确认计划和采用版本，不改外仓。

## 5. 详细设计

1. 使用可观察的 `seven()` 和 `mark()` 分清绑定顺序、实参源码顺序、补位次数及显式覆盖。默认值依赖形参仍按已有限制拒绝。函数值丢失声明级默认信息与普通具名调用分开裁定。
2. 对普通函数、高阶参数、复制标量捕获和已支持的拥有捕获分别比较同一实例调用两次与两个新实例。闭包借入值不得在借用终止后仍可访问。只在原允许面测合法借用，在原拒绝面核原因。
3. 重用 1168 与 `nested-fn-capture`。把环境创建、调用、最后释放和中途报错分开记录。直接 AC 的 Borrow、Shared 等受限面不得放宽为任意编译失败。异步挂起、取消和 FFI 回调归 A08。

**路线交接**　向 A08 提供同步作用域和捕获的成功、非法逃逸、资源清理对照。与 [PLAN-1364](../1364-m3-generic-constraint-composition.md) 共用 1168 的只读判据。合入后更新 [W3 语言排期](../../design/strategy/v06-m3-wave3-language.md#a06b) 和总表链接。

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

**职责组**　核心组 `cargo t ace-source ace-av`，触及共享调用或环境时补 `ace-lowering ace-native ace-a2x` 和 `case-ace-m1-closures-fn-912 case-ace-m1-closures-recovery-913`。涉及 ABI 时补 `ace-abi`。具体命令按 [固定组清单](../../../scripts/test-groups.toml) 取并集。开发先跑反例及受影响完整组，复审定向核实，合入前在冻结提交验证并集。批量窗口与其他 Agent 错开。

按修改前后各自对应的清单核对 Case、check、recipe、源码和预期哈希。核对每组 `report.json` 与驱动 `results.json`，AV、直接 AC 与 A2R 各自证明结果和拒绝，A2R 成功例需真实 rustc 和产物输出。未执行和跳过单列，首次失败与隔离重放并存。保留原样本、预算和平台条件。分别记录发现、执行、排除数与准备、发现、运行、清理和总耗时。

## 7. 验收标准

- AC-01 · work · 形参绑定、求值轨迹与次数可分开验证，错误定位准确。
- AC-02 · work · 高阶调用环境隔离，合法持有、错误退出和最后所有者释放有真实观测。
- AC-03 · work · 区分逃逸、普通嵌套函数及直接 AC 已批准的拒绝，向 A08 交接可运行样本。
- AC-04 · review · 独立沿 §2 路径复核 V 项和负控，核原有诊断与范围、告警、格式、遗漏、债务和 SD 对应关系。承诺内的失败或缺证未解决则保持执行中。
- AC-05 · merge · 冻结并集及子项可对账，合入与规范落点同版。核对批量台账、归档、链接、材料归属和清理。

## 8. 执行步骤

确认实施后用 `D:/autostack/.wt/lang-1363/auto-lang`、`plan-1363-dev`，按组补 auto-down。登记 `$P` 的 owner、用途和状态。任务簿同步下列 ID 和依赖。正文进度留主检出，代码和测试在专树。

- [x] T-01 · work · 无前置。比对 963 的 core、AV、native、a2x-worker 测试和 1080/1081 的原输出，按 V-01～05 划定每端适用性（AC-01～03）。[✅ 2026-12-17：核既有 963/1080/1081/1168 与各端入口；锁定 AV 合法 Borrow、A2R 具名 owned-Borrow debt、直接 AC Shared/Borrow 有限域拒绝与 A2R 多闭包共享缺陷]
- [x] T-02 · work · 接 T-01 与 1362 的签名对照。补 `05_calls/named-arguments.case.ad` 和 `default_args_963.rs` 的次数断言，复现后按需修复 `fill_default_args`，核 V-01/02（AC-01）。[✅ 2026-12-17：默认 marker/显式覆盖/命名空位/源码序/循环逐次求值/HOF+具名默认三端全绿；核心诊断与形参默认引用负控精确；默认实现无需改]
- [x] T-03 · work · 接 T-01。在 `06_functions/references-closures.case.ad` 和 `crates/av/tests/cases/plan1081_function_values.rs` 补 V-03/04，核环境身份和同步借用，定位首个错误层（AC-02、03）。[✅ 2026-12-17：独立 offset、owned text 成功/失败回收、借用合法/逃逸与 moved-closure 二次使用负控；AV 正控绿，A2R owned-Borrow 按具名边界记]
- [x] T-04 · work · 接 T-02/03。串联高阶函数与已支持的具名默认调用，重放 V-05 与原拒绝，核共享状态和退出，给 A08 留复现命令（AC-02、03）。[✅ 2026-12-17：HOF+具名默认三端42；Shared writer/reader/creator AV/A2R63，直接 AC 具名拒绝；定位并修复 A2R 多闭包共享 `&mut` E0499；既有 1168/1088 A2R 回归重放 PASS]
- [x] T-05 · work · 汇齐 T-01～T-04。按 §6 复验完整职责组和消费者，回填 V 项、首败、重放、采用提交及未验边界，起草 SD 增量，核 AC-01～03。[✅ 2026-12-17：独立复审首轮发现 Shared bool RHS 借用重叠，`c3dffdbd20` 修复并加公共/单元回归；重新准备 82.228s 并在新冻结提交重跑全部职责组，V-01～05 与 AC-01～03 证据见下；保留 ace-a2x 一次非复现红和 AV 两条既有 torch 红及各自重放绿]
- [x] T-06 · review · 接 T-05。独立复核 §5～7 及真实差异，填规范影响和 §9，核 AC-04。[✅ 2026-12-17：`review-1363 subagent` 对冻结实现 `c3dffdbd20` 做 final 复审，先发现 F-01 Shared bool 自引用 RHS 借用重叠，修复后复核 F-01 resolved；13 Rust/42 语料行 green，F-02 非阻塞首红已录；verdict final pass，docs-only review 提交 `44ef4ac473`；规范影响两项已填]
- [x] T-07 · merge · 接复审通过的候选。冻结并验受影响并集，合入、沉淀规范与交接、归档本计划。先经 wt-guard，再清理专树和已对账材料并刷新登记，核 AC-05。[✅ 2026-12-17：master fast-forward `e561e8c96e`→`44ef4ac473`，规范/复审落地核验；归档与交付报告记于 `ec812647c7`/`f4b28ae2c3`；两树 fresh wt-guard clean 后移除、删已合分支、删空组；整计划材料目录删除并刷新保留登记，无 hold]

## 9. 复审记录

2026-12-16 · stage: new · PLAN-1363 r1 · outcome: pass · next: work（确认实施后从 T-01 开始）。本次只核对计划依据、源文件、固定组与依赖。未执行产品测试，独立终审待办。

2026-12-17 · stage: work · PLAN-1363 r1 · outcome: in_progress · 用户以“1362完成之后，请继续完成计划1363”授权实施；基面 master `e561e8c96e`，专树 `D:/autostack/.wt/lang-1363/auto-lang`、分支 `plan-1363-dev`；同组 auto-down detached `48cd962fbd4`。材料唯一范围 `D:/autostack/plan-artifacts/plan-1363/`，已登记 in-flight；从 T-01 开始。

2026-12-17 · stage: work · PLAN-1363 r1 · outcome: first-fail recorded · 新 core 源侧探针 2 项（加原 963 共 9/9 PASS，0.04s 测试本体）、新 AV 探针 9 项（0.10s）首跑全绿；其中首次把同一闭包实参无 `.clone()` 传两次，按既有所有权被 `mir.use-after-move` 拒绝，已改为正控用 `.clone()` 另留显式 node 负控，不记产品缺陷。作者语料 `auto-case lint` exit 0：47 文件 / 799 Case；inventory 3030 checks（RUN 2684 / SKIP 346；AV RUN 731、ac-direct RUN 616、A2R RUN 648、A2PY 660+2 SKIP，较 1362 各 +13 RUN）。种子准备 `cargo t case-av-language-parity case-ac-language-parity case-a2r-language-parity --prepare-only` exit 0，准备 653.202s（墙 654.074s）。13 新 Case ×3 端首跑 **37 PASS / 2 FAIL**（`$P/seed-new-cases/summary.json`）：

- `av.parity.1363.closure-borrow-sync` A2R：实际 lowering `a2x.unsupported-op: borrow capture of Str awaits the closure-env unit (PLAN-1115 debt: immutable Copy/str-view domain only)`。AV 与直接 AC 均 PASS。核对旧账/边界后 A2R 原允许面不是成功执行；这是具名未交付的 owned-Borrow closure-env 域，按 `只在原允许面测合法借用` 保留 A2R 具名拒绝与 AV 正控，修改该探针的 A2R oracle，不放宽实现。
- `av.parity.1363.closure-shared-writer-reader` A2R：实际生成的 Rust 让两个闭包依次 `&mut l0_state`，rustc E0499 报第二次可变借用（`backend/a2x.generated-rust`）。AV 与直接 AC PASS。根因：PLAN-1168/D-1145-03 的单闭包 `&mut T` 写穿只允许一个 live owner，两个 writer/reader 共享同一 var-cell 时不能同时借出。V-05 明确要求共享者看到同一状态；这是本案范围内的共享环境修复，拟改 `a2x-rust/src/lower_coll.rs` 的 Shared 捕获表示，保留单闭包回归并用两个闭包/独立环境正反控。
- 其余 11 新 Case 三端均 PASS（默认值 omitted/explicit/named hole、源码序显式命名求值、四类默认值负诊断、高阶双偏移、HOF+具名默认、借用逃逸、owned text capture）；首败与原始 report 保留在 `$P/seed-new-cases`。

2026-12-17 · stage: work · PLAN-1363 r1 · outcome: execution_done · 实施提交 `25050d0440e2a9ac9025ec4a8b11d2f91c2beac4`（parent `e561e8c96eada3793c5b56074e6b433a24d50cf4`）9 文件 +1190/−72：`a2x-rust/src/lower_coll.rs` 修复 Shared 捕获多 owner，另新增/修订 core 2 例、AV 10 例、13 个三端语料 Case、SD-01/SD-02。auto-down 保持 detached `48cd962fbd4`。默认实参 `fill_default_args` 实现无缺陷、未改；函数值不继承声明级默认，仍按完整 `fn(...)` 签名。

**V 项与共同根因**

- V-01：`default-marker-missing-only` 在同一省略调用点的循环两次各调用一次 marker，并打印两次 `7`；显式 `twice(6,10)` 不执行 marker，三个调用 42+42+60=144。`default-named-hole-marker` 两个方向只补各自缺失声明位，各执行一次 marker，结果 49；AV 单元另数 `d_main` 对 `d_mark` 恰一次且 `d_twice` 零次。核心源码态 MIR 证明默认是调用者实参，不搬入 callee。实际语言 profile AV 运行 stdout 与 MIR 次数一致，三端最终全 PASS。
- V-02：`named-source-order-markers` 的 `pack(b: mark(2), a: mark(1))` 在 AV 实际 stdout `2\n1\n`、结果 12；core 断言未知名 `c`、重复实参 `a: 4`、漏必填的 `need(b: 3)` span 与 `source.argument`，默认引用形参 `x` 报 `source.undefined` 且 span 精确为 `x`。缺失必填/重复名/未知名/默认引用形参四负例三端均 PASS，诊断前不执行 marker。默认表达式空作用域不绑定声明形参。函数值 `let f=twice; f(6)` 另以 `source.argument` 拒绝，未被隐式补成默认调用。
- V-03：`closure-hof-two-offsets` 的同一 offset-1 闭包经参数 `a` 调用两次、offset-10 闭包 `b` 夹在中间，三端实际输出 `6\n15\n6\n` 并返回 42；AV 单元另用工厂返回两个独立环境交替传参（第一调用用显式 `.clone()` owner），断言 arena live=0。`closure-owned-text-capture` 的 owned `hello` move 进闭包后两次调用 41/42，得 83；AV 单元持有 trace arena，断言 `live=0`、`free_events().len()==successful_allocs()`；错误分支在闭包 `fail("boom")` 后保持语言 Error 且同样无存活 owner。首跑把同一闭包实参无 `.clone()` 再传一次被 `mir.use-after-move` 拒绝；保留为显式 `reusing_a_moved_closure_argument_is_still_rejected` 负控，正控按拥有语义 `.clone()`，不改所有权。
- V-04：`closure-borrow-sync` AV 同步作用域读原值返回 6；`closure-borrow-escape-rejects` 在 AV/AC/A2R 均 `resolve/source.closure-borrow-escape`；既有 `120-nested-fn-capture` 三端仍 `source.nested-fn-no-capture`。直接 AC 的 Borrow 按既有有限域 `typecheck/mn.unsupported.capture`；A2R 的 owned-Borrow 仍以 `lowering/a2x.unsupported-op` closure-env debt 具名拒绝，不冒充成功也不放宽任意编译失败。正控只在 AV 允许面执行，A2R/AC 的既有拒绝保留。
- V-05：`closure-shared-writer-reader` 让 creator `state`、writer `bump`、reader `peek` 共用一个可变标量：第一次 bump/peek 见 1，creator 直接写 2，第二次 bump/peek 见 3，返回 63。AV 与 A2R 真运行；直接 AC 仍 `typecheck/mn.unsupported.capture`。原 `av.parity.1168.closure-shared-capture-counts` 在 AV/A2R 仍实际执行 63、AC 行仍预期该具名拒绝；`av.parity.1088.filter-order-calls` AV/A2R PASS。独立环境正控（上项 6/15/6）无串写。A2R 首败生成两个 `&mut l0_state`，rustc E0499；修复后 `Rc<RefCell<T>>` 共享 owner，creator 直接读写与多个闭包 owner 同见一值。

**A2R Shared 修复**　`lower_coll.rs` 先扫当前函数所有 `CreateClosure` 的 Shared capture，把 outer 声明与 capture-role 绑定都登记为共享 cell；外层 `var` 声明生成 `Rc<RefCell<T>>`，closure body 的捕获参数改为同一句柄，读 `*name.borrow()`、写 `*name.borrow_mut()`。创建闭包时先在 `move ||` 外生成独立 `__cap_rc_* = name.clone()`，闭包体内每次调用再传 `temp.clone()`；第一次仅用 `&mut`→`Rc` 后仍 E0382（body 把唯一 Rc move 出使闭包成 FnOnce），二次修正在每次调用前 clone 后真实运行 63。仅沿用既有标量 Copy 白名单；Borrow/Shared 的直接 AC 域与 A2R owned-Borrow debt 不变。工作期旧 1168、1088 A2R 与新 writer/reader 均用重编 release worker 定向 PASS，最终组覆盖其余。

**最终冻结固定组**　2026-12-17 03:12 空闲后，对提交 `25050d0440` 干净专树运行 `cargo t ace-source ace-av ace-lowering ace-native ace-a2x case-ace-m1-closures-fn-912 case-ace-m1-closures-recovery-913 case-ace-m1-shared-mutable-909 case-ace-m1-closures-865-source case-av-language-parity case-ac-language-parity case-a2r-language-parity --prepare-only --out $P/final-prepare`，exit 0，准备 **1026.708s**（墙 1027.154s），12 invocations，`source_state=2c01dd4966934aa178804b9059becd7e1e72ff2dd73d5aeed1755ae6cae3ae62`、debug_tools=false。原 manifest 一次性显式回放被工具在准入前拒为 `missing or ambiguous case-parent`（四个无 tool 的旧 closure suite 没有 `AUTO_FIXED_CASE_PARENT`，未执行 body）；从同一已校验 manifest 派生两个仅重排 index/为无 tool suite 绑定已预制 auto-case 的执行视图，原 manifest/工具/输入不变：主视图 8 invocation（5 Rust组+3语言语料），closure 回归视图 4 invocation。两视图均 `--run-prepared` 实际执行、`source_state` 相同，以下结果全部来自 `$P/final-run-main/results.json` 与 `$P/final-run-closures/results.json`。

| 主并集组 | 结果 | 执行/通过 | 排除/未选 | 发现/测试秒 | 总秒 |
|---|---:|---:|---:|---:|---:|
| `ace-source` | PASS | 1428/1428 | excluded 1 | 1.536 / 14.802 | 16.379 |
| `ace-av` | PASS | 2584/2584 | excluded 1 | 7.790 / 220.739 | 230.636 |
| `ace-lowering` | PASS | 12/12 | excluded 0 | 0.948 / 1.078 | 2.036 |
| `ace-native` | PASS | 540/540 | excluded 0 | 14.809 / 65.065 | 79.895 |
| `ace-a2x` | PASS | 713/713 | excluded 15 | 18.814 / 68.213 | 88.874 |
| `case-av-language-parity` | FAIL（环境首红） | 731 executed：729 PASS / 2 ERROR | SKIP 346、NOT_RUN 1953 | body 111.367 | 120.675 |
| `case-ac-language-parity` | PASS | 616/616 | SKIP 346、NOT_RUN 2068 | body 85.173 | 94.534 |
| `case-a2r-language-parity` | PASS | 648/648 | SKIP 346、NOT_RUN 2036 | body 65.371 | 82.394 |

主视图外层墙 721.331s、驱动 `wall_seconds=719.181s`，exit 1 仅因 AV 组横幅（`gate_passed=false`）。closure/shared 集成四组均 PASS：`case-ace-m1-closures-fn-912` 13/13（4.078s）、`case-ace-m1-closures-recovery-913` 5/5（2.548s）、`case-ace-m1-shared-mutable-909` 12/12（3.246s）、`case-ace-m1-closures-865-source` 8/8（2.427s）；视图外层 13.817s、驱动 12.780s、exit 0。最终准备+执行总墙约 1760s；阶段内目标测试准备与执行分列，清理未独立计量（含于各 invocation 残余）。

AV 首红与 1362 相同且非本案路径：`py.slicing.1127.numpy-torch`（7098ms，`av.resource.execution-wall: foreign call exceeded wall budget`）与 `py.float-args.1129.torch-lr-computed`（7509ms，同码 console preparation）。机器空闲后以同一冻结 prepared manifest 单独重放，两条 PASS（2067ms / 2665ms，`$P/final-replay-av/summary.json`）。组横幅仍 FAIL 不充整体绿；所有 1363-owned AV 行 PASS。

**新增 Rust 用例最终逐项秒（nextest `exec_time`，全部 ok、上限 0.1776s < 10s）**

| 模块/后缀（均 `plan1363_`） | 秒 | 模块/后缀（均 `plan1363_`） | 秒 |
|---|---:|---|---:|
| core source: argument_errors_point_at_the_call_or_offending_name | 0.1661 | AV default: default_marker_runs_once_only_for_the_omitted_call | 0.1046 |
| core source: default_expression_does_not_see_parameters | 0.1776 | AV default: function_value_does_not_inherit_declaration_defaults | 0.1099 |
| AV plan1080: named_arguments_evaluate_in_source_order_with_side_effects | 0.1121 | AV default: loop_calls_mark_each_omission_but_not_explicit_override | 0.1154 |
| AV plan1081: owned_text_capture_failure_releases_last_owner | 0.1490 | AV default: named_hole_evaluates_only_the_missing_default | 0.1077 |
| AV plan1081: owned_text_capture_repeated_calls_release_cleanly | 0.1426 | AV plan1081: returned_closures_keep_independent_offsets_across_hof_calls | 0.1292 |
| AV plan1081: reusing_a_moved_closure_argument_is_still_rejected | 0.1536 | AV plan1081: two_closures_share_one_mutable_capture_cell | 0.1323 |

完整前缀：core `ace-core::conformance$source_default_args_963::plan1363_`；AV default `ace-av::conformance$default_args_963::plan1363_`；AV plan1080/1081 为 `ace-av::conformance$plan1080_calls_binding::plan1363_` / `ace-av::conformance$plan1081_function_values::plan1363_`。最终原始项在 `$P/final-run-main/{0,1}/result.json.results`。

**新增 13 个语料 Case ×三端最终 duration_ms（全部 PASS、上限 1791ms < 10s）**

| Case（前缀 `av.parity.1363.`） | AV | 直接 AC | A2R |
|---|---:|---:|---:|
| `default-marker-missing-only` | 829 | 1791 | 761 |
| `default-named-hole-marker` | 823 | 1402 | 725 |
| `named-source-order-markers` | 816 | 1462 | 791 |
| `default-missing-required-rejects` | 841 | 1501 | 27 |
| `default-duplicate-name-rejects` | 805 | 396 | 26 |
| `default-unknown-name-rejects` | 836 | 136 | 26 |
| `default-parameter-reference-rejects` | 846 | 310 | 34 |
| `closure-hof-two-offsets` | 999 | 628 | 815 |
| `hof-named-default-argument` | 969 | 592 | 545 |
| `closure-borrow-sync` | 986 | 192 | 36 |
| `closure-borrow-escape-rejects` | 990 | 132 | 33 |
| `closure-owned-text-capture` | 998 | 630 | 634 |
| `closure-shared-writer-reader` | 987 | 175 | 573 |

SD-01 已更新 `docs/specs/auto-test-case/language-feature-matrix.md`：47 文件 / 799 Case / 3030 checks；RUN 2684 / SKIP346；AV731、ac-direct616、A2R648、A2PY660+2SKIP；LFM-08/10 与交付段记录 1363 语义、正反例和边界。SD-02 已更新 `docs/specs/auto-av/closure-environments.md`：高阶拥有转交/`.clone()`、同步借用允许与拒绝面、owned text 成功/失败释放、Shared 多 owner 与 A2R `Rc<RefCell<T>>` 标量有限域。新 hunk 经 rustfmt `--check` 无建议；修改文件仍含既有基线 rustfmt 差异，未整文件重排。已知边界：Linux lane 未在 Windows 跑；函数值不继承默认；A2R owned-Borrow debt 与直接 AC Shared/Borrow 有限域拒绝保持；AV 两条既有 PyTorch ERROR 首红保留并有隔离重放绿。AC-01～03 work 证据闭合，AC-04 交独立复审，AC-05 留 merge。

2026-12-17 · stage: work · PLAN-1363 r1 · outcome: review-finding repaired（待新冻结并集与复审闭环） · 独立 `review-1363 subagent` 对 `25050d0440` 提出阻塞：Shared bool 自引用 RHS `flag = !flag`（或裸 `flag = flag`）的 RHS `Ref` 与 LHS `borrow_mut()` 在同一条 `Assign` 语句内重叠，生成 Rust 运行时 panic `already borrowed: BorrowMutError`；旧 `&mut T` 表示下该单闭包合法程序可运行，是本案引入的回归。修复提交 `c3dffdbd20dcef05f0909116aba9838dbedfccca`（parent `25050d0440`）：对共享 cell 局部赋值时，无条件先把 RHS 物化到不可变临时 `__a2x_shared_rhs_N`（其 `Ref` 在语句末释放），下一语句再 `*name.borrow_mut() = temp`；并新增公共 case `av.parity.1363.closure-shared-bool-toggle`（AV/A2R→42，直接 AC 保留 `typecheck/mn.unsupported.capture`）及 AV 单元 `plan1363_shared_bool_rhs_borrows_end_before_write`。重编 release worker 后定向实跑：bool-toggle A2R PASS 501ms，shared-writer-reader A2R PASS 423ms，既有 1168、1088 A2R 重放 PASS；AV `plan1363` 11/11 PASS。生成 Rust 明确为 `let __a2x_shared_rhs_0: bool = !*l0_flag.borrow(); *l0_flag.borrow_mut() = __a2x_shared_rhs_0;`。`auto-case lint` 47 文件 / 800 Case，inventory 3033 checks（RUN2687 / SKIP346；AV732、ac-direct617、A2R649、A2PY660+2SKIP）；SD-01 已更新到 800/3033 并补 bool-toggle，SD-02 已写明共享赋值先物化 RHS。旧的 `25050d0440` 冻结并集保留作修复前历史；须在 `c3dffdbd20` 重跑完整职责组并集，不能把旧绿当新提交最终证据。

2026-12-17 · stage: work · PLAN-1363 r1 · outcome: execution_done（修复提交最终重跑） · 新冻结提交 **`c3dffdbd20dcef05f0909116aba9838dbedfccca`**（parent `25050d0440`）干净专树，`cargo t` 同 12 固定组 `--prepare-only --out $P/final2-prepare` exit 0：准备 **82.228s**（墙 82.694s，前轮缓存热）、12 invocations、`source_state=99ea9df68ab3881349f3b1b1c566801c28cdcc4ff31fafadb6655aab8f3a893a`。为避开显式回放对四个无 tool closure suite 的已知 `case-parent` 准入限制，仍从该已校验 manifest 派生 `run-main.json`（index 0..4,9..11）与 `run-closures.json`（5..8，绑定同一已预制 auto-case）两视图，原 manifest 与工具不变。最终依据 `$P/final2-evidence-summary.json/.md`、`$P/final2-run-main/results.json`、`$P/final2-run-closures/results.json`、`$P/final2-replay-av/summary.json`、`$P/final2-replay-a2x-2/results.json`；旧 `25050d0440` 的 raw 重跑目录已为磁盘余量删除，其数字保留在上段，以本段为最终证据。

| 修复后主视图组（首轮） | 结果 | 执行/通过 | 排除/未选 | 发现/测试秒 | 总秒 |
|---|---:|---:|---:|---:|---:|
| `ace-source` | PASS | 1428/1428 | excluded 1 | 1.464 / 12.404 | 13.911 |
| `ace-av` | PASS | 2585/2585 | excluded 1 | 6.113 / 200.212 | 207.808 |
| `ace-lowering` | PASS | 12/12 | excluded 0 | 0.937 / 1.029 | 1.978 |
| `ace-native` | PASS | 540/540 | excluded 0 | 14.318 / 64.363 | 78.705 |
| `ace-a2x` | FAIL→整组重放 PASS | 713 run：首轮 712 PASS/1 FAIL；重放 713 PASS | excluded 15 | 18.456 / 68.107（首轮） | 88.223（首轮） |
| `case-av-language-parity` | FAIL（既有环境首红） | 732 executed：730 PASS/2 ERROR | SKIP346、NOT_RUN1955 | body 104.372 | 112.702 |
| `case-ac-language-parity` | PASS | 617/617 | SKIP346、NOT_RUN2070 | body 84.226 | 93.893 |
| `case-a2r-language-parity` | PASS | 649/649 | SKIP346、NOT_RUN2038 | body 68.828 | 100.677 |

修复后主视图外层 **703.584s**、驱动 `wall_seconds=701.454s`、exit1（`ace-a2x` 单测首红与 AV 组既有两条 ERROR）。closure/shared 集成视图 exit0、外层24.778s、驱动23.292s：`case-ace-m1-closures-fn-912` 13/13 PASS 5.866s；`case-ace-m1-closures-recovery-913` 5/5 PASS 11.370s；`case-ace-m1-shared-mutable-909` 12/12 PASS 3.136s；`case-ace-m1-closures-865-source` 8/8 PASS 2.377s。最终准备+主视图+集成视图墙约811.056s，另有下述重放。

**修复后首次红与重放**

- `ace-a2x-worker::conformance$a2c_coll::a2c_coll_decl_dependency_invalidation` 首轮 1.151s 失败于 `a2c_coll.rs:838` 的 `assert!(s.stats.print >= 1, "the real reader was rebuilt")`（C collections provider 的 print stats 为 0），不在本 diff 的 A2R Shared 生成路径，oracle/测试未改。机器空闲后单测隔离重放 `cargo test -p ace-a2x-worker --test conformance a2c_coll::a2c_coll_decl_dependency_invalidation -- --test-threads=1 --nocapture` PASS 1/1（body 2.18s、命令42.06s）；随后用同一 final2 prepared manifest 完整重放 `ace-a2x` 组 PASS 713/713、驱动88.656s、外层89.611s（`$P/final2-replay-a2x-2`）。一次非复现 transient，根因未定，保留首红和重放绿，不充首轮整体绿。
- AV 两条仍是既有 PyTorch 墙钟：`py.slicing.1127.numpy-torch` ERROR 6927ms（`av.resource.execution-wall: foreign call exceeded wall budget`）、`py.float-args.1129.torch-lr-computed` ERROR 8042ms（同码 console preparation）；同一 final2 manifest 隔离重放 PASS，result duration 2003ms / 2607ms（wall 10.827s / 11.434s）。AV 组横幅仍 FAIL；1363-owned AV 全部 PASS。

**修复后新增 Rust 13 项全 ok（上限 0.1805s <10s）**

| 模块/后缀（均 `plan1363_`） | 秒 | 模块/后缀（均 `plan1363_`） | 秒 |
|---|---:|---|---:|
| core source: argument_errors_point_at_the_call_or_offending_name | 0.1104 | AV default: default_marker_runs_once_only_for_the_omitted_call | 0.1805 |
| core source: default_expression_does_not_see_parameters | 0.1230 | AV default: function_value_does_not_inherit_declaration_defaults | 0.1633 |
| AV plan1080: named_arguments_evaluate_in_source_order_with_side_effects | 0.1214 | AV default: loop_calls_mark_each_omission_but_not_explicit_override | 0.0795 |
| AV plan1081: owned_text_capture_failure_releases_last_owner | 0.1168 | AV default: named_hole_evaluates_only_the_missing_default | 0.0892 |
| AV plan1081: owned_text_capture_repeated_calls_release_cleanly | 0.1097 | AV plan1081: returned_closures_keep_independent_offsets_across_hof_calls | 0.1153 |
| AV plan1081: reusing_a_moved_closure_argument_is_still_rejected | 0.1177 | AV plan1081: shared_bool_rhs_borrows_end_before_write | 0.1284 |
| AV plan1081: two_closures_share_one_mutable_capture_cell | 0.1157 | | |

**修复后新增 14 个语料 Case ×三端最终 duration_ms（42/42 PASS，上限 1273ms <10s）**

| Case（前缀 `av.parity.1363.`） | AV | 直接 AC | A2R |
|---|---:|---:|---:|
| `default-marker-missing-only` | 836 | 1194 | 829 |
| `default-named-hole-marker` | 824 | 1186 | 977 |
| `named-source-order-markers` | 821 | 1273 | 821 |
| `default-missing-required-rejects` | 862 | 135 | 32 |
| `default-duplicate-name-rejects` | 886 | 234 | 33 |
| `default-unknown-name-rejects` | 844 | 167 | 32 |
| `default-parameter-reference-rejects` | 801 | 118 | 38 |
| `closure-hof-two-offsets` | 850 | 641 | 819 |
| `hof-named-default-argument` | 837 | 660 | 560 |
| `closure-borrow-sync` | 844 | 143 | 38 |
| `closure-borrow-escape-rejects` | 963 | 146 | 56 |
| `closure-owned-text-capture` | 947 | 623 | 562 |
| `closure-shared-writer-reader` | 830 | 181 | 597 |
| `closure-shared-bool-toggle`（复审阻塞回归） | 833 | 123 | 549 |

最终回归对照：`1168.closure-shared-capture-counts` AV PASS 873ms、ac-direct PASS 126ms（预期具名拒绝）、A2R PASS 632ms；`1088.filter-order-calls` AV PASS784ms、ac-direct SKIP、A2R PASS650ms。最终 counts：47 文件/800 Case/3033 checks，RUN2687/SKIP346，AV732、ac-direct617、A2R649、A2PY660+2SKIP；SD-01/SD-02 已随修复提交同步（RHS 必须临时物化、两阶段 borrow）。新 hunks rustfmt clean，残余为既有基线。工作结束状态：实现+回归+规范增量已冻结 `c3dffdbd20`，T-05 勾；T-06 待独立复审对修复提交出 pass，T-07 待 merge/归档/清理。

2026-12-17 · stage: review · PLAN-1363 r1 · outcome: pass · reviewed_commit `c3dffdbd20dcef05f0909116aba9838dbedfccca`（修复实现，parent `25050d0440`；base `e561e8c96e`） · reviewer `review-1363 subagent`（独立上下文、final scope、product/test/spec 只读） · 正式 Review 作为 docs-only 提交 `44ef4ac47350a251af818779e5d615b629aba961` 落在 [docs/reviews/plan-1363.md](../../reviews/plan-1363.md)；该提交只加复审文档，不改 reviewed_commit 的代码/测试/规范。结论：AC-01～04 满足，无开放 blocking；F-01（`25050d0440` Shared bool RHS 内联借用 overlap/BorrowMutError）在 `c3dffdbd20` 修复并由生成 Rust、新 bool case AV833ms/AC123ms/A2R549ms 与 AV 单测0.1284s 复核 resolved；F-02（首轮 `ace-a2x` 一例 A2C print-counter transient）非阻塞且保留首红/隔离/整组重放；AV 既有两条 torch 首红保留。SD-01/SD-02 为 modify-only 两项，`supersedes_spec_components` 已填这两源、`new_spec_components: []`、`touched_goals: [GOAL-001, GOAL-003]`。`status: reviewed`、T-06 勾；下一步仅 merge-tagged AC-05：合入、落地/核验规范与 W3 A06b 状态、归档、清理与保留登记。

2026-12-17 · stage: merge · PLAN-1363 r1 · outcome: archived + cleaned · master 的 reviewed tree `44ef4ac47350a251af818779e5d615b629aba961` 先以 `git merge --ff-only plan-1363-dev` 从 `e561e8c96eada3793c5b56074e6b433a24d50cf4` 快进；落地核验 `git diff 44ef4ac473 -- crates docs/specs docs/reviews` 空。归档/交付记录 `ec812647c7`（git mv）与 `f4b28ae2c3`（状态/链接/路线图/交付报告），本文件最终保持 `status: archived`、`current_step: 7`、T-01..T-07 全勾；[交付报告](../../reports/plan-1363.md)、[正式复审](../../reviews/plan-1363.md) 与两条规范增量均已落地，未写 legacy specs.json。清理：fresh `wt-guard.ps1` 对 auto-lang、auto-down 均输出 clean；主干从 auto-lang 仓移除 `D:/autostack/.wt/lang-1363/auto-lang`（删除前 clean @ `44ef4ac473`），auto-down 由其 owning `D:/autostack/auto-down` 仓移除 detached `48cd962fbd4` 树；`git branch -d plan-1363-dev`（was `44ef4ac473`）成功，空组目录 `D:/autostack/.wt/lang-1363` 已删除。`D:/autostack/plan-artifacts/plan-1363/` 在摘要/哈希/复现输入已折叠进本文件 §9 与报告/复审后整目录删除：**8092 文件、4573 目录（含根）、1,736,684,283 字节**，现存 0；保留登记 `plan-1363` 更新为 deleted、`verified_absent=true`、无具名 hold；实施树 target 随 worktree 移除，无另建证据目录或遗留依赖。旧修复前重跑材料已在同一 scope 内清理，不计入最终删除计数。批次 due check：`.last-batch-regression.json` 覆盖1360，本次1363非10倍数且为单项非W3命名里程碑，不触发批量；最终门禁为上列完整受影响并集及合成重放。AC-05 闭合；全部7任务、复审与规范落地、归档和清理完成。

## 10. 待澄清事项

若默认表达式同时缺多项时的相对顺序缺乏合同，先验证每项求值次数和显式实参源码序。由调用绑定维护者核对既有语义与反例，再决定顺序断言。不得自行扩展函数值类型或允许借用逃逸。
