---
plan_id: PLAN-1368
status: archived
feature_name: M3 W3 A07c · 公开标准库清点与 JSON、CSV 一致性
author: [Codex]
created_at: 2026-12-16
updated_at: 2026-12-17
plan_revision: 2
supersedes_spec_components: []
new_spec_components:
  - SD-01@docs/specs/auto-test-case/language-feature-matrix.md
  - SD-02@docs/specs/ace-migration/m2-stdlib-data.md
touched_goals:
  - M3-W3-A07c
affects: [stdlib, ace-migration, auto-test-case]
current_step: 7
total_steps: 7
---

# [PLAN-1368] M3 W3 A07c · 公开标准库清点与 JSON、CSV 一致性

## 0. 变更摘要

r2 · 补标准库范围交接、54 项旧义务对照及 JSON、CSV 的独立字节预期。 保留 T-01～07、V-01～05 和原 AC、SD 的对应关系。

从公开模块、实际装配和测试消费者三个方向交叉清点标准库。在数据模块落实解析、序列化、跨包 schema 和错误恢复。给文件与网络计划交可直接定位的公开入口。

## 1. 目标

每个公开模块都能追到实现、适用平台、后端和实际检查或具名缺口。JSON 和 CSV 除正常往返外，能验证重复键、精确数值、换行、引号和错误后的再次使用。

## 2. 架构方案

对照 `crates/core/src/source/packages/stdlib.rs` 中的注册和实际装配、六端矩阵、API 引用及实编消费者。追 `stdlib/ace/std/json.at`、`json_auto.at`、`csv.at` 到单文件嫁接、显式工程导入和产物。将 `json_encode_synth.rs` 的派生与普通库调用分开验证。

## 3. 技术栈

Auto 标准库、Rust 装配与 conformance、AutoDown、已有 Python API 生成器。普通开发基线为 Windows x64 MSVC。Linux 证据由专用 Linux 环境提供，Windows 不执行 Linux 或 WSL 用例。

## 4. 需求分析与背景调查

