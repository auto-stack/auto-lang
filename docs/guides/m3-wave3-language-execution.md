# M3 Wave 3 语言计划执行指南

适用于 [1364～1369](../design/strategy/v06-m3-wave3-language.md)。每案 §5 说明如何定位，§6 列判据，§8 定义任务依赖。这里解释如何准备、核结果和交接。以当前采用的源码和计划修订号为准。

## 1. 接手前先做的三件事

1. 在主检出读对应计划的 `status`、`plan_revision`、§8 和 §9。核对 `git worktree list --porcelain`，到该案已有专树检查 `git branch --show-current`、`git rev-parse HEAD`、`git status --short`。正在执行的计划沿用原树、分支及材料目录，进度更新留在主检出。主检出已归档的上游计划从 `docs/plans/archive/` 读取。
2. 记录当前提交和第一个未验 V 项。前一执行者已有同版证据时，从第一个缺口继续。`current_step`、勾选和实测不一致时，先核原记录。计划材料统一在 `D:/autostack/plan-artifacts/plan-<编号>/`，按仓、轮次分目录，例 `$P = "D:/autostack/plan-artifacts/plan-1365/auto-lang/before-01"`。沿用在途登记，换轮次不要覆盖首败。
3. 每次只改一个因素。先把预期写成“输入 → 可观察值、输出或阶段和原因 → 覆盖的 V 项”。旧例已通过时补能推翻错误实现的近邻，别为了让旧问题重现去改 oracle。新增 Rust 测试文件要在相应 `tests/conformance.rs` 注册并查实际发现。新增 Case 优先放入计划指定的现有作者文件，新增文件须登记在 `crates/auto-lang/test/cases/language.suite.ad`。

<a id="case"></a>

## 2. 公共语言 Case 的单例复现

在本案 Windows 专树运行。先按计划 §6 设置本轮 `$P` 和 `$groups`，完成准备并检查退出码。1369 以原生模块专测为主，只有涉及共享语言语义时才使用本节。公共作者根只维护一份 Auto 输入。对照 [Selection](../../crates/auto-test-cases/src/lib.rs)、[固定组定义](../../scripts/test-groups.toml) 和 [驱动](../../scripts/fixed-tests.py) 的 `case_inventory`、`run_case`。

| 视图 | 固定组 | 从 prepared.json 找调用 | 单例参数 |
|---|---|---|---|
| AV | `case-av-language-parity` | `target = av` | `--target av` |
| 直接 AC | `case-ac-language-parity` | `target = ac` | `--target ac`，只认两种 MIR-native recipe |
| A2R | `case-a2r-language-parity` | `target = a2r` | `--target a2r` |
| A2PY | `case-a2py-language-parity` | `check = a2py` | `--check a2py`。选择器不接受 `--target a2py` |

下例给 1366 在已准备四组后复现 1124 的 Python 行。其他案可替换最后一行的 ID 和视图。它是 §6 单例命令的替代写法，勿在相同输出路径重复执行。启动子进程的目的是让每个视图只使用自己的工具绑定。

```powershell
pwsh -NoProfile -Command {
    param($root, $caseId, $lane)
    $ErrorActionPreference = 'Stop'
    $manifest = Get-Content -Raw -LiteralPath "$root/prepare/prepared.json" | ConvertFrom-Json -AsHashtable
    $name = "case-$lane-language-parity"
    $rows = @($manifest.invocations | Where-Object { $_.groups -contains $name })
    if ($rows.Count -ne 1) { throw "missing or ambiguous preparation for $name" }
    $row = $rows[0]
    $selector = if ($lane -eq 'a2py') {
        if ($row.check -ne 'a2py') { throw 'unexpected check' }
        '--check'
    } else {
        if ($lane -notin 'av','ac','a2r' -or $row.target -ne $lane) { throw 'unexpected target' }
        '--target'
    }
    $env:AUTO_TEST_DOMAIN = $row.domain
    foreach ($item in $row.tool_env.GetEnumerator()) {
        [Environment]::SetEnvironmentVariable($item.Key, $item.Value, 'Process')
    }
    $exe = $row.tool_env.AUTO_FIXED_CASE_PARENT
    $out = "$root/seed-$lane-$caseId"
    if (!$exe -or !(Test-Path -LiteralPath $exe -PathType Leaf)) { throw 'missing case-parent' }
    if (Test-Path -LiteralPath $out) { throw 'choose a new output path' }
    $inv = "$root/inventory-$lane.json"
    if (!(Test-Path -LiteralPath $inv)) {
        & $exe identity-inventory --suite $row.suite > $inv
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    }
    $inventory = Get-Content -LiteralPath $inv -Raw | ConvertFrom-Json -AsHashtable
    if ($inventory.schema -ne 'test-case-inventory/2') { throw 'unexpected inventory' }
    $inventory.checks | Where-Object { $_.case -eq $caseId } |
        Select-Object case, check, state, recipe, source_sha256, oracle_sha256 | Format-List
    & $exe run --suite $row.suite --case $caseId $selector $lane --out $out
    $rc = $LASTEXITCODE
    "raw exit = $rc, inspect $out/report.json"
    exit $rc
} -Args $P,"av.parity.1124.json-csv-packages","a2py"
```

