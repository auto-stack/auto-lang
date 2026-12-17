# M3 · Wave 4、5 执行指南

适用于 [1370～1378](../design/strategy/v06-m3-wave45.md)。每次只接一个明确分配的计划。下文的例子使用 PowerShell 7，Linux 命令只在专用 Aunix 上运行。计划 §6 的命令按阶段执行。

## 1. 先核环境和上游

1. 先看主检出的 `AGENTS.md`、本案 §4、§8～10，核 `git worktree list --porcelain`。已有工作树先核对分支和 HEAD，保留进度。未开工时按本仓流程创建本案专树，检查兄弟 auto-down 依赖，禁止目录链接。计划簿记留在主检出。只在本案专树内改代码、准备和测试。
2. 在 `D:/autostack/plan-artifacts/plan-<编号>/` 登记仓、负责人、路径和用途，按平台、轮次隔离。以下示例复制到新会话，替换编号和轮次。§6 采用相同的 `$P`。只要换了工作树、输入或构建，就重新确认准备清单。不要覆盖第一次失败。
3. 先复现一个旧例并核对负控，再修生产者，再补新例和原例重放。若上游提供的是另一提交的样本，记录源和接收提交。代码行号漂移用 `rg -n` 搜计划内标识。未找到时先沿测试注册和调用链定位，禁止凭同名重写模块。

```powershell
$ErrorActionPreference = 'Stop'
$plan = 1370
$P = "D:/autostack/plan-artifacts/plan-$plan/auto-lang/before-01"
if ((git branch --show-current) -ne "plan-$plan-dev") { throw 'check assigned worktree and branch' }
git rev-parse HEAD
git status --short
if (Test-Path -LiteralPath $P) { throw 'choose a fresh run directory' }
New-Item -ItemType Directory -Path $P | Out-Null
```

<a id="probe"></a>

## 2. 从一个检查开始

每案 §6 给出首轮命令。对于公共 Case，先用该案的显式路径准备语言组，再在同一会话定义下面的函数。调用示例 `Invoke-M3LanguageProbe 'av.parity.1078.baseline-value' ac`。只使用本轮准备过的视图。单例在子进程绑定工具，不污染其他视图。

```powershell
function Invoke-M3LanguageProbe {
    param([string]$CaseId,[ValidateSet('av','ac','a2r','a2py')][string]$Lane)
    pwsh -NoProfile -Command {
        param($root,$cid,$lane)
        $ErrorActionPreference = 'Stop'
        $m = Get-Content -Raw -LiteralPath "$root/prepare/prepared.json" | ConvertFrom-Json -AsHashtable
        $rows = @($m.invocations | Where-Object { $_.groups -contains "case-$lane-language-parity" })
        if ($rows.Count -ne 1) { throw 'expected one prepared lane' }
        $r = $rows[0]
        $opt = '--target'
        if ($lane -eq 'a2py') {
            $opt = '--check'
            if ($r.check -ne $lane) { throw 'wrong check' }
        } elseif ($r.target -ne $lane) { throw 'wrong target' }
        $env:AUTO_TEST_DOMAIN = $r.domain
        foreach ($e in $r.tool_env.GetEnumerator()) {
            [Environment]::SetEnvironmentVariable($e.Key,$e.Value,'Process')
        }
        $exe = $r.tool_env.AUTO_FIXED_CASE_PARENT
        if (!$exe -or !(Test-Path -LiteralPath $exe -PathType Leaf)) { throw 'missing prepared auto-case' }
        $inv = "$root/identity-$lane.json"
        if (!(Test-Path -LiteralPath $inv)) {
            & $exe identity-inventory --suite $r.suite > $inv
            if ($LASTEXITCODE) { exit $LASTEXITCODE }
        }
        $data = Get-Content -Raw -LiteralPath $inv | ConvertFrom-Json -AsHashtable
        if ($data.schema -ne 'test-case-inventory/2') { throw 'wrong inventory schema' }
        $hits = @($data.checks | Where-Object { $_.case -eq $cid })
        if (!$hits.Count) { throw 'unknown case' }
        $hits | Select-Object case,check,state,recipe,source_sha256,oracle_sha256 | Format-List
        $out = "$root/probe-$lane-$cid"
        if (Test-Path -LiteralPath $out) { throw 'choose a fresh output' }
        & $exe run --suite $r.suite --case $cid $opt $lane --out $out
        $rc = $LASTEXITCODE
        "raw exit = $rc, inspect $out/report.json"
        exit $rc
    } -Args $P,$CaseId,$Lane
    if ($LASTEXITCODE -ne 0) { throw 'inspect raw report before continuing' }
}
```