依据 [Design 78 §9](../../design/78-v06-aace-and-product-architecture.md#m3-wave3-language)、[M3 W3 总表](../../design/strategy/v06-m3-delivery-roadmap.md#wave-3)、[A07c 分工](../../design/strategy/v06-m3-wave3-language.md#a07c)、[仓库概览](../../specs/overview.md)和[语言矩阵](../../specs/auto-test-case/language-feature-matrix.md) LFM-07、16。专项合同见 [ace-six-backend-matrix](../../specs/stdlib/design/ace-six-backend-matrix.md)、[ace-stdlib-api-reference](../../specs/stdlib/reference/ace-stdlib-api-reference.md)、[m2-stdlib-data](../../specs/ace-migration/m2-stdlib-data.md)、[feature-organized-corpus](../../specs/auto-test-case/feature-organized-corpus.md)。

r1 取材于本仓 `fe9e44d049`。r2 在 `5a6f479f5c` 核过以下文件与入口。`crates/av/tests/cases/stdlib_matrix_audit_1235.rs` 已检查装配和文档完整性。`23_stdlib/json-csv.case.ad` 有 9 例，`legacy-native-library.case.ad` 的 54 条旧检查由实编消费者承接。`plan1124_json_csv.rs` 已有跨模块 schema、字节预算、浮点和 CSV 测试。公开清单相符仍需确认消费者实际走到相应实现。

**并行与授权**　T-01 可先行，把文件、网络模块名和平台适用性立即交 [PLAN-1369](1369-m3-stdlib-file-and-network-parity.md)。数据语料独立写入 23_stdlib。`JsonEncodable` 可见性与四端旧债由 [PLAN-1366](1366-m3-package-identity-and-visibility.md) 修复或回判，接其结果后重验数据。不得和包线同时修改 `packages/stdlib.rs`。

本轮仅细化计划。实施时先核主检出当前授权和采用提交。1362、1363 已归档，参照 [1363 最终记录](1363-m3-call-defaults-and-closures.md#9-复审记录)，使用本树的实际分母。未获跨仓改动授权。

## 5. 详细设计

1. 以公开导入名为主键，记录别名、标准库源、装配模式、平台实现、目标后端、实编消费者与最近证据。对照注册表和文档两个方向的差集，包括漏登记模块、文档孤项、同名覆盖和空消费者。核 54 条旧义务实际落点，划分已有证据、本轮新增、未验及明确不适用。
2. 沿现有 1124 单文件与包样本补最小区分例。比较解析后的类型、顺序、UTF-8 字节、浮点往返及捕获错误。用独立常量或手写表验证，编码器与解码器共享错误时仍须失败。
3. 数据和装配错误在本案闭合。文件与网络交 1369，包身份交 1366。其他模块按公开承诺逐项检查现有覆盖，缺少必要证据时补定向重放。发现范围外缺口列源、责任和后续验证入口。原生 FFI 历史语料不整批恢复。

### 5.1 T-01 · 先交文件和网络三行，再清点其余模块

从 [1235 的 V-03](../../../crates/av/tests/cases/stdlib_matrix_audit_1235.rs) 读 `stdlib_matrix_audit_1235_v03_matrix_and_api_reference_completeness_gate`。沿 [stdlib.rs](../../../crates/core/src/source/packages/stdlib.rs) 逐个核 `stdlib_assembled_files` 及 sys、http、signal、netpoll、thread、netx、sysx、dl、sqlite 文件族。先从注册结果取名，再对照 [支持矩阵](../../specs/stdlib/design/ace-six-backend-matrix.md) 和 [API 参考](../../specs/stdlib/reference/ace-stdlib-api-reference.md)。使用实际公开导入名区分别名、内部实现文件与平台提供者。

先把下面三行的**采用提交、目标、装配选择、已有测试、缺证**发回 1369 的交接记录。表中给出起点，不预填运行结果，1369 可以据此继续。无需等待全部 54 项核完。

| 公开名 | 注册与实现 | 优先查的消费者 |
|---|---|---|
| `std.file` | `stdlib_sys_files` → `stdlib/ace/sys/file.at` | `sys_d01_d06_1064.rs` 的 `v02_d01_d02_file_text_range_and_dir_names_av` 和 `v02_d01_d06_a2r_cross_end` |
| `std.path` | `stdlib_sys_files` → `stdlib/ace/sys/path.at` | `v02_d03_d06_env_path_process_av`，另核实际适用的目标与原始错误约定 |
| `std.httpclient` | `stdlib_http_files` → `stdlib/ace/sys/httpclient.at` | `httpclient_1184.rs` 的 `hc_1184_v04_consumer_` 系列，分别列 AV、AC PE、A2R、A2PY |

完整台账按 `公开名 / 别名 / 注册函数 / 源文件 / OS 与后端 / 消费者文件及测试名 / 证据或缺口` 记录。归一化名字后保留原始映射。执行两次差集，分别找“已注册但文档或消费者缺失”和“只有文档而未找到装配来源”。独立对内存副本做三个负控，移除一行公开名、移除某模块全部消费者、插入不存在的模块。每次只改一处，核报告明确点名，再从原表重建。

[54 个历史 Case](../../../crates/auto-lang/test/cases/language/23_stdlib/legacy-native-library.case.ad) 按原 ID 左连接 `crates/auto-lang/test/cases/language/migration/legacy-map.tsv` 和实编消费者。先从 `crates/av/tests/cases/stdlib_asm_972.rs`、`sys_d01_d06_1064.rs` 核具体断言。多个原 ID 可对应同一个测试，但要分别说明哪个断言覆盖哪个原行为。一条旧行关联两个消费者仍只算一个原 ID。没有实证就列为缺口。

### 5.2 T-02、T-03 · 数据用例按下面顺序做

种子见 [1124 公共文件](../../../crates/auto-lang/test/cases/language/23_stdlib/json-csv.case.ad)，专测见 [plan1124_json_csv.rs](../../../crates/av/tests/cases/plan1124_json_csv.rs)。先在无包依赖的程序中验证值，再加显式导入。下列输入写的是数据本身，放进 Auto 或 Rust 字符串时按所在语言转义一次。

| 检查对象 | 最小输入或只改一处 | 独立期望与失败定位 |
|---|---|---|
| JSON 重复键和类型 | `{"a":1,"b":2,"a":3}`，再把末值改成字符串 `"3"` | 键序 a、b，值为整数 3、2。变体 a 是字符串。若原序错误先查对象插入与替换，类型错误再查数字解析或生成层 |
| 失败后再读 | 同一会话依次读合法对象、末尾多余字符、原合法对象 | 非严格接口返回 None，严格接口抛原 JsonError，后续读回原值。核最早失败位置与仍持有资源，不能只比较重新序列化的文本 |
| CSV 字段与字节 | 第一行 `a,b,c`，第二行 `"x,y","z""q",`。输入行间 CRLF，末尾无换行 | 第二行三个字段依次为 `x,y`、`z"q` 和空串。编码结果行间只保留 LF。另测引号内换行、空文件、TAB 和单标量分隔符 |
| CSV 拒绝 | 去掉一个闭引号，另让分隔符从一个标量变为两个 | 捕获 CsvError，随后原表仍能读回。确认首个负例走语法检查，第二个走分隔符校验 |
| 数值与预算 | 重放 `numbers-exact`、`pretty-bytes`，复用 `f08_exact_midpoints_round_to_even`、`f07_json_byte_budget_on_every_entry`、`f07_csv_byte_budget_on_every_entry` | 先对原字节预期，再核数字类型和舍入。UTF-8 边界用同字节数的 ASCII、多字节内容比较。原上限 1,048,576 字节计入引号与结构字符，超限样本须语法仍合法 |

### 5.3 T-04 · 用同一来源区分装配错误和数据错误

先查 `v01_and_v02_packages_cross_module_json_schema_and_rename` 与 `v02_single_file_widths_empty_custom_override_and_forged_std_rejected`。在原 `json-csv-packages` 同一份工程验证 `model.Item` 的字段、调用的模块、编码后取值与输出。用 `graft-own-names`、`graft-local-names` 证明用户同名声明未被替换。

- 在 `source.module-private` 或找不到 spec 时，先对齐 1366 交来的输入和采用提交，核 `auto_json_source`、虚拟路径和导出目标，避免两案同时改绑定器。
- 若包身份正确但只有自动派生字段错误，查 `crates/core/src/source/json_encode_synth.rs` 与派生前后的字段表。若单文件和多文件均读错同一字节，先查 `stdlib/ace/std/json_auto.at`、`json.at` 或 `csv.at` 的对应函数。
- 若只有一端失败，记录同源输入哈希、该端 recipe、真实执行路径和首个不同值。由 1366 保留 D-1347-02 的四端关闭依据，1368 在所采用版本核数据行为与本案影响范围。

**路线交接**　向 1369 交可复算的模块清单及已有消费者。向 A09 交覆盖差集和未验平台，保留其他后端的原承诺。合入后更新 [W3 语言排期](../../design/strategy/v06-m3-wave3-language.md#a07c) 和总表链接。

### 规范增量

下列为拟交付增量。复审按实际变更核对文档路径和影响字段，同一规范分段接续，实跑数字留在本计划。

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-test-case/language-feature-matrix.md` | LFM-16 补按公开模块、装配和消费者的核对方法及数据用例映射 | 区分清点和实跑覆盖 | AC-01、AC-03 |
| SD-02 | modify | `docs/specs/ace-migration/m2-stdlib-data.md` | JSON/CSV 既有值域补跨入口与失败后可重用的判据 | 避免用自身往返作唯一预期 | AC-02、AC-03 |

## 6. 测试设计

**读法**　先看 [执行指南](../../guides/m3-wave3-language-execution.md#groups) 和本案 §5。按 T-01～04 分开做对照，T-05 汇总。不要整段无条件运行。下方 `$P` 使用计划材料目录下的示例轮次，执行时换成未占用的新轮次。

以下均为待执行项。下列命令列出一个原例及完整公共组。按同一命令替换 Case 和目标，在独立子进程使用本次清单的工具。首次失败先保存原结果，修复后重建清单并换用新输出目录。

| 编号 | 输入与入口 | 必须观察到的结果 | 验收 |
|---|---|---|---|
| V-01 | 1235 的 V-03 与 API `--check`。对内存中的清单分别去掉一个公开名、同一模块全部消费者，再加入文档孤项 | 三个差异均能在核对表中点名。别名与真实模块区分，按平台与后端列已验范围。54 条旧映射逐一守恒 | AC-01 |
| V-02 | `json-dynamic-tree` 中插入 a、b、a，值依次 1、2、3。另测非法尾随文本、`numbers-exact` 与 `pretty-bytes` | a 保留第一位置、值 3，b 值 2。非法输入 `parse` 为 None、`parse_strict` 抛 JsonError。保持原数值和逐字节预期 | AC-02 |
| V-03 | `csv-rfc4180` 组合引号字段、内嵌换行、双引号、末尾空字段，改为 TAB 和非 ASCII 单标量分隔符 | 对比预先列出的每行字段及编码字节。空串零行。未闭合引号、多标量分隔符抛 CsvError，捕获后同一会话还能读合法行 | AC-02 |
| V-04 | `json-csv-packages`、`json-encodable-schema` 和 `graft-local-names`，另核同名用户函数 | 显式包读回 sku-9、3，完整样本返回 42。派生按原字段合同，局部声明不被标准库替换。1366 的可见性负控继续有效 | AC-03 |
| V-05 | `plan1124_json_csv.rs` 中已有深度和字节边界，注入多字节文本并夹入错误，再恢复正常 | 按 UTF-8 字节而非字符数裁定。错误在原阶段被捕获，退出后资源计数回到基线。保留原压力样本与归组 | AC-02、AC-03 |

**第一轮定向。** 1235 和 1124 的原生入口都在 `ace-av`。从当前专树根执行。单行失败先核验错误，不要直接运行生成器重写文档。API 检查为只读。

```powershell
$P = "D:/autostack/plan-artifacts/plan-1368/auto-lang/before-01"
python -B scripts/gen_ace_stdlib_api_docs.py --check
cargo t ace-av --prepare-only
cargo t ace-av --test-name stdlib_matrix_audit_1235_v03 --out "$P/module-audit"
cargo t ace-av --test-name v01_json_dynamic_tree_keys_dup_types_and_errors_released --out "$P/json"
cargo t ace-av --test-name v03_csv_rfc4180_delimiters_roundtrip_and_error_cleanup --out "$P/csv"
```

实际测试名以 `crates/av/tests/conformance.rs` 的模块注册为准。下方命令用于公共组，新增 Case 后复算本文件和全套分母。若 A2PY 受影响，在准备前把 `case-a2py-language-parity` 纳入组集合，并按指南的 `--check a2py` 选择。

```powershell
# 沿用本轮 $P。修改后重新准备时，先将 $P 换成新的轮次。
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
# T-05 核对本轮清单和原始报告后，再执行以下完整公共组。
cargo t @groups --run-prepared "$P/prepare/prepared.json" --out "$P/verify"
```

**职责组**　`cargo t ace-stdlib ace-av`。注册表或公共装配变更补 `ace-source ace-stdlib-full`，影响 A2X 或原生实现补 `ace-a2x ace-native`，影响 A2PY 另跑 `case-a2py-language-parity`。正式压力另归 `ace-perf`。具体命令按 [固定组清单](../../../scripts/test-groups.toml) 取并集。开发先跑反例及受影响完整组，复审定向核实，合入前在冻结提交验证并集。批量窗口与其他 Agent 错开。

按修改前后各自对应的清单核对 Case、check、recipe、源码和预期哈希。核对每组 `report.json` 与驱动 `results.json`，AV、直接 AC 与 A2R 各自证明结果和拒绝，A2R 成功例需真实 rustc 和产物输出。未执行和跳过单列，首次失败与隔离重放并存。保留原样本、预算和平台条件。分别记录发现、执行、排除数与准备、发现、运行、清理和总耗时。

## 7. 验收标准

- AC-01 · work · 公开名、实现、平台、消费者可对账，无去向不明条目，旧 54 项有真实归属，漏项负控有效。
- AC-02 · work · JSON 和 CSV 均有正常值、独立字节或字段预期、非法近邻及恢复证据。
- AC-03 · work · 工程与单文件的装配来源及作用域可辨，和 1366 的四端结论一致。未验端单列。
- AC-04 · review · 独立沿 §2 路径复核 V 项和负控，核原有诊断与范围、告警、格式、遗漏、债务和 SD 对应关系。承诺内的失败或缺证未解决则保持执行中。
- AC-05 · merge · 冻结并集及子项可对账，合入与规范落点同版。核对批量台账、归档、链接、材料归属和清理。

## 8. 执行步骤

确认实施后用 `D:/autostack/.wt/lang-1368/auto-lang`、`plan-1368-dev`，按组补 auto-down。登记计划材料根目录的 owner、用途和状态，`$P` 指向其中的本轮目录。任务簿同步下列 ID 和依赖。正文进度留主检出，代码和测试在专树。

- [x] T-01 · work · 无前置。核 `packages/stdlib.rs`、`stdlib_matrix_audit_1235.rs`、六端矩阵与 API 参考，按 V-01 交首版范围给 1369。核 legacy 映射（AC-01）。
  - 本步交付　先把三行交接内容与提交写入 §9，再完成全表。附 54 项按原 ID 的消费者去向和三种清单负控。
- [x] T-02 · work · 接 T-01。用 `23_stdlib/json-csv.case.ad` 与 `crates/av/tests/cases/plan1124_json_csv.rs` 落实 V-02/03，加入独立值与错误后的再读（AC-02）。
  - 本步交付　给出 JSON 键和值、CSV 原始输入字节、独立字段期望、错误恢复的首败与对照。
- [x] T-03 · work · 接 T-02。沿 `json_auto.at`、`json.at` 与 `csv.at` 复验 V-05，修复受支持的值、错误或回收差异，保留预算（AC-02、03）。
  - 本步交付　交按字节计量的临界样本、原位数值结果和捕获后资源观察，不把预算错误混作语法错误。
- [x] T-04 · work · 接 1366 的包结论与 T-02。核 V-04、装配来源及 V-01 差集。以现有生成器核文档，归纳清单及实跑边界（AC-01、03）。
  - 本步交付　交 1366 的来源身份、显式包与单文件差异、实际绑定的声明及公开 API 检查结果。
- [x] T-05 · work · 汇齐 T-01～T-04。按 §6 复验完整职责组和消费者，回填 V 项、首败、重放、采用提交及未验边界，起草 SD 增量，核 AC-01～03。
  - 本步交付　给 A09 留模块差集、已覆盖端、尚缺目标与原命令。1369 的平台实现结果另行填写，无需互等归档。
- [x] T-06 · review · 接 T-05。独立复核 §5～7 及真实差异，填规范影响和 §9，核 AC-04。
  - 交复审时写明候选提交和改前失败输入，让复审者从实际调用路径重新核验。若未通过，保留问题、修复提交和复验结果。
- [x] T-07 · merge · 接复审通过的候选。冻结并验受影响并集，合入、沉淀规范与交接、归档本计划。先经 wt-guard，再清理专树和已对账材料并刷新登记，核 AC-05。
  - 回读合入后的测试与规范文件，核计划归档链接。确认在途材料已折叠或有具名保留理由，不清理属于其他计划的目录。

## 9. 复审记录

2026-12-16 · stage: new · PLAN-1368 r1 · outcome: pass · next: work（确认实施后从 T-01 开始）。本次只核对计划依据、源文件、固定组与依赖。未执行产品测试，独立终审待办。

2026-12-17 · stage: new · PLAN-1368 r2 · outcome: pass · next: work（确认实施后从 T-01 开始）。补标准库范围交接、54 项旧义务对照及 JSON、CSV 的独立字节预期。 本次仅核计划与命令，未执行产品测试。

2026-12-17 · stage: T-01 · handoff-to-1369 & reconciliation · adopted_commit: `51a2f01cf5c14717e6e9fa78e9184177a5d9ef1a`。
- **三行交接给 [PLAN-1369](1369-m3-stdlib-file-and-network-parity.md)**（Windows x64 MSVC Baseline；Linux/WSL 按 2026-11-14 用户裁定归专用 Linux 环境，Windows 不执行）：
  1. `std.file`：`stdlib_sys_files` → `stdlib/ace/sys/file.at`（平台：`#in sys is current` 分发 `sysplat_win`/`sysplat_lnx`/`sysplat_mac`；能力门：`platform.file`；后端：`AV`/`AV/C`(`avc/fs`)/`AV/Rust`(`avrs`)/`AC Win32`/`AC Linux`/`A2R`/`A2PY`）。优先消费者：`crates/av/tests/cases/sys_d01_d06_1064.rs`（`v02_d01_d02_file_text_range_and_dir_names_av`、`v02_d01_d06_a2r_cross_end`、`v02_d01_d06_a2py_cross_end`、`plan1337_files_paths_clock_and_cwd`）、`stdlib/sys/{file_fs_a2x,fs_file_path,negative_grants}.case.ad`。缺证（交 1369）：含 NUL UTF-8 文本 6 字节独立落盘回读、`empty` vs `missing` 区分、`replace_atomic` 失败保旧与 Linux 目标重验。
  2. `std.path`：`stdlib_sys_files` → `stdlib/ace/sys/path.at`（平台：`#in sys is current` 分发 `sysplat_{win,lnx,mac}::pf_canonical`；能力门：`platform.file.path`；后端：`AV`/`AC Win32`/`AC Linux`/`A2R`/`A2PY`；契约：`canonicalize`/`canonical` 对缺失/非法目标返回空串 `""`，其余路径解析纯 Auto 执行）。优先消费者：`sys_d01_d06_1064.rs::v02_d03_d06_env_path_process_av`、`stdlib/sys/fs_file_path.case.ad`。缺证（交 1369）：已存在/缺失路径及未建父目录写的平台错误分离与 Linux 目标重验。
  3. `std.httpclient`：`stdlib_http_files`（opt-in，不污染无网络 `std.sys` 程序）→ `stdlib/ace/sys/httpclient.at`（能力门：`platform.net.*`；后端：`AV`/`AC Win32`/`AC Linux`/`A2R`/`A2PY`）。优先消费者：`crates/av/tests/cases/httpclient_1184.rs`（`hc_1184_v04_consumer_av`、`_ac_pe`、`_a2r`、`_a2py`，以及 `v02_http_framing_headers_and_ipv6_av` / `v03_redirects_and_shared_deadline_av`）、`https_scraper_1218.rs`、`crates/abi/tests/cases/tls_sse_1195.rs`。缺证（交 1369）：定长/分块对比、`HEAD`/`204` 无体、`/conflict` (`-8`) / `/trunc` (`-9`) / timeout (`-6`) / early-close 回收、服务端实收计数与 Linux 目标重验。
- **T-01 全表对账、3 负控与 54 项旧义务守恒（`before-01`）**：
  - `gen_ace_stdlib_api_docs.py --check` OK（143,691 bytes）；`stdlib_matrix_audit_1235_v03` PASS（13.557s）；`v01_json_...` PASS（13.312s）；`v03_csv_...` PASS（13.329s）；`av.parity.1124.csv-rfc4180` 与 `av.parity.1124.json-csv-packages` 种子在 AV PASS。
  - `packages/stdlib.rs` 共 `139` 项注册模块：其中 `131` 项（`84` 纯 Auto `stdlib_assembled_files` + `21` `sys` + `5` `http` + `2` `signal` + `2` `netpoll` + `4` `thread` + `4` `netx` + `4` `sysx` + `2` `dl` + `2` `sqlite`；注：`sysplat_*` 与 `syscommon` 为 16 个内部平台垫片，公开模块共 `115` 个）与 `ace-six-backend-matrix.md`（131/131）及 `ace-stdlib-api-reference.md` **零双向缺口**；另有 `8` 个非装配冻结通道模块（`std.math`/`std.text` plain、`std.list` agg、`std.json` + `std.csv`〔含别名 `std.encoding.csv`〕、`std.age_math`/`std.age_math3d`、`std.process@argv` 窄面）各有真实消费者。`ace-stdlib-api-reference.md` 比 `stdlib.rs` 多出的 2 项 `std.builder`、`std.map_str`（位于 `stdlib/ace/asm/`）经核为 `crates/core/src/source/adapter.rs` 登记的普通 Auto 迁移嫁接容器，刻意不入 `stdlib_assembled_files` 与六端矩阵（由 `plan1121_map_set.rs`、`p1194_package_stdlib_a2r.rs` 消费）；`stdlib/ace/avc/` 原生 C 骨架单列于参考第 3 节。全局空消费者数 = `0`。
  - **3 项独立内存负控**：`neg1` 移除 `std.jsonwriter` → 双向差集准确报文档孤项；`neg2` 清空 `std.httpclient` 消费者 → 空消费者检测点名 `std.httpclient`；`neg3` 插入虚构 `std.phantom_1368` → 双向孤项检测准确点名，随后从原表重建。
  - **54 项 `legacy-native-library.case.ad` 守恒**：`54/54` 均在 `migration/legacy-map.tsv` 有唯一原 ID 映射，全部有实编消费者承接（`42` 项具体断言直接覆盖、`2` 项 `047_time_now`/`055_process_args` 保留 smoke oracle + 实编系统测试覆盖、`10` 项 `std.file`/`std.fs`/`std.path` 已有 `1064`/`stdlib/sys` 实编消费者且平台深测交 `PLAN-1369` 复验）。

2026-12-17 · stage: review & merge · PLAN-1368 · outcome: merged & archived。
- **V-01..V-05 实证汇总（交付提交 `48efc887772fa0bec10d41c988451dc1dccc8438`，合入提交 `7fdf01cae97fde64fa72e8f2b38be0a0a3cf8826`）**：
  - `V-01`（标准库对账 & 负控 & 54 项守恒）：`stdlib.rs` `139` 项 + `adapter.rs` `2` 项迁移嫁接容器（`std.builder`/`std.map_str`）双向核对完成，零空消费者，3 项负控（`std.jsonwriter`/`std.httpclient`/`std.phantom_1368`）全检出，`54/54` 旧用例守恒；`gen_ace_stdlib_api_docs.py --check` 通过（143,691 bytes）。
  - `V-02`（JSON 重复键/改型/尾随恢复/逐字节预期）：`23_stdlib/json-csv.case.ad::100-json-dup-type-and-recovery`（`av`/`ac-direct`/`a2r`/`a2py` 四端 `PASS`）+ `crates/av/tests/cases/plan1124_json_csv.rs::plan1368_v02_json_dup_key_type_change_trailing_recovery_and_exact_bytes`（`PASS`）。
  - `V-03`（CSV CRLF→LF/引号/换行/空表/TAB/非 ASCII 单标量 `"；"`/拒绝与恢复）：`23_stdlib/json-csv.case.ad::110-csv-delimiters-bytes-and-recovery`（四端 `PASS`）+ `plan1124_json_csv.rs::plan1368_v03_csv_crlf_lf_quotes_delimiters_and_error_recovery`（`PASS`）。
  - `V-04`（包装配 vs 单文件嫁接 & 1366 边界对齐）：`plan1124_json_csv.rs::plan1368_v04_package_vs_single_file_assembly_and_1366_controls`（`PASS`，覆盖用户同名遮蔽、跨包 `model.Item` `sku-9`/`3`/`42`、`ace.stdlib-reserved`、`source.module-private` 与 `source.json-encode-unsupported`）。
  - `V-05`（UTF-8 字节 vs 标量数门禁 & 恢复清理）：首次运行因 `main` 内同时保活多份 1 MiB 副本触发默认 `SlotBytes` (`9369487 > 8388608`)；改为 `repeat_cjk(349525)` 作用域构造与分函数校验后在默认预算内 `PASS`（`plan1368_v05_utf8_byte_budget_vs_char_count_and_recovery`，`1,048,577`/`1,048,578` UTF-8 字节仅 `~349,526` 标量即触发 `byte budget` 而非语法错，`1,048,576` 字节进入语法解析，捕获后恢复合法读写且 `arena.live() == 0`）。
- **冻结测试并集实跑与独立发现**：
  - `rustfmt --check` PASS；`identity-inventory`：`807` 唯一 Case / `3061` check（`0` load_errors / `0` coverage_gaps）。
  - `ace-stdlib`：`PASS`（`2/2`，prep `1.29s`，run `3.36s`）；`ace-av`：`PASS`（`2596/2596`，`1` ignored，prep `6.54s`，run `193.15s`）。
  - 四端语言一致性组（`final-01/parity`，wall `394.822s`，`gate=True`）：`case-av-language-parity` `PASS`（`739 PASS / 346 SKIP / 1976 NOT_RUN`，`80.32s`）、`case-ac-language-parity` `PASS`（`624 PASS / 346 SKIP / 2091 NOT_RUN`，`84.18s`）、`case-a2r-language-parity` `PASS`（`656 PASS / 346 SKIP / 2059 NOT_RUN`，`84.85s`）、`case-a2py-language-parity` `PASS`（`667 PASS / 2 SKIP / 2392 NOT_RUN`，`102.39s`）。
  - `ace-stdlib-full`（`22/23`，prep `3.07s`，run `36.94s`）：所有 `ace-stdlib-conformance`、`stdlib_matrix_audit_1235`（3/3）、`stdlib_autodown_1286..1291` 纯 Auto/Sys 分片与 `avc_1219`/`wave13*` 均 `PASS`；唯一失败 `ace-abi::conformance stdlib_autodown_ffi_1293::stdlib_autodown_ffi_1293_exec`（整组与隔离重放 `2.254s` 均返回 `I32(-8)`）经定位为既有时间窗口符号位虫：`stdlib/ace/avrs/time.rs.at::clock_ms_lo` 返回 `(ms_since_epoch as u32 as i32)`（实测 `1797485367640` 对应 `-2105929384`），而 `crates/auto-lang/test/cases/stdlib/ffi/avrs_l1_full.case.ad:42` 与 `crates/abi/tests/cases/avrs_stdlib_1114.rs:390` 误判 `lo <= 0` / `lo > 0`。已按既有债务独立登记于 [KNOWN-DEBT-AND-RISKS.md](../KNOWN-DEBT-AND-RISKS.md#d-1368-01--avrs_l1_fullcasead-与-avrs_stdlib_1114rs-对-clock_ms_lo-低-32-位时间戳假设有符号正值open2026-12-17plan-1368-核实)（`D-1368-01`，owner `A08` / `PLAN-1293`），不作绕过或删减。
- **交 A09 覆盖边界与收尾清理**：
  - 交 A09：模块差集为 `adapter.rs` 2 项兼容性嫁接（`std.builder`/`std.map_str`）+ `stdlib.rs` 139 项（含 8 项非装配切片与 16 个内部垫片）；Windows x64 MSVC 覆盖 AV/AC/A2R/A2PY，`AC/Linux`、`sysplat_lnx*`/`sysplat_mac*` 及专用 Linux/macOS 原生腿保留未验（Linux/WSL 按 2026-11-14 裁定归专用 Linux 环境）。
  - 规范落点：`SD-01`（[language-feature-matrix.md](../../specs/auto-test-case/language-feature-matrix.md) `LFM-16`）与 `SD-02`（[m2-stdlib-data.md](../../specs/ace-migration/m2-stdlib-data.md) §10），并同步 [W3 语言排期](../../design/strategy/v06-m3-wave3-language.md#a07c) 与 [总表](../../design/strategy/v06-m3-delivery-roadmap.md#wave-3)。
  - 收尾对账：`D:/autostack/.wt/lang-1368/{auto-lang,auto-down}` 经 `wt-guard.ps1` 验证 `clean` 后连同 `plan-1368-dev` 一并移除；`D:/autostack/plan-artifacts/plan-1368`（`11167` 个文件 / `1332696737` 字节）已整体删除并刷新 `.retention/policy.json`，无外部散落输出目录。

2026-12-17 · stage: merge closeout · PLAN-1368 · outcome: links repaired。归档后复核发现计划正文 `21` 处本地相对链接仍按 `docs/plans/` 旧深度、重复的 `archive/` 前缀或旧活动路径解析，且 [v06-m3-wave3.md](../../design/strategy/v06-m3-wave3.md) 的语言线分工行 1368 链接仍指向旧活动路径。本次仅修计划内 `design/specs/guides/scripts/crates`、同目录 `1363`/`1369` 相对链接及该路线图链接；复核计划内全部本地链接（含本回执 `29` 处）、`9` 处锚点全部可解析，全仓 `5` 处指向 1368 归档文件的反向链接均可达，不改实现、测试、规范内容或 `archived` 状态。

## 10. 待澄清事项

若矩阵和 API 参考互相矛盾，由标准库维护者给出注册点、可用 profile、原交付合同和实际调用例，再决定修正文档还是实现。不得为了清点通过缩减公开范围。