**如何判读。** 先保留原始退出码。`identity-inventory` 是发现结果，`executed = 0` 正常。读取 [RunReport::exit_code](../../crates/auto-test-case/src/report.rs)，再查目标行。

- 选定的目标必须已经声明且为 RUN。找不到单例先核完整 ID、suite、check 或 target，再查 `#ignore`。没有声明、带因跳过、实际未执行和执行失败分别登记，不能把零命中当作已拒绝程序。
- 对 `report.json` 中目标 `case + check` 核唯一性、`status`、`identity.source` 和 `identity.oracle`，与 inventory 的 `source_sha256`、`oracle_sha256` 对照。检查 `load_errors`、`coverage_gaps` 为空。带 target 的视图还要核 `selected_target`。负例通过表示指定阶段、原因、消息及原有副作用断言都满足。
- `--check a2py` 是部分选择。若选定行 PASS，其他行 NOT_RUN 仍可能使原始进程退出 1。只在逐行核实后记“选中行通过、原始退出 1”，由完整固定组做最终判断。原始退出 2、实际 FAIL、ERROR、BLOCKED、缺行、重复行或身份不符须查明原因。保留首败和原始报告。
- 一个程序的业务值 42 在 AV 或 AC 可以用 `exit: 42` 表达，在 A2R 或 A2PY 常为子进程退出 0、输出 `value:42`。查看本例实际 Probe。不要把应用返回值、测试进程和整组驱动退出码混用。

<a id="groups"></a>

## 3. 从定向检查到完整职责组

| 阶段 | 操作 | 有效结果 |
|---|---|---|
| 修改前后 | 先做计划 §5 的具名反例和合法对照，再复验实际受影响组 | 留存首个变化层。原生 `--test-name` 只适用于 nextest 组，确认目标函数实际出现且已执行 |
| 汇总 | 按 §6 选组。确有共享入口、降层或消费者变化时扩大。先查 `cargo t --list` 和 `scripts/test-groups.toml` | 记录每组的覆盖理由。一个测试位于 `crates/av/tests/cases` 时，即使内部启动编译器也要核 `ace-av` 中的真实终态 |
| 准备 | 显式 `cargo t @groups --prepare-only --out "$P/prepare"` 后，以同一组集合执行 `cargo t @groups --run-prepared "$P/prepare/prepared.json" --out "$P/verify"` | 准备成功不代表运行成功。检查 manifest 的 `invocations[].groups`。显式清单可能驱动其中的全部调用，不要用大清单冒充小组运行 |
| 常规缓存 | 不传 `--out` 的 `cargo t @groups --prepare-only` 会在专树建立默认缓存，然后用 `cargo t @groups --out "$P/verify"` 运行。1369 的专测采用此法 | `PREPARATION_REQUIRED` 先查工作树、提交、输入、工具和清单，需重准备时用新轮次。避免跨树复用路径 |
| 交付 | 对冻结候选核实际受影响并集，核 `results.json` 与各组真实子项 | 首败、重放、排除数、未执行及耗时分列，保留现有预算。与其他 Agent 错开批量窗口。全量批次按主检出台账触发 |

**核清单的易错点。** 按 `(suite, case, check)` 比较增删、状态、recipe 和两个哈希，不能用标题当唯一键。基面 1363 有两个 Case 各自含两段 `### VM result`。按标题去重会把 3033 条误算成 3031。统计 AC 时不要把 `ac-aac-gen1/native-run-v1` 算入直接 AC。当前基线取本树实查结果，不把旧总数当上限。

## 4. 交给下一位执行者

在主检出计划 §9 按需写一行或多行。没有证据的列填“未验”及原因。已有事实写明来源，不重复搬运大日志。

| 任务与 V 项 | 采用提交、相对路径或完整 Case ID | 命令、组及实际选中数 | 原预期、首败与重放 | 修改所在层与证据 | 未验项、接收方及下一步 |
|---|---|---|---|---|---|
| 每一独立结论一行 | 包输入还要列虚拟路径和包键 | 含进程退出码 | 包括值、轨迹、首诊或资源状态 | 记录能区分错误实现的反例 | 无阻塞写明可接收的提交 |

先关闭承诺范围内的问题，再按 §8 交独立复审。新增语言写法、扩大后端承诺、降低阈值均须按原 §10 或用户裁定处理。出现阻塞时先完成其他独立任务。归档时更新父路线及引用本计划的链接，必要证据折叠回计划正文，按仓库要求清理材料和专树。