**读单例报告**　清点命令 `executed=0` 是正常现象。实跑应找到唯一的 `case + check`，对比源和 oracle 的 SHA-256、实际 recipe、状态、选中目标、原始双流、诊断及业务值。看 `load_errors` 和 `coverage_gaps`。直接 AC 用 `--target ac`，核 `ac-direct` 及真实 MIR-native 产物。Gen1 另记。A2PY 只用 `--check a2py`，部分选择产生的其他 NOT_RUN 可能使父进程退出 1，须逐项确认后记录原退出码和选中行，完整组另验。退出 2、缺行、零运行、混用旧工具均须先定位。

<a id="gates"></a>

## 3. 先小后全

- **定向 Rust**　`cargo t <组> --prepare-only` 使用本树默认准备缓存，随后 `cargo t <同组> --test-name <现有函数名> --out "$P/seed"`。确认真实命中数、函数体没有因缺工具提前返回。新文件需在本包测试入口注册，新增过滤词先核发现。命令失败立即读原始结果，保留错误，修复后另起目录。
- **公共 Case**　每案的 `$groups` 和显式 `$P/prepare` 供上节单例和同组运行。完整组只在当前轮需要时执行下方第二条命令。过滤 Rust 测试需独立的纯 nextest 准备清单，不能用混有 Case 的清单。遇到 `missing or ambiguous case-parent` 先按工具依赖分组重新准备，不手改 manifest。`--timings` 的汇总异常独立登记。
- **选组**　下列代码在最终验证轮次运行，首次已准备过则跳过准备段。工作阶段负责反例与受影响完整职责组，复审核正确性、遗漏和负控。合并阶段在冻结提交跑受影响并集，复用身份未变的结果。实际变更扩大时再补生产者和消费者，禁止只跑语法组替代下游。完整组与其他 Agent 的批量窗口错开。

```powershell
cargo t @groups --prepare-only --out "$P/prepare"
if ($LASTEXITCODE) { throw 'prepare failed' }
cargo t @groups --run-prepared "$P/prepare/prepared.json" --out "$P/final"
if ($LASTEXITCODE) { throw 'inspect results.json and child reports' }
```

**选择依据**　[固定组](../../scripts/test-groups.toml)定义真实范围，`python -B scripts/fixed-tests.py <组名...> --select-only` 仅核选择。共享语义按实际位置补 `ace-source`、`ace-semantics`、`ace-lowering`，消费端按变更补 `ace-av`、`ace-native`、`ace-a2x`，ABI 变更核 `ace-abi`、`ace-foreign-contract` 及已有受影响端。Linux 专组须按 [1377](../plans/1377-m3-aunix-language-and-stdlib.md) 制备并在目标机验。完整批次独立按主检出台账处理。

## 4. 写给下一位执行者

每个 V 项在计划 §9 留下可重放摘要。附带实际提交、工具、输入 ID、命令、选中/执行/跳过数、原始退出及关键值、反控、准备与运行耗时、首败、归因、重放及剩余问题。若复审要求修复，记未守住的规则、遗漏原因、修复层、受影响邻例及新结果。无依据的范围变化回 §10 裁定。归档时将必要数值、身份与重建方法折叠进计划，按 AGENTS 清理本案材料和工作树并更新路线链接。后继验收不能依赖已经清除的绝对路径。
