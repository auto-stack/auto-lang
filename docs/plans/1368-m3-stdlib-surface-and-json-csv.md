---
plan_id: PLAN-1368
status: drafting
feature_name: M3 W3 A07c · 公开标准库清点与 JSON、CSV 一致性
author: [Codex]
created_at: 2026-12-16
updated_at: 2026-12-16
plan_revision: 1
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [stdlib, ace-migration, auto-test-case]
current_step: 0
total_steps: 7
---

# [PLAN-1368] M3 W3 A07c · 公开标准库清点与 JSON、CSV 一致性

## 0. 变更摘要

从公开模块、实际装配和测试消费者三个方向交叉清点标准库。在数据模块落实解析、序列化、跨包 schema 和错误恢复。给文件与网络计划交可直接定位的公开入口。

## 1. 目标

每个公开模块都能追到实现、适用平台、后端和实际检查或具名缺口。JSON 和 CSV 除正常往返外，能验证重复键、精确数值、换行、引号和错误后的再次使用。

## 2. 架构方案

对照 `crates/core/src/source/packages/stdlib.rs` 中的注册和实际装配、六端矩阵、API 引用及实编消费者。追 `stdlib/ace/std/json.at`、`json_auto.at`、`csv.at` 到单文件嫁接、显式工程导入和产物。将 `json_encode_synth.rs` 的派生与普通库调用分开验证。

## 3. 技术栈

Auto 标准库、Rust 装配与 conformance、AutoDown、已有 Python API 生成器。普通开发基线为 Windows x64 MSVC。Linux 证据由专用 Linux 环境提供，Windows 不执行 Linux 或 WSL 用例。

## 4. 需求分析与背景调查

依据 [Design 78 §9](../design/78-v06-aace-and-product-architecture.md#m3-wave3-language)、[M3 W3 总表](../design/strategy/v06-m3-delivery-roadmap.md#wave-3)、[A07c 分工](../design/strategy/v06-m3-wave3-language.md#a07c)、[仓库概览](../specs/overview.md)和[语言矩阵](../specs/auto-test-case/language-feature-matrix.md) LFM-07、16。专项合同见 [ace-six-backend-matrix](../specs/stdlib/design/ace-six-backend-matrix.md)、[ace-stdlib-api-reference](../specs/stdlib/reference/ace-stdlib-api-reference.md)、[m2-stdlib-data](../specs/ace-migration/m2-stdlib-data.md)、[feature-organized-corpus](../specs/auto-test-case/feature-organized-corpus.md)。

取材于本仓 `fe9e44d049`，已含 A01、A04、A05 和 Q1。`crates/av/tests/cases/stdlib_matrix_audit_1235.rs` 已检查装配和文档完整性。`23_stdlib/json-csv.case.ad` 有 9 例，`legacy-native-library.case.ad` 的 54 条旧检查由实编消费者承接。`plan1124_json_csv.rs` 已有跨模块 schema、字节预算、浮点和 CSV 测试。公开清单相符仍需确认消费者实际走到相应实现。

**并行与授权**　T-01 可先行，把文件、网络模块名和平台适用性立即交 [PLAN-1369](1369-m3-stdlib-file-and-network-parity.md)。数据语料独立写入 23_stdlib。`JsonEncodable` 可见性与四端旧债由 [PLAN-1366](1366-m3-package-identity-and-visibility.md) 修复或回判，接其结果后重验数据。不得和包线同时修改 `packages/stdlib.rs`。

本轮授权限 auto-lang 分析及立项。实施前确认计划和采用版本，不改外仓。

## 5. 详细设计

1. 以公开导入名为主键，记录别名、标准库源、装配模式、平台实现、目标后端、实编消费者与最近证据。对照注册表和文档两个方向的差集，包括漏登记模块、文档孤项、同名覆盖和空消费者。核 54 条旧义务实际落点，划分已有证据、本轮新增、未验及明确不适用。
2. 沿现有 1124 单文件与包样本补最小区分例。比较解析后的类型、顺序、UTF-8 字节、浮点往返及捕获错误。用独立常量或手写表验证，编码器与解码器共享错误时仍须失败。
3. 数据和装配错误在本案闭合。文件与网络交 1369，包身份交 1366。其他模块按公开承诺逐项检查现有覆盖，缺少必要证据时补定向重放。发现范围外缺口列源、责任和后续验证入口。原生 FFI 历史语料不整批恢复。

**路线交接**　向 1369 交可复算的模块清单及已有消费者。向 A09 交覆盖差集和未验平台，保留其他后端的原承诺。合入后更新 [W3 语言排期](../design/strategy/v06-m3-wave3-language.md#a07c) 和总表链接。

### 规范增量

下列为拟交付增量。复审按实际变更核对文档路径和影响字段，同一规范分段接续，实跑数字留在本计划。

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-test-case/language-feature-matrix.md` | LFM-16 补按公开模块、装配和消费者的核对方法及数据用例映射 | 区分清点和实跑覆盖 | AC-01、AC-03 |
| SD-02 | modify | `docs/specs/ace-migration/m2-stdlib-data.md` | JSON/CSV 既有值域补跨入口与失败后可重用的判据 | 避免用自身往返作唯一预期 | AC-02、AC-03 |

## 6. 测试设计

以下均为待执行项。先重放原例，再做可区分错误实现的对照。下列命令列出一个原例及完整公共组。按同一命令替换 Case 和目标，在独立子进程使用本次清单的工具。首次失败先保存原结果，修复后重建清单并换用新输出目录。

| 编号 | 输入与入口 | 必须观察到的结果 | 验收 |
|---|---|---|---|
| V-01 | 1235 的 V-03 与 API `--check`。对内存中的清单分别去掉一个公开名、同一模块全部消费者，再加入文档孤项 | 三个差异均能在核对表中点名。别名与真实模块区分，按平台与后端列已验范围。54 条旧映射逐一守恒 | AC-01 |
| V-02 | `json-dynamic-tree` 中插入 a、b、a，值依次 1、2、3。另测非法尾随文本、`numbers-exact` 与 `pretty-bytes` | a 保留第一位置、值 3，b 值 2。非法输入 `parse` 为 None、`parse_strict` 抛 JsonError。保持原数值和逐字节预期 | AC-02 |
| V-03 | `csv-rfc4180` 组合引号字段、内嵌换行、双引号、末尾空字段，改为 TAB 和非 ASCII 单标量分隔符 | 对比预先列出的每行字段及编码字节。空串零行。未闭合引号、多标量分隔符抛 CsvError，捕获后同一会话还能读合法行 | AC-02 |
| V-04 | `json-csv-packages`、`json-encodable-schema` 和 `graft-local-names`，另核同名用户函数 | 显式包读回 sku-9、3，完整样本返回 42。派生按原字段合同，局部声明不被标准库替换。1366 的可见性负控继续有效 | AC-03 |
| V-05 | `plan1124_json_csv.rs` 中已有深度和字节边界，注入多字节文本并夹入错误，再恢复正常 | 按 UTF-8 字节而非字符数裁定。错误在原阶段被捕获，退出后资源计数回到基线。保留原压力样本与归组 | AC-02、AC-03 |

```powershell
$P = "D:/autostack/plan-artifacts/plan-1368"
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
} -Args $P,"av.parity.1124.csv-rfc4180","av"
if ($LASTEXITCODE -ne 0) { throw "record seed failure before continuing" }
python -B scripts/gen_ace_stdlib_api_docs.py --check
if ($LASTEXITCODE -ne 0) { throw "record API inventory failure" }
cargo t @groups --run-prepared "$P/prepare/prepared.json" --out "$P/verify"
```

**职责组**　`cargo t ace-stdlib ace-av`。注册表或公共装配变更补 `ace-source ace-stdlib-full`，影响 A2X 或原生实现补 `ace-a2x ace-native`，影响 A2PY 另跑 `case-a2py-language-parity`。正式压力另归 `ace-perf`。具体命令按 [固定组清单](../../scripts/test-groups.toml) 取并集。开发先跑反例及受影响完整组，复审定向核实，合入前在冻结提交验证并集。批量窗口与其他 Agent 错开。

按修改前后各自对应的清单核对 Case、check、recipe、源码和预期哈希。核对每组 `report.json` 与驱动 `results.json`，AV、直接 AC 与 A2R 各自证明结果和拒绝，A2R 成功例需真实 rustc 和产物输出。未执行和跳过单列，首次失败与隔离重放并存。保留原样本、预算和平台条件。分别记录发现、执行、排除数与准备、发现、运行、清理和总耗时。

## 7. 验收标准

- AC-01 · work · 公开名、实现、平台、消费者可对账，无去向不明条目，旧 54 项有真实归属，漏项负控有效。
- AC-02 · work · JSON 和 CSV 均有正常值、独立字节或字段预期、非法近邻及恢复证据。
- AC-03 · work · 工程与单文件的装配来源及作用域可辨，和 1366 的四端结论一致。未验端单列。
- AC-04 · review · 独立沿 §2 路径复核 V 项和负控，核原有诊断与范围、告警、格式、遗漏、债务和 SD 对应关系。承诺内的失败或缺证未解决则保持执行中。
- AC-05 · merge · 冻结并集及子项可对账，合入与规范落点同版。核对批量台账、归档、链接、材料归属和清理。

## 8. 执行步骤

确认实施后用 `D:/autostack/.wt/lang-1368/auto-lang`、`plan-1368-dev`，按组补 auto-down。登记 `$P` 的 owner、用途和状态。任务簿同步下列 ID 和依赖。正文进度留主检出，代码和测试在专树。

- [ ] T-01 · work · 无前置。核 `packages/stdlib.rs`、`stdlib_matrix_audit_1235.rs`、六端矩阵与 API 参考，按 V-01 交首版范围给 1369。核 legacy 映射（AC-01）。
- [ ] T-02 · work · 接 T-01。用 `23_stdlib/json-csv.case.ad` 与 `crates/av/tests/cases/plan1124_json_csv.rs` 落实 V-02/03，加入独立值与错误后的再读（AC-02）。
- [ ] T-03 · work · 接 T-02。沿 `json_auto.at`、`json.at` 与 `csv.at` 复验 V-05，修复受支持的值、错误或回收差异，保留预算（AC-02、03）。
- [ ] T-04 · work · 接 1366 的包结论与 T-02。核 V-04、装配来源及 V-01 差集。以现有生成器核文档，归纳清单及实跑边界（AC-01、03）。
- [ ] T-05 · work · 汇齐 T-01～T-04。按 §6 复验完整职责组和消费者，回填 V 项、首败、重放、采用提交及未验边界，起草 SD 增量，核 AC-01～03。
- [ ] T-06 · review · 接 T-05。独立复核 §5～7 及真实差异，填规范影响和 §9，核 AC-04。
- [ ] T-07 · merge · 接复审通过的候选。冻结并验受影响并集，合入、沉淀规范与交接、归档本计划。先经 wt-guard，再清理专树和已对账材料并刷新登记，核 AC-05。

## 9. 复审记录

2026-12-16 · stage: new · PLAN-1368 r1 · outcome: pass · next: work（确认实施后从 T-01 开始）。本次只核对计划依据、源文件、固定组与依赖。未执行产品测试，独立终审待办。

## 10. 待澄清事项

若矩阵和 API 参考互相矛盾，由标准库维护者给出注册点、可用 profile、原交付合同和实际调用例，再决定修正文档还是实现。不得为了清点通过缩减公开范围。
